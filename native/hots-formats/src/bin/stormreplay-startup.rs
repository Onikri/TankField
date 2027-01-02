use hots_formats::stormreplay::catalog_link_order::CatalogLinkBuilder;
use hots_formats::stormreplay::{ReplayNativeWorld, ReplaySchema, SchemaPolicy, StormReplay};
#[cfg(windows)]
use hots_game_data::{AssetStorage, CascAssetStorage, GameInstall};
use hots_game_data::{Blob, BlobId, StormMapError, StormMapStorage};
use hots_replay_core::{
    galaxy_compile,
    galaxy_runtime::{Runtime, RuntimeError},
    random::{RandomTable, TABLE_RVA_98785},
    sync_checksum::{ClientSync, ReplayMessage},
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    io::{self, ErrorKind},
    path::{Component, Path, PathBuf},
};

const ENTRY: &str = "MapScript.galaxy";
/// The name the wrapper script of 0x6ac300 compiles under (it has no file).
const WRAPPER: &str = "<0x6ac300 wrapper>";
const SOURCE_LIMIT: usize = 8 << 20;
const USAGE: &str = "stormreplay-startup REPLAY SCHEMA STORMMAP GAME_EXE \
    --catalog PATH [--catalog PATH ...] [--user-data PATH ...] [--map-script PATH] \
    [--galaxy-root PATH ...] [--mod-includes INCLUDES_XML MOD_ROOT] [--native-index PATH] [--replay-cache DIR] [--install-metadata DIR [--install-build-key KEY]] \
    [--galaxy-diagnostics] [--through-loop N] [--galaxy-tick-probe] [--compatibility-probe] \
    Use STORMMAP '-' with --replay-cache to select the replay's map by hash.";

fn replay_command_crc(
    replay: &StormReplay,
    schema: &ReplaySchema,
    after_loop_zero: &ClientSync,
    through: u32,
) -> Result<BTreeMap<u32, u32>, Box<dyn Error>> {
    let mut client = after_loop_zero.clone();
    let mut pending = Vec::<ReplayMessage>::new();
    let mut checks = BTreeMap::new();
    for batch in replay.game_ticks(schema)?.skip(1).take(through as usize) {
        let batch = batch?;
        for message in pending.drain(..) {
            client.execute(&message)?;
        }
        // The client processes session changes in the current loop, while
        // other wire events become the next frame's pending messages.
        for event in batch.events {
            let message = event
                .replay_message()
                .ok_or("game event without a user id")?;
            if message.is_user_session() {
                client.execute(&message)?;
            } else {
                pending.push(message);
            }
        }
        checks.insert(batch.game_loop, client.command_crc);
    }
    Ok(checks)
}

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

fn native_bindings(path: &Path, build: u32) -> Result<galaxy_compile::Abi, Box<dyn Error>> {
    let index: NativeIndex = serde_json::from_slice(&fs::read(path)?)?;
    if index.build != build {
        return Err("Galaxy native index is for a different build".into());
    }
    let natives = index
        .natives
        .into_iter()
        .map(|(name, entry)| -> Result<_, Box<dyn Error>> {
            let chunks = entry.type_bytes.as_bytes().chunks_exact(2);
            if !chunks.remainder().is_empty() {
                return Err(format!("invalid native signature for {name}").into());
            }
            let types = chunks
                .map(|chunk| {
                    Ok::<_, Box<dyn Error>>(u8::from_str_radix(std::str::from_utf8(chunk)?, 16)?)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok((
                name,
                galaxy_compile::NativeBinding {
                    index: entry.index,
                    types,
                },
            ))
        })
        .collect::<Result<_, _>>()?;
    // The registration order must name every string constant once (it numbers their handles).
    let mut ordered: Vec<_> = index.string_constant_order.iter().collect();
    ordered.sort();
    ordered.dedup();
    if !index.string_constant_order.is_empty()
        && (ordered.len() != index.string_constant_order.len()
            || !ordered.iter().copied().eq(index.string_constants.keys()))
    {
        return Err("Galaxy native index: string_constant_order is not the set of string constants".into());
    }
    Ok(galaxy_compile::Abi {
        natives,
        integer_constants: index.integer_constants,
        string_constants: index.string_constants,
        string_constant_order: index.string_constant_order,
    })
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

fn archive_source(map: &StormMapStorage, name: &str) -> Result<Option<String>, Box<dyn Error>> {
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

fn include_source(
    map: &StormMapStorage,
    dependencies: &[StormMapStorage],
    roots: &[PathBuf],
    name: &str,
) -> Result<String, String> {
    find_source(map, dependencies, roots, name)?
        .ok_or_else(|| "source is missing from the map archive and supplied Galaxy roots".into())
}

/// The libraries of the map's mod dependency list (the game object's `+0x2b98` count, `+0x2ba8` 0x30-byte entries
/// read by 0x6ac300): the `<Library Id>`s of each included mod's root `Triggers`, in `Includes.xml` order. `root` holds
/// the mods' extracted files under their lowercased `Mods/...` paths; each mod's `base.stormdata` that exists becomes a
/// Galaxy source root. 0x6ac300 keeps a library only when `Lib<Id>.galaxy` exists (0xbbcc50); that check runs at the
/// wrapper.
fn mod_libraries(includes: &Path, root: &Path) -> Result<(Vec<String>, Vec<PathBuf>), Box<dyn Error>> {
    let text = fs::read_to_string(includes)?;
    let document = roxmltree::Document::parse(&text)?;
    let mut libraries = Vec::new();
    let mut roots = Vec::new();
    for path in document
        .root_element()
        .children()
        .filter(|node| node.has_tag_name("Path"))
    {
        let value = path.attribute("value").ok_or("Includes.xml Path without value")?;
        let directory = root.join(value.to_ascii_lowercase());
        let triggers = match fs::read_to_string(directory.join("triggers")) {
            Ok(triggers) => triggers,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let triggers = roxmltree::Document::parse(&triggers)?;
        for library in triggers
            .root_element()
            .children()
            .filter(|node| node.has_tag_name("Library"))
        {
            libraries.push(library.attribute("Id").ok_or("Triggers Library without Id")?.to_owned());
        }
        let data = directory.join("base.stormdata");
        if data.is_dir() {
            roots.push(data);
        }
    }
    Ok((libraries, roots))
}

/// The script 0x6ac300 compiles: `include "TriggerLibs/natives"` (0x2656fa8), one `include "Lib<Id>.galaxy"` per
/// library whose file exists (`Lib` at 0x2656fc8, the `.galaxy` suffix at [0x3860020]), the computer players' AI
/// includes, then the map script. Returns the source and the included library ids in order.
fn script_wrapper(
    libraries: &[String],
    exists: impl Fn(&str) -> Result<bool, String>,
    computer_players: bool,
) -> Result<(String, Vec<String>), String> {
    if computer_players {
        return Err("0x6ac300 includes the AI script of computer players (+0x27f0 race table): not ported".into());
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

fn replay_map_assets(
    replay: &StormReplay,
    cache: &Path,
    map_path: &Path,
) -> Result<(StormMapStorage, Vec<StormMapStorage>), Box<dyn Error>> {
    let handles = replay.details["m_cacheHandles"]
        .as_array()
        .filter(|handles| !handles.is_empty())
        .ok_or("replay does not list a map cache handle")?;
    let mut dependencies = Vec::new();
    for (index, handle) in handles.iter().enumerate() {
        let bytes: Vec<u8> = serde_json::from_value(handle.clone())?;
        if bytes.len() != 40 || &bytes[..4] != b"s2ma" {
            return Err("unsupported replay map cache handle".into());
        }
        let id = BlobId(bytes[8..].try_into()?);
        let name = format!("{id:?}");
        let in_cache = cache
            .join(&name[..2])
            .join(&name[2..4])
            .join(format!("{name}.s2ma"));
        let is_map = index + 1 == handles.len();
        let path = if is_map && map_path != Path::new("-") {
            map_path
        } else {
            &in_cache
        };
        let blob = Blob::from_vec(fs::read(path)?);
        if blob.id() != id {
            return Err(format!(
                "{} does not match replay cache handle {name}",
                path.display()
            )
            .into());
        }
        if is_map {
            return Ok((
                StormMapStorage::from_bytes(path, blob.bytes().to_vec())?,
                dependencies,
            ));
        }
        if !blob.bytes().starts_with(b"Standard Data: ") {
            dependencies.push(StormMapStorage::from_bytes(path, blob.bytes().to_vec())?);
        }
    }
    Err("replay map cache handle is missing".into())
}

fn dependency_data(
    dependency: &StormMapStorage,
    catalogs: &mut Vec<Blob>,
    user_data: &mut Vec<Blob>,
) -> Result<(), Box<dyn Error>> {
    let list = dependency.read_member_bounded("(listfile)", 1 << 20)?;
    for member in std::str::from_utf8(list.bytes())?.lines() {
        let normalized = member.to_ascii_lowercase().replace('\\', "/");
        if !normalized.starts_with("base.stormdata/gamedata/") || !normalized.ends_with(".xml") {
            continue;
        }
        // An MPQ (listfile) is a name hint, not the hash table: names of removed members stay listed
        // (ModelData.xml in several map dependencies), and only members that exist are data.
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

/// [wave 11, 2026-12-08] The catalog XML (`base.stormdata/gamedata/*.xml`) of a dependency mod or map archive.
fn catalog_xml(storage: &StormMapStorage) -> Result<Vec<String>, Box<dyn Error>> {
    let list = storage.read_member_bounded("(listfile)", 1 << 20)?;
    let mut out = Vec::new();
    for member in std::str::from_utf8(list.bytes())?.lines() {
        let normalized = member.to_ascii_lowercase().replace('\\', "/");
        if !normalized.starts_with("base.stormdata/gamedata/") || !normalized.ends_with(".xml") {
            continue;
        }
        if normalized.ends_with("/userdata.xml") {
            continue;
        }
        match storage.read_member_bounded(member, 32 << 20) {
            Ok(data) => out.push(String::from_utf8(data.bytes().to_vec())?),
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(out)
}

#[cfg(windows)]
/// Catalog records of the installed core, heroesdata and hero mods: the classes below, plus every
/// authored `CUpgrade` entry (with an id) of a file that was not supplied with `--catalog` byte for byte,
/// so that an upgrade id missing from the loaded catalogs is missing from the game's data too
/// (`TechTreeUpgradeAddLevel` then resolves no link, 0x20d9790).
fn install_metadata(
    root: &Path,
    build: u32,
    build_key: Option<&str>,
    mod_order: Option<&Path>,
    supplied: &[Blob],
    trees: &mut BTreeMap<String, Blob>,
) -> Result<(Blob, Option<Blob>, Option<CatalogLinkBuilder>), Box<dyn Error>> {
    let install = GameInstall::open(root)?;
    // An older build still in the storage (its build config `config/xx/yy/KEY` names it `build-name = B<build>`):
    // CascLib opens it with the parameters `path*product*region*buildkey` (CascOpenStorage.cpp); the product is
    // the `.build.info` row's `Product` (empty for this install).
    let (storage, key) = if let Some(key) = build_key {
        let config = fs::read_to_string(root.join("HeroesData/config").join(&key[..2]).join(&key[2..4]).join(key))?;
        if !config.lines().any(|line| line.trim() == format!("build-name = B{build}")) {
            return Err(format!("build config {key} is not build {build}").into());
        }
        let info = fs::read_to_string(root.join(".build.info"))?;
        let region = info
            .lines()
            .nth(1)
            .and_then(|line| line.split('|').next())
            .ok_or("no region in .build.info")?;
        (PathBuf::from(format!("{}**{region}*{key}", root.display())), key.to_owned())
    } else {
        if install
            .build()
            .version
            .rsplit('.')
            .next()
            .and_then(|part| part.parse().ok())
            != Some(build)
        {
            return Err(format!("installed catalog build does not match replay build {build}").into());
        }
        (root.to_path_buf(), install.build().build_key.to_string())
    };
    let index = std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("Tactic")
        .join("casc-index");
    let casc = CascAssetStorage::open(&storage, &key, &index)?;
    // Diagnostic: `TANK_DUMP_INSTALL_FILES=DIR` copies every installed mod XML file (core, heroesdata, hero mods)
    // under DIR by its logical path, for offline checks of the catalog link order.
    // `TANK_DUMP_INSTALL_LIST=FILE` writes every logical path of the installed storage.
    if let Some(file) = std::env::var_os("TANK_DUMP_INSTALL_LIST") {
        let list: Vec<&str> = casc.catalog().entries().map(|entry| entry.path.as_str()).collect();
        fs::write(file, list.join("
"))?;
    }
    if let Some(dir) = std::env::var_os("TANK_DUMP_INSTALL_FILES") {
        for entry in casc.catalog().entries() {
            let path = entry.path.as_str();
            if path.ends_with(".xml")
                && path.contains("/base.stormdata/")
                && (path.starts_with("mods/core.stormmod/")
                    || path.starts_with("mods/heroesdata.stormmod/")
                    || path.starts_with("mods/heromods/"))
            {
                let target = PathBuf::from(&dir).join(path);
                fs::create_dir_all(target.parent().ok_or("dump path")?)?;
                fs::write(target, casc.open(&entry.path)?.bytes())?;
            }
        }
    }
    let mut files: Vec<_> = casc
        .catalog()
        .entries()
        .filter(|entry| {
            let path = entry.path.as_str();
            path.contains("/base.stormdata/gamedata/")
                && path.ends_with(".xml")
                && (path.starts_with("mods/core.stormmod/")
                    || path.starts_with("mods/heroesdata.stormmod/")
                    || path.starts_with("mods/heromods/"))
        })
        .collect();
    files.sort_unstable_by_key(|entry| {
        let path = entry.path.as_str();
        let tier = if path.starts_with("mods/core.stormmod/") {
            0
        } else if path.starts_with("mods/heroesdata.stormmod/") {
            1
        } else {
            2
        };
        (tier, path)
    });
    const CLASSES: &[&str] = &[
        "CCamera", // 0x9780f0 -> 0xbf63b0 initial client camera
        "CHero",
        "CSkin",
        "CMount",
        "CSpray",
        "CBanner",
        "CAnnouncerPack",
        "CVoiceLine",
        "CVODefinition",
        "CSound",
        "CSoundtrack",
        "CUnit",
        "CButton",
        "CGame",
        // 0x97bc20: the fog alpha and the time of day of the game object (CRC word +0x10).
        "CFoW",
        "CLight",
        "CTurret",
        // Hero talents: gamelib's talent setup (gamelib.galaxy, CatalogFieldValueCount of
        // `AbilityModificationArray` and its `Modifications`) reads them when a hero spawns.
        "CTalent",
        // Map doodads take the footprint of the `CActorDoodad` named by their `Type` (shrub map, 0xb63bc0).
        "CActorDoodad",
        // Galaxy queries range actors for hero aura updates.
        "CActorRange",
        "CActorSplat",
        // Galaxy target checks read the dimensions of projected ability guides.
        "CActorQuad",
        // Talent modifications can target the scale of inherited model actors.
        "CActorModel",
        // gamelib's dismount (CatalogFieldValueGetAsFixed of the hero type's `WalkAnimMoveSpeed`) reads unit actors.
        "CActorUnit",
        "CShapeArc",
    ];
    // A hero mod's `CConfig` extends the game's (its `MountArray` appends to heroesdata's): the engine loads hero mods
    // after heroesdata, in the order of heroesdata's Includes.xml. (The order of two such files in one mod is not
    // known here: GameData.xml lists the extra catalogs, `configdata.xml` loads without a listing; refused.)
    let includes: Vec<String> = match mod_order {
        Some(path) => {
            let text = fs::read_to_string(path)?;
            let document = roxmltree::Document::parse(&text)?;
            document
                .root_element()
                .children()
                .filter(|node| node.has_tag_name("Path"))
                .filter_map(|node| node.attribute("value"))
                .map(|value| format!("{}/", value.to_ascii_lowercase()))
                .collect()
        }
        None => Vec::new(),
    };
    let mut tree_files = Vec::new();
    for entry in casc.catalog().entries() {
        let path = entry.path.as_str();
        let Some((module, relative)) = path.split_once("/base.stormdata/") else { continue };
        if !relative.ends_with(".aitree") { continue; }
        let rank = match module {
            "mods/core.stormmod" => 0,
            "mods/heroesdata.stormmod" => 1,
            _ => {
                let Some(i) = includes.iter().position(|prefix| path.starts_with(prefix)) else { continue };
                i + 2
            }
        };
        tree_files.push((rank, relative, entry));
    }
    tree_files.sort_by_key(|row| row.0);
    for (_, path, entry) in tree_files {
        trees.insert(path.to_owned(), Blob::from_vec(casc.open(&entry.path)?.bytes().to_vec()));
    }
    // [wave 11, 2026-12-08] The catalog link order (`catalog_link_order`): every catalog XML of core, heroesdata and
    // every mod heroesdata includes (hero mods, then HeroesBrawl, LootBox, Progression20), mod by mod in the engine's
    // load order (`0x97d7f0` -> `0x321590`).
    let links = match mod_order {
        Some(_) => {
            let mut mods: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
            for entry in casc.catalog().entries() {
                let path = entry.path.as_str();
                let Some((module, relative)) = path.split_once("/base.stormdata/") else { continue };
                if !relative.ends_with(".xml") || !(relative == "gamedata.xml" || relative.starts_with("gamedata/")) {
                    continue;
                }
                if module == "mods/core.stormmod"
                    || module == "mods/heroesdata.stormmod"
                    || includes.contains(&format!("{module}/"))
                {
                    let text = String::from_utf8(casc.open(&entry.path)?.bytes().to_vec())?;
                    mods.entry(module.to_owned()).or_default().insert(relative.to_owned(), text);
                }
            }
            let mut builder = CatalogLinkBuilder::new();
            let order = ["mods/core.stormmod".to_owned(), "mods/heroesdata.stormmod".to_owned()]
                .into_iter()
                .chain(includes.iter().map(|prefix| prefix.trim_end_matches('/').to_owned()));
            for module in order {
                if let Some(files) = mods.get(&module) {
                    let files = files.iter().map(|(path, text)| (path.clone(), text.as_str())).collect();
                    builder.load_mod(&files).map_err(|error| format!("{module}: {error}"))?;
                }
            }
            Some(builder)
        }
        None => None,
    };
    let mut late: Vec<(usize, String, String)> = Vec::new();
    let mut xml = String::from("<Catalog>");
    for entry in files {
        let blob = casc.open(&entry.path)?;
        let source = std::str::from_utf8(blob.bytes())?;
        if entry.path.as_str().starts_with("mods/heromods/") && source.contains("<CConfig ") {
            let path = entry.path.as_str();
            let module = includes
                .iter()
                .position(|prefix| path.starts_with(prefix.as_str()))
                .ok_or_else(|| format!("{path}: a hero mod CConfig needs the mod's place (--mod-includes)"))?;
            if late.iter().any(|(other, file, _)| *other == module && file != path) {
                return Err(format!("{path}: a second CConfig catalog in one hero mod").into());
            }
            let document = roxmltree::Document::parse(source)?;
            for node in document.root_element().children().filter(|node| node.has_tag_name("CConfig")) {
                late.push((module, path.to_owned(), source[node.range()].to_owned()));
            }
        }
        let upgrades = source.contains("<CUpgrade ")
            && !supplied
                .iter()
                .any(|catalog| catalog.bytes() == blob.bytes());
        // Footprints of every mod (creep source masks `0xc33dd0`, hero structures), unless the same file was
        // supplied (`--footprint-catalog`): its records would otherwise apply twice (unindexed rows append).
        let footprints = source.contains("<CFootprint ")
            && !supplied
                .iter()
                .any(|catalog| catalog.bytes() == blob.bytes());
        // Anonymous root `<S*>` elements are structure defaults (`<SCost>` in abildata):
        // the engine applies them to every instance of the structure.
        let structures = source.contains("<S");
        if !upgrades
            && !footprints
            && !structures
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
        // A structure default holds in its file's catalog only (`ScriptCatalog::struct_defaults`): the merged
        // catalog keeps the class of the file's first record with it as `scope`.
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
                let scope = scope.ok_or_else(|| format!("{}: a structure default <{name}> in a file without records", entry.path.as_str()))?;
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
                // AI goals: AddUnitOfInterest / AddPointOfInterest validate their goal link.
                || node.tag_name().name().starts_with("CGoal")
                // Validators of those records: a link to an absent validator passes (0xa256e0), so a
                // hero mod's validator left out would let its effects run on every unit.
                || node.tag_name().name().starts_with("CValidator")
                // Tech requirement graphs (`CRequirement` and its `CRequirementNode*` nodes) that
                // `CValidatorPlayerRequirement` evaluates.
                || node.tag_name().name().starts_with("CRequirement")
                // Catalog constants (`$Name`) used by the records above.
                || node.has_tag_name("const")
                || (structures
                    && node.tag_name().name().starts_with('S')
                    && !node.has_attribute("id"))
                // Upgrade entries, and the class default `<CUpgrade default="1">` (core: `MaxLevel` 1, which
                // `0x9ffb90` caps a level change with, record `+0x128`). A named template (`id` and `default`)
                // stays out.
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
    let late = (!late.is_empty()).then(|| {
        let mut config = String::from("<Catalog>");
        for (_, _, node) in &late {
            config.push_str(node);
        }
        config.push_str("</Catalog>");
        Blob::from_vec(config.into_bytes())
    });
    Ok((Blob::from_vec(xml.into_bytes()), late, links))
}

#[cfg(not(windows))]
fn install_metadata(
    _: &Path,
    _: u32,
    _: Option<&str>,
    _: Option<&Path>,
    _: &[Blob],
    _: &mut BTreeMap<String, Blob>,
) -> Result<(Blob, Option<Blob>, Option<CatalogLinkBuilder>), Box<dyn Error>> {
    Err("installed CASC metadata requires Windows; supply catalog XML with --catalog".into())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let replay = PathBuf::from(args.next().ok_or(USAGE)?);
    let schema = PathBuf::from(args.next().ok_or(USAGE)?);
    let map = PathBuf::from(args.next().ok_or(USAGE)?);
    let exe = PathBuf::from(args.next().ok_or(USAGE)?);
    let mut catalogs = Vec::new();
    let mut user_data = Vec::new();
    let mut core_units = None;
    let mut external_source = None;
    let mut native_index = None;
    let mut replay_cache = None;
    let mut metadata_install = None;
    let mut install_build_key: Option<String> = None;
    let mut galaxy_diagnostics = false;
    let mut galaxy_tick_probe = false;
    let mut catalog_audit = false;
    let mut roots = Vec::new();
    // [wave 10, 2026-12-08] `--mod-includes INCLUDES_XML MOD_ROOT`: the mod libraries 0x6ac300 includes ([`mod_libraries`]).
    let mut mod_includes: Option<(PathBuf, PathBuf)> = None;
    let mut through_loop = None;
    // Engine soundtrack catalog links in index order (snapshot_catalog_links.py), one id per line.
    let mut soundtrack_links: Option<Vec<String>> = None;
    let mut policy = SchemaPolicy::Exact;
    // [NavMesh wave, 2026-12-08] oracle of `snapshot_host.py --navmesh-grids` (decompressed) for the terrain mesh.
    let mut navmesh_terrain_check: Option<PathBuf> = None;
    // [NavMesh wave, 2026-12-08] `--navmesh-vectors` recording (nav/vectors.bin): its 0xa7bab0 calls are the unit
    // footprints of the map load, in unit index order.
    let mut navmesh_vectors: Option<PathBuf> = None;
    // [wave 9, 2026-12-08] an engine mesh B (`NavMesh::load_live_bytes` form) to compare with the map-load manager.
    let mut navmesh_b_check: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--catalog" | "--unit-catalog" | "--footprint-catalog" | "--turret-catalog") => {
                catalogs.push(Blob::from_vec(fs::read(args.next().ok_or(USAGE)?)?));
            }
            Some("--core-unit-catalog") if core_units.is_none() => {
                core_units = Some(Blob::from_vec(fs::read(args.next().ok_or(USAGE)?)?));
            }
            Some("--user-data") => {
                user_data.push(Blob::from_vec(fs::read(args.next().ok_or(USAGE)?)?))
            }
            Some("--map-script") if external_source.is_none() => {
                external_source = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--galaxy-root") => roots.push(PathBuf::from(args.next().ok_or(USAGE)?)),
            Some("--mod-includes") if mod_includes.is_none() => {
                let includes = PathBuf::from(args.next().ok_or(USAGE)?);
                let root = PathBuf::from(args.next().ok_or(USAGE)?);
                mod_includes = Some((includes, root));
            }
            Some("--native-index") if native_index.is_none() => {
                native_index = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--replay-cache") if replay_cache.is_none() => {
                replay_cache = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--install-metadata") if metadata_install.is_none() => {
                metadata_install = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--install-build-key") if install_build_key.is_none() => {
                let key = args.next().ok_or(USAGE)?.into_string().map_err(|_| USAGE)?;
                if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(USAGE.into());
                }
                install_build_key = Some(key.to_ascii_lowercase());
            }
            Some("--galaxy-diagnostics") => galaxy_diagnostics = true,
            Some("--galaxy-tick-probe") => galaxy_tick_probe = true,
            Some("--catalog-audit") => catalog_audit = true,
            Some("--soundtrack-links") if soundtrack_links.is_none() => {
                let path = PathBuf::from(args.next().ok_or(USAGE)?);
                soundtrack_links = Some(std::fs::read_to_string(path)?.lines().map(str::to_owned).collect());
            }
            Some("--through-loop") if through_loop.is_none() => {
                let raw = args.next().ok_or(USAGE)?;
                let through: u32 = raw.to_str().ok_or(USAGE)?.parse()?;
                if through == 0 {
                    return Err(USAGE.into());
                }
                through_loop = Some(through);
            }
            Some("--compatibility-probe") => policy = SchemaPolicy::CompatibilityProbe,
            Some("--navmesh-vectors") if navmesh_vectors.is_none() => {
                navmesh_vectors = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--navmesh-b-check") if navmesh_b_check.is_none() => {
                navmesh_b_check = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--navmesh-terrain-check") if navmesh_terrain_check.is_none() => {
                navmesh_terrain_check = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            _ => return Err(USAGE.into()),
        }
    }
    if galaxy_tick_probe && (through_loop.is_none() || galaxy_diagnostics) {
        return Err(USAGE.into());
    }
    if let Some(core_units) = core_units {
        catalogs.insert(0, core_units);
    }
    if catalogs.is_empty() {
        return Err(USAGE.into());
    }
    let schema: ReplaySchema = serde_json::from_slice(&fs::read(schema)?)?;
    let replay = StormReplay::open(replay, &schema, policy)?;
    let mut link_builder: Option<CatalogLinkBuilder> = None;
    let mut trees = BTreeMap::new();
    if let Some(root) = metadata_install {
        let (metadata, hero_config, links) = install_metadata(
            &root,
            replay.header.protocol_build,
            install_build_key.as_deref(),
            mod_includes.as_ref().map(|(includes, _)| includes.as_path()),
            &catalogs,
            &mut trees,
        )?;
        catalogs.insert(0, metadata);
        catalogs.extend(hero_config);
        link_builder = links;
    }
    let verified_map = replay_cache.is_some();
    let (map, dependencies) = match replay_cache {
        Some(cache) => replay_map_assets(&replay, &cache, &map)?,
        None => (StormMapStorage::open(map)?, Vec::new()),
    };
    // Installed mods are the base data stage; the replay's cached dependency
    // mods and the map are validated as the game stage (0x97d7f0).
    let base_layers = catalogs.len();
    for dependency in &dependencies {
        dependency_data(dependency, &mut catalogs, &mut user_data)?;
    }
    use hots_replay_core::engine_math::{AsinTable, SinTable, SIN_TABLE_RVA_98785};
    let image = fs::read(exe)?;
    let random = RandomTable::from_executable(&image, TABLE_RVA_98785)
        .map_err(|error| format!("random table: {error:?}"))?;
    let sin = SinTable::from_executable(&image, SIN_TABLE_RVA_98785).ok_or("missing 98785 sine table")?;
    let asin = AsinTable::from_executable(&image).ok_or("missing 98785 arc sine table")?;
    drop(image);
    let mut world =
        replay.startup_world_staged(&schema, &random, &map, &catalogs, base_layers, &user_data)?;
    world.set_sin_table(sin);
    world.set_asin_table(asin);
    for storage in dependencies.iter().chain(std::iter::once(&map)) {
        let list = storage.read_member_bounded("(listfile)", 1 << 20)?;
        for member in std::str::from_utf8(list.bytes())?.lines() {
            let path = member.to_ascii_lowercase().replace('\\', "/");
            if !path.ends_with(".aitree") { continue; }
            let key = path.strip_prefix("base.stormdata/").unwrap_or(&path);
            match storage.read_member_bounded(member, 32 << 20) {
                Ok(data) => { trees.insert(key.to_owned(), data); }
                Err(StormMapError::Mpq(e)) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }
    world.set_ai_trees(trees);
    if let Some(mut builder) = link_builder {
        // The dependency mods and the map load after the installed mods; their file order is not the engine's
        // (an MPQ listfile), so a link they create leaves its catalog's order unknown (`load_unordered`).
        for (layer, storage) in dependencies
            .iter()
            .map(|dependency| ("map dependency", dependency))
            .chain(std::iter::once(("map", &map)))
        {
            for xml in catalog_xml(storage)? {
                builder.load_unordered(layer, &xml)?;
            }
        }
        let order = builder.finish();
        if let Some(dir) = std::env::var_os("TANK_DUMP_CATALOG_LINKS") {
            fs::create_dir_all(&dir)?;
            for (name, links, uncertain) in order.dump() {
                let mut text: String = links.iter().map(|link| format!("{link}\n")).collect();
                if let Some(reason) = uncertain {
                    text.insert_str(0, &format!("# uncertain: {reason}\n"));
                }
                fs::write(PathBuf::from(&dir).join(format!("{name}.txt")), text)?;
            }
        }
        world.set_catalog_link_order(order);
    }
    if catalog_audit {
        println!("{}", serde_json::to_string_pretty(&world.catalog_audit())?);
        return Ok(());
    }
    if let Some(path) = navmesh_b_check {
        let mut manager = world.navmesh_manager()?;
        // The first crowd pass of the game runs the manager's tick 0xa847e0 (dirty after the load).
        manager.tick(&world.navmesh_unit_footprints()?);
        let differs = hots_formats::stormreplay::unit_motion::mesh_b_matches(&manager, &fs::read(&path)?)?;
        if differs.is_some() {
            // Our mesh next to the recording, for a byte diff.
            fs::write(path.with_extension("ours.bin"), manager.dynamic_mesh.live_bytes())?;
        }
        println!(
            "navmesh B: counter {:#x}, word_388 {:#x}, {} vertices, {} triangles, {}",
            manager.counter,
            manager.word_388,
            manager.dynamic_mesh.vertex_count,
            manager.dynamic_mesh.triangle_count,
            differs.map_or("equals the recording".to_owned(), |at| format!("differs at live byte {at}"))
        );
        // The regions of the triangles: 0x14 + p are the footprints of player p (the alliance mask's classes).
        let mut regions = std::collections::BTreeMap::<u8, u32>::new();
        for t in 0..manager.dynamic_mesh.triangle_count {
            *regions.entry(manager.dynamic_mesh.region(t)).or_default() += 1;
        }
        println!("navmesh B regions: {regions:x?}");
        return Ok(());
    }
    if let Some(path) = navmesh_terrain_check {
        let vectors = navmesh_vectors.map(fs::read).transpose()?;
        return navmesh_terrain_check_report(&world, &fs::read(path)?, vectors.as_deref());
    }
    let natives = native_index
        .as_deref()
        .map(|path| native_bindings(path, replay.header.protocol_build))
        .transpose()?
        .unwrap_or_default();
    let embedded = archive_source(&map, ENTRY)?;
    let map_source = match embedded {
        Some(source) => Some(source),
        None => external_source.as_deref().map(source_file).transpose()?,
    };
    let libraries = match &mod_includes {
        Some((includes, root)) => {
            let (libraries, mod_roots) = mod_libraries(includes, root)?;
            roots.extend(mod_roots);
            libraries
        }
        None => Vec::new(),
    };
    let mut signature = 0;
    let read_source = |name: &str| -> Result<String, String> {
        if name.eq_ignore_ascii_case(ENTRY) {
            if let Some(source) = &map_source {
                return Ok(source.clone());
            }
        }
        include_source(&map, &dependencies, &roots, name)
    };
    let load = |name: &str| -> Result<String, String> {
        let contents = read_source(name)?;
        signature = hots_replay_core::sync_checksum::subsystems::include_signature(signature, contents.as_bytes());
        Ok(contents)
    };
    let computer_players = world.players.iter().any(|player| player.control == 2);
    let wrapper = match &map_source {
        None => None,
        Some(_) => Some(script_wrapper(
            &libraries,
            |name| find_source(&map, &dependencies, &roots, name).map(|source| source.is_some()),
            computer_players,
        )?),
    };
    let (source, script_libraries) = match wrapper {
        Some((source, libraries)) => (Some(source), libraries),
        None => (None, Vec::new()),
    };
    let startup = match source {
        None => json!({
            "status": "blocked", "phase": "galaxy source", "reason": "map entry source is missing",
            "source": ENTRY
        }),
        Some(source) if galaxy_diagnostics => {
            let report = galaxy_compile::diagnose(
                WRAPPER,
                &source,
                load,
                &natives,
            );
            let diagnostics: Vec<_> = report
                .errors
                .iter()
                .map(|error| {
                    json!({
                        "source": error.source, "line": error.line, "message": error.message
                    })
                })
                .collect();
            let calls: BTreeMap<_, _> = natives
                .natives
                .iter()
                .filter_map(|(name, binding)| {
                    report
                        .native_sites
                        .get(&binding.index)
                        .map(|&count| (name, count))
                })
                .collect();
            let status = if diagnostics.is_empty() {
                "compiled"
            } else {
                "blocked"
            };
            json!({
                "status": status, "phase": "galaxy compile",
                "galaxyCorpus": {
                    "files": report.files, "loweredFunctions": report.functions,
                    "staticNativeSites": calls, "diagnostics": diagnostics
                }
            })
        }
        Some(source) => match galaxy_compile::compile(
            WRAPPER,
            &source,
            load,
            &natives,
        ) {
            Ok(program) => {
                let mut live = ReplayNativeWorld::new(&world, &random, &natives)?;
                live.set_script_int_constants(program.int_constants.clone());
                // TANK_DUMP_FUNCTIONS: the compiled function table (index = the VM state's +0x2c) for trace work.
                if std::env::var_os("TANK_DUMP_FUNCTIONS").is_some() {
                    for (index, function) in program.functions.iter().enumerate() {
                        eprintln!("FUNCTION {index:#x} {}", function.name);
                    }
                }
                // TANK_DUMP_PROGRAM=<file>: the code and function records in the layout of galaxy_vm_image.py
                // (GVM1), and `<file>.names` with one function name per line, for comparison with the engine's.
                if let Some(path) = std::env::var_os("TANK_DUMP_PROGRAM") {
                    let mut out = b"GVM1".to_vec();
                    out.extend((program.code.len() as u32).to_le_bytes());
                    out.extend(&program.code);
                    out.extend((program.functions.len() as u32).to_le_bytes());
                    let mut names = String::new();
                    for function in &program.functions {
                        for value in [function.local_words, function.stack_bytes, function.code_offset, function.argument_bytes] {
                            out.extend(value.to_le_bytes());
                        }
                        out.extend((function.handle_locals.len() as u32).to_le_bytes());
                        for offset in &function.handle_locals {
                            out.extend(offset.to_le_bytes());
                        }
                        names.push_str(&function.name);
                        names.push('\n');
                    }
                    fs::write(&path, out)?;
                    let mut names_path = path.clone();
                    names_path.push(".names");
                    fs::write(names_path, names)?;
                }
                let mut runtime = Runtime::new(&program, &natives, live);
                // TANK_TRACE_GALAXY_HANDLES=<file>: every handle made and released, appended after each loop.
                let handle_trace = std::env::var_os("TANK_TRACE_GALAXY_HANDLES");
                if handle_trace.is_some() {
                    runtime.enable_handle_trace();
                }
                let start_handles = runtime.install_start_handles(&program);
                if galaxy_tick_probe {
                    runtime.enable_random_trace();
                }
                // Placed units exist from map load on, with their type behaviors, before the
                // map script starts.
                let placed = start_handles.and_then(|()| {
                    let (world, objects) = runtime.world_and_objects();
                    world.add_placed_unit_behaviors(objects)
                });
                let result = placed
                    .map_err(|detail| RuntimeError {
                        tick: 0,
                        function: None,
                        native: None,
                        detail,
                    })
                    .and_then(|()| runtime.initialize_map_with_libraries(&script_libraries));
                let map_init_dispatched = result.is_ok();
                let mut galaxy_through = 0;
                let mut partial_ticks = Vec::new();
                let mut inputs = replay.game_ticks(&schema)?.skip(1);
                let result = result.and_then(|()| {
                    // This probe runs Galaxy and the implemented part of the
                    // unit lifecycle. The clock marks VM progress only.
                    let through = if galaxy_tick_probe {
                        through_loop.unwrap_or(1)
                    } else {
                        1
                    };
                    // The loop-zero user leaves raise PlayerLeft once the map's triggers exist. Each leave message
                    // goes through 0xb60c10: 0x9de8e0(player), then a pass 0xac0c90(cl = 1) at once (and 0xac1730),
                    // which dispatches every event queued so far, those raised by the MapInit triggers first. The
                    // pass runs at game time 0: snapshot_07 (game time 0x100) holds PlayerLeavesGameIsHumanPlayer's
                    // 5 s wait with start stamp +0x124 = 0 (it resumes on loop 80), and MMSafeRegionBehavior's 1/16 s
                    // wait stamped 0x100 by the loop-1 walk. The record's result +0x1e is still 0: only 0x9e10e0
                    // (game end, failed checks) sets it.
                    let mut clock = runtime.world().starting_clock();
                    // 0x986cfa runs the initial phase before the startup relink
                    // at 0x986d57. Regular unit passes do their own relink.
                    runtime.advance_initial_phase(&clock)?;
                    runtime.world_and_objects().0.relink_units();
                    // The leave messages come after the game start 0x986a40 (initial pass, relink) returned.
                    for player in runtime.world().loop_zero_leaves().to_vec() {
                        runtime.world_and_objects().0.apply_loop_zero_leave(player);
                        runtime.queue_player_left(player, 0);
                        runtime.advance_initial_phase(&clock)?;
                        runtime.free_finished_records();
                    }
                    runtime.world_and_objects().0.begin_loop_steps();
                    let mut pending = Vec::new();
                    for game_loop in 1..=through.min(replay.header.game_loops) {
                        let input_error = |detail: String| RuntimeError {
                            tick: u64::from(game_loop),
                            function: None,
                            native: None,
                            detail,
                        };
                        let batch = inputs
                            .next()
                            .expect("within the replay's declared end")
                            .map_err(|error| input_error(error.to_string()))?;
                        let mut executing = std::mem::take(&mut pending);
                        for event in batch.events {
                            let message = event
                                .replay_message()
                                .ok_or_else(|| input_error("game event has no user".into()))?;
                            if message.is_user_session() {
                                executing.push(event);
                            } else {
                                pending.push(event);
                            }
                        }
                        let (world, objects) = runtime.world_and_objects();
                        world.begin_loop_events(objects).map_err(input_error)?;
                        for event in executing {
                            let (world, objects) = runtime.world_and_objects();
                            if let Some(key) = world.apply_replay_event(&event, objects).map_err(input_error)? {
                                runtime.queue_key_input(key);
                            }
                        }
                        let offsets = runtime.world_and_objects().0.take_sound_offsets();
                        for (player, handle) in offsets {
                            // Case 5 of 0xc27af0 -> 0xa8f4b0: marks the player on the kind-3 waits on that sound.
                            runtime.sound_offset(player, handle).map_err(input_error)?;
                        }
                        let done = runtime.world_and_objects().0.take_soundtracks_done();
                        for (player, index) in done {
                            // 0xa8f5b0 changes only threads waiting on a soundtrack; with none, nothing.
                            if runtime.pending_soundtracks().next().is_none() {
                                continue;
                            }
                            let links = soundtrack_links.as_ref().ok_or_else(|| {
                                input_error(
                                    "STriggerSoundtrackDoneEvent needs the engine soundtrack link order (0x5e1940; --soundtrack-links)".into(),
                                )
                            })?;
                            // An index past the catalog is a null link (0x5e1940), which no wait holds.
                            if let Some(catalog) = links.get(usize::from(index)) {
                                runtime.soundtrack_done(player, catalog);
                            }
                        }
                        clock.flags = runtime.world().starting_clock().flags;
                        clock.advance();
                        runtime.advance_phase(&clock, false)?;
                        let (world, objects) = runtime.world_and_objects();
                        // 0x985880 calls 0x1ce6190 immediately after Galaxy phase 0, before the unit walk.
                        world.advance_player_ai().map_err(input_error)?;
                        // 0x1ce6190 then tail-calls the unit think tree scheduler 0x1cf11e0.
                        world.advance_unit_ai(objects).map_err(input_error)?;
                        world.advance_periodic_buffs(objects, game_loop).map_err(input_error)?;
                        world.advance_fidgets(game_loop).map_err(input_error)?;
                        // 0x999550 runs the movers and then the crowd pass 0xb855b0 before the spatial pass.
                        world.advance_motion(objects, game_loop).map_err(input_error)?;
                        world.advance_missile_searches(objects).map_err(input_error)?;
                        let grid_before = world.grid_crc();
                        let grid_word = world.advance_grid_pass();
                        world.advance_vision().map_err(input_error)?;
                        world.advance_creep(objects, game_loop).map_err(input_error)?;
                        world.advance_contexts().map_err(input_error)?;
                        // Trigger events of orders, dialog controls and the crowd pass: their dispatch is not
                        // ported, so one a script listens to stops the replay.
                        let raised = world.take_trigger_events();
                        let world = runtime.world();
                        let is_abil = |link: &str| world.has_abil(link);
                        for (event, what) in &raised {
                            if let Some(trigger) = runtime.enabled_listener(event, &is_abil) {
                                return Err(input_error(format!(
                                    "{what} raises {}, which the enabled trigger {trigger} may take (dispatch not ported)",
                                    event.native()
                                )));
                            }
                        }
                        runtime.advance_phase(&clock, true)?;
                        runtime.world_and_objects().0.finish_tick_pool7c();
                        // 0xaec7a0 at 0x98599c: the revealers the step's walk queued.
                        let (world, objects) = runtime.world_and_objects();
                        world.register_created_units();
                        world.destroy_queued_revealers(objects);
                        // 0xb224b0 at 0x9859a6.
                        world.retire_augment_records();
                        world.recycle_behavior_slots();
                        // 0xac1730 at 0x9859cb: the records of the threads that finished in the step's walks.
                        runtime.free_finished_records();
                        runtime.world_and_objects().0.recycle_removed_units();
                        // 0x9deb80 runs the per-player score update after the tick's systems (0x9e2290).
                        runtime.world_and_objects().0.advance_uncontested_combat(game_loop);
                        if let Some(path) = std::env::var_os("TANK_DUMP_GALAXY_HANDLES") {
                            use std::io::Write as _;
                            let (next, free, live) = runtime.handle_table();
                            let mut row = serde_json::json!({"loop": game_loop, "next": next, "free": free, "live": live});
                            if game_loop <= 2 {
                                row["strings"] = serde_json::json!(runtime.string_texts());
                            }
                            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| input_error(e.to_string()))?;
                            writeln!(file, "{row}").map_err(|e| input_error(e.to_string()))?;
                        }
                        if let Some(path) = handle_trace.as_ref() {
                            use std::io::Write as _;
                            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| input_error(e.to_string()))?;
                            for line in runtime.take_handle_trace() {
                                writeln!(file, "{line}").map_err(|e| input_error(e.to_string()))?;
                            }
                            writeln!(file, "END LOOP {game_loop}").map_err(|e| input_error(e.to_string()))?;
                        }
                        if galaxy_tick_probe {
                            let (world, objects) = runtime.world_and_objects();
                            let mut tick = world.partial_tick_state(
                                objects.sound_handles(), signature,
                                game_loop,
                                grid_before,
                                grid_word,
                            );
                            ReplayNativeWorld::record_galaxy_crc(&runtime, &mut tick);
                            partial_ticks.push(tick);
                        }
                        galaxy_through = game_loop;
                    }
                    Ok(())
                });
                let observed: Vec<_> = runtime.seen_natives().collect();
                let pending_soundtracks: Vec<_> = runtime.pending_soundtracks().collect();
                let pending_map_init = runtime.pending_map_init_threads();
                let mutations = runtime.world().startup_mutations();
                match result {
                    Err(error) => json!({
                        "status": "blocked", "phase": "galaxy runtime",
                        "reason": error.detail, "function": error.function, "native": error.native,
                        "vmGameClock": error.tick, "observedNatives": observed,
                        "galaxyProbeThrough": galaxy_through,
                        "partialTicks": partial_ticks,
                        "randomCalls": runtime.random_trace(),
                        "mapInitDispatched": map_init_dispatched, "pendingMapInitThreads": pending_map_init,
                        "pendingSoundtrackCompletions": pending_soundtracks,
                        "compiledFunctions": program.functions.len(), "bytecodeBytes": program.code.len(),
                        "startupMutations": mutations,
                    }),
                    Ok(()) => json!({
                        "status": "blocked", "phase": "gameplay tick",
                        "reason": "full gameplay unit pass and checksum phase are unavailable",
                        "galaxyProbeThrough": galaxy_through,
                        "partialTicks": partial_ticks,
                        "randomCalls": runtime.random_trace(),
                        "observedNatives": observed, "compiledFunctions": program.functions.len(),
                        "mapInitDispatched": map_init_dispatched, "pendingMapInitThreads": pending_map_init,
                        "pendingSoundtrackCompletions": pending_soundtracks,
                        "startupMutations": mutations,
                    }),
                }
            }
            Err(error) => json!({
                "status": "blocked", "phase": "galaxy compile", "reason": error.message,
                "source": error.source, "line": error.line
            }),
        },
    };
    let report = if let Some(through) = through_loop {
        let mut frame = startup;
        frame["completedThrough"] = json!(world.replay.client.tick);
        frame["loop"] = json!(world.replay.client.tick + 1);
        frame["requestedThrough"] = json!(through);
        frame["verifiedReplayMap"] = json!(verified_map);
        frame["archiveCommandCrcByClientLoop"] = json!(replay_command_crc(
            &replay,
            &schema,
            &world.replay.client,
            through,
        )?);
        frame
    } else {
        let client = &world.replay.client;
        json!({
            "protocolBuild": replay.header.protocol_build,
            "schemaBuild": schema.build,
            "verifiedReplayMap": verified_map,
            "gameLoop": client.tick,
            "mapSize": [world.map.width, world.map.height],
            "playableBounds": world.map.playable_bounds,
            "players": world.players.iter().map(|p| [u32::from(p.id), p.control]).collect::<Vec<_>>(),
            "matchSeed": world.replay.match_seed,
            "lobbyHash": client.session_hash,
            "userMaskAfterLoopZero": client.players,
            "commandCrcAfterLoopZero": client.command_crc,
            "playerTables": client.slots.as_slice(),
            "streamsBeforeMapStartup": world.replay.streams.map(|r| [r.acc, r.packed]),
            "placedUnits": world.placed_units,
            "points": world.points,
            "startup": startup,
        })
    };
    serde_json::to_writer(io::stdout().lock(), &report)?;
    println!();
    Ok(())
}

/// The terrain mesh `0xb63bc0` from the map and catalogs against the engine's record: the reader's seed list and
/// doodad footprint entries, the playable bounds of its rasterizations, and the mesh after its third triangulation.
fn navmesh_terrain_check_report(
    world: &hots_formats::stormreplay::StartupWorld,
    record: &[u8],
    vectors: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    use hots_replay_core::navmesh::NavMesh;
    use hots_replay_core::navmesh_build::{build_terrain, read_terrain_record};
    let sources = world.navmesh_terrain_sources()?;
    let engine = read_terrain_record(record);
    let mut problems = Vec::new();
    if sources.seeds != engine.seeds {
        problems.push(format!("seeds: ours {:?}, engine {:?}", sources.seeds, engine.seeds));
    }
    if let Some((bounds, ..)) = engine.rasters.first() {
        if *bounds != sources.playable {
            problems.push(format!("playable: ours {:?}, engine {bounds:?}", sources.playable));
        }
    }
    let (ours, theirs) = (&sources.doodad_footprints, &engine.footprints);
    if ours.len() != theirs.len() {
        problems.push(format!("doodad entries: ours {}, engine {}", ours.len(), theirs.len()));
    }
    for (i, (a, b)) in ours.iter().zip(theirs).enumerate() {
        let same = a.position == b.position
            && a.rotation == b.rotation
            && a.occlude_height == b.occlude_height
            && a.boosted_cliff_level == b.boosted_cliff_level
            && a.shape == b.shape;
        if !same && problems.len() < 20 {
            problems.push(format!("doodad entry {i}: ours {a:?}
    engine {b:?}"));
        }
    }
    let mut mesh = NavMesh::new();
    build_terrain(&sources, &mut mesh);
    let mesh_same = engine.grids.last().is_some_and(|(_, live)| mesh.live_bytes() == *live);
    if !mesh_same {
        problems.push("terrain mesh differs from the engine's third triangulation".into());
    }
    println!(
        "navmesh terrain: map {:?}, playable {:?}, {} seeds, {} doodad entries ({} with a shape); mesh {}",
        sources.map_size,
        sources.playable,
        sources.seeds.len(),
        ours.len(),
        ours.iter().filter(|entry| !entry.shape.points.is_empty()).count(),
        if mesh_same { "bit-exact" } else { "differs" }
    );
    for problem in &problems {
        println!("  {problem}");
    }
    if let Some(vectors) = vectors {
        let ours = world.navmesh_unit_footprints()?;
        let theirs = recorded_dynamic_footprints(vectors);
        let mut unit_problems = Vec::new();
        if ours.len() != theirs.len() {
            unit_problems.push(format!("unit footprints: ours {}, engine {}", ours.len(), theirs.len()));
        }
        for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
            if (a.position, a.code, &a.shape) != (b.position, b.code, &b.shape) && unit_problems.len() < 12 {
                unit_problems.push(format!(
                    "unit footprint {i}: ours {:?} code {} kind {} r {:#x} | engine {:?} code {} kind {} r {:#x}",
                    a.position, a.code, a.shape.kind, a.shape.radius, b.position, b.code, b.shape.kind, b.shape.radius
                ));
            }
        }
        let mut manager = hots_replay_core::navmesh_build::NavManager::new();
        manager.reset_terrain(&sources);
        for footprint in &ours {
            manager.insert_dynamic(footprint);
        }
        let mut engine_b = hots_replay_core::navmesh_build::NavManager::new();
        engine_b.reset_terrain(&sources);
        for footprint in &theirs {
            engine_b.insert_dynamic(footprint);
        }
        let b_same = manager.dynamic_mesh.live_bytes() == engine_b.dynamic_mesh.live_bytes();
        println!(
            "navmesh units: {} footprints from the placements, {} recorded; mesh B {}",
            ours.len(),
            theirs.len(),
            if b_same { "equals the recorded map load" } else { "differs" }
        );
        for problem in &unit_problems {
            println!("  {problem}");
        }
        problems.extend(unit_problems);
        if !b_same {
            problems.push("mesh B differs".into());
        }
    }
    if problems.is_empty() { Ok(()) } else { Err("navmesh terrain differs from the engine record".into()) }
}

/// The `0xa7bab0` calls of a `--navmesh-vectors` recording (records 'NVOP': rva, args, blobs, flagged before / after
/// mesh states, result) as unit footprints.
fn recorded_dynamic_footprints(data: &[u8]) -> Vec<hots_replay_core::navmesh_build::UnitFootprint> {
    use hots_replay_core::navmesh::NavShape;
    let u32_at = |pos: usize| u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap());
    let i32_at = |blob: &[u8], pos: usize| i32::from_le_bytes(blob[pos..pos + 4].try_into().unwrap());
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let rva = u32_at(pos + 4);
        let nargs = u32_at(pos + 8) as usize;
        let code = data[pos + 12 + 8 * 3];
        pos += 12 + 8 * nargs;
        let nblobs = u32_at(pos) as usize;
        pos += 4;
        let mut blobs = Vec::new();
        for _ in 0..nblobs {
            let len = u32_at(pos) as usize;
            blobs.push(&data[pos + 4..pos + 4 + len]);
            pos += 4 + len;
        }
        for _ in 0..2 {
            let present = data[pos];
            pos += 1;
            if present == 1 {
                pos += 4 + u32_at(pos) as usize;
            }
        }
        pos += 8;
        if rva == 0xa7bab0 {
            out.push(hots_replay_core::navmesh_build::UnitFootprint {
                shape: NavShape::from_bytes(blobs[0]).expect("shape"),
                position: (i32_at(blobs[1], 0), i32_at(blobs[1], 4)),
                code,
            });
        }
    }
    out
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
