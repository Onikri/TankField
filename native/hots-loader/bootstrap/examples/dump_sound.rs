//! Dump the current ScriptCatalog Sound link order from the CASC install metadata.
use hots_bootstrap::*;
use hots_formats::stormreplay::SchemaPolicy;
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stem = args.get(0).map(String::as_str).unwrap_or("eternal");
    let root = repo_root();
    let replay_path = root.join(format!(".codex-local/sim-host/replay_{stem}.StormReplay"));
    let fixture = root.join(".codex-local/reports/galaxy-stock-fixture.json");
    let bundle = MatchBundle::open(&replay_path, &default_schema_path(), None, SchemaPolicy::CompatibilityProbe)?;
    let mut assets = CatalogAssets::from_fixture(&fixture, &format!("replay_{stem}"))?;
    let view = root.join(".codex-local/casc-98785-view");
    assets.load_install_from_casc(
        &view,
        "4e1fa2fae363e4c561fa8b038970389b",
        BUILD,
        bundle.map.map_storage.as_ref(),
        &bundle.map.dependency_storages,
    )?;
    let order = assets.install_catalog_link_order.as_ref().expect("link order");
    let dump = order.dump();
    for (name, links, reason) in &dump {
        if *name == "Sound" {
            eprintln!("Sound links={} reason={:?}", links.len(), reason);
            for (i, l) in links.iter().enumerate() {
                if l.as_ref() == "RexxarBase_Misha_FocusPoint" {
                    eprintln!("probe_index=Some({i})");
                }
            }
            eprintln!("known_index={:?}", order.dump().iter().find(|d| d.0 == "Sound").map(|d| {
                let prefix = d.1.len();
                (prefix, None::<u32>)
            }));
            let mut file = std::io::BufWriter::new(std::fs::File::create(root.join(".codex-local/port/host_work/loader/crcw_c/current_sound.txt"))?);
            for l in links {
                writeln!(file, "{l}")?;
            }
        }
    }
    Ok(())
}
