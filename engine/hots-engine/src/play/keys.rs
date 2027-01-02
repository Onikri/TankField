//! The keys the interface names on its buttons and in its hints: those of the client's set, in the text the game itself keeps them in
//! (Accounts/*/Hotkeys/*.StormHotkeys, which has only what differs from the standard ones). 0x69ce10(name, path) reads such a file, makes the
//! table of all commands anew and tells everybody who shows a key; the options of the game do the same with a chosen set. The file lies in
//! the engine's own temporary documents.
use super::{call, screen};
use crate::rt::{Target as Place, *};

const READ: u32 = 0x69ce10; // &name, &path

/// What the client wants to have shown; empty: the standard keys.
pub static mut WANTED: String = String::new();
/// For which interface, and what it has been told.
static mut TOLD: (u64, String) = (0, String::new());
/// The language of the keyboard the game has last heard of: it takes a set's letters for places on the American keyboard and writes on its
/// buttons what stands there (0x291f00). It asks for the language once and again after the system's message of another one, which its window
/// does not get here.
static mut LANGUAGE: isize = 0;
const LAYOUT: u64 = 0x300ae00;
const LAYOUT_IS_KNOWN: u64 = 0x300ae08; // the lowest bit

/// The language in use, while a window of this process is the one that is typed into.
unsafe fn language() -> Option<isize> {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
        fn GetKeyboardLayout(thread: u32) -> isize;
    }
    let mut process = 0;
    let thread = GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
    (thread != 0 && process == std::process::id()).then(|| GetKeyboardLayout(thread))
}

/// GetKeyNameTextW: what stands on the key at this place. The system answers in the language of the asking thread; the engine's has no window
/// that is typed into, so the letters are said in the client's.
pub unsafe fn name_of(which: u32, out: u64, size: u32) -> u64 {
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyNameTextW(which: i32, out: *mut u16, size: i32) -> i32;
        fn MapVirtualKeyExW(code: u32, how: u32, layout: isize) -> u32;
    }
    let (place, more) = (which >> 16 & 0xff, which >> 24 & 1 != 0);
    if LANGUAGE != 0 && !more && size > 1 && matches!(place, 0x02..=0x0d | 0x10..=0x1b | 0x1e..=0x29 | 0x2b..=0x35) {
        let letter = MapVirtualKeyExW(MapVirtualKeyExW(place, 1, LANGUAGE), 2, LANGUAGE) as u16; // place to key, key to letter
        if letter > 0x20 { (w16(out, letter), w16(out + 2, 0)); return 1 }
    }
    GetKeyNameTextW(which as i32, out as *mut u16, size as i32) as u64
}

/// A text as the engine hands it over: where, how long, and what it counts itself (-1: not yet).
#[repr(C)]
struct Text(u64, u32, [u32; 5]);
impl Text { fn of(text: &str) -> Self { Text(text.as_ptr() as u64, text.len() as u32, [u32::MAX; 5]) } }

pub unsafe fn before_a_picture() {
    let interface = r64(img(screen::INTERFACE));
    if interface == 0 { return }
    let (wanted, told) = (&*std::ptr::addr_of!(WANTED), &mut *std::ptr::addr_of_mut!(TOLD));
    if told.0 != interface { *told = (interface, String::new()) }
    let other = language().filter(|l| *l != LANGUAGE);
    if let Some(other) = other {
        LANGUAGE = other;
        w64(img(LAYOUT), other as u64);
        w8(img(LAYOUT_IS_KNOWN), r8(img(LAYOUT_IS_KNOWN)) | 1);
    }
    if *wanted == told.1 && other.is_none() { return }
    told.1.clone_from(wanted);
    let path = std::path::Path::new(&*std::ptr::addr_of!(super::boot::HOME)).join("client.StormHotkeys");
    if let Err(why) = std::fs::write(&path, &told.1) { println!("the keys are not shown: {why}"); return }
    let path = path.display().to_string();
    let (name, path) = (Text::of("client"), Text::of(&path));
    call(Place::Rva(READ), &[&name as *const Text as u64, &path as *const Text as u64]);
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
