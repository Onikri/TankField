//! The whole ground at once: the same on both sides, what stands there keeps its place, rain takes off and lays down, one step back.
use hots_map_project::*;

const SIZE: [i32; 2] = [97, 81];
fn below(x: i32, y: i32) -> Option<i32> {
    ((0..SIZE[0]).contains(&x) && (0..SIZE[1]).contains(&y)).then_some(8 * PARTS)
}
fn map(symmetry: Symmetry) -> Project {
    let mut map = Project::new("Проба", "x", if matches!(symmetry, Symmetry::Rising | Symmetry::Falling) { At::of(40.0, 40.0) } else { At::of(48.0, 40.0) });
    map.symmetry = symmetry;
    map
}
fn layers() -> Vec<Layer> {
    let of = |texture: &str| Layer { texture: texture.into(), ..Layer::default() };
    vec![Layer { share: 0.5, soft: 0.8, ..of("grass") }, Layer { steep: [0.4, ANY[1]], ..of("rock") }]
}
fn sculpt(make: Make) -> Sculpt {
    Sculpt { rolling: Rolling { make, height: 3.0, seed: 5, ..Default::default() }, weather: Weather { rain: 0.6, slides: 0.4 }, layers: layers(), shut: Some(0.8) }
}
fn any(_: [i32; 2], k: usize) -> Option<u8> {
    Some(k as u8 + 1)
}

#[test]
fn both_sides_are_the_same_and_it_is_one_step() {
    for (k, symmetry) in Symmetry::ALL.into_iter().enumerate() {
        let mut map = map(symmetry);
        let was = (map.relief().clone(), map.paint().clone());
        let bed = Bed::new(&map, SIZE, &below);
        let made = bed.sculpt(&sculpt(Make::ALL[k % 5]), &any);
        assert!(made == bed.sculpt(&sculpt(Make::ALL[k % 5]), &any), "the same numbers make the same ground");
        map.sculpted(made.clone());
        assert!(map.settled(&was, "Рельеф"));
        let mut most = 0;
        for y in 0..SIZE[1] - 1 {
            for x in 0..SIZE[0] - 1 {
                let [i, j] = symmetry.place(At::of(x.into(), y.into()), map.middle).real().map(|k| k as i32);
                if below(i, j).is_none() {
                    continue;
                }
                let (a, b) = (made.0.height(x, y), made.0.height(i, j));
                most = most.max(a.abs());
                assert!((a - b).abs() <= 1, "{symmetry:?} {x} {y}: {a} {b}");
                // about a line that runs aslant the sides of the map are no pair: beside them other ground lies around the one place than around the other
                let is_inside = |x: i32, y: i32| (6..SIZE[0] - 6).contains(&x) && (6..SIZE[1] - 6).contains(&y);
                if !is_inside(x, y) || !is_inside(i, j) {
                    continue;
                }
                let at = At::of(f64::from(x) + 0.0625, f64::from(y) + 0.0625);
                let [i, j] = symmetry.place(at, map.middle).real().map(|k| (k * 8.0).floor() as i32);
                let (a, b) = (parts(made.1.point(x * 8, y * 8)), parts(made.1.point(i, j)));
                assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1), "{symmetry:?} {x} {y}: {a:?} {b:?}");
            }
        }
        assert!(most > PARTS, "{most}");
        map.undo();
        assert!(*map.relief() == was.0 && *map.paint() == was.1);
        map.redo();
        assert!(*map.relief() == made.0 && *map.paint() == made.1);
    }
}

#[test]
fn what_stands_there_keeps_its_ground() {
    let mut map = map(Symmetry::Turn);
    map.new_line(Line { points: vec![At::of(5.0, 40.0), At::of(90.0, 44.0)], width: Fixed::of(4.0), symmetry: Symmetry::Turn, ..Line::new(Course::Road) });
    map.put(&Kinds::default(), vec![Thing::camp(Camp::new(CampKind::Siege), At::of(30.0, 15.0), Angle::of(0.0))]);
    let (relief, _) = Bed::new(&map, SIZE, &below).sculpt(&sculpt(Make::Ridges), &any);
    for [x, y] in [[30, 15], [31, 16], [66, 65], [40, 42], [48, 42], [60, 39]] {
        assert_eq!((relief.height(x, y), relief.pass(x, y)), (0, Pass::Own), "{x} {y}");
    }
    assert!((0..97).any(|x| relief.height(x, 25) != 0));
}

#[test]
fn rain_and_slides_make_steep_ground_lie_lower_and_nothing_grows_out_of_it() {
    let map = map(Symmetry::None);
    let bed = Bed::new(&map, SIZE, &below);
    let of = |weather| bed.sculpt(&Sculpt { weather, layers: Vec::new(), ..sculpt(Make::Canyons) }, &any).0;
    let steep = |relief: &Relief| (0..96 * 80).map(|k| (k % 96, k / 96)).map(|(x, y)| (relief.height(x + 1, y) - relief.height(x, y)).abs().max((relief.height(x, y + 1) - relief.height(x, y)).abs())).max().unwrap();
    let sides = |relief: &Relief| (0..97 * 81).map(|k| relief.height(k % 97, k / 97)).fold((i32::MAX, i32::MIN), |all, is| (all.0.min(is), all.1.max(is)));
    let (dry, wet, slid) = (of(Weather::default()), of(Weather { rain: 1.0, slides: 0.0 }), of(Weather { rain: 0.0, slides: 1.0 }));
    assert!(steep(&slid) < steep(&dry), "{} {}", steep(&slid), steep(&dry));
    for relief in [&wet, &slid] {
        assert!(relief != &dry);
        assert!(sides(relief).0 >= sides(&dry).0 - 2 && sides(relief).1 <= sides(&dry).1 + 2, "{:?} {:?}", sides(relief), sides(&dry));
    }
    // a wall of the ground below stays where it is
    let wall = |x: i32, y: i32| below(x, y).map(|is| is + if x > 40 { 4 * PARTS } else { 0 });
    let relief = Bed::new(&map, SIZE, &wall).sculpt(&Sculpt { rolling: Rolling { height: 0.0, ..Default::default() }, weather: Weather { rain: 1.0, slides: 1.0 }, layers: Vec::new(), shut: None }, &any).0;
    assert!((0..81).all(|y| relief.height(40, y) == 0 && relief.height(41, y) == 0));
}

#[test]
fn textures_lie_where_they_were_told_to_and_run_into_each_other() {
    // a hill with sides of 45 degrees in the middle
    let hill = |x: i32, y: i32| below(x, y).map(|is| is + (3 * PARTS - (x - 48).abs().max((y - 40).abs()).max(7) * PARTS + 7 * PARTS).max(0));
    let map = map(Symmetry::None);
    let bare = Rolling { height: 0.0, ..Default::default() };
    let of = |layers: Vec<Layer>| Bed::new(&map, SIZE, &hill).sculpt(&Sculpt { rolling: bare, weather: Weather::default(), layers, shut: None }, &any).1;
    let paint = of(vec![Layer { texture: "rock".into(), steep: [0.5, ANY[1]], ..Default::default() }]);
    let share = |paint: &Paint, x: i32, y: i32| parts(paint.point(x * 8, y * 8))[1];
    assert_eq!((share(&paint, 48, 40), share(&paint, 10, 10)), (0, 0));
    assert!(share(&paint, 57, 40) > 9, "{}", share(&paint, 57, 40));
    // spots of half the ground: about half of it, and between a full one and an empty one there are always some in between
    let paint = of(vec![Layer { texture: "grass".into(), share: 0.5, size: 14.0, soft: 0.8, ..Default::default() }]);
    let row: Vec<i32> = (0..96 * 8).flat_map(|x| (0..5).map(move |k| (x, 40 + k * 130))).map(|(x, y)| parts(paint.point(x, y))[1]).collect();
    let mean = row.iter().sum::<i32>() as f64 / row.len() as f64 / 15.0;
    assert!((0.35..0.65).contains(&mean), "{mean}");
    let most = (0..5).flat_map(|k| (1..96 * 8).map(move |x| (x, 40 + k * 130))).map(|(x, y)| (parts(paint.point(x, y))[1] - parts(paint.point(x - 1, y))[1]).abs()).max().unwrap();
    assert!(most <= 4, "{most}");
}

#[test]
fn a_texture_goes_only_where_the_block_has_it() {
    let layers = layers();
    let names: Vec<String> = ["a", "Grass", "", "", "", "", "", "", "rock", "b"].map(String::from).to_vec();
    let of = layers_of(&layers, &names, &[([0, 0], 0), ([1, 0], 1)].into());
    assert_eq!([of([0, 0], 0), of([0, 0], 1), of([1, 0], 0), of([1, 0], 1), of([2, 0], 0), of([0, 0], 7)], [Some(1), None, None, Some(0), None, None]);
}

#[test]
fn the_new_brushes_are_the_same_on_both_sides() {
    let bumpy = |x: i32, y: i32| below(x, y).map(|is| is + ((x - 48).pow(2) + (y - 40).pow(2)) % 97 * 3);
    let all = [Does::Rough { by: 40, size: 5, seed: 3 }, Does::Wear(200), Does::Terrace { step: 256, by: 200 }, Does::Crater(400), Does::Crater(-300)];
    for symmetry in [Symmetry::None, Symmetry::Turn, Symmetry::LeftRight, Symmetry::UpDown] {
        let mut map = map(symmetry);
        for (n, does) in all.into_iter().enumerate() {
            // the last ones lie over the middle, where both sides meet
            let at = At::of(20.0 + n as f64 * 7.0, 30.0 + n as f64 * 3.0);
            let was = map.relief().clone();
            let mut stroke = Stroke::new(map.relief());
            (0..4).for_each(|_| map.dab(&mut stroke, Brush { does, radius: Fixed::of(6.0).0, soft: 128 }, at, &bumpy));
            assert!(map.stroked(stroke, "Мазок"), "{does:?}");
            assert!(*map.relief() != was);
        }
        assert!(map.ridge(Brush { does: Does::Restore, radius: Fixed::of(4.0).0, soft: 0 }, 2 * PARTS, At::of(20.0, 60.0), At::of(44.0, 66.0), 9, &bumpy, "Хребет"));
        assert!(map.relief().height(32, 63) > PARTS / 2 || map.relief().height(33, 64) > PARTS / 2);
        for (x, y) in (0..97).flat_map(|x| (0..81).map(move |y| (x, y))) {
            let [i, j] = symmetry.place(At::of(x.into(), y.into()), map.middle).real().map(|k| k as i32);
            assert!((map.relief().height(x, y) - map.relief().height(i, j)).abs() <= 1, "{symmetry:?} {x} {y}: {} {}", map.relief().height(x, y), map.relief().height(i, j));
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
