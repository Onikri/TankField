//! What is upon a unit besides its life and mana: behaviors with an end, cooldowns, spent charges. A placement keeps them (`arena`), the laboratory
//! puts any behavior and any effect of the game's data on whom it wants (`Command::Buff`, `Strike`, `Cooldown`, `Charge`).
//!
//! All by the natives the game's own scripts call (natives.galaxy; gamelib.galaxy sets cooldowns by "Abil/NAME" with c_cooldownOperationSet, the time of a
//! behavior with UnitBehaviorSetDurationRemaining, charges with UnitAddChargeUsed). Times are in seconds.
//! Not kept: how much of a shield is used up (the game tells it, UnitBehaviorDamageModifyRemaining, and has nothing to set it with): it is whole again.
use super::*;

const COUNT_IS: u32 = 0x2049df0; // &unit, behavior (UnitBehaviorCount)
const LEFT_IS: u32 = 0x204a450; // &unit, behavior (UnitBehaviorDuration)
const WHOLE_IS: u32 = 0x204a520; // &unit, behavior (UnitBehaviorDurationTotal)
const SET_WHOLE: u32 = 0x204c0e0; // &unit, behavior, seconds (UnitBehaviorSetDuration)
const SET_LEFT: u32 = 0x204c1a0; // &unit, behavior, seconds (UnitBehaviorSetDurationRemaining)
const COOLDOWN_IS: u32 = 0x204f910; // &unit, link (UnitGetCooldown)
const COOLDOWN: u32 = 0x2054140; // &unit, link, seconds, operation (UnitModifyCooldown)
const COOLDOWN_SET: u64 = 5; // c_cooldownOperationSet
const USED_IS: u32 = 0x204f840; // &unit, link (UnitGetChargeUsed)
const USED_ADD: u32 = 0x2049100; // &unit, link, count (UnitAddChargeUsed)
const REGEN_IS: u32 = 0x204f670; // &unit, link (UnitGetChargeRegen)
const REGEN_ADD: u32 = 0x2049050; // &unit, link, seconds (UnitAddChargeRegenRemaining)
const EFFECT: u32 = 0x204dfc0; // &unit, effect, &target, catalog, entry (UnitCreateEffectUnitWithSource)
const EFFECTS: u64 = 29; // c_gameCatalogEffect
const BUFF: u32 = 3; // c_classIdCBehaviorBuff

fn real(x: u32) -> f32 { x as i32 as f32 / 4096.0 }
/// The unit a player acts with, or the unit itself.
unsafe fn doer(by: u8, unit: u32) -> u64 { (if by == 0 { None } else { fighter(by).filter(|tag| there(*tag).is_ok()) }).unwrap_or(unit) as u64 }

/// The unit has this behavior `count` times from now on, by that player's hero (0: by itself); 0 times: it is taken off. `lasts` 0: as long as the data
/// say.
pub(super) unsafe fn buff(unit: u32, name: &str, by: u8, count: i32, lasts: f32) -> Result<(), String> {
    there(unit)?;
    let (own, by) = (unit as u64, doer(by, unit));
    let (c, by) = (&own as *const u64 as u64, &by as *const u64 as u64);
    if native(ENTRY, &[BEHAVIORS, text(name)]) as u8 == 0 { return Err(format!("the game's data has no behavior {name}")) }
    let has = native(COUNT_IS, &[c, text(name)]) as i32;
    // as many as there are already: put on anew, unless only the time is another
    let from = if has > count || has == count && lasts <= 0.0 { if has > 0 { native(BEHAVIOR_REMOVE, &[c, text(name), has as u64]); } 0 } else { has };
    if count <= 0 { return Ok(()) }
    if count > from { native(BEHAVIOR_ADD, &[c, text(name), by, (count - from) as u64]); }
    if native(COUNT_IS, &[c, text(name)]) as i32 <= 0 { return Err(format!("{name} does not stay on this unit: it is protected from it or lacks what it needs")) }
    if lasts > 0.0 {
        if lasts > real(native(WHOLE_IS, &[c, text(name)])) { native(SET_WHOLE, &[c, text(name), fixed(lasts)]); }
        native(SET_LEFT, &[c, text(name), fixed(lasts)]);
    }
    Ok(())
}
/// An effect of the data strikes the unit, as if that player's hero had made it (0: the unit itself).
pub(super) unsafe fn strike(unit: u32, effect: &str, by: u8) -> Result<(), String> {
    there(unit)?;
    if native(ENTRY, &[EFFECTS, text(effect)]) as u8 == 0 { return Err(format!("the game's data has no effect {effect}")) }
    let (own, by) = (unit as u64, doer(by, unit));
    native(EFFECT, &[&by as *const u64 as u64, text(effect), &own as *const u64 as u64, EFFECTS, text(effect)]);
    Ok(())
}
/// So many seconds until the link ("Abil/NAME", as the costs in the data name it) is ready.
pub(super) unsafe fn cooldown(unit: u32, link: &str, left: f32) -> Result<(), String> {
    there(unit)?;
    let own = unit as u64;
    native(COOLDOWN, &[&own as *const u64 as u64, text(link), fixed(left.max(0.0)), COOLDOWN_SET]);
    Ok(())
}
/// So many charges are spent, the next one is there in `left` seconds.
pub(super) unsafe fn charge(unit: u32, link: &str, used: f32, left: f32) -> Result<(), String> {
    there(unit)?;
    let own = unit as u64;
    let c = &own as *const u64 as u64;
    for (is, add, want) in [(USED_IS, USED_ADD, used), (REGEN_IS, REGEN_ADD, left)] {
        let by = want - real(native(is, &[c, text(link)]));
        if by != 0.0 { native(add, &[c, text(link), fixed(by)]); }
    }
    Ok(())
}

/// A behavior upon a unit; `left` and `whole` in seconds, 0: without an end. `by`: whose it is.
struct Upon { name: String, count: i32, left: f32, whole: f32, by: u8 }
unsafe fn buffs(unit: u32) -> Vec<Upon> {
    let (Ok(u), own) = (there(unit), unit as u64) else { return Vec::new() };
    let c = &own as *const u64 as u64;
    let mut all: Vec<Upon> = Vec::new();
    for (name, by, endless) in super::super::facts::buffs_of(u) {
        // several of one name, each by another one: the first is as good as the next, the natives take the name alone
        if name.is_empty() || all.iter().any(|one| one.name == name) { continue }
        let is = |what: u32| native(what, &[c, text(&name)]);
        let (count, left, whole) = (is(COUNT_IS) as i32, real(is(LEFT_IS)), real(is(WHOLE_IS)));
        all.push(Upon { name, count, left: if endless { 0.0 } else { left }, whole: if endless { 0.0 } else { whole }, by });
    }
    all
}
/// For the interface: name, count, left, whole, by whom, a tab between.
pub unsafe fn told(unit: u32) -> Vec<String> { given_back(|| buffs(unit)).iter().map(|b| format!("{}\t{}\t{}\t{}\t{}", b.name, b.count, b.left, b.whole, b.by)).collect() }
/// Of the behaviors from this number on (from 1): name, seconds (empty: no end), the categories of `of` they are in, a tab between. Only those that can be
/// put on a unit; `None` when there are no more.
pub unsafe fn catalog(from: u32, many: u32, of: &[String]) -> Vec<String> {
    const COUNT: u32 = 0x207f5e0; const GET: u32 = 0x207f6c0; // CatalogEntryCount, CatalogEntryGet
    let last = native(COUNT, &[BEHAVIORS]);
    given_back(|| (from.max(1)..=last.min(from.saturating_add(many).saturating_sub(1))).filter_map(|k| {
        let name = string(passing(native(GET, &[BEHAVIORS, k as u64]) as u64) as u32);
        if name.is_empty() || native(CLASS, &[BEHAVIORS, text(&name)]) != BUFF { return None }
        let is_in: Vec<&str> = of.iter().filter(|one| field(BEHAVIORS, &name, &format!("BehaviorCategories[{one}]")) == "1").map(String::as_str).collect();
        Some(format!("{name}\t{}\t{}\t{}", field(BEHAVIORS, &name, "Duration"), field(BEHAVIORS, &name, "InfoIcon"), is_in.join(",")))
    }).collect())
}
/// How many behaviors the data have.
pub unsafe fn many() -> i32 { native(0x207f5e0, &[BEHAVIORS]) as i32 }

/// What a placement says of a hero: only what has an end, the rest comes with the hero, its talents and the map.
pub(super) unsafe fn of(unit: u32) -> Vec<Command> {
    let (Ok(u), own) = (there(unit), unit as u64) else { return Vec::new() };
    let c = &own as *const u64 as u64;
    let (cooldowns, charges) = super::super::facts::links_of(u);
    let mut all = Vec::new();
    for link in cooldowns {
        let left = real(native(COOLDOWN_IS, &[c, text(&link)]));
        if left > 0.0 { all.push(Command::Cooldown { unit: 0, link, left }) }
    }
    for link in charges {
        let is = |what: u32| real(native(what, &[c, text(&link)]));
        let (used, left) = (is(USED_IS), is(REGEN_IS));
        if used > 0.0 { all.push(Command::Charge { unit: 0, link, used, left }) }
    }
    all.extend(buffs(unit).into_iter().filter(|b| b.left > 0.0 && b.count > 0).map(|b| Command::Buff { unit: 0, name: b.name, by: b.by, count: b.count, lasts: b.left }));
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
