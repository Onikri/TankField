//! The studio owns its device and all disk I/O. Only a small finished image
//! crosses to egui, and only the rows on screen ask for one.
use crate::egui::{self, ColorImage, TextureHandle};
use hots_map_catalog::{preview::Studio, Catalog, Variant};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{Duration, Instant};

const LIMIT: u64 = 150_000_000;
use hots_map_catalog::preview::LIVE_SIZE;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Key {
    model: u64,
    live: bool,
}

struct Job {
    key: Key,
    path: String,
    /// The turn of a model, or the seconds an effect has been playing.
    at: f32,
    is_effect: bool,
}

struct Cache {
    folder: PathBuf,
    bytes: u64,
    files: std::collections::VecDeque<(PathBuf, u64)>,
}

impl Cache {
    fn open(folder: PathBuf) -> Self {
        let _ = fs::create_dir_all(&folder);
        let mut files: Vec<_> = fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|file| {
                let path = file.path();
                let meta = file.metadata().ok()?;
                (meta.is_file() && path.extension()?.to_str()? == "png").then_some((
                    meta.modified().ok()?,
                    path,
                    meta.len(),
                ))
            })
            .collect();
        files.sort_by_key(|file| file.0);
        let bytes = files.iter().map(|file| file.2).sum();
        let mut cache = Self {
            folder,
            bytes,
            files: files
                .into_iter()
                .map(|(_, path, len)| (path, len))
                .collect(),
        };
        cache.room(0);
        cache
    }

    fn room(&mut self, needed: u64) -> bool {
        while self.bytes + needed > LIMIT {
            let Some((path, len)) = self.files.pop_front() else {
                return false;
            };
            if fs::remove_file(path).is_ok() {
                self.bytes -= len;
            }
        }
        true
    }

    fn save(&mut self, path: &Path, image: &image::RgbaImage) {
        let mut data = std::io::Cursor::new(Vec::new());
        if image.write_to(&mut data, image::ImageFormat::Png).is_err() {
            return;
        }
        let bytes = data.get_ref().len() as u64;
        if self.room(bytes) && fs::write(path, data.get_ref()).is_ok() {
            self.bytes += bytes;
            self.files.push_back((path.to_owned(), bytes));
        }
    }
}

pub struct Pictures {
    ask: SyncSender<Job>,
    motion: SyncSender<Job>,
    ready: Receiver<(Key, Option<ColorImage>)>,
    pending: HashSet<Key>,
    textures: HashMap<Key, (TextureHandle, Instant)>,
    failed: HashSet<Key>,
}

impl Pictures {
    pub fn start(catalog: &Catalog, context: egui::Context) -> Self {
        let (ask, jobs) = mpsc::sync_channel::<Job>(8);
        let (send, ready) = mpsc::sync_channel(4);
        let (motion, moving) = mpsc::sync_channel::<Job>(2);
        let folder = catalog.folder.join("pictures");
        let log = catalog.folder.join("preview-errors.txt");
        std::thread::spawn(move || {
            let mut cache = Cache::open(folder);
            let mut studio = None;

            loop {
                let job = match moving.try_recv() {
                    Ok(job) => job,
                    Err(_) => match jobs.recv_timeout(Duration::from_millis(5)) {
                        Ok(job) => job,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    },
                };
                let key = job.key;
                let path = cache.folder.join(format!(
                    "{}-{:016x}.png",
                    if job.is_effect { "fx1" } else { "v2" },
                    key.model
                ));
                let result = if let Some(pixels) =
                    (!key.live).then(|| image::open(&path).ok()).flatten()
                {
                    Ok(pixels.to_rgba8())
                } else {
                    let studio = studio.get_or_insert_with(|| {
                        let game = hots_game_data::discover_installation()
                            .map_err(|why| why.to_string())?;
                        Studio::new(&game, &crate::casc_cache_root())
                    });
                    match studio {
                        Ok(studio) => {
                            let size = if key.live { LIVE_SIZE } else { 144 };
                            let drawn = if job.is_effect {
                                studio.effect(&job.path, job.at, size)
                            } else {
                                // waves and the like have cards only, whatever section they are in
                                studio.render(&job.path, job.at, size).or_else(|why| {
                                    studio
                                        .effect(&job.path, job.at, size)
                                        .map_err(|also| format!("{why}; {also}"))
                                })
                            };
                            drawn.inspect(|pixels| {
                                if !key.live {
                                    cache.save(&path, pixels);
                                }
                            })
                        }
                        Err(why) => Err(why.clone()),
                    }
                };
                let pixels = match result {
                    Ok(pixels) => Some(ColorImage::from_rgba_unmultiplied(
                        [pixels.width() as usize, pixels.height() as usize],
                        pixels.as_raw(),
                    )),
                    Err(why) => {
                        if let Ok(mut file) =
                            fs::OpenOptions::new().create(true).append(true).open(&log)
                        {
                            let _ = writeln!(file, "{}: {why}", job.path);
                        }
                        None
                    }
                };
                if send.send((key, pixels)).is_err() {
                    break;
                }
                context.request_repaint();
            }
        });
        Self {
            ask,
            motion,
            ready,
            pending: HashSet::new(),
            textures: HashMap::new(),
            failed: HashSet::new(),
        }
    }

    pub fn update(&mut self, context: &egui::Context) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_micros(1100) {
            let Ok((key, image)) = self.ready.try_recv() else {
                break;
            };
            self.pending.remove(&key);
            if let Some(image) = image {
                if let Some((texture, time)) = self.textures.get_mut(&key) {
                    texture.set(image, egui::TextureOptions::LINEAR);
                    *time = Instant::now();
                    continue;
                }
                let texture =
                    context.load_texture("map catalog", image, egui::TextureOptions::LINEAR);
                self.textures.insert(key, (texture, Instant::now()));
                if self.textures.len() > 160 {
                    if let Some(old) = self
                        .textures
                        .iter()
                        .min_by_key(|(_, (_, time))| time)
                        .map(|(key, _)| *key)
                    {
                        self.textures.remove(&old);
                    }
                }
            } else {
                self.failed.insert(key);
            }
        }
    }

    /// A model from the side, or turned by so much.
    pub fn get(&mut self, model: &Variant, angle: Option<f32>) -> Option<egui::TextureId> {
        self.ask(model, angle, angle.unwrap_or(0.79), false)
    }

    /// An effect at its best moment, or so many seconds after it.
    pub fn effect(&mut self, model: &Variant, seconds: Option<f32>) -> Option<egui::TextureId> {
        self.ask(model, seconds, seconds.unwrap_or(0.), true)
    }

    fn ask(
        &mut self,
        model: &Variant,
        live: Option<f32>,
        at: f32,
        is_effect: bool,
    ) -> Option<egui::TextureId> {
        if model.path.is_empty() {
            return None; // what bars the way has no picture
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        model.path.hash(&mut hash);
        let key = Key {
            model: hash.finish(),
            live: live.is_some(),
        };
        let queue = if key.live { &self.motion } else { &self.ask };
        let mut current = None;
        if let Some((texture, time)) = self.textures.get_mut(&key) {
            *time = Instant::now();
            current = Some(texture.id());
        }
        if (key.live || current.is_none())
            && !self.pending.contains(&key)
            && !self.failed.contains(&key)
            && queue
                .try_send(Job {
                    key,
                    path: model.path.clone(),
                    at,
                    is_effect,
                })
                .is_ok()
        {
            self.pending.insert(key);
        }
        current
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
