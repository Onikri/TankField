//! The clean loader: a match of HotS Base98785 from its replay, map and catalogs, tick by tick, without a copy of the game's
//! memory. `src/bin/loader_tick.rs` runs it and writes the words of the checksum and the `.hsim` stream.

use hots_bootstrap::{CatalogAssets, MatchBundle, BUILD};
use hots_formats::stormreplay::SchemaPolicy;
use hots_replay_core::sync_checksum::ClientSync;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub mod hsim;

pub use hots_bootstrap::repo_root;

pub fn default_schema_path() -> PathBuf {
    repo_root().join(".codex-local/reports/replay-m0/protocol96477.json")
}

pub fn default_replay_path(stem: &str) -> PathBuf {
    repo_root().join(format!(".codex-local/sim-host/replay_{stem}.StormReplay"))
}

pub fn build_assets(bundle: &MatchBundle) -> Result<CatalogAssets, Box<dyn std::error::Error>> {
    let root = repo_root();
    let fixture = root.join(".codex-local/reports/galaxy-stock-fixture.json");
    let mut assets = CatalogAssets::from_fixture(&fixture, "replay_join")?;
    let view = root.join(".codex-local/casc-98785-view");
    if view.is_dir() {
        assets.load_install_from_casc(
            &view,
            "4e1fa2fae363e4c561fa8b038970389b",
            BUILD,
            bundle.map.map_storage.as_ref(),
            &bundle.map.dependency_storages,
        )?;
    } else {
        let dump = root.join(".codex-local/install-98785-xml");
        if dump.is_dir() {
            assets.prepend_install_dump(&dump)?;
        }
    }
    Ok(assets)
}

pub struct Probe {
    pub bundle: MatchBundle,
    pub run: hots_bootstrap::GalaxyRunResult,
    pub startup_client: ClientSync,
    pub placed_types: BTreeMap<String, usize>,
    pub placed_units: Vec<hots_formats::stormreplay::StartupUnit>,
}

pub fn open_bundle(path: &Path) -> Result<MatchBundle, Box<dyn std::error::Error>> {
    Ok(MatchBundle::open(
        path,
        default_schema_path(),
        None,
        SchemaPolicy::CompatibilityProbe,
    )?)
}

pub fn run_bootstrap_probe(
    replay: &Path,
    through: u32,
    listened: &[u32],
) -> Result<Probe, Box<dyn std::error::Error>> {
    let bundle = open_bundle(replay)?;
    let assets = build_assets(&bundle)?;
    let build = bundle.build_startup_world(&assets)?;
    let startup_client = build.startup.replay.client.clone();
    let mut placed_types = BTreeMap::new();
    for unit in &build.startup.placed_units {
        *placed_types.entry(unit.unit_type.clone()).or_insert(0) += 1;
    }
    let placed_units = build.startup.placed_units.clone();
    let abi = hots_bootstrap::load_abi(
        repo_root().join(".codex-local/reports/galaxy-abi-98785.json"),
    )?;
    let run = build.run_partial_ticks_listening(&bundle, &assets, &abi, through, listened)?;
    Ok(Probe {
        bundle,
        run,
        startup_client,
        placed_types,
        placed_units,
    })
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
