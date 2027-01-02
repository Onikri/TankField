//! What is out of the way while one works on something else: hidden, or not to be caught by the pointer. Only here, never in the map: a trial shows all.
use super::Editor;
use crate::egui;
use crate::engine_view::Engine;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{Id, Thing, What, Wish};
use hots_play::play::live::Command;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Layer {
    Units,
    Decor,
    /// What grows in the areas.
    Grown,
    Camps,
    Lines,
    Areas,
}
impl Layer {
    const ALL: [(Self, &'static str, &'static str, &'static str); 6] = [
        (Self::Units, icons::CASTLE_TURRET, "Постройки и бойцы", "units"),
        (Self::Decor, icons::CUBE, "Украшения", "decor"),
        (Self::Grown, icons::TREE_EVERGREEN, "Что растёт в областях", "grown"),
        (Self::Camps, icons::TENT, "Лагеря", "camps"),
        (Self::Lines, icons::PATH, "Дороги и реки", "lines"),
        (Self::Areas, icons::POLYGON, "Края областей", "areas"),
    ];
    /// The engine shows units as they are; a road is paint.
    fn hides(self) -> bool {
        matches!(self, Self::Decor | Self::Grown | Self::Camps)
    }
    fn locks(self) -> bool {
        self != Self::Grown
    }
}
#[derive(Default)]
pub(super) struct Layers {
    hidden: [bool; 6],
    locked: [bool; 6],
    /// To be told to the engine.
    news: Vec<(Layer, bool)>,
}
impl Layers {
    pub fn is_hidden(&self, layer: Layer) -> bool {
        self.hidden[layer as usize]
    }
    /// Nothing of it is caught by the pointer.
    pub fn is_away(&self, layer: Layer) -> bool {
        self.locked[layer as usize] || self.is_hidden(layer)
    }
    fn hide(&mut self, layer: Layer, is: bool) {
        if layer.hides() && self.is_hidden(layer) != is {
            self.hidden[layer as usize] = is;
            self.news.push((layer, is));
        }
    }
    pub fn any(&self) -> bool {
        self.hidden.iter().chain(&self.locked).any(|is| *is)
    }
}
impl Editor {
    pub(super) fn layer_of(&self, id: Id, thing: &Thing) -> Layer {
        match thing.what {
            What::Camp(_) => Layer::Camps,
            _ if self.project.get(id).is_none() || self.project.grows_in(id).is_some() => Layer::Grown,
            What::Decor(_) => Layer::Decor,
            _ => Layer::Units,
        }
    }
    pub(super) fn is_out_of_reach(&self, id: Id, thing: &Thing) -> bool {
        self.layers.is_away(self.layer_of(id, thing))
    }
    /// All is there again: a trial begins. True: something was hidden.
    pub(super) fn show_all_layers(&mut self) -> bool {
        Layer::ALL.iter().for_each(|one| self.layers.hide(one.0, false));
        !self.layers.news.is_empty()
    }
    pub(super) fn tell_of_the_layers(&mut self, engine: &mut Engine) {
        for (layer, is_hidden) in std::mem::take(&mut self.layers.news) {
            let of_it: Vec<(Id, Thing)> = self.project.all_things().filter(|(id, thing)| !thing.is_unit() && self.layer_of(*id, thing) == layer).map(|(id, thing)| (id, thing.clone())).collect();
            for (id, thing) in of_it {
                if is_hidden {
                    std::iter::once(id.0).chain(super::sync::figures(id)).for_each(|id| engine.send(Command::Undecor(id)));
                } else {
                    self.wishes.push_back(Wish::Make(id, thing));
                }
            }
            if is_hidden {
                let mut chosen = std::mem::take(&mut self.chosen);
                chosen.retain(|id| self.project.get(*id).is_some_and(|thing| !self.layers.is_away(self.layer_of(*id, thing))));
                self.chosen = chosen;
            }
        }
    }
    pub(super) fn layers_menu(&mut self, ui: &mut egui::Ui) {
        let any = self.layers.any();
        let p = kit::pal(ui);
        ui.menu_button(egui::RichText::new(icons::STACK).size(16.0).color(if any { p.accent } else { p.text }), |ui| {
            ui.set_width(290.0);
            kit::menu_heading(ui, "Слои: показать, запереть");
            for (layer, icon, name, _) in Layer::ALL {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(icon).size(15.0).color(p.text_secondary));
                    ui.label(name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let locked = self.layers.locked[layer as usize];
                        if layer.locks() && kit::icon_button(ui, if locked { icons::LOCK } else { icons::LOCK_OPEN }, locked, true, if locked { "Заперт: мышь его не берёт" } else { "Запереть, чтобы не задеть" }, None).clicked() {
                            self.layers.locked[layer as usize] = !locked;
                        }
                        let hidden = self.layers.is_hidden(layer);
                        if layer.hides() && kit::icon_button(ui, if hidden { icons::EYE_SLASH } else { icons::EYE }, hidden, true, if hidden { "Показать" } else { "Спрятать" }, None).clicked() {
                            self.layers.hide(layer, !hidden);
                        }
                    });
                });
            }
            if any && kit::button(ui, None, "Показать и отпереть всё", false).clicked() {
                self.layers.locked = [false; 6];
                self.show_all_layers();
            }
            ui.label(egui::RichText::new("Это только для правки: в пробе видно всё").size(12.0).color(p.text_tertiary));
        }).response.on_hover_text("Слои: спрятать или запереть");
    }
    /// `engine editor layer decor hide|show|lock|unlock`
    pub(super) fn layer_told(&mut self, rest: &str) -> Result<(), String> {
        let (name, what) = rest.split_once(' ').ok_or("layer NAME hide|show|lock|unlock")?;
        let layer = Layer::ALL.iter().find(|one| one.3 == name).ok_or("no such layer")?.0;
        match what {
            "hide" | "show" => self.layers.hide(layer, what == "hide"),
            "lock" | "unlock" => self.layers.locked[layer as usize] = what == "lock",
            _ => return Err("hide|show|lock|unlock".into()),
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
