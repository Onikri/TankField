//! Base98785 0x068, 0xa94bd0 -> 0xa93b30 ([0x2f715c8]) -> 0xa94e10.
//! Limit/capacity 0x364f670/+4, eight slots per page, stride 0x164. Every
//! slot hashes its +10:u32, +14/+16:u16. Live means index < limit and
//! tag >> 18 == index. 0x201d800 and 0x5edb50 add the resolved Behavior
//! link u16, then the virtual at vtable +118 hashes the class body. The
//! hasher clears bit 2 of slot +78 after that call.
//! Trailer is +0:u16, +8:u32, +c/+2/+e/+4/+10/+6/+12:u16.
//! 0xa94e10 hashes count [0x2f715a0], then 16 lists per group starting at
//! [0x2f715b0], stride 0x10, heads and next links +8. It resolves marked
//! links via 0xa9aee0, hashes each object's +10 tag and a trailing zero
//! u32 per list. The outer count includes empty groups.
//! Main-tree `UnitPool` and `Unit` retain behaviors and buff stacks, but
//! need the shared behavior slot history and group lists. Pass
//! `Child::Behavior` with resolved catalog and `Field::Buff` for 0xc1db10
//! where its exact 0xc11500 stacks and 0xb770f0 lists are available.
//! Other observed +118 targets all start at 0xa93f90. 0xc3ad40 adds the
//! +b8 link, +c0/+c4 dwords, +ca/+c8 shorts. 0xb1da30 adds +b8..+c0
//! dwords. 0xb1dcb0 adds +c8..+d8 dwords, +e0 count and pairs at [+f0].
//! 0xb1dc70 adds +c0 low byte, that count of inline +c8 dwords, +e8
//! count and dwords at [+f8], then +110:u32. 0xb1d9f0 adds count at
//! +c0 and inline pairs at +c4, then +e4:u32. 0xc37ce0 adds +b8/+bc,
//! count at +c8, that many 7-dword records at [+d8], +e0..+f4 dwords,
//! then the presence byte for [+f8].

use hots_replay_core::sync_checksum::subsystems::{Input, Pool};

/// 0xa93b30 and 0xa94e10, with native slot and linked-list order.
pub(super) trait State {
    fn behaviors(&self) -> Result<Pool<'_>, String>;
    fn player_lists(&self) -> Result<&[[&[u32]; 16]], String>;
}

/// Return the replay word from 0xa94bd0.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    Input::Pool68(&state.behaviors()?, state.player_lists()?)
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("behavior pool CRC: needs 0x{:x} live fields", rva.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormreplay::world_start::crcw_ec::tests::{bytes, expected, probe_lists, probe_pool, probe_rows, probe_slot};
    use hots_replay_core::sync_checksum::{crc_bytes, subsystems::Field};

    struct Capture<'a>(Pool<'a>, Vec<[&'a [u32]; 16]>);

    impl State for Capture<'_> {
        /// 0xa93b30.
        fn behaviors(&self) -> Result<Pool<'_>, String> { Ok(Pool { slots: self.0.slots, ..self.0 }) }
        /// 0xa94e10.
        fn player_lists(&self) -> Result<&[[&[u32]; 16]], String> { Ok(&self.1) }
    }

    /// 0xa94bd0 compares every visited slot and ordered player list.
    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_68_probe() {
        probe_rows("068", |row| {
            let records = row["records"].as_array().unwrap();
            let data: Vec<_> = records.iter().enumerate().map(|(i, r)| {
                if r["name"] != "slot" || records.get(i + 1).is_none_or(|r| r["name"] != "behavior_link") {
                    return None;
                }
                let mut payload = bytes(&records[i + 1]["bytes"]);
                let record = &records[i + 2];
                let body = record["bytes"].as_str().map(|_| bytes(&record["bytes"]))?;
                assert_eq!(!crc_bytes(!0, &body), expected(&record["engine"]));
                payload.extend(body);
                Some(payload)
            }).collect();
            let slots: Vec<_> = records.iter().zip(&data).filter(|(r, _)| r["name"] == "slot")
                .map(|(r, data)| probe_slot(r, data.as_deref().map_or(Field::Missing(0xa93b30), Field::Bytes)))
                .collect();
            let lists = probe_lists(records);
            let state = Capture(probe_pool(records, &slots),
                                lists.iter().map(|group| std::array::from_fn(|i| group[i].as_slice())).collect());
            if row["recomputed"].is_null() {
                assert!(checksum(&state).unwrap_err().contains("0xa93b30"));
            } else {
                assert_eq!(checksum(&state), Ok(expected(&row["xray"])));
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
