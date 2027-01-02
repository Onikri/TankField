//! Slopes from one height of the cliffs down to another, as the engine makes them of a map's `rampList`. None of the game's own maps has one, so
//! all of it is read from the engine: the list and its boxes at 0x12db3a0, 0x11e5610 and 0x11e57a0, the ground under a slope at 0x11f0a50, its two
//! side walls at 0x11ef280 (pieces `bbqr`, `ccrs`, `bbrs` and so on of the cliffs' sets), where one walks on it at 0xb63bc0.
//!
//! A step of the heights takes four cells, two steps eight; beside the way there is a column of two cells with the walls. All of it lies on the
//! cliffs' own grid. From the pit there is no slope: the sets have no pieces with its letter.
use crate::cliffs::{HEIGHTS, WIDE};
use crate::place::{At, Symmetry, ONE};
use std::collections::BTreeSet;

/// Cells to one step of the heights.
pub const STEP: i32 = 4;
/// The widest way up, in cells.
pub const WIDEST: i32 = 16;
/// Downhill, by the number the file has for it (the table at 0x2f7ca80).
const DOWN: [[i32; 2]; 4] = [[0, 1], [0, -1], [1, 0], [-1, 0]];

/// Which of the heights a corner stands on, None beyond the map.
pub type Level<'a> = &'a dyn Fn(i32, i32) -> Option<u8>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ramp {
    /// The middle of its upper edge.
    pub at: [i32; 2],
    /// Downhill: up the map, down, right, left.
    pub way: u8,
    /// Half of the width one walks on, in cells.
    pub half: i32,
    pub high: u8,
    pub low: u8,
    /// Its walls are built by hands.
    pub is_made: bool,
}
/// One of the file's boxes: its middle, half of it across and half of it along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box {
    pub at: [i32; 2],
    pub across: i32,
    pub along: i32,
}

impl Ramp {
    pub fn long(&self) -> i32 {
        i32::from(self.high.saturating_sub(self.low)) * STEP
    }
    pub fn down(&self) -> [i32; 2] {
        DOWN[usize::from(self.way % 4)]
    }
    /// So far down from the upper edge and so far to the left of one who goes down.
    pub fn place(&self, far: i32, aside: i32) -> [i32; 2] {
        let [x, y] = self.down();
        [self.at[0] + x * far - y * aside, self.at[1] + y * far + x * aside]
    }
    /// The other way round, for any place.
    pub fn of(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let ([a, b], [x, y]) = (self.down().map(f64::from), [x - f64::from(self.at[0]), y - f64::from(self.at[1])]);
        [x * a + y * b, y * a - x * b]
    }
    /// The lower left corner of the cell between that place and the next one down and to the left.
    fn cell(&self, far: i32, aside: i32) -> [i32; 2] {
        let (a, b) = (self.place(far, aside), self.place(far + 1, aside + 1));
        [a[0].min(b[0]), a[1].min(b[1])]
    }
    /// All its cells of the ground: how far down each lies, and whether one walks there or a side wall stands on it.
    pub fn cells(&self) -> impl Iterator<Item = ([i32; 2], i32, bool)> + '_ {
        let side = self.half + WIDE;
        (0..self.long()).flat_map(move |far| (-side..side).map(move |aside| (self.cell(far, aside), far, (-self.half..self.half).contains(&aside))))
    }
    /// The corners of its cells below the upper edge: which height they count for, and how high they are.
    pub fn corners(&self) -> impl Iterator<Item = ([i32; 2], u8, i32)> + '_ {
        let (side, long) = (self.half + WIDE, self.long());
        let [high, low] = [self.high, self.low].map(|k| HEIGHTS[usize::from(k.min(3))]);
        (1..=long).flat_map(move |far| (-side..=side).map(move |aside| {
            let is_way = aside.abs() <= self.half;
            // the engine has the level between for the row that lies just there
            let level = if is_way && far % STEP == 0 { self.high - (far / STEP) as u8 } else { self.low };
            (self.place(far, aside), level, if is_way { high + (low - high) * far / long } else { low })
        }))
    }
    /// What the simulation has for a cell so far down, in 1/64 of a step: a quarter of a step from cell to cell, which is the most that does not
    /// count as an edge (0xb62c00).
    pub fn level(&self, far: i32, is_way: bool) -> u16 {
        if is_way { (u16::from(self.high) * 64).saturating_sub((far as u16 * 2 + 1) * 64 / (STEP as u16 * 2)) } else { u16::from(self.low) * 64 }
    }
    /// The boxes of the file: `leftLo leftHi rightLo rightHi base mid`, left for one who goes up.
    pub fn boxes(&self) -> [Box; 6] {
        let (half, long) = (STEP / 2, self.long());
        // of a slope of one step the lower ones alone are asked for
        let side = |far: i32, aside: i32| Box { at: self.place(far, aside * (self.half + WIDE / 2)), across: WIDE / 2, along: half };
        let (low, high) = (long - half, half);
        let whole = |across: i32| Box { at: self.place(long / 2, 0), across, along: long / 2 };
        [side(low, -1), side(high, -1), side(low, 1), side(high, 1), whole(self.half + WIDE), whole(self.half)]
    }
    /// The cells of the cliffs under it, by their lower left corners halved.
    pub fn under(&self) -> BTreeSet<[i32; 2]> {
        self.cells().map(|(at, ..)| at.map(|k| k.div_euclid(WIDE))).collect()
    }
    fn is_even(&self) -> bool {
        let edge = self.place(0, self.half);
        self.half > 0 && self.way < 4 && edge.iter().all(|k| k.rem_euclid(WIDE) == 0) && (1..=2).contains(&(self.high.wrapping_sub(self.low))) && self.low > 0 && self.high < 4
    }
    /// How many corners must be put onto its lower height for it, None: there is no cliff for it.
    fn wants(&self, level: Level) -> Option<i32> {
        if !self.is_even() {
            return None;
        }
        let (side, long) = (self.half + WIDE, self.long());
        let across = || (-self.half..=self.half).step_by(WIDE as usize);
        let of = |far: i32, aside: i32| { let [x, y] = self.place(far, aside); level(x, y) };
        if !across().all(|aside| of(0, aside) == Some(self.high)) || !across().all(|aside| of(long, aside) == Some(self.low)) {
            return None;
        }
        let mut wants = 0;
        for aside in [-side, side] {
            wants += i32::from(![self.high, self.low].contains(&of(0, aside)?));
        }
        for far in (WIDE..=long).step_by(WIDE as usize) {
            for aside in (-side..=side).step_by(WIDE as usize) {
                wants += i32::from(of(far, aside)? != self.low);
            }
        }
        Some(wants)
    }
    pub(crate) fn stands(&self, level: Level) -> bool {
        self.wants(level).is_some()
    }
    /// The corners of the cliffs' cells as it needs them: under it, and beside its upper edge.
    pub(crate) fn ledges(&self, level: Level) -> Vec<([i32; 2], u8)> {
        let side = self.half + WIDE;
        let beside = [-side, side].map(|aside| self.place(0, aside)).into_iter().filter(|[x, y]| level(*x, *y).is_some_and(|is| ![self.high, self.low].contains(&is))).map(|at| (at, self.low));
        self.corners().filter(|(at, ..)| at.iter().all(|k| k.rem_euclid(WIDE) == 0)).map(|(at, level, _)| (at, level)).chain(beside).collect()
    }
    /// The one that fits the cliff nearest to a place, down from its wall if there is room. `is_free`: whether a cell of the cliffs is no other's.
    pub fn fit(level: Level, is_free: &dyn Fn([i32; 2]) -> bool, place: [f64; 2], wide: i32, is_made: bool) -> Option<Self> {
        const REACH: i32 = 12;
        let half = (wide.clamp(WIDE, WIDEST) + WIDE - 1) / WIDE * WIDE / 2;
        let middle = place.map(|k| k.round() as i32);
        let mut best: Option<(f64, Self)> = None;
        for way in 0..4u8 {
            for x in middle[0] - REACH..=middle[0] + REACH {
                for y in middle[1] - REACH..=middle[1] + REACH {
                    let Some(high) = level(x, y).filter(|high| *high > 1) else { continue };
                    for low in high.saturating_sub(2).max(1)..high {
                        let one = Self { at: [x, y], way, half, high, low, is_made };
                        let [far, aside] = one.of(place);
                        let off = (far - 2.0).hypot(aside);
                        if off > f64::from(REACH) || !one.is_even() || best.is_some_and(|(least, _)| least <= off) {
                            continue;
                        }
                        let Some(wants) = one.wants(level) else { continue };
                        let off = off + f64::from(wants) * 1.5;
                        if best.is_none_or(|(least, _)| off < least) && one.under().into_iter().all(is_free) {
                            best = Some((off, one));
                        }
                    }
                }
            }
        }
        best.map(|(_, one)| one)
    }
    /// Where the corners come to `to`: the same slope there.
    pub(crate) fn moved(&self, to: &dyn Fn([i32; 2]) -> [i32; 2]) -> Option<Self> {
        let (at, next) = (to(self.at), to(self.place(1, 0)));
        let down = [next[0] - at[0], next[1] - at[1]];
        Some(Self { at, way: DOWN.iter().position(|way| *way == down)? as u8, ..*self })
    }
    /// The one on the other side, when the grid of the cliffs is the same there.
    pub fn mirrored(&self, symmetry: Symmetry, middle: At) -> Option<Self> {
        let of = |[x, y]: [i32; 2]| symmetry.place(At::raw(x * ONE, y * ONE), middle);
        let (at, next) = (of(self.at), of(self.place(1, 0)));
        let whole = |k: i32| (k % ONE == 0).then_some(k / ONE);
        let at = [whole(at.x.0)?, whole(at.y.0)?];
        let down = [whole(next.x.0)? - at[0], whole(next.y.0)? - at[1]];
        let one = Self { at, way: DOWN.iter().position(|way| *way == down)? as u8, ..*self };
        (one != *self && one.is_even()).then_some(one)
    }
    /// Whether a place lies on it, or so near.
    pub fn is_at(&self, place: [f64; 2], radius: f64) -> bool {
        let [far, aside] = self.of(place);
        far > -radius && far < f64::from(self.long()) + radius && aside.abs() < f64::from(self.half + WIDE) + radius
    }

    pub(crate) fn text(&self) -> String {
        let Self { at: [x, y], way, half, high, low, is_made } = self;
        format!("{x} {y} {way} {half} {high} {low} {}", u8::from(*is_made))
    }
    pub(crate) fn read(text: &str) -> Result<Self, String> {
        let all: Vec<i32> = text.split_whitespace().map(|k| k.parse().map_err(|_| format!("спуск «{text}»"))).collect::<Result<_, _>>()?;
        let [x, y, way, half, high, low, is_made] = all[..] else { return Err(format!("спуск «{text}»")) };
        let one = Self { at: [x, y], way: way.clamp(0, 9) as u8, half: half.clamp(0, WIDEST), high: high.clamp(0, 9) as u8, low: low.clamp(0, 9) as u8, is_made: is_made != 0 };
        if one.is_even() { Ok(one) } else { Err(format!("спуск «{text}»")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table mountain from 20 to 40 both ways.
    fn mountain(high: u8) -> impl Fn(i32, i32) -> Option<u8> {
        move |x, y| ((0..=80).contains(&x) && (0..=80).contains(&y)).then(|| if (20..=40).contains(&x) && (20..=40).contains(&y) { high } else { 1 })
    }
    #[test]
    fn it_goes_down_from_the_nearest_wall() {
        for (place, way, at) in [([30.0, 42.0], 0, [30, 40]), ([30.0, 18.0], 1, [30, 20]), ([42.0, 30.0], 2, [40, 30]), ([18.0, 30.0], 3, [20, 30])] {
            for high in [2, 3] {
                let one = Ramp::fit(&mountain(high), &|_| true, place, 4, false).unwrap();
                assert_eq!((one.at, one.way, one.half, one.high, one.low), (at, way, 2, high, 1));
                assert_eq!(one.wants(&mountain(high)), Some(0));
                assert_eq!(one.cells().count() as i32, one.long() * 8);
                assert_eq!(one.under().len() as i32, one.long() * 8 / 4);
                assert_eq!(Ramp::read(&one.text()), Ok(one));
            }
        }
        // six cells are half on the uneven lines, and there is none on even ground
        assert_eq!(Ramp::fit(&mountain(3), &|_| true, [31.0, 42.0], 6, false).unwrap().half, 3);
        assert_eq!(Ramp::fit(&|_, _| Some(1), &|_| true, [31.0, 42.0], 6, false), None);
    }
    #[test]
    fn its_ground_goes_down_evenly() {
        let one = Ramp { at: [30, 40], way: 0, half: 2, high: 3, low: 1, is_made: false };
        let of = |at: [i32; 2]| one.corners().find(|(is, ..)| *is == at).map(|(_, level, height)| (level, height));
        assert_eq!([of([30, 41]), of([30, 44]), of([32, 47]), of([28, 48])], [Some((1, 896)), Some((2, 512)), Some((1, 128)), Some((1, 0))]);
        assert_eq!([of([30, 40]), of([33, 41]), of([26, 44])], [None, Some((1, 0)), Some((1, 0))]);
        assert_eq!([0, 1, 7].map(|far| one.level(far, true)), [184, 168, 72]);
        assert_eq!(one.level(0, false), 64);
    }
    #[test]
    fn its_boxes_are_left_and_right_for_one_who_goes_up() {
        // down the map: one who goes up looks up the map, the left is at the smaller x
        let one = Ramp { at: [30, 20], way: 1, half: 2, high: 2, low: 1, is_made: false };
        let [left, _, right, _, base, mid] = one.boxes();
        assert_eq!((left.at, right.at), ([27, 18], [33, 18]));
        assert_eq!((base.at, base.across, base.along, mid.across), ([30, 18], 4, 2, 2));
        let two = Ramp { high: 3, ..one }.boxes();
        assert_eq!((two[0].at, two[1].at, two[4].along), ([27, 14], [27, 18], 4));
    }
    #[test]
    fn the_other_side_has_the_same() {
        let one = Ramp { at: [31, 40], way: 0, half: 3, high: 3, low: 1, is_made: true };
        let other = one.mirrored(Symmetry::Turn, At::of(64.0, 64.0)).unwrap();
        assert_eq!((other.at, other.way), ([97, 88], 1));
        assert_eq!(one.mirrored(Symmetry::Rising, At::of(64.0, 64.0)).unwrap().way, 2);
        assert_eq!(one.mirrored(Symmetry::Turn, At::of(64.5, 64.0)), None);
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
