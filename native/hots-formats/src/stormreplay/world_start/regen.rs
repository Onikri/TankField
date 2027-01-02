//! Tail of the second unit walk, 0x999160 -> 0xaac220.
use super::{galaxy_world::SearchView, unit_pool::UnitPool};
use hots_replay_core::catalog_value::{game_speed, parse_fixed};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Gates {
    pub clock: i32,
    pub skip: bool,
    pub inhibits: [i8; 3],
    pub elapsed: Option<i32>,
    pub on_creep: bool,
}

fn step(rate: i32, flat: i32, multiplier: i32, clock: i32) -> i32 {
    let modified =
        ((i64::from(rate.wrapping_add(flat)) * i64::from(multiplier.max(0))) >> 12) as i32;
    ((i64::from(modified) * i64::from(clock)) >> 12) as i32
}

#[derive(Clone, Copy, Default)]
pub(super) struct Rate {
    base: i32,
    creep: i32,
    delay: i32,
}

const CHANNELS: [(&str, &str); 3] = [
    ("Life", "SuppressLifeRegen"),
    ("Shield", "SuppressShieldsRegen"),
    ("Energy", "SuppressEnergyRegen"),
];

fn rates(view: &SearchView, owner: u8, kind: &str) -> Result<[Rate; 3], String> {
    let mut result = [Rate::default(); 3];
    for (slot, (name, _)) in CHANNELS.into_iter().enumerate() {
        let read = |suffix: &str, parse: fn(&str) -> Option<i32>| -> Result<i32, String> {
            let field = format!("{name}Regen{suffix}");
            if let Some(text) = view.unit_override(owner, kind, &field) {
                return parse(text).ok_or_else(|| format!("{kind}.{field}: {text:?}"));
            }
            view.startup
                .unit_catalog
                .lookup(kind, |r| super::scalar(r, &field))
                .map_err(|e| e.to_string())?
                .map(|v| parse(v).ok_or_else(|| format!("{kind}.{field}: {v:?}")))
                .transpose()
                .map(|v| v.unwrap_or(0))
        };
        result[slot] = Rate {
            base: read("Rate", game_speed)?,
            creep: read("RateCreep", game_speed)?,
            delay: read("Delay", parse_fixed)?,
        };
    }
    Ok(result)
}

pub(super) fn tick(
    units: &mut UnitPool,
    view: &SearchView,
    tag: u32,
    gates: Option<Gates>,
) -> Result<(), String> {
    if gates.is_some_and(|g| g.skip) {
        return Ok(());
    }
    let Some(unit) = units.get(tag) else {
        return Ok(());
    };
    if !unit.is_alive() {
        return Ok(());
    }
    let key = (unit.owner, unit.unit_type.clone());
    let config = match units.regen_rates.get(&key) {
        Some(config) => *config,
        None => {
            let config = rates(view, key.0, &key.1)?;
            units.regen_rates.insert(key, config);
            config
        }
    };
    let unit = units.get_mut(tag).expect("unit above");
    let before = unit.current_vitals;
    apply(unit, tag, config, gates)?;
    let after = unit.current_vitals;
    for slot in 0..3 {
        if before[slot] != after[slot] {
            notify(units, tag, slot);
        }
    }
    Ok(())
}

/// 0xaaaa50 submits current, fraction, and (life or shields only)
/// combined health properties to the normal Galaxy event queue.
pub(super) fn notify(units: &mut UnitPool, unit: u32, slot: usize) {
    use hots_replay_core::galaxy_runtime::{ScriptEvent, WorldEvent};
    let properties: &[u32] = match slot {
        0 => &[0, 1, 13, 14],
        1 => &[8, 9, 13, 14],
        2 => &[4, 5],
        _ => unreachable!(),
    };
    units.behavior_events.extend(
        properties
            .iter()
            .map(|&property| WorldEvent::Script(ScriptEvent::UnitProperty { unit, property })),
    );
}

fn apply(
    unit: &mut super::unit_pool::Unit,
    tag: u32,
    config: [Rate; 3],
    gates: Option<Gates>,
) -> Result<u32, String> {
    let mut next = unit.current_vitals;
    let mut events = 0;
    for (slot, (name, suppress)) in CHANNELS.into_iter().enumerate() {
        let Rate { base, creep, delay } = config[slot];
        let flat = unit.vital_regen_flat[slot];
        let max = unit.max_vitals[slot];
        if max == 0 || (base == 0 && flat == 0 && creep == 0) {
            continue;
        }
        // 0xb33e00 tests CEffectCreateHealer flags 5..7. 0x9b9970
        // changes the signed byte at +0x4c + (9 + slot) by 2*enable-1.
        if gates.is_some_and(|g| g.inhibits[slot] > 0)
            || unit
                .buffs
                .values()
                .flatten()
                .any(|b| b.state == 0 && b.flags.get(suppress) == Some(&true))
        {
            continue;
        }
        let rate = if gates.is_some_and(|g| g.on_creep) {
            base.wrapping_add(creep)
        } else {
            base
        };
        let delta = step(
            rate,
            flat,
            unit.vital_regen_multiplier[slot],
            gates.map_or(0x1000, |g| g.clock),
        );
        // 0xa67c00 clears the per-player masks, including 0x3635164.
        // This walk covers the normal replay path with no player override.
        // Negative rates bypass both the deficit check and the delay.
        if delta == 0 || (delta > 0 && next[slot] >= max) || (delta < 0 && next[slot] <= 0) {
            continue;
        }
        if gates.is_none() {
            return Err(format!(
                "0xaac220: {} {tag:#x} needs {name} regeneration gates without a mover",
                unit.unit_type
            ));
        }
        if delta > 0
            && gates
                .and_then(|g| g.elapsed)
                .is_some_and(|time| time < delay)
        {
            continue;
        }
        // Life and shields store damage in the engine, current values here.
        let value = next[slot].max(0).wrapping_add(delta).min(max).max(0);
        if slot == 0 && next[slot] > 0 && value == 0 {
            return Err(format!(
                "0xaac220: {} {tag:#x} lethal decay needs 0xaa90f0",
                unit.unit_type
            ));
        }
        if value != next[slot] {
            next[slot] = value;
            events += 1;
        }
    }
    unit.current_vitals = next;
    Ok(events)
}

#[test]
fn regeneration_clock_and_multiplier_round_separately() {
    assert_eq!(step(768, 0, 4096, 4096), 768);
    assert_eq!(step(3, 0, 2048, 8192), 2);
    assert_eq!(step(100, 5, -1, 4096), 0);
    assert_eq!(step(-3, 0, 2048, 4096), -2);
}

#[test]
fn signed_inhibitors_delay_decay_and_cap() {
    let mut unit = super::unit_pool::Unit::new(
        "example".into(),
        1,
        [0; 2],
        0,
        super::UnitCatalogVitals {
            life_start: Some(8000),
            life_max: Some(8000),
            shields_start: Some(1),
            shields_max: Some(60),
            energy_start: Some(80),
            energy_max: Some(100),
        },
        (0, 0),
    );
    let mut gates = Gates {
        clock: 4096,
        skip: false,
        inhibits: [0, 1, -1],
        elapsed: Some(49),
        on_creep: true,
    };
    let rates = [
        Rate {
            base: -10,
            creep: 0,
            delay: 50,
        },
        Rate {
            base: 20,
            creep: 0,
            delay: 0,
        },
        Rate {
            base: 10,
            creep: 5,
            delay: 50,
        },
    ];
    assert_eq!(apply(&mut unit, 1, rates, Some(gates)), Ok(1));
    assert_eq!(unit.current_vitals, [7990, 1, 80]);
    gates.elapsed = Some(50);
    gates.inhibits[1] = 0;
    assert_eq!(apply(&mut unit, 1, rates, Some(gates)), Ok(3));
    assert_eq!(unit.current_vitals, [7980, 21, 95]);
    assert_eq!(apply(&mut unit, 1, rates, Some(gates)), Ok(3));
    assert_eq!(unit.current_vitals, [7970, 41, 100]);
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
