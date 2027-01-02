//! Unit movement speed, acceleration, and deceleration (`0x99b020` with `0x9971e0`).
//!
//! Mirrors Base98785 (image base `0x7ff6f08f0000`, RVA = Ghidra address − `0x7ff6f08f0000`):
//! - `0x9971e0(&input, unit)`: initializes the `0x3c`-byte motion query input (`kind = 0x13`) and,
//!   when bit `0x6e` of the unit modifier set (`unit + 0x148`, byte `+0x155 & 0x40`) is set, walks
//!   subscribed unit behaviors via `0xa58e90(unit + 0x148, &input)`.
//! - `0xc177d0` -> `0xa99490` case `0x13`: evaluates each active behavior caster slot (`+0xd0[0..17]`)
//!   with active stack count `param_4` into the `0x3c`-byte input struct.
//! - `0x99b020(unit, &input)`: computes effective `max_speed` (`+0x10c`), `acceleration` (`+0x110`),
//!   and `deceleration` (`+0x114`) from:
//!   - unit time scale `0xb17a60(unit + 0x294)` (always `0x1000` = 1.0 in this world: `0x9884a0`
//!     reads the unported global scale `0x1000`, player clock `+0x198` is `0x1000`, and unit
//!     `+0x294` changes only via `0x998af0` from `0xa9a600` for nonzero `Modification.TimeScale`);
//!   - unit type fields `Speed` (`+0x90`), `SpeedBonusCreep` (`+0x98`),
//!     `SpeedMultiplierCreep` (`+0x9c`), `Acceleration` (`+0xa4`), `Deceleration` (`+0xa8`, after
//!     catalog validation `0x9a2af0` which sets `Deceleration = Acceleration` when `<= 0`), or
//!     unit override `+0x108` when `unit + 0x40 & 4 != 0`, and morph type `+0x20` when
//!     `unit + 0x3a & 2 != 0`;
//!   - creep flag `unit + 0x40 & 8` (always 0 in this world because `CBehaviorCreepSource` is
//!     refused when applied);
//!   - global speed clamp `[0x34f04c8]` (`0`) ..= `[0x2f3d448]` (`0xa000` = 40960 = 10.0), static
//!     `.data` constants read only by `0x993150`, `0x9970c0`, and `0x99b020` (no writers in `.text`);
//!   - `16000` (`0x3e80`) caps on `acceleration` and `deceleration`;
//!   - tail notifications `0xadd810`: when `+0x10c` (`max_speed`) changes, notifies property `0x12`;
//!     when `+0x110` (`acceleration`) changes, notifies property `0x10` (firing trigger event `0x32`
//!     if subscribed). `deceleration` (`+0x114`) does not notify `0xadd810`.

#![allow(dead_code)]

use hots_replay_core::catalog_value::{game_acceleration, game_speed};

use super::{scalar, unit_pool::Unit, StartupWorld};

/// Global minimum unit speed (`[0x34f04c8]`, static `.data` constant `0`, read-only in `.text`).
const MIN_UNIT_SPEED: i32 = 0;

/// Global maximum unit speed (`[0x2f3d448]`, static `.data` constant `0xa000` = 10.0 in 20.12 fixed).
const MAX_UNIT_SPEED: i32 = 0xa000;

/// Acceleration and deceleration upper clamp (`0x3e80` = 16000) in `0x99b020`.
const ACCEL_DECEL_CAP: i32 = 16000;

/// Default unit time scale (`0x1000` = 1.0 in 20.12 fixed) from `0xb17a60(unit + 0x294)`.
const UNIT_TIME_SCALE_ONE: i32 = 0x1000;

/// Effective unit motion parameters written to `unit + 0x10c..+0x118` by `0x99b020`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSpeed {
    /// Maximum movement speed (`unit + 0x10c`), 20.12 fixed per game loop.
    pub max_speed: i32,
    /// Acceleration (`unit + 0x110`), 20.12 fixed per game loop^2, clamped to `0..=16000`.
    pub acceleration: i32,
    /// Deceleration (`unit + 0x114`), 20.12 fixed per game loop^2, clamped to `0..=16000`.
    pub deceleration: i32,
}

/// The `0x3c`-byte motion query input initialized by `0x9971e0` and populated by `0xa58e90` ->
/// `0xc177d0` -> `0xa99490` case `0x13`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MotionQueryInput {
    /// `+0x00`: query kind (`0x13` = movement speed).
    query_kind: i32,
    /// `+0x04`: ignore modifications with flag `mod + 0x01 & 8` (`0` in `0x9971e0`).
    ignore_flagged_mods: u8,
    /// `+0x08`: `SModification.MoveSpeedBonus` (`+0x280`), additive per-stack sum.
    move_speed_bonus: i32,
    /// `+0x0c`: `SModification.MoveSpeedMultiplier` (`+0x2a0`), multiplicative product (unported).
    move_speed_multiplier: i32,
    /// `+0x10`: `SModification.UnifiedMoveSpeedFactor` (`+0x2c0`), minimum across active caster slots (ported).
    unified_move_speed_factor_min: i32,
    /// `+0x14`: `SModification.UnifiedMoveSpeedFactor` (`+0x2c0`), maximum across active caster slots (ported).
    unified_move_speed_factor_max: i32,
    /// `+0x18`: `SModification.AdditiveMoveSpeedFactor` (`+0x2e0`), additive sum (unported).
    additive_move_speed_factor: i32,
    /// `+0x1c`: `SModification.AccelerationBonus` (`+0x300`), additive sum (unported).
    acceleration_bonus: i32,
    /// `+0x20`: `SModification.AccelerationMultiplier` (`+0x308`), multiplicative product (unported).
    acceleration_multiplier: i32,
    /// `+0x24`: `SModification.DecelerationBonus` (`+0x328`), additive sum (unported).
    deceleration_bonus: i32,
    /// `+0x28`: `SModification.DecelerationMultiplier` (`+0x330`), multiplicative product (unported).
    deceleration_multiplier: i32,
    /// `+0x2c`: `SModification.MoveSpeedMaximum` (`+0x240`), minimum across active behaviors.
    move_speed_maximum: i32,
    /// `+0x30`: `SModification.MoveSpeedMinimum` (`+0x260`), maximum across active behaviors.
    move_speed_minimum: i32,
    /// `+0x34`: `SModification.TurnRateMultiplier` (`+0x350`), accumulated in `0xa99490`, applied by `0x999a31`.
    turn_rate_multiplier: i32,
    /// `+0x38`: whether `unit + 0x148` bit `0x6e` was set and `0xa58e90` ran.
    has_modifiers: bool,
}

impl Default for MotionQueryInput {
    /// Mirrors `0x9971e0(&input, unit)` field defaults before `0xa58e90`.
    fn default() -> Self {
        Self {
            query_kind: 0x13,
            ignore_flagged_mods: 0,
            move_speed_bonus: 0,
            move_speed_multiplier: 0x1000,
            unified_move_speed_factor_min: 0,
            unified_move_speed_factor_max: 0,
            additive_move_speed_factor: 0,
            acceleration_bonus: 0,
            acceleration_multiplier: 0x1000,
            deceleration_bonus: 0,
            deceleration_multiplier: 0x1000,
            move_speed_maximum: MAX_UNIT_SPEED,
            move_speed_minimum: 0,
            turn_rate_multiplier: 0,
            has_modifiers: false,
        }
    }
}

/// Unported `CBehaviorBuff` `SModification` fields that feed `0xa99490` case `0x13` or `0xb17a60`.
const UNPORTED_SPEED_MOD_FIELDS: &[(&str, &str)] = &[
    (
        "Modification.MoveSpeedMultiplier",
        "0xa99490 MoveSpeedMultiplier (+0x2a0 -> input+0x0c)",
    ),
    (
        "Modification.AdditiveMoveSpeedFactor",
        "0xa99490 AdditiveMoveSpeedFactor (+0x2e0 -> input+0x18)",
    ),
    (
        "Modification.AccelerationBonus",
        "0xa99490 AccelerationBonus (+0x300 -> input+0x1c)",
    ),
    (
        "Modification.AccelerationMultiplier",
        "0xa99490 AccelerationMultiplier (+0x308 -> input+0x20)",
    ),
    (
        "Modification.DecelerationBonus",
        "0xa99490 DecelerationBonus (+0x328 -> input+0x24)",
    ),
    (
        "Modification.DecelerationMultiplier",
        "0xa99490 DecelerationMultiplier (+0x330 -> input+0x28)",
    ),
    (
        "Modification.TimeScale",
        "0xa9a600 / 0x998af0 / 0xb17a60 unit time scale (+0x294)",
    ),
];

/// Checks that an active `CBehaviorBuff` does not author any unported speed/time modifier (`0xa99490`).
fn speed_accumulators<'a>(name: &str, startup: &'a StartupWorld, scalar: &str) -> Result<Vec<&'a str>, String> {
    if startup.script_catalog.contains("behavior", name) != Some(true) {
        return Ok(Vec::new());
    }
    let (_, layers) = startup.script_catalog.record_layers("behavior", name)?;
    for record in &layers {
        // Class defaults (also `<CBehavior default="1">` above the buff class) are skipped as before.
        if record.id.starts_with("__default__:") {
            continue;
        }
        if record.class.as_ref() != "CBehaviorBuff" {
            return Err(format!(
                "behavior {name:?} needs 0xc177d0 / 0xa99490 non-buff behavior speed query"
            ));
        }
        for node in record.nodes.iter() {
            if node.attribute("removed") == Some("1") {
                continue;
            }
            let path = node.path.as_ref();
            for &(prefix, reason) in UNPORTED_SPEED_MOD_FIELDS {
                if path == prefix || path.starts_with(&format!("{prefix}.")) {
                    // Empty accumulator attributes or explicitly empty values carry no modifier.
                    if node.attribute("value") == Some("") {
                        continue;
                    }
                    return Err(format!("CBehaviorBuff {name:?} {path}: needs {reason}"));
                }
            }
        }
    }
    // AccumulatorArray is nested under two scalar structures. Preserve each
    // layer's parent node so indexed removal and replacement work as in XML.
    let path = format!("{scalar}.AccumulatorArray");
    let mut scopes = Vec::new();
    for record in layers {
        let mut parents = std::collections::BTreeSet::new();
        for node in record.nodes.iter() {
            if (node.path.as_ref() == "Modification" || node.path.as_ref() == scalar)
                && node.attribute("removed") == Some("1")
            {
                scopes.clear();
            }
            if node.path.as_ref() == path {
                let parent = node.parent.ok_or("speed accumulator has no parent")?;
                if parents.insert(parent) { scopes.push((record, parent)); }
            }
        }
    }
    super::ScriptCatalog::scoped_array_slots(&scopes, "AccumulatorArray")?.values()
        .map(|slot| {
            let (record, index) = *slot.last().expect("populated speed slot");
            record.nodes[index as usize].attribute("value")
                .ok_or_else(|| format!("{name}: missing {path} link"))
        })
        .filter(|value| !matches!(value, Ok("")))
        .collect()
}

/// Evaluates `0x9971e0(&input, unit)` and `0xa58e90(unit + 0x148, &input)` over live unit buffs.
fn query_motion_input(tag: u32, unit: &Unit, startup: &StartupWorld) -> Result<MotionQueryInput, String> {
    let mut input = MotionQueryInput::default();
    for (name, stacks) in &unit.buffs {
        let mut slot_counts = [0u16; 17];
        let mut slot_factor = [0i32; 17];
        let mut any_enabled = false;
        for stack in stacks.iter().filter(|stack| stack.state == 0) {
            any_enabled = true;
            // `0xc177d0` groups enabled stacks by caster slot `+0xd0[0..17]` (`0xc1adf0` puts
            // BuffFlags bit 9 in slot 0, otherwise caster_player clamped to 16).
            let slot = if stack.buff_flags & (1 << 9) != 0 {
                0
            } else {
                usize::from(stack.caster_player).min(16)
            };
            slot_counts[slot] = slot_counts[slot].saturating_add(1);
            slot_factor[slot] = stack.move_speed_factor;
        }
        if !any_enabled {
            continue;
        }
        let links = speed_accumulators(name, startup, "Modification.UnifiedMoveSpeedFactor")?;
        let bonuses = speed_accumulators(name, startup, "Modification.MoveSpeedBonus")?;
        let raw_bonus = startup.script_catalog.record_layers("behavior", name).ok()
            .and_then(|(_, layers)| super::replay_effects::field(&layers, "Modification.MoveSpeedBonus")).unwrap_or("0");
        let turn = if startup.script_catalog.contains("behavior", name) == Some(true) {
            let (_, layers) = startup.script_catalog.record_layers("behavior", name)?;
            for maximum in [true, false] {
                let field = if maximum { "Modification.MoveSpeedMaximum" } else { "Modification.MoveSpeedMinimum" };
                if let Some(raw) = super::replay_effects::field(&layers, field) {
                    let speed = game_speed(raw).ok_or_else(|| format!("{name}: invalid {field} {raw}"))?;
                    if maximum { input.move_speed_maximum = input.move_speed_maximum.min(speed); }
                    else { input.move_speed_minimum = input.move_speed_minimum.max(speed); }
                    input.has_modifiers = true;
                }
            }
            super::replay_effects::fixed(&layers, "Modification.TurnRateMultiplier", 4096)?
        } else { 4096 };
        let bonus = game_speed(raw_bonus).ok_or_else(|| format!("{name}: invalid speed bonus {raw_bonus}"))?;
        if (!links.is_empty() || !bonuses.is_empty()) && stacks.iter().any(|s| s.state == 0 && s.caster != tag) {
            return Err(format!("0x71beb0: {name} speed AccumulatorArray needs another caster"));
        }
        for slot in 0..17 {
            let count = slot_counts[slot];
            if count == 0 {
                continue;
            }
            // 0xa99490 case 0x13 evaluates the accumulated factor at query
            // time, before multiplying by the number of enabled stacks.
            let factor = super::accumulator::apply_self_tokens(
                &startup.script_catalog, unit, slot_factor[slot], links.iter().copied(),
            ).map_err(|why| format!("0x71beb0: {name} speed AccumulatorArray: {why}"))?;
            let extra = super::accumulator::apply_self_tokens(
                &startup.script_catalog, unit, bonus, bonuses.iter().copied(),
            )?;
            input.move_speed_bonus = input.move_speed_bonus.wrapping_add(extra.wrapping_mul(i32::from(count)));
            if factor != 0 || extra != 0 || turn != 4096 {
                // 0xa99fa7 adds the authored multiplier (default 1) per
                // enabled movement modification, grouped by caster.
                input.turn_rate_multiplier = input.turn_rate_multiplier.wrapping_add(turn.wrapping_mul(i32::from(count)));
                input.has_modifiers = true;
            }
            // `0xa99490` case 0x13 (`param_4 = count << 0xc`):
            // `delta = (*piVar7 * lVar14) >> 0xc`, clamped into min (`+0x10`) and max (`+0x14`).
            let count_fixed = i32::from(count).wrapping_shl(12);
            let delta = ((i64::from(factor) * i64::from(count_fixed)) >> 12) as i32;
            if delta < input.unified_move_speed_factor_min {
                input.unified_move_speed_factor_min = delta;
            }
            if delta > input.unified_move_speed_factor_max {
                input.unified_move_speed_factor_max = delta;
            }
        }
    }
    Ok(input)
}

/// Reads a `CUnit` scalar field from `unit_catalog`, falling back to `default`.
fn unit_scalar<'a>(startup: &'a StartupWorld, unit_type: &str, field: &str, default: &'a str) -> Result<&'a str, String> {
    startup
        .unit_catalog
        .lookup(unit_type, |record| scalar(record, field))
        .map(|opt| opt.unwrap_or(default))
        .map_err(|error| error.to_string())
}

/// Computes `unit`'s effective `{max_speed, acceleration, deceleration}` (`0x99b020` with `0x9971e0`).
///
/// Mirrors Base98785 `0x99b020` (`FUN_7ff6f128b020`), `0x9971e0` (`FUN_7ff6f12871e0`),
/// `0xa58e90` (`FUN_7ff6f1348e90`), `0xa99490` case `0x13`, `0xb17a60`, and `0x9a2af0`.
pub fn unit_speed(tag: u32, unit: &Unit, startup: &StartupWorld) -> Result<UnitSpeed, String> {
    motion_rates(tag, unit, startup).map(|(speed, _)| speed)
}

pub(super) fn motion_rates(tag: u32, unit: &Unit, startup: &StartupWorld) -> Result<(UnitSpeed, i32), String> {
    let input = query_motion_input(tag, unit, startup)?;

    let speed_raw = unit_scalar(startup, &unit.unit_type, "Speed", "0")?;
    let base_speed = game_speed(speed_raw)
        .ok_or_else(|| format!("invalid CUnit.Speed {speed_raw:?} for {:?}", unit.unit_type))?;

    let accel_raw = unit_scalar(startup, &unit.unit_type, "Acceleration", "0")?;
    let base_accel = game_acceleration(accel_raw).ok_or_else(|| {
        format!(
            "invalid CUnit.Acceleration {accel_raw:?} for {:?}",
            unit.unit_type
        )
    })?;

    let decel_raw = unit_scalar(startup, &unit.unit_type, "Deceleration", "0")?;
    let mut base_decel = game_acceleration(decel_raw).ok_or_else(|| {
        format!(
            "invalid CUnit.Deceleration {decel_raw:?} for {:?}",
            unit.unit_type
        )
    })?;
    // `0x9a2af0` (`0x9a2b7a..0x9a2b8c`): catalog validation copies Acceleration into Deceleration
    // whenever `Deceleration <= 0`.
    if base_decel <= 0 {
        base_decel = base_accel;
    }

    // `0xb17a60(unit + 0x294)` is always 0x1000 (1.0) in this world (see `0x9884a0`, `0x998af0`, `0xa9a600`).
    let time_scale = i64::from(UNIT_TIME_SCALE_ONE);
    let mut speed = ((i64::from(base_speed) * time_scale) >> 12) as i32;
    let mut accel = ((i64::from(base_accel) * time_scale) >> 12) as i32;
    let mut decel = ((i64::from(base_decel) * time_scale) >> 12) as i32;

    // `unit + 0x40 & 8` (OnCreep) is always 0 because `CBehaviorCreepSource` is refused.
    let creep_mult: i32 = 0x1000;
    let creep_bonus: i32 = 0;

    speed = ((i64::from(creep_mult) * i64::from(speed)) >> 12) as i32;
    if input.has_modifiers {
        let unified = input
            .unified_move_speed_factor_min
            .wrapping_add(input.unified_move_speed_factor_max)
            .wrapping_add(0x1000)
            .max(0);
        let additive = input.additive_move_speed_factor.wrapping_add(0x1000).max(0);
        let unified_mult =
            ((i64::from(unified) * i64::from(input.move_speed_multiplier)) >> 12) as i32;
        let total_mult = ((i64::from(unified_mult) * i64::from(additive)) >> 12) as i32;
        speed = ((i64::from(speed) * i64::from(total_mult)) >> 12)
            .wrapping_add(i64::from(input.move_speed_bonus)) as i32;
        accel = ((i64::from(accel) * i64::from(input.acceleration_multiplier)) >> 12)
            .wrapping_add(i64::from(input.acceleration_bonus)) as i32;
        decel = ((i64::from(decel) * i64::from(input.deceleration_multiplier)) >> 12)
            .wrapping_add(i64::from(input.deceleration_bonus)) as i32;
    }
    speed = speed.wrapping_add(creep_bonus);
    if input.has_modifiers {
        let min_speed = ((i64::from(input.move_speed_minimum) * time_scale) >> 12) as i32;
        let max_speed = ((i64::from(input.move_speed_maximum) * time_scale) >> 12) as i32;
        if speed < min_speed {
            speed = min_speed;
        } else if speed > max_speed {
            speed = max_speed;
        }
    }

    let max_speed = speed.clamp(MIN_UNIT_SPEED, MAX_UNIT_SPEED);
    let acceleration = accel.clamp(0, ACCEL_DECEL_CAP);
    let deceleration = decel.clamp(0, ACCEL_DECEL_CAP);

    let turn = if input.has_modifiers {
        let cap = hots_replay_core::catalog_value::parse_fixed(
            unit_scalar(startup, &unit.unit_type, "TurningRateMultiplierMaximum", "5")?
        ).filter(|&v| v >= 0).ok_or("invalid turn rate multiplier cap")?;
        input.turn_rate_multiplier.clamp(-cap, cap)
    } else { 4096 };
    Ok((UnitSpeed { max_speed, acceleration, deceleration }, turn))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::{parse_catalog, CatalogNode, CatalogRecord};
    use crate::stormreplay::world_start::{
        resolve_catalog_constants, unit_pool::{BuffStack, Unit, VitalModifications},
        ScriptCatalog, StartupCatalog, UnitCatalogVitals,
    };
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("native dir")
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    fn make_record(class: &str, id: &str, parent: Option<&str>, attrs: &[(&str, &str)]) -> CatalogRecord {
        let mut nodes = vec![CatalogNode {
            path: Arc::from(""),
            parent: None,
            attributes: Arc::from([(Arc::from("id"), Arc::from(id))]),
        }];
        for &(path, value) in attrs {
            nodes.push(CatalogNode {
                path: Arc::from(path),
                parent: Some(0),
                attributes: Arc::from([(Arc::from("value"), Arc::from(value))]),
            });
        }
        CatalogRecord {
            class: Arc::from(class),
            id: Arc::from(id),
            parent: parent.map(Arc::from),
            unit_name: None,
            fields: Arc::from(
                attrs
                    .iter()
                    .map(|&(k, v)| (Arc::from(k), Arc::from(v)))
                    .collect::<Vec<_>>(),
            ),
            actions: Arc::from([]),
            nodes: Arc::from(nodes),
        }
    }

    fn make_buff_stack(caster_player: u8, state: u8, move_speed_factor: i32, buff_flags: u32) -> BuffStack {
        BuffStack {
            behavior_id: 1,
            update_from: 0,
            id: 1,
            caster: 1,
            caster_player,
            duration: 0,
            remaining: 0,
            permanent: false,
            enabled_while_dead: false,
            shares_sight: false,
            move_speed_factor,
            basic_damage_fraction: 0,
            basic_damage_scaled: 0,
            heal_dealt_additive: [0; 3],
            ability_damage_fraction: 0,
            sort_index: 0,
            categories: BTreeMap::new(),
            flags: BTreeMap::new(),
            state,
            buff_flags,
            damage_response: false,
            shield: [0; 2],
            armor_modification: false,
            death_response: false,
            ability_link_disables: Vec::new(),
            ability_link_enables: Vec::new(),
            ability_class_disables: Vec::new(),
            ability_class_enables: Vec::new(),
            vital_modifications: VitalModifications::default(),
            enable_effect: None,
            disable_effect: None,
            cancel_effect: None,
            final_effect: None,
            expire_effect: None,
            periodic: None,
            remove_validators: Vec::new(),
            disable_validators: Vec::new(),
            node_chain: Vec::new(),
            channel: 0,
            node_lives: Vec::new(), context: None,
            node_chain_rooted: false,
        }
    }

    #[test]
    fn computes_base_and_unified_move_speed_factors_like_99b020() {
        let mut startup = StartupWorld::empty_for_test();
        startup.unit_catalog.records.insert(
            Arc::from("Runner"),
            vec![make_record(
                "CUnit",
                "Runner",
                None,
                &[("Speed", "4.8398"), ("Acceleration", "1000")],
            )],
        );
        let mut unit = Unit::new(
            "Runner".to_owned(),
            1,
            [0, 0],
            0,
            UnitCatalogVitals::default(),
            (0, 0),
        );
        assert_eq!(
            unit_speed(1, &unit, &startup).unwrap(),
            UnitSpeed {
                max_speed: 1239,
                acceleration: 16000,
                deceleration: 16000,
            }
        );

        // Two positive UnifiedMoveSpeedFactor buffs take the max (0.3 = 1229), not the sum.
        unit.buffs.insert(
            "Mounted".to_owned(),
            vec![make_buff_stack(1, 0, 1229, 0)],
        );
        unit.buffs.insert(
            "SmallerBoost".to_owned(),
            vec![make_buff_stack(2, 0, 819, 0)],
        );
        assert_eq!(
            unit_speed(1, &unit, &startup).unwrap(),
            UnitSpeed {
                max_speed: 1610,
                acceleration: 16000,
                deceleration: 16000,
            }
        );

        // A negative UnifiedMoveSpeedFactor fills input+0x10 (min) and adds with max (+1229).
        unit.buffs.insert(
            "Slow".to_owned(),
            vec![make_buff_stack(3, 0, -819, 0)],
        );
        // unified = -819 + 1229 + 4096 = 4506; (1239 * 4506) >> 12 = 1363.
        assert_eq!(unit_speed(1, &unit, &startup).unwrap().max_speed, 1363);

        // Disabled stacks (state != 0) are ignored.
        unit.buffs.get_mut("Slow").unwrap()[0].state = 1;
        assert_eq!(unit_speed(1, &unit, &startup).unwrap().max_speed, 1610);

        // Multiple stacks from the same caster slot multiply (`val * count`).
        unit.buffs.get_mut("Mounted").unwrap().push(make_buff_stack(1, 0, 1229, 0));
        // unified = 0 + 2458 + 4096 = 6554; (1239 * 6554) >> 12 = 1982.
        assert_eq!(unit_speed(1, &unit, &startup).unwrap().max_speed, 1982);
    }

    #[test]
    fn fails_closed_on_unported_speed_modifiers_and_accumulators() {
        let buff_acc = make_record(
            "CBehaviorBuff",
            "AccBuff",
            None,
            &[
                ("Modification.UnifiedMoveSpeedFactor", "0.2"),
                ("Modification.UnifiedMoveSpeedFactor.AccumulatorArray", "SomeAcc"),
            ],
        );
        let buff_mult = make_record(
            "CBehaviorBuff",
            "MultBuff",
            None,
            &[("Modification.MoveSpeedMultiplier", "1.5")],
        );
        let mut startup = StartupWorld::empty_for_test();
        startup.script_catalog = ScriptCatalog::new(&[Arc::from([buff_acc, buff_mult])]);
        startup.unit_catalog.records.insert(
            Arc::from("Runner"),
            vec![make_record("CUnit", "Runner", None, &[("Speed", "4.8398"), ("Acceleration", "1000")])],
        );

        let mut unit = Unit::new(
            "Runner".to_owned(),
            1,
            [0, 0],
            0,
            UnitCatalogVitals::default(),
            (0, 0),
        );
        unit.buffs.insert("AccBuff".to_owned(), vec![make_buff_stack(1, 0, 819, 0)]);
        let err = unit_speed(1, &unit, &startup).unwrap_err();
        assert!(err.contains("0x71beb0") && err.contains("AccumulatorArray"), "unexpected err: {err}");

        unit.buffs.clear();
        unit.buffs.insert("MultBuff".to_owned(), vec![make_buff_stack(1, 0, 0, 0)]);
        let err = unit_speed(1, &unit, &startup).unwrap_err();
        assert!(err.contains("0xa99490") && err.contains("MoveSpeedMultiplier"), "unexpected err: {err}");
    }

    #[test]
    fn matches_replay_join_slot_51_loop_68() {
        let root = repo_root();
        let ref_txt = root.join(".codex-local/reports/hero-move-join-u400.txt");
        let w7_raw = root.join(".codex-local/sim-host/w7/raw90.hsim.unitraw.jsonl");
        let navq_raw = root.join(".codex-local/sim-host/navq/p.hsim.unitraw.jsonl");
        let main_assets = root
            .parent()
            .expect("parent dir")
            .join("hots_tank.github.io/.codex-local");
        let core_unit = main_assets.join("reports/startup-assets/core-unitdata.xml");
        let heroes_unit = main_assets.join(
            "diagnostics/heroes-unitdata/files/mods/heroesdata.stormmod/base.stormdata/gamedata/unitdata.xml",
        );
        let chen_data = main_assets.join("reports/startup-assets/chendata.xml");
        let behavior_data = main_assets.join("reports/startup-assets/behaviordata.xml");
        for path in [
            &ref_txt,
            &w7_raw,
            &navq_raw,
            &core_unit,
            &heroes_unit,
            &chen_data,
            &behavior_data,
        ] {
            if !path.is_file() {
                return;
            }
        }

        let text = std::fs::read_to_string(&ref_txt).expect("read hero-move-join-u400.txt");
        let step_68: Vec<i32> = text
            .lines()
            .find(|line| line.starts_with("step 68 "))
            .expect("step 68 line")
            .split_whitespace()
            .skip(1)
            .map(|w| w.parse().unwrap())
            .collect();
        let expected = UnitSpeed {
            max_speed: step_68[10],
            acceleration: step_68[11],
            deceleration: step_68[12],
        };
        assert_eq!(
            expected,
            UnitSpeed {
                max_speed: 1610,
                acceleration: 16000,
                deceleration: 16000,
            }
        );

        let decode_hex = |hex: &str| -> Vec<u8> {
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect()
        };
        let i32_at = |bytes: &[u8], off: usize| -> i32 {
            i32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
        };
        for raw_path in [&w7_raw, &navq_raw] {
            let content = std::fs::read_to_string(raw_path).expect("read unitraw.jsonl");
            let line = content
                .lines()
                .find(|l| {
                    let v: serde_json::Value = serde_json::from_str(l).unwrap();
                    v["loop"] == 68 && v["slot"] == 51
                })
                .expect("loop 68 slot 51 in unitraw");
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            let raw = decode_hex(v["raw"].as_str().unwrap());
            assert_eq!(i32_at(&raw, 0x10c), expected.max_speed);
            assert_eq!(i32_at(&raw, 0x110), expected.acceleration);
            assert_eq!(i32_at(&raw, 0x114), expected.deceleration);
            assert_eq!(i32_at(&raw, 0x108), 0);
            assert_eq!(i32_at(&raw, 0x294), 0x1000);
            assert_eq!(raw[0x3a] & 2, 0);
            assert_eq!(raw[0x40] & 0x0c, 0);
        }

        let layers = [core_unit, heroes_unit, chen_data, behavior_data]
            .into_iter()
            .map(|p| parse_catalog(&hots_game_data::Blob::from_vec(std::fs::read(p).unwrap())).unwrap())
            .collect::<Vec<_>>();
        let layers = resolve_catalog_constants(layers).unwrap();
        let mut startup = StartupWorld::empty_for_test();
        startup.script_catalog = ScriptCatalog::new(&layers);
        startup.unit_catalog = StartupCatalog::new("CUnit", layers);

        let mounted = startup.script_catalog.simple_buff("Mounted").expect("Mounted buff");
        assert!(mounted.unevaluated.is_empty(), "{:?}", mounted.unevaluated);

        let mut unit = Unit::new(
            "HeroChen".to_owned(),
            1,
            [129024, 409600],
            0,
            UnitCatalogVitals::default(),
            (0, 0),
        );
        unit.buffs.insert(
            "Mounted".to_owned(),
            vec![make_buff_stack(1, 0, mounted.move_speed_factor, mounted.buff_flags)],
        );

        assert_eq!(unit_speed(1, &unit, &startup).unwrap(), expected);
    }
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
