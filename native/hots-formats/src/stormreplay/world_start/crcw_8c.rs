//! Base98785 0x08c, 0xb6db80 -> 0xb683a0 -> 0xb687d0, then 0xb6cb80.
//! Pool header at 0x2f3d470, u32 limit/capacity at 0x34f02c0/+4. Sixteen
//! slots per page, stride 0x2f0; every slot contributes +10:u32 and
//! +14/+16:u16. Live means index < limit and tag >> 22 == index.
//! The live record writes 0x2019e00 tagged Unit links at +18/+20, +28..+44
//! bytes, +46..+5f bytes, then `UnitTail` (0xb6ce70 decoded pairs,
//! +a8 location, +d8/+e0 decoded points, 0xb770f0 lists and the other
//! children in native order). Pool trailer is +0:u16, +8:u32, then
//! +c/+2/+e/+4/+10/+6/+12:u16.
//! Group count at 0x2f3d458, list array [0x2f3d468], 16 lists per group,
//! stride 0x10, head +8. 0xb6e0d0 resolves marked links. Each member
//! contributes its +10 tag, each list a zero u32 terminator.
//! Main-tree `UnitPool`/`UnitSlot` retain allocation, and `Unit` and
//! `unit_motion::Motion` carry unit fields and movement. Supply allocator
//! links by slot, both tagged links, the active unit fields and every
//! child in `UnitTail`, plus the live player lists in bucket order.

use hots_replay_core::sync_checksum::subsystems::{Input, Pool};

/// 0xb683a0 and 0xb6cb80. Live payloads use Child::Unit and Field::UnitTail.
pub(super) trait State {
    fn units(&self) -> Result<Pool<'_>, String>;
    fn player_lists(&self) -> Result<&[[&[u32]; 16]], String>;
}

/// Return the replay word from 0xb6db80.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    Input::Units(&state.units()?, state.player_lists()?)
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("CUnit pool CRC: needs 0x{:x} live fields", rva.0))
}

#[cfg(test)]
mod tests {
    use super::super::crcw_ec::tests::{
        bytes, expected, probe_lists, probe_pool, probe_rows, probe_slot,
    };
    use super::*;
    use hots_replay_core::sync_checksum::{crc_bytes, subsystems::Field};
    struct Capture<'a>(Pool<'a>, Vec<[&'a [u32]; 16]>);
    impl State for Capture<'_> {
        fn units(&self) -> Result<Pool<'_>, String> {
            Ok(Pool {
                slots: self.0.slots,
                ..self.0
            })
        }
        fn player_lists(&self) -> Result<&[[&[u32]; 16]], String> {
            Ok(&self.1)
        }
    }

    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_8c_probe() {
        probe_rows("08c", |row| {
            let r = row["records"].as_array().unwrap();
            let mut incomplete = false;
            let data: Vec<_> = r
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot["name"] == "slot")
                .map(|(i, slot)| {
                    let unit = &r[i + 1];
                    if unit["name"] != "unit" {
                        return (slot, None);
                    }
                    assert_eq!(unit["index"], slot["index"]);
                    let raw = bytes(&unit["raw"]);
                    let prefix = bytes(&unit["prefix"]);
                    assert_eq!(&prefix[6..35], &raw[0x28..0x45]);
                    assert_eq!(&prefix[35..], &raw[0x46..0x60]);
                    for j in 0..2 {
                        assert_eq!(
                            !crc_bytes(!0, &prefix[j * 3..j * 3 + 3]),
                            expected(&unit["link_engine"][j])
                        );
                    }
                    if unit["bytes"].is_null() {
                        assert_eq!(unit["needs"], "0xb687d0");
                        incomplete = true;
                        return (slot, None);
                    }
                    (slot, Some(bytes(&unit["bytes"])))
                })
                .collect();
            let slots: Vec<_> = data
                .iter()
                .map(|(slot, body)| {
                    probe_slot(
                        slot,
                        body.as_deref()
                            .map_or(Field::Missing(0xb687d0), Field::Bytes),
                    )
                })
                .collect();
            let lists = probe_lists(r);
            let state = Capture(
                probe_pool(r, &slots),
                lists
                    .iter()
                    .map(|group| std::array::from_fn(|i| group[i].as_slice()))
                    .collect(),
            );
            if incomplete {
                assert!(checksum(&state).unwrap_err().contains("0xb687d0"));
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
