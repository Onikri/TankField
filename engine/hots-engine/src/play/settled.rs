//! The game's own libraries (ICU and the C runtime it stands on) at the same place in every start. Windows chooses the place of such a library anew
//! whenever no program holds it open, and their addresses are in the engine's memory from its import cells on: no state of one start would be equal
//! to that of another, and no kept step of the start would fit (memo.rs). So the client opens copies of them, IMAGE.libraries\NAME, that say
//! themselves where they are to lie, as the client's own program does (/DYNAMICBASE:NO, /BASE). The game's folder stays as it is.
//!
//! A copy is the file with every address in it (its relocations) moved to the new place; code and tables are the same. It is made again and
//! compared at each start. Where a library cannot be moved, or a copy cannot be written or opened, the game's own is opened as before: then
//! memo.rs sees another state and works the steps out.
use super::state;
use crate::rt::*;
use std::path::{Path, PathBuf};

/// Nothing of the system's lies between the heaps and the libraries of a process; state.rs's room is below, boot.rs's numbers are above.
const FROM: u64 = 0x6d00_0000_0000;
#[link(name = "kernel32")]
extern "system" { fn LoadLibraryExW(name: *const u16, file: u64, flags: u32) -> u64; }
/// The copies that lie where they are to lie: from, to.
static mut PLACES: Vec<(u64, u64)> = Vec::new();
pub unsafe fn places() -> &'static [(u64, u64)] { &*std::ptr::addr_of!(PLACES) }
pub unsafe fn has(a: u64) -> bool { places().iter().any(|p| (p.0..p.1).contains(&a)) }

/// A library's file, looked at with bounds: whatever is not as expected is None.
struct File { bytes: Vec<u8>, head: usize, sections: Vec<[usize; 4]> }
impl File {
    fn new(bytes: Vec<u8>) -> Option<File> {
        let mut f = File { bytes, head: 0, sections: Vec::new() };
        let start = f.word(0x3c)? as usize;
        f.head = start + 24;
        if f.word(start)? != 0x4550 || f.half(start + 4)? != 0x8664 || f.half(f.head)? != 0x20b { return None } // "PE", x64, PE32+
        let first = f.head + f.half(start + 20)? as usize;
        for k in 0..f.half(start + 6)? as usize { let at = first + 40 * k; f.sections.push([f.word(at + 12)? as usize, f.word(at + 8)? as usize, f.word(at + 20)? as usize, f.word(at + 16)? as usize]) } // address, size, place in the file, size there
        Some(f)
    }
    fn half(&self, at: usize) -> Option<u16> { Some(u16::from_le_bytes(self.bytes.get(at..at + 2)?.try_into().ok()?)) }
    fn word(&self, at: usize) -> Option<u32> { Some(u32::from_le_bytes(self.bytes.get(at..at + 4)?.try_into().ok()?)) }
    fn long(&self, at: usize) -> Option<u64> { Some(u64::from_le_bytes(self.bytes.get(at..at + 8)?.try_into().ok()?)) }
    fn set(&mut self, at: usize, what: &[u8]) -> Option<()> { self.bytes.get_mut(at..at + what.len())?.copy_from_slice(what); Some(()) }
    /// Where an address of the library's stands in the file.
    fn place(&self, at: usize) -> Option<usize> { self.sections.iter().find(|s| s[0] <= at && at < s[0] + s[3]).map(|s| at - s[0] + s[2]) }
    /// One of the tables the head names: address, size.
    fn table(&self, k: usize) -> Option<(usize, usize)> { Some((self.word(self.head + 112 + 8 * k)? as usize, self.word(self.head + 116 + 8 * k)? as usize)) }
    fn size(&self) -> Option<u64> { Some(self.word(self.head + 56)? as u64) }
    /// The libraries it needs.
    fn needs(&self) -> Option<Vec<String>> {
        let (at, size) = self.table(1)?;
        let mut all = Vec::new();
        if size == 0 { return Some(all) }
        for at in (self.place(at)?..).step_by(20) {
            let name = self.word(at + 12)? as usize;
            if name == 0 { return Some(all) }
            let text = self.bytes.get(self.place(name)?..)?;
            all.push(String::from_utf8_lossy(&text[..text.iter().position(|b| *b == 0)?]).into_owned());
        }
        None
    }
    /// The same library for this place.
    fn moved(mut self, to: u64) -> Option<Vec<u8>> {
        let by = to.wrapping_sub(self.long(self.head + 24)?);
        if self.half(self.head - 2)? & 1 != 0 { return None } // its relocations were taken out: it can only lie where it was made for
        let (at, size) = self.table(5)?;
        let mut at = if size == 0 { 0 } else { self.place(at)? };
        let end = at + size;
        while at + 8 <= end {
            let (page, size) = (self.word(at)? as usize, self.word(at + 4)? as usize);
            if size < 8 { break }
            for k in (at + 8..at + size).step_by(2) {
                let it = self.half(k)? as usize;
                match it >> 12 {
                    0 => {} // fills the block up
                    10 => { let word = self.place(page + (it & 0xfff))?; let now = self.long(word)?.wrapping_add(by); self.set(word, &now.to_le_bytes())? }
                    _ => return None,
                }
            }
            at += size;
        }
        self.set(self.head + 24, &to.to_le_bytes())?;
        let kind = self.half(self.head + 70)? & !0x60; // not wherever the system likes: DYNAMIC_BASE, HIGH_ENTROPY_VA
        self.set(self.head + 70, &kind.to_le_bytes())?;
        self.set(self.head + 64, &[0; 4])?; // the sum of the file
        // it is not the file its maker signed any more
        let (signed, size) = self.table(4)?;
        self.set(self.head + 112 + 8 * 4, &[0; 8])?;
        if size != 0 && signed + size == self.bytes.len() { self.bytes.truncate(signed) }
        Some(self.bytes)
    }
}

/// These libraries of this folder and all they need of what lies there, by name: every one has its place by that order.
fn wanted(folder: &Path, names: &[String]) -> Option<Vec<(String, File)>> {
    let (mut left, mut all): (Vec<String>, Vec<(String, File)>) = (names.iter().map(|n| n.to_lowercase()).collect(), Vec::new());
    while let Some(name) = left.pop() {
        if all.iter().any(|a| a.0 == name) { continue }
        let file = File::new(std::fs::read(folder.join(&name)).ok()?)?;
        left.extend(file.needs()?.into_iter().map(|n| n.to_lowercase()).filter(|n| folder.join(n).is_file()));
        all.push((name, file));
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    Some(all)
}
/// The copy as it has to be, written if it is not there; another start may be writing or holding it at the same time.
fn copy(path: &Path, bytes: &[u8]) -> bool {
    let there = || std::fs::read(path).is_ok_and(|b| b == bytes);
    if there() { return true }
    let beside = path.with_extension(format!("new{}", std::process::id()));
    let done = std::fs::write(&beside, bytes).and_then(|_| std::fs::rename(&beside, path));
    if done.is_err() { let _ = std::fs::remove_file(&beside); }
    done.is_ok() || there()
}
/// Opens the copies of these libraries of the game's folder and says where the files are; None: the game's own are to be opened.
pub unsafe fn open(image: &str, folder: &Path, names: &[String]) -> Option<PathBuf> {
    // PLAY_SETTLED=0: the game's own, wherever the system puts them
    if std::env::var("PLAY_SETTLED").as_deref() == Ok("0") { return None }
    let to = PathBuf::from(format!("{image}.libraries"));
    std::fs::create_dir_all(&to).ok()?;
    let (mut at, mut all) = (FROM, Vec::new());
    for (name, file) in wanted(folder, names)? {
        let size = file.size()?;
        if !copy(&to.join(&name), &file.moved(at)?) { return None }
        all.push((name, at, at + size));
        at = (at + size + 0x1_ffff) & !0xffff;
    }
    for (name, from, end) in all {
        let module = LoadLibraryExW(state::wide(&to.join(&name).display().to_string()).as_ptr(), 0, 8); // with the libraries beside it
        if module == 0 { return None }
        if module == from { (*std::ptr::addr_of_mut!(PLACES)).push((from, end)) } // else the system does not let anything say where it lies: it is met as any other library
    }
    Some(to)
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
