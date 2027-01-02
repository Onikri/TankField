//! Roads and rivers over the ground: what lay under one comes back when it goes, both sides are alike, the way back, the file. Strewn things and prefabs.
use hots_map_project::*;
use std::collections::BTreeSet;

const WIDE: i32 = 64;
fn below(x: i32, y: i32) -> Option<i32> {
    ((0..=WIDE).contains(&x) && (0..=WIDE).contains(&y)).then_some(8 * PARTS)
}
/// The highest row of blocks has another set, and there is no road in it.
fn sets([x, y]: [i32; 2]) -> Option<usize> {
    ((0..8).contains(&x) && (0..8).contains(&y)).then_some(usize::from(y == 7))
}
fn layer(set: usize, name: &str) -> Option<u8> {
    ["grass", "road", "mud", "sand"].iter().position(|one| *one == name).map(|k| k as u8).filter(|_| set == 0)
}
const GROUND: Ground = Ground { below: &below, sets: &sets, layer: &layer, level: &level };
fn level(x: i32, y: i32) -> Option<u8> {
    below(x, y).map(|_| 1)
}

fn map(symmetry: Symmetry) -> Project {
    let mut map = Project::new("Проба", "tank-field", At::of(32.0, 32.0));
    map.symmetry = symmetry;
    map
}
fn line(course: Course, points: &[(f64, f64)], symmetry: Symmetry) -> Line {
    let points = points.iter().map(|(x, y)| At::of(*x, *y)).collect();
    let texture = if course == Course::Road { "road" } else { "mud" };
    Line { points, symmetry, texture: texture.into(), shore: "sand".into(), water: "Water".into(), ..Line::new(course) }
}
fn add(map: &mut Project, line: Line) -> Id {
    let id = map.new_line(line);
    assert!(map.bent(id, None, "Линия"));
    id
}
/// The hand's work under the lines: a hill and a patch of paint.
fn worked(symmetry: Symmetry) -> Project {
    let mut map = map(symmetry);
    let mut stroke = Stroke::new(map.relief());
    map.dab(&mut stroke, Brush { does: Does::Raise(500), radius: Fixed::of(5.0).0, soft: 128 }, At::of(20.0, 20.0), &below);
    assert!(map.stroked(stroke, "Холм"));
    let mut trace = Trace::new(map.paint());
    map.draw(&mut trace, Pencil { does: Dyes::Put([Some(0); 8]), radius: Fixed::of(3.0).0, soft: 128, force: 256 }, Shape::Way(At::of(10.0, 20.0), At::of(30.0, 20.0)), &sets);
    assert!(map.drawn(trace, "Трава"));
    map
}
fn cast(map: &Project) -> Cast {
    Caster::default().cast(map, &GROUND)
}

#[test]
fn a_road_moved_away_gives_back_what_lay_under_it() {
    let mut map = worked(Symmetry::None);
    let before = cast(&map);
    assert_eq!((&before.relief, &before.paint), (map.relief(), map.paint()));
    let id = add(&mut map, line(Course::Road, &[(8.0, 20.0), (20.0, 21.0), (40.0, 20.0)], Symmetry::None));
    // one that keeps what it knows and one that begins anew say the same
    let mut caster = Caster::default();
    let there = caster.cast(&map, &GROUND);
    assert_eq!(there, cast(&map));
    assert_ne!(there.paint, before.paint);
    assert_ne!(there.relief, before.relief);
    assert_eq!(parts(there.paint.point(25 * POINTS, 20 * POINTS + 2)), [0, WHOLE, 0, 0, 0, 0, 0, 0]);

    let was = map.line(id).cloned();
    map.bend(id, was.as_ref().map(|line| line.moved(At::of(0.0, 25.0))));
    assert!(map.bent(id, was, "Сдвинуть дорогу"));
    let away = caster.cast(&map, &GROUND);
    assert_eq!(away, cast(&map));
    for y in 0..33 * POINTS {
        for x in 0..WIDE * POINTS {
            assert_eq!(away.paint.point(x, y), before.paint.point(x, y), "{x} {y}");
        }
    }
    for y in 0..=33 {
        for x in 0..=WIDE {
            assert_eq!(away.relief.height(x, y), before.relief.height(x, y));
        }
    }
    map.undo();
    assert_eq!(caster.cast(&map, &GROUND), there);
    map.undo();
    assert_eq!(caster.cast(&map, &GROUND), before);
    map.redo();
    assert_eq!(caster.cast(&map, &GROUND), there);
}

#[test]
fn both_sides_are_alike() {
    for symmetry in Symmetry::ALL.into_iter().skip(1) {
        let mut map = worked(symmetry);
        add(&mut map, line(Course::River, &[(6.0, 10.0), (14.0, 22.0), (22.0, 12.0)], symmetry));
        add(&mut map, line(Course::Road, &[(5.0, 18.0), (18.0, 17.0), (25.0, 26.0)], symmetry));
        // all blocks have one set here: the other side of a block has to have what this one has
        let plain = |at: [i32; 2]| sets(at).map(|_| 0);
        let cast = Caster::default().cast(&map, &Ground { sets: &plain, ..GROUND });
        let there = |x: f64, y: f64| symmetry.place(At::of(x, y), map.middle).real();
        let mut unlike = 0;
        for y in 0..=WIDE {
            for x in 0..=WIDE {
                let [a, b] = there(x.into(), y.into()).map(|k| k as i32);
                unlike += i32::from((cast.relief.height(x, y) - cast.relief.height(a, b)).abs() > 1);
            }
        }
        for y in 0..WIDE * POINTS {
            for x in 0..WIDE * POINTS {
                let middle = |k: i32| (f64::from(k) + 0.5) / f64::from(POINTS);
                let [a, b] = there(middle(x), middle(y)).map(|k| (k * f64::from(POINTS)).floor() as i32);
                let (one, other) = (parts(cast.paint.point(x, y)), parts(cast.paint.point(a, b)));
                unlike += i32::from(one.iter().zip(other).any(|(a, b)| (a - b).abs() > 1));
            }
        }
        assert_eq!(unlike, 0, "{symmetry:?}");
    }
}

#[test]
fn a_river_has_a_bed_banks_water_and_a_ford_where_a_road_crosses_it() {
    let mut map = map(Symmetry::None);
    let river = line(Course::River, &[(8.0, 28.0), (56.0, 28.0)], Symmetry::None);
    let id = add(&mut map, river.clone());
    let alone = cast(&map);
    let height = |cast: &Cast, x, y| f64::from(8 * PARTS + cast.relief.height(x, y)) / f64::from(PARTS);
    assert!((height(&alone, 32, 28) - 6.5).abs() < 0.01, "{}", height(&alone, 32, 28));
    assert_eq!(alone.relief.height(32, 45), 0);
    assert_eq!((alone.relief.pass(32, 28), alone.relief.pass(32, 45)), (Pass::Shut, Pass::Own));
    let [pool] = &alone.pools[..] else { panic!("{:?}", alone.pools) };
    assert_eq!((pool.water.as_str(), pool.surface), ("Water", Fixed::of(7.5)));
    // wherever the ground is lower than the water there is water
    for y in 0..=WIDE {
        for x in 0..=WIDE {
            if height(&alone, x, y) < 7.5 {
                assert!(pool.blocks.contains(&[(x / 8).min(7), (y / 8).min(7)]), "{x} {y}");
            }
        }
    }
    add(&mut map, line(Course::Road, &[(32.0, 10.0), (32.0, 46.0)], Symmetry::None));
    let crossed = cast(&map);
    assert_eq!(crossed.relief.pass(32, 28), Pass::Own);
    let ford = height(&crossed, 32, 28);
    assert!((7.2..7.5).contains(&ford), "{ford}");
    assert_eq!(crossed.relief.pass(20, 28), Pass::Shut);
    // the road can be walked: no step on it is steeper than the ground's own slopes
    for y in 11..46 {
        assert!((height(&crossed, 32, y) - height(&crossed, 32, y - 1)).abs() < 0.5, "{y}");
    }
    // of another height and look in the same blocks: the first one keeps them
    add(&mut map, Line { surface: Fixed::of(7.0), ..river.moved(At::of(0.0, 3.0)) });
    let two = cast(&map);
    let mut seen = BTreeSet::new();
    assert!(two.pools.iter().flat_map(|pool| &pool.blocks).all(|block| seen.insert(*block)));
    assert!(map.line(id).is_some());
}

#[test]
fn the_file_keeps_the_lines_and_a_line_is_found_under_the_pointer() {
    let mut map = worked(Symmetry::Turn);
    let road = line(Course::Road, &[(8.0, 20.0), (20.0, 30.0), (40.0, 20.0)], Symmetry::Turn);
    let id = add(&mut map, road.clone());
    let gone = add(&mut map, line(Course::River, &[(8.0, 40.0), (40.0, 40.0)], Symmetry::None));
    let was = map.line(gone).cloned();
    map.bend(gone, None);
    assert!(map.bent(gone, was, "Убрать"));
    let folder = std::env::temp_dir().join(format!("hots-map-lines-{}", std::process::id()));
    map.save(&folder).unwrap();
    let mut again = Project::open(&folder).unwrap();
    assert_eq!(again.line(id), Some(&road));
    assert_eq!(cast(&again), cast(&map));
    again.undo();
    assert!(again.line(gone).is_some());
    // a new thing takes no number of a line
    assert!(again.new_line(Line::default()).0 > gone.0);
    let _ = std::fs::remove_dir_all(&folder);

    let (far, next) = road.from(At::of(20.0, 30.0)).unwrap();
    assert!(far < 0.01 && next == 1);
    assert_eq!(road.from(At::of(39.0, 21.0)).unwrap().1, 2);
    assert!(road.from(At::of(60.0, 60.0)).unwrap().0 > 20.0);
}

#[test]
fn strewn_things_keep_apart_and_a_stroke_is_one_step() {
    let mut map = map(Symmetry::Turn);
    let kinds = Kinds::default();
    let seeds = [Seed { name: "A".into(), variation: 1, radius: 0.5 }, Seed { name: "B".into(), variation: 0, radius: 0.3 }];
    let how = Strew { radius: 6.0, every: 1.5, sizes: [0.8, 1.2], is_turned: true };
    let mut chance = Chance(5);
    let from = map.history().done();
    for step in 0..6 {
        let there: Vec<At> = map.things().map(|(_, thing)| thing.at).collect();
        let is_free = |at: At, radius: f64| at.real()[0] + radius < 30.0;
        let new = strew(&mut chance, &seeds, how, At::of(12.0 + f64::from(step) * 3.0, 12.0), &there, &is_free);
        if !new.is_empty() {
            map.put(&kinds, new);
        }
    }
    let places: Vec<[f64; 2]> = map.things().map(|(_, thing)| thing.at.real()).collect();
    assert!(places.len() > 60, "{}", places.len());
    for (k, a) in places.iter().enumerate() {
        for b in &places[..k] {
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 1.49);
        }
    }
    map.join_steps(from, "Россыпь");
    assert_eq!(map.history().done(), from + 1);
    let all: Vec<_> = map.things().map(|(id, thing)| (id, thing.clone())).collect();
    map.undo();
    assert_eq!(map.len(), 0);
    map.redo();
    assert_eq!(map.things().map(|(id, thing)| (id, thing.clone())).collect::<Vec<_>>(), all);
}

#[test]
fn prefabs_lie_in_a_folder_and_none_takes_the_place_of_another() {
    let folder = std::env::temp_dir().join(format!("hots-map-prefabs-{}", std::process::id()));
    let thing = Thing::decor(Decor { name: "Fence".into(), variation: 2, scale: Fixed::of(1.0), height: Fixed(0), solid: None }, At::of(3.0, 4.0), Angle::of(90.0));
    let one = Prefab::new("Двор: угол", Clip::one(thing));
    let (a, b) = (one.save(&folder).unwrap(), one.save(&folder).unwrap());
    assert_ne!(a, b);
    std::fs::write(folder.join("чужое.json"), "не то").unwrap();
    let all = Prefab::all_in(&folder);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|(_, prefab)| *prefab == one));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_baked_road_looks_the_same_and_can_be_painted_over() {
    let mut map = worked(Symmetry::Turn);
    let id = add(&mut map, line(Course::Road, &[(8.0, 20.0), (20.0, 21.0), (40.0, 20.0)], Symmetry::Turn));
    let (was, before) = (cast(&map), map.clone());
    let alone = Caster::alone(&map, &GROUND, id);
    assert!(map.bake(id, &alone, "Запечь"));
    assert_eq!((map.relief(), map.paint(), map.lines().count()), (&was.relief, &was.paint, 0));
    assert_eq!(cast(&map), was);
    map.undo();
    assert_eq!((map.relief(), map.paint(), map.line(id)), (before.relief(), before.paint(), before.line(id)));
    assert!(!map.bake(Id(999), &alone, "Запечь"));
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
