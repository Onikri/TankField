//! A unit that flies as the missile of its own launch (a `CEffectLaunchMissile` without AmmoUnit, `0xb7e790`): the
//! missile controller `+0x1c8` and the mover object `+0x1d0` carry it, its orders wait, and the move it was making
//! goes on after the flight.

use super::cast::{self, CastOrder};
use super::*;

/// `0xb80a00` into the controller's `+0x10`: the target of `0xb7ff30` and its state when the flight began.
#[derive(Clone, Copy, Debug)]
pub(super) struct SavedMove {
    token: u8,
    state: u8,
    aim: (i32, i32),
    range: i32,
    arc: i32,
    flags: u32,
}

/// The head of the unit's order queue in an order event: ability, command index, target.
pub(in super::super) type OrderHead = (String, u8, Option<[i32; 2]>);

/// `0xb3dcd0`: `0xb8cbc0` (`+0x53`, the head suspended by `0xb18920`, the unit stopped) and `0xb80a00`; then
/// `0xb87ef0` (the mover object, no move of its own) and the end of `0xb3cda0` (state 9, `0xb7ff30`).
pub(super) fn attach(mover: &mut Mover, cast: Option<&mut CastOrder>) -> Result<Option<OrderHead>, String> {
    if mover.flight.is_some() {
        return Err("0xb7e790: a flight of a unit that already flies".into());
    }
    let u = &mover.variants[0].unit;
    if u.u8(0x53) != 0 {
        return Err("0xb8cbc0: orders already suspended (+0x53)".into());
    }
    let head = match cast {
        Some(order) => {
            // 0xb18920 and vt+0x110 = 0xbab410.
            order.bits[0] |= 4;
            order.bits[2] |= 2;
            Some((order.abil.clone(), order.index, order.target.map(Into::into)))
        }
        None => mover.order.map(|order| (mover.abil().clone(), order.index, Some(order.target.into()))),
    };
    let saved = SavedMove {
        token: u.u8(0xf1),
        state: u.u8(0xa3),
        aim: mover.aim,
        range: u.i32(0xfc),
        arc: u.i32(0x104),
        flags: u32::from(u.u8(0x3a) >> 6 & 1) | u32::from(u.u8(0x40) >> 6 & 1) << 1 | u32::from(u.u8(0x42) >> 2 & 1) << 2,
    };
    mover.flight = Some(saved);
    for v in &mut mover.variants {
        let u = &mut v.unit;
        u.set_u8(0x53, 1);
        set_pair(u, 0x74, [0, 0]);
        u.set_u32(0xfc, 0);
        // The mover object: what reads it only asks whether there is one.
        u.set_w(0x1d0, [1, 0]);
        u.set_u8(0x39, u.u8(0x39) | 0x10);
        u.set_u8(0x3d, u.u8(0x3d) | 0x40);
        u.set_u8(0x3b, u.u8(0x3b) & !1);
        u.set_u8(0x1e0, 0);
        u.set_u8(0xf1, u.u8(0xf1).wrapping_add(1).max(1));
        u.set_u8(0xa3, 9);
    }
    Ok(head)
}

impl Motion {
    pub(in super::super) fn attach_flight(&mut self, tag: u32, units: &mut UnitPool) -> Result<(), String> {
        let mover = self.movers.get_mut(&tag).ok_or("0xb7e790: a flying unit without mover bytes")?;
        let mut cast = mover.cast.take();
        let head = attach(mover, cast.as_mut());
        mover.cast = cast;
        units.name_suspended_order(tag, head?);
        Ok(())
    }

    pub(in super::super) fn flies(&self, tag: u32) -> bool {
        self.movers.get(&tag).is_some_and(|mover| mover.flight.is_some())
    }

    /// `0xb3b3c0`: the unit's own mover back (`0xb7deb0` -> `0xb87ef0`), then its move as it was (`0xb80ac0`; no order
    /// comes or goes while the head is suspended, so the controller's `+8` is still the head's number). Then
    /// `0xb8dee0`: the head goes on (`0xb18b00`; `vt+0x118` = `0xbaeb50` only sends an actor message).
    pub(in super::super) fn detach_flight(&mut self, startup: &StartupWorld, tag: u32, units: &mut UnitPool)
        -> Result<(), String> {
        let mover = self.movers.get_mut(&tag).ok_or("0xb3b3c0: a flying unit without mover bytes")?;
        let saved = mover.flight.take().ok_or("0xb3b3c0: the unit does not fly")?;
        for v in &mut mover.variants {
            let u = &mut v.unit;
            u.set_u8(0x3d, u.u8(0x3d) & !0x40);
            u.set_u32(0xfc, 0);
            u.set_u8(0xa3, 0);
            u.set_w(0x1d0, [0, 0]);
        }
        if saved.state != 0 {
            cast::issue_target(&self.codec, startup, mover, saved.aim, [saved.range, saved.range, saved.arc], saved.flags)?;
            for v in &mut mover.variants {
                v.unit.set_u8(0xf1, saved.token);
                if saved.state == 7 {
                    v.unit.set_u32(0xfc, 0);
                    v.unit.set_u8(0xa3, 7);
                }
            }
        }
        for v in &mut mover.variants {
            v.unit.set_u8(0x53, 0);
        }
        let head = if let Some(order) = &mut mover.cast {
            order.bits[0] &= !4;
            Some((order.abil.clone(), order.index, order.target.map(Into::into)))
        } else {
            mover.order.map(|order| (mover.abil().clone(), order.index, Some(order.target.into())))
        };
        if let Some((abil, index, target)) = head {
            units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Script(
                ScriptEvent::UnitAbility { unit: tag, abil, index, stage: -8, target }));
        }
        Ok(())
    }
}

/// `0xb80b60` of a unit with a mover object, whose step moved the unit already: the move state after it (`arrived`:
/// 4 with `+0x42 |= 0x20`, else 10).
pub(super) fn carried(u: &mut PlannerUnit, codec: &PointCodec, position: [i32; 2], arrived: bool) -> Result<(), String> {
    if u.u8(0x4d) as i8 > 0 || u.u8(0x3b) & 0x40 != 0 {
        return Err("0xb80b60: a flying unit that may not move (the mover's +0x94 & 1)".into());
    }
    u.set_u8(0xa3, if arrived { 4 } else { 10 });
    if arrived {
        u.set_u8(0x42, u.u8(0x42) | 0x20);
    }
    u.set_w(0x60, codec.set(position.into()));
    u.set_u8(0x39, u.u8(0x39) | 0x10);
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
