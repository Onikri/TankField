//! Where a text may be broken (lines, words, characters): ICU 52's RuleBasedBreakIterator (rbbi.cpp, handleNext), run over the
//! rules the engine's own iterators have in memory. The engine sets a text and asks for the places next to a position; all
//! places are found when the text is set, the answers are looked up among them.
//!
//! The iterator: +0x168 its data (+0 the header). Header: +0 0xb1a0, +0x10 the forward table, +0x30 the characters' categories.
//! Table: +4 the size of a row, +8 flags (1: a look-ahead match ends the search, 2: a turn before the first character), +0x10 the
//! rows: +0 accepting, +2 look-ahead, +8 the next state for every category.
use super::{stop, system::Machine};
use crate::rt::*;

const DONE: i32 = -1;
#[derive(Default)]
pub struct Text { places: Vec<i32>, at: usize }

/// The category of a character: ICU's first kind of trie, 16 bits, blocks of 32.
unsafe fn category(trie: u64, c: u32) -> u32 {
    let index = trie + 16;
    let raw = |offset: u32, unit: u32| r16(index + 2 * ((r16(index + 2 * (offset + (unit >> 5)) as u64) as u32 * 4 + (unit & 31)) as u64)) as u32;
    if c < 0x10000 { return raw(if c & 0xfc00 == 0xd800 { 0x140 } else { 0 }, c) }
    let folded = raw(0, 0xd7c0 + (c >> 10));
    if folded & 0x8000 != 0 && folded & 0x7fff != 0 { raw(folded & 0x7fff, c & 0x3ff) } else { r16(index + 2 * r32(trie + 8) as u64) as u32 }
}
/// The character at a place and the place behind it.
fn character(text: &[u16], at: usize) -> Option<(u32, usize)> {
    let a = *text.get(at)? as u32;
    if a & 0xfc00 == 0xd800 { if let Some(b) = text.get(at + 1).map(|b| *b as u32).filter(|b| b & 0xfc00 == 0xdc00) { return Some(((a - 0xd800 << 10) + (b - 0xdc00) + 0x10000, at + 2)) } }
    Some((a, at + 1))
}
unsafe fn next_place(header: u64, text: &[u16], from: usize) -> usize {
    let (table, trie) = (header + r32(header + 0x10) as u64, header + r32(header + 0x30) as u64);
    let (row_size, flags) = (r32(table + 4) as u64, r32(table + 8));
    let row = |state: u32| table + 0x10 + state as u64 * row_size;
    let (mut state, mut result, mut place) = (1u32, from, from);
    let (mut ahead, mut ahead_at) = (0i16, 0usize);
    let mut c = character(text, from).map(|(c, next)| { place = next; c });
    #[derive(PartialEq)] enum Turn { Start, Run, End }
    let mut turn = if flags & 2 != 0 { Turn::Start } else { Turn::Run };
    loop {
        if c.is_none() {
            if turn == Turn::End { if ahead_at > result { result = ahead_at } break }
            turn = Turn::End;
        }
        let kind = match turn {
            Turn::Start => 2,
            Turn::End => 1,
            Turn::Run => {
                let kind = category(trie, c.unwrap());
                if kind & 0x4000 != 0 { stop(&format!("a text with the character {:x}, whose words are found with a dictionary", c.unwrap())) }
                kind
            }
        };
        state = r16(row(state) + 8 + 2 * kind as u64) as u32;
        let (accepts, looks) = (r16(row(state)) as i16, r16(row(state) + 2) as i16);
        if accepts == -1 && turn != Turn::Start { result = place }
        if looks != 0 {
            if ahead != 0 && accepts == ahead {
                (result, ahead) = (ahead_at, 0);
                if flags & 1 != 0 { return result }
            } else { (ahead_at, ahead) = (place, looks) }
        } else if accepts != 0 { ahead = 0 }
        if state == 0 { break }
        match turn {
            Turn::Run => c = character(text, place).map(|(c, next)| { place = next; c }),
            Turn::Start => turn = Turn::Run,
            Turn::End => {}
        }
    }
    if result == from { character(text, from).map_or(from, |x| x.1) } else { result }
}

unsafe fn text(m: &mut Machine, iterator: u64) -> &mut Text { m.breaks.get_mut(&iterator).unwrap_or_else(|| stop("a text's breaks are asked for before the text is set")) }
pub unsafe fn set_text(m: &mut Machine, iterator: u64, characters: Vec<u16>) -> u64 {
    let header = r64(r64(iterator + 0x168));
    if r32(header) != 0xb1a0 { stop("a break iterator without rules") }
    let mut places = vec![0i32];
    while (*places.last().unwrap() as usize) < characters.len() { places.push(next_place(header, &characters, *places.last().unwrap() as usize) as i32) }
    if super::disk::FILES { println!("breaks {iterator:x} {characters:x?} {places:?}") }
    m.breaks.insert(iterator, Text { places, at: 0 });
    0
}
impl Text {
    fn end(&self) -> i32 { *self.places.last().unwrap() }
    fn go(&mut self, at: usize) -> i32 { self.at = at; self.places[at] }
    fn next(&mut self) -> i32 { if self.at + 1 < self.places.len() { self.go(self.at + 1) } else { DONE } }
    fn previous(&mut self) -> i32 { if self.at > 0 { self.go(self.at - 1) } else { DONE } }
    fn following(&mut self, offset: i32) -> i32 {
        if offset >= self.end() { self.at = self.places.len() - 1; return DONE }
        self.go(self.places.partition_point(|p| *p <= offset))
    }
    fn preceding(&mut self, offset: i32) -> i32 {
        if offset > self.end() { return self.go(self.places.len() - 1) }
        if offset < 0 { return self.go(0) }
        match self.places.partition_point(|p| *p < offset) { 0 => { self.at = 0; DONE } k => self.go(k - 1) }
    }
}
pub unsafe fn first(m: &mut Machine, a: &[u64; 16]) -> u64 { text(m, a[0]).go(0) as u32 as u64 }
pub unsafe fn last(m: &mut Machine, a: &[u64; 16]) -> u64 { let t = text(m, a[0]); t.go(t.places.len() - 1) as u32 as u64 }
pub unsafe fn current(m: &mut Machine, a: &[u64; 16]) -> u64 { let t = text(m, a[0]); t.places[t.at] as u32 as u64 }
pub unsafe fn next(m: &mut Machine, a: &[u64; 16]) -> u64 { text(m, a[0]).next() as u32 as u64 }
pub unsafe fn previous(m: &mut Machine, a: &[u64; 16]) -> u64 { text(m, a[0]).previous() as u32 as u64 }
pub unsafe fn following(m: &mut Machine, a: &[u64; 16]) -> u64 { text(m, a[0]).following(a[1] as i32) as u32 as u64 }
pub unsafe fn preceding(m: &mut Machine, a: &[u64; 16]) -> u64 { text(m, a[0]).preceding(a[1] as i32) as u32 as u64 }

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
