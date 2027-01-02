use hots_game_data::{discover_installation, locate_stormmap, AssetStorage, CascAssetStorage};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Profile {
    Core,
    Render,
    All,
}

impl Profile {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value.to_ascii_lowercase().as_str() {
            "core" | "renderer-core" => Ok(Self::Core),
            "render" | "renderer" | "all-render" => Ok(Self::Render),
            "all" | "everything" => Ok(Self::All),
            other => Err(format!("unknown profile: {other}; expected core, render, or all").into()),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Render => "render",
            Self::All => "all",
        }
    }
}

#[derive(Debug)]
struct Options {
    profile: Profile,
    out: Option<PathBuf>,
    prefix: Option<String>,
    max_files: usize,
    no_map: bool,
}

#[derive(Serialize)]
struct ExportSummary {
    generated_unix: u64,
    install: String,
    build_version: String,
    build_key: String,
    profile: String,
    prefix: Option<String>,
    indexed_paths: usize,
    selected_files: usize,
    exported_files: usize,
    failed_files: usize,
    selected_bytes: u64,
    exported_bytes: u64,
    cursed_hollow_copied: bool,
    output_dir: String,
    extension_counts: BTreeMap<String, u64>,
    extension_bytes: BTreeMap<String, u64>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("[hots-casc-export] ERROR: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = parse_options()?;
    let install = discover_installation()?;
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let cache_root = repo_root.join(".codex-local/cache/casc-index");
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)?;

    let generated_unix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let out_dir = options.out.unwrap_or_else(|| {
        repo_root.join("hots-render-corpus").join(format!(
            "{}-{}",
            options.profile.as_str(),
            generated_unix
        ))
    });
    fs::create_dir_all(&out_dir)?;

    println!("[hots-casc-export] install={}", install.root().display());
    println!("[hots-casc-export] build={}", install.build().version);
    println!("[hots-casc-export] profile={}", options.profile.as_str());
    println!("[hots-casc-export] indexed={}", storage.catalog().len());
    println!("[hots-casc-export] output={}", out_dir.display());

    let mut manifest = BufWriter::new(File::create(out_dir.join("manifest.csv"))?);
    writeln!(manifest, "logical_path,exported_path,size,status,error")?;

    let normalized_prefix = options.prefix.as_ref().map(|value| {
        value
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_ascii_lowercase()
    });

    let selected = storage
        .catalog()
        .entries()
        .filter(|entry| {
            let path = entry.path.as_str();
            profile_includes(options.profile, path)
                && normalized_prefix
                    .as_ref()
                    .map(|prefix| path.starts_with(prefix))
                    .unwrap_or(true)
        })
        .map(|entry| (entry.path.clone(), entry.file_size))
        .collect::<Vec<_>>();

    let selected_files = if options.max_files == 0 {
        selected.len()
    } else {
        selected.len().min(options.max_files)
    };
    let selected_bytes = selected
        .iter()
        .take(selected_files)
        .map(|(_, size)| *size)
        .sum::<u64>();

    println!(
        "[hots-casc-export] selected={} selected_bytes={} MiB",
        selected_files,
        selected_bytes / (1024 * 1024)
    );

    let mut exported_files = 0usize;
    let mut failed_files = 0usize;
    let mut exported_bytes = 0u64;
    let mut extension_counts = BTreeMap::<String, u64>::new();
    let mut extension_bytes = BTreeMap::<String, u64>::new();

    for (index, (path, expected_size)) in selected.into_iter().take(selected_files).enumerate() {
        if index % 250 == 0 || index + 1 == selected_files {
            println!(
                "[hots-casc-export] {}/{} exported={} failed={} {} MiB",
                index + 1,
                selected_files,
                exported_files,
                failed_files,
                exported_bytes / (1024 * 1024)
            );
        }

        let logical = path.as_str();
        let relative = safe_relative_path(logical);
        let destination = out_dir.join("files").join(&relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }

        match storage.open(&path) {
            Ok(blob) => match fs::write(&destination, blob.bytes()) {
                Ok(()) => {
                    exported_files += 1;
                    exported_bytes = exported_bytes.saturating_add(blob.len() as u64);
                    let ext = extension(logical);
                    *extension_counts.entry(ext.clone()).or_default() += 1;
                    *extension_bytes.entry(ext).or_default() += blob.len() as u64;
                    writeln!(
                        manifest,
                        "\"{}\",\"{}\",{},ok,",
                        csv_escape(logical),
                        csv_escape(&relative.to_string_lossy()),
                        blob.len()
                    )?;
                }
                Err(error) => {
                    failed_files += 1;
                    writeln!(
                        manifest,
                        "\"{}\",\"{}\",{},write-error,\"{}\"",
                        csv_escape(logical),
                        csv_escape(&relative.to_string_lossy()),
                        expected_size,
                        csv_escape(&error.to_string())
                    )?;
                }
            },
            Err(error) => {
                failed_files += 1;
                writeln!(
                    manifest,
                    "\"{}\",\"{}\",{},open-error,\"{}\"",
                    csv_escape(logical),
                    csv_escape(&relative.to_string_lossy()),
                    expected_size,
                    csv_escape(&error.to_string())
                )?;
            }
        }
    }
    manifest.flush()?;

    let mut cursed_hollow_copied = false;
    if !options.no_map {
        if let Ok(map_path) = locate_stormmap(install.root(), "Cursed.Hollow.stormmap") {
            let map_out = out_dir.join("external").join("Cursed.Hollow.stormmap");
            if let Some(parent) = map_out.parent() {
                fs::create_dir_all(parent)?;
            }
            match fs::copy(&map_path, &map_out) {
                Ok(bytes) => {
                    cursed_hollow_copied = true;
                    println!(
                        "[hots-casc-export] copied Cursed.Hollow.stormmap={} ({} MiB)",
                        map_path.display(),
                        bytes / (1024 * 1024)
                    );
                }
                Err(error) => eprintln!(
                    "[hots-casc-export] WARN: could not copy {}: {}",
                    map_path.display(),
                    error
                ),
            }
        } else {
            eprintln!("[hots-casc-export] WARN: Cursed.Hollow.stormmap was not found");
        }
    }

    let summary = ExportSummary {
        generated_unix,
        install: install.root().display().to_string(),
        build_version: install.build().version.clone(),
        build_key: install.build().build_key.clone(),
        profile: options.profile.as_str().to_string(),
        prefix: normalized_prefix,
        indexed_paths: storage.catalog().len(),
        selected_files,
        exported_files,
        failed_files,
        selected_bytes,
        exported_bytes,
        cursed_hollow_copied,
        output_dir: out_dir.display().to_string(),
        extension_counts,
        extension_bytes,
    };
    fs::write(
        out_dir.join("summary.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;

    println!("[hots-casc-export] DONE");
    println!("[hots-casc-export] exported_files={exported_files}");
    println!("[hots-casc-export] failed_files={failed_files}");
    println!("[hots-casc-export] exported_bytes={exported_bytes}");
    println!("[hots-casc-export] output={}", out_dir.display());
    Ok(())
}

fn parse_options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        profile: Profile::Core,
        out: None,
        prefix: None,
        max_files: 0,
        no_map: false,
    };

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" => {
                options.profile = Profile::parse(&args.next().ok_or("--profile requires value")?)?
            }
            "--out" => options.out = Some(PathBuf::from(args.next().ok_or("--out requires path")?)),
            "--prefix" => options.prefix = Some(args.next().ok_or("--prefix requires path")?),
            "--max-files" => {
                options.max_files = args.next().ok_or("--max-files requires number")?.parse()?
            }
            "--no-map" => options.no_map = true,
            "--help" | "-h" => {
                println!("hots-casc-export --profile core|render|all [--out DIR] [--prefix PATH] [--max-files N] [--no-map]");
                println!();
                println!(
                    "core   = shaders, compiled effects, XML/GameData, layouts/styles/text configs"
                );
                println!("render = core + every M3/M3A + DDS/TGA/PNG texture");
                println!("all    = every logical CASC file, including audio/video");
                std::process::exit(0);
            }
            unknown => return Err(format!("unknown argument: {unknown}").into()),
        }
    }
    Ok(options)
}

fn profile_includes(profile: Profile, path: &str) -> bool {
    if profile == Profile::All {
        return true;
    }

    let ext = extension(path);
    let core = matches!(
        ext.as_str(),
        ".fx"
            | ".fxa"
            | ".fxe"
            | ".xml"
            | ".txt"
            | ".bin"
            | ".db"
            | ".hash"
            | ".lst"
            | ".version"
            | ".stormlayout"
            | ".stormstyle"
            | ".stormcomponents"
            | ".stormcutscene"
            | ".triggerlib"
            | ".galaxy"
            | ".aitree"
            | ".s2ml"
    );
    if core {
        return true;
    }
    profile == Profile::Render
        && matches!(
            ext.as_str(),
            ".m3" | ".m3a" | ".m3h" | ".dds" | ".tga" | ".png"
        )
}

fn extension(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.rfind('.')
        .map(|index| file[index..].to_ascii_lowercase())
        .unwrap_or_else(|| "<none>".to_string())
}

fn safe_relative_path(logical: &str) -> PathBuf {
    let mut result = PathBuf::new();
    for raw in logical.replace('\\', "/").split('/') {
        if raw.is_empty() || raw == "." || raw == ".." {
            continue;
        }
        let mut segment = String::with_capacity(raw.len());
        for ch in raw.chars() {
            if matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') || ch.is_control() {
                segment.push('_');
            } else {
                segment.push(ch);
            }
        }
        while segment.ends_with(' ') || segment.ends_with('.') {
            segment.pop();
        }
        if segment.is_empty() {
            segment.push('_');
        }
        result.push(segment);
    }
    result
}

fn csv_escape(value: &str) -> String {
    value.replace('"', "\"\"")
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
