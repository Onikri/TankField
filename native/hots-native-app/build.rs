use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

const SUPPORTED_MAPS: &[(&str, &[&str])] = &[
    ("battlefieldofeternity", &["battlefieldofeternity"]),
    ("braxisholdout", &["braxisholdout"]),
    ("alteracpass", &["alteracpass"]),
    ("cursedhollow", &["cursedhollow"]),
    ("dragonshire", &["dragonshire"]),
    ("gardenofterror", &["gardenofterror", "hauntedwoods"]),
    ("tombofthespiderqueen", &["tombofthespiderqueen", "crypts"]),
    ("skytemple", &["skytemple", "controlpoints"]),
    ("hanamuratemple", &["hanamuratemple", "hanamura"]),
    ("volskayafoundry", &["volskayafoundry", "volskaya"]),
    ("warheadjunction", &["warheadjunction"]),
    ("blackheartsbay", &["blackheartsbay"]),
    ("infernalshrines", &["infernalshrines", "shrines"]),
];

fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn collect_stormmaps(root: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 6 || !root.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_stormmaps(&path, out, depth + 1);
            continue;
        }
        if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("stormmap"))
        {
            out.push(path);
        }
    }
}

fn map_source_candidates(manifest_dir: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for key in ["TANK_FIELD_EMBED_STORMMAP_DIR", "HOTS_STORMMAP_DIR"] {
        if let Some(value) = env::var_os(key).filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(value));
        }
    }

    candidates.extend([
        manifest_dir.join("../../hots_release_stormmaps"),
        manifest_dir.join("../../../hots_release_stormmaps"),
        manifest_dir.join("../hots_release_stormmaps"),
        manifest_dir.join("hots_release_stormmaps"),
    ]);

    let mut unique = Vec::<PathBuf>::new();
    for candidate in candidates {
        let canonical = candidate.canonicalize().unwrap_or(candidate);
        if !unique.iter().any(|existing| existing == &canonical) {
            unique.push(canonical);
        }
    }
    unique
}

fn portrait_source_candidates(manifest_dir: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(value) =
        env::var_os("TANK_FIELD_EMBED_PORTRAIT_DIR").filter(|value| !value.is_empty())
    {
        candidates.push(PathBuf::from(value));
    }
    candidates.extend([
        manifest_dir.join("../../site/lab/game-assets/draft-portraits"),
        manifest_dir.join("../../../site/lab/game-assets/draft-portraits"),
    ]);
    candidates
}

fn ability_icon_source_candidates(manifest_dir: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(value) =
        env::var_os("TANK_FIELD_EMBED_ABILITY_ICON_DIR").filter(|value| !value.is_empty())
    {
        candidates.push(PathBuf::from(value));
    }
    candidates.extend([
        manifest_dir.join(
            "../../site/lab/game-assets/tactical-map/replay-engine/heroes-97605/ability-icons",
        ),
        manifest_dir.join(
            "../../../site/lab/game-assets/tactical-map/replay-engine/heroes-97605/ability-icons",
        ),
        manifest_dir
            .join("../../site/lab/game-assets/tactical-map/replay-engine/talents-97039/icons"),
        manifest_dir
            .join("../../../site/lab/game-assets/tactical-map/replay-engine/talents-97039/icons"),
    ]);
    candidates
}

fn flat_files_with_extension(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(extension))
        })
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn env_enabled(name: &str) -> bool {
    env::var_os(name).is_some_and(|value| {
        !value.is_empty()
            && !matches!(
                value.to_string_lossy().to_ascii_lowercase().as_str(),
                "0" | "false" | "no"
            )
    })
}

fn main() -> io::Result<()> {
    for key in [
        "TANK_FIELD_PORTABLE_BUILD",
        "TANK_FIELD_EMBED_STORMMAP_DIR",
        "HOTS_STORMMAP_DIR",
        "TANK_FIELD_REQUIRE_EMBEDDED_STORMMAPS",
        "TANK_FIELD_EMBED_PORTRAIT_DIR",
        "TANK_FIELD_EMBED_ABILITY_ICON_DIR",
        "TANK_FIELD_ANDROID_ASSET_PACK",
        "TANK_FIELD_REQUIRE_ANDROID_ASSETS",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    // The engine's memory lies at the address the game had: the client itself must not be put there by the system, so it stands at a
    // fixed place, as the player does (decomp/scripts/port/shards.py).
    println!("cargo:rerun-if-env-changed=TANK_FIELD_ENGINE");
    if env::var_os("CARGO_FEATURE_ENGINE").is_some() && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        for argument in ["/DYNAMICBASE:NO", "/FIXED", "/BASE:0x140000000"] {
            println!("cargo:rustc-link-arg-bins={argument}");
        }
        if let Some(folder) = env::var_os("TANK_FIELD_ENGINE") {
            println!("cargo:rerun-if-changed={}", Path::new(&folder).join("libhots_play.rlib").display());
        }
    }

    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));

    // Keep ordinary debug/release behavior exactly as before 4.21.5. Only the
    // explicit portable builder embeds StormMaps into the PE image.
    let android_build = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    let portable_build = android_build
        || env_enabled("TANK_FIELD_PORTABLE_BUILD")
        || env_enabled("TANK_FIELD_REQUIRE_EMBEDDED_STORMMAPS");

    let mut discovered = Vec::<PathBuf>::new();
    let mut source_root = None::<PathBuf>;
    if portable_build {
        for candidate in map_source_candidates(&manifest_dir) {
            let mut local = Vec::new();
            collect_stormmaps(&candidate, &mut local, 0);
            if !local.is_empty() {
                local.sort();
                discovered = local;
                source_root = Some(candidate);
                break;
            }
        }
    }

    if let Some(root) = source_root.as_ref() {
        println!("cargo:rerun-if-changed={}", root.display());
    }
    for path in &discovered {
        println!("cargo:rerun-if-changed={}", path.display());
    }

    let mut by_normalized_stem = BTreeMap::<String, PathBuf>::new();
    for path in discovered {
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        by_normalized_stem.entry(normalize(stem)).or_insert(path);
    }

    let mut selected = Vec::<(&'static str, PathBuf)>::new();
    let mut missing = Vec::<&'static str>::new();
    if portable_build {
        for (canonical, aliases) in SUPPORTED_MAPS {
            let chosen = aliases
                .iter()
                .find_map(|alias| by_normalized_stem.get(*alias).cloned());
            if let Some(path) = chosen {
                selected.push((*canonical, path));
            } else {
                missing.push(*canonical);
            }
        }
    }

    let require_all = env_enabled("TANK_FIELD_REQUIRE_EMBEDDED_STORMMAPS");
    if require_all && !missing.is_empty() {
        panic!(
            "portable build requires all {} current Tank Field StormMaps; missing: {}. \
             Set TANK_FIELD_EMBED_STORMMAP_DIR to the hots_release_stormmaps folder.",
            SUPPORTED_MAPS.len(),
            missing.join(", ")
        );
    }

    let map_blob_path = out_dir.join("tank_field_embedded_stormmaps.bin");
    let mut map_blob = File::create(&map_blob_path)?;
    let mut map_entries = Vec::<(String, String, usize, usize)>::new();
    let mut offset = 0usize;
    for (slug, path) in &selected {
        let mut input = File::open(path)?;
        let len = input.metadata()?.len() as usize;
        io::copy(&mut input, &mut map_blob)?;
        let file_name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("embedded.stormmap")
            .to_owned();
        map_entries.push(((*slug).to_owned(), file_name, offset, len));
        offset = offset
            .checked_add(len)
            .expect("embedded StormMap blob exceeds usize");
    }
    map_blob.flush()?;

    let portrait_blob_path = out_dir.join("tank_field_embedded_portraits.bin");
    let mut portrait_blob = File::create(&portrait_blob_path)?;
    let mut portrait_entries = Vec::<(String, usize, usize)>::new();
    let mut portrait_offset = 0usize;

    if portable_build {
        let portrait_root = portrait_source_candidates(&manifest_dir)
            .into_iter()
            .find(|candidate| candidate.is_dir());
        if let Some(root) = portrait_root {
            println!("cargo:rerun-if-changed={}", root.display());
            for path in flat_files_with_extension(&root, "png") {
                let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
                    continue;
                };
                println!("cargo:rerun-if-changed={}", path.display());
                let mut input = File::open(&path)?;
                let len = input.metadata()?.len() as usize;
                io::copy(&mut input, &mut portrait_blob)?;
                portrait_entries.push((name.to_owned(), portrait_offset, len));
                portrait_offset += len;
            }
        }
    }
    portrait_blob.flush()?;

    let ability_icon_blob_path = out_dir.join("tank_field_embedded_ability_icons.bin");
    let mut ability_icon_blob = File::create(&ability_icon_blob_path)?;
    let mut ability_icon_entries = Vec::<(String, usize, usize)>::new();
    let mut ability_icon_offset = 0usize;
    if portable_build {
        let mut icon_paths = BTreeMap::<String, PathBuf>::new();
        for root in ability_icon_source_candidates(&manifest_dir)
            .into_iter()
            .filter(|candidate| candidate.is_dir())
        {
            println!("cargo:rerun-if-changed={}", root.display());
            for path in flat_files_with_extension(&root, "webp") {
                let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                    continue;
                };
                icon_paths.entry(name.to_owned()).or_insert(path);
            }
        }
        for (name, path) in icon_paths {
            println!("cargo:rerun-if-changed={}", path.display());
            let mut input = File::open(&path)?;
            let len = input.metadata()?.len() as usize;
            io::copy(&mut input, &mut ability_icon_blob)?;
            ability_icon_entries.push((name, ability_icon_offset, len));
            ability_icon_offset += len;
        }
    }
    ability_icon_blob.flush()?;

    // Android has no installed HotS CASC. The large offline pack is packaged
    // as an APK asset and read with AAssetManager range reads at runtime. Never
    // include it in the native library: that duplicates gigabytes in OUT_DIR
    // and makes the dynamic linker map the whole pack as part of the .so.
    // Keep only a tiny compatibility pack for non-Android/test builds.
    let android_pack_out = out_dir.join("tank_field_android_assets.pack");
    let configured_pack = env::var_os("TANK_FIELD_ANDROID_ASSET_PACK")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let default_pack = manifest_dir.join("android-assets/apk/tank-field-assets-0.mp3");
    let android_pack_source = configured_pack
        .filter(|path| path.is_file())
        .or_else(|| default_pack.is_file().then_some(default_pack));
    let android_pack_bytes = if let Some(source) = android_pack_source.as_ref() {
        println!("cargo:rerun-if-changed={}", source.display());
        fs::metadata(source)?.len()
    } else {
        0
    };
    let mut empty = Vec::new();
    empty.extend_from_slice(b"TFPACK01");
    empty.extend_from_slice(&1_u32.to_le_bytes());
    empty.extend_from_slice(&0_u32.to_le_bytes()); // empty build key
    empty.extend_from_slice(&0_u32.to_le_bytes()); // zero entries
    fs::write(&android_pack_out, &empty)?;
    if android_build && env_enabled("TANK_FIELD_REQUIRE_ANDROID_ASSETS") && android_pack_bytes <= 20
    {
        panic!(
            "Android build requires native/hots-native-app/android-assets/\
             tank-field-android-assets.pack. Run build-native.bat android-assets first."
        );
    }

    let generated_path = out_dir.join("tank_field_embedded_assets.rs");
    let mut generated = String::new();
    generated.push_str("const EMBEDDED_STORMMAPS: &[EmbeddedStormMapEntry] = &[\n");
    for (slug, file_name, entry_offset, len) in &map_entries {
        generated.push_str(&format!(
            "    EmbeddedStormMapEntry {{ slug: {:?}, file_name: {:?}, offset: {}, len: {} }},\n",
            slug, file_name, entry_offset, len
        ));
    }
    generated.push_str("];\n\n");
    generated.push_str("const EMBEDDED_PORTRAITS: &[EmbeddedPortraitEntry] = &[\n");
    for (name, entry_offset, len) in &portrait_entries {
        generated.push_str(&format!(
            "    EmbeddedPortraitEntry {{ name: {:?}, offset: {}, len: {} }},\n",
            name, entry_offset, len
        ));
    }
    generated.push_str("];\n");
    generated.push_str("\nconst EMBEDDED_ABILITY_ICONS: &[EmbeddedAbilityIconEntry] = &[\n");
    for (name, entry_offset, len) in &ability_icon_entries {
        generated.push_str(&format!(
            "    EmbeddedAbilityIconEntry {{ name: {:?}, offset: {}, len: {} }},\n",
            name, entry_offset, len
        ));
    }
    generated.push_str("];\n");
    fs::write(&generated_path, generated)?;

    println!(
        "cargo:warning=Tank Field 4.23.30 embedded assets: schema=42330-35 portable={} stormmaps={} missing={} bytes={} portraits={} portrait_bytes={} ability_icons={} ability_icon_bytes={} android_pack_bytes={}",
        portable_build,
        map_entries.len(),
        missing.len(),
        offset,
        portrait_entries.len(),
        portrait_offset,
        ability_icon_entries.len(),
        ability_icon_offset,
        android_pack_bytes,
    );
    if portable_build && !missing.is_empty() {
        println!(
            "cargo:warning=Tank Field portable StormMaps missing: {}",
            missing.join(", ")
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
