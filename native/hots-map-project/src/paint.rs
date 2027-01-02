//! What the user painted over the ground: at each point so much of each of the eight textures, and what is left of 15 is the ground below as it was.
//! So a map's own paint is never in the project, and wiping leads back to it.
//!
//! Measured on the fifteen maps of the game (`t3TextureMasks`, 26.12.2026): eight points a cell, eight layers of four bits, the eight of a point make 15
//! together. A block of eight by eight cells has one set of eight textures (`blockTextureSetList`), a map up to eight sets.
use crate::place::{At, Symmetry, ONE};
use crate::grain::{Stain, MOST_STAINS};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// So many points a cell has along a side.
pub const POINTS: i32 = 8;
/// A square of the paint is a block of the map: so many cells along a side.
pub const BLOCK: i32 = 8;
/// So many points along a side of it.
pub const SIDE: i32 = POINTS * BLOCK;
/// All the parts of a point together.
pub const WHOLE: i32 = 15;
const COUNT: usize = (SIDE * SIDE) as usize;

/// The parts of a point, the first texture in the lowest four bits.
pub fn parts(point: u32) -> [i32; 8] {
    std::array::from_fn(|k| (point >> (4 * k) & 15) as i32)
}
pub(crate) fn packed(parts: [i32; 8]) -> u32 {
    parts.iter().enumerate().map(|(k, part)| (*part as u32 & 15) << (4 * k)).sum()
}
/// Whole parts that make 15 with what is left of the ground (the ninth): the largest rests get what is missing.
pub(crate) fn whole(share: [f32; 9]) -> u32 {
    let sum: f32 = share.iter().sum();
    let share = share.map(|s| if sum > 0.0 { s / sum * WHOLE as f32 } else { 0.0 });
    // a hair more, so that 3.9999998 is 4
    let mut part = share.map(|s| (s + 1e-3) as i32);
    while part.iter().sum::<i32>() < WHOLE {
        let rest = |k: usize| share[k] - part[k] as f32;
        let most = (0..9).rev().max_by(|a, b| rest(*a).total_cmp(&rest(*b))).unwrap_or(8);
        part[most] += 1;
    }
    packed(std::array::from_fn(|k| part[k]))
}
fn shares(point: u32) -> [f32; 9] {
    let parts = parts(point);
    let left = WHOLE - parts.iter().sum::<i32>();
    std::array::from_fn(|k| parts.get(k).map_or(left, |part| *part) as f32)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Coat(Arc<[u32; COUNT]>);
impl Coat {
    /// None: nothing is painted there.
    pub(crate) fn of(points: Vec<u32>) -> Option<Self> {
        let points: Box<[u32; COUNT]> = points.into_boxed_slice().try_into().ok()?;
        points.iter().any(|point| *point != 0).then(|| Self(Arc::from(points)))
    }
    /// Row by row from below.
    pub fn points(&self) -> &[u32] {
        &self.0[..]
    }
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
/// As it stands in the file: how many alike, and what they are.
impl From<Coat> for String {
    fn from(coat: Coat) -> Self {
        let run = |run: &[u32]| if run.len() == 1 { format!("{:x}", run[0]) } else { format!("{}*{:x}", run.len(), run[0]) };
        coat.0.chunk_by(|a, b| a == b).map(run).collect::<Vec<_>>().join(" ")
    }
}
impl TryFrom<String> for Coat {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        let mut all = Vec::with_capacity(COUNT);
        for run in text.split_whitespace() {
            let (many, point) = run.split_once('*').unwrap_or(("1", run));
            let (many, point) = many.parse::<usize>().ok().zip(u32::from_str_radix(point, 16).ok()).ok_or_else(|| format!("краска «{run}»"))?;
            if parts(point).iter().sum::<i32>() > WHOLE || many > COUNT - all.len() {
                return Err(format!("краска «{run}»"));
            }
            all.resize(all.len() + many, point);
        }
        let all: Box<[u32; COUNT]> = all.into_boxed_slice().try_into().map_err(|_| format!("в квадрате краски не {COUNT} точек"))?;
        Ok(Self(Arc::from(all)))
    }
}

/// One square before and after a stroke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dye {
    pub at: [i32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Coat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Coat>,
}
/// Another texture in one of the places of the map's list: eight for each set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Swap {
    pub place: u8,
    /// None: as the ground below has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paint {
    coats: BTreeMap<[i32; 2], Coat>,
    /// By their name in the game's data (CTerrainTex).
    textures: BTreeMap<u8, String>,
}
fn split(x: i32, y: i32) -> ([i32; 2], usize) {
    ([x.div_euclid(SIDE), y.div_euclid(SIDE)], (y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize)
}
impl Paint {
    pub fn is_empty(&self) -> bool {
        self.coats.is_empty() && self.textures.is_empty()
    }
    /// The parts of a point (eight a cell); 0: the ground as it was.
    pub fn point(&self, x: i32, y: i32) -> u32 {
        let (at, k) = split(x, y);
        self.coats.get(&at).map_or(0, |coat| coat.0[k])
    }
    /// Of the block with this number from the lower left corner of the map.
    pub fn coat(&self, at: [i32; 2]) -> Option<&Coat> {
        self.coats.get(&at)
    }
    pub fn coats(&self) -> impl Iterator<Item = ([i32; 2], &Coat)> {
        self.coats.iter().map(|(at, coat)| (*at, coat))
    }
    /// What the user has put into the places of the map's list.
    pub fn textures(&self) -> &BTreeMap<u8, String> {
        &self.textures
    }
    pub(crate) fn dyes(&self, was: &Self) -> Vec<Dye> {
        let all: BTreeSet<[i32; 2]> = self.coats.keys().chain(was.coats.keys()).copied().collect();
        let same = |a: Option<&Coat>, b: Option<&Coat>| match (a, b) {
            (Some(a), Some(b)) => a.is_same(b) || a == b,
            (a, b) => a.is_none() && b.is_none(),
        };
        all.into_iter().filter(|at| !same(self.coat(*at), was.coat(*at))).map(|at| Dye { at, was: was.coat(at).cloned(), is: self.coat(at).cloned() }).collect()
    }
    /// The blocks that are not painted the same in the other one.
    pub fn differs(&self, other: &Self) -> Vec<[i32; 2]> {
        self.dyes(other).into_iter().map(|dye| dye.at).collect()
    }
    pub(crate) fn put(&mut self, at: [i32; 2], coat: Option<&Coat>) {
        match coat {
            Some(coat) => drop(self.coats.insert(at, coat.clone())),
            None => drop(self.coats.remove(&at)),
        }
    }
    pub(crate) fn swap(&mut self, place: u8, texture: Option<&String>) -> Option<String> {
        match texture {
            Some(texture) => self.textures.insert(place, texture.clone()),
            None => self.textures.remove(&place),
        }
    }
}

/// For each of the 64 places of a map's textures the first one with the same texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alike([u8; 64]);
impl Alike {
    pub fn of(names: &[String]) -> Self {
        let first = |k: usize| names.iter().position(|one| names.get(k).is_some_and(|name| !name.is_empty() && one.eq_ignore_ascii_case(name)));
        Self(std::array::from_fn(|k| first(k).unwrap_or(k) as u8))
    }
    /// The parts of a point of the set `from` by the numbers of the set `to`; None: it has a texture the other set has not.
    fn over(&self, parts: [f32; 9], from: usize, to: usize) -> Option<[f32; 9]> {
        let mut new = [0.0; 9];
        new[8] = parts[8];
        for (layer, part) in parts[..8].iter().enumerate().filter(|(_, part)| **part > 0.0) {
            let of = *self.0.get(from * 8 + layer)?;
            new[self.0.iter().skip(to * 8).take(8).position(|one| *one == of)?] += part;
        }
        Some(new)
    }
}

/// What the brush does to the paint under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dyes {
    /// This one of the eight in each of the map's sets; a set without the texture is left as it is.
    Put([Option<u8>; 8]),
    /// Several, one over the other, each lying in its own way.
    Mix([Option<Stain>; MOST_STAINS]),
    /// The parts of neighbours run into each other, over the border of two sets those of a texture both have.
    Soften(Alike),
    /// Back to the ground below.
    Wipe,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// As wide as the brush, round at its ends.
    Way(At, At),
    /// All between two corners.
    Area(At, At),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pencil {
    pub does: Dyes,
    /// 1/4096 of a cell.
    pub radius: i32,
    /// How much of the radius grows weaker, 0 to 256.
    pub soft: i32,
    /// How much of what is there gives way, 0 to 256.
    pub force: i32,
}
/// Which set the block has, by its number from the lower left corner; None: that is not the map any more.
pub type Sets<'a> = &'a dyn Fn([i32; 2]) -> Option<usize>;

/// One stroke of the pencil: going twice over a place in it is not more than once.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    before: Paint,
    strength: BTreeMap<[i32; 2], Box<[u16; COUNT]>>,
}
impl Trace {
    pub fn new(before: &Paint) -> Self {
        Self { before: before.clone(), strength: BTreeMap::new() }
    }
    pub(crate) fn before(self) -> Paint {
        self.before
    }
    pub(crate) fn was(&self) -> &Paint {
        &self.before
    }
}

/// 256 inside, 0 at the rim; `in_it`: 0 at the rim, 1 where the soft part ends.
fn smooth(in_it: f64) -> i32 {
    let t = in_it.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t) * 256.0).round() as i32
}
/// How strong a shape is at a place. Everything is 1/4096 of a cell.
fn strength(shape: Shape, pencil: Pencil, at: At) -> i32 {
    let real = |a: At| [f64::from(a.x.0), f64::from(a.y.0)];
    let ([x, y], soft) = (real(at), f64::from(pencil.soft.clamp(0, 256)) / 256.0);
    let radius = f64::from(pencil.radius.max(ONE / 8));
    match shape {
        Shape::Way(from, to) => {
            let ([ax, ay], [bx, by]) = (real(from), real(to));
            let (dx, dy) = (bx - ax, by - ay);
            let long = dx * dx + dy * dy;
            let along = if long > 0.0 { (((x - ax) * dx + (y - ay) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
            let far = (x - ax - dx * along).hypot(y - ay - dy * along);
            if far > radius {
                0
            } else if soft == 0.0 {
                256
            } else {
                smooth((radius - far) / (radius * soft))
            }
        }
        Shape::Area(a, b) => {
            let (a, b) = (real(a), real(b));
            let inside = [(x, 0), (y, 1)].into_iter().map(|(v, k)| (v - a[k].min(b[k])).min(a[k].max(b[k]) - v)).fold(f64::MAX, f64::min);
            // the softest side takes two cells
            let rim = soft * 2.0 * f64::from(ONE);
            if inside < 0.0 {
                0
            } else if rim == 0.0 {
                256
            } else {
                smooth(inside / rim)
            }
        }
    }
}
/// The points a shape reaches: left, bottom, right, top.
fn reaches(shape: Shape, pencil: Pencil) -> [i32; 4] {
    let (Shape::Way(a, b) | Shape::Area(a, b)) = shape;
    let more = if matches!(shape, Shape::Way(..)) { pencil.radius.max(ONE / 8) } else { 0 };
    let of = |v: i32| (v / (ONE / POINTS)).clamp(-(1 << 20), 1 << 20);
    [of(a.x.0.min(b.x.0) - more) - 1, of(a.y.0.min(b.y.0) - more) - 1, of(a.x.0.max(b.x.0) + more) + 1, of(a.y.0.max(b.y.0) + more) + 1]
}

impl Paint {
    /// A shape of the pencil, with the other side's when the sides are the same.
    pub fn draw(&mut self, trace: &mut Trace, pencil: Pencil, shape: Shape, symmetry: Symmetry, middle: At, sets: Sets) {
        let (Shape::Way(a, b) | Shape::Area(a, b)) = shape;
        let other = [a, b].map(|at| symmetry.place(at, middle));
        let is_way = matches!(shape, Shape::Way(..));
        let mirrored = if is_way { Shape::Way(other[0], other[1]) } else { Shape::Area(other[0], other[1]) };
        let fields: Vec<[i32; 4]> = if symmetry == Symmetry::None { vec![reaches(shape, pencil)] } else { vec![reaches(shape, pencil), reaches(mirrored, pencil)] };
        let blocks: BTreeSet<[i32; 2]> = fields.iter().flat_map(|[left, bottom, right, top]| {
            let row = left.div_euclid(SIDE)..=right.div_euclid(SIDE);
            (bottom.div_euclid(SIDE)..=top.div_euclid(SIDE)).flat_map(move |y| row.clone().map(move |x| [x, y]))
        }).collect();
        let part = ONE / POINTS;
        for block in blocks {
            let Some(set) = sets(block) else { continue };
            let layer = match pencil.does {
                Dyes::Put(layers) => match layers.get(set).copied().flatten() {
                    Some(layer) => layer as usize & 7,
                    None => continue,
                },
                Dyes::Mix(stains) if stains.iter().flatten().all(|stain| stain.layers.get(set).copied().flatten().is_none()) => continue,
                _ => 0,
            };
            let [left, bottom] = block.map(|k| k * SIDE);
            let mut touched: Vec<(usize, u16)> = Vec::new();
            let old = trace.strength.get(&block);
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let (px, py) = (left + x, bottom + y);
                    if !fields.iter().any(|[l, b, r, t]| (*l..=*r).contains(&px) && (*b..=*t).contains(&py)) {
                        continue;
                    }
                    let at = At::raw(px * part + part / 2, py * part + part / 2);
                    // the mirrored place asks the same shape: both sides get the same to the last digit
                    let here = strength(shape, pencil, at);
                    let here = if symmetry == Symmetry::None { here } else { here.max(strength(shape, pencil, symmetry.place(at, middle))) };
                    let (k, here) = ((y * SIDE + x) as usize, (here * pencil.force.clamp(0, 256) / 256) as u16);
                    if here > old.map_or(0, |old| old[k]) {
                        touched.push((k, here));
                    }
                }
            }
            if touched.is_empty() {
                continue;
            }
            let was = trace.before.coat(block).cloned();
            let mut new: Box<[u32; COUNT]> = Box::new(self.coat(block).map_or([0; COUNT], |coat| *coat.0));
            for (k, here) in &touched {
                let before = was.as_ref().map_or(0, |coat| coat.0[*k]);
                let by = f32::from(*here) / 256.0;
                let to: [f32; 9] = match pencil.does {
                    Dyes::Put(_) => std::array::from_fn(|i| if i == layer { WHOLE as f32 } else { 0.0 }),
                    Dyes::Wipe => std::array::from_fn(|i| if i == 8 { WHOLE as f32 } else { 0.0 }),
                    Dyes::Soften(alike) => {
                        let (x, y) = (left + *k as i32 % SIDE, bottom + *k as i32 / SIDE);
                        around(&trace.before, x, y, set, sets, &alike)
                    }
                    Dyes::Mix(_) => [0.0; 9],
                };
                let is = shares(before);
                if let Dyes::Mix(stains) = pencil.does {
                    let at = At::raw((left + *k as i32 % SIDE) * part + part / 2, (bottom + *k as i32 / SIDE) * part + part / 2);
                    // both sides of a map are painted alike: each place asks for the first of the two
                    let at = if symmetry == Symmetry::None { at } else { [at, symmetry.place(at, middle)].into_iter().min_by_key(|at| (at.x.0, at.y.0)).unwrap_or(at) }.real();
                    let mut is = is;
                    for (n, stain) in stains.iter().enumerate().filter_map(|(n, stain)| Some((n, stain.as_ref()?))) {
                        let Some(layer) = stain.layers.get(set).copied().flatten() else { continue };
                        let by = (stain.grain.strength(at, f64::from(by), 0x9a1 + n as u64 * 77) * f64::from(stain.force) / 256.0) as f32;
                        (0..9).for_each(|i| is[i] += (if i == usize::from(layer & 7) { WHOLE as f32 } else { 0.0 } - is[i]) * by);
                    }
                    new[*k] = whole(is);
                    continue;
                }
                new[*k] = whole(std::array::from_fn(|i| is[i] + (to[i] - is[i]) * by));
            }
            let strengths = trace.strength.entry(block).or_insert_with(|| Box::new([0; COUNT]));
            touched.iter().for_each(|(k, here)| strengths[*k] = *here);
            if new.iter().all(|point| *point == 0) {
                self.coats.remove(&block);
            } else {
                self.coats.insert(block, Coat(Arc::from(new)));
            }
        }
    }
}
/// The mean of the points half a cell around. In a block with another set the same number is another texture: only what both sets have runs over.
fn around(paint: &Paint, x: i32, y: i32, set: usize, sets: Sets, alike: &Alike) -> [f32; 9] {
    let mut sum = [0.0; 9];
    let own = split(x, y).0;
    for j in (-4..=4).step_by(2) {
        for i in (-4..=4).step_by(2) {
            let (block, k) = split(x + i, y + j);
            let near = shares(paint.coat(block).map_or(0, |coat| coat.0[k]));
            let near = match if block == own { Some(set) } else { sets(block) } {
                Some(other) if other == set => near,
                Some(other) => match alike.over(near, other, set) {
                    Some(near) => near,
                    None => continue,
                },
                None => continue,
            };
            (0..9).for_each(|n| sum[n] += near[n]);
        }
    }
    let all: f32 = sum.iter().sum();
    sum.map(|s| s / all * WHOLE as f32)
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
