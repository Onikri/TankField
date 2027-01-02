#[cfg(windows)]
use hots_game_data::{discover_installation, AssetPath, AssetStorage, CascAssetStorage};
#[cfg(windows)]
use image_dds::{
    dds_from_image, dds_image_format, image_from_dds, ImageFormat, Mipmaps, Quality, Surface,
};
#[cfg(windows)]
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    env,
    error::Error,
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Cursor, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 8] = b"TFPACK01";
const VERSION: u32 = 1;

#[cfg(not(windows))]
fn main() {
    eprintln!("android-asset-pack must run on Windows with an installed HotS build");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    if let Err(error) = run() {
        eprintln!("[ANDROID-ASSETS] ERROR: {error}");
        std::process::exit(2);
    }
}

#[cfg(windows)]
fn run() -> Result<(), Box<dyn Error>> {
    let (manifest, output) = parse_options()?;
    let install = discover_installation()?;
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache_root = repo_root.join(".codex-local/cache/casc-index");
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, cache_root)?;

    let requested = read_manifest(&manifest)?;
    if requested.is_empty() {
        return Err(format!("asset manifest is empty: {}", manifest.display()).into());
    }

    let mut entries = Vec::new();
    let mut missing = Vec::new();
    for logical in requested {
        let path = AssetPath::new(&logical)?;
        if let Some(entry) = storage.catalog().get(&path) {
            entries.push((path, entry.content_key, entry.file_size));
        } else {
            missing.push(logical);
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "{} captured assets are missing from active HotS build; first: {}",
            missing.len(),
            missing
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into());
    }

    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let build_key = install.build().build_key.as_bytes();
    let index_len = 8_u64
        + 4
        + 4
        + build_key.len() as u64
        + 4
        + entries
            .iter()
            .map(|(path, _, _)| 4 + path.as_str().len() as u64 + 16 + 8 + 8)
            .sum::<u64>();

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = output.with_extension("pack.tmp");
    let mut file = File::create(&temporary)?;
    file.set_len(index_len)?;
    file.seek(SeekFrom::Start(index_len))?;
    let mut writer = BufWriter::new(file);
    let mut content_offsets = HashMap::<[u8; 16], (u64, u64)>::new();
    let mut written = BTreeMap::<[u8; 16], u64>::new();
    let mut source_bytes = 0_u64;
    let mut mobile_bytes = 0_u64;
    let mut resized_textures = 0_usize;
    for (index, (path, content_key, expected_size)) in entries.iter().enumerate() {
        if written.contains_key(content_key) {
            continue;
        }
        let blob = storage.open(path)?;
        if blob.len() as u64 != *expected_size {
            return Err(format!(
                "CASC size mismatch for {path}: catalog={expected_size} read={}",
                blob.len()
            )
            .into());
        }
        source_bytes += blob.len() as u64;
        let transformed = mobile_texture_payload(path.as_str(), blob.bytes());
        let payload = transformed.as_deref().unwrap_or(blob.bytes());
        if transformed.is_some() {
            resized_textures += 1;
        }
        let offset = writer.stream_position()?;
        writer.write_all(payload)?;
        let payload_len = payload.len() as u64;
        content_offsets.insert(*content_key, (offset, payload_len));
        written.insert(*content_key, payload_len);
        mobile_bytes += payload_len;
        if index % 250 == 0 {
            println!(
                "[ANDROID-ASSETS] {}/{} unique={} textures_resized={} source={} MiB mobile={} MiB",
                index + 1,
                entries.len(),
                written.len(),
                resized_textures,
                source_bytes / (1024 * 1024),
                mobile_bytes / (1024 * 1024),
            );
        }
    }
    writer.flush()?;
    let mut file = writer.into_inner()?;
    let next_offset = file.stream_position()?;
    file.seek(SeekFrom::Start(0))?;
    let mut writer = BufWriter::new(file);
    writer.write_all(MAGIC)?;
    writer.write_all(&VERSION.to_le_bytes())?;
    write_bytes(&mut writer, build_key)?;
    writer.write_all(&(entries.len() as u32).to_le_bytes())?;
    for (path, content_key, _) in &entries {
        write_bytes(&mut writer, path.as_str().as_bytes())?;
        writer.write_all(content_key)?;
        let (offset, len) = content_offsets[content_key];
        writer.write_all(&offset.to_le_bytes())?;
        writer.write_all(&len.to_le_bytes())?;
    }
    writer.flush()?;
    drop(writer);

    let actual_size = fs::metadata(&temporary)?.len();
    if actual_size != next_offset {
        return Err(format!(
            "offline asset pack size mismatch: expected={next_offset} actual={actual_size}"
        )
        .into());
    }
    if output.exists() {
        fs::remove_file(&output)?;
    }
    fs::rename(&temporary, &output)?;
    println!("[ANDROID-ASSETS] build={}", install.build().version);
    println!("[ANDROID-ASSETS] logical_paths={}", entries.len());
    println!("[ANDROID-ASSETS] unique_payloads={}", written.len());
    println!("[ANDROID-ASSETS] resized_textures={resized_textures}");
    println!("[ANDROID-ASSETS] source_bytes={source_bytes}");
    println!("[ANDROID-ASSETS] mobile_bytes={mobile_bytes}");
    println!("[ANDROID-ASSETS] output={}", output.display());
    println!("[ANDROID-ASSETS] bytes={actual_size}");
    Ok(())
}

#[cfg(windows)]
fn mobile_texture_payload(path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    if !path.ends_with(".dds") {
        return None;
    }
    let mut cursor = Cursor::new(bytes);
    let dds = image_dds::ddsfile::Dds::read(&mut cursor).ok()?;
    let surface = Surface::from_dds(&dds).ok()?;
    if surface.layers != 1 || surface.depth != 1 {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    let auxiliary = lower.contains("normal")
        || lower.contains("_norm")
        || lower.contains("_spec")
        || lower.contains("_emis")
        || lower.contains("emiss")
        || lower.contains("_ao.")
        || lower.contains("_ao_");
    // The legacy aapt used by cargo-apk has a signed 2 GiB archive ceiling.
    // 768px color maps remain crisp on a tablet viewport while leaving room
    // for all authored M3/M3A/XML data and the embedded StormMaps.
    let limit = if auxiliary { 512_u32 } else { 768_u32 };
    let longest = surface.width.max(surface.height);
    if longest <= limit {
        return None;
    }
    let scale = limit as f64 / longest as f64;
    let width = (((surface.width as f64 * scale).round() as u32).max(4) / 4) * 4;
    let height = (((surface.height as f64 * scale).round() as u32).max(4) / 4) * 4;
    let decoded = image_from_dds(&dds, 0).ok()?;
    let resized = image::imageops::resize(
        &decoded,
        width.max(4),
        height.max(4),
        image::imageops::FilterType::Triangle,
    );
    let original_format = dds_image_format(&dds).ok()?;
    let target_format = match original_format {
        ImageFormat::BC1RgbaUnorm => ImageFormat::BC1RgbaUnorm,
        ImageFormat::BC1RgbaUnormSrgb => ImageFormat::BC1RgbaUnormSrgb,
        ImageFormat::BC4RUnorm => ImageFormat::BC4RUnorm,
        ImageFormat::BC4RSnorm => ImageFormat::BC4RSnorm,
        ImageFormat::BC5RgUnorm => ImageFormat::BC5RgUnorm,
        ImageFormat::BC5RgSnorm => ImageFormat::BC5RgSnorm,
        ImageFormat::Rgba8UnormSrgb
        | ImageFormat::Bgra8UnormSrgb
        | ImageFormat::BC2RgbaUnormSrgb
        | ImageFormat::BC3RgbaUnormSrgb
        | ImageFormat::BC7RgbaUnormSrgb => ImageFormat::BC3RgbaUnormSrgb,
        _ => ImageFormat::BC3RgbaUnorm,
    };
    let mobile = dds_from_image(
        &resized,
        target_format,
        Quality::Fast,
        Mipmaps::GeneratedAutomatic,
    )
    .ok()?;
    let mut output = Vec::new();
    mobile.write(&mut output).ok()?;
    (output.len() < bytes.len()).then_some(output)
}

#[cfg(windows)]
fn parse_options() -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let mut manifest = None;
    let mut output = None;
    let mut args = env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--manifest" => manifest = Some(PathBuf::from(args.next().ok_or("--manifest value")?)),
            "--out" => output = Some(PathBuf::from(args.next().ok_or("--out value")?)),
            "--help" | "-h" => {
                println!("android-asset-pack --manifest asset-paths.txt --out tank-field-android-assets.pack");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    Ok((
        manifest.ok_or("--manifest is required")?,
        output.ok_or("--out is required")?,
    ))
}

#[cfg(windows)]
fn read_manifest(path: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let reader = BufReader::new(File::open(path)?);
    let mut paths = BTreeSet::new();
    for line in reader.lines() {
        let line = line?;
        let normalized = line
            .trim()
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_ascii_lowercase();
        if !normalized.is_empty() && !normalized.starts_with('#') {
            paths.insert(normalized);
        }
    }
    Ok(paths)
}

#[cfg(windows)]
fn write_bytes(writer: &mut impl Write, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let len = u32::try_from(bytes.len())?;
    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(bytes)?;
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
