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
