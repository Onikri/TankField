use super::{fixed_mul, CreepMap, Point, Rect};

/// 0xaa0bf0. Effective footprint of the resolved location unit. Use the nonzero
/// DWORD mask of +0x2068/+0x2078. Only empty mask bounds select the full
/// fallback rectangle +0x34, represented by None.
pub struct LocationFootprint<'a> {
    pub cells: Option<&'a [Point]>,
    pub fallback: Rect,
}

/// 0xc751c0 / 0xc75ef0. A missing resolved point is a location failure.
pub struct CreepLocation<'a> {
    pub point: Point,
    pub radius: i32,
    pub footprint: Option<LocationFootprint<'a>>,
}

/// 0xa41ab0 / 0x9b1770 inputs as selected by 0xc75ef0.
pub enum CreepVisibility {
    Cell { point: Point, player: u8 },
    Square { cells: Rect, player: u8 },
}

/// 0xc75ef0 / 0xaa0bf0 / 0x993680. Supply the actual visibility query for
/// WhichPlayer. On failure, the caller emits the validator's +0x98 result.
pub fn validate_location(
    map: &CreepMap,
    location: Option<CreepLocation<'_>>,
    ignore_vision: bool,
    player: Option<u8>,
    find: bool,
    radius_bonus: i32,
    visible: impl FnOnce(CreepVisibility) -> Result<bool, String>,
) -> Result<bool, String> {
    let Some(location) = location else {
        return Ok(false);
    };
    if !ignore_vision {
        let Some(player) = player.filter(|&player| player != 16) else {
            return Ok(true);
        };
        let radius = location.radius >> 12;
        let query = if radius == 0 {
            CreepVisibility::Cell {
                point: location.point,
                player,
            }
        } else {
            CreepVisibility::Square {
                cells: Rect {
                    min: location.point.map(|axis| (axis >> 12).wrapping_sub(radius)),
                    max: location.point.map(|axis| (axis >> 12).wrapping_add(radius)),
                },
                player,
            }
        };
        if !visible(query).map_err(|why| {
            format!("CValidatorLocationCreep.WhichPlayer: needs 0xc75ef0 vision ({why})")
        })? {
            return Ok(true);
        }
    }
    if let Some(footprint) = location.footprint.filter(|_| radius_bonus == 0) {
        let under_cell = |relative: Point| {
            let cell = std::array::from_fn(|axis| {
                location.point[axis].wrapping_add(relative[axis].wrapping_shl(12)) >> 12
            });
            match map.has_cell(cell) {
                Ok(false) => std::ops::ControlFlow::Continue(()),
                result => std::ops::ControlFlow::Break(result),
            }
        };
        let result = if let Some(cells) = footprint.cells {
            cells.iter().copied().try_for_each(under_cell)
        } else {
            footprint.fallback.cells().try_for_each(under_cell)
        };
        return match result {
            std::ops::ControlFlow::Continue(()) => Ok(!find),
            std::ops::ControlFlow::Break(present) => present.map(|present| present == find),
        };
    }
    Ok(map.under_radius(location.point, radius_bonus.wrapping_add(location.radius))? == find)
}

/// 0xa486b0 tests the resolved mover's cache +0xa0 bit 4 (an absent mover returns false).
pub fn mover_requires_creep(flags: Option<u32>) -> bool {
    flags.is_some_and(|flags| flags & 0x10 != 0)
}

/// 0xa43bd0:0xa44010, and 0xa41590's per-cell bit read for the path-grid caller.
pub fn mover_allows(map: &CreepMap, requires_creep: bool, point: Point) -> Result<bool, String> {
    if requires_creep {
        map.under_radius(point, 0)
    } else {
        Ok(true)
    }
}

/// 0xaa7e10 / 0xaa7d00 / 0xaa7f20 inputs in engine call order (life, energy, shield).
#[derive(Clone, Copy, Debug)]
pub struct CreepRegen {
    pub base: i32,
    pub creep: i32,
    pub accumulator: i32,
    pub multiplier: i32,
    pub blocked: bool,
}

/// 0x99a660 resolved unit type and live flag/vital fields.
#[derive(Clone, Copy, Debug)]
pub struct OnCreep {
    pub tag: u32,
    pub position: Point,
    pub radius: i32,
    pub type_allows_creep: bool,
    pub flags_40: u8,
    pub attack_multiplier: i32,
    pub regen: [CreepRegen; 3],
}

/// 0x99a660 refresh result. Dispatch the attack-rate setter before firing nonzero
/// regen notifications via 0xadd810 in array order. A force refresh also calls
/// the setters for zero-valued catalog fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnCreepChanges {
    pub attack_factor: Option<i32>,
    pub regen_notifications: [Option<(u8, i32)>; 3],
}

/// 0x99a660. Call on the 0x999160 schedule and forced 0x9ba160 path. For a
/// present type, choose its radius cache +0xf0/+0xf4 before calling.
pub fn update_on_creep(
    map: &CreepMap,
    game_loop: u32,
    force: bool,
    unit: Option<&mut OnCreep>,
) -> Result<OnCreepChanges, String> {
    let mut changes = OnCreepChanges::default();
    let Some(unit) = unit else {
        return Ok(changes);
    };
    if !force && game_loop.wrapping_sub(unit.tag >> 22) & 3 != 0 {
        return Ok(changes);
    }
    let was_on_creep = unit.flags_40 & 8 != 0;
    let on_creep = unit.type_allows_creep && map.under_radius(unit.position, unit.radius)?;
    unit.flags_40 = (unit.flags_40 & !8) | if on_creep { 8 } else { 0 };
    if force || was_on_creep != on_creep {
        if force || unit.attack_multiplier != 0x1000 {
            changes.attack_factor = Some(if on_creep {
                unit.attack_multiplier
            } else {
                0x1000
            });
        }
        for ((regen, notification), channel) in unit
            .regen
            .iter_mut()
            .zip(&mut changes.regen_notifications)
            .zip([3, 7, 11])
        {
            if force || regen.creep != 0 {
                let old = regen_rate(*regen);
                let delta = if on_creep {
                    regen.creep
                } else {
                    regen.creep.wrapping_neg()
                };
                regen.accumulator = regen.accumulator.wrapping_add(delta);
                let change = regen_rate(*regen).wrapping_sub(old);
                if change != 0 {
                    *notification = Some((channel, change));
                }
            }
        }
    }
    Ok(changes)
}

/// 0xaa7e10 / 0xaa7d00 / 0xaa7f20. The signed regen inhibits are +0x55/+0x57/+0x56,
/// and the corresponding +0x151 bits are 1, 4 and 2. Clamp the scale before multiplying.
fn regen_rate(regen: CreepRegen) -> i32 {
    if regen.blocked {
        0
    } else {
        fixed_mul(
            regen.base.wrapping_add(regen.accumulator),
            regen.multiplier.max(0),
        )
    }
}

/// 0xb92440 writes attack timer +0x80 (selector 1), computes its new clamped scale
/// +0x78 from +0x7c/+0x80, then calls 0xbbaba0 for the timer adjustment if changed.
pub fn attack_timer_scale(base: i32, creep_factor: i32, minimum: i32, maximum: i32) -> i32 {
    let minimum = minimum.clamp(0x200, 0x1000);
    let maximum = maximum.clamp(0x1000, 0x80000);
    fixed_mul(base, creep_factor).clamp(minimum, maximum)
}

/// 0x99b020 (unit_speed). Pass the result to the existing multiplier
/// and bonus sites, keeping the intervening fixed-point operations in order.
pub fn movement_factors(flags_40: u8, bonus: i32, multiplier: i32) -> (i32, i32) {
    if flags_40 & 8 != 0 {
        (bonus, multiplier)
    } else {
        (0, 0x1000)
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
