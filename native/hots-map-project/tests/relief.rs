//! The ground: every brush alike on both sides, a step with its shut side, the way back, the file.
use hots_map_project::*;

const WIDE: i32 = 40;
/// A ground that is not flat and is the same on both sides, 8 cells high.
fn below(x: i32, y: i32) -> Option<i32> {
    ((0..=WIDE).contains(&x) && (0..=WIDE).contains(&y)).then(|| 8 * PARTS + ((x - 20).abs() + (y - 20).abs()) * 3)
}
fn flat(x: i32, y: i32) -> Option<i32> {
    below(x, y).map(|_| 8 * PARTS)
}
fn map(symmetry: Symmetry) -> Project {
    let mut map = Project::new("Проба", "tank-field", At::of(20.0, 20.0));
    map.symmetry = symmetry;
    map
}
fn brush(does: Does, radius: f64, soft: i32) -> Brush {
    Brush { does, radius: Fixed::of(radius).0, soft }
}
fn total(map: &Project, below: Below, x: i32, y: i32) -> i32 {
    below(x, y).unwrap() + map.relief().height(x, y)
}

#[test]
fn every_brush_is_the_same_on_both_sides_and_goes_back() {
    let all = [Does::Raise(300), Does::Raise(-700), Does::Level { to: 9 * PARTS, by: 100 }, Does::Smooth(200), Does::Step(10 * PARTS), Does::Pass(Pass::Shut), Does::Restore, Does::Pass(Pass::Open)];
    for symmetry in Symmetry::ALL {
        let mut map = map(symmetry);
        let mut were = vec![map.relief().clone()];
        for (k, does) in all.into_iter().enumerate() {
            let mut stroke = Stroke::new(map.relief());
            for step in 0..5 {
                let at = At::of(9.3 + f64::from(step) * 0.7 + k as f64 * 0.4, 12.1 + f64::from(step) * 0.45);
                map.dab(&mut stroke, brush(does, 3.4, 128), at, &below);
            }
            assert!(map.stroked(stroke, "Мазок"), "{does:?}");
            were.push(map.relief().clone());
        }
        assert!(map.slope(brush(Does::Restore, 2.0, 128), At::of(8.0, 9.0), At::of(15.0, 13.0), &below, "Склон"));
        were.push(map.relief().clone());
        for y in 0..=WIDE {
            for x in 0..=WIDE {
                let there = |x: f64, y: f64| symmetry.place(At::of(x, y), map.middle).real();
                let [a, b] = there(x.into(), y.into()).map(|k| k as i32);
                assert_eq!(map.relief().height(x, y), map.relief().height(a, b), "{symmetry:?} {x} {y}");
                if x < WIDE && y < WIDE {
                    let [a, b] = there(f64::from(x) + 0.5, f64::from(y) + 0.5).map(|k| k.floor() as i32);
                    assert_eq!(map.relief().pass(x, y), map.relief().pass(a, b), "{symmetry:?} {x} {y}");
                }
            }
        }
        for was in were.iter().rev().skip(1) {
            assert!(map.undo().is_empty());
            assert_eq!(map.relief(), was);
        }
        assert!(map.relief().is_empty());
        map.go_to(4);
        assert_eq!(map.relief(), &were[4]);
        map.go_to(all.len() + 1);
        assert_eq!(map.relief(), were.last().unwrap());
    }
}

#[test]
fn a_step_is_shut_at_its_side_only_and_a_slope_opens_it() {
    let mut map = map(Symmetry::None);
    let mut stroke = Stroke::new(map.relief());
    for x in [15.0, 17.0, 19.0] {
        map.dab(&mut stroke, brush(Does::Step(10 * PARTS), 4.0, 0), At::of(x, 20.0), &flat);
    }
    assert!(map.stroked(stroke, "Ступень"));
    for y in 0..WIDE {
        for x in 0..WIDE {
            let corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[i, j]| total(&map, &flat, x + i, y + j));
            let is_side = corners.iter().any(|h| *h != corners[0]);
            assert_eq!(map.relief().pass(x, y) == Pass::Shut, is_side, "{x} {y}");
        }
    }
    // a second part of the same height beside it: no wall between them
    let mut stroke = Stroke::new(map.relief());
    map.dab(&mut stroke, brush(Does::Step(10 * PARTS), 4.0, 0), At::of(24.0, 20.0), &flat);
    assert!(map.stroked(stroke, "Ступень"));
    assert!((14..26).all(|x| map.relief().pass(x, 20) == Pass::Own));
    // from the ground up to it
    assert!(map.slope(brush(Does::Restore, 2.0, 0), At::of(4.0, 20.0), At::of(13.0, 20.0), &flat, "Склон"));
    assert!((3..20).all(|x| map.relief().pass(x, 20) != Pass::Shut));
    let heights: Vec<i32> = (4..=13).map(|x| total(&map, &flat, x, 20)).collect();
    assert_eq!((heights[0], heights[9]), (8 * PARTS, 10 * PARTS));
    assert!(heights.windows(2).all(|two| (0..=60).contains(&(two[1] - two[0]))), "{heights:?}");
}

#[test]
fn the_brush_goes_no_higher_than_the_games_own_maps_and_not_off_the_map() {
    let mut map = map(Symmetry::None);
    let mut stroke = Stroke::new(map.relief());
    for _ in 0..100 {
        map.dab(&mut stroke, brush(Does::Raise(256), 6.0, 256), At::of(1.0, 1.0), &below);
        map.dab(&mut stroke, brush(Does::Raise(-256), 6.0, 256), At::of(30.0, 30.0), &below);
    }
    assert_eq!((total(&map, &below, 1, 1), total(&map, &below, 30, 30)), (HIGHEST, LOWEST));
    assert_eq!(map.relief().height(-1, 1), 0);
    map.unstroked(stroke);
    assert!(map.relief().is_empty());
}

#[test]
fn the_ground_is_written_down_and_read_again_with_its_history() {
    let folder = std::env::temp_dir().join(format!("hots-map-relief-{}", std::process::id()));
    let mut map = map(Symmetry::Turn);
    for (k, does) in [Does::Raise(500), Does::Step(6 * PARTS), Does::Pass(Pass::Open)].into_iter().enumerate() {
        let mut stroke = Stroke::new(map.relief());
        map.dab(&mut stroke, brush(does, 3.0, 100), At::of(10.0 + k as f64, 12.0), &below);
        map.stroked(stroke, "Мазок");
    }
    map.undo();
    map.save(&folder).unwrap();
    let mut again = Project::open(&folder).unwrap();
    assert_eq!(again, map);
    again.redo();
    map.redo();
    assert_eq!(again.relief(), map.relief());
    // the ground as it was: the old file does not come back
    map.go_to(0);
    map.save(&folder).unwrap();
    assert!(Project::open(&folder).unwrap().relief().is_empty());
    std::fs::remove_dir_all(&folder).unwrap();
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
