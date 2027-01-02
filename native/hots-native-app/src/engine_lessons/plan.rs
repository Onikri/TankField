//! The plan of a scenario: what happens after what, as nodes with links between them (plan_view.rs draws it). A turn begins at `Start` and goes along
//! the links; several links from one way out go on side by side. A node that waits keeps the turn until what it waits for has come, a deed is done
//! at once and passes it on, a task is shown to the pupil and has two ways out: done, and too late. Nothing here knows the engine: tasks.rs tells
//! what is so in the match and carries out what comes of it.
use super::scenario::{needs_time, Does, Goal, When, NO_TIME};
use super::tasks::Part;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MOST_NODES: usize = 200;
/// So many nodes may be gone through at one loop: a ring of deeds without a wait would never end.
const AT_ONCE: usize = 400;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: u32,
    /// Its left upper corner on the canvas.
    pub at: [f32; 2],
    pub what: Act,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}
/// From a way out of one node (`port`, from 0) to another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: u32,
    pub port: u8,
    pub to: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "node", rename_all = "snake_case")]
pub enum Act {
    Start,
    Wait { when: When },
    Do { does: Does },
    /// Shown to the pupil. 0: done; 1: the time is over (without a link there the scenario is lost). `seconds` 0: as long as he likes.
    Task { title: String, goals: Vec<Goal>, seconds: u32 },
    /// Goes on once a turn has come along every link that leads here.
    All,
    /// One of its links, by chance.
    Chance,
    /// 0: so many times, once for every turn that comes; 1: when that is over.
    Repeat { times: u32 },
    /// A counter of the plan's own.
    Count { name: String, by: i32 },
    /// 0: the counter is at least so much; 1: it is less.
    Check { name: String, least: i32 },
    Win,
    Lose { why: String },
}
impl Act {
    /// What its ways out are called.
    pub fn ways(&self) -> &'static [&'static str] {
        match self {
            Self::Task { .. } => &["Сделано", "Не вышло"],
            Self::Repeat { .. } => &["Каждый раз", "Когда все"],
            Self::Check { .. } => &["Да", "Нет"],
            Self::Win | Self::Lose { .. } => &[],
            _ => &[""],
        }
    }
    pub fn waits(&self) -> bool {
        matches!(self, Self::Wait { .. } | Self::Task { .. })
    }
}
impl Plan {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }
    pub fn add(&mut self, at: [f32; 2], what: Act) -> u32 {
        let id = self.nodes.iter().map(|node| node.id).max().unwrap_or(0) + 1;
        self.nodes.push(Node { id, at, what, note: String::new() });
        id
    }
    /// A new one behind `from`, as a plan written in code goes.
    pub fn then(&mut self, from: u32, port: u8, what: Act) -> u32 {
        let [x, y] = self.node(from).map_or([0.0; 2], |node| node.at);
        let beside = self.links.iter().filter(|link| link.from == from).count() as f32;
        let id = self.add([x + 250.0, y + beside * 150.0], what);
        self.link(from, port, id);
        id
    }
    pub fn link(&mut self, from: u32, port: u8, to: u32) {
        let link = Link { from, port, to };
        if from != to && !self.links.contains(&link) {
            self.links.push(link);
        }
    }
    pub fn remove(&mut self, id: u32) {
        self.nodes.retain(|node| node.id != id);
        self.links.retain(|link| link.from != id && link.to != id);
    }
    fn after(&self, from: u32, port: u8) -> impl Iterator<Item = u32> + '_ {
        self.links.iter().filter(move |link| link.from == from && link.port == port).map(|link| link.to)
    }
    pub fn does(&self) -> impl Iterator<Item = &Does> {
        self.nodes.iter().filter_map(|node| if let Act::Do { does } = &node.what { Some(does) } else { None })
    }
    pub fn whens(&self) -> impl Iterator<Item = &When> {
        self.nodes.iter().filter_map(|node| if let Act::Wait { when } = &node.what { Some(when) } else { None })
    }
    pub fn goals(&self) -> impl Iterator<Item = &Goal> {
        self.nodes.iter().filter_map(|node| if let Act::Task { goals, .. } = &node.what { Some(goals) } else { None }).flatten()
    }
    /// What a file can say wrong.
    pub fn is_whole(&self) -> bool {
        let known = |id: u32| self.nodes.iter().filter(|node| node.id == id).count() == 1;
        self.nodes.len() <= MOST_NODES && self.nodes.iter().all(|node| known(node.id) && node.at.iter().all(|x| x.is_finite()))
            && self.links.iter().all(|link| known(link.to) && self.node(link.from).is_some_and(|node| usize::from(link.port) < node.what.ways().len()))
    }
    /// What it lacks to be played, and at which node.
    pub fn lacks(&self) -> Option<(u32, &'static str)> {
        if self.is_empty() {
            return None;
        }
        let starts: Vec<u32> = self.nodes.iter().filter(|node| node.what == Act::Start).map(|node| node.id).collect();
        let [start] = starts[..] else { return Some((starts.first().copied().unwrap_or(0), "В плане должен быть ровно один узел «Начало»")) };
        let mut reached = vec![start];
        let mut k = 0;
        while k < reached.len() {
            let from = reached[k];
            for link in self.links.iter().filter(|link| link.from == from) {
                if !reached.contains(&link.to) {
                    reached.push(link.to);
                }
            }
            k += 1;
        }
        if !self.nodes.iter().any(|node| node.what == Act::Win && reached.contains(&node.id)) {
            return Some((start, "До узла «Победа» нельзя дойти: проведите к нему связь"));
        }
        for node in self.nodes.iter().filter(|node| reached.contains(&node.id)) {
            match &node.what {
                Act::Task { goals, .. } if goals.is_empty() => return Some((node.id, "У задачи нет цели")),
                Act::Task { goals, seconds: 0, .. } if needs_time(goals) => return Some((node.id, NO_TIME)),
                Act::Count { name, .. } | Act::Check { name, .. } if name.trim().is_empty() => return Some((node.id, "Назовите счётчик")),
                _ => {}
            }
        }
        None
    }
}

/// How far a plan has come. All of it goes back with "Again".
#[derive(Clone, Default)]
pub struct Going {
    begun: bool,
    /// The nodes that keep a turn, and what has happened since it came.
    pub on: Vec<(u32, Part)>,
    /// How many turns have come: to a node that waits for all, to one that repeats.
    came: BTreeMap<u32, Vec<u32>>,
    times: BTreeMap<u32, u32>,
    pub counts: BTreeMap<String, i32>,
    pub done: Vec<u32>,
    /// Drives what is by chance: every try is another one.
    pub seed: u32,
}
/// What tasks.rs tells of the match at this loop.
pub trait Sight {
    fn comes(&self, when: &When, part: &Part, node: u32) -> bool;
    /// The goals of a task: `part.reached` is brought up to now. Some: it is over, and whether well.
    fn judges(&self, goals: &[Goal], seconds: u32, part: &mut Part) -> Option<bool>;
    fn begins(&self, goals: &[Goal]) -> Part;
    /// Why a task was not done, in the pupil's words.
    fn why(&self, _goals: &[Goal], _part: &Part) -> String {
        "время вышло".to_owned()
    }
}
#[derive(Debug, PartialEq)]
pub enum End {
    Won,
    Lost(String),
}
impl Going {
    pub fn new(seed: u32) -> Self {
        Self { seed, ..Self::default() }
    }
    /// One look at the match: the deeds to be done now, in their order, and whether the scenario is over.
    pub fn goes_on<'a>(&mut self, plan: &'a Plan, sight: &dyn Sight) -> (Vec<&'a Does>, Option<End>) {
        let mut turns: Vec<(u32, u32)> = Vec::new(); // from which node, to which
        if !self.begun {
            self.begun = true;
            turns.extend(plan.nodes.iter().filter(|node| node.what == Act::Start).map(|node| (0, node.id)));
        }
        let mut stays = Vec::new();
        for (id, mut part) in std::mem::take(&mut self.on) {
            let port = match plan.node(id).map(|node| &node.what) {
                Some(Act::Wait { when }) => sight.comes(when, &part, id).then_some(0),
                Some(Act::Task { goals, seconds, .. }) => sight.judges(goals, *seconds, &mut part).map(|well| u8::from(!well)),
                _ => continue,
            };
            let Some(port) = port else {
                stays.push((id, part));
                continue;
            };
            self.done.push(id);
            let mut after = plan.after(id, port).peekable();
            if port == 1 && after.peek().is_none() {
                let goals: &[Goal] = if let Some(Act::Task { goals, .. }) = plan.node(id).map(|node| &node.what) { goals } else { &[] };
                return (Vec::new(), Some(End::Lost(sight.why(goals, &part))));
            }
            turns.extend(after.map(|to| (id, to)));
        }
        self.on = stays;
        let (mut does, mut k) = (Vec::new(), 0);
        while k < turns.len() && k < AT_ONCE {
            let (from, id) = turns[k];
            k += 1;
            let Some(node) = plan.node(id) else { continue };
            let mut port = Some(0);
            match &node.what {
                Act::Start => {}
                Act::Wait { .. } | Act::Task { .. } => {
                    // a turn that comes while it still keeps one begins it anew
                    self.on.retain(|one| one.0 != id);
                    let goals: &[Goal] = if let Act::Task { goals, .. } = &node.what { goals } else { &[] };
                    self.on.push((id, sight.begins(goals)));
                    port = None;
                }
                Act::Do { does: what } => does.push(what),
                Act::All => {
                    let came = self.came.entry(id).or_default();
                    came.push(from);
                    let all: Vec<u32> = plan.links.iter().filter(|link| link.to == id).map(|link| link.from).collect();
                    if all.iter().all(|one| came.contains(one)) { came.clear() } else { port = None }
                }
                Act::Chance => {
                    let all: Vec<u32> = plan.after(id, 0).collect();
                    if !all.is_empty() {
                        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        turns.push((id, all[(self.seed >> 8) as usize % all.len()]));
                    }
                    port = None;
                }
                Act::Repeat { times } => {
                    let so_far = self.times.entry(id).or_default();
                    if *so_far >= *times { (*so_far, port) = (0, Some(1)) } else { *so_far += 1 }
                }
                Act::Count { name, by } => *self.counts.entry(name.clone()).or_default() += by,
                Act::Check { name, least } => port = Some(u8::from(self.counts.get(name).copied().unwrap_or(0) < *least)),
                Act::Win => return (does, Some(End::Won)),
                Act::Lose { why } => return (does, Some(End::Lost(why.clone()))),
            }
            if let Some(port) = port {
                self.done.push(id);
                turns.extend(plan.after(id, port).map(|to| (id, to)));
            }
        }
        (does, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Waits for a time are over at once, tasks are done well when `well`.
    struct Plain {
        well: Option<bool>,
    }
    impl Sight for Plain {
        fn comes(&self, _: &When, _: &Part, _: u32) -> bool { true }
        fn judges(&self, _: &[Goal], _: u32, _: &mut Part) -> Option<bool> { self.well }
        fn begins(&self, _: &[Goal]) -> Part { Part::default() }
    }
    fn say(text: &str) -> Act { Act::Do { does: Does::Say { text: text.into(), seconds: 1.0 } } }
    #[test]
    fn a_ring_that_repeats_and_ends() {
        let mut plan = Plan::default();
        let start = plan.add([0.0; 2], Act::Start);
        let ring = plan.then(start, 0, Act::Repeat { times: 3 });
        let deed = plan.then(ring, 0, say("ещё"));
        let wait = plan.then(deed, 0, Act::Wait { when: When::Time { seconds: 1.0 } });
        plan.link(wait, 0, ring);
        plan.then(ring, 1, Act::Win);
        assert!(plan.is_whole() && plan.lacks().is_none());
        let (mut going, mut said) = (Going::new(1), 0);
        for _ in 0..10 {
            let (does, end) = going.goes_on(&plan, &Plain { well: None });
            said += does.len();
            if end.is_some() {
                assert_eq!((said, end), (3, Some(End::Won)));
                return;
            }
        }
        panic!("it never ended");
    }
    #[test]
    fn a_task_side_by_side_and_too_late() {
        let mut plan = Plan::default();
        let start = plan.add([0.0; 2], Act::Start);
        let task = plan.then(start, 0, Act::Task { title: "Уйти".into(), goals: vec![Goal::Survive], seconds: 5 });
        let wait = plan.then(start, 0, Act::Wait { when: When::Time { seconds: 1.0 } });
        let all = plan.then(task, 0, Act::All);
        plan.link(wait, 0, all);
        plan.then(all, 0, Act::Win);
        let mut going = Going::new(1);
        assert_eq!(going.goes_on(&plan, &Plain { well: None }).1, None);
        assert_eq!(going.goes_on(&plan, &Plain { well: None }).1, None); // the wait alone is not all
        assert_eq!(going.goes_on(&plan, &Plain { well: Some(true) }).1, Some(End::Won));
        let mut going = Going::new(1);
        going.goes_on(&plan, &Plain { well: None });
        assert!(matches!(going.goes_on(&plan, &Plain { well: Some(false) }).1, Some(End::Lost(_))));
    }
    #[test]
    fn a_ring_without_a_wait_does_not_hang() {
        let mut plan = Plan::default();
        let start = plan.add([0.0; 2], Act::Start);
        let one = plan.then(start, 0, say("а"));
        let two = plan.then(one, 0, say("б"));
        plan.link(two, 0, one);
        assert!(plan.lacks().is_some());
        assert!(Going::new(1).goes_on(&plan, &Plain { well: None }).0.len() <= AT_ONCE);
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
