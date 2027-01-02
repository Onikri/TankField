//! Live `Pool7c` (`0x1ce72f0` -> `0x1ce65b0`) notify-area entries.
//!
//! The engine pool is the global object at `0x2f9a138`; its serialized layout is `Pool` in
//! `hots_replay_core::sync_checksum::subsystems`. This module mirrors the operations the simulation
//! reaches:
//!
//! - `0x1ce7820` allocation (`0x1ce79f0`): pop a recycled slot from list 2 (`0x1ce81f0`) or allocate
//!   the next slot index, bumping the allocation limit `0x3b76c8c` and the high-water `0x3b76c90`;
//! - `0x1ce7de0` free: unlink from list 0, bump the low 18 tag generation and put the slot on list 1
//!   (or list 3 after generation wrap);
//! - `0x1ce7fb0` tick trim: move list 1 to list 2, then remove trailing free slots from the end of the
//!   allocated range and lower the limit;
//! - `0x1ce6380` / `0x1ce75c0`: create an area entry with the payload hashed by `0x1ce84e0`.

use super::unit_pool::Unit;
use super::ScriptCatalog;
use super::galaxy_world::SearchView;
use crate::stormmap::CatalogRecord;
use hots_replay_core::catalog_value::{game_time, parse_fixed};
use hots_replay_core::sync_checksum::subsystems::{Field, Pool, Slot};
use std::collections::BTreeMap;

const MAX_SLOTS: u32 = 0x4000;
const LIST_NONE: u16 = 0xffff;
/// Global threshold read at `0x2f9a03c` by `0x1ce5de0`/`0x1ce6010` (observed `0x4000`).
const NOTIFY_MIN_DURATION: i32 = 0x4000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct NotifyLocation {
    pub tag: u32,
    pub unit_link: Option<u16>,
    pub link_player: u8,
    pub xyz: [i32; 3],
    pub packed_facing: u32,
    pub flags: u16,
    pub at_22: u8,
}

#[derive(Clone, Copy, Debug, Default)]
struct SlotData {
    /// `+0x10..+0x13`: two `u16` fields written by `0x1ce6380` / `0x1ce8320`.
    at_10: [u8; 4],
    at_14: u32,
    at_18: u8,
    at_19: u8,
    at_1a: u8,
    loc: NotifyLocation,
    at_48: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct PoolSlot {
    tag: u32,
    link_c: u16,
    link_e: u16,
    data: SlotData,
}

impl PoolSlot {
    fn default_links() -> Self {
        Self { link_c: LIST_NONE, link_e: LIST_NONE, ..Self::default() }
    }

    fn payload_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + 4 + 4 + 2 + 4 + 2 + 1 + 12 + 4 + 4 + 2 + 1 + 4);
        // 0x1ce65b0 hashes slot +0x18 before calling the vtable payload serializer 0x1ce84e0.
        out.push(self.data.at_18);
        out.extend_from_slice(&self.data.at_10);
        out.extend_from_slice(&self.data.at_14.to_le_bytes());
        // 0x1ce6a10 hashes +0x18 again inside the payload, then +0x19 and +0x1a.
        out.push(self.data.at_18);
        out.push(self.data.at_19);
        out.push(self.data.at_1a);
        // 0x686820 location block.
        out.extend_from_slice(&self.data.loc.tag.to_le_bytes());
        out.extend_from_slice(&self.data.loc.unit_link.unwrap_or(LIST_NONE).to_le_bytes());
        out.push(self.data.loc.link_player & 0x1f);
        for word in self.data.loc.xyz {
            out.extend_from_slice(&word.to_le_bytes());
        }
        let packed = self.data.loc.packed_facing as i32;
        out.extend_from_slice(&(((packed << 6) >> 6) as u32).to_le_bytes());
        out.extend_from_slice(&((packed >> 26) as u32).to_le_bytes());
        out.extend_from_slice(&self.data.loc.flags.to_le_bytes());
        out.push(self.data.loc.at_22);
        out.extend_from_slice(&self.data.at_48.to_le_bytes());
        out
    }
}

/// The catalog-derived part of `0x14205f0`: AINotifySettings flags/delay and the radius/flag
/// aggregation over the behavior's effect links (`0x141fb30`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct NotifySpec {
    pub flags: u8,
    pub delay: i32,
    pub radius: i32,
    pub field_10: i32,
}

impl NotifySpec {
    pub(super) fn eligible(&self) -> bool {
        self.flags & 7 != 0 && self.radius > 0
            && self.field_10.wrapping_sub(self.delay) >= NOTIFY_MIN_DURATION
    }
}

pub(super) struct Pool7c {
    /// `0x3b76c8c`: allocation limit / count of slots in the trailing allocated range.
    limit: u32,
    /// `0x3b76c90`: high-water slot count serialized by `0x1ce65b0`.
    slots: Vec<PoolSlot>,
    /// The header's four `(head, tail)` pairs.
    head: [u16; 4],
    tail: [u16; 4],
    /// `pool+8`: incremented by every `0x1ce7820` allocation, never lowered.
    count: u32,
    /// Slot tag held by each behavior (`behavior + 0x148`).
    attached: BTreeMap<(u32, String), u32>,
    /// Engine global `0x3b76c60` during the current phase (see `ReplayNativeWorld`).
    pub(super) g_time: i32,
}

impl Default for Pool7c {
    fn default() -> Self {
        Self::new()
    }
}

fn invert_top14(tag: u32) -> u32 {
    ((tag >> 18) ^ 0xffff) << 18 | (tag & 0x3ffff)
}

impl Pool7c {
    pub(super) fn new() -> Self {
        Self { limit: 0, slots: Vec::new(), head: [LIST_NONE; 4], tail: [0; 4], count: 0, attached: BTreeMap::new(), g_time: 0 }
    }

    /// Emit `Input::Pool7c` with the live slots; payloads are built only for active slots.
    pub(super) fn emit(&self, mut emit: impl FnMut(hots_replay_core::sync_checksum::subsystems::Input<'_>)) {
        let payloads: Vec<Vec<u8>> = self.slots.iter().map(PoolSlot::payload_bytes).collect();
        let slots: Vec<Slot<'_>> = self
            .slots
            .iter()
            .enumerate()
            .map(|(i, slot)| Slot {
                tag: slot.tag,
                links: [slot.link_c, slot.link_e],
                payload: if (i as u32) < self.limit && slot.tag >> 18 == i as u32 {
                    Field::Bytes(&payloads[i])
                } else {
                    Field::Words(&[])
                },
            })
            .collect();
        emit(hots_replay_core::sync_checksum::subsystems::Input::Pool7c(&Pool {
            limit: self.limit,
            slots: &slots,
            head: self.head,
            count: self.count,
            tail: self.tail,
        }));
    }

    fn insert_list(&mut self, idx: usize, list: usize) {
        let v3 = self.slots[idx].tag >> 18;
        let old = self.head[list];
        if old != LIST_NONE {
            if let Some(prev) = self.slots.get_mut(usize::from(old)) {
                prev.link_e = v3 as u16;
            }
        }
        let slot = &mut self.slots[idx];
        slot.link_c = old;
        slot.link_e = LIST_NONE;
        self.head[list] = v3 as u16;
        if list != 0 {
            slot.tag = invert_top14(slot.tag);
        }
        self.tail[list] = self.tail[list].wrapping_add(1);
    }

    /// `0x1ce80f0`: unlink slot `idx` (located through the slot table, not its tag) from `list`.
    fn unlink(&mut self, idx: usize, list: usize) {
        if list != 0 {
            self.slots[idx].tag = invert_top14(self.slots[idx].tag);
        }
        let prev = self.slots[idx].link_c;
        let next = self.slots[idx].link_e;
        if prev != LIST_NONE {
            if let Some(slot) = self.slots.get_mut(usize::from(prev)) {
                slot.link_e = next;
            }
        }
        if next == LIST_NONE {
            self.head[list] = prev;
        } else {
            if let Some(slot) = self.slots.get_mut(usize::from(next)) {
                slot.link_c = prev;
            }
        }
        self.slots[idx].link_c = LIST_NONE;
        self.slots[idx].link_e = LIST_NONE;
        self.tail[list] = self.tail[list].wrapping_sub(1);
    }

    /// `0x1ce81f0`: pop the head of list 2 (allocation) or list 3 (overflow).
    fn pop_list(&mut self, list: usize) -> Option<usize> {
        let head = self.head[list];
        if head == LIST_NONE {
            return None;
        }
        let idx = usize::from(head);
        if idx >= self.slots.len() {
            return None;
        }
        self.unlink(idx, list);
        Some(idx)
    }

    /// `0x1ce79f0`: obtain a slot from list 2 or allocate the next fresh index.
    fn alloc_slot(&mut self) -> Option<usize> {
        if let Some(idx) = self.pop_list(2) {
            return Some(idx);
        }
        while self.limit < MAX_SLOTS {
            let idx = self.limit;
            self.limit += 1;
            while self.slots.len() < self.limit as usize {
                self.slots.push(PoolSlot::default_links());
            }
            let old_low = self.slots[idx as usize].tag & 0x3ffff;
            let mut tag = old_low | (idx << 18);
            if old_low < 0x3ffff {
                if old_low == 0 {
                    tag = (tag & 0xfffc_0001) | 1;
                }
                let slot = &mut self.slots[idx as usize];
                slot.tag = tag;
                slot.link_c = LIST_NONE;
                slot.link_e = LIST_NONE;
                return Some(idx as usize);
            }
            // Generation wrapped: park the slot on list 3 and try the next index.
            self.slots[idx as usize].tag = tag;
            self.insert_list(idx as usize, 3);
        }
        self.pop_list(3).map(|idx| {
            let slot = &mut self.slots[idx];
            slot.tag = (slot.tag & 0xfffc_0001) | 1;
            idx
        })
    }

    /// `0x1ce7820`: allocate an entry and insert it into list 0. Returns its slot index.
    fn allocate_entry(&mut self) -> Option<usize> {
        let idx = self.alloc_slot()?;
        self.count = self.count.wrapping_add(1);
        self.insert_list(idx, 0);
        self.slots[idx].data = SlotData::default();
        Some(idx)
    }

    /// `0x1ce7de0`: free an entry, bumping its low generation and putting it on list 1/3.
    pub(super) fn free_slot(&mut self, idx: usize) {
        if idx >= self.slots.len() || self.head[0] == LIST_NONE {
            // The engine's free still unlinks; guard against untracked frees.
        }
        self.unlink(idx, 0);
        let low = self.slots[idx].tag & 0x3ffff;
        let next_low = (((low.wrapping_add(1)) ^ low) & 0x3ffff) ^ low;
        self.slots[idx].tag = (self.slots[idx].tag & !0x3ffff) | next_low;
        let list = if next_low < 0x3ffff { 1 } else { 3 };
        self.insert_list(idx, list);
    }

    /// `0x1ce7d70`: resolve a stored tag to its live slot index.
    fn resolve_tag(&self, tag: u32) -> Option<usize> {
        if (tag.wrapping_add(1) & 0xffff_fffe) == 0 {
            return None;
        }
        let idx = usize::try_from(tag >> 18).ok()?;
        if idx >= self.slots.len() {
            return None;
        }
        (self.slots[idx].tag == tag).then_some(idx)
    }

    /// `0x1ce7fb0`: move list 1 into list 2, then trim free trailing slots (`0x1ce7c70`).
    pub(super) fn tick_trim(&mut self) {
        while let Some(idx) = self.pop_list(1) {
            self.insert_list(idx, 2);
        }
        if self.limit == 0 {
            return;
        }
        loop {
            let idx = (self.limit - 1) as usize;
            if idx >= self.slots.len() {
                break;
            }
            let top = self.slots[idx].tag >> 18;
            if top == idx as u32 {
                break;
            }
            let list = if self.slots[idx].tag & 0x3ffff != 0x3ffff { 2 } else { 3 };
            self.unlink(idx, list);
            self.slots[idx].tag &= 0x3ffff;
            let old_limit = self.limit;
            self.limit -= 1;
            if old_limit == 1 {
                break;
            }
        }
    }

    /// The old `behavior + 0x148` slot is freed before `0x13df0` computes the new one.
    pub(super) fn clear_behavior(&mut self, unit: u32, name: &str) {
        if let Some(tag) = self.attached.remove(&(unit, name.to_owned())) {
            if let Some(idx) = self.resolve_tag(tag) {
                self.free_slot(idx);
            }
        }
    }

    /// `0x13df0` -> `0x1ce5de0` / `0x1ce6380`: replace a behavior's notify-area entry.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_behavior(
        &mut self,
        unit: u32,
        name: &str,
        spec: NotifySpec,
        owner_ok: bool,
        owner_player: u8,
        location: NotifyLocation,
    ) {
        self.clear_behavior(unit, name);
        if std::env::var_os("TANK_TRACE_POOL7C").is_some() {
            eprintln!(
                "P7 set t={:#x} unit={:#x} {name} flags={} delay={:#x} radius={:#x} f10={:#x} ok={} player={} loc={:?}",
                self.g_time, unit, spec.flags, spec.delay, spec.radius, spec.field_10, owner_ok, owner_player, location
            );
        }
        if !owner_ok || !spec.eligible() {
            return;
        }
        let flag0 = spec.flags & 1 != 0;
        let flag1 = spec.flags & 2 != 0;
        let flag2 = spec.flags & 4 != 0;
        let at_48 = if !flag2 {
            spec.radius.wrapping_add(0xc00)
        } else {
            spec.radius.wrapping_sub(0xc00).max(0)
        };
        let Some(idx) = self.allocate_entry() else { return };
        let delay_ticks = ((i64::from(spec.delay)) << 8 >> 12) as i32;
        let slot = &mut self.slots[idx];
        slot.data.at_14 = self.g_time.wrapping_add(delay_ticks) as u32;
        slot.data.at_18 = 0;
        slot.data.at_19 = owner_player;
        slot.data.at_1a = 1;
        slot.data.loc = location;
        slot.data.at_48 = at_48 as u32;
        // `0x1ce6380`: `0x1ce8320(slot, 1, &0x01ce)` then the optional second `0x01ce`/`0x0019`.
        if flag0 {
            slot.data.at_10[2..4].copy_from_slice(&0x01ceu16.to_le_bytes());
        }
        if flag1 {
            slot.data.at_10[0..2].copy_from_slice(&0x01ceu16.to_le_bytes());
        } else if flag2 {
            slot.data.at_10[0..2].copy_from_slice(&0x0019u16.to_le_bytes());
        }
        let tag = slot.tag;
        self.attached.insert((unit, name.to_owned()), tag);
        if std::env::var_os("TANK_TRACE_POOL7C").is_some() {
            eprintln!("P7 alloc idx={idx} tag={tag:#x} limit={} slots={} count={}", self.limit, self.slots.len(), self.count);
        }
    }
}

fn links<'a>(layers: &[&'a CatalogRecord], path: &str) -> Result<BTreeMap<u32, &'a str>, String> {
    Ok(ScriptCatalog::array_slots(layers, path)?
        .into_iter()
        .filter_map(|(slot, node)| {
            node.attribute("value")
                .filter(|value| !value.is_empty())
                .map(|value| (slot, value))
        })
        .collect())
}

#[derive(Clone, Copy, Debug, Default)]
struct AreaAccum {
    field_0: i32,
    field_4: i32,
    field_8: i32,
    radius: i32,
    field_10: i32,
    field_14: i32,
    flags: u8,
}

impl AreaAccum {
    fn merge(&mut self, other: &AreaAccum) {
        self.field_0 = self.field_0.wrapping_add(other.field_0);
        self.field_4 = self.field_4.wrapping_add(other.field_4);
        self.field_8 = self.field_8.wrapping_add(other.field_8);
        self.radius = self.radius.max(other.radius);
        self.field_10 = self.field_10.wrapping_add(other.field_10);
        self.field_14 = self.field_14.wrapping_add(other.field_14);
        self.flags |= other.flags & 7;
    }
}

fn link_list(catalog: &ScriptCatalog, id: &str, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter_map(|name| catalog.get("effect", id, name).ok())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `0x141fb30`: aggregate the area-effect properties of one effect link.
fn aggregate_effect(catalog: &ScriptCatalog, id: &str, depth: u8, out: &mut AreaAccum) -> Result<(), String> {
    if id.is_empty() || depth > 32 || catalog.contains("effect", id) != Some(true) {
        return Ok(());
    }
    let (class, layers) = catalog.record_layers("effect", id)?;
    match class {
        "CEffectCreateHealer" => {
            let fraction = catalog.get("effect", id, "RechargeVitalFraction").ok().and_then(parse_fixed).unwrap_or(0);
            let rate = catalog.get("effect", id, "RechargeVitalRate").ok().and_then(parse_fixed).unwrap_or(0);
            out.field_4 = out.field_4.wrapping_add(fraction);
            out.field_8 = out.field_8.wrapping_add(rate);
            out.flags |= 4;
        }
        "CEffectDamage" => {
            let amount = catalog.get("effect", id, "Amount").ok().and_then(parse_fixed).unwrap_or(0);
            out.field_0 = out.field_0.wrapping_add(amount);
            out.flags |= 1;
        }
        "CEffectEnumArea" => {
            let slots = ScriptCatalog::array_slots(&layers, "AreaArray")?;
            let mut collected = AreaAccum::default();
            for (&slot, _) in &slots {
                let path = format!("AreaArray[{slot}]");
                let radius = catalog
                    .get("effect", id, &format!("{path}.Radius"))
                    .ok()
                    .and_then(parse_fixed)
                    .unwrap_or(0);
                let mut local = AreaAccum { radius, ..AreaAccum::default() };
                if let Some(child) = catalog
                    .get("effect", id, &format!("{path}.Effect"))
                    .ok()
                    .filter(|value| !value.is_empty())
                {
                    aggregate_effect(catalog, child, depth + 1, &mut local)?;
                }
                if local.flags & 7 != 0 {
                    collected.merge(&local);
                }
            }
            out.merge(&collected);
        }
        "CEffectSet" => {
            for (_, child) in links(&layers, "EffectArray")? {
                aggregate_effect(catalog, child, depth + 1, out)?;
            }
        }
        "CEffectLaunchMissile" | "CEffectLaunchMissileAdvanced" => {
            for child in link_list(catalog, id, &[
                "LaunchEffect",
                "ImpactEffect",
                "FinishEffect",
                "InterruptEffect",
                "PeriodicEffect",
                "MeshCollisionEffect",
                "SearchEffect",
            ]) {
                aggregate_effect(catalog, &child, depth + 1, out)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// `0x14205f0` for a CBehaviorBuff link: read `AINotifySettings` and aggregate the behavior's ten
/// effect links.
pub(super) fn behavior_notify_spec(catalog: &ScriptCatalog, name: &str) -> Result<NotifySpec, String> {
    let (class, _layers) = catalog.record_layers("behavior", name)?;
    let mut spec = NotifySpec::default();
    if class != "CBehaviorBuff" {
        return Ok(spec);
    }
    let flags = |flag: &str| -> bool {
        catalog
            .get("behavior", name, &format!("AINotifySettings.Flags[{flag}]"))
            .map(|v| v == "1")
            .unwrap_or(false)
    };
    if flags("Disabled") {
        return Ok(spec);
    }
    let raw_delay = catalog.get("behavior", name, "AINotifySettings.DelayTime").unwrap_or("0");
    spec.delay = if raw_delay.is_empty() { 0 } else {
        game_time(raw_delay).ok_or_else(|| format!("behavior {name}: invalid AINotifySettings.DelayTime {raw_delay:?}"))?
    };
    spec.radius = 0;
    let mut out = AreaAccum::default();
    for field in [
        "InitialEffect",
        "RefreshEffect",
        "PeriodicEffect",
        "FinalEffect",
        "FinalDisplayEffect",
        "ExpireEffect",
        "CancelEffect",
        "EnableEffect",
        "DisableEffect",
        "StartWalkingEffect",
    ] {
        if let Ok(effect) = catalog.get("behavior", name, field) {
            if !effect.is_empty() {
                aggregate_effect(catalog, effect, 0, &mut out)?;
            }
        }
    }
    spec.radius = out.radius;
    spec.flags |= out.flags & 7;
    if flags("HurtsEnemy") {
        spec.flags |= 1;
    }
    if flags("HurtsAlly") {
        spec.flags |= 2;
    }
    if flags("HelpsAlly") {
        spec.flags |= 4;
    }
    // The record's Duration accessor (used by `0x14205f0`'s minimum-lifetime check).
    let raw_duration = catalog.get("behavior", name, "Duration").unwrap_or("0");
    spec.field_10 = if raw_duration.is_empty() { 0 } else {
        game_time(raw_duration).unwrap_or(0)
    };
    Ok(spec)
}

/// The `SEffectLocation` at the effect context's target slot: a bare point when the node chain has
/// an explicit point, otherwise the target unit's location.
pub(super) fn notify_location(
    view: &SearchView<'_>,
    unit: Option<&Unit>,
    point: Option<[i32; 3]>,
    target: u32,
) -> Result<NotifyLocation, String> {
    if let Some([x, y, z]) = point {
        return Ok(NotifyLocation {
            tag: 0,
            unit_link: None,
            link_player: 0x10,
            xyz: [x, y, z],
            packed_facing: 0x4000_0000,
            flags: 0x0010,
            at_22: 0,
        });
    }
    let unit = unit.ok_or("notify area lacks its target unit")?;
    let link = view
        .startup
        .script_catalog
        .link_order
        .as_ref()
        .and_then(|order| order.probe_index("Unit", &unit.unit_type))
        .and_then(|index| u16::try_from(index).ok()).ok_or("notify area lacks its unit link")?;
    let z = unit.flight_height.or_else(|| view.startup.navmesh_files.height_at(unit.position))
        .ok_or("notify unit lacks terrain height")?;
    let facing = unit.facing;
    let player = u32::from(unit.owner & 0x3f);
    Ok(NotifyLocation {
        tag: target,
        unit_link: Some(link),
        link_player: unit.owner & 0x1f,
        xyz: [unit.position[0], unit.position[1], z],
        packed_facing: ((facing as u32) & 0x03ff_ffff) | (player << 26),
        flags: 0x0060,
        at_22: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checksum(pool: &Pool7c) -> u32 {
        let mut result = None;
        pool.emit(|input| result = Some(input.checksum().unwrap()));
        let (word, value) = result.unwrap();
        assert_eq!(word, 0x7c);
        value
    }

    #[test]
    fn area_lifetime_matches_join_and_empty_eternal() {
        let mut pool = Pool7c::default();
        assert_eq!(checksum(&pool), 0x015e6f71);
        let point = NotifyLocation {
            link_player: 16, xyz: [674315, 311128, 32416],
            packed_facing: 0x4000_0000, flags: 16, ..Default::default()
        };
        let spec = NotifySpec { flags: 1, delay: 0, radius: 4096, field_10: 65536 };
        pool.g_time = 0x29500;
        pool.set_behavior(0x9c00002, "Powerslide", spec, true, 6, point);
        pool.tick_trim();
        assert_eq!(checksum(&pool), 0x3245c8b1);
        pool.clear_behavior(0x9c00002, "Powerslide");
        pool.tick_trim();
        assert_eq!(checksum(&pool), 0xaa45d6e3);
    }

    #[test]
    fn recycled_hole_invalidates_previous_generation() {
        let mut pool = Pool7c::default();
        let a = pool.allocate_entry().unwrap();
        let b = pool.allocate_entry().unwrap();
        let old = pool.slots[a].tag;
        pool.free_slot(a);
        pool.tick_trim();
        assert_eq!(pool.resolve_tag(old), None);
        assert_eq!(pool.allocate_entry(), Some(a));
        assert_eq!(pool.resolve_tag(old), None);
        assert_eq!(pool.resolve_tag(pool.slots[b].tag), Some(b));
        assert_eq!(pool.tail, [2, 0, 0, 0]);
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
