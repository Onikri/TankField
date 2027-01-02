//! Between the engine and the room's server, on a thread of its own: the match goes on while the window is not drawn. It keeps all frames of the
//! round, hands them to the engine in their order, tells the server the state the engine has reached and what is wished for here.
use super::tell::{command_of, of_a_wish, Told as Turned};
use crate::egui;
use crate::engine_view::FIRST;
use hots_play::play::live::{Act, Command, Ear, Told};
use hots_play::play::surface::Shared;
use hots_room::client::{words, Client, News, Say};
use hots_room::invite::Invite;
use hots_room::wire::{self, Action, Ask, Board, Done, Door, Frame, Look, MemberId, Mode, No, Start};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub enum In {
    /// Of the match with this number: it may have been opened anew since.
    Engine(u32, Told),
    Net(News),
    /// The match is open; its map's file.
    Follow(PathBuf),
    Ask(Ask),
    /// A rule of the map has come to pass.
    Happens(u32),
    Look(Look),
    Leave,
}
/// A room that is opened out of the match that is open here.
pub struct Make {
    pub mode: Mode,
    pub map: String,
    pub build: u32,
    pub seed: u32,
    pub pass: String,
    /// It is a map of one's own, packed.
    pub land: Option<Arc<Vec<u8>>>,
}
/// The map of the coach's own the room is on.
#[derive(Clone, Default)]
pub enum Land {
    /// It is one of the game's.
    #[default]
    No,
    Comes(u32),
    Is(Arc<Vec<u8>>),
}
/// What the picture is made of; the thread writes it, the window reads it.
#[derive(Default)]
pub struct State {
    pub me: MemberId,
    pub room: Option<wire::Room>,
    /// Milliseconds to the server and back.
    pub way: Option<u32>,
    pub lost: bool,
    pub said: Option<String>,
    pub ended: Option<String>,
    /// The match here has to be opened anew: it cannot go back, or it is not the others' any more.
    pub anew: bool,
    pub coach: Option<(Look, Instant)>,
    pub board: Option<Board>,
    /// When the last frame came.
    pub heard: Option<Instant>,
    /// Frames there are, and the loop the match here has reached.
    pub frames: u32,
    pub at: u32,
    /// The engine does here what the frames say. Before that nothing may be done in its match: it would be a match of its own.
    pub follows: bool,
    pub epoch: u32,
    pub land: Land,
    /// The rules of the map that have come to pass and were not shown yet, with the engine's loops.
    pub happened: Vec<(u32, u32)>,
    /// The last sums over the state, by the loops.
    pub sums: BTreeMap<u32, u64>,
}
impl State {
    /// My place, 0: I look on.
    pub fn slot(&self) -> u8 {
        self.member(self.me).map_or(0, |m| m.slot)
    }
    pub fn member(&self, id: MemberId) -> Option<&wire::Member> {
        self.room.as_ref()?.members.iter().find(|m| m.id == id)
    }
    pub fn is_coach(&self) -> bool {
        // who opens the room leads it from the first moment, before the server has told who is in it
        self.room.as_ref().is_some_and(|room| room.members.is_empty()) || self.member(self.me).is_some_and(|m| m.coach)
    }
    /// Who plays this place.
    pub fn holder(&self, slot: u8) -> Option<&wire::Member> {
        self.room.as_ref()?.members.iter().find(|m| m.slot == slot && slot != 0)
    }
}
pub type Known = Arc<Mutex<State>>;
pub fn look(state: &Known) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Fast, and the same everywhere: nobody is kept from anything by it.
pub fn sum(bytes: &[u8]) -> u64 {
    let mut sum = bytes.len() as u64 ^ 0xcbf29ce484222325;
    let mut words = bytes.chunks_exact(8);
    for word in &mut words {
        sum = (sum ^ u64::from_le_bytes(word.try_into().expect("eight bytes"))).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(29);
    }
    words.remainder().iter().fold(sum, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x100000001b3))
}
/// The program itself: two that are not the same do not play the same match.
fn program() -> u64 {
    static PROGRAM: OnceLock<u64> = OnceLock::new();
    *PROGRAM.get_or_init(|| std::env::current_exe().and_then(std::fs::read).map_or(0, |bytes| sum(&bytes)))
}
/// The sum over the map as it was opened and over the data of the match that is open.
fn sum_of_the_match(map: &Path) -> std::io::Result<u32> {
    let sum = sum(&std::fs::read(map)?);
    let data = unsafe { hots_play::play::open::FILES };
    Ok(((sum >> 32) as u32 ^ sum as u32).rotate_left(7) ^ data)
}

pub struct Pump {
    hear: Receiver<In>,
    me: Sender<In>,
    engine: Sender<Command>,
    shared: Arc<Shared>,
    state: Known,
    context: egui::Context,
    invite: Invite,
    name: String,
    make: Option<Make>,
    pass: String,
    /// The map of one's own, until the server has it.
    land: Option<Arc<Vec<u8>>>,
    /// What was done in the sandbox before the room was opened, until the server has it.
    before: Option<Vec<(u32, Done)>>,
    client: Option<Client>,
    epoch: Option<u32>,
    log: Vec<Frame>,
    /// So many of them the engine has.
    given: usize,
    follows: bool,
    /// The number of the match that is followed, and of its round as the engine counts them.
    matches: u32,
    round: u32,
    apart: Option<Instant>,
}
impl Pump {
    /// `make`: with it a room is opened, without it one goes into the room the invitation names.
    pub fn start(engine: Sender<Command>, shared: Arc<Shared>, context: egui::Context, invite: Invite, name: String, make: Option<Make>) -> (Sender<In>, Known) {
        let (me, hear) = channel();
        let state = Known::default();
        let pump = Self { hear, me: me.clone(), engine, shared, state: state.clone(), context, invite, name, make, pass: String::new(), land: None, before: None, client: None, epoch: None, log: Vec::new(), given: 0, follows: false, matches: 0, round: 0, apart: None };
        std::thread::Builder::new().name("room's pump".into()).spawn(move || pump.run()).expect("a thread");
        (me, state)
    }
    fn run(mut self) {
        if self.make.is_none() {
            self.connect(Door::Join { code: self.invite.code.clone() });
        }
        while let Ok(what) = self.hear.recv() {
            let goes_on = match what {
                In::Leave => Err(String::new()),
                In::Ask(ask) => self.ask(ask),
                In::Happens(rule) => self.say(Say::Act(Done { slot: 0, action: Action::Happens { rule } })),
                In::Look(look) => self.say(Say::Look(look)),
                In::Follow(map) => self.follow(&map),
                In::Engine(number, told) if number == self.matches => self.of_the_engine(told),
                In::Engine(..) => Ok(()),
                In::Net(news) => self.of_the_net(news),
            };
            if let Err(why) = goes_on {
                look(&self.state).ended = Some(why);
                self.context.request_repaint();
                return;
            }
        }
    }
    fn connect(&mut self, door: Door) {
        let to = self.me.clone();
        let tell = Box::new(move |news| {
            let _ = to.send(In::Net(news));
        });
        self.client = Some(Client::connect(self.invite.clone(), program(), self.name.clone(), door, tell));
    }
    fn say(&self, what: Say) -> Result<(), String> {
        if let Some(client) = &self.client {
            client.say(what);
        }
        Ok(())
    }
    fn ask(&self, ask: Ask) -> Result<(), String> {
        self.say(Say::Ask(ask))
    }
    fn said(&self, text: impl Into<String>) -> Result<(), String> {
        look(&self.state).said = Some(text.into());
        self.context.request_repaint();
        Ok(())
    }

    fn follow(&mut self, map: &Path) -> Result<(), String> {
        let sum = sum_of_the_match(map).map_err(|why| format!("Файл карты не читается: {why}"))?;
        match (&self.make, look(&self.state).room.as_ref()) {
            (Some(_), _) => {}
            (None, Some(room)) if room.start.map_sum != sum => return Err("Карта или данные игры у вас другой версии, чем у тренера".into()),
            (None, _) => {}
        }
        if let Some(make) = self.make.take() {
            let start = Start { build: make.build, map: make.map, map_sum: sum, seed: make.seed, first: FIRST };
            self.before = Some(Vec::new());
            // the door is opened when the engine has told what lies behind it
            look(&self.state).room = Some(wire::Room { code: String::new(), mode: make.mode, start, epoch: 0, stage: wire::Stage::Paused, why: None, mark: None, choice: true, members: Vec::new() });
            self.pass = make.pass;
            if let Some(land) = &make.land {
                look(&self.state).land = Land::Is(land.clone());
            }
            self.land = make.land;
        }
        (self.follows, self.round) = (false, 0);
        look(&self.state).follows = false;
        self.matches += 1;
        let (to, number) = (self.me.clone(), self.matches);
        let _ = self.engine.send(Command::Follow(Some(Ear(Arc::new(move |told| {
            let _ = to.send(In::Engine(number, told));
        })))));
        Ok(())
    }
    fn of_the_engine(&mut self, told: Told) -> Result<(), String> {
        match told {
            Told::History { at, done } => {
                let loops = at.checked_sub(FIRST).ok_or("Матч ещё не начался")?;
                // what every sandbox begins with, everybody does by himself
                let done = done.iter().filter(|(_, c)| !matches!(c, Command::Recorded(false) | Command::RecordedOf { on: false, .. }));
                if self.client.is_none() {
                    let mut before = Vec::new();
                    for (at, what) in done {
                        let told = at.checked_sub(FIRST).zip(super::tell::of_before(what).filter(Done::is_of_before));
                        let Some(told) = told else { return Err(format!("Эту песочницу нельзя открыть для других: в ней было то, что им не передать ({})", super::tell::name_of(what))) };
                        before.push(told);
                    }
                    self.log = (0..loops).map(|at| Frame { at, done: Vec::new() }).collect();
                    for (at, done) in &before {
                        self.log.get_mut(*at as usize).ok_or("Матч ушёл вперёд")?.done.push(done.clone());
                    }
                    self.before = Some(before);
                    look(&self.state).frames = loops;
                    let room = look(&self.state).room.clone().ok_or("Комната не открыта")?;
                    let pass = std::mem::take(&mut self.pass);
                    self.connect(match &self.land {
                        Some(land) => Door::MakeOwn { mode: room.mode, start: room.start, pass, loops, land: land.len() as u32 },
                        None if self.before.iter().flatten().any(|(_, done)| done.action.is_of_own_maps()) => return Err("На этой карте стоят предметы из редактора: откройте комнату прямо из него".into()),
                        None => Door::Make { mode: room.mode, start: room.start, pass, loops },
                    });
                } else if let Some((at, what)) = done.last() {
                    crate::write_runtime_log(&format!("[ROOM] done here at {at} before the frames came: {}", super::tell::name_of(what)));
                    return Err("Матч здесь начался иначе, чем у тренера".into());
                }
                (self.given, self.follows) = (loops as usize, true);
                look(&self.state).follows = true;
                self.feed();
            }
            Told::Wish(what) => return self.wish(&what),
            Told::Stood { round, at, sum } => {
                if let (true, Some(epoch), Some(at)) = (round == self.round, self.epoch, at.checked_sub(FIRST)) {
                    let mut state = look(&self.state);
                    state.at = at;
                    state.sums.insert(at, sum);
                    while state.sums.len() > 400 {
                        state.sums.pop_first();
                    }
                    drop(state);
                    return self.ask(Ask::State { epoch, at, sum });
                }
            }
            Told::Lost(why) => {
                crate::write_runtime_log(&format!("[ROOM] the match is opened anew: {why}"));
                self.anew();
            }
        }
        Ok(())
    }
    /// The window opens the map again; the frames there are bring the match to where the others are.
    fn anew(&mut self) {
        (self.follows, self.given) = (false, 0);
        self.matches += 1;
        {
            let mut state = look(&self.state);
            (state.anew, state.follows) = (true, false);
        }
        self.context.request_repaint();
    }
    fn wish(&mut self, what: &Command) -> Result<(), String> {
        let seen = self.shared.talk.seen();
        let (me, coach) = { let state = look(&self.state); (state.slot(), state.is_coach()) };
        let done = match of_a_wish(what, |tag| seen.units.iter().find(|unit| unit.tag == tag).map(|unit| unit.player), (!coach).then_some(me)) {
            Turned::Done(done) => done,
            Turned::NotOurs => return self.said("Этими войсками в комнате командовать нельзя"),
            Turned::Unknown => return self.said("В комнате этого сделать нельзя"),
        };
        if !done.action.is_sound() {
            crate::write_runtime_log(&format!("[ROOM] not sent: {done:?}"));
            return self.said("В комнате этого сделать нельзя");
        }
        if wire::write(&done).len() <= wire::LONGEST_ACTION {
            self.say(Say::Act(done))
        } else if done.slot == 0 {
            self.ask(Ask::World(done.action))
        } else {
            self.said("Слишком много войск в одном приказе")
        }
    }
    fn feed(&mut self) {
        if !self.follows {
            return;
        }
        let state = look(&self.state);
        let (me, coach) = (state.slot(), state.is_coach());
        let mine = |done: &Done| match done.slot {
            0 => coach || done.action.chooses_for() == Some(me),
            slot => slot == me || coach && state.holder(slot).is_none(),
        };
        for frame in &self.log[self.given.min(self.log.len())..] {
            let done = frame.done.iter().filter_map(|done| Some(Act { by: done.slot, mine: mine(done), what: command_of(done)? })).collect();
            let _ = self.engine.send(Command::Frame { at: FIRST + frame.at, done });
        }
        self.given = self.log.len();
    }
    fn of_the_net(&mut self, news: News) -> Result<(), String> {
        const PART: usize = 200_000;
        match news {
            News::In(me) => {
                {
                    let mut state = look(&self.state);
                    (state.me, state.lost) = (me, false);
                }
                if let Some(before) = self.before.take().filter(|_| !self.log.is_empty()) {
                    let (mut part, mut bytes) = (Vec::new(), 0);
                    for done in before {
                        bytes += wire::write(&done).len();
                        part.push(done);
                        if bytes > PART {
                            self.ask(Ask::Before { done: std::mem::take(&mut part), last: false })?;
                            bytes = 0;
                        }
                    }
                    self.ask(Ask::Before { done: part, last: true })?;
                    if let Some(land) = self.land.take() {
                        let many = land.chunks(wire::LAND_PART).count();
                        for (k, part) in land.chunks(wire::LAND_PART).enumerate() {
                            self.ask(Ask::Land { part: part.to_vec(), last: k + 1 == many })?;
                        }
                    }
                }
            }
            News::Room(room) => {
                if self.epoch != Some(room.epoch) {
                    if self.epoch.is_some() {
                        // everything from the beginning: what lies before the mark is what the engine has already
                        let mark = room.mark.unwrap_or(0);
                        self.log.clear();
                        self.given = self.given.min(mark as usize);
                        if self.follows {
                            self.round += 1;
                            let _ = self.engine.send(Command::Back { to: FIRST + mark, round: self.round });
                        }
                        let mut state = look(&self.state);
                        (state.sums, state.happened) = Default::default();
                    }
                    self.epoch = Some(room.epoch);
                }
                let mut state = look(&self.state);
                // a match that has just begun to go again has not waited yet
                state.heard = Some(Instant::now());
                state.epoch = room.epoch;
                state.room = Some(room);
            }
            News::Frames { epoch, frames } if Some(epoch) == self.epoch => {
                for frame in frames {
                    if frame.at as usize == self.log.len() {
                        let rules = frame.done.iter().filter_map(|done| if let Action::Happens { rule } = done.action { Some((FIRST + frame.at, rule)) } else { None });
                        look(&self.state).happened.extend(rules);
                        self.log.push(frame);
                    }
                }
                {
                    let mut state = look(&self.state);
                    (state.frames, state.heard) = (self.log.len() as u32, Some(Instant::now()));
                }
                self.feed();
                return Ok(()); // the picture has its own turn
            }
            News::Frames { .. } => {}
            News::Look(of, seen) => {
                let mut state = look(&self.state);
                if state.member(of).is_some_and(|m| m.coach) {
                    state.coach = Some((seen, Instant::now()));
                }
            }
            News::Board(board) => look(&self.state).board = Some(board),
            // it comes again when the connection was lost
            News::LandComes(bytes) => {
                let mut state = look(&self.state);
                if !matches!(state.land, Land::Is(_)) {
                    state.land = Land::Comes(bytes);
                }
            }
            News::Land(land) => {
                let mut state = look(&self.state);
                if !matches!(state.land, Land::Is(_)) {
                    state.land = Land::Is(Arc::new(land));
                }
            }
            News::No(No::Apart) if !self.follows => {}
            News::No(No::Apart) => {
                // once more from the beginning; when that does not help, the two computers do not come to the same
                if self.apart.replace(Instant::now()).is_some_and(|last| last.elapsed() < Duration::from_secs(300)) {
                    return Err("Матч здесь расходится с матчем тренера".into());
                }
                self.anew();
            }
            // in the room it is not the server that decides
            News::No(No::NotAllowed) if self.epoch.is_some() => return self.said("Это решает тренер"),
            News::No(no) => return self.said(words(no)),
            News::Lost => look(&self.state).lost = true,
            News::Way(way) => look(&self.state).way = Some(way),
            News::Ended(why) => return Err(why),
        }
        self.context.request_repaint();
        Ok(())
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
