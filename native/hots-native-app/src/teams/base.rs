//! The matches of one team as this computer knows them, and how a match, its card and its report go into a file and out of it.
use crate::analysis::run;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use hots_replay_card::{Card, Mode, Player};
pub use hots_room::team::wire::Key;
use hots_room::team::wire::{Match, Person, Team};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

/// No card and no report is longer when it is unpacked: what comes from others does not fill the memory.
const LONGEST_CARD: u64 = 1 << 20;
const LONGEST_REPORT: u64 = 48 << 20;

pub fn key_of(card: &Card) -> Option<Key> {
    hots_room::team::desk::unhex(&card.key())
}
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    std::fs::write(&new, bytes).and_then(|()| std::fs::rename(&new, path))
}
fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::best());
    packed.write_all(bytes).expect("written to memory");
    packed.finish().expect("written to memory")
}
fn unpack(bytes: &[u8], longest: u64) -> Option<Vec<u8>> {
    let mut plain = Vec::new();
    ZlibDecoder::new(bytes).take(longest + 1).read_to_end(&mut plain).ok()?;
    (plain.len() as u64 <= longest).then_some(plain)
}
pub fn pack_card(card: &Card) -> Vec<u8> {
    pack(&serde_json::to_vec(card).expect("written to memory"))
}
fn unpack_card(bytes: &[u8]) -> Option<Card> {
    serde_json::from_slice(&unpack(bytes, LONGEST_CARD)?).ok()
}

pub struct Row {
    pub about: Match,
    pub card: Arc<Card>,
}
#[derive(Default)]
pub struct Base {
    pub rows: HashMap<Key, Row>,
    pub upto: u32,
    /// The server has been asked for what is new up to this revision.
    pub asked: Option<u32>,
    pub is_whole: bool,
}
impl Base {
    pub fn read(file: &Path) -> Self {
        let kept: Option<(u32, Vec<Match>)> = std::fs::read(file).ok().and_then(|bytes| hots_room::wire::read(&bytes));
        let mut base = Self::default();
        if let Some((upto, matches)) = kept {
            base.take(matches);
            base.upto = upto;
        }
        base
    }
    pub fn save(&self, file: &Path) {
        let matches: Vec<&Match> = self.rows.values().map(|row| &row.about).collect();
        if let Err(error) = write(file, &hots_room::wire::write(&(self.upto, matches))) {
            crate::write_runtime_log(&format!("[TEAMS] {}: {error}", file.display()));
        }
    }
    pub fn take(&mut self, matches: Vec<Match>) {
        for one in matches {
            if one.gone {
                self.rows.remove(&one.key);
                continue;
            }
            let known = self.rows.get(&one.key).filter(|row| row.about.card == one.card).map(|row| row.card.clone());
            if let Some(card) = known.or_else(|| unpack_card(&one.card).map(Arc::new)) {
                crate::theme::letters_of_nicks(&card);
                self.rows.insert(one.key, Row { about: one, card });
            }
        }
    }
}

// ---- who is who
pub fn is_nick(player: &Player, nick: &str) -> bool {
    use hots_room::team::wire::same_nick;
    !player.ai && player.battle_tag.as_deref().map_or_else(|| same_nick(&player.nick, nick), |tag| same_nick(tag, nick))
}
pub fn person_of<'a>(team: &'a Team, player: &Player) -> Option<&'a Person> {
    team.people.iter().find(|person| person.nicks.iter().any(|nick| is_nick(player, nick)))
}
/// Those of the team who are in this match.
pub fn ours<'a>(team: &'a Team, card: &'a Card) -> Vec<(&'a Player, &'a Person)> {
    card.players.iter().filter_map(|player| person_of(team, player).map(|person| (player, person))).collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    /// They were on both sides.
    Within,
    Unknown,
}
pub fn outcome(card: &Card, ours: &[(&Player, &Person)]) -> Outcome {
    let sides = [0, 1].map(|side| ours.iter().any(|(player, _)| player.side == side));
    match (sides, card.winner) {
        ([true, true], _) => Outcome::Within,
        ([false, false], _) | (_, None) => Outcome::Unknown,
        ([blue, _], Some(winner)) => if (winner == 0) == blue { Outcome::Won } else { Outcome::Lost },
    }
}
/// The kinds of matches one looks for, the most serious first.
pub const MODES: [Mode; 4] = [Mode::StormLeague, Mode::QuickMatch, Mode::Aram, Mode::Custom];
pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Unknown => "Другой режим",
        Mode::Custom => "Своя игра",
        Mode::Offline => "Без сети",
        Mode::QuickMatch => "Быстрая игра",
        Mode::StormLeague => "Штормовая лига",
        Mode::Aram => "ARAM",
    }
}

// ---- time
#[repr(C)]
#[derive(Default)]
struct Tm {
    second: i32,
    minute: i32,
    hour: i32,
    day: i32,
    month: i32,
    year: i32,
    week_day: i32,
    year_day: i32,
    summer: i32,
}
unsafe extern "C" {
    fn _localtime64_s(to: *mut Tm, time: *const i64) -> i32;
}
/// Year, month, day, hour, minute, second where the user is.
pub fn here(time: i64) -> Option<[i32; 6]> {
    let mut tm = Tm::default();
    // SAFETY: both are whole values of the types the C library asks for, and it keeps neither
    (unsafe { _localtime64_s(&mut tm, &time) } == 0).then_some([tm.year + 1900, tm.month + 1, tm.day, tm.hour, tm.minute, tm.second])
}
pub fn date(time: Option<i64>) -> String {
    const MONTHS: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
    let Some([year, month, day, hour, minute, _]) = time.and_then(here) else { return "дата неизвестна".to_owned() };
    format!("{day} {} {year}, {hour}:{minute:02}", MONTHS[(month - 1).clamp(0, 11) as usize])
}
pub fn short_date(time: Option<i64>) -> String {
    time.and_then(here).map_or("–".to_owned(), |[year, month, day, ..]| format!("{day:02}.{month:02}.{:02}", year % 100))
}
pub fn length(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

// ---- files
/// How the game itself would call the file. The map's name comes from others: only letters, digits and few signs of it are taken.
pub fn file_name(card: &Card, key: &Key) -> String {
    let map: String = card.map.chars().filter(|c| c.is_alphanumeric() || " -'".contains(*c)).take(60).collect();
    let map = if map.trim().is_empty() { hots_room::team::desk::hex(&key[..4]) } else { map.trim().to_owned() };
    match card.time_utc.and_then(here) {
        Some([year, month, day, hour, minute, second]) => format!("{year:04}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02} {map}"),
        None => format!("{} {map}", hots_room::team::desk::hex(&key[..4])),
    }
}
/// Where the replays of others lie that were fetched from a team.
pub fn fetched(card: &Card, key: &Key) -> PathBuf {
    crate::places::local().join("team-replays").join(format!("{}.StormReplay", file_name(card, key)))
}
/// A replay that has come: it has to be the match it was asked as.
pub fn keep_replay(card: &Card, key: &Key, bytes: Vec<u8>) -> Result<PathBuf, String> {
    let is = hots_replay_card::card_from_bytes(bytes.clone()).ok().and_then(|card| key_of(&card));
    if is != Some(*key) {
        return Err("Файл в базе команды не тот, за который себя выдаёт".to_owned());
    }
    let path = fetched(card, key);
    write(&path, &bytes).map_err(|error| format!("Реплей не сохранён: {error}"))?;
    Ok(path)
}
/// The three files of the page «Анализ» as one.
pub fn pack_report(name: &str) -> Option<Vec<u8>> {
    let read = |path: PathBuf| std::fs::read(path).ok();
    let holo = read(run::holo_of(name)).unwrap_or_default();
    Some(pack(&hots_room::wire::write(&(read(run::report_of(name))?, read(run::picture_of(name))?, holo))))
}
pub fn keep_report(name: &str, bytes: &[u8]) -> Result<(), String> {
    const BROKEN: &str = "Разбор в базе команды повреждён или сделан другой версией программы";
    let plain = unpack(bytes, LONGEST_REPORT).ok_or(BROKEN)?;
    let (report, picture, holo): (Vec<u8>, Vec<u8>, Vec<u8>) = hots_room::wire::read(&plain).ok_or(BROKEN)?;
    let read: replay_analytics::report::Report = serde_json::from_slice(&report).map_err(|_| BROKEN)?;
    if read.version != replay_analytics::report::VERSION || serde_json::from_slice::<serde::de::IgnoredAny>(&picture).is_err() {
        return Err(BROKEN.to_owned());
    }
    let keep = |path: PathBuf, bytes: &[u8]| write(&path, bytes).map_err(|error| format!("Разбор не сохранён: {error}"));
    if !holo.is_empty() {
        keep(run::holo_of(name), &holo)?;
    }
    keep(run::picture_of(name), &picture)?;
    // the report is what the others look for: it is written last
    keep(run::report_of(name), &report)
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
