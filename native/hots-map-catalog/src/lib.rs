//! Placeable objects from the installed game, independent of the running match.
mod connections;
mod data;
mod loan;
mod names;
mod shape;
pub use loan::Loan;
pub use shape::Shape;
pub use names::{BUSHES, EFFECTS};
pub mod grounds;
pub mod waters;

use data::Data;
use engine_assets::{MapActorInstance, MapActorKind};
use hots_game_data::{CascAssetStorage, GameInstall};
use hots_render::M3Asset;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

const VERSION: u32 = 14;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Kind {
    Building,
    Troop,
    Creature,
    Hero,
    Decor,
    Unit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Variant {
    pub number: u16,
    pub path: String,
    pub bounds: Option<[[f32; 3]; 2]>,
    pub ends: Option<hots_map_project::joints::Ends>,
    pub radius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meets: Vec<Meet>,
}
/// Another decoration that stands to this one just so on the game's own maps, again and again: all of a scale of one and for a facing of 0°.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meet {
    pub name: String,
    pub number: u16,
    pub at: [f32; 2],
    pub up: f32,
    pub turn: f32,
    pub times: u16,
}

impl Variant {
    pub fn size(&self) -> Option<[f32; 3]> {
        self.bounds
            .map(|[lo, hi]| std::array::from_fn(|i| hi[i] - lo[i]))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub label: String,
    pub section: String,
    pub theme: String,
    pub search: String,
    pub model: String,
    pub variants: Vec<Variant>,
    pub scale: [f32; 3],
    pub radius: Option<f32>,
    /// Occupied cell centers in half cells, as in the map project.
    pub cells: Vec<[i32; 2]>,
    pub set: Option<String>,
    /// It takes its ground and has no picture in a match: what bars the way. It is known by the model the data gives the game's own
    /// editor (`EditorModel`); that one is the makers' test cube, so its variant has no path and the card shows a sign.
    pub unseen: bool,
    /// Who stands in it is not seen from outside: the game's tall grass (`ShrubVision` of its footprint).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hides: bool,
    /// It is of another battleground of the game: a map of one's own has it (`Loan`), the game's maps do not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lent: bool,
    /// The game's own mark of what only helps to build a map (`_EditorHelper`): shown on request.
    pub helper: bool,
    pub step: Option<f64>,
    pub translated: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Counts {
    pub found: usize,
    pub shown: usize,
    pub no_model: usize,
    pub no_name: usize,
    pub templates: usize,
    pub missiles: usize,
    pub invisible: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Catalog {
    pub build: String,
    pub folder: PathBuf,
    pub entries: Vec<Entry>,
    pub counts: BTreeMap<Kind, Counts>,
    pub issues: Vec<String>,
    pub loan: Loan,
    version: u32,
}

pub fn open(game: &GameInstall, cache: &Path) -> Result<CascAssetStorage, String> {
    CascAssetStorage::open(game.root(), &game.build().build_key, cache)
        .map_err(|why| why.to_string())
}

pub fn load(game: &GameInstall, state: &Path, casc_cache: &Path) -> Result<Catalog, String> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|broken| broken.into_inner());
    let build = &game.build().build_key;
    let folder = state.join("cache/map-catalog").join(build);
    let path = folder.join("index.json");
    if let Ok(bytes) = fs::read(&path) {
        if let Ok(mut catalog) = serde_json::from_slice::<Catalog>(&bytes) {
            if catalog.build == *build && catalog.version == VERSION {
                catalog.folder = folder;
                return Ok(catalog);
            }
        }
    }
    let mut storage = open(game, casc_cache)?;
    let mut catalog = build_index(&mut storage, folder.clone())?;
    // the game's own maps, where they are on this computer; they are looked at and nothing of them is kept
    let folder_of_maps = hots_game_data::stormmap::workspace_maps().filter(|path| path.is_dir()).unwrap_or_else(|| game.root().join("Maps"));
    let mut maps: Vec<PathBuf> = fs::read_dir(folder_of_maps).into_iter().flatten().flatten().map(|file| file.path()).filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("stormmap"))).collect();
    if maps.is_empty() {
        maps = hots_game_data::map_cache::all().collect();
    }
    maps.sort();
    connections::measure(&storage, &mut catalog.entries, &maps, &mut catalog.issues);
    fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
    let temp = folder.join(format!("index-{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(&catalog).map_err(|why| why.to_string())?;
    fs::write(&temp, bytes)
        .and_then(|_| fs::rename(&temp, path))
        .map_err(|why| why.to_string())?;
    Ok(catalog)
}

fn bounds(bytes: &[u8]) -> Result<([[f32; 3]; 2], f32), String> {
    let asset = M3Asset::inspect(&mut Cursor::new(bytes)).map_err(|why| why.to_string())?;
    let model = asset.model_section().ok_or("MODL missing")?;
    let offset = model.offset as usize;
    // MODL bounds in the installed M3 format, map-editor-plan.md, stage 5.
    let fields = bytes
        .get(offset + 136..offset + 164)
        .filter(|_| model.stored_bytes >= 164)
        .ok_or("MODL bounds missing")?;
    let value = |i: usize| f32::from_le_bytes(fields[4 * i..4 * i + 4].try_into().unwrap());
    let lo = [value(0), value(1), value(2)];
    let hi = [value(3), value(4), value(5)];
    let radius = value(6);
    if (0..3).any(|i| !lo[i].is_finite() || !hi[i].is_finite() || lo[i] > hi[i])
        || !radius.is_finite()
        || radius < 0.0
    {
        return Err("invalid MODL bounds".into());
    }
    Ok(at_rest(&asset, model.offset as usize, bytes).unwrap_or(([lo, hi], radius)))
}

/// What the model takes while it plainly stands. The bounds of MODL are the union of those of all its animations (2114 of 2114 models of the
/// installation, examples/stances.rs, 27.12.2026): a raven that also flies off had 17 by 37 cells of them.
fn at_rest(asset: &M3Asset, model: usize, bytes: &[u8]) -> Option<([[f32; 3]; 2], f32)> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let list = asset.sections().get(word(model + 20)? as usize)?;
    if list.tag != "SEQS" || list.version != 2 {
        return None;
    }
    (0..list.repetitions as usize).find_map(|k| {
        let one = list.offset as usize + 92 * k;
        let name = asset.sections().get(word(one + 12)? as usize)?;
        let name = bytes.get(name.offset as usize..)?;
        if !name.starts_with(b"Stand\0") {
            return None;
        }
        let of = |i: usize| word(one + 52 + 4 * i).map(f32::from_bits).filter(|x| x.is_finite());
        let (lo, hi) = ([of(0)?, of(1)?, of(2)?], [of(3)?, of(4)?, of(5)?]);
        // an effect without a mesh has none
        ((0..3).all(|i| hi[i] >= lo[i]) && (0..2).all(|i| hi[i] - lo[i] > 0.01)).then_some(([lo, hi], of(6)?))
    })
}

fn unit_kind(data: &Data, name: &str) -> (Kind, bool, Option<f32>) {
    let Some(unit) = data.resolver.gameplay().unit(name) else {
        return (Kind::Unit, false, None);
    };
    let active = |path: &str, key: &str| {
        unit.nodes_at(path)
            .filter(|node| node.attribute("index") == Some(key))
            .last()
            .is_some_and(|node| {
                node.attribute("value") != Some("0") && node.attribute("removed") != Some("1")
            })
    };
    let has = |key| active("Attributes", key);
    let kind = if has("Structure") || has("Tower") {
        Kind::Building
    } else if has("MapBoss") || has("MapCreature") || has("Creep") || has("Merc") {
        Kind::Creature
    } else if has("Minion") {
        Kind::Troop
    } else {
        Kind::Unit
    };
    let radius = unit
        .scalar("Radius", "value")
        .and_then(|v| data.resolver.gameplay().number(v));
    (kind, active("FlagArray", "Missile"), radius)
}

/// The footprint sets `ShrubVision` on its cells.
fn hides(data: &Data, actor: &str) -> bool {
    let sets = |print: &str| {
        data.records.get(&("CFootprint".to_owned(), print.to_ascii_lowercase())).is_some_and(|records| {
            records.iter().flat_map(|one| one.nodes.iter()).any(|node| node.path.ends_with("Positive") && node.attribute("index") == Some("ShrubVision") && node.attribute("value") != Some("0"))
        })
    };
    data.field("CActorDoodad", actor, "Footprint").is_some_and(sets)
}

fn cells(data: &Data, actor: &MapActorInstance) -> Vec<[i32; 2]> {
    let Some(footprint) = data.resolver.footprint_for_instance(actor) else {
        return Vec::new();
    };
    let width = footprint
        .rows
        .iter()
        .map(|row| row.len())
        .max()
        .unwrap_or(0) as i32;
    let height = footprint.rows.len() as i32;
    let mut cells = Vec::new();
    for (y, row) in footprint.rows.iter().enumerate() {
        for (x, cell) in row.chars().enumerate() {
            if cell != '.' {
                cells.push([2 * x as i32 - width + 1, height - 1 - 2 * y as i32]);
            }
        }
    }
    cells
}

fn build_index(storage: &mut CascAssetStorage, folder: PathBuf) -> Result<Catalog, String> {
    let mut data = Data::read(storage)?;
    let common: std::collections::HashSet<_> = data.records.keys().cloned().collect();
    let loan = loan::take(&mut data, storage);
    let mut entries = Vec::new();
    let mut counts = BTreeMap::<Kind, Counts>::new();
    let mut measurements = HashMap::new();
    for (key, records) in &data.records {
        let class = &key.0;
        let name = records[0].id.as_ref();
        let (kind, missile, radius) = match class.as_str() {
            "CUnit" => unit_kind(&data, name),
            "CHero" => (Kind::Hero, false, None),
            "CActorDoodad" => (Kind::Decor, false, None),
            _ => continue,
        };
        let stats = counts.entry(kind).or_default();
        stats.found += 1;
        if name.contains('#')
            || name.starts_with("__default__:")
            || records
                .iter()
                .any(|r| r.nodes[0].attribute("default") == Some("1"))
        {
            stats.templates += 1;
            continue;
        }
        if missile {
            stats.missiles += 1;
            continue;
        }
        let unit = if kind == Kind::Hero {
            data.resolver
                .gameplay()
                .resolve("hero", name)
                .and_then(|hero| hero.scalar("Unit", "value").map(str::to_owned))
                .unwrap_or_else(|| name.to_owned())
        } else {
            name.to_owned()
        };
        let actor = MapActorInstance {
            source_id: 0,
            actor_id: unit.as_str().into(),
            kind: if kind == Kind::Decor {
                MapActorKind::Doodad
            } else {
                MapActorKind::Unit
            },
            transform: glam::Mat4::IDENTITY,
            runtime_root_transform: None,
            tint_color: [1.0; 4],
            variation: 0,
            team_color: 0,
            owner: 0,
        };
        let family = match kind {
            Kind::Decor => "Actor",
            Kind::Hero => "Hero",
            _ => "Unit",
        };
        let title = |locale: &str| {
            data.title(locale, family, name)
                .or_else(|| data.title(locale, "Unit", &unit))
        };
        let russian = title("ruru");
        let english = title("enus").unwrap_or_default();
        if russian.is_none() {
            stats.no_name += 1;
        }
        let Some(resolved) = data.resolver.resolve(&actor) else {
            stats.no_model += 1;
            data.issues.push(format!("{name}: actor has no model"));
            continue;
        };
        let unseen = resolved.is_authored_nonvisual();
        let ground = cells(&data, &actor);
        let mut model = resolved.model_id.clone();
        let mut path = resolved.virtual_model_path.to_string();
        if unseen {
            let shown = (kind != Kind::Decor && kind != Kind::Hero && !ground.is_empty())
                .then(|| data.field("CActorUnit", &resolved.actor_id, "EditorModel"))
                .flatten();
            let Some((id, file)) = shown.and_then(|id| Some((id, data.field("CModel", id, "Model")?)))
            else {
                stats.invisible += 1;
                continue;
            };
            (model, path) = (id.into(), file.to_owned());
        }
        let mut paths = data::variants(storage, &path, 0);
        if paths.is_empty() {
            for (id, path) in data
                .resolver
                .inherited_actor_visual_candidates(&resolved.actor_id, 0)
            {
                paths = data::variants(storage, &path, 0);
                if !paths.is_empty() {
                    model = id;
                    break;
                }
            }
        }
        if paths.is_empty() {
            stats.no_model += 1;
            data.issues
                .push(format!("{name}: {path}"));
            continue;
        }
        let scale = data.resolver.model_fixed_scale(&model).unwrap_or([1.0; 3]);
        let hides = kind == Kind::Decor && hides(&data, name);
        let section = if unseen { "Преграды" } else if hides { names::BUSHES } else { names::section(kind, name) };
        let theme = names::theme(name, &paths[0].1);
        let translated = russian.is_some();
        let label = russian.unwrap_or_else(|| names::label(name, section));
        let label = if hides { names::bush(&label, ground.len(), theme) } else { label };
        let search = names::search(&format!(
            "{label} {name} {english} {section} {theme} {model} {}",
            names::words(name).join(" ")
        ));
        let mut variants = Vec::new();
        for (number, path) in paths {
            let measurement = measurements.entry(path.clone()).or_insert_with(|| {
                storage
                    .open_virtual(&path)
                    .map_err(|why| why.to_string())
                    .and_then(|blob| bounds(blob.bytes()))
            });
            let (bounds, radius) = match measurement {
                Ok((bounds, radius)) => (Some(*bounds), Some(*radius)),
                Err(why) => {
                    data.issues.push(format!("{name} [{number}] {path}: {why}"));
                    (None, None)
                }
            };
            variants.push(Variant {
                number,
                path: if unseen { String::new() } else { path.to_string() },
                bounds,
                radius,
                ends: None,
                shape: None,
                meets: Vec::new(),
            });
        }
        let radius = radius.or_else(|| variants[0].radius);
        stats.shown += 1;
        entries.push(Entry {
            name: name.to_owned(),
            kind,
            label,
            section: section.to_owned(),
            theme: theme.to_owned(),
            search,
            model: model.to_string(),
            variants,
            scale,
            radius,
            cells: ground,
            set: names::set(name, section),
            unseen,
            hides,
            lent: !common.contains(key),
            // fog, light and falling leaves have the mark too, but they are what a map is made alive with
            helper: kind == Kind::Decor && !hides && section != names::EFFECTS && data.has("CActorDoodad", name, "Aliases", "_EditorHelper"),
            step: None,
            translated,
        });
    }
    entries.sort_by(|a, b| {
        (a.kind, &a.section, &a.label, &a.name).cmp(&(b.kind, &b.section, &b.label, &b.name))
    });
    Ok(Catalog {
        build: storage.catalog().build_key().to_owned(),
        folder,
        entries,
        counts,
        issues: data.issues,
        loan,
        version: VERSION,
    })
}

pub fn search(text: &str) -> String {
    names::search(text)
}

impl Entry {
    pub fn piece(&self, variation: u16) -> Option<hots_map_project::joints::Piece<'_>> {
        let set = self.set.as_deref()?;
        let variant = self.variants.iter().find(|v| v.number == variation)?;
        Some(hots_map_project::joints::Piece {
            set,
            ends: variant.ends,
            step: self.step,
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(feature = "preview")]
pub mod preview;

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
