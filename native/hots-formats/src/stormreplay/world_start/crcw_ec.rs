//! Base98785 0x0ec, 0x9f0090 -> 0x9ef210 -> 0x9ef5c0, 0x1a81a10, 0x5ed190.
//! Three dwords at [0x2f6fb80]+0/+4/+18 precede the head-first list (+10, next +8).
//! 0x9f0ea0 skips tagged links, bit 0 ends traversal. Deleted nodes never contribute.
//! Main-tree `Transmissions` owns the header and nodes, and `Source` / `Send`
//! supply most fields. `ReplayNativeWorld::transmission_sound` needs the live
//! `ScriptCatalog::link_order` Sound index after player replacement (0x201be80
//! -> 0x5f3470 -> 0x5dc9a0, then 0x201be40 -> 0x5e1710), or a proven null.
//! 0x5ed190 hashes the u16 at link +40. An unresolved real sound must be an error.

use hots_replay_core::sync_checksum::{crc_bytes, crc_words};

/// 0x9ef5c0 copies the source into the node at +18. Offsets here are source-relative.
pub(super) struct Source<'a> {
    pub kind_and_tag: [u32; 2],          // +0, +4
    pub links: [u16; 2],                 // +8, +10 (0xffff for a resolved null)
    pub normalized_name: &'a [u8],       // +18, converted by 0x280b20 before 0x2830a0
    pub flags: u32,                      // +138
    pub anim_props: &'a [u16],           // count +148, inline at +150
}

/// 0x9ef210, in feed order after the two node dwords.
pub(super) struct Transmission<'a> {
    pub id: u32,                         // +10
    pub audience: u32,                   // +14
    pub source: Source<'a>,              // +18
    pub target: u32,                     // +178
    pub portrait_actor: u16,             // +180, resolved index
    pub portrait_anim_props: &'a [u16],   // +188, 0x1a81a10
    pub sound_link: Option<u16>,         // +1a8, Some(0xffff) means known null
    pub at_1b0: u16,
    pub duration: [u32; 2],              // +1d8, +1dc
    pub at_1e0: u16,
    pub players: [u8; 2],                // +1e2, +1e3
    pub masks_and_offset: [u32; 4],      // +1e4, +1e8, +1ec, +1f0
}

/// 0x9f0090, with nodes supplied in traversal order.
pub(super) trait State {
    fn transmission_header(&self) -> Result<[u32; 3], String>;
    fn transmissions(&self) -> Result<&[Transmission<'_>], String>;
}

/// 0x9ef5c0 and 0x1a81a10 feed the count low byte and the inline shorts.
fn props(mut crc: u32, values: &[u16]) -> u32 {
    crc = crc_bytes(crc, &[values.len() as u8]);
    for value in values {
        crc = crc_bytes(crc, &value.to_le_bytes());
    }
    crc
}

/// Feed one 0x9ef210 record into an unfinalized CRC.
fn node_crc(mut crc: u32, node: &Transmission<'_>) -> Result<u32, String> {
    let sound = node.sound_link.ok_or_else(|| {
        format!("transmission {}: needs 0x5ed190 resolved Sound link index", node.id)
    })?;
    let source = &node.source;
    crc = crc_words(crc, &[node.id, node.audience]);
    crc = crc_words(crc, &source.kind_and_tag);
    for link in source.links {
        crc = crc_bytes(crc, &link.to_le_bytes());
    }
    crc = crc_words(crc, &[super::data_table::key_hash(source.normalized_name), source.flags]);
    crc = props(crc, source.anim_props);
    crc = crc_words(crc, &[node.target]);
    crc = crc_bytes(crc, &node.portrait_actor.to_le_bytes());
    crc = props(crc, node.portrait_anim_props);
    crc = crc_bytes(crc, &sound.to_le_bytes());
    crc = crc_bytes(crc, &node.at_1b0.to_le_bytes());
    crc = crc_words(crc, &node.duration);
    crc = crc_bytes(crc, &node.at_1e0.to_le_bytes());
    crc = crc_bytes(crc, &node.players);
    Ok(crc_words(crc, &node.masks_and_offset))
}

/// Return the replay word from 0x9f0090.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    let header = state.transmission_header()?;
    let nodes = state.transmissions()?;
    if header[1] as usize != nodes.len() {
        return Err("transmission count: needs 0x9f0090 complete live node list".into());
    }
    let mut crc = crc_words(!0, &header);
    for node in nodes {
        crc = node_crc(crc, node)?;
    }
    Ok(!crc)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::Value;
    use std::{fs::File, io::{BufRead, BufReader}};

    /// Decode fixture bytes captured from Base98785 0x9708a0 children.
    pub(crate) fn bytes(value: &Value) -> Vec<u8> {
        let hex = value.as_str().unwrap();
        (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
    }

    pub(crate) struct Read<'a>(pub &'a [u8]);

    impl<'a> Read<'a> {
        /// Read one field of a probe record from a 0x9708a0 child.
        pub(crate) fn take(&mut self, n: usize) -> &'a [u8] {
            let (field, rest) = self.0.split_at(n);
            self.0 = rest;
            field
        }

        /// Read a u32 from a 0x9708a0 child.
        pub(crate) fn word(&mut self) -> u32 {
            u32::from_le_bytes(self.take(4).try_into().unwrap())
        }

        /// Read a u16 from a 0x9708a0 child.
        pub(crate) fn short(&mut self) -> u16 {
            u16::from_le_bytes(self.take(2).try_into().unwrap())
        }

        /// Read an array of u32s from a 0x9708a0 child.
        pub(crate) fn words<const N: usize>(&mut self) -> [u32; N] {
            std::array::from_fn(|_| self.word())
        }

        /// Read a byte from a 0x9708a0 child.
        pub(crate) fn byte(&mut self) -> u8 {
            self.take(1)[0]
        }
    }

    /// 0x9708a0. Read only the requested word from each probe trace.
    pub(crate) fn probe_rows(word: &str, mut check: impl FnMut(&Value)) {
        let paths = std::env::var_os("TANK_CRCW_INPUTS").expect("set TANK_CRCW_INPUTS");
        let mut count = 0;
        for path in std::env::split_paths(&paths) {
            for line in BufReader::new(File::open(path).unwrap()).lines() {
                let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
                if row["word"] == word {
                    assert_eq!(row["engine"], row["xray"], "0x{word} loop {}", row["loop"]);
                    check(&row);
                    count += 1;
                }
            }
        }
        assert!(count > 0, "missing 0x{word} fixtures");
    }

    /// Engine CRC for a 0x9708a0 probe record or word.
    pub(crate) fn expected(value: &Value) -> u32 {
        u32::from_str_radix(value.as_str().unwrap(), 16).unwrap()
    }

    struct List<'a>([u32; 3], Vec<Transmission<'a>>);

    impl State for List<'_> {
        /// 0x9f0090.
        fn transmission_header(&self) -> Result<[u32; 3], String> { Ok(self.0) }
        /// 0x9ef210.
        fn transmissions(&self) -> Result<&[Transmission<'_>], String> { Ok(&self.1) }
    }

    /// 0x9f0090 and 0x5ed190, eternal loops 765 and 766.
    #[test]
    fn crcw_ec_live_sound() {
        let node = Transmission {
            id: 1, audience: 8,
            source: Source { kind_and_tag: [0, 0x4600_0001], links: [u16::MAX; 2],
                             normalized_name: b"", flags: 4, anim_props: &[] },
            target: 0x10000, portrait_actor: u16::MAX, portrait_anim_props: &[138],
            sound_link: Some(26741), at_1b0: u16::MAX, duration: [0, 1],
            at_1e0: 0, players: [3, 0xff], masks_and_offset: [0, u32::MAX, 0, 0],
        };
        let mut list = List([2, 1, 0], vec![node]);
        assert_eq!(checksum(&list), Ok(0x02d66ae7));
        list.1[0].sound_link = None;
        assert!(checksum(&list).unwrap_err().contains("0x5ed190"));
    }

    /// Compare the 0x9ef210 record and 0x9f0090 word to native probe outputs.
    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_ec_probe() {
        probe_rows("0ec", |row| {
            let records = row["records"].as_array().unwrap();
            let header = Read(&bytes(&records[0]["bytes"])).words();
            for record in &records[1..] {
                let data = bytes(&record["bytes"]);
                let mut read = Read(&data);
                let [id, audience] = read.words();
                let kind_and_tag = read.words();
                let links = [read.short(), read.short()];
                assert_eq!(read.word(), super::super::data_table::key_hash(b""));
                let flags = read.word();
                let n = read.byte();
                let source_props: Vec<_> = (0..n).map(|_| read.short()).collect();
                let target = read.word();
                let portrait_actor = read.short();
                let n = read.byte();
                let portrait_props: Vec<_> = (0..n).map(|_| read.short()).collect();
                let sound_link = Some(read.short());
                let node = Transmission {
                    id, audience,
                    source: Source { kind_and_tag, links, normalized_name: b"", flags, anim_props: &source_props },
                    target, portrait_actor, portrait_anim_props: &portrait_props, sound_link,
                    at_1b0: read.short(), duration: read.words(), at_1e0: read.short(),
                    players: [read.byte(), read.byte()], masks_and_offset: read.words(),
                };
                assert!(read.0.is_empty());
                assert_eq!(!node_crc(!0, &node).unwrap(), expected(&record["engine"]));
                let single = List(header, vec![node]);
                assert_eq!(checksum(&single), Ok(expected(&row["xray"])));
            }
            if records.len() == 1 {
                assert_eq!(checksum(&List(header, Vec::new())), Ok(expected(&row["xray"])));
            }
        });
    }

    use hots_replay_core::sync_checksum::subsystems::{Field, Pool, Slot};

    /// Decode fixture metadata shared by 0xa8b360, 0x1ff75f0, 0xa93b30 and 0xb683a0.
    pub(crate) fn probe_pool<'a>(records: &[Value], slots: &'a [Slot<'a>]) -> Pool<'a> {
        let header = records.iter().find(|r| r["name"] == "pool_header").unwrap();
        let trailer = records.iter().find(|r| r["name"] == "pool_trailer").unwrap();
        let [limit, capacity] = Read(&bytes(&header["bytes"])).words();
        assert_eq!(capacity as usize, slots.len());
        let data = bytes(&trailer["bytes"]);
        let mut read = Read(&data);
        let first = read.short();
        let count = read.word();
        let last = read.short();
        let (mut head, mut tail) = ([first; 4], [last; 4]);
        for i in 1..4 {
            head[i] = read.short();
            tail[i] = read.short();
        }
        Pool { limit, slots, head, tail, count }
    }

    /// Decode the fixed record written for every visited allocator slot.
    pub(crate) fn probe_slot<'a>(record: &Value, payload: Field<'a>) -> Slot<'a> {
        let data = bytes(&record["bytes"]);
        let mut read = Read(&data);
        Slot { tag: read.word(), links: [read.short(), read.short()], payload }
    }

    /// Decode 0xa94e10 or 0xb6cb80 ordered lists with zero terminators.
    pub(crate) fn probe_lists(records: &[Value]) -> Vec<[Vec<u32>; 16]> {
        records.iter().filter(|r| r["name"] == "player_lists").map(|record| {
            let data = bytes(&record["bytes"]);
            let mut read = Read(&data);
            std::array::from_fn(|i| {
                let count = record["lengths"][i].as_u64().unwrap();
                let tags = (0..count).map(|_| read.word()).collect();
                assert_eq!(read.word(), 0);
                tags
            })
        }).collect()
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
