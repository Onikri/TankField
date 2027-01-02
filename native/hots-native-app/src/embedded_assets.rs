use hots_game_data::StormMapStorage;
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct EmbeddedStormMapEntry {
    slug: &'static str,
    file_name: &'static str,
    offset: usize,
    len: usize,
}

#[derive(Clone, Copy)]
struct EmbeddedPortraitEntry {
    name: &'static str,
    offset: usize,
    len: usize,
}

#[derive(Clone, Copy)]
struct EmbeddedAbilityIconEntry {
    name: &'static str,
    offset: usize,
    len: usize,
}

static STORMMAP_BLOB: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/tank_field_embedded_stormmaps.bin"
));
static PORTRAIT_BLOB: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/tank_field_embedded_portraits.bin"
));
static ABILITY_ICON_BLOB: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/tank_field_embedded_ability_icons.bin"
));
static ANDROID_ASSET_PACK: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/tank_field_android_assets.pack"));

include!(concat!(env!("OUT_DIR"), "/tank_field_embedded_assets.rs"));

fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

pub(crate) fn stormmap_count() -> usize {
    EMBEDDED_STORMMAPS.len()
}

pub(crate) fn stormmap_slugs() -> Vec<&'static str> {
    EMBEDDED_STORMMAPS.iter().map(|entry| entry.slug).collect()
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn materialize_stormmap(entry: &EmbeddedStormMapEntry, bytes: &[u8]) -> Result<PathBuf, String> {
    let root = crate::portable_state_root().join("embedded-stormmaps");
    std::fs::create_dir_all(&root)
        .map_err(|error| format!("create {}: {error}", root.display()))?;

    let hash = fnv1a64(bytes);
    let path = root.join(format!("{}-{hash:016x}.stormmap", entry.slug));

    let already_valid = std::fs::metadata(&path)
        .map(|metadata| metadata.is_file() && metadata.len() == bytes.len() as u64)
        .unwrap_or(false);
    if already_valid {
        return Ok(path);
    }

    let temp = root.join(format!(
        ".{}-{hash:016x}-{}.tmp",
        entry.slug,
        std::process::id()
    ));
    std::fs::write(&temp, bytes).map_err(|error| format!("write {}: {error}", temp.display()))?;

    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&temp, &path)
        .map_err(|error| format!("rename {} -> {}: {error}", temp.display(), path.display()))?;
    Ok(path)
}

pub(crate) fn open_stormmap(slug: &str) -> Result<Option<(StormMapStorage, PathBuf)>, String> {
    let wanted = normalize(slug);
    let Some(entry) = EMBEDDED_STORMMAPS
        .iter()
        .find(|entry| entry.slug == wanted.as_str())
    else {
        return Ok(None);
    };
    let end = entry
        .offset
        .checked_add(entry.len)
        .ok_or_else(|| "embedded StormMap range overflow".to_owned())?;
    let bytes = STORMMAP_BLOB
        .get(entry.offset..end)
        .ok_or_else(|| format!("embedded StormMap {} is out of range", entry.file_name))?;

    let materialized_path = materialize_stormmap(entry, bytes)?;
    let storage = StormMapStorage::open(&materialized_path)
        .map_err(|error| format!("embedded {}: {error}", entry.file_name))?;
    Ok(Some((storage, materialized_path)))
}

pub(crate) fn hero_portrait_bytes(name: &str) -> Option<&'static [u8]> {
    let wanted = normalize(name);
    let entry = EMBEDDED_PORTRAITS
        .iter()
        .find(|entry| normalize(entry.name) == wanted)?;
    let end = entry.offset.checked_add(entry.len)?;
    PORTRAIT_BLOB.get(entry.offset..end)
}

pub(crate) fn ability_icon_bytes(name: &str) -> Option<&'static [u8]> {
    let wanted = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let entry = EMBEDDED_ABILITY_ICONS
        .iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(wanted))?;
    let end = entry.offset.checked_add(entry.len)?;
    ABILITY_ICON_BLOB.get(entry.offset..end)
}

pub(crate) fn android_asset_pack_bytes() -> &'static [u8] {
    ANDROID_ASSET_PACK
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
