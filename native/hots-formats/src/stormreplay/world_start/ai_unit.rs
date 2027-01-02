//! Think trees of units with a period (`UnitCreateAIThinkTree`, `0x1cf0320` period 4): the scheduler
//! `0x1cf11e0`, the evaluation `0x1cf1690` -> `0x2473510` over the instance's locals buffer, and the nodes the lane
//! minion tree (`AI/MinionBase.aitree`) and the tower tree (`AI/BaseTowerThinkTree.aitree`) use.
//!
//! The compiled tree gives every node a frame in the locals buffer. A node's frame is its own local block
//! (the size and alignment its registration passes `0x1d064b0` in `[rsp+0x38]` / `[rsp+0x40]`: composites 1 / 1
//! through `0x1d69d80` / `0x1d69d90` and `0x1d54550` / `0x1d54560`, the leaves here 0) followed by its declared
//! variables, each aligned to its width (at most 4) at its absolute offset; the children's frames start where
//! the parent's ends. The root's frame starts at 0. The entry keeps the buffer (`+8`) and the running size
//! (`+0x18`): the end of the frame of the deepest node that returned running, 0 when the tree did not run.
//! Only `buffer[..running size]` enters the sync word `+0xd4`, padding included.
use super::ai_tree::{Tree, TreeNode};
use std::collections::BTreeMap;

/// `0x2473510` and every handler return 0, 1 or the running sentinel `0xffffffff`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    Failure,
    Success,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VarKind {
    Integer,
    Number,
    Boolean,
    Unit,
    Point,
}

struct Var {
    name: String,
    kind: VarKind,
    offset: u32,
    /// `0x2477ad0` initialization: kind 0 zeroes the width, kind 1 copies the literal.
    init: Vec<u8>,
}

struct Frame {
    offset: u32,
    size: u32,
    vars: Vec<Var>,
}

/// Frames of the nodes this port knows the local block of; a node without one is not ported.
pub(super) struct Layout {
    frames: BTreeMap<u64, Frame>,
    capacity: u32,
}

/// The registered local block (size, alignment) of a node kind.
fn local_block(kind: &str) -> Option<(u32, u32)> {
    match kind {
        "Select" | "And" | "Or" | "IfElse" => Some((1, 1)),
        "FindBestTarget" | "MoveToPoint" | "UpdateLaneVariables" | "UnitDistance" | "FilterBehaviorCategory"
        | "FilterBehavior" | "UnitTargetFilter" | "UnitHasBehavior" | "MoveToUnit" | "Attack"
        | "AbilityEnqueue" => Some((0, 1)),
        _ => None,
    }
}

impl Layout {
    pub(super) fn new(tree: &Tree) -> Result<Self, String> {
        let mut layout = Layout { frames: BTreeMap::new(), capacity: 0 };
        let root = tree.root.ok_or("AI tree without a root")?;
        layout.place(tree, root, 0, 0)?;
        Ok(layout)
    }

    pub(super) fn capacity(&self) -> usize {
        self.capacity as usize
    }

    fn place(&mut self, tree: &Tree, id: u64, offset: u32, depth: usize) -> Result<(), String> {
        if depth > 128 {
            return Err("AI tree too deep".into());
        }
        let node = &tree.nodes[&id];
        if let Some(frame) = self.frames.get(&id) {
            return if frame.offset == offset {
                Ok(())
            } else {
                Err(format!("AI node {id:016x} placed at two frame offsets"))
            };
        }
        let Some((size, align)) = local_block(&node.kind) else { return Ok(()) };
        if offset % align != 0 {
            return Err(format!("AI node {id:016x} local block misaligned"));
        }
        let mut end = offset + size;
        let mut vars = Vec::new();
        for (_, attrs) in node.attributes.iter().filter(|(tag, _)| tag == "variable") {
            let name = attrs.get("name").ok_or("AI variable without a name")?;
            let kind = match attrs.get("type").map(String::as_str) {
                Some("Integer") => VarKind::Integer,
                Some("Number") => VarKind::Number,
                Some("Boolean") => VarKind::Boolean,
                Some("Unit") => VarKind::Unit,
                Some("Point") => VarKind::Point,
                other => return Err(format!("AI variable {name} of type {other:?}")),
            };
            let (width, align) = match kind {
                VarKind::Boolean => (1, 1),
                VarKind::Point => (8, 4),
                _ => (4, 4),
            };
            let at = end.next_multiple_of(align);
            let init = match (kind, attrs.get("value").map(String::as_str)) {
                (_, None) => vec![0; width as usize],
                (VarKind::Integer, Some(v)) => {
                    v.parse::<i32>().map_err(|_| format!("AI Integer {name} = {v:?}"))?.to_le_bytes().to_vec()
                }
                (VarKind::Number, Some(v)) => hots_replay_core::catalog_value::parse_fixed(v)
                    .ok_or_else(|| format!("AI Number {name} = {v:?}"))?
                    .to_le_bytes()
                    .to_vec(),
                (VarKind::Boolean, Some("true" | "1")) => vec![1],
                (VarKind::Boolean, Some("false" | "0")) => vec![0],
                (_, Some(v)) => return Err(format!("AI variable {name} literal {v:?}")),
            };
            vars.push(Var { name: name.clone(), kind, offset: at, init });
            end = at + width;
        }
        self.capacity = self.capacity.max(end);
        self.frames.insert(id, Frame { offset, size: end - offset, vars });
        for &child in &node.children {
            self.place(tree, child, end, depth + 1)?;
        }
        Ok(())
    }
}

/// One instance (`mgr+0x1e8` entry): its locals buffer (`+8`) and running size (`+0x18`).
#[derive(Clone, Default)]
pub(super) struct Instance {
    pub(super) locals: Vec<u8>,
    pub(super) running: u32,
}

/// A target relation flag (`0x1d7a4f0` maps these from the low five bits of TargetFlags).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Relation {
    Enemy,
    Neutral,
    Ally,
    SameOwner,
}

/// The target filters pushed on the evaluation context `+0x90` by `FilterBehavior` (`0x1d56c80`) and
/// `FilterBehaviorCategory` (`0x1d57500`) while their child runs.
#[derive(Clone, Copy)]
pub(super) enum CandidateFilter<'a> {
    Behavior(&'a TreeNode),
    Categories(&'a TreeNode),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AddRadius {
    None,
    SelfUnit,
    Unit(u32),
}

/// Parsed properties of one `FindBestTarget` node (`0x1d5b470`).
#[derive(Clone)]
pub(super) struct TargetQuery {
    pub target_types: Vec<String>,
    pub required_types: Vec<String>,
    pub exclude_types: Vec<String>,
    pub blocking_types: Vec<String>,
    pub prediction_seconds: i32,
    pub prediction_missile_speed: i32,
    pub missile_radius: i32,
    pub missile_pierce_count: i32,
    pub min_dist: i32,
    pub max_dist: i32,
    pub distance_factor: i32,
    pub min_life: i32,
    pub max_life: i32,
    pub life_factor: i32,
    pub min_eval_factor: i32,
    pub min_score: i32,
    pub clip_center: [i32; 2],
    pub clip_radius: i32,
    pub preferred_point: [i32; 2],
    pub preferred_factor: i32,
    pub search_center: [i32; 2],
    /// bit 0 behind enemy gate, bit 1 behind ally gate, bit 2 dangerous area, bit 3 only focus.
    pub flags: u8,
    pub require_same_lane: bool,
    pub bump_max_to_weapon: bool,
    pub add_radius: AddRadius,
    pub unit_type: Option<String>,
    pub behavior: Option<String>,
    pub behavior_caster: Option<u32>,
    pub focus_target: Option<u32>,
    pub search_tracker: Option<String>,
}

/// Parsed properties of one `AbilityEnqueue` node (`0x1d53d60`).
#[derive(Clone)]
pub(super) struct AbilityRequest {
    pub ability: String,
    pub target_unit: Option<u32>,
    pub target_point: Option<[i32; 2]>,
    pub vector_end_point: Option<[i32; 2]>,
    pub use_max_range: bool,
    pub do_not_throttle: bool,
    pub prediction_seconds: i32,
    pub prediction_missile_speed: i32,
}

/// What the nodes read from and do to the world.
pub(super) trait Host {
    /// The unit's position (`+0x60` through the `[0x3366118]` point decoder).
    fn position(&self, unit: u32) -> Result<[i32; 2], String>;
    /// Record `+0xf0`, or `+0xf4` while `+0x39 & 6`.
    fn radius(&self, unit: u32) -> Result<i32, String>;
    /// Unit `+0x2d0` record: `None` without the record or past its count.
    fn custom_value(&self, unit: u32, index: u32) -> Option<i32>;
    /// `0x1d6e650`.
    fn set_custom_value(&mut self, unit: u32, index: u32, value: i32);
    /// `0x206c190`: the value of a script `const int`.
    fn int_constant(&self, name: &str) -> Result<i32, String>;
    /// `[0x3b760d0]`.
    fn lane_count(&self) -> Result<u32, String>;
    /// Record `[0x3b760c8] + lane * 0xf0`: `+0` points, `+8` count.
    fn lane_waypoints(&self, lane: u32) -> Result<Vec<[i32; 2]>, String>;
    /// `0x35a1d90[owner]` bit 11: `0x1d37960` gives side `+0x20` (step +1), else side `+0x88` (step -1).
    fn lane_side_bit(&self, unit: u32) -> Result<bool, String>;

    /// All units currently in the unit pool (including dying/removed tombstones the engine keeps).
    fn units(&self) -> Vec<u32>;
    fn unit_owner(&self, unit: u32) -> Result<u8, String>;
    fn unit_type(&self, unit: u32) -> Result<String, String>;
    fn unit_facing(&self, unit: u32) -> Result<i32, String>;
    fn unit_velocity(&self, unit: u32) -> [i32; 2];
    /// `CUnit.FlagArray[name]` (`0x5eb...` type flags, e.g. `TownStructureCore`, `TownStructureGate`).
    fn unit_flag(&self, unit: u32, name: &str) -> Result<bool, String>;
    /// One bit of the unit's target filter word `+0x30` / `0x99c820`.
    fn unit_filter_bit(&self, unit: u32, name: &str) -> Result<bool, String>;
    /// Relation category from `0x640750`: ally = alliance kind 7, neutral = kind 0 without kind 7, else enemy.
    fn relation_match(&self, source: u32, target: u32, relation: Relation) -> Result<bool, String>;
    /// `CUnit.AIEvalFactor` (`record +0x688`), Q12.
    fn ai_eval_factor(&self, unit: u32) -> Result<i32, String>;
    /// `0x1ce3f10(&g_7ff6f44660c0, owner)`: the player's AI difficulty index (`0xd` enables prediction fields).
    fn ai_difficulty(&self, unit: u32) -> Result<u32, String>;
    /// `0xaaa3f0`: current life fraction Q12.
    fn life_fraction(&self, unit: u32) -> Result<i32, String>;
    /// `0xbbac50`: the largest range of the unit's active weapons, Q12.
    fn weapon_max_range(&self, unit: u32) -> Result<Option<i32>, String>;
    /// `0x1d56a40` / `0x1d6c730`: active behavior stack count/time/caster comparison.
    fn behavior_matches(&self, unit: u32, node: &TreeNode) -> Result<bool, String>;
    /// `0x1d57400`: BehaviorCategories any/required/exclude filter.
    fn behavior_category_matches(&self, unit: u32, node: &TreeNode) -> Result<bool, String>;
    /// `0xa582c0`: the units in a `SearchBehaviorTracker` on `source`.
    fn tracker_targets(&self, source: u32, link: &str) -> Result<Vec<u32>, String>;
    /// `0x1d79940`: is `target_pos` behind a gate of `relation` within `max_dist` of `search_center`?
    fn behind_gate(
        &self,
        source: u32,
        target_pos: [i32; 2],
        search_center: [i32; 2],
        relation: Relation,
        max_dist: i32,
    ) -> Result<bool, String> {
        let _ = (source, target_pos, search_center, relation, max_dist);
        Ok(false)
    }
    /// `0x1cf3c10`: is the point in an AI danger area?
    fn dangerous_area(&self, source: u32, target_pos: [i32; 2]) -> Result<bool, String>;
    /// `0x1d756b0` pathing check (`FailIfUnpathable`).
    fn pathable(&mut self, unit: u32, target: [i32; 2]) -> Result<bool, String>;
    /// `1d54670`'s attack ability check: `Some(weapon_range)` when the attack ability exists, is enabled and has
    /// a weapon; `None` when the node returns failure before looking at its target.
    fn attack_ready(&self, unit: u32) -> Result<Option<i32>, String>;
    /// `0x1d75210`: reuse the current attack order on `target` or issue one.
    fn attack_target(&mut self, unit: u32, target: u32, move_flag: bool) -> Result<bool, String>;
    /// `0x1d75490(unit, target, distance², range², acquire, move_flag)`. The command is 2 (hold) when
    /// `distance² < max(0x29, range²)`, 3 (acquire-move) with `acquire`, else 0 (move).
    fn ai_move(
        &mut self,
        unit: u32,
        target: [i32; 2],
        distance_squared: i32,
        range_squared: i32,
        acquire: bool,
        move_flag: bool,
    ) -> Result<bool, String>;
    /// `0x1d74590`: AI ability enqueue/update.
    fn ability_enqueue(&mut self, unit: u32, request: &AbilityRequest) -> Result<bool, String>;
    fn has_behavior(&self, unit: u32, node: &TreeNode) -> Result<bool, String>;
    /// `0x1d6df40` for `Target` = Self: `None` when a filter bit is not modeled.
    fn target_filter(&self, unit: u32, filters: &str) -> Result<Option<bool>, String> {
        let (required, excluded) = filters.split_once(';').unwrap_or((filters, ""));
        for (names, want) in [(required, true), (excluded, false)] {
            for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                match self.unit_filter_bit(unit, name) {
                    Ok(set) if set != want => return Ok(Some(false)),
                    Ok(_) => {}
                    Err(_) => return Ok(None),
                }
            }
        }
        Ok(Some(true))
    }
    /// `0x1d5b470`: the full target search (`1d5b470 -> 1d79490 -> 1d75f20 / 1d77e40 / 1d78490`).
    fn find_best_target(
        &self,
        unit: u32,
        query: &TargetQuery,
        filters: &[CandidateFilter<'_>],
    ) -> Result<Option<u32>, String> {
        select_best_target(self, unit, query, filters)
    }
}

fn split_target_flags(names: &[String]) -> (u8, Vec<String>) {
    let mut low = 0u8;
    let mut filters = Vec::new();
    for name in names {
        match name.as_str() {
            "Self" => low |= 1,
            "Player" => low |= 2,
            "Ally" => low |= 4,
            "Neutral" => low |= 8,
            "Enemy" => low |= 16,
            _ => filters.push(name.clone()),
        }
    }
    (low, filters)
}

fn split_names(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

#[derive(Clone, Copy, Default)]
struct RelationFilter {
    self_allowed: bool,
    same_owner: bool,
    ally: bool,
    neutral: bool,
    enemy: bool,
}

impl RelationFilter {
    fn from_query(query: &TargetQuery) -> Self {
        let required = split_target_flags(&query.required_types).0;
        let target = split_target_flags(&query.target_types).0;
        let excluded = split_target_flags(&query.exclude_types).0;
        let apply = |bits: u8, rel: &mut Self| {
            rel.self_allowed = bits & 1 != 0;
            if bits & 2 != 0 {
                rel.same_owner = true;
                rel.self_allowed = true;
            }
            rel.ally = bits & 4 != 0;
            rel.neutral = bits & 8 != 0;
            rel.enemy = bits & 16 != 0;
        };
        let mut rel = Self::default();
        if required & 0x1f != 0 {
            apply(required, &mut rel);
            let count = u8::from(rel.same_owner) + u8::from(rel.ally) + u8::from(rel.neutral) + u8::from(rel.enemy);
            if count > 1 || (count == 1 && rel.self_allowed && !rel.same_owner) {
                rel = Self::default();
            }
        } else {
            apply(target, &mut rel);
            if !(rel.self_allowed || rel.same_owner || rel.ally || rel.neutral || rel.enemy) {
                rel.enemy = true;
            }
        }
        if excluded & 1 != 0 {
            rel.self_allowed = false;
        }
        rel
    }

    fn allows<H: Host + ?Sized>(&self, host: &H, source: u32, target: u32) -> Result<bool, String> {
        if target == source {
            return Ok(self.self_allowed);
        }
        if host.unit_owner(source)? == host.unit_owner(target)? {
            return Ok(self.same_owner);
        }
        if host.relation_match(source, target, Relation::Ally)? {
            return Ok(self.ally);
        }
        if host.relation_match(source, target, Relation::Neutral)? {
            return Ok(self.neutral);
        }
        Ok(self.enemy)
    }
}

fn filter_name_matches<H: Host + ?Sized>(host: &H, unit: u32, name: &str) -> Result<bool, String> {
    let bit = host.unit_filter_bit(unit, name)?;
    if bit {
        return Ok(true);
    }
    // 0x1d78490: a miss on the Tower target bit (8) still accepts a type with EUnitFlag 66 TownStructureCore.
    if name == "Tower" {
        host.unit_flag(unit, "TownStructureCore")
    } else {
        Ok(false)
    }
}

fn target_type_check<H: Host + ?Sized>(
    host: &H,
    unit: u32,
    query: &TargetQuery,
    target_names: &[String],
    required_names: &[String],
    excluded_names: &[String],
) -> Result<bool, String> {
    for name in excluded_names {
        if filter_name_matches(host, unit, name)? {
            return Ok(false);
        }
    }
    for name in required_names {
        if !filter_name_matches(host, unit, name)? {
            return Ok(false);
        }
    }
    if !target_names.is_empty() {
        let mut any = false;
        for name in target_names {
            if filter_name_matches(host, unit, name)? {
                any = true;
                break;
            }
        }
        if !any {
            return Ok(false);
        }
    }
    if let Some(kind) = &query.unit_type {
        if host.unit_type(unit)? != *kind {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The line/capsule test inside `0x1d79c20`: the blocker's predicted point is measured against the
/// infinite line `search_center + t * (target - search_center)` after the caller has checked
/// `|blocker - search_center|^2 <= |target - search_center|^2`. `inverse = 0x1000000 / target_d2`.
fn line_blocked(
    [ax, ay]: [i32; 2],
    [bx, by]: [i32; 2],
    [px, py]: [i32; 2],
    radius: i32,
    inverse: i32,
    target_d2: i32,
) -> bool {
    let (dx, dy) = (bx.wrapping_sub(ax), by.wrapping_sub(ay));
    let (px, py) = (px.wrapping_sub(ax), py.wrapping_sub(ay));
    let block_d2 = q12(px, px).wrapping_add(q12(py, py));
    if block_d2 > target_d2 || target_d2 <= 0x1000 || inverse == 0 {
        return false;
    }
    let dot = q12(px, dx).wrapping_add(q12(py, dy));
    let projected = q12(inverse, dot);
    let distance2 = block_d2.wrapping_sub(q12(projected, dot));
    distance2 <= q12(radius, radius)
}

/// `0x1d79f80`: predict a target's position from its velocity, `PredictionSeconds`, `PredictionMissileSpeed`
/// and the intercept from `SearchCenter` (the missile's start).
fn predict_position(
    position: [i32; 2],
    velocity: [i32; 2],
    search_center: [i32; 2],
    prediction_seconds: i32,
    prediction_missile_speed: i32,
) -> [i32; 2] {
    if velocity == [0, 0] {
        return position;
    }
    // Globals at 0x2fa19f0 (8.0), 0x2fa19f4 (128.0) and 0x3b7c370 (64.0) in Q12.
    const MAX_VELOCITY: i32 = 0x8000;
    const MAX_TIME: i32 = 0x80000;
    const VELOCITY_LIMIT_SQ: i32 = 0x40000;
    let speed_sq = q12(velocity[0], velocity[0]).wrapping_add(q12(velocity[1], velocity[1]));
    let [vx, vy] = if speed_sq < VELOCITY_LIMIT_SQ || speed_sq == 0 {
        velocity
    } else {
        let speed = hots_replay_core::engine_math::sqrt(speed_sq as u32) as i32;
        if speed == 0 {
            velocity
        } else {
            let scale = ((i64::from(MAX_VELOCITY) << 12) / i64::from(speed)) as i32;
            [q12(scale, velocity[0]), q12(scale, velocity[1])]
        }
    };
    let time = prediction_seconds.min(MAX_TIME);
    let base = [
        position[0].wrapping_add(q12(time, vx)),
        position[1].wrapping_add(q12(time, vy)),
    ];
    if prediction_missile_speed <= 0 {
        return base;
    }
    let (rx, ry) = (
        position[0].wrapping_sub(search_center[0]),
        position[1].wrapping_sub(search_center[1]),
    );
    let c = q12(vx, vx)
        .wrapping_sub(q12(prediction_missile_speed, prediction_missile_speed))
        .wrapping_add(q12(vy, vy));
    // v22: 2 * q12(offset . velocity) as the linear coefficient of |offset + v t|^2 = s^2 t^2.
    let b = ((q12(rx, vx).wrapping_add(q12(ry, vy))) << 13) >> 12;
    let a = q12(rx, rx).wrapping_add(q12(ry, ry));
    if c == 0 {
        if b > 0 {
            let t = (i64::from(-a) << 12) / i64::from(b);
            if t >= i64::from(i32::MIN) && t <= i64::from(i32::MAX) {
                let t = t as i32;
                return [
                    base[0].wrapping_add(q12(t, vx)),
                    base[1].wrapping_add(q12(t, vy)),
                ];
            }
        }
        return base;
    }
    let four_c = ((i64::from(c) << 14) >> 12) as i32;
    let disc = q12(b, b).wrapping_sub(q12(four_c, a));
    if disc < 0 {
        return base;
    }
    let sqrt = hots_replay_core::engine_math::sqrt(disc as u32) as i32;
    let denom = ((i64::from(c) << 13) >> 12) as i32;
    if denom == 0 {
        return base;
    }
    let t1 = ((i64::from(sqrt.wrapping_sub(b)) << 12) / i64::from(denom)) as i64;
    let t2 = ((i64::from(sqrt.wrapping_neg().wrapping_sub(b)) << 12) / i64::from(denom)) as i64;
    let ok1 = t1 >= 0 && t1 <= i64::from(i32::MAX);
    let ok2 = t2 >= 0 && t2 <= i64::from(i32::MAX);
    let mut t = if ok1 && ok2 {
        t1.min(t2) as i32
    } else if ok1 {
        t1 as i32
    } else if ok2 {
        t2 as i32
    } else {
        0
    };
    let remaining = MAX_TIME.wrapping_sub(prediction_seconds);
    if remaining < t {
        t = remaining;
    }
    if t < 0 {
        t = 0;
    }
    [
        base[0].wrapping_add(q12(t, vx)),
        base[1].wrapping_add(q12(t, vy)),
    ]
}

/// `0x1d5b470` target search: FocusTarget, relation/type filters, candidate validation and 20.12 scoring.
pub(super) fn select_best_target<H: Host + ?Sized>(
    host: &H,
    source: u32,
    query: &TargetQuery,
    filters: &[CandidateFilter<'_>],
) -> Result<Option<u32>, String> {
    let self_pos = host.position(source)?;
    let source_radius = host.radius(source)?;
    let search_center = if query.search_center == [0, 0] { self_pos } else { query.search_center };
    let (_, target_names) = split_target_flags(&query.target_types);
    let (_, required_names) = split_target_flags(&query.required_types);
    let (_, excluded_names) = split_target_flags(&query.exclude_types);
    let (blocking_relations, blocking_names) = split_target_flags(&query.blocking_types);
    let relations = RelationFilter::from_query(query);
    let mut max_dist = query.max_dist.saturating_abs();
    if query.bump_max_to_weapon {
        if let Some(range) = host.weapon_max_range(source)? {
            max_dist = max_dist.max(range);
        }
    }
    let added_radius = match query.add_radius {
        AddRadius::None => 0,
        AddRadius::SelfUnit => source_radius,
        AddRadius::Unit(tag) => host.radius(tag)?,
    };
    let max_gate = if max_dist > 0 { max_dist.wrapping_add(added_radius) } else { 0 };
    let min_adjusted = if query.min_dist == 0 { 0 } else { query.min_dist.saturating_abs() };
    let life_inv = if query.max_life > query.min_life {
        0x1000000 / (query.max_life - query.min_life)
    } else if query.min_life >= 4096 {
        0
    } else {
        0x1000000 / (4096 - query.min_life)
    };
    let dist_inv = if max_gate > 0 && max_gate > min_adjusted {
        0x1000000 / (max_gate - min_adjusted)
    } else {
        0
    };
    let preferred_dir = if query.preferred_point == [0, 0] {
        [0, 0]
    } else {
        let dx = query.preferred_point[0].wrapping_sub(search_center[0]);
        let dy = query.preferred_point[1].wrapping_sub(search_center[1]);
        let d2 = q12(dx, dx).wrapping_add(q12(dy, dy));
        let dist = hots_replay_core::engine_math::sqrt(d2 as u32) as i32;
        if dist == 0 {
            [0, 0]
        } else {
            let inv = 0x1000000 / dist;
            [q12(dx, inv), q12(dy, inv)]
        }
    };
    let clip_active = (query.clip_center != [0, 0]) && query.clip_radius > 0;
    let eval_candidate = |tag: u32, is_focus: bool, best_score: &mut i32| -> Result<Option<(u32, i32)>, String> {
        let pos = host.position(tag)?;
        if tag != source {
            if !relations.allows(host, source, tag)? {
                return Ok(None);
            }
        } else if !relations.self_allowed {
            return Ok(None);
        }
        if !target_type_check(host, tag, query, &target_names, &required_names, &excluded_names)? {
            return Ok(None);
        }
        if query.require_same_lane {
            let structural = host.unit_filter_bit(tag, "AITargetableStructure")?;
            if structural {
                let lane_index = host.int_constant("libCore_ge_CustomValueIndexes_LaneIndex")? as u32;
                let source_lane = host.custom_value(source, lane_index).unwrap_or(0);
                if source_lane > 0 {
                    let target_lane = host.custom_value(tag, lane_index).unwrap_or(0);
                    if target_lane != 0 && target_lane != source_lane {
                        return Ok(None);
                    }
                }
            }
        }
        if let Some(behavior) = &query.behavior {
            if !host.behavior_matches(tag, &synthetic_behavior_node(behavior, query.behavior_caster))? {
                return Ok(None);
            }
        }
        for filter in filters {
            let pass = match filter {
                CandidateFilter::Behavior(node) => host.behavior_matches(tag, node)?,
                CandidateFilter::Categories(node) => host.behavior_category_matches(tag, node)?,
            };
            if !pass {
                return Ok(None);
            }
        }
        let radius = host.radius(tag)?;
        let predicted = predict_position(
            pos,
            host.unit_velocity(tag),
            search_center,
            query.prediction_seconds,
            query.prediction_missile_speed,
        );
        let entry_sq = distance_squared(pos, search_center).max(0) as u32;
        let pred_sq = distance_squared(predicted, search_center).max(0) as u32;
        let entry_distance = hots_replay_core::engine_math::sqrt(entry_sq) as i32;
        let pred_distance = hots_replay_core::engine_math::sqrt(pred_sq) as i32;
        let dist_minus_radius = if query.prediction_seconds > 0 || query.prediction_missile_speed > 0 {
            pred_distance.wrapping_sub(radius)
        } else {
            entry_distance.wrapping_sub(radius)
        }
        .max(0);
        if max_dist != 0 || query.min_dist != 0 {
            if dist_minus_radius > max_gate {
                return Ok(None);
            }
            if min_adjusted > radius {
                let center_dist = if query.prediction_seconds > 0 || query.prediction_missile_speed > 0 {
                    pred_distance
                } else {
                    entry_distance
                };
                if center_dist.wrapping_add(radius) < min_adjusted {
                    return Ok(None);
                }
            }
        }
        let mut score = host.ai_eval_factor(tag)?;
        if score < query.min_eval_factor {
            return Ok(None);
        }
        if query.distance_factor != 0 {
            if query.distance_factor > 0 {
                let term = q12(max_gate.wrapping_sub(dist_minus_radius), query.distance_factor);
                score = score.wrapping_add(q12(term, dist_inv));
            } else {
                let term = q12(dist_minus_radius.wrapping_sub(min_adjusted), query.distance_factor);
                score = score.wrapping_sub(q12(term, dist_inv));
            }
        }
        if clip_active {
            let dx = predicted[0].wrapping_sub(query.clip_center[0]);
            let dy = predicted[1].wrapping_sub(query.clip_center[1]);
            let d2 = q12(dx, dx).wrapping_add(q12(dy, dy));
            let reach = query.clip_radius.wrapping_add(radius);
            if d2 > q12(reach, reach) {
                return Ok(None);
            }
        }
        if query.min_life > 0 || query.max_life > 0 {
            let life = host.life_fraction(tag)?;
            if life < query.min_life {
                return Ok(None);
            }
            if query.max_life > 0 && life > query.max_life {
                return Ok(None);
            }
            if query.life_factor > 0 {
                let term = q12(query.max_life.wrapping_sub(life), query.life_factor);
                score = score.wrapping_add(q12(term, life_inv));
            } else if query.life_factor < 0 {
                let term = q12(life.wrapping_sub(query.min_life), query.life_factor);
                score = score.wrapping_sub(q12(term, life_inv));
            }
        }
        if query.preferred_factor != 0 && preferred_dir != [0, 0] {
            let dx = predicted[0].wrapping_sub(search_center[0]);
            let dy = predicted[1].wrapping_sub(search_center[1]);
            let d2 = q12(dx, dx).wrapping_add(q12(dy, dy));
            if d2 != 0 {
                let dist = hots_replay_core::engine_math::sqrt(d2 as u32) as i32;
                if dist != 0 {
                    let inv = 0x1000000 / dist;
                    let ux = q12(dx, inv);
                    let uy = q12(dy, inv);
                    let dot = q12(ux, preferred_dir[0]).wrapping_add(q12(uy, preferred_dir[1]));
                    score = score.wrapping_add(q12(dot, query.preferred_factor));
                }
            }
        }
        // 0x1d78490.c:266-280 -> 0x1d79c20. TargetBlockingTypes bits 1..4 select the relation lists scanned
        // (Enemy, Neutral, Ally, Player); bit 3 of the query context mask is Player/same-owner. A zero type
        // mask accepts every type in those relation lists.
        if blocking_relations & 0x1e != 0 {
            let mut pierce = query.missile_pierce_count;
            let target_rel_x = predicted[0].wrapping_sub(search_center[0]);
            let target_rel_y = predicted[1].wrapping_sub(search_center[1]);
            let target_d2 = q12(target_rel_x, target_rel_x).wrapping_add(q12(target_rel_y, target_rel_y));
            let inverse = if target_d2 > 0x1000 { 0x1000000i32.wrapping_div(target_d2) } else { 0 };
            if target_d2 > 0x1000 {
                for (flag, relation) in [
                    (0x10, Relation::Enemy),
                    (0x08, Relation::Neutral),
                    (0x04, Relation::Ally),
                    (0x02, Relation::SameOwner),
                ] {
                    if blocking_relations & flag == 0 {
                        continue;
                    }
                    for tag2 in host.units() {
                        if tag2 == tag || tag2 == source {
                            continue;
                        }
                        if !host.relation_match(source, tag2, relation)? {
                            continue;
                        }
                        if !blocking_names.is_empty() {
                            let mut matched = false;
                            for name in &blocking_names {
                                if filter_name_matches(host, tag2, name)? {
                                    matched = true;
                                    break;
                                }
                            }
                            if !matched {
                                continue;
                            }
                        }
                        let block_pos = host.position(tag2)?;
                        let velocity = host.unit_velocity(tag2);
                        let block_pred = [
                            block_pos[0].wrapping_add(q12(query.prediction_seconds, velocity[0])),
                            block_pos[1].wrapping_add(q12(query.prediction_seconds, velocity[1])),
                        ];
                        let block_dist = {
                            let dx = block_pos[0].wrapping_sub(search_center[0]);
                            let dy = block_pos[1].wrapping_sub(search_center[1]);
                            let d2 = hots_replay_core::engine_math::sqrt(
                                q12(dx, dx).wrapping_add(q12(dy, dy)).max(0) as u32,
                            ) as i32;
                            d2.saturating_sub(host.radius(tag2)?)
                        };
                        if max_gate > 0 && block_dist > max_gate {
                            continue;
                        }
                        let rel_x = block_pred[0].wrapping_sub(search_center[0]);
                        let rel_y = block_pred[1].wrapping_sub(search_center[1]);
                        let block_d2 = q12(rel_x, rel_x).wrapping_add(q12(rel_y, rel_y));
                        if block_d2 > target_d2 {
                            continue;
                        }
                        let radius = host.radius(tag2)?.min(0x2000);
                        let reach = radius.wrapping_add(query.missile_radius);
                        if line_blocked(search_center, predicted, block_pred, reach, inverse, target_d2) {
                            if pierce == 0 {
                                return Ok(None);
                            }
                            pierce -= 1;
                        }
                    }
                }
            }
        }
        let target_is_gate = host.unit_flag(tag, "TownStructureGate")?;
        if query.flags & 4 != 0 && host.dangerous_area(source, predicted)? {
            return Ok(None);
        }
        if !target_is_gate && query.flags & 1 != 0
            && host.behind_gate(source, predicted, search_center, Relation::Enemy, max_gate)?
        {
            return Ok(None);
        }
        if !target_is_gate && query.flags & 2 != 0
            && host.behind_gate(source, predicted, search_center, Relation::Ally, max_gate)?
        {
            return Ok(None);
        }
        if is_focus {
            if score < -40960000 {
                return Ok(None);
            }
            return Ok(Some((tag, score)));
        }
        if score < *best_score {
            return Ok(None);
        }
        *best_score = score;
        Ok(Some((tag, score)))
    };

    if let Some(focus) = query.focus_target {
        if host.units().contains(&focus) {
            let mut threshold = -40960000;
            if let Some((tag, _)) = eval_candidate(focus, true, &mut threshold)? {
                return Ok(Some(tag));
            }
        }
    }
    if query.flags & 8 != 0 {
        return Ok(None);
    }
    let candidates = if let Some(link) = &query.search_tracker {
        host.tracker_targets(source, link)?
    } else {
        host.units()
    };
    let mut best_score = query.min_score;
    let mut best = None;
    for tag in candidates {
        if tag == source && !relations.self_allowed {
            continue;
        }
        if let Some((found, _)) = eval_candidate(tag, false, &mut best_score)? {
            best = Some(found);
        }
    }
    Ok(best)
}

/// A synthetic node carrying the FindBestTarget's own `Behavior` / `BehaviorRequiredCaster` properties so the
/// same comparison helper (`0xa5a080`) can be reused.
fn synthetic_behavior_node(behavior: &str, caster: Option<u32>) -> TreeNode {
    let mut attributes = vec![(
        "property".to_owned(),
        BTreeMap::from([
            ("name".to_owned(), "Behavior".to_owned()),
            ("valueSource".to_owned(), "literal".to_owned()),
            ("value".to_owned(), behavior.to_owned()),
        ]),
    )];
    if let Some(caster) = caster {
        attributes.push((
            "property".to_owned(),
            BTreeMap::from([
                ("name".to_owned(), "BehaviorRequiredCaster".to_owned()),
                ("valueSource".to_owned(), "literal".to_owned()),
                ("value".to_owned(), caster.to_string()),
            ]),
        ));
    }
    TreeNode { kind: "BehaviorFilter".to_owned(), children: Vec::new(), attributes }
}

enum Abort {
    /// A condition this port cannot decide.
    Unknown,
    Error(String),
}

impl From<String> for Abort {
    fn from(error: String) -> Self {
        Abort::Error(error)
    }
}

impl From<&str> for Abort {
    fn from(error: &str) -> Self {
        Abort::Error(error.into())
    }
}

/// Outcomes assumed for undecidable conditions while every combination is tried.
struct Assumptions {
    choices: Vec<bool>,
    cursor: usize,
}

struct Eval<'a, H: Host> {
    tree: &'a Tree,
    layout: &'a Layout,
    host: &'a mut H,
    unit: u32,
    /// Context `+0x08`: the instance's buffer.
    base: Vec<u8>,
    /// Context `+0x10` / `+0x20`: bytes of the old running region saved before a sibling initialized over them.
    save: Vec<u8>,
    saved: u32,
    /// Context `+0x28` / `+0x70`.
    running: u32,
    latch: bool,
    scope: Vec<u64>,
    assume: Option<Assumptions>,
    /// A world change happened in this pass.
    applied: bool,
    /// Context `+0x90`: target filters pushed by `FilterBehavior` (`0x1d56c80`) and the category filter
    /// (`0x1d57500`) while their child runs.
    filters: Vec<CandidateFilter<'a>>,
}

fn i32_at(bytes: &[u8], at: u32) -> i32 {
    let at = at as usize;
    i32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set_i32(bytes: &mut [u8], at: u32, value: i32) {
    let at = at as usize;
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `(a × b) >> 12` on 64 bits, truncated to 32 like the engine's `imul` / `sar` / 32-bit use.
fn q12(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 12) as i32
}

/// Squared distance of the AI nodes: each square shifted, the sum on 32 bits.
fn distance_squared([x, y]: [i32; 2], [tx, ty]: [i32; 2]) -> i32 {
    let dx = x.wrapping_sub(tx);
    let dy = y.wrapping_sub(ty);
    q12(dx, dx).wrapping_add(q12(dy, dy))
}

fn literal_flag(node: &TreeNode, key: &str) -> Result<bool, String> {
    Ok(matches!(node.property(key, Some("literal"))?, Some("true" | "1")))
}

fn literal_fixed(node: &TreeNode, key: &str) -> Result<i32, String> {
    match node.property(key, Some("literal"))? {
        None => Ok(0),
        Some(v) => hots_replay_core::catalog_value::parse_fixed(v).ok_or_else(|| format!("{key} = {v:?}")),
    }
}

/// A property naming a variable, written without a value source (outputs) or with `variable`.
fn variable_name<'n>(node: &'n TreeNode, key: &str) -> Result<Option<&'n str>, String> {
    let Some((_, attrs)) = node
        .attributes
        .iter()
        .rev()
        .find(|(tag, a)| tag == "property" && a.get("name").is_some_and(|s| s == key))
    else {
        return Ok(None);
    };
    match attrs.get("valueSource").map(String::as_str) {
        None | Some("variable") => Ok(Some(attrs.get("value").ok_or("missing property value")?)),
        Some(other) => Err(format!("{}.{key} from {other} is not ported", node.kind)),
    }
}

fn require_self(node: &TreeNode, key: &str) -> Result<(), String> {
    match node.property(key, Some("intrinsic")) {
        Ok(Some("Self")) => Ok(()),
        _ => Err(format!("{}.{key} other than Self is not ported", node.kind)),
    }
}

impl<'a, H: Host> Eval<'a, H> {
    fn frame(&self, id: u64) -> Result<&'a Frame, String> {
        let layout: &'a Layout = self.layout;
        layout
            .frames
            .get(&id)
            .ok_or_else(|| format!("unported AI node {}", self.tree.nodes[&id].kind))
    }

    /// `0x2477ad0`: restore a resumed frame from the save buffer, or save the old running bytes a fresh frame
    /// covers and initialize its variables.
    fn prologue(&mut self, frame: &Frame, init: bool) {
        let start = frame.offset;
        let end = start + frame.size;
        if !init {
            if self.saved > start {
                let hi = self.saved.min(end) as usize;
                self.base[start as usize..hi].copy_from_slice(&self.save[start as usize..hi]);
            }
            return;
        }
        let hi = self.running.min(end);
        if self.saved < hi {
            let lo = start.max(self.saved);
            if lo < hi {
                let (lo, top) = (lo as usize, hi as usize);
                self.save[lo..top].copy_from_slice(&self.base[lo..top]);
                self.saved = hi;
            }
        }
        for var in &frame.vars {
            let at = var.offset as usize;
            self.base[at..at + var.init.len()].copy_from_slice(&var.init);
        }
    }

    fn visit(&mut self, id: u64, offset: u32, init: bool) -> Result<Status, Abort> {
        if self.scope.len() >= 128 {
            return Err("0x2473510: AI tree recursion".into());
        }
        let tree: &'a Tree = self.tree;
        let frame = self.frame(id)?;
        if frame.offset != offset {
            return Err(format!("AI node {id:016x} visited off its frame").into());
        }
        self.prologue(frame, init);
        self.scope.push(id);
        let node = &tree.nodes[&id];
        let result = self.dispatch(node, frame, init).map_err(|abort| match abort {
            Abort::Error(e) => Abort::Error(format!("{}({id:016x}) {e}", node.kind)),
            unknown => unknown,
        });
        self.scope.pop();
        result
    }

    /// `0x1d64c70` / `0x1d6ef20` and the composites' loop bodies: a running child latches the running size
    /// (`+0x28` = end of its frame), a resumed child that stops ends the restores (`+0x20` = -1).
    fn call(&mut self, child: u64, offset: u32, init: bool) -> Result<Status, Abort> {
        let status = self.visit(child, offset, init)?;
        if status == Status::Running {
            if !self.latch {
                self.latch = true;
                self.running = offset + self.frame(child)?.size;
            }
        } else if !init {
            self.saved = u32::MAX;
        }
        Ok(status)
    }

    fn var(&self, name: &str) -> Result<(u32, VarKind), String> {
        for id in self.scope.iter().rev() {
            if let Some(var) = self.layout.frames.get(id).and_then(|f| f.vars.iter().find(|v| v.name == name)) {
                return Ok((var.offset, var.kind));
            }
        }
        Err(format!("unknown AI variable {name:?}"))
    }

    fn var_of(&self, node: &TreeNode, key: &str, kind: VarKind) -> Result<Option<u32>, String> {
        let Some(name) = variable_name(node, key)? else { return Ok(None) };
        let (offset, found) = self.var(name)?;
        if found != kind {
            return Err(format!("{}.{key}: {name} is {found:?}, not {kind:?}", node.kind));
        }
        Ok(Some(offset))
    }

    fn point(&self, at: u32) -> [i32; 2] {
        [i32_at(&self.base, at), i32_at(&self.base, at + 4)]
    }

    fn set_point(&mut self, at: u32, [x, y]: [i32; 2]) {
        set_i32(&mut self.base, at, x);
        set_i32(&mut self.base, at + 4, y);
    }

    fn property<'n>(&self, node: &'n TreeNode, key: &str) -> Option<&'n BTreeMap<String, String>> {
        node.attributes
            .iter()
            .rev()
            .find(|(tag, attrs)| tag == "property" && attrs.get("name").is_some_and(|s| s == key))
            .map(|(_, attrs)| attrs)
    }

    fn number_property(&self, node: &TreeNode, key: &str, default: i32) -> Result<i32, String> {
        let Some(attrs) = self.property(node, key) else { return Ok(default) };
        let value = attrs.get("value").ok_or("missing property value")?;
        match attrs.get("valueSource").map(String::as_str) {
            None | Some("literal") => {
                if value.is_empty() {
                    Ok(default)
                } else {
                    hots_replay_core::catalog_value::parse_fixed(value)
                        .ok_or_else(|| format!("{}.{key}: invalid Number {value:?}", node.kind))
                }
            }
            Some("variable") => {
                let (at, kind) = self.var(value)?;
                if kind != VarKind::Number {
                    return Err(format!("{}.{key}: {value} is {kind:?}, not Number", node.kind));
                }
                Ok(i32_at(&self.base, at))
            }
            Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
        }
    }

    fn integer_property(&self, node: &TreeNode, key: &str, default: i32) -> Result<i32, String> {
        let Some(attrs) = self.property(node, key) else { return Ok(default) };
        let value = attrs.get("value").ok_or("missing property value")?;
        match attrs.get("valueSource").map(String::as_str) {
            None | Some("literal") => {
                if value.is_empty() {
                    Ok(default)
                } else {
                    value.parse::<i32>().map_err(|_| format!("{}.{key}: invalid Integer {value:?}", node.kind))
                }
            }
            Some("variable") => {
                let (at, kind) = self.var(value)?;
                if kind != VarKind::Integer {
                    return Err(format!("{}.{key}: {value} is {kind:?}, not Integer", node.kind));
                }
                Ok(i32_at(&self.base, at))
            }
            Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
        }
    }

    fn bool_property(&self, node: &TreeNode, key: &str, default: bool) -> Result<bool, String> {
        let Some(attrs) = self.property(node, key) else { return Ok(default) };
        let value = attrs.get("value").map(String::as_str).unwrap_or("");
        match attrs.get("valueSource").map(String::as_str) {
            None | Some("literal") => Ok(match value {
                "" => default,
                "true" | "1" => true,
                "false" | "0" => false,
                other => return Err(format!("{}.{key}: invalid Boolean {other:?}", node.kind)),
            }),
            Some("variable") => {
                let (at, kind) = self.var(value)?;
                if kind != VarKind::Boolean {
                    return Err(format!("{}.{key}: {value} is {kind:?}, not Boolean", node.kind));
                }
                Ok(self.base[at as usize] != 0)
            }
            Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
        }
    }

    fn string_property(&self, node: &TreeNode, key: &str) -> Result<Option<String>, String> {
        let Some(attrs) = self.property(node, key) else { return Ok(None) };
        let value = attrs.get("value").ok_or("missing property value")?;
        match attrs.get("valueSource").map(String::as_str) {
            None | Some("literal") => Ok(Some(value.clone())),
            Some("variable") => {
                let (at, kind) = self.var(value)?;
                if kind != VarKind::Unit {
                    return Err(format!("{}.{key}: {value} is {kind:?}, not Unit", node.kind));
                }
                Ok(Some(i32_at(&self.base, at).to_string()))
            }
            Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
        }
    }

    fn point_property(&self, node: &TreeNode, key: &str, default: [i32; 2]) -> Result<[i32; 2], String> {
        let Some(attrs) = self.property(node, key) else { return Ok(default) };
        let value = attrs.get("value").ok_or("missing property value")?;
        match attrs.get("valueSource").map(String::as_str) {
            None | Some("literal") => {
                if value.is_empty() || value == "0,0" {
                    Ok([0, 0])
                } else {
                    let parts: Vec<_> = value.split(',').map(str::trim).collect();
                    if parts.len() != 2 {
                        return Err(format!("{}.{key}: unsupported Point literal {value:?}", node.kind));
                    }
                    let coord = |s: &str| {
                        hots_replay_core::catalog_value::parse_fixed(s)
                            .ok_or_else(|| format!("{}.{key}: invalid Point coordinate {s:?}", node.kind))
                    };
                    Ok([coord(parts[0])?, coord(parts[1])?])
                }
            }
            Some("variable") => {
                let (at, kind) = self.var(value)?;
                if kind != VarKind::Point {
                    return Err(format!("{}.{key}: {value} is {kind:?}, not Point", node.kind));
                }
                Ok(self.point(at))
            }
            Some("intrinsic") => match value.as_str() {
                "Self" | "SelfPos" => self.host.position(self.unit),
                other => Err(format!("{}.{key}: unsupported Point intrinsic {other:?}", node.kind)),
            },
            Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
        }
    }

    fn unit_property(&self, node: &TreeNode, key: &str, default_self: bool) -> Result<Option<u32>, String> {
        let Some(attrs) = self.property(node, key) else { return Ok(None) };
        let value = attrs.get("value").ok_or("missing property value")?;
        match attrs.get("valueSource").map(String::as_str) {
            None | Some("literal") => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    value.parse::<u32>().map(|tag| (tag != 0).then_some(tag)).map_err(|_| {
                        format!("{}.{key}: literal Unit {value:?} is not a tag", node.kind)
                    })
                }
            }
            Some("variable") => {
                let (at, kind) = self.var(value)?;
                if kind != VarKind::Unit {
                    return Err(format!("{}.{key}: {value} is {kind:?}, not Unit", node.kind));
                }
                let tag = i32_at(&self.base, at) as u32;
                Ok((tag != 0).then_some(tag))
            }
            Some("intrinsic") => match value.as_str() {
                "Self" if default_self => Ok(Some(self.unit)),
                "Self" => Ok(Some(self.unit)),
                other => Err(format!("{}.{key}: unsupported Unit intrinsic {other:?}", node.kind)),
            },
            Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
        }
    }

    /// The context fields `+0x9c = 1, +0x98 = 0` set by `0x1cf1690`; no tree handler writes `+0x98`, so the
    /// `move_flag` argument of `Attack`/`MoveToPoint`/`MoveToUnit` is false in the traced evaluations.
    fn move_flag(&self) -> bool {
        false
    }

    fn read_unit_variable(&self, node: &TreeNode, key: &str) -> Result<Option<u32>, String> {
        let Some(at) = self.var_of(node, key, VarKind::Unit)? else { return Ok(None) };
        let tag = i32_at(&self.base, at) as u32;
        Ok((tag != 0).then_some(tag))
    }

    fn unknown(&mut self) -> Result<bool, Abort> {
        let Some(assume) = &mut self.assume else { return Err(Abort::Unknown) };
        if assume.cursor == assume.choices.len() {
            assume.choices.push(false);
        }
        assume.cursor += 1;
        Ok(assume.choices[assume.cursor - 1])
    }

    fn effect(&mut self) -> Result<(), Abort> {
        if self.assume.is_some() {
            return Err("a world change under an undecided condition".into());
        }
        self.applied = true;
        Ok(())
    }

    fn dispatch(&mut self, node: &'a TreeNode, frame: &Frame, init: bool) -> Result<Status, Abort> {
        use Status::*;
        let at = frame.offset as usize;
        let child_offset = frame.offset + frame.size;
        match node.kind.as_str() {
            // 0x1d69da0 Select (runs on past successes), 0x1d54570 And, 0x1d68d50 Or. The local byte keeps the
            // running child's index (0xff when initialized); a child is fresh unless it is that index.
            kind @ ("Select" | "And" | "Or") => {
                node.accepts(&[])?;
                if init {
                    self.base[at] = 0xff;
                }
                for (i, &child) in node.children.iter().enumerate() {
                    let fresh = i32::from(self.base[at] as i8) != i as i32;
                    match self.call(child, child_offset, fresh)? {
                        Running => {
                            self.base[at] = i as u8;
                            return Ok(Running);
                        }
                        Failure if kind == "And" => return Ok(Failure),
                        Success if kind == "Or" => return Ok(Success),
                        _ => {}
                    }
                }
                Ok(if kind == "And" { Success } else { Failure })
            }
            // 0x1d64ba0: condition fresh unless the byte is 0; branch 1 on success, 2 otherwise.
            "IfElse" => {
                node.accepts(&[])?;
                if init {
                    self.base[at] = 0xff;
                }
                let Some(&condition) = node.children.first() else { return Ok(Success) };
                let fresh = self.base[at] != 0;
                let result = self.call(condition, child_offset, fresh)?;
                if result == Running {
                    self.base[at] = 0;
                    return Ok(Running);
                }
                let branch = if result == Success { 1 } else { 2 };
                let Some(&child) = node.children.get(branch) else { return Ok(Success) };
                let fresh = self.base[at] != branch as u8;
                let result = self.call(child, child_offset, fresh)?;
                if result == Running {
                    self.base[at] = branch as u8;
                }
                Ok(result)
            }
            // 0x1d57500 pushes the category filter object (callback 0x1d57400) on context +0x90 and returns
            // its only child's result (no child: success).
            "FilterBehaviorCategory" => {
                node.accepts(&["Categories", "RequiredCategories", "ExcludeCategories"])?;
                self.filters.push(CandidateFilter::Categories(node));
                let result = match node.children[..] {
                    [] => Ok(Success),
                    [child] => self.call(child, child_offset, init),
                    _ => Err("FilterBehaviorCategory with several children".into()),
                };
                self.filters.pop();
                result
            }
            // 0x1d56c80 returns 0 for a missing behavior. Otherwise it pushes the target filter callback
            // 0x1d56a40 on context +0x90 and returns its child's result.
            "FilterBehavior" => {
                node.accepts(&[
                    "Behavior", "BehaviorRequiredCaster", "StackCount", "StackComparison", "TimeRemaining",
                    "TimeRemainingComparison",
                ])?;
                if node.property("Behavior", Some("literal"))?.is_none_or(|s| s.is_empty()) {
                    return Ok(Failure);
                }
                self.filters.push(CandidateFilter::Behavior(node));
                let result = match node.children[..] {
                    [] => Ok(Success),
                    [child] => self.call(child, child_offset, init),
                    _ => Err("FilterBehavior child layout".into()),
                };
                self.filters.pop();
                result
            }
            // 0x1d5b470: build the search context (1d77c10 -> 1d7a4f0 / 1d7a460 / 1d7a2f0 / 1d7a440 /
            // 1d7a270), run 1d79490, write OutputTarget on success and optionally evaluate one child.
            "FindBestTarget" => {
                node.accepts(&[
                    "UnitType", "TargetTypes", "RequiredTypes", "ExcludeTypes", "PredictionSeconds",
                    "PredictionMissileSpeed", "MissileRadius", "MissilePierceCount", "TargetBlockingTypes",
                    "FilterTargetsBehindGate", "FilterTargetsBehindAllyGate", "FilterTargetsInDangerousArea",
                    "RequireSameLaneForStructures", "BumpMaxDistanceToWeaponRange",
                    "AddUnitRadiusToMaxTargetDistance", "SearchBehaviorTracker", "SearchCenter", "ClipCenter",
                    "ClipRadius", "PreferredPoint", "PreferredPointFactor", "MinTargetDistance",
                    "MaxTargetDistance", "DistanceFactor", "MinLifeFraction", "MaxLifeFraction",
                    "LifeFractionFactor", "MinAIEvaluationFactor", "MinScore", "Behavior",
                    "BehaviorRequiredCaster", "FocusTarget", "OnlyFocusTarget", "OutputTarget",
                ])?;
                let flag_text = |key: &str, default: &str| -> Result<Vec<String>, String> {
                    let Some(attrs) = self.property(node, key) else { return Ok(split_names(default)) };
                    match attrs.get("valueSource").map(String::as_str) {
                        None | Some("literal") => Ok(split_names(attrs.get("value").map(String::as_str).unwrap_or(""))),
                        Some(other) => Err(format!("{}.{key}: unsupported value source {other:?}", node.kind)),
                    }
                };
                let mut flags = 0u8;
                if self.bool_property(node, "FilterTargetsBehindGate", false)? { flags |= 1; }
                if self.bool_property(node, "FilterTargetsBehindAllyGate", false)? { flags |= 2; }
                if self.bool_property(node, "FilterTargetsInDangerousArea", false)? { flags |= 4; }
                if self.bool_property(node, "OnlyFocusTarget", false)? { flags |= 8; }
                let add_radius = if let Some(attrs) = self.property(node, "AddUnitRadiusToMaxTargetDistance") {
                    let value = attrs.get("value").ok_or("missing AddUnitRadiusToMaxTargetDistance")?;
                    match attrs.get("valueSource").map(String::as_str) {
                        Some("intrinsic") if value == "Self" => AddRadius::SelfUnit,
                        Some("variable") => {
                            let (at, kind) = self.var(value)?;
                            if kind != VarKind::Unit {
                                return Err("AddUnitRadiusToMaxTargetDistance is not a Unit variable".into());
                            }
                            let tag = i32_at(&self.base, at) as u32;
                            if tag == 0 { AddRadius::None } else { AddRadius::Unit(tag) }
                        }
                        _ if value.is_empty() => AddRadius::None,
                        other => {
                            return Err(format!(
                                "FindBestTarget.AddUnitRadiusToMaxTargetDistance {other:?} {value:?} is not ported"
                            )
                            .into())
                        }
                    }
                } else {
                    AddRadius::None
                };
                let output_target = self.var_of(node, "OutputTarget", VarKind::Unit)?;
                let max_dist = self.number_property(node, "MaxTargetDistance", 0)?;
                let min_dist = self.number_property(node, "MinTargetDistance", 0)?;
                let min_score = match self.number_property(node, "MinScore", 0)? {
                    0 => -40960000,
                    value => value,
                };
                let behavior = self.property(node, "Behavior").and_then(|attrs| {
                    (attrs.get("valueSource").map(String::as_str) == Some("literal"))
                        .then(|| attrs.get("value").cloned())
                        .flatten()
                }).filter(|s| !s.is_empty());
                if self.property(node, "Behavior").is_some() && behavior.is_none() {
                    return Err("FindBestTarget.Behavior needs a non-empty literal".into());
                }
                let difficulty = self.host.ai_difficulty(self.unit)?;
                let prediction_seconds = if difficulty >= 0xd {
                    self.number_property(node, "PredictionSeconds", 0)?.wrapping_shl(4)
                } else {
                    0
                };
                let prediction_missile_speed = if difficulty >= 0xd {
                    let raw = self.number_property(node, "PredictionMissileSpeed", 0)?;
                    ((i64::from(raw) << 8) >> 12) as i32
                } else {
                    0
                };
                let query = TargetQuery {
                    target_types: flag_text("TargetTypes", "Minion,Heroic,Summoned,AITargetableStructure")?,
                    required_types: flag_text("RequiredTypes", "")?,
                    exclude_types: flag_text("ExcludeTypes", "Benign,Dead,Invulnerable,Missile,Stasis")?,
                    blocking_types: flag_text("TargetBlockingTypes", "")?,
                    prediction_seconds,
                    prediction_missile_speed,
                    missile_radius: self.number_property(node, "MissileRadius", 0x200)?,
                    missile_pierce_count: self.integer_property(node, "MissilePierceCount", 0)?,
                    min_dist,
                    max_dist,
                    distance_factor: self.number_property(node, "DistanceFactor", 0)?,
                    min_life: self.number_property(node, "MinLifeFraction", 0)?,
                    max_life: self.number_property(node, "MaxLifeFraction", 0)?,
                    life_factor: self.number_property(node, "LifeFractionFactor", 0)?,
                    min_eval_factor: self.number_property(node, "MinAIEvaluationFactor", 0)?,
                    min_score,
                    clip_center: self.point_property(node, "ClipCenter", [0, 0])?,
                    clip_radius: self.number_property(node, "ClipRadius", 0)?,
                    preferred_point: self.point_property(node, "PreferredPoint", [0, 0])?,
                    preferred_factor: match self.property(node, "PreferredPointFactor") {
                        Some(_) => self.number_property(node, "PreferredPointFactor", 0x1000)?,
                        None => 0x1000,
                    },
                    search_center: self.point_property(node, "SearchCenter", [0, 0])?,
                    flags,
                    require_same_lane: self.bool_property(node, "RequireSameLaneForStructures", false)?,
                    bump_max_to_weapon: self.bool_property(node, "BumpMaxDistanceToWeaponRange", false)?,
                    add_radius,
                    unit_type: self.string_property(node, "UnitType")?.filter(|s| !s.is_empty()),
                    behavior,
                    behavior_caster: if self.property(node, "BehaviorRequiredCaster").is_some() {
                        self.unit_property(node, "BehaviorRequiredCaster", false)?
                    } else {
                        None
                    },
                    focus_target: self.unit_property(node, "FocusTarget", false)?,
                    search_tracker: self
                        .string_property(node, "SearchBehaviorTracker")?
                        .filter(|s| !s.is_empty()),
                };
                let filters = self.filters.clone();
                let found = self.host.find_best_target(self.unit, &query, &filters)?;
                let Some(tag) = found else { return Ok(Failure) };
                if let Some(at) = output_target {
                    set_i32(&mut self.base, at, tag as i32);
                }
                match node.children[..] {
                    [] => Ok(Success),
                    [child] => self.call(child, child_offset, init),
                    _ => Err("FindBestTarget with several children".into()),
                }
            }
            "UnitHasBehavior" => {
                node.accepts(&[
                    "Unit", "Behavior", "StackCount", "StackComparison", "TimeRemaining",
                    "TimeRemainingComparison",
                ])?;
                require_self(node, "Unit")?;
                let pass = self.host.has_behavior(self.unit, node)?;
                if !pass {
                    return Ok(Failure);
                }
                match node.children[..] {
                    [] => Ok(Success),
                    [child] => self.call(child, child_offset, init),
                    _ => Err("UnitHasBehavior with several children".into()),
                }
            }
            "UnitTargetFilter" => {
                node.accepts(&["Target", "Filters"])?;
                require_self(node, "Target")?;
                let filters = node.property("Filters", Some("literal"))?.unwrap_or("");
                let pass = match self.host.target_filter(self.unit, filters)? {
                    Some(pass) => pass,
                    None => self.unknown()?,
                };
                if !pass {
                    return Ok(Failure);
                }
                match node.children[..] {
                    [] => Ok(Success),
                    [child] => self.call(child, child_offset, init),
                    _ => Err("UnitTargetFilter with several children".into()),
                }
            }
            // 0x1d54670: resolve the attack ability/weapon, decode TargetUnit and issue/refresh the attack
            // order; an invulnerable target is approached to weapon range and held.
            "Attack" => {
                node.accepts(&["TargetUnit"])?;
                let Some(weapon_range) = self.host.attack_ready(self.unit)? else {
                    return Ok(Failure);
                };
                let target = self.unit_property(node, "TargetUnit", false)?;
                let target_live = match target {
                    Some(tag) if self.host.units().contains(&tag) => {
                        !self.host.unit_filter_bit(tag, "Dead")?
                    }
                    _ => false,
                };
                if !target_live {
                    return Ok(if init { Failure } else { Success });
                }
                let target = target.unwrap();
                let target_pos = self.host.position(target)?;
                if self.host.unit_filter_bit(target, "Invulnerable")? {
                    let self_pos = self.host.position(self.unit)?;
                    let dist_sq = distance_squared(self_pos, target_pos);
                    let radii = self.host.radius(self.unit)?.wrapping_add(self.host.radius(target)?);
                    let reach = radii.wrapping_add(weapon_range);
                    let range_sq = q12(reach, reach);
                    self.effect()?;
                    let _ = self.host.ai_move(self.unit, target_pos, dist_sq, range_sq, false, self.move_flag())?;
                    return Ok(Running);
                }
                self.effect()?;
                Ok(if self.host.attack_target(self.unit, target, self.move_flag())? {
                    Running
                } else {
                    Failure
                })
            }
            // 0x1d685e0: MoveToUnit.
            "MoveToUnit" => {
                node.accepts(&[
                    "Target", "Acquire", "HoldIfInRange", "FailIfUnpathable", "StartRange", "StopRange",
                    "Active", "Urgent",
                ])?;
                if !node.children.is_empty() {
                    return Err("MoveToUnit with children".into());
                }
                let active_at = self.var_of(node, "Active", VarKind::Boolean)?;
                let active = active_at.is_some_and(|at| self.base[at as usize] != 0);
                let target = self.unit_property(node, "Target", true)?;
                let Some(target) = target.filter(|tag| self.host.units().contains(tag)) else {
                    if let Some(at) = active_at { self.base[at as usize] = 0; }
                    return Ok(Failure);
                };
                let acquire = self.bool_property(node, "Acquire", false)?;
                let hold = self.bool_property(node, "HoldIfInRange", false)?;
                let fail_unpathable = self.bool_property(node, "FailIfUnpathable", false)?;
                let self_pos = self.host.position(self.unit)?;
                let target_pos = self.host.position(target)?;
                let radii = self.host.radius(self.unit)?.wrapping_add(self.host.radius(target)?);
                let start = self.number_property(node, "StartRange", 0)?.wrapping_add(radii);
                let stop = self.number_property(node, "StopRange", 0)?.wrapping_add(radii);
                let dist_sq = distance_squared(self_pos, target_pos);
                if dist_sq < q12(stop, stop) || (!active && dist_sq < q12(start, start)) {
                    if let Some(at) = active_at { self.base[at as usize] = 0; }
                    if !hold {
                        return Ok(Success);
                    }
                    self.effect()?;
                    let _ = self.host.ai_move(self.unit, self_pos, 0, 0, acquire, self.move_flag())?;
                    return Ok(Running);
                }
                if fail_unpathable && !self.host.pathable(self.unit, target_pos)? {
                    if let Some(at) = active_at { self.base[at as usize] = 0; }
                    return Ok(Failure);
                }
                self.effect()?;
                if self.host.ai_move(self.unit, target_pos, dist_sq, 0, acquire, self.move_flag())? {
                    if let Some(at) = active_at { self.base[at as usize] = 1; }
                    Ok(Running)
                } else {
                    if let Some(at) = active_at { self.base[at as usize] = 0; }
                    Ok(Failure)
                }
            }
            // 0x1d53d60: resolve the ability/target and enqueue/update the AI cast order.
            "AbilityEnqueue" => {
                node.accepts(&[
                    "Ability", "TargetUnit", "TargetPoint", "VectorEndPoint", "UseMaxRange",
                    "DoNotThrottle", "PredictionSeconds", "PredictionMissileSpeed",
                ])?;
                let ability = node
                    .property("Ability", Some("literal"))?
                    .unwrap_or("")
                    .to_owned();
                if ability.is_empty() {
                    return Err("AbilityEnqueue without Ability".into());
                }
                let target_unit = self.unit_property(node, "TargetUnit", false)?;
                let has_point = self.property(node, "TargetPoint")
                    .is_some_and(|a| a.get("value").is_some_and(|v| !v.is_empty()));
                let target_point = if has_point {
                    Some(self.point_property(node, "TargetPoint", [0, 0])?)
                } else {
                    None
                };
                let vector_end_point = if self.property(node, "VectorEndPoint")
                    .is_some_and(|a| a.get("value").is_some_and(|v| !v.is_empty()))
                {
                    Some(self.point_property(node, "VectorEndPoint", [0, 0])?)
                } else {
                    None
                };
                let request = AbilityRequest {
                    ability,
                    target_unit,
                    target_point,
                    vector_end_point,
                    use_max_range: self.bool_property(node, "UseMaxRange", false)?,
                    do_not_throttle: self.bool_property(node, "DoNotThrottle", false)?,
                    prediction_seconds: self.number_property(node, "PredictionSeconds", 0)?,
                    prediction_missile_speed: self.number_property(node, "PredictionMissileSpeed", 0)?,
                };
                self.effect()?;
                if !self.host.ability_enqueue(self.unit, &request)? {
                    return Ok(Failure);
                }
                match node.children[..] {
                    [] => Ok(Success),
                    [child] => self.call(child, child_offset, init),
                    _ => Err("AbilityEnqueue with several children".into()),
                }
            }
            "UnitDistance" => self.unit_distance(node),
            "MoveToPoint" => self.move_to_point(node),
            "UpdateLaneVariables" => self.update_lane_variables(node, child_offset, init),
            kind => Err(format!("unported AI node {kind}").into()),
        }
    }

    /// `0x1d6b910`: `Unit` (+8) to `Point` (+0xc) against `MinRange` / `MaxRange` (+0x14 / +0x18, each plus the
    /// unit's radius), with the latch `AlreadyActive` (+0x10), `Invert` (+0x20) and `OutputDistance` (+0x1c).
    fn unit_distance(&mut self, node: &TreeNode) -> Result<Status, Abort> {
        node.accepts(&["Unit", "Point", "AlreadyActive", "MinRange", "MaxRange", "Invert", "OutputDistance"])?;
        require_self(node, "Unit")?;
        let point_at = self.var_of(node, "Point", VarKind::Point)?.ok_or("UnitDistance without a point")?;
        let point = self.point(point_at);
        if point == [0, 0] {
            return Ok(Status::Failure);
        }
        let radius = self.host.radius(self.unit)?;
        let min = literal_fixed(node, "MinRange")?.wrapping_add(radius);
        let max = literal_fixed(node, "MaxRange")?.wrapping_add(radius);
        let invert = literal_flag(node, "Invert")?;
        let d2 = distance_squared(self.host.position(self.unit)?, point);
        let within_min = d2 <= q12(min, min);
        let pass = match self.var_of(node, "AlreadyActive", VarKind::Boolean)? {
            Some(active) => {
                if within_min {
                    self.base[active as usize] = u8::from(!invert);
                } else if d2 > q12(max, max) {
                    self.base[active as usize] = u8::from(invert);
                }
                self.base[active as usize] != 0
            }
            None => invert != within_min,
        };
        if !pass {
            return Ok(Status::Failure);
        }
        if let Some(out) = self.var_of(node, "OutputDistance", VarKind::Number)? {
            set_i32(&mut self.base, out, hots_replay_core::engine_math::sqrt(d2 as u32) as i32);
        }
        match node.children[..] {
            [] => Ok(Status::Success),
            _ => Err("UnitDistance with children is not ported".into()),
        }
    }

    /// `0x1d68180`. `Target` (+0x18) (0, 0) fails. Outside the stop range (and the start range unless the
    /// `Active` variable is set) `0x1d75490` issues the move: running, or failure when it refuses. Inside it
    /// succeeds, or with `HoldIfInRange` holds at the unit's own point.
    fn move_to_point(&mut self, node: &TreeNode) -> Result<Status, Abort> {
        use Status::*;
        node.accepts(&[
            "Target", "Acquire", "HoldIfInRange", "FailIfUnpathable", "IgnoreUnitRadius", "StartRange",
            "StopRange", "Active",
        ])?;
        if !node.children.is_empty() {
            return Err("MoveToPoint with children".into());
        }
        let active_at = self.var_of(node, "Active", VarKind::Boolean)?;
        let active = active_at.is_some_and(|at| self.base[at as usize] != 0);
        let target = self.point_property(node, "Target", [0, 0])?;
        if target == [0, 0] {
            return Ok(Failure);
        }
        let acquire = self.bool_property(node, "Acquire", false)?;
        let hold = self.bool_property(node, "HoldIfInRange", false)?;
        let fail_unpathable = self.bool_property(node, "FailIfUnpathable", false)?;
        let ignore_radius = self.bool_property(node, "IgnoreUnitRadius", false)?;
        let self_pos = self.host.position(self.unit)?;
        let extra = if ignore_radius { 0 } else { self.host.radius(self.unit)? };
        let start = self.number_property(node, "StartRange", 0)?.wrapping_add(extra);
        let stop = self.number_property(node, "StopRange", 0)?.wrapping_add(extra);
        let d2 = distance_squared(self_pos, target);
        if d2 <= q12(stop, stop) || (!active && d2 <= q12(start, start)) {
            if let Some(at) = active_at { self.base[at as usize] = 0; }
            if !hold {
                return Ok(Success);
            }
            self.effect()?;
            let _ = self.host.ai_move(self.unit, self_pos, 0, 0, acquire, self.move_flag())?;
            return Ok(Running);
        }
        if fail_unpathable && !self.host.pathable(self.unit, target)? {
            if let Some(at) = active_at { self.base[at as usize] = 0; }
            return Ok(Failure);
        }
        self.effect()?;
        if self.host.ai_move(self.unit, target, d2, 0, acquire, self.move_flag())? {
            if let Some(at) = active_at { self.base[at as usize] = 1; }
            Ok(Running)
        } else {
            if let Some(at) = active_at { self.base[at as usize] = 0; }
            Ok(Failure)
        }
    }

    /// `0x1d6e6f0` UpdateLaneVariables: `LaneIndex` (+8), `NextWaypointIndex` (+0xc), `NextWaypoint` (+0x10),
    /// `MinRangeToWaypoint` (+0x14), `BattleStandard` (+0x18).
    fn update_lane_variables(&mut self, node: &TreeNode, child_offset: u32, init: bool) -> Result<Status, Abort> {
        use Status::*;
        node.accepts(&["LaneIndex", "NextWaypointIndex", "NextWaypoint", "MinRangeToWaypoint", "BattleStandard"])?;
        let lane_at = self.var_of(node, "LaneIndex", VarKind::Integer)?.ok_or("no LaneIndex")?;
        let index_at = self.var_of(node, "NextWaypointIndex", VarKind::Integer)?.ok_or("no NextWaypointIndex")?;
        let next_at = self.var_of(node, "NextWaypoint", VarKind::Point)?.ok_or("no NextWaypoint")?;
        let standard_at = self.var_of(node, "BattleStandard", VarKind::Point)?.ok_or("no BattleStandard")?;
        let unit = self.unit;
        let [px, py] = self.host.position(unit)?;
        let lanes = self.host.lane_count()?;
        let lane_cv = self.host.int_constant("libCore_ge_CustomValueIndexes_LaneIndex")? as u32;
        let index_cv = self.host.int_constant("libCore_ge_CustomValueIndexes_NextWaypointIndex")? as u32;
        let lane = i32_at(&self.base, lane_at) as u32;
        if lane >= lanes {
            // The lane and the next waypoint from the custom values the spawn script set ((index + 1) << 12);
            // without them 0x1d379d0 / 0x1d37d70 search the closest lane and waypoint.
            let lane = match self.host.custom_value(unit, lane_cv) {
                Some(value) if value != 0 => (value as u32 >> 12).wrapping_sub(1),
                _ => return Err("0x1d379d0 closest lane search is not ported".into()),
            };
            if lane >= lanes {
                return Ok(Failure);
            }
            set_i32(&mut self.base, lane_at, lane as i32);
            let points = self.host.lane_waypoints(lane)?;
            let index = match self.host.custom_value(unit, index_cv) {
                Some(value) if value != 0 => (value as u32 >> 12).wrapping_sub(1),
                _ => return Err("0x1d37d70 closest waypoint search is not ported".into()),
            };
            if index as usize >= points.len() {
                return Ok(Failure);
            }
            set_i32(&mut self.base, index_at, index as i32);
            self.set_point(next_at, points[index as usize]);
            self.set_point(standard_at, points[index as usize]);
            return self.lane_child(node, child_offset, init);
        }
        let points = self.host.lane_waypoints(lane)?;
        let count = points.len() as u32;
        let current = i32_at(&self.base, index_at) as u32;
        if current >= count {
            return Ok(Failure);
        }
        let side_bit = self.host.lane_side_bit(unit)?;
        let step: u32 = if side_bit { 1 } else { u32::MAX };
        let last = count.wrapping_sub(1);
        let clamped = if (last as i32) <= 0 { 0 } else { last };
        // The other end of the lane, one waypoint short of the last.
        let far = if !side_bit {
            clamped.min(1)
        } else if (clamped.wrapping_sub(1) as i32) <= 0 {
            0
        } else {
            clamped - 1
        };
        let behind = far.wrapping_sub(step);
        let behind = if (behind as i32) <= 0 { 0 } else { behind };
        let limit = behind.min(last);
        // The battle standard: the unit's projection onto the lane around the next waypoint.
        let mut previous = current.wrapping_sub(step);
        let mut next = current;
        let mut scale = 0x1000;
        if previous < count {
            let mut mode = 0i32;
            loop {
                let b = points[next as usize];
                let a = points[previous as usize];
                let (dx, dy) = (b[0].wrapping_sub(a[0]), b[1].wrapping_sub(a[1]));
                if mode != 1 {
                    let from_a = q12(py.wrapping_sub(a[1]), dy).wrapping_add(q12(px.wrapping_sub(a[0]), dx));
                    if from_a < 0 {
                        previous = previous.wrapping_sub(step);
                        next = next.wrapping_sub(step);
                        if previous >= count {
                            let p = points[next as usize];
                            self.set_point(standard_at, p);
                            break;
                        }
                        mode = -1;
                        continue;
                    }
                    if mode == 0 {
                        mode = 1;
                    }
                }
                let from_b = q12(py.wrapping_sub(b[1]), dy).wrapping_add(q12(px.wrapping_sub(b[0]), dx));
                if from_b <= 0 {
                    let length = q12(dy, dy).wrapping_add(q12(dx, dx));
                    if length <= 0x29 {
                        self.set_point(standard_at, b);
                        break;
                    }
                    let along = q12(py.wrapping_sub(a[1]), dy).wrapping_add(q12(px.wrapping_sub(a[0]), dx));
                    let t = ((i64::from(along) << 12) / i64::from(length)) as i32;
                    let p = [q12(dx, t).wrapping_add(a[0]), q12(t, dy).wrapping_add(a[1])];
                    self.set_point(standard_at, p);
                    break;
                }
                if mode == -1 {
                    self.set_point(standard_at, b);
                    break;
                }
                previous = previous.wrapping_add(step);
                next = next.wrapping_add(step);
                scale = 0x9000;
                if next >= count {
                    let p = points[previous as usize];
                    self.set_point(standard_at, p);
                    break;
                }
            }
        } else {
            self.set_point(standard_at, points[current as usize]);
        }
        // Close to the old next waypoint (within MinRangeToWaypoint, three times that when the standard passed
        // it) the index steps on.
        let old_next = self.point(next_at);
        let reach = literal_fixed(node, "MinRangeToWaypoint")?;
        let threshold = q12(q12(reach, reach), scale);
        let mut index = current;
        if distance_squared([px, py], old_next) < threshold {
            let stepped = step.wrapping_add(current);
            index = if stepped < count { stepped } else { current };
        }
        let (at, far_end) = ((index << 12) as i32, (limit << 12) as i32);
        let toward = match at.cmp(&far_end) {
            std::cmp::Ordering::Less => step.wrapping_neg() as i32,
            std::cmp::Ordering::Greater => step as i32,
            std::cmp::Ordering::Equal => 0,
        };
        if toward > 0 {
            // Past the far end: 0x1d381d0 and the other side's structure list (+0x18, index +0x40).
            return Err("0x1d6e6f0 past the lane's far end needs the lane structure lists".into());
        }
        if index != current {
            set_i32(&mut self.base, index_at, index as i32);
            self.set_point(next_at, points[index as usize]);
            self.effect()?;
            self.host.set_custom_value(unit, index_cv, ((index + 1) << 12) as i32);
            let merc = self.host.int_constant("libCore_ge_CustomValueIndexes_MercLanerGroupIndex")? as u32;
            if self.host.custom_value(unit, merc).is_some_and(|v| v != 0) {
                return Err("0x13cd620 merc laner group update is not ported".into());
            }
        }
        self.lane_child(node, child_offset, init)
    }

    /// `0x1d6ef20`: the only child, or success.
    fn lane_child(&mut self, node: &TreeNode, child_offset: u32, init: bool) -> Result<Status, Abort> {
        match node.children[..] {
            [] => Ok(Status::Success),
            [child] => self.call(child, child_offset, init),
            _ => Err("UpdateLaneVariables with several children".into()),
        }
    }

    /// `0x2473510`: the root is fresh when the instance did not run.
    fn root(&mut self) -> Result<Status, Abort> {
        let root = self.tree.root.ok_or("AI tree without a root")?;
        let init = self.running == 0;
        self.saved = 0;
        self.latch = false;
        let status = self.visit(root, 0, init)?;
        if status == Status::Running && !self.latch {
            self.latch = true;
            self.running = self.frame(root)?.size;
        }
        Ok(status)
    }
}

/// `0x1cf1690`: one evaluation of an instance. A condition this port cannot decide is accepted only when every
/// outcome leaves the world unchanged and the tree not running.
pub(super) fn evaluate<H: Host>(
    tree: &Tree,
    layout: &Layout,
    instance: &mut Instance,
    host: &mut H,
    unit: u32,
) -> Result<(), String> {
    if instance.locals.len() < layout.capacity() {
        instance.locals.resize(layout.capacity(), 0);
    }
    let (start, start_running) = (instance.locals.clone(), instance.running);
    let run = |host: &mut H, assume: Option<Assumptions>| {
        let mut eval = Eval {
            tree,
            layout,
            host,
            unit,
            base: start.clone(),
            save: vec![0; start.len()],
            saved: 0,
            running: start_running,
            latch: false,
            scope: Vec::new(),
            assume,
            applied: false,
            filters: Vec::new(),
        };
        let result = eval.root();
        (result, eval.base, eval.running, eval.applied, eval.assume)
    };
    let (result, base, running, applied, _) = run(host, None);
    match result {
        Ok(status) => {
            instance.locals = base;
            instance.running = if status == Status::Running { running } else { 0 };
            Ok(())
        }
        Err(Abort::Error(e)) => Err(e),
        Err(Abort::Unknown) if applied => Err("an undecided AI condition after a world change".into()),
        Err(Abort::Unknown) => {
            let mut prefix: Vec<bool> = Vec::new();
            let mut first = None;
            loop {
                let (result, base, _, _, assume) = run(host, Some(Assumptions { choices: prefix.clone(), cursor: 0 }));
                let status = match result {
                    Ok(status) => status,
                    Err(Abort::Error(e)) => return Err(e),
                    Err(Abort::Unknown) => unreachable!("assumptions decide every condition"),
                };
                if status == Status::Running {
                    return Err("an undecided AI condition with a running outcome".into());
                }
                first.get_or_insert(base);
                // The next combination: flip the last false choice, drop the ones after it.
                let mut choices = assume.map(|a| a.choices).unwrap_or_default();
                while choices.last() == Some(&true) {
                    choices.pop();
                }
                match choices.last_mut() {
                    Some(last) => *last = true,
                    None => break,
                }
                if choices.len() > 8 {
                    return Err("too many undecided AI conditions".into());
                }
                prefix = choices;
            }
            instance.locals = first.expect("one combination ran");
            instance.running = 0;
            Ok(())
        }
    }
}

/// `0x1cef9f0`: the bytes an instance with a running size gives the sync word `+0xd4`. From the root it hashes
/// each node's callback data (a composite: its index byte, which picks the child to follow; a negative index or a
/// leaf ends the walk; a single child is followed as child 0) and then its declared variables at their widths,
/// so the alignment padding inside the frames is not hashed.
pub(super) fn bank(tree: &Tree, layout: &Layout, instance: &Instance) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut id = tree.root?;
    for _ in 0..128 {
        let node = tree.nodes.get(&id)?;
        let frame = layout.frames.get(&id)?;
        let mut child = 0i32;
        if matches!(node.kind.as_str(), "Select" | "And" | "Or" | "IfElse") {
            let index = *instance.locals.get(frame.offset as usize)?;
            bytes.push(index);
            child = i32::from(index as i8);
        }
        for var in &frame.vars {
            let at = var.offset as usize;
            bytes.extend(instance.locals.get(at..at + var.init.len())?);
        }
        match node.children.len() {
            0 => return Some(bytes),
            1 => {}
            _ if child < 0 => return Some(bytes),
            _ => {}
        }
        id = *node.children.get(usize::try_from(child).ok()?)?;
    }
    None
}

/// `0x1cf11e0`: per period p in 1..=16 the instances of that period (`n`, counted in array order) whose
/// ordinal lies in `[ceil(c·n/p), ((c+1)·n − 1)/p]`, `c` the period's counter (`mgr+0x220+4p`) before it steps
/// (wrapping at p). Period 0 is never evaluated (its window stays [0, 0] while its ordinals start at its count).
pub(super) fn schedule(counters: &mut [u32; 17], periods: &[u32]) -> Vec<bool> {
    let mut windows = [(0u32, 0u32); 17];
    let mut seen = [0u32; 17];
    for &period in periods {
        seen[period as usize] += 1;
    }
    for p in 1..=16u32 {
        let c = counters[p as usize];
        let n = seen[p as usize];
        windows[p as usize] = (c.wrapping_mul(n).wrapping_add(p - 1) / p, (c + 1).wrapping_mul(n).wrapping_sub(1) / p);
        counters[p as usize] = if c + 1 >= p { 0 } else { c + 1 };
        seen[p as usize] = 0;
    }
    periods
        .iter()
        .map(|&period| {
            let k = seen[period as usize];
            seen[period as usize] += 1;
            let (lo, hi) = windows[period as usize];
            k >= lo && k <= hi
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{bank, schedule, Instance, Layout};
    use crate::stormreplay::world_start::ai_tree::{Tree, TreeNode};

    fn node(kind: &str, children: Vec<u64>, vars: &[(&str, &str)]) -> TreeNode {
        TreeNode {
            kind: kind.into(),
            children,
            attributes: vars
                .iter()
                .map(|(name, kind)| ("variable".into(), [("name".into(), (*name).into()), ("type".into(), (*kind).into())].into()))
                .collect(),
        }
    }

    /// The Leash branch of `AI/MinionBase.aitree` against an xray entry of loop 616: a 44-byte running size whose
    /// frames hold padding after each index byte, and the 36 bytes 0x1cef9f0 hashes along the running path.
    #[test]
    fn minion_frames_and_bank_follow_the_running_path() {
        let mut tree = Tree { root: Some(1), ..Default::default() };
        let root_vars = [("Lane Index", "Integer"), ("Next Waypoint Index", "Integer"), ("Next Way Point", "Point"), ("Battle Standard", "Point")];
        tree.nodes.insert(1, node("Select", vec![2, 3, 6], &root_vars));
        tree.nodes.insert(2, node("UpdateLaneVariables", vec![], &[]));
        tree.nodes.insert(3, node("And", vec![4, 5], &[("Battle Standard Distance", "Number"), ("Leashing", "Boolean")]));
        tree.nodes.insert(4, node("UnitDistance", vec![], &[]));
        tree.nodes.insert(5, node("IfElse", vec![7, 8, 9], &[("Leash Target", "Unit")]));
        tree.nodes.insert(6, node("MoveToPoint", vec![], &[]));
        tree.nodes.insert(7, node("FindBestTarget", vec![], &[]));
        tree.nodes.insert(8, node("FindBestTarget", vec![], &[]));
        tree.nodes.insert(9, node("MoveToPoint", vec![], &[]));
        let layout = Layout::new(&tree).unwrap();
        assert_eq!(layout.capacity(), 44);
        let hex = "01000000000000001500000000a80b00ff6f070000a80b00ff6f0700010000005ea000000102000000000000";
        let locals: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        let instance = Instance { locals: locals.clone(), running: 44 };
        let mut expected = vec![1];
        expected.extend(&locals[4..28]);
        expected.push(1);
        expected.extend(&locals[32..37]);
        expected.push(2);
        expected.extend(&locals[40..44]);
        assert_eq!(bank(&tree, &layout, &instance), Some(expected));
    }

    #[test]
    fn scheduler_splits_each_period_over_its_cycle() {
        let mut counters = [0u32; 17];
        let periods = [4, 4, 4, 4, 4, 4, 0, 4, 4];
        let mut hits = vec![0; periods.len()];
        for _ in 0..4 {
            for (i, on) in schedule(&mut counters, &periods).into_iter().enumerate() {
                hits[i] += u32::from(on);
            }
        }
        assert_eq!(hits, vec![1, 1, 1, 1, 1, 1, 0, 1, 1]);
        assert_eq!(counters[4], 0);
        // Counter 0, eight instances of period 4: ordinals 0 and 1.
        let picked = schedule(&mut [0u32; 17], &periods);
        assert_eq!(picked, vec![true, true, false, false, false, false, false, false, false]);
    }
}

#[cfg(test)] #[path = "ai_unit_tests.rs"] mod extra_tests;
#[cfg(test)] #[path = "ai_unit_more_tests.rs"] mod more_tests;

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
