use bootstrap_replay::{
    compare_tick_to_xray_file, write_hsim_or_status, CrcComparison, GalaxyRunSummary, MatchLoader,
};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Cli {
    replay: Option<PathBuf>,
    out: Option<PathBuf>,
    through: Option<u32>,
    json: bool,
    cache_dir: Option<PathBuf>,
    use_cache: bool,
    install_metadata: Option<PathBuf>,
    install_build_key: Option<String>,
    schema: Option<PathBuf>,
    fixture: Option<PathBuf>,
    catalogs: Vec<PathBuf>,
    core_unit_catalog: Option<PathBuf>,
    user_data: Vec<PathBuf>,
    galaxy_roots: Vec<PathBuf>,
    native_index: Option<PathBuf>,
    mod_includes: Option<(PathBuf, PathBuf)>,
    soundtrack_links: Option<PathBuf>,
    game_exe: Option<PathBuf>,
    replay_cache: Option<PathBuf>,
    xray: Option<PathBuf>,
}

impl Cli {
    fn parse() -> Result<Self, String> {
        let mut cli = Cli {
            replay: None,
            out: None,
            through: None,
            json: false,
            cache_dir: None,
            use_cache: true,
            install_metadata: None,
            install_build_key: None,
            schema: None,
            fixture: None,
            catalogs: Vec::new(),
            core_unit_catalog: None,
            user_data: Vec::new(),
            galaxy_roots: Vec::new(),
            native_index: None,
            mod_includes: None,
            soundtrack_links: None,
            game_exe: None,
            replay_cache: None,
            xray: None,
        };
        let mut args = std::env::args().skip(1);
        let value = |flag: &str, args: &mut std::iter::Skip<std::env::Args>| -> Result<String, String> {
            args.next().ok_or_else(|| format!("{flag} needs a value"))
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--help" | "-h" => {
                    println!(
                        "bootstrap-replay REPLAY [--out out.hsim] [--through N] [--json] [--cache-dir DIR]\n\
                         \n\
                         Loads a Base98785 .StormReplay with the clean Rust path (no snapshot/engine).\n\
                         Defaults: CASC view .codex-local/casc-98785-view, build key 4e1fa2fae363e4c561fa8b038970389b,\n\
                         cache dir <this crate>/cache, fixture .codex-local/reports/galaxy-stock-fixture.json.\n\
                         Options: --no-cache --install-metadata DIR --install-build-key KEY --schema FILE\n\
                         --fixture FILE --catalog FILE (repeat) --unit-catalog/--footprint-catalog/--turret-catalog FILE\n\
                         --core-unit-catalog FILE --user-data FILE --galaxy-root DIR --native-index FILE\n\
                         --mod-includes INCLUDES_ROOT ROOT --soundtrack-links FILE --game-exe PE\n\
                         --replay-cache DIR --xray XRAY.JSONL"
                    );
                    std::process::exit(0);
                }
                "--out" => cli.out = Some(PathBuf::from(value("--out", &mut args)?)),
                "--through" => {
                    let text = value("--through", &mut args)?;
                    cli.through = Some(
                        text.parse::<u32>()
                            .map_err(|_| format!("--through expects a number, got {text:?}"))?,
                    );
                }
                "--json" => cli.json = true,
                "--no-cache" => cli.use_cache = false,
                "--cache-dir" => cli.cache_dir = Some(PathBuf::from(value("--cache-dir", &mut args)?)),
                "--install-metadata" => {
                    cli.install_metadata = Some(PathBuf::from(value("--install-metadata", &mut args)?))
                }
                "--install-build-key" => cli.install_build_key = Some(value("--install-build-key", &mut args)?),
                "--schema" => cli.schema = Some(PathBuf::from(value("--schema", &mut args)?)),
                "--fixture" => cli.fixture = Some(PathBuf::from(value("--fixture", &mut args)?)),
                "--catalog" | "--unit-catalog" | "--footprint-catalog" | "--turret-catalog" => {
                    cli.catalogs.push(PathBuf::from(value(&arg, &mut args)?))
                }
                "--core-unit-catalog" => {
                    cli.core_unit_catalog = Some(PathBuf::from(value(&arg, &mut args)?))
                }
                "--user-data" => cli.user_data.push(PathBuf::from(value(&arg, &mut args)?)),
                "--galaxy-root" => cli.galaxy_roots.push(PathBuf::from(value(&arg, &mut args)?)),
                "--native-index" => cli.native_index = Some(PathBuf::from(value(&arg, &mut args)?)),
                "--mod-includes" => {
                    let includes = PathBuf::from(value("--mod-includes", &mut args)?);
                    let root = PathBuf::from(args.next().ok_or("--mod-includes needs INCLUDES and ROOT")?);
                    cli.mod_includes = Some((includes, root));
                }
                "--soundtrack-links" => {
                    cli.soundtrack_links = Some(PathBuf::from(value(&arg, &mut args)?))
                }
                "--game-exe" => cli.game_exe = Some(PathBuf::from(value(&arg, &mut args)?)),
                "--replay-cache" => cli.replay_cache = Some(PathBuf::from(value(&arg, &mut args)?)),
                "--xray" => cli.xray = Some(PathBuf::from(value(&arg, &mut args)?)),
                other if other.starts_with("--") => return Err(format!("unknown option {other}")),
                other => {
                    if cli.replay.is_some() {
                        return Err(format!("unexpected positional argument {other:?}"));
                    }
                    cli.replay = Some(PathBuf::from(other));
                }
            }
        }
        if cli.replay.is_none() {
            return Err("usage: bootstrap-replay REPLAY [--out out.hsim] [--through N] [--json] [--cache-dir DIR]".into());
        }
        Ok(cli)
    }
}

fn default_xray(replay: &Path) -> Option<PathBuf> {
    let name = replay.file_name()?.to_string_lossy().to_ascii_lowercase();
    let xray_dir = hots_bootstrap::repo_root().join(".codex-local/sim-host/xray");
    let file = if name.contains("eternal") {
        xray_dir.join("w31longe.xray.jsonl")
    } else {
        xray_dir.join("w30longj.xray.jsonl")
    };
    file.is_file().then_some(file)
}

fn run(cli: Cli) -> Result<(), bootstrap_replay::LoaderError> {
    let replay = cli.replay.clone().unwrap();
    let mut loader = MatchLoader::new(&replay);
    if let Some(dir) = &cli.cache_dir {
        loader = loader.with_cache_dir(dir);
    }
    if !cli.use_cache {
        loader = loader.without_cache();
    }
    if let Some(dir) = &cli.install_metadata {
        loader = loader.with_install_metadata(dir);
    }
    if let Some(key) = &cli.install_build_key {
        loader = loader.with_install_build_key(key.clone());
    }
    if let Some(schema) = &cli.schema {
        loader = loader.with_schema(schema);
    }
    if let Some(fixture) = &cli.fixture {
        loader = loader.with_fixture(fixture);
    }
    for catalog in &cli.catalogs {
        loader = loader.with_catalog(catalog);
    }
    if let Some(core) = &cli.core_unit_catalog {
        loader = loader.with_core_unit_catalog(core);
    }
    for path in &cli.user_data {
        loader = loader.with_user_data(path);
    }
    for root in &cli.galaxy_roots {
        loader = loader.with_galaxy_root(root);
    }
    if let Some(native) = &cli.native_index {
        loader = loader.with_native_index(native);
    }
    if let Some((includes, root)) = &cli.mod_includes {
        loader = loader.with_mod_includes(includes, root);
    }
    if let Some(path) = &cli.soundtrack_links {
        loader = loader.with_soundtrack_links(path);
    }
    if let Some(exe) = &cli.game_exe {
        loader = loader.with_game_exe(exe);
    }
    if let Some(dir) = &cli.replay_cache {
        loader = loader.with_replay_cache_dir(dir);
    }

    let mut loaded = loader.load()?;
    let through = cli.through.or(if cli.out.is_some() { Some(2) } else { None });
    let mut run_result = None;
    let mut crc_comparison: Option<CrcComparison> = None;
    if let Some(through) = through {
        let started = Instant::now();
        let result = loaded.run_partial_ticks(through)?;
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        loaded.timings.partial_ticks_ms = elapsed;
        loaded
            .timings
            .total_ms += elapsed;
        // Update the timing map reported through cache info as well.
        loaded
            .cache
            .timings_ms
            .insert("partial_ticks_ms".into(), elapsed);
        if let Some(tick) = result.ticks.iter().find(|tick| tick["loop"].as_u64() == Some(2)) {
            let xray = cli.xray.clone().or_else(|| default_xray(&replay));
            if let Some(xray) = xray {
                if xray.is_file() {
                    crc_comparison = Some(compare_tick_to_xray_file(tick, &xray)?);
                }
            }
        }
        run_result = Some(result);
    }

    let hsim_outcome = match (&cli.out, &run_result) {
        (Some(out), Some(run)) => Some(write_hsim_or_status(
            out,
            &loaded,
            run,
            through.unwrap_or(0),
            cli.xray.as_deref(),
        )?),
        (Some(out), None) => Some(write_hsim_or_status(
            out,
            &loaded,
            &hots_bootstrap::GalaxyRunResult {
                source_signature: 0,
                script_libraries: Vec::new(),
                compiled_functions: 0,
                bytecode_bytes: 0,
                map_init_dispatched: false,
                loop_zero_leaves: Vec::new(),
                ticks: Vec::new(),
                start: None,
                blocker: Some("no partial ticks were requested".into()),
                observed_natives: Vec::new(),
                final_world: None,
            },
            0,
            None,
        )?),
        _ => None,
    };

    if cli.json {
        let meta = loaded.metadata();
        let mut value = json!({
            "replay": meta.replay_path,
            "build": meta.build,
            "protocol_build": meta.protocol_build,
            "data_build": meta.data_build,
            "game_loops": meta.game_loops,
            "map_title": meta.map_title,
            "map": meta.map,
            "players": meta.players.len(),
            "cache_handles": meta.cache_handles,
            "cache_handles_existing": meta.cache_handles.iter().filter(|h| h.exists).count(),
            "random_seed": format!("0x{:08x}", meta.random_seed),
            "loop_zero": meta.loop_zero,
            "sync_points": meta.sync_points,
            "metadata": meta,
            "pre_tick": loaded.pre_tick,
            "crc_words": loaded.crc_words,
            "blockers": loaded.blockers(),
            "cache": loaded.cache,
            "timings": loaded.timings,
        });
        if let Some(run) = &run_result {
            value["run"] = serde_json::to_value(GalaxyRunSummary::from_run(run))?;
        }
        if let Some(comparison) = &crc_comparison {
            value["crc_comparison"] = serde_json::to_value(comparison)?;
        }
        if let Some(outcome) = &hsim_outcome {
            value["hsim"] = serde_json::to_value(outcome)?;
        }
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }

    let meta = loaded.metadata();
    println!("replay: {}", meta.replay_path);
    println!(
        "build={} protocol={} data_build={:?} loops={} schema={} seed=0x{:08x} sync_points={}",
        meta.build, meta.protocol_build, meta.data_build, meta.game_loops, meta.schema_build,
        meta.random_seed, meta.sync_points
    );
    if let Some(map) = &meta.map {
        println!(
            "map={}x{} title={:?} tile={} regions={:?} dependencies={}",
            map.size[0],
            map.size[1],
            meta.map_title,
            map.tile_set,
            map.region_count,
            map.dependency_mods.len()
        );
    }
    println!(
        "players={} cache_handles={} existing={} loop0_events={} loop0_leaves={:?}",
        meta.players.len(),
        meta.cache_handles.len(),
        meta.cache_handles.iter().filter(|h| h.exists).count(),
        meta.loop_zero.events,
        meta.loop_zero.user_leaves
    );
    println!(
        "startup: units={} points={} regions={} players={} map={}x{} seed=0x{:08x} pre_tick_words={}/68 missing={:?}",
        loaded.pre_tick.placed_units,
        loaded.pre_tick.points,
        loaded.pre_tick.regions,
        loaded.pre_tick.players.len(),
        loaded.pre_tick.map_size[0],
        loaded.pre_tick.map_size[1],
        loaded.pre_tick.match_seed,
        loaded.pre_tick.computable_crc_words.len(),
        loaded.pre_tick.missing_crc_words
    );
    println!(
        "cache: {} key={} entry={} pack_bytes={} link_order_links={} uncertain={}",
        if loaded.cache.hit { "HIT" } else { "MISS" },
        loaded.cache.key,
        loaded.cache.entry_dir.display(),
        loaded.cache.pack_bytes,
        loaded.cache.link_order_links,
        loaded.cache.link_order_uncertain
    );
    let t = &loaded.timings;
    println!(
        "timings_ms: open={:.1} base_assets={:.1} fingerprint={:.1} cache_lookup={:.1} casc={:.1} canonical_order={:.1} cache_store={:.1} cache_load={:.1} startup={:.1} abi={:.1} pre_tick={:.1} partial_ticks={:.1} total={:.1}",
        t.open_ms,
        t.assets_base_ms,
        t.fingerprint_ms,
        t.cache_lookup_ms,
        t.install_from_casc_ms,
        t.canonical_link_order_ms,
        t.cache_store_ms,
        t.cache_load_ms,
        t.build_startup_ms,
        t.abi_ms,
        t.pre_tick_ms,
        t.partial_ticks_ms,
        t.total_ms
    );
    let blockers = loaded.blockers();
    let crc_blockers: Vec<_> = blockers
        .iter()
        .filter(|b| b.kind.starts_with("crc-word"))
        .collect();
    println!(
        "crc_word_blockers={} [{}]",
        crc_blockers.len(),
        crc_blockers
            .iter()
            .map(|b| b.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    if let Some(run) = &run_result {
        println!(
            "galaxy: compiled_functions={} bytecode={} libs={} map_init={} leaves={:?} ticks={} blocker={:?}",
            run.compiled_functions,
            run.bytecode_bytes,
            run.script_libraries.len(),
            run.map_init_dispatched,
            run.loop_zero_leaves,
            run.ticks.len(),
            run.blocker
        );
        if let Some(comparison) = &crc_comparison {
            println!(
                "crc_compare: loop={} equal={}/{} missing={:?} different={:?} reference={}",
                comparison.loop_index,
                comparison.equal,
                comparison.total,
                comparison.missing,
                comparison.different,
                comparison.reference
            );
        }
    }
    if let Some(outcome) = &hsim_outcome {
        println!(
            "hsim: written={} out={} status={:?} missing={}",
            outcome.hsim_written,
            outcome.out_path,
            outcome.status_path,
            outcome.missing.len()
        );
        if let Some(path) = &outcome.status_path {
            println!("hsim_status: {path}");
        }
    }
    Ok(())
}

fn main() {
    let cli = match Cli::parse() {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    };
    let handle = std::thread::Builder::new()
        .name("bootstrap-replay".into())
        .stack_size(64 << 20)
        .spawn(move || match run(cli) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {error}");
                1
            }
        })
        .expect("spawn main worker");
    let code = handle.join().unwrap_or(1);
    if code != 0 {
        std::process::exit(code);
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
