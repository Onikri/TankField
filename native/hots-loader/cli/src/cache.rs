//! On-disk cache for the heavy CASC/Galaxy bootstrap inputs.
//!
//! The cache stores the Rust-equivalent of `--install-metadata`:
//! * merged catalog XML + optional hero-mod CConfig catalog,
//! * installed AI `.aitree` files,
//! * a canonical, fast-to-load representation of the catalog link order,
//! * the Galaxy source roots and the Galaxy ABI JSON,
//! * optional soundtrack-links text.
//!
//! Layout: `<cache-dir>/v1/<cache-key>/pack.bin` + `manifest.json` +
//! extracted `galaxy/` + `galaxy-abi-98785.json`. Nothing is written outside
//! the cache directory selected by the caller.

use crate::{LoaderError, LoadResult};
use hots_bootstrap::{CacheHandle, CatalogAssets, BUILD};
use hots_formats::stormreplay::catalog_link_order::{CatalogLinkBuilder, CatalogLinkOrder};
use hots_game_data::Blob;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const CACHE_FORMAT: u32 = 1;
pub const DEFAULT_BUILD_KEY: &str = "4e1fa2fae363e4c561fa8b038970389b";
pub const VIEW_REL: &str = ".codex-local/casc-98785-view";
const PACK_MAGIC: &[u8; 8] = b"BRPK0001";

/// One representative record class per catalog index, taken from the
/// generated `RECORD_CATALOGS` table of `hots-formats` (catalogs 5 and 32
/// have no record class and are never populated by the link builder).
const RECORD_TAGS: [&str; 92] = [
    "CAbil",
    "CAccumulator",
    "CAchievement",
    "CAchievementTerm",
    "CActor",
    "",
    "CAlert",
    "CAnnouncement",
    "CAnnouncerPack",
    "CArmor",
    "CAttachMethod",
    "CBanner",
    "CBeam",
    "CBehavior",
    "CBoost",
    "CBundle",
    "CButton",
    "CCamera",
    "CCharacter",
    "CCliff",
    "CCliffMesh",
    "CCollectionCategory",
    "CColorSpec",
    "CColorStyle",
    "CConfig",
    "CConversation",
    "CConversationState",
    "CCursor",
    "CDSP",
    "CEffect",
    "CEmoticon",
    "CEmoticonPack",
    "",
    "CFootprint",
    "CFoW",
    "CGame",
    "CGameQuestUI",
    "CGameUI",
    "CGemPack",
    "CGoal",
    "CHero",
    "CHeroMastery",
    "CHeroRole",
    "CKinetic",
    "CLensFlareSet",
    "CLight",
    "CLootChest",
    "CMap",
    "CModel",
    "CMount",
    "CMover",
    "CPhysicsMaterial",
    "CPing",
    "CPortraitPack",
    "CPreload",
    "CProductSet",
    "CRace",
    "CRequirement",
    "CRequirementAnd",
    "CReverb",
    "CReward",
    "CScoreResult",
    "CScoreValue",
    "CShape",
    "CSkin",
    "CSound",
    "CSoundExclusivity",
    "CSoundMixSnapshot",
    "CSoundtrack",
    "CSpray",
    "CStat",
    "CTalent",
    "CTalentProfile",
    "CTargetSort",
    "CTerrain",
    "CCliffDoodad",
    "CTerrainTex",
    "CTexture",
    "CTextureSheet",
    "CTile",
    "CTrophy",
    "CTurret",
    "CTypeDescription",
    "CUnit",
    "CUpgrade",
    "CUser",
    "CValidator",
    "CVODefinition",
    "CVoiceLine",
    "CVoiceOver",
    "CWater",
    "CWeapon",
];

pub fn default_view_root() -> PathBuf {
    hots_bootstrap::repo_root().join(VIEW_REL)
}

/// Override with `--cache-dir` / `MatchLoader::cache_dir`.
pub fn default_cache_dir() -> PathBuf {
    hots_bootstrap::repo_root().join(".codex-local/loader-cache")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UncertainCatalog {
    pub index: usize,
    pub name: String,
    pub known_len: usize,
    pub reason: String,
    pub links: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkOrderInfo {
    pub catalogs: usize,
    pub links: usize,
    pub tokens: usize,
    pub uncertain_catalogs: Vec<UncertainCatalog>,
    pub canonical_xml_bytes: usize,
    pub canonical_roundtrip_verified: bool,
    pub original_reasons_preserved: bool,
}

impl LinkOrderInfo {
    pub fn uncertain_count(&self) -> usize {
        self.uncertain_catalogs.len()
    }
}


#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GalaxyFileEntry {
    pub rel: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GalaxyRootEntry {
    pub original: String,
    pub cache_dir: String,
    pub files: Vec<GalaxyFileEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CacheManifest {
    pub format: u32,
    pub key: String,
    pub build: u32,
    pub build_key: String,
    pub view_root: String,
    pub pack_file: String,
    pub pack_bytes: u64,
    pub pack_sha256: String,
    pub entries: BTreeMap<String, u64>,
    pub link_order: LinkOrderInfo,
    pub galaxy_roots: Vec<GalaxyRootEntry>,
    pub abi_entry: String,
    pub abi_file: String,
    pub abi_bytes: u64,
    pub soundtrack_entry: Option<String>,
    pub soundtrack_file: Option<String>,
    pub has_hero_config: bool,
    pub ai_tree_count: usize,
    pub populated_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct LoadTimings {
    pub open_ms: f64,
    pub assets_base_ms: f64,
    pub fingerprint_ms: f64,
    pub cache_lookup_ms: f64,
    pub install_from_casc_ms: f64,
    pub canonical_link_order_ms: f64,
    pub cache_store_ms: f64,
    pub cache_load_ms: f64,
    pub build_startup_ms: f64,
    pub abi_ms: f64,
    pub pre_tick_ms: f64,
    pub partial_ticks_ms: f64,
    pub total_ms: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CacheInfo {
    pub dir: PathBuf,
    pub entry_dir: PathBuf,
    pub key: String,
    pub hit: bool,
    pub manifest_present: bool,
    pub pack_bytes: u64,
    pub link_order_links: usize,
    pub link_order_uncertain: usize,
    pub link_order_tokens: usize,
    pub galaxy_roots: Vec<String>,
    pub timings_ms: BTreeMap<String, f64>,
}

pub struct Pack {
    pub entries: BTreeMap<String, Vec<u8>>,
}

impl Pack {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, key: impl Into<String>, data: Vec<u8>) {
        self.entries.insert(key.into(), data);
    }

    pub fn insert_str(&mut self, key: impl Into<String>, text: &str) {
        self.entries.insert(key.into(), text.as_bytes().to_vec());
    }

    pub fn encode(&self) -> Vec<u8> {
        let total: usize = self
            .entries
            .iter()
            .map(|(key, data)| 4 + key.len() + 8 + data.len())
            .sum();
        let mut out = Vec::with_capacity(8 + 4 + total);
        out.extend_from_slice(PACK_MAGIC);
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for (key, data) in &self.entries {
            out.extend_from_slice(&(key.len() as u32).to_le_bytes());
            out.extend_from_slice(key.as_bytes());
            out.extend_from_slice(&(data.len() as u64).to_le_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> LoadResult<Self> {
        if bytes.len() < 12 || &bytes[..8] != PACK_MAGIC {
            return Err(LoaderError::msg("cache pack: bad magic or truncated header"));
        }
        let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let mut at = 12usize;
        let mut entries = BTreeMap::new();
        let take = |at: &mut usize, len: usize| -> LoadResult<&[u8]> {
            if bytes.len().saturating_sub(*at) < len {
                return Err(LoaderError::msg("cache pack: truncated entry"));
            }
            let slice = &bytes[*at..*at + len];
            *at += len;
            Ok(slice)
        };
        for _ in 0..count {
            let key_len = u32::from_le_bytes(take(&mut at, 4)?.try_into().unwrap()) as usize;
            let key = std::str::from_utf8(take(&mut at, key_len)?)
                .map_err(|_| LoaderError::msg("cache pack: non-UTF-8 entry name"))?
                .to_owned();
            let data_len = u64::from_le_bytes(take(&mut at, 8)?.try_into().unwrap()) as usize;
            let data = take(&mut at, data_len)?.to_vec();
            entries.insert(key, data);
        }
        if at != bytes.len() {
            return Err(LoaderError::msg(format!(
                "cache pack: {} trailing bytes",
                bytes.len() - at
            )));
        }
        Ok(Self { entries })
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn hash_bytes(hasher: &mut Sha256, tag: &str, bytes: &[u8]) {
    hasher.update((tag.len() as u32).to_le_bytes());
    hasher.update(tag.as_bytes());
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn collect_tree(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) -> LoadResult<()> {
    let read = fs::read_dir(dir).map_err(|e| LoaderError::io(dir, e))?;
    for entry in read {
        let entry = entry.map_err(|e| LoaderError::io(dir, e))?;
        let path = entry.path();
        if path.is_dir() {
            collect_tree(&path, root, out)?;
        } else {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| LoaderError::msg(format!("strip_prefix: {e}")))?
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
    Ok(())
}

fn hash_tree(hasher: &mut Sha256, dir: &Path) -> LoadResult<()> {
    hash_bytes(hasher, "root-exists", if dir.is_dir() { b"1" } else { b"0" });
    if !dir.is_dir() {
        return Ok(());
    }
    let mut files = Vec::new();
    collect_tree(dir, dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (rel, path) in files {
        let data = fs::read(&path).map_err(|e| LoaderError::io(&path, e))?;
        hash_bytes(hasher, &format!("file:{rel}"), &data);
    }
    Ok(())
}

/// Inputs that determine all cached bytes. Small enough to hash on every run
/// (the Galaxy roots are ~7 MB total in this repository, the ABI ~0.7 MB).
pub struct KeyInputs<'a> {
    pub build_key: &'a str,
    pub view_root: &'a Path,
    pub catalogs: &'a [Blob],
    pub core_unit_catalog: Option<&'a Blob>,
    pub includes_xml: Option<&'a [u8]>,
    pub cache_handles: &'a [CacheHandle],
    pub galaxy_roots: &'a [PathBuf],
    pub abi_bytes: &'a [u8],
    pub soundtrack: Option<&'a [u8]>,
}

pub fn cache_key(inputs: &KeyInputs<'_>) -> LoadResult<String> {
    let mut hasher = Sha256::new();
    hash_bytes(&mut hasher, "format", CACHE_FORMAT.to_string().as_bytes());
    hash_bytes(&mut hasher, "build", BUILD.to_string().as_bytes());
    hash_bytes(&mut hasher, "build_key", inputs.build_key.as_bytes());
    hash_bytes(
        &mut hasher,
        "view_root",
        inputs
            .view_root
            .to_string_lossy()
            .replace('/', "\\")
            .as_bytes(),
    );
    let build_info = inputs
        .view_root
        .join(".build.info")
        .is_file()
        .then(|| fs::read(inputs.view_root.join(".build.info")).unwrap_or_default())
        .unwrap_or_default();
    hash_bytes(&mut hasher, "build_info", &build_info);
    hash_bytes(
        &mut hasher,
        "catalog_count",
        &(inputs.catalogs.len() as u64).to_le_bytes(),
    );
    for (index, catalog) in inputs.catalogs.iter().enumerate() {
        hash_bytes(
            &mut hasher,
            &format!("catalog{index}"),
            catalog.bytes(),
        );
    }
    hash_bytes(
        &mut hasher,
        "core_unit",
        inputs
            .core_unit_catalog
            .map(|blob| blob.bytes())
            .unwrap_or_default(),
    );
    if let Some(includes) = inputs.includes_xml {
        hash_bytes(&mut hasher, "includes", includes);
    } else {
        hash_bytes(&mut hasher, "includes", b"none");
    }
    for handle in inputs.cache_handles {
        let line = format!(
            "{}|{}|{}|{}|{}",
            handle.index, handle.kind, handle.blob_id, handle.path, handle.exists
        );
        hash_bytes(&mut hasher, "handle", line.as_bytes());
    }
    hash_bytes(
        &mut hasher,
        "galaxy_roots",
        &(inputs.galaxy_roots.len() as u64).to_le_bytes(),
    );
    for root in inputs.galaxy_roots {
        hash_tree(&mut hasher, root)?;
    }
    hash_bytes(&mut hasher, "abi", inputs.abi_bytes);
    if let Some(soundtrack) = inputs.soundtrack {
        hash_bytes(&mut hasher, "soundtrack", soundtrack);
    } else {
        hash_bytes(&mut hasher, "soundtrack", b"none");
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(32);
    for byte in &digest[..16] {
        let _ = write!(&mut out, "{byte:02x}");
    }
    Ok(out)
}

/// Scan the derived `Debug` output of `CatalogLinkOrder` for its
/// `known_lengths` map. The only public way to read that private map is the
/// derived `Debug`; we stop formatting right after the map (before `tokens`)
/// via a `fmt::Error`.
#[derive(Default)]
struct KnownLengthsScanner {
    searching: bool,
    pending: String,
    capture: String,
    done: bool,
    found: Option<String>,
}

impl fmt::Write for KnownLengthsScanner {
    fn write_str(&mut self, chunk: &str) -> fmt::Result {
        if self.done {
            return Err(fmt::Error);
        }
        if !self.searching {
            self.pending.push_str(chunk);
            const MARKER: &str = "known_lengths: {";
            if let Some(pos) = self.pending.find(MARKER) {
                self.searching = true;
                let rest = self.pending[pos + MARKER.len()..].to_owned();
                self.pending.clear();
                self.capture.push_str(&rest);
            } else {
                if self.pending.len() > MARKER.len() + 8 {
                    let keep = self.pending.len() - MARKER.len();
                    self.pending.drain(..keep);
                }
                return Ok(());
            }
        } else {
            self.capture.push_str(chunk);
        }
        if let Some(end) = self.capture.find('}') {
            self.found = Some(self.capture[..end].to_owned());
            self.done = true;
            return Err(fmt::Error);
        }
        Ok(())
    }
}

fn debug_known_lengths(order: &CatalogLinkOrder) -> Option<BTreeMap<u8, usize>> {
    let mut scanner = KnownLengthsScanner::default();
    let _ = write!(&mut scanner, "{order:?}");
    let text = scanner.found?;
    let mut map = BTreeMap::new();
    if text.trim().is_empty() {
        return Some(map);
    }
    for part in text.split(',') {
        let mut pieces = part.split(':');
        let key = pieces.next()?.trim().parse::<u8>().ok()?;
        let value = pieces.next()?.trim().parse::<usize>().ok()?;
        map.insert(key, value);
    }
    Some(map)
}

fn xml_attr_escape(value: &str) -> LoadResult<String> {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            c if (c as u32) < 0x20 => {
                return Err(LoaderError::msg(format!(
                    "canonical link order: control character U+{:04x} in token value",
                    c as u32
                )))
            }
            c => out.push(c),
        }
    }
    Ok(out)
}

fn valid_xml_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
}

fn uncertain_marker_id(reason: &str, catalog: usize) -> String {
    const PREFIX: &str = "link value ";
    const SUFFIX: &str = " is a catalog constant";
    if let Some(rest) = reason.strip_prefix(PREFIX) {
        if let Some(value) = rest.strip_suffix(SUFFIX) {
            if value.starts_with('$') && !value.is_empty() {
                return value.to_owned();
            }
        }
    }
    format!("$__cached_uncertain_{catalog}__")
}

/// Build a compact XML document that makes `CatalogLinkBuilder` recreate the
/// same links, token maps, uncertain flags and known lengths in a fraction of
/// the time needed to parse all installed module XMLs.
pub fn canonical_link_order_xml(order: &CatalogLinkOrder) -> LoadResult<(String, LinkOrderInfo)> {
    let dump = order.dump();
    if dump.len() != RECORD_TAGS.len() {
        return Err(LoaderError::msg(format!(
            "canonical link order: dump has {} catalogs, expected {}",
            dump.len(),
            RECORD_TAGS.len()
        )));
    }
    let debug_lengths = debug_known_lengths(order);
    let mut known_lengths: BTreeMap<u8, usize> = debug_lengths.clone().unwrap_or_default();
    let mut uncertain_info = Vec::new();
    let mut total_links = 0usize;
    for (index, (name, links, uncertain)) in dump.iter().enumerate() {
        total_links += links.len();
        if let Some(reason) = uncertain {
            let known = match known_lengths.get(&(index as u8)) {
                Some(&len) if len <= links.len() => len,
                _ => infer_known_len(links, reason),
            };
            known_lengths.insert(index as u8, known);
            uncertain_info.push(UncertainCatalog {
                index,
                name: (*name).to_owned(),
                known_len: known,
                reason: reason.clone(),
                links: links.len(),
            });
        }
    }
    let mut xml = String::with_capacity(total_links * 96);
    xml.push_str("<Catalog>\n");
    let mut tokens = 0usize;
    for (index, (name, links, uncertain)) in dump.iter().enumerate() {
        if links.is_empty() && uncertain.is_none() {
            continue;
        }
        let tag = RECORD_TAGS[index];
        if tag.is_empty() {
            if links.is_empty() {
                // uncertain-only catalog with no record class cannot be
                // represented by the builder; none occur in Base98785.
                return Err(LoaderError::msg(format!(
                    "canonical link order: catalog {index} ({name}) has no record class"
                )));
            }
            return Err(LoaderError::msg(format!(
                "canonical link order: catalog {index} ({name}) has links but no record class"
            )));
        }
        let known_len = if uncertain.is_some() {
            known_lengths.get(&(index as u8)).copied().unwrap_or(links.len())
        } else {
            links.len()
        };
        let mut marker_written = false;
        for (position, id) in links.iter().enumerate() {
            if uncertain.is_some() && position == known_len && !marker_written {
                let reason = uncertain.as_deref().unwrap_or_default();
                let marker = uncertain_marker_id(reason, index);
                let _ = write!(xml, "<{tag} id=\"{}\"/>\n", xml_attr_escape(&marker)?);
                marker_written = true;
            }
            if id.starts_with('$') {
                return Err(LoaderError::msg(format!(
                    "canonical link order: link {id:?} starts with $"
                )));
            }
            xml.push('<');
            xml.push_str(tag);
            xml.push_str(" id=\"");
            xml.push_str(&xml_attr_escape(id)?);
            xml.push('"');
            let pairs = order.tokens(name, id);
            if pairs.first().map(|(k, v)| (k.as_str(), v.as_str())) != Some(("id", id.as_ref())) {
                // Builder promises tokens start with ("id", id); keep going
                // and let validation catch a mismatch.
            }
            for (token_name, token_value) in pairs.iter().skip(1) {
                tokens += 1;
                if matches!(token_name.as_str(), "id" | "parent" | "default")
                    || !valid_xml_name(token_name)
                {
                    return Err(LoaderError::msg(format!(
                        "canonical link order: token name {token_name:?} on {name}/{id} cannot be an XML attribute"
                    )));
                }
                xml.push(' ');
                xml.push_str(token_name);
                xml.push_str("=\"");
                xml.push_str(&xml_attr_escape(token_value)?);
                xml.push('"');
            }
            xml.push_str("/>\n");
        }
        if uncertain.is_some() && !marker_written {
            let reason = uncertain.as_deref().unwrap_or_default();
            let marker = uncertain_marker_id(reason, index);
            let _ = write!(xml, "<{tag} id=\"{}\"/>\n", xml_attr_escape(&marker)?);
        }
    }
    xml.push_str("</Catalog>\n");
    let info = LinkOrderInfo {
        catalogs: dump.len(),
        links: total_links,
        tokens,
        uncertain_catalogs: uncertain_info,
        canonical_xml_bytes: xml.len(),
        canonical_roundtrip_verified: false,
        original_reasons_preserved: false,
    };
    Ok((xml, info))
}

fn infer_known_len(links: &[std::sync::Arc<str>], reason: &str) -> usize {
    // `add` marks uncertainty for an unordered layer with the message
    // "<layer> creates link <value> in a file order that is not ported".
    if let Some(rest) = reason.rsplit("creates link ").next() {
        if let Some(value) = rest.strip_suffix(" in a file order that is not ported") {
            if let Some(position) = links.iter().position(|link| link.as_ref() == value) {
                return position;
            }
        }
    }
    links.len()
}

pub fn load_order_from_canonical_xml(xml: &str) -> LoadResult<CatalogLinkOrder> {
    let mut files = BTreeMap::new();
    files.insert("gamedata/unitdata.xml".to_owned(), xml);
    let mut builder = CatalogLinkBuilder::new();
    builder
        .load_mod(&files)
        .map_err(|e| LoaderError::msg(format!("canonical link order load: {e}")))?;
    Ok(builder.finish())
}

pub fn verify_canonical_order(
    original: &CatalogLinkOrder,
    rebuilt: &CatalogLinkOrder,
    info: &mut LinkOrderInfo,
) -> LoadResult<()> {
    let orig_dump = original.dump();
    let new_dump = rebuilt.dump();
    if orig_dump.len() != new_dump.len() {
        return Err(LoaderError::msg("canonical link order: catalog count differs"));
    }
    for (index, ((name, orig_links, orig_uncertain), (_, new_links, new_uncertain))) in
        orig_dump.iter().zip(&new_dump).enumerate()
    {
        if orig_links.len() != new_links.len() {
            return Err(LoaderError::msg(format!(
                "canonical link order: catalog {index} ({name}) links {} != {}",
                orig_links.len(),
                new_links.len()
            )));
        }
        if orig_uncertain.is_some() != new_uncertain.is_some() {
            return Err(LoaderError::msg(format!(
                "canonical link order: catalog {index} ({name}) uncertain flag differs"
            )));
        }
        for (position, (a, b)) in orig_links.iter().zip(new_links.iter()).enumerate() {
            if a != b {
                return Err(LoaderError::msg(format!(
                    "canonical link order: catalog {index} ({name}) link {position}: {a:?} != {b:?}"
                )));
            }
        }
        match (original.links(index as u32), rebuilt.links(index as u32)) {
            (Ok(a), Ok(b)) if a == b => {}
            (Err(_), Err(_)) => {}
            (a, b) => {
                return Err(LoaderError::msg(format!(
                    "canonical link order: catalog {index} ({name}) links() result differs: {:?} vs {:?}",
                    a.map(|v| v.len()),
                    b.map(|v| v.len())
                )))
            }
        }
        for id in orig_links {
            let a = original.tokens(name, id);
            let b = rebuilt.tokens(name, id);
            if a != b {
                return Err(LoaderError::msg(format!(
                    "canonical link order: tokens differ for {name}/{id}: {a:?} != {b:?}"
                )));
            }
        }
    }
    let orig_lengths = debug_known_lengths(original).unwrap_or_default();
    let new_lengths = debug_known_lengths(rebuilt).unwrap_or_default();
    for uncertain in &info.uncertain_catalogs {
        let key = uncertain.index as u8;
        let expected = orig_lengths.get(&key).copied().unwrap_or(uncertain.links);
        let actual = new_lengths.get(&key).copied().unwrap_or(uncertain.links);
        if expected != actual {
            return Err(LoaderError::msg(format!(
                "canonical link order: known length differs for catalog {} ({}) : {expected} != {actual}",
                uncertain.index, uncertain.name
            )));
        }
    }
    info.canonical_roundtrip_verified = true;
    info.original_reasons_preserved = info
        .uncertain_catalogs
        .iter()
        .all(|u| uncertain_marker_id(&u.reason, u.index) != format!("$__cached_uncertain_{}__", u.index));
    Ok(())
}

pub fn encode_ai_trees(trees: &BTreeMap<String, Blob>) -> Vec<u8> {
    let total: usize = trees
        .iter()
        .map(|(key, blob)| 4 + key.len() + 8 + blob.len())
        .sum();
    let mut out = Vec::with_capacity(4 + total);
    out.extend_from_slice(&(trees.len() as u32).to_le_bytes());
    for (key, blob) in trees {
        out.extend_from_slice(&(key.len() as u32).to_le_bytes());
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&(blob.len() as u64).to_le_bytes());
        out.extend_from_slice(blob.bytes());
    }
    out
}

pub fn decode_ai_trees(bytes: &[u8]) -> LoadResult<BTreeMap<String, Blob>> {
    if bytes.len() < 4 {
        return Err(LoaderError::msg("cache ai trees: truncated header"));
    }
    let count = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let mut at = 4usize;
    let take = |at: &mut usize, len: usize| -> LoadResult<&[u8]> {
        if bytes.len().saturating_sub(*at) < len {
            return Err(LoaderError::msg("cache ai trees: truncated entry"));
        }
        let slice = &bytes[*at..*at + len];
        *at += len;
        Ok(slice)
    };
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let key_len = u32::from_le_bytes(take(&mut at, 4)?.try_into().unwrap()) as usize;
        let key = std::str::from_utf8(take(&mut at, key_len)?)
            .map_err(|_| LoaderError::msg("cache ai trees: non-UTF-8 key"))?
            .to_owned();
        let data_len = u64::from_le_bytes(take(&mut at, 8)?.try_into().unwrap()) as usize;
        let data = take(&mut at, data_len)?.to_vec();
        out.insert(key, Blob::from_vec(data));
    }
    Ok(out)
}

/// Collect the files of each Galaxy source root for packing.
pub fn collect_galaxy_roots(roots: &[PathBuf]) -> LoadResult<Vec<GalaxyRootEntry>> {
    let mut out = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        let mut files = Vec::new();
        if root.is_dir() {
            let mut collected = Vec::new();
            collect_tree(root, root, &mut collected)?;
            collected.sort_by(|a, b| a.0.cmp(&b.0));
            for (rel, path) in collected {
                let size = fs::metadata(&path)
                    .map_err(|e| LoaderError::io(&path, e))?
                    .len();
                files.push(GalaxyFileEntry { rel, size });
            }
        }
        out.push(GalaxyRootEntry {
            original: root.to_string_lossy().into_owned(),
            cache_dir: format!("galaxy/root_{index}"),
            files,
        });
    }
    Ok(out)
}

pub fn add_galaxy_roots_to_pack(
    pack: &mut Pack,
    roots: &[PathBuf],
    entries: &[GalaxyRootEntry],
) -> LoadResult<()> {
    for (root, entry) in roots.iter().zip(entries) {
        for file in &entry.files {
            let path = root.join(&file.rel);
            let data = fs::read(&path).map_err(|e| LoaderError::io(&path, e))?;
            pack.insert(format!("{}/{}", entry.cache_dir, file.rel), data);
        }
    }
    Ok(())
}

/// Materialize cached Galaxy roots and the ABI JSON into the entry directory,
/// returning paths for `CatalogAssets`.
pub fn materialize_galaxy(
    entry_dir: &Path,
    manifest: &CacheManifest,
    pack: &Pack,
) -> LoadResult<(Vec<PathBuf>, PathBuf, Option<PathBuf>)> {
    let mut roots = Vec::new();
    for root in &manifest.galaxy_roots {
        let dir = entry_dir.join(&root.cache_dir);
        for file in &root.files {
            let path = dir.join(&file.rel);
            let need = match fs::metadata(&path) {
                Ok(meta) => meta.len() != file.size,
                Err(_) => true,
            };
            if need {
                let key = format!("{}/{}", root.cache_dir, file.rel);
                let data = pack.entries.get(&key).ok_or_else(|| {
                    LoaderError::msg(format!("cache pack is missing {key}"))
                })?;
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|e| LoaderError::io(parent, e))?;
                }
                write_atomic(&path, data)?;
            }
        }
        fs::create_dir_all(&dir).map_err(|e| LoaderError::io(&dir, e))?;
        roots.push(dir);
    }
    let abi_path = entry_dir.join(&manifest.abi_file);
    let need_abi = match fs::metadata(&abi_path) {
        Ok(meta) => meta.len() != manifest.abi_bytes,
        Err(_) => true,
    };
    if need_abi {
        let data = pack
            .entries
            .get(&manifest.abi_entry)
            .ok_or_else(|| LoaderError::msg(format!("cache pack is missing {}", manifest.abi_entry)))?;
        write_atomic(&abi_path, data)?;
    }
    let soundtrack_path = if let (Some(entry), Some(file)) =
        (&manifest.soundtrack_entry, &manifest.soundtrack_file)
    {
        let path = entry_dir.join(file);
        if !path.is_file() {
            let data = pack
                .entries
                .get(entry)
                .ok_or_else(|| LoaderError::msg(format!("cache pack is missing {entry}")))?;
            write_atomic(&path, data)?;
        }
        Some(path)
    } else {
        None
    };
    Ok((roots, abi_path, soundtrack_path))
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> LoadResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| LoaderError::io(parent, e))?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp"),
        std::process::id()
    ));
    {
        let mut file = fs::File::create(&tmp).map_err(|e| LoaderError::io(&tmp, e))?;
        file.write_all(bytes)
            .map_err(|e| LoaderError::io(&tmp, e))?;
        file.sync_all().ok();
    }
    fs::rename(&tmp, path).map_err(|e| LoaderError::io(path, e))?;
    Ok(())
}

pub fn write_cache_entry(
    entry_dir: &Path,
    manifest: &CacheManifest,
    pack: &Pack,
) -> LoadResult<()> {
    fs::create_dir_all(entry_dir).map_err(|e| LoaderError::io(entry_dir, e))?;
    let pack_bytes = pack.encode();
    let pack_path = entry_dir.join(&manifest.pack_file);
    write_atomic(&pack_path, &pack_bytes)?;
    let mut manifest = manifest.clone();
    manifest.pack_bytes = pack_bytes.len() as u64;
    manifest.pack_sha256 = sha256_hex(&pack_bytes);
    manifest.entries = pack
        .entries
        .iter()
        .map(|(key, data)| (key.clone(), data.len() as u64))
        .collect();
    let text = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| LoaderError::msg(format!("manifest json: {e}")))?;
    write_atomic(&entry_dir.join("manifest.json"), &text)?;
    Ok(())
}

pub fn read_cache_entry(
    entry_dir: &Path,
    expected_key: &str,
) -> LoadResult<Option<(CacheManifest, Pack)>> {
    let manifest_path = entry_dir.join("manifest.json");
    if !manifest_path.is_file() {
        return Ok(None);
    }
    let text = fs::read(&manifest_path).map_err(|e| LoaderError::io(&manifest_path, e))?;
    let manifest: CacheManifest = match serde_json::from_slice(&text) {
        Ok(value) => value,
        Err(_) => return Ok(None),
    };
    if manifest.format != CACHE_FORMAT || manifest.key != expected_key || manifest.build != BUILD {
        return Ok(None);
    }
    let pack_path = entry_dir.join(&manifest.pack_file);
    let bytes = match fs::read(&pack_path) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(None),
    };
    if bytes.len() as u64 != manifest.pack_bytes || sha256_hex(&bytes) != manifest.pack_sha256 {
        return Ok(None);
    }
    let pack = match Pack::decode(&bytes) {
        Ok(pack) => pack,
        Err(_) => return Ok(None),
    };
    Ok(Some((manifest, pack)))
}

pub fn link_order_from_assets(assets: &CatalogAssets) -> LoadResult<&CatalogLinkOrder> {
    assets
        .install_catalog_link_order
        .as_ref()
        .ok_or_else(|| LoaderError::msg("CatalogAssets has no install catalog link order"))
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
