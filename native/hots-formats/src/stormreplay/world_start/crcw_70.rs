//! Base98785 0x070, 0xa1bbd0 -> 0xa18aa0 in head-first order from [0x35d1c28].
//! Next is +8, node object is link minus [link+10]. Bit 0 ends the list, bit 1
//! follows through 0xa20590. There is no count, free-slot data or terminator.
//! Each node hashes +0 and +4 (u16), 0x686820 locations at +58/+80/+a8/+d0/
//! +f8/+120/+148, u32s +170/+174/+178, then `EffectTail` through +27c.
//! A location hashes +0 tag, +8 resolved unit-type index and low five bits,
//! +10 decoded xyz (0x6869c0), two sign-extended fields of +1c, +20 u16,
//! and +22 byte. +1e0 in the tail is the count of IDs at [node+1f0].
//! Main-tree `replay_effects::EffectNode` has the effect link, `Context`,
//! and parent. `Location` and retained `PersistentPool` bindings can
//! supply some locations. The main tree needs a retained ordered live node
//! list, location revisions, and the per-node header and tail.

use hots_replay_core::sync_checksum::subsystems::{Child, EffectLocation, EffectTail, Field, Input};

/// 0xa18aa0; unknown locations or tails are represented by Field::Missing.
pub(super) struct Node<'a> {
    pub ids: [u16; 2],
    pub locations: [Option<EffectLocation>; 7],
    pub at_170: [u32; 3],
    pub tail: Option<EffectTail<'a>>,
}

/// 0xa1bbd0 takes all retained nodes in traversal order.
pub(super) trait State {
    fn nodes(&self) -> Result<&[Node<'_>], String>;
}

/// Return the replay word from 0xa1bbd0.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    let nodes = state.nodes()?;
    let locations: Vec<_> = nodes
        .iter()
        .map(|node| std::array::from_fn::<_, 7, _>(|i| node.locations[i].as_ref().map(Child::Location)))
        .collect();
    let tails: Vec<_> = nodes.iter().map(|node| node.tail.as_ref().map(Child::EffectTail)).collect();
    let records: Vec<_> = nodes.iter().zip(&locations).enumerate().map(|(i, (node, loc))| Child::Object {
        ids: node.ids,
        sections: std::array::from_fn(|i| loc[i].as_ref().map_or(Field::Missing(0x686820), Field::Child)),
        at_170: node.at_170,
        rest: tails[i].as_ref().map_or(Field::Missing(0xa18aa0), Field::Child),
    }).collect();
    let fields: Vec<_> = records.iter().map(Field::Child).collect();
    Input::Objects(&fields)
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("effect node CRC: needs 0x{:x} live fields", rva.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormreplay::world_start::crcw_ec::tests::{bytes, expected, probe_rows, Read};

    struct Nodes<'a>(&'a [Node<'a>]);

    impl State for Nodes<'_> {
        /// 0xa1bbd0 live intrusive-list order.
        fn nodes(&self) -> Result<&[Node<'_>], String> { Ok(self.0) }
    }

    /// 0x686820, from the independently reconstructed probe bytes.
    fn location(read: &mut Read<'_>) -> EffectLocation {
        let tag = read.word();
        let index = read.short();
        let link_player = read.byte();
        let xyz = read.words::<3>().map(|v| v as i32);
        let low = read.word();
        let high = read.word();
        EffectLocation {
            tag, unit_link: (index != u16::MAX).then_some(index), link_player, xyz,
            packed_facing: (low & 0x03ff_ffff) | (high << 26),
            flags: read.short(), at_22: read.byte(),
        }
    }

    /// Compare 0x686820, 0xa18aa0 and 0xa1bbd0 against live probe records.
    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_70_probe() {
        probe_rows("070", |row| {
            let records = row["records"].as_array().unwrap();
            let data: Vec<_> = records.iter().map(|record| bytes(&record["bytes"])).collect();
            let mut lists = Vec::new();
            let mut readers = Vec::new();
            for raw in &data {
                let mut read = Read(raw);
                let ids = [read.short(), read.short()];
                let locations = std::array::from_fn(|_| Some(location(&mut read)));
                let at_170 = read.words();
                let at_190 = read.take(4).try_into().unwrap();
                let links = std::array::from_fn(|_| {
                    let id = read.short();
                    (id != u16::MAX).then_some(id)
                });
                let at_1a8 = read.word();
                let mask = read.words();
                let at_1bc = read.words();
                let at_1d8 = std::array::from_fn(|_| read.short());
                let at_1de = read.take(2).try_into().unwrap();
                let count = read.word();
                lists.push((0..count).map(|_| read.word()).collect::<Vec<_>>());
                readers.push((ids, locations, at_170, at_190, links, at_1a8, mask, at_1bc, at_1d8, at_1de, read));
            }
            let mut nodes = Vec::new();
            for ((ids, locations, at_170, at_190, links, at_1a8, mask, at_1bc, at_1d8, at_1de, mut read), ids_tail)
                in readers.into_iter().zip(&lists)
            {
                let tail = EffectTail {
                    at_190, links, at_1a8, mask, at_1bc, at_1d8, at_1de, ids: ids_tail,
                    at_200: read.words(), vectors: std::array::from_fn(|_| read.words()),
                    at_250: read.word(), at_258: std::array::from_fn(|_| read.short()),
                    at_264: { let [b, a, c, d] = *<&[u8; 4]>::try_from(read.take(4)).unwrap(); [a, b, c, d] },
                    at_268: read.words(), at_27c: read.words(),
                };
                assert!(read.0.is_empty());
                nodes.push(Node { ids, locations, at_170, tail: Some(tail) });
            }
            for (record, node) in records.iter().zip(&nodes) {
                assert_eq!(checksum(&Nodes(std::slice::from_ref(node))), Ok(expected(&record["engine"])));
                for (location, engine) in node.locations.iter().zip(record["location_engine"].as_array().unwrap()) {
                    let loc = Child::Location(location.as_ref().unwrap());
                    assert_eq!(Input::Objects(&[Field::Child(&loc)]).checksum().unwrap().1, expected(engine));
                }
            }
            assert_eq!(checksum(&Nodes(&nodes)), Ok(expected(&row["xray"])));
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
