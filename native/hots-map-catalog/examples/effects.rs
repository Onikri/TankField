//! What the effects of the catalogue are made of and how they look: `effects STATE [CACHE] [SHEET.png]`.
use engine_assets::EffectAsset;
fn main() -> Result<(), String> {
    let game = hots_game_data::discover_installation().map_err(|e| e.to_string())?;
    let state = std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("state directory")?);
    let cache = std::env::args_os().nth(2).map_or_else(|| state.join("cache/casc-index"), std::path::PathBuf::from);
    let catalog = hots_map_catalog::load(&game, &state, &cache)?;
    let storage = hots_map_catalog::open(&game, &cache)?;
    let mut studio = hots_map_catalog::preview::Studio::new(&game, &cache)?;
    const SIDE: u32 = 200;
    let mut sheet = image::RgbaImage::new(SIDE * 9, SIDE * 3 * 2);
    let mut place = 0;
    for entry in catalog.entries.iter().filter(|e| e.section == hots_map_catalog::EFFECTS) {
        for v in &entry.variants {
            println!("== {} {} | {} | r {:?} | {}", entry.name, v.number, entry.label, v.radius, v.path);
            let begun = std::time::Instant::now();
            for (row, seconds) in [0.0, 1.5].into_iter().enumerate() {
                match studio.effect(&v.path, seconds, SIDE) {
                    Ok(pixels) => image::imageops::replace(&mut sheet, &pixels, (place % 9 * SIDE).into(), ((place / 9 * 2 + row as u32) * SIDE).into()),
                    Err(why) => println!("  FAILED {why}"),
                }
            }
            println!("  place {place} {:?}", begun.elapsed());
            place += u32::from(!entry.name.contains("LightOmni") || entry.name == "LightOmniRed");
            let blob = storage.open_virtual(&v.path).map_err(|e| e.to_string())?;
            let doc = hots_formats::M3Document::parse(blob).map_err(|e| e.to_string())?;
            let m = hots_import::ModelImporter::import(&doc).map_err(|e| e.to_string())?;
            let tris: usize = m.asset.meshes.iter().filter_map(|h| m.meshes.get(h)).map(|x| x.indices.len() / 3).sum();
            let names: Vec<_> = m.asset.animations.iter().filter_map(|h| m.animations.get(h)).map(|a| format!("{} {:.1}", a.name, a.duration_seconds)).collect();
            println!("  tris {tris} clips {}", names.join(", "));
            for e in m.asset.effects.iter().filter_map(|h| m.effects.get(h)) {
                match e.as_ref() {
                    EffectAsset::Particle(p) => {
                        let mat = m.materials.get(&p.material);
                        println!("  par colors {:?} flags {:x} drag {}", p.colors.map(|c| c.to_array()), p.flags, p.drag);
                        println!("  par {} rate {} count {} init {} life {:?} speed {:?} area {} {:?} r{} size {:?} type {} atlas {}x{} world {} blend {:?} fam {:?} layers {}", p.source_index, p.emission_rate, p.emission_count, p.simulate_init, p.lifespan, p.speed, p.area_type, p.area_size.to_array(), p.area_radius, p.sizes[0].to_array(), p.particle_type, p.atlas_columns, p.atlas_rows, p.world_space, mat.as_ref().map(|m| m.blend_mode), mat.as_ref().map(|m| (m.source_family, m.graph_data.len())), mat.map_or(String::new(), |m| m.layers.iter().map(|l| format!("{:?}:{}", l.semantic, l.logical_path.rsplit('/').next().unwrap_or(""))).collect::<Vec<_>>().join(" ")));
                    }
                    EffectAsset::Light(l) => println!("  light {l:?}"),
                    EffectAsset::Ribbon(r) => println!("  ribbon {} active {}", r.source_index, r.active),
                }
            }
        }
    }
    let path = std::env::args_os().nth(3).map_or_else(|| state.join("effects.png"), std::path::PathBuf::from);
    sheet.save(path).map_err(|e| e.to_string())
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
