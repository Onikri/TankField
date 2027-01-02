//! A holder's cooldown list (`holder + 8` -> `+8`, a 0x10-byte head made by `0xb77860` on first use; the unit's
//! `vt+0x50` / `vt+0x58` that register and drop the list are `ret 0` (`0x996fa0` / `0x996fb0`)).
//!
//! Entries are 0x30-byte heap objects (`0xb25530`): `+8` next, `+0x10` the cooldown link, `+0x18` remaining,
//! `+0x1c` total, `+0x20` listeners. `0xb258a0` links a new entry at the head; no runtime path removes one
//! (`0xb25940` keeps finished entries at 0). Listeners of an entry are linked only when a saved game is loaded
//! (`0xb25130` -> `0xb251b0` -> `0xb19e10` -> `0xb1ad20`), so the started / finished messages (`0xd0003` /
//! `0xd0004`, `0xb1aa80`) of an entry made during play reach nobody.

/// `ECooldownOperation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Default,
    Add,
    Multiply,
    Min,
    Max,
    Set,
    Ignore,
}

impl Operation {
    pub(super) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "Default" | "0" => Self::Default,
            "Add" | "1" => Self::Add,
            "Multiply" | "2" => Self::Multiply,
            "Min" | "3" => Self::Min,
            "Max" | "4" => Self::Max,
            "Set" | "5" => Self::Set,
            "Ignore" | "6" => Self::Ignore,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    /// `+0x10`: the cooldown link (`SCost.Cooldown.Link`, its `##id##` expanded).
    pub link: String,
    /// `+0x18`: the remaining time (`CGameTime`, loops << 12).
    pub remaining: i32,
    /// `+0x1c`: the time the cooldown started with.
    pub total: i32,
}

/// The list, head first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct CooldownList {
    pub entries: Vec<Entry>,
}

impl CooldownList {
    /// `0xb77a40`: the entry of `link`, the first from the head.
    pub(super) fn find(&self, link: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.link == link)
    }

    /// `0xb25530(list, cost)`: the cooldown `link` changed by `operation` with `time` (`cost +0x10` / `+0x14`).
    /// A new entry starts at `max(time, 0)` for Default, Add, Max and Set and at 0 otherwise, and goes to the head.
    /// An existing one (Ignore leaves it) gets `max(op(remaining, time), 0)`: Default and Add add, Multiply scales by
    /// `(time / 16) * remaining >> 12`, Min, Max and Set; its total becomes the new value for Min, Max and Set, and
    /// otherwise grows by a positive change (or is the change when nothing remained); a negative change is limited to
    /// what remained.
    pub(super) fn apply(&mut self, link: &str, operation: Operation, time: i32) {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.link == link) else {
            let value = match operation {
                Operation::Default | Operation::Add | Operation::Set | Operation::Max => time.max(0),
                Operation::Multiply | Operation::Min | Operation::Ignore => 0,
            };
            self.entries.insert(0, Entry { link: link.to_owned(), remaining: value, total: value });
            return;
        };
        let current = entry.remaining;
        let value = match operation {
            Operation::Ignore => return,
            Operation::Default | Operation::Add => time.wrapping_add(current),
            Operation::Multiply => ((i64::from(time / 16) * i64::from(current)) >> 12) as i32,
            Operation::Min => {
                if current >= time {
                    time
                } else {
                    current
                }
            }
            Operation::Max => {
                if current < time {
                    time
                } else {
                    current
                }
            }
            Operation::Set => time,
        }
        .max(0);
        let mut delta = value.wrapping_sub(current);
        if matches!(operation, Operation::Min | Operation::Max | Operation::Set) {
            entry.total = value;
        } else if delta > 0 {
            entry.total = if current > 0 { entry.total.wrapping_add(delta) } else { delta };
        }
        if delta != 0 {
            if delta <= 0 {
                delta = delta.max(current.wrapping_neg());
            }
            entry.remaining = entry.remaining.wrapping_add(delta);
        }
    }

    /// `0xb25940(list, step)`: every entry with a positive total counts down by the step (`0xb17a60`); one already
    /// at or below 0 is set to 0.
    pub(super) fn tick(&mut self, step: i32) {
        for entry in &mut self.entries {
            if entry.total <= 0 {
                continue;
            }
            if entry.remaining <= 0 {
                entry.remaining = 0;
            } else {
                entry.remaining = entry.remaining.wrapping_sub(step);
            }
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_creates_at_head_and_counts_down_to_zero() {
        let mut list = CooldownList::default();
        list.apply("Abil/Other", Operation::Add, 0);
        list.apply("Abil/Mount", Operation::Set, 0x4000);
        assert_eq!(list.entries[0], Entry { link: "Abil/Mount".into(), remaining: 0x4000, total: 0x4000 });
        assert_eq!(list.entries[1].remaining, 0);
        for _ in 0..4 {
            list.tick(0x1000);
        }
        assert_eq!(list.find("Abil/Mount").unwrap().remaining, 0);
        list.tick(0x1000);
        assert_eq!(list.find("Abil/Mount").unwrap().remaining, 0);
        // A finished entry stays and is restarted in place.
        list.apply("Abil/Mount", Operation::Add, 0x2000);
        assert_eq!(list.entries[0], Entry { link: "Abil/Mount".into(), remaining: 0x2000, total: 0x2000 });
    }

    #[test]
    fn existing_entry_operations() {
        let mut list = CooldownList { entries: vec![Entry { link: "a".into(), remaining: 0x3000, total: 0x5000 }] };
        list.apply("a", Operation::Add, 0x1000);
        assert_eq!((list.entries[0].remaining, list.entries[0].total), (0x4000, 0x6000));
        list.apply("a", Operation::Add, -0x9000);
        assert_eq!((list.entries[0].remaining, list.entries[0].total), (0, 0x6000));
        list.apply("a", Operation::Min, 0x1000);
        assert_eq!((list.entries[0].remaining, list.entries[0].total), (0, 0));
        list.apply("a", Operation::Max, 0x2000);
        assert_eq!((list.entries[0].remaining, list.entries[0].total), (0x2000, 0x2000));
        list.apply("a", Operation::Multiply, 0x8000);
        // (0x8000 / 16) * 0x2000 >> 12 = 0x1000.
        assert_eq!((list.entries[0].remaining, list.entries[0].total), (0x1000, 0x2000));
        list.apply("a", Operation::Ignore, 0x7000);
        assert_eq!(list.entries[0].remaining, 0x1000);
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
