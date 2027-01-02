//! A map from scratch. The picture and the actions stay in place as the settings scroll.
use super::relief_panel::slider;
use super::Editor;
use crate::egui::{self, Align2, Color32, FontId, Rect, RichText, Stroke, StrokeKind};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{Fixed, Make, Symmetry, Wanted, FAMILIES, LARGEST, SIZES, SMALLEST};

impl Editor {
    pub(super) fn fresh_window(&mut self, context: &egui::Context, engine: &mut Engine) {
        if !self.fresh.is_open {
            return;
        }
        let p = crate::theme::current(context);
        let size = (context.content_rect().size() - egui::Vec2::splat(28.0))
            .min(egui::vec2(1110.0, 792.0));
        let mut create = false;
        let mut close = false;
        egui::Modal::new(egui::Id::new("map editor fresh"))
            .frame(kit::layer_frame(&p).inner_margin(egui::Margin::same(16)))
            .show(context, |ui| {
                ui.set_width(size.x - 32.0);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                ui.horizontal(|ui| {
                    ui.label(kit::semibold("Новая карта", 20.0).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = kit::icon_button(ui, icons::X, false, true, "Закрыть", Some("Esc"))
                            .clicked();
                    });
                });
                let height = size.y - 132.0;
                let width = ui.available_width();
                let settings = (width * 0.46).clamp(380.0, 500.0);
                let mut another = false;
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width - settings - 8.0, height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let space = egui::vec2(ui.available_width(), height - 76.0);
                            let (rect, _) = ui.allocate_exact_size(space, egui::Sense::hover());
                            let painter = ui.painter();
                            painter.rect_filled(rect, 8.0, p.base);
                            let mut status = None;
                            if let Some((picture, ready, count)) = self.fresh.picture(context) {
                                let pixels = picture.size_vec2();
                                let scale = (rect.width() / pixels.x).min(rect.height() / pixels.y);
                                let image = Rect::from_center_size(rect.center(), pixels * scale);
                                painter.image(
                                    picture.id(),
                                    image,
                                    Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                    if ready {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_white_alpha(150)
                                    },
                                );
                                if ready {
                                    status = Some(format!("Предметов · {count}"));
                                }
                            }
                            if status.is_none() && self.fresh.trouble.is_none() {
                                let badge =
                                    Rect::from_center_size(rect.center(), egui::vec2(180.0, 38.0));
                                painter.rect_filled(badge, 8.0, p.overlay);
                                painter.text(
                                    badge.center(),
                                    Align2::CENTER_CENTER,
                                    "Готовлю карту…",
                                    FontId::new(14.0, crate::theme::semibold()),
                                    p.text,
                                );
                            }
                            ui.horizontal(|ui| {
                                for (name, radius) in
                                    [("Ядра", 7.0), ("Старты", 4.0), ("Лагеря", 6.0)]
                                {
                                    let (dots, _) = ui.allocate_exact_size(
                                        egui::vec2(
                                            if name == "Лагеря" { 16.0 } else { 32.0 },
                                            18.0,
                                        ),
                                        egui::Sense::hover(),
                                    );
                                    if name == "Лагеря" {
                                        ui.painter().circle_filled(dots.center(), radius, p.gold);
                                    } else {
                                        for (dx, color) in [(-8.0, p.team_blue), (8.0, p.team_red)]
                                        {
                                            ui.painter().circle_filled(
                                                dots.center() + egui::vec2(dx, 0.0),
                                                radius,
                                                color,
                                            );
                                        }
                                    }
                                    ui.label(
                                        RichText::new(name).size(12.5).color(p.text_secondary),
                                    );
                                }
                            });
                            if let Some(why) = &self.fresh.trouble {
                                ui.label(RichText::new(why).size(12.5).color(p.danger));
                            } else if let Some(status) = status {
                                ui.label(RichText::new(status).size(13.0).color(p.text_secondary));
                            }
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(settings, height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let scroll = egui::ScrollArea::vertical()
                                .auto_shrink(false)
                                .max_height(height)
                                .show(ui, |ui| {
                                    ui.set_width(settings - 12.0);
                                    ui.add_space(8.0);
                                    settings_panel(ui, &p, &mut self.fresh.wanted);
                                    ui.add_space(8.0);
                                });
                            if scroll.state.offset.y > 0.0 {
                                let edge = scroll.inner_rect;
                                let mut fade = egui::Mesh::default();
                                for x in [edge.left(), edge.right()] {
                                    fade.colored_vertex(egui::pos2(x, edge.top()), p.layer);
                                    fade.colored_vertex(
                                        egui::pos2(x, edge.top() + 16.0),
                                        Color32::TRANSPARENT,
                                    );
                                }
                                fade.add_triangle(0, 1, 2);
                                fade.add_triangle(1, 2, 3);
                                ui.painter().add(egui::Shape::mesh(fade));
                            }
                        },
                    );
                });
                ui.horizontal(|ui| {
                    another = kit::button(ui, Some(icons::SHUFFLE), "Другая карта", false)
                        .on_hover_text("Новая расстановка с теми же настройками (Пробел)")
                        .clicked();
                    kit::keycap(ui, "Пробел");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        create = kit::button(ui, Some(icons::PLUS), "Создать", true)
                            .on_hover_text("Сохранить текущую карту и открыть новую (Enter)")
                            .clicked();
                        kit::keycap(ui, "Enter");
                    });
                });
                let typing = context.wants_keyboard_input();
                close |= ui.input(|i| i.key_pressed(egui::Key::Escape));
                another |= !typing && ui.input(|i| i.key_pressed(egui::Key::Space));
                create |= !typing && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if another {
                    self.fresh.another();
                }
            });
        if close {
            self.fresh.is_open = false;
        } else if create {
            self.make_it(engine);
        }
    }
}

fn settings_panel(ui: &mut egui::Ui, p: &Palette, w: &mut Wanted) {
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.horizontal(|ui| {
        ui.label(kit::semibold("Название", 14.0).color(p.text));
        ui.add(
            egui::TextEdit::singleline(&mut w.name)
                .hint_text("Название карты")
                .desired_width(ui.available_width()),
        );
    });
    heading(ui, p, "Местность");
    if let Some(key) = families(ui, p, w.family) {
        *w = w.clone().with_family(key);
    }
    let id = ui.make_persistent_id("custom size");
    let mut custom = ui
        .data(|d| d.get_temp::<bool>(id))
        .unwrap_or_else(|| !SIZES.iter().any(|s| s.1 == w.size));
    ui.horizontal(|ui| {
        heading(ui, p, "Размер в клетках");
        if custom {
            for (i, label) in ["Ширина", "Высота"].into_iter().enumerate() {
                ui.label(RichText::new(label).size(12.0).color(p.text_secondary));
                if ui
                    .add(
                        egui::DragValue::new(&mut w.size[i])
                            .range(SMALLEST..=LARGEST)
                            .speed(2.0),
                    )
                    .changed()
                {
                    w.size[i] = (w.size[i] + 1) / 2 * 2;
                }
            }
        }
    });
    let width = (ui.available_width() - 32.0) / 5.0;
    ui.horizontal(|ui| {
        let scale = 34.0 / LARGEST as f32;
        for (label, size) in SIZES.into_iter().chain([("Свой", w.size)]) {
            let own = label == "Свой";
            let (rect, response) = tile(ui, p, width, 72.0, custom == own && w.size == size);
            let [x, y] = size;
            let icon = Rect::from_center_size(
                rect.center_top() + egui::vec2(0.0, 18.0),
                egui::vec2(x as f32, y as f32) * scale,
            );
            ui.painter().rect(
                icon,
                2.0,
                p.accent_soft,
                Stroke::new(1.0_f32, p.accent),
                StrokeKind::Inside,
            );
            let title = if own && !custom {
                "Свой".to_owned()
            } else {
                format!("{label}\n{x}×{y}")
            };
            ui.painter().text(
                rect.center_top() + egui::vec2(0.0, 34.0),
                Align2::CENTER_TOP,
                title,
                FontId::proportional(12.0),
                p.text,
            );
            let tip = if own {
                "Ширина и высота от 48 до 208 клеток".to_owned()
            } else {
                format!("{x} на {y} клеток")
            };
            if response.on_hover_text(tip).clicked() {
                w.size = size;
                custom = own;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, custom));

    heading(ui, p, "С чего начать");
    let id = ui.make_persistent_id("ready settings");
    let mut ready = ui.data(|d| d.get_temp::<Wanted>(id));
    let mut bare = ready.is_some();
    if kit::segmented(
        ui,
        "start",
        &mut bare,
        &[(false, "Готовая карта", None), (true, "Пустая земля", None)],
    ) {
        if bare {
            ready = Some(w.clone());
            *w = w.clone().bare();
        } else if let Some(saved) = ready.take() {
            *w = Wanted {
                name: w.name.clone(),
                size: w.size,
                family: w.family,
                floor: w.floor,
                around: w.around,
                seed: w.seed,
                ..saved
            };
        }
    }
    if let Some(saved) = ready {
        ui.data_mut(|d| d.insert_temp(id, saved));
    } else {
        ui.data_mut(|d| d.remove::<Wanted>(id));
    }
    heading(ui, p, "Рельеф");
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 32.0) / 5.0;
        for (make, name) in [(Make::Hills, "Холмы"), (Make::Ridges, "Хребты"), (Make::Dunes, "Дюны"), (Make::Terraces, "Террасы"), (Make::Canyons, "Каньоны")] {
            let (rect, response) = tile(ui, p, width, 30.0, w.make == make && w.hills.0 > 0);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.5), p.text);
            if response.clicked() {
                w.make = make;
                if w.hills.0 <= 0 {
                    w.hills = Fixed::of(1.5);
                }
            }
        }
    });
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 8.0) / 2.0;
        ui.allocate_ui(egui::vec2(width, 30.0), |ui| {
            let mut value = w.hills.real();
            slider(ui, p, "Высота, кл", &mut value, 0.0..=5.0, 1);
            if (value - w.hills.real()).abs() > 1e-3 {
                w.hills = Fixed::of(value);
            }
        });
        ui.allocate_ui(egui::vec2(width, 30.0), |ui| percent(ui, p, "Эрозия", &mut w.rain));
    });
    super::relief_panel::check(ui, &mut w.is_dressed, "Раскрасить по рельефу: камень на крутом, трава и земля пятнами");
    if bare {
        ui.label(
            RichText::new("Останутся только земля, ядра и старты команд.").color(p.text_secondary),
        );
    } else {
        heading(ui, p, "Бой");
        kit::segmented(
            ui,
            "symmetry",
            &mut w.symmetry,
            &[
                (Symmetry::Turn, "Поворот", None),
                (Symmetry::LeftRight, "Зеркало", None),
                (Symmetry::None, "Без симметрии", None),
            ],
        );
        let step = if w.symmetry == Symmetry::None { 1 } else { 2 };
        w.camps = w.camps / step * step;
        let width = (ui.available_width() - 8.0) / 2.0;
        ui.horizontal(|ui| {
            for (name, count, limit, increment) in [
                ("Линий войск", &mut w.lanes, 3, 1),
                ("Лагерей", &mut w.camps, 12, step),
            ] {
                ui.allocate_ui(egui::vec2(width, 30.0), |ui| {
                    let mut value = f64::from(*count);
                    slider(ui, p, name, &mut value, 0.0..=f64::from(limit), 0);
                    *count = (value / f64::from(increment)).round() as u8 * increment;
                });
            }
        });
        heading(ui, p, "Природа");
        for pair in [
            [("Леса", &mut w.forests), ("Горы", &mut w.mountains)],
            [("Болота", &mut w.swamps), ("Луга", &mut w.meadows)],
        ] {
            ui.horizontal(|ui| {
                for (name, value) in pair {
                    ui.allocate_ui(egui::vec2(width, 30.0), |ui| percent(ui, p, name, value));
                }
            });
        }
        ui.label(
            RichText::new("Лес, горы, болота и луга делят место. Вместе можно больше 100 %.")
                .size(12.0)
                .color(p.text_secondary),
        );
        ui.horizontal(|ui| {
            super::relief_panel::check(ui, &mut w.towns, "Форты на линиях");
            super::relief_panel::check(ui, &mut w.is_river, "Река");
            super::relief_panel::check(ui, &mut w.beasts, "Зверушки");
            ui.label("Посёлков");
            ui.add(egui::DragValue::new(&mut w.villages).range(0..=2))
                .on_hover_text("На каждой стороне");
        });
    }
    ui.horizontal(|ui| {
        ui.label("Число карты");
        ui.add(egui::DragValue::new(&mut w.seed).range(0..=u32::MAX))
            .on_hover_text("Повторите число и настройки, чтобы получить ту же карту");
    });
}

pub(super) fn percent(ui: &mut egui::Ui, p: &Palette, name: &str, value: &mut Fixed) {
    let mut number = value.real() * 100.0;
    let before = number;
    slider(ui, p, name, &mut number, 0.0..=100.0, 0);
    if number != before {
        *value = Fixed::of(number / 100.0);
    }
}

pub(super) fn family_color(index: usize) -> Color32 {
    let colors = [
        [83, 123, 54],
        [165, 108, 58],
        [97, 112, 92],
        [218, 169, 94],
        [112, 81, 161],
        [149, 174, 197],
    ];
    let [r, g, b] = colors[index];
    Color32::from_rgb(r, g, b)
}

pub(super) fn families(ui: &mut egui::Ui, p: &Palette, current: &str) -> Option<&'static str> {
    let mut chosen = None;
    let width = (ui.available_width() - 16.0) / 3.0;
    for (row, pair) in FAMILIES.chunks(3).enumerate() {
        ui.horizontal(|ui| {
            for (col, family) in pair.iter().enumerate() {
                let (rect, response) = tile(ui, p, width, 48.0, current == family.key);
                let color = family_color(row * 3 + col);
                ui.painter()
                    .circle_filled(rect.left_center() + egui::vec2(14.0, 0.0), 7.0, color);
                let text = ui.painter().layout(
                    family.label.to_owned(),
                    FontId::proportional(12.0),
                    p.text,
                    width - 32.0,
                );
                ui.painter().galley(
                    rect.left_center() + egui::vec2(27.0, -text.size().y / 2.0),
                    text,
                    p.text,
                );
                if response.on_hover_text(family.label).clicked() {
                    chosen = Some(family.key);
                }
            }
        });
    }
    chosen
}

pub(super) fn tile(
    ui: &mut egui::Ui,
    p: &Palette,
    width: f32,
    height: f32,
    selected: bool,
) -> (Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let fill = if selected {
        p.accent_soft
    } else if response.hovered() {
        p.control_hover
    } else {
        p.control
    };
    ui.painter().rect(
        rect,
        6.0,
        fill,
        Stroke::new(
            if selected { 1.5 } else { 1.0_f32 },
            if selected { p.accent } else { p.stroke },
        ),
        StrokeKind::Inside,
    );
    (
        rect,
        response.on_hover_cursor(egui::CursorIcon::PointingHand),
    )
}

pub(super) fn heading(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(kit::semibold(text, 14.0).color(p.text));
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
