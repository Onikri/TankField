//! A scenario as it is played (scenario.rs says what one is): the map is opened, the units are placed, all stand still until the user begins;
//! then the goals are watched and the steps come at their time or their key. "Again" is a way back in the match itself, to the loop it began at.
use super::builder;
use super::chance;
use super::plan::{Act, End, Going, Sight};
use super::course::{back_to, go_to, in_turn, look};
use super::trainings::Training;
use super::wombo::{self, Wombo};
use super::scenario::{self, needs_time, Does, Drawn, Goal, How, Leader, Mission, Scenario, Step, When};
use super::{data::UNITS, now, LOOPS};
use crate::egui::{self, Align2, Rect, RichText, Vec2};
use crate::engine_keys::{self, Whose};
use crate::engine_ui;
use crate::engine_view::{field_of, Engine, Stage};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{story, Project, Shot, What};
use hots_play::play::live::{Command, Event, Target};
use hots_play::play::tactics::{HUNTERS, PREY};
use hots_play::play::surface::camera::View;
use hots_play::play::surface::look::{Answer, Ask};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Play,
    /// From the builder and back to it.
    Try,
    /// Only placed: the builder goes on with it.
    Edit,
}
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    /// The gates are still shut: until they open the match's script puts the heroes back to where they begin.
    Gates,
    /// The heroes come; the loop since when all stand.
    Placing(Option<u32>),
    /// On the way to the loop it begins at.
    Settling,
    Ready,
    Going,
    Over { won: bool, loops: u32, why: String },
}
struct Attempt {
    task: Scenario,
    /// As it is written, without a level and before the draw (chance.rs).
    plain: Scenario,
    /// It goes on as soon as all stand: "Again" of one that is drawn anew.
    at_once: bool,
    file: Option<PathBuf>,
    purpose: Purpose,
    project: Option<Project>,
    phase: Phase,
    /// The loop it begins at.
    from: u32,
    since: Instant,
    /// What the engine has placed for it, and how often the heroes had to be put back to their places.
    placed: Vec<u32>,
    moved: u8,
    /// All as it was when the mission was set off that goes on: the loop, and what had happened till then.
    checkpoint: Option<(u32, Run)>,
    /// The kinds the steps send somewhere, and what the data has said of each (`MIND`).
    minds: HashMap<String, Vec<String>>,
    run: Run,
}
/// What has happened since it began.
#[derive(Clone, Default)]
struct Run {
    abilities: u32,
    /// Of the scenario itself, and of the mission that goes on.
    whole: Part,
    part: Part,
    /// The mission that goes on or is waited for, and how far it is.
    mission: usize,
    stage: Progress,
    /// The loop looked at last.
    last: u32,
    /// Units the steps have asked for: where each is to go as soon as it stands.
    coming: VecDeque<(String, Option<[f32; 2]>)>,
    made_at: u32,
    /// Troops of the lanes on their way: where to, and since when.
    goes: BTreeMap<u32, ([f32; 2], u32)>,
    led: u32,
    says: Option<(String, u32)>,
    /// The camera has gone to the user's hero, where he stands now that all is put back.
    looked: bool,
    /// Where he was seen last.
    stood: Option<[f32; 2]>,
    /// How far he has been carried faster than anybody runs, until now.
    flown: f32,
    /// The scene of the mission that was set off.
    scene: Vec<Shot>,
    /// The mission just done, and until when that is told.
    praise: Option<(String, u32)>,
    /// How far the plan has come, and the tasks of it that are done, by their titles.
    going: Going,
    tasks_done: Vec<String>,
    hits: Hits,
    pace: Pace,
    /// The kinds whose units go now.
    away: Vec<String>,
    /// Deeds for heroes who are not there yet: he who has died comes anew only in the loops after. Until when each is waited for.
    late: Vec<(Does, u32)>,
    /// Who has come anew, and until when he is kept off his mount.
    afoot: Vec<(u8, u32)>,
    /// The kind of every hero as he is placed. In another one at the next round (a spirit, a pilot without her machine) he comes anew, and the unit he
    /// was does not count any more.
    usual: [Option<u32>; 11],
    left: [u32; 11],
    /// The last things the habits have done, for the report.
    habits: VecDeque<String>,
    /// How far the combo of several heroes is in this round, and whether the model plays the pupil's part.
    played: wombo::Played,
    model: bool,
    /// Of this try: what comes by chance, and how many times something did.
    dice: u32,
    rolls: u32,
}
/// What the pupil's weapon has done since its first shot, in loops (`Event::Weapon`), and the damage of its blows. Who stands and shoots lets it wait
/// for none; each loop it waits is damage that is not done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
struct Pace {
    reloads: u32,
    waits: u32,
    /// Of those that it waited: the enemy was within its range.
    near: u32,
    dealt: f32,
}
impl Pace {
    fn sees(&mut self, reloads: bool, near: bool) {
        if reloads {
            self.reloads += 1;
        } else if self.reloads > 0 {
            self.waits += 1;
            self.near += u32::from(near);
        }
    }
    /// In percent of what it could have done.
    fn share(&self) -> f32 {
        self.waits as f32 * 100.0 / (self.waits + self.reloads).max(1) as f32
    }
    fn lost(&self) -> f32 {
        self.dealt * self.waits as f32 / self.reloads.max(1) as f32
    }
    fn words(&self, most: u32) -> String {
        format!("потеряно урона {:.0} из {:.0} ({:.0} %, можно {most} %)", self.lost(), self.dealt + self.lost(), self.share())
    }
    /// Where it was lost.
    fn why(&self) -> String {
        let seconds = |loops: u32| format!("{:.1}", loops as f32 / LOOPS).replace('.', ",");
        format!("Оружие было готово, а выстрела не было {} с: враг в радиусе атаки {} с, дальше него {} с", seconds(self.waits), seconds(self.near), seconds(self.waits - self.near))
    }
}
/// Which of the pupil's abilities has hit whom: one ability hits one hero once, however often what it leaves hurts him.
#[derive(Clone, Default)]
struct Hits {
    /// The last ones: at which loop, and the players it has hit.
    presses: VecDeque<(u32, u16)>,
    /// When this effect has last hurt this player.
    effects: HashMap<(usize, String), u32>,
}
impl Hits {
    /// So many loops after its press an ability can still hit.
    const LONG: u32 = 56;
    fn pressed(&mut self, at: u32) {
        self.presses.push_back((at, 0));
        while self.presses.len() > 12 {
            self.presses.pop_front();
        }
    }
    fn hurts(&mut self, whom: usize, effect: &str, at: u32) -> bool {
        let before = self.effects.insert((whom, effect.to_owned()), at);
        let bit = 1u16 << whom;
        let press = self.presses.iter_mut().rev().find(|(since, hit)| *since <= at + 2 && at <= since + Self::LONG && hit & bit == 0);
        match press {
            // the same effect goes on, unless there has been another press since
            Some((since, hit)) if before.is_none_or(|last| *since + 2 >= last || at > last + Self::LONG) => {
                *hit |= bit;
                true
            }
            _ => false,
        }
    }
}
/// The goals and the steps of one part of it: what has come of them since the part began.
#[derive(Clone, Default)]
pub struct Part {
    from: u32,
    /// By goal: it is reached, and how many loops one has stood in its zone.
    reached: Vec<bool>,
    held: Vec<u32>,
    /// By step: it has come (a key's comes again); one was in its zone.
    done: Vec<bool>,
    /// By player: his hero is alive, was so once, and has died since.
    alive: [bool; 11],
    lived: [bool; 11],
    died: [bool; 11],
    /// How often, by player.
    fell: [u32; 11],
    /// Of a player's habit: the abilities that have hit and those that have not; and how often the pupil's have hit him.
    struck: [u32; 11],
    missed: [u32; 11],
    landed: [u32; 11],
    /// The pupil's part of a combo: done so often, or spoilt.
    combos: u32,
    spoilt: bool,
    /// Life, by player: what the pupil has taken from his hero and given back to him, and what the pupil has lost by him.
    dealt: [f32; 11],
    healed: [f32; 11],
    taken: [f32; 11],
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Progress {
    /// What sets the mission off has not happened yet.
    #[default]
    Waits,
    /// The match rests, the camera shows what is to be done.
    Shown(Instant),
    /// ... and it is counted down.
    Counted(Instant),
    Goes,
}
impl Part {
    fn new(goals: &[Goal], steps: &[Step], from: u32) -> Self {
        Self { from, reached: vec![false; goals.len()], held: vec![0; goals.len()], done: vec![false; steps.len()], ..Self::default() }
    }
    fn see(&mut self, is_there: impl Fn(usize) -> bool) {
        for player in 1..=10 {
            let is = is_there(player);
            self.lived[player] |= is;
            if self.alive[player] && !is {
                (self.died[player], self.fell[player]) = (true, self.fell[player] + 1);
            }
            self.alive[player] = is;
        }
    }
    /// Of one player, 0: of all.
    fn of(all: &[u32; 11], player: u8) -> u32 {
        if player == 0 { all.iter().sum() } else { all[usize::from(player).min(10)] }
    }
    fn report(&self) -> serde_json::Value {
        serde_json::json!({ "dealt": self.dealt, "healed": self.healed, "taken": self.taken, "combos": self.combos, "spoilt": self.spoilt })
    }
    fn sum(all: &[f32; 11], player: u8) -> f32 {
        if player == 0 { all.iter().sum() } else { all[usize::from(player).min(10)] }
    }
    /// More is lost than may be.
    fn is_hurt(&self, goals: &[Goal]) -> bool {
        goals.iter().any(|goal| matches!(goal, Goal::Spare { player, amount } if Self::sum(&self.taken, *player) > *amount))
    }
    /// Why it was not done.
    fn why(&self, goals: &[Goal]) -> &'static str {
        if self.is_hurt(goals) {
            "получено слишком много урона"
        } else if self.spoilt && goals.iter().any(|goal| matches!(goal, Goal::Combo { .. })) {
            "комбинация сорвалась"
        } else {
            "время вышло"
        }
    }
    /// How many heroes the side against this player has lost.
    fn slain(&self, you: u8) -> u32 {
        others(you).map(|player| self.fell[player]).sum()
    }
}
fn others(you: u8) -> std::ops::RangeInclusive<usize> {
    if you <= 5 { 6..=10 } else { 1..=5 }
}
/// Who is made a troop of the lanes (`enlist` of play/tactics.rs): of one of the two attributes, with a mind of its own. That mind leads it
/// along the lane whatever it is ordered.
const MIND: [&str; 3] = ["AIThinkTree", "Attributes[Minion]", "Attributes[Merc]"];
/// They are led so often, in loops (`Command::Lead`).
const LED: u32 = 8;
/// A dash is shorter than that.
const CARRIED: f32 = 15.0;
/// Cells a second: nobody runs so fast, the medivac flies with 28.
const FLIES: f32 = 12.0;
fn has_a_mind(said: &[String]) -> bool {
    matches!(said, [mind, of_the_lanes @ ..] if !mind.is_empty() && of_the_lanes.iter().any(|is| is == "1"))
}
impl Run {
    fn new(task: &Scenario) -> Self {
        // every try has its own chances
        let seed = a_seed();
        Self { whole: Part::new(&task.goals, &task.steps, 0), going: Going::new(seed), dice: seed, ..Self::default() }
    }
    fn every_part(&mut self) -> impl Iterator<Item = &mut Part> {
        [&mut self.whole, &mut self.part].into_iter().chain(self.going.on.iter_mut().map(|one| &mut one.1))
    }
}
/// What waits for its map to open.
pub struct Wanted {
    task: Scenario,
    file: Option<PathBuf>,
    purpose: Purpose,
}
#[derive(Default)]
pub struct Tasks {
    attempt: Option<Attempt>,
    /// Carried over to the match that is being opened.
    pub wanted: Option<Wanted>,
    /// `Scenario::shape` of the map that is open.
    pub shape: u64,
    /// How hard the pupil likes it, 0 to 3: kept from one training to the next.
    pub level: Level,
    /// The model pupil plays the trainings instead of the user (tools/trainings/check.py).
    model: bool,
    model_at: Option<([f32; 2], u32)>,
    /// The talents the pupil has taken with a hero, by the hero's name and the tier: he has them again in every other try.
    talents: BTreeMap<String, BTreeMap<u8, String>>,
}
/// The hero's level a tier of talents is there from.
const TIERS: [u8; 7] = [1, 4, 7, 10, 13, 16, 20];
fn talents_file() -> PathBuf {
    scenario::folder().join("talents.json")
}
/// Whom the user plays in it, and on which level he begins.
fn pupil(task: &Scenario) -> Option<(String, u8)> {
    task.place.iter().filter_map(|line| hots_play::play::live::read(line).ok()).find_map(|command| match command {
        Command::Hero { player, hero, level, .. } if player == task.you => Some((hero, level)),
        _ => None,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level(pub usize);
impl Default for Level {
    fn default() -> Self {
        Self(1)
    }
}
impl Tasks {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "waits": self.wanted.is_some(),
            "attempt": self.attempt.as_ref().map(|a| serde_json::json!({
                "file": a.file.as_ref().map(|file| file.to_string_lossy()), "level": self.level.0, "model": self.model, "title": a.task.title, "goals": format!("{:?}", a.task.goals), "purpose": format!("{:?}", a.purpose), "phase": format!("{:?}", a.phase), "from": a.from, "since": a.since.elapsed().as_secs_f32(),
                "abilities": a.run.abilities, "reached": a.run.whole.reached, "done": a.run.whole.done, "says": a.run.says.as_ref().map(|says| &says.0), "lived": a.run.whole.lived, "died": a.run.whole.died,
                "mission": a.run.mission, "missions": a.task.missions.len(), "stage": format!("{:?}", a.run.stage), "mission_from": a.run.part.from, "mission_reached": a.run.part.reached, "mission_done": a.run.part.done, "mission_fell": a.run.part.fell,
                "plan_on": a.run.going.on.iter().map(|one| one.0).collect::<Vec<_>>(), "plan_done": a.run.going.done, "counts": a.run.going.counts, "habits": a.run.habits, "played": a.run.played, "struck": a.run.whole.struck, "missed": a.run.whole.missed, "landed": a.run.whole.landed, "whole": a.run.whole.report(), "who": a.task.who(), "places": a.task.places(), "pace": a.run.pace, "lost": a.run.pace.share(),
                "minds": a.minds.iter().filter(|(_, said)| has_a_mind(said)).map(|(kind, _)| kind).collect::<Vec<_>>(), "goes": a.run.goes.iter().map(|(unit, (to, _))| (unit, to)).collect::<Vec<_>>(),
            })),
        })
    }
    pub fn is_on(&self) -> bool {
        self.attempt.is_some()
    }
    pub fn rest(&mut self) {
        if self.attempt.take().is_some() {
            engine_keys::of_a_scenario(&[]);
        }
    }
}
/// A match has been opened: only what waits for it is left.
pub fn opened(tasks: Tasks, own_land: bool) -> Tasks {
    engine_keys::of_a_scenario(&[]);
    let shape = if own_land { tasks.wanted.as_ref().map_or(u64::MAX, |wanted| wanted.task.shape()) } else { 0 };
    Tasks { attempt: None, shape, model_at: None, ..tasks }
}
pub fn event(engine: &mut Engine, event: &Event) {
    let goes = engine.seeking.is_none();
    let names = &engine.lessons.match_.names;
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    if let Event::Blow { whom, by, amount, heals, at, .. } = event {
        // only between heroes: 0 is anybody else, 11 and 12 are the troops and the buildings
        if goes && attempt.phase == Phase::Going && *at >= attempt.from && (1..=10).contains(whom) && (1..=10).contains(by) {
            let (you, whom, by) = (attempt.task.you, *whom, *by);
            let is_foe = |player: u8| (player <= 5) != (you <= 5);
            attempt.run.every_part().for_each(|part| match heals {
                true if by == you && !is_foe(whom) => part.healed[usize::from(whom)] += amount,
                false if by == you && is_foe(whom) => part.dealt[usize::from(whom)] += amount,
                false if whom == you && is_foe(by) => part.taken[usize::from(by)] += amount,
                _ => {}
            });
        }
    }
    match event {
        Event::Placed { unit } if matches!(attempt.phase, Phase::Placing(_)) => attempt.placed.push(*unit),
        Event::Placed { unit } => {
            if let Some((kind, Some(to))) = attempt.run.coming.pop_front() {
                let is_led = attempt.minds.get(&kind).is_some_and(|said| has_a_mind(said));
                if is_led {
                    attempt.run.goes.insert(*unit, (to, attempt.run.last));
                    in_turn(engine, Command::Lead { units: vec![*unit], to });
                } else {
                    let order = Command::Order { units: vec![*unit], ability: "attack".to_owned(), index: 0, target: Target::Point(to), queued: false };
                    in_turn(engine, order);
                }
            }
        }
        Event::Habit { player, what, at } if goes && attempt.phase == Phase::Going && *at >= attempt.from => {
            attempt.run.habits.push_back(format!("{player} {what}"));
            if attempt.run.habits.len() > 60 {
                attempt.run.habits.pop_front();
            }
            let player = usize::from(*player).min(10);
            let is_you = player == usize::from(attempt.task.you);
            if is_you {
                // one that comes again and again may go wrong
                let is_the_one = !attempt.task.beats.is_empty() || attempt.task.every_habit().any(|(player, habit)| player == attempt.task.you && habit.judge.is_some() && habit.once.is_some());
                attempt.run.every_part().for_each(|part| {
                    part.combos += u32::from(what == "combo");
                    part.spoilt |= what == "broken" && is_the_one;
                });
                // a combo of the builder's has no list of turns: what is his to do is said in the middle
                if let Some((text, seconds)) = attempt.task.beats.is_empty().then(|| turn_words(what, names)).flatten() {
                    attempt.run.says = Some((text, *at + (seconds * LOOPS) as u32));
                }
            }
            if !attempt.task.beats.is_empty() {
                if let Some(why) = attempt.run.played.hears(&attempt.task.beats, player as u8, what, *at, is_you) {
                    attempt.run.says = Some((why, *at + (3.5 * LOOPS) as u32));
                }
            }
            if is_you {
                // the model pupil presses by a habit of his own
                if what.starts_with("cast ") {
                    attempt.run.abilities += 1;
                    attempt.run.hits.pressed(*at);
                }
                return;
            }
            let (hit, miss) = (what.starts_with("hit "), what.starts_with("miss "));
            for part in attempt.run.every_part() {
                part.struck[player] += u32::from(hit);
                part.missed[player] += u32::from(miss);
            }
        }
        Event::Blow { whom, by, effect, heals: false, weapon: false, at, .. } if goes && attempt.phase == Phase::Going && *by == attempt.task.you && whom != by && *at >= attempt.from => {
            let (whom, run) = (usize::from(*whom).min(10), &mut attempt.run);
            if run.hits.hurts(whom, effect, *at) {
                run.every_part().for_each(|part| part.landed[whom] += 1);
            }
        }
        Event::Blow { whom, by, heals: false, weapon: true, amount, at, .. } if goes && attempt.phase == Phase::Going && *by == attempt.task.you && whom != by && *at >= attempt.from => attempt.run.pace.dealt += amount,
        Event::Weapon { player, reloads, near, at } if goes && attempt.phase == Phase::Going && *player == attempt.task.you && *at >= attempt.from => attempt.run.pace.sees(*reloads, *near),
        Event::Refused { text } => {
            if attempt.run.coming.front().is_some_and(|(kind, _)| text.contains(kind.as_str())) {
                attempt.run.coming.pop_front();
            }
        }
        _ => {}
    }
}
/// What the engine tells of the pupil's own turn (`judge` of play/drill.rs), and for how many seconds it is shown.
fn turn_words(what: &str, names: &[String; 11]) -> Option<(String, f32)> {
    let key = |slot: &str| if slot == "Use" { "правая кнопка по порталу или кораблю".to_owned() } else { super::fields::slot_word(slot).to_owned() };
    Some(match what.split(' ').collect::<Vec<_>>()[..] {
        ["near", "0"] => ("Подойдите к врагу".to_owned(), 2.0),
        ["near", whom] => (format!("Подойдите: {}", names.get(whom.parse::<usize>().ok()?)?), 2.0),
        ["now", slot] => (format!("Ваш ход: {}", key(slot)), 2.0),
        ["late", slot] => (format!("Поздно: {}", key(slot)), 3.0),
        ["early", slot] => (format!("Рано: {}", key(slot)), 3.0),
        ["wrong", slot] => (format!("Не на того: {}", key(slot)), 3.0),
        _ => return None,
    })
}
fn refuse(engine: &mut Engine, why: impl Into<String>) {
    engine.refused = Some((why.into(), Instant::now()));
}
fn set(engine: &mut Engine, phase: Phase) {
    if let Some(attempt) = &mut engine.lessons.tasks.attempt {
        attempt.phase = phase;
    }
}

/// The map this one stands on is open.
fn is_there(engine: &Engine, task: &Scenario) -> bool {
    engine.is_ready() && engine.sandbox && !engine.lessons.match_.recording && field_of(engine).as_deref() == Some(task.ground.as_str()) && engine.lessons.tasks.shape == task.shape()
}
pub fn start(engine: &mut Engine, task: Scenario, file: Option<PathBuf>, purpose: Purpose) {
    if crate::engine_room::is_in(engine) {
        return refuse(engine, "Сценарии проходят в одиночку: сначала выйдите из комнаты");
    }
    if crate::map_editor::is_on(engine) {
        let _ = crate::map_editor::automation(engine, "off");
    }
    let folder = super::folder().join("land").join(std::process::id().to_string());
    let project = match task.project(&folder) {
        Some(Err(why)) => return refuse(engine, why),
        Some(Ok(project)) => Some(project),
        None => None,
    };
    let _ = std::fs::remove_dir_all(&folder);
    if !is_there(engine, &task) {
        if matches!(engine.stage, Stage::Opening(_)) {
            return refuse(engine, "Дождитесь, пока откроется карта");
        }
        let begun = match project.as_ref().filter(|_| task.shape() != 0).and_then(crate::map_editor::shape_of) {
            Some(shape) => engine.start_land(&task.ground, shape),
            None => engine.start_field(&task.ground),
        };
        match begun {
            Ok(()) => engine.lessons.tasks.wanted = Some(Wanted { task, file, purpose }),
            Err(why) => refuse(engine, why),
        }
        return;
    }
    let plain = task;
    let task = if plain.by_level && purpose == Purpose::Play { plain.at_level(engine.lessons.tasks.level.0) } else { plain.clone() };
    let task = if purpose != Purpose::Edit && task.is_drawn() { task.drawn(a_seed()) } else { task };
    super::only(engine, Some(super::Going::Task));
    in_turn(engine, Command::Recorded(false));
    in_turn(engine, Command::Play);
    engine.lessons.builder.open = false;
    let run = Run::new(&task);
    engine.lessons.tasks.attempt = Some(Attempt { task, plain, at_once: false, file, purpose, project, phase: Phase::Gates, from: 0, since: Instant::now(), placed: Vec::new(), moved: 0, checkpoint: None, minds: HashMap::new(), run });
}
fn a_seed() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.subsec_nanos() ^ now.as_secs() as u32)
}
/// Once more from its beginning. One that is drawn is placed anew: another hero and another side come only so.
fn once_more(engine: &mut Engine) {
    let drawn = engine.lessons.tasks.attempt.as_ref().filter(|attempt| attempt.plain.is_drawn() && attempt.purpose != Purpose::Edit);
    let Some((plain, file, purpose)) = drawn.map(|attempt| (attempt.plain.clone(), attempt.file.clone(), attempt.purpose)) else { return again(engine, true) };
    start(engine, plain, file, purpose);
    if let Some(attempt) = &mut engine.lessons.tasks.attempt {
        attempt.at_once = true;
    }
}
/// The training this result belongs to, and its level.
fn training_of(file: Option<&PathBuf>) -> Option<(&'static Training, usize)> {
    super::trainings::of_a_result(&file?.to_string_lossy())
}
pub fn start_training(engine: &mut Engine, one: &'static Training, hero: &str, level: usize) {
    engine.lessons.tasks.level = Level(level);
    start(engine, one.scenario(hero, level), Some(PathBuf::from(one.result_of(level))), Purpose::Play);
}
fn wombo_of(file: Option<&PathBuf>) -> Option<(&'static Wombo, String, usize)> {
    wombo::of_a_result(&file?.to_string_lossy())
}
pub fn start_wombo(engine: &mut Engine, one: &'static Wombo, hero: &str, level: usize) {
    engine.lessons.tasks.level = Level(level);
    start(engine, one.scenario(hero, level), Some(PathBuf::from(one.result_of(hero, level))), Purpose::Play);
}
/// The levels to choose from, if it has any.
fn has_levels(attempt: &Attempt) -> bool {
    attempt.purpose == Purpose::Play && (attempt.plain.by_level || training_of(attempt.file.as_ref()).is_some() || wombo_of(attempt.file.as_ref()).is_some())
}
/// The same one from its beginning, as hard as that.
fn at_the_level(engine: &mut Engine, level: usize) {
    engine.lessons.tasks.level = Level(level);
    let Some(attempt) = &engine.lessons.tasks.attempt else { return };
    let you = attempt.plain.you;
    if let Some((one, hero, _)) = wombo_of(attempt.file.as_ref()) {
        return start_wombo(engine, one, &hero, level);
    }
    match training_of(attempt.file.as_ref()) {
        Some((one, _)) => {
            let hero = attempt.plain.who().into_iter().find(|(player, _)| *player == you).map_or_else(|| one.heroes[0].to_owned(), |who| who.1);
            start_training(engine, one, &hero, level);
        }
        None => {
            let (plain, file, purpose) = (attempt.plain.clone(), attempt.file.clone(), attempt.purpose);
            start(engine, plain, file, purpose);
        }
    }
}
/// What the model pupil does: a habit's line, `ai 14`, or what the plan asks for just now: `zone` (into it), `units` (after the nearest one).
fn model_of(plain: &Scenario, file: Option<&PathBuf>) -> Option<String> {
    let (one, level) = training_of(file)?;
    let hero = plain.who().into_iter().find(|(player, _)| *player == plain.you)?.1;
    Some(one.model(&hero, level))
}
/// The placement itself, and what else the map of one's own has.
fn place(engine: &mut Engine) {
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    (attempt.phase, attempt.since) = (Phase::Placing(None), Instant::now());
    let text: String = attempt.task.place.iter().map(|line| format!("{line}\n")).collect();
    let dressing = attempt.project.as_ref().map(dressing).unwrap_or_default();
    let file = super::passing(engine, "place");
    if let Err(why) = std::fs::write(&file, text) {
        engine.lessons.tasks.rest();
        return refuse(engine, why.to_string());
    }
    // what the heroes of the one before did over and over
    (1..=10).for_each(|player| in_turn(engine, Command::Behave { player, how: String::new() }));
    crate::engine_arena::open(engine, &file);
    dressing.into_iter().for_each(|command| in_turn(engine, command));
    ask_of_the_minds(engine);
}
fn every_deed(task: &Scenario) -> impl Iterator<Item = &Does> {
    task.steps.iter().chain(task.missions.iter().flat_map(|mission| &mission.steps)).map(|step| &step.does).chain(task.plan.does())
}
/// The keys that mean something now. The names say whose step it is: `K` the scenario's own, `mK` the mission's, `m` its beginning.
fn keys(task: &Scenario, run: &Run) -> Vec<(String, String)> {
    let of = |steps: &[Step], before: &str| steps.iter().enumerate().filter_map(|(k, step)| if let When::Key { combo } = &step.when { Some((combo.clone(), format!("{before}{k}"))) } else { None }).collect::<Vec<_>>();
    let mut all = of(&task.steps, "");
    all.extend(run.going.on.iter().filter_map(|(id, _)| match task.plan.node(*id).map(|node| &node.what) {
        Some(Act::Wait { when: When::Key { combo } }) => Some((combo.clone(), format!("p{id}"))),
        _ => None,
    }));
    if let Some(mission) = task.missions.get(run.mission) {
        match (&mission.starts, run.stage) {
            (When::Key { combo }, Progress::Waits) => all.push((combo.clone(), "m".to_owned())),
            (_, Progress::Goes) => all.extend(of(&mission.steps, "m")),
            _ => {}
        }
    }
    all
}
/// The zones on the ground: the goals' that are not reached, and where the next mission begins.
fn zones(task: &Scenario, run: &Run) -> Vec<[f32; 3]> {
    let of = |goals: &[Goal], reached: &[bool]| goals.iter().enumerate().filter(|(k, _)| !reached.get(*k).copied().unwrap_or(false)).filter_map(|(_, goal)| match goal {
        Goal::Reach { zone } | Goal::Hold { zone, .. } => Some(*zone),
        _ => None,
    }).collect::<Vec<_>>();
    let mut all = of(&task.goals, &run.whole.reached);
    for (id, part) in &run.going.on {
        match task.plan.node(*id).map(|node| &node.what) {
            Some(Act::Task { goals, .. }) => all.extend(of(goals, &part.reached)),
            Some(Act::Wait { when: When::Enter { zone } }) => all.push(*zone),
            _ => {}
        }
    }
    if let Some(mission) = task.missions.get(run.mission) {
        match (&mission.starts, run.stage) {
            (When::Enter { zone }, Progress::Waits) => all.push(*zone),
            (_, Progress::Waits) => {}
            _ => all.extend(of(&mission.goals, &run.part.reached)),
        }
    }
    all
}
fn ask_of_the_minds(engine: &mut Engine) {
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    attempt.minds = every_deed(&attempt.task).filter_map(|does| if let Does::Units { kind, attack: Some(_), .. } = does { Some((kind.clone(), vec![String::new(); MIND.len()])) } else { None }).collect();
    let kinds: Vec<String> = attempt.minds.keys().cloned().collect();
    for kind in kinds {
        for (k, field) in MIND.into_iter().enumerate() {
            let of = kind.clone();
            look(engine, Ask::Field(UNITS, kind.clone(), field.to_owned()), move |engine, answer| {
                let said = engine.lessons.tasks.attempt.as_mut().and_then(|attempt| attempt.minds.get_mut(&of)?.get_mut(k));
                if let (Some(said), Answer::Text(text)) = (said, answer) {
                    *said = text;
                }
            });
        }
    }
}
fn real(at: hots_map_project::At) -> [f32; 2] {
    at.real().map(|x| x as f32)
}
fn dressing(project: &Project) -> Vec<Command> {
    let decor = project.things().filter_map(|(id, thing)| {
        let What::Decor(decor) = &thing.what else { return None };
        Some(Command::Decor { id: id.0, kind: decor.name.clone(), variation: decor.variation, at: real(thing.at), facing: thing.facing.degrees() as f32, scale: decor.scale.real() as f32, height: decor.height.real() as f32 })
    });
    let light = (!project.light.is_empty()).then(|| Command::Light(project.light.clone()));
    decor.chain(light).collect()
}
/// Fog, towns, camps. These count their time from when they are told of: after every way back anew.
fn camps(project: &Project) -> Vec<Command> {
    crate::map_editor::field(project)
}
/// The units of a map of one's own, as a placement: what a new scenario on it begins with.
pub fn placement_of(project: &Project) -> Vec<String> {
    let mut all = Vec::new();
    let mut things: Vec<_> = project.things().map(|(_, thing)| thing).filter(|thing| thing.is_unit()).collect();
    things.sort_by_key(|thing| !matches!(thing.what, What::Hero(_))); // a hero's coming takes away what his player had
    for thing in things {
        let at = real(thing.at);
        match &thing.what {
            What::Hero(hero) => {
                all.push(Command::Look { player: thing.player, skin: hero.skin.clone(), mount: hero.mount.clone() });
                all.push(Command::Hero { player: thing.player, hero: hero.name.clone(), at, level: hero.level.clamp(1, 30), talents: hero.talents.clone() });
                all.extend(hero.quests.iter().map(|(quest, count)| Command::Stacks { player: thing.player, quest: quest.clone(), count: *count }));
            }
            _ => all.push(Command::Unit { kind: thing.what.name().to_owned(), player: thing.player, at }),
        }
        all.push(Command::Move { unit: 0, at, facing: thing.facing.degrees() as f32 });
    }
    all.iter().map(hots_play::play::live::line).collect()
}
fn the_fog(on: bool) -> Command {
    Command::Asks { what: if on { "TankField_Fog" } else { "TankField_NoFog" }.to_owned(), with: Vec::new() }
}
/// All as it was at its beginning.
fn again(engine: &mut Engine, play: bool) {
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    (attempt.phase, attempt.run) = (if play { Phase::Going } else { Phase::Ready }, Run::new(&attempt.task));
    let (from, you, leaders, purpose) = (attempt.from, attempt.task.you, attempt.task.leaders.clone(), attempt.purpose);
    let camps = attempt.project.as_ref().map(camps).unwrap_or_default();
    let fog = crate::engine_training::has_our_script(&attempt.task.ground).then(|| attempt.task.fog || attempt.project.as_ref().is_some_and(|project| project.fog));
    let watched = if attempt.task.lost > 0 { format!("watch {you}") } else { "watch".to_owned() };
    let (heroes, _) = attempt.task.heroes();
    let (keys, zones) = (keys(&attempt.task, &attempt.run), zones(&attempt.task, &attempt.run));
    (attempt.checkpoint, attempt.since) = (None, Instant::now());
    back_to(engine, from);
    let edits = purpose == Purpose::Edit;
    let leads = |player: u8| leaders.iter().find(|led| led.player == player && !edits && player != you);
    // on the client's own map the game's AI has the heroes nobody plays: those the scenario does not name stand still
    for player in heroes {
        let Leader { difficulty, .. } = leads(player).copied().unwrap_or(Leader { player, difficulty: 0 });
        in_turn(engine, Command::Ai { player, on: difficulty > 0, difficulty });
        engine.box_of_sand.led_by_ai[usize::from(player.min(10))] = difficulty > 0;
    }
    let _ = engine_ui::lead(engine, you);
    if edits {
        return edit_on(engine);
    }
    camps.into_iter().for_each(|camp| in_turn(engine, camp));
    // the match may still have the fog of the scenario before this one
    if let Some(fog) = fog {
        in_turn(engine, the_fog(fog));
    }
    in_turn(engine, Command::Behave { player: 0, how: watched });
    talents_again(engine);
    // a training begins on foot
    if engine.lessons.tasks.attempt.as_ref().is_some_and(|attempt| super::trainings::is_the_arena(&attempt.task.ground)) {
        let riders: Vec<u32> = engine.seen().units.iter().filter(|unit| (1..=10).contains(&unit.player) && unit.alive).map(|unit| unit.tag).collect();
        riders.into_iter().for_each(|unit| in_turn(engine, off_the_mount(unit)));
    }
    if engine.lessons.tasks.model {
        engine.lessons.tasks.model_at = None;
        match engine.lessons.tasks.attempt.as_ref().and_then(|attempt| model_of(&attempt.plain, attempt.file.as_ref())).as_deref() {
            Some("zone" | "zone dodge" | "units") | None => {}
            Some(heals) if heals.starts_with("heals ") => {}
            Some(ai) if ai.starts_with("ai ") => in_turn(engine, Command::Ai { player: you, on: true, difficulty: ai[3..].parse().unwrap_or(14) }),
            Some(how) => in_turn(engine, Command::Behave { player: you, how: how.to_owned() }),
        }
    }
    engine_keys::of_a_scenario(&keys);
    engine.lessons.marks.show_goals(&zones);
    if engine.speed != 1.0 {
        in_turn(engine, Command::Speed(1.0));
    }
    if play {
        in_turn(engine, Command::Play);
    }
}
/// The talents the pupil took with this hero before; those the scenario gives him itself stay.
fn talents_again(engine: &mut Engine) {
    let tasks = &mut engine.lessons.tasks;
    if tasks.talents.is_empty() {
        tasks.talents = std::fs::read_to_string(talents_file()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    }
    let Some(attempt) = tasks.attempt.as_ref().filter(|attempt| attempt.purpose == Purpose::Play) else { return };
    let Some((hero, level)) = pupil(&attempt.task) else { return };
    let you = attempt.task.you;
    // one of a tier: what the scenario has given him stays
    let given: Vec<String> = attempt.task.place.iter().filter_map(|line| hots_play::play::live::read(line).ok()).find_map(|line| match line {
        Command::Hero { player, talents, .. } if player == you => Some(talents.iter().filter_map(|talent| Some(talent.split_once(':')?.0.to_owned())).collect()),
        _ => None,
    }).unwrap_or_default();
    let taken: Vec<String> = tasks.talents.get(&hero).into_iter().flatten().filter(|(tier, _)| TIERS.get(usize::from(**tier).wrapping_sub(1)).is_some_and(|from| *from <= level) && !given.contains(&tier.to_string())).map(|(_, talent)| talent.clone()).collect();
    taken.into_iter().for_each(|talent| in_turn(engine, Command::Talent { player: you, talent, on: true }));
}
/// The mission that was lost once more, from what set it off.
fn from_the_mission(engine: &mut Engine) {
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    let Some((from, run)) = attempt.checkpoint.clone() else { return once_more(engine) };
    (attempt.phase, attempt.run) = (Phase::Going, run);
    let keys = keys(&attempt.task, &attempt.run);
    back_to(engine, from);
    engine_keys::of_a_scenario(&keys);
    in_turn(engine, Command::Play);
}
/// The builder goes on with what stands there now.
fn edit_on(engine: &mut Engine) {
    engine_keys::of_a_scenario(&[]);
    if let Some(attempt) = engine.lessons.tasks.attempt.take() {
        builder::take(engine, attempt.plain, attempt.file);
    }
}
pub fn leave(engine: &mut Engine) {
    let Some(attempt) = &engine.lessons.tasks.attempt else { return };
    let led: Vec<u8> = attempt.task.heroes().0;
    let clears = attempt.task.fog && crate::engine_training::has_our_script(&attempt.task.ground);
    let (purpose, from, stands) = (attempt.purpose, attempt.from, !matches!(attempt.phase, Phase::Gates | Phase::Placing(_) | Phase::Settling));
    engine.lessons.marks.show_goal(None);
    if engine.speed != 1.0 {
        in_turn(engine, Command::Speed(1.0));
    }
    led.into_iter().for_each(|player| in_turn(engine, Command::Behave { player, how: String::new() }));
    if purpose == Purpose::Play {
        if clears {
            in_turn(engine, the_fog(false));
        }
        engine.lessons.marks.draw(&[]);
        return engine.lessons.tasks.rest();
    }
    if let Some(attempt) = engine.lessons.tasks.attempt.as_ref().filter(|attempt| attempt.plain.is_drawn() && stands) {
        // the draw has placed another one than the one that is written
        let (plain, file) = (attempt.plain.clone(), attempt.file.clone());
        return start(engine, plain, file, Purpose::Edit);
    }
    if stands {
        // as it was placed: what the trial has made of it is of no use to the builder
        if let Some(attempt) = &mut engine.lessons.tasks.attempt {
            attempt.purpose = Purpose::Edit;
        }
        in_turn(engine, Command::Pause);
        debug_assert!(from > 0);
        again(engine, false);
    } else {
        edit_on(engine);
    }
}

/// An order of the player's: does it count?
pub fn on_its_way(engine: &mut Engine, command: &Command) {
    let uses = matches!(command, Command::Press { .. }) || matches!(command, Command::Order { ability, .. } if !ability.is_empty() && !matches!(ability.as_str(), "move" | "stop" | "HoldFire" | "attack"));
    let tasks = &mut engine.lessons.tasks;
    if let (Command::Talent { player, talent, on }, Some(attempt)) = (command, tasks.attempt.as_ref().filter(|attempt| attempt.purpose == Purpose::Play)) {
        let tier = talent.split_once(':').and_then(|(tier, _)| tier.parse::<u8>().ok());
        if let (Some(tier), Some((hero, _)), true) = (tier, pupil(&attempt.task), *player == attempt.task.you) {
            let of = tasks.talents.entry(hero).or_default();
            if *on { drop(of.insert(tier, talent.clone())) } else { drop(of.remove(&tier)) }
            let _ = std::fs::create_dir_all(scenario::folder()).and_then(|()| std::fs::write(talents_file(), serde_json::to_string_pretty(&tasks.talents).unwrap_or_default()));
        }
    }
    if let Some(attempt) = engine.lessons.tasks.attempt.as_mut().filter(|attempt| uses && matches!(attempt.phase, Phase::Ready | Phase::Going)) {
        attempt.run.abilities += 1;
        let at = attempt.run.last;
        attempt.run.hits.pressed(at);
    }
}
pub fn go_on(engine: &mut Engine) {
    if let Some(wanted) = engine.lessons.tasks.wanted.take() {
        if is_there(engine, &wanted.task) {
            start(engine, wanted.task, wanted.file, wanted.purpose);
        } else if engine.stage != Stage::Running || !engine.is_ready() || engine.is_preparing() {
            engine.lessons.tasks.wanted = Some(wanted);
        } // else another match has come in its place
    }
    let Some(at) = now(engine) else { return };
    let Some(attempt) = &engine.lessons.tasks.attempt else { return };
    if attempt.phase != Phase::Going {
        engine_keys::called(Whose::Scenario); // nothing goes on yet that it could change
    }
    match attempt.phase {
        Phase::Gates => {
            // the script knows its clock a moment after the match has begun
            let waited = attempt.since.elapsed().as_secs();
            if engine.clock.map_or(waited >= 5, |clock| at as f32 / LOOPS + clock >= 0.0) {
                if attempt.purpose == Purpose::Edit && attempt.task.place.is_empty() && attempt.project.is_none() {
                    in_turn(engine, Command::Pause); // the field as the game has it
                    edit_on(engine);
                } else {
                    place(engine);
                }
            }
        }
        Phase::Placing(since) => stand(engine, at, since),
        Phase::Settling if at == attempt.from => {
            let drawn: Vec<Drawn> = attempt.task.marks.clone();
            let goes = attempt.at_once;
            engine.lessons.marks.draw(&drawn);
            again(engine, goes);
        }
        Phase::Ready if engine.playing => set(engine, Phase::Going),
        Phase::Going if matches!(attempt.run.stage, Progress::Shown(_) | Progress::Counted(_)) => rest(engine),
        Phase::Going if at >= attempt.from => watch(engine, at),
        _ => {}
    }
}
/// The heroes come, and each to his place.
fn stand(engine: &mut Engine, at: u32, since: Option<u32>) {
    let seen = engine.seen();
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    let (heroes, talents) = attempt.task.heroes();
    let all = heroes.iter().all(|player| seen.units.iter().any(|unit| unit.player == *player && attempt.placed.contains(&unit.tag)));
    let waited = attempt.since.elapsed().as_secs();
    let (moved, places) = (attempt.moved, attempt.task.places());
    let hero = |player: u8| seen.units.iter().find(|unit| unit.player == player && unit.alive && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some()).copied();
    let away: Vec<Command> = places.into_iter().filter_map(|(player, to, facing)| {
        let unit = hero(player).filter(|unit| (unit.at[0] - to[0]).hypot(unit.at[1] - to[1]) > 1.5)?;
        Some(Command::Move { unit: unit.tag, at: to, facing })
    }).collect();
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    match since {
        None if all => attempt.phase = Phase::Placing(Some(at)),
        Some(since) if at >= since + 9 + talents as u32 && !away.is_empty() && moved < 3 => {
            (attempt.phase, attempt.moved) = (Phase::Placing(Some(at)), moved + 1);
            away.into_iter().for_each(|command| in_turn(engine, command));
        }
        // `Due` of play/live.rs: the talents and what the heroes had come so many loops after they stand
        Some(since) if at >= since + 9 + talents as u32 => {
            let from = at + 4;
            (attempt.from, attempt.phase) = (from, Phase::Settling);
            in_turn(engine, Command::Pause);
            go_to(engine, from);
        }
        None if waited > 20 => {
            refuse(engine, "Герои сценария не встали");
            leave(engine);
        }
        _ => {}
    }
}
/// The match rests: the scene, then the count, then the mission goes on.
fn rest(engine: &mut Engine) {
    let playing = engine.playing;
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    let Some(mission) = attempt.task.missions.get(attempt.run.mission) else { return };
    let next = match attempt.run.stage {
        Progress::Shown(since) if since.elapsed().as_secs_f64() >= story::length(&attempt.run.scene) => if mission.countdown > 0 { Progress::Counted(Instant::now()) } else { Progress::Goes },
        Progress::Counted(since) if since.elapsed().as_secs_f32() >= f32::from(mission.countdown) => Progress::Goes,
        // the user has let the match go on himself
        Progress::Shown(since) | Progress::Counted(since) if playing && since.elapsed().as_secs_f32() > 1.0 => Progress::Goes,
        _ => return,
    };
    attempt.run.stage = next;
    let you = attempt.task.you;
    if !matches!(next, Progress::Shown(_)) {
        end_the_scene(engine, you);
    }
    if next == Progress::Goes {
        begins(engine);
        if !playing {
            in_turn(engine, Command::Play);
        }
    }
}
/// All of the ground is to be seen in it, and nothing of the game's interface before it.
pub fn begin_the_scene(engine: &mut Engine) {
    in_turn(engine, Command::BothSights(true));
    engine.send_panels();
}
pub fn end_the_scene(engine: &mut Engine, you: u8) {
    in_turn(engine, Command::BothSights(false));
    engine.send_panels();
    if let Some(hero) = engine_ui::hero_of_player(engine, you) {
        engine.focus = Some(hero);
    }
}
/// What of the game's interface is off while a scene is shown.
pub fn is_filmed(engine: &Engine) -> bool {
    engine.lessons.builder.is_filming() || engine.lessons.tasks.attempt.as_ref().is_some_and(|attempt| attempt.phase == Phase::Going && matches!(attempt.run.stage, Progress::Shown(_)))
}
/// The mission begins at this loop.
fn begins(engine: &mut Engine) {
    let at = now(engine).unwrap_or_default();
    let Some(attempt) = &mut engine.lessons.tasks.attempt else { return };
    let Some(mission) = attempt.task.missions.get(attempt.run.mission) else { return };
    (attempt.run.stage, attempt.run.part) = (Progress::Goes, Part::new(&mission.goals, &mission.steps, at));
    let (keys, zones) = (keys(&attempt.task, &attempt.run), zones(&attempt.task, &attempt.run));
    engine_keys::of_a_scenario(&keys);
    engine.lessons.marks.show_goals(&zones);
}
/// How it goes at this loop: the steps whose time has come, the goals, the missions, the end.
fn watch(engine: &mut Engine, at: u32) {
    let pressed = engine_keys::called(Whose::Scenario);
    let seen = engine.seen();
    let Some(mut attempt) = engine.lessons.tasks.attempt.take() else { return };
    let (task, run) = (&attempt.task, &mut attempt.run);
    run.model = engine.lessons.tasks.model;
    if run.last == 0 {
        (run.whole.from, run.part.from) = (attempt.from, attempt.from);
    }
    let left = run.left;
    let hero = |player: u8| seen.units.iter().find(|unit| unit.player == player && unit.alive && unit.tag != left[usize::from(player)] && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some()).copied();
    let heroes: [Option<_>; 11] = std::array::from_fn(|player| if player == 0 { None } else { hero(player as u8) });
    (1..11).for_each(|player| if run.usual[player].is_none() { run.usual[player] = heroes[player].map(|hero| hero.kind.into()) });
    run.whole.see(|player| heroes[player].is_some());
    run.part.see(|player| heroes[player].is_some());
    let you = heroes[usize::from(task.you)];
    let within = |[x, y, r]: [f32; 3]| you.is_some_and(|you| (you.at[0] - x).hypot(you.at[1] - y) <= r);
    let loops = at - attempt.from;
    let before = run.last.max(attempt.from);
    let passed = at.saturating_sub(before);
    if !run.looked && you.is_some() && at <= before + 2 * LOOPS as u32 {
        (engine.focus, run.looked) = (you.map(|you| you.tag), true);
    }
    // in a combo he is carried far away (the medivac flies, the next round begins at once): as soon as he is there the camera comes to him
    if let Some(you) = you.filter(|_| !task.beats.is_empty() && passed > 0) {
        let way = run.stood.replace(you.at).map_or(0.0, |was| (you.at[0] - was[0]).hypot(you.at[1] - was[1]));
        if way / passed as f32 * LOOPS > FLIES {
            run.flown += way;
        } else if std::mem::take(&mut run.flown) > CARRIED {
            engine.focus = Some(you.tag);
        }
    }
    run.last = at;
    let made = (run.made_at, run.coming.is_empty());
    let dice = run.dice;
    // the name of a key's step, and what else sets something off
    let comes = |when: &When, part: &Part, key: &str| match when {
        When::Key { .. } => pressed.iter().any(|name| name == key),
        When::Time { seconds } => at.saturating_sub(part.from) as f32 >= seconds * LOOPS,
        When::Between { from, to } => at.saturating_sub(part.from) as f32 >= (from + (to - from).max(0.0) * chance::share(dice, chance::of_a_name(key) ^ part.from)) * LOOPS,
        When::Enter { zone } => within(*zone),
        When::Death { player } => part.died[usize::from(*player)],
        When::Weak { player, percent } => heroes[usize::from(*player)].is_some_and(|hero| hero.life_max > 0.0 && hero.life * 100.0 < percent * hero.life_max),
        When::Struck { player, count } => Part::of(&part.struck, *player) >= (*count).max(1),
        When::Missed { player, count } => Part::of(&part.missed, *player) >= (*count).max(1),
        When::Landed { player, count } => Part::of(&part.landed, *player) >= (*count).max(1),
        // what the steps have only just asked for is not in the picture yet
        When::Gone { kind, players } => at > made.0 + 8 && at > part.from + 8 && made.1 && !seen.units.iter().any(|unit| unit.alive && (players.is_empty() || players.contains(&unit.player)) && seen.kinds.get(&unit.kind) == Some(kind)),
    };

    let mission: Option<&Mission> = task.missions.get(run.mission);
    let mut happen: Vec<&Does> = Vec::new();
    for (k, step) in task.steps.iter().enumerate() {
        if (matches!(step.when, When::Key { .. }) || !run.whole.done[k]) && comes(&step.when, &run.whole, &k.to_string()) {
            run.whole.done[k] = true;
            happen.push(&step.does);
        }
    }
    let mut set_off = false;
    match (mission, run.stage) {
        (Some(mission), Progress::Goes) => for (k, step) in mission.steps.iter().enumerate() {
            if (matches!(step.when, When::Key { .. }) || !run.part.done[k]) && comes(&step.when, &run.part, &format!("m{k}")) {
                run.part.done[k] = true;
                happen.push(&step.does);
            }
        },
        (Some(mission), Progress::Waits) => set_off = comes(&mission.starts, &run.part, "m"),
        _ => {}
    }
    let mut commands = Vec::new();
    for does in happen {
        act(does, task, at, run, &heroes, &mut commands);
    }
    if at >= run.led + LED {
        run.led = at;
        // one that has just been made is not in the picture yet
        run.goes.retain(|tag, (_, since)| at < *since + LED * 4 || seen.units.iter().any(|unit| unit.tag == *tag && unit.alive));
        let mut groups: Vec<([f32; 2], Vec<u32>)> = Vec::new();
        for (unit, (to, _)) in &run.goes {
            match groups.iter_mut().find(|group| group.0 == *to) {
                Some(group) => group.1.push(*unit),
                None => groups.push((*to, vec![*unit])),
            }
        }
        commands.extend(groups.into_iter().map(|(to, units)| Command::Lead { units, to }));
    }
    if run.says.as_ref().is_some_and(|says| at >= says.1) {
        run.says = None;
    }
    if run.praise.as_ref().is_some_and(|praise| at >= praise.1) {
        run.praise = None;
    }

    let made = (run.made_at, run.coming.is_empty());
    let near = |player: u8, reach: f32| match (you, heroes[usize::from(player).min(10)]) {
        (Some(you), Some(one)) => (you.at[0] - one.at[0]).hypot(you.at[1] - one.at[1]) <= reach,
        _ => false,
    };
    let reaches = |goals: &[Goal], steps: &[Step], part: &mut Part| {
        for (k, goal) in goals.iter().enumerate() {
            part.reached[k] |= match goal {
                Goal::Kill { player: 0 } => {
                    let mut there = others(task.you).filter(|player| part.lived[*player]).peekable();
                    there.peek().is_some() && there.all(|player| part.died[player])
                }
                Goal::Kill { player } => part.died[usize::from(*player)],
                Goal::Slay { count } => part.slain(task.you) >= u32::from(*count),
                Goal::Destroy { kind, players } => {
                    let is_to_come = steps.iter().zip(&part.done).any(|(step, done)| !done && !matches!(step.when, When::Key { .. }) && matches!(&step.does, Does::Units { kind: own, .. } if own == kind));
                    let stands = seen.units.iter().any(|unit| unit.alive && (players.is_empty() || players.contains(&unit.player)) && seen.kinds.get(&unit.kind) == Some(kind));
                    !is_to_come && !stands && at > made.0 + 8 && made.1
                }
                Goal::Survive | Goal::Spare { .. } => false,
                Goal::Deal { player, amount } => Part::sum(&part.dealt, *player) >= *amount,
                Goal::Heal { player, amount } => Part::sum(&part.healed, *player) >= *amount,
                Goal::Combo { count } => part.combos >= *count,
                Goal::Reach { zone } => within(*zone),
                Goal::Dodge { player, count } => Part::of(&part.missed, *player) >= *count,
                Goal::Land { player, count } => Part::of(&part.landed, *player) >= *count,
                Goal::Stay { player, reach, seconds } => {
                    if near(*player, *reach) {
                        part.held[k] += passed;
                    }
                    part.held[k] as f32 >= seconds * LOOPS
                }
                Goal::Hold { zone, seconds } => {
                    if within(*zone) {
                        part.held[k] += passed;
                    }
                    part.held[k] as f32 >= seconds * LOOPS
                }
            };
        }
    };
    /// Some: it is over, and whether well.
    fn outcome(goals: &[Goal], part: &Part, seconds: u32, at: u32) -> Option<bool> {
        let is_late = seconds > 0 && at.saturating_sub(part.from) >= seconds * LOOPS as u32;
        if part.spoilt && goals.iter().any(|goal| matches!(goal, Goal::Combo { .. })) {
            return Some(false);
        }
        if part.is_hurt(goals) {
            return Some(false);
        }
        let others = goals.iter().zip(&part.reached).all(|(goal, reached)| *reached || goal.is_a_limit());
        let ends_by_time = goals.contains(&Goal::Survive) || seconds > 0 && needs_time(goals);
        if others && (!ends_by_time || is_late) { Some(true) } else { is_late.then_some(false) }
    }
    for (does, until) in std::mem::take(&mut run.late) {
        if about(&does).is_some_and(|player| heroes[usize::from(player)].is_none()) {
            if at < until { run.late.push((does, until)) }
        } else {
            act(&does, task, at, run, &heroes, &mut commands);
        }
    }
    run.afoot.retain(|(_, until)| at < *until);
    commands.extend(run.afoot.iter().filter_map(|(player, _)| heroes[usize::from(*player)]).map(|hero| off_the_mount(hero.tag)));
    let mut end_of_the_plan = None;
    let was_on: Vec<u32> = run.going.on.iter().map(|one| one.0).collect();
    if !task.plan.is_empty() {
        let mut going = std::mem::take(&mut run.going);
        going.on.iter_mut().for_each(|one| one.1.see(|player| heroes[player].is_some()));
        let judges = |goals: &[Goal], seconds: u32, part: &mut Part| {
            reaches(goals, &[], part);
            outcome(goals, part, seconds, at)
        };
        let sight = Eyes { comes: &comes, judges: &judges, at };
        let (does, end) = going.goes_on(&task.plan, &sight);
        for id in &was_on {
            if let Some(Act::Task { title, .. }) = task.plan.node(*id).map(|node| &node.what).filter(|_| !going.on.iter().any(|one| one.0 == *id)) {
                run.tasks_done.push(title.clone());
                run.praise = Some((title.clone(), at + (1.6 * LOOPS) as u32));
            }
        }
        run.going = going;
        for does in does {
            act(does, task, at, run, &heroes, &mut commands);
        }
        end_of_the_plan = end;
    }
    let was = (run.stage, run.mission, run.whole.reached.clone(), run.part.reached.clone());
    reaches(&task.goals, &task.steps, &mut run.whole);
    let mut late = None;
    if let (Some(mission), Progress::Goes) = (mission, run.stage) {
        reaches(&mission.goals, &mission.steps, &mut run.part);
        match outcome(&mission.goals, &run.part, mission.seconds, at) {
            Some(true) => {
                run.praise = Some((mission_title(task, run.mission), at + (2.5 * LOOPS) as u32));
                (run.mission, run.stage) = (run.mission + 1, Progress::Waits);
                // what sets the next one off counts from here on
                run.part = Part { from: at, alive: run.part.alive, ..Part::default() };
            }
            Some(false) => late = Some(run.part.why(&mission.goals)),
            None => {}
        }
    }
    let over = |won: bool, why: &str| Some(Phase::Over { won, loops, why: why.to_owned() });
    let lost = task.guard.iter().find(|player| run.whole.died[usize::from(**player)]);
    let whole = outcome(&task.goals, &run.whole, task.seconds, at);
    let missions = run.mission >= task.missions.len() && (task.plan.is_empty() || end_of_the_plan == Some(End::Won));
    // with a plan alone nothing else has to be reached
    let whole = if task.goals.is_empty() && !task.plan.is_empty() && !matches!(whole, Some(false)) { Some(true) } else { whole };
    let weak = task.healthy.iter().find(|(player, percent)| heroes[usize::from(*player)].is_some_and(|hero| hero.life_max > 0.0 && hero.life * 100.0 < percent * hero.life_max));
    let struck = Part::of(&run.whole.struck, 0);
    let end = if you.is_none() && run.whole.lived[usize::from(task.you)] && !task.may_die {
        over(false, "ваш герой погиб")
    } else if let Some(player) = lost {
        over(false, &format!("погиб герой, которого надо было уберечь: {}", engine.lessons.match_.names[usize::from(*player)]))
    } else if task.abilities > 0 && run.abilities > task.abilities {
        over(false, "слишком много способностей")
    } else if task.hits > 0 && struck > task.hits {
        over(false, &format!("по вам попали {struck} раз, можно было {}", task.hits))
    } else if let Some((player, percent)) = weak {
        over(false, &format!("{}: здоровья меньше {percent:.0} %", engine.lessons.match_.names[usize::from(*player)]))
    } else if let Some(End::Lost(why)) = &end_of_the_plan {
        over(false, if why.is_empty() { "задача провалена" } else { why })
    } else if let Some(why) = late {
        over(false, why)
    } else if whole == Some(true) && missions && task.lost > 0 && run.pace.share() > task.lost as f32 {
        over(false, &format!("потеряно {:.0} % урона, можно было {} %", run.pace.share(), task.lost))
    } else if whole == Some(true) && missions {
        over(true, "")
    } else if whole == Some(false) {
        over(false, run.whole.why(&task.goals))
    } else {
        None
    };
    let mut goes = false;
    if let Some(end) = end {
        commands.push(Command::Pause);
        if let (Phase::Over { won, .. }, Purpose::Play, Some(file)) = (&end, attempt.purpose, &attempt.file) {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let name = if attempt.plain.by_level { format!("{name}#{}", engine.lessons.tasks.level.0) } else { name.into_owned() };
            count(name, *won, loops as f32 / LOOPS, medal(task, loops as f32 / LOOPS).0);
        }
        attempt.phase = end;
    } else if let Some(mission) = mission.filter(|_| set_off) {
        attempt.checkpoint = Some((at, Run { looked: false, ..run.clone() }));
        run.scene = if mission.by_itself {
            super::missions::scene_of(mission, task.you, |player| Some((heroes.get(usize::from(player)).copied().flatten()?.at, engine.lessons.match_.names[usize::from(player)].clone())))
        } else {
            mission.scene.clone()
        };
        let is_shown = !run.scene.is_empty();
        if is_shown || mission.countdown > 0 {
            run.stage = if is_shown { Progress::Shown(Instant::now()) } else { Progress::Counted(Instant::now()) };
            commands.push(Command::Pause);
        } else {
            goes = true;
        }
    }
    for kind in std::mem::take(&mut run.away) {
        commands.extend(seen.units.iter().filter(|unit| seen.kinds.get(&unit.kind) == Some(&kind)).map(|unit| Command::Remove(unit.tag)));
    }
    if engine.lessons.tasks.model {
        // what stands on the ground now is what he goes for
        let to = match (model_of(&attempt.plain, attempt.file.as_ref()).as_deref(), you) {
            (Some("zone"), _) => zones(task, run).first().map(|[x, y, _]| ([*x, *y], false)),
            (Some("units"), Some(you)) => {
                let far = |at: [f32; 2]| (at[0] - you.at[0]).hypot(at[1] - you.at[1]);
                seen.units.iter().filter(|unit| unit.alive && unit.player == 12).map(|unit| (unit.at, true)).min_by(|a, b| far(a.0).total_cmp(&far(b.0)))
            }
            _ => None,
        };
        // of those he is to keep alive the one who has the least left
        if let Some(button) = model_of(&attempt.plain, attempt.file.as_ref()).as_deref().and_then(|how| how.strip_prefix("heals ")) {
            let left = |player: &u8| heroes[usize::from(*player)].map(|hero| (*player, hero.life / hero.life_max.max(1.0)));
            let weakest = task.guard.iter().filter_map(left).min_by(|a, b| a.1.total_cmp(&b.1)).map(|one| [f32::from(one.0), 0.0]);
            if let Some(one) = weakest.filter(|one| engine.lessons.tasks.model_at.is_none_or(|(was, _)| was != *one)) {
                engine.lessons.tasks.model_at = Some((one, at));
                commands.push(Command::Behave { player: task.you, how: format!("stand; cast {} 0.5 100 12 {button}; fresh 0", one[0]) });
            }
        }
        // the same, but he steps out of what flies at him on the way
        if model_of(&attempt.plain, attempt.file.as_ref()).as_deref() == Some("zone dodge") {
            if let Some([x, y, _]) = zones(task, run).first().copied().filter(|[x, y, _]| engine.lessons.tasks.model_at.is_none_or(|(was, _)| was != [*x, *y])) {
                engine.lessons.tasks.model_at = Some(([x, y], at));
                commands.push(Command::Behave { player: task.you, how: format!("wander {x} {y} 1; dodge 100 1") });
            }
        }
        let is_said = |to: [f32; 2]| engine.lessons.tasks.model_at.is_some_and(|(was, when)| was == to && at < when + 32);
        if let (Some((to, attack)), Some(you)) = (to.filter(|to| !is_said(to.0)), you) {
            engine.lessons.tasks.model_at = Some((to, at));
            commands.push(Command::Order { units: vec![you.tag], ability: if attack { "attack".to_owned() } else { String::new() }, index: 0, target: Target::Point(to), queued: false });
        }
    }
    let films = matches!(run.stage, Progress::Shown(_));
    let is_new = was_on != run.going.on.iter().map(|one| one.0).collect::<Vec<_>>() || was != (run.stage, run.mission, run.whole.reached.clone(), run.part.reached.clone());
    let (keys, zones) = (keys(task, run), zones(task, run));
    engine.lessons.tasks.attempt = Some(attempt);
    commands.into_iter().for_each(|command| in_turn(engine, command));
    if films {
        begin_the_scene(engine);
    }
    if goes {
        begins(engine);
    } else if is_new {
        engine_keys::of_a_scenario(&keys);
        engine.lessons.marks.show_goals(&zones);
    }
}
struct Eyes<'a> {
    comes: &'a dyn Fn(&When, &Part, &str) -> bool,
    judges: &'a dyn Fn(&[Goal], u32, &mut Part) -> Option<bool>,
    at: u32,
}
impl Sight for Eyes<'_> {
    fn comes(&self, when: &When, part: &Part, node: u32) -> bool {
        (self.comes)(when, part, &format!("p{node}"))
    }
    fn judges(&self, goals: &[Goal], seconds: u32, part: &mut Part) -> Option<bool> {
        (self.judges)(goals, seconds, part)
    }
    fn begins(&self, goals: &[Goal]) -> Part {
        Part::new(goals, &[], self.at)
    }
    fn why(&self, goals: &[Goal], part: &Part) -> String {
        part.why(goals).to_owned()
    }
}
type Seen = hots_play::play::surface::look::Unit;
/// Whose unit has to be there for it.
fn about(does: &Does) -> Option<u8> {
    match does {
        Does::Vitals { player, .. } | Does::Go { player, .. } | Does::Animate { player, .. } | Does::Effect { player, .. } | Does::Cooldown { player, .. } | Does::Charges { player, .. } => Some(*player),
        _ => None,
    }
}
fn off_the_mount(unit: u32) -> Command {
    Command::Buff { unit, name: "Mounted".to_owned(), by: 0, count: 0, lasts: 0.0 }
}
fn act(does: &Does, task: &Scenario, at: u32, run: &mut Run, heroes: &[Option<Seen>; 11], commands: &mut Vec<Command>) {
    let (you, left) = (task.you, run.left);
    let unit = |player: u8| heroes[usize::from(player)].filter(|hero| hero.tag != left[usize::from(player)]);
    let mark = |player: u8, name: &str, on: bool| Command::Mark { player, name: name.to_owned(), on };
    if about(does).is_some_and(|player| unit(player).is_none()) {
        return run.late.push((does.clone(), at + 3 * LOOPS as u32));
    }
    let mut somewhere = |to: &[f32; 2], spread: f32| {
        run.rolls += 1;
        chance::beside(*to, spread, run.dice, run.rolls.wrapping_mul(0x9e37_79b1) ^ at)
    };
    match does {
        Does::Say { text, seconds } => run.says = Some((text.clone(), at + (seconds.max(1.0) * LOOPS) as u32)),
        Does::Units { kind, player, count, at: to, attack, spread } => {
            let to = somewhere(to, *spread);
            run.made_at = at;
            for k in 0..(*count).min(MOST_UNITS) {
                // rows of five about the place
                let (row, column) = (f32::from(k / 5), f32::from(k % 5) - f32::from((count - 1).min(4)) / 2.0);
                commands.push(Command::Unit { kind: kind.clone(), player: *player, at: [to[0] + column * 1.2, to[1] - row * 1.2] });
                run.coming.push_back((kind.clone(), *attack));
            }
        }
        Does::Waves { on } => commands.push(Command::Waves(*on)),
        Does::Vitals { player, life, energy } => {
            if let Some(hero) = unit(*player) {
                commands.push(Command::Vitals { unit: hero.tag, life: (hero.life_max * life / 100.0).max(1.0), energy: hero.energy_max * energy / 100.0 });
            }
        }
        Does::Refresh { player } => commands.push(Command::Refresh { player: *player }),
        Does::Quests { player } => commands.push(Command::Stacks { player: *player, quest: String::new(), count: 0 }),
        Does::Ai { player, .. } | Does::Hunt { player, .. } if *player == you => {}
        Does::Ai { player, on, difficulty } => commands.extend([mark(*player, HUNTERS, false), Command::Ai { player: *player, on: *on, difficulty: *difficulty }]),
        Does::Hunt { player, prey, difficulty } => commands.extend([Command::Ai { player: *player, on: true, difficulty: *difficulty }, mark(*prey, PREY, true), mark(*player, HUNTERS, true)]),
        Does::Bring { player, to, spread } => {
            let to = somewhere(to, *spread);
            // looking at the pupil
            let facing = unit(you).map_or(270.0, |you| (you.at[1] - to[1]).atan2(you.at[0] - to[0]).to_degrees().rem_euclid(360.0));
            match unit(*player) {
                Some(hero) if run.usual[usize::from(*player)].is_none_or(|kind| kind == u32::from(hero.kind)) => commands.extend([
                    // what he holds he lets go
                    Command::Order { units: vec![hero.tag], ability: "stop".to_owned(), index: 0, target: Target::None, queued: false },
                    Command::Refresh { player: *player },
                    Command::Move { unit: hero.tag, at: to, facing },
                ]),
                // he has died, or is not himself: he comes anew, as the placement has him
                other => {
                    run.left[usize::from(*player)] = other.map_or(0, |hero| hero.tag);
                    if super::trainings::is_the_arena(&task.ground) {
                        run.afoot.push((*player, at + 2 * LOOPS as u32));
                    }
                    commands.extend(task.place.iter().filter_map(|line| hots_play::play::live::read(line).ok()).find_map(|line| match line {
                    Command::Hero { player: one, hero, level, talents, .. } if one == *player => Some(Command::Hero { player: one, hero, at: to, level, talents }),
                    _ => None,
                }))
                }
            }
        }
        Does::Go { player, to, attack, spread } => {
            let to = somewhere(to, *spread);
            if let Some(hero) = unit(*player) {
                commands.push(Command::Order { units: vec![hero.tag], ability: if *attack { "attack".to_owned() } else { String::new() }, index: 0, target: Target::Point(to), queued: false });
            }
        }
        Does::Animate { player, name } => commands.extend(unit(*player).map(|hero| Command::Animate { unit: hero.tag, name: name.clone() })),
        // his part of a combo: the model does it, the pupil is only watched
        Does::Behave { player, habit } if *player == you && habit.judge.is_some() => {
            run.played = wombo::Played::default();
            let how = if run.model { super::habit::Habit { judge: None, ..habit.clone() } } else { habit.clone() };
            commands.push(Command::Behave { player: you, how: how.line() });
        }
        Does::Behave { player, .. } | Does::Free { player } if *player == you => {}
        Does::Behave { player, habit } => commands.extend([mark(*player, HUNTERS, false), Command::Behave { player: *player, how: habit.line() }]),
        Does::Free { player } => commands.push(Command::Behave { player: *player, how: String::new() }),
        Does::Away { kind } => run.away.push(kind.clone()),
        Does::Level { player, level } => commands.push(Command::Level { player: *player, level: (*level).clamp(1, 30) }),
        Does::Effect { player, name, how, by, seconds } => commands.extend(unit(*player).map(|hero| match how {
            How::Put => Command::Buff { unit: hero.tag, name: name.clone(), by: *by, count: 1, lasts: *seconds },
            How::Take => Command::Buff { unit: hero.tag, name: name.clone(), by: 0, count: 0, lasts: 0.0 },
            How::Strike => Command::Strike { unit: hero.tag, effect: name.clone(), by: *by },
        })),
        Does::Cooldown { player, slot, seconds } => commands.push(Command::Slot { player: *player, slot: slot.clone(), left: seconds.max(0.0), charges: -1 }),
        Does::Charges { player, slot, left } => commands.push(Command::Slot { player: *player, slot: slot.clone(), left: -1.0, charges: i32::from(*left) }),
        Does::Talent { player, talent, on } => commands.push(Command::Talent { player: *player, talent: talent.clone(), on: *on }),
        Does::Speed { speed } => commands.push(Command::Speed(f64::from(speed.clamp(0.25, 8.0)))),
    }
}
/// The camera while a mission is shown (engine_camera.rs).
pub fn filmed(engine: &mut Engine) -> Option<View> {
    if engine.lessons.builder.open && !engine.lessons.tasks.is_on() {
        return builder::filmed(engine);
    }
    let attempt = engine.lessons.tasks.attempt.as_ref().filter(|attempt| attempt.phase == Phase::Going)?;
    let Progress::Shown(since) = attempt.run.stage else { return None };
    let (_, seen) = story::seen_at(&attempt.run.scene, since.elapsed().as_secs_f64())?;
    Some(view_of(engine, seen))
}
pub fn view_of(engine: &Engine, seen: story::Seen) -> View {
    let now = engine.shared.talk.cameras().shown.view();
    View {
        at: seen.at.map(|x| x as f32),
        follow: None,
        person: None,
        yaw: seen.turn.to_radians() as f32,
        pitch: seen.steep.to_radians() as f32,
        distance: seen.distance as f32,
        fov: seen.lens.to_radians() as f32,
        ..now
    }
}
const MOST_UNITS: u8 = 30;

// ---- how often it was tried
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub tries: u32,
    pub wins: u32,
    /// Seconds of the quickest one.
    pub best: Option<f32>,
    /// The best there was: 1 done, 2 silver, 3 gold.
    #[serde(default)]
    pub medal: u8,
}
fn scores_file() -> PathBuf {
    scenario::folder().join("results.json")
}
/// By the name of the scenario's file.
pub fn scores() -> BTreeMap<String, Score> {
    std::fs::read_to_string(scores_file()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}
fn count(name: String, won: bool, seconds: f32, medal: u8) {
    let mut all = scores();
    let score = all.entry(name).or_default();
    score.tries += 1;
    if won {
        score.wins += 1;
        score.medal = score.medal.max(medal);
        score.best = Some(score.best.map_or(seconds, |best| best.min(seconds)));
    }
    let _ = std::fs::create_dir_all(scenario::folder()).and_then(|()| std::fs::write(scores_file(), serde_json::to_string_pretty(&all).unwrap_or_default()));
}

// ---- in the picture
/// The kind's word in the client, or its name in the data.
pub fn called(kind: &str) -> String {
    crate::engine_console::THINGS.iter().flat_map(|(_, all)| all.iter()).find(|(_, one)| *one == kind).map_or_else(|| kind.to_owned(), |(label, _)| (*label).to_owned())
}
pub fn goal_words(goal: &Goal, seconds: u32, name: impl Fn(u8) -> String) -> String {
    match goal {
        Goal::Kill { player: 0 } => "Победить всех героев врага".to_owned(),
        Goal::Kill { player } => format!("Убить: {}", name(*player)),
        Goal::Destroy { kind, .. } => format!("Уничтожить: {}", called(kind)),
        Goal::Survive => format!("Продержаться {seconds} с"),
        Goal::Slay { count: 1 } => "Убить любого героя врага".to_owned(),
        Goal::Slay { count } => format!("Убить героев врага: {count}"),
        Goal::Reach { .. } => "Дойти до зоны".to_owned(),
        Goal::Dodge { player: 0, count } => format!("Увернуться от способностей: {count}"),
        Goal::Dodge { player, count } => format!("Увернуться: {}, раз: {count}", name(*player)),
        Goal::Land { player: 0, count } => format!("Попасть способностями: {count}"),
        Goal::Land { player, count } => format!("Попасть способностями в героя {}: {count}", name(*player)),
        Goal::Stay { player, seconds, .. } => format!("Быть рядом с героем {} {seconds:.0} с", name(*player)),
        Goal::Hold { seconds, .. } => format!("Простоять в зоне {seconds:.0} с"),
        Goal::Deal { player: 0, amount } => format!("Нанести героям врага {amount:.0} урона"),
        Goal::Deal { player, amount } => format!("Нанести {amount:.0} урона: {}", name(*player)),
        Goal::Heal { player: 0, amount } => format!("Вылечить своих на {amount:.0}"),
        Goal::Heal { player, amount } => format!("Вылечить на {amount:.0}: {}", name(*player)),
        Goal::Spare { player: 0, amount } => format!("Получить от героев не больше {amount:.0} урона"),
        Goal::Spare { player, amount } => format!("Получить не больше {amount:.0} урона: {}", name(*player)),
        Goal::Combo { count: 1 } => "Сыграть свою роль вовремя".to_owned(),
        Goal::Combo { count } => format!("Сыграть свою роль вовремя, раз: {count}"),
    }
}
/// How well it was done and the word for it, when the scenario asks for quickness; else done is done.
pub fn medal(task: &Scenario, seconds: f32) -> (u8, &'static str) {
    match task.medals {
        [best, _] if best > 0.0 && seconds <= best => (3, ": золото"),
        [_, good] if good > 0.0 && seconds <= good => (2, ": серебро"),
        [best, good] if best > 0.0 || good > 0.0 => (1, ": бронза"),
        _ => (3, ""),
    }
}
pub fn mission_title(task: &Scenario, k: usize) -> String {
    match task.missions.get(k) {
        Some(mission) if !mission.title.trim().is_empty() => mission.title.clone(),
        _ => format!("Задание {}", k + 1),
    }
}
/// What has to happen before the mission begins; nothing: it comes by itself.
fn awaited(when: &When, name: impl Fn(u8) -> String) -> Option<String> {
    Some(match when {
        When::Time { seconds } if *seconds <= 0.0 => return None,
        When::Time { .. } | When::Between { .. } => "Приготовьтесь".to_owned(),
        When::Key { combo } => format!("Нажмите {}", engine_keys::label_of_combo(combo)),
        When::Enter { .. } => "Войдите в отмеченную зону".to_owned(),
        When::Death { player } => format!("Должен погибнуть: {}", name(*player)),
        When::Struck { player, .. } => format!("По вам должен попасть: {}", name(*player)),
        When::Missed { player, .. } => format!("Увернитесь: {}", name(*player)),
        When::Landed { player, .. } => format!("Попадите: {}", name(*player)),
        When::Gone { kind, .. } => format!("Уничтожьте: {}", called(kind)),
        When::Weak { player, percent } => format!("{}: здоровья меньше {percent:.0} %", name(*player)),
    })
}
/// One goal with its sign, and how far it is.
fn goal_line(ui: &mut egui::Ui, goal: &Goal, seconds: u32, won: bool, part: Option<(&Part, u32, u8)>, name: impl Fn(u8) -> String, k: usize) {
    let p = kit::pal(ui);
    let done = won || part.is_some_and(|(part, ..)| part.reached.get(k).copied().unwrap_or(false));
    let so_much = |so_far: f32, amount: f32| (format!("{so_far:.0} из {amount:.0}"), so_far / amount.max(1.0));
    // how much of it is there: words, and a share
    let far = part.filter(|_| !done).and_then(|(part, loops, you)| match goal {
        Goal::Hold { seconds, .. } => Some((format!("{:.1} из {seconds:.0} с", part.held[k] as f32 / LOOPS), part.held[k] as f32 / LOOPS / seconds.max(0.1))),
        Goal::Survive => Some((format!("{:.0} из {seconds} с", (loops as f32 / LOOPS).min(seconds as f32)), loops as f32 / LOOPS / seconds.max(1) as f32)),
        Goal::Stay { seconds, .. } => Some((format!("{:.1} из {seconds:.0} с", part.held[k] as f32 / LOOPS), part.held[k] as f32 / LOOPS / seconds.max(0.1))),
        Goal::Dodge { player, count } => { let so_far = Part::of(&part.missed, *player); Some((format!("{so_far} из {count}"), so_far as f32 / (*count).max(1) as f32)) }
        Goal::Land { player, count } => { let so_far = Part::of(&part.landed, *player); Some((format!("{so_far} из {count}"), so_far as f32 / (*count).max(1) as f32)) }
        Goal::Deal { player, amount } => Some(so_much(Part::sum(&part.dealt, *player), *amount)),
        Goal::Heal { player, amount } => Some(so_much(Part::sum(&part.healed, *player), *amount)),
        Goal::Spare { player, amount } => Some(so_much(Part::sum(&part.taken, *player), *amount)),
        Goal::Combo { count } if *count > 1 => Some((format!("{} из {count}", part.combos), part.combos as f32 / *count as f32)),
        Goal::Slay { count } if *count > 1 => Some((format!("{} из {count}", part.slain(you)), part.slain(you) as f32 / f32::from(*count))),
        _ => None,
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(if done { icons::CHECK_CIRCLE } else { icons::CIRCLE }).size(15.0).color(if done { p.success } else { p.text_tertiary }));
        ui.label(RichText::new(goal_words(goal, seconds, name)).size(13.0).color(if done { p.text_secondary } else { p.text }));
        if let Some((words, share)) = far {
            let (bar, _) = ui.allocate_exact_size(Vec2::new(90.0, 6.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, 3.0, p.stroke);
            let color = if matches!(goal, Goal::Spare { .. }) { p.danger } else { p.accent };
            ui.painter().rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * share.clamp(0.0, 1.0), bar.height())), 3.0, color);
            ui.label(RichText::new(words).size(12.0).color(p.text_secondary));
        }
    });
}
/// What is to be done, and how it goes; under the portraits.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, whole: Rect, size: Vec2) {
    let Some(attempt) = &engine.lessons.tasks.attempt else {
        return waiting(ui, engine, whole);
    };
    if attempt.purpose == Purpose::Edit {
        card(ui, whole, 60.0, |ui| {
            ui.label(RichText::new("Расставляю…").size(14.0));
        });
        return;
    }
    let below = engine.shared.talk.layout().portraits / size.y * whole.height();
    let (task, phase, from, purpose) = (attempt.task.clone(), attempt.phase.clone(), attempt.from, attempt.purpose);
    let (abilities, says, run) = (attempt.run.abilities, attempt.run.says.clone(), attempt.run.clone());
    let can_go_back = attempt.checkpoint.is_some() && run.mission > 0;
    let levels = has_levels(attempt);
    let level = engine.lessons.tasks.level.0;
    let mut wanted_level = level;
    let names = engine.lessons.match_.names.clone();
    let at = now(engine).unwrap_or(from);
    let loops = at.saturating_sub(from);
    let p = kit::pal(ui);
    if phase == Phase::Going {
        if let Some(mission) = task.missions.get(run.mission) {
            let is_over = match run.stage {
                Progress::Shown(since) => shown(ui, whole, &run.scene, since),
                Progress::Counted(since) => counted(ui, whole, &task, run.mission, since, &names),
                _ => None,
            };
            if let Some(attempt) = engine.lessons.tasks.attempt.as_mut().filter(|_| is_over == Some(true)) {
                // all of it, so that the next look finds it over
                let long = |seconds: f64| Instant::now().checked_sub(std::time::Duration::from_secs_f64(seconds)).unwrap_or_else(Instant::now);
                attempt.run.stage = match run.stage {
                    Progress::Shown(_) => Progress::Shown(long(story::length(&run.scene) + 0.1)),
                    _ => Progress::Counted(long(f64::from(mission.countdown) + 0.1)),
                };
            }
            if is_over.is_some() {
                return;
            }
        }
    }
    let (mut begin, mut anew, mut away, mut from_here) = (false, false, false, false);
    // under the score, which the picture has at this height
    let card = card(ui, whole, (below + 8.0).max(whole.height() * 0.065), |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.set_max_width(430.0);
                ui.label(kit::semibold(&task.title, 15.0).color(p.text));
                if !task.note.trim().is_empty() && matches!(phase, Phase::Ready | Phase::Gates | Phase::Placing(_) | Phase::Settling) {
                    ui.add(egui::Label::new(RichText::new(&task.note).size(13.0).color(p.text)).wrap());
                }
                let name = |player: u8| names[usize::from(player)].clone();
                let won = matches!(phase, Phase::Over { won: true, .. });
                let is_going = matches!(phase, Phase::Going | Phase::Over { .. });
                for (k, goal) in task.goals.iter().enumerate() {
                    goal_line(ui, goal, task.seconds, won, is_going.then_some((&run.whole, loops, task.you)), name, k);
                }
                missions(ui, &task, &run, is_going, won, at, name);
                for title in &run.tasks_done {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icons::CHECK_CIRCLE).size(15.0).color(p.success));
                        ui.label(RichText::new(title).size(13.0).color(p.text_secondary));
                    });
                }
                for (id, part) in &run.going.on {
                    if let Some(Act::Task { title, goals, seconds }) = task.plan.node(*id).map(|node| &node.what) {
                        ui.label(kit::semibold(title, 13.5).color(p.text));
                        for (i, goal) in goals.iter().enumerate() {
                            goal_line(ui, goal, *seconds, false, Some((part, at.saturating_sub(part.from), task.you)), name, i);
                        }
                    }
                }
                let guard: Vec<String> = task.guard.iter().map(|player| names[usize::from(*player)].clone()).collect();
                let mut within = Vec::new();
                if task.seconds > 0 && !task.goals.contains(&Goal::Survive) {
                    within.push(format!("за {} с", task.seconds));
                }
                if task.hits > 0 {
                    within.push(format!("по вам попали {} из {}", Part::of(&run.whole.struck, 0), task.hits));
                }
                if task.lost > 0 {
                    within.push(run.pace.words(task.lost));
                }
                for (player, percent) in &task.healthy {
                    within.push(format!("{}: не меньше {percent:.0} % здоровья", names[usize::from(*player)]));
                }
                if task.abilities > 0 {
                    within.push(format!("способностей {abilities} из {}", task.abilities));
                }
                if !guard.is_empty() {
                    within.push(format!("уберечь: {}", guard.join(", ")));
                }
                for step in task.steps.iter().chain(task.missions.get(run.mission).into_iter().filter(|_| run.stage == Progress::Goes).flat_map(|mission| &mission.steps)) {
                    if let When::Key { combo } = &step.when {
                        within.push(format!("{}: {}", engine_keys::label_of_combo(combo), super::fields::does_word(&step.does).to_lowercase()));
                    }
                }
                if !within.is_empty() {
                    ui.add(egui::Label::new(RichText::new(within.join(" · ")).size(12.5).color(p.text_secondary)).wrap());
                }
                if task.lost > 0 && run.pace.waits > 0 && matches!(phase, Phase::Over { .. }) {
                    ui.add(egui::Label::new(RichText::new(run.pace.why()).size(12.5).color(p.text_secondary)).wrap());
                }
                if levels && matches!(phase, Phase::Ready | Phase::Over { .. }) {
                    ui.add_space(4.0);
                    let [a, b, c, d] = super::fields::LEVELS;
                    kit::segmented(ui, "training-level", &mut wanted_level, &[(0, a, None), (1, b, None), (2, c, None), (3, d, None)]);
                }
            });
            match &phase {
                Phase::Gates | Phase::Placing(_) | Phase::Settling => {
                    ui.label(RichText::new("Расставляю…").size(13.5).color(p.text));
                }
                Phase::Ready => begin = kit::button(ui, Some(icons::PLAY), "Начать", true).clicked(),
                Phase::Going => {
                    // the mission's own time, when it has one
                    let (limit, loops) = task.missions.get(run.mission).filter(|mission| run.stage == Progress::Goes && mission.seconds > 0).map_or((task.seconds, loops), |mission| (mission.seconds, at.saturating_sub(run.part.from)));
                    let seconds = loops as f32 / LOOPS;
                    let left = if limit > 0 { (limit as f32 - seconds).max(0.0) } else { seconds };
                    let color = if limit > 0 && left < 5.0 { p.danger } else { p.text };
                    ui.label(kit::semibold(format!("{left:.1} с"), 18.0).color(color));
                }
                Phase::Over { won, loops, why } => {
                    let (text, color) = if *won { (format!("Решено за {:.1} с{}", *loops as f32 / LOOPS, medal(&task, *loops as f32 / LOOPS).1), p.success) } else { (format!("Не решено: {why}"), p.danger) };
                    ui.add(egui::Label::new(kit::semibold(text, 15.0).color(color)).wrap());
                }
            }
            if can_go_back && matches!(phase, Phase::Over { won: false, .. }) {
                from_here = kit::button(ui, Some(icons::ARROW_U_UP_LEFT), "С этого задания", true).clicked();
            }
            if matches!(phase, Phase::Going | Phase::Over { .. }) {
                anew = kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Заново", matches!(phase, Phase::Over { .. }) && !(can_go_back && matches!(phase, Phase::Over { won: false, .. }))).clicked();
            }
            if levels && matches!(phase, Phase::Over { won: true, .. }) && level < 3 && kit::button(ui, Some(icons::ARROW_FAT_UP), "Сложнее", true).clicked() {
                wanted_level = level + 1;
            }
            away = if purpose == Purpose::Try { kit::button(ui, Some(icons::PENCIL_SIMPLE), "К правке", false).clicked() } else { kit::icon_button(ui, icons::X, false, true, "Закончить", None).clicked() };
        });
    });
    if phase == Phase::Going && !task.beats.is_empty() {
        wombo::beside(ui, whole, &task, &run.played, &names, at);
    }
    let says_nothing = says.is_none();
    if let Some((text, _)) = says {
        banner(ui, whole, card.bottom() + 12.0, |ui| drop(ui.add(egui::Label::new(kit::semibold(text, 20.0).color(p.text)).wrap())));
    }
    if let Some((title, _)) = run.praise.as_ref().filter(|_| says_nothing) {
        banner(ui, whole, card.bottom() + 12.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::CHECK_CIRCLE).size(26.0).color(p.success));
                ui.label(kit::semibold(format!("Выполнено: {title}"), 20.0).color(p.text));
            });
        });
    }
    if wanted_level != level {
        at_the_level(engine, wanted_level);
    } else if begin {
        engine.send(Command::Play);
    } else if from_here {
        from_the_mission(engine);
    } else if anew {
        once_more(engine);
    } else if away {
        leave(engine);
    }
}
/// Something said in the middle of the picture, so far down.
/// What is told in the middle, from this height down.
fn banner(ui: &egui::Ui, whole: Rect, top: f32, inside: impl FnOnce(&mut egui::Ui)) {
    let p = kit::pal(ui);
    egui::Area::new(egui::Id::new("scenario says")).order(egui::Order::Middle).pivot(Align2::CENTER_TOP).fixed_pos(egui::pos2(whole.center().x, top)).interactable(false).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(22, 14)).show(ui, |ui| {
            ui.set_max_width(560.0);
            inside(ui);
        });
    });
}
/// The missions as a list: those done, the one that goes on with its goals, those to come.
fn missions(ui: &mut egui::Ui, task: &Scenario, run: &Run, is_going: bool, won: bool, at: u32, name: impl Fn(u8) -> String + Copy) {
    let p = kit::pal(ui);
    if task.missions.is_empty() {
        return;
    }
    ui.spacing_mut().interact_size.y = 18.0; // lines, not buttons
    let done = if won { task.missions.len() } else { run.mission };
    ui.add_space(2.0);
    ui.label(RichText::new(format!("Выполнено заданий: {done} из {}", task.missions.len())).size(12.0).color(p.text_secondary));
    for (k, mission) in task.missions.iter().enumerate() {
        let is_now = k == done && is_going;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (sign, color) = if k < done { (icons::CHECK_CIRCLE, p.success) } else if is_now { (icons::CARET_CIRCLE_RIGHT, p.accent) } else { (icons::CIRCLE, p.text_tertiary) };
            ui.label(RichText::new(sign).size(15.0).color(color));
            let title = mission_title(task, k);
            ui.label(if is_now { kit::semibold(title, 13.5).color(p.text) } else { RichText::new(title).size(13.0).color(p.text_secondary) });
            if let Some(words) = awaited(&mission.starts, name).filter(|_| is_now && run.stage == Progress::Waits) {
                ui.label(RichText::new(words).size(12.5).color(p.gold));
            }
        });
        if is_now && run.stage != Progress::Waits {
            ui.indent(("mission goals", k), |ui| for (i, goal) in mission.goals.iter().enumerate() {
                goal_line(ui, goal, mission.seconds, false, Some((&run.part, at.saturating_sub(run.part.from), task.you)), name, i);
            });
        }
    }
}
/// The scene of a mission: the bars of a film and what is told. Some(true): the user has seen enough.
pub fn shown(ui: &egui::Ui, whole: Rect, shots: &[Shot], since: Instant) -> Option<bool> {
    let seconds = since.elapsed().as_secs_f64();
    let (k, _) = story::seen_at(shots, seconds)?;
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("mission film"))).with_clip_rect(whole);
    let bar = whole.height() * 0.09;
    painter.rect_filled(Rect::from_min_size(whole.min, Vec2::new(whole.width(), bar)), 0.0, egui::Color32::BLACK);
    painter.rect_filled(Rect::from_min_max(egui::pos2(whole.left(), whole.bottom() - bar), whole.max), 0.0, egui::Color32::BLACK);
    let text = &shots[k].text;
    if !text.is_empty() {
        let galley = painter.layout(text.clone(), egui::FontId::proportional((whole.height() / 32.0).clamp(18.0, 34.0)), egui::Color32::WHITE, whole.width() * 0.72);
        let at = Align2::CENTER_BOTTOM.anchor_size(egui::pos2(whole.center().x, whole.bottom() - bar - 18.0), galley.size());
        painter.rect_filled(at.expand2(Vec2::new(18.0, 10.0)), 10.0, egui::Color32::from_black_alpha(170));
        painter.galley(at.min, galley, egui::Color32::WHITE);
    }
    let mut is_over = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space) || input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    egui::Area::new(egui::Id::new("mission film skip")).order(egui::Order::Foreground).pivot(Align2::LEFT_CENTER).fixed_pos(egui::pos2(whole.left() + 14.0, whole.top() + bar / 2.0)).show(ui.ctx(), |ui| {
        is_over |= kit::button(ui, Some(icons::SKIP_FORWARD), "Пропустить  Пробел", false).clicked();
    });
    ui.ctx().request_repaint();
    Some(is_over)
}
/// The seconds before a mission, large, and what is to be done.
fn counted(ui: &egui::Ui, whole: Rect, task: &Scenario, k: usize, since: Instant, names: &[String; 11]) -> Option<bool> {
    let mission = task.missions.get(k)?;
    let left = f32::from(mission.countdown) - since.elapsed().as_secs_f32();
    if left <= 0.0 {
        return None;
    }
    let p = kit::pal(ui);
    let mut is_over = false;
    egui::Area::new(egui::Id::new("mission count")).order(egui::Order::Middle).pivot(Align2::CENTER_CENTER).fixed_pos(whole.min + whole.size() * Vec2::new(0.5, 0.36)).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(34, 18)).show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(format!("Задание {} из {}", k + 1, task.missions.len())).size(13.0).color(p.text_secondary));
                ui.label(kit::semibold(mission_title(task, k), 24.0).color(p.text));
                if !mission.note.trim().is_empty() {
                    ui.add(egui::Label::new(RichText::new(&mission.note).size(14.5).color(p.text)).wrap());
                }
                for goal in &mission.goals {
                    ui.label(RichText::new(goal_words(goal, mission.seconds, |player| names[usize::from(player)].clone())).size(14.5).color(p.gold));
                }
                ui.label(kit::semibold(format!("{:.0}", left.ceil()), 72.0).color(p.accent));
                is_over = kit::button(ui, Some(icons::PLAY), "Начать сразу", false).clicked();
            });
        });
    });
    ui.ctx().request_repaint();
    Some(is_over)
}
fn waiting(ui: &egui::Ui, engine: &Engine, whole: Rect) {
    if let Some(wanted) = &engine.lessons.tasks.wanted {
        let words = format!("Открываю карту: {}", wanted.task.title);
        card(ui, whole, 60.0, |ui| drop(ui.label(RichText::new(words).size(14.0))));
    }
}
fn card(ui: &egui::Ui, whole: Rect, below: f32, inside: impl FnOnce(&mut egui::Ui)) -> Rect {
    let p = kit::pal(ui);
    let area = egui::Area::new(egui::Id::new("lesson task")).order(egui::Order::Middle).pivot(Align2::CENTER_TOP).fixed_pos(whole.center_top() + Vec2::new(0.0, below));
    area.show(ui.ctx(), |ui| drop(kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, inside))).response.rect
}

/// tasks [keep <you> kill|survive|reach <target> <seconds> <abilities> ai|still <title> | take FILE | start <title> | edit <title> | try | play | again | leave | build]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    let known = |title: &[&str]| {
        let title = title.join(" ");
        scenario::all().into_iter().find_map(|one| one.what.ok().filter(|what| what.title == title).map(|what| (what, one.file))).ok_or("no such scenario")
    };
    match words {
        ["keep", you, goal, target, seconds, abilities, ai, title @ ..] => {
            let number = |word: &str| word.parse::<u32>().map_err(|_| format!("{word}: a number"));
            let you = number(you)? as u8;
            let goal = match *goal {
                "kill" => Goal::Kill { player: number(target)? as u8 },
                "survive" => Goal::Survive,
                _ => Goal::Reach { zone: engine.lessons.marks.last_zone().ok_or("no zone is drawn")? },
            };
            let others = super::runs::heroes(engine).into_iter().map(|hero| hero.1).filter(|player| *player != you && *ai == "ai");
            let leaders = others.map(|player| Leader { player, difficulty: 13 }).collect();
            // what is being built, or else a new one on the open map
            let builder = &engine.lessons.builder;
            let of = if builder.open { builder.draft.clone() } else { Scenario { ground: field_of(engine).unwrap_or_default(), ..Default::default() } };
            let draft = Scenario { title: title.join(" "), you, goals: vec![goal], seconds: number(seconds)?, abilities: number(abilities)?, leaders, ..of };
            builder::take(engine, draft, None);
            builder::keep(engine);
        }
        ["take", file] => {
            let what = Scenario::read(&std::fs::read_to_string(file).map_err(|why| why.to_string())?)?;
            scenario::keep(&what, None)?;
        }
        ["start", title @ ..] => {
            let (what, file) = known(title)?;
            start(engine, what, Some(file), Purpose::Play);
        }
        ["edit", title @ ..] => {
            let (what, file) = known(title)?;
            start(engine, what, Some(file), Purpose::Edit);
        }
        ["try"] => builder::try_it(engine),
        ["build"] => builder::open(engine),
        ["tab", tab] => engine.lessons.builder.tab = tab.parse().map_err(|_| "0 to 3")?,
        ["mission", ref rest @ ..] => builder::told(engine, rest)?,
        // the scene and the count of the mission that is shown now
        ["skip"] => if let Some(attempt) = engine.lessons.tasks.attempt.as_mut().filter(|attempt| matches!(attempt.run.stage, Progress::Shown(_) | Progress::Counted(_))) {
            attempt.run.stage = Progress::Goes;
            let you = attempt.task.you;
            end_the_scene(engine, you);
            begins(engine);
            engine.send(Command::Play);
        },
        ["from"] => from_the_mission(engine),
        ["ready", id, ref hero @ ..] => {
            let one = super::missions::READY.iter().find(|one| one.id == *id).ok_or("no such ready one")?;
            start(engine, one.scenario(hero.first().unwrap_or(&one.hero)), None, Purpose::Play);
        }
        ["play"] => engine.send(Command::Play),
        ["training", id, level, hero @ ..] => {
            let one = Training::of(id).ok_or("no such training")?;
            let level = level.parse::<usize>().ok().filter(|level| *level < 4).ok_or("0 to 3")?;
            start_training(engine, one, hero.first().unwrap_or(&one.heroes[0]), level);
        }
        ["wombo", id, level, hero @ ..] => {
            let one = Wombo::of(id).ok_or("no such combo")?;
            let level = level.parse::<usize>().ok().filter(|level| *level < 4).ok_or("0 to 3")?;
            let hero = hero.first().map_or_else(|| one.roster[0].hero.clone(), |hero| (*hero).to_owned());
            if !one.roster.iter().any(|member| member.hero == hero) {
                return Err(format!("{hero} has no part in it"));
            }
            start_wombo(engine, one, &hero, level);
        }
        // the combos as another file has them, to try them without a new build
        ["wombos", file] => wombo::take(&std::fs::read_to_string(file).map_err(|why| why.to_string())?)?,
        ["level", level] => at_the_level(engine, level.parse::<usize>().ok().filter(|level| *level < 4).ok_or("0 to 3")?),
        ["model", "on"] => engine.lessons.tasks.model = true,
        ["model", "off"] => engine.lessons.tasks.model = false,
        // the model pupil: the user's own hero is led by a habit, to see that a training can be done
        ["model", ref how @ ..] => {
            let you = engine.lessons.tasks.attempt.as_ref().map_or(1, |attempt| attempt.task.you);
            in_turn(engine, Command::Behave { player: you, how: how.join(" ") });
        }
        ["key", combo] => engine_keys::press_of_a_scenario(combo),
        ["again"] => once_more(engine),
        ["leave"] => leave(engine),
        _ => return Err("tasks keep|take|start|edit|try|build|tab|play|again|leave".to_owned()),
    }
    Ok(())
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
