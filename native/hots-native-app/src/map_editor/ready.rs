//! Groups of things that are there from the beginning: yards, camps, squares, and mechanics with their rules. They are told in words (ready.txt)
//! and laid out by the measures of the models, so nothing of the game is in the program.
use super::library::Library;
use super::solid;
use crate::egui;
use hots_map_project::joints::{line, Ends};
use hots_map_project::{Angle, At, Camp, CampKind, Clip, Decor, Fixed, Role, Rule, Thing, What};

const TEXT: &str = include_str!("ready.txt");
#[derive(Clone, Debug)]
pub(super) struct Ready {
    pub group: String,
    pub name: String,
    pub about: String,
    pub things: Clip,
}
struct Laying<'a> {
    library: &'a Library,
    things: Vec<Thing>,
    rules: Vec<Rule>,
}
fn full(name: &str) -> String {
    for (sign, begins) in [('~', "Storm_Doodad_KingsCrest_"), ('^', "Storm_Doodad_Luxoria_"), ('*', "Storm_Doodad_")] {
        if let Some(rest) = name.strip_prefix(sign) {
            return format!("{begins}{rest}");
        }
    }
    name.to_owned()
}
impl Laying<'_> {
    fn model(&self, word: &str) -> Result<Decor, String> {
        let (name, number) = word.split_once(':').unwrap_or((word, "0"));
        let (name, variation) = (full(name), number.parse().map_err(|_| format!("{word}: which model?"))?);
        let entry = self.library.entry(&name).ok_or_else(|| format!("no {name}"))?;
        entry.variants.iter().find(|one| one.number == variation).ok_or_else(|| format!("no {name}:{variation}"))?;
        Ok(Decor { name, variation, ..Decor::default() })
    }
    /// Pieces end to end in one direction about a place. How long one is, and the pieces about the middle of the row.
    fn row(&self, decor: &Decor, middle: At, facing: f64, many: usize) -> Result<Vec<Thing>, String> {
        let entry = self.library.entry(&decor.name).ok_or("no such model")?;
        let piece = entry.piece(decor.variation).ok_or_else(|| format!("{} is in no set", decor.name))?;
        let long = long(piece.ends.ok_or_else(|| format!("{}:{} has no ends", decor.name, decor.variation))?);
        let half = At::of(long * many as f64 / 2.0, 0.0).around(At::default(), Angle::of(facing));
        Ok(line(piece, middle.minus(half), middle.plus(half), 1.0, false).into_iter().map(|pose| Thing::decor(decor.clone(), pose.at, pose.facing)).collect())
    }
    fn tell(&mut self, text: &str) -> Result<(), String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let number = |k: usize| words.get(k).and_then(|word| word.parse::<f64>().ok()).ok_or_else(|| format!("{text}: the number {k}?"));
        match words[0] {
            "кольцо" => {
                let (decor, x, y) = (self.model(words[1])?, number(2)?, number(3)?);
                let (wide, high, gate) = (number(4)? as usize, number(5)? as usize, number(6).unwrap_or(0.0) as usize);
                let side = long(self.library.entry(&decor.name).and_then(|entry| entry.piece(decor.variation)?.ends).ok_or_else(|| format!("{} has no ends", decor.name))?);
                let (a, b) = (side * wide as f64 / 2.0, side * high as f64 / 2.0);
                for (place, facing, many, gate) in [([x, y + b], 180.0, wide, 0), ([x - a, y], 270.0, high, 0), ([x, y - b], 0.0, wide, gate), ([x + a, y], 90.0, high, 0)] {
                    let row = self.row(&decor, At::of(place[0], place[1]), facing, many)?;
                    let from = (many - gate.min(many)) / 2;
                    self.things.extend(row.into_iter().enumerate().filter(|(k, _)| gate == 0 || *k < from || *k >= from + gate).map(|one| one.1));
                }
            }
            "ряд" => {
                let row = self.row(&self.model(words[1])?, At::of(number(2)?, number(3)?), number(4)?, number(5)? as usize)?;
                self.things.extend(row);
            }
            "войско" => {
                let side = match words[2] { "синие" => 11, "красные" => 12, _ => 0 };
                let mut thing = Thing::unit(words[1], side, At::of(number(3)?, number(4)?), Angle::of(number(5)?));
                if let Some((_, role)) = text.split_once('{') {
                    thing.role = Some(serde_json::from_str::<Role>(&format!("{{{role}")).map_err(|why| format!("{text}: {why}"))?);
                }
                self.things.push(thing);
            }
            "лагерь" => {
                let kind = CampKind::ALL.into_iter().find(|kind| kind.name() == words[1]).ok_or_else(|| format!("no camp {}", words[1]))?;
                self.things.push(Thing::camp(Camp::new(kind), At::of(number(2)?, number(3)?), Angle::of(number(4)?)));
            }
            "правило" => {
                let mut rule = text.trim_start_matches("правило").trim().to_owned();
                for k in (1..=self.things.len()).rev() {
                    rule = rule.replace(&format!("\"${k}\""), &k.to_string());
                }
                self.rules.push(serde_json::from_str(&rule).map_err(|why| format!("{rule}: {why}"))?);
            }
            _ => {
                let mut decor = self.model(words[0])?;
                let at = At::of(number(1)?, number(2)?);
                if let Some(scale) = words.iter().find_map(|word| word.strip_prefix('x')?.parse().ok()) {
                    decor.scale = Fixed::of(scale);
                }
                if words.contains(&"на") {
                    let top = self.things.iter().filter_map(|below| solid::top(self.library, below, at, 0.1)).max_by(f32::total_cmp);
                    decor.height = Fixed::of(f64::from(top.ok_or_else(|| format!("{text}: there is nothing under it"))?));
                }
                self.things.push(Thing::decor(decor, at, Angle::of(number(3)?)));
            }
        }
        Ok(())
    }
}
fn long(ends: Ends) -> f64 {
    let [x, y] = ends.0[1].at.minus(ends.0[0].at).real();
    x.hypot(y)
}
/// All of them, and what is wrong with the text: a data build may lack a model.
pub(super) fn all(library: &Library) -> (Vec<Ready>, Vec<String>) {
    let (mut all, mut wrong) = (Vec::new(), Vec::new());
    for text in TEXT.split("\n= ").skip(1) {
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
        let head: Vec<&str> = lines.next().unwrap_or_default().split('|').map(str::trim).collect();
        let [group, name, about] = head[..] else { continue };
        let mut laying = Laying { library, things: Vec::new(), rules: Vec::new() };
        for line in lines {
            if let Err(why) = laying.tell(line) {
                wrong.push(format!("{name}: {why}"));
            }
        }
        // a group that has lost a unit has no use, one that has lost a pot has
        if !laying.things.is_empty() {
            all.push(Ready { group: group.to_owned(), name: name.to_owned(), about: about.to_owned(), things: Clip::made(laying.things, laying.rules) });
        }
    }
    (all, wrong)
}

/// A group from above: every model by its own shape, lighter where it is higher.
pub(super) fn plan(library: &Library, things: &[Thing], wide: usize) -> egui::ColorImage {
    let reach = things.iter().map(|thing| {
        let [x, y] = thing.at.real();
        let own = if let What::Decor(decor) = &thing.what { solid::reach(library, decor) } else { 1.6 };
        (x.abs() + own).max(y.abs() + own)
    }).fold(2.0, f64::max);
    let cell = 2.0 * reach / wide as f64;
    let mut picture = vec![(f32::MIN, egui::Color32::from_rgb(46, 58, 42)); wide * wide];
    let mut dot = |x: f64, y: f64, height: f32, color: [f32; 3]| {
        let (i, j) = ((x + reach) / cell, (reach - y) / cell);
        if i >= 0.0 && j >= 0.0 && (i as usize) < wide && (j as usize) < wide {
            let one = &mut picture[j as usize * wide + i as usize];
            if height > one.0 {
                let light = 0.62 + (height / 6.0).clamp(0.0, 1.0) * 0.55;
                *one = (height, egui::Color32::from_rgb(color.map(|x| (x * light).min(255.0) as u8)[0], (color[1] * light).min(255.0) as u8, (color[2] * light).min(255.0) as u8));
            }
        }
    };
    for thing in things {
        let [x, y] = thing.at.real();
        match &thing.what {
            What::Decor(decor) => {
                let color = match library.entry(&decor.name).map_or("", |entry| entry.section.as_str()) {
                    "Растения" | hots_map_catalog::BUSHES => [104.0, 158.0, 74.0],
                    "Деревья" => [78.0, 132.0, 62.0],
                    "Камни" => [150.0, 150.0, 156.0],
                    "Вода" => [90.0, 150.0, 196.0],
                    "Свет и огонь" => [240.0, 178.0, 84.0],
                    "Дома" => [190.0, 128.0, 92.0],
                    "Заборы и стены" => [168.0, 142.0, 112.0],
                    "Знаки и статуи" => [184.0, 180.0, 170.0],
                    _ => [176.0, 146.0, 98.0],
                };
                // between the squares of the model there are no holes in the picture
                solid::squares(library, thing, decor, cell * 0.7, &mut |x, y, height| dot(x, y, height, color));
            }
            _ => {
                let color = match thing.player { 1..=5 | 11 => [96.0, 152.0, 250.0], 6..=10 | 12 => [236.0, 92.0, 92.0], _ => [236.0, 200.0, 104.0] };
                let radius = match &thing.what { What::Camp(camp) => camp.radius.real(), _ => 1.3 };
                let many = (radius / cell * 8.0) as i32;
                (0..many).for_each(|k| {
                    let (sin, cos) = (f64::from(k) / f64::from(many) * std::f64::consts::TAU).sin_cos();
                    for part in [1.0, 0.92, 0.84] {
                        dot(x + radius * cos * part, y + radius * sin * part, 50.0, color);
                    }
                });
            }
        }
    }
    egui::ColorImage { size: [wide; 2], pixels: picture.into_iter().map(|one| one.1).collect(), source_size: egui::vec2(wide as f32, wide as f32) }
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
