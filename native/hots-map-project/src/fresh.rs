//! A whole map out of a few wishes and a number: cores, ways between them, camps, forests, mountains, water, villages. It is made of what the user
//! draws with too, so that everything in it can be moved and changed afterwards.
use crate::{
    area::Area,
    camp::{Camp, CampKind, MOST_CAMPS},
    kinds::Kinds,
    lines::{Course, Line},
    own::Own,
    place::{Angle, At, Fixed, Symmetry},
    project::{Project, Thing},
    paint::BLOCK,
    relief::PARTS,
    scatter::Chance,
    sculpt::{layers_of, Bed, Make, Rolling, Sculpt, Weather},
    template::{self, Family, Sort},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub name: String,
    pub size: [i32; 2],
    /// Of the things it is made of; the ground's textures too (`set` may be another one, with its own floor).
    pub family: &'static str,
    /// Which of the set's eight textures the ground has, and what lies around it.
    pub floor: u8,
    pub around: u8,
    pub seed: u32,
    /// Turn, LeftRight or None.
    pub symmetry: Symmetry,
    /// 0 to 3.
    pub lanes: u8,
    /// Forts and towers along the lanes.
    pub towns: bool,
    /// In all: both sides together.
    pub camps: u8,
    /// 0 to 1: how much of the free ground each of them takes.
    pub forests: Fixed,
    pub mountains: Fixed,
    pub swamps: Fixed,
    pub meadows: Fixed,
    pub is_river: bool,
    /// So many on a side.
    pub villages: u8,
    /// Animals that go about.
    pub beasts: bool,
    /// The open ground between all of that: cells from its lowest place to the highest, what shape it has, how much rain has gone over it, 0 to 1.
    pub hills: Fixed,
    pub make: Make,
    pub rain: Fixed,
    /// Its textures go by how steep and how hollow it is.
    pub is_dressed: bool,
}
impl Default for Wanted {
    fn default() -> Self {
        let family = &template::FAMILIES[0];
        Self {
            name: "Новая карта".to_owned(), size: SIZES[1].1, family: family.key, floor: family.floor, around: family.around, seed: 1, symmetry: Symmetry::Turn, lanes: 2, towns: false, camps: 4,
            forests: Fixed::of(0.45), mountains: Fixed::of(0.2), swamps: Fixed::of(0.1), meadows: Fixed::of(0.25), is_river: false, villages: 1, beasts: true, hills: Fixed::of(1.5), make: Make::Hills, rain: Fixed::of(0.4), is_dressed: true,
        }
    }
}
impl Wanted {
    /// Only the ground, the cores and the starts.
    pub fn bare(self) -> Self {
        Self { lanes: 0, towns: false, camps: 0, forests: Fixed(0), mountains: Fixed(0), swamps: Fixed(0), meadows: Fixed(0), is_river: false, villages: 0, beasts: false, hills: Fixed(0), is_dressed: false, ..self }
    }
    pub fn with_family(mut self, key: &str) -> Self {
        let family = Family::of(key);
        (self.family, self.floor, self.around) = (family.key, family.floor, family.around);
        self
    }
    pub fn own(&self) -> Own {
        Own::new(self.size, Family::of(self.family).set, self.floor, self.around)
    }
}
/// The cells one can walk on.
pub const SIZES: [(&str, [i32; 2]); 4] = [("Дуэль", [64, 48]), ("Арена", [100, 68]), ("Поле битвы", [160, 120]), ("Огромная", [208, 160])];

type Place = [f64; 2];
fn far(a: Place, b: Place) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn from_way(way: &[Place], at: Place) -> f64 {
    way.windows(2).map(|pair| {
        let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let t = (((at[0] - pair[0][0]) * dx + (at[1] - pair[0][1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
        far(at, [pair[0][0] + dx * t, pair[0][1] + dy * t])
    }).fold(f64::MAX, f64::min)
}

/// The open ground of a new map (`fresh`): its hills and its textures. `textures`: the eight of its set. It belongs to the map from the beginning, it is no
/// step of its history.
pub fn landscape(project: &mut Project, wanted: &Wanted, textures: &[String; 8]) {
    let Some([wide, high]) = project.own.as_ref().map(Own::whole) else { return };
    let height = wanted.hills.real().clamp(0.0, 6.0);
    let layers = if wanted.is_dressed { Family::of(wanted.family).dress() } else { Vec::new() };
    if height <= 0.0 && layers.is_empty() {
        return;
    }
    let below = |x: i32, y: i32| ((0..=wide).contains(&x) && (0..=high).contains(&y)).then_some(8 * PARTS);
    let blocks = (0..high / BLOCK).flat_map(|y| (0..wide / BLOCK).map(move |x| ([x, y], 0))).collect();
    let sculpt = Sculpt {
        rolling: Rolling { make: wanted.make, height, seed: wanted.seed, ..Rolling::default() },
        weather: Weather { rain: if height > 0.0 { wanted.rain.real().clamp(0.0, 1.0) } else { 0.0 }, slides: 0.0 },
        shut: Some(1.0),
        layers,
    };
    let of = layers_of(&sculpt.layers, textures, &blocks);
    let made = Bed::new(project, [wide + 1, high + 1], &below).sculpt(&sculpt, &of);
    project.sculpted(made);
}
/// `kinds`: what the engine's book says of buildings; an empty one is good enough for a picture.
pub fn fresh(wanted: &Wanted, kinds: &Kinds) -> Project {
    let family = Family::of(wanted.family);
    let own = wanted.own();
    let mut project = Project::new(&wanted.name, &own.slug(), own.middle());
    project.symmetry = wanted.symmetry;
    let mut chance = Chance(u64::from(wanted.seed).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xf4e5);
    let [left, bottom, right, top] = own.square().map(f64::from);
    let (wide, high) = (right - left, top - bottom);
    let middle = own.middle();
    let [mx, my] = middle.real();
    let cores = own.cores.map(At::real);
    let starts = own.starts.map(At::real);
    project.own = Some(own);
    let by = wanted.symmetry;
    let other = |at: Place| by.place(At::of(at[0], at[1]), middle).real();

    // ---- ways: their first half is chance, the second is the first one's other side
    let mut ways: Vec<Vec<Place>> = Vec::new();
    let mut road = |project: &mut Project, points: Vec<Place>, symmetry: Symmetry| {
        let line = Line {
            points: points.iter().map(|at| At::of(at[0], at[1])).collect(), width: Fixed::of(5.0), soft: Fixed::of(1.2), rough: Fixed::of(0.6), texture: family.way().to_owned(), is_lane: true, symmetry, ..Line::new(Course::Road)
        };
        ways.push(line.way());
        if symmetry != Symmetry::None {
            ways.push(line.way().into_iter().map(other).collect());
        }
        project.new_line(line);
    };
    let sway = (high * 0.07).min(6.0);
    let mut off = |much: f64| (chance.next() * 2.0 - 1.0) * much;
    if wanted.lanes % 2 == 1 {
        let (a, b) = (off(sway), off(sway * 0.8));
        let turned = |k: f64, off: f64| [mx + wide * k, my + if by == Symmetry::LeftRight { off } else { -off }];
        road(&mut project, vec![cores[0], [mx - wide * 0.24, my + a], [mx - wide * 0.09, my + b], turned(0.09, b), turned(0.24, a), cores[1]], Symmetry::None);
    }
    if wanted.lanes >= 2 {
        let reach = high * 0.5 - (high * 0.1).clamp(5.0, 12.0);
        let (a, b, c) = (off(wide * 0.03), off(sway * 0.6), off(sway * 0.6));
        let arc = |up: f64, b: f64, c: f64| vec![cores[0], [left + wide * 0.16 + a, my + up * (reach * 0.72 + b)], [left + wide * 0.32, my + up * (reach + c.min(2.0))], [right - wide * 0.32, my + up * (reach + b.min(2.0))], [right - wide * 0.16 + a, my + up * (reach * 0.72 + c)], cores[1]];
        if by == Symmetry::Turn {
            road(&mut project, arc(1.0, b, c), Symmetry::Turn);
        } else {
            let (d, e) = (off(sway * 0.6), off(sway * 0.6));
            let [c, e] = if by == Symmetry::LeftRight { [b, d] } else { [c, e] };
            let even = |mut points: Vec<Place>| { if by == Symmetry::LeftRight { points[4][0] = 2.0 * mx - points[1][0] } points };
            road(&mut project, even(arc(1.0, b, c)), Symmetry::None);
            road(&mut project, even(arc(-1.0, d, e)), Symmetry::None);
        }
    }

    // ---- what has a place of its own already: the middle and how far around it is free
    let mut taken: Vec<(Place, f64)> = cores.iter().map(|at| (*at, 11.0)).chain(starts.iter().map(|at| (*at, 8.0))).collect();
    let mut wet: Vec<Vec<Place>> = Vec::new();
    if wanted.is_river {
        let bends = [chance.next(), chance.next()].map(|x| (x * 2.0 - 1.0) * wide * 0.1);
        let mut points = vec![[mx + bends[0], top + 5.0], [mx + bends[1], my + high * 0.25], [mx, my]];
        let rest: Vec<Place> = points[..2].iter().rev().map(|at| if by == Symmetry::Turn { other(*at) } else { [2.0 * mx - at[0], 2.0 * my - at[1]] }).collect();
        points.extend(rest);
        if by == Symmetry::LeftRight {
            points.iter_mut().for_each(|at| at[0] = mx);
        }
        let line = Line { points: points.iter().map(|at| At::of(at[0], at[1])).collect(), width: Fixed::of(6.0), soft: Fixed::of(3.0), rough: Fixed::of(1.0), texture: family.shore().to_owned(), water: "KingsCrestGardens".to_owned(), ..Line::new(Course::River) };
        wet.push(line.way());
        project.new_line(line);
    }
    let is_half = |at: Place| by == Symmetry::None || at[0] < mx - 1.0;
    let from_ways = |at: Place| ways.iter().map(|way| from_way(way, at)).fold(f64::MAX, f64::min);
    let from_water = |at: Place| wet.iter().map(|way| from_way(way, at) - 5.0).fold(f64::MAX, f64::min);
    let from_sides = |at: Place| (at[0] - left).min(right - at[0]).min(at[1] - bottom).min(top - at[1]);
    let double = |taken: &mut Vec<(Place, f64)>, at: Place, reach: f64| {
        taken.push((at, reach));
        if by != Symmetry::None {
            taken.push((other(at), reach));
        }
    };
    // the freest of some places for something so wide; `near`: how far a way may be at the most
    let mut find = |taken: &[(Place, f64)], reach: f64, near: f64| -> Option<Place> {
        let mut best: Option<(f64, Place)> = None;
        for _ in 0..240 {
            let at = [left + chance.next() * wide, bottom + chance.next() * high];
            let ways = from_ways(at);
            let free = taken.iter().map(|(other, wide)| far(*other, at) - wide - reach).fold(f64::MAX, f64::min).min(ways - reach - 1.5).min(from_water(at) - reach).min(from_sides(at) - reach * 0.8);
            let is_whole = by == Symmetry::None || far(at, other(at)) > reach * 2.0 + 2.0;
            if is_half(at) && is_whole && free > 0.0 && ways < near {
                let worth = free.min(6.0) + chance.next() * 3.0;
                if best.is_none_or(|best| worth > best.0) {
                    best = Some((worth, at));
                }
            }
        }
        best.map(|best| best.1)
    };

    // ---- villages, then camps
    for _ in 0..wanted.villages {
        let reach = (wide.min(high) * 0.17).clamp(9.0, 15.0);
        let Some(at) = [reach, reach * 0.8, reach * 0.65].iter().find_map(|reach| Some((find(&taken, *reach, f64::MAX)?, *reach))) else { break };
        let mut area = template::area(Sort::Village, family).round(At::of(at.0[0], at.0[1]), at.1);
        area.symmetry = by;
        area.seed = wanted.seed.wrapping_mul(31).wrapping_add(taken.len() as u32);
        if !wanted.beasts {
            area.herds.clear();
        }
        project.new_area(area);
        double(&mut taken, at.0, at.1 + 1.0);
    }
    let sides = if by == Symmetry::None { 1 } else { 2 };
    let camps = usize::from(wanted.camps).min(MOST_CAMPS) / sides;
    let mut things = Vec::new();
    for k in 0..camps {
        let Some(at) = find(&taken, 6.0, f64::MAX).or_else(|| find(&taken, 4.5, f64::MAX)) else { break };
        let kind = [CampKind::Siege, CampKind::Knights, CampKind::Boss][if k % 5 == 4 { 2 } else { k % 2 }];
        // it looks at the nearest way
        let to = ways.iter().flatten().min_by(|a, b| far(**a, at).total_cmp(&far(**b, at))).copied().unwrap_or([mx, my]);
        things.push(Thing::camp(Camp::new(kind), At::of(at[0].round(), at[1].round()), Angle::of((to[1] - at[1]).atan2(to[0] - at[0]).to_degrees())));
        double(&mut taken, at, 7.0);
    }
    if wanted.towns {
        for way in ways.iter().filter(|_| by != Symmetry::None || !ways.is_empty()) {
            // from the blue core out; the red side's are the other side's
            let way: Vec<Place> = if far(way[0], cores[0]) < far(way[way.len() - 1], cores[0]) { way.clone() } else { way.iter().rev().copied().collect() };
            let last = way.len() - 1;
            for (part, hall, tower) in [(0.36, "TownTownHallL2", "TownCannonTowerL2Standalone"), (0.2, "TownTownHallL3", "TownCannonTowerL3Standalone")] {
                let k = (last as f64 * part) as usize;
                let (at, next) = (way[k], way[(k + 2).min(last)]);
                let long = far(at, next).max(1e-6);
                let ahead = [(next[0] - at[0]) / long, (next[1] - at[1]) / long];
                let place = |on: f64, aside: f64| At::of((at[0] + ahead[0] * on - ahead[1] * aside).round(), (at[1] + ahead[1] * on + ahead[0] * aside).round());
                let inward = if at[1] > my { -1.0 } else { 1.0 };
                for (name, at) in [(hall, place(0.0, 7.0 * inward)), (tower, place(5.0, 4.5)), (tower, place(5.0, -4.5))] {
                    things.push(Thing::unit(name, 11, at, Angle::of(ahead[1].atan2(ahead[0]).to_degrees())));
                    double(&mut taken, at.real(), if name == hall { 5.0 } else { 3.0 });
                }
            }
        }
    }
    if !things.is_empty() {
        // both sides of a lane that is its own other side would stand twice
        let mut stands: Vec<(Place, f64)> = Vec::new();
        things.retain(|thing| {
            let (at, wide) = (thing.at.real(), if thing.is_camp() { 4.0 } else { 2.5 });
            let is_free = stands.iter().all(|(other, radius)| far(*other, at) > radius.min(wide)) && at[0] > left + 2.0 && at[0] < right - 2.0 && at[1] > bottom + 1.0 && at[1] < top - 1.0;
            if is_free {
                stands.push((at, wide));
                stands.push((other(at), wide));
            }
            is_free
        });
        project.put(kinds, things);
    }

    // ---- forests and the rest: from places far from each other outwards, until something else begins
    let shares = [(Sort::Forest, wanted.forests), (Sort::Mountains, wanted.mountains), (Sort::Swamp, wanted.swamps), (Sort::Meadow, wanted.meadows)].map(|(sort, share)| (sort, share.real().clamp(0.0, 1.0)));
    let whole: f64 = shares.iter().map(|share| share.1).sum();
    if whole > 0.0 {
        let part = 1.0 / whole.max(1.0);
        // an area is no larger than so, and the engine has to bear all of them together
        let most = (wide.min(high) * 0.3).clamp(9.0, 20.0);
        let step = most * 1.25;
        let mut blobs: Vec<Place> = Vec::new();
        for _ in 0..1200 {
            let at = [left - 3.0 + chance.next() * (wide + 6.0), bottom - 3.0 + chance.next() * (high + 6.0)];
            let free = taken.iter().all(|(other, reach)| far(*other, at) > reach + 1.5) && from_ways(at) > 5.0 && from_water(at) > 2.0;
            if free && is_half(at) && blobs.iter().all(|other| far(*other, at) > step) && (by == Symmetry::None || far(at, other(at)) > step * 0.8) {
                blobs.push(at);
            }
        }
        // the sorts are dealt out like cards, so that their shares are true also of a few
        let owed = shares.map(|share| share.1 * part);
        let mut dealt = [0.0; 4];
        let empty = (1.0 - whole).max(0.0);
        let mut nothing = 0.0;
        for (k, at) in blobs.iter().copied().enumerate() {
            let done = k as f64 + 1.0;
            let want = |j: usize, dealt: &[f64; 4]| owed[j] * done - dealt[j];
            let j = (0..4).max_by(|a, b| want(*a, &dealt).total_cmp(&want(*b, &dealt))).unwrap_or(0);
            if empty * done - nothing > want(j, &dealt) {
                nothing += 1.0;
                continue;
            }
            dealt[j] += 1.0;
            let mut points = Vec::new();
            for corner in 0..14 {
                let turn = f64::from(corner) / 14.0 * std::f64::consts::TAU + chance.next() * 0.2;
                let (sin, cos) = turn.sin_cos();
                let reach = most * (0.75 + chance.next() * 0.35);
                let is_open = |r: f64| {
                    let place = [at[0] + r * cos, at[1] + r * sin];
                    let near = blobs.iter().chain(std::iter::once(&at)).filter(|other| **other != at).map(|other| far(*other, place)).fold(f64::MAX, f64::min).min(if by == Symmetry::None { f64::MAX } else { blobs.iter().map(|blob| far(other(*blob), place)).fold(f64::MAX, f64::min) });
                    from_ways(place) > 4.2 && from_water(place) > 0.5 && near > r * 0.92 && taken.iter().all(|(other, reach)| far(*other, place) > *reach) && from_sides(place) > -7.0
                };
                let r = (1..=(reach * 2.0) as i32).map(|k| f64::from(k) / 2.0).take_while(|r| is_open(*r)).last().unwrap_or(1.0);
                points.push(At::of(at[0] + r * cos, at[1] + r * sin));
            }
            let mut area: Area = template::area(shares[j].0, family);
            (area.points, area.origin, area.symmetry) = (points, At::of(at[0], at[1]), by);
            area.seed = wanted.seed.wrapping_mul(7919).wrapping_add(k as u32 + 1);
            if !wanted.beasts {
                area.herds.clear();
            }
            // on a large map the trees stand wider: the engine draws them all
            let thin = (wide * high / 9000.0).sqrt().clamp(1.0, 1.7);
            area.growth.iter_mut().for_each(|growth| growth.every = Fixed::of(growth.every.real() * thin));
            project.new_area(area);
        }
    }
    project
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
