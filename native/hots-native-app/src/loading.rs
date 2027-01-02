//! What the window shows while the engine starts and opens a map: the program's mark, the map's name and a bar.
//! How far the map is comes from the engine's own report of its loading (`Event::Opening`). It counts steps, not time, and its start tells nothing,
//! so what each part took here the last time (`loading.json` in the engine's folder) says how much of the bar it is.

use crate::egui::{self, epaint::Vertex, Align2, Color32, FontId, Mesh, Pos2, Rect, Stroke, Vec2};
use crate::engine_view::{self, Engine, Stage};
use crate::theme;
use crate::ui::kit::{self, with_alpha};
use egui_phosphor::regular as icons;
use hots_play::play::surface;
use std::time::{Duration, Instant};

const START: usize = 0;
const MAP: usize = 1;
const LEAD: usize = 2;

/// What an opening took here: the three parts in seconds, and at what share of its time the map was at each percent.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Took {
    parts: [f32; 3],
    map: Vec<f32>,
}
impl Default for Took {
    /// The first time: 98858 on the computer it was made on.
    fn default() -> Self {
        Self { parts: [4.0, 8.5, 1.5], map: (0..=100).map(|k| k as f32 / 100.0).collect() }
    }
}
impl Took {
    fn file() -> std::path::PathBuf {
        engine_view::engine_folder().join("loading.json")
    }
    fn load() -> Self {
        let kept = std::fs::read(Self::file()).ok().and_then(|text| serde_json::from_slice::<Self>(&text).ok());
        kept.filter(|kept| kept.map.len() == 101 && kept.parts.iter().chain(&kept.map).all(|x| x.is_finite() && *x >= 0.0)).unwrap_or_default()
    }
    fn save(&self) {
        if let Ok(text) = serde_json::to_vec(self) {
            let _ = std::fs::write(Self::file(), text);
        }
    }
}

pub struct Loading {
    since: Instant,
    part: usize,
    /// The part it began with: an opening after the first has no start of the engine.
    first: usize,
    part_since: Instant,
    percent: u8,
    /// Seconds since the part's begin at which each percent came.
    came: Vec<f32>,
    now: [f32; 3],
    took: Took,
    /// When the match was open, by the pictures' clock.
    ready: Option<(u64, Instant)>,
    /// Since when nothing is asked of the engine.
    idle: Option<Instant>,
    name: Option<String>,
    bar: f32,
}

impl Loading {
    pub fn new(starts: bool) -> Self {
        let first = if starts { START } else { MAP };
        Self { since: Instant::now(), part: first, first, part_since: Instant::now(), percent: 0, came: Vec::new(), now: [0.0; 3], took: Took::load(), ready: None, idle: None, name: None, bar: 0.0 }
    }
    fn enters(&mut self, part: usize) {
        while self.part < part {
            self.now[self.part] = self.part_since.elapsed().as_secs_f32();
            crate::write_runtime_log(&format!("[LOADING] part {} took {:.1} s", self.part, self.now[self.part]));
            (self.part, self.part_since, self.percent) = (self.part + 1, Instant::now(), 0);
        }
    }
    fn map_is_at(&mut self, percent: u8) {
        self.percent = self.percent.max(percent.min(100));
        while self.came.len() <= self.percent as usize {
            self.came.push(self.part_since.elapsed().as_secs_f32());
        }
    }
    fn is_done(&mut self) {
        self.enters(LEAD);
        self.now[LEAD] = self.part_since.elapsed().as_secs_f32();
        crate::write_runtime_log(&format!("[LOADING] part 2 took {:.1} s, {:.1} s in all", self.now[LEAD], self.since.elapsed().as_secs_f32()));
        for part in self.first..=LEAD {
            self.took.parts[part] = self.now[part];
        }
        if self.came.len() > 1 && self.now[MAP] > 0.0 {
            let share = |k: usize| self.came.get(k).map_or(1.0, |at| (at / self.now[MAP]).min(1.0));
            self.took.map = (0..=100).map(share).collect();
        }
        self.took.save();
    }
    /// The bar, 0..1. A part that says nothing of itself goes on by its time and does not come to its end.
    fn share(&self) -> f32 {
        let parts = &self.took.parts;
        let by_time = |part: usize| 1.0 - (-2.0 * self.part_since.elapsed().as_secs_f32() / parts[part].max(0.2)).exp();
        let of_part = match self.part {
            MAP => {
                let (from, to) = (self.took.map[self.percent as usize], self.took.map.get(self.percent as usize + 1).copied().unwrap_or(1.0));
                // between two reports: as far as the last time, never past the next one
                (self.part_since.elapsed().as_secs_f32() / parts[MAP].max(0.2)).clamp(from, to.max(from))
            }
            part => by_time(part),
        };
        let all: f32 = parts[self.first..].iter().sum();
        let done: f32 = parts[self.first..self.part].iter().sum();
        ((done + parts[self.part] * of_part) / all.max(0.1)).clamp(0.0, 1.0)
    }
}

/// After the engine's news were read.
pub fn follow(engine: &mut Engine) {
    let failed = engine.error.is_some() || engine.stage == Stage::Failed;
    let Some(mut loading) = engine.loading.take().filter(|_| !failed) else { return };
    loading.name = engine.map_title().or(loading.name);
    let waits = engine.is_preparing();
    match engine.stage {
        Stage::Idle if !waits => {
            if loading.part == START {
                loading.enters(MAP);
                loading.took.parts[START] = loading.now[START];
                loading.took.save();
            }
            if loading.idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(500) {
                return; // it stands ready, nothing is to be opened
            }
        }
        Stage::Opening(percent) => {
            loading.enters(MAP);
            if waits { loading.part_since = Instant::now() } else { loading.map_is_at(percent) }
        }
        Stage::Running => {
            loading.enters(LEAD);
            let (ready, since) = *loading.ready.get_or_insert_with(|| (surface::now(), Instant::now()));
            let first = if engine.file.ends_with(".local") { engine_view::FIRST } else { 0 };
            let stands = engine.seeking.is_none() && engine.picture_made() > ready && engine.position().is_some_and(|at| at >= f64::from(first));
            if stands || since.elapsed() > Duration::from_secs(15) {
                loading.is_done();
                return;
            }
        }
        _ => {}
    }
    engine.loading = Some(loading);
}

/// A disc whose colour fades out to its edge.
fn glow(at: Pos2, radius: f32, color: Color32) -> Mesh {
    const SIDES: u32 = 48;
    let mut mesh = Mesh::default();
    let vertex = |pos, color| Vertex { pos, uv: egui::epaint::WHITE_UV, color };
    mesh.vertices.push(vertex(at, color));
    for k in 0..SIDES {
        mesh.vertices.push(vertex(at + radius * Vec2::angled(k as f32 / SIDES as f32 * std::f32::consts::TAU), Color32::TRANSPARENT));
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % SIDES);
    }
    mesh
}

/// The ground of the screen and the mark, with arcs around it that turn by `seconds`.
fn mark(painter: &egui::Painter, rect: Rect, seconds: f32) {
    let p = &theme::current(painter.ctx());
    let (top, bottom) = (p.layer, p.base);
    let mut ground = Mesh::default();
    for (pos, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
        ground.vertices.push(Vertex { pos, uv: egui::epaint::WHITE_UV, color });
    }
    ground.indices = vec![0, 1, 2, 0, 2, 3];
    painter.add(ground);
    let heart = rect.center() - Vec2::new(0.0, 96.0);
    painter.add(glow(heart, 260.0, with_alpha(p.accent, 0.20)));
    for (radius, speed, long, alpha) in [(60.0_f32, 0.9_f32, 1.7_f32, 0.85_f32), (74.0, -0.55, 2.6, 0.40), (88.0, 0.35, 1.1, 0.22)] {
        painter.circle_stroke(heart, radius, Stroke::new(1.0, with_alpha(p.accent, 0.10)));
        let arc = (0..=40).map(|k| heart + radius * Vec2::angled(seconds * speed + long * k as f32 / 40.0)).collect();
        painter.add(egui::Shape::line(arc, Stroke::new(2.0, with_alpha(p.accent, alpha))));
    }
    painter.rect_filled(Rect::from_center_size(heart, Vec2::splat(64.0)), 17.0, p.accent_fill);
    painter.text(heart, Align2::CENTER_CENTER, icons::SHIELD_CHEVRON, FontId::proportional(38.0), p.on_accent);
    painter.text(rect.center() + Vec2::new(0.0, 34.0), Align2::CENTER_CENTER, "TANK FIELD", FontId::new(34.0, theme::semibold()), p.text);
}

/// The engine is ready and nothing is open: what one can do, in the place of an empty picture.
pub fn waits(ui: &mut egui::Ui, rect: Rect, app: &mut crate::NativeApp) {
    mark(&ui.painter().with_clip_rect(rect), rect, 0.0);
    let row = Rect::from_center_size(rect.center() + Vec2::new(0.0, 100.0), Vec2::new(330.0, 34.0));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
    ui.spacing_mut().item_spacing.x = 12.0;
    if kit::button(&mut ui, Some(icons::PLAY), "Новая тренировка", true).clicked() {
        crate::engine_training::open(app);
    }
    if kit::button(&mut ui, Some(icons::FILM_STRIP), "Открыть реплей", false).clicked() {
        app.replay_list_open = true;
    }
}

/// Over the whole of the engine's place. `rect`: that place.
pub fn screen(ui: &egui::Ui, rect: Rect, engine: &mut Engine) {
    let what = match engine.stage {
        Stage::Starting | Stage::Idle => engine_view::comes().unwrap_or_else(|| "Запускаю движок".to_owned()),
        Stage::Running => "Готовлю поле".to_owned(),
        _ => "Загружаю карту".to_owned(),
    };
    let starts = engine.stage == Stage::Starting && engine_view::comes().is_none();
    let Some(loading) = &mut engine.loading else { return };
    // the bar runs after what is so, and never back
    loading.bar += (loading.share() - loading.bar).max(0.0) * (ui.input(|input| input.stable_dt).min(0.1) * 6.0).min(1.0);
    let p = &theme::current(ui.ctx());
    let painter = ui.painter().with_clip_rect(rect);
    let seconds = loading.since.elapsed().as_secs_f32();
    mark(&painter, rect, seconds);

    let middle = |down: f32| rect.center() + Vec2::new(0.0, down);
    if let Some(name) = &loading.name {
        painter.text(middle(66.0), Align2::CENTER_CENTER, name, FontId::proportional(17.0), p.text_secondary);
    }
    let track = Rect::from_center_size(middle(104.0), Vec2::new(420_f32.min(rect.width() - 60.0).max(80.0), 6.0));
    painter.rect_filled(track, 3.0, Color32::from_white_alpha(22));
    let fill = Rect::from_min_size(track.min, Vec2::new((track.width() * loading.bar).max(6.0), track.height()));
    painter.rect_filled(fill, 3.0, p.accent);
    painter.text(track.left_bottom() + Vec2::new(0.0, 12.0), Align2::LEFT_TOP, what, FontId::proportional(14.0), p.text_secondary);
    painter.text(track.right_bottom() + Vec2::new(0.0, 12.0), Align2::RIGHT_TOP, format!("{:.0} с", seconds.floor()), FontId::proportional(14.0), p.text_tertiary);
    if starts && seconds > 12.0 {
        painter.text(middle(152.0), Align2::CENTER_CENTER, "Первые два запуска новой версии дольше обычных", FontId::proportional(13.0), p.text_tertiary);
    }
    ui.ctx().request_repaint_after(Duration::from_millis(16));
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
