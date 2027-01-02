//! The same stretch of the match several times, each time with something else at its beginning (talent.rs, repeats.rs, timing.rs). The engine
//! goes through each as fast as it can, what became of the heroes is what the game itself counts and the loops it has written, and at the end the match stands
//! again where it stood.
use super::course::{self, back_to, in_turn, Line};
use super::tape::{self, Frame, Total};
use super::{facts, now};
use crate::engine_view::Engine;
use hots_play::play::live::{Command, Event};
use hots_play::play::surface::look::{Answer, Ask};
use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// One time through. `first`: at its beginning; `timed`: at their loops.
#[derive(Clone, Default)]
pub struct Run {
    pub label: String,
    pub first: Vec<Command>,
    pub timed: Vec<Line>,
}
/// What the game itself counts for a player (scorevaluedata.xml), in this order.
const SCORES: [&str; 4] = ["HeroDamage", "Healing", "SelfHealing", "Deaths"];
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    pub damage: f32,
    pub healing: f32,
    pub self_healing: f32,
    pub deaths: f32,
}
impl std::ops::Add for Score {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self { damage: self.damage + other.damage, healing: self.healing + other.healing, self_healing: self.self_healing + other.self_healing, deaths: self.deaths + other.deaths }
    }
}
pub type Scores = BTreeMap<u8, Score>;
/// Asks for the count of all ten, once the match stands where it is on its way to.
pub fn count(engine: &mut Engine, then: impl FnOnce(&mut Engine, Scores) + 'static) {
    let ask = (1..=10u8).flat_map(|player| SCORES.map(|value| (player, value.to_owned()))).collect();
    course::look(engine, Ask::Scores(ask), move |engine, answer| {
        let Answer::List(told) = answer else { return };
        let told: Vec<f32> = told.iter().map(|text| text.parse().unwrap_or(0.0)).collect();
        let scores = told.chunks_exact(SCORES.len()).zip(1..).map(|(of, player)| (player, Score { damage: of[0], healing: of[1], self_healing: of[2], deaths: of[3] })).collect();
        then(engine, scores);
    });
}
pub struct Done {
    pub label: String,
    /// The loop after which not all is as it was in the first time through; of `Repeats` the heroes alone.
    pub parted: Option<u32>,
    /// What was counted in these loops.
    pub scores: Scores,
    /// The loops in which the watched unit was hit.
    pub hits: Vec<u32>,
    pub totals: BTreeMap<u8, Total>,
    /// The heroes' ways, a place every choice::STEP loops, as long as they lived.
    pub ways: BTreeMap<u8, Vec<[f32; 2]>>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    Talent,
    Repeats,
    Timing,
    Drill,
    Choice,
}
type Read = Receiver<std::io::Result<Option<(Vec<Frame>, Vec<u32>)>>>;
pub struct Runs {
    pub whose: Whose,
    pub from: u32,
    pub to: u32,
    pub all: usize,
    left: VecDeque<Run>,
    run: Run,
    /// The loop the match is on its way to.
    until: u32,
    reading: Option<Read>,
    /// The count at `from` and at `to`.
    counted: [Scores; 2],
    pub done: Vec<Done>,
    /// The loops of the first time through.
    was: Vec<Frame>,
    /// Tag and player.
    pub heroes: Vec<(u32, u8)>,
    /// Where the match stood, and what had been done in it from `from` on.
    stood: u32,
    recorded: bool,
    before: Vec<Line>,
    begun: std::time::Instant,
    /// A unit, and the player whose abilities hit it or do not.
    pub watch: Option<(u32, u8)>,
}
impl Runs {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "whose": format!("{:?}", self.whose), "from": self.from, "to": self.to, "done": self.done.len(), "all": self.all, "seconds": self.begun.elapsed().as_secs_f32() })
    }
}
/// The hero units there are, by tag and player.
pub fn heroes(engine: &Engine) -> Vec<(u32, u8)> {
    let seen = engine.seen();
    let is_hero = |unit: &&hots_play::play::surface::look::Unit| (1..=10).contains(&unit.player) && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some();
    seen.units.iter().filter(is_hero).map(|unit| (unit.tag, unit.player)).collect()
}

/// `from` is the loop the match stands at, or one before it. `before`: what had been done from there on, by the journal.
pub fn start(engine: &mut Engine, whose: Whose, from: u32, to: u32, runs: Vec<Run>, before: Vec<Line>) -> Result<(), String> {
    let stood = now(engine).ok_or("Матч ещё перематывается")?;
    let recorded = engine.lessons.match_.recording && engine.lessons.enter.inside.is_none();
    let all = runs.len();
    engine.lessons.runs = Some(Runs {
        whose, from, to, all, left: runs.into(), run: Run::default(), until: 0, reading: None, counted: Default::default(), done: Vec::new(), was: Vec::new(), heroes: heroes(engine), stood, recorded, before, begun: std::time::Instant::now(), watch: None,
    });
    next(engine);
    Ok(())
}
/// The same from a loop the match need not stand at; where it stands afterwards is up to who asks for it.
pub fn start_at(engine: &mut Engine, whose: Whose, from: u32, to: u32, runs: Vec<Run>) {
    let all = runs.len();
    engine.lessons.runs = Some(Runs {
        whose, from, to, all, left: runs.into(), run: Run::default(), until: 0, reading: None, counted: Default::default(), done: Vec::new(), was: Vec::new(), heroes: heroes(engine), stood: from, recorded: false, before: Vec::new(), begun: std::time::Instant::now(), watch: None,
    });
    next(engine);
}
fn next(engine: &mut Engine) {
    let Some(mut runs) = engine.lessons.runs.take() else { return };
    let Some(run) = runs.left.pop_front() else {
        if runs.whose != Whose::Drill {
            restore(engine, &runs);
        }
        super::done(engine, runs);
        return;
    };
    back_to(engine, runs.from);
    count(engine, |engine, scores| keep(engine, 0, scores));
    for command in run.first.iter().cloned() {
        in_turn(engine, command);
    }
    for (at, command) in run.timed.iter().cloned() {
        course::at(engine, at, command);
    }
    course::go_to(engine, runs.to);
    count(engine, |engine, scores| keep(engine, 1, scores));
    in_turn(engine, Command::Seek(runs.to + 1));
    (runs.until, runs.run) = (runs.to + 1, run);
    engine.lessons.runs = Some(runs);
}
fn keep(engine: &mut Engine, k: usize, scores: Scores) {
    if let Some(runs) = &mut engine.lessons.runs {
        runs.counted[k] = scores;
    }
}
/// The match as it stood before all this.
fn restore(engine: &mut Engine, runs: &Runs) {
    back_to(engine, runs.from);
    if runs.recorded {
        in_turn(engine, Command::Recorded(true)); // forgets what the last run did
    } else {
        // the order that is done at once makes the engine forget the rest
        in_turn(engine, Command::RecordedOf { player: 0, on: false });
        for (at, command) in &runs.before {
            course::at(engine, *at, command.clone());
        }
    }
    if runs.stood > runs.from {
        in_turn(engine, Command::Seek(runs.stood));
    }
}
pub fn stop(engine: &mut Engine) {
    if let Some(runs) = engine.lessons.runs.take() {
        restore(engine, &runs);
    }
}
pub fn event(engine: &mut Engine, event: &Event) {
    let stream = engine.lessons.match_.stream.clone();
    let Some(runs) = &mut engine.lessons.runs else { return };
    match event {
        Event::Seeking { to, percent: 100 } if *to == runs.until && runs.reading.is_none() => {
            let (tell, told) = channel();
            let (from, to, watch) = (runs.from, runs.to, runs.watch);
            std::thread::spawn(move || {
                let hits = || watch.and_then(|(unit, caster)| Some(facts::hits(&facts::read(&stream, from, to)?, unit, caster))).unwrap_or_default();
                let _ = tell.send(tape::read(&stream, from, to).map(|frames| frames.map(|frames| (frames, hits()))));
            });
            runs.reading = Some(told);
        }
        Event::Error { .. } => {
            engine.lessons.runs = None;
            engine.lessons.drills.stop();
        }
        // without it the two are the same, and that would say nothing
        Event::Refused { .. } if runs.whose == Whose::Talent => stop(engine),
        _ => {}
    }
}
pub fn go_on(engine: &mut Engine) {
    let Some(runs) = &mut engine.lessons.runs else { return };
    match runs.reading.as_ref().map(Receiver::try_recv) {
        None | Some(Err(TryRecvError::Empty)) => return,
        Some(Ok(Ok(Some((frames, hits))))) => {
            let totals = tape::totals(&frames, &runs.heroes);
            let ways = if runs.whose == Whose::Choice { tape::ways(&frames, &runs.heroes, super::choice::STEP) } else { BTreeMap::new() };
            let [before, after] = std::mem::take(&mut runs.counted);
            let of = |player: &u8, now: Score| {
                let was = before.get(player).copied().unwrap_or_default();
                Score { damage: now.damage - was.damage, healing: now.healing - was.healing, self_healing: now.self_healing - was.self_healing, deaths: now.deaths - was.deaths }
            };
            let scores = after.iter().map(|(player, now)| (*player, of(player, *now))).collect();
            let parted = runs.was.iter().zip(&frames).find(|(a, b)| if runs.whose == Whose::Repeats { !a.is_as_for(b, &runs.heroes) } else { !a.is_as(b) }).map(|(a, _)| a.at);
            if runs.done.is_empty() {
                runs.was = frames;
            }
            runs.done.push(Done { label: std::mem::take(&mut runs.run.label), parted, scores, hits, totals, ways });
            runs.reading = None;
            next(engine);
        }
        // the engine writes its file in pieces: a few loops more, then the last one is in it
        Some(Ok(Ok(None))) if runs.until < runs.to + 200 => {
            (runs.reading, runs.until) = (None, runs.until + 16);
            let until = runs.until;
            in_turn(engine, Command::Seek(until));
        }
        Some(_) => {
            engine.refused = Some(("Такты матча не читаются".to_owned(), std::time::Instant::now()));
            stop(engine);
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
