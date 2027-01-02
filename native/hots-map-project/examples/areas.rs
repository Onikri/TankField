//! Pictures of areas from above, without the engine: `cargo run -p hots-map-project --example areas -- FOLDER`. Heights are shaded, shut cells are red,
//! water is blue, circles are what grows.
use hots_map_project::*;

fn seed(name: &str, radius: f64) -> Seed {
    Seed { name: name.into(), variation: 0, radius }
}
fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let f = Fixed::of;
    let growth = |name: &str, radius: f64, every: f64, share: f64, zone: Zone| Growth { seeds: vec![seed(name, radius)], every: f(every), share: f(share), zone, ..Default::default() };
    let base = Area { seed: 7, rough: f(1.0), symmetry: Symmetry::Turn, ..Default::default() };
    let houses = |plan: Plan| Houses { plan, seeds: vec![seed("house", 3.0), seed("hut", 2.2)], road: "road".into(), middle: vec![seed("well", 1.5)], props: vec![seed("barrel", 0.5)], lamps: vec![seed("lamp", 0.4)], fence: Some(Rail { name: "fence".into(), variation: 0, ends: None, step: Some(f(3.0)) }), ..Default::default() };
    let all: Vec<(&str, Area)> = vec![
        ("forest", Area { is_shut: true, growth: vec![growth("tree", 3.0, 3.4, 0.9, Zone::All), growth("bush", 1.0, 1.8, 0.5, Zone::Edge)], ..base.clone() }),
        ("peaks", Area { is_shut: true, land: Rise { form: Form::Peaks, height: f(4.0), slope: f(8.0), size: f(12.0), wear: f(0.5), ..Default::default() }, tints: vec![Tint { texture: "rock".into(), zone: Zone::Steep, ..Default::default() }], growth: vec![growth("rock", 1.6, 4.0, 0.4, Zone::Steep)], ..base.clone() }),
        ("hills", Area { land: Rise { form: Form::Hills, height: f(2.0), slope: f(6.0), size: f(10.0), ..Default::default() }, ..base.clone() }),
        ("caves", Area { is_shut: true, land: Rise { form: Form::Caves, height: f(3.0), size: f(6.0), slope: f(2.0), ..Default::default() }, ..base.clone() }),
        ("swamp", Area { is_shut: false, water: Some(Wet { look: "w".into(), share: f(0.4), size: f(9.0), depth: f(0.6), ..Default::default() }), growth: vec![growth("reed", 0.8, 1.6, 0.7, Zone::Shore), growth("tree", 2.5, 5.0, 0.5, Zone::Dry)], ..base.clone() }),
        ("lake", Area { is_shut: true, water: Some(Wet { look: "w".into(), depth: f(1.5), ..Default::default() }), growth: vec![growth("lily", 0.8, 2.0, 0.3, Zone::Wet)], ..base.clone() }),
        ("street", Area { houses: Some(houses(Plan::Street)), ..base.clone() }),
        ("round", Area { houses: Some(houses(Plan::Round)), ..base.clone() }),
        ("blocks", Area { houses: Some(houses(Plan::Blocks)), ..base.clone() }),
    ];
    let sorts = std::env::args().nth(2).map(|family| AreaSort::ALL.into_iter().skip(14).map(|one| (one.1, Area { seed: 7, symmetry: Symmetry::Turn, ..area_of(one.0, Family::of(&family)) })).collect());
    for (name, area) in sorts.unwrap_or(all) {
        let begun = std::time::Instant::now();
        let mut project = Project::new(name, "x", At::of(64.0, 48.0));
        let points = [[18.0, 30.0], [30.0, 16.0], [52.0, 20.0], [60.0, 40.0], [50.0, 62.0], [34.0, 70.0], [16.0, 56.0]].map(|[x, y]: [f64; 2]| At::of(x, y)).to_vec();
        project.new_area(Area { points, origin: At::of(38.0, 42.0), is_bent: area.is_bent || std::env::args().nth(2).is_none(), ..area });
        project.new_line(Line { points: vec![At::of(5.0, 48.0), At::of(38.0, 44.0), At::of(90.0, 52.0), At::of(123.0, 48.0)], width: f(4.0), texture: "road".into(), ..Line::new(Course::Road) });
        let (wide, high) = (128i32, 96i32);
        let below = |x: i32, y: i32| ((0..=wide).contains(&x) && (0..=high).contains(&y)).then_some(8 * PARTS);
        let ground = Ground { below: &below, sets: &|[x, y]| ((0..wide / BLOCK).contains(&x) && (0..high / BLOCK).contains(&y)).then_some(0), layer: &|_, name| Some(match name { "road" => 1, "rock" => 2, _ => 0 }), level: &|x, y| below(x, y).map(|_| 1) };
        let mut caster = Caster::default();
        let cast = caster.cast(&project, &ground);
        let took = begun.elapsed();
        project.grow(&Kinds::default(), &caster, &|at, radius| !caster.is_covered(at, radius));
        println!("{name}: ground {took:?}, all {:?}, things {}, shut {}, pools {}", begun.elapsed(), project.all_things().count(),
            (0..wide * high).filter(|k| cast.relief.pass(k % wide, k / wide) == Pass::Shut).count(), cast.pools.len());
        const ZOOM: i32 = 8;
        let (w, h) = (wide * ZOOM, high * ZOOM);
        let mut out = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let (cx, cy) = (x / ZOOM, y / ZOOM);
                let up = |x: i32, y: i32| f64::from(cast.relief.height(x, y)) / f64::from(PARTS);
                let light = 0.55 + 0.25 * (up(cx + 1, cy) - up(cx, cy)) - 0.25 * (up(cx, cy + 1) - up(cx, cy)) + 0.05 * up(cx, cy);
                let mut color = [90.0, 120.0, 70.0];
                let share = parts(cast.paint.point(x, y));
                if share[1] > 7 { color = [170.0, 140.0, 90.0] } else if share[2] > 7 { color = [130.0, 125.0, 120.0] }
                if 8.0 + up(cx, cy) < 7.5 && cast.pools.iter().any(|pool| pool.blocks.contains(&[cx / BLOCK, cy / BLOCK])) { color = [60.0, 90.0, 170.0] }
                if cast.relief.pass(cx, cy) == Pass::Shut { color[0] = color[0] * 0.7 + 60.0 }
                let k = (((h - 1 - y) * w + x) * 3) as usize;
                (0..3).for_each(|c| out[k + c] = (color[c] * light * 1.4).clamp(0.0, 255.0) as u8);
            }
        }
        for (_, thing) in project.all_things() {
            let ([x, y], name) = (thing.at.real(), thing.what.name());
            let (radius, color) = match name { "house" => (3.0, [200, 90, 60]), "hut" => (2.2, [220, 130, 70]), "tree" => (1.6, [20, 80, 30]), "rock" => (1.2, [70, 70, 80]), "well" => (1.5, [120, 200, 230]), "lamp" => (0.4, [255, 240, 120]), "fence" => (0.4, [70, 40, 20]), "reed" => (0.5, [60, 140, 60]), "lily" => (0.6, [150, 220, 120]), _ => (0.6, [40, 110, 40]) };
            let steps = 40;
            let mut dot = |x: f64, y: f64| {
                let (i, j) = ((x * f64::from(ZOOM)) as i32, h - 1 - (y * f64::from(ZOOM)) as i32);
                if (0..w).contains(&i) && (0..h).contains(&j) { (0..3).for_each(|c| out[((j * w + i) * 3) as usize + c] = color[c]) }
            };
            for r in 0..=(radius * f64::from(ZOOM)) as i32 {
                for k in 0..steps { let (sin, cos) = (f64::from(k) / f64::from(steps) * std::f64::consts::TAU).sin_cos(); dot(x + f64::from(r) / f64::from(ZOOM) * cos, y + f64::from(r) / f64::from(ZOOM) * sin) }
            }
            let (sin, cos) = thing.facing.degrees().to_radians().sin_cos();
            for r in 0..12 { dot(x + (radius + f64::from(r) / 8.0) * cos, y + (radius + f64::from(r) / 8.0) * sin) }
        }
        std::fs::write(folder.join(format!("{name}.ppm")), [format!("P6 {w} {h} 255\n").into_bytes(), out].concat()).unwrap();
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
