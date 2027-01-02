//! A project is a folder of files one can read. It holds names of the game's things and nothing of the game itself, no names of people, no paths.
use crate::{
    area::{Area, Remade},
    history::{History, KEPT},
    lines::{Bend, Line},
    own::Own,
    paint::{Coat, Dye, Paint, Swap},
    place::{At, Grid, Symmetry},
    project::{Day, Id, Project, Thing, What},
    relief::{Patch, Relief, Square},
    rules::Rule,
    scene::{Backdrop, Music, Sound, Waves},
    story::Shot,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
    io::{Read, Write},
    path::Path,
};

/// Of the files. A newer program reads the older ones: what has changed is changed in `Project::open`.
/// 2: decorations; 3: the light; 4: the ground; 5: its paint (26.12.2026); 6: roads and rivers;
/// 7: areas, and grounds of the map's own; 8: what the units do, and the film before the map (27.12.2026); 9: the map's rules;
/// 10: a camp's own guards, more kinds of camps, decorations over the ground, what machines and points do (28.12.2026);
/// 11: fog of war, decorations of the game's other battlegrounds; 12: day and night, offerings, altars, the dragon, the fir ent, frost;
/// 13: music, sounds of places, the camera's bounds, waves, words for the script, a picture to draw after, films and gates in the rules (29.12.2026).
pub const VERSION: u32 = 13;
const MAP: &str = "карта.json";
const THINGS: &str = "предметы.json";
const HISTORY: &str = "история.json";
/// Only of a map whose ground was changed.
const LAND: &str = "земля.json";
/// Only of one that was painted.
const PAINT: &str = "краска.json";
/// Only of one that has roads or rivers.
const LINES: &str = "линии.json";
/// Only of one that has forests, mountains, villages: their outlines and numbers, not what grows in them.
const PICTURES: &str = "картинки.json";
const AREAS: &str = "области.json";
/// What grew in them last: whoever only plays the map need not make it again. The editor does.
const GROWN: &str = "выросло.json";

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// There is no project in this folder.
    NotThere,
    /// Made by a newer program.
    Newer(u32),
    Broken { file: String, why: String },
    Disk(String),
}
impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::NotThere => write!(f, "В этой папке нет карты"),
            Self::Newer(version) => write!(f, "Карта сделана более новой программой (формат {version}, эта знает {VERSION})"),
            Self::Broken { file, why } => write!(f, "Файл «{file}» повреждён: {why}"),
            Self::Disk(why) => write!(f, "Файл не читается или не пишется: {why}"),
        }
    }
}
impl std::error::Error for Trouble {}

#[derive(Serialize, Deserialize)]
struct Map {
    version: u32,
    name: String,
    ground: String,
    middle: At,
    #[serde(default)]
    symmetry: Symmetry,
    #[serde(default)]
    grid: Grid,
    #[serde(default)]
    light: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    fog: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    day: Option<Day>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    intro: Vec<Shot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rules: Vec<Rule>,
    #[serde(default, skip_serializing_if = "is_usual")]
    music: Music,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sounds: Vec<Sound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bounds: Option<[At; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    waves: Option<Waves>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backdrop: Option<Backdrop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern: Option<crate::Fixed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    own: Option<Own>,
    /// The number the next thing gets.
    next: u32,
}
fn is_usual(music: &Music) -> bool {
    music.iter().all(String::is_empty)
}
#[derive(Serialize, Deserialize)]
struct Placed {
    id: Id,
    #[serde(flatten)]
    thing: Thing,
}

/// A square of the ground, by its number from the lower left corner of the map.
#[derive(Serialize, Deserialize)]
struct Ground {
    at: [i32; 2],
    #[serde(flatten)]
    square: Square,
}

/// What was painted: other textures in the places of the map's list, and the squares by their numbers from the lower left corner.
#[derive(Default, Serialize, Deserialize)]
struct Painted {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    textures: BTreeMap<u8, String>,
    squares: Vec<Coated>,
}
#[derive(Serialize, Deserialize)]
struct Coated {
    at: [i32; 2],
    paint: Coat,
}

#[derive(Serialize, Deserialize)]
struct Lined {
    id: Id,
    #[serde(flatten)]
    line: Line,
}

#[derive(Serialize, Deserialize)]
struct Spread {
    id: Id,
    #[serde(flatten)]
    area: Area,
}

/// The old file is there until the new one is whole.
pub(crate) fn write<T: Serialize>(folder: &Path, name: &str, what: &T) -> Result<(), Trouble> {
    let disk = |error: std::io::Error| Trouble::Disk(error.to_string());
    let new = folder.join(format!("{name}.new"));
    let text = serde_json::to_string_pretty(what).map_err(|error| Trouble::Disk(error.to_string()))?;
    let mut file = std::fs::File::create(&new).map_err(disk)?;
    file.write_all(text.as_bytes()).and_then(|()| file.sync_all()).map_err(disk)?;
    drop(file);
    std::fs::rename(&new, folder.join(name)).map_err(disk)
}
pub(crate) fn read<T: DeserializeOwned>(folder: &Path, name: &str) -> Result<T, Trouble> {
    let text = std::fs::read_to_string(folder.join(name)).map_err(|error| Trouble::Disk(error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| Trouble::Broken { file: name.to_owned(), why: error.to_string() })
}

/// Where the files of a map lie.
trait Keep {
    fn has(&self, name: &str) -> bool;
    fn write<T: Serialize>(&self, name: &str, what: &T) -> Result<(), Trouble>;
    fn read<T: DeserializeOwned>(&self, name: &str) -> Result<T, Trouble>;
}
impl Keep for Path {
    fn has(&self, name: &str) -> bool {
        self.join(name).is_file()
    }
    fn write<T: Serialize>(&self, name: &str, what: &T) -> Result<(), Trouble> {
        write(self, name, what)
    }
    fn read<T: DeserializeOwned>(&self, name: &str) -> Result<T, Trouble> {
        read(self, name)
    }
}
/// All of them together: each one's name, its length and itself, deflated.
#[derive(Default)]
struct Pack(RefCell<BTreeMap<String, Vec<u8>>>);
impl Keep for Pack {
    fn has(&self, name: &str) -> bool {
        self.0.borrow().contains_key(name)
    }
    fn write<T: Serialize>(&self, name: &str, what: &T) -> Result<(), Trouble> {
        if name != HISTORY {
            let text = serde_json::to_vec(what).map_err(|error| Trouble::Disk(error.to_string()))?;
            self.0.borrow_mut().insert(name.to_owned(), text);
        }
        Ok(())
    }
    fn read<T: DeserializeOwned>(&self, name: &str) -> Result<T, Trouble> {
        let all = self.0.borrow();
        let text = all.get(name).ok_or(Trouble::NotThere)?;
        serde_json::from_slice(text).map_err(|error| Trouble::Broken { file: name.to_owned(), why: error.to_string() })
    }
}
const PACKED: &[u8; 4] = b"TFM1";
/// More than any map has: what somebody sends does not fill the memory.
const LONGEST: u64 = 128 << 20;
impl Pack {
    fn close(self) -> Result<Vec<u8>, Trouble> {
        let disk = |error: std::io::Error| Trouble::Disk(error.to_string());
        let mut to = flate2::write::ZlibEncoder::new(PACKED.to_vec(), flate2::Compression::new(6));
        for (name, text) in self.0.into_inner() {
            for part in [name.as_bytes(), &text[..]] {
                to.write_all(&(part.len() as u32).to_le_bytes()).and_then(|()| to.write_all(part)).map_err(disk)?;
            }
        }
        to.finish().map_err(disk)
    }
    fn open(bytes: &[u8]) -> Result<Self, Trouble> {
        let broken = |why: &str| Trouble::Broken { file: "карта".to_owned(), why: why.to_owned() };
        let packed = bytes.strip_prefix(&PACKED[..]).ok_or_else(|| broken("это не карта"))?;
        let mut all = Vec::new();
        flate2::read::ZlibDecoder::new(packed).take(LONGEST + 1).read_to_end(&mut all).map_err(|error| broken(&error.to_string()))?;
        if all.len() as u64 > LONGEST {
            return Err(broken("она слишком велика"));
        }
        let (mut left, mut files) = (&all[..], BTreeMap::new());
        let mut next = || -> Option<Vec<u8>> {
            let (long, rest) = left.split_first_chunk::<4>()?;
            let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*long) as usize)?;
            left = rest;
            Some(part.to_vec())
        };
        while let Some(name) = next() {
            let text = next().ok_or_else(|| broken("она обрывается"))?;
            files.insert(String::from_utf8(name).map_err(|error| broken(&error.to_string()))?, text);
        }
        Ok(Self(RefCell::new(files)))
    }
}

impl Project {
    pub fn save(&self, folder: &Path) -> Result<(), Trouble> {
        std::fs::create_dir_all(folder).map_err(|error| Trouble::Disk(error.to_string()))?;
        self.write_into(folder)
    }
    pub fn open(folder: &Path) -> Result<Self, Trouble> {
        Self::read_from(folder)
    }
    /// All of the map in one piece, for others: without its history. It holds what its files hold, nothing of the game itself.
    pub fn packed(&self) -> Result<Vec<u8>, Trouble> {
        let pack = Pack::default();
        self.write_into(&pack)?;
        pack.close()
    }
    /// From somebody else: nothing in it is believed.
    pub fn unpacked(bytes: &[u8]) -> Result<Self, Trouble> {
        Self::read_from(&Pack::open(bytes)?)
    }
    fn write_into(&self, folder: &(impl Keep + ?Sized)) -> Result<(), Trouble> {
        let things: Vec<Placed> = self.things().map(|(id, thing)| Placed { id, thing: thing.clone() }).collect();
        folder.write(THINGS, &things)?;
        let land: Vec<Ground> = self.relief.all().into_iter().filter_map(|Patch { at, is, .. }| is.map(|square| Ground { at, square })).collect();
        if !land.is_empty() || folder.has(LAND) {
            folder.write(LAND, &land)?;
        }
        if !self.paint.is_empty() || folder.has(PAINT) {
            let squares = self.paint.coats().map(|(at, coat)| Coated { at, paint: coat.clone() }).collect();
            folder.write(PAINT, &Painted { textures: self.paint.textures().clone(), squares })?;
        }
        if !self.lines.is_empty() || folder.has(LINES) {
            folder.write(LINES, &self.lines().map(|(id, line)| Lined { id, line: line.clone() }).collect::<Vec<_>>())?;
        }
        if !self.areas.is_empty() || folder.has(AREAS) {
            folder.write(AREAS, &self.areas().map(|(id, area)| Spread { id, area: area.clone() }).collect::<Vec<_>>())?;
        }
        if !self.grown.is_empty() || folder.has(GROWN) {
            folder.write(GROWN, &self.grown.iter().map(|(id, (of, thing))| (*id, *of, thing)).collect::<Vec<_>>())?;
        }
        if !self.pictures.is_empty() || folder.has(PICTURES) {
            folder.write(PICTURES, &self.pictures)?;
        }
        folder.write(HISTORY, &self.history.last(KEPT))?;
        let map = Map {
            version: VERSION,
            name: self.name.clone(),
            ground: self.ground.clone(),
            middle: self.middle,
            symmetry: self.symmetry,
            grid: self.grid,
            light: self.light.clone(),
            fog: self.fog,
            day: self.day.clone(),
            intro: self.intro.clone(),
            rules: self.rules.clone(),
            music: self.music.clone(),
            sounds: self.sounds.clone(),
            bounds: self.bounds,
            waves: self.waves.clone(),
            script: self.script.clone(),
            backdrop: self.backdrop.clone(),
            pattern: self.pattern,
            own: self.own.clone(),
            next: self.next,
        };
        folder.write(MAP, &map)
    }
    fn read_from(folder: &(impl Keep + ?Sized)) -> Result<Self, Trouble> {
        if !folder.has(MAP) {
            return Err(Trouble::NotThere);
        }
        // the version first: the rest of a newer file may be unknown here
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        let Version { version } = folder.read(MAP)?;
        if version > VERSION {
            return Err(Trouble::Newer(version));
        }
        let map: Map = folder.read(MAP)?;
        let mut things = BTreeMap::new();
        for Placed { id, thing } in folder.read::<Vec<Placed>>(THINGS)? {
            if things.insert(id, thing).is_some() {
                return Err(Trouble::Broken { file: THINGS.to_owned(), why: format!("номер {} встречается дважды", id.0) });
            }
        }
        let mut heroes = HashSet::new();
        for (id, thing) in &things {
            if matches!(thing.what, What::Hero(_)) && !heroes.insert(thing.player) {
                return Err(Trouble::Broken { file: THINGS.to_owned(), why: format!("у игрока {} два героя, второй под номером {}", thing.player, id.0) });
            }
        }
        // somebody has written into the file by hand: a pair is one only when both say so
        let alone: Vec<Id> = things.iter().filter(|(id, t)| t.pair.is_some_and(|p| things.get(&p.with).and_then(|o| o.pair).is_none_or(|o| o.with != **id || o.by != p.by))).map(|(id, _)| *id).collect();
        for id in alone {
            things.entry(id).and_modify(|t| t.pair = None);
        }
        let mut relief = Relief::default();
        if folder.has(LAND) {
            folder.read::<Vec<Ground>>(LAND)?.iter().for_each(|ground| relief.put(ground.at, Some(&ground.square)));
        }
        let mut paint = Paint::default();
        if folder.has(PAINT) {
            let painted: Painted = folder.read(PAINT)?;
            painted.squares.iter().for_each(|square| paint.put(square.at, Some(&square.paint)));
            painted.textures.iter().for_each(|(place, texture)| drop(paint.swap(*place, Some(texture))));
        }
        let mut lines = BTreeMap::new();
        if folder.has(LINES) {
            lines.extend(folder.read::<Vec<Lined>>(LINES)?.into_iter().map(|one| (one.id, one.line)));
        }
        let mut areas = BTreeMap::new();
        if folder.has(AREAS) {
            areas.extend(folder.read::<Vec<Spread>>(AREAS)?.into_iter().map(|one| (one.id, one.area)));
        }
        let mut grown = BTreeMap::new();
        if !areas.is_empty() && folder.has(GROWN) {
            grown.extend(folder.read::<Vec<(Id, Id, Thing)>>(GROWN)?.into_iter().map(|(id, of, thing)| (id, (of, thing))));
        }
        let last = things.keys().next_back().max(lines.keys().next_back()).max(areas.keys().next_back()).map_or(0, |id| id.0);
        let mut project = Self::new(&map.name, &map.ground, map.middle);
        (project.symmetry, project.grid, project.light, project.fog, project.day, project.intro, project.rules, project.own) = (map.symmetry, map.grid, map.light, map.fog, map.day, map.intro, map.rules, map.own);
        if folder.has(PICTURES) {
            project.pictures = folder.read::<BTreeMap<String, crate::Picture>>(PICTURES)?.into_iter().take(crate::MOST_PICTURES).collect();
        }
        project.pattern = map.pattern.filter(|by| (0.25..=4.0).contains(&by.real()));
        (project.music, project.sounds, project.bounds, project.waves, project.script, project.backdrop) = (map.music, map.sounds, map.bounds, map.waves, map.script, map.backdrop);
        project.next_grown = grown.keys().next_back().map_or(project.next_grown, |id: &Id| id.0.saturating_add(1).max(project.next_grown));
        project.grown = grown;
        (project.relief, project.paint, project.lines, project.areas, project.things, project.next) = (relief, paint, lines, areas, things, map.next.max(last + 1).max(1));
        // the way back is worth something only when it leads to what is there; the map itself does not need it
        project.history = folder.read::<History>(HISTORY).ok().filter(|history| project.fits(history)).unwrap_or_default();
        Ok(project)
    }
    /// The maps in a folder of maps: each one's own folder, its name and the name of its ground.
    pub fn all_in(folder: &Path) -> Vec<(std::path::PathBuf, String, String)> {
        #[derive(Deserialize)]
        struct Name {
            name: String,
            ground: String,
        }
        let folders = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
        let mut all: Vec<_> = folders.filter_map(|path| read::<Name>(&path, MAP).ok().map(|is| (path, is.name, is.ground))).collect();
        all.sort_by(|a, b| a.1.cmp(&b.1));
        all
    }
    fn fits(&self, history: &History) -> bool {
        if history.done > history.steps.len() {
            return false;
        }
        let there = |things: &mut BTreeMap<Id, Thing>, id: Id, old: &Option<Thing>, new: &Option<Thing>| {
            let fits = things.get(&id) == old.as_ref();
            match new {
                Some(thing) => things.insert(id, thing.clone()),
                None => things.remove(&id),
            };
            fits
        };
        let (mut back, mut on) = (self.things.clone(), self.things.clone());
        let (done, undone) = history.steps.split_at(history.done);
        let lies = |relief: &mut Relief, patch: &Patch, back: bool| {
            let (old, new) = if back { (&patch.is, &patch.was) } else { (&patch.was, &patch.is) };
            let fits = relief.at(patch.at) == old.as_ref();
            relief.put(patch.at, new.as_ref());
            fits
        };
        let (mut before, mut after) = (self.relief.clone(), self.relief.clone());
        if !done.iter().rev().flat_map(|s| &s.land).all(|patch| lies(&mut before, patch, true)) || !undone.iter().flat_map(|s| &s.land).all(|patch| lies(&mut after, patch, false)) {
            return false;
        }
        let dyed = |paint: &mut Paint, dye: &Dye, back: bool| {
            let (old, new) = if back { (&dye.is, &dye.was) } else { (&dye.was, &dye.is) };
            let fits = paint.coat(dye.at) == old.as_ref();
            paint.put(dye.at, new.as_ref());
            fits
        };
        let swapped = |paint: &mut Paint, swap: &Swap, back: bool| {
            let (old, new) = if back { (&swap.is, &swap.was) } else { (&swap.was, &swap.is) };
            paint.swap(swap.place, new.as_ref()) == *old
        };
        let (mut before, mut after) = (self.paint.clone(), self.paint.clone());
        if !done.iter().rev().all(|s| s.paint.iter().all(|dye| dyed(&mut before, dye, true)) && s.swaps.iter().rev().all(|swap| swapped(&mut before, swap, true)))
            || !undone.iter().all(|s| s.paint.iter().all(|dye| dyed(&mut after, dye, false)) && s.swaps.iter().all(|swap| swapped(&mut after, swap, false)))
        {
            return false;
        }
        let bent = |lines: &mut BTreeMap<Id, Line>, bend: &Bend, back: bool| {
            let (old, new) = if back { (&bend.is, &bend.was) } else { (&bend.was, &bend.is) };
            let fits = lines.get(&bend.id) == old.as_ref();
            match new {
                Some(line) => lines.insert(bend.id, line.clone()),
                None => lines.remove(&bend.id),
            };
            fits
        };
        let (mut before, mut after) = (self.lines.clone(), self.lines.clone());
        if !done.iter().rev().flat_map(|s| s.lines.iter().rev()).all(|bend| bent(&mut before, bend, true)) || !undone.iter().flat_map(|s| &s.lines).all(|bend| bent(&mut after, bend, false)) {
            return false;
        }
        let made = |areas: &mut BTreeMap<Id, Area>, one: &Remade, back: bool| {
            let (old, new) = if back { (&one.is, &one.was) } else { (&one.was, &one.is) };
            let fits = areas.get(&one.id) == old.as_ref();
            match new {
                Some(area) => areas.insert(one.id, area.clone()),
                None => areas.remove(&one.id),
            };
            fits
        };
        let (mut before, mut after) = (self.areas.clone(), self.areas.clone());
        if !done.iter().rev().flat_map(|s| s.areas.iter().rev()).all(|one| made(&mut before, one, true)) || !undone.iter().flat_map(|s| &s.areas).all(|one| made(&mut after, one, false)) {
            return false;
        }
        done.iter().rev().flat_map(|s| s.changes.iter().rev()).all(|c| there(&mut back, c.id, &c.is, &c.was))
            && undone.iter().flat_map(|s| &s.changes).all(|c| there(&mut on, c.id, &c.was, &c.is))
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
