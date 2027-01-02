//! Towns: a fort or a keep with the towers, the gate, the walls and the well around it. The game's library gives out by them who has lost what, when
//! the wells go out and when the core can be hurt. No one says which stand together: they are found from where they stand.
use crate::{place::At, project::{Project, What}};

/// The game's library knows no more (`libGame_gv_townMaxTownCount`), and no more buildings of one (`libGame_gv_townMaxStructureCount`).
pub const MOST_TOWNS: usize = 30;
const MOST_PARTS: usize = 63;
/// A tower farther from every hall than that stands alone. On the game's own maps the farthest wall of a town is 17 cells from its hall.
const TOWN: f64 = 24.0;
/// So much of the ground around its buildings is the town's.
const AROUND: f64 = 2.0;
const HALL: &str = "TownTownHall";
const PARTS: [&str; 4] = ["TownCannonTower", "TownGate", "TownWall", "TownMoonwell"];

#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    /// 11 or 12, as the building's own.
    pub player: u8,
    /// From one, the upper one first (`Project::lanes`).
    pub lane: usize,
    /// The last one of its lane before the core.
    pub is_last: bool,
    /// The hall first.
    pub buildings: Vec<At>,
    /// Left, bottom, right, top.
    pub area: [f64; 4],
}
fn far(a: At, b: At) -> f64 {
    let [x, y] = a.minus(b).real();
    x.hypot(y)
}
/// From a place to a way of straight pieces.
fn off(at: At, way: &[At]) -> f64 {
    let [x, y] = at.real();
    way.windows(2).map(|two| {
        let ([ax, ay], [bx, by]) = (two[0].real(), two[1].real());
        let (dx, dy) = (bx - ax, by - ay);
        let part = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
        (x - ax - dx * part).hypot(y - ay - dy * part)
    }).fold(f64::INFINITY, f64::min)
}

impl Project {
    /// Only a map of one's own with lanes has them.
    pub fn towns(&self) -> Vec<Town> {
        let (lanes, Some(own)) = (self.lanes(), &self.own) else { return Vec::new() };
        if lanes.is_empty() {
            return Vec::new();
        }
        let all: Vec<(&str, u8, At)> = self.things().filter_map(|(_, thing)| if let What::Unit(name) = &thing.what { Some((name.as_str(), thing.player, thing.at)) } else { None }).filter(|one| matches!(one.1, 11 | 12)).collect();
        let mut towns: Vec<Town> = all.iter().filter(|one| one.0.starts_with(HALL)).take(MOST_TOWNS).map(|(_, player, at)| {
            let lane = (0..lanes.len()).min_by(|a, b| off(*at, &lanes[*a]).total_cmp(&off(*at, &lanes[*b]))).unwrap_or(0);
            Town { player: *player, lane: lane + 1, is_last: false, buildings: vec![*at], area: [0.0; 4] }
        }).collect();
        for (_, player, at) in all.iter().filter(|one| PARTS.iter().any(|part| one.0.starts_with(part))) {
            let near = towns.iter_mut().filter(|town| town.player == *player).map(|town| (far(town.buildings[0], *at), town)).filter(|one| one.0 < TOWN).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, town)) = near.filter(|(_, town)| town.buildings.len() < MOST_PARTS) {
                town.buildings.push(*at);
            }
        }
        for k in 0..towns.len() {
            let core = |town: &Town| far(town.buildings[0], own.cores[usize::from(town.player == 12)]);
            let own_core = core(&towns[k]);
            let is_last = !towns.iter().any(|other| (other.player, other.lane) == (towns[k].player, towns[k].lane) && core(other) < own_core);
            let town = &mut towns[k];
            town.is_last = is_last;
            town.area = town.buildings.iter().map(|at| at.real()).fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |[l, b, r, t], [x, y]| [l.min(x - AROUND), b.min(y - AROUND), r.max(x + AROUND), t.max(y + AROUND)]);
        }
        towns
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{kinds::Kinds, lines::{Course, Line}, own::Own, place::{Angle, Symmetry}, project::Thing};

    #[test]
    fn what_stands_around_a_hall_is_its_town() {
        let own = Own::new([120, 80], "S", 0, 0);
        let (slug, middle, cores) = (own.slug(), own.middle(), own.cores);
        let mut project = Project::new("x", &slug, middle);
        project.own = Some(own);
        assert_eq!(project.towns(), [], "no lanes");
        let [y, left, right] = [cores[0].real()[1], cores[0].real()[0], cores[1].real()[0]];
        project.new_line(Line { is_lane: true, points: cores.to_vec(), ..Line::new(Course::Road) });
        project.symmetry = Symmetry::LeftRight;
        let unit = |name: &str, x: f64, y: f64| Thing::unit(name, 11, At::of(x, y), Angle::of(0.0));
        project.put(&Kinds::default(), vec![unit("TownTownHallL2", left + 40.0, y), unit("TownTownHallL3", left + 14.0, y), unit("TownCannonTowerL2", left + 48.0, y + 4.0), unit("TownMercCampCaptureBeacon", left + 41.0, y), unit("TownMoonwellL3", left + 12.0, y - 5.0)]);
        let towns = project.towns();
        assert_eq!(towns.len(), 4);
        for town in &towns {
            let end = if town.player == 11 { left } else { right };
            let hall = (town.buildings[0].real()[0] - end).abs();
            assert_eq!((town.lane, town.is_last, town.buildings.len()), (1, hall < 20.0, 2), "{town:?}");
        }
        assert_eq!(towns.iter().filter(|town| town.player == 11).count(), 2);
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
