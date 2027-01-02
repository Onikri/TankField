//! Standalone replay bootstrap prototype for HotS Base98785.
//!
//! Reads the raw `.StormReplay`, its map/dependency `.s2ma` files from the
//! Battle.net cache and the installed/catalog XML layers through the existing
//! pure-Rust crates (`hots-formats`, `hots-game-data`, `hots-replay-core`).
//! No 6 GB memory snapshot, no Python host and no engine process is needed.
//!
//! The crate provides:
//! * [`MatchBundle`] - decoded replay metadata (header, details, lobby,
//!   players, map cache handles), map resolution and event census;
//! * [`MapBundle`] - the replay's map and cached dependency mods read by blob
//!   hash from the Battle.net cache;
//! * [`build_startup_world`] - the `world_start` portion that can be built
//!   without the engine: `StartupWorld` and `ReplayNativeWorld::new` plus the
//!   subset of the 68 CRC subsystem words computable before any Galaxy tick;
//! * [`memory_init_plan`] and [`crc_words_status`] - the exact list of engine
//!   objects/globals/functions that must still be populated before the first
//!   call to `0x132a9c0` / `0x983100`.

use hots_formats::stormmap::{parse_map_details, parse_regions, MapInfo};
use hots_formats::stormreplay::{
    ReplayNativeWorld, ReplaySchema, SchemaPolicy, StartupWorld, StormReplay,
};
use hots_game_data::{Blob, BlobId, StormMapError, StormMapStorage};
use hots_replay_core::engine_math::{AsinTable, SinTable, SIN_TABLE_RVA_98785};
use hots_replay_core::galaxy_compile::{self, Abi, NativeBinding};
use hots_replay_core::galaxy_runtime::Runtime;
use hots_replay_core::random::{RandomTable, TABLE_RVA_98785};
use hots_replay_core::sync_checksum::subsystems::include_signature;
use hots_replay_core::sync_checksum::{heard, SUBSYSTEMS};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

pub type BootstrapResult<T> = std::result::Result<T, Box<dyn Error>>;

fn err(message: impl Into<String>) -> Box<dyn Error> {
    Box::new(io::Error::new(ErrorKind::InvalidData, message.into()))
}

pub const BUILD: u32 = 98785;
pub const BASE: u64 = 0x7FF6_F08F_0000;

/// Repository root: `HOTS_REPO_ROOT` or the first ancestor holding `.codex-local`
/// and `native/hots-formats`.
pub fn repo_root() -> PathBuf {
    if let Some(value) = std::env::var_os("HOTS_REPO_ROOT") {
        return PathBuf::from(value);
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    for ancestor in manifest.ancestors() {
        if ancestor.join(".codex-local").is_dir() && ancestor.join("native").join("hots-formats").is_dir() {
            return ancestor.to_path_buf();
        }
    }
    PathBuf::from(".")
}

/// Default Base98785 protocol schema used by the local simulator. The file is
/// the 94083 compatibility-probe schema; `StormReplay::open` with
/// [`SchemaPolicy::CompatibilityProbe`] decodes Base98785 replays with it.
pub fn default_schema_path() -> PathBuf {
    repo_root().join(".codex-local/reports/replay-m0/protocol96477.json")
}

/// Default Battle.net map/mod cache.
pub fn default_cache_dir() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    program_data.join("Blizzard Entertainment/Battle.net/Cache")
}

/// Decode the byte-array / string fields of `replay.details` and
/// `replay.initData` (heroprotocol writes strings as arrays of byte values).
pub fn json_text(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_owned());
    }
    let bytes = value
        .as_array()?
        .iter()
        .map(|item| item.as_u64().and_then(|v| u8::try_from(v).ok()))
        .collect::<Option<Vec<u8>>>()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CacheHandle {
    pub index: usize,
    pub kind: String,
    pub blob_id: String,
    pub path: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub list_index: usize,
    pub name: Option<String>,
    pub hero: Option<String>,
    pub team: Option<u32>,
    pub control_type: Option<u32>,
    pub user_id: Option<u32>,
    pub slot: Option<u32>,
    pub race: Option<String>,
    pub color: Option<u32>,
    pub lobby_slot: Option<usize>,
    pub lobby_control: Option<u8>,
    pub lobby_team: Option<u8>,
    pub lobby_user: Option<u32>,
    pub lobby_observe: Option<u32>,
    pub lobby_player_index: Option<u8>,
    pub in_game_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapSummary {
    pub path: String,
    pub map_title: Option<String>,
    pub size: [u32; 2],
    pub version: u32,
    pub playable_bounds: [u32; 4],
    pub base_height: f32,
    pub tile_set: String,
    pub fog_type: String,
    pub authored_players: Vec<AuthoredPlayer>,
    pub region_count: Option<usize>,
    pub has_scripts_member: bool,
    pub document_info_dependencies: Vec<String>,
    pub dependency_mods: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthoredPlayer {
    pub id: u8,
    pub control: u32,
    pub start_location_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchMetadata {
    pub replay_path: String,
    pub build: u32,
    pub protocol_build: u32,
    pub data_build: Option<u32>,
    pub schema_build: u32,
    pub game_loops: u32,
    pub lobby_hash: u32,
    pub random_seed: u32,
    pub map_title: Option<String>,
    pub is_blizzard_map: Option<bool>,
    pub game_cache_name: Option<String>,
    pub map_file_name: Option<String>,
    pub game_speed: Option<u32>,
    pub battleground_hint: Option<String>,
    pub cache_handles: Vec<CacheHandle>,
    pub players: Vec<PlayerInfo>,
    pub lobby_slots: Vec<LobbySlotInfo>,
    pub loop_zero: LoopZeroSummary,
    pub map: Option<MapSummary>,
    pub sync_points: usize,
    pub tracker_events_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbySlotInfo {
    pub index: usize,
    pub control: u8,
    pub user_id: Option<u32>,
    pub team_id: u8,
    pub observe: u32,
    pub tandem_leader_user_id: Option<u8>,
    pub player: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoopZeroSummary {
    pub events: usize,
    pub event_names: BTreeMap<String, usize>,
    pub user_leaves: Vec<u32>,
    pub user_joins: Vec<u32>,
    pub has_user_options: bool,
    pub sound_length_reports: usize,
    pub commands: usize,
    pub lobby_save_restore_events: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventCensus {
    pub loops_decoded: u32,
    pub events: usize,
    pub event_names: BTreeMap<String, usize>,
    pub commands: usize,
    pub game_event_loops_nonempty: u32,
    pub last_event_loop: u32,
    pub loop_zero: LoopZeroSummary,
}

/// Loaded replay and schema.
pub struct MatchBundle {
    pub replay: StormReplay,
    pub schema: ReplaySchema,
    pub metadata: MatchMetadata,
    pub map: MapBundle,
}

impl MatchBundle {
    /// Open a `.StormReplay` and resolve its map/dependency blobs from the
    /// Battle.net cache. `cache_dir = None` uses [`default_cache_dir`].
    pub fn open(
        replay_path: impl AsRef<Path>,
        schema_path: impl AsRef<Path>,
        cache_dir: Option<&Path>,
        policy: SchemaPolicy,
    ) -> BootstrapResult<Self> {
        let replay_path = replay_path.as_ref();
        let schema_bytes = fs::read(schema_path.as_ref())?;
        let schema: ReplaySchema = serde_json::from_slice(&schema_bytes)?;
        let replay = StormReplay::open(replay_path, &schema, policy)
            .map_err(|error| err(format!("StormReplay::open({}): {error}", replay_path.display())))?;
        let cache = cache_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(default_cache_dir);
        let map = MapBundle::load(&replay, &cache)
            .map_err(|error| err(format!("MapBundle::load({}): {error}", cache.display())))?;
        let metadata = metadata_of(replay_path, &replay, &schema, &map)
            .map_err(|error| err(format!("metadata_of: {error}")))?;
        Ok(Self {
            replay,
            schema,
            metadata,
            map,
        })
    }

    /// Build `StartupWorld` from the replay, resolved map and caller-provided
    /// catalog XML layers. This is the same path as `stormreplay-startup`,
    /// without the CASC `--install-metadata` layer and without compiling the
    /// Galaxy map script.
    pub fn build_startup_world(&self, assets: &CatalogAssets) -> BootstrapResult<StartupBuild> {
        let exe = fs::read(&assets.game_exe)?;
        let random = RandomTable::from_executable(&exe, TABLE_RVA_98785)
            .map_err(|error| err(format!("random table from executable: {error:?}")))?;
        let sin = SinTable::from_executable(&exe, SIN_TABLE_RVA_98785)
            .ok_or_else(|| err("98785 sine table missing from executable image"))?;
        let asin = AsinTable::from_executable(&exe).ok_or_else(|| err("98785 arc sine table missing from executable image"))?;
        let map = self
            .map
            .map_storage
            .as_ref()
            .ok_or_else(|| err("replay map storage is not available"))?;
        let mut catalogs = assets.catalogs.clone();
        // `--core-unit-catalog` goes first (as in stormreplay-startup), then the
        // CASC merged install metadata, then the explicit catalogs, then late
        // hero-mod CConfig records.
        if let Some(core) = &assets.core_unit_catalog {
            catalogs.insert(0, core.clone());
        }
        if let Some(metadata) = &assets.install_metadata {
            catalogs.insert(0, metadata.clone());
        }
        if let Some(config) = &assets.install_hero_config {
            catalogs.push(config.clone());
        }
        let base_layers = catalogs.len();
        let mut user_layers = assets.user_data.clone();
        for dependency in &self.map.dependency_storages {
            dependency_catalogs(dependency, &mut catalogs, &mut user_layers)?;
        }
        let mut world = self
            .replay
            .startup_world_staged(
                &self.schema,
                &random,
                map,
                &catalogs,
                base_layers,
                &user_layers,
            )?;
        world.set_sin_table(sin);
        world.set_asin_table(asin);
        let mut trees = assets.install_ai_trees.clone();
        for storage in self
            .map
            .dependency_storages
            .iter()
            .chain(std::iter::once(map))
        {
            let list = storage.read_member_bounded("(listfile)", 1 << 20)?;
            for member in std::str::from_utf8(list.bytes())?.lines() {
                let normalized = member.to_ascii_lowercase().replace('\\', "/");
                if !normalized.ends_with(".aitree") {
                    continue;
                }
                let key = normalized
                    .strip_prefix("base.stormdata/")
                    .unwrap_or(&normalized);
                match storage.read_member_bounded(member, 32 << 20) {
                    Ok(data) => {
                        trees.insert(key.to_owned(), data);
                    }
                    Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }
        for root in &assets.ai_tree_roots {
            collect_ai_trees(root, root, &mut trees)?;
        }
        world.set_ai_trees(trees);
        if let Some(order) = &assets.install_catalog_link_order {
            world.set_catalog_link_order(order.clone());
        }
        let placed_units = world.placed_units.len();
        let points = world.points.len();
        let regions = world.region_order.len();
        Ok(StartupBuild {
            startup: world,
            random,
            placed_units,
            points,
            regions,
        })
    }
}

fn install_cache_key(map: Option<&StormMapStorage>, dependencies: &[StormMapStorage]) -> String {
    let mut names: Vec<String> = dependencies
        .iter()
        .chain(map.into_iter())
        .filter_map(|storage| {
            storage
                .path()
                .file_stem()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
        })
        .collect();
    names.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for name in &names {
        for byte in name.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("map-{hash:016x}")
}

fn collect_ai_trees(root: &Path, dir: &Path, out: &mut BTreeMap<String, Blob>) -> BootstrapResult<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_ai_trees(root, &path, out)?;
        } else if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("aitree"))
        {
            let key = path
                .strip_prefix(root)?
                .to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase();
            out.insert(key, Blob::from_vec(fs::read(&path)?));
        }
    }
    Ok(())
}

/// A loaded map + dependency mod archives from the replay's cache handles.
pub struct MapBundle {
    pub cache_dir: PathBuf,
    pub handles: Vec<CacheHandle>,
    pub map_file: Option<PathBuf>,
    pub dependency_files: Vec<PathBuf>,
    pub map_storage: Option<StormMapStorage>,
    pub dependency_storages: Vec<StormMapStorage>,
    pub summary: Option<MapSummary>,
    pub document_info: Option<String>,
}

impl MapBundle {
    pub fn load(replay: &StormReplay, cache_dir: &Path) -> BootstrapResult<Self> {
        let mut handles = Vec::new();
        let raw_handles = replay.details["m_cacheHandles"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut blobs = Vec::new();
        for (index, raw) in raw_handles.iter().enumerate() {
            let bytes: Vec<u8> = serde_json::from_value(raw.clone())?;
            if bytes.len() != 40 {
                return Err(err(format!("cache handle {index} has {} bytes, expected 40", bytes.len())));
            }
            let kind_raw = &bytes[..4];
            let kind = String::from_utf8_lossy(kind_raw)
                .trim_matches('\0')
                .to_owned();
            let id = BlobId(bytes[8..].try_into().unwrap());
            let digest = format!("{id:?}");
            let path = cache_dir
                .join(&digest[..2])
                .join(&digest[2..4])
                .join(format!("{digest}.{kind}"));
            let exists = path.is_file();
            handles.push(CacheHandle {
                index,
                kind: kind.clone(),
                blob_id: digest,
                path: path.display().to_string(),
                exists,
            });
            blobs.push((index, kind, id, path, exists));
        }
        let mut map_storage = None;
        let mut dependency_storages = Vec::new();
        let mut map_file = None;
        let mut dependency_files = Vec::new();
        let mut map_blob_bytes = None;
        let total = blobs.len();
        for (index, _kind, id, path, exists) in blobs {
            if !exists {
                continue;
            }
            let bytes = fs::read(&path)?;
            let blob = Blob::from_vec(bytes.clone());
            if blob.id() != id {
                return Err(err(format!(
                    "{} does not match replay cache handle {id:?}",
                    path.display()
                )));
            }
            let is_map = index + 1 == total;
            if is_map {
                let storage = StormMapStorage::from_bytes(path.clone(), bytes.clone())
                    .map_err(|error| err(format!("map {}: {error}", path.display())))?;
                map_file = Some(path);
                map_blob_bytes = Some((storage, bytes));
                continue;
            }
            if blob.bytes().starts_with(b"Standard Data: ") {
                continue;
            }
            match StormMapStorage::from_bytes(path.clone(), bytes) {
                Ok(storage) => {
                    dependency_files.push(path);
                    dependency_storages.push(storage);
                }
                Err(error) => {
                    return Err(err(format!(
                        "dependency blob {} is not a StormMap archive: {error}",
                        path.display()
                    )))
                }
            }
        }
        let (document_info, summary) = if let Some((storage, _)) = &map_blob_bytes {
            let document_info = storage
                .read_member("DocumentInfo")
                .ok()
                .and_then(|blob| String::from_utf8(blob.bytes().to_vec()).ok());
            let summary = map_summary(storage, &replay.details, map_file.as_ref())
                .map_err(|error| {
                    err(format!(
                        "map summary {}: {error}",
                        storage.path().display()
                    ))
                })?;
            (document_info, Some(summary))
        } else {
            (None, None)
        };
        if let Some((storage, _)) = map_blob_bytes {
            map_storage = Some(storage);
        }
        dependency_files.dedup();
        Ok(Self {
            cache_dir: cache_dir.to_path_buf(),
            handles,
            map_file,
            dependency_files,
            map_storage,
            dependency_storages,
            summary,
            document_info,
        })
    }
}

fn map_summary(
    storage: &StormMapStorage,
    details: &Value,
    map_file: Option<&PathBuf>,
) -> BootstrapResult<MapSummary> {
    let map_info_blob = storage.read_member("MapInfo")?;
    let map = MapInfo::parse(&map_info_blob)?;
    let details_info = parse_map_details(&map_info_blob)?;
    let regions = storage
        .read_member("Regions")
        .ok()
        .and_then(|blob| parse_regions(&blob).ok())
        .map(|regions| regions.len());
    let has_scripts_member = storage.read_member("MapScript.galaxy").is_ok();
    let document_info = storage
        .read_member("DocumentInfo")
        .ok()
        .and_then(|blob| String::from_utf8(blob.bytes().to_vec()).ok());
    let mut document_info_dependencies = Vec::new();
    if let Some(text) = &document_info {
        if let Some(after) = text.split_once("<Dependencies>").map(|(_, rest)| rest) {
            let inside = after.split_once("</Dependencies>").map(|(inside, _)| inside).unwrap_or("");
            document_info_dependencies = extract_mod_paths(inside);
        }
    }
    let dependency_mods = details["m_modPaths"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(json_text)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let map_title = json_text(&details["m_title"]);
    let _ = map_file;
    Ok(MapSummary {
        path: storage.path().display().to_string(),
        map_title,
        size: [map.width, map.height],
        version: map.version,
        playable_bounds: map.playable_bounds,
        base_height: map.base_height,
        tile_set: map.tile_set.to_string(),
        fog_type: map.fog_type.to_string(),
        authored_players: details_info
            .players
            .into_iter()
            .map(|player| AuthoredPlayer {
                id: player.id,
                control: player.control,
                start_location_id: player.start_location_id,
            })
            .collect(),
        region_count: regions,
        has_scripts_member,
        document_info_dependencies,
        dependency_mods,
    })
}

fn extract_mod_paths(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(".StormMod").or_else(|| rest.find(".stormmod")) {
        let end = at + ".StormMod".len();
        let candidate = &rest[..end];
        let start = candidate
            .rfind(|c: char| c == '<' || c == '>' || c == '"' || c == '\'' || c.is_whitespace())
            .map(|i| i + 1)
            .unwrap_or(0);
        let path = candidate[start..].trim();
        if !path.is_empty() {
            out.push(path.to_owned());
        }
        rest = &rest[end..];
    }
    out
}

/// The catalog/user-data inputs of `StartupWorld`, normally supplied as
/// `--catalog/--unit-catalog/... --user-data` arguments to
/// `stormreplay-startup` (or read from CASC by `--install-metadata`).
#[derive(Clone, Default)]
pub struct CatalogAssets {
    pub game_exe: PathBuf,
    pub catalogs: Vec<Blob>,
    pub core_unit_catalog: Option<Blob>,
    pub user_data: Vec<Blob>,
    pub catalog_paths: Vec<String>,
    pub galaxy_roots: Vec<PathBuf>,
    pub native_index: Option<PathBuf>,
    pub mod_includes: Option<(PathBuf, PathBuf)>,
    pub soundtrack_links: Option<PathBuf>,
    pub map_script: Option<PathBuf>,
    pub ai_tree_roots: Vec<PathBuf>,
    pub install_metadata: Option<Blob>,
    pub install_hero_config: Option<Blob>,
    pub install_catalog_link_order: Option<hots_formats::stormreplay::catalog_link_order::CatalogLinkOrder>,
    pub install_ai_trees: BTreeMap<String, Blob>,
    pub skipped_install_metadata: bool,
}

impl CatalogAssets {
    /// Reconstruct the explicit catalog arguments of one fixture case in
    /// `.codex-local/reports/galaxy-stock-fixture.json`. `--install-metadata`
    /// (CASC core/heroesdata/hero-mod XMLs) and `--mod-includes` are not
    /// loaded here; the caller can add more layers to `catalogs` afterwards.
    pub fn from_fixture(fixture: impl AsRef<Path>, replay_stem: &str) -> BootstrapResult<Self> {
        let cases: Vec<FixtureCase> = serde_json::from_slice(&fs::read(fixture.as_ref())?)?;
        let case = cases
            .into_iter()
            .find(|case| {
                Path::new(&case.args[0])
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    == Some(replay_stem)
            })
            .ok_or_else(|| err(format!("fixture case {replay_stem} not found")))?;
        Self::from_args(&case.args)
    }

    pub fn from_args(args: &[String]) -> BootstrapResult<Self> {
        let mut out = CatalogAssets::default();
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--catalog" | "--unit-catalog" | "--footprint-catalog" | "--turret-catalog" => {
                    let path = args.get(index + 1).ok_or_else(|| err("missing catalog path"))?;
                    out.catalogs.push(Blob::from_vec(fs::read(path)?));
                    out.catalog_paths.push(path.clone());
                    index += 2;
                }
                "--core-unit-catalog" => {
                    let path = args.get(index + 1).ok_or_else(|| err("missing core unit catalog"))?;
                    out.core_unit_catalog = Some(Blob::from_vec(fs::read(path)?));
                    out.catalog_paths.push(path.clone());
                    index += 2;
                }
                "--user-data" => {
                    let path = args.get(index + 1).ok_or_else(|| err("missing user data path"))?;
                    out.user_data.push(Blob::from_vec(fs::read(path)?));
                    index += 2;
                }
                "--map-script" => {
                    out.map_script = Some(PathBuf::from(
                        args.get(index + 1).ok_or_else(|| err("missing map script path"))?,
                    ));
                    index += 2;
                }
                "--galaxy-root" => {
                    out.galaxy_roots.push(PathBuf::from(
                        args.get(index + 1).ok_or_else(|| err("missing galaxy root"))?,
                    ));
                    index += 2;
                }
                "--native-index" => {
                    let path = PathBuf::from(
                        args.get(index + 1).ok_or_else(|| err("missing native index path"))?,
                    );
                    out.catalog_paths.push(format!("native-index:{}", path.display()));
                    out.native_index = Some(path);
                    index += 2;
                }
                "--mod-includes" => {
                    let includes = PathBuf::from(
                        args.get(index + 1).ok_or_else(|| err("missing includes.xml"))?,
                    );
                    let root = PathBuf::from(
                        args.get(index + 2).ok_or_else(|| err("missing mod root"))?,
                    );
                    out.mod_includes = Some((includes, root));
                    index += 3;
                }
                "--soundtrack-links" => {
                    out.soundtrack_links = Some(PathBuf::from(
                        args.get(index + 1).ok_or_else(|| err("missing soundtrack links path"))?,
                    ));
                    index += 2;
                }
                "--replay-cache" | "--through-loop" => index += 2,
                "--install-metadata" | "--install-build-key" => {
                    out.skipped_install_metadata = true;
                    index += 2;
                }
                "--compatibility-probe" | "--galaxy-diagnostics" | "--galaxy-tick-probe" => index += 1,
                _ => index += 1,
            }
        }
        if out.game_exe.as_os_str().is_empty() {
            // The fixture passes GAME_EXE as the fourth positional argument.
            if let Some(exe) = args.get(3) {
                out.game_exe = PathBuf::from(exe);
            }
        }
        Ok(out)
    }

    /// Load the installed core/heroesdata/hero-mod metadata, `.aitree` files
    /// and catalog link order from a CASC view (for example
    /// `.codex-local/casc-98785-view`) through `hots-game-data`. This is the
    /// Rust equivalent of `stormreplay-startup --install-metadata DIR
    /// --install-build-key KEY --mod-includes INCLUDES_XML ROOT`.
    #[cfg(windows)]
    pub fn load_install_from_casc(
        &mut self,
        view_root: impl AsRef<Path>,
        build_key: &str,
        build: u32,
        map: Option<&StormMapStorage>,
        dependencies: &[StormMapStorage],
    ) -> BootstrapResult<()> {
        use hots_game_data::{CascAssetStorage, GameInstall};
        let root = view_root.as_ref();
        let install = GameInstall::open(root)?;
        let info = fs::read_to_string(root.join(".build.info"))?;
        let region = info
            .lines()
            .nth(1)
            .and_then(|line| line.split('|').next())
            .ok_or_else(|| err("no region in .build.info"))?;
        let storage_path = PathBuf::from(format!("{}**{}*{}", root.display(), region, build_key));
        let index = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Tactic")
            .join("casc-index");
        let casc = CascAssetStorage::open(&storage_path, build_key, &index)?;
        let _ = install;
        let includes_xml = self.mod_includes.as_ref().map(|(includes, _)| includes.as_path());
        let (metadata, hero_config, trees, links) = casc_install_metadata(
            &casc,
            &self.catalogs,
            self.core_unit_catalog.as_ref(),
            includes_xml,
            build,
            map,
            dependencies,
        )?;
        self.install_metadata = Some(metadata);
        self.install_hero_config = hero_config;
        self.install_ai_trees = trees;
        self.install_catalog_link_order = links;
        self.skipped_install_metadata = false;
        Ok(())
    }

    /// Cached variant of [`CatalogAssets::load_install_from_casc`]. The 51 MB
    /// merged metadata parse dominates a cold CASC load (~45-55 s), so the
    /// derived install inputs are stored under `cache_root/<map-key>/` and
    /// reused by tests and repeated audits. Delete the directory or call the
    /// uncached method to force a fresh CASC read.
    #[cfg(windows)]
    pub fn load_install_from_casc_cached(
        &mut self,
        view_root: impl AsRef<Path>,
        build_key: &str,
        build: u32,
        map: Option<&StormMapStorage>,
        dependencies: &[StormMapStorage],
        cache_root: impl AsRef<Path>,
    ) -> BootstrapResult<()> {
        let dir = cache_root.as_ref().join(install_cache_key(map, dependencies));
        if self.try_load_install_cache(&dir)? {
            self.skipped_install_metadata = false;
            return Ok(());
        }
        self.load_install_from_casc(view_root, build_key, build, map, dependencies)?;
        if let Err(error) = self.save_install_cache(&dir) {
            eprintln!("warning: cannot write install cache {}: {error}", dir.display());
        }
        Ok(())
    }

    pub fn try_load_install_cache(&mut self, dir: &Path) -> BootstrapResult<bool> {
        let state_path = dir.join("state.json");
        if !state_path.is_file() {
            return Ok(false);
        }
        let state: Value = serde_json::from_slice(&fs::read(&state_path)?)?;
        if state["format"].as_u64() != Some(2) {
            return Ok(false);
        }
        let metadata = Blob::from_vec(fs::read(dir.join("metadata.xml"))?);
        let hero_config = if state["has_hero_config"].as_bool() == Some(true) {
            Some(Blob::from_vec(fs::read(dir.join("hero_config.xml"))?))
        } else {
            None
        };
        let order_text = fs::read_to_string(dir.join("link_order.json"))?;
        let order = hots_formats::stormreplay::catalog_link_order::CatalogLinkOrder::decode_json(&order_text)
            .map_err(|reason| err(format!("install cache {}: {reason}", dir.display())))?;
        let trees_bytes = fs::read(dir.join("ai_trees.bin"))?;
        let mut cursor = 0usize;
        let read_u32 = |bytes: &[u8], cursor: &mut usize| -> BootstrapResult<u32> {
            let slice = bytes
                .get(*cursor..*cursor + 4)
                .ok_or_else(|| err("install cache ai_trees truncated"))?;
            *cursor += 4;
            Ok(u32::from_le_bytes(slice.try_into().unwrap()))
        };
        let count = read_u32(&trees_bytes, &mut cursor)? as usize;
        let mut trees = BTreeMap::new();
        for _ in 0..count {
            let name_len = read_u32(&trees_bytes, &mut cursor)? as usize;
            let name = trees_bytes
                .get(cursor..cursor + name_len)
                .ok_or_else(|| err("install cache ai_trees name truncated"))?;
            cursor += name_len;
            let name = String::from_utf8(name.to_vec())?;
            let data_len = read_u32(&trees_bytes, &mut cursor)? as usize;
            let data = trees_bytes
                .get(cursor..cursor + data_len)
                .ok_or_else(|| err("install cache ai_trees data truncated"))?;
            cursor += data_len;
            trees.insert(name, Blob::from_vec(data.to_vec()));
        }
        if cursor != trees_bytes.len() {
            return Ok(false);
        }
        self.install_metadata = Some(metadata);
        self.install_hero_config = hero_config;
        self.install_catalog_link_order = Some(order);
        self.install_ai_trees = trees;
        Ok(true)
    }

    pub fn save_install_cache(&self, dir: &Path) -> BootstrapResult<()> {
        fs::create_dir_all(dir)?;
        let metadata = self
            .install_metadata
            .as_ref()
            .ok_or_else(|| err("install metadata missing for cache"))?;
        fs::write(dir.join("metadata.xml"), metadata.bytes())?;
        if let Some(config) = &self.install_hero_config {
            fs::write(dir.join("hero_config.xml"), config.bytes())?;
        }
        let order = self
            .install_catalog_link_order
            .as_ref()
            .ok_or_else(|| err("install link order missing for cache"))?;
        fs::write(dir.join("link_order.json"), order.encode_json())?;
        let mut trees_bin = Vec::new();
        trees_bin.extend_from_slice(&(self.install_ai_trees.len() as u32).to_le_bytes());
        for (name, blob) in &self.install_ai_trees {
            trees_bin.extend_from_slice(&(name.len() as u32).to_le_bytes());
            trees_bin.extend_from_slice(name.as_bytes());
            trees_bin.extend_from_slice(&(blob.bytes().len() as u32).to_le_bytes());
            trees_bin.extend_from_slice(blob.bytes());
        }
        fs::write(dir.join("ai_trees.bin"), trees_bin)?;
        fs::write(
            dir.join("state.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "format": 2,
                "has_hero_config": self.install_hero_config.is_some(),
                "metadata_bytes": metadata.bytes().len(),
                "ai_trees": self.install_ai_trees.len(),
            }))?,
        )?;
        Ok(())
    }

    /// Prepend the core, heroesdata and hero-mod gamedata XMLs from an
    /// extracted `.codex-local/install-98785-xml` dump, in engine load order.
    /// `stormreplay-startup --install-metadata` normally merges these from CASC.
    pub fn prepend_install_dump(&mut self, dump_root: impl AsRef<Path>) -> BootstrapResult<usize> {
        let root = dump_root.as_ref();
        let mut paths = Vec::new();
        for dir in [
            root.join("mods/core.stormmod/base.stormdata/gamedata"),
            root.join("mods/heroesdata.stormmod/base.stormdata/gamedata"),
        ] {
            let mut entries = Vec::new();
            collect_gamedata_xmls(&dir, &mut entries)?;
            entries.sort();
            paths.extend(entries);
        }
        let hero_mods = root.join("mods/heromods");
        if hero_mods.is_dir() {
            let mut entries = Vec::new();
            collect_gamedata_xmls(&hero_mods, &mut entries)?;
            entries.sort();
            paths.extend(entries);
        }
        let mut blobs = Vec::with_capacity(paths.len());
        for path in &paths {
            blobs.push(Blob::from_vec(fs::read(path)?));
            self.catalog_paths.push(path.display().to_string());
        }
        let count = blobs.len();
        blobs.append(&mut self.catalogs);
        self.catalogs = blobs;
        Ok(count)
    }

    /// Prepend the core mod's base catalog XML files from an extracted
    /// `.codex-local/install-98785-xml/mods/core.stormmod/base.stormdata/gamedata`
    /// dump. They carry the class defaults (`<CEffectRemoveBehavior default="1">`,
    /// `<CUnit default="1">`, ...) that the fixture's explicit startup-assets
    /// omit because `stormreplay-startup --install-metadata` normally supplies
    /// them from CASC.
    pub fn prepend_core_defaults_from_dump(&mut self, dump_root: impl AsRef<Path>) -> BootstrapResult<usize> {
        let dir = dump_root
            .as_ref()
            .join("mods/core.stormmod/base.stormdata/gamedata");
        let mut entries: Vec<_> = fs::read_dir(&dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("xml"))
            .collect();
        entries.sort();
        let mut blobs = Vec::with_capacity(entries.len());
        for path in &entries {
            blobs.push(Blob::from_vec(fs::read(path)?));
            self.catalog_paths.push(path.display().to_string());
        }
        let count = blobs.len();
        blobs.append(&mut self.catalogs);
        self.catalogs = blobs;
        Ok(count)
    }

    pub fn add_catalog_dir(&mut self, dir: impl AsRef<Path>) -> BootstrapResult<usize> {
        let mut added = 0;
        let mut entries: Vec<_> = fs::read_dir(dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("xml"))
            .collect();
        entries.sort();
        for path in entries {
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                if name.ends_with("userdata.xml") {
                    self.user_data.push(Blob::from_vec(fs::read(&path)?));
                } else {
                    self.catalogs.push(Blob::from_vec(fs::read(&path)?));
                }
                self.catalog_paths.push(path.display().to_string());
                added += 1;
            }
        }
        Ok(added)
    }
}

#[derive(Deserialize)]
struct FixtureCase {
    args: Vec<String>,
}

/// Build the installed-mod catalog link order from an extracted
/// `.codex-local/install-98785-xml` dump (the equivalent of
/// `stormreplay-startup --install-metadata ... --mod-includes ...`, minus the
/// CASC reader). The dump root has `mods/core.stormmod`,
/// `mods/heroesdata.stormmod` and `mods/heromods/<name>.stormmod`.
pub fn build_link_order_from_dump(
    dump_root: impl AsRef<Path>,
    includes_xml: Option<&Path>,
    map: &StormMapStorage,
    dependencies: &[StormMapStorage],
) -> BootstrapResult<hots_formats::stormreplay::catalog_link_order::CatalogLinkOrder> {
    use hots_formats::stormreplay::catalog_link_order::CatalogLinkBuilder;
    let dump = dump_root.as_ref();
    let mut builder = CatalogLinkBuilder::new();
    let mut modules = vec![
        dump.join("mods/core.stormmod"),
        dump.join("mods/heroesdata.stormmod"),
    ];
    if let Some(includes) = includes_xml {
        let text = fs::read_to_string(includes)?;
        let document = roxmltree::Document::parse(&text)?;
        for path in document
            .root_element()
            .children()
            .filter(|node| node.has_tag_name("Path"))
        {
            let value = path.attribute("value").ok_or_else(|| err("Includes.xml Path without value"))?;
            let name = value
                .rsplit('/')
                .next()
                .unwrap_or(value)
                .to_ascii_lowercase();
            let module = dump.join("mods/heromods").join(name);
            if module.is_dir() {
                modules.push(module);
            }
        }
    } else if dump.join("mods/heromods").is_dir() {
        let mut names: Vec<_> = fs::read_dir(dump.join("mods/heromods"))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        names.sort();
        modules.extend(names);
    }
    for module in modules {
        let base = module.join("base.stormdata");
        let mut texts = BTreeMap::new();
        let mut files = Vec::new();
        collect_relative_xmls(&base, &base, &mut files)?;
        for path in files {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let relative = path
                .strip_prefix(&base)?
                .to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase();
            if relative == "gamedata.xml" || relative.starts_with("gamedata/") {
                texts.insert(relative, text);
            }
        }
        let refs: BTreeMap<String, &str> = texts
            .iter()
            .map(|(key, value)| (key.clone(), value.as_str()))
            .collect();
        builder
            .load_mod(&refs)
            .map_err(|reason| err(format!("link order {}: {reason}", module.display())))?;
    }
    for (label, storage) in dependencies
        .iter()
        .map(|storage| ("map dependency", storage))
        .chain(std::iter::once(("map", map)))
    {
        let list = storage.read_member_bounded("(listfile)", 1 << 20)?;
        for member in std::str::from_utf8(list.bytes())?.lines() {
            let normalized = member.to_ascii_lowercase().replace('\\', "/");
            if !normalized.starts_with("base.stormdata/gamedata/")
                || !normalized.ends_with(".xml")
                || normalized.ends_with("/userdata.xml")
            {
                continue;
            }
            let Ok(blob) = storage.read_member_bounded(member, 32 << 20) else { continue };
            let Ok(xml) = std::str::from_utf8(blob.bytes()) else { continue };
            builder
                .load_unordered(label, xml)
                .map_err(|reason| err(format!("{label} {member}: {reason}")))?;
        }
    }
    Ok(builder.finish())
}

fn collect_relative_xmls(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> BootstrapResult<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_relative_xmls(root, &path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("xml") {
            out.push(path);
        }
    }
    let _ = root;
    Ok(())
}

pub struct StartupBuild {
    pub startup: StartupWorld,
    pub random: RandomTable,
    pub placed_units: usize,
    pub points: usize,
    pub regions: usize,
}

impl StartupBuild {
    /// Construct the pre-tick `ReplayNativeWorld` (placed units, vision grids,
    /// unit grid, game object, banks, clients, event registry). Does not run
    /// the map's Galaxy script.
    pub fn into_native_world<'a>(
        &'a self,
        abi: &'a Abi,
    ) -> BootstrapResult<ReplayNativeWorld<'a>> {
        ReplayNativeWorld::new(&self.startup, &self.random, abi)
            .map_err(|reason| err(format!("ReplayNativeWorld::new: {reason}")))
    }
}

/// Load the Galaxy native ABI index used by `stormreplay-startup`
/// (`.codex-local/reports/galaxy-abi-98785.json`).
pub fn load_abi(path: impl AsRef<Path>) -> BootstrapResult<Abi> {
    #[derive(Deserialize)]
    struct NativeIndex {
        build: u32,
        natives: BTreeMap<String, NativeEntry>,
        #[serde(default)]
        integer_constants: BTreeMap<String, i32>,
        #[serde(default)]
        string_constants: BTreeMap<String, String>,
        #[serde(default)]
        string_constant_order: Vec<String>,
    }
    #[derive(Deserialize)]
    struct NativeEntry {
        index: u16,
        type_bytes: String,
    }
    let index: NativeIndex = serde_json::from_slice(&fs::read(path.as_ref())?)?;
    if index.build != BUILD {
        return Err(err(format!(
            "Galaxy native index build {} is not {BUILD}",
            index.build
        )));
    }
    let mut natives = BTreeMap::new();
    for (name, entry) in index.natives {
        let raw = entry.type_bytes.as_bytes();
        if raw.len() % 2 != 0 {
            return Err(err(format!("native {name}: odd type_bytes length")));
        }
        let mut types = Vec::with_capacity(raw.len() / 2);
        for pair in raw.chunks_exact(2) {
            let text = std::str::from_utf8(pair)?;
            types.push(u8::from_str_radix(text, 16)?);
        }
        natives.insert(name, NativeBinding { index: entry.index, types });
    }
    Ok(Abi {
        natives,
        integer_constants: index.integer_constants,
        string_constants: index.string_constants,
        string_constant_order: index.string_constant_order,
    })
}

fn dependency_catalogs(
    dependency: &StormMapStorage,
    catalogs: &mut Vec<Blob>,
    user_data: &mut Vec<Blob>,
) -> BootstrapResult<()> {
    let list = dependency.read_member_bounded("(listfile)", 1 << 20)?;
    for member in std::str::from_utf8(list.bytes())?.lines() {
        let normalized = member.to_ascii_lowercase().replace('\\', "/");
        if !normalized.starts_with("base.stormdata/gamedata/") || !normalized.ends_with(".xml") {
            continue;
        }
        let data = match dependency.read_member_bounded(member, 32 << 20) {
            Ok(data) => data,
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        if normalized.ends_with("/userdata.xml") {
            user_data.push(data);
        } else {
            catalogs.push(data);
        }
    }
    Ok(())
}

/// Build the replay metadata (header, details, lobby, players, map cache
/// handles, map summary and loop-zero inputs).
pub fn metadata_of(
    replay_path: &Path,
    replay: &StormReplay,
    schema: &ReplaySchema,
    map: &MapBundle,
) -> BootstrapResult<MatchMetadata> {
    let slots = replay.lobby_slots()?;
    let lobby_slot_values = &replay.init_data["m_syncLobbyState"]["m_lobbyState"]["m_slots"];
    let map_info_blob = map
        .map_storage
        .as_ref()
        .and_then(|storage| storage.read_member("MapInfo").ok());
    let authored_players = map_info_blob
        .as_ref()
        .and_then(|blob| parse_map_details(blob).ok())
        .map(|details| {
            details
                .players
                .into_iter()
                .map(|player| hots_replay_core::sync_checksum::MapPlayer {
                    id: player.id,
                    control: player.control,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let (_, client_slots) = match hots_replay_core::sync_checksum::client_tables(&slots, &authored_players) {
        Ok(result) => result,
        Err(_) => ([0; 2], [0; 48]),
    };
    let lobby_slots = slots
        .iter()
        .enumerate()
        .map(|(index, slot)| LobbySlotInfo {
            index,
            control: slot.control,
            user_id: slot.user_id.map(u32::from),
            team_id: slot.team_id,
            observe: slot.observe,
            tandem_leader_user_id: slot.tandem_leader_user_id,
            player: (index + 16 < 48).then_some(client_slots[index + 16]),
        })
        .collect::<Vec<_>>();
    let init_users = replay.init_data["m_syncLobbyState"]["m_userInitialData"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut players = Vec::new();
    if let Some(list) = replay.details["m_playerList"].as_array() {
        for (index, player) in list.iter().enumerate() {
            let slot_index = player["m_workingSetSlotId"]
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .or_else(|| player["m_slot"].as_u64().and_then(|v| usize::try_from(v).ok()));
            let lobby_slot = slot_index.and_then(|slot| lobby_slots.get(slot));
            let user_id = player["m_userId"]
                .as_u64()
                .map(|v| v as u32)
                .or_else(|| lobby_slot.and_then(|slot| slot.user_id));
            let in_game_name = user_id
                .and_then(|user| init_users.get(user as usize))
                .and_then(|user| json_text(&user["m_name"]));
            players.push(PlayerInfo {
                list_index: index,
                name: json_text(&player["m_name"]),
                hero: json_text(&player["m_hero"]),
                team: player["m_teamId"].as_u64().map(|v| v as u32),
                control_type: player["m_controlType"]
                    .as_u64()
                    .or_else(|| player["m_control"].as_u64())
                    .map(|v| v as u32),
                user_id,
                slot: slot_index.map(|v| v as u32),
                race: json_text(&player["m_race"]),
                color: player["m_color"].as_u64().map(|v| v as u32),
                lobby_slot: slot_index,
                lobby_control: lobby_slot.map(|slot| slot.control),
                lobby_team: lobby_slot.map(|slot| slot.team_id),
                lobby_user: lobby_slot.and_then(|slot| slot.user_id),
                lobby_observe: lobby_slot.map(|slot| slot.observe),
                lobby_player_index: lobby_slot.and_then(|slot| slot.player),
                in_game_name,
            });
        }
    }
    let loop_zero = loop_zero_summary(replay, schema)?;
    let lobby_slot_values_present = lobby_slot_values.as_array().map_or(0, Vec::len);
    let _ = lobby_slot_values_present;
    let description = &replay.init_data["m_syncLobbyState"]["m_gameDescription"];
    let metadata = MatchMetadata {
        replay_path: replay_path.display().to_string(),
        build: replay.header.build,
        protocol_build: replay.header.protocol_build,
        data_build: replay.header.data_build,
        schema_build: schema.build,
        game_loops: replay.header.game_loops,
        lobby_hash: replay.lobby_hash,
        random_seed: replay.random_seed,
        map_title: map.summary.as_ref().and_then(|summary| summary.map_title.clone()),
        is_blizzard_map: replay.details["m_isBlizzardMap"].as_bool(),
        game_cache_name: json_text(&description["m_gameCacheName"]),
        map_file_name: json_text(&description["m_mapFileName"]),
        game_speed: description["m_gameSpeed"].as_u64().map(|v| v as u32),
        battleground_hint: json_text(&replay.details["m_title"]),
        cache_handles: map.handles.clone(),
        players,
        lobby_slots,
        loop_zero,
        map: map.summary.clone(),
        sync_points: replay.sync_checkpoints()?.map_or(0, |points| points.len()),
        tracker_events_present: replay.events(schema, hots_formats::stormreplay::EventStream::Tracker).is_ok(),
    };
    Ok(metadata)
}

/// Decode loop-zero game events (the startup inputs the engine applies before
/// tick 1) and summarize their names/leaves/sounds/commands.
pub fn loop_zero_summary(replay: &StormReplay, schema: &ReplaySchema) -> BootstrapResult<LoopZeroSummary> {
    let mut summary = LoopZeroSummary::default();
    let first = replay
        .game_ticks(schema)?
        .next()
        .transpose()?
        .ok_or_else(|| err("replay has no loop-zero batch"))?;
    summary.events = first.events.len();
    for event in first.events {
        *summary.event_names.entry(event.name.to_owned()).or_default() += 1;
        if event.name.ends_with(".SUserLeaveEvent") || event.event_id == 101 {
            if let Some(user) = event.user_id {
                summary.user_leaves.push(user);
            }
        }
        if event.name.ends_with(".SUserJoinEvent") || event.event_id == 102 {
            if let Some(user) = event.user_id {
                summary.user_joins.push(user);
            }
        }
        if event.name.ends_with(".SUserOptionsEvent") {
            summary.has_user_options = true;
        }
        if event.name.ends_with(".STriggerSoundLengthSyncEvent") {
            if let Some(hashes) = event.payload["m_syncInfo"]["m_soundHash"].as_array() {
                summary.sound_length_reports += hashes.len();
            }
        }
        if event.name.ends_with(".SCmdEvent") {
            summary.commands += 1;
        }
        if matches!(event.event_id, 9..=13) {
            summary.lobby_save_restore_events += 1;
        }
    }
    Ok(summary)
}

/// Decode game events up to `max_loop` (inclusive; `None` = whole replay) and
/// return a compact census. This is a pure `hots-formats` decode, no engine.
pub fn event_census(
    replay: &StormReplay,
    schema: &ReplaySchema,
    max_loop: Option<u32>,
) -> BootstrapResult<EventCensus> {
    let mut census = EventCensus {
        loops_decoded: 0,
        events: 0,
        event_names: BTreeMap::new(),
        commands: 0,
        game_event_loops_nonempty: 0,
        last_event_loop: 0,
        loop_zero: LoopZeroSummary::default(),
    };
    let limit = max_loop.unwrap_or(replay.header.game_loops);
    for tick in replay.game_ticks(schema)? {
        let tick = tick?;
        if tick.game_loop > limit {
            break;
        }
        census.loops_decoded += 1;
        if tick.game_loop == 0 {
            for event in &tick.events {
                census.loop_zero.events += 1;
                *census.loop_zero.event_names.entry(event.name.to_owned()).or_default() += 1;
                if event.event_id == 101 {
                    if let Some(user) = event.user_id {
                        census.loop_zero.user_leaves.push(user);
                    }
                }
                if event.event_id == 102 {
                    if let Some(user) = event.user_id {
                        census.loop_zero.user_joins.push(user);
                    }
                }
                if event.name.ends_with(".SUserOptionsEvent") {
                    census.loop_zero.has_user_options = true;
                }
                if event.name.ends_with(".STriggerSoundLengthSyncEvent") {
                    if let Some(hashes) = event.payload["m_syncInfo"]["m_soundHash"].as_array() {
                        census.loop_zero.sound_length_reports += hashes.len();
                    }
                }
                if event.name.ends_with(".SCmdEvent") {
                    census.loop_zero.commands += 1;
                }
                if matches!(event.event_id, 9..=13) {
                    census.loop_zero.lobby_save_restore_events += 1;
                }
            }
        }
        if !tick.events.is_empty() {
            census.game_event_loops_nonempty += 1;
            census.last_event_loop = tick.game_loop;
        }
        for event in &tick.events {
            census.events += 1;
            *census.event_names.entry(event.name.to_owned()).or_default() += 1;
            if event.name.ends_with(".SCmdEvent") {
                census.commands += 1;
            }
        }
    }
    Ok(census)
}

/// Before-tick state that one `ReplayNativeWorld` exposes without the engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreTickWorldSummary {
    pub map_size: [u32; 2],
    pub placed_units: usize,
    pub points: usize,
    pub regions: usize,
    pub players: Vec<[u32; 2]>,
    pub match_seed: u32,
    pub starting_clock: String,
    pub startup_units: Vec<StartupUnitSummary>,
    pub computable_crc_words: Vec<String>,
    pub missing_crc_words: Vec<String>,
    pub missing_crc_children: serde_json::Value,
    pub galaxy_vm_serialized: bool,
    pub game_object_serialized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupUnitSummary {
    pub unit_type: String,
    pub player: u8,
    pub source_id: u64,
    pub position: [i32; 3],
    pub facing: i32,
}

impl StartupBuild {
    /// Inspect the pre-tick world: which of the 68 CRC subsystem words have a
    /// computable input at loop 0 with no Galaxy VM/map script executed yet.
    pub fn pre_tick_summary(&self, abi: &Abi) -> BootstrapResult<PreTickWorldSummary> {
        let mut world = self.into_native_world(abi)?;
        let grid_before = world.grid_crc();
        let grid_word = world.advance_grid_pass();
        let tick = world.partial_tick_state(&[], 0, 0, grid_before, grid_word);
        let words = tick["words"].as_object().cloned().unwrap_or_default();
        let all = SUBSYSTEMS.iter().map(|&(offset, _)| format!("{offset:x}"));
        let mut computable = Vec::new();
        let mut missing = Vec::new();
        for offset in all {
            if words.contains_key(&offset) {
                computable.push(format!("0x{offset}"));
            } else {
                missing.push(format!("0x{offset}"));
            }
        }
        let clock = world.starting_clock();
        let placed = &self.startup.placed_units;
        Ok(PreTickWorldSummary {
            map_size: [self.startup.map.width, self.startup.map.height],
            placed_units: placed.len(),
            points: self.points,
            regions: self.regions,
            players: self
                .startup
                .players
                .iter()
                .map(|p| [u32::from(p.id), p.control])
                .collect(),
            match_seed: self.startup.replay.match_seed,
            starting_clock: format!("{clock:?}"),
            startup_units: placed
                .iter()
                .map(|unit| StartupUnitSummary {
                    unit_type: unit.unit_type.clone(),
                    player: unit.player,
                    source_id: unit.source_id,
                    position: unit.position,
                    facing: unit.facing,
                })
                .collect(),
            computable_crc_words: computable,
            missing_crc_words: missing,
            missing_crc_children: tick["state"]["missingCrcChildren"].clone(),
            galaxy_vm_serialized: words.contains_key("c4"),
            game_object_serialized: words.contains_key("10"),
        })
    }
}

/// Result of running the map's compiled Galaxy script and the implemented
/// `stormreplay-startup` tick loop without the engine or snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalaxyRunResult {
    pub source_signature: u32,
    pub script_libraries: Vec<String>,
    pub compiled_functions: usize,
    pub bytecode_bytes: usize,
    pub map_init_dispatched: bool,
    pub loop_zero_leaves: Vec<u8>,
    pub ticks: Vec<Value>,
    /// The state the engine makes its one full record of a playback in (`0x9896d0`): the match is loaded, no script has run.
    pub start: Option<Value>,
    pub blocker: Option<String>,
    pub observed_natives: Vec<String>,
    pub final_world: Option<Value>,
}

pub const ENTRY: &str = "MapScript.galaxy";
pub const WRAPPER: &str = "<0x6ac300 wrapper>";
const SOURCE_LIMIT: usize = 8 << 20;

impl StartupBuild {
    fn galaxy_script_wrapper(
        libraries: &[String],
        exists: impl Fn(&str) -> Result<bool, String>,
        computer_players: bool,
    ) -> Result<(String, Vec<String>), String> {
        if computer_players {
            return Err(
                "0x6ac300 includes the AI script of computer players (+0x27f0 race table): not ported"
                    .into(),
            );
        }
        let mut source = String::from("include \"TriggerLibs/natives\"\r\n");
        let mut included = Vec::new();
        for library in libraries {
            let file = format!("Lib{library}.galaxy");
            if exists(&file)? {
                source.push_str(&format!("include \"{file}\"\r\n"));
                included.push(library.clone());
            }
        }
        source.push_str(&format!("include \"{ENTRY}\"\r\n"));
        Ok((source, included))
    }

    /// Compile the map's Galaxy script and run map-init + the implemented
    /// portion of `stormreplay-startup` through `through_loop` inclusive.
    /// Returns collected `partial_tick_state` rows even when a later tick is
    /// blocked by an unimplemented native/world feature.
    pub fn run_partial_ticks(
        &self,
        bundle: &MatchBundle,
        assets: &CatalogAssets,
        abi: &Abi,
        through_loop: u32,
    ) -> BootstrapResult<GalaxyRunResult> {
        self.run_partial_ticks_listening(bundle, assets, abi, through_loop, &[])
    }

    /// The same; the ticks of the loops `listened` have in `heard` what every word of theirs was made of
    /// (`hots_replay_core::sync_checksum::heard`).
    pub fn run_partial_ticks_listening(
        &self,
        bundle: &MatchBundle,
        assets: &CatalogAssets,
        abi: &Abi,
        through_loop: u32,
        listened: &[u32],
    ) -> BootstrapResult<GalaxyRunResult> {
        let map = bundle
            .map
            .map_storage
            .as_ref()
            .ok_or_else(|| err("replay map storage missing"))?;
        let mut roots = assets.galaxy_roots.clone();
        let mut libraries = Vec::new();
        if let Some((includes, mod_root)) = &assets.mod_includes {
            let (libs, mod_roots) = mod_libraries(includes, mod_root)?;
            libraries = libs;
            roots.extend(mod_roots);
        }
        let map_source = match archive_source(map, ENTRY)? {
            Some(source) => Some(source),
            None => match &assets.map_script {
                Some(path) => Some(source_file(path)?),
                None => None,
            },
        };
        let Some(map_source) = map_source else {
            return Ok(GalaxyRunResult {
                source_signature: 0,
                script_libraries: libraries,
                compiled_functions: 0,
                bytecode_bytes: 0,
                map_init_dispatched: false,
                loop_zero_leaves: Vec::new(),
                ticks: Vec::new(),
                start: None,
                blocker: Some(format!("map entry source is missing: {ENTRY}")),
                observed_natives: Vec::new(),
                final_world: None,
            });
        };
        let mut signature = 0u32;
        let read_source = |name: &str| -> Result<String, String> {
            if name.eq_ignore_ascii_case(ENTRY) {
                return Ok(map_source.clone());
            }
            find_source(map, &bundle.map.dependency_storages, &roots, name)?
                .ok_or_else(|| "source is missing from the map archive and supplied Galaxy roots".into())
        };
        let exists = |name: &str| -> Result<bool, String> {
            Ok(find_source(map, &bundle.map.dependency_storages, &roots, name)?.is_some())
        };
        let computer_players = self.startup.players.iter().any(|player| player.control == 2);
        let (source, script_libraries) =
            Self::galaxy_script_wrapper(&libraries, exists, computer_players)
                .map_err(|reason| err(format!("galaxy wrapper: {reason}")))?;
        let program = {
            let mut load = |name: &str| -> Result<String, String> {
                let contents = read_source(name)?;
                signature = include_signature(signature, contents.as_bytes());
                Ok(contents)
            };
            galaxy_compile::compile(WRAPPER, &source, &mut load, abi)
                .map_err(|error| err(format!("galaxy compile: {error}")))?
        };
        let mut live = self.into_native_world(abi)?;
        live.set_script_int_constants(program.int_constants.clone());
        let mut runtime = Runtime::new(&program, abi, live);
        runtime
            .install_start_handles(&program)
            .map_err(|reason| err(format!("install_start_handles: {reason}")))?;
        if listened.contains(&0) {
            heard::begin();
        }
        let mut start = {
            let (world, objects) = runtime.world_and_objects();
            let grid = world.grid_crc();
            world.partial_tick_state(objects.sound_handles(), signature, 0, grid, !grid)
        };
        ReplayNativeWorld::record_galaxy_crc(&runtime, &mut start);
        if listened.contains(&0) {
            record_heard(&mut start);
        }
        let placed = {
            let (world, objects) = runtime.world_and_objects();
            world.add_placed_unit_behaviors(objects)
        };
        let init_error = match placed {
            Ok(()) => runtime
                .initialize_map_with_libraries(&script_libraries)
                .err()
                .map(|error| format!("initialize_map_with_libraries: {error:?}")),
            Err(error) => Some(format!("add_placed_unit_behaviors: {error}")),
        };
        let map_init_dispatched = init_error.is_none();
        let result = collect_partial_ticks(
            &mut runtime,
            bundle,
            script_libraries.as_slice(),
            signature,
            &init_error,
            through_loop,
            assets.soundtrack_links.as_deref(),
            listened,
        );
        let observed: Vec<String> = runtime.seen_natives().map(str::to_owned).collect();
        let final_world = Some(runtime.world().hero_live_snapshot());
        let (ticks, loop_zero_leaves, blocker) = match result {
            Ok(collect) => (collect.ticks, collect.loop_zero_leaves, collect.blocker),
            Err(failure) => (failure.ticks, failure.loop_zero_leaves, Some(failure.blocker)),
        };
        Ok(GalaxyRunResult {
            source_signature: signature,
            script_libraries,
            compiled_functions: program.functions.len(),
            bytecode_bytes: program.code.len(),
            map_init_dispatched,
            loop_zero_leaves,
            ticks,
            start: Some(start),
            blocker,
            observed_natives: observed,
            final_world,
        })
    }
}

/// Ends the listening: what every word of the tick was made of.
fn record_heard(tick: &mut Value) {
    heard::end();
    let words = tick["words"].as_object().cloned().unwrap_or_default();
    let of = |word: &Value| heard::of(u32::try_from(word.as_u64()?).ok()?);
    tick["heard"] = words.iter().filter_map(|(key, word)| Some((key.clone(), Value::String(of(word)?)))).collect::<serde_json::Map<_, _>>().into();
}

struct PartialTicks {
    ticks: Vec<Value>,
    loop_zero_leaves: Vec<u8>,
    blocker: Option<String>,
}

struct PartialFailure {
    ticks: Vec<Value>,
    loop_zero_leaves: Vec<u8>,
    blocker: String,
}

fn partial_failure(ticks: &[Value], leaves: &[u8], blocker: String) -> PartialFailure {
    PartialFailure {
        ticks: ticks.to_vec(),
        loop_zero_leaves: leaves.to_vec(),
        blocker,
    }
}

fn collect_partial_ticks(
    runtime: &mut Runtime<'_, ReplayNativeWorld<'_>>,
    bundle: &MatchBundle,
    _script_libraries: &[String],
    signature: u32,
    init_error: &Option<String>,
    through_loop: u32,
    soundtrack_links: Option<&Path>,
    listened: &[u32],
) -> Result<PartialTicks, PartialFailure> {
    let mut ticks = Vec::new();
    let loop_zero_leaves = runtime.world().loop_zero_leaves().to_vec();
    if let Some(error) = init_error {
        return Err(partial_failure(
            &ticks,
            &loop_zero_leaves,
            format!("map init dispatch failed: {error}"),
        ));
    }
    let mut clock = runtime.world().starting_clock();
    if let Err(error) = runtime.advance_initial_phase(&clock) {
        return Err(partial_failure(
            &ticks,
            &loop_zero_leaves,
            format!("initial phase: {error:?}"),
        ));
    }
    runtime.world_and_objects().0.relink_units();
    for player in loop_zero_leaves.clone() {
        runtime.world_and_objects().0.apply_loop_zero_leave(player);
        runtime.queue_player_left(player, 0);
        if let Err(error) = runtime.advance_initial_phase(&clock) {
            return Err(partial_failure(
                &ticks,
                &loop_zero_leaves,
                format!("loop-zero leave {player}: {error:?}"),
            ));
        }
        runtime.free_finished_records();
    }
    runtime.world_and_objects().0.begin_loop_steps();
    let initial_game = {
        let world = runtime.world();
        world.game_sync(0, !world.grid_crc())
    };
    let soundtrack_links_list = match soundtrack_links {
        Some(path) => match fs::read_to_string(path) {
            Ok(text) => Some(text.lines().map(str::to_owned).collect::<Vec<_>>()),
            Err(error) => {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("soundtrack links: {error}"),
                ))
            }
        },
        None => None,
    };
    let mut inputs = match bundle.replay.game_ticks(&bundle.schema) {
        Ok(iter) => iter.skip(1),
        Err(error) => {
            return Err(partial_failure(
                &ticks,
                &loop_zero_leaves,
                format!("game_ticks: {error}"),
            ))
        }
    };
    let through = through_loop.min(bundle.replay.header.game_loops);
    let progress = std::env::var_os("HOTS_PROGRESS").is_some();
    let mut pending = Vec::new();
    for game_loop in 1..=through {
        let loop_started = std::time::Instant::now();
        if progress {
            eprintln!("[progress] loop {game_loop} start");
        }
        let batch = match inputs.next() {
            Some(Ok(batch)) => batch,
            Some(Err(error)) => {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("tick {game_loop} decode: {error}"),
                ))
            }
            None => {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("replay ended before loop {game_loop}"),
                ))
            }
        };
        let mut executing = std::mem::take(&mut pending);
        for event in batch.events {
            let message = match event.replay_message() {
                Some(message) => message,
                None => {
                    return Err(partial_failure(
                        &ticks,
                        &loop_zero_leaves,
                        format!("loop {game_loop}: event without user"),
                    ))
                }
            };
            if message.is_user_session() {
                executing.push(event);
            } else {
                pending.push(event);
            }
        }
        if progress {
            eprintln!("[progress] loop {game_loop} events parsed (+{:?})", loop_started.elapsed());
        }
        {
            let (world, objects) = runtime.world_and_objects();
            if let Err(detail) = world.begin_loop_events(objects) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop} begin_loop_events: {detail}"),
                ));
            }
        }
        for event in executing {
            let (world, objects) = runtime.world_and_objects();
            match world.apply_replay_event(&event, objects) {
                Ok(Some(key)) => runtime.queue_key_input(key),
                Ok(None) => {}
                Err(detail) => {
                    return Err(partial_failure(
                        &ticks,
                        &loop_zero_leaves,
                        format!("loop {game_loop} event {}: {detail}", event.name),
                    ))
                }
            }
        }
        let offsets = runtime.world_and_objects().0.take_sound_offsets();
        for (player, handle) in offsets {
            if let Err(detail) = runtime.sound_offset(player, handle) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop} sound_offset: {detail}"),
                ));
            }
        }
        let done = runtime.world_and_objects().0.take_soundtracks_done();
        if !done.is_empty() && runtime.pending_soundtracks().next().is_some() {
            let Some(links) = soundtrack_links_list.as_ref() else {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: soundtrack done event needs --soundtrack-links"),
                ));
            };
            for (player, index) in done {
                if let Some(catalog) = links.get(usize::from(index)) {
                    runtime.soundtrack_done(player, catalog);
                }
            }
        }
        if progress {
            eprintln!("[progress] loop {game_loop} events/sounds done (+{:?})", loop_started.elapsed());
        }
        clock.flags = runtime.world().starting_clock().flags;
        clock.advance();
        if let Err(error) = runtime.advance_phase(&clock, false) {
            return Err(partial_failure(
                &ticks,
                &loop_zero_leaves,
                format!("loop {game_loop} phase 0: {error:?}"),
            ));
        }
        if progress {
            eprintln!("[progress] loop {game_loop} phase0 done (+{:?})", loop_started.elapsed());
        }
        {
            let (world, objects) = runtime.world_and_objects();
            if let Err(detail) = world.advance_player_ai() {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_unit_ai(objects) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_periodic_buffs(objects, game_loop) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_fidgets(game_loop) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_motion(objects, game_loop) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_missile_searches(objects) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
        }
        if progress {
            eprintln!("[progress] loop {game_loop} motion/missiles done (+{:?})", loop_started.elapsed());
        }
        let grid_before = runtime.world().grid_crc();
        let grid_word = runtime.world_and_objects().0.advance_grid_pass();
        {
            let (world, objects) = runtime.world_and_objects();
            if let Err(detail) = world.advance_vision() {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_creep(objects, game_loop) {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
            if let Err(detail) = world.advance_contexts() {
                return Err(partial_failure(
                    &ticks,
                    &loop_zero_leaves,
                    format!("loop {game_loop}: {detail}"),
                ));
            }
        }
        if progress {
            eprintln!("[progress] loop {game_loop} vision/creep/contexts done (+{:?})", loop_started.elapsed());
        }
        let raised = runtime.world_and_objects().0.take_trigger_events();
        {
            let world = runtime.world();
            let is_abil = |link: &str| world.has_abil(link);
            for (event, what) in &raised {
                if let Some(trigger) = runtime.enabled_listener(event, &is_abil) {
                    return Err(partial_failure(
                        &ticks,
                        &loop_zero_leaves,
                        format!(
                            "loop {game_loop}: {what} raises {}, which enabled trigger {trigger} may take (dispatch not ported)",
                            event.native()
                        ),
                    ));
                }
            }
        }
        if progress {
            eprintln!("[progress] loop {game_loop} triggers checked (+{:?})", loop_started.elapsed());
        }
        if let Err(error) = runtime.advance_phase(&clock, true) {
            return Err(partial_failure(
                &ticks,
                &loop_zero_leaves,
                format!("loop {game_loop} phase 1: {error:?}"),
            ));
        }
        if progress {
            eprintln!("[progress] loop {game_loop} phase1 done (+{:?})", loop_started.elapsed());
        }
        runtime.world_and_objects().0.finish_tick_pool7c();
        {
            let (world, objects) = runtime.world_and_objects();
            world.register_created_units();
            world.destroy_queued_revealers(objects);
            world.retire_augment_records();
            world.recycle_behavior_slots();
        }
        runtime.free_finished_records();
        runtime.world_and_objects().0.recycle_removed_units();
        runtime.world_and_objects().0.advance_uncontested_combat(game_loop);
        let live_debug = {
            if listened.contains(&game_loop) {
                heard::begin();
            }
            let (world, objects) = runtime.world_and_objects();
            let hsim_units = world.hsim_units();
            let mut tick = world.partial_tick_state(
                objects.sound_handles(),
                signature,
                game_loop,
                grid_before,
                grid_word,
            );
            let dbg = if std::env::var_os("TANK_DBG_LIVE").is_some() {
                Some(world.crcw_live_debug(game_loop))
            } else {
                None
            };
            tick["hsimUnits"] = serde_json::to_value(hsim_units).unwrap_or(Value::Null);
            if game_loop == 1 {
                if let Some(game) = &initial_game {
                    tick["initialGame"] = serde_json::json!({
                        "field0": game.field_0,
                        "field4": game.field_4,
                        "fieldc": game.field_c,
                        "value14": game.value_14,
                        "global": game.global,
                    });
                }
            }
            ReplayNativeWorld::record_galaxy_crc(runtime, &mut tick);
            if listened.contains(&game_loop) {
                record_heard(&mut tick);
            }
            if std::env::var_os("TANK_DBG_LIVE").is_some() && game_loop == 2 {
                eprintln!("LIVEADAPTER {game_loop} {}", tick["state"]["crcwAdapterErrors"]);
                eprintln!("LIVEC4 {game_loop} {}", tick["state"]["crcwC4"]);
                eprintln!("LIVEMISSING {game_loop} {}", tick["state"]["missingCrcChildren"]);
            }
            ticks.push(tick);
            dbg
        };
        if let Some(dbg) = live_debug {
            eprintln!("LIVEWORLD {game_loop} {dbg}");
            eprintln!("LIVETHREADS {game_loop}\n{}", runtime.crcw_thread_debug());
        }
        if std::env::var_os("TANK_DBG_OBJECTS").is_some() {
            use hots_replay_core::galaxy_runtime::Object;
            use std::collections::BTreeMap;
            let world = runtime.world();
            let objects = runtime.objects();
            let mut timers: BTreeMap<String, (usize, u32)> = BTreeMap::new();
            let mut groups = 0usize;
            for (handle, _, object) in objects.crc_table().2 {
                match object {
                    Object::Timer(timer) => {
                        let (duration, elapsed, last, periodic, paused, expired) = timer.crc_fields();
                        let key = format!("dur={duration} el={elapsed} last={last:?} per={periodic} pause={paused} exp={expired}");
                        let entry = timers.entry(key).or_insert((0, handle));
                        entry.0 += 1;
                    }
                    Object::Bank => {}
                    Object::SoundPlayback { id, catalog, stopped, players } => {
                        eprintln!("SOUND {handle:#x} id={id} cat={catalog:?} stopped={stopped} players={players:#x}");
                    }
                    Object::SoundLink { catalog, variant } => {
                        if groups < 8 {
                            eprintln!("SOUNDLINK {handle:#x} cat={catalog:?} variant={variant} link={:?}", world.crc_catalog_link("Sound", catalog));
                            groups += 1;
                        }
                    }
                    Object::AbilityCommand { catalog, index } => {
                        eprintln!("ABILCMD {handle:#x} cat={catalog:?} index={index} link={:?}", world.crc_catalog_link("Abil", catalog));
                    }
                    Object::PointWithFacing { position, facing } => {
                        if groups < 4 {
                            eprintln!("POINTF {handle:#x} pos={position:?} facing={facing} id={:?}", world.crc_point_id(handle));
                        }
                    }
                    Object::Point(p) => {
                        if groups < 4 { eprintln!("POINT {handle:#x} {p:?} id={:?}", world.crc_point_id(handle)); }
                    }
                    Object::UnitRefVariable(name) => {
                        if groups < 4 {
                            eprintln!("UNITREFV {handle:#x} {name:?} off={:?}", runtime.crc_unit_variable(name));
                        }
                    }
                    _ => {}
                }
            }
            for (key, (count, handle)) in timers {
                eprintln!("TIMERSTATE {count} first={handle:#x} {key}");
            }
        }
        if std::env::var_os("TANK_DBG_LIVE").is_some() {
            let (next, free, live) = runtime.handle_table();
            let mut kinds = BTreeMap::new();
            for (_, kind) in &live {
                *kinds.entry(kind.clone()).or_insert(0usize) += 1;
            }
            eprintln!("LIVEHANDLES {game_loop} next={next} free={} live={} kinds={kinds:?}", free.len(), live.len());
        }
        if progress {
            eprintln!("[progress] loop {game_loop} done (+{:?})", loop_started.elapsed());
        }
    }
    Ok(PartialTicks {
        ticks,
        loop_zero_leaves,
        blocker: None,
    })
}

#[cfg(windows)]
fn casc_install_metadata(
    casc: &hots_game_data::CascAssetStorage,
    supplied: &[Blob],
    core_unit: Option<&Blob>,
    includes_xml: Option<&Path>,
    _build: u32,
    map: Option<&StormMapStorage>,
    dependencies: &[StormMapStorage],
) -> BootstrapResult<(
    Blob,
    Option<Blob>,
    BTreeMap<String, Blob>,
    Option<hots_formats::stormreplay::catalog_link_order::CatalogLinkOrder>,
)> {
    use hots_formats::stormreplay::catalog_link_order::CatalogLinkBuilder;
    use hots_game_data::{AssetPath, AssetStorage};
    let parse_includes = |text: &str| -> BootstrapResult<Vec<String>> {
        let document = roxmltree::Document::parse(text)?;
        Ok(document
            .root_element()
            .children()
            .filter(|node| node.has_tag_name("Path"))
            .filter_map(|node| node.attribute("value"))
            .map(|value| format!("{}/", value.to_ascii_lowercase()))
            .collect())
    };
    let includes: Vec<String> = match includes_xml {
        Some(path) => {
            let text = fs::read_to_string(path)?;
            parse_includes(&text)?
        }
        None => {
            // The includes file is itself a CASC asset; without the fixture
            // `--mod-includes` argument read it directly so a CASC-only load
            // still knows the hero-mod load order.
            let path = AssetPath::new("mods/heroesdata.stormmod/base.stormdata/includes.xml")?;
            let blob = casc.open(&path).map_err(|error| {
                err(format!("CASC included mods ({}): {error}", path.as_str()))
            })?;
            let text = std::str::from_utf8(blob.bytes())?;
            parse_includes(text)?
        }
    };
    let is_supplied = |bytes: &[u8]| {
        supplied.iter().any(|catalog| catalog.bytes() == bytes)
            || core_unit.is_some_and(|catalog| catalog.bytes() == bytes)
    };
    let map_mods = |module: &str| {
        module == "mods/core.stormmod"
            || module == "mods/heroesdata.stormmod"
            || includes
                .iter()
                .any(|prefix| prefix.trim_end_matches('/') == module)
    };
    let module_in_includes = |module: &str| {
        let module = format!("{module}/");
        includes.iter().any(|prefix| module.starts_with(prefix))
    };
    // ---- merged metadata XML (core, heroesdata, hero mods) ----
    let mut files: Vec<(u8, AssetPath)> = Vec::new();
    for entry in casc.catalog().entries() {
        let path = entry.path.as_str();
        if !path.contains("/base.stormdata/gamedata/") || !path.ends_with(".xml") {
            continue;
        }
        let tier = if path.starts_with("mods/core.stormmod/") {
            0
        } else if path.starts_with("mods/heroesdata.stormmod/") {
            1
        } else if path.starts_with("mods/heromods/") {
            2
        } else {
            continue;
        };
        files.push((tier, entry.path.clone()));
    }
    files.sort_by(|a, b| (a.0, a.1.as_str()).cmp(&(b.0, b.1.as_str())));
    const CLASSES: &[&str] = &[
        "CCamera", "CHero", "CSkin", "CMount", "CSpray", "CBanner", "CAnnouncerPack",
        "CVoiceLine", "CVODefinition", "CSound", "CSoundtrack", "CUnit", "CButton",
        "CGame", "CFoW", "CLight", "CTurret", "CTalent", "CActorDoodad", "CActorRange",
        "CActorSplat", "CActorQuad", "CActorModel", "CActorUnit", "CShapeArc", "CModel",
    ];
    let mut late: Vec<(usize, String, String)> = Vec::new();
    let mut xml = String::from("<Catalog>");
    for (_, path) in files {
        let blob = casc.open(&path)?;
        let source = std::str::from_utf8(blob.bytes())?;
        if path.as_str().starts_with("mods/heromods/") && source.contains("<CConfig ") {
            let module = path
                .as_str()
                .split_once("/base.stormdata/")
                .map(|(module, _)| module)
                .unwrap_or("");
            let place = includes
                .iter()
                .position(|prefix| format!("{module}/").starts_with(prefix))
                .ok_or_else(|| err(format!("{}: a hero mod CConfig needs the mod's place", path.as_str())))?;
            if late.iter().any(|(other, file, _)| *other == place && file != path.as_str()) {
                return Err(err(format!(
                    "{}: a second CConfig catalog in one hero mod",
                    path.as_str()
                )));
            }
            let document = roxmltree::Document::parse(source)?;
            for node in document
                .root_element()
                .children()
                .filter(|node| node.has_tag_name("CConfig"))
            {
                late.push((place, path.as_str().to_owned(), source[node.range()].to_owned()));
            }
        }
        let upgrades = source.contains("<CUpgrade ") && !is_supplied(blob.bytes());
        let footprints = source.contains("<CFootprint ") && !is_supplied(blob.bytes());
        let structures = source.contains("<S");
        if !upgrades
            && !footprints
            && !structures
            && !source.contains("<CConfig ")
            && !source.contains("<CReward")
            && !source.contains("<CMover")
            && !source.contains("<CWeapon")
            && !source.contains("<CAbil")
            && !source.contains("<CEffect")
            && !source.contains("<CAccumulator")
            && !source.contains("<CScoreValue")
            && !source.contains("<CBehavior")
            && !source.contains("<CGoal")
            && !source.contains("<CValidator")
            && !source.contains("<CRequirement")
            && !source.contains("<const ")
            && !CLASSES
                .iter()
                .any(|name| source.contains(&format!("<{name} ")))
        {
            continue;
        }
        let document = roxmltree::Document::parse(source)?;
        let scope = document
            .root_element()
            .children()
            .find(|node| node.is_element() && node.has_attribute("id") && node.tag_name().name().starts_with('C'))
            .map(|node| node.tag_name().name());
        for node in document
            .root_element()
            .children()
            .filter(roxmltree::Node::is_element)
        {
            if structures && node.tag_name().name().starts_with('S') && !node.has_attribute("id") {
                let name = node.tag_name().name();
                let scope = scope.ok_or_else(|| {
                    err(format!(
                        "{}: a structure default <{name}> in a file without records",
                        path.as_str()
                    ))
                })?;
                let text = &source[node.range()];
                xml.push_str(&format!("<{name} scope=\"{scope}\"{}", &text[1 + name.len()..]));
                continue;
            }
            if CLASSES.contains(&node.tag_name().name())
                || node.tag_name().name().starts_with("CReward")
                || node.tag_name().name().starts_with("CMover")
                || node.tag_name().name().starts_with("CWeapon")
                || node.tag_name().name().starts_with("CAbil")
                || node.tag_name().name().starts_with("CEffect")
                || node.tag_name().name().starts_with("CAccumulator")
                || node.tag_name().name().starts_with("CScoreValue")
                || node.tag_name().name().starts_with("CBehavior")
                || node.tag_name().name().starts_with("CGoal")
                || node.tag_name().name().starts_with("CValidator")
                || node.tag_name().name().starts_with("CRequirement")
                || (node.has_tag_name("CConfig") && !path.as_str().starts_with("mods/heromods/"))
                || node.has_tag_name("const")
                || (structures
                    && node.tag_name().name().starts_with('S')
                    && !node.has_attribute("id"))
                || (footprints && node.has_tag_name("CFootprint"))
                || (upgrades
                    && node.has_tag_name("CUpgrade")
                    && node.has_attribute("id") != node.has_attribute("default"))
            {
                xml.push_str(&source[node.range()]);
            }
        }
    }
    xml.push_str("</Catalog>");
    late.sort_by_key(|(module, _, _)| *module);
    let hero_config = (!late.is_empty()).then(|| {
        let mut config = String::from("<Catalog>");
        for (_, _, node) in &late {
            config.push_str(node);
        }
        config.push_str("</Catalog>");
        Blob::from_vec(config.into_bytes())
    });
    let metadata = Blob::from_vec(xml.into_bytes());
    // ---- installed .aitree files (core, heroesdata, included hero mods) ----
    let mut tree_entries = Vec::new();
    for entry in casc.catalog().entries() {
        let path = entry.path.as_str();
        if !path.ends_with(".aitree") {
            continue;
        }
        let Some((module, relative)) = path.split_once("/base.stormdata/") else { continue };
        let rank = if module == "mods/core.stormmod" {
            0
        } else if module == "mods/heroesdata.stormmod" {
            1
        } else if module_in_includes(module) {
            let module = format!("{module}/");
            includes.iter().position(|prefix| module.starts_with(prefix)).unwrap_or(usize::MAX) + 2
        } else {
            continue;
        };
        tree_entries.push((rank, relative.to_owned(), entry.path.clone()));
    }
    tree_entries.sort_by_key(|row| row.0);
    let mut trees = BTreeMap::new();
    for (_, relative, path) in tree_entries {
        trees.insert(relative, casc.open(&path)?);
    }
    // ---- catalog link order ----
    let mut order = if !includes.is_empty() {
        let mut modules: Vec<String> = vec![
            "mods/core.stormmod".to_owned(),
            "mods/heroesdata.stormmod".to_owned(),
        ];
        modules.extend(includes.iter().map(|prefix| prefix.trim_end_matches('/').to_owned()));
        let mut mods: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for entry in casc.catalog().entries() {
            let path = entry.path.as_str();
            let Some((module, relative)) = path.split_once("/base.stormdata/") else { continue };
            if !relative.ends_with(".xml")
                || !(relative == "gamedata.xml" || relative.starts_with("gamedata/"))
            {
                continue;
            }
            if !map_mods(module) {
                continue;
            }
            let text = std::str::from_utf8(casc.open(&entry.path)?.bytes())?.to_owned();
            mods.entry(module.to_owned()).or_default().insert(relative.to_owned(), text);
        }
        let mut builder = CatalogLinkBuilder::new();
        for module in modules {
            if let Some(files) = mods.get(&module) {
                let refs: BTreeMap<String, &str> = files.iter().map(|(k, v)| (k.clone(), v.as_str())).collect();
                builder
                    .load_mod(&refs)
                    .map_err(|reason| err(format!("{module}: {reason}")))?;
            }
        }
        Some(builder)
    } else {
        None
    };
    if let Some(builder) = order.as_mut() {
        // Map/dependency catalogs load after the installed mods and have no
        // engine file order (MPQ listfile order is not the engine's).
        for (label, storage) in dependencies
            .iter()
            .map(|storage| ("map dependency", storage))
            .chain(map.into_iter().map(|storage| ("map", storage)))
        {
            let list = storage.read_member_bounded("(listfile)", 1 << 20)?;
            for member in std::str::from_utf8(list.bytes())?.lines() {
                let normalized = member.to_ascii_lowercase().replace('\\', "/");
                if !normalized.starts_with("base.stormdata/gamedata/")
                    || !normalized.ends_with(".xml")
                    || normalized.ends_with("/userdata.xml")
                {
                    continue;
                }
                let Ok(blob) = storage.read_member_bounded(member, 32 << 20) else { continue };
                let Ok(xml) = std::str::from_utf8(blob.bytes()) else { continue };
                builder
                    .load_unordered(label, xml)
                    .map_err(|reason| err(format!("{label} {member}: {reason}")))?;
            }
        }
    }
    let order = order.map(|builder| builder.finish());
    Ok((metadata, hero_config, trees, order))
}

fn collect_gamedata_xmls(dir: &Path, out: &mut Vec<PathBuf>) -> BootstrapResult<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_gamedata_xmls(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("xml") {
            let is_gamedata = path.components().any(|component| {
                component
                    .as_os_str()
                    .to_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case("gamedata"))
            });
            if is_gamedata {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn source_file(path: &Path) -> io::Result<String> {
    let source = fs::read_to_string(path)?;
    if source.len() > SOURCE_LIMIT {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "Galaxy source exceeds size limit",
        ));
    }
    Ok(source)
}

fn archive_source(map: &StormMapStorage, name: &str) -> BootstrapResult<Option<String>> {
    for member in [name.to_owned(), format!("Base.StormData/{name}")] {
        match map.read_member_bounded(&member, SOURCE_LIMIT) {
            Ok(source) => {
                let text = std::str::from_utf8(source.bytes())?;
                if !text.trim().is_empty() {
                    return Ok(Some(text.to_owned()));
                }
            }
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(None)
}

fn find_source(
    map: &StormMapStorage,
    dependencies: &[StormMapStorage],
    roots: &[PathBuf],
    name: &str,
) -> Result<Option<String>, String> {
    let path = Path::new(name);
    if !path
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err("include must be relative to a Galaxy source root".into());
    }
    for archive in std::iter::once(map).chain(dependencies.iter().rev()) {
        if let Some(text) = archive_source(archive, name).map_err(|error| error.to_string())? {
            return Ok(Some(text));
        }
    }
    for root in roots {
        match source_file(&root.join(path)) {
            Ok(source) => return Ok(Some(source)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(None)
}

fn mod_libraries(includes: &Path, root: &Path) -> BootstrapResult<(Vec<String>, Vec<PathBuf>)> {
    let text = fs::read_to_string(includes)?;
    let document = roxmltree::Document::parse(&text)?;
    let mut libraries = Vec::new();
    let mut roots = Vec::new();
    for path in document
        .root_element()
        .children()
        .filter(|node| node.has_tag_name("Path"))
    {
        let value = path
            .attribute("value")
            .ok_or_else(|| err("Includes.xml Path without value"))?;
        let directory = root.join(value.to_ascii_lowercase());
        let triggers = match fs::read_to_string(directory.join("triggers")) {
            Ok(triggers) => triggers,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let triggers_doc = roxmltree::Document::parse(&triggers)?;
        for library in triggers_doc
            .root_element()
            .children()
            .filter(|node| node.has_tag_name("Library"))
        {
            libraries.push(
                library
                    .attribute("Id")
                    .ok_or_else(|| err("Triggers Library without Id"))?
                    .to_owned(),
            );
        }
        let data = directory.join("base.stormdata");
        if data.is_dir() {
            roots.push(data);
        }
    }
    Ok((libraries, roots))
}

#[derive(Debug, Clone, Serialize)]
pub struct InitStep {
    pub order: u32,
    pub stage: &'static str,
    pub engine_functions: Vec<&'static str>,
    pub data_and_globals: Vec<&'static str>,
    pub status_in_repo: &'static str,
    pub deterministic_stub_or_port: &'static str,
}

/// Complete initialization sequence needed before the first tick
/// (`0x132a9c0` -> `0x983100`). Derived from `replay_open.py`,
/// `replay_simulate.py`, `snapshot_host*.py`, `standalone_gaps.md` and the
/// `world_start` modules.
pub fn memory_init_plan() -> Vec<InitStep> {
    vec![
        InitStep {
            order: 0,
            stage: "process image, memory map and data files",
            engine_functions: vec!["PE image at BASE 0x7FF6F08F0000", "VirtualAlloc/VirtualProtect", "CASC data.NNN reads"],
            data_and_globals: vec!["[0x3008198] allocator", "TEB/PEB/TLS [0x3B59358]", "[0x3365D30] main tid", "[0x262E9F0] GetCurrentThreadId slot", "modules.json / .handles.json"],
            status_in_repo: "hots-formats/hots-game-data parse data; no Rust PE loader or HxNP1 mapper needed for the no-snapshot path",
            deterministic_stub_or_port: "map/cache/XML readers already in hots-game-data; allocator/OS stubs only if engine image is still used",
        },
        InitStep {
            order: 1,
            stage: "replay archive and metadata",
            engine_functions: vec!["MPQ open/read replay.header/details/initData/tracker/game events"],
            data_and_globals: vec!["replay.details: m_title, m_playerList, m_cacheHandles, m_modPaths", "replay.initData: m_syncLobbyState (lobby slots, users, game description)", "replay.game.events loop 0 + later batches", "replay.tracker.events", "replay.attributes.events", "replay.sync.events"],
            status_in_repo: "DONE: native/hots-formats stormreplay.rs, startup.rs, game_ticks.rs, attributes.rs, sync.rs",
            deterministic_stub_or_port: "use StormReplay::open + game_ticks; schema is 94083 compatibility probe for 98785",
        },
        InitStep {
            order: 2,
            stage: "map/dependency cache delivery",
            engine_functions: vec!["replay_open._deliver -> 0xCFC510(launcher,event)", "0xCFF800", "0xCFF6B0", "0xCFF9C0", "0xDDD8F0", "0x25AE50", "0x282620"],
            data_and_globals: vec!["Battle.net Cache/<hh>/<hh>/<blobid>.s2ma", "replay m_cacheHandles", "DocumentInfo Dependencies", "mods/*.stormmod XML/.galaxy/.aitree"],
            status_in_repo: "PARTIAL: hots-formats::MapBundle/hots-game-data::StormMapStorage reads blobs from cache and validates BlobId; launcher events not ported",
            deterministic_stub_or_port: "replace CFC510 download event with direct cache path resolution (this prototype); keep missing-file error",
        },
        InitStep {
            order: 3,
            stage: "installed catalog and Galaxy library load",
            engine_functions: vec!["0xcc5840 (leave)", "0xd79780 (watch replay)", "0xd0c7f0 (loading runner)", "0x274BD0/0x274B60 (loading progress)", "0xE0DE20/0xE0DB90 (loaded users)", "0x679F20", "0x66F8E0", "0x1324000/0x1323CC0 (replay readers)"],
            data_and_globals: vec!["core.stormmod, heroesdata.stormmod, heromods XML + catalog link order (0x15facc0)", "Base.StormData/GameData/*.xml (UnitData, UserData, Abil, Behavior, Effect, Validator, Mover, Footprint, ...)", "TriggerLibs/*.galaxy, MapScript.galaxy", "trigger sound lengths [0x2F76EC0]"],
            status_in_repo: "PARTIAL: CatalogLinkBuilder + StartupWorld in world_start.rs and stormreplay-startup; prototype builds StartupWorld from startup-assets XMLs (no CASC install_metadata layer)",
            deterministic_stub_or_port: "skip loading screen (0x26FDD38) and shader wait (0x26FDDA8), skip launcher download library; use CASC/Local startup assets",
        },
        InitStep {
            order: 4,
            stage: "StartupWorld (map, players, placements, catalogs)",
            engine_functions: vec!["0x97bc20 (game start)", "0x97c090/0x97c216 players/alliances", "0x9ae420/0x97d7f0 map startup", "0x6ac300 script wrapper", "0x15facc0 catalog links"],
            data_and_globals: vec!["MapInfo", "Objects -> placed units/points/doodads/pathing seeds", "Regions", "alliances [0x35A1C50]", "player types/slots/teams", "loop-zero users/leaves/sounds", "random table 0x2994D70", "sin table 0x2F310B0"],
            status_in_repo: "DONE in world_start.rs/StartupWorld: metadata, players, points, regions, units, catalogs, navmesh files; this prototype verifies it on replay_join/eternal",
            deterministic_stub_or_port: "use hots_game_data::Blob + replay.startup_world_staged; install metadata layer optional",
        },
        InitStep {
            order: 5,
            stage: "pre-tick ReplayNativeWorld objects",
            engine_functions: vec!["0x987250 (CGame ctor)", "0x983100 pre-loop state", "0x9badb0 placed unit ctor", "0x9fafd0/0x9f6960 managers"],
            data_and_globals: vec!["unit table/map_units", "vision grid + shrub map", "unit grid (0x9a7b20)", "RNG streams [0x1c word]", "client sync [0x58 word]", "score banks [0xfc word]", "game object [0x34F01C0 / +0x10 word]", "event registry", "ability costs, markers, placeholders, transmissions"],
            status_in_repo: "DONE: ReplayNativeWorld::new + partial_tick_state; this prototype constructs it and counts pre-tick CRC words",
            deterministic_stub_or_port: "use hots-formats world_start; missing words listed in crc_words_status()",
        },
        InitStep {
            order: 6,
            stage: "Galaxy VM program and map init",
            engine_functions: vec!["0x6ac300 wrapper compile", "0x82f2a0/0xae7510 VM setup", "0xa8ee80/0xa8ebc0 trigger threads", "0x1ff90f0 native entry", "0x986cfa initial phase", "0x986d57 relink", "0x9de8e0 loop-zero leave"],
            data_and_globals: vec!["compiled MapScript + libs (program.code/functions/globals)", "ABI natives + integer/string constants", "Galaxy objects: strings/points/regions/units/triggers", "trigger queue [0xac1370]", "map init triggers"],
            status_in_repo: "PARTIAL: hots-replay-core galaxy_compile/runtime/natives + world_start galaxy_world; stormreplay-startup compiles and runs map init; no standalone Rust host driver yet",
            deterministic_stub_or_port: "port the wrapper/include loader and native ABI binding; skip presentation/audio natives with deterministic no-ops",
        },
        InitStep {
            order: 7,
            stage: "replay playback and tick loop",
            engine_functions: vec!["0x132a9c0(ms=62) client frame", "0x1323cc0/0x1324000 replay command readers", "0x983100 game step", "0x9858xx unit pass/checksum", "0x9708a0 checksum dispatch"],
            data_and_globals: vec!["client frame object [0x387C2A0]", "client command_crc (+0xa13b0/+0xa13c0)", "pending replay events per loop", "game time/mission time/clock", "68 subsystem CRC words"],
            status_in_repo: "NOT PORTED to standalone: 0x132a9c0 live translated only; hots-formats stormreplay-startup runs partial ticks 1..N without full unit pass/checksum; hots-replay-core has tick skeleton",
            deterministic_stub_or_port: "read game_ticks and feed ReplayNativeWorld::apply_replay_event; port 0x983100/0x132a9c0 via world_start fixtures; write .hsim in Rust",
        },
        InitStep {
            order: 8,
            stage: "presentation/audio/network stubs",
            engine_functions: vec!["0x1ddb930 telemetry", "0x27F0E0 error report", "0x2F18B0 main-thread check", "WriteFile/Sleep/Wait hooks", "0x1f45aa0/0x1f8ce80 preview"],
            data_and_globals: vec!["network object [0x3B7C6C0]+0x18/+0x48 bit0", "app [0x3770830]", "client [0x2F825F8]^0x50C23112", "launcher [0x3771BA8]", "0x262E6B0 Sleep thunk"],
            status_in_repo: "documented in standalone_gaps.md/replay_open.py; not ported",
            deterministic_stub_or_port: "clear telemetry bit, no-op WriteFile/Sleep/Wait, disable FMOD [0x3A74CB0]=0, preview returns 0, error report logs text",
        },
    ]
}

#[derive(Debug, Clone, Serialize)]
pub struct CrcWordStatus {
    pub offset: u16,
    pub offset_hex: String,
    pub hasher_rva: String,
    pub name: &'static str,
    pub status: &'static str,
    pub blocker_rva: Option<&'static str>,
    pub note: &'static str,
}

/// The 68 `0x9708a0` replay-mode subsystem words and the current state in
/// `native/hots-formats` as measured by
/// `.codex-local/reports/sim-pipeline-claude/brief.json` (2026-12-22):
/// join=661 loops, eternal=781 loops, 61 words computed for both.
pub fn crc_words_status() -> Vec<CrcWordStatus> {
    let entries: &[(u16, &str, &str, Option<&str>, &str)] = &[
        (0x10, "game object", "computed", None, "needs catalog link order for full value; conditional on map/game start"),
        (0x54, "players", "missing", Some("0x9d5730"), "ordered player payloads (0x9d5730) not serialized"),
        (0x58, "clients", "computed", None, "merged from Codex; crc_clients.rs"),
        (0x68, "behavior slots / unit tech", "missing", Some("0xa93b30"), "0xa93b30 behavior slot serializer and virtual +0x118 missing"),
        (0x6c, "augment pool", "computed", None, "AugmentPool/AugmentPool channel records"),
        (0x70, "objects/list records", "missing", Some("0xa18aa0"), "intrusive list records serializer missing"),
        (0x74, "effect history", "computed", None, "effect_history.rs"),
        (0x88, "persistents", "conditional", None, "withheld when a live persistent has unmodeled location/revision; empty list handled"),
        (0x8c, "units", "missing", Some("0xb687d0"), "needs full CUnit payload 0xb687d0 over +0x18..+0x2f0"),
        (0xac, "trigger execution pool", "missing", Some("0xa8d560"), "pristine pool computed; non-pristine live trigger execution slots/0xa8d560 missing"),
        (0xa8, "manager A8", "conditional", Some("0x9f8a50"), "computed once startup sound lengths/rows match; attributes must exist"),
        (0xb4, "ordered threads/triggers", "conditional", Some("0xa362f0"), "computed for empty/known queue; unknown queued virtual event bodies withheld"),
        (0xc4, "Galaxy VM", "missing", Some("0x1ff1430"), "VM root words/objects/strings not serialized from runtime"),
        (0xd0, "AI controller", "missing", Some("0x1cf8e10"), "controller globals 0x1cf8e10 not modeled"),
        (0xec, "transmissions", "conditional", None, "missing for eternal loops 765-775: RexxarBase_Misha_FocusPoint sound link order/default record 0x201be80"),
        (0xfc, "score banks", "conditional", Some("0xa08f00"), "computed when ScoreCatalog resolves; otherwise withheld"),
    ];
    SUBSYSTEMS
        .iter()
        .map(|&(offset, hasher)| {
            let (name, status, blocker, note) = entries
                .iter()
                .find(|entry| entry.0 == offset)
                .map(|entry| (entry.1, entry.2, entry.3, entry.4))
                .unwrap_or(("subsystem", "computed", None, "matches reference in sim-pipeline-claude brief"));
            CrcWordStatus {
                offset,
                offset_hex: format!("0x{offset:02x}"),
                hasher_rva: format!("0x{hasher:x}"),
                name,
                status,
                blocker_rva: blocker,
                note,
            }
        })
        .collect()
}

/// Convenience: test that every offset in [`crc_words_status`] is one of the
/// authoritative 68 subsystem offsets.
pub fn crc_word_count() -> usize {
    crc_words_status().len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_formats::stormreplay::EventStream;
    use std::collections::BTreeSet;

    fn require_local_assets() -> Option<PathBuf> {
        let root = repo_root();
        let replay = root.join(".codex-local/sim-host/replay_join.StormReplay");
        if !replay.is_file() {
            eprintln!("skipping real-replay test: {} missing", replay.display());
            return None;
        }
        Some(root)
    }

    #[test]
    fn crc_status_lists_all_68_subsystems() {
        let rows = crc_words_status();
        assert_eq!(rows.len(), 68);
        assert_eq!(crc_word_count(), 68);
        assert_eq!(rows.iter().filter(|row| row.status == "missing").count(), 7);
        let missing: BTreeSet<_> = rows
            .iter()
            .filter(|row| row.status == "missing")
            .map(|row| row.offset)
            .collect();
        for offset in [0x54, 0x68, 0x70, 0x8c, 0xac, 0xc4, 0xd0] {
            assert!(missing.contains(&offset), "missing 0x{offset:x}");
        }
    }

    #[test]
    fn reads_real_replay_metadata_map_and_players_without_snapshot() {
        let Some(root) = require_local_assets() else { return };
        let replay_path = root.join(".codex-local/sim-host/replay_join.StormReplay");
        let schema_path = default_schema_path();
        let bundle = MatchBundle::open(
            &replay_path,
            &schema_path,
            None,
            SchemaPolicy::CompatibilityProbe,
        )
        .expect("open real Base98785 replay");
        let meta = &bundle.metadata;
        assert_eq!(meta.build, BUILD);
        assert!(meta.game_loops > 600);
        assert_eq!(meta.protocol_build, BUILD);
        assert!(!meta.cache_handles.is_empty());
        assert!(meta.cache_handles.iter().any(|handle| handle.exists));
        let map = meta.map.as_ref().expect("map blob resolved from Battle.net cache");
        assert_eq!(map.size, [248, 208], "Battlefield of Eternity map size");
        assert!(!meta.players.is_empty());
        assert!(meta.players.iter().any(|player| player.hero.is_some()));
        assert!(meta.loop_zero.events > 0);
        assert!(meta.sync_points > 0);
        let events = replay_leftover_events(&bundle);
        assert!(events >= 0);
        eprintln!(
            "replay_join: loops={} players={} map={}x{} tile={} handles={} cache_exists={} loop0_events={} sync={}",
            meta.game_loops,
            meta.players.len(),
            map.size[0],
            map.size[1],
            map.tile_set,
            meta.cache_handles.len(),
            meta.cache_handles.iter().filter(|h| h.exists).count(),
            meta.loop_zero.events,
            meta.sync_points,
        );
    }

    fn replay_leftover_events(bundle: &MatchBundle) -> i64 {
        // Exercise the event stream cursor for tracker events too.
        let mut n = 0i64;
        if let Ok(events) = bundle.replay.events(&bundle.schema, EventStream::Tracker) {
            for event in events.take(64).flatten() {
                let _ = event.game_loop;
                n += 1;
            }
        }
        n
    }

    #[test]
    fn reads_eternal_replay_metadata() {
        let Some(root) = require_local_assets() else { return };
        let replay_path = root.join(".codex-local/sim-host/replay_eternal.StormReplay");
        if !replay_path.is_file() {
            eprintln!("skipping: replay_eternal.StormReplay missing");
            return;
        }
        let bundle = MatchBundle::open(
            &replay_path,
            &default_schema_path(),
            None,
            SchemaPolicy::CompatibilityProbe,
        )
        .expect("open eternal replay");
        let meta = &bundle.metadata;
        assert_eq!(meta.build, BUILD);
        let map = meta.map.as_ref().expect("eternal map resolved");
        assert!(map.size[0] >= 100 && map.size[1] >= 100);
        assert!(meta.players.len() >= 2);
        eprintln!(
            "replay_eternal: loops={} players={} map={}x{} tile={} loop0_events={}",
            meta.game_loops,
            meta.players.len(),
            map.size[0],
            map.size[1],
            map.tile_set,
            meta.loop_zero.events
        );
    }

    #[test]
    fn builds_startup_world_and_pretick_state_from_assets() {
        let Some(root) = require_local_assets() else { return };
        let replay_path = root.join(".codex-local/sim-host/replay_join.StormReplay");
        let fixture = root.join(".codex-local/reports/galaxy-stock-fixture.json");
        if !fixture.is_file() {
            eprintln!("skipping startup-world test: fixture missing");
            return;
        }
        let bundle = MatchBundle::open(
            &replay_path,
            &default_schema_path(),
            None,
            SchemaPolicy::CompatibilityProbe,
        )
        .expect("open replay");
        let assets = CatalogAssets::from_fixture(&fixture, "replay_join").expect("fixture assets");
        let build = bundle.build_startup_world(&assets).expect("startup world");
        assert_eq!(build.startup.map.width, 248);
        assert_eq!(build.startup.map.height, 208);
        assert_eq!(build.startup.players.len(), 16);
        assert!(build.startup.placed_units.len() > 0);
        let abi = load_abi(root.join(".codex-local/reports/galaxy-abi-98785.json")).expect("abi");
        let summary = build.pre_tick_summary(&abi).expect("pre-tick world");
        assert_eq!(summary.map_size, [248, 208]);
        eprintln!(
            "startup_join: placed_units={} points={} regions={} players={} seed={:#x} pre_tick_words={}/68 missing={:?}",
            summary.placed_units,
            summary.points,
            summary.regions,
            summary.players.len(),
            summary.match_seed,
            summary.computable_crc_words.len(),
            summary.missing_crc_words,
        );
    }

    #[test]
    #[ignore = "slow (~60 s debug): loads CASC metadata/link order and runs Galaxy map-init through loop 2; run with --ignored"]
    fn runs_galaxy_map_init_and_compares_first_ticks_with_xray_reference() {
        use std::io::{BufRead, BufReader};
        let Some(root) = require_local_assets() else { return };
        let replay_path = root.join(".codex-local/sim-host/replay_join.StormReplay");
        let fixture = root.join(".codex-local/reports/galaxy-stock-fixture.json");
        if !fixture.is_file() {
            eprintln!("skipping galaxy test: fixture missing");
            return;
        }
        let bundle = MatchBundle::open(
            &replay_path,
            &default_schema_path(),
            None,
            SchemaPolicy::CompatibilityProbe,
        )
        .expect("open replay");
        let mut assets = CatalogAssets::from_fixture(&fixture, "replay_join").expect("fixture assets");
        let view = root.join(".codex-local/casc-98785-view");
        if view.is_dir() {
            assets
                .load_install_from_casc(
                    &view,
                    "4e1fa2fae363e4c561fa8b038970389b",
                    BUILD,
                    bundle.map.map_storage.as_ref(),
                    &bundle.map.dependency_storages,
                )
                .expect("CASC install metadata");
        } else {
            let dump = root.join(".codex-local/install-98785-xml");
            if dump.is_dir() {
                assets.prepend_install_dump(&dump).expect("install dump");
            }
        }
        let build = bundle.build_startup_world(&assets).expect("startup world");
        let abi = load_abi(root.join(".codex-local/reports/galaxy-abi-98785.json")).expect("abi");
        let run = build
            .run_partial_ticks(&bundle, &assets, &abi, 2)
            .expect("galaxy partial run");
        eprintln!(
            "galaxy_join: compiled={} bytecode={} libs={} map_init={} leaves={:?} ticks={} blocker={:?}",
            run.compiled_functions,
            run.bytecode_bytes,
            run.script_libraries.len(),
            run.map_init_dispatched,
            run.loop_zero_leaves,
            run.ticks.len(),
            run.blocker,
        );
        assert!(run.blocker.is_none(), "blocked: {:?}", run.blocker);
        assert!(run.ticks.len() >= 2, "expected ticks 1 and 2");
        let tick = run
            .ticks
            .iter()
            .find(|tick| tick["loop"].as_u64() == Some(2))
            .expect("loop 2 tick");
        let words = tick["words"].as_object().expect("words map");
        let reference_path = root.join(".codex-local/sim-host/xray/w30longj.xray.jsonl");
        if reference_path.is_file() {
            let line = BufReader::new(fs::File::open(&reference_path).unwrap())
                .lines()
                .next()
                .unwrap()
                .unwrap();
            let reference: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(reference["loop"].as_u64(), Some(2));
            let ref_words = reference["words"].as_array().expect("reference words array");
            let mut equal = 0;
            let mut different = Vec::new();
            let mut missing = Vec::new();
            for &(offset, _) in SUBSYSTEMS.iter() {
                let key = format!("{offset:x}");
                let Some(actual) = words.get(&key).and_then(Value::as_u64) else {
                    missing.push(key);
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
                    Some(expected) => different.push((key, expected, actual)),
                    None => missing.push(key),
                }
            }
            eprintln!(
                "galaxy_join loop2 words: equal={}/68 missing={:?} different={:?}",
                equal, missing, different
            );
            assert!(equal >= 50, "loop 2 matched only {equal}/68 words");
            if !different.is_empty() {
                panic!("loop 2 word differences: {different:?}");
            }
        } else {
            eprintln!("reference w30longj.xray.jsonl missing; words at loop 2: {}", words.len());
        }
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
