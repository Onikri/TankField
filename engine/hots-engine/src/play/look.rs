//! What the client's window asks the engine about the match it shows: which units there are, what lies under a point of the picture, what
//! the game's data says. Answered on the engine's thread between two pictures (`answer`, called by surface.rs); nothing here changes the match.
//!
//! Where it comes from. The ground: the minimap's frame of the camera, 0x7f08d0: the camera 0x6a4af0() with its matrices at +0x50 and +0x90,
//! the corners of what it sees 0xc99cb0(view, projection, 8 points: 4 near, 4 far), and the ground a ray meets 0x7ef1d0(ray, point, 1), the
//! ray being its start, its direction of length 1 and its length. The units: 0x74cb90(world, rectangle, tags, how many at most), the
//! selection by a frame drawn with the mouse; the world is what 0x664300 is called with, +0x248 of the interface (screen.rs).
//! The data: the script's own CatalogFieldValueGet and its like (addresses: galaxy-abi-98785.json with galaxy_vm_natives.rs).
use super::super::{call, hsim, unit_types, units, LOOP};
use super::Shared;
use crate::rt::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
#[path = "land.rs"]
mod land;

#[derive(Clone, Copy, Debug)]
pub struct Unit {
    pub tag: u32, pub kind: u32, pub player: u8, pub at: [f32; 2], pub height: f32,
    pub life: f32, pub life_max: f32, pub energy: f32, pub energy_max: f32,
    /// As the game's own UnitIsAlive (0x2053770) tells it: a dead hero lies there with life of its own.
    pub alive: bool,
    /// The game lets one aim at it (0x20b0760 makes no order on a unit without this). A hero can have a second unit that is kept out of the
    /// match, whole and at the same place: the pilot in her machine.
    pub in_play: bool,
}
#[derive(Clone, Debug)]
pub enum Ask {
    /// What is under this point of the picture, in its pixels.
    Under([f32; 2]),
    /// The value of a field: catalog, entry, field ("CardLayouts[0].LayoutButtons[3].Face").
    Field(u32, String, String),
    /// How many values a field has.
    Count(u32, String, String),
    /// The class of an entry (c_classIdC...).
    Class(u32, String),
    /// All entries of a catalog.
    Entries(u32),
    /// What is upon a unit (conditions.rs, `told`): a line for each behavior.
    Upon(u32),
    /// The behaviors of the data that a unit can get, `many` from this one on (from 1), and which of these categories they are in (conditions.rs,
    /// `catalog`). The first line is how many there are in all.
    Conditions { from: u32, many: u32, of: Vec<String> },
    /// A text of the game in its language ("Button/Name/...").
    Text(String),
    /// Name and description of a button as the game's tooltip has them, with the numbers for this player (told.rs).
    Tooltip { button: String, player: u8 },
    /// A press into the table of the key Tab at this place of the picture; the answer is a text: what it hit.
    Press([f32; 2]),
    /// The talents of a hero (its name in the data).
    Tree(String),
    /// What the game counts for its players (galaxy: PlayerScoreValueGetAsFixed): the player and the value's name, "HeroDamage", "Healing",
    /// "Deaths". The answer is a list of numbers.
    Scores(Vec<(u8, String)>),
    /// A click there: what an order of this player with the ability (none: the right click) would go to by the game's own choice (aim.rs).
    /// The interface marks it, or says why it cannot be.
    Click { at: [f32; 2], player: u8, ability: String, index: u8 },
    /// How high the ground itself is at these places of the world, without a trace in the match.
    Heights(Vec<[f32; 2]>),
    /// Functions of the script by name or place, for trials (`tactics::probe`).
    Probe(String),
    /// How a hero's unit stands: `buttons` ability and index, `talents` those to look for.
    State { unit: u32, player: u8, buttons: Vec<(String, u8)>, talents: Vec<String> },
    /// The bones and the clips of a unit's model (anim.rs).
    Skeleton(u32),
    /// Who plays which animation of one's own.
    Animated,
    /// The links of the skin and the mount a player's hero wears ("Default": the plain skin). The answer is a list of the two, empty without a hero.
    Worn(u8),
    /// Where one can walk now, with all that stands there: the manager's mesh of the ways as `NavMesh::load_live_bytes` (hots-replay-core) takes it.
    Paths,
    /// What one sees over (docs/handover/vision-los.md): the bounds, four u32; the heights of the ground, a byte a cell; the bushes, a bit a cell;
    /// the cells no higher than each of the eight levels; and those that bar the view at each.
    Sights,
    /// The ground that is seen, higher by so much than the map's file has it at these corners (land.rs). The answer is a byte, 0: there is no such.
    Raise { corner: [u32; 2], size: [u32; 2], up: Arc<Vec<f32>> },
    /// Its paint, all of it.
    Paint { wide: u32, points: Arc<Vec<u32>>, squares: Vec<[u32; 4]> },
}
#[derive(Clone, Debug)]
pub enum Answer { Bytes(Vec<u8>), Skeleton(Option<super::super::anim::Skeleton>), Animated(Vec<(u32, String)>), Heights(Vec<f32>), Click(Result<super::super::live::Target, String>), Tooltip { name: String, text: String }, Tree(Vec<Talent>), State(State), Under { ground: Option<[f32; 3]>, units: Vec<u32> }, Text(String), Number(i32), List(Vec<String>) }
#[derive(Default)]
pub struct Talk { asks: Mutex<Vec<(u64, Ask)>>, answers: Mutex<HashMap<u64, Answer>>, seen: Mutex<Seen>, cameras: Mutex<super::camera::Cameras>, layout: Mutex<Layout>, pointer: Mutex<Option<[f32; 2]>>, aim: Mutex<Option<super::super::aim::Aim>>, aim_over: Mutex<Option<super::super::aim::Aim>>, keys: Mutex<String> }
#[derive(Clone, Default)]
pub struct Seen {
    pub at: u32, pub units: Arc<Vec<Unit>>, pub kinds: Arc<HashMap<u32, String>>,
    /// By player: the unit he is in the match with (tactics.rs, `fighter`), 0: none.
    pub heroes: [u32; 11],
}

/// The engine's minimap: where it is, and what of the world it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Map {
    /// Left, bottom, width, height in the world.
    pub world: [f32; 4],
    /// Left, top, right, bottom of that world, in pixels of the whole picture.
    pub place: [f32; 4],
    /// The corner of the minimap's own picture there and how much larger that is, when it has one: then the whole picture is without it.
    pub apart: Option<([f32; 2], f32)>,
}
/// How the interface lies on the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub map: Option<Map>,
    /// The lower edge of the portraits at the top, in pixels; 0: there are none.
    pub portraits: f32,
    /// How far the game's own clock (`clock`) is from the time since the match's first loop, in seconds; none while it stands at 00:00.
    pub clock: Option<f32>,
    /// The panel of the hero the interface looks at (Command::Watch).
    pub hero: Option<super::super::watched::Panel>,
    /// Where the interface shows the players' talents.
    pub talents: Vec<super::super::watched::Cell>,
    /// The table of the key Tab when it is open.
    pub table: Option<[f32; 4]>,
    /// The frame of the interface whose hint is shown.
    pub over: String,
}
/// The game's clock in seconds, as the script's libUIUI_gf_HeroesGameTime (uilib.galaxy:1041) has it for the label at the top: what is left
/// of the timer the gates open by, below 0; after that the game's timer. The function is not called, a trigger run leaves a trace: its code
/// says where the two timers stand (galaxy_vm.rs: 09 reads a global, 43 calls a native, 41 a function of the script, 02 is a number).
unsafe fn clock() -> Option<f32> {
    const NAME: &[u8] = b"libUIUI_gf_HeroesGameTime";
    static mut AT: usize = 0;
    let (table, count) = (r64(img(0x3b8c5d8)), native(0x1fed3b0, &[]) as usize);
    let record = |k: usize| r64(table + 8 * k as u64);
    let is = |k: &usize| { let r = record(*k); r != 0 && r64(r + 0x28) != 0 && std::ffi::CStr::from_ptr(r64(r + 0x28) as *const i8).to_bytes() == NAME };
    let number = |x: u32| x as i32 as f32 / 4096.0;
    if table == 0 { return None }
    if AT >= count || !is(&AT) { AT = (0..count).find(is)? }
    let code = |k: usize| std::slice::from_raw_parts((img(0x3b8c930) + r32(record(k) + 8) as u64) as *const u8, 47);
    let c = code(AT);
    let form = [(0, 0x09), (4, 0x43), (7, 0x02), (12, 0x55), (20, 0x09), (24, 0x43), (27, 0x2d), (28, 0x45), (29, 0x09), (33, 0x43), (36, 0x41), (39, 0x02), (44, 0x2d), (45, 0x25), (46, 0x45)];
    if form.iter().any(|(k, b)| c[*k] != *b) || c[1..4] != c[21..24] { return None }
    let global = |b: &[u8]| r32(img(0x3d0c930) + u32::from_le_bytes([b[0], b[1], b[2], 0]) as u64);
    let (gates, game) = (global(&c[1..4]), global(&c[30..33]));
    let timer = |handle: u32| { let slot = r64(img(0x4020980)) + 16 * (handle as u16) as u64; r16(slot + 6) as u8 == 0x13 && r64(slot + 8) != 0 };
    if !timer(gates) || !timer(game) { return None }
    let left = number(native(0xc299d0, &[gates as u64])); // TimerGetRemaining
    if left > 0.0 { return Some(-left) }
    let gone = number(native(0xc298e0, &[game as u64])); // TimerGetElapsed
    if gone == 0.0 { return None } // neither goes yet: the game shows 00:00
    let minutes = code(u16::from_le_bytes([c[37], c[38]]) as usize); // libSprt_gf_DebugGameTimeDelta: returns a global
    let minutes = if minutes[0] == 0x07 && minutes[4] == 0x45 { number(global(&minutes[1..4])) } else { return None };
    Some(gone + 60.0 * minutes)
}

fn open<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
impl Talk {
    /// Another match: its clock is not that of the last one.
    pub fn forget_the_clock(&self) { open(&self.layout).clock = None }
    /// The number of the question; `told` has the answer after one of the next pictures.
    pub fn ask(&self, what: Ask) -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        open(&self.asks).push((n, what));
        n
    }
    pub fn told(&self, ask: u64) -> Option<Answer> { open(&self.answers).remove(&ask) }
    pub fn seen(&self) -> Seen { open(&self.seen).clone() }
    /// Where the pointer is over the picture, in its pixels: the interface shows its hints there. None: elsewhere.
    pub fn point(&self, at: Option<[f32; 2]>) { *open(&self.pointer) = at }
    /// The ability that waits for its aim: the interface shows its reach, its shape and what it would hit under the pointer.
    pub fn aim(&self, with: Option<super::super::aim::Aim>) { *open(&self.aim) = with }
    /// What the interface did not take or has ended.
    pub fn aim_over(&self) -> Option<super::super::aim::Aim> { open(&self.aim_over).take() }
    /// The hotkeys of the client, in the text the game keeps a set in: the interface names them on its buttons.
    pub fn keys(&self, text: String) { *open(&self.keys) = text }
    pub fn cameras(&self) -> super::camera::Cameras { *open(&self.cameras) }
    pub fn layout(&self) -> Layout { open(&self.layout).clone() }
}

const FIELD: u32 = 0x2080d10;
const SCORE: u32 = 0x20c0ed0; // player, value; fixed
const COUNT: u32 = 0x2080b90;
const CLASS: u32 = 0x207f260;
const ENTRIES: u32 = 0x207f5e0;
const ENTRY: u32 = 0x207f6c0;
const ANY: u64 = 16; // c_playerAny
unsafe fn handle(s: &str) -> u64 { let z = format!("{s}\0"); call(Target::Rva(0x1ff6b90), &[z.as_ptr() as u64]) as u32 as u64 }
/// The characters a script's string stands for, as StringLength (0x2068f50) finds them.
unsafe fn string(handle: u32) -> String {
    let mut object = 0u64;
    call(Target::Rva(0x1ff6c20), &[handle as u64, &mut object as *mut u64 as u64]);
    if object == 0 { return String::new() }
    let at = object + 0x18;
    let (n, p) = (r32(at) >> 2, if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 });
    let out = String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, n as usize)).into_owned();
    call(Target::Address(r64(r64(object) + 0x18)), &[object, r64(object)]);
    out
}
/// A text of the game in its language: StringExternal(key) puts it into the scripts' table 0x4020980 (16 bytes each: +6 the kind, 0x12
/// a text, +8 the object), read as TextFind 0x206abc0 does.
unsafe fn text(key: &str) -> String {
    let slot = r64(img(0x4020980)) + (native(0x2068ca0, &[handle(key)]) as u16 as u64) * 16;
    let object = r64(slot + 8);
    if r8(slot + 6) != 0x12 || object == 0 { return String::new() }
    let at = object + 0x10;
    let (n, p) = (r32(at) >> 2, if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 });
    String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, n as usize)).into_owned()
}
unsafe fn native(rva: u32, args: &[u64]) -> u32 { call(Target::Rva(rva), args) as u32 }

/// The camera's corners: near 0..4, far 4..8.
unsafe fn corners() -> Option<(u64, [[f32; 3]; 8])> {
    let camera = call(Target::Rva(0x6a4af0), &[]);
    if camera == 0 { return None }
    let mut c = [[0f32; 3]; 8];
    call(Target::Rva(0xc99cb0), &[camera + 0x50, camera + 0x90, c.as_mut_ptr() as u64]);
    Some((camera, c))
}
/// Where a point of the world is seen: -1..1 to the right and up (row vectors, as the engine multiplies: 0x1f1ec10(out, view, projection)).
unsafe fn seen_at(camera: u64, p: [f32; 3]) -> [f32; 2] {
    let by = |m: u64, v: [f32; 4]| -> [f32; 4] { std::array::from_fn(|k| (0..4).map(|r| v[r] * rd::<f32>(m + 16 * r as u64 + 4 * k as u64)).sum()) };
    let q = by(camera + 0x90, by(camera + 0x50, [p[0], p[1], p[2], 1.0]));
    [q[0] / q[3], q[1] / q[3]]
}
unsafe fn ground(at: [f32; 2], size: (u32, u32)) -> Option<[f32; 3]> {
    let (camera, c) = corners()?;
    let want = [2.0 * at[0] / size.0 as f32 - 1.0, 1.0 - 2.0 * at[1] / size.1 as f32];
    // which corner is which, by where it is seen; between them everything on the near and on the far plane is linear
    let place = |x: f32, y: f32, from: usize| (from..from + 4).map(|k| (k, seen_at(camera, c[k]))).find(|(_, s)| s[0] * x > 0.0 && s[1] * y > 0.0).map(|(k, _)| c[k]);
    let on = |from: usize| -> Option<[f32; 3]> {
        let (a, b, d) = (place(-1.0, -1.0, from)?, place(1.0, -1.0, from)?, place(-1.0, 1.0, from)?);
        let (u, v) = ((want[0] + 1.0) / 2.0, (want[1] + 1.0) / 2.0);
        Some(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (d[k] - a[k]) * v))
    };
    let (near, far) = (on(0)?, on(4)?);
    let way: [f32; 3] = std::array::from_fn(|k| far[k] - near[k]);
    let length = way.iter().map(|x| x * x).sum::<f32>().sqrt();
    let ray = [near[0], near[1], near[2], way[0] / length, way[1] / length, way[2] / length, length];
    let mut out = [0f32; 3];
    (call(Target::Rva(0x7ef1d0), &[ray.as_ptr() as u64, out.as_mut_ptr() as u64, 1, 0]) as u8 != 0).then_some(out)
}
unsafe fn units_at(at: [f32; 2]) -> Vec<u32> {
    let interface = r64(img(0x338b2e8));
    let world = if interface == 0 { 0 } else { r64(interface + 0x248) };
    if world == 0 { return Vec::new() }
    let (x, y) = (at[0] as i32, at[1] as i32);
    let (rectangle, mut tags) = ([x, y, x + 1, y + 1], [0u32; 16]);
    let n = call(Target::Rva(0x74cb90), &[world, rectangle.as_ptr() as u64, tags.as_mut_ptr() as u64, tags.len() as u64]) as u32;
    tags[..(n as usize).min(tags.len())].to_vec()
}

/// Where the units stood at the last two loops, and where they faced (radians from +x to +y). A unit keeps
/// that in 32768 parts of a turn from -y on: UnitGetFacing, 0x204fac0, makes degrees of it.
static mut STOOD: (u32, BTreeMap<u32, [f32; 3]>, BTreeMap<u32, [f32; 3]>) = (u32::MAX, BTreeMap::new(), BTreeMap::new());
/// Where a unit is drawn: `PART` of the way from the loop before to this one.
pub unsafe fn drawn_at(tag: u32) -> Option<[f32; 2]> { drawn_as(tag).map(|x| x.0) }
/// The same with where it faces.
pub(crate) unsafe fn drawn_as(tag: u32) -> Option<([f32; 2], f32)> {
    let (at, before, now) = &mut *std::ptr::addr_of_mut!(STOOD);
    if *at != LOOP {
        let f = |x: i32| x as f32 / 4096.0;
        let stand = units(r32(img(0x3366118))).chunks_exact(hsim::UnitRecord::SIZE).map(|b| { let u = hsim::UnitRecord::from_bytes(b.try_into().unwrap()); (u.tag, [f(u.x), f(u.y), u.facing as f32 * (std::f32::consts::TAU / 32768.0) - std::f32::consts::FRAC_PI_2]) }).collect();
        *before = std::mem::replace(now, stand);
        if at.wrapping_add(1) != LOOP { before.clear() }
        *at = LOOP;
    }
    let to = *now.get(&tag)?;
    let from = *before.get(&tag).unwrap_or(&to);
    let turn = std::f32::consts::TAU;
    let turned = (to[2] - from[2] + turn / 2.0).rem_euclid(turn) - turn / 2.0;
    Some((std::array::from_fn(|k| from[k] + (to[k] - from[k]) * super::PART), from[2] + turned * super::PART))
}
/// A talent of a hero, as the hero's data has it: the tier and the place in it, both from 1.
#[derive(Clone, Debug, Default)]
pub struct Talent { pub name: String, /// in TalentTreeArray
    pub index: u32, pub tier: u8, pub column: u8, /// the hero's level the tier opens at
    pub level: u8, pub face: String, pub icon: String }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ready { /// the game would show the button now; it can be pressed; there is enough mana and the like for it
    pub shown: bool, pub enabled: bool, pub paid: bool, /// seconds till it can be used again
    pub cooldown: f32, /// how long that is from its beginning on, 0: it is not running
    pub whole: f32, /// what is left, and how many there can be
    pub charges: Option<(i32, i32)> }
#[derive(Clone, Debug, Default)]
pub struct State { /// whom the player leads (what the game has him select), and of those the ones whose buttons are shown
    pub led: Vec<u32>, pub front: Vec<u32>, pub level: i32, pub buttons: Vec<Ready>, /// those of the asked talents the player has
    pub talents: Vec<String>, /// the player's groups that can be called now, by their number, and who is in them (groups.rs)
    pub groups: Vec<super::super::groups::Group> }
unsafe fn field(catalog: u64, entry: &str, name: &str) -> String { string(native(FIELD, &[catalog, handle(entry), handle(name), ANY])) }
const ABILITIES: u64 = 0; const BUTTONS: u64 = 16; const HEROES: u64 = 40; const TALENTS: u64 = 71; // c_gameCatalog...
unsafe fn tree(hero: &str) -> Vec<Talent> {
    (0..native(COUNT, &[HEROES, handle(hero), handle("TalentTreeArray"), ANY])).filter_map(|k| {
        let part = |name: &str| field(HEROES, hero, &format!("TalentTreeArray[{k}].{name}"));
        let (name, tier, column) = (part("Talent"), part("Tier").parse::<u8>().ok()?, part("Column").parse().ok()?);
        let face = field(TALENTS, &name, "Face");
        let level = field(HEROES, hero, &format!("TalentTierArray[{}].Level", tier.checked_sub(1)?)).parse().unwrap_or(0);
        Some(Talent { icon: field(BUTTONS, &face, "Icon"), name, index: k, tier, column, level, face })
    }).collect()
}
pub unsafe fn tooltip(button: &str, player: u8) -> [String; 2] {
    ["Name", "Tooltip"].map(|part| { let key = field(BUTTONS, button, part); if key.is_empty() { key } else { super::super::told::plain(&text(&key), player) } })
}
/// UnitGetPropertyFixed(unit, c_unitPropLevel, current), UnitCheckAbilCmdState(unit, command, c_cmdState...: Hidden 1, Disabled 0x80,
/// NoLife 0x400, NoShields 0x800, NoEnergy 0x1000, CantSpend 0x2000), PlayerHasTalent(player, talent),
/// UnitGetCooldown(unit, link), PlayerGetCooldown(player, link) as the game's scripts ask for it (gamelib.galaxy:8152: the link of the
/// ability's first cost), UnitAbilityChargeInfo(unit, command, c_unitAbilChargeCountMax 0 / CountLeft 2).
unsafe fn state(unit: u32, player: u8, buttons: &[(String, u8)], talents: &[String]) -> State {
    let tag = unit as u64;
    let u = &tag as *const u64 as u64;
    let number = |x: u32| x as i32 as f32 / 4096.0;
    let buttons = buttons.iter().map(|(ability, index)| {
        let Ok((ability, index)) = super::super::tactics::whole(ability, *index) else { return Ready::default() };
        let (ability, index) = (&ability, &index);
        let name = field(ABILITIES, ability, "Cost[0].Cooldown.Link");
        let link = handle(&name);
        let cooldown = number(native(0x204f910, &[u, link])).max(number(native(0x20be1f0, &[player as u64, link])));
        let command = native(0x20adb30, &[handle(ability), *index as u64]) as u64; // AbilityCommand
        let charge = |what: u64| number(native(0x2047ff0, &[u, command, what])) as i32;
        let most = charge(0);
        let is = |state: u64| native(0x204ceb0, &[u, command, state]) as u8 != 0;
        Ready { shown: !is(1), enabled: !is(0x80), paid: !is(0x3c00), cooldown, whole: if cooldown > 0.0 { super::super::tactics::whole_cooldown(unit, &name).max(cooldown) } else { 0.0 }, charges: (most > 0).then(|| (charge(2), most)) }
    }).collect();
    let (led, front) = super::super::tactics::led(player);
    let hero = super::super::tactics::hero_of(player).map_or(tag, |h| h as u64);
    State { led, front, groups: super::super::groups::there_are(player), level: number(native(0x20508c0, &[&hero as *const u64 as u64, 23, 1])) as i32, buttons, talents: talents.iter().filter(|t| native(0x20bf3a0, &[player as u64, handle(t)]) as u8 != 0).cloned().collect() }
}
/// Between two pictures: the units when a loop has gone by or a command was done while the match stood, and the answers to what was asked.
pub(super) unsafe fn answer(shared: &Shared, size: (u32, u32)) {
    let talk = &shared.talk;
    static mut KNOWN: (u32, u64, u32) = (u32::MAX, 0, 0);
    let catalog = r64(r64(img(0x3388b18)) + 0x2a0);
    // another map may have its catalog in the same place of the memory, with other numbers of the units: a match that begins is asked anew
    if KNOWN.1 != catalog || LOOP < KNOWN.0 && KNOWN.0 != u32::MAX {
        let text = unit_types();
        let kinds = text.trim_matches(['{', '}']).split(", ").filter_map(|row| { let (k, v) = row.split_once(": ")?; Some((k.trim_matches('"').parse().ok()?, v.trim_matches('"').to_string())) }).collect();
        open(&talk.seen).kinds = Arc::new(kinds);
        KNOWN = (u32::MAX, catalog, 0);
    }
    let acted = super::super::tactics::ACTED;
    if (KNOWN.0, KNOWN.2) != (LOOP, acted) {
        (KNOWN.0, KNOWN.2) = (LOOP, acted);
        let f = |x: i32| x as f32 / 4096.0;
        let all = units(r32(img(0x3366118))).chunks_exact(hsim::UnitRecord::SIZE).map(|b| {
            let u = hsim::UnitRecord::from_bytes(b.try_into().unwrap());
            Unit { tag: u.tag, kind: u.type_id, player: u.player, at: [f(u.x), f(u.y)], height: f(u.z), life: f(u.life_max - u.life_damage), life_max: f(u.life_max), energy: f(u.energy), energy_max: f(u.energy_max), alive: u.flags & 0x0600 == 0, in_play: super::super::tactics::in_play(super::super::unit(u.index)) }
        }).collect();
        let heroes = std::array::from_fn(|player| super::super::tactics::fighter(player as u8).unwrap_or(0));
        let mut seen = open(&talk.seen);
        (seen.at, seen.units, seen.heroes) = (LOOP, Arc::new(all), heroes);
    }
    *open(&talk.cameras) = super::camera::cameras();
    super::super::tips::POINTER = *open(&talk.pointer);
    super::super::aim::WANTED = open(&talk.aim).clone();
    if let Some(over) = (*std::ptr::addr_of_mut!(super::super::aim::OVER)).take() { *open(&talk.aim_over) = Some(over) }
    (*std::ptr::addr_of_mut!(super::super::keys::WANTED)).clone_from(&open(&talk.keys));
    *open(&talk.layout) = Layout { clock: clock().map(|c| c - LOOP as f32 / 16.0), ..super::super::screen::layout() };
    for (n, ask) in std::mem::take(&mut *open(&talk.asks)) {
        super::super::live::told(|| format!("{ask:?}").chars().take(400).collect::<String>());
        super::super::kernel::real_ones_go_on();
        let told = tell(ask, size);
        super::super::live::told(|| format!("  = {}", format!("{told:?}").chars().take(160).collect::<String>()));
        open(&talk.answers).insert(n, told);
    }
}
unsafe fn bytes(at: u64, many: usize) -> Vec<u8> { std::slice::from_raw_parts(at as *const u8, many).to_vec() }
/// The manager 0x33aae68 (docs/handover/sim-host.md, there with the place of the image in it): its mesh B, the ground with what stands on it, at +0x24818.
unsafe fn paths() -> Vec<u8> {
    let manager = r64(img(0x33aae68));
    if manager == 0 { return Vec::new() }
    let mesh = manager + 0x24818;
    // room for 0x1000 corners and 0x2000 triangles, so many of them in use
    let (corners, triangles) = (r32(mesh + 8).min(0x1000) as usize, r32(mesh + 0xc).min(0x2000) as usize);
    [bytes(mesh, 0x10), bytes(mesh + 0x10, 4 * corners), bytes(mesh + 0x4010, 16 * triangles), bytes(mesh + 0x24010, 0x400)].concat()
}
/// The map object 0x2f3d630 and the vision object, whose place is kept in two halves as 0x9afe70 reads them.
unsafe fn sights() -> Vec<u8> {
    let map = img(0x2f3d630);
    let low = (!r32(img(0x35c7980))).wrapping_add(r32(img(0x32c5898)));
    let high = !r32(img(0x35c7984)).wrapping_sub(r32(img(0x32c2fe0)));
    let vision = u64::from(high) << 32 | u64::from(low);
    if vision == 0 { return Vec::new() }
    [bytes(map + 0x20020, 0x10), bytes(map + 0x20030, 0x10000), bytes(map + 0x30030, 0x2000), bytes(vision + 0x400d0, 0x10000), bytes(vision + 0x500d0, 0x10000)].concat()
}
/// The answer to a question; `size` is that of the picture.
pub unsafe fn tell(ask: Ask, size: (u32, u32)) -> Answer {
        match ask {
            Ask::Under(at) => Answer::Under { ground: ground(at, size), units: units_at(at) },
            Ask::Field(c, e, f) => Answer::Text(string(native(FIELD, &[c as u64, handle(&e), handle(&f), ANY]))),
            Ask::Count(c, e, f) => Answer::Number(native(COUNT, &[c as u64, handle(&e), handle(&f), ANY]) as i32),
            Ask::Class(c, e) => Answer::Number(native(CLASS, &[c as u64, handle(&e)]) as i32),
            Ask::Entries(c) => Answer::List((1..=native(ENTRIES, &[c as u64])).map(|k| string(native(ENTRY, &[c as u64, k as u64]))).collect()),
            Ask::Upon(unit) => Answer::List(super::super::tactics::conditions::told(unit)),
            Ask::Conditions { from, many, of } => Answer::List([super::super::tactics::conditions::many().to_string()].into_iter().chain(super::super::tactics::conditions::catalog(from, many, &of)).collect()),
            Ask::Text(t) => Answer::Text(text(&t)),
            Ask::Tooltip { button, player } => { let [name, text] = tooltip(&button, player); Answer::Tooltip { name, text } }
            Ask::Click { at, player, ability, index } => Answer::Click(super::super::aim::click(at, player, &ability, index, true)),
            Ask::Press(at) => Answer::Text(super::super::tips::press(at).to_string()),
            Ask::Tree(hero) => Answer::Tree(tree(&hero)),
            Ask::Scores(of) => Answer::List(of.iter().map(|(player, value)| (native(SCORE, &[*player as u64, handle(value)]) as i32 as f32 / 4096.0).to_string()).collect()),
            Ask::Probe(line) => Answer::List(super::super::tactics::probe(&line)),
            Ask::Skeleton(unit) => Answer::Skeleton(super::super::anim::skeleton(unit)),
            Ask::Animated => Answer::Animated(super::super::anim::now()),
            Ask::Worn(player) => Answer::List(super::super::tactics::worn(player).map_or(Vec::new(), |(skin, mount)| vec![skin, mount])),
            Ask::Paths => Answer::Bytes(paths()),
            Ask::Sights => Answer::Bytes(sights()),
            Ask::Raise { corner, size, up } => Answer::Bytes(vec![land::raise(corner, size, &up).into()]),
            Ask::Paint { wide, points, squares } => Answer::Bytes(vec![land::paint(wide, &points, &squares).into()]),
            Ask::Heights(places) => Answer::Heights(super::super::tactics::heights(&places)),
            Ask::State { unit, player, buttons, talents } => Answer::State(state(unit, player, &buttons, &talents)),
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
