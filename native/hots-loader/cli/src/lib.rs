//! Clean Rust loader for HotS Base98785 replays.
//!
//! It combines the `hots-bootstrap` prototype (metadata, map/dependency
//! blobs, `StartupWorld`, `ReplayNativeWorld`, Galaxy compile + partial ticks)
//! into a reusable `MatchLoader` / `LoadedMatch` API and caches the heavy
//! catalog/Galaxy bootstrap artifacts on disk.

pub mod cache;
pub mod hsim;

pub use hots_bootstrap as bootstrap;
pub use hots_bootstrap::{
    crc_words_status, load_abi, CatalogAssets, CrcWordStatus, GalaxyRunResult, MapBundle,
    MatchBundle, MatchMetadata, PreTickWorldSummary, StartupBuild, BUILD,
};
pub use hots_replay_core::galaxy_compile::Abi;

use cache::{
    add_galaxy_roots_to_pack, cache_key, canonical_link_order_xml, collect_galaxy_roots,
    decode_ai_trees, default_cache_dir, default_view_root, encode_ai_trees,
    load_order_from_canonical_xml, materialize_galaxy, read_cache_entry, verify_canonical_order,
    write_cache_entry, CacheInfo, CacheManifest, KeyInputs, Pack, CACHE_FORMAT,
    DEFAULT_BUILD_KEY,
};
use hots_game_data::Blob;
use hots_replay_core::sync_checksum::SUBSYSTEMS;
use hots_formats::stormreplay::{SchemaPolicy, StormReplay};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub type LoadResult<T> = Result<T, LoaderError>;

#[derive(Debug)]
pub enum LoaderError {
    Io { path: Option<PathBuf>, message: String },
    Message(String),
}

impl LoaderError {
    pub fn msg(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }

    pub fn io(path: impl AsRef<Path>, error: io::Error) -> Self {
        Self::Io {
            path: Some(path.as_ref().to_path_buf()),
            message: error.to_string(),
        }
    }
}

impl fmt::Display for LoaderError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path: Some(path), message } => write!(out, "{}: {message}", path.display()),
            Self::Io { path: None, message } => write!(out, "{message}"),
            Self::Message(message) => write!(out, "{message}"),
        }
    }
}

impl Error for LoaderError {}

impl From<io::Error> for LoaderError {
    fn from(error: io::Error) -> Self {
        Self::Io {
            path: None,
            message: error.to_string(),
        }
    }
}

impl From<serde_json::Error> for LoaderError {
    fn from(error: serde_json::Error) -> Self {
        Self::Message(format!("json: {error}"))
    }
}

fn absolutize(path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        return path;
    }
    match std::env::current_dir() {
        Ok(cwd) => {
            let joined = cwd.join(&path);
            // Normalize `.` components without requiring the path to exist.
            let mut normalized = PathBuf::new();
            for component in joined.components() {
                match component {
                    std::path::Component::CurDir => {}
                    other => normalized.push(other.as_os_str()),
                }
            }
            normalized
        }
        Err(_) => path,
    }
}

fn boxed_error(context: impl fmt::Display, error: Box<dyn Error>) -> LoaderError {
    LoaderError::msg(format!("{context}: {error}"))
}

const WORK_STACK_BYTES: usize = 64 << 20;

fn run_on_big_stack<T: Send>(
    f: impl FnOnce() -> LoadResult<T> + Send,
) -> LoadResult<T> {
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .name("bootstrap-replay-work".into())
            .stack_size(WORK_STACK_BYTES)
            .spawn_scoped(scope, f)
            .map_err(|e| LoaderError::msg(format!("spawning worker thread: {e}")))?;
        handle
            .join()
            .map_err(|_| LoaderError::msg("worker thread panicked"))?
    })
}

#[derive(Clone, Debug)]
pub struct MatchLoader {
    pub replay: PathBuf,
    pub schema: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
    pub use_cache: bool,
    pub install_metadata: Option<PathBuf>,
    pub install_build_key: String,
    pub fixture: Option<PathBuf>,
    pub extra_catalogs: Vec<PathBuf>,
    pub extra_core_unit_catalog: Option<PathBuf>,
    pub extra_user_data: Vec<PathBuf>,
    pub extra_galaxy_roots: Vec<PathBuf>,
    pub native_index: Option<PathBuf>,
    pub mod_includes: Option<(PathBuf, PathBuf)>,
    pub soundtrack_links: Option<PathBuf>,
    pub game_exe: Option<PathBuf>,
    pub replay_cache_dir: Option<PathBuf>,
}

impl MatchLoader {
    pub fn new(replay: impl AsRef<Path>) -> Self {
        Self {
            replay: replay.as_ref().to_path_buf(),
            schema: None,
            cache_dir: None,
            use_cache: true,
            install_metadata: None,
            install_build_key: DEFAULT_BUILD_KEY.to_owned(),
            fixture: None,
            extra_catalogs: Vec::new(),
            extra_core_unit_catalog: None,
            extra_user_data: Vec::new(),
            extra_galaxy_roots: Vec::new(),
            native_index: None,
            mod_includes: None,
            soundtrack_links: None,
            game_exe: None,
            replay_cache_dir: None,
        }
    }

    pub fn with_cache_dir(mut self, dir: impl AsRef<Path>) -> Self {
        self.cache_dir = Some(dir.as_ref().to_path_buf());
        self
    }

    pub fn without_cache(mut self) -> Self {
        self.use_cache = false;
        self
    }

    pub fn with_install_metadata(mut self, dir: impl AsRef<Path>) -> Self {
        self.install_metadata = Some(dir.as_ref().to_path_buf());
        self
    }

    pub fn with_install_build_key(mut self, key: impl Into<String>) -> Self {
        self.install_build_key = key.into();
        self
    }

    pub fn with_schema(mut self, schema: impl AsRef<Path>) -> Self {
        self.schema = Some(schema.as_ref().to_path_buf());
        self
    }

    pub fn with_fixture(mut self, fixture: impl AsRef<Path>) -> Self {
        self.fixture = Some(fixture.as_ref().to_path_buf());
        self
    }

    pub fn with_catalog(mut self, catalog: impl AsRef<Path>) -> Self {
        self.extra_catalogs.push(catalog.as_ref().to_path_buf());
        self
    }

    pub fn with_core_unit_catalog(mut self, catalog: impl AsRef<Path>) -> Self {
        self.extra_core_unit_catalog = Some(catalog.as_ref().to_path_buf());
        self
    }

    pub fn with_user_data(mut self, path: impl AsRef<Path>) -> Self {
        self.extra_user_data.push(path.as_ref().to_path_buf());
        self
    }

    pub fn with_galaxy_root(mut self, root: impl AsRef<Path>) -> Self {
        self.extra_galaxy_roots.push(root.as_ref().to_path_buf());
        self
    }

    pub fn with_native_index(mut self, path: impl AsRef<Path>) -> Self {
        self.native_index = Some(path.as_ref().to_path_buf());
        self
    }

    pub fn with_mod_includes(mut self, includes: impl AsRef<Path>, root: impl AsRef<Path>) -> Self {
        self.mod_includes = Some((includes.as_ref().to_path_buf(), root.as_ref().to_path_buf()));
        self
    }

    pub fn with_soundtrack_links(mut self, path: impl AsRef<Path>) -> Self {
        self.soundtrack_links = Some(path.as_ref().to_path_buf());
        self
    }

    pub fn with_game_exe(mut self, path: impl AsRef<Path>) -> Self {
        self.game_exe = Some(path.as_ref().to_path_buf());
        self
    }

    pub fn with_replay_cache_dir(mut self, dir: impl AsRef<Path>) -> Self {
        self.replay_cache_dir = Some(dir.as_ref().to_path_buf());
        self
    }

    fn base_assets(&self) -> LoadResult<CatalogAssets> {
        let fixture = self
            .fixture
            .clone()
            .unwrap_or_else(|| hots_bootstrap::repo_root().join(".codex-local/reports/galaxy-stock-fixture.json"));
        let stem = self
            .replay
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("replay_join");
        let mut assets = if fixture.is_file() {
            match CatalogAssets::from_fixture(&fixture, stem) {
                Ok(assets) => assets,
                Err(first_error) => {
                    // Arbitrary replay file name: the two fixture cases share
                    // the same asset set, so fall back to the first case.
                    let fallback_stem = fs::read(&fixture)
                        .ok()
                        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                        .and_then(|value| {
                            value
                                .as_array()
                                .and_then(|cases| cases.first())
                                .and_then(|case| case.get("args"))
                                .and_then(|args| args.get(0))
                                .and_then(Value::as_str)
                                .and_then(|path| Path::new(path).file_stem())
                                .and_then(|stem| stem.to_str())
                                .map(str::to_owned)
                        });
                    match fallback_stem {
                        Some(stem) => CatalogAssets::from_fixture(&fixture, &stem)
                            .map_err(|error| boxed_error(format!("fixture {}: {first_error}", fixture.display()), error))?,
                        None => CatalogAssets::default(),
                    }
                }
            }
        } else {
            CatalogAssets::default()
        };
        if let Some(game_exe) = &self.game_exe {
            assets.game_exe = game_exe.clone();
        }
        if assets.game_exe.as_os_str().is_empty() {
            let default_pe = hots_bootstrap::repo_root().join(
                ".codex-local/graphics-capture/big_98785_04/image_r0/HeroesOfTheStorm_x64.exe.7ff6f08f0000.pe",
            );
            if default_pe.is_file() {
                assets.game_exe = default_pe;
            }
        }
        for path in &self.extra_catalogs {
            let blob = Blob::from_vec(fs::read(path).map_err(|e| LoaderError::io(path, e))?);
            assets.catalogs.push(blob);
            assets.catalog_paths.push(path.display().to_string());
        }
        if let Some(path) = &self.extra_core_unit_catalog {
            let blob = Blob::from_vec(fs::read(path).map_err(|e| LoaderError::io(path, e))?);
            assets.core_unit_catalog = Some(blob);
            assets.catalog_paths.push(path.display().to_string());
        }
        for path in &self.extra_user_data {
            assets
                .user_data
                .push(Blob::from_vec(fs::read(path).map_err(|e| LoaderError::io(path, e))?));
        }
        assets.galaxy_roots.extend(self.extra_galaxy_roots.iter().cloned());
        if let Some(path) = &self.native_index {
            assets.native_index = Some(path.clone());
        }
        if let Some(mod_includes) = &self.mod_includes {
            assets.mod_includes = Some(mod_includes.clone());
        }
        if let Some(path) = &self.soundtrack_links {
            assets.soundtrack_links = Some(path.clone());
        }
        Ok(assets)
    }

    pub fn load(&self) -> LoadResult<LoadedMatch> {
        let total_start = Instant::now();
        let mut timings = cache::LoadTimings::default();
        let schema_path = self
            .schema
            .clone()
            .unwrap_or_else(hots_bootstrap::default_schema_path);
        let started = Instant::now();
        let bundle = MatchBundle::open(
            &self.replay,
            &schema_path,
            self.replay_cache_dir.as_deref(),
            SchemaPolicy::CompatibilityProbe,
        )
        .map_err(|error| boxed_error(format!("opening replay {}", self.replay.display()), error))?;
        timings.open_ms = started.elapsed().as_secs_f64() * 1000.0;

        let started = Instant::now();
        let mut assets = self.base_assets()?;
        timings.assets_base_ms = started.elapsed().as_secs_f64() * 1000.0;

        let abi_source_path = self
            .native_index
            .clone()
            .or_else(|| assets.native_index.clone())
            .unwrap_or_else(|| {
                hots_bootstrap::repo_root().join(".codex-local/reports/galaxy-abi-98785.json")
            });
        let abi_source_bytes = fs::read(&abi_source_path)
            .map_err(|e| LoaderError::io(&abi_source_path, e))?;
        let includes_bytes = match &assets.mod_includes {
            Some((includes, _)) => Some(
                fs::read(includes).map_err(|e| LoaderError::io(includes, e))?,
            ),
            None => None,
        };
        let soundtrack_bytes = match &assets.soundtrack_links {
            Some(path) => Some(fs::read(path).map_err(|e| LoaderError::io(path, e))?),
            None => None,
        };
        let view_root = absolutize(
            self.install_metadata
                .clone()
                .unwrap_or_else(default_view_root),
        );
        let cache_root = absolutize(self.cache_dir.clone().unwrap_or_else(default_cache_dir));

        let started = Instant::now();
        let key = cache_key(&KeyInputs {
            build_key: &self.install_build_key,
            view_root: &view_root,
            catalogs: &assets.catalogs,
            core_unit_catalog: assets.core_unit_catalog.as_ref(),
            includes_xml: includes_bytes.as_deref(),
            cache_handles: &bundle.metadata.cache_handles,
            galaxy_roots: &assets.galaxy_roots,
            abi_bytes: &abi_source_bytes,
            soundtrack: soundtrack_bytes.as_deref(),
        })?;
        timings.fingerprint_ms = started.elapsed().as_secs_f64() * 1000.0;
        let entry_dir = cache_root.join("v1").join(&key);

        let mut cache_hit = false;
        let mut cache_manifest: Option<CacheManifest> = None;
        let mut cache_pack_bytes = 0u64;
        let abi: Abi;

        let mut cached_loaded: Option<(CacheManifest, Pack)> = None;
        if self.use_cache {
            let started = Instant::now();
            cached_loaded = read_cache_entry(&entry_dir, &key)?;
            timings.cache_lookup_ms = started.elapsed().as_secs_f64() * 1000.0;
        }

        if let Some((manifest, pack)) = cached_loaded {
            let started = Instant::now();
            let metadata_bytes = pack
                .entries
                .get("install_metadata.xml")
                .ok_or_else(|| LoaderError::msg("cache pack is missing install_metadata.xml"))?;
            assets.install_metadata = Some(Blob::from_vec(metadata_bytes.clone()));
            if manifest.has_hero_config {
                let data = pack
                    .entries
                    .get("install_hero_config.xml")
                    .ok_or_else(|| LoaderError::msg("cache pack is missing install_hero_config.xml"))?;
                assets.install_hero_config = Some(Blob::from_vec(data.clone()));
            } else {
                assets.install_hero_config = None;
            }
            let trees_bytes = pack
                .entries
                .get("install_ai_trees.bin")
                .ok_or_else(|| LoaderError::msg("cache pack is missing install_ai_trees.bin"))?;
            assets.install_ai_trees = decode_ai_trees(trees_bytes)?;
            let link_xml_bytes = pack
                .entries
                .get("link_order.xml")
                .ok_or_else(|| LoaderError::msg("cache pack is missing link_order.xml"))?;
            let link_xml = std::str::from_utf8(link_xml_bytes)
                .map_err(|_| LoaderError::msg("cache link_order.xml is not UTF-8"))?;
            let order = load_order_from_canonical_xml(link_xml)?;
            let dump = order.dump();
            let links: usize = dump.iter().map(|(_, links, _)| links.len()).sum();
            let uncertain = dump.iter().filter(|(_, _, uncertain)| uncertain.is_some()).count();
            if links != manifest.link_order.links
                || uncertain != manifest.link_order.uncertain_count()
            {
                return Err(LoaderError::msg(format!(
                    "cached link order mismatch: links {links} vs {}, uncertain {uncertain} vs {}",
                    manifest.link_order.links,
                    manifest.link_order.uncertain_count()
                )));
            }
            assets.install_catalog_link_order = Some(order);
            let (roots, cached_abi, soundtrack) = materialize_galaxy(&entry_dir, &manifest, &pack)?;
            assets.galaxy_roots = roots;
            assets.native_index = Some(cached_abi.clone());
            if soundtrack.is_some() {
                assets.soundtrack_links = soundtrack;
            }
            assets.skipped_install_metadata = false;
            let started_abi = Instant::now();
            abi = load_abi(&cached_abi)
                .map_err(|error| boxed_error(format!("loading cached ABI {}", cached_abi.display()), error))?;
            timings.abi_ms = started_abi.elapsed().as_secs_f64() * 1000.0;
            timings.cache_load_ms = started.elapsed().as_secs_f64() * 1000.0;
            cache_hit = true;
            cache_pack_bytes = manifest.pack_bytes;
            cache_manifest = Some(manifest);
        } else {
            if !view_root.is_dir() {
                return Err(LoaderError::msg(format!(
                    "CASC view {} is missing; pass --install-metadata DIR (default .codex-local/casc-98785-view)",
                    view_root.display()
                )));
            }
            let started = Instant::now();
            assets
                .load_install_from_casc(
                    &view_root,
                    &self.install_build_key,
                    BUILD,
                    bundle.map.map_storage.as_ref(),
                    &bundle.map.dependency_storages,
                )
                .map_err(|error| boxed_error(format!("CASC install metadata {}", view_root.display()), error))?;
            timings.install_from_casc_ms = started.elapsed().as_secs_f64() * 1000.0;

            let order_ref = assets
                .install_catalog_link_order
                .as_ref()
                .ok_or_else(|| LoaderError::msg("CASC install metadata did not produce a link order"))?;
            let started = Instant::now();
            let (xml, mut info) = canonical_link_order_xml(order_ref)?;
            let rebuilt = load_order_from_canonical_xml(&xml)?;
            verify_canonical_order(order_ref, &rebuilt, &mut info)?;
            timings.canonical_link_order_ms = started.elapsed().as_secs_f64() * 1000.0;

            let started_abi = Instant::now();
            abi = load_abi(&abi_source_path)
                .map_err(|error| boxed_error(format!("loading ABI {}", abi_source_path.display()), error))?;
            timings.abi_ms = started_abi.elapsed().as_secs_f64() * 1000.0;

            if self.use_cache {
                let started = Instant::now();
                let mut pack = Pack::new();
                let metadata = assets
                    .install_metadata
                    .as_ref()
                    .ok_or_else(|| LoaderError::msg("no merged install metadata"))?;
                pack.insert("install_metadata.xml", metadata.bytes().to_vec());
                if let Some(config) = &assets.install_hero_config {
                    pack.insert("install_hero_config.xml", config.bytes().to_vec());
                }
                pack.insert("install_ai_trees.bin", encode_ai_trees(&assets.install_ai_trees));
                pack.insert("link_order.xml", xml.into_bytes());
                pack.insert("galaxy/abi.json", abi_source_bytes.clone());
                if let Some(soundtrack) = &soundtrack_bytes {
                    pack.insert("soundtrack_links.txt", soundtrack.clone());
                }
                let roots = collect_galaxy_roots(&assets.galaxy_roots)?;
                add_galaxy_roots_to_pack(&mut pack, &assets.galaxy_roots, &roots)?;
                let abi_file = "galaxy-abi-98785.json".to_owned();
                let soundtrack_entry = soundtrack_bytes
                    .as_ref()
                    .map(|_| "soundtrack_links.txt".to_owned());
                let soundtrack_file = soundtrack_bytes
                    .as_ref()
                    .map(|_| "soundtrack-links.txt".to_owned());
                let manifest = CacheManifest {
                    format: CACHE_FORMAT,
                    key: key.clone(),
                    build: BUILD,
                    build_key: self.install_build_key.clone(),
                    view_root: view_root.display().to_string(),
                    pack_file: "pack.bin".to_owned(),
                    pack_bytes: 0,
                    pack_sha256: String::new(),
                    entries: BTreeMap::new(),
                    link_order: info,
                    galaxy_roots: roots,
                    abi_entry: "galaxy/abi.json".to_owned(),
                    abi_file,
                    abi_bytes: abi_source_bytes.len() as u64,
                    soundtrack_entry,
                    soundtrack_file,
                    has_hero_config: assets.install_hero_config.is_some(),
                    ai_tree_count: assets.install_ai_trees.len(),
                    populated_ms: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_millis() as u64)
                        .unwrap_or(0),
                };
                let pack_bytes = pack.encode().len() as u64;
                write_cache_entry(&entry_dir, &manifest, &pack)?;
                let manifest_path = entry_dir.join("manifest.json");
                let written: CacheManifest =
                    serde_json::from_slice(&fs::read(&manifest_path).map_err(|e| LoaderError::io(&manifest_path, e))?)
                        .map_err(|e| LoaderError::msg(format!("reading written manifest: {e}")))?;
                cache_pack_bytes = pack_bytes;
                cache_manifest = Some(written);
                timings.cache_store_ms = started.elapsed().as_secs_f64() * 1000.0;
            } else {
                cache_manifest = Some(CacheManifest {
                    format: CACHE_FORMAT,
                    key: key.clone(),
                    build: BUILD,
                    build_key: self.install_build_key.clone(),
                    view_root: view_root.display().to_string(),
                    pack_file: "pack.bin".to_owned(),
                    pack_bytes: 0,
                    pack_sha256: String::new(),
                    entries: BTreeMap::new(),
                    link_order: info,
                    galaxy_roots: Vec::new(),
                    abi_entry: String::new(),
                    abi_file: String::new(),
                    abi_bytes: 0,
                    soundtrack_entry: None,
                    soundtrack_file: None,
                    has_hero_config: assets.install_hero_config.is_some(),
                    ai_tree_count: assets.install_ai_trees.len(),
                    populated_ms: 0,
                });
            }
        }

        let started = Instant::now();
        let build = bundle
            .build_startup_world(&assets)
            .map_err(|error| boxed_error("build_startup_world", error))?;
        timings.build_startup_ms = started.elapsed().as_secs_f64() * 1000.0;

        let started = Instant::now();
        let pre_tick = {
            let build_ref = &build;
            let abi_ref = &abi;
            run_on_big_stack(move || {
                build_ref
                    .pre_tick_summary(abi_ref)
                    .map_err(|error| boxed_error("pre_tick_summary", error))
            })?
        };
        timings.pre_tick_ms = started.elapsed().as_secs_f64() * 1000.0;
        timings.total_ms = total_start.elapsed().as_secs_f64() * 1000.0;

        let manifest = cache_manifest.expect("cache manifest info is always populated");
        let mut timing_map = BTreeMap::new();
        timing_map.insert("open_ms".into(), timings.open_ms);
        timing_map.insert("assets_base_ms".into(), timings.assets_base_ms);
        timing_map.insert("fingerprint_ms".into(), timings.fingerprint_ms);
        timing_map.insert("cache_lookup_ms".into(), timings.cache_lookup_ms);
        timing_map.insert("install_from_casc_ms".into(), timings.install_from_casc_ms);
        timing_map.insert("canonical_link_order_ms".into(), timings.canonical_link_order_ms);
        timing_map.insert("cache_store_ms".into(), timings.cache_store_ms);
        timing_map.insert("cache_load_ms".into(), timings.cache_load_ms);
        timing_map.insert("build_startup_ms".into(), timings.build_startup_ms);
        timing_map.insert("abi_ms".into(), timings.abi_ms);
        timing_map.insert("pre_tick_ms".into(), timings.pre_tick_ms);
        let cache_info = CacheInfo {
            dir: cache_root,
            entry_dir,
            key,
            hit: cache_hit,
            manifest_present: manifest.populated_ms != 0,
            pack_bytes: cache_pack_bytes,
            link_order_links: manifest.link_order.links,
            link_order_uncertain: manifest.link_order.uncertain_count(),
            link_order_tokens: manifest.link_order.tokens,
            galaxy_roots: manifest
                .galaxy_roots
                .iter()
                .map(|root| root.cache_dir.clone())
                .collect(),
            timings_ms: timing_map,
        };
        let crc_words = crc_words_status();
        Ok(LoadedMatch {
            bundle,
            assets,
            build,
            abi,
            cache: cache_info,
            timings,
            pre_tick,
            crc_words,
        })
    }
}

pub struct LoadedMatch {
    pub bundle: MatchBundle,
    pub assets: CatalogAssets,
    pub build: StartupBuild,
    pub abi: Abi,
    pub cache: CacheInfo,
    pub timings: cache::LoadTimings,
    pub pre_tick: PreTickWorldSummary,
    pub crc_words: Vec<CrcWordStatus>,
}

impl LoadedMatch {
    pub fn metadata(&self) -> &MatchMetadata {
        &self.bundle.metadata
    }

    pub fn replay(&self) -> &StormReplay {
        &self.bundle.replay
    }

    pub fn startup(&self) -> &StartupBuild {
        &self.build
    }

    pub fn abi(&self) -> &Abi {
        &self.abi
    }

    pub fn crc_words(&self) -> &[CrcWordStatus] {
        &self.crc_words
    }

    /// Run the Galaxy map script and the implemented partial tick loop
    /// through `through_loop` inclusive. Runs on a dedicated 64 MB stack
    /// because the native model recurses deeply at loop 0-2.
    pub fn run_partial_ticks(&self, through_loop: u32) -> LoadResult<GalaxyRunResult> {
        let bundle = &self.bundle;
        let assets = &self.assets;
        let build = &self.build;
        let abi = &self.abi;
        run_on_big_stack(move || {
            build
                .run_partial_ticks(bundle, assets, abi, through_loop)
                .map_err(|error| boxed_error("run_partial_ticks", error))
        })
    }

    pub fn blockers(&self) -> Vec<BlockerInfo> {
        let mut out = Vec::new();
        for row in &self.crc_words {
            if row.status != "computed" {
                out.push(BlockerInfo {
                    kind: format!("crc-word:{}", row.status),
                    id: row.offset_hex.clone(),
                    description: format!(
                        "{} ({}){}: {}",
                        row.name,
                        row.offset_hex,
                        row.blocker_rva
                            .map(|rva| format!(" via {rva}"))
                            .unwrap_or_default(),
                        row.note
                    ),
                });
            }
        }
        out.push(BlockerInfo {
            kind: "simulation".into(),
            id: "join-loop-662".into(),
            description: "L90ETCPowerslide: TargetVectorLock 0xbacd40+0xd4 and MoveLocation.ProjectionOffset catalog field missing".into(),
        });
        out.push(BlockerInfo {
            kind: "simulation".into(),
            id: "eternal-loop-782".into(),
            description: "TassadarShockRayPsionicEchoTalentRemoveMarker: RequireCasterUnit stack filter missing".into(),
        });
        out.push(BlockerInfo {
            kind: "simulation".into(),
            id: "ai".into(),
            description: "FindBestTarget 0x1d5b470 not ported; Attack/AbilityEnqueue/MoveToUnit/hold fail-closed; Passive filter missing".into(),
        });
        out.push(BlockerInfo {
            kind: "hsim".into(),
            id: "unit-records".into(),
            description: "partial_tick_state has CRC words but no 64-byte CUnit records per loop, so a complete .hsim frame stream cannot be written yet".into(),
        });
        out
    }

    pub fn tick_summaries(&self, run: &GalaxyRunResult) -> Vec<TickSummary> {
        run.ticks
            .iter()
            .map(TickSummary::from_tick_value)
            .collect()
    }

    pub fn run_summary(&self, run: &GalaxyRunResult) -> GalaxyRunSummary {
        GalaxyRunSummary::from_run(run)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlockerInfo {
    pub kind: String,
    pub id: String,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TickSummary {
    pub loop_index: u32,
    pub word_count: usize,
    pub missing_crc_children: Value,
    pub words: BTreeMap<String, u64>,
}

impl TickSummary {
    pub fn from_tick_value(tick: &Value) -> Self {
        let loop_index = tick["loop"].as_u64().unwrap_or(0) as u32;
        let words: BTreeMap<String, u64> = tick["words"]
            .as_object()
            .map(|object| {
                object
                    .iter()
                    .filter_map(|(key, value)| value.as_u64().map(|v| (key.clone(), v)))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            loop_index,
            word_count: words.len(),
            missing_crc_children: tick["state"]["missingCrcChildren"].clone(),
            words,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GalaxyRunSummary {
    pub source_signature: u32,
    pub script_libraries: Vec<String>,
    pub compiled_functions: usize,
    pub bytecode_bytes: usize,
    pub map_init_dispatched: bool,
    pub loop_zero_leaves: Vec<u8>,
    pub ticks: Vec<TickSummary>,
    pub blocker: Option<String>,
    pub observed_natives: Vec<String>,
}

impl GalaxyRunSummary {
    pub fn from_run(run: &GalaxyRunResult) -> Self {
        Self {
            source_signature: run.source_signature,
            script_libraries: run.script_libraries.clone(),
            compiled_functions: run.compiled_functions,
            bytecode_bytes: run.bytecode_bytes,
            map_init_dispatched: run.map_init_dispatched,
            loop_zero_leaves: run.loop_zero_leaves.clone(),
            ticks: run.ticks.iter().map(TickSummary::from_tick_value).collect(),
            blocker: run.blocker.clone(),
            observed_natives: run.observed_natives.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrcComparison {
    pub reference: String,
    pub loop_index: u32,
    pub total: usize,
    pub equal: usize,
    pub missing: Vec<String>,
    pub different: Vec<String>,
}

/// Compare a `partial_tick_state` (or xray) tick JSON with one xray JSONL line.
pub fn compare_tick_to_xray_line(tick: &Value, line: &str, reference: &str) -> LoadResult<CrcComparison> {
    let reference_value: Value = serde_json::from_str(line)?;
    let words = tick["words"]
        .as_object()
        .ok_or_else(|| LoaderError::msg("tick has no words map"))?;
    let ref_words = reference_value["words"]
        .as_array()
        .ok_or_else(|| LoaderError::msg("xray line has no words array"))?;
    let mut equal = 0usize;
    let mut missing = Vec::new();
    let mut different = Vec::new();
    for &(offset, _) in SUBSYSTEMS.iter() {
        let key = format!("{offset:x}");
        let Some(actual) = words.get(&key).and_then(Value::as_u64) else {
            missing.push(format!("0x{offset:02x}"));
            continue;
        };
        let index = usize::from(offset) / 4 - 2;
        let expected = ref_words
            .get(index)
            .and_then(Value::as_str)
            .and_then(|text| u32::from_str_radix(text, 16).ok())
            .map(u64::from);
        match expected {
            Some(expected) if expected == actual => equal += 1,
            Some(expected) => different.push(format!(
                "0x{offset:02x}: expected {expected:08x}, actual {actual:08x}"
            )),
            None => missing.push(format!("0x{offset:02x}")),
        }
    }
    missing.sort();
    different.sort();
    Ok(CrcComparison {
        reference: reference.to_owned(),
        loop_index: tick["loop"].as_u64().unwrap_or(0) as u32,
        total: SUBSYSTEMS.len(),
        equal,
        missing,
        different,
    })
}

pub fn compare_tick_to_xray_file(tick: &Value, path: impl AsRef<Path>) -> LoadResult<CrcComparison> {
    let path = path.as_ref();
    let text = fs::read_to_string(path).map_err(|e| LoaderError::io(path, e))?;
    let line = text
        .lines()
        .next()
        .ok_or_else(|| LoaderError::msg(format!("xray reference {} is empty", path.display())))?;
    compare_tick_to_xray_line(tick, line, &path.display().to_string())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HsimWriteOutcome {
    pub hsim_written: bool,
    pub out_path: String,
    pub status_path: Option<String>,
    pub requested_through: u32,
    pub ticks_produced: usize,
    pub last_tick_loop: Option<u32>,
    pub missing: Vec<String>,
    pub crc_comparison: Option<CrcComparison>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HsimStatusDocument {
    schema: &'static str,
    hsim_written: bool,
    out_path: String,
    replay: String,
    build: u32,
    game_loops: u32,
    map_title: Option<String>,
    map_size: Option<[u32; 2]>,
    requested_through: u32,
    ticks_produced: usize,
    last_tick_loop: Option<u32>,
    missing: Vec<String>,
    blockers: Vec<BlockerInfo>,
    galaxy: GalaxyRunSummary,
    cache: CacheInfo,
    timings: cache::LoadTimings,
}

/// Write a full `.hsim` stream if the partial tick result carries complete
/// 64-byte unit records. The current `partial_tick_state` does not, so this
/// writes `<out>.status.json` with metadata, CRC summaries, timings and an
/// explicit list of missing data; no frames are fabricated.
pub fn write_hsim_or_status(
    out_path: impl AsRef<Path>,
    loaded: &LoadedMatch,
    run: &GalaxyRunResult,
    requested_through: u32,
    xray_reference: Option<&Path>,
) -> LoadResult<HsimWriteOutcome> {
    let out_path = out_path.as_ref();
    let tracer = xray_reference;
    let tick_loop2 = run
        .ticks
        .iter()
        .find(|tick| tick["loop"].as_u64() == Some(2));
    let crc_comparison = match (tick_loop2, tracer) {
        (Some(tick), Some(path)) => Some(compare_tick_to_xray_file(tick, path)?),
        _ => None,
    };
    let missing = vec![
        "partial_tick_state exposes CRC words/state but not the 64-byte per-unit CUnit records (index/flags/tag/type/player/position/facing/velocity/vitals)".to_owned(),
        "no unit-list walker / full unit pass checksum 0x9708a0 in the partial tick loop".to_owned(),
        "7 CRC subsystem serializers still missing: 0x54, 0x68, 0x70, 0x8c, 0xac, 0xc4, 0xd0".to_owned(),
        "GameState simulation blockers remain (join loop 662 L90ETCPowerslide; eternal ~782 TassadarShockRayPsionicEchoTalentRemoveMarker; AI fail-closed)".to_owned(),
    ];
    let outcome = HsimWriteOutcome {
        hsim_written: false,
        out_path: out_path.display().to_string(),
        status_path: None,
        requested_through,
        ticks_produced: run.ticks.len(),
        last_tick_loop: run
            .ticks
            .iter()
            .filter_map(|tick| tick["loop"].as_u64())
            .max()
            .map(|v| v as u32),
        missing: missing.clone(),
        crc_comparison,
    };
    let status_path = PathBuf::from(format!("{}.status.json", out_path.display()));
    let metadata = loaded.metadata();
    let document = HsimStatusDocument {
        schema: "bootstrap-replay.hsim-status/1",
        hsim_written: false,
        out_path: out_path.display().to_string(),
        replay: metadata.replay_path.clone(),
        build: metadata.build,
        game_loops: metadata.game_loops,
        map_title: metadata.map_title.clone(),
        map_size: metadata.map.as_ref().map(|map| map.size),
        requested_through,
        ticks_produced: run.ticks.len(),
        last_tick_loop: outcome.last_tick_loop,
        missing,
        blockers: loaded.blockers(),
        galaxy: GalaxyRunSummary::from_run(run),
        cache: loaded.cache.clone(),
        timings: loaded.timings.clone(),
    };
    let text = serde_json::to_vec_pretty(&document)?;
    if let Some(parent) = status_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| LoaderError::io(parent, e))?;
        }
    }
    fs::write(&status_path, text).map_err(|e| LoaderError::io(&status_path, e))?;
    let mut outcome = outcome;
    outcome.status_path = Some(status_path.display().to_string());
    Ok(outcome)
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
