//! How water looks in the installed game (`CWater`): what the map editor's rivers are made of.
use hots_formats::stormmap::parse_catalog;
use hots_game_data::{AssetStorage, CascAssetStorage, BASE_MODS};

#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    /// In the game's data.
    pub name: String,
    pub label: String,
    pub color: [f32; 3],
    /// Where the game's own maps have it, in cells.
    pub height: f32,
}
/// The names are the makers' own: the worlds they were made for.
const NAMES: [(&str, &str); 8] = [
    ("KingsCrest", "Королевский Гребень"), ("KingsCrestRavenCourt", "Вороний двор"), ("KingsCrestGardens", "Сады"), ("KingsCrestDocks", "Доки"),
    ("AshenvaleAshenvale", "Ясеневый лес"), ("AshenvaleWarsongLumberCamp", "Лагерь лесорубов"), ("AshenvaleFelwood", "Осквернённый лес"), ("LavaTest", "Лава"),
];

/// Lava is drawn by a model (`LavaModel`): whether the game has its file. The one of 98858 has an entry of lava, `LavaTest`, but not the model.
fn has_model(storage: &CascAssetStorage, model: &str) -> Result<bool, String> {
    for package in BASE_MODS.iter().rev() {
        let path = format!("{package}/base.stormdata/gamedata/modeldata.xml");
        if storage.resolve_virtual(&path).is_none() {
            continue;
        }
        let blob = storage.open_virtual(&path).map_err(|why| format!("{path}: {why}"))?;
        let records = parse_catalog(&blob).map_err(|why| format!("{path}: {why}"))?;
        let file = records.iter().filter(|record| record.id.as_ref() == model).find_map(|record| record.fields.iter().rev().find(|field| field.0.as_ref() == "Model").map(|field| field.1.replace('\\', "/")));
        if let Some(file) = file {
            return Ok(storage.resolve_virtual(&file).is_some());
        }
    }
    Ok(false)
}

/// Those that can be drawn.
pub fn read(storage: &mut CascAssetStorage) -> Result<Vec<Water>, String> {
    storage.set_virtual_mounts(BASE_MODS.iter().map(|package| format!("{package}/base.stormassets")));
    let mut all: Vec<Water> = Vec::new();
    // a field that an entry leaves out is the default one's
    let mut plain = ([0.1, 0.35, 0.5], 9.0, String::new());
    for package in BASE_MODS {
        let path = format!("{package}/base.stormdata/gamedata/waterdata.xml");
        if storage.resolve_virtual(&path).is_none() {
            continue;
        }
        let blob = storage.open_virtual(&path).map_err(|why| format!("{path}: {why}"))?;
        for record in parse_catalog(&blob).map_err(|why| format!("{path}: {why}"))?.iter().filter(|record| record.class.as_ref() == "CWater") {
            let field = |name: &str| record.fields.iter().rev().find(|field| field.0.as_ref() == name).map(|field| field.1.to_string());
            let color = field("State.Color").and_then(|color| <[f32; 3]>::try_from(color.split(',').take(3).filter_map(|part| part.trim().parse().ok()).collect::<Vec<f32>>()).ok()).unwrap_or(plain.0);
            let height = field("State.Height").and_then(|height| height.trim().parse().ok()).unwrap_or(plain.1);
            let model = field("LavaModel").unwrap_or_else(|| plain.2.clone());
            let name = record.id.to_string();
            if name.starts_with("__default__") {
                plain = (color, height, model);
            } else if name != "Default" && (field("IsLava").as_deref() != Some("1") || has_model(storage, &model)?) {
                let label = NAMES.iter().find(|one| one.0 == name).map_or(name.as_str(), |one| one.1).to_owned();
                all.push(Water { name, label, color, height });
            }
        }
    }
    Ok(all)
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
