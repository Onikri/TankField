//! The mistakes of a match: a list of moments, a press on one enters the match 10 seconds before it. The rules are in story.rs and guards.rs;
//! whether an ability that protects was ready when a hero died, the engine itself tells while the recording runs: the state of the button, as
//! the game's own panel has it (look.rs, Ask::State).
use super::data::{self, Data};
use super::guards::{self, Guard};
use super::story::{self, Moment, Story, What, BEFORE};
use super::{enter, now, time};
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::engine_ui::{self, Button};
use crate::engine_view::Engine;
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::{Command, Event};
use hots_play::play::surface::look::{Answer, Ask, State};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// What of a hero's card protects him.
#[derive(Debug, Default)]
struct Card {
    buttons: Vec<Button>,
    names: Vec<String>,
    guards: Vec<Vec<Guard>>,
    talents: Vec<String>,
}
/// By the numbers of the card's buttons: which could be used, which had been.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sample {
    ready: u32,
    spent: u32,
}
/// An ability that was ready, and how many loops before the death it last was.
#[derive(Clone, Debug, PartialEq)]
struct Left {
    name: String,
    what: String,
    before: u32,
}
#[derive(Default)]
pub struct Errors {
    pub open: bool,
    story: Option<Arc<Story>>,
    story_to_come: Option<Receiver<Result<Story, String>>>,
    failed: Option<String>,
    cards: BTreeMap<u8, Arc<Card>>,
    cards_to_come: Vec<(u8, Receiver<Card>)>,
    asked: Vec<(u8, u64)>,
    samples: BTreeMap<u8, BTreeMap<u32, Sample>>,
    /// By loop and player: what was ready when the hero died.
    left: BTreeMap<(u32, u8), Vec<Left>>,
    /// The whole match is being gone through; then back to this loop.
    pass: Option<u32>,
    /// The place to enter at, as soon as the match is there: by the hero of this side who stands nearest.
    then: Option<(u8, [f32; 2], u32)>,
    side: u8,
    hidden: [bool; 3],
}

/// What was found in a match stays for the next time. The file is called by a number made of the replay's name.
fn kept_at(replay: &Path) -> PathBuf {
    let name = replay.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let number = name.bytes().fold(0xcbf29ce484222325u64, |n, b| (n ^ u64::from(b)).wrapping_mul(0x100000001b3)); // FNV-1a
    super::folder().join(format!("errors_{number:016x}.json"))
}

impl Errors {
    pub fn report(&self) -> serde_json::Value {
        let story = self.story.as_ref();
        serde_json::json!({
            "open": self.open, "failed": self.failed, "pass": self.pass, "map_events": story.map(|s| s.map_events.clone()),
            "samples": self.samples.iter().map(|(player, samples)| (player.to_string(), samples.len())).collect::<BTreeMap<_, _>>(),
            "cards": self.cards.iter().map(|(player, card)| (player.to_string(), (0..card.buttons.len()).map(|k| format!("{} {}: {:?}", card.buttons[k].slot, card.buttons[k].ability, card.guards[k])).collect::<Vec<_>>())).collect::<BTreeMap<_, _>>(),
            "moments": story.map(|s| s.moments.iter().map(|m| format!("{} side {} player {} {:?} {:?}", m.at, m.side, m.player, m.what, self.left.get(&(m.at, m.player)))).collect::<Vec<_>>()),
        })
    }
    fn is_known(&self, moment: &Moment) -> bool {
        self.left.contains_key(&(moment.at, moment.player))
    }
    fn shown(&self) -> Vec<Moment> {
        let Some(story) = &self.story else { return Vec::new() };
        let is_shown = |moment: &&Moment| {
            let kind = match moment.what {
                What::Death { .. } => 0,
                What::Experience { .. } => 1,
                What::Camp { .. } => 2,
            };
            let nothing_left = self.left.get(&(moment.at, moment.player)).is_some_and(Vec::is_empty);
            !self.hidden[kind] && (self.side == 0 || moment.side == 0 || self.side == moment.side) && !(kind == 0 && nothing_left)
        };
        story.moments.iter().filter(is_shown).cloned().collect()
    }
    /// The deaths whose last seconds have been seen. True: there is a new one.
    fn judge(&mut self) -> bool {
        let Some(story) = self.story.clone() else { return false };
        let before = self.left.len();
        for death in story.moments.iter().filter(|moment| matches!(moment.what, What::Death { .. })) {
            if self.is_known(death) {
                continue;
            }
            let (Some(card), Some(samples)) = (self.cards.get(&death.player), self.samples.get(&death.player)) else { continue };
            // the match has gone past the death, and was seen just before it
            if samples.range(death.at..).next().is_none() {
                continue;
            }
            let last: Vec<(u32, Sample)> = samples.range(death.at.saturating_sub(BEFORE)..death.at).map(|(at, sample)| (*at, *sample)).collect();
            if last.last().is_none_or(|(at, _)| at + SEEN < death.at) {
                continue;
            }
            let mut left = Vec::new();
            for k in 0..card.buttons.len() {
                let Some(ready) = last.iter().rposition(|(_, sample)| sample.ready >> k & 1 == 1) else { continue };
                if last[ready + 1..].iter().any(|(_, sample)| sample.spent >> k & 1 == 1) {
                    continue;
                }
                let mut what: Vec<&str> = card.guards[k].iter().map(|guard| guard.what).collect();
                what.dedup();
                left.push(Left { name: card.names[k].clone(), what: what.join(", "), before: death.at - last[ready].0 });
            }
            self.left.insert((death.at, death.player), left);
        }
        self.left.len() > before
    }
    fn keep(&self, replay: &Path) {
        let rows: Vec<_> = self.left.iter().map(|((at, player), left)| serde_json::json!([at, player, left.iter().map(|l| serde_json::json!([l.name, l.what, l.before])).collect::<Vec<_>>()])).collect();
        let file = kept_at(replay);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(file, serde_json::json!({ "left": rows }).to_string());
    }
    fn take_kept(&mut self, replay: &Path) {
        let Some(value) = std::fs::read(kept_at(replay)).ok().and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok()) else { return };
        for row in value["left"].as_array().into_iter().flatten() {
            let number = |k: usize| row[k].as_u64().unwrap_or(0) as u32;
            let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
            let left = row[2].as_array().into_iter().flatten().map(|l| Left { name: text(&l[0]), what: text(&l[1]), before: l[2].as_u64().unwrap_or(0) as u32 }).collect();
            self.left.insert((number(0), number(1) as u8), left);
        }
    }
}
/// The last look at a hero must not be older than this before the death, in loops. While the match is gone through, a picture comes every
/// tenth of a second, that is 7 to 10 loops.
const SEEN: u32 = 32;

pub fn event(engine: &mut Engine, event: &Event) {
    match event {
        Event::Ready { .. } if engine.lessons.match_.recording => {
            let replay = engine.lessons.match_.replay.clone();
            engine.lessons.errors.take_kept(&replay);
            let (to, from) = channel();
            std::thread::spawn(move || {
                let _ = to.send(story::read(&replay));
            });
            engine.lessons.errors.story_to_come = Some(from);
        }
        Event::Seeking { to, percent: 100 } if *to >= engine.loops => {
            if let Some(back) = engine.lessons.errors.pass.take() {
                engine.send(Command::Seek(back));
            }
        }
        _ => {}
    }
}

pub fn go_on(engine: &mut Engine) {
    if !engine.lessons.match_.recording {
        return;
    }
    let errors = &mut engine.lessons.errors;
    match errors.story_to_come.as_ref().map(|story| story.try_recv()) {
        Some(Ok(Ok(story))) => (errors.story, errors.story_to_come) = (Some(Arc::new(story)), None),
        Some(Ok(Err(why))) => (errors.failed, errors.story_to_come) = (Some(why), None),
        Some(Err(TryRecvError::Disconnected)) => errors.story_to_come = None,
        _ => {}
    }
    let cards = &mut errors.cards;
    errors.cards_to_come.retain(|(player, card)| match card.try_recv() {
        Ok(card) => {
            cards.insert(*player, Arc::new(card));
            false
        }
        Err(why) => why == TryRecvError::Empty,
    });
    if engine.is_ready() {
        read_cards(engine);
        look(engine);
    }
    if let Some((side, place, at)) = engine.lessons.errors.then {
        if now(engine) == Some(at) {
            engine.lessons.errors.then = None;
            let seen = engine.seen();
            let heroes = seen.units.iter().filter(|unit| unit.alive && (1..=10).contains(&unit.player) && (side == 0 || (unit.player - 1) / 5 + 1 == side));
            let heroes = heroes.filter(|unit| engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some());
            let far = |unit: &hots_play::play::surface::look::Unit| (unit.at[0] - place[0]).hypot(unit.at[1] - place[1]);
            if let Some(player) = heroes.min_by(|a, b| far(a).total_cmp(&far(b))).map(|unit| unit.player) {
                let _ = enter::enter(engine, player, None);
            }
        }
    }
}
/// What of each hero's card protects him, once; the heroes come one after another at the beginning.
fn read_cards(engine: &mut Engine) {
    let errors = &engine.lessons.errors;
    let missing: Vec<u8> = (1..=10).filter(|player| !errors.cards.contains_key(player) && errors.cards_to_come.iter().all(|card| card.0 != *player)).collect();
    if missing.is_empty() {
        return;
    }
    let seen = engine.seen();
    for player in missing {
        let kind = seen.units.iter().find(|unit| unit.player == player && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some()).and_then(|unit| seen.kinds.get(&unit.kind)).cloned();
        let Some(kind) = kind else { continue };
        let card = engine_ui::in_the_background(engine, move |shared| read_card(&Data { shared }, &kind));
        engine.lessons.errors.cards_to_come.push((player, card));
    }
}
fn read_card(data: &Data, unit: &str) -> Option<Card> {
    let mut found = Card::default();
    for button in data::card(data, unit)? {
        // the abilities of the hero himself; the others (hearthstone, fountain, mount) every hero has
        let own = button.slot.starts_with("Ability") || button.slot.starts_with("Active") || matches!(button.slot.as_str(), "Heroic" | "Trait");
        if !own || found.buttons.len() == 32 || found.buttons.iter().any(|b| (&b.ability, b.index) == (&button.ability, button.index)) {
            continue;
        }
        let guards = guards::of(data, &button.ability)?;
        if guards.is_empty() {
            continue;
        }
        found.names.push(engine_ui::text(data.shared, Ask::Text(format!("Button/Name/{}", button.face)))?);
        found.talents.extend(guards.iter().flat_map(|guard| guard.needs.clone()));
        found.guards.push(guards);
        found.buttons.push(button);
    }
    found.talents.sort_unstable();
    found.talents.dedup();
    Some(found)
}
/// All heroes' buttons as they are now, asked anew as soon as the last answers are there.
fn look(engine: &mut Engine) {
    if engine.lessons.enter.inside.is_some() || engine.lessons.errors.cards.is_empty() {
        engine.lessons.errors.asked.clear();
        return;
    }
    let asked = std::mem::take(&mut engine.lessons.errors.asked);
    for (player, ask) in asked {
        match engine.told(ask) {
            Some(Answer::State(state)) => {
                let at = engine.seen().at; // told in the same go between two pictures
                let errors = &mut engine.lessons.errors;
                if let Some(card) = errors.cards.get(&player) {
                    errors.samples.entry(player).or_default().insert(at, sample(card, &state));
                }
            }
            Some(_) => {}
            None => engine.lessons.errors.asked.push((player, ask)),
        }
    }
    if !engine.lessons.errors.asked.is_empty() {
        return;
    }
    if engine.lessons.errors.judge() {
        engine.lessons.errors.keep(&engine.lessons.match_.replay);
    }
    let seen = engine.seen();
    let cards = engine.lessons.errors.cards.clone();
    for (player, card) in cards {
        if engine.lessons.errors.samples.get(&player).is_some_and(|samples| samples.contains_key(&seen.at)) {
            continue; // the same loop still
        }
        let hero = seen.units.iter().find(|unit| unit.player == player && unit.alive && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some());
        let Some(hero) = hero else {
            // dead: nothing could be used, and the match has gone past the death
            engine.lessons.errors.samples.entry(player).or_default().insert(seen.at, Sample::default());
            continue;
        };
        let buttons = card.buttons.iter().map(|button| (button.ability.clone(), button.index)).collect();
        let ask = engine.ask(Ask::State { unit: hero.tag, player, buttons, talents: card.talents.clone() });
        engine.lessons.errors.asked.push((player, ask));
    }
}
fn sample(card: &Card, state: &State) -> Sample {
    let mut sample = Sample::default();
    for (k, ready) in state.buttons.iter().enumerate() {
        let spent = ready.cooldown > 0.0 && ready.charges.is_none_or(|(left, _)| left == 0);
        let protects = card.guards[k].iter().any(|guard| guard.needs.iter().all(|talent| state.talents.contains(talent)));
        if ready.shown && ready.enabled && ready.paid && !spent && protects {
            sample.ready |= 1 << k;
        }
        if spent || !ready.shown {
            sample.spent |= 1 << k;
        }
    }
    sample
}

/// 10 seconds before it: enter the match by the hero it is about, or only look.
fn go(engine: &mut Engine, moment: &Moment, watch: bool) {
    let at = moment.at.saturating_sub(BEFORE).max(1);
    engine.lessons.errors.then = None;
    if watch || moment.player == 0 {
        enter::back(engine);
        engine.send(Command::Pause);
        engine.send(Command::Seek(at));
        engine.look_at = Some(moment.place);
        if !watch {
            engine.lessons.errors.then = Some((moment.side, moment.place, at));
        }
    } else if let Err(why) = enter::enter(engine, moment.player, Some(at)) {
        engine.refused = Some((why, std::time::Instant::now()));
    }
}
fn go_through(engine: &mut Engine) {
    let Some(at) = now(engine) else { return };
    enter::back(engine);
    engine.lessons.errors.pass = Some(at);
    engine.send(Command::Seek(engine.loops));
}
fn stop(engine: &mut Engine) {
    if let Some(at) = engine.lessons.errors.pass.take() {
        engine.send(Command::Seek(at));
    }
}

fn color(p: &crate::theme::Palette, what: &What) -> Color32 {
    match what {
        What::Death { .. } => p.team_red,
        What::Experience { .. } => p.gold,
        What::Camp { .. } => p.accent,
    }
}
/// The moments of the list over the way through the match.
pub fn on_the_way(ui: &egui::Ui, engine: &Engine, rect: Rect) {
    if !engine.lessons.errors.open || !engine.lessons.match_.recording {
        return;
    }
    let p = kit::pal(ui);
    for moment in engine.lessons.errors.shown() {
        let x = rect.left() + rect.width() * (moment.at as f32 / engine.loops.max(1) as f32).min(1.0);
        ui.painter().circle_filled(Pos2::new(x, rect.top() - 4.0), 2.5, color(&p, &moment.what));
    }
}

fn words(errors: &Errors, moment: &Moment) -> (String, String) {
    match &moment.what {
        What::Death { .. } => match errors.left.get(&(moment.at, moment.player)) {
            None => ("Смерть".to_owned(), "способности ещё не проверены".to_owned()),
            Some(left) => {
                let list = left.iter().map(|left| match left.before {
                    before if before <= LAST => format!("{} ({})", left.name, left.what),
                    before => format!("{} ({}, до {:.1} с до смерти)", left.name, left.what, before as f32 / super::LOOPS),
                });
                ("Смерть с готовой защитой".to_owned(), list.collect::<Vec<_>>().join("; "))
            }
        },
        What::Experience { lane, lost, of } => ("Опыт пропущен".to_owned(), format!("{lane}: {lost} из {of} миньонов волны")),
        What::Camp { kind, free } => {
            // mapmechanicslib.galaxy:1721, CampType
            let kind = match kind.as_str() {
                "Boss Camp" => "Босс",
                "Bruiser Camp" => "Лагерь рыцарей",
                "Siege Camp" => "Осадный лагерь",
                "Doubloons Camp" => "Лагерь с дублонами",
                _ => "Лагерь",
            };
            let free = free / super::LOOPS as u32;
            ("Лагерь не взят до события".to_owned(), format!("{kind}: стоял свободным {}:{:02}", free / 60, free % 60))
        }
    }
}
/// An ability ready so shortly before the death needs no more words: within a look or two of the pass.
const LAST: u32 = 16;

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_ref().filter(|engine| engine.lessons.errors.open && engine.lessons.match_.recording) else { return };
    let errors = &engine.lessons.errors;
    let moments = errors.shown();
    let unknown = errors.story.as_ref().map_or(0, |story| story.moments.iter().filter(|moment| matches!(moment.what, What::Death { .. }) && !errors.is_known(moment)).count());
    let (mut open, mut side, mut hidden) = (true, errors.side, errors.hidden);
    let (loading, failed, pass) = (errors.story.is_none(), errors.failed.clone(), errors.pass.map(|_| engine.seeking.map_or(0, |seeking| seeking.1)));
    let (mut chosen, mut through, mut halt) = (None, false, false);
    kit::window(egui_phosphor::regular::WARNING, "Ошибки матча", "lesson errors").open(&mut open).default_pos(Pos2::new(384.0, 190.0)).default_width(430.0).default_height(420.0).show(context, |ui| {
        let p = kit::pal(ui);
        ui.horizontal(|ui| {
            kit::segmented(ui, "lesson-errors-side", &mut side, &[(0, "Все", None), (1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red))]);
            for (k, (icon, name)) in [(icons::SKULL, "Смерти"), (icons::STAR, "Опыт"), (icons::TENT, "Лагеря")].into_iter().enumerate() {
                if kit::icon_button(ui, icon, !hidden[k], true, name, None).clicked() {
                    hidden[k] ^= true;
                }
            }
        });
        if let Some(why) = failed {
            ui.label(RichText::new(why).color(p.team_red));
        } else if loading {
            ui.label(RichText::new("Читаю реплей…").color(p.text_secondary));
        } else if let Some(percent) = pass {
            ui.horizontal(|ui| {
                ui.add(egui::ProgressBar::new(f32::from(percent) / 100.0).desired_width(250.0).text(format!("Матч проходится: {percent}%")));
                halt = kit::button(ui, Some(icons::STOP), "Стоп", false).clicked();
            });
        } else if unknown > 0 {
            let label = format!("Проверить способности: {unknown}");
            through = kit::button(ui, Some(icons::MAGNIFYING_GLASS), &label, false).on_hover_text("Движок пройдёт весь матч один раз, это несколько минут").clicked();
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, moments.len(), |ui, range| {
            for moment in &moments[range] {
                if let Some(watch) = row(ui, app, moment) {
                    chosen = Some((moment.clone(), watch));
                }
            }
        });
    });
    let Some(engine) = &mut app.engine else { return };
    (engine.lessons.errors.open, engine.lessons.errors.side, engine.lessons.errors.hidden) = (open, side, hidden);
    if let Some((moment, watch)) = chosen {
        go(engine, &moment, watch);
    }
    if through {
        go_through(engine);
    }
    if halt {
        stop(engine);
    }
}
const ROW: f32 = 44.0;
/// Some(true): only to look at it.
fn row(ui: &mut egui::Ui, app: &mut NativeApp, moment: &Moment) -> Option<bool> {
    let p = kit::pal(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
    let eye = Rect::from_center_size(Pos2::new(rect.right() - 20.0, rect.center().y), Vec2::splat(30.0));
    let watch = ui.interact(eye, response.id.with("eye"), Sense::click()).on_hover_text("Только посмотреть");
    let face = (moment.player != 0).then(|| engine_ui::picture(ui.ctx(), app, moment.player.into(), false)).flatten();
    let engine = app.engine.as_ref()?;
    let (title, more) = words(&engine.lessons.errors, moment);
    let painter = ui.painter_at(rect);
    if response.hovered() || watch.hovered() {
        painter.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), 6.0, p.control_hover);
    }
    painter.text(rect.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, time(engine, moment.at), FontId::proportional(13.5), p.text_secondary);
    let picture = Rect::from_center_size(Pos2::new(rect.left() + 68.0, rect.center().y), Vec2::splat(32.0));
    let line = if moment.side == 0 { p.text_secondary } else { ui::team_color(&p, moment.side == 1) };
    match face {
        Some(texture) => {
            egui::Image::new((texture, picture.size())).corner_radius(6).paint_at(ui, picture);
            painter.rect_stroke(picture, 6.0, Stroke::new(1.5_f32, line), egui::StrokeKind::Inside);
        }
        None => {
            let icon = if matches!(moment.what, What::Camp { .. }) { icons::TENT } else { icons::STAR };
            painter.text(picture.center(), Align2::CENTER_CENTER, icon, FontId::proportional(20.0), line);
        }
    }
    let words = Rect::from_min_max(Pos2::new(rect.left() + 92.0, rect.top()), Pos2::new(eye.left() - 4.0, rect.bottom()));
    let painter = ui.painter_at(words);
    painter.text(Pos2::new(words.left(), rect.center().y - 9.0), Align2::LEFT_CENTER, title, FontId::proportional(13.5), p.text);
    painter.text(Pos2::new(words.left(), rect.center().y + 9.0), Align2::LEFT_CENTER, &more, FontId::proportional(12.0), p.text_secondary);
    ui.painter().text(eye.center(), Align2::CENTER_CENTER, icons::EYE, FontId::proportional(16.0), if watch.hovered() { p.text } else { p.text_tertiary });
    let response = response.on_hover_text(more);
    if watch.clicked() {
        return Some(true);
    }
    response.clicked().then_some(false)
}

/// errors [pass|stop|go <number>|look <number>]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.errors.open ^= true,
        ["pass"] => go_through(engine),
        ["stop"] => stop(engine),
        [how @ ("go" | "look"), number] => {
            let number: usize = number.parse().map_err(|_| "a number of the list")?;
            let moment = engine.lessons.errors.shown().get(number).cloned().ok_or("no such moment")?;
            go(engine, &moment, *how == "look");
        }
        _ => return Err("errors pass|stop|go N|look N".to_owned()),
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
