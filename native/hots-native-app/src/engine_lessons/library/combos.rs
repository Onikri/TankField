//! The page "Вомбо-комбо": combos of several heroes (wombo.rs). One chooses the hero by his face.
use super::*;
use crate::engine_lessons::wombo::{self, Wombo};

const HIGH: f32 = 288.0;
const GROUPS: [(bool, &str, &str, &str); 2] = [
    (false, icons::LIGHTNING, "Командные комбинации", "Их находили и обсуждали игроки. Выберите героя по портрету: остальные сыграют свои роли вместе с вами"),
    (true, icons::CONFETTI, "Ради веселья", "Странные составы, которые тоже кто-то играл всерьёз"),
];

pub fn page(ui: &mut egui::Ui, app: &NativeApp, library: &mut Library, p: &Palette) {
    let needle = library.search.trim().to_lowercase();
    let mut is_any = false;
    for (is_fun, icon, name, text) in GROUPS {
        let named = |one: &Wombo| one.roster.iter().map(|member| hero_name(app, &member.hero)).collect::<Vec<_>>().join(" ");
        let shown: Vec<&'static Wombo> = wombo::all().iter().filter(|one| one.is_fun == is_fun && (needle.is_empty() || format!("{} {} {}", one.title, one.text, named(one)).to_lowercase().contains(&needle))).collect();
        if shown.is_empty() {
            continue;
        }
        is_any = true;
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon).size(20.0).color(p.accent));
            ui.label(kit::semibold(name, 18.0).color(p.text));
            ui.add(egui::Label::new(RichText::new(text).size(13.0).color(p.text_secondary)).truncate());
        });
        ui.add_space(4.0);
        grid_of(ui, shown.len(), HIGH, |ui, k| card(ui, app, library, p, shown[k]));
        ui.add_space(12.0);
    }
    if !is_any {
        empty(ui, p, icons::MAGNIFYING_GLASS, "Ничего не нашлось", "Ищите по названию или по герою.");
    }
}
fn face(ui: &egui::Ui, app: &NativeApp, hero: &str, rect: Rect, p: &Palette) {
    ui.painter().rect_filled(rect, 6.0, p.base);
    if let Some(face) = app.hero_portraits.get(index_of(app, hero)).and_then(Option::as_ref) {
        egui::Image::new((face.id(), rect.size())).corner_radius(6).paint_at(ui, rect);
    }
}
fn card(ui: &mut egui::Ui, app: &NativeApp, library: &mut Library, p: &Palette, one: &'static Wombo) {
    let id = one.id.as_str();
    let hero = library.heroes.get(id).filter(|hero| one.roster.iter().any(|member| member.hero == **hero)).cloned().unwrap_or_else(|| one.roster[0].hero.clone());
    let (rect, band) = tinted_of(ui, p, if one.is_fun { 292 } else { 18 }, HIGH, 96.0);
    ui.painter().text(band.left_top() + Vec2::new(12.0, 9.0), Align2::LEFT_TOP, &one.title, FontId::proportional(15.5), Color32::WHITE);
    // the faces are the choice
    let (side, gap) = (44.0, 8.0);
    for (k, member) in one.roster.iter().enumerate() {
        let at = Rect::from_min_size(Pos2::new(band.left() + 12.0 + k as f32 * (side + gap), band.bottom() - side - 10.0), Vec2::splat(side));
        let response = ui.interact(at, ui.id().with(("combo hero", id, k)), Sense::click());
        face(ui, app, &member.hero, at, p);
        let is = member.hero == hero;
        let line = if is { p.gold } else if response.hovered() { Color32::WHITE } else { Color32::from_white_alpha(70) };
        ui.painter().rect_stroke(at, 6.0, egui::Stroke::new(if is { 3.0_f32 } else { 1.5 }, line), egui::StrokeKind::Inside);
        let part: Vec<&str> = one.words_of(k).collect();
        if response.on_hover_text(format!("{}\n{}", hero_name(app, &member.hero), part.join("\n"))).clicked() {
            library.heroes.insert(id, member.hero.clone());
        }
    }
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(band.left_bottom() + Vec2::new(12.0, 8.0), rect.max - Vec2::new(12.0, 10.0))));
    let ui = &mut inner;
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.add(egui::Label::new(RichText::new(&one.text).size(12.5).color(p.text)).wrap()).on_hover_text(&one.tip);
    // whose turn comes after whose
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (k, (who, words)) in one.order().enumerate() {
            if k > 0 {
                ui.label(RichText::new(icons::CARET_RIGHT).size(11.0).color(p.text_tertiary));
            }
            let (at, response) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            face(ui, app, &one.roster[who].hero, at, p);
            if one.roster[who].hero == hero {
                ui.painter().rect_stroke(at, 6.0, egui::Stroke::new(2.0_f32, p.gold), egui::StrokeKind::Inside);
            }
            response.on_hover_text(format!("{}: {words}", hero_name(app, &one.roster[who].hero)));
        }
    });
    let in_room = app.engine.as_ref().is_some_and(crate::engine_room::is_in);
    let result_of = |level: usize| one.result_of(&hero, level);
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let level = library.levels.get(id).copied().unwrap_or_else(|| (0..4).find(|level| library.scores.get(&result_of(*level)).is_none_or(|score| score.wins == 0)).unwrap_or(3));
            ui.add_enabled_ui(!in_room, |ui| if kit::button(ui, Some(icons::PLAY), &format!("Играть: {}", hero_name(app, &hero)), true).clicked() {
                library.wish = Some(Wish::Wombo(one, hero.clone(), level));
            }).response.on_disabled_hover_text("Сценарии проходят в одиночку: сначала выйдите из комнаты");
            if kit::icon_button(ui, icons::PENCIL_SIMPLE, false, !in_room, "Сделать из неё свой сценарий", None).clicked() {
                library.wish = Some(Wish::Scenario(Box::new(one.scenario(&hero, level)), None, Purpose::Edit));
            }
            // where it comes from
            let mut told: Vec<String> = one.sources.iter().map(|(address, said)| format!("{said}\n{address}")).collect();
            told.extend(one.added.iter().map(|added| format!("От нас: {added}")));
            if kit::icon_button(ui, icons::LINK, false, true, "Откуда эта комбинация", None).on_hover_text(told.join("\n\n")).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&one.sources[0].0));
            }
        });
        ui.add_space(4.0);
        levels(ui, p, library, id, &result_of);
    });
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
