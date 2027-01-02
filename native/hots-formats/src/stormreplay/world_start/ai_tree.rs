//! Link the XML documents behind CUnit.AIThinkTree. Keep node IDs and
//! child order from the files. Evaluation (0x2473510) is a separate step.
use super::StartupWorld;
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Tree {
    pub(super) root: Option<u64>,
    pub(super) nodes: BTreeMap<u64, TreeNode>,
}

pub(super) struct TreeNode {
    pub(super) kind: String,
    pub(super) children: Vec<u64>,
    pub(super) attributes: Vec<(String, BTreeMap<String, String>)>,
}

fn id(node: Node<'_, '_>, field: &str) -> Result<u64, String> {
    let value = node
        .attribute(field)
        .ok_or_else(|| format!("missing {field} in {}", node.tag_name().name()))?;
    u64::from_str_radix(value, 16).map_err(|_| format!("bad AI tree {field} {value:?}"))
}

impl Tree {
    pub(super) fn load(world: &StartupWorld, path: &str) -> Result<Self, String> {
        let mut tree = Self::default();
        tree.include(world, path, &mut BTreeSet::new())?;
        let root = tree.root.ok_or_else(|| format!("AI tree {path} lacks a root"))?;
        if !tree.nodes.contains_key(&root) {
            return Err(format!("AI tree {path} lacks root node {root:x}"));
        }
        for (&parent, node) in &tree.nodes {
            if let Some(child) = node.children.iter().find(|id| !tree.nodes.contains_key(id)) {
                return Err(format!("{path}: AI node {parent:x} references absent child {child:x}"));
            }
        }
        Ok(tree)
    }

    fn include(&mut self, world: &StartupWorld, path: &str, stack: &mut BTreeSet<String>) -> Result<(), String> {
        if stack.len() >= 64 || !stack.insert(path.to_owned()) {
            return Err(format!("recursive or too deep AI tree include {path}"));
        }
        let blob = world
            .ai_trees
            .get(path)
            .ok_or_else(|| format!("missing AI tree {path}"))?;
        let text = std::str::from_utf8(blob.bytes()).map_err(|e| format!("{path}: {e}"))?;
        let doc = Document::parse(text).map_err(|e| format!("{path}: {e}"))?;
        let root = doc.root_element();
        if !root.has_tag_name("tree") {
            return Err(format!("{path}: expected tree"));
        }
        for item in root.children().filter(Node::is_element) {
            if item.has_tag_name("include") {
                let file = item.attribute("file").ok_or("missing AI include filename")?;
                self.include(world, &file.replace('\\', "/").to_ascii_lowercase(), stack)?;
                continue;
            }
            let key = id(item, "id")?;
            let node = match item.tag_name().name() {
                "node" => {
                    let kind = item.attribute("type").ok_or("missing AI node type")?.to_owned();
                    if self.nodes.contains_key(&key) {
                        return Err(format!("{path}: duplicate AI node {key:x}"));
                    }
                    self.nodes.entry(key).or_insert(TreeNode {
                        kind,
                        children: Vec::new(),
                        attributes: Vec::new(),
                    })
                }
                "mod" => self
                    .nodes
                    .get_mut(&key)
                    .ok_or_else(|| format!("{path}: unknown AI mod target {key:x}"))?,
                other => return Err(format!("{path}: unsupported AI element {other}")),
            };
            for child in item.children().filter(Node::is_element) {
                match child.tag_name().name() {
                    "insertChild" if child.attributes().len() == 1 => node.children.push(id(child, "id")?),
                    tag @ ("property" | "variable") => {
                        let attrs = child
                            .attributes()
                            .map(|a| (a.name().to_owned(), a.value().to_owned()))
                            .collect();
                        node.attributes.push((tag.to_owned(), attrs));
                    }
                    other => return Err(format!("{path}: unsupported AI operation {other} at {key:x}")),
                }
            }
        }
        if root.has_attribute("root") {
            self.root = Some(id(root, "root")?);
        }
        stack.remove(path);
        Ok(())
    }
}

// 0x2473510 returns true only for the Running sentinel (-1).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Failure,
    Success,
    Running,
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Controller {
    pub(super) assigned_safe_point: Option<[i32; 2]>,
    pub(super) safe_point: Option<[i32; 2]>,
    evaluated_goal: Option<LaneGoal>,
    pub(super) goal: Option<LaneGoal>,
    numbers: BTreeMap<String, i32>,
    running: Vec<u64>,
    visited: Vec<u32>,
    attack_delay: i32,
    move_delay: i32,
    pub(super) passes: u32,
    pub(super) follow_request: Option<u32>,
    pace_radius: Option<i32>,
    closing_distance: bool,
    closing_order_active: bool,
    pub(super) desired: Option<[i32; 2]>,
    pub(super) destination: Option<[i32; 2]>,
    pub(super) refresh: u32,
    pub(super) requested_point: Option<[i32; 2]>,
}

#[derive(Clone, Copy, serde::Serialize)]
pub(super) struct LaneGoal {
    pub(super) kind: u32,
    pub(super) target: Option<u32>,
    pub(super) lane: Option<u32>,
    pub(super) position: [i32; 2],
}

impl TreeNode {
    pub(super) fn property(&self, key: &str, source: Option<&str>) -> Result<Option<&str>, String> {
        let Some((_, attrs)) = self
            .attributes
            .iter()
            .rev()
            .find(|(tag, a)| tag == "property" && a.get("name").is_some_and(|s| s == key))
        else {
            return Ok(None);
        };
        if attrs.get("valueSource").map(String::as_str) != source {
            return Err(format!("unsupported {}.{key} expression {attrs:?}", self.kind));
        }
        Ok(Some(attrs.get("value").ok_or("missing property value")?))
    }

    pub(super) fn accepts(&self, supported: &[&str]) -> Result<(), String> {
        for (tag, attrs) in &self.attributes {
            if tag == "property" && !attrs.get("name").is_some_and(|s| supported.contains(&s.as_str())) {
                return Err(format!("unknown {} property {attrs:?}", self.kind));
            }
        }
        Ok(())
    }
}

struct Pass<'a> {
    tree: &'a Tree,
    controller: &'a mut Controller,
    unit: &'a super::unit_pool::Unit,
    leader: Option<&'a super::unit_pool::Unit>,
    order: Option<(&'a str, [i32; 2])>,
    catalog: &'a super::ScriptCatalog,
    path: Vec<u64>,
}

// 0x1d6e4b5 truncates each Q12 product separately.
fn distance_squared([x, y]: [i32; 2], [tx, ty]: [i32; 2]) -> i64 {
    (i64::from(x - tx).pow(2) >> 12) + (i64::from(y - ty).pow(2) >> 12)
}

impl Pass<'_> {
    fn visit(&mut self, id: u64) -> Result<Status, String> {
        if self.path.len() >= 128 || self.path.contains(&id) || self.controller.visited.len() >= 65536 {
            return Err(format!("0x2473510: invalid tree recursion or budget at {id:016x}"));
        }
        let node = &self.tree.nodes[&id];
        self.path.push(id);
        let value = self
            .dispatch(node)
            .map_err(|why| format!("{}({id:016x}) {why}", node.kind));
        self.path.pop();
        value
    }

    fn dispatch(&mut self, node: &TreeNode) -> Result<Status, String> {
        use Status::*;
        let kind = node.kind.as_str();
        let rva = match kind {
            "IfElse" => 0x1d64ba0,
            "ShouldHearth" => 0x1d6a9a0,
            "OrderActive" => 0x1d68e50,
            "UnitToUnitDistance" => 0x1d6e180,
            "Select" => 0x1d69da0,
            "Or" => 0x1d68d50,
            "And" => 0x1d54570,
            "SetNumber" => 0x1d6a7b0,
            "UnitHasPlaystyle" => 0x1d6d370,
            "UnitHasBehavior" => 0x1d6c730,
            "GoalSelector" => 0x1d60d10,
            "Running" => 0x1d69cc0,
            "HeroPace" => 0x1d64390,
            _ => return Err(format!("unported AI node {kind}")),
        };
        self.controller.visited.push(rva);
        match kind {
            "IfElse" => {
                node.accepts(&[])?;
                let [condition, yes, no] = node.children[..] else { return Err("invalid IfElse".into()) };
                match self.visit(condition)? {
                    Success => self.visit(yes),
                    Failure => self.visit(no),
                    Running => Err("running IfElse condition".into()),
                }
            }
            "UnitToUnitDistance" if node.children.is_empty() => {
                node.accepts(&["Unit", "UnitTarget", "Invert", "MinRange"])?;
                if node.property("Unit", Some("intrinsic"))? != Some("Self")
                    || node.property("UnitTarget", Some("variable"))? != Some("GoalTarget")
                    || node.property("MinRange", Some("variable"))? != Some("MaxStagingRange")
                {
                    return Err("unsupported distance operands".into());
                }
                let leader = self.leader.ok_or("missing GoalTarget")?;
                let value = self.catalog.get("goal", "Follow", "MaxFollowRange")?;
                let range = hots_replay_core::catalog_value::parse_fixed(value)
                    .ok_or("invalid Follow range")? + self.unit.radius() as i32;
                let invert = node.property("Invert", Some("literal"))? == Some("true");
                let within = distance_squared(self.unit.position, leader.position) <= i64::from(range).pow(2) >> 12;
                Ok(if within != invert { Success } else { Failure })
            }
            "ShouldHearth" if node.children.is_empty() => {
                node.accepts(&["TargetPosition", "HearthAbility"])?;
                if node.property("TargetPosition", Some("intrinsic"))? != Some("HeroMoveOrGoalDestination") {
                    return Err("unsupported hearth destination".into());
                }
                let ability = node.property("HearthAbility", Some("literal"))?.ok_or("no hearth ability")?;
                let cast = self.catalog.get("abil", ability, "CastIntroTime")?;
                let delay = hots_replay_core::catalog_value::parse_fixed(cast).ok_or("invalid cast delay")?;
                let goal = self.controller.goal.ok_or("missing hearth goal")?;
                // 0x1d6acda adds the nonnegative spawn-to-destination distance
                // to five times cast duration. Prove failure for every candidate
                // before relying on which destination the intrinsic selects.
                let limit = (5 * i64::from(delay)).pow(2) >> 12;
                if [Some(goal.position), self.controller.desired, self.order.map(|(_, p)| p)]
                    .into_iter().flatten()
                    .all(|p| p == [0, 0] || distance_squared(self.unit.position, p) <= limit)
                {
                    return Ok(Failure);
                }
                Err("ShouldHearth needs the player's spawn point".into())
            }
            "OrderActive" if node.children.len() <= 1 => {
                node.accepts(&["Unit", "Ability"])?;
                if node.property("Unit", Some("intrinsic"))? != Some("Self")
                    || node.property("Ability", Some("literal"))? != Some("Hearthstone")
                {
                    return Err("unsupported active order query".into());
                }
                if !self.order.is_some_and(|(ability, _)| ability == "Hearthstone") {
                    return Ok(Failure);
                }
                match node.children.first() {
                    Some(child) => self.visit(*child),
                    None => Ok(Success),
                }
            }
            "Select" | "And" | "Or" => {
                node.accepts(&[])?;
                // Re-evaluate from child zero even on resume. The saved path tells
                // the evaluator which child is continuing, never where to start.
                for child in &node.children {
                    match self.visit(*child)? {
                        Running => return Ok(Running),
                        Failure if kind == "And" => return Ok(Failure),
                        Success if kind == "Or" => return Ok(Success),
                        _ => {}
                    }
                }
                Ok(if kind == "And" { Success } else { Failure })
            }
            "HeroPace" if node.children.is_empty() => {
                node.accepts(&["TargetPosition", "MaxRange"])?;
                let range = node.property("MaxRange", Some("literal"))?
                    .and_then(hots_replay_core::catalog_value::parse_fixed).ok_or("invalid pace range")?;
                self.controller.pace_radius = Some(range + self.unit.radius() as i32);
                self.controller.running.clone_from(&self.path);
                Ok(Running)
            }
            "Running" if node.children.is_empty() => {
                node.accepts(&[])?;
                self.controller.running.clone_from(&self.path);
                Ok(Running)
            }
            "SetNumber" if node.children.is_empty() => {
                node.accepts(&["Variable", "Value"])?;
                let dest = node.property("Variable", None)?.ok_or("missing number destination")?;
                let src = node.property("Value", Some("intrinsic"))?.ok_or("missing number")?;
                let root = &self.tree.nodes[&self.tree.root.unwrap()];
                if !root.attributes.iter().any(|(t, a)| {
                    t == "variable"
                        && a.get("name").is_some_and(|s| s == dest)
                        && a.get("type").is_some_and(|s| s == "Number")
                }) {
                    return Err(format!("unknown numeric variable {dest}"));
                }
                if src != "AttackRange" || self.unit.modified("DisableWeapons") {
                    return Err(format!("unsupported number {src} or disabled weapon"));
                }
                // 0x1d31080 reads the active weapon. Only one authored weapon
                // without runtime range overrides can be resolved here.
                let (_, layers) = self.catalog.record_layers("unit", &self.unit.unit_type)?;
                let slots = super::ScriptCatalog::array_slots(&layers, "WeaponArray")?;
                let mut links = slots
                    .values()
                    .filter_map(|n| n.attribute("Link"))
                    .filter(|s| !s.is_empty());
                let link = links.next().ok_or("missing active weapon")?;
                if links.next().is_some() {
                    return Err("multiple weapons need active slot selection".into());
                }
                let range = self.catalog.get("weapon", link, "Range")?;
                let value = hots_replay_core::catalog_value::parse_fixed(range).ok_or("invalid weapon range")?;
                self.controller.numbers.insert(dest.to_owned(), value);
                Ok(Success)
            }
            "UnitHasPlaystyle" | "UnitHasBehavior" if node.children.len() <= 1 => {
                let subject = match node.property("Unit", Some("intrinsic")) {
                    Ok(Some("Self")) => self.unit,
                    _ if kind == "UnitHasBehavior" && node.property("Unit", Some("variable"))? == Some("GoalTarget") =>
                        self.leader.ok_or("missing GoalTarget")?,
                    _ => return Err("unsupported behavior subject".into()),
                };
                let literal = |key| node.property(key, Some("literal"));
                let pass = if kind == "UnitHasPlaystyle" {
                    node.accepts(&["Unit", "Playstyles", "ExcludePlaystyles"])?;
                    let (_, layers) = self.catalog.record_layers("unit", &self.unit.unit_type)?;
                    let slots = super::ScriptCatalog::array_slots(&layers, "HeroPlaystyleFlags")?;
                    let check = |key, want| -> Result<bool, String> {
                        let Some(flag) = literal(key)?.filter(|s| !s.is_empty()) else {
                            return Ok(true);
                        };
                        let index = super::catalog_enum_value("EHeroPlaystyle", flag)
                            .ok_or_else(|| format!("unknown playstyle {flag}"))?;
                        Ok((slots.get(&index).and_then(|n| n.attribute("value")) == Some("1")) == want)
                    };
                    check("Playstyles", true)? && check("ExcludePlaystyles", false)?
                } else {
                    node.accepts(&["Unit", "Behavior", "StackCount", "StackComparison"])?;
                    let link = literal("Behavior")?.ok_or("missing behavior")?;
                    if self.catalog.record_class("behavior", link)? != "CBehaviorBuff" {
                        return Err(format!("unported behavior class for {link}"));
                    }
                    let n = subject
                        .buffs
                        .get(link)
                        .into_iter()
                        .flatten()
                        .filter(|s| s.state == 0)
                        .count();
                    let count = literal("StackCount")?
                        .unwrap_or("0")
                        .parse::<usize>()
                        .map_err(|_| "invalid count")?;
                    match literal("StackComparison")?.unwrap_or("GT") {
                        "GT" => n > count,
                        "GE" => n >= count,
                        "Eq" => n == count,
                        op => return Err(format!("unported comparison {op}")),
                    }
                };
                if !pass {
                    return Ok(Failure);
                }
                if let [child] = &node.children[..] {
                    self.visit(*child)
                } else {
                    Ok(Success)
                }
            }
            "GoalSelector" => {
                node.accepts(&[])?;
                // 0x1d60d10 dispatches on controller +0xb8. A missing key
                // returns failure. A selected unsupported child must stop.
                let Some(goal) = self.controller.goal else {
                    return Err("no verified team assignment".into());
                };
                let key = goal.kind;
                for child in &node.children {
                    let child_key = match self.tree.nodes[child].kind.as_str() {
                        "GoalFollow" => 6,
                        other => return Err(format!("unknown goal selector key {other}")),
                    };
                    if child_key == key {
                        // GoalFollow is a selector entry, not a dispatch of its own.
                        let follow = &self.tree.nodes[child];
                        let [select] = follow.children[..] else { return Err("unsupported Follow tree".into()) };
                        let select_node = &self.tree.nodes[&select];
                        let &pace = select_node.children.last().ok_or("empty Follow selector")?;
                        let leaf = &self.tree.nodes[&pace];
                        // Only the uncontested, full-health path is supported here.
                        // The world checks the vicinity before selecting this branch.
                        if select_node.kind != "Select" || leaf.kind != "HeroPace"
                            || leaf.property("TargetPosition", Some("variable"))? != follow.property("TargetPosition", None)?
                        {
                            return Err("unrecognized Follow pacing branch".into());
                        }
                        self.controller.visited.push(0x1d69da0);
                        self.path.push(select);
                        if follow.property("MaxFollowRange", None)? != Some("MaxStagingRange")
                            || follow.property("Target", None)? != Some("GoalTarget")
                            || self.visit(select_node.children[0])? != Failure
                        {
                            return Err("unsupported Follow hearth branch".into());
                        }
                        // Follow's second child selects HeroMoveToPoint when
                        // mounting is unavailable. Use the goal's distinct
                        // start/stop ranges to retain the running branch.
                        let approach = select_node.children.get(1).ok_or("missing Follow approach")?;
                        let branch = &self.tree.nodes[approach];
                        let direct = *branch.children.last().ok_or("missing Follow movement")?;
                        let leaf = &self.tree.nodes[&direct];
                        if branch.kind != "IfElse" || leaf.kind != "HeroMoveToPoint"
                            || leaf.property("StartRange", Some("variable"))? != follow.property("MaxFollowRange", None)?
                            || leaf.property("StopRange", Some("variable"))? != follow.property("MinFollowRange", None)?
                        {
                            return Err("unsupported Follow approach".into());
                        }
                        let key = if self.controller.closing_distance { "MinFollowRange" } else { "MaxFollowRange" };
                        let distance = self.catalog.get("goal", "Follow", key)?;
                        let range = hots_replay_core::catalog_value::parse_fixed(distance)
                            .ok_or("invalid Follow approach range")? + self.unit.radius() as i32;
                        let [x, y] = self.unit.position;
                        let [tx, ty] = goal.position;
                        self.controller.closing_distance =
                            i64::from(x - tx).pow(2) + i64::from(y - ty).pow(2) > i64::from(range).pow(2);
                        if self.controller.closing_distance {
                            self.path.extend([*approach, direct]);
                            self.controller.running.clone_from(&self.path);
                            self.path.truncate(self.path.len() - 3);
                            if !self.controller.closing_order_active {
                                self.controller.destination = None;
                            }
                            self.controller.desired = Some(goal.position);
                            return Ok(Running);
                        }
                        let result = self.visit(pace);
                        self.path.pop();
                        return result;
                    }
                }
                Ok(Failure)
            }
            _ => Err(format!("unsupported {kind} child layout")),
        }
    }
}

impl LaneGoal {
    pub(super) fn follow(tag: u32, position: [i32; 2]) -> Self {
        Self { kind: 6, lane: None, target: Some(tag), position }
    }

    pub(super) fn staging(lane: u32, position: [i32; 2]) -> Self {
        // CGoalLaneStaging (0x1d50750)
        Self { kind: 2, lane: Some(lane), target: None, position }
    }
}

impl Controller {
    /// 0x1cef9f0 walks the running branch. Frame sizes include alignment
    /// padding, but only callback data and the declared variables enter CRC.
    pub(super) fn bank(&self, tree: &Tree, catalog: &super::ScriptCatalog) -> Option<(u32, Vec<u8>)> {
        use hots_replay_core::catalog_value::parse_fixed;
        let mut size = 0usize;
        let mut bytes = Vec::new();
        let mut path = self.running.clone();
        if path.first() != tree.root.as_ref() { return None; }
        // Goal entries bind variables without invoking an evaluator.
        if let Some(i) = path.iter().position(|key| tree.nodes[key].kind == "GoalSelector") {
            let entry = tree.nodes[&path[i]].children.iter()
                .find(|key| tree.nodes[key].children.first() == path.get(i + 1))?;
            path.insert(i + 1, *entry);
        }
        let follow = path.iter().find_map(|key| {
            let node = &tree.nodes[key];
            (node.kind == "GoalFollow").then_some(node)
        });
        let mut points = BTreeMap::new();
        let mut values = self.numbers.clone();
        if let Some(node) = follow {
            let bound = |key| node.property(key, None).ok().flatten();
            let goal = self.evaluated_goal?;
            points.insert(bound("TargetPosition")?, goal.position);
            points.insert(bound("SafePoint")?, self.safe_point?);
            values.insert(bound("Target")?.to_owned(), goal.target? as i32);
            for name in ["MinFollowRange", "MaxFollowRange"] {
                values.insert(bound(name)?.to_owned(), parse_fixed(catalog.get("goal", "Follow", name).ok()?)?);
            }
        }
        for (i, key) in path.iter().enumerate() {
            let node = tree.nodes.get(key)?;
            match node.kind.as_str() {
                "Select" | "Or" | "And" | "GoalSelector" | "IfElse" => {
                    let child = path.get(i + 1)?;
                    let index = node.children.iter().position(|id| id == child)?;
                    bytes.push(u8::try_from(index).ok()?);
                    size += 1;
                }
                "HeroPace" => {
                    // 0x1d642b0 aligns its point within an 11-byte local.
                    for v in self.desired? { bytes.extend(v.to_le_bytes()); }
                    size += 11;
                }
                "UnitHasBehavior" | "Running" | "HeroMoveToPoint" | "GoalFollow" => {}
                _ => return None,
            }
            for (_, variable) in node.attributes.iter().filter(|(kind, _)| kind == "variable") {
                let name = variable.get("name")?.as_str();
                let kind = variable.get("type")?.as_str();
                let width = match kind {
                    "Point" => 8,
                    "Boolean" => 1,
                    "Unit" | "Time" | "Integer" | "Number" => 4,
                    _ => return None,
                };
                size = size.next_multiple_of(width.min(4)) + width;
                if kind == "Point" {
                    if variable.contains_key("value") { return None; }
                    for v in points.get(name).copied().unwrap_or_default() { bytes.extend(v.to_le_bytes()); }
                } else {
                    let v = match (values.get(name), variable.get("value")) {
                        (Some(&v), _) => v,
                        (_, None) => 0,
                        (_, Some(s)) if kind == "Number" => parse_fixed(s)?,
                        _ => return None,
                    };
                    bytes.extend(&v.to_le_bytes()[..width]);
                }
            }
        }
        Some((size.try_into().ok()?, bytes))
    }

    // 0x1cf81f0: compare against the previous request (+0x30), before
    // pathing projects it onto a reachable destination (+0x38).
    pub(super) fn refresh_move(&self, now: u32, position: [i32; 2], point: [i32; 2]) -> bool {
        let Some(old) = self.requested_point else { return true };
        if self.destination.is_none() || now >= self.refresh { return true; }
        let square = |a: i32, b: i32| (i64::from(a) - i64::from(b)).pow(2);
        let distance = hots_replay_core::engine_math::sqrt(
            ((square(point[0], position[0]) >> 12) + (square(point[1], position[1]) >> 12)) as u32);
        let tolerance = match distance {
            0..=61440 => 2,
            61441..122880 => 4,
            _ => 8,
        };
        square(point[0], old[0]) + square(point[1], old[1]) > (tolerance * 4096i64).pow(2)
    }

    fn keep_pace_point(&self, has_order: bool, center: [i32; 2], radius: i32) -> bool {
        has_order && self.desired.is_some_and(|p| {
            (p[0] - center[0]).abs() <= radius && (p[1] - center[1]).abs() <= radius
        })
    }

    pub(super) fn evaluate(
        &mut self,
        tree: &Tree,
        unit: &super::unit_pool::Unit,
        units: &super::unit_pool::UnitPool,
        world: &StartupWorld,
        difficulty: u32,
        order: Option<(&str, [i32; 2])>,
        stream: &mut hots_replay_core::random::EngineRandom,
        table: &hots_replay_core::random::RandomTable,
    ) -> Result<(), String> {
        let catalog = &world.script_catalog;
        self.visited.clear();
        self.pace_radius = None;
        let has_order = order.is_some();
        self.closing_order_active = has_order && self.closing_distance;
        let result = Pass {
            tree,
            order,
            leader: self.goal.and_then(|g| g.target).and_then(|tag| units.get(tag)),
            controller: self,
            unit,
            catalog,
            path: Vec::new(),
        }
        .visit(tree.root.ok_or("no entry")?)?;
        self.passes += 1;
        self.evaluated_goal = self.goal;
        if result != Status::Running {
            self.running.clear();
            return Ok(());
        }
        if let Some(radius) = self.pace_radius {
            let center = self.goal.ok_or("pace without goal")?.position;
            // 0x1d64637: retain the point while the move head is active
            // and the point remains in the square around the moving leader.
            if !self.keep_pace_point(has_order, center, radius) {
                // 0x1f1d090 uses independent angle and area draws on stream 2.
                let angle = (stream.next(table) & 0xfff) << 3;
                let scale = hots_replay_core::engine_math::sqrt(stream.next(table) & 0xfff);
                let length = hots_replay_core::engine_math::mul(scale as i32, radius);
                let delta = super::polar_offset(world.sin_table.as_ref().ok_or("no pace sine table")?,
                    angle + 0x2000, length);
                self.desired = Some([center[0] + delta[0], center[1] + delta[1]]);
                self.destination = None;
            }
        }
        // 0x1cf81f0 calls 0x1d34270 even without a target or desired position.
        let delay = |name| -> Result<i32, String> {
            let path = format!("AIDifficultySettings[{difficulty}].{name}");
            let raw = catalog.get("game", "Dflt", &path)?;
            hots_replay_core::catalog_value::parse_fixed(raw).ok_or_else(|| format!("invalid {path}"))
        };
        let min = delay("AutoAttackMinSeconds")?;
        let max = delay("AutoAttackMaxSeconds")?;
        self.move_delay = delay("MoveStepMaxSeconds")?;
        self.attack_delay = stream.random_fixed(table, min, max);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Controller;

    #[test]
    fn move_refresh_uses_request_distance_bands_and_deadline() {
        let state = Controller {
            requested_point: Some([0, 100]),
            destination: Some([10, 100]),
            refresh: 100,
            ..Default::default()
        };
        for (range, tolerance) in [(15, 2), (16, 4), (29, 4), (30, 8)] {
            let at = |dx| state.refresh_move(99, [dx, 100 + range * 4096], [dx, 100]);
            assert!(!at(tolerance * 4096));
            assert!(at(tolerance * 4096 + 1));
        }
        assert!(state.refresh_move(100, [0, 0], [0, 100]));
    }

    #[test]
    fn bank_counts_padding_but_hashes_only_live_fields() {
        use super::{Tree, TreeNode};
        let mut tree = Tree { root: Some(1), ..Default::default() };
        tree.nodes.insert(1, TreeNode {
            kind: "Select".into(),
            children: vec![3, 2],
            attributes: vec![("variable".into(), [
                ("name".into(), "range".into()), ("type".into(), "Number".into()),
                ("value".into(), "1.5".into()),
            ].into())],
        });
        tree.nodes.insert(2, TreeNode {
            kind: "HeroPace".into(), children: vec![], attributes: vec![],
        });
        let catalog = Default::default();
        let mut state = Controller { running: vec![1, 2], ..Default::default() };
        assert!(state.bank(&tree, &catalog).is_none());
        state.desired = Some([-1, 2]);
        let mut expected = vec![1];
        for v in [6144i32, -1, 2] { expected.extend(v.to_le_bytes()); }
        assert_eq!(state.bank(&tree, &catalog), Some((19, expected)));
    }

    #[test]
    fn pace_retains_square_corners_only_while_moving() {
        let mut controller = Controller::default();
        assert!(!controller.keep_pace_point(true, [0, 0], 4096));
        controller.desired = Some([4096, -4096]);
        assert!(controller.keep_pace_point(true, [0, 0], 4096));
        assert!(!controller.keep_pace_point(true, [-1, 0], 4096));
        assert!(!controller.keep_pace_point(false, [0, 0], 4096));
    }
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
