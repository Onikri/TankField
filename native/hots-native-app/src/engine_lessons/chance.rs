//! What of a scenario is another one at every try: who comes out for a player, on which side it all stands, and the dice of its times and places.
//! `drawn` makes of the scenario as it is written the one that is played; the one that is written stays as it is.
use super::habit::{Habit, Moves, Sees, KNOWN};
use super::plan::Act;
use super::scenario::{Does, Goal, Scenario, When};
use hots_map_project::{Angle, At};
use serde::{Deserialize, Serialize};

/// For this player's hero one of these may come out as well, each as likely as the one who stands there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Other {
    pub player: u8,
    pub heroes: Vec<String>,
}
/// 0 to 1, by the try and what it is for.
pub fn share(seed: u32, what: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9e37_79b1) ^ what.wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}
/// A number of its own for a step's or a node's name.
pub fn of_a_name(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}
/// Somewhere in the circle, every place as likely as another.
pub fn beside([x, y]: [f32; 2], spread: f32, seed: u32, what: u32) -> [f32; 2] {
    if spread <= 0.0 {
        return [x, y];
    }
    let (far, way) = (spread * share(seed, what).sqrt(), share(seed, what ^ 0x5bd1_e995) * std::f32::consts::TAU);
    [x + way.cos() * far, y + way.sin() * far]
}
impl Scenario {
    /// Something of it is settled before the units are placed: for another draw they have to be placed anew.
    pub fn is_drawn(&self) -> bool {
        self.mirror.is_some() || self.others.iter().any(|one| !one.heroes.is_empty())
    }
    pub fn drawn(&self, seed: u32) -> Self {
        let mut new = self.clone();
        let who = self.who();
        for (k, other) in self.others.iter().enumerate() {
            let Some((_, own)) = who.iter().find(|one| one.0 == other.player) else { continue };
            // nobody stands there twice on one side
            let side = |player: u8| player <= 5;
            let taken: Vec<String> = new.who().into_iter().filter(|one| one.0 != other.player && side(one.0) == side(other.player)).map(|one| one.1).collect();
            let all: Vec<&String> = std::iter::once(own).chain(other.heroes.iter().filter(|hero| *hero != own && !taken.contains(hero))).collect();
            let hero = all[((share(seed, 100 + k as u32) * all.len() as f32) as usize).min(all.len() - 1)];
            if hero != own {
                new.comes(other.player, hero);
            }
        }
        if let Some([x, _]) = self.mirror.filter(|_| share(seed, 1) < 0.5) {
            new.turned_over(x);
        }
        (new.mirror, new.others) = (None, Vec::new());
        new
    }
    /// Another hero for this player: without what belonged to the one before, and with his own combos where they are known.
    fn comes(&mut self, player: u8, hero: &str) {
        let (number, mut is_his) = (player.to_string(), false);
        self.place = std::mem::take(&mut self.place).into_iter().filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                ["look", one, ..] => {
                    is_his = one == number;
                    Some(if is_his { format!("look {number} - -") } else { line })
                }
                ["hero", one, _, x, y, level, ..] => {
                    is_his = one == number;
                    Some(if is_his { format!("hero {number} {hero} {x} {y} {level}") } else { line })
                }
                ["unit", ..] => {
                    is_his = false;
                    Some(line)
                }
                // what he has earned, how much life he has left and what is upon him
                ["stacks", one, ..] if one == number => None,
                ["vitals" | "cooldown" | "charge" | "buff" | "talent", ..] if is_his => None,
                _ => Some(line),
            }
        }).collect();
        let known = KNOWN.iter().find(|known| known.hero == hero);
        self.every_does(|does| match does {
            Does::Behave { player: one, habit } if *one == player => for combo in &mut habit.combos {
                if let Some(known) = known.filter(|_| !combo.is_shared()) {
                    (combo.steps, combo.range, combo.least) = (known.combo(0).steps, known.range, 0.0);
                }
            },
            _ => {}
        });
    }
    fn every_does(&mut self, mut change: impl FnMut(&mut Does)) {
        self.steps.iter_mut().chain(self.missions.iter_mut().flat_map(|one| &mut one.steps)).for_each(|step| change(&mut step.does));
        self.plan.nodes.iter_mut().for_each(|node| if let Act::Do { does } = &mut node.what { change(does) });
    }
    /// Left and right change places about this line.
    fn turned_over(&mut self, middle: f32) {
        let over = |x: &mut f32| *x = 2.0 * middle - *x;
        for line in &mut self.place {
            let mut words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            let (x, facing) = match words.first().map(String::as_str) {
                Some("hero" | "unit") => (3, None),
                Some("move") => (2, Some(4)),
                _ => continue,
            };
            let mut turn = |k: usize, how: &dyn Fn(f32) -> f32| if let Some(word) = words.get_mut(k) {
                if let Ok(was) = word.parse::<f32>() {
                    *word = how(was).to_string();
                }
            };
            turn(x, &|x| 2.0 * middle - x);
            if let Some(k) = facing {
                turn(k, &|facing| (180.0 - facing).rem_euclid(360.0));
            }
            *line = words.join(" ");
        }
        let of_a_goal = |goal: &mut Goal| if let Goal::Reach { zone } | Goal::Hold { zone, .. } = goal { over(&mut zone[0]) };
        let of_a_when = |when: &mut When| if let When::Enter { zone } = when { over(&mut zone[0]) };
        self.goals.iter_mut().for_each(of_a_goal);
        self.steps.iter_mut().for_each(|step| of_a_when(&mut step.when));
        for mission in &mut self.missions {
            of_a_when(&mut mission.starts);
            mission.goals.iter_mut().for_each(of_a_goal);
            mission.steps.iter_mut().for_each(|step| of_a_when(&mut step.when));
            for shot in &mut mission.scene {
                let [x, y] = shot.at.real();
                (shot.at, shot.turn) = (At::of(2.0 * f64::from(middle) - x, y), Angle::of(-shot.turn.degrees()));
            }
        }
        for node in &mut self.plan.nodes {
            match &mut node.what {
                Act::Wait { when } => of_a_when(when),
                Act::Task { goals, .. } => goals.iter_mut().for_each(of_a_goal),
                _ => {}
            }
        }
        self.every_does(|does| match does {
            Does::Units { at, attack, .. } => {
                over(&mut at[0]);
                attack.iter_mut().for_each(|to| over(&mut to[0]));
            }
            Does::Go { to, .. } | Does::Bring { to, .. } => over(&mut to[0]),
            Does::Behave { habit, .. } => {
                let Habit { moves, leash, siege, rules, .. } = habit;
                for moves in std::iter::once(moves).chain(rules.iter_mut().map(|rule| &mut rule.moves)) {
                    match moves {
                        Moves::Wander { zone } => over(&mut zone[0]),
                        Moves::Box { at, .. } => over(&mut at[0]),
                        Moves::Route { points, .. } => points.iter_mut().for_each(|at| over(&mut at[0])),
                        _ => {}
                    }
                }
                leash.iter_mut().for_each(|zone| over(&mut zone[0]));
                siege.iter_mut().for_each(|at| over(&mut at[0]));
            }
            _ => {}
        });
        for mark in &mut self.marks {
            (over(&mut mark.from[0]), over(&mut mark.to[0]));
            mark.figure.iter_mut().flat_map(|figure| &mut figure.points).for_each(|point| over(&mut point.at[0]));
        }
    }
}
/// What a condition of a habit says, in the user's words.
pub fn sees_words(when: &Sees, name: &dyn Fn(u8) -> String) -> String {
    let whom = |of: u8| if of == 0 { "ближайший враг".to_owned() } else { name(of) };
    match when {
        Sees::Weak { of: 0, percent } => format!("здоровья меньше {percent:.0} %"),
        Sees::Weak { of, percent } => format!("{}: здоровья меньше {percent:.0} %", name(*of)),
        Sees::Near { of, far } => format!("{} ближе {far:.0}", whom(*of)),
        Sees::Far { of, far } => format!("{} дальше {far:.0}", whom(*of)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::habit::{Combo, Rule};
    use super::super::plan::Plan;
    use super::super::scenario::VERSION;
    use super::*;
    fn one() -> Scenario {
        let mut plan = Plan::default();
        let start = plan.add([0.0; 2], Act::Start);
        let habit = Habit {
            moves: Moves::Route { points: vec![[30.0, 5.0]], turn: Default::default() }, leash: Some([12.0, 1.0, 3.0]),
            combos: vec![Combo { at: 1, every: 4.0, aim: 55.0, range: 10.0, least: 3.0, steps: vec!["Ability1".into()] }],
            rules: vec![Rule { when: Sees::Near { of: 1, far: 5.0 }, moves: Moves::Chase { of: 1 }, attack: Some(1), apart: 0.0, casts: true }], ..Habit::default()
        };
        let node = plan.then(start, 0, Act::Do { does: Does::Behave { player: 6, habit } });
        let node = plan.then(node, 0, Act::Task { title: String::new(), goals: vec![Goal::Reach { zone: [25.0, 7.0, 2.0] }], seconds: 9 });
        plan.then(node, 0, Act::Win);
        Scenario {
            version: VERSION, you: 1, plan, mirror: Some([20.0, 30.0]), others: vec![Other { player: 6, heroes: vec!["Stitches".into(), "Jaina".into()] }],
            place: ["look 1 - -", "hero 1 Jaina 10 30 10 1:1", "move 0 10 30 30", "look 6 Skin -", "hero 6 Raynor 25 30 12 1:1", "move 0 25 30 180", "stacks 6 Quest 3", "vitals 0 500 50", "cooldown 0 Abil/X 3", "unit Footman 12 4 5", "vitals 0 9 9"].map(str::to_owned).to_vec(),
            ..Scenario::default()
        }
    }
    #[test]
    fn every_try_is_another_one() {
        let all: Vec<Scenario> = (0..400).map(|seed| one().drawn(seed)).collect();
        for hero in ["Raynor", "Stitches", "Jaina"] {
            let many = all.iter().filter(|new| new.who()[1].1 == hero).count();
            assert!((90..180).contains(&many), "{hero}: {many}");
        }
        let turned = all.iter().filter(|new| new.places()[0].1[0] == 30.0).count();
        assert!((150..250).contains(&turned), "{turned}");
        assert!(all.iter().all(|new| !new.is_drawn() && Scenario::read(&new.write()).as_ref() == Ok(new)) && one().is_drawn());
        assert_eq!(one().drawn(7), one().drawn(7));
    }
    #[test]
    fn another_hero_comes_without_what_was_the_others() {
        let new = (0..400).map(|seed| one().drawn(seed)).find(|new| new.who()[1].1 == "Stitches" && new.places()[0].1[0] == 10.0).unwrap();
        assert_eq!(new.place[3..], ["look 6 - -", "hero 6 Stitches 25 30 12", "move 0 25 30 180", "unit Footman 12 4 5", "vitals 0 9 9"]);
        let habit = new.plan.does().find_map(|does| if let Does::Behave { habit, .. } = does { Some(habit) } else { None }).unwrap();
        assert_eq!((habit.combos[0].range, habit.combos[0].aim, habit.combos[0].every), (13.0, 55.0, 4.0));
    }
    #[test]
    fn the_other_side() {
        let mut new = one();
        new.turned_over(20.0);
        assert_eq!(new.places(), [(1, [30.0, 30.0], 150.0), (6, [15.0, 30.0], 0.0)]);
        assert_eq!(new.place[9], "unit Footman 12 36 5");
        assert_eq!(new.plan.goals().next(), Some(&Goal::Reach { zone: [15.0, 7.0, 2.0] }));
        new.turned_over(20.0);
        assert_eq!((new.places(), &new.plan), (one().places(), &one().plan));
    }
    #[test]
    fn a_place_beside() {
        let all: Vec<[f32; 2]> = (0..500).map(|k| beside([10.0, 20.0], 3.0, 77, k)).collect();
        assert!(all.iter().all(|at| (at[0] - 10.0).hypot(at[1] - 20.0) <= 3.001));
        assert!(all.iter().any(|at| at[0] < 8.0) && all.iter().any(|at| at[0] > 12.0) && beside([1.0, 2.0], 0.0, 5, 6) == [1.0, 2.0]);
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
