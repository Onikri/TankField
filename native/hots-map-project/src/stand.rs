//! What the engine has to do after an edit, and which of its units is which thing of the map: the engine's numbers change with every opening.
use crate::{
    history::Change,
    place::{Angle, At, Fixed},
    project::{Id, Project, Thing, What},
};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Remove(Id),
    Make(Id, Thing),
    Move { id: Id, at: At, facing: Angle },
    Owner { id: Id, player: u8 },
    /// Shares of the most there can be; none: whole.
    Vitals { id: Id, life: Option<Fixed>, energy: Option<Fixed> },
    Level { player: u8, level: u8 },
}

/// Taken away first: a hero that comes takes his player's place.
pub fn wishes(changes: &[Change]) -> Vec<Wish> {
    let (mut gone, mut rest) = (Vec::new(), Vec::new());
    for Change { id, was, is } in changes {
        let id = *id;
        match (was, is) {
            (Some(_), None) => gone.push(Wish::Remove(id)),
            (None, Some(is)) => rest.push(Wish::Make(id, is.clone())),
            (Some(was), Some(is)) => {
                let level = match (&was.what, &is.what) {
                    (What::Hero(a), What::Hero(b)) if a.level != b.level => Some(b.level),
                    _ => None,
                };
                let mut as_it_was = is.what.clone();
                if let (What::Hero(hero), What::Hero(old)) = (&mut as_it_was, &was.what) {
                    hero.level = old.level;
                }
                let hero = matches!(is.what, What::Hero(_));
                if as_it_was != was.what || hero && was.player != is.player {
                    gone.push(Wish::Remove(id));
                    rest.push(Wish::Make(id, is.clone()));
                    continue;
                }
                if was.player != is.player {
                    rest.push(Wish::Owner { id, player: is.player });
                }
                if (was.at, was.facing) != (is.at, is.facing) {
                    rest.push(Wish::Move { id, at: is.at, facing: is.facing });
                }
                if let Some(level) = level {
                    rest.push(Wish::Level { player: is.player, level });
                }
                if (was.life, was.energy) != (is.life, is.energy) {
                    rest.push(Wish::Vitals { id, life: is.life, energy: is.energy });
                }
            }
            (None, None) => {}
        }
    }
    gone.extend(rest);
    gone
}

/// Things and the engine's units.
#[derive(Clone, Debug, Default)]
pub struct Stand {
    units: HashMap<Id, u32>,
    things: HashMap<u32, Id>,
    /// Asked for and not there yet: the name in the data, the player, the place.
    coming: Vec<(Id, String, u8, At)>,
}
impl Stand {
    pub fn unit(&self, id: Id) -> Option<u32> {
        self.units.get(&id).copied()
    }
    pub fn thing(&self, unit: u32) -> Option<Id> {
        self.things.get(&unit).copied()
    }
    pub fn coming(&self) -> usize {
        self.coming.len()
    }
    pub fn waits_for(&self, id: Id) -> bool {
        self.coming.iter().any(|c| c.0 == id)
    }
    pub fn asked(&mut self, id: Id, thing: &Thing) {
        self.forget(id);
        if !thing.is_unit() {
            return;
        }
        self.coming.push((id, thing.what.name().to_owned(), thing.player, thing.at));
    }
    pub fn forget(&mut self, id: Id) {
        self.coming.retain(|c| c.0 != id);
        if let Some(unit) = self.units.remove(&id) {
            self.things.remove(&unit);
        }
    }
    /// The engine has made this unit. A hero comes some loops after what was asked for later, so not the order but what it is tells which it is.
    pub fn made(&mut self, unit: u32, name: &str, player: u8, at: At) -> Option<Id> {
        let far = |a: At| {
            let d = a.minus(at);
            i64::from(d.x.0).pow(2) + i64::from(d.y.0).pow(2)
        };
        let k = (0..self.coming.len()).filter(|k| self.coming[*k].1 == name && self.coming[*k].2 == player).min_by_key(|k| far(self.coming[*k].3))?;
        let id = self.coming.remove(k).0;
        self.units.insert(id, unit);
        self.things.insert(unit, id);
        Some(id)
    }
    /// Those the engine did not make, or that a match has broken. A decoration and a camp are no units.
    pub fn missing(&self, project: &Project, alive: impl Fn(u32) -> bool) -> Vec<Id> {
        project.all_things().filter(|t| t.1.is_unit()).map(|t| t.0).filter(|id| !self.unit(*id).is_some_and(&alive)).collect()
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
