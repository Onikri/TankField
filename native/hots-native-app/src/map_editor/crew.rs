//! Who stands at a camp and which way, and what points and machines are: by the mouse and in the properties.
use super::inspector::number_field;
use super::rules_panel::left;
use super::Editor;
use crate::egui::{self, RichText};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::role::{Machine, Role};
use hots_map_project::{Angle, At, Camp, CampKind, Fixed, Guard, What, MOST_GUARDS};

/// So far before a guard, in cells, is what he is turned by.
const AHEAD: f64 = 1.5;
/// A guard who stands in the very middle is taken beside it: the middle moves the camp.
const BESIDE: f64 = 0.7;

/// The handles of one guard: what he is moved by, and what he is turned by.
pub(super) fn handles(guard: &Guard, middle: At) -> [At; 2] {
    let way = |far: f64| {
        let (sin, cos) = guard.facing.degrees().to_radians().sin_cos();
        guard.at.plus(At::of(cos * far, sin * far))
    };
    let [x, y] = guard.at.minus(middle).real();
    [if x.hypot(y) < BESIDE { way(-BESIDE) } else { guard.at }, way(AHEAD)]
}
/// All who can guard a camp, and all who can go along a lane, each once.
fn everyone(of: fn(CampKind) -> &'static [&'static str]) -> Vec<&'static str> {
    let mut all = Vec::new();
    for unit in CampKind::ALL.into_iter().flat_map(of) {
        if !all.contains(unit) {
            all.push(*unit);
        }
    }
    all
}
/// Where one more would stand: about the camp, apart from the others.
fn free_post(guards: &[Guard]) -> At {
    let far = |at: At| guards.iter().map(|guard| { let [x, y] = guard.at.minus(at).real(); x.hypot(y) }).fold(f64::MAX, f64::min);
    let places = (0..3).flat_map(|ring| (0..8).map(move |k| {
        let (sin, cos) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
        let reach = 1.5 + f64::from(ring) * 1.5;
        At::of(cos * reach, sin * reach)
    }));
    places.into_iter().find(|at| far(*at) >= 1.4).unwrap_or_default()
}

impl Editor {
    /// The one camp that is chosen: where it stands and its guards there.
    pub(super) fn guarded(&self) -> Option<(At, Vec<Guard>)> {
        let [id] = self.chosen[..] else { return None };
        let thing = self.project.get(id)?;
        let What::Camp(camp) = &thing.what else { return None };
        Some((thing.at, camp.posts(thing.at, thing.facing)))
    }
    pub(super) fn guard_changed(&mut self, name: &str, k: usize, how: impl Fn(&mut Guard)) {
        self.change(name, |thing| set_guard(thing, k, &how));
    }
    fn camp_changed(&mut self, name: &str, how: impl Fn(&mut Camp)) {
        self.change(name, |thing| if let What::Camp(camp) = &mut thing.what { how(camp) });
    }

    pub(super) fn crew_fields(&mut self, ui: &mut egui::Ui, p: &Palette, camp: &Camp) {
        let guards = camp.guards();
        ui.add_space(4.0);
        ui.label(kit::semibold(format!("Стражи · {} / {MOST_GUARDS}", guards.len()), 14.0).color(p.text));
        ui.label(RichText::new("Место: потянуть за кружок. Взгляд: за стрелку").size(12.0).color(p.text_secondary));
        let units = everyone(CampKind::guards);
        for (k, guard) in guards.iter().enumerate() {
            ui.push_id(("guard", k), |ui| {
                ui.horizontal(|ui| {
                    let mut unit = guard.unit.clone();
                    egui::ComboBox::from_id_salt("unit").width(ui.available_width() - 112.0).truncate().selected_text(self.label_of(&unit)).show_ui(ui, |ui| {
                        for one in &units {
                            ui.selectable_value(&mut unit, (*one).to_owned(), self.label_of(one));
                        }
                    });
                    if unit != guard.unit {
                        self.camp_changed("Страж", |camp| {
                            let mut all = camp.guards();
                            if let Some(guard) = all.get_mut(k) {
                                guard.unit.clone_from(&unit);
                            }
                            camp.guards = Some(all);
                        });
                    }
                    if let Some(new) = number_field(ui, "guard turn", signed(guard.facing), -180.0..=180.0, 1.0, "°") {
                        self.camp_changed("Поворот стража", |camp| {
                            let mut all = camp.guards();
                            if let Some(guard) = all.get_mut(k) {
                                guard.facing = Angle::of(new);
                            }
                            camp.guards = Some(all);
                        });
                    }
                    if guards.len() > 1 && kit::icon_button(ui, icons::TRASH, false, true, "Убрать стража", None).clicked() {
                        self.camp_changed("Убрать стража", |camp| {
                            let mut all = camp.guards();
                            all.remove(k.min(all.len() - 1));
                            camp.guards = Some(all);
                        });
                    }
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(4.0);
            if guards.len() < MOST_GUARDS && kit::button(ui, Some(icons::PLUS), "Страж", false).clicked() {
                self.camp_changed("Ещё один страж", |camp| {
                    let mut all = camp.guards();
                    all.push(Guard { unit: all.last().map_or("MercDefenderSiegeGiant".to_owned(), |guard| guard.unit.clone()), at: free_post(&all), facing: Angle::default() });
                    camp.guards = Some(all);
                });
            }
            // for a camp that faces 270°, which its guards' places are said for
            let away = |guard: &Guard, add: f64| {
                let [x, y] = guard.at.real();
                if x.hypot(y) < 0.1 { guard.facing } else { Angle::of(y.atan2(x).to_degrees() - 270.0 + add) }
            };
            for (icon, name, hint, add) in [(icons::ARROWS_OUT_CARDINAL, "Наружу", "Каждый смотрит от середины лагеря", Some(0.0)), (icons::ARROWS_IN_CARDINAL, "Внутрь", "Каждый смотрит на середину лагеря", Some(180.0)), (icons::ARROWS_DOWN_UP, "Одинаково", "Все смотрят туда же, куда лагерь", None)] {
                if kit::button(ui, Some(icon), name, false).on_hover_text(hint).clicked() {
                    self.camp_changed("Взгляд стражей", |camp| {
                        let mut all = camp.guards();
                        all.iter_mut().for_each(|guard| guard.facing = add.map_or(Angle::default(), |add| away(guard, add)));
                        camp.guards = Some(all);
                    });
                }
            }
            if camp.guards.is_some() && kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Как в игре", false).on_hover_text("Стражи этого лагеря, как их ставит сама игра").clicked() {
                self.camp_changed("Стражи как в игре", |camp| camp.guards = None);
            }
        });
        let mercs = camp.mercs();
        ui.add_space(4.0);
        ui.label(kit::semibold("Уходят с победителем", 14.0).color(p.text));
        if mercs.is_empty() {
            ui.label(RichText::new(if camp.kind.pack() == Some("overwatchdata") { "Никто: лагерь даёт турель, лечение или обзор" } else { "Никто" }).size(12.0).color(p.text_secondary));
        }
        let units = everyone(CampKind::mercs);
        for (k, now) in mercs.iter().enumerate() {
            ui.push_id(("merc", k), |ui| {
                ui.horizontal(|ui| {
                    let mut unit = now.clone();
                    egui::ComboBox::from_id_salt("unit").width(ui.available_width() - 48.0).truncate().selected_text(self.label_of(&unit)).show_ui(ui, |ui| {
                        for one in &units {
                            ui.selectable_value(&mut unit, (*one).to_owned(), self.label_of(one));
                        }
                    });
                    let gone = kit::icon_button(ui, icons::TRASH, false, true, "Убрать", None).clicked();
                    if gone || unit != *now {
                        self.camp_changed("Наёмники", |camp| {
                            let mut all = camp.mercs();
                            if gone { drop(all.remove(k.min(all.len() - 1))) } else if let Some(one) = all.get_mut(k) { one.clone_from(&unit) }
                            camp.mercs = Some(all);
                        });
                    }
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(4.0);
            if mercs.len() < MOST_GUARDS && kit::button(ui, Some(icons::PLUS), "Наёмник", false).on_hover_text("Пойдёт по линии с теми, кто взял лагерь").clicked() {
                self.camp_changed("Ещё один наёмник", |camp| {
                    let mut all = camp.mercs();
                    all.push(all.last().cloned().unwrap_or_else(|| "MercLanerSiegeGiant".to_owned()));
                    camp.mercs = Some(all);
                });
            }
            if camp.mercs.is_some() && kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Как в игре", false).clicked() {
                self.camp_changed("Наёмники как в игре", |camp| camp.mercs = None);
            }
        });
        ui.add_space(4.0);
    }

    // ---- points and machines
    pub(super) fn role_fields(&mut self, ui: &mut egui::Ui, p: &Palette, role: &Role) {
        ui.add_space(4.0);
        let set = |editor: &mut Self, name: &str, new: Role| {
            editor.change(name, |thing| if thing.role.as_ref().is_some_and(|old| std::mem::discriminant(old) == std::mem::discriminant(&new)) { thing.role = Some(new.clone()) });
        };
        let field = |ui: &mut egui::Ui, label: &str, value: Fixed, range: std::ops::RangeInclusive<f64>, step: f64, hint: &str| {
            ui.horizontal(|ui| {
                ui.set_min_height(26.0);
                left(ui, 146.0, egui::Label::new(RichText::new(label).size(13.0).color(p.text_secondary))).on_hover_text(hint);
                number_field(ui, label, value.real(), range, step, "").map(Fixed::of)
            }).inner
        };
        match role {
            Role::Point { radius, seconds } => {
                ui.label(kit::semibold("Точка захвата", 14.0).color(p.text));
                ui.label(RichText::new("Кто простоял в круге без врага, того и точка. Что это даёт, скажут правила").size(12.0).color(p.text_secondary));
                if let Some(radius) = field(ui, "Круг, кл", *radius, 1.0..=30.0, 0.5, "Он виден на земле") {
                    set(self, "Круг точки", Role::Point { radius, seconds: *seconds });
                }
                if let Some(seconds) = field(ui, "Захват, с", *seconds, 0.5..=120.0, 0.5, "Столько надо простоять") {
                    set(self, "Время захвата", Role::Point { radius: *radius, seconds });
                }
            }
            Role::Offering { again } => {
                ui.label(kit::semibold("Подношение", 14.0).color(p.text));
                ui.label(RichText::new("Герой подбирает его, подойдя, по одному, и несёт к алтарю. Погибнет, и оно останется лежать там").size(12.0).color(p.text_secondary));
                if let Some(again) = field(ui, "Новое через, с", *again, 0.5..=600.0, 1.0, "Столько после сдачи до нового на этом месте") {
                    set(self, "Новое подношение", Role::Offering { again });
                }
            }
            Role::Altar { needs, radius, who } => {
                ui.label(kit::semibold("Алтарь", 14.0).color(p.text));
                ui.label(RichText::new("Кто сдал сюда сколько нужно, того и алтарь. Что это даёт, скажет правило «Точку захватили»; действие «Отдать стороне» с «Станет ничьим» начинает заново").size(12.0).color(p.text_secondary));
                if let Some(needs) = field(ui, "Нужно подношений", *needs, 1.0..=20.0, 1.0, "Каждой стороне свои") {
                    set(self, "Сколько подношений", Role::Altar { needs: Fixed::of(needs.real().round()), radius: *radius, who: *who });
                }
                if let Some(radius) = field(ui, "Круг сдачи, кл", *radius, 1.0..=15.0, 0.5, "Подойти настолько близко") {
                    set(self, "Круг алтаря", Role::Altar { needs: *needs, radius, who: *who });
                }
                let mut new = *who;
                super::rules_panel::who_is(ui, "whose gifts it takes", &mut new, ["Принимает от всех", "Только от синих", "Только от красных"]);
                if new != *who {
                    set(self, "Чьи подношения", Role::Altar { needs: *needs, radius: *radius, who: new });
                }
            }
            Role::Dragon => {
                ui.label(kit::semibold("Синдрагоса", 14.0).color(p.text));
                ui.label(RichText::new("Спит во льду. Правило с действием «Полёт Синдрагосы» разбудит её: она пролетит по всем линиям, заморозит постройки и войска врага и вернётся").size(12.0).color(p.text_secondary));
            }
            Role::Machine(machine) => {
                ui.label(kit::semibold("Транспорт", 14.0).color(p.text));
                ui.label(RichText::new("Герой садится правой кнопкой мыши. Синяя или красная машина пускает только своих, ничья всех").size(12.0).color(p.text_secondary));
                let mut new = machine.clone();
                for (label, value, range, step, hint, to) in [
                    ("Служит, с", machine.lives, 0.0..=1800.0, 1.0, "Столько после посадки. 0: пока не сломают", (|m| &mut m.lives) as fn(&mut Machine) -> &mut Fixed),
                    ("Здоровье", machine.life, 0.0..=200_000.0, 50.0, "0: сколько дала игра", |m| &mut m.life),
                    ("Скорость", machine.speed, 0.0..=20.0, 0.1, "Клеток в секунду. 0: как в игре", |m| &mut m.speed),
                    ("Размер, ×", machine.scale, 0.1..=5.0, 0.05, "Только вид", |m| &mut m.scale),
                ] {
                    if let Some(value) = field(ui, label, value, range, step, hint) {
                        *to(&mut new) = value;
                    }
                }
                kit::switch_row(ui, icons::LOCK, "Закрыт, пока не откроет правило", &mut new.shut);
                self.look_field(ui, p, &mut new);
                if new != *machine {
                    set(self, "Транспорт", Role::Machine(new));
                }
            }
        }
    }
    /// Any model of the catalogue in the place of the machine's own.
    fn look_field(&self, ui: &mut egui::Ui, p: &Palette, machine: &mut Machine) {
        let Some(library) = self.browser.library.clone() else { return };
        let name = library.catalog.entries.iter().find(|entry| !entry.model.is_empty() && entry.model == machine.look).map_or_else(|| machine.look.clone(), |entry| entry.label.clone());
        ui.horizontal(|ui| {
            ui.set_min_height(26.0);
            left(ui, 70.0, egui::Label::new(RichText::new("Вид").size(13.0).color(p.text_secondary)));
            let text = if machine.look.is_empty() { "Свой".to_owned() } else { super::palette::caption(&name) };
            ui.menu_button(RichText::new(format!("{text}  {}", icons::CARET_DOWN)).size(13.0), |ui| {
                ui.set_width(260.0);
                let id = ui.id().with("look search");
                let mut needle = ui.data_mut(|data| data.get_temp::<String>(id)).unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut needle).hint_text("Найти модель").desired_width(f32::INFINITY));
                ui.data_mut(|data| data.insert_temp(id, needle.clone()));
                if ui.button("Свой").clicked() {
                    machine.look.clear();
                    ui.close();
                }
                let needle = hots_map_catalog::search(&needle);
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    let found = library.catalog.entries.iter().filter(|entry| !entry.model.is_empty() && !entry.unseen && !entry.helper && !entry.variants.is_empty() && (needle.trim().is_empty() || entry.search.contains(needle.trim())));
                    for entry in found.take(60) {
                        if ui.selectable_label(entry.model == machine.look, super::palette::caption(&entry.label)).clicked() {
                            machine.look.clone_from(&entry.model);
                            ui.close();
                        }
                    }
                });
            });
        });
    }

    /// `engine editor guard at K X Y | look K X Y | unit K NAME | more | mercs NAME...`: of the chosen camp.
    pub(super) fn guard_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let number = |k: usize| words.get(k).and_then(|word| word.parse::<f64>().ok()).ok_or("a number");
        match words[..] {
            ["at", ..] => {
                let (k, to) = (number(1)? as usize, At::of(number(2)?, number(3)?));
                self.guard_changed("Место стража", k, |guard| guard.at = to);
            }
            ["look", ..] => {
                let (k, to) = (number(1)? as usize, At::of(number(2)?, number(3)?));
                self.guard_changed("Взгляд стража", k, |guard| super::tools::look(guard, to));
            }
            ["unit", _, name] => {
                let k = number(1)? as usize;
                self.guard_changed("Страж", k, |guard| guard.unit = name.to_owned());
            }
            ["first", _] => {
                let first = Fixed::of(number(1)?);
                self.camp_changed("Первый раз", |camp| camp.first = first);
            }
            ["mercs", ref names @ ..] => self.camp_changed("Наёмники", |camp| camp.mercs = Some(names.iter().map(|name| (*name).to_owned()).collect())),
            _ => return Err("at K X Y, look K X Y, unit K NAME, mercs NAME...".into()),
        }
        Ok(())
    }
    pub(super) fn liken(&mut self, rest: &str) -> Result<(), String> {
        let new: serde_json::Map<String, serde_json::Value> = serde_json::from_str(rest).map_err(|why| why.to_string())?;
        let one = |thing: &hots_map_project::Thing| {
            let mut all = serde_json::to_value(thing).ok()?;
            all.as_object_mut()?.extend(new.clone());
            serde_json::from_value(all).ok()
        };
        if self.chosen_things().iter().any(|thing| one(thing).is_none()) {
            return Err("no such thing can be".into());
        }
        self.change("Свойства", |thing| if let Some(new) = one(thing) { *thing = new });
        Ok(())
    }

    // ---- the game's own sets of data
    /// The sets of one's own ground: those that something on the map needs stay.
    /// Day and night by turns: the script of a map of its own ground does it.
    pub(super) fn day_of_the_map(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.project.own.is_none() {
            return;
        }
        let was = self.project.day.clone();
        let mut on = was.is_some();
        kit::switch_row(ui, icons::MOON_STARS, "Смена дня и ночи", &mut on);
        self.project.day = on.then(|| was.clone().unwrap_or_default());
        if let Some(day) = &mut self.project.day {
            for (label, value, range, hint) in [
                ("День, с", &mut day.day, 5.0..=1800.0, "Свет карты"),
                ("Ночь, с", &mut day.long, 5.0..=1800.0, "Ночной свет"),
                ("Сумерки, с", &mut day.dusk, 0.5..=60.0, "За столько одно сменяет другое"),
            ] {
                ui.horizontal(|ui| {
                    ui.set_min_height(26.0);
                    left(ui, 146.0, egui::Label::new(RichText::new(label).size(13.0).color(p.text_secondary))).on_hover_text(hint);
                    if let Some(new) = number_field(ui, label, value.real(), range, 1.0, "") {
                        *value = Fixed::of(new);
                    }
                });
            }
            if let Some(book) = self.book.clone().filter(|book| !book.lights.is_empty()) {
                ui.horizontal(|ui| {
                    ui.set_min_height(26.0);
                    left(ui, 146.0, egui::Label::new(RichText::new("Свет ночи").size(13.0).color(p.text_secondary)));
                    let label = book.lights.iter().find(|one| one.1 == day.night).map_or(day.night.as_str(), |one| &one.0).to_owned();
                    egui::ComboBox::from_id_salt("night light").width(ui.available_width() - 8.0).truncate().selected_text(label).show_ui(ui, |ui| {
                        for (label, name) in &book.lights {
                            ui.selectable_value(&mut day.night, name.clone(), label);
                        }
                    });
                });
            }
        }
        if self.project.day != was {
            self.touched();
        }
    }
    pub(super) fn packs_of_the_map(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(own) = self.project.own.clone() else { return };
        let needed: Vec<&str> = self.project.things().flat_map(|(_, thing)| thing.packs()).collect();
        ui.add_space(4.0);
        ui.menu_button(RichText::new(format!("{}  Наборы игры · {}", icons::PACKAGE, own.packs.len())).size(13.0), |ui| {
            ui.set_width(300.0);
            for pack in hots_map_project::PACKS {
                let mut on = own.packs.iter().any(|one| one == pack.key);
                ui.add_enabled_ui(!needed.contains(&pack.key), |ui| {
                    if kit::switch_row(ui, icons::PACKAGE, pack.label, &mut on) {
                        let Some(own) = &mut self.project.own else { return };
                        if on { own.add_pack(pack.key) } else { own.packs.retain(|one| one != pack.key) }
                        self.project.ground = own.slug();
                        self.ground_wanted = true;
                        self.touched();
                    }
                });
                ui.label(RichText::new(pack.has).size(12.0).color(p.text_secondary));
            }
        });
        ui.add_space(4.0);
    }
    /// What stands on the map may need sets its ground does not have yet: one's own ground gets them and is made again.
    pub(super) fn gather_the_packs(&mut self) {
        let mut needed: Vec<&'static str> = self.project.things().flat_map(|(_, thing)| thing.packs()).collect();
        needed.sort_unstable();
        needed.dedup();
        if self.project.own.is_none() {
            self.project.own = hots_map_project::Own::of_slug(&self.project.ground);
        }
        let Some(own) = &mut self.project.own else {
            if !needed.is_empty() && !self.told_of_packs {
                self.told_of_packs = true;
                self.say("Часть этих предметов есть не на каждой земле: на своей карте встанут все");
            }
            return;
        };
        needed.into_iter().for_each(|pack| own.add_pack(pack));
        // an edit taken back may have brought an older list: the ground does not lose what it has
        for pack in hots_map_project::Own::of_slug(&self.project.ground).into_iter().flat_map(|own| own.packs) {
            own.add_pack(&pack);
        }
        let ground = own.slug();
        if ground != self.project.ground {
            self.project.ground = ground;
            self.ground_wanted = true;
            self.say("Подключаю набор игры для этого предмета: земля соберётся заново");
        }
    }
}
fn signed(angle: Angle) -> f64 {
    let degrees = angle.degrees();
    if degrees > 180.0 { degrees - 360.0 } else { degrees }
}
/// A guard of a camp, as he stands on the map, is changed.
pub(super) fn set_guard(thing: &mut hots_map_project::Thing, k: usize, how: &dyn Fn(&mut Guard)) {
    let (at, facing) = (thing.at, thing.facing);
    if let What::Camp(camp) = &mut thing.what {
        let mut posts = camp.posts(at, facing);
        if let Some(guard) = posts.get_mut(k) {
            how(guard);
            camp.set_posts(posts, at, facing);
        }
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
