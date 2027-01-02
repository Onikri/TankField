//! Decoration brush and reusable groups in the left column.
use super::palette::picture;
use super::relief_panel::slider;
use super::Editor;
use crate::egui::{self, RichText, Stroke, StrokeKind};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{At, Thing};
use std::path::PathBuf;

impl Editor {
    pub(super) fn strew_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        let id = ui.make_persistent_id("strew settings");
        let mut settings = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
        let count = self.strewing.seeds.len();
        ui.horizontal(|ui| {
            ui.label(kit::semibold(format!("Россыпь · {count}"), 13.0).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::button(ui, None, "Настройки", settings)
                    .on_hover_text("Радиус, расстояние и размер украшений")
                    .clicked()
                {
                    settings = !settings;
                    ui.data_mut(|data| data.insert_temp(id, settings));
                }
                if count > 0
                    && kit::button(ui, None, "Очистить", false)
                        .on_hover_text("Убрать все виды из кисти")
                        .clicked()
                {
                    self.strewing.seeds.clear();
                }
            });
        });
        if self.strewing.seeds.is_empty() {
            ui.label(
                RichText::new("Щёлкните по карточке ниже, чтобы добавить все её варианты.")
                    .size(12.5)
                    .color(p.text_secondary),
            );
        } else {
            let mut gone = None;
            let library = self.browser.library.clone();
            egui::ScrollArea::horizontal()
                .id_salt("seed strip")
                .max_height(42.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (k, seed) in self.strewing.seeds.iter().enumerate() {
                            let (rect, response) = ui
                                .allocate_exact_size(egui::Vec2::splat(39.0), egui::Sense::click());
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let entry = library.as_ref().and_then(|lib| lib.entry(&seed.name));
                            let model = entry.and_then(|e| {
                                e.variants.iter().find(|m| m.number == seed.variation)
                            });
                            let sign = entry.and_then(super::library::Effect::of);
                            ui.painter().rect_filled(
                                rect,
                                5.0,
                                if response.hovered() {
                                    p.control_hover
                                } else {
                                    p.control
                                },
                            );
                            if let Some(sign) = sign {
                                let image = model
                                    .and_then(|m| self.browser.pictures.as_mut()?.effect(m, None));
                                super::palette::effect_picture(ui, p, rect.shrink(2.0), image, sign);
                            } else {
                                let image = model
                                    .and_then(|m| self.browser.pictures.as_mut()?.get(m, None));
                                picture(ui, p, rect.shrink(2.0), image);
                            }
                            ui.painter().rect_stroke(
                                rect,
                                5.0,
                                Stroke::new(
                                    1.0,
                                    if response.hovered() {
                                        p.danger
                                    } else {
                                        p.stroke
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            let name = entry.map_or_else(
                                || seed.name.clone(),
                                |e| super::library::Effect::label(e, &e.label),
                            );
                            if response
                                .on_hover_text(format!(
                                    "{name} · {}\nУбрать из кисти",
                                    seed.variation + 1
                                ))
                                .clicked()
                            {
                                gone = Some(k);
                            }
                        }
                    });
                });
            if let Some(k) = gone {
                self.strewing.seeds.remove(k);
            }
        }
        let hint = if self.strewing.seeds.is_empty() {
            "Shift стирает любые украшения"
        } else {
            "Shift стирает выбранные виды"
        };
        ui.label(RichText::new(hint).size(12.0).color(p.text_secondary));
        if settings {
            let how = &mut self.strewing.how;
            slider(ui, p, "Радиус, кл", &mut how.radius, 1.0..=30.0, 1);
            slider(ui, p, "Не ближе, кл", &mut how.every, 0.5..=12.0, 1);
            let low = how.sizes[0];
            slider(ui, p, "Размер от", &mut how.sizes[0], 0.3..=3.0, 2);
            if how.sizes[0] != low {
                how.sizes[1] = how.sizes[1].max(how.sizes[0]);
            }
            slider(ui, p, "Размер до", &mut how.sizes[1], 0.3..=3.0, 2);
            how.sizes[0] = how.sizes[0].min(how.sizes[1]);
            super::relief_panel::check(ui, &mut how.is_turned, "Случайный поворот");
        }
    }

    /// The groups that are there from the beginning, two in a row: a picture from above, the name, and what it is for when one points at it.
    fn ready_groups(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(library) = self.browser.library.clone() else { return };
        let all = self.ready();
        let mut groups: Vec<&str> = Vec::new();
        all.iter().for_each(|one| if !groups.contains(&one.group.as_str()) { groups.push(&one.group) });
        for group in groups {
            ui.add_space(4.0);
            ui.label(kit::semibold(group, 14.0).color(p.text));
            let of_it: Vec<_> = all.iter().filter(|one| one.group == group).collect();
            let wide = ((ui.available_width() - 8.0) / 2.0).floor();
            for row in of_it.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for one in row {
                        let (rect, response) = ui.allocate_exact_size(egui::vec2(wide, wide * 0.82 + 24.0), egui::Sense::click());
                        if ui.is_rect_visible(rect) {
                            let picture = self.plans.entry(one.name.clone()).or_insert_with(|| {
                                ui.ctx().load_texture(format!("plan {}", one.name), super::ready::plan(&library, &one.things.at(At::default()), 192), egui::TextureOptions::LINEAR)
                            });
                            let is_over = response.hovered();
                            ui.painter().rect_filled(rect, 7.0, if is_over { p.layer_raised } else { p.control });
                            let view = egui::Rect::from_min_size(rect.min + egui::vec2(5.0, 5.0), egui::vec2(wide - 10.0, wide * 0.82 - 6.0));
                            let cut = (1.0 - view.height() / view.width()) / 2.0;
                            egui::Image::new((picture.id(), view.size())).uv(egui::Rect::from_min_max(egui::pos2(0.0, cut), egui::pos2(1.0, 1.0 - cut))).corner_radius(5).paint_at(ui, view);
                            ui.painter().with_clip_rect(rect).text(egui::pos2(rect.left() + 8.0, rect.bottom() - 13.0), egui::Align2::LEFT_CENTER, &one.name, egui::FontId::proportional(12.5), p.text);
                        }
                        if response.on_hover_text(format!("{}\n{}. Предметов: {}", one.name, one.about, one.things.at(At::default()).len())).clicked() {
                            self.take_ready(&one.name);
                        }
                    }
                });
            }
        }
    }
    pub(super) fn prefab_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        self.ready_groups(ui, p);
        let all = self.all_prefabs();
        ui.add_space(6.0);
        ui.label(kit::semibold("Свои", 14.0).color(p.text));
        if all.is_empty() {
            ui.label(
                RichText::new(
                    "Выберите предметы на карте и нажмите «В заготовки» в свойствах справа.",
                )
                .size(13.0)
                .color(p.text_secondary),
            );
        }
        let id = ui.make_persistent_id("forget prefab");
        let mut confirm = ui.data_mut(|data| data.remove_temp::<PathBuf>(id));
        for (path, prefab) in all.iter() {
            let things = prefab.things.at(At::default());
            let frame = egui::Frame::new()
                .fill(p.control)
                .corner_radius(7)
                .inner_margin(egui::Margin::same(7));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::Vec2::splat(58.0), egui::Sense::click());
                    if ui.is_rect_visible(rect) {
                        preview(ui, p, rect, &things);
                    }
                    if response.on_hover_text("Взять заготовку").clicked() {
                        self.take_prefab(prefab);
                    }
                    ui.vertical(|ui| {
                        ui.label(kit::semibold(&prefab.name, 13.5).color(p.text));
                        ui.label(
                            RichText::new(format!("Предметов · {}", things.len()))
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                    });
                });
                ui.horizontal(|ui| {
                    if confirm.as_ref() == Some(path) {
                        if kit::button(ui, None, "Убрать заготовку", false)
                            .on_hover_text("Удалить сохранённую группу")
                            .clicked()
                        {
                            self.forget_prefab(path);
                            confirm = None;
                        }
                        if kit::button(ui, None, "Отмена", false)
                            .on_hover_text("Оставить заготовку")
                            .clicked()
                        {
                            confirm = None;
                        }
                    } else {
                        if kit::button(ui, Some(icons::PLUS), "Взять", true)
                            .on_hover_text("Взять всю группу и поставить на карту")
                            .clicked()
                        {
                            self.take_prefab(prefab);
                            confirm = None;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kit::icon_button(
                                ui,
                                icons::TRASH,
                                false,
                                true,
                                "Убрать заготовку",
                                None,
                            )
                            .clicked()
                            {
                                confirm = Some(path.clone());
                            }
                        });
                    }
                });
            });
        }
        if let Some(path) = confirm {
            ui.data_mut(|data| data.insert_temp(id, path));
        }
    }
}

fn preview(ui: &egui::Ui, p: &Palette, rect: egui::Rect, things: &[Thing]) {
    let painter = ui.painter();
    painter.rect_filled(rect, 5.0, p.layer_raised);
    let points = things
        .iter()
        .map(|thing| {
            let [x, y] = thing.at.real();
            egui::pos2(x as f32, -y as f32)
        })
        .collect::<Vec<_>>();
    if points.is_empty() {
        return;
    }
    let bounds = egui::Rect::from_points(&points);
    let scale = (rect.width() - 12.0) / bounds.width().max(bounds.height()).max(1.0);
    for point in points {
        painter.circle_filled(
            rect.center() + (point - bounds.center()) * scale,
            2.8,
            p.accent,
        );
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
