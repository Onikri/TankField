//! Drills with a score. The same few seconds from the same loop, again and again: to step out of the way of an enemy's ability, to put one's own
//! abilities close together, to move between attacks. What counts is what the engine has written and what the game itself counts.
use super::course::{self, in_turn};
use super::data::{self, Data};
use super::runs::{self, Run, Scores, Whose};
use super::timing::{self, Cast};
use super::{enter, now, tape, time, LOOPS};
use crate::egui::{self, Align2, Pos2, Rect, RichText, Vec2};
use crate::engine_ui::{self, Button};
use crate::engine_view::Engine;
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command, Target};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Dodge,
    Combo,
    Attacks,
}
/// An attempt.
#[derive(Clone, Debug)]
enum Told {
    /// The enemy's casts: were they dodged?
    Dodge(Vec<bool>),
    /// The abilities by their pictures, from the first one's beginning to the last one's end, the loops of it in which none was made, and the damage.
    Combo { icons: Vec<String>, long: u32, idle: u32, damage: f32 },
    /// The damage, and the part of the loops in which one moved.
    Attacks { damage: f32, moved: f32 },
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    None,
    Going,
    /// It is over, and goes on until the engine has written all of it: it writes in pieces.
    Written(u32),
    /// What became of it is being read.
    Reading,
}
pub struct Drills {
    pub open: bool,
    kind: Kind,
    me: u8,
    enemy: u8,
    seconds: u32,
    /// The enemy's ability: its button, and all there are to choose from.
    slot: String,
    card: Vec<Button>,
    card_of: u8,
    card_to_come: Option<Receiver<Vec<Button>>>,
    from: Option<u32>,
    to: u32,
    phase: Phase,
    before: Scores,
    after: Option<Scores>,
    reading: Option<Receiver<Option<Told>>>,
    attempts: Vec<Told>,
    /// The same time with nothing but attacks from where one stands.
    standing: Option<f32>,
}
impl Default for Drills {
    fn default() -> Self {
        Self {
            open: false, kind: Kind::Dodge, me: 0, enemy: 0, seconds: 10, slot: String::new(), card: Vec::new(), card_of: 0, card_to_come: None, from: None, to: 0, phase: Phase::None,
            before: Scores::new(), after: None, reading: None, attempts: Vec::new(), standing: None,
        }
    }
}
/// So many casts, and the time between two of them: the seconds chosen, by up to half of them more or less.
const CASTS: u32 = 10;
const PAUSES: [(u32, &str); 3] = [(2, "2 с"), (3, "3 с"), (4, "4 с")];
const LONGS: [(u32, &str); 3] = [(5, "5 с"), (10, "10 с"), (15, "15 с")];
/// So many loops more each time, until the last one that counts is in the engine's file, and no more than so many.
const MORE: u32 = 16;
const MOST: u32 = 200;

impl Drills {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "kind": format!("{:?}", self.kind), "me": self.me, "enemy": self.enemy, "slot": self.slot, "card": self.card.iter().map(|button| format!("{} {}", button.slot, button.face)).collect::<Vec<_>>(),
            "from": self.from, "to": self.to, "phase": format!("{:?}", self.phase), "standing": self.standing, "attempts": self.attempts.iter().map(|told| format!("{told:?}")).collect::<Vec<_>>(),
        })
    }
    pub fn is_on(&self) -> bool {
        self.phase != Phase::None
    }
    pub fn stop(&mut self) {
        (self.phase, self.reading) = (Phase::None, None);
    }
    fn forget(&mut self) {
        (self.from, self.phase, self.standing) = (None, Phase::None, None);
        self.attempts.clear();
    }
}

fn begin(engine: &mut Engine) -> Result<(), String> {
    let from = engine.lessons.drills.from.or(now(engine)).ok_or("Матч ещё перематывается")?;
    super::only(engine, Some(super::Going::Drill));
    let (kind, me, enemy, seconds) = (engine.lessons.drills.kind, engine.lessons.drills.me, engine.lessons.drills.enemy, engine.lessons.drills.seconds);
    let mine = engine_ui::hero_of_player(engine, me).ok_or("Вашего героя нет на карте")?;
    let foe = engine_ui::hero_of_player(engine, enemy).ok_or("Героя врага нет на карте")?;
    if kind == Kind::Attacks && engine.lessons.drills.standing.is_none() {
        stand_and_attack(engine, from, mine, foe);
        return Ok(());
    }
    enter::stand(engine, from, me, &[enemy]);
    // both as new, so that every attempt has the same means
    for player in [me, enemy] {
        in_turn(engine, Command::Refresh { player });
    }
    let mut to = from + seconds * LOOPS as u32;
    if kind == Kind::Dodge {
        let slot = engine.lessons.drills.slot.clone();
        let pause = seconds * LOOPS as u32;
        to = from + LOOPS as u32;
        for _ in 0..CASTS {
            // new numbers each time, else one would learn the moments and not the ability
            to += pause / 2 + (std::collections::hash_map::RandomState::new().build_hasher().finish() % u64::from(pause)) as u32;
            for command in [Command::Refresh { player: enemy }, Command::Refresh { player: me }, Command::Press { player: enemy, slot: slot.clone(), at: vec![mine] }] {
                course::at(engine, to, line(&command));
            }
        }
        to += timing::LONGEST;
    }
    let drills = &mut engine.lessons.drills;
    (drills.from, drills.to, drills.phase, drills.open, drills.after, drills.reading) = (Some(from), to, Phase::Going, false, None, None);
    runs::count(engine, |engine, scores| engine.lessons.drills.before = scores);
    in_turn(engine, Command::Play);
    Ok(())
}
/// What there is to compare with: the hero stands and attacks for the same time.
fn stand_and_attack(engine: &mut Engine, from: u32, mine: u32, foe: u32) {
    let (me, enemy, seconds) = (engine.lessons.drills.me, engine.lessons.drills.enemy, engine.lessons.drills.seconds);
    engine.lessons.drills.from = Some(from);
    let attack = Command::Order { units: vec![mine], ability: "attack".to_owned(), index: 0, target: Target::Unit(foe), queued: false };
    let run = Run { label: "стоя".to_owned(), first: enter::leaders(engine, me, &[enemy]).into_iter().chain([Command::Refresh { player: me }, Command::Refresh { player: enemy }, attack]).collect(), timed: Vec::new() };
    engine.lessons.drills.phase = Phase::Reading;
    engine.lessons.drills.open = false;
    runs::start_at(engine, Whose::Drill, from, from + seconds * LOOPS as u32, vec![run]);
}
/// It is known; now the attempt itself.
pub fn stood(engine: &mut Engine, done: &[runs::Done]) {
    let drills = &mut engine.lessons.drills;
    drills.standing = done.first().and_then(|done| done.scores.get(&drills.me)).map(|score| score.damage);
    drills.phase = Phase::None;
    if drills.standing.is_none_or(|damage| damage <= 0.0) {
        (drills.standing, drills.open) = (None, true);
        engine.refused = Some(("Герой не достаёт до врага: поставьте их ближе".to_owned(), std::time::Instant::now()));
    } else if let Err(why) = begin(engine) {
        engine.refused = Some((why, std::time::Instant::now()));
    }
}
fn leave(engine: &mut Engine) {
    in_turn(engine, Command::Pause);
    (engine.lessons.drills.phase, engine.lessons.drills.open) = (Phase::None, true);
}

pub fn go_on(engine: &mut Engine) {
    let drills = &mut engine.lessons.drills;
    if let Some(Ok(card)) = drills.card_to_come.as_ref().map(Receiver::try_recv) {
        drills.card = card;
        if !drills.card.iter().any(|button| button.slot == drills.slot) {
            drills.slot = drills.card.first().map(|button| button.slot.clone()).unwrap_or_default();
        }
    }
    if drills.open && drills.enemy != 0 && drills.card_of != drills.enemy {
        let enemy = drills.enemy;
        let seen = engine.seen();
        let kind = engine_ui::hero_of_player(engine, enemy).and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag)).and_then(|unit| seen.kinds.get(&unit.kind)).cloned();
        if let Some(kind) = kind {
            let to_come = engine_ui::in_the_background(engine, move |shared| {
                let data = Data { shared };
                let own = |button: &Button| button.slot.starts_with("Ability") || button.slot.starts_with("Heroic") || button.slot.starts_with("Trait");
                let mut card: Vec<Button> = data::card(&data, &kind)?.into_iter().filter(own).collect();
                // of the buttons of one key the first one: `Press` takes the one that is there
                let mut slots = std::collections::BTreeSet::new();
                card.retain(|button| slots.insert(button.slot.clone()));
                card.sort_by(|a, b| a.slot.cmp(&b.slot));
                for button in &mut card {
                    button.icon = data.ask(data::BUTTONS, &button.face, &["Icon".to_owned()])?.remove(0);
                }
                Some(card)
            });
            (engine.lessons.drills.card_of, engine.lessons.drills.card_to_come) = (enemy, Some(to_come));
        }
    }
    match engine.lessons.drills.phase {
        Phase::Going => {
            let Some(at) = now(engine).filter(|at| *at >= engine.lessons.drills.to) else { return };
            in_turn(engine, Command::Pause);
            runs::count(engine, |engine, scores| engine.lessons.drills.after = Some(scores));
            write_on(engine, at);
        }
        Phase::Written(until) if now(engine).is_some_and(|at| at >= until) => engine.lessons.drills.phase = Phase::Reading,
        Phase::Reading if engine.lessons.runs.is_none() => read(engine),
        _ => {}
    }
}
fn write_on(engine: &mut Engine, at: u32) {
    in_turn(engine, Command::Seek(at + MORE));
    (engine.lessons.drills.phase, engine.lessons.drills.reading) = (Phase::Written(at + MORE), None);
}
fn read(engine: &mut Engine) {
    let at = now(engine);
    let drills = &mut engine.lessons.drills;
    match drills.reading.as_ref().map(Receiver::try_recv) {
        Some(Ok(None)) if at.is_some_and(|at| at < drills.to + MOST) => write_on(engine, at.unwrap_or(0)),
        Some(Ok(told)) => {
            (drills.phase, drills.reading, drills.open) = (Phase::None, None, true);
            match told {
                Some(told) => drills.attempts.push(told),
                None => engine.refused = Some(("Такты матча не читаются".to_owned(), std::time::Instant::now())),
            }
        }
        Some(Err(TryRecvError::Disconnected)) => (drills.phase, drills.reading, drills.open) = (Phase::None, None, true),
        Some(Err(TryRecvError::Empty)) => {}
        None => {
            let (Some(after), Some(from)) = (drills.after.clone(), drills.from) else { return };
            let (kind, me, enemy, to) = (drills.kind, drills.me, drills.enemy, drills.to);
            let damage = after.get(&me).map_or(0.0, |score| score.damage) - drills.before.get(&me).map_or(0.0, |score| score.damage);
            let (stream, heroes, kinds) = (engine.lessons.match_.stream.clone(), runs::heroes(engine), engine.seen().kinds);
            let drills = &engine.lessons.drills;
            let ability = drills.card.iter().find(|button| button.slot == drills.slot).map(|button| button.ability.clone()).unwrap_or_default();
            let work = move |data: &Data| score(data, &stream, kind, [me, enemy], &heroes, &kinds, [from, to], damage, &ability);
            engine.lessons.drills.reading = Some(engine_ui::in_the_background(engine, move |shared| Some(work(&Data { shared }))));
        }
    }
}
fn score(data: &Data, stream: &std::path::PathBuf, kind: Kind, [me, enemy]: [u8; 2], heroes: &[(u32, u8)], kinds: &HashMap<u32, String>, [from, to]: [u32; 2], damage: f32, ability: &str) -> Option<Told> {
    match kind {
        Kind::Dodge => {
            let mut casts = timing::casts(data, stream, enemy, heroes, kinds, [from, to], true)?;
            casts.retain(|cast| cast.ability == ability);
            casts.sort_by_key(|cast| cast.at);
            Some(Told::Dodge(casts.iter().map(|cast| cast.hit.is_none_or(|hit| hit.1 != me)).collect()))
        }
        Kind::Combo => {
            let mut casts: Vec<Cast> = timing::casts(data, stream, me, heroes, kinds, [from, to], true)?;
            casts.sort_by_key(|cast| cast.at);
            let (first, last) = (casts.first().map_or(from, |cast| cast.at), casts.iter().map(|cast| cast.done).max().unwrap_or(from));
            let idle = casts.windows(2).map(|two| two[1].at.saturating_sub(two[0].done)).sum();
            Some(Told::Combo { icons: casts.into_iter().map(|cast| cast.icon).collect(), long: last - first, idle, damage })
        }
        Kind::Attacks => {
            let frames = tape::read(stream, from, to).ok()??;
            let place = |frame: &tape::Frame| frame.rows().find(|row| row.player == me && heroes.iter().any(|hero| hero.0 == row.tag)).map(|row| row.at);
            let moved = frames.windows(2).filter(|two| place(&two[0]) != place(&two[1])).count();
            Some(Told::Attacks { damage, moved: moved as f32 / (frames.len() - 1).max(1) as f32 })
        }
    }
}

/// How it goes; under the portraits.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, whole: Rect, size: Vec2) {
    let drills = &engine.lessons.drills;
    if drills.phase == Phase::None {
        return;
    }
    let left = now(engine).map_or(0, |at| drills.to.saturating_sub(at.max(drills.from.unwrap_or(0)))) as f32 / LOOPS;
    let name = match drills.kind {
        Kind::Dodge => "Увороты",
        Kind::Combo => "Комбо",
        Kind::Attacks => "Атаки на ходу",
    };
    let text = match drills.phase {
        Phase::Reading if engine.lessons.runs.is_some() => format!("{name}: движок считает урон стоя…"),
        Phase::Reading => format!("{name}: считаю…"),
        _ => format!("{name}: ещё {left:.0} с"),
    };
    let below = engine.shared.talk.layout().portraits / size.y * whole.height();
    let p = kit::pal(ui);
    egui::Area::new(egui::Id::new("lesson drill")).order(egui::Order::Middle).pivot(Align2::CENTER_TOP).fixed_pos(whole.center_top() + Vec2::new(0.0, below + 8.0)).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(kit::semibold(text, 14.0).color(p.text));
                if engine.lessons.runs.is_none() {
                    if kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Заново", false).clicked() {
                        if let Err(why) = begin(engine) {
                            engine.refused = Some((why, std::time::Instant::now()));
                        }
                    }
                    if kit::icon_button(ui, icons::X, false, true, "Закончить", None).clicked() {
                        leave(engine);
                    }
                }
            });
        });
    });
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.lessons.drills.open) else { return };
    let led = engine.tactics.player;
    let drills = &mut engine.lessons.drills;
    if drills.me == 0 {
        drills.me = led.max(1);
        drills.enemy = if drills.me <= 5 { 6 } else { 1 };
    }
    let was = (drills.kind, drills.me, drills.enemy, drills.seconds, drills.slot.clone());
    let (mut open, mut kind, mut me, mut enemy, mut seconds, mut slot) = (true, was.0, was.1, was.2, was.3, was.4.clone());
    let (card, attempts, standing, begun) = (drills.card.clone(), drills.attempts.clone(), drills.standing, drills.from);
    let ready = now(engine).is_some() && engine.lessons.runs.is_none();
    let when = begun.map(|from| time(engine, from));
    let (mut go, mut new) = (false, false);
    kit::window(egui_phosphor::regular::BARBELL, "Тренажёры", "lesson drills window").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        ui.set_max_width(400.0); // else a separator keeps the window as wide as it once was
        ui.spacing_mut().item_spacing.y = 8.0;
        let mut k = kind as u8;
        kit::segmented(ui, "lesson-drill-kind", &mut k, &[(0, "Увороты", None), (1, "Комбо", None), (2, "Атаки на ходу", None)]);
        kind = [Kind::Dodge, Kind::Combo, Kind::Attacks][usize::from(k.min(2))];
        super::pair(ui, app, &mut me, &mut enemy);
        if kind == Kind::Dodge {
            ui.horizontal(|ui| {
                ui.label(RichText::new("От чего").size(13.5).color(p.text));
                for button in &card {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
                    let picked = slot == button.slot;
                    if let Some(texture) = ui::ability_icon_id(ui.ctx(), app, &button.icon) {
                        egui::Image::new((texture, rect.size())).corner_radius(6).tint(egui::Color32::from_gray(if picked || response.hovered() { 255 } else { 130 })).paint_at(ui, rect);
                    }
                    ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(if picked { 2.5_f32 } else { 1.0 }, if picked { p.gold } else { p.stroke }), egui::StrokeKind::Inside);
                    if response.clicked() {
                        slot = button.slot.clone();
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            let (label, of) = if kind == Kind::Dodge { ("Раз в", PAUSES) } else { ("Длина", LONGS) };
            if !of.iter().any(|(value, _)| *value == seconds) {
                seconds = of[1].0;
            }
            ui.label(RichText::new(label).size(13.5).color(p.text));
            kit::segmented(ui, "lesson-drill-seconds", &mut seconds, &of.map(|(value, name)| (value, name, None)));
        });
        ui.horizontal(|ui| {
            let fits = ready && (me <= 5) != (enemy <= 5) && (kind != Kind::Dodge || !slot.is_empty());
            let label = when.as_ref().map_or("Начать отсюда".to_owned(), |when| format!("Ещё раз с {when}"));
            ui.add_enabled_ui(fits, |ui| go = kit::button(ui, Some(icons::TARGET), &label, true).clicked());
            if begun.is_some() {
                new = kit::button(ui, Some(icons::MAP_PIN), "Другое место", false).clicked();
            }
        });
        if !attempts.is_empty() {
            ui.separator();
            result(ui, app, &attempts, standing);
        }
    });
    let Some(engine) = &mut app.engine else { return };
    let drills = &mut engine.lessons.drills;
    if new || (kind, me, enemy, seconds, &slot) != (was.0, was.1, was.2, was.3, &was.4) {
        // attempts at something else say nothing about this; the place stays unless another one is wanted
        let from = drills.from.filter(|_| !new);
        drills.forget();
        drills.from = from;
    }
    (drills.open, drills.kind, drills.me, drills.enemy, drills.seconds, drills.slot) = (open, kind, me, enemy, seconds, slot);
    if go {
        if let Err(why) = begin(engine) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
}
fn seconds_of(loops: u32) -> String {
    format!("{:.1} с", loops as f32 / LOOPS)
}
/// The last attempts, the newest first, and the best one's mark.
fn result(ui: &mut egui::Ui, app: &mut NativeApp, attempts: &[Told], standing: Option<f32>) {
    let p = kit::pal(ui);
    // the higher the better
    let worth = |told: &Told| match told {
        Told::Dodge(all) => all.iter().filter(|dodged| **dodged).count() as f32 / all.len().max(1) as f32,
        Told::Combo { damage, .. } => *damage,
        Told::Attacks { damage, .. } => *damage,
    };
    let best = attempts.iter().map(worth).fold(f32::MIN, f32::max);
    for (k, told) in attempts.iter().enumerate().rev().take(6) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(format!("{}.", k + 1)).size(13.0).color(p.text_secondary));
            match told {
                Told::Dodge(all) => {
                    ui.label(kit::semibold(format!("{} из {}", all.iter().filter(|dodged| **dodged).count(), all.len()), 13.5).color(p.text));
                    for dodged in all {
                        ui.label(RichText::new(if *dodged { icons::CHECK_CIRCLE } else { icons::X_CIRCLE }).size(17.0).color(if *dodged { p.success } else { p.danger }));
                    }
                }
                Told::Combo { icons, long, idle, damage } => {
                    for icon in icons.iter().take(10) {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                        if let Some(texture) = ui::ability_icon_id(ui.ctx(), app, icon) {
                            egui::Image::new((texture, rect.size())).corner_radius(5).paint_at(ui, rect);
                        }
                    }
                    ui.label(RichText::new(format!("за {}, пауз {}, урон {damage:.0}", seconds_of(*long), seconds_of(*idle))).size(13.0).color(p.text));
                }
                Told::Attacks { damage, moved } => {
                    let part = standing.map_or(String::new(), |standing| format!(" ({:.0}% от урона стоя)", damage / standing * 100.0));
                    ui.label(RichText::new(format!("урон {damage:.0}{part}, в движении {:.0}% времени", moved * 100.0)).size(13.0).color(p.text));
                }
            }
            if attempts.len() > 1 && worth(told) == best {
                ui.label(RichText::new(icons::TROPHY).size(15.0).color(p.gold));
            }
        });
    }
}

/// drills [dodge|combo|attacks <me> <enemy> <seconds> [<slot>] | go | leave]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.drills.open ^= true,
        ["go"] => begin(engine)?,
        ["leave"] => leave(engine),
        [kind, me, enemy, seconds, slot @ ..] => {
            let number = |word: &str| word.parse::<u8>().ok().filter(|player| (1..=10).contains(player)).ok_or("a player's number");
            let kind = match *kind {
                "dodge" => Kind::Dodge,
                "combo" => Kind::Combo,
                "attacks" => Kind::Attacks,
                _ => return Err("dodge, combo or attacks".to_owned()),
            };
            let (me, enemy) = (number(me)?, number(enemy)?);
            let drills = &mut engine.lessons.drills;
            drills.forget();
            (drills.open, drills.kind, drills.me, drills.enemy, drills.seconds) = (true, kind, me, enemy, seconds.parse().map_err(|_| "seconds")?);
            if let Some(slot) = slot.first() {
                drills.slot = (*slot).to_owned();
            }
        }
        _ => return Err("drills <kind> <me> <enemy> <seconds> [<slot>] | go | leave".to_owned()),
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
