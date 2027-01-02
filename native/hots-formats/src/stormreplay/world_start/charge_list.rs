//! A holder's charge list (`holder + 8` -> `+0`, a 0x10-byte head made by `0xb777f0` (holder `vt+8`) on first use).
//!
//! Entries are 0x40-byte heap objects (`0xb23740`): `+8` next, `+0x10` the charge link, `+0x18` the time left to the next
//! restored charge, `+0x1c` the used charges (`CFixed`), `+0x20` a time change (zero in a new entry; no writer found, so
//! not modelled), `+0x24` the time of one charge, `+0x28` charges being restored by `TimeUse`, `+0x30` listeners.
//! `0xb23540` links a new entry at the head. The unit's list starts with its abilities: `0xb11ed0` (from `0xb12c10`)
//! reads each command's cost and calls `0xaada50`, see [`ChargeList::start`].
//!
//! A change of the whole number of used charges sends `0xd0000` / `0xd0001` / `0xd0002` through `0xb1aa80` to the
//! entry's listeners: the registered cost (`0xb1aa00` -> `0xb77f10`) of the ability itself. Nothing in the port listens.

/// `SCharge` (schema 98785; `SCost +0x20`) as the engine reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Charge {
    /// `+0x10` Link, its tokens expanded.
    pub link: String,
    /// `+0x18` Location (`EChargeLocation`).
    pub location: String,
    /// `+0` CountMax, `+4` CountStart, `+8` CountUse (`CFixed`).
    pub count_max: i32,
    pub count_start: i32,
    pub count_use: i32,
    /// `+0x1c` TimeStart, `+0x20` TimeUse (`CGameTime`, loops << 12).
    pub time_start: i32,
    pub time_use: i32,
}

impl Charge {
    /// `0xaacc20` without the location: the link is set and the charge is limited or used.
    pub(super) fn applies(&self) -> bool {
        !self.link.is_empty() && (self.count_max > 0 || self.count_use != 0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub link: String,
    pub remaining: i32,
    pub used: i32,
    pub time: i32,
    pub restoring: u32,
}

impl Entry {
    /// `max(+0x24 + +0x20, 0)`, with `+0x20` zero.
    fn period(&self) -> i32 {
        self.time.max(0)
    }

    /// `0xb235c0`: while the time is up, one used charge comes back (a rest below 1 at once) and the next period starts.
    fn restore(&mut self) {
        if self.remaining > 0 {
            return;
        }
        while self.used > 0 {
            if self.used < 0x1000 {
                self.used = 0;
            } else {
                self.used -= 0x1000;
                self.restoring = self.restoring.saturating_sub(1);
            }
            self.remaining = self.remaining.wrapping_add(self.period());
            if self.remaining > 0 {
                break;
            }
        }
    }
}

/// The list, head first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ChargeList {
    pub entries: Vec<Entry>,
}

impl ChargeList {
    /// `0xb776e0`: the entry of `link`, the first from the head.
    pub(super) fn find(&self, link: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.link == link)
    }

    /// The charges left of `charge` (`0xaae6a0`, `+0x24` of its result): `max(CountMax - used, 0)`.
    pub(super) fn available(&self, charge: &Charge) -> i32 {
        let used = self.find(&charge.link).map_or(0, |entry| entry.used);
        charge.count_max.wrapping_sub(used).max(0)
    }

    /// `0xaada50`: the entry an ability's command starts with, made unless the link already has one (`0xb776e0`). The
    /// cost is applied with `CountUse = max(CountMax - CountStart, 0)` and, for `TimeUse`, TimeStart (one loop when only
    /// TimeUse is set).
    pub(super) fn start(&mut self, charge: &Charge) {
        if !charge.applies() || self.find(&charge.link).is_some() {
            return;
        }
        let time_use = if charge.time_use > 0 && charge.time_start == 0 { 0x1000 } else { charge.time_start };
        self.apply(&Charge {
            count_use: charge.count_max.wrapping_sub(charge.count_start).max(0),
            time_use,
            ..charge.clone()
        });
    }

    /// `0xb23740(list, charge)`: uses `CountUse` charges and starts their time.
    pub(super) fn apply(&mut self, charge: &Charge) {
        let (count, time) = (charge.count_use, charge.time_use);
        let limit = |value: i32| if value >= 0 { value.min(charge.count_max) } else { 0 };
        let (entry, before) = match self.entries.iter().position(|entry| entry.link == charge.link) {
            Some(index) => {
                let entry = &mut self.entries[index];
                let before = entry.used as u32 >> 12;
                if time <= 0 || count == 0 {
                    entry.remaining = entry.remaining.wrapping_add(time);
                    if entry.remaining >= 0 {
                        let period = entry.period();
                        if entry.remaining > period {
                            entry.time = entry.time.wrapping_add(entry.remaining - period);
                        }
                    } else {
                        entry.remaining = 0;
                        entry.restore();
                    }
                } else if entry.used == 0 {
                    entry.time = time;
                    entry.remaining = entry.period();
                } else if entry.remaining <= 0 {
                    entry.time = time;
                    entry.remaining = entry.remaining.wrapping_add(entry.period());
                }
                if count != 0 {
                    let value = limit(entry.used.wrapping_add(count));
                    entry.used = if count <= 0 || entry.used <= value { value } else { charge.count_max };
                }
                (entry, before)
            }
            None => {
                let time = time.max(0);
                let used = limit(count);
                self.entries.insert(0, Entry { link: charge.link.clone(), remaining: time, used, time, restoring: 0 });
                (&mut self.entries[0], 0)
            }
        };
        let after = entry.used as u32 >> 12;
        if count > 0 && after > before {
            entry.restoring = entry.restoring.wrapping_add(after - before);
            entry.time = time;
        } else if count < 0 && after < before {
            entry.restoring = entry.restoring.saturating_sub(before - after);
        }
    }

    /// Whether [`ChargeList::tick`] would change anything.
    pub(super) fn ticks(&self) -> bool {
        self.entries.iter().any(|entry| entry.period() > 0 && (entry.used != 0 || entry.remaining != entry.period()))
    }

    /// `0xb23670(list, step)`: an entry with a period counts down while charges are used, restores them, and stands at the
    /// full period when none is.
    pub(super) fn tick(&mut self, step: i32) {
        for entry in &mut self.entries {
            if entry.period() <= 0 {
                continue;
            }
            if entry.used != 0 {
                if entry.remaining > 0 || step < 0 {
                    entry.remaining = entry.remaining.wrapping_sub(step);
                }
                entry.restore();
            }
            if entry.used == 0 {
                entry.remaining = entry.period();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charge() -> Charge {
        Charge {
            link: "Abil/A".into(),
            location: "Unit".into(),
            count_max: 0x3000,
            count_start: 0x1000,
            count_use: 0x1000,
            time_start: 0,
            time_use: 4 << 12,
        }
    }

    #[test]
    fn starts_below_the_maximum_and_restores_one_charge_a_loop() {
        let mut list = ChargeList::default();
        list.start(&charge());
        assert_eq!(list.entries[0], Entry { link: "Abil/A".into(), remaining: 0x1000, used: 0x2000, time: 0x1000, restoring: 2 });
        assert_eq!(list.available(&charge()), 0x1000);
        list.tick(0x1000);
        assert_eq!((list.available(&charge()), list.entries[0].restoring), (0x2000, 1));
        list.tick(0x1000);
        assert_eq!((list.available(&charge()), list.entries[0].restoring), (0x3000, 0));
        assert!(!list.ticks());
        // The link has its entry: another command of the same link does not start it again.
        list.start(&charge());
        assert_eq!(list.available(&charge()), 0x3000);
    }

    #[test]
    fn a_use_starts_the_time_and_a_second_one_keeps_it_running() {
        let mut list = ChargeList::default();
        list.start(&charge());
        list.tick(0x1000);
        list.tick(0x1000);
        list.apply(&charge());
        let entry = &list.entries[0];
        assert_eq!((entry.used, entry.remaining, entry.time, entry.restoring), (0x1000, 0x4000, 0x4000, 1));
        list.tick(0x1000);
        list.apply(&charge());
        assert_eq!((list.entries[0].used, list.entries[0].remaining), (0x2000, 0x3000));
        for _ in 0..3 {
            list.tick(0x1000);
        }
        assert_eq!((list.entries[0].used, list.entries[0].remaining), (0x1000, 0x4000));
        for _ in 0..4 {
            list.tick(0x1000);
        }
        assert_eq!((list.entries[0].used, list.entries[0].remaining), (0, 0x4000));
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
