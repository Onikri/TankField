//! What a replay's file alone tells the client: the list of the user's replays and the passport of a match beside its stream
//! (`<stream>.units.json`): heroes, sides, map, and how many units of every type it shows at once. The same answers as
//! `decomp/scripts/replay_simulate.py` gives, without Python.

use crate::places;
use hots_formats::stormreplay::{EventStream, ReplayHeader, ReplaySchema, SchemaPolicy, StormReplay};
use hots_game_data::{discover_installation, StormMapStorage};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

/// The engine opens replays of its own build only.
pub const BUILD: u32 = 98785;

/// How the values of a replay follow one another (scripts/build-replay-protocol.py).
pub fn schema() -> Result<ReplaySchema, String> {
    serde_json::from_str(include_str!("../engine/protocol94083.json")).map_err(|error| format!("protocol94083.json: {error}"))
}

/// The user's replays, newest first: from the game's folders, wherever Windows has moved Documents.
pub fn files() -> Vec<PathBuf> {
    hots_replay_card::files()
}

pub fn header(path: &Path, schema: &ReplaySchema) -> Result<ReplayHeader, String> {
    ReplayHeader::read(path, schema).map_err(|error| error.to_string())
}

/// The engine's program image of a version; the version's data lie in `.codex-local/casc-NUMBER-view`.
pub fn image(build: u32) -> PathBuf {
    let name = if build == BUILD { "boot_image".to_owned() } else { format!("boot_image_{build}") };
    places::local().join(if places::STANDALONE { "engine" } else { "port" }).join(name)
}
/// The versions the engine inside a program for other computers can be, the newest first. It is the installed game's, if it can be; when the
/// game has gone on to a version this program does not know, it stays the newest of these.
const CARRIED: [u32; 4] = [98858, 98785, 98746, 98348];
/// Is there all the engine needs for replays of this version?
pub fn plays(build: u32) -> bool {
    if places::STANDALONE { return CARRIED.contains(&build) && places::data(build).is_some() }
    build == BUILD || image(build).with_extension("bin").is_file() && places::data(build).is_some()
}
/// All versions the engine can be started with here, the newest first.
pub fn builds() -> Vec<u32> {
    if places::STANDALONE { return CARRIED.into_iter().filter(|build| plays(*build)).collect() }
    let images = std::fs::read_dir(image(BUILD).with_file_name("")).into_iter().flatten().flatten();
    let others = images.filter_map(|entry| entry.file_name().to_str()?.strip_prefix("boot_image_")?.strip_suffix(".bin")?.parse().ok());
    let mut builds: Vec<u32> = others.filter(|build| *build != BUILD && plays(*build)).chain([BUILD]).collect();
    builds.sort_unstable_by(|a, b| b.cmp(a));
    builds
}
/// The version of this run's engine. The engine's memory has one place in a process, so another version takes a new run.
pub fn own_build() -> u32 {
    let installed = || places::game_build().filter(|build| places::STANDALONE && plays(*build));
    std::env::var(OF_BUILD).ok().and_then(|build| build.parse().ok()).filter(|build| plays(*build)).or_else(installed).unwrap_or(if places::STANDALONE { CARRIED[0] } else { BUILD })
}
pub const OF_BUILD: &str = "TANK_FIELD_ENGINE_BUILD";

/// The version a replay was recorded in, when the engine of this run is of another one.
pub fn other_build(path: &Path) -> Option<u32> {
    let schema = schema().ok()?;
    header(path, &schema).ok().map(|header| header.build).filter(|build| *build != own_build())
}

fn walk(folder: &Path, extension: &str, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            folders.push(path);
        } else if path.extension().is_some_and(|found| found.eq_ignore_ascii_case(extension)) {
            files.push(path);
        }
    }
    found.append(&mut files);
    for folder in folders {
        walk(&folder, extension, found);
    }
}

/// A blob of the replay: an array of bytes.
fn bytes(value: &Value) -> Vec<u8> {
    value.as_array().into_iter().flatten().filter_map(|byte| u8::try_from(byte.as_u64()?).ok()).collect()
}

fn text(value: &Value) -> String {
    String::from_utf8_lossy(&bytes(value)).into_owned()
}

/// A unit of the tracker's stream.
struct Row {
    kind: String,
    tag: u32,
    unit_type: String,
    player: u64,
    x: i64,
    y: i64,
}

fn tracker(replay: &StormReplay, schema: &ReplaySchema) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for event in replay.events(schema, EventStream::Tracker).map_err(|error| error.to_string())? {
        let event = event.map_err(|error| error.to_string())?;
        let kind = event.name.rsplit('.').next().unwrap_or_default();
        if !matches!(
            kind,
            "SUnitBornEvent" | "SUnitInitEvent" | "SUnitDiedEvent" | "SUnitOwnerChangeEvent" | "SUnitTypeChangeEvent"
        ) {
            continue;
        }
        let word = |key: &str| event.payload[key].as_u64().unwrap_or(0);
        rows.push(Row {
            kind: kind.to_owned(),
            tag: (word("m_unitTagIndex") << 18 | word("m_unitTagRecycle")) as u32,
            unit_type: text(&event.payload["m_unitTypeName"]),
            player: word("m_controlPlayerId"),
            x: event.payload["m_x"].as_i64().unwrap_or(0),
            y: event.payload["m_y"].as_i64().unwrap_or(0),
        });
    }
    Ok(rows)
}

/// The map's name as the replay has it, in the language of the game that wrote it.
pub fn map_title(path: &Path) -> Option<String> {
    let replay = StormReplay::open(path, &schema().ok()?, SchemaPolicy::CompatibilityProbe).ok()?;
    Some(text(&replay.details["m_title"])).filter(|title| !title.is_empty())
}

/// The match's passport.
pub fn passport(path: &Path, schema: &ReplaySchema) -> Result<Value, String> {
    let replay = StormReplay::open(path, schema, SchemaPolicy::CompatibilityProbe).map_err(|error| error.to_string())?;
    let rows = tracker(&replay, schema)?;
    let players = replay.details["m_playerList"].as_array().cloned().unwrap_or_default();
    // a player's number is its place in the list from 1 on
    let mut teams: BTreeMap<u64, u64> =
        (1..).zip(&players).map(|(player, row)| (player, row["m_teamId"].as_u64().unwrap_or(0))).collect();
    let own = teams.clone();

    // a hero is the first unit of its type class a player gets; a side's heroes are 1-5 and 6-10 in the players' order
    let mut heroes: BTreeMap<u64, &Row> = BTreeMap::new();
    let mut order = Vec::new();
    for row in &rows {
        if row.kind == "SUnitBornEvent"
            && row.unit_type.starts_with("Hero")
            && own.contains_key(&row.player)
            && !heroes.contains_key(&row.player)
        {
            heroes.insert(row.player, row);
            order.push(row.player);
        }
    }
    let heroes_json: Vec<Value> = order
        .iter()
        .map(|player| {
            let (row, team) = (heroes[player], own[player]);
            let place = heroes.keys().filter(|other| own[other] == team && *other < player).count() as u64;
            json!({
                "player": player, "team": team, "type": row.unit_type, "tracker_tag": row.tag,
                "memory_tag": (row.tag >> 18) << 22 | (row.tag & 0x3ffff), "x": row.x, "y": row.y,
                "unit_id": 1 + place + 5 * team, "name": text(&players[*player as usize - 1]["m_hero"]),
            })
        })
        .collect();

    // the computer players own the buildings: the side of the heroes born nearest to their core
    let cores: Vec<&Row> =
        rows.iter().filter(|row| row.kind == "SUnitBornEvent" && row.unit_type == "KingsCore").collect();
    for core in &cores {
        if teams.contains_key(&core.player) {
            continue;
        }
        let distance = |hero: &Row| (hero.x - core.x).pow(2) + (hero.y - core.y).pow(2);
        if let Some(nearest) = order.iter().min_by_key(|player| distance(heroes[player])) {
            teams.insert(core.player, own[nearest]);
        }
    }

    let mut out = json!({
        "replay": path.file_name().unwrap_or_default().to_string_lossy(),
        "heroes": heroes_json,
        "teams": teams.iter().map(|(player, team)| (player.to_string(), json!(team))).collect::<serde_json::Map<_, _>>(),
        "cores": cores.iter().map(|core| json!({"player": core.player, "x": core.x, "y": core.y})).collect::<Vec<_>>(),
        "loops": replay.header.game_loops,
        "pools": pools(&rows, own),
        "map_title": text(&replay.details["m_title"]),
    });
    let (file, battleground) = map(&replay.details);
    if let Some(file) = file {
        out["map_file"] = json!(file.to_string_lossy());
    }
    if let Some(battleground) = battleground {
        out["battleground"] = json!(battleground);
    }
    Ok(out)
}

/// How many units of every type a side has at once at most; side 2 is nobody's.
fn pools(rows: &[Row], mut teams: BTreeMap<u64, u64>) -> Vec<Value> {
    teams.insert(11, 0); // the sides' buildings and minions
    teams.insert(12, 1);
    let side = |player: u64| teams.get(&player).copied().unwrap_or(2);
    let mut alive: HashMap<u32, (String, u64)> = HashMap::new();
    let mut count: BTreeMap<(String, u64), (u32, u32)> = BTreeMap::new(); // now, at most
    for row in rows {
        let before = alive.remove(&row.tag);
        let now = match (row.kind.as_str(), &before) {
            ("SUnitBornEvent" | "SUnitInitEvent", _) => Some((row.unit_type.clone(), side(row.player))),
            ("SUnitOwnerChangeEvent", Some(known)) => Some((known.0.clone(), side(row.player))),
            ("SUnitTypeChangeEvent", Some(known)) => Some((row.unit_type.clone(), known.1)),
            _ => None,
        };
        if let Some(before) = before {
            count.entry(before).or_default().0 -= 1;
        }
        if let Some(now) = now {
            let counted = count.entry(now.clone()).or_default();
            counted.0 += 1;
            counted.1 = counted.1.max(counted.0);
            alive.insert(row.tag, now);
        }
    }
    count.iter().map(|((unit_type, side), (_, most))| json!({"type": unit_type, "side": side, "count": most})).collect()
}

/// The map's file in Battle.net's cache (the last file the replay names) and the name of the installed map of the same
/// battleground: the last `mapmods` mod among the map's dependencies that an installed map is named after.
fn map(details: &Value) -> (Option<PathBuf>, Option<String>) {
    let mut mods: Vec<String> = details["m_modPaths"].as_array().into_iter().flatten().map(text).collect();
    let mut file = None;
    if let Some(handle) = details["m_cacheHandles"].as_array().and_then(|handles| handles.last()) {
        let digest: String = bytes(handle).iter().skip(8).map(|byte| format!("{byte:02x}")).collect();
        let data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
        if digest.len() == 64 {
            let path = Path::new(&data)
                .join("Blizzard Entertainment\\Battle.net\\Cache")
                .join(&digest[..2])
                .join(&digest[2..4])
                .join(format!("{digest}.s2ma"));
            if let Ok(archive) = std::fs::read(&path).map_err(|_| ()).and_then(|data| StormMapStorage::from_bytes(&path, data).map_err(|_| ())) {
                let info = archive.read_member_bounded("DocumentInfo", 1 << 20);
                let info = info.map(|blob| String::from_utf8_lossy(blob.bytes()).into_owned()).unwrap_or_default();
                let inside = info.split("<Dependencies>").last().unwrap_or_default();
                let inside = inside.split("</Dependencies>").next().unwrap_or_default();
                mods = inside.split('<').map(str::to_owned).collect();
                file = Some(path);
            }
        }
    }
    let mut maps = Vec::new();
    if let Some(folder) = hots_game_data::stormmap::workspace_maps() {
        walk(&folder, "stormmap", &mut maps);
    }
    if let Ok(install) = discover_installation() {
        walk(&install.root().join("maps"), "stormmap", &mut maps);
    }
    let installed: Vec<(String, String)> = maps
        .iter()
        .map(|path| {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            let parts: Vec<&str> = name.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|part| !part.is_empty()).collect();
            (parts.concat(), parts.join("-"))
        })
        .collect();
    let battleground = mods.iter().rev().find_map(|dependency| {
        let path = dependency.to_lowercase().replace('\\', "/");
        let name = path.split_once("mapmods/")?.1.split(".stormmod").next()?.rsplit('/').next()?.to_owned();
        let stem = ["data", "mechanics", "sound"].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(&name);
        let same = installed.iter().find(|(key, _)| key == stem);
        same.or_else(|| installed.iter().find(|(key, _)| key.starts_with(stem))).map(|(_, slug)| slug.clone())
    });
    (file, battleground)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The passports `replay_simulate.py` gives (a folder of `*.units.json`) against ours:
    /// `PASSPORTS=<folder> cargo test -p tank-field-native passports -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn passports_agree() {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let schema = schema().unwrap();
        let replays = files();
        let (mut same, mut different) = (0, 0);
        for entry in std::fs::read_dir(std::env::var("PASSPORTS").unwrap()).unwrap().flatten() {
            let theirs: Value = serde_json::from_slice(&std::fs::read(entry.path()).unwrap()).unwrap();
            let name = theirs["replay"].as_str().unwrap();
            let replay = replays.iter().find(|path| path.file_name().is_some_and(|found| found == name)).unwrap();
            let ours = passport(replay, &schema).unwrap_or_else(|error| json!({"error": error}));
            let keys: std::collections::BTreeSet<_> =
                ours.as_object().unwrap().keys().chain(theirs.as_object().unwrap().keys()).collect();
            let unequal: Vec<_> = keys.into_iter().filter(|key| ours[key.as_str()] != theirs[key.as_str()]).collect();
            if unequal.is_empty() {
                same += 1;
            } else {
                different += 1;
                println!("{:?}: {unequal:?} {} {}", entry.file_name(), ours["error"], ours["battleground"]);
            }
        }
        println!("{same} passports agree, {different} differ");
        assert!(same > 0 && different == 0);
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
