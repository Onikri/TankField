//! What can be put on a map, as the game's data has it: names, sorts, grounds. Read once for a match, in the background: another map loads other data.
use crate::engine_ui;
use hots_map_project::{role::MECHANICS, CampKind, Kind, Kinds};
use hots_play::play::surface::{
    look::{Answer, Ask},
    Shared,
};
use std::collections::{BTreeMap, HashMap};

// c_gameCatalog... (galaxy-abi-98785.json)
const UNITS: u32 = 83;
const FOOTPRINTS: u32 = 33;
const TERRAINS: u32 = 74;
/// So many questions go into one picture: a picture's time is not to be felt.
const AT_ONCE: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Buildings,
    Troops,
    Creatures,
    /// Those that only live there: pigs, crabs, dogs.
    Critters,
    Camps,
    /// Points, machines, belts: what the rules of a map work with.
    Mechanics,
    /// Who stands in one is not seen from outside.
    Bushes,
    Heroes,
    Decor,
    Others,
}
impl Sort {
    pub const ALL: [(Self, &'static str); 10] =
        [(Self::Buildings, "Постройки"), (Self::Troops, "Войска"), (Self::Creatures, "Существа"), (Self::Critters, "Зверушки"), (Self::Camps, "Лагеря"), (Self::Mechanics, "Механики"), (Self::Bushes, "Кусты"), (Self::Heroes, "Герои"), (Self::Decor, "Украшения"), (Self::Others, "Прочее")];
}
/// The unit's `Attributes` that make it one of a sort; the first that fits.
const SORTS: [(&str, Sort); 8] = [
    ("Structure", Sort::Buildings), ("Tower", Sort::Buildings), ("MapBoss", Sort::Creatures), ("MapCreature", Sort::Creatures), ("Creep", Sort::Creatures),
    ("Merc", Sort::Creatures), ("Minion", Sort::Troops), ("Heroic", Sort::Others),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// In the data; of brothers in many directions the first.
    pub name: String,
    pub label: String,
    pub sort: Sort,
    /// One of those a map is made of most.
    pub(super) is_common: bool,
}
#[derive(Default)]
pub struct Book {
    pub kinds: Kinds,
    pub entries: Vec<Entry>,
    /// The lights of the game's grounds: the ground's name and the light (CTerrain, `Lighting`).
    pub lights: Vec<(String, String)>,
    labels: HashMap<String, String>,
    radii: HashMap<String, f32>,
    sorts: HashMap<String, Sort>,
}
impl Book {
    pub fn label<'a>(&'a self, name: &'a str) -> &'a str {
        if let Some(kind) = CampKind::ALL.into_iter().find(|kind| kind.name() == name) {
            return kind.label();
        }
        self.labels.get(name).map_or(name, String::as_str)
    }
    /// Of a unit, not of a hero.
    pub fn sort(&self, name: &str) -> Option<Sort> {
        self.sorts.get(name).copied()
    }
    /// Its name is one for people, not only the data's.
    pub fn is_named(&self, name: &str) -> bool {
        self.labels.contains_key(name)
    }
    pub fn radius(&self, name: &str) -> Option<f32> {
        self.radii.get(name).copied().filter(|radius| *radius > 0.0)
    }
}

/// The data names most of its lights for its makers only; these words are the editor's own. One that is not here keeps the data's name.
const LIGHTS: [(&str, &str); 14] = [
    ("StormKingsCrestALL", "Королевский гребень"), ("StormRavenCourtFinal", "Вороний двор"), ("LuxoriaCrypts", "Гробницы Люксории"), ("StormEgyptWorld", "Люксория"),
    ("StormCyberworld", "Кибермир"), ("Cyberworld", "Кибермир, старый"), ("StormIceWorld", "Ледяной мир"), ("StormTwilightWorld", "Сумеречный мир"),
    ("StormDesertWorld", "Пустыня"), ("Agria", "Агрия"), ("Meinhoff", "Мейнхофф"), ("StormTransylvania", "Трансильвания"), ("StormSnowWorld", "Снежный мир"),
    ("StormAshenvale", "Ясеневый лес"),
];

/// Gates and walls stand in many directions under many names; the words are the sandbox's own.
fn of_a_town(name: &str) -> Option<(&'static str, bool)> {
    let gate = name.strip_prefix("TownGateL").and_then(|rest| rest.chars().next());
    let wall = name.strip_prefix("TownWallRadial").and_then(|rest| rest.split_once('L')).and_then(|(_, rest)| rest.chars().next());
    let is_plain = !name.ends_with("Blocked");
    match (gate, wall) {
        (Some('2'), _) => Some((if is_plain { "Ворота форта" } else { "Ворота форта, без обзора" }, is_plain)),
        (Some('3'), _) => Some((if is_plain { "Ворота крепости" } else { "Ворота крепости, без обзора" }, is_plain)),
        (_, Some('2')) => Some(("Стена форта", true)),
        (_, Some('3')) => Some(("Стена крепости", true)),
        _ => None,
    }
}

fn texts(shared: &Shared, asks: Vec<Ask>) -> Option<Vec<String>> {
    let mut all = Vec::with_capacity(asks.len());
    let mut asks = asks.into_iter().peekable();
    while asks.peek().is_some() {
        for answer in engine_ui::answers(shared, asks.by_ref().take(AT_ONCE).collect())? {
            all.push(match answer {
                Answer::Text(text) => text,
                Answer::Number(number) => number.to_string(),
                _ => String::new(),
            });
        }
    }
    Some(all)
}
/// `heroes`: name in the data, unit, name on the screen.
pub fn read(shared: &Shared, names: &[String], heroes: &[(String, String, String)]) -> Option<Book> {
    const PLAIN: [&str; 5] = ["Facing", "Footprint", "Radius", "FlagArray[Missile]", "Description"];
    let field = |name: &String, field: &str| Ask::Field(UNITS, name.clone(), field.to_owned());
    let asks = |name: &String| {
        let own = PLAIN.iter().map(|what| field(name, what)).chain(SORTS.iter().map(|sort| field(name, &format!("Attributes[{}]", sort.0))));
        own.chain([Ask::Text(format!("Unit/Name/{name}"))]).collect::<Vec<_>>()
    };
    let each = PLAIN.len() + SORTS.len() + 1;
    // names with ## are patterns the data makes others of
    let names: Vec<&String> = names.iter().filter(|name| !name.contains('#')).collect();
    let told = texts(shared, names.iter().flat_map(|name| asks(name)).collect())?;
    let told: Vec<&[String]> = told.chunks_exact(each).collect();

    let mut grounds: BTreeMap<&str, (Option<[i32; 4]>, Vec<String>)> = told.iter().map(|told| told[1].as_str()).filter(|name| !name.is_empty()).map(|name| (name, (None, Vec::new()))).collect();
    let place = |name: &str, what: &str| (name.to_owned(), format!("Layers[Place]{what}"));
    let about = texts(shared, grounds.keys().flat_map(|name| {
        let ((a, area), (b, rows)) = (place(name, ".Area"), place(name, ".Rows"));
        [Ask::Field(FOOTPRINTS, a, area), Ask::Count(FOOTPRINTS, b, rows)]
    }).collect())?;
    let rows: Vec<usize> = about.iter().skip(1).step_by(2).map(|count| count.parse().unwrap_or(0).min(64)).collect();
    let mut lines = texts(shared, grounds.keys().zip(&rows).flat_map(|(name, count)| (0..*count).map(|k| {
        let (name, field) = place(name, &format!(".Rows[{k}]"));
        Ask::Field(FOOTPRINTS, name, field)
    })).collect())?.into_iter();
    for ((ground, area), count) in grounds.values_mut().zip(about.iter().step_by(2)).zip(rows) {
        let sides: Vec<i32> = area.split(',').filter_map(|side| side.trim().parse().ok()).collect();
        *ground = (sides.try_into().ok(), lines.by_ref().take(count).collect());
    }

    let grounds_all = match engine_ui::answers(shared, vec![Ask::Entries(TERRAINS)])?.pop() {
        Some(Answer::List(all)) => all,
        _ => Vec::new(),
    };
    let told_lights = texts(shared, grounds_all.iter().flat_map(|name| [Ask::Text(format!("Terrain/Name/{name}")), Ask::Field(TERRAINS, name.clone(), "Lighting".to_owned())]).collect())?;
    let mut book = Book::default();
    for (name, told) in grounds_all.iter().zip(told_lights.chunks_exact(2)) {
        let label = if told[0].is_empty() || told[0].starts_with("Terrain/Name/") { name } else { &told[0] };
        let label = LIGHTS.iter().find(|light| light.0 == told[1]).map_or(label.clone(), |light| light.1.to_owned());
        if !told[1].is_empty() && book.lights.iter().all(|light| light.1 != told[1]) {
            book.lights.push((label, told[1].clone()));
        }
    }
    // the night of the Garden of Terror belongs to no ground: the game's own script brings it
    book.lights.push(("Сад Ужасов, ночь".to_owned(), hots_map_project::Day::default().night));
    let mut kinds = Vec::new();
    for (name, told) in names.iter().zip(&told) {
        let ground = grounds.get(told[1].as_str());
        kinds.push(Kind::new(name, told[0].parse().unwrap_or(0.0), ground.and_then(|g| g.0), ground.map_or(&[], |g| &g.1)));
        book.radii.insert((*name).clone(), told[2].parse().unwrap_or(0.0));
        // a name that is not there comes back as what was asked for
        if !told[each - 1].is_empty() && !told[each - 1].starts_with("Unit/Name/") {
            book.labels.insert((*name).clone(), told[each - 1].clone());
        }
    }
    book.kinds = Kinds::new(kinds);
    // the data calls many things alike ("Форт" of every sort): the sandbox has words of its own for the most needed
    let common: HashMap<&str, &str> = crate::engine_console::THINGS.iter().flat_map(|(_, all)| all.iter().map(|(label, kind)| (*kind, *label))).collect();
    book.labels.extend(names.iter().filter_map(|name| Some(((*name).clone(), of_a_town(name)?.0.to_owned()))));
    book.labels.extend(common.iter().map(|(kind, label)| ((*kind).to_owned(), (*label).to_owned())));
    book.labels.extend(MECHANICS.iter().map(|one| (one.0.to_owned(), one.1.to_owned())));
    for (name, told) in names.iter().zip(&told) {
        let is_first = book.kinds.brothers(name).next().is_none_or(|first| first.1 == name.as_str());
        if told[3] == "1" || !is_first {
            continue;
        }
        let sort = SORTS.iter().zip(&told[PLAIN.len()..]).find(|(_, is)| *is == "1").map_or(Sort::Others, |sort| sort.0 .1);
        // so the data calls the text of every unit that comes of its StormCritter
        let sort = if told[4].starts_with("Button/Tooltip/Critter") { Sort::Critters } else { sort };
        let sort = if MECHANICS.iter().any(|one| one.0 == name.as_str()) { Sort::Mechanics } else { sort };
        book.sorts.insert((*name).clone(), sort);
        book.entries.push(Entry { name: (*name).clone(), label: book.label(name).to_owned(), sort, is_common: common.contains_key(name.as_str()) || of_a_town(name).is_some_and(|of| of.1) });
    }
    for (name, unit, label) in heroes {
        let radius = book.radii.get(unit).copied().unwrap_or(0.0);
        book.radii.insert(name.clone(), radius);
        book.labels.insert(name.clone(), label.clone());
        book.entries.push(Entry { name: name.clone(), label: label.clone(), sort: Sort::Heroes, is_common: false });
    }
    // what a map is made of first, then names in the user's language, then names, then the data's own words
    let is_foreign = |label: &str| label.starts_with(|c: char| c.is_ascii());
    book.entries.sort_by(|a, b| (a.sort, !a.is_common, a.label == a.name, is_foreign(&a.label), a.label.to_lowercase(), &a.name).cmp(&(b.sort, !b.is_common, b.label == b.name, is_foreign(&b.label), b.label.to_lowercase(), &b.name)));
    Some(book)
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
