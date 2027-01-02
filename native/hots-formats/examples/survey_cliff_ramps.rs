//! How the game's maps keep the slopes through their cliffs: the `cliffDoodad`s and all the other files say of the cells around one.
//! survey_cliff_ramps FOLDER [MAP N]: the list of them all, or everything about the Nth of a map.
use hots_game_data::StormMapStorage;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let mut files: Vec<_> = std::fs::read_dir(args.get(1).ok_or("a folder")?)?.filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stormmap"))).collect();
    files.sort();
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("tf-98785") || name.contains("own-") || name.contains("tank-") || args.get(2).is_some_and(|map| !name.contains(map.as_str())) { continue }
        let Ok(map) = StormMapStorage::open(&path) else { continue };
        let Ok(xml) = map.read_member("t3Terrain.xml") else { continue };
        let text = String::from_utf8_lossy(xml.bytes()).into_owned();
        let all: Vec<&str> = text.split("<cliffDoodad ").skip(1).map(|one| one.split("</cliffDoodadList").next().unwrap().trim()).collect();
        if all.is_empty() { continue }
        let Some(n) = args.get(3).and_then(|n| n.parse::<usize>().ok()) else { println!("== {name}"); all.iter().for_each(|one| println!("  {one}")); continue };
        let one = all[n];
        println!("== {name}: {one}");
        let k = |key: &str| one.split_once(&format!("{key}=\"")).and_then(|t| t.1.split('"').next()).unwrap_or("").to_owned();
        let at: Vec<f32> = k("position").split([',', ' ']).filter_map(|w| w.parse().ok()).collect();
        let [x0, y0] = [args.get(4), args.get(5)].map(|w| w.and_then(|w| w.parse::<i32>().ok()));
        let (x0, y0) = (x0.unwrap_or(at.first().map_or(0, |x| *x as i32)), y0.unwrap_or(at.get(1).map_or(0, |y| *y as i32)));
        let half = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let of = |key: &str| -> f32 { text.split_once(&format!("{key}=\"")).and_then(|t| t.1.split('"').next()?.parse().ok()).unwrap_or(0.0) };
        let (bias, scale) = (of("quantizeBias"), of("quantizeScale"));
        let read = |name: &str| map.read_member(name).map(|blob| blob.bytes().to_vec()).unwrap_or_default();
        let (heights, sync, levels, flags, pnp) = (read("t3HeightMap"), read("t3SyncHeightMap"), read("t3SyncCliffLevel"), read("t3CellFlags"), read("CellAttribute_Pnp"));
        let word = |at: usize| u32::from_le_bytes(heights[at..at + 4].try_into().unwrap()) as i32;
        let (w, h) = (word(8), word(12));
        let show = |title: &str, step: usize, more: i32, tell: &dyn Fn(i32, i32) -> String| {
            println!("-- {title}, x from {}, y down from {}", x0 - 12, y0 + 12);
            for y in (y0 - 12..=y0 + 12).rev().step_by(step) {
                println!("{y:4} {}", (x0 - 12..=x0 + 12).step_by(step).map(|x| if x >= 0 && y >= 0 && x < w - more && y < h - more { tell(x, y) } else { "?".into() }).collect::<Vec<_>>().join(" "));
            }
        };
        let corner = |x: i32, y: i32| (32 + (y * w + x) * 6) as usize;
        show("level", 1, 0, &|x, y| heights[corner(x, y) + 4].to_string());
        show("byte 5", 1, 0, &|x, y| heights[corner(x, y) + 5].to_string());
        show("first height", 1, 0, &|x, y| format!("{:5.2}", f32::from(half(&heights, corner(x, y))) * scale - bias));
        show("cliff height", 1, 0, &|x, y| format!("{:5.2}", f32::from(half(&heights, corner(x, y) + 2)) * scale - bias));
        show("sync height", 1, 0, &|x, y| format!("{:5.2}", f32::from(half(&sync, (64 + (y * w + x) * 4) as usize) as i16) / 256.0));
        show("sync level", 1, 1, &|x, y| format!("{:3}", half(&levels, (32 + (y * (w - 1) + x) * 2) as usize)));
        show("cell flags", 1, 1, &|x, y| flags[flags.len() - ((w - 1) * (h - 1)) as usize + (y * (w - 1) + x) as usize].to_string());
        show("pnp", 1, 1, &|x, y| pnp.get(pnp.len().wrapping_sub(((w - 1) * (h - 1)) as usize) + (y * (w - 1) + x) as usize).map_or("?".into(), |b| b.to_string()));
        let wide = (w - 1) / 2;
        for j in ((y0 - 12) / 2..=(y0 + 12) / 2).rev() {
            println!("{:4} {}", j * 2, ((x0 - 12) / 2..=(x0 + 12) / 2).map(|i| text.split_once(&format!("<cc i=\"{}\"", j * wide + i)).map_or(".".into(), |t| t.1.split("/>").next().unwrap().trim().replace("\"", "").replace("cid=", "c").replace("cvar=", "v").replace("f=", "f").replace(' ', ""))).map(|t| format!("{t:>8}")).collect::<String>());
        }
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
