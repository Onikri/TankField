//! Crowd-pass facing step `0xb891e0(unit)` (Base98785, phase 1 of `0xb855b0`).
//!
//! Ported from the machine code of `0xb891e0`, `0xb7df50`, `0x999360`, `0xb88380`, `0xb17a60`, `0x9915d0`,
//! and `0xb7c5f0`.

use crate::engine_math::atan2;
use crate::navmesh_planner::{PlannerUnit, PointCodec};

fn u8_at(b: &[u8], off: usize) -> u8 {
    b[off]
}

fn i32_at(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn set_i32(b: &mut [u8], off: usize, v: i32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn w_at(b: &[u8], off: usize) -> [u32; 2] {
    [u32_at(b, off), u32_at(b, off + 4)]
}

/// `0xb7df50(unit)`: true when the effective collision mask `(type[+0x48] | unit[+0x2e4]) & !unit[+0x2e8]`
/// has at least one bit in the high byte (`0xff00_0000`) and zero in the low 24 bits (`0x00ff_ffff`).
pub fn high_byte_only_mask(unit: &PlannerUnit) -> bool {
    let mask = (u32_at(&unit.type_obj, 0x48) | u32_at(&unit.raw, 0x2e4)) & !u32_at(&unit.raw, 0x2e8);
    (mask & 0xff00_0000) != 0 && (mask & 0x00ff_ffff) == 0
}

/// `0xb17a60(unit + 0x294, &out)`: multiplies the unit's time scale (`unit + 0x294`) by `parent_time_scale`
/// (resolved from the player record `+0x198` via `0x9d4d50` or global `[game + 0xa0]` via `0x9884a0`, 4096 = 1.0)
/// and clamps to `>= 0`.
pub fn turn_time_scale(unit: &PlannerUnit, parent_time_scale: i32) -> i32 {
    let unit_scale = i32_at(&unit.raw, 0x294);
    let scaled = ((i64::from(unit_scale) * i64::from(parent_time_scale)) >> 12) as i32;
    scaled.max(0)
}

/// `0xb88380(unit, delta, max_step)`: starts a stationary turn animation when `unit[+0x43] & 0x10 == 0`.
fn start_stationary_turn(unit: &mut PlannerUnit, delta: i32, max_step: i32) {
    if u8_at(&unit.raw, 0x43) & 0x10 != 0 {
        return;
    }
    let rate = ((i64::from(delta) << 12) / i64::from(max_step)) as i32;
    let target_facing = delta.wrapping_add(i32_at(&unit.raw, 0x7c));
    set_i32(&mut unit.raw, 0x2e0, rate);
    set_i32(&mut unit.raw, 0x2dc, target_facing);
    unit.raw[0x43] |= 0x10;
    set_i32(&mut unit.raw, 0x2d8, max_step);
}

/// `0x999360(unit, delta)`: returns true when the unit enters/continues a stationary turn (`0xb88380`)
/// and should skip immediate `+0x7c` rotation.
pub fn stationary_turn_active(unit: &mut PlannerUnit, delta: i32) -> Result<bool, String> {
    let a = (u8_at(&unit.raw, 0x39) & 0x80) != 0;
    let b = (u8_at(&unit.raw, 0x3a) & 2) != 0;
    if a != b {
        return Err(format!(
            "0x999360: unit +0x39 bit7 ({a}) != +0x3a bit1 ({b}); needs separate +0x18/+0x20 type records"
        ));
    }
    if u8_at(&unit.raw, 0xa3) == 0xa || i32_at(&unit.raw, 0x74) != 0 || i32_at(&unit.raw, 0x78) != 0 {
        return Ok(false);
    }
    if unit.type_obj.len() < 0x2ac {
        return Err(format!(
            "0x999360: type_obj length {:#x} < 0x2ac (needs +0x2a8/+0x2ac)",
            unit.type_obj.len()
        ));
    }
    let limit = i32_at(&unit.type_obj, 0x2a8);
    if limit <= 0 {
        return Ok(false);
    }
    let sign = ((i64::from(delta)) >> 32) as i32;
    let abs_delta = (delta ^ sign).wrapping_sub(sign);
    if abs_delta > limit {
        if unit.type_obj.len() < 0x2b0 {
            return Err(format!(
                "0x999360: type_obj length {:#x} < 0x2b0 (needs +0x2ac for 0xb88380)",
                unit.type_obj.len()
            ));
        }
        let max_step = i32_at(&unit.type_obj, 0x2ac);
        start_stationary_turn(unit, delta, max_step);
    }
    Ok(true)
}

/// `0xb7c5f0(unit)`: resets stationary-turn state (`+0x43 &= ~0x10`, `+0x2d8 = 0`) when active.
fn clear_stationary_turn(unit: &mut PlannerUnit) {
    if u8_at(&unit.raw, 0x43) & 0x10 == 0 {
        return;
    }
    unit.raw[0x43] &= 0xef;
    set_i32(&mut unit.raw, 0x2d8, 0);
}

/// `0x9915d0(unit, delta, check_stationary)`: adds `delta` to `unit+0x7c`, wraps to `-0x3fff..=0x4000`,
/// and sets `unit+0x39 |= 0x10`.
pub fn apply_facing_delta(unit: &mut PlannerUnit, delta: i32, check_stationary: bool) -> Result<(), String> {
    if check_stationary && stationary_turn_active(unit, delta)? {
        return Ok(());
    }
    clear_stationary_turn(unit);
    let next = i32_at(&unit.raw, 0x7c).wrapping_add(delta);
    let wrapped = ((next.wrapping_shl(17).wrapping_sub(0x20000)) >> 17).wrapping_add(1);
    set_i32(&mut unit.raw, 0x7c, wrapped);
    unit.raw[0x39] |= 0x10;
    Ok(())
}

/// Engine `0xb891e0(unit)` (phase 1 of `0xb855b0`): updates `unit+0x7c` (and `+0x3a &= 0x7f`, `+0x39 |= 0x10`).
///
/// `parent_time_scale` is the resolved parent scale from `0xb17a60` (player `+0x198` or global `[game + 0xa0]`,
/// 4096 = 1.0).
pub fn step_facing(unit: &mut PlannerUnit, codec: &PointCodec, parent_time_scale: i32) -> Result<(), String> {
    if unit.raw.len() < 0x2ec {
        return Err(format!(
            "0xb891e0: PlannerUnit raw length {:#x} < 0x2ec",
            unit.raw.len()
        ));
    }
    if unit.type_obj.len() < 0x4c {
        return Err(format!(
            "0xb891e0: type_obj length {:#x} < 0x4c",
            unit.type_obj.len()
        ));
    }
    if codec.variant != 14 {
        return Err(format!(
            "0xb891e0: point codec variant {} != 14 (needs 0x3156a0..0x3160e0)",
            codec.variant
        ));
    }

    if u8_at(&unit.raw, 0x3f) & 2 != 0
        || (u8_at(&unit.raw, 0x4e) as i8) > 0
        || (u8_at(&unit.raw, 0x3b) as i8) < 0
        || u8_at(&unit.raw, 0x43) & 2 != 0
    {
        return Ok(());
    }

    let pos = codec.get(w_at(&unit.raw, 0x60));
    let target = codec.get(w_at(&unit.raw, 0xd0));
    let dx = target.0.wrapping_sub(pos.0);
    let dy = target.1.wrapping_sub(pos.1);

    if high_byte_only_mask(unit) {
        if u8_at(&unit.raw, 0xa3) < 6 {
            return Ok(());
        }
        let d2 = (i64::from(dx) * i64::from(dx)).wrapping_add(i64::from(dy) * i64::from(dy)) as u64;
        if d2 < 0x1000 {
            return Ok(());
        }
        if u8_at(&unit.raw, 0x3a) & 0x80 != 0 {
            let ang = atan2(dx as u32, dy.wrapping_neg() as u32) as i32;
            let raw_diff = ang.wrapping_sub(i32_at(&unit.raw, 0x7c));
            let diff = ((raw_diff.wrapping_sub(1).wrapping_shl(17)) >> 17).wrapping_add(1);
            let sign = ((i64::from(diff)) >> 32) as i32;
            let abs_diff = (diff ^ sign).wrapping_sub(sign);
            if abs_diff < 0x2d8 {
                if abs_diff <= 0x16c {
                    return Ok(());
                }
                let half = ((abs_diff >> 1) ^ sign).wrapping_sub(sign);
                return apply_facing_delta(unit, half, false);
            }
        }
    }

    unit.raw[0x3a] &= 0x7f;

    let state = u8_at(&unit.raw, 0xa3);
    let (vx, vy) = if (4..=6).contains(&state) && i32_at(&unit.raw, 0x104) < 0x8000 {
        let d2 = (i64::from(dx) * i64::from(dx)).wrapping_add(i64::from(dy) * i64::from(dy)) as u64;
        if d2 < 0x1000 {
            return Ok(());
        }
        (dx, dy)
    } else {
        let vx = i32_at(&unit.raw, 0x74);
        let vy = i32_at(&unit.raw, 0x78);
        let v2 = (i64::from(vx) * i64::from(vx)).wrapping_add(i64::from(vy) * i64::from(vy)) as u64;
        if v2 < 0x100 {
            return Ok(());
        }
        (vx, vy)
    };

    let ang = atan2(vx as u32, vy.wrapping_neg() as u32) as i32;
    let raw_diff = ang.wrapping_sub(i32_at(&unit.raw, 0x7c));
    let diff = ((raw_diff.wrapping_shl(17).wrapping_sub(1)) >> 17).wrapping_add(1);
    let sign = ((i64::from(diff)) >> 32) as i32;
    let abs_diff = (diff ^ sign).wrapping_sub(sign);
    let rem = abs_diff.wrapping_sub(0x28);
    if rem < 0 {
        return Ok(());
    }

    let signed_rem = (rem ^ sign).wrapping_sub(sign);
    if stationary_turn_active(unit, signed_rem)? {
        return Ok(());
    }

    let turn_rate = i64::from(i32_at(&unit.raw, 0x118));
    let scale = i64::from(turn_time_scale(unit, parent_time_scale));
    let max_step = ((turn_rate * scale) >> 12) as i32;
    let mut step = if rem >= 0x200 { max_step } else { max_step / 4 };
    if step < 1 {
        step = 1;
    }
    let turn_mag = if rem <= step {
        rem
    } else if rem < step.wrapping_mul(2) {
        rem >> 1
    } else {
        step
    };
    let delta = (turn_mag ^ sign).wrapping_sub(sign);
    apply_facing_delta(unit, delta, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    }

    /// Replays `0xb891e0` against every loop 68..100 of `hero-move-join-raw.txt`, feeding each loop's raw
    /// unit bytes with `+0x7c` from the previous loop and checking that `+0x7c` matches the recording.
    #[test]
    fn hero_facing_matches_replay_join_68_100() {
        let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local");
        let (Ok(text), Ok(codec_raw), Ok(block)) = (
            std::fs::read_to_string(format!("{base}/reports/hero-move-join-raw.txt")),
            std::fs::read(format!("{base}/sim-host/navp/codec.bin")),
            std::fs::read(format!("{base}/sim-host/navp/type_block.bin")),
        ) else {
            eprintln!("skipped: hero recordings missing");
            return;
        };
        let codec = PointCodec {
            variant: u32::from_le_bytes(codec_raw[0..4].try_into().unwrap()),
            key: u32::from_le_bytes(codec_raw[4..8].try_into().unwrap()),
            table: (0..4096)
                .map(|i| u32::from_le_bytes(codec_raw[12 + 4 * i..16 + 4 * i].try_into().unwrap()))
                .collect(),
        };
        let path_scale = u32::from_le_bytes(block[8..12].try_into().unwrap());
        let mut type_obj = Vec::new();
        let mut raws: HashMap<u32, Vec<u8>> = HashMap::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<&str> = line.split(' ').collect();
            match f[0] {
                "type" => type_obj = unhex(f[1]),
                "raw" => {
                    raws.insert(f[1].parse().unwrap(), unhex(f[2]));
                }
                _ => {}
            }
        }

        let mut checked = 0usize;
        for lp in 68..=100u32 {
            let prev = &raws[&(lp - 1)];
            let want = &raws[&lp];
            let mut raw = want.clone();
            raw[0x7c..0x80].copy_from_slice(&prev[0x7c..0x80]);
            let mut unit = PlannerUnit {
                raw,
                type_obj: type_obj.clone(),
                path_scale,
            };
            step_facing(&mut unit, &codec, 0x1000).unwrap();
            let got_7c = i32_at(&unit.raw, 0x7c);
            let want_7c = i32_at(want, 0x7c);
            assert_eq!(got_7c, want_7c, "loop {lp}: got {got_7c:#x}, want {want_7c:#x}");
            checked += 1;
        }
        assert_eq!(checked, 33);
    }

    #[test]
    fn stationary_turn_and_guards_fail_closed_when_type_short() {
        let codec = PointCodec {
            variant: 14,
            key: 0,
            table: vec![0; 4096],
        };
        let mut raw = vec![0u8; 0x2f0];
        raw[0xa3] = 4;
        set_i32(&mut raw, 0x118, 0x2000);
        set_i32(&mut raw, 0x294, 0x1000);
        let pos = codec.set((0, 0));
        let tgt = codec.set((0x4000, 0));
        raw[0x60..0x68].copy_from_slice(&[
            pos[0].to_le_bytes(),
            pos[1].to_le_bytes(),
        ].concat());
        raw[0xd0..0xd8].copy_from_slice(&[
            tgt[0].to_le_bytes(),
            tgt[1].to_le_bytes(),
        ].concat());

        let mut unit = PlannerUnit {
            raw: raw.clone(),
            type_obj: vec![0u8; 0x200],
            path_scale: 0x1000,
        };
        assert!(step_facing(&mut unit, &codec, 0x1000).is_err());

        // Guard bit +0x3f & 2 suppresses turning before reading type_obj[+0x2a8]
        unit.raw[0x3f] = 2;
        assert!(step_facing(&mut unit, &codec, 0x1000).is_ok());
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
