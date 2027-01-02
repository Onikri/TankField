//! A ground made for one map alone: how large it is, what it is covered with, where the two sides begin. Everything else is the editor's work over it.
use crate::{
    lines::{Course, Line},
    place::{At, Symmetry},
    project::Project,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    /// Cells one can walk on.
    pub size: [i32; 2],
    /// The set of the ground's textures (CTerrain), and which of its eight the ground and what lies around it begin with.
    pub set: String,
    pub floor: u8,
    pub around: u8,
    /// The cores and the places the heroes begin at: the blue side's first.
    pub cores: [At; 2],
    pub starts: [At; 2],
    /// The game's own sets it stands on besides what all maps have (`Pack`), in the order of their names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<String>,
}
/// A set of data of one of the game's battlegrounds: with it their machines, camps and belts can stand on a map of one's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pack {
    /// The file of the installation: `mods/heroesmapmods/battlegroundmapmods/KEY.stormmod`.
    pub key: &'static str,
    pub label: &'static str,
    pub has: &'static str,
}
pub const PACKS: [Pack; 7] = [
    Pack { key: "braxisholdoutdata", label: "Браксис", has: "Архангел" },
    Pack { key: "conveyorbelts", label: "Конвейеры", has: "Движущиеся ленты" },
    Pack { key: "gardenofterrordata", label: "Сад ужасов", has: "Ужас сада. Меняет и вид войск, башен" },
    Pack { key: "overwatchdata", label: "Overwatch", has: "Лагеря с турелью, лечением и брузаками, сами турели" },
    Pack { key: "starcraft", label: "Терраны", has: "Голиафы и вороны" },
    Pack { key: "volskayadata", label: "Завод Вольской", has: "Робот на двоих" },
    Pack { key: "warheadjunctiondata", label: "Ядерный полигон", has: "Слизень" },
];
/// The set a unit is in, when it is in none all maps have.
pub fn pack_of(name: &str) -> Option<&'static str> {
    let is = |all: &[&str]| all.iter().any(|begins| name.starts_with(begins));
    if is(&["ConveyorBelt"]) {
        Some("conveyorbelts")
    } else if is(&["OverwatchTurret", "OverwatchMechanic", "OWPickupChest", "MercDefenderMeleeBruiser", "MercDefenderMeleeIndividual", "HealingPulsePickup", "TurretPickup"]) {
        Some("overwatchdata")
    } else if is(&["TerranGoliath", "TerranRaven"]) {
        Some("starcraft")
    } else if is(&["TerranArchangel"]) {
        Some("braxisholdoutdata")
    } else if is(&["VolskayaVehicle"]) {
        Some("volskayadata")
    } else if is(&["VehiclePlantHorror", "PlantHorror"]) {
        Some("gardenofterrordata")
    } else if is(&["SlimeBoss"]) {
        Some("warheadjunctiondata")
    } else {
        None
    }
}
impl crate::project::Thing {
    /// The sets of data it needs.
    pub fn packs(&self) -> Vec<&'static str> {
        use crate::project::What;
        let mut all: Vec<&'static str> = match &self.what {
            What::Unit(name) => pack_of(name).into_iter().collect(),
            What::Camp(camp) => camp.kind.pack().into_iter().chain(camp.guards().iter().filter_map(|guard| pack_of(&guard.unit))).chain(camp.mercs().iter().filter_map(|unit| pack_of(unit))).collect(),
            _ => Vec::new(),
        };
        // what those sets stand on themselves (their own DocumentInfo)
        for (one, needs) in [("volskayadata", "overwatchdata"), ("braxisholdoutdata", "starcraft"), ("warheadjunctiondata", "starcraft")] {
            if all.contains(&one) {
                all.push(needs);
            }
        }
        all.sort_unstable();
        all.dedup();
        all
    }
}
/// The least and the most cells one can walk on, from side to side.
pub const SMALLEST: i32 = 48;
pub const LARGEST: i32 = 208;
/// So much ground lies around it where there is room: a picture of 21:9 sees no end of it (hots-formats, arena.rs).
const AROUND: i32 = 46;
/// The engine's grid has 256 cells from side to side at the most in the game's own maps.
const WHOLE: i32 = 256;
/// The game opens no more ways for troops.
pub const MOST_LANES: usize = 3;

impl Own {
    pub fn new(size: [i32; 2], set: &str, floor: u8, around: u8) -> Self {
        // whole blocks of eight cells with what lies around them
        let size = size.map(|side| (side.clamp(SMALLEST, LARGEST) + 1) / 2 * 2);
        let mut own = Self { size, set: set.to_owned(), floor, around, cores: [At::default(); 2], starts: [At::default(); 2], packs: Vec::new() };
        let [left, bottom, right, top] = own.square().map(f64::from);
        let middle = (bottom + top) / 2.0;
        own.cores = [At::of(left + 6.0, middle), At::of(right - 6.0, middle)];
        own.starts = [At::of(left + 14.0, middle), At::of(right - 14.0, middle)];
        own
    }
    /// All of the map, in cells.
    pub fn whole(&self) -> [i32; 2] {
        self.size.map(|side| (side + 2 * AROUND.min((WHOLE - side) / 2)).div_euclid(8) * 8)
    }
    /// Left, bottom, right, top of what one can walk on.
    pub fn square(&self) -> [i32; 4] {
        let whole = self.whole();
        let [left, bottom] = [0, 1].map(|k| (whole[k] - self.size[k]) / 2);
        [left, bottom, left + self.size[0], bottom + self.size[1]]
    }
    pub fn middle(&self) -> At {
        let [left, bottom, right, top] = self.square().map(f64::from);
        At::of((left + right) / 2.0, (bottom + top) / 2.0)
    }
    /// Nothing comes of a name the game has no set of.
    pub fn add_pack(&mut self, key: &str) {
        if PACKS.iter().any(|pack| pack.key == key) && !self.packs.iter().any(|has| has == key) {
            self.packs.push(key.to_owned());
            self.packs.sort_unstable();
        }
    }
    /// The name its ground goes by: the same words are the same ground, wherever the map is opened.
    pub fn slug(&self) -> String {
        let packs = if self.packs.is_empty() { String::new() } else { format!("-{}", self.packs.join("_")) };
        format!("own-{}x{}-{}-{}-{}{packs}", self.size[0], self.size[1], self.set, self.floor, self.around)
    }
    /// The ground of such a name, with the sides where they are at first.
    pub fn of_slug(slug: &str) -> Option<Self> {
        let mut parts = slug.strip_prefix("own-")?.split('-');
        let (wide, high) = parts.next()?.split_once('x')?;
        let (size, set) = ([wide.parse().ok()?, high.parse().ok()?], parts.next()?);
        let mut own = Self::new(size, set, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        if let Some(packs) = parts.next() {
            packs.split('_').for_each(|pack| own.add_pack(pack));
            // written as `slug` writes them, or it is no name of a ground
            if own.packs.join("_") != packs {
                return None;
            }
        }
        (own.size == size && own.floor < 8 && own.around < 8 && parts.next().is_none()).then_some(own)
    }
}
impl Project {
    /// The ways the troops go, from the blue core to the red one: the roads that are lanes, a point for every ten cells or so.
    pub fn lanes(&self) -> Vec<Vec<At>> {
        let Some(own) = &self.own else { return Vec::new() };
        let mut all: Vec<Vec<At>> = Vec::new();
        for (_, line) in self.lines().filter(|(_, line)| line.course == Course::Road && line.is_lane && line.points.len() > 1) {
            let way = Line::way(line);
            let last = way.len() - 1;
            let many = (last / 20).max(1);
            let one: Vec<At> = (0..=many).map(|k| way[k * last / many]).map(|[x, y]| At::of(x, y)).collect();
            let other: Vec<At> = one.iter().map(|at| line.symmetry.place(*at, self.middle)).collect();
            let is_new = line.symmetry != Symmetry::None && { let mut back = other.clone(); back.reverse(); !same(&one, &other) && !same(&one, &back) };
            all.push(one);
            if is_new {
                all.push(other);
            }
        }
        let far = |a: At, b: At| { let [x, y] = a.minus(b).real(); x.hypot(y) };
        for lane in &mut all {
            if far(lane[0], own.cores[0]) > far(lane[lane.len() - 1], own.cores[0]) {
                lane.reverse();
            }
        }
        // the first is the upper one, as the game names them
        let height = |lane: &Vec<At>| lane.iter().map(|at| at.real()[1]).sum::<f64>() / lane.len() as f64;
        all.sort_by(|a, b| height(b).total_cmp(&height(a)));
        all.truncate(MOST_LANES);
        all
    }
}
fn same(a: &[At], b: &[At]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| { let [x, y] = a.minus(*b).real(); x.hypot(y) < 2.0 })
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
