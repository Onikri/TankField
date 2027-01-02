//! Road and river settings in the left column.
use super::lining::Kind;
use super::painting::Slot;
use super::relief_panel::{modes, slider};
use super::Editor;
use crate::egui::{self, Align2, Color32, FontId, Rect, RichText, Stroke, StrokeKind};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_catalog::waters::Water;
use hots_map_project::{Course, Fixed, Line};
use std::ops::RangeInclusive;

impl Editor {
    pub(super) fn line_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        let was = self.lining.hand.kind;
        modes(ui, p, &mut self.lining.hand.kind, &Kind::ALL);
        if self.lining.hand.kind != was {
            let kind = self.lining.hand.kind;
            self.drop_the_line();
            self.lining.hand.kind = kind;
            if kind != Kind::Edit {
                self.lining.hand.chosen = None;
            }
        }
        let Some(now) = self.line_in_hand() else {
            ui.label("Щёлкните дорогу или реку на карте");
            return self.draft_strip(ui, p);
        };
        let mut line = now.clone();
        let river = line.course == Course::River;
        let selected = self.lining.hand.chosen.is_some();
        let title = match (selected, river) {
            (false, false) => "Новая дорога",
            (false, true) => "Новая река",
            (true, false) => "Выбранная дорога",
            (true, true) => "Выбранная река",
        };
        ui.label(kit::semibold(title, 15.0).color(if selected { p.accent } else { p.text }));
        let waters = self.painting.colors.waters.clone();
        let water = waters.iter().find(|w| w.name == line.water);
        section(ui, p, &line, water);
        fixed(
            ui,
            p,
            if river {
                "Ширина воды"
            } else {
                "Ширина, кл"
            },
            &mut line.width,
            1.0..=40.0,
        );
        fixed(
            ui,
            p,
            if river {
                "Берег, кл"
            } else {
                "Мягкий край"
            },
            &mut line.soft,
            0.0..=12.0,
        );
        fixed(ui, p, "Неровность", &mut line.rough, 0.0..=2.0);
        if river {
            fixed(ui, p, "Высота воды", &mut line.surface, 4.0..=10.0);
            fixed(ui, p, "Глубина, кл", &mut line.depth, 0.2..=4.0);
            ui.label(
                RichText::new("Земля арены на высоте 8, вода в игре на 7,1–7,5")
                    .size(12.0)
                    .color(p.text_secondary),
            );
            water_picker(ui, &mut line.water, &waters);
        }
        let slots = self.slots();
        let id = ui.make_persistent_id(("line textures", river));
        let mut open = ui
            .data(|data| data.get_temp::<Option<&'static str>>(id))
            .flatten();
        self.line_texture(
            ui,
            p,
            &slots,
            if river { "Дно" } else { "Текстура" },
            &mut line.texture,
            &mut open,
        );
        if river {
            self.line_texture(ui, p, &slots, "Берег", &mut line.shore, &mut open);
            super::relief_panel::check(ui, &mut line.is_shut, "Реку не перейти")
                .on_hover_text("На пересечении с дорогой останется брод");
        } else {
            if self.project.own.is_some() {
                super::relief_panel::check(ui, &mut line.is_lane, "По ней идут войска")
                    .on_hover_text("Сделать дорогу линией войск между ядрами");
            }
            super::relief_panel::check(ui, &mut line.is_level, "Ровная от края до края")
                .on_hover_text("Выровнять землю под дорогой");
        }
        ui.data_mut(|data| data.insert_temp(id, open));
        super::relief_panel::check(ui, &mut line.is_bent, "Плавные повороты")
            .on_hover_text("Скруглить линию между точками");
        let held = ui.input(|input| input.pointer.primary_down());
        if selected || line != now {
            self.tune(line, held);
        }
        if selected {
            ui.horizontal(|ui| {
                if kit::button(ui, Some(icons::TRASH), "Убрать", false)
                    .on_hover_text("Удалить выбранную линию")
                    .clicked()
                {
                    self.remove_line();
                } else if !river
                    && kit::button(ui, None, "Сделать землёй", false)
                        .on_hover_text(
                            "Дорога станет обычной краской и рельефом. Целиком её уже не сдвинуть",
                        )
                        .clicked()
                {
                    self.bake_line();
                }
            });
        }
        ui.label(RichText::new("Линии лежат поверх краски и рельефа. Сдвиньте линию, и под ней вернётся всё, что было.").size(12.0).color(p.text_secondary));
        self.draft_strip(ui, p);
    }

    pub(super) fn line_texture(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        slots: &[Slot],
        label: &'static str,
        value: &mut String,
        open: &mut Option<&'static str>,
    ) {
        let slot = slots.iter().find(|s| s.name == *value);
        let name = if value.is_empty() {
            "Без краски"
        } else {
            slot.map_or(value.as_str(), |s| s.label.as_str())
        };
        let active = *open == Some(label);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::click());
        let painter = ui.painter();
        painter.rect(
            rect,
            6.0,
            if active {
                p.accent_soft
            } else if response.hovered() {
                p.control_hover
            } else {
                p.control
            },
            Stroke::new(1.0, if active { p.accent } else { p.stroke }),
            StrokeKind::Inside,
        );
        let preview = Rect::from_min_size(rect.min + egui::vec2(4.0, 4.0), egui::Vec2::splat(28.0));
        if !value.is_empty() && ui.is_rect_visible(preview) {
            if let Some(texture) = self.picture_of(value) {
                painter.image(
                    texture,
                    preview,
                    Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                painter.rect_filled(preview, 0.0, Color32::from_white_alpha(32));
            }
        } else if value.is_empty() {
            painter.text(
                preview.center(),
                Align2::CENTER_CENTER,
                icons::PROHIBIT,
                FontId::proportional(17.0),
                p.text_secondary,
            );
        }
        painter.text(
            rect.left_center() + egui::vec2(39.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::new(13.0, crate::theme::semibold()),
            p.text,
        );
        painter
            .with_clip_rect(Rect::from_min_max(
                rect.min + egui::vec2(102.0, 0.0),
                rect.max - egui::vec2(26.0, 0.0),
            ))
            .text(
                rect.right_center() - egui::vec2(27.0, 0.0),
                Align2::RIGHT_CENTER,
                name,
                FontId::proportional(12.5),
                p.text_secondary,
            );
        painter.text(
            rect.right_center() - egui::vec2(13.0, 0.0),
            Align2::CENTER_CENTER,
            if active {
                icons::CARET_UP
            } else {
                icons::CARET_DOWN
            },
            FontId::proportional(14.0),
            p.text,
        );
        if response
            .on_hover_text(format!("{label} · {name}"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *open = if active { None } else { Some(label) };
            if !active {
                ui.scroll_to_rect(rect, Some(egui::Align::Min));
            }
        }
        if *open == Some(label) {
            if kit::button(ui, Some(icons::PROHIBIT), "Без краски", value.is_empty())
                .on_hover_text("Сохранить краску земли")
                .clicked()
            {
                value.clear();
                *open = None;
            }
            if let Some(chosen) =
                self.texture_grid(ui, p, slots, slot.map(|s| s.place), false, false)
            {
                value.clone_from(&chosen.name);
                *open = None;
            }
        }
    }
}

pub(super) fn fixed(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    value: &mut Fixed,
    range: RangeInclusive<f64>,
) {
    let mut real = value.real();
    slider(ui, p, label, &mut real, range, 1);
    if (real - value.real()).abs() > 1e-3 {
        *value = Fixed::of(real);
    }
}

fn tint(water: Option<&Water>) -> Color32 {
    let [r, g, b] = water
        .map_or([0.06, 0.29, 0.49], |w| w.color)
        .map(|v| ((v * 0.75 + 0.2) * 255.0) as u8);
    Color32::from_rgb(r, g, b)
}

pub(super) fn water_picker(ui: &mut egui::Ui, value: &mut String, waters: &[Water]) {
    let title = |w: &Water| {
        if w.name == "LavaTest" {
            "Лава".to_owned()
        } else {
            w.label.clone()
        }
    };
    let current = waters.iter().find(|w| w.name == *value);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(20.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 9.0, tint(current));
        egui::ComboBox::from_id_salt("line water")
            .width(ui.available_width())
            .truncate()
            .selected_text(current.map_or_else(|| value.clone(), title))
            .show_ui(ui, |ui| {
                for water in waters {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(18.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(rect.center(), 8.0, tint(Some(water)));
                        if ui
                            .selectable_label(water.name == *value, title(water))
                            .on_hover_text(
                                format!("Высота в игре · {:.1}", water.height).replace('.', ","),
                            )
                            .clicked()
                        {
                            value.clone_from(&water.name);
                        }
                    });
                }
            })
            .response
            .on_hover_text("Вид воды");
    });
}

fn section(ui: &mut egui::Ui, p: &Palette, line: &Line, water: Option<&Water>) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 82.0), egui::Sense::hover());
    response.on_hover_text("Поперечный разрез на обычной земле высотой 8");
    let painter = ui.painter();
    painter.rect(
        rect,
        7.0,
        p.layer_raised,
        Stroke::new(1.0, p.stroke),
        StrokeKind::Inside,
    );
    let area = rect.shrink(8.0);
    let half = line.width.real() as f32 * 0.5;
    let edge = (line.soft.real() as f32).max(0.5);
    let scale = area.width() / (2.0 * (half + edge + 1.5));
    let center = area.center().x;
    let surface = line.surface.real() as f32;
    let depth = line.depth.real() as f32;
    let river = line.course == Course::River;
    let low = (surface - depth).min(8.0);
    let high = surface.max(8.0);
    let y = |z: f32| area.center().y + ((high + low) / 2.0 - z) * (44.0 / (high - low).max(3.0));
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let ground = kit::mix(p.layer_raised, p.text_secondary, 0.24);
    let mut top = Vec::new();
    for i in 0..=area.width() as usize {
        let x = area.left() + i as f32;
        let far = (x - center).abs() / scale;
        let (height, color) = if river {
            if far <= half {
                let bed = surface - depth * smooth((half - far) / half.min(3.0));
                (
                    y(bed),
                    if line.texture.is_empty() {
                        ground
                    } else {
                        p.gold
                    },
                )
            } else {
                let part = smooth((far - half) / edge);
                (
                    y(surface + (8.0 - surface) * part),
                    if line.shore.is_empty() {
                        ground
                    } else {
                        kit::mix(p.gold, ground, part)
                    },
                )
            }
        } else {
            let edge = (line.soft.real() as f32).max(0.125);
            let coverage = smooth((half + edge / 2.0 - far) / edge);
            let height = area.center().y
                + 6.0 * (far * 0.7).sin() * if line.is_level { 1.0 - coverage } else { 1.0 };
            (
                height,
                kit::mix(
                    ground,
                    p.accent,
                    if line.texture.is_empty() {
                        0.0
                    } else {
                        coverage
                    },
                ),
            )
        };
        let point = egui::pos2(x, height);
        top.push(point);
        painter.line_segment(
            [point, egui::pos2(x, area.bottom())],
            Stroke::new(1.2, color),
        );
        if river && far <= half {
            painter.line_segment(
                [egui::pos2(x, y(surface)), point],
                Stroke::new(1.2, kit::with_alpha(tint(water), 0.7)),
            );
        }
    }
    painter.add(egui::Shape::line(top, Stroke::new(1.3, p.text_secondary)));
    if river {
        painter.line_segment(
            [
                egui::pos2(center - half * scale, y(surface)),
                egui::pos2(center + half * scale, y(surface)),
            ],
            Stroke::new(2.0, tint(water)),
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
