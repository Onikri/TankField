//! Why a hit is as large as it is, for the meter of the client (F9): what the one who strikes adds, what the effect itself adds against this target,
//! what armor and the effects upon the target take away, with the names of all of them in the game's data. Only while the meter listens.
//!
//! Sources (image of Base98785). A damage effect makes a record of its own for every target: +0x08 the effect, +0x10 whose it is, +0x40 the launcher,
//! +0x68 the amount, +0x6c the amount before the part of the area. Then, in this order:
//!     0xa873b0  the amount: base + bonus + the modifiers of the effect that hold for this target (0xc1f6c0, its table +0x98, flat), all times
//!               0xa87980 (what the launcher deals more or less, 1 without anything) + the modifiers of its table +0x10 (parts of one)
//!     0xa89d60  the record meets the target: 0xa8a760 what is upon the launcher and changes his blows, 0xa884a0 armor, 0xa85df0 (0xa8a020) the effect's
//!               least and most (+0x60e8, +0x60ec of its data), what is upon the target, shields, life; 0xa8a990 the event of the damage
//! What is upon somebody answers to a blow by vt +0x168 (0xc161d0 for a buff), to an event of kind 8: +0x48 is 0 on the launcher's side and 1 on the
//! target's, +0x58 the amount, +0x5c what a shield has taken of it.
//! Armor: 0xa86820 asks every behavior of the target (vt +0x160, question of kind 1; +0x4c and +0x50 whose blow and of which kind; in 4096ths). Armor does not add
//! up: +0x0c keeps the largest above nothing, +0x10 the largest below it (0xc177d0). Both and the unit's own (0xa861b0) are the armor, between the limits
//! of the game's data. The launcher may make the blow pass by it (+0x54: bit 0 all of it, bit 1 what is above nothing, bit 2 what is below). In hundredths of the blow.
//! What the launcher adds is kept with the effect from its beginning on: +0x54 flat, +0x58 times, +0x10 for every attribute of the target.
use super::facts::{link, name_of};
use crate::rt::{Target as Place, *};
use crate::{call, callp};

const AMOUNT: u32 = 0xa873b0;
const DEALT: u32 = 0xa87980;
const MODIFIERS: u32 = 0xc1f6c0;
const MEETS: u32 = 0xa89d60;
const CHANGED: u32 = 0xa8a760;
const CHANGES: u32 = 0xc161d0;
const ARMOR: u32 = 0xa884a0;
const ARMOR_OF: u32 = 0xa86820;
const ALL: [u32; 8] = [AMOUNT, DEALT, MODIFIERS, MEETS, CHANGED, CHANGES, ARMOR, ARMOR_OF];

/// What made a hit as large as it was. Amounts are life, parts are parts of one, armor is hundredths of the blow.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Why {
    /// The amount the effect gave, with everything of its maker and with its conditions; nothing is known where it is 0.
    pub given: f32,
    /// What the launcher adds to the amount, and what he deals of it, 1 without anything upon him; `dealt` with what holds for such a target only.
    pub flat: f32,
    pub launcher: f32,
    pub dealt: f32,
    /// The effect's own conditions that held for this target: how much they add, as an amount and as a part of one, and their names.
    pub added: f32,
    pub more: f32,
    pub conditions: Vec<(String, f32, bool)>,
    /// What came to the target (less than `given` at the edge of some areas), what the effects upon the launcher made of it, and by how much each.
    pub came: f32,
    pub left: f32,
    pub his: Vec<(String, f32)>,
    /// The armor of this blow as the game took it, the target's own, and the effects whose armor counts: the largest above nothing and the largest below.
    pub armor: f32,
    pub own_armor: f32,
    pub armors: Vec<(String, f32)>,
    /// The launcher passes by armor (the bits of +0x54).
    pub passes: u8,
    /// After armor.
    pub after: f32,
    /// What the least and the most of the effect add or take.
    pub bound: f32,
    /// By how much each effect upon the target changed it, and how much each shield took.
    pub changes: Vec<(String, f32)>,
    pub shields: Vec<(String, f32)>,
    /// What the target's last life was too little for.
    pub over: f32,
    /// What is upon the launcher, where he deals more or less than usual: any of it, also what has nothing to do with damage.
    pub upon: Vec<String>,
}
/// What a unit is: the first of these attributes of the data that it has, from 1 on; 0: none of them.
pub const SORTS: [&str; 9] = ["Heroic", "Summoned", "Structure", "Tower", "Minion", "Merc", "MapBoss", "MapCreature", "Creep"];
static mut KINDS: Option<std::collections::HashMap<u16, u8>> = None;
/// By the unit's tag.
pub unsafe fn sort(tag: u32) -> u8 {
    let Some(unit) = (if tag == 0 { None } else { super::tactics::there(tag).ok() }) else { return 0 };
    let kind = r16((r64(if r8(unit + 0x3a) & 4 != 0 { unit + 0x20 } else { unit + 0x18 }) & !0x1f) + 2);
    let all = (*std::ptr::addr_of_mut!(KINDS)).get_or_insert_with(Default::default);
    if let Some(sort) = all.get(&kind) { return *sort }
    let sort = super::tactics::first_attribute(&text(link(0x2a0, kind as u32)), &SORTS);
    all.insert(kind, sort);
    sort
}
/// The replay has parted from the match while the meter listened: the game's own flag, set where a checksum the replay has differs (0x132cc20).
pub static PARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct Blow { record: u64, unit: u64, at_armor: bool, life: f32, why: Why }
/// The life and the shields of its own a unit has (+0x220 and +0x224 the most of them, +0x22c and +0x230 what is lost).
unsafe fn life(unit: u64) -> f32 { [0u64, 4].map(|k| real(r32(unit + 0x220 + k).wrapping_sub(r32(unit + 0x22c + k))).max(0.0)).iter().sum() }

static mut THEIRS: [Option<&'static Port>; 8] = [None; 8];
/// The amount that was made last: for which record and of which effect.
static mut MADE: Option<(u64, u64, Why)> = None;
/// The blows that are being struck, the innermost last: one may set off another.
static mut BLOWS: Vec<Blow> = Vec::new();

pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = ALL.iter().position(|rva| *rva == p.rva)?;
    THEIRS[k] = Some(p);
    let run = [amount as unsafe fn(&[u64]) -> u64, dealt, modifiers, meets, changed, changes, armor, armor_of][k];
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn theirs(rva: u32, args: &[u64]) -> u64 { (THEIRS[ALL.iter().position(|one| *one == rva).unwrap()].unwrap().run)(args) }
fn real(x: u32) -> f32 { x as i32 as f32 / 4096.0 }
unsafe fn text(link: u64) -> String { String::from_utf8_lossy(name_of(link)).into_owned() }
unsafe fn made() -> &'static mut Option<(u64, u64, Why)> { &mut *std::ptr::addr_of_mut!(MADE) }
unsafe fn blows() -> &'static mut Vec<Blow> { &mut *std::ptr::addr_of_mut!(BLOWS) }
/// The reason of the blow that is being struck at this unit.
pub unsafe fn of(victim: u32) -> Option<Box<Why>> {
    let blow = blows().last().filter(|blow| r32(blow.unit + 0x10) == victim)?;
    let mut why = Box::new(blow.why.clone());
    if life(blow.unit) == 0.0 {
        let sum = |all: &[(String, f32)]| all.iter().map(|one| one.1).sum::<f32>();
        why.over = (why.after + why.bound + sum(&why.changes) - sum(&why.shields) - blow.life).max(0.0);
    }
    Some(why)
}

unsafe fn amount(args: &[u64]) -> u64 {
    if !super::combat::listens() { return theirs(AMOUNT, args) }
    let (flat, launcher) = (real(r32(args[1] + 0x54)), real(r32(args[1] + 0x58)));
    *made() = Some((args[4], r64(args[1]) & !0x1f, Why { flat, launcher, dealt: 1.0, ..Why::default() }));
    let result = theirs(AMOUNT, args);
    if let Some((_, _, why)) = made() { why.given = real(r32(args[0])) }
    result
}
unsafe fn dealt(args: &[u64]) -> u64 {
    let result = theirs(DEALT, args);
    if super::combat::listens() { if let Some((_, _, why)) = made() { why.dealt = real(r32(args[1])) } }
    result
}
/// As the port of 0xc1f6c0 (ported/p1.rs), and remembers what held.
unsafe fn modifiers(args: &[u64]) -> u64 {
    let (subject, sums) = (args[0], args[1]);
    if !super::combat::listens() || made().as_ref().is_none_or(|one| one.0 != subject) { return theirs(MODIFIERS, args) }
    let parts = r8(sums + 0x14) != 0;
    let table = if parts { r64(sums) } else { r64(sums + 8) };
    let before = r32(sums + 0x10);
    let result = theirs(MODIFIERS, args);
    let whole = r32(sums + 0x10).wrapping_sub(before);
    let Some((_, _, why)) = made() else { return result };
    if whole == 0 { return result }
    *(if parts { &mut why.more } else { &mut why.added }) += real(whole);
    // which of them held is asked once more only where there are several: the sum is exact either way
    let count = r32(table + 0x4c);
    let there: Vec<u64> = (0..count).filter(|k| r32(r64(table + 0x58) + (k >> 5) as u64 * 4) >> (k & 31) & 1 == 1)
        .map(|k| r64(r64(table + 0x50) + (k / r32(table)) as u64 * 8) + (k % r32(table)) as u64 * r64(table + 0x18)).collect();
    for item in &there {
        if there.len() > 1 && !holds(subject, *item) { continue }
        let names = [r64(item + 0x1c), r64(item + 0x24)].map(|link| text(link));
        let own = if there.len() == 1 { real(whole) } else { real(r32(item + 0x2c).wrapping_add(if r64(item + 0x24) == 0 { 0 } else { gathered(subject, *item, r8(sums + 0x16) != 0) })) };
        if own == 0.0 { continue }
        why.conditions.push((names.into_iter().filter(|name| !name.is_empty()).collect::<Vec<_>>().join("+"), own, parts));
    }
    result
}
/// What the accumulator of a modifier gives (stacks of a quest, a distance), asked as 0xc1f6c0 asks.
unsafe fn gathered(subject: u64, item: u64, both: bool) -> u32 {
    if call!(u8; 0x5f0fd0, item + 0x24) != 0 { return 0 }
    let f = Frame::exact(0xa8);
    let (holder, answer) = (f.at(-0x88), f.at(-0x78));
    call!(0x9b2d80, holder, subject, 1u8);
    w64(holder + 8, 0);
    call!(0xa85410, answer, holder, item + 0x24);
    let sum = if r32(answer) != 0 { 0 } else { r32(holder + 0xc).wrapping_add(if both { r32(holder + 8) } else { 0 }) };
    call!(0x9b30b0, holder, 0u64);
    call!(0x9b2ea0, holder);
    sum
}
/// Whether the condition of a modifier holds, asked as 0xc1f6c0 asks.
unsafe fn holds(subject: u64, item: u64) -> bool {
    if r64(item + 0x1c) == 0 || call!(u8; 0x5f20d0, item + 0x1c) != 0 { return true }
    let f = Frame::exact(0xa8);
    let probe = f.at(-0x78);
    call!(0xa24540, probe, subject);
    w8(probe + 0x10, r8(probe + 0x10) | 6);
    let answer = call!(0xa256e0, f.at(-0x58), item + 0x1c, probe);
    let rejected = r32(answer) != 0;
    let owned = r64(probe + 8);
    if owned != 0 {
        call!(0x646570, owned);
        call!(0x1a21c20, owned);
    }
    call!(0x9b30b0, probe, 0u64);
    call!(0x9b2ea0, probe);
    !rejected
}

unsafe fn meets(args: &[u64]) -> u64 {
    if !super::combat::listens() { return theirs(MEETS, args) }
    if r8(img(super::FRAME_OBJECT) + 0x79) != 0 { PARTED.store(true, std::sync::atomic::Ordering::Relaxed) }
    let (unit, record) = (args[0], args[1]);
    let known = made().take().filter(|one| one.0 == record && one.1 == r64(r64(record + 8)) & !0x1f).map(|one| one.2);
    let mut why = known.unwrap_or(Why { launcher: 1.0, dealt: 1.0, ..Why::default() });
    why.came = real(r32(record + 0x68));
    why.left = why.came;
    why.after = why.came;
    if ((why.dealt - 1.0).abs() > 0.0005 || why.flat != 0.0) && r8(record + 0x30) >> 6 & 1 != 0 { // who strikes, as 0xa8a760 finds him
        let launcher = call!(0x63f2d0, record + 0x10);
        if launcher != 0 { why.upon = super::facts::buffs_of(launcher).into_iter().map(|one| one.0).collect() }
    }
    blows().push(Blow { record, unit, at_armor: false, life: life(unit), why });
    let result = theirs(MEETS, args);
    blows().pop();
    result
}
unsafe fn changed(args: &[u64]) -> u64 {
    let result = theirs(CHANGED, args);
    if let Some(blow) = blows().last_mut().filter(|blow| blow.record == args[1]) {
        blow.why.left = real(r32(args[1] + 0x68));
        blow.why.after = blow.why.left;
    }
    result
}
/// A buff answers to a blow: what it makes of the amount.
unsafe fn changes(args: &[u64]) -> u64 {
    let event = args[1];
    if !super::combat::listens() || blows().is_empty() || r32(event + 8) != 8 { return theirs(CHANGES, args) }
    let (link_of, before, taken) = (behavior(args[0]), r32(event + 0x58), r32(event + 0x5c));
    let result = theirs(CHANGES, args);
    let Some(blow) = blows().last_mut().filter(|blow| r64(event + 0x40) == blow.record) else { return result };
    let shield = real(r32(event + 0x5c).wrapping_sub(taken));
    let by = real(r32(event + 0x58).wrapping_sub(before)) + shield;
    if shield != 0.0 { blow.why.shields.push((link_of.clone(), shield)) }
    if by != 0.0 { (if r32(event + 0x48) == 0 { &mut blow.why.his } else { &mut blow.why.changes }).push((link_of, by)) }
    result
}
unsafe fn behavior(b: u64) -> String {
    let kind = r64(b + 0x70) & !0x1f;
    if kind == 0 { String::new() } else { text(link(0x70, r16(kind + 2) as u32)) }
}
unsafe fn armor(args: &[u64]) -> u64 {
    if let Some(blow) = blows().last_mut().filter(|blow| blow.record == args[1]) { blow.at_armor = true }
    let result = theirs(ARMOR, args);
    if let Some(blow) = blows().last_mut().filter(|blow| blow.record == args[1]) {
        let after = r32(args[1] + 0x68) as i32;
        let effect = r64(args[1] + 8);
        let data = r64(r64((r64(effect) & !0x1f) + 0x70) + (r8(effect) & 0x1f) as u64 * 8);
        let (least, most) = (r32(data + 0x60e8) as i32, r32(data + 0x60ec) as i32);
        let bound = if after < least { least } else { after.min(most) } - after;
        (blow.at_armor, blow.why.after, blow.why.bound) = (false, real(after as u32), real(bound as u32));
    }
    result
}
unsafe fn armor_of(args: &[u64]) -> u64 {
    let result = theirs(ARMOR_OF, args);
    let (question, unit) = (args[1], args[2]);
    if !super::combat::listens() || blows().last().is_none_or(|blow| blow.unit != unit || !blow.at_armor) { return result }
    let whole = real(r32(args[0]));
    let f = Frame::exact(0x28);
    let own = real(r32(call!(0xa861b0, unit, f.at(0x10), r32(question + 0x4c), r32(question + 0x50))));
    let passes = r8(question + 0x54);
    let all = armors(unit, question);
    let most = all.iter().filter(|one| one.1 > 0.0 && passes & 3 == 0).max_by(|a, b| a.1.total_cmp(&b.1));
    let least = all.iter().filter(|one| one.1 < 0.0 && passes & 5 == 0).min_by(|a, b| a.1.total_cmp(&b.1));
    let each = most.into_iter().chain(least).cloned().collect();
    if let Some(blow) = blows().last_mut() { (blow.why.armor, blow.why.own_armor, blow.why.armors, blow.why.passes) = (whole, own, each, passes) }
    result
}
/// The armor each behavior of the unit gives against such a blow: the question of 0xa86820, put to one after another (0xa58e90), each time anew.
unsafe fn armors(unit: u64, question: u64) -> Vec<(String, f32)> {
    const KIND: u32 = 1;
    let mut all = Vec::new();
    let f = Frame::exact(0xc8);
    let (own, walk) = (f.at(-0x98), f.at(-0x28));
    if r8(unit + 0x148 + (KIND + 0x5b >> 3) as u64) >> (KIND + 0x5b & 7) & 1 == 0 { return all }
    let first = r64(unit + 0x148 + 0x18);
    w64(walk, unit + 0x148);
    w64(walk + 8, if first == 0 { 0 } else { r64(first) & !1 });
    w8(walk + 0x10, 0);
    call!(0xb9c050, walk);
    while r64(walk + 8) != 0 {
        let (node, at) = (r64(walk + 8), r8(walk + 0x10));
        if at < 8 && r8(node + KIND as u64 + 0x69) >> at & 1 != 0 {
            for k in 0..13 { w64(own + 8 * k, 0) }
            w32(own, KIND);
            w32(own + 0x4c, r32(question + 0x4c));
            w32(own + 0x50, r32(question + 0x50));
            w32(own + 0x58, 1);
            w32(own + 0x5c, r32(question + 0x5c));
            w32(own + 0x60, r32(question + 0x60));
            let asked = r64(node + at as u64 * 8 + 8);
            callp!(u64; r64(r64(asked) + 0x160), asked, own, node);
            let armor = (r32(own + 0xc) as i32).wrapping_add(r32(own + 0x10) as i32);
            for (place, room) in [(0x30, 0x40), (0x18, 0x28)] { if r64(own + room) as i64 > 0 { call!(0x280520, r64(own + place)); } }
            if armor != 0 { all.push((behavior(asked), real(armor as u32))) }
        }
        call!(0xb9c140, walk);
    }
    all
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
