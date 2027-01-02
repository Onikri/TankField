//! The game's sheer cliffs put into a map's members: the heights of the corners, what the simulation has for them, and the list of the walls.
//! What stands where is reckoned by the caller; the rules and where they come from: `hots-map-project/src/cliffs.rs`.
use crate::mpq_write::Member;
use crate::reshape::{find, word};
use std::collections::BTreeMap;

/// `CCliffMesh.CliffHeights`, in 1/256 of a cell.
const HEIGHTS: [i32; 4] = [-2048, 0, 512, 1024];
const PARTS: f32 = 256.0;

/// A cell of two by two.
#[derive(Clone, Debug)]
pub struct Wall {
    /// Its lower left corner, halved.
    pub at: [i32; 2],
    /// Which of the heights its nine places stand on and its four cells have for the simulation, row by row from below.
    pub nine: [u8; 9],
    pub quarters: [u8; 4],
    /// CCliff, and which of the like pieces. None: the cell is even.
    pub set: Option<(String, u8)>,
    /// Its ground is not drawn: the floor of a pit that has none.
    pub is_open: bool,
}

/// A slope between two heights, as the engine reads it of `rampList` (0x12db3a0); what lies under it is reckoned by the caller too
/// (`hots-map-project/src/ramps.rs`).
#[derive(Clone, Debug)]
pub struct Slope {
    /// Downhill: 0 up the map, 1 down, 2 right, 3 left.
    pub way: u8,
    pub high: u8,
    pub low: u8,
    /// `leftLo leftHi rightLo rightHi base mid`: the middle of each, half of it across and half of it along.
    pub boxes: [([i32; 2], i32, i32); 6],
    /// CCliff of its side walls.
    pub set: String,
    /// The corners under it: which height each counts for, and how high it is.
    pub corners: Vec<([i32; 2], u8, i32)>,
    /// Its cells of the ground: what the simulation has for them, and whether their ground is drawn.
    pub cells: Vec<([i32; 2], u16, bool)>,
    /// The cells of the cliffs it lies on, halved: no wall of the list may stand there, or the engine does not draw the ground (0x1195050).
    pub under: Vec<[i32; 2]>,
}
impl Slope {
    fn text(&self, sets: &[String]) -> String {
        // uphill, and to the right of one who goes up
        let (u, r) = match self.way {
            0 => ([0, -1], [-1, 0]),
            1 => ([0, 1], [1, 0]),
            2 => ([-1, 0], [0, 1]),
            _ => ([1, 0], [0, -1]),
        };
        let boxes: String = ["leftLo", "leftHi", "rightLo", "rightHi", "base", "mid"].iter().zip(&self.boxes).map(|(name, (at, across, along))| {
            let n = |k: i32| exponent(k as f32);
            format!(" {name}=\"u({}, {}) r({}, {}) c=({}, {}) w={} h={}\"", n(u[0]), n(u[1]), n(r[0]), n(r[1]), n(at[0]), n(at[1]), n(*across), n(*along))
        }).collect();
        let set = sets.iter().position(|one| *one == self.set).unwrap_or(0);
        format!("            <ramp dir=\"{}\" hi=\"{}\" lo=\"{}\"{boxes} cid=\"{set}\"/>\r\n", self.way, self.high, self.low)
    }
}
/// As C prints it with %e: the engine reads it back with that.
fn exponent(value: f32) -> String {
    let text = format!("{value:.6e}");
    let (number, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    format!("{number}e{}{:02}", if power < 0 { '-' } else { '+' }, power.abs())
}

/// Which of the four heights the corners of the ground stand on, row by row from below.
pub fn levels(members: &[Member]) -> Result<([i32; 2], Vec<u8>), String> {
    let member = members.iter().find(|member| member.name.eq_ignore_ascii_case("t3HeightMap")).ok_or("в карте нет t3HeightMap")?;
    let size = [word(&member.bytes, 8)?, word(&member.bytes, 12)?].map(|k| k as i32);
    let each = member.bytes.get(32..).ok_or("t3HeightMap обрывается")?.chunks_exact(6);
    let all: Vec<u8> = each.take((size[0] * size[1]) as usize).map(|corner| corner[4].min(3)).collect();
    if all.len() != (size[0] * size[1]) as usize {
        return Err("t3HeightMap обрывается".to_owned());
    }
    Ok((size, all))
}
/// The set of textures the map is laid with.
pub fn tiles_of(members: &[Member]) -> String {
    let text = members.iter().find(|member| member.name.eq_ignore_ascii_case("t3Terrain.xml")).map(|member| String::from_utf8_lossy(&member.bytes));
    text.and_then(|text| Some(text.split_once("tileSet=\"")?.1.split('"').next()?.to_owned())).unwrap_or_default()
}
/// The text between the tags of an element with children, with both ends of it.
fn part<'a>(text: &'a str, name: &str) -> Option<(std::ops::Range<usize>, &'a str)> {
    let from = text.find(&format!("<{name} "))?;
    let end = format!("</{name}>");
    let long = text[from..].find(&end)? + end.len();
    Some((from..from + long, &text[from..from + long]))
}
fn of<'a>(one: &'a str, name: &str) -> Option<&'a str> {
    one.split_once(&format!(" {name}=\""))?.1.split('"').next()
}

/// The seen heights go into the second number of a corner through the file's own fineness: `reshape` makes room for them first.
pub fn raise(members: &mut [Member], walls: &[Wall], slopes: &[Slope]) -> Result<(), String> {
    if walls.is_empty() && slopes.is_empty() {
        return Ok(());
    }
    let ([wide, high], was) = levels(members)?;
    let mut is = was.clone();
    let on = |[i, j]: [i32; 2]| i >= 0 && j >= 0 && i * 2 + 2 < wide && j * 2 + 2 < high;
    if let Some(wall) = walls.iter().find(|wall| !on(wall.at)) {
        return Err(format!("утёс за краем карты: {:?}", wall.at));
    }
    for wall in walls {
        let [x, y] = wall.at.map(|k| k * 2);
        wall.nine.iter().enumerate().for_each(|(k, level)| is[((y + k as i32 / 3) * wide + x + k as i32 % 3) as usize] = *level);
    }
    let mut up: Vec<i32> = is.iter().map(|level| HEIGHTS[usize::from(*level)]).collect();
    for (at, level, height) in slopes.iter().flat_map(|slope| &slope.corners) {
        if !(0..wide).contains(&at[0]) || !(0..high).contains(&at[1]) || *level > 3 {
            return Err(format!("спуск за краем карты: {at:?}"));
        }
        let k = (at[1] * wide + at[0]) as usize;
        (is[k], up[k]) = (*level, *height);
    }
    let by = |k: usize| up[k] - HEIGHTS[usize::from(was[k])];

    let member = find(members, "t3SyncHeightMap")?;
    for (k, corner) in member.bytes[64..].chunks_exact_mut(4).take(is.len()).enumerate() {
        let height = i32::from(i16::from_le_bytes([corner[0], corner[1]])) + by(k);
        corner[..2].copy_from_slice(&(height.clamp(i16::MIN.into(), i16::MAX.into()) as i16).to_le_bytes());
        // the level once more: on all maps of the game the same as in t3HeightMap; the path grid is made of it
        corner[2..].copy_from_slice(&u16::from(is[k]).to_le_bytes());
    }
    let member = find(members, "t3SyncCliffLevel")?;
    for wall in walls {
        for (k, level) in wall.quarters.iter().enumerate() {
            let [x, y] = [wall.at[0] * 2 + k as i32 % 2, wall.at[1] * 2 + k as i32 / 2];
            let at = 32 + ((y * (wide - 1) + x) * 2) as usize;
            member.bytes.get_mut(at..at + 2).ok_or("t3SyncCliffLevel обрывается")?.copy_from_slice(&(u16::from(*level) * 64).to_le_bytes());
        }
    }
    for ([x, y], level, _) in slopes.iter().flat_map(|slope| &slope.cells) {
        let at = 32 + ((y * (wide - 1) + x) * 2) as usize;
        member.bytes.get_mut(at..at + 2).ok_or("t3SyncCliffLevel обрывается")?.copy_from_slice(&level.to_le_bytes());
    }

    // the lowest bit: the ground is not drawn; so it is at every cliff of the game's maps and under the bottomless pits
    if let Ok(member) = find(members, "t3CellFlags") {
        for wall in walls {
            for k in 0..4 {
                let at = 32 + (wall.at[1] * 2 + k / 2) * (wide - 1) + wall.at[0] * 2 + k % 2;
                if let Some(flags) = member.bytes.get_mut(at as usize) {
                    *flags = if wall.set.is_some() || wall.is_open { *flags | 1 } else { *flags & !1 };
                }
            }
        }
        for ([x, y], _, is_drawn) in slopes.iter().flat_map(|slope| &slope.cells) {
            if let Some(flags) = member.bytes.get_mut((32 + y * (wide - 1) + x) as usize) {
                *flags = if *is_drawn { *flags & !1 } else { *flags | 1 };
            }
        }
    }

    let mut text = String::from_utf8(find(members, "t3Terrain.xml")?.bytes.clone()).map_err(|_| "t3Terrain.xml не читается")?;
    let number = |name: &str| of(&text, name).and_then(|n| n.trim().parse::<f32>().ok()).ok_or_else(|| format!("t3Terrain.xml: нет {name}"));
    let (bias, scale) = (number("quantizeBias")?, number("quantizeScale")?);
    let member = find(members, "t3HeightMap")?;
    let seen: Vec<[f32; 2]> = member.bytes[32..].chunks_exact(6).take(is.len()).enumerate().map(|(k, corner)| {
        let one = |at: usize| f32::from(u16::from_le_bytes([corner[at], corner[at + 1]])) * scale - bias;
        [one(0), one(2) + by(k) as f32 / PARTS]
    }).collect();
    let (low, top) = seen.iter().flatten().fold((f32::MAX, f32::MIN), |(low, top), h| (low.min(*h), top.max(*h)));
    let (new_bias, new_scale) = if low >= -bias && top <= f32::from(u16::MAX) * scale - bias { (bias, scale) } else { (0.01 - low, (top - low + 0.02) / f32::from(u16::MAX)) };
    for (k, (corner, parts)) in member.bytes[32..].chunks_exact_mut(6).zip(&seen).enumerate() {
        let [a, b] = parts.map(|h| ((h + new_bias) / new_scale).round().clamp(0.0, u16::MAX.into()) as u16).map(u16::to_le_bytes);
        corner.copy_from_slice(&[a[0], a[1], b[0], b[1], is[k], 0]);
    }
    for (name, value) in [("quantizeBias", new_bias), ("quantizeScale", new_scale)] {
        let old = of(&text, name).unwrap_or_default().to_owned();
        text = text.replacen(&format!("{name}=\"{old}\""), &format!("{name}=\"{value:e}\""), 1);
    }

    // the sets the map has already keep their numbers
    let mut sets: Vec<String> = part(&text, "cliffSetList").map_or_else(Vec::new, |(_, list)| list.split("<cliffSet ").skip(1).filter_map(|one| Some(of(&format!(" {one}"), "name")?.to_owned())).collect());
    let mut cells: BTreeMap<i32, String> = part(&text, "cliffCellList").map_or_else(BTreeMap::new, |(_, list)| {
        list.split("<cc ").skip(1).filter_map(|one| Some((of(&format!(" {one}"), "i")?.parse().ok()?, one.split("/>").next()?.trim().to_owned()))).collect()
    });
    let row = (wide - 1) / 2;
    for wall in walls {
        let index = wall.at[1] * row + wall.at[0];
        match &wall.set {
            Some((name, variant)) => {
                let set = sets.iter().position(|one| one == name).unwrap_or_else(|| {
                    sets.push(name.clone());
                    sets.len() - 1
                });
                cells.insert(index, format!("i=\"{index}\" f=\"1\" cid=\"{set}\" cvar=\"{variant}\""));
            }
            None => drop(cells.remove(&index)),
        }
    }
    for slope in slopes {
        slope.under.iter().for_each(|at| drop(cells.remove(&(at[1] * row + at[0]))));
        if !sets.contains(&slope.set) {
            sets.push(slope.set.clone());
        }
    }
    let list: String = cells.values().map(|one| format!("            <cc {one}/>\r\n")).collect();
    let list = format!("<cliffCellList num=\"{}\" numOccupied=\"{}\">\r\n{list}        </cliffCellList>", row * ((high - 1) / 2), cells.len());
    match part(&text, "cliffCellList").map(|(at, _)| at) {
        Some(at) => text.replace_range(at, &list),
        None => text = text.replacen("    </heightMap>", &format!("        {list}\r\n    </heightMap>"), 1),
    }
    if !sets.is_empty() {
        let list: String = sets.iter().enumerate().map(|(k, name)| format!("            <cliffSet i=\"{k}\" name=\"{name}\"/>\r\n")).collect();
        let list = format!("<cliffSetList num=\"{}\">\r\n{list}        </cliffSetList>", sets.len());
        match part(&text, "cliffSetList").map(|(at, _)| at) {
            Some(at) => text.replace_range(at, &list),
            None => text = text.replacen("        <vertData ", &format!("        {list}\r\n        <vertData "), 1),
        }
    }
    if !slopes.is_empty() {
        let list: String = slopes.iter().map(|slope| slope.text(&sets)).collect();
        let list = format!("<rampList num=\"{}\">\r\n{list}        </rampList>", slopes.len());
        let (at, _) = part(&text, "cliffSetList").ok_or("t3Terrain.xml: нет cliffSetList")?;
        text.insert_str(at.end, &format!("\r\n        {list}"));
    }
    find(members, "t3Terrain.xml")?.bytes = text.into_bytes();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arena, reshape, stormmap::{TerrainCliffLevels, TerrainDocument}};
    use hots_game_data::Blob;

    #[test]
    fn a_wall_is_read_as_it_was_written() {
        let mut members = arena::members(&Default::default());
        let (size, was) = levels(&members).unwrap();
        assert!(was.iter().all(|level| *level == 1));
        let (_, before) = reshape::heights(&members).unwrap();
        let wall = |at, nine, quarters| Wall { at, nine, quarters, set: Some(("StormCastleCliff0".to_owned(), 2)), is_open: false };
        raise(&mut members, &[wall([20, 21], [1, 1, 1, 3, 3, 3, 3, 3, 3], [1, 1, 3, 3]), wall([21, 21], [1, 1, 1, 3, 3, 3, 3, 3, 3], [1, 1, 3, 3])], &[]).unwrap();
        let blob = |name: &str| Blob::from_vec(members.iter().find(|member| member.name == name).unwrap().bytes.clone());
        let read = TerrainDocument::parse(&blob("t3Terrain.xml"), &blob("t3HeightMap")).unwrap();
        assert_eq!((read.cliff_cells.len(), read.cliff_set_name(0)), (2, Some("StormCastleCliff0")));
        assert_eq!((read.cliff_cells[0].index as i32, read.cliff_cells[0].variant, read.cliff_cells[0].flags), (21 * (size[0] - 1) / 2 + 20, 2, 1));
        let at = |x: i32, y: i32| (y * size[0] + x) as usize;
        assert!((read.heights[at(41, 43)] - read.heights[at(41, 42)] - 4.0).abs() < 0.01);
        let (_, after) = reshape::heights(&members).unwrap();
        assert_eq!((after[at(41, 44)] - before[at(41, 44)], after[at(41, 42)] - before[at(41, 42)]), (1024, 0));
        let sync = TerrainCliffLevels::parse(&blob("t3SyncCliffLevel")).unwrap();
        assert_eq!((sync.level(41, 42), sync.level(41, 43)), (1, 3));
        // and away again
        let even = |at| Wall { at, nine: [1; 9], quarters: [1; 4], set: None, is_open: false };
        raise(&mut members, &[even([20, 21]), even([21, 21])], &[]).unwrap();
        let blob = |name: &str| Blob::from_vec(members.iter().find(|member| member.name == name).unwrap().bytes.clone());
        assert!(TerrainDocument::parse(&blob("t3Terrain.xml"), &blob("t3HeightMap")).unwrap().cliff_cells.is_empty());
        assert_eq!(reshape::heights(&members).unwrap().1, before);
    }
    #[test]
    fn a_slope_is_written_as_the_engine_reads_it() {
        let mut members = arena::members(&Default::default());
        let (size, _) = levels(&members).unwrap();
        // one step down the map from 40, 44, with a wall of the same cliff beside it
        let boxes = [([37, 42], 1, 2), ([37, 42], 1, 2), ([43, 42], 1, 2), ([43, 42], 1, 2), ([40, 42], 4, 2), ([40, 42], 2, 2)];
        let slope = Slope {
            way: 1, high: 2, low: 1, boxes, set: "StormCastleCliff1".to_owned(), corners: vec![([40, 43], 1, 384), ([40, 42], 1, 256), ([36, 43], 1, 0)], cells: vec![([40, 43], 120, true), ([36, 43], 64, false)], under: vec![[18, 21]],
        };
        // the map has one there already
        raise(&mut members, &[Wall { at: [18, 21], nine: [1; 9], quarters: [1; 4], set: Some(("StormCastleCliff0".to_owned(), 0)), is_open: false }], &[]).unwrap();
        let wall = Wall { at: [17, 21], nine: [1, 1, 1, 2, 2, 2, 2, 2, 2], quarters: [1, 1, 2, 2], set: Some(("StormCastleCliff0".to_owned(), 0)), is_open: false };
        let (_, before) = reshape::heights(&members).unwrap();
        raise(&mut members, &[wall], &[slope]).unwrap();
        let bytes = |name: &str| members.iter().find(|member| member.name == name).unwrap().bytes.clone();
        let text = String::from_utf8(bytes("t3Terrain.xml")).unwrap();
        let (_, list) = part(&text, "rampList").unwrap();
        assert_eq!((of(list, "num"), of(list, "dir"), of(list, "hi"), of(list, "lo"), of(list, "cid")), (Some("1"), Some("1"), Some("2"), Some("1"), Some("1")));
        assert_eq!(of(list, "leftLo"), Some("u(0.000000e+00, 1.000000e+00) r(1.000000e+00, 0.000000e+00) c=(3.700000e+01, 4.200000e+01) w=1.000000e+00 h=2.000000e+00"));
        assert!(text.find("<rampList") > text.find("</cliffSetList>") && text.find("<rampList") < text.find("</heightMap>"));
        let k = |x: i32, y: i32| (y * size[0] + x) as usize;
        let (_, after) = reshape::heights(&members).unwrap();
        assert_eq!([(40, 43), (40, 42), (36, 43), (36, 44)].map(|(x, y)| after[k(x, y)] - before[k(x, y)]), [384, 256, 0, 512]);
        // the level stands in both
        let (sync, all) = (bytes("t3SyncHeightMap"), levels(&members).unwrap().1);
        assert!(all.iter().enumerate().all(|(k, level)| sync[64 + k * 4 + 2] == *level && sync[64 + k * 4 + 3] == 0));
        let cell = (43 * (size[0] - 1) + 40) as usize;
        assert_eq!((bytes("t3SyncCliffLevel")[32 + cell * 2], bytes("t3CellFlags")[32 + cell] & 1, bytes("t3CellFlags")[32 + cell - 4] & 1), (120, 0, 1));
        let read = TerrainDocument::parse(&Blob::from_vec(bytes("t3Terrain.xml")), &Blob::from_vec(bytes("t3HeightMap"))).unwrap();
        assert_eq!(read.cliff_cells.iter().map(|cell| cell.index as i32).collect::<Vec<_>>(), [21 * (size[0] - 1) / 2 + 17]);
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
