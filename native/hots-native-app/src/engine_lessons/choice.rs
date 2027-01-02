//! A decision of the match to be made again. The match stops at a moment that decided something for a hero, the choices there are come from how
//! it stands just then, and the engine plays every one of them to its end. One chooses, sees it played, and then what each of
//! them would have led to. Among the choices is what was done in the match, without a word about it before one has chosen.
//!
//! What is true here and what is not. The hero does what was chosen to the end; where a button was chosen he then goes on as in the match. The
//! other nine do one of two things (`by_ai`). As in the match: then what was done is the match itself to the last bit, and the others differ
//! from it by the hero alone; but nobody answers to what he does otherwise. By the game's AI: they answer, but it is no longer those people's
//! fight; every choice, also what was done, is played several times then, each time with other random numbers.
use super::course::{self, back_to, in_turn, Line};
use super::data::{self, Data};
use super::guards::{self, Guard};
use super::runs::{self, Done, Run, Whose};
use super::{enter, now, Sought, LOOPS};
use crate::engine_ui;
use crate::engine_view::Engine;
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command, Event, Target};
use hots_play::play::surface::look::{Answer, Ask};
use replay_analytics::holo::Holo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

const SECOND: u32 = LOOPS as u32;
/// What was done in the match is told by its first seconds.
const OWN: u32 = 3 * SECOND;
/// In so long the button of an ability is pressed.
const PRESSED: u32 = SECOND;
const AGAIN: u32 = SECOND / 2;
/// So long it is played.
const LONG: u32 = 8 * SECOND;
/// With the game's AI so often, and by its best (HeroAIElite).
const TIMES: u32 = 3;
const BEST: u8 = 13;
/// One place of a way in so many loops.
pub const STEP: u32 = 4;
/// Who is nearer than this is part of it (as holo.rs, NEAR).
const NEAR: f32 = 20.0;
/// As good as the best: a quarter of a hero's life is within what the others would have done otherwise.
const EVEN: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Death,
    Dive,
    Heroic,
    Opening,
    /// One asks for it oneself.
    Here,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub at: u32,
    pub player: u8,
    pub why: Why,
    pub place: [f32; 2],
    /// When what it is about happened in the match.
    pub then: u32,
}
/// How a choice is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Sign {
    Go([f32; 2]),
    With(u32),
    Hit(u32),
    Own,
    Way(Vec<[f32; 2]>),
}
#[derive(Clone, Debug)]
pub struct Choice {
    pub label: String,
    pub icon: &'static str,
    pub sign: Sign,
    /// It is what was done in the match.
    pub was: bool,
    first: Vec<Command>,
    /// Counted from the moment on.
    timed: Vec<Line>,
}
impl Choice {
    fn key(&self) -> String {
        format!("{:?}{:?}", self.first, self.timed)
    }
}
/// What became of a choice, over all the times it was played.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// How much more of those who were near the own side has kept than the other one: a hero is one, and one more for his whole life. So a
    /// death costs a hero and the life he had.
    pub worth: f32,
    pub least: f32,
    pub most: f32,
    /// In how many of the times the hero died, and the part of life left to him.
    pub died: u32,
    pub times: u32,
    pub left: f32,
    /// Heroes lost by the own side and by the other one, and the hero's own damage.
    pub lost: [f32; 2],
    pub damage: f32,
    /// The first time, which is the one that is shown: the hero's way, and whether it ended there.
    pub way: Vec<[f32; 2]>,
    pub fell: bool,
}
/// How it stands. Of two the own side is the first.
#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub near: [Vec<u8>; 2],
    pub dead: [usize; 2],
    /// The lives of those near, in whole heroes.
    pub life: [f32; 2],
    pub level: [i32; 2],
    /// Whose heroic ability could be used now.
    pub heroics: [Vec<u8>; 2],
    /// The own healer: who, how far, how far his healing reaches.
    pub healer: Option<(u8, f32, Option<f32>)>,
    pub tower: Option<f32>,
    /// Enemies whose weapon reaches the hero where he stands.
    pub threats: Vec<u8>,
    /// What of the hero's own could protect him now.
    pub guards: Vec<String>,
}
#[derive(Clone, Debug)]
struct Own {
    slot: String,
    name: String,
    guards: Vec<&'static str>,
}
/// What the engine tells of the buttons.
#[derive(Default)]
pub struct Told {
    /// Player, level, whether his heroic ability is ready.
    all: Vec<(u8, i32, bool)>,
    /// The hero's own buttons that are ready.
    own: Vec<Own>,
}
#[derive(Default)]
pub enum Phase {
    #[default]
    Off,
    /// The match is on its way to the moment.
    Goes(Sought),
    Asks(Receiver<Told>),
    /// The choices are there. `since`: from when on, by surface::now(); the engine counts as soon as a picture shows them.
    Open { since: u64 },
    Counts,
    Counted,
    Plays,
    Shown,
}
#[derive(Default)]
pub struct Choices {
    pub phase: Phase,
    pub moment: Option<Moment>,
    pub stand: Stand,
    pub all: Vec<Choice>,
    pub outcomes: Vec<Outcome>,
    pub answer: Option<usize>,
    /// The one that is played or was the last.
    pub shown: usize,
    refused: Vec<usize>,
    /// The one the pointer is over.
    pub hovered: Option<usize>,
    /// Good answers and all answers.
    pub score: [u32; 2],
    answered: Vec<(u32, u8)>,
    /// The moments of the match, and of which analysis they are.
    found: Option<(usize, Arc<Vec<Moment>>)>,
    /// The others are led by the game's AI and not by the recording.
    pub by_ai: bool,
    camera: Option<[f32; 2]>,
    /// The match is still on its way back from the end of what was counted or shown.
    away: bool,
}
impl Engine {
    /// A decision is open: the digits are its answers.
    pub fn is_choosing(&self) -> bool {
        self.lessons.choice.is_on()
    }
}
impl Choices {
    pub fn is_on(&self) -> bool {
        !matches!(self.phase, Phase::Off)
    }
    /// What the engine draws now would tell the answer.
    pub fn holds_the_picture(&self) -> bool {
        matches!(self.phase, Phase::Counts) || self.away && matches!(self.phase, Phase::Counted | Phase::Plays)
    }
    /// The match is not there yet, or it is not known yet how it stands.
    pub fn is_on_its_way(&self) -> bool {
        matches!(self.phase, Phase::Goes(_) | Phase::Asks(_))
    }
    /// The best worth there is.
    pub fn best(&self) -> f32 {
        self.outcomes.iter().enumerate().filter(|(k, _)| !self.refused.contains(k)).map(|(_, one)| one.worth).fold(f32::MIN, f32::max)
    }
    pub fn is_good(&self, k: usize) -> bool {
        self.outcomes.get(k).is_some_and(|one| one.worth >= self.best() - EVEN)
    }
    /// Whatever one does here comes to the same.
    pub fn is_all_the_same(&self) -> bool {
        self.ranked().iter().all(|k| self.is_good(*k))
    }
    pub fn is_refused(&self, k: usize) -> bool {
        self.refused.contains(&k)
    }
    /// The best first.
    pub fn ranked(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.outcomes.len()).filter(|k| !self.is_refused(*k)).collect();
        all.sort_by(|a, b| self.outcomes[*b].worth.total_cmp(&self.outcomes[*a].worth));
        all
    }
    /// Those of the match, of these players alone (a bit each; 0: of all).
    pub fn moments(&mut self, holo: &Arc<crate::ar::fight::Known>, players: u16) -> Vec<Moment> {
        let of = Arc::as_ptr(holo) as usize;
        if self.found.as_ref().is_none_or(|found| found.0 != of) {
            self.found = Some((of, Arc::new(moments(&holo.holo))));
        }
        self.found.iter().flat_map(|found| found.1.iter()).filter(|moment| players == 0 || players >> moment.player & 1 == 1).copied().collect()
    }
    pub fn report(&self) -> serde_json::Value {
        let phase = match self.phase { Phase::Off => "off", Phase::Goes(_) => "goes", Phase::Asks(_) => "asks", Phase::Open { .. } => "open", Phase::Counts => "counts", Phase::Counted => "counted", Phase::Plays => "plays", Phase::Shown => "shown" };
        serde_json::json!({
            "phase": phase, "moment": self.moment.map(|moment| format!("{moment:?}")), "stand": format!("{:?}", self.stand), "answer": self.answer, "shown": self.shown, "score": self.score, "refused": self.refused,
            "choices": self.all.iter().map(|one| format!("{}{} {:?}", one.label, if one.was { " (was)" } else { "" }, one.sign)).collect::<Vec<_>>(),
            "outcomes": self.outcomes.iter().map(|one| format!("worth {:.2} ({:.2}..{:.2}) died {}/{} left {:.2} lost {:?} damage {:.0} fell {} way {}", one.worth, one.least, one.most, one.died, one.times, one.left, one.lost, one.damage, one.fell, one.way.len())).collect::<Vec<_>>(),
        })
    }
}

fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn middle(all: &[[f32; 2]]) -> Option<[f32; 2]> {
    let n = all.len() as f32;
    (n > 0.0).then(|| [all.iter().map(|at| at[0]).sum::<f32>() / n, all.iter().map(|at| at[1]).sum::<f32>() / n])
}
fn is_blue(player: u8) -> bool {
    player <= 5
}

/// The moments of a match that were a decision for one of the ten.
pub fn moments(holo: &Holo) -> Vec<Moment> {
    let every = holo.every.max(1);
    let sample = |at: u32| (at.saturating_sub(holo.first) / every) as usize;
    let life = |player: u8, k: usize| holo.lives.get(usize::from(player) - 1).and_then(|lives| lives.get(k)).copied().unwrap_or(0);
    let place = |player: u8, at: u32| holo.ways.get(usize::from(player) - 1).and_then(|way| way.get(sample(at))).filter(|at| at[0] >= 0).map(|at| at.map(|v| f32::from(v) / 10.0));
    let mut all: Vec<Moment> = Vec::new();
    let mut add = |at: u32, player: u8, why: Why, then: u32| {
        // whoever is dead decides nothing
        if let Some(place) = place(player, at).filter(|_| life(player, sample(at)) > 0) {
            all.push(Moment { at, player, why, place, then });
        }
    };
    for bout in &holo.bouts {
        for fall in &bout.falls {
            // from the last time on that he had as much life as ever in the eight seconds before: after that it only went down
            let (from, to) = (sample(fall.at.saturating_sub(8 * SECOND).max(holo.first)), sample(fall.at.saturating_sub(3 * SECOND).max(holo.first)));
            let most = (from..=to).map(|k| life(fall.whom, k)).max().unwrap_or(0);
            if let Some(k) = (from..=to).rev().find(|k| life(fall.whom, *k) == most && most > 0) {
                add(holo.first + k as u32 * every, fall.whom, Why::Death, fall.at);
            }
        }
        if !bout.large {
            continue;
        }
        for dive in bout.dives.iter().filter(|dive| dive.killed) {
            add(dive.at.saturating_sub(SECOND), dive.whom, Why::Dive, dive.at);
        }
        for player in &bout.kept {
            add(bout.judged.saturating_sub(SECOND).max(bout.from), *player, Why::Heroic, bout.judged);
        }
        if let Some((by, _)) = bout.opened {
            add(bout.from.saturating_sub(SECOND), by, Why::Opening, bout.from);
        }
    }
    // one of several within the same seconds: the one with the most at stake
    all.sort_by_key(|moment| (moment.why, moment.at));
    let mut kept: Vec<Moment> = Vec::new();
    for moment in all {
        if kept.iter().all(|other| other.player != moment.player || other.at.abs_diff(moment.at) >= 8 * SECOND) {
            kept.push(moment);
        }
    }
    kept.sort_by_key(|moment| (moment.at, moment.player));
    kept
}

pub fn begin(engine: &mut Engine, moment: Moment) -> Result<(), String> {
    if !engine.lessons.match_.recording {
        return Err("Решения разбираются по записи матча".to_owned());
    }
    if crate::engine_room::is_in(engine) {
        return Err("В комнате время общее: решения разбираются в своём окне".to_owned());
    }
    if engine.lessons.runs.is_some() && !engine.lessons.choice.holds_the_picture() {
        return Err("Движок ещё считает другое".to_owned());
    }
    leave(engine);
    super::only(engine, None);
    let choice = &mut engine.lessons.choice;
    choice.hovered = None;
    (choice.phase, choice.moment, choice.answer, choice.camera) = (Phase::Goes(Sought::default()), Some(moment), None, None);
    choice.all.clear();
    choice.outcomes.clear();
    choice.refused.clear();
    Ok(())
}
/// The match goes back to the recording and stands at the moment.
pub fn leave(engine: &mut Engine) {
    let phase = std::mem::take(&mut engine.lessons.choice.phase);
    match phase {
        Phase::Counts => runs::stop(engine),
        Phase::Plays | Phase::Shown => enter::back(engine),
        _ => {}
    }
}
/// Who leads the other nine. An open decision begins anew with them.
pub fn others(engine: &mut Engine, by_ai: bool) -> Result<(), String> {
    let was = std::mem::replace(&mut engine.lessons.choice.by_ai, by_ai);
    match engine.lessons.choice.moment.filter(|_| was != by_ai && engine.lessons.choice.is_on()) {
        Some(moment) => begin(engine, moment),
        None => Ok(()),
    }
}
/// One plays it oneself from the same moment on.
pub fn play_it(engine: &mut Engine) {
    let Some(moment) = engine.lessons.choice.moment else { return };
    leave(engine);
    engine.lessons.enter.by_ai = [engine.lessons.choice.by_ai; 11];
    match enter::enter(engine, moment.player, Some(moment.at)) {
        // not to the hero: he still stands where the last choice ended
        Ok(()) => (engine.focus, engine.look_at) = (None, Some(moment.place)),
        Err(why) => engine.refused = Some((why, std::time::Instant::now())),
    }
}
pub fn choose(engine: &mut Engine, k: usize) {
    let choice = &mut engine.lessons.choice;
    if k >= choice.all.len() || choice.is_refused(k) {
        return;
    }
    match choice.phase {
        Phase::Open { .. } | Phase::Counts if choice.answer.is_none() => choice.answer = Some(k),
        Phase::Counted | Phase::Shown => {
            if choice.answer.is_none() {
                choice.answer = Some(k);
                count_answer(choice);
            }
            show(engine, k);
        }
        _ => {}
    }
}
/// The first answer to a moment counts, if there was something to decide.
fn count_answer(choice: &mut Choices) {
    let (Some(moment), Some(answer)) = (choice.moment, choice.answer) else { return };
    if !choice.answered.contains(&(moment.at, moment.player)) && !choice.is_all_the_same() {
        choice.answered.push((moment.at, moment.player));
        choice.score[0] += u32::from(choice.is_good(answer));
        choice.score[1] += 1;
    }
}
/// The same as the engine has counted the first time, to be seen.
fn show(engine: &mut Engine, k: usize) {
    let (Some(moment), Some(choice)) = (engine.lessons.choice.moment, engine.lessons.choice.all.get(k).cloned()) else { return };
    back_to(engine, moment.at);
    engine.lessons.enter.inside = Some(enter::Inside { at: moment.at, player: moment.player });
    for command in begins(&choice, moment.player, engine.lessons.choice.by_ai.then_some(1)) {
        in_turn(engine, command);
    }
    for (at, command) in choice.timed {
        course::at(engine, moment.at + at, command);
    }
    in_turn(engine, Command::Play);
    let choice = &mut engine.lessons.choice;
    (choice.shown, choice.phase, choice.camera, choice.away) = (k, Phase::Plays, Some(moment.place), true);
}

pub fn event(engine: &mut Engine, event: &Event) {
    match event {
        // an ability that could not be pressed: this choice is none
        Event::Refused { .. } if engine.lessons.choice.holds_the_picture() => {
            let (Some(runs), choice) = (&engine.lessons.runs, &mut engine.lessons.choice) else { return };
            let k = runs.done.len() % choice.all.len().max(1);
            if !choice.refused.contains(&k) {
                choice.refused.push(k);
            }
        }
        // by the engine's word and not by the picture, which is held until then
        Event::Seeking { to, percent: 100 } if engine.lessons.runs.is_none() && engine.lessons.choice.moment.is_some_and(|moment| moment.at == *to) => engine.lessons.choice.away = false,
        Event::Error { .. } => engine.lessons.choice.phase = Phase::Off,
        _ => {}
    }
}
pub fn go_on(engine: &mut Engine) {
    let Some(moment) = engine.lessons.choice.moment else { return };
    let phase = std::mem::take(&mut engine.lessons.choice.phase);
    let next = match phase {
        Phase::Goes(mut sought) => match super::show_moment(engine, moment.at, Some(moment.place), None, &mut sought) {
            false => Phase::Goes(sought),
            true => match ask(engine, moment) {
                Some(told) => Phase::Asks(told),
                None => {
                    engine.refused = Some(("Героя здесь нет на поле".to_owned(), std::time::Instant::now()));
                    Phase::Off
                }
            },
        },
        Phase::Asks(from) => match from.try_recv() {
            Ok(told) => {
                look(engine, moment, &told);
                Phase::Open { since: hots_play::play::surface::now() }
            }
            Err(TryRecvError::Empty) => Phase::Asks(from),
            Err(TryRecvError::Disconnected) => Phase::Off,
        },
        // whoever lets the match go on has thought better of it
        Phase::Open { .. } | Phase::Counted if engine.playing => Phase::Off,
        Phase::Open { since } => {
            if let Some(known) = kept(engine, moment) {
                (engine.lessons.choice.outcomes, engine.lessons.choice.away) = (known, false);
                Phase::Counted
            } else if now(engine) == Some(moment.at) && engine.picture_made() > since + 200_000_000 {
                match count(engine, moment) {
                    Ok(()) => Phase::Counts,
                    Err(why) => {
                        engine.refused = Some((why, std::time::Instant::now()));
                        Phase::Off
                    }
                }
            } else {
                Phase::Open { since }
            }
        }
        Phase::Counts if engine.lessons.runs.is_none() => Phase::Off, // it was stopped
        Phase::Plays => match now(engine) {
            Some(at) if at >= moment.at + LONG => {
                engine.send_now(Command::Pause);
                engine.look_at = Some(moment.place); // where all the ways begin
                Phase::Shown
            }
            _ => Phase::Plays,
        },
        phase => phase,
    };
    engine.lessons.choice.phase = next;
    // chosen before all was counted, and now it is
    if matches!(engine.lessons.choice.phase, Phase::Counted) {
        if let Some(k) = engine.lessons.choice.answer {
            if engine.lessons.choice.is_refused(k) {
                engine.lessons.choice.answer = None;
                engine.refused = Some(("Эту кнопку сейчас не нажать: выберите другое".to_owned(), std::time::Instant::now()));
            } else if now(engine).is_some() {
                count_answer(&mut engine.lessons.choice);
                show(engine, k);
            }
        }
    }
}

/// The buttons of those near, by the game's own word.
fn ask(engine: &Engine, moment: Moment) -> Option<Receiver<Told>> {
    let seen = engine.seen();
    let of = |player: u8| {
        let tag = engine_ui::hero_of_player(engine, player)?;
        let unit = seen.units.iter().find(|unit| unit.tag == tag && unit.alive && unit.in_play)?;
        Some((player, tag, seen.kinds.get(&unit.kind)?.clone()))
    };
    of(moment.player)?;
    let heroes: Vec<(u8, u32, String)> = (1..=10u8).filter_map(of).collect();
    Some(engine_ui::in_the_background(engine, move |shared| {
        let data = Data { shared };
        let mut told = Told::default();
        for (player, unit, kind) in heroes {
            let mine = player == moment.player;
            let is_own = |slot: &str| slot == "Heroic" || mine && (slot.starts_with("Ability") || slot.starts_with("Active") || slot == "Trait");
            let mut buttons = data::card(&data, &kind)?;
            buttons.retain(|button| is_own(&button.slot));
            let guards: Vec<Vec<Guard>> = if mine { buttons.iter().map(|button| guards::of(&data, &button.ability)).collect::<Option<_>>()? } else { Vec::new() };
            let talents = guards.iter().flatten().flat_map(|guard| guard.needs.clone()).collect();
            let ask = Ask::State { unit, player, buttons: buttons.iter().map(|button| (button.ability.clone(), button.index)).collect(), talents };
            let Some(Answer::State(state)) = data::all(shared, vec![ask])?.pop() else { return None };
            let ready: Vec<bool> = state.buttons.iter().map(|one| one.shown && one.enabled && one.paid && (one.cooldown <= 0.0 || one.charges.is_some_and(|(left, _)| left > 0))).collect();
            let is_ready = |k: usize| ready.get(k).copied().unwrap_or(false);
            told.all.push((player, state.level, buttons.iter().enumerate().any(|(k, button)| button.slot == "Heroic" && is_ready(k))));
            for (k, button) in buttons.iter().enumerate().filter(|(k, _)| mine && is_ready(*k)) {
                // a passive one shows a button too, and does nothing when it is pressed
                if !guards::does_something(&data, &button.ability)? {
                    continue;
                }
                let mut what: Vec<&'static str> = guards[k].iter().filter(|guard| guard.needs.iter().all(|talent| state.talents.contains(talent))).map(|guard| guard.what).collect();
                what.dedup();
                told.own.push(Own { slot: button.slot.clone(), name: engine_ui::text(shared, Ask::Text(format!("Button/Name/{}", button.face)))?, guards: what });
            }
        }
        Some(told)
    }))
}
struct One {
    player: u8,
    tag: u32,
    at: [f32; 2],
    life: f32,
    points: f32,
}
/// How it stands, and what one can do.
fn look(engine: &mut Engine, moment: Moment, told: &Told) {
    let seen = engine.seen();
    let known = engine.ar.fight.known.clone();
    let heroes: Vec<One> = (1..=10u8).filter_map(|player| {
        let tag = engine_ui::hero_of_player(engine, player)?;
        let unit = seen.units.iter().find(|unit| unit.tag == tag && unit.alive && unit.in_play)?;
        Some(One { player, tag, at: unit.at, life: unit.life / unit.life_max.max(1.0), points: unit.life })
    }).collect();
    let Some(me) = heroes.iter().find(|one| one.player == moment.player) else { return };
    let holo = known.as_ref().map(|known| &known.holo);
    let person = |player: u8| holo.and_then(|holo| holo.people.iter().find(|one| one.place == player));
    let name = |player: u8| person(player).map_or_else(|| engine.lessons.match_.names[usize::from(player)].clone(), |one| one.hero.clone());
    let role = |player: u8| person(player).map(|one| one.role.clone()).unwrap_or_default();
    let is_mine = |player: u8| is_blue(player) == is_blue(moment.player);
    let side = |mine: bool| heroes.iter().filter(move |one| is_mine(one.player) == mine && far(one.at, me.at) <= NEAR);
    let mut stand = Stand::default();
    for (k, mine) in [(0, true), (1, false)] {
        stand.near[k] = side(mine).map(|one| one.player).collect();
        stand.life[k] = side(mine).map(|one| one.life).sum();
        stand.dead[k] = 5 - heroes.iter().filter(|one| is_mine(one.player) == mine).count().min(5);
        stand.level[k] = told.all.iter().filter(|one| is_mine(one.0) == mine).map(|one| one.1).max().unwrap_or(0);
        stand.heroics[k] = told.all.iter().filter(|one| one.2 && stand.near[k].contains(&one.0)).map(|one| one.0).collect();
    }
    // one who only helps from afar is nobody to go to
    let heals = |player: u8| role(player) == "Healer" || person(player).is_some_and(|one| one.heals.is_some());
    let healer = heroes.iter().filter(|one| is_mine(one.player) && one.player != me.player && heals(one.player)).min_by(|a, b| far(a.at, me.at).total_cmp(&far(b.at, me.at)));
    let body = |player: u8| person(player).map_or(0.0, |one| one.body);
    stand.healer = healer.map(|one| (one.player, far(one.at, me.at), person(one.player).and_then(|other| other.heals).map(|reach| reach + body(one.player) + body(me.player))));
    let own_team = if is_blue(me.player) { 1 } else { 2 };
    let tower = holo.into_iter().flat_map(|holo| &holo.towers).filter(|tower| tower.team == own_team && tower.reach > 0.0 && (tower.came..tower.gone).contains(&moment.at)).map(|tower| (far(tower.at, me.at), tower.at)).min_by(|a, b| a.0.total_cmp(&b.0));
    stand.tower = tower.map(|one| one.0);
    stand.threats = side(false).filter(|one| person(one.player).is_some_and(|other| other.weapon > 0.0 && far(one.at, me.at) <= other.body + other.weapon + body(me.player))).map(|one| one.player).collect();
    stand.guards = told.own.iter().filter(|one| !one.guards.is_empty()).map(|one| format!("{} ({})", one.name, one.guards.join(", "))).collect();

    // ---- what one can do
    let foes: Vec<&One> = side(false).collect();
    let foe_middle = middle(&foes.iter().map(|one| one.at).collect::<Vec<_>>());
    // the right click: on an enemy it goes after him (the command `attack` leaves the hero standing when he is out of reach)
    let order = |ability: &str, target: Target| Command::Order { units: vec![me.tag], ability: ability.to_owned(), index: 0, target, queued: false };
    // `long`: from then on he does again what he did in the match
    let make = |label: String, icon: &'static str, sign: Sign, orders: Vec<Command>, later: Vec<(u32, Command)>, long: Option<u32>| {
        let first = std::iter::once(Command::RecordedOf { player: me.player, on: false }).chain(orders).collect();
        let back = long.map(|at| (at, Command::RecordedOf { player: me.player, on: true }));
        Choice { label, icon, sign, was: false, first, timed: later.into_iter().chain(back).map(|(at, command)| (at, line(&command))).collect() }
    };
    // a hero in the middle of a leap or a stroke does not hear the click: one clicks again, as everybody does
    let again = |from: u32, to: u32, order: &Command| -> Vec<(u32, Command)> { (from..to).step_by(AGAIN as usize).skip(1).map(|at| (at, order.clone())).collect() };
    let plain = |label: String, icon: &'static str, sign: Sign, order: Command| {
        let more = again(0, LONG, &order);
        make(label, icon, sign, vec![order], more, None)
    };

    let weakest = foes.iter().filter(|one| far(one.at, me.at) <= 14.0).min_by(|a, b| a.points.total_cmp(&b.points));
    let hit = weakest.map(|one| plain(format!("Бить: {} ({:.0} % здоровья)", name(one.player), 100.0 * one.life), icons::SWORD, Sign::Hit(one.tag), order("", Target::Unit(one.tag))));
    let to_healer = healer.filter(|one| (3.0..=35.0).contains(&far(one.at, me.at))).map(|one| plain(format!("Отойти к хилеру: {}", name(one.player)), icons::FIRST_AID, Sign::With(one.tag), order("", Target::Unit(one.tag))));
    let to_tower = tower.filter(|one| (5.0..=45.0).contains(&one.0)).map(|one| plain("Отступить под свою постройку".to_owned(), icons::CASTLE_TURRET, Sign::Go(one.1), order("", Target::Point(one.1))));
    let away = foe_middle.filter(|foe| far(*foe, me.at) > 0.1).map(|foe| {
        let long = far(foe, me.at);
        let to = [me.at[0] + (me.at[0] - foe[0]) / long * 12.0, me.at[1] + (me.at[1] - foe[1]) / long * 12.0];
        plain("Разорвать дистанцию".to_owned(), icons::ARROW_U_DOWN_LEFT, Sign::Go(to), order("", Target::Point(to)))
    });
    let press = |one: &Own, at: Vec<u32>, icon: &'static str, sign: Sign| make(format!("Нажать: {}", one.name), icon, sign, vec![Command::Press { player: me.player, slot: one.slot.clone(), at }], Vec::new(), Some(PRESSED));
    // a leap goes to where one is safe, the rest is for the hero himself
    let safe = healer.map(|one| one.tag).or_else(|| side(true).filter(|one| one.player != me.player).max_by(|a, b| foe_middle.map_or(0.0, |foe| far(a.at, foe)).total_cmp(&foe_middle.map_or(0.0, |foe| far(b.at, foe)))).map(|one| one.tag));
    let guard = told.own.iter().filter(|one| !one.guards.is_empty() && one.slot != "Heroic").min_by_key(|one| one.guards == [guards::MOVE]).and_then(|one| {
        let leaps = one.guards == [guards::MOVE];
        let at = if leaps { safe? } else { me.tag };
        Some(press(one, vec![at], icons::SHIELD, if leaps { Sign::With(at) } else { Sign::Own }))
    });
    let heroic = told.own.iter().find(|one| one.slot == "Heroic").map(|one| {
        let at = weakest.map(|foe| foe.tag);
        press(one, at.into_iter().chain([me.tag]).collect(), icons::STAR, at.map_or(Sign::Own, Sign::Hit))
    });
    let flank = foe_middle.filter(|_| matches!(role(me.player).as_str(), "Tank" | "Bruiser" | "MeleeAssassin")).and_then(|foe| {
        let target = foes.iter().find(|one| role(one.player) == "Healer").or_else(|| foes.iter().find(|one| role(one.player) == "RangedAssassin"))?;
        let long = far(foe, me.at).max(0.1);
        let aside = [-(foe[1] - me.at[1]) / long, (foe[0] - me.at[0]) / long];
        // on the side where the target already stands
        let which = if (target.at[0] - foe[0]) * aside[0] + (target.at[1] - foe[1]) * aside[1] >= 0.0 { 8.0 } else { -8.0 };
        let round = [foe[0] + aside[0] * which, foe[1] + aside[1] * which];
        let (goes, strikes) = (order("", Target::Point(round)), order("", Target::Unit(target.tag)));
        let mut later = again(0, 2 * SECOND, &goes);
        later.push((2 * SECOND, strikes.clone()));
        later.extend(again(2 * SECOND, LONG, &strikes));
        Some(make(format!("Зайти сбоку: {}", name(target.player)), icons::ARROW_BEND_UP_RIGHT, Sign::Way(vec![me.at, round, target.at]), vec![goes], later, None))
    });
    let mut all: Vec<Choice> = match moment.why {
        Why::Opening => vec![hit, flank, heroic, to_healer.or(away)],
        Why::Heroic => vec![heroic, hit, guard, to_healer.or(to_tower).or(away)],
        Why::Death | Why::Dive | Why::Here => {
            // two ways back that are the same way are one
            let same = match (healer, tower) {
                (Some(healer), Some((_, tower))) => far(healer.at, tower) < 6.0,
                _ => false,
            };
            let back = if same { None } else { to_tower };
            let away = if to_healer.is_none() && back.is_none() { away } else { None };
            vec![guard, to_healer, back, away, hit, heroic]
        }
    }.into_iter().flatten().take(4).collect();
    // what was done, told as the others are
    let (was, way) = holo.map_or_else(|| ("Играть, как в матче".to_owned(), Vec::new()), |holo| {
        let every = holo.every.max(1);
        let k = (moment.at.saturating_sub(holo.first) / every) as usize;
        let way: Vec<[f32; 2]> = holo.ways[usize::from(me.player) - 1].iter().skip(k).take((OWN / every) as usize + 1).take_while(|at| at[0] >= 0).map(|at| at.map(|v| f32::from(v) / 10.0)).collect();
        let unit = person(me.player).map(|one| one.unit.clone()).unwrap_or_default();
        let mut pressed: Vec<String> = Vec::new();
        for cast in holo.casts.iter().filter(|cast| cast.player == me.player && (moment.at..moment.at + OWN).contains(&cast.at)) {
            let name = engine.ar.fight.name_of(&unit, &cast.ability).unwrap_or_else(|| crate::ar::fight::letter(&cast.slot).to_owned());
            if !pressed.contains(&name) && pressed.len() < 3 {
                pressed.push(name);
            }
        }
        let nearer = foe_middle.zip(way.last()).map_or(0.0, |(foe, end)| far(me.at, foe) - far(*end, foe));
        let goes = if nearer > 2.0 { "Идти вперёд" } else if nearer < -2.0 { "Отходить" } else { "Держать место" };
        (if pressed.is_empty() { goes.to_owned() } else { format!("{goes}, нажать: {}", pressed.join(", ")) }, way)
    });
    let sign = if way.len() > 1 { Sign::Way(way) } else { Sign::Own };
    // the match itself; without a word the engine would do again what was done here the last time through
    all.push(Choice { label: was, icon: icons::PERSON_SIMPLE_RUN, sign, was: true, first: vec![Command::Recorded(true)], timed: Vec::new() });
    // it must not always stand in the same place
    let turn = (moment.at as usize / 8 + usize::from(moment.player)) % all.len();
    all.rotate_left(turn);
    let choice = &mut engine.lessons.choice;
    (choice.stand, choice.all) = (stand, all);
}

/// What is told at the beginning of a choice. `seed`: the others are led by the game's AI, with these random numbers; whoever leads the hero is
/// said after that, because what was done begins with the whole recording.
fn begins(choice: &Choice, me: u8, seed: Option<u32>) -> Vec<Command> {
    let others = (1..=10u8).filter(|player| *player != me && seed.is_some());
    let ai = others.flat_map(|player| [Command::RecordedOf { player, on: false }, Command::Ai { player, on: true, difficulty: BEST }]);
    choice.first.iter().cloned().chain(seed.map(Command::Seed)).chain(ai).collect()
}
fn count(engine: &mut Engine, moment: Moment) -> Result<(), String> {
    let choice = &engine.lessons.choice;
    let seeds: Vec<Option<u32>> = if choice.by_ai { (1..=TIMES).map(Some).collect() } else { vec![None] };
    let runs = seeds.into_iter().flat_map(|seed| choice.all.iter().enumerate().map(move |(k, one)| Run {
        label: k.to_string(),
        first: begins(one, moment.player, seed),
        timed: one.timed.iter().map(|(at, command)| (moment.at + at, command.clone())).collect(),
    })).collect();
    runs::start(engine, Whose::Choice, moment.at, moment.at + LONG, runs, Vec::new())
}
/// All of them are through.
pub fn done(engine: &mut Engine, done: &[Done]) {
    let choice = &mut engine.lessons.choice;
    let Some(moment) = choice.moment else { return };
    let n = choice.all.len();
    choice.outcomes = (0..n).map(|k| {
        let times: Vec<&Done> = done.iter().skip(k).step_by(n).collect();
        let count = times.len().max(1) as f32;
        let left = |one: &Done, side: usize| choice.stand.near[side].iter().filter_map(|player| one.totals.get(player)).filter(|total| total.left > 0.0).map(|total| 1.0 + total.left).sum::<f32>();
        let had = |side: usize| choice.stand.near[side].len() as f32 + choice.stand.life[side];
        let lost = |one: &Done, side: usize| choice.stand.near[side].iter().filter_map(|player| one.totals.get(player)).filter(|total| total.deaths > 0).count() as f32;
        // how much each side has less than before, the other one's less the own
        let worths: Vec<f32> = times.iter().map(|one| (left(one, 0) - had(0)) - (left(one, 1) - had(1))).collect();
        let mine = |one: &&Done| one.totals.get(&moment.player).copied().unwrap_or_default();
        let mean = |of: &dyn Fn(&&Done) -> f32| times.iter().map(of).sum::<f32>() / count;
        Outcome {
            worth: worths.iter().sum::<f32>() / count,
            least: worths.iter().copied().fold(f32::MAX, f32::min),
            most: worths.iter().copied().fold(f32::MIN, f32::max),
            died: times.iter().filter(|one| mine(one).deaths > 0).count() as u32,
            times: times.len() as u32,
            left: mean(&|one| mine(one).left),
            lost: [mean(&|one| lost(one, 0)), mean(&|one| lost(one, 1))],
            damage: mean(&|one| one.scores.get(&moment.player).map_or(0.0, |score| score.damage)),
            way: times.first().and_then(|one| one.ways.get(&moment.player)).cloned().unwrap_or_default(),
            fell: times.first().is_some_and(|one| mine(one).deaths > 0),
        }
    }).collect();
    (choice.phase, choice.away) = (Phase::Counted, true);
    keep(engine, moment);
}

/// What has been counted stays for the next time, beside the match's analysis: by the orders, so another set of choices is counted anew.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    of: BTreeMap<String, (Vec<u32>, Vec<usize>, Vec<Outcome>)>,
}
fn file(engine: &Engine) -> PathBuf {
    let name = engine.lessons.match_.replay.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    crate::analysis::run::holo_of(&name).with_file_name(format!("{name}.choices.json"))
}
fn read(engine: &Engine) -> Kept {
    std::fs::read(file(engine)).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}
fn key(moment: Moment, by_ai: bool) -> String {
    // "ai" alone: counted before 27.12.2026, when they all went home
    format!("{} {}{}", moment.at, moment.player, if by_ai { " ai 2" } else { "" })
}
/// A number for the orders of each choice (FNV-1a).
fn sums(all: &[Choice]) -> Vec<u32> {
    all.iter().map(|one| format!("{LONG} 4 {}", one.key()).bytes().fold(0x811c9dc5u32, |n, b| (n ^ u32::from(b)).wrapping_mul(0x01000193))).collect()
}
fn keep(engine: &Engine, moment: Moment) {
    let choice = &engine.lessons.choice;
    let mut kept = read(engine);
    kept.of.insert(key(moment, choice.by_ai), (sums(&choice.all), choice.refused.clone(), choice.outcomes.clone()));
    let file = file(engine);
    let _ = std::fs::create_dir_all(file.with_file_name(""));
    if let Ok(text) = serde_json::to_vec(&kept) {
        let _ = std::fs::write(file, text);
    }
}
fn kept(engine: &mut Engine, moment: Moment) -> Option<Vec<Outcome>> {
    let (of, refused, outcomes) = read(engine).of.remove(&key(moment, engine.lessons.choice.by_ai))?;
    if of != sums(&engine.lessons.choice.all) || outcomes.len() != of.len() {
        return None;
    }
    engine.lessons.choice.refused = refused;
    Some(outcomes)
}

/// How far the engine is: times through, and all of them.
pub fn progress(engine: &Engine) -> Option<(usize, usize)> {
    engine.lessons.runs.as_ref().filter(|runs| runs.whose == Whose::Choice).map(|runs| (runs.done.len(), runs.all))
}
/// How much of what is played has gone by, 0 to 1.
pub fn gone(engine: &Engine) -> f32 {
    let (Some(moment), Some(at)) = (engine.lessons.choice.moment, engine.position()) else { return 0.0 };
    ((at as f32 - moment.at as f32) / LONG as f32).clamp(0.0, 1.0)
}
/// Where the camera is to look while a choice is played: with the hero, until one moves it oneself.
pub fn camera(engine: &mut Engine, hero: Option<[f32; 2]>, part: f32, is_moved: bool) -> Option<[f32; 2]> {
    let choice = &mut engine.lessons.choice;
    if is_moved || !matches!(choice.phase, Phase::Plays) {
        choice.camera = None;
    }
    let (at, to) = choice.camera.zip(hero)?;
    let at = [at[0] + (to[0] - at[0]) * part, at[1] + (to[1] - at[1]) * part];
    choice.camera = Some(at);
    Some(at)
}
/// The moment where the match stands, for this player.
pub fn here(engine: &Engine, player: u8) -> Result<Moment, String> {
    let at = now(engine).ok_or("Матч ещё перематывается")?;
    let tag = engine_ui::hero_of_player(engine, player).ok_or("Героя нет на поле")?;
    let place = engine.seen().units.iter().find(|unit| unit.tag == tag && unit.alive && unit.in_play).map(|unit| unit.at).ok_or("Этого героя сейчас нет в бою")?;
    Ok(Moment { at, player, why: Why::Here, place, then: at })
}

/// choice go <number> [<player>] | here <player> | take <number> | leave | others ai|recording
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    let number = |word: &str| word.parse::<usize>().map_err(|_| "a number".to_owned());
    match words {
        ["go", n, players @ ..] => {
            let players = players.iter().filter_map(|player| player.parse::<u16>().ok()).fold(0u16, |all, player| all | 1 << player);
            let known = engine.ar.fight.known.clone().ok_or("no analysis")?;
            let moment = *engine.lessons.choice.moments(&known, players).get(number(n)?.wrapping_sub(1)).ok_or("no such moment")?;
            begin(engine, moment)
        }
        ["here", player] => {
            let moment = here(engine, number(player)? as u8)?;
            begin(engine, moment)
        }
        ["take", n] => {
            choose(engine, number(n)?.wrapping_sub(1));
            Ok(())
        }
        ["leave"] => {
            leave(engine);
            Ok(())
        }
        ["others", how @ ("ai" | "recording")] => others(engine, *how == "ai"),
        _ => Err("choice go N | here PLAYER | take N | leave | others ai|recording".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replay_analytics::holo::{Bout, Fall};
    fn match_of(lives: Vec<u8>) -> Holo {
        let ways = vec![vec![[100, 100]; lives.len()]; 10];
        Holo { every: 8, first: 0, lives: vec![lives; 10], ways, ..Default::default() }
    }
    #[test]
    fn it_begins_where_life_began_to_go() {
        // 20 samples of half a second: full until the 10th, dead at the 18th
        let lives: Vec<u8> = (0..20).map(|k| match k { 0..=10 => 100, 18.. => 0, k => 100 - 12 * (k - 10) as u8 }).collect();
        let mut holo = match_of(lives);
        holo.bouts.push(Bout { falls: vec![Fall { at: 18 * 8, whom: 2, ..Default::default() }], ..Default::default() });
        let all = moments(&holo);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].at, all[0].player, all[0].why), (80, 2, Why::Death));
    }
    #[test]
    fn of_several_at_once_the_gravest_stays() {
        let mut holo = match_of(vec![100; 60]);
        holo.bouts.push(Bout { from: 200, judged: 220, large: true, falls: vec![Fall { at: 240, whom: 3, ..Default::default() }], kept: vec![3, 4], opened: Some((3, 8)), ..Default::default() });
        let all = moments(&holo);
        assert_eq!(all.iter().filter(|one| one.player == 3).map(|one| one.why).collect::<Vec<_>>(), [Why::Death]);
        assert_eq!(all.iter().filter(|one| one.player == 4).map(|one| one.why).collect::<Vec<_>>(), [Why::Heroic]);
    }
    #[test]
    fn a_dead_hero_decides_nothing() {
        let mut holo = match_of(vec![0; 60]);
        holo.bouts.push(Bout { from: 200, judged: 220, large: true, kept: vec![4], opened: Some((3, 8)), ..Default::default() });
        assert!(moments(&holo).is_empty());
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
