//! The life of an effect context (Base98785 pool `0x2f6feb0`), what the location revisions of a persistent (CRC word
//! `+0x88`) are read from.
//!
//! - `0xa1c460` makes a context: revisions `+0x268` (source) and `+0x26c` (target) 0. A root (`0x9b2bb0`) then gets both
//!   slots from its maker, each through `revision += 1` and link 0.
//! - `0xa1e580` -> `0xa22660` makes a child: both slots copied, revisions 1, links `+0x266 = 1`, `+0x267 = 3` (the kind
//!   of the parent's slot it follows). The child also becomes a first holder of the parent's marker record (`+0x248`).
//! - A slot setter (`0xb31990` source, `0xb31a10` target, `0xa24460`, `0xa94d90` both, and inlined ones) adds 1 to the
//!   revision and stores its link argument, 0 for a context without a parent.
//! - The last holder of a context gone (`0xa21de0`, `0xa1eb80`), `0xa1e3a0` walks its descendants, through dead ones to
//!   the first living of each branch: their revisions become 0 and a link other than the dying context's becomes 0. A
//!   living context holds the root of its tree (`0xa21ee0`), so a root dies last.
//! - `0xa204d0`, at the end of a loop, walks the living contexts in the order they were made: `0xa24020` takes the
//!   nearest living ancestor and `0xa21cf0` copies the slot a link names, with its revision, when that differs.
//!   Then `0x63f3b0` takes the unit's point and owner again, not its facing; a unit that is gone leaves the slot its
//!   last ones, with the tag 0 and the flags `0x60` -> `0x120`.

use std::sync::{Arc, Mutex, Weak};

/// The unit (0 for none) or the point of a slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Slot {
    pub(super) unit: u32,
    pub(super) point: Option<[i32; 3]>,
}

impl Slot {
    /// `+0x20 & 0x30`: a slot with neither is never copied.
    pub(super) fn is_set(self) -> bool {
        self.unit != 0 || self.point.is_some()
    }
}

/// A root's `+0x238`: the point and the facing its caster had when the root was made (`0xa22f90` -> `0x751930`). It
/// names no unit and nothing refreshes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Origin {
    pub(super) point: [i32; 3],
    pub(super) facing: i32,
    /// `+0x13c`, the creator: the player of `+0x238` unless the maker of the root names another.
    pub(super) player: u8,
    /// The type of the unit (`+0x8`).
    pub(super) link: Option<u16>,
}

/// What the effect history (`0xb4fc70`) reads from a context.
#[derive(Clone, Debug, Default)]
pub(super) struct Notes {
    /// `+0x178`: when it was made, `loop << 8`.
    pub(super) time: u32,
    /// `+0x1a0` the effect it runs, `+0x198` the behavior.
    pub(super) effect: Option<u16>,
    pub(super) behavior: Option<u16>,
    /// `+0x1d4..+0x248` in the order of `0xa1e070`.
    pub(super) sums: [u32; 21],
    /// `+0x128` and `+0x130` of a root.
    pub(super) ability: Option<u16>,
    pub(super) weapon: Option<u16>,
}

/// The links the setters of a launch store: `None` for a slot the launch leaves alone.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Setters {
    pub(super) source: Option<u8>,
    pub(super) target: Option<u8>,
}

impl Setters {
    pub(super) const BOTH: Self = Self { source: Some(0), target: Some(0) };
    pub(super) const fn target(link: u8) -> Self {
        Self { source: None, target: Some(link) }
    }
}

struct State {
    alive: bool,
    holder: Weak<Holder>,
    parent: Option<Life>,
    children: Vec<Weak<Mutex<State>>>,
    slots: [Slot; 2],
    /// The location of a unit slot at the last end of a loop, `None` for one set since.
    seen: [Option<Seen>; 2],
    /// The facing of the unit when the slot was set (`+0x1c`, 26 bits).
    facing: [i32; 2],
    links: [u8; 2],
    revisions: [u32; 2],
    /// The end of a loop gave the slot another value than its effect run did.
    replaced: [bool; 2],
    /// Bit 5 of the root's `+0x120`: a TargetVectorLock cast launched the tree (`0xbaca25`).
    vector_lock: bool,
    /// Kept by the root.
    origin: Option<Origin>,
    /// The unit of the tree's creation location (tree `+0x288`, `0xa1c860`), 0 for none.
    origin_unit: u32,
    /// `+0x260` of the root, the focus: the point of its first target (`0xa23630`).
    focus: Option<Origin>,
    notes: Notes,
    /// `+0x265`: 0 for a root, one more than the parent's for a child (`0xa1e580`). `+0x264` is 0x14.
    depth: u8,
    /// `+0x258`: a child takes the parent's (`0xa22660`). `+0x25a` it does not.
    at_258: u16,
    at_25a: u16,
    /// `+0xf8`: the location a persistent keeps in its context (`0xa1f590`), never refreshed.
    at_f8: Option<Seen>,
    /// `+0x248`: the marker record the living context is a first holder of (`0xbf93b0`).
    marker: Option<Arc<u32>>,
}

/// A location as [`super::xray_words::write_location`] writes it.
pub(super) type Seen = [u8; 30];

/// The memory of a context, which a descendant keeps after its end.
#[derive(Clone)]
pub(super) struct Life(Arc<Mutex<State>>);

impl std::fmt::Debug for Life {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.0.lock().unwrap();
        write!(f, "Life({}, {:?}, {:?})", state.alive, state.links, state.revisions)
    }
}

struct Holder {
    life: Life,
    /// Let go after the context itself.
    _root: Option<Hold>,
}

/// A holder of a living context (`+0`).
#[derive(Clone)]
pub(super) struct Hold(Arc<Holder>);

impl Hold {
    pub(super) fn life(&self) -> &Life {
        &self.0.life
    }
}

impl std::fmt::Debug for Hold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Hold({:?})", self.0.life)
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let links = {
            let mut state = self.life.0.lock().unwrap();
            state.alive = false;
            state.marker = None;
            state.links
        };
        self.life.orphan(links);
    }
}

impl Life {
    fn new(parent: Option<&Life>) -> Self {
        let life = Self(Arc::new(Mutex::new(State {
            alive: false,
            holder: Weak::new(),
            parent: parent.cloned(),
            children: Vec::new(),
            slots: parent.map_or_else(Default::default, |parent| parent.0.lock().unwrap().slots),
            seen: parent.map_or_else(Default::default, |parent| parent.0.lock().unwrap().seen),
            facing: parent.map_or_else(Default::default, |parent| parent.0.lock().unwrap().facing),
            links: if parent.is_some() { [1, 3] } else { [0, 0] },
            revisions: [1, 1],
            replaced: [false; 2],
            vector_lock: parent.is_some_and(Life::vector_lock),
            depth: parent.map_or(0, |parent| parent.0.lock().unwrap().depth.wrapping_add(1)),
            at_258: parent.map_or(0, |parent| parent.0.lock().unwrap().at_258),
            at_25a: u16::MAX,
            at_f8: None,
            origin: None,
            origin_unit: 0,
            focus: None,
            notes: Notes {
                behavior: parent.and_then(|parent| parent.0.lock().unwrap().notes.behavior),
                ..Notes::default()
            },
            marker: parent.and_then(|parent| parent.0.lock().unwrap().marker.clone()),
        })));
        if let Some(parent) = parent {
            let mut state = parent.0.lock().unwrap();
            if state.children.len() % 32 == 31 {
                state.children.retain(|child| child.strong_count() != 0);
            }
            state.children.push(Arc::downgrade(&life.0));
        }
        life
    }

    fn parent(&self) -> Option<Life> {
        self.0.lock().unwrap().parent.clone()
    }

    fn root(&self) -> Option<Life> {
        let mut root = self.parent()?;
        while let Some(parent) = root.parent() {
            root = parent;
        }
        Some(root)
    }

    /// `0xa1e880` (`OrphanFromEffectChain`): the new root takes from `from` the slots, behavior and `+0x258`
    /// (`0xa22660`), and the tree's origin, focus, ability and weapon.
    pub(super) fn adopt(&self, from: &Life) {
        let (origin, focus) = (from.origin(), from.focus());
        let tree = from.root().unwrap_or_else(|| from.clone());
        let (ability, weapon, origin_unit) = {
            let tree = tree.0.lock().unwrap();
            (tree.notes.ability, tree.notes.weapon, tree.origin_unit)
        };
        let from = from.0.lock().unwrap();
        let mut state = self.0.lock().unwrap();
        (state.slots, state.seen, state.facing) = (from.slots, from.seen, from.facing);
        (state.at_258, state.origin, state.focus) = (from.at_258, origin, focus);
        state.origin_unit = origin_unit;
        (state.notes.behavior, state.notes.ability, state.notes.weapon) = (from.notes.behavior, ability, weapon);
    }

    /// Another holder of the context.
    pub(super) fn hold(&self) -> Hold {
        if let Some(holder) = self.0.lock().unwrap().holder.upgrade() {
            return Hold(holder);
        }
        let root = self.root().map(|root| root.hold());
        let holder = Arc::new(Holder { life: self.clone(), _root: root });
        let mut state = self.0.lock().unwrap();
        state.alive = true;
        state.holder = Arc::downgrade(&holder);
        Hold(holder)
    }

    /// A root with its behavior link already set (`+0x198`, `0xa57ad0`): `0xc1adf0` keeps it instead of a child.
    pub(super) fn is_behavior_root(&self) -> bool {
        let state = self.0.lock().unwrap();
        state.parent.is_none() && state.notes.behavior.is_some()
    }

    /// A location that names no unit (`0x20497e0`, a player as the caster of a behavior), written as it is.
    pub(super) fn set_place(&self, slot: usize, place: Seen) {
        let mut state = self.0.lock().unwrap();
        state.slots[slot] = Slot::default();
        state.seen[slot] = Some(place);
    }

    pub(super) fn set_location_f8(&self, location: Seen) {
        self.0.lock().unwrap().at_f8 = Some(location);
    }

    /// `+0x258` (`0xa96180`, `0xb56620`), before the context has children.
    pub(super) fn set_periods(&self, count: u16, listed: u16) {
        let mut state = self.0.lock().unwrap();
        (state.at_258, state.at_25a) = (count, listed);
    }

    pub(super) fn vector_lock(&self) -> bool {
        self.0.lock().unwrap().vector_lock
    }

    /// On a root before it has children, which take the flag from it.
    pub(super) fn set_vector_lock(&self, lock: bool) {
        self.0.lock().unwrap().vector_lock = lock;
    }

    /// `0xa241f0`: the target location set again (`+0xa8`), its revision (`+0x26c`) one up.
    pub(super) fn retarget(&self) {
        let mut state = self.0.lock().unwrap();
        state.revisions[1] = state.revisions[1].wrapping_add(1);
    }

    pub(super) fn set_origin(&self, unit: u32, origin: Option<Origin>) {
        let mut state = self.0.lock().unwrap();
        (state.origin_unit, state.origin) = (unit, origin);
    }

    /// `0xa23630`: the first target of a root; other contexts leave it alone.
    pub(super) fn set_focus(&self, focus: Option<Origin>) {
        if self.root().is_none() {
            let mut state = self.0.lock().unwrap();
            state.focus = state.focus.or(focus);
        }
    }

    pub(super) fn note(&self, write: impl FnOnce(&mut Notes)) {
        write(&mut self.0.lock().unwrap().notes);
    }

    pub(super) fn notes(&self) -> Notes {
        self.0.lock().unwrap().notes.clone()
    }

    pub(super) fn root_notes(&self) -> Notes {
        self.root().as_ref().unwrap_or(self).notes()
    }

    pub(super) fn focus(&self) -> Option<Origin> {
        self.root().as_ref().unwrap_or(self).0.lock().unwrap().focus
    }

    /// The origin of the tree.
    pub(super) fn origin(&self) -> Option<Origin> {
        self.root().as_ref().unwrap_or(self).0.lock().unwrap().origin
    }

    /// `0xa22ce0`.
    pub(super) fn set_marker(&self, marker: Arc<u32>) {
        self.0.lock().unwrap().marker = Some(marker);
    }

    pub(super) fn marker(&self) -> Option<u32> {
        self.0.lock().unwrap().marker.as_deref().copied()
    }

    fn orphan(&self, links: [u8; 2]) {
        let children: Vec<_> = self.0.lock().unwrap().children.iter().filter_map(Weak::upgrade).map(Life).collect();
        for child in children {
            let mut state = child.0.lock().unwrap();
            if state.alive {
                for (link, dying) in state.links.iter_mut().zip(links) {
                    if *link != dying {
                        *link = 0;
                    }
                }
                state.revisions = [0, 0];
            } else {
                drop(state);
                child.orphan(links);
            }
        }
    }

    /// The setters of the launch, then the values both slots have when its effect starts.
    /// `facing`: those of the units in them.
    pub(super) fn launch(&self, setters: Setters, slots: [Slot; 2], facing: [i32; 2]) {
        let mut state = self.0.lock().unwrap();
        let child = state.parent.is_some();
        for (i, link) in [setters.source, setters.target].into_iter().enumerate() {
            if let Some(link) = link {
                state.revisions[i] = state.revisions[i].wrapping_add(1);
                state.links[i] = if child { link } else { 0 };
                state.seen[i] = None;
                state.facing[i] = facing[i];
            }
            if state.slots[i] != slots[i] {
                state.seen[i] = None;
                state.facing[i] = facing[i];
            }
        }
        state.slots = slots;
    }

    /// The slot and the revision a location of `kind` follows: 1 source, 3 target. The outer ones (2, 4) are not kept.
    pub(super) fn slot(&self, kind: u8) -> Result<Option<(Slot, u32)>, String> {
        let state = self.0.lock().unwrap();
        match kind {
            0 => Ok(None),
            1 => Ok(Some((state.slots[0], state.revisions[0]))),
            3 => Ok(Some((state.slots[1], state.revisions[1]))),
            _ => Err(format!("0xa21cf0: the outer slot of kind {kind}")),
        }
    }

    /// The location of the unit in the slot of `kind` (1 source, 3 target) at the last end of a loop.
    pub(super) fn seen(&self, kind: u8) -> Option<Seen> {
        self.0.lock().unwrap().seen[usize::from(kind == 3)]
    }

    /// The facing the slot of `kind` was set with.
    pub(super) fn facing(&self, kind: u8) -> i32 {
        self.0.lock().unwrap().facing[usize::from(kind == 3)]
    }

    /// `0x63f3b0` on both slots.
    fn look(&self, look: &mut dyn FnMut(u32) -> Result<Option<Seen>, String>) -> Result<(), String> {
        let mut state = self.0.lock().unwrap();
        for i in 0..2 {
            let unit = state.slots[i].unit;
            if unit == 0 {
                continue;
            }
            if let Some(mut seen) = look(unit)? {
                seen[19..23].copy_from_slice(&((state.facing[i] << 6) >> 6).to_le_bytes());
                state.seen[i] = Some(seen);
            } else if let Some(seen) = &mut state.seen[i] {
                seen[..4].fill(0);
                seen[27..].copy_from_slice(&[0x20, 1, 0]);
            }
        }
        Ok(())
    }

    /// The slots the end of a loop replaced.
    pub(super) fn replaced(&self) -> [Option<Slot>; 2] {
        let state = self.0.lock().unwrap();
        std::array::from_fn(|i| state.replaced[i].then_some(state.slots[i]))
    }

    fn follow(&self) -> Result<(), String> {
        let (mut ancestor, links) = {
            let state = self.0.lock().unwrap();
            (state.parent.clone(), state.links)
        };
        while let Some(life) = ancestor {
            if !life.0.lock().unwrap().alive {
                ancestor = life.parent();
                continue;
            }
            for (i, link) in links.into_iter().enumerate() {
                let Some((slot, revision)) = life.slot(link)? else { continue };
                let (seen, facing) = (life.seen(link), life.facing(link));
                let mut state = self.0.lock().unwrap();
                if slot.is_set() && state.revisions[i] != revision {
                    state.revisions[i] = revision;
                    state.replaced[i] |= state.slots[i] != slot;
                    state.slots[i] = slot;
                    state.seen[i] = seen;
                    state.facing[i] = facing;
                }
            }
            return Ok(());
        }
        Ok(())
    }
}

/// The living contexts in the order they were made (`0x35d1c20`).
#[derive(Default)]
pub(super) struct Contexts(Arc<Mutex<Vec<Weak<Mutex<State>>>>>);

impl Clone for Contexts {
    /// Another handle on the same list.
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

/// The location of a slot that holds no unit: default (`0xa1c460`), or a point.
fn unitless(point: Option<[i32; 3]>) -> Seen {
    let mut bytes = Vec::with_capacity(30);
    super::xray_words::write_location(&mut bytes, point.unwrap_or_default(), None, point.is_some());
    if point.is_some() {
        // A copied point keeps `+0x20` bit 4 alone.
        bytes[27] = 0x10;
    }
    bytes.try_into().expect("a location is 30 bytes")
}

impl Contexts {
    /// A context below `parent`, or a root whose maker set both slots, with its first holder.
    pub(super) fn make(&self, parent: Option<&Life>) -> (Life, Hold) {
        let life = Life::new(parent);
        self.0.lock().unwrap().push(Arc::downgrade(&life.0));
        let hold = life.hold();
        (life, hold)
    }

    /// CRC word 0x70 (`0xa1bbd0` -> `0xa18aa0`): the living contexts of the list, oldest first. `place` gives the
    /// location of a unit slot set since the last end of a loop.
    pub(super) fn sync_bytes(&self, place: &mut dyn FnMut(u32) -> Result<Option<Seen>, String>) -> Result<Vec<u8>, String> {
        let list = self.0.lock().unwrap();
        let mut out = Vec::with_capacity(list.len() * 406);
        for life in list.iter().filter_map(Weak::upgrade) {
            let life = Life(life);
            let tree = life.root().unwrap_or_else(|| life.clone());
            let (origin_unit, origin_facing) = {
                let tree = tree.0.lock().unwrap();
                (tree.origin_unit, tree.origin.map(|origin| origin.facing))
            };
            let state = life.0.lock().unwrap();
            if !state.alive {
                continue;
            }
            let mut slots = [[0u8; 30]; 2];
            for i in 0..2 {
                slots[i] = match (state.seen[i], state.slots[i]) {
                    (Some(seen), _) => seen,
                    (None, Slot { unit: 0, point }) => unitless(point),
                    (None, Slot { unit, .. }) => place(unit)?
                        .ok_or_else(|| "0xa18aa0: a context slot with a unit never seen".to_owned())?,
                };
                if state.slots[i].unit != 0 {
                    // `0xa24020`: a slot still at the place the tree was made at (`+4` bit 4 clear) is a copy of
                    // tree `+0x288` (`0x728620`), whose refresh (`0x63f3b0`) keeps the facing; a second slot
                    // equal to the first is a copy of that one.
                    let kept = if state.slots[0].unit == origin_unit { origin_facing } else { None };
                    let facing = match i {
                        1 if state.slots[1] != state.slots[0] => state.facing[1],
                        _ => kept.unwrap_or(state.facing[0]),
                    };
                    slots[i][19..23].copy_from_slice(&((facing << 6) >> 6).to_le_bytes());
                }
            }
            let count = state.holder.strong_count() as u16;
            // `+4`: 1 from `0xa20540`, 0x2000 from `0xa1c460`, bit 4 `0xa23630` (`+0xa8` differs from `+0x58`).
            let differ = state.slots[0] != state.slots[1];
            // `0xa22b40` takes 0x2000 off a child that gets its effect, unless a script waits for that effect.
            let kept = if state.parent.is_some() && state.notes.effect.is_some() { 0 } else { 0x2000 };
            // `0xa234e0`: bit 4 when `+0x58` is not the location the tree was made at (`0x63e790`).
            let moved = state.slots[0].unit != origin_unit;
            let flags = 1u16 | kept | if differ { 0x10 } else { 0 } | if moved { 4 } else { 0 };
            out.extend(count.to_le_bytes());
            out.extend(flags.to_le_bytes());
            // `+0x80` and `+0xd0` copy `+0x58` and `+0xa8` (`0xa234e0`, `0xa23630`); `+0xf8`, `+0x120`, `+0x148` default.
            for location in [slots[0], slots[0], slots[1], slots[1]] {
                out.extend(location);
            }
            out.extend(state.at_f8.unwrap_or_else(|| unitless(None)));
            for _ in 0..2 {
                out.extend(unitless(None));
            }
            for word in [0, 0, state.notes.time] {
                out.extend(word.to_le_bytes());
            }
            out.extend([0xff, 0xff, 0, 2]);
            out.extend(state.notes.behavior.unwrap_or(u16::MAX).to_le_bytes());
            out.extend(state.notes.effect.unwrap_or(u16::MAX).to_le_bytes());
            // The sums, by their fields (`0xa1e070`): kind k at these words from `+0x1d4`.
            let sums = state.notes.sums;
            if sums.iter().any(|&sum| sum != 0) {
                return Err("0xa18aa0: the damage sums of a living context".into());
            }
            // `+0x1a8`, the mask `+0x1ac`, `+0x1bc..+0x1d4` (`+0x1d0` = 0x1000 from `0xa1c460`).
            for word in [0u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x1000, 0] {
                out.extend(word.to_le_bytes());
            }
            out.extend([0; 6]);
            out.extend([0xff, 0]);
            // The count of the ids at `+0x1e0`, `+0x200..+0x214`, the vectors and `+0x250`.
            out.extend([0; 4 + 6 * 4 + 12 * 4 + 4]);
            out.extend(state.at_258.to_le_bytes());
            out.extend(state.at_25a.to_le_bytes());
            out.extend([state.depth, 0x14, state.links[0], state.links[1]]);
            for word in [state.revisions[0], state.revisions[1], 0x8000_0000, 0x8000_0000, 0x8000_0000, 0, u32::MAX] {
                out.extend(word.to_le_bytes());
            }
        }
        Ok(out)
    }

    /// `0xa204d0`. `look` gives the location of a unit, `None` when it is gone.
    pub(super) fn end_loop(&self, look: &mut dyn FnMut(u32) -> Result<Option<Seen>, String>) -> Result<(), String> {
        let mut list = self.0.lock().unwrap();
        list.retain(|life| life.upgrade().is_some_and(|life| life.lock().unwrap().alive));
        for life in list.iter().filter_map(Weak::upgrade) {
            let life = Life(life);
            life.follow()?;
            life.look(look)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Slot = Slot { unit: 7, point: None };

    #[test]
    fn an_ended_parent_hands_its_children_to_the_root() {
        // Join 662..664: the persistent below another one, [2, 1, 2] -> [0, 0, 0] -> [0, 1, 0].
        let contexts = Contexts::default();
        let (root, root_hold) = contexts.make(None);
        root.launch(Setters::default(), [HERE, HERE], [0, 0]);
        let (parent, parent_hold) = contexts.make(Some(&root));
        parent.launch(Setters::default(), [HERE, HERE], [0, 0]);
        let (child, _child_hold) = contexts.make(Some(&parent));
        child.launch(Setters::target(0), [HERE, HERE], [0, 0]);
        drop(root_hold);
        let revisions = || [1, 3].map(|kind| child.slot(kind).unwrap().unwrap().1);
        assert_eq!(revisions(), [1, 2]);
        contexts.end_loop(&mut |_| Ok(None)).unwrap();
        // Its source follows the parent's, which has the same revision.
        assert_eq!(revisions(), [1, 2]);
        drop(parent_hold);
        assert_eq!(revisions(), [0, 0]);
        contexts.end_loop(&mut |_| Ok(None)).unwrap();
        // The target's link was 0, the parent's was 3.
        assert_eq!(revisions(), [1, 0]);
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
