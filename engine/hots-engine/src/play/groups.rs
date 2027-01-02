//! A player's groups of units. The game's scripts fill them (UnitControlGroupAddUnit, ...RemoveUnit, ...Clear: every Viking has one of his own and
//! all are in the fourth; Samuro and his images), and a key or the panel with their portraits selects one. The simulation keeps them beside what is
//! selected, in one table of selections (0x1a4 bytes each, in the order 0xa28760 clears them): the players' selections, ten groups of each player,
//! the users' selections (0xb0), ten groups of each user (0xc0).
//!
//! As with the selection (chosen.rs) the script only tells the interface of the computer the player sits at, and his client reports the change
//! (0x3001d). Who is led from here has no such client, so it goes into his groups at once. The interface has a copy of its own (0x34cd460).
use super::{call, live, screen, tactics, watched};
use crate::rt::{Target as Place, *};

const FOR_THE_INTERFACE: [u32; 3] = [0x75d3c0, 0x75f510, 0x75d7e0]; // group, &tags, how many, &flags, player: into it, out of it; group, &flags, player: empty
const SELECTION_CLEAR: u32 = 0x202e370;
const TAGS_OF: u32 = 0x202ec20; // selection, tags, how many at most
const WAS_OF_A_USER: u32 = 0xa282b0; // &what was selected, user
const WAS: u32 = 0xa283b0; // &what was selected, selection
const TELL_WHAT_IS_NEW: u32 = 0xa27a10; // &what was selected: the scripts and the interface hear of the difference
const SCRIPTS_HEAR: [u32; 2] = [0xa3a9a0, 0xa3b000]; // the game's options; whether one of them is on (0x38, as 0xa282b0 asks for it)
const CAN_BE_SELECTED: u32 = 0x99c240; // unit, by whom, 0
const CAMERA: u32 = 0x6a4b90; // the player's
const PLACE_OF: u32 = 0x2033870; // tags, how many, whose eyes (a bit a player), &place, &how far round, what counts as together, ..., who counts, 0
const ROUND: [u64; 2] = [0x33a42ec, 0x33a752c];
const COUNTS: u64 = 0x6e0700;
const SWITCH: u32 = 0xa07030; // player, which: whether it is on for him
const PANEL: u64 = 0x1b; // c_syncFrameTypeControlGroupPanel, by which the panel goes and comes (0x8ab9e0)
const SHOWN: [u64; 2] = [0x34cd460, 0x34cc200]; // the interface's groups, and as it last reported them
const ONE: u64 = 0x1a4;
const GROUPS: u64 = 10;

/// An order of this name selects: `index` below ten a group, else its units. It goes among the orders, so that the journal and the rooms carry it
/// as they carry those; the first unit says whose selection it is.
pub const CHOOSE: &str = "TankFieldChoose";
/// `index` for the order's units themselves.
pub const THESE: u8 = 0xff;

/// A group that answers to its key now: who is in it, and where the game puts the camera at the second press.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group { pub number: u8, pub units: Vec<u32>, pub at: Option<[f32; 2]> }

static mut MADE: [Option<&'static Port>; 3] = [None; 3];

pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = FOR_THE_INTERFACE.iter().position(|rva| *rva == p.rva)?;
    MADE[k] = Some(p);
    let run = [told::<0>, told::<1>, told::<2>][k] as unsafe fn(&[u64]) -> u64;
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn told<const K: usize>(args: &[u64]) -> u64 {
    let (group, player) = (args[0] as u8, args[if K == 2 { 2 } else { 4 }] as u8);
    if (1..=15).contains(&player) && (group as u64) < GROUPS && !live::is_heard(player) {
        let row = row(player, group);
        if K == 2 { call(Place::Rva(SELECTION_CLEAR), &[row]); }
        else { for k in 0..args[2] as u32 as u64 { tactics::into_a_selection(row, player, r32(args[1] + 4 * k), K == 0) } }
    }
    (MADE[K].unwrap().run)(args)
}

unsafe fn row(player: u8, group: u8) -> u64 {
    let first = tactics::plays(player).map_or(0x10 + player as u64 * GROUPS, |user| 0xc0 + user as u64 * GROUPS);
    tactics::selections() + ONE * (first + group as u64)
}
/// Who of the group can be led now: the game leaves out the others too (0x75ecf0).
unsafe fn ready(player: u8, group: u8) -> Vec<u32> {
    let mut tags = [0u32; 0x20];
    let n = call(Place::Rva(TAGS_OF), &[row(player, group), tags.as_mut_ptr() as u64, 0x20]) as u8 as usize;
    tags[..n.min(0x20)].iter().copied().filter(|tag| can_be_led(player, *tag)).collect()
}
unsafe fn can_be_led(player: u8, tag: u32) -> bool {
    tactics::there(tag).is_ok_and(|u| r8(u + 0x44) == player && call(Place::Rva(CAN_BE_SELECTED), &[u, player as u64, 0]) as u8 != 0)
}
/// The groups that answer to their keys: those with somebody in them, for a player who has the panel. For the others the keys do what else they do.
pub unsafe fn there_are(player: u8) -> Vec<Group> {
    if !(1..=15).contains(&player) || call(Place::Rva(SWITCH), &[player as u64, PANEL]) as u8 == 0 { return Vec::new() }
    (0..GROUPS as u8).map(|number| (number, ready(player, number))).filter(|(_, units)| !units.is_empty())
        .map(|(number, units)| Group { number, at: place(player, &units), units }).collect()
}
/// Where the camera goes for these units (0x6e0730): of those that stand apart the ones that weigh most, seen from where it is.
unsafe fn place(player: u8, units: &[u32]) -> Option<[f32; 2]> {
    if r64(img(screen::INTERFACE)) == 0 { return None }
    let camera = call(Place::Rva(CAMERA), &[]);
    let data = r64(camera + 0x18) & !0x1f;
    if data == 0 { return None }
    let part = |a: u32, b: u32| { let (x, y) = (a ^ b, a.wrapping_sub(a ^ b)); let mixed = (x ^ y) & 0x5555_5555; (mixed ^ y, mixed ^ x) }; // as the camera keeps it
    let (x, y) = part(r32(camera + 0x338), r32(camera + 0x33c));
    let (mut at, mut round, how) = ([x, y, !r32(camera + 0x340)], 0u32, 0u32);
    let found = call(Place::Rva(PLACE_OF), &[units.as_ptr() as u64, units.len() as u64, 1 << player, at.as_mut_ptr() as u64, &mut round as *mut u32 as u64,
        img(ROUND[0]), img(ROUND[1]), data + 0x47c, &how as *const u32 as u64, img(COUNTS), 0]) as u8 != 0;
    let [x, y, _] = at.map(f32::from_bits);
    (found && x.is_finite() && y.is_finite()).then_some([x, y])
}

pub unsafe fn choose(units: &[u32], index: u8) -> Result<(), String> {
    let first = tactics::there(*units.first().ok_or("nobody is to be selected")?)?;
    let player = r8(first + 0x44);
    let new = if (index as u64) < GROUPS { ready(player, index) } else { units.iter().copied().filter(|tag| can_be_led(player, *tag)).collect() };
    if new.is_empty() { return Ok(()) } // the game does nothing then either
    let selected = tactics::selection(player);
    #[repr(C, align(16))]
    struct Was([u8; 0x120]);
    let mut was = Was([0; 0x120]);
    let w = was.0.as_mut_ptr() as u64;
    match tactics::plays(player) {
        Some(user) => { call(Place::Rva(WAS_OF_A_USER), &[w, user as u64]); }
        None => {
            call(Place::Rva(WAS), &[w, selected]);
            // the scripts hear of a person's selection; who is led from here is one without a user
            let hear = call(Place::Rva(SCRIPTS_HEAR[1]), &[call(Place::Rva(SCRIPTS_HEAR[0]), &[]), 0x38]) as u8 != 0;
            (w8(w + 0x110, player), w8(w + 0x111, 0x10), w8(w + 0x112, if hear { player } else { 0x10 }));
        }
    }
    call(Place::Rva(SELECTION_CLEAR), &[selected]);
    for tag in new { tactics::into_a_selection(selected, player, tag, true) }
    call(Place::Rva(TELL_WHAT_IS_NEW), &[w]);
    Ok(())
}

/// The panel shows the groups of who is led; in a replay that is only watched the interface looks them up itself (0x6a53e0).
pub unsafe fn before_a_picture() {
    let player = watched::WANTED;
    if r64(img(screen::INTERFACE)) == 0 || !(1..=15).contains(&player) || live::is_heard(player) { return }
    let (from, all) = (row(player, 0), (ONE * GROUPS) as usize);
    if std::slice::from_raw_parts(from as *const u8, all) == std::slice::from_raw_parts(img(SHOWN[0]) as *const u8, all) { return }
    for to in SHOWN { std::ptr::copy_nonoverlapping(from as *const u8, img(to) as *mut u8, all) }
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
