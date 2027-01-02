//! What helps to learn from a match, over the engine's picture: to enter a recording (enter.rs), its mistakes (errors.rs), and more, each
//! in its own file. The client calls the functions below; all that happens in the match is an order to the engine (play/live.rs).

pub mod builder;
pub mod chance;
mod checks;
pub mod choice;
pub mod course;
pub mod data;
mod delay;
mod drills;
mod duel;
pub mod enter;
mod errors;
mod facts;
mod guards;
mod guide;
pub mod habit;
mod hints;
mod fields;
mod library;
mod missions;
pub mod plan;
mod plan_view;
pub mod trainings;
mod repeats;
mod runs;
pub mod scenario;
mod steps;
mod story;
mod talent;
mod tape;
mod tasks;
mod timing;
pub mod wombo;

use crate::egui::{self, Pos2, Rect, Vec2};
use crate::engine_view::Engine;
use crate::ar::draw as marks;
use course::in_turn;
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::{live::{Command, Event, Target}, surface};
use std::path::PathBuf;

#[derive(Default)]
pub struct Lessons {
    pub match_: Match,
    course: course::Course,
    enter: enter::Enter,
    errors: errors::Errors,
    pub marks: marks::Marks,
    runs: Option<runs::Runs>,
    other: talent::Other,
    repeats: repeats::Repeats,
    delay: delay::Delay,
    tasks: tasks::Tasks,
    builder: builder::Builder,
    /// The example of how a training is made.
    coach: guide::Coach,
    duel: duel::Duel,
    drills: drills::Drills,
    timing: timing::Timing,
    pub choice: choice::Choices,
    /// Lines of the automation that wait until the match stands still.
    later: std::collections::VecDeque<String>,
    told: Vec<String>,
    told_to_come: Vec<std::thread::JoinHandle<Option<String>>>,
}
/// What all of them know about the open match.
#[derive(Default)]
pub struct Match {
    /// Its file, and the file of its loops.
    pub replay: PathBuf,
    pub stream: PathBuf,
    /// It was opened to be watched, not as a sandbox.
    pub recording: bool,
    /// The heroes' names in the game, by player.
    pub names: [String; 11],
    /// Pictures finished up to now can show the match as it was before it was opened or taken to another loop ...
    old_until: u64,
    /// ... and so can the first one after that: it was being made then.
    old_picture: Option<u64>,
}
/// A loop the match has reached: that of the picture shown. None while it goes to another one.
pub fn now(engine: &Engine) -> Option<u32> {
    let fresh = engine.seeking.is_none() && engine.lessons.match_.old_picture.is_some_and(|old| engine.picture_made() > old);
    engine.position().filter(|_| fresh).map(|at| at as u32)
}
/// Where the lessons keep their files.
fn folder() -> PathBuf {
    crate::places::local().join("engine-live/lessons")
}
/// A file for the engine to read or to write once, this client's own as the file of its loops is.
fn passing(engine: &Engine, name: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(folder());
    let of = engine.lessons.match_.stream.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    folder().join(format!("{of}_{name}.txt"))
}
/// The file of the loops, or one beside it when another client writes that one now.
fn free(engine: &Engine, stream: PathBuf) -> PathBuf {
    use std::os::windows::fs::OpenOptionsExt;
    let mine = &engine.lessons.match_.stream;
    if mine.parent() == stream.parent() && mine.file_name().is_some() {
        return mine.clone();
    }
    // The engine lets its file go for a moment whenever the match goes back, so its name is held by another one for as long as the client lives.
    static HELD: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);
    let whole = |file: &std::path::Path, make: bool| std::fs::OpenOptions::new().write(true).create(make).truncate(false).share_mode(0).open(file);
    let is_free = |file: &PathBuf| {
        let Ok(held) = whole(&file.with_extension("held"), true) else { return false };
        let is_free = !file.exists() || whole(file, false).is_ok();
        if is_free {
            *HELD.lock().unwrap_or_else(|error| error.into_inner()) = Some(held);
        }
        is_free
    };
    let others = (1..16).map(|k| stream.with_file_name(format!("match_{k}.hsim")));
    std::iter::once(stream.clone()).chain(others).find(is_free).unwrap_or(stream)
}

impl Lessons {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "recording": self.match_.recording, "old_picture": self.match_.old_picture, "stream": self.match_.stream.file_name().map(|name| name.to_string_lossy()), "course": self.course.report(), "told": self.told, "enter": self.enter.report(), "errors": self.errors.report(), "marks": self.marks.report(), "runs": self.runs.as_ref().map(runs::Runs::report),
            "talent": self.other.report(), "repeats": self.repeats.report(), "delay": self.delay.report(), "tasks": self.tasks.report(), "builder": self.builder.report(), "coach": self.coach.step(), "duel": self.duel.report(), "drills": self.drills.report(), "timing": self.timing.report(), "choice": self.choice.report() })
    }
}

/// What the engine has told, before the client itself takes it.
pub fn event(engine: &mut Engine, event: &Event) {
    match event {
        Event::Ready { .. } => {
            let (replay, stream) = (std::mem::take(&mut engine.lessons.match_.replay), std::mem::take(&mut engine.lessons.match_.stream));
            // the example has just been asked for, and this is its ground; another match ends it
            let coach = if engine.lessons.tasks.wanted.is_some() { std::mem::take(&mut engine.lessons.coach) } else { guide::Coach::default() };
            let tasks = tasks::opened(std::mem::take(&mut engine.lessons.tasks), engine.own_land);
            engine.lessons = Lessons { match_: Match { replay, stream, recording: !engine.sandbox, old_until: surface::now(), ..Default::default() }, tasks, marks: engine.lessons.marks.anew(), coach, ..Default::default() };
        }
        Event::Seeking { .. } | Event::State { .. } if engine.seeking.is_some() => {
            // the picture that is being made may still be the one before
            (engine.lessons.match_.old_until, engine.lessons.match_.old_picture) = (surface::now(), None);
        }
        Event::Error { code: "seek", .. } => engine.seeking = None,
        _ => {}
    }
    tasks::event(engine, event);
    course::event(engine, event);
    runs::event(engine, event);
    errors::event(engine, event);
    choice::event(engine, event);
}
/// The match goes another way than it was recorded: what the recording knows of these loops is not so any more.
pub fn has_left_the_recording(engine: &Engine) -> bool {
    engine.lessons.enter.inside.is_some() || engine.lessons.runs.is_some()
}
/// Something goes on that takes the match to other loops or gives orders by itself.
pub fn is_busy(engine: &Engine) -> bool {
    engine.lessons.runs.is_some() || engine.lessons.course.is_busy()
}
/// All of it is over: a match played with others has one time for all.
pub fn rest(engine: &mut Engine) {
    only(engine, None);
    engine.lessons.builder.open = false;
    engine.lessons.later.clear();
}
pub use tasks::{filmed, is_filmed};
pub use library::{automation as automation_of_scenarios, go_on as scenarios_go_on, page as scenarios, Library};
/// How far the way to a moment of the recording has come: how often the match was sent there, and since when it stands there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sought {
    times: u8,
    stands: Option<std::time::Instant>,
}
/// A moment of the open recording (analysis): the match stands there, or one plays `player` from there on. It is asked again until it is
/// done (true). A recording that has just opened begins to play by itself and may go on past the moment: then it is sent there once more.
pub fn show_moment(engine: &mut Engine, at: u32, place: Option<[f32; 2]>, player: Option<u8>, sought: &mut Sought) -> bool {
    const LONG: std::time::Duration = std::time::Duration::from_millis(400);
    let Some(shown) = now(engine) else {
        sought.stands = None;
        return false;
    };
    if sought.times > 0 && engine.playing {
        sought.stands = None;
        return false;
    }
    if sought.times > 0 && sought.stands.get_or_insert_with(std::time::Instant::now).elapsed() < LONG {
        return false;
    }
    if sought.times == 0 || shown != at && sought.times < 3 {
        *sought = Sought { times: sought.times + 1, stands: None };
        enter::back(engine);
        engine.send(Command::Pause);
        engine.send(Command::Seek(at));
        engine.look_at = place;
        return false;
    }
    if let Some(player) = player {
        if let Err(why) = enter::enter(engine, player, Some(at)) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
    true
}
/// A command on its way to the engine; None: it is kept here and goes later.
pub fn on_its_way(engine: &mut Engine, command: Command) -> Option<Command> {
    let command = match command {
        Command::Open { replay, stream } => {
            let stream = free(engine, stream);
            (engine.lessons.match_.replay, engine.lessons.match_.stream) = (replay.clone(), stream.clone());
            Command::Open { replay, stream }
        }
        command => command,
    };
    if engine.lessons.runs.is_some() && !matches!(command, Command::Open { .. } | Command::Close | Command::Speed(_) | Command::Size(..) | Command::Camera(_) | Command::Panels(_) | Command::Watch(_)) {
        return None; // the engine is busy with its own ways through the match
    }
    let command = enter::on_its_way(engine, command)?;
    tasks::on_its_way(engine, &command);
    builder::on_its_way(engine, &command);
    let command = delay::on_its_way(engine, command)?;
    in_turn(engine, command);
    None
}
/// Once a picture of the client's, as long as a match runs.
pub fn go_on(engine: &mut Engine) {
    let made = engine.picture_made();
    let match_ = &mut engine.lessons.match_;
    if match_.old_picture.is_none() && made > match_.old_until {
        match_.old_picture = Some(made);
    }
    course::go_on(engine);
    runs::go_on(engine);
    talent::go_on(engine);
    tasks::go_on(engine);
    builder::go_on(engine);
    timing::go_on(engine);
    drills::go_on(engine);
    errors::go_on(engine);
    choice::go_on(engine);
    if engine.lessons.runs.is_none() && !engine.lessons.course.is_busy() && now(engine).is_some() {
        if let Some(line) = engine.lessons.later.pop_front() {
            if let Err(why) = crate::engine_ui::automation(engine, &line) {
                engine.lessons.told.push(format!("{line}: {why}"));
            }
        }
    }
    let (done, rest) = std::mem::take(&mut engine.lessons.told_to_come).into_iter().partition(|told| told.is_finished());
    engine.lessons.told_to_come = rest;
    engine.lessons.told.extend(Vec::into_iter(done).filter_map(|told: std::thread::JoinHandle<_>| told.join().ok().flatten()));
}
/// Over the engine's picture, which lies at `whole` with `size` pixels. True: the pointer is taken, the world does not hear of it.
pub fn in_the_picture(ui: &mut egui::Ui, response: &egui::Response, engine: &mut Engine, whole: Rect, size: Vec2) -> bool {
    let taken = crate::ar::in_the_picture(ui, response, engine, whole, size);
    enter::in_the_picture(ui, engine, whole, size);
    tasks::in_the_picture(ui, engine, whole, size);
    builder::in_the_picture(ui, engine, whole);
    duel::in_the_picture(ui, engine, whole, size);
    drills::in_the_picture(ui, engine, whole, size);
    taken
}
/// Over the way through the match in the strip below: `rect` is the whole of `loops`.
pub fn on_the_way(ui: &mut egui::Ui, engine: &mut Engine, rect: Rect) {
    enter::on_the_way(ui, engine, rect);
    errors::on_the_way(ui, engine, rect);
    crate::ar::strip::on_the_way(ui, engine, rect);
    crate::ar::choices::on_the_way(ui, engine, rect);
}
/// Beside the other buttons of the strip, from right to left.
pub fn buttons(ui: &mut egui::Ui, engine: &mut Engine) {
    let menu = kit::icon_button(ui, icons::GRADUATION_CAP, false, true, "Разбор", None);
    egui::Popup::menu(&menu).width(250.0).show(|ui| {
        let recording = engine.lessons.match_.recording;
        if kit::menu_item(ui, icons::WARNING, "Ошибки матча", None, recording).clicked() {
            engine.lessons.errors.open = true;
        }
        if kit::menu_item(ui, icons::PUZZLE_PIECE, if recording { "Сценарий из этого момента" } else { "Сценарий из того, что на поле" }, None, true).clicked() {
            builder::open(engine);
        }
        if kit::menu_item(ui, icons::SWORD, "Запись противника", None, true).clicked() {
            engine.lessons.duel.open = true;
        }
        if kit::menu_item(ui, icons::BARBELL, "Тренажёры", None, true).clicked() {
            engine.lessons.drills.open = true;
        }
        if kit::menu_item(ui, icons::SCALES, "Другой талант", None, true).clicked() {
            engine.lessons.other.open = true;
        }
        if kit::menu_item(ui, icons::REPEAT, "Повторы боя с ИИ", None, true).clicked() {
            engine.lessons.repeats.open = true;
        }
        if kit::menu_item(ui, icons::TIMER, "Тайминги", None, true).clicked() {
            engine.lessons.timing.open = true;
        }
        if kit::menu_item(ui, icons::WIFI_MEDIUM, "Задержка сети", None, true).clicked() {
            engine.lessons.delay.open = true;
        }
    });

}
pub fn windows(context: &egui::Context, app: &mut NativeApp) {
    // in the sandbox another hero may have taken the player's place since
    if app.engine.as_ref().is_some_and(|engine| engine.sandbox && context.cumulative_pass_nr().is_multiple_of(32) || engine.lessons.match_.names[1..].iter().any(String::is_empty)) {
        for player in 1..=10u8 {
            let name = crate::engine_ui::hero(app, player.into()).map(|hero| hero.name);
            if let (Some(name), Some(engine)) = (name, &mut app.engine) {
                engine.lessons.match_.names[usize::from(player)] = name;
            }
        }
    }
    enter::window(context, app);
    errors::window(context, app);
    talent::window(context, app);
    repeats::window(context, app);
    delay::window(context, app);
    builder::window(context, app);
    library::guide_window(context, app);
    duel::window(context, app);
    drills::window(context, app);
    timing::window(context, app);
    crate::ar::panel::window(context, app);
    crate::ar::moment::window(context, app);
    crate::ar::meter::window(context, app);
    crate::ar::choices::window(context, app);
}
/// The ways through the match are over; the match goes back to where it stood.
fn done(engine: &mut Engine, runs: runs::Runs) {
    match runs.whose {
        runs::Whose::Talent => talent::done(engine, runs.from, runs.to, &runs.done),
        runs::Whose::Repeats => repeats::done(engine, &runs.done),
        runs::Whose::Timing => timing::done(engine, &runs.done),
        runs::Whose::Drill => drills::stood(engine, &runs.done),
        runs::Whose::Choice => choice::done(engine, &runs.done),
    }
}

/// The faces of the match's heroes, one side under the other; a press chooses. `by_ai`: under each of the others who leads it.
fn faces(ui: &mut egui::Ui, app: &mut NativeApp, chosen: &mut u8, by_ai: Option<&mut [bool; 11]>) {
    faces_of(ui, app, chosen, by_ai, &[1..=5, 6..=10]);
}
fn faces_of(ui: &mut egui::Ui, app: &mut NativeApp, chosen: &mut u8, mut by_ai: Option<&mut [bool; 11]>, sides: &[std::ops::RangeInclusive<u8>]) {
    let p = kit::pal(ui);
    for side in sides.iter().cloned() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for player in side {
                let Some(texture) = crate::engine_ui::picture(ui.ctx(), app, player.into(), false) else { continue };
                let name = app.engine.as_ref().map(|engine| engine.lessons.match_.names[usize::from(player)].clone()).unwrap_or_default();
                let (place, _) = ui.allocate_exact_size(Vec2::new(52.0, if by_ai.is_some() { 78.0 } else { 52.0 }), egui::Sense::hover());
                let rect = Rect::from_min_size(place.min, Vec2::splat(52.0));
                let response = ui.interact(rect, ui.id().with(("lesson face", player)), egui::Sense::click());
                if let Some(by_ai) = by_ai.as_deref_mut().filter(|_| *chosen != player) {
                    let ai = &mut by_ai[usize::from(player)];
                    let place = Rect::from_min_max(Pos2::new(place.left(), rect.bottom() + 3.0), place.max);
                    let switch = ui.interact(place, ui.id().with(("lesson leader", player)), egui::Sense::click());
                    let color = if switch.hovered() { p.text } else { p.text_secondary };
                    ui.painter().text(place.center(), egui::Align2::CENTER_CENTER, if *ai { icons::ROBOT } else { icons::FILM_STRIP }, egui::FontId::proportional(17.0), color);
                    if kit::tip(switch, if *ai { "Ведёт ИИ игры" } else { "Ведёт запись" }, None, None).clicked() {
                        *ai ^= true;
                    }
                }
                let mine = *chosen == player;
                let tint = if mine || response.hovered() { egui::Color32::WHITE } else { egui::Color32::from_gray(150) };
                egui::Image::new((texture, rect.size())).corner_radius(8).tint(tint).paint_at(ui, rect);
                let line = if mine { p.gold } else { crate::ui::team_color(&p, player <= 5) };
                ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(if mine { 3.0_f32 } else { 1.5 }, line), egui::StrokeKind::Inside);
                if kit::tip(response, &name, None, None).clicked() {
                    *chosen = player;
                }
            }
        });
    }
}
/// Two of the heroes: one's own, and one of the other side.
fn pair(ui: &mut egui::Ui, app: &mut NativeApp, me: &mut u8, enemy: &mut u8) {
    let p = kit::pal(ui);
    ui.label(kit::semibold("Вы", 13.5).color(p.text));
    ui.push_id("me", |ui| faces(ui, app, me, None));
    let others = if *me <= 5 { 6..=10 } else { 1..=5 };
    if !others.contains(enemy) {
        let first = app.engine.as_ref().and_then(|engine| others.clone().find(|player| crate::engine_ui::hero_of_player(engine, *player).is_some()));
        *enemy = first.unwrap_or(*others.start());
    }
    ui.label(kit::semibold("Враг", 13.5).color(p.text));
    ui.push_id("enemy", |ui| faces_of(ui, app, enemy, None, &[others]));
}
/// What goes on in the match for some time.
#[derive(Clone, Copy, PartialEq)]
enum Going {
    Task,
    Duel,
    Drill,
}
/// One of them at a time: what else was going on is over.
fn only(engine: &mut Engine, one: Option<Going>) {
    let lessons = &mut engine.lessons;
    if one != Some(Going::Task) {
        lessons.tasks.rest();
        lessons.marks.show_goal(None);
    }
    if one != Some(Going::Duel) {
        lessons.duel.rest();
    }
    if one != Some(Going::Drill) {
        lessons.drills.stop();
    }
}
/// A loop in the game's own time; before the gates open it is below 0.
pub fn time(engine: &Engine, at: u32) -> String {
    let seconds = at as f32 / LOOPS + engine.clock.unwrap_or(0.0);
    let whole = seconds.abs() as u32;
    format!("{}{}:{:02}", if seconds < 0.0 { "−" } else { "" }, whole / 60, whole % 60)
}
/// Loops of the match in a second.
const LOOPS: f32 = 16.0;

/// `engine lesson ...` of TANK_FIELD_AUTOMATION.
///   later <line> | seek <loop> | enter <player> ai [difficulty]|recording | enter window | back
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words[..] {
        ["seek", at] => engine.send(Command::Seek(at.parse().map_err(|_| "a loop")?)),
        // another line of `engine`, as soon as the match stands again
        ["later", ref rest @ ..] => engine.lessons.later.push_back(rest.join(" ")),
        ["enter", ref rest @ ..] => enter::automation(engine, rest)?,
        ["back"] => enter::back(engine),
        ["errors", ref rest @ ..] => errors::automation(engine, rest)?,
        ["marks", ref rest @ ..] => marks::automation(engine, rest)?,
        ["talent", ref rest @ ..] => talent::automation(engine, rest)?,
        ["repeats", ref rest @ ..] => repeats::automation(engine, rest)?,
        ["delay", ref rest @ ..] => delay::automation(engine, rest)?,
        ["tasks", ref rest @ ..] => tasks::automation(engine, rest)?,
        ["drills", ref rest @ ..] => drills::automation(engine, rest)?,
        ["duel", ref rest @ ..] => duel::automation(engine, rest)?,
        ["timing", ref rest @ ..] => timing::automation(engine, rest)?,
        ["choice", ref rest @ ..] => choice::automation(engine, rest)?,
        // what the player of the led hero would do: order <player> <ability|-> <x> <y>|<player>|=<kind of a unit>; press <player> <slot> <player>
        ["order", player, ability, ref to @ ..] => {
            let unit = |player: &str| player.parse().ok().and_then(|player| crate::engine_ui::hero_of_player(engine, player)).ok_or("no such hero");
            let target = match to {
                [kind] if kind.starts_with('=') => {
                    let seen = engine.seen();
                    Target::Unit(seen.units.iter().rev().find(|unit| unit.alive && seen.kinds.get(&unit.kind).is_some_and(|name| *name == kind[1..])).ok_or("no such unit")?.tag)
                }
                [other] => Target::Unit(unit(other)?),
                [x, y] => Target::Point([x.parse().map_err(|_| "x")?, y.parse().map_err(|_| "y")?]),
                _ => return Err("a player or x y".to_owned()),
            };
            let ability = if ability == "-" { String::new() } else { ability.to_owned() };
            let order = Command::Order { units: vec![unit(player)?], ability, index: 0, target, queued: false };
            engine.send(order);
        }
        ["press", player, slot, other] => {
            let at = other.parse().ok().and_then(|other| crate::engine_ui::hero_of_player(engine, other)).ok_or("no such hero")?;
            engine.send(Command::Press { player: player.parse().map_err(|_| "a player")?, slot: slot.to_owned(), at: vec![at] });
        }
        // what was done in the match, into a file beside the other results
        ["journal", file] => {
            let file = PathBuf::from(file);
            course::with_journal(engine, move |engine, lines| {
                let text: String = lines.iter().map(|(at, line)| format!("@{at} {line}\n")).collect();
                if let Err(why) = std::fs::write(&file, text) {
                    engine.lessons.told.push(why.to_string());
                }
            });
        }
        // what the data says: data <catalog> <entry> <field>...; guards <ability>
        ["data", catalog, entry, ref fields @ ..] => {
            let catalog = catalog.parse().map_err(|_| "a catalog's number")?;
            let (shared, entry, fields) = (engine.shared.clone(), entry.to_owned(), fields.iter().map(|field| (*field).to_owned()).collect::<Vec<_>>());
            let told = std::thread::spawn(move || {
                // NAME+: how many values there are ('#' begins a comment in these lines)
                let fields: Vec<String> = fields.iter().map(|field| field.replace('+', "#")).collect();
                data::Data { shared: &shared }.ask(catalog, &entry, &fields).map(|told| format!("{entry} {fields:?}: {told:?}"))
            });
            engine.lessons.told_to_come.push(told);
        }
        ["guards", ref abilities @ ..] => {
            for abilities in abilities.chunks(32) {
                let (shared, abilities) = (engine.shared.clone(), abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>());
                let told = std::thread::spawn(move || {
                    let one = |ability: &String| format!("{ability}: {:?}", guards::of(&data::Data { shared: &shared }, ability).map(|found| found.iter().map(|g| format!("{} {}", g.what, g.needs.join("+"))).collect::<Vec<_>>()));
                    Some(abilities.iter().map(one).collect::<Vec<_>>().join("\n"))
                });
                engine.lessons.told_to_come.push(told);
            }
        }
        ["card", unit] => {
            let (shared, unit) = (engine.shared.clone(), unit.to_owned());
            let told = std::thread::spawn(move || {
                let card = data::card(&data::Data { shared: &shared }, &unit);
                Some(format!("{unit}: {:?}", card.map(|card| card.iter().map(|b| format!("{} {} {},{}", b.slot, b.face, b.ability, b.index)).collect::<Vec<_>>())))
            });
            engine.lessons.told_to_come.push(told);
        }
        _ => return Err(format!("engine lesson {line}?")),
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
