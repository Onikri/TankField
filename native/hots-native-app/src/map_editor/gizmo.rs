//! What is chosen has handles on the ground: arrows along the map's sides, a ring to turn it by, a corner to make decorations larger. And the menu
//! of the right button.
use super::land::Eye;
use super::tools::Tool;
use super::vary::Varied;
use super::{Editor, Going};
use crate::egui::{self, Color32, Pos2, Vec2};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{same, Angle, AreaSort, At, CampKind, Fixed, Guard, Id, What};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Part {
    /// Only along the map's side: 0 across, 1 up.
    Along(usize),
    Turn,
    Size,
    /// One of the guards of the chosen camp: his place, and which way he looks (crew.rs).
    Guard(usize),
    Look(usize),
}
pub(super) struct Gizmo {
    pub middle: At,
    /// Of the ring, in cells.
    pub reach: f64,
    pub has_size: bool,
    /// Of the one camp that is chosen, as they stand on the map.
    pub guards: Vec<Guard>,
}
impl Gizmo {
    pub fn place(&self, part: Part) -> At {
        let r = self.reach;
        if let Part::Guard(k) | Part::Look(k) = part {
            return self.guards.get(k).map_or(self.middle, |guard| super::crew::handles(guard, self.middle)[usize::from(matches!(part, Part::Look(_)))]);
        }
        self.middle.plus(match part {
            Part::Along(0) => At::of(r * 0.72, 0.0),
            Part::Along(_) => At::of(0.0, r * 0.72),
            Part::Turn => At::of(-r * 0.707, r * 0.707),
            _ => At::of(r * 0.707, -r * 0.707),
        })
    }
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        [Part::Along(0), Part::Along(1), Part::Turn].into_iter().chain(self.has_size.then_some(Part::Size)).chain((0..self.guards.len()).flat_map(|k| [Part::Guard(k), Part::Look(k)]))
    }
}
/// The menu of the right button: where it is on the screen and on the map.
#[derive(Clone, Copy)]
pub(super) struct Menu {
    pub screen: Pos2,
    pub at: At,
    /// Opened just now: the press that opened it does not close it.
    pub is_new: bool,
}
/// So near, in points of the screen, a handle is taken.
const NEAR: f32 = 13.0;

impl Editor {
    /// None: nothing is chosen, or something else is going on.
    pub(super) fn gizmo(&self) -> Option<Gizmo> {
        let is_free = self.going == Going::Edited && matches!(self.tool, Tool::Choose | Tool::Move | Tool::Turn) && self.drag.is_none() && self.press.is_none();
        let middle = self.middle().filter(|_| is_free)?;
        let far = |id: &Id| {
            let thing = self.project.get(*id)?;
            let [x, y] = thing.at.minus(middle).real();
            Some(x.hypot(y))
        };
        let reach = self.chosen.iter().filter_map(far).fold(0.0, f64::max);
        let has_size = self.chosen.iter().filter_map(|id| self.project.get(*id)).any(|thing| thing.is_decor());
        let guards = self.guarded().map_or(Vec::new(), |one| one.1);
        // the camp's own handles stand outside of its guards
        let far = guards.iter().map(|guard| { let [x, y] = guard.at.minus(middle).real(); x.hypot(y) + 2.6 }).fold(0.0, f64::max);
        Some(Gizmo { middle, reach: (reach + 1.8).max(3.0).max(far), has_size, guards })
    }
    pub(super) fn part_at(&self, eye: &Eye, screen: Pos2) -> Option<Part> {
        let gizmo = self.gizmo()?;
        let far = |part: Part| {
            let [x, y] = gizmo.place(part).real().map(|k| k as f32);
            Some(eye.at([x, y, self.draft([x, y])?])?.distance(screen))
        };
        gizmo.parts().filter_map(|part| Some((far(part)?, part))).filter(|one| one.0 < NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map(|one| one.1)
    }
    /// The chosen ones so many times as large, about a place: decorations grow, the rest only stands farther apart.
    pub(super) fn sized(&self, about: At, by: f64) -> Vec<hots_map_project::Thing> {
        let one = |id: &Id| {
            let mut thing = self.project.get(*id)?.clone();
            size(&mut thing, about, by);
            Some(thing)
        };
        self.chosen.iter().filter_map(one).collect()
    }
    pub(super) fn size(&mut self, about: At, by: f64) {
        if (by - 1.0).abs() > 0.005 {
            self.change("Размер", |thing| size(thing, about, by));
        }
    }

    // ---- the menu

    /// The right button over the map: what is under it is chosen, and the menu is opened.
    pub(super) fn open_menu(&mut self, screen: Pos2, at: At, units: &[u32]) {
        match self.thing_at(at, units) {
            Some(id) if !self.chosen.contains(&id) => self.chosen = vec![id],
            None => self.chosen.clear(),
            _ => {}
        }
        self.menu = Some(Menu { screen, at, is_new: true });
    }
    pub(super) fn show_menu(&mut self, ui: &egui::Ui) {
        let Some(menu) = self.menu else { return };
        let p = kit::pal(ui);
        let mut is_done = self.going != Going::Edited;
        let shown = egui::Area::new(egui::Id::new("map editor menu")).order(egui::Order::Foreground).fixed_pos(menu.screen).constrain_to(ui.ctx().screen_rect().shrink(8.0)).show(ui.ctx(), |ui| {
            kit::acrylic_frame(&p).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_width(264.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                is_done |= if self.chosen.is_empty() { self.menu_of_the_ground(ui, menu.at) } else { self.menu_of_the_chosen(ui) };
            });
        });
        let is_elsewhere = ui.input(|input| input.pointer.any_pressed() && input.pointer.latest_pos().is_some_and(|at| !shown.response.rect.contains(at)));
        if is_done || is_elsewhere && !menu.is_new || ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.menu = None;
        } else if let Some(menu) = &mut self.menu {
            menu.is_new = false;
        }
    }
    fn menu_of_the_chosen(&mut self, ui: &mut egui::Ui) -> bool {
        let things: Vec<_> = self.chosen.iter().filter_map(|id| self.project.get(*id)).collect();
        let (has_decor, first) = (things.iter().any(|thing| thing.is_decor()), things.first().map(|thing| (thing.what.name().to_owned(), matches!(thing.what, What::Decor(_)))));
        let Some((name, _)) = first else { return true };
        let label = self.label_of(&name);
        let title = if self.chosen.len() == 1 { label.clone() } else { format!("Выбрано: {}", self.chosen.len()) };
        kit::menu_heading(ui, &title);
        let mut is_done = true;
        if kit::menu_item(ui, icons::COPY, "Копия рядом", Some("Ctrl+D"), true).clicked() {
            self.again_beside();
        } else if self.chosen.len() == 1 && kit::menu_item(ui, icons::STAMP, "Ставить такие же", Some("I"), true).clicked() {
            self.take_like(self.chosen[0]);
        } else if self.chosen.len() == 1 && kit::menu_item(ui, icons::SELECTION_ALL, "Выбрать все такие же", None, true).clicked() {
            if let Some(book) = self.book.clone() {
                self.chosen = same(&self.project, &book.kinds, self.chosen[0]);
            }
        } else if kit::menu_item(ui, icons::ARROW_CLOCKWISE, "Повернуть на 90° вправо", None, true).clicked() {
            self.turn(Angle::of(-90.0));
        } else if kit::menu_item(ui, icons::ARROW_COUNTER_CLOCKWISE, "Повернуть на 90° влево", None, true).clicked() {
            self.turn(Angle::of(90.0));
        } else if has_decor && kit::menu_item(ui, icons::SHUFFLE, "Другая модель", None, true).clicked() {
            self.vary_the_chosen(Varied { look: true, turn: false, size: false, ..self.varied });
            is_done = false;
        } else if has_decor && kit::menu_item(ui, icons::DICE_FIVE, "Случайные вид, поворот, размер", None, true).clicked() {
            self.vary_the_chosen(Varied { look: true, turn: true, size: true, ..self.varied });
            is_done = false;
        } else if kit::menu_item(ui, icons::PACKAGE, "В заготовки", None, true).clicked() {
            self.keep_prefab(&label);
        } else if kit::menu_item(ui, icons::TRASH, "Убрать", Some("Del"), true).clicked() {
            self.remove();
        } else {
            is_done = false;
        }
        is_done
    }
    fn menu_of_the_ground(&mut self, ui: &mut egui::Ui, at: At) -> bool {
        let mut is_done = false;
        if let Some((id, label)) = self.area_there(at) {
            kit::menu_heading(ui, label);
            if kit::menu_item(ui, icons::PENCIL_SIMPLE, "Править область", None, true).clicked() {
                self.edit_area(id);
                return true;
            }
            if kit::menu_item(ui, icons::SHUFFLE, "Другой вид", None, true).clicked() {
                self.edit_area(id);
                self.another_look();
                return true;
            }
        }
        if !self.hand.is_empty() && self.picked.is_none() && kit::menu_item(ui, icons::CLIPBOARD, "Вставить сюда", Some("Ctrl+V"), true).clicked() {
            let place = self.project.grid.place(at);
            self.put(place, true);
            return true;
        }
        kit::menu_heading(ui, "Вырастить здесь");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for (sort, _, label, about) in AreaSort::ALL {
                if ui.small_button(label).on_hover_text(about).clicked() {
                    self.area_here(sort, at);
                    is_done = true;
                }
            }
        });
        kit::menu_heading(ui, "Лагерь здесь");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for kind in CampKind::ALL {
                if ui.small_button(kind.label()).clicked() {
                    self.pick_camp(kind);
                    let place = self.project.grid.place(at);
                    self.put(place, false);
                    is_done = true;
                }
            }
        });
        is_done
    }
    pub(super) fn label_of(&self, name: &str) -> String {
        let library = self.browser.library.as_ref().and_then(|library| library.entry(name)).map(|entry| entry.label.clone());
        self.book.as_ref().filter(|book| book.is_named(name)).map(|book| book.label(name).to_owned()).or(library).unwrap_or_else(|| name.to_owned())
    }
}
fn size(thing: &mut hots_map_project::Thing, about: At, by: f64) {
    let [x, y] = thing.at.minus(about).real();
    thing.at = about.plus(At::of(x * by, y * by));
    if let What::Decor(decor) = &mut thing.what {
        decor.scale = Fixed::of((decor.scale.real() * by).clamp(0.1, 10.0));
    }
}
pub(super) const COLORS: [Color32; 4] = [Color32::from_rgb(255, 107, 107), Color32::from_rgb(112, 224, 130), Color32::from_rgb(120, 214, 255), Color32::from_rgb(255, 214, 102)];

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
