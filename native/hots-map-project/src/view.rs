//! A map from above as a picture, out of the project alone: how a new one will be, before the engine has it.
use crate::{
    kinds::Kinds,
    lines::{Caster, Ground},
    paint::{parts, BLOCK, POINTS, SIDE},
    place::At,
    project::{Project, What},
    relief::PARTS,
    template::Family,
};

pub struct View {
    /// Pixels; the first row is the upper one.
    pub size: [usize; 2],
    pub pixels: Vec<[u8; 3]>,
    /// So many things stand there, all together.
    pub things: usize,
}
/// The whole map as its minimap has it, so many pixels to a cell: without what the game marks there itself.
pub fn minimap(project: &mut Project, kinds: &Kinds, textures: &[String; 8], tone: &dyn Fn(&str) -> [u8; 3], cell: usize) -> Option<View> {
    let [wide, high] = project.own.as_ref()?.whole();
    drawn(project, kinds, textures, tone, wide as usize * cell, [0.0, 0.0, f64::from(wide), f64::from(high)], false)
}
/// Its floor and its surroundings are of the map's own ground (`Project.own`). `textures`: the eight of its set, `tone`: the color of one from far.
pub fn view(project: &mut Project, kinds: &Kinds, textures: &[String; 8], tone: &dyn Fn(&str) -> [u8; 3], wide: usize) -> Option<View> {
    // the ground of the map and three cells around it
    let [left, bottom, right, top] = project.own.as_ref()?.square();
    drawn(project, kinds, textures, tone, wide, [left - 3, bottom - 3, right + 3, top + 3].map(f64::from), true)
}
fn drawn(project: &mut Project, kinds: &Kinds, textures: &[String; 8], tone: &dyn Fn(&str) -> [u8; 3], wide: usize, [left, bottom, right, top]: [f64; 4], has_marks: bool) -> Option<View> {
    let own = project.own.clone()?;
    // the user may have put others into their places
    let textures: &[String; 8] = &std::array::from_fn(|k| project.paint().textures().get(&(k as u8)).unwrap_or(&textures[k]).clone());
    let [whole_x, whole_y] = own.whole();
    let below = |x: i32, y: i32| ((0..=whole_x).contains(&x) && (0..=whole_y).contains(&y)).then_some(8 * PARTS);
    let sets = |[x, y]: [i32; 2]| ((0..whole_x / BLOCK).contains(&x) && (0..whole_y / BLOCK).contains(&y)).then_some(0);
    let layer = |_: usize, name: &str| textures.iter().position(|one| one.eq_ignore_ascii_case(name)).map(|k| k as u8);
    let is_bottomless = crate::cliffs::is_bottomless(&own.set);
    let mut caster = Caster::default();
    let cast = caster.cast(project, &Ground { below: &below, sets: &sets, layer: &layer, level: &|x, y| below(x, y).map(|_| crate::cliffs::EVEN) });
    project.grow(kinds, &caster, &|at, radius| !caster.is_covered(at, radius) && !(is_bottomless && caster.is_over_a_pit(at)));

    let tones: Vec<[f64; 3]> = textures.iter().map(|name| tone(name).map(f64::from)).collect();
    let scale = wide as f64 / (right - left);
    let high = ((top - bottom) * scale).round() as usize;
    let mut pixels = vec![[0u8; 3]; wide * high];
    let up = |x: i32, y: i32| f64::from(cast.height(x, y)) / f64::from(PARTS);
    let height = |x: f64, y: f64| {
        let (i, j) = (x.floor(), y.floor());
        let (u, v, i, j) = (x - i, y - j, i as i32, j as i32);
        (up(i, j) * (1.0 - u) + up(i + 1, j) * u) * (1.0 - v) + (up(i, j + 1) * (1.0 - u) + up(i + 1, j + 1) * u) * v
    };
    let [a, b, c, d] = own.square().map(f64::from);
    for (k, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (left + ((k % wide) as f64 + 0.5) / scale, top - ((k / wide) as f64 + 0.5) / scale);
        let is_in = (a..c).contains(&x) && (b..d).contains(&y);
        let mut color = tones[usize::from(if is_in { own.floor } else { own.around }) % 8];
        let (px, py) = ((x * f64::from(POINTS)) as i32, (y * f64::from(POINTS)) as i32);
        if let Some(coat) = cast.paint.coat([px.div_euclid(SIDE), py.div_euclid(SIDE)]) {
            let point = coat.points()[(py.rem_euclid(SIDE) * SIDE + px.rem_euclid(SIDE)) as usize];
            // strongest above the ground's own, as the layers are mixed
            for (layer, share) in parts(point).into_iter().enumerate().filter(|(_, share)| *share > 0) {
                let share = f64::from(share) / 15.0;
                color = std::array::from_fn(|n| color[n] + (tones[layer][n] - color[n]) * share);
            }
        }
        let z = height(x, y);
        let light = 1.0 + ((height(x + 0.6, y) - height(x - 0.6, y)) * 0.35 - (height(x, y + 0.6) - height(x, y - 0.6)) * 0.35).clamp(-0.45, 0.45) + z.clamp(-2.0, 6.0) * 0.03;
        let is_wet = cast.pools.iter().any(|pool| pool.blocks.contains(&[(x as i32).div_euclid(BLOCK), (y as i32).div_euclid(BLOCK)]) && 8.0 + z < pool.surface.real());
        if is_wet {
            color = [38.0, 92.0, 128.0];
        }
        if is_bottomless && cast.cliffs.is_pit(x.floor() as i32, y.floor() as i32) {
            color = [16.0, 18.0, 26.0];
        }
        let light = if is_in { light } else { light * 0.45 };
        *pixel = color.map(|c| (c * light).clamp(0.0, 255.0) as u8);
    }
    let mut disc = |at: At, radius: f64, color: [u8; 3], edge: bool| {
        let [x, y] = at.real();
        let (cx, cy, r) = ((x - left) * scale, (top - y) * scale, (radius * scale).max(0.8));
        for j in (cy - r).floor() as i64..=(cy + r).ceil() as i64 {
            for i in (cx - r).floor() as i64..=(cx + r).ceil() as i64 {
                let far = (i as f64 + 0.5 - cx).hypot(j as f64 + 0.5 - cy);
                if far > r || i < 0 || j < 0 || i as usize >= wide || j as usize >= high {
                    continue;
                }
                // lit from above at the left, as the ground is
                let light = if edge && far > r - 1.6 { 1.5 } else { 1.0 - ((i as f64 - cx) + (j as f64 - cy)) / r * 0.16 };
                pixels[j as usize * wide + i as usize] = color.map(|c| (f64::from(c) * light).clamp(0.0, 255.0) as u8);
            }
        }
    };
    let family = project.areas.values().next().map_or(Family::of(""), |area| Family::of(&area.family));
    let mut things: Vec<_> = project.all_things().map(|(_, thing)| (family.look(thing.what.name()), thing)).collect();
    things.sort_by(|a, b| a.0 .0.total_cmp(&b.0 .0));
    for ((radius, color), thing) in &things {
        match &thing.what {
            what if !has_marks && !matches!(what, What::Decor(_)) => {}
            What::Decor(decor) => disc(thing.at, radius * decor.scale.real(), *color, false),
            What::Camp(camp) => disc(thing.at, camp.radius.real(), [224, 176, 64], true),
            _ => disc(thing.at, if thing.what.name().starts_with("Town") { 2.2 } else { 0.5 }, match thing.player { 11 => [70, 130, 230], 12 => [220, 70, 70], _ => [240, 200, 170] }, true),
        }
    }
    for (k, color) in [[70, 130, 230], [220, 70, 70]].into_iter().enumerate().filter(|_| has_marks) {
        disc(own.cores[k], 3.4, color, true);
        disc(own.starts[k], 1.4, color, true);
    }
    let things = things.len();
    Some(View { size: [wide, high], pixels, things })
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
