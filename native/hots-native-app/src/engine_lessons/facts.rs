//! What the engine has written beside the loops (match.hsim.facts, play/facts.rs): cooldowns, buffs and orders of the heroes and their units,
//! each told in the loop where it changed. It is whole up to the last loop at any time.
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub ability: Rc<str>,
    pub index: u8,
    pub target: u32,
}
/// Times are loops.
#[derive(Clone, Debug)]
pub enum Fact {
    Cooldown { name: Rc<str>, left: f32, total: f32 },
    /// `fresh`: it was not there before, or has begun anew.
    Buff { serial: u32, name: Rc<str>, caster: u8, long: f32, fresh: bool },
    End { serial: u32 },
    /// The running one first.
    Orders(Vec<Order>),
}
pub struct Told {
    pub at: u32,
    pub unit: u32,
    pub fact: Fact,
}

/// All of the loops `from` to `to`.
pub fn read(stream: &Path, from: u32, to: u32) -> Option<Vec<Told>> {
    let mut file = stream.as_os_str().to_owned();
    file.push(".facts");
    let data = std::fs::read(file).ok()?;
    let mut rest = data.strip_prefix(b"HFACTS1\0")?;
    let mut take = |count: usize| {
        let (now, then) = rest.split_at_checked(count)?;
        rest = then;
        Some(now)
    };
    let word = |bytes: &[u8], k: usize| u32::from_le_bytes(bytes[k..k + 4].try_into().unwrap());
    let loops = |bytes: &[u8], k: usize| word(bytes, k) as i32 as f32 / 4096.0;
    let text = |bytes: &[u8]| Rc::<str>::from(String::from_utf8_lossy(bytes));
    let (mut abilities, mut names, mut left) = (Vec::<Rc<str>>::new(), HashMap::<u32, Rc<str>>::new(), HashMap::<u32, (u32, f32)>::new());
    let (mut at, mut all) = (0, Vec::new());
    while let Some(tag) = take(1) {
        let (unit, fact) = match tag[0] {
            0 => {
                at = word(take(4)?, 0);
                if at > to {
                    break;
                }
                continue;
            }
            1 => {
                let count = u16::from_le_bytes(take(2)?.try_into().unwrap());
                for _ in 0..count {
                    let long = take(1)?[0];
                    abilities.push(text(take(long.into())?));
                }
                continue;
            }
            2 => {
                let head = take(10)?;
                let (id, long) = (word(head, 1), head[9]);
                names.insert(id, text(take(long.into())?));
                continue;
            }
            3 => {
                take(4)?;
                continue;
            }
            4 => {
                let row = take(20)?;
                (word(row, 0), Fact::Cooldown { name: names.get(&word(row, 4))?.clone(), left: loops(row, 8), total: loops(row, 12) })
            }
            5 => {
                // so many are used up: what is left of the next one counts as a cooldown
                let row = take(25)?;
                (word(row, 0), Fact::Cooldown { name: names.get(&word(row, 4))?.clone(), left: loops(row, 8), total: loops(row, 16) })
            }
            6 => {
                let row = take(29)?;
                let (serial, long, now) = (word(row, 4), loops(row, 17), loops(row, 21));
                // begun anew: there is more left of it than there was, less what has gone by since
                let fresh = left.insert(serial, (at, now)).is_none_or(|(before, was)| now > was - (at - before) as f32 + 0.5);
                (word(row, 0), Fact::Buff { serial, name: names.get(&word(row, 8))?.clone(), caster: row[16], long, fresh })
            }
            7 => {
                let row = take(8)?;
                (word(row, 0), Fact::End { serial: word(row, 4) })
            }
            8 => {
                let head = take(5)?;
                let (unit, count) = (word(head, 0), head[4]);
                let mut orders = Vec::new();
                for _ in 0..count {
                    let row = take(17)?;
                    let ability = abilities.get(usize::from(u16::from_le_bytes([row[0], row[1]]))).cloned().unwrap_or_else(|| "".into());
                    orders.push(Order { ability, index: row[2], target: word(row, 5) });
                }
                (unit, Fact::Orders(orders))
            }
            9 => {
                take(10)?;
                continue;
            }
            _ => return None,
        };
        if at >= from {
            all.push(Told { at, unit, fact });
        }
    }
    Some(all)
}
/// The mark every ability that hits a hero leaves on it (effects ApplyAbilityImpactReveal of the game's data, in the sets the abilities' damage
/// is derived from): the loops in which `caster`'s abilities hit this unit.
pub fn hits(all: &[Told], unit: u32, caster: u8) -> Vec<u32> {
    let is_hit = |told: &&Told| told.unit == unit && matches!(&told.fact, Fact::Buff { name, caster: by, fresh: true, .. } if &**name == "AbilityImpactReveal" && *by == caster);
    all.iter().filter(is_hit).map(|told| told.at).collect()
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
