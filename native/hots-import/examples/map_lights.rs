//! The light every StormMap gives a match, resolved from the installed game and the map file.
//!
//!   docs\handover\cargo.cmd run --release -p hots-import --example map_lights -- <casc-cache> <map.stormmap>...
//!
//! One tab-separated line per map: file, tileset, mods (first loaded first), then `name=value` fields.

use hots_formats::stormmap::{parse_catalog, parse_catalog_includes, CatalogRecord, TerrainDocument};
use hots_formats::tga::decode_tga;
use hots_game_data::{
    discover_installation, map_mod_order, AssetPath, AssetStorage, CascAssetStorage, StormMapStorage, BASE_MODS,
};
use hots_import::CatalogResolver;
use std::{collections::HashMap, error::Error, sync::Arc};

/// Records of the catalogs below one mod root, in load order: the files right under `gamedata/`, then the includes.
fn mod_records(casc: &CascAssetStorage, package: &str) -> Vec<Arc<[CatalogRecord]>> {
    let root = format!("{package}/base.stormdata/");
    let direct = format!("{root}gamedata/");
    let mut paths = casc
        .catalog()
        .find_prefix(&direct)
        .map(|entry| entry.path.as_str().to_owned())
        .filter(|path| path.ends_with(".xml") && !path[direct.len()..].contains('/'))
        .collect::<Vec<_>>();
    paths.sort();
    let open = |path: &str| AssetPath::new(path).ok().and_then(|path| casc.open(&path).ok());
    if let Some(includes) = open(&format!("{root}gamedata.xml")).and_then(|blob| parse_catalog_includes(&blob).ok()) {
        for include in includes.iter() {
            let path = format!("{root}{}", include.replace('\\', "/")).to_ascii_lowercase();
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
        .iter()
        .filter_map(|path| open(path))
        .filter(|blob| {
            let holds = |needle: &[u8]| blob.bytes().windows(needle.len()).any(|bytes| bytes == needle);
            holds(b"<CLight ") || holds(b"<CTerrain ") || holds(b"<SLightInfo")
        })
        .filter_map(|blob| parse_catalog(&blob).ok())
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let cache = args.next().ok_or("usage: map_lights <casc-cache> <map.stormmap>...")?;
    let install = discover_installation()?;
    let casc = CascAssetStorage::open(install.root(), &install.build().build_key, cache)?;
    let mut mods = HashMap::new();
    for file in args {
        let map = StormMapStorage::open(&file)?;
        let mut order = BASE_MODS.map(str::to_owned).to_vec();
        for package in map_mod_order(&casc, &map)? {
            if !order.contains(&package) {
                order.push(package);
            }
        }
        let mut resolver = CatalogResolver::default();
        for package in &order {
            let records = mods.entry(package.clone()).or_insert_with(|| mod_records(&casc, package));
            records.iter().for_each(|records| resolver.push(records));
        }
        for member in ["TerrainData.xml", "LightData.xml"] {
            if let Ok(blob) = map.read_member(&format!("Base.StormData/GameData/{member}")) {
                resolver.push(&parse_catalog(&blob)?);
            }
        }
        let terrain = TerrainDocument::parse(&map.read_member("t3Terrain.xml")?, &map.read_member("t3HeightMap")?)?;
        let tile_set = &terrain.tile_set;
        let light = resolver.terrain_lighting_parameters(tile_set);
        let regions = match map.read_member("LightingMap.tga") {
            Ok(blob) if !blob.is_empty() => decode_tga(&blob).map(|image| Some((image.width, image.height)))?,
            _ => None,
        };
        println!(
            "{file}\t{tile_set}\t{}\tamb={:?}\tenv={:?}\tcolors={:?}\tmult={:?}\tspec={:?}\tdir={:?}\top={}\texposure={:?}\tbloom={:?}\twhite={:?}\tterrain_spec={:?}\tterrain_diffuse={:?}\tterrain_specular={:?}\tpenumbra={:?}\tcells={:?}\toffset={:?}\tscale={:?}\tregions={regions:?}\tsetups={:?}",
            order.join(","),
            light.ambient_color,
            light.ambient_environment_multiplier,
            light.directional_colors,
            light.directional_multipliers,
            light.key_specular_color,
            light.directional_directions,
            light.hdr_operator,
            light.hdr_exposure,
            light.hdr_bloom_threshold,
            light.hdr_white_point,
            light.terrain_specular_exp,
            light.terrain_hdr_diffuse,
            light.terrain_hdr_specular,
            light.shadow_penumbra_size,
            (terrain.width - 1, terrain.height - 1),
            terrain.offset,
            terrain.scale,
            light.light_setups,
        );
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
