//! Who plays the hero, over the hero. The game's label over a unit (0x872dd0) asks 0x8724b0 whether the unit's player is a person of the match:
//! then it has the player's name, else the unit's. In a room the match file knows one person alone, and by the name of its own ("Local"); the
//! others lead heroes the match takes for the computer's. So while one is in a room, the room says who is a person and what he is called.
//! Only what the interface writes by 0x757c80 changes: a script that asks for a name (0x20bfd70) gets the one of the match, the same on every
//! computer, and the table of the names (0x35c9580) stays as it is.
//!
//! The match's table (Tab) and others have frames of a player's name (CPlayerNameFrame): they write it once and again when the game says that
//! something about a player is new, so it is said when the room's names are.
use super::call;
use crate::rt::{Target as Place, *};
use std::collections::HashMap;

const LABEL: u32 = 0x872dd0; // the label, &unit: writes itself anew when +0x158 has the mark 4
const IS_A_PERSON: u32 = 0x8724b0; // the label, &unit
const WRITES: u32 = 0x757c80; // string, the player, which parts of his name
const NAME: u32 = 0x9debf0; // the player: his name in the table
const NAME_TOO: u32 = 0x9df000; // the same in the other table, the parts with the mark 2 have it from there
const FRAME: u32 = 0x8e1170; // CPlayerNameFrame writes itself: +0x148 has the mark 1, one of the computer's is called so and not by his name
const TAKEN: [u32; 6] = [LABEL, IS_A_PERSON, WRITES, NAME, NAME_TOO, FRAME];
const WHOSE: u32 = 0x8d3770; // the frame: its player
const A_PLAYER_IS_NEW: u32 = 0x6a3860; // who says it (+0x61 a byte of his), &player: the frames of the players (0x8d41e0) write themselves anew
const THERE_ARE_FRAMES: u32 = 0x657980;
const ANEW: u32 = 4;
const LONGEST: usize = 24;

/// The engine's own string, the text elsewhere: length << 2, room << 2 | 2, the place of the text.
struct Nick { player: u8, _text: Box<[u8]>, string: Box<[u64; 2]> }
/// None: not in a room, everything is as the game has it.
static mut NICKS: Option<Vec<Nick>> = None;
static mut ROUND: u32 = 0;
/// The labels and the round of names they were written in.
static mut WRITTEN: Option<HashMap<u64, u32>> = None;
static mut IN_THE_INTERFACE: bool = false;
static mut MADE: [Option<&'static Port>; TAKEN.len()] = [None; TAKEN.len()];

/// What others call themselves goes into a text of the game, where `<` begins a mark.
fn plain(name: &str) -> String { name.chars().filter(|c| !c.is_control() && !"<>".contains(*c)).take(LONGEST).collect::<String>().trim().to_owned() }
pub unsafe fn set(names: Option<Vec<(u8, String)>>) {
    NICKS = names.map(|all| all.into_iter().filter_map(|(player, name)| {
        let text = plain(&name).into_bytes().into_boxed_slice();
        let n = text.len() as u64;
        (n > 0).then(|| Nick { player, string: Box::new([n << 2 | (n << 2 | 2) << 32, text.as_ptr() as u64]), _text: text })
    }).collect());
    ROUND += 1;
    if call(Place::Rva(THERE_ARE_FRAMES), &[]) as u8 != 0 {
        let (who, player) = ([0u64; 13], 0u64); // it goes to every frame, whoever's it is
        call(Place::Rva(A_PLAYER_IS_NEW), &[who.as_ptr() as u64, &player as *const u64 as u64]);
    }
}
unsafe fn nick(player: u8) -> Option<u64> { (*std::ptr::addr_of!(NICKS)).as_ref()?.iter().find(|n| n.player == player).map(|n| n.string.as_ptr() as u64) }

pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = TAKEN.iter().position(|rva| *rva == p.rva)?;
    MADE[k] = Some(p);
    let run = [label, is_a_person, writes, name::<3>, name::<4>, frame][k] as unsafe fn(&[u64]) -> u64;
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn label(args: &[u64]) -> u64 {
    if ROUND != 0 && (*std::ptr::addr_of_mut!(WRITTEN)).get_or_insert_with(HashMap::new).insert(args[0], ROUND) != Some(ROUND) {
        w32(args[0] + 0x158, r32(args[0] + 0x158) | ANEW)
    }
    (MADE[0].unwrap().run)(args)
}
unsafe fn is_a_person(args: &[u64]) -> u64 {
    let said = (MADE[1].unwrap().run)(args);
    if (*std::ptr::addr_of!(NICKS)).is_none() { return said }
    said & !0xff | nick(r8(r64(args[1]) + 0x44)).is_some() as u64
}
unsafe fn writes(args: &[u64]) -> u64 {
    let before = std::mem::replace(&mut IN_THE_INTERFACE, true);
    let r = (MADE[2].unwrap().run)(args);
    IN_THE_INTERFACE = before;
    r
}
unsafe fn name<const K: usize>(args: &[u64]) -> u64 {
    if IN_THE_INTERFACE { if let Some(string) = nick(r8(args[0] + 0x22)) { return string } }
    (MADE[K].unwrap().run)(args)
}
unsafe fn frame(args: &[u64]) -> u64 {
    let (at, player) = (args[0] + 0x148, call(Place::Rva(WHOSE), &[args[0]]));
    if player == 0 || nick(r8(player + 0x22)).is_none() { return (MADE[5].unwrap().run)(args) }
    let mark = r8(at);
    w8(at, mark & !1);
    let r = (MADE[5].unwrap().run)(args);
    w8(at, r8(at) | mark & 1);
    r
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
