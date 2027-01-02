//! Sheer cliffs, as the game has them: a cell of two by two whose four corners do not stand on one of the four heights is filled with a wall of the
//! game's own pieces (`Assets/Cliffs/<set>/<set>_aabb_00.m3`, a to d: the heights of its corners). The map's file holds the heights of the corners
//! and which set and which of the like pieces is taken; the engine does the rest.
//!
//! The rules are counted on all maps of the game (`hots-formats/examples/survey_cliff_cells.rs`, 27.12.2026): 8077 of 8112 cells follow them, the
//! others were worked over by hand.
use crate::ramps::Ramp;
use crate::relief::{Relief, PARTS};
use std::collections::{BTreeMap, BTreeSet};

/// `CCliffMesh.CliffHeights` of all sets the game's maps use, in 1/256 of a cell above the map's own ground.
pub const HEIGHTS: [i32; 4] = [-8 * PARTS, 0, 2 * PARTS, 4 * PARTS];
/// The one an even ground lies on.
pub const EVEN: u8 = 1;
/// A cliff's cell is so many cells of the ground wide.
pub const WIDE: i32 = 2;

/// What was made of a corner: which of the heights it stands on, and of what its walls are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledge(u8);
impl Ledge {
    pub fn new(level: u8, is_made: bool) -> Self {
        Self(level.min(3) + 1 + if is_made { 4 } else { 0 })
    }
    /// None: as the ground below has it.
    pub fn level(self) -> Option<u8> {
        self.0.checked_sub(1).map(|k| k % 4)
    }
    /// Built by hands, not of plain rock.
    pub fn is_made(self) -> bool {
        self.0 > 4
    }
    pub(crate) fn sign(self) -> char {
        char::from(b".abcdABCD"[usize::from(self.0)])
    }
    pub(crate) fn of(sign: char) -> Option<Self> {
        ".abcdABCD".find(sign).map(|k| Self(k as u8))
    }
}

/// The sets of a set of textures: of rock and made by hands (`CTerrain.CliffSets`).
pub fn sets_of(textures: &str) -> [&'static str; 2] {
    match textures {
        "StormKingsCrestRavenCourt" | "StormKingsCrestWinterRavenCourt" | "StormAshenvale" => ["Storm_AshenvaleCliff0", "Storm_AshenvaleCliff1"],
        // the docks' own second set has pieces for the two lower heights only
        "StormKingsCrestDocks" | "StormKingsCrestWinterDocks" => ["StormKingsCrestDocksCliff0", "StormCastleCliff1"],
        // the crypts' own set has no pieces in the game's files: they take those of the desert above them
        "StormEgyptWorld" | "StormLuxoriaCrypts" => ["StormEgyptCliff0", "StormEgyptCliff1"],
        "Braxis" | "Braxis2" => ["BraxisCliff0", "BraxisCliff1"],
        _ => ["StormCastleCliff0", "StormCastleCliff1"],
    }
}

/// Whether a pit has no floor there: the walls of these sets end in the air, and the game's maps do not draw the ground below them (`t3CellFlags`, the
/// lowest bit; `hots-formats/examples/survey_cliff_pits.rs`: Sky Temple, Braxis, Battlefield of Eternity). The docks and Dragon Shire have a floor.
pub fn is_bottomless(textures: &str) -> bool {
    ["StormEgyptCliff", "BraxisCliff", "StormHvHCliff"].iter().any(|set| sets_of(textures)[0].starts_with(set))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The heights of the corners, round from the lower left.
    pub corners: [u8; 4],
    pub is_made: bool,
    /// Which of the like pieces.
    pub variant: u8,
}
impl Cell {
    pub fn is_even(&self) -> bool {
        self.corners.iter().all(|k| *k == self.corners[0])
    }
    /// The floor of a pit.
    pub fn is_pit(&self) -> bool {
        self.corners == [0; 4]
    }
    fn is_crossed(&self) -> bool {
        let [a, b, c, d] = self.corners;
        a == c && b == d && a != b
    }
    /// The heights of its nine places, row by row from below: between two corners the higher one counts, in the middle the most of them.
    pub fn nine(&self) -> [u8; 9] {
        let [a, b, c, d] = self.corners;
        let mut all = self.corners;
        all.sort_unstable();
        let middle = if self.is_crossed() { all[0] } else { all[2] };
        [a, a.max(b), b, d.max(a), middle, b.max(c), d, c.max(d), c]
    }
    /// What the simulation has for its four cells of the ground, row by row from below.
    pub fn quarters(&self) -> [u8; 4] {
        let nine = self.nine();
        if self.is_crossed() {
            return [self.corners[0].max(self.corners[1]); 4];
        }
        [0, 1, 3, 4].map(|k| {
            let mut four = [nine[k], nine[k + 1], nine[k + 3], nine[k + 4]];
            four.sort_unstable();
            four[1]
        })
    }
}

/// All cells the hand and the areas have changed, by their place: the lower left corner halved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cliffs {
    cells: BTreeMap<[i32; 2], Cell>,
    /// How much higher a corner of the ground stands than below, where it does.
    lifts: BTreeMap<[i32; 2], i32>,
    /// The slopes that have a cliff to go up, and the cells they lie on: those are none of the others.
    ramps: Vec<Ramp>,
    under: BTreeSet<[i32; 2]>,
}
impl Cliffs {
    /// `below`: which of the heights a corner has on the ground below, None beyond the map.
    pub fn of(relief: &Relief, below: &dyn Fn(i32, i32) -> Option<u8>) -> Self {
        let mut all = Self::default();
        let ledge = |[i, j]: [i32; 2]| relief.ledge(i * WIDE, j * WIDE);
        let plain = |x: i32, y: i32| below(x, y).map(|is| relief.ledge(x, y).level().unwrap_or(is));
        let mut forced: BTreeMap<[i32; 2], u8> = BTreeMap::new();
        for ramp in relief.ramps() {
            let under = ramp.under();
            if ramp.stands(&plain) && all.under.is_disjoint(&under) {
                forced.extend(ramp.ledges(&plain).into_iter().map(|(at, level)| (at.map(|k| k / WIDE), level)));
                all.under.extend(under);
                all.ramps.push(*ramp);
            }
        }
        let level = |at: [i32; 2]| forced.get(&at).copied().or_else(|| plain(at[0] * WIDE, at[1] * WIDE));
        for [i, j] in relief.ledges().chain(forced.keys().copied()) {
            for at in [[i - 1, j - 1], [i, j - 1], [i - 1, j], [i, j]] {
                if all.cells.contains_key(&at) || all.under.contains(&at) {
                    continue;
                }
                let round = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[a, b]| [at[0] + a, at[1] + b]);
                let [Some(a), Some(b), Some(c), Some(d)] = round.map(level) else { continue };
                let corners = [a, b, c, d];
                if round.map(|[i, j]| below(i * WIDE, j * WIDE)) == corners.map(Some) {
                    continue;
                }
                let mut kinds = corners;
                kinds.sort_unstable();
                // the sets have three like pieces for two heights side by side, and one for the rest
                let has_more = kinds.windows(2).filter(|pair| pair[0] != pair[1]).count() == 1 && !(a == c && b == d);
                let mixed = (at[0] as u32).wrapping_mul(0x9e37_79b9) ^ (at[1] as u32).wrapping_mul(0x85eb_ca6b);
                let variant = if has_more { ((mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d) >> 20) % 3 } else { 0 } as u8;
                all.cells.insert(at, Cell { corners, is_made: round.iter().any(|at| ledge(*at).is_made()), variant });
            }
        }
        for ([i, j], cell) in &all.cells {
            for (k, level) in cell.nine().into_iter().enumerate() {
                let at = [i * WIDE + k as i32 % 3, j * WIDE + k as i32 / 3];
                let by = below(at[0], at[1]).map_or(0, |is| HEIGHTS[usize::from(level)] - HEIGHTS[usize::from(is)]);
                if by != 0 {
                    all.lifts.insert(at, by);
                }
            }
        }
        for (at, _, height) in all.ramps.iter().flat_map(Ramp::corners) {
            match below(at[0], at[1]).map_or(0, |is| height - HEIGHTS[usize::from(is)]) {
                0 => drop(all.lifts.remove(&at)),
                by => drop(all.lifts.insert(at, by)),
            }
        }
        all
    }
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.ramps.is_empty()
    }
    pub fn ramps(&self) -> &[Ramp] {
        &self.ramps
    }
    /// The cells the slopes lie on, by their lower left corners halved.
    pub fn under(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        self.under.iter().copied()
    }
    /// Whether a place lies on a slope, or so near to one.
    pub fn is_on_a_ramp(&self, place: [f64; 2], radius: f64) -> bool {
        self.ramps.iter().any(|ramp| ramp.is_at(place, radius))
    }
    pub fn cells(&self) -> impl Iterator<Item = ([i32; 2], &Cell)> {
        self.cells.iter().map(|(at, cell)| (*at, cell))
    }
    /// How much higher a corner of the ground is than without them.
    pub fn lift(&self, x: i32, y: i32) -> i32 {
        self.lifts.get(&[x, y]).copied().unwrap_or(0)
    }
    /// Whether a cell of the ground belongs to a wall.
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        self.cells.get(&[x.div_euclid(WIDE), y.div_euclid(WIDE)]).is_some_and(|cell| !cell.is_even())
    }
    /// Whether a cell of the ground is the floor of a pit that was made here.
    pub fn is_pit(&self, x: i32, y: i32) -> bool {
        self.cells.get(&[x.div_euclid(WIDE), y.div_euclid(WIDE)]).is_some_and(Cell::is_pit)
    }
    /// The cells of the ground whose corners are not the same as in the other: left, bottom, right, top.
    pub fn differs(&self, other: &Self) -> Vec<[i32; 4]> {
        let all: BTreeSet<[i32; 2]> = self.cells.keys().chain(other.cells.keys()).copied().collect();
        let ramps = [(self, other), (other, self)].into_iter().flat_map(|(a, b)| a.ramps.iter().filter(|ramp| !b.ramps.contains(ramp))).flat_map(Ramp::under);
        let cells = all.into_iter().filter(|at| self.cells.get(at) != other.cells.get(at));
        cells.chain(ramps).map(|[i, j]| [i * WIDE, j * WIDE, (i + 1) * WIDE, (j + 1) * WIDE]).collect()
    }
}

/// Of the corners an area wants up (or down): no single one, and none that only touch over a cell; the walls stay whole.
pub(crate) fn even_out(is_up: &mut Vec<bool>, wide: usize) {
    let high = is_up.len() / wide.max(1);
    for _ in 0..4 {
        let was = is_up.clone();
        let of = |i: i32, j: i32| i >= 0 && j >= 0 && (i as usize) < wide && (j as usize) < high && was[j as usize * wide + i as usize];
        for k in 0..was.len() {
            let (i, j) = ((k % wide) as i32, (k / wide) as i32);
            let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(a, b)| of(i + a, j + b)).count();
            is_up[k] = if was[k] { near >= 2 } else { near >= 3 };
        }
        // two that only touch over a cell: the lower left or right one of the others goes with them
        for j in 0..high.saturating_sub(1) {
            for i in 0..wide - 1 {
                let k = j * wide + i;
                let [a, b, c, d] = [k, k + 1, k + wide + 1, k + wide].map(|k| is_up[k]);
                if a && c && !b && !d {
                    is_up[k + 1] = true;
                } else if b && d && !a && !c {
                    is_up[k] = true;
                }
            }
        }
        if *is_up == was {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_as_the_games_maps_have_it() {
        let cell = |corners| Cell { corners, is_made: false, variant: 0 };
        // of the counts over all maps: corners, the nine places, the four quarters
        for (corners, nine, quarters) in [
            ([0, 0, 1, 1], [0, 0, 0, 1, 1, 1, 1, 1, 1], [0, 0, 1, 1]),
            ([1, 0, 0, 0], [1, 1, 0, 1, 0, 0, 0, 0, 0], [1, 0, 0, 0]),
            ([1, 1, 0, 1], [1, 1, 1, 1, 1, 1, 1, 1, 0], [1, 1, 1, 1]),
            ([0, 1, 1, 0], [0, 1, 1, 0, 1, 1, 0, 1, 1], [0, 1, 0, 1]),
            ([1, 0, 1, 0], [1, 1, 0, 1, 0, 1, 0, 1, 1], [1, 1, 1, 1]),
            ([0, 0, 3, 3], [0, 0, 0, 3, 3, 3, 3, 3, 3], [0, 0, 3, 3]),
        ] {
            assert_eq!(cell(corners).nine(), nine, "{corners:?}");
            assert_eq!(cell(corners).quarters(), quarters, "{corners:?}");
        }
    }
    #[test]
    fn a_table_mountain_has_a_wall_all_around() {
        let mut relief = Relief::default();
        for j in 3..=5 {
            (3..=6).for_each(|i| relief.set_ledge(i * WIDE, j * WIDE, Ledge::new(3, false)));
        }
        let cliffs = Cliffs::of(&relief, &|x, y| ((0..=40).contains(&x) && (0..=40).contains(&y)).then_some(EVEN));
        // of the five by four cells its twelve corners touch, the three by two inside are even
        assert_eq!(cliffs.cells().filter(|(_, cell)| !cell.is_even()).count(), 5 * 4 - 3 * 2);
        assert_eq!((cliffs.lift(8, 8), cliffs.lift(6, 5), cliffs.lift(6, 4), cliffs.lift(5, 5)), (4 * PARTS, 4 * PARTS, 0, 0));
        assert!(cliffs.is_wall(5, 5) && !cliffs.is_wall(8, 8) && !cliffs.is_wall(2, 2));
        // back on the ground's own height there is nothing left
        for j in 3..=5 {
            (3..=6).for_each(|i| relief.set_ledge(i * WIDE, j * WIDE, Ledge::new(EVEN, false)));
        }
        assert!(Cliffs::of(&relief, &|_, _| Some(EVEN)).is_empty());
    }
    #[test]
    fn walls_are_whole() {
        let picture = ["......", ".#..#.", "..##..", ".####.", ".####.", "......"];
        let mut up: Vec<bool> = picture.concat().chars().map(|c| c == '#').collect();
        even_out(&mut up, 6);
        for j in 0..5 {
            for i in 0..5 {
                let [a, b, c, d] = [j * 6 + i, j * 6 + i + 1, j * 6 + i + 7, j * 6 + i + 6].map(|k| up[k]);
                assert!(!(a == c && b == d && a != b), "{i} {j}");
            }
        }
        assert!(up[3 * 6 + 2] && !up[0]);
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
