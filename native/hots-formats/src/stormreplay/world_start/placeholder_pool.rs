//! The placement placeholder pool of ability orders (Base98785, CRC word `+0x100`, hasher `0xa3dce0` ->
//! `0xa3d220`; map in `docs/handover/abil-effect-target.md`).
//!
//! A pool of at most 0xff slots of 0x28 bytes behind byte indices: `[0x35d6390]` the limit (slots in use from the
//! front), `[0x35d6394]` the slots ever made, the header `0x2f711a8` with four list heads (bytes `+0..+3`), the
//! allocation counter (`+4`) and the four list lengths (bytes `+8..+0xb`). A slot: `+0` the handle (generation in the
//! low 24 bits, the slot index in the top byte while the slot is live, the index `^ 0xff` while it is on lists 1..3),
//! `+4` / `+5` the next / previous index of its list (0xff none), `+8` the `CUnitLink` of the placeholder (record,
//! the owner's player in the low five bits), `+0x10` the point and its height, `+0x20` a presentation object the
//! checksum skips. List 0 holds the live slots, 1 the slots released in this loop step, 2 the reusable ones, 3 the
//! slots whose generation ran out.
//!
//! - `0xa3df20` grows the pool by one slot (a fresh generation 0 becomes 1); a slot whose generation ran out goes to
//!   list 3 and the next one is tried.
//! - `0xa3e410` (from `0xbab650`, the start of a `CAbilEffectTarget` order on a point, `0xba8290`): head of list 2
//!   or a new slot, counter `+1`, head of list 0; `0xa3dd20` stores the link and `0xa3e0b0` the point.
//! - `0xa3e610` releases a slot: off list 0, generation `+1`, head of list 1 (list 3 once the generation is
//!   0xffffff).
//! - `0xa3eab0` (the loop step `0x983100` at `0x9859b5`, after the unit walks `0x999550`) moves list 1 to list 2 and
//!   `0xa3e250` trims the free slots at the end of the pool.
//!
//! Reference (`w31longe` crc inputs, eternal): the cast of 754 allocates slot 0 (`[1, 1, ffffff00, 1, 1]`); at its
//! end on 768 the slot is released, recycled and trimmed in the same step (`[0, 1, ffffffff, 1, 0]`).

use hots_replay_core::sync_checksum::subsystems::{Field, Input};

const NONE: u8 = 0xff;
const GENERATION: u32 = 0xff_ffff;
/// `[0x35d6390] < 0xff` in `0xa3df20`.
const MAX_SLOTS: u32 = 0xff;

#[derive(Clone, Debug, Default)]
struct Slot {
    handle: u32,
    links: [u8; 2],
    /// `+8`: the `CUnitLink` hash inputs of `0x2019e00` (`record+0x40` index, low five bits) and `+0x10`.
    link: (u16, u8),
    point: [i32; 3],
}

impl Slot {
    fn byte3(&self) -> u8 {
        (self.handle >> 24) as u8
    }

    fn set_byte3(&mut self, value: u8) {
        self.handle = self.handle & 0x00ff_ffff | u32::from(value) << 24;
    }
}

/// What `0xa3e410` stores in a new slot.
pub(super) struct Placeholder {
    /// `record + 0x40` of the placeholder unit type (its catalog link index) and the owner's player.
    pub link: u16,
    pub player: u8,
    /// `0xa3e0b0`: the target point and the height of the mover's `HeightMap` there plus `CUnit.Height`.
    pub point: [i32; 3],
}

#[derive(Clone, Debug)]
pub(super) struct PlaceholderPool {
    limit: u32,
    slots: Vec<Slot>,
    heads: [u8; 4],
    tails: [u8; 4],
    count: u32,
}

impl Default for PlaceholderPool {
    fn default() -> Self {
        Self { limit: 0, slots: Vec::new(), heads: [NONE; 4], tails: [0; 4], count: 0 }
    }
}

impl PlaceholderPool {
    /// Head insertion of the slot `index` into list `list` (`0xa3e410`, `0xa3e610`, `0xa3df20`, `0xa3eab0`).
    fn push(&mut self, list: usize, index: u8) {
        let head = self.heads[list];
        if head != NONE {
            self.slots[head as usize].links[1] = index;
        }
        self.slots[index as usize].links = [head, NONE];
        self.heads[list] = index;
        self.tails[list] = self.tails[list].wrapping_add(1);
    }

    /// `0xa3ec50` without its byte toggle: unlinks the slot `index` from list `list`.
    fn unlink(&mut self, list: usize, index: u8) {
        let [next, prev] = self.slots[index as usize].links;
        if next != NONE {
            self.slots[next as usize].links[1] = prev;
        }
        if prev == NONE {
            self.heads[list] = next;
        } else {
            self.slots[prev as usize].links[0] = next;
        }
        self.slots[index as usize].links = [NONE; 2];
        self.tails[list] = self.tails[list].wrapping_sub(1);
    }

    /// `0xa3df20`: the next slot past the limit, `None` when the pool is full.
    fn grow(&mut self) -> Option<u8> {
        while self.limit < MAX_SLOTS {
            let index = self.limit as u8;
            self.limit += 1;
            if self.slots.len() < self.limit as usize {
                self.slots.push(Slot::default());
            }
            let slot = &mut self.slots[index as usize];
            slot.set_byte3(index);
            if slot.handle & GENERATION < GENERATION {
                if slot.handle & GENERATION == 0 {
                    slot.handle = slot.handle & 0xff00_0001 | 1;
                }
                slot.links = [NONE; 2];
                return Some(index);
            }
            self.push(3, index);
            let slot = &mut self.slots[index as usize];
            slot.set_byte3(index ^ 0xff);
        }
        None
    }

    /// `0xa3e410` with a link (`0xbab650` checks it first): the new handle.
    pub(super) fn allocate(&mut self, placeholder: Placeholder) -> Result<u32, String> {
        let index = match self.heads[2] {
            NONE => self.grow().ok_or("0xa3df20: the placeholder pool is full")?,
            index => {
                self.slots[index as usize].set_byte3(index);
                self.unlink(2, index);
                index
            }
        };
        self.count = self.count.wrapping_add(1);
        self.push(0, index);
        let slot = &mut self.slots[index as usize];
        slot.link = (placeholder.link, placeholder.player & 0x1f);
        slot.point = placeholder.point;
        Ok(slot.handle)
    }

    /// `0xa3e610(&handle)`; a handle that names no live slot (`0xa3e5a0`) does nothing.
    #[allow(dead_code)] // the end of the cast (768) is not ported yet
    pub(super) fn release(&mut self, handle: u32) {
        let index = (handle >> 24) as u8;
        if handle.wrapping_add(1) & !1 == 0
            || index as usize >= self.slots.len()
            || self.slots[index as usize].handle != handle
        {
            return;
        }
        self.unlink(0, index);
        let old = self.slots[index as usize].handle;
        let handle = ((old.wrapping_add(1) ^ old) & GENERATION) ^ old;
        self.slots[index as usize].handle = handle;
        let list = if handle & GENERATION < GENERATION { 1 } else { 3 };
        self.push(list, index);
        self.slots[index as usize].set_byte3(index ^ 0xff);
    }

    /// `0xa3eab0` then `0xa3e250(pool, 0)`: once per loop step.
    pub(super) fn recycle(&mut self) {
        while self.heads[1] != NONE {
            let index = self.heads[1];
            self.unlink(1, index);
            self.push(2, index);
        }
        while self.limit != 0 {
            let index = (self.limit - 1) as u8;
            let slot = &self.slots[index as usize];
            if slot.byte3() == index {
                break;
            }
            let list = if slot.handle & GENERATION == GENERATION { 3 } else { 2 };
            self.unlink(list, index);
            self.slots[index as usize].set_byte3(0);
            self.limit -= 1;
        }
    }

    /// `0xa3d220`: the limit, the slots (with the link and point of live ones), then the header.
    pub(super) fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        let payloads: Vec<Vec<u8>> = self
            .slots
            .iter()
            .map(|slot| {
                let mut out = Vec::with_capacity(15);
                // 0x2019e00 -> 0x5ed790: the record's u16 index, then the low five bits of the link.
                out.extend(slot.link.0.to_le_bytes());
                out.push(slot.link.1);
                // 0x2d7cd0(crc, slot + 0x10, 3).
                for v in slot.point {
                    out.extend(v.to_le_bytes());
                }
                out
            })
            .collect();
        let slots: Vec<_> = self
            .slots
            .iter()
            .zip(&payloads)
            .map(|(slot, bytes)| (slot.handle, slot.links, Field::Bytes(bytes)))
            .collect();
        emit(Input::BytePool(self.limit, &slots, self.heads, self.count, self.tails));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(pool: &PlaceholderPool) -> [u32; 5] {
        [pool.limit, pool.slots.len() as u32, u32::from_le_bytes(pool.heads), pool.count, u32::from_le_bytes(pool.tails)]
    }

    /// The `w31longe` crc input summaries of word 0x100 (eternal 753, 754, 768).
    #[test]
    fn cast_placeholder_matches_reference_headers() {
        let mut pool = PlaceholderPool::default();
        assert_eq!(header(&pool), [0, 0, 0xffff_ffff, 0, 0]);
        let handle = pool.allocate(Placeholder { link: 7, player: 3, point: [1, 2, 3] }).unwrap();
        assert_eq!(handle, 1);
        pool.recycle();
        assert_eq!(header(&pool), [1, 1, 0xffff_ff00, 1, 1]);
        pool.release(handle);
        pool.recycle();
        assert_eq!(header(&pool), [0, 1, 0xffff_ffff, 1, 0]);
        assert_eq!((pool.slots[0].handle, pool.slots[0].links), (2, [NONE; 2]));
        // The trimmed slot is grown again with its generation.
        assert_eq!(pool.allocate(Placeholder { link: 7, player: 3, point: [0; 3] }).unwrap(), 2);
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
