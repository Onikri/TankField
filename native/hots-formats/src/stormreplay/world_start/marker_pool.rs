//! The marker record pool (Base98785 `0x2f72c00`, CRC word `+0xbc`, hasher `0x970280`; map in
//! `docs/handover/abil-effect-target.md`).
//!
//! A bitmap pool of 0x40-byte records: `+0x24` the live records, `+0x40` the allocations ever made, `+0x44` the
//! next free slot, `+0x48` the slots in use from the front (`max(+0x48, +0x24)`), `+0x58` the live bitmap. A free
//! slot keeps the index of the next free one in its first word.
//!
//! - `0xb6e570` allocates the slot `+0x44` (a fresh slot at the end moves `+0x44` on by one, a reused one takes the
//!   link it kept), zeroes the record (`0x305870` -> `0x1a28750`) and sets its bit.
//! - `0x978650` frees a record: its first word takes `+0x44`, `+0x44` the slot, the bit is cleared, `+0x24 - 1`.
//! - A record `R`: `+0` holders A (`0xbf93b0`), `+2` holders B (`0xbf9410`), `+8` a location, `+0x30` an `SMarker`
//!   (`Duration`, `Count`, `MatchFlags`, `MismatchFlags`, the `Link` string object). The record is freed when both
//!   holder counts reach zero.
//! - `0xb6e740(unit, marker)` (no record without match and mismatch flags): the location of `0x63ef50(unit)`
//!   (`0x641830`: the unit's tag, link, encoded point with its height, facing with the player in the top six bits),
//!   copied by `0x645c50` with the flags `0x6f` (`0xf & 0xfe6f | 0x60`) and byte `+0x22` 0.
//!
//! Hash `0x970280`: `+0x48`, the bitmap words, per slot the free link or `0xb6e2f0(R)` (holders A and B,
//! `0x686820(R + 8)`, `0x5f6d60(R + 0x30)`: `Duration`, `Count`, the two flag bytes, `0x2d2fa0` the link's presence
//! byte and its interned hash), then `+0x24`, `+0x40`, `+0x44`.
//!
//! Reference (`w31longe` crc inputs, eternal): `[+0x48, +0x24, +0x40, +0x44]` 753 `[0, 0, 0, 0]`, 754 `[1, 1, 1, 1]`;
//! the word of 754 (Zagara's cast order) matches.

use hots_replay_core::sync_checksum::subsystems::{BitmapPool, Field, Input};

/// The `SMarker` of a catalog entry (schema `Duration +0`, `Count +4`, `MatchFlags +6`, `MismatchFlags +7`,
/// `Link +8`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Marker {
    pub duration: u32,
    pub count: u16,
    pub match_flags: u8,
    pub mismatch_flags: u8,
    /// The interned hash (`+0x10` of the string object) of the link, `None` for an empty link.
    pub link_hash: Option<u32>,
}

impl Marker {
    /// The `Marker` (`SMarker`: schema `Duration +0`, `Count +4`, `MatchFlags +6`, `MismatchFlags +7`, `Link +8`)
    /// of catalog entry `family/id` through its parents, the class defaults and the struct default `<SMarker>`;
    /// the link's tokens are the entry's (`Abil/##id##`).
    pub(super) fn read(catalog: &super::ScriptCatalog, family: &str, id: &str) -> Result<Self, String> {
        let entries = super::catalog_index_enums_generated::ENUM_ENTRIES;
        let start = entries.partition_point(|&(e, _, _)| e < "EMarkerMatch");
        let mut flags = [0u8; 2];
        for (array, bits) in ["MatchFlags", "MismatchFlags"].into_iter().zip(&mut flags) {
            for &(_, bit, name) in entries[start..].iter().take_while(|&&(e, _, _)| e == "EMarkerMatch") {
                if !(0..8).contains(&bit) {
                    continue;
                }
                match catalog.get(family, id, &format!("Marker.{array}[{name}]"))? {
                    "0" => {}
                    "1" => *bits |= 1 << bit,
                    other => return Err(format!("{family} {id} Marker.{array}[{name}] = {other:?}")),
                }
            }
        }
        let count = catalog.get(family, id, "Marker.Count")?;
        let count = if count.is_empty() { 0 } else { count.parse().map_err(|_| format!("{family} {id} Marker.Count = {count:?}"))? };
        let duration = catalog.get(family, id, "Marker.Duration")?;
        let duration = hots_replay_core::catalog_value::game_time(duration)
            .ok_or_else(|| format!("{family} {id} Marker.Duration = {duration:?}"))?;
        let link = catalog.substitute_tokens(family, id, catalog.get(family, id, "Marker.Link")?);
        Ok(Self {
            duration: duration as u32,
            count,
            match_flags: flags[0],
            mismatch_flags: flags[1],
            link_hash: (!link.is_empty()).then(|| super::data_table::key_hash(link.as_bytes())),
        })
    }
}

/// The unit a marker record is made for (`0x63ef50`).
pub(super) struct MarkerUnit {
    /// `unit + 0x10`.
    pub tag: u32,
    /// The unit's `CUnitLink` (`unit + 0x18`): `record + 0x40` and the owner's player (`unit + 0x5e`).
    pub link: u16,
    pub player: u8,
    /// `unit + 0x60` decoded and the height `unit + 0x68`.
    pub point: [i32; 3],
    /// `unit + 0x7c` in the low 26 bits, the player `unit + 0x44` in the top six.
    pub facing: u32,
}

#[derive(Clone, Debug)]
struct Record {
    holders: [u16; 2],
    location_flags: u16,
    tag: u32,
    link: (u16, u8),
    point: [i32; 3],
    facing: u32,
    marker: Marker,
}

#[derive(Clone, Debug)]
enum Slot {
    Free(u32),
    Live(Record),
    /// A record of an effect tree node (`0xb6e690`), freed when its node is (see [`MarkerPool::hold_node`]).
    Node,
}

#[derive(Clone, Debug, Default)]
pub(super) struct MarkerPool {
    slots: Vec<Slot>,
    live: u32,
    allocations: u32,
    next: u32,
    /// The records of effect runs; every living context that has one is a first holder of it.
    retained: std::collections::BTreeMap<u32, std::sync::Weak<u32>>,
    /// The marker lists of the units (`unit + 0x1c0`): the slots an effect left on them, in order.
    attached: std::collections::BTreeMap<u32, Vec<u32>>,
    /// Per unit, the effect contexts of its ended stacks, until its behavior pass destroys them (`purge_ended`), and of
    /// its mover when it is dead, until it is freed.
    ended_contexts: std::collections::BTreeMap<u32, Vec<super::context_life::Hold>>,
    body_contexts: std::collections::BTreeMap<u32, Vec<super::context_life::Hold>>,
}

impl MarkerPool {
    /// `0xb6e740(unit, marker)` with the first holder (`0xbf93b0`): the slot of the record, `None` for a marker
    /// without match and mismatch flags.
    pub(super) fn hold(&mut self, unit: &MarkerUnit, marker: &Marker) -> Result<Option<u32>, String> {
        if marker.match_flags == 0 && marker.mismatch_flags == 0 {
            return Ok(None);
        }
        let record = Record {
            holders: [1, 0],
            location_flags: 0x6f,
            tag: unit.tag,
            link: (unit.link, unit.player & 0x1f),
            point: unit.point,
            facing: unit.facing,
            marker: marker.clone(),
        };
        self.allocate(Slot::Live(record)).map(Some)
    }

    /// `0xb2f150` -> `0xb6e690([node + 0x50] + 0x288, entry + 0xb8)` with the node's holder `0xa22ce0` (`+0x248`,
    /// `0xbf93b0`): the record of an effect run whose `Marker` has match or mismatch flags, made from the caster
    /// block of the tree's root. The node lets go when it is freed (the end of its run, `0x12a30b0`), which frees
    /// the record. A retained node copies the root unit location (flags 0x60) before running its effects.
    pub(super) fn hold_node(&mut self, marker: &Marker) -> Result<Option<u32>, String> {
        if marker.match_flags == 0 && marker.mismatch_flags == 0 {
            return Ok(None);
        }
        self.allocate(Slot::Node).map(Some)
    }

    /// The record of an effect run. `slot` goes to its context, and each child of it copies it: one first holder each.
    pub(super) fn retain_node(&mut self, slot: &std::sync::Arc<u32>, unit: MarkerUnit, marker: Marker) {
        self.slots[**slot as usize] = Slot::Live(Record {
            holders: [1, 0], location_flags: 0x60, tag: unit.tag, link: (unit.link, unit.player & 31),
            point: unit.point, facing: unit.facing, marker,
        });
        self.retained.insert(**slot, std::sync::Arc::downgrade(slot));
    }

    /// `0x9961d0(unit, record)` -> `0xb9c5c0`: a second holder of the record at the end of the unit's list. It is
    /// made by each new stack (`0xc1adf0`) and each hit (`0xc40990`), also of a marker the unit already has.
    pub(super) fn attach(&mut self, slot: u32, target: u32) -> Result<(), String> {
        let Some(Slot::Live(record)) = self.slots.get(slot as usize) else {
            return Err("0x9961d0: the marker is no longer live".into());
        };
        if record.marker.duration != 0 {
            return Err("timed marker needs 0xbf9470".into());
        }
        self.attached.entry(target).or_default().push(slot);
        Ok(())
    }

    /// `0xc1b620`: a stack ended. Its entry in the unit's list (`0xc1b766` -> `0x9962a0` -> `0xb9ca50`, holder B)
    /// leaves at once. The stack is only marked (`+0x4e`), and its context stays until `purge_ended`.
    pub(super) fn end_stack_marker(&mut self, target: u32, slot: u32) {
        self.detach(slot, target);
    }

    /// `0x9962a0(unit, record)` -> `0xb9ca50`: the first entry of the record in the unit's list goes.
    pub(super) fn detach(&mut self, slot: u32, target: u32) {
        if let Some(list) = self.attached.get_mut(&target) {
            if let Some(at) = list.iter().position(|&held| held == slot) {
                list.remove(at);
            }
            if list.is_empty() {
                self.attached.remove(&target);
            }
        }
    }

    pub(super) fn end_stack_context(&mut self, target: u32, context: Option<super::context_life::Hold>) {
        if let Some(context) = context {
            self.ended_contexts.entry(target).or_default().push(context);
        }
    }

    pub(super) fn keep_context_until_freed(&mut self, unit: u32, context: super::context_life::Hold) {
        self.body_contexts.entry(unit).or_default().push(context);
    }

    /// `0xc147c0`, the second loop of the unit's behavior pass `0xa5a570` (`0xa5a62e`): the ended stacks are destroyed
    /// and let go of their markers. A stack that ends after its unit's pass waits for the pass of the next loop.
    pub(super) fn purge_ended(&mut self, unit: u32) -> Result<(), String> {
        if self.ended_contexts.remove(&unit).is_some() {
            self.collect_nodes()?;
        }
        Ok(())
    }

    /// `0xb9cbe0` on every unit in the last unit walk of `0x999550`: the entries of records without a first holder go.
    pub(super) fn expire_attached(&mut self) -> Result<(), String> {
        let mut attached = std::mem::take(&mut self.attached);
        attached.retain(|_, slots| {
            slots.retain(|&slot| self.holders(slot)[0] != 0);
            !slots.is_empty()
        });
        self.attached = attached;
        self.collect_nodes()
    }

    /// The end of a unit's list (`0x9bca00` -> `0xb9c550`).
    pub(super) fn detach_unit(&mut self, unit: u32) -> Result<(), String> {
        // 0x9bca00 ends the unit's stacks (0xa57dc0) and purges them (0xa58e00).
        if self.ended_contexts.remove(&unit).is_some() | self.body_contexts.remove(&unit).is_some()
            | self.attached.remove(&unit).is_some()
        {
            self.collect_nodes()?;
        }
        Ok(())
    }

    fn holders(&self, slot: u32) -> [u16; 2] {
        let first = if let Some(contexts) = self.retained.get(&slot) {
            contexts.strong_count() as u16
        } else if let Some(Slot::Live(record)) = self.slots.get(slot as usize) {
            record.holders[0]
        } else {
            0
        };
        [first, self.attached.values().flatten().filter(|&&held| held == slot).count() as u16]
    }

    pub(super) fn collect_nodes(&mut self) -> Result<(), String> {
        let dead: Vec<_> = self.retained.keys().copied().filter(|&slot| self.holders(slot) == [0, 0]).collect();
        for slot in dead {
            self.retained.remove(&slot);
            self.release(slot)?;
        }
        // A record whose last holder was a unit's list.
        for slot in 0..self.slots.len() as u32 {
            if matches!(&self.slots[slot as usize], Slot::Live(record) if record.holders[0] == 0)
                && self.holders(slot) == [0, 0]
            {
                self.free(slot);
            }
        }
        Ok(())
    }

    /// 0x996240 -> 0xb6e8e0. MatchFlags.Id requires identity of the pool slot.
    pub(super) fn count_on(&self, slot: u32, tag: u32) -> Result<i64, String> {
        let Some(Slot::Live(record)) = self.slots.get(slot as usize) else {
            return Err("0x996240: marker is no longer live".into());
        };
        if record.marker.match_flags & 1 == 0 || record.marker.mismatch_flags != 0 {
            return Err("0xb6e8e0: needs non-identity marker matching".into());
        }
        // 0xb6e8e0 refuses an entry whose record has no first holder.
        let count = self.attached.get(&tag).into_iter().flatten()
            .filter(|&&held| held == slot && self.holders(slot)[0] != 0)
            .count();
        Ok(count as i64 * i64::from(record.marker.count as i16))
    }

    fn allocate(&mut self, slot: Slot) -> Result<u32, String> {
        self.collect_nodes()?;
        let index = self.next;
        let len = self.slots.len();
        match self.slots.get_mut(index as usize) {
            None if index as usize == len => {
                self.slots.push(slot);
                self.next = index + 1;
            }
            Some(free @ Slot::Free(_)) => {
                let Slot::Free(next) = *free else { unreachable!() };
                *free = slot;
                self.next = next;
            }
            _ => return Err(format!("0xb6e570: the next free marker slot {index} is live or past the pool")),
        }
        self.live += 1;
        self.allocations += 1;
        Ok(index)
    }

    /// `0xbf93b0(holder, 0)`: the first holder lets go; the record is freed (`0x978650`) once no holder is left.
    pub(super) fn release(&mut self, index: u32) -> Result<(), String> {
        match self.slots.get_mut(index as usize) {
            Some(Slot::Live(record)) => {
                record.holders[0] = record.holders[0].checked_sub(1).ok_or("0xbf93b0: a marker without holders")?;
                if self.holders(index) != [0, 0] {
                    return Ok(());
                }
            }
            Some(Slot::Node) => {}
            _ => return Err(format!("0xbf93b0: marker slot {index} is not live")),
        }
        self.free(index);
        Ok(())
    }

    /// `0x978650`.
    fn free(&mut self, index: u32) {
        self.slots[index as usize] = Slot::Free(self.next);
        self.next = index;
        self.live -= 1;
    }

    /// The word `+0xbc` input.
    pub(super) fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        if std::env::var_os("TANK_DBG_BC").is_some() { eprintln!("TMPBCLOOP"); }
        let mut bits = vec![0u32; self.slots.len().div_ceil(32)];
        let mut payloads = Vec::with_capacity(self.slots.len());
        for (i, slot) in self.slots.iter().enumerate() {
            match slot {
                Slot::Free(next) => payloads.push((*next, Vec::new())),
                Slot::Live(record) => {
                    bits[i / 32] |= 1 << (i % 32);
                    let mut current = record.clone();
                    current.holders = self.holders(i as u32);
                    if std::env::var_os("TANK_DBG_BC").is_some() { eprintln!("TMPBC {i} {:?} n{} a{} x{}", current, self.live, self.allocations, self.next); }
                    payloads.push((0, record_bytes(&current)));
                }
                Slot::Node => unreachable!("an effect node's marker record outlived its run (see MarkerPool::hold_node)"),
            }
        }
        let slots: Vec<(u32, Field<'_>)> =
            payloads.iter().map(|(link, bytes)| (*link, Field::Bytes(bytes))).collect();
        emit(Input::BitmapBc(&BitmapPool { bits: &bits, slots: &slots, trailer: [self.live, self.allocations, self.next] }));
    }
}

/// `0xb6e2f0(R)`.
fn record_bytes(record: &Record) -> Vec<u8> {
    let mut out = Vec::with_capacity(0x40);
    for holders in record.holders {
        out.extend(holders.to_le_bytes());
    }
    // 0x686820(R + 8): tag, 0x2019e00 link, point, 0x6869c0 facing (sign-extended 26 bits, then the top six),
    // flags u16, byte +0x22.
    out.extend(record.tag.to_le_bytes());
    out.extend(record.link.0.to_le_bytes());
    out.push(record.link.1);
    // 0x6869c0 hashes the decoded point (three dwords, 0x2d7cd0); the facing word sign-extended from 26 bits,
    // then its top six bits sign-extended.
    for value in record.point {
        out.extend(value.to_le_bytes());
    }
    let facing = record.facing as i32;
    out.extend(((facing << 6) >> 6).to_le_bytes());
    out.extend((facing >> 26).to_le_bytes());
    out.extend(record.location_flags.to_le_bytes());
    out.push(0);
    // 0x5f6d60(R + 0x30).
    let marker = &record.marker;
    out.extend(marker.duration.to_le_bytes());
    out.extend(marker.count.to_le_bytes());
    out.push(marker.match_flags);
    out.push(marker.mismatch_flags);
    out.push(u8::from(marker.link_hash.is_some()));
    if let Some(hash) = marker.link_hash {
        out.extend(hash.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(pool: &MarkerPool) -> [u32; 4] {
        [pool.slots.len() as u32, pool.live, pool.allocations, pool.next]
    }

    #[test]
    fn retained_node_releases_on_last_chain_drop() {
        let mut pool = MarkerPool::default();
        let marker = Marker { duration: 0, count: 0, match_flags: 2, mismatch_flags: 1, link_hash: Some(1) };
        let unit = MarkerUnit { tag: 7, link: 3, player: 2, point: [1,2,3], facing: 4 };
        let slot = std::sync::Arc::new(pool.hold_node(&marker).unwrap().unwrap());
        pool.retain_node(&slot, unit, marker);
        let Slot::Live(record) = &pool.slots[0] else { panic!("missing marker") };
        assert_eq!(record.location_flags, 0x60);
        let other = slot.clone();
        drop(slot);
        pool.collect_nodes().unwrap();
        assert_eq!(header(&pool), [1,1,1,1]);
        drop(other);
        pool.collect_nodes().unwrap();
        assert_eq!(header(&pool), [1,0,1,0]);
    }

    #[test]
    fn cast_and_cloned_stack_match_join_marker_word() {
        // Independent inputs captured by marker_probe and the unit position trace.
        let mut pool = MarkerPool::default();
        let unit = MarkerUnit { tag: 0x09c0_0002, link: 651, player: 6,
            point: [698089, 334415, 32416], facing: 0x1bff_e5c3 };
        let cast = Marker { duration: 0, count: 1, match_flags: 2, mismatch_flags: 1, link_hash: Some(75005793) };
        let effect = Marker { match_flags: 1, mismatch_flags: 0, link_hash: Some(3278656588), ..cast.clone() };
        pool.hold(&unit, &cast).unwrap();
        let root = std::sync::Arc::new(pool.hold_node(&effect).unwrap().unwrap());
        pool.retain_node(&root, unit, effect);
        let contexts = super::super::context_life::Contexts::default();
        let (stack, hold) = contexts.make(None);
        stack.set_marker(root.clone());
        pool.attach(*root, 9).unwrap();
        drop(root);
        pool.collect_nodes().unwrap();
        let mut word = None;
        pool.emit(|input| word = Some(input.checksum()));
        assert_eq!(word, Some(Ok((0xbc, 0xe3cd_2287))));
        // 0xc1b620 takes the marker off the unit; the stack holds it until the unit's behavior pass (0xc147c0).
        pool.end_stack_marker(9, stack.marker().unwrap());
        pool.end_stack_context(9, Some(hold));
        pool.collect_nodes().unwrap();
        assert_eq!((header(&pool), pool.holders(1)), ([2, 2, 2, 2], [1, 0]));
        pool.purge_ended(9).unwrap();
        assert_eq!(header(&pool), [2, 1, 2, 1]);
    }

    #[test]
    fn cast_marker_matches_reference_headers() {
        let mut pool = MarkerPool::default();
        assert_eq!(header(&pool), [0, 0, 0, 0]);
        let unit = MarkerUnit { tag: 0x4580_0001, link: 7, player: 2, point: [1, 2, 3], facing: 4 };
        let marker = Marker { duration: 0, count: 0, match_flags: 2, mismatch_flags: 1, link_hash: Some(1) };
        assert_eq!(pool.hold(&unit, &marker), Ok(Some(0)));
        assert_eq!(header(&pool), [1, 1, 1, 1]);
        let second = pool.hold(&unit, &marker).unwrap().unwrap();
        pool.release(second).unwrap();
        pool.release(0).unwrap();
        assert_eq!(header(&pool), [2, 0, 2, 0]);
        assert!(matches!(pool.slots[..], [Slot::Free(1), Slot::Free(2)]));
        let none = Marker { match_flags: 0, mismatch_flags: 0, ..marker };
        assert_eq!(pool.hold(&unit, &none), Ok(None));
    }

    /// `w31longe` word `+0xbc` of loop 754: Zagara (tag `0x45800001`, link `0x1e4`, player 2) at (484298, 543837),
    /// height 32416, facing `0x1399`, holding the default marker of `ZagaraSummonCreepTumor`.
    #[test]
    fn cast_marker_word_matches_reference() {
        let mut pool = MarkerPool::default();
        let unit = MarkerUnit {
            tag: 0x4580_0001,
            link: 0x1e4,
            player: 2,
            point: [484_298, 543_837, 32_416],
            facing: 0x1399 | 2 << 26,
        };
        let link_hash = Some(super::super::data_table::key_hash(b"Abil/ZagaraSummonCreepTumor"));
        let marker = Marker { duration: 0, count: 1, match_flags: 2, mismatch_flags: 1, link_hash };
        pool.hold(&unit, &marker).unwrap();
        let mut word = None;
        pool.emit(|input| word = Some(input.checksum()));
        assert_eq!(word, Some(Ok((0xbc, 0xe1ea_7075))));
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
