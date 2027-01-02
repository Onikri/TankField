//! Live adapter for CRC word `0x8c` (`0xb6db80`).
//!
//! The unit allocator layout (`0xb683a0`) is available from [`UnitPool`]:
//! slot tags, intrusive-list links and the pool trailer.  The live CUnit
//! payload (`0xb687d0`) still contains fields that `UnitPool`/`Unit` does not
//! model (the `+0x28..+0x44` and `+0x46..+0x5f` byte regions, mover/ability/
//! behavior sub-objects and their serializers).  This adapter therefore
//! emits the exact allocator input and fails closed with
//! [`MISSING_UNIT_PAYLOAD`] for each live unit until `unit_payload` is filled.
//! The 1320 unit-group/player lists (`0xb6cb80`) are not retained by the
//! main-tree world either; `player_lists` fails with a precise diagnostic
//! instead of emitting a zero-length list.

use hots_replay_core::sync_checksum::subsystems::{Field, Input, Pool, Slot};

use super::{crcw_8c, ReplayNativeWorld};

/// First unported CUnit child (`0xb687d0`, also the `Child::Unit` rest).
pub(super) const MISSING_UNIT_PAYLOAD: u32 = 0xb687d0;
/// Unit-group list array `[0x2f3d458]` / `[0x2f3d468]` (`0xb6cb80`).
pub(super) const MISSING_UNIT_GROUPS: u32 = 0xb6cb80;

/// `0xb683a0`: the CUnit allocator slots and trailer from `UnitPool`.
pub(super) fn pool_slots(world: &ReplayNativeWorld<'_>) -> Result<(u32, Vec<Slot<'static>>, [u16; 4], [u16; 4], u32), String> {
    let units = world.crc_units();
    let count = units.crc_slot_count();
    let limit = u32::try_from(count).map_err(|_| "CUnit pool: slot count exceeds u32")?;
    let slots: Vec<Slot<'static>> = (0..count)
        .map(|index| {
            let (tag, links, _unit) = units
                .crc_slot(index)
                .ok_or_else(|| format!("CUnit pool: missing slot {index}"))?;
            Ok(Slot { tag, links, payload: Field::Missing(MISSING_UNIT_PAYLOAD) })
        })
        .collect::<Result<_, String>>()?;
    let (head, live_count) = units.crc_list();
    let trailer_count = units.crc_allocations();
    let list_head = |list: &[u16]| list.last().copied().unwrap_or(u16::MAX);
    let pending = units.crc_pending_free();
    let free = units.crc_free();
    Ok((
        limit,
        slots,
        [head, list_head(pending), list_head(free), u16::MAX],
        // `Pool.tail[i]` are the engine list counts at +c/+e/+10/+12;
        // `Pool.count` is the allocation counter at +8 (`0x2f3d470`).
        [live_count, pending.len() as u16, free.len() as u16, 0],
        trailer_count,
    ))
}

/// Read-only allocator view for diagnostics/tests (before payload blanks).
pub(super) fn allocator_pool<'a>(world: &'a ReplayNativeWorld<'_>, slots: &'a [Slot<'a>]) -> Result<Pool<'a>, String> {
    let units = world.crc_units();
    let (head, live_count) = units.crc_list();
    let count = units.crc_slot_count();
    let limit = u32::try_from(count).map_err(|_| "CUnit pool: slot count exceeds u32")?;
    let pending = units.crc_pending_free();
    let free = units.crc_free();
    let list_head = |list: &[u16]| list.last().copied().unwrap_or(u16::MAX);
    Ok(Pool {
        limit,
        slots,
        head: [head, list_head(pending), list_head(free), u16::MAX],
        tail: [live_count, pending.len() as u16, free.len() as u16, 0],
        count: units.crc_allocations(),
    })
}

struct LiveUnits<'a, 'w> {
    world: &'a ReplayNativeWorld<'w>,
    limit: u32,
    slots: Vec<Slot<'static>>,
    head: [u16; 4],
    tail: [u16; 4],
    count: u32,
}

impl crcw_8c::State for LiveUnits<'_, '_> {
    fn units(&self) -> Result<Pool<'_>, String> {
        Ok(Pool {
            limit: self.limit,
            slots: &self.slots,
            head: self.head,
            tail: self.tail,
            count: self.count,
        })
    }

    fn player_lists(&self) -> Result<&[[&[u32]; 16]], String> {
        Err(format!(
            "CUnit pool CRC: needs 0x{MISSING_UNIT_PAYLOAD:x} live CUnit payloads \
             and 0x{MISSING_UNIT_GROUPS:x} live unit-group lists \
             ([0x2f3d458]/[0x2f3d468]); the world does not retain the 1320 groups \
             with 16 intrusive lists"
        ))
    }
}

/// Compute word `0x8c` from the live world.  Fails closed while any live
/// unit payload or unit-group list is unmodeled.
pub(super) fn checksum(world: &ReplayNativeWorld<'_>) -> Result<u32, String> {
    let (limit, slots, head, tail, count) = pool_slots(world)?;
    crcw_8c::checksum(&LiveUnits { world, limit, slots, head, tail, count })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The allocator trailer layout mirrors the decomposed `0xb683a0` fields:
    /// `head[0]` is the live-list head, `tail[0]` its length, `count` the
    /// allocation counter.
    #[test]
    fn unit_allocator_trailer_order() {
        let slots = [
            Slot { tag: 1, links: [0xffff, 1], payload: Field::Missing(MISSING_UNIT_PAYLOAD) },
            Slot { tag: 0x400001, links: [0, 0xffff], payload: Field::Missing(MISSING_UNIT_PAYLOAD) },
        ];
        let pool = Pool {
            limit: 2,
            slots: &slots,
            head: [0, u16::MAX, u16::MAX, u16::MAX],
            tail: [2, 0, 0, 0],
            count: 7,
        };
        assert!(Input::PoolAc(&pool).checksum().is_err());
        let mut bytes = Vec::new();
        for slot in &slots {
            bytes.extend(slot.tag.to_le_bytes());
            for link in slot.links { bytes.extend(link.to_le_bytes()); }
        }
        bytes.extend(pool.head[0].to_le_bytes());
        bytes.extend(pool.count.to_le_bytes());
        bytes.extend(pool.tail[0].to_le_bytes());
        for i in 1..4 {
            bytes.extend(pool.head[i].to_le_bytes());
            bytes.extend(pool.tail[i].to_le_bytes());
        }
        assert_eq!(bytes[0..8], [1, 0, 0, 0, 0xff, 0xff, 1, 0]);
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
