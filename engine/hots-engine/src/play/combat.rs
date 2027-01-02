//! Who did what to whom, for the analysis of a match (native/replay-analytics): every damage and heal the engine reports to its own triggers,
//! what each side sees, and the heroes' weapons and speeds. File capture requires PLAY_COMBAT=1. The interactive meter only uses a bounded in-memory queue.
//! Nothing is changed: the two senders are heard before they run, everything else is read. What has to be asked by the script's natives
//! that make objects (the data, the passable ground) is asked after the last loop.
//!
//! OUT.hsim.combat: `HCOMBAT1`, then records, each a tag byte and its fields, little-endian. Amounts, periods, ranges, speeds: fixed, << 12.
//!
//!     0 LOOP    loop u32: what follows happened in this loop or holds after it
//!     1 NAME    id u32, length u8, name: an effect of the data
//!     2 DAMAGE  victim u32, source u32 (0 none), player u8 (16 nobody), effect u32, attempted i32, amount i32, absorbed i32, shield i32, killed u8, xp i32
//!               (what the kill of the victim is worth)
//!     3 HEAL    unit u32, source u32, player u8, effect u32, vital u32 (0 life, 1 shields, 2 energy), attempted i32 (-1 not known), amount i32
//!     4 HERO    unit u32, period i32, left i32 (both in loops), range i32, speed i32 (cells a second): its first weapon and how fast it can go
//!               now; when one of them changes
//!               other than by the time that goes by
//!     5 SIGHT   side u8 (0, 1), 2048 bytes: the ground the side sees, 128 x 128 squares of 2 x 2 cells, a bit for each, x the fastest; every
//!               16 loops
//!     6 SEEN    unit u32, u8: whether a hero's cell is seen by the other side; when it changes
//!     7 STAT    length u8, name, count u8, count x {kind u8 (0 a number, 1 fixed, 2 a text), length u8, key, i32 | length u8, text}: what the
//!               map's scripts tell the replay (StatEventCreate .. StatEventSend), as the replay's tracker has it
//!
//! OUT.hsim.catalog.json: what the data says of the behaviors, missiles and abilities of this match, and the ground (`catalog`).
//!
//! Sources. Damage event (class 0x29, vtable 0x26ad3f8, filled by 0xade0a0, sent by 0xadd520 of 0xa8a990): +0x24 the victim, +0x30 attempted, +0x34 amount,
//! +0x38 absorbed besides (0x20408d0 adds it to the amount), +0x3c behavior shield, +0x4c the experience of the kill, +0x50 the source's reference (+0x70 bit 0x40: there is one), +0x83
//! dead, +0x90 the effect. Heal event (0x2a, 0x26ad468, sent by 0xadd570): +0x24 the unit, +0x28 the launcher (+0x48 bit 0x40), +0x50 vital, +0x58
//! amount, +0x68 the effect; in 0xb32e50 the amount that was asked for lies at the event - 0x58. The player of a reference: 0x63d5c0.
//! Sight: 0x9b1cb0(x, y, player): object [0x35c7980] ^ -1 + [0x32c5898] and so on, +0x10 + 4 * player its plane, bits at +0x200d0.
use super::{call, unit};
use crate::rt::{Target as Place, *};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;

const DAMAGE: u32 = 0xadd520;
const HEAL: u32 = 0xadd570;
const HEALS: u32 = 0xb32e50;
const PLAYER_OF: u32 = 0x63d5c0;
/// StatEventCreate(name), StatEventAddDataInt, ..Fixed, ..String(event, key, value), StatEventSend(event).
const STATS: [u32; 5] = [0x20d69c0, 0x20d6600, 0x20d6490, 0x20d6770, 0x20d6bc0];
const PERIOD: u32 = 0x205bde0; // unit, weapon from 1
const LEFT: u32 = 0x205be80;
const RANGE: u32 = 0x205bf20;
const PROPERTY: u32 = 0x20508c0; // unit, property, now
const SPEED: u64 = 18; // c_unitPropMovementSpeed: what it can do now, not what it does

#[derive(Default)]
struct Combat { out: Vec<u8>, file: Option<std::fs::File>, path: String, names: HashMap<u64, u32>, /// the same by the text, for a match that has been taken back
    ids: HashMap<String, u32>, wrote: u64, /// an event of a script until it is sent: its name, how many parts, the parts
    told: HashMap<u32, (String, u8, Vec<u8>)>, /// how many kinds of units the data has been written for
    data_of: usize, heroes: BTreeMap<u32, [i32; 4]>, seen: BTreeMap<u32, u8>, types: BTreeSet<u32>, effects: BTreeSet<String> }
static mut COMBAT: Option<Combat> = None;
static mut SENDERS: [Option<&'static Port>; 2] = [None; 2];
static mut TELLERS: [Option<&'static Port>; 5] = [None; 5];
pub fn on() -> bool { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *ON.get_or_init(|| std::env::var("PLAY_COMBAT").is_ok_and(|v| v == "1" || v == "words")) }
/// PLAY_COMBAT=words: only what the map's scripts tell the replay, for many matches in a row (tools/aifight/maps.py).
pub fn fights() -> bool { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *ON.get_or_init(|| std::env::var("PLAY_COMBAT").is_ok_and(|v| v == "1")) }
/// The loop in which the scripts told how the match has ended; 0: it goes on. Known where the scripts are listened to (`on`).
pub static mut OVER: u32 = 0;

/// For the table of ports: the two senders are heard.
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    if !on() && p.rva != DAMAGE && p.rva != HEAL { return None }
    if let Some(k) = STATS.iter().position(|r| *r == p.rva) {
        TELLERS[k] = Some(p);
        let run = [begun as unsafe fn(&[u64]) -> u64, number, fixed, text, sent][k];
        return Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })));
    }
    let (k, run): (usize, unsafe fn(&[u64]) -> u64) = match p.rva { DAMAGE => (0, damage), HEAL => (1, heal), _ => return None };
    SENDERS[k] = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn combat() -> &'static mut Combat { (*std::ptr::addr_of_mut!(COMBAT)).get_or_insert_with(Default::default) }

unsafe fn name_of(link: u64) -> String {
    if link == 0 { return String::new() }
    String::from_utf8_lossy(std::slice::from_raw_parts(r64(link + 8) as *const u8, (r32(link + 0x10) as usize).min(255))).into_owned()
}
impl Combat {
    unsafe fn effect(&mut self, link: u64) -> u32 {
        if let Some(id) = self.names.get(&link) { return *id }
        let name = name_of(link);
        if let Some(id) = self.ids.get(&name) { self.names.insert(link, *id); return *id }
        let id = self.ids.len() as u32;
        self.names.insert(link, id);
        self.ids.insert(name.clone(), id);
        self.out.push(1);
        self.words(&[id]);
        self.out.push(name.len() as u8);
        self.out.extend_from_slice(name.as_bytes());
        self.effects.insert(name);
        id
    }
    fn words(&mut self, words: &[u32]) { for w in words { self.out.extend_from_slice(&w.to_le_bytes()) } }
}
unsafe fn source(reference: u64) -> (u32, u8) {
    let tag = if r8(reference + 0x20) & 0x40 != 0 { r32(reference) } else { 0 };
    (tag, call(Place::Rva(PLAYER_OF), &[reference]) as u8)
}
#[derive(Debug)]
pub struct Hit {
    pub tick:u32, pub victim:u32, pub source:u32, pub player:u8,
    pub heal:bool, pub amount:f32, pub absorbed:f32, pub effect:String,
    /// What the victim and the source are, by the attributes of the game's data: see `why::SORTS`.
    pub of:u8, pub by:u8,
    /// What an effect has made of it on its way; only of damage.
    pub why:Option<Box<super::why::Why>>,
}
use std::sync::{Mutex,atomic::{AtomicBool,Ordering}};
static METER:AtomicBool=AtomicBool::new(false);
static HITS:Mutex<Vec<Hit>>=Mutex::new(Vec::new());
pub fn meter(active:bool)->Vec<Hit>{
    METER.store(active,Ordering::Relaxed);
    let mut hits=HITS.lock().unwrap_or_else(|e|e.into_inner());
    std::mem::take(&mut *hits)
}
/// Whether the meter listens.
pub fn listens()->bool{METER.load(Ordering::Relaxed)}
unsafe fn observe(e:u64,heal:bool){
    if !METER.load(Ordering::Relaxed) || (heal && r32(e+0x50)!=0) {return}
    let amount=(r32(e+if heal{0x58}else{0x34}) as i32).max(0) as f32/4096.;
    let absorbed=if heal{0.}else{(r32(e+0x38) as i32).max(0) as f32/4096.};
    if amount+absorbed<=0. {return}
    let (source,player)=source(e+if heal{0x28}else{0x50});
    let effect=name_of(r64(e+if heal{0x68}else{0x90}));
    let hit=Hit{tick:super::LOOP,victim:r32(e+0x24),source,player,heal,amount,absorbed,effect,of:super::why::sort(r32(e+0x24)),by:super::why::sort(source),why:if heal{None}else{super::why::of(r32(e+0x24))}};
    let mut hits=HITS.lock().unwrap_or_else(|e|e.into_inner());
    if hits.len()<32768 {hits.push(hit)}
}
unsafe fn damage(args: &[u64]) -> u64 {
    observe(args[0],false);
    if !fights() { return (SENDERS[0].unwrap().run)(args) }
    let (e, c) = (args[0], combat());
    let effect = c.effect(r64(e + 0x90));
    let (tag, player) = source(e + 0x50);
    c.out.push(2);
    c.words(&[r32(e + 0x24), tag]);
    c.out.push(player);
    c.words(&[effect, r32(e + 0x30), r32(e + 0x34), r32(e + 0x38), r32(e + 0x3c)]);
    c.out.push(r8(e + 0x83));
    c.words(&[r32(e + 0x4c)]);
    (SENDERS[0].unwrap().run)(args)
}
unsafe fn heal(args: &[u64]) -> u64 {
    observe(args[0],true);
    if !fights() { return (SENDERS[1].unwrap().run)(args) }
    let (e, c) = (args[0], combat());
    let effect = c.effect(r64(e + 0x68));
    let (tag, player) = source(e + 0x28);
    // the running ports, the innermost last: the sender itself, and who called it
    let asked = (0..2).any(|k| super::DEPTH > k && super::CHAIN[(super::DEPTH - 1 - k).min(4095)] == HEALS);
    c.out.push(3);
    c.words(&[r32(e + 0x24), tag]);
    c.out.push(player);
    c.words(&[effect, r32(e + 0x50), if asked { r32(e - 0x58) } else { u32::MAX }, r32(e + 0x58)]);
    (SENDERS[1].unwrap().run)(args)
}

unsafe fn begun(args: &[u64]) -> u64 {
    let event = (TELLERS[0].unwrap().run)(args);
    let name = string(args[0] as u32);
    combat().told.insert(event as u32, (name, 0, Vec::new()));
    event
}
unsafe fn part(k: usize, args: &[u64]) -> u64 {
    let (key, value) = (string(args[1] as u32), if k == 3 { string(args[2] as u32) } else { String::new() });
    if let Some((_, n, parts)) = combat().told.get_mut(&(args[0] as u32)) {
        let put = |parts: &mut Vec<u8>, text: &str| { let b = &text.as_bytes()[..text.len().min(255)]; parts.push(b.len() as u8); parts.extend_from_slice(b) };
        *n += 1;
        parts.push(k as u8 - 1);
        put(parts, &key);
        if k == 3 { put(parts, &value) } else { parts.extend_from_slice(&(args[2] as u32).to_le_bytes()) }
    }
    (TELLERS[k].unwrap().run)(args)
}
unsafe fn number(args: &[u64]) -> u64 { part(1, args) }
unsafe fn fixed(args: &[u64]) -> u64 { part(2, args) }
unsafe fn text(args: &[u64]) -> u64 { part(3, args) }
unsafe fn sent(args: &[u64]) -> u64 {
    let c = combat();
    if let Some((name, n, parts)) = c.told.remove(&(args[0] as u32)) {
        if OVER == 0 && name.starts_with("EndOfGame") { OVER = super::LOOP.max(1) }
        let name = &name.as_bytes()[..name.len().min(255)];
        c.out.extend_from_slice(&[7, name.len() as u8]);
        c.out.extend_from_slice(name);
        c.out.push(n);
        c.out.extend_from_slice(&parts);
    }
    (TELLERS[4].unwrap().run)(args)
}

/// What is known at a loop, for a match that goes back to it (rewind.rs).
#[derive(Clone)]
pub struct Kept { wrote: u64, heroes: BTreeMap<u32, [i32; 4]>, seen: BTreeMap<u32, u8>, names: u32 }
pub unsafe fn keep() -> Option<Kept> {
    let c = (*std::ptr::addr_of!(COMBAT)).as_ref().filter(|c| c.file.is_some())?;
    Some(Kept { wrote: c.wrote, heroes: c.heroes.clone(), seen: c.seen.clone(), names: c.ids.len() as u32 })
}
/// Right before the match goes back. What is asked now changes nothing: this state of the match is given up.
pub unsafe fn before_the_way_back() {
    let Some(c) = (*std::ptr::addr_of_mut!(COMBAT)).as_mut().filter(|c| c.file.is_some() && c.data_of != c.types.len()) else { return };
    c.data_of = c.types.len();
    data(c);
}
/// The engine is at that loop again: what was written after it goes.
pub unsafe fn back(kept: Kept) -> std::io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let c = combat();
    c.out.clear();
    c.told.clear();
    c.names.clear();
    c.ids.retain(|_, id| *id < kept.names);
    (c.wrote, c.heroes, c.seen) = (kept.wrote, kept.heroes, kept.seen);
    let Some(file) = &mut c.file else { return Ok(()) };
    file.set_len(c.wrote)?;
    file.seek(SeekFrom::Start(c.wrote)).map(|_| ())
}

/// In a branch (branch.rs): a file of its own, that begins with what has been written.
pub unsafe fn branch(before: &str, name: &str) {
    let Some(c) = (*std::ptr::addr_of_mut!(COMBAT)).as_mut().filter(|c| c.file.is_some()) else { return };
    c.path = name.to_owned();
    c.file = Some(super::branch::goes_on(&format!("{before}.combat"), &format!("{name}.combat")).expect("the fights of a branch"));
}

/// The plane of what a player sees: 256 rows of 8 words. The object as 0x9b1cb0 finds it.
unsafe fn sight(player: u64) -> u64 {
    let low = (r32(img(0x35c7980)) ^ u32::MAX).wrapping_add(r32(img(0x32c5898)));
    let high = r32(img(0x35c7984)).wrapping_sub(r32(img(0x32c2fe0))) ^ u32::MAX;
    let object = low as u64 | (high as u64) << 32;
    object + 0x200d0 + r32(object + 4 * player + 0x10) as u64 * 0x2000
}

/// After every loop; `units`: its records as the stream has them.
pub unsafe fn after(out: &str, now: u32, units: &[u8]) {
    if !on() { return }
    let c = combat();
    if c.file.is_none() {
        c.path = out.to_owned();
        let mut file = std::fs::File::create(format!("{out}.combat")).expect("the file of the fights");
        file.write_all(b"HCOMBAT1").expect("the file of the fights");
        c.file = Some(file);
        c.wrote = 8;
    }
    let happened = std::mem::take(&mut c.out);
    if !fights() && happened.is_empty() { return }
    c.out.push(0);
    c.words(&[now]);
    c.out.extend_from_slice(&happened);
    if !fights() {
        c.wrote += c.out.len() as u64;
        let out = std::mem::take(&mut c.out);
        return c.file.as_mut().unwrap().write_all(&out).expect("the file of the fights")
    }
    for r in units.chunks_exact(64) { c.types.insert(u32::from_le_bytes(r[8..12].try_into().unwrap())); }
    let planes = [sight(1), sight(6)];
    let (mut index, mut n) = (r16(img(0x2f3d470)), 0);
    while index != 0xffff && n < 4096 {
        let u = unit(index);
        (index, n) = (r16(u + 0x14), n + 1);
        let (player, tag) = (r8(u + 0x44), r32(u + 0x10));
        if !(1..=10).contains(&player) || r32(u + 0x228) == 0 && r32(u + 0x220) < 500 << 12 { continue }
        if r8(u + 0x39) & 6 != 0 { continue }
        let handle = tag as u64; // a script's unit is given by the place it lies at
        let handle = std::ptr::addr_of!(handle) as u64;
        let is = [(PERIOD, 1), (LEFT, 1), (RANGE, 1)].map(|(rva, k)| unsafe { call(Place::Rva(rva), &[handle, k]) as i32 });
        let is = [is[0], is[1], is[2], call(Place::Rva(PROPERTY), &[handle, SPEED, 1]) as i32];
        let told = c.heroes.insert(tag, is);
        let goes_by = |old: [i32; 4]| old[0] == is[0] && old[2] == is[2] && old[3] == is[3] && is[1] <= old[1] && is[1] >= (old[1] - 0x1000).max(0);
        if told.is_none_or(|old| !goes_by(old)) {
            c.out.push(4);
            c.words(&[tag, is[0] as u32, is[1] as u32, is[2] as u32, is[3] as u32]);
        }
        let Some(place) = units.chunks_exact(64).find(|r| r[4..8] == tag.to_le_bytes()) else { continue };
        let word = |k: usize| u32::from_le_bytes(place[k..k + 4].try_into().unwrap());
        let (x, y) = ((word(16) >> 12) & 0xff, (word(20) >> 12) & 0xff);
        let plane = planes[usize::from(player <= 5)];
        let seen = (r32(plane + (y * 8 + (x >> 5)) as u64 * 4) >> (x & 31) & 1) as u8;
        if c.seen.insert(tag, seen) != Some(seen) {
            c.out.push(6);
            c.words(&[tag]);
            c.out.push(seen);
        }
    }
    if now % 16 == 0 {
        for (side, plane) in planes.into_iter().enumerate() {
            c.out.extend_from_slice(&[5, side as u8]);
            for y in 0..128u64 {
                let row = |y: u64| (0..4u64).map(move |k| unsafe { r64(plane + y * 32 + 8 * k) });
                let mut bits = 0u128;
                for (k, w) in row(2 * y).zip(row(2 * y + 1)).map(|(a, b)| a | b).enumerate() {
                    for x in 0..32 { if w >> (2 * x) & 3 != 0 { bits |= 1 << (32 * k + x) } }
                }
                c.out.extend_from_slice(&bits.to_le_bytes());
            }
        }
    }
    let out = std::mem::take(&mut c.out);
    c.wrote += out.len() as u64;
    if let Some(file) = &mut c.file { file.write_all(&out).expect("the file of the fights") }
}

// ---------------------------------------------------------------- the data, after the last loop

const FIELD: u32 = 0x2080d10; // catalog, entry, field, player
const COUNT: u32 = 0x2080b90;
const HANDLES: u64 = 0x4020980;
const CLASS: u32 = 0x207f260;
const PASSABLE: u32 = 0x20660b0;
const ANY: u64 = 16;
const ABILITIES: u64 = 0;
const BEHAVIORS: u64 = 13;
const EFFECTS: u64 = 29;
const UNITS: u64 = 83;
const VALIDATORS: u64 = 86;
const HEROES: u64 = 40;
const WEAPONS: u64 = 91;
const ATTRIBUTES: [&str; 9] = ["Creep", "Tower", "Minion", "Merc", "Structure", "Heroic", "Summoned", "MapBoss", "MapCreature"];
/// c_behaviorCategory... that take something from who has them, by the names the data has.
const CATEGORIES: [&str; 15] = ["Stun", "DebuffStasis", "KnockedOut", "Sleeping", "TimeStop", "Fear", "Taunt", "MindControl", "Polymorph", "DebuffRoot", "DebuffSilence", "DebuffBlind", "PushOrPull", "Slow", "PreventsMovement"];

unsafe fn native(rva: u32, args: &[u64]) -> u32 { call(Place::Rva(rva), args) as u32 }
unsafe fn handle(s: &str) -> u64 { let z = format!("{s}\0"); call(Place::Rva(0x1ff6b90), &[z.as_ptr() as u64]) as u32 as u64 }
unsafe fn string(handle: u32) -> String {
    let mut object = 0u64;
    call(Place::Rva(0x1ff6c20), &[handle as u64, &mut object as *mut u64 as u64]);
    if object == 0 { return String::new() }
    let at = object + 0x18;
    let (n, p) = (r32(at) >> 2, if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 });
    let out = String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, n as usize)).into_owned();
    call(Place::Address(r64(r64(object) + 0x18)), &[object, r64(object)]);
    out
}
/// The scripts' table of handles has 0xffff places: one nobody holds is given back at once, as the scripts' own machine does it (0x1ff94e0).
unsafe fn give_back(handles: &[u64]) {
    for handle in handles.iter().map(|h| *h as u32).filter(|h| *h >= 2) {
        let slot = r64(img(HANDLES)) + 16 * (handle as u16) as u64;
        if r16(slot) as u32 == handle >> 16 && r16(slot + 4) == 0 && r64(slot + 8) != 0 { native(0x1ff71f0, &[handle as u64]); }
    }
}
unsafe fn field(catalog: u64, entry: &str, field: &str) -> String {
    let (e, f) = (handle(entry), handle(field));
    let value = native(FIELD, &[catalog, e, f, ANY]);
    let text = string(value);
    give_back(&[value as u64, e, f]);
    text
}
unsafe fn count(catalog: u64, entry: &str, name: &str) -> u32 {
    let (e, f) = (handle(entry), handle(name));
    let n = native(COUNT, &[catalog, e, f, ANY]).min(64);
    give_back(&[e, f]);
    n
}
unsafe fn class(catalog: u64, entry: &str) -> u32 { let e = handle(entry); let n = native(CLASS, &[catalog, e]); give_back(&[e]); n }
unsafe fn list(catalog: u64, entry: &str, name: &str, part: &str) -> Vec<String> {
    (0..count(catalog, entry, name)).map(|k| field(catalog, entry, &format!("{name}[{k}]{part}"))).filter(|v| !v.is_empty()).collect()
}
unsafe fn entries(at: u64) -> Vec<String> {
    let catalog = r64(r64(img(0x3388b18)) + at);
    (0..r32(catalog + 0x90) as u64).map(|k| name_of(r64(r64(catalog + 0xa0) + 8 * k))).filter(|n| !n.is_empty()).collect()
}
/// The talents an effect's validators ask for (as in the client's guards.rs: CValidatorPlayerTalent 34, CValidatorCombine 1 with And).
unsafe fn talents(validator: &str, depth: u32, out: &mut Vec<String>) {
    if validator.is_empty() || depth > 4 { return }
    match class(VALIDATORS, validator) {
        34 if field(VALIDATORS, validator, "Find") == "1" => out.push(field(VALIDATORS, validator, "Value")),
        1 if field(VALIDATORS, validator, "Type") == "And" && field(VALIDATORS, validator, "Negate") != "1" => for v in list(VALIDATORS, validator, "CombineArray", "") { talents(&v, depth + 1, out) },
        _ => {}
    }
}
/// What an ability sets off.
#[derive(Default)]
struct Walk {
    /// effect -> the talents without which it does not come to it
    found: BTreeMap<String, Vec<String>>,
    /// behavior -> its seconds, the talents
    puts: BTreeMap<String, (f32, Vec<String>)>,
    /// The longest reach of its areas.
    radius: f32,
    /// How long what it leaves on the map may stay there (creatures, mines, things to pick up): the longest of their own behaviors.
    lasts: f32,
}
unsafe fn follow(effect: &str, needs: &[String], depth: u32, w: &mut Walk) {
    if effect.is_empty() || depth > 14 { return }
    let mut needs = needs.to_vec();
    for v in list(EFFECTS, effect, "ValidatorArray", "") { talents(&v, 0, &mut needs) }
    needs.sort_unstable();
    needs.dedup();
    // come to by another way too: only what both ask for is needed
    if let Some(before) = w.found.get(effect) {
        needs.retain(|n| before.contains(n));
        if needs.len() == before.len() { return }
    }
    w.found.insert(effect.to_owned(), needs.clone());
    for r in list(EFFECTS, effect, "AreaArray", ".Radius") { w.radius = w.radius.max(r.parse().unwrap_or(0.0)) }
    let mut next = Vec::new();
    for (name, part) in [("EffectArray", ""), ("CaseArray", ".Effect"), ("AreaArray", ".Effect"), ("PeriodicEffectArray", "")] { next.extend(list(EFFECTS, effect, name, part)) }
    for name in ["ImpactEffect", "LaunchEffect", "FinishEffect", "SearchEffect", "CaseDefault", "InitialEffect", "FinalEffect", "ExpireEffect", "SpawnEffect"] { next.push(field(EFFECTS, effect, name)) }
    let behavior = field(EFFECTS, effect, "Behavior");
    if !behavior.is_empty() {
        let seconds = field(BEHAVIORS, &behavior, "Duration").parse().unwrap_or(0.0);
        w.puts.entry(behavior.clone()).and_modify(|p| p.1.retain(|n| needs.contains(n))).or_insert_with(|| (seconds, needs.clone()));
        next.extend(sets_off(&behavior));
    }
    let unit = Some(field(EFFECTS, effect, "SpawnUnit")).filter(|u| !u.is_empty()).or_else(|| list(EFFECTS, effect, "SpawnUnit", "").pop());
    if let Some(unit) = unit {
        for b in list(UNITS, &unit, "BehaviorArray", ".Link").into_iter().chain(given(&field(EFFECTS, effect, "SpawnEffect"), 0)) {
            w.lasts = w.lasts.max(field(BEHAVIORS, &b, "Duration").parse().unwrap_or(0.0));
            next.extend(sets_off(&b));
        }
        for weapon in list(UNITS, &unit, "WeaponArray", ".Link") { next.push(field(WEAPONS, &weapon, "Effect")) }
        for ability in list(UNITS, &unit, "AbilArray", ".Link") { next.extend((0..4).map(|k| field(ABILITIES, &ability, &format!("Effect[{k}]")))) }
    }
    for e in next { follow(&e, &needs, depth + 1, w) }
}
/// The effects a behavior sets off.
unsafe fn sets_off(behavior: &str) -> Vec<String> {
    let mut all: Vec<String> = ["InitialEffect", "PeriodicEffect", "FinalEffect", "ExpireEffect", "RefreshEffect", "EnableEffect", "DisableEffect", "CancelEffect", "DamageResponse.Handled"].iter().map(|name| field(BEHAVIORS, behavior, name)).collect();
    for (name, part) in [("AtMaxEvents", ".Effect"), ("ConditionalEvents", ".Event.Effect")] { all.extend(list(BEHAVIORS, behavior, name, part)) }
    all
}
/// The behaviors an effect that is done to a new unit gives it.
unsafe fn given(effect: &str, depth: u32) -> Vec<String> {
    if effect.is_empty() || depth > 3 { return Vec::new() }
    let own = field(EFFECTS, effect, "Behavior");
    let mut all: Vec<String> = (!own.is_empty()).then_some(own).into_iter().collect();
    for e in list(EFFECTS, effect, "EffectArray", "") { all.extend(given(&e, depth + 1)) }
    all
}
fn quoted(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) }
fn quoted_all(all: &[String]) -> String { format!("[{}]", all.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(",")) }

/// The match is over: nothing that is asked now can change it.
pub unsafe fn finish() {
    let Some(mut c) = (*std::ptr::addr_of_mut!(COMBAT)).take() else { return };
    // nothing was played: there is no match to tell of
    if c.file.take().is_some() && fights() { data(&c) }
}
unsafe fn data(c: &Combat) {
    let began = std::time::Instant::now();
    let mut behaviors = Vec::new();
    for b in entries(0x70) {
        let has: Vec<String> = CATEGORIES.iter().filter(|k| field(BEHAVIORS, &b, &format!("BehaviorCategories[{k}]")) == "1").map(|k| (*k).to_owned()).collect();
        if !has.is_empty() { behaviors.push(format!("{}:{}", quoted(&b), quoted_all(&has))) }
    }
    let catalog = r64(r64(img(0x3388b18)) + 8 * (UNITS + 1));
    let kinds: Vec<String> = (0..r32(catalog + 0x90) as u64).map(|k| r64(r64(catalog + 0xa0) + 8 * k))
        .filter(|link| c.types.contains(&(r16(link + 0x40) as u32))).map(|link| name_of(link)).filter(|n| !n.is_empty()).collect();
    let units: Vec<String> = kinds.iter().map(|k| {
        let is: Vec<String> = ATTRIBUTES.iter().filter(|a| field(UNITS, k, &format!("Attributes[{a}]")) == "1").map(|a| (*a).to_owned()).collect();
        let number = |f: &str| unsafe { field(UNITS, k, f).parse::<f32>().unwrap_or(0.0) };
        let ranges = list(UNITS, k, "WeaponArray", ".Link").iter().map(|w| unsafe { field(WEAPONS, w, "Range").parse::<f32>().unwrap_or(0.0) }).fold(0.0, f32::max);
        format!("{}:{{\"is\":{},\"radius\":{},\"inner\":{},\"sight\":{},\"speed\":{},\"weapon\":{ranges},\"energy\":{},\"energy_regen\":{}}}", quoted(k), quoted_all(&is),
            number("Radius"), number("InnerRadius"), number("Sight"), number("Speed"), number("EnergyMax"), number("EnergyRegenRate"))
    }).collect();
    let mut roles = Vec::new();
    for h in entries(8 * (HEROES + 1)) {
        let (unit, role) = (field(HEROES, &h, "Unit"), field(HEROES, &h, "ExpandedRole"));
        if kinds.contains(&unit) { roles.push(format!("{}:{}", quoted(&unit), quoted(&role))) }
    }
    let missiles: Vec<String> = kinds.iter().filter(|k| field(UNITS, k, "FlagArray[Missile]") == "1").cloned().collect();
    let faces: Vec<(String, String)> = c.effects.iter().map(|e| (e.clone(), field(EFFECTS, e, "SourceButtonFace"))).collect();
    let mut abilities = Vec::new();
    // PLAY_NUMBERS=1: of all heroes the game has, and the balance's numbers beside it (`numbers`): for two versions side by side
    let every = std::env::var("PLAY_NUMBERS").is_ok_and(|v| v == "1");
    let mut heroes = Vec::new();
    let mut named: BTreeSet<String> = kinds.iter().filter(|k| field(UNITS, k, "Attributes[Heroic]").starts_with('1')).cloned().collect();
    if every { for h in entries(8 * (HEROES + 1)) {
        let unit = field(HEROES, &h, "Unit");
        if unit.is_empty() || class(UNITS, &unit) == 0 && field(UNITS, &unit, "LifeMax").is_empty() { continue }
        let part = |k: u32, name: &str| field(HEROES, &h, &format!("TalentTreeArray[{k}].{name}"));
        let talents: Vec<String> = (0..count(HEROES, &h, "TalentTreeArray")).map(|k| format!("[{},{},{}]", part(k, "Tier").parse::<u32>().unwrap_or(0), part(k, "Column").parse::<u32>().unwrap_or(0), quoted(&part(k, "Talent")))).collect();
        heroes.push(format!("{}:{{\"unit\":{},\"talents\":[{}]}}", quoted(&h), quoted(&unit), talents.join(",")));
        named.insert(unit);
    } }
    for kind in &named {
        const LAYOUT: &str = "CardLayouts[0].LayoutButtons";
        let buttons = count(UNITS, kind, LAYOUT);
        for k in 0..buttons {
            let part = |p: &str| field(UNITS, kind, &format!("{LAYOUT}[{k}]{p}"));
            let (slot, command) = (part(".Slot"), part(".AbilCmd"));
            let ability = command.split(',').next().unwrap_or("").to_owned();
            if ability.is_empty() { continue }
            let mut w = Walk::default();
            for e in (0..4).map(|k| unsafe { field(ABILITIES, &ability, &format!("Effect[{k}]")) }) { follow(&e, &[], 0, &mut w) }
            // an effect names its button itself: so the game knows whose damage or healing it is, also when a script sets it off
            let face = part(".Face");
            if !face.is_empty() { for (e, _) in faces.iter().filter(|f| f.1 == face) { w.found.entry(e.clone()).or_default(); } }
            let Walk { found, puts, radius, lasts } = w;
            let range = field(ABILITIES, &ability, "Range[0]").parse::<f32>().unwrap_or(0.0);
            let effects: Vec<String> = found.iter().map(|(e, needs)| format!("{}:{}", quoted(e), quoted_all(needs))).collect();
            abilities.push(format!("{{\"unit\":{},\"slot\":{},\"ability\":{},\"class\":{},\"cooldown\":{},\"charge\":{},\"range\":{range},\"radius\":{radius},\"lasts\":{lasts},\"behaviors\":{{{}}},\"effects\":{{{}}}}}",
                quoted(kind), quoted(&slot), quoted(&ability), class(ABILITIES, &ability), quoted(&field(ABILITIES, &ability, "Cost[0].Cooldown.Link")), quoted(&field(ABILITIES, &ability, "Cost[0].Charge.Link")), puts.iter().map(|(b, (s, needs))| format!("{}:[{s},{}]", quoted(b), quoted_all(needs))).collect::<Vec<_>>().join(","), effects.join(",")));
        }
    }
    let mut needs = Vec::new();
    for e in &c.effects {
        let mut all = Vec::new();
        for v in list(EFFECTS, e, "ValidatorArray", "") { talents(&v, 0, &mut all) }
        if !all.is_empty() { needs.push(format!("{}:{}", quoted(e), quoted_all(&all))) }
    }
    let mut ground = Vec::new();
    for y in 0..128u64 {
        ground.push((0..128u64).map(|x| {
            let point = native(POINT, &[(2 * x + 1) << 12, (2 * y + 1) << 12]);
            let free = native(PASSABLE, &[point as u64]) & 0xff != 0;
            give_back(&[point as u64]);
            if free { '1' } else { '0' }
        }).collect::<String>());
    }
    let text = format!("{{\"units\":{{{}}},\n\"roles\":{{{}}},\n\"behaviors\":{{{}}},\n\"missiles\":{},\n\"heroes\":{{{}}},\n\"abilities\":[{}],\n\"effect_talents\":{{{}}},\n\"ground\":{}}}\n", units.join(",\n"), roles.join(","), behaviors.join(","), quoted_all(&missiles), heroes.join(",\n"), abilities.join(",\n"), needs.join(","), quoted_all(&ground));
    if every { numbers(&c.path) }
    println!("the data of the match in {:.1} s", began.elapsed().as_secs_f32());
    std::fs::write(format!("{}.catalog.json", c.path), text).expect("the data of the match");
}
const POINT: u32 = 0x20641c0;

/// The numbers of the balance as the engine has them, before any talent: `family<tab>entry<tab>field<tab>value`, one a line.
unsafe fn numbers(path: &str) {
    const OF: [(&str, u64, &[&str], &[(&str, &str)]); 5] = [
        ("unit", UNITS, &["LifeMax", "LifeRegenRate", "EnergyMax", "EnergyRegenRate", "ShieldsMax", "Speed", "Radius", "InnerRadius", "Sight", "KillXP"], &[]),
        ("weapon", WEAPONS, &["Range", "Period", "DamagePoint", "Backswing"], &[]),
        ("ability", ABILITIES, &["Range[0]", "Arc", "CastIntroTime", "CastOutroTime", "FinishTime", "Cost[0].Vital[Energy]", "Cost[0].Vital[Life]", "Cost[0].Cooldown.TimeUse", "Cost[0].Charge.CountMax", "Cost[0].Charge.CountUse", "Cost[0].Charge.TimeUse"], &[]),
        ("behavior", BEHAVIORS, &["Duration", "Period", "PeriodCount", "MaxStackCount", "Modification.UnifiedMoveSpeedFactor", "Modification.AdditiveAttackSpeedFactor", "Modification.DamageDealtFraction[Ability]", "Modification.DamageDealtFraction[Basic]", "Modification.VitalMaxArray[Life]", "Modification.VitalMaxFractionArray[Life]",
            "Modification.VitalRegenArray[Life]", "Modification.VitalRegenArray[Energy]", "Modification.HealDealtAdditiveMultiplier[Life]", "ArmorModification.AllArmorBonus", "ArmorModification.ArmorSet[Hero].ArmorMitigationTable[Ability]", "ArmorModification.ArmorSet[Hero].ArmorMitigationTable[Basic]", "DamageResponse.ModifyFraction", "DamageResponse.ModifyLimit"], &[]),
        ("effect", EFFECTS, &["Amount", "AttributeFactor[Heroic]", "AttributeFactor[Structure]", "AttributeFactor[Minion]", "AttributeFactor[Creep]", "AttributeFactor[Merc]", "PeriodCount", "InitialDelay", "ExpireDelay", "RechargeVitalRate", "RechargeVitalFraction", "VitalArray[Life].Change", "VitalArray[Life].ChangeFraction", "VitalArray[Energy].Change", "LeechFraction[Life]", "Chance", "Duration", "Count", "Cost[0].CooldownTimeUse", "MultiplicativeModifierArray[0].Modifier"],
            &[("AreaArray", ".Radius"), ("AreaArray", ".RectangleWidth"), ("AreaArray", ".RectangleHeight"), ("AreaArray", ".Arc"), ("PeriodicPeriodArray", "")]),
    ];
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut out = String::new();
        for (family, catalog, fields, lists) in OF {
            for e in entries(8 * (catalog + 1)) {
                let mut tell = |f: &str, v: &str| if !matches!(v, "" | "0" | "0.0" | "0.0000") { out.push_str(&format!("{family}\t{e}\t{f}\t{v}\n")) };
                for f in fields { tell(f, &field(catalog, &e, f)) }
                for (name, part) in lists { let all = list(catalog, &e, name, part); if all.iter().any(|v| v != "0") { tell(&format!("{name}{part}"), &all.join(",")) } }
            }
        }
        std::fs::write(format!("{path}.numbers.tsv"), out).expect("the numbers of the data");
    });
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
