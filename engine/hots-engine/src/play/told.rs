//! A text of the game as one reads it in a tooltip: without marks, with its numbers worked out for a player.
//!
//! 0x13fcae0(string, &text, 0) makes a plain text of a marked one. Its class hands every `<d ref=.../>` over by its method 0x13fc840 to the
//! interface's function in 0x3a952b8 (0x71c300), and there the last word is the player whose level and talents count, unless the mark
//! names one itself. The method says 0x10, nobody; a tooltip's frame says whose it is (0x8afbe0, +0x150). Here it is who was asked for.
//!
//! The converter leaves out what a text's `<lang rule="plural" val="">` does with the forms in it; the fuller class of the labels has it
//! (0x1418210). The forms are parted by commas, `|c|` is a comma that stands. Plural: by the number in the mark, or the last one of the
//! text before it. Gender: by the letter in the mark, or the text before it. Declension: by the case's letter in the mark.
use super::call;
use crate::rt::{Target as Place, *};

const PLAIN: u32 = 0x13fcae0; // string, &text, 0
const NUMBER: u32 = 0x13fc840; // the converter, the mark
const WORKED_OUT: u64 = 0x3a952b8; // (string, the converter's word whether it changes, the mark, player)
const GOES_ON: u32 = 0x1401e10; // the converter, &text: puts it behind what there is
const EMPTY: u32 = 0x280b70; // string, room, 1: may grow
const LET_GO: u32 = 0x280220;
const PLURAL: u32 = 0x11534d0; // &language, &text before, &value, string of the forms: the one that is right stays
const GENDER: u32 = 0x1152ca0; // &language, &text, 0: it is the value, 1: the text before, string
const DECLENSION: u32 = 0x1152b00; // &language, &value, string
const PUT: u32 = 0x282620; // string, &text
const LANGUAGE: u64 = 0x37ebbf8;
const NOBODY: u8 = 0x10;
static mut FOR: u8 = NOBODY;

/// The engine's own string: length << 2 | what kind of memory, room << 2 | 1 it may grow | 2 the text lies elsewhere, the text or its place.
#[repr(C, align(16))]
struct Text([u64; 34]);
impl Text {
    unsafe fn new() -> Self { let mut t = Text([0; 34]); call(Place::Rva(EMPTY), &[t.at(), 0x100, 1]); t }
    fn at(&mut self) -> u64 { self.0.as_mut_ptr() as u64 }
    unsafe fn slice(&mut self) -> [u64; 2] { let at = self.at(); [if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 }, (r32(at) >> 2) as u64] }
    unsafe fn let_go(&mut self) { let at = self.at(); if r32(at + 4) & 3 == 3 { call(Place::Rva(LET_GO), &[r64(at + 8), 0]); } }
    unsafe fn told(mut self) -> String {
        let [at, n] = self.slice();
        let told = String::from_utf8_lossy(std::slice::from_raw_parts(at as *const u8, n as usize)).into_owned();
        self.let_go();
        told
    }
}
/// The one of the `forms` a rule of the language takes behind the text told `before`.
unsafe fn form(rule: &str, value: &str, before: &str, forms: &str) -> String {
    let slice = |text: &str| [text.as_ptr() as u64, text.len() as u64];
    let (value_at, before, forms) = (slice(value), slice(before), slice(forms));
    let (value_at, before, mut out) = (value_at.as_ptr() as u64, before.as_ptr() as u64, Text::new());
    call(Place::Rva(PUT), &[out.at(), forms.as_ptr() as u64]);
    match rule {
        "plural" => call(Place::Rva(PLURAL), &[img(LANGUAGE), before, value_at, out.at()]),
        "gender" if value == "#before" => call(Place::Rva(GENDER), &[img(LANGUAGE), before, 1, out.at()]),
        "gender" => call(Place::Rva(GENDER), &[img(LANGUAGE), value_at, 0, out.at()]),
        "declension" => call(Place::Rva(DECLENSION), &[img(LANGUAGE), value_at, out.at()]),
        _ => 0,
    };
    out.told().replace("|c|", ",")
}
/// `<lang rule="..." val="...">forms</lang>` at the start of what is behind "<lang": rule, value, forms, and what comes after.
fn rule(text: &str) -> Option<[&str; 4]> {
    let (mark, tail) = text.split_once('>')?;
    let (forms, after) = tail.split_once("</lang>")?;
    let word = |name: &str| mark.split_once(name).and_then(|(_, tail)| tail.split('"').nth(1)).unwrap_or("");
    Some([word("rule="), word("val="), forms, after])
}
pub unsafe fn plain(text: &str, player: u8) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, [name, value, forms, after])) = rest.split_once("<lang").and_then(|(before, tail)| Some((before, rule(tail)?))) {
        out += &without_rules(before, player);
        let forms = without_rules(forms, player);
        out += &form(name, value, &out, &forms);
        rest = after;
    }
    out + &without_rules(rest, player)
}
/// `<n/>` begins a line, the texts also have it as `<n></n>` and a lone `</n>`; the converter leaves them out like any mark that only looks like something.
unsafe fn without_rules(text: &str, player: u8) -> String {
    text.replace("<n></n>", "<n/>").replace("</n>", "<n/>").split("<n/>").map(|line| unsafe { without_marks(line, player) }).collect::<Vec<_>>().join("\n")
}
unsafe fn without_marks(text: &str, player: u8) -> String {
    if text.is_empty() { return String::new() }
    let (given, mut out) = ([text.as_ptr() as u64, text.len() as u64], Text::new());
    FOR = player;
    call(Place::Rva(PLAIN), &[out.at(), given.as_ptr() as u64, 0]);
    FOR = NOBODY;
    out.told()
}
unsafe fn number(a: &[u64]) -> u64 {
    let (work, mut told) = (r64(img(WORKED_OUT)), Text::new());
    if work != 0 { call(Place::Address(work), &[told.at(), a[0] + 0x70, a[1], FOR as u64]); }
    let slice = told.slice();
    call(Place::Rva(GOES_ON), &[a[0], slice.as_ptr() as u64]);
    told.let_go();
    0
}
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    (p.rva == NUMBER).then(|| &*Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: number })))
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
