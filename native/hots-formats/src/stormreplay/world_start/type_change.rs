//! The Abils section of a morph (Base98785 `0x9b9cb0(unit)`, run by `0xbc45b0` when the section enters its
//! Duration). The engine's order of work (docs/handover/morph-type-change.md; sim-host call log of eternal loop
//! 774: `0x9b9cb0`, `0xb12d10` + `0xb12a30` for the burrow ability, three `0xa57ad0`):
//! 1. `0xa16d70(unit, &new)`: the owner's table of unit types (`player+0xb5f28`, count and game time). The world does
//!    not keep that table, at creation (`0xa16a40`) either; it belongs to CRC word 0x54, which is not computed.
//! 2. `0x133fc60(unit, &new)`: message 0x50004 (tag and type name) to the output sink `[0x38725f8]` (vt+0x180);
//!    nothing of the simulation.
//! 3. `unit+0x39 |= 0x20`: the Abils aspect reads the new type ([`Unit::morph`] bit 0).
//! 4. `0xb76650(unit+0x208, unit, old, new)`: the weapons. Fails closed when either type has a weapon.
//! 5. `0xaa65a0(unit+0x140, old+0x178, new+0x178)`: the `AbilArray` links counted, the new type's up and the old
//!    type's down; `0xaa4610` walks the unit's abilities: below 0 `0xb12d10` (disable count `+0x34` up; from 0 the
//!    ability leaves the set `+0x40` and its vt+0x188 runs), above 0 `0xb12440` (the reverse, vt+0x190).
//! 6. vt+0x150(old, new) of each of the unit's abilities.
//! 7. `0xa40340(unit, old, new)`: the type behaviors ([`replay_effects::Effects::change_type_behaviors`]).
//! 8. `0x760640(&tag)`: as after the filter word refresh `0x99d530`; the world reads filter bits when asked.
//! 9. `0xb4b980(region tracker, &tag)`: the tag leaves the regions' lists and the candidates and joins the
//!    candidates again (`0xb4bad0`); the caller queues it with the moved units, in the pass's order.

use super::replay_effects::Effects;

/// The class handlers this port knows: vt+0x150 (type change) and vt+0x188 (disable) of `CAbilMorph`
/// (vtable 0x26af8a8): `0xb15820` is `ret 0`; `0xb12a30` raises the owner's tech count change `0x98eb30`, then
/// `0xb12ef0(abil, 0)`, `+0x32` up (from 0: vt+0x1a8 = `0xb12af0`, `ret 0`) and `0xb77b90` (the references of the
/// ability's records, none of which the world keeps).
fn ability_class<'a>(effects: &Effects<'a>, link: &str) -> Result<&'a str, String> {
    Ok(effects.view.startup.script_catalog.record_layers("abil", link)?.0)
}

/// The non-empty `WeaponArray` links of `kind`.
pub(super) fn weapons(effects: &Effects<'_>, kind: &str) -> Result<Vec<String>, String> {
    let (_, layers) = effects.view.startup.script_catalog.record_layers("unit", kind)?;
    Ok(super::ScriptCatalog::array_slots(&layers, "WeaponArray")?
        .values()
        .filter_map(|slot| slot.attribute("Link"))
        .filter(|link| !link.is_empty())
        .map(str::to_owned)
        .collect())
}

/// `0x9b9cb0` for unit `tag` changing from `old` to `new` (the regions, step 9, are the caller's).
pub(super) fn abilities_section(effects: &mut Effects<'_>, tag: u32, old: &str, new: &str) -> Result<(), String> {
    let startup = effects.view.startup;
    // 3.
    match effects.units.get_mut(tag).ok_or("0x9b9cb0: the unit is gone")?.morph.as_mut() {
        Some((kind, aspects)) if kind == new => *aspects |= ASPECT_ABILS,
        _ => return Err(format!("0x9b9cb0: unit {tag:#x} is not changing to {new}")),
    }
    // 4.
    for kind in [old, new] {
        if let Some(weapon) = weapons(effects, kind)?.first() {
            return Err(format!("0x9b9cb0: weapon {weapon} of {kind} on a type change (0xb76650) is not ported"));
        }
    }
    // 5. The unit's abilities are those of the type it was made as, in their slot order.
    let unit_abils = startup.unit_type_abilities(old)?;
    let new_abils = startup.unit_type_abilities(new)?;
    let old_abils = startup.unit_type_abilities(old)?;
    if let Some(missing) = new_abils.iter().find(|link| !unit_abils.contains(link)) {
        return Err(format!("0xaa65a0: ability {missing} of {new} is not one of the unit's (0xaa4ea0 at creation)"));
    }
    for link in &unit_abils {
        let count = i32::from(new_abils.contains(link)) - i32::from(old_abils.contains(link));
        if count > 0 {
            return Err(format!("0xaa65a0: enabling ability {link} (0xb12440, vt+0x190) is not ported"));
        }
        if count == 0 {
            continue;
        }
        let class = ability_class(effects, link)?;
        let unit = effects.units.get_mut(tag).expect("checked above");
        let disables = unit.ability_disables.entry(link.clone()).or_insert(0);
        *disables += 1;
        if *disables != 1 {
            continue;
        }
        match class {
            // 0xb12a30: the tech count change, 0xb12ef0(abil, 0) and +0x32 up.
            "CAbilMorph" => {
                let locks = unit.ability_locks.entry(link.clone()).or_insert(0);
                *locks = locks.wrapping_add(1);
                effects.units.tech_event("abil-", link)
            }
            _ => return Err(format!("0xb12d10: vt+0x188 of {class} ({link}) is not ported")),
        }
    }
    // 6.
    for link in &unit_abils {
        let class = ability_class(effects, link)?;
        if class != "CAbilMorph" {
            return Err(format!("0x9b9cb0: vt+0x150 of {class} ({link}) is not ported"));
        }
    }
    // 7.
    effects.change_type_behaviors(tag, Some(old), new)
}

/// Bits of [`super::unit_pool::Unit::morph`]: the aspects that read the new type. Engine `+0x39 & 0x20` (Abils),
/// `+0x39 & 0x40` (Actor), `+0x39 & 0x80` (Collide), `+0x3a & 1` (Facing), `+0x3a & 2` (Mover); Stats is not ported.
const ASPECT_ABILS: u8 = 1;
const ASPECT_ACTOR: u8 = 2;
pub(super) const ASPECT_COLLIDE: u8 = 16;
const ASPECT_FACING: u8 = 4;
const ASPECT_MOVER: u8 = 8;
const ASPECT_STATS: u8 = 32;

/// The Actor, Facing and Mover sections of a morph (`0xbc45b0` jump table at 0xbc4988 for the start of the section's
/// Duration, `0xbc3280`'s switch for its end). Section numbers are `EAbilMorphSection` (1 Actor, 3 Facing, 4 Mover).
///
/// - Start of Actor, `0x9b9f30`: nothing while the unit is not changing type (`+0x18 == +0x20`); else the vital scope
///   ([`vital_scope`]) with the Actor bit set inside, then `0x9b9300`: the actor message (`0x23aa6d0`, presentation)
///   and `+0x39 |= 0x10`, the actor refresh request that `0x9915d0` also sets; the world keeps neither.
/// - Start of Collide, `0x9b9fe0`: nothing while the unit is not changing type; else in the vital scope
///   `0x992e60` (the footprint of the type the Collide aspect reads, `+0x200` overriding) -> `0x9976a0` (leave),
///   `+0x39 |= 0x80`, `+0x3b |= 2` (the crowd's push-out request: refused for a crowd mover, `morph.rs`), unless
///   `+0x3f & 0x40` `+0xa0` = the new type's `BoostedCliffLevel` (record `+0x154`), then `0x991520` -> `0x990d50`
///   (enter the new footprint). From `+0x39 & 0x80` on every reader that picks the type by `+0x39` bit 7 sees the new
///   one: the radius `0x828f80` / `0x9a8520` (record `+0xf0`, `+0xf4` while dead; `Unit::radius` and the grid
///   element, which the spatial pass `0x999550` -> `0x9aa2c0` rebuilds each loop), the Collide flags (record `+0x48`,
///   element bit 28) and the footprint. The port takes the new `Radius` and refuses new types that differ in
///   `Footprint`, `Collide`, `InnerRadius`, `SeparationRadius` or `BoostedCliffLevel`, and a unit with a footprint.
/// - Start of Facing: `0x9ba080` (the scope with the Facing bit), then, unless the ability has `Flags[IgnoreFacing]`
///   (info `+0x140` bit 13), the turn to the new type's `Facing` (`0x997f00` / `0x9966d0`): refused.
/// - End of Facing: `0x9966d0` unless `Flags[IgnoreFacing]`: refused.
/// - Start of Mover: the new type's `Height` (record `+0x14c`) less the old one's, less what `0x9ba0d0` changed the
///   unit's height `+0x6c` by, goes to `0x991650(unit, 2, &change, &section time)`. `0x9ba0d0` is the scope with the
///   Mover bit around `0xb7deb0` (the new type's `Mover`: `0xb87ef0` returns at once for the unit's own mover link,
///   `+0x1d8`) and `0xb898f0` (the move / turn bits `+0x3e` from `0x9b8340`: `FlagArray[Movable]`, the unit's speed
///   `+0x10c`, `Acceleration`, the mover's vt+0xb0; `0x9b8450`: `FlagArray[Turnable]`, `StationaryTurningRate`,
///   `TurningRate`, the mover's vt+0xb8). The port refuses a new type that differs from the old one in any of these
///   fields; with all equal, `0xb87ef0` and `0xb898f0` change nothing and the height change is 0, for which
///   `0x991650` runs `0x99afa0` (the actor's height bit `+0x40 & 0x20`, type `Height` against `+0x6c`, both as they
///   were). Last `0xb8ce40`: only a current order of class 0xc (Move) is touched; the current order is the morph.
/// - End of Mover, `0xbc3140` (once, `order+0x21 |= 4`): the unit leaves the planes of the type link at `order+0xd8`
///   (`0x9b6d90`: count `+0x58 + plane` down) and enters those of the type its Mover aspect reads (`0x9b8030`: up);
///   after each, `0x99cea0` / `0x99cc40` set the plane bits `+0x30 & 0x40` / `& 0x20` from the counts. The port
///   refuses types whose `PlaneArray` differ; with equal planes the counts and bits end as they were.
pub(super) fn aspect_section(effects: &mut Effects<'_>, tag: u32, section: usize, abil: &str, end: bool)
    -> Result<(), String> {
    let catalog = &effects.view.startup.script_catalog;
    let unit = effects.units.get(tag).ok_or("0xbc45b0: the unit is gone")?;
    let old = unit.unit_type.clone();
    let new = unit.morph.as_ref().map(|(kind, _)| kind.clone());
    let differ = |fields: &[&str]| -> Result<Option<String>, String> {
        let Some(new) = &new else { return Ok(None) };
        for field in fields {
            if catalog.get("unit", &old, field)? != catalog.get("unit", new, field)? {
                return Ok(Some((*field).to_owned()));
            }
        }
        Ok(None)
    };
    let ignore_facing = match catalog.get("abil", abil, "Flags[IgnoreFacing]")? {
        "0" => false,
        "1" => true,
        other => return Err(format!("abil {abil} Flags[IgnoreFacing] = {other:?}")),
    };
    match (section, end) {
        (1, false) => vital_scope(effects, tag, ASPECT_ACTOR),
        (2, false) => {
            let Some(new) = new.clone() else { return Ok(()) };
            let mut fields = vec!["Footprint".to_owned(), "InnerRadius".to_owned(), "SeparationRadius".to_owned()];
            for bit in 0..32 {
                let Some(name) = super::catalog_enum_name("EUnitCollide", bit) else { break };
                fields.push(format!("Collide[{name}]"));
            }
            let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
            if let Some(field) = differ(&fields)? {
                return Err(format!("{abil}: Collide section from {old} to {new} with a different {field} (0x9b9fe0) \
                    is not ported"));
            }
            // BoostedCliffLevel (TCliffLevel) has no catalog default: the authored values, inherited, compared.
            let cliff = |kind: &str| effects.view.startup.unit_catalog
                .lookup(kind, |record| super::scalar(record, "BoostedCliffLevel"))
                .map(|value| value.map(str::to_owned)).map_err(|error| error.to_string());
            if cliff(&old)? != cliff(&new)? {
                return Err(format!("{abil}: Collide section from {old} to {new} with a different BoostedCliffLevel \
                    (0x9b9fe0, +0xa0) is not ported"));
            }
            let unit = effects.units.get(tag).ok_or("0x9b9fe0: the unit is gone")?;
            if unit.grid_flags() & 2 != 0 || unit.footprint.is_some() {
                return Err(format!("{abil}: Collide section of a unit with a footprint (0x9976a0 / 0x990d50) is not \
                    ported"));
            }
            let (radius, shape) = effects.view.startup.unit_grid_shape(&new)?;
            if shape != 0 {
                return Err(format!("{abil}: Collide section to {new} with a footprint shape (0x990d50) is not ported"));
            }
            vital_scope(effects, tag, ASPECT_COLLIDE)?;
            effects.units.get_mut(tag).expect("checked above").set_collide_radius(radius);
            Ok(())
        }
        (3, false) => {
            vital_scope(effects, tag, ASPECT_FACING)?;
            if ignore_facing {
                return Ok(());
            }
            Err(format!("{abil}: the turn of the Facing section (0x997f00 / 0x9966d0) is not ported"))
        }
        (3, true) if ignore_facing => Ok(()),
        (3, true) => Err(format!("{abil}: the end of the Facing section (0x9966d0) is not ported")),
        (4, false) => {
            let fields = ["Mover", "FlagArray[Movable]", "FlagArray[Turnable]", "Acceleration", "TurningRate",
                "StationaryTurningRate", "Height"];
            if let Some(field) = differ(&fields)? {
                return Err(format!("{abil}: Mover section from {old} to {new:?} with a different {field} (0xb7deb0, \
                    0xb898f0, 0x991650) is not ported"));
            }
            vital_scope(effects, tag, ASPECT_MOVER)
        }
        (4, true) => match differ(&["PlaneArray[Ground]", "PlaneArray[Air]"])? {
            Some(field) => Err(format!("{abil}: the end of the Mover section from {old} to {new:?} with a different \
                {field} (0xbc3140) is not ported")),
            None => Ok(()),
        },
        (5, false) => {
            let Some(new) = new.clone() else { return Ok(()) };
            // 0x9ba160: set the Stats aspect (vital scope `0x9b4a70`), then `0xaabf10` recomputes the maxima from the
            // new type's LifeMax / ShieldsMax / EnergyMax through the same buff aggregates.
            let vitals = super::super::UnitCatalogVitals::load(&effects.view.startup.unit_catalog, &new)
                .map_err(|error| error.to_string())?;
            vital_scope(effects, tag, ASPECT_STATS)?;
            let unit = effects.units.get_mut(tag).ok_or("0x9ba160: the unit is gone")?;
            unit.vitals = vitals;
            for slot in 0..3 {
                unit.recompute_vital_max(slot);
            }
            Ok(())
        }
        _ => Err(format!("{abil}: morph section {section} is not an aspect section")),
    }
}

/// `0x9b4a70` / `0x9b73b0` around a section of a unit that changes type, with `aspect` set inside.
///
/// `0x9b4a70` keeps each vital's value (`0xaac060`) and maximum (`0xaaa720`) and sends message 0xc to the
/// behaviors (`0xa58ab0`, when `+0x159 & 0x20`); `0x9b73b0` sends message 0xb (`+0x159 & 0x10`) and gives each vital
/// back. A buff (`0xc161d0` -> `0xa990f0` cases 8 and 7) takes the modification of each caster slot with enabled
/// stacks off (`0xa975c0`, slot bit in `+0x7c`) on 0xc and puts it back on 0xb; other behavior classes do nothing
/// with the two messages (base `0xa9af00`: message 4 only; creep source `0xc33d60`: 5 and 0xa). The port refuses a
/// modification whose round trip the world would see: a vital maximum (`0xaaa800` reports, the value clamped) or
/// ability disables (the abilities' vt+0x190 / vt+0x188), and modification flags it has not checked.
/// The maxima read the type through the Stats aspect (`+0x3a & 4`), which no section before Stats sets: each vital
/// gets its kept value (`0xaab8f0` / `0xaab460`: no change, no event; a maximum of 0 gets the start value, clamped
/// to 0). Nothing happens while the unit is not changing type.
fn vital_scope(effects: &mut Effects<'_>, tag: u32, aspect: u8) -> Result<(), String> {
    let unit = effects.units.get_mut(tag).ok_or("0x9b4a70: the unit is gone")?;
    let Some((_, aspects)) = unit.morph.as_mut() else {
        return Ok(());
    };
    *aspects |= aspect;
    for (name, stacks) in &unit.buffs {
        if !unit.applied_buff_slots.contains_key(name) {
            continue;
        }
        for stack in stacks.iter().filter(|stack| stack.state == 0) {
            let mods = &stack.vital_modifications;
            if mods.max_add != [0; 3] || mods.max_fraction != [0; 3] || mods.max_multiplier != [0; 3] {
                return Err(format!("0xa975c0: the vital maximum modification of {name} taken off and put back \
                    around a morph section (0x9b4a70 / 0x9b73b0) is not ported"));
            }
            if let Some(link) = stack.ability_link_disables.first() {
                return Err(format!("0xa975c0: the disable of ability {link} by {name} taken off and put back around \
                    a morph section (0x9b4a70 / 0x9b73b0) is not ported"));
            }
            if let Some((flag, _)) = stack.flags.iter().find(|(_, on)| **on) {
                return Err(format!("0xa975c0: modification flag {flag} of {name} taken off and put back around a \
                    morph section (0x9b4a70 / 0x9b73b0) is not ported"));
            }
        }
    }
    Ok(())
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
