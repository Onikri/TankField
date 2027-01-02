//! Focused tests for the ported `FindBestTarget`, `Attack`, `MoveToUnit`, `FilterBehavior` and category
//! filters. All Red/Stub world state is in `MockHost`; the evaluated frames are the real `Layout`/`Eval` code.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
struct MockUnit {
    position: [i32; 2],
    radius: i32,
    owner: u8,
    unit_type: String,
    facing: i32,
    velocity: [i32; 2],
    flags: BTreeSet<String>,
    filters: BTreeSet<String>,
    eval_factor: i32,
    life_fraction: i32,
    verbose_eval: bool,
    categories: BTreeSet<String>,
    behavior: BTreeSet<String>,
    lane: i32,
}

impl MockUnit {
    fn new(owner: u8, kind: &str, position: [i32; 2]) -> Self {
        Self {
            position,
            radius: 1024,
            owner,
            unit_type: kind.to_owned(),
            eval_factor: 4096,
            life_fraction: 4096,
            ..Default::default()
        }
    }
}

#[derive(Default)]
struct MockHost {
    units: BTreeMap<u32, MockUnit>,
    custom: BTreeMap<(u32, u32), i32>,
    moves: Vec<(u32, [i32; 2], i32, i32, bool, bool)>,
    attacks: Vec<(u32, u32, bool)>,
    abilities: Vec<AbilityRequest>,
    attack_ready: BTreeMap<u32, Option<i32>>,
    move_result: bool,
    attack_result: bool,
    pathable: bool,
    tracked: BTreeMap<(u32, String), Vec<u32>>,
    gate_blocked: bool,
    constants: BTreeMap<String, i32>,
}

impl MockHost {
    fn add(&mut self, tag: u32, unit: MockUnit) {
        self.units.insert(tag, unit);
    }
}

impl Host for MockHost {
    fn position(&self, unit: u32) -> Result<[i32; 2], String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.position)
    }
    fn radius(&self, unit: u32) -> Result<i32, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.radius)
    }
    fn custom_value(&self, unit: u32, index: u32) -> Option<i32> {
        self.custom.get(&(unit, index)).copied()
    }
    fn set_custom_value(&mut self, unit: u32, index: u32, value: i32) {
        self.custom.insert((unit, index), value);
    }
    fn int_constant(&self, name: &str) -> Result<i32, String> {
        self.constants.get(name).copied().ok_or_else(|| format!("unknown constant {name}"))
    }
    fn lane_count(&self) -> Result<u32, String> {
        Ok(0)
    }
    fn lane_waypoints(&self, _lane: u32) -> Result<Vec<[i32; 2]>, String> {
        Ok(Vec::new())
    }
    fn lane_side_bit(&self, _unit: u32) -> Result<bool, String> {
        Ok(true)
    }
    fn units(&self) -> Vec<u32> {
        self.units.keys().copied().collect()
    }
    fn unit_owner(&self, unit: u32) -> Result<u8, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.owner)
    }
    fn unit_type(&self, unit: u32) -> Result<String, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.unit_type.clone())
    }
    fn unit_facing(&self, unit: u32) -> Result<i32, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.facing)
    }
    fn unit_velocity(&self, unit: u32) -> [i32; 2] {
        self.units.get(&unit).map_or([0, 0], |u| u.velocity)
    }
    fn unit_flag(&self, unit: u32, name: &str) -> Result<bool, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.flags.contains(name))
    }
    fn unit_filter_bit(&self, unit: u32, name: &str) -> Result<bool, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.filters.contains(name))
    }
    fn relation_match(&self, source: u32, target: u32, relation: Relation) -> Result<bool, String> {
        let so = self.unit_owner(source)?;
        let to = self.unit_owner(target)?;
        Ok(match relation {
            Relation::SameOwner => so == to,
            Relation::Ally => false,
            Relation::Neutral => false,
            Relation::Enemy => so != to,
        })
    }
    fn ai_eval_factor(&self, unit: u32) -> Result<i32, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.eval_factor)
    }
    fn ai_difficulty(&self, _unit: u32) -> Result<u32, String> {
        Ok(0)
    }
    fn life_fraction(&self, unit: u32) -> Result<i32, String> {
        Ok(self.units.get(&unit).ok_or("missing unit")?.life_fraction)
    }
    fn weapon_max_range(&self, _unit: u32) -> Result<Option<i32>, String> {
        Ok(None)
    }
    fn behavior_matches(&self, unit: u32, node: &TreeNode) -> Result<bool, String> {
        let Some(link) = node.property("Behavior", Some("literal"))? else { return Ok(false) };
        Ok(self.units.get(&unit).is_some_and(|u| u.behavior.contains(link)))
    }
    fn behavior_category_matches(&self, unit: u32, node: &TreeNode) -> Result<bool, String> {
        let Some(text) = node.property("ExcludeCategories", Some("literal"))? else { return Ok(true) };
        let Some(unit) = self.units.get(&unit) else { return Ok(false) };
        Ok(!text.split(',').any(|c| unit.categories.contains(c.trim())))
    }
    fn tracker_targets(&self, source: u32, link: &str) -> Result<Vec<u32>, String> {
        Ok(self.tracked.get(&(source, link.to_owned())).cloned().unwrap_or_default())
    }
    fn behind_gate(
        &self,
        _source: u32,
        _target_pos: [i32; 2],
        _search_center: [i32; 2],
        _relation: Relation,
        _max_dist: i32,
    ) -> Result<bool, String> {
        Ok(self.gate_blocked)
    }
    fn dangerous_area(&self, _source: u32, _target_pos: [i32; 2]) -> Result<bool, String> {
        Ok(false)
    }
    fn pathable(&mut self, _unit: u32, _target: [i32; 2]) -> Result<bool, String> {
        Ok(self.pathable)
    }
    fn attack_ready(&self, unit: u32) -> Result<Option<i32>, String> {
        Ok(self.attack_ready.get(&unit).copied().flatten())
    }
    fn attack_target(&mut self, unit: u32, target: u32, move_flag: bool) -> Result<bool, String> {
        self.attacks.push((unit, target, move_flag));
        Ok(self.attack_result)
    }
    fn ai_move(
        &mut self,
        unit: u32,
        target: [i32; 2],
        distance_squared: i32,
        range_squared: i32,
        acquire: bool,
        move_flag: bool,
    ) -> Result<bool, String> {
        self.moves.push((unit, target, distance_squared, range_squared, acquire, move_flag));
        Ok(self.move_result)
    }
    fn ability_enqueue(&mut self, _unit: u32, request: &AbilityRequest) -> Result<bool, String> {
        self.abilities.push(request.clone());
        Ok(true)
    }
    fn has_behavior(&self, unit: u32, node: &TreeNode) -> Result<bool, String> {
        self.behavior_matches(unit, node)
    }
}

fn prop_node(
    kind: &str,
    children: Vec<u64>,
    vars: &[(&str, &str)],
    props: &[(&str, Option<&str>, &str)],
) -> TreeNode {
    let mut attributes: Vec<(String, BTreeMap<String, String>)> = vars
        .iter()
        .map(|(name, kind)| {
            (
                "variable".into(),
                [
                    ("name".into(), (*name).into()),
                    ("type".into(), (*kind).into()),
                ]
                .into(),
            )
        })
        .collect();
    for (name, source, value) in props {
        let mut attrs = BTreeMap::from([
            ("name".to_string(), (*name).to_string()),
            ("value".to_string(), (*value).to_string()),
        ]);
        if let Some(source) = source {
            attrs.insert("valueSource".to_string(), (*source).to_string());
        }
        attributes.push(("property".to_string(), attrs));
    }
    TreeNode { kind: kind.into(), children, attributes }
}

fn query(min_score: i32, distance_factor: i32) -> TargetQuery {
    TargetQuery {
        target_types: vec!["Minion".into(), "Heroic".into()],
        required_types: Vec::new(),
        exclude_types: vec!["Dead".into(), "Benign".into(), "Invulnerable".into()],
        blocking_types: Vec::new(),
        prediction_seconds: 0,
        prediction_missile_speed: 0,
        missile_radius: 0x200,
        missile_pierce_count: 0,
        min_dist: 0,
        max_dist: 30 * 4096,
        distance_factor,
        min_life: 0,
        max_life: 0,
        life_factor: 0,
        min_eval_factor: 0,
        min_score,
        clip_center: [0, 0],
        clip_radius: 0,
        preferred_point: [0, 0],
        preferred_factor: 0x1000,
        search_center: [0, 0],
        flags: 0,
        require_same_lane: false,
        bump_max_to_weapon: false,
        add_radius: AddRadius::None,
        unit_type: None,
        behavior: None,
        behavior_caster: None,
        focus_target: None,
        search_tracker: None,
    }
}

#[test]
fn find_best_target_scores_enemy_distance_and_skips_ally_and_type_mismatch() {
    let mut host = MockHost::default();
    let mut source = MockUnit::new(1, "FootmanMinion", [0, 0]);
    source.filters.insert("Minion".into());
    host.add(1, source);
    let mut near = MockUnit::new(2, "FootmanMinion", [10 * 4096, 0]);
    near.filters.insert("Minion".into());
    host.add(2, near);
    let mut hero = MockUnit::new(2, "Hero", [20 * 4096, 0]);
    hero.filters.insert("Heroic".into());
    hero.eval_factor = 8192;
    host.add(3, hero);
    let mut ally = MockUnit::new(1, "FootmanMinion", [1 * 4096, 0]);
    ally.filters.insert("Minion".into());
    ally.eval_factor = 0x7000;
    host.add(4, ally);
    let mut creep = MockUnit::new(2, "Creep", [1 * 4096, 0]);
    creep.filters.insert("Creep".into());
    host.add(5, creep);

    let q = query(-40960000, 2 * 4096);
    let chosen = select_best_target(&host, 1, &q, &[]).unwrap();
    assert_eq!(chosen, Some(3));
}

#[test]
fn find_best_target_focus_target_relation_and_only_focus() {
    let mut host = MockHost::default();
    let mut source = MockUnit::new(1, "FootmanMinion", [0, 0]);
    source.filters.insert("Minion".into());
    host.add(1, source);
    let mut near = MockUnit::new(2, "FootmanMinion", [10 * 4096, 0]);
    near.filters.insert("Minion".into());
    near.eval_factor = 0x2000;
    host.add(2, near);
    let mut focus = MockUnit::new(2, "FootmanMinion", [25 * 4096, 0]);
    focus.filters.insert("Minion".into());
    host.add(3, focus);
    let mut ally_focus = MockUnit::new(1, "FootmanMinion", [1 * 4096, 0]);
    ally_focus.filters.insert("Minion".into());
    host.add(4, ally_focus);

    let mut q = query(-40960000, 2 * 4096);
    q.focus_target = Some(3);
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), Some(3));

    q.focus_target = Some(4);
    q.flags |= 8; // OnlyFocusTarget with an invalid ally focus -> failure, not fallback
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), None);
}

#[test]
fn find_best_target_honours_passive_filter_and_behavior_category() {
    let mut host = MockHost::default();
    let mut source = MockUnit::new(1, "FootmanMinion", [0, 0]);
    source.filters.insert("Minion".into());
    host.add(1, source);
    let mut sleeping = MockUnit::new(2, "FootmanMinion", [5 * 4096, 0]);
    sleeping.filters.insert("Minion".into());
    sleeping.categories.insert("Sleeping".into());
    host.add(2, sleeping);
    let mut passive = MockUnit::new(2, "FootmanMinion", [6 * 4096, 0]);
    passive.filters.insert("Minion".into());
    passive.filters.insert("Passive".into());
    host.add(3, passive);

    let mut q = query(-40960000, 0);
    q.target_types = vec!["Minion".into(), "Passive".into()];
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), Some(3));

    // Without the Passive type and with the Sleeping category filter the first passive unit is gone and
    // only a non-sleeping, non-passive candidate remains when we add one.
    let mut awake = MockUnit::new(2, "FootmanMinion", [8 * 4096, 0]);
    awake.filters.insert("Minion".into());
    host.add(4, awake);
    let mut q = query(-40960000, 0);
    q.target_types = vec!["Minion".into()];
    let exclude = prop_node("FilterBehaviorCategory", vec![], &[], &[("ExcludeCategories", Some("literal"), "Sleeping")]);
    let chosen = select_best_target(&host, 1, &q, &[CandidateFilter::Categories(&exclude)]).unwrap();
    assert_eq!(chosen, Some(3).filter(|_| false).or(Some(4)));
    // Also verify that the category filter runs through Eval, not only through this call.
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node("Select", vec![2, 3], &[("Out", "Unit")], &[]));
    tree.nodes.insert(2, prop_node("FilterBehaviorCategory", vec![4], &[], &[("ExcludeCategories", Some("literal"), "Sleeping")]));
    tree.nodes.insert(4, prop_node("FindBestTarget", vec![], &[], &[
        ("TargetTypes", Some("literal"), "Minion"),
        ("OutputTarget", None, "Out"),
    ]));
    tree.nodes.insert(3, prop_node("FindBestTarget", vec![], &[], &[
        ("TargetTypes", Some("literal"), "Passive"),
        ("OutputTarget", None, "Out"),
    ]));
    let layout = Layout::new(&tree).unwrap();
    let mut instance = Instance { locals: vec![0; layout.capacity()], running: 0 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    // Select byte @0, Unit "Out" aligned to 4 at offset 4; the second branch writes unit 3 (Passive).
    assert_eq!(i32_at(&instance.locals, 4), 3);
}

#[test]
fn attack_invulnerable_approaches_and_live_target_issues_attack() {
    let mut host = MockHost::default();
    host.add(1, MockUnit::new(1, "FootmanMinion", [0, 0]));
    host.add(2, MockUnit::new(2, "FootmanMinion", [3 * 4096, 0]));
    host.attack_ready.insert(1, Some(4 * 4096));
    host.attack_result = true;

    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node("And", vec![2], &[("AttackTarget", "Unit")], &[]));
    tree.nodes.insert(2, prop_node("Attack", vec![], &[], &[("TargetUnit", Some("variable"), "AttackTarget")]));
    let layout = Layout::new(&tree).unwrap();
    let mut locals = vec![0u8; layout.capacity()];
    // And: index byte @0 (fresh), Unit variable "AttackTarget" aligned to 4 at offset 4. A running size keeps
    // the prologue from zeroing the input variable, as when the tree resumes with data set earlier in the tick.
    locals[0] = 0xff;
    locals[4..8].copy_from_slice(&2u32.to_le_bytes());
    let mut instance = Instance { locals, running: layout.capacity() as u32 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    assert_eq!(host.attacks, vec![(1, 2, false)]);
    assert!(host.moves.is_empty());

    // Invulnerable target: Attack calls 1d75490 with range² = (r1 + r2 + weapon_range)² >> 12 and returns
    // Running even if the move is refused.
    host.units.get_mut(&2).unwrap().filters.insert("Invulnerable".into());
    host.attacks.clear();
    host.moves.clear();
    host.move_result = false;
    let mut instance = Instance { locals: vec![0u8; layout.capacity()], running: layout.capacity() as u32 };
    instance.locals[0] = 0xff;
    instance.locals[4..8].copy_from_slice(&2u32.to_le_bytes());
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    assert!(host.attacks.is_empty());
    assert_eq!(host.moves.len(), 1);
    let (unit, target, distance, range, acquire, move_flag) = host.moves[0];
    assert_eq!((unit, target, acquire, move_flag), (1, [3 * 4096, 0], false, false));
    let reach = 1024 + 1024 + 4 * 4096;
    assert_eq!(distance, distance_squared([0, 0], [3 * 4096, 0]));
    assert_eq!(range, q12(reach, reach));
}

#[test]
fn move_to_unit_hold_position_calls_ai_move_with_zero_distance() {
    let mut host = MockHost::default();
    host.add(1, MockUnit::new(1, "FootmanMinion", [4096, 4096]));
    host.move_result = true;
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node("MoveToUnit", vec![], &[("Active", "Boolean")], &[
        ("Target", Some("intrinsic"), "Self"),
        ("Acquire", Some("literal"), "true"),
        ("HoldIfInRange", Some("literal"), "true"),
    ]));
    let layout = Layout::new(&tree).unwrap();
    let mut instance = Instance { locals: vec![0; layout.capacity()], running: 0 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    assert_eq!(host.moves.len(), 1);
    let (unit, target, d2, range, acquire, _) = host.moves[0];
    assert_eq!((unit, target, d2, range, acquire), (1, [4096, 4096], 0, 0, true));
    assert!(instance.running > 0, "HoldIfInRange returns Running");
}

#[test]
fn move_to_point_hold_in_range_and_fail_if_unpathable() {
    let mut host = MockHost::default();
    host.add(1, MockUnit::new(1, "FootmanMinion", [4096, 0]));
    host.move_result = true;
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node("MoveToPoint", vec![], &[("Target", "Point")], &[
        ("Target", Some("variable"), "Target"),
        ("Acquire", Some("literal"), "true"),
        ("HoldIfInRange", Some("literal"), "true"),
        ("StopRange", Some("literal"), "2"),
    ]));
    let layout = Layout::new(&tree).unwrap();
    let mut locals = vec![0u8; layout.capacity()];
    // Point variable follows no local block (layout capacity 8); first variable starts at offset 0.
    locals[0..4].copy_from_slice(&(3 * 4096i32).to_le_bytes());
    locals[4..8].copy_from_slice(&0i32.to_le_bytes());
    let mut instance = Instance { locals, running: layout.capacity() as u32 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    assert_eq!(host.moves.len(), 1);
    let (_, target, d2, range, acquire, _) = host.moves[0];
    assert_eq!((target, d2, range, acquire), ([4096, 0], 0, 0, true));

    // Far target with FailIfUnpathable: pathing false clears Active and returns Failure without ai_move.
    host.moves.clear();
    host.pathable = false;
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node("MoveToPoint", vec![], &[("Target", "Point")], &[
        ("Target", Some("variable"), "Target"),
        ("FailIfUnpathable", Some("literal"), "true"),
        ("Acquire", Some("literal"), "false"),
    ]));
    let layout = Layout::new(&tree).unwrap();
    let mut locals = vec![0u8; layout.capacity()];
    locals[0..4].copy_from_slice(&(10 * 4096i32).to_le_bytes());
    let mut instance = Instance { locals, running: layout.capacity() as u32 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    assert!(host.moves.is_empty());
}


#[test]
fn predict_position_uses_dot_with_velocity_and_missile_intercept() {
    // No velocity: unchanged.
    assert_eq!(predict_position([4096, 8192], [0, 0], [0, 0], 0, 0x2000), [4096, 8192]);
    // Linear prediction when there is no intercept speed: time and velocity are Q12.
    assert_eq!(
        predict_position([4096, 0], [0x1000, -0x800], [0, 0], 0x1000, 0),
        [4096 + 0x1000, -0x800]
    );
    // Target at (10, 0) moving +y at 1 unit/s; missile speed 2 units/s from (0, 0).
    // Intercept: 4 t^2 = 10^2 + t^2 => t = 10/sqrt(3) ~= 5.7735 s.
    let predicted = predict_position(
        [10 * 4096, 0],
        [0, 4096],
        [0, 0],
        0,
        2 * 4096,
    );
    assert_eq!(predicted[0], 10 * 4096);
    let expected_y = (4096.0 * 10.0 / 3.0f64.sqrt()) as i32;
    assert!((predicted[1] - expected_y).abs() <= 16, "{predicted:?} vs {expected_y}");
}

#[test]
fn target_blocking_uses_relation_mask_type_mask_and_pierce() {
    let mut host = MockHost::default();
    let mut source = MockUnit::new(1, "FootmanMinion", [0, 0]);
    source.filters.insert("Minion".into());
    host.add(1, source);
    let mut target = MockUnit::new(2, "FootmanMinion", [2 * 4096, 0]);
    target.filters.insert("Minion".into());
    host.add(2, target);
    let mut blocker = MockUnit::new(2, "Structure", [4096, 0]);
    blocker.filters.insert("Structure".into());
    host.add(3, blocker);

    let mut q = query(-40960000, 0);
    q.blocking_types = vec!["Enemy".into(), "Structure".into()];
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), None);

    // No type mask: every enemy in the path blocks.
    q.blocking_types = vec!["Enemy".into()];
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), None);

    // Wrong relation mask: the blocker is ignored.
    q.blocking_types = vec!["Ally".into(), "Structure".into()];
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), Some(2));

    // Name without relation bits: the engine scans no relation list at all.
    q.blocking_types = vec!["Structure".into()];
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), Some(2));

    // Pierce count 1 lets the first blocker pass; a second blocker consumes it and blocks.
    let mut second = MockUnit::new(2, "Structure", [4096 + 2048, 0]);
    second.filters.insert("Structure".into());
    host.add(4, second);
    q.blocking_types = vec!["Enemy".into()];
    q.missile_pierce_count = 1;
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), None);
    host.units.remove(&4);
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), Some(2));
}

#[test]
fn find_best_target_skips_gate_filter_for_gate_targets() {
    let mut host = MockHost::default();
    let mut source = MockUnit::new(1, "FootmanMinion", [0, 0]);
    source.filters.insert("Minion".into());
    host.add(1, source);
    let mut gate = MockUnit::new(2, "Gate", [5 * 4096, 0]);
    gate.filters.insert("Minion".into());
    gate.flags.insert("TownStructureGate".into());
    host.add(2, gate);
    host.gate_blocked = true;
    let mut q = query(-40960000, 0);
    q.flags |= 1;
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), Some(2));
    // A non-gate target goes through the gate filter and is rejected.
    host.units.get_mut(&2).unwrap().flags.remove("TownStructureGate");
    assert_eq!(select_best_target(&host, 1, &q, &[]).unwrap(), None);
}

#[test]
fn ability_enqueue_parses_properties_and_forwards_request() {
    let mut host = MockHost::default();
    host.add(1, MockUnit::new(1, "FootmanMinion", [0, 0]));
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node(
        "AbilityEnqueue",
        vec![],
        &[("Target", "Point")],
        &[
            ("Ability", Some("literal"), "TowerMarkAttackTarget"),
            ("TargetPoint", Some("variable"), "Target"),
            ("UseMaxRange", Some("literal"), "true"),
            ("DoNotThrottle", Some("literal"), "true"),
            ("PredictionSeconds", Some("literal"), "0.5"),
            ("PredictionMissileSpeed", Some("literal"), "12.5"),
        ],
    ));
    let layout = Layout::new(&tree).unwrap();
    let mut locals = vec![0u8; layout.capacity()];
    locals[0..4].copy_from_slice(&(7 * 4096i32).to_le_bytes());
    locals[4..8].copy_from_slice(&(3 * 4096i32).to_le_bytes());
    let mut instance = Instance { locals, running: layout.capacity() as u32 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    assert_eq!(host.abilities.len(), 1);
    let request = &host.abilities[0];
    assert_eq!(request.ability, "TowerMarkAttackTarget");
    assert_eq!(request.target_point, Some([7 * 4096, 3 * 4096]));
    assert!(request.use_max_range);
    assert!(request.do_not_throttle);
    assert_eq!(request.prediction_seconds, 0x800);
    assert_eq!(request.prediction_missile_speed, 12 * 4096 + 2048);
    assert_eq!(instance.running, 0, "leaf AbilityEnqueue completes");
}

#[test]
fn filter_behavior_passes_child_result_instead_of_failing_closed() {
    let mut host = MockHost::default();
    host.add(1, MockUnit::new(1, "FootmanMinion", [0, 0]));
    let mut target = MockUnit::new(2, "FootmanMinion", [4096, 0]);
    target.filters.insert("Minion".into());
    target.behavior.insert("SomeBuff".into());
    host.add(2, target);
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, prop_node("FilterBehavior", vec![2], &[], &[("Behavior", Some("literal"), "SomeBuff")]));
    tree.nodes.insert(2, prop_node("FindBestTarget", vec![], &[("Out", "Unit")], &[
        ("TargetTypes", Some("literal"), "Minion"),
        ("OutputTarget", None, "Out"),
    ]));
    let layout = Layout::new(&tree).unwrap();
    let mut instance = Instance { locals: vec![0; layout.capacity()], running: 0 };
    evaluate(&tree, &layout, &mut instance, &mut host, 1).unwrap();
    // FindBestTarget's frame starts at offset 0 (zero-size leaf frame); its Unit variable Out holds tag 2.
    assert_eq!(i32_at(&instance.locals, 0), 2);
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
