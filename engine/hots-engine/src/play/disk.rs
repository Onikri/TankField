//! The engine's files. It reads the user's disk and changes nothing there: what would change it is answered with "access
//! denied". Its temporary folder (it unpacks a replay there) is a folder of the player's, taken away at the end.
use super::{state, system::Machine};
use crate::rt::*;
use std::io::{Seek, SeekFrom, Write};
use std::os::windows::fs::FileExt;

pub struct File { pub real: Option<std::fs::File>, pub archive: Option<u32>, pub at: u64, pub size: u64, pub path: String, pub ours: bool, pub goes: Option<String>, pub over: Option<String>, pub view: Option<View>, pub looked: bool }
/// Some files go away with their handle.
impl Drop for File { fn drop(&mut self) { if let Some(p) = self.goes.take() { self.real = None; let _ = std::fs::remove_file(p); } } }
static mut FOLDER: Option<(Vec<String>, std::path::PathBuf)> = None;
/// PLAY_FILES=1: prints every read.
pub static mut FILES: bool = false;

#[link(name = "kernel32")]
extern "system" {
    fn GetLongPathNameW(name: *const u16, out: *mut u16, room: u32) -> u32;
    fn GetLastError() -> u32;
    fn CreateFileMappingW(file: isize, security: u64, protection: u32, high: u32, low: u32, name: u64) -> isize;
    fn MapViewOfFile(mapping: isize, access: u32, high: u32, low: u32, size: usize) -> *const u8;
    fn UnmapViewOfFile(at: *const u8) -> i32;
    fn CloseHandle(handle: isize) -> i32;
}

pub unsafe fn wide_text(at: u64) -> String {
    let mut n = 0;
    while r16(at + 2 * n) != 0 { n += 1 }
    String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, n as usize))
}
pub unsafe fn plain_text(at: u64) -> String { std::ffi::CStr::from_ptr(at as *const i8).to_string_lossy().into_owned() }
/// The folder that stands for the engine's temporary one.
pub unsafe fn temporary(folder: std::path::PathBuf) {
    let temp = std::env::temp_dir().display().to_string();
    let mut long = [0u16; 600];
    let n = GetLongPathNameW(state::wide(&temp).as_ptr(), long.as_mut_ptr(), 600) as usize;
    let roots = [temp, String::from_utf16_lossy(&long[..n.min(600)])];
    FOLDER = Some((roots.iter().map(|r| r.trim_end_matches('\\').to_lowercase() + "\\heroes of the storm").collect(), folder));
}
pub unsafe fn clean() { if let Some((_, folder)) = &*std::ptr::addr_of!(FOLDER) { let _ = std::fs::remove_dir_all(folder); } }
/// A folder that has just been deleted (the start does it, and a client that was closed a moment ago) is there until the last one who has it
/// open lets go: so long the system refuses to make it.
fn make(folder: &std::path::Path) {
    for _ in 0..60 {
        match std::fs::create_dir_all(folder) { Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => std::thread::sleep(std::time::Duration::from_millis(50)), other => return other.unwrap_or_else(|e| panic!("the temporary folder {}: {e}", folder.display())) }
    }
    std::fs::create_dir_all(folder).unwrap_or_else(|e| panic!("the temporary folder {}: {e}", folder.display()));
}
unsafe fn place(path: &str) -> Option<String> {
    let (roots, folder) = (*std::ptr::addr_of!(FOLDER)).as_ref()?;
    let plain = path.strip_prefix("\\\\?\\").unwrap_or(path);
    if plain.to_lowercase().starts_with(&folder.display().to_string().to_lowercase()) { return Some(plain.to_string()) }
    let root = roots.iter().find(|r| plain.to_lowercase().starts_with(r.as_str()))?;
    make(folder);
    Some(folder.display().to_string() + &plain[root.len()..])
}

/// What the client makes in the game's folder (a try whether it can write there) is made in the temporary one instead and found there
/// afterwards; what stands in the game's folder is read and never written.
static mut LAID_OVER: Option<(String, std::path::PathBuf)> = None;
pub unsafe fn lay_over(game: &str, folder: std::path::PathBuf) { LAID_OVER = Some((game.to_lowercase() + "\\", folder)); }
/// A folder with what another version of the game has in the place of the installed one's files (hots-game-data, older.rs): a file that is
/// there is read instead of the game's.
pub static mut OLDER: Option<std::path::PathBuf> = None;
unsafe fn older(path: &str) -> Option<String> {
    let (folder, (game, _)) = ((*std::ptr::addr_of!(OLDER)).as_ref()?, (*std::ptr::addr_of!(LAID_OVER)).as_ref()?);
    let plain = path.strip_prefix("\\\\?\\").unwrap_or(path).replace('/', "\\");
    if !plain.to_lowercase().starts_with(game.as_str()) { return None }
    Some(folder.join(&plain[game.len()..])).filter(|file| file.is_file()).map(|file| file.display().to_string())
}
/// Folders like the installed game's own `maps`, the first that has a map gives it. The game takes a map that lies below its own `maps`
/// before the one of its archives; here the data folder is another one, so a map it has not is copied from there into the temporary folder,
/// once a run.
pub static mut MAPS: Vec<std::path::PathBuf> = Vec::new();
/// makes: a file that is not there yet; changes: one that is there may be written to, so a copy of it stands in its place from now on.
unsafe fn laid(path: &str, makes: bool, changes: bool) -> Option<String> {
    let (game, folder) = (*std::ptr::addr_of!(LAID_OVER)).as_ref()?;
    let plain = &path.strip_prefix("\\\\?\\").unwrap_or(path).replace('/', "\\");
    if !plain.to_lowercase().starts_with(game.as_str()) { return None }
    let at = folder.join(&plain[game.len()..]);
    if at.exists() { return Some(at.display().to_string()) }
    let from = older(plain).unwrap_or_else(|| plain.clone());
    let there = std::fs::metadata(&from).ok();
    let name = plain[game.len()..].to_lowercase();
    let map = name.strip_prefix("maps\\").filter(|_| there.is_none()).and_then(|name| (*std::ptr::addr_of!(MAPS)).iter().map(|maps| maps.join(name)).find(|m| m.is_file()));
    if let Some(map) = map {
        make(at.parent().unwrap());
        std::fs::copy(map, &at).expect("a copy of the game's map");
        return Some(at.display().to_string());
    }
    let copies = changes && there.as_ref().is_some_and(|d| d.is_file() && d.len() < 0x400_0000);
    if !copies && (!makes || there.is_some()) { return None }
    make(at.parent().unwrap());
    if copies { std::fs::copy(&from, &at).expect("a copy of the game's file"); }
    Some(at.display().to_string())
}

/// A large file of the game's the client opens to write: it is only ever read; what is written to it is kept here, by its path, and seen by
/// all who read it.
static mut WRITTEN: Vec<(String, u64, Vec<u8>)> = Vec::new();
fn over(path: &str) -> String { path.strip_prefix("\\\\?\\").unwrap_or(path).replace('/', "\\").to_lowercase() }
unsafe fn may_seem_written(path: &str) -> bool {
    let Some((game, _)) = (*std::ptr::addr_of!(LAID_OVER)).as_ref() else { return false };
    over(path).starts_with(game.as_str()) && (std::path::Path::new(path).is_file() || older(path).is_some())
}
/// A large file that is only read, seen in memory: the client reads the archives' tables in hundreds of thousands of small pieces.
pub struct View { at: *const u8, size: u64 }
impl Drop for View { fn drop(&mut self) { unsafe { UnmapViewOfFile(self.at) }; } }
unsafe fn view(f: &std::fs::File, size: u64) -> Option<View> {
    use std::os::windows::io::AsRawHandle;
    if size < 1 << 20 { return None }
    let mapping = CreateFileMappingW(f.as_raw_handle() as isize, 0, 2, 0, 0, 0); // PAGE_READONLY
    if mapping == 0 { return None }
    let at = MapViewOfFile(mapping, 4, 0, 0, 0); // FILE_MAP_READ
    CloseHandle(mapping);
    (!at.is_null()).then_some(View { at, size })
}
/// A part of the file as the client sees it.
pub unsafe fn seen(f: &File, at: u64, into: &mut [u8]) -> usize {
    let mut n = match &f.view {
        Some(v) if at + into.len() as u64 <= v.size => { std::ptr::copy_nonoverlapping(v.at.add(at as usize), into.as_mut_ptr(), into.len()); into.len() }
        _ => f.real.as_ref().map_or(0, |r| read_at(r, at, into)),
    };
    if let Some(key) = &f.over {
        for (_, place, data) in WRITTEN.iter().filter(|w| w.0 == *key) {
            let (lo, hi) = (at.max(*place), (at + into.len() as u64).min(place + data.len() as u64));
            if lo < hi { into[(lo - at) as usize..(hi - at) as usize].copy_from_slice(&data[(lo - place) as usize..(hi - place) as usize]); n = n.max((hi - at) as usize) }
        }
    }
    n
}
/// What is kept here of the client's state (memo.rs).
pub unsafe fn told() -> Vec<(&'static str, String)> { vec![("written beside", format!("{:?}", WRITTEN.iter().map(|w| (&w.0, w.1, w.2.len())).collect::<Vec<_>>()))] }
/// While a step of the start is being watched (memo.rs): how often something in the player's own folder was made or written, and the files
/// that were asked for.
pub static mut TOUCHED: u32 = 0;
pub static mut LOOKED_AT: Option<std::collections::BTreeSet<String>> = None;
unsafe fn looked_at(path: &str) { if let Some(all) = &mut *std::ptr::addr_of_mut!(LOOKED_AT) { if !all.contains(path) { all.insert(path.into()); } } }
/// What is at a path: nothing 0, a file 1, a folder 2; a file's size and when it was written.
pub fn stands(path: &str) -> [u64; 3] {
    use std::os::windows::fs::MetadataExt;
    // the player's own: that it is there; what is in it are the client's notes of this start
    if unsafe { (*std::ptr::addr_of!(FOLDER)).as_ref() }.is_some_and(|f| std::path::Path::new(path).starts_with(&f.1)) { return [match std::fs::metadata(path) { Err(_) => 0, Ok(d) => 1 + d.is_dir() as u64 }, 0, 0] }
    match std::fs::metadata(path) { Err(_) => [0; 3], Ok(d) if d.is_dir() => [2, 0, 0], Ok(d) => [1, d.len(), d.last_write_time()] }
}
/// An open file, as memo.rs keeps it.
#[derive(Clone, PartialEq, Debug)]
pub struct Stands { pub handle: u64, pub at: u64, pub size: u64, pub path: String, pub over: String }
pub fn kept(m: &Machine) -> Result<Vec<Stands>, String> {
    let mut all: Vec<Stands> = m.files.iter().filter(|f| !f.1.ours).map(|(h, f)| Stands { handle: *h, at: f.at, size: f.size, path: f.path.clone(), over: f.over.clone().unwrap_or_default() }).collect();
    all.sort_by_key(|f| f.handle);
    if m.files.values().any(|f| f.archive.is_some()) { return Err("a file of an archive is open".into()) }
    Ok(all)
}
pub unsafe fn becomes(m: &mut Machine, files: &[Stands]) {
    m.files.retain(|h, f| f.ours || files.iter().any(|f| f.handle == *h));
    for f in files {
        if let Some(there) = m.files.get_mut(&f.handle) { (there.at, there.size) = (f.at, f.size); continue }
        let real = std::fs::File::open(older(&f.path).unwrap_or_else(|| f.path.clone())).ok();
        m.files.insert(f.handle, File { real, archive: None, at: f.at, size: f.size, path: f.path.clone(), ours: false, goes: None, over: Some(f.over.clone()).filter(|o| !o.is_empty()), view: None, looked: false });
    }
}
pub fn read_at(file: &std::fs::File, at: u64, into: &mut [u8]) -> usize {
    let mut n = 0;
    while n < into.len() { match file.seek_read(&mut into[n..], at + n as u64) { Ok(0) | Err(_) => break, Ok(k) => n += k } }
    n
}
pub unsafe fn read(m: &mut Machine, a: &[u64; 16]) -> u64 { // handle, buffer, size, read, overlapped
    let Some(f) = m.files.get_mut(&a[0]) else { m.error = 6; return 0 };
    if f.real.is_none() { // a file of the recorded process; an update of the game may have removed it: its handle leads nowhere
        match std::fs::File::open(&f.path) { Ok(r) => { f.size = r.metadata().map_or(0, |d| d.len()); f.real = Some(r) } Err(_) => { m.error = 6; return 0 } }
    }
    if a[4] != 0 { f.at = r64(a[4] + 0x10) }
    if !f.looked && !f.ours { f.looked = true; f.view = view(f.real.as_ref().unwrap(), f.size) }
    state::writable(a[1], a[2] as u32 as u64);
    let into = std::slice::from_raw_parts_mut(a[1] as *mut u8, a[2] as u32 as usize);
    let (from, mut n) = (f.at, seen(f, f.at, into));
    if let Some(patches) = f.archive.and_then(|x| m.patches.get(&x)) {
        let patches = &patches[patches.partition_point(|p| p.0 + p.1 <= from)..];
        // the archive is shorter now than it was: what stood behind its end is in the patches
        for (at, size, _) in patches { if *at > from + n as u64 { break } n = n.max((at + size - from) as usize).min(into.len()); }
        let end = from + n as u64;
        for (at, size, place) in patches {
            if *at >= end { break }
            let (lo, hi) = (from.max(*at), end.min(at + size));
            if lo < hi { read_at(m.patch_file.as_ref().unwrap(), place + lo - at, &mut into[(lo - from) as usize..(hi - from) as usize]); }
        }
    }
    f.at += n as u64;
    if FILES { println!("[{}] read {} {from:x}+{:x}: {n:x}, file {:x}, begins {:02x?}", super::LOOP, f.path.rsplit('\\').next().unwrap(), a[2] as u32, f.size, &into[..n.min(16)]) }
    if a[3] != 0 { w32(a[3], n as u32) }
    if a[4] != 0 { w64(a[4], 0); w64(a[4] + 8, n as u64) }
    1
}
pub unsafe fn write(m: &mut Machine, a: &[u64; 16]) -> u64 { // handle, data, size, written, overlapped
    if a[3] != 0 { w32(a[3], a[2] as u32) }
    if let Some(f) = m.files.get_mut(&a[0]).filter(|f| !f.ours && f.over.is_some()) {
        if a[4] != 0 { f.at = r64(a[4] + 0x10) }
        if FILES { println!("[{}] kept beside {}: {:x}+{:x}", super::LOOP, f.path, f.at, a[2] as u32) }
        WRITTEN.push((f.over.clone().unwrap(), f.at, std::slice::from_raw_parts(a[1] as *const u8, a[2] as u32 as usize).to_vec()));
        f.at += a[2] as u32 as u64;
        f.size = f.size.max(f.at);
        if a[4] != 0 { w64(a[4], 0); w64(a[4] + 8, a[2] as u32 as u64) }
        return 1
    }
    let Some(f) = m.files.get_mut(&a[0]).filter(|f| f.ours) else { return 1 }; // nothing of the user's is written: "done", as the verified host answers
    if a[4] != 0 { f.at = r64(a[4] + 0x10) }
    TOUCHED += 1;
    let real = f.real.as_mut().unwrap();
    real.seek(SeekFrom::Start(f.at)).expect("the temporary file");
    real.write_all(std::slice::from_raw_parts(a[1] as *const u8, a[2] as u32 as usize)).expect("the temporary file");
    f.at += a[2] as u32 as u64;
    f.size = f.size.max(f.at);
    if a[4] != 0 { w64(a[4], 0); w64(a[4] + 8, a[2] as u32 as u64) }
    1
}
pub unsafe fn cut(m: &mut Machine, a: &[u64; 16]) -> u64 { // SetEndOfFile
    let Some(f) = m.files.get_mut(&a[0]).filter(|f| f.ours) else { m.error = 5; return 0 };
    TOUCHED += 1;
    f.real.as_ref().unwrap().set_len(f.at).expect("the temporary file");
    f.size = f.at;
    1
}
pub unsafe fn open(m: &mut Machine, a: &[u64; 16]) -> u64 { // name, access, share, security, how, flags, template
    let path = wide_text(a[0]);
    let (access, how, ours) = (a[1] as u32, a[4] as u32, place(&path).or_else(|| laid(&path, matches!(a[4] as u32, 1 | 2 | 4), a[1] as u32 & 0x500d_0116 != 0)));
    let from = older(&path).unwrap_or_else(|| path.clone());
    if ours.is_some() { TOUCHED += 1 } else { looked_at(&from) }
    let made = match &ours {
        Some(p) => std::fs::OpenOptions::new().read(true).write(true).create(matches!(how, 2 | 4)).create_new(how == 1).truncate(matches!(how, 2 | 5)).open(p),
        None if matches!(how, 3 | 4) && a[5] as u32 & 0x0400_0000 == 0 && access & 0x0001_0000 == 0 && may_seem_written(&path) => std::fs::File::open(&from),
        None if access & 0x500d_0116 != 0 || how != 3 || a[5] as u32 & 0x0400_0000 != 0 => { if FILES { println!("[{}] may not open {path}: access {access:x}, how {how}, {:x}", super::LOOP, a[5] as u32) } m.error = 5; return u64::MAX } // rights to write, not OPEN_EXISTING, delete on close
        None => std::fs::File::open(&from),
    };
    if FILES { println!("[{}] {} {path}", super::LOOP, if made.is_ok() { "open" } else { "cannot open" }) }
    match made {
        Ok(real) => {
            m.opened += 4;
            let over = if ours.is_none() && may_seem_written(&path) { Some(over(&path)) } else { None };
            let size = real.metadata().map_or(0, |d| d.len()).max(WRITTEN.iter().filter(|w| Some(&w.0) == over.as_ref()).map(|w| w.1 + w.2.len() as u64).max().unwrap_or(0));
            let handle = 0x4000_0000 + m.opened;
            m.files.insert(handle, File { real: Some(real), archive: None, at: 0, size, path, goes: ours.clone().filter(|_| a[5] as u32 & 0x0400_0000 != 0), ours: ours.is_some(), over, view: None, looked: false });
            m.error = 0;
            handle
        }
        Err(e) => { m.error = e.raw_os_error().unwrap_or(2) as u32; u64::MAX }
    }
}
/// Functions of paths: the system's own, below the temporary folder with the player's folder in its place. Those that would
/// change something work only there.
pub const BY_PATH: [&str; 9] = ["GetFileAttributesW", "GetFileAttributesExW", "FindFirstFileW", "FindFirstFileExW", "DeleteFileW", "CreateDirectoryW", "RemoveDirectoryW", "SetFileAttributesW", "GetFileSecurityW"];
pub unsafe fn by_path(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let path = wide_text(a[0]);
    let ours = place(&path).or_else(|| laid(&path, m.short(m.target).starts_with("CreateDirectory"), false)).or_else(|| older(&path).filter(|_| m.short(m.target).starts_with("Get") || m.short(m.target).starts_with("Find")));
    if !m.short(m.target).starts_with("Get") { TOUCHED += 1 }
    looked_at(ours.as_ref().unwrap_or(&path));
    if ours.is_none() && !(m.short(m.target).starts_with("Get") || m.short(m.target).starts_with("Find")) { m.error = 5; return 0 }
    let name = ours.map(|p| state::wide(&p));
    for at in &a[1..6] { state::writable(*at, 0x1000); } // it may write its answer there
    let f: extern "system" fn(u64, u64, u64, u64, u64, u64) -> u64 = std::mem::transmute(m.real[&m.target]);
    let r = f(name.as_ref().map_or(a[0], |n| n.as_ptr() as u64), a[1], a[2], a[3], a[4], a[5]);
    m.error = GetLastError();
    r
}
/// The same for a pair of paths: both have to be ours (a copy may come from anywhere).
pub unsafe fn by_paths(m: &mut Machine, a: &[u64; 16]) -> u64 {
    TOUCHED += 1;
    let (from, to) = (wide_text(a[0]), if a[1] != 0 { wide_text(a[1]) } else { String::new() });
    let (Some(to), copy) = (place(&to), m.short(m.target).starts_with("Copy")) else { m.error = 5; return 0 };
    let source = match place(&from) { Some(p) => p, None if copy => from, None => { m.error = 5; return 0 } };
    match if copy { std::fs::copy(source, to).map(|_| ()) } else { std::fs::rename(source, to) } { Ok(_) => 1, Err(e) => { m.error = e.raw_os_error().unwrap_or(5) as u32; 0 } }
}
pub unsafe fn about(m: &mut Machine, a: &[u64; 16]) -> u64 { // GetFileInformationByHandle
    use std::os::windows::fs::MetadataExt;
    let Some(d) = m.files.get(&a[0]).and_then(|f| f.real.as_ref()).and_then(|r| r.metadata().ok()) else { m.error = 6; return 0 };
    std::ptr::write_bytes(a[1] as *mut u8, 0, 0x34);
    w32(a[1], d.file_attributes());
    for (k, t) in [d.creation_time(), d.last_access_time(), d.last_write_time()].into_iter().enumerate() { w32(a[1] + 4 + 8 * k as u64, t as u32); w32(a[1] + 8 + 8 * k as u64, (t >> 32) as u32) }
    w32(a[1] + 0x20, (d.file_size() >> 32) as u32); w32(a[1] + 0x24, d.file_size() as u32); w32(a[1] + 0x28, 1);
    1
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
