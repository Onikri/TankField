//! How the decorations are joined: by the ends of their models, by the step they stand with on the game's own maps, and by the places the makers
//! of those maps put one beside another again and again (`Meet`). And what each is like as a body (`Shape`).
use crate::{Entry, Kind, Meet, Shape, Variant};
use hots_formats::{stormmap::parse_placed_objects, M3Document};
use hots_game_data::{CascAssetStorage, StormMapStorage};
use hots_import::ModelImporter;
use hots_map_project::joints::Ends;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;

/// Of a model: its points and the triangles over them.
type Body = (Vec<[f32; 3]>, Vec<u32>);

fn body(document: M3Document) -> Result<Option<Body>, String> {
    let model = ModelImporter::import(&document).map_err(|why| why.to_string())?;
    let mesh = model.asset.meshes.first().and_then(|mesh| model.meshes.get(mesh));
    Ok(mesh.map(|mesh| (mesh.vertices.iter().map(|vertex| vertex.position.to_array()).collect(), mesh.indices.to_vec())))
}
/// The bodies of all models of the decorations, a few at once.
fn bodies(storage: &CascAssetStorage, entries: &mut [Entry], issues: &mut Vec<String>) {
    let mut wanted: Vec<(&str, [f32; 3], bool, Vec<&mut Variant>)> = Vec::new();
    let mut known = HashMap::new();
    for entry in entries.iter_mut().filter(|entry| entry.kind == Kind::Decor && !entry.unseen) {
        let Entry { variants, scale, set, .. } = entry;
        for variant in variants {
            // the same file under another name is read once
            let path: &str = Box::leak(variant.path.clone().into_boxed_str());
            let k = *known.entry((path, scale.map(f32::to_bits), set.is_some())).or_insert_with(|| {
                wanted.push((path, *scale, set.is_some(), Vec::new()));
                wanted.len() - 1
            });
            wanted[k].3.push(variant);
        }
    }
    let (said, found) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let asked: Vec<_> = wanted.iter().map(|one| (one.0, one.1, one.2)).collect();
    // the files come one after another, what is in them is read by a few at once
    let (to, from) = std::sync::mpsc::sync_channel::<(usize, M3Document)>(16);
    let from = Mutex::new(from);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get() / 3).clamp(1, 6) {
            scope.spawn(|| loop {
                let Ok((k, document)) = from.lock().unwrap().recv() else { break };
                let (path, scale, joins) = asked[k];
                match body(document) {
                    Ok(Some((mut points, faces))) => {
                        points.iter_mut().for_each(|point| (0..3).for_each(|k| point[k] *= scale[k]));
                        let ends = joins.then(|| Ends::from_vertices(&points)).flatten();
                        found.lock().unwrap().push((k, Shape::of(&points, &faces), ends));
                    }
                    Ok(None) => {}
                    Err(why) => said.lock().unwrap().push(format!("{path}: {why}")),
                }
            });
        }
        for (k, (path, ..)) in asked.iter().enumerate() {
            match storage.open_virtual(path).map_err(|why| why.to_string()).and_then(|blob| M3Document::parse(blob).map_err(|why| why.to_string())) {
                Ok(document) => drop(to.send((k, document))),
                Err(why) => said.lock().unwrap().push(format!("{path}: {why}")),
            }
        }
        drop(to);
    });
    for (k, shape, ends) in found.into_inner().unwrap() {
        for variant in &mut wanted[k].3 {
            (variant.shape, variant.ends) = (shape.clone(), ends);
        }
    }
    issues.extend(said.into_inner().unwrap());
}
/// A decoration on one of the game's maps.
struct Placed {
    kind: usize,
    number: u16,
    at: [f32; 3],
    turn: f32,
    scale: f32,
}
/// Two that stand to each other in the same way at least so many times are made for it, or at least go well together.
const OFTEN: usize = 4;
const NEAR: f32 = 10.0;
/// How far apart, in cells and in degrees, two such ways may be and still be one.
const SAME: (f32, f32) = (0.25, 6.0);

fn meets(entries: &mut [Entry], maps: &[Vec<Placed>]) {
    let mut ways = HashMap::<(usize, u16), Vec<(usize, u16, [f32; 3], f32)>>::new();
    for all in maps {
        let mut squares = HashMap::<[i32; 2], Vec<usize>>::new();
        let square = |at: [f32; 3]| [0, 1].map(|k| (at[k] / NEAR).floor() as i32);
        for (k, one) in all.iter().enumerate() {
            squares.entry(square(one.at)).or_default().push(k);
        }
        for one in all {
            let [i, j] = square(one.at);
            let mut near: Vec<(f32, &Placed)> = (-1..=1).flat_map(|a| (-1..=1).map(move |b| [i + a, j + b])).filter_map(|key| squares.get(&key)).flatten()
                .map(|k| &all[*k]).map(|other| ((other.at[0] - one.at[0]).hypot(other.at[1] - one.at[1]), other))
                .filter(|(far, other)| *far > 0.05 && *far < NEAR && (other.scale / one.scale - 1.0).abs() < 0.03).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (sin, cos) = (-one.turn).sin_cos();
            for (_, other) in near.into_iter().take(8) {
                let [x, y] = [0, 1].map(|k| (other.at[k] - one.at[k]) / one.scale);
                ways.entry((one.kind, one.number)).or_default().push((other.kind, other.number, [cos * x - sin * y, sin * x + cos * y, (other.at[2] - one.at[2]) / one.scale], (other.turn - one.turn).to_degrees().rem_euclid(360.0)));
            }
        }
    }
    let apart = |a: f32, b: f32| (a - b + 180.0).rem_euclid(360.0) - 180.0;
    for ((kind, number), all) in ways {
        let mut found: Vec<(usize, u16, [f32; 3], f32, usize)> = Vec::new();
        for (other, its, at, turn) in all {
            let same = found.iter_mut().find(|one| one.0 == other && one.1 == its && (0..3).all(|k| (one.2[k] - at[k]).abs() < SAME.0) && apart(one.3, turn).abs() < SAME.1);
            match same {
                Some(one) => {
                    // the mean of all that are one way
                    one.4 += 1;
                    let part = 1.0 / one.4 as f32;
                    (0..3).for_each(|k| one.2[k] += (at[k] - one.2[k]) * part);
                    one.3 = (one.3 - apart(one.3, turn) * part).rem_euclid(360.0);
                }
                None => found.push((other, its, at, turn, 1)),
            }
        }
        found.retain(|one| one.4 >= OFTEN);
        found.sort_by_key(|one| std::cmp::Reverse(one.4));
        found.truncate(40);
        let round = |x: f32| (x * 100.0).round() / 100.0;
        let found = found.into_iter().map(|(other, its, at, turn, times)| Meet { name: entries[other].name.clone(), number: its, at: [round(at[0]), round(at[1])], up: round(at[2]), turn: round(turn), times: times as u16 }).collect();
        if let Some(variant) = entries[kind].variants.iter_mut().find(|variant| variant.number == number) {
            variant.meets = found;
        }
    }
}

pub fn measure(storage: &CascAssetStorage, entries: &mut [Entry], maps: &[PathBuf], issues: &mut Vec<String>) {
    bodies(storage, entries, issues);
    let families: HashMap<String, String> = entries.iter().filter(|entry| entry.kind == Kind::Decor).filter_map(|entry| Some((entry.name.clone(), entry.set.clone()?))).collect();
    let numbers: HashMap<String, usize> = entries.iter().enumerate().filter(|(_, entry)| entry.kind == Kind::Decor && !entry.unseen).map(|(k, entry)| (entry.name.clone(), k)).collect();
    let (mut placed, mut known) = (Vec::new(), HashSet::new());
    let mut steps = BTreeMap::<String, BTreeMap<i32, usize>>::new();
    for path in maps {
        let Ok(map) = StormMapStorage::open(path) else {
            continue;
        };
        let Ok(blob) = map.read_member("Objects") else {
            continue;
        };
        let Ok(objects) = parse_placed_objects(&blob) else {
            continue;
        };
        // some maps are there twice, with other rules: what is only the same place again says nothing
        placed.push(objects.iter().filter_map(|object| {
            let kind = *numbers.get(object.object_type.as_ref())?;
            let here = (kind, object.variation, object.position.map(|x| (x * 20.0) as i32), (object.rotation * 50.0) as i32);
            (object.scale[0] > 0.0 && known.insert(here)).then(|| Placed { kind, number: object.variation as u16, at: object.position, turn: object.rotation, scale: object.scale[0] })
        }).collect::<Vec<_>>());
        let mut groups = HashMap::<&str, Vec<_>>::new();
        for object in objects.iter() {
            if let Some(set) = families.get(object.object_type.as_ref()) {
                groups.entry(set).or_default().push(object);
            }
        }
        for (set, group) in groups {
            let counts = steps.entry(set.to_owned()).or_default();
            for a in &group {
                let mut nearest = f32::INFINITY;
                for b in &group {
                    let distance =
                        (a.position[0] - b.position[0]).hypot(a.position[1] - b.position[1]);
                    if distance > 0.1 && (a.rotation - b.rotation).abs() < 0.02 {
                        nearest = nearest.min(distance);
                    }
                }
                if nearest < 20. && a.scale[0] > 0. {
                    let step = (nearest / a.scale[0] * 100.).round() as i32;
                    *counts.entry(step).or_default() += 1;
                }
            }
        }
    }
    meets(entries, &placed);
    for entry in entries {
        let Some(counts) = entry.set.as_ref().and_then(|set| steps.get(set)) else {
            continue;
        };
        let Some((&step, &count)) = counts.iter().max_by_key(|(_, n)| *n) else {
            continue;
        };
        if count >= 4 && step < 800 {
            entry.step = Some(f64::from(step) / 100.);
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
