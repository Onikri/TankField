//! Where one can walk on a map, and how far it is from place to place: what the map editor checks a map with.
//!
//! The ground is laid as the engine lays it (0xb63bc0, `hots_replay_core::navmesh_build`): out of the map's own members, or out of the mesh the
//! engine itself has now. Whether a place is open is asked of the mesh by the engine's own question (0x20660b0 -> 0xa76320), and whether a body so
//! wide fits there and goes straight from one place to another by 0xa78a30 and 0xa82690. The ways are the shortest ones over that ground; which of
//! two as good ones a hero takes is the engine's own affair.
use crate::mpq_write::Member;
use crate::stormmap::MapInfo;
use hots_game_data::Blob;
use hots_replay_core::navmesh::NavMesh;
use hots_replay_core::navmesh_build::{build_terrain, triangulate_quarter_grid, QuarterGrid, TerrainSources, CELL_ATTRIBUTE_LAYERS, GRID_SIDE};
use hots_replay_core::navmesh_layer::{build_layer, default_layer, LayerDesc, LayerMesh};
use hots_replay_core::navmesh_query::{corridor_clear, point_passable, push_to_clearance, NavLayer};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// The engine's numbers: so many to a cell.
const ONE: f64 = 4096.0;
/// Half cells to a cell: the places a way goes by.
const HALVES: i32 = 2;
/// How far a step goes along a side of a place and across it, in thousandths of a cell.
const STEPS: [u32; 2] = [500, 707];
const NO: u32 = u32::MAX;

/// The ground alone, before anything stands on it: a byte of each of the four quarters of every half cell.
#[derive(Clone)]
pub struct Bed {
    /// Left, bottom, right, top of what one can walk in, in cells.
    pub playable: [i32; 4],
    size: [i32; 2],
    grid: Vec<u32>,
}
/// One can walk there.
#[derive(Clone)]
pub struct Walk {
    pub playable: [i32; 4],
    size: [i32; 2],
    mesh: NavMesh,
    layer: NavLayer,
}

/// The layer `PointPathingPassable` asks with: of a unit that goes on the ground, with what stands on it.
fn on_foot() -> NavLayer {
    let mut layer = default_layer();
    build_layer(&mut layer, &LayerDesc { kind: 0, mesh: LayerMesh::Dynamic, ..LayerDesc::new() });
    layer
}
fn point(at: [f64; 2]) -> (i32, i32) {
    ((at[0] * ONE).round() as i32, (at[1] * ONE).round() as i32)
}
fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The members a ground is laid out of, and those `reshape`, `reshape::blind` and `cliffs::raise` work on.
pub fn is_of_the_ground(name: &str) -> bool {
    name.starts_with("CellAttribute_") || ["MapInfo", "t3SyncHeightMap", "t3HeightMap", "t3Terrain.xml", "t3SyncCliffLevel", "t3CellFlags"].iter().any(|one| one.eq_ignore_ascii_case(name))
}
/// The value of every quarter of a mesh's half cells, as the builder itself reads them back (0xa7d6b0).
fn quarters(mesh: &mut NavMesh, size: [i32; 2]) -> QuarterGrid {
    let mut grid = QuarterGrid::new();
    grid.bounds = QuarterGrid::bounds_for([0, 0, size[0], size[1]]);
    grid.rasterize(mesh, [0, 0, size[0], size[1]]);
    grid
}

impl Bed {
    /// Without the bodies of the decorations the game's own maps have: they are in the engine's mesh alone.
    pub fn of(members: &[Member]) -> Result<Self, String> {
        let find = |name: &str| members.iter().find(|member| member.name.eq_ignore_ascii_case(name)).map(|member| member.bytes.clone());
        let info = MapInfo::parse(&Blob::from_vec(find("MapInfo").ok_or("в карте нет MapInfo")?)).map_err(|why| why.to_string())?;
        let size = [info.width as i32, info.height as i32];
        // the grid the engine has for it is no larger
        if size.iter().any(|side| *side <= 0 || *side * HALVES > GRID_SIDE as i32) {
            return Err("карта больше сетки путей".into());
        }
        let playable = info.playable_bounds.map(|side| side as i32);
        let sources = TerrainSources {
            map_size: (size[0], size[1]),
            playable,
            height_map: find("t3SyncHeightMap"),
            cell_attributes: CELL_ATTRIBUTE_LAYERS.iter().map(|layer| find(&format!("CellAttribute_{layer}"))).collect(),
            ..Default::default()
        };
        let mut mesh = NavMesh::new();
        build_terrain(&sources, &mut mesh);
        if let Some(fault) = mesh.fault {
            return Err(format!("сетка путей: {fault}"));
        }
        Ok(Self { playable, size, grid: quarters(&mut mesh, size).cells })
    }
    /// The mesh the engine has now (`live_bytes`), changed where `new` differs from `was`: the ground as it will be with all that stands there.
    pub fn over(live: &[u8], was: &Self, new: &Self) -> Option<Self> {
        let mut mesh = NavMesh::new();
        if !mesh.load_live_bytes(live) || was.size != new.size {
            return None;
        }
        let mut grid = quarters(&mut mesh, new.size).cells;
        for ((now, was), new) in grid.iter_mut().zip(&was.grid).zip(&new.grid) {
            if was != new {
                *now = *new;
            }
        }
        Some(Self { grid, ..new.clone() })
    }
    /// Under these cells the ground is as it is without what stands there: gates open for their own.
    pub fn bare(&mut self, ground: &Self, cells: &HashSet<[i32; 2]>) {
        for [x, y] in cells.iter().flat_map(|[x, y]| [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[i, j]| [x * HALVES + i, y * HALVES + j])) {
            if (0..self.size[0] * HALVES).contains(&x) && (0..self.size[1] * HALVES).contains(&y) {
                let k = y as usize * GRID_SIDE + x as usize;
                self.grid[k] = ground.grid[k];
            }
        }
    }
    /// The ground with these half cells and these cells shut.
    pub fn walk(&self, halves: &HashSet<[i32; 2]>, cells: &HashSet<[i32; 2]>) -> Walk {
        let mut grid = QuarterGrid { bounds: QuarterGrid::bounds_for([0, 0, self.size[0], self.size[1]]), cells: self.grid.clone() };
        let of_cells = cells.iter().flat_map(|[x, y]| [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[i, j]| [x * HALVES + i, y * HALVES + j]));
        for [x, y] in halves.iter().copied().chain(of_cells) {
            if (0..self.size[0] * HALVES).contains(&x) && (0..self.size[1] * HALVES).contains(&y) {
                grid.cells[y as usize * GRID_SIDE + x as usize] = 0;
            }
        }
        let mut mesh = NavMesh::new();
        triangulate_quarter_grid(&grid, &mut mesh);
        Walk { playable: self.playable, size: self.size, mesh, layer: on_foot() }
    }
}

impl Walk {
    /// Of the map in half cells.
    pub fn halves(&self) -> [i32; 2] {
        self.size.map(|side| side * HALVES)
    }
    pub fn is_open(&mut self, at: [f64; 2]) -> bool {
        point_passable(&mut self.mesh, &self.layer, point(at))
    }
    /// A body so wide can stand there.
    pub fn fits(&mut self, at: [f64; 2], radius: f64) -> bool {
        let place = point(at);
        // false: nothing pushes it away
        self.is_open(at) && push_to_clearance(&mut self.mesh, &self.layer, place, ((radius * ONE).round() as i32).max(0x100)) == (false, place)
    }
    fn is_straight(&mut self, from: [f64; 2], to: [f64; 2], radius: f64) -> bool {
        // no body goes through a narrower one (0xb86bd0)
        corridor_clear(&mut self.mesh, &self.layer, point(from), point(to), ((radius * ONE).round() as i32).max(0x200))
    }
    /// Half a cell of the map: how much of it is open, of four.
    pub fn open_quarters(&mut self, [x, y]: [i32; 2]) -> u8 {
        [[0.25, 0.125], [0.125, 0.25], [0.25, 0.375], [0.375, 0.25]].into_iter().filter(|[i, j]| self.is_open([f64::from(x) / 2.0 + i, f64::from(y) / 2.0 + j])).count() as u8
    }
    /// The middles of the half cells a body so wide can stand on.
    pub fn floor(&mut self, radius: f64) -> Floor {
        let size = self.halves();
        let open = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| [x, y])).map(|at| self.fits(middle(at), radius)).collect();
        Floor { size, open, radius }
    }
    /// The shortest way for that body, from place to place with its corners; None: there is none.
    pub fn way(&mut self, floor: &Floor, from: [f64; 2], to: [f64; 2]) -> Option<Vec<[f64; 2]>> {
        if self.fits(from, floor.radius) && self.fits(to, floor.radius) && self.is_straight(from, to, floor.radius) {
            return Some(vec![from, to]);
        }
        let reach = floor.reach(&[from]);
        let places = reach.way(floor, to)?;
        let mut all = vec![from];
        all.extend(places.iter().copied().map(middle));
        all.push(to);
        // the first and the last of the half cells are only the nearest to where one wants to go
        let mut way = vec![from];
        let mut k = 0;
        while k + 1 < all.len() {
            let mut next = k + 1;
            let mut step = 32;
            // as far as one sees from here: in long leaps, then in shorter ones
            while step > 0 {
                while next + step < all.len() && self.is_straight(all[k], all[next + step], floor.radius) {
                    next += step;
                }
                step /= 2;
            }
            way.push(all[next]);
            k = next;
        }
        way.dedup();
        Some(way)
    }
}
fn middle([x, y]: [i32; 2]) -> [f64; 2] {
    [(f64::from(x) + 0.5) / f64::from(HALVES), (f64::from(y) + 0.5) / f64::from(HALVES)]
}
/// How long a way is, in cells.
pub fn length(way: &[[f64; 2]]) -> f64 {
    way.windows(2).map(|two| far(two[0], two[1])).sum()
}

/// Where a body of one width can stand.
#[derive(Clone)]
pub struct Floor {
    pub size: [i32; 2],
    pub open: Vec<bool>,
    pub radius: f64,
}
impl Floor {
    fn number(&self, [x, y]: [i32; 2]) -> Option<usize> {
        ((0..self.size[0]).contains(&x) && (0..self.size[1]).contains(&y)).then(|| (y * self.size[0] + x) as usize)
    }
    pub fn is_open(&self, at: [i32; 2]) -> bool {
        self.number(at).is_some_and(|k| self.open[k])
    }
    /// The open half cell nearest to a place, no farther than so many cells: who is to go to a building goes to its side.
    pub fn near(&self, at: [f64; 2], most: f64) -> Option<[i32; 2]> {
        let [x, y] = at.map(|k| (k * f64::from(HALVES)).floor() as i32);
        let wide = (most * f64::from(HALVES)).ceil() as i32;
        let all = (-wide..=wide).flat_map(|j| (-wide..=wide).map(move |i| [x + i, y + j])).filter(|one| self.is_open(*one));
        all.map(|one| (far(middle(one), at), one)).filter(|one| one.0 <= most + 0.5).min_by(|a, b| a.0.total_cmp(&b.0)).map(|one| one.1)
    }
    /// How far every place is from the nearest of those.
    pub fn reach(&self, from: &[[f64; 2]]) -> Reach {
        let mut far_off = vec![NO; self.open.len()];
        let mut ahead = BinaryHeap::new();
        for place in from.iter().filter_map(|at| self.near(*at, NEAR)) {
            if let Some(k) = self.number(place) {
                far_off[k] = 0;
                ahead.push(Reverse((0, place)));
            }
        }
        while let Some(Reverse((done, [x, y]))) = ahead.pop() {
            if self.number([x, y]).is_none_or(|k| far_off[k] < done) {
                continue;
            }
            for (i, j) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                // not through a corner that is shut
                if !self.is_open([x + i, y + j]) || !self.is_open([x + i, y]) || !self.is_open([x, y + j]) {
                    continue;
                }
                let (next, k) = (done + STEPS[usize::from(i != 0 && j != 0)], self.number([x + i, y + j]).unwrap_or(0));
                if next < far_off[k] {
                    far_off[k] = next;
                    ahead.push(Reverse((next, [x + i, y + j])));
                }
            }
        }
        Reach { far_off }
    }
}
/// A building or a camp is reached from its side: so far around it one looks for a place to stand.
pub const NEAR: f64 = 8.0;

/// From one place to all others.
#[derive(Clone)]
pub struct Reach {
    far_off: Vec<u32>,
}
impl Reach {
    /// So many cells to the half cell, a little more than the straight way is (steps go along the sides and across alone). None: one does not come there.
    pub fn to(&self, floor: &Floor, at: [i32; 2]) -> Option<f64> {
        floor.number(at).map(|k| self.far_off[k]).filter(|far| *far != NO).map(|far| f64::from(far) / 1000.0)
    }
    /// The half cells from where it begins to the one nearest to the place.
    fn way(&self, floor: &Floor, to: [f64; 2]) -> Option<Vec<[i32; 2]>> {
        let mut at = floor.near(to, NEAR)?;
        let far_off = |at: [i32; 2]| floor.number(at).map_or(NO, |k| self.far_off[k]);
        if far_off(at) == NO {
            return None;
        }
        let mut way = vec![at];
        while far_off(at) > 0 {
            let [x, y] = at;
            let beside = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().filter(|(i, j)| floor.is_open([x + i, y]) && floor.is_open([x, y + j]));
            let next = beside.map(|(i, j)| (far_off([x + i, y + j]).saturating_add(STEPS[usize::from(i != 0 && j != 0)]), [x + i, y + j])).min()?;
            if far_off(next.1) >= far_off(at) {
                return None;
            }
            at = next.1;
            way.push(at);
        }
        way.reverse();
        Some(way)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{self, Arena};

    fn bed(members: &[Member]) -> Bed {
        Bed::of(members).unwrap()
    }

    #[test]
    fn one_walks_in_the_square_and_around_a_wall() {
        let mut members = arena::members(&Arena::default());
        let none = HashSet::new();
        let plain = bed(&members);
        let mut walk = plain.walk(&none, &none);
        // the arena's square: 46, 46, 146, 114
        assert!(walk.is_open([50.0, 80.0]) && !walk.is_open([40.0, 80.0]) && !walk.is_open([96.0, 116.0]));
        let floor = walk.floor(0.5);
        let straight = walk.way(&floor, [60.0, 80.0], [130.0, 80.0]).unwrap();
        assert_eq!((straight.len(), length(&straight)), (2, 70.0));

        // a wall from the lower side up to ten cells under the upper one
        crate::reshape::reshape(&mut members, |_, _| 0, |x, y| ((95..97).contains(&x) && y < 104).then_some(true)).unwrap();
        let shut = bed(&members);
        let mut walk = shut.walk(&none, &none);
        assert!(!walk.is_open([96.0, 80.0]) && walk.is_open([96.0, 108.0]));
        let floor = walk.floor(0.5);
        let around = walk.way(&floor, [60.0, 80.0], [130.0, 80.0]).unwrap();
        // no shorter than by the wall's two corners, and not much longer: a body half a cell wide keeps off them
        let corners = far([60.0, 80.0], [95.0, 104.0]) + 2.0 + far([97.0, 104.0], [130.0, 80.0]);
        assert!((corners..corners + 1.5).contains(&length(&around)), "{} {corners} {around:?}", length(&around));
        assert!(around.len() <= 6, "{around:?}");
        // the steps along the sides and across are no more than so much longer than the way itself
        let reach = floor.reach(&[[60.0, 80.0]]);
        let steps = reach.to(&floor, [260, 160]).unwrap();
        assert!((length(&around) - 1.0..length(&around) * 1.09).contains(&steps), "{steps}");

        // and with the rest shut by what stands there nobody comes over
        let cells: HashSet<[i32; 2]> = (100..116).flat_map(|y| [[95, y], [96, y]]).collect();
        let mut walk = shut.walk(&none, &cells);
        let floor = walk.floor(0.5);
        assert!(walk.way(&floor, [60.0, 80.0], [130.0, 80.0]).is_none());
        assert!(floor.reach(&[[60.0, 80.0]]).to(&floor, [260, 160]).is_none());
    }

    #[test]
    fn a_narrow_gap_lets_only_the_thin_through() {
        let members = arena::members(&Arena::default());
        let cells: HashSet<[i32; 2]> = (40..120).filter(|y| *y != 80).map(|y| [96, y]).collect();
        let mut walk = bed(&members).walk(&HashSet::new(), &cells);
        let (thin, wide) = (walk.floor(0.4), walk.floor(0.9));
        assert!(walk.way(&thin, [60.0, 80.5], [130.0, 80.5]).is_some());
        assert!(walk.way(&wide, [60.0, 80.5], [130.0, 80.5]).is_none());
    }

    #[test]
    fn what_the_engine_has_stays_where_the_ground_is_the_same() {
        let mut members = arena::members(&Arena::default());
        let was = bed(&members);
        // a building the engine knows of
        let building: HashSet<[i32; 2]> = (60..64).flat_map(|x| (60..64).map(move |y| [x, y])).collect();
        let live = was.walk(&HashSet::new(), &building).mesh.live_bytes();
        crate::reshape::reshape(&mut members, |_, _| 0, |x, y| ((80..84).contains(&x) && (80..84).contains(&y)).then_some(true)).unwrap();
        let mut walk = Bed::over(&live, &was, &bed(&members)).unwrap().walk(&HashSet::new(), &HashSet::new());
        assert!(!walk.is_open([62.0, 62.0]) && !walk.is_open([82.0, 82.0]) && walk.is_open([70.0, 70.0]));
        assert_eq!((walk.open_quarters([124, 124]), walk.open_quarters([140, 140])), (0, 4));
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
