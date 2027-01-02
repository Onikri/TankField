//! Plays a match on the ports: no game process, no Python. The memory of an opened match
//! (decomp/scripts/port/save_state.py) is mapped where it was, the ports call one another through `call`, and what the
//! engine asks of the system is answered by `system.rs`. The frames go to a .hsim stream (hsim.rs, written by the swarm).
//!
//!     play STATE OUT.hsim [--open REPLAY.StormReplay] [--last LOOP] [--against REFERENCE.hsim]
//!         [--words WORDS.jsonl [--listen HASHER@LOOP,...]] [--peek RVA*OFFSET:LENGTH,...]
//!
//! With --open the match in STATE is left and the replay opened (open.rs), otherwise the match in STATE goes on. --words writes
//! the checksums of all parts of the simulation after every loop, --listen what one of them was made of, --peek prints pieces of
//! the engine's memory after every loop (words.rs).
#![allow(static_mut_refs)]
use crate::rt::*;
pub mod boot;
pub mod bare;
pub mod branch;
pub mod anim;
pub mod ar;
pub mod clip;
#[cfg(direct)]
pub mod direct;
#[cfg(typed)]
pub mod typed;
pub mod borrowed;
pub mod breaks;
pub mod disk;
pub mod facts;
pub mod combat;
pub mod why;
pub mod hsim;
pub mod kernel;
pub mod live;
pub mod tactics;
pub mod mind;
pub mod watched;
mod told;
mod nicks;
pub mod sound;
mod tips;
pub mod aim;
pub mod keys;
pub mod chosen;
pub mod groups;
pub mod relief;
pub mod rewind;
pub mod surface;
mod near;
mod net;
mod gpu;
mod screen;
mod show;
mod sooner;
mod memo;
mod settled;
mod steady;
pub mod open;
pub mod state;
pub mod system;
pub mod text;
pub mod words;

/// The ports by RVA: open addressing, the empty key is 0.
const SLOTS: usize = 1 << 19;
static mut KEYS: [u32; SLOTS] = [0; SLOTS];
static mut PORTS: [Option<&'static Port>; SLOTS] = [None; SLOTS];
#[inline(always)] fn slot(rva: u32) -> usize { (rva.wrapping_mul(0x9E37_79B1) >> 13) as usize & (SLOTS - 1) }
#[inline(always)] unsafe fn find(rva: u32) -> Option<&'static Port> {
    let mut i = slot(rva);
    loop {
        let k = *KEYS.get_unchecked(i);
        if k == rva { return *PORTS.get_unchecked(i) }
        if k == 0 { return None }
        i = (i + 1) & (SLOTS - 1);
    }
}
pub const IMAGE: u64 = 0x3C0_0000;
/// The frame: the client's function that reads the replay's commands of a loop, runs the step 0x983100 and computes the checksum.
const FRAME: u32 = 0x132a9c0;
/// the engine's own "this thread is the main one": keeps the caller's number for its checks
const MAIN_THREAD: u32 = 0x2f18d0;
const FRAME_OBJECT: u64 = 0x387c2a0;
/// Not run (their result is 0), what the client does beside the simulation: the points a replay can be rewound to (each
/// saves the whole game), the interface's update after the step, the two methods that build the interface's previewer,
/// cloth and loose bodies in the scene (0x11c4520, called only by the scene's own step 0x116a600, which show.rs runs).
const LEFT_OUT: [u32; 5] = [0x13472f0, 0x980e70, 0x1f45aa0, 0x1f8ce80, 0x11c4520];
/// Actors the interface would have made do not exist here: without `this` these return 0 (snapshot_host.py, NULL_ACTOR_FAULTS).
const WITHOUT_ACTOR: [u32; 3] = [0x1aad590, 0x1a9cf60, 0x1aadde0];

/// The ports that are running, the innermost last.
pub static mut CHAIN: [u32; 4096] = [0; 4096];
pub static mut DEPTH: usize = 0;
/// What stands in rax when a function without a result returns.
pub static mut LOOP: u32 = 0;

pub unsafe fn stop(why: &str) -> ! {
    if live::ON { live::broken(why) }
    static mut STOPPED: bool = false;
    if std::mem::replace(&mut STOPPED, true) { eprintln!("and then: {why}"); TerminateProcess(-1, 3); }
    let chain: Vec<String> = (0..DEPTH.min(4096)).rev().take(24).map(|k| format!("{:x}", CHAIN[k])).collect();
    eprintln!("stopped after loop {LOOP}: {why}\n  called by {}{}", chain.join(" < "), kernel::standing());
    system::report();
    boot::report();
    disk::clean();
    memo::written();
    std::process::exit(3)
}

#[link(name = "kernel32")] extern "system" { fn TerminateProcess(process: i64, code: u32) -> i32; }
static mut SHOWN: u32 = 0;
/// What a call needs of a port, in one place: a third of all the time went into the calls themselves (places.py).
#[derive(Clone, Copy)]
struct Ready { rva: u32, args: u16, answers: bool, run: Option<unsafe fn(&[u64]) -> u64> }
static mut READY: [Ready; SLOTS] = [Ready { rva: 0, args: 0, answers: false, run: None }; SLOTS];
/// PLAY_SHOW or PLAY_WATCH: every call is looked at.
static mut LOOKED_AT: bool = false;
/// The entries of READY in use now, each in the one place its number gives. READY lies on two thousand pages, and to look into it was a quarter
/// of what a call costs (PLAY_PLACES, a picture from far away); this lies on 32.
const HOT: usize = 1 << 13;
static mut HOTS: [Ready; HOT] = [Ready { rva: u32::MAX, args: 0, answers: false, run: None }; HOT];
/// Every call a port makes comes here: to another port straight on; everything else, `call_with_care`.
pub unsafe fn call(target: Target, args: &[u64]) -> u64 {
    let rva = match target { Target::Rva(r) => r as u64, Target::Address(a) => a.wrapping_sub(BASE) };
    let port = *HOTS.get_unchecked((rva as u32).wrapping_mul(0x9E37_79B1) as usize >> 19);
    if port.rva as u64 == rva { if let Some(run) = port.run { return straight(rva as u32, port, run, args) } }
    call_plainly(target, args)
}
/// The same by READY alone, as it was before HOTS (near::plain); what it finds here is hot from now on.
unsafe fn call_plainly(target: Target, args: &[u64]) -> u64 {
    let rva = match target { Target::Rva(r) => r as u64, Target::Address(a) => a.wrapping_sub(BASE) };
    if LOOKED_AT || rva == 0x1a21ef0 { return call_with_care(target, args) }
    if rva >= IMAGE { return if let Target::Address(a) = target { outside(a, args) } else { call_with_care(target, args) } }
    let mut i = slot(rva as u32);
    let port = loop {
        let r = READY.get_unchecked(i);
        if r.rva == rva as u32 { break *r }
        if r.rva == 0 { return call_with_care(target, args) }
        i = (i + 1) & (SLOTS - 1);
    };
    let Some(run) = port.run else { return call_with_care(target, args) };
    *HOTS.get_unchecked_mut((rva as u32).wrapping_mul(0x9E37_79B1) as usize >> 19) = port;
    straight(rva as u32, port, run, args)
}
/// A function of the system, as call_with_care asks for it, without what only the engine's own functions need: drawing asks some ten thousand times.
#[inline(never)]
unsafe fn outside(a: u64, args: &[u64]) -> u64 {
    let sp = SP;
    let tail = std::mem::replace(&mut TAIL, false);
    let entry = if tail { sp } else if sp & 15 == 0 { sp - 8 } else { ((sp - 0xA8) & !15) - 8 };
    if !tail { w64(entry, if DEPTH > 0 { BASE + CHAIN[DEPTH - 1] as u64 } else { 0 }) }
    for k in 4..args.len() { w64(entry + 0x28 + 8 * (k as u64 - 4), args[k]) }
    let given = args.len();
    let words: [u64; 16] = std::array::from_fn(|k| if k < given { args[k] } else if k < 4 { 0xbad0_bad0_bad0_bad0 + k as u64 } else { r64(entry + 0x28 + 8 * (k as u64 - 4)) });
    SP = entry;
    RAX = system::call(a, &words);
    SP = sp;
    RAX
}
#[inline(always)]
unsafe fn straight(rva: u32, port: Ready, run: unsafe fn(&[u64]) -> u64, args: &[u64]) -> u64 {
    let depth = DEPTH;
    if depth >= 4095 { return call_with_care(Target::Rva(rva), args) }
    let sp = SP;
    let tail = TAIL;
    let entry = if tail { TAIL = false; sp } else if sp & 15 == 0 { sp - 8 } else { ((sp - 0xA8) & !15) - 8 }; // as in call_with_care
    if !tail { w64(entry, if depth > 0 { BASE + *CHAIN.get_unchecked(depth - 1) as u64 } else { 0 }) }
    for k in 4..args.len() { w64(entry + 0x28 + 8 * (k as u64 - 4), *args.get_unchecked(k)) }
    *CHAIN.get_unchecked_mut(depth) = rva;
    DEPTH = depth + 1;
    SP = entry;
    let result = if args.len() >= port.args as usize { run(args.get_unchecked(..port.args as usize)) } else { with_more(run, args, port.args as usize, entry) };
    SP = sp;
    DEPTH = depth;
    if port.answers { RAX = result }
    RAX
}
/// PLAY_COUNTS=1: how often each function was called, told when the client has started and at the end; PLAY_COUNTS=RVA: how often
/// each function called this one. PLAY_COUNTS_TO=FILE: all of them, not the first sixty alone, function and count in a line; the last telling stays.
static mut COUNTS: Option<std::collections::HashMap<u32, u64>> = None;
static mut COUNTED: u32 = 0;
unsafe fn counted() {
    let Some(c) = (*std::ptr::addr_of_mut!(COUNTS)).as_mut() else { return };
    let mut rows: Vec<(u32, u64)> = c.drain().collect();
    rows.sort_by_key(|x| std::cmp::Reverse(x.1));
    let all: u64 = rows.iter().map(|x| x.1).sum();
    if let Some(to) = std::env::var_os("PLAY_COUNTS_TO") { std::fs::write(to, rows.iter().map(|(r, n)| format!("{r:x}\t{n}\n")).collect::<String>()).expect("PLAY_COUNTS_TO=FILE") }
    println!("{all} calls of {} functions: {}", rows.len(), rows.iter().take(60).map(|(r, n)| format!("{r:x} {:.1}%", *n as f64 * 100.0 / all as f64)).collect::<Vec<_>>().join(", "));
}
/// The port knows more arguments than the caller gave: those of the stack lie there, the registers hold what nobody may use.
#[inline(never)]
unsafe fn with_more(run: unsafe fn(&[u64]) -> u64, args: &[u64], all: usize, entry: u64) -> u64 {
    let mut words = std::mem::MaybeUninit::<[u64; 64]>::uninit();
    let to = words.as_mut_ptr() as *mut u64;
    for k in 0..all.min(64) {
        *to.add(k) = if k < args.len() { *args.get_unchecked(k) } else if k < 4 { 0xbad0_bad0_bad0_bad0 + k as u64 } else { r64(entry + 0x28 + 8 * (k as u64 - 4)) };
    }
    run(std::slice::from_raw_parts(to, all.min(64)))
}
#[inline(never)]
unsafe fn call_with_care(target: Target, args: &[u64]) -> u64 {
    if let Some(c) = (*std::ptr::addr_of_mut!(COUNTS)).as_mut() {
        let called = match target { Target::Rva(r) => r, Target::Address(a) => a.wrapping_sub(BASE) as u32 };
        if COUNTED <= 1 { *c.entry(called).or_default() += 1 } else if called == COUNTED { *c.entry(if DEPTH > 0 { CHAIN[DEPTH - 1] } else { 0 }).or_default() += 1 }
    }
    let sp = SP;
    let tail = std::mem::replace(&mut TAIL, false);
    let entry = if tail { sp } else if sp & 15 == 0 { sp - 8 } else { ((sp - 0xA8) & !15) - 8 }; // Frame::exact stands at the original rsp
    let rva = match target { Target::Rva(r) => r as u64, Target::Address(a) => a.wrapping_sub(BASE) };
    if rva == 0x1a21ef0 { return 0 } // touches the pages of a large frame: the stack here is whole
    if !tail { w64(entry, if DEPTH > 0 { BASE + CHAIN[DEPTH - 1] as u64 } else { 0 }) } // the return address: inside the caller
    if rva as u32 == SHOWN { // PLAY_SHOW=RVA: its arguments at every call, and what the first ones lead to
        let shown: Vec<String> = args.iter().take(6).map(|a| format!("{a:x}{}", if *a > 0x10000 && a >> 47 == 0 && state::readable(*a) { format!(" -> {:x} {:x} {:?}", r64(*a), r64(a + 8), String::from_utf8_lossy(std::slice::from_raw_parts(*a as *const u8, 24))) } else { String::new() })).collect();
        println!("[{LOOP}] {rva:x}({}) from {:x}", shown.join(", "), if DEPTH > 0 { CHAIN[DEPTH - 1] } else { 0 });
    }
    let mut words = [0xbad0_bad0_bad0_bad0u64, 0xbad0_bad0_bad0_bad1, 0xbad0_bad0_bad0_bad2, 0xbad0_bad0_bad0_bad3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for (k, a) in args.iter().enumerate() { if k < 16 { words[k] = *a } if k > 3 { w64(entry + 0x28 + 8 * (k as u64 - 4), *a) } }
    if rva >= IMAGE {
        let Target::Address(a) = target else { stop(&format!("no function {rva:x}")) };
        for k in args.len().max(4)..16 { words[k] = r64(entry + 0x28 + 8 * (k as u64 - 4)) }
        SP = entry;
        RAX = system::call(a, &words);
        SP = sp;
        return RAX;
    }
    if DEPTH >= 4095 { stop("the calls are nested too deep") }
    let Some(port) = find(rva as u32) else {
        SP = entry;
        RAX = borrowed::run(rva as u32, &words, entry);
        SP = sp;
        return RAX;
    };
    for k in args.len().max(4)..port.args.len() { words[k] = r64(entry + 0x28 + 8 * (k as u64 - 4)) }
    let depth = DEPTH; // put back as it was: a jump (rt.rs `jump`) leaves functions that never return
    CHAIN[depth] = port.rva;
    DEPTH = depth + 1;
    SP = entry;
    let watched = LOOP >= WATCHED && (WATCH.contains(&port.rva) || DEPTH <= INSIDE);
    let inside = INSIDE;
    if watched { watch::entered(port, &words); if BELOW > 0 && inside == 0 { INSIDE = DEPTH + BELOW } }
    let result = (port.run)(&words[..port.args.len()]);
    if watched { watch::left(port, result); INSIDE = inside }
    SP = sp;
    DEPTH = depth;
    if port.result > 0 && !port.float_result { RAX = result }
    RAX
}
/// PLAY_WATCH=RVA,RVA...  PLAY_FROM=LOOP  PLAY_BELOW=DEPTH: prints the calls of these functions from that loop on, and what
/// they call down to that depth.
static mut BELOW: usize = 0;
static mut INSIDE: usize = 0;
static mut WATCH: [u32; 16] = [u32::MAX; 16];
static mut WATCHED: u32 = u32::MAX;
mod watch {
    use super::*;
    /// A value, and the text it points to when it is text.
    unsafe fn shown(v: u64) -> String {
        if v < 0x10000 || v >> 47 != 0 || !state::readable(v) { return format!("{v:x}") }
        let text = |at: u64| -> Option<String> {
            let t: String = (0..160).map(|k| r8(at + k)).take_while(|c| (0x20..0x7f).contains(c) || matches!(c, 9 | 10 | 13)).map(|c| c as char).collect();
            (t.len() > 3).then_some(t)
        };
        if let Some(t) = text(v) { return format!("{v:x} {t:?}") }
        // the engine's own string: its length in the upper 30 bits, where it is kept, then the text or its address (bit 1 of the second word)
        let (length, kept) = (r32(v) as usize >> 2, r32(v + 4));
        if (4..260).contains(&length) && kept >> 2 >= length as u32 {
            let at = if kept & 2 != 0 { r64(v + 8) } else { v + 8 };
            if at > 0x10000 && at >> 47 == 0 && state::readable(at) { if let Some(t) = text(at).filter(|t| t.len() == length) { return format!("{v:x} = {t:?}") } }
        }
        let inner = r64(v);
        if inner > 0x10000 && inner >> 47 == 0 && state::readable(inner) { if let Some(t) = text(inner) { return format!("{v:x} -> {inner:x} {t:?}") } }
        format!("{v:x} [{inner:x} {:x}]", r64(v + 8))
    }
    pub unsafe fn entered(port: &Port, words: &[u64; 16]) {
        let args: Vec<String> = words[..port.args.len()].iter().map(|v| shown(*v)).collect();
        let by: Vec<String> = CHAIN[..DEPTH - 1].iter().rev().take(if INSIDE > 0 { 1 } else { 16 }).map(|r| format!("{r:x}")).collect();
        println!("[{LOOP}]{} {:x}({}) by {}", "  ".repeat((BELOW + DEPTH).saturating_sub(INSIDE) * (INSIDE > 0) as usize), port.rva, args.join(", "), by.join(" < "));
    }
    pub unsafe fn left(port: &Port, result: u64) { println!("[{LOOP}]   {:x} = {}", port.rva, shown(result)) }
}
unsafe fn nothing(_: &[u64]) -> u64 { 0 }
static NOTHING: Port = Port { rva: 0, name: "left out", args: &[], result: 64, floats: 0, float_result: false, run: nothing };
static mut START: Option<&'static Port> = None;
unsafe fn start(args: &[u64]) -> u64 { words::start(START.unwrap(), args) }
static mut GUARDED: [Option<&'static Port>; 3] = [None; 3];
macro_rules! guarded { ($($n:ident $k:literal),*) => { $( unsafe fn $n(args: &[u64]) -> u64 { if args[0] == 0 { return 0 } (GUARDED[$k].unwrap().run)(args) } )* } }
guarded!(guarded0 0, guarded1 1, guarded2 2);

/// PLAY_WITHOUT=FROM-TO,RVA,...: these ports are left aside and the machine translation runs the functions instead (borrowed.rs):
/// what is wrong with a port and right without it names the port.
unsafe fn register(ports: impl Iterator<Item = &'static Port>) -> usize {
    let mut n = 0;
    let number = |x: &str| u32::from_str_radix(x, 16).expect("PLAY_WITHOUT");
    let without: Vec<(u32, u32)> = std::env::var("PLAY_WITHOUT").iter().flat_map(|l| l.split(',')).filter(|x| !x.is_empty())
        .map(|x| x.split_once('-').map_or_else(|| (number(x), number(x)), |(a, b)| (number(a), number(b)))).collect();
    let mut put = |rva: u32, port: &'static Port| {
        let mut i = slot(rva);
        while KEYS[i] != 0 && KEYS[i] != rva { i = (i + 1) & (SLOTS - 1) }
        if KEYS[i] == 0 { n += 1 }
        KEYS[i] = rva;
        PORTS[i] = Some(port);
        READY[i] = Ready { rva, args: port.args.len() as u16, answers: port.result > 0 && !port.float_result, run: Some(port.run) };
    };
    for p in ports {
        if without.iter().any(|(a, b)| (*a..=*b).contains(&p.rva)) { continue }
        if let Some(k) = WITHOUT_ACTOR.iter().position(|r| *r == p.rva) {
            GUARDED[k] = Some(p);
            let run = [guarded0 as unsafe fn(&[u64]) -> u64, guarded1, guarded2][k];
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })));
        } else if p.rva == 0x9896d0 {
            START = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: start })));
        } else if p.rva == GRAPHICS {
            DEVICE = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: device_of_the_client })));
        } else if p.rva == FIRST_SCREEN {
            SCREEN = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: first_screen_of_the_client })));
        } else if p.rva == FRAME {
            FIRST_FRAME = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: frame_of_the_client })));
        } else if let Some(k) = if live::ON && screen::ON { rewind::MADE_ANEW.iter().position(|r| *r == p.rva) } else { None } {
            rewind::ASKED[k] = Some(p);
            let run = [rewind::interface as unsafe fn(&[u64]) -> u64, rewind::actor, rewind::interface_read, rewind::interface_mode][k];
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })));
        } else if let Some(p) = near::takes(p).or_else(|| show::dance::takes(p)).or_else(|| combat::takes(p).map(|p| tactics::hears(p).unwrap_or(p))).or_else(|| why::takes(p)).or_else(|| tactics::takes(p)).or_else(|| mind::takes(p)).or_else(|| aim::takes_a_sign(p)) { put(p.rva, p)
        } else if p.rva == rewind::ROOM {
            rewind::ROOMS = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: rewind::room })));
        } else if live::ON && p.rva == rewind::SAVES {
            rewind::WRITTEN = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: rewind::save })));
        } else if let Some(k) = if live::ON { live::READERS.iter().position(|r| *r == p.rva) } else { None } {
            live::READ[k] = Some(p);
            let run = [live::events as unsafe fn(&[u64]) -> u64, live::checks][k];
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })));
        } else if let Some(k) = [open::MAY_BE_MADE, open::MODEL_ASKED, open::MAP_IS_LAUNCHED].iter().position(|r| *r == p.rva) {
            open::WRITTEN[k] = Some(p);
            let run = [open::may_be_made as unsafe fn(&[u64]) -> u64, open::model_asked, open::map_is_launched][k];
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })));
        } else if screen::ON && p.rva == screen::SHOWN_OR_NOT {
            screen::WRITTEN = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: screen::shown_or_not })));
        } else if screen::ON && p.rva == screen::DRAWS_ITSELF {
            screen::DRAWS = Some(p);
            put(p.rva, Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: screen::draws })));
        } else if let Some(p) = if screen::ON && live::ON { surface::camera::takes(p).or_else(|| surface::eyes::takes_over(p)).or_else(|| surface::person::takes(p)).or_else(|| screen::scale::takes(p)).or_else(|| told::takes(p)).or_else(|| nicks::takes(p)).or_else(|| aim::takes(p)).or_else(|| watched::takes(p)).or_else(|| chosen::takes(p)).or_else(|| groups::takes(p)).or_else(|| sound::takes(p)).or_else(|| rewind::takes(p)).or_else(|| screen::takes(p)) } else { None } { put(p.rva, p)
        } else { put(p.rva, sooner::takes(p).or_else(|| memo::takes(p)).or_else(|| if screen::ON { screen::takes(p) } else { None }).unwrap_or(p)) }
    }
    put(MAIN_LOOP, &LOOP_OF_THE_CLIENT);
    if screen::ON { for p in &screen::FRAMES { put(p.rva, p) } }
    for r in LEFT_OUT {
        if screen::ON && screen::SEEN.contains(&r) { continue }
        // PLAY_POINTS=0: a match nobody takes back (the trials of the computer's heroes) keeps no points
        if live::ON && r == rewind::SAVES && (*std::ptr::addr_of!(rewind::WRITTEN)).is_some() && std::env::var("PLAY_POINTS").map_or(true, |v| v != "0") { continue }
        put(r, &NOTHING)
    }
    if std::env::var_os("PLAY_ART").is_none() && !live::DRAWS { put(open::PRELOADING, &open::NO_ART) }
    if bare::on() { for r in bare::left_alone() { put(r, &NOTHING) } }
    for p in &boot::BUILD { put(p.rva, p) }
    n
}

/// The game object: its address is kept as two masked halves.
unsafe fn game() -> u64 {
    let lo = r32(img(0x34f01c0)) ^ r32(img(0x32c4880));
    let hi = r32(img(0x32c2130)).wrapping_add(r32(img(0x34f01c4))).wrapping_add(0x6d6a_fafc);
    lo as u64 | (hi as u64) << 32
}
unsafe fn unit(index: u16) -> u64 {
    let at = img(0x34f02c8) + 8 * (index as u64 >> 4);
    let lo = r32(at) ^ r32(img(0x32c38b4));
    let hi = r32(at + 4).wrapping_add(r32(img(0x32c55d0)));
    (lo as u64 | (hi as u64) << 32) + (index as u64 & 15) * 0x2f0
}
/// The functions that decode a unit's place, by the build's variant (snapshot_host.py, DECODERS).
const DECODERS: [u32; 16] = [0x3156a0, 0x315750, 0x315800, 0x3158b0, 0x315960, 0x315a10, 0x315ac0, 0x315b70, 0x315c20, 0x315cd0, 0x315d80, 0x315e20, 0x315ed0, 0x315f80, 0x316030, 0x3160e0];
unsafe fn units(variant: u32) -> Vec<u8> {
    let (mut out, mut index, mut n) = (Vec::new(), r16(img(0x2f3d470)), 0);
    let point = SP - 0x100;
    while index != 0xffff && n < 4096 {
        let u = unit(index);
        SP -= 0x200;
        call(Target::Rva(DECODERS[variant as usize]), &[point, u + 0x60]);
        SP += 0x200;
        let link = r64(if r8(u + 0x3a) & 4 != 0 { u + 0x20 } else { u + 0x18 });
        out.extend_from_slice(&hsim::UnitRecord {
            index, flags: r16(u + 0x38), tag: r32(u + 0x10), type_id: r16((link & !0x1f) + 2) as u32,
            player: r8(u + 0x44), control_player: r8(u + 0x5e), movement_state: r8(u + 0xa3), padding: 0,
            x: i32r(point), y: i32r(point + 4), z: i32r(u + 0x6c), facing: i32r(u + 0x7c), vx: i32r(u + 0x74), vy: i32r(u + 0x78),
            life_max: i32r(u + 0x220), life_damage: i32r(u + 0x22c), shield_max: i32r(u + 0x224), shield_damage: i32r(u + 0x230),
            energy_max: i32r(u + 0x228), energy: i32r(u + 0x234),
        }.to_bytes());
        index = r16(u + 0x14);
        n += 1;
    }
    out
}

fn option(args: &[String], name: &str) -> Option<String> { args.iter().position(|a| a == name).and_then(|k| args.get(k + 1).cloned()) }

/// The player has no window, and Windows 11 runs such a process on the economy cores at half the speed unless it says otherwise.
pub fn full_speed() {
    #[link(name = "kernel32")] extern "system" { fn GetCurrentProcess() -> isize; fn SetProcessInformation(process: isize, class: i32, about: *const u32, size: u32) -> i32; }
    let about = [1u32, 1, 0]; // PROCESS_POWER_THROTTLING_STATE: version, what is said (execution speed), its throttling off
    unsafe { SetProcessInformation(GetCurrentProcess(), 4, about.as_ptr(), 12) };
}

pub fn main(ports: fn() -> Box<dyn Iterator<Item = &'static Port>>) -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 { eprintln!("play STATE OUT.hsim [--open REPLAY.StormReplay] [--last LOOP] [--against REFERENCE.hsim] [--words WORDS.jsonl [--listen HASHER@LOOP,...]]"); return 2 }
    full_speed();
    if args.iter().any(|a| a == "--live") { return live::lines(&args, ports) }
    if !(if boot::is_image(&args[0]) { unsafe { boot::reserved(&args[0]) } } else { state::reserved(&args[0]) }) { return state::again() } // something of this process lies where the engine's memory was
    // the ports' own frames lie on this thread's stack, the engine's on the one state.rs makes
    std::thread::Builder::new().stack_size(1 << 30).spawn(move || unsafe { play(&args, ports) }).unwrap().join().unwrap_or(3)
}

/// {number: name} of the unit types of the open match: the records of the stream have the number.
unsafe fn unit_types() -> String {
    let catalog = r64(r64(img(0x3388b18)) + 0x2a0);
    let rows: Vec<String> = (0..r32(catalog + 0x90) as u64).map(|k| {
        let link = r64(r64(catalog + 0xa0) + 8 * k);
        let name = std::slice::from_raw_parts(r64(link + 8) as *const u8, r32(link + 0x10) as usize);
        format!("\"{}\": \"{}\"", r16(link + 0x40), String::from_utf8_lossy(name).replace('\\', "\\\\").replace('"', "\\\""))
    }).collect();
    format!("{{{}}}", rows.join(", "))
}

pub unsafe fn play(args: &[String], ports: fn() -> Box<dyn Iterator<Item = &'static Port>>) -> i32 {
    let began = std::time::Instant::now();
    if let Some(folder) = option(args, "--draw") { screen::begin(&folder, option(args, "--shots")) } else if live::DRAWS { screen::begin_live() }
    let count = register(ports());
    let image = boot::is_image(&args[0]);
    if !image { state::load(&args[0]) }
    SHOWN = std::env::var("PLAY_SHOW").ok().and_then(|v| u32::from_str_radix(&v, 16).ok()).unwrap_or(0);
    if let Ok(of) = std::env::var("PLAY_COUNTS") { COUNTS = Some(Default::default()); COUNTED = u32::from_str_radix(&of, 16).unwrap_or(1) }
    LOOKED_AT = SHOWN != 0 || std::env::var_os("PLAY_WATCH").is_some() || std::env::var_os("PLAY_COUNTS").is_some();
    CALLER = if near::plain("call") { call_plainly } else { call };
    #[cfg(direct)]
    direct::fill(crate::HOTS_OWN);
    #[cfg(typed)]
    typed::fill(crate::HOTS_TYPED);
    if !live::INSIDE { std::panic::set_hook(Box::new(|why| unsafe { stop(&why.to_string()) })) } // a port that meets what it does not know
    disk::FILES = std::env::var_os("PLAY_FILES").is_some();
    if let Ok(list) = std::env::var("PLAY_WATCH") {
        for (k, w) in list.split(',').take(16).enumerate() { WATCH[k] = u32::from_str_radix(w, 16).expect("PLAY_WATCH") }
        WATCHED = std::env::var("PLAY_FROM").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
        BELOW = std::env::var("PLAY_BELOW").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    }
    if image {
        RUN = Some((args.to_vec(), count));
        // the client keeps the name of its folder: the same one for every start (memo.rs)
        let folder = std::path::absolute(if live::ON { format!("{}.temp", args[1]) } else { live::folder(&args[0]) }).expect("the output's folder");
        let _ = std::fs::remove_dir_all(&folder);
        disk::temporary(folder.clone());
        boot::start(&folder)
    }
    run(args, count, began)
}
/// What is to be done once the client has started and calls its frame.
static mut RUN: Option<(Vec<String>, usize)> = None;
static mut FIRST_FRAME: Option<&'static Port> = None;
/// One turn of the client's main loop (0x24b2e0 calls it until it says 1).
const MAIN_LOOP: u32 = 0x1370c70;
/// The client chooses its graphics device by a number: 1 Direct3D 11, 5 one of its own that draws nothing (0xc8ce52). It gets the latter.
const GRAPHICS: u32 = 0xc8d2e0;
static mut DEVICE: Option<&'static Port> = None;
unsafe fn device_of_the_client(args: &[u64]) -> u64 { let mut a = args.to_vec(); if !screen::ON { a[0] = 5 } (DEVICE.unwrap().run)(&a) }
/// The last step of the client's start: it loads its main menu, or the map or replay it was started with. A player with a replay
/// takes the second way (open.rs), without one the client goes to its menu.
const FIRST_SCREEN: u32 = 0x1377990;
static mut SCREEN: Option<&'static Port> = None;
unsafe fn first_screen_of_the_client(args: &[u64]) -> u64 {
    if live::ON || (*std::ptr::addr_of!(RUN)).as_ref().is_some_and(|(a, _)| option(a, "--open").is_some()) { open::without_the_menu(); return 0 }
    (SCREEN.unwrap().run)(args)
}
/// The loop itself belongs to the program's self-protection and has no port. It is not needed: the player calls the frames.
static LOOP_OF_THE_CLIENT: Port = Port { rva: MAIN_LOOP, name: "main loop", args: &[], result: 64, floats: 0, float_result: false, run: turn_of_the_client };
unsafe fn turn_of_the_client(_: &[u64]) -> u64 {
    if live::ON { if !open::ready() { stop("the client's start left something out") } live::serve() }
    println!("the client has reached its main loop: {}", open::standing());
    if RUN.is_none() || !open::ready() { stop("the client's start left something out") }
    takes_over()
}
/// From here on the player leads: it opens the replay and calls the client's frames itself.
unsafe fn takes_over() -> ! {
    let (args, count) = RUN.take().unwrap();
    counted();
    kernel::has_started();
    println!("the client has started");
    std::process::exit(run(&args, count, std::time::Instant::now()))
}
unsafe fn frame_of_the_client(args: &[u64]) -> u64 {
    if live::ON && RUN.is_some() { live::serve() }
    if RUN.is_some() { takes_over() }
    (FIRST_FRAME.unwrap().run)(args)
}

/// `--open -`: nothing before this depends on the replay, so the client of ours starts the player while the user still looks for one.
/// The line that comes then: REPLAY, a tab, OUT.hsim. No line: nobody needs the player any more.
unsafe fn waits() -> (String, String) {
    println!("ready for a replay");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    match line.trim_end_matches(['\r', '\n']).split_once('\t') {
        Some((replay, out)) => (replay.into(), out.into()),
        None => { memo::written(); disk::clean(); std::process::exit(0) }
    }
}
unsafe fn run(args: &[String], count: usize, began: std::time::Instant) -> i32 {
    let words_path = option(args, "--words");
    let mut words_out = words_path.as_ref().map(|p| std::io::BufWriter::new(std::fs::File::create(p).expect("--words")));
    let listened: Vec<(u32, u32)> = option(args, "--listen").iter().flat_map(|l| l.split(',')).map(|x| x.split_once('@').expect("--listen HASHER@LOOP"))
        .map(|(h, l)| (u32::from_str_radix(h, 16).expect("a hasher"), l.parse().expect("a loop"))).collect();
    if let Some(path) = &words_path { words::AT_THE_START = (listened.iter().filter(|(_, l)| *l == 0).map(|(h, _)| *h).collect(), path.clone()) }
    call(Target::Rva(MAIN_THREAD), &[]); // the state's memory names the thread of the game it was copied from
    let object = img(FRAME_OBJECT);
    let mut args = args.to_vec();
    if let Some(mut path) = option(&args, "--open") {
        if !kernel::ON { disk::temporary(std::path::absolute(format!("{}.temp", args[1])).expect("the output's folder")) }
        if path == "-" { (path, args[1]) = waits() }
        let began = std::time::Instant::now();
        open::replay(&path);
        std::fs::write(format!("{}.types.json", args[1]), unit_types()).expect("the names of the unit types");
        println!("the replay is open, {:.1} s", began.elapsed().as_secs_f32());
    }
    let args = &args[..];
    let variant = r32(img(0x3366118));
    let last: u32 = option(args, "--last").map(|x| x.parse().expect("--last LOOP")).unwrap_or(u32::MAX);
    let mut reference = option(args, "--against").map(|p| hsim::HsimReader::open(p).expect("the reference"));
    let mut out = hsim::HsimWriter::create(&args[1], variant).expect("the output");
    if !bare::on() { show::create(&format!("{}.show", args[1])).expect("the picture of the match") }
    let peeked: Vec<String> = option(args, "--peek").iter().flat_map(|l| l.split(',')).map(str::to_string).collect();
    let time = || r32(game() + 0x64);
    LOOP = time() >> 8;
    println!("{count} ports, the match stands at loop {LOOP}, {:.1} s to open", began.elapsed().as_secs_f32());
    let (began, first) = (std::time::Instant::now(), LOOP);
    let (mut still, mut same, mut reason) = (0, 0, hsim::END_REASON_TICK_LIMIT);
    let mut expected = None;
    if let Some(w) = words_out.as_mut().filter(|_| LOOP == 0) {
        use std::io::Write;
        w.write_all(words::line(&words::of_the_start()).as_bytes()).expect("write");
    }
    while LOOP < last {
        let before = time();
        w32(object + 0x1d878, 0); // the time that has gathered: one step for every call of the frame
        call(Target::Rva(FRAME), &[object, 62]);
        system::next_frame();
        let now = time();
        if screen::ON { screen::frame(62) } else if now != before && !bare::on() { show::after(now >> 8, (now >> 8) - (before >> 8)) }
        if now != before { facts::after(&args[1], now >> 8) }
        if now == before {
            still += 1;
            if still < 64 { continue }
            reason = hsim::END_REASON_REPLAY_ENDED; // no step for 64 frames: the replay is over
            break;
        }
        still = 0;
        LOOP = now >> 8;
        let (sum, flags, rows) = (r32(object + 0xa13c4), (r8(object + 0x79) != 0) as u32, units(variant));
        if flags & 1 != 0 && bare::on() { println!("the match alone comes apart from the replay at loop {LOOP}"); disk::clean(); return bare::APART }
        out.push_frame(now, sum, flags, &rows).expect("write");
        combat::after(&args[1], LOOP, &rows);
        for place in &peeked { println!("[{LOOP}] {}", words::peek(place)) }
        // from loop 2, as the recorded references: a dialog keeps the checksum of its first hashing (0x9f14c0, +0x18 bit 0x40),
        // so the word 0xf0 depends on the loop the hashing begins at
        if let Some(w) = words_out.as_mut().filter(|_| LOOP > 1) {
            use std::io::Write;
            w.write_all(words::line(&words::record()).as_bytes()).expect("write");
            for (hasher, _) in listened.iter().filter(|(_, l)| *l == LOOP) { words::listen_to_file(*hasher, words_path.as_ref().unwrap()) }
        }
        if let Some(r) = reference.as_mut() {
            while expected.as_ref().map_or(true, |f: &hsim::Frame| f.time < now) { match r.next_frame() { Ok(Some(f)) => expected = Some(f), _ => break } }
            match &expected {
                Some(f) if f.time == now && (f.checksum, f.flags) == (sum, flags) && f.units == rows => same += 1,
                Some(f) if f.time == now => {
                    println!("loop {LOOP} differs after {same} frames that agree: checksum {sum:08x} / {:08x}, flags {flags} / {}, units {} / {}", f.checksum, f.flags, rows.len() / 64, f.units.len() / 64);
                    for (a, b) in rows.chunks(64).zip(f.units.chunks(64)).filter(|(a, b)| a != b).take(4) {
                        println!("  ours {:?}\n  game {:?}", hsim::UnitRecord::from_slice(a).unwrap(), hsim::UnitRecord::from_slice(b).unwrap());
                    }
                    let _ = out.finish_with(now, hsim::END_REASON_ERROR);
                    return 1;
                }
                _ => { println!("the reference ends before loop {LOOP}"); reference = None }
            }
        }
    }
    show::finish();
    let _ = out.finish_with(time(), reason);
    combat::finish();
    let took = began.elapsed().as_secs_f32();
    println!("loops {}..{LOOP} in {took:.1} s ({:.0} a second){}", first + 1, (LOOP - first) as f32 / took, if same > 0 { format!(", {same} frames agree with the reference") } else { String::new() });
    counted();
    borrowed::report();
    screen::report();
    system::report();
    disk::clean();
    0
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
