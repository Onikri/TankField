//! Calls by registers (`--cfg typed`, rt.rs `typed!`): a port calls `hots3_0x1611e10(a, b, c)`. For the numbers of hot.txt and hot_match.txt that is a
//! function here that does what `straight` does (mod.rs) and goes on into the port itself, known when the program is built; the compiler and the profile
//! may put the one into the other. For all others it is a few bytes that lay the registers down beside the arguments on the stack and hand the list to
//! `call` (typed.s, shards.py). Which port stands behind a number is still decided when the player starts: if it is not the one built in here (a function
//! of ours in its place, PLAY_WATCH, PLAY_COUNTS), the call goes the old way.
use super::*;

pub const PLACES: usize = 16384;
static mut FITS: [bool; PLACES] = [false; PLACES];
pub unsafe fn fill(all: &[(u32, &'static Port)]) {
    assert!(BASE == FIXED && FILL == 0, "the image is to lie at {FIXED:x} (rt.rs, img)");
    for (k, (rva, port)) in all.iter().enumerate() {
        let mut i = slot(*rva);
        while READY[i].rva != *rva && READY[i].rva != 0 { i = (i + 1) & (SLOTS - 1) }
        FITS[k] = !LOOKED_AT && *rva != 0x1a21ef0 && READY[i].rva == *rva && READY[i].run.is_some_and(|r| r as usize == port.run as usize);
    }
    if std::env::var_os("PLAY_TIMES").is_some() { println!("{} of {} numbers go straight into their ports", FITS.iter().filter(|x| **x).count(), all.len()) }
}
/// See `straight`; no call of this kind is a jump (TAIL): those go by `hots_...`.
#[inline(always)]
pub unsafe fn go<const K: usize, const N: usize>(rva: u32, answers: bool, args: [u64; N], run: unsafe fn(&[u64; N], u64) -> u64) -> u64 {
    let depth = DEPTH;
    if !*std::ptr::addr_of!(FITS[K]) || depth >= 4095 { return otherwise(rva, &args) }
    let sp = SP;
    let entry = if sp & 15 == 0 { sp - 8 } else { ((sp - 0xA8) & !15) - 8 };
    w64(entry, if depth > 0 { FIXED + *CHAIN.get_unchecked(depth - 1) as u64 } else { 0 });
    for k in 4..N { w64(entry + 0x28 + 8 * (k as u64 - 4), args[k]) }
    *CHAIN.get_unchecked_mut(depth) = rva;
    DEPTH = depth + 1;
    SP = entry;
    let result = run(&args, entry);
    SP = sp;
    DEPTH = depth;
    if answers { RAX = result; result } else { RAX }
}
#[cold] #[inline(never)]
unsafe fn otherwise(rva: u32, args: &[u64]) -> u64 { call(Target::Rva(rva), args) }

/// The list shards.py writes: a place for each number with its port, then for each number and count of arguments the function.
#[macro_export]
macro_rules! hots_typed {
    (ports $($rva:literal $($at:ident)::+;)* calls $($k:literal $r:literal $name:literal ($($a:ident)*) $($to:ident)::+;)*) => {
        pub static HOTS_TYPED: &[(u32, &'static port_core::rt::Port)] = &[$(($rva, &$($at)::+::PORT)),*];
        $( const _: () = { #[export_name = $name] unsafe extern "C" fn own($($a: u64),*) -> u64 {
            #[allow(unused_imports)] use $($to)::+ as to;
            play::typed::go::<$k, { 0 $(+ { let _ = stringify!($a); 1 })* }>($r, to::ANSWERS, [$($a),*], |args, entry| to::go(args, entry)) } }; )*
    };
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
