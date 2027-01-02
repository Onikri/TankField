//! What the engine takes from ICU 52 (icuuc52.dll, icuin52.dll) for texts with numbers: strings, locales and the number
//! formatter, on objects in ICU's own layout (the engine makes some itself and reads their fields).
//!
//! UnicodeString (0x28 bytes): +0 the table of virtual functions, +8 the characters when flag 2 is set (at most 15), else a
//! pointer to them, +0x10 room and +0x14 length then, +0x26 length when it fits (else negative), +0x27 flags.
use super::system::machine;
use crate::rt::*;

pub unsafe fn chars(s: u64) -> Vec<u16> {
    let (short, flags) = (i8r(s + 0x26), r8(s + 0x27));
    let n = if short >= 0 { short as i32 } else { i32r(s + 0x14) };
    let at = if flags & 2 != 0 { s + 8 } else { r64(s + 8) };
    (0..n.max(0) as u64).map(|k| r16(at + 2 * k)).collect()
}
/// Sets the characters: up to 14 stand in the object, more in a block of the C runtime's heap. A zero follows them.
unsafe fn set(s: u64, text: &[u16]) {
    let at = if text.len() < 15 { w8(s + 0x27, 2); s + 8 } else {
        let at = machine().crt.take(2 * text.len() as u64 + 2, 16);
        w8(s + 0x27, 0); // the block is given back by nobody: the engine's texts are short and rare
        w64(s + 8, at);
        w32(s + 0x10, text.len() as u32 + 1);
        w32(s + 0x14, text.len() as u32);
        at
    };
    w8(s + 0x26, if text.len() < 128 { text.len() as u8 } else { 0xff });
    for (k, c) in text.iter().chain(&[0]).enumerate() { w16(at + 2 * k as u64, *c) }
}
unsafe fn table_of_strings() -> u64 { r64(img(0x262f270)) }
pub unsafe fn new_string(s: u64, text: u64) -> u64 {
    let mut all = Vec::new();
    while text != 0 && r16(text + 2 * all.len() as u64) != 0 { all.push(r16(text + 2 * all.len() as u64)) }
    w64(s, table_of_strings());
    set(s, &all);
    s
}
pub unsafe fn copy_string(to: u64, from: u64) -> u64 { if to != from { let c = chars(from); set(to, &c) } to }
pub unsafe fn buffer(s: u64) -> u64 { let c = chars(s); set(s, &c); if r8(s + 0x27) & 2 != 0 { s + 8 } else { r64(s + 8) } }
/// Case by Unicode's full mappings; the languages with rules of their own (az, lt, tr) stop the player.
pub unsafe fn case(s: u64, locale: u64, upper: bool) -> u64 {
    let language = [r8(locale + 8), r8(locale + 9)];
    if [*b"az", *b"lt", *b"tr"].contains(&language) { super::stop("a text's case in a language with rules of its own") }
    let text = String::from_utf16_lossy(&chars(s));
    let text = if upper { text.to_uppercase() } else { text.to_lowercase() };
    set(s, &text.encode_utf16().collect::<Vec<_>>());
    s
}
/// Locale: +8 the language, +0x1a the country (what the engine asks of it here).
pub unsafe fn new_locale(l: u64, language: u64, country: u64) -> u64 {
    std::ptr::write_bytes((l + 8) as *mut u8, 0, 24);
    for (at, from, room) in [(8, language, 11), (0x1a, country, 3)] {
        let mut k = 0;
        while from != 0 && k < room && r8(from + k) != 0 { w8(l + at + k, r8(from + k)); k += 1 }
    }
    l
}
pub unsafe fn copy_locale(to: u64, from: u64) -> u64 { if to != from { std::ptr::copy((from + 8) as *const u8, (to + 8) as *mut u8, 24) } to }

/// DecimalFormat: +0x148 whether groups are set apart, +0x150 the fewest digits before the point, +0x154 the most and +0x158
/// the fewest behind it, +0x170, +0x198, +0x1c0, +0x1e8 what stands before and after a positive and a negative number,
/// +0x244 the size of a group, +0x250 the symbols (+8 the point, +0x30 the mark between groups).
pub unsafe fn most_behind(f: u64, n: i32) -> u64 { let n = n.clamp(0, 340); i32w(f + 0x154, n); if i32r(f + 0x158) > n { i32w(f + 0x158, n) } 0 }
pub unsafe fn fewest_behind(f: u64, n: i32) -> u64 { let n = n.clamp(0, 340); i32w(f + 0x158, n); if i32r(f + 0x154) < n { i32w(f + 0x154, n) } 0 }
pub unsafe fn groups(f: u64, on: bool) -> u64 { w8(f + 0x148, on as u8); 0 }

pub unsafe fn format(f: u64, value: f64, out: u64) -> u64 {
    if !value.is_finite() { super::stop("a number that is none is made a text") }
    let symbols = r64(f + 0x250);
    let digits = decimal(value.abs(), i32r(f + 0x150).max(0) as usize, i32r(f + 0x154).max(0) as usize, i32r(f + 0x158).max(0) as usize);
    let (whole, behind) = digits;
    let mut text = chars(out);
    let negative = value.is_sign_negative();
    text.extend(chars(f + if negative { 0x1c0 } else { 0x170 }));
    let size = if r8(f + 0x148) != 0 { i32r(f + 0x244).max(0) as usize } else { 0 };
    for (k, d) in whole.iter().enumerate() {
        if k > 0 && size > 0 && (whole.len() - k) % size == 0 { text.extend(chars(symbols + 0x30)) }
        text.push(*d as u16);
    }
    if !behind.is_empty() { text.extend(chars(symbols + 8)); text.extend(behind.iter().map(|d| *d as u16)) }
    text.extend(chars(f + if negative { 0x1e8 } else { 0x198 }));
    set(out, &text);
    out
}
/// The digits before and behind the point: ICU 52 takes 17 significant ones and rounds them half to even.
fn decimal(value: f64, fewest_before: usize, most: usize, fewest: usize) -> (Vec<u8>, Vec<u8>) {
    let text = format!("{value:.16e}");
    let (mantissa, exponent) = text.split_once('e').unwrap();
    let mut digits: Vec<u8> = mantissa.bytes().filter(|b| *b != b'.').collect();
    let mut point = exponent.parse::<i32>().unwrap() + 1; // digits before the point
    if value == 0.0 { digits.clear(); point = 0 }
    let keep = point + most as i32;
    if keep < 0 { digits.clear() } else if (keep as usize) < digits.len() {
        let keep = keep as usize;
        let rest = &digits[keep..];
        let up = rest[0] > b'5' || rest[0] == b'5' && (rest[1..].iter().any(|d| *d != b'0') || keep > 0 && digits[keep - 1] & 1 == 1);
        digits.truncate(keep);
        if up {
            let mut k = keep;
            loop {
                if k == 0 { digits.insert(0, b'1'); point += 1; break }
                k -= 1;
                if digits[k] == b'9' { digits[k] = b'0' } else { digits[k] += 1; break }
            }
        }
    }
    let at = |k: i32| if k >= 0 && (k as usize) < digits.len() { digits[k as usize] } else { b'0' };
    let mut whole: Vec<u8> = (0..point.max(0)).map(at).collect();
    while whole.len() < fewest_before { whole.insert(0, b'0') }
    let mut behind: Vec<u8> = (0..most as i32).map(|k| at(point + k)).collect();
    while behind.len() > fewest && behind.last() == Some(&b'0') { behind.pop(); }
    (whole, behind)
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
