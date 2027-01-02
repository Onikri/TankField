//! Pictures of a whole ground made of noise, rain and textures, without the engine: `cargo run -p hots-map-project --example sculpt -- FOLDER`.
//! Lit from the upper left; shut cells are red.
use hots_map_project::*;

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let [wide, high] = [161, 121];
    let below = |x: i32, y: i32| ((0..wide).contains(&x) && (0..high).contains(&y)).then_some(8 * PARTS);
    let mut project = Project::new("x", "x", At::of(80.0, 60.0));
    project.symmetry = Symmetry::Turn;
    let points = [[8.0, 60.0], [40.0, 72.0], [80.0, 60.0], [120.0, 48.0], [152.0, 60.0]].map(|[x, y]: [f64; 2]| At::of(x, y)).to_vec();
    project.new_line(Line { points, width: Fixed::of(5.0), texture: "road".into(), ..Line::new(Course::Road) });
    let layer = |texture: &str| Layer { texture: texture.into(), ..Layer::default() };
    let layers = vec![
        Layer { share: 0.5, size: 20.0, soft: 0.8, ..layer("grass") }, Layer { share: 0.3, size: 11.0, soft: 0.7, force: 0.9, ..layer("earth") },
        Layer { hollow: 0.8, soft: 0.6, force: 0.85, ..layer("mud") }, Layer { steep: [0.75, ANY[1]], soft: 0.45, ..layer("rock") },
    ];
    let tones = [[96.0, 112.0, 62.0], [70.0, 104.0, 40.0], [150.0, 118.0, 74.0], [84.0, 66.0, 46.0], [140.0, 138.0, 134.0]];
    let wear = Weather { rain: 0.6, slides: 0.3 };
    let mut all: Vec<(String, Sculpt)> = Vec::new();
    for make in Make::ALL {
        let rolling = Rolling { make, height: 3.5, ..Rolling::default() };
        for (word, weather) in [("dry", Weather::default()), ("rain", wear)] {
            all.push((format!("{make:?}-{word}").to_lowercase(), Sculpt { rolling, weather, layers: layers.clone(), shut: Some(1.0) }));
        }
    }
    for (name, sculpt) in all {
        let begun = std::time::Instant::now();
        let bed = Bed::new(&project, [wide, high], &below);
        let (relief, paint) = bed.sculpt(&sculpt, &|_, k| Some(k as u8 + 1));
        let took = begun.elapsed();
        const ZOOM: i32 = 8;
        let (w, h) = ((wide - 1) * ZOOM, (high - 1) * ZOOM);
        let up = |x: f64, y: f64| {
            let (i, j) = (x.floor(), y.floor());
            let of = |a: i32, b: i32| f64::from(relief.height(i as i32 + a, j as i32 + b)) / f64::from(PARTS);
            (of(0, 0) * (1.0 - x + i) + of(1, 0) * (x - i)) * (1.0 - y + j) + (of(0, 1) * (1.0 - x + i) + of(1, 1) * (x - i)) * (y - j)
        };
        let mut out = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let [px, py] = [x, y].map(|k| (f64::from(k) + 0.5) / f64::from(ZOOM));
                let share = parts(paint.point(x, y));
                let rest = 15 - share.iter().sum::<i32>();
                let mut color = [0, 1, 2].map(|c| (tones[0][c] * f64::from(rest) + (1..5).map(|k| tones[k][c] * f64::from(share[k])).sum::<f64>()) / 15.0);
                if relief.pass(px as i32, py as i32) == Pass::Shut {
                    color[0] = color[0] * 0.8 + 50.0;
                }
                let light = 1.0 + 0.5 * (up(px + 0.5, py) - up(px - 0.5, py)) - 0.5 * (up(px, py + 0.5) - up(px, py - 0.5));
                let k = (((h - 1 - y) * w + x) * 3) as usize;
                (0..3).for_each(|c| out[k + c] = (color[c] * light.clamp(0.3, 1.8)).clamp(0.0, 255.0) as u8);
            }
        }
        let mut file = format!("P6 {w} {h} 255\n").into_bytes();
        file.extend(out);
        std::fs::write(folder.join(format!("{name}.ppm")), file).expect("written");
        let shut = (0..wide * high).filter(|k| relief.pass(k % wide, k / wide) == Pass::Shut).count();
        println!("{name}: {took:?}, shut {shut}");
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
