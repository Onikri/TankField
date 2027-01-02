//! Functions the exe holds scrambled, written from what they do as seen from outside: which functions they call with what, what
//! they write and return. Their own code was not taken apart. Everything here is checked by whole recorded matches.
use crate::rt::*;
#[allow(unused_imports)] use crate::{call, callp, port};

/// Sets bit `bit` of word `word` in a mask of 16 words.
port!(0x20fde10, f_20fde10(mask: u64, word: u8, bit: u8) -> u64 {
    if word >= 0x10 || bit >= 0x40 { panic!("a mask has no bit {word:x}:{bit:x}") }
    let one = 1u64 << bit;
    let at = mask + word as u64 * 8;
    w64(at, r64(at) | one);
    one
});

/// The listener of the players' commands (its table of methods 0x26ec238, slot 1). For each registered kind of command the lab
/// called it with an empty message of that kind and watched which function it calls with what (rolled back;
/// .codex-local/port/kinds.py, kinds2.py, kinds3.py); for the kinds of a recorded match its frames, run step by step, show the same
/// (handler_calls.py, handler_read.py). It asks the message for its class (2 for every command), calls one function for the
/// kind and returns 0; for a kind it does not know it returns 1.
port!(0xb58dd0, f_b58dd0(this: u64, message: u64, kind: u32) -> u64 {
    let class = callp!(u32; r64(r64(message) + 0x40), message);
    if class != 2 { panic!("the command {kind:x} is of class {class}: what its listener does then has not been seen") }
    let player = r8(message + 0x29) as u64;
    match kind {
        0x3000e => { call!(0xb600b0, this, message); }
        0x30015 => { call!(0xb612d0, this, message); }
        0x30016 => { call!(0xb61270, this, message); }
        0x30017 => { call!(0xb61230, this, message); }
        0x30019 => { let of = call!(0x9d1cb0, player); call!(0xbf59b0, of, r32(message + 0x30)); }
        0x3001a => { call!(0xabd5f0, player, 0u64, message + 0x30); } // the second argument is not read
        0x3001b => { call!(0xb603c0, this, message); }
        0x3001c => { call!(0xb61410, this, message); }
        0x3001d => { call!(0xb60730, this, message); }
        0x3001e => { call!(0xb61480, this, message); }
        0x30021 => { call!(0xb60890, this, message); }
        0x30022 => { call!(0xb614c0, this, message); }
        0x30023 => { call!(0xb5fe20, this, message); }
        0x30025 => { call!(0x796390, player, message + 0x30, message + 0x440); }
        0x30026 => { call!(0xb5fef0, this, message); }
        0x30027 => { call!(0xb61550, this, message); }
        0x30028 => { call!(0xb616b0, this, message); }
        0x3002b => { call!(0xb60f40, this, message); }
        0x30031 => { call!(0xb60110, this, message); }
        0x3003c => { call!(0xb5fd70, this, message); }
        0x30058 => { call!(0xb60840, this, message); }
        0x30065 => { call!(0xb60c10, this, message); }
        0x30066 => { call!(0xb60910, this, message); }
        0x30067 => { call!(0xb606a0, this, message); }
        0x30068 => { call!(0xb60520, this, message); }
        0x30069 => { call!(0xb605d0, this, message); }
        0x3006e => { call!(0xb60d70, this, message); }
        0x30070 => { call!(0xb60e60, this, message); }
        _ => return 1,
    }
    0
});

/// longjmp of the C library: back to the place setjmp (0x25c7af0) has marked, with `value` (never 0) as its second answer. The
/// exe's own checks the buffer, restores the registers from it and jumps (0x25c7bb0).
port!(0x1a2a0d4, longjmp(buffer: u64, value: u32) -> u64 { jump(buffer, value) });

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
