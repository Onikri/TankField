//! Aiming as the game's own client does it. The interface has a mode for it: it asks what an ability can be aimed at, shows the circle of its
//! reach, its shape on the ground and the unit under the pointer (the data's actors hear Abil.*.TargetOn), and marks where a click went. Here
//! that mode is begun and ended for the client, with its pointer; the order itself goes the way of the others (tactics.rs).
//!
//! An order as the interface holds it (0xd8 bytes, 0x746ca0 makes an empty one): the order itself (+0: ability, index, +0xa player, +0xc flags,
//! +0x10 target, +0x38 the second place of a drawn one), +0x50 its units (none: the interface's selection), +0x58 why it is not taken
//! (0, 1: it is), +0xd4 whether it is. 0x751180(world, ray, order, 3) finds its target as a click does: of the units the ray meets those
//! the ability takes, by the player's relation to them, or the ground. 0x74f130 is the right click, 0x73e460 begins the mode, 0x747c60 moves
//! the pointer in it, 0x73e410 ends it. All of them ask who plays here and what he has selected; in a replay that is nobody, so for the time
//! of a call it is the player whose hero is led.
use super::{call, screen, tactics, watched};
use crate::rt::{Target as Place, *};
use super::live::Target;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

const EMPTY: u32 = 0x746ca0; // order
const COPY: u32 = 0x6d2470; // order, from
const COPY_ALL: u32 = 0x73dbd0; // the same with what the interface adds
const LET_GO: u32 = 0x202acb0; // an order's references
const CAMERA: u32 = 0x6a4af0;
const RAY: u32 = 0x1177800; // camera, &pixel, ray
const FIND: u32 = 0x751180; // world, ray, order, 3
const WAIT_FOR_AIM: u32 = 0x6d4e20; // &out, order: an order that is not given yet
const BEGIN: u32 = 0x73e460; // mode, &order that waits, 0
const MOVED: u32 = 0x747c60; // &(world, &pixel), &(order, ...)
const END: u32 = 0x73e410; // mode
const SITE_AT_THE_POINTER: u32 = 0x1bab480; // CActorSiteOpCursor finds its place
const POINTER_IS_AT: u32 = 0x292790; // &pixel: the system's pointer
const FORGET: u32 = 0x6d32e0; // the order that waits
const SAY_WHY: u32 = 0x6d3e60; // order, order + 0x58, &0: whether it can be given; the interface says why not
const MARK: u32 = 0x6d49a0; // order: the sign of a click on the ground or the unit
const POINT: u32 = 0x63e130; // target, &out
const UNIT_AT: u32 = 0x74ab50; // world, &pick, &pixel, &0x1e: the unit under a place, as the interface looks for it
const NOTHING_PICKED: u32 = 0x747610; // &pick (0xd8 bytes; +8 the target, +0x40 more of it)
const UNIT: u32 = 0x63d630; // &tag
const LIGHTS_UP: u32 = 0x99c1c0; // unit, for whom: whether the pointer over it is shown
const LIGHT: u32 = 0x9b48b0; // unit, on, 1: UnitHighlightLocal.*.Start / Stop for its actors
const FREE: u32 = 0x16046d0;
/// The unit that is lit, in which scene and at which loop: the scene's own place for it (+0xca04) is cleared by the search for the system's
/// pointer (0x751d80). When the match is taken back its actors are made anew, and nothing is lit.
static mut LIT: (u32, u64, u32) = (0, 0, 0);
const MODE: u64 = 0x33ab630;
const NO_MODE: u64 = 0x2f37e40;
const AIMING: u64 = 0x2f37e50;
const DRAWING: u64 = 0x2f37e60;
const SHOWN: u64 = 0x34ce4d0; // the interface's selection
const SELECTION: usize = 0x1a4;
/// A recording is shown (0x269ea0): nobody aims then.
const A_REPLAY: u32 = 0x30;
/// Whether an order can go as it is. It is what the game's own buttons go by (0x6d29d0): what is whole is given at once, for the rest the
/// interface begins to aim. The ability's own function says it (0xa27200: nothing, a place, a unit or either), not its class: the attack and
/// `move,Move` wait for a place too.
const IS_WHOLE: u32 = 0x2031c90; // order
const BY_A_PLAYER: u32 = 0x100;
const RIGHT_CLICK: u32 = 0x108;

/// What the client aims with. `pressed`: the button is down, and an ability whose aim is drawn goes on from that place.
#[derive(Clone, Debug, PartialEq)]
pub struct Aim { pub player: u8, pub ability: String, pub index: u8, pub pressed: bool }
pub static mut WANTED: Option<Aim> = None;
/// The ability the mode was begun with, and whether the interface took it.
static mut NOW: Option<(Aim, bool)> = None;
/// The interface does not take this aim (a cooldown: it has said so), or has ended it (the hero died): the client is told.
pub static mut OVER: Option<Aim> = None;

type Command = (String, u8);
/// The commands the client has asked about, in which world, and what the game says of them. Beside the other questions (look.rs), for they are
/// asked again with every picture until the answer is there.
static ASKED: Mutex<Vec<Command>> = Mutex::new(Vec::new());
static KNOWN: Mutex<BTreeMap<Command, bool>> = Mutex::new(BTreeMap::new());
fn open<T>(of: &Mutex<T>) -> MutexGuard<'_, T> { of.lock().unwrap_or_else(|e| e.into_inner()) }
/// Whether this command (as an order names it) waits for an aim. None: it is not known yet, and the engine is asked.
pub fn waits_for_an_aim(ability: &str, index: u8) -> Option<bool> {
    let command = (ability.to_owned(), index);
    let known = open(&KNOWN).get(&command).copied();
    if known.is_none() { let mut asked = open(&ASKED); if !asked.contains(&command) { asked.push(command) } }
    known
}
unsafe fn answer_what_waits() {
    static mut OF: u64 = 0;
    let Some(world) = world() else { return };
    if std::mem::replace(&mut *std::ptr::addr_of_mut!(OF), world) != world { open(&KNOWN).clear() }
    let asked = std::mem::take(&mut *open(&ASKED));
    if asked.is_empty() { return }
    tactics::quietly(|| for (ability, index) in asked {
        let mut order = Order::new();
        let Ok(plain) = tactics::plain_order(&ability, index) else { open(&KNOWN).insert((ability, index), false); continue };
        call(Place::Rva(COPY), &[order.at(), plain]);
        w32(order.at() + 0xc, BY_A_PLAYER);
        let waits = call(Place::Rva(IS_WHOLE), &[order.at()]) as u8 == 0;
        open(&KNOWN).insert((ability, index), waits);
    });
}

#[repr(C, align(16))]
struct Order([u8; 0xf0]);
impl Order {
    unsafe fn new() -> Self { let mut o = Order([0; 0xf0]); call(Place::Rva(EMPTY), &[o.at()]); o }
    fn at(&mut self) -> u64 { self.0.as_mut_ptr() as u64 }
}
impl Drop for Order { fn drop(&mut self) { unsafe { for part in [0, 0x78] { call(Place::Rva(LET_GO), &[self.0.as_mut_ptr() as u64 + part]); } } } }

unsafe fn world() -> Option<u64> {
    let interface = r64(img(screen::INTERFACE));
    let world = if interface == 0 { 0 } else { r64(interface + 0x248) };
    (world != 0).then_some(world)
}
/// For this long the player at this computer is that one, with his own selection.
unsafe fn as_player<R>(player: u8, work: impl FnOnce() -> R) -> Option<R> {
    let selected = tactics::selected(player)?;
    let eyes = watched::eyes();
    let was: (u32, [u8; 4], u32) = (r32(eyes), rd(eyes + 0xc), r32(eyes + 0x14));
    let shown: [u8; SELECTION] = rd(img(SHOWN));
    // The heroes without a person behind them are led by the one at this computer; without any user 0x6d6ac0 has nobody to ask.
    let user = tactics::who_speaks_for(player)?;
    for (k, x) in [player, user, player, user].into_iter().enumerate() { w8(eyes + 0xc + k as u64, x) }
    w32(eyes + 0x14, 1 << player);
    let key = r32(img(0x32c3850));
    w32(eyes, (was.0 ^ key) & !A_REPLAY ^ key);
    std::ptr::copy_nonoverlapping(selected.as_ptr(), img(SHOWN) as *mut u8, SELECTION);
    let done = work();
    std::ptr::copy_nonoverlapping(shown.as_ptr(), img(SHOWN) as *mut u8, SELECTION);
    for (k, x) in was.1.into_iter().enumerate() { w8(eyes + 0xc + k as u64, x) }
    w32(eyes + 0x14, was.2);
    w32(eyes, was.0);
    Some(done)
}
unsafe fn fill(order: &mut Order, player: u8, ability: &str, index: u8) -> Result<(), String> {
    if !ability.is_empty() { call(Place::Rva(COPY), &[order.at(), tactics::plain_order(ability, index)?]); }
    w8(order.at() + 0xa, player);
    w32(order.at() + 0xc, if ability.is_empty() { RIGHT_CLICK } else { BY_A_PLAYER });
    Ok(())
}

/// A click at this place of the picture, in its pixels: what the order would go to, by the game's own choice. With `mark` the interface shows
/// the click, or says why the order cannot be given.
pub unsafe fn click(at: [f32; 2], player: u8, ability: &str, index: u8, mark: bool) -> Result<Target, String> {
    let world = world().ok_or("there is no world yet")?;
    let found = as_player(player, || {
        let mut order = Order::new();
        fill(&mut order, player, ability, index)?;
        let (o, pixel, mut ray) = (order.at(), [at[0] as i32, at[1] as i32], [0f32; 8]);
        if call(Place::Rva(RAY), &[call(Place::Rva(CAMERA), &[]), pixel.as_ptr() as u64, ray.as_mut_ptr() as u64]) as u8 == 0 { return Err("beside the world".into()) }
        call(Place::Rva(FIND), &[world, ray.as_mut_ptr() as u64, o, 3]);
        let nothing = 0u64;
        let good = r8(o + 0xd4) != 0;
        if mark && !good { call(Place::Rva(SAY_WHY), &[o, o + 0x58, &nothing as *const u64 as u64]); }
        if !good { return Err(tactics::result(r32(o + 0x58))) }
        if mark { call(Place::Rva(MARK), &[o]); }
        target(o + 0x10).ok_or("no target".into())
    });
    found.unwrap_or(Err(format!("player {player} leads nobody")))
}
unsafe fn target(t: u64) -> Option<Target> {
    let is = r16(t + 0x20);
    if is & 0x40 != 0 && r32(t) != 0 { return Some(Target::Unit(r32(t))) }
    let mut p = [0i32; 4];
    (is & 0x30 != 0).then(|| { call(Place::Rva(POINT), &[t, p.as_mut_ptr() as u64]); Target::Place(std::array::from_fn(|k| p[k] as f32 / 4096.0)) })
}

/// A sign on the map. It goes among the orders (units: whose sign it is; index: which one, 0 the plain one, k + 1 for PingSelectionK; queued:
/// it was set on the small map), so that the journal and the rooms carry it as they carry those.
pub const PING: &str = "TankFieldPing";
/// STriggerPingEvent, as 0x77a300 makes it: +0x30 the place, +0x38 the unit, +0x3c whether on the small map, +0x40 which (-1: the plain one).
pub unsafe fn ping(whose: u8, at: [f32; 2], unit: u32, which: u8, small: bool) -> Result<(), String> {
    let user = tactics::who_speaks_for(whose).ok_or("there is no person in this match to send a sign")?;
    let m = call(Place::Rva(0x136f010), &[0x48]);
    std::ptr::write_bytes(m as *mut u8, 0, 0x48);
    (w64(m, img(0x2665410)), w32(m + 0x10, 0x30024), w64(m + 0x18, img(0x2665478)), w8(m + 0x28, 0x10));
    (w8(m + 0x29, user), w8(m + 0x2a, whose), w32(m + 0x2c, super::LOOP));
    for k in 0..2 { w32(m + 0x30 + 4 * k as u64, (at[k] * 4096.0).round() as i32 as u32) }
    (w32(m + 0x38, unit), w8(m + 0x3c, small as u8), w32(m + 0x40, (which as u32).wrapping_sub(1)));
    let lent: &mut Vec<(u64, u8)> = &mut *std::ptr::addr_of_mut!(LENT);
    lent.retain(|s| s.0 != m);
    if tactics::user_of(whose).is_none() { lent.push((m, whose)) }
    call(Place::Rva(0x20e8f00), &[img(super::FRAME_OBJECT) + 0xbfdd8, m]);
    Ok(())
}
/// The signs on their way that another's person has sent, and whose they are. The client writes the player of its user into every message it
/// takes (0x132b8c0, +0x2a), and that is who the script hears of (0xc27b56 -> 0xab2e70, EventPlayer): the emote would be played by the hero of
/// that person, and in a duel the sign shown to his team. The next thing the client does with the message is to ask for its sum (0x1351cb0).
static mut LENT: Vec<(u64, u8)> = Vec::new();
const SUM_OF_A_MESSAGE: u32 = 0x1351cb0;
static mut SUMS: Option<&'static Port> = None;
/// For the table of ports, with a picture or without: every engine that is given the order has to find the same player.
pub unsafe fn takes_a_sign(p: &'static Port) -> Option<&'static Port> {
    if p.rva != SUM_OF_A_MESSAGE { return None }
    SUMS = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: with_its_owner })))
}
unsafe fn with_its_owner(args: &[u64]) -> u64 {
    let lent: &mut Vec<(u64, u8)> = &mut *std::ptr::addr_of_mut!(LENT);
    if let Some(k) = lent.iter().position(|s| s.0 == args[0]) { w8(args[0] + 0x2a, lent.remove(k).1) }
    (SUMS.unwrap().run)(args)
}

static mut MADE: [Option<&'static Port>; TAKEN.len()] = [None; TAKEN.len()];
const TAKEN: [u32; 7] = [MOVED, SITE_AT_THE_POINTER, POINTER_IS_AT, SAY_A_SIGN, CURSOR_BY, CURSOR_OF_A_UNIT, LINE_OF_A_WHEEL];
static mut OWN: bool = false;
static mut AT_THE_POINTER: bool = false;
/// For the table of ports: while the client aims, the pointer in the mode is the client's. The engine moves it itself with every picture it
/// draws, to where the system's pointer is and for whoever looks on, who can order nothing: that would end the mode. And what the data hang
/// on the pointer (CActorSiteOpCursor: the place where Deathwing lands) asks for the system's one: it gets the client's. The sign a wheel has
/// ended with and the cursor that is asked for go to the client.
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = TAKEN.iter().position(|rva| *rva == p.rva)?;
    MADE[k] = Some(p);
    let run = [moved, site, pointer, sign_said, cursor_by, cursor_of_a_unit, line][k] as unsafe fn(&[u64]) -> u64;
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn moved(args: &[u64]) -> u64 {
    if !OWN && (*std::ptr::addr_of!(NOW)).as_ref().is_some_and(|n| n.1) { return 0 }
    (MADE[0].unwrap().run)(args)
}
unsafe fn site(args: &[u64]) -> u64 {
    let before = std::mem::replace(&mut AT_THE_POINTER, true);
    let r = (MADE[1].unwrap().run)(args);
    AT_THE_POINTER = before;
    r
}
unsafe fn pointer(args: &[u64]) -> u64 {
    let Some(at) = super::tips::POINTER.filter(|_| AT_THE_POINTER) else { return (MADE[2].unwrap().run)(args) };
    for k in 0..2 { w32(args[0] + 4 * k as u64, at[k] as i32 as u32) }
    1
}

unsafe fn let_go_of(reference: u64) {
    let v = r64(reference);
    if v < 0x20 { return }
    let (object, count) = (v & !0x1f, (v & !0x1f) + 0x78);
    let n = r32(count);
    w32(count, n.wrapping_sub(0x100));
    if n == 0x100 { call(Place::Rva(FREE), &[object]); }
}
/// The unit under the pointer is lit, as 0x751d80 does it for the system's pointer: while something is aimed, the one the aim has found.
unsafe fn light() {
    let (Some(world), mode) = (world(), r64(img(MODE))) else { return };
    let aimed = if mode != 0 && r64(mode + 0x10) != img(NO_MODE) { r16(mode + 0x28 + 0x30) & 0x70 } else { 0 };
    let tag = match super::tips::POINTER {
        None => 0,
        Some(_) if aimed & 0x30 != 0 => if aimed & 0x60 == 0x60 { r32(mode + 0x28 + 0x10) } else { 0 },
        Some(at) => {
            let (mut pick, pixel, how) = ([0u64; 0x1b], [at[0] as i32, at[1] as i32], 0x1eu32);
            let pick = pick.as_mut_ptr() as u64;
            call(Place::Rva(NOTHING_PICKED), &[pick]);
            let found = call(Place::Rva(UNIT_AT), &[world, pick, pixel.as_ptr() as u64, &how as *const u32 as u64]) as u8 != 0 && r16(pick + 0x28) & 0x60 == 0x60;
            let tag = if found { r32(pick + 8) } else { 0 };
            let_go_of(pick + 0x78);
            let_go_of(pick + 0x10);
            tag
        }
    };
    let unit = |tag: u32| if tag == 0 { 0 } else { call(Place::Rva(UNIT), &[&tag as *const u32 as u64]) };
    let shown = unit(tag);
    let tag = if shown != 0 && call(Place::Rva(LIGHTS_UP), &[shown, r8(watched::eyes() + 0xe) as u64]) as u8 != 0 { tag } else { 0 };
    let time = super::LOOP;
    if LIT.1 != world || time < LIT.2 { LIT.0 = 0 }
    let lit = std::mem::replace(&mut *std::ptr::addr_of_mut!(LIT), (tag, world, time)).0;
    if lit == tag { return }
    let before = unit(lit);
    if before != 0 { call(Place::Rva(LIGHT), &[before, 0, 1]); }
    if tag != 0 { call(Place::Rva(LIGHT), &[shown, 1, 1]); }
}

/// The mode follows what the client wants, and in it the pointer; the unit under it is lit.
pub unsafe fn before_a_picture() { answer_what_waits(); follow(); light(); turn_the_wheel(); find_the_cursor() }
unsafe fn follow() {
    let (Some(world), mode) = (world(), r64(img(MODE))) else { NOW = None; return };
    if mode == 0 { return }
    let wanted = (*std::ptr::addr_of!(WANTED)).clone();
    let now = (*std::ptr::addr_of!(NOW)).clone();
    let same = |a: &Aim, b: &Aim| (a.player, &a.ability, a.index) == (b.player, &b.ability, b.index);
    if let Some((old, began)) = now.as_ref().filter(|(old, _)| !wanted.as_ref().is_some_and(|w| same(w, old))) {
        if *began { as_player(old.player, || call(Place::Rva(END), &[mode])); }
        NOW = None;
    }
    let Some(aim) = wanted else { return };
    if (*std::ptr::addr_of!(NOW)).is_none() {
        let began = tactics::quietly(|| as_player(aim.player, || {
            let mut order = Order::new();
            if fill(&mut order, aim.player, &aim.ability, aim.index).is_err() { return false }
            let mut waits = 0u64;
            call(Place::Rva(WAIT_FOR_AIM), &[&mut waits as *mut u64 as u64, order.at()]);
            if waits == 0 { return false }
            call(Place::Rva(BEGIN), &[mode, &mut waits as *mut u64 as u64, 0]);
            if waits != 0 { call(Place::Rva(FORGET), &[waits]); }
            r64(mode + 0x10) == img(AIMING)
        })).unwrap_or(false);
        if !super::live::INSIDE || !began { println!("aiming {aim:?}: {began}") }
        if !began { OVER = Some(aim.clone()) }
        NOW = Some((aim.clone(), began));
    }
    if !(*std::ptr::addr_of!(NOW)).as_ref().is_some_and(|n| n.1) { return }
    let Some(at) = super::tips::POINTER else { return };
    as_player(aim.player, || {
        let state = r64(mode + 0x10);
        if state == img(NO_MODE) { OVER = Some(aim.clone()); return }
        // the ability whose aim is drawn: from the press on the place stays, and the pointer gives the way (as 0x73f140 does it)
        if aim.pressed && state == img(AIMING) && tactics::is_drawn(&aim.ability) {
            call(Place::Address(r64(state + 8)), &[mode]);
            w64(mode + 0x10, img(DRAWING));
            call(Place::Address(r64(img(DRAWING))), &[mode]);
        }
        let mut order = Order::new();
        let (o, pixel) = (order.at(), [at[0] as i32, at[1] as i32]);
        call(Place::Rva(COPY_ALL), &[o, mode + 0x28]);
        w8(o + 0xd7, 0);
        w32(o + 0xc, r32(o + 0xc) & !0x8000);
        (w8(o + 0xd8, 3), w64(o + 0xe0, 0), w8(o + 0xe8, 1));
        let place = [world, pixel.as_ptr() as u64];
        OWN = true;
        call(Place::Rva(MOVED), &[place.as_ptr() as u64, o]);
        OWN = false;
    });
}

// ---- the wheels

const PANELS: &str = "GameUI/UIContainer/FullscreenUpperContainer/";
const WHEEL_KEYS: u32 = 0x8cd110; // wheel, message: its key goes down (it opens where the pointer is) and up (it says what was chosen)
const OPEN_FOR: u32 = 0x8cc050; // wheel, &place, 0x24, &unit, whether on the small map
const POINTER_MOVED: u32 = 0x8ccff0; // wheel, message
const LINE_OF_A_WHEEL: u32 = 0x8cd430; // wheel
const SAY_A_SIGN: u32 = 0x663cc0; // interface, &place, 0x24, &unit, whether on the small map, which (-1: the plain one)
const KEY_DOWN: u32 = 0x18;
const KEY_UP: u32 = 0x19;
const PING_KEY: u32 = 0x8c;
const EMOTE_KEY: u32 = 0x9f;

/// The game's own wheels (the frames PingPanel, MinimapPingPanel, EmotePanel): the interface shows them, marks what the pointer goes to and says
/// at the end what was chosen. A press that is let go before the wheel is there means the plain sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wheel {
    Emotes,
    /// For this place or unit; `small`: from the small map.
    Signs { target: Target, small: bool },
}
/// What a wheel has ended with: the sign as `ping` takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign { pub which: u8, pub target: Target, pub small: bool }
static TOLD: Mutex<Vec<Option<Wheel>>> = Mutex::new(Vec::new());
static SIGNS: Mutex<Vec<Sign>> = Mutex::new(Vec::new());
/// The client holds this wheel open from now on; None: it lets it go.
pub fn hold_a_wheel(wheel: Option<Wheel>) { open(&TOLD).push(wheel) }
pub fn signs() -> Vec<Sign> { std::mem::take(&mut *open(&SIGNS)) }
static mut TURNS: Option<(Wheel, u64, u64)> = None; // the wheel, its frame, the interface
static mut CATCHES: bool = false;

unsafe fn sign_said(args: &[u64]) -> u64 {
    if !CATCHES { return (MADE[3].unwrap().run)(args) }
    let (place, unit) = (rd::<[i32; 2]>(args[1]), r32(args[3]));
    let target = if unit != 0 { Target::Unit(unit) } else { Target::Point(place.map(|x| x as f32 / 4096.0)) };
    let which = (args[5] as u32).wrapping_add(1);
    // 100: the wheel of emotes was let go before it was there
    if which != 100 && which < 0x100 { open(&SIGNS).push(Sign { which: which as u8, target, small: args[4] as u8 != 0 }) }
    0
}
/// The line from the wheel's middle to the pointer asks for the pointer while it is drawn.
unsafe fn line(args: &[u64]) -> u64 {
    let run = MADE[6].unwrap().run;
    if TURNS.is_none() { return run(args) }
    let before = (std::mem::replace(&mut AT_THE_POINTER, true), super::tips::POINTER.replace(AT));
    let r = run(args);
    (AT_THE_POINTER, super::tips::POINTER) = before;
    r
}
static mut AT: [f32; 2] = [0.0; 2]; // the pointer over the picture, the last one
unsafe fn turn_the_wheel() {
    if let Some(at) = super::tips::POINTER { AT = at }
    if TURNS.is_some_and(|turns| turns.2 != r64(img(screen::INTERFACE))) { TURNS = None }
    let told = std::mem::take(&mut *open(&TOLD));
    if told.is_empty() { if let Some((wheel, ..)) = TURNS { turn(Some(wheel), AT) } }
    for wanted in told { turn(wanted, AT) }
}
unsafe fn turn(wanted: Option<Wheel>, at: [f32; 2]) {
    let (player, interface) = (open(&POINTS).player, r64(img(screen::INTERFACE)));
    let pixel = at.map(|x| x as i32 as u32);
    let mut message = [0u32; 0x20];
    let mut with = |parts: &[(usize, u32)]| -> u64 { message = [0; 0x20]; for (at, x) in parts { message[at / 4] = *x } message.as_ptr() as u64 };
    let before = std::mem::replace(&mut AT_THE_POINTER, true);
    match (TURNS, wanted) {
        (None, Some(wheel)) => {
            let name = match wheel { Wheel::Emotes => "EmotePanel", Wheel::Signs { small: true, .. } => "MinimapPingPanel", Wheel::Signs { .. } => "PingPanel" };
            let Some(frame) = screen::frames(&format!("{PANELS}{name}")).first().copied() else { AT_THE_POINTER = before; return };
            as_player(player, || match wheel {
                Wheel::Emotes => call(Place::Rva(WHEEL_KEYS), &[frame, with(&[(0x10, KEY_DOWN), (0x20, EMOTE_KEY), (0x34, pixel[0]), (0x38, pixel[1])])]),
                Wheel::Signs { target, small } => {
                    let (place, unit) = match target {
                        Target::Unit(tag) => ([0.0; 2], tag), // the order finds its place itself
                        Target::Point(at) | Target::Place([at @ .., _]) => (at, 0),
                        _ => return 0,
                    };
                    let place = place.map(|x| (x * 4096.0).round() as i32);
                    call(Place::Rva(OPEN_FOR), &[frame, place.as_ptr() as u64, 0x24, &unit as *const u32 as u64, small as u64])
                }
            });
            TURNS = Some((wheel, frame, interface));
        }
        (Some((_, frame, _)), Some(_)) => drop(as_player(player, || call(Place::Rva(POINTER_MOVED), &[frame, with(&[(0x30, pixel[0]), (0x34, pixel[1])])]))),
        (Some((wheel, frame, _)), None) => {
            let key = if wheel == Wheel::Emotes { EMOTE_KEY } else { PING_KEY };
            let signs = open(&SIGNS).len();
            CATCHES = true;
            as_player(player, || {
                // it asks for the pointer in the place it has now
                call(Place::Rva(POINTER_MOVED), &[frame, with(&[(0x30, pixel[0]), (0x34, pixel[1])])]);
                call(Place::Rva(WHEEL_KEYS), &[frame, with(&[(0x10, KEY_UP), (0x20, key)])])
            });
            CATCHES = false;
            TURNS = None;
            // it was not there at all
            let said = open(&SIGNS).len() != signs; // on its own: inside the condition the lock would still be held where the sign is put in
            if let (Wheel::Signs { target, small }, false) = (wheel, said) { open(&SIGNS).push(Sign { which: 0, target, small }) }
        }
        (None, None) => {}
    }
    AT_THE_POINTER = before;
}

// ---- the cursor

const CURSOR_AIMED: u32 = 0x74bd50; // world: while something is aimed, by the ability (TargetCursorInfo), a behavior or whose the unit is
const CURSOR_PLAIN: u32 = 0x74bb50; // world: over whom the pointer is
const CURSOR_NAMED: u32 = 0x722db0; // which of the interface's own 15 (0x2f37610)
const CURSOR_BY: u32 = 0x722c90; // &entry of the catalog: makes the system's cursor of it
const CURSOR_OF_A_UNIT: u32 = 0x723550; // &unit, 0 or 1: what a script has given it; keeps what CURSOR_BY has made
const IS_NO_ENTRY: u32 = 0x5f1490; // &entry
const TARGET_UNDER: u64 = 0xc938; // of the world
const FOR_ALLIES: u64 = 2; // TargetAllied: what the mode of a sign has
const PLAIN: u64 = 4; // SelectNormal: the interface's own Storm_Arrow has the same pictures
const VALUE: u32 = 0x2080d10; // CatalogFieldValueGet
const HANDLE: u32 = 0x1ff6b90;
const TEXT: u32 = 0x1ff6c20; // handle, 0
const CURSORS: u64 = 27; // c_gameCatalogCursor
const ANYBODY: u64 = 16;

/// Who is led (0: nobody), at which border of the screen the camera goes (1-8, row by row from the upper left; 0: none), and whether a sign waits
/// for its place; `panel`: the pointer is over a panel and not over the world.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Points { pub player: u8, pub border: u8, pub sign: bool, pub panel: bool }
static POINTS: Mutex<Points> = Mutex::new(Points { player: 0, border: 0, sign: false, panel: false });
pub fn points(how: Points) { *open(&POINTS) = how }
/// An entry of the game's catalog of cursors: its pictures of 16, 32 and 64 pixels (the second is always there) and the point of the second that
/// points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor { pub name: String, pub pictures: [String; 3], pub hot: [f32; 2] }
static CURSOR: Mutex<Option<Cursor>> = Mutex::new(None);
/// What the game would show at the pointer. None: it is not known yet.
pub fn cursor() -> Option<Cursor> { open(&CURSOR).clone() }

/// While it is asked for: the name that was found.
static mut ASKS: Option<Option<String>> = None;
static mut OF_A_UNIT: bool = false;
/// Where the answer would be kept.
static mut KEPT: u64 = 0;
unsafe fn cursor_by(args: &[u64]) -> u64 {
    let Some(found) = &mut *std::ptr::addr_of_mut!(ASKS) else { return (MADE[4].unwrap().run)(args) };
    let entry = r64(args[0]);
    if entry == 0 || call(Place::Rva(IS_NO_ENTRY), &[args[0]]) as u8 != 0 || r64(entry + 0x30) == 0 { return 0 }
    let name = r64(entry + 0x30) + 0x18;
    let letters = if r32(name + 4) & 2 != 0 { r64(name + 8) } else { name + 8 };
    *found = Some(String::from_utf8_lossy(std::slice::from_raw_parts(letters as *const u8, (r32(name) >> 2) as usize)).into_owned());
    if OF_A_UNIT { KEPT = args[0] + 8 }
    1
}
unsafe fn cursor_of_a_unit(args: &[u64]) -> u64 {
    let run = MADE[5].unwrap().run;
    if (*std::ptr::addr_of!(ASKS)).is_none() { return run(args) }
    OF_A_UNIT = true;
    let r = run(args);
    OF_A_UNIT = false;
    let kept = std::mem::take(&mut KEPT);
    if kept != 0 { w64(kept, 0) }
    r
}
/// As 0x7507f0 does it when the pointer moves: what is aimed comes first, then the border of the screen, then who stands there.
unsafe fn find_the_cursor() {
    let (Some(world), Some(at)) = (world(), super::tips::POINTER) else { return };
    let points = *open(&POINTS);
    let (mut pick, pixel, how) = ([0u64; 0x1b], [at[0] as i32, at[1] as i32], 0x1eu32);
    let pick = pick.as_mut_ptr() as u64;
    call(Place::Rva(NOTHING_PICKED), &[pick]);
    let found = call(Place::Rva(UNIT_AT), &[world, pick, pixel.as_ptr() as u64, &how as *const u32 as u64]) as u8 != 0 && r16(pick + 0x28) & 0x60 == 0x60;
    if !found { w16(pick + 0x28, r16(pick + 0x28) & !0x70 | 0x30) } // the ground
    let under = pick + 8 - TARGET_UNDER; // both look at nothing else of the world
    let ask = || {
        ASKS = Some(None);
        let _ = points.panel && call(Place::Rva(CURSOR_NAMED), &[PLAIN]) != 0
            || points.sign && call(Place::Rva(CURSOR_NAMED), &[FOR_ALLIES]) != 0
            || call(Place::Rva(CURSOR_AIMED), &[under]) != 0
            || points.border != 0 && call(Place::Rva(CURSOR_NAMED), &[points.border as u64 + 6]) != 0
            || call(Place::Rva(CURSOR_PLAIN), &[under]) != 0
            || call(Place::Rva(CURSOR_NAMED), &[PLAIN]) != 0;
        (*std::ptr::addr_of_mut!(ASKS)).take().flatten()
    };
    let name = tactics::quietly(|| if points.player != 0 { as_player(points.player, ask).flatten() } else { ask() });
    let_go_of(pick + 0x78);
    let_go_of(pick + 0x10);
    let Some(name) = name else { return };
    if open(&CURSOR).as_ref().is_some_and(|now| now.name == name) { return }
    let cursor = tactics::quietly(|| {
        let handle = |text: &str| { let text = format!("{text}\0"); call(Place::Rva(HANDLE), &[text.as_ptr() as u64]) as u32 as u64 };
        let value = |field: &str| {
            let text = call(Place::Rva(TEXT), &[call(Place::Rva(VALUE), &[CURSORS, handle(&name), handle(field), ANYBODY]) as u32 as u64, 0]);
            if text == 0 { String::new() } else { std::ffi::CStr::from_ptr(text as *const _).to_string_lossy().into_owned() }
        };
        let pictures = ["Texture16", "Texture", "Texture64"].map(value);
        let hot = ["HotspotX", "HotspotY"].map(|field| value(field).parse().unwrap_or(0.0));
        Cursor { name, pictures, hot }
    });
    *open(&CURSOR) = Some(cursor);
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
