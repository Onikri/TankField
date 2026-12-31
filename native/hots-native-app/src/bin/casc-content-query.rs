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
