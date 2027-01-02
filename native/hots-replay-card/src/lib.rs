//! What one `.StormReplay` file tells about its match, without the client's interface and without the engine: when and where it was
//! played, who played (nicks, BattleTags), whom they played, how it ended and what each of them did. The archive and the protocol are
//! read by hots-formats; this crate only picks the facts out of them. A fact the file does not hold stays empty.

mod folders;
pub use folders::{files, folders};

use hots_formats::stormreplay::{EventStream, ReplaySchema, SchemaPolicy, StormReplay};
use hots_game_data::StormMapStorage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// The engine counts so many loops to a second of the match.
pub const LOOPS_PER_SECOND: u32 = 16;
/// A replay is a few megabytes; anything far bigger is not one.
const MAX_REPLAY_BYTES: u64 = 64 << 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// When the match was played, seconds since 1970-01-01 UTC (`m_timeUTC` of replay.details).
    pub time_utc: Option<i64>,
    /// The map's name in the language of the game that wrote the file.
    pub map: String,
    /// The map's name in the game's scripts, the same in every language ("LostCavern"). Only a match played to its end tells it.
    pub map_id: Option<String>,
    pub mode: Mode,
    /// The matchmaking queue's number (`m_ammId`), for the queues this program has no name for as well.
    pub queue: Option<u32>,
    /// Length of the match in game loops (16 a second) and in whole seconds.
    pub loops: u32,
    pub seconds: u32,
    /// The game's version.
    pub build: u32,
    /// The winning side, 0 or 1; none when the file does not tell it.
    pub winner: Option<u8>,
    pub bans: Vec<Ban>,
    /// The players of the two sides, in the order of the match (slots 1 to 10).
    pub players: Vec<Player>,
    /// The random seeds of the match: of its description and of its lobby. All who play it have the same.
    pub seed: [u32; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Not told, or a queue this program has no name for: see `Card::queue`.
    #[default]
    Unknown,
    /// Without the matchmaker: a game somebody made and invited to.
    Custom,
    /// Without Battle.net: the game's own trials.
    Offline,
    QuickMatch,
    StormLeague,
    Aram,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ban {
    /// The side that banned.
    pub side: u8,
    /// The hero as the event names it.
    pub hero: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Player {
    /// The player's number in the match, 1 to 10.
    pub slot: u8,
    pub nick: String,
    /// "Name#1234", from the lobby's records in the file.
    pub battle_tag: Option<String>,
    /// The account's handle, "region-Hero-realm-number": the same after a change of nick.
    pub handle: Option<String>,
    /// 0 or 1.
    pub side: u8,
    /// The hero's name in the language of the game that wrote the file.
    pub hero: String,
    /// The hero's unit, the same in every language ("HeroArthas").
    pub unit: Option<String>,
    /// The hero's level in this match at its end.
    pub level: Option<u32>,
    pub won: Option<bool>,
    /// A computer player.
    pub ai: bool,
    pub stats: Stats,
    /// The talents taken, lowest tier first, by their names in the game's data.
    pub talents: Vec<String>,
}

/// The numbers of the score screen. None where the file has no number (the match not played to its end, or the hero has none).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    /// Killing blows (`SoloKill`).
    pub kills: Option<i64>,
    pub assists: Option<i64>,
    /// Enemy heroes' deaths taken part in (`Takedowns`).
    pub takedowns: Option<i64>,
    pub deaths: Option<i64>,
    pub hero_damage: Option<i64>,
    pub siege_damage: Option<i64>,
    pub healing: Option<i64>,
    pub self_healing: Option<i64>,
    pub damage_taken: Option<i64>,
    pub experience: Option<i64>,
    /// Seconds.
    pub time_dead: Option<i64>,
}

impl Card {
    /// The match's fingerprint, 32 hex digits: the same for the files of one match written by different players, in any language of
    /// the game. It is made of what the lobby hands to everybody before the match begins: the version, the two random seeds, and the
    /// account of every player with the side it is on.
    pub fn key(&self) -> String {
        let mut who: Vec<String> = self.players.iter().map(|player| format!("{}:{}", player.side, player.handle.as_deref().unwrap_or("ai"))).collect();
        who.sort_unstable();
        let text = format!("{};{};{};{}", self.build, self.seed[0], self.seed[1], who.join(","));
        // FNV-1a of 128 bits: the key is kept in a base and must not change with the compiler
        let mut sum = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128;
        for byte in text.bytes() {
            sum ^= u128::from(byte);
            sum = sum.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        }
        format!("{sum:032x}")
    }

    /// The player with this number in the match (1 to 10).
    pub fn player(&self, slot: u8) -> Option<&Player> {
        self.players.iter().find(|player| player.slot == slot)
    }

    /// The day and time of the match in UTC: year, month, day, hour, minute, second.
    pub fn date_utc(&self) -> Option<[i64; 6]> {
        let time = self.time_utc?;
        let (days, rest) = (time.div_euclid(86_400), time.rem_euclid(86_400));
        // the civil date of a day's number (H. Hinnant, "chrono-Compatible Low-Level Date Algorithms", civil_from_days)
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let of_era = z.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let day = of_year - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = year + era * 400 + i64::from(month <= 2);
        Some([year, month, day, rest / 3600, rest / 60 % 60, rest % 60])
    }
}

/// How the values of a replay follow one another: the client's copy of the protocol.
fn schema() -> Result<&'static ReplaySchema, String> {
    static SCHEMA: std::sync::OnceLock<Result<ReplaySchema, String>> = std::sync::OnceLock::new();
    SCHEMA
        .get_or_init(|| serde_json::from_str(include_str!("../../hots-native-app/engine/protocol94083.json")).map_err(|error| format!("protocol94083.json: {error}")))
        .as_ref()
        .map_err(Clone::clone)
}

/// The card of a replay file. The file is only read.
pub fn card(path: impl AsRef<Path>) -> Result<Card, String> {
    let path = path.as_ref();
    let size = std::fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size > MAX_REPLAY_BYTES {
        return Err("файл слишком велик для реплея".to_owned());
    }
    card_from_bytes(std::fs::read(path).map_err(|error| error.to_string())?)
}

/// The card of a replay that is in memory (one that came over the network).
pub fn card_from_bytes(bytes: Vec<u8>) -> Result<Card, String> {
    if bytes.len() as u64 > MAX_REPLAY_BYTES {
        return Err("файл слишком велик для реплея".to_owned());
    }
    let schema = schema()?;
    let archive = StormMapStorage::from_bytes("replay.StormReplay", bytes.clone()).map_err(|error| error.to_string())?;
    let replay = StormReplay::from_bytes_without_commands("replay.StormReplay", bytes, schema, SchemaPolicy::CompatibilityProbe).map_err(|error| error.to_string())?;
    // the lobby's records of Battle.net: not every replay has them
    let lobby = archive.read_member_bounded("replay.server.battlelobby", MAX_REPLAY_BYTES as usize).ok();
    read(&replay, schema, lobby.as_ref().map_or(&[][..], |blob| blob.bytes()))
}

/// The bytes of a value the protocol calls a blob.
fn blob(value: &Value) -> Vec<u8> {
    value.as_array().into_iter().flatten().filter_map(|byte| u8::try_from(byte.as_u64()?).ok()).collect()
}

fn text(value: &Value) -> String {
    String::from_utf8_lossy(&blob(value)).into_owned()
}

fn number(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|value| u32::try_from(value).ok())
}

/// The value of a key in the pairs of a statistics event.
fn pair<'a>(event: &'a Value, list: &str, key: &str) -> Option<&'a Value> {
    event[list].as_array()?.iter().find(|pair| blob(&pair["m_key"]) == key.as_bytes()).map(|pair| &pair["m_value"])
}

/// What the tracker's stream tells of one player.
#[derive(Default)]
struct Told {
    handle: Option<String>,
    unit: Option<String>,
    chosen: Vec<String>,
    final_talents: Vec<String>,
}

fn read(replay: &StormReplay, schema: &ReplaySchema, lobby: &[u8]) -> Result<Card, String> {
    let details = &replay.details;
    let list = details["m_playerList"].as_array().ok_or("в реплее нет списка игроков")?;
    let description = &replay.init_data["m_syncLobbyState"]["m_gameDescription"];
    let options = &description["m_gameOptions"];
    let queue = number(&options["m_ammId"]);

    // the tracker: a player's number there is its place in the list of the details, from 1 on
    let mut told: Vec<Told> = (0..=list.len()).map(|_| Told::default()).collect();
    let mut score = Value::Null;
    let mut bans = Vec::new();
    let mut map_id = None;
    // a file cut short keeps what stands before the cut
    const ASKED: [&str; 3] = ["SStatGameEvent", "SScoreResultEvent", "SHeroBannedEvent"];
    for event in replay.events(schema, EventStream::Tracker).map_err(|error| error.to_string())?.only(&ASKED) {
        let Ok(event) = event else { break };
        let payload = event.payload;
        match event.name.rsplit('.').next().unwrap_or_default() {
            "SHeroBannedEvent" => {
                // the sides are counted from 1 in this event
                if let Some(side) = number(&payload["m_controllingTeam"]).and_then(|side| side.checked_sub(1)) {
                    bans.push(Ban { side: side as u8, hero: text(&payload["m_hero"]) });
                }
            }
            "SScoreResultEvent" => score = payload,
            "SStatGameEvent" => {
                let name = text(&payload["m_eventName"]);
                let Some(player) = pair(&payload, "m_intData", "PlayerID").and_then(number) else { continue };
                let Some(one) = told.get_mut(player as usize) else { continue };
                let said = |key: &str| pair(&payload, "m_stringData", key).map(text).filter(|value| !value.is_empty());
                match name.as_str() {
                    "PlayerInit" => one.handle = said("ToonHandle"),
                    "PlayerSpawned" => one.unit = said("Hero"),
                    "TalentChosen" => one.chosen.extend(said("PurchaseName")),
                    "EndOfGameTalentChoices" => {
                        one.unit = said("Hero").or_else(|| one.unit.take());
                        one.final_talents = (1..=7).filter_map(|tier| said(&format!("Tier {tier} Choice"))).collect();
                        map_id = said("Map").or(map_id);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    // one row of the score for each number, one column for each player
    let value = |name: &str, player: usize| -> Option<i64> {
        let row = score["m_instanceList"].as_array()?.iter().find(|row| blob(&row["m_name"]) == name.as_bytes())?;
        row["m_values"].as_array()?.get(player - 1)?.as_array()?.last()?["m_value"].as_i64()
    };

    let tags = battle_tags(lobby, &list.iter().map(|row| blob(&row["m_name"])).collect::<Vec<_>>());
    let mut winner = None;
    let mut players = Vec::new();
    for (index, row) in list.iter().enumerate() {
        // observers stand in the list too
        let side = match (number(&row["m_observe"]), number(&row["m_teamId"])) {
            (Some(0), Some(side @ (0 | 1))) => side as u8,
            _ => continue,
        };
        let one = std::mem::take(&mut told[index + 1]);
        let player = index + 1;
        let toon = &row["m_toon"];
        // of the details, which are the same in every file of the match, however far its tracker goes: the key is made of it
        let handle = (|| {
            let id = number(&toon["m_id"]).filter(|id| *id != 0)?;
            let program = String::from_utf8_lossy(&blob(&toon["m_programId"])).trim_matches('\0').to_owned();
            Some(format!("{}-{program}-{}-{id}", number(&toon["m_region"])?, number(&toon["m_realm"])?))
        })()
        .or(one.handle);
        // `m_result`: 1 won, 2 lost, 0 not told
        let won = match number(&row["m_result"]) {
            Some(1) => Some(true),
            Some(2) => Some(false),
            _ => None,
        };
        if won == Some(true) {
            winner = Some(side);
        }
        players.push(Player {
            slot: player as u8,
            nick: text(&row["m_name"]),
            battle_tag: tags[index].clone(),
            ai: handle.is_none(),
            handle,
            side,
            hero: text(&row["m_hero"]),
            unit: one.unit,
            level: value("Level", player).and_then(|level| u32::try_from(level).ok()).filter(|level| *level > 0),
            won,
            stats: Stats {
                kills: value("SoloKill", player),
                assists: value("Assists", player),
                takedowns: value("Takedowns", player),
                deaths: value("Deaths", player),
                hero_damage: value("HeroDamage", player),
                siege_damage: value("SiegeDamage", player),
                healing: value("Healing", player),
                self_healing: value("SelfHealing", player),
                damage_taken: value("DamageTaken", player),
                experience: value("ExperienceContribution", player),
                time_dead: value("TimeSpentDead", player),
            },
            talents: if one.final_talents.is_empty() { one.chosen } else { one.final_talents },
        });
    }

    // Windows file time: 100 ns since 1601-01-01
    let time_utc = details["m_timeUTC"].as_i64().filter(|time| *time > 0).map(|time| time / 10_000_000 - 11_644_473_600);
    let map = text(&details["m_title"]);
    Ok(Card {
        time_utc,
        map,
        map_id,
        mode: mode(options, queue),
        queue,
        loops: replay.header.game_loops,
        seconds: replay.header.game_loops / LOOPS_PER_SECOND,
        build: replay.header.build,
        winner,
        bans,
        players,
        seed: [replay.random_seed, number(&replay.init_data["m_syncLobbyState"]["m_lobbyState"]["m_randomSeed"]).unwrap_or(0)],
    })
}

fn mode(options: &Value, queue: Option<u32>) -> Mode {
    let is = |key: &str| options[key].as_bool().unwrap_or(false);
    if !is("m_battleNet") {
        return Mode::Offline;
    }
    if !is("m_amm") {
        return Mode::Custom;
    }
    // Neither the protocol nor a table of the game names the queues. These are the ones met in the user's replays, told apart by what
    // their matches are: no draft and every map (50001), a draft with bans (50091), the maps of one lane only (50101).
    match queue {
        Some(50001) => Mode::QuickMatch,
        Some(50091) => Mode::StormLeague,
        Some(50101) => Mode::Aram,
        _ => Mode::Unknown,
    }
}

/// The BattleTags of the players whose nicks are given, from `replay.server.battlelobby`. A tag stands there as a byte with its
/// length and then `nick#digits` (seen in the user's replays: the byte before every tag is its length).
fn battle_tags(lobby: &[u8], nicks: &[Vec<u8>]) -> Vec<Option<String>> {
    let found = |nick: &[u8]| -> Vec<String> {
        let mut tags = Vec::new();
        if nick.is_empty() {
            return tags;
        }
        for start in 1..lobby.len().saturating_sub(nick.len() + 1) {
            if lobby[start..start + nick.len()] != *nick || lobby[start + nick.len()] != b'#' {
                continue;
            }
            let Some(tag) = lobby.get(start..start + usize::from(lobby[start - 1])) else { continue };
            let digits = &tag[tag.len().min(nick.len() + 1)..];
            if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
                tags.extend(std::str::from_utf8(tag).ok().map(str::to_owned));
            }
        }
        tags
    };
    nicks
        .iter()
        .enumerate()
        .map(|(index, nick)| {
            let tags = found(nick);
            let namesakes = nicks.iter().filter(|other| *other == nick).count();
            if tags.len() == namesakes {
                // players of one nick: their tags stand in the order of the players
                return tags.get(nicks[..index].iter().filter(|other| *other == nick).count()).cloned();
            }
            // one tag written more than once is still the player's
            let first = tags.first().filter(|first| namesakes == 1 && tags.iter().all(|tag| tag == *first));
            first.cloned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lobby(tags: &[&str]) -> Vec<u8> {
        let mut bytes = vec![7, 7];
        for tag in tags {
            bytes.push(tag.len() as u8);
            bytes.extend(tag.bytes());
            bytes.extend([0, 0]);
        }
        bytes
    }

    #[test]
    fn battle_tags_are_told_by_their_length() {
        let bytes = lobby(&["Aaa#1234", "XAaa#99999", "Bb#5555", "Bb#6666"]);
        let nicks: Vec<Vec<u8>> = ["Aaa", "XAaa", "Bb", "Bb", "Nobody"].iter().map(|nick| nick.as_bytes().to_vec()).collect();
        let told: Vec<Option<String>> = ["Aaa#1234", "XAaa#99999", "Bb#5555", "Bb#6666"].iter().map(|tag| Some(tag.to_string())).chain([None]).collect();
        assert_eq!(battle_tags(&bytes, &nicks), told);
    }

    #[test]
    fn the_key_does_not_depend_on_the_language_or_the_order_of_reading() {
        let player = |side, handle: &str| Player { side, handle: Some(handle.to_owned()), ..Player::default() };
        let mut one = Card { build: 98785, seed: [1, 2], map: "Cursed Hollow".into(), time_utc: Some(5), players: vec![player(0, "2-Hero-1-10"), player(1, "2-Hero-1-20")], ..Card::default() };
        let key = one.key();
        one.map = "Проклятая лощина".into();
        one.time_utc = Some(9);
        one.players.reverse();
        assert_eq!(one.key(), key);
        assert_eq!(key.len(), 32);
        one.seed[0] = 3;
        assert_ne!(one.key(), key);
    }

    #[test]
    fn a_day_and_time_of_a_known_moment() {
        let card = Card { time_utc: Some(1_709_164_805), ..Card::default() };
        assert_eq!(card.date_utc(), Some([2024, 2, 29, 0, 0, 5]));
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
