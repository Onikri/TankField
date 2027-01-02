//! What one sees from a place of a map: the engine's own line of sight (0x9b1160 -> 0x9ab6b0 / 0x9ac000, docs/handover/vision-los.md) over the
//! layers the engine has now, changed where the draft's ground is another than the built one.
use crate::mpq_write::Member;
use hots_replay_core::navmesh_build::{CellAttributes, CELL_ATTRIBUTE_LAYERS};
#[path = "stormreplay/world_start/vision_los.rs"]
#[allow(dead_code)]
mod los;
use los::Bitmap;

/// The layers `Vbl` and `Vsh` of the cell attributes (vision_layers.rs).
const HIDES: usize = 7;
const GRASS: usize = 8;
/// So far over the ground such a cell goes (0xb63b10).
const TALL: u8 = 0x28;
const WORDS: usize = 0x800;

/// The ground alone, out of a map's members: how high its cells are, and which of them hide what is behind.
#[derive(Clone)]
pub struct Rise {
    size: [i32; 2],
    levels: Vec<u8>,
    hides: Vec<bool>,
    grass: Vec<bool>,
}
impl Rise {
    /// `least`: `MinimumVisionCliffLevel` of the ground (CTerrain).
    pub fn of(members: &[Member], least: u32) -> Option<Self> {
        let find = |name: &str| members.iter().find(|member| member.name.eq_ignore_ascii_case(name)).map(|member| member.bytes.as_slice());
        let raw = find("t3SyncCliffLevel")?;
        let word = |at: usize| raw.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let size = [word(8)?, word(12)?];
        if size.iter().any(|side| !(1..=256).contains(side)) {
            return None;
        }
        let floor = (least << 6) as u16;
        let many = (size[0] * size[1]) as usize;
        // 0x9ae420
        let levels = (0..many).map(|k| (floor.max(raw.get(32 + 2 * k..34 + 2 * k).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))).wrapping_add(8) >> 4) as u8).collect();
        let files: Vec<Option<&[u8]>> = CELL_ATTRIBUTE_LAYERS.iter().map(|layer| find(&format!("CellAttribute_{layer}"))).collect();
        let attributes = CellAttributes::load(size[0], size[1], &files);
        let any = |layer: usize| (0..many as i32).map(|k| (0..4).any(|id| (0..2).any(|sub| attributes.test(layer, k % size[0], k / size[0], id, sub)))).collect();
        Some(Self { size, levels, hides: any(HIDES), grass: any(GRASS) })
    }
}
/// What bars the view on a map.
#[derive(Clone)]
pub struct Sight {
    bounds: [i32; 4],
    heights: Vec<u8>,
    bushes: Box<Bitmap>,
    open: Box<[Bitmap; 8]>,
    bars: Box<[Bitmap; 8]>,
}
fn put(map: &mut Bitmap, x: i32, y: i32, on: bool) {
    let (word, bit) = (&mut map[(y as usize) << 3 | (x as usize) >> 5], 1u32 << (x & 31));
    if on { *word |= bit } else { *word &= !bit }
}
fn get(map: &Bitmap, x: i32, y: i32) -> bool {
    (0..256).contains(&x) && (0..256).contains(&y) && map[(y as usize) << 3 | (x as usize) >> 5] >> (x & 31) & 1 != 0
}
impl Sight {
    /// `live`: the engine's answer to `Ask::Sights`.
    pub fn of(live: &[u8]) -> Option<Self> {
        let words = |from: usize, many: usize| live.get(from..from + 4 * many).map(|raw| raw.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect::<Vec<u32>>());
        let eight = |from: usize| Some(Box::new(words(from, 8 * WORDS)?.chunks_exact(WORDS).map(|one| one.try_into().ok()).collect::<Option<Vec<Bitmap>>>()?.try_into().ok()?));
        let bounds: Vec<i32> = words(0, 4)?.into_iter().map(|side| side as i32).collect();
        Some(Self {
            bounds: bounds.try_into().ok()?,
            heights: live.get(0x10..0x10010)?.to_vec(),
            bushes: Box::new(words(0x10010, WORDS)?.try_into().ok()?),
            open: eight(0x12010)?,
            bars: eight(0x22010)?,
        })
    }
    /// The same where the ground will be another; what stands there now is not known to move with it.
    pub fn over(mut self, was: &Rise, new: &Rise) -> Self {
        if was.size != new.size {
            return self;
        }
        for k in 0..new.levels.len() {
            if (was.levels[k], was.hides[k], was.grass[k]) == (new.levels[k], new.hides[k], new.grass[k]) {
                continue;
            }
            let (x, y, level) = (k as i32 % new.size[0], k as i32 / new.size[0], new.levels[k]);
            self.heights[(y as usize) << 8 | x as usize] = level;
            // 0x9b09b0, then 0x9ae0e0 or 0x9b0780
            let plain = ((usize::from(level) + 1) >> 2).min(8);
            let tall = ((usize::from(level) + usize::from(TALL) + 3) >> 2).min(8);
            let grass = !new.hides[k] && new.grass[k];
            put(&mut self.bushes, x, y, grass);
            for one in 0..8 {
                put(&mut self.bars[one], x, y, one < if new.hides[k] || grass { tall } else { plain });
                put(&mut self.open[one], x, y, one >= if grass { tall } else { plain });
            }
        }
        self
    }
    /// 0x9b0e60: who is there stands in a bush.
    fn is_hidden(&self, [px, py]: [f64; 2]) -> bool {
        let at = [px, py].map(|side| (side * 4096.0).round() as i32);
        let (x, y) = (at[0] >> 12, at[1] >> 12);
        let bush = |x: i32, y: i32| get(&self.bushes, x, y);
        if bush(x, y) {
            return true;
        }
        let (fx, fy) = (at[0] & 0xfff, at[1] & 0xfff);
        let (edge, a, b) = match (fy > fx, fx + fy < 0x1000) {
            (true, true) => ((x - 1, y), (x, y - 1), (x, y + 1)),
            (true, false) => ((x, y + 1), (x - 1, y), (x + 1, y)),
            (false, true) => ((x, y - 1), (x - 1, y), (x + 1, y)),
            (false, false) => ((x + 1, y), (x, y - 1), (x, y + 1)),
        };
        bush(edge.0, edge.1) && (bush(a.0, a.1) || bush(b.0, b.1))
    }
    /// The cells seen from there by one with that sight, on whose way nothing is transparent: a side sees through its own gates besides.
    /// `height`: `VisionHeight` of its kind.
    pub fn seen(&self, at: [f64; 2], sight: f64, height: f64) -> Vec<[i32; 2]> {
        let [left, bottom, right, top] = self.bounds;
        let cell = [at[0].floor() as i32 - left, at[1].floor() as i32 - bottom];
        if cell[0] < 0 || cell[1] < 0 || cell[0] >= right - left || cell[1] >= top - bottom || sight < 0.0 {
            return Vec::new();
        }
        let up = (height * 4.0).floor() as i32 as u8;
        let viewer = los::Viewer {
            cell,
            radius: (sight.floor() as u32).min(31),
            level: self.heights[(cell[1] as usize) << 8 | cell[0] as usize].wrapping_add(up).wrapping_add(2) >> 2,
            blockers: &self.bars,
            open: &self.open,
            shrub: self.is_hidden([at[0] - f64::from(left), at[1] - f64::from(bottom)]).then_some(&*self.bushes),
        };
        let Ok((from, first, rows)) = los::visible_rows(&viewer) else { return Vec::new() };
        let bits = |(k, row): (usize, u64)| (0..64).filter(move |bit| row >> bit & 1 != 0).map(move |bit| [from + bit, first + k as i32]);
        rows.into_iter().enumerate().flat_map(bits).filter(|[x, y]| (0..right - left).contains(x) && (0..top - bottom).contains(y)).map(|[x, y]| [x + left, y + bottom]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn member(name: &str, bytes: Vec<u8>) -> Member {
        Member { name: name.into(), bytes }
    }
    /// 64 x 64, two levels up where `up` says, hiding where `hides` says.
    fn rise(up: impl Fn(i32, i32) -> bool, hides: impl Fn(i32, i32) -> bool) -> Rise {
        let mut cliff = vec![0u8; 32];
        cliff[8..12].copy_from_slice(&64i32.to_le_bytes());
        cliff[12..16].copy_from_slice(&64i32.to_le_bytes());
        for k in 0..64 * 64 {
            cliff.extend((if up(k % 64, k / 64) { 192u16 } else { 64 }).to_le_bytes());
        }
        let mut bits = (64u32 * 64 * 8).to_le_bytes().to_vec();
        bits.extend((0..64 * 64).map(|k| if hides(k % 64, k / 64) { 0xffu8 } else { 0 }));
        Rise::of(&[member("t3SyncCliffLevel", cliff), member(&format!("CellAttribute_{}", CELL_ATTRIBUTE_LAYERS[HIDES]), bits)], 1).unwrap()
    }
    fn flat() -> Sight {
        let mut live = Vec::new();
        [0u32, 0, 64, 64].iter().for_each(|side| live.extend(side.to_le_bytes()));
        live.extend([4u8; 0x10000]);
        live.extend([0u8; 0x2000]);
        // level 4 of the ground: (4 + 1) >> 2 = 1, so the lowest of the eight is barred
        for one in 0..8 { live.extend([if one >= 1 { 0xffu8 } else { 0 }; 0x2000]) }
        for one in 0..8 { live.extend([if one < 1 { 0xffu8 } else { 0 }; 0x2000]) }
        Sight::of(&live).unwrap()
    }
    #[test]
    fn a_wall_and_a_height_hide_what_is_behind_them() {
        let even = rise(|_, _| false, |_, _| false);
        let all = flat().seen([32.5, 32.5], 12.0, 0.0);
        assert!(all.contains(&[40, 32]) && all.contains(&[24, 32]) && !all.contains(&[46, 32]));
        let wall = flat().over(&even, &rise(|_, _| false, |x, _| x == 36)).seen([32.5, 32.5], 12.0, 0.0);
        assert!(wall.contains(&[36, 32]) && !wall.contains(&[40, 32]) && wall.contains(&[24, 32]));
        let height = flat().over(&even, &rise(|x, _| x >= 36, |_, _| false));
        assert!(!height.seen([32.5, 32.5], 12.0, 0.0).contains(&[40, 32]));
        assert!(height.seen([40.5, 32.5], 12.0, 0.0).contains(&[34, 32]));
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
