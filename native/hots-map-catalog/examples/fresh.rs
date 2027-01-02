//! New maps from above, without the engine: `fresh CASC_CACHE SHEET.png [FIRST_SEED]`
use hots_map_catalog::grounds;
use hots_map_project::*;
use std::collections::HashMap;

fn main() -> Result<(), String> {
    let all: Vec<_> = std::env::args().skip(1).collect();
    let first: u32 = all.get(2).and_then(|seed| seed.parse().ok()).unwrap_or(1);
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let mut storage = hots_map_catalog::open(&game, std::path::Path::new(&all[0]))?;
    let sets = grounds::sets(&mut storage)?;
    let mut tones = HashMap::new();
    for set in &sets {
        for (name, picture) in set.textures.iter().zip(&set.pictures) {
            let pixels = grounds::picture(&storage, picture, 16)?;
            let sum = pixels.iter().fold([0u32; 3], |sum, pixel| std::array::from_fn(|k| sum[k] + u32::from(pixel[k])));
            // the data's textures are dark: the game's lamps are several times brighter than white
            tones.insert(name.clone(), sum.map(|c| (c as f32 / 256.0 * 1.7).min(255.0) as u8));
        }
    }
    const WIDE: usize = 620;
    let mut sheet = image::RgbImage::new(WIDE as u32 * 3, 480 * 4);
    let f = Fixed::of;
    for k in 0..12u32 {
        let base = Wanted { seed: first + k, size: SIZES[(k as usize / 3 + 1) % 3].1, ..Wanted::default() }.with_family(FAMILIES[k as usize % 6].key);
        let wanted = match k % 4 {
            0 => Wanted { lanes: 2, towns: true, ..base },
            1 => Wanted { lanes: 3, is_river: true, camps: 6, towns: true, villages: 1, ..base },
            2 => Wanted { lanes: 1, camps: 2, symmetry: Symmetry::LeftRight, villages: 1, ..base },
            _ => Wanted { lanes: 3, camps: 8, forests: f(0.3), mountains: f(0.4), swamps: f(0.2), ..base },
        };
        let begun = std::time::Instant::now();
        let mut project = fresh(&wanted, &Kinds::default());
        let set = sets.iter().find(|set| set.name == Family::of(wanted.family).set).ok_or("no set")?;
        landscape(&mut project, &Wanted { make: Make::ALL[k as usize % 5], ..wanted.clone() }, &set.textures);
        let made = begun.elapsed();
        let picture = view(&mut project, &Kinds::default(), &set.textures, &|name| tones.get(name).copied().unwrap_or([255, 0, 255]), WIDE).ok_or("not its own")?;
        println!("{k} {} {:?}: made {made:?}, all {:?}, areas {}, things {}, picture {:?}", wanted.family, wanted.size, begun.elapsed(), project.areas().count(), picture.things, picture.size);
        for (n, pixel) in picture.pixels.iter().enumerate() {
            let (x, y) = ((n % WIDE) as u32 + k % 3 * WIDE as u32, (n / WIDE) as u32 + k / 3 * 480);
            if n / WIDE < 480 && x < sheet.width() && y < sheet.height() { sheet.put_pixel(x, y, image::Rgb(*pixel)); }
        }
    }
    sheet.save(&all[1]).map_err(|why| why.to_string())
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
