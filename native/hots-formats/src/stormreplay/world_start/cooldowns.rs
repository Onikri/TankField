//! Replay / world cooldown tracking and operations (`ECooldownOperation`).
//!
//! Standalone port from Heroes of the Storm build `98785`:
//! - `0xb77860`: holder cooldown apply wrapper — lazily allocates the cooldown store
//!   (`param_1[1] + 8`), notifies the host vtable hook `vt+0x50`, and delegates to the
//!   store mutation / notification logic (`0xb25530` + `0xb1aa80`).
//! - `0xb77a40`: holder cooldown lookup by link (returns `None` when the store is uninitialized
//!   or the link is absent; returns entries even when `current == 0`).
//! - `0xb25530`: cooldown store lookup, entry allocation (`0x30` bytes), `ECooldownOperation`
//!   arithmetic (`0..=6`), max-time tracking (`+0x1c`), zero clamping, and active transition
//!   detection.
//! - `0xb258a0`: intrusive doubly-linked list unlink + prepend (`head` = most recently created,
//!   `tail` = first inserted).
//! - `0xb1aa80`: active-state transition listener dispatch (`0xd0003` on inactive->active,
//!   `0xd0004` on active->inactive).

#![allow(dead_code)]

use std::fmt::Debug;

/// Event ID emitted via `0xb1aa80` when a cooldown transitions from `<= 0` to `> 0` (`0xd0003`).
pub const COOLDOWN_EVENT_ACTIVATED: u32 = 0x000d_0003;

/// Event ID emitted via `0xb1aa80` when a cooldown transitions from `> 0` to `<= 0` (`0xd0004`).
pub const COOLDOWN_EVENT_CLEARED: u32 = 0x000d_0004;

/// Cooldown modification operation (`ECooldownOperation`, `catalog-schema-98785.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CooldownOperation {
    Default = 0,
    Add = 1,
    Multiply = 2,
    Min = 3,
    Max = 4,
    Set = 5,
    Ignore = 6,
}

impl CooldownOperation {
    /// Converts a raw `i32` discriminant from engine data; fails closed (`None`) on unknown values.
    pub fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Default),
            1 => Some(Self::Add),
            2 => Some(Self::Multiply),
            3 => Some(Self::Min),
            4 => Some(Self::Max),
            5 => Some(Self::Set),
            6 => Some(Self::Ignore),
            _ => None,
        }
    }
}

/// Host hook invoked by `0xb77860` (`*(vt + 0x50)(holder)`) when the holder's cooldown store
/// is lazily allocated on first modification.
pub trait CooldownHost {
    fn on_cooldown_store_created(&mut self);
}

/// Null host implementation for callers that do not need the `vt+0x50` creation notification.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopCooldownHost;

impl CooldownHost for NoopCooldownHost {
    fn on_cooldown_store_created(&mut self) {}
}

/// A single active-state transition event emitted by `0xb77860` / `0xb25530` -> `0xb1aa80`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CooldownEvent<K> {
    pub link: K,
    pub event_id: u32,
    pub current: i32,
    pub max_time: i32,
}

/// Cooldown entry corresponding to the `0x30`-byte struct allocated at `0xb77860+0x55` / `0xb25530+0x3e`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CooldownEntry<K> {
    /// Entry key (`entry + 0x10`).
    pub link: K,
    /// Current remaining time in fixed-point ticks (`entry + 0x18`).
    pub current: i32,
    /// Recorded maximum cooldown time (`entry + 0x1c`).
    pub max_time: i32,
    /// Registered active-transition listener handles (`entry + 0x20`).
    pub listeners: Vec<u32>,
}

/// Store of cooldown entries modeling the `(head, tail)` intrusive list modified by `0xb258a0`.
///
/// New entries are prepended at index `0` (`head`), matching `0xb258a0` linking at `*list`.
#[derive(Debug, Clone)]
pub struct CooldownStore<K> {
    entries: Vec<CooldownEntry<K>>,
}

impl<K> Default for CooldownStore<K> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<K: Eq + Clone> CooldownStore<K> {
    /// Looks up an entry by link key (`0xb25530` search loop).
    pub fn find(&self, link: &K) -> Option<&CooldownEntry<K>> {
        self.entries.iter().find(|entry| &entry.link == link)
    }

    /// Mutable lookup by link key.
    pub fn find_mut(&mut self, link: &K) -> Option<&mut CooldownEntry<K>> {
        self.entries.iter_mut().find(|entry| &entry.link == link)
    }

    /// Entries in exact `head..tail` list traversal order (`0xb258a0`).
    pub fn entries(&self) -> &[CooldownEntry<K>] {
        &self.entries
    }

    /// Inserts an entry at the front (`head`) of the list (`0xb258a0`).
    ///
    /// If an equal `link` already exists in the list, unlinks it first and moves it to the front.
    fn insert_front(&mut self, entry: CooldownEntry<K>) -> &CooldownEntry<K> {
        if let Some(pos) = self.entries.iter().position(|e| e.link == entry.link) {
            self.entries.remove(pos);
        }
        self.entries.insert(0, entry);
        &self.entries[0]
    }

    /// Applies one `ECooldownOperation` to this store (`0xb25530` + `0xb258a0` + `0xb1aa80`).
    ///
    /// Returns the resulting entry reference and an optional `0xd0003`/`0xd0004` transition event.
    pub fn apply(
        &mut self,
        link: K,
        op: CooldownOperation,
        time: i32,
    ) -> (&CooldownEntry<K>, Option<CooldownEvent<K>>) {
        let mut was_active = false;
        let existing_idx = self.entries.iter().position(|entry| {
            if entry.link == link {
                was_active = entry.current > 0;
                true
            } else {
                false
            }
        });

        let entry_idx = match existing_idx {
            None => {
                // `0xb25530` lines 53-114 / `0xb77860` lines 71-132: allocate new entry,
                // evaluate new-entry switch (with implicit cur = 0), and link at head via 0xb258a0.
                let initial = match op {
                    CooldownOperation::Default
                    | CooldownOperation::Add
                    | CooldownOperation::Set
                    | CooldownOperation::Max => time.max(0),
                    // Multiply (2), Min (3 -> min(0, time).max(0) == 0), Ignore (6)
                    CooldownOperation::Multiply
                    | CooldownOperation::Min
                    | CooldownOperation::Ignore => 0,
                };
                self.insert_front(CooldownEntry {
                    link,
                    current: initial,
                    max_time: initial,
                    listeners: Vec::new(),
                });
                0
            }
            Some(idx) => {
                let entry = &mut self.entries[idx];
                if op != CooldownOperation::Ignore {
                    let cur = entry.current;
                    let mut next = match op {
                        CooldownOperation::Default | CooldownOperation::Add => time.wrapping_add(cur),
                        CooldownOperation::Multiply => multiply_cooldown(time, cur),
                        CooldownOperation::Min => cur.min(time),
                        CooldownOperation::Max => cur.max(time),
                        CooldownOperation::Set => time,
                        CooldownOperation::Ignore => cur,
                    };
                    if next < 0 {
                        next = 0;
                    }
                    let delta = next.wrapping_sub(cur);
                    // `0xb77860` lines 170-180: `(op - 3) < 3` covers Min (3), Max (4), Set (5).
                    match op {
                        CooldownOperation::Min | CooldownOperation::Max | CooldownOperation::Set => {
                            entry.max_time = next;
                        }
                        CooldownOperation::Default
                        | CooldownOperation::Add
                        | CooldownOperation::Multiply
                            if delta > 0 =>
                        {
                            if cur < 1 {
                                entry.max_time = delta;
                            } else {
                                entry.max_time = entry.max_time.wrapping_add(delta);
                            }
                        }
                        _ => {}
                    }
                    if delta != 0 {
                        let applied_delta = if delta < 1 {
                            let neg_cur = cur.wrapping_neg();
                            if neg_cur <= delta {
                                delta
                            } else {
                                neg_cur
                            }
                        } else {
                            delta
                        };
                        entry.current = entry.current.wrapping_add(applied_delta);
                    }
                }
                idx
            }
        };

        let entry = &self.entries[entry_idx];
        let is_active = entry.current > 0;
        let event = if was_active != is_active {
            let event_id = if entry.current < 1 {
                COOLDOWN_EVENT_CLEARED
            } else {
                COOLDOWN_EVENT_ACTIVATED
            };
            Some(CooldownEvent {
                link: entry.link.clone(),
                event_id,
                current: entry.current,
                max_time: entry.max_time,
            })
        } else {
            None
        };
        (entry, event)
    }

    /// Models `0xb1aa80`: runs subscriber callbacks on an entry and returns `true` iff all
    /// callbacks return non-zero (`true`). Returns `true` when the listener list is empty.
    pub fn dispatch_listeners<F>(
        &self,
        link: &K,
        event_id: u32,
        mut handler: F,
    ) -> bool
    where
        F: FnMut(u32, &CooldownEntry<K>, u32) -> bool,
    {
        let Some(entry) = self.find(link) else {
            return true;
        };
        let mut any_false = false;
        for &listener_id in &entry.listeners {
            if !handler(listener_id, entry, event_id) {
                any_false = true;
            }
        }
        !any_false
    }
}

/// Holder owning an optional lazily-allocated `CooldownStore` (`0xb77860` / `0xb77a40`).
#[derive(Debug, Clone)]
pub struct CooldownHolder<K> {
    store: Option<CooldownStore<K>>,
}

impl<K> Default for CooldownHolder<K> {
    fn default() -> Self {
        Self { store: None }
    }
}

impl<K: Eq + Clone> CooldownHolder<K> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether the holder's cooldown store (`*(param_1[1] + 8)`) has been allocated.
    pub fn has_store(&self) -> bool {
        self.store.is_some()
    }

    /// Ports `0xb77a40`: returns the entry matching `link`, or `None` if the store has not been
    /// allocated yet or `link` is absent. Entries with `current == 0` are still returned.
    pub fn lookup(&self, link: &K) -> Option<&CooldownEntry<K>> {
        self.store.as_ref()?.find(link)
    }

    /// Returns all entries in `head..tail` order if the store has been allocated.
    pub fn entries(&self) -> &[CooldownEntry<K>] {
        self.store.as_ref().map_or(&[], CooldownStore::entries)
    }

    /// Registers an active-transition listener ID on an existing entry (`entry + 0x20`).
    pub fn register_listener(&mut self, link: &K, listener_id: u32) -> bool {
        let Some(store) = self.store.as_mut() else {
            return false;
        };
        let Some(entry) = store.find_mut(link) else {
            return false;
        };
        entry.listeners.push(listener_id);
        true
    }

    /// Ports `0xb77860`: lazily allocates the store, invokes `host.on_cooldown_store_created()`
    /// (`*(vt + 0x50)`), and applies the cooldown operation via `0xb25530`.
    pub fn apply(
        &mut self,
        link: K,
        op: CooldownOperation,
        time: i32,
        host: &mut dyn CooldownHost,
    ) -> (&CooldownEntry<K>, Option<CooldownEvent<K>>) {
        if self.store.is_none() {
            self.store = Some(CooldownStore::default());
            host.on_cooldown_store_created();
        }
        self.store
            .as_mut()
            .expect("store initialized above")
            .apply(link, op, time)
    }

    /// Runs `0xb1aa80` listener dispatch for an event on `link`.
    pub fn dispatch_listeners<F>(&self, link: &K, event_id: u32, handler: F) -> bool
    where
        F: FnMut(u32, &CooldownEntry<K>, u32) -> bool,
    {
        let Some(store) = self.store.as_ref() else {
            return true;
        };
        store.dispatch_listeners(link, event_id, handler)
    }
}

/// Ports `0xb77860` / `0xb25530` `case 2` (`Multiply`):
/// `(int)((longlong)((int)(time + (time >> 0x1f & 0xfU)) >> 4) * (longlong)cur >> 0xc)`.
#[inline]
fn multiply_cooldown(time: i32, cur: i32) -> i32 {
    let bias = ((time >> 31) as u32 & 0xf) as i32;
    let factor = time.wrapping_add(bias) >> 4;
    ((i64::from(factor) * i64::from(cur)) >> 12) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CountingHost {
        created_calls: usize,
    }

    impl CooldownHost for CountingHost {
        fn on_cooldown_store_created(&mut self) {
            self.created_calls += 1;
        }
    }

    const ONE_SEC: i32 = 4096; // 0x1000 in CFixed / 1/4096-unit cooldown ticks

    #[test]
    fn host_hook_and_lookup_follow_b77860_and_b77a40() {
        let mut holder: CooldownHolder<&str> = CooldownHolder::new();
        let mut host = CountingHost { created_calls: 0 };

        assert!(!holder.has_store());
        assert_eq!(holder.lookup(&"Abil/Q"), None);

        // First call lazily creates the store and triggers vt+0x50 once.
        let (entry, ev) = holder.apply("Abil/Q", CooldownOperation::Ignore, ONE_SEC, &mut host);
        assert_eq!(host.created_calls, 1);
        assert_eq!(entry.current, 0);
        assert_eq!(entry.max_time, 0);
        assert_eq!(ev, None);
        assert!(holder.has_store());

        // Subsequent calls do NOT call vt+0x50 again, and lookup finds zero entries too (0xb77a40).
        let (entry, ev) = holder.apply("Abil/W", CooldownOperation::Add, 2 * ONE_SEC, &mut host);
        assert_eq!(host.created_calls, 1);
        assert_eq!(entry.current, 2 * ONE_SEC);
        assert_eq!(
            ev,
            Some(CooldownEvent {
                link: "Abil/W",
                event_id: COOLDOWN_EVENT_ACTIVATED,
                current: 2 * ONE_SEC,
                max_time: 2 * ONE_SEC,
            })
        );
        assert_eq!(holder.lookup(&"Abil/Q").map(|e| e.current), Some(0));
        assert_eq!(
            holder.lookup(&"Abil/W").map(|e| e.current),
            Some(2 * ONE_SEC)
        );
        assert_eq!(holder.lookup(&"Abil/Missing"), None);

        // 0xb258a0 prepends new entries at head.
        let links: Vec<&str> = holder.entries().iter().map(|e| e.link).collect();
        assert_eq!(links, vec!["Abil/W", "Abil/Q"]);
    }

    #[test]
    fn every_operation_on_new_entry_matches_b77860() {
        let mut host = NoopCooldownHost;

        let new_cases = [
            (CooldownOperation::Default, 500, 500, 500, Some(COOLDOWN_EVENT_ACTIVATED)),
            (CooldownOperation::Default, -500, 0, 0, None),
            (CooldownOperation::Add, 300, 300, 300, Some(COOLDOWN_EVENT_ACTIVATED)),
            (CooldownOperation::Add, -100, 0, 0, None),
            (CooldownOperation::Multiply, 2 * ONE_SEC, 0, 0, None),
            (CooldownOperation::Min, 500, 0, 0, None),
            (CooldownOperation::Min, -500, 0, 0, None),
            (CooldownOperation::Max, 450, 450, 450, Some(COOLDOWN_EVENT_ACTIVATED)),
            (CooldownOperation::Max, -450, 0, 0, None),
            (CooldownOperation::Set, 600, 600, 600, Some(COOLDOWN_EVENT_ACTIVATED)),
            (CooldownOperation::Set, -600, 0, 0, None),
            (CooldownOperation::Ignore, 999, 0, 0, None),
        ];

        for (idx, (op, time, exp_cur, exp_max, exp_ev)) in new_cases.into_iter().enumerate() {
            let mut holder = CooldownHolder::new();
            let (entry, ev) = holder.apply(idx, op, time, &mut host);
            assert_eq!(entry.current, exp_cur, "new op={op:?} time={time}");
            assert_eq!(entry.max_time, exp_max, "new op={op:?} time={time}");
            assert_eq!(
                ev.as_ref().map(|e| e.event_id),
                exp_ev,
                "new event op={op:?} time={time}"
            );
        }
    }

    #[test]
    fn every_operation_on_existing_active_and_zero_entries_matches_b77860() {
        let mut host = NoopCooldownHost;

        // 1. Default / Add on existing active entry: increases max_time by delta when delta > 0,
        //    preserves max_time when decreasing, clamps current at 0 and fires 0xd0004.
        for op in [CooldownOperation::Default, CooldownOperation::Add] {
            let mut h = CooldownHolder::new();
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            let (e, ev) = h.apply("cd", op, 500, &mut host);
            assert_eq!((e.current, e.max_time), (1500, 1500));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", op, -400, &mut host);
            assert_eq!((e.current, e.max_time), (1100, 1500));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", op, -2000, &mut host);
            assert_eq!((e.current, e.max_time), (0, 1500));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_CLEARED)
            );

            // Adding onto existing zero entry sets max_time = delta and fires 0xd0003.
            let (e, ev) = h.apply("cd", op, 300, &mut host);
            assert_eq!((e.current, e.max_time), (300, 300));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_ACTIVATED)
            );
        }

        // 2. Multiply on existing active and zero entries, including exact >>4 sign fix.
        {
            let mut h = CooldownHolder::new();
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            // Factor 2.0 in fixed-point: 2.0 * 4096 (0x2000) -> wait: binary uses >>4 then *cur >>12,
            // so time = 2.0 * 65536 (16-bit fractional scale): (0x20000 >> 4) * 1000 >> 12 = 2000.
            let (e, ev) = h.apply("cd", CooldownOperation::Multiply, 2 * 65536, &mut host);
            assert_eq!((e.current, e.max_time), (2000, 2000));
            assert_eq!(ev, None);

            // Factor 0.5 (32768): shrinks current to 1000, keeps max_time = 2000.
            let (e, ev) = h.apply("cd", CooldownOperation::Multiply, 32768, &mut host);
            assert_eq!((e.current, e.max_time), (1000, 2000));
            assert_eq!(ev, None);

            // Small negative factor (-1): bias makes (-1 + 15) >> 4 == 0 -> clamps to 0 and clears!
            let (e, ev) = h.apply("cd", CooldownOperation::Multiply, -1, &mut host);
            assert_eq!((e.current, e.max_time), (0, 2000));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_CLEARED)
            );

            // Negative factor <= -16 (-16 => factor = -1 => negative product => clamped to 0).
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Multiply, -16, &mut host);
            assert_eq!((e.current, e.max_time), (0, 1000));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_CLEARED)
            );

            // Multiply on existing zero entry stays zero (no event).
            let (e, ev) = h.apply("cd", CooldownOperation::Multiply, 2 * 65536, &mut host);
            assert_eq!((e.current, e.max_time), (0, 1000));
            assert_eq!(ev, None);
        }

        // 3. Min on existing active and zero entries: always sets max_time = next.
        {
            let mut h = CooldownHolder::new();
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Min, 1500, &mut host);
            assert_eq!((e.current, e.max_time), (1000, 1000));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", CooldownOperation::Min, 400, &mut host);
            assert_eq!((e.current, e.max_time), (400, 400));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", CooldownOperation::Min, -50, &mut host);
            assert_eq!((e.current, e.max_time), (0, 0));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_CLEARED)
            );

            // Min on zero entry stays zero.
            let (e, ev) = h.apply("cd", CooldownOperation::Min, 500, &mut host);
            assert_eq!((e.current, e.max_time), (0, 0));
            assert_eq!(ev, None);
        }

        // 4. Max on existing active and zero entries: always sets max_time = next.
        {
            let mut h = CooldownHolder::new();
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Max, 500, &mut host);
            assert_eq!((e.current, e.max_time), (1000, 1000));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", CooldownOperation::Max, 1800, &mut host);
            assert_eq!((e.current, e.max_time), (1800, 1800));
            assert_eq!(ev, None);

            h.apply("cd", CooldownOperation::Set, 0, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Max, -20, &mut host);
            assert_eq!((e.current, e.max_time), (0, 0));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", CooldownOperation::Max, 750, &mut host);
            assert_eq!((e.current, e.max_time), (750, 750));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_ACTIVATED)
            );
        }

        // 5. Set on existing active and zero entries.
        {
            let mut h = CooldownHolder::new();
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Set, 250, &mut host);
            assert_eq!((e.current, e.max_time), (250, 250));
            assert_eq!(ev, None);

            let (e, ev) = h.apply("cd", CooldownOperation::Set, -10, &mut host);
            assert_eq!((e.current, e.max_time), (0, 0));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_CLEARED)
            );

            let (e, ev) = h.apply("cd", CooldownOperation::Set, 900, &mut host);
            assert_eq!((e.current, e.max_time), (900, 900));
            assert_eq!(
                ev.as_ref().map(|x| x.event_id),
                Some(COOLDOWN_EVENT_ACTIVATED)
            );
        }

        // 6. Ignore on existing active and zero entries leaves state untouched.
        {
            let mut h = CooldownHolder::new();
            h.apply("cd", CooldownOperation::Set, 1000, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Ignore, 5000, &mut host);
            assert_eq!((e.current, e.max_time), (1000, 1000));
            assert_eq!(ev, None);

            h.apply("cd", CooldownOperation::Set, 0, &mut host);
            let (e, ev) = h.apply("cd", CooldownOperation::Ignore, 5000, &mut host);
            assert_eq!((e.current, e.max_time), (0, 0));
            assert_eq!(ev, None);
        }
    }

    #[test]
    fn b1aa80_dispatch_returns_false_if_any_listener_returns_false() {
        let mut h = CooldownHolder::new();
        let mut host = NoopCooldownHost;
        let (_, ev) = h.apply("cd", CooldownOperation::Set, 1000, &mut host);
        let ev = ev.unwrap();

        assert!(h.register_listener(&"cd", 1));
        assert!(h.register_listener(&"cd", 2));
        assert!(h.register_listener(&"cd", 3));

        let mut visited = Vec::new();
        let ok = h.dispatch_listeners(&"cd", ev.event_id, |id, entry, event_id| {
            visited.push((id, entry.current, event_id));
            id != 2
        });
        assert!(!ok);
        assert_eq!(
            visited,
            vec![
                (1, 1000, COOLDOWN_EVENT_ACTIVATED),
                (2, 1000, COOLDOWN_EVENT_ACTIVATED),
                (3, 1000, COOLDOWN_EVENT_ACTIVATED),
            ]
        );
        assert!(CooldownOperation::from_raw(7).is_none());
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
