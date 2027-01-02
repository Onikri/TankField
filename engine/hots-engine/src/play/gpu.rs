//! Which of the engine's calls the video card fails at. `PLAY_GPU=1`: every call that gives the card work is followed by a wait until
//! that work is done, so the last one before a lost device is the one; it is told with all it was set to. `PLAY_GPU=2`: nobody waits,
//! the device is asked at every picture alone. `PLAY_GPU=3`: nobody waits, but after every call the card writes its number into a fence of
//! the client's device, which outlives the engine's one: the first number that is missing is the call the card stood at. For failures that
//! are gone as soon as somebody waits. Without the word nothing here is ever called.
use super::system::Machine;
use super::boot;
use crate::rt::*;
use std::collections::HashMap;
use std::time::Instant;

/// ID3D11DeviceContext's methods that give the card work.
const WORKS: [(u64, &str); 21] = [
    (12, "DrawIndexed"), (13, "Draw"), (15, "Unmap"), (20, "DrawIndexedInstanced"), (21, "DrawInstanced"), (38, "DrawAuto"), (39, "DrawIndexedInstancedIndirect"),
    (40, "DrawInstancedIndirect"), (41, "Dispatch"), (42, "DispatchIndirect"), (46, "CopySubresourceRegion"), (47, "CopyResource"), (48, "UpdateSubresource"),
    (49, "CopyStructureCount"), (50, "ClearRenderTargetView"), (51, "ClearUnorderedAccessViewUint"), (52, "ClearUnorderedAccessViewFloat"), (54, "GenerateMips"),
    (57, "ResolveSubresource"), (58, "ExecuteCommandList"), (110, "ClearState"),
];
struct Watch { device: u64, context: u64, asked: u64, waits: bool, marks: Option<Marks>, by: HashMap<u64, usize>, calls: u64, slowest: (f64, String), began: Instant, last: Vec<String>, is_lost: bool }
static mut WATCH: Option<Watch> = None;
/// The fence as the client's device and as the engine's context see it, and what was asked for since, the oldest first.
struct Marks { here: u64, there: u64, context: u64, asked: std::collections::VecDeque<(u64, String)> }
/// So many calls are remembered: more than the card is ever behind.
const REMEMBERED: usize = 6000;

unsafe fn method(object: u64, k: u64, args: &[u64]) -> u64 {
    let f: extern "system" fn(u64, u64, u64, u64, u64, u64, u64, u64, u64) -> u64 = std::mem::transmute(r64(r64(object) + 8 * k));
    let a = |n: usize| args.get(n).copied().unwrap_or(0);
    f(object, a(0), a(1), a(2), a(3), a(4), a(5), a(6), a(7))
}
/// The device has just been made.
pub unsafe fn made(m: &mut Machine, device: u64, context: u64) {
    let Some(how) = std::env::var_os("PLAY_GPU") else { return };
    let waits = how == "1";
    let marks = if how == "3" { (*std::ptr::addr_of!(super::live::SURFACE)).as_ref().and_then(|s| super::surface::marks(s, device, context).map_err(|why| println!("no marks: {why}")).ok()).map(|[here, there, context]| Marks { here, there, context, asked: Default::default() }) } else { None };
    let mut by = HashMap::new();
    for (k, (at, name)) in WORKS.iter().enumerate() {
        let f = r64(r64(context) + 8 * at);
        if waits || marks.is_some() { m.names.insert(f, format!("screen!gpu {name}")); m.answers.remove(&f); super::system::forget_last() }
        by.insert(f, k);
    }
    let what = [0u32; 2]; // D3D11_QUERY_EVENT
    let mut asked = 0u64;
    method(device, 24, &[what.as_ptr() as u64, &mut asked as *mut u64 as u64]);
    WATCH = Some(Watch { device, context, asked, waits, marks, by, calls: 0, slowest: (0.0, String::new()), began: Instant::now(), last: Vec::new(), is_lost: false });
}
unsafe fn reason(device: u64) -> u32 { method(device, 39, &[]) as u32 }
/// Waits for all the card was given. None: it was lost.
unsafe fn done(w: &Watch) -> Option<f64> {
    let began = Instant::now();
    method(w.context, 28, &[w.asked]);
    loop {
        let mut is = 0u32;
        match method(w.context, 29, &[w.asked, &mut is as *mut u32 as u64, 4, 0]) as u32 { 0 if is != 0 => break, r if r as i32 >= 0 => {}, _ => return None }
        if began.elapsed().as_millis() > 2 { std::thread::sleep(std::time::Duration::from_micros(200)) }
        if began.elapsed().as_secs() > 60 { return None }
    }
    (reason(w.device) == 0).then(|| began.elapsed().as_secs_f64() * 1e3)
}
unsafe fn release(x: u64) { if x != 0 { method(x, 2, &[]); } }
/// A resource behind a view, in words.
unsafe fn seen(view: u64) -> String {
    if view == 0 { return "-".into() }
    let mut of = 0u64;
    method(view, 7, &[&mut of as *mut u64 as u64]);
    let r = resource(of);
    release(of);
    r
}
unsafe fn resource(of: u64) -> String {
    if of == 0 { return "-".into() }
    let mut kind = 0u32;
    method(of, 7, &[&mut kind as *mut u32 as u64]);
    let mut d = [0u32; 11];
    method(of, 10, &[d.as_mut_ptr() as u64]);
    match kind { 1 => format!("buffer {} bytes usage {} bind {:x} misc {:x} stride {}", d[0], d[1], d[2], d[4], d[5]), 3 => format!("{}x{} levels {} layers {} format {} samples {} bind {:x} misc {:x}", d[0], d[1], d[2], d[3], d[4], d[5], d[8], d[10]), k => format!("kind {k} {d:?}") }
}
/// All a draw is made with.
unsafe fn state(c: u64) -> String {
    let mut out = String::new();
    let mut one = |name: &str, text: String| { out += &format!("    {name}: {text}\n") };
    let (mut targets, mut depth) = ([0u64; 8], 0u64);
    method(c, 89, &[8, targets.as_mut_ptr() as u64, &mut depth as *mut u64 as u64]);
    for (k, t) in targets.iter().enumerate().filter(|t| *t.1 != 0) { one(&format!("target {k}"), seen(*t)); release(*t) }
    if depth != 0 { one("depth", seen(depth)); release(depth) }
    for (name, k) in [("pixel shader", 74u64), ("vertex shader", 76)] { let mut s = 0u64; method(c, k, &[&mut s as *mut u64 as u64, 0, 0]); one(name, format!("{s:x}")); release(s) }
    for (name, k) in [("pixel", 73u64), ("vertex", 84)] {
        let mut views = [0u64; 32];
        method(c, k, &[0, 32, views.as_mut_ptr() as u64]);
        for (n, v) in views.iter().enumerate().filter(|v| *v.1 != 0) { one(&format!("{name} texture {n}"), seen(*v)); release(*v) }
    }
    for (name, k) in [("pixel", 77u64), ("vertex", 72)] {
        let mut all = [0u64; 14];
        method(c, k, &[0, 14, all.as_mut_ptr() as u64]);
        for (n, v) in all.iter().enumerate().filter(|v| *v.1 != 0) { one(&format!("{name} constants {n}"), resource(*v)); release(*v) }
    }
    let (mut all, mut strides, mut from) = ([0u64; 8], [0u32; 8], [0u32; 8]);
    method(c, 79, &[0, 8, all.as_mut_ptr() as u64, strides.as_mut_ptr() as u64, from.as_mut_ptr() as u64]);
    for (n, v) in all.iter().enumerate().filter(|v| *v.1 != 0) { one(&format!("vertices {n}"), format!("{} stride {} from {}", resource(*v), strides[n], from[n])); release(*v) }
    let (mut index, mut format, mut at) = (0u64, 0u32, 0u32);
    method(c, 80, &[&mut index as *mut u64 as u64, &mut format as *mut u32 as u64, &mut at as *mut u32 as u64]);
    if index != 0 { one("indices", format!("{} format {format} from {at}", resource(index))); release(index) }
    let mut shape = 0u32;
    method(c, 83, &[&mut shape as *mut u32 as u64]);
    one("topology", shape.to_string());
    out
}
fn code(r: u32) -> &'static str { match r { 0x887a_0005 => "removed", 0x887a_0006 => "hung: by commands of this device", 0x887a_0007 => "reset: by commands of another", 0x887a_0020 => "the driver's own error", 0x887a_0001 => "a call that is not allowed", 0 => "is there", _ => "?" } }

pub unsafe fn called(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let at = m.target;
    let Some(w) = (*std::ptr::addr_of_mut!(WATCH)).as_mut().filter(|w| a[0] == w.context && !w.is_lost) else { return boot::as_it_is(m, a) };
    let (k, name) = WORKS[w.by[&at]];
    w.calls += 1;
    let is_draw = matches!(k, 12 | 13 | 20 | 21 | 38 | 39 | 40 | 41 | 42);
    let mut text = format!("call {} {name} {:x} {:x} {:x} {:x} {:x}", w.calls, a[1], a[2], a[3], a[4], a[5]);
    if matches!(k, 46 | 47) { let (to, from) = (a[1], if k == 47 { a[2] } else { a[6] }); text += &format!("\n    to {}\n    from {}", resource(to), resource(from)) }
    if matches!(k, 15 | 48) { text += &format!("\n    into {}", resource(a[1])) }
    let r = boot::as_it_is(m, a);
    if k == 15 { return r } // what is written is taken with the next draw
    if let Some(marks) = &mut w.marks {
        if is_draw { text += &format!("\n{}", state(w.context)) }
        marks.asked.push_back((w.calls, text));
        if marks.asked.len() > REMEMBERED { marks.asked.pop_front(); }
        method(marks.context, 147, &[marks.there, w.calls]);
        return r
    }
    match done(w) {
        Some(ms) => { if ms > w.slowest.0 { w.slowest = (ms, text.clone()); if ms > 300.0 { println!("the video card took {ms:.0} ms for {text}\n{}", if is_draw { state(w.context) } else { String::new() }) } } }
        None => {
            w.is_lost = true;
            let why = reason(w.device);
            println!("THE VIDEO CARD WAS LOST {:.1} s after the device was made, {why:x} ({}), at {text}\n{}before it:\n{}", w.began.elapsed().as_secs_f64(), code(why), state(w.context), w.last.join("\n"));
        }
    }
    w.last.push(text);
    if w.last.len() > 12 { w.last.remove(0); }
    r
}
/// Another picture is finished.
pub unsafe fn picture(number: u64) {
    let Some(w) = (*std::ptr::addr_of_mut!(WATCH)).as_mut().filter(|w| !w.is_lost) else { return };
    static mut FARTHEST: u64 = 3;
    let lag = super::surface::LAG.load(std::sync::atomic::Ordering::Relaxed);
    if lag > FARTHEST { FARTHEST = lag; println!("picture {number}: the engine is {lag} pictures ahead of the card") }
    let why = reason(w.device);
    if let Some(marks) = w.marks.as_ref().filter(|_| why != 0) {
        let done = method(marks.here, 8, &[]);
        println!("the card has finished call {done} of {}; the last ones it did and the first ones it did not:", w.calls);
        for (n, text) in marks.asked.iter().filter(|one| one.0 + 3 > done && one.0 <= done + 12) { println!("{} {text}", if *n <= done { "done" } else { "NOT DONE" }) }
    }
    if why != 0 { w.is_lost = true; println!("THE VIDEO CARD WAS LOST by picture {number}, {:.1} s after the device was made, {why:x} ({})", w.began.elapsed().as_secs_f64(), code(why)) }
    if w.waits && number % 200 == 0 { println!("picture {number}: {} calls, the longest {:.1} ms: {}", w.calls, w.slowest.0, w.slowest.1.lines().next().unwrap_or("")); w.slowest = (0.0, String::new()) }
}
/// Why a device is gone, for the text one reads.
pub unsafe fn lost(device: u64) -> Option<String> {
    let why = if device == 0 { 0 } else { reason(device) };
    (why != 0).then(|| format!("{why:x} ({})", code(why)))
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
