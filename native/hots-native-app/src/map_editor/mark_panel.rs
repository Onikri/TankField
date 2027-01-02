//! Team starting points, lanes and mercenary camps.
use super::fresh_panel::heading;
use super::overlay::number;
use super::tools::Tool;
use super::Editor;
use crate::egui::{self, RichText};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{CampKind, MOST_CAMPS, MOST_LANES};

impl Editor {
    pub(super) fn mark_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::Vec2::splat(8.0);
        if self.project.own.is_none() {
            heading(ui, p, "Разметка команд");
            ui.label(RichText::new("У этой земли уже есть свои ядра и старты. Чтобы расставить их самому, создайте карту с нуля.").color(p.text_secondary));
            if kit::button(ui, Some(icons::PLUS), "Новая карта…", true)
                .on_hover_text("Выбрать размер и местность")
                .clicked()
            {
                self.fresh.open();
            }
            self.scene_fields(ui, p);
            return;
        }
        heading(ui, p, "Ядра и старты");
        ui.label(RichText::new("Перетащите отметки по карте. При симметрии вторая команда сдвинется вместе с первой.").size(12.5).color(p.text_secondary));
        let marks = self.all_marks();
        for blue in [true, false] {
            let color = if blue { p.team_blue } else { p.team_red };
            egui::Frame::new()
                .fill(p.control)
                .corner_radius(6)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        kit::semibold(if blue { "Синие" } else { "Красные" }, 13.5).color(color),
                    );
                    for mark in marks.iter().filter(|m| m.is_blue == Some(blue)) {
                        let [x, y] = mark.at.real();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{}  {}", mark.icon, mark.label))
                                    .color(if mark.is_held { p.accent } else { p.text }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{} · {}", number(x), number(y)))
                                            .color(p.text_secondary),
                                    );
                                },
                            );
                        });
                    }
                });
        }
        let lanes = self.project.lanes().len();
        let camps = self.camp_count();
        heading(ui, p, &format!("Линии войск · {lanes} / {MOST_LANES}"));
        if kit::button(ui, Some(icons::PATH), "Новая линия войск", false)
            .on_hover_text("Нарисовать дорогу между ядрами (F). Enter завершает линию.")
            .clicked()
        {
            self.let_go();
            self.tool = Tool::Line;
            self.lining.hand.kind = super::lining::Kind::Road;
            self.lining.hand.chosen = None;
            if let Some(mut line) = self.line_in_hand() {
                line.is_lane = true;
                self.tune(line, false);
            }
        }
        heading(ui, p, &format!("Лагеря · {camps} / {MOST_CAMPS}"));
        let width = (ui.available_width() - 16.0) / 3.0;
        for row in CampKind::ALL.chunks(3) {
        ui.horizontal(|ui| {
            for kind in row.iter().copied() {
                let (rect, response) = super::fresh_panel::tile(ui, p, width, 64.0, false);
                let painter = ui.painter();
                painter.text(
                    rect.center_top() + egui::vec2(0.0, 14.0),
                    egui::Align2::CENTER_CENTER,
                    icons::TENT,
                    egui::FontId::proportional(17.0),
                    p.accent,
                );
                let label = painter.layout(
                    kind.label().to_owned(),
                    egui::FontId::proportional(12.0),
                    p.text,
                    width - 6.0,
                );
                painter.galley(
                    rect.center() + egui::vec2(-label.size().x / 2.0, 10.0 - label.size().y / 2.0),
                    label,
                    p.text,
                );
                if response
                    .on_hover_text(format!("{} · Взять и поставить на карту", kind.label()))
                    .clicked()
                {
                    self.take_camp(kind);
                }
            }
        });
        }
        self.scene_fields(ui, p);
        let message = match (lanes, camps) {
            (0, 0) => "Есть ядра и старты. Нет линий войск и лагерей.",
            (0, _) => "Есть ядра, старты и лагеря. Нет линий войск.",
            (_, 0) => "Есть ядра, старты и линии войск. Нет лагерей.",
            _ => "Есть ядра, старты, линии войск и лагеря.",
        };
        let color = if lanes == 0 || camps == 0 {
            p.warning
        } else {
            p.success
        };
        heading(ui, p, "Проверка");
        ui.label(RichText::new(message).size(13.0).color(color));
        if kit::button(ui, Some(icons::LIST_CHECKS), "Проверить карту", false).on_hover_text("Ошибки, проход, обзор (H)").clicked() {
            self.survey.is_open = true;
        }
        self.draft_strip(ui, p);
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
