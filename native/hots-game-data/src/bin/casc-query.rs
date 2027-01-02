use hots_game_data::{discover_installation, CascAssetStorage};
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
    let queries = env::args().skip(1).collect::<Vec<_>>();
    if queries.is_empty() {
        return Err("usage: casc-query <path-fragment> [path-fragment ...]".into());
    }
    let install = discover_installation()?;
    let cache_root = env::var_os("HOTS_CASC_INDEX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(".codex-local/cache/casc-index")
        });
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, cache_root)?;
    eprintln!(
        "HotS {} | {} records | {}",
        install.build().version,
        storage.catalog().len(),
        storage.catalog().index_path().display()
    );
    for query in queries {
        println!("--- {query} ---");
        for entry in storage.catalog().find_contains(&query) {
            println!("{}\t{}", entry.file_size, entry.path);
        }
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
