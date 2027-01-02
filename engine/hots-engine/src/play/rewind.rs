//! Back to an earlier loop, the way the game does it for its own replay bar (0xd002f0, a method of the match's module): the game saves
//! itself every so many loops of a replay (0x13472f0, called by the frame), goes back to the nearest point and runs on from there.
use super::{call, live, Target};
use crate::rt::*;
use std::time::Instant;

/// `13472f0(loop, how)`: 1 for a replay (every 160 loops and the first), 2 where the match stands when the bar is used.
pub const SAVES: u32 = 0x13472f0;
const GOES: u32 = 0xd002f0;
/// The points, the oldest first: their address, their number; an entry begins with its loop.
const POINTS: (u64, u64) = (0x393d890, 0x393d898);
/// Puts all of the script's dialogs that hang on a unit (0x9f5550) to their units (0x9f58b0 for each). On the way back that is done when a
/// dialog is read (0x9f37c0), and 0x795c60 leaves it where it is without the unit's actor, which is read later: in the middle of the picture.
const PLACES: u32 = 0x9f5840;
/// The engine is on its way back.
pub static mut BUSY: bool = false;
pub static mut WRITTEN: Option<&'static Port> = None;

pub unsafe fn points() -> Vec<u32> { (0..r64(img(POINTS.1))).map(|k| r32(r64(r64(img(POINTS.0)) + 8 * k))).collect() }

/// The native bar can also keep one transient checkpoint past the last
/// periodic one. Only pin clean replay state at a completed loop boundary.
pub unsafe fn pin(at: u32) -> bool {
    let Some(save) = WRITTEN else { return false };
    if !points().last().is_some_and(|last| *last < at) { return false }
    let mut args = [0; 16];
    args[0] = at as u64;
    args[1] = 2;
    at_the_boundary(|| { (save.run)(&args); });
    points().contains(&at)
}

/// Writes a point with the engine's clock of the picture at the boundary of the loop. The frame (0x132a9c0) leaves that clock at a part of the
/// next loop (0x66e1c0, by the machine's time), and a point keeps it (0x642fb0 reads 0x338b2e0 and 0x338b5a4). On the way back 0xd012b0 itself
/// takes a step of the scene by it (0x664300 > 0x74fcd0), and our first picture is the boundary: the scene would go back in time. A missile keeps
/// two samples of its way only, 1/32 s apart at most, and with both of them later than the time asked for 0x1c3b170 and 0x1c3cf40 read at -1.
unsafe fn at_the_boundary(write: impl FnOnce()) {
    const PICTURE: u32 = 0x66e1c0;
    const PART: u64 = 0x338b2e0;
    let part = r32(img(PART));
    XMM[0] = 0;
    call(Target::Rva(PICTURE), &[]);
    write();
    XMM[0] = part as u128;
    call(Target::Rva(PICTURE), &[]);
}

/// Not where the match stands when it is left backwards: what was done since the loop began is in such a point already and would be done again.
pub unsafe fn save(args: &[u64]) -> u64 {
    if args[1] == 2 { return 0 }
    let began = Instant::now();
    let before = points();
    at_the_boundary(|| drop((WRITTEN.unwrap().run)(args)));
    if points() != before { live::point(args[0] as u32); println!("a point at loop {}, {:.3} s", args[0] as u32, began.elapsed().as_secs_f32()); }
    0
}
/// On the way back the interface is made anew (0x655af0) and read from the point (0x642fb0, the fourth part of 0x6b38c0) when the units are
/// there again but what they point to is not: until the parts from 0x1ac0880 on are read, a unit holds the number of its actor and not its
/// address (+0x210; 0x3030001 for one). The buffs of the unit a panel shows (0x8602b0) ask for the actor (0x9b4470, whose callers take 0 for
/// one that is not there), so in these two there is none. Nor in 0xa05750, which reads the mode of the interface: out of the full screen a match
/// ends in, the panels come back at once and ask the same.
pub const MADE_ANEW: [u32; 4] = [0x655af0, 0x9b4470, 0x642fb0, 0xa05750];
pub static mut ASKED: [Option<&'static Port>; 4] = [None; 4];
static mut WITHOUT_LOOKS: bool = false;
pub unsafe fn interface(args: &[u64]) -> u64 { without_looks(0, args) }
pub unsafe fn interface_read(args: &[u64]) -> u64 { without_looks(2, args) }
pub unsafe fn interface_mode(args: &[u64]) -> u64 { without_looks(3, args) }
unsafe fn without_looks(k: usize, args: &[u64]) -> u64 {
    WITHOUT_LOOKS = BUSY;
    let result = (ASKED[k].unwrap().run)(args);
    WITHOUT_LOOKS = false;
    result
}
pub unsafe fn actor(args: &[u64]) -> u64 { if WITHOUT_LOOKS && r64(args[0] + 0x210) >> 32 == 0 { 0 } else { (ASKED[1].unwrap().run)(args) } }
/// Room for `n` bytes in a stream (0x272730). A stream in memory (its +0x30 is 0xe08350 > 0x1f23030) opens its window for every single value
/// anew, through four functions, and a point has some hundred thousand of them. The usual case, a page that is there already and nothing that
/// stood over its end, is done here at once; all others go the engine's way.
pub const ROOM: u32 = 0x272730;
pub static mut ROOMS: Option<&'static Port> = None;
pub unsafe fn room(args: &[u64]) -> u64 {
    let (s, n) = (args[0], args[1] as u32);
    let (at, mut start, end) = (r32(s + 0x2c), r32(s + 0x10), r32(s + 0x14));
    let then = at.wrapping_add(n);
    if at < start || then > end {
        let (size, pages) = (r32(s + 0x18), r32(s + 0x40));
        if r64(r64(s) + 0x30) != img(0xe08350) || size == 0 || at / size >= pages || pages > r32(s + 0x48) || end.wrapping_sub(start) > size { return (ROOMS.unwrap().run)(args) }
        start = at / size * size;
        w32(s + 0x14, then);
        w32(s + 0x10, start);
        w64(s + 8, r64(r64(s + 0x50) + 8 * (at / size) as u64));
    }
    w32(s + 0x1c, r32(s + 0x1c).min(at));
    w32(s + 0x20, r32(s + 0x20).max(then));
    w32(s + 0x2c, then);
    w32(s + 0x30, r32(s + 0x30).max(then));
    r64(s + 8) + (at.wrapping_sub(start)) as u64
}
/// The points behind `loop` belong to a match that is no longer this one.
pub unsafe fn forget(after: u32) {
    if points().iter().all(|p| *p <= after) { return }
    call(Target::Rva(0x19d50f0), &[img(0x393d6f0)]); // until the last one is written, as 0x13472f0 waits before it takes one out
    while let Some(k) = points().iter().position(|p| *p > after) { call(Target::Rva(0x1347840), &[img(POINTS.0), r64(img(POINTS.0)) + 8 * k as u64]); }
}
/// To the last point that is not behind `loop`: its loop.
pub unsafe fn back(to: u32) -> Option<u32> {
    let at = points().into_iter().filter(|p| *p <= to).last()?;
    let module = call(Target::Rva(0xcc6720), &[r64(img(0x3770830)), 6]); // the one the loading (0xe0b820) starts the match with
    if module == 0 { return None }
    w32(module + 0x14, at);
    BUSY = true;
    call(Target::Rva(GOES), &[module]);
    BUSY = false;
    if super::screen::ON { call(Target::Rva(PLACES), &[]); }
    Some(at)
}

/// `1ac7260(view, how)`: the scene a view of the interface shows (a hero's portrait), made when it has none (+0x1ae8). A view that was read from a
/// point has a name for it (+0x1af0, a string: made of its actor's number, 0x1ac6bb0), and a scene of that name is taken from the list of all when
/// it belongs to no other view (+8). When it does, the answer is 0, and the callers (0x7f96f0) read from it at once. On the way back that
/// happens: the name of the point is one that has been given out again meanwhile. Such a view gets a scene of its own, as one without a name does.
const SCENE: u32 = 0x1ac7260;
static mut SCENES: Option<&'static Port> = None;
unsafe fn scene(args: &[u64]) -> u64 {
    let made = (SCENES.unwrap().run)(args);
    let view = args[0];
    if made != 0 || view == 0 { return made }
    let text = |s: u64| {
        let at = if r32(s + 4) & 2 == 0 { s + 8 } else { r64(s + 8) };
        String::from_utf8_lossy(std::slice::from_raw_parts(at as *const u8, (r32(s) >> 2).min(120) as usize)).into_owned()
    };
    println!("the scene {:?} of a view belongs to another one: it gets its own", text(view + 0x1af0));
    let nothing = [img(0x2642724), 0];
    call(Target::Rva(0x282620), &[view + 0x1af0, nothing.as_ptr() as u64]);
    (SCENES.unwrap().run)(args)
}
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    if p.rva != SCENE { return None }
    SCENES = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: scene })))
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
