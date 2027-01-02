//! Decorations with all their models, a row for each: `variants STATE_FOLDER CASC_CACHE SHEET.png NAME…`. The names' beginnings may be left out.
use hots_map_catalog::{load, preview::Studio};
use image::{Rgba, RgbaImage};

fn main() -> Result<(), String> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let [state, cache, sheet, names @ ..] = &all[..] else { return Err("STATE CASC_CACHE SHEET.png NAME…".into()) };
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let catalog = load(&game, state.as_ref(), cache.as_ref())?;
    let mut studio = Studio::new(&game, cache.as_ref())?;
    const SIDE: u32 = 120;
    const ROW: usize = 16;
    let mut out = RgbaImage::from_pixel(SIDE * ROW as u32, SIDE * names.len() as u32, Rgba([38, 40, 46, 255]));
    for (row, name) in names.iter().enumerate() {
        let is_it = |full: &str| [name.clone(), format!("Storm_Doodad_{name}"), format!("Storm_Doodad_KingsCrest_{name}")].iter().any(|one| one.eq_ignore_ascii_case(full));
        let Some(entry) = catalog.entries.iter().find(|entry| is_it(&entry.name)) else { println!("{row} {name}: none"); continue };
        let size = |k: usize| entry.variants.get(k).and_then(|variant| variant.size()).map_or(String::new(), |[x, y, z]| format!("{x:.1}x{y:.1}x{z:.1}"));
        println!("{row} {} | {} | {} | {}", entry.name, entry.label, entry.variants.len(), (0..entry.variants.len().min(ROW)).map(|k| format!("{}={}", entry.variants[k].number, size(k))).collect::<Vec<_>>().join(" "));
        for (k, variant) in entry.variants.iter().take(ROW).enumerate() {
            match studio.render(&variant.path, 0.79, SIDE) {
                Ok(pixels) => image::imageops::overlay(&mut out, &pixels, i64::from(k as u32 * SIDE), i64::from(row as u32 * SIDE)),
                Err(why) => println!("   {k}: {why}"),
            }
        }
    }
    out.save(sheet).map_err(|why| why.to_string())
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
