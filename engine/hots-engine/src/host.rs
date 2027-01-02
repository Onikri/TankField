//! The ports inside the running engine: the lab (decomp/scripts/recomp/attach.py, `ports`) puts them in the place of single
//! functions of the engine's translation, whose register file and call table they use. For whole-match comparisons only.
#![allow(static_mut_refs)]
use crate::rt::*;
use std::collections::HashMap;

/// The head of the translation's register file (decomp/scripts/recomp/rt/lib.rs, struct C).
#[repr(C, align(16))]
pub struct Cpu { r: [u64; 16], x: [[u64; 2]; 16], ip: u64, b: u64, ix: u64 }
static mut CPU: *mut Cpu = std::ptr::null_mut();
static mut CALL: usize = 0;
static mut BOUND: Vec<Option<&'static Port>> = Vec::new();
pub static mut ENTERED: Vec<u32> = Vec::new();
static mut KNOWN: usize = usize::MAX; // from this place on BOUND holds ports the translation does not know

fn table() -> HashMap<u32, &'static Port> { crate::ports().map(|p| (p.rva, p)).collect() }
#[no_mangle] pub unsafe extern "C" fn ports_start(cpu: *mut Cpu, call: usize, base: u64) { CPU = cpu; CALL = call; BASE = base; CALLER = original }
#[no_mangle] pub extern "C" fn ports_count() -> u32 { table().len() as u32 }
#[no_mangle] pub unsafe extern "C" fn ports_list(out: *mut u32) { for (k, r) in table().keys().enumerate() { *out.add(k) = *r } }
#[no_mangle] pub unsafe extern "C" fn ports_bind(index: u64, rva: u32) {
    let i = index as usize;
    if BOUND.len() <= i { BOUND.resize(i + 1, None); ENTERED.resize(i + 1, 0) }
    static mut ALL: Option<HashMap<u32, &'static Port>> = None;
    BOUND[i] = ALL.get_or_insert_with(table).get(&rva).copied();
}
#[no_mangle] pub unsafe extern "C" fn ports_fill(byte: u32) { FILL = byte as u8 }
/// After a fault inside a port: nothing is running.
#[no_mangle] pub unsafe extern "C" fn ports_reset() { SP = 0; DEPTH = 0 }
/// RVAs of the ports entered since the last call; their count.
#[no_mangle] pub unsafe extern "C" fn ports_entered(out: *mut u32) -> u32 {
    let mut n = 0;
    for i in 0..ENTERED.len().min(KNOWN) { if ENTERED[i] != 0 { ENTERED[i] = 0; *out.add(n) = BOUND[i].unwrap().rva; n += 1 } }
    n as u32
}
#[no_mangle] pub extern "C" fn ports_entry() -> u64 { entry as usize as u64 }

/// A page of a file: the depth, then the RVAs of the ports that are running; text of a panic from byte 4096 on. It is
/// still there when the process is not.
static mut WATCH: *mut u32 = std::ptr::null_mut();
static mut DEPTH: usize = 0;
#[no_mangle] pub unsafe extern "C" fn ports_watch(at: *mut u32) {
    WATCH = at;
    std::panic::set_hook(Box::new(|why| {
        let text = why.to_string();
        let n = text.len().min(3000);
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), (WATCH as *mut u8).add(4096), n) }
    }));
}
/// What one function that only exists as machine code does, seen from outside: its arguments, the message its second one
/// points to, the ports it calls with their arguments and results, its result. Rows of 16 words: kind, RVA, then
/// 1 it is entered: rcx rdx r8 r9, four stack arguments; 5 the first 14 words of the message; 2 a port is entered below it:
/// the same as 1 and where the call returns to (0: a jump); 4 that call's rax; 3 its own rax.
static mut WITNESS: (u32, u32) = (0, 0);
/// The rows' place, given by the host (a mapped file: this library's own heap is the engine's while the engine runs), the
/// first word of its first row counts them.
static mut SEEN: (*mut [u64; 16], usize) = (std::ptr::null_mut(), 0);
static mut INSIDE: u64 = 0;
#[no_mangle] pub unsafe extern "C" fn ports_witness(rva: u32, end: u32, at: *mut [u64; 16], room: u64) { WITNESS = (rva, end); SEEN = (at, room as usize) }
unsafe fn keep(row: [u64; 16]) {
    let n = (*SEEN.0)[0] as usize + 1;
    if n < SEEN.1 { *SEEN.0.add(n) = row; (*SEEN.0)[0] = n as u64 }
}
unsafe fn seen(kind: u64, rva: u32, c: &Cpu, rsp: u64, back: u64) {
    let mut row = [kind, rva as u64, c.r[1], c.r[2], c.r[8], c.r[9], 0, 0, 0, 0, back, 0, 0, 0, 0, 0];
    for k in 0..4 { row[6 + k] = r64(rsp + 0x28 + 8 * k as u64) }
    keep(row);
}
unsafe fn seen_result(kind: u64, rva: u32, rax: u64) { let mut row = [0; 16]; row[..3].copy_from_slice(&[kind, rva as u64, rax]); keep(row) }

/// The translation enters a port: arguments from its registers and stack, the result and the return address back.
unsafe extern "C" fn entry(c: *mut Cpu) {
    let c = &mut *c;
    let i = c.ix as usize;
    let port = BOUND[i].unwrap_unchecked();
    if ENTERED[i] == 0 && !WATCH.is_null() { // the ports in the order of their first entry: from byte 7168 on a count and the last 255
        let (list, n) = (WATCH.add(1792), *WATCH.add(1792));
        *list.add(1 + n as usize % 255) = port.rva;
        *list = n + 1;
    }
    ENTERED[i] = ENTERED[i].wrapping_add(1);
    let (rsp, before) = (c.r[4], SP);
    let back = r64(rsp);
    let mut args = [c.r[1], c.r[2], c.r[8], c.r[9], 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for k in 4..port.args.len() { args[k] = r64(rsp + 0x28 + 8 * (k as u64 - 4)) }
    SP = rsp;
    let witness = INSIDE != 0; // the outermost port below it, also when machine code lies between: the return address tells
    if witness { seen(2, port.rva, c, rsp, if rsp == INSIDE { 0 } else { back - BASE }) }
    let inside = if witness { std::mem::replace(&mut INSIDE, 0) } else { INSIDE };
    let kept = [c.r[3], c.r[5], c.r[6], c.r[7], c.r[12], c.r[13], c.r[14], c.r[15]];
    if !WATCH.is_null() { DEPTH += 1; *WATCH = DEPTH as u32; if DEPTH < 1000 { *WATCH.add(DEPTH) = port.rva } }
    for k in 0..6 { XMM[k] = std::mem::transmute(c.x[k]) }
    if i == SPY_ROOT.0 { root_in() }
    let result = (port.run)(&args[..port.args.len()]);
    if i == SPY_ROOT.0 { root_out() }
    for k in 0..6 { c.x[k] = std::mem::transmute(XMM[k]) }
    if !WATCH.is_null() { DEPTH -= 1; *WATCH = DEPTH as u32 }
    [c.r[3], c.r[5], c.r[6], c.r[7], c.r[12], c.r[13], c.r[14], c.r[15]] = kept;
    SP = before;
    // without a result rax stays: what the caller had there (the stack cookie's check keeps it) or an inner call left
    if port.result > 0 && !port.float_result { c.r[0] = result }
    if witness { INSIDE = inside; seen_result(4, port.rva, c.r[0]) }
    w64(rsp, back); // a jump to another function put its own return address here
    c.ip = back;
    c.r[4] = rsp + 8;
}
/// What engine functions read of rcx, rdx, r8, r9: RVA -> bit k surely, bit 4+k at most (widths_sure.tsv, widths_code.tsv).
static mut READS: Option<HashMap<u32, u8>> = None;
/// (port, callee, argument, 1 surely read / 0 may be read) of every call that left such an argument out.
static mut MISSING: Option<std::collections::HashSet<(u32, u32, u32, u32)>> = None;
#[no_mangle] pub unsafe extern "C" fn ports_reads(rows: *const u32, count: u64) {
    let rows = std::slice::from_raw_parts(rows, count as usize * 2);
    READS = Some(rows.chunks(2).map(|r| (r[0], r[1] as u8)).collect());
    MISSING = Some(Default::default());
}
#[no_mangle] pub unsafe extern "C" fn ports_missing(out: *mut u32, room: u32) -> u32 {
    let Some(found) = MISSING.as_ref() else { return 0 };
    for (n, m) in found.iter().take(room as usize).enumerate() { for (k, v) in [m.0, m.1, m.2, m.3].into_iter().enumerate() { *out.add(4 * n + k) = v } }
    found.len() as u32
}
unsafe fn left_out(target: &Target, given: usize) {
    let Some(reads) = READS.as_ref() else { return };
    let rva = match target { Target::Rva(r) => *r as u64, Target::Address(a) => a.wrapping_sub(BASE) };
    if given >= 4 || rva >> 32 != 0 { return }
    let Some(bits) = reads.get(&(rva as u32)) else { return };
    let port = if WATCH.is_null() || DEPTH == 0 || DEPTH >= 1000 { 0 } else { *WATCH.add(DEPTH) };
    for k in given..4 { if bits >> (4 + k) & 1 != 0 { MISSING.as_mut().unwrap().insert((port, rva as u32, k as u32, (bits >> k & 1) as u32)); } }
}
/// Ports call ports without the translation in between, as in a program of their own; what is left for the translation or
/// for the system is written down: (what is called: an RVA, or an address outside the image) -> (calls, the first port that did).
static mut DIRECT: Option<HashMap<u32, usize, Mix>> = None;
static mut LEFT: Option<HashMap<u64, (u64, u32)>> = None;
#[derive(Default, Clone, Copy)] pub struct Mix(u64);
impl std::hash::Hasher for Mix {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) { for b in bytes { self.write_u32(*b as u32) } }
    fn write_u64(&mut self, v: u64) { self.write_u32(v as u32); self.write_u32((v >> 32) as u32) }
    fn write_u32(&mut self, v: u32) { self.0 = (self.0 ^ v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29) }
}
impl std::hash::BuildHasher for Mix { type Hasher = Mix; fn build_hasher(&self) -> Mix { Mix(0) } }
/// These ports (RVAs, the ones that are switched on in the translation too) are called directly from now on; none: never.
#[no_mangle] pub unsafe extern "C" fn ports_direct(rvas: *const u32, count: u64) {
    if count == 0 { DIRECT = None; return }
    let on: std::collections::HashSet<u32> = std::slice::from_raw_parts(rvas, count as usize).iter().copied().collect();
    let mut table = HashMap::with_hasher(Mix(0));
    for (i, p) in BOUND.iter().enumerate() { if let Some(p) = p { if on.contains(&p.rva) { table.insert(p.rva, i); } } }
    KNOWN = KNOWN.min(BOUND.len());
    for p in crate::ports() { if on.contains(&p.rva) && !table.contains_key(&p.rva) { table.insert(p.rva, BOUND.len()); BOUND.push(Some(p)); ENTERED.push(0) } } // the translation does not know it
    DIRECT = Some(table);
    LEFT = Some(HashMap::new());
}
/// Ports do not run these functions at all (their result is 0): what the simulation does without.
#[no_mangle] pub unsafe extern "C" fn ports_skip(rvas: *const u32, count: u64) {
    for r in std::slice::from_raw_parts(rvas, count as usize) { DIRECT.as_mut().unwrap().insert(*r, usize::MAX); }
}
/// Rows of three words: what was called, how often, by which port first. Their count.
#[no_mangle] pub unsafe extern "C" fn ports_left(out: *mut u64, room: u32) -> u32 {
    let Some(left) = LEFT.as_ref() else { return 0 };
    for (n, (to, (calls, by))) in left.iter().take(room as usize).enumerate() { *out.add(3 * n) = *to; *out.add(3 * n + 1) = *calls; *out.add(3 * n + 2) = *by as u64 }
    left.len() as u32
}
/// Which ports run below which direct callee of the outermost port: (callee, port) -> calls. Filled after ports_tree_on.
static mut TREE: Option<HashMap<u64, u64, Mix>> = None;
static mut BRANCH: u32 = 0;
#[no_mangle] pub unsafe extern "C" fn ports_tree_on() { TREE = Some(HashMap::with_hasher(Mix(0))) }
#[no_mangle] pub unsafe extern "C" fn ports_tree(out: *mut u64, room: u32) -> u32 {
    let Some(tree) = TREE.as_ref() else { return 0 };
    for (n, (k, v)) in tree.iter().take(room as usize).enumerate() { *out.add(2 * n) = *k; *out.add(2 * n + 1) = *v }
    tree.len() as u32
}
/// A port called by a port: `entry` is the stack pointer at its first instruction.
unsafe fn direct(i: usize, args: &[u64], entry: u64) -> u64 {
    let port = BOUND[i].unwrap_unchecked();
    if ENTERED[i] == 0 && !WATCH.is_null() {
        let (list, n) = (WATCH.add(1792), *WATCH.add(1792));
        *list.add(1 + n as usize % 255) = port.rva;
        *list = n + 1;
    }
    ENTERED[i] = ENTERED[i].wrapping_add(1);
    let c = &mut *CPU;
    let mut words = [0xbad0_bad0_bad0_bad0u64, 0xbad0_bad0_bad0_bad1, 0xbad0_bad0_bad0_bad2, 0xbad0_bad0_bad0_bad3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for (k, a) in args.iter().enumerate() { if k < 16 { words[k] = *a } if k > 3 { w64(entry + 0x28 + 8 * (k as u64 - 4), *a) } }
    for k in args.len().max(4)..port.args.len() { words[k] = r64(entry + 0x28 + 8 * (k as u64 - 4)) }
    let sp = std::mem::replace(&mut SP, entry);
    if !WATCH.is_null() { DEPTH += 1; *WATCH = DEPTH as u32; if DEPTH < 1000 { *WATCH.add(DEPTH) = port.rva } }
    if let Some(tree) = TREE.as_mut() { if DEPTH == 2 { BRANCH = port.rva } *tree.entry((BRANCH as u64) << 32 | port.rva as u64).or_insert(0) += 1 }
    let result = (port.run)(&words[..port.args.len()]);
    if !WATCH.is_null() { DEPTH -= 1; *WATCH = DEPTH as u32 }
    SP = sp;
    if port.result > 0 && !port.float_result { c.r[0] = result }
    c.r[0]
}
/// Counts what the translation still runs itself: entries of its call table (`table`, a function per index) lead here first.
/// (index -> its own function, entries below the root and elsewhere, where the first below the root returned to)
static mut SPIED: Vec<(usize, u64, u64, u64)> = Vec::new();
/// The root: a function of the translation (the simulation's step); OUTSIDE is the translation's table of calls out of the
/// engine's translated code (4096 pairs address, calls), emptied for it.
static mut SPY_ROOT: (usize, *mut [u64; 2], u32) = (usize::MAX, std::ptr::null_mut(), 0);
static mut LEFT_OUTSIDE: Option<HashMap<u64, u64>> = None;
#[no_mangle] pub unsafe extern "C" fn ports_spy_root(index: u32, outside: *mut [u64; 2]) { SPY_ROOT = (index as usize, outside, 0); LEFT_OUTSIDE = Some(HashMap::new()) }
#[no_mangle] pub unsafe extern "C" fn ports_outside(out: *mut u64, room: u32) -> u32 {
    let Some(left) = LEFT_OUTSIDE.as_ref() else { return 0 };
    for (n, (to, calls)) in left.iter().take(room as usize).enumerate() { *out.add(2 * n) = *to; *out.add(2 * n + 1) = *calls }
    left.len() as u32
}
#[no_mangle] pub unsafe extern "C" fn ports_spy(table: *mut usize, indices: *const u32, count: u64) {
    for i in std::slice::from_raw_parts(indices, count as usize) {
        let i = *i as usize;
        if SPIED.len() <= i { SPIED.resize(i + 1, (0, 0, 0, 0)) }
        if *table.add(i) != spy as usize { SPIED[i] = (*table.add(i), 0, 0, 0); *table.add(i) = spy as usize }
    }
}
unsafe fn root_in() { if SPY_ROOT.2 == 0 { std::ptr::write_bytes(SPY_ROOT.1, 0, 4096) } SPY_ROOT.2 += 1 }
unsafe fn root_out() {
    SPY_ROOT.2 -= 1;
    if SPY_ROOT.2 == 0 { for k in 0..4096 { let [to, n] = *SPY_ROOT.1.add(k); if to != 0 { *LEFT_OUTSIDE.as_mut().unwrap().entry(to).or_insert(0) += n } } }
}
unsafe extern "C" fn spy(c: *mut Cpu) {
    let i = (*c).ix as usize;
    let row = &mut SPIED[i];
    let f: extern "C" fn(*mut Cpu) = std::mem::transmute(row.0);
    if i == SPY_ROOT.0 { root_in(); row.1 += 1; f(c); root_out(); return }
    if SPY_ROOT.2 > 0 { if row.1 == 0 { row.3 = r64((*c).r[4]).wrapping_sub(BASE) } row.1 += 1 } else { row.2 += 1 }
    f(c)
}
#[no_mangle] pub unsafe extern "C" fn ports_spied(out: *mut u64, room: u32) -> u32 {
    let mut n = 0;
    for (i, row) in SPIED.iter().enumerate() { if row.1 + row.2 != 0 && n < room as usize { for (k, v) in [i as u64, row.1, row.2, row.3].into_iter().enumerate() { *out.add(4 * n + k) = v } n += 1 } }
    n as u32
}
/// A port calls an engine function that may or may not be ported itself.
unsafe fn original(target: Target, args: &[u64]) -> u64 {
    if let Target::Rva(0x1a21ef0) = target { TAIL = false; return 0 } // touches the pages of a large frame: the stack here is whole
    let c = &mut *CPU;
    let (sp, rsp) = (SP, c.r[4]);
    let entry = if std::mem::replace(&mut TAIL, false) { sp } else if sp & 15 == 0 { sp - 8 } else { ((sp - 0xA8) & !15) - 8 }; // Frame::exact stands at the original rsp
    left_out(&target, args.len());
    if let Some(table) = DIRECT.as_ref() {
        let to = match target { Target::Rva(r) => r as u64, Target::Address(a) => if a.wrapping_sub(BASE) >> 32 == 0 { a - BASE } else { a } };
        if to >> 32 == 0 { if let Some(i) = table.get(&(to as u32)) { if *i == usize::MAX { SP = sp; return 0 } return direct(*i, args, entry) } }
        let by = if WATCH.is_null() || DEPTH == 0 || DEPTH >= 1000 { 0 } else { *WATCH.add(DEPTH) };
        if SPY_ROOT.0 == usize::MAX || SPY_ROOT.2 > 0 { LEFT.as_mut().unwrap().entry(to).or_insert((0, by)).0 += 1 }
    }
    // an argument the port leaves out must not be there by luck (a register that still holds the caller's): Rust has none
    for (k, r) in [1usize, 2, 8, 9].into_iter().enumerate().skip(args.len()) { c.r[r] = 0xbad0_bad0_bad0_bad0 + k as u64 }
    for (k, a) in args.iter().enumerate() { match k { 0 => c.r[1] = *a, 1 => c.r[2] = *a, 2 => c.r[8] = *a, 3 => c.r[9] = *a, _ => w64(entry + 0x28 + 8 * (k as u64 - 4), *a) } }
    c.r[4] = entry + 8;
    for k in 0..6 { c.x[k] = std::mem::transmute(XMM[k]) }
    let call: extern "C" fn(u32, u64) = std::mem::transmute(CALL);
    let rva = match target { Target::Rva(r) => r as u64, Target::Address(a) => a.wrapping_sub(BASE) };
    let witness = rva == WITNESS.0 as u64 && rva != 0;
    let inside = INSIDE;
    if witness {
        seen(1, rva as u32, c, entry, 0);
        let mut row = [0; 16];
        (row[0], row[1]) = (5, rva);
        for k in 0..14 { row[2 + k] = r64(c.r[2] + 8 * k as u64) }
        keep(row);
        INSIDE = entry;
    }
    match target { Target::Rva(r) => call(0, r as u64), Target::Address(a) => call(1, a) }
    if witness { INSIDE = inside; seen_result(3, rva as u32, c.r[0]) }
    for k in 0..6 { XMM[k] = std::mem::transmute(c.x[k]) }
    c.r[4] = rsp;
    SP = sp;
    c.r[0]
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
