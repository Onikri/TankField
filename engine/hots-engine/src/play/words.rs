//! The full record of a loop: the 68 checksums of the parts of the simulation. In playback the engine writes only the first word;
//! `record` asks its own hasher for the rest, as 0x987c70..0x987cc7 does in a live game (snapshot_host.py, --xray). It only
//! reads the match.
//!
//! `listen` writes down what a hasher was given: every update of these checksums looks its table up at 0x2648210, whoever does
//! it, so the pages of the table are closed while the hasher runs and each access tells the bytes that went in.
use super::{call, state, CHAIN, DEPTH, LOOP};
use crate::rt::*;
use std::fmt::Write;

const HASHER: u32 = 0x9708a0;
const COUNT: usize = 72;
/// The four tables of the update by 4 bytes: for the bits from 24, 16, 8 and 0; the first one is the table of single bytes too.
const TABLE: u64 = 0x2648210;
const TABLES: u64 = 0x1000;
/// An access: the function and those above it up to the hasher, the instruction, the place in the table.
struct Access { by: [u32; 4], rip: u64, at: u32 }
static mut HEARD: Vec<Access> = Vec::new();
static mut LISTENED: u32 = 0;
static mut DEEP: usize = 0;
static mut CLOSED: bool = false;

/// The words of the record: 0 the game object's, the word of the ring entry's offset `x` at `(x - 8) / 4`.
pub unsafe fn record() -> [u32; COUNT] {
    let sp = SP;
    SP = (SP - 0x1000) & !15;
    let (crc, arena, record) = (SP + 0x800, SP + 0x880, SP + 0x100);
    std::ptr::write_bytes(SP as *mut u8, 0, 0x1000);
    w32(crc, u32::MAX);
    w64(crc + 8, 1);
    w32(crc + 0x34, 1);
    call(Target::Rva(0x274c20), &[arena, 0, 0x32000]);
    DEEP = DEPTH;
    call(Target::Rva(HASHER), &[crc, arena, record, 0]);
    call(Target::Rva(0x274c90), &[arena]);
    SP = sp;
    std::array::from_fn(|k| r32(record + 8 + 4 * k as u64))
}
/// The record the engine made itself while it opened the match (0x9896d0, the last but one of the ring [0x2f3d328]): the only
/// full one of a playback. The sum of the first frame, which the game wrote into the replay, is made of it.
pub unsafe fn of_the_start() -> [u32; COUNT] {
    let entry = r64(img(0x2f3d328)) + (r32(img(0x2f3d318)) as u64 - 2) * 0x588;
    std::array::from_fn(|k| r32(entry + 8 + 4 * k as u64))
}
pub unsafe fn line(words: &[u32; COUNT]) -> String {
    let words: Vec<String> = words.iter().map(|w| format!("\"{w:08x}\"")).collect();
    format!("{{\"loop\": {LOOP}, \"kind\": \"full\", \"words\": [{}]}}\n", words.join(", "))
}

/// Bytes of the engine's memory: RVA:LENGTH or RVA*OFFSET*OFFSET:LENGTH, a pointer followed at every `*` (all hexadecimal).
pub unsafe fn peek(place: &str) -> String {
    let number = |x: &str| u64::from_str_radix(x, 16).expect("--peek RVA*OFFSET:LENGTH");
    let (path, length) = place.split_once(':').expect("--peek RVA*OFFSET:LENGTH");
    let mut steps = path.split('*').map(number);
    let mut at = img(steps.next().unwrap());
    for offset in steps {
        if !state::readable(at) { return format!("{place} nothing at {at:x}") }
        at = r64(at) + offset;
    }
    let length = number(length);
    if !state::readable(at) || !state::readable(at + length - 1) { return format!("{place} nothing at {at:x}") }
    let words: Vec<String> = (0..length.div_ceil(4)).map(|k| format!("{:08x}", r32(at + 4 * k))).collect();
    format!("{place} {}", words.join(" "))
}

/// The access of a closed page, or the step behind it; false when it is neither.
pub unsafe fn heard(code: u32, at: u64, context: *mut u8) -> bool {
    let flags = context.add(0x44) as *mut u32;
    if code == 0x8000_0004 && CLOSED {
        state::open(img(TABLE), TABLES, false);
        *flags &= !0x100;
        return true;
    }
    let page = |a: u64| a & !0xfff;
    if code != 0xC000_0005 || !CLOSED || page(at) < page(img(TABLE)) || page(at) > page(img(TABLE + TABLES - 1)) { return false }
    if (img(TABLE)..img(TABLE + TABLES)).contains(&at) && DEPTH > DEEP + 1 && CHAIN[DEEP + 1] == LISTENED {
        let by = std::array::from_fn(|k| if DEPTH > DEEP + 1 + k { CHAIN[DEPTH - 1 - k] } else { 0 });
        HEARD.push(Access { by, rip: *(context.add(0xf8) as *const u64), at: (at - img(TABLE)) as u32 });
    }
    state::open(img(TABLE), TABLES, true);
    *flags |= 0x100; // stop again behind this one instruction
    true
}

/// The hashers to listen to when the engine makes the record of the start, and the name of the files.
pub static mut AT_THE_START: (Vec<u32>, String) = (Vec::new(), String::new());
/// In the place of 0x9896d0, which makes that record when it is not there yet: the listening first, in the very state it is made in.
pub unsafe fn start(engine: &Port, args: &[u64]) -> u64 {
    let count = r32(img(0x2f3d318)) as u64;
    if count < 2 || r8(r64(img(0x2f3d328)) + (count - 2) * 0x588 + 0x580) != 0 { return (engine.run)(args) }
    for hasher in &AT_THE_START.0 { listen_to_file(*hasher, &AT_THE_START.1) }
    (engine.run)(args)
}
/// NAME.HASHER.LOOP.txt
pub unsafe fn listen_to_file(hasher: u32, name: &str) {
    let (text, word) = listen(hasher);
    println!("loop {LOOP}, {hasher:x}: {} updates give {word:08x}", text.lines().count());
    std::fs::write(format!("{name}.{hasher:x}.{LOOP}.txt"), text).expect("write");
}

/// What the hasher was given in this loop: a line for every update, "4 word by < by < by" or "1 byte ...". And the checksum the lines give.
pub unsafe fn listen(hasher: u32) -> (String, u32) {
    HEARD = Vec::with_capacity(1 << 20);
    LISTENED = hasher;
    CLOSED = true;
    state::open(img(TABLE), TABLES, false);
    record();
    CLOSED = false;
    state::open(img(TABLE), TABLES, true);
    let (mut out, mut sum, mut k) = (String::new(), u32::MAX, 0);
    let kind = |a: &Access| (a.at >> 10) as usize; // 0: bits 24.., 1: 16.., 2: 8.., 3: 0..
    while k < HEARD.len() {
        let a = &HEARD[k];
        let by = a.by.iter().take_while(|r| **r != 0).map(|r| format!("{r:x}")).collect::<Vec<_>>().join(" < ");
        let four = HEARD.get(k..k + 4).filter(|w| w.iter().fold(0, |m, a| m | 1 << kind(a)) == 15);
        // a single byte before an update by four whose own look into the first table comes last
        let apart = kind(a) == 0 && HEARD.get(k + 4).is_some_and(|b| kind(b) == 0 && b.rip != a.rip && b.rip.abs_diff(HEARD[k + 1].rip) < a.rip.abs_diff(HEARD[k + 1].rip));
        if let Some(w) = four.filter(|_| !apart) {
            let (mut index, mut next) = (0, 0);
            for a in w { index |= (a.at >> 2 & 0xff) << (24 - 8 * kind(a)); next ^= r32(img(TABLE) + a.at as u64) }
            writeln!(out, "4 {:08x} {by}", index ^ sum).unwrap();
            sum = next;
            k += 4;
        } else {
            writeln!(out, "1 {:02x} {by}", (a.at >> 2 ^ sum) & 0xff).unwrap();
            sum = r32(img(TABLE) + a.at as u64) ^ sum >> 8;
            k += 1;
        }
    }
    (out, !sum)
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
