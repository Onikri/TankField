//! What happens on a map while it is played: when something has come to pass, things are done. Whoever plays the map asks `Course` every few loops;
//! it knows neither the engine nor the window.
use crate::{place::Fixed, project::Id, story::Shot, At};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub const MOST_RULES: usize = 60;
pub const MOST_DEEDS: usize = 12;
/// The match's loops in a second.
pub const LOOPS: f64 = 16.0;

/// Whose heroes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    #[default]
    Any,
    Blue,
    Red,
}
impl Who {
    pub const ALL: [(Self, &'static str); 3] = [(Self::Any, "Любой герой"), (Self::Blue, "Герой синих"), (Self::Red, "Герой красных")];
    /// The players 1 to 5 are the blue ones, 6 to 10 the red ones.
    pub fn is(self, player: u8) -> bool {
        match self {
            Self::Any => (1..=10).contains(&player),
            Self::Blue => (1..=5).contains(&player),
            Self::Red => (6..=10).contains(&player),
        }
    }
    /// The side's own, its computer's too.
    pub fn has(self, player: u8) -> bool {
        match self {
            Self::Any => (1..=12).contains(&player),
            Self::Blue => (1..=5).contains(&player) || player == 11,
            Self::Red => (6..=10).contains(&player) || player == 12,
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Any => Self::Any,
            Self::Blue => Self::Red,
            Self::Red => Self::Blue,
        }
    }
    /// The side's computer; `Any`: nobody.
    pub fn computer(self) -> u8 {
        match self {
            Self::Any => 0,
            Self::Blue => 11,
            Self::Red => 12,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// The map has begun.
    Begins,
    /// Again and again after so many seconds.
    Every { seconds: Fixed },
    /// A hero comes into the circle.
    Enters { who: Who, at: At, radius: Fixed },
    /// All that has come of this thing has fallen.
    Falls { what: Id },
    /// One of this thing has no more than so many hundredths of its life left.
    Weakens { what: Id, percent: u8 },
    /// A hero dies.
    Dies { who: Who },
    /// Another rule has happened.
    Follows { rule: u32 },
    /// A point, or anything else that can change its side, is this side's now.
    Taken { what: Id, who: Who },
    /// All points of the map are this side's.
    Holds { who: Who },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    /// Words over the picture.
    Says { text: String, seconds: Fixed },
    /// The camera shows a place, the match goes on.
    Shows { shot: Shot },
    /// A film of several places, with words; `rests`: the match stands still meanwhile, when it is played alone.
    Films { shots: Vec<Shot>, rests: bool },
    /// A decoration goes to a place, and up or down, in so many seconds; one that barred the way does so no more: a gate, a bridge, a ship.
    Moves { what: Id, to: At, up: Fixed, seconds: Fixed },
    /// It comes back to its place, and bars the way again.
    Returns { what: Id, seconds: Fixed },
    /// Those of a thing that wait to be called come (`Duty::called`).
    Calls { what: Id },
    /// All that has come of the thing leaves its way and goes there, fighting.
    Sends { what: Id, to: At },
    /// All that has come of the thing goes from the map.
    Removes { what: Id },
    /// The lanes' waves come, or come no more.
    Waves { on: bool },
    /// The heroes get this level.
    Levels { who: Who, level: u8 },
    /// Life, mana and cooldowns of the heroes as new.
    Heals { who: Who },
    /// The machine is open for this side; `Any`: for both.
    Opens { what: Id, who: Who },
    /// Nobody gets into the machine any more.
    Shuts { what: Id },
    /// The thing goes over to this side; `Any`: it is nobody's.
    Gives { what: Id, who: Who },
    /// All that has come of the thing loses so many hundredths of its whole life.
    Strikes { what: Id, percent: u8 },
    /// The dragon wakes, flies along all lanes for this side and freezes the other one's buildings and troops for so many seconds.
    Flies { what: Id, who: Who, seconds: Fixed },
    /// Frost about the heroes of a side: whoever of the other side comes near is slower by so many hundredths.
    Chills { who: Who, seconds: Fixed, heroes: u8, others: u8 },
    /// The map is over: the words stay, and nothing more happens by the rules.
    Ends { text: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Never given twice in a map: other rules mean it by this.
    pub id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub when: When,
    /// Seconds from then until it is done.
    #[serde(default)]
    pub wait: Fixed,
    /// Every time it comes to pass, not the first time alone.
    #[serde(default)]
    pub again: bool,
    #[serde(default)]
    pub does: Vec<Deed>,
}
impl Rule {
    /// The things it names, each once for every time.
    pub fn things(&mut self) -> Vec<&mut Id> {
        let mut all: Vec<&mut Id> = Vec::new();
        match &mut self.when {
            When::Falls { what } | When::Weakens { what, .. } | When::Taken { what, .. } => all.push(what),
            _ => {}
        }
        for deed in &mut self.does {
            match deed {
                Deed::Calls { what } | Deed::Sends { what, .. } | Deed::Removes { what } | Deed::Opens { what, .. } | Deed::Shuts { what } | Deed::Gives { what, .. } | Deed::Moves { what, .. } | Deed::Returns { what, .. } | Deed::Strikes { what, .. } | Deed::Flies { what, .. } => all.push(what),
                _ => {}
            }
        }
        all
    }
    /// And the places on the map.
    pub fn places(&mut self) -> Vec<&mut At> {
        let mut all: Vec<&mut At> = Vec::new();
        if let When::Enters { at, .. } = &mut self.when {
            all.push(at);
        }
        for deed in &mut self.does {
            match deed {
                Deed::Sends { to, .. } => all.push(to),
                Deed::Moves { to, .. } => all.push(to),
                Deed::Shows { shot } => all.push(&mut shot.at),
                Deed::Films { shots, .. } => all.extend(shots.iter_mut().map(|shot| &mut shot.at)),
                _ => {}
            }
        }
        all
    }
    pub fn new(all: &[Rule]) -> Self {
        Self { id: all.iter().map(|rule| rule.id).max().map_or(1, |id| id + 1), name: String::new(), when: When::Begins, wait: Fixed(0), again: false, does: Vec::new() }
    }
}

/// How it stands with what has come of a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Life {
    pub alive: usize,
    /// Asked for and not there yet.
    pub coming: usize,
    /// The least share of its life one of them has.
    pub least: f64,
    /// The player of the first of them.
    pub owner: u8,
}
/// The match as the rules see it.
pub struct Sight<'a> {
    /// Since the map has begun.
    pub loops: u32,
    /// The heroes that live: the player and the place.
    pub heroes: &'a [(u8, [f64; 2])],
    pub life: &'a dyn Fn(Id) -> Life,
    /// The map's points that can be captured.
    pub points: &'a [Id],
}
/// How far the rules of a map have come.
#[derive(Clone, Debug, Default)]
pub struct Course {
    held: BTreeMap<u32, bool>,
    /// What has happened once.
    happened: BTreeMap<u32, u32>,
    /// To be done at these loops.
    due: VecDeque<(u32, u32)>,
    /// Things that have had somebody alive.
    lived: Vec<Id>,
    heroes: Vec<u8>,
    over: bool,
}
fn loops(seconds: Fixed) -> u32 {
    (seconds.real().max(0.0) * LOOPS).round() as u32
}
impl Course {
    pub fn is_over(&self) -> bool {
        self.over
    }
    pub fn happened(&self) -> impl Iterator<Item = u32> + '_ {
        self.happened.keys().copied()
    }
    /// The rules whose deeds are to be done now, by their places in `rules`, in the order of their time.
    pub fn go_on(&mut self, rules: &[Rule], seen: &Sight) -> Vec<usize> {
        if self.over {
            return Vec::new();
        }
        for id in rules.iter().filter_map(|rule| match rule.when {
            When::Falls { what } | When::Weakens { what, .. } => Some(what),
            _ => None,
        }) {
            if !self.lived.contains(&id) && (seen.life)(id).alive > 0 {
                self.lived.push(id);
            }
        }
        let alive: Vec<u8> = seen.heroes.iter().map(|hero| hero.0).collect();
        let dead: Vec<u8> = self.heroes.iter().copied().filter(|player| !alive.contains(player)).collect();
        for player in &alive {
            if !self.heroes.contains(player) {
                self.heroes.push(*player);
            }
        }
        self.heroes.retain(|player| alive.contains(player));
        for rule in rules {
            // how often it has come to pass by now
            let was = self.held.get(&rule.id).copied().unwrap_or(false);
            let holds = match &rule.when {
                When::Begins => true,
                When::Every { seconds } => {
                    let each = loops(*seconds).max(LOOPS as u32 / 4);
                    let done = self.happened.get(&rule.id).copied().unwrap_or(0);
                    if seen.loops / each > done {
                        self.happens(rule, seen.loops);
                    }
                    continue;
                }
                When::Enters { who, at, radius } => {
                    let [x, y] = at.real();
                    seen.heroes.iter().any(|(player, place)| who.is(*player) && (place[0] - x).hypot(place[1] - y) <= radius.real())
                }
                When::Falls { what } => {
                    let life = (seen.life)(*what);
                    self.lived.contains(what) && life.alive == 0 && life.coming == 0
                }
                When::Weakens { what, percent } => {
                    let life = (seen.life)(*what);
                    self.lived.contains(what) && life.alive > 0 && life.least * 100.0 <= f64::from(*percent)
                }
                When::Dies { who } => {
                    // each death by itself: there is no state that ends in between
                    if dead.iter().any(|player| who.is(*player)) && (rule.again || !self.happened.contains_key(&rule.id)) {
                        self.happens(rule, seen.loops);
                    }
                    continue;
                }
                When::Taken { what, who } => (seen.life)(*what).alive > 0 && who.has((seen.life)(*what).owner),
                When::Holds { who } => {
                    let all = |side: Who| !seen.points.is_empty() && seen.points.iter().all(|id| side.has((seen.life)(*id).owner));
                    if *who == Who::Any { all(Who::Blue) || all(Who::Red) } else { all(*who) }
                }
                When::Follows { .. } => continue, // below
            };
            if matches!(rule.when, When::Falls { .. }) && !holds && was {
                // they have come again and may fall again
                self.held.insert(rule.id, false);
            } else {
                self.held.insert(rule.id, holds);
            }
            if holds && !was && (rule.again && rule.when != When::Begins || !self.happened.contains_key(&rule.id)) {
                self.happens(rule, seen.loops);
            }
        }
        let mut done = Vec::new();
        while let Some(k) = self.due.iter().position(|(at, _)| *at <= seen.loops) {
            let (_, id) = self.due.remove(k).expect("found just now");
            let Some(k) = rules.iter().position(|rule| rule.id == id) else { continue };
            done.push(k);
            for next in rules.iter().filter(|next| matches!(next.when, When::Follows { rule } if rule == id)) {
                if next.again || !self.happened.contains_key(&next.id) {
                    // two that follow each other take turns of a second at least
                    let round = u32::from(next.id == id || next.again) * LOOPS as u32;
                    self.happened.entry(next.id).and_modify(|n| *n += 1).or_insert(1);
                    self.due.push_back((seen.loops + loops(next.wait).max(round), next.id));
                }
            }
            if rules[k].does.iter().any(|deed| matches!(deed, Deed::Ends { .. })) {
                self.over = true;
                break;
            }
        }
        done
    }
    fn happens(&mut self, rule: &Rule, now: u32) {
        self.happened.entry(rule.id).and_modify(|n| *n += 1).or_insert(1);
        self.due.push_back((now + loops(rule.wait), rule.id));
        self.due.make_contiguous().sort_by_key(|due| due.0);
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
