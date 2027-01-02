//! Everything the engine runs is a port since 2026-12-26 and no library belongs to the program. For looking for a mistake in a port only:
//! with PLAY_TRANSLATION=.codex-local\recomp\engine-ports.dll what has no port (or is left aside, PLAY_WITHOUT) is run by the machine-made
//! translation of the engine, one function at a time: every call it makes comes back to the ports. Loaded at the first need.
//! `report` says which functions these were.
use super::{find, state, stop, CHAIN, DEPTH};
use crate::rt::*;
use std::collections::BTreeMap;

/// The head of the translation's register file (decomp/scripts/recomp/rt/lib.rs, struct C).
#[repr(C, align(16))]
#[derive(Clone)]
struct Cpu { r: [u64; 16], x: [u128; 16], ip: u64, base: u64, ix: u64, target: u64, host: u64 }
struct Library { cpu: *mut Cpu, rvas: &'static [u32], call: extern "C" fn(u32, u64), index: extern "C" fn(u32) -> i64 }
static mut LIBRARY: Option<Library> = None;
static mut RUN: BTreeMap<u32, u64> = BTreeMap::new();

#[link(name = "kernel32")]
extern "system" { fn LoadLibraryW(name: *const u16) -> u64; fn GetProcAddress(module: u64, name: *const u8) -> usize; }

unsafe fn library(rva: u32) -> &'static Library {
    if LIBRARY.is_none() {
        let Ok(path) = std::env::var("PLAY_TRANSLATION") else { stop(&format!("the function {rva:x} has no port")) };
        let module = LoadLibraryW(state::wide(&path).as_ptr());
        if module == 0 { stop(&format!("a function without a port is needed and {path} is not there to run it")) }
        let get = |name: &str| { let a = GetProcAddress(module, format!("{name}\0").as_ptr()); if a == 0 { stop(&format!("{path} has no {name}")) } a };
        let start: extern "C" fn(u64, u64) = std::mem::transmute(get("recomp_start"));
        let replace: extern "C" fn(u32, usize) -> i64 = std::mem::transmute(get("recomp_replace"));
        let switch: extern "C" fn(u32, u32) -> i64 = std::mem::transmute(get("recomp_use")); // 1: translated, not machine code
        let list: extern "C" fn(*mut u64) -> *const u32 = std::mem::transmute(get("recomp_rvas"));
        let cpu: extern "C" fn() -> *mut Cpu = std::mem::transmute(get("recomp_cpu"));
        start(BASE, SP);
        HOST = std::ptr::addr_of!((*cpu()).host) as u64;
        let mut n = 0;
        let first = list(&mut n);
        let rvas = std::slice::from_raw_parts(first, n as usize);
        for r in rvas { if find(*r).is_some() { replace(*r, entered as usize); } else { switch(*r, 1); } }
        LIBRARY = Some(Library { cpu: cpu(), rvas, call: std::mem::transmute(get("recomp_from_port")), index: std::mem::transmute(get("recomp_index")) });
    }
    LIBRARY.as_ref().unwrap()
}

/// The translation enters a port: arguments from its registers and stack, the result and the return address back.
unsafe extern "C" fn entered(c: *mut Cpu) {
    let c = &mut *c;
    let rva = LIBRARY.as_ref().unwrap().rvas[c.ix as usize];
    let port = find(rva).unwrap();
    let (rsp, before) = (c.r[4], SP);
    let back = r64(rsp);
    let mut args = [c.r[1], c.r[2], c.r[8], c.r[9], 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for k in 4..port.args.len() { args[k] = r64(rsp + 0x28 + 8 * (k as u64 - 4)) }
    let kept = [c.r[3], c.r[5], c.r[6], c.r[7], c.r[12], c.r[13], c.r[14], c.r[15]];
    for k in 0..6 { XMM[k] = c.x[k] }
    let saved: [u128; 10] = c.x[6..16].try_into().unwrap();
    SP = rsp;
    let depth = DEPTH;
    CHAIN[depth] = rva;
    DEPTH = depth + 1;
    let result = (port.run)(&args[..port.args.len()]);
    DEPTH = depth;
    SP = before;
    for k in 0..6 { c.x[k] = XMM[k] }
    c.x[6..16].copy_from_slice(&saved);
    [c.r[3], c.r[5], c.r[6], c.r[7], c.r[12], c.r[13], c.r[14], c.r[15]] = kept;
    if port.result > 0 && !port.float_result { c.r[0] = result }
    w64(rsp, back); // a jump to another function put its own return address here
    c.ip = back;
    c.r[4] = rsp + 8;
}

/// The register file belongs to who runs: a thread or fiber that is left keeps its own (kernel.rs).
pub struct Kept(Option<Cpu>);
pub const NONE: Kept = Kept(None);
pub unsafe fn leave() -> Kept { Kept(LIBRARY.as_ref().map(|l| (*l.cpu).clone())) }
pub unsafe fn come(k: &Kept) {
    let Some(l) = LIBRARY.as_ref() else { return };
    if let Some(c) = &k.0 { *l.cpu = c.clone() } else { (*l.cpu).r[4] = SP; (*l.cpu).host = 0 }
}

/// Machine code at `at` for each of `n` functions of the system, 16 bytes apart: the translation calls them as the engine did,
/// and the player answers (system::call). It runs on the stack the translation left, the engine's stays as it is.
pub unsafe fn gates(at: u64, n: usize) {
    if state::VirtualAlloc(at, 16 * n + 0x100, 0x3000, 0x40) != at { stop("the place for the system's functions is taken") }
    let common = at + 16 * n as u64;
    for k in 0..n as u64 { // mov eax, k; jmp common
        w8(at + 16 * k, 0xb8); w32(at + 16 * k + 1, k as u32); w8(at + 16 * k + 5, 0xe9); w32(at + 16 * k + 6, (common - (at + 16 * k + 10)) as u32);
    }
    // mov r11, answer; jmp r11
    w16(common, 0xbb49); w64(common + 2, gate as u64); w16(common + 10, 0xff41); w8(common + 12, 0xe3);
    GATES = at;
}
static mut GATES: u64 = 0;
static mut HOST: u64 = 0;
#[unsafe(naked)]
unsafe extern "C" fn gate() {
    core::arch::naked_asm!("mov [rsp+8],rcx", "mov [rsp+16],rdx", "mov [rsp+24],r8", "mov [rsp+32],r9", "push rbx", "mov rbx,rsp",
        "mov r10,[rip+{host}]", "mov rsp,[r10]", "sub rsp,32", "mov ecx,eax", "lea rdx,[rbx+16]", "call {answer}", "mov rsp,rbx", "pop rbx", "ret",
        host = sym HOST, answer = sym answered)
}
unsafe extern "C" fn answered(k: u32, args: *const [u64; 16]) -> u64 {
    let before = SP;
    SP = args as u64 - 0x10;
    let r = super::system::call(GATES + 16 * k as u64, &*args);
    SP = before;
    r
}

/// Runs a function without a port; `entry` is the stack pointer at its entry, stack arguments stand there already.
pub unsafe fn run(rva: u32, words: &[u64; 16], entry: u64) -> u64 {
    if let Some(n) = (*std::ptr::addr_of_mut!(super::boot::PROTECTED)).get_mut(&rva) { *n += 1; return 0 }
    let l = library(rva);
    if (l.index)(rva) < 0 { stop(&format!("{rva:x} has neither a port nor a translation")) }
    *RUN.entry(rva).or_insert(0) += 1;
    let c = &mut *l.cpu;
    let rsp = c.r[4];
    [c.r[1], c.r[2], c.r[8], c.r[9]] = [words[0], words[1], words[2], words[3]];
    c.x[..6].copy_from_slice(&XMM);
    c.r[4] = entry + 8;
    let depth = DEPTH;
    CHAIN[depth] = rva;
    DEPTH = depth + 1;
    (l.call)(0, rva as u64);
    DEPTH = depth;
    XMM.copy_from_slice(&c.x[..6]);
    c.r[4] = rsp;
    c.r[0]
}
pub unsafe fn report() {
    super::boot::report();
    if RUN.is_empty() { println!("every function that ran is a port"); return }
    println!("without a port, run by the machine translation: {}", RUN.iter().map(|(r, n)| format!("{r:x} ({n} times)")).collect::<Vec<_>>().join(", "));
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
