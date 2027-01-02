//! The memory of an opened match (STATE.bin, STATE.tsv, STATE.heap of save_state.py): mapped copy-on-write at the addresses
//! it had, so nothing is read before it is touched and the file stays as it is. A piece becomes this process's own when it is
//! first written to (`writable`): the system counts a copy of everything that may be written, all of it at once, as memory in use.
use super::system::{self, Arena};
use crate::rt::*;
use std::os::windows::ffi::OsStrExt;

type Handle = isize;
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(name: *const u16, access: u32, share: u32, security: usize, how: u32, flags: u32, template: Handle) -> Handle;
    fn CreateFileMappingW(file: Handle, security: usize, protect: u32, high: u32, low: u32, name: usize) -> Handle;
    fn MapViewOfFileEx(mapping: Handle, access: u32, high: u32, low: u32, size: usize, at: u64) -> u64;
    fn UnmapViewOfFile(at: u64) -> i32;
    fn VirtualFree(at: u64, size: usize, kind: u32) -> i32;
    fn VirtualProtect(at: u64, size: usize, protect: u32, before: *mut u32) -> i32;
    pub fn VirtualQuery(at: u64, info: *mut u64, size: usize) -> usize;
    pub fn VirtualAlloc(at: u64, size: usize, kind: u32, protect: u32) -> u64;
    fn GetCurrentThreadId() -> u32;
    fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*const [*const u64; 2]) -> i32) -> usize;
}
pub fn wide(s: &str) -> Vec<u16> { std::ffi::OsStr::new(s).encode_wide().chain([0]).collect() }

/// What STATE.tsv says beside the views.
static mut FACTS: Vec<Vec<String>> = Vec::new();
fn hex(s: &str) -> u64 { u64::from_str_radix(s, 16).expect("a number of STATE.tsv") }

/// Maps the memory; false when a part of it is taken by this process.
pub fn reserved(path: &str) -> bool {
    let text = std::fs::read_to_string(format!("{path}.tsv")).unwrap_or_else(|e| panic!("{path}.tsv: {e}"));
    let row = |l: &str, kind: &str| l.strip_prefix(kind).map(|l| { let mut n = l.split('\t').map(hex); [n.next().unwrap(), n.next().unwrap(), n.next().unwrap()] });
    // which file, address, size, place in the file; "base_view": this piece is the same in the other state the row base_state names
    let views: Vec<(usize, [u64; 3])> = text.lines().filter_map(|l| row(l, "view\t").map(|v| (0, v)).or_else(|| row(l, "base_view\t").map(|v| (1, v)))).collect();
    let mut ranges: Vec<[u64; 2]> = Vec::new(); // the views that touch one another
    for (_, [at, size, _]) in &views { match ranges.last_mut() { Some(r) if r[0] + r[1] == *at => r[1] += size, _ => ranges.push([*at, *size]) } }
    unsafe {
        // what the system puts into every process at the same place (the game had it there too: sections of its own, a
        // reserve beside them) is left as it is; anything else in the way means another start
        let met: Vec<String> = std::env::var("PLAY_MET").unwrap_or_default().split(' ').map(String::from).collect();
        let (mut free, mut again) = (Vec::new(), false);
        for r in ranges {
            if VirtualAlloc(r[0], r[1] as usize, 0x2000, 1) == r[0] { free.push(r); continue }
            let name = format!("{:x}", r[0]);
            if !of_the_system(r[0], r[0] + r[1]) && met.iter().filter(|m| **m == name).count() < 3 {
                std::env::set_var("PLAY_MET", met.join(" ") + " " + &name);
                again = true;
                break;
            }
        }
        for r in &free { VirtualFree(r[0], 0, 0x8000); }
        if again { return false }
        let mut mappings = vec![mapping(path)];
        if let Some(name) = text.lines().find_map(|l| l.strip_prefix("base_state\t")) { mappings.push(mapping(std::path::Path::new(path).with_file_name(name).to_str().unwrap())) }
        for (file, [at, size, from]) in views {
            if !free.iter().any(|r| r[0] <= at && at < r[0] + r[1]) { continue }
            if MapViewOfFileEx(mappings[file], 4, (from >> 32) as u32, from as u32, size as usize, at) != at { panic!("{size:x} bytes cannot be mapped at {at:x}") }
            VIEWS.push([at, at + size]);
        }
        VIEWS.sort();
        FACTS = text.lines().filter(|l| !l.starts_with("view\t") && !l.starts_with("base_view\t")).map(|l| l.split('\t').map(String::from).collect()).collect();
    }
    true
}
/// The mapped pieces: from, to. Read-only at first.
static mut VIEWS: Vec<[u64; 2]> = Vec::new();
const PIECE: u64 = 0x10000;
/// Lets these addresses be written; false when none of them had to be allowed. For what the system itself writes to (a file read
/// into the engine's memory): it refuses where a write of this process's own code comes to `fault`.
pub unsafe fn writable(at: u64, size: u64) -> bool {
    let step = if SHARED_TO != 0 { 0x1000 } else { PIECE }; // of a branch's own there are to be few, and there are many branches
    let (mut piece, end, mut any) = (at & !(step - 1), at.saturating_add(size.max(1)), false);
    while piece < end {
        let k = VIEWS.partition_point(|v| v[0] <= piece);
        if k > 0 && piece < VIEWS[k - 1][1] {
            let mut info = [0u64; 6]; // base, allocation, its protection, size, state and protection, type
            let to = (piece + step).min(VIEWS[k - 1][1]);
            let mut page = piece;
            while page < to && VirtualQuery(page, info.as_mut_ptr(), 48) != 0 {
                let next = (info[0] + info[3]).min(to);
                let mut before = 0;
                if (info[4] >> 32) as u32 == 2 { any |= VirtualProtect(page, (next - page) as usize, 8, &mut before) != 0 } // PAGE_READONLY -> PAGE_WRITECOPY
                page = next;
            }
        } else if VIEWS.get(k).map_or(true, |v| v[0] >= end) { break }
        piece += step;
    }
    any
}
unsafe fn mapping(path: &str) -> Handle {
    let file = CreateFileW(wide(&format!("{path}.bin")).as_ptr(), 0x8000_0000, 1, 0, 3, 0x1000_0000, 0); // read, shared for reading, random access
    let mapping = if file == -1 { 0 } else { CreateFileMappingW(file, 0, 0x08, 0, 0, 0) }; // PAGE_WRITECOPY
    if mapping == 0 { panic!("{path}.bin cannot be mapped") }
    mapping
}
unsafe fn of_the_system(mut at: u64, end: u64) -> bool {
    while at < end {
        let mut info = [0u64; 6]; // base, allocation, its protection, size, state and protection, type
        if VirtualQuery(at, info.as_mut_ptr(), 48) == 0 { return false }
        let (state, kind) = (info[4] as u32, info[5] as u32);
        if state != 0x10000 && kind != 0x40000 { return false }
        at = info[0] + info[3];
    }
    true
}
/// The same program once more: where the system puts this process's own memory changes from start to start.
pub fn again() -> i32 {
    let tried: u32 = std::env::var("PLAY_TRIED").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    if tried >= 40 { eprintln!("the engine's addresses are taken in every start"); return 4 }
    let status = std::process::Command::new(std::env::current_exe().unwrap()).args(std::env::args_os().skip(1)).env("PLAY_TRIED", (tried + 1).to_string()).status();
    status.ok().and_then(|s| s.code()).unwrap_or(4)
}

/// Opens a piece of the engine's constants for reading, or closes it.
pub unsafe fn open(at: u64, size: u64, readable: bool) {
    let mut before = 0;
    if VirtualProtect(at, size as usize, if readable { 2 } else { 1 }, &mut before) == 0 { super::stop("the protection of a page") }
}
/// The thread the engine runs on (all of its own threads are fibers of this one): the faults of others are not its business.
static mut OURS: u32 = 0;
unsafe extern "system" fn fault(p: *const [*const u64; 2]) -> i32 {
    if super::live::INSIDE && GetCurrentThreadId() != OURS { return 0 }
    let (record, context) = ((*p)[0], (*p)[1] as *const u8);
    let code = *(record as *const u32);
    if super::words::heard(code, *record.add(5), context as *mut u8) { return -1 }
    if code != 0xC000_0005 && code != 0xC000_001D && code != 0xC000_0094 && code != 0xC000_00FD { return 0 }
    if code == 0xC000_0005 && *record.add(4) == 1 && writable(*record.add(5), 16) { return -1 } // the first write to this piece: go on with it
    let rip = *(context.add(0xf8) as *const u64);
    let (low, high): (u64, u64);
    std::arch::asm!("mov {}, gs:[0x10]", "mov {}, gs:[0x08]", out(reg) low, out(reg) high);
    super::stop(&format!("fault {code:x} at {rip:x}, access {} of {:x}, stack {:x} of {low:x}..{high:x}, the engine's {SP:x}", *record.add(4), *record.add(5), *(context.add(0x98) as *const u64)))
}

pub unsafe fn load(path: &str) {
    AddVectoredExceptionHandler(1, fault);
    let heap = std::fs::read(format!("{path}.heap")).expect("STATE.heap");
    let heap: Vec<u64> = heap.chunks_exact(8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).collect();
    let (mut at, m) = (0, system::machine());
    let mut arenas = Vec::new();
    let mut index = 0;
    for row in std::mem::take(&mut FACTS) {
        let n = |k: usize| hex(&row[k]);
        match row[0].as_str() {
            "base" => BASE = n(1),
            "tls" => { m.blocks = vec![0; 1088]; m.blocks[0] = n(1) }
            "tls_index" => index = n(1) as usize,
            "tls_slot" => { m.slots.insert(n(1) as u32, n(2)); }
            "fls_slot" => { m.fiber_slots.insert(n(1) as u32, n(2)); }
            "thread" => m.thread = n(1) as u32,
            "game_thread" => m.other_threads.push(n(1) as u32),
            "tick" => m.tick = n(1) as u32,
            "filetime" => m.filetime = n(1),
            "system" => { m.names.insert(n(1), row[2].clone()); }
            "unnamed" => { m.names.insert(n(1), format!("?!{}", row[2])); }
            "file" => m.closed_files.push((n(1), n(2), row[3].clone())),
            "overlay" => m.overlay = row[1].clone(),
            "loader_event" => m.loader_event = n(1),
            "loaded" => { m.loaded.insert(n(1)); }
            "allocator" => m.allocator_words = row[1..].iter().map(|w| hex(w)).collect(),
            "arena" => {
                let (blocks, free) = (n(4) as usize, n(5) as usize);
                let mut a = Arena::default();
                for b in heap[at..at + 2 * blocks].chunks_exact(2) { a.sizes.insert(b[0], b[1]); }
                at += 2 * blocks;
                for b in heap[at..at + 3 * free].chunks_exact(3) { a.free.entry((b[1], b[2])).or_default().push(b[0]) }
                at += 3 * free;
                arenas.push(a);
            }
            _ => {}
        }
    }
    let block = m.blocks[0];
    m.blocks[0] = 0;
    m.blocks[index] = block;
    TLS = m.blocks.as_ptr() as u64;
    m.crt = arenas.pop().expect("arena crt");
    m.heap = arenas.pop().expect("arena engine");
    m.heap.room(64 << 30);
    m.crt.room(4 << 30);
    let stack = VirtualAlloc(0, 256 << 20, 0x3000, 4);
    if stack == 0 { super::stop("no memory for the stack: the states of too many matches are open at once") }
    SP = stack + (255 << 20);
    system::install();
}

/// Memory at an address of our own choosing, the same in every start as long as the same is asked for in the same order: what the engine keeps of
/// addresses is then the same too (memo.rs). Where something of this process lies already, the next place is taken.
pub static mut NEXT: u64 = 0x5000_0000_0000;
pub unsafe fn room(size: usize, kind: u32, protect: u32) -> u64 { taken(size, kind, protect, 0x1_0000) }
/// The same for what the engine itself asks Windows for, without a hole behind it: its heaps (0x3077e0, dlmalloc) join a new piece to the one it
/// touches, as Windows gives them out in the game. With holes there are more than ten thousand pieces, and it walks through the whole list twice for
/// every new one.
pub unsafe fn side_by_side(size: usize, kind: u32, protect: u32) -> u64 { taken(size, kind, protect, 0) }
unsafe fn taken(size: usize, kind: u32, protect: u32, hole: u64) -> u64 {
    for _ in 0..64 {
        let at = NEXT;
        NEXT += ((size as u64 + 0xffff) & !0xffff) + hole;
        if VirtualAlloc(at, size, kind | 0x2000, protect) == at { tell([0, at, size as u64, kind as u64, protect as u64]); return at }
    }
    VirtualAlloc(0, size, kind | 0x2000, protect)
}
/// Pages of it that are to be there from now on.
pub unsafe fn there(at: u64, size: usize, kind: u32, protect: u32) -> u64 { if is_shared(at) { return at } let r = VirtualAlloc(at, size, kind, protect); if r != 0 { tell([1, at, size as u64, kind as u64, protect as u64]) } r }
pub unsafe fn free(at: u64) { free_part(at, 0, 0x8000); }
pub unsafe fn free_part(at: u64, size: u64, kind: u32) -> u64 { if is_shared(at) { return given_back(at, size, kind) } let r = VirtualFree(at, size as usize, kind) as u64; if r != 0 { tell([2, at, size, kind as u64, 0]) } r }
/// The engine's memory as it stands becomes one that this process and all its branches (branch.rs) see together, and nobody writes to: a piece
/// that is written to becomes one's own then (`fault`, `writable`), as with a saved match. Else the system counts all of it once more for every
/// branch, 1.3 GB, whether it is ever touched or not. Its size; what cannot be told apart from memory of the system's own stays as it is.
pub unsafe fn share() -> u64 {
    if SHARED_TO != 0 { return 0 }
    let end = NEXT;
    // allocations of ours: where they begin, their pages (address, size, protection; 0: only kept free)
    let mut all: Vec<(u64, Vec<(u64, u64, u32)>)> = Vec::new();
    let mut others = Vec::new();
    for (from, end) in [(0x5000_0000_0000u64, end), (img(0), img(0) + super::boot::IMAGE_SIZE as u64)] {
        let mut at = from;
        while at < end {
            let mut i = [0u64; 6]; // base, allocation, its protection, size, state and protection, type
            if VirtualQuery(at, i.as_mut_ptr(), 48) == 0 { break }
            let (state, protect, next) = (i[4] as u32, (i[4] >> 32) as u32, i[0] + i[3]);
            if state != 0x10000 {
                if i[5] as u32 != 0x20000 || state == 0x1000 && !matches!(protect, 1 | 2 | 4) { others.push(i[1]) }
                if all.last().map_or(true, |a| a.0 != i[1]) { all.push((i[1], Vec::new())) }
                all.last_mut().unwrap().1.push((at, next - at, if state == 0x1000 { protect } else { 0 }));
            }
            at = next;
        }
    }
    all.retain(|a| !others.contains(&a.0));
    all.sort_by_key(|a| a.0);
    // the pieces with something in them, those that touch one another as one: address, size, place in the section
    let mut runs: Vec<[u64; 3]> = Vec::new();
    for (_, pages) in &all { for (at, size, there) in pages { if *there != 0 {
        let (a, b) = (at & !(PIECE - 1), (at + size + PIECE - 1) & !(PIECE - 1));
        match runs.last_mut() { Some(r) if r[0] + r[1] >= a => r[1] = r[1].max(b - r[0]), _ => runs.push([a, b - a, 0]) }
    } } }
    let mut size = 0;
    for r in &mut runs { r[2] = size; size += r[1] }
    if size == 0 { return 0 }
    // a file of its own, that goes with the last of them who has it open and is only written out when memory gets short: the system's own page file is
    // small, and what lies there is counted against everybody's memory. Else (no such file) the page file. PAGE_READWRITE
    let name = std::env::temp_dir().join(format!("shared_{}.tmp", std::process::id()));
    let file = CreateFileW(wide(&name.to_string_lossy()).as_ptr(), 0xc000_0000, 7, 0, 2, 0x0400_0100, 0); // DELETE_ON_CLOSE, TEMPORARY
    let mut section = if file == -1 { 0 } else { CreateFileMappingW(file, 0, 4, (size >> 32) as u32, size as u32, 0) };
    if section == 0 { section = CreateFileMappingW(-1, 0, 4, (size >> 32) as u32, size as u32, 0) }
    let to = if section == 0 { 0 } else { MapViewOfFileEx(section, 2, 0, 0, size as usize, 0) };
    if to == 0 { return 0 } // no memory for it: then each its own
    for (_, pages) in &all { for (at, n, there) in pages { if *there != 0 {
        let r = &runs[runs.partition_point(|r| r[0] <= *at) - 1];
        let mut before = 0;
        if *there == 1 { VirtualProtect(*at, *n as usize, 2, &mut before); }
        std::ptr::copy_nonoverlapping(*at as *const u8, (to + r[2] + at - r[0]) as *mut u8, *n as usize);
    } } }
    UnmapViewOfFile(to);
    for (base, _) in &all { if VirtualFree(*base, 0, 0x8000) == 0 { super::stop("a part of the engine's memory cannot be given back") } }
    for [at, n, place] in &runs {
        let mut before = 0;
        if MapViewOfFileEx(section, 1, (place >> 32) as u32, *place as u32, *n as usize, *at) != *at || VirtualProtect(*at, *n as usize, 2, &mut before) == 0 { super::stop(&format!("{n:x} bytes cannot be shared at {at:x}")) }
        VIEWS.push([*at, at + n]);
    }
    VIEWS.sort();
    // address space that was only kept free is so again, and what nobody was to read
    for (_, pages) in &all { for (at, n, there) in pages { if *there == 1 { let mut before = 0; VirtualProtect(*at, *n as usize, 1, &mut before); } else if *there == 0 {
        let (a, b) = ((at + PIECE - 1) & !(PIECE - 1), at + n);
        if b > a && VirtualAlloc(a, (b - a) as usize, 0x2000, 1) != a { super::stop(&format!("{n:x} bytes cannot be kept at {at:x}")) }
    } } }
    SHARED_TO = end;
    size
}
static mut SHARED_TO: u64 = 0;
unsafe fn is_shared(at: u64) -> bool { SHARED_TO != 0 && at < SHARED_TO && { let k = VIEWS.partition_point(|v| v[0] <= at); k > 0 && at < VIEWS[k - 1][1] } }
/// Such memory given back: its place is never taken again (`NEXT`), so it only stays; a part of it that may come back is empty then.
unsafe fn given_back(at: u64, size: u64, kind: u32) -> u64 { if kind == 0x4000 { std::ptr::write_bytes(at as *mut u8, 0, size as usize) } 1 }
/// While a step of the start is being watched (memo.rs): what was taken (0), brought (1), given back (2), in order; address, size, kind, protection.
pub static mut TOLD: Option<Vec<[u64; 5]>> = None;
unsafe fn tell(what: [u64; 5]) { if let Some(all) = &mut *std::ptr::addr_of_mut!(TOLD) { all.push(what) } }
/// Is all of it free in this process?
pub unsafe fn is_free(at: u64, size: u64) -> bool { let mut i = [0u64; 6]; VirtualQuery(at, i.as_mut_ptr(), 48) != 0 && i[4] as u32 == 0x10000 && i[0] + i[3] >= at + size }
/// Does the same again; false when it does not go.
pub unsafe fn does([what, at, size, kind, protect]: &[u64; 5]) -> bool {
    match what {
        0 => { NEXT = NEXT.max(at + ((size + 0xffff) & !0xffff)); VirtualAlloc(*at, *size as usize, *kind as u32 | 0x2000, *protect as u32) == *at }
        1 => VirtualAlloc(*at, *size as usize, *kind as u32, *protect as u32) != 0,
        _ => VirtualFree(*at, *size as usize, *kind as u32) != 0,
    }
}
pub unsafe fn watch_faults() { OURS = GetCurrentThreadId(); AddVectoredExceptionHandler(1, fault); }

/// 256 bytes from here on can be read.
pub unsafe fn readable(at: u64) -> bool {
    let mut i = [0u64; 6]; // base, allocation, its protection, size, state | protection, kind
    if VirtualQuery(at, i.as_mut_ptr(), 48) == 0 { return false }
    i[4] as u32 == 0x1000 && (i[4] >> 32) & 0x101 == 0 && i[0] + i[3] >= at + 256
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
