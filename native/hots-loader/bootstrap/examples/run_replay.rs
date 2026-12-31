use hots_bootstrap::*;
use hots_formats::stormreplay::SchemaPolicy;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let which = args.get(0).map(String::as_str).unwrap_or("join");
    let through: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(661);
    let root = repo_root();
    let (file, case) = if which == "eternal" {
        (".codex-local/sim-host/replay_eternal.StormReplay", "replay_eternal")
    } else {
        (".codex-local/sim-host/replay_join.StormReplay", "replay_join")
    };
    let bundle = MatchBundle::open(
        root.join(file),
        &default_schema_path(),
        None,
        SchemaPolicy::CompatibilityProbe,
    ).map_err(|e| format!("{e}"))?;
    let fixture = root.join(".codex-local/reports/galaxy-stock-fixture.json");
    let mut assets = CatalogAssets::from_fixture(&fixture, case).map_err(|e| format!("{e}"))?;
    let view = root.join(".codex-local/casc-98785-view");
    if view.is_dir() {
        assets.load_install_from_casc(
            &view,
            "4e1fa2fae363e4c561fa8b038970389b",
            BUILD,
            bundle.map.map_storage.as_ref(),
            &bundle.map.dependency_storages,
        ).map_err(|e| format!("{e}"))?;
    } else {
        let dump = root.join(".codex-local/install-98785-xml");
        if dump.is_dir() {
            assets.prepend_install_dump(&dump).map_err(|e| format!("{e}"))?;
        }
    }
    let build = bundle.build_startup_world(&assets).map_err(|e| format!("{e}"))?;
    let abi = load_abi(root.join(".codex-local/reports/galaxy-abi-98785.json")).map_err(|e| format!("{e}"))?;
    let run = build.run_partial_ticks(&bundle, &assets, &abi, through).map_err(|e| format!("{e}"))?;
    println!("compiled={} bytecode={} libs={} map_init={} leaves={:?} ticks={} blocker={:?}",
        run.compiled_functions, run.bytecode_bytes, run.script_libraries.len(), run.map_init_dispatched,
        run.loop_zero_leaves, run.ticks.len(), run.blocker);
    if let Some(last) = run.ticks.last() {
        let words = last["words"].as_object().map(|m| m.len()).unwrap_or(0);
        println!("last loop={:?} words={} state_missing={:?}", last["loop"], words, last["state"]["missingCrcWords"]);
    }
    Ok(())
}

fn main() {
    let handle = std::thread::Builder::new().stack_size(64 << 20).spawn(run).unwrap();
    if let Err(error) = handle.join().unwrap() {
        eprintln!("run failed: {error}");
        std::process::exit(1);
    }
}
