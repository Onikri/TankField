//! What the check of a map finds, and what it leaves alone.
use hots_map_project::{check::*, rules::{Deed, When}, *};

/// A ground of 100 x 68 with a wall from top to bottom at x = `wall`, open where `gap` says.
fn found(project: &Project, wall: Option<f64>) -> Vec<Finding> {
    let own = project.own.as_ref().unwrap();
    let square = own.square().map(f64::from);
    let is_open = |at: At| { let [x, y] = at.real(); wall.is_none_or(|wall| (x - wall).abs() > 1.0) && x > square[0] && x < square[2] && y > square[1] && y < square[3] };
    let far = |a: At, b: At| { let [ax, ay] = a.real(); let [bx, by] = b.real(); wall.is_none_or(|wall| (ax < wall) == (bx < wall)).then(|| (ax - bx).hypot(ay - by)) };
    let cells = |thing: &Thing| if thing.what.name().starts_with("Town") { let [x, y] = thing.at.real(); vec![[x.floor() as i32, y.floor() as i32]] } else { Vec::new() };
    let name = |thing: &Thing| thing.what.name().to_owned();
    project.check(&Known { square, is_open: &is_open, far: &far, cells: &cells, name: &name, starts: Some(own.starts) })
}
fn plain() -> Project {
    let own = Own::new([100, 68], "S", 0, 0);
    let mut project = Project::new("x", &own.slug(), own.middle());
    project.new_line(Line { is_lane: true, points: own.cores.to_vec(), ..Line::new(hots_map_project::Course::Road) });
    let start = own.starts[0];
    project.own = Some(own);
    project.put(&Kinds::default(), vec![Thing::hero(Hero { name: "Jaina".into(), level: 1, ..Hero::default() }, 1, start, Angle::of(0.0))]);
    project
}
fn has(found: &[Finding], words: &str) -> bool {
    found.iter().any(|one| one.what.contains(words))
}

#[test]
fn a_whole_map_has_nothing_wrong() {
    assert_eq!(found(&plain(), None), []);
}
#[test]
fn a_wall_between_the_sides_is_the_gravest() {
    let mut project = plain();
    let middle = project.middle;
    project.put(&Kinds::default(), vec![Thing::camp(Camp::new(CampKind::Siege), middle.plus(At::of(20.0, 0.0)), Angle::of(270.0))]);
    let all = found(&project, Some(middle.real()[0]));
    assert_eq!(all[0].weight, Weight::Breaks);
    assert!(all[0].what.contains("не дойти до старта"), "{all:?}");
    assert!(has(&all, "Линия войск идёт там") && has(&all, "Не дойти"), "{all:?}");
    assert!(all.windows(2).all(|two| two[0].weight <= two[1].weight));
}
#[test]
fn who_is_nearer_is_said_unless_the_other_has_the_same() {
    let mut project = plain();
    let middle = project.middle;
    let camp = |x: f64| Thing::camp(Camp::new(CampKind::Siege), middle.plus(At::of(x, 10.0)), Angle::of(270.0));
    project.put(&Kinds::default(), vec![camp(-20.0)]);
    assert!(has(&found(&project, None), "Синим ближе"));
    project.put(&Kinds::default(), vec![camp(20.0)]);
    assert_eq!(found(&project, None), []);
}
#[test]
fn what_stands_wrong_is_found() {
    let mut project = plain();
    let middle = project.middle;
    let tower = |x: f64| Thing::unit("TownCannonTowerL2", 11, middle.plus(At::of(x, 12.0)), Angle::of(0.0));
    project.put(&Kinds::default(), vec![tower(5.0), tower(5.0), tower(400.0)]);
    let all = found(&project, None);
    assert!(has(&all, "За краем карты") && has(&all, "Стоят друг в друге"), "{all:?}");
    let both = all.iter().find(|one| one.what.contains("друг в друге")).unwrap();
    assert_eq!(both.things.len(), 2);
    assert!(both.at.is_some());
}
#[test]
fn rules_that_lead_nowhere_are_found() {
    let mut project = plain();
    let rule = |id: u32, when: When, does: Vec<Deed>| Rule { id, when, does, ..Rule::new(&[]) };
    project.rules = vec![
        rule(1, When::Falls { what: Id(900) }, vec![Deed::Waves { on: false }]),
        rule(2, When::Follows { rule: 70 }, vec![Deed::Heals { who: Who::Any }]),
        rule(3, When::Begins, Vec::new()),
        rule(4, When::Holds { who: Who::Blue }, vec![Deed::Heals { who: Who::Any }]),
        rule(5, When::Begins, vec![Deed::Sends { what: Id(1), to: At::of(-5.0, 0.0) }]),
    ];
    let all = found(&project, None);
    for words in ["уже нет", "ждёт правила, которого нет", "ничего не делает", "а точек нет", "ведёт туда"] {
        assert!(has(&all, words), "{words}: {all:?}");
    }
}
#[test]
fn more_than_the_game_holds_is_told() {
    let mut project = plain();
    let middle = project.middle;
    let camps = (0..16).map(|k| Thing::camp(Camp::new(CampKind::Siege), middle.plus(At::of(f64::from(k) * 2.0 - 16.0, 0.0)), Angle::of(270.0))).collect();
    project.put(&Kinds::default(), camps);
    assert!(has(&found(&project, None), "Лагерей 16"));
}
#[test]
fn what_a_map_has_beside_its_things_is_kept() {
    use hots_map_project::scene::TUNES;
    let mut project = plain();
    project.music = TUNES[1].names.map(str::to_owned);
    project.sounds = vec![Sound { name: "Doodad_Fountain_Small".into(), at: At::of(70.0, 70.0), every: Fixed(0) }];
    project.bounds = Some([At::of(50.0, 50.0), At::of(90.0, 80.0)]);
    project.waves = Some(Waves::default());
    project.script = "void Map_Begins () {}".into();
    project.backdrop = Some(Backdrop { file: "план.png".into(), at: At::of(1.0, 2.0), size: [Fixed::of(10.0); 2], strength: 40 });
    let shot = Shot { at: At::of(60.0, 60.0), ..Shot::default() };
    project.rules = vec![Rule { does: vec![Deed::Films { shots: vec![shot.clone(), shot], rests: true }, Deed::Moves { what: Id(1), to: At::of(1.0, 1.0), up: Fixed::of(-3.0), seconds: Fixed::of(2.0) }, Deed::Returns { what: Id(1), seconds: Fixed::of(2.0) }], ..Rule::new(&[]) }];
    let back = Project::unpacked(&project.packed().unwrap()).unwrap();
    assert_eq!((back.music, back.sounds, back.bounds, back.waves), (project.music.clone(), project.sounds.clone(), project.bounds, project.waves.clone()));
    assert_eq!((back.script, back.backdrop), (project.script.clone(), project.backdrop.clone()));
    assert_eq!(back.rules, project.rules);
    assert_eq!(project.rules[0].places().len(), 3);
    assert_eq!(project.view_bounds(), Some([50.0, 50.0, 90.0, 80.0]));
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
