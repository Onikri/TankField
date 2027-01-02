//! The enemy recorded: one plays for the enemy first and then against what one did. What is kept are the orders the enemy's hero was given, each
//! with its loop (the engine's journal has them); the match goes back to the same loop every time, so they meet the very same match, but for
//! what one's own hero does this time.
use super::course::{self, Line};
use super::{enter, now, time, LOOPS};
use crate::egui::{self, Align2, Pos2, Rect, RichText, Vec2};
use crate::engine_view::Engine;
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::Command;
use std::hash::{BuildHasher, Hasher};

struct Take {
    /// The loop at which it was over.
    to: u32,
    orders: Vec<Line>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    None,
    Records,
    /// Against this one.
    Plays(usize),
}
#[derive(Default)]
pub struct Duel {
    pub open: bool,
    me: u8,
    enemy: u8,
    /// Where all of them begin.
    from: Option<u32>,
    takes: Vec<Take>,
    by_chance: bool,
    next: usize,
    phase: Phase,
}
impl Duel {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "me": self.me, "enemy": self.enemy, "from": self.from, "phase": format!("{:?}", self.phase), "by_chance": self.by_chance,
            "takes": self.takes.iter().map(|take| serde_json::json!({ "to": take.to, "orders": take.orders })).collect::<Vec<_>>(),
        })
    }
    pub fn is_on(&self) -> bool {
        self.phase != Phase::None
    }
    /// The match does not come to its loop as it was any more.
    pub fn forget(&mut self) {
        (self.from, self.next, self.phase) = (None, 0, Phase::None);
        self.takes.clear();
    }
    pub fn rest(&mut self) {
        self.phase = Phase::None;
    }
    pub fn begins_at(&self) -> Option<u32> {
        self.from
    }
}

/// One plays for the enemy from here on, or from where the others were recorded.
fn record(engine: &mut Engine) -> Result<(), String> {
    let (me, enemy) = (engine.lessons.duel.me, engine.lessons.duel.enemy);
    let from = engine.lessons.duel.from.or(now(engine)).ok_or("Матч ещё перематывается")?;
    engine.lessons.duel.from = Some(from);
    super::only(engine, Some(super::Going::Duel));
    enter::stand(engine, from, enemy, &[me]);
    engine.lessons.duel.phase = Phase::Records;
    engine.lessons.duel.open = false;
    course::in_turn(engine, Command::Play);
    Ok(())
}
/// What was done for the enemy up to here is kept.
fn finish(engine: &mut Engine) {
    let (Some(from), Some(to)) = (engine.lessons.duel.from, now(engine)) else { return };
    course::in_turn(engine, Command::Pause);
    engine.lessons.duel.phase = Phase::None;
    engine.lessons.duel.open = true;
    course::with_journal(engine, move |engine, journal| {
        // nobody else was given orders since
        let orders: Vec<Line> = journal.into_iter().filter(|line| line.0 >= from && line.1.starts_with("order ")).collect();
        if orders.is_empty() {
            engine.refused = Some(("В записи нет ни одного приказа".to_owned(), std::time::Instant::now()));
        } else {
            engine.lessons.duel.takes.push(Take { to, orders });
        }
    });
}
fn play(engine: &mut Engine, take: usize) {
    super::only(engine, Some(super::Going::Duel));
    let duel = &mut engine.lessons.duel;
    let (Some(from), Some(orders)) = (duel.from, duel.takes.get(take).map(|take| take.orders.clone())) else { return };
    (duel.phase, duel.open) = (Phase::Plays(take), false);
    let (me, enemy) = (duel.me, duel.enemy);
    enter::stand(engine, from, me, &[enemy]);
    for (at, order) in orders {
        course::at(engine, at, order);
    }
    course::in_turn(engine, Command::Play);
}
/// The next one: in their order, or any.
fn play_next(engine: &mut Engine) {
    let duel = &mut engine.lessons.duel;
    let count = duel.takes.len();
    if count == 0 {
        return;
    }
    let take = if duel.by_chance {
        // the match's own generators stand the same at that loop every time; these numbers are new ones each time
        (std::collections::hash_map::RandomState::new().build_hasher().finish() % count as u64) as usize
    } else {
        duel.next % count
    };
    duel.next = take + 1;
    play(engine, take);
}
fn leave(engine: &mut Engine) {
    course::in_turn(engine, Command::Pause);
    (engine.lessons.duel.phase, engine.lessons.duel.open) = (Phase::None, true);
}

/// Who one is now, and what comes next; under the portraits.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, whole: Rect, size: Vec2) {
    let phase = engine.lessons.duel.phase;
    if phase == Phase::None {
        return;
    }
    let duel = &engine.lessons.duel;
    let gone = now(engine).zip(duel.from).map_or(0, |(at, from)| at.saturating_sub(from)) as f32 / LOOPS;
    let name = &engine.lessons.match_.names[usize::from(duel.enemy)];
    let (text, is_over) = match phase {
        Phase::Plays(take) => {
            let long = duel.takes.get(take).zip(duel.from).map_or(0, |(take, from)| take.to - from) as f32 / LOOPS;
            (format!("{name}, запись {}: {:.1} из {long:.1} с", take + 1, gone.min(long)), gone >= long)
        }
        _ => (format!("Играете за врага, {name}: {gone:.1} с"), false),
    };
    let below = engine.shared.talk.layout().portraits / size.y * whole.height();
    let p = kit::pal(ui);
    egui::Area::new(egui::Id::new("lesson duel")).order(egui::Order::Middle).pivot(Align2::CENTER_TOP).fixed_pos(whole.center_top() + Vec2::new(0.0, below + 8.0)).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if phase == Phase::Records {
                    ui.label(RichText::new(icons::RECORD).size(16.0).color(p.danger));
                }
                ui.label(kit::semibold(text, 14.0).color(p.text));
                if phase == Phase::Records {
                    if kit::button(ui, Some(icons::CHECK), "Готово", true).clicked() {
                        finish(engine);
                    }
                } else if kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Ещё раз", is_over).clicked() {
                    play_next(engine);
                }
                if kit::icon_button(ui, icons::X, false, true, "Закончить", None).clicked() {
                    leave(engine);
                }
            });
        });
    });
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.lessons.duel.open) else { return };
    let led = engine.tactics.player;
    let duel = &mut engine.lessons.duel;
    if duel.me == 0 {
        duel.me = led.max(1);
        duel.enemy = if duel.me <= 5 { 6 } else { 1 };
    }
    let (mut open, mut me, mut enemy, mut by_chance) = (true, duel.me, duel.enemy, duel.by_chance);
    let (from, takes) = (duel.from, duel.takes.iter().map(|take| (take.to, take.orders.len())).collect::<Vec<_>>());
    let ready = now(engine).is_some() && engine.lessons.runs.is_none();
    let when = from.map(|from| time(engine, from));
    let pair = [enemy, me].map(|player| engine.lessons.match_.names[usize::from(player)].clone());
    let (mut go, mut add, mut new, mut one, mut away) = (false, false, false, None, None);
    kit::window(egui_phosphor::regular::SWORD, "Запись противника", "lesson duel window").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        if takes.is_empty() {
            super::pair(ui, app, &mut me, &mut enemy);
        } else {
            ui.label(RichText::new(format!("{} против {}, с {}", pair[1], pair[0], when.unwrap_or_default())).size(13.5).color(p.text));
            for (k, (to, orders)) in takes.iter().enumerate() {
                ui.horizontal(|ui| {
                    let long = (to - from.unwrap_or(0)) as f32 / LOOPS;
                    ui.add_sized(Vec2::new(250.0, 26.0), egui::Label::new(RichText::new(format!("Запись {}: {long:.1} с, приказов: {orders}", k + 1)).size(13.0).color(p.text)).halign(egui::Align::LEFT));
                    if kit::icon_button(ui, icons::PLAY, false, ready, "Играть против этой", None).clicked() {
                        one = Some(k);
                    }
                    if kit::icon_button(ui, icons::TRASH, false, true, "Удалить", None).clicked() {
                        away = Some(k);
                    }
                });
            }
            if takes.len() > 1 {
                let mut order = u8::from(by_chance);
                kit::segmented(ui, "lesson-duel-order", &mut order, &[(0, "По очереди", None), (1, "Случайно", None)]);
                by_chance = order == 1;
            }
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(ready && (me <= 5) != (enemy <= 5), |ui| {
                if !takes.is_empty() {
                    go = kit::button(ui, Some(icons::SWORD), "Играть против записи", true).clicked();
                }
                add = kit::button(ui, Some(icons::RECORD), if takes.is_empty() { "Записать врага" } else { "Ещё запись" }, takes.is_empty()).clicked();
            });
            if !takes.is_empty() {
                new = kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Сначала", false).clicked();
            }
        });
    });
    let Some(engine) = &mut app.engine else { return };
    let duel = &mut engine.lessons.duel;
    (duel.open, duel.me, duel.enemy, duel.by_chance) = (open, me, enemy, by_chance);
    if let Some(k) = away {
        duel.takes.remove(k);
    }
    if new {
        duel.forget();
    }
    if let Some(k) = one {
        play(engine, k);
    } else if go {
        play_next(engine);
    } else if add {
        if let Err(why) = record(engine) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
}

/// duel [<me> <enemy> | record | finish | play [<number>] | chance on|off | leave]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.duel.open ^= true,
        ["record"] => record(engine)?,
        ["finish"] => finish(engine),
        ["play"] => play_next(engine),
        ["play", number] => play(engine, number.parse().map_err(|_| "a number")?),
        ["chance", on] => engine.lessons.duel.by_chance = *on == "on",
        ["leave"] => leave(engine),
        [me, enemy] => {
            let number = |word: &str| word.parse::<u8>().ok().filter(|player| (1..=10).contains(player)).ok_or("a player's number");
            (engine.lessons.duel.me, engine.lessons.duel.enemy) = (number(me)?, number(enemy)?);
        }
        _ => return Err("duel <me> <enemy> | record | finish | play | chance | leave".to_owned()),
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
