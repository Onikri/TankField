//! What is used again and again, each in a file of its own beside the maps: groups of things, and areas as the user has tuned them.
use crate::{
    area::Area,
    file::{read, write, Trouble, VERSION},
    pick::Clip,
    place::{At, Symmetry},
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prefab {
    version: u32,
    pub name: String,
    pub things: Clip,
}
impl Prefab {
    pub fn new(name: &str, things: Clip) -> Self {
        Self { version: VERSION, name: name.trim().to_owned(), things }
    }
    /// Into the folder of them all; another one of the same name stays.
    pub fn save(&self, folder: &Path) -> Result<PathBuf, Trouble> {
        let name = free(folder, &self.name, "Заготовка")?;
        write(folder, &name, self)?;
        Ok(folder.join(name))
    }
    pub fn open(path: &Path) -> Result<Self, Trouble> {
        let (folder, name) = path.parent().zip(path.file_name()).ok_or(Trouble::NotThere)?;
        let prefab: Self = read(folder, &name.to_string_lossy())?;
        if prefab.version > VERSION { Err(Trouble::Newer(prefab.version)) } else { Ok(prefab) }
    }
    /// By their names; what cannot be read is left out.
    pub fn all_in(folder: &Path) -> Vec<(PathBuf, Self)> {
        let mut all: Vec<_> = files(folder).filter_map(|path| Self::open(&path).ok().map(|prefab| (path, prefab))).collect();
        all.sort_by_key(|(_, prefab)| prefab.name.to_lowercase());
        all
    }
}

/// An area as the user has tuned it, to be drawn again somewhere else: without its outline, its place and its chance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnArea {
    version: u32,
    pub name: String,
    pub area: Area,
}
impl OwnArea {
    pub fn new(name: &str, area: &Area) -> Self {
        Self { version: VERSION, name: name.trim().to_owned(), area: Area { points: Vec::new(), seed: 0, origin: At::default(), symmetry: Symmetry::None, ..area.clone() } }
    }
    /// The same with the outline, the place and the chance of another one.
    pub fn over(&self, old: &Area) -> Area {
        Area { points: old.points.clone(), is_bent: old.is_bent, seed: old.seed, origin: old.origin, symmetry: old.symmetry, ..self.area.clone() }
    }
    pub fn save(&self, folder: &Path) -> Result<PathBuf, Trouble> {
        let name = free(folder, &self.name, "Область")?;
        write(folder, &name, self)?;
        Ok(folder.join(name))
    }
    pub fn all_in(folder: &Path) -> Vec<(PathBuf, Self)> {
        let one = |path: PathBuf| {
            let own: Self = read(folder, &path.file_name()?.to_string_lossy()).ok()?;
            (own.version <= VERSION).then_some((path, own))
        };
        let mut all: Vec<_> = files(folder).filter_map(one).collect();
        all.sort_by_key(|(_, own)| own.name.to_lowercase());
        all
    }
}
/// The folder is there after it, and the name is of no file in it.
fn free(folder: &Path, name: &str, else_: &str) -> Result<String, Trouble> {
    std::fs::create_dir_all(folder).map_err(|why| Trouble::Disk(why.to_string()))?;
    let plain: String = name.chars().filter(|c| !"\\/:*?\"<>|.".contains(*c) && !c.is_control()).take(60).collect();
    let plain = if plain.trim().is_empty() { else_ } else { plain.trim() };
    Ok(std::iter::once(format!("{plain}.json")).chain((2..).map(|k| format!("{plain} {k}.json"))).find(|name| !folder.join(name).exists()).unwrap_or_default())
}
fn files(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|end| end == "json"))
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
