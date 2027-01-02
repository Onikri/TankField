//! The model: a hundred edits by chance and the way back, pairs, files, and an engine that only does what it is told and still has the same map.
use hots_map_project::*;
use std::collections::BTreeMap;

struct Chance(u64);
impl Chance {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
    fn at(&mut self) -> At {
        At::of(self.next(1920) as f64 / 8.0, self.next(1920) as f64 / 8.0)
    }
}
/// Walls in 24 directions and gates in 8, with grounds of a shape that has no symmetry of its own.
fn kinds() -> Kinds {
    let ground = |degrees: f64, long: i32| -> Vec<[i32; 2]> {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (-long..=long * 2).map(|k| [(f64::from(k) * cos).round() as i32 * 2, (f64::from(k) * sin).round() as i32 * 2]).collect()
    };
    let walls = (0..24).map(|k| Kind { name: format!("WallRadial{k}L2"), facing: Angle::of(15.0 * f64::from(k)), ground: ground(15.0 * f64::from(k), 6), seat: Some([k % 3 == 0, k % 2 == 0].map(|x| x && k % 6 == 0)) });
    let gates = ["HorizontalTop", "BLURTL", "VerticalLeft", "BRULBL", "HorizontalBot", "BLURBR", "VerticalRight", "BRULTR"];
    let gates = gates.iter().enumerate().map(|(k, way)| Kind { name: format!("Gate{way}Blind"), facing: Angle::of(45.0 * k as f64), ground: ground(45.0 * k as f64, 3), seat: Some([false; 2]) });
    Kinds::new(walls.chain(gates).chain([Kind { name: "Tower".into(), ..Default::default() }]))
}
/// Does what the wishes say, and knows nothing else.
#[derive(Default)]
struct Engine(BTreeMap<Id, Thing>);
impl Engine {
    fn hear(&mut self, changes: &[Change]) {
        for wish in wishes(changes) {
            match wish {
                Wish::Remove(id) => assert!(self.0.remove(&id).is_some(), "it takes away what is there"),
                Wish::Make(id, thing) => {
                    if let What::Hero(_) = thing.what {
                        assert!(!self.0.values().any(|t| matches!(t.what, What::Hero(_)) && t.player == thing.player), "a player has one hero");
                    }
                    assert!(self.0.insert(id, thing).is_none());
                }
                Wish::Move { id, at, facing } => {
                    let thing = self.0.get_mut(&id).unwrap();
                    (thing.at, thing.facing) = (at, facing);
                }
                Wish::Owner { id, player } => self.0.get_mut(&id).unwrap().player = player,
                Wish::Vitals { id, life, energy } => {
                    let thing = self.0.get_mut(&id).unwrap();
                    (thing.life, thing.energy) = (life, energy);
                }
                Wish::Level { player, level } => {
                    let hero = self.0.values_mut().find_map(|t| if let What::Hero(h) = &mut t.what { (t.player == player).then_some(h) } else { None });
                    hero.unwrap().level = level;
                }
            }
        }
    }
    /// The pairs are not the engine's business.
    fn has(&self, project: &Project) -> bool {
        let plain = |t: &Thing| Thing { pair: None, ..t.clone() };
        self.0.len() == project.things().count() && project.things().all(|(id, t)| self.0.get(&id).is_some_and(|e| plain(e) == plain(t)))
    }
}
fn sound(project: &Project) {
    for (id, thing) in project.things() {
        if let Some(pair) = thing.pair {
            let other = project.get(pair.with).expect("the pair is there");
            assert_eq!(other.pair, Some(Pair { with: id, by: pair.by }));
            assert_eq!(other.at, pair.by.place(thing.at, project.middle), "{} and its pair", thing.what.name());
            assert_eq!(other.player, other_side(thing.player));
            assert_eq!(other.life, thing.life);
        }
    }
    let mut heroes: Vec<u8> = project.things().filter(|t| matches!(t.1.what, What::Hero(_))).map(|t| t.1.player).collect();
    let all = heroes.len();
    heroes.sort();
    heroes.dedup();
    assert_eq!(heroes.len(), all, "a player has one hero");
}
fn some(chance: &mut Chance, project: &Project) -> Vec<Id> {
    let all: Vec<Id> = project.things().map(|t| t.0).collect();
    (0..=chance.next(5)).filter_map(|_| all.get(chance.next(all.len())).copied()).collect()
}
fn edit(chance: &mut Chance, project: &mut Project, kinds: &Kinds, engine: &mut Engine) {
    let ids = some(chance, project);
    let changes = match chance.next(13) {
        0..=3 => {
            let (at, facing) = (project.grid.place(chance.at()), Angle::of(15.0 * chance.next(24) as f64));
            let thing = match chance.next(6) {
                0 => Thing::hero(Hero { name: "Muradin".into(), level: 1 + chance.next(30) as u8, ..Default::default() }, 1 + chance.next(10) as u8, at, facing),
                1 => {
                    let k = chance.next(24);
                    Thing::unit(&format!("WallRadial{k}L2"), 11, at, Angle::of(15.0 * k as f64))
                }
                2 => Thing::unit("GateVerticalLeftBlind", 12, at, Angle::of(90.0)),
                3 => Thing::decor(Decor { name: "Fence".into(), variation: chance.next(4) as u16, scale: Fixed::of(0.5 + chance.next(4) as f64 / 2.0), height: Fixed(0), solid: None }, at, facing),
                4 => Thing::camp(Camp::new(CampKind::ALL[chance.next(3)]), at, facing),
                _ => Thing::unit("Tower", chance.next(16) as u8, at, facing),
            };
            project.put(kinds, vec![thing]).0
        }
        4 => project.remove(kinds, &ids),
        5 | 6 => project.shift(kinds, &ids, At::of(chance.next(20) as f64 - 10.0, chance.next(20) as f64 - 10.0)),
        7 => {
            let middle = Clip::middle(project, &ids).unwrap_or_default();
            project.turn(kinds, &ids, Angle::of(15.0 * chance.next(24) as f64), middle)
        }
        8 => {
            let player = 1 + chance.next(12) as u8;
            project.change(kinds, "Хозяин", &ids, |t| if !matches!(t.what, What::Hero(_)) || player <= 10 { t.player = player })
        }
        9 => {
            let life = Some(Fixed(chance.next(4096) as i32));
            project.change(kinds, "Здоровье", &ids, |t| {
                t.life = life;
                if let What::Hero(hero) = &mut t.what {
                    hero.level = hero.level % 30 + 1;
                }
            })
        }
        10 => {
            let (mut clip, at) = (Clip::of(project, &ids), chance.at());
            clip.turn(kinds, Angle::of(90.0));
            clip.mirror(kinds, Symmetry::ALL[chance.next(6)]);
            project.paste(kinds, &clip, at).0
        }
        11 => project.part(kinds, &ids),
        _ => {
            project.symmetry = Symmetry::ALL[chance.next(6)];
            project.join(kinds, &ids)
        }
    };
    engine.hear(&changes);
}

#[test]
fn a_hundred_edits_and_back() {
    let kinds = kinds();
    for seed in 1..=200 {
        let mut chance = Chance(seed * 7919);
        let mut project = Project::new("Проба", "tank-field", At::of(120.0, 120.0));
        let (start, mut engine) = (project.clone(), Engine::default());
        let mut states = vec![project.things().map(|(id, t)| (id, t.clone())).collect::<Vec<_>>()];
        while project.history().done() < 100 {
            let before = project.history().done();
            edit(&mut chance, &mut project, &kinds, &mut engine);
            sound(&project);
            assert!(engine.has(&project), "seed {seed}, step {before}");
            if project.history().done() > before {
                states.push(project.things().map(|(id, t)| (id, t.clone())).collect());
            }
        }
        let now = |project: &Project| project.things().map(|(id, t)| (id, t.clone())).collect::<Vec<_>>();
        for state in states.iter().rev().skip(1) {
            engine.hear(&project.undo());
            assert_eq!(&now(&project), state);
            assert!(engine.has(&project));
        }
        assert!(project.is_empty() && project.undo().is_empty());
        assert_eq!(now(&start), now(&project));
        for state in &states[1..] {
            engine.hear(&project.redo());
            assert_eq!(&now(&project), state);
        }
        assert!(engine.has(&project) && project.redo().is_empty());
        for _ in 0..10 {
            let to = chance.next(101);
            engine.hear(&project.go_to(to));
            assert_eq!(now(&project), states[to]);
            assert!(engine.has(&project));
        }
    }
}
#[test]
fn saved_and_opened_it_is_the_same() {
    let kinds = kinds();
    let folder = std::env::temp_dir().join(format!("map-project-{}", std::process::id()));
    for seed in 1..=8 {
        let (mut chance, mut engine) = (Chance(seed * 104_729), Engine::default());
        let mut project = Project::new("Моя карта", "tank-field", At::of(120.5, 119.0));
        for _ in 0..260 {
            edit(&mut chance, &mut project, &kinds, &mut engine);
        }
        engine.hear(&project.undo());
        project.save(&folder).unwrap();
        let mut again = Project::open(&folder).unwrap();
        assert_eq!(again.things().collect::<Vec<_>>(), project.things().collect::<Vec<_>>());
        assert_eq!((&again.name, again.middle, again.symmetry, again.grid), (&project.name, project.middle, project.symmetry, project.grid));
        assert!(again.history().steps().len() <= KEPT && again.history().steps().len() > 100, "the way back is kept");
        assert_eq!(again.redo(), project.redo());
        for _ in 0..100 {
            assert_eq!(again.undo(), project.undo());
        }
        // a number is not given again
        let id = |p: &mut Project| p.put(&kinds, vec![Thing::unit("Tower", 11, At::default(), Angle::default())]).1[0];
        assert_eq!(id(&mut again), id(&mut project));
    }
    let left: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f.ends_with(".new")).collect();
    assert!(left.is_empty(), "nothing half written stays: {left:?}");

    let file = |name: &str| folder.join(name);
    let map = std::fs::read_to_string(file("карта.json")).unwrap();
    std::fs::write(file("карта.json"), map.replace(&format!("\"version\": {VERSION}"), &format!("\"version\": {}", VERSION + 1))).unwrap();
    assert_eq!(Project::open(&folder), Err(Trouble::Newer(VERSION + 1)));
    std::fs::write(file("карта.json"), map).unwrap();
    // a history that does not lead here is left out, the map is not lost with it
    let things = std::fs::read_to_string(file("предметы.json")).unwrap();
    std::fs::write(file("предметы.json"), "[]").unwrap();
    assert!(Project::open(&folder).unwrap().history().steps().is_empty());
    std::fs::write(file("предметы.json"), &things[..things.len() / 2]).unwrap();
    assert!(matches!(Project::open(&folder), Err(Trouble::Broken { .. })));
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(Project::open(&folder), Err(Trouble::NotThere));
}
#[test]
fn the_other_side_follows() {
    let kinds = kinds();
    let mut project = Project::new("", "tank-field", At::of(100.0, 100.0));
    project.symmetry = Symmetry::Turn;
    let id = project.put(&kinds, vec![Thing::unit("WallRadial3L2", 11, At::of(60.0, 70.7), Angle::of(45.0))]).1[0];
    let with = project.get(id).unwrap().pair.unwrap().with;
    let other = project.get(with).unwrap().clone();
    assert_eq!((other.what.name(), other.player, other.at), ("WallRadial15L2", 12, At::of(140.0, 129.0)));
    // it leads as well; both together: the first one does
    project.shift(&kinds, &[with], At::of(-10.0, 0.0));
    assert_eq!(project.get(id).unwrap().at, At::of(70.0, 71.0));
    project.shift(&kinds, &[id, with], At::of(1.0, 1.0));
    assert_eq!((project.get(id).unwrap().at, project.get(with).unwrap().at), (At::of(71.0, 72.0), At::of(129.0, 128.0)));
    // one step takes both back
    project.undo();
    assert_eq!((project.get(id).unwrap().at, project.get(with).unwrap().at), (At::of(70.0, 71.0), At::of(130.0, 129.0)));
    project.part(&kinds, &[with]);
    project.shift(&kinds, &[id], At::of(5.0, 0.0));
    assert_eq!(project.get(with).unwrap().at, At::of(130.0, 129.0));
    project.remove(&kinds, &[id]);
    assert_eq!(project.len(), 1);
    // in the middle there is no other side
    project.put(&kinds, vec![Thing::unit("Tower", 11, At::of(100.0, 100.0), Angle::default())]);
    assert_eq!(project.len(), 2);
    // a hero that comes takes his player's place, on both sides
    let hero = |name: &str, x: f64| Thing::hero(Hero { name: name.into(), level: 1, ..Default::default() }, 2, At::of(x, 50.0), Angle::default());
    project.put(&kinds, vec![hero("Muradin", 40.0)]);
    project.put(&kinds, vec![hero("Raynor", 45.0)]);
    let heroes: Vec<_> = project.things().filter(|t| matches!(t.1.what, What::Hero(_))).map(|t| (t.1.what.name().to_owned(), t.1.player)).collect();
    assert_eq!(heroes, [("Raynor".to_owned(), 2), ("Raynor".to_owned(), 7)]);
}
#[test]
fn a_camp_turns_with_its_posts() {
    let (at, near) = (At::of(96.0, 80.0), |a: At, b: [f64; 2]| a.real().iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001));
    let siege = Camp::new(CampKind::Siege);
    let posts = siege.posts(at, Angle::of(270.0));
    assert!(near(posts[0].at, [97.5, 78.5]) && near(posts[1].at, [94.5, 81.5]), "{posts:?}");
    let posts = siege.posts(at, Angle::of(0.0));
    assert!(near(posts[0].at, [97.5, 81.5]) && near(posts[1].at, [94.5, 78.5]), "{posts:?}");
    assert!(near(siege.flag(at, Angle::of(90.0)), [98.0, 79.0]));
    for kind in CampKind::ALL {
        let camp = Camp::new(kind);
        assert_eq!(camp.posts(at, Angle::of(270.0)).len(), kind.guards().len());
        let far = camp.flag(at, Angle::of(270.0)).minus(at).real();
        assert!(far[0].hypot(far[1]) < camp.leash.real(), "without its banner inside the leash the game leaves the camp out");
    }
    let (kinds, mut project) = (kinds(), Project::new("Лагерь", "tank-field", at));
    project.symmetry = Symmetry::Turn;
    let (changes, ids) = project.put(&kinds, vec![Thing::camp(siege, At::of(80.0, 80.0), Angle::of(270.0))]);
    assert_eq!((project.len(), wishes(&changes).len()), (2, 2), "the guards are shown at both");
    let other = project.get(project.get(ids[0]).unwrap().pair.unwrap().with).unwrap();
    assert!(other.is_camp() && near(other.at, [112.0, 80.0]) && (other.facing.degrees() - 90.0).abs() < 0.01 && other.player == 0);
}

#[test]
fn the_grid_catches() {
    let grid = Grid { step: Fixed::of(2.0), ..Default::default() };
    assert_eq!(grid.place(At::of(4.9, 5.1)), At::of(4.0, 6.0));
    assert_eq!(Grid { middles: true, ..grid }.place(At::of(4.9, 5.1)), At::of(5.0, 5.0));
    assert_eq!(Grid { on: false, ..grid }.place(At::of(4.9, 5.1)), At::of(4.9, 5.1));
    assert_eq!(grid.angle(Angle::of(353.0)), Angle::of(0.0));
    let (at, by) = grid.in_line(At::of(10.2, 20.0), [At::of(10.0, 40.0), At::of(30.0, 20.6)], Fixed::of(0.5));
    assert_eq!((at, by), (At::of(10.0, 20.0), [Some(At::of(10.0, 40.0)), None]));
}
#[test]
fn a_wall_of_barriers_has_no_gap_and_no_overlap() {
    let block = Kind { name: "Block".into(), ground: vec![[-1, -1], [1, -1], [-1, 1], [1, 1]], seat: Some([false; 2]), ..Default::default() };
    let kinds = Kinds::new([block, Kind { name: "Tower".into(), ..Default::default() }]);
    assert!(kinds.row("Tower", At::of(0.0, 0.0), At::of(9.0, 0.0)).is_empty(), "it has no ground");
    assert_eq!(kinds.row("Block", At::of(4.2, 6.1), At::of(4.4, 6.0)), [At::of(4.0, 6.0)]);
    assert_eq!(kinds.row("Block", At::of(4.0, 6.0), At::of(-2.0, 6.0)).len(), 4);
    for (x, y) in [(20.0, 0.0), (0.0, -20.0), (20.0, 7.0), (-9.0, 21.0), (15.0, 15.0), (-20.0, -19.0)] {
        let row = kinds.row("Block", At::of(50.0, 50.0), At::of(50.0 + x, 50.0 + y));
        let [ex, ey] = row.last().unwrap().real();
        assert!((ex - 50.0 - x).abs() <= 1.5 && (ey - 50.0 - y).abs() <= 1.5, "it ends where the hand is: {x} {y}");
        for pair in row.windows(2) {
            let [dx, dy] = pair[1].minus(pair[0]).real().map(f64::abs);
            assert!(dx.max(dy) == 2.0, "side by side, or corner at corner: {dx} {dy}");
        }
    }
}
#[test]
fn the_engines_units_are_found_again() {
    let kinds = kinds();
    let mut project = Project::new("", "tank-field", At::default());
    let tower = |x: f64| Thing::unit("Tower", 11, At::of(x, 1.0), Angle::default());
    let ids = project.put(&kinds, vec![tower(1.0), tower(5.0)]).1;
    let mut stand = Stand::default();
    ids.iter().for_each(|id| stand.asked(*id, project.get(*id).unwrap()));
    assert_eq!(stand.made(77, "Tower", 11, At::of(4.9, 1.0)), Some(ids[1]), "the one that is there, not the first asked for");
    assert_eq!(stand.made(78, "Tower", 12, At::of(1.0, 1.0)), None, "another one's");
    assert_eq!(stand.missing(&project, |_| true), [ids[0]]);
    assert_eq!(stand.made(79, "Tower", 11, At::of(1.0, 1.0)), Some(ids[0]));
    assert_eq!((stand.thing(77), stand.unit(ids[0]), stand.coming()), (Some(ids[1]), Some(79), 0));
    assert_eq!(stand.missing(&project, |unit| unit != 77), [ids[1]], "a match has broken it");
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
