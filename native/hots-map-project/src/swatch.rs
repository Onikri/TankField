//! A piece of the map taken as it is, to be put elsewhere: what the hand made of the ground there, the paint, the slopes, the roads and areas that
//! lie in it whole, and the things but for the heroes: there are five a side, each his player's. What the ground below has of its own stays where it is: a game's map is not copied into the project.
use crate::{
    cliffs::{Ledge, WIDE},
    history::Change,
    kinds::Kinds,
    lines::Line,
    paint::{packed, parts, Coat, Sets, Trace, POINTS, SIDE},
    pick::Clip,
    place::{Angle, At, Symmetry, ONE},
    project::{Id, Project},
    ramps::Ramp,
    relief::{Below, Pass, Stroke},
    Area,
};
use std::collections::BTreeMap;

/// Cells along a side.
pub const LARGEST_PIECE: i32 = 128;

/// What of it is taken along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takes {
    pub land: bool,
    pub paint: bool,
    pub things: bool,
}
impl Default for Takes {
    fn default() -> Self {
        Self { land: true, paint: true, things: true }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    /// A quarter of a turn against the clock.
    Left,
    Right,
    /// Left and right change places.
    Mirror,
}
impl Spin {
    /// A place of a field of so many, counted from 0.
    fn place(self, [x, y]: [i32; 2], [wide, high]: [i32; 2]) -> [i32; 2] {
        match self {
            Self::Left => [high - 1 - y, x],
            Self::Right => [y, wide - 1 - x],
            Self::Mirror => [wide - 1 - x, y],
        }
    }
    /// About the middle.
    fn at(self, at: At) -> At {
        match self {
            Self::Left => at.around(At::default(), Angle::of(90.0)),
            Self::Right => at.around(At::default(), Angle::of(270.0)),
            Self::Mirror => Symmetry::LeftRight.place(at, At::default()),
        }
    }
}
/// Everything is counted from its lower left corner; the things, the lines and the areas from its middle.
#[derive(Clone, Debug, Default)]
pub struct Swatch {
    size: [i32; 2],
    heights: Vec<([i32; 2], i32)>,
    pass: Vec<([i32; 2], Pass)>,
    /// Halved.
    ledges: Vec<([i32; 2], Ledge)>,
    ramps: Vec<Ramp>,
    /// The parts of a point and the set they are told of.
    points: Vec<([i32; 2], u32, u8)>,
    names: Vec<String>,
    lines: Vec<Line>,
    areas: Vec<Area>,
    clip: Clip,
}
/// The cells between two places, onto the cliffs' cells and no more than the largest piece: left, bottom, wide, high.
pub fn frame(from: At, to: At) -> [i32; 4] {
    let one = |a: i32, b: i32| {
        let (low, high) = (a.min(b).div_euclid(ONE * WIDE) * WIDE, (a.max(b) + ONE * WIDE - 1).div_euclid(ONE * WIDE) * WIDE);
        [low, (high - low).clamp(WIDE, LARGEST_PIECE)]
    };
    let ([x, wide], [y, high]) = (one(from.x.0, to.x.0), one(from.y.0, to.y.0));
    [x, y, wide, high]
}
fn field([wide, high]: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
    (0..high).flat_map(move |y| (0..wide).map(move |x| [x, y]))
}
fn middle([x, y]: [i32; 2], [wide, high]: [i32; 2]) -> At {
    At::raw(x * ONE + wide * ONE / 2, y * ONE + high * ONE / 2)
}
impl Swatch {
    /// `names`: the map's textures, eight for each of its sets.
    pub fn of(project: &Project, [left, bottom, wide, high]: [i32; 4], names: &[String], sets: Sets) -> Self {
        let (size, about) = ([wide, high], middle([left, bottom], [wide, high]));
        let on = |[x, y]: [i32; 2]| [left + x, bottom + y];
        let relief = project.relief();
        let is_in = |at: &At| {
            let [x, y] = [at.x.0 - left * ONE, at.y.0 - bottom * ONE];
            (0..=wide * ONE).contains(&x) && (0..=high * ONE).contains(&y)
        };
        let ids: Vec<Id> = project.things().filter(|(_, thing)| is_in(&thing.at) && !matches!(thing.what, crate::What::Hero(_))).map(|(id, _)| id).collect();
        let points = field([wide * POINTS, high * POINTS]).filter_map(|at| {
            let [x, y] = [left * POINTS + at[0], bottom * POINTS + at[1]];
            Some((at, project.paint().point(x, y), sets([x.div_euclid(SIDE), y.div_euclid(SIDE)])? as u8))
        });
        Self {
            size,
            heights: field([wide + 1, high + 1]).map(|at| (at, relief.height(on(at)[0], on(at)[1]))).collect(),
            pass: field(size).map(|at| (at, relief.pass(on(at)[0], on(at)[1]))).collect(),
            ledges: field([wide / WIDE + 1, high / WIDE + 1]).map(|at| (at, relief.ledge(left + at[0] * WIDE, bottom + at[1] * WIDE))).collect(),
            ramps: relief.ramps().filter(|ramp| ramp.cells().all(|([x, y], ..)| (left..left + wide).contains(&x) && (bottom..bottom + high).contains(&y))).map(|ramp| Ramp { at: [ramp.at[0] - left, ramp.at[1] - bottom], ..*ramp }).collect(),
            points: points.collect(),
            names: names.to_vec(),
            lines: project.lines().filter(|(_, line)| line.points.iter().all(is_in)).map(|(_, line)| Line { points: line.points.iter().map(|at| at.minus(about)).collect(), ..line.clone() }).collect(),
            areas: project.areas().filter(|(_, area)| area.points.iter().all(is_in)).map(|(_, area)| Area { points: area.points.iter().map(|at| at.minus(about)).collect(), origin: area.origin.minus(about), ..area.clone() }).collect(),
            clip: Clip::about(project, &ids, about),
        }
    }
    pub fn size(&self) -> [i32; 2] {
        self.size
    }
    /// How many things, lines and areas are in it.
    pub fn holds(&self) -> [usize; 3] {
        [self.clip.at(At::default()).len(), self.lines.len(), self.areas.len()]
    }
    /// The things as they would stand when its lower left corner lies there.
    pub fn things(&self, corner: [i32; 2]) -> Vec<crate::Thing> {
        self.clip.at(middle(corner, self.size))
    }
    /// Where its lower left corner lies when its middle is held there.
    pub fn corner(&self, at: At) -> [i32; 2] {
        let one = |at: i32, size: i32| (at - size * ONE / 2 + ONE * WIDE / 2).div_euclid(ONE * WIDE) * WIDE;
        [one(at.x.0, self.size[0]), one(at.y.0, self.size[1])]
    }
    pub fn spin(&mut self, kinds: &Kinds, how: Spin) {
        let [wide, high] = self.size;
        let corners = [wide + 1, high + 1];
        self.heights.iter_mut().for_each(|one| one.0 = how.place(one.0, corners));
        self.pass.iter_mut().for_each(|one| one.0 = how.place(one.0, [wide, high]));
        self.ledges.iter_mut().for_each(|one| one.0 = how.place(one.0, [wide / WIDE + 1, high / WIDE + 1]));
        self.points.iter_mut().for_each(|one| one.0 = how.place(one.0, [wide * POINTS, high * POINTS]));
        self.ramps = self.ramps.iter().filter_map(|ramp| ramp.moved(&|at| how.place(at, corners))).collect();
        self.lines.iter_mut().flat_map(|line| &mut line.points).for_each(|at| *at = how.at(*at));
        for area in &mut self.areas {
            area.points.iter_mut().for_each(|at| *at = how.at(*at));
            area.origin = how.at(area.origin);
        }
        match how {
            Spin::Left => self.clip.turn(kinds, Angle::of(90.0)),
            Spin::Right => self.clip.turn(kinds, Angle::of(270.0)),
            Spin::Mirror => self.clip.mirror(kinds, Symmetry::LeftRight),
        }
        if how != Spin::Mirror {
            self.size = [high, wide];
        }
    }
}
/// What came of it: the changes of the things, which they are, and so many points of paint whose texture the ground has not at that place.
#[derive(Debug, Default)]
pub struct Laid {
    pub changes: Vec<Change>,
    pub ids: Vec<Id>,
    pub bare: usize,
}
impl Project {
    /// The piece with its lower left corner there, and the same on the other side when the sides are the same. One step.
    pub fn lay(&mut self, kinds: &Kinds, piece: &Swatch, [left, bottom]: [i32; 2], takes: Takes, names: &[String], sets: Sets, below: Below) -> Laid {
        const NAME: &str = "Вставлен кусок карты";
        let (mut steps, symmetry, about, mut laid) = (0, self.symmetry, self.middle, Laid::default());
        // where a field's place comes to: itself, and before it the one on the other side, so that where both meet the hand's own counts
        let both = |[x, y]: [i32; 2], side: i32, half: i32| {
            let other = symmetry.place(At::raw(x * side + half, y * side + half), about);
            let other = [(other.x.0 - half).div_euclid(side), (other.y.0 - half).div_euclid(side)];
            [(symmetry != Symmetry::None).then_some(other), Some([x, y])].into_iter().flatten()
        };
        if takes.land {
            let stroke = Stroke::new(self.relief());
            let relief = self.relief_mut();
            let [wide, high] = piece.size;
            let is_under = |[x, y]: [i32; 2]| (left..=left + wide).contains(&x) && (bottom..=bottom + high).contains(&y);
            relief.drop_ramps(&|ramp| is_under(ramp.at) || symmetry != Symmetry::None && ramp.mirrored(symmetry, about).is_some_and(|other| is_under(other.at)));
            let is_corner = |[x, y]: [i32; 2]| below(x, y).is_some();
            for ([x, y], height) in &piece.heights {
                both([left + x, bottom + y], ONE, 0).filter(|at| is_corner(*at)).for_each(|[x, y]| relief.set_height(x, y, *height));
            }
            for ([x, y], pass) in &piece.pass {
                both([left + x, bottom + y], ONE, ONE / 2).filter(|[x, y]| is_corner([*x, *y]) && is_corner([x + 1, y + 1])).for_each(|[x, y]| relief.set_pass(x, y, *pass));
            }
            for ([x, y], ledge) in &piece.ledges {
                both([left + x * WIDE, bottom + y * WIDE], ONE, 0).filter(|at| is_corner(*at) && at.iter().all(|k| k % WIDE == 0)).for_each(|[x, y]| relief.set_ledge(x, y, *ledge));
            }
            for ramp in &piece.ramps {
                let ramp = Ramp { at: [ramp.at[0] + left, ramp.at[1] + bottom], ..*ramp };
                let other = ramp.mirrored(symmetry, about).filter(|_| symmetry != Symmetry::None);
                std::iter::once(ramp).chain(other).filter(|ramp| ramp.cells().all(|(at, ..)| is_corner(at))).for_each(|ramp| relief.add_ramp(ramp));
            }
            steps += usize::from(self.stroked(stroke, NAME));
        }
        if takes.paint {
            let trace = Trace::new(self.paint());
            let mut blocks: BTreeMap<[i32; 2], Vec<u32>> = BTreeMap::new();
            // of each set of the piece and each of the map: which of the eight each of the eight is here
            let same = |was: u8, is: usize, k: usize| {
                let name = piece.names.get(usize::from(was) * 8 + k)?;
                (0..8).find(|there| names.get(is * 8 + there).is_some_and(|one| one.eq_ignore_ascii_case(name)))
            };
            let mut known: BTreeMap<(u8, usize), [Option<usize>; 8]> = BTreeMap::new();
            for ([x, y], point, was) in &piece.points {
                for [x, y] in both([left * POINTS + x, bottom * POINTS + y], ONE / POINTS, ONE / POINTS / 2) {
                    let block = [x.div_euclid(SIDE), y.div_euclid(SIDE)];
                    let Some(is) = sets(block) else { continue };
                    let places = known.entry((*was, is)).or_insert_with(|| std::array::from_fn(|k| same(*was, is, k)));
                    let mut all = [0; 8];
                    let mut is_bare = false;
                    for (k, part) in parts(*point).into_iter().enumerate().filter(|(_, part)| *part > 0) {
                        match places[k] {
                            Some(there) => all[there] += part,
                            None => is_bare = true,
                        }
                    }
                    laid.bare += usize::from(is_bare);
                    let field = blocks.entry(block).or_insert_with(|| self.paint().coat(block).map_or_else(|| vec![0; (SIDE * SIDE) as usize], |coat| coat.points().to_vec()));
                    field[(y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize] = packed(all);
                }
            }
            for (block, points) in blocks {
                let coat = Coat::of(points);
                self.paint_mut().put(block, coat.as_ref());
            }
            steps += usize::from(self.drawn(trace, NAME));
        }
        if takes.things {
            let at = middle([left, bottom], piece.size);
            for line in &piece.lines {
                let id = self.new_line(Line { points: line.points.iter().map(|one| one.plus(at)).collect(), ..line.clone() });
                steps += usize::from(self.bent(id, None, NAME));
            }
            for area in &piece.areas {
                let id = self.new_area(Area { points: area.points.iter().map(|one| one.plus(at)).collect(), origin: area.origin.plus(at), ..area.clone() });
                steps += usize::from(self.remade(id, None, NAME));
            }
            if !piece.clip.is_empty() {
                let (changes, ids) = self.put(kinds, piece.clip.at(at));
                steps += usize::from(!changes.is_empty());
                (laid.changes, laid.ids) = (changes, ids);
            }
        }
        self.history_mut().one_of(steps, NAME);
        laid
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
