//! Every edit as what was and what is. One stroke, one drag, one paste is one step, with the mirrored side in it.
use crate::{
    own::Own,
    area::Remade,
    lines::Bend,
    paint::{Dye, Swap},
    project::{Id, Thing},
    relief::Patch,
};
use serde::{Deserialize, Serialize};

/// So many steps are kept in the file.
pub const KEPT: usize = 200;
/// Of the paint a step keeps whole squares, 16 KB each: so many of them all steps have together, in memory and in the file. The oldest steps go first.
const SQUARES: usize = 16384;
const SQUARES_KEPT: usize = 512;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Thing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Thing>,
}
impl Change {
    fn back(&self) -> Self {
        Self { id: self.id, was: self.is.clone(), is: self.was.clone() }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    /// In the user's words, for the list.
    pub name: String,
    pub changes: Vec<Change>,
    /// Of the ground.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub land: Vec<Patch>,
    /// Of its paint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paint: Vec<Dye>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<Swap>,
    /// Roads and rivers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Bend>,
    /// Forests, mountains, villages.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<Remade>,
    /// Where the sides of a map of one's own begin: before and after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Box<[Own; 2]>>,
}
impl Step {
    pub(crate) fn named(name: &str) -> Self {
        Self { name: name.to_owned(), changes: Vec::new(), land: Vec::new(), paint: Vec::new(), swaps: Vec::new(), lines: Vec::new(), areas: Vec::new(), own: None }
    }
    fn back(&self) -> Self {
        let land = self.land.iter().map(|patch| Patch { at: patch.at, was: patch.is.clone(), is: patch.was.clone() }).collect();
        let paint = self.paint.iter().map(|dye| Dye { at: dye.at, was: dye.is.clone(), is: dye.was.clone() }).collect();
        let swaps = self.swaps.iter().rev().map(|swap| Swap { place: swap.place, was: swap.is.clone(), is: swap.was.clone() }).collect();
        let lines = self.lines.iter().rev().map(|bend| Bend { id: bend.id, was: bend.is.clone(), is: bend.was.clone() }).collect();
        let areas = self.areas.iter().rev().map(|one| Remade { id: one.id, was: one.is.clone(), is: one.was.clone() }).collect();
        Self { name: self.name.clone(), changes: self.changes.iter().rev().map(Change::back).collect(), land, paint, swaps, lines, areas, own: self.own.as_ref().map(|own| Box::new([own[1].clone(), own[0].clone()])) }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub(crate) steps: Vec<Step>,
    /// So many of them are done, the others are taken back.
    pub(crate) done: usize,
}
impl History {
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    pub fn done(&self) -> usize {
        self.done
    }
    pub(crate) fn push(&mut self, step: Step) {
        self.steps.truncate(self.done);
        self.steps.push(step);
        self.done += 1;
        let old = self.too_many(SQUARES).min(self.done - 1);
        self.steps.drain(..old);
        self.done -= old;
    }
    /// All the steps from this one on are one: a brush that puts things as it goes is taken back at once.
    pub(crate) fn join(&mut self, from: usize, name: &str) {
        if self.done != self.steps.len() || from + 1 > self.done {
            return;
        }
        let mut all: std::collections::BTreeMap<Id, Change> = Default::default();
        let many = self.steps.split_off(from);
        if many.iter().any(|step| !(step.land.is_empty() && step.paint.is_empty() && step.swaps.is_empty() && step.lines.is_empty() && step.areas.is_empty() && step.own.is_none())) {
            return self.steps.extend(many);
        }
        for change in many.into_iter().flat_map(|step| step.changes) {
            all.entry(change.id).and_modify(|one| one.is = change.is.clone()).or_insert(change);
        }
        let changes: Vec<Change> = all.into_values().filter(|change| change.was != change.is).collect();
        if !changes.is_empty() {
            self.steps.push(Step { changes, ..Step::named(name) });
        }
        self.done = self.steps.len();
    }
    /// The last so many steps are one, whatever each of them did.
    pub(crate) fn one_of(&mut self, last: usize, name: &str) {
        if last < 2 || self.done != self.steps.len() || last > self.done {
            return;
        }
        let mut whole = Step::named(name);
        for step in self.steps.split_off(self.done - last) {
            whole.changes.extend(step.changes);
            whole.land.extend(step.land);
            whole.paint.extend(step.paint);
            whole.swaps.extend(step.swaps);
            whole.lines.extend(step.lines);
            whole.areas.extend(step.areas);
        }
        self.steps.push(whole);
        self.done = self.steps.len();
    }
    /// So many of the first steps have to go for the rest to have no more squares of paint than that.
    fn too_many(&self, most: usize) -> usize {
        let mut left: usize = self.steps.iter().map(|step| step.paint.len()).sum();
        self.steps.iter().take_while(|step| { let goes = left > most; left -= step.paint.len(); goes }).count()
    }
    /// What the last step has changed, the other way round.
    pub(crate) fn back(&mut self) -> Option<Step> {
        self.done = self.done.checked_sub(1)?;
        Some(self.steps[self.done].back())
    }
    pub(crate) fn again(&mut self) -> Option<Step> {
        let step = self.steps.get(self.done)?;
        self.done += 1;
        Some(step.clone())
    }
    /// The last ones, for the file.
    pub(crate) fn last(&self, kept: usize) -> Self {
        let from = self.steps.len().saturating_sub(kept).max(self.too_many(SQUARES_KEPT)).min(self.done);
        let to = self.steps.len().min(from + kept);
        Self { steps: self.steps[from..to].to_vec(), done: self.done - from }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Coat;

    /// 25 blocks a step: what a stroke over a map of 40 by 40 cells keeps.
    #[test]
    fn many_wide_strokes_do_not_fill_the_memory_or_the_file() {
        let coat = Coat::try_from("4096*f".to_owned()).unwrap();
        let step = |k: usize| Step { paint: (0..25).map(|x| Dye { at: [x, 0], was: None, is: Some(coat.clone()) }).collect(), ..Step::named(&k.to_string()) };
        let mut history = History::default();
        (0..700).for_each(|k| history.push(step(k)));
        assert_eq!((history.steps.len(), history.done), (SQUARES / 25, SQUARES / 25));
        assert_eq!(history.steps.last().unwrap().name, "699");
        let kept = history.last(KEPT);
        assert_eq!((kept.steps.len(), kept.done), (SQUARES_KEPT / 25, SQUARES_KEPT / 25));
        assert_eq!(kept.steps.last().unwrap().name, "699");
        // one step alone may be larger than all that is allowed: it stays
        let wide = Step { paint: (0..SQUARES as i32 + 9).map(|x| Dye { at: [x, 0], was: None, is: Some(coat.clone()) }).collect(), ..Step::named("вся карта") };
        history.push(wide);
        assert_eq!((history.steps.len(), history.done), (1, 1));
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
