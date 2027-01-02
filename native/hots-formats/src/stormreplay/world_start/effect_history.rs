//! The effect history of the units (Base98785), CRC word `+0x74` (`0xb4ec50`): the records `0x2f72eb0`, the unit blocks
//! `0x2f72f10` and the record count of each player's ring `0x3760d40`.
//!
//! `0xb502a0` makes a record on the unit that `CasterHistory` (`0xb2f150`) or `ImpactLocation.History` (`0xb504f0`)
//! names, as far as its `EffectHistoryLimit` allows, dropping the oldest of the kind; `0xb4fc70` fills it from the effect
//! context when the scope ends. The links and the sums of a context are in [`super::context_life::Notes`].

use super::context_life::Notes;
use super::replay_effects::{Context, Effects};
use super::ScriptCatalog;
use crate::stormmap::CatalogRecord;
use hots_replay_core::sync_checksum::subsystems::{BitmapPool, Field, Input};
use std::collections::{BTreeMap, VecDeque};

const RING_CAP: usize = 0x400;

/// `0x63f310`, `0x63d5c0`, `0x63f900`: what a record keeps of a location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Descriptor { link: Option<u16>, tag: u32, player: u8 }

impl Descriptor {
    const EMPTY: Self = Self { link: None, tag: 0, player: 0x10 };
}

/// An open record.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scope(usize);

/// The fields of a closed record.
#[derive(Clone, Debug)]
struct Filled {
    ability: Option<u16>,
    root_effect: Option<u16>,
    weapon: Option<u16>,
    notes: Notes,
    units: [Descriptor; 8],
}

#[derive(Clone, Debug)]
struct Record {
    kind: u16,
    owner: u8,
    unit: u32,
    /// Dropped from the lists while still open.
    evicted: bool,
    filled: Option<Filled>,
}

#[derive(Clone, Debug)]
enum SlotState<T> { Free(u32), Live(T) }
#[derive(Clone, Debug)]
struct Pool<T> { slots: Vec<SlotState<T>>, live: u32, allocations: u32, free_head: u32, limit: u32 }
impl<T> Pool<T> {
    fn new() -> Self { Self { slots: Vec::new(), live: 0, allocations: 0, free_head: 0, limit: 0 } }
    fn allocate(&mut self, payload: T) -> Result<u32, u32> {
        let index = self.free_head;
        let next_free = match self.slots.get(index as usize) {
            Some(SlotState::Free(next)) => *next,
            None if index as usize == self.slots.len() => { self.slots.push(SlotState::Free(0)); 0 }
            _ => return Err(0x4b7730),
        };
        self.slots[index as usize] = SlotState::Live(payload);
        if index >= self.limit { self.limit = index + 1; self.free_head = index + 1; }
        else { self.free_head = next_free; }
        self.live = self.live.wrapping_add(1);
        self.allocations = self.allocations.wrapping_add(1);
        self.limit = self.limit.max(self.live);
        Ok(index)
    }
    fn free(&mut self, index: u32) -> Result<(), u32> {
        let old_head = self.free_head;
        match self.slots.get_mut(index as usize) {
            Some(slot @ SlotState::Live(_)) => *slot = SlotState::Free(old_head),
            _ => return Err(0xb509e0),
        }
        self.free_head = index;
        self.live = self.live.checked_sub(1).ok_or(0xb509e0u32)?;
        Ok(())
    }
}
impl<T> Pool<T> {
    fn image(&self, bytes: impl Fn(&T) -> Vec<u8>) -> Vec<(u32, Option<Vec<u8>>)> {
        self.slots.iter().map(|slot| match slot {
            SlotState::Free(next) => (*next, None),
            SlotState::Live(value) => (0, Some(bytes(value))),
        }).collect()
    }
    fn trailer(&self) -> [u32; 3] {
        [self.live, self.allocations, self.free_head]
    }
}

#[derive(Clone, Debug)]
struct UnitBlock { slot: u32, counts: [u32; 5], queues: [VecDeque<u32>; 4] }

pub(super) struct EffectHistory {
    pool_a: Pool<Record>, pool_b: Pool<[u32; 5]>,
    rings: [VecDeque<u32>; 16], blocks: BTreeMap<u32, UnitBlock>,
}
impl Default for EffectHistory {
    fn default() -> Self {
        Self { pool_a: Pool::new(), pool_b: Pool::new(), rings: std::array::from_fn(|_| VecDeque::new()), blocks: BTreeMap::new() }
    }
}

pub(super) fn parse_history(layers: &[&CatalogRecord], path: &str) -> Result<Option<u16>, String> {
    let Some(value) = super::replay_effects::field(layers, path) else { return Ok(None); };
    match value {
        "Unknown" | "-1" => Ok(None),
        "Damage" | "0" => Ok(Some(0)), "Death" | "1" => Ok(Some(1)),
        "Healing" | "2" => Ok(Some(2)), "Modifier" | "3" => Ok(Some(3)),
        other => Err(format!("{path} {other:?}")),
    }
}
fn history_limit(catalog: &ScriptCatalog, unit_type: &str, kind: u16) -> Result<u16, String> {
    let name = match kind { 0=>"Damage",1=>"Death",2=>"Healing",3=>"Modifier",o=>return Err(format!("0xb502a0: EEffectHistory {o}")) };
    let path = format!("EffectHistoryLimit[{name}]");
    let text = catalog.get("unit", unit_type, &path).map_err(|e| format!("0xb502a0: {unit_type} {path}: {e}"))?;
    if text.is_empty() { return Ok(0); }
    text.parse::<u16>().map_err(|_| format!("0xb502a0: {unit_type} {path} = {text:?}"))
}

impl EffectHistory {
    fn ensure_block(&mut self, unit: u32) -> Result<u32, String> {
        if let Some(b) = self.blocks.get(&unit) { return Ok(b.slot); }
        let slot = self.pool_b.allocate([0; 5]).map_err(|r| format!("0x{r:x}: history block allocation failed"))?;
        self.blocks.insert(unit, UnitBlock { slot, counts: [0; 5], queues: std::array::from_fn(|_| VecDeque::new()) });
        Ok(slot)
    }
    fn evict(&mut self, slot: u32) -> Result<(), String> {
        let (owner, unit, kind, open) = match self.pool_a.slots.get_mut(slot as usize) {
            Some(SlotState::Live(r)) => { r.evicted = true; (r.owner, r.unit, r.kind, r.filled.is_none()) }
            _ => return Err(format!("0xb4fef0: history slot {slot} is not live")),
        };
        let ring = &mut self.rings[usize::from(owner)];
        let pos = ring.iter().position(|&s| s == slot).ok_or("0xb4fef0: record not in player ring")?;
        ring.remove(pos);
        let ki = usize::from(kind);
        if ki >= 4 { return Err(format!("0xb4fef0: history kind {kind}")); }
        let (bslot, counts) = {
            let b = self.blocks.get_mut(&unit).ok_or("0xb4fef0: unit has no history block")?;
            let q = &mut b.queues[ki];
            let p = q.iter().position(|&s| s == slot).ok_or("0xb4fef0: record not in kind list")?;
            q.remove(p);
            b.counts[0] = b.counts[0].checked_sub(1).ok_or("0xb4fef0: overall underflow")?;
            b.counts[ki + 1] = b.counts[ki + 1].checked_sub(1).ok_or("0xb4fef0: kind underflow")?;
            (b.slot, b.counts)
        };
        if let Some(SlotState::Live(p)) = self.pool_b.slots.get_mut(bslot as usize) { *p = counts; }
        if !open { self.pool_a.free(slot).map_err(|r| format!("0x{r:x}: history release failed"))?; }
        Ok(())
    }
    fn allocate_record(&mut self, unit: u32, owner: u8, kind: u16, max: u16) -> Result<usize, String> {
        let rec = Record { kind, owner, unit, evicted: false, filled: None };
        let ki = usize::from(kind);
        if ki >= 4 { return Err(format!("0xb502a0: history kind {kind}")); }
        let bslot = self.ensure_block(unit)?;
        let kcount = self.blocks.get(&unit).map_or(0, |b| b.counts[ki + 1]);
        if kcount < u32::from(max) {
            if self.rings[usize::from(owner)].len() >= RING_CAP {
                if let Some(&v) = self.rings[usize::from(owner)].front() { self.evict(v)?; }
            }
        } else {
            let victim = self.blocks.get(&unit).and_then(|b| b.queues[ki].front().copied())
                .ok_or("0xb502a0: history kind list is empty")?;
            self.evict(victim)?;
        }
        let slot = self.pool_a.allocate(rec).map_err(|r| format!("0x{r:x}: history record allocation failed"))?;
        self.rings[usize::from(owner)].push_back(slot);
        let counts = {
            let b = self.blocks.get_mut(&unit).expect("block created");
            b.queues[ki].push_back(slot);
            b.counts[0] = b.counts[0].wrapping_add(1);
            b.counts[ki + 1] = b.counts[ki + 1].wrapping_add(1);
            b.counts
        };
        if let Some(SlotState::Live(p)) = self.pool_b.slots.get_mut(bslot as usize) { *p = counts; }
        Ok(slot as usize)
    }
    fn close(&mut self, slot: usize, filled: Filled) -> Result<(), String> {
        let Some(SlotState::Live(record)) = self.pool_a.slots.get_mut(slot) else {
            return Err(format!("0xb4fc70: history slot {slot} is not live"));
        };
        record.filled = Some(filled);
        if record.evicted {
            self.pool_a.free(slot as u32).map_err(|rva| format!("0x{rva:x}: the release of history slot {slot}"))?;
        }
        Ok(())
    }

    pub(super) fn emit(&self, emit: &mut impl FnMut(Input<'_>)) {
        let records = self.pool_a.image(|record| match &record.filled {
            Some(filled) => bytes(record.kind, filled),
            // The CRC runs between the loops, where no scope is open.
            None => Vec::new(),
        });
        let blocks = self.pool_b.image(|counts| counts.iter().flat_map(|n| n.to_le_bytes()).collect());
        let view = |slots: &[(u32, Option<Vec<u8>>)]| -> Vec<u32> {
            let mut bits = vec![0u32; slots.len().div_ceil(32)];
            for (i, _) in slots.iter().enumerate().filter(|(_, slot)| slot.1.is_some()) {
                bits[i / 32] |= 1 << (i % 32);
            }
            bits
        };
        let fields = |slots: &[(u32, Option<Vec<u8>>)]| -> Vec<(u32, Vec<u8>)> {
            slots.iter().map(|(next, slot)| (*next, slot.clone().unwrap_or_default())).collect()
        };
        let (bits, blocks_bits) = (view(&records), view(&blocks));
        let (records, blocks) = (fields(&records), fields(&blocks));
        let slots: Vec<_> = records.iter().map(|(next, bytes)| (*next, Field::Bytes(bytes))).collect();
        let block_slots: Vec<_> = blocks.iter().map(|(next, bytes)| (*next, Field::Bytes(bytes))).collect();
        emit(Input::TwoPools(
            &BitmapPool { bits: &bits, slots: &slots, trailer: self.pool_a.trailer() },
            &BitmapPool { bits: &blocks_bits, slots: &block_slots, trailer: self.pool_b.trailer() },
            &std::array::from_fn(|player| Field::Word(self.rings[player].len() as u32)),
        ));
    }
}

/// `0xb4dde0`.
fn bytes(kind: u16, filled: &Filled) -> Vec<u8> {
    let mut out = Vec::with_capacity(174);
    let link = |out: &mut Vec<u8>, link: Option<u16>| out.extend(link.unwrap_or(u16::MAX).to_le_bytes());
    let describe = |out: &mut Vec<u8>, unit: &Descriptor| {
        link(out, unit.link);
        out.extend(unit.tag.to_le_bytes());
        // The owner, then the controller (`unit+0x5e`), which no ported rule sets apart.
        out.extend([unit.player; 2]);
    };
    out.extend(kind.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    for value in [filled.ability, filled.notes.behavior, filled.root_effect, filled.notes.effect] {
        link(&mut out, value);
    }
    describe(&mut out, &Descriptor::EMPTY);
    out.extend(filled.notes.time.to_le_bytes());
    link(&mut out, filled.weapon);
    for sum in filled.notes.sums {
        out.extend(sum.to_le_bytes());
    }
    for unit in &filled.units {
        describe(&mut out, unit);
    }
    out
}

impl Effects<'_> {
    /// `0xb502a0(scope, ctx, unit, kind)`. `None`: nothing is kept.
    pub(super) fn open_history(&mut self, layers: &[&CatalogRecord], path: &str, unit: u32) -> Result<Option<Scope>, String> {
        let Some(kind) = parse_history(layers, path)? else { return Ok(None) };
        let Some(holder) = self.units.get(unit).filter(|unit| unit.owner < 16) else { return Ok(None) };
        if holder.morph.is_some() {
            return Err("0xb502a0: the EffectHistoryLimit of a morphing unit".into());
        }
        let (owner, limit) = (holder.owner, history_limit(self.catalog, &holder.unit_type, kind)?);
        if limit == 0 {
            return Ok(None);
        }
        self.units.history.allocate_record(unit, owner, kind, limit).map(|slot| Some(Scope(slot)))
    }

    /// `0xb4fc70`.
    pub(super) fn close_history(&mut self, scope: Option<Scope>, ctx: Context) -> Result<(), String> {
        let Some(Scope(slot)) = scope else { return Ok(()) };
        let life = self.nodes.borrow()[ctx.node as usize - 1].life.clone();
        let root = life.root_notes();
        let unit = |tag: u32| -> Result<Descriptor, String> {
            if tag == 0 {
                return Ok(Descriptor::EMPTY);
            }
            let unit = self.units.get(tag).ok_or_else(|| format!("0x63f310: the history of a removed unit {tag:#x}"))?;
            Ok(Descriptor { link: Some(self.unit_link(&unit.unit_type)?), tag, player: unit.owner })
        };
        let place = |place: Option<super::context_life::Origin>| place
            .map_or(Descriptor::EMPTY, |place| Descriptor { link: place.link, tag: 0, player: place.player });
        let creator = self.units.get(ctx.caster).and_then(|unit| unit.creator)
            .filter(|&tag| self.units.get(tag).is_some()).unwrap_or(ctx.caster);
        let units = [
            unit(ctx.caster)?, unit(ctx.source)?, unit(ctx.source)?, unit(ctx.target)?, unit(ctx.target)?,
            place(life.origin()), unit(creator)?, place(life.focus()),
        ];
        let filled = Filled {
            ability: root.ability, root_effect: root.effect, weapon: root.weapon, notes: life.notes(), units,
        };
        self.units.history.close(slot, filled)
    }

    fn unit_link(&self, kind: &str) -> Result<u16, String> {
        self.catalog.link("Unit", kind).ok_or_else(|| format!("0x63f310: unit {kind} has no link"))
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
