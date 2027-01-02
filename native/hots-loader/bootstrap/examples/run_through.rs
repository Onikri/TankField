//! Run the pure-Rust Galaxy prototype from a real replay up to `through_loop`
//! and report the first blocker (if any) plus optional xray CRC comparison.
//!
//! Run from our own copy:
//!   HOTS_REPO_ROOT=<repo> cargo run --example run_through -- join 700 [replay] [xray]
//!   HOTS_REPO_ROOT=<repo> cargo run --example run_through -- eternal 800 [replay] [xray]

use hots_bootstrap::*;
use hots_formats::stormreplay::SchemaPolicy;
use hots_replay_core::sync_checksum::SUBSYSTEMS;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let handle = std::thread::Builder::new().stack_size(512 * 1024 * 1024).spawn(|| {
        if let Err(error) = run() {
            eprintln!("run_through error: {error}");
            std::process::exit(1);
        }
    })?;
    handle.join().map_err(|_| "run thread panicked")?;
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stem = args.get(0).map(String::as_str).unwrap_or("join");
    let through: u32 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(2);
    let root = repo_root();
    let default_replay = root.join(format!(".codex-local/sim-host/replay_{stem}.StormReplay"));
    let replay_path = args.get(2).map(std::path::PathBuf::from).unwrap_or(default_replay);
    let default_xray = match stem {
        "eternal" => root.join(".codex-local/sim-host/xray/w31longe.xray.jsonl"),
        _ => root.join(".codex-local/sim-host/xray/w30longj.xray.jsonl"),
    };
    let xray_path = args.get(3).map(std::path::PathBuf::from).unwrap_or(default_xray);
    let fixture = root.join(".codex-local/reports/galaxy-stock-fixture.json");
    let bundle = MatchBundle::open(
        &replay_path,
        &default_schema_path(),
        None,
        SchemaPolicy::CompatibilityProbe,
    )?;
    let mut assets = CatalogAssets::from_fixture(&fixture, &format!("replay_{stem}"))?;
    let view = root.join(".codex-local/casc-98785-view");
    assets.load_install_from_casc(
        &view,
        "4e1fa2fae363e4c561fa8b038970389b",
        BUILD,
        bundle.map.map_storage.as_ref(),
        &bundle.map.dependency_storages,
    )?;
    let build = bundle.build_startup_world(&assets)?;
    let abi = load_abi(root.join(".codex-local/reports/galaxy-abi-98785.json"))?;
    eprintln!("running {stem} through loop {through} ...");
    let run = build.run_partial_ticks(&bundle, &assets, &abi, through)?;
    eprintln!(
        "done: compiled={} bytecode={} libs={} map_init={} leaves={:?} ticks={} blocker={:?}",
        run.compiled_functions,
        run.bytecode_bytes,
        run.script_libraries.len(),
        run.map_init_dispatched,
        run.loop_zero_leaves,
        run.ticks.len(),
        run.blocker,
    );
    if let Some(last) = run.ticks.last() {
        eprintln!("last tick loop={:?}", last["loop"]);
    }
    // Optional xray comparison: read lines for loops we have and compare all
    // computable words; report the first differing/missing loop offsets.
    if xray_path.is_file() {
        let mut reference: BTreeMap<u64, Value> = BTreeMap::new();
        for line in BufReader::new(std::fs::File::open(&xray_path)?).lines() {
            let line = line?;
            let value: Value = serde_json::from_str(&line)?;
            if value["kind"].as_str() == Some("full") {
                if let Some(loop_no) = value["loop"].as_u64() {
                    reference.insert(loop_no, value);
                }
            }
        }
        let mut exact_words = 0usize;
        let mut missing_words = 0usize;
        let mut different_words = 0usize;
        let mut loops_checked = 0usize;
        let mut per_word: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
        let mut first_diff: Option<(u64, String, u32, u32)> = None;
        for tick in &run.ticks {
            let loop_no = tick["loop"].as_u64().unwrap_or(0);
            let Some(reference) = reference.get(&loop_no) else { continue };
            let Some(words) = tick["words"].as_object() else { continue };
            let ref_words = reference["words"].as_array();
            loops_checked += 1;
            for &(offset, _) in SUBSYSTEMS.iter() {
                let key = format!("{offset:x}");
                let entry = per_word.entry(key.clone()).or_insert((0, 0, 0));
                let Some(actual) = words.get(&key).and_then(Value::as_u64) else {
                    missing_words += 1;
                    entry.1 += 1;
                    continue;
                };
                let index = usize::from(offset) / 4 - 2;
                let expected = ref_words
                    .and_then(|rows| rows.get(index))
                    .and_then(Value::as_str)
                    .and_then(|text| u32::from_str_radix(text, 16).ok())
                    .map(u64::from);
                match expected {
                    Some(expected) if expected == actual => {
                        exact_words += 1;
                        entry.0 += 1;
                    }
                    Some(expected) => {
                        different_words += 1;
                        entry.2 += 1;
                        if first_diff.is_none() {
                            first_diff = Some((loop_no, key.clone(), expected as u32, actual as u32));
                        }
                    }
                    None => {
                        missing_words += 1;
                        entry.1 += 1;
                    }
                }
            }
        }
        eprintln!(
            "xray: loops_checked={loops_checked} equal={exact_words} missing={missing_words} different={different_words} first_diff={first_diff:?}"
        );
        if loops_checked > 0 {
            let rows: Vec<_> = per_word
                .iter()
                .filter(|(_, (eq, miss, diff))| *miss > 0 || *diff > 0)
                .map(|(k, v)| format!("{k}:ok={} miss={} diff={}", v.0, v.1, v.2))
                .collect();
            eprintln!("xray non-clean words: {}", rows.join(", "));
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
