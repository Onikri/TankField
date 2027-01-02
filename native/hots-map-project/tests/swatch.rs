//! A piece of the map taken and put elsewhere.
use hots_map_project::{swatch::frame, *};

fn map(symmetry: Symmetry) -> Project {
    let own = Own::new([100, 68], "S", 0, 0);
    let mut project = Project::new("x", &own.slug(), own.middle());
    project.symmetry = symmetry;
    project
}
fn names() -> Vec<String> {
    (0..16).map(|k| if k < 8 { format!("T{k}") } else { format!("T{}", (k + 1) % 8) }).collect()
}
/// The right half of the map has the other set.
fn sets([x, y]: [i32; 2]) -> Option<usize> {
    ((0..25).contains(&x) && (0..25).contains(&y)).then_some(usize::from(x >= 6))
}
fn below(x: i32, y: i32) -> Option<i32> {
    ((0..=200).contains(&x) && (0..=200).contains(&y)).then_some(8 * PARTS)
}
fn made(symmetry: Symmetry) -> Project {
    let mut project = map(Symmetry::None);
    let mut stroke = Stroke::new(project.relief());
    project.dab(&mut stroke, Brush { does: Does::Raise(200), radius: ONE * 3, soft: 0 }, At::of(20.0, 20.0), &below);
    project.stroked(stroke, "a");
    let mut trace = Trace::new(project.paint());
    project.draw(&mut trace, Pencil { does: Dyes::Put([Some(3); 8]), radius: ONE, soft: 0, force: 256 }, Shape::Way(At::of(18.0, 20.0), At::of(22.0, 20.0)), &sets);
    project.drawn(trace, "b");
    project.put(&Kinds::default(), vec![Thing::camp(Camp::new(CampKind::Siege), At::of(21.0, 22.0), Angle::of(0.0))]);
    project.symmetry = symmetry;
    project
}
const PIECE: [i32; 4] = [14, 14, 12, 12];

#[test]
fn the_ground_the_paint_and_the_things_go_together_and_back_in_one_step() {
    let mut project = made(Symmetry::None);
    let before = (project.relief().clone(), project.paint().clone(), project.history().done());
    let piece = Swatch::of(&project, PIECE, &names(), &sets);
    assert_eq!((piece.size(), piece.holds()), ([12, 12], [1, 0, 0]));
    let laid = project.lay(&Kinds::default(), &piece, [64, 30], Takes::default(), &names(), &sets, &below);
    assert_eq!((laid.ids.len(), laid.bare), (1, 0));
    assert_eq!(project.relief().height(70, 36), 200);
    assert_eq!(project.relief().height(20, 20), 200);
    // the third texture of the one set is the second of the other
    assert_eq!(parts(project.paint().point(70 * POINTS, 36 * POINTS))[2], WHOLE);
    assert_eq!(project.get(laid.ids[0]).unwrap().at, At::of(71.0, 38.0));
    assert_eq!(project.history().done(), before.2 + 1);
    project.undo();
    assert_eq!((project.relief(), project.paint()), (&before.0, &before.1));
    assert_eq!(project.things().count(), 1);
}
#[test]
fn four_quarters_are_the_piece_again() {
    let project = made(Symmetry::None);
    let piece = Swatch::of(&project, [14, 14, 12, 16], &names(), &sets);
    let mut turned = piece.clone();
    turned.spin(&Kinds::default(), Spin::Left);
    assert_eq!(turned.size(), [16, 12]);
    let mut once = project.clone();
    once.lay(&Kinds::default(), &turned, [64, 30], Takes::default(), &names(), &sets, &below);
    // [20, 20] is [6, 6] of the piece: [16 - 6, 6]
    assert_eq!(once.relief().height(74, 36), 200);
    assert!(once.things().any(|(_, thing)| thing.at == At::of(64.0 + 16.0 - 8.0, 30.0 + 7.0)));
    (0..3).for_each(|_| turned.spin(&Kinds::default(), Spin::Left));
    turned.spin(&Kinds::default(), Spin::Mirror);
    turned.spin(&Kinds::default(), Spin::Mirror);
    turned.spin(&Kinds::default(), Spin::Left);
    turned.spin(&Kinds::default(), Spin::Right);
    let lay = |piece: &Swatch| {
        let mut one = project.clone();
        one.lay(&Kinds::default(), piece, [40, 30], Takes::default(), &names(), &sets, &below);
        (one.relief().clone(), one.paint().clone(), one.things().map(|(_, thing)| (thing.at, thing.facing)).collect::<Vec<_>>())
    };
    assert_eq!(lay(&piece), lay(&turned));
}
#[test]
fn the_other_side_gets_the_same() {
    let mut project = made(Symmetry::Turn);
    let piece = Swatch::of(&project, PIECE, &names(), &sets);
    project.lay(&Kinds::default(), &piece, [30, 40], Takes::default(), &names(), &sets, &below);
    let at = At::of(36.0, 46.0);
    let [x, y] = Symmetry::Turn.place(at, project.middle).real().map(|k| k as i32);
    assert_eq!((project.relief().height(36, 46), project.relief().height(x, y)), (200, 200));
    assert_eq!(project.things().count(), 3);
}
#[test]
fn a_frame_lies_on_the_cells_of_the_cliffs_and_has_an_end() {
    assert_eq!(frame(At::of(11.3, 9.0), At::of(3.0, 4.0)), [2, 4, 10, 6]);
    assert_eq!(frame(At::of(0.0, 0.0), At::of(500.0, 0.0)), [0, 0, 128, 2]);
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
