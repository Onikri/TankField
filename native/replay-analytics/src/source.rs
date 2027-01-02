//! What a match is read from: the replay itself (hots-formats), the engine's stream of units (hots-hsim), its facts (cooldowns, buffs, orders:
//! engine/hots-engine/src/play/facts.rs), and who did what to whom (engine/hots-engine/src/play/combat.rs) with the data of the match.
use hots_formats::stormreplay::{EventStream, ReplaySchema, SchemaPolicy, StormReplay};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, String>;
fn text_of(e: impl std::fmt::Display) -> String { e.to_string() }

// ---------------------------------------------------------------- a stream of small records

struct Bytes { inner: BufReader<Box<dyn Read>>, name: String, /// how much has been read
    at: u64 }
impl Bytes {
    fn new(from: Box<dyn Read>, name: &str, magic: &[u8; 8]) -> Result<Self> {
        let name = name.to_owned();
        let mut inner = BufReader::with_capacity(1 << 20, from);
        let mut has = [0; 8];
        inner.read_exact(&mut has).map_err(|e| format!("{name}: {e}"))?;
        if &has != magic { return Err(format!("{name}: другой формат файла")) }
        Ok(Self { inner, name, at: 8 })
    }
    fn get<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut b = [0; N];
        self.inner.read_exact(&mut b).map_err(|e| format!("{}: {e}", self.name))?;
        self.at += N as u64;
        Ok(b)
    }
    fn u8(&mut self) -> Result<u8> { Ok(self.get::<1>()?[0]) }
    fn u16(&mut self) -> Result<u16> { Ok(u16::from_le_bytes(self.get()?)) }
    fn u32(&mut self) -> Result<u32> { Ok(u32::from_le_bytes(self.get()?)) }
    fn i32(&mut self) -> Result<i32> { Ok(i32::from_le_bytes(self.get()?)) }
    fn text(&mut self) -> Result<String> {
        let mut b = vec![0; self.u8()? as usize];
        self.inner.read_exact(&mut b).map_err(text_of)?;
        self.at += b.len() as u64;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    /// The next record's tag, none at the end.
    fn tag(&mut self) -> Result<Option<u8>> {
        let mut b = [0];
        let n = self.inner.read(&mut b).map_err(text_of)?;
        self.at += n as u64;
        Ok((n != 0).then_some(b[0]))
    }
}

// ---------------------------------------------------------------- the facts

/// A value that counts down: told as `value` with `step` at the loop `at`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Count { pub value: i32, pub step: i32, pub at: u32 }
impl Count {
    pub fn at_loop(&self, now: u32) -> i32 {
        if self.value <= 0 { return self.value }
        (self.value as i64 - self.step as i64 * now.saturating_sub(self.at) as i64).max(0) as i32
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Charge { pub used: i32, pub count: Count }
#[derive(Clone, Copy, Debug)]
pub struct Buff { pub name: u32, pub stacks: u16, pub on: bool, pub caster: u8, pub since: u32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order { pub ability: u16, pub command: u8, pub flags: u16, pub target: u32, pub x: i32, pub y: i32 }
/// Where an order to walk or to act goes.
pub fn order_point(o: &Option<Order>) -> Option<[f32; 2]> { o.filter(|o| o.flags & 0x30 != 0).map(|o| [cells(o.x), cells(o.y)]) }
#[derive(Clone, Default)]
pub struct UnitFacts {
    pub cooldowns: BTreeMap<u32, Count>,
    pub charges: BTreeMap<u32, Charge>,
    pub buffs: BTreeMap<u32, Buff>,
    pub orders: Vec<Order>,
    pub level: u16,
    pub xp: i32,
}
#[derive(Default)]
pub struct Facts { pub abilities: Vec<String>, pub names: Vec<String>, pub units: HashMap<u32, UnitFacts> }
#[derive(Clone, Copy, Debug)]
pub enum Change { Cooldown { name: u32, before: i32, now: i32 }, Charge { name: u32, before: i32, now: i32 }, Buff { serial: u32, new: bool }, BuffEnd { serial: u32, buff: Buff }, Orders, Level, Gone }

pub struct FactsReader { bytes: Bytes, pub facts: Facts, next: Option<u32> }
impl FactsReader {
    pub fn new(from: Box<dyn Read>) -> Result<Self> {
        let mut r = Self { bytes: Bytes::new(from, "факты", b"HFACTS1\0")?, facts: Facts::default(), next: None };
        loop {
            match r.bytes.tag()? {
                Some(0) => { r.next = Some(r.bytes.u32()?); return Ok(r) }
                Some(1) => for _ in 0..r.bytes.u16()? { let t = r.bytes.text()?; r.facts.abilities.push(t) },
                None => return Ok(r),
                Some(t) => return Err(format!("факты: неизвестная запись {t} до первого такта")),
            }
        }
    }
    /// Where the records of the loops up to `at` end in a stream `whole` bytes long: the next loop's begin with five bytes that are read already.
    pub fn end_of(mut self, at: u32, whole: u64) -> Result<u64> { self.advance(at, &mut Vec::new())?; Ok(if self.next.is_some() { self.bytes.at - 5 } else { whole }) }
    /// The facts as they are after the loop `to`; every change goes to `changes` with its unit.
    pub fn advance(&mut self, to: u32, changes: &mut Vec<(u32, Change)>) -> Result<()> {
        while self.next.is_some_and(|n| n <= to) {
            let now = self.next.take().unwrap_or(0);
            while let Some(tag) = self.bytes.tag()? {
                let b = &mut self.bytes;
                match tag {
                    0 => { self.next = Some(b.u32()?); break }
                    2 => { let (_, id, _) = (b.u8()?, b.u32()?, b.u32()?); let t = b.text()?; if id as usize != self.facts.names.len() { return Err("факты: имена не по порядку".into()) } self.facts.names.push(t) }
                    3 => { let u = b.u32()?; self.facts.units.remove(&u); changes.push((u, Change::Gone)) }
                    4 => {
                        let (u, name, left, _, step) = (b.u32()?, b.u32()?, b.i32()?, b.i32()?, b.i32()?);
                        let old = self.facts.units.entry(u).or_default().cooldowns.insert(name, Count { value: left, step, at: now });
                        changes.push((u, Change::Cooldown { name, before: old.map_or(0, |c| c.at_loop(now)), now: left }));
                    }
                    5 => {
                        let (u, name, left, used, _, step, _) = (b.u32()?, b.u32()?, b.i32()?, b.i32()?, b.i32()?, b.i32()?, b.u8()?);
                        let old = self.facts.units.entry(u).or_default().charges.insert(name, Charge { used, count: Count { value: left, step, at: now } });
                        changes.push((u, Change::Charge { name, before: old.map_or(0, |c| c.used), now: used }));
                    }
                    6 => {
                        let (u, serial, name) = (b.u32()?, b.u32()?, b.u32()?);
                        let (stacks, on, caster) = (b.u16()?, b.u16()?, b.u8()?);
                        b.get::<12>()?;
                        let buffs = &mut self.facts.units.entry(u).or_default().buffs;
                        let old = buffs.get(&serial).copied();
                        buffs.insert(serial, Buff { name, stacks, on: on != 0, caster, since: old.map_or(now, |o| o.since) });
                        changes.push((u, Change::Buff { serial, new: old.is_none() }));
                    }
                    7 => {
                        let (u, serial) = (b.u32()?, b.u32()?);
                        if let Some(buff) = self.facts.units.get_mut(&u).and_then(|f| f.buffs.remove(&serial)) { changes.push((u, Change::BuffEnd { serial, buff })) }
                    }
                    8 => {
                        let u = b.u32()?;
                        let mut orders = Vec::new();
                        for _ in 0..b.u8()? { orders.push(Order { ability: b.u16()?, command: b.u8()?, flags: b.u16()?, target: b.u32()?, x: b.i32()?, y: b.i32()? }) }
                        self.facts.units.entry(u).or_default().orders = orders;
                        changes.push((u, Change::Orders));
                    }
                    9 => {
                        let (u, level, xp) = (b.u32()?, b.u16()?, b.i32()?);
                        let f = self.facts.units.entry(u).or_default();
                        (f.level, f.xp) = (level, xp);
                        changes.push((u, Change::Level));
                    }
                    t => return Err(format!("факты: неизвестная запись {t} на такте {now}")),
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- who did what to whom

#[derive(Clone, Copy, Debug)]
pub struct DamageRecord { pub victim: u32, pub source: u32, pub player: u8, pub effect: u32, pub attempted: i32, pub amount: i32, pub absorbed: i32, pub shield: i32, pub killed: bool, pub xp: i32 }
#[derive(Clone, Copy, Debug)]
pub struct HealRecord { pub target: u32, pub source: u32, pub player: u8, pub effect: u32, pub vital: u32, pub attempted: Option<i32>, pub amount: i32 }
#[derive(Clone, Copy, Debug)]
pub enum Fight { Damage(DamageRecord), Heal(HealRecord) }
/// A hero's first weapon and its speed as they are now: the period in seconds; `left` in loops, told at `at`, counts by itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arms { pub period: f32, pub left: f32, pub at: u32, pub range: f32, pub speed: f32 }
/// The ground a side sees: 128 rows of 2 x 2 cells.
pub type Sight = [u128; 128];

pub struct CombatReader { bytes: Bytes, pub effects: Vec<String>, pub arms: HashMap<u32, Arms>, pub seen: HashMap<u32, bool>, pub sight: Box<[Sight; 2]>, pub sight_at: u32, /// what the map's scripts have told since the reader's owner took it last
    pub stats: Vec<Stat>, next: Option<u32> }
pub fn cells(v: i32) -> f32 { v as f32 / 4096.0 }
impl CombatReader {
    pub fn new(from: Box<dyn Read>) -> Result<Self> {
        let mut bytes = Bytes::new(from, "бои", b"HCOMBAT1")?;
        let next = match bytes.tag()? { Some(0) => Some(bytes.u32()?), None => None, Some(t) => return Err(format!("бои: неизвестная запись {t} в начале")) };
        Ok(Self { bytes, effects: Vec::new(), arms: HashMap::new(), seen: HashMap::new(), sight: Box::new([[0; 128]; 2]), sight_at: 0, stats: Vec::new(), next })
    }
    pub fn end_of(mut self, at: u32, whole: u64) -> Result<u64> { self.advance(at, &mut Vec::new())?; Ok(if self.next.is_some() { self.bytes.at - 5 } else { whole }) }
    pub fn advance(&mut self, to: u32, fights: &mut Vec<Fight>) -> Result<()> {
        while self.next.is_some_and(|n| n <= to) {
            let now = self.next.take().unwrap_or(0);
            while let Some(tag) = self.bytes.tag()? {
                let b = &mut self.bytes;
                match tag {
                    0 => { self.next = Some(b.u32()?); break }
                    1 => { let id = b.u32()?; let t = b.text()?; if id as usize != self.effects.len() { return Err("бои: имена не по порядку".into()) } self.effects.push(t) }
                    2 => fights.push(Fight::Damage(DamageRecord { victim: b.u32()?, source: b.u32()?, player: b.u8()?, effect: b.u32()?, attempted: b.i32()?, amount: b.i32()?, absorbed: b.i32()?, shield: b.i32()?, killed: b.u8()? != 0, xp: b.i32()? })),
                    3 => fights.push(Fight::Heal(HealRecord { target: b.u32()?, source: b.u32()?, player: b.u8()?, effect: b.u32()?, vital: b.u32()?, attempted: Some(b.i32()?).filter(|a| *a >= 0), amount: b.i32()? })),
                    4 => { let u = b.u32()?; let a = Arms { period: cells(b.i32()?) / 16.0, left: cells(b.i32()?), range: cells(b.i32()?), speed: cells(b.i32()?), at: now }; self.arms.insert(u, a); }
                    5 => { let side = b.u8()? as usize & 1; for y in 0..128 { self.sight[side][y] = u128::from_le_bytes(b.get()?) } self.sight_at = now }
                    6 => { let u = b.u32()?; let s = b.u8()? != 0; self.seen.insert(u, s); }
                    7 => {
                        let mut s = Stat { at: now, name: b.text()?, numbers: Vec::new(), texts: Vec::new() };
                        for _ in 0..b.u8()? {
                            let (kind, key) = (b.u8()?, b.text()?);
                            match kind { 0 => s.numbers.push((key, b.i32()? as f64)), 1 => s.numbers.push((key, cells(b.i32()?) as f64)), _ => { let t = b.text()?; s.texts.push((key, t)) } }
                        }
                        self.stats.push(s);
                    }
                    t => return Err(format!("бои: неизвестная запись {t} на такте {now}")),
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- the data of the match

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UnitKind { #[serde(default)] pub is: Vec<String>, pub radius: f32, pub inner: f32, pub sight: f32, pub speed: f32, pub weapon: f32, pub energy: f32, pub energy_regen: f32 }
impl UnitKind { pub fn has(&self, what: &str) -> bool { self.is.iter().any(|a| a == what) } }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Ability {
    pub unit: String, pub slot: String, pub ability: String, pub class: u32, pub range: f32, pub radius: f32,
    #[serde(default)] pub cooldown: String, #[serde(default)] pub charge: String,
    /// What it puts on units: for how long (0: no end of its own), with the talents without which it does not.
    #[serde(default)] pub behaviors: BTreeMap<String, (f32, Vec<String>)>,
    /// How long what it leaves on the map may stay there (mines, potions, creatures), seconds.
    #[serde(default)] pub lasts: f32,
    /// Every effect it comes to, with the talents without which it does not.
    pub effects: BTreeMap<String, Vec<String>>,
}
/// A hero of the game with its talents: tier, button, name.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct HeroKind { pub unit: String, pub talents: Vec<(u32, u32, String)> }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Catalog {
    /// Only from a player that is asked for the numbers (PLAY_NUMBERS).
    #[serde(default)] pub heroes: BTreeMap<String, HeroKind>,
    pub units: BTreeMap<String, UnitKind>, pub roles: BTreeMap<String, String>, pub behaviors: BTreeMap<String, Vec<String>>, pub missiles: Vec<String>,
    pub abilities: Vec<Ability>, pub effect_talents: BTreeMap<String, Vec<String>>, pub ground: Vec<String>,
}

// ---------------------------------------------------------------- the replay

/// The tracker's unit (index << 18 | recycle) as the engine's tag (index << 22 | recycle), as in the stream.
pub fn engine_tag(index: u64, recycle: u64) -> u32 { ((index as u32) << 22) | (recycle as u32 & 0x3ffff) }
pub fn blob(value: &Value) -> String {
    match value {
        Value::String(t) => t.clone(),
        _ => String::from_utf8_lossy(&value.as_array().into_iter().flatten().filter_map(|b| b.as_u64().map(|b| b as u8)).collect::<Vec<_>>()).into_owned(),
    }
}
#[derive(Clone, Debug)]
pub struct Stat { pub at: u32, pub name: String, pub numbers: Vec<(String, f64)>, pub texts: Vec<(String, String)> }
impl Stat {
    fn of(at: u32, p: &Value) -> Self {
        let pairs = |key: &str| p[key].as_array().cloned().unwrap_or_default();
        let numbers = |key: &str, scale: f64| pairs(key).into_iter().map(move |p| (blob(&p["m_key"]), p["m_value"].as_i64().unwrap_or(0) as f64 / scale));
        Self { at, name: blob(&p["m_eventName"]), numbers: numbers("m_intData", 1.0).chain(numbers("m_fixedData", 4096.0)).collect(), texts: pairs("m_stringData").iter().map(|p| (blob(&p["m_key"]), blob(&p["m_value"]))).collect() }
    }
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = f64> + 'a { self.numbers.iter().filter(move |n| n.0 == key).map(|n| n.1) }
    pub fn number(&self, key: &str) -> f64 { self.all(key).next().unwrap_or(0.0) }
    pub fn text(&self, key: &str) -> &str { self.texts.iter().find(|t| t.0 == key).map_or("", |t| &t.1) }
    pub fn place(&self) -> [f32; 2] { [self.number("PositionX") as f32, self.number("PositionY") as f32] }
}
#[derive(Clone, Debug)]
pub struct Born { pub at: u32, pub tag: u32, pub kind: String, pub player: u8, pub place: [f32; 2], pub gone: Option<(u32, [f32; 2])>, pub killer: u8 }
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// An order: the ability (none: the right button) and where to.
    Order { ability: Option<(u16, u8)>, point: Option<[f32; 2]>, unit: Option<u32> },
    Camera([f32; 2]),
    Ping,
}
#[derive(Clone, Debug)]
pub struct Command { pub at: u32, pub player: u8, pub input: Input }
#[derive(Clone, Debug, Default)]
pub struct Hero { pub place: u8, pub team: u8, pub name: String, pub unit: String, pub tags: Vec<u32> }
#[derive(Clone, Debug, Default)]
pub struct Game {
    pub map: String,
    /// By place, 1 to 10.
    pub heroes: Vec<Hero>,
    pub units: Vec<Born>,
    pub stats: Vec<Stat>,
    pub commands: Vec<Command>,
    pub revived: Vec<(u32, u32, [f32; 2])>,
    pub scores: BTreeMap<String, Vec<f64>>,
    pub gates: u32,
    pub end: u32,
    /// The last loop there is something to play for: the core falls in it. It is what falls last of all the losing side had from the beginning.
    pub over: u32,
    /// 0 or 1.
    pub winner: Option<u8>,
}
impl Game {
    pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Stat> + 'a { self.stats.iter().filter(move |s| s.name == name) }
    pub fn read(replay: &Path, schema: &ReplaySchema) -> Result<Self> {
        let r = StormReplay::open(replay, schema, SchemaPolicy::CompatibilityProbe).map_err(text_of)?;
        let players = r.details["m_playerList"].as_array().cloned().unwrap_or_default();
        let mut g = Self { map: blob(&r.details["m_title"]), ..Self::default() };
        let (mut last, mut users) = (HashMap::<u32, usize>::new(), HashMap::<u32, u8>::new());
        for event in r.events(schema, EventStream::Tracker).map_err(text_of)? {
            let e = event.map_err(text_of)?;
            let (at, p) = (e.game_loop, &e.payload);
            g.end = g.end.max(at);
            let word = |k: &str| p[k].as_u64().unwrap_or(0);
            let tag = engine_tag(word("m_unitTagIndex"), word("m_unitTagRecycle"));
            let place = [p["m_x"].as_f64().unwrap_or(0.0) as f32, p["m_y"].as_f64().unwrap_or(0.0) as f32];
            match e.name.rsplit('.').next().unwrap_or("") {
                "SUnitBornEvent" | "SUnitInitEvent" => { last.insert(tag, g.units.len()); g.units.push(Born { at, tag, kind: blob(&p["m_unitTypeName"]), player: word("m_controlPlayerId") as u8, place, gone: None, killer: 0 }) }
                "SUnitDiedEvent" => if let Some(k) = last.get(&tag) { g.units[*k].gone = Some((at, place)); g.units[*k].killer = word("m_killerPlayerId") as u8 },
                "SUnitRevivedEvent" => g.revived.push((at, tag, place)),
                "SPlayerSetupEvent" => if let (Some(u), Some(k)) = (p["m_userId"].as_u64(), p["m_playerId"].as_u64()) { users.insert(u as u32, k as u8); },
                "SStatGameEvent" => { let s = Stat::of(at, p); if s.name == "GatesOpen" { g.gates = at } g.stats.push(s) }
                "SScoreResultEvent" => for i in p["m_instanceList"].as_array().into_iter().flatten() {
                    let values = i["m_values"].as_array().into_iter().flatten().take(10).map(|v| v.as_array().and_then(|v| v.last()).and_then(|v| v["m_value"].as_f64()).unwrap_or(0.0)).collect();
                    g.scores.insert(blob(&i["m_name"]), values);
                },
                _ => {}
            }
        }
        for (place, player) in (1u8..=10).zip(&players) {
            let mut own = g.units.iter().filter(|u| u.player == place && u.kind.starts_with("Hero"));
            let Some(first) = own.next().map(|u| u.kind.clone()) else { continue };
            let team = player["m_teamId"].as_u64().unwrap_or(0) as u8;
            if player["m_result"].as_u64() == Some(1) { g.winner = Some(team) }
            g.heroes.push(Hero { place, team, name: blob(&player["m_hero"]), tags: g.units.iter().filter(|u| u.player == place && u.kind == first).map(|u| u.tag).collect(), unit: first });
        }
        for event in r.events(schema, EventStream::Game).map_err(text_of)? {
            let e = event.map_err(text_of)?;
            let Some(player) = e.user_id.and_then(|u| users.get(&u)).copied() else { continue };
            let p = &e.payload;
            let point = |v: &Value| Some([cells(v["x"].as_i64()? as i32), cells(v["y"].as_i64()? as i32)]);
            let input = match e.name.rsplit('.').next().unwrap_or("") {
                "SCmdEvent" => {
                    let ability = p["m_abil"]["m_abilLink"].as_u64().map(|a| (a as u16, p["m_abil"]["m_abilCmdIndex"].as_u64().unwrap_or(0) as u8));
                    let unit = &p["m_data"]["TargetUnit"];
                    Input::Order { ability, point: point(&p["m_data"]["TargetPoint"]).or_else(|| point(&unit["m_snapshotPoint"])), unit: unit["m_tag"].as_u64().map(|t| t as u32) }
                }
                "SCameraUpdateEvent" => match (p["m_target"]["x"].as_f64(), p["m_target"]["y"].as_f64()) { (Some(x), Some(y)) => Input::Camera([x as f32 / 256.0, y as f32 / 256.0]), _ => continue },
                "STriggerPingEvent" => Input::Ping,
                _ => continue,
            };
            g.commands.push(Command { at: e.game_loop, player, input });
        }
        g.commands.sort_by_key(|c| c.at);
        g.over = g.winner.and_then(|w| g.units.iter().filter(|u| u.at < 100 && u.player == 12 - w).filter_map(|u| Some(u.gone?.0)).max()).unwrap_or(g.end);
        // what the script does with the field after that is not play
        g.stats.retain(|s| s.at <= g.over);
        Ok(g)
    }
}

/// The files of a computed match: `NAME.hsim` with `.facts`, `.combat`, `.catalog.json`, `.types.json` beside it.
#[derive(Clone, Debug)]
pub struct Files { pub stream: PathBuf, pub replay: PathBuf }
impl Files {
    pub fn beside(&self, end: &str) -> PathBuf { let mut p = self.stream.clone().into_os_string(); p.push(end); p.into() }
    fn open(&self, end: &str) -> Result<File> { File::open(self.beside(end)).map_err(|e| format!("{end}: {e}")) }
    /// One of the streams: all of it, or its beginning with what a run has written after it.
    pub fn stream(&self, end: &str, cut: Option<&Cut>) -> Result<Box<dyn Read>> {
        let Some(cut) = cut else { return Ok(Box::new(self.open(end)?)) };
        let k = STREAMS.iter().position(|e| *e == end).ok_or("нет такого потока")?;
        Ok(Box::new(self.open(end)?.take(cut.bytes[k]).chain(std::io::Cursor::new(cut.tails[k].clone()))))
    }
    pub fn whole(&self) -> bool { self.stream.exists() && [".facts", ".combat", ".catalog.json", ".types.json"].iter().all(|e| self.beside(e).exists()) }
}
/// The streams the engine writes loop by loop.
pub const STREAMS: [&str; 3] = ["", ".facts", ".combat"];
/// The same match gone on another way from a loop on: how much of the common streams is its own past, and what came then.
#[derive(Clone, Debug)]
pub struct Cut { pub from: u32, pub until: u32, pub bytes: [u64; 3], pub tails: [std::sync::Arc<[u8]>; 3] }
pub fn schema() -> Result<ReplaySchema> { serde_json::from_str(include_str!("../../hots-native-app/engine/protocol94083.json")).map_err(text_of) }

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
