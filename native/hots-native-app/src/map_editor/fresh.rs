//! A new map from nothing: its size, its ground and what it is grown over with are chosen by a picture from above, drawn as one chooses.
use super::Editor;
use crate::egui::{self, ColorImage, TextureHandle, TextureOptions};
use crate::engine_view::Engine;
use hots_map_project::{fresh, landscape, minimap, view, Family, Fixed, Kinds, Make, Project, Symmetry, View, Wanted, FAMILIES};
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Mutex;

/// So wide the picture is, in pixels.
const WIDE: usize = 640;

struct Told {
    of: Wanted,
    picture: Result<View, String>,
}
#[derive(Default)]
pub(super) struct Fresh {
    /// The dialogue is on the screen (fresh_panel.rs).
    pub is_open: bool,
    /// What the user has chosen by now.
    pub wanted: Wanted,
    asks: Option<Sender<Wanted>>,
    told: Option<Receiver<Told>>,
    asked: Option<Wanted>,
    picture: Option<(Wanted, TextureHandle, usize)>,
    pub trouble: Option<String>,
}
impl Fresh {
    pub fn open(&mut self) {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.subsec_nanos());
        self.wanted.seed = nanos >> 7;
        (self.is_open, self.trouble) = (true, None);
    }
    /// Another map of the same wishes.
    pub fn another(&mut self) {
        self.wanted.seed = self.wanted.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    }
    /// The map as it would be: the last picture that is ready, whether it is of what is chosen now, and how many things stand there.
    pub fn picture(&mut self, context: &egui::Context) -> Option<(&TextureHandle, bool, usize)> {
        let (asks, told) = match (&self.asks, &self.told) {
            (Some(asks), Some(told)) => (asks, told),
            _ => {
                let ((asks, asked), (tell, told), context) = (mpsc::channel::<Wanted>(), mpsc::channel(), context.clone());
                std::thread::spawn(move || {
                    while let Ok(mut of) = asked.recv() {
                        // only the last wish counts
                        while let Ok(newer) = asked.try_recv() {
                            of = newer;
                        }
                        let picture = draw(&of);
                        if tell.send(Told { of, picture }).is_err() {
                            break;
                        }
                        context.request_repaint();
                    }
                });
                (&*self.asks.insert(asks), &*self.told.insert(told))
            }
        };
        if self.asked.as_ref() != Some(&self.wanted) {
            let _ = asks.send(self.wanted.clone());
            self.asked = Some(self.wanted.clone());
        }
        match told.try_recv() {
            Ok(Told { of, picture: Ok(view) }) => {
                let pixels: Vec<u8> = view.pixels.into_flattened();
                let texture = context.load_texture("fresh map", ColorImage::from_rgb(view.size, &pixels), TextureOptions::LINEAR);
                (self.picture, self.trouble) = (Some((of, texture, view.things)), None);
            }
            Ok(Told { picture: Err(why), .. }) => self.trouble = Some(why),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => {}
        }
        // the name is on no picture
        let is_same = |of: &Wanted| Wanted { name: String::new(), ..of.clone() } == Wanted { name: String::new(), ..self.wanted.clone() };
        self.picture.as_ref().map(|(of, texture, things)| (texture, is_same(of), *things))
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"open": self.is_open, "drawn": self.picture.as_ref().map(|picture| picture.2), "trouble": self.trouble, "wanted": format!("{:?}", self.wanted)})
    }
}
/// Those the user has put into the places of the set's own ones (`Project::swap`); one that is not found stays grey.
fn tones_of_the_swapped(project: &Project) {
    let is_new = |name: &&String| TONES.lock().is_ok_and(|tones| !tones.contains_key(*name));
    let new: Vec<&String> = project.paint().textures().values().filter(is_new).collect();
    if new.is_empty() {
        return;
    }
    let all = || -> Result<(), String> {
        let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
        let mut storage = hots_map_catalog::open(&game, &crate::casc_cache_root())?;
        let grounds = hots_map_catalog::grounds::read(&mut storage)?;
        for name in new {
            if let Some(ground) = grounds.iter().find(|ground| ground.name.eq_ignore_ascii_case(name)) {
                let color = color_of(&storage, &ground.picture)?;
                TONES.lock().map_err(|why| why.to_string())?.insert(name.clone(), color);
            }
        }
        Ok(())
    };
    if let Err(why) = all() {
        println!("the colors of the ground: {why}");
    }
}
fn color_of(storage: &hots_game_data::CascAssetStorage, picture: &str) -> Result<[u8; 3], String> {
    let pixels = hots_map_catalog::grounds::picture(storage, picture, 16)?;
    let sum = pixels.iter().fold([0u32; 3], |sum, pixel| std::array::from_fn(|k| sum[k] + u32::from(pixel[k])));
    // the files are dark: the game's lamps are brighter than white
    Ok(sum.map(|c| (c as f32 / pixels.len() as f32 * 1.7).min(255.0) as u8))
}
/// The colors of a set's textures from far.
static TONES: Mutex<BTreeMap<String, [u8; 3]>> = Mutex::new(BTreeMap::new());
fn tone(name: &str) -> [u8; 3] {
    TONES.lock().ok().and_then(|tones| tones.get(name).copied()).unwrap_or([90, 90, 90])
}
fn tones_of(name: &str) -> Result<&'static hots_map_catalog::grounds::Set, String> {
    let set = crate::engine_training::sets_of_textures()?.iter().find(|set| set.name == name).ok_or("такого набора земли нет в установленной игре")?;
    let mut tones = TONES.lock().map_err(|why| why.to_string())?;
    if !tones.contains_key(&set.textures[0]) {
        let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
        let storage = hots_map_catalog::open(&game, &crate::casc_cache_root())?;
        for (name, picture) in set.textures.iter().zip(&set.pictures) {
            tones.insert(name.clone(), color_of(&storage, picture)?);
        }
    }
    Ok(set)
}
fn draw(wanted: &Wanted) -> Result<View, String> {
    let set = tones_of(Family::of(wanted.family).set)?;
    let kinds = Kinds::default();
    let mut project = fresh(wanted, &kinds);
    landscape(&mut project, wanted, &set.textures);
    view(&mut project, &kinds, &set.textures, &tone, WIDE).ok_or_else(|| "картинка не получилась".to_owned())
}
/// A map of one's own from above, so wide.
pub(super) fn picture_of(project: &mut Project, wide: usize) -> Option<View> {
    let set = tones_of(&project.own.as_ref()?.set).ok()?;
    tones_of_the_swapped(project);
    view(project, &Kinds::default(), &set.textures, &tone, wide)
}
/// The picture of `minimap_of` in a word: the trees and houses are in it too, so it is another one after changes that leave the ground as it was.
pub(super) fn sum_of(picture: &Option<([u32; 2], Vec<[u8; 3]>)>) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    picture.hash(&mut hasher);
    hasher.finish()
}
/// The minimap of a map of one's own: so many pixels a side, and they.
pub(super) fn minimap_of(project: &Project) -> Option<([u32; 2], Vec<[u8; 3]>)> {
    let set = tones_of(&project.own.as_ref()?.set).ok()?;
    tones_of_the_swapped(project);
    let view = minimap(&mut project.clone(), &Kinds::default(), &set.textures, &tone, hots_formats::arena::PIXELS)?;
    Some((view.size.map(|side| side as u32), view.pixels))
}

impl Editor {
    /// The map that is chosen is made and opened in the place of this one, which is written down before.
    pub(super) fn make_it(&mut self, engine: &mut Engine) {
        let mut wanted = self.fresh.wanted.clone();
        if wanted.name.trim().is_empty() {
            wanted.name = super::NEW.to_owned();
        }
        let kinds = self.book.as_ref().map_or_else(Kinds::default, |book| book.kinds.clone());
        let mut project = fresh(&wanted, &kinds);
        match tones_of(Family::of(wanted.family).set) {
            Ok(set) => landscape(&mut project, &wanted, &set.textures),
            Err(why) => self.say(why),
        }
        self.take(project, None);
        self.fresh.is_open = false;
        self.touched();
        self.on = true;
        self.maps = None;
        self.build_the_ground(engine);
    }
    /// `engine editor fresh open | make | family F | size W H | seed N | lanes N | camps N | villages N | towns | river | bare | hills N | rain N | dress |
    /// make ridges | symmetry left_right`
    pub(super) fn fresh_told(&mut self, engine: &mut Engine, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let number = |k: usize| words.get(k).and_then(|word| word.parse::<i32>().ok()).ok_or("a number");
        let wanted = &mut self.fresh.wanted;
        match words[..] {
            ["open"] => self.fresh.open(),
            ["close"] => self.fresh.is_open = false,
            ["make"] => self.make_it(engine),
            ["family", key] => *wanted = wanted.clone().with_family(FAMILIES.iter().find(|family| family.key == key).ok_or("which family?")?.key),
            ["size", ..] => wanted.size = [number(1)?, number(2)?],
            ["seed", ..] => wanted.seed = number(1)? as u32,
            ["lanes", ..] => wanted.lanes = number(1)? as u8,
            ["camps", ..] => wanted.camps = number(1)? as u8,
            ["villages", ..] => wanted.villages = number(1)? as u8,
            ["towns"] => wanted.towns = true,
            ["river"] => wanted.is_river = true,
            ["hills", height] => wanted.hills = Fixed::of(height.parse().map_err(|_| "a number")?),
            ["rain", much] => wanted.rain = Fixed::of(much.parse().map_err(|_| "a number")?),
            ["make", shape] => wanted.make = *Make::ALL.iter().find(|make| format!("{make:?}").eq_ignore_ascii_case(shape)).ok_or("hills, ridges, dunes, terraces, canyons")?,
            ["dress"] => wanted.is_dressed = true,
            ["bare"] => *wanted = wanted.clone().bare(),
            ["symmetry", how] => wanted.symmetry = match how { "turn" => Symmetry::Turn, "left_right" => Symmetry::LeftRight, _ => Symmetry::None },
            ["name", ..] => wanted.name = rest.split_once(' ').map_or(String::new(), |name| name.1.to_owned()),
            _ => return Err("fresh what?".into()),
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
