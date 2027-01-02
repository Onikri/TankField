//! What the units of a map do when it is played.
use hots_map_project::*;

fn map() -> (Project, Kinds) {
    let mut project = Project::new("Проба", "arena", At::of(96.0, 84.0));
    project.symmetry = Symmetry::Turn;
    (project, Kinds::default())
}
fn way() -> Vec<At> {
    vec![At::of(4.0, 0.0), At::of(4.0, 3.0)]
}

#[test]
fn a_way_goes_the_other_way_on_the_other_side_and_with_its_unit() {
    let (mut project, kinds) = map();
    let (_, ids) = project.put(&kinds, vec![Thing::unit("StormPig", 11, At::of(80.0, 80.0), Angle::default())]);
    project.change(&kinds, "Поведение", &ids, |thing| thing.duty = Some(Duty { habit: Habit::Patrol, way: way(), many: 3, ..Duty::default() }));
    let places = |project: &Project, id: Id| project.get(id).and_then(|thing| Some(thing.duty.as_ref()?.places(thing.at))).unwrap_or_default();
    let other = project.get(ids[0]).and_then(|thing| thing.pair).expect("a pair").with;
    let turned: Vec<At> = places(&project, ids[0]).into_iter().map(|at| Symmetry::Turn.place(at, project.middle)).collect();
    assert_eq!(places(&project, other), turned);
    project.shift(&kinds, &ids, At::of(-5.0, 2.0));
    assert_eq!(places(&project, ids[0]), [At::of(75.0, 82.0), At::of(79.0, 82.0), At::of(79.0, 85.0)]);
    // what is done with a duty changes nothing that stands there
    let changes = project.change(&kinds, "Поведение", &ids, |thing| thing.duty = None);
    assert!(!changes.is_empty() && wishes(&changes).is_empty());
    project.undo();
    assert_eq!(places(&project, ids[0]).len(), 3);
}
#[test]
fn each_habit_goes_its_own_way() {
    let steps = |habit: Habit, many: usize| {
        let duty = Duty { habit, way: way(), ..Duty::default() };
        let (mut now, mut all) = ((0, false), vec![0]);
        for _ in 0..many {
            let Some(next) = duty.next(now.0, now.1) else { break };
            now = next;
            all.push(now.0);
        }
        all
    };
    assert_eq!(steps(Habit::Patrol, 7), [0, 1, 2, 1, 0, 1, 2, 1]);
    assert_eq!(steps(Habit::Round, 6), [0, 1, 2, 0, 1, 2, 0]);
    assert_eq!(steps(Habit::Attack, 9), [0, 1, 2]);
    assert_eq!(steps(Habit::Guard, 9), [0]);
    assert_eq!(Duty { habit: Habit::Round, ..Duty::default() }.next(0, false), None);
}
#[test]
fn the_ones_of_a_group_do_not_stand_in_each_other() {
    let all: Vec<[f64; 2]> = (0..19).map(|k| Duty::default().stands(k).real()).collect();
    for (k, a) in all.iter().enumerate() {
        assert!(all[..k].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 1.2), "{k}");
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
