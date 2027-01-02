//! Own versions of functions that a picture from far away spends its time in: what the engine does in many small calls, here in one.
//! Each stands in the table in place of the port of its number (as rewind::ROOM does) and gives the same results, bit for bit.
use crate::rt::*;

type Run = unsafe fn(&[u64]) -> u64;
/// Compared with the engine's own (the same picture, the same stream): in use unless PLAY_PLAIN names them.
const PROVEN: [&str; 9] = ["11925f0", "1a282e0", "1a28750", "call", "1a288f0", "19d51d0", "2820a0", "19d4fe0", "19d4fa0"];
/// Whether it stays as it was. PLAY_PLAIN=RVA,...,call or `all`: these do; PLAY_NEAR=RVA,...,call or `all`: these do not, proven or not.
pub fn plain(what: &str) -> bool {
    let named = |by: &str| std::env::var(by).is_ok_and(|all| all == "all" || all.split(',').any(|x| x == what));
    named("PLAY_PLAIN") || !(PROVEN.contains(&what) || named("PLAY_NEAR"))
}
/// In the port's place.
pub fn takes(p: &'static Port) -> Option<&'static Port> {
    if p.rva == MARKS && std::env::var_os("PLAY_BOTH").is_some() { unsafe { THEIRS = Some(p) } }
    let run: Run = match p.rva { MARKS => marks, 0x1a282e0 => moved, 0x1a28750 => filled, 0x1a288f0 => compared, 0x19d51d0 => texts, 0x2820a0 => names,
        0x19d4fa0 => { unsafe { LOCKS[0] = Some(p) } entered } 0x19d4fe0 => left, _ => return None };
    if plain(&format!("{:x}", p.rva)) { return None }
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}

/// memmove (0x1a282e0) and memset (0x1a28750) of the C library.
unsafe fn moved(args: &[u64]) -> u64 { std::ptr::copy(args[1] as *const u8, args[0] as *mut u8, args[2] as usize); args[0] }
unsafe fn filled(args: &[u64]) -> u64 { std::ptr::write_bytes(args[0] as *mut u8, args[1] as u8, args[2] as usize); args[0] }

// Every fourth of the 770 million calls of the start goes to these five and to what they call.
const LESS: u64 = 0xffff_ffff;
/// memcmp (0x1a288f0): 0, or 1 and -1 in 32 bits.
unsafe fn compared(args: &[u64]) -> u64 {
    let (a, b, size) = (args[0], args[1], args[2]);
    let mut k = 0;
    while k + 8 <= size {
        let (x, y) = (r64(a + k), r64(b + k));
        if x != y { return if x.swap_bytes() < y.swap_bytes() { LESS } else { 1 } }
        k += 8;
    }
    while k < size {
        let (x, y) = (r8(a + k), r8(b + k));
        if x != y { return if x < y { LESS } else { 1 } }
        k += 1;
    }
    0
}
/// strncmp (0x19d51d0) and the same without regard to the case of A..Z (0x19d5210): the difference of the first two signs that differ.
unsafe fn texts(args: &[u64]) -> u64 { differ(args[0], args[1], args[2], |c| c) }
#[inline(always)] unsafe fn differ(a: u64, b: u64, size: u64, as_read: impl Fn(u8) -> u8) -> u64 {
    for k in 0..size {
        let (x, y) = (as_read(r8(a + k)), as_read(r8(b + k)));
        if x == 0 || x != y { return (x as u32).wrapping_sub(y as u32) as u64 }
    }
    0
}
/// 0x2820a0(name, name, with regard to case): by the signs both have, then the shorter one first. A name: where its text is, +8 its length.
unsafe fn names(args: &[u64]) -> u64 {
    let (one, two) = (r32(args[0] + 8), r32(args[1] + 8));
    let (a, b, shared) = (r64(args[0]), r64(args[1]), one.min(two) as u64);
    let first = if args[2] as u32 != 0 { differ(a, b, shared, |c| c) } else { differ(a, b, shared, |c| c.to_ascii_lowercase()) };
    if first != 0 { first } else if one < two { LESS } else { (one != two) as u64 }
}
/// The engine's locks (0x19d4fa0 takes one, 0x19d4fe0 gives it back; the system's critical sections): what the player answers to the system's
/// two functions (kernel.rs, system.rs), without the way there. A lock another thread holds goes that way: this thread has to wait.
static mut LOCKS: [Option<&'static Port>; 1] = [None];
unsafe fn entered(args: &[u64]) -> u64 {
    let (at, id) = (args[0], super::system::machine().thread as u64);
    let owner = r64(at + 0x10);
    if owner != 0 && owner != id { return (LOCKS[0].unwrap().run)(args) }
    w32(at + 8, -2i32 as u32);
    w32(at + 0xc, if owner == id { r32(at + 0xc) } else { 0 } + 1);
    w64(at + 0x10, id);
    0
}
unsafe fn left(args: &[u64]) -> u64 {
    let at = args[0];
    let still = r32(at + 0xc).wrapping_sub(1);
    w32(at + 0xc, still);
    if still == 0 { w64(at + 0x10, 0); w32(at + 8, u32::MAX) }
    0
}

/// 0x11925f0(terrain, rectangle): the marks (+0x68) of all pieces that meet the rectangle, together. The pieces lie in a tree of boxes
/// (0x11822c0; 0x1183020 for a part wholly inside; 0x1187c90 a box in a box; 0x118d900 what two boxes share; 0x1194c30 a leaf;
/// 0x1206fc0 a piece's own box). A piece whose marks are all there already is not measured.
pub const MARKS: u32 = 0x11925f0;
struct Asked { boxes: u64, leaves: u64, whole: [f32; 6], marks: u32 }
#[inline(always)] unsafe fn six(at: u64) -> [f32; 6] { std::ptr::read_unaligned(at as *const [f32; 6]) }
/// PLAY_BOTH=1: the engine's own answers every question too; how often, and how often otherwise, is told at 1, 2, 4, ... and every 4096 questions.
static mut THEIRS: Option<&'static Port> = None;
pub unsafe fn marks(args: &[u64]) -> u64 {
    let mine = marks_of(args);
    if let Some(p) = THEIRS {
        static mut SAID: [u64; 3] = [0; 3];
        let theirs = (p.run)(args);
        SAID[0] += 1; SAID[1] += (theirs != mine) as u64; SAID[2] += (mine != 0) as u64;
        if SAID[0].is_power_of_two() || SAID[0] % 4096 == 0 { println!("BOTH 11925f0: asked {}, otherwise {}, not 0 {}", SAID[0], SAID[1], SAID[2]) }
    }
    mine
}
unsafe fn marks_of(args: &[u64]) -> u64 {
    let (terrain, of) = (args[0], args[1]);
    let tree = r64(terrain + 0x98);
    if r32(tree + 0x14) == 0 { return 0 }
    let f = |at: u64| f32::from_bits(r32(at));
    let mut a = Asked { boxes: r64(tree), leaves: r64(tree + 8), marks: 0, whole: [f(of), f(of + 4), f(terrain + 0x5c), f(of + 8), f(of + 12), f(terrain + 0x68)] };
    a.part(0, six(tree + 0x3c));
    a.marks as u64
}
impl Asked {
    #[inline(always)] unsafe fn node(&self, k: u32) -> (f32, u32) { let at = self.boxes + k as u64 * 8; (f32::from_bits(r32(at)), r32(at + 4)) }
    unsafe fn part(&mut self, k: u32, own: [f32; 6]) {
        let w = &self.whole;
        // 0x1187c90(what is asked for, own)
        if (0..3).all(|i| own[i] > w[i] && own[i] < w[i + 3] && own[i + 3] > w[i] && own[i + 3] < w[i + 3]) { return self.all(k) }
        // 0x118d900: the lower sides' greater, the upper sides' lesser; nothing shared when a lower one is above
        for i in 0..3 {
            let (low, high) = (if w[i] >= own[i] { w[i] } else { own[i] }, if own[i + 3] >= w[i + 3] { w[i + 3] } else { own[i + 3] });
            if low > high { return }
        }
        let (at, word) = self.node(k);
        if word & 0x1800_0000 == 0x1800_0000 { return self.all(k) }
        let (axis, next) = ((word >> 27 & 3) as usize, word & 0x7ff_ffff);
        let (mut lower, mut upper) = (own, own);
        lower[axis + 3] = at;
        upper[axis] = at;
        match word & 0x6000_0000 {
            0x4000_0000 => { self.part(next, lower); self.part(next + 1, upper) }
            0 => self.part(next, lower),
            0x2000_0000 => self.part(next, upper),
            _ => {}
        }
    }
    unsafe fn all(&mut self, k: u32) {
        let (_, word) = self.node(k);
        if word & 0x1800_0000 == 0x1800_0000 { return self.leaf(r64(self.leaves + k as u64 * 8)) }
        let next = word & 0x7ff_ffff;
        match word & 0x6000_0000 {
            0x4000_0000 => { self.all(next); self.all(next + 1) }
            0 | 0x2000_0000 => self.all(next),
            _ => {}
        }
    }
    /// Whether left, lower, right, upper have a place in common with the rectangle.
    #[inline(always)] fn meets(&self, b: [f32; 4]) -> bool {
        let w = &self.whole;
        let high = |mine: f32, its: f32| if mine > its { its } else { mine };
        high(w[3], b[2]) > (if b[0] > w[0] { b[0] } else { w[0] }) && !((if b[1] > w[1] { b[1] } else { w[1] }) >= high(w[4], b[3]))
    }
    unsafe fn leaf(&mut self, leaf: u64) {
        let f = |at: u64| f32::from_bits(r32(at));
        if !self.meets([f(leaf + 0x1c), f(leaf + 0x20), f(leaf + 0x28), f(leaf + 0x2c)]) { return }
        let pieces = r64(leaf + 8);
        for k in 0..r32(leaf + 0x14) as u64 {
            let piece = r64(pieces + 8 * k);
            let marks = r32(piece + 0x68);
            if marks & !self.marks == 0 { continue }
            let (grid, x, y) = (r64(piece + 0x30), r32(piece + 0x38), r32(piece + 0x3c));
            let (x1, y1) = (r32(piece + 0x40).wrapping_sub(1).wrapping_add(x), r32(piece + 0x44).wrapping_sub(1).wrapping_add(y));
            let ([left, lower], [wide, tall]) = ([f(grid + 0x14), f(grid + 0x18)], [f(grid + 0x20), f(grid + 0x24)]);
            let n = |v: u32| v as i64 as f32;
            if self.meets([n(x) * wide + left, n(y) * tall + lower, n(x1) * wide + left, n(y1) * tall + lower]) { self.marks |= marks }
        }
    }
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
