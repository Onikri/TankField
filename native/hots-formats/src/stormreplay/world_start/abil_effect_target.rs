//! `SCmdEvent` with a targetless instant ability or a point-targeted ability (`docs/handover/abil-effect-target.md`).
//!
//! Engine path (98785, RVAs): `0xb603c0` -> `0x97a6a0` -> class handler -> `0xa547d0` (`cmd.flags & 0x18 == 0`) ->
//! `0xa532f0` (ability resolve) -> ability `vt+0xd0` = `0xba6820` (`CAbilEffectTarget`, vtable `0x26af6a0`, class id 9)
//! -> for command 0 with `cmd+9 == 0`: `CAbilEffect vt+0xd0` = `0xba6330` -> `CAbil vt+0xd0` = `0xb131c0`, then the
//! target / cost check `0xba6bb0` (`0xaae400`, `0xbaf710`). Issue: `vt+0xf8` = `0xba8da0` -> `0xba8af0` ->
//! `vt+0x1d8` = `0xba3890` -> `0xba3670` (order of 0xe0 bytes, vtable `0x26ea340`; init `vt+0x130` = `0xba9e10`:
//! `+0x88` / `+0x8c` from ability data `+0x1b0` / `+0x1b8`) -> `0xb8a850`. Per tick the order runs `vt+0xf8` =
//! `0xba8290` -> `0xbab650` (placeholder from data `+0x1a8`) -> `0xbac170` (range test `0xbad020`; out of range:
//! approach through `0xb7ff30(unit, target, range, range, max(0x1c7, data+0x1b8), flags)`).
//!
//! The order itself lives in `unit_motion/cast.rs`; this module resolves the command and reads the catalog values.

use super::unit_pool::UnitPool;
use super::StartupWorld;
use std::collections::BTreeSet;

/// The class whose commands this module accepts (`vt+0x68` of vtable `0x26af6a0`).
pub(super) const CLASS: &str = "CAbilEffectTarget";

/// A resolved `CAbilEffectTarget` command: caster, ability id, command index and target point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EffectTargetCommand {
    pub caster: u32,
    pub ability: String,
    pub index: u8,
    pub target: Option<(i32, i32)>,
    /// The command's flags (`m_cmdFlags`, the order's `+0x3c` before the engine's own bits).
    pub flags: u32,
}

/// The ability id of an `SCmdEvent` payload, when it names one.
pub(super) fn command_ability(startup: &StartupWorld, payload: &serde_json::Value) -> Option<String> {
    let link = payload["m_abil"]["m_abilLink"].as_u64()?;
    startup.script_catalog.link_order.as_ref()?.known_link("Abil", link as u32).map(|id| id.to_string())
}

/// Resolve an `SCmdEvent` that names a `CAbilEffectTarget` ability (`0xa532f0` up to the ability's `vt+0xd0`).
/// `Ok(None)`: the command names another ability class.
pub(super) fn resolve(
    startup: &StartupWorld,
    units: &UnitPool,
    selection: &BTreeSet<u32>,
    player: u8,
    payload: &serde_json::Value,
) -> Result<Option<EffectTargetCommand>, String> {
    let Some(ability) = command_ability(startup, payload) else { return Ok(None) };
    let instant = match startup.script_catalog.record_class("abil", &ability)? {
        CLASS => false,
        "CAbilEffectInstant" => true,
        _ => return Ok(None),
    };
    let flags = payload["m_cmdFlags"].as_u64().ok_or("SCmdEvent has no flags")?;
    // 0xa547d0: flags & 0x18 == 0 selects the ability path 0xa532f0. 0xa532f0 checks flags & 0x900 (0x1317800),
    // flags & 0x20118 == 0x100 and bit 1 (queue length 0x20); 0xba8af0 reads bits 6 / 7, the order init 0xba9e10
    // bit 1. Bits 20 and 25 are read by none of 0xa547d0, 0xa532f0, 0xba6820, 0xba6330, 0xb131c0, 0xba6bb0,
    // 0xba8da0, 0xba8af0, 0xba3670, 0xba9e10, 0xb8a850, 0xba8290, 0xbac170 or their direct callees two calls deep
    // (no `0x100000` / `0x2000000` mask, shift or bit test of the command's flags), so they are let through.
    if flags & 0x18 != 0 || flags & !(0x0210_0100 | if instant { 1 << 19 } else { 0 }) != 0 {
        return Err(format!("{ability}: SCmdEvent flags {flags:#x} outside the traced 0xa532f0 path ({payload})"));
    }
    if !payload["m_otherUnit"].is_null() || !payload["m_unitGroup"].is_null() || !payload["m_vector"].is_null() {
        return Err(format!("{ability}: SCmdEvent with other unit, group or vector (0xbf5fe0 / 0xa532f0)"));
    }
    if !payload["m_abil"]["m_abilCmdData"].is_null() {
        return Err(format!("{ability}: SCmdEvent with command data (cmd+9) needs 0xba6820's data branch"));
    }
    let index = payload["m_abil"]["m_abilCmdIndex"].as_u64().ok_or("SCmdEvent has no command index")? as u8;
    // 0xba6820 / 0xba8da0: command indices 2 and 3 are the placement-cancel branch; 0xba6330 refuses index > 1.
    if index != 0 {
        return Err(format!("{ability}: command index {index} (0xba6330 / 0xba6150)"));
    }
    let target = if instant {
        if payload["m_data"].get("None").is_none() {
            return Err(format!("{ability}: instant command with a target"));
        }
        None
    } else {
        let point = &payload["m_data"]["TargetPoint"];
        Some((
            point["x"].as_i64().ok_or("target point x")? as i32,
            point["y"].as_i64().ok_or("target point y")? as i32,
        ))
    };
    // 0xbf5fe0: the selection of the player; several casters need the group handler.
    let [caster] = selection.iter().copied().collect::<Vec<_>>()[..] else {
        return Err(format!("{ability}: SCmdEvent for {} selected units (0xa930c0 group path)", selection.len()));
    };
    let unit = units.get(caster).ok_or("selected unit is gone")?;
    if unit.owner != player {
        return Err(format!("{ability}: caster of another player needs the control table 0xa27800"));
    }
    // 0xa532f0: 0x1395ad0 finds the ability instance on the unit; without it the command fails.
    if !startup.unit_type_has_ability(&unit.unit_type, &ability)? {
        return Err(format!("{ability}: {} has no such ability (0x1395ad0 fails)", unit.unit_type));
    }
    Ok(Some(EffectTargetCommand { caster, ability, index, target, flags: flags as u32 }))
}

/// `0xba6bb0`: the cost check `0xaae400` and the target check `0xbaf710` (placement of the placeholder) are not
/// ported; the replay shows the command executing. A command for an ability whose cost cooldown still runs on the
/// unit is refused by the world before this (`Effects::ability_cooldown_running`). Refuses anything else.
pub(super) fn unported_target_and_cost_check(command: &EffectTargetCommand) -> Result<(), String> {
    unported_order_check(&command.ability, command.index)
}

/// The same check (`vt+0xd0` = `0xba6820`) for a running order: `0xbaf3c0` -> order `vt+0x148` = `0xbafec0` asks
/// the order's ability (`+0x28`) with the order's target at each stage of `ValidatedArray`, ported to the same extent
/// (the replay shows the order going on).
pub(super) fn unported_order_check(ability: &str, index: u8) -> Result<(), String> {
    if index != 0 {
        return Err(format!("{ability}: 0xba6bb0 for command {index}"));
    }
    Ok(())
}

/// EAbilEffectFlag bits (catalog entry `+0x178 + bit / 8`, bit `bit % 8`) the cast order reads.
pub(super) mod flag {
    pub const ABORT_ON_ALLIANCE_CHANGE: u32 = 0;
    pub const ALLOW_MOVEMENT: u32 = 1;
    pub const ALLOW_TURNING_SUPPRESSED: u32 = 3;
    pub const BAIL_ON_VISION_INTERRUPT: u32 = 8;
    pub const CHANNELING_MINIMUM: u32 = 10;
    pub const CHASE: u32 = 11;
    pub const CLEAR_LAST_ATTACK_TARGET: u32 = 12;
    pub const CLEAR_LAST_ATTACK_TARGET_OUT_OF_RANGE: u32 = 13;
    pub const CLEAR_LAST_MOVE_TARGET: u32 = 14;
    pub const DEFER_COOLDOWN: u32 = 15;
    pub const LINE_MOVEMENT: u32 = 16;
    pub const NO_DECELERATION: u32 = 17;
    pub const RANGE_USE_CASTER_RADIUS: u32 = 18;
    pub const RANGE_USE_PATHING: u32 = 19;
    pub const REQUIRE_TARGET_VISION: u32 = 23;
    pub const TRANSIENT: u32 = 25;
    pub const TRANSIENT_PREFERRED: u32 = 26;
    pub const WAIT_TO_SPEND: u32 = 27;
    pub const UNINTERRUPTIBLE_TURN: u32 = 32;
    pub const UPDATE_TARGET: u32 = 33;
    pub const IS_MOVE_EFFECT: u32 = 35;
    pub const VALIDATE_TELEPORT: u32 = 36;
    pub const VALIDATE_TARGET_LONG_RANGED_MISSILE: u32 = 37;
    pub const POINT_FALLBACK: u32 = 38;
    pub const TARGET_VECTOR_LOCK: u32 = 40;
}

/// The catalog values of a `CAbilEffectTarget` the cast order reads: the entry's `EAbilEffectFlag` bits
/// (`entry+0x178..`, `entry = link & ~0x1f`) and the values of the link's level (`[entry+0x70][link & 0x1f]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CastParams {
    pub flags: u64,
    /// `+0x1b0` Range (`CFixed`).
    pub range: i32,
    /// `+0x1b8` Arc (`CFangleArc`: a full turn is `0x8000`).
    pub arc: i32,
    /// `+0x1b4` MinimumRange (`CFixed`).
    pub minimum_range: i32,
    /// `+0x1e0` RangeSlop, `+0x1e4` ArcSlop, `+0x1e8` TrackingArc.
    pub range_slop: i32,
    pub arc_slop: i32,
    pub tracking_arc: i32,
    /// `+0x234` PrepTime, `+0x238` CastIntroTime (`CGameTime`, loops << 12).
    pub prep_time: i32,
    pub cast_intro: i32,
    /// Per-stage flag arrays (`EAbilEffectStage` bits): `ValidatedArray` (`entry+0x254`, read by `0xbaf3c0`),
    /// `UseMarkerArray` (`entry+0x248`, `0xba16a0`), `PauseableArray` (`entry+0x24e`, `0xbadac0`).
    pub validated: u16,
    pub use_marker: u16,
    pub pauseable: u16,
    /// `PrepEffect` (`entry+0x138`) and `Effect` (`entry+0x140`); empty when unset.
    pub prep_effect: String,
    pub effect: String,
    /// `Marker` (`entry+0x238`): the record of `0xb6e740` the order holds at `+0xa0`.
    pub marker: super::marker_pool::Marker,
    /// `+0x23c` CastOutroTime (the channel time), `+0x240` FinishTime; `CastOutroTimeEffect` (`entry+0x2f0`), which
    /// `0xba2840` evaluates instead of CastOutroTime when it is set.
    pub cast_outro: i32,
    pub finish_time: i32,
    pub cast_outro_effect: String,
    /// `PreEffectBehavior` / `PostEffectBehavior` (`entry+0x148` / `+0x160`, `SEffectBehavior.Behavior`), which
    /// `0xba8a20` applies around the Effect in stage Channel; empty when unset.
    pub pre_effect_behavior: String,
    pub post_effect_behavior: String,
    /// `UninterruptibleArray` (`entry+0x252`, read by `vt+0x60` = `0xbaaa90`).
    pub uninterruptible: u16,
    /// `AutoQueueArray` (catalog `+0x3e0`, record `+0x470`): the stages in which the order takes a command of the
    /// same `AutoQueueId` behind it (`vt+0x98` = `0xbad3d0`).
    pub auto_queue: u16,
    /// `SetLastTarget` (`entry+0x390`, `EAbilLastTarget`: -1 Unknown, 0 Automatic, 1 Attack, 2 Move).
    pub set_last_target: i32,
    /// `CmdButtonArray[Execute].PreemptLevel` (`SAbilCmdButton +0x30`): the order's `vt+0x58` = `0xb18d30`.
    pub preempt_level: i32,
    /// `CursorRangeFlags` (`entry+0x38c`, `ECursorRangeFlag`): the cursor is already clamped to the minimum (bit 0,
    /// ClampMin) or the maximum range (bit 1, ClampMax), and `0xba7bb0` skips that range test.
    pub cursor_range_flags: u8,
}

impl CastParams {
    pub fn has(&self, bit: u32) -> bool {
        self.flags >> bit & 1 != 0
    }
}

/// Reads [`CastParams`] of `ability` through its parents and the class defaults.
pub(super) fn params(startup: &StartupWorld, ability: &str) -> Result<CastParams, String> {
    use hots_replay_core::catalog_value::{fangle, fixed, game_time};
    let catalog = &startup.script_catalog;
    let entries = super::catalog_index_enums_generated::ENUM_ENTRIES;
    let start = entries.partition_point(|&(e, _, _)| e < "EAbilEffectFlag");
    let mut flags = 0u64;
    for &(_, bit, name) in entries[start..].iter().take_while(|&&(e, _, _)| e == "EAbilEffectFlag") {
        if bit < 0 {
            continue;
        }
        match catalog.get("abil", ability, &format!("Flags[{name}]"))? {
            "0" => {}
            "1" if bit < 64 => flags |= 1 << bit,
            other => return Err(format!("abil {ability} Flags[{name}] = {other:?}")),
        }
    }
    let read = |path: &str, convert: fn(&str) -> Option<i32>| -> Result<i32, String> {
        let text = catalog.get("abil", ability, path)?;
        convert(text).ok_or_else(|| format!("abil {ability} {path} = {text:?}"))
    };
    let stage_bits = |array: &str| -> Result<u16, String> {
        let start = entries.partition_point(|&(e, _, _)| e < "EAbilEffectStage");
        let mut bits = 0u16;
        for &(_, stage, name) in entries[start..].iter().take_while(|&&(e, _, _)| e == "EAbilEffectStage") {
            if !(0..16).contains(&stage) {
                continue;
            }
            match catalog.get("abil", ability, &format!("{array}[{name}]"))? {
                "0" => {}
                "1" => bits |= 1 << stage,
                other => return Err(format!("abil {ability} {array}[{name}] = {other:?}")),
            }
        }
        Ok(bits)
    };
    let link = |path: &str| -> Result<String, String> {
        Ok(catalog.get("abil", ability, path).map(str::to_owned).unwrap_or_default())
    };
    let marker = super::marker_pool::Marker::read(catalog, "abil", ability)?;
    // 0xbaebb0: a VectorRange (level `+0x270`, min / max) other than 0 / 0 feeds the effect tree of a point order
    // (`0x2f2dc00`, `0x13825e0`), which is not ported.
    let vector_range = catalog.get("abil", ability, "VectorRange")?;
    if !matches!(vector_range, "" | "0" | "0,0") {
        return Err(format!("abil {ability} VectorRange {vector_range:?}: 0xbaebb0's vector branch is not ported"));
    }
    let mut cursor_range_flags = 0u8;
    for (bit, name) in ["ClampMin", "ClampMax"].into_iter().enumerate() {
        match catalog.get("abil", ability, &format!("CursorRangeFlags[{name}]"))? {
            "0" => {}
            "1" => cursor_range_flags |= 1 << bit,
            other => return Err(format!("abil {ability} CursorRangeFlags[{name}] = {other:?}")),
        }
    }
    let last_target = catalog.get("abil", ability, "SetLastTarget")?;
    let set_last_target = match last_target {
        "-1" | "Unknown" => -1,
        "" | "0" | "Automatic" => 0,
        "1" | "Attack" => 1,
        "2" | "Move" => 2,
        other => return Err(format!("abil {ability} SetLastTarget = {other:?}")),
    };
    let preempt = catalog.get("abil", ability, "CmdButtonArray[Execute].PreemptLevel")?;
    Ok(CastParams {
        cursor_range_flags,
        set_last_target,
        preempt_level: if preempt.is_empty() { 0 } else { preempt.parse().map_err(|_| format!("abil {ability} PreemptLevel = {preempt:?}"))? },
        cast_outro: read("CastOutroTime", game_time)?,
        finish_time: read("FinishTime", game_time)?,
        cast_outro_effect: link("CastOutroTimeEffect")?,
        pre_effect_behavior: link("PreEffectBehavior.Behavior")?,
        post_effect_behavior: link("PostEffectBehavior.Behavior")?,
        uninterruptible: stage_bits("UninterruptibleArray")?,
        auto_queue: stage_bits("AutoQueueArray")?,
        marker,
        validated: stage_bits("ValidatedArray")?,
        use_marker: stage_bits("UseMarkerArray")?,
        pauseable: stage_bits("PauseableArray")?,
        prep_effect: link("PrepEffect")?,
        effect: link("Effect")?,
        flags,
        range: read("Range", fixed)?,
        arc: read("Arc", fangle)?,
        minimum_range: read("MinimumRange", fixed)?,
        range_slop: read("RangeSlop", fixed)?,
        arc_slop: read("ArcSlop", fangle)?,
        tracking_arc: read("TrackingArc", fangle)?,
        prep_time: read("PrepTime", game_time)?,
        cast_intro: read("CastIntroTime", game_time)?,
    })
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
