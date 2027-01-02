//! The laboratory's map: a square with the kinds of ground a teamfight is fought on, each as large as the camera sees, so that one and the same fight can
//! be set on each of them. The middle is open; above it two rooms with a narrow pass between them, below it a pit with two ways in and one from above.
//! Both halves are the same, left and right. Made of `arena` (its floor with a line every ten cells, its script, its bases), with walls of raised ground.
use crate::arena::{self, Arena, PIXELS};
use crate::mpq_write::Member;
use crate::{repaint, reshape};
use std::collections::BTreeMap;

/// Cells, by eights; the part of it one can walk on: left, bottom, right, top.
pub const SIZE: [u32; 2] = [224, 200];
pub const SQUARE: [u32; 4] = [44, 44, 180, 156];
const MIDDLE: f32 = 112.0;

/// A ground to fight on: what it is called, where its middle lies, and how wide the way is there, in cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub name: &'static str,
    pub says: &'static str,
    pub at: [f32; 2],
    pub width: f32,
    /// From one side to the other.
    pub way: [f32; 2],
}
pub const GROUNDS: [Ground; 4] = [
    Ground { name: "Поляна", says: "Открытое место, 68 на 40 клеток", at: [MIDDLE, 100.0], width: 40.0, way: [1.0, 0.0] },
    Ground { name: "Узкий проход", says: "Проход в 5 клеток между двумя комнатами", at: [MIDDLE, 140.5], width: 5.0, way: [1.0, 0.0] },
    Ground { name: "Яма", says: "Комната 34 на 32 клетки: два входа по 8 клеток сбоку и один в 14 сверху", at: [MIDDLE, 59.0], width: 32.0, way: [1.0, 0.0] },
    Ground { name: "Коридор", says: "Проход в 12 клеток вдоль стены", at: [68.0, 100.0], width: 12.0, way: [0.0, 1.0] },
];

/// A wall: a line with rounded ends, half its width; `true`: there is another one on the other side of the middle.
const WALLS: [([f32; 2], [f32; 2], f32, bool); 8] = [
    // above the field, a way up at each end and one in the middle
    ([76.0, 122.0], [104.0, 122.0], 2.5, true),
    // the narrow pass
    ([MIDDLE, 129.0], [MIDDLE, 135.5], 2.5, false),
    ([MIDDLE, 145.5], [MIDDLE, 157.0], 2.5, false),
    // below the field
    ([76.0, 78.0], [103.0, 78.0], 2.5, true),
    // around the pit
    ([93.0, 76.0], [93.0, 66.0], 2.5, true),
    ([93.0, 54.0], [93.0, 43.0], 2.5, true),
    // the corridors beside the field
    ([76.0, 92.0], [76.0, 108.0], 2.5, true),
    ([60.0, 90.0], [60.0, 110.0], 2.5, true),
];
/// How far a place is from the nearest wall's foot; below 0: under it.
fn from_walls([x, y]: [f32; 2]) -> f32 {
    let one = |([ax, ay], [bx, by], half): ([f32; 2], [f32; 2], f32), x: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - ax - dx * along).hypot(y - ay - dy * along) - half
    };
    WALLS.iter().map(|(a, b, half, twice)| {
        let far = one((*a, *b, *half), x);
        if *twice { far.min(one((*a, *b, *half), 2.0 * MIDDLE - x)) } else { far }
    }).fold(f32::MAX, f32::min)
}
/// The middle of the cell lies under a wall.
fn is_wall(x: i32, y: i32) -> bool { from_walls([x as f32 + 0.5, y as f32 + 0.5]) < 0.0 }
/// How high the walls stand over the floor, in cells: steep sides, so that what is shut looks shut.
const HIGH: f32 = 3.0;
fn higher(x: f32, y: f32) -> f32 {
    let steep = (-from_walls([x, y]) / 1.4).clamp(0.0, 1.0);
    HIGH * steep * steep * (3.0 - 2.0 * steep)
}

/// Which of the ground's eight textures the walls have (arena.rs has its floor, lines, surroundings and bases in the first four).
const ROCK: u32 = 4;
const SIDE: usize = 64;
const POINTS: f32 = 8.0;

pub fn members() -> Vec<Member> {
    let arena = Arena { size: SIZE, square: SQUARE, ..Arena::default() };
    let mut members = arena::members(&arena);
    let done = walls(&mut members);
    debug_assert!(done.is_ok(), "{done:?}");
    members
}
fn walls(members: &mut Vec<Member>) -> Result<(), String> {
    reshape::reshape(members, |x, y| (higher(x as f32, y as f32) * 256.0).round() as i32, |x, y| is_wall(x, y).then_some(true))?;
    reshape::blind(members, is_wall)?;
    let mut painted: BTreeMap<[i32; 2], Vec<u32>> = BTreeMap::new();
    for by in 0..SIZE[1] as i32 / 8 {
        for bx in 0..SIZE[0] as i32 / 8 {
            let points: Vec<u32> = (0..SIDE * SIDE).map(|k| {
                let at = [(bx * 8) as f32 + ((k % SIDE) as f32 + 0.5) / POINTS, (by * 8) as f32 + ((k / SIDE) as f32 + 0.5) / POINTS];
                // the whole of it from the foot up, and a rim that runs out over the floor
                let part = ((0.35 - from_walls(at)) / 0.5 * 15.0).clamp(0.0, 15.0) as u32;
                part << (4 * ROCK)
            }).collect();
            if points.iter().any(|point| *point != 0) {
                painted.insert([bx, by], points);
            }
        }
    }
    repaint::repaint(members, |block| painted.get(&block).map(Vec::as_slice), &BTreeMap::new(), &[])?;
    let [w, h] = SIZE.map(|n| n * PIXELS as u32);
    let [left, bottom, right, top] = SQUARE.map(|n| n as f32);
    let pixels: Vec<[u8; 3]> = (0..w * h).map(|k| {
        let [x, y] = [((k % w) as f32 + 0.5) / PIXELS as f32, SIZE[1] as f32 - ((k / w) as f32 + 0.5) / PIXELS as f32];
        if x < left || x >= right || y < bottom || y >= top { [18, 20, 28] } else if from_walls([x, y]) < 0.0 { [24, 26, 36] } else if x < left + 20.0 { [44, 62, 96] } else if x >= right - 20.0 { [96, 48, 52] } else { [72, 78, 92] }
    }).collect();
    arena::put_picture(members, [w, h], &pixels);
    for member in members.iter_mut().filter(|member| member.name.ends_with("GameStrings.txt")) {
        let text = String::from_utf8_lossy(&member.bytes).replace("DocInfo/Name=Арена\r\n", "DocInfo/Name=Арена боёв\r\n").replace("DocInfo/Name=Arena\r\n", "DocInfo/Name=Fight Arena\r\n");
        member.bytes = text.into_bytes();
    }
    Ok(())
}

/// Is this place open ground, so far from every wall and from the edge?
pub fn is_open([x, y]: [f32; 2], far: f32) -> bool {
    let [left, bottom, right, top] = SQUARE.map(|n| n as f32);
    x >= left + far && x <= right - far && y >= bottom + far && y <= top - far && from_walls([x, y]) >= far
}
/// The nearest such place.
pub fn nearest_open(at: [f32; 2], far: f32) -> [f32; 2] {
    if is_open(at, far) { return at }
    for ring in 1..160 {
        let radius = ring as f32 * 0.5;
        let many = (radius * 8.0).ceil() as u32;
        for k in 0..many {
            let turn = k as f32 / many as f32 * std::f32::consts::TAU;
            let place = [at[0] + turn.cos() * radius, at[1] + turn.sin() * radius];
            if is_open(place, far) { return place }
        }
    }
    GROUNDS[0].at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::{MapInfo, TerrainDocument, TextureMasks};
    use hots_game_data::Blob;

    #[test]
    fn our_own_readers_read_it() {
        let mut all = arena::members(&Arena { size: SIZE, square: SQUARE, ..Arena::default() });
        walls(&mut all).unwrap();
        let blob = |name: &str| Blob::from_vec(all.iter().find(|m| m.name == name).unwrap().bytes.clone());
        let info = MapInfo::parse(&blob("MapInfo")).unwrap();
        assert_eq!(([info.width, info.height], info.playable_bounds), (SIZE, SQUARE));
        let ground = TerrainDocument::parse(&blob("t3Terrain.xml"), &blob("t3HeightMap")).unwrap();
        for (k, height) in ground.heights.iter().enumerate() {
            let [x, y] = [(k % (SIZE[0] as usize + 1)) as f32, (k / (SIZE[0] as usize + 1)) as f32];
            assert!((height - 8.0 - higher(x, y)).abs() < 0.01, "{x} {y}: {height}");
        }
        assert_eq!(TextureMasks::parse(&blob("t3TextureMasks")).unwrap().layers.len(), 8);
    }
    /// One gets from everywhere to everywhere, and the ways are as wide as they are said to be.
    #[test]
    fn the_grounds_are_what_they_are_called() {
        let free = |x: i32, y: i32| (SQUARE[0] as i32..SQUARE[2] as i32).contains(&x) && (SQUARE[1] as i32..SQUARE[3] as i32).contains(&y) && !is_wall(x, y);
        let (mut seen, mut next) = (std::collections::BTreeSet::new(), vec![(50, 100)]);
        while let Some((x, y)) = next.pop() {
            if free(x, y) && seen.insert((x, y)) { next.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]) }
        }
        let all = (0..SIZE[0] as i32).flat_map(|x| (0..SIZE[1] as i32).map(move |y| (x, y))).filter(|(x, y)| free(*x, *y)).count();
        assert_eq!(seen.len(), all, "something is cut off");
        for ground in GROUNDS { assert!(is_open(ground.at, 2.0), "{}", ground.name) }
        // the narrow pass, from below to above
        assert_eq!((130..150).filter(|y| !is_wall(MIDDLE as i32, *y)).count(), GROUNDS[1].width as usize);
        // the corridor, the field and the pit, across
        assert_eq!((62..78).filter(|x| !is_wall(*x, 100)).count(), GROUNDS[3].width as usize);
        assert_eq!((78..122).filter(|y| !is_wall(MIDDLE as i32 - 20, *y)).count(), GROUNDS[0].width as usize);
        assert_eq!((44..78).filter(|y| !is_wall(MIDDLE as i32 - 10, *y)).count(), GROUNDS[2].width as usize);
        // both halves alike
        assert!((0..112).all(|x| (0..SIZE[1] as i32).all(|y| is_wall(x, y) == is_wall(223 - x, y))));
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
