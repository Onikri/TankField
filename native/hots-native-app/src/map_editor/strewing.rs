//! Decorations strewn by a brush, and prefabs: groups of things kept to be put again.
use super::land::Eye;
use super::tools::Tool;
use super::{Editor, Going};
use crate::egui::{self, Rect};
use crate::engine_view::Engine;
use hots_map_catalog::Kind as Sort;
use hots_map_project::{strew, At, Chance, Clip, Id, Prefab, Seed, Strew, Symmetry, Thing, What};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct Hand {
    pub seeds: Vec<Seed>,
    pub how: Strew,
    pub is_air: bool,
    /// The other brush, put away.
    other: (Vec<Seed>, Strew),
    chance: Chance,
    going: Option<Work>,
}
struct Work {
    /// So many steps the history had.
    from: usize,
    last: Option<At>,
    erases: bool,
}
impl Default for Hand {
    fn default() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64);
        Self { seeds: Vec::new(), how: Strew { radius: 6.0, every: 2.5, sizes: [0.85, 1.15], is_turned: true }, chance: Chance(seed), going: None, is_air: false, other: (Vec::new(), Strew { radius: 8.0, every: 4.0, sizes: [0.85, 1.15], is_turned: true }) }
    }
}
impl Hand {
    /// Two brushes: of things and of what is in the air. Each keeps its kinds and its settings.
    pub fn of_the_air(&mut self, is_air: bool) {
        if self.is_air != is_air {
            self.is_air = is_air;
            std::mem::swap(&mut self.seeds, &mut self.other.0);
            std::mem::swap(&mut self.how, &mut self.other.1);
        }
    }
    pub fn is_down(&self) -> bool {
        self.going.is_some()
    }
}
pub(super) fn folder_of_prefabs() -> PathBuf {
    crate::portable_state_root().join("prefabs")
}

impl Editor {
    /// One of the catalogue's more among those that are strewn; one that is there already goes away.
    pub(super) fn add_seed(&mut self, name: &str, variation: u16) -> Result<(), &'static str> {
        let library = self.browser.library.as_ref().ok_or("каталог ещё читается")?;
        let entry = library.entry(name).filter(|entry| entry.kind == Sort::Decor).ok_or("рассыпать можно только украшения")?;
        let model = entry.variants.iter().find(|model| model.number == variation).ok_or("такого варианта нет")?;
        let bounds = model.bounds.map(|[lo, hi]| {
            let of = |k: usize| f64::from(lo[k].abs().max(hi[k].abs()) * entry.scale[k].abs());
            of(0).max(of(1))
        });
        let is_air = entry.section == hots_map_catalog::EFFECTS;
        let radius = bounds.or(model.radius.map(f64::from)).unwrap_or(0.5).clamp(0.05, 8.0);
        match self.strewing.seeds.iter().position(|seed| seed.name == name && seed.variation == variation) {
            Some(k) => drop(self.strewing.seeds.remove(k)),
            None => {
                // a cloud of fog is wider than a tree: they are not to lie one in another
                if is_air && self.strewing.how.every < radius {
                    self.strewing.how.every = radius;
                    self.strewing.how.radius = self.strewing.how.radius.max(radius);
                }
                self.strewing.seeds.push(Seed { name: name.to_owned(), variation, radius });
            }
        }
        Ok(())
    }
    /// All the pieces of a card, or none of them if they are there already.
    pub(super) fn add_seeds(&mut self, pieces: &[(String, u16)]) {
        let has = |hand: &Hand, piece: &(String, u16)| hand.seeds.iter().any(|seed| seed.name == piece.0 && seed.variation == piece.1);
        let is_all = pieces.iter().all(|piece| has(&self.strewing, piece));
        for piece in pieces {
            if has(&self.strewing, piece) == is_all {
                if let Err(why) = self.add_seed(&piece.0, piece.1) {
                    return self.say(why);
                }
            }
        }
    }
    fn strewn(&mut self, at: At, erases: bool) {
        let Some(book) = self.book.clone() else { return };
        let how = self.strewing.how;
        let far = |a: At, b: At| {
            let [x, y] = a.minus(b).real();
            x.hypot(y)
        };
        if erases {
            let names: HashSet<&str> = self.strewing.seeds.iter().map(|seed| seed.name.as_str()).collect();
            let is_its = |thing: &Thing| thing.is_decor() && (names.is_empty() || names.contains(thing.what.name())) && far(thing.at, at) <= how.radius;
            let ids: Vec<Id> = self.project.things().filter(|(_, thing)| is_its(thing)).map(|(id, _)| id).collect();
            if !ids.is_empty() {
                let changes = self.project.remove(&book.kinds, &ids);
                self.changed(changes);
            }
            return;
        }
        let symmetry = self.project.symmetry;
        let other = |at: At| symmetry.place(at, self.project.middle);
        let there: Vec<At> = self.project.things().map(|(_, thing)| thing.at).collect();
        // what has a ground of its own is not grown over
        let taken: HashSet<[i32; 2]> = self.project.things().filter(|(_, thing)| !thing.is_decor()).flat_map(|(_, thing)| self.cells(thing)).collect();
        let camps: Vec<(At, f64)> = self.project.things().filter_map(|(_, thing)| if let What::Camp(camp) = &thing.what { Some((thing.at, camp.radius.real())) } else { None }).collect();
        let is_open = |at: At, radius: f64| {
            let place = at.real();
            let reach = radius.min(1.5);
            let cells = |k: usize| (place[k] - reach).floor() as i32..=(place[k] + reach).floor() as i32;
            self.land.has(place.map(|k| k as f32)) && !self.is_under_a_line(at, reach) && !camps.iter().any(|(camp, wide)| far(*camp, at) < wide + reach) && !cells(1).any(|y| cells(0).any(|x| taken.contains(&[x, y])))
        };
        // too near to the line between the sides it would stand in its own brother's way
        let is_free = |at: At, radius: f64| is_open(at, radius) && (symmetry == Symmetry::None || is_open(other(at), radius) && far(at, other(at)) >= how.every);
        let new = strew(&mut self.strewing.chance.clone(), &self.strewing.seeds, how, at, &there, &is_free);
        self.strewing.chance.next();
        if !new.is_empty() {
            let (changes, _) = self.project.put(&book.kinds, new);
            self.changed(changes);
        }
    }
    fn end_the_strewing(&mut self) {
        if let Some(work) = self.strewing.going.take() {
            self.project.join_steps(work.from, if work.erases { "Россыпь: стереть" } else { "Россыпь" });
            self.touched();
        }
    }
    /// The stroke has not been.
    pub(super) fn drop_the_strewing(&mut self) {
        if let Some(from) = self.strewing.going.as_ref().map(|work| work.from) {
            self.end_the_strewing();
            if self.project.history().done() > from {
                let changes = self.project.undo();
                self.changed(changes);
            }
        }
    }
    /// The pointer while decorations are strewn.
    pub(super) fn strew_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, down, shift, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.primary_down(), input.modifiers.shift, pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let here = if self.strewing.is_down() { latest } else { hover };
        self.under.ground = here.and_then(|at| self.meets(&eye, at));
        let at = self.under.at();
        if self.going != Going::Edited || !self.land.is_known() {
            return self.drop_the_strewing();
        }
        if right && hover.is_some() {
            if self.strewing.is_down() { self.drop_the_strewing() } else { self.let_go() }
            return;
        }
        if pressed && hover.is_some() && at.is_some() {
            if self.strewing.seeds.is_empty() && !shift {
                self.say("Сначала выберите в списке слева, что рассыпать");
            } else {
                self.strewing.going = Some(Work { from: self.project.history().done(), last: None, erases: shift });
            }
        }
        if let Some((last, erases)) = self.strewing.going.as_ref().map(|work| (work.last, work.erases)) {
            let step = (self.strewing.how.radius * 0.35).max(0.5);
            let is_far = |at: &At| last.is_none_or(|last| {
                let [x, y] = at.minus(last).real();
                x.hypot(y) >= step
            });
            if let Some(at) = at.filter(is_far) {
                self.strewn(at, erases);
                if let Some(work) = &mut self.strewing.going {
                    work.last = Some(at);
                }
            }
            if !down {
                self.end_the_strewing();
            }
            ui.ctx().request_repaint();
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }
    /// The keys of the strewing. False: it is not one of them.
    pub(super) fn strew_key(&mut self, key: egui::Key, shift: bool) -> bool {
        let up = match key {
            egui::Key::OpenBracket => -1.0,
            egui::Key::CloseBracket => 1.0,
            _ => return false,
        };
        let how = &mut self.strewing.how;
        if shift { how.every = (how.every + up * 0.25).clamp(0.5, 12.0) } else { how.radius = (how.radius + up).clamp(1.0, 30.0) }
        true
    }
    pub(super) fn strew_marks(&self) -> Vec<(At, f64, bool)> {
        let Some(at) = self.under.at() else { return Vec::new() };
        let other = Some(self.project.symmetry.place(at, self.project.middle)).filter(|other| self.project.symmetry != Symmetry::None && *other != at);
        std::iter::once((at, self.strewing.how.radius, true)).chain(other.map(|other| (other, self.strewing.how.radius, false))).collect()
    }

    // ---- prefabs

    /// What is chosen is kept under a name.
    pub(super) fn keep_prefab(&mut self, name: &str) -> bool {
        let clip = Clip::of(&self.project, &self.chosen);
        if clip.is_empty() {
            self.say("Сначала выберите предметы, из которых сделать заготовку");
            return false;
        }
        let name = if name.trim().is_empty() { "Заготовка" } else { name.trim() };
        let kept = Prefab::new(name, clip).save(&folder_of_prefabs());
        match &kept {
            Ok(_) => self.say(format!("Сохранена заготовка «{name}»")),
            Err(why) => self.say(why.to_string()),
        }
        self.prefabs = None;
        kept.is_ok()
    }
    /// Read once, and after every change of them.
    pub(super) fn all_prefabs(&mut self) -> std::sync::Arc<Vec<(PathBuf, Prefab)>> {
        self.prefabs.get_or_insert_with(|| std::sync::Arc::new(Prefab::all_in(&folder_of_prefabs()))).clone()
    }
    /// What happens with the things of the hand comes to the map with them.
    pub(super) fn bring_the_rules(&mut self, middle: At, ids: &[Id]) {
        let new = self.hand.rules_for(middle, ids);
        if new.is_empty() {
            return;
        }
        if self.project.rules.len() + new.len() > hots_map_project::rules::MOST_RULES {
            return self.say("Правил на карте уже слишком много: заготовка поставлена без своих");
        }
        let many = new.len();
        for mut rule in new {
            rule.id = self.project.rules.iter().map(|one| one.id).max().map_or(1, |id| id + 1);
            self.project.rules.push(rule);
        }
        self.touched();
        self.say(format!("Вместе с заготовкой пришли её правила: {many}. Они на вкладке «Правила»"));
    }
    /// Those that are there from the beginning, laid out once.
    pub(super) fn ready(&mut self) -> std::sync::Arc<Vec<super::ready::Ready>> {
        if let Some(ready) = &self.ready {
            return ready.clone();
        }
        let Some(library) = self.browser.library.clone() else { return Default::default() };
        let (all, wrong) = super::ready::all(&library);
        wrong.iter().for_each(|why| eprintln!("ready: {why}"));
        self.ready.insert(std::sync::Arc::new(all)).clone()
    }
    /// The hand takes a group that is there from the beginning.
    pub(super) fn take_ready(&mut self, name: &str) -> bool {
        let Some(one) = self.ready().iter().find(|one| one.name == name).cloned() else { return false };
        self.let_go();
        (self.hand, self.tool) = (one.things, Tool::Put);
        true
    }
    /// The prefab comes into the hand.
    pub(super) fn take_prefab(&mut self, prefab: &Prefab) {
        self.let_go();
        (self.hand, self.tool) = (prefab.things.clone(), Tool::Put);
    }
    pub(super) fn forget_prefab(&mut self, path: &Path) {
        if path.parent() == Some(folder_of_prefabs().as_path()) {
            if let Err(why) = std::fs::remove_file(path) {
                self.say(format!("Не удалось убрать заготовку: {why}"));
            }
        }
        self.prefabs = None;
    }

    // ---- the automation

    /// `engine editor strew hand | seed NAME VARIATION | set radius, every, small, large VALUE | at X Y [erase] | stroke X Y X Y`
    pub(super) fn strew_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let numbers: Vec<f64> = words.iter().skip(1).filter_map(|word| word.parse().ok()).collect();
        let place = |k: usize| numbers.get(k).zip(numbers.get(k + 1)).map(|(x, y)| At::of(*x, *y)).ok_or("x y");
        match words[..] {
            ["hand"] => {
                self.let_go();
                self.tool = Tool::Strew;
            }
            ["seed", name, variation] => self.add_seed(name, variation.parse().map_err(|_| "a number")?)?,
            ["set", what, _] => {
                let (how, value) = (&mut self.strewing.how, *numbers.first().ok_or("a number")?);
                match what {
                    "radius" => how.radius = value,
                    "every" => how.every = value,
                    "small" => how.sizes[0] = value,
                    "large" => how.sizes[1] = value,
                    _ => return Err("radius, every, small, large".into()),
                }
            }
            ["at" | "stroke", ..] => {
                let from = self.project.history().done();
                let erases = words.last() == Some(&"erase");
                let (a, b) = (place(0)?, place(2).unwrap_or(place(0)?));
                let ([x, y], [dx, dy]) = (a.real(), b.minus(a).real());
                let steps = (dx.hypot(dy) / (self.strewing.how.radius * 0.35).max(0.5)).ceil().max(1.0) as usize;
                let begun = std::time::Instant::now();
                (0..=if a == b { 0 } else { steps }).for_each(|k| self.strewn(At::of(x + dx * k as f64 / steps as f64, y + dy * k as f64 / steps as f64), erases));
                self.project.join_steps(from, "Россыпь");
                println!("STREW {} things in {:.1} ms", self.project.len(), begun.elapsed().as_secs_f32() * 1000.0);
            }
            _ => return Err("strew what?".into()),
        }
        Ok(())
    }
    /// `engine editor prefab keep NAME | take NAME | forget NAME | list`
    pub(super) fn prefab_told(&mut self, rest: &str) -> Result<(), String> {
        let (word, name) = rest.split_once(' ').unwrap_or((rest, ""));
        let all = self.all_prefabs();
        let found = || all.iter().find(|(_, prefab)| prefab.name == name).ok_or("no such prefab");
        match word {
            "keep" => drop(self.keep_prefab(name)),
            "take" => self.take_prefab(&found()?.1),
            "forget" => self.forget_prefab(&found()?.0),
            "ready" if name.is_empty() => {
                for one in self.ready().iter() {
                    println!("READY {} «{}» {}", one.group, one.name, one.things.at(At::default()).len());
                }
                if let Some(library) = self.browser.library.clone() {
                    let wrong = super::ready::all(&library).1;
                    if !wrong.is_empty() {
                        return Err(format!("READY WRONG {}", wrong.join(" | ")));
                    }
                }
            }
            "ready" => return if self.take_ready(name) { Ok(()) } else { Err(format!("no {name}")) },
            "list" => all.iter().for_each(|(_, prefab)| println!("PREFAB «{}» {}", prefab.name, prefab.things.at(At::default()).len())),
            _ => return Err("prefab what?".into()),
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
