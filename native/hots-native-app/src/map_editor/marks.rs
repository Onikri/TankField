//! Where the two sides of a map of one's own begin: the cores and the heroes' starts, pulled over the ground. With them the sounds of places and the
//! corners of the square the camera stays in, on any map.
use super::land::Eye;
use super::{Editor, Going};
use crate::egui::{self, Pos2, Rect};
use crate::engine_view::Engine;
use egui_phosphor::regular as icons;
use hots_map_project::{scene::{NOISES, MOST_SOUNDS}, At, Fixed, Own, Sound, Symmetry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    Core(usize),
    Start(usize),
    Sound(usize),
    /// A corner of the camera's square.
    View(usize),
}
pub(super) struct Mark {
    pub which: Which,
    pub at: At,
    /// None: nobody's.
    pub is_blue: Option<bool>,
    pub icon: &'static str,
    pub label: &'static str,
    pub radius: f64,
    pub is_held: bool,
}
#[derive(Default)]
pub(super) struct Hand {
    pull: Option<(Which, Was)>,
    /// The sound the next click puts there.
    pub noise: Option<usize>,
}
/// All that marks change, as it was.
type Was = (Option<Own>, Vec<Sound>, Option<[At; 2]>);
impl Hand {
    pub fn is_down(&self) -> bool {
        self.pull.is_some()
    }
}
impl Editor {
    /// None: the ground is one of the game's or of the client's, and has its sides itself.
    pub(super) fn all_marks(&self) -> Vec<Mark> {
        let held = self.marks.pull.as_ref().map(|pull| pull.0);
        let nobodys = |which, at, icon, label| Mark { which, at, is_blue: None, icon, label, radius: 1.5, is_held: held == Some(which) };
        let name = |sound: &Sound| NOISES.iter().find(|one| one.0 == sound.name).map_or("Звук", |one| one.1);
        let sounds = self.project.sounds.iter().enumerate().map(|(k, sound)| nobodys(Which::Sound(k), sound.at, icons::SPEAKER_HIGH, name(sound)));
        let corners = self.project.bounds.iter().flatten().enumerate().map(|(k, at)| nobodys(Which::View(k), *at, icons::FRAME_CORNERS, "Камера"));
        let others: Vec<Mark> = sounds.chain(corners).collect();
        let Some(own) = &self.project.own else { return others };
        let one = |which, at, side: usize, icon, label, radius| Mark { which, at, is_blue: Some(side == 0), icon, label, radius, is_held: held == Some(which) };
        (0..2).flat_map(|k| [one(Which::Core(k), own.cores[k], k, icons::CASTLE_TURRET, "Ядро", 5.0), one(Which::Start(k), own.starts[k], k, icons::FLAG_PENNANT, "Старт", 3.0)]).chain(others).collect()
    }
    fn marked(&self) -> Was {
        (self.project.own.clone(), self.project.sounds.clone(), self.project.bounds)
    }
    fn put_mark(&mut self, which: Which, at: At) {
        let (symmetry, middle) = (self.project.symmetry, self.project.middle);
        match which {
            Which::Sound(k) => {
                if let Some(sound) = self.project.sounds.get_mut(k) {
                    sound.at = at;
                }
                return;
            }
            Which::View(k) => {
                if let Some(corners) = &mut self.project.bounds {
                    corners[k] = at;
                }
                return;
            }
            _ => {}
        }
        let Some(own) = &mut self.project.own else { return };
        let [left, bottom, right, top] = own.square().map(f64::from);
        let inside = |at: At, edge: f64| {
            let [x, y] = at.real();
            At::of(x.clamp(left + edge, right - edge), y.clamp(bottom + edge, top - edge))
        };
        let (all, k, edge) = match which {
            Which::Core(k) => (&mut own.cores, k, 5.0),
            Which::Start(k) => (&mut own.starts, k, 3.0),
            Which::Sound(_) | Which::View(_) => return,
        };
        all[k] = inside(at, edge);
        if symmetry != Symmetry::None {
            all[1 - k] = inside(symmetry.place(all[k], middle), edge);
        }
        self.look_soon();
    }
    pub(super) fn drop_the_mark(&mut self) {
        if let Some((_, was)) = self.marks.pull.take() {
            (self.project.own, self.project.sounds, self.project.bounds) = was;
            self.look_at_the_draft();
        }
    }
    fn end_the_mark(&mut self) {
        if let Some((which, was)) = self.marks.pull.take() {
            if matches!(which, Which::Sound(_) | Which::View(_)) {
                return self.touched();
            }
            let Some(was) = was.0 else { return };
            if self.project.sided(was, if matches!(which, Which::Core(_)) { "Разметка: ядро" } else { "Разметка: старт" }) {
                self.touched();
            }
            self.look_at_the_draft();
        }
    }
    pub(super) fn mark_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, down, alt, latest) = ui.input(|input| (input.pointer.primary_pressed(), input.pointer.secondary_pressed(), input.pointer.primary_down(), input.modifiers.alt, input.pointer.latest_pos()));
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        self.under.ground = (if self.marks.is_down() { latest } else { hover }).and_then(|at| self.meets(&eye, at));
        if self.going != Going::Edited || !self.land.is_known() {
            return self.drop_the_mark();
        }
        if right && hover.is_some() {
            if self.marks.is_down() { self.drop_the_mark() } else if self.marks.noise.take().is_none() { self.let_go() }
            return;
        }
        let near = |screen: Pos2| {
            let far = |mark: &Mark| {
                let [x, y] = mark.at.real().map(|k| k as f32);
                eye.at([x, y, self.draft([x, y])?]).map(|at| at.distance(screen))
            };
            self.all_marks().into_iter().filter_map(|mark| Some((far(&mark)?, mark.which))).filter(|one| one.0 < 22.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|one| one.1)
        };
        let found = hover.and_then(near);
        if let (true, Some(which)) = (pressed, found) {
            self.marks.pull = Some((which, self.marked()));
        }
        if let (true, None, Some(k), Some(at)) = (pressed && hover.is_some(), found, self.marks.noise, self.under.at()) {
            if self.project.sounds.len() < MOST_SOUNDS {
                self.project.sounds.push(Sound { name: NOISES[k].0.to_owned(), at, every: Fixed::of(NOISES[k].2.into()) });
                self.touched();
            }
            self.marks.noise = None;
        }
        if let (Some(which), Some(at)) = (self.marks.pull.as_ref().map(|pull| pull.0), self.under.at()) {
            self.put_mark(which, self.caught(at, alt, &[]).0);
            ui.ctx().request_repaint();
        }
        if !down {
            self.end_the_mark();
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(if found.is_some() || self.marks.is_down() { egui::CursorIcon::Move } else { egui::CursorIcon::Default });
        }
    }
    /// `engine editor mark core|start 0|1 X Y`
    pub(super) fn mark_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let [what, side, x, y] = words[..] else { return Err("core|start 0|1 X Y".into()) };
        let side = usize::from(side == "1");
        let which = if what == "core" { Which::Core(side) } else { Which::Start(side) };
        self.project.own.as_ref().ok_or("not a map of one's own")?;
        let was = self.marked();
        let at = At::of(x.parse().map_err(|_| "x")?, y.parse().map_err(|_| "y")?);
        self.marks.pull = Some((which, was));
        self.put_mark(which, at);
        self.end_the_mark();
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
