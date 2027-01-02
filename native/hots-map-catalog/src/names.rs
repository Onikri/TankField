use crate::Kind;

pub fn words(name: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut word = String::new();
    let mut prev = ' ';
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        let boundary = !c.is_alphanumeric()
            || c.is_ascii_digit() != prev.is_ascii_digit()
            || (c.is_uppercase()
                && (prev.is_lowercase() || chars.peek().is_some_and(|x| x.is_lowercase())));
        if boundary && !word.is_empty() {
            parts.push(std::mem::take(&mut word));
        }
        if c.is_alphanumeric() {
            word.push(c.to_ascii_lowercase());
        }
        prev = c;
    }
    if !word.is_empty() {
        parts.push(word);
    }
    parts
}

const THEMES: &[(&str, &str)] = &[
    ("kingscrest", "Королевский гребень"),
    ("cyberworld", "Кибермир"),
    ("winterveil", "Зимний покров"),
    ("luxbazaar", "Базар"),
    ("wintercrest", "Зимний гребень"),
    ("luxoria", "Люксория"),
    ("arenadocks", "Доки"),
    ("docks", "Доки"),
    ("ravencourt", "Вороний двор"),
    ("luxcrypt", "Гробницы Люксории"),
    ("kcmines", "Копи"),
    ("heaven", "Небеса"),
    ("hell", "Преисподняя"),
    ("owhana", "Ханамура"),
    ("hanamura", "Ханамура"),
    ("braxis", "Браксис"),
    ("garden", "Сад"),
    ("mines", "Копи"),
    ("nexus", "Нексус"),
    ("arena", "Арена"),
    ("volskaya", "Вольская"),
    ("alterac", "Альтерак"),
    ("wcav", "Альтерак"),
    ("owvol", "Вольская"),
    ("volvil", "Вольская"),
    ("scbraxis", "Браксис"),
    ("escbrx", "Браксис"),
    ("sczion", "Ядерный полигон"),
    ("hvh", "Небеса и Преисподняя"),
    ("ds19", "Драконий край"),
    ("snowbrawl", "Снежная потасовка"),
    ("lfbrawl", "Лунный фестиваль"),
    ("lostcavern", "Затерянная пещера"),
    ("pullbrawl", "Пляж"),
    ("trialgrounds", "Испытания"),
    ("towersofdoom", "Башни Рока"),
    ("diablo", "Диабло"),
    ("starcraft", "Старкрафт"),
    ("warcraft", "Варкрафт"),
    ("overwatch", "Овервотч"),
    ("pirate", "Пираты"),
    ("egypt", "Египет"),
];

pub fn theme(name: &str, path: &str) -> &'static str {
    let key = format!("{name}{path}")
        .to_ascii_lowercase()
        .replace(['_', ' ', '-'], "");
    THEMES
        .iter()
        .find(|(part, _)| key.contains(part))
        .map_or("Общие", |(_, label)| *label)
}

/// The object's own name without the mark of a decoration and the theme, its capitals kept: `words` splits by them.
fn object_name(name: &str) -> String {
    const MARKS: [&str; 2] = ["storm_doodad_", "storm_effect_"];
    let mark = MARKS.iter().find(|mark| name.get(..mark.len()).is_some_and(|start| start.eq_ignore_ascii_case(mark)));
    let mut object = mark.map_or(name, |mark| &name[mark.len()..]);
    if let Some((prefix, rest)) = object.split_once('_') {
        let theme = prefix.trim_end_matches(|c: char| c.is_ascii_digit()).to_ascii_lowercase();
        if THEMES.iter().any(|(key, _)| *key == theme) {
            object = rest;
        }
    }
    object.to_owned()
}

/// What moves in the air or shines and has no body of its own: weather, fog, light, small life.
pub const EFFECTS: &str = "Эффекты";
/// The tall grass one hides in.
pub const BUSHES: &str = "Кусты";
/// The game's data call its bushes curtains, for the leaves that hang around the edge of a map are made of them too.
pub fn bush(label: &str, cells: usize, theme: &str) -> String {
    let size = match cells {
        0..=1 => "Куст",
        2..=4 => "Большой куст",
        _ => "Огромный куст",
    };
    let of = label.to_lowercase().find("занавес").map_or("", |at| &label[at + "занавес".len()..]);
    let of = of.trim_start_matches(" за краем карты");
    if of.starts_with(' ') && !of.contains('·') { format!("{size}{of}") } else { format!("{size} · {theme}") }
}

pub fn section(kind: Kind, name: &str) -> &'static str {
    let key = if kind == Kind::Decor {
        object_name(name).to_ascii_lowercase()
    } else {
        name.to_ascii_lowercase()
    };
    let has = |parts: &[&str]| parts.iter().any(|part| key.contains(part));
    match kind {
        Kind::Hero => "Герои",
        Kind::Building if has(&["wall", "gate"]) => "Стены и ворота",
        Kind::Building if has(&["tower", "turret"]) => "Башни",
        Kind::Building => "Базы",
        Kind::Troop if has(&["siege", "catapult"]) => "Осадные",
        Kind::Troop => "Пехота",
        Kind::Creature if has(&["boss", "golem"]) => "Боссы",
        Kind::Creature if has(&["merc", "camp"]) => "Наёмники",
        Kind::Creature => "Существа",
        Kind::Unit => "Прочее",
        Kind::Decor
            if name.to_ascii_lowercase().contains("effect")
                || has(&[
                    "weather", "fog", "smoke", "particle", "spark", "dust", "sandstorm", "snowfall", "firefl",
                    "butterfl", "blowingleaves", "fallingleaves", "lightomni",
                ]) =>
        {
            EFFECTS
        }
        Kind::Decor
            if has(&[
                "rail", "track", "road", "path", "curb", "street", "pavement",
            ]) =>
        {
            "Рельсы и дороги"
        }
        Kind::Decor if has(&["wall", "gate", "fence", "barrier", "palisade", "barricade"]) => {
            "Заборы и стены"
        }
        Kind::Decor if has(&["tree", "stump", "trunk", "palm", "branch", "log"]) => "Деревья",
        Kind::Decor
            if has(&[
                "bush", "grass", "plant", "flower", "vine", "shrub", "weed", "leaf", "mushroom",
                "foliage", "cactus",
            ]) =>
        {
            "Растения"
        }
        Kind::Decor
            if has(&[
                "water",
                "lake",
                "aqueduct",
                "river",
                "fountain",
                "pond",
                "stream",
                "wave",
                "dockedge",
                "waterfall",
                "pool",
            ]) =>
        {
            "Вода"
        }
        Kind::Decor
            if has(&[
                "fire", "light", "lamp", "torch", "candle", "brazier", "lantern", "flame", "glow",
                "burn",
            ]) =>
        {
            "Свет и огонь"
        }
        Kind::Decor
            if has(&[
                "rock", "boulder", "stone", "cliff", "crystal", "rubble", "pebble", "mineral",
            ]) =>
        {
            "Камни"
        }
        Kind::Decor
            if has(&[
                "house", "mill", "hut", "building", "tower", "roof", "shanty", "bridge", "tent", "arch",
                "pillar", "column", "door", "window", "balcony", "stair",
            ]) =>
        {
            "Дома"
        }
        Kind::Decor
            if has(&[
                "ship", "boat", "wagon", "cart", "car", "vehicle", "train", "tank",
            ]) =>
        {
            "Транспорт"
        }
        Kind::Decor
            if has(&[
                "banner", "flag", "statue", "sign", "crest", "monument", "symbol",
            ]) =>
        {
            "Знаки и статуи"
        }
        Kind::Decor => "Мелочи",
    }
}

pub fn set(name: &str, section: &str) -> Option<String> {
    if !matches!(
        section,
        "Рельсы и дороги" | "Заборы и стены" | "Вода" | "Стены и ворота"
    ) {
        return None;
    }
    let parts = words(name);
    let family: Vec<_> = parts
        .iter()
        .filter(|part| {
            !matches!(
                part.as_str(),
                "straight"
                    | "curve"
                    | "curved"
                    | "corner"
                    | "bend"
                    | "turn"
                    | "end"
                    | "cap"
                    | "post"
                    | "pillar"
                    | "left"
                    | "right"
                    | "middle"
                    | "start"
                    | "radial"
                    | "vertical"
                    | "horizontal"
                    | "diagonal"
                    | "door"
                    | "broken"
                    | "segment"
                    | "piece"
                    | "part"
                    | "section"
                    | "long"
                    | "short"
            ) && !part.bytes().all(|b| b.is_ascii_digit())
        })
        .collect();
    Some(family.into_iter().map(String::as_str).collect::<String>())
}

/// Written by hand for all the game's decorations that have no name in its own texts; `*`: any ending, which stays as it is.
fn written(object: &str) -> Option<String> {
    let key: String = object.chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    include_str!("labels.txt").lines().filter_map(|line| line.split_once(' ')).find_map(|(of, label)| match of.strip_suffix('*') {
        None => (key == of).then(|| label.to_owned()),
        Some(start) => key.strip_prefix(start).filter(|rest| !rest.is_empty() && rest.len() < 3).map(|rest| format!("{label} {}", rest.to_uppercase())),
    })
}

pub fn label(name: &str, _section: &str) -> String {
    if let Some(label) = written(&object_name(name)) {
        return label;
    }
    let dictionary = include_str!("words.txt");
    let mut translated = Vec::new();
    let mut other = Vec::new();
    let parts = words(&object_name(name));
    for part in &parts {
        if matches!(
            part.as_str(),
            "storm"
                | "doodad"
                | "assets"
                | "unit"
                | "model"
                | "prop"
                | "hero"
                | "generic"
                | "default"
                | "court"
                | "kings"
                | "crest"
                | "of"
                | "on"
                | "in"
                | "and"
                | "over"
        ) {
            continue;
        }
        if let Some(word) = dictionary.lines().find_map(|line| {
            let (english, russian) = line.split_once(' ')?;
            english.split('|').any(|s| s == part).then_some(russian)
        }) {
            translated.push(word);
        } else {
            other.push(part.as_str());
        }
    }
    if translated.is_empty() {
        return if other.is_empty() {
            words(name).join(" ")
        } else {
            other.join(" ")
        };
    }
    let mut title = translated.join(", ");
    if !other.is_empty() {
        title.push_str(" · ");
        title.push_str(&other.join(" "));
    }
    title
}

pub fn search(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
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
