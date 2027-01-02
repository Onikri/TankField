//! The arena of the trainings: one rectangle of stone under the sun, with the stands of the game's own arena around it. Every training puts its own
//! things on it, so nothing here stands on the playing ground. `drill_arena FOLDER`: a map of the editor's; the client has it inside
//! (engine_lessons/arena.json.gz, made by tools/trainings/arena.py).
use hots_map_project::*;

type P = [f64; 2];
/// The playing ground, half of it from its middle: 64 by 40 cells, the corners cut.
const HALF: P = [32.0, 20.0];
const CUT: f64 = 5.0;
const SET: &str = "StormEgyptWorld";
/// Its eight textures as `STRIPES=1` shows them.
const RIPPLES: usize = 0;
const RED: usize = 1;
const SAND: usize = 3;
const TILES: usize = 4;
const GRASS: usize = 5;
const FLAGS: usize = 6;

fn far(a: P, b: P) -> f64 { (a[0] - b[0]).hypot(a[1] - b[1]) }
fn smooth(a: f64, b: f64, v: f64) -> f64 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn hash(x: i32, y: i32, salt: u32) -> f64 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    f64::from((h ^ (h >> 15)) >> 8) / f64::from(1u32 << 24)
}
fn noise(p: P, size: f64, salt: u32) -> f64 {
    let (x, y) = (p[0] / size, p[1] / size);
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (smooth(0.0, 1.0, x - i), smooth(0.0, 1.0, y - j));
    let h = |a: f64, b: f64| hash((i + a) as i32, (j + b) as i32, salt);
    let (low, top) = (h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * u, h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * u);
    (low + (top - low) * v) * 2.0 - 1.0
}
/// Cells from the edge of the playing ground, inside more than 0.
fn open(p: P) -> f64 {
    let (x, y) = (HALF[0] - p[0].abs(), HALF[1] - p[1].abs());
    x.min(y).min((x + y - CUT) / std::f64::consts::SQRT_2)
}

struct Work { all: Vec<Thing>, middle: P }
impl Work {
    fn put(&mut self, name: &str, variation: u16, at: P, model: f64, scale: f64, height: f64) {
        let decor = Decor { name: format!("Storm_Doodad_{name}"), variation, scale: Fixed::of(scale), height: Fixed::of(height), solid: Some(false) };
        // a decoration looks a quarter of a turn to the right of where it is said to stand
        self.all.push(Thing::decor(decor, At::of(self.middle[0] + at[0], self.middle[1] + at[1]), Angle::of(model - 90.0)));
    }
    /// Left and right of the middle.
    fn both(&mut self, name: &str, variation: u16, at: P, model: f64, scale: f64, height: f64) {
        self.put(name, variation, at, model, scale, height);
        self.put(name, variation, [-at[0], at[1]], -model, scale, height);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).ok_or("a folder")?);
    let tests = std::env::var("STRIPES").is_ok();
    let own = Own::new([72, 48], SET, 3, 0);
    let (whole, middle) = (own.whole(), own.middle().real());
    let mut project = Project::new("Арена тренировок", &own.slug(), own.middle());
    let mut own = own;
    own.starts = [-14.0, 14.0].map(|x| At::of(middle[0] + x, middle[1]));
    own.cores = [-29.0, 29.0].map(|x| At::of(middle[0] + x, middle[1]));
    project.own = Some(own);
    project.symmetry = Symmetry::None;
    let (across, up) = (HALF[0], HALF[1]);
    let local = |p: P| [p[0] - middle[0], p[1] - middle[1]];

    // ---- the ground: level inside, a step up to the stands, dunes behind them; low where the camera stands
    let below = |x: i32, y: i32| ((0..=whole[0]).contains(&x) && (0..=whole[1]).contains(&y)).then_some(8 * PARTS);
    let mut stroke = Stroke::new(project.relief());
    for y in 0..=whole[1] {
        for x in 0..=whole[0] {
            let p = local([f64::from(x), f64::from(y)]);
            let d = -open(p);
            let north = smooth(-14.0, 4.0, p[1]);
            let step = smooth(0.4, 1.6, d) * (0.5 + 2.0 * north);
            let dunes = smooth(9.0, 26.0, d) * (1.4 + 1.8 * noise(p, 13.0, 5) + 0.7 * noise(p, 5.5, 6)) * (0.35 + 0.65 * north);
            let to = ((8.0 + step + dunes) * f64::from(PARTS)).round() as i32;
            let at = At::of(f64::from(x), f64::from(y));
            if to != 8 * PARTS {
                project.dab(&mut stroke, Brush { does: Does::Level { to, by: 256 }, radius: 2048, soft: 0 }, at, &below);
            }
            if x < whole[0] && y < whole[1] && open([p[0] + 0.5, p[1] + 0.5]) < 0.0 {
                project.dab(&mut stroke, Brush { does: Does::Pass(Pass::Shut), radius: 2048, soft: 0 }, At::of(f64::from(x) + 0.5, f64::from(y) + 0.5), &below);
            }
        }
    }
    project.stroked(stroke, "Поле и трибуны");

    // where it is green: palms in the corners, where nothing hides the ground, and some far out
    let mut palms: Vec<P> = Vec::new();
    for [x, y] in [[35.0, 23.5], [38.5, 21.0], [36.0, -17.0], [39.5, -14.0], [34.5, -21.5], [40.0, -20.0], [44.0, 25.0]] { palms.extend([[x, y], [-x, y]]) }
    for k in 0..46 {
        let at = [(hash(k, 1, 9) - 0.5) * 100.0, (hash(k, 2, 9) - 0.42) * 74.0];
        let behind_a_stand = at[1] > up && at[0].abs() < 40.0 && at[1] < up + 19.0 || at[0].abs() > across && at[0].abs() < across + 17.0 && (-9.0..18.0).contains(&at[1]);
        if -open(at) > 5.0 && !behind_a_stand && palms.iter().all(|one| far(*one, at) > 3.0) { palms.push(at) }
    }
    let mut green = palms.clone();
    for x in [4.0, 11.5, 19.0, 26.0] { green.extend([[x, -up - 1.8], [-x, -up - 1.8]]) }

    // ---- its look: flagstones in a frame, a round emblem in the middle, sand blown over all of it
    let trace = Trace::new(project.paint());
    let surface = |p: P| {
        let p = local(p);
        let mut weights = [0.0f32; 8];
        if tests {
            weights[(((p[0] + 32.0) / 8.0).floor().clamp(0.0, 7.0)) as usize] = 1.0;
            return weights;
        }
        weights[SAND] = 1.0;
        let mut coat = |layer: usize, amount: f64| {
            let a = amount.clamp(0.0, 1.0) as f32;
            weights.iter_mut().for_each(|w| *w *= 1.0 - a);
            weights[layer] += a;
        };
        let grain = noise(p, 0.9, 33) * 0.4 + noise(p, 0.45, 34) * 0.18;
        let drift = noise(p, 6.0, 31) + noise(p, 2.1, 32) * 0.5 + grain * 0.6;
        let d = open(p);
        let line = |away: f64, half: f64| 1.0 - smooth(half, half + 0.22, away.abs());
        // outside: rippled dunes, and green where the palms stand
        coat(RIPPLES, smooth(-0.35, 0.9, drift) * smooth(2.0, -4.0, d) * 0.7);
        let green = green.iter().map(|at| 1.0 - smooth(1.6, 3.6, far(p, *at) + grain * 1.6)).fold(0.0, f64::max);
        coat(GRASS, green * smooth(-0.6, -1.6, d));
        // inside: great tiles, a border of flagstones between two red bands
        let floor = smooth(-0.2, 0.3, d);
        coat(TILES, floor);
        coat(FLAGS, floor * (1.0 - smooth(3.0, 3.2, d)));
        let r = far(p, [0.0, 0.0]);
        let middle = smooth(1.2, 1.6, d) * smooth(8.0, 8.4, r);
        // the medallion: a wheel of red rays in flagstones; a smaller one where each side begins
        coat(FLAGS, 1.0 - smooth(8.0, 8.3, r));
        let turn = p[1].atan2(p[0]);
        let rays = smooth(0.25, 0.5, (turn * 8.0).cos()) * smooth(3.5, 3.8, r) * smooth(7.0, 6.7, r);
        let camps = [-20.0, 20.0].map(|x| far(p, [x, 0.0]));
        camps.iter().for_each(|r| coat(FLAGS, 1.0 - smooth(4.6, 4.9, *r)));
        let small = camps.map(|r| line(r - 4.7, 0.35).max(1.0 - smooth(1.4, 1.7, r))).into_iter().fold(0.0, f64::max);
        let bands = line(d - 3.2, 0.4).max(line(d - 0.5, 0.35));
        let red = bands.max(line(p[0], 0.35) * middle * smooth(3.0, 3.4, d)).max(line(r - 8.0, 0.55)).max(line(r - 3.2, 0.3)).max(rays).max(small);
        coat(RED, red * floor);
        // a little sand has blown in, more of it along the edge
        coat(SAND, floor * smooth(0.75, 1.5, drift) * 0.45);
        coat(SAND, floor * smooth(1.0, -0.2, d + grain * 1.6) * 0.7);
        weights
    };
    for y in 0..whole[1] / BLOCK {
        for x in 0..whole[0] / BLOCK {
            project.paint_block([x, y], surface);
        }
    }
    project.drawn(trace, "Плиты и песок");

    let mut w = Work { all: Vec::new(), middle };
    // the stands: three in the north, one at each side
    w.put("Arenabazaar_Grandstand", 0, [0.0, up + 9.5], 0.0, 1.0, 1.2);
    w.both("Arenabazaar_Grandstand", 2, [25.5, up + 9.0], 0.0, 1.0, 1.2);
    w.both("Arenabazaar_Grandstand", 5, [across + 9.5, 4.0], -90.0, 1.0, 1.2);
    // columns at the corners and between the stands, statues beside the sides
    w.both("Arenabazaar_Columns", 0, [14.6, up + 3.0], 0.0, 0.8, 0.0);
    w.both("Arenabazaar_Columns", 0, [across + 1.5, up + 1.0], 0.0, 0.9, 0.0);
    w.both("Luxoria_Statue", 0, [across + 4.5, -9.5], -90.0, 0.8, 0.0);
    w.both("Arenabazaar_Banner", 2, [10.6, up + 1.4], 0.0, 0.9, 0.0);
    w.both("Arenabazaar_Banner", 3, [18.8, up + 1.4], 0.0, 0.9, 0.0);
    // fires along the edge
    for x in [6.0, 24.0] { w.both("Luxoria_Firepit", 2, [x, up + 0.9], 0.0, 0.8, 0.0) }
    w.both("Luxoria_Firepit", 0, [across - 1.0, up - 1.0], 0.0, 0.8, 0.0);
    w.both("Luxoria_Firepit", 2, [across - 1.2, -up + 1.2], 0.0, 0.8, 0.0);
    // the south stays low: the camera looks over it
    for (k, x) in [4.0, 11.5, 19.0, 26.0].into_iter().enumerate() { w.both("Luxoria_PottedPlant", k as u16 * 2, [x, -up - 1.8], 90.0 * k as f64, 0.55, 0.0) }
    for (k, at) in palms.iter().enumerate() {
        let turn = |salt: u32| hash(k as i32, salt as i32, 9);
        w.put(if k % 5 == 0 { "KingsCrest_ChiseledRock_Large" } else { "Luxoria_PalmTree" }, (k % 4) as u16, *at, 360.0 * turn(3), 0.8 + 0.4 * turn(4), 0.0);
    }
    println!("{} things, {:?} in all, the middle {:?}", w.all.len(), whole, middle);
    let all = std::mem::take(&mut w.all);
    project.put(&Kinds::default(), all);
    std::fs::create_dir_all(&folder)?;
    project.save(&folder).map_err(|why| format!("{why:?}"))?;
    Ok(())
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
