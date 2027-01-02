//! A decoration is a body: another stands on it, and no one walks through it. What each is like is measured from its model (hots-map-catalog, shape.rs).
use super::library::Library;
use super::Editor;
use hots_map_catalog::{Entry, Shape};
use hots_map_project::{Angle, At, Decor, Fixed, Id, Project, Thing, What};
use hots_play::play::live::{Command, Word};
use std::collections::HashSet;

/// What the wind moves, and light and smoke: nothing stands on it and everyone goes through it.
const SOFT: [&str; 2] = ["Растения", hots_map_catalog::EFFECTS];
/// So much of a cell has to be taken for the cell to be in the way.
const TAKEN: f32 = 0.12;
/// The engine holds a unit for each piece of the walls.
const MOST_WALLS: usize = 1200;

fn body<'a>(library: &'a Library, decor: &Decor) -> Option<(&'a Entry, &'a Shape)> {
    let entry = library.entry(&decor.name)?;
    Some((entry, entry.variants.iter().find(|one| one.number == decor.variation)?.shape.as_ref()?))
}
fn is_soft(entry: &Entry) -> bool {
    // a curtain is the game's own name for the leaves at the edge of tall grass
    entry.helper || entry.unseen || SOFT.contains(&entry.section.as_str()) || entry.name.contains("Curtain")
}
/// One walks around it when nothing else is said.
pub(super) fn bars_the_way(library: &Library, decor: &Decor) -> bool {
    body(library, decor).is_some_and(|(entry, shape)| !is_soft(entry) && shape.in_the_way(decor.scale.real() as f32, decor.height.real() as f32).next().is_some())
}
/// A place of the map in the axes of a decoration's model: its facing points along -Y of it.
fn within(thing: &Thing, scale: f64, at: At) -> [f32; 2] {
    let [x, y] = at.minus(thing.at).around(At::default(), Angle::of(-90.0).turned(thing.facing.back())).real();
    [x / scale, y / scale].map(|x| x as f32)
}
fn radius(shape: &Shape, scale: f32) -> f32 {
    let [left, low, right, high] = shape.sides(f64::from(scale));
    ((right - left).min(high - low) * 0.5) as f32
}

/// The top of a decoration over a place of the map, for a thing so wide: how high over the ground the decoration itself stands on.
pub(super) fn top(library: &Library, below: &Thing, at: At, wide: f32) -> Option<f32> {
    let What::Decor(decor) = &below.what else { return None };
    let (entry, shape) = body(library, decor)?;
    let scale = decor.scale.real();
    if is_soft(entry) || entry.section == "Деревья" || radius(shape, scale as f32) < wide * 0.9 {
        return None;
    }
    Some(shape.stands_on(within(below, scale, at), wide * 0.6 / scale as f32)? * scale as f32 + decor.height.real() as f32)
}
/// The body of a decoration as columns, no thinner than `least`: the place on the map, from how high to how high over the ground, half a side.
pub(super) fn columns(library: &Library, thing: &Thing, decor: &Decor, least: f32, put: &mut dyn FnMut([f32; 2], f32, f32, f32)) {
    let Some((_, shape)) = body(library, decor) else { return };
    let (scale, up, [x, y]) = (decor.scale.real() as f32, decor.height.real() as f32, thing.at.real().map(|k| k as f32));
    let (sin, cos) = ((thing.facing.degrees() + 90.0) as f32).to_radians().sin_cos();
    let every = (least / (shape.step * scale)).ceil().max(1.0) as usize;
    let half = shape.step * scale * every as f32 / 2.0;
    let high = shape.top.len() / shape.wide.max(1);
    for j in (0..high).step_by(every) {
        for i in (0..shape.wide).step_by(every) {
            let mut span: Option<[f32; 2]> = None;
            for k in (j..(j + every).min(high)).flat_map(|j| (i..(i + every).min(shape.wide)).map(move |i| j * shape.wide + i)) {
                if let Some([low, top]) = shape.span(k) {
                    span = Some(span.map_or([low, top], |one| [one[0].min(low), one[1].max(top)]));
                }
            }
            let Some([low, top]) = span else { continue };
            let [a, b] = [(shape.from[0] + i as f32 * shape.step) * scale + half, (shape.from[1] + j as f32 * shape.step) * scale + half];
            put([x + a * cos - b * sin, y + a * sin + b * cos], low * scale + up, top * scale + up, half);
        }
    }
}
/// So far from its middle a decoration goes.
pub(super) fn reach(library: &Library, decor: &Decor) -> f64 {
    body(library, decor).map_or(0.5, |(_, shape)| shape.sides(decor.scale.real()).into_iter().map(f64::abs).fold(0.0, f64::max))
}
/// Every place of a decoration on the map with its height, no farther from each other than `step`.
pub(super) fn squares(library: &Library, thing: &Thing, decor: &Decor, step: f64, put: &mut dyn FnMut(f64, f64, f32)) {
    let Some((_, shape)) = body(library, decor) else { return };
    let (scale, [x, y], (sin, cos)) = (decor.scale.real(), thing.at.real(), (thing.facing.degrees() + 90.0).to_radians().sin_cos());
    let [left, low, right, high] = shape.sides(scale);
    let many = |far: f64| (far / step).ceil().max(1.0) as usize;
    for j in 0..=many(high - low) {
        for i in 0..=many(right - left) {
            let [a, b] = [left + (right - left) * i as f64 / many(right - left) as f64, low + (high - low) * j as f64 / many(high - low) as f64];
            if let Some(top) = shape.top_at([a / scale, b / scale].map(|x| x as f32)).filter(|top| *top > 0.02) {
                put(x + a * cos - b * sin, y + a * sin + b * cos, top * scale as f32 + decor.height.real() as f32);
            }
        }
    }
}

/// The cells no one can walk on, by their lower left corners.
pub(super) fn taken(project: &Project, library: &Library, is_one: &dyn Fn(Id) -> bool) -> HashSet<[i32; 2]> {
    let mut share = std::collections::HashMap::<[i32; 2], f32>::new();
    for (_, thing) in project.all_things().filter(|(id, _)| is_one(*id)) {
        let What::Decor(decor) = &thing.what else { continue };
        let Some((entry, shape)) = body(library, decor) else { continue };
        if !decor.solid.unwrap_or(!is_soft(entry)) {
            continue;
        }
        let scale = decor.scale.real();
        let ([x, y], (sin, cos)) = (thing.at.real(), (thing.facing.degrees() + 90.0).to_radians().sin_cos());
        let square = (f64::from(shape.step) * scale).powi(2) as f32;
        for at in shape.in_the_way(scale as f32, decor.height.real() as f32) {
            let [a, b] = at.map(|x| f64::from(x) * scale);
            *share.entry([(x + a * cos - b * sin).floor() as i32, (y + a * sin + b * cos).floor() as i32]).or_default() += square;
        }
    }
    share.into_iter().filter(|(_, share)| *share >= TAKEN).map(|(cell, _)| cell).collect()
}
/// The walls of a map: units no one sees, each on some cells. `one_by_one`: the map has those of the client's own (arena.rs), the game has them two by two.
pub(super) fn walls(project: &Project, library: &Library, one_by_one: bool, is_one: &dyn Fn(Id) -> bool) -> (Vec<Command>, usize) {
    let mut left = taken(project, library, is_one);
    let mut cells: Vec<[i32; 2]> = left.iter().copied().collect();
    cells.sort_unstable();
    let mut commands = Vec::new();
    let mut put = |unit: &str, x: f32, y: f32| commands.push(Command::Asks { what: "TankField_Wall".into(), with: vec![Word::Name(unit.into()), Word::Part(x), Word::Part(y)] });
    let square = |[x, y]: [i32; 2], side: i32| (0..side).flat_map(move |i| (0..side).map(move |j| [x + i, y + j]));
    for (side, unit) in [(4, "TankFieldWall4"), (2, "StormGameStartPathingBlocker"), (1, "TankFieldWall1")] {
        if side == 2 || one_by_one {
            for cell in &cells {
                let part = side as f32 / 2.0;
                if square(*cell, side).all(|cell| left.contains(&cell)) {
                    square(*cell, side).for_each(|cell| drop(left.remove(&cell)));
                    put(unit, cell[0] as f32 + part, cell[1] as f32 + part);
                }
            }
        }
    }
    // on the game's own grounds a thin wall is two cells thick
    for cell in cells {
        if left.contains(&cell) {
            let best = [[0, 0], [-1, 0], [0, -1], [-1, -1]].map(|[i, j]| [cell[0] + i, cell[1] + j]).into_iter().max_by_key(|at| square(*at, 2).filter(|cell| left.contains(cell)).count()).unwrap_or(cell);
            square(best, 2).for_each(|cell| drop(left.remove(&cell)));
            put("StormGameStartPathingBlocker", best[0] as f32 + 1.0, best[1] as f32 + 1.0);
        }
    }
    let all = commands.len();
    commands.truncate(MOST_WALLS);
    (commands, all)
}

/// More tall grass than any map of the game has.
const MOST_SHRUBS: usize = 400;
/// What hides in the tall grass of the map: units no one sees, with the ground the game gives such a decoration (one, four or sixteen cells).
/// The loader of the game's maps marks those cells itself, for a decoration made in the middle of a match no one does. How large it is drawn is
/// not asked: the data have one ground for a decoration.
pub(super) fn shrubs(project: &Project, library: &Library) -> Vec<Command> {
    let hiding = project.all_things().filter_map(|(_, thing)| {
        let What::Decor(decor) = &thing.what else { return None };
        let entry = library.entry(&decor.name).filter(|entry| entry.hides)?;
        let side = [1, 2, 4].into_iter().find(|side| side * side >= entry.cells.len()).unwrap_or(4);
        // the engine moves a unit to the cells its ground takes: the middle of one, or a corner
        let [x, y] = thing.at.real().map(|x| if side == 1 { x.floor() + 0.5 } else { x.round() } as f32);
        Some(Command::Asks { what: "TankField_Wall".into(), with: vec![Word::Name(format!("TankFieldShrub{side}")), Word::Part(x), Word::Part(y)] })
    });
    hiding.take(MOST_SHRUBS).collect()
}

impl Editor {
    /// The tall grass of the map that is played.
    pub(super) fn shrubs(&mut self, engine: &mut crate::engine_view::Engine) {
        if let (Some(library), true) = (self.browser.library.clone(), self.project.own.is_some()) {
            shrubs(&self.project, &library).into_iter().for_each(|command| engine.send(command));
        }
    }
    /// How high over its ground a decoration stands there: on the highest of what is under it.
    pub(super) fn height_there(&self, thing: &Thing, at: At, without: &[Id]) -> Option<Fixed> {
        let (What::Decor(decor), true) = (&thing.what, self.project.grid.stacks) else { return None };
        let library = self.browser.library.as_ref()?;
        let (entry, own) = body(library, decor)?;
        if entry.section == hots_map_catalog::EFFECTS || entry.name.contains("Curtain") {
            return None;
        }
        let wide = radius(own, decor.scale.real() as f32);
        let ground = |at: At| self.land.height(at.real().map(|x| x as f32));
        let tops = self.project.things().filter(|(id, other)| !without.contains(id) && !std::ptr::eq(*other, thing)).filter_map(|(_, other)| {
            let [x, y] = other.at.minus(at).real();
            if x.hypot(y) > 24.0 {
                return None;
            }
            let top = top(library, other, at, wide)?;
            // each is counted from the ground of its own place
            Some(top + ground(other.at).zip(ground(at)).map_or(0.0, |(its, here)| its - here))
        });
        tops.max_by(f32::total_cmp).filter(|top| *top > 0.12).map(|top| Fixed::of(f64::from(top)))
    }
    /// The same thing put there: on what is under it, or on the ground.
    pub(super) fn set_down(&self, thing: &Thing, at: At, without: &[Id]) -> Thing {
        let mut new = Thing { at, ..thing.clone() };
        let height = self.height_there(thing, at, without);
        if let (What::Decor(decor), true) = (&mut new.what, self.project.grid.stacks) {
            decor.height = height.unwrap_or_default();
        }
        new
    }
    /// What stands on those: it goes where they go.
    pub(super) fn riders(&self, ids: &[Id]) -> Vec<Id> {
        let mut all = ids.to_vec();
        if !self.project.grid.stacks || self.browser.library.is_none() {
            return all;
        }
        let library = self.browser.library.as_ref();
        let high: Vec<(Id, &Thing, f64)> = self.project.things().filter_map(|(id, thing)| match &thing.what {
            What::Decor(decor) if decor.height > Fixed(0) => Some((id, thing, decor.height.real())),
            _ => None,
        }).collect();
        let mut k = 0;
        while k < all.len() {
            let below = self.project.get(all[k]).and_then(|thing| if let What::Decor(decor) = &thing.what { Some((thing, decor, body(library?, decor)?.1)) } else { None });
            if let Some((thing, decor, shape)) = below {
                let scale = decor.scale.real();
                let on = |other: &Thing, height: f64| shape.top_at(within(thing, scale, other.at)).is_some_and(|top| (f64::from(top) * scale + decor.height.real() - height).abs() < 0.5);
                let new: Vec<Id> = high.iter().filter(|(id, other, height)| !all.contains(id) && on(other, *height)).map(|one| one.0).collect();
                all.extend(new);
            }
            k += 1;
        }
        all
    }
    /// The walls of the map that is played.
    pub(super) fn walls(&mut self, engine: &mut crate::engine_view::Engine) {
        let Some(library) = self.browser.library.clone().filter(|_| !self.project.grid.ghosts) else { return };
        // what a rule moves has its walls for itself: they go when it goes
        let moves = self.what_moves();
        let (mut commands, all) = walls(&self.project, &library, self.project.own.is_some(), &|id| !moves.contains(&id));
        if all > commands.len() {
            self.say(format!("Твёрдых предметов слишком много: преграды стоят под {} частями из {all}", commands.len()));
        }
        commands.extend(moves.iter().flat_map(|id| self.walls_of(*id)));
        commands.into_iter().for_each(|command| engine.send(command));
    }
    /// Those of one decoration.
    pub(super) fn walls_of(&self, id: Id) -> Vec<Command> {
        let Some(library) = self.browser.library.as_ref().filter(|_| !self.project.grid.ghosts) else { return Vec::new() };
        walls(&self.project, library, self.project.own.is_some(), &|one| one == id).0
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
