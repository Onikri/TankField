//! What was with a hero at a time of a match: asks the streams the player wrote (OUT.hsim, OUT.hsim.facts) and the replay's
//! own events. Guide: docs/handover/match-facts.md. No window; players are told by hero and place, never by name; the chat
//! (replay.message.events) is not read.
//!
//!     match-facts heroes   SOURCE
//!     match-facts at       SOURCE HERO MIN:SEC [--window SEC] [--all]
//!     match-facts timeline SOURCE HERO
//!     match-facts export   SOURCE --out DIR [--every LOOPS]
//!
//! SOURCE: a .StormReplay of build 98785 (played once, kept in .codex-local/match-facts) or an OUT.hsim with OUT.hsim.facts
//! beside it (--replay FILE when its replay cannot be told). HERO: place 1..10, or the hero's name. MIN:SEC: the game's
//! clock (-0:10 before the gates open), or L1234 for a loop.

use hots_formats::stormreplay::{EventStream, GameCommand, CommandTarget, ReplaySchema, SchemaPolicy, SelectionMask, StormReplay};
use hots_hsim::{Frame, HsimReader, UnitRecord};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------- the facts file

/// A value that counts down: told as `v` with step `s` at loop `at` (engine/hots-engine/src/play/facts.rs).
#[derive(Clone, Copy, Default)]
struct Count { value: i32, step: i32, at: u32 }
impl Count {
    fn at_loop(&self, now: u32) -> i32 {
        if self.value <= 0 { return self.value }
        (self.value as i64 - self.step as i64 * now.saturating_sub(self.at) as i64).max(0) as i32
    }
}
#[derive(Clone)]
struct Cooldown { total: i32, count: Count }
#[derive(Clone)]
struct Charge { used: i32, period: i32, restoring: u8, count: Count }
#[derive(Clone)]
struct Buff { name: u32, stacks: u16, on: u16, caster: u8, duration: i32, count: Count, since: u32 }
#[derive(Clone)]
struct Order { ability: u16, command: u8, flags: u16, target: u32, x: i32, y: i32 }
#[derive(Clone, Default)]
struct UnitFacts {
    cooldowns: BTreeMap<u32, Cooldown>,
    charges: BTreeMap<u32, Charge>,
    buffs: BTreeMap<u32, Buff>,
    orders: Vec<Order>,
    level: Option<(u16, i32)>,
}
struct Name { hash: u32, text: String }

#[derive(Default)]
struct Facts {
    abilities: Vec<String>,
    names: Vec<Name>,
    units: HashMap<u32, UnitFacts>,
}

/// One change of the facts, as the stream tells it.
enum Change { Gone, Cooldown(u32), Charge(u32), Buff(u32), BuffEnd(u32), Orders, Level }

struct FactsReader { inner: BufReader<File>, facts: Facts, now: u32, next: Option<u32> }

impl FactsReader {
    fn open(path: &Path) -> Result<Self> {
        let mut inner = BufReader::with_capacity(1 << 20, File::open(path).map_err(|e| format!("{}: {e}", path.display()))?);
        let mut magic = [0; 8];
        inner.read_exact(&mut magic)?;
        if &magic != b"HFACTS1\0" { return Err("это не файл фактов (.hsim.facts)".into()) }
        let mut reader = FactsReader { inner, facts: Facts::default(), now: 0, next: None };
        reader.next = reader.head()?;
        Ok(reader)
    }
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> { let mut b = [0; N]; self.inner.read_exact(&mut b)?; Ok(b) }
    fn u8(&mut self) -> Result<u8> { Ok(self.bytes::<1>()?[0]) }
    fn u16(&mut self) -> Result<u16> { Ok(u16::from_le_bytes(self.bytes()?)) }
    fn u32(&mut self) -> Result<u32> { Ok(u32::from_le_bytes(self.bytes()?)) }
    fn i32(&mut self) -> Result<i32> { Ok(i32::from_le_bytes(self.bytes()?)) }
    fn text(&mut self) -> Result<String> {
        let mut b = vec![0; self.u8()? as usize];
        self.inner.read_exact(&mut b)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    /// Reads up to the next LOOP record and gives its loop.
    fn head(&mut self) -> Result<Option<u32>> {
        let mut tag = [0];
        loop {
            if self.inner.read(&mut tag)? == 0 { return Ok(None) }
            match tag[0] {
                0 => return Ok(Some(self.u32()?)),
                1 => { let n = self.u16()?; for _ in 0..n { let t = self.text()?; self.facts.abilities.push(t) } }
                t => return Err(format!("неизвестная запись {t} до первого такта").into()),
            }
        }
    }
    /// The state after the next loop of the stream; `changed` hears every change. False at the end.
    fn step(&mut self, mut changed: impl FnMut(u32, u32, &Facts, Change)) -> Result<bool> {
        let Some(now) = self.next else { return Ok(false) };
        self.now = now;
        self.next = None;
        let mut tag = [0];
        loop {
            if self.inner.read(&mut tag)? == 0 { return Ok(true) }
            // a stream still being written may stop inside a record: that loop is left as far as it got
            match tag[0] {
                0 => { self.next = Some(self.u32()?); return Ok(true) }
                2 => {
                    let (kind, id) = (self.u8()?, self.u32()?);
                    let hash = self.u32()?;
                    let text = self.text()?;
                    if id as usize != self.facts.names.len() { return Err("имена не по порядку".into()) }
                    let _ = kind; // 0 a cooldown or charge link, 1 a behavior
                    self.facts.names.push(Name { hash, text });
                }
                3 => { let u = self.u32()?; changed(now, u, &self.facts, Change::Gone); self.facts.units.remove(&u); }
                4 => {
                    let (u, name, remaining, total, step) = (self.u32()?, self.u32()?, self.i32()?, self.i32()?, self.i32()?);
                    self.facts.units.entry(u).or_default().cooldowns.insert(name, Cooldown { total, count: Count { value: remaining, step, at: now } });
                    changed(now, u, &self.facts, Change::Cooldown(name));
                }
                5 => {
                    let (u, name, left, used, period, step, restoring) = (self.u32()?, self.u32()?, self.i32()?, self.i32()?, self.i32()?, self.i32()?, self.u8()?);
                    self.facts.units.entry(u).or_default().charges.insert(name, Charge { used, period, restoring, count: Count { value: left, step, at: now } });
                    changed(now, u, &self.facts, Change::Charge(name));
                }
                6 => {
                    let (u, serial, name) = (self.u32()?, self.u32()?, self.u32()?);
                    let (stacks, on, caster) = (self.u16()?, self.u16()?, self.u8()?);
                    let (duration, remaining, step) = (self.i32()?, self.i32()?, self.i32()?);
                    let buffs = &mut self.facts.units.entry(u).or_default().buffs;
                    let since = buffs.get(&serial).map_or(now, |b| b.since);
                    buffs.insert(serial, Buff { name, stacks, on, caster, duration, count: Count { value: remaining, step, at: now }, since });
                    changed(now, u, &self.facts, Change::Buff(serial));
                }
                7 => {
                    let (u, serial) = (self.u32()?, self.u32()?);
                    changed(now, u, &self.facts, Change::BuffEnd(serial));
                    if let Some(unit) = self.facts.units.get_mut(&u) { unit.buffs.remove(&serial); }
                }
                8 => {
                    let u = self.u32()?;
                    let n = self.u8()?;
                    let mut orders = Vec::new();
                    for _ in 0..n {
                        orders.push(Order { ability: self.u16()?, command: self.u8()?, flags: self.u16()?, target: self.u32()?, x: self.i32()?, y: self.i32()? });
                    }
                    self.facts.units.entry(u).or_default().orders = orders;
                    changed(now, u, &self.facts, Change::Orders);
                }
                9 => {
                    let (u, level, xp) = (self.u32()?, self.u16()?, self.i32()?);
                    self.facts.units.entry(u).or_default().level = Some((level, xp));
                    changed(now, u, &self.facts, Change::Level);
                }
                t => return Err(format!("неизвестная запись {t} на такте {now}").into()),
            }
        }
    }
}

// ---------------------------------------------------------------- the replay

/// The tracker's unit index and recycle number (packed index << 18 | recycle) as the engine's tag (index << 22 | recycle), as in
/// the .hsim records. The tags of the game events (targets, selections) are the engine's already.
fn engine_tag(tag: u32) -> u32 { (tag >> 18) << 22 | (tag & 0x3ffff) }

fn blob(value: &Value) -> String {
    String::from_utf8_lossy(&value.as_array().into_iter().flatten().filter_map(|b| b.as_u64().map(|b| b as u8)).collect::<Vec<_>>()).into_owned()
}

struct Event { game_loop: u32, kind: String, user: Option<u32>, payload: Value }

/// A tracker stat event: its name and its data as (key, value) pairs; a key can come more than once.
struct Stat { name: String, ints: Vec<(String, i64)>, texts: Vec<(String, String)>, fixed: Vec<(String, i64)> }
impl Stat {
    fn of(payload: &Value) -> Stat {
        let pairs = |key: &str| payload[key].as_array().cloned().unwrap_or_default();
        let numbers = |key: &str| pairs(key).iter().map(|p| (blob(&p["m_key"]), p["m_value"].as_i64().unwrap_or(0))).collect();
        Stat {
            name: blob(&payload["m_eventName"]),
            ints: numbers("m_intData"),
            texts: pairs("m_stringData").iter().map(|p| (blob(&p["m_key"]), blob(&p["m_value"]))).collect(),
            fixed: numbers("m_fixedData"),
        }
    }
    fn int(&self, key: &str) -> Option<i64> { self.ints.iter().find(|p| p.0 == key).map(|p| p.1) }
    fn text(&self, key: &str) -> Option<&str> { self.texts.iter().find(|p| p.0 == key).map(|p| p.1.as_str()) }
    fn fixed(&self, key: &str) -> Option<i64> { self.fixed.iter().find(|p| p.0 == key).map(|p| p.1) }
    fn json(&self) -> Value {
        let mut out = Map::new();
        out.insert("event".into(), json!(self.name));
        for (k, v) in &self.texts { out.insert(k.clone(), json!(v)); }
        for (list, scale) in [(&self.ints, 1.0), (&self.fixed, 4096.0)] {
            for (k, v) in list {
                let value = if scale == 1.0 { json!(v) } else { json!(*v as f64 / scale) };
                match out.get_mut(k) {
                    None => { out.insert(k.clone(), value); }
                    Some(Value::Array(a)) => a.push(value),
                    Some(one) => *one = json!([one.clone(), value]),
                }
            }
        }
        Value::Object(out)
    }
}

#[derive(Clone)]
struct Hero { place: u32, team: u32, name: String, unit_type: String, tags: Vec<u32> }
impl Hero {
    fn label(&self) -> String { format!("{} (место {}, команда {})", self.name, self.place, self.team + 1) }
    fn plain(&self) -> &str { self.unit_type.strip_prefix("Hero").unwrap_or(&self.unit_type) }
}

struct Match {
    heroes: Vec<Hero>,
    tracker: Vec<Event>,
    game: Vec<Event>,
    /// engine tag -> unit type name, from the tracker (births and type changes), with the loop it holds from
    types: HashMap<u32, Vec<(u32, String)>>,
    users: HashMap<u32, u32>,
    gates: u32,
}

impl Match {
    fn read(replay: &Path, schema: &ReplaySchema) -> Result<Match> {
        let opened = StormReplay::open(replay, schema, SchemaPolicy::CompatibilityProbe).map_err(|e| e.to_string())?;
        let players = opened.details["m_playerList"].as_array().cloned().unwrap_or_default();
        let mut out = Match { heroes: Vec::new(), tracker: Vec::new(), game: Vec::new(), types: HashMap::new(), users: HashMap::new(), gates: 0 };
        for (stream, list) in [(EventStream::Tracker, 0), (EventStream::Game, 1)] {
            for event in opened.events(schema, stream).map_err(|e| e.to_string())? {
                let event = event.map_err(|e| e.to_string())?;
                let kind = event.name.rsplit('.').next().unwrap_or(event.name).to_owned();
                let e = Event { game_loop: event.game_loop, kind, user: event.user_id, payload: event.payload };
                if list == 0 { out.tracker.push(e) } else { out.game.push(e) }
            }
        }
        let mut born: HashMap<u32, Vec<(u32, String)>> = HashMap::new(); // place -> hero units
        for e in &out.tracker {
            let p = &e.payload;
            let tag = engine_tag((p["m_unitTagIndex"].as_u64().unwrap_or(0) << 18 | p["m_unitTagRecycle"].as_u64().unwrap_or(0)) as u32);
            match e.kind.as_str() {
                "SUnitBornEvent" | "SUnitInitEvent" | "SUnitTypeChangeEvent" => {
                    let name = blob(&p["m_unitTypeName"]);
                    let place = p["m_controlPlayerId"].as_u64().unwrap_or(0) as u32;
                    if e.kind == "SUnitBornEvent" && name.starts_with("Hero") && (1..=10).contains(&place) {
                        born.entry(place).or_default().push((tag, name.clone()));
                    }
                    out.types.entry(tag).or_default().push((e.game_loop, name));
                }
                "SPlayerSetupEvent" => {
                    if let (Some(user), Some(place)) = (p["m_userId"].as_u64(), p["m_playerId"].as_u64()) { out.users.insert(user as u32, place as u32); }
                }
                "SStatGameEvent" if blob(&p["m_eventName"]) == "GatesOpen" => out.gates = e.game_loop,
                _ => {}
            }
        }
        for (place, player) in (1u32..).zip(&players) {
            let Some(units) = born.get(&place) else { continue };
            let first = units[0].1.clone();
            out.heroes.push(Hero {
                place,
                team: player["m_teamId"].as_u64().unwrap_or(0) as u32,
                name: blob(&player["m_hero"]),
                // the units born of the hero's own type: the hero itself and what the game gives it again
                tags: units.iter().filter(|u| u.1 == first).map(|u| u.0).collect(),
                unit_type: first,
            });
        }
        Ok(out)
    }

    fn clock(&self, game_loop: u32) -> String {
        let s = (game_loop as i64 - self.gates as i64).div_euclid(16);
        format!("{}{}:{:02}", if s < 0 { "-" } else { "" }, s.abs() / 60, s.abs() % 60)
    }
    fn loop_of(&self, time: &str) -> Result<u32> {
        if let Some(l) = time.strip_prefix('L').or_else(|| time.strip_prefix('l')) { return Ok(l.parse()?) }
        let (sign, rest) = time.strip_prefix('-').map_or((1, time), |r| (-1, r));
        let (m, s) = rest.split_once(':').ok_or("время: МИН:СЕК или L<такт>")?;
        let seconds = sign * (m.parse::<i64>()? * 60 + s.parse::<i64>()?);
        Ok((self.gates as i64 + seconds * 16).max(1) as u32)
    }
    fn hero(&self, wanted: &str) -> Result<&Hero> {
        if let Ok(place) = wanted.parse::<u32>() {
            return self.heroes.iter().find(|h| h.place == place).ok_or_else(|| format!("нет героя на месте {place}").into());
        }
        let w = wanted.to_lowercase();
        let mut found: Vec<&Hero> = self.heroes.iter().filter(|h| h.name.to_lowercase() == w || h.plain().to_lowercase() == w).collect();
        if found.is_empty() { found = self.heroes.iter().filter(|h| h.name.to_lowercase().starts_with(&w) || h.plain().to_lowercase().starts_with(&w)).collect() }
        match found.as_slice() {
            [one] => Ok(one),
            [] => Err(format!("нет героя «{wanted}»; есть: {}", self.heroes.iter().map(|h| format!("{} {}/{}", h.place, h.name, h.plain())).collect::<Vec<_>>().join(", ")).into()),
            _ => Err(format!("«{wanted}» подходит нескольким, назовите место: {}", found.iter().map(|h| h.label()).collect::<Vec<_>>().join(", ")).into()),
        }
    }
    fn hero_of_place(&self, place: i64) -> Option<&Hero> { self.heroes.iter().find(|h| h.place as i64 == place) }
    fn who(&self, place: i64) -> String {
        match self.hero_of_place(place) {
            Some(h) => h.label(),
            None if place == 11 => "строения и миньоны команды 1".into(),
            None if place == 12 => "строения и миньоны команды 2".into(),
            None => "нейтральные".into(),
        }
    }
}

// ---------------------------------------------------------------- the sources

struct Source { hsim: PathBuf, game: Match, types: HashMap<u32, String> }

fn repository() -> Result<PathBuf> {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    for start in starts.into_iter().flatten() {
        for folder in start.ancestors() {
            if folder.join(".codex-local/port/boot_image.bin").exists() || folder.join(".codex-local/reports/replay-m0").exists() { return Ok(folder.to_path_buf()) }
        }
    }
    Err("не найдена папка репозитория (.codex-local)".into())
}

fn find_replay(name: &str) -> Option<PathBuf> {
    let root = Path::new(&std::env::var_os("USERPROFILE")?).join("Documents/Heroes of the Storm/Accounts");
    let mut folders = vec![root];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() { folders.push(path) } else if path.file_name().is_some_and(|f| f == name) { return Some(path) }
        }
    }
    None
}

/// Plays a replay once; the streams stay in .codex-local/match-facts.
fn played(repository: &Path, replay: &Path) -> Result<PathBuf> {
    let folder = repository.join(".codex-local/match-facts");
    std::fs::create_dir_all(&folder)?;
    let name = replay.file_stem().ok_or("у реплея нет имени")?.to_string_lossy().into_owned();
    let out = folder.join(format!("{name}.hsim"));
    let done = folder.join(format!("{name}.done"));
    if done.exists() && out.exists() { return Ok(out) }
    let player = std::env::var_os("MATCH_FACTS_PLAYER").map_or_else(|| repository.join(".codex-local/port/play.exe"), PathBuf::from);
    eprintln!("проигрываю реплей (несколько минут, один раз) ...");
    let run = std::process::Command::new(&player)
        .arg(repository.join(".codex-local/port/boot_image")).arg(&out).arg("--open").arg(std::path::absolute(replay)?)
        .current_dir(repository)
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .output().map_err(|e| format!("плеер {}: {e}", player.display()))?;
    let _ = std::fs::remove_file(folder.join(format!("{name}.hsim.show")));
    if !run.status.success() {
        let text = String::from_utf8_lossy(&run.stderr);
        return Err(format!("плеер остановился: {}", text.lines().take(3).collect::<Vec<_>>().join(" | ")).into());
    }
    if !folder.join(format!("{name}.hsim.facts")).exists() { return Err("плеер собран без записи фактов: пересоберите play.exe".into()) }
    std::fs::write(done, b"")?;
    Ok(out)
}

fn source(path: &Path, replay: Option<&Path>) -> Result<Source> {
    let repository = repository()?;
    let schema: ReplaySchema = serde_json::from_slice(&std::fs::read(repository.join(".codex-local/reports/replay-m0/protocol94083.json"))?)?;
    let is_replay = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("stormreplay"));
    let (hsim, replay) = if is_replay {
        (played(&repository, path)?, path.to_path_buf())
    } else {
        let replay = match replay {
            Some(r) => r.to_path_buf(),
            None => {
                let name = std::fs::read(format!("{}.units.json", path.display())).ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .and_then(|v| v["replay"].as_str().map(str::to_owned))
                    .or_else(|| path.file_stem().map(|s| format!("{}.StormReplay", s.to_string_lossy())))
                    .ok_or("реплей этого потока неизвестен: добавьте --replay ФАЙЛ")?;
                find_replay(&name).ok_or("реплей этого потока не найден: добавьте --replay ФАЙЛ")?
            }
        };
        (path.to_path_buf(), replay)
    };
    let types = std::fs::read(format!("{}.types.json", hsim.display())).ok()
        .and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok())
        .map(|m| m.into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect())
        .unwrap_or_default();
    Ok(Source { game: Match::read(&replay, &schema)?, hsim, types })
}

impl Source {
    fn frames(&self) -> Result<HsimReader<File>> { Ok(HsimReader::open(&self.hsim).map_err(|e| format!("{}: {e}", self.hsim.display()))?) }
    fn facts(&self) -> Result<FactsReader> { FactsReader::open(&PathBuf::from(format!("{}.facts", self.hsim.display()))) }
    fn type_name(&self, record: &UnitRecord) -> &str { self.types.get(&record.type_id).map_or("?", String::as_str) }
    /// A unit by its tag: the hero's name, else the type's.
    fn unit_name(&self, tag: u32, records: &[UnitRecord]) -> String {
        if let Some(h) = self.game.heroes.iter().find(|h| h.tags.contains(&tag)) { return h.label() }
        records.iter().find(|r| r.tag == tag).map(|r| self.type_name(r).to_owned())
            .or_else(|| self.game.types.get(&tag).and_then(|t| t.last()).map(|t| t.1.clone()))
            .unwrap_or_else(|| format!("юнит {tag:08x}"))
    }
}

fn cell(v: i32) -> f64 { v as f64 / 4096.0 }
fn distance(a: &UnitRecord, b: &UnitRecord) -> f64 { ((cell(a.x) - cell(b.x)).powi(2) + (cell(a.y) - cell(b.y)).powi(2)).sqrt() }
/// Seconds of a `CGameTime` value (loops << 12, 16 loops a second).
fn seconds(v: i32) -> f64 { v as f64 / 65536.0 }
/// `now/max` of a vital; the records have the maximum and what is missing (energy: what is there).
fn life(r: &UnitRecord) -> (f64, f64) { (if dead(r) { 0.0 } else { cell(r.life_max - r.life_damage).max(0.0) }, cell(r.life_max)) }
/// The engine's own test of a dead or dying unit: (unit +0x39 & 6) != 0. A dead hero keeps its record, its damage is put back to 0.
fn dead(r: &UnitRecord) -> bool { r.flags & 0x0600 != 0 }
/// The hero's unit in a frame: a living one of its own, else any of them.
fn hero_record<'a>(hero: &Hero, records: &'a [UnitRecord]) -> Option<&'a UnitRecord> {
    let own = || records.iter().filter(|r| hero.tags.contains(&r.tag));
    own().find(|r| !dead(r)).or_else(|| own().next())
}
fn short(name: &str) -> &str { name.strip_prefix("Abil/").unwrap_or(name) }

fn ability(facts: &Facts, id: u16, command: u8) -> String {
    let name = facts.abilities.get(id as usize).map_or("", String::as_str);
    let name = if name.is_empty() { format!("способность {id}") } else { name.to_owned() };
    if command == 0 { name } else { format!("{name}[{command}]") }
}

fn order_text(source: &Source, facts: &Facts, o: &Order, records: &[UnitRecord]) -> String {
    let what = ability(facts, o.ability, o.command);
    if o.flags & 0x20 != 0 {
        let now = records.iter().find(|r| r.tag == o.target);
        let at = now.map_or((cell(o.x), cell(o.y)), |r| (cell(r.x), cell(r.y)));
        format!("{what} → {} ({:.1}, {:.1})", source.unit_name(o.target, records), at.0, at.1)
    } else if o.flags & 0x10 != 0 {
        format!("{what} → точка ({:.1}, {:.1})", cell(o.x), cell(o.y))
    } else {
        what
    }
}

/// What a player did, for people: None for what says nothing (camera moves and the like).
fn input_text(source: &Source, facts: &Facts, e: &Event, records: &[UnitRecord], last: &mut String) -> Option<String> {
    let point = |x: i32, y: i32| format!("({:.1}, {:.1})", cell(x), cell(y));
    let target = |t: &CommandTarget| match t {
        CommandTarget::None => String::new(),
        CommandTarget::TargetPoint(p) => format!(" → точка {}", point(p.x, p.y)),
        CommandTarget::TargetUnit(u) => format!(" → {} {}", source.unit_name(u.tag, records), point(u.snapshot_point.x, u.snapshot_point.y)),
        CommandTarget::Data(d) => format!(" (данные {d})"),
    };
    let event = hots_event(e)?;
    Some(match event {
        GameCommand::Order(c) => {
            *last = match &c.ability { Some(a) => ability(facts, a.link, a.index), None => "правый клик".into() };
            format!("приказ {last}{}", target(&c.target))
        }
        GameCommand::UpdateTargetPoint { point: p, .. } => format!("{last}: новая точка {}", point(p.x, p.y)),
        GameCommand::UpdateTargetUnit { unit, .. } => format!("{last}: новая цель {}", source.unit_name(unit.tag, records)),
        // control group 10 is the current selection
        GameCommand::Selection { control_group: 10, delta } if !delta.units.is_empty() => {
            let units: Vec<String> = delta.units.iter().take(4).map(|t| source.unit_name(*t, records)).collect();
            let how = if matches!(delta.removed, SelectionMask::None) { "добавил к выбору" } else { "выбрал" };
            format!("{how}: {}{}", units.join(", "), if delta.units.len() > 4 { format!(" и ещё {}", delta.units.len() - 4) } else { String::new() })
        }
        _ => return None,
    })
}

/// The replay's game event as a command; pings and talents have no variant and are told by `timeline`.
fn hots_event(e: &Event) -> Option<GameCommand> {
    if !matches!(e.kind.as_str(), "SCmdEvent" | "SCmdUpdateTargetPointEvent" | "SCmdUpdateTargetUnitEvent" | "SCommandManagerStateEvent" | "SSelectionDeltaEvent" | "SControlGroupUpdateEvent" | "SHeroTalentTreeSelectedEvent") {
        return None;
    }
    let mut object = e.payload.as_object().cloned().unwrap_or_default();
    object.insert("event".to_owned(), e.kind.clone().into());
    serde_json::from_value(Value::Object(object)).ok()
}

// ---------------------------------------------------------------- heroes

fn heroes(source: &Source) -> Result<()> {
    let m = &source.game;
    let mut end = 0;
    let mut reader = source.frames()?;
    while let Some(f) = reader.next_frame().map_err(|e| e.to_string())? { end = f.loop_index() }
    println!("такты 1..{end}, ворота открылись на такте {} (конец матча {})", m.gates, m.clock(end));
    for h in &m.heroes { println!("  место {:2}  команда {}  {} / {}", h.place, h.team + 1, h.name, h.plain()) }
    Ok(())
}

// ---------------------------------------------------------------- at

/// Reads both streams up to loop `at`: the frame of that loop (or the last before it) and the facts after it.
fn state_at(source: &Source, at: u32) -> Result<(Frame, FactsReader)> {
    let mut reader = source.frames()?;
    let mut frame = None;
    while let Some(f) = reader.next_frame().map_err(|e| e.to_string())? {
        let now = f.loop_index();
        if now > at { break }
        frame = Some(f);
        if now == at { break }
    }
    let frame = frame.ok_or("в потоке нет такого такта")?;
    let mut facts = source.facts()?;
    while facts.next.is_some_and(|l| l <= frame.loop_index()) { facts.step(|_, _, _, _| {})?; }
    facts.now = frame.loop_index();
    Ok((frame, facts))
}

fn at(source: &Source, wanted: &str, time: &str, window: f64, all: bool) -> Result<()> {
    let m = &source.game;
    let hero = m.hero(wanted)?;
    let asked = m.loop_of(time)?;
    let (frame, reader) = state_at(source, asked)?;
    let (now, facts) = (frame.loop_index(), &reader.facts);
    let records = frame.records().map_err(|e| e.to_string())?;
    println!("{} в {} (такт {now}{})", hero.label(), m.clock(now), if now < asked { ": поток кончился раньше" } else { "" });
    let own: Vec<&UnitRecord> = records.iter().filter(|r| hero.tags.contains(&r.tag)).collect();
    if own.is_empty() { println!("  юнита героя в этот такт нет"); }
    for r in &own {
        let (hp, max) = life(r);
        let kind = source.type_name(r);
        let kind = if own.len() > 1 || kind != hero.unit_type { format!(" [{kind}]") } else { String::new() };
        let moving = if r.vx != 0 || r.vy != 0 { format!(", идёт со скоростью {:.2} кл/с", (cell(r.vx).powi(2) + cell(r.vy).powi(2)).sqrt() * 16.0) } else { ", стоит".into() };
        println!("  место ({:.2}, {:.2}), высота {:.2}{moving}{kind}", cell(r.x), cell(r.y), cell(r.z));
        let shield = if r.shield_max > 0 { format!(", щит {:.0}/{:.0}", cell(r.shield_max - r.shield_damage).max(0.0), cell(r.shield_max)) } else { String::new() };
        let mana = if r.energy_max > 0 { format!(", мана {:.0}/{:.0}", cell(r.energy), cell(r.energy_max)) } else { String::new() };
        println!("  здоровье {hp:.0}/{max:.0}{shield}{mana}{}", if dead(r) { " — МЁРТВ" } else { "" });
        let Some(unit) = facts.units.get(&r.tag) else { continue };
        if let Some((level, xp)) = unit.level { println!("  уровень {level}, опыт команды {:.0}", cell(xp)) }
        let cooling: Vec<String> = unit.cooldowns.iter().filter_map(|(n, c)| {
            let left = c.count.at_loop(now);
            (left > 0).then(|| format!("{} {:.1}/{:.1} с", short(&facts.names[*n as usize].text), seconds(left), seconds(c.total)))
        }).collect();
        println!("  откаты: {}", if cooling.is_empty() { "всё готово".into() } else { cooling.join("; ") });
        let charges: Vec<String> = unit.charges.iter().map(|(n, c)| {
            let left = c.count.at_loop(now);
            let back = if c.used > 0 && left > 0 { format!(", следующий через {:.1} с", seconds(left)) } else { String::new() };
            format!("{}: потрачено {}{back}", short(&facts.names[*n as usize].text), cell(c.used))
        }).collect();
        if !charges.is_empty() { println!("  заряды: {}", charges.join("; ")) }
        let mut shown = Vec::new();
        let mut hidden = 0;
        for b in unit.buffs.values() {
            // without --all: what has an end or more than one stack; the rest are the hero's standing behaviors
            if !(all || b.duration > 0 || b.stacks > 1) { hidden += 1; continue }
            let mut text = facts.names[b.name as usize].text.clone();
            if b.stacks > 1 { text += &format!(" x{}", b.stacks) }
            if b.duration > 0 { text += &format!(" {:.1}/{:.1} с", seconds(b.count.at_loop(now)), seconds(b.duration)) }
            if b.on == 0 { text += " (выключен)" }
            if b.caster as u32 != hero.place { text += &format!(" от: {}", m.who(b.caster as i64)) }
            shown.push(text);
        }
        println!("  баффы: {}{}", if shown.is_empty() { "временных нет".into() } else { shown.join("; ") }, if hidden > 0 { format!(" (+{hidden} постоянных, --all)") } else { String::new() });
        let orders: Vec<String> = unit.orders.iter().map(|o| order_text(source, facts, o, &records)).collect();
        println!("  приказы: {}", if orders.is_empty() { "нет (стоит без приказа)".into() } else { orders.join("  затем  ") });
    }
    let talents: Vec<String> = m.tracker.iter().filter(|e| e.kind == "SStatGameEvent" && e.game_loop <= now).filter_map(|e| {
        let s = Stat::of(&e.payload);
        (s.name == "TalentChosen" && s.int("PlayerID") == Some(hero.place as i64)).then(|| s.text("PurchaseName").unwrap_or("?").to_owned())
    }).collect();
    println!("  таланты: {}", if talents.is_empty() { "ещё нет".into() } else { talents.join(", ") });
    // the camera the player looked through
    let user = m.users.iter().find(|(_, p)| **p == hero.place).map(|(u, _)| *u);
    let camera = m.game.iter().filter(|e| e.kind == "SCameraUpdateEvent" && e.user == user && e.game_loop <= now && !e.payload["m_target"].is_null()).next_back();
    if let Some(c) = camera {
        // 16-bit fixed point with 8 bits of fraction (0x6bf800)
        let (x, y) = (c.payload["m_target"]["x"].as_u64().unwrap_or(0) as f64 / 256.0, c.payload["m_target"]["y"].as_u64().unwrap_or(0) as f64 / 256.0);
        println!("  камера игрока смотрела на ({x:.1}, {y:.1})");
    }
    // the others
    if let Some(me) = hero_record(hero, &records) {
        for (title, same) in [("союзники", true), ("враги", false)] {
            let mut list: Vec<(f64, String)> = m.heroes.iter().filter(|h| h.place != hero.place && (h.team == hero.team) == same).filter_map(|h| {
                let r = hero_record(h, &records)?;
                let (hp, max) = life(r);
                let d = distance(me, r);
                Some((d, format!("{} {d:.1} кл, {}", h.name, if dead(r) { "мёртв".into() } else { format!("{hp:.0}/{max:.0}") })))
            }).collect();
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("  {title}: {}", list.into_iter().map(|x| x.1).collect::<Vec<_>>().join("; "));
        }
        // other living units near by: what of the other team and the neutrals stands within 10 cells
        let mut near: BTreeMap<(bool, &str), (u32, f64)> = BTreeMap::new();
        for r in &records {
            let place = r.player as u32;
            if m.heroes.iter().any(|h| h.tags.contains(&r.tag)) || r.life_max == 0 || dead(r) { continue }
            let team = match place { 11 => Some(0), 12 => Some(1), _ => m.heroes.iter().find(|h| h.place == place).map(|h| h.team) };
            if team == Some(hero.team) { continue }
            let d = distance(me, r);
            if d > 10.0 { continue }
            let e = near.entry((team.is_none(), source.type_name(r))).or_insert((0, d));
            e.0 += 1;
            e.1 = e.1.min(d);
        }
        if !near.is_empty() {
            println!("  рядом (10 кл): {}", near.iter().map(|((neutral, kind), (n, d))| format!("{kind}{} x{n} ({d:.1})", if *neutral { " нейтр." } else { "" })).collect::<Vec<_>>().join(", "));
        }
    }
    // inputs
    let w = (window * 16.0) as u32;
    println!("  нажатия за {window:.0} с до и после:");
    let mut last = "правый клик".to_owned();
    let mut lines: Vec<(u32, String, u32)> = Vec::new();
    for e in m.game.iter().filter(|e| e.user == user && user.is_some()) {
        if e.game_loop > now + w { break }
        let inside = e.game_loop + w >= now;
        let text = if e.kind == "STriggerPingEvent" { Some("сигнал на карте".to_owned()) } else if e.kind == "SHeroTalentTreeSelectedEvent" { Some("выбрал талант".to_owned()) } else { input_text(source, facts, e, &records, &mut last) };
        if let (true, Some(text)) = (inside, text) {
            // the same command again and again (a held right button) on one line
            let head = |t: &str| t.split(" → ").next().unwrap_or("").split(": ").next().unwrap_or("").to_owned();
            match lines.last_mut() { Some(l) if head(&l.1) == head(&text) && e.game_loop - l.0 <= 16 => { l.1 = text; l.2 += 1 } _ => lines.push((e.game_loop, text, 1)) }
        }
    }
    if lines.is_empty() { println!("    ничего") }
    for (l, text, n) in lines {
        let offset = (l as f64 - now as f64) / 16.0;
        println!("    {offset:+6.2} с  {text}{}", if n > 1 { format!(" (x{n})") } else { String::new() });
    }
    Ok(())
}

// ---------------------------------------------------------------- timeline

fn timeline(source: &Source, wanted: &str) -> Result<()> {
    let m = &source.game;
    let hero = m.hero(wanted)?;
    let me = hero.place as i64;
    // where the hero was at the loops of the camps: from the stream
    let camps: Vec<u32> = m.tracker.iter().filter(|e| e.kind == "SStatGameEvent" && Stat::of(&e.payload).name == "JungleCampCapture").map(|e| e.game_loop).collect();
    let mut places: HashMap<u32, (f64, f64)> = HashMap::new();
    if !camps.is_empty() {
        let mut reader = source.frames()?;
        while let Some(f) = reader.next_frame().map_err(|e| e.to_string())? {
            if camps.contains(&f.loop_index()) {
                let records = f.records().map_err(|e| e.to_string())?;
                if let Some(r) = hero_record(hero, &records).filter(|r| !dead(r)) { places.insert(f.loop_index(), (cell(r.x), cell(r.y))); }
            }
        }
    }
    println!("{}: события матча", hero.label());
    let (mut kills, mut deaths, mut globes) = (0, 0, 0);
    for e in m.tracker.iter().filter(|e| e.kind == "SStatGameEvent") {
        let s = Stat::of(&e.payload);
        let player = s.int("PlayerID");
        let text = match s.name.as_str() {
            "PlayerDeath" => {
                let killers: Vec<i64> = s.ints.iter().filter(|p| p.0 == "KillingPlayer").map(|p| p.1).collect();
                let at = format!("({:.1}, {:.1})", s.fixed("PositionX").unwrap_or(0) as f64 / 4096.0, s.fixed("PositionY").unwrap_or(0) as f64 / 4096.0);
                if player == Some(me) {
                    deaths += 1;
                    Some(format!("СМЕРТЬ в {at}; убили: {}", killers.iter().map(|k| m.who(*k)).collect::<Vec<_>>().join(", ")))
                } else if killers.contains(&me) {
                    kills += 1;
                    Some(format!("участие в убийстве: {} в {at} (участников {})", player.map_or("?".into(), |p| m.who(p)), killers.len()))
                } else { None }
            }
            "JungleCampCapture" => {
                // the camp's team is a fixed-point 1 or 2
                let team = s.fixed("TeamID").map(|t| t >> 12).unwrap_or(0);
                let near = places.get(&e.game_loop).map_or("мёртв".to_owned(), |p| format!("герой в ({:.1}, {:.1})", p.0, p.1));
                let camp = s.text("CampType").unwrap_or("?");
                Some(format!("лагерь «{camp}» (№{}) взят командой {team}{}; {near}", s.int("CampID").unwrap_or(0), if team == hero.team as i64 + 1 { " (своей)" } else { "" }))
            }
            "TalentChosen" if player == Some(me) => Some(format!("талант {}", s.text("PurchaseName").unwrap_or("?"))),
            "LevelUp" if player == Some(me) => Some(format!("уровень {}", s.int("Level").unwrap_or(0))),
            "RegenGlobePickedUp" if player == Some(me) => { globes += 1; None }
            "TownStructureDeath" => Some(format!("разрушено строение №{} (убил: {})", s.int("TownID").unwrap_or(0), s.int("KillingPlayer").map_or("?".into(), |p| m.who(p)))),
            _ => None,
        };
        if let Some(text) = text { println!("  {:>6}  такт {:5}  {text}", m.clock(e.game_loop), e.game_loop) }
    }
    println!("итого: участий в убийствах {kills}, смертей {deaths}, сфер здоровья подобрано {globes}");
    Ok(())
}

// ---------------------------------------------------------------- export

fn export(source: &Source, out: &Path, every: u32) -> Result<()> {
    let m = &source.game;
    std::fs::create_dir_all(out)?;
    let create = |name: &str| -> Result<BufWriter<File>> { Ok(BufWriter::with_capacity(1 << 20, File::create(out.join(name))?)) };
    let mut matchfile = create("match.json")?;
    writeln!(matchfile, "{}", json!({
        "gates_loop": m.gates, "loops_per_second": 16,
        "heroes": m.heroes.iter().map(|h| json!({"place": h.place, "team": h.team + 1, "hero": h.name, "type": h.unit_type, "tags": h.tags})).collect::<Vec<_>>(),
    }))?;
    // events of the replay: the tracker's (stat events spelled out) and the players' commands
    let mut events = create("events.jsonl")?;
    for e in &m.tracker {
        let mut row = if e.kind == "SStatGameEvent" { Stat::of(&e.payload).json() } else {
            let mut p = e.payload.as_object().cloned().unwrap_or_default();
            for key in ["m_unitTypeName", "m_creatorAbilityName", "m_upgradeTypeName"] {
                if let Some(v) = p.get_mut(key) { if v.is_array() { *v = json!(blob(v)) } }
            }
            if let (Some(i), Some(r)) = (p.get("m_unitTagIndex").and_then(Value::as_u64), p.get("m_unitTagRecycle").and_then(Value::as_u64)) {
                p.insert("tag".into(), json!(engine_tag((i << 18 | r) as u32)));
            }
            p.insert("event".into(), json!(e.kind));
            Value::Object(p)
        };
        row["loop"] = json!(e.game_loop);
        row["stream"] = json!("tracker");
        writeln!(events, "{row}")?;
    }
    let abilities = source.facts()?.facts.abilities;
    for e in &m.game {
        if !matches!(e.kind.as_str(), "SCmdEvent" | "SCmdUpdateTargetPointEvent" | "SCmdUpdateTargetUnitEvent" | "SCommandManagerStateEvent" | "SSelectionDeltaEvent" | "SControlGroupUpdateEvent" | "SCameraUpdateEvent" | "STriggerKeyPressedEvent" | "STriggerPingEvent" | "SHeroTalentTreeSelectedEvent") { continue }
        // observers have no place
        let Some(place) = e.user.and_then(|u| m.users.get(&u)) else { continue };
        let mut row = e.payload.clone();
        if !row.is_object() { row = json!({}) }
        if let Some(link) = row["m_abil"]["m_abilLink"].as_u64() { row["ability"] = json!(abilities.get(link as usize)); }
        row["event"] = json!(e.kind);
        row["loop"] = json!(e.game_loop);
        row["place"] = json!(place);
        row["stream"] = json!("game");
        writeln!(events, "{row}")?;
    }
    // the heroes every `every` loops
    let mut csv = create("heroes.csv")?;
    writeln!(csv, "loop,clock,place,hero,tag,type,x,y,z,hp,hp_max,shield,shield_max,mana,mana_max,dead,level,team_xp,order,order_target,order_x,order_y,cooldowns,buffs")?;
    // every change of what the units kept to themselves
    let mut changes = create("facts.jsonl")?;
    let mut facts = source.facts()?;
    let mut reader = source.frames()?;
    let mut wrong = None;
    while let Some(frame) = reader.next_frame().map_err(|e| e.to_string())? {
        let now = frame.loop_index();
        while facts.next.is_some_and(|l| l <= now) {
            facts.step(|at, tag, f, change| {
                let Some(unit) = f.units.get(&tag) else { return };
                let name = |n: u32| f.names[n as usize].text.as_str();
                let mut row = match change {
                    Change::Gone => json!({"kind": "gone"}),
                    Change::Cooldown(n) => { let c = &unit.cooldowns[&n]; json!({"kind": "cooldown", "name": name(n), "key": f.names[n as usize].hash, "remaining": c.count.value, "total": c.total, "step": c.count.step}) }
                    Change::Charge(n) => { let c = &unit.charges[&n]; json!({"kind": "charge", "name": name(n), "key": f.names[n as usize].hash, "left": c.count.value, "used": c.used, "period": c.period, "restoring": c.restoring, "step": c.count.step}) }
                    Change::Buff(s) => { let b = &unit.buffs[&s]; json!({"kind": "buff", "serial": s, "name": name(b.name), "stacks": b.stacks, "on": b.on, "caster": b.caster, "duration": b.duration, "remaining": b.count.value, "step": b.count.step}) }
                    Change::BuffEnd(s) => json!({"kind": "buff_end", "serial": s, "name": unit.buffs.get(&s).map(|b| name(b.name))}),
                    Change::Orders => json!({"kind": "orders", "orders": unit.orders.iter().map(|o| json!({"ability": ability(f, o.ability, o.command), "flags": o.flags, "target": o.target, "x": cell(o.x), "y": cell(o.y)})).collect::<Vec<_>>()}),
                    Change::Level => { let (l, xp) = unit.level.unwrap_or_default(); json!({"kind": "level", "level": l, "xp": cell(xp)}) }
                };
                row["loop"] = json!(at);
                row["tag"] = json!(tag);
                if let Err(e) = writeln!(changes, "{row}") { wrong = Some(e) }
            })?;
        }
        if now % every != 0 { continue }
        let records = frame.records().map_err(|e| e.to_string())?;
        for h in &m.heroes {
            let Some(r) = hero_record(h, &records) else { continue };
            let unit = facts.facts.units.get(&r.tag);
            let (hp, max) = life(r);
            let (level, xp) = unit.and_then(|u| u.level).unwrap_or_default();
            let order = unit.and_then(|u| u.orders.first());
            let cooldowns = unit.map_or_else(String::new, |u| u.cooldowns.iter().filter(|(_, c)| c.count.at_loop(now) > 0)
                .map(|(n, c)| format!("{}={:.2}", short(&facts.facts.names[*n as usize].text), seconds(c.count.at_loop(now)))).collect::<Vec<_>>().join(";"));
            let buffs = unit.map_or_else(String::new, |u| u.buffs.values().filter(|b| b.duration > 0 || b.stacks > 1)
                .map(|b| format!("{}x{}", facts.facts.names[b.name as usize].text, b.stacks)).collect::<Vec<_>>().join(";"));
            writeln!(csv, "{now},{},{},\"{}\",{},{},{:.3},{:.3},{:.3},{hp:.1},{max:.1},{:.1},{:.1},{:.1},{:.1},{},{level},{:.0},{},{},{},{},\"{cooldowns}\",\"{buffs}\"",
                m.clock(now), h.place, h.name, r.tag, source.type_name(r), cell(r.x), cell(r.y), cell(r.z),
                cell(r.shield_max - r.shield_damage).max(0.0), cell(r.shield_max), cell(r.energy), cell(r.energy_max), dead(r) as u8, cell(xp),
                order.map_or_else(String::new, |o| ability(&facts.facts, o.ability, o.command)),
                order.filter(|o| o.target != 0).map_or_else(String::new, |o| o.target.to_string()),
                order.filter(|o| o.flags & 0x30 != 0).map_or_else(String::new, |o| format!("{:.2}", cell(o.x))),
                order.filter(|o| o.flags & 0x30 != 0).map_or_else(String::new, |o| format!("{:.2}", cell(o.y))))?;
        }
    }
    if let Some(e) = wrong { return Err(e.into()) }
    println!("записано в {}: match.json, events.jsonl, heroes.csv (каждые {every} тактов), facts.jsonl", out.display());
    Ok(())
}

// ---------------------------------------------------------------- main

fn run() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str| -> Option<String> {
        let k = args.iter().position(|a| a == name)?;
        if k + 1 >= args.len() { return None }
        let v = args.remove(k + 1);
        args.remove(k);
        Some(v)
    };
    let replay = option("--replay").map(PathBuf::from);
    let window = option("--window").map_or(Ok(5.0), |w| w.parse::<f64>())?;
    let out = option("--out").map(PathBuf::from);
    let every = option("--every").map_or(Ok(16), |w| w.parse::<u32>())?.max(1);
    let all = args.iter().any(|a| a == "--all");
    args.retain(|a| a != "--all");
    let usage = "match-facts heroes|at|timeline|export РЕПЛЕЙ-ИЛИ-HSIM [ГЕРОЙ] [МИН:СЕК] [--window СЕК] [--all] [--out ПАПКА] [--every ТАКТОВ] [--replay РЕПЛЕЙ]";
    let arg = |k: usize| args.get(k).map(String::as_str).ok_or(usage);
    let source = source(Path::new(arg(1)?), replay.as_deref())?;
    match arg(0)? {
        "heroes" => heroes(&source),
        "at" => at(&source, arg(2)?, arg(3)?, window, all),
        "timeline" => timeline(&source, arg(2)?),
        "export" => export(&source, &out.ok_or("нужен --out ПАПКА")?, every),
        _ => Err(usage.into()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("match-facts: {e}");
        std::process::exit(1);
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
