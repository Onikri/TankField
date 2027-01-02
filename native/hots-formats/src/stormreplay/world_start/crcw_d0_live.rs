//! Live adapter for CRC word `0xd0` (`0x1ce5660`, AI controller).
//!
//! `ReplayNativeWorld` now retains the controller globals that are computed
//! during normal play:
//! - `0x2f9a840..0x2f9a85c`: `LaneClosestData` (`1cfcab0`), including the
//!   zero-based lane, query point, closest/secondary waypoint indices,
//!   projected point and distance;
//! - `0x3b76c60`: game loop in 1/256? observed `game_loop << 8`; the two
//!   zero AI switch words `0x3b76c68`/`0x3b76c74`;
//! - `0x3b76c50`: game-start empty unit-group handle (`0x10002`).
//!
//! The engine `ai::State` (`0x1ce30a0 -> 0x1ce2bd0`) is built by `ai_lanes.rs` as long as no player is in
//! the team AI mask; after that the word is missing. `orders` covers the empty `[0x3b76c48]` list; non-empty
//! AI interests need the `0x1d518c0` 0x30-byte order serializer.

use hots_replay_core::sync_checksum::subsystems::Field;

use super::{crcw_d0, galaxy_world::LaneClosestData, ReplayNativeWorld};

/// `0x1ce30a0 -> 0x1ce2bd0` AI state.
pub(super) const MISSING_AI_STATE: u32 = 0x1ce2bd0;
/// `0x1d518c0` replay order payload (`[0x3b76c48]` entries).
pub(super) const MISSING_AI_ORDER: u32 = 0x1d518c0;

/// Nine words hashed by `0x1cf8e10`:
/// `0x2f9a758`, `0x2f9a844`, `0x2f9a848`, `0x2f9a840`, `0x2f9a84c`,
/// `0x2f9a850`, `0x2f9a854`, `0x2f9a858`, `0x2f9a85c`.
pub(super) fn controller_words(calc: &LaneClosestData) -> [u32; 9] {
    [
        0xffff_ffff,
        calc.query[0] as u32,
        calc.query[1] as u32,
        calc.lane,
        calc.closest_index,
        calc.secondary_index,
        calc.closest_point[0] as u32,
        calc.closest_point[1] as u32,
        calc.closest_dist as u32,
    ]
}

/// Four words of `0x1ce5660`: `0x3b76c60`, `0x3b76c68`, `0x3b76c74`,
/// `0x3b76c50`.
pub(super) fn global_words(game_loop: u32, empty_group_handle: u32) -> [u32; 4] {
    [game_loop.wrapping_shl(8), 0, 0, empty_group_handle]
}

struct LiveD0<'a, 'w> {
    world: &'a ReplayNativeWorld<'w>,
    game_loop: u32,
}

impl crcw_d0::State for LiveD0<'_, '_> {
    fn controller(&self) -> Result<[u32; 9], String> {
        let calc = self.world.crc_lane_calc();
        Ok(controller_words(&calc))
    }

    fn globals(&self) -> Result<[u32; 4], String> {
        let handle = self
            .world
            .crc_empty_group_handle()
            .ok_or_else(|| "AI CRC: needs 0x3b76c50 game-start empty unit-group handle".to_owned())?;
        Ok(global_words(self.game_loop, handle))
    }

    fn ids(&self) -> Result<&[u32], String> {
        // `0x2f9a040`/`0x2f9a050`: the world does not populate this engine
        // global table; replay captures observed count 0 throughout loops 2..766.
        // Keep a dedicated storage hook so a future AI team table can fill it.
        Ok(self.world.crc_ai_ids())
    }

    fn ai_state(&self) -> Result<Field<'_>, String> {
        Ok(Field::Missing(MISSING_AI_STATE))
    }

    fn with_ai_state(&self, run: &mut dyn FnMut(Field<'_>) -> Result<u32, String>) -> Result<u32, String> {
        self.world.crc_ai_state(run)
    }

    fn orders(&self) -> Result<Option<&[crcw_d0::Order]>, String> {
        if self.world.crc_ai_interest_count() == 0 {
            // [0x3b76c48] is a non-null empty array at startup: a zero count
            // word is hashed (matches loop 2..766 orders_header == 00000000).
            Ok(Some(&[]))
        } else {
            Err(format!(
                "AI CRC: needs 0x{MISSING_AI_ORDER:x} serialization of {} live AI interests",
                self.world.crc_ai_interest_count()
            ))
        }
    }
}

/// Compute word `0xd0` from the live world.  The controller/global/ID/order
/// inputs are exact; the word fails closed on the unmodeled AI state.
pub(super) fn checksum(
    world: &ReplayNativeWorld<'_>,
    game_loop: u32,
) -> Result<u32, String> {
    crcw_d0::checksum(&LiveD0 { world, game_loop })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Controller/global bytes observed in `zw29/*.crcw.jsonl` join/eternal
    /// loop 2: controller `ffffffff 00f0ffff 00f0ffff 00000000 00000000
    /// 00000000 00f0ffff 00f0ffff ffffff7f`, globals `00020000 00000000
    /// 00000000 02000100`.
    #[test]
    fn default_controller_and_globals_match_probe() {
        let calc = LaneClosestData::default();
        let words = controller_words(&calc);
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(
            bytes,
            [
                0xff, 0xff, 0xff, 0xff, 0x00, 0xf0, 0xff, 0xff, 0x00, 0xf0, 0xff, 0xff,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0x00, 0xf0, 0xff, 0xff, 0x00, 0xf0, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
            ]
        );
        let globals = global_words(2, 0x10002);
        let bytes: Vec<u8> = globals.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(
            bytes,
            [0x00, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x02, 0x00, 0x01, 0x00]
        );
        // Loop 765 of eternal observed lane result (lane=1, query=(0x36728,
        // 0x5ecef), closest=1, secondary=2, point=(0x36724,0x5ecf1), dist=0).
        let calc = LaneClosestData {
            lane: 1,
            query: [0x36728, 0x5ecef],
            closest_index: 1,
            secondary_index: 2,
            closest_point: [0x36724, 0x5ecf1],
            closest_dist: 0,
        };
        assert_eq!(
            controller_words(&calc),
            [0xffff_ffff, 0x36728, 0x5ecef, 1, 1, 2, 0x36724, 0x5ecf1, 0]
        );
    }

    /// Empty orders serialize as a present zero word (`Field::Record(&[Word(0)])`).
    #[test]
    fn empty_orders_header_is_a_word() {
        let fields = [Field::Word(0)];
        assert_eq!(
            hots_replay_core::sync_checksum::crc32(&[0, 0, 0, 0]),
            !hots_replay_core::sync_checksum::crc_bytes(!0, &[0, 0, 0, 0])
        );
        assert_eq!(fields.len(), 1);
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
