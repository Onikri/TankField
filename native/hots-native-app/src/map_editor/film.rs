//! The film before a map is played (story.rs of the model): made from where the camera stands, shown over the resting match, then the match goes on.
use super::inspector::number_field;
use super::{Editor, Going};
use crate::egui::{self, Align2, Color32, Key, Rect, RichText, Vec2};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{story, Angle, At, Fixed, Shot};
use hots_play::play::live::Command;
use hots_play::play::surface::camera::View;
use std::time::Instant;

/// It is being shown.
pub(crate) struct Film {
    since: Instant,
    shots: Vec<Shot>,
    /// The match goes on when it is over: it is shown before a trial.
    then_play: bool,
}

impl Editor {
    pub(super) fn show_the_film(&mut self, then_play: bool) {
        self.show_shots(self.project.intro.clone(), then_play);
    }
    /// `then_play`: the match stands meanwhile, and goes on when it is over.
    pub(super) fn show_shots(&mut self, shots: Vec<Shot>, then_play: bool) {
        self.film = Some(Film { since: Instant::now(), shots, then_play });
    }
    /// One picture in the middle of the match, which goes on meanwhile: a rule of the map shows it.
    pub(super) fn show_a_place(&mut self, shot: &Shot) {
        self.film = Some(Film { since: Instant::now(), shots: vec![shot.clone()], then_play: false });
    }
    /// A trial begins: first the film, if the map has one that was not seen yet. False: the match may go on.
    pub(super) fn begins_with_a_film(&mut self) -> bool {
        let is_new = !self.project.intro.is_empty() && self.project.intro != self.film_seen;
        if is_new {
            self.film_seen.clone_from(&self.project.intro);
            self.show_the_film(true);
        }
        is_new
    }
    pub(super) fn end_the_film(&mut self, engine: &mut Engine) {
        if self.film.take().is_some_and(|film| film.then_play) && self.going == Going::Tried {
            engine.send(Command::Play);
        }
    }
    /// The camera's place while it is shown. Every picture.
    pub(super) fn filmed(&mut self, engine: &mut Engine) -> Option<View> {
        let film = self.film.as_ref()?;
        let Some((_, seen)) = story::seen_at(&film.shots, film.since.elapsed().as_secs_f64()) else {
            self.end_the_film(engine);
            return None;
        };
        let now = engine.shared.talk.cameras().shown.view();
        Some(View {
            at: seen.at.map(|x| x as f32),
            follow: None,
            person: None,
            yaw: seen.turn.to_radians() as f32,
            pitch: seen.steep.to_radians() as f32,
            distance: seen.distance as f32,
            fov: seen.lens.to_radians() as f32,
            ..now
        })
    }
    /// Over the picture: the bars of a film, what is told, the way out.
    pub(super) fn film_over(&mut self, ui: &egui::Ui, place: Rect, engine: &mut Engine) {
        let Some(film) = &self.film else { return };
        let (seconds, shots) = (film.since.elapsed().as_secs_f64(), &film.shots);
        let Some((k, _)) = story::seen_at(shots, seconds) else { return };
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("map film"))).with_clip_rect(place);
        let bar = place.height() * 0.09;
        painter.rect_filled(Rect::from_min_size(place.min, Vec2::new(place.width(), bar)), 0.0, Color32::BLACK);
        painter.rect_filled(Rect::from_min_max(egui::pos2(place.left(), place.bottom() - bar), place.max), 0.0, Color32::BLACK);
        // the words come with the shot, softly
        let text = &shots[k].text;
        if !text.is_empty() {
            let came = shots[..=k].iter().enumerate().map(|(i, shot)| if i == 0 { 0.0 } else { shot.flies.real().max(0.0) } + if i < k { shot.stays.real().max(0.0) } else { 0.0 }).sum::<f64>();
            let before = if k == 0 { 0.0 } else { came - shots[k].flies.real().max(0.0) };
            let clear = ((seconds - before) / 0.4).clamp(0.0, 1.0) as f32;
            let galley = painter.layout(text.clone(), egui::FontId::proportional((place.height() / 32.0).clamp(18.0, 34.0)), kit::with_alpha(Color32::WHITE, clear), place.width() * 0.72);
            let at = Align2::CENTER_BOTTOM.anchor_size(egui::pos2(place.center().x, place.bottom() - bar - 18.0), galley.size());
            painter.rect_filled(at.expand2(Vec2::new(18.0, 10.0)), 10.0, Color32::from_black_alpha((170.0 * clear) as u8));
            painter.galley(at.min, galley, Color32::WHITE);
        }
        let mut is_over = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Space) || input.consume_key(egui::Modifiers::NONE, Key::Escape));
        egui::Area::new(egui::Id::new("map film skip")).order(egui::Order::Foreground).pivot(Align2::LEFT_CENTER).fixed_pos(egui::pos2(place.left() + 14.0, place.top() + bar / 2.0)).show(ui.ctx(), |ui| {
            is_over |= kit::button(ui, Some(icons::SKIP_FORWARD), "Пропустить  Пробел", false).clicked();
        });
        ui.ctx().request_repaint();
        if is_over {
            self.end_the_film(engine);
        }
    }

    /// The camera as it stands now, as a shot.
    pub(super) fn shot_of_now(&self, engine: &Engine) -> Shot {
        let view = engine.shared.talk.cameras().shown.view();
        Shot {
            at: At::of(view.at[0].into(), view.at[1].into()),
            turn: Angle::of(f64::from(view.yaw).to_degrees()),
            steep: Angle::of(f64::from(view.pitch).to_degrees()),
            distance: Fixed::of(view.distance.into()),
            lens: Angle::of(f64::from(view.fov).to_degrees()),
            ..Shot::default()
        }
    }
    pub(super) fn add_a_shot(&mut self, engine: &Engine) {
        if self.project.intro.len() >= story::MOST_SHOTS {
            return self.say(format!("Во вступлении не больше {} кадров", story::MOST_SHOTS));
        }
        self.project.intro.push(self.shot_of_now(engine));
        self.touched();
    }
    /// Its part of the map's own settings.
    pub(super) fn film_fields(&mut self, ui: &mut egui::Ui, p: &Palette, engine: &Engine) {
        ui.add_space(6.0);
        ui.label(kit::semibold("Вступление", 14.0).color(p.text));
        ui.label(RichText::new("Короткий ролик перед игрой: камера летит от кадра к кадру и объясняет карту").size(12.0).color(p.text_secondary));
        let mut shots = self.project.intro.clone();
        if self.edit_shots(ui, p, engine, &mut shots) {
            self.project.intro = shots;
            self.touched();
        }
    }
    /// The shots of a film one under another. True: something is not as it was.
    pub(super) fn edit_shots(&mut self, ui: &mut egui::Ui, p: &Palette, engine: &Engine, shots: &mut Vec<Shot>) -> bool {
        let mut is_new = false;
        let (mut gone, mut up, mut anew) = (None, None, None);
        for (k, shot) in shots.iter_mut().enumerate() {
            ui.push_id(("shot", k), |ui| {
                ui.horizontal(|ui| {
                    ui.label(kit::semibold(format!("Кадр {}", k + 1), 13.0).color(p.text));
                    if kit::icon_button(ui, icons::CAMERA, false, true, "Снять заново с этого места камеры", None).clicked() {
                        anew = Some(k);
                    }
                    if kit::icon_button(ui, icons::ARROW_UP, false, k > 0, "Раньше", None).clicked() {
                        up = Some(k);
                    }
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать кадр", None).clicked() {
                        gone = Some(k);
                    }
                });
                is_new |= ui.add(egui::TextEdit::multiline(&mut shot.text).hint_text("Что сказать игроку").desired_rows(2).desired_width(f32::INFINITY)).changed();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Стоит, с").size(12.0).color(p.text_secondary));
                    if let Some(new) = number_field(ui, "stays", shot.stays.real(), 0.5..=60.0, 0.1, "") {
                        (shot.stays, is_new) = (Fixed::of(new), true);
                    }
                    if k > 0 {
                        ui.label(RichText::new("Летит, с").size(12.0).color(p.text_secondary)).on_hover_text("0: кадр сменяется сразу");
                        if let Some(new) = number_field(ui, "flies", shot.flies.real(), 0.0..=30.0, 0.1, "") {
                            (shot.flies, is_new) = (Fixed::of(new), true);
                        }
                    }
                });
            });
        }
        if let Some(k) = anew {
            let shot = self.shot_of_now(engine);
            shots[k] = Shot { text: std::mem::take(&mut shots[k].text), flies: shots[k].flies, stays: shots[k].stays, ..shot };
        }
        if let Some(k) = up {
            shots.swap(k - 1, k);
        }
        if let Some(k) = gone {
            shots.remove(k);
        }
        is_new |= anew.is_some() || up.is_some() || gone.is_some();
        ui.horizontal(|ui| {
            if kit::button(ui, Some(icons::PLUS), "Кадр отсюда", false).on_hover_text("Наведите камеру и добавьте: кадр запомнит, что сейчас видно").clicked() {
                if shots.len() < story::MOST_SHOTS {
                    shots.push(self.shot_of_now(engine));
                    is_new = true;
                } else {
                    self.say(format!("В ролике не больше {} кадров", story::MOST_SHOTS));
                }
            }
            if !shots.is_empty() && kit::button(ui, Some(icons::PLAY), "Показать", false).on_hover_text(format!("{:.0} с", story::length(shots).ceil())).clicked() {
                self.show_shots(shots.clone(), false);
            }
        });
        is_new
    }
    /// `engine editor film add [TEXT] | show | end | clear`.
    pub(super) fn film_told(&mut self, engine: &mut Engine, rest: &str) -> Result<(), String> {
        let (word, text) = rest.split_once(' ').unwrap_or((rest, ""));
        match word {
            "add" => {
                self.add_a_shot(engine);
                if let Some(shot) = self.project.intro.last_mut() {
                    shot.text = text.to_owned();
                }
            }
            "show" => self.show_the_film(false),
            "end" => self.end_the_film(engine),
            "clear" => self.project.intro.clear(),
            _ => return Err("add TEXT, show, end, clear".into()),
        }
        Ok(())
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
