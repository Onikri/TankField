//! Base98785 0x0d0, 0x1ce5660 -> 0x1cf8e10, globals and ID list,
//! 0x1ce30a0 -> 0x1ce2bd0, optional 0x1cee4f0 -> 0x1d518c0.
//! Controller is nine u32s at 0x2f9a758, 0x2f9a844, 0x2f9a848, 0x2f9a840,
//! 0x2f9a84c, 0x2f9a850, 0x2f9a854, 0x2f9a858, 0x2f9a85c. Then four u32s
//! at 0x3b76c60/68/74/50, count at 0x2f9a040 and IDs at [0x2f9a050].
//! State at 0x3b760c0 uses the ordered `ai::State` lane/goal/team/player
//! children. A null [0x3b76c48] writes no bytes; otherwise hash +8:u32
//! count and each 0x30-byte order at [+0]. There are no allocator slots.
//! Main-tree `ReplayNativeWorld` has AI follow / interest state and
//! `ai_unit::Instance` supplies tree execution locals for word 0xd4.
//! For 0xd0 supply live controller words, lane/group lists, team and
//! goals, and orders, preserving engine traversal and null distinctions.

use hots_replay_core::sync_checksum::subsystems::{Field, Input};

/// The 0x1d518c0 replay order. Fields are stored in native hash order.
pub(super) struct Order {
    pub at_00: [u32; 3],
    pub link: u16, // +10, 0x5ec950 (0xffff for a resolved null)
    pub at_18: u32,
    pub at_20: [u32; 4],
}

/// 0x1ce5660. A live but unresolved child needs Field::Missing.
pub(super) trait State {
    fn controller(&self) -> Result<[u32; 9], String>;
    fn globals(&self) -> Result<[u32; 4], String>;
    fn ids(&self) -> Result<&[u32], String>;
    fn ai_state(&self) -> Result<Field<'_>, String>;
    /// A state built of borrowed records is handed to `run` instead.
    fn with_ai_state(&self, run: &mut dyn FnMut(Field<'_>) -> Result<u32, String>) -> Result<u32, String> {
        run(self.ai_state()?)
    }
    fn orders(&self) -> Result<Option<&[Order]>, String>;
}

/// Return the replay word from 0x1ce5660.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    let controller = state.controller()?;
    let controller = Field::Words(&controller);
    let orders = state.orders()?;
    let payloads = orders.map(|orders| {
        orders
            .iter()
            .map(|order| {
                [
                    Field::Words(&order.at_00),
                    Field::Short(order.link),
                    Field::Word(order.at_18),
                    Field::Words(&order.at_20),
                ]
            })
            .collect::<Vec<_>>()
    });
    let fields = payloads.as_ref().map(|payloads| {
        let mut fields = Vec::with_capacity(payloads.len() + 1);
        fields.push(Field::Word(payloads.len() as u32));
        fields.extend(payloads.iter().map(|payload| Field::Record(payload)));
        fields
    });
    let (globals, ids) = (state.globals()?, state.ids()?);
    state.with_ai_state(&mut |ai_state| {
        Input::Ai(controller, globals, ids, ai_state, fields.as_deref().map(Field::Record))
            .checksum()
            .map(|(_, word)| word)
            .map_err(|rva| format!("AI CRC: needs 0x{:x} live fields", rva.0))
    })
}

#[cfg(test)]
mod tests {
    use super::super::crcw_ec::tests::{bytes, expected, probe_rows, Read};
    use super::*;

    struct Capture(
        [u32; 9],
        [u32; 4],
        Vec<u32>,
        Option<Vec<u8>>,
        Option<Vec<Order>>,
    );
    impl State for Capture {
        fn controller(&self) -> Result<[u32; 9], String> {
            Ok(self.0)
        }
        fn globals(&self) -> Result<[u32; 4], String> {
            Ok(self.1)
        }
        fn ids(&self) -> Result<&[u32], String> {
            Ok(&self.2)
        }
        fn ai_state(&self) -> Result<Field<'_>, String> {
            Ok(self
                .3
                .as_deref()
                .map_or(Field::Missing(0x1d406c0), Field::Bytes))
        }
        fn orders(&self) -> Result<Option<&[Order]>, String> {
            Ok(self.4.as_deref())
        }
    }

    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_d0_probe() {
        probe_rows("0d0", |row| {
            let r = row["records"].as_array().unwrap();
            let ids = bytes(&r[2]["bytes"]);
            let mut reader = Read(&ids);
            let ids = (0..reader.word()).map(|_| reader.word()).collect();
            let body = r[3]["bytes"].as_str().map(|_| bytes(&r[3]["bytes"]));
            let orders = r.get(4).map(|header| {
                assert_eq!(header["name"], "orders_header");
                assert_eq!(Read(&bytes(&header["bytes"])).word() as usize, r.len() - 5);
                r[5..]
                    .iter()
                    .map(|item| {
                        let data = bytes(&item["bytes"]);
                        let mut read = Read(&data);
                        Order {
                            at_00: read.words(),
                            link: read.short(),
                            at_18: read.word(),
                            at_20: read.words(),
                        }
                    })
                    .collect()
            });
            let state = Capture(
                Read(&bytes(&r[0]["bytes"])).words(),
                Read(&bytes(&r[1]["bytes"])).words(),
                ids,
                body,
                orders,
            );
            if let Some(reason) = r[3]["needs"].as_str() {
                assert_eq!(reason, "0x1d406c0");
                assert!(checksum(&state).unwrap_err().contains(reason));
            } else {
                assert_eq!(checksum(&state), Ok(expected(&row["engine"])));
            }
        });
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
