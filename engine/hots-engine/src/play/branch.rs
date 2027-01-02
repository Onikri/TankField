//! Many matches out of one that is open, for the trials of the computer's heroes (tools/aitrain/stand.py): `branch OUT<TAB>LINE<TAB>LINE...` makes a
//! second process that is this one as it stands at this loop - Windows shares the memory of both and copies a page when one of them writes to it -
//! and there the lines are done, as if they had come in, up to the last one. This process stands still meanwhile and can be asked for the next one.
//!
//! The engine is one thread here (kernel.rs makes its threads itself), so nothing of it is lost on the way: only the thread that reads the lines and
//! the one that prints stay behind, and what they do the branch does itself. Its events go to OUT.log, its records (combat.rs, facts.rs, the stream)
//! into files of its own that begin with what this one had written. It ends by itself, with 0 when all lines were done; the last
//! line of its log is `LIVE over` then.
use super::*;
use std::io::Write;

const INHERIT_HANDLES: u32 = 2;
const CLONED: i32 = 0x129;
#[repr(C)] struct Made { length: u32, process: isize, thread: isize, ids: [u64; 2], image: [u64; 8] }
#[link(name = "ntdll")] extern "system" { fn RtlCloneUserProcess(flags: u32, of_process: usize, of_thread: usize, debug: usize, made: *mut Made) -> i32; }
#[link(name = "kernel32")] extern "system" {
    fn GetCurrentProcess() -> isize; fn TerminateProcess(p: isize, code: u32) -> i32; fn CloseHandle(h: isize) -> i32; fn GetFileType(h: isize) -> u32;
    fn SetHandleInformation(h: isize, mask: u32, flags: u32) -> i32; fn SetStdHandle(which: u32, h: isize) -> i32; fn SetPriorityClass(p: isize, class: u32) -> i32;
}

/// What a branch still has to say; None: this process is no branch.
static mut SAYS: Option<std::fs::File> = None;
pub unsafe fn is_one() -> bool { (*std::ptr::addr_of!(SAYS)).is_some() }
/// An event of a branch, as a line of its log.
pub unsafe fn says(text: &str) { if let Some(f) = (*std::ptr::addr_of_mut!(SAYS)).as_mut() { let _ = writeln!(f, "{text}"); } }

/// Makes the branch; its process number. In the branch itself it does not come back.
pub unsafe fn make(text: &str, lives: unsafe fn(&str, Vec<&str>)) -> Result<u64, String> {
    // a branch may make branches of its own: their lines stand within one of its lines, with the character 2 for the tabs
    let text = &text.replace('\u{2}', "\t");
    let mut parts = text.split('\t');
    let out = parts.next().filter(|o| !o.trim().is_empty()).ok_or("branch OUT and its lines")?.trim();
    let lines: Vec<&str> = parts.collect();
    // the first time: what the engine has in memory is one thing for all of them
    let (since, size) = (std::time::Instant::now(), super::state::share());
    if size != 0 { println!("LIVE shared {} MB, {:.2} s", size >> 20, since.elapsed().as_secs_f32()) }
    // the files the engine has open go along (they are read by the place, so nobody moves them for another)
    static mut KNOWN: usize = 0;
    let mut empty = 0;
    let mut h = 4;
    while empty < 4096 { if GetFileType(h) == 1 { SetHandleInformation(h, 1, 1); empty = 0; KNOWN = KNOWN.max(h as usize) } else { empty += 1 } h += 4 }
    // nobody is in the middle of a line while the copy is made
    let mut printed = std::io::stdout().lock();
    let _ = printed.flush();
    let mut made = Made { length: size_of::<Made>() as u32, process: 0, thread: 0, ids: [0; 2], image: [0; 8] };
    let r = RtlCloneUserProcess(INHERIT_HANDLES, 0, 0, 0, &mut made);
    if r == CLONED {
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            SetPriorityClass(GetCurrentProcess(), 0x4000);
            super::full_speed();
            let log = std::fs::File::create(format!("{out}.log")).ok()?;
            { use std::os::windows::io::AsRawHandle; SetStdHandle(-11i32 as u32, log.as_raw_handle() as isize); SetStdHandle(-12i32 as u32, log.as_raw_handle() as isize); }
            SAYS = Some(log);
            super::state::watch_faults(); // the list of a copied process may be locked with the first one's key
            drop(printed);
            lives(out, lines);
            let _ = std::io::stdout().flush();
            Some(())
        }));
        TerminateProcess(GetCurrentProcess(), if matches!(done, Ok(Some(()))) { 0 } else { 9 });
        loop {}
    }
    drop(printed);
    if r != 0 { return Err(format!("Windows makes no second process: {:x}", r as u32)) }
    CloseHandle(made.thread);
    CloseHandle(made.process);
    Ok(made.ids[0])
}
/// A file of this match under another name, as far as it has been written; what comes goes behind it.
pub fn goes_on(from: &str, to: &str) -> std::io::Result<std::fs::File> {
    std::fs::copy(from, to)?;
    std::fs::OpenOptions::new().append(true).open(to)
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
