//! The chance to win at a loop, from what the replay's own events say: levels, experience, towns, who is dead, the minute. The weights are
//! fitted (`replay-analyze train`) to matches that were played, and the file says to how many and how well it foretold those it had not seen.
use crate::source::Game;
use serde::{Deserialize, Serialize};

pub const FEATURES: usize = 7;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Model { pub matches: usize, pub weights: Vec<f64>, /// of the matches left out: how often the side it gave more was the winner
    pub right: f64, /// mean squared error; 0.25 is a coin
    pub brier: f64 }
impl Model {
    pub fn own() -> Self { serde_json::from_str(include_str!("model.json")).unwrap_or_default() }
    pub fn chance(&self, f: &[f64; FEATURES]) -> f64 { if self.weights.len() != FEATURES { return 0.5 } 1.0 / (1.0 + (-f.iter().zip(&self.weights).map(|(a, b)| a * b).sum::<f64>()).exp()) }
}
/// What changes by itself, once read.
pub struct Story { levels: [Vec<(u32, f64)>; 2], xp: [Vec<(u32, f64)>; 2], towns: [Vec<u32>; 2], dead: [Vec<(u32, u32)>; 2], gates: u32 }
impl Story {
    pub fn of(g: &Game) -> Self {
        let team = |place: f64| g.heroes.iter().find(|h| h.place as f64 == place).map(|h| h.team as usize);
        let mut s = Self { levels: Default::default(), xp: Default::default(), towns: Default::default(), dead: Default::default(), gates: g.gates };
        for e in g.named("LevelUp") { if let Some(t) = team(e.number("PlayerID")) { let l = e.number("Level"); if s.levels[t].last().is_none_or(|x| x.1 < l) { s.levels[t].push((e.at, l)) } } }
        for e in g.named("PeriodicXPBreakdown") { let t = (e.number("Team") as usize).wrapping_sub(1); if t < 2 { s.xp[t].push((e.at, ["MinionXP", "CreepXP", "HeroXP", "StructureXP", "TrickleXP"].iter().map(|k| e.number(k)).sum())) } }
        // whose town fell: the script's own TownID belongs to the side TownStructureInit names
        for e in g.named("TownStructureDeath") { if let Some(i) = g.named("TownStructureInit").find(|i| i.number("TownID") == e.number("TownID")) { let t = (i.number("Team") as usize).wrapping_sub(1); if t < 2 { s.towns[t].push(e.at) } } }
        for h in &g.heroes {
            for e in g.named("PlayerDeath").filter(|e| e.number("PlayerID") as u8 == h.place) {
                let back = g.revived.iter().filter(|r| h.tags.contains(&r.1) && r.0 > e.at).map(|r| r.0).min().unwrap_or(g.end + 1);
                s.dead[h.team as usize & 1].push((e.at, back));
            }
        }
        s
    }
    /// The loops the replay tells the experience of both sides at.
    pub fn told(&self) -> impl Iterator<Item = u32> + '_ { self.xp[0].iter().map(|x| x.0) }
    /// `xp`: the experience of both now, when it is known better than by the minute. The first side's against the other's: for the other side all signs turn, so there is no weight that is not one of these.
    pub fn features(&self, t: u32, xp: Option<(f64, f64)>) -> [f64; FEATURES] {
        let last = |v: &Vec<(u32, f64)>| v[..v.partition_point(|x| x.0 <= t)].last().map_or(0.0, |x| x.1);
        let minute = t.saturating_sub(self.gates) as f64 / 960.0;
        // a level itself is only experience counted in steps; what it opens is a talent
        let tiers = |k: usize| [4.0, 7.0, 10.0, 13.0, 16.0, 20.0].iter().filter(|t| **t <= last(&self.levels[k])).count() as f64;
        let tier = tiers(0) - tiers(1);
        let (a, b) = xp.unwrap_or((last(&self.xp[0]), last(&self.xp[1])));
        let xp = (a - b) / 1000.0;
        let fell = |k: usize| self.towns[k].iter().filter(|x| **x <= t).count() as f64;
        let down = |k: usize| self.dead[k].iter().filter(|x| x.0 <= t && t < x.1).count() as f64;
        let (towns, dead) = (fell(1) - fell(0), down(1) - down(0));
        let late = minute / 10.0;
        [tier, tier * late, xp, xp * late, towns, towns * late, dead * late]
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
