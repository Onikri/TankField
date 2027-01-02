//! More cameras on one fight: beside the large picture up to three small ones, each with a hero, from behind him, out of his eyes or from above, and
//! below each what its hero can press now. The engine draws them (play/eyes.rs), turn and turn about with the large picture; the match is one and
//! goes on by itself. A press on a small picture puts that view into the large one.
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use crate::engine_ui;
use crate::engine_view::{Engine, Stage};
use crate::ui::{self, kit};
use crate::{cooldowns, theme, CameraMode, NativeApp};
use egui_phosphor::regular as icons;
use hots_play::play::live::Command;
use hots_play::play::surface::camera::View;
use hots_play::play::surface::eyes::MOST;
use hots_play::play::surface::person::Person;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Third,
    First,
    Above,
}
impl How {
    const ALL: [Self; 3] = [Self::Third, Self::First, Self::Above];
    fn meta(self) -> (&'static str, &'static str) {
        match self {
            Self::Third => (icons::USER_FOCUS, "Из-за спины"),
            Self::First => (icons::EYE, "Глазами героя"),
            Self::Above => (icons::TARGET, "Сверху"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Card {
    player: u8,
    how: How,
}
pub struct Eyes {
    pub open: bool,
    cards: Vec<Card>,
    /// 0 to 2: how large they are.
    size: usize,
    sent: Vec<View>,
    /// Where the heroes were seen last: one who is dead is looked for there.
    at: [[f32; 2]; 11],
}
impl Default for Eyes {
    fn default() -> Self {
        Self { open: false, cards: Vec::new(), size: 1, sent: Vec::new(), at: [[0.0; 2]; 11] }
    }
}
impl Eyes {
    /// Another match: other heroes. The engine has forgotten nothing by itself, so it hears of it anew.
    pub fn begins_anew(&mut self) {
        *self = Self { size: self.size, open: self.open, ..Self::default() };
    }
    pub fn report(&self) -> serde_json::Value {
        let [main, other] = hots_play::play::surface::eyes::takes();
        serde_json::json!({ "open": self.open, "cards": self.cards.iter().map(|card| format!("{} {:?}", card.player, card.how)).collect::<Vec<_>>(), "size": self.size,
            "main_ms": main * 1000.0, "other_ms": other * 1000.0 })
    }
}

/// In the strip below the picture, beside the other buttons.
pub fn button(ui: &mut egui::Ui, engine: &mut Engine) {
    let open = engine.eyes.open;
    if kit::icon_button_sized(ui, icons::VIDEO_CAMERA, 32.0, open, true, "Ещё камеры", None, Some("До трёх видов на один бой: из-за спины героя, его глазами или сверху. Под каждым его кнопки")).clicked() {
        engine.eyes.open = !open;
    }
}

/// A camera for this hero, or it goes again (the heroes' lists).
pub fn turn(engine: &mut Engine, player: u8) {
    let eyes = &mut engine.eyes;
    let had = eyes.open && eyes.cards.iter().any(|card| card.player == player);
    if !eyes.open {
        eyes.cards.clear();
    }
    eyes.cards.retain(|card| card.player != player);
    if !had {
        if eyes.cards.len() == MOST {
            eyes.cards.remove(0);
        }
        eyes.cards.push(Card { player, how: How::Third });
    }
    eyes.open = !eyes.cards.is_empty();
}
/// The same in his row of the list.
pub fn switch(ui: &mut egui::Ui, engine: &mut Engine, player: u8, rect: Rect) {
    let p = kit::pal(ui);
    let on = has(engine, player);
    let response = ui.interact(rect, egui::Id::new(("a camera of a hero", player)), Sense::click());
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 5.0, if on { p.accent_soft } else { p.control_hover });
    }
    let color = if on { p.accent } else if response.hovered() { p.text } else { p.text_tertiary };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icons::VIDEO_CAMERA, FontId::proportional(rect.height() * 0.66), color);
    if kit::tip(response, if on { "Убрать камеру" } else { "Своя камера" }, None, Some("Маленький вид на этого героя поверх боя, с его кнопками")).clicked() {
        turn(engine, player);
    }
}
pub fn has(engine: &Engine, player: u8) -> bool {
    engine.eyes.open && engine.eyes.cards.iter().any(|card| card.player == player)
}

/// One of each side: who does the most in the fight that is shown, else who stands nearest to the middle of the picture.
fn suggested(engine: &Engine) -> Vec<Card> {
    let seen = engine.seen();
    let at = |player: u8| engine_ui::hero_of_player(engine, player).and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag && unit.alive)).map(|unit| unit.at);
    let dealt = engine.ar.fight.bout_now(engine.position().unwrap_or(0.0) as f32);
    let middle = engine.shared.talk.cameras().shown.at;
    let far = |player: u8| at(player).map_or(f32::MAX, |at| (at[0] - middle[0]).hypot(at[1] - middle[1]));
    [1..=5u8, 6..=10u8]
        .into_iter()
        .filter_map(|mut side| match &dealt {
            Some(dealt) => side.max_by(|a, b| dealt[usize::from(*a) - 1].total_cmp(&dealt[usize::from(*b) - 1])),
            None => side.clone().filter(|player| at(*player).is_some()).min_by(|a, b| far(*a).total_cmp(&far(*b))).or(side.next()),
        })
        .map(|player| Card { player, how: How::Third })
        .collect()
}
fn view_of(engine: &mut Engine, card: Card) -> View {
    let seen = engine.seen();
    let hero = engine_ui::hero_of_player(engine, card.player).and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag));
    if let Some(unit) = hero {
        engine.eyes.at[usize::from(card.player)] = unit.at;
    }
    let (person, pitch, distance, fov) = match card.how {
        How::Third => (Some(Person::Third), 0.42, 10.5, 0.95),
        How::First => (Some(Person::First), 0.14, 1.15, 1.15),
        How::Above => (None, 1.05, 27.0, 0.60),
    };
    View { at: engine.eyes.at[usize::from(card.player)], follow: hero.map(|unit| unit.tag), yaw: 0.0, pitch, distance, fov, person: person.filter(|_| hero.is_some()), own: false }
}

/// What was done with a card.
enum Done {
    Close,
    Large,
    Is(Card),
}
/// Over the large picture at its left side. `rect`: what is free of it.
pub fn show(ui: &egui::Ui, rect: Rect, app: &mut NativeApp) {
    let alone = app.alone.on();
    let Some(engine) = app.engine.as_mut() else { return };
    let is_there = engine.eyes.open && engine.stage == Stage::Running && engine.loading.is_none() && !alone && !crate::map_editor::is_on(engine) && !engine.lessons.choice.holds_the_picture();
    if is_there && engine.eyes.cards.is_empty() {
        engine.eyes.cards = suggested(engine);
    }
    let cards = if is_there { engine.eyes.cards.clone() } else { Vec::new() };
    let views: Vec<View> = cards.iter().map(|card| view_of(engine, *card)).collect();
    // where a hero stands is the engine's to know as long as it follows him: only a view that is another one is told
    let same = |a: &View, b: &View| if a.follow.is_some() { View { at: b.at, ..*a } == *b } else { a == b };
    if views.len() != engine.eyes.sent.len() || !views.iter().zip(&engine.eyes.sent).all(|(a, b)| same(a, b)) {
        engine.eyes.sent = views.clone();
        engine.forget_other(views.len());
        engine.send_now(Command::Eyes(views));
    }
    if !is_there {
        return;
    }
    let p = ui::palette_of(app);
    let faces: Vec<Option<egui::TextureId>> = (1..=10).map(|player| engine_ui::picture(ui.ctx(), app, player, false)).collect();
    let names: Vec<String> = (1..=10).map(|player| engine_ui::hero(app, player).map_or(String::new(), |hero| hero.name)).collect();
    let lives: Vec<Option<[f32; 2]>> = (1..=10).map(|player| engine_ui::life(app, player)).collect();
    let Some(engine) = app.engine.as_mut() else { return };
    const BAR: f32 = 40.0;
    const GAP: f32 = 8.0;
    let aspect = (rect.width() / rect.height().max(1.0)).clamp(1.2, 2.2);
    // the bar of the chosen heroes lies along the picture's lower edge
    let bar = if crate::ar::moment::is_on(engine) && engine.ar.moment.chosen != 0 { 72.0 } else { 0.0 };
    let room = Vec2::new(rect.width() - 420.0, rect.height() - 20.0 - 34.0 - bar);
    let count = cards.len().max(1) as f32;
    let wide = [230.0_f32, 310.0, 420.0][engine.eyes.size].min(room.x).min((room.y / count - BAR - GAP) * aspect).max(150.0).round();
    let high = (wide / aspect).round();
    let mut done: Option<(usize, Done)> = None;
    let mut another = false;
    egui::Area::new(egui::Id::new("other cameras")).order(egui::Order::Middle).fixed_pos(rect.left_top() + Vec2::new(10.0, 10.0)).show(ui.ctx(), |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, GAP);
        for (k, card) in cards.iter().enumerate() {
            let (whole, response) = ui.allocate_exact_size(Vec2::new(wide, high + BAR), Sense::click());
            let picture = Rect::from_min_size(whole.min, Vec2::new(wide, high));
            let slot = usize::from(card.player) - 1;
            let side = ui::team_color(&p, card.player <= 5);
            ui.painter().rect_filled(whole, 3.0, Color32::from_rgb(12, 15, 21));
            if !engine.paint_other(ui, k, picture) {
                ui.painter().text(picture.center(), Align2::CENTER_CENTER, "Камера включается…", FontId::proportional(12.0), p.text_secondary);
            }
            let hovered = ui.rect_contains_pointer(whole);
            // the head: whose eyes these are
            let head = Rect::from_min_size(picture.min, Vec2::new(wide, 30.0));
            shade(ui.painter(), head, 200, 0);
            let face = Rect::from_center_size(Pos2::new(head.left() + 18.0, head.top() + 16.0), Vec2::splat(24.0));
            let whose = ui.interact(Rect::from_min_max(head.min, Pos2::new(head.left() + wide * 0.55, head.bottom())), response.id.with("whose"), Sense::click());
            if let Some(texture) = faces[slot] {
                egui::Image::new((texture, face.size())).corner_radius(12).paint_at(ui, face);
            }
            ui.painter().circle_stroke(face.center(), 12.5, Stroke::new(1.6_f32, side));
            let label = if whose.hovered() { p.accent } else { Color32::WHITE };
            kit::line(ui.painter(), Pos2::new(face.right() + 7.0, face.center().y), &names[slot], FontId::new(13.0, theme::semibold()), label, wide * 0.55 - 40.0);
            let whose = kit::tip(whose, "Чья камера", None, Some("Щелчок: выбрать другого героя"));
            egui::Popup::menu(&whose).width(210.0).show(|ui| {
                for other in 1..=10u8 {
                    let k = usize::from(other) - 1;
                    if other == 6 {
                        ui.separator();
                    }
                    if !names[k].is_empty() && kit::menu_item(ui, if other == card.player { icons::CHECK } else { "" }, &names[k], None, true).clicked() {
                        done = Some((slot_of(&cards, *card), Done::Is(Card { player: other, ..*card })));
                    }
                }
            });
            // its buttons, from right to left
            let mut x = head.right() - 16.0;
            let mut press = |ui: &mut egui::Ui, icon: &str, title: &str, on: bool| {
                let at = Rect::from_center_size(Pos2::new(x, head.top() + 16.0), Vec2::splat(24.0));
                x -= 25.0;
                let response = ui.interact(at, response.id.with(title), Sense::click());
                if on || response.hovered() {
                    ui.painter().rect_filled(at, 5.0, if on { kit::with_alpha(p.accent, 0.85) } else { Color32::from_white_alpha(45) });
                }
                ui.painter().text(at.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), Color32::WHITE);
                kit::tip(response, title, None, None).clicked()
            };
            if press(ui, icons::X, "Убрать камеру", false) {
                done = Some((k, Done::Close));
            }
            if hovered || wide > 280.0 {
                for how in How::ALL.into_iter().rev() {
                    let (icon, title) = how.meta();
                    if press(ui, icon, title, how == card.how) {
                        done = Some((k, Done::Is(Card { how, ..*card })));
                    }
                }
            }
            // below: how he stands, and what he can press
            let bar = Rect::from_min_max(picture.left_bottom(), whole.max);
            if let Some([life, most]) = lives[slot] {
                let track = Rect::from_min_size(bar.min, Vec2::new(wide, 4.0));
                ui.painter().rect_filled(track, 0.0, Color32::from_gray(38));
                let part = if most > 0.0 { (life / most).clamp(0.0, 1.0) } else { 0.0 };
                ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(wide * part, 4.0)), 0.0, kit::mix(p.danger, p.success, (part * 1.6 - 0.3).clamp(0.0, 1.0)));
            }
            let all = cooldowns::of(engine, card.player);
            let side_of_one = ((wide - 16.0) / all.len().max(5) as f32 - 4.0).floor().clamp(14.0, 28.0);
            let from = Pos2::new((bar.center().x - cooldowns::width(all.len(), side_of_one) / 2.0).round(), (bar.center().y + 2.0 - side_of_one / 2.0).round());
            cooldowns::paint(ui.painter(), &all, from, side_of_one, 1.0);
            ui.painter().rect_stroke(whole, 3.0, Stroke::new(if hovered { 2.0_f32 } else { 1.2 }, if hovered { p.accent } else { kit::with_alpha(side, 0.8) }), StrokeKind::Inside);
            if kit::tip(response, "На большой экран", None, Some("Щелчок: этот вид в большой картинке")).clicked() && done.is_none() {
                done = Some((k, Done::Large));
            }
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if cards.len() < MOST && kit::icon_button_sized(ui, icons::PLUS, 26.0, false, true, "Ещё одна камера", None, None).clicked() {
                        another = true;
                    }
                    let larger = engine.eyes.size < 2;
                    if kit::icon_button_sized(ui, if larger { icons::ARROWS_OUT_SIMPLE } else { icons::ARROWS_IN_SIMPLE }, 26.0, false, true, if larger { "Крупнее" } else { "Мельче" }, None, None).clicked() {
                        engine.eyes.size = if larger { engine.eyes.size + 1 } else { 0 };
                    }
                    if kit::icon_button_sized(ui, icons::X, 26.0, false, true, "Убрать все камеры", None, None).clicked() {
                        engine.eyes.open = false;
                    }
                });
            });
        });
    });
    if another {
        let taken = |player: u8| cards.iter().any(|card| card.player == player);
        if let Some(player) = suggested(engine).into_iter().map(|card| card.player).chain(1..=10).find(|player| !taken(*player)) {
            engine.eyes.cards.push(Card { player, how: How::Third });
        }
    }
    match done {
        Some((k, Done::Close)) => {
            engine.eyes.cards.remove(k);
            engine.eyes.open = !engine.eyes.cards.is_empty();
        }
        Some((k, Done::Is(card))) => engine.eyes.cards[k] = card,
        Some((k, Done::Large)) => {
            let card = cards[k];
            engine.focus = engine_ui::hero_of_player(engine, card.player);
            app.set_camera_mode(match card.how {
                How::Third => CameraMode::Third,
                How::First => CameraMode::First,
                How::Above => CameraMode::Hero,
            });
        }
        None => {}
    }
}
fn slot_of(cards: &[Card], card: Card) -> usize {
    cards.iter().position(|one| *one == card).unwrap_or(0)
}
/// Dark above, clear below, or the other way round: words over a picture are read so.
fn shade(painter: &egui::Painter, rect: Rect, above: u8, below: u8) {
    let mut mesh = egui::Mesh::default();
    for (at, dark) in [(rect.left_top(), above), (rect.right_top(), above), (rect.right_bottom(), below), (rect.left_bottom(), below)] {
        mesh.colored_vertex(at, Color32::from_black_alpha(dark));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// engine eyes off | size <1..3> | <player> third|first|above ...
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match &words[..] {
        ["off"] => engine.eyes.open = false,
        ["on"] => engine.eyes.open = true,
        ["size", size] => engine.eyes.size = size.parse::<usize>().ok().filter(|size| (1..=3).contains(size)).ok_or("1, 2 or 3")? - 1,
        all if !all.is_empty() && all.len() % 2 == 0 && all.len() / 2 <= MOST => {
            let card = |two: &[&str]| -> Result<Card, String> {
                let player = two[0].parse().ok().filter(|player| (1..=10).contains(player)).ok_or("a player from 1 to 10")?;
                let how = How::ALL.into_iter().find(|how| format!("{how:?}").eq_ignore_ascii_case(two[1])).ok_or("third, first or above")?;
                Ok(Card { player, how })
            };
            engine.eyes.cards = all.chunks_exact(2).map(card).collect::<Result<_, _>>()?;
            engine.eyes.open = true;
        }
        _ => return Err("eyes what?".to_owned()),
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
