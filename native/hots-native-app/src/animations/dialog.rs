//! The system's own window to choose files, on a thread of its own: the client goes on drawing meanwhile.
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

/// OPENFILENAMEW of commdlg.h.
#[repr(C)]
struct OpenFileName {
    size: u32,
    owner: isize,
    instance: isize,
    filter: *const u16,
    custom_filter: *mut u16,
    custom_filter_size: u32,
    filter_index: u32,
    file: *mut u16,
    file_size: u32,
    title_of_file: *mut u16,
    title_of_file_size: u32,
    folder: *const u16,
    title: *const u16,
    flags: u32,
    offsets: [u16; 2],
    ending: *const u16,
    data: isize,
    hook: usize,
    template: *const u16,
    reserved: *mut u8,
    reserved_2: u32,
    flags_2: u32,
}
#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetOpenFileNameW(what: *mut OpenFileName) -> i32;
    fn GetSaveFileNameW(what: *mut OpenFileName) -> i32;
}

const KEEPS_THE_FOLDER: u32 = 0x8;
const MANY: u32 = 0x200;
const IS_THERE: u32 = 0x1000 | 0x800;
const EXPLORER: u32 = 0x8_0000;
const ASKS_BEFORE_IT_WRITES_OVER: u32 = 0x2;

/// `kinds`: what they are called and `*.a;*.b`. Nothing comes when nothing was chosen.
pub fn choose(title: &str, kinds: &str, endings: &str) -> Receiver<Vec<PathBuf>> {
    ask(title, kinds, endings, "", "", IS_THERE | MANY, GetOpenFileNameW)
}
/// Where a new file is to be written: `name` is what it would be called, `ending` what it gets when the user wrote none.
pub fn place_for(title: &str, kinds: &str, ending: &str, name: &str) -> Receiver<Vec<PathBuf>> {
    ask(title, kinds, &format!("*.{ending}"), ending, name, ASKS_BEFORE_IT_WRITES_OVER, GetSaveFileNameW)
}
fn ask(title: &str, kinds: &str, endings: &str, ending: &str, name: &str, flags: u32, window: unsafe extern "system" fn(*mut OpenFileName) -> i32) -> Receiver<Vec<PathBuf>> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (title, filter, ending) = (wide(title), wide(&format!("{kinds}\0{endings}\0")), wide(ending));
    let mut file = wide(name);
    file.resize(32 * 1024, 0);
    let (to, from) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // SAFETY: all of it is plain data for which zero means "none"; the texts and the place for the answer live until the call is over.
        let chosen = unsafe {
            let mut what: OpenFileName = std::mem::zeroed();
            what.size = size_of::<OpenFileName>() as u32;
            (what.filter, what.title) = (filter.as_ptr(), title.as_ptr());
            (what.file, what.file_size) = (file.as_mut_ptr(), file.len() as u32);
            if ending.len() > 1 {
                what.ending = ending.as_ptr();
            }
            what.flags = KEEPS_THE_FOLDER | EXPLORER | flags;
            window(&mut what) != 0
        };
        if chosen {
            // one path, or the folder and the names in it, each with a zero behind
            let words: Vec<PathBuf> = file.split(|c| *c == 0).take_while(|word| !word.is_empty()).map(|word| std::ffi::OsString::from_wide(word).into()).collect();
            let all = match &words[..] {
                [folder, names @ ..] if !names.is_empty() => names.iter().map(|name| folder.join(name)).collect(),
                one => one.to_vec(),
            };
            let _ = to.send(all);
        }
    });
    from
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
