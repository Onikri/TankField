//! A map in one file: for a friend, for another computer. It holds what the map's own files hold, nothing of the game.
use super::{folder_of_maps, shelf::free, Editor};
use crate::animations::dialog;
use crate::engine_view::Engine;
use hots_map_project::Project;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

pub(super) const ENDING: &str = "tfmap";
const KINDS: &str = "Карты Tank Field";
/// No map is so large: whatever else has this ending is not read.
const LARGEST: u64 = 64 << 20;

#[derive(Default)]
pub(super) struct Passing {
    to: Option<Receiver<Vec<PathBuf>>>,
    from: Option<Receiver<Vec<PathBuf>>>,
}
fn plain(name: &str) -> String {
    let name: String = name.chars().filter(|c| !"\\/:*?\"<>|.".contains(*c) && !c.is_control()).collect();
    if name.trim().is_empty() { "Карта".to_owned() } else { name.trim().to_owned() }
}
pub(super) fn come(from: &mut Option<Receiver<Vec<PathBuf>>>) -> Option<PathBuf> {
    match from.as_ref()?.try_recv() {
        Ok(chosen) => {
            *from = None;
            chosen.into_iter().next()
        }
        Err(TryRecvError::Disconnected) => {
            *from = None;
            None
        }
        Err(TryRecvError::Empty) => None,
    }
}
impl Editor {
    pub(super) fn ask_where_to_pass(&mut self) {
        self.passing.to = Some(dialog::place_for("Сохранить карту файлом", KINDS, ENDING, &plain(&self.project.name)));
    }
    pub(super) fn ask_what_to_take(&mut self) {
        self.passing.from = Some(dialog::choose("Открыть файл карты", KINDS, &format!("*.{ENDING}")));
    }
    pub(super) fn go_on_with_the_passing(&mut self, ui: &crate::egui::Ui, engine: &mut Engine) {
        if let Some(path) = come(&mut self.passing.to) {
            self.pass(&path);
        }
        let dropped = ui.input(|input| input.raw.dropped_files.iter().filter_map(|file| file.path.clone()).find(|path| path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(ENDING))));
        if let Some(path) = come(&mut self.passing.from).or(dropped) {
            self.take_from(engine, &path);
        }
    }
    pub(super) fn pass(&mut self, path: &Path) {
        let mut passed = self.project.clone();
        passed.backdrop = None;
        let written = passed.packed().map_err(|why| why.to_string()).and_then(|bytes| std::fs::write(path, bytes).map_err(|why| why.to_string()));
        match written {
            Ok(()) => {
                let without = if self.project.backdrop.is_some() { ". Картинка-подложка остаётся только у вас" } else { "" };
                self.say(format!("Карта сохранена в «{}»{without}", path.file_name().unwrap_or_default().to_string_lossy()));
            }
            Err(why) => self.say(format!("Не удалось сохранить файл: {why}")),
        }
    }
    /// It becomes one of the user's own maps.
    pub(super) fn take_from(&mut self, engine: &mut Engine, path: &Path) {
        let size = std::fs::metadata(path).map_or(0, |file| file.len());
        let read = if size > LARGEST { Err("это не карта".to_owned()) } else { std::fs::read(path).map_err(|why| why.to_string()) };
        let project = read.and_then(|bytes| Project::unpacked(&bytes).map_err(|why| why.to_string()));
        let kept = project.and_then(|mut project| {
            // a picture to draw after stays with whoever has it
            project.backdrop = None;
            let folder = free(&folder_of_maps(), &plain(&project.name));
            project.save(&folder).map(|()| folder).map_err(|why| why.to_string())
        });
        match kept {
            Ok(folder) => {
                self.backdrop.is_open = false;
                self.open(engine, folder);
            }
            Err(why) => self.say(format!("Не удалось открыть файл: {why}")),
        }
    }
    /// `engine editor pass PATH`, `engine editor receive PATH`
    pub(super) fn passed_told(&mut self, engine: &mut Engine, is_out: bool, path: &str) {
        if is_out { self.pass(Path::new(path)) } else { self.take_from(engine, Path::new(path)) }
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
