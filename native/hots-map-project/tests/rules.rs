//! What happens on a map, and the map in one piece.
use hots_map_project::rules::{Course, Deed, Life, Rule, Sight, When, Who};
use hots_map_project::*;

fn rule(id: u32, when: When, wait: f64, again: bool) -> Rule {
    Rule { id, name: String::new(), when, wait: Fixed::of(wait), again, does: vec![Deed::Heals { who: Who::Any }] }
}
/// The ids that are done at each of the loops.
fn run(rules: &[Rule], many: u32, heroes: impl Fn(u32) -> Vec<(u8, [f64; 2])>, life: impl Fn(u32, Id) -> Life) -> Vec<(u32, u32)> {
    let mut course = Course::default();
    (0..many).step_by(8).flat_map(|loops| {
        let (heroes, life) = (heroes(loops), |id| life(loops, id));
        let done = course.go_on(rules, &Sight { loops, heroes: &heroes, life: &life, points: &[] });
        done.into_iter().map(|k| (loops, rules[k].id)).collect::<Vec<_>>()
    }).collect()
}
const NOBODY: fn(u32) -> Vec<(u8, [f64; 2])> = |_| Vec::new();
const NOTHING: fn(u32, Id) -> Life = |_, _| Life { alive: 0, coming: 0, least: 1.0, owner: 0 };

#[test]
fn rules_go_by_the_clock_and_after_each_other() {
    let rules = [rule(1, When::Begins, 2.0, true), rule(2, When::Every { seconds: Fixed::of(3.0) }, 0.0, false), rule(3, When::Follows { rule: 1 }, 1.0, false)];
    assert_eq!(run(&rules, 160, NOBODY, NOTHING), [(32, 1), (48, 3), (48, 2), (96, 2), (144, 2)]);
    // one that follows itself does not hang the match
    let round = [rule(1, When::Begins, 0.0, false), rule(2, When::Follows { rule: 2 }, 0.0, true), rule(3, When::Follows { rule: 1 }, 0.0, true), rule(1, When::Begins, 0.0, false)];
    assert!(run(&round, 160, NOBODY, NOTHING).len() < 20);
}
#[test]
fn a_hero_comes_in_dies_and_comes_in_again() {
    let circle = |who, again| When::Enters { who, at: At::of(10.0, 10.0), radius: Fixed::of(3.0) }.pipe(|when| rule(if again { 2 } else { 1 }, when, 0.0, again));
    let rules = [circle(Who::Blue, false), circle(Who::Blue, true), rule(3, When::Enters { who: Who::Red, at: At::of(10.0, 10.0), radius: Fixed::of(3.0) }, 0.0, false), rule(4, When::Dies { who: Who::Blue }, 0.0, true)];
    let heroes = |at: u32| match at {
        16..32 | 64..80 => vec![(1, [11.0, 12.0])],
        40..56 => vec![],
        _ => vec![(1, [30.0, 10.0])],
    };
    assert_eq!(run(&rules, 100, heroes, NOTHING), [(16, 1), (16, 2), (40, 4), (64, 2)]);
}
#[test]
fn a_thing_falls_only_after_it_has_lived() {
    let rules = [rule(1, When::Falls { what: Id(7) }, 0.0, true), rule(2, When::Weakens { what: Id(7), percent: 50 }, 0.0, false)];
    let life = |at: u32, id: Id| {
        assert_eq!(id, Id(7));
        match at {
            0..16 => Life::default(),
            16..32 => Life { alive: 2, coming: 0, least: 1.0, owner: 0 },
            32..48 => Life { alive: 1, coming: 0, least: 0.4, owner: 0 },
            48..56 => Life { alive: 0, coming: 2, least: 1.0, owner: 0 }, // the next ones are on their way
            56..64 => Life::default(),
            64..80 => Life { alive: 1, coming: 0, least: 1.0, owner: 0 },
            _ => Life::default(),
        }
    };
    assert_eq!(run(&rules, 120, NOBODY, life), [(32, 2), (56, 1), (80, 1)]);
}
#[test]
fn the_end_ends_the_rules() {
    let mut rules = [rule(1, When::Begins, 1.0, false), rule(2, When::Every { seconds: Fixed::of(1.0) }, 0.0, true)];
    rules[0].does = vec![Deed::Ends { text: "Победа".into() }];
    let done = run(&rules, 200, NOBODY, NOTHING);
    assert!(done.iter().all(|one| one.0 <= 16) && done.iter().any(|one| one.1 == 1), "{done:?}");
}
#[test]
fn a_map_goes_in_one_piece_without_its_history() {
    let (mut project, kinds) = (Project::new("Проба", "arena", At::of(96.0, 84.0)), Kinds::default());
    let (_, ids) = project.put(&kinds, vec![Thing::unit("StormPig", 11, At::of(80.0, 80.0), Angle::default())]);
    project.change(&kinds, "Поведение", &ids, |thing| thing.duty = Some(Duty { called: true, many: 4, ..Duty::default() }));
    project.rules = vec![Rule { does: vec![Deed::Calls { what: ids[0] }, Deed::Says { text: "Идут!".into(), seconds: Fixed::of(4.0) }], ..Rule::new(&[]) }];
    project.intro = vec![Shot { text: "Это карта".into(), ..Shot::default() }];
    let bytes = project.packed().expect("packed");
    let other = Project::unpacked(&bytes).expect("unpacked");
    assert_eq!((&other.rules, &other.intro, &other.name), (&project.rules, &project.intro, &project.name));
    assert!(other.things().eq(project.things()) && other.history().steps().is_empty() && !project.history().steps().is_empty());
    assert!(Project::unpacked(&bytes[..bytes.len() / 2]).is_err() && Project::unpacked(b"PK").is_err());
    let folder = std::env::temp_dir().join(format!("tf-rules-{}", std::process::id()));
    project.save(&folder).expect("saved");
    let again = Project::open(&folder).expect("opened");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(again.rules == project.rules && again.history().steps().len() == project.history().steps().len());
}

trait Pipe: Sized {
    fn pipe<R>(self, how: impl FnOnce(Self) -> R) -> R {
        how(self)
    }
}
impl Pipe for When {}
#[test]
fn an_altar_across_the_map_takes_the_other_sides_gifts() {
    let (kinds, mut project) = (Kinds::new([]), Project::new("Озеро", "tank-field", At::of(96.0, 80.0)));
    (project.symmetry, project.day) = (Symmetry::Turn, Some(Day::default()));
    let mut altar = Thing::unit(role::ALTAR, 0, At::of(80.0, 80.0), Angle::default());
    assert!(matches!(altar.role, Some(Role::Altar { who: Who::Any, .. })));
    altar.role = Some(Role::Altar { needs: Fixed::of(3.0), radius: Fixed::of(3.0), who: Who::Blue });
    let id = project.put(&kinds, vec![altar]).1[0];
    let who = |project: &Project, id: Id| if let Some(Role::Altar { who, .. }) = project.get(id).unwrap().role { who } else { panic!("no altar") };
    let other = project.get(id).unwrap().pair.unwrap().with;
    assert_eq!((who(&project, id), who(&project, other)), (Who::Blue, Who::Red));
    let dragon = project.put(&kinds, vec![Thing::unit(role::DRAGON, 0, At::of(96.0, 80.0), Angle::default())]).1[0];
    project.rules.push(Rule { does: vec![Deed::Flies { what: dragon, who: Who::Red, seconds: Fixed::of(20.0) }, Deed::Chills { who: Who::Red, seconds: Fixed::of(60.0), heroes: 15, others: 25 }], ..rule(1, When::Taken { what: other, who: Who::Red }, 0.0, true) });
    assert_eq!(project.rules[0].things().len(), 2);
    let again = Project::unpacked(&project.packed().unwrap()).unwrap();
    assert_eq!((&again.day, &again.rules, again.get(other)), (&project.day, &project.rules, project.get(other)));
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
