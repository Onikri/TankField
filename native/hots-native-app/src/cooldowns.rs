//! The buttons of all ten heroes and what is left till each can be pressed again: beside the heroes in the two teams' lists, over their heads
//! (ar/fight.rs) and below the pictures of the cameras beside the main one (eyes.rs). All of it is what the game itself answers for the hero of
//! a player (look.rs, `Ask::State`), asked for five times a second; between two answers the time goes on by the match.
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, TextureId, Vec2};
use crate::engine_ui::{self, Button};
use crate::engine_view::{Engine, Stage};
use crate::{theme, NativeApp};
use hots_play::play::surface::look::{Answer, Ask, State};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_millis(200);

#[derive(Default)]
struct Hero {
    /// His unit and its kind: another kind has other buttons (Deathwing in the air).
    unit: (u32, u32),
    card: Arc<Vec<Button>>,
    state: State,
    /// The loop the state is of.
    at: f64,
    asked: Option<u64>,
    since: Option<Instant>,
}
#[derive(Default)]
pub struct Cooldowns {
    heroes: [Hero; 11],
    /// By the unit's name. An empty one is being read.
    cards: HashMap<String, Arc<Vec<Button>>>,
    coming: HashMap<String, Receiver<Vec<Button>>>,
    icons: HashMap<String, TextureId>,
}
/// A button as it is to be seen now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub icon: Option<TextureId>,
    /// Q, W, E, R, D or 1.
    pub key: &'static str,
    /// Seconds left, and of how many.
    pub left: f32,
    pub whole: f32,
    pub charges: Option<(i32, i32)>,
    /// It is not to be pressed for another reason: a stun, no mana.
    pub barred: bool,
}
impl Shown {
    pub fn is_ready(&self) -> bool {
        self.left <= 0.0 || self.charges.is_some_and(|(left, _)| left > 0)
    }
    /// The part of the time that is still to go.
    fn part(&self) -> f32 {
        if self.is_ready() || self.whole <= 0.0 { 0.0 } else { (self.left / self.whole).clamp(0.0, 1.0) }
    }
}

/// Before the picture is painted: the questions, the answers, and the buttons' pictures.
pub fn follow(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.stage == Stage::Running && engine.tactics.knows_the_heroes()) else { return };
    let seen = engine.seen();
    let now = engine.position().unwrap_or(0.0);
    let units: Vec<(u8, u32, u32)> = (1..=10u8).filter_map(|player| {
        let tag = engine_ui::hero_of_player(engine, player)?;
        Some((player, tag, seen.units.iter().find(|unit| unit.tag == tag)?.kind))
    }).collect();
    let mut all = std::mem::take(&mut engine.cooldowns);
    all.coming.retain(|name, from| match from.try_recv() {
        Ok(card) => {
            all.cards.insert(name.clone(), Arc::new(card));
            false
        }
        Err(TryRecvError::Empty) => true,
        Err(TryRecvError::Disconnected) => false,
    });
    // one question a picture: ten at once would be seen
    let mut may_ask = true;
    for player in 1..=10u8 {
        let hero = &mut all.heroes[usize::from(player)];
        let Some((_, tag, kind)) = units.iter().find(|one| one.0 == player) else {
            *hero = Hero::default();
            continue;
        };
        if hero.unit != (*tag, *kind) {
            *hero = Hero { unit: (*tag, *kind), ..Hero::default() };
        }
        if hero.card.is_empty() {
            let Some(name) = seen.kinds.get(kind) else { continue };
            match all.cards.get(name) {
                Some(card) if !card.is_empty() => hero.card = card.clone(),
                Some(_) => {}
                None if all.coming.is_empty() => {
                    all.cards.insert(name.clone(), Arc::default());
                    let unit = name.clone();
                    all.coming.insert(name.clone(), engine_ui::in_the_background(engine, move |shared| engine_ui::read_card(shared, &unit)));
                }
                None => {}
            }
            continue;
        }
        if let Some(Answer::State(state)) = hero.asked.and_then(|ask| engine.told(ask)) {
            (hero.state, hero.at, hero.asked) = (state, now, None);
        }
        if may_ask && hero.asked.is_none() && hero.since.is_none_or(|since| since.elapsed() >= EVERY) {
            may_ask = false;
            let buttons = hero.card.iter().map(|button| (button.ability.clone(), button.index)).collect();
            hero.asked = Some(engine.ask(Ask::State { unit: *tag, player, buttons, talents: Vec::new() }));
            hero.since = Some(Instant::now());
        }
    }
    let wanted: Vec<String> = all.heroes.iter().flat_map(|hero| hero.card.iter()).map(|button| button.icon.clone()).filter(|icon| !icon.is_empty() && !all.icons.contains_key(icon)).collect();
    for icon in wanted {
        if let Some(texture) = app.runtime_ui_assets.texture(context, &icon) {
            all.icons.insert(icon, texture);
        }
    }
    if let Some(engine) = &mut app.engine {
        engine.cooldowns = all;
    }
}

/// The buttons of this player's hero, in the order of the game's panel; empty until they are known.
pub fn of(engine: &Engine, player: u8) -> Vec<Shown> {
    let Some(hero) = engine.cooldowns.heroes.get(usize::from(player)) else { return Vec::new() };
    let passed = ((engine.position().unwrap_or(hero.at) - hero.at) / 16.0).max(0.0) as f32;
    engine_ui::shown_buttons(&hero.card, &hero.state)
        .into_iter()
        .filter_map(|k| {
            let (button, ready) = (&hero.card[k], hero.state.buttons.get(k)?);
            Some(Shown {
                icon: engine.cooldowns.icons.get(&button.icon).copied(),
                key: crate::ar::fight::letter(&button.slot),
                left: (ready.cooldown - passed).max(0.0),
                whole: ready.whole,
                charges: ready.charges,
                barred: !ready.enabled || !ready.paid,
            })
        })
        .collect()
}
/// The heroic ability alone: the first thing one asks before a fight.
pub fn heroic(engine: &Engine, player: u8) -> Option<Shown> {
    of(engine, player).into_iter().find(|one| one.key == "R")
}
pub fn report(engine: &Engine) -> serde_json::Value {
    (1..=10u8).map(|player| of(engine, player).iter().map(|one| format!("{} {:.1}/{:.0}{}", one.key, one.left, one.whole, one.charges.map_or(String::new(), |(left, most)| format!(" {left} of {most}")))).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().into()
}

/// How far the row goes with sides of this length.
pub fn width(count: usize, side: f32) -> f32 {
    count as f32 * (side + gap(side)) - gap(side)
}
fn gap(side: f32) -> f32 {
    (side * 0.12).round().max(2.0)
}
/// A row of them, from its upper left corner on. `shown`: how much of it is there, 0 to 1.
pub fn paint(painter: &egui::Painter, all: &[Shown], from: Pos2, side: f32, shown: f32) {
    for (k, one) in all.iter().enumerate() {
        single(painter, one, Rect::from_min_size(from + Vec2::new(k as f32 * (side + gap(side)), 0.0), Vec2::splat(side)), shown);
    }
}
fn single(painter: &egui::Painter, one: &Shown, rect: Rect, shown: f32) {
    let faded = |color: Color32| color.gamma_multiply(shown);
    let (side, ready) = (rect.width(), one.is_ready());
    let round = (side * 0.2).round();
    painter.rect_filled(rect.expand(1.0), round + 1.0, faded(Color32::from_black_alpha(220)));
    let light = if !ready { Color32::from_gray(118) } else if one.barred { Color32::from_gray(165) } else { Color32::WHITE };
    match one.icon {
        Some(icon) => {
            let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.add(egui::epaint::RectShape::filled(rect, round, faded(light)).with_texture(icon, whole));
        }
        None => {
            painter.text(rect.center(), Align2::CENTER_CENTER, one.key, FontId::new(side * 0.55, theme::semibold()), faded(light));
        }
    }
    if !ready {
        sweep(&painter.with_clip_rect(painter.clip_rect().intersect(rect)), rect, one.part(), faded(Color32::from_black_alpha(150)));
        let text = if one.left < 9.95 && side >= 26.0 { format!("{:.1}", one.left).replace('.', ",") } else { format!("{:.0}", one.left.ceil()) };
        let font = FontId::new((side * if text.len() > 2 { 0.44 } else { 0.56 }).max(9.0), theme::semibold());
        for off in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0)] {
            painter.text(rect.center() + off, Align2::CENTER_CENTER, &text, font.clone(), faded(Color32::from_black_alpha(230)));
        }
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, faded(Color32::WHITE));
    }
    // the great one stands out as soon as it is there
    let edge = if one.key == "R" && ready && !one.barred { Color32::from_rgb(255, 205, 92) } else { Color32::from_white_alpha(if ready { 70 } else { 28 }) };
    painter.rect_stroke(rect, round, Stroke::new(if side >= 26.0 { 1.5_f32 } else { 1.0 }, faded(edge)), egui::StrokeKind::Inside);
    if let Some((left, _)) = one.charges.filter(|(_, most)| *most > 1) {
        let at = rect.right_bottom() - Vec2::splat(side * 0.16);
        painter.circle_filled(at, side * 0.24, faded(Color32::from_black_alpha(235)));
        painter.text(at, Align2::CENTER_CENTER, left, FontId::new((side * 0.36).max(8.0), theme::semibold()), faded(Color32::WHITE));
    }
}
/// The part that is still to go, as a hand of a clock leaves it: from the top on, the way a clock goes.
fn sweep(painter: &egui::Painter, rect: Rect, part: f32, color: Color32) {
    if part <= 0.0 {
        return;
    }
    let far = rect.width() * 0.75; // over the corners, the clip cuts it
    let at = |turn: f32| {
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        rect.center() + Vec2::new(sin, -cos) * far
    };
    let from = 1.0 - part;
    let steps = (part * 32.0).ceil().max(1.0) as usize;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color);
    for k in 0..=steps {
        mesh.colored_vertex(at(from + part * k as f32 / steps as f32), color);
    }
    for k in 1..=steps as u32 {
        mesh.add_triangle(0, k, k + 1);
    }
    painter.add(mesh);
}

/// In a row of a team's list, in the place of the hero's role. False: they are not known yet.
pub fn in_the_list(painter: &egui::Painter, engine: &Engine, player: u8, from: Pos2, wide: f32) -> bool {
    let all = of(engine, player);
    if all.is_empty() {
        return false;
    }
    let most = all.len().min(7);
    let side = ((wide + 2.0) / most as f32 - 2.0).floor().min(21.0);
    if side < 12.0 {
        return false;
    }
    paint(painter, &all[..most], from, side, 1.0);
    true
}
/// On the round picture of a list that is folded: whether the heroic ability is there.
pub fn on_the_face(painter: &egui::Painter, engine: &Engine, player: u8, face: Rect) {
    let Some(one) = heroic(engine, player) else { return };
    let at = face.right_bottom() - Vec2::splat(6.0);
    let (fill, text, color) = if one.is_ready() { (Color32::from_rgb(255, 205, 92), "R".to_owned(), Color32::from_rgb(40, 26, 0)) } else { (Color32::from_rgb(24, 28, 36), format!("{:.0}", one.left.ceil()), Color32::WHITE) };
    painter.circle(at, 9.0, fill, Stroke::new(1.0_f32, Color32::from_black_alpha(200)));
    painter.text(at, Align2::CENTER_CENTER, text, FontId::new(10.0, theme::semibold()), color);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(left: f32, whole: f32, charges: Option<(i32, i32)>) -> Shown {
        Shown { icon: None, key: "Q", left, whole, charges, barred: false }
    }
    #[test]
    fn what_runs_is_not_ready_unless_a_charge_is_left() {
        assert!(one(0.0, 0.0, None).is_ready());
        assert!(!one(3.0, 12.0, None).is_ready());
        assert!(one(3.0, 12.0, Some((1, 2))).is_ready());
        assert!(!one(3.0, 12.0, Some((0, 2))).is_ready());
    }
    #[test]
    fn the_hand_goes_from_the_whole_to_nothing() {
        assert_eq!(one(12.0, 12.0, None).part(), 1.0);
        assert_eq!(one(3.0, 12.0, None).part(), 0.25);
        assert_eq!(one(3.0, 0.0, None).part(), 0.0);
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
