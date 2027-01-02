#[cfg(windows)]
use hots_game_data::{
    discover_installation, AssetPath, AssetStorage, CascAssetStorage, GameInstall,
};
#[cfg(windows)]
use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "hots-casc-query reads the installed Heroes of the Storm CASC and must be run on Windows"
    );
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    if let Err(error) = run() {
        eprintln!("hots-casc-query: {error}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() || args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return Ok(());
    }

    let install_override = take_option(&mut args, "--install").map(PathBuf::from);
    let cache_override = take_option(&mut args, "--cache").map(PathBuf::from);
    if args.is_empty() {
        print_help();
        return Ok(());
    }

    let install = match install_override {
        Some(path) => GameInstall::open(path)?,
        None => discover_installation()?,
    };
    let cache_root = cache_override.unwrap_or_else(default_cache_root);
    let casc = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)?;

    match args[0].as_str() {
        "info" => command_info(&install, &casc, &cache_root),
        "paths" => {
            let needle = args.get(1).map(String::as_str).unwrap_or("");
            command_paths(&casc, needle);
            Ok(())
        }
        "paths-all" => {
            let needle = args.get(1).map(String::as_str).unwrap_or("");
            command_paths_all(&casc, needle);
            Ok(())
        }
        "cat" => {
            let path = args.get(1).ok_or("cat requires a logical CASC path")?;
            command_cat(&casc, path)
        }
        "grep" => {
            let needle = args.get(1).ok_or("grep requires text to search for")?;
            let limit = option_usize(&args[2..], "--limit", 100)?;
            let context = option_usize(&args[2..], "--context", 1)?;
            command_grep(&casc, needle, limit, context)
        }
        "record" => {
            let id = args.get(1).ok_or("record requires a catalog id")?;
            let class = option_value(&args[2..], "--class");
            let limit = option_usize(&args[2..], "--limit", 20)?;
            command_record(&casc, id, class, limit)
        }
        "export-search-area" => {
            let output = args
                .get(1)
                .map(PathBuf::from)
                .ok_or("export-search-area requires an output directory")?;
            command_export_search_area(&casc, &output)
        }
        other => Err(format!("unknown command: {other}").into()),
    }
}

#[cfg(windows)]
fn print_help() {
    println!(
        "Tactic direct HotS CASC query\n\
         \n\
         Usage:\n\
           cargo run -p hots-game-data --bin hots-casc-query -- [--install PATH] <command>\n\
         \n\
         Commands:\n\
           info\n\
               Show the detected retail build and CASC index.\n\
           paths [TEXT]\n\
               List GameData XML logical paths, optionally filtered by path text.\n\
           paths-all [TEXT]\n\
               List every indexed retail path matching text.\n\
           cat <LOGICAL_PATH>\n\
               Print one exact CASC file. Use paths/grep first to discover it.\n\
           grep <TEXT> [--limit N] [--context N]\n\
               Search text directly inside retail GameData XML.\n\
           record <CATALOG_ID> [--class CLASS] [--limit N]\n\
               Print authored XML records with this exact id.\n\
           export-search-area <DIR>\n\
               Export only XML files containing SearchArea/TargetSort data.\n\
               This is intended for tools/audit_hots_search_area.py; no full\n\
               game extraction is created.\n\
         \n\
         Installation discovery:\n\
           1. --install PATH\n\
           2. HOTS_INSTALL_DIR environment variable\n\
           3. normal Battle.net installation locations on C:..Z:\n"
    );
}

#[cfg(windows)]
fn take_option(args: &mut Vec<String>, name: &str) -> Option<String> {
    let index = args.iter().position(|arg| arg == name)?;
    if index + 1 >= args.len() {
        return None;
    }
    args.remove(index);
    Some(args.remove(index))
}

#[cfg(windows)]
fn option_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

#[cfg(windows)]
fn option_usize(args: &[String], name: &str, default: usize) -> Result<usize, Box<dyn Error>> {
    let Some(value) = option_value(args, name) else {
        return Ok(default);
    };
    value
        .parse::<usize>()
        .map_err(|_| format!("{name} expects a non-negative integer, got {value}").into())
}

#[cfg(windows)]
fn default_cache_root() -> PathBuf {
    if let Some(root) = env::var_os("LOCALAPPDATA") {
        PathBuf::from(root).join("Tactic").join("casc-index")
    } else {
        env::temp_dir().join("tactic-casc-index")
    }
}

#[cfg(windows)]
fn command_info(
    install: &GameInstall,
    casc: &CascAssetStorage,
    cache_root: &Path,
) -> Result<(), Box<dyn Error>> {
    println!("install={}", install.root().display());
    println!("version={}", install.build().version);
    println!("build_key={}", install.build().build_key);
    println!("catalog_entries={}", casc.catalog().len());
    println!("catalog_index={}", casc.catalog().index_path().display());
    println!("cache_root={}", cache_root.display());
    Ok(())
}

#[cfg(windows)]
fn game_data_entries<'a>(
    casc: &'a CascAssetStorage,
) -> impl Iterator<Item = &'a hots_game_data::CatalogEntry> + 'a {
    casc.catalog().entries().filter(|entry| {
        let path = entry.path.as_str();
        path.ends_with(".xml") && path.contains("/base.stormdata/gamedata")
    })
}

#[cfg(windows)]
fn command_paths(casc: &CascAssetStorage, needle: &str) {
    let needle = needle.replace('\\', "/").to_ascii_lowercase();
    for entry in game_data_entries(casc) {
        if needle.is_empty() || entry.path.as_str().contains(&needle) {
            println!("{}", entry.path);
        }
    }
}

#[cfg(windows)]
fn command_paths_all(casc: &CascAssetStorage, needle: &str) {
    let needle = needle.replace('\\', "/").to_ascii_lowercase();
    for entry in casc.catalog().entries() {
        if needle.is_empty() || entry.path.as_str().contains(&needle) {
            println!("{}", entry.path);
        }
    }
}

#[cfg(windows)]
fn command_cat(casc: &CascAssetStorage, path: &str) -> Result<(), Box<dyn Error>> {
    let normalized = AssetPath::new(path)?;
    let blob = casc.open(&normalized)?;
    let text = std::str::from_utf8(blob.bytes())?;
    print!("{text}");
    Ok(())
}

#[cfg(windows)]
fn command_grep(
    casc: &CascAssetStorage,
    needle: &str,
    limit: usize,
    context: usize,
) -> Result<(), Box<dyn Error>> {
    let needle_lower = needle.to_ascii_lowercase();
    let mut matches = 0usize;

    for entry in game_data_entries(casc) {
        if matches >= limit {
            break;
        }
        let blob = match casc.open(&entry.path) {
            Ok(blob) => blob,
            Err(error) => {
                eprintln!("warning: {}: {error}", entry.path);
                continue;
            }
        };
        let Ok(text) = std::str::from_utf8(blob.bytes()) else {
            continue;
        };
        if !text.to_ascii_lowercase().contains(&needle_lower) {
            continue;
        }

        let lines = text.lines().collect::<Vec<_>>();
        let hit_lines = lines
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                line.to_ascii_lowercase()
                    .contains(&needle_lower)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        if hit_lines.is_empty() {
            continue;
        }

        println!("=== {} ===", entry.path);
        let mut last_printed = None::<usize>;
        for hit in hit_lines {
            if matches >= limit {
                break;
            }
            let start = hit.saturating_sub(context);
            let end = (hit + context + 1).min(lines.len());
            if last_printed.is_some_and(|previous| start > previous + 1) {
                println!("...");
            }
            for index in start..end {
                if last_printed.is_some_and(|previous| index <= previous) {
                    continue;
                }
                println!("{:>7}: {}", index + 1, lines[index]);
                last_printed = Some(index);
            }
            matches += 1;
        }
    }

    eprintln!("matches={matches}");
    Ok(())
}

#[cfg(windows)]
fn command_record(
    casc: &CascAssetStorage,
    id: &str,
    class: Option<&str>,
    limit: usize,
) -> Result<(), Box<dyn Error>> {
    let id_lower = id.to_ascii_lowercase();
    let mut found = 0usize;

    for entry in game_data_entries(casc) {
        if found >= limit {
            break;
        }
        let blob = match casc.open(&entry.path) {
            Ok(blob) => blob,
            Err(_) => continue,
        };
        let Ok(text) = std::str::from_utf8(blob.bytes()) else {
            continue;
        };
        let lower = text.to_ascii_lowercase();
        if !lower.contains(&format!("id=\"{id_lower}\""))
            && !lower.contains(&format!("id='{id_lower}'"))
        {
            continue;
        }

        for block in extract_catalog_records(text, id, class) {
            if found >= limit {
                break;
            }
            println!("=== {} ===", entry.path);
            println!("{}", block.trim());
            println!();
            found += 1;
        }
    }

    if found == 0 {
        return Err(format!("catalog id not found in installed GameData: {id}").into());
    }
    eprintln!("records={found}");
    Ok(())
}

#[cfg(windows)]
fn extract_catalog_records<'a>(text: &'a str, id: &str, class: Option<&str>) -> Vec<&'a str> {
    let lower = text.to_ascii_lowercase();
    let id_lower = id.to_ascii_lowercase();
    let patterns = [format!("id=\"{id_lower}\""), format!("id='{id_lower}'")];
    let mut starts = Vec::<usize>::new();

    for pattern in &patterns {
        let mut offset = 0usize;
        while let Some(relative) = lower[offset..].find(pattern) {
            let attribute = offset + relative;
            if let Some(start) = lower[..attribute].rfind('<') {
                starts.push(start);
            }
            offset = attribute + pattern.len();
        }
    }
    starts.sort_unstable();
    starts.dedup();

    let mut result = Vec::new();
    for start in starts {
        let after_lt = start + 1;
        if lower.as_bytes().get(after_lt) == Some(&b'/') {
            continue;
        }
        let tag_end = lower[after_lt..]
            .find(|character: char| {
                character.is_ascii_whitespace() || character == '>' || character == '/'
            })
            .map(|relative| after_lt + relative)
            .unwrap_or(lower.len());
        if tag_end <= after_lt {
            continue;
        }
        let tag = &text[after_lt..tag_end];
        if class.is_some_and(|expected| !tag.eq_ignore_ascii_case(expected)) {
            continue;
        }
        let Some(open_end_relative) = text[start..].find('>') else {
            continue;
        };
        let open_end = start + open_end_relative;
        let opening = text[start..=open_end].trim_end();
        if opening.ends_with("/>") {
            result.push(&text[start..=open_end]);
            continue;
        }

        let close = format!("</{}>", tag.to_ascii_lowercase());
        let Some(close_relative) = lower[open_end + 1..].find(&close) else {
            continue;
        };
        let end = open_end + 1 + close_relative + close.len();
        result.push(&text[start..end]);
    }
    result
}

#[cfg(windows)]
fn command_export_search_area(
    casc: &CascAssetStorage,
    output: &Path,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(output)?;
    let needles = [
        "<ceffectenumarea",
        "<ceffectsearch",
        "<cvalidatorlocationenumarea",
        "<ctargetsort",
    ];
    let mut exported = 0usize;
    let mut scanned = 0usize;

    for entry in game_data_entries(casc) {
        scanned += 1;
        let blob = match casc.open(&entry.path) {
            Ok(blob) => blob,
            Err(error) => {
                eprintln!("warning: {}: {error}", entry.path);
                continue;
            }
        };
        let Ok(text) = std::str::from_utf8(blob.bytes()) else {
            continue;
        };
        let lower = text.to_ascii_lowercase();
        if !needles.iter().any(|needle| lower.contains(needle)) {
            continue;
        }

        let destination = output.join(
            entry
                .path
                .as_str()
                .replace('/', std::path::MAIN_SEPARATOR_STR),
        );
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&destination, blob.bytes())?;
        exported += 1;
    }

    eprintln!("scanned_gamedata_xml={scanned}");
    eprintln!("exported_relevant_xml={exported}");
    eprintln!("output={}", output.display());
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
