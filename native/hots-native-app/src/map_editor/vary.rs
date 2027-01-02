//! Chance: which of a decoration's models comes next, how it is turned, how large it is; and the critters that go about while the map is tried.
use super::book::Sort;
use super::{Editor, Going};
use crate::engine_view::Engine;
use hots_map_project::{Angle, Chance, Fixed, Id, Thing, What};
use hots_play::play::live::{Command, Target};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What is left to chance with every new decoration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Varied {
    /// Another of its models.
    pub look: bool,
    pub turn: bool,
    pub size: bool,
    /// The least and the greatest.
    pub sizes: [Fixed; 2],
}
impl Default for Varied {
    fn default() -> Self {
        Self { look: false, turn: false, size: false, sizes: [Fixed::of(0.8), Fixed::of(1.25)] }
    }
}
impl Varied {
    pub fn is_any(&self) -> bool {
        self.look || self.turn || self.size
    }
}
pub(super) struct Luck(Chance);
impl Default for Luck {
    fn default() -> Self {
        Self(Chance(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64)))
    }
}
/// The critters of a trial: when each of them goes on, and where it stood first.
#[derive(Default)]
pub(super) struct Roaming {
    of: HashMap<Id, Instant>,
}
/// So far from its place a critter goes, in cells.
const ROAMS: f64 = 5.0;

impl Editor {
    /// The numbers of a decoration's models that may stand for each other. Pieces of a set (a fence, rails) may not: their ends would not meet.
    fn looks(&self, name: &str) -> Vec<u16> {
        let entry = self.browser.library.as_ref().and_then(|library| library.entry(name)).filter(|entry| entry.set.is_none());
        entry.map_or(Vec::new(), |entry| entry.variants.iter().filter(|model| model.ends.is_none()).map(|model| model.number).collect())
    }
    fn vary(&mut self, thing: &mut Thing, how: Varied) {
        let looks = self.looks(thing.what.name());
        let mut next = || self.luck.0.next();
        let What::Decor(decor) = &mut thing.what else { return };
        if how.look && looks.len() > 1 {
            let others: Vec<u16> = looks.into_iter().filter(|number| *number != decor.variation).collect();
            decor.variation = others[(next() * others.len() as f64) as usize % others.len()];
        }
        if how.turn {
            thing.facing = Angle::of((next() * 360.0).floor());
        }
        if how.size {
            let [least, most] = how.sizes.map(Fixed::real);
            decor.scale = Fixed::of(((least + (most - least) * next()) * 100.0).round() / 100.0);
        }
    }
    /// The next one the hand puts is another one, as far as the user has left it to chance.
    pub(super) fn vary_the_hand(&mut self, how: Varied) {
        if let ([thing], true) = (&self.hand.at(Default::default())[..], how.is_any()) {
            let mut thing = thing.clone();
            if thing.is_decor() {
                self.vary(&mut thing, how);
                self.hand = hots_map_project::Clip::one(thing);
            }
        }
    }
    /// The chosen decorations get others of their models, turns, sizes: one step. False: none of them is a decoration.
    pub(super) fn vary_the_chosen(&mut self, how: Varied) -> bool {
        let Some(book) = self.book.clone() else { return false };
        let ids: Vec<Id> = self.chosen.iter().copied().filter(|id| self.project.get(*id).is_some_and(Thing::is_decor)).collect();
        let new: HashMap<_, _> = ids.iter().filter_map(|id| self.project.get(*id).cloned()).collect::<Vec<_>>().into_iter().map(|old| {
            let mut new = old.clone();
            self.vary(&mut new, how);
            ((old.at.x.0, old.at.y.0, old.what.name().to_owned()), new)
        }).collect();
        let changes = self.project.change(&book.kinds, "Случайный вид", &ids, |thing| {
            if let Some(new) = new.get(&(thing.at.x.0, thing.at.y.0, thing.what.name().to_owned())) {
                (thing.what, thing.facing) = (new.what.clone(), new.facing);
            }
        });
        self.changed(changes);
        !ids.is_empty()
    }

    /// While the map is tried its critters go about: the data lets only some of them walk a step or two by themselves.
    pub(super) fn roam(&mut self, engine: &mut Engine) {
        if self.going != Going::Tried {
            self.roaming.of.clear();
            return;
        }
        let Some(book) = self.book.clone() else { return };
        let now = Instant::now();
        let mut orders = Vec::new();
        for (id, thing) in self.project.all_things().filter(|(_, thing)| book.sort(thing.what.name()) == Some(Sort::Critters) && thing.duty.as_ref().is_none_or(|duty| duty.is_none())) {
            let Some(unit) = self.stand.unit(id) else { continue };
            let mut next = || self.luck.0.next();
            let first = self.roaming.of.get(&id).copied();
            if first.is_none_or(|at| at <= now) {
                self.roaming.of.insert(id, now + Duration::from_secs_f64(3.0 + next() * 7.0));
            }
            // not all of them at once at the beginning
            if first.is_some_and(|at| at <= now) {
                let (turn, far, [x, y]) = (next() * std::f64::consts::TAU, ROAMS * next().sqrt(), thing.at.real());
                orders.push((unit, [(x + far * turn.cos()) as f32, (y + far * turn.sin()) as f32]));
            }
        }
        for (unit, at) in orders {
            engine.send(Command::Order { units: vec![unit], ability: "move".to_owned(), index: 0, target: Target::Point(at), queued: false });
        }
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
