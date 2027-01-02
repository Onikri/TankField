//! The per-team part of `0x1ce4270` for a player in the AI mask `+0xb0`: the difficulty (`0x1d40620`), the known
//! units (`0x1d43890` / `0x1d44130` / `0x1d43d90`), the influence map's phase (`0x1d43fc0`), the ping expiry
//! (`0x1d43b50`) and the cursor `+0` / `+4`. Not ported: enemy heroes into the lane waves (`0x1d39b70`), the think
//! trees (`0x1cf7550`, `0x1d32940`) and the team goals (`0x1d44000` -> `0x1d716b0`).

use super::*;

/// A tree node at state `+0x20` (`0x1d36e40`): where a hero's unit was put.
#[derive(Clone, Copy)]
pub(super) struct Node {
    pub(super) lane: u32,
    pub(super) wave: u32,
    pub(super) stale: u16,
    pub(super) player: u8,
}

/// An entry of the lists `+0x08` (others, 0x2c bytes) and `+0x20` (own, 0x28 bytes, without `seen`).
#[derive(Clone, Copy, Default)]
pub(super) struct Known {
    tag: u32,
    pos: [i32; 2],
    value: i32,
    threat: i32,
    utility: i32,
    life: i32,
    shielded: i32,
    energy: i32,
    /// 1 stale, 2 dead, 4 Benign, 8 Hero, 0x10 TownStructureGate, 0x20 Tower or TownStructureCore, 0x40 a
    /// tower's target, 0x80 from the list `+0x90`.
    flags: u32,
    /// AI clock `0x3b76c60` when the team's player last saw it.
    seen: u32,
}

impl Known {
    pub(super) fn words(&self) -> [u32; 11] {
        [self.tag, self.pos[0] as u32, self.pos[1] as u32, self.value as u32, self.threat as u32, self.utility as u32,
            self.life as u32, self.shielded as u32, self.energy as u32, self.flags, self.seen]
    }
}

/// What the team pass changes in a team (`0x1d406c0`).
#[derive(Clone, Default)]
pub(super) struct Team {
    pub(super) others: Vec<Known>,
    pub(super) own: Vec<Known>,
    /// `+0x01`: no AI player of the team below difficulty 0xe.
    pub(super) without_ai: bool,
    /// `+0x98`: difficulty, `0x1d6f550`'s three words, the inverse of AllyThreatFactor.
    pub(super) settings: [u32; 5],
    /// `+0x38`: the influence map's phase (`0x1d3e780`), and `+0x40`, the loop it last ran.
    pub(super) phase: u32,
    pub(super) clock: u32,
}

/// `0x30c1a0`: `base` to the power `n` in 20.12.
fn power(base: i32, mut n: u32) -> i32 {
    let (mut result, mut base) = (0x1000, base);
    while n != 0 {
        if n & 1 != 0 {
            result = mul(result, base);
        }
        if n <= 1 {
            break;
        }
        base = mul(base, base);
        n >>= 1;
    }
    result
}

impl ReplayNativeWorld<'_> {
    /// The unit's playstyle flags: `CUnit.HeroPlaystyleFlags`, which `0x993050` reads of a unit without an AI
    /// controller. A `CBehaviorHeroPlaystyle` (query 9) would change them.
    fn ai_playstyle(&self, unit: &Unit) -> Result<u32, String> {
        for (link, stacks) in &unit.buffs {
            if stacks.iter().all(|s| s.state != 0) {
                continue;
            }
            if self.startup.script_catalog.record_class("behavior", link)? == "CBehaviorHeroPlaystyle" {
                return Err(format!("0x993050: the playstyle behavior {link} (query 9)"));
            }
        }
        let (_, layers) = self.startup.script_catalog.record_layers("unit", &unit.unit_type)?;
        let slots = crate::stormreplay::world_start::ScriptCatalog::array_slots(&layers, "HeroPlaystyleFlags")?;
        Ok(slots.iter().filter(|(_, n)| n.attribute("value") == Some("1")).fold(0, |flags, (&i, _)| flags | 1 << i))
    }

    /// `0x1d39b70`: the enemy heroes a team knows of join the waves of its side of the nearest lane.
    fn ai_lane_heroes(&mut self, team: &Team, player: u32, clock: i32) -> Result<(), String> {
        // Alliance table 5 (`0x35a1d90`), bit 11: side `+0x88`, else `+0x20`.
        let side = usize::from(self.view().alliance_mask(5, player) & (1 << 11) != 0);
        for lane in &mut self.ai_state_0d0.lanes {
            for wave in &mut lane.sides[side].waves {
                let before = wave.members.len();
                wave.members.retain(|m| m.kind != 3);
                if wave.members.len() != before {
                    measure(wave);
                }
            }
        }
        for node in self.ai_state_0d0.nodes.values_mut().filter(|n| u32::from(n.player) == player) {
            node.stale = 1;
        }
        // +0x8 hero, +0x2 dead.
        for known in team.others.iter().filter(|k| k.flags & 8 != 0 && k.flags & 2 == 0) {
            if known.tag == 0 || known.tag == u32::MAX {
                continue;
            }
            let Some(unit) = self.units.get(known.tag) else { continue };
            if has_state(unit, "DisableLaneTracking") != 0 {
                continue;
            }
            let mut best: Option<(usize, i32)> = None;
            for (index, lane) in self.ai_state_0d0.lanes.iter().enumerate() {
                let Some((point, _)) = project(&lane.waypoints, known.pos) else { continue };
                let distance = square(point, known.pos);
                if distance < best.map_or(i32::MAX, |b| b.1) {
                    best = Some((index, distance));
                }
            }
            // Within 0x2f9af0c (20.0) of the lane and seen in the last 0x2f9af08 of the AI clock.
            let Some((index, _)) = best.filter(|b| b.1 <= square([0x14000, 0], [0, 0])) else { continue };
            if clock.wrapping_sub(known.seen as i32) > 0x7000 {
                continue;
            }
            let mut cost = known.utility;
            // EHeroPlaystyle 25 TowerPusher: times 0x2f9aec4 (2.0).
            if self.ai_playstyle(unit)? & 1 << 25 != 0 {
                if self.ai_difficulty[usize::from(unit.owner) % 16].is_some() {
                    return Err("0x1cf7550: the playstyle flags of an AI controller".into());
                }
                cost = mul(cost, 0x2000);
            }
            let merge = self.ai_range("LaneWaveMergeRange")?;
            let lane = &mut self.ai_state_0d0.lanes[index];
            let (projected, distance) = project(&lane.waypoints, known.pos).unwrap_or_default();
            let member = Member { kind: 3, tag: known.tag, pos: known.pos, velocity: [0; 2], projected, distance,
                cost, value: known.value };
            let wave = lane.sides[side].add_minion(member, merge);
            self.ai_state_0d0.nodes.insert(known.tag,
                Node { lane: index as u32, wave, stale: 0, player: player as u8 });
        }
        self.ai_state_0d0.nodes.retain(|_, n| u32::from(n.player) != player || n.stale == 0);
        Ok(())
    }

    /// `0x1cf8880` for a hero: the value times `0x2f9a718` (0x10cc) to the power of `0x3678230[owner]`.
    pub(super) fn ai_hero_scale(&self, owner: u8, value: i32) -> i32 {
        mul(value, power(0x10cc, self.talent_tree_levels.get(usize::from(owner)).copied().unwrap_or(0)))
    }

    /// `0x99def0(unit, 1 << player, 0xf) >= 3`: the player sees the unit, or its `FogVisibility` is Snapshot.
    fn ai_sees(&self, unit: &Unit, player: u32) -> Result<bool, String> {
        let allied = u32::from(unit.owner) == player;
        if !allied && self.view().unit_filter_bit(unit, "Cloaked")? {
            return Err("0x99def0: a cloaked unit needs the detection mask 0x99e110".into());
        }
        if self.startup.unit_fog_visibility(&unit.unit_type)? == 2 {
            return Ok(true);
        }
        self.view().unit_visible_to(unit, player)
    }

    /// `0x1d44130`: one unit into a team's lists.
    fn ai_know(&self, team: &mut Team, player: u32, tag: u32, own: bool, listed: bool) -> Result<(), String> {
        let unit = self.units.get(tag).ok_or("0x1d44130: no unit")?;
        let tower = self.view().unit_filter_bit(unit, "Tower")? || self.startup.unit_flag(&unit.unit_type, "TownStructureCore")?;
        let list = if own { &mut team.own } else { &mut team.others };
        let index = match list.iter().position(|k| k.tag == tag) {
            Some(index) => {
                list[index].flags &= !1;
                index
            }
            None => {
                let mut flags = if self.startup.unit_flag(&unit.unit_type, "Hero")? { 8 } else { 0 };
                flags |= if listed { 0x80 } else { 0 };
                flags |= if tower { 0x20 } else { 0 };
                flags |= if self.startup.unit_flag(&unit.unit_type, "TownStructureGate")? { 0x10 } else { 0 };
                let utility = self.ai_unit_fixed(&unit.unit_type, "AIUtility")?;
                list.push(Known { tag, utility, flags, ..Known::default() });
                list.len() - 1
            }
        };
        let mut known = list[index];
        if !own && (known.flags & 0x20 != 0 || self.ai_sees(unit, player)?) {
            known.seen = self.game_time as u32;
        }
        let dead = !unit.is_alive();
        known.pos = [unit.position[0], unit.position[1]];
        known.flags = known.flags & !0x46 | if dead { 2 } else { 0 };
        if self.view().unit_filter_bit(unit, "Benign")? {
            known.flags |= 4;
        }
        known.threat = self.ai_unit_fixed(&unit.unit_type, "AIBaseThreat")?;
        known.value = if dead { 0 } else { self.ai_threat(tag)? };
        if own {
            // 0x1d40580: CGame.AIDifficultySettings[difficulty].AllyThreatFactor.
            known.value = mul(self.ai_difficulty_fixed(team.settings[0], "AllyThreatFactor")?, known.value);
        }
        // 0xaac0c0: the behaviors' shields count with the vital.
        if unit.buffs.values().flatten().any(|s| s.state == 0 && s.shield[1] != s.shield[0]) {
            return Err("0xaac0c0: a behavior shield on a known unit".into());
        }
        let left = |slot: usize| i64::from(unit.current_vitals[slot].max(0));
        let fraction = |slot: usize, clamp: bool| {
            let max = i64::from(unit.max_vitals[slot]);
            if max == 0 {
                return 0x1000;
            }
            let value = ((left(slot) << 12) / max) as i32;
            if clamp { value.clamp(0, 0x1000) } else { value }
        };
        known.life = fraction(0, false);
        known.shielded = fraction(0, true);
        known.energy = fraction(2, true);
        // Flag 0x40 is read from the order of a Tower (0x1d44130, `+0x140`).
        if known.flags & 0x20 != 0 && self.motion.as_ref().is_some_and(|m| m.has_order(tag)) {
            return Err("0x1d44130: the order target of a tower".into());
        }
        let list = if own { &mut team.own } else { &mut team.others };
        list[index] = known;
        Ok(())
    }

    fn ai_difficulty_fixed(&self, difficulty: u32, name: &str) -> Result<i32, String> {
        let path = format!("AIDifficultySettings[{difficulty}].{name}");
        let value = self.startup.script_catalog.get("game", "Dflt", &path)?;
        parse_fixed(value).ok_or_else(|| format!("CGame.{path}: {value:?}"))
    }

    /// The part of `0x1ce4270` behind `+0xb0 != 0`, up to the lane tick; then the cursor.
    pub(super) fn ai_team_pass(&mut self) -> Result<(), String> {
        let representatives = self.ai_team_representatives.clone();
        let clock = (self.game_time / hots_replay_core::tick::TICK) as u32;
        // Owner -> team through the reverse alliance table 0x35a1ea0 (kind 0); two teams make none.
        let mut owners = [None::<usize>; 16];
        let mut double = [false; 16];
        for (index, &(player, _)) in representatives.iter().enumerate() {
            for owner in 0..16u32 {
                if self.view().alliance_mask(0, owner) & (1 << player) == 0 {
                    continue;
                }
                let slot = &mut owners[owner as usize];
                if slot.is_some() || double[owner as usize] {
                    (*slot, double[owner as usize]) = (None, true);
                } else {
                    *slot = Some(index);
                }
            }
        }
        // +0x70 loses dead and removed units, +0x90 only removed ones; the last moves into the hole.
        let mut i = 0;
        while i < self.ai_danger_units.len() {
            if self.units.get(self.ai_danger_units[i]).is_some_and(Unit::is_alive) {
                i += 1;
            } else {
                self.ai_danger_units.swap_remove(i);
            }
        }
        let mut listed = std::mem::take(&mut self.ai_state_0d0.player_units);
        let mut i = 0;
        while i < listed.len() {
            if self.units.get(listed[i]).is_some() {
                i += 1;
            } else {
                listed.swap_remove(i);
            }
        }
        self.ai_state_0d0.player_units = listed.clone();
        for (index, &(player, _)) in representatives.iter().enumerate() {
            let mut team = self.ai_state_0d0.teams.remove(&index).unwrap_or_default();
            let done = self.ai_team_tick(&mut team, index, player, clock, &owners, &listed);
            self.ai_state_0d0.teams.insert(index, team);
            done?;
        }
        Ok(())
    }

    fn ai_team_tick(&mut self, team: &mut Team, index: usize, player: u32, clock: u32,
            owners: &[Option<usize>; 16], listed: &[u32]) -> Result<(), String> {
        let lowest = (0..16).filter(|&p| owners[p] == Some(index))
            .filter_map(|p| self.ai_difficulty[p]).fold(0xe, u32::min);
        team.without_ai = lowest == 0xe;
        let difficulty = if lowest == 0xe { 0xd } else { lowest };
        if team.settings[0] != difficulty {
            team.settings[0] = difficulty;
            team.settings[1] = self.ai_difficulty_fixed(difficulty, "TeamAbilityMinThrottleSeconds")? as u32;
            team.settings[2] = self.ai_difficulty_fixed(difficulty, "TeamAbilityMaxThrottleSeconds")? as u32;
            let factor = self.ai_difficulty_fixed(difficulty, "AllyThreatFactor")?;
            team.settings[4] = if factor == 0 { 0x1000 } else { (0x100_0000 / factor) as u32 };
        }
        // 0x1d43890.
        for known in team.others.iter_mut().chain(&mut team.own) {
            known.flags |= 1;
        }
        let danger = self.ai_danger_units.clone();
        for (units, from_list) in [(&danger[..], false), (listed, true)] {
            for &tag in units {
                let owner = usize::from(self.units.get(tag).ok_or("0x1ce4270: listed unit")?.owner);
                let own = owners.get(owner).copied().flatten() == Some(index);
                self.ai_know(team, player, tag, own, from_list)?;
            }
        }
        // 0x1d43d90.
        for list in [&mut team.others, &mut team.own] {
            let mut i = 0;
            while i < list.len() {
                if list[i].flags & 1 == 0 {
                    i += 1;
                } else {
                    list.swap_remove(i);
                }
            }
        }
        // 0x1d43fc0 -> 0x1d3e780: phase 0 waits for its player's loop of 32, the others advance.
        if team.clock != clock {
            team.phase = match team.phase {
                0 => u32::from(clock & 31 == (player & 1) << 4),
                15 => 0,
                phase => phase + 1,
            };
            team.clock = clock;
        }
        // 0x1d43b50: pings whose time is up leave in order.
        if let Some(pings) = self.ai_state_0d0.pings.get_mut(&index) {
            let now = self.game_time;
            pings.retain(|ping| (ping[2] as i32).wrapping_sub(now) > 0);
        }
        self.ai_lane_heroes(team, player, self.game_time)
    }

    /// `0x1ce4270` after the lane tick: `+0` is the team whose turn it is, `+4` the half of the turn.
    pub(super) fn ai_turn(&mut self) {
        let count = self.ai_team_representatives.len() as i32;
        if count == 0 {
            return;
        }
        let [cursor, half] = &mut self.ai_state_0d0.cursor;
        if *cursor as i32 >= count {
            (*cursor, *half) = (0, 0);
        }
        if *half != 0 {
            *cursor += 1;
            *half = 0;
        } else {
            *half = 1;
        }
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
