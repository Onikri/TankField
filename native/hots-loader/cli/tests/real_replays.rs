use bootstrap_replay::{
    compare_tick_to_xray_file, write_hsim_or_status, MatchLoader,
};
use std::path::PathBuf;
use std::time::Instant;

fn repo_root() -> PathBuf {
    hots_bootstrap::repo_root()
}

fn replay(name: &str) -> PathBuf {
    repo_root().join(".codex-local/sim-host").join(name)
}

struct Expected {
    name: &'static str,
    loops: u32,
    match_seed: u32,
    loop_zero_leaves: &'static [u8],
}

const JOIN: Expected = Expected {
    name: "replay_join.StormReplay",
    loops: 27884,
    match_seed: 0x478acd47,
    loop_zero_leaves: &[9],
};

const ETERNAL: Expected = Expected {
    name: "replay_eternal.StormReplay",
    loops: 16869,
    match_seed: 0x81b9730d,
    loop_zero_leaves: &[],
};

fn check_loaded(expected: &Expected, loaded: &bootstrap_replay::LoadedMatch) {
    let meta = loaded.metadata();
    assert_eq!(meta.build, 98785);
    assert_eq!(meta.game_loops, expected.loops);
    assert_eq!(meta.cache_handles.len(), 7);
    assert_eq!(meta.cache_handles.iter().filter(|h| h.exists).count(), 7);
    let map = meta.map.as_ref().expect("map summary");
    assert_eq!(map.size, [248, 208]);
    assert_eq!(loaded.pre_tick.placed_units, 265);
    assert_eq!(loaded.pre_tick.points, 93);
    assert_eq!(loaded.pre_tick.regions, 23);
    assert_eq!(loaded.pre_tick.match_seed, expected.match_seed);
    assert_eq!(loaded.pre_tick.map_size, [248, 208]);
    assert_eq!(loaded.pre_tick.computable_crc_words.len(), 57);
    assert_eq!(loaded.crc_words.len(), 68);
    assert_eq!(
        loaded
            .crc_words
            .iter()
            .filter(|row| row.status == "missing")
            .count(),
        7
    );
    assert!(!loaded.blockers().is_empty());
    assert_eq!(loaded.cache.link_order_links, 199254);
    assert_eq!(loaded.cache.link_order_uncertain, 27);
}

fn load_or_populate(expected: &Expected) -> (bootstrap_replay::LoadedMatch, f64) {
    let path = replay(expected.name);
    if !path.is_file() {
        panic!("missing real replay {}", path.display());
    }
    let started = Instant::now();
    let loaded = MatchLoader::new(&path)
        .load()
        .unwrap_or_else(|error| panic!("load {}: {error}", path.display()));
    let seconds = started.elapsed().as_secs_f64();
    check_loaded(expected, &loaded);
    (loaded, seconds)
}

#[test]
fn loads_real_join_and_eternal_metadata_from_cache() {
    for expected in [&JOIN, &ETERNAL] {
        let path = replay(expected.name);
        if !path.is_file() {
            eprintln!("skipping {}: missing", path.display());
            continue;
        }
        let (mut loaded, first_seconds) = load_or_populate(expected);
        if !loaded.cache.hit {
            // First run populated the cache; a second load must hit it and
            // skip CASC/link-order construction entirely.
            let started = Instant::now();
            loaded = MatchLoader::new(&path).load().expect("warm load");
            let second_seconds = started.elapsed().as_secs_f64();
            assert!(loaded.cache.hit, "{} second load must hit cache", expected.name);
            assert_eq!(loaded.timings.install_from_casc_ms, 0.0);
            assert_eq!(loaded.timings.canonical_link_order_ms, 0.0);
            check_loaded(expected, &loaded);
            eprintln!(
                "{}: cold={:.2}s warm_second={:.2}s cache_key={} pack_bytes={} load_ms={:.0} startup_ms={:.0}",
                expected.name,
                first_seconds,
                second_seconds,
                loaded.cache.key,
                loaded.cache.pack_bytes,
                loaded.timings.cache_load_ms,
                loaded.timings.build_startup_ms
            );
        } else {
            assert_eq!(loaded.timings.install_from_casc_ms, 0.0);
            assert_eq!(loaded.timings.canonical_link_order_ms, 0.0);
            eprintln!(
                "{}: warm={:.2}s cache_hit=true key={} pack_bytes={} lookup_ms={:.0} cache_load_ms={:.0} startup_ms={:.0}",
                expected.name,
                first_seconds,
                loaded.cache.key,
                loaded.cache.pack_bytes,
                loaded.timings.cache_lookup_ms,
                loaded.timings.cache_load_ms,
                loaded.timings.build_startup_ms
            );
        }
        assert_eq!(
            loaded.cache.link_order_links, 199254,
            "canonical cached link order must keep every link"
        );
    }
}

#[test]
fn cache_rerun_on_join_reports_hit_without_casc() {
    let expected = &JOIN;
    let path = replay(expected.name);
    if !path.is_file() {
        eprintln!("skipping {}: missing", path.display());
        return;
    }
    // If the cache is cold, populate it once; both loads are the same code
    // path a user sees on the first and second invocation.
    let first = MatchLoader::new(&path).load().expect("first load");
    check_loaded(expected, &first);
    let started = Instant::now();
    let second = MatchLoader::new(&path).load().expect("second load");
    let seconds = started.elapsed().as_secs_f64();
    check_loaded(expected, &second);
    assert!(second.cache.hit);
    assert_eq!(second.timings.install_from_casc_ms, 0.0);
    assert_eq!(second.timings.canonical_link_order_ms, 0.0);
    eprintln!(
        "join rerun: hit={} elapsed={:.2}s cache_load_ms={:.0} startup_ms={:.0} pre_tick_ms={:.1}",
        second.cache.hit,
        seconds,
        second.timings.cache_load_ms,
        second.timings.build_startup_ms,
        second.timings.pre_tick_ms
    );
}

fn verify_ticks(expected: &Expected, reference_name: &str) {
    let path = replay(expected.name);
    if !path.is_file() {
        eprintln!("skipping {}: missing", path.display());
        return;
    }
    let reference = repo_root()
        .join(".codex-local/sim-host/xray")
        .join(reference_name);
    if !reference.is_file() {
        eprintln!("skipping {}: reference {} missing", expected.name, reference.display());
        return;
    }
    let mut loaded = MatchLoader::new(&path).load().expect("load");
    check_loaded(expected, &loaded);
    let started = Instant::now();
    let run = loaded.run_partial_ticks(2).expect("partial ticks");
    let elapsed = started.elapsed().as_secs_f64();
    assert!(run.blocker.is_none(), "blocker: {:?}", run.blocker);
    assert_eq!(run.compiled_functions, 6141);
    assert_eq!(run.bytecode_bytes, 1_366_823);
    assert_eq!(run.script_libraries.len(), 43);
    assert!(run.map_init_dispatched);
    assert_eq!(run.loop_zero_leaves, expected.loop_zero_leaves);
    assert_eq!(run.ticks.len(), 2);
    let tick = run
        .ticks
        .iter()
        .find(|tick| tick["loop"].as_u64() == Some(2))
        .expect("loop 2 tick");
    let comparison = compare_tick_to_xray_file(tick, &reference).expect("compare");
    assert_eq!(comparison.loop_index, 2);
    assert_eq!(comparison.total, 68);
    assert_eq!(comparison.equal, 61);
    assert_eq!(comparison.different, Vec::<String>::new());
    assert_eq!(
        comparison.missing,
        vec![
            "0x54".to_owned(),
            "0x68".to_owned(),
            "0x70".to_owned(),
            "0x8c".to_owned(),
            "0xac".to_owned(),
            "0xc4".to_owned(),
            "0xd0".to_owned()
        ]
    );
    eprintln!(
        "{}: ticks2={:.2}s equal={}/{} missing={:?} different={:?}",
        expected.name,
        elapsed,
        comparison.equal,
        comparison.total,
        comparison.missing,
        comparison.different
    );
    // Output integration: no fabricated .hsim frames, status JSON instead.
    let out = repo_root()
        .join(".codex-local/port/host_work/loader/cli/target/test-out")
        .join(format!("{}.hsim", expected.name.trim_end_matches(".StormReplay")));
    let outcome = write_hsim_or_status(&out, &loaded, &run, 2, Some(&reference)).expect("write status");
    assert!(!outcome.hsim_written);
    assert!(!out.exists(), "partial state must not produce a fake .hsim");
    let status_path = outcome.status_path.expect("status path");
    assert!(std::path::Path::new(&status_path).is_file());
    let status: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&status_path).unwrap()).unwrap();
    assert_eq!(status["hsim_written"], false);
    assert_eq!(status["schema"], "bootstrap-replay.hsim-status/1");
    assert!(!status["missing"].as_array().unwrap().is_empty());
    let comparison = outcome.crc_comparison.expect("crc comparison");
    assert_eq!(comparison.equal, 61);
    loaded.timings.partial_ticks_ms = elapsed * 1000.0;
}

#[test]
#[ignore = "slow (~30 s): compiles Galaxy and runs ticks 1-2 for join; run with --ignored --nocapture"]
fn join_partial_ticks_match_xray_61_of_68() {
    verify_ticks(&JOIN, "w30longj.xray.jsonl");
}

#[test]
#[ignore = "slow (~30 s): compiles Galaxy and runs ticks 1-2 for eternal; run with --ignored --nocapture"]
fn eternal_partial_ticks_match_xray_61_of_68() {
    verify_ticks(&ETERNAL, "w31longe.xray.jsonl");
}

#[test]
fn crc_status_contract() {
    let rows = bootstrap_replay::crc_words_status();
    assert_eq!(rows.len(), 68);
    let missing: Vec<_> = rows.iter().filter(|r| r.status == "missing").map(|r| r.offset_hex.as_str()).collect();
    assert_eq!(missing.len(), 7);
    for offset in ["0x54", "0x68", "0x70", "0x8c", "0xac", "0xc4", "0xd0"] {
        assert!(missing.contains(&offset), "missing {offset}");
    }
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
