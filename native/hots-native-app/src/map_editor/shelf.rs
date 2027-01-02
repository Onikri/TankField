//! The user's maps on a shelf: the last one worked on is the first, each with its picture from above; a copy, putting away and back.
use super::{folder_of_maps, fresh, Editor};
use crate::egui::{self, ColorImage, TextureHandle, TextureOptions};
use hots_map_project::Project;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// So wide the pictures are, in pixels.
const WIDE: usize = 192;
/// Goes up when the pictures are drawn in another way: the kept ones are of no use then.
const DRAWN_BY: u32 = 2;
/// So many are drawn at a time.
const HANDS: usize = 3;

#[derive(Clone)]
pub(super) struct Card {
    pub folder: PathBuf,
    pub name: String,
    pub ground: String,
    pub changed: SystemTime,
    /// Of a map from nothing only: the grounds of the game's maps have no picture without the engine.
    pub picture: Option<TextureHandle>,
    /// In cells, and how many things stand there; known with the picture.
    pub size: Option<[i32; 2]>,
    pub things: Option<usize>,
}
struct Drawn {
    folder: PathBuf,
    size: Option<[i32; 2]>,
    things: usize,
    picture: Option<([usize; 2], Vec<u8>)>,
}
pub(super) struct Shelf {
    pub cards: Vec<Card>,
    told: Receiver<Drawn>,
}
/// Where the maps go that were put away: they are not deleted.
fn away() -> PathBuf {
    crate::portable_state_root().join("maps-away")
}
fn changed(folder: &Path) -> SystemTime {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    files.filter_map(|file| file.metadata().ok()?.modified().ok()).max().unwrap_or(SystemTime::UNIX_EPOCH)
}
/// The picture and the numbers of a map; those of one that has not changed since are taken from the last time.
fn drawn(folder: PathBuf) -> Option<Drawn> {
    let mut hash = DefaultHasher::new();
    (DRAWN_BY, WIDE, &folder, changed(&folder)).hash(&mut hash);
    let kept = crate::casc_cache_root().with_file_name("map-pictures").join(format!("{:016x}.bin", hash.finish()));
    if let Some(drawn) = std::fs::read(&kept).ok().and_then(|bytes| read(&folder, &bytes)) {
        return Some(drawn);
    }
    let mut project = Project::open(&folder).ok()?;
    let size = project.own.as_ref().map(|own| own.size);
    // the areas grow while the picture is drawn: the things are counted after it
    let picture = fresh::picture_of(&mut project, WIDE).map(|view| (view.size, view.pixels.into_flattened()));
    let drawn = Drawn { folder, size, things: project.all_things().count(), picture };
    // without the picture it is quick to find again
    if let (Some([wide, high]), Some((pixels, colors))) = (drawn.size, &drawn.picture) {
        let mut bytes: Vec<u8> = [wide as u32, high as u32, drawn.things as u32, pixels[0] as u32, pixels[1] as u32].iter().flat_map(|x| x.to_le_bytes()).collect();
        bytes.extend(colors);
        let _ = kept.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&kept, bytes);
    }
    Some(drawn)
}
fn read(folder: &Path, bytes: &[u8]) -> Option<Drawn> {
    let (head, colors) = bytes.split_at_checked(20)?;
    let [wide, high, things, across, down]: [u32; 5] = std::array::from_fn(|k| u32::from_le_bytes(head[4 * k..4 * k + 4].try_into().unwrap_or_default()));
    let pixels = [across as usize, down as usize];
    (pixels[0].checked_mul(pixels[1])?.checked_mul(3)? == colors.len()).then(|| Drawn { folder: folder.to_owned(), size: Some([wide as i32, high as i32]), things: things as usize, picture: Some((pixels, colors.to_vec())) })
}
/// A name in the folder that nothing has yet.
pub(super) fn free(folder: &Path, name: &str) -> PathBuf {
    std::iter::once(name.to_owned()).chain((2..).map(|k| format!("{name} {k}"))).map(|name| folder.join(name)).find(|path| !path.exists()).expect("numbers do not end")
}
impl Shelf {
    fn new(context: &egui::Context) -> Self {
        let mut cards: Vec<Card> = Project::all_in(&folder_of_maps()).into_iter().map(|(folder, name, ground)| Card { changed: changed(&folder), folder, name, ground, picture: None, size: None, things: None }).collect();
        cards.sort_by_key(|card| std::cmp::Reverse(card.changed));
        let (tell, told) = mpsc::channel();
        let (folders, context): (Vec<PathBuf>, _) = (cards.iter().map(|card| card.folder.clone()).collect(), context.clone());
        let queue = Arc::new(Mutex::new(folders.into_iter()));
        for _ in 0..HANDS {
            let (queue, tell, context) = (queue.clone(), tell.clone(), context.clone());
            std::thread::spawn(move || loop {
                let Some(folder) = queue.lock().ok().and_then(|mut queue| queue.next()) else { break };
                let Some(drawn) = drawn(folder) else { continue };
                if tell.send(drawn).is_err() {
                    break;
                }
                context.request_repaint();
            });
        }
        Self { cards, told }
    }
    /// Takes the pictures that are ready.
    pub fn update(&mut self, context: &egui::Context) {
        while let Ok(drawn) = self.told.try_recv() {
            if let Some(card) = self.cards.iter_mut().find(|card| card.folder == drawn.folder) {
                (card.size, card.things) = (drawn.size, Some(drawn.things));
                card.picture = drawn.picture.map(|(size, pixels)| context.load_texture("map on the shelf", ColorImage::from_rgb(size, &pixels), TextureOptions::LINEAR));
            }
        }
    }
}
/// How long ago, in words.
pub(super) fn ago(then: SystemTime) -> String {
    let minutes = SystemTime::now().duration_since(then).map_or(0, |since| since.as_secs() / 60);
    let of = |n: u64, [one, few, many]: [&str; 3]| {
        let word = match (n % 10, n % 100) {
            (1, k) if k != 11 => one,
            (2..=4, k) if !(12..=14).contains(&k) => few,
            _ => many,
        };
        format!("{n} {word} назад")
    };
    match minutes {
        0 => "только что".into(),
        1..=59 => of(minutes, ["минуту", "минуты", "минут"]),
        60..=1439 => of(minutes / 60, ["час", "часа", "часов"]),
        _ => of(minutes / 1440, ["день", "дня", "дней"]),
    }
}
impl Editor {
    pub(super) fn look_for_maps(&mut self, context: &egui::Context) {
        self.write_now();
        self.maps = Some(Shelf::new(context));
    }
    /// Another map of the same, beside it.
    pub(super) fn copy_map(&mut self, context: &egui::Context, folder: &Path) {
        let done = Project::open(folder).map_err(|why| why.to_string()).and_then(|mut project| {
            project.name = format!("{} копия", project.name);
            let plain = folder.file_name().map_or("Карта".into(), |name| name.to_string_lossy());
            project.save(&free(&folder_of_maps(), &format!("{plain} копия"))).map_err(|why| why.to_string())
        });
        match done {
            Ok(()) => self.look_for_maps(context),
            Err(why) => self.say(why),
        }
    }
    /// Off the shelf; `bring_back` puts the last one back. The one that is open stays.
    pub(super) fn put_away(&mut self, context: &egui::Context, folder: &Path) {
        if self.folder.as_deref() == Some(folder) {
            return self.say("Эта карта открыта. Сначала откройте другую");
        }
        let name = folder.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let to = free(&away(), &name);
        match std::fs::create_dir_all(away()).and_then(|()| std::fs::rename(folder, &to)) {
            Ok(()) => {
                self.gone = Some((to, folder.to_owned()));
                self.look_for_maps(context);
            }
            Err(why) => self.say(format!("Не удалось убрать карту: {why}")),
        }
    }
    pub(super) fn bring_back(&mut self, context: &egui::Context) {
        let Some((from, to)) = self.gone.take() else { return };
        let name = to.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        match std::fs::rename(&from, free(&folder_of_maps(), &name)) {
            Ok(()) => self.look_for_maps(context),
            Err(why) => {
                self.say(format!("Не удалось вернуть карту: {why}"));
                self.gone = Some((from, to));
            }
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
