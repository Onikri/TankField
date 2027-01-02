//! Areas, a ground of one's own and whole new maps: what they promise to the editor.
use hots_map_project::*;

fn flat() -> impl Fn(i32, i32) -> Option<i32> {
    |x, y| ((0..=256).contains(&x) && (0..=256).contains(&y)).then_some(8 * PARTS)
}
/// Cast and grown, as the client does it.
fn grown(project: &mut Project) -> Cast {
    let (below, mut caster) = (flat(), Caster::default());
    let cast = caster.cast(project, &Ground { below: &below, sets: &|_| Some(0), layer: &|_, name| Some(name.len() as u8 % 8), level: &|x, y| below(x, y).map(|_| 1) });
    project.grow(&Kinds::default(), &caster, &|at, radius| !caster.is_covered(at, radius));
    cast
}
fn things(project: &Project) -> Vec<(Id, Thing)> {
    project.all_things().map(|(id, thing)| (id, thing.clone())).collect()
}
fn forest(at: [f64; 2]) -> Project {
    let mut project = Project::new("Проба", "own-100x68-StormKingsCrestGardens-6-7", At::of(96.0, 80.0));
    let mut area = area_of(AreaSort::Forest, &FAMILIES[0]).round(At::of(at[0], at[1]), 12.0);
    area.symmetry = Symmetry::Turn;
    project.new_area(area);
    project
}
fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("hots-areas-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn the_same_area_grows_the_same() {
    let (mut a, mut b) = (forest([70.0, 70.0]), forest([70.0, 70.0]));
    grown(&mut a);
    grown(&mut b);
    assert!(a.all_things().count() > 40, "{}", a.all_things().count());
    assert_eq!(things(&a), things(&b));
    // nothing of it is the hand's, and casting it once more changes nothing
    assert_eq!(a.things().count(), 0);
    let before = things(&a);
    grown(&mut a);
    assert_eq!(things(&a), before);
}
#[test]
fn an_area_is_taken_back_and_done_again() {
    let mut project = forest([70.0, 70.0]);
    let id = project.areas().next().unwrap().0;
    assert!(project.remade(id, None, "Лес"));
    grown(&mut project);
    let before = things(&project);
    let was = project.area(id).cloned();
    project.remake(id, was.clone().map(|area| Area { seed: 77, ..area }));
    assert!(project.remade(id, was, "Другой вид"));
    grown(&mut project);
    assert_ne!(things(&project), before);
    project.undo();
    grown(&mut project);
    let place = |all: Vec<(Id, Thing)>| all.into_iter().map(|(_, thing)| format!("{} {:?}", thing.what.name(), thing.at)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(place(things(&project)), place(before));
    project.undo();
    grown(&mut project);
    assert_eq!((project.areas().count(), project.all_things().count()), (0, 0));
    project.redo();
    assert_eq!(project.areas().count(), 1);
}
#[test]
fn the_starts_move_as_one_step() {
    let mut project = fresh(&Wanted::default().bare(), &Kinds::default());
    let was = project.own.clone().unwrap();
    project.own.as_mut().unwrap().cores[0] = At::of(60.0, 90.0);
    assert!(project.sided(was.clone(), "Разметка"));
    project.undo();
    assert_eq!(project.own, Some(was));
    project.redo();
    assert_eq!(project.own.as_ref().unwrap().cores[0], At::of(60.0, 90.0));
}
#[test]
fn a_new_map_is_kept_and_opened() {
    let wanted = Wanted { lanes: 3, is_river: true, towns: true, camps: 6, ..Wanted::default() };
    let mut project = fresh(&wanted, &Kinds::default());
    grown(&mut project);
    let folder = folder("kept");
    project.save(&folder).unwrap();
    let opened = Project::open(&folder).unwrap();
    assert_eq!(opened.own, project.own);
    assert_eq!(opened.areas().collect::<Vec<_>>(), project.areas().collect::<Vec<_>>());
    assert_eq!(things(&opened), things(&project));
    std::fs::remove_dir_all(&folder).unwrap();
}
#[test]
fn a_ground_is_all_in_its_name() {
    for (_, size) in SIZES {
        for family in &FAMILIES {
            let own = Own::new(size, family.set, family.floor, family.around);
            assert_eq!(Own::of_slug(&own.slug()), Some(own.clone()));
            let ([w, h], [left, bottom, right, top]) = (own.whole(), own.square());
            assert_eq!([right - left, top - bottom], size);
            assert!(w <= 256 && h <= 256 && left > 0 && bottom > 0 && right < w && top < h && w % 8 == 0 && h % 8 == 0, "{own:?}");
        }
    }
    for wrong in ["own-", "own-9x9-A-0-0", "own-100x68-A-9-0", "own-99999x68-A-0-0", "own-100x68", "tank-field"] {
        assert_eq!(Own::of_slug(wrong), None, "{wrong}");
    }
}
/// Whatever is wished for: the ways lead from core to core, nothing blocks them, and the engine can bear what grows.
#[test]
fn any_new_map_can_be_played() {
    let f = Fixed::of;
    std::thread::scope(|scope| {
        for (n, (_, size)) in SIZES.into_iter().enumerate() {
            scope.spawn(move || {
                for seed in 0..9u32 {
                    let symmetry = [Symmetry::Turn, Symmetry::LeftRight, Symmetry::None][seed as usize % 3];
                    let wanted = Wanted { size, seed: seed * 97 + n as u32, symmetry, lanes: (seed / 3 + 1) as u8, towns: seed % 2 == 0, is_river: seed % 4 == 1, camps: 6, forests: f(0.6), mountains: f(0.3), ..Wanted::default() }.with_family(FAMILIES[seed as usize % 6].key);
                    let mut project = fresh(&wanted, &Kinds::default());
                    assert_eq!(project.lanes().len(), usize::from(wanted.lanes), "{wanted:?}");
                    let own = project.own.clone().unwrap();
                    for lane in project.lanes() {
                        let far = |a: At, b: At| { let [x, y] = a.minus(b).real(); x.hypot(y) };
                        assert!(far(lane[0], own.cores[0]) < 12.0 && far(lane[lane.len() - 1], own.cores[1]) < 12.0, "{wanted:?}");
                    }
                    let cast = grown(&mut project);
                    let all = project.all_things().count();
                    assert!(all < 3000, "{all} things: {wanted:?}");
                    // a way is no steeper than one can walk
                    for at in project.lanes().iter().flatten() {
                        let [x, y] = at.real().map(|k| k.round() as i32);
                        let up = |x, y| f64::from(cast.relief.height(x, y)) / f64::from(PARTS);
                        assert!((up(x + 1, y) - up(x - 1, y)).abs() < 1.6 && (up(x, y + 1) - up(x, y - 1)).abs() < 1.6, "{at:?} {wanted:?}");
                    }
                }
            });
        }
    });
}

#[test]
fn walls_stand_the_same_on_both_sides_and_nothing_grows_on_them() {
    use hots_map_project::{area_of, AreaSort, Family, Walls};
    for sort in [AreaSort::Mountains, AreaSort::Caves, AreaSort::Chasm] {
        let points = [[20.0, 30.0], [40.0, 16.0], [66.0, 24.0], [70.0, 60.0], [44.0, 74.0], [22.0, 58.0]].map(|[x, y]: [f64; 2]| At::of(x, y)).to_vec();
        let area = Area { points, is_bent: true, symmetry: Symmetry::Turn, origin: At::of(44.0, 44.0), ..area_of(sort, Family::of("gardens")) };
        assert_eq!(area.land.walls, Walls::Rock);
        let mut project = Project::new("Проба", "tank-field", At::of(128.0, 128.0));
        project.new_area(area);
        let cast = grown(&mut project);
        let walls: Vec<([i32; 2], hots_map_project::cliffs::Cell)> = cast.cliffs.cells().filter(|(_, cell)| !cell.is_even()).map(|(at, cell)| (at, *cell)).collect();
        assert!(walls.len() > 40, "{sort:?}: {}", walls.len());
        for ([i, j], cell) in &walls {
            let [a, b, c, d] = cell.corners;
            assert!(!(a == c && b == d), "{sort:?} {i} {j} only touches");
            // half a turn about 128, 128: the corners go round by two
            let other = walls.iter().find(|(at, _)| *at == [127 - i, 127 - j]).unwrap_or_else(|| panic!("{sort:?}: {i} {j} has no other side"));
            assert_eq!(other.1.corners, [c, d, a, b], "{sort:?}");
            assert_eq!(cast.relief.pass(i * 2, j * 2), hots_map_project::Pass::Shut);
        }
        let there = |at: At| {
            let [x, y] = at.real().map(|k| k.floor() as i32);
            cast.cliffs.is_wall(x, y)
        };
        let trees = things(&project).into_iter().filter(|(_, thing)| there(thing.at) && matches!(&thing.what, What::Decor(decor) if decor.name.contains("Tree"))).count();
        assert_eq!(trees, 0, "{sort:?}");
    }
}

#[test]
fn an_area_of_ones_own_is_kept_without_its_place_and_laid_over_another_outline() {
    use hots_map_project::OwnArea;
    let folder = std::env::temp_dir().join(format!("hots-own-areas-{}", std::process::id()));
    let mut tuned = area_of(AreaSort::Forest, &FAMILIES[0]).round(At::of(90.0, 80.0), 9.0);
    tuned.growth[0].every = Fixed::of(5.5);
    OwnArea::new("Редкий лес", &tuned).save(&folder).unwrap();
    OwnArea::new("Редкий лес", &tuned).save(&folder).unwrap();
    let all = OwnArea::all_in(&folder);
    assert_eq!(all.len(), 2, "the second of a name does not take the place of the first");
    let own = &all[0].1;
    assert!(own.area.points.is_empty());
    let other = area_of(AreaSort::Lake, &FAMILIES[3]).round(At::of(60.0, 60.0), 7.0);
    let laid = own.over(&other);
    assert_eq!((laid.points, laid.seed, laid.growth), (other.points, other.seed, tuned.growth));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn nothing_grows_over_a_pit_without_a_floor() {
    let grown_in = |set: &str| {
        let mut project = Project::new("Проба", &format!("own-100x68-{set}-6-7"), At::of(96.0, 80.0));
        project.new_area(area_of(AreaSort::Chasm, &FAMILIES[0]).round(At::of(80.0, 80.0), 12.0));
        project.own = Own::of_slug(&project.ground);
        let textures = std::array::from_fn(|k| format!("t{k}"));
        view(&mut project, &Kinds::default(), &textures, &|_| [90; 3], 64).unwrap();
        project.all_things().filter(|(_, thing)| { let [x, y] = thing.at.real(); (x - 80.0).hypot(y - 80.0) < 4.0 }).count()
    };
    assert!(grown_in("StormKingsCrestDocks") > 0 && grown_in("StormEgyptWorld") == 0);
}

#[test]
fn a_plateau_has_its_ways_up_on_both_sides() {
    use hots_map_project::{Pass, Walls, cliffs::WIDE};
    for walls in [Walls::Rock, Walls::Made] {
        let mut area = area_of(AreaSort::Plateau, &FAMILIES[0]).round(At::of(70.0, 70.0), 12.0);
        (area.land.walls, area.land.ways, area.land.wide, area.symmetry) = (walls, 2, Fixed::of(6.0), Symmetry::Turn);
        let mut project = Project::new("Проба", "tank-field", At::of(128.0, 128.0));
        project.new_area(area);
        let cast = grown(&mut project);
        let ramps = cast.cliffs.ramps();
        assert_eq!(ramps.len(), 4, "{ramps:?}");
        for ramp in ramps {
            assert_eq!((ramp.high, ramp.low, ramp.half, ramp.is_made), (3, 1, 3, walls == Walls::Made));
            assert!(ramps.contains(&ramp.mirrored(Symmetry::Turn, At::of(128.0, 128.0)).unwrap()));
            for ([x, y], far, is_way) in ramp.cells() {
                assert_eq!(cast.relief.pass(x, y) == Pass::Own, is_way, "{x} {y}");
                assert!(!cast.cliffs.is_wall(x, y));
                assert!(!cast.cliffs.cells().any(|(at, _)| at == [x.div_euclid(WIDE), y.div_euclid(WIDE)]), "{x} {y} at {far}");
            }
            // from the plateau to the ground without a step
            let mut was = 4 * PARTS;
            for far in 0..=ramp.long() {
                let [x, y] = ramp.place(far, 0);
                assert!((0..=PARTS / 2).contains(&(was - cast.cliffs.lift(x, y))), "{far}");
                was = cast.cliffs.lift(x, y);
            }
            assert_eq!(was, 0);
        }
        assert!(things(&project).iter().all(|(_, thing)| !ramps.iter().any(|ramp| ramp.is_at(thing.at.real(), 0.0))));
    }
}

#[test]
fn a_slope_of_the_hand_is_kept_undone_and_waits_for_its_cliff() {
    use hots_map_project::{Brush, Does, Ledge, Stroke};
    let folder = folder("ramps");
    let mut project = Project::new("Проба", "tank-field", At::of(64.0, 64.0));
    project.symmetry = Symmetry::Turn;
    let (below, level) = (flat(), |_: i32, _: i32| Some(1u8));
    let hill = |project: &mut Project, level: u8| {
        let mut stroke = Stroke::new(project.relief());
        project.dab(&mut stroke, Brush { does: Does::Cliff(Ledge::new(level, false)), radius: Fixed::of(9.0).0, soft: 0 }, At::of(40.0, 40.0), &below);
        project.stroked(stroke, "Утёс")
    };
    assert!(hill(&mut project, 3));
    let both = project.relief().fit(&level, [40.0, 51.0], 4, false, project.symmetry, project.middle);
    assert_eq!((both.len(), both[0].way, both[1].way), (2, 0, 1));
    assert!(project.add_ramps(&both, "Спуск"));
    // not one over the other
    let next = project.relief().fit(&level, [40.0, 51.0], 4, false, project.symmetry, project.middle);
    assert!(next.iter().all(|ramp| both.iter().all(|other| ramp.under().is_disjoint(&other.under()))));
    project.save(&folder).unwrap();
    assert_eq!(Project::open(&folder).unwrap().relief(), project.relief());
    assert_eq!(Cast::plain(&project, &level).cliffs.ramps().len(), 2);
    // the hill gone, there is nothing to go up; back again, the slope is there
    assert!(hill(&mut project, 1));
    assert!(Cast::plain(&project, &level).cliffs.is_empty());
    project.undo();
    assert_eq!(Cast::plain(&project, &level).cliffs.ramps().len(), 2);
    let [x, y] = both[0].place(3, 0).map(f64::from);
    assert!(project.drop_ramps([x, y], "Спуск убран"));
    assert_eq!(project.relief().ramps().count(), 0);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn every_sort_of_area_grows_something_and_stays_the_same() {
    let of = |k: usize| {
        let family = &FAMILIES[k];
        for (n, (sort, key, ..)) in AreaSort::ALL.into_iter().enumerate() {
            let since = std::time::Instant::now();
            let make = || {
                let mut project = Project::new("Проба", "own-100x68-StormKingsCrestGardens-6-7", At::of(96.0, 80.0));
                project.new_area(area_of(sort, family).round(At::of(70.0, 70.0), 14.0));
                let cast = grown(&mut project);
                (things(&project), cast.paint.coats().count())
            };
            let (first, painted) = make();
            assert!(!first.is_empty() && first.len() <= MOST_GROWN, "{key} {}: {}", family.key, first.len());
            assert!(painted > 0, "{key} {}", family.key);
            println!("{key} {}: {} things, {:?}", family.key, first.len(), since.elapsed());
            if n % FAMILIES.len() == k {
                assert_eq!(first, make().0, "{key} {}", family.key);
            }
        }
    };
    std::thread::scope(|all| (0..FAMILIES.len()).for_each(|k| drop(all.spawn(move || of(k)))));
}
#[test]
fn a_maze_can_be_walked_from_one_way_out_to_the_other() {
    let mut project = Project::new("Проба", "own-100x68-StormKingsCrestGardens-6-7", At::of(96.0, 80.0));
    project.new_area(area_of(AreaSort::Maze, &FAMILIES[0]).round(At::of(70.0, 70.0), 18.0));
    grown(&mut project);
    let walls: Vec<([f64; 2], f64)> = project.all_things().filter(|(_, thing)| thing.what.name().contains("Hedges")).map(|(_, thing)| (thing.at.real(), (thing.facing.degrees()).to_radians())).collect();
    assert!(walls.len() > 30, "{}", walls.len());
    // the two pieces of a wall lie one behind the other: a piece is as long as it looks
    for ([x, y], turn) in &walls {
        let goes_on = |way: f64| walls.iter().any(|([a, b], _)| (a - x - way * turn.cos()).hypot(b - y - way * turn.sin()) < 0.05);
        assert!(goes_on(2.9) || goes_on(-2.9), "a piece across its wall at {x} {y}");
    }
    // a net of quarter cells; a wall is as long as its piece and one cell thick
    let is_free = |x: i32, y: i32| {
        let at = [f64::from(x) / 4.0, f64::from(y) / 4.0];
        walls.iter().all(|([a, b], turn)| {
            let (dx, dy) = (at[0] - a, at[1] - b);
            let (along, aside) = (dx * turn.cos() + dy * turn.sin(), dy * turn.cos() - dx * turn.sin());
            along.abs() > 1.5 || aside.abs() > 0.5
        })
    };
    let (mut seen, mut next) = (std::collections::HashSet::from([(160, 280)]), vec![(160, 280)]);
    while let Some((x, y)) = next.pop() {
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let to = (x + a, y + b);
            if (160..400).contains(&to.0) && (160..400).contains(&to.1) && is_free(to.0, to.1) && seen.insert(to) {
                next.push(to);
            }
        }
    }
    let free = (160..400).flat_map(|x| (160..400).map(move |y| (x, y))).filter(|(x, y)| is_free(*x, *y)).count();
    assert!(seen.len() as f64 > free as f64 * 0.97, "{} of {free}", seen.len());
}
#[test]
fn fruit_hangs_in_the_crown_of_a_tree() {
    let mut project = Project::new("Проба", "own-100x68-StormKingsCrestGardens-6-7", At::of(96.0, 80.0));
    project.new_area(area_of(AreaSort::Orchard, &FAMILIES[0]).round(At::of(70.0, 70.0), 14.0));
    grown(&mut project);
    let of = |name: &str| project.all_things().filter(|(_, thing)| thing.what.name().ends_with(name)).map(|(_, thing)| thing.at).collect::<Vec<_>>();
    let (trees, fruit) = (of("Gardens_Tree"), of("Tree_Fruit"));
    assert!(trees.len() > 10 && trees == fruit, "{} trees, {} times fruit", trees.len(), fruit.len());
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
