use hots_map_catalog::{load, preview::Studio};
use image::{Rgba, RgbaImage};

fn main() -> Result<(), String> {
    let game = hots_game_data::discover_installation().map_err(|e| e.to_string())?;
    let state = std::env::args_os().nth(1).ok_or("state directory")?;
    let state = std::path::Path::new(&state);
    let cache = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| state.join("cache/casc-index"));
    let catalog = load(&game, state, &cache)?;
    let mut studio = Studio::new(&game, &cache)?;
    let mut sheet = RgbaImage::from_pixel(1200, 800, Rgba([38, 40, 46, 255]));
    let sample = std::env::args().skip(3).collect::<Vec<_>>();
    let mut failed = Vec::new();
    for (i, query) in sample.iter().take(24).enumerate() {
        // a model by its own path, whatever the catalogue thinks of it
        if query.ends_with(".m3") {
            match studio.render(query, 0.79, 200) {
                Ok(pixels) => image::imageops::overlay(&mut sheet, &pixels, (i % 6 * 200) as i64, (i / 6 * 200) as i64),
                Err(why) => failed.push(format!("{query} {why}")),
            }
            continue;
        }
        let (name, variant) = query.split_once(':').unwrap_or((query, "0"));
        let Some(entry) = catalog
            .entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name))
        else {
            failed.push(format!("{query} missing"));
            continue;
        };
        let Some(model) = entry.variants.get(variant.parse::<usize>().unwrap_or(0)) else {
            failed.push(format!("{query} missing variation"));
            continue;
        };
        match studio.render(&model.path, 0.79, 200) {
            Ok(pixels) => {
                println!("{i} {query} {}", model.path);
                image::imageops::overlay(
                    &mut sheet,
                    &pixels,
                    (i % 6 * 200) as i64,
                    (i / 6 * 200) as i64,
                );
            }
            Err(why) => failed.push(format!("{query} {why}")),
        }
    }
    sheet
        .save(state.join("sheet.png"))
        .map_err(|why| why.to_string())?;
    for why in failed {
        println!("FAILED {why}");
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
