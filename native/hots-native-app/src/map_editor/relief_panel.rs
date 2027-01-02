//! Terrain brush controls and a schematic preview of a stroke on the left.
use super::relief::{Hand, Kind};
use super::Editor;
use crate::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Stroke, StrokeKind,
};
use crate::theme::{self, Palette};
use crate::ui::kit;
use hots_map_project::{HIGHEST, LOWEST, PARTS};
use std::ops::RangeInclusive;

impl Editor {
    pub(super) fn relief_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        let mut whole = self.whole.is_open;
        if kit::segmented(ui, "ground tabs", &mut whole, &[(false, "Кисть", None), (true, "Вся карта", None)]) {
            self.drop_all();
            self.whole.is_open = whole;
        }
        if whole {
            return self.whole_panel(ui, p);
        }
        let hand = &mut self.brush;
        let width = ui.available_width();
        modes(ui, p, &mut hand.kind, &Kind::ALL);
        let soft = !matches!(
            hand.kind,
            Kind::Step | Kind::Cliff | Kind::Ramp | Kind::Pass | Kind::Restore | Kind::Ridge | Kind::Crater
        );
        if hand.kind == Kind::Ramp {
            slider(ui, p, "Ширина, кл", &mut hand.wide, 2.0..=f64::from(hots_map_project::ramps::WIDEST), 0);
            // the walls stand on a grid of two cells
            hand.wide = (hand.wide / 2.0).round() * 2.0;
        } else {
            slider(ui, p, "Радиус, кл", &mut hand.radius, 1.0..=20.0, 1);
        }
        if soft {
            slider(ui, p, "Мягкость края", &mut hand.soft, 0.0..=1.0, 2);
        }
        if matches!(hand.kind, Kind::Raise | Kind::Level | Kind::Smooth | Kind::Rough | Kind::Wear | Kind::Terrace) {
            slider(ui, p, "Сила", &mut hand.force, 0.05..=1.0, 2);
        }
        if hand.kind == Kind::Rough {
            slider(ui, p, "Размер, кл", &mut hand.grain, 2.0..=20.0, 0);
        }
        if matches!(hand.kind, Kind::Terrace | Kind::Ridge | Kind::Crater) {
            slider(ui, p, "Высота, кл", &mut hand.tall, 0.25..=6.0, 2);
        }
        if hand.kind == Kind::Step {
            slider(
                ui,
                p,
                "Высота",
                &mut hand.level,
                f64::from(LOWEST / PARTS)..=f64::from(HIGHEST / PARTS),
                1,
            );
            ui.horizontal(|ui| {
                let w = (width - 12.0) / 3.0;
                for (height, name) in [(4.0, "4 · Яма"), (8.0, "8 · Земля"), (10.0, "10 · Холм")]
                {
                    if tile(ui, p, w, None, name, hand.level == height)
                        .on_hover_text(format!("Высота площадки — {height}"))
                        .clicked()
                    {
                        hand.level = height;
                    }
                }
            });
            ui.label(
                RichText::new("На картах игры ходят до высоты 10,3")
                    .size(12.0)
                    .color(p.text_secondary),
            );
        }

        if hand.kind == Kind::Cliff {
            ui.horizontal(|ui| {
                let w = (width - 12.0) / 3.0;
                for (ledge, name, hint) in [
                    (0, "Провал −8", "Пропасть на восемь клеток вниз"),
                    (2, "Уступ +2", "Низкая ступень"),
                    (3, "Плато +4", "Самая высокая стена, какая есть у игры"),
                ] {
                    if tile(ui, p, w, None, name, hand.ledge == ledge)
                        .on_hover_text(hint)
                        .clicked()
                    {
                        hand.ledge = ledge;
                    }
                }
            });
        }
        if matches!(hand.kind, Kind::Cliff | Kind::Ramp) {
            ui.horizontal(|ui| {
                let w = (width - 6.0) / 2.0;
                for (is_made, name) in [(false, "Скала"), (true, "Каменная кладка")] {
                    if tile(ui, p, w, None, name, hand.is_made == is_made).clicked() {
                        hand.is_made = is_made;
                    }
                }
            });
            ui.label(
                RichText::new(if hand.kind == Kind::Cliff {
                    "Плато можно поднять выше кистью «Холм и яма»: стена поднимется с ним"
                } else {
                    "С плато спуск длиной 8 клеток, с уступа 4. Из провала спуска нет: у игры нет таких стен"
                })
                    .size(12.0)
                    .color(p.text_secondary),
            );
        }

        let edge = if soft { hand.soft as f32 } else { 0.0 };
        preview(ui, p, hand, edge);
        self.draft_strip(ui, p);
    }

    pub(super) fn draft_strip(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.is_off {
            let note = if self.is_seen_alive() { "Вид уже новый, ходят ещё по старой. Ctrl+B" } else { "около четверти минуты, Ctrl+B" };
            ui.add_space(2.0);
            egui::Frame::new()
                .fill(kit::with_alpha(p.warning, 0.12))
                .stroke(Stroke::new(1.0, kit::with_alpha(p.warning, 0.45)))
                .corner_radius(8)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            // the button has its place at the right
                            ui.set_max_width((ui.available_width() - 96.0).max(60.0));
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(kit::semibold("Черновик не собран", 13.0).color(p.text));
                            ui.label(
                                RichText::new(note)
                                    .size(11.5)
                                    .color(p.text_secondary),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kit::button(ui, None, "Собрать", true)
                                .on_hover_text("Открыть карту заново с изменённой землёй (Ctrl+B)")
                                .clicked()
                            {
                                self.build_wanted = true;
                            }
                        });
                    });
                });
        }
    }
}

pub(super) fn modes<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    p: &Palette,
    current: &mut T,
    kinds: &[(T, &str, &str, &str, &str)],
) {
    let width = ui.available_width();
    for row in kinds.chunks(2) {
        let tile_width = (width - (row.len() - 1) as f32 * 6.0) / row.len() as f32;
        ui.horizontal(|ui| {
            for &(kind, _, name, icon, hint) in row {
                if tile(ui, p, tile_width, Some(icon), name, *current == kind)
                    .on_hover_text(hint)
                    .clicked()
                {
                    *current = kind;
                }
            }
        });
    }
    let hint = kinds
        .iter()
        .find(|entry| entry.0 == *current)
        .map_or("", |entry| entry.4);
    ui.label(RichText::new(hint).size(12.5).color(p.text_secondary));
}

fn tile(
    ui: &mut egui::Ui,
    p: &Palette,
    width: f32,
    icon: Option<&str>,
    name: &str,
    selected: bool,
) -> egui::Response {
    let height = if icon.is_some() { 34.0 } else { 29.0 };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        p.control_pressed
    } else if selected {
        kit::mix(p.layer, p.accent, 0.16)
    } else if response.hovered() {
        p.control_hover
    } else {
        p.control
    };
    let border = if selected || response.has_focus() {
        p.accent
    } else {
        p.stroke
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        7.0,
        fill,
        Stroke::new(if selected { 1.5 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    let text = painter.layout_no_wrap(
        name.to_owned(),
        FontId::new(13.0, theme::semibold()),
        p.text,
    );
    let mut left = rect.center().x - text.size().x / 2.0;
    if let Some(icon) = icon {
        left -= 12.0;
        painter.text(
            egui::pos2(left, rect.center().y),
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(19.0),
            if selected { p.accent } else { p.text_secondary },
        );
        left += 24.0;
    }
    painter.galley(
        egui::pos2(left, rect.center().y - text.size().y / 2.0),
        text,
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn check(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    let p = kit::pal(ui);
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.bg_stroke = Stroke::new(1.25_f32, p.text_secondary);
        widgets.hovered.bg_stroke = Stroke::new(1.5_f32, p.accent);
        widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
        ui.checkbox(value, label)
    })
    .inner
}

pub(super) fn slider(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    digits: usize,
) {
    let width = ui.available_width();
    let label_width = if width < 238.0 { 80.0 } else { 94.0 };
    let field_width = if digits == 0 { 44.0 } else { 53.0 };
    ui.horizontal(|ui| {
        ui.add_sized(
            [label_width, 26.0],
            egui::Label::new(RichText::new(label).size(13.0).color(p.text_secondary)),
        );
        ui.spacing_mut().slider_width =
            (width - label_width - field_width - 2.0 * ui.spacing().item_spacing.x).max(28.0);
        ui.add(
            egui::Slider::new(value, range.clone())
                .show_value(false)
                .fixed_decimals(digits),
        );
        let field = egui::DragValue::new(value)
            .range(range)
            .speed(10_f64.powi(-(digits as i32)))
            .fixed_decimals(digits)
            .custom_formatter(move |v, _| format!("{v:.digits$}").replace('.', ","))
            .custom_parser(|text| text.replace(',', ".").parse().ok());
        ui.add_sized([field_width, 26.0], field)
            .on_hover_text(label);
    });
}

// The same smooth falloff as the terrain brush, with distance measured in radii.
fn weight(distance: f32, soft: f32) -> f32 {
    if distance <= 1.0 - soft {
        return 1.0;
    }
    let t = ((1.0 - distance) / soft).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn preview(ui: &mut egui::Ui, p: &Palette, hand: &Hand, soft: f32) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 110.0),
        egui::Sense::hover(),
    );
    response.on_hover_text("Пример мазка на обычной земле высотой 8");
    let painter = ui.painter();
    painter.rect(
        rect,
        8.0,
        p.layer_raised,
        Stroke::new(1.0, p.stroke),
        StrokeKind::Inside,
    );
    let shift = ui.input(|input| input.modifiers.shift);
    let color = match hand.kind {
        Kind::Pass if shift => p.success,
        Kind::Pass => p.danger,
        Kind::Slope => p.success,
        _ => p.accent,
    };
    let split = rect.left() + 94.0;
    let top = egui::pos2(rect.left() + 47.0, rect.top() + 61.0);
    let section = Rect::from_min_max(
        egui::pos2(split + 10.0, rect.top() + 25.0),
        rect.right_bottom() - egui::vec2(10.0, 10.0),
    );
    for (x, label) in [(top.x, "Сверху"), (section.center().x, "Разрез")] {
        painter.text(
            egui::pos2(x, rect.top() + 7.0),
            Align2::CENTER_TOP,
            label,
            FontId::proportional(12.0),
            p.text_secondary,
        );
    }
    painter.vline(
        split,
        rect.top() + 10.0..=rect.bottom() - 10.0,
        Stroke::new(1.0, p.stroke),
    );
    if hand.kind == Kind::Ramp {
        ramp_from_above(painter, p, top, hand.wide as f32, color);
    } else {
        footprint(painter, p, top, 15.0 + hand.radius as f32 * 0.95, soft, color);
    }
    profile(painter, p, section, hand, soft, color, shift);
}

/// The wall, the way down from it and the walls beside that.
fn ramp_from_above(painter: &Painter, p: &Palette, center: Pos2, wide: f32, color: Color32) {
    let (half, long, side) = (4.0 + wide * 1.3, 36.0, 5.0);
    let top = center.y - long / 2.0;
    let steps = 6;
    for k in 0..steps {
        let row = Rect::from_min_size(
            egui::pos2(center.x - half, top + long / steps as f32 * k as f32),
            egui::vec2(half * 2.0, long / steps as f32),
        );
        painter.rect_filled(row, 0.0, kit::mix(p.layer_raised, color, 0.6 - 0.09 * k as f32));
    }
    let wall = Stroke::new(2.5, p.danger);
    for x in [-half, half] {
        painter.line_segment([egui::pos2(center.x + x, top), egui::pos2(center.x + x, top + long)], wall);
        painter.line_segment([egui::pos2(center.x + x, top), egui::pos2(center.x + x.signum() * (half + side + 6.0), top)], wall);
    }
}

fn footprint(painter: &Painter, p: &Palette, center: Pos2, radius: f32, soft: f32, color: Color32) {
    let inner = radius * (1.0 - soft);
    let tint = |distance| kit::mix(p.layer_raised, color, 0.48 * weight(distance, soft));
    painter.circle_filled(center, inner, tint(0.0));
    if soft > 0.0 {
        let bands = (radius - inner).ceil() as usize;
        let width = (radius - inner) / bands as f32;
        for i in 0..bands {
            let r = inner + (i as f32 + 0.5) * width;
            painter.circle_stroke(center, r, Stroke::new(width + 0.5, tint(r / radius)));
        }
        if inner > 2.0 {
            painter.circle_stroke(center, inner, Stroke::new(1.0, color));
        }
    }
    painter.circle_stroke(center, radius, Stroke::new(1.5, color));
    painter.circle_filled(center, 2.5, color);
}

// A sample cross-section. The dashed line marks the original surface, at 8
// for a flat patch. Level and Smooth start with an uneven patch instead.
fn profile(
    painter: &Painter,
    p: &Palette,
    rect: Rect,
    hand: &Hand,
    soft: f32,
    color: Color32,
    shift: bool,
) {
    let base = rect.top() + 32.0;
    let center = rect.center().x;
    let radius = rect.width() * (0.25 + 0.009 * hand.radius as f32);
    let strength = hand.force as f32;
    let before = |x: f32| match hand.kind {
        Kind::Level | Kind::Smooth | Kind::Restore | Kind::Slope | Kind::Wear => {
            9.0 * (x * 5.0).sin() + 5.0 * (x * 11.0).cos()
        }
        Kind::Terrace => 18.0 * x,
        _ => 0.0,
    };
    let after = |x: f32| {
        let part = weight(x.abs(), soft);
        let old = before(x);
        match hand.kind {
            Kind::Raise => part * strength * if shift { -24.0 } else { 24.0 },
            Kind::Level => old * (1.0 - part * strength),
            Kind::Smooth => old - part * strength * 5.0 * (x * 11.0).cos(),
            Kind::Rough => part * strength * if shift { -1.0 } else { 1.0 } * (7.0 * (x * 9.0).sin() + 4.0 * (x * 17.0 + 1.0).cos()),
            // the valleys go deeper, what is steep lies down
            Kind::Wear => old - part * strength * (4.0 * (x * 11.0).cos() + 6.0 * (-(x * 7.0).powi(2)).exp()),
            Kind::Terrace => old + part * ((old / 9.0).round() * 9.0 - old),
            Kind::Ridge => (1.0 - x.abs()).max(0.0).powf(1.4) * hand.tall as f32 * if shift { -6.0 } else { 6.0 },
            Kind::Crater => {
                let (far, by) = (x.abs(), hand.tall as f32 * if shift { -5.0 } else { 5.0 });
                by * if far > 1.0 { 0.0 } else if far < 0.68 { (far / 0.68).powi(2) * 1.4 - 1.0 } else { 0.4 * weight(far, 0.32) }
            }
            Kind::Step => part * (hand.level as f32 - 8.0) * 3.0,
            Kind::Cliff if shift => 0.0,
            Kind::Cliff => part * [-24.0, 0.0, 9.0, 18.0][usize::from(hand.ledge.min(3))],
            Kind::Ramp => 18.0 * (0.5 - x).clamp(0.0, 1.0),
            Kind::Slope => old + part * (13.0 * x - old),
            Kind::Pass => 0.0,
            Kind::Restore => old * (1.0 - part),
        }
    };
    let count = rect.width().ceil() as usize;
    let mut line = Vec::with_capacity(count + 1);
    let mut original = Vec::with_capacity(count + 1);
    let mut fill = egui::Mesh::default();
    let surface = kit::with_alpha(color, 0.32);
    let ground = kit::with_alpha(color, 0.04);
    for i in 0..=count {
        let px = egui::lerp(rect.x_range(), i as f32 / count as f32);
        let x = (px - center) / radius;
        let point = egui::pos2(px, base - after(x));
        line.push(point);
        original.push(egui::pos2(px, base - before(x)));
        let index = fill.vertices.len() as u32;
        fill.colored_vertex(point, surface);
        fill.colored_vertex(egui::pos2(px, rect.bottom()), ground);
        if index > 0 {
            fill.add_triangle(index - 2, index - 1, index);
            fill.add_triangle(index - 1, index, index + 1);
        }
    }
    painter.add(egui::Shape::mesh(fill));
    painter.extend(egui::Shape::dashed_line(
        &original,
        Stroke::new(1.0, p.text_tertiary),
        4.0,
        3.0,
    ));
    painter.add(egui::Shape::line(line, Stroke::new(2.0, color)));
    if hand.kind == Kind::Pass {
        painter.line_segment(
            [
                egui::pos2(center - radius, base),
                egui::pos2(center + radius, base),
            ],
            Stroke::new(5.0, color),
        );
        painter.text(
            egui::pos2(center, base - 7.0),
            Align2::CENTER_BOTTOM,
            if shift {
                "Открыт"
            } else {
                "Закрыт"
            },
            FontId::proportional(12.0),
            color,
        );
    }
    if matches!(hand.kind, Kind::Step | Kind::Cliff) {
        let y = base - after(0.0);
        for x in [center - radius, center + radius] {
            painter.line_segment(
                [egui::pos2(x, base), egui::pos2(x, y)],
                Stroke::new(2.5, p.danger),
            );
        }
        painter.text(
            egui::pos2(center, y - 4.0),
            Align2::CENTER_BOTTOM,
            if hand.kind == Kind::Cliff {
                ["−8", "0", "+2", "+4"][usize::from(if shift { 1 } else { hand.ledge.min(3) })].to_owned()
            } else {
                format!("{:.1}", hand.level).replace('.', ",")
            },
            FontId::new(12.0, theme::semibold()),
            p.text,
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
