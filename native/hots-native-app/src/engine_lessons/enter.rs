//! A recording is entered: from the loop shown one plays a hero oneself, the others go on by the game's own AI or by the recording; then
//! back to the recording at that loop, as if nothing had been.
//!
//! Back is exact: the engine takes the match back to a point before the loop, plays it from there and forgets what was done afterwards
//! (play/live.rs, `seek` and `begin`).
use super::course::{back_to, in_turn};
use super::{now, time};
use crate::egui::{self, Align2, Pos2, Rect, RichText, Stroke, Vec2};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::Command;

/// ailib_h.galaxy, libAIAI_ge_HeroAIDifficulty_...
const DIFFICULTIES: [(u8, &str); 5] = [(7, "Очень лёгкий"), (9, "Лёгкий"), (11, "Средний"), (12, "Очень сложный"), (13, "Элитный")];

pub struct Enter {
    open: bool,
    player: u8,
    /// By player: led by the game's AI; else by the recording.
    pub by_ai: [bool; 11],
    pub difficulty: u8,
    pub inside: Option<Inside>,
}
impl Default for Enter {
    fn default() -> Self {
        Self { open: false, player: 0, by_ai: [true; 11], difficulty: 13, inside: None }
    }
}
/// From this loop on the match is not the recorded one any more.
#[derive(Clone, Copy, Debug)]
pub struct Inside {
    pub at: u32,
    /// 0: nobody was chosen, only the recording's orders were switched off.
    pub player: u8,
}
impl Enter {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "open": self.open, "by_ai": self.by_ai[1..].to_vec(), "inside": self.inside.map(|inside| serde_json::json!({"at": inside.at, "player": inside.player})) })
    }
}

/// User input cannot change the recording. Explicit entry and scripted lessons use in_turn.
pub fn on_its_way(engine: &mut Engine, command: Command) -> Option<Command> {
    if engine.lessons.match_.recording && engine.lessons.enter.inside.is_none()
        && (hots_play::play::live::changes(&command)
            || matches!(command, Command::Journal { save: false, .. } | Command::Arena { save: false, .. })) {
        return None;
    }
    match command {
        Command::Recorded(true) if engine.lessons.enter.inside.is_some() => {
            back(engine);
            None
        }
        _ => Some(command),
    }
}

/// `player` is one's own from here on, or from the loop `at` on. The others go on as chosen in the window.
pub fn enter(engine: &mut Engine, player: u8, at: Option<u32>) -> Result<(), String> {
    let from = match (at, engine.lessons.enter.inside) {
        (Some(at), _) => at,
        (None, Some(inside)) => inside.at, // another hero from the same loop
        (None, None) => now(engine).ok_or("Матч ещё перематывается")?,
    };
    back(engine);
    super::only(engine, None);
    engine_ui::lead(engine, player)?;
    engine.sandbox = true;
    engine.lessons.enter.inside = Some(Inside { at: from, player });
    in_turn(engine, Command::Pause);
    if at.is_some() {
        in_turn(engine, Command::Seek(from));
    }
    let by_ai = engine.lessons.enter.by_ai;
    let others: Vec<u8> = (1..=10).filter(|other| *other != player).collect();
    if others.iter().all(|other| by_ai[usize::from(*other)]) {
        in_turn(engine, Command::Recorded(false)); // nobody listens to the recording: the match may go on behind its end
    } else {
        in_turn(engine, Command::RecordedOf { player, on: false });
    }
    for other in others.into_iter().filter(|other| by_ai[usize::from(*other)]) {
        led_by(engine, other, true);
    }
    engine.lessons.enter.open = false;
    Ok(())
}
/// The match at the loop `from` as it came there, with `player` one's own; those of `still` hear nobody, the others go on as chosen in the window
/// (in a sandbox as they did).
pub fn stand(engine: &mut Engine, from: u32, player: u8, still: &[u8]) {
    let recording = engine.lessons.match_.recording;
    if recording {
        let inside = engine.lessons.enter.inside.map_or(from, |inside| inside.at.min(from));
        engine.lessons.enter.inside = Some(Inside { at: inside, player });
        engine.sandbox = true;
    }
    back_to(engine, from);
    for command in leaders(engine, player, still) {
        in_turn(engine, command);
    }
    engine.tactics.player = player;
    let _ = engine_ui::lead(engine, player); // or as soon as the hero is there
}
/// Who leads whom from then on.
pub fn leaders(engine: &mut Engine, player: u8, still: &[u8]) -> Vec<Command> {
    let recording = engine.lessons.match_.recording;
    let mut commands = Vec::new();
    for one in 1..=10u8 {
        let stands = engine_ui::hero_of_player(engine, one).is_some();
        let ai = &mut engine.box_of_sand.led_by_ai[usize::from(one)];
        if one == player || still.contains(&one) {
            if recording {
                commands.push(Command::RecordedOf { player: one, on: false });
            }
            // on the client's own map the game's AI has the heroes nobody plays, and nobody has told the client
            if std::mem::take(ai) || (!recording && stands) {
                commands.push(Command::Ai { player: one, on: false, difficulty: 0 });
            }
        } else if recording {
            *ai = engine.lessons.enter.by_ai[usize::from(one)];
            commands.push(Command::RecordedOf { player: one, on: !*ai });
            if *ai {
                commands.push(Command::Ai { player: one, on: true, difficulty: engine.lessons.enter.difficulty });
            }
        }
    }
    commands
}
/// One of the others goes on by the game's AI or by the recording.
fn led_by(engine: &mut Engine, player: u8, ai: bool) {
    in_turn(engine, Command::RecordedOf { player, on: !ai });
    in_turn(engine, Command::Ai { player, on: ai, difficulty: engine.lessons.enter.difficulty });
    engine.box_of_sand.led_by_ai[usize::from(player)] = ai;
}
/// The recording again, at the loop where it was left.
pub fn back(engine: &mut Engine) {
    let Some(inside) = engine.lessons.enter.inside.take() else { return };
    if engine.lessons.duel.begins_at().is_some_and(|from| from > inside.at) {
        engine.lessons.duel.forget();
    }
    engine.sandbox = false;
    engine.box_of_sand.led_by_ai = Default::default();
    (engine.tactics.aiming, engine.tactics.placing) = (None, None);
    back_to(engine, inside.at);
    in_turn(engine, Command::Recorded(true)); // with it all that was done after that is forgotten
}

pub fn button(ui: &mut egui::Ui, engine: &mut Engine, narrow: bool) {
    if !engine.lessons.match_.recording {
        return;
    }
    let inside = engine.lessons.enter.inside.is_some();
    let (icon, label) = if inside { (icons::ARROW_U_UP_LEFT, "Вернуться к записи") } else { (icons::SIGN_IN, "Сыграть отсюда") };
    let clicked = if narrow {
        kit::icon_button(ui, icon, inside || engine.lessons.enter.open, true, label, None).clicked()
    } else {
        kit::button(ui, Some(icon), label, inside || engine.lessons.enter.open).clicked()
    };
    if clicked && inside {
        back(engine);
    } else if clicked {
        engine.lessons.enter.open ^= true;
        if engine.lessons.enter.player == 0 {
            engine.lessons.enter.player = engine.tactics.player; // the one that is watched
        }
        if engine.lessons.enter.open {
            engine.send_now(Command::Pause);
        }
    }
}

/// Where the recording was left.
pub fn on_the_way(ui: &egui::Ui, engine: &Engine, rect: Rect) {
    let Some(inside) = engine.lessons.enter.inside else { return };
    let p = kit::pal(ui);
    let x = rect.left() + rect.width() * (inside.at as f32 / engine.loops.max(1) as f32).min(1.0);
    ui.painter().line_segment([Pos2::new(x, rect.top() - 5.0), Pos2::new(x, rect.bottom() + 5.0)], Stroke::new(2.5_f32, p.gold));
}

/// Who one is, and the way back; under the portraits.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, whole: Rect, size: Vec2) {
    let Some(inside) = engine.lessons.enter.inside.filter(|_| !engine.lessons.tasks.is_on() && !engine.lessons.duel.is_on() && !engine.lessons.drills.is_on() && !engine.lessons.choice.is_on()) else { return };
    let below = engine.shared.talk.layout().portraits / size.y * whole.height();
    let name = engine.lessons.match_.names[usize::from(inside.player)].clone();
    let text = if inside.player == 0 { format!("Свои приказы с {}", time(engine, inside.at)) } else { format!("{name}: играете с {}", time(engine, inside.at)) };
    let p = kit::pal(ui);
    egui::Area::new(egui::Id::new("lesson inside")).order(egui::Order::Middle).pivot(Align2::CENTER_TOP).fixed_pos(whole.center_top() + Vec2::new(0.0, below + 8.0)).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(kit::semibold(text, 14.0).color(p.text));
                if !engine.playing && engine.seeking.is_none() && kit::button(ui, Some(icons::PLAY), "Играть", true).clicked() {
                    engine.send(Command::Play);
                }
                if inside.player != 0 && kit::button(ui, Some(icons::USERS), "Остальные", false).clicked() {
                    engine.lessons.enter.open ^= true;
                }
                if kit::button(ui, Some(icons::ARROW_U_UP_LEFT), "Вернуться к записи", false).clicked() {
                    back(engine);
                }
            });
        });
    });
}

/// How well the AI plays: the game's levels and ours above them (`MASTER` of play/tactics.rs), which thinks by our own copies of the trees, on every ground.
pub fn difficulty(ui: &mut egui::Ui, id: &str, difficulty: &mut u8) {
    let all = DIFFICULTIES.into_iter().chain([MASTER]);
    egui::ComboBox::from_id_salt(id).width(130.0).selected_text(all.clone().find(|d| d.0 == *difficulty).map_or("", |d| d.1)).show_ui(ui, |ui| {
        for (value, label) in all {
            ui.selectable_value(difficulty, value, label);
        }
    });
}
pub const MASTER: (u8, &str) = (hots_play::play::tactics::MASTER, "Мастер");

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_ref().filter(|engine| engine.lessons.enter.open && engine.lessons.match_.recording) else { return };
    let (mut open, mut player, mut by_ai, mut difficulty) = (true, engine.lessons.enter.player, engine.lessons.enter.by_ai, engine.lessons.enter.difficulty);
    let inside = engine.lessons.enter.inside;
    let (at, mut go) = (now(engine), false);
    kit::window(egui_phosphor::regular::SIGN_IN, "Вход в матч", "lesson enter").open(&mut open).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(context, |ui| {
        let p = kit::pal(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        super::faces(ui, app, &mut player, Some(&mut by_ai));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Остальные").size(13.5).color(p.text));
            let count = (1..=10).filter(|other| *other != usize::from(player) && by_ai[*other]).count();
            let rest = if player == 0 { 10 } else { 9 };
            let was = if count == rest { 1 } else if count == 0 { 2 } else { 0 };
            let mut others = was;
            kit::segmented(ui, "lesson-others", &mut others, &[(1, "ИИ игры", None), (2, "Запись", None)]);
            if others != was {
                by_ai = [others == 1; 11];
            }
            if count > 0 {
                self::difficulty(ui, "lesson-difficulty", &mut difficulty);
            }
        });
        if inside.is_some_and(|inside| inside.player == player) {
            return;
        }
        let at = inside.map(|inside| inside.at).or(at);
        let when = app.engine.as_ref().zip(at).map(|(engine, at)| format!("Играть с {}", time(engine, at)));
        ui.add_enabled_ui(player != 0 && when.is_some(), |ui| {
            go = kit::button(ui, Some(icons::SIGN_IN), when.as_deref().unwrap_or("Перемотка…"), true).clicked();
        });
    });
    let Some(engine) = &mut app.engine else { return };
    let kept = &mut engine.lessons.enter;
    let before = kept.by_ai;
    (kept.open, kept.player, kept.by_ai, kept.difficulty) = (open, player, by_ai, difficulty);
    if let Some(inside) = inside.filter(|inside| inside.player != 0) {
        for other in (1..=10u8).filter(|other| *other != inside.player && before[usize::from(*other)] != by_ai[usize::from(*other)]) {
            led_by(engine, other, by_ai[usize::from(other)]);
        }
    }
    if go {
        if let Err(why) = enter(engine, player, None) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
}

pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        ["window"] => {
            engine.lessons.enter.open ^= true;
            Ok(())
        }
        // while one plays: how another one goes on
        ["other", player, how] => {
            let player: u8 = player.parse().ok().filter(|player| (1..=10).contains(player)).ok_or("a player's number")?;
            engine.lessons.enter.by_ai[usize::from(player)] = *how == "ai";
            led_by(engine, player, *how == "ai");
            Ok(())
        }
        [player, how @ ..] => {
            let player = player.parse().map_err(|_| "a player's number")?;
            (engine.lessons.enter.by_ai, engine.lessons.enter.difficulty) = match how {
                ["ai"] => ([true; 11], 13),
                ["ai", difficulty] => ([true; 11], difficulty.parse().map_err(|_| "a difficulty")?),
                ["recording"] => ([false; 11], 13),
                _ => return Err("ai [difficulty] or recording".to_owned()),
            };
            enter(engine, player, None)
        }
        _ => Err("a player's number".to_owned()),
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
