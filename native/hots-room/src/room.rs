//! A room without a network and without a clock of its own: what comes in, what the turn of a loop makes of it, what goes out.
use crate::wire::*;
use std::collections::BTreeMap;

const MEMBERS: usize = 20;
/// A frame does not grow over this many bytes: the rest waits for the next loop.
const FRAME: usize = 4096;
/// All of a round, in bytes. A longer one has to begin anew.
const ROUND: usize = 16 << 20;
/// A sandbox that is opened for others is not older than four hours.
pub const LOOPS_BEFORE: u32 = 4 * 3600 * LOOPS;
/// So many turns without the coach end the room.
const WITHOUT_COACH: u32 = 5 * 60 * LOOPS;
/// A player who is gone for so many turns, or so many loops behind, halts the match.
const GONE: u32 = 3 * LOOPS;
const BEHIND: u32 = 4 * LOOPS;
/// So near he has to come before it goes on.
const NEAR: u32 = LOOPS + 4;
/// Reports of a state are held against those of the last loops.
const REPORTS: usize = 64;

struct Person {
    id: MemberId,
    key: [u8; 16],
    name: String,
    coach: bool,
    slot: u8,
    here: bool,
    /// Turns since he was heard last while gone.
    gone: u32,
    at: u32,
    taken: u32,
    waiting: Vec<Done>,
    /// Actions he may still give, refilled with every turn.
    may: f32,
}
impl Person {
    fn rate(&self) -> (f32, f32) {
        if self.coach { (12.0, 400.0) } else { (2.5, 60.0) }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    All,
    One(MemberId),
    Others(MemberId),
}
/// Over the streams; frames and looks go by datagrams, the server packs them itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Out(pub To, pub Tell);

pub struct Room {
    code: String,
    mode: Mode,
    start: Start,
    engine: u64,
    epoch: u32,
    stage: Stage,
    why: Option<Why>,
    mark: Option<u32>,
    choice: bool,
    /// Loops the sandbox has behind it, until it is known what was done in them; and that.
    owed: Option<u32>,
    before: Before,
    /// The map of the coach's own: what there is of it, and how long it is; 0: it is one of the game's.
    land: Vec<u8>,
    land_is: u32,
    over: bool,
    people: Vec<Person>,
    next_id: MemberId,
    frames: Vec<Frame>,
    bytes: usize,
    sums: BTreeMap<u32, Vec<(MemberId, u64)>>,
    board: Board,
    pub out: Vec<Out>,
    changed: bool,
    empty: u32,
}
impl Room {
    pub fn new(code: String, mode: Mode, start: Start, engine: u64, loops: u32) -> Self {
        let owed = (loops > 0).then_some(loops);
        Self { code, mode, start, engine, epoch: 1, stage: Stage::Going, why: None, mark: None, choice: true, owed, before: Vec::new(), land: Vec::new(), land_is: 0, over: false, people: Vec::new(), next_id: 1, frames: Vec::new(), bytes: 0, sums: BTreeMap::new(), board: Board::new(), out: Vec::new(), changed: true, empty: 0 }
    }
    /// On a map of so many bytes that the coach sends next. It stands until he lets it go.
    pub fn on_own_land(mut self, bytes: u32) -> Self {
        self.land_is = bytes;
        (self.stage, self.why) = (Stage::Paused, Some(Why::Coach));
        self
    }
    fn has_its_land(&self) -> bool {
        self.land.len() == self.land_is as usize
    }
    fn send_land(&mut self, id: MemberId) {
        let parts: Vec<Vec<u8>> = self.land.chunks(LAND_PART).map(<[u8]>::to_vec).collect();
        let many = parts.len();
        for (k, part) in parts.into_iter().enumerate() {
            self.say(To::One(id), Tell::Land { part, last: k + 1 == many });
        }
    }
    pub fn told(&self) -> crate::wire::Room {
        let members = self.people.iter().map(|p| Member { id: p.id, name: p.name.clone(), coach: p.coach, slot: p.slot, here: p.here, at: p.at }).collect();
        crate::wire::Room { code: self.code.clone(), mode: self.mode, start: self.start.clone(), epoch: self.epoch, stage: self.stage, why: self.why.clone(), mark: self.mark, choice: self.choice, members }
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    /// All frames of the round, one for every loop from 0 on.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }
    pub fn taken(&self, id: MemberId) -> u32 {
        self.person(id).map_or(0, |p| p.taken)
    }
    /// It has ended: everybody has been told.
    pub fn is_over(&self) -> bool {
        self.over
    }
    /// Turns since the last member went.
    pub fn empty_for(&self) -> u32 {
        self.empty
    }
    pub fn set_code(&mut self, code: String) {
        self.code = code;
        self.changed = true;
    }
    fn person(&self, id: MemberId) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }
    fn person_mut(&mut self, id: MemberId) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| p.id == id)
    }
    fn say(&mut self, to: To, tell: Tell) {
        self.out.push(Out(to, tell));
    }
    pub fn is_coach(&self, id: MemberId) -> bool {
        self.person(id).is_some_and(|p| p.coach)
    }

    /// Somebody new. The first one leads the room.
    pub fn enter(&mut self, name: &str, engine: u64, key: [u8; 16]) -> Result<MemberId, No> {
        if engine != self.engine {
            return Err(No::OtherEngine);
        }
        if self.people.len() >= MEMBERS {
            // a place of somebody who only looked on and is gone
            let Some(k) = self.people.iter().position(|p| !p.here && !p.coach && p.slot == 0) else { return Err(No::Full) };
            self.people.remove(k);
        }
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or(No::Full)?;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(24).collect();
        let name = if name.is_empty() { format!("Игрок {id}") } else { name };
        let coach = self.people.is_empty();
        self.people.push(Person { id, key, name, coach, slot: 0, here: true, gone: 0, at: 0, taken: 0, waiting: Vec::new(), may: 20.0 });
        self.greet(id, 0);
        Ok(id)
    }
    pub fn back(&mut self, key: [u8; 16], engine: u64, epoch: u32, from: u32) -> Result<MemberId, No> {
        if engine != self.engine {
            return Err(No::OtherEngine);
        }
        let person = self.people.iter_mut().find(|p| same(&p.key, &key)).ok_or(No::NoSuchRoom)?;
        (person.here, person.gone, person.taken) = (true, 0, 0);
        person.waiting.clear();
        let id = person.id;
        self.greet(id, if epoch == self.epoch { from } else { 0 });
        Ok(id)
    }
    /// The room as it is, and the whole round up to now: he goes through it as fast as he can.
    fn greet(&mut self, id: MemberId, from: u32) {
        self.changed = true;
        let key = self.person(id).map(|p| p.key).unwrap_or_default();
        self.say(To::One(id), Tell::Welcome { you: id, key });
        if self.land_is != 0 && !self.is_coach(id) {
            self.say(To::One(id), Tell::LandComes(self.land_is));
            if self.has_its_land() {
                self.send_land(id);
            }
        }
        self.say(To::One(id), Tell::Room(self.told()));
        self.send_frames(id, from);
        if !self.board.is_empty() {
            self.say(To::One(id), Tell::Board(self.board.clone()));
        }
    }
    fn send_frames(&mut self, id: MemberId, from: u32) {
        const SOME: usize = 4096;
        const LONG: usize = LONGEST_MESSAGE / 4;
        let (mut some, mut bytes) = (Vec::new(), 0);
        let mut parts = Vec::new();
        for frame in self.frames.get(from as usize..).unwrap_or_default() {
            let more = size(frame);
            if some.len() == SOME || !some.is_empty() && bytes + more > LONG {
                parts.push(std::mem::take(&mut some));
                bytes = 0;
            }
            bytes += more;
            some.push(frame.clone());
        }
        parts.push(some);
        for frames in parts.into_iter().filter(|p| !p.is_empty()) {
            self.say(To::One(id), Tell::Frames { epoch: self.epoch, frames });
        }
    }
    pub fn gone(&mut self, id: MemberId) {
        if let Some(p) = self.person_mut(id) {
            p.here = false;
            p.waiting.clear();
            let slot = p.slot;
            self.let_go(slot);
            self.changed = true;
        }
    }
    /// The button a player held is up.
    fn let_go(&mut self, slot: u8) {
        if slot != 0 {
            if let Some(k) = self.people.iter().position(|p| p.coach) {
                self.people[k].waiting.push(Done { slot, action: Action::Held { at: None } });
            }
        }
    }

    pub fn ask(&mut self, id: MemberId, ask: Ask) {
        let Some(me) = self.person(id) else { return };
        let coach = me.coach;
        let refused = match ask {
            Ask::Hello { .. } => Some(No::NotAllowed),
            Ask::Slot { member, slot } => self.give(id, member, slot).err(),
            Ask::State { epoch, at, sum } => {
                if epoch == self.epoch && at as usize <= self.frames.len() {
                    self.state(id, at, sum);
                }
                None
            }
            Ask::Missing { epoch, from } => {
                if epoch == self.epoch {
                    // no more than a few at once: the rest is asked for again
                    let to = (from as usize + 256).min(self.frames.len());
                    if let Some(frames) = self.frames.get(from as usize..to).filter(|f| !f.is_empty()).map(<[Frame]>::to_vec) {
                        self.say(To::One(id), Tell::Frames { epoch, frames });
                    }
                }
                None
            }
            Ask::Leave => {
                self.gone(id);
                if coach {
                    self.end();
                } else {
                    self.people.retain(|p| p.id != id);
                }
                None
            }
            _ if !coach => Some(No::NotAllowed),
            Ask::Before { done, last } => self.fill(done, last).err(),
            Ask::Land { .. } if self.has_its_land() => Some(No::NotAllowed),
            Ask::Land { part, last } => {
                self.land.extend(part);
                if self.land.len() > self.land_is as usize || last && !self.has_its_land() {
                    self.end();
                    Some(No::TooMuch)
                } else {
                    if last {
                        for id in self.people.iter().filter(|p| p.here && !p.coach).map(|p| p.id).collect::<Vec<_>>() {
                            self.send_land(id);
                        }
                    }
                    None
                }
            }
            Ask::World(action) => {
                if !action.is_of_a_player() && action.is_sound() {
                    self.person_mut(id).into_iter().for_each(|p| p.waiting.push(Done { slot: 0, action: action.clone() }));
                    None
                } else {
                    Some(No::NotAllowed)
                }
            }
            Ask::Choice(on) => {
                self.choice = on;
                self.changed = true;
                None
            }
            Ask::Mode(mode) => {
                self.mode = mode;
                self.changed = true;
                None
            }
            Ask::Pause(on) => {
                (self.stage, self.why) = if on { (Stage::Paused, Some(Why::Coach)) } else { (Stage::Going, None) };
                if on {
                    for slot in self.people.iter().map(|p| p.slot).collect::<Vec<_>>() {
                        self.let_go(slot);
                    }
                }
                self.changed = true;
                None
            }
            Ask::Mark => {
                self.mark = Some(self.frames.len() as u32);
                self.changed = true;
                None
            }
            Ask::Reset => {
                self.reset();
                None
            }
            Ask::Kick(member) => {
                if member == id {
                    Some(No::NotAllowed)
                } else {
                    self.say(To::One(member), Tell::No(No::Closed));
                    self.gone(member);
                    self.people.retain(|p| p.id != member);
                    None
                }
            }
            Ask::Board(board) if board.len() > BOARD => Some(No::TooMuch),
            Ask::Board(board) => {
                self.board = board.clone();
                self.say(To::Others(id), Tell::Board(board));
                None
            }
            Ask::NewCode => None, // the server's
        };
        if let Some(no) = refused {
            self.say(To::One(id), Tell::No(no));
        }
    }
    fn end(&mut self) {
        self.over = true;
        self.say(To::All, Tell::No(No::Over));
    }
    /// What was done before the room was opened becomes its first frames. The coach has them himself, whoever has come meanwhile gets them.
    fn fill(&mut self, done: Before, last: bool) -> Result<(), No> {
        let loops = self.owed.ok_or(No::NotAllowed)?;
        let sound = |(at, d): &(u32, Done)| *at < loops && d.is_of_before();
        if !done.iter().all(sound) || self.before.len() + done.len() > 1 << 20 {
            self.end();
            return Err(No::TooMuch);
        }
        self.before.extend(done);
        if !last {
            return Ok(());
        }
        self.owed = None;
        if self.land_is != 0 {
            (self.mark, self.changed) = (Some(loops), true);
        }
        self.frames = (0..loops).map(|at| Frame { at, done: Vec::new() }).collect();
        for (at, done) in std::mem::take(&mut self.before) {
            self.frames[at as usize].done.push(done);
        }
        self.bytes = self.frames.iter().map(size).sum();
        for p in &mut self.people {
            p.at = if p.coach { loops } else { 0 };
        }
        for id in self.people.iter().filter(|p| p.here && !p.coach).map(|p| p.id).collect::<Vec<_>>() {
            self.send_frames(id, 0);
        }
        if self.bytes >= ROUND {
            self.end();
            return Err(No::TooMuch);
        }
        Ok(())
    }
    fn give(&mut self, who: MemberId, member: MemberId, slot: u8) -> Result<(), No> {
        let coach = self.is_coach(who);
        if slot > SLOTS || !coach && (member != who || slot != 0 && self.mode == Mode::Show) {
            return Err(No::NotAllowed);
        }
        let old = self.person(member).ok_or(No::NotAllowed)?.slot;
        if old == slot {
            return Ok(());
        }
        let side = |slot: u8| (slot - 1) / 5;
        let taken = |p: &Person| p.id != member && p.slot != 0 && (p.slot == slot || self.mode == Mode::Duel && side(p.slot) == side(slot));
        if slot != 0 {
            let holds: Vec<MemberId> = self.people.iter().filter(|p| taken(p)).map(|p| p.id).collect();
            if !holds.is_empty() && !coach {
                return Err(No::SlotTaken);
            }
            // the coach takes it from who has it
            for id in holds {
                let p = self.person_mut(id).ok_or(No::NotAllowed)?;
                p.waiting.clear();
                let slot = std::mem::take(&mut p.slot);
                self.let_go(slot);
            }
        }
        self.let_go(old);
        self.let_go(slot);
        let p = self.person_mut(member).ok_or(No::NotAllowed)?;
        // what the old owner has under way does not reach the new one's hero
        p.waiting.retain(|d| d.slot != old || matches!(d.action, Action::Held { at: None }));
        p.slot = slot;
        self.changed = true;
        Ok(())
    }
    /// The exercise from its mark; without one the match from its beginning.
    fn reset(&mut self) {
        let mark = self.mark.unwrap_or(0) as usize;
        self.frames.truncate(mark);
        self.bytes = self.frames.iter().map(size).sum();
        self.epoch += 1;
        self.sums.clear();
        for p in &mut self.people {
            // everybody goes back to the mark by himself, and tells of his match only from there on; who had not come so far still has to
            (p.at, p.taken) = (p.at.min(mark as u32), 0);
            p.waiting.clear();
        }
        (self.stage, self.why) = (Stage::Going, None);
        self.changed = true;
        self.say(To::All, Tell::Room(self.told()));
        for id in self.people.iter().filter(|p| p.here).map(|p| p.id).collect::<Vec<_>>() {
            self.send_frames(id, 0);
        }
    }
    fn state(&mut self, id: MemberId, at: u32, sum: u64) {
        let Some(p) = self.person_mut(id) else { return };
        p.at = p.at.max(at);
        let votes = p.coach || p.slot != 0;
        let all = self.sums.entry(at).or_default();
        if all.iter().any(|(who, _)| *who == id) {
            return;
        }
        all.push((id, sum));
        let voters: Vec<u64> = all.iter().filter(|(who, _)| self.people.iter().any(|p| p.id == *who && (p.coach || p.slot != 0))).map(|s| s.1).collect();
        if votes && voters.iter().any(|other| *other != sum) {
            (self.stage, self.why) = (Stage::Paused, Some(Why::Apart(at)));
            self.changed = true;
        } else if !votes && voters.first().is_some_and(|other| *other != sum) {
            self.say(To::One(id), Tell::No(No::Apart));
        }
        while self.sums.len() > REPORTS {
            self.sums.pop_first();
        }
    }

    /// Actions of a member. What is out of turn or too much is left: he sends it again until it is said to be taken.
    pub fn actions(&mut self, id: MemberId, epoch: u32, first: u32, actions: Vec<Done>) {
        if epoch != self.epoch {
            return;
        }
        let (paused, choice) = (self.stage == Stage::Paused, self.choice);
        let owners: Vec<(MemberId, u8)> = self.people.iter().map(|p| (p.id, p.slot)).collect();
        let Some(p) = self.person_mut(id) else { return };
        let mut refused = false;
        for (k, done) in actions.into_iter().enumerate() {
            let number = first.saturating_add(k as u32);
            if number < p.taken {
                continue;
            }
            if number > p.taken || p.may < 1.0 {
                break;
            }
            p.taken += 1;
            p.may -= 1.0;
            let his = done.slot != 0 && done.slot == p.slot;
            let free = p.coach && (1..=SLOTS).contains(&done.slot) && !owners.iter().any(|o| o.0 != id && o.1 == done.slot);
            let own_hero = done.action.is_his_own(p.slot, choice);
            let allowed = if done.action.is_of_a_player() { his || free } else { done.slot == 0 && (p.coach || own_hero) };
            if !allowed || !done.action.is_sound() || size_of_action(&done) > LONGEST_ACTION {
                refused = true;
                continue;
            }
            // while the match stands only the world is changed
            if paused && !done.action.is_for_a_pause() {
                continue;
            }
            p.waiting.push(done);
        }
        if refused {
            self.say(To::One(id), Tell::No(No::NotAllowed));
        }
    }

    /// The turn of a loop, 16 times a second. True: a frame was closed.
    pub fn turn(&mut self) -> bool {
        self.empty = if self.people.iter().any(|p| p.here) { 0 } else { self.empty + 1 };
        let reached = self.frames.len() as u32;
        for p in &mut self.people {
            let (each, most) = p.rate();
            p.may = (p.may + each).min(most);
            p.gone = if p.here { 0 } else { p.gone + 1 };
        }
        if self.people.iter().any(|p| p.coach && p.gone > WITHOUT_COACH) && !self.over {
            self.end();
        }
        if self.bytes >= ROUND && self.why != Some(Why::Long) {
            (self.stage, self.why) = (Stage::Paused, Some(Why::Long));
            self.changed = true;
        }
        self.wait_for(reached);
        let edits = self.people.iter().any(|p| p.waiting.iter().any(|d| d.action.is_for_a_pause()));
        // a change made while the match stands lets one loop go by, so that everybody sees it
        let goes = self.stage == Stage::Going || edits && self.why == Some(Why::Coach);
        let goes = goes && self.owed.is_none() && self.has_its_land() && !self.over && self.empty == 0 && self.bytes < ROUND;
        if goes {
            self.close(reached);
        }
        if std::mem::take(&mut self.changed) {
            self.say(To::All, Tell::Room(self.told()));
        }
        goes
    }
    fn wait_for(&mut self, reached: u32) {
        let plays = |p: &&Person| p.slot != 0 || p.coach;
        match &self.why {
            None => {
                if let Some(p) = self.people.iter().filter(plays).find(|p| p.gone >= GONE || p.here && p.at + BEHIND < reached) {
                    (self.stage, self.why) = (Stage::Paused, Some(Why::Waiting(p.name.clone())));
                    self.changed = true;
                }
            }
            Some(Why::Waiting(_)) => {
                let late = self.people.iter().filter(plays).find(|p| !p.here || p.at + NEAR < reached).map(|p| p.name.clone());
                match late {
                    None => {
                        (self.stage, self.why) = (Stage::Going, None);
                        self.changed = true;
                    }
                    Some(name) if self.why != Some(Why::Waiting(name.clone())) => {
                        self.why = Some(Why::Waiting(name));
                        self.changed = true;
                    }
                    Some(_) => {}
                }
            }
            Some(_) => {}
        }
    }
    fn close(&mut self, at: u32) {
        // the world first, then by the places, each one's in the order he gave them
        let mut all: Vec<(u8, MemberId, usize)> = Vec::new();
        for p in &self.people {
            all.extend(p.waiting.iter().enumerate().map(|(k, d)| (d.slot, p.id, k)));
        }
        all.sort_unstable();
        let mut frame = Frame { at, done: Vec::new() };
        let mut left: BTreeMap<MemberId, usize> = BTreeMap::new();
        let mut bytes = 0;
        for (_, id, k) in all {
            let Some(done) = self.person(id).and_then(|p| p.waiting.get(k)) else { continue };
            // when one of his does not go in any more, his later ones wait too
            let size = size_of_action(done);
            if left.contains_key(&id) || bytes > 0 && bytes + size > FRAME {
                left.entry(id).or_insert(k);
                continue;
            }
            bytes += size;
            frame.done.push(done.clone());
        }
        let closed: Vec<Done> = frame.done.clone();
        for p in &mut self.people {
            if !left.contains_key(&p.id) {
                p.waiting.clear();
            } else {
                let mut gone = closed.clone();
                p.waiting.retain(|d| match gone.iter().position(|g| g == d) {
                    Some(k) => {
                        gone.remove(k);
                        false
                    }
                    None => true,
                });
            }
        }
        self.bytes += size(&frame);
        self.frames.push(frame);
    }
}
fn size_of_action(done: &Done) -> usize {
    write(done).len()
}
fn size(frame: &Frame) -> usize {
    write(frame).len()
}
/// Takes as long wherever they differ.
fn same(a: &[u8; 16], b: &[u8; 16]) -> bool {
    a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// The newest frames that fit, one after the other; none: the newest alone is too long and goes by the stream.
pub fn pack(epoch: u32, taken: u32, frames: &[Frame], budget: usize) -> Option<Vec<u8>> {
    const HEAD: usize = 16;
    let (mut from, mut bytes) = (frames.len(), HEAD);
    while from > 0 && frames.len() - from < 8 {
        let more = size(&frames[from - 1]);
        if bytes + more > budget {
            break;
        }
        bytes += more;
        from -= 1;
    }
    (from < frames.len()).then(|| write(&Down::Frames { epoch, taken, frames: frames[from..].to_vec() }))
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
