#[cfg(not(windows))]
fn main() {
    eprintln!(
        "dump-retail-shaders is Windows-only because HotS logical CASC enumeration uses CascLib"
    );
    std::process::exit(1);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match windows::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[ERROR] {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
mod windows {
    use hots_game_data::{discover_installation, AssetPath, AssetStorage, CascAssetStorage};
    use serde::Serialize;
    use std::{
        env,
        error::Error,
        fs,
        path::{Path, PathBuf},
    };

    const EXPECTED_INDEX_FX_COUNT: usize = 84;
    const CORE_SHADER_PREFIX: &str = "mods/core.stormmod/base.stormdata/shaders/";

    const FOCUS_FILES: &[&str] = &[
        "common.fx",
        "shadersystem.fx",
        "materialdefines.fx",
        "particle.fx",
        "ribbon.fx",
        "ribbonparticlecommon.fx",
        "model.fx",
        "psmaterial.fx",
        "psmaterialdefines.fx",
        "psmateriallayer.fx",
        "psmateriallayercolor.fx",
        "psdisplacement.fx",
        "psreflection.fx",
        "pslighting.fx",
        "psmainshading.fx",
        "lighting.fx",
        "lightingmodels.fx",
        "lighttypes.fx",
        "water.fx",
        "hdr.fx",
        "pspostprocess.fx",
        "pstonemap.fx",
        "psuvmapping.fx",
        "vsuvmapping.fx",
        "vslighting.fx",
        "vsemitters.fx",
    ];

    #[derive(Serialize)]
    struct Manifest {
        format: &'static str,
        game_root: String,
        game_version: String,
        branch: String,
        product: String,
        build_key: String,
        catalog_records: usize,
        fx_files: usize,
        core_shader_fx_files: usize,
        expected_fx_count_from_2026_08_14_index: usize,
        expected_count_matches: bool,
        focus_files_found: usize,
        focus_files_missing: Vec<String>,
        files: Vec<FileRecord>,
    }

    #[derive(Serialize)]
    struct FileRecord {
        logical_path: String,
        bytes: usize,
        catalog_bytes: u64,
        sha256: String,
        locale_flags: u32,
        content_flags: u32,
        core_shader: bool,
        focus: bool,
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let output = parse_output()?;
        fs::create_dir_all(&output)?;

        let install = discover_installation()?;
        let cache_root = env::var_os("HOTS_CASC_INDEX_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| output.join("_casc_index"));
        fs::create_dir_all(&cache_root)?;

        println!("[INFO] HotS root: {}", install.root().display());
        println!("[INFO] HotS version: {}", install.build().version);
        println!("[INFO] Build key: {}", install.build().build_key);
        println!("[INFO] CASC index cache: {}", cache_root.display());
        println!("[INFO] Opening logical CASC catalog...");

        let storage =
            CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)?;

        println!("[INFO] Catalog records: {}", storage.catalog().len());

        let mut entries = storage
            .catalog()
            .entries()
            .filter(|entry| entry.path.as_str().ends_with(".fx"))
            .map(|entry| {
                (
                    entry.path.clone(),
                    entry.file_size,
                    entry.locale_flags,
                    entry.content_flags,
                )
            })
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| left.0.cmp(&right.0));

        if entries.is_empty() {
            return Err("CASC catalog contains no .fx files".into());
        }

        let casc_root = output.join("casc");
        let focus_root = output.join("focus");
        fs::create_dir_all(&casc_root)?;
        fs::create_dir_all(&focus_root)?;

        let mut records = Vec::with_capacity(entries.len());
        let mut focus_found = std::collections::BTreeSet::<String>::new();
        let mut core_count = 0usize;

        for (index, (logical_path, catalog_bytes, locale_flags, content_flags)) in
            entries.into_iter().enumerate()
        {
            let path_text = logical_path.as_str();
            let core_shader = path_text.starts_with(CORE_SHADER_PREFIX);
            if core_shader {
                core_count += 1;
            }
            let file_name = path_text.rsplit('/').next().unwrap_or(path_text);
            let focus = core_shader && FOCUS_FILES.contains(&file_name);

            print!("[DUMP {}/?] {} ... ", index + 1, path_text);
            let blob = storage.open(&logical_path)?;
            let bytes = blob.bytes();
            let destination = join_logical_path(&casc_root, &logical_path);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&destination, bytes)?;

            if focus {
                fs::write(focus_root.join(file_name), bytes)?;
                focus_found.insert(file_name.to_owned());
            }

            let sha256 = format!("{:?}", blob.id());
            if bytes.len() as u64 != catalog_bytes {
                println!(
                    "OK ({} bytes; catalog said {} bytes; SHA256={})",
                    bytes.len(),
                    catalog_bytes,
                    sha256
                );
            } else {
                println!("OK ({} bytes)", bytes.len());
            }

            records.push(FileRecord {
                logical_path: path_text.to_owned(),
                bytes: bytes.len(),
                catalog_bytes,
                sha256,
                locale_flags,
                content_flags,
                core_shader,
                focus,
            });
        }

        let missing_focus = FOCUS_FILES
            .iter()
            .filter(|name| !focus_found.contains(**name))
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();

        let manifest = Manifest {
            format: "hots-retail-fx-dump-v1",
            game_root: install.root().display().to_string(),
            game_version: install.build().version.clone(),
            branch: install.build().branch.clone(),
            product: install.build().product.clone(),
            build_key: install.build().build_key.clone(),
            catalog_records: storage.catalog().len(),
            fx_files: records.len(),
            core_shader_fx_files: core_count,
            expected_fx_count_from_2026_08_14_index: EXPECTED_INDEX_FX_COUNT,
            expected_count_matches: core_count == EXPECTED_INDEX_FX_COUNT,
            focus_files_found: focus_found.len(),
            focus_files_missing: missing_focus,
            files: records,
        };

        fs::write(
            output.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        write_tsv(&output.join("manifest.tsv"), &manifest)?;
        write_summary(&output.join("SUMMARY_FOR_CHATGPT.txt"), &manifest)?;

        println!();
        println!("[OK] Extracted {} .fx file(s).", manifest.fx_files);
        println!(
            "[OK] Core shader .fx files: {}.",
            manifest.core_shader_fx_files
        );
        println!(
            "[OK] Focus shaders: {}/{}.",
            manifest.focus_files_found,
            FOCUS_FILES.len()
        );
        if !manifest.focus_files_missing.is_empty() {
            println!(
                "[WARN] Missing focus shaders: {}",
                manifest.focus_files_missing.join(", ")
            );
        }
        if manifest.expected_count_matches {
            println!(
                "[OK] Core shader count matches the previous inventory: {}.",
                EXPECTED_INDEX_FX_COUNT
            );
        } else {
            println!(
                "[WARN] Core shader count changed: current={} previous_index={}.",
                manifest.core_shader_fx_files, EXPECTED_INDEX_FX_COUNT
            );
        }
        println!("[OK] Output: {}", output.display());
        Ok(())
    }

    fn parse_output() -> Result<PathBuf, Box<dyn Error>> {
        let mut args = env::args().skip(1);
        let mut output = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--output" | "-o" => {
                    output = Some(PathBuf::from(
                        args.next().ok_or("--output requires a directory")?,
                    ));
                }
                "--help" | "-h" => {
                    println!(
                        "usage: dump-retail-shaders --output D:\\hots_retail_shaders\\current"
                    );
                    std::process::exit(0);
                }
                unknown => return Err(format!("unknown argument: {unknown}").into()),
            }
        }
        Ok(output.unwrap_or_else(|| PathBuf::from(r"D:\hots_retail_shaders\current")))
    }

    fn join_logical_path(root: &Path, logical_path: &AssetPath) -> PathBuf {
        let mut result = root.to_path_buf();
        for component in logical_path.as_str().split('/') {
            result.push(component);
        }
        result
    }

    fn write_tsv(path: &Path, manifest: &Manifest) -> Result<(), Box<dyn Error>> {
        let mut text = String::from(
            "logical_path\tbytes\tcatalog_bytes\tsha256\tlocale_flags\tcontent_flags\tcore_shader\tfocus\n",
        );
        for file in &manifest.files {
            use std::fmt::Write as _;
            writeln!(
                text,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                file.logical_path,
                file.bytes,
                file.catalog_bytes,
                file.sha256,
                file.locale_flags,
                file.content_flags,
                file.core_shader,
                file.focus
            )?;
        }
        fs::write(path, text)?;
        Ok(())
    }

    fn write_summary(path: &Path, manifest: &Manifest) -> Result<(), Box<dyn Error>> {
        let mut text = String::new();
        use std::fmt::Write as _;
        writeln!(text, "HotS retail shader dump")?;
        writeln!(text, "=======================")?;
        writeln!(text, "game_version={}", manifest.game_version)?;
        writeln!(text, "branch={}", manifest.branch)?;
        writeln!(text, "product={}", manifest.product)?;
        writeln!(text, "build_key={}", manifest.build_key)?;
        writeln!(text, "game_root={}", manifest.game_root)?;
        writeln!(text, "catalog_records={}", manifest.catalog_records)?;
        writeln!(text, "fx_files={}", manifest.fx_files)?;
        writeln!(
            text,
            "core_shader_fx_files={}",
            manifest.core_shader_fx_files
        )?;
        writeln!(
            text,
            "previous_inventory_core_fx={}",
            manifest.expected_fx_count_from_2026_08_14_index
        )?;
        writeln!(text, "count_matches={}", manifest.expected_count_matches)?;
        writeln!(text, "focus_files_found={}", manifest.focus_files_found)?;
        if manifest.focus_files_missing.is_empty() {
            writeln!(text, "focus_files_missing=<none>")?;
        } else {
            writeln!(
                text,
                "focus_files_missing={}",
                manifest.focus_files_missing.join(",")
            )?;
        }
        writeln!(text)?;
        writeln!(
            text,
            "Upload the generated hots-retail-shaders.zip to ChatGPT."
        )?;
        writeln!(
            text,
            "The focus/ folder contains the renderer files to inspect first."
        )?;
        fs::write(path, text)?;
        Ok(())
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
