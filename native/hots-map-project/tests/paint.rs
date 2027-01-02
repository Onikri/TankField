//! The paint over the ground: alike on both sides, never more than whole, the way back, the file.
use hots_map_project::*;

const WIDE: i32 = 40;
/// Five blocks by five; the uppermost row has another set.
fn sets([x, y]: [i32; 2]) -> Option<usize> {
    ((0..5).contains(&x) && (0..5).contains(&y)).then_some(usize::from(y == 4))
}
fn plain(at: [i32; 2]) -> Option<usize> {
    sets(at).map(|_| 0)
}
fn map(symmetry: Symmetry) -> Project {
    let mut map = Project::new("Проба", "tank-field", At::of(20.0, 20.0));
    map.symmetry = symmetry;
    map
}
fn pencil(does: Dyes, radius: f64, soft: i32, force: i32) -> Pencil {
    Pencil { does, radius: Fixed::of(radius).0, soft, force }
}
fn put(layer: u8) -> Dyes {
    Dyes::Put([Some(layer); 8])
}
fn once(map: &mut Project, pencil: Pencil, shape: Shape, sets: Sets) -> bool {
    let mut trace = Trace::new(map.paint());
    map.draw(&mut trace, pencil, shape, sets);
    map.drawn(trace, "Мазок")
}

#[test]
fn both_sides_are_alike_a_point_is_whole_and_every_stroke_goes_back() {
    let strokes = [
        (put(3), Shape::Way(At::of(9.3, 12.1), At::of(14.7, 13.9)), 200),
        (put(5), Shape::Way(At::of(12.0, 11.0), At::of(12.0, 19.5)), 90),
        (put(7), Shape::Area(At::of(16.0, 7.0), At::of(8.2, 15.3)), 256),
        (Dyes::Soften(Alike::of(&[])), Shape::Way(At::of(9.0, 9.0), At::of(16.0, 16.0)), 256),
        (Dyes::Wipe, Shape::Way(At::of(11.0, 14.0), At::of(12.0, 14.0)), 180),
    ];
    for symmetry in Symmetry::ALL {
        let mut map = map(symmetry);
        let mut were = vec![map.paint().clone()];
        for (does, shape, force) in strokes {
            assert!(once(&mut map, pencil(does, 2.3, 128, force), shape, &plain), "{does:?}");
            were.push(map.paint().clone());
        }
        let mut painted = 0;
        for y in 0..WIDE * POINTS {
            for x in 0..WIDE * POINTS {
                let point = map.paint().point(x, y);
                assert!(parts(point).iter().sum::<i32>() <= WHOLE);
                painted += i32::from(point != 0);
                let middle = |k: i32| (f64::from(k) + 0.5) / f64::from(POINTS);
                let [a, b] = symmetry.place(At::of(middle(x), middle(y)), map.middle).real().map(|k| (k * f64::from(POINTS)).floor() as i32);
                assert_eq!(point, map.paint().point(a, b), "{symmetry:?} {x} {y}");
            }
        }
        assert!(painted > 1000);
        for was in were.iter().rev().skip(1) {
            assert!(map.undo().is_empty());
            assert_eq!(map.paint(), was);
        }
        assert!(map.paint().is_empty());
        map.go_to(strokes.len());
        assert_eq!(map.paint(), were.last().unwrap());
    }
}

#[test]
fn a_stroke_covers_once_however_often_it_goes_over_a_place() {
    let (at, half) = (At::of(20.0, 20.0), pencil(put(2), 3.0, 0, 128));
    let mut one = map(Symmetry::None);
    let mut trace = Trace::new(one.paint());
    for _ in 0..20 {
        one.draw(&mut trace, half, Shape::Way(at, at), &plain);
    }
    assert!(one.drawn(trace, "Мазок"));
    assert_eq!(parts(one.paint().point(160, 160))[2], 8); // half of 15, the ground keeps 7
    assert!(once(&mut one, half, Shape::Way(at, at), &plain));
    assert!((11..=12).contains(&parts(one.paint().point(160, 160))[2]));
    // whole: nothing of the ground is left; wiped whole: nothing of the paint
    assert!(once(&mut one, pencil(put(2), 3.0, 0, 256), Shape::Way(at, at), &plain));
    assert_eq!(one.paint().point(160, 160), 15 << 8);
    assert!(once(&mut one, pencil(Dyes::Wipe, 9.0, 0, 256), Shape::Way(at, at), &plain));
    assert!(one.paint().is_empty());
    // the same again changes nothing and is no step
    assert!(!once(&mut one, pencil(Dyes::Wipe, 9.0, 0, 256), Shape::Way(at, at), &plain));
}

#[test]
fn a_block_whose_set_has_not_the_texture_stays_and_nothing_goes_off_the_map() {
    let mut map = map(Symmetry::None);
    let mut layers = [None; 8];
    layers[0] = Some(6);
    let all = Shape::Area(At::of(-20.0, -20.0), At::of(80.0, 80.0));
    assert!(once(&mut map, pencil(Dyes::Put(layers), 1.0, 0, 256), all, &sets));
    assert_eq!(map.paint().coats().count(), 20);
    assert_eq!((map.paint().point(0, 0), map.paint().point(0, 4 * SIDE), map.paint().point(-1, 0)), (15 << 24, 0, 0));
    layers[1] = Some(1);
    assert!(once(&mut map, pencil(Dyes::Put(layers), 1.0, 0, 256), all, &sets));
    assert_eq!((map.paint().point(0, 4 * SIDE), map.paint().coats().count()), (15 << 4, 25));
    // where two sets meet nothing runs over
    assert!(!once(&mut map, pencil(Dyes::Soften(Alike::of(&[])), 5.0, 0, 256), Shape::Way(At::of(4.0, 32.0), At::of(30.0, 32.0)), &sets));
    // ... but what both of them have does: the 6 of the one is the 2 of the other
    let mut names = vec![String::new(); 64];
    (names[6], names[10]) = ("grass".into(), "Grass".into());
    assert!(once(&mut map, pencil(Dyes::Soften(Alike::of(&names)), 5.0, 0, 256), Shape::Way(At::of(4.0, 32.0), At::of(30.0, 32.0)), &sets));
    let part = |point: u32, layer: u32| point >> (4 * layer) & 15;
    let over = map.paint().point(100, 4 * SIDE);
    assert!(part(over, 2) > 0 && part(over, 2) < 15 && part(over, 6) == 0, "{over:x}");
}

#[test]
fn the_paint_is_written_down_and_read_again_with_its_history() {
    let folder = std::env::temp_dir().join(format!("hots-map-paint-{}", std::process::id()));
    let mut map = map(Symmetry::Turn);
    let way = Shape::Way(At::of(6.0, 8.0), At::of(17.0, 12.0));
    assert!(once(&mut map, pencil(put(1), 2.0, 200, 256), way, &plain));
    assert!(map.swap(1, Some("storm_ravencourt_6"), "Текстура"));
    assert!(!map.swap(1, Some("storm_ravencourt_6"), "Текстура"));
    assert!(map.swap(1, Some("StormEgyptWorld2"), "Текстура"));
    assert!(once(&mut map, pencil(Dyes::Soften(Alike::of(&[])), 2.0, 200, 256), way, &plain));
    map.undo();
    map.undo();
    map.save(&folder).unwrap();
    let mut again = Project::open(&folder).unwrap();
    assert_eq!(again, map);
    assert_eq!(again.paint().textures()[&1], "storm_ravencourt_6");
    again.go_to(4);
    map.go_to(4);
    assert_eq!(again.paint(), map.paint());
    assert_eq!(again.paint().textures()[&1], "StormEgyptWorld2");
    map.go_to(0);
    map.save(&folder).unwrap();
    assert!(Project::open(&folder).unwrap().paint().is_empty());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_mix_is_alike_on_both_sides_and_lies_the_same_however_it_is_drawn() {
    for mix in &MIXES {
        assert!(!mix.stains.is_empty() && mix.stains.len() <= MOST_STAINS, "{}", mix.key);
        assert!(MIXES.iter().filter(|other| other.key == mix.key).count() == 1);
    }
    for mix in ["path", "ruts", "cobbles", "cliff", "furrows", "gravel", "dry"].map(|key| Mix::of(key).unwrap()) {
        let mut stains = [None; MOST_STAINS];
        for (k, (_, form, size, share, force)) in mix.stains.iter().enumerate() {
            stains[k] = Some(Stain { layers: [Some(k as u8 + 1); 8], grain: Grain::new(*form, *size, *share), force: (force * 256.0) as i32 });
        }
        let of = Dyes::Mix(stains);
        let (mut one, mut two) = (map(Symmetry::Turn), map(Symmetry::Turn));
        assert!(once(&mut one, pencil(of, 2.5, 180, 256), Shape::Way(At::of(6.0, 9.0), At::of(15.0, 9.0)), &plain));
        // the same way in two pieces, there and back
        let mut trace = Trace::new(two.paint());
        for (a, b) in [(6.0, 11.0), (11.0, 15.0), (15.0, 6.0)] {
            two.draw(&mut trace, pencil(of, 2.5, 180, 256), Shape::Way(At::of(a, 9.0), At::of(b, 9.0)), &plain);
        }
        two.drawn(trace, "Мазок");
        let mut seen = [0; 8];
        for y in 0..WIDE * POINTS {
            for x in 0..WIDE * POINTS {
                let point = one.paint().point(x, y);
                assert_eq!(point, two.paint().point(x, y), "{} {x} {y}", mix.key);
                assert_eq!(point, one.paint().point(WIDE * POINTS - 1 - x, WIDE * POINTS - 1 - y), "{} {x} {y}", mix.key);
                let all = parts(point);
                assert!(all.iter().sum::<i32>() <= WHOLE);
                (0..8).for_each(|k| seen[k] += i32::from(all[k] > 3));
            }
        }
        for k in 1..=mix.stains.len() {
            assert!(seen[k] > 60, "{}: of the texture {k} nothing is seen: {seen:?}", mix.key);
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
