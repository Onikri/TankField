//! All the ground's textures on one sheet: `grounds STATE_FOLDER CASC_CACHE SHEET.png`
use hots_map_catalog::grounds;

fn main() -> Result<(), String> {
    let all: Vec<_> = std::env::args().skip(1).collect();
    let [cache, sheet] = &all[..] else { return Err("CASC_CACHE SHEET.png".into()) };
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let mut storage = hots_map_catalog::open(&game, std::path::Path::new(cache))?;
    let begun = std::time::Instant::now();
    let grounds = grounds::read(&mut storage)?;
    println!("{} textures, {:?}", grounds.len(), begun.elapsed());
    const SIDE: usize = 128;
    const ROW: usize = 16;
    let mut picture = image::RgbImage::new((SIDE * ROW) as u32, (SIDE * grounds.len().div_ceil(ROW)) as u32);
    let begun = std::time::Instant::now();
    for (k, ground) in grounds.iter().enumerate() {
        println!("{k:3} {} | {} | {}", ground.name, ground.label, ground.stuff);
        for (n, pixel) in grounds::picture(&storage, &ground.picture, SIDE)?.into_iter().enumerate() {
            picture.put_pixel((k % ROW * SIDE + n % SIDE) as u32, (k / ROW * SIDE + n / SIDE) as u32, image::Rgb(pixel));
        }
    }
    println!("{:?}", begun.elapsed());
    picture.save(sheet).map_err(|why| why.to_string())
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
