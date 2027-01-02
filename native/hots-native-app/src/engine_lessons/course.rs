//! The way of the match as the lessons lead it: orders one after another, with the loops that have to be reached between them, and orders
//! that are to come at a loop of their own.
//!
//! An order at its loop is a line of a journal (play/live.rs, `Journal`): the engine does it at the beginning of just that loop. What it has
//! been given that way it does not forget when the match is taken back, so it gets each line only shortly before, and before the match is
//! taken back it goes on to the last of them.
use super::now;
use crate::engine_view::{Engine, Stage};
use hots_play::play::live::{Command, Event};
use hots_play::play::surface::look::{Answer, Ask};
use std::collections::VecDeque;
use std::path::PathBuf;

enum Step {
    Send(Command),
    /// The rest waits until the match has come to this loop.
    Arrive(u32),
    /// The rest waits until the engine has told this of the loop where the match stands.
    Look(Ask, Hear),
    Told(u64, Hear),
}
#[derive(Default)]
pub struct Course {
    steps: VecDeque<Step>,
    /// By loop.
    later: VecDeque<Line>,
    /// The last loop the engine has a line for.
    given: u32,
    /// The match has come to this loop, and may have gone on since.
    reached: u32,
    files: u32,
    journal: Option<(PathBuf, PathBuf, Then)>,
}
/// A loop and what is done at it, as a line of the journal without the loop.
pub type Line = (u32, String);
type Then = Box<dyn FnOnce(&mut Engine, String)>;
type Hear = Box<dyn FnOnce(&mut Engine, Answer)>;
impl Course {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "steps": self.steps.len(), "later": self.later.len(), "given": self.given })
    }
    pub fn is_busy(&self) -> bool {
        !self.steps.is_empty()
    }
}
/// So many loops before its own a line is given: more than the match goes on while a picture reaches the client, at the highest speed too.
const BEFORE: u32 = 12;

/// Sends a command as soon as all before it are through.
pub fn in_turn(engine: &mut Engine, command: Command) {
    let course = &mut engine.lessons.course;
    match &command {
        Command::Open { .. } | Command::Close => *course = Course::default(),
        Command::Seek(to) => {
            let to = *to;
            if engine.stage == Stage::Running {
                engine.seeking = Some((to, 0));
            }
            // while the match hastens to a loop it hears nothing: what belongs to the way there goes first
            give(engine, to);
        }
        _ => {}
    }
    let course = &mut engine.lessons.course;
    if course.steps.is_empty() {
        engine.send_now(command);
    } else {
        course.steps.push_back(Step::Send(command));
    }
}
/// Calls `then` with what the engine tells of the loop the match has come to by then; all that comes next waits for it.
pub fn look(engine: &mut Engine, ask: Ask, then: impl FnOnce(&mut Engine, Answer) + 'static) {
    engine.lessons.course.steps.push_back(Step::Look(ask, Box::new(then)));
    go_through(engine);
}
/// The steps that need not wait.
fn go_through(engine: &mut Engine) {
    loop {
        match engine.lessons.course.steps.pop_front() {
            Some(Step::Send(command)) => engine.send_now(command),
            Some(Step::Look(ask, then)) => {
                let ask = engine.ask(ask);
                engine.lessons.course.steps.push_front(Step::Told(ask, then));
                return;
            }
            Some(Step::Told(ask, then)) => match engine.told(ask) {
                Some(answer) => then(engine, answer),
                None => {
                    engine.lessons.course.steps.push_front(Step::Told(ask, then));
                    return;
                }
            },
            Some(step) => {
                engine.lessons.course.steps.push_front(step);
                return;
            }
            None => return,
        }
    }
}
/// What has not been sent yet is not sent any more.
pub fn stop(engine: &mut Engine) {
    engine.lessons.course.steps.clear();
    engine.lessons.course.later.clear();
}
/// To this loop; all that comes next waits until the match is there. (The engine keeps orders till then, but not another way.)
pub fn go_to(engine: &mut Engine, at: u32) {
    in_turn(engine, Command::Seek(at));
    arrive(engine, at);
}
fn arrive(engine: &mut Engine, at: u32) {
    engine.lessons.course.steps.push_back(Step::Arrive(at));
}
/// To the beginning of a loop with all that was done before it, and with nothing that was done from there on. Even when the match stands just
/// there: an order at a loop goes only when the match is taken back before it.
pub fn back_to(engine: &mut Engine, at: u32) {
    let given = std::mem::take(&mut engine.lessons.course.given);
    let is_ahead = given >= engine.lessons.course.reached && now(engine).is_none_or(|now| given >= now);
    engine.lessons.course.steps.clear();
    engine.lessons.course.later.clear();
    engine.send_now(Command::Pause);
    if given != 0 && is_ahead {
        go_to(engine, given + 1);
    }
    in_turn(engine, Command::Seek(at.saturating_sub(1)));
    go_to(engine, at);
}
/// At the beginning of this loop, or as soon as it can be if that is over.
pub fn at(engine: &mut Engine, at: u32, command: String) {
    let later = &mut engine.lessons.course.later;
    let place = later.partition_point(|other| other.0 <= at);
    later.insert(place, (at, command));
}
/// Gives the engine the lines of the loops before this one.
fn give(engine: &mut Engine, until: u32) {
    let course = &mut engine.lessons.course;
    let count = course.later.partition_point(|line| line.0 < until);
    if count == 0 {
        return;
    }
    let lines: String = course.later.drain(..count).map(|(at, command)| {
        course.given = course.given.max(at);
        format!("@{at} {command}\n")
    }).collect();
    let file = new_file(engine);
    if let Err(why) = std::fs::write(&file, lines) {
        engine.refused = Some((why.to_string(), std::time::Instant::now()));
        return;
    }
    let command = Command::Journal { save: false, file };
    if engine.lessons.course.steps.is_empty() {
        engine.send_now(command);
    } else {
        engine.lessons.course.steps.push_back(Step::Send(command));
    }
}
fn new_file(engine: &mut Engine) -> PathBuf {
    let course = &mut engine.lessons.course;
    course.files = (course.files + 1) % 64;
    let name = course.files.to_string();
    super::passing(engine, &name)
}
/// Calls `then` with all that has been done in the match since it was opened.
pub fn with_journal(engine: &mut Engine, then: impl FnOnce(&mut Engine, Vec<Line>) + 'static) {
    with_file(engine, |file| Command::Journal { save: true, file }, move |engine, text| then(engine, lines(&text)));
}
/// Calls `then` with what the engine writes for this command.
pub fn with_file(engine: &mut Engine, command: impl Fn(PathBuf) -> Command, then: impl FnOnce(&mut Engine, String) + 'static) {
    let (file, next) = (new_file(engine), new_file(engine));
    let _ = (std::fs::remove_file(&file), std::fs::remove_file(&next));
    // the second one is there when the first is whole
    in_turn(engine, command(file.clone()));
    in_turn(engine, command(next.clone()));
    engine.lessons.course.journal = Some((file, next, Box::new(then)));
}
/// The lines of a journal.
fn lines(text: &str) -> Vec<Line> {
    text.lines().filter_map(|line| line.strip_prefix('@')?.split_once(' ')).filter_map(|(at, command)| Some((at.parse().ok()?, command.to_owned()))).collect()
}

pub fn go_on(engine: &mut Engine) {
    if matches!(engine.lessons.course.steps.front(), Some(Step::Told(..))) {
        go_through(engine);
    }
    if engine.lessons.course.journal.as_ref().is_some_and(|journal| journal.1.exists()) {
        if let Some((file, _, then)) = engine.lessons.course.journal.take() {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            then(engine, text);
        }
    }
    if engine.lessons.course.steps.is_empty() && engine.seeking.is_none() && !engine.lessons.course.later.is_empty() {
        let at = engine.seen().at;
        give(engine, at + BEFORE);
    }
}
pub fn event(engine: &mut Engine, event: &Event) {
    if let Event::Seeking { to, percent: 100 } = event {
        engine.lessons.course.reached = *to;
    }
    match event {
        Event::Seeking { to, percent: 100 } if matches!(engine.lessons.course.steps.front(), Some(Step::Arrive(at)) if at == to) => {
            engine.lessons.course.steps.pop_front();
            go_through(engine);
        }
        Event::Error { .. } => engine.lessons.course.steps.clear(),
        _ => {}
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
