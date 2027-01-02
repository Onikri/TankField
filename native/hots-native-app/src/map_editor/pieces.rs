//! A piece of the map as it is, ground and all: framed, taken into the hand, turned, put elsewhere. It stays in the hand from one map to the next.
use super::land::Eye;
use super::painting::names_in;
use super::relief::below;
use super::tools::Tool;
use super::Editor;
use crate::egui::{self, Color32, Rect, RichText, Stroke};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{swatch, At, Spin, Swatch, Symmetry, Takes, MOST_CAMPS};

#[derive(Default)]
pub(super) struct Pieces {
    hand: Option<Swatch>,
    /// Where the frame begins, while it is drawn.
    from: Option<At>,
    /// Where the piece goes that is asked for by the pointer.
    takes: Takes,
}
impl Editor {
    fn take_the_piece(&mut self, frame: [i32; 4]) {
        let Some(ground) = self.ground_paint().filter(|_| self.land.is_known()) else { return self.say("Земля ещё читается") };
        let names = names_in(&ground, self.project.paint());
        let piece = Swatch::of(&self.project, frame, &names, &|block| ground.set(block));
        let ([wide, high], [things, lines, areas]) = (piece.size(), piece.holds());
        self.say(format!("Взят кусок {wide} × {high}: предметов {things}, линий {lines}, областей {areas}"));
        self.pieces.hand = Some(piece);
    }
    fn lay_the_piece(&mut self, corner: [i32; 2]) {
        let (Some(ground), Some(book), Some(piece)) = (self.ground_paint().filter(|_| self.land.is_known()), self.book.clone(), self.pieces.hand.take()) else { return };
        let takes = self.pieces.takes;
        let new = piece.things(corner).iter().filter(|thing| thing.is_camp()).count() * if self.project.symmetry == Symmetry::None { 1 } else { 2 };
        if takes.things && new > 0 && new + self.camp_count() > MOST_CAMPS {
            self.pieces.hand = Some(piece);
            return self.say(format!("На карте может быть не больше {MOST_CAMPS} лагерей"));
        }
        let names = names_in(&ground, self.project.paint());
        let (land, lining) = (&self.land, &self.lining);
        let laid = self.project.lay(&book.kinds, &piece, corner, takes, &names, &|block| ground.set(block), &|x, y| below(land, lining, x, y));
        self.pieces.hand = Some(piece);
        self.changed(laid.changes);
        self.look_at_the_draft();
        self.touched();
        if laid.bare > 0 {
            self.say("Кусок поставлен. Часть текстур в этом месте карты не водится: там осталась своя земля");
        }
    }
    fn spin_the_piece(&mut self, how: Spin) {
        if let (Some(book), Some(piece)) = (self.book.clone(), &mut self.pieces.hand) {
            piece.spin(&book.kinds, how);
        }
    }
    pub(super) fn piece_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, released, right, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.primary_released(), pointer.secondary_pressed(), pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let here = if self.pieces.from.is_some() { latest } else { hover };
        self.under.ground = here.and_then(|at| self.meets(&eye, at));
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if right && hover.is_some() {
            if self.pieces.from.take().is_none() && self.pieces.hand.take().is_none() { self.let_go() }
            return;
        }
        let at = self.under.at();
        if let (true, true, Some(at)) = (pressed, hover.is_some(), at) {
            match self.pieces.hand.as_ref().map(|piece| piece.corner(at)) {
                Some(corner) => self.lay_the_piece(corner),
                None => self.pieces.from = Some(at),
            }
        }
        if released {
            if let (Some(from), Some(to)) = (self.pieces.from.take(), at) {
                self.take_the_piece(swatch::frame(from, to));
            }
        }
    }
    pub(super) fn piece_key(&mut self, key: egui::Key, shift: bool) -> bool {
        match key {
            egui::Key::Escape if self.pieces.from.take().is_some() || self.pieces.hand.take().is_some() => {}
            egui::Key::E if self.pieces.hand.is_some() => self.spin_the_piece(if shift { Spin::Left } else { Spin::Right }),
            egui::Key::X if self.pieces.hand.is_some() => self.spin_the_piece(Spin::Mirror),
            _ => return false,
        }
        true
    }
    pub(super) fn piece_hint(&self) -> String {
        if self.pieces.hand.is_some() { "Щёлкните, куда поставить   E — повернуть   X — отразить   Esc — бросить" } else { "Обведите кусок карты рамкой" }.to_owned()
    }
    /// The frame on the ground, and the things of the piece where they would stand.
    pub(super) fn paint_the_piece(&self, p: &Palette, line: &dyn Fn([f32; 2], [f32; 2], Stroke), ring: &dyn Fn(At, f64, Stroke)) {
        let Some(at) = self.under.at().filter(|_| self.tool == Tool::Piece) else { return };
        let frame = match (&self.pieces.hand, self.pieces.from) {
            (Some(piece), _) => {
                let ([x, y], [wide, high]) = (piece.corner(at), piece.size());
                Some([x, y, wide, high])
            }
            (None, Some(from)) => Some(swatch::frame(from, at)),
            _ => None,
        };
        let Some([x, y, wide, high]) = frame else { return };
        let square = |other: bool, stroke: Stroke| {
            let place = |i: i32, j: i32| {
                let at = At::of(f64::from(x + i), f64::from(y + j));
                if other { self.project.symmetry.place(at, self.project.middle) } else { at }.real().map(|k| k as f32)
            };
            // along the ground, it bends
            for k in (0..wide).step_by(2) {
                line(place(k, 0), place(k + 2, 0), stroke);
                line(place(k, high), place(k + 2, high), stroke);
            }
            for k in (0..high).step_by(2) {
                line(place(0, k), place(0, k + 2), stroke);
                line(place(wide, k), place(wide, k + 2), stroke);
            }
        };
        square(false, Stroke::new(2.5, p.accent));
        if let Some(piece) = &self.pieces.hand {
            if self.project.symmetry != Symmetry::None {
                square(true, Stroke::new(1.5, kit::with_alpha(p.accent, 0.6)));
            }
            if self.pieces.takes.things {
                piece.things([x, y]).iter().take(200).for_each(|thing| ring(thing.at, 0.6, Stroke::new(1.5, kit::with_alpha(Color32::WHITE, 0.8))));
            }
        }
    }
    pub(super) fn piece_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::Vec2::splat(8.0);
        super::fresh_panel::heading(ui, p, "Кусок карты");
        match self.pieces.hand.as_ref().map(|piece| (piece.size(), piece.holds())) {
            None => {
                ui.label(RichText::new(format!("Обведите рамкой место на карте. Его земля, краска, дороги, области и предметы окажутся в руке. Сторона рамки — до {} клеток.", swatch::LARGEST_PIECE)).color(p.text_secondary));
            }
            Some(([wide, high], [things, lines, areas])) => {
                ui.label(RichText::new(format!("В руке {wide} × {high} клеток\nПредметов {things}, линий {lines}, областей {areas}")).color(p.text));
                ui.horizontal(|ui| {
                    for (icon, name, key, how) in [(icons::ARROW_CLOCKWISE, "Повернуть направо", "E", Spin::Right), (icons::ARROW_COUNTER_CLOCKWISE, "Повернуть налево", "Shift+E", Spin::Left), (icons::FLIP_HORIZONTAL, "Отразить", "X", Spin::Mirror)] {
                        if kit::icon_button(ui, icon, false, true, name, Some(key)).clicked() {
                            self.spin_the_piece(how);
                        }
                    }
                    if kit::button(ui, None, "Бросить", false).on_hover_text("Взять другой кусок (Esc)").clicked() {
                        self.pieces.hand = None;
                    }
                });
            }
        }
        super::fresh_panel::heading(ui, p, "Что переносить");
        let takes = &mut self.pieces.takes;
        kit::switch_row(ui, icons::MOUNTAINS, "Рельеф и проход", &mut takes.land);
        kit::switch_row(ui, icons::PAINT_BRUSH, "Краску", &mut takes.paint);
        kit::switch_row(ui, icons::TREE_EVERGREEN, "Предметы, дороги, области", &mut takes.things);
        ui.label(RichText::new("Земля куска заменит ту, что была под ним. Герои остаются на месте. Кусок остаётся в руке, если открыть другую карту.").size(12.0).color(p.text_tertiary));
        self.draft_strip(ui, p);
    }
    /// `engine editor piece take X Y X Y`, `put X Y` its middle, `left`, `right`, `mirror`
    pub(super) fn piece_told(&mut self, rest: &str) -> Result<(), String> {
        self.tool = Tool::Piece;
        let mut words = rest.split_whitespace();
        let what = words.next().unwrap_or_default();
        let numbers: Vec<f64> = words.map(str::parse).collect::<Result<_, _>>().map_err(|_| "a place?".to_owned())?;
        match (what, &numbers[..]) {
            ("take", [a, b, c, d]) => self.take_the_piece(swatch::frame(At::of(*a, *b), At::of(*c, *d))),
            ("put", [x, y]) => {
                let corner = self.pieces.hand.as_ref().ok_or("nothing in the hand")?.corner(At::of(*x, *y));
                self.lay_the_piece(corner);
            }
            ("left", []) => self.spin_the_piece(Spin::Left),
            ("right", []) => self.spin_the_piece(Spin::Right),
            ("mirror", []) => self.spin_the_piece(Spin::Mirror),
            _ => return Err("piece take|put|left|right|mirror".into()),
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
