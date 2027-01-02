use hots_game_data::{discover_installation, AssetStorage, CascAssetStorage};
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let needle = arguments
        .next()
        .ok_or("usage: casc-content-query <text> [path-prefix ...]")?;
    let prefixes = arguments
        .map(|value| value.replace('\\', "/").to_ascii_lowercase())
        .collect::<Vec<_>>();
    let needle_lower = needle.to_ascii_lowercase();
    let install = discover_installation()?;
    let cache_root = env::var_os("HOTS_CASC_INDEX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(".codex-local/cache/casc-index")
        });
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, cache_root)?;
    let candidates = storage
        .catalog()
        .entries()
        .filter(|entry| {
            let path = entry.path.as_str();
            (path.ends_with(".xml") || path.ends_with("gamedata.xml"))
                && (prefixes.is_empty() || prefixes.iter().any(|prefix| path.starts_with(prefix)))
        })
        .map(|entry| entry.path.clone())
        .collect::<Vec<_>>();
    eprintln!(
        "HotS {} | searching {} catalog documents for {:?}",
        install.build().version,
        candidates.len(),
        needle
    );
    let mut matches = 0_usize;
    for path in candidates {
        let Ok(blob) = storage.open(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(blob.bytes());
        for (line_number, line) in text.lines().enumerate() {
            if line.to_ascii_lowercase().contains(&needle_lower) {
                println!("{}:{}\t{}", path, line_number + 1, line.trim());
                matches += 1;
            }
        }
    }
    eprintln!("matches={matches}");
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
