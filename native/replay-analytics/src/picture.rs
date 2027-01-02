//! What a map beside the report needs: the ground, the buildings, and for every moment where the ten were, how they came there and what
//! the enemy could still use (`zones`).
use crate::{report::Report, zones, Recording, Tick, Zone, SECOND};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Building { pub at: [f32; 2], pub team: u8, /// its radius in cells
    pub size: f32, /// the loop it was built: a side can take a town
    #[serde(default)] pub came: u32, /// the loop it fell; u32::MAX: it stood to the end
    pub gone: u32 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Standing { pub place: u8, pub at: [f32; 2], pub alive: bool, /// share of its life
    pub life: f32, /// the way to `at`, the oldest first
    pub way: Vec<[f32; 2]> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Scene { pub at: u32, pub heroes: Vec<Standing>, pub zones: Vec<Zone> }
/// `scenes` go with the report's moments, one for each.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Picture { /// rows from below of 2 x 2 cells: '1' can be walked on
    pub ground: Vec<String>, pub buildings: Vec<Building>, pub scenes: Vec<Scene> }

/// Before a death the picture stands still this long: then something could have been done.
const BEFORE: Tick = 2 * SECOND;
const WAY: Tick = 6 * SECOND;

pub fn picture(rec: &Recording, report: &Report) -> Picture {
    let cut = |v: f32| (v * 10.0).round() / 10.0;
    let short = |p: [f32; 2]| [cut(p[0]), cut(p[1])];
    let scenes = report.moments.iter().map(|m| {
        let at = if m.id == "mistake" && !m.players.is_empty() || m.id == "blind_death" { m.at.saturating_sub(BEFORE) } else { m.at }.max(rec.first);
        let heroes = rec.source.game.heroes.iter().filter(|h| rec.hero(h.place, at).here).map(|h| {
            let now = rec.hero(h.place, at);
            let mut way = Vec::new();
            for t in (at.saturating_sub(WAY).max(rec.first)..=at).step_by(4) {
                let then = rec.hero(h.place, t);
                if !then.alive { way.clear() } else if way.last() != Some(&short(then.at)) { way.push(short(then.at)) }
            }
            Standing { place: h.place, at: short(now.at), alive: now.alive, life: if now.life_max > 0.0 { cut(10.0 * now.life / now.life_max) / 10.0 } else { 0.0 }, way }
        }).collect();
        Scene { at, heroes, zones: zones(rec, at) }
    }).collect();
    let buildings = rec.structures.iter().map(|s| Building { at: short(s.place), team: s.team + 1, size: rec.source.catalog.units.get(&s.kind).map_or(1.0, |u| u.radius), came: s.came, gone: s.gone }).collect();
    Picture { ground: rec.source.catalog.ground.clone(), buildings, scenes }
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
