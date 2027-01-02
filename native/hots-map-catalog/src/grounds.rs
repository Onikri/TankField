//! The textures the installed game has for the ground (`CTerrainTex`): what the map editor paints with. Only those of the packages every map has.
use hots_formats::{dds, stormmap::parse_catalog};
use hots_game_data::{AssetStorage, CascAssetStorage, BASE_MODS};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// In the game's data.
    pub name: String,
    pub label: String,
    pub theme: String,
    /// What it is made of, as the game has it for the sound of steps.
    pub stuff: &'static str,
    pub picture: String,
    /// The game's data has no entry for it, only the files: a map that uses it needs one of its own (`repaint`).
    pub is_bare: bool,
}

/// By the name of the texture without its number. The names of the worlds are the makers' own.
const WORLDS: [(&str, &str); 23] = [
    ("heavenandhell2", "Небеса и Преисподняя 2"), ("heavenandhell", "Небеса и Преисподняя"), ("winterravencourt", "Вороний двор зимой"), ("ravencourt", "Вороний двор"),
    ("winterdocks", "Доки зимой"), ("docks", "Доки"), ("castleworld", "Замок"), ("cyberworld", "Кибермир"), ("iceworld", "Ледяной мир"), ("twilight", "Сумерки"),
    ("desertworld", "Пустыня"), ("egypt", "Египет"), ("transylvania", "Трансильвания"), ("snowworld", "Снежный мир"), ("ashenvale", "Ясеневый лес"),
    ("luxcrypt", "Гробницы Люксории"), ("alterac", "Альтерак"), ("braxis", "Браксис"), ("ds19", "Драконий край"), ("hanamura", "Ханамура"), ("stitcheswars", "Войны Стежка"),
    ("volskaya", "Вольская"), ("zion", "Зион"),
];
/// The physics materials the 152 textures of build 98785 name; one without a name has the default, `Dirt`.
const STUFFS: [(&str, &str); 8] =
    [("Dirt", "Земля"), ("Rock", "Камень"), ("Grass", "Трава"), ("Sand", "Песок"), ("Ice", "Лёд"), ("Wood", "Дерево"), ("MetalLight", "Металл"), ("MetalHeavy", "Металл")];
pub const OTHER: &str = "Другое";

fn world(name: &str) -> &'static str {
    let name = name.to_ascii_lowercase();
    WORLDS.iter().find(|(key, _)| name.contains(key)).map_or(OTHER, |(_, world)| world)
}
fn label(name: &str, theme: &str) -> String {
    let number: String = name.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    match number.trim_start_matches('0') {
        "" => format!("{theme} · {}", name.rsplit('_').next().unwrap_or(name)),
        number => format!("{theme} · {number}"),
    }
}

pub fn read(storage: &mut CascAssetStorage) -> Result<Vec<Ground>, String> {
    storage.set_virtual_mounts(BASE_MODS.iter().map(|package| format!("{package}/base.stormassets")));
    let mut all: BTreeMap<String, Ground> = BTreeMap::new();
    for package in BASE_MODS {
        let path = format!("{package}/base.stormdata/gamedata/terraintexdata.xml");
        if storage.resolve_virtual(&path).is_none() {
            continue;
        }
        let blob = storage.open_virtual(&path).map_err(|why| format!("{path}: {why}"))?;
        for record in parse_catalog(&blob).map_err(|why| format!("{path}: {why}"))?.iter().filter(|record| record.class.as_ref() == "CTerrainTex" && !record.id.is_empty()) {
            let field = |name: &str| record.fields.iter().rev().find(|field| field.0.as_ref() == name).map(|field| field.1.to_string());
            let Some(picture) = field("Texture") else { continue };
            if storage.resolve_virtual(&picture.replace('\\', "/").to_ascii_lowercase()).is_none() {
                continue; // named and not in the installation
            }
            let (name, stuff) = (record.id.to_string(), field("PhysicsMaterial"));
            let theme = world(&name);
            let stuff = STUFFS.iter().find(|(key, _)| Some(*key) == stuff.as_deref()).map_or(if stuff.is_none() { "Земля" } else { OTHER }, |(_, stuff)| stuff);
            all.insert(name.to_ascii_lowercase(), Ground { label: label(&name, theme), theme: theme.to_owned(), stuff, picture, is_bare: false, name });
        }
    }
    // the others lie there as pairs of files, a picture and its bumps: the maps that use them bring the entries themselves (Snow Brawl, Dragon Shire)
    let has: BTreeSet<String> = all.values().map(|ground| ground.picture.replace('\\', "/").to_ascii_lowercase()).collect();
    for package in BASE_MODS {
        let folder = format!("{package}/base.stormassets/");
        let files: BTreeSet<&str> = storage.catalog().find_prefix(&format!("{folder}assets/textures/storm_")).map(|entry| &entry.path.as_str()[folder.len()..]).collect();
        for bumps in &files {
            let Some(front) = bumps.strip_suffix("normal.dds") else { continue };
            let picture = format!("{front}.dds");
            let name = front.rsplit('/').next().unwrap_or(front);
            let is_numbered = name.rsplit_once('_').is_some_and(|(world, number)| !world["storm".len()..].contains("doodad") && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()));
            if is_numbered && files.contains(picture.as_str()) && !has.contains(&picture) {
                let theme = world(name);
                all.entry(name.to_owned()).or_insert_with(|| Ground { name: name.to_owned(), label: label(name, theme), theme: theme.to_owned(), stuff: OTHER, picture: picture.replace('/', "\\"), is_bare: true });
            }
        }
    }
    Ok(all.into_values().collect())
}

/// The picture as it lies on the ground, `side` pixels wide and high, in the color the file has.
pub fn picture(storage: &CascAssetStorage, path: &str, side: usize) -> Result<Vec<[u8; 3]>, String> {
    let blob = storage.open_virtual(&path.replace('\\', "/").to_ascii_lowercase()).map_err(|why| format!("{path}: {why}"))?;
    let whole = dds::decode_rgba8(&blob).map_err(|why| format!("{path}: {why}"))?;
    // the smallest of the file's own steps that is not smaller than what is asked for
    let (mut wide, mut high, mut pixels) = (whole.width as usize, whole.height as usize, &whole.rgba8);
    for level in &whole.mipmaps {
        if wide / 2 < side || high / 2 < side {
            break;
        }
        (wide, high, pixels) = (wide / 2, high / 2, level);
    }
    let at = |x: usize, y: usize| {
        let from = (y * high / side * wide + x * wide / side) * 4;
        [pixels[from], pixels[from + 1], pixels[from + 2]]
    };
    Ok((0..side * side).map(|k| at(k % side, k / side)).collect())
}

/// A set of the ground's textures (`CTerrain`): what a map of one's own is covered with, and the light it stands in.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    /// In the game's data.
    pub name: String,
    pub label: String,
    /// Its eight textures, by their names; what each is made of and the file of its picture.
    pub textures: [String; 8],
    pub stuffs: [&'static str; 8],
    pub pictures: [String; 8],
    pub light: String,
}
/// By the set's name, in the order they are shown in: the sets of the game's own battlegrounds first.
const SETS: [(&str, &str); 14] = [
    ("StormKingsCrestGardens", "Королевский гребень"), ("StormKingsCrestRavenCourt", "Вороний двор"), ("StormKingsCrestDocks", "Доки"), ("StormEgyptWorld", "Люксория"),
    ("StormLuxoriaCrypts", "Гробницы Люксории"), ("StormKingsCrestWinterRavenCourt", "Вороний двор зимой"), ("StormKingsCrestWinterDocks", "Доки зимой"), ("StormSnowWorld", "Снежный мир"),
    ("StormIceWorld", "Ледяной мир"), ("StormAshenvale", "Ясеневый лес"), ("StormTransylvaniaWorld", "Трансильвания"), ("StormTwilightWorld", "Сумерки"), ("StormDesertWorld", "Пустыня"),
    ("StormCyberWorld", "Кибермир"),
];
/// Those of them whose textures are all in the installation.
pub fn sets(storage: &mut CascAssetStorage) -> Result<Vec<Set>, String> {
    let grounds = read(storage)?;
    let mut all: BTreeMap<String, Set> = BTreeMap::new();
    for package in BASE_MODS {
        let path = format!("{package}/base.stormdata/gamedata/terraindata.xml");
        if storage.resolve_virtual(&path).is_none() {
            continue;
        }
        let blob = storage.open_virtual(&path).map_err(|why| format!("{path}: {why}"))?;
        for record in parse_catalog(&blob).map_err(|why| format!("{path}: {why}"))?.iter().filter(|record| record.class.as_ref() == "CTerrain" && !record.id.is_empty()) {
            let own: Vec<&Ground> = record.fields.iter().filter(|field| field.0.starts_with("BlendTextures")).filter_map(|field| grounds.iter().find(|ground| !ground.is_bare && ground.name.eq_ignore_ascii_case(&field.1))).collect();
            let Ok(own) = <[&Ground; 8]>::try_from(own) else { continue };
            let light = record.fields.iter().rev().find(|field| field.0.as_ref() == "Lighting").map(|field| field.1.to_string()).unwrap_or_default();
            let Some((_, label)) = SETS.iter().find(|(name, _)| name.eq_ignore_ascii_case(&record.id)) else { continue };
            let set = Set { name: record.id.to_string(), label: (*label).to_owned(), textures: own.map(|ground| ground.name.clone()), stuffs: own.map(|ground| ground.stuff), pictures: own.map(|ground| ground.picture.clone()), light };
            all.insert(set.name.to_ascii_lowercase(), set);
        }
    }
    Ok(SETS.iter().filter_map(|(name, _)| all.remove(&name.to_ascii_lowercase())).collect())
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
