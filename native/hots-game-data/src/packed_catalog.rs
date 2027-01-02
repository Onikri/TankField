//! Read-only logical asset storage used by packaged/mobile builds.
//!
//! The pack preserves authored CASC logical paths and content keys. Runtime
//! resolution therefore uses the same mount precedence as the Windows CASC
//! backend; only the byte source changes.

use crate::{AssetPath, AssetPathError, AssetStorage, Blob};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const MAGIC: &[u8; 8] = b"TFPACK01";
const VERSION: u32 = 1;

static CASC_READ_CALLS: AtomicU64 = AtomicU64::new(0);
static CASC_READ_BYTES: AtomicU64 = AtomicU64::new(0);
static CASC_CACHE_HITS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, Default)]
pub struct CascIoMetrics {
    pub read_calls: u64,
    pub read_bytes: u64,
    pub cache_hits: u64,
}

pub fn reset_casc_io_metrics() {
    CASC_READ_CALLS.store(0, Ordering::Relaxed);
    CASC_READ_BYTES.store(0, Ordering::Relaxed);
    CASC_CACHE_HITS.store(0, Ordering::Relaxed);
}

pub fn casc_io_metrics() -> CascIoMetrics {
    CascIoMetrics {
        read_calls: CASC_READ_CALLS.load(Ordering::Relaxed),
        read_bytes: CASC_READ_BYTES.load(Ordering::Relaxed),
        cache_hits: CASC_CACHE_HITS.load(Ordering::Relaxed),
    }
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub path: AssetPath,
    pub content_key: [u8; 16],
    pub encoded_key: [u8; 16],
    pub file_size: u64,
    pub locale_flags: u32,
    pub content_flags: u32,
}

pub struct AssetCatalog {
    build_key: String,
    entries: BTreeMap<AssetPath, CatalogEntry>,
    index_path: PathBuf,
}

impl AssetCatalog {
    pub fn get(&self, path: &AssetPath) -> Option<&CatalogEntry> {
        self.entries.get(path)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn build_key(&self) -> &str {
        &self.build_key
    }

    pub fn index_path(&self) -> &Path {
        &self.index_path
    }

    pub fn entries(&self) -> impl Iterator<Item = &CatalogEntry> {
        self.entries.values()
    }

    pub fn find_prefix<'a>(&'a self, prefix: &str) -> impl Iterator<Item = &'a CatalogEntry> + 'a {
        let prefix = prefix
            .trim()
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_ascii_lowercase();
        let start = AssetPath::new(&prefix).unwrap_or_else(|_| {
            AssetPath::new("invalid-catalog-prefix").expect("literal path is valid")
        });
        self.entries
            .range(start..)
            .map(|(_, entry)| entry)
            .take_while(move |entry| entry.path.as_str().starts_with(&prefix))
    }

    pub fn find_suffix<'a>(&'a self, suffix: &str) -> impl Iterator<Item = &'a CatalogEntry> + 'a {
        let suffix = suffix.replace('\\', "/").to_ascii_lowercase();
        self.entries
            .values()
            .filter(move |entry| entry.path.as_str().ends_with(&suffix))
    }

    pub fn find_contains<'a>(
        &'a self,
        needle: &str,
    ) -> impl Iterator<Item = &'a CatalogEntry> + 'a {
        let needle = needle.replace('\\', "/").to_ascii_lowercase();
        self.entries
            .values()
            .filter(move |entry| entry.path.as_str().contains(&needle))
    }

    pub fn resolve_virtual(&self, virtual_path: &str) -> Option<&CatalogEntry> {
        let virtual_path = virtual_path.replace('\\', "/").to_ascii_lowercase();
        if let Ok(exact) = AssetPath::new(&virtual_path) {
            if let Some(entry) = self.entries.get(&exact) {
                return Some(entry);
            }
        }
        const MOUNTS: &[&str] = &[
            "mods/heroesdata.stormmod/base.stormassets/",
            "mods/heroes.stormmod/base.stormassets/",
            "mods/heromods/",
            "mods/core.stormmod/base.stormassets/",
        ];
        for mount in MOUNTS {
            if let Ok(candidate) = AssetPath::new(format!("{mount}{virtual_path}")) {
                if let Some(entry) = self.entries.get(&candidate) {
                    return Some(entry);
                }
            }
        }
        let suffix = format!("/base.stormassets/{virtual_path}");
        self.entries
            .values()
            .find(|entry| entry.path.as_str().ends_with(&suffix))
    }
}

#[derive(Clone, Copy)]
struct PackedRange {
    offset: u64,
    len: usize,
}

enum PackSource {
    Embedded(&'static [u8]),
    #[cfg(target_os = "android")]
    AndroidAssets {
        manager_ptr: usize,
        chunks: Vec<AndroidChunk>,
    },
}

#[cfg(target_os = "android")]
struct AndroidChunk {
    name: std::ffi::CString,
    start: u64,
    len: u64,
}

pub struct CascAssetStorage {
    source: PackSource,
    catalog: AssetCatalog,
    ranges: HashMap<AssetPath, PackedRange>,
    virtual_mounts: Vec<String>,
    unique_virtual_assets: HashMap<String, Option<AssetPath>>,
    resident: Mutex<HashSet<[u8; 16]>>,
}

impl CascAssetStorage {
    pub fn from_pack(bytes: &'static [u8]) -> Result<Self, CatalogError> {
        Self::from_reader(
            std::io::Cursor::new(bytes),
            bytes.len() as u64,
            PackSource::Embedded(bytes),
            "embedded://tank-field-android-assets.pack",
        )
    }

    #[cfg(target_os = "android")]
    pub fn from_android_assets(manager: &ndk::asset::AssetManager) -> Result<Self, CatalogError> {
        let mut chunks = Vec::new();
        let mut total_len = 0_u64;
        for index in 0..128 {
            let name = std::ffi::CString::new(format!("tank-field-assets-{index}.mp3"))
                .expect("generated asset name");
            let Some(asset) = manager.open(&name) else {
                break;
            };
            let len = asset.length() as u64;
            chunks.push(AndroidChunk {
                name,
                start: total_len,
                len,
            });
            total_len = total_len.checked_add(len).ok_or(CatalogError::Invalid(
                "размер Android asset pack переполнен",
            ))?;
        }
        let first = chunks
            .first()
            .ok_or(CatalogError::Invalid("offline asset отсутствует в APK"))?;
        let asset = manager
            .open(&first.name)
            .ok_or(CatalogError::Invalid("offline asset отсутствует в APK"))?;
        Self::from_reader(
            asset,
            total_len,
            PackSource::AndroidAssets {
                manager_ptr: manager.ptr().as_ptr() as usize,
                chunks,
            },
            "apk-asset://tank-field-assets-*.mp3",
        )
    }

    fn from_reader(
        mut reader: impl Read,
        total_len: u64,
        source: PackSource,
        index_path: &str,
    ) -> Result<Self, CatalogError> {
        if read_exact_array::<8>(&mut reader)? != *MAGIC {
            return Err(CatalogError::Invalid(
                "неверная сигнатура offline asset pack",
            ));
        }
        if read_u32(&mut reader)? != VERSION {
            return Err(CatalogError::Invalid(
                "неподдерживаемая версия offline asset pack",
            ));
        }
        let build_key = read_string(&mut reader)?;
        let entry_count = read_u32(&mut reader)? as usize;
        let mut entries = BTreeMap::new();
        let mut ranges = HashMap::new();
        for _ in 0..entry_count {
            let path = AssetPath::new(read_string(&mut reader)?).map_err(CatalogError::Path)?;
            let content_key = read_exact_array::<16>(&mut reader)?;
            let offset = read_u64(&mut reader)?;
            let len = usize::try_from(read_u64(&mut reader)?)
                .map_err(|_| CatalogError::Invalid("размер asset pack не помещается в usize"))?;
            let end = offset
                .checked_add(len as u64)
                .ok_or(CatalogError::Invalid("переполнение диапазона asset pack"))?;
            if end > total_len {
                return Err(CatalogError::Invalid("диапазон asset pack выходит за файл"));
            }
            let entry = CatalogEntry {
                path: path.clone(),
                content_key,
                encoded_key: content_key,
                file_size: len as u64,
                locale_flags: 0,
                content_flags: 0,
            };
            entries.insert(path.clone(), entry);
            ranges.insert(path, PackedRange { offset, len });
        }
        let catalog = AssetCatalog {
            build_key,
            entries,
            index_path: PathBuf::from(index_path),
        };
        let unique_virtual_assets = build_unique_virtual_asset_index(&catalog);
        Ok(Self {
            source,
            catalog,
            ranges,
            virtual_mounts: Vec::new(),
            unique_virtual_assets,
            resident: Mutex::new(HashSet::new()),
        })
    }

    pub fn set_virtual_mounts<I, S>(&mut self, mounts: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut normalized = Vec::new();
        for mount in mounts {
            let mut mount = mount
                .as_ref()
                .trim()
                .replace('\\', "/")
                .trim_start_matches('/')
                .to_ascii_lowercase();
            if !mount.ends_with('/') {
                mount.push('/');
            }
            if !mount.is_empty() && !normalized.iter().any(|entry| entry == &mount) {
                normalized.push(mount);
            }
        }
        self.virtual_mounts = normalized;
    }

    pub fn virtual_mounts(&self) -> &[String] {
        &self.virtual_mounts
    }

    pub fn resolve_virtual(&self, virtual_path: &str) -> Option<&CatalogEntry> {
        let virtual_path = virtual_path
            .trim()
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_ascii_lowercase();
        for mount in self.virtual_mounts.iter().rev() {
            let Ok(candidate) = AssetPath::new(format!("{mount}{virtual_path}")) else {
                continue;
            };
            if let Some(entry) = self.catalog.get(&candidate) {
                return Some(entry);
            }
        }
        if let Ok(exact) = AssetPath::new(&virtual_path) {
            if let Some(entry) = self.catalog.get(&exact) {
                return Some(entry);
            }
        }
        let physical = self.unique_virtual_assets.get(&virtual_path)?.as_ref()?;
        self.catalog.get(physical)
    }

    pub fn catalog(&self) -> &AssetCatalog {
        &self.catalog
    }

    pub fn open_virtual(&self, virtual_path: &str) -> Result<Blob, CatalogError> {
        let path = self
            .resolve_virtual(virtual_path)
            .map(|entry| entry.path.clone())
            .ok_or_else(|| missing_path(virtual_path))?;
        self.open(&path)
    }
}

impl AssetStorage for CascAssetStorage {
    type Error = CatalogError;

    fn open(&self, path: &AssetPath) -> Result<Blob, Self::Error> {
        let entry = self
            .catalog
            .get(path)
            .ok_or_else(|| CatalogError::Missing(path.clone()))?;
        let range = self
            .ranges
            .get(path)
            .ok_or_else(|| CatalogError::Missing(path.clone()))?;
        let was_resident = !self
            .resident
            .lock()
            .expect("packed blob cache poisoned")
            .insert(entry.content_key);
        if was_resident {
            CASC_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        }
        let bytes = match &self.source {
            PackSource::Embedded(pack) => {
                let offset = usize::try_from(range.offset).map_err(|_| {
                    CatalogError::Invalid("offset asset pack не помещается в usize")
                })?;
                pack[offset..offset + range.len].to_vec()
            }
            #[cfg(target_os = "android")]
            PackSource::AndroidAssets {
                manager_ptr,
                chunks,
            } => {
                let pointer = std::ptr::NonNull::new(*manager_ptr as *mut _)
                    .ok_or(CatalogError::Invalid("Android AssetManager недоступен"))?;
                let manager = unsafe { ndk::asset::AssetManager::from_ptr(pointer) };
                let mut bytes = vec![0_u8; range.len];
                let mut source_offset = range.offset;
                let mut destination_offset = 0_usize;
                while destination_offset < bytes.len() {
                    let chunk = chunks
                        .iter()
                        .find(|chunk| {
                            source_offset >= chunk.start
                                && source_offset < chunk.start.saturating_add(chunk.len)
                        })
                        .ok_or(CatalogError::Invalid(
                            "диапазон отсутствует в сегментах APK",
                        ))?;
                    let local_offset = source_offset - chunk.start;
                    let available = usize::try_from(chunk.len - local_offset)
                        .unwrap_or(usize::MAX)
                        .min(bytes.len() - destination_offset);
                    let mut asset = manager.open(&chunk.name).ok_or(CatalogError::Invalid(
                        "offline asset невозможно открыть из APK",
                    ))?;
                    asset.seek(SeekFrom::Start(local_offset))?;
                    asset.read_exact(
                        &mut bytes[destination_offset..destination_offset + available],
                    )?;
                    destination_offset += available;
                    source_offset += available as u64;
                }
                bytes
            }
        };
        CASC_READ_CALLS.fetch_add(1, Ordering::Relaxed);
        CASC_READ_BYTES.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(Blob::from_casc_content_key(bytes, entry.content_key))
    }
}

fn missing_path(path: &str) -> CatalogError {
    CatalogError::Missing(
        AssetPath::new(path).unwrap_or_else(|_| AssetPath::new("invalid").expect("literal")),
    )
}

fn catalog_virtual_asset_key(path: &str) -> Option<String> {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    const ASSET_MARKER: &str = "/base.stormassets/";
    if let Some(index) = path.rfind(ASSET_MARKER) {
        return Some(path[index + ASSET_MARKER.len()..].to_owned());
    }
    if path.starts_with("assets/") {
        return Some(path);
    }
    const STORMMOD_MARKER: &str = ".stormmod/";
    let index = path.rfind(STORMMOD_MARKER)?;
    let suffix = &path[index + STORMMOD_MARKER.len()..];
    if suffix.starts_with("base.") {
        return None;
    }
    let visual = suffix.ends_with(".m3")
        || suffix.ends_with(".m3a")
        || suffix.ends_with(".dds")
        || suffix.ends_with(".lvl0");
    visual.then_some(suffix.to_owned())
}

fn build_unique_virtual_asset_index(catalog: &AssetCatalog) -> HashMap<String, Option<AssetPath>> {
    let mut index = HashMap::new();
    for entry in catalog.entries() {
        let Some(key) = catalog_virtual_asset_key(entry.path.as_str()) else {
            continue;
        };
        match index.entry(key) {
            std::collections::hash_map::Entry::Vacant(vacant) => {
                vacant.insert(Some(entry.path.clone()));
            }
            std::collections::hash_map::Entry::Occupied(mut occupied) => {
                let same_content = occupied
                    .get()
                    .as_ref()
                    .and_then(|path| catalog.get(path))
                    .is_some_and(|existing| existing.content_key == entry.content_key);
                if !same_content {
                    occupied.insert(None);
                }
            }
        }
    }
    index
}

fn read_exact_array<const N: usize>(reader: &mut impl Read) -> Result<[u8; N], CatalogError> {
    let mut bytes = [0_u8; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn read_u32(reader: &mut impl Read) -> Result<u32, CatalogError> {
    Ok(u32::from_le_bytes(read_exact_array::<4>(reader)?))
}

fn read_u64(reader: &mut impl Read) -> Result<u64, CatalogError> {
    Ok(u64::from_le_bytes(read_exact_array::<8>(reader)?))
}

fn read_string(reader: &mut impl Read) -> Result<String, CatalogError> {
    let len = read_u32(reader)? as usize;
    if len > 1_048_576 {
        return Err(CatalogError::Invalid(
            "строка индекса asset pack слишком длинная",
        ));
    }
    let mut bytes = vec![0_u8; len];
    reader.read_exact(&mut bytes)?;
    String::from_utf8(bytes)
        .map_err(|_| CatalogError::Invalid("строка индекса asset pack не UTF-8"))
}

#[derive(Debug)]
pub enum CatalogError {
    Io(io::Error),
    Path(AssetPathError),
    Missing(AssetPath),
    Invalid(&'static str),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::Path(error) => error.fmt(formatter),
            Self::Missing(path) => write!(formatter, "ассет {path} отсутствует в offline pack"),
            Self::Invalid(reason) => write!(formatter, "повреждённый offline asset pack: {reason}"),
        }
    }
}

impl std::error::Error for CatalogError {}

impl From<io::Error> for CatalogError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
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
