//! Base98785 0x0c4, replay mode (+4 = 0) of 0x1ff1690. 0x1ff1430 hashes
//! eight u32 roots at 0x4020950, then 0x1ff89c0 -> 0x1ff75f0, then
//! 0x1ff61b0 -> 0x1ff5df0. The mode-gated streams are outside this word.
//! Object allocator (header 0x2fa7248, limit/capacity 0x41209a8/+4) has 42
//! slots per page, stride 0x60. All slots contribute +10:u32, +14/+16:u16.
//! Index < limit and tag >> 21 == index adds 0x1ff7a20: +18..+28:u32,
//! +2c:u16, +30:u32, presence byte for each of the buffers (+34,+40) and
//! (+48,+50), each present buffer's u32 length and bytes, and +58/+5c:u32.
//! Trailer order +0:u16, +8:u32, +c/+2/+e/+4/+10/+6/+12:u16.
//! Handle table at 0x4020990 hashes +10000c, +100004, +100000 (u32), then
//! indices 2..[+100004], including free entries: +0/+2/+4:u16, +6:u8,
//! virtual +68 when pointer +8 is non-null. +100008 is cleared as scratch.
//! Main-tree `Runtime` and `Objects` own VM memory, values, refs, and free
//! order. `Runtime::handle_table` exposes part of the metadata. Supply the
//! eight live roots, native allocators/generations and links, byte buffers,
//! and class-specific handle serializers. Use Field::Missing for unknown
//! virtual +68 bodies.
//! The observed +68 targets are 0xae8e30 (interned key), 0xae9330 (u64
//! +10, count +18, u32 array [+28]), 0xae92b0 (+10/+14/+11..+13 bytes,
//! +18..+20 dwords), 0xacf680 (+10:u32), 0xae8df0 (+10 link),
//! 0xa33050 (+10:u32, decoded pair +14, +1c/+20:u32), 0xacf640 and
//! 0xae8370 (empty), 0xae90e0 (+10/+14 dwords), 0xae92f0 (+10:16 bytes),
//! 0xae8260 (+10 link, +18 byte), 0xae8490 (+10 name key, +20 byte),
//! 0xae9270 (0xac5690 at +98, then +c0/+c4:u32, +c8:u8, +cc/+d0:u32),
//! and 0xa350e0 (0xac2720 from handle -120, including ordered region
//! shapes). Main-tree `region::Region` carries some shape geometry.

use hots_replay_core::sync_checksum::subsystems::{Child, Field, Input, Pool};

/// A 0x1ff5df0 slot. None is a proven null pointer at +8.
pub(super) type Handle<'a> = ([u16; 3], u8, Option<Field<'a>>);

/// 0x1ff1690 in replay mode. `objects` uses Child::VmObject for live slots.
pub(super) trait State {
    fn roots(&self) -> Result<[u32; 8], String>;
    fn objects(&self) -> Result<Pool<'_>, String>;
    fn handles(&self) -> Result<(u32, u32, &[Handle<'_>]), String>;
}

/// Return the replay word from 0x1ff1690.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    let roots = state.roots()?;
    let pool = Child::VmPool(&state.objects()?);
    let (at_10000c, at_100000, slots) = state.handles()?;
    if slots.len() > u16::MAX as usize - 1 {
        return Err("Galaxy handle table: needs 0x1ff5df0 valid slot count".into());
    }
    let handles = Child::VmHandles { at_10000c, at_100000, slots };
    Input::GalaxyVm(&roots, Field::Child(&pool), Field::Child(&handles))
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("Galaxy VM CRC: needs 0x{:x} live fields", rva.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormreplay::world_start::crcw_ec::tests::{bytes, expected, probe_pool, probe_rows, probe_slot, Read};

    struct Capture<'a> {
        roots: [u32; 8],
        pool: Pool<'a>,
        counters: [u32; 2],
        handles: Vec<Handle<'a>>,
    }

    impl State for Capture<'_> {
        /// 0x1ff1430.
        fn roots(&self) -> Result<[u32; 8], String> { Ok(self.roots) }
        /// 0x1ff75f0.
        fn objects(&self) -> Result<Pool<'_>, String> { Ok(Pool { slots: self.pool.slots, ..self.pool }) }
        /// 0x1ff5df0.
        fn handles(&self) -> Result<(u32, u32, &[Handle<'_>]), String> {
            Ok((self.counters[0], self.counters[1], &self.handles))
        }
    }

    /// Decode 0x1ff7a20 fixture bytes into VM object fields.
    fn object(data: &[u8]) -> Child<'_> {
        let mut read = Read(data);
        let header = read.words();
        let at_2c = read.short();
        let at_30 = read.word();
        let buffers = std::array::from_fn(|_| if read.byte() == 0 { &[][..] } else {
            let count = read.word() as usize;
            read.take(count)
        });
        let tail = read.words();
        assert!(read.0.is_empty());
        Child::VmObject { header, at_2c, at_30, buffers, tail }
    }

    /// 0x1ff1690 compares both indexed structures in full against X-ray.
    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_c4_probe() {
        probe_rows("0c4", |row| {
            let records = row["records"].as_array().unwrap();
            let data: Vec<_> = records.iter().map(|record| record["bytes"].as_str().map(|_| bytes(&record["bytes"]))).collect();
            let objects: Vec<_> = records.iter().zip(&data).map(|(r, data)| {
                (r["name"] == "vm_object").then(|| object(data.as_ref().unwrap()))
            }).collect();
            let mut slots = Vec::new();
            let mut handles: Vec<Handle<'_>> = Vec::new();
            let mut counters = [0; 2];
            let mut count = 0;
            for (i, record) in records.iter().enumerate() {
                match record["name"].as_str().unwrap() {
                    "slot" => slots.push(probe_slot(record,
                        objects.get(i + 1).and_then(Option::as_ref).map_or(Field::Missing(0x1ff7a20), Field::Child))),
                    "vm_object" => assert_eq!(Input::Objects(&[Field::Child(objects[i].as_ref().unwrap())])
                        .checksum().unwrap().1, expected(&record["engine"])),
                    "handle_header" => {
                        let [a, len, b] = Read(data[i].as_ref().unwrap()).words();
                        counters = [a, b];
                        count = len;
                    }
                    "handle_slot" => {
                        let mut read = Read(data[i].as_ref().unwrap());
                        handles.push(([read.short(), read.short(), read.short()], read.byte(), None));
                    }
                    "handle_object" => {
                        let field = if let Some(data) = &data[i] {
                            assert_eq!(!hots_replay_core::sync_checksum::crc_bytes(!0, data), expected(&record["engine"]));
                            Field::Bytes(data)
                        } else {
                            Field::Missing(u32::from_str_radix(record["serializer"].as_str().unwrap(), 16).unwrap())
                        };
                        handles.last_mut().unwrap().2 = Some(field);
                    }
                    _ => {}
                }
            }
            assert_eq!(count as usize, handles.len() + 2);
            let pool = probe_pool(records, &slots);
            let state = Capture { roots: Read(data[0].as_ref().unwrap()).words(), pool, counters, handles };
            if row["recomputed"].is_null() {
                assert!(checksum(&state).unwrap_err().contains("0x"));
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
