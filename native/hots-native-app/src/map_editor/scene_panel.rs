//! What a map has beside its ground and its things (scene.rs of the model): music, sounds of places, how far the camera goes, who walks in the
//! waves, words of its own for the game's script.
use super::fresh_panel::heading;
use super::inspector::number_field;
use super::{Editor, Going};
use crate::egui::{self, RichText};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_formats::scene_script::{seems_whole, ENTRY};
use hots_map_project::scene::{Group, Music, Waves, LEAST_VIEW, MOST_GROUPS, MOST_OF_A_GROUP, MOST_SOUNDS, NOISES, TROOPS, TUNES};
use hots_map_project::{Fixed, Project};
use hots_play::play::live::{Command, Word};

#[derive(Default)]
pub(super) struct Words {
    is_open: bool,
    /// The one that is written now; it goes into the map when it is taken.
    draft: Option<String>,
    /// The engine did not take a script with these words in it: the map is built without them until they are others.
    bad: Option<String>,
    asked: bool,
}
const SAMPLE: &str = "// Сценарий карты на языке игры (Galaxy). TankField_Own вызывается, когда начинается проба.\nvoid TankField_Own () {\n    Wait(3.0, c_timeGame);\n    UIDisplayMessage(PlayerGroupAll(), c_messageAreaSubtitle, StringToText(\"Привет!\"));\n}\n";

/// All of it but the words, as the engine is told of it when the map is played.
pub(super) fn told(project: &Project) -> Vec<Command> {
    let asks = |what: &str, with: Vec<Word>| Command::Asks { what: what.into(), with };
    let part = |x: f64| Word::Part(x as f32);
    let mut all = Vec::new();
    if project.music.iter().all(|name| !name.is_empty()) {
        all.push(asks("TankField_Music", project.music.iter().cloned().map(Word::Name).collect()));
    }
    for sound in project.sounds.iter().take(MOST_SOUNDS) {
        let [x, y] = sound.at.real();
        all.push(asks("TankField_Sound", vec![Word::Name(sound.name.clone()), part(x), part(y), part(sound.every.real())]));
    }
    if let Some(sides) = project.view_bounds() {
        all.push(asks("TankField_View", sides.map(part).to_vec()));
    }
    if let (Some(waves), true) = (&project.waves, project.own.is_some()) {
        all.push(asks("TankField_WaveEvery", vec![part(waves.every.real())]));
        all.extend(waves.told().into_iter().map(|one| {
            let [team, count, place, kind, many] = [one.team, one.count, one.place, one.kind, one.many].map(Word::Whole);
            asks("TankField_WaveGroup", vec![team, count, place, kind, Word::Name(one.unit), many])
        }));
    }
    if !project.script.trim().is_empty() {
        all.push(asks("TankField_OwnBegins", Vec::new()));
    }
    all
}
impl Editor {
    /// The map as it is built and played: without words the engine does not take.
    pub(super) fn as_played(&self) -> Project {
        let mut project = self.project.clone();
        if self.words.bad.as_ref() == Some(&project.script) {
            project.script.clear();
        }
        project
    }
    /// Once after the map has opened: is its script whole.
    pub(super) fn ask_for_the_script(&mut self, engine: &mut Engine) {
        if self.going == Going::Opens {
            self.words.asked = false;
        } else if !std::mem::replace(&mut self.words.asked, true) && !self.as_played().script.trim().is_empty() {
            engine.send(Command::Asks { what: "TankField_OwnBegan".into(), with: Vec::new() });
        }
    }
    pub(super) fn refused(&mut self, text: &str) {
        if text.contains("TankField_OwnBegan") && self.words.bad.as_ref() != Some(&self.project.script) {
            self.words.bad = Some(self.project.script.clone());
            self.words.is_open = true;
            self.build_wanted = true;
            self.say("Игра не приняла свой сценарий карты: собираю карту без него");
        }
    }
    pub(super) fn scene_fields(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.project.own.is_some() {
            self.wave_fields(ui, p);
        }
        heading(ui, p, "Музыка");
        let now = TUNES.iter().position(|tune| tune.names.iter().zip(&self.project.music).all(|(a, b)| a == b));
        let mut chosen = now;
        egui::ComboBox::from_id_salt("map music").width(ui.available_width() - 8.0).selected_text(now.map_or("Как у земли", |k| TUNES[k].label)).show_ui(ui, |ui| {
            ui.selectable_value(&mut chosen, None, "Как у земли");
            for (k, tune) in TUNES.iter().enumerate() {
                ui.selectable_value(&mut chosen, Some(k), tune.label);
            }
        });
        if chosen != now {
            self.project.music = chosen.map_or_else(Music::default, |k| TUNES[k].names.map(str::to_owned));
            self.touched();
        }

        heading(ui, p, &format!("Звуки мест · {} / {MOST_SOUNDS}", self.project.sounds.len()));
        let (mut sounds, mut gone) = (self.project.sounds.clone(), None);
        for (k, sound) in sounds.iter_mut().enumerate() {
            ui.push_id(("sound", k), |ui| {
                ui.horizontal(|ui| {
                    let known = NOISES.iter().find(|one| one.0 == sound.name);
                    let wide = (ui.available_width() - if sound.every.0 > 0 { 120.0 } else { 44.0 }).max(60.0);
                    super::rules_panel::left(ui, wide, egui::Label::new(RichText::new(format!("{}  {}", icons::SPEAKER_HIGH, known.map_or(sound.name.as_str(), |one| one.1))).size(13.0).color(p.text)).truncate());
                    if sound.every.0 > 0 {
                        if let Some(new) = number_field(ui, "every", sound.every.real(), 0.5..=600.0, 0.5, "") {
                            sound.every = Fixed::of(new);
                        }
                    }
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать звук", None).clicked() {
                        gone = Some(k);
                    }
                });
            });
        }
        if let Some(k) = gone {
            sounds.remove(k);
        }
        if sounds != self.project.sounds {
            self.project.sounds = sounds;
            self.touched();
        }
        if self.project.sounds.len() < MOST_SOUNDS {
            let mut noise = self.marks.noise;
            egui::ComboBox::from_id_salt("map noise").width(ui.available_width() - 8.0).selected_text(noise.map_or("Добавить звук…", |k| NOISES[k].1)).show_ui(ui, |ui| {
                for (k, one) in NOISES.iter().enumerate() {
                    ui.selectable_value(&mut noise, Some(k), one.1);
                }
            });
            self.marks.noise = noise;
            if noise.is_some() {
                ui.label(RichText::new("Щёлкните место на карте. Потом отметку можно перетащить").size(12.5).color(p.gold));
            }
        }

        heading(ui, p, "Границы камеры");
        let mut has = self.project.bounds.is_some();
        if kit::switch_row(ui, icons::FRAME_CORNERS, "Камера не выходит за рамку", &mut has) {
            self.project.bounds = has.then(|| {
                let [left, bottom, right, top] = self.project.own.as_ref().map_or_else(|| {
                    let [x, y] = self.project.middle.real();
                    [x - 40.0, y - 30.0, x + 40.0, y + 30.0]
                }, |own| own.square().map(f64::from));
                [hots_map_project::At::of(left + 6.0, bottom + 6.0), hots_map_project::At::of(right - 6.0, top - 6.0)]
            });
            self.touched();
        }
        if self.project.bounds.is_some() {
            let is_good = self.project.view_bounds().is_some();
            let text = if is_good { "Перетащите углы рамки на карте".to_owned() } else { format!("Рамка мала: нужно не меньше {LEAST_VIEW:.0} клеток. Сейчас камера ходит везде") };
            ui.label(RichText::new(text).size(12.0).color(if is_good { p.text_secondary } else { p.warning }));
        }

        heading(ui, p, "Свой сценарий");
        let text = if self.words.bad.as_ref() == Some(&self.project.script) && !self.project.script.is_empty() { ("Игра его не приняла", p.danger) } else if self.project.script.trim().is_empty() { ("Для тех, кто знает язык Galaxy", p.text_secondary) } else { ("Работает в пробе", p.success) };
        ui.label(RichText::new(text.0).size(12.5).color(text.1));
        if kit::button(ui, Some(icons::CODE), "Открыть сценарий…", false).on_hover_text("Текст на языке сценариев игры").clicked() {
            self.words.is_open = true;
        }
    }
    fn wave_fields(&mut self, ui: &mut egui::Ui, p: &Palette) {
        heading(ui, p, "Состав волн");
        let mut own = self.project.waves.is_some();
        if kit::switch_row(ui, icons::USERS_THREE, "Свои войска на линиях", &mut own) {
            self.project.waves = own.then(Waves::default);
            self.touched();
        }
        let Some(mut waves) = self.project.waves.clone() else { return };
        ui.horizontal(|ui| {
            super::rules_panel::left(ui, 146.0, egui::Label::new(RichText::new("Каждые, с").size(13.0).color(p.text_secondary)));
            if let Some(new) = number_field(ui, "waves every", waves.every.real(), 5.0..=300.0, 1.0, "") {
                waves.every = Fixed::of(new);
            }
        });
        let mut apart = waves.red.is_some();
        if kit::switch_row(ui, icons::ARROWS_LEFT_RIGHT, "У красных другие", &mut apart) {
            waves.red = apart.then(|| waves.blue.clone());
        }
        if apart {
            ui.label(kit::semibold("Синие", 13.0).color(p.team_blue));
        }
        groups(ui, p, "blue", &mut waves.blue);
        if let Some(red) = &mut waves.red {
            ui.label(kit::semibold("Красные", 13.0).color(p.team_red));
            groups(ui, p, "red", red);
        }
        ui.label(RichText::new("Идут в этом порядке, первые впереди. Катапульта, как в игре, выходит, когда у врага на линии пал форт").size(12.0).color(p.text_tertiary));
        if self.project.waves.as_ref() != Some(&waves) {
            self.project.waves = Some(waves);
            self.touched();
        }
    }
    pub(super) fn script_window(&mut self, context: &egui::Context, p: &Palette) {
        let mut is_open = self.words.is_open;
        if !is_open {
            return;
        }
        kit::window(icons::CODE, "Свой сценарий карты", "map script window").open(&mut is_open).default_size([620.0, 460.0]).show(context, |ui| {
            let mut draft = self.words.draft.take().unwrap_or_else(|| self.project.script.clone());
            ui.label(RichText::new(format!("Язык сценариев игры, Galaxy. Начинается с «void {ENTRY} ()». Новый текст действует после «Собрать».")).color(p.text_secondary));
            egui::ScrollArea::vertical().max_height((ui.available_height() - 90.0).max(120.0)).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut draft).code_editor().desired_rows(18).desired_width(f32::INFINITY));
            });
            let says = if draft.trim().is_empty() { Ok(()) } else { seems_whole(&draft) };
            let is_new = draft != self.project.script;
            match &says {
                Err(why) => ui.label(RichText::new(why).color(p.danger)),
                Ok(()) if !is_new && self.words.bad.as_ref() == Some(&draft) => ui.label(RichText::new("Игра не приняла этот текст: в нём неизвестное имя или неверный тип. Карта собрана без него").color(p.danger)),
                Ok(()) => ui.label(RichText::new(if is_new { "Скобки и кавычки на месте" } else { "Записан в карту" }).color(p.text_secondary)),
            };
            ui.horizontal(|ui| {
                if kit::button(ui, Some(icons::CHECK), "Записать в карту", true).clicked() && is_new {
                    match &says {
                        Ok(()) => {
                            self.project.script = draft.clone();
                            self.words.bad = None;
                            self.look_at_the_draft();
                            self.touched();
                        }
                        Err(why) => self.say(why.clone()),
                    }
                }
                if draft.trim().is_empty() && kit::button(ui, None, "Образец", false).clicked() {
                    draft = SAMPLE.to_owned();
                }
                if is_new && kit::button(ui, None, "Вернуть, как было", false).clicked() {
                    draft = self.project.script.clone();
                }
            });
            self.words.draft = (draft != self.project.script).then_some(draft);
        });
        self.words.is_open = is_open;
    }
    /// `engine editor scene JSON`: what of it is there, as the map's file has it; `scene words` opens the window.
    pub(super) fn scene_told(&mut self, rest: &str) -> Result<(), String> {
        if rest == "words" {
            self.words.is_open ^= true;
            return Ok(());
        }
        let all: serde_json::Value = serde_json::from_str(rest).map_err(|why| why.to_string())?;
        fn take<T: serde::de::DeserializeOwned>(all: &serde_json::Value, name: &str, to: &mut T) -> Result<(), String> {
            if let Some(value) = all.get(name) {
                *to = serde_json::from_value(value.clone()).map_err(|why| format!("{name}: {why}"))?;
            }
            Ok(())
        }
        take(&all, "music", &mut self.project.music)?;
        take(&all, "sounds", &mut self.project.sounds)?;
        take(&all, "bounds", &mut self.project.bounds)?;
        take(&all, "waves", &mut self.project.waves)?;
        take(&all, "script", &mut self.project.script)?;
        self.look_at_the_draft();
        self.touched();
        Ok(())
    }
}
fn groups(ui: &mut egui::Ui, p: &Palette, salt: &str, groups: &mut Vec<Group>) {
    let (mut gone, mut up) = (None, None);
    for (k, group) in groups.iter_mut().enumerate() {
        ui.push_id((salt, k), |ui| {
            ui.horizontal(|ui| {
                let label = TROOPS.iter().find(|one| one.0 == group.unit).map_or(group.unit.as_str(), |one| one.1).to_owned();
                egui::ComboBox::from_id_salt("troop").width((ui.available_width() - 142.0).max(80.0)).truncate().selected_text(label).show_ui(ui, |ui| {
                    for (unit, name, _) in TROOPS {
                        ui.selectable_value(&mut group.unit, unit.to_owned(), name);
                    }
                });
                if let Some(new) = number_field(ui, "many", group.many.into(), 1.0..=f64::from(MOST_OF_A_GROUP), 1.0, "") {
                    group.many = new.round() as u8;
                }
                if kit::icon_button(ui, icons::ARROW_UP, false, k > 0, "Вперёд", None).clicked() && k > 0 {
                    up = Some(k);
                }
                if kit::icon_button(ui, icons::TRASH, false, true, "Убрать", None).clicked() {
                    gone = Some(k);
                }
            });
        });
    }
    if let Some(k) = up {
        groups.swap(k - 1, k);
    }
    if let Some(k) = gone {
        groups.remove(k);
    }
    if groups.is_empty() {
        ui.label(RichText::new("Никто не выйдет").size(12.5).color(p.warning));
    }
    if groups.len() < MOST_GROUPS && kit::button(ui, Some(icons::PLUS), "Ещё отряд", false).clicked() {
        groups.push(Group { unit: TROOPS[0].0.to_owned(), many: 3 });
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
