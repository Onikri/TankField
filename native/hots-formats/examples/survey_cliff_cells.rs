//! What the game's maps hold at the nine corners of a cliff's cell: rules for writing such cells, counted over all maps of a folder.
use hots_game_data::StormMapStorage;
use std::collections::{BTreeMap, BTreeSet};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<_> = std::fs::read_dir(std::env::args().nth(1).ok_or("a folder")?)?.filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stormmap"))).collect();
    files.sort();
    // by map: keep one of each content
    let mut seen = BTreeSet::new();
    let (mut inner, mut masks, mut sync_level, mut sync_height, mut first, mut variants, mut pnp_of, mut flat_with, mut bare) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new());
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("tf-98785") || name.contains("own-") || name.contains("tank-") { continue }
        let Ok(map) = StormMapStorage::open(&path) else { continue };
        let (Ok(xml), Ok(heights), Ok(sync), Ok(levels), Ok(pnp)) = (map.read_member("t3Terrain.xml"), map.read_member("t3HeightMap"), map.read_member("t3SyncHeightMap"), map.read_member("t3SyncCliffLevel"), map.read_member("CellAttribute_Pnp")) else { println!("{name}: something is missing"); continue };
        let text = String::from_utf8_lossy(xml.bytes()).into_owned();
        if !seen.insert(text.clone()) { continue }
        let of = |key: &str| -> f32 { text.split_once(&format!("{key}=\"")).and_then(|t| t.1.split('"').next()?.parse().ok()).unwrap_or(0.0) };
        let (bias, scale) = (of("quantizeBias"), of("quantizeScale"));
        let half = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let bytes = heights.bytes();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (w, h) = (word(8), word(12));
        let at = |x: usize, y: usize| 32 + (y * w + x) * 6;
        let low = (0..w * h).map(|i| half(bytes, 34 + i * 6)).min().unwrap();
        let level = |x: usize, y: usize| ((f32::from(half(bytes, at(x, y) + 2)) - f32::from(low)) * scale / 8.0 * 100.0).round() as i32;
        let cells: BTreeMap<usize, (u32, u32, u32)> = text.split("<cc ").skip(1).filter_map(|t| {
            let k = |key: &str| t.split_once(&format!("{key}=\""))?.1.split('"').next()?.parse::<u32>().ok();
            Some((k("i")? as usize, (k("f")?, k("cid")?, k("cvar")?)))
        }).collect();
        let wide = (w - 1) / 2;
        for y in 0..(h - 1) / 2 {
            for x in 0..wide {
                let nine: Vec<i32> = (0..3).flat_map(|j| (0..3).map(move |i| (i, j))).map(|(i, j)| level(2 * x + i, 2 * y + j)).collect();
                let base = *[nine[0], nine[2], nine[6], nine[8]].iter().min().unwrap();
                let rel: Vec<i32> = nine.iter().map(|k| k - base).collect();
                let is_cliff = [rel[0], rel[2], rel[6], rel[8]].iter().any(|k| *k != 0);
                let cell = cells.get(&(y * wide + x));
                if !is_cliff {
                    if let Ok(flags) = map.read_member("t3CellFlags") {
                        let b = flags.bytes();
                        let q = b[32 + 2 * y * (w - 1) + 2 * x];
                        *flat_with.entry(format!("FLATFLAGS bit0 {} listed {}", q & 1, cell.map_or(99, |c| c.0))).or_default() += 1;
                    }
                    if let Some(c) = cell { *flat_with.entry(format!("flat cell flag {} uneven inside {}", c.0, rel.iter().any(|k| *k != 0))).or_default() += 1 }
                    if cell.is_none() && rel.iter().any(|k| *k != 0) { *bare.entry(format!("{name} bare cell uneven inside")).or_default() += 1 }
                    continue;
                }
                let Some(cell) = cell else { *bare.entry(format!("{name} cliff without a cell")).or_default() += 1; continue };
                let corners = [rel[0], rel[2], rel[8], rel[6]];
                *inner.entry(format!("{corners:?} f{} -> below {} right {} up {} left {} middle {}", cell.0, rel[1], rel[5], rel[7], rel[3], rel[4])).or_default() += 1;
                let nine_masks: Vec<u16> = (0..3).flat_map(|j| (0..3).map(move |i| (i, j))).map(|(i, j)| half(bytes, at(2 * x + i, 2 * y + j) + 4)).collect();
                *masks.entry(format!("{nine_masks:?}")).or_default() += 1;
                let l = |x: usize, y: usize| half(levels.bytes(), 32 + (y * (w - 1) + x) * 2);
                *sync_level.entry(format!("{corners:?} -> {:?}", [l(2 * x, 2 * y), l(2 * x + 1, 2 * y), l(2 * x + 1, 2 * y + 1), l(2 * x, 2 * y + 1)])).or_default() += 1;
                let s = |x: usize, y: usize| f32::from(half(sync.bytes(), 64 + (y * w + x) * 4) as i16) / 256.0;
                let seen_at = |x: usize, y: usize| f32::from(half(bytes, at(x, y))) * scale + bias + f32::from(half(bytes, at(x, y) + 2)) * scale + bias;
                (0..3).for_each(|j| (0..3).for_each(|i| *sync_height.entry(format!("{} {:+.1}", if (i, j) == (1, 1) { "middle" } else if i != 1 && j != 1 { "corner" } else { "edge" }, seen_at(2 * x + i, 2 * y + j) - s(2 * x + i, 2 * y + j))).or_default() += 1));
                {
                    let m = &nine_masks;
                    let c = [m[0], m[2], m[8], m[6]];
                    let mut high = c; high.sort_unstable_by(|a, b| b.cmp(a));
                    let middle = if c[0] == c[2] && c[1] == c[3] { high[3] } else { high[1] };
                    let is = [m[1], m[5], m[7], m[3], m[4]];
                    let told = [c[0].max(c[1]), c[1].max(c[2]), c[2].max(c[3]), c[3].max(c[0]), middle];
                    let second = |a: usize, b: usize, c: usize, d: usize| { let mut v = [m[a], m[b], m[c], m[d]]; v.sort_unstable(); v[1] * 64 };
                    let sync_told = [second(0, 1, 3, 4), second(1, 2, 4, 5), second(4, 5, 7, 8), second(3, 4, 6, 7)];
                    let sync_is = [l(2 * x, 2 * y), l(2 * x + 1, 2 * y), l(2 * x + 1, 2 * y + 1), l(2 * x, 2 * y + 1)];
                    let distinct = c.iter().collect::<BTreeSet<_>>().len();
                    *pnp_of.entry(format!("RULE {distinct} levels: corners {} sync {}", is == told, sync_is == sync_told)).or_default() += 1;
                    if is != told || sync_is != sync_told { println!("OFF {name} {x},{y} {c:?} is {is:?} told {told:?} sync {sync_is:?} told {sync_told:?} cell {cell:?}") }
                }
                if let Ok(flags) = map.read_member("t3CellFlags") {
                    let b = flags.bytes(); let front = b.len() - (w - 1) * (h - 1);
                    let q = |x: usize, y: usize| b[front + y * (w - 1) + x];
                    *flat_with.entry(format!("CELLFLAGS front {front} cliff {:?}", [q(2 * x, 2 * y), q(2 * x + 1, 2 * y), q(2 * x + 1, 2 * y + 1), q(2 * x, 2 * y + 1)])).or_default() += 1;
                }
                let f = |x: usize, y: usize| f32::from(half(bytes, at(x, y))) * scale;
                let spread = (0..9).map(|k| f(2 * x + k % 3, 2 * y + k / 3)).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
                *first.entry(format!("spread of the first {:.0}", spread.1 - spread.0)).or_default() += 1;
                *variants.entry(format!("{:?} variant {}", { let mut c = corners; let k = (0..4).map(|r| { let mut d = corners; d.rotate_left(r); d }).min().unwrap(); c.copy_from_slice(&k); c }, cell.2)).or_default() += 1;
                let p = |x: usize, y: usize| pnp.bytes().len().checked_sub((w - 1) * (h - 1)).and_then(|front| pnp.bytes().get(front + y * (w - 1) + x).copied());
                *pnp_of.entry(format!("{:?}", [p(2 * x, 2 * y), p(2 * x + 1, 2 * y), p(2 * x + 1, 2 * y + 1), p(2 * x, 2 * y + 1)].map(|k| k.unwrap_or(77)))).or_default() += 1;
            }
        }
    }
    for (title, counts) in [("INNER", inner), ("MASKS", masks), ("SYNC LEVEL", sync_level), ("SYNC HEIGHT", sync_height), ("FIRST", first), ("VARIANTS", variants), ("PNP", pnp_of), ("FLAT", flat_with), ("BARE", bare)] {
        let mut all: Vec<_> = counts.into_iter().collect();
        all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        println!("## {title} ({} kinds)", all.len());
        all.iter().take(40).for_each(|(k, n)| println!("{n:6} {k}"));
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
