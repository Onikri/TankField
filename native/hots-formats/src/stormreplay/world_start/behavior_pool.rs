//! Live behavior pool state for CRC word 0x68 (Base98785 `0xa94bd0u32`).
//!
//! * Pool `0x2f715c8u32`: `0xa95900u32` allocates slots (tag = index << 18 | generation),
//!   the four intrusive lists are hashed by `0xa93b30u32` in the order
//!   head[0], serial, count[0], (head/count)[1..3]. The active list is pushed at
//!   the head (`0xa95850u32`), so after a clean map load head[0] is the last slot.
//! * Every behavior object receives a slot in its creation order (`0xa57760u32` ->
//!   `0xa9ac10u32`). The pool slot survives as long as the behavior; its virtual
//!   `+0x118` body is encoded from the live unit state at snapshot time.
//! * Groups `0x2f715a0u32` have one entry per Behavior catalog link (`0xa96930u32`),
//!   each with 16 intrusive lists selected by the low five bits of `+0x70`
//!   (the owner player). Buff lists follow `+0xd0[player] > 0` (`0xc1d880u32`).
//!   Traversal `0xa94e10u32` is oldest-to-newest, i.e. slot creation order.

use super::ability_costs::Costs;
use super::behavior_trail::{self, Pose, Trail};
use super::catalog_index_enums_generated::ENUM_ENTRIES;
use super::unit_pool::{BuffStack, Unit, UnitPool};
use super::{ScriptCatalog, StartupWorld};
use hots_replay_core::sync_checksum::subsystems::{Child, Field, Input, Pool, Slot};
use serde_json::{json, Value};

const MAX_SLOTS: u32 = 0x4000u32;
const LIST_NONE: u16 = 0xffff;
const GEN_MASK: u32 = 0x3ffffu32;
const INDEX_SHIFT: u32 = 18;


/// What `0xc11500` hashes of a stack.
#[derive(Clone, Copy, Debug)]
pub(super) struct StackRecord {
    id: u64,
    duration: u32,
    remaining: u32,
    periodic_remaining: u32,
    periodic_count: u32,
    caster_player: u8,
    removed: bool,
    state: u8,
}

impl StackRecord {
    fn of(stack: &BuffStack, removed: bool) -> Self {
        let (periodic_remaining, periodic_count) = match &stack.periodic {
            Some(timer) => (timer.remaining as u32, timer.count),
            None => (0, 0),
        };
        Self {
            id: stack.id,
            duration: stack.duration as u32,
            remaining: stack.remaining as u32,
            periodic_remaining,
            periodic_count,
            caster_player: stack.caster_player,
            removed,
            // 0xc1b620 leaves state 2 on the removed stack.
            state: if removed { 2 } else { stack.state },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct BehaviorSlot {
    pub(super) tag: u32,
    pub(super) next: u16,
    pub(super) prev: u16,
    pub(super) unit: u32,
    pub(super) link: String,
    pub(super) link_index: u16,
    pub(super) class: String,
    pub(super) owner: u8,
    pub(super) update_from: u32,
    pub(super) live: bool,
    /// The stacks `0xc1b620` marked (`+0x4e`) that stay in the list `+0xc0` until `vt+0x90` (`0xc147c0`).
    pub(super) ghosts: Vec<StackRecord>,
    /// Stack `+0x30` by stack id where `TimeScaleSource` is not the target (`0xc1adf0`: `0xa23e10`).
    pub(super) time_scales: Vec<(u64, Option<u32>)>,
    /// Disabled by its own validators (`+0x49` 1, `+0x78 & 0x40`; not a buff's enabled-stack bit).
    pub(super) disabled: bool,
    /// `+0x4a` of the other classes: the player slots their modifications are applied to (`0xa975c0`).
    pub(super) applied: [u16; 17],
    /// `+0x80`: the context's `0x63d5c0` player at the start (`0xa96540`).
    pub(super) at_80: u8,
    /// `+0x78` bit 3: the behavior follows its unit's owner (`0xa96540`, read by `0xa9af00`).
    pub(super) follow: bool,
    /// `+0x78 & 2`: ended (`0xc1c2f0`), freed by the next `0xa5a570` of its unit. `0xa57760` no longer finds it.
    pub(super) ended: bool,
    /// Position in the unit's behavior container (`0xa57760` adds at the end).
    pub(super) created: u64,
    /// The last `vt+0xb0` (`0xc1d880` / `0xa9c780`): it pushes the behavior to the head of its group lists.
    pub(super) linked: u64,
    /// `CBehaviorTrail`: its unit at the start (`0xc372d0`), then the sampler after its first update.
    pub(super) born: Pose,
    pub(super) trail: Option<Box<Trail>>,
    /// `+0x78 & 0x80`: `0xc378a0` sets it once the remove validators fail and no longer samples.
    pub(super) stopped: bool,
    /// Token counter `+0xc4`: the value at its last update (`0xc3a760`); `None` is the initial one (`0xc39720`).
    pub(super) counted: Option<i32>,
    /// `0xa3fb10` at the unit's death counts into `+0x49`.
    pub(super) dead_disabled: bool,
    /// The holder of the behavior's own effect context (`0xa57ad0`), none for a buff, whose stack keeps one.
    pub(super) node: Option<super::context_life::Hold>,
}

#[derive(Clone, Debug)]
pub(super) struct BehaviorPool {
    pub(super) limit: u32,
    pub(super) capacity: u32,
    pub(super) serial: u32,
    /// Active, retired, free, exhausted list heads.
    pub(super) head: [u16; 4],
    /// Active, retired, free, exhausted list counts.
    pub(super) count: [u16; 4],
    pub(super) slots: Vec<BehaviorSlot>,
    pub(super) missing_groups: Option<u32>,
    pub(super) missing_payload: Option<u32>,
    /// Orders `BehaviorSlot::created` and `BehaviorSlot::linked`.
    clock: u64,
}

impl Default for BehaviorPool {
    fn default() -> Self {
        Self::new()
    }
}

impl BehaviorPool {
    pub(super) fn new() -> Self {
        Self {
            limit: 0,
            capacity: 0,
            serial: 0,
            head: [LIST_NONE; 4],
            count: [0; 4],
            slots: Vec::new(),
            missing_groups: Some(0xa96930u32),
            missing_payload: None,
            clock: 0,
        }
    }

    fn behavior_link_count(catalog: &ScriptCatalog) -> Result<usize, u32> {
        let order = catalog.link_order.as_ref().ok_or(0xa96930u32)?;
        let dump = order.dump();
        dump.iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case("Behavior"))
            .map(|(_, links, _)| links.len())
            .ok_or(0xa96930u32)
    }

    /// The effect context of the unit's behavior of `link_index`.
    pub(super) fn context_of(&self, unit: u32, link_index: u16) -> Option<super::context_life::Life> {
        self.slots.iter()
            .find(|slot| slot.live && slot.unit == unit && slot.link_index == link_index)
            .and_then(|slot| slot.node.as_ref()).map(|hold| hold.life().clone())
    }

    pub(super) fn link_index(catalog: &ScriptCatalog, link: &str) -> Result<u16, u32> {
        let order = catalog.link_order.as_ref().ok_or(0x201d800u32)?;
        let index = order.probe_index("Behavior", link).ok_or(0x201d800u32)?;
        u16::try_from(index).map_err(|_| 0x201d800u32)
    }

    fn is_live(&self, index: usize, slot: &BehaviorSlot) -> bool {
        (index as u32) < self.limit && (slot.tag >> INDEX_SHIFT) == index as u32
    }

    fn push_list(&mut self, index: usize, list: usize) {
        let old = self.head[list];
        if old != LIST_NONE {
            self.slots[usize::from(old)].prev = index as u16;
        }
        let slot = &mut self.slots[index];
        slot.next = old;
        slot.prev = LIST_NONE;
        if list != 0 {
            let top = (slot.tag >> INDEX_SHIFT) ^ 0xffffu32;
            slot.tag = (top << INDEX_SHIFT) | (slot.tag & GEN_MASK);
        }
        self.head[list] = index as u16;
        self.count[list] = self.count[list].wrapping_add(1);
    }

    fn unlink_list(&mut self, index: usize, list: usize) {
        if list != 0 {
            let slot = &mut self.slots[index];
            let top = (slot.tag >> INDEX_SHIFT) ^ 0xffffu32;
            slot.tag = (top << INDEX_SHIFT) | (slot.tag & GEN_MASK);
        }
        let (next, prev) = (self.slots[index].next, self.slots[index].prev);
        if next != LIST_NONE {
            self.slots[usize::from(next)].prev = prev;
        }
        if prev == LIST_NONE {
            self.head[list] = next;
        } else {
            self.slots[usize::from(prev)].next = next;
        }
        self.slots[index].next = LIST_NONE;
        self.slots[index].prev = LIST_NONE;
        self.count[list] = self.count[list].wrapping_sub(1);
    }

    fn pop_list(&mut self, list: usize) -> Option<usize> {
        let head = self.head[list];
        if head == LIST_NONE {
            return None;
        }
        let index = usize::from(head);
        if index >= self.slots.len() {
            return None;
        }
        self.unlink_list(index, list);
        Some(index)
    }

    /// `0xa95900u32`: pop the free list, else extend `limit` (up to `0x4000u32`) and
    /// park exhausted generations in list 3; with `retry` recycle exhausted.
    pub(super) fn alloc(&mut self, clear: bool, retry: bool) -> Option<u32> {
        let mut found = self.pop_list(2);
        if found.is_none() {
            while self.limit < MAX_SLOTS {
                let index = self.limit as usize;
                self.limit += 1;
                self.capacity = self.capacity.max(self.limit);
                while self.slots.len() < self.capacity as usize {
                    self.slots.push(BehaviorSlot::default());
                }
                let low = self.slots[index].tag & GEN_MASK;
                let mut tag = low | ((index as u32) << INDEX_SHIFT);
                if low == 0 {
                    tag |= 1;
                }
                self.slots[index].tag = tag;
                if (tag & GEN_MASK) < GEN_MASK {
                    found = Some(index);
                    break;
                }
                self.push_list(index, 3);
            }
            if found.is_none() && retry {
                if let Some(index) = self.pop_list(3) {
                    let tag = self.slots[index].tag;
                    let low = ((tag & GEN_MASK) & 0xfffc_0001u32) | 1;
                    self.slots[index].tag = (tag & !GEN_MASK) | low;
                    found = Some(index);
                }
            }
        }
        let index = found?;
        self.serial = self.serial.wrapping_add(1);
        self.push_list(index, 0);
        if clear {
            let (tag, next, prev) = (
                self.slots[index].tag,
                self.slots[index].next,
                self.slots[index].prev,
            );
            self.slots[index] = BehaviorSlot {
                tag,
                next,
                prev,
                ..BehaviorSlot::default()
            };
        }
        Some(index as u32)
    }

    /// Record one behavior object created on `unit`.
    ///
    /// Returns the allocated slot index. The payload is materialized at emit
    /// time from `unit`; the pool follows the native slot generation rules.
    pub(super) fn create_behavior(
        &mut self,
        catalog: &ScriptCatalog,
        owner: u8,
        unit_tag: u32,
        link: &str,
        class: &str,
        update_from: u32,
    ) -> Result<u32, String> {
        if self.missing_groups.is_some() {
            let count = Self::behavior_link_count(catalog)
                .map_err(|rva| format!("behavior pool groups: 0x{rva:x}"))?;
            let _ = count;
            self.missing_groups = None;
        }
        let link_index = Self::link_index(catalog, link)
            .map_err(|rva| format!("behavior catalog link {link:?}: 0x{rva:x}"))?;
        let index = self
            .alloc(true, true)
            .ok_or_else(|| "behavior pool alloc: 0xa95900u32".to_owned())?;
        let slot = &mut self.slots[index as usize];
        slot.unit = unit_tag;
        slot.link = link.to_owned();
        slot.link_index = link_index;
        slot.class = class.to_owned();
        slot.owner = owner & 0x1f;
        slot.update_from = update_from;
        slot.live = true;
        slot.at_80 = owner & 0x1f;
        slot.follow = true;
        // 0xbfd3f0 ends with the update 0xbff430, which applies a reached level for the owner's slot; a level
        // of -1 is past the array and applies nothing.
        if class == "CBehaviorVeterancy" && Self::reaches_level(catalog, link) {
            slot.applied[usize::from(owner).min(16)] = 1;
        }
        self.clock += 1;
        slot.created = self.clock;
        slot.linked = self.clock;
        Ok(index)
    }

    /// The slots of `unit` in the order of its behavior container.
    fn of_unit(&self, unit: u32) -> Vec<usize> {
        let mut indices: Vec<usize> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                (slot.live && slot.unit == unit && self.is_live(i, slot)).then_some(i)
            })
            .collect();
        indices.sort_unstable_by_key(|&i| self.slots[i].created);
        indices
    }

    /// `0xa96540` for a behavior whose context comes from another unit or a player: `+0x70` takes the context's
    /// `0x63f900` player, `+0x80` its `0x63d5c0` player, and `+0x78 & 8` stays clear.
    pub(super) fn from_context(&mut self, index: u32, player: u8) {
        let slot = &mut self.slots[index as usize];
        slot.owner = player & 0x1f;
        slot.at_80 = player & 0x1f;
        slot.follow = false;
    }

    /// `vt+0xb0` of the behavior `link` on `unit` (`0xc1adf0`, `0xc1b620`, `0xc1bb60` end with it): its group
    /// lists take it again at their head.
    pub(super) fn relink(&mut self, unit: u32, link: &str) {
        for index in self.of_unit(unit) {
            if self.slots[index].link == link && !self.slots[index].ended {
                self.clock += 1;
                self.slots[index].linked = self.clock;
            }
        }
    }

    /// The owner event 4 of `0x9bbf40` -> `0xa58ab0` -> `0xa9af00`: the behaviors with `+0x78 & 8` take the
    /// new player in `+0x70` and join its lists.
    pub(super) fn owner_changed(&mut self, unit: u32, player: u8) {
        for index in self.of_unit(unit) {
            if self.slots[index].follow {
                self.clock += 1;
                self.slots[index].owner = player & 0x1f;
                if self.slots[index].applied != [0; 17] {
                    self.slots[index].applied[usize::from(player).min(16)] = 1;
                }
                self.slots[index].linked = self.clock;
            }
        }
    }

    /// `0xc1c2f0`: the behavior `link` of `unit` ends; the object stays until its unit's pass.
    pub(super) fn end(&mut self, unit: u32, link: &str) {
        let found = self.of_unit(unit).into_iter()
            .find(|&i| self.slots[i].link == link && !self.slots[i].ended);
        if let Some(index) = found {
            self.slots[index].ended = true;
        }
    }

    /// `0xc3a760` ends with `+0xc4 = +0xc0` for every due token counter of `unit`.
    pub(super) fn count_tokens(&mut self, tag: u32, unit: &mut Unit, game_loop: u32) {
        for index in self.of_unit(tag) {
            let slot = &mut self.slots[index];
            if slot.class != "CBehaviorTokenCounter" || slot.ended || slot.update_from > game_loop {
                continue;
            }
            let state = unit.token_counters.get_mut(&slot.link);
            let Some(value) = state.as_ref().map(|state| state.value).or_else(|| unit.tokens.get(&slot.link).copied()) else {
                continue;
            };
            slot.counted = Some(value);
            if let Some(state) = state {
                state.previous = value;
            }
        }
    }

    pub(super) fn is_dead_disabled(&self, unit: u32, link: &str) -> bool {
        self.of_unit(unit).into_iter()
            .any(|i| self.slots[i].link == link && self.slots[i].dead_disabled && !self.slots[i].ended)
    }

    pub(super) fn disable_dead(&mut self, catalog: &ScriptCatalog, unit: u32) {
        for index in self.of_unit(unit) {
            let slot = &mut self.slots[index];
            let enabled = catalog.get("behavior", &slot.link, "BehaviorFlags[EnabledWhileDead]").is_ok_and(|value| value == "1");
            if !enabled && !slot.ended {
                slot.dead_disabled = true;
            }
        }
    }

    /// The trail behaviors of `unit` due for their update.
    pub(super) fn trails(&self, unit: u32, game_loop: u32) -> Vec<(usize, String)> {
        self.of_unit(unit).into_iter()
            .filter(|&i| {
                let slot = &self.slots[i];
                slot.class == "CBehaviorTrail" && !slot.ended && !slot.stopped && slot.update_from <= game_loop
            })
            .map(|i| (i, self.slots[i].link.clone()))
            .collect()
    }

    /// `0xc37ae0`: a failing remove validator stops the trail, a failing disable validator counts into `+0x49`.
    /// Otherwise `0xc378a0` samples the unit.
    pub(super) fn update_trail(
        &mut self,
        startup: &StartupWorld,
        index: usize,
        removed: bool,
        disabled: bool,
        pose: &Pose,
        order: u32,
    ) -> Result<(), u32> {
        let slot = &mut self.slots[index];
        if removed {
            slot.stopped = true;
            return Ok(());
        }
        slot.disabled = disabled;
        if disabled {
            return Ok(());
        }
        behavior_trail::update(startup, &slot.link, &mut slot.trail, &slot.born, pose, order)
    }

    /// `0xa5a570`'s gate: `+0x18` has been reached.
    pub(super) fn due(&self, unit: u32, link: &str, game_loop: u32) -> bool {
        self.of_unit(unit).into_iter()
            .find(|&i| self.slots[i].link == link && !self.slots[i].ended)
            .is_none_or(|i| self.slots[i].update_from <= game_loop)
    }

    pub(super) fn set_disabled(&mut self, unit: u32, link: &str, disabled: bool) {
        for index in self.of_unit(unit) {
            if self.slots[index].link == link && !self.slots[index].ended {
                self.slots[index].disabled = disabled;
            }
        }
    }

    /// `0xc1adf0` keeps the unit `TimeScaleSource` selects from the stack's context at `+0x30`, 0 without one.
    pub(super) fn time_scale(
        &mut self,
        catalog: &ScriptCatalog,
        unit: u32,
        link: &str,
        stack: u64,
        caster: u32,
    ) -> Result<(), String> {
        let (_, layers) = catalog.record_layers("behavior", link)?;
        let field = super::replay_effects::field;
        let effect = field(&layers, "TimeScaleSource.Effect").is_some_and(|effect| !effect.is_empty());
        let value = field(&layers, "TimeScaleSource.Value").or_else(|| field(&layers, "TimeScaleSource"));
        let selected = match value {
            _ if effect => None,
            None | Some("Target") => return Ok(()),
            Some("Caster") => Some(caster),
            Some(_) => None,
        };
        let found = self.of_unit(unit).into_iter()
            .find(|&i| self.slots[i].link == link && !self.slots[i].ended);
        if let Some(index) = found {
            self.slots[index].time_scales.push((stack, selected));
        }
        Ok(())
    }

    /// `0xc1b620`: the stack is marked removed (`+0x4e`, state 2) and keeps its place until `vt+0x90`.
    pub(super) fn ghost(&mut self, unit: u32, link: &str, stack: &BuffStack) {
        let found = self.of_unit(unit).into_iter()
            .find(|&i| self.slots[i].link == link && !self.slots[i].ended);
        if let Some(index) = found {
            self.slots[index].ghosts.push(StackRecord::of(stack, true));
        }
    }

    /// `0xc147c0`: `vt+0x90` of the behaviors of `unit` drops the marked stacks.
    pub(super) fn sweep(&mut self, unit: u32) {
        for index in self.of_unit(unit) {
            self.slots[index].ghosts.clear();
        }
    }

    /// `0xa5a570`: the behaviors marked for destruction (`+0x78 & 2`) leave the container and their slots
    /// (`0xa95f90`) in container order, after `vt+0x90`.
    pub(super) fn destroy_ended(&mut self, unit: u32) -> Result<(), String> {
        for index in self.of_unit(unit) {
            if self.slots[index].ended {
                self.free_slot(index as u32)?;
            }
        }
        Ok(())
    }

    /// `0xa95f90u32`: unlink from active and retire the slot. The generation is
    /// advanced as `(((g+1)^g)&0x3ffffu32)^g`; exhausted generations go to list 3.
    pub(super) fn free_slot(&mut self, index: u32) -> Result<(), String> {
        let idx = index as usize;
        if idx >= self.slots.len() || !self.is_live(idx, &self.slots[idx]) {
            return Err("behavior pool free: 0xa95f90u32".to_owned());
        }
        self.slots[idx].live = false;
        self.slots[idx].node = None;
        self.slots[idx].unit = 0;
        self.slots[idx].link.clear();
        self.unlink_list(idx, 0);
        let low = self.slots[idx].tag & GEN_MASK;
        let next = (((low.wrapping_add(1)) ^ low) & GEN_MASK) ^ low;
        self.slots[idx].tag = (self.slots[idx].tag & !GEN_MASK) | next;
        if next < GEN_MASK {
            self.push_list(idx, 1);
        } else {
            self.push_list(idx, 3);
        }
        Ok(())
    }

    /// `0xa9b400u32`: move retired slots to the reusable free list (head-first).
    pub(super) fn retire_freed(&mut self) {
        while let Some(index) = self.pop_list(1) {
            self.push_list(index, 2);
        }
        // 0xa95b90: the free and exhausted slots at the end of the table leave it (`[0x364f670]`); their tag
        // keeps the generation alone.
        while self.limit != 0 {
            let index = self.limit as usize - 1;
            let tag = self.slots[index].tag;
            if (tag >> INDEX_SHIFT) == index as u32 {
                break;
            }
            self.unlink_list(index, if tag & GEN_MASK != GEN_MASK { 2 } else { 3 });
            self.slots[index].tag &= GEN_MASK;
            self.limit -= 1;
        }
    }

    /// Free the behavior slots of a removed unit (`0xa5a570u32` / `0xa57c80u32`).
    pub(super) fn free_unit(&mut self, unit: u32) -> Result<(), String> {
        // 0xa57c20 frees them in container order.
        for index in self.of_unit(unit) {
            self.free_slot(index as u32)?;
        }
        Ok(())
    }

    fn buff_enabled(unit: &Unit, link: &str) -> bool {
        unit.applied_buff_slots
            .get(link)
            .is_some_and(|slots| slots.iter().any(|&count| count != 0))
    }

    fn periodic_effect(catalog: &ScriptCatalog, link: &str) -> Result<bool, String> {
        let (_, layers) = catalog.record_layers("behavior", link)?;
        Ok(super::replay_effects::field(&layers, "PeriodicEffect")
            .is_some_and(|effect| !effect.is_empty()))
    }

    fn token_face(catalog: &ScriptCatalog, link: &str) -> Result<Option<u16>, u32> {
        let (_, layers) = catalog.record_layers("behavior", link).map_err(|_| 0x5ec230u32)?;
        let face = super::replay_effects::field(&layers, "Face").unwrap_or("");
        if face.is_empty() || face == "##id##" || face.eq_ignore_ascii_case("none") {
            return Ok(None);
        }
        let face = catalog.substitute_tokens("behavior", link, face);
        let order = catalog.link_order.as_ref().ok_or(0x5ec230u32)?;
        Ok(order
            .probe_index("Button", &face)
            .and_then(|index| u16::try_from(index).ok()))
    }

    /// Whether a behavior starting with no XP has a level (`0xbfe480`: the first requirement is not above 0).
    fn reaches_level(catalog: &ScriptCatalog, link: &str) -> bool {
        catalog.array_count("behavior", link, "VeterancyLevelArray").is_ok_and(|count| count != 0)
            && catalog.get("behavior", link, "VeterancyLevelArray[0].MinVeterancyXP")
                .map_or(true, |text| text.trim() == "0")
    }

    /// `0xbfb7f0`: `+0xc8`, `+0xcc` (the XP, 20.12), `+0xd0` (the level index), `+0xd4`, `+0xd8` and the empty
    /// overrides. `0xbfe480` walks the levels: `+0xd4` keeps the last requirement it computed, `+0xd8` the one
    /// before; `0xbfd910` sums them with `Flags[CombineXP]` (`+0x1c0 & 2`).
    fn veterancy_body(
        catalog: &ScriptCatalog,
        unit: &Unit,
        link: &str,
    ) -> Result<([u32; 5], Vec<[u32; 2]>), u32> {
        let count = catalog
            .array_count("behavior", link, "VeterancyLevelArray")
            .map_err(|_| 0xbfd3f0u32)?;
        let xp = unit.experience.get(link).copied().unwrap_or(0);
        let (_, layers) = catalog.record_layers("behavior", link).map_err(|_| 0xbfd3f0u32)?;
        let mut combine = false;
        for record in &layers {
            for node in record.nodes.iter() {
                if node.path.as_ref() == "Flags" && node.attribute("index") == Some("CombineXP") {
                    combine = node.attribute("value") == Some("1");
                }
            }
        }
        let (mut level, mut current, mut previous, mut sum) = (u32::MAX, 0u32, 0u32, 0u32);
        for index in 0..count {
            let path = format!("VeterancyLevelArray[{index}].MinVeterancyXP");
            let value: u32 = match catalog.get("behavior", link, &path) {
                Ok(text) => text.trim().parse().map_err(|_| 0xbfd3f0u32)?,
                Err(_) => 0,
            };
            sum = sum.wrapping_add(value);
            previous = current;
            current = if combine { sum } else { value };
            if xp < current.wrapping_shl(12) as i32 {
                break;
            }
            level = index as u32;
        }
        Ok(([0, xp as u32, level, current, previous], Vec::new()))
    }

    /// `CBehaviorAbility +0xe4` (`0xc10290`): the record's `Slot`, or with `Flags[UseFirstDynamicSlot]` what
    /// `0xa5abb0` picks: the first of `Dynamic1..6` (30..35) that no earlier behavior of the unit took and the
    /// card does not disable. Named cards and `DisabledSlots` are not ported.
    fn command_slot(&self, catalog: &ScriptCatalog, unit: &Unit, slot: &BehaviorSlot) -> Result<i32, u32> {
        let mut taken = Vec::new();
        for index in self.of_unit(slot.unit) {
            let other = &self.slots[index];
            if other.class != "CBehaviorAbility" || other.ended {
                continue;
            }
            let (_, layers) = catalog.record_layers("behavior", &other.link).map_err(|_| 0xc10290u32)?;
            let dynamic = layers.iter().flat_map(|record| record.nodes.iter()).any(|node| {
                node.path.as_ref() == "Flags" && node.attribute("index") == Some("UseFirstDynamicSlot")
                    && node.attribute("value") == Some("1")
            });
            let value = if dynamic {
                if super::replay_effects::field(&layers, "CardId").is_some_and(|card| !card.is_empty()) {
                    return Err(0xa5abb0u32);
                }
                let (_, types) = catalog.record_layers("unit", &unit.unit_type).map_err(|_| 0xa5abb0u32)?;
                if types.iter().flat_map(|record| record.nodes.iter())
                    .any(|node| node.path.starts_with("CardLayouts.DisabledSlots"))
                {
                    return Err(0xa5abb0u32);
                }
                (30..36).find(|value| !taken.contains(value)).unwrap_or(-1)
            } else {
                match super::replay_effects::field(&layers, "Slot").filter(|name| !name.is_empty()) {
                    None => -1,
                    Some(name) => ENUM_ENTRIES.iter()
                        .find(|(kind, _, entry)| *kind == "ECommandSlot" && *entry == name)
                        .map(|&(_, value, _)| value)
                        .ok_or(0xc10290u32)?,
                }
            };
            if std::ptr::eq(other, slot) {
                return Ok(value);
            }
            taken.push(value);
        }
        Err(0xc10290u32)
    }

    /// Encode one live behavior body after the catalog link short.
    fn encode_payload(
        &self,
        catalog: &ScriptCatalog,
        units: &UnitPool,
        abilities: &Costs,
        startup: &StartupWorld,
        slot: &BehaviorSlot,
    ) -> Result<Vec<u8>, u32> {
        let unit = units.get(slot.unit).ok_or(0xa9ac10u32)?;
        let mut out = Vec::with_capacity(225);
        let mut put_u16 = |out: &mut Vec<u8>, v: u16| out.extend_from_slice(&v.to_le_bytes());
        let mut put_u32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());

        let buff = slot.class == "CBehaviorBuff" && !slot.ended;
        let applied = if buff {
            unit.applied_buff_slots
                .get(&slot.link)
                .copied()
                .unwrap_or([0; 17])
        } else {
            slot.applied
        };
        let stacks: &[BuffStack] = if buff {
            unit.buffs.get(&slot.link).map_or(&[], Vec::as_slice)
        } else {
            &[]
        };
        let update_from = stacks.first().map_or(slot.update_from, |s| s.update_from);
        // The list `+0xc0` with the marked stacks, in the order they were added.
        let mut list: Vec<StackRecord> = stacks.iter().map(|stack| StackRecord::of(stack, false))
            .chain(slot.ghosts.iter().copied())
            .collect();
        list.sort_by_key(|stack| stack.id);
        put_u32(&mut out, update_from);
        out.push(u8::from(slot.disabled) + u8::from(slot.dead_disabled)); // +0x49
        for v in applied {
            put_u16(&mut out, v);
        }
        put_u16(&mut out, slot.link_index);
        out.push(slot.owner);
        let active = buff && applied.iter().any(|&v| v != 0);
        let periodic = if slot.class == "CBehaviorBuff" {
            Self::periodic_effect(catalog, &slot.link).map_err(|_| 0xa9bc50u32)?
        } else {
            false
        };
        let flags = if slot.follow { 0x08u8 } else { 0 }
            | if active || slot.disabled { 0x40 } else { 0 }
            | if periodic || slot.stopped { 0x80 } else { 0 };
        out.extend_from_slice(&[flags, 0, 0, 0]);
        put_u32(&mut out, 0); // +0x7c
        out.push(slot.at_80); // +0x80
        // +0x88 LinkedLists (0xb770f0u32): both id lists are empty, both row lists absent.
        out.extend_from_slice(&[0u8; 10]);

        match slot.class.as_str() {
            "CBehaviorBuff" => {
                put_u32(&mut out, list.len() as u32);
                for stack in &list {
                    put_u32(&mut out, stack.duration);
                    // +0x30, TimeScaleSource tag (`0xa23e10`; other selectors are not ported).
                    let time_scale = slot.time_scales.iter().find(|(id, _)| *id == stack.id)
                        .map_or(Ok(slot.unit), |(_, tag)| tag.ok_or(0xa23e10u32))?;
                    put_u32(&mut out, time_scale);
                    put_u32(&mut out, 0); // +0x34
                    put_u32(&mut out, stack.remaining); // +0x38
                    put_u32(&mut out, stack.periodic_remaining); // +0x3c
                    put_u32(&mut out, stack.periodic_count); // +0x40
                    put_u32(&mut out, 0); // +0x44
                    put_u32(&mut out, 0); // +0x48
                    let caster_player = stack.caster_player;
                    out.extend_from_slice(&[caster_player, caster_player, u8::from(stack.removed), stack.state]);
                }
                for v in applied {
                    put_u16(&mut out, v);
                }
                let enabled = stacks.iter().filter(|s| s.state == 0).count();
                put_u16(&mut out, u16::try_from(list.len()).unwrap_or(u16::MAX));
                put_u16(&mut out, u16::try_from(enabled).unwrap_or(u16::MAX));
                out.extend_from_slice(&[0x10, 0x10]);
                out.extend_from_slice(&[0u8; 12]); // +0xf8[3]
                out.extend_from_slice(&[0u8; 68]); // +0x104[17]
                put_u32(&mut out, 0); // +0x148
            }
            "CBehaviorUnitTracker" => {
                let state = unit.unit_trackers.get(&slot.link);
                // A shared tracker works on its link's list (`0xb1fc40`), so the hashed `+0xb8` stays empty and
                // `+0x110` is that list's handle (`0xb1f9b0`: index << 23 | generation).
                let shared = state.is_some_and(|s| s.shared);
                let handle = if shared {
                    if units.tracker_slot_retired {
                        return Err(0xb1f6b0u32);
                    }
                    let index = units.shared_trackers.iter().position(|list| list.link == slot.link);
                    ((index.ok_or(0xb1f6b0u32)? as u32) << 23) | 1
                } else {
                    0
                };
                let tracked: &[u32] = state.filter(|s| !s.shared).map_or(&[], |s| s.tracked.as_slice());
                let inline = tracked.len().min(8);
                out.push(inline as u8);
                for &v in &tracked[..inline] {
                    put_u32(&mut out, v);
                }
                put_u32(&mut out, (tracked.len() - inline) as u32);
                for &v in &tracked[inline..] {
                    put_u32(&mut out, v);
                }
                put_u32(&mut out, handle); // +0x110
            }
            "CBehaviorTokenCounter" => {
                let face = Self::token_face(catalog, &slot.link)?;
                put_u16(&mut out, face.unwrap_or(u16::MAX));
                let spec = catalog.token_counter(&slot.link).map_err(|_| 0xc39720u32)?;
                let initial = spec.initial_value();
                let stored = unit.token_counters.get(&slot.link);
                let value = stored
                    .map(|state| state.value)
                    .or_else(|| unit.tokens.get(&slot.link).copied())
                    .unwrap_or(initial);
                let previous = slot.counted.unwrap_or(initial);
                let at_min = stored.map_or(value <= spec.min, |state| state.at_min);
                let at_max = stored.map_or(spec.max <= value, |state| state.at_max);
                put_u32(&mut out, value as u32);
                put_u32(&mut out, previous as u32);
                put_u16(&mut out, u16::from(at_min));
                put_u16(&mut out, u16::from(at_max));
            }
            "CBehaviorVeterancy" => {
                let (words, pairs) = Self::veterancy_body(catalog, unit, &slot.link)?;
                for word in words {
                    put_u32(&mut out, word);
                }
                put_u32(&mut out, pairs.len() as u32);
                for [a, b] in pairs {
                    put_u32(&mut out, a);
                    put_u32(&mut out, b);
                }
            }
            "CBehaviorClickResponse" => {
                put_u32(&mut out, 0);
                put_u32(&mut out, 0);
                put_u32(&mut out, 0);
            }
            // 0xc35ae0: the common body and `+0xc0`, a bit per blocked offset.
            "CBehaviorPathingTypeProbes" => {
                let hits = unit.pathing_probes.iter()
                    .find(|(name, _)| *name == slot.link)
                    .map_or(0, |(_, hits)| *hits);
                put_u32(&mut out, hits);
            }
            // 0xc0f880: the common body, the count `+0xc0`, the (ability tag, button) pairs `+0xc4` and `+0xe4`.
            "CBehaviorAbility" => {
                let (_, layers) = catalog.record_layers("behavior", &slot.link).map_err(|_| 0xc10290u32)?;
                let command_slot = self.command_slot(catalog, unit, slot)?;
                let mut pairs = Vec::new();
                for (index, button) in ScriptCatalog::array_slots(&layers, "Buttons").map_err(|_| 0xc10290u32)? {
                    let Some((link, _)) = button.attribute("AbilCmd").and_then(|value| value.split_once(',')) else {
                        continue;
                    };
                    if let Some(tag) = abilities.tag_of(slot.unit, link) {
                        pairs.push((tag, index as u32));
                    }
                }
                put_u32(&mut out, pairs.len() as u32);
                for (tag, index) in pairs {
                    put_u32(&mut out, tag);
                    put_u32(&mut out, index);
                }
                put_u32(&mut out, command_slot as u32);
            }
            "CBehaviorTrail" => behavior_trail::body(startup, &slot.link, slot.trail.as_deref(), &slot.born, &mut out)?,
            _ => return Err(0xa93f90u32),
        }
        Ok(out)
    }

    /// Encode the 16 player lists of every Behavior catalog group.
    fn encode_groups(
        &self,
        catalog: &ScriptCatalog,
        units: &UnitPool,
    ) -> Result<Vec<[Vec<u32>; 16]>, u32> {
        let count = Self::behavior_link_count(catalog)?;
        let mut groups: Vec<[Vec<u32>; 16]> = (0..count)
            .map(|_| std::array::from_fn(|_| Vec::new()))
            .collect();
        let mut order: Vec<usize> = (0..self.slots.len())
            .filter(|&i| self.slots[i].live && self.is_live(i, &self.slots[i]))
            .collect();
        order.sort_unstable_by_key(|&i| self.slots[i].linked);
        for index in order {
            let slot = &self.slots[index];
            let link = usize::from(slot.link_index);
            if link >= groups.len() {
                return Err(0xa9c730u32);
            }
            if slot.ended {
                continue;
            }
            if slot.class == "CBehaviorBuff" {
                let Some(unit) = units.get(slot.unit) else {
                    return Err(0xa9c730u32);
                };
                let applied = unit
                    .applied_buff_slots
                    .get(&slot.link)
                    .copied()
                    .unwrap_or([0; 17]);
                for player in 0..16usize {
                    if applied[player] != 0 {
                        groups[link][player].push(slot.tag);
                    }
                }
            } else {
                let player = usize::from(slot.owner & 0x0f);
                groups[link][player].push(slot.tag);
            }
        }
        Ok(groups)
    }

    /// Emit `Input::Pool68` if every live slot body and the catalog groups are known.
    pub(super) fn emit(
        &self,
        catalog: &ScriptCatalog,
        units: &UnitPool,
        abilities: &Costs,
        startup: &StartupWorld,
        mut emit: impl FnMut(Input<'_>),
    ) -> Result<(), u32> {
        if let Some(rva) = self.missing_payload {
            return Err(rva);
        }
        let groups = self.encode_groups(catalog, units)?;
        let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(self.slots.len());
        let mut catalogs: Vec<u16> = Vec::with_capacity(self.slots.len());
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.live && self.is_live(index, slot) {
                payloads.push(self.encode_payload(catalog, units, abilities, startup, slot)?);
                catalogs.push(slot.link_index);
            } else {
                payloads.push(Vec::new());
                catalogs.push(u16::MAX);
            }
        }
        let list_refs: Vec<[&[u32]; 16]> = groups
            .iter()
            .map(|group| std::array::from_fn(|i| group[i].as_slice()))
            .collect();
        let children: Vec<Child<'_>> = catalogs
            .iter()
            .zip(&payloads)
            .map(|(&link, payload)| Child::Behavior {
                catalog: Field::Short(link),
                payload: Field::Bytes(payload),
            })
            .collect();
        let slots: Vec<Slot<'_>> = self
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| Slot {
                tag: slot.tag,
                links: [slot.next, slot.prev],
                payload: if slot.live && self.is_live(index, slot) {
                    Field::Child(&children[index])
                } else {
                    Field::Words(&[])
                },
            })
            .collect();
        emit(Input::Pool68(
            &Pool {
                limit: self.limit,
                slots: &slots,
                head: self.head,
                tail: self.count,
                count: self.serial,
            },
            &list_refs,
        ));
        Ok(())
    }

    /// Diagnostic dump used by `TANK_DBG_BP68_OUT` to compare with probe traces.
    pub(super) fn debug_dump(&self, catalog: &ScriptCatalog, units: &UnitPool, abilities: &Costs, startup: &StartupWorld, game_loop: u32) -> Value {
        let mut slots = Vec::new();
        for (index, slot) in self.slots.iter().enumerate() {
            let live = slot.live && self.is_live(index, slot);
            let payload = if live {
                self.encode_payload(catalog, units, abilities, startup, slot)
                    .map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
                    .unwrap_or_else(|rva| format!("missing:0x{rva:x}"))
            } else {
                String::new()
            };
            let mut fields = serde_json::Map::new();
            if slot.class == "CBehaviorBuff" {
                if let Ok((_, layers)) = catalog.record_layers("behavior", &slot.link) {
                    for path in ["InitialEffect", "RefreshEffect", "PeriodicEffect", "FinalEffect", "ExpireEffect", "TimeScaleSource", "TimeScaleSource.Value", "TimeScaleSource.Effect"] {
                        if let Some(value) = super::replay_effects::field(&layers, path) {
                            fields.insert(path.to_owned(), json!(value));
                        }
                    }
                }
            }
            slots.push(json!({
                "index": index,
                "tag": slot.tag,
                "next": slot.next,
                "prev": slot.prev,
                "unit": slot.unit,
                "link": slot.link,
                "link_index": slot.link_index,
                "class": slot.class,
                "owner": slot.owner,
                "update_from": slot.update_from,
                "live": live,
                "payload": payload,
                "fields": fields,
            }));
        }
        json!({
            "loop": game_loop,
            "limit": self.limit,
            "capacity": self.capacity,
            "serial": self.serial,
            "head": self.head,
            "count": self.count,
            "slots": slots,
        })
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
