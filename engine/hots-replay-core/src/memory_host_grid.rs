//! Grid storage and handle operations on a Base98785 step image.
//! [сессия sim-host, 2026-12-04] Layout and ordering from 0x9a8880, 0x9a8e80,
//! 0x9a95c0, 0x9a9620, 0x9a9710, 0x9a9810 and 0x9aa0c0.

use super::{game_object_address, invalid, unit_address_in_memory, Image, RandomHost};
use crate::sync_checksum::{crc_bytes, crc_words};
use crate::unit_grid::{
    GridElement, UnitList, BIG_RADIUS, BUCKET_ENTRIES, CELLS, NONE, RELINK_STREAM,
};
use std::io;

const CRC: u32 = 0x2f3d5b4;
const LIST_HEAD: u32 = 0x2f3d470;
const LIST_COUNT: u32 = 0x2f3d47c;
const LIST_END: u16 = u16::MAX;
const BIG_COUNT: u32 = 0x2f3d5b8;
const BIG_CAPACITY: u32 = 0x2f3d5c0;
const BIG_ARRAY: u32 = 0x2f3d5c8;
const HEADS: u32 = 0x35a2100;
const BIG_INSERTS: u32 = 0x35aa100;
const BUCKET_COUNT: u32 = 0x35aa104;
const BUCKET_HIGH: u32 = 0x35aa108;
const FREE: u32 = 0x35aa10c;
const DEFERRED: u32 = 0x35aa110;
const PENDING_COUNT: u32 = 0x35aa114;
const DIRTY_COUNT: u32 = 0x35aa118;
const DIRTY_CELLS: u32 = 0x35aa120;
const DIRTY_BIG: u32 = 0x35b2120;
const ENABLED: u32 = 0x35b2124;
const MAX_RADIUS: u32 = 0x35b2128;
const BUCKETS: u32 = 0x35b2140;
const PENDING: u32 = 0x35c4100;
const DIRTY_BITS: u32 = 0x35c7100;
const UNIT_HANDLE: u64 = 0x2b4;
const OVERFLOW_CELL: u32 = CELLS as u32;
const ENTRIES: u32 = BUCKET_ENTRIES as u32;

pub struct GridHost<'a> {
    image: &'a mut Image,
}

fn cell(element: GridElement) -> u32 {
    u32::from(element.y) * 128 + u32::from(element.x)
}

fn handle(cell: u32, slot: u32) -> u32 {
    (slot & 0x3fff) << 17 | (cell & 0x7fff) << 2 | 1
}

fn is_big(element: GridElement) -> bool {
    element.radius as i32 > BIG_RADIUS as i32
}

impl<'a> GridHost<'a> {
    pub fn new(image: &'a mut Image) -> Self {
        Self { image }
    }

    fn read_word(&mut self, rva: u32) -> io::Result<u32> {
        self.image.read_u32(self.image.address(rva))
    }

    fn write_word(&mut self, rva: u32, word: u32) -> io::Result<()> {
        self.image.write_u32(self.image.address(rva), word)
    }

    fn read_short(&mut self, rva: u32) -> io::Result<u16> {
        self.image
            .read(self.image.address(rva))
            .map(u16::from_le_bytes)
    }

    fn write_short(&mut self, rva: u32, word: u16) -> io::Result<()> {
        self.image
            .write(self.image.address(rva), &word.to_le_bytes())
    }

    fn enabled(&mut self) -> io::Result<bool> {
        Ok(self.read_word(ENABLED)? != 0)
    }

    fn deferred(&mut self) -> io::Result<bool> {
        Ok(self.read_word(DEFERRED)? != 0)
    }

    fn raise_max_radius(&mut self, element: GridElement) -> io::Result<()> {
        let before = self.read_word(MAX_RADIUS)? as i32;
        self.write_word(MAX_RADIUS, before.max(element.radius as i32) as u32)
    }

    fn bucket_link(&mut self, link: u32) -> io::Result<Option<u32>> {
        let index = self.read_short(link)?;
        match index {
            NONE => Ok(None),
            0..NONE => Ok(Some(BUCKETS + u32::from(index) * 64)),
            _ => Err(invalid(format!(
                "invalid grid bucket {index:#x} at {link:#x}"
            ))),
        }
    }

    fn cell_head(cell: u32) -> io::Result<u32> {
        if cell >= OVERFLOW_CELL {
            return Err(invalid(format!("grid cell {cell:#x} out of range")));
        }
        Ok(HEADS + cell * 2)
    }

    /// Resolve the incoming link for the bucket holding a handle's slot.
    fn slot_link(&mut self, cell: u32, slot: u32) -> io::Result<u32> {
        let mut link = Self::cell_head(cell)?;
        for _ in 0..slot / ENTRIES {
            link = self
                .bucket_link(link)?
                .ok_or_else(|| invalid("missing grid bucket"))?;
        }
        Ok(link)
    }

    fn cell_insert(&mut self, element: GridElement) -> io::Result<u32> {
        let cell = cell(element);
        let mut link = Self::cell_head(cell)?;
        for ordinal in 0..u32::from(NONE) {
            let bucket = match self.bucket_link(link)? {
                Some(bucket) => bucket,
                None => {
                    let free = self.read_short(FREE)?;
                    let index = if free == NONE {
                        let index = self.read_short(BUCKET_COUNT)?;
                        if index > NONE {
                            return Err(invalid("grid bucket counter exceeds the sentinel"));
                        }
                        let high = self.read_short(BUCKET_HIGH)?;
                        self.write_short(BUCKET_COUNT, index + 1)?;
                        self.write_short(BUCKET_HIGH, high.max(index + 1))?;
                        index
                    } else {
                        let bucket = self.bucket_link(FREE)?.unwrap();
                        let next = self.read_short(bucket)?;
                        self.write_short(FREE, next)?;
                        free
                    };
                    let bucket = BUCKETS + u32::from(index) * 64;
                    self.write_short(bucket, NONE)?;
                    self.write_short(link, index)?;
                    if index == NONE {
                        // 0x9a894b returns zero after the link stores.
                        return Ok(0);
                    }
                    bucket
                }
            };
            let count = self.read_short(bucket + 2)?;
            if u32::from(count) < ENTRIES {
                self.write_short(bucket + 2, count + 1)?;
                self.write_word(bucket + 4 + u32::from(count) * 4, element.w0)?;
                return Ok(handle(cell, ordinal * ENTRIES + u32::from(count)));
            }
            link = bucket;
        }
        Err(invalid("cyclic grid bucket chain"))
    }

    pub(super) fn unit_address(&mut self, index: u16) -> io::Result<u64> {
        unit_address_in_memory(self.image, index)?.ok_or_else(|| invalid("missing unit index"))
    }

    /// Resolve the live unit list used by 0x999550 and 0x99a190.
    pub fn unit_order(&mut self) -> io::Result<Vec<u16>> {
        let count = self.read_short(LIST_COUNT)?;
        let mut current = self.read_short(LIST_HEAD)?;
        let mut previous = LIST_END;
        let mut order = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            if current >= 0x4000 {
                return Err(invalid("invalid index in the live unit list"));
            }
            let unit = self.unit_address(current)?;
            let [a, b, c, d] = self.image.read(unit + 0x14)?;
            if u16::from_le_bytes([c, d]) != previous {
                return Err(invalid("invalid previous link in the live unit list"));
            }
            order.push(current);
            previous = current;
            current = u16::from_le_bytes([a, b]);
        }
        if current != LIST_END {
            return Err(invalid("live unit list exceeds its count"));
        }
        Ok(order)
    }

    pub(super) fn write_unit_order(&mut self, order: &[u16]) -> io::Result<()> {
        let addresses = order
            .iter()
            .map(|&index| self.unit_address(index))
            .collect::<io::Result<Vec<_>>>()?;
        let padded = [LIST_END]
            .into_iter()
            .chain(order.iter().copied())
            .chain([LIST_END])
            .collect::<Vec<_>>();
        for (unit, links) in addresses.into_iter().zip(padded.windows(3)) {
            let word = u32::from(links[2]) | (u32::from(links[0]) << 16);
            self.image.write_u32(unit + 0x14, word)?;
        }
        self.write_short(LIST_HEAD, order.first().copied().unwrap_or(LIST_END))?;
        self.write_short(LIST_COUNT, order.len() as u16)
    }

    /// Apply the stream-12 list reordering from 0x99a190.
    pub fn relink_unit_list(&mut self, random: &RandomHost) -> io::Result<usize> {
        let order = self.unit_order()?;
        let mut list = UnitList::from_order(&order);
        let mut decisions = (0..order.len())
            .map(|_| {
                let stream = random.stream(self.image, RELINK_STREAM as u32)?;
                random.step(self.image, stream).map(|draw| draw & 1 != 0)
            })
            .collect::<io::Result<Vec<_>>>()?
            .into_iter();
        list.relink_with(|| decisions.next().unwrap());
        self.write_unit_order(&list.order())?;
        Ok(order.len())
    }

    /// Write the inverted grid CRC to the game object (0x986800, called by 0x999550).
    pub fn store_sync_word(&mut self) -> io::Result<u32> {
        let game = game_object_address(self.image)?;
        let value = !self.read_word(CRC)?;
        self.image.write_u32(game + 0x0c, value)?;
        Ok(value)
    }

    fn cell_remove(&mut self, cell: u32, slot: u32) -> io::Result<()> {
        let mut link = self.slot_link(cell, slot)?;
        let target = self
            .bucket_link(link)?
            .ok_or_else(|| invalid("missing target grid bucket"))?;
        let entry = target + 4 + slot % ENTRIES * 4;
        if self.deferred()? {
            let bits = self.image.address(DIRTY_BITS + cell / 8);
            let [byte] = self.image.read(bits)?;
            let bit = 1 << (cell % 8);
            self.write_word(entry, u32::from(NONE))?;
            if byte & bit == 0 {
                let count = self.read_word(DIRTY_COUNT)?;
                self.image.write(bits, &[byte | bit])?;
                self.write_short(DIRTY_CELLS + count * 2, cell as u16)?;
                self.write_word(DIRTY_COUNT, count + 1)?;
            }
            return Ok(());
        }
        let mut last = target;
        for _ in 0..u32::from(NONE) {
            match self.bucket_link(last)? {
                Some(next) => {
                    link = last;
                    last = next;
                }
                None => {
                    let remaining = self
                        .read_short(last + 2)?
                        .checked_sub(1)
                        .ok_or_else(|| invalid("empty last grid bucket"))?;
                    let tail = last + 4 + u32::from(remaining) * 4;
                    if tail != entry {
                        let moved = self.read_word(tail)?;
                        let index = (moved & 0x3fff) as u16;
                        if index != NONE {
                            let unit = self.unit_address(index)?;
                            self.image
                                .write_u32(unit + UNIT_HANDLE, handle(cell, slot))?;
                        }
                        self.write_word(entry, moved)?;
                    }
                    self.write_word(tail, 0)?;
                    self.write_short(last + 2, remaining)?;
                    if remaining == 0 {
                        let index = self.read_short(link)?;
                        let free = self.read_short(FREE)?;
                        let mut bucket = [0; 64];
                        bucket[..2].copy_from_slice(&free.to_le_bytes());
                        self.image.write(self.image.address(last), &bucket)?;
                        self.write_short(FREE, index)?;
                        self.write_short(link, NONE)?;
                    }
                    return Ok(());
                }
            }
        }
        Err(invalid("cyclic grid bucket chain"))
    }

    fn big_address(&mut self, slot: u32) -> io::Result<u64> {
        Ok(self.image.read_u64(self.image.address(BIG_ARRAY))? + u64::from(slot) * 12)
    }

    /// Insert a computed element into the live grid (0x9a8e80).
    fn insert(&mut self, element: GridElement) -> io::Result<u32> {
        if is_big(element) {
            let count = self.read_word(BIG_COUNT)?;
            if count >= self.read_word(BIG_CAPACITY)? {
                return Err(invalid("grid needs the allocator at 0x9a8d60"));
            }
            let at = self.big_address(count)?;
            self.image.write(at, &element.to_bytes())?;
            self.write_word(BIG_COUNT, count + 1)?;
            if self.deferred()? {
                let inserts = self.read_word(BIG_INSERTS)?;
                self.write_word(BIG_INSERTS, inserts.wrapping_add(1))?;
            }
            return Ok(handle(OVERFLOW_CELL, count) | 2);
        }
        self.raise_max_radius(element)?;
        if self.deferred()? {
            let slot = self.read_word(PENDING_COUNT)?;
            let at = self.image.address(PENDING) + u64::from(slot) * 12;
            self.image.write(at, &element.to_bytes())?;
            self.write_word(PENDING_COUNT, slot + 1)?;
            return Ok(handle(OVERFLOW_CELL, slot));
        }
        self.cell_insert(element)
    }

    fn remove(&mut self, old: u32) -> io::Result<()> {
        if old == 0 {
            return Ok(());
        }
        let cell = (old >> 2) & 0x7fff;
        let slot = (old >> 17) & 0x3fff;
        if old & 2 != 0 {
            if self.deferred()? {
                let at = self.big_address(slot)?;
                self.image.write_u32(at, u32::from(NONE))?;
                return self.write_word(DIRTY_BIG, 1);
            }
            let count = self.read_word(BIG_COUNT)?;
            if count == 0 {
                return Ok(());
            }
            let last = count - 1;
            if slot < last {
                let tail = self.big_address(last)?;
                let moved = GridElement::from_bytes(self.image.read(tail)?);
                let at = self.big_address(slot)?;
                let unit = self.unit_address(moved.unit_index())?;
                self.image.write(at, &moved.to_bytes())?;
                self.image
                    .write_u32(unit + UNIT_HANDLE, handle(OVERFLOW_CELL, slot) | 2)?;
            }
            return self.write_word(BIG_COUNT, last);
        }
        if cell == OVERFLOW_CELL {
            let at = PENDING + slot * 12;
            let flags = self.read_word(at)?;
            return self.write_word(at, (flags & 0xffff_c3ff) | u32::from(NONE));
        }
        self.cell_remove(cell, slot)
    }

    fn update(&mut self, old: u32, element: GridElement) -> io::Result<u32> {
        if old == 0 {
            return Ok(0);
        }
        let old_cell = (old >> 2) & 0x7fff;
        let slot = (old >> 17) & 0x3fff;
        if old_cell == OVERFLOW_CELL {
            if (old & 2 != 0) == is_big(element) {
                let at = if old & 2 != 0 {
                    self.big_address(slot)?
                } else {
                    self.image.address(PENDING + slot * 12)
                };
                self.image.write(at, &element.to_bytes())?;
                return Ok(old);
            }
        } else if !is_big(element) && old_cell == cell(element) {
            self.raise_max_radius(element)?;
            let link = self.slot_link(old_cell, slot)?;
            let bucket = self
                .bucket_link(link)?
                .ok_or_else(|| invalid("missing update grid bucket"))?;
            self.write_word(bucket + 4 + slot % ENTRIES * 4, element.w0)?;
            return Ok(old);
        }
        // A small-to-big transition calls the allocator only after removing the old entry.
        // Check for that missing service before touching the old entry in this host.
        if old & 2 == 0
            && is_big(element)
            && self.read_word(BIG_COUNT)? >= self.read_word(BIG_CAPACITY)?
        {
            return Err(invalid("grid needs the allocator at 0x9a8d60"));
        }
        self.remove(old)?;
        self.insert(element)
    }

    /// Finish 0x9a8fa0 after 0x9a8520 has produced the element.
    pub fn insert_unit(&mut self, unit: u64, element: GridElement) -> io::Result<()> {
        if self.enabled()? {
            let new = self.insert(element)?;
            let crc = crc_bytes(self.read_word(CRC)?, &element.to_bytes());
            self.write_word(CRC, crc_words(crc, &[new]))?;
            self.image.write_u32(unit + UNIT_HANDLE, new)?;
        }
        Ok(())
    }

    /// Finish 0x9aa2c0 after 0x9a8520 has produced the element.
    pub fn move_unit(&mut self, unit: u64, element: GridElement) -> io::Result<()> {
        if self.enabled()? {
            let old = self.image.read_u32(unit + UNIT_HANDLE)?;
            let new = self.update(old, element)?;
            let crc = crc_bytes(self.read_word(CRC)?, &element.to_bytes());
            self.write_word(CRC, crc_words(crc, &[old, new]))?;
            self.image.write_u32(unit + UNIT_HANDLE, new)?;
        }
        Ok(())
    }

    /// Remove the unit's grid handle and advance the CRC (0x9a9620).
    pub fn remove_unit(&mut self, unit: u64) -> io::Result<()> {
        if self.enabled()? {
            let old = self.image.read_u32(unit + UNIT_HANDLE)?;
            let crc = crc_words(self.read_word(CRC)?, &[old]);
            self.write_word(CRC, crc)?;
            self.remove(old)?;
            self.image.write_u32(unit + UNIT_HANDLE, 0)?;
        }
        Ok(())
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
