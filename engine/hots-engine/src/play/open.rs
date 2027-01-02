//! Opens any replay of the engine's build: the match in memory is left the way the client leaves one, then the client's own
//! path for a replay runs - the "watch replay" button (0xd79780), the launcher (object at [0x3771ba8]), its loading requests -
//! up to the first step. The same steps as decomp/scripts/replay_open.py, which says where each comes from; nothing is written
//! into the simulation by hand.
use super::{call, state, stop, system};
use crate::rt::*;

const LAUNCHER: u64 = 0x3771ba8;
const APP: u64 = 0x3770830;
const CLIENT: u64 = 0x2f825f8;
const CLIENT_KEY: u64 = 0x50c2_3112;
/// Loading requests that are left out: the loading screen, the wait for compiled shaders (their tables of methods).
const LEFT_OUT: [u64; 2] = [0x26fdd38, 0x26fdda8];


/// `678fe0(progress, flags)`, "Preloading": waits until the models and textures of the heroes and the map are in memory. Here every model
/// is loaded when it is needed (`MODEL_ASKED` for the ones the engine would not wait for). The function has its own way out where there is nothing to wait for: the two marks are cleared, the progress is told, and
/// "not interrupted" is the answer. PLAY_ART=1 loads them after all.
pub const PRELOADING: u32 = 0x678fe0;
pub static NO_ART: Port = Port { rva: PRELOADING, name: "no_art", args: &[64, 64], result: 8, floats: 0, float_result: false, run: no_art };
unsafe fn no_art(args: &[u64]) -> u64 {
    w8(img(0x338ca39), 0);
    w8(img(0x338ca3a), 0);
    run(0x274ce0, &[args[0]]);
    (r8(img(0x338ca3a)) == 0) as u64
}

/// `1ada1a0(link, creation)`: may an actor with a model be made? A model with the flag "Ignorable" (all that are of LaunchFX, 1 << 13 at
/// +0x160 of its entry) is asked for and, when it is not in memory yet, its effect is left out. In the game the preloading has brought
/// it by then. Here that question waits for the model, as `1174f60` does itself when its seventh argument says so.
pub const MAY_BE_MADE: u32 = 0x1ada1a0;
pub const MODEL_ASKED: u32 = 0x1174f60;
pub static mut WRITTEN: [Option<&'static Port>; 3] = [None; 3];
static mut WAITS: bool = false;
pub unsafe fn may_be_made(args: &[u64]) -> u64 {
    let before = std::mem::replace(&mut WAITS, true);
    let answer = (WRITTEN[0].unwrap().run)(args);
    WAITS = before;
    answer
}
pub unsafe fn model_asked(args: &[u64]) -> u64 {
    let port = WRITTEN[1].unwrap();
    if !std::mem::replace(&mut WAITS, false) { return (port.run)(args) }
    let mut now = [0; 7];
    now.copy_from_slice(&args[..7]);
    now[6] = 1;
    (port.run)(&now)
}

/// `cf99b0`, "CLoadingRequestLaunchMap::Apply": the packages of data are there, and the sum over their files (0xe040c0) is held against the
/// one the lobby has (+0x260c8 of the launcher). In a lobby of our own (LocalLobby) that place is 0: who makes a lobby counts the sum himself,
/// and that is this client. A replay has its own, and it is compared as ever.
pub const MAP_IS_LAUNCHED: u32 = 0xcf99b0;
const SUM_OF_THE_FILES: u32 = 0xe040c0;
/// The sum of the last match that was opened: two that play together have to have the same.
pub static mut FILES: u32 = 0;
pub unsafe fn map_is_launched(args: &[u64]) -> u64 {
    let launcher = r64(img(LAUNCHER));
    if matches!(r32(launcher + 0x100e8), 2 | 3) {
        FILES = run(SUM_OF_THE_FILES, &[]) as u32;
        if r32(launcher + 0x260c8) == 0 { w32(launcher + 0x260c8, FILES) }
    }
    (WRITTEN[2].unwrap().run)(args)
}

pub static mut OPENING: bool = false;
/// The thread that opens: the client's main one.
static mut OPENER: u32 = 0;
static mut WITHOUT_THE_MENU: bool = false;
static mut BUSY: bool = false;
static mut TELEMETRY: u64 = 0;

unsafe fn run(rva: u32, args: &[u64]) -> u64 { quiet(); call(Target::Rva(rva), args) }
unsafe fn client() -> u64 { r64(img(CLIENT)) ^ CLIENT_KEY }
unsafe fn memory(size: usize) -> u64 { let at = state::room(size, 0x3000, 4); if at == 0 { stop("no memory") } at }
unsafe fn put(at: u64, bytes: &[u8]) { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) }

/// The network library's telemetry 0x1ddb930 does nothing while bit 0 of +0x48 of its object is clear.
unsafe fn quiet() {
    let network = r64(img(0x3b7c6c0));
    if network == 0 { return }
    let at = r64(network + 0x18) + 0x48;
    if r8(at) & 1 != 0 { TELEMETRY = at; w8(at, r8(at) & !1) }
}
unsafe fn frame(ms: u64) {
    if BUSY { return }
    BUSY = true;
    call(Target::Rva(super::FRAME), &[client(), ms]);
    BUSY = false;
}
/// The loading's own report of its progress, `done` of 0x64000: the client goes on drawing and reading its messages. The requests that are done
/// (`LOADED`: how many, of how many) are not in it: `load` does not end their parts of the page.
pub unsafe fn progress(done: u32) -> u64 { tell_progress(done); frame(16); 0 }
static mut LOADED: (u32, u32) = (0, 1);
unsafe fn tell_progress(done: u32) {
    static mut TOLD: u32 = 0;
    let share = 0x64000 / LOADED.1;
    let percent = (LOADED.0 * share + done.min(share)) >> 12;
    if percent != TOLD { TOLD = percent; super::live::say(super::live::Event::Opening(percent.min(100) as u8)) }
}
/// Which of the client's parts exist.
pub unsafe fn standing() -> String {
    let app = r64(img(APP));
    let modules: Vec<String> = if app == 0 { Vec::new() } else { (0..7).map(|k| { let m = r64(app + 0x448 + 8 * k); if m == 0 { "-".into() } else { format!("{:x}/{:x}", r32(m + 8), r32(m + 12)) } }).collect() };
    format!("client {:x}, application {app:x} [{}], launcher {:x}", r64(img(CLIENT)), modules.join(" "), r64(img(LAUNCHER)))
}
/// The client stands at its main loop with everything a replay is opened with.
pub unsafe fn ready() -> bool { r64(img(APP)) != 0 && r64(img(LAUNCHER)) != 0 && r64(img(CLIENT)) != 0 && (0..7).all(|k| r64(r64(img(APP)) + 0x448 + 8 * k) != 0) }
/// The engine sleeps while it waits for the loading: the clock moves on and the client's frame runs. The frame is the main thread's: when another
/// one sleeps (the one that writes the points, while `leave` waits for it) the match would go on in the middle of being taken down.
pub unsafe fn nap(ms: u32) { if OPENING { system::advance(ms.max(1)); if system::machine().thread == OPENER { frame(16) } } }

/// The client's own way for a replay on its command line (0x1377990 from 0x1377c15, "Run (ToMap)"): the loading requests that wait are
/// done, the one for the main menu (0x1374600) is not made. The replay's own requests follow in `replay`, then 0x694050 (0x1377cb7).
pub unsafe fn without_the_menu() {
    let way = memory(0x1000);
    w32(way, 0x101);
    w64(way + 8, img(0x27cc2a0)); // "Run (ToMap)"
    call(Target::Rva(0x271620), &[]);
    call(Target::Rva(0xd0c660), &[way]);
    WITHOUT_THE_MENU = true;
}

/// First half of 0xcc5840, up to 0xcc5968. A state saved after the client left its match (decomp/scripts/port/leave.py) has nothing to leave.
unsafe fn leave() {
    let app = r64(img(APP));
    let modules: Vec<u64> = (0..7).map(|k| r64(app + 0x448 + 8 * k)).collect();
    if modules.iter().all(|m| r32(m + 12) == 0) { return }
    run(0x19d50f0, &[img(0x393d6f0)]); // until the last point (rewind.rs) is written: its thread still reads the match that is taken down here
    for k in [5, 4] { if r32(modules[k] + 8) & 1 != 0 { run(0xddaf20, &[modules[k]]); } }
    for m in &modules { if r32(m + 8) & 3 == 3 { run(0xddaf80, &[*m]); } }
    run(0xccb700, &[app]);
    // The menu stands again (0xcc5914..0xcc5963, the same code as 0xcc2ee0): bit 0 of +0x1d0 of the application. Only with it does 0xcc6780
    // in `load` show the frame GameUI (0x648450), made anew for every match and hidden until then: without it the next match is black.
    run(0xcc2ee0, &[app]);
    if (0..7).any(|k| r32(r64(app + 0x448 + 8 * k) + 12) != 0) { stop("the match in memory was not left") }
}

/// What is launched: +0x100c0 of the launch data, the word that says it.
#[derive(Clone, Copy, PartialEq)]
enum Launched { Map = 1, Replay = 2 }
/// The launch data of the "watch replay" button for the replay, then the launcher until every file is there. For a map (a file of the
/// data folder, as `maps\\heroes\\singleplayermaps\\(10)trymemode.stormmap`): what the game's own "try" button gives (0x113a5c0).
unsafe fn launch(path: &str, what: Launched) {
    let launcher = r64(img(LAUNCHER));
    let kept = r64(img(0x307e500)) + 0x558;
    let old = r64(kept);
    w64(kept, 0);
    let (data, name) = (memory(0x40000), memory(0x1000));
    run(0x25ae50, &[data]);
    if path.len() > 0xf00 { stop("the replay's path is too long") }
    put(name + 0x20, path.as_bytes());
    w64(name, name + 0x20);
    w64(name + 8, path.len() as u64);
    w32(data + 0x100c0, what as u32);
    // A path is a string of at most 0x104 characters kept inside (its 0xfc bytes from +0x10 on are the rest of that string) and at +0x110 four
    // numbers: its length (0x2d0cf0 counts by it), then where its root, name and ending begin, -1 as 0x25ae50 leaves them: not looked up yet.
    if what == Launched::Map {
        run(0x282620, &[data + 0x100c8, name, 0]);
        w32(data + 0x101d8, path.len() as u32);
        run(0xddd8f0, &[data, 3]);
    } else {
        run(0x282620, &[data + 0x101e8, name, 0]);
        w32(data + 0x10308, u32::MAX);
        run(0xddd8f0, &[data, 0x11]);
    }
    if run(0xcff800, &[launcher, data]) & 1 == 0 { stop("the launcher is busy") }
    w32(launcher + 0x193f0, 0);
    run(0xcff6b0, &[launcher, launcher + 0x28, 1]);
    if r32(launcher + 0x20) == 2 { deliver(launcher) }
    if r32(launcher + 0x20) != 8 || r32(launcher + 8) != 0 { stop(&format!("the launcher's state is {}, its result {:x}", r32(launcher + 0x20), r32(launcher + 8))) }
    KEPT = (kept, old);
}
static mut KEPT: (u64, u64) = (0, 0);

/// The download library's answer (the event of 0xcfc510): the map's files out of Battle.net's cache on this computer.
unsafe fn deliver(launcher: u64) {
    let cache = std::path::Path::new(&std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into())).join("Blizzard Entertainment").join("Battle.net").join("Cache");
    let (count, rows) = (r32(launcher + 0x190f8) as u64, r64(launcher + 0x19108));
    let event = memory(0x1000 + 0x170 * (count as usize + 1));
    let (out, mut missing) = (event + 0x1000, Vec::new());
    for i in 0..count {
        let (row, at) = (rows + i * 0x1a0, out + i * 0x170);
        let key: [u8; 0x28] = rd(row);
        let digest: String = key[8..].iter().map(|b| format!("{b:02x}")).collect();
        let kind: String = key[..4].iter().take_while(|c| **c != 0).map(|c| *c as char).collect();
        let path = cache.join(&digest[..2]).join(&digest[2..4]).join(format!("{digest}.{kind}"));
        if !path.exists() { missing.push(path.display().to_string()) }
        let path = path.display().to_string();
        w32(at, 0); w32(at + 4, 3); w16(at + 8, 0);
        put(at + 10, &key);
        w32(at + 0x38, (path.len() as u32) << 2 | r32(row + 0x68) & 3);
        w32(at + 0x3c, r32(row + 0x6c) & !2);
        put(at + 0x40, path.as_bytes());
        w32(at + 0x148, path.len() as u32);
        for k in 1..4 { w32(at + 0x148 + 4 * k, u32::MAX) } // parts of the path: not looked up yet
    }
    if !missing.is_empty() { stop(&format!("map files are not in Battle.net's cache (open the replay in the game once): {}", missing.join("; "))) }
    w32(event + 0x18, r32(launcher + 0x368c0)); w32(event + 0x1c, 0); w64(event + 0x20, event + 0x100);
    w32(event + 0x100, count as u32); w32(event + 0x104, count as u32); w64(event + 0x108, 0); w64(event + 0x110, out);
    run(0xcfc510, &[launcher, event]);
}

/// The loading runner 0xd0c7f0 without its drawing.
unsafe fn load() {
    let launcher = r64(img(LAUNCHER));
    let (mut requests, mut node) = (Vec::new(), r64(img(0x379be98)));
    while node != 0 && node & 3 == 0 && requests.len() < 20 { requests.push(node - 8); node = r64(node + 8) }
    requests.retain(|r| !LEFT_OUT[..if super::screen::ON { 1 } else { 2 }].contains(&r64(*r).wrapping_sub(BASE)));
    let page = memory(0x10000);
    run(0x274bd0, &[page, system::progress(), 1]);
    run(0xe0de20, &[img(0x2f76ec0)]);
    for (n, request) in requests.iter().enumerate() {
        LOADED = (n as u32, requests.len() as u32);
        tell_progress(0);
        let child = page + 0x1000 + 0x200 * n as u64;
        run(0x274b60, &[child, page, 0x64000 / requests.len() as u64]);
        let apply = (r64(r64(*request) + 8) - BASE) as u32;
        let began = std::time::Instant::now();
        let failed = run(apply, &[*request, child]) as u32;
        println!("loading {} of {}: {apply:x}, {:.1} s", n + 1, requests.len(), began.elapsed().as_secs_f32());
        if failed != 0 || r32(launcher + 8) != 0 { stop(&format!("the loading request {apply:x} failed: {failed:x}, launcher {:x}", r32(launcher + 8))) }
    }
    run(0xddad40, &[img(0x379be90)]); // the requests are done and gone, as at the end of 0xdda8b0: another replay brings its own
    if run(0x657980, &[]) as u8 == 0 { stop("the game is not running after the loading") }
    run(0x679f20, &[]);
    let c = client();
    quiet();
    call(Target::Address(r64(r64(c) + 0x350)), &[c, 4]); // the client plays
    run(0x66f8e0, &[r64(img(0x338b2e8))]);
    run(0xe0db90, &[img(0x2f76ec0)]);
    let app = r64(img(APP));
    run(0xcc42f0, &[app, 5]);
    run(0xcc6780, &[app]);
    run(0x13804e0, &[]);
    if r32(launcher + 0x20) == 0 { run(0xcf9fc0, &[launcher, 0]); }
    w64(KEPT.0, KEPT.1);
    let network = r64(img(0x3b7c6c0));
    if network != 0 && TELEMETRY == r64(network + 0x18) + 0x48 { w8(TELEMETRY, r8(TELEMETRY) | 1) }
}

/// A match without a replay, on a map of the data folder (`PLAY_DATA`).
pub unsafe fn map(path: &str) {
    OPENER = system::machine().thread;
    OPENING = true;
    leave();
    println!("no match is open");
    launch(path, Launched::Map);
    println!("the launcher has the map");
    load();
    if WITHOUT_THE_MENU { run(0x694050, &[]); }
    OPENING = false;
}
pub unsafe fn replay(path: &str) {
    if path.to_ascii_lowercase().ends_with(".stormmap") { return map(path) }
    let path = std::fs::canonicalize(path).unwrap_or_else(|e| stop(&format!("the replay cannot be opened: {e}")));
    let path = path.display().to_string();
    OPENER = system::machine().thread;
    OPENING = true;
    leave();
    println!("no match is open");
    launch(path.strip_prefix("\\\\?\\").unwrap_or(&path), Launched::Replay);
    println!("the launcher has the replay");
    load();
    if WITHOUT_THE_MENU { run(0x694050, &[]); }
    OPENING = false;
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
