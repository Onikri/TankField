//! The AI state at `0x3b760c0` as far as `0x1ce6190` changes it without an AI-enabled player: the lane manager
//! (`+0x08`, `0x1d345e0`), its tick `0x1d38d30`, the `+0x90` unit list, the teams' ping lists (`0x1d42a80`)
//! and the serialization `0x1ce2bd0`.
//! The team pass of `0x1ce4270` (a player in the mask `+0xb0`) is not ported: the word is missing from there on.

use std::collections::BTreeMap;

use hots_replay_core::catalog_value::parse_fixed;
use hots_replay_core::engine_math;
use hots_replay_core::sync_checksum::subsystems::{ai, Child, Field};

use super::{ReplayNativeWorld, Unit};

#[path = "ai_team.rs"]
mod ai_team;

/// `0x1d35770`: point, segment length, its inverse.
#[derive(Clone, Copy)]
struct Waypoint {
    pos: [i32; 2],
    length: i32,
    inverse: i32,
}

/// `0x1d35610`.
#[derive(Clone, Copy)]
struct Member {
    kind: u8,
    tag: u32,
    pos: [i32; 2],
    velocity: [i32; 2],
    projected: [i32; 2],
    distance: i32,
    cost: i32,
    value: i32,
}

/// `0x1d34840`.
#[derive(Clone)]
struct Wave {
    members: Vec<Member>,
    center: [i32; 2],
    front: i32,
    cost: i32,
    value: i32,
    id: u32,
}

/// `0x1d354e0`.
#[derive(Clone, Copy)]
struct Structure {
    kind: u8,
    flag: u16,
    tag: u32,
    pos: [i32; 2],
    projected: [i32; 2],
    distance: i32,
    value: i32,
}

/// `0x1d34a30`; the initial values are `0x1d3b840`'s.
#[derive(Clone)]
struct Side {
    waves: Vec<Wave>,
    structures: Vec<Structure>,
    step: i32,
    front_wave: i32,
    front_structure: i32,
    front_kind1: i32,
    core: i32,
    wave_counter: u32,
    flags: [u8; 3],
}

impl Side {
    fn new(step: i32) -> Self {
        Side { waves: Vec::new(), structures: Vec::new(), step, front_wave: -1, front_structure: -1,
            front_kind1: -1, core: -1, wave_counter: 0, flags: [0; 3] }
    }
}

#[derive(Clone)]
struct Lane {
    waypoints: Vec<Waypoint>,
    hero: [i32; 2],
    /// `+0x20` (step +1), `+0x88` (step -1).
    sides: [Side; 2],
}

impl Default for Lane {
    fn default() -> Self {
        Lane { waypoints: Vec::new(), hero: [0; 2], sides: [Side::new(1), Side::new(-1)] }
    }
}

#[derive(Default)]
pub(super) struct AiState {
    lanes: Vec<Lane>,
    /// Lane manager `+0x40` / `+0x44`.
    cores: [u32; 2],
    /// State `+0x90`: `AIAddPlayerUnit` (`0x1ce3b60`) appends once, `0x1ce5080` moves the last into a hole.
    player_units: Vec<u32>,
    /// Team `+0xc8`, by team index: point, expiry, option (`0x1d42a80`).
    pings: BTreeMap<usize, Vec<[u32; 4]>>,
    /// The teams the team pass has changed, by index.
    teams: BTreeMap<usize, ai_team::Team>,
    /// State `+0x20`: the heroes `0x1d39b70` put into waves, by unit.
    nodes: BTreeMap<u32, ai_team::Node>,
    /// State `+0` / `+4`.
    cursor: [u32; 2],
    /// `+0xb79`: zeroed with `+0xb78` (`0x1ce36a7`, `0x1ce53a5`), set by `AISetFollowPingDisabled` (`0x1d001a0`).
    follow_disabled: bool,
    /// The 16 player records `+0xb8`: difficulty, `0x1d6f550`'s words and `+0x14`.
    players: BTreeMap<u32, [u32; 5]>,
    /// The first thing that was not known; the state is wrong from there on.
    missing: Option<String>,
}

fn square(a: [i32; 2], b: [i32; 2]) -> i32 {
    let [x, y] = [0, 1].map(|i| i64::from(a[i].wrapping_sub(b[i])));
    (((x * x) >> 12) as i32).wrapping_add(((y * y) >> 12) as i32)
}

fn mul(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 12) as i32
}

/// `0x30d4d0`: the parameter of `p` on the segment `a`..`b`, in `0..=1.0`.
fn parameter(a: [i32; 2], b: [i32; 2], p: [i32; 2]) -> i32 {
    let length = square(a, b);
    if length == 0 {
        return 0;
    }
    let [x, y] = [0, 1].map(|i| mul(p[i].wrapping_sub(a[i]), b[i].wrapping_sub(a[i])));
    let dot = y.wrapping_add(x);
    if dot <= 0 {
        0
    } else if dot < length {
        ((i64::from(dot) << 12) / i64::from(length)) as i32
    } else {
        0x1000
    }
}

/// `0x1d37f00`: the fractional waypoint index nearest to `p`.
fn lane_distance(points: &[Waypoint], p: [i32; 2]) -> i32 {
    if points.len() <= 1 {
        return 0;
    }
    let mut best = i32::MAX;
    let mut k = 0;
    for (i, point) in points.iter().enumerate() {
        let d = square(p, point.pos);
        if d < best {
            best = d;
            k = i;
        }
    }
    let at = (k as i32) << 12;
    if k == 0 {
        return parameter(points[0].pos, points[1].pos, p);
    }
    let here = points[k].pos;
    if k == points.len() - 1 {
        return at - parameter(here, points[k - 1].pos, p);
    }
    let (next, previous) = (points[k + 1].pos, points[k - 1].pos);
    let (a, b) = (parameter(here, next, p), parameter(here, previous, p));
    let off = |to: [i32; 2], t: i32| {
        let [x, y] = [0, 1].map(|i| p[i].wrapping_sub(mul(to[i], t)).wrapping_sub(mul(here[i], 0x1000 - t)));
        square([x, y], [0, 0])
    };
    if off(next, a) >= off(previous, b) { at - b } else { at + a }
}

/// `0x1d37d70`: the projected point and the lane distance. `None` without waypoints (nothing is written).
fn project(points: &[Waypoint], p: [i32; 2]) -> Option<([i32; 2], i32)> {
    let last = points.len().checked_sub(1)? as i32;
    let t = lane_distance(points, p);
    let i0 = (t >> 12).clamp(0, last) as usize;
    let i1 = (t.wrapping_add(0xfff) >> 12).clamp(0, last) as usize;
    let f = t & 0xfff;
    let point = [0, 1].map(|i| mul(points[i0].pos[i], 0x1000 - f).wrapping_add(mul(points[i1].pos[i], f)));
    Some((point, t))
}

/// The mean of the members' positions, the sum of costs and of the minions' values (`0x1d38f80`).
fn measure(wave: &mut Wave) {
    let count = wave.members.len() as i32;
    let mut center = [0i32; 2];
    let (mut cost, mut value) = (0i32, 0i32);
    for member in &wave.members {
        center = [0, 1].map(|i| center[i].wrapping_add(member.pos[i]));
        cost = cost.wrapping_add(member.cost);
        if member.kind == 0 {
            value = value.wrapping_add(member.value);
        }
    }
    if count != 0 {
        center = center.map(|c| c / count);
    }
    wave.center = center;
    wave.cost = cost;
    wave.value = value;
}

/// `center * n + p` over `n + 1`.
fn include(wave: &mut Wave, p: [i32; 2]) {
    let n = wave.members.len() as i32;
    wave.center = [0, 1].map(|i| wave.center[i].wrapping_mul(n).wrapping_add(p[i]) / (n + 1));
}

impl Side {
    fn new_wave(&mut self) -> Wave {
        self.wave_counter += 1;
        Wave { members: Vec::new(), center: [0; 2], front: -1, cost: 0, value: 0, id: self.wave_counter }
    }

    /// `0x1d37610`: a minion joins the last wave within the merge range, or starts one.
    fn add_minion(&mut self, member: Member, merge: i32) -> u32 {
        let found = self.waves.iter().rposition(|wave| square(wave.center, member.pos) < merge);
        let index = found.unwrap_or_else(|| {
            let wave = self.new_wave();
            self.waves.push(wave);
            self.waves.len() - 1
        });
        let wave = &mut self.waves[index];
        include(wave, member.pos);
        wave.cost = wave.cost.wrapping_add(member.cost);
        wave.members.push(member);
        wave.id
    }

    /// Whether the front structure stands outside the heroes' waypoint range.
    fn outside_heroes(&self, hero: [i32; 2], waypoints: usize, front: usize) -> u8 {
        let bound = |h: i32| if waypoints == 0 { 0 } else { h.min(waypoints as i32 - 1) << 12 };
        let d = self.structures[front].distance;
        u8::from(d < bound(hero[0]) || d > bound(hero[1]))
    }

    /// `0x1d372e0` -> `0x1d368d0`.
    fn add_structure(&mut self, structure: Structure, hero: [i32; 2], waypoints: usize) {
        if self.structures.iter().any(|s| s.tag == structure.tag) {
            return;
        }
        self.structures.push(structure);
        let count = self.structures.len();
        let last = count as i32 - 1;
        let step = i64::from(self.step);
        // The sign of `new - current` in the side's direction.
        let ahead = |current: i32| (i64::from(structure.distance) - i64::from(current)).signum() * step;
        if structure.kind != 0 {
            let current = self.front_structure as u32 as usize;
            if current >= count || ahead(self.structures[current].distance) > 0 {
                self.front_structure = last;
            }
            let front = self.front_structure as usize;
            self.flags[1] = self.outside_heroes(hero, waypoints, front);
        }
        match structure.kind {
            1 => {
                let current = self.front_kind1 as u32 as usize;
                if current >= count || ahead(self.structures[current].distance) < 0 {
                    self.front_kind1 = last;
                }
            }
            4 => self.flags[0] = 0,
            5 => self.core = last,
            _ => {}
        }
    }

    /// Step G of `0x1d38f80`, after a structure left.
    fn structures_left(&mut self, hero: [i32; 2], waypoints: usize) {
        let step = self.step;
        let further = |d: i32, best: i32| (d > best && step > 0) || (d < best && step < 0);
        let mut front: Option<usize> = None;
        for (i, s) in self.structures.iter().enumerate() {
            if s.kind != 0 && front.is_none_or(|f| further(s.distance, self.structures[f].distance)) {
                front = Some(i);
            }
        }
        self.front_structure = front.map_or(-1, |f| f as i32);
        self.flags[1] = front.map_or(1, |f| self.outside_heroes(hero, waypoints, f));
        let mut nearest: Option<usize> = None;
        for (i, s) in self.structures.iter().enumerate() {
            if s.kind == 1 && nearest.is_none_or(|f| {
                let best = self.structures[f].distance;
                (s.distance < best && step > 0) || (s.distance > best && step < 0)
            }) {
                nearest = Some(i);
            }
        }
        let count = self.structures.len() as i32;
        self.front_kind1 = if count == 0 { -1 } else { nearest.map_or(count, |f| f as i32) };
        self.core = self.structures.iter().position(|s| s.kind == 5).map_or(-1, |i| i as i32);
    }

    /// Steps B..F of `0x1d38f80`, after the members were refreshed.
    fn regroup(&mut self, merge: i32, split: i32) {
        for wave in &mut self.waves {
            measure(wave);
        }
        loop {
            let mut merged = false;
            for i in 0..self.waves.len() {
                for j in i + 1..self.waves.len() {
                    if square(self.waves[i].center, self.waves[j].center) >= merge {
                        continue;
                    }
                    // `0x1d36fc0`.
                    merged = true;
                    let (n, m) = (self.waves[i].members.len() as i32, self.waves[j].members.len() as i32);
                    if m == 0 {
                        continue;
                    }
                    let (other, cost) = (self.waves[j].center, self.waves[j].cost);
                    let members = std::mem::take(&mut self.waves[j].members);
                    let wave = &mut self.waves[i];
                    wave.center = [0, 1].map(|k| {
                        wave.center[k].wrapping_mul(n).wrapping_add(other[k].wrapping_mul(m)) / (n + m)
                    });
                    wave.cost = wave.cost.wrapping_add(cost);
                    wave.members.extend(members);
                }
            }
            self.waves.retain(|wave| !wave.members.is_empty());
            if !merged {
                break;
            }
        }
        let mut scratch = Vec::new();
        for wave in &mut self.waves {
            let center = wave.center;
            let before = wave.members.len();
            wave.members.retain(|member| {
                let stays = square(center, member.pos) < split;
                if !stays {
                    scratch.push(*member);
                }
                stays
            });
            if wave.members.len() != before {
                measure(wave);
            }
        }
        self.waves.retain(|wave| !wave.members.is_empty());
        for member in scratch {
            // `0x1d38230`: the nearest wave, the first on a tie.
            let mut near: Option<(usize, i32)> = None;
            for (i, wave) in self.waves.iter().enumerate() {
                let d = square(wave.center, member.pos);
                if near.is_none_or(|(_, best)| d < best) {
                    near = Some((i, d));
                }
            }
            let index = match near {
                Some((i, d)) if d < merge => i,
                _ => {
                    let wave = self.new_wave();
                    self.waves.push(wave);
                    self.waves.len() - 1
                }
            };
            let wave = &mut self.waves[index];
            include(wave, member.pos);
            wave.cost = wave.cost.wrapping_add(member.cost);
            wave.members.push(member);
        }
        // `0x1d37ca0`, then the side's front wave.
        let step = self.step;
        let further = |d: i32, best: i32| (d > best && step > 0) || (d < best && step < 0);
        for wave in &mut self.waves {
            let mut front: Option<usize> = None;
            for (i, member) in wave.members.iter().enumerate() {
                if front.is_none_or(|f| further(member.distance, wave.members[f].distance)) {
                    front = Some(i);
                }
            }
            wave.front = front.map_or(-1, |f| f as i32);
        }
        let mut best: Option<(usize, i32)> = None;
        for (i, wave) in self.waves.iter().enumerate() {
            let d = wave.members[wave.front as usize].distance;
            if best.is_none_or(|(_, b)| further(d, b)) {
                best = Some((i, d));
            }
        }
        self.front_wave = best.map_or(-1, |(i, _)| i as i32);
    }
}

impl AiState {
    fn fail(&mut self, reason: String) {
        self.missing.get_or_insert(reason);
    }

    /// `0x1d38960`: the lane table grown to hold `lane - 1`; `None` for a lane number the natives refuse.
    fn lane(&mut self, lane: u32) -> Option<&mut Lane> {
        let index = lane.wrapping_sub(1);
        if index > 0x3e8 {
            return None;
        }
        let index = index as usize;
        if self.lanes.len() <= index {
            self.lanes.resize_with(index + 1, Lane::default);
        }
        self.lanes.get_mut(index)
    }
}

/// What the lane manager reads of a unit.
struct Seen {
    pos: [i32; 2],
    velocity: [i32; 2],
    /// `0x1d38d90`: `+0x39 & 6`, `+0x39 & 8` or the behavior state `DisableLaneTracking` (`+0x153 & 4`).
    removed: bool,
}

fn has_state(unit: &Unit, state: &str) -> usize {
    unit.buffs.values().flatten().filter(|s| s.state == 0 && s.flags.get(state) == Some(&true)).count()
}

impl ReplayNativeWorld<'_> {
    pub(super) fn ai_fail(&mut self, reason: &str) {
        self.ai_state_0d0.fail(reason.to_owned());
    }

    fn ai_seen(&self, tag: u32) -> Option<Seen> {
        let unit = self.units.get(tag)?;
        let velocity = self.motion.as_ref().and_then(|m| m.velocities().get(&tag).copied()).unwrap_or_default();
        Some(Seen {
            pos: [unit.position[0], unit.position[1]],
            velocity,
            removed: !unit.is_alive() || unit.lifecycle_flags & 8 != 0 || has_state(unit, "DisableLaneTracking") != 0,
        })
    }

    /// `0x9935e0`: the type's `Attributes` bit against the `UnitAttrOn*` / `UnitAttrOff*` behavior states.
    fn ai_attribute(&self, unit: &Unit, name: &str) -> Result<bool, String> {
        let on = has_state(unit, &format!("UnitAttrOn{name}"));
        let off = has_state(unit, &format!("UnitAttrOff{name}"));
        let own = self.startup.unit_attribute(&unit.unit_type, name)?;
        Ok(on + usize::from(own) > off)
    }

    fn ai_unit_field(&self, unit_type: &str, field: &str) -> Result<String, String> {
        let catalog = &self.startup.script_catalog;
        Ok(catalog.get("unit", unit_type, field)
            .or_else(|e| catalog.catalog_default("unit", unit_type, field).ok_or(e))?
            .to_owned())
    }

    fn ai_unit_fixed(&self, unit_type: &str, field: &str) -> Result<i32, String> {
        let value = self.ai_unit_field(unit_type, field)?;
        parse_fixed(&value).ok_or_else(|| format!("{unit_type}: invalid {field} {value:?}"))
    }

    /// `CGame.AISettings.<name>`, squared as `0x1d38f80` compares it.
    fn ai_range(&self, name: &str) -> Result<i32, String> {
        let path = format!("AISettings.{name}");
        let value = self.startup.script_catalog.get("game", "Dflt", &path)?;
        let range = parse_fixed(value).ok_or_else(|| format!("CGame.{path}: {value:?}"))?;
        Ok(mul(range, range))
    }

    /// `0xf9908c0`: what a unit counts for, by its type's `AIThreatCalculation` (`0x1cf8880` / `0x1cf8a00`).
    fn ai_threat(&self, tag: u32) -> Result<i32, String> {
        let unit = self.units.get(tag).ok_or("0xf9908c0: no unit")?;
        let view = self.view();
        let catalog = &self.startup.script_catalog;
        let stacks = || unit.buffs.iter().flat_map(|(link, stacks)| stacks.iter().map(move |s| (link.as_str(), s)));
        // 0x1cf8c90: a Benign unit counts only while Invulnerable without a behavior of the category
        // SpecialDeathState.
        if view.unit_filter_bit(unit, "Benign")? {
            if !view.unit_filter_bit(unit, "Invulnerable")? {
                return Ok(0);
            }
            if let Some((_, stack)) =
                stacks().find(|(_, s)| s.categories.get("SpecialDeathState") == Some(&true))
            {
                if stack.state != 0 {
                    return Err("0xfa58880: a disabled SpecialDeathState behavior".into());
                }
                return Ok(0);
            }
        }
        // The base is the owner's catalog value; upgrades of it are not resolved here.
        for ((player, upgrade), level) in &self.upgrades {
            if *player != u32::from(unit.owner) || *level == 0 {
                continue;
            }
            let (_, layers) = catalog.record_layers("upgrade", upgrade)?;
            let changes = crate::stormreplay::world_start::ScriptCatalog::array_slots(&layers, "EffectArray")?;
            if changes.values().any(|node| {
                node.attributes.iter().any(|(k, v)| &**k == "Reference" && v.ends_with(",AIBaseThreat"))
            }) {
                return Err(format!("0x201a4d0: upgrade {upgrade} changes AIBaseThreat"));
            }
        }
        let mut base = self.ai_unit_fixed(&unit.unit_type, "AIBaseThreat")?;
        // Query 0xa (0x1cf8b50): every CBehaviorThreat adds AddedThreat; DisableThreat voids the value.
        let mut disabled = false;
        for (link, stack) in stacks() {
            let (class, _) = catalog.record_layers("behavior", link)?;
            let field = |name| catalog.get("behavior", link, name).ok()
                .or_else(|| catalog.catalog_default("behavior", link, name));
            if class == "CBehaviorVeterancy" {
                return Err("0x1cf8880: query 0x21 on a veterancy behavior".into());
            }
            // Query 0x21 (WeaponScanBonus) scales the value.
            if field("Modification.WeaponScanBonus").and_then(parse_fixed).is_some_and(|v| v != 0) {
                return Err("0x1cf8880: query 0x21 (WeaponScanBonus)".into());
            }
            if class != "CBehaviorThreat" {
                continue;
            }
            if stack.state != 0 {
                return Err("0x1cf8b50: a disabled CBehaviorThreat".into());
            }
            base = base.wrapping_add(field("AddedThreat").and_then(parse_fixed).unwrap_or(0));
            disabled |= field("DisableThreat").is_some_and(|v| v != "0");
        }
        if disabled {
            return Ok(0);
        }
        // 0xaaa3f0: the life fraction; below 0.75 the value falls with it.
        let fraction = |slot: usize| {
            let max = i64::from(unit.max_vitals[slot]);
            if max == 0 {
                0x1000
            } else {
                ((i64::from(unit.current_vitals[slot]).clamp(0, max.max(0)) << 12) / max) as i32
            }
        };
        let mut value = base;
        let life = fraction(0);
        if life < 0xc00 {
            value = mul(life + 0x400, base);
        }
        match self.ai_unit_field(&unit.unit_type, "AIThreatCalculation")?.as_str() {
            "Default" | "0" => {
                // 0xaa9620: below an eighth of the energy.
                let energy = fraction(2);
                if energy < 0x200 {
                    value = mul(value, ((energy * 3) << 11 >> 12) + 0xd00);
                }
            }
            "IgnoreEnergy" | "1" => {}
            other => return Err(format!("0x2f9a688: AIThreatCalculation {other:?}")),
        }
        if self.startup.unit_flag(&unit.unit_type, "Hero")? {
            value = self.ai_hero_scale(unit.owner, value);
        }
        Ok(value)
    }

    /// `AILaneWaypointAdd` (`0x1cfc910` -> `0x1d37790`).
    pub(super) fn ai_waypoint_add(&mut self, lane: u32, pos: [i32; 2]) {
        let Some(lane) = self.ai_state_0d0.lane(lane) else { return };
        let (length, inverse) = match lane.waypoints.last() {
            None => (0, 0),
            Some(previous) => {
                let length = engine_math::sqrt(square(pos, previous.pos) as u32) as i32;
                (length, if length > 0 { 0x100_0000 / length } else { 0 })
            }
        };
        lane.waypoints.push(Waypoint { pos, length, inverse });
    }

    /// `0x1cfdc30` (chaos minimum, `+0x18`) and `0x1cfdc00` (order maximum, `+0x1c`): the index from zero.
    pub(super) fn ai_hero_waypoint(&mut self, lane: u32, slot: usize, index: u32) {
        if let Some(lane) = self.ai_state_0d0.lane(lane) {
            lane.hero[slot] = index.wrapping_sub(1) as i32;
        }
    }

    /// `AILaneWaypointClearAll` (`0x1cfcd80`).
    pub(super) fn ai_waypoints_clear(&mut self) {
        self.ai_state_0d0.lanes.clear();
        self.ai_state_0d0.cores = [0; 2];
    }

    /// The player record of `AIEnableForPlayer` (`0x1ce39c0` -> `0x1d343f0`) and `AIDisableForPlayer` (`0x1ce38c0`).
    pub(super) fn ai_record(&mut self, player: u32, difficulty: Option<u32>) {
        let mut record = self.ai_state_0d0.players.get(&player).copied().unwrap_or([0xd, 0, 0, 0, 0]);
        record[0] = difficulty.unwrap_or(0xd);
        if let Some(difficulty) = difficulty {
            for (i, name) in [(1, "AbilityMinThrottleSeconds"), (2, "AbilityMaxThrottleSeconds")] {
                let path = format!("AIDifficultySettings[{difficulty}].{name}");
                match self.startup.script_catalog.get("game", "Dflt", &path).ok().and_then(parse_fixed) {
                    Some(value) => record[i] = value as u32,
                    None => self.ai_fail("0x1d343f0: CGame.AIDifficultySettings of the player record"),
                }
            }
            record[4] = 0;
        }
        self.ai_state_0d0.players.insert(player, record);
    }

    pub(super) fn ai_follow_ping_disabled(&mut self, disabled: bool) {
        self.ai_state_0d0.follow_disabled = disabled;
    }

    pub(super) fn ai_player_unit(&mut self, tag: u32, add: bool) {
        let list = &mut self.ai_state_0d0.player_units;
        match (add, list.iter().position(|&t| t == tag)) {
            (true, None) => list.push(tag),
            (false, Some(index)) => {
                list.swap_remove(index);
            }
            _ => {}
        }
    }

    /// `STriggerPingEvent` (case 1 of `0xc27af0` -> `0x1ce3ad0` -> `0x1d42a80`): the first team whose player has
    /// its bit in the pinger's alliance table 5 keeps the point until the clock plus `0x2f9b1dc` + `0x2f9b1e0`
    /// (`0x14000` each). Only the team pass drops it again. A ping of option -1 at an AI player's hero is a follow
    /// message instead, which needs a player in `+0xb0`, where the state is already missing.
    pub(super) fn ai_ping(&mut self, player: u32, unit: u32, point: [i32; 2], option: i32) {
        if !(-1..=5).contains(&option) || self.ai_team_representatives.is_empty() {
            return;
        }
        if player >= 16 {
            self.ai_fail("0x1d43870: a ping of a player above 15");
            return;
        }
        let mask = self.view().alliance_mask(5, player);
        let Some(team) = self.ai_team_representatives.iter().position(|&(p, _)| mask & (1 << p) != 0) else { return };
        // A ping at a hero of an AI player allied to the team, from a player who is not one, toggles the follow
        // list `+0xb0` instead (unless `AISetFollowPingDisabled`, `+0xb79`). Its entry takes the pinger's unit from
        // the script's `libGame_gv_players[..].lv_activeVehicle` / `lv_heroUnit` (`0x1ce4040`).
        let team_player = self.ai_team_representatives[team].0;
        let follows = option == -1 && self.ai_difficulty[player as usize].is_none() && !self.ai_state_0d0.follow_disabled
            && self.units.get(unit).is_some_and(|u| {
                self.ai_difficulty.get(usize::from(u.owner)).is_some_and(Option::is_some)
                    && self.startup.unit_flag(&u.unit_type, "Hero").unwrap_or(true)
                    && self.view().alliance_mask(5, u32::from(u.owner)) & (1 << team_player) != 0
            });
        if follows {
            self.ai_fail("0x1d42a80: the follow list +0xb0 (pinger's unit, 0x1ce4040)");
            return;
        }
        let expiry = self.game_time.wrapping_add(0x14000 + 0x14000);
        let entry = [point[0] as u32, point[1] as u32, expiry as u32, option as u32];
        self.ai_state_0d0.pings.entry(team).or_default().push(entry);
    }

    /// `AILaneUnitCreated` (`0x1cfc730`) for a live unit.
    pub(super) fn ai_lane_unit(&mut self, lane: u32, tag: u32, kind: u32) {
        if let Err(why) = self.try_ai_lane_unit(lane, tag, kind) {
            self.ai_state_0d0.fail(why);
        }
    }

    fn try_ai_lane_unit(&mut self, lane: u32, tag: u32, kind: u32) -> Result<(), String> {
        let index = lane.wrapping_sub(1) as usize;
        if kind != 6 && index >= self.ai_state_0d0.lanes.len() {
            return Ok(());
        }
        let Some(unit) = self.units.get(tag) else { return Ok(()) };
        // Alliance table 5, bit 11: side `+0x20`, else `+0x88`.
        let side = usize::from(self.view().alliance_mask(5, u32::from(unit.owner)) & (1 << 11) == 0);
        let seen = self.ai_seen(tag).expect("the unit is live");
        let value = self.ai_threat(tag)?;
        if kind == 0 {
            // 0x1d36b20: the member's kind from the unit's attributes, its cost the type's AIUtility.
            let member_kind = if self.ai_attribute(unit, "Heroic")? {
                return Err("0x993050: a heroic wave member".into());
            } else if self.ai_attribute(unit, "MapCreature")? || self.ai_attribute(unit, "MapBoss")? {
                2
            } else {
                u8::from(self.ai_attribute(unit, "Merc")?)
            };
            let cost = self.ai_unit_fixed(&unit.unit_type, "AIUtility")?;
            let merge = self.ai_range("LaneWaveMergeRange")?;
            let target = &mut self.ai_state_0d0.lanes[index];
            let (projected, distance) = project(&target.waypoints, seen.pos).unwrap_or_default();
            let member = Member { kind: member_kind, tag, pos: seen.pos, velocity: seen.velocity, projected,
                distance, cost, value };
            target.sides[side].add_minion(member, merge);
            return Ok(());
        }
        let structure = |target: &Lane, kind: u8| {
            let (projected, distance) = project(&target.waypoints, seen.pos).unwrap_or_default();
            Structure { kind, flag: 0, tag, pos: seen.pos, projected, distance, value }
        };
        let state = &mut self.ai_state_0d0;
        if kind == 6 {
            // 0x1d371a0: a core, a structure of kind 5 in every lane.
            state.cores[side] = tag;
            for target in &mut state.lanes {
                let entry = structure(target, 5);
                let (hero, count) = (target.hero, target.waypoints.len());
                target.sides[side].add_structure(entry, hero, count);
            }
        } else {
            let target = &mut state.lanes[index];
            let entry = structure(target, kind as u8 - 1);
            let (hero, count) = (target.hero, target.waypoints.len());
            target.sides[side].add_structure(entry, hero, count);
        }
        Ok(())
    }

    /// `0x1ce4270` -> `0x1d38d30`, once per game loop.
    pub(super) fn advance_ai_lanes(&mut self) {
        // `+0xb0 == 0`: only the lanes (`0x1d38d30`).
        let team_pass = self.ai_difficulty.iter().any(Option::is_some);
        if team_pass {
            if let Err(why) = self.ai_team_pass() {
                self.ai_state_0d0.fail(why);
            }
        }
        let mut lanes = std::mem::take(&mut self.ai_state_0d0.lanes);
        let done = self.tick_lanes(&mut lanes);
        self.ai_state_0d0.lanes = lanes;
        if let Err(why) = done {
            self.ai_state_0d0.fail(why);
        }
        if team_pass {
            self.ai_turn();
            self.ai_fail("0x1d44000 -> 0x1d716b0 (team goals) of 0x1ce4270");
        }
    }

    fn tick_lanes(&self, lanes: &mut [Lane]) -> Result<(), String> {
        if lanes.is_empty() {
            return Ok(());
        }
        let merge = self.ai_range("LaneWaveMergeRange")?;
        let split = self.ai_range("LaneWaveSplitRange")?;
        for lane in lanes {
            let (hero, waypoints) = (lane.hero, &lane.waypoints);
            for side in &mut lane.sides {
                // A: the members.
                for wave in &mut side.waves {
                    let mut kept = Vec::with_capacity(wave.members.len());
                    for mut member in std::mem::take(&mut wave.members) {
                        let Some(seen) = self.ai_seen(member.tag).filter(|s| !s.removed) else { continue };
                        if member.kind != 3 {
                            member.pos = seen.pos;
                            member.velocity = seen.velocity;
                            member.value = self.ai_threat(member.tag)?;
                            if let Some((projected, distance)) = project(waypoints, seen.pos) {
                                (member.projected, member.distance) = (projected, distance);
                            }
                        }
                        kept.push(member);
                    }
                    wave.members = kept;
                }
                side.regroup(merge, split);
                // G: the structures.
                let before = side.structures.len();
                let mut kept = Vec::with_capacity(before);
                for mut structure in std::mem::take(&mut side.structures) {
                    let Some(seen) = self.ai_seen(structure.tag).filter(|s| !s.removed) else {
                        if structure.kind == 4 {
                            side.flags[0] = 1;
                        }
                        continue;
                    };
                    let _ = seen;
                    let unit = self.units.get(structure.tag).ok_or("lane structure")?;
                    structure.value = self.ai_threat(structure.tag)?;
                    structure.flag = u16::from(self.view().unit_filter_bit(unit, "Invulnerable")?);
                    kept.push(structure);
                }
                side.structures = kept;
                if side.structures.len() != before {
                    side.structures_left(hero, waypoints.len());
                }
            }
        }
        Ok(())
    }

    /// `0x1ce2bd0`, handed to `run` as the field the word `0xd0` hashes.
    pub(in crate::stormreplay::world_start) fn crc_ai_state(
        &self,
        run: &mut dyn FnMut(Field<'_>) -> Result<u32, String>,
    ) -> Result<u32, String> {
        let state = &self.ai_state_0d0;
        if let Some(why) = &state.missing {
            return Err(format!("AI CRC: needs {why}"));
        }
        let words = |p: [i32; 2]| p.map(|v| v as u32);
        let waypoints: Vec<Vec<[u32; 4]>> = state.lanes.iter().map(|lane| {
            lane.waypoints.iter().map(|w| {
                let [x, y] = words(w.pos);
                [x, y, w.length as u32, w.inverse as u32]
            }).collect()
        }).collect();
        let sides: Vec<&Side> = state.lanes.iter().flat_map(|lane| &lane.sides).collect();
        let members: Vec<Vec<Vec<(u8, [u32; 10])>>> = sides.iter().map(|side| {
            side.waves.iter().map(|wave| {
                wave.members.iter().map(|m| {
                    let ([x, y], [vx, vy], [px, py]) = (words(m.pos), words(m.velocity), words(m.projected));
                    (m.kind, [m.tag, x, y, vx, vy, px, py, m.distance as u32, m.cost as u32, m.value as u32])
                }).collect()
            }).collect()
        }).collect();
        let groups: Vec<Vec<ai::Group<'_>>> = sides.iter().zip(&members).map(|(side, members)| {
            side.waves.iter().zip(members).map(|(wave, entries)| {
                let [x, y] = words(wave.center);
                ai::Group { entries, at_18: [x, y, wave.front as u32, wave.cost as u32, wave.value as u32, wave.id] }
            }).collect()
        }).collect();
        let structures: Vec<Vec<(u8, u16, [u32; 7])>> = sides.iter().map(|side| {
            side.structures.iter().map(|s| {
                let ([x, y], [px, py]) = (words(s.pos), words(s.projected));
                (s.kind, s.flag, [s.tag, x, y, px, py, s.distance as u32, s.value as u32])
            }).collect()
        }).collect();
        let side_view = |i: usize| {
            let side = sides[i];
            ai::Side {
                groups: &groups[i],
                entries: &structures[i],
                at_30: [side.step as u32, side.front_wave as u32, side.front_structure as u32,
                    side.front_kind1 as u32, side.core as u32, side.wave_counter],
                flags: side.flags,
            }
        };
        let lanes: Vec<ai::Lane<'_>> = state.lanes.iter().enumerate().map(|(i, lane)| ai::Lane {
            waypoints: &waypoints[i],
            at_18: words(lane.hero),
            sides: [side_view(2 * i), side_view(2 * i + 1)],
        }).collect();
        // 0x1d406c0: a team `0x1ce3c10` made, with what the team pass changed.
        let fresh = ai_team::Team::default();
        let known: Vec<(Vec<[u32; 11]>, Vec<[u32; 11]>)> = (0..self.ai_team_representatives.len()).map(|i| {
            let team = state.teams.get(&i).unwrap_or(&fresh);
            (team.others.iter().map(|k| k.words()).collect(), team.own.iter().map(|k| k.words()).collect())
        }).collect();
        let teams: Vec<Vec<Field<'_>>> = self.ai_team_representatives.iter().enumerate().map(|(index, &(player, core))| {
            let changed = state.teams.get(&index).unwrap_or(&fresh);
            let (others, own) = &known[index];
            let mut team = vec![
                Field::Byte(player as u8), Field::Byte(u8::from(changed.without_ai)), Field::Byte(index as u8),
                // +0x03, set by the team goals.
                Field::Byte(0),
                Field::Word(core), Field::Word(others.len() as u32),
            ];
            team.extend(others.iter().map(|k| Field::Words(k)));
            team.push(Field::Word(own.len() as u32));
            team.extend(own.iter().map(|k| Field::Words(&k[..10])));
            // +0x38 (0x1d3bd50), +0x40, +0x50.
            team.extend([Field::Word(changed.phase), Field::Byte(player as u8), Field::Word(changed.clock),
                Field::Word(u32::MAX)]);
            // +0x54, +0x60 (count, word).
            team.extend([Field::Word(0); 4]);
            team.push(Field::Words(&changed.settings));
            // The empty lists +0xb0.
            team.push(Field::Word(0));
            // +0xc8, then the empty lists +0xe0 and +0xf8.
            let pings = state.pings.get(&index).map_or(&[][..], Vec::as_slice);
            team.push(Field::Word(pings.len() as u32));
            team.extend(pings.iter().map(|ping| Field::Words(ping)));
            team.extend([Field::Word(0); 2]);
            team
        }).collect();
        let teams: Vec<Field<'_>> = teams.iter().map(|t| Field::Record(t)).collect();
        // 0x1d33e80 of a player `0x1ce41e0` initialised: difficulty 0xd, null links.
        let players = std::array::from_fn(|i| ai::Player {
            flag: i as u8,
            at_04: state.players.get(&(i as u32)).copied().unwrap_or([0xd, 0, 0, 0, 0]),
            links: [(None, 0), (None, 0)],
        });
        let nodes: Vec<([u32; 3], u16, u8)> = state.nodes.iter()
            .map(|(&tag, n)| ([tag, n.lane, n.wave], n.stale, n.player)).collect();
        let view = ai::State {
            header: state.cursor,
            lanes: &lanes,
            ordered_nodes: &nodes,
            at_48: state.cores,
            goals: Some(&[]),
            teams: &teams,
            ids: [&self.ai_danger_units, &state.player_units],
            at_b0: (0..16).filter(|&p| self.ai_difficulty[p].is_some()).fold(0, |mask, p| mask | 1 << p),
            players: &players,
            at_b60: &[],
            // +0xb78 (`AINotifyGameStarted`, `0x1cfdd20`) and +0xb79.
            flags: [u8::from(self.ai_game_started), u8::from(state.follow_disabled)],
        };
        let child = Child::AiState(&view);
        run(Field::Child(&child))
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
