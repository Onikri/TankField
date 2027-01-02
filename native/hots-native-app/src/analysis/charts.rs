//! The drawings of the analysis: the chance to win over the match, a curve, where one of ten stands among them, the map with a moment.
use super::{side_color, Faces};
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::theme::{self, Palette};
use crate::ui::kit;
use replay_analytics::picture::{Picture, Scene};
use replay_analytics::report::{clock, Heat, Moment, Report, Series};
use std::hash::{Hash, Hasher};

const MAP: f32 = 256.0;

fn at_left(painter: &egui::Painter, at: Pos2, text: impl ToString, p: &Palette) {
    painter.text(at, Align2::RIGHT_CENTER, text, FontId::proportional(11.5), p.text_tertiary);
}
/// The plot's own rectangle inside `rect`, with the minutes under it.
pub(super) fn frame(painter: &egui::Painter, rect: Rect, first: u32, end: u32, gates: u32, p: &Palette) -> (Rect, impl Fn(u32) -> f32) {
    let plot = Rect::from_min_max(rect.min + Vec2::new(44.0, 8.0), rect.max - Vec2::new(10.0, 22.0));
    let (from, long) = (first as f32, (end.max(first + 1) - first) as f32);
    let x = move |tick: u32| plot.left() + (tick as f32 - from).clamp(0.0, long) / long * plot.width();
    let minutes = (end.saturating_sub(gates)) / 960;
    let step = [1, 2, 5, 10].into_iter().find(|step| plot.width() / (minutes / step + 1) as f32 >= 46.0).unwrap_or(10);
    for minute in (0..=minutes).step_by(step as usize) {
        painter.text(Pos2::new(x(gates + minute * 960), plot.bottom() + 6.0), Align2::CENTER_TOP, format!("{minute}:00"), FontId::proportional(11.5), p.text_tertiary);
    }
    (plot, x)
}
fn value_at(series: &Series, tick: u32) -> Option<f32> {
    series.values.get((tick.saturating_sub(series.first) / series.every.max(1)) as usize).copied()
}
/// What is under the pointer, beside it.
pub(super) fn told(ui: &egui::Ui, plot: Rect, at: Pos2, lines: &[(String, Color32)], p: &Palette) {
    let painter = ui.painter();
    let texts: Vec<_> = lines.iter().map(|(text, color)| painter.layout_no_wrap(text.clone(), FontId::proportional(12.5), *color)).collect();
    let size = Vec2::new(texts.iter().map(|t| t.size().x).fold(0.0, f32::max) + 20.0, texts.iter().map(|t| t.size().y + 2.0).sum::<f32>() + 12.0);
    let left = if at.x + size.x + 14.0 > plot.right() { at.x - size.x - 12.0 } else { at.x + 12.0 };
    let place = Rect::from_min_size(Pos2::new(left, plot.top() + 6.0), size);
    painter.rect(place, 6.0, p.layer_raised, Stroke::new(1.0, p.stroke_strong), StrokeKind::Inside);
    let mut y = place.top() + 6.0;
    for text in texts {
        let high = text.size().y;
        painter.galley(Pos2::new(place.left() + 10.0, y), text, p.text);
        y += high + 2.0;
    }
}

/// The first side's share of the chance over the match, with the numbered mistakes. A press chooses the nearest one.
pub fn chance(ui: &mut egui::Ui, report: &Report, series: &Series, mistakes: &[(usize, usize, &Moment)], chosen: &mut Option<usize>, p: &Palette) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 208.0), Sense::click());
    let painter = ui.painter_at(rect);
    let (plot, x) = frame(&painter, rect, series.first, report.end, report.gates, p);
    let y = |share: f32| plot.bottom() - share.clamp(0.0, 100.0) / 100.0 * plot.height();
    for share in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let line = if share == 50.0 { p.stroke_strong } else { p.stroke };
        painter.hline(plot.x_range(), y(share), Stroke::new(1.0, line));
        at_left(&painter, Pos2::new(plot.left() - 8.0, y(share)), format!("{share:.0} %"), p);
    }
    // between the curve and the middle: the colour of the side that is ahead
    let points: Vec<Pos2> = series.values.iter().enumerate().map(|(k, v)| Pos2::new(x(series.first + k as u32 * series.every), y(*v))).filter(|at| at.x <= plot.right() + 0.5).collect();
    let middle = y(50.0);
    let mut mesh = egui::Mesh::default();
    let mut quad = |a: Pos2, b: Pos2| {
        let color = side_color(p, if a.y + b.y < 2.0 * middle { 1 } else { 2 }).gamma_multiply(0.26);
        let n = mesh.vertices.len() as u32;
        for at in [a, b, Pos2::new(b.x, middle), Pos2::new(a.x, middle)] {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(n, n + 1, n + 2);
        mesh.add_triangle(n, n + 2, n + 3);
    };
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.y - middle) * (b.y - middle) < 0.0 {
            let cut = Pos2::new(a.x + (b.x - a.x) * (middle - a.y) / (b.y - a.y), middle);
            quad(a, cut);
            quad(cut, b);
        } else {
            quad(a, b);
        }
    }
    painter.add(mesh);
    painter.add(egui::Shape::line(points, Stroke::new(2.0, p.text)));
    for (side, at, align) in [(1, plot.top() + 4.0, Align2::LEFT_TOP), (2, plot.bottom() - 4.0, Align2::LEFT_BOTTOM)] {
        let text = painter.text(Pos2::new(plot.left() + 20.0, at), align, format!("{} ведут", super::side_name(side)), FontId::proportional(12.0), p.text_secondary);
        painter.circle_filled(Pos2::new(plot.left() + 11.0, text.center().y), 4.0, side_color(p, side));
    }
    let pointer = response.hover_pos().filter(|at| plot.x_range().contains(at.x));
    let nearest = pointer.and_then(|at| {
        let far = |moment: &Moment| (x(moment.at) - at.x).abs();
        mistakes.iter().min_by(|a, b| far(a.2).total_cmp(&far(b.2))).filter(|one| far(one.2) < 14.0)
    });
    for (number, index, moment) in mistakes {
        let at = Pos2::new(x(moment.at), y(value_at(series, moment.at).unwrap_or(50.0)));
        let is_chosen = *chosen == Some(*index);
        let radius = if is_chosen || nearest.is_some_and(|one| one.1 == *index) { 12.0 } else { 10.0 };
        if is_chosen {
            painter.vline(at.x, plot.y_range(), Stroke::new(1.0, p.text_tertiary));
        }
        painter.circle(at, radius, side_color(p, moment.team), Stroke::new(2.0, if is_chosen { p.text } else { p.layer }));
        painter.text(at, Align2::CENTER_CENTER, number, FontId::new(12.0, theme::semibold()), Color32::WHITE);
    }
    if let Some(at) = pointer {
        let share = (at.x - plot.left()) / plot.width();
        let tick = series.first + (share * (report.end - series.first) as f32) as u32;
        if let Some((_, _, moment)) = nearest {
            told(ui, plot, at, &[(format!("{}  {}", report.clock(moment.at), moment.title), p.text), (format!("{}: −{:.0} % к шансу", super::side_name(moment.team), moment.weight), p.text_secondary)], p);
        } else if let Some(v) = value_at(series, tick) {
            painter.vline(at.x, plot.y_range(), Stroke::new(1.0, p.stroke_strong));
            let (side, v) = if v >= 50.0 { (1, v) } else { (2, 100.0 - v) };
            told(ui, plot, at, &[(clock(tick, report.gates), p.text_secondary), (format!("{} {v:.0} %", super::side_name(side)), p.text)], p);
        }
    }
    if nearest.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if let Some((_, index, _)) = nearest.filter(|_| response.clicked()) {
        *chosen = Some(*index);
    }
}

/// One curve; `middle`: the value between the two sides, whose colours it then has.
pub fn curve(ui: &mut egui::Ui, report: &Report, series: &Series, middle: Option<f32>, high: f32, unit: &str, p: &Palette) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), high), Sense::hover());
    let painter = ui.painter_at(rect);
    let (plot, x) = frame(&painter, rect, series.first, report.end, report.gates, p);
    let (low, top) = (0.0, 100.0); // shares, all of them
    let y = |v: f32| plot.bottom() - (v - low) / (top - low) * plot.height();
    for v in [low, middle.unwrap_or((low + top) / 2.0), top] {
        painter.hline(plot.x_range(), y(v), Stroke::new(1.0, if middle == Some(v) { p.stroke_strong } else { p.stroke }));
        at_left(&painter, Pos2::new(plot.left() - 8.0, y(v)), format!("{v:.0}{unit}"), p);
    }
    let mut run: Vec<Pos2> = Vec::new();
    let mut side = 0u8;
    let mut runs = Vec::new();
    for (k, v) in series.values.iter().enumerate() {
        let tick = series.first + k as u32 * series.every;
        if !v.is_finite() || tick > report.end {
            runs.push((side, std::mem::take(&mut run)));
            continue;
        }
        let now = middle.map_or(0, |middle| if *v >= middle { 1 } else { 2 });
        let at = Pos2::new(x(tick), y(*v));
        if let Some(last) = run.last().copied().filter(|_| now != side) {
            // the colour changes where the curve goes through the middle
            let half = y(middle.unwrap_or(*v));
            let cut = Pos2::new(last.x + (at.x - last.x) * ((half - last.y) / (at.y - last.y)).clamp(0.0, 1.0), half);
            run.push(cut);
            runs.push((side, std::mem::replace(&mut run, vec![cut])));
        }
        side = now;
        run.push(at);
    }
    runs.push((side, run));
    for (side, run) in runs.into_iter().filter(|(_, run)| run.len() > 1) {
        painter.add(egui::Shape::line(run, Stroke::new(2.0, if side == 0 { p.accent } else { side_color(p, side) })));
    }
    if let Some(at) = response.hover_pos().filter(|at| plot.x_range().contains(at.x)) {
        let tick = series.first + ((at.x - plot.left()) / plot.width() * (report.end - series.first) as f32) as u32;
        if let Some(v) = value_at(series, tick).filter(|v| v.is_finite()) {
            painter.vline(at.x, plot.y_range(), Stroke::new(1.0, p.stroke_strong));
            told(ui, plot, at, &[(clock(tick, report.gates), p.text_secondary), (format!("{v:.0}{unit}"), p.text)], p);
        }
    }
}

/// One value among those of the others: from the least to the most.
pub fn among(ui: &mut egui::Ui, all: &[Option<f64>], own: usize, color: Color32, width: f32, p: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    let known: Vec<f64> = all.iter().flatten().copied().collect();
    let (low, top) = known.iter().fold((f64::MAX, f64::MIN), |(low, top), v| (low.min(*v), top.max(*v)));
    let line = rect.shrink2(Vec2::new(6.0, 0.0));
    let painter = ui.painter();
    painter.hline(line.x_range(), line.center().y, Stroke::new(2.0, p.stroke_strong));
    let x = |v: f64| if top > low { line.left() + ((v - low) / (top - low)) as f32 * line.width() } else { line.center().x };
    for (_, v) in all.iter().enumerate().filter(|(k, _)| *k != own).filter_map(|(k, v)| Some((k, (*v)?))) {
        painter.circle_filled(Pos2::new(x(v), line.center().y), 2.5, p.text_tertiary);
    }
    if let Some(v) = all.get(own).copied().flatten() {
        painter.circle(Pos2::new(x(v), line.center().y), 5.5, color, Stroke::new(2.0, p.layer));
    }
    response
}

/// Pictures made of numbers, each once.
#[derive(Default)]
pub struct Drawn {
    ground: Option<(egui::TextureHandle, Rect)>,
    heat: Option<(u64, egui::TextureHandle)>,
}
impl Drawn {
    /// The ground one can walk on, and the part of the map it takes.
    fn ground(&mut self, ui: &egui::Ui, picture: &Picture) -> Option<(egui::TextureId, Rect)> {
        if self.ground.is_none() {
            let high = picture.ground.len();
            let wide = picture.ground.first()?.len();
            let mut image = egui::ColorImage::filled([wide, high], Color32::TRANSPARENT);
            let mut inside = Rect::NOTHING;
            for (row, cells) in picture.ground.iter().enumerate() {
                for (column, _) in cells.bytes().enumerate().filter(|(_, cell)| *cell == b'1') {
                    image.pixels[(high - 1 - row) * wide + column] = Color32::WHITE;
                    inside.extend_with(Pos2::new(column as f32, row as f32) * 2.0);
                    inside.extend_with(Pos2::new(column as f32 + 1.0, row as f32 + 1.0) * 2.0);
                }
            }
            if !inside.is_positive() {
                return None;
            }
            let inside = inside.expand(5.0); // a little room around
            self.ground = Some((ui.ctx().load_texture("analysis-ground", image, egui::TextureOptions::LINEAR), inside));
        }
        self.ground.as_ref().map(|(texture, inside)| (texture.id(), *inside))
    }
    fn heat(&mut self, ui: &egui::Ui, heat: &Heat, color: Color32) -> egui::TextureId {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (&heat.id, heat.team, heat.at, color.to_array()).hash(&mut hasher);
        let key = hasher.finish();
        if self.heat.as_ref().is_none_or(|(there, _)| *there != key) {
            let mut image = egui::ColorImage::filled([64, 64], Color32::TRANSPARENT);
            for (k, cell) in heat.cells.iter().take(64 * 64).enumerate() {
                image.pixels[(63 - k / 64) * 64 + k % 64] = color.gamma_multiply(f32::from(*cell) / 255.0 * 0.6);
            }
            self.heat = Some((key, ui.ctx().load_texture("analysis-heat", image, egui::TextureOptions::LINEAR)));
        }
        self.heat.as_ref().map(|(_, texture)| texture.id()).unwrap_or_default()
    }
}

pub struct OnMap<'a> {
    pub scene: Option<&'a Scene>,
    pub heat: Option<&'a Heat>,
    /// Those of the moment.
    pub marked: &'a [u8],
    /// Whose abilities that could be used are shown.
    pub zones_of: u8,
    /// Where it was, when no hero stands for it.
    pub place: Option<[f32; 2]>,
    /// The loop shown: buildings that had fallen are gone.
    pub at: u32,
}
pub fn map(ui: &mut egui::Ui, drawn: &mut Drawn, picture: &Picture, report: &Report, faces: &Faces, on: &OnMap, most: Vec2, p: &Palette) {
    let Some((ground, inside)) = drawn.ground(ui, picture) else {
        ui.label(RichText::new("Карты нет в данных матча").size(13.0).color(p.text_tertiary));
        return;
    };
    let scale = (most.x / inside.width()).min(most.y / inside.height());
    let (rect, response) = ui.allocate_exact_size(Vec2::new(most.x, inside.height() * scale), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, p.base);
    let free = (rect.width() - inside.width() * scale) / 2.0;
    let to = |at: [f32; 2]| Pos2::new(rect.left() + free + (at[0] - inside.left()) * scale, rect.bottom() - (at[1] - inside.top()) * scale);
    let whole = Rect::from_two_pos(to([0.0, 0.0]), to([MAP, MAP]));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(ground, whole, uv, kit::mix(p.base, p.text, 0.1));
    if let Some(heat) = on.heat {
        painter.image(drawn.heat(ui, heat, side_color(p, heat.team)), whole, uv, Color32::WHITE);
    }
    for building in picture.buildings.iter().filter(|building| building.came <= on.at && building.gone > on.at) {
        let color = side_color(p, building.team).gamma_multiply(0.75);
        painter.rect_filled(Rect::from_center_size(to(building.at), Vec2::splat((2.0 * building.size * scale).max(3.0))), 1.5, color);
    }
    let Some(scene) = on.scene else { return };
    for zone in scene.zones.iter().filter(|zone| zone.team == on.zones_of) {
        let color = side_color(p, zone.team);
        painter.circle(to(zone.at), (zone.range + zone.radius) * scale, color.gamma_multiply(0.05), Stroke::new(1.0, color.gamma_multiply(0.35)));
    }
    let team = |place: u8| report.players.iter().find(|player| player.place == place).map_or(0, |player| player.team);
    for hero in scene.heroes.iter().filter(|hero| hero.alive) {
        let color = side_color(p, team(hero.place));
        painter.add(egui::Shape::line(hero.way.iter().map(|at| to(*at)).collect(), Stroke::new(1.5, color.gamma_multiply(0.7))));
    }
    let mut under = None;
    // the marked ones last, above the others
    let mut order: Vec<_> = scene.heroes.iter().filter(|hero| hero.alive).collect();
    order.sort_by_key(|hero| on.marked.contains(&hero.place));
    for hero in order {
        let is_marked = on.marked.contains(&hero.place);
        let (at, radius) = (to(hero.at), if is_marked { 14.0 } else { 10.0 });
        painter.circle_filled(at, radius + 2.0, if is_marked { p.text } else { p.base });
        faces.round(&painter, hero.place, at, radius, side_color(p, team(hero.place)));
        if response.hover_pos().is_some_and(|pointer| pointer.distance(at) <= radius + 2.0) {
            under = Some(hero);
        }
    }
    if let Some(at) = on.place.filter(|_| on.marked.is_empty()) {
        painter.circle_stroke(to(at), 13.0, Stroke::new(2.0, p.text));
    }
    if let Some(hero) = under {
        let name = report.players.iter().find(|player| player.place == hero.place).map_or("", |player| &player.hero);
        let ready = scene.zones.iter().filter(|zone| zone.player == hero.place).count();
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(kit::semibold(name, 13.5).color(p.text));
            ui.label(RichText::new(format!("Здоровье {:.0} %", hero.life * 100.0)).size(12.5).color(p.text_secondary));
            ui.label(RichText::new(format!("Способностей по площади или с дальностью готово: {ready}")).size(12.5).color(p.text_secondary));
        });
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
