//! A picture of the user's own as a texture of the ground. It goes with the map: a friend and the pupils of a room get it too.
use super::painting::{Pixels, PICTURE};
use super::Editor;
use crate::animations::dialog;
use crate::egui::{self, ColorImage, TextureHandle, TextureOptions};
use hots_formats::{mpq_write::Member, own_ground};
use hots_map_project::{Picture, Project, LONGEST_PICTURE, MOST_PICTURES};
use image::{imageops::FilterType, RgbImage};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{mpsc::Receiver, Arc};

const SIDE: u32 = own_ground::SIDE as u32;

#[derive(Default)]
pub(super) struct OwnGround {
    /// The place in the map's list, and what is chosen for it.
    chosen: Option<(u8, Receiver<Vec<PathBuf>>)>,
    shown: HashMap<String, Option<(Pixels, TextureHandle)>>,
}
pub(super) fn is_own(name: &str) -> bool {
    name.starts_with(own_ground::PREFIX)
}
fn read(bytes: &[u8]) -> Result<RgbImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|why| why.to_string())?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(8192), Some(8192));
    reader.limits(limits);
    Ok(reader.decode().map_err(|why| why.to_string())?.to_rgb8())
}
/// The middle square of it, as large as the game's textures are, as well as fits into the map's files.
fn made(picture: &RgbImage) -> Result<Vec<u8>, String> {
    let side = picture.width().min(picture.height());
    let square = image::imageops::crop_imm(picture, (picture.width() - side) / 2, (picture.height() - side) / 2, side, side).to_image();
    let square = image::imageops::resize(&square, SIDE, SIDE, FilterType::CatmullRom);
    for quality in [92, 85, 75, 60, 40, 20] {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(&square).map_err(|why| why.to_string())?;
        if bytes.len() <= LONGEST_PICTURE {
            return Ok(bytes);
        }
    }
    Err("она слишком пёстрая".to_owned())
}
/// The files that go into the map with the pictures it uses.
pub(super) fn members_of(project: &Project) -> Result<Vec<Member>, String> {
    let mut all = Vec::new();
    for name in project.paint().textures().values().filter(|name| is_own(name)).collect::<BTreeSet<_>>() {
        let picture = project.pictures.get(name).ok_or("своей картинки земли нет среди файлов карты")?;
        let picture = read(&picture.0)?;
        if picture.dimensions() != (SIDE, SIDE) {
            return Err("своя картинка земли не той величины".to_owned());
        }
        let pixels: Vec<[u8; 3]> = picture.pixels().map(|pixel| pixel.0).collect();
        all.extend(own_ground::members(name, &pixels)?);
    }
    Ok(all)
}

impl Editor {
    pub(super) fn ask_for_a_ground(&mut self, place: u8) {
        self.own_ground.chosen = Some((place, dialog::choose("Своя картинка земли", "Картинки", "*.png;*.jpg;*.jpeg;*.webp")));
    }
    pub(super) fn go_on_with_own_grounds(&mut self, context: &egui::Context) {
        self.show_own_grounds(context);
        let Some((place, mut from)) = self.own_ground.chosen.take().map(|(place, from)| (place, Some(from))) else { return };
        let path = super::passing::come(&mut from);
        self.own_ground.chosen = from.map(|from| (place, from));
        if let Some(Err(why)) = path.map(|path| self.put_a_ground(place, &path)) {
            self.say(format!("Не удалось взять картинку: {why}"));
        }
    }
    pub(super) fn put_a_ground(&mut self, place: u8, path: &Path) -> Result<(), String> {
        if std::fs::metadata(path).map_err(|why| why.to_string())?.len() > 64 << 20 {
            return Err("файл слишком велик".to_owned());
        }
        let bytes = made(&read(&std::fs::read(path).map_err(|why| why.to_string())?)?)?;
        // the same picture has the same name everywhere
        let sum = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3));
        let name = format!("{}{sum:016x}", own_ground::PREFIX);
        let used: BTreeSet<String> = self.project.paint().textures().iter().filter(|(at, _)| **at != place).map(|(_, name)| name.clone()).collect();
        if !self.project.pictures.contains_key(&name) && self.project.pictures.len() >= MOST_PICTURES {
            let free = self.project.pictures.keys().find(|name| !used.contains(*name)).cloned();
            self.project.pictures.remove(&free.ok_or_else(|| format!("на карте может быть не больше {MOST_PICTURES} своих картинок земли"))?);
        }
        self.project.pictures.insert(name.clone(), Picture(Arc::new(bytes)));
        self.swap_texture(place, Some(&name));
        Ok(())
    }
    /// The small pictures the panel and the draft show.
    fn show_own_grounds(&mut self, context: &egui::Context) {
        for name in self.project.paint().textures().values().filter(|name| is_own(name)) {
            if self.own_ground.shown.contains_key(name) {
                continue;
            }
            let small = self.project.pictures.get(name).and_then(|picture| read(&picture.0).ok()).map(|picture| {
                let small = image::imageops::resize(&picture, PICTURE as u32, PICTURE as u32, FilterType::Triangle);
                let pixels: Vec<[u8; 3]> = small.pixels().map(|pixel| pixel.0).collect();
                let image = ColorImage::from_rgb([PICTURE, PICTURE], pixels.as_flattened());
                (Arc::new(pixels), context.load_texture("own ground", image, TextureOptions::LINEAR))
            });
            self.own_ground.shown.insert(name.clone(), small);
        }
    }
    /// None: not yet; Some(None): it cannot be read.
    pub(super) fn own_picture(&self, name: &str) -> Option<Option<(Pixels, TextureHandle)>> {
        self.own_ground.shown.get(name).cloned()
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
