//! The cliffs of the game's maps: which sets they use, the levels of their corners, and what the other files say of the same cells.
use hots_formats::stormmap::{TerrainCliffLevels, TerrainDocument};
use hots_game_data::StormMapStorage;
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<_> = std::fs::read_dir(std::env::args().nth(1).ok_or("a folder")?)?.filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stormmap"))).collect();
    files.sort();
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let Ok(map) = StormMapStorage::open(&path) else { continue };
        let (Ok(xml), Ok(heights)) = (map.read_member("t3Terrain.xml"), map.read_member("t3HeightMap")) else { println!("{name}: no terrain"); continue };
        let text = String::from_utf8_lossy(xml.bytes()).into_owned();
        let of = |key: &str| -> f32 { text.split_once(&format!("{key}=\"")).and_then(|t| t.1.split('"').next()?.parse().ok()).unwrap_or(0.0) };
        let (bias, scale) = (of("quantizeBias"), of("quantizeScale"));
        let bytes = heights.bytes();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (w, h) = (word(8), word(12));
        let front = 32;
        let second = |x: usize, y: usize| { let at = front + (y * w + x) * 6 + 2; f32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])) * scale + bias };
        let mut levels: BTreeMap<i32, usize> = BTreeMap::new();
        (0..h).for_each(|y| (0..w).for_each(|x| *levels.entry((second(x, y) * 4.0).round() as i32).or_default() += 1));
        let odd = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| x % 2 == 0 && y % 2 == 0).count();
        println!("== {name} {w}x{h} front {front} of {} bias {bias} scale {scale}; second numbers x4: {:?} (corners of cells {odd})", bytes.len(), levels.iter().take(12).collect::<Vec<_>>());
        let sets: Vec<&str> = text.split("<cliffSet ").skip(1).filter_map(|t| t.split("name=\"").nth(1)?.split('"').next()).collect();
        let cells: BTreeMap<usize, (u32, u32, u32)> = text.split("<cc ").skip(1).filter_map(|t| {
            let k = |key: &str| t.split_once(&format!("{key}=\""))?.1.split('"').next()?.parse::<u32>().ok();
            Some((k("i")? as usize, (k(" f").or(k("f"))?, k("cid")?, k("cvar")?)))
        }).collect();
        let wide = (w - 1) / 2;
        let sync = map.read_member("t3SyncCliffLevel").ok().and_then(|b| TerrainCliffLevels::parse(&b).ok());
        let pnp = map.read_member("CellAttribute_Pnp").ok();
        let (mut kinds, mut shown) = (BTreeMap::<String, usize>::new(), 0);
        let mut flags: BTreeMap<(bool, u32), usize> = BTreeMap::new();
        for y in 0..(h - 1) / 2 {
            for x in 0..wide {
                let corner = |i: usize, j: usize| (second(2 * x + 2 * i, 2 * y + 2 * j) / 8.0).round() as i32 + 1;
                let c = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                let is_cliff = c.iter().any(|l| *l != c[0]);
                let cell = cells.get(&(y * wide + x));
                *flags.entry((is_cliff, cell.map_or(99, |c| c.0))).or_default() += 1;
                if is_cliff {
                    *kinds.entry(format!("{c:?}")).or_default() += 1;
                    if shown < 4 {
                        shown += 1;
                        let sy = sync.as_ref().map(|s| (0..2).flat_map(|j| (0..2).map(move |i| (i, j))).map(|(i, j)| s.levels[(2 * y + j) * s.width as usize + 2 * x + i]).collect::<Vec<_>>());
                        println!("   cliff cell {x},{y} corners {c:?} cell {cell:?} set {:?} sync {sy:?} middle {}", cell.and_then(|c| sets.get(c.1 as usize)), second(2 * x + 1, 2 * y + 1));
                    }
                }
            }
        }
        println!("   sets {sets:?} cells {} flags {flags:?} kinds {kinds:?} pnp {:?}", cells.len(), pnp.map(|p| p.bytes().len()));
        let doodads: Vec<&str> = text.split("<cliffDoodad ").skip(1).filter_map(|t| t.split("name=\"").nth(1)?.split('"').next()).take(4).collect();
        if !doodads.is_empty() { println!("   terrain objects {} {doodads:?}", text.matches("<cliffDoodad ").count()); }
        let _ = TerrainDocument::parse;
    }
    Ok(())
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
