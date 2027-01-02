//! The revealer pool `0x2f725f0` (CRC word 0x78, `0xae9930`): `0xaec630` takes a slot (`0xaeb2a0`, `0xaeb150`),
//! `0xaebc60` / `0xaec110` / `0xaebd30` fill it for a script, an area effect and a persistent, `0xaed480` steps the
//! list, `0xaeb460` ends a record and `0xaec7a0` empties the queue and trims the slots.

use hots_replay_core::sync_checksum::subsystems::{Field, Input, Pool, Slot};

use super::context_life::Seen;
use super::region::Region;

/// What `0xaed480` takes from the remaining time at each step (`[0x2f72968]` through `0xb17a60`).
const STEP: i32 = 0x1000;
const NONE: u16 = u16::MAX;

/// `+0x5a`: EEffectRevealFlag.
const UNFOG: u8 = 1;
const DETECT: u8 = 1 << 1;
const RADAR: u8 = 1 << 2;
const LOS: u8 = 1 << 3;
const PERMANENT: u8 = 1 << 4;

struct Revealer {
    /// `+8`, the bytes of `0x686820`. `None` when a unit it follows could not be read again.
    location: Option<Seen>,
    /// `+0x30`: the radius of a circle (`0xaebd30`), else 0.
    radius: i32,
    player: u8,
    /// `+0x58`.
    height_map: u8,
    /// `+0x5a`.
    flags: u8,
    /// `+0x5b` bit 7.
    enabled: bool,
    /// `+0x5c`.
    remaining: i32,
    /// `+0x60`, held until the end of the record.
    region: u32,
    /// `+0x68`: the corners around the location (`0xaec220`).
    points: Vec<[i32; 2]>,
    /// The covered area of a script's region or a rectangle.
    area: Region,
}

impl Revealer {
    fn circle(&self) -> Option<([i32; 2], i32)> {
        let at = |i: usize| self.location.map(|bytes| i32::from_le_bytes(bytes[i..][..4].try_into().unwrap()));
        (self.radius != 0).then_some(())?;
        Some(([at(7)?, at(11)?], self.radius))
    }

    /// `0xae9d60`.
    fn payload(&self) -> Option<Vec<u8>> {
        let mut out = self.location?.to_vec();
        out.extend(self.radius.to_le_bytes());
        out.extend([0; 32]); // DetectFilters and RadarFilters
        out.extend((1u32 << (self.player & 31)).to_le_bytes());
        out.extend([self.height_map, self.player, self.flags, 0, u8::from(self.enabled)]);
        out.extend(self.remaining.to_le_bytes());
        out.extend(self.region.to_le_bytes());
        out.extend((self.points.len() as u32).to_le_bytes());
        for value in self.points.iter().flatten() {
            out.extend(value.to_le_bytes());
        }
        if self.region == 0 {
            out.extend(0u32.to_le_bytes());
        } else {
            self.area.write_revealer_shapes(&mut out)?;
        }
        Some(out)
    }
}

struct Entry {
    /// Index << 20 | generation; the index bits are inverted off list 0.
    tag: u32,
    /// `+4` the entry linked before it, `+6` the one linked after.
    links: [u16; 2],
    live: Option<Revealer>,
}

#[derive(Default)]
pub(super) struct RevealerPool {
    /// `[0x36769b0]`: the next fresh slot; `slots.len()` is the highest it has been (`[0x36769b4]`).
    limit: u32,
    /// `+8`: every allocation.
    allocations: u32,
    slots: Vec<Entry>,
    /// The four lists, oldest first (the last is the head).
    lists: [Vec<u16>; 4],
    /// `[0x36779b8]`.
    queue: Vec<u16>,
}

impl RevealerPool {
    const LIVE: usize = 0;
    const FREED: usize = 1;
    const REUSE: usize = 2;
    const SPENT: usize = 3;

    fn flip(&mut self, index: u16) {
        let tag = &mut self.slots[index as usize].tag;
        *tag = (!(*tag >> 20) << 20) | (*tag & 0xfffff);
    }

    /// `0xaeb1f0`.
    fn push(&mut self, list: usize, index: u16) {
        let head = self.lists[list].last().copied().unwrap_or(NONE);
        if head != NONE {
            self.slots[head as usize].links[1] = index;
        }
        self.slots[index as usize].links = [head, NONE];
        self.lists[list].push(index);
        if list != Self::LIVE {
            self.flip(index);
        }
    }

    /// `0xaecca0`.
    fn unlink(&mut self, list: usize, index: u16) {
        if list != Self::LIVE {
            self.flip(index);
        }
        let [before, after] = std::mem::replace(&mut self.slots[index as usize].links, [NONE; 2]);
        if before != NONE {
            self.slots[before as usize].links[1] = after;
        }
        if after != NONE {
            self.slots[after as usize].links[0] = before;
        }
        self.lists[list].retain(|&i| i != index);
    }

    /// `0xaeb2a0`; its tag. `None`: 4096 slots are taken.
    fn add(&mut self, revealer: Revealer) -> Option<u32> {
        let index = loop {
            if let Some(&index) = self.lists[Self::REUSE].last() {
                self.unlink(Self::REUSE, index);
                break index;
            }
            if self.limit >= 0x1000 {
                return None;
            }
            let index = self.limit as u16;
            self.limit += 1;
            if self.slots.len() <= index as usize {
                self.slots.push(Entry { tag: 0, links: [NONE; 2], live: None });
            }
            let slot = &mut self.slots[index as usize];
            let generation = slot.tag & 0xfffff;
            slot.tag = u32::from(index) << 20 | generation.max(1);
            slot.links = [NONE; 2];
            if generation < 0xfffff {
                break index;
            }
            self.push(Self::SPENT, index);
        };
        self.allocations = self.allocations.wrapping_add(1);
        self.push(Self::LIVE, index);
        let slot = &mut self.slots[index as usize];
        slot.live = Some(revealer);
        Some(slot.tag)
    }

    /// `0xaeb5b0`: the region it held, for the caller to release.
    fn remove(&mut self, index: u16) -> Option<u32> {
        let revealer = self.slots[index as usize].live.take()?;
        self.unlink(Self::LIVE, index);
        let tag = &mut self.slots[index as usize].tag;
        *tag = (*tag & !0xfffff) | (tag.wrapping_add(1) & 0xfffff);
        let list = if *tag & 0xfffff < 0xfffff { Self::FREED } else { Self::SPENT };
        self.push(list, index);
        (revealer.region != 0).then_some(revealer.region)
    }

    fn slot(&self, tag: u32) -> Option<u16> {
        let index = tag >> 20;
        self.slots.get(index as usize).filter(|slot| slot.tag == tag && slot.live.is_some()).map(|_| index as u16)
    }

    /// `0xaebc60`: a region's revealer; no time makes it permanent.
    pub(super) fn add_region(&mut self, player: u8, region: u32, area: Region, detector: bool, time: i32) -> Option<u32> {
        let mut location = Vec::with_capacity(30);
        super::xray_words::write_location(&mut location, [0; 3], None, false);
        self.add(Revealer {
            location: location.try_into().ok(),
            radius: 0,
            player,
            height_map: 0,
            flags: UNFOG | if detector { LOS } else { 0 } | if time > 0 { 0 } else { PERMANENT },
            enabled: true,
            remaining: time,
            region,
            points: Vec::new(),
            area,
        })
    }

    /// `0xaed0d0` -> `0xaec220`: the rectangle `points` around `location` for `time`.
    pub(super) fn add_rectangle(&mut self, player: u8, location: Seen, points: Vec<[i32; 2]>, area: Region, time: i32) -> Option<u32> {
        self.add(Revealer {
            location: Some(location), radius: 0, player, height_map: 0, flags: UNFOG, enabled: true, remaining: time,
            region: 0, points, area,
        })
    }

    /// `0xb57a70` -> `0xaebd30` with a full `RevealArc`: a circle until the persistent ends.
    pub(super) fn add_circle(&mut self, player: u8, location: Seen, radius: i32, height_map: u8) -> Option<u32> {
        self.add(Revealer {
            location: Some(location), radius, player, height_map, flags: UNFOG | PERMANENT, enabled: true, remaining: 0,
            region: 0, points: Vec::new(), area: Region::circle([0; 2], radius),
        })
    }

    /// `0xb58510` -> `0xaeb460` outside the walk.
    pub(super) fn end(&mut self, tag: u32) {
        if let Some(index) = self.slot(tag) {
            self.remove(index);
        }
    }

    /// `0x20e2fd0`: `+0x5b` bit 7.
    pub(super) fn enable(&mut self, tag: u32, enabled: bool) {
        if let Some(revealer) = self.slot(tag).and_then(|index| self.slots[index as usize].live.as_mut()) {
            revealer.enabled = enabled;
        }
    }

    /// `0xaed480`, newest first: a location that holds a unit takes the place it has now (`0x63f3b0`) and keeps its
    /// facing; a revealer whose time runs out waits in the queue. `place` reads a unit, `Some(None)` for one that is gone.
    pub(super) fn step(&mut self, place: impl Fn(u32) -> Option<Option<Seen>>) {
        for &index in self.lists[Self::LIVE].iter().rev() {
            let Some(revealer) = self.slots[index as usize].live.as_mut() else { continue };
            if let Some(own) = revealer.location.as_mut().filter(|own| own[27] & 0x60 == 0x60) {
                match place(u32::from_le_bytes(own[..4].try_into().unwrap())) {
                    Some(Some(now)) => {
                        own[..19].copy_from_slice(&now[..19]);
                        own[23..27].copy_from_slice(&now[23..27]);
                    }
                    Some(None) => {
                        own[..4].fill(0);
                        own[27] &= !0x40;
                        own[28] |= 1;
                    }
                    None => revealer.location = None,
                }
            }
            if revealer.flags & PERMANENT == 0 {
                revealer.remaining = revealer.remaining.wrapping_sub(STEP);
                if revealer.remaining <= 0 {
                    self.queue.push(index);
                }
            }
            debug_assert_eq!(revealer.flags & (DETECT | RADAR), 0, "0xaed5e0 is refused where revealers are made");
        }
    }

    /// `0xaec7a0`: ends the queued records, files the freed slots for reuse (list 1, head first, onto list 2) and trims
    /// the end. The regions to release.
    pub(super) fn retire(&mut self) -> Vec<u32> {
        let regions = std::mem::take(&mut self.queue).into_iter().filter_map(|index| self.remove(index)).collect();
        while let Some(&index) = self.lists[Self::FREED].last() {
            self.unlink(Self::FREED, index);
            self.push(Self::REUSE, index);
        }
        while self.limit > 0 {
            let index = (self.limit - 1) as u16;
            let tag = self.slots[index as usize].tag;
            if tag >> 20 == u32::from(index) {
                break;
            }
            self.unlink(if tag & 0xfffff != 0xfffff { Self::REUSE } else { Self::SPENT }, index);
            self.slots[index as usize].tag &= 0xfffff;
            self.limit -= 1;
        }
        regions
    }

    fn live(&self) -> impl Iterator<Item = &Revealer> {
        self.slots.iter().filter_map(|slot| slot.live.as_ref())
    }

    pub(super) fn len(&self) -> usize {
        self.live().count()
    }

    pub(super) fn detectors(&self) -> usize {
        self.live().filter(|revealer| revealer.flags & LOS != 0).count()
    }

    /// Player, area, the circle of `0x9b1260`, enabled, line of sight: what `0xaed960` fills.
    pub(super) fn areas(&self) -> impl Iterator<Item = (u8, &Region, Option<([i32; 2], i32)>, bool, bool)> {
        self.live().map(|r| (r.player, &r.area, r.circle(), r.enabled, r.flags & LOS != 0))
    }

    /// Whether an enabled revealer of the player covers the point.
    pub(super) fn reveals(&self, player: u32, point: [i32; 2]) -> Result<bool, String> {
        for revealer in self.live().filter(|r| r.enabled && u32::from(r.player) == player) {
            let inside = match revealer.circle() {
                Some((center, radius)) => Region::circle(center, radius).contains(point)?,
                None => revealer.area.contains(point)?,
            };
            if inside {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `0xae9930`. Nothing when a payload has no source.
    pub(super) fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        if std::env::var_os("TANK_DBG_78").is_some() { eprintln!("TMP78 limit {} count {} lists {:?}", self.limit, self.allocations, self.lists); for s in &self.slots { if let Some(r) = &s.live { if r.region == 0 { eprintln!("TMP78 {:x} {:?} r {} {} hm {} fl {:x} rem {} pts {:?} loc {}", s.tag, s.links, r.radius, r.player, r.height_map, r.flags, r.remaining, r.points, r.location.map_or(String::new(), |l| l.iter().map(|b| format!("{b:02x}")).collect())); } } } }
        let mut payloads = Vec::with_capacity(self.slots.len());
        for slot in &self.slots {
            payloads.push(match &slot.live {
                Some(revealer) => match revealer.payload() {
                    Some(bytes) => Some(bytes),
                    None => return,
                },
                None => None,
            });
        }
        let slots: Vec<_> = self.slots.iter().zip(&payloads).map(|(slot, payload)| Slot {
            tag: slot.tag,
            links: slot.links,
            payload: payload.as_deref().map_or(Field::Missing(0xae9d60), Field::Bytes),
        }).collect();
        emit(Input::Pool78(&Pool {
            limit: self.limit,
            slots: &slots,
            count: self.allocations,
            head: std::array::from_fn(|list| self.lists[list].last().copied().unwrap_or(NONE)),
            tail: std::array::from_fn(|list| self.lists[list].len() as u16),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(pool: &RevealerPool) -> Option<(u32, u32)> {
        let mut word = None;
        pool.emit(|input| word = Some(input.checksum().unwrap()));
        word.map(|(key, value)| (u32::from(key), value))
    }

    fn place(tag: u32, x: i32, facing: i32) -> Seen {
        let mut bytes = Vec::new();
        super::super::xray_words::write_location(&mut bytes, [x, 2, 3], Some((tag, 5, 1, facing)), true);
        bytes.try_into().unwrap()
    }

    #[test]
    fn a_freed_slot_is_reused_with_the_next_generation() {
        let mut pool = RevealerPool::default();
        let area = || Region::rect([1, 2, 3, 4]);
        let tags: Vec<_> = (0..3).map(|i| pool.add_region(3, 0x10003, area(), false, if i == 1 { STEP } else { 0 }).unwrap()).collect();
        assert_eq!(tags, [1, 0x10_0001, 0x20_0001]);
        pool.step(|_| None);
        assert_eq!(pool.len(), 3, "the walk only queues");
        assert_eq!(pool.retire(), [0x10003]);
        assert_eq!((pool.len(), pool.limit), (2, 3));
        assert_eq!(pool.add_region(3, 7, area(), false, 0), Some(0x10_0002));
    }

    #[test]
    fn freed_slots_at_the_end_are_trimmed() {
        let mut pool = RevealerPool::default();
        let area = || Region::rect([1, 2, 3, 4]);
        pool.add_region(3, 7, area(), false, 0);
        let last = pool.add_region(3, 7, area(), false, 0).unwrap();
        pool.end(last);
        pool.retire();
        assert_eq!(pool.limit, 1);
        assert_eq!(pool.add_region(3, 7, area(), false, 0), Some(0x10_0002));
    }

    #[test]
    fn the_word_covers_the_enabled_bit() {
        let mut pool = RevealerPool::default();
        let tag = pool.add_region(3, 0x10003, Region::rect([1, 2, 3, 4]), false, 0).unwrap();
        let first = word(&pool).unwrap();
        assert_eq!(first.0, 0x78);
        pool.enable(tag, false);
        assert_ne!(word(&pool), Some(first));
        pool.enable(tag, true);
        assert_eq!(word(&pool), Some(first));
    }

    #[test]
    fn a_circle_follows_its_unit_and_keeps_its_facing() {
        let mut pool = RevealerPool::default();
        pool.add_circle(1, place(9, 1, 100), 0x1800, 0).unwrap();
        pool.step(|tag| Some(Some(place(tag, 50, 200))));
        assert_eq!(pool.areas().next().unwrap().2, Some(([50, 2], 0x1800)));
        let own = pool.live().next().unwrap().location.unwrap();
        assert_eq!(own[19..23], 100i32.to_le_bytes());
        pool.step(|_| Some(None));
        let own = pool.live().next().unwrap().location.unwrap();
        assert_eq!((&own[..4], &own[27..29]), (&[0; 4][..], &[0x20, 1][..]));
        assert_eq!(own[7..11], 50i32.to_le_bytes());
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
