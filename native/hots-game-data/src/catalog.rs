use crate::{
    AssetPath, AssetPathError, AssetStorage, Blob, BlobId, CascFileRecord, CascLibError,
    LogicalCascStorage,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};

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

const MAGIC: &[u8; 8] = b"HOTSIDX1";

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

/// On another person's computer the index is kept packed: 15 MB instead of 51, for a third of a second at the start.
const PACKED: bool = cfg!(feature = "standalone");

impl AssetCatalog {
    pub fn load_or_build(
        storage: &LogicalCascStorage,
        build_key: &str,
        cache_root: impl AsRef<Path>,
    ) -> Result<Self, CatalogError> {
        let cache_root = cache_root.as_ref();
        fs::create_dir_all(cache_root).map_err(CatalogError::Io)?;
        let safe_key = build_key
            .chars()
            .filter(|character| character.is_ascii_hexdigit())
            .collect::<String>();
        let index_path = cache_root.join(format!("hots-{safe_key}.{}", if PACKED { "idz" } else { "idx" }));
        if index_path.is_file() {
            if let Ok(catalog) = Self::read(&index_path, build_key) {
                return Ok(catalog);
            }
        }
        let records = storage.enumerate().map_err(CatalogError::Casc)?;
        let entries = records
            .into_iter()
            .filter(|record| record.available)
            .map(|record| (record.logical_path.clone(), from_record(record)))
            .collect::<BTreeMap<_, _>>();
        let catalog = Self {
            build_key: build_key.to_owned(),
            entries,
            index_path,
        };
        catalog.write()?;
        Ok(catalog)
    }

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

    /// Iterates the persisted metadata index only. The returned entries do not
    /// open or decompress CASC payloads, so callers can build dependency/state
    /// registries in one pass without copying game assets.
    pub fn entries(&self) -> impl Iterator<Item = &CatalogEntry> {
        self.entries.values()
    }

    /// Iterates one normalized logical-path prefix by seeking directly into
    /// the persisted BTree index. Scene loading previously scanned all CASC
    /// metadata for every active mod scope, multiplying work by the number of
    /// dependencies even though paths are already sorted.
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

    /// Searches the persisted metadata catalog without touching the CASC
    /// archive payloads. This is intended for diagnostics and dependency
    /// discovery; runtime loading should resolve exact virtual paths.
    pub fn find_contains<'a>(
        &'a self,
        needle: &str,
    ) -> impl Iterator<Item = &'a CatalogEntry> + 'a {
        let needle = needle.replace('\\', "/").to_ascii_lowercase();
        self.entries
            .values()
            .filter(move |entry| entry.path.as_str().contains(&needle))
    }

    /// Resolves an authored virtual asset path using the game's mod mount
    /// precedence. The exact indexed path is returned; no filesystem copy is
    /// created and no suffix-wide archive scan is repeated after catalog load.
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
        // DLC/hero mods add one directory between `mods/` and
        // `base.stormassets`. The BTreeMap-backed suffix lookup is metadata
        // only and used solely as a final resolver fallback.
        let suffix = format!("/base.stormassets/{virtual_path}");
        self.entries
            .values()
            .find(|entry| entry.path.as_str().ends_with(&suffix))
    }

    fn write(&self) -> Result<(), CatalogError> {
        let temporary = self.index_path.with_extension("idx.tmp");
        let file = fs::File::create(&temporary).map_err(CatalogError::Io)?;
        let mut writer: Box<dyn Write> = if PACKED {
            Box::new(io::BufWriter::new(flate2::write::ZlibEncoder::new(file, flate2::Compression::fast())))
        } else {
            Box::new(io::BufWriter::new(file))
        };
        writer.write_all(MAGIC).map_err(CatalogError::Io)?;
        write_bytes(&mut writer, self.build_key.as_bytes())?;
        writer
            .write_all(&(self.entries.len() as u64).to_le_bytes())
            .map_err(CatalogError::Io)?;
        for entry in self.entries.values() {
            write_bytes(&mut writer, entry.path.as_str().as_bytes())?;
            writer
                .write_all(&entry.content_key)
                .map_err(CatalogError::Io)?;
            writer
                .write_all(&entry.encoded_key)
                .map_err(CatalogError::Io)?;
            writer
                .write_all(&entry.file_size.to_le_bytes())
                .map_err(CatalogError::Io)?;
            writer
                .write_all(&entry.locale_flags.to_le_bytes())
                .map_err(CatalogError::Io)?;
            writer
                .write_all(&entry.content_flags.to_le_bytes())
                .map_err(CatalogError::Io)?;
        }
        writer.flush().map_err(CatalogError::Io)?;
        drop(writer);
        fs::rename(&temporary, &self.index_path).map_err(CatalogError::Io)
    }

    fn read(index_path: &Path, expected_build_key: &str) -> Result<Self, CatalogError> {
        let file = fs::File::open(index_path).map_err(CatalogError::Io)?;
        let mut reader: Box<dyn Read> = if PACKED {
            Box::new(io::BufReader::with_capacity(1 << 16, flate2::read::ZlibDecoder::new(file)))
        } else {
            Box::new(io::BufReader::new(file))
        };
        let mut magic = [0_u8; 8];
        reader.read_exact(&mut magic).map_err(CatalogError::Io)?;
        if &magic != MAGIC {
            return Err(CatalogError::Invalid("неверная сигнатура"));
        }
        let build_key = String::from_utf8(read_bytes(&mut reader)?)
            .map_err(|_| CatalogError::Invalid("build key не UTF-8"))?;
        if build_key != expected_build_key {
            return Err(CatalogError::Invalid("индекс принадлежит другому билду"));
        }
        let count = read_u64(&mut reader)?;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let path = AssetPath::new(
                String::from_utf8(read_bytes(&mut reader)?)
                    .map_err(|_| CatalogError::Invalid("путь не UTF-8"))?,
            )
            .map_err(CatalogError::Path)?;
            let mut content_key = [0_u8; 16];
            let mut encoded_key = [0_u8; 16];
            reader
                .read_exact(&mut content_key)
                .map_err(CatalogError::Io)?;
            reader
                .read_exact(&mut encoded_key)
                .map_err(CatalogError::Io)?;
            let file_size = read_u64(&mut reader)?;
            let locale_flags = read_u32(&mut reader)?;
            let content_flags = read_u32(&mut reader)?;
            let entry = CatalogEntry {
                path: path.clone(),
                content_key,
                encoded_key,
                file_size,
                locale_flags,
                content_flags,
            };
            entries.insert(path, entry);
        }
        Ok(Self {
            build_key,
            entries,
            index_path: index_path.to_path_buf(),
        })
    }
}

pub struct CascAssetStorage {
    storage: LogicalCascStorage,
    catalog: AssetCatalog,
    resident: Mutex<ResidentBlobCache>,
    // Per-instance mount overlay. A SceneResources load owns one CASC storage,
    // so the active StormMap can install exactly its dependency/map asset
    // mounts without contaminating another battleground.
    virtual_mounts: Vec<String>,
    // O(1) last-resort virtual lookup built once from the persisted CASC index.
    // Some(path) means the authored virtual path is globally unambiguous (or
    // every duplicate has the same content key); None means ambiguous.
    unique_virtual_assets: HashMap<String, Option<AssetPath>>,
    // Exact successful reads are recorded for deterministic offline/mobile
    // asset capture. This is metadata-only and does not retain payload bytes.
    accessed_paths: Mutex<BTreeSet<AssetPath>>,
}

// Keep the small metadata/model blobs which are repeatedly traversed by the
// catalog, actor graph and M3A resolver strongly resident. The previous Weak
// cache lost every entry as soon as the immediate parser dropped its Blob;
// consequently a Braxis load performed thousands of duplicate random CASC
// reads and reported resident_hits=0. DDS payloads stay in the dedicated GPU
// texture cache and are deliberately excluded so this cache cannot duplicate
// hundreds of MiB of texture memory.
const RESIDENT_CACHE_MAX_BYTES: usize = 192 * 1024 * 1024;
const RESIDENT_CACHE_MAX_ENTRY_BYTES: u64 = 8 * 1024 * 1024;

struct ResidentBlobEntry {
    id: BlobId,
    bytes: Arc<[u8]>,
    last_use: u64,
}

struct ResidentBlobCache {
    entries: HashMap<[u8; 16], ResidentBlobEntry>,
    bytes: usize,
    clock: u64,
}

impl ResidentBlobCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            clock: 1,
        }
    }

    fn get(&mut self, key: &[u8; 16]) -> Option<(BlobId, Arc<[u8]>)> {
        let entry = self.entries.get_mut(key)?;
        self.clock = self.clock.wrapping_add(1).max(1);
        entry.last_use = self.clock;
        Some((entry.id, Arc::clone(&entry.bytes)))
    }

    fn insert(&mut self, key: [u8; 16], id: BlobId, bytes: Arc<[u8]>) {
        let entry_bytes = bytes.len();
        if entry_bytes > RESIDENT_CACHE_MAX_BYTES {
            return;
        }
        self.clock = self.clock.wrapping_add(1).max(1);
        if let Some(old) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.bytes.len());
        }
        self.bytes = self.bytes.saturating_add(entry_bytes);
        self.entries.insert(
            key,
            ResidentBlobEntry {
                id,
                bytes,
                last_use: self.clock,
            },
        );
        while self.bytes > RESIDENT_CACHE_MAX_BYTES {
            let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_use)
                .map(|(key, _)| *key)
            else {
                break;
            };
            if let Some(oldest) = self.entries.remove(&oldest_key) {
                self.bytes = self.bytes.saturating_sub(oldest.bytes.len());
            }
        }
    }
}

fn retain_resident_blob(path: &AssetPath, file_size: u64) -> bool {
    if file_size > RESIDENT_CACHE_MAX_ENTRY_BYTES {
        return false;
    }
    // AssetPath is normalized to lower-case forward-slash form at creation.
    // Avoid allocating a second String for every CASC read.
    let path = path.as_str();
    path.ends_with(".xml") || path.ends_with(".m3") || path.ends_with(".m3a")
}

fn catalog_virtual_asset_key(path: &str) -> Option<&str> {
    // Catalog entries already contain normalized AssetPath values. Returning
    // a slice means the 400k-entry index pass only allocates for actual visual
    // keys instead of normalizing every complete logical path again.
    const ASSET_MARKER: &str = "/base.stormassets/";
    if let Some(index) = path.rfind(ASSET_MARKER) {
        return Some(&path[index + ASSET_MARKER.len()..]);
    }
    if path.starts_with("assets/") {
        return Some(path);
    }

    // Some battleground StormMods ship visual resources directly at the
    // StormMod root. Index only visual payloads; Base.StormData catalogs are
    // not virtual model/texture assets.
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
    visual.then_some(suffix)
}

fn build_unique_virtual_asset_index(catalog: &AssetCatalog) -> HashMap<String, Option<AssetPath>> {
    let mut index = HashMap::<String, Option<AssetPath>>::new();
    for entry in catalog.entries() {
        let Some(key) = catalog_virtual_asset_key(entry.path.as_str()) else {
            continue;
        };
        match index.entry(key.to_owned()) {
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

impl CascAssetStorage {
    pub fn open(
        game_root: impl AsRef<Path>,
        build_key: &str,
        cache_root: impl AsRef<Path>,
    ) -> Result<Self, CatalogError> {
        let storage = LogicalCascStorage::open(game_root).map_err(CatalogError::Casc)?;
        let catalog = AssetCatalog::load_or_build(&storage, build_key, cache_root)?;
        let unique_virtual_assets = build_unique_virtual_asset_index(&catalog);
        Ok(Self {
            storage,
            catalog,
            resident: Mutex::new(ResidentBlobCache::new()),
            virtual_mounts: Vec::new(),
            unique_virtual_assets,
            accessed_paths: Mutex::new(BTreeSet::new()),
        })
    }

    pub fn set_virtual_mounts<I, S>(&mut self, mounts: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut normalized = Vec::<String>::new();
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

        // Active map/dependency mounts take precedence. This is the actual
        // override graph, so a map-specific copy wins over shared HeroesData.
        for mount in self.virtual_mounts.iter().rev() {
            let Ok(candidate) = AssetPath::new(format!("{mount}{virtual_path}")) else {
                continue;
            };
            if let Some(entry) = self.catalog.get(&candidate) {
                return Some(entry);
            }
        }

        // A caller can pass a complete logical CASC path.
        if let Ok(exact) = AssetPath::new(&virtual_path) {
            if let Some(entry) = self.catalog.get(&exact) {
                return Some(entry);
            }
        }

        // Cross-mod sharing is allowed only when the virtual asset is globally
        // unambiguous. This supports genuinely shared models stored in another
        // mod without allowing an arbitrary battleground suffix match.
        let physical = self.unique_virtual_assets.get(&virtual_path)?.as_ref()?;
        self.catalog.get(physical)
    }

    pub fn catalog(&self) -> &AssetCatalog {
        &self.catalog
    }

    pub fn accessed_paths(&self) -> Vec<AssetPath> {
        self.accessed_paths
            .lock()
            .expect("asset access set poisoned")
            .iter()
            .cloned()
            .collect()
    }

    pub fn open_virtual(&self, virtual_path: &str) -> Result<Blob, CatalogError> {
        let path = self
            .resolve_virtual(virtual_path)
            .map(|entry| entry.path.clone())
            .ok_or_else(|| {
                CatalogError::Missing(
                    AssetPath::new(virtual_path)
                        .unwrap_or_else(|_| AssetPath::new("invalid").expect("literal")),
                )
            })?;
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
        self.accessed_paths
            .lock()
            .expect("asset access set poisoned")
            .insert(path.clone());
        if let Some((id, bytes)) = self
            .resident
            .lock()
            .expect("blob cache poisoned")
            .get(&entry.content_key)
        {
            CASC_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            return Ok(Blob::from_shared(id, bytes));
        }
        let blob = self
            .storage
            .open_with_content_key(path, entry.content_key)
            .map_err(CatalogError::Casc)?;
        CASC_READ_CALLS.fetch_add(1, Ordering::Relaxed);
        CASC_READ_BYTES.fetch_add(blob.len() as u64, Ordering::Relaxed);
        if retain_resident_blob(path, entry.file_size) {
            self.resident.lock().expect("blob cache poisoned").insert(
                entry.content_key,
                blob.id(),
                blob.shared_bytes(),
            );
        }
        Ok(blob)
    }
}

fn from_record(record: CascFileRecord) -> CatalogEntry {
    CatalogEntry {
        path: record.logical_path,
        content_key: record.content_key,
        encoded_key: record.encoded_key,
        file_size: record.file_size,
        locale_flags: record.locale_flags,
        content_flags: record.content_flags,
    }
}

fn write_bytes(writer: &mut impl Write, bytes: &[u8]) -> Result<(), CatalogError> {
    let length = u32::try_from(bytes.len())
        .map_err(|_| CatalogError::Invalid("строка индекса слишком длинная"))?;
    writer
        .write_all(&length.to_le_bytes())
        .map_err(CatalogError::Io)?;
    writer.write_all(bytes).map_err(CatalogError::Io)
}

fn read_bytes(reader: &mut impl Read) -> Result<Vec<u8>, CatalogError> {
    let length = read_u32(reader)? as usize;
    if length > 1_048_576 {
        return Err(CatalogError::Invalid("строка индекса слишком длинная"));
    }
    let mut bytes = vec![0_u8; length];
    reader.read_exact(&mut bytes).map_err(CatalogError::Io)?;
    Ok(bytes)
}

fn read_u32(reader: &mut impl Read) -> Result<u32, CatalogError> {
    let mut bytes = [0_u8; 4];
    reader.read_exact(&mut bytes).map_err(CatalogError::Io)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u64(reader: &mut impl Read) -> Result<u64, CatalogError> {
    let mut bytes = [0_u8; 8];
    reader.read_exact(&mut bytes).map_err(CatalogError::Io)?;
    Ok(u64::from_le_bytes(bytes))
}

#[derive(Debug)]
pub enum CatalogError {
    Casc(CascLibError),
    Io(io::Error),
    Path(AssetPathError),
    Missing(AssetPath),
    Invalid(&'static str),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Casc(error) => error.fmt(formatter),
            Self::Io(error) => error.fmt(formatter),
            Self::Path(error) => error.fmt(formatter),
            Self::Missing(path) => {
                write!(formatter, "ассет {path} отсутствует в активном CASC-билде")
            }
            Self::Invalid(reason) => write!(formatter, "повреждённый CASC-каталог: {reason}"),
        }
    }
}

impl std::error::Error for CatalogError {}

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
