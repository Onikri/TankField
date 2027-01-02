//! Who is out of the picture. A hero one does not want to see goes with his units, his bars, his effects and what the holograms say of him, and
//! his round picture lies on the ground in his place; or only what he does goes. The match goes on as it was, the engine only leaves them out of
//! its picture (hots_play::play::surface::person::hide). The switches are at the heroes of the two teams, left and right.
use super::{Layer, Place, Shape, View};
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_play::play::ar::{self, Form, FACE};
use hots_play::play::surface::person;
use std::sync::Arc;

/// All ten, a bit for each player.
const ALL: u16 = 0b111_1111_1110;

#[derive(Default)]
pub struct Hidden {
    /// A bit for each player: all of him.
    pub heroes: u16,
    /// Only his effects, abilities and missiles.
    pub effects: u16,
    /// Whose pictures the engine has.
    faces: [String; 11],
}
impl Hidden {
    pub fn hero(&self, player: u8) -> bool {
        self.heroes >> player & 1 == 1
    }
    pub fn effects(&self, player: u8) -> bool {
        (self.heroes | self.effects) >> player & 1 == 1
    }
    pub fn nobody(&self) -> bool {
        self.heroes | self.effects == 0
    }
    /// Everybody else goes; once more, and all are back.
    pub fn only(&mut self, player: u8) {
        let others = ALL & !(1 << player);
        self.heroes = if self.heroes == others { 0 } else { others };
    }
    pub fn all_back(&mut self) {
        (self.heroes, self.effects) = (0, 0);
    }
    pub fn report(&self) -> serde_json::Value {
        let list = |bits: u16| (1..=10u8).filter(|player| bits >> player & 1 == 1).collect::<Vec<_>>();
        serde_json::json!({ "heroes": list(self.heroes), "effects": list(self.effects) })
    }
}

/// The engine hears who is hidden; their pictures come onto the ground.
pub fn in_the_picture(engine: &Engine, view: &View, layer: &mut Layer) {
    let hidden = &engine.ar.hidden;
    if hidden.nobody() {
        person::hide(0, 0, false);
        return;
    }
    let seen = engine.seen();
    // A hit on another unit does not identify the caster. In a mirror match
    // filter such hits only when all Anduins have their effects switched off.
    let mut anduins = 0u16;
    for unit in seen.units.iter().filter(|u| (1..=10).contains(&u.player)) {
        let kind = seen.kinds.get(&unit.kind);
        if kind.is_some_and(|k| k.eq_ignore_ascii_case("HeroAnduin"))
            || engine.tactics.hero_of(kind).is_some_and(|id| id.eq_ignore_ascii_case("Anduin")) {
            anduins |= 1 << unit.player;
        }
    }
    let star = anduins != 0 && anduins & !(hidden.heroes | hidden.effects) == 0;
    person::hide(hidden.heroes, hidden.effects, star);
    for player in (1..=10u8).filter(|player| hidden.hero(*player)) {
        let Some(tag) = engine_ui::hero_of_player(engine, player).filter(|tag| seen.units.iter().any(|unit| unit.tag == *tag && unit.alive)) else { continue };
        let color = super::figure::rgba(super::fight::side(if player <= 5 { 1 } else { 2 }));
        layer.shapes.push(Shape::new(Form::Face { at: Place::unit(tag, 0.0), radius: 1.05, number: player, yaw: view.yaw }, color).width(0.11).glow(0.7));
    }
}

/// The round pictures of the hidden ones go to the engine, each once.
pub fn faces(context: &egui::Context, app: &mut crate::NativeApp) {
    let Some(heroes) = app.engine.as_ref().map(|engine| engine.ar.hidden.heroes) else { return };
    for player in (1..=10u8).filter(|player| heroes >> player & 1 == 1) {
        let Some(path) = engine_ui::hero(app, u32::from(player)).map(|hero| hero.face).filter(|path| !path.is_empty()) else { continue };
        let slot = usize::from(player);
        if app.engine.as_ref().is_none_or(|engine| engine.ar.hidden.faces[slot] == path) {
            continue;
        }
        let Some(image) = app.runtime_ui_assets.pixels(context, &path) else { continue };
        ar::face(slot, Arc::new(of_one_size(&image)));
        if let Some(engine) = &mut app.engine {
            engine.ar.hidden.faces[slot] = path;
        }
    }
}
/// The picture with `FACE` pixels across and down: the mean of what every one of them covers.
pub fn of_one_size(image: &egui::ColorImage) -> Vec<u8> {
    let [wide, high] = image.size;
    let span = |k: usize, of: usize| {
        let from = k * of / FACE;
        from..((k + 1) * of).div_ceil(FACE).clamp(from + 1, of)
    };
    let mut out = Vec::with_capacity(FACE * FACE * 4);
    for y in 0..FACE {
        for x in 0..FACE {
            let (mut sum, mut count) = ([0u32; 4], 0);
            for j in span(y, high) {
                for i in span(x, wide) {
                    // with their alpha multiplied in
                    for (all, one) in sum.iter_mut().zip(image.pixels[j * wide + i].to_array()) {
                        *all += u32::from(one);
                    }
                    count += 1;
                }
            }
            out.extend(sum.map(|all| (all / count) as u8));
        }
    }
    out
}

/// One switch of a hero: `off` is what it stands for out of the picture.
fn switch(ui: &mut egui::Ui, rect: Rect, id: egui::Id, icon: &str, off: bool, title: &str, body: &str) -> egui::Response {
    let p = kit::pal(ui);
    let response = ui.interact(rect, id, Sense::click());
    let size = rect.height() * 0.66;
    if off || response.hovered() {
        ui.painter().rect_filled(rect, 5.0, if off { p.accent_soft } else { p.control_hover });
    }
    let color = if off { p.accent } else if response.hovered() { p.text } else { p.text_tertiary };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(size), color);
    if off {
        let half = Vec2::splat(size * 0.46);
        ui.painter().line_segment([rect.center() - half, rect.center() + half], Stroke::new(1.6_f32, color));
    }
    kit::tip(response, title, None, Some(body))
}
/// The two switches of a hero, the eye at `eye` and that of his effects at `effects`.
pub fn switches(ui: &mut egui::Ui, engine: &mut Engine, player: u8, eye: Rect, effects: Rect) {
    let hidden = &mut engine.ar.hidden;
    let id = egui::Id::new(("hide a hero", player));
    let off = hidden.hero(player);
    let pressed = switch(ui, eye, id.with("eye"), icons::EYE, off, if off { "Показать героя" } else { "Скрыть героя" }, "Вместе с его эффектами и подсказками AR. На его месте на земле лежит его значок.\nПравый щелчок: оставить только его, ещё раз: вернуть всех.");
    if pressed.clicked() {
        hidden.heroes ^= 1 << player;
    } else if pressed.secondary_clicked() {
        hidden.only(player);
    }
    let off = hidden.effects(player);
    let body = if hidden.hero(player) { "Герой скрыт, его эффекты скрыты вместе с ним." } else { "Сам герой остаётся, пропадают его способности, снаряды и подсказки AR о них." };
    if switch(ui, effects, id.with("effects"), icons::SPARKLE, off, if off { "Показать эффекты" } else { "Скрыть эффекты" }, body).clicked() && !hidden.hero(player) {
        hidden.effects ^= 1 << player;
    }
}
/// Under the heroes, as long as somebody is hidden.
pub fn back(ui: &mut egui::Ui, engine: &mut Engine, narrow: bool) {
    if engine.ar.hidden.nobody() {
        return;
    }
    let pressed = if narrow { kit::icon_button_sized(ui, icons::EYE, 30.0, true, true, "Показать всех", None, None) } else { ui.button("Показать всех") };
    if pressed.clicked() {
        engine.ar.hidden.all_back();
    }
}
/// Where the switches are in a row of a team, one over the other at its right end.
pub fn places(row: Rect) -> [Rect; 2] {
    let x = row.right() - 16.0;
    [-12.5, 12.5].map(|y| Rect::from_center_size(Pos2::new(x, row.center().y + y), Vec2::splat(23.0)))
}
/// Over the picture of a hidden hero.
pub fn veil(ui: &egui::Ui, rect: Rect, corner: f32) {
    ui.painter().rect_filled(rect, corner, Color32::from_black_alpha(150));
}

/// hide <player> ... | effects <player> ... | only <player> | all
pub fn automation(hidden: &mut Hidden, words: &[&str]) -> Result<(), String> {
    let bits = |players: &[&str]| players.iter().try_fold(0u16, |all, player| match player.parse::<u16>() {
        Ok(player @ 1..=10) => Ok(all | 1 << player),
        _ => Err("players go from 1 to 10".to_owned()),
    });
    match words {
        ["all"] => hidden.all_back(),
        ["only", player] => hidden.only(player.parse().ok().filter(|player| (1..=10).contains(player)).ok_or("a player from 1 to 10")?),
        ["effects", players @ ..] => hidden.effects = bits(players)?,
        players => hidden.heroes = bits(players)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_hidden_hero_takes_his_effects_along() {
        let mut hidden = Hidden::default();
        automation(&mut hidden, &["3"]).unwrap();
        assert!(hidden.hero(3) && hidden.effects(3) && !hidden.effects(4));
        automation(&mut hidden, &["effects", "4"]).unwrap();
        assert!(!hidden.hero(4) && hidden.effects(4));
        hidden.all_back();
        assert!(hidden.nobody());
    }
    #[test]
    fn only_one_stays_and_all_come_back() {
        let mut hidden = Hidden::default();
        hidden.only(7);
        assert_eq!((1..=10).filter(|player| !hidden.hero(*player)).collect::<Vec<u8>>(), [7]);
        hidden.only(7);
        assert!(hidden.nobody());
    }
    #[test]
    fn a_picture_keeps_its_color_at_another_size() {
        for size in [[64, 64], [76, 90], [300, 200]] {
            let image = egui::ColorImage::filled(size, Color32::from_rgb(10, 200, 30));
            let out = of_one_size(&image);
            assert_eq!(out.len(), FACE * FACE * 4);
            assert!(out.chunks_exact(4).all(|one| one == [10, 200, 30, 255]));
        }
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
