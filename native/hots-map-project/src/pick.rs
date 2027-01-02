//! Choosing several, and carrying them elsewhere.
use crate::{
    kinds::Kinds,
    place::{Angle, At, Symmetry},
    project::{Id, Project, Thing},
    rules::Rule,
};
use serde::{Deserialize, Serialize};

/// All of the same kind and owner; walls and gates in whatever direction.
pub fn same(project: &Project, kinds: &Kinds, id: Id) -> Vec<Id> {
    let Some(like) = project.get(id) else { return Vec::new() };
    let mut names: Vec<&str> = kinds.brothers(like.what.name()).map(|b| b.1).collect();
    names.push(like.what.name());
    project.things().filter(|(_, t)| t.player == like.player && names.contains(&t.what.name())).map(|(id, _)| id).collect()
}

/// Things taken from the map, about their middle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    things: Vec<Thing>,
    /// What happens with them and them alone: in these rules the first of the things has the number 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rules: Vec<Rule>,
}
impl Clip {
    /// About the place [0, 0], for the rules see there.
    pub fn made(things: Vec<Thing>, rules: Vec<Rule>) -> Self {
        Self { things, rules }
    }
    /// Their rules, when they have been put about a place and have become these things.
    pub fn rules_for(&self, at: At, ids: &[Id]) -> Vec<Rule> {
        if ids.len() != self.things.len() {
            return Vec::new();
        }
        let put = |rule: &Rule| {
            let mut rule = rule.clone();
            for id in rule.things() {
                *id = *ids.get((id.0 as usize).checked_sub(1)?)?;
            }
            rule.places().into_iter().for_each(|place| *place = place.plus(at));
            Some(rule)
        };
        self.rules.iter().filter_map(put).collect()
    }
    /// The middle of the frame around them. On the grid, so that what stood on it does so again.
    pub fn middle(project: &Project, ids: &[Id]) -> Option<At> {
        let all: Vec<At> = ids.iter().filter_map(|id| Some(project.get(*id)?.at)).collect();
        let between = |of: fn(&At) -> i32| Some((all.iter().map(of).min()? + all.iter().map(of).max()?).div_euclid(2));
        Some(project.grid.place(At::raw(between(|a| a.x.0)?, between(|a| a.y.0)?)))
    }
    pub fn of(project: &Project, ids: &[Id]) -> Self {
        Self::about(project, ids, Self::middle(project, ids).unwrap_or_default())
    }
    /// About a place of one's own choice.
    pub fn about(project: &Project, ids: &[Id], middle: At) -> Self {
        let of_theirs = |rule: &Rule| {
            let mut rule = rule.clone();
            let mut things = rule.things();
            if things.is_empty() {
                return None;
            }
            for id in &mut things {
                **id = Id(ids.iter().position(|one| *one == **id)? as u32 + 1);
            }
            rule.places().into_iter().for_each(|place| *place = place.minus(middle));
            Some(rule)
        };
        let is_whole = ids.iter().all(|id| project.get(*id).is_some());
        let rules = if is_whole { project.rules.iter().filter_map(of_theirs).collect() } else { Vec::new() };
        Self { rules, things: ids.iter().filter_map(|id| project.get(*id)).map(|t| Thing { at: t.at.minus(middle), pair: None, ..t.clone() }).collect() }
    }
    /// One that is not on the map yet.
    pub fn one(thing: Thing) -> Self {
        Self { things: vec![Thing { at: At::default(), pair: None, ..thing }], rules: Vec::new() }
    }
    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }
    pub fn turn(&mut self, kinds: &Kinds, by: Angle) {
        self.rules.iter_mut().flat_map(Rule::places).for_each(|place| *place = place.around(At::default(), by));
        self.things = std::mem::take(&mut self.things).into_iter().map(|t| t.turned(kinds, by, At::default())).collect();
    }
    pub fn mirror(&mut self, kinds: &Kinds, by: Symmetry) {
        self.rules.iter_mut().flat_map(Rule::places).for_each(|place| *place = by.place(*place, At::default()));
        self.things = std::mem::take(&mut self.things).into_iter().map(|t| t.mirrored(kinds, by, At::default())).collect();
    }
    /// What would stand there.
    pub fn at(&self, at: At) -> Vec<Thing> {
        self.things.iter().map(|t| Thing { at: t.at.plus(at), ..t.clone() }).collect()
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
