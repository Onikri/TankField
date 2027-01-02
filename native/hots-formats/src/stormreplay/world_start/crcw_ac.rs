//! Base98785 0x0ac, 0xa8d320 -> 0xa8b360([0x2f71510]) -> 0xa8b790.
//! u32 limit and capacity at 0x364f210/+4. Eleven slots per page, stride 0x170.
//! Every slot contributes its +0 u32 tag and +4/+6 u16 links, including free
//! and retired slots. Only index < limit and tag >> 22 == index has a body.
//! Pool trailer offsets and widths are +0:u16, +8:u32, then +c,+2,+e,+4,
//! +10,+6,+12:u16. The two 0xa362f0 children write the low byte of virtual
//! +20 (0xff for null) and then virtual +18 for a live object.
//! `TriggerEntry` owns the 0xa8b790 field order (+8/+c, +10/+18, +20,
//! +28 via 0xa8bbf0, +78 via 0x9f5e60, +f8 via 0x9f6730, +130 via
//! 0xbf7740, +124, +138..+168). Supply resolved catalog and DataTable
//! entries in engine order, with Field::Missing for unknown virtual bodies.
//! Main-tree `Runtime` has the scheduler, callers, and DataTables. Its
//! `crc_trigger_pools::execution_pool` only models the pristine header.
//! Supply the live allocator history from 0xa8d560 / 0xa8e020 and current
//! execution records, including any recyclable slot links.

use hots_replay_core::sync_checksum::subsystems::{Field, Input, Pool, Slot, TriggerEntry};

/// 0xa8b360 metadata and 0xa8b790 live entries by slot index.
pub(super) trait State {
    fn pool(&self) -> Result<Pool<'_>, String>;
    fn entry(&self, index: usize) -> Result<Option<TriggerEntry<'_>>, String>;
}

/// Return the replay word from 0xa8d320.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    let mut pool = state.pool()?;
    let mut entries = Vec::with_capacity(pool.slots.len());
    for (i, slot) in pool.slots.iter().enumerate() {
        entries.push(if i < pool.limit as usize && slot.tag >> 22 == i as u32 {
            Some(state.entry(i)?.ok_or_else(|| format!("execution slot {i}: needs 0xa8b790 live entry"))?)
        } else {
            None
        });
    }
    let slots: Vec<_> = pool.slots.iter().zip(&entries).map(|(slot, entry)| Slot {
        tag: slot.tag,
        links: slot.links,
        payload: entry.as_ref().map_or(Field::Missing(0xa8b790), Field::TriggerEntry),
    }).collect();
    pool.slots = &slots;
    Input::PoolAc(&pool).checksum().map(|(_, word)| word)
        .map_err(|rva| format!("execution pool CRC: needs 0x{:x} live fields", rva.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormreplay::world_start::crcw_ec::tests::{bytes, expected, probe_pool, probe_rows, probe_slot, Read};
    use hots_replay_core::sync_checksum::subsystems::{DataEntry, DataTable};
    use serde_json::Value;

    struct Capture<'a> {
        pool: Pool<'a>,
        payloads: Vec<Option<(usize, Vec<u8>)>>,
        tables: Vec<Option<(u32, Vec<DataEntry>)>>,
    }

    impl State for Capture<'_> {
        /// 0xa8b360.
        fn pool(&self) -> Result<Pool<'_>, String> {
            Ok(Pool { slots: self.pool.slots, ..self.pool })
        }

        /// Decode one 0xa8b790 fixture into typed fields.
        fn entry(&self, index: usize) -> Result<Option<TriggerEntry<'_>>, String> {
            let Some((a, data)) = &self.payloads[index] else { return Ok(None) };
            let mut read = Read(data);
            let header = read.words();
            let first = read.take(*a);
            let b = read.byte() as usize;
            let objects = [Field::Bytes(first), Field::Bytes(read.take(b))];
            let flags = read.word();
            let at_28 = [read.byte(), read.byte()];
            let at_30 = read.words();
            let link = read.short();
            let at_50 = read.words();
            let at_74 = read.short();
            let mut at_78: [u32; 32] = read.words();
            at_78.swap(28, 29);
            let at_f8 = read.words();
            let table = self.tables[index].as_ref().map(|(buckets, entries)| DataTable {
                buckets: *buckets, entries,
            });
            let at_124 = read.words();
            let at_138 = read.words();
            assert!(read.0.is_empty());
            Ok(Some(TriggerEntry { header, objects, flags, at_28, at_30,
                link: (link != u16::MAX).then_some(link), at_50, at_74, at_78, at_f8, at_124, table, at_138 }))
        }
    }

    /// Read native 0xbf7740 bytes as a typed fixture.
    fn table(data: &[u8]) -> Option<(u32, Vec<DataEntry>)> {
        let mut read = Read(data);
        if read.word() == 0 { return None }
        let buckets = read.word();
        let count = read.word();
        let entries = (0..count).map(|_| DataEntry {
            key_hash: (read.byte() != 0).then(|| read.word()),
            kind: read.byte(), managed: read.word(), value: read.word(),
        }).collect();
        assert!(read.0.is_empty());
        Some((buckets, entries))
    }

    /// 0xa8d320, comparing records and the final pool against X-ray.
    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_ac_probe() {
        probe_rows("0ac", |row| {
            let records = row["records"].as_array().unwrap();
            let slots: Vec<_> = records.iter().filter(|r| r["name"] == "slot")
                .map(|r| probe_slot(r, Field::Missing(0xa8b790))).collect();
            let mut state = Capture {
                pool: probe_pool(records, &slots),
                payloads: vec![None; slots.len()],
                tables: (0..slots.len()).map(|_| None).collect(),
            };
            for r in records.iter().filter(|r| r["name"] == "entry") {
                if r["bytes"] == Value::Null { continue }
                let index = r["index"].as_u64().unwrap() as usize;
                let table_data = bytes(&r["table"]);
                let a = bytes(&r["objects"][0]["bytes"]).len();
                let b = bytes(&r["objects"][1]["bytes"]).len();
                let data = bytes(&r["bytes"]);
                let split = data.len() - table_data.len() - 64;
                let mut fields = data[..8 + a].to_vec();
                fields.push(b.try_into().unwrap());
                fields.extend(&data[8 + a..split]);
                fields.extend(&data[split + table_data.len()..]);
                state.payloads[index] = Some((a, fields));
                state.tables[index] = table(&table_data);
                let entry = state.entry(index).unwrap().unwrap();
                assert_eq!(Input::Objects(&[Field::TriggerEntry(&entry)]).checksum().unwrap().1, expected(&r["engine"]));
            }
            if row["recomputed"].is_null() {
                assert!(checksum(&state).unwrap_err().contains("0xa8b790"));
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
