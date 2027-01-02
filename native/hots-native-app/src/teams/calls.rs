//! Calls to play together: whoever calls opens a room on the team's server and the others get its invitation; they come in with one press.
use super::{Say, State, Teams};
use crate::egui::{self, Align2, Color32, RichText, Vec2};
use crate::engine_room;
use crate::engine_view::{Engine, Stage};
use crate::ui::{self, kit};
use crate::{NativeApp, Workspace};
use egui_phosphor::regular as icons;
use hots_room::team::wire::{Ask, Call, Kind, PersonId, TeamId};
use hots_play::play::live::Command;
use hots_room::wire::Mode;
use std::time::{Duration, Instant};

/// A call that nobody has answered for so long is not shown any more; the server forgets it then too.
const STANDS: Duration = Duration::from_secs(10 * 60);
/// For the program that begins anew with another version of the game: the room it was called into.
const CALLED: &str = "TANK_FIELD_CALLED";
/// The answer has to be on its way before the program ends.
const ANSWERED: Duration = Duration::from_millis(600);
/// The map has to be there by then.
const PATIENCE: Duration = Duration::from_secs(240);

pub fn kind_name(kind: Kind) -> (&'static str, &'static str, &'static str) {
    match kind {
        Kind::Duel => ("Дуэль", "на дуэль", icons::SWORD),
        Kind::Training => ("Тренировка", "на тренировку", icons::TARGET),
        Kind::Match => ("Матч", "на матч", icons::TROPHY),
    }
}
/// Who stands there when a match is called, a whole team on each side; everybody may take another one for his place. By the data's own names.
const HEROES: [&str; 10] = ["Muradin", "Barbarian", "Jaina", "Raynor", "Uther", "Arthas", "Thrall", "Kaelthas", "DemonHunter", "Malfurion"];
/// The game's own best AI (ailib_h.galaxy, Elite).
const ELITE: u8 = 13;
const DUEL_LEVEL: u8 = 10;
/// The heroes a call begins with, each at the hall of his side: every map marks it with a unit of its own. None: the map has not told it yet.
fn heroes(engine: &Engine, kind: Kind) -> Option<Vec<Command>> {
    let seen = engine.seen();
    let hall = |player: u8| seen.units.iter().find(|unit| unit.player == player && seen.kinds.get(&unit.kind).is_some_and(|kind| kind == "HallOfStormsLocationUnit")).map(|unit| unit.at);
    let stands = |player: u8, hero: &str, level: u8| {
        let [x, y] = hall(if player <= 5 { 11 } else { 12 })?;
        // side by side, not in one another
        let at = [x + (f32::from(player % 5) - 2.0) * 1.2, y + f32::from(player % 2) * 1.5];
        Some(Command::Hero { player, hero: hero.to_owned(), at, level, talents: Vec::new() })
    };
    match kind {
        Kind::Training => Some(Vec::new()),
        Kind::Duel => [1, 6].into_iter().map(|player| stands(player, "Raynor", DUEL_LEVEL)).collect(),
        Kind::Match => {
            let mut all: Vec<Command> = (1..=10).zip(HEROES).map(|(player, hero)| stands(player, hero, 1)).collect::<Option<_>>()?;
            all.extend((1..=10).map(|player| Command::Ai { player, on: true, difficulty: ELITE }));
            all.push(Command::Waves(true));
            Some(all)
        }
    }
}
/// The places those who come in get, one after the other.
fn places(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Duel => &[1, 6],
        Kind::Match => &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
        Kind::Training => &[],
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// The word for the room is asked for, and the map is opened.
    Opens { word: Option<String>, asked: bool },
    /// The heroes are being put on the map.
    Sets(Instant),
    /// The room is opened; its invitation comes from the server.
    Room,
    /// The others have been called.
    Called,
}
struct Out {
    team: TeamId,
    to: Vec<PersonId>,
    kind: Kind,
    map: String,
    step: Step,
    begun: Instant,
    /// Since when the map stands at its beginning.
    stands: Option<Instant>,
    /// What is not there yet, for the report.
    lacks: &'static str,
    /// The call's number is known by its first answer.
    answers: Vec<(PersonId, bool)>,
    seated: Vec<hots_room::wire::MemberId>,
}
/// Who is to be called and to what: the window that asks for it is open.
struct Choice {
    team: TeamId,
    to: Vec<PersonId>,
    kind: Kind,
    map: String,
}
fn usual_map(kind: Kind) -> &'static str {
    if kind == Kind::Match { "cursed-hollow" } else { crate::engine_training::DEFAULT }
}
/// The room this program is on its way into.
struct Joins {
    room: String,
    /// The version of the game there, if this program runs another one: it begins anew with that.
    game: Option<u32>,
    since: Instant,
}
pub struct Calls {
    choice: Option<Choice>,
    out: Option<Out>,
    coming: Vec<(Call, Instant)>,
    answers: Option<bool>,
    joins: Option<Joins>,
}
impl Default for Calls {
    fn default() -> Self {
        let called = std::env::var(CALLED).ok();
        std::env::remove_var(CALLED);
        Self { choice: None, out: None, coming: Vec::new(), answers: None, joins: called.map(|room| Joins { room, game: None, since: Instant::now() }) }
    }
}
impl Calls {
    pub fn choose(&mut self, team: TeamId, to: Vec<PersonId>, kind: Kind) {
        self.choice = Some(Choice { team, to, kind, map: usual_map(kind).to_owned() });
    }
    pub fn begin(&mut self, team: TeamId, to: Vec<PersonId>, kind: Kind, map: String) {
        self.out = Some(Out { team, to, kind, map, step: Step::Opens { word: None, asked: false }, begun: Instant::now(), stands: None, lacks: "", answers: Vec::new(), seated: Vec::new() });
    }
    pub fn team(&self) -> Option<TeamId> {
        self.out.as_ref().map(|out| out.team)
    }
    pub fn ticket(&mut self, pass: String) {
        if let Some(Out { step: Step::Opens { word, .. }, .. }) = &mut self.out {
            *word = Some(pass);
        }
    }
    pub fn called(&mut self, call: Call) {
        self.coming.retain(|(one, _)| one.id != call.id);
        self.coming.push((call, Instant::now()));
    }
    pub fn answered(&mut self, _call: u32, by: PersonId, yes: bool) -> bool {
        let Some(out) = &mut self.out else { return true };
        out.answers.retain(|(who, _)| *who != by);
        out.answers.push((by, yes));
        true
    }
    pub fn went(&mut self) {
        if let Some(out) = &mut self.out {
            out.step = Step::Called;
        }
    }
    pub fn failed(&mut self, _why: &str) {
        self.out = None;
    }
    pub fn answer(&mut self, yes: bool) {
        self.answers = Some(yes);
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "out": self.out.as_ref().map(|out| (format!("{:?}", out.kind), match &out.step { Step::Opens { .. } => "opens", Step::Sets(_) => "sets", Step::Room => "room", Step::Called => "called" }, out.answers.len(), out.lacks)), "coming": self.coming.len() })
    }
}

pub fn go_on(context: &egui::Context, app: &mut NativeApp, teams: &mut Teams) {
    choose_the_map(context, app, teams);
    goes_out(context, app, teams);
    comes_in(context, app, teams);
    joins(context, app, teams);
}
fn choose_the_map(context: &egui::Context, app: &mut NativeApp, teams: &mut Teams) {
    let Some(mut choice) = teams.calls.choice.take() else { return };
    let p = ui::palette_of(app);
    let team = teams.teams.iter().find(|team| team.id == choice.team);
    let others: Vec<(PersonId, String)> = team.into_iter().flat_map(|team| &team.people).filter(|person| person.here && person.account != teams.you).map(|person| (person.id, person.name.clone())).collect();
    choice.to.retain(|id| others.iter().any(|(one, _)| one == id));
    let (mut goes, mut stays) = (false, true);
    let modal = egui::Modal::new(egui::Id::new("team call")).show(context, |ui| {
        ui.set_width(460.0);
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(kit::semibold("Позвать играть", 21.0).color(p.text));
        let before = choice.kind;
        kit::segmented(ui, "call kind", &mut choice.kind, &[(Kind::Duel, "Дуэль", None), (Kind::Training, "Тренировка", None), (Kind::Match, "Матч", None)]);
        if choice.kind != before && choice.map == usual_map(before) {
            choice.map = usual_map(choice.kind).to_owned();
        }
        let about = match choice.kind {
            Kind::Duel => "Один на один, десятый уровень. Бой начнётся, когда войдут оба; героя каждый меняет себе сам. Остальные смотрят.",
            Kind::Training => "Вы ведёте: ставите героев, паузу и повтор. Остальные занимают места или смотрят.",
            Kind::Match => "Полная карта с крипами, пять на пять, с первого уровня. Каждый сразу получает героя и может его сменить. За свободных играет ИИ.",
        };
        ui.label(RichText::new(about).size(12.5).color(p.text_secondary));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Карта").size(13.5).color(p.text));
            let shown = crate::engine_training::field(&choice.map).map_or_else(|| choice.map.clone(), |field| field.name);
            egui::ComboBox::from_id_salt("team call map").width(300.0).height(420.0).selected_text(shown).show_ui(ui, |ui| {
                for (title, all) in crate::engine_training::fields() {
                    ui.label(RichText::new(title).size(12.0).color(p.text_tertiary));
                    for field in all {
                        ui.selectable_value(&mut choice.map, field.slug, field.name);
                    }
                }
            });
        });
        ui.separator();
        if others.is_empty() {
            ui.label(RichText::new("Сейчас в сети никого нет. Приглашение видят те, у кого программа открыта.").size(13.0).color(p.warning));
        }
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for (id, name) in &others {
                let mut is = choice.to.contains(id);
                if ui.checkbox(&mut is, RichText::new(name).size(14.0)).changed() {
                    choice.to.retain(|one| one != id);
                    if is {
                        choice.to.push(*id);
                    }
                }
            }
        });
        if app.engine.as_ref().is_some_and(|engine| engine.stage == Stage::Running) {
            ui.label(RichText::new("То, что сейчас открыто, закроется.").size(12.5).color(p.warning));
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!choice.to.is_empty(), |ui| {
                goes = kit::button(ui, Some(icons::PAPER_PLANE_TILT), "Позвать", true).clicked();
            });
            stays = !kit::button(ui, None, "Отмена", false).clicked();
        });
    });
    if goes {
        teams.calls.begin(choice.team, choice.to, choice.kind, choice.map);
    } else if stays && !modal.should_close() {
        teams.calls.choice = Some(choice);
    }
}
/// Step by step: the map, the heroes, the room, the call.
fn goes_out(context: &egui::Context, app: &mut NativeApp, teams: &mut Teams) {
    let Some(mut out) = teams.calls.out.take() else { return };
    let fails = |teams: &mut Teams, why: &str| teams.says(why, false);
    if out.step != Step::Called && out.begun.elapsed() > PATIENCE {
        return fails(teams, "Карта открывалась слишком долго, приглашение не отправлено");
    }
    if out.step != Step::Called {
        context.request_repaint_after(Duration::from_millis(150));
    }
    let build = crate::replay_passport::own_build();
    if !crate::engine_ui::has_sandbox(build) {
        return fails(teams, &format!("На версии игры {build} песочница недоступна"));
    }
    match &mut out.step {
        Step::Opens { word, asked } => {
            if !*asked {
                *asked = true;
                if teams.state != State::Here {
                    return fails(teams, "Нет связи с сервером команд");
                }
                teams.say(Say::Ask(Ask::Ticket));
                crate::engine_training::begin(app, &out.map);
            } else if let Some(engine) = &mut app.engine {
                if let Some(why) = engine.has_failed() {
                    return fails(teams, &why);
                }
                let is_open = engine.stage == Stage::Running && engine.sandbox && !engine.is_preparing() && crate::engine_view::field_of(engine).as_deref() == Some(&out.map[..]);
                // a map that was opened is first led to its beginning, and no room is opened on the way there
                let came = is_open && engine.seeking.is_none() && engine.position().is_some_and(|at| at >= f64::from(crate::engine_view::FIRST));
                out.stands = came.then(|| out.stands.unwrap_or_else(Instant::now));
                // the picture of the match before this one may still be there for a moment
                let at_its_beginning = out.stands.is_some_and(|since| since.elapsed() > Duration::from_millis(500));
                out.lacks = if crate::engine_training::is_waiting(&app.training) { "the map is not asked for" } else if !is_open { "the map" } else if !at_its_beginning { "its beginning" } else if word.is_none() { "the word" } else { "the halls" };
                if is_open && at_its_beginning && word.is_some() && !crate::engine_training::is_waiting(&app.training) {
                    if let Some(all) = heroes(engine, out.kind) {
                        engine.box_of_sand.difficulty = ELITE;
                        if out.kind == Kind::Match {
                            engine.box_of_sand.led_by_ai[1..].fill(true);
                        }
                        all.into_iter().for_each(|command| engine.send(command));
                        teams.calls_word = word.take().unwrap_or_default();
                        out.step = Step::Sets(Instant::now());
                    }
                }
            }
        }
        Step::Sets(at) => {
            if app.engine.as_ref().is_some_and(|engine| engine.seeking.is_some()) {
                *at = Instant::now();
            }
            // what was sent to the engine has to be in the match before it is told to the server
            if at.elapsed() > Duration::from_millis(if out.kind == Kind::Match { 2500 } else { 300 }) {
                let mode = if out.kind == Kind::Duel { Mode::Duel } else { Mode::Group };
                let word = std::mem::take(&mut teams.calls_word);
                let name = teams.kept.name.clone();
                let opened = teams.server().and_then(|server| {
                    let engine = app.engine.as_mut().ok_or("Движок остановился")?;
                    engine_room::host_for_a_team(engine, mode, server, word, name, context)
                });
                if let Err(why) = opened {
                    return fails(teams, &why);
                }
                out.step = Step::Room;
            }
        }
        Step::Room => {
            let Some(engine) = &app.engine else { return };
            if !engine_room::is_in(engine) {
                return fails(teams, "Комната не открылась: сервер её не принял");
            }
            if let Some(room) = engine_room::invitation(engine) {
                let map = crate::engine_training::field(&out.map).map_or_else(String::new, |field| field.name).chars().take(40).collect();
                teams.ask(Ask::Call { team: out.team, to: out.to.clone(), kind: out.kind, room, map, game: build });
                out.step = Step::Called; // a refusal takes the whole call away
            }
        }
        Step::Called => {
            let Some(engine) = &mut app.engine else { return };
            if !engine_room::is_in(engine) {
                return; // the room is closed: the call is over
            }
            engine_room::seat(engine, places(out.kind), &mut out.seated);
        }
    }
    teams.calls.out = Some(out);
}
/// Somebody calls: a small window on whatever page there is.
fn comes_in(context: &egui::Context, app: &mut NativeApp, teams: &mut Teams) {
    teams.calls.coming.retain(|(_, at)| at.elapsed() < STANDS);
    let Some((call, _)) = teams.calls.coming.last().cloned() else {
        teams.calls.answers = None;
        return;
    };
    let p = ui::palette_of(app);
    let from = teams.teams.iter().find(|team| team.id == call.team).and_then(|team| team.people.iter().find(|person| person.id == call.from).map(|person| (person.name.clone(), team.name.clone())));
    let Some((who, team)) = from else {
        teams.calls.coming.pop();
        return;
    };
    let mut answer = teams.calls.answers.take();
    let (_, to_what, icon) = kind_name(call.kind);
    egui::Area::new(egui::Id::new("team call comes")).order(egui::Order::Foreground).anchor(Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0)).show(context, |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(18, 14)).stroke(egui::Stroke::new(1.0, p.accent)).show(ui, |ui| {
            ui.set_width(320.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).size(22.0).color(p.accent));
                ui.add(egui::Label::new(kit::semibold(format!("{who} зовёт {to_what}"), 15.5).color(p.text)).wrap());
            });
            let place = if call.map.is_empty() { team } else { format!("{team}  ·  {}", call.map) };
            ui.label(RichText::new(place).size(12.5).color(p.text_secondary));
            if app.engine.as_ref().is_some_and(|engine| engine.stage == Stage::Running) {
                ui.label(RichText::new("То, что открыто сейчас, закроется").size(12.0).color(Color32::from(p.warning)));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if kit::button(ui, Some(icons::CHECK), "Принять", true).clicked() {
                    answer = Some(true);
                }
                if kit::button(ui, None, "Не сейчас", false).clicked() {
                    answer = Some(false);
                }
            });
        });
    });
    let Some(yes) = answer else { return };
    teams.calls.coming.pop();
    let own = crate::replay_passport::own_build();
    let plays = call.game == own || crate::replay_passport::plays(call.game);
    teams.ask(Ask::Answer { call: call.id, yes: yes && plays });
    if yes && !plays {
        teams.says(format!("Матч идёт на версии игры {}, а движка этой версии здесь нет", call.game), false);
    } else if yes {
        teams.calls.joins = Some(Joins { room: call.room, game: Some(call.game).filter(|game| *game != own), since: Instant::now() });
    }
}
/// Into the room: with this program as soon as its engine is there, or with a new run of it that has the engine of the room's version.
fn joins(context: &egui::Context, app: &mut NativeApp, teams: &mut Teams) {
    let Some(joins) = teams.calls.joins.take() else { return };
    app.workspace = Workspace::Tactics;
    match (joins.game, &mut app.engine) {
        (Some(game), _) if joins.since.elapsed() >= ANSWERED => {
            std::env::set_var(CALLED, &joins.room);
            crate::engine_ui::change_build(app, game);
            std::env::remove_var(CALLED);
            return;
        }
        (None, Some(engine)) => {
            // the room asks for the player's name as the team knows him
            engine_room::call_me(engine, &teams.kept.name);
            return crate::engine_training::join_by(app, &joins.room);
        }
        _ => {}
    }
    if joins.since.elapsed() < PATIENCE {
        context.request_repaint_after(Duration::from_millis(100));
        teams.calls.joins = Some(joins);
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
