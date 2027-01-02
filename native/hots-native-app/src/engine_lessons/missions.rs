//! Missions that are there from the beginning: whole trainings of the page, and the ready-made ones the builder puts into a scenario. The enemies are
//! led by the AI all the way; a mission only says whom it is set on and when.
use super::scenario::{Does, Goal, Leader, Mission, Scenario, Step, When, VERSION};
use super::tasks::goal_words;
use hots_map_project::{Angle, At, Fixed, Shot};
use hots_play::play::live::{line, Command};

/// Our own level above the game's best one.
const MASTER: u8 = hots_play::play::tactics::MASTER;

fn shot(at: [f32; 2], distance: f64, text: impl Into<String>, stays: f64) -> Shot {
    Shot { at: At::of(at[0].into(), at[1].into()), distance: Fixed::of(distance), steep: Angle::of(52.0), text: text.into(), flies: Fixed::of(1.4), stays: Fixed::of(stays), ..Shot::default() }
}
/// The scene that shows a mission by itself: where the danger comes from, where one has to go, and the pupil at the end. `hero` tells where one stands
/// and what he is called.
pub fn scene_of(mission: &Mission, you: u8, hero: impl Fn(u8) -> Option<([f32; 2], String)>) -> Vec<Shot> {
    let name = |player: u8| hero(player).map_or_else(|| format!("игрок {player}"), |hero| hero.1);
    let mut shots = Vec::new();
    // brought to a place first and set on him then: the place it is brought to counts
    let brought = |player: u8| mission.steps.iter().find_map(|step| match &step.does {
        Does::Bring { player: one, to, .. } if *one == player => Some(*to),
        _ => None,
    });
    let mut seen = Vec::new();
    for step in &mission.steps {
        let (at, text) = match &step.does {
            Does::Hunt { player, prey, .. } if !seen.contains(player) => {
                seen.push(*player);
                let at = brought(*player).or_else(|| hero(*player).map(|hero| hero.0));
                (at, if *prey == you { format!("{} идёт за вами", name(*player)) } else { format!("{} охотится: {}", name(*player), name(*prey)) })
            }
            Does::Units { at, attack: Some(_), .. } => (Some(*at), "Отсюда пойдут войска".to_owned()),
            _ => (None, String::new()),
        };
        shots.extend(at.filter(|at| *at != [0.0; 2]).map(|at| shot(at, 30.0, text, 1.8)));
    }
    for goal in &mission.goals {
        if let Goal::Reach { zone } | Goal::Hold { zone, .. } = goal {
            shots.push(shot([zone[0], zone[1]], f64::from(zone[2]) * 3.0 + 24.0, goal_words(goal, mission.seconds, name), 2.2));
        }
    }
    if let Some((at, _)) = hero(you) {
        let words: Vec<String> = mission.goals.iter().map(|goal| goal_words(goal, mission.seconds, name)).collect();
        shots.push(shot(at, 34.0, words.join(", "), 1.8));
    }
    shots.truncate(hots_map_project::story::MOST_SHOTS);
    shots
}

/// The missions the builder offers.
#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Empty,
    Gank,
    Chase,
    Ambush,
    Duel,
    Waves,
}
pub const SORTS: [(Sort, &str, &str); 6] = [
    (Sort::Empty, "Пустое", "Начало, сцену, цели и события зададите сами"),
    (Sort::Gank, "Ганг", "Враги идут на игрока с разных сторон, надо продержаться"),
    (Sort::Chase, "Погоня", "Враг преследует, надо уйти в безопасное место"),
    (Sort::Ambush, "Засада", "Игрок входит в зону, и враги появляются вокруг"),
    (Sort::Duel, "Дуэль", "Один на один с ИИ сильнее элитного"),
    (Sort::Waves, "Оборона", "Войска идут волнами, надо выстоять"),
];
const NOWHERE: [f32; 3] = [0.0; 3];
fn at_once(does: Does) -> Step {
    Step { when: When::Time { seconds: 0.0 }, does }
}
fn after(seconds: f32, does: Does) -> Step {
    Step { when: When::Time { seconds }, does }
}
/// One of a sort for these heroes. What only the ground can tell (a zone, a place) is left open: the builder asks for it.
pub fn of_a_sort(sort: Sort, you: u8, you_at: [f32; 2], enemies: &[u8]) -> Mission {
    let hunt = |player: u8| Does::Hunt { player, prey: you, difficulty: MASTER };
    let hunters = enemies.iter().take(3).map(|player| at_once(hunt(*player)));
    let troops = if you <= 5 { 12 } else { 11 };
    let made = match sort {
        Sort::Empty => Mission { goals: vec![Goal::Survive], seconds: 30, ..Default::default() },
        Sort::Gank => Mission { title: "Ганг".into(), note: "К вам идут враги. Останьтесь в живых.".into(), goals: vec![Goal::Survive], seconds: 40, steps: hunters.collect(), ..Default::default() },
        Sort::Chase => Mission { title: "Погоня".into(), note: "Уйдите от преследования в отмеченную зону.".into(), goals: vec![Goal::Reach { zone: NOWHERE }], seconds: 45, steps: hunters.collect(), ..Default::default() },
        Sort::Ambush => {
            // around the zone, once it is known: till then around the pupil
            let around = |k: usize| { let turn = k as f32 * std::f32::consts::TAU / enemies.len().clamp(1, 3) as f32 + 0.5; [you_at[0] + turn.cos() * 11.0, you_at[1] + turn.sin() * 11.0] };
            let steps = enemies.iter().take(3).enumerate().flat_map(|(k, player)| [at_once(Does::Bring { player: *player, to: around(k), spread: 0.0 }), after(0.2, hunt(*player))]);
            Mission { title: "Засада".into(), note: "Вас окружили. Продержитесь.".into(), starts: When::Enter { zone: NOWHERE }, goals: vec![Goal::Survive], seconds: 25, steps: steps.collect(), ..Default::default() }
        }
        Sort::Duel => Mission { title: "Дуэль".into(), note: "Победите в поединке.".into(), goals: vec![enemies.first().map_or(Goal::Slay { count: 1 }, |player| Goal::Kill { player: *player })], steps: enemies.first().map(|player| at_once(hunt(*player))).into_iter().collect(), ..Default::default() },
        Sort::Waves => {
            let wave = |seconds: f32, count: u8| after(seconds, Does::Units { kind: "FootmanMinion".into(), player: troops, count, at: [you_at[0] + if you <= 5 { 25.0 } else { -25.0 }, you_at[1]], attack: Some(you_at), spread: 0.0 });
            Mission { title: "Оборона".into(), note: "Отбейте три волны.".into(), goals: vec![Goal::Survive], seconds: 60, steps: vec![wave(0.0, 6), wave(20.0, 8), wave(40.0, 10)], ..Default::default() }
        }
    };
    Mission { by_itself: sort != Sort::Empty, ..made }
}

/// A training that is there from the beginning.
pub struct Ready {
    /// Its result is kept under this name.
    pub id: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    /// The pupil's hero, if he does not choose another one.
    pub hero: &'static str,
    make: fn(&str) -> Scenario,
}
pub const READY: [Ready; 5] = [
    Ready { id: "ready-solo", title: "Ганг на соло-линии", text: "Стойте на нижней линии, а потом к вам выйдут двое: из леса и сзади", hero: "Raynor", make: solo },
    Ready { id: "ready-chase", title: "Погоня", text: "Два охотника идут по следу. Доберитесь до своих ворот", hero: "Jaina", make: chase },
    Ready { id: "ready-ambush", title: "Засада в лесу", text: "Войдите в лес, попадите в окружение и выберитесь", hero: "DemonHunter", make: ambush },
    Ready { id: "ready-duel", title: "Дуэль с мастером", text: "Один на один с самым сильным ИИ: сначала с одним героем, затем с другим", hero: "Raynor", make: duel },
    Ready { id: "ready-two", title: "Один против двоих", text: "Продержитесь минуту против двух мастеров на открытом поле", hero: "Illidan", make: two },
];
impl Ready {
    pub fn scenario(&self, hero: &str) -> Scenario {
        let made = (self.make)(hero);
        let mut missions = made.missions.clone();
        // one that follows at once upon the one before shows nothing
        missions.iter_mut().for_each(|mission| mission.by_itself = mission.countdown > 0);
        Scenario { version: VERSION, title: self.title.into(), note: self.text.into(), missions, ..made }
    }
}
fn stand(player: u8, hero: &str, at: [f32; 2], facing: f32, level: u8) -> [String; 3] {
    [
        Command::Look { player, skin: String::new(), mount: String::new() },
        Command::Hero { player, hero: hero.to_owned(), at, level, talents: Vec::new() },
        Command::Move { unit: 0, at, facing },
    ].map(|command| line(&command))
}
const LEVEL: u8 = 10;
fn hunt(player: u8) -> Does {
    Does::Hunt { player, prey: 1, difficulty: MASTER }
}
/// The lower lane of the river map: its gate of the blue fort stands at 122, 57, the paths of the wood come out at 145, 65 and at 148, 50.
fn solo(hero: &str) -> Scenario {
    let place = [stand(1, hero, [126.0, 57.5], 0.0, LEVEL), stand(6, "Thrall", [156.0, 57.5], 180.0, LEVEL), stand(7, "Illidan", [144.0, 77.0], 270.0, LEVEL), stand(8, "Muradin", [148.0, 43.5], 90.0, LEVEL)].concat();
    Scenario {
        ground: "tank-river".into(), you: 1, place, leaders: vec![],
        steps: vec![at_once(Does::Waves { on: true })],
        missions: vec![
            Mission { title: "Выйти на линию".into(), note: "Встаньте на линию против Тралла.".into(), goals: vec![Goal::Reach { zone: [139.0, 57.5, 4.0] }], seconds: 30, steps: vec![at_once(Does::Ai { player: 6, on: true, difficulty: 13 })], ..Default::default() },
            Mission { title: "Удержать линию".into(), note: "Не дайте себя выгнать.".into(), countdown: 0, goals: vec![Goal::Survive], seconds: 25, ..Default::default() },
            Mission { title: "Пережить ганг".into(), note: "Отходите к воротам или деритесь, главное выжить.".into(), goals: vec![Goal::Survive], seconds: 40, steps: vec![at_once(hunt(7)), at_once(hunt(8)), at_once(hunt(6))], ..Default::default() },
        ],
        ..Default::default()
    }
}
fn chase(hero: &str) -> Scenario {
    let place = [stand(1, hero, [167.5, 73.0], 180.0, LEVEL), stand(6, "Illidan", [181.0, 92.0], 270.0, LEVEL), stand(7, "Greymane", [178.0, 84.0], 270.0, LEVEL)].concat();
    let late = |player: u8, seconds: f32| after(seconds, hunt(player));
    Scenario {
        ground: "tank-river".into(), you: 1, place,
        missions: vec![
            Mission { title: "Уйти от погони".into(), note: "Бегите к своим воротам на нижней линии.".into(), goals: vec![Goal::Reach { zone: [116.0, 57.0, 5.0] }], seconds: 45, steps: vec![late(6, 1.5), late(7, 1.5)], ..Default::default() },
            Mission { title: "Отбиться у ворот".into(), note: "Башни на вашей стороне.".into(), countdown: 0, goals: vec![Goal::Survive], seconds: 20, ..Default::default() },
        ],
        ..Default::default()
    }
}
fn ambush(hero: &str) -> Scenario {
    let place = [stand(1, hero, [126.0, 57.5], 0.0, LEVEL), stand(6, "Zeratul", [196.0, 100.0], 270.0, LEVEL), stand(7, "Butcher", [198.0, 104.0], 270.0, LEVEL)].concat();
    let zone = [144.0, 77.0, 5.0];
    Scenario {
        ground: "tank-river".into(), you: 1, place,
        missions: vec![
            Mission { title: "Разведать лес".into(), note: "Поднимитесь по тропе на поляну.".into(), goals: vec![Goal::Reach { zone }], seconds: 40, ..Default::default() },
            Mission {
                title: "Выбраться из засады".into(), note: "Вернитесь к своим воротам живым.".into(), countdown: 2, goals: vec![Goal::Reach { zone: [116.0, 57.0, 5.0] }], seconds: 40,
                steps: vec![at_once(Does::Bring { player: 6, to: [131.0, 86.0], spread: 0.0 }), at_once(Does::Bring { player: 7, to: [158.0, 74.5], spread: 0.0 }), after(0.3, hunt(6)), after(0.3, hunt(7))],
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}
fn duel(hero: &str) -> Scenario {
    let place = [stand(1, hero, [86.0, 80.0], 0.0, LEVEL), stand(6, "Raynor", [106.0, 80.0], 180.0, LEVEL), stand(7, "Illidan", [130.0, 90.0], 180.0, LEVEL)].concat();
    Scenario {
        ground: "tank-field".into(), you: 1, place, leaders: Vec::<Leader>::new(),
        missions: vec![
            Mission { title: "Против стрелка".into(), note: "Рейнор держит дистанцию и отходит между выстрелами.".into(), goals: vec![Goal::Kill { player: 6 }], steps: vec![at_once(hunt(6))], ..Default::default() },
            Mission { title: "Против ближнего боя".into(), note: "Иллидан догоняет и не отстаёт. Здоровье восстановлено.".into(), goals: vec![Goal::Kill { player: 7 }], steps: vec![at_once(Does::Refresh { player: 1 }), at_once(hunt(7))], ..Default::default() },
        ],
        ..Default::default()
    }
}
fn two(hero: &str) -> Scenario {
    let place = [stand(1, hero, [96.0, 80.0], 0.0, LEVEL), stand(6, "Jaina", [122.0, 92.0], 200.0, LEVEL), stand(7, "Muradin", [122.0, 68.0], 160.0, LEVEL)].concat();
    Scenario {
        ground: "tank-field".into(), you: 1, place,
        missions: vec![Mission { title: "Продержаться минуту".into(), note: "Уклоняйтесь и не давайте себя зажать.".into(), goals: vec![Goal::Survive], seconds: 60, steps: vec![at_once(hunt(6)), at_once(hunt(7))], ..Default::default() }],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ready_ones_are_whole() {
        for one in &READY {
            let made = one.scenario(one.hero);
            assert_eq!(made.lacks(), None, "{}", one.id);
            assert_eq!(Scenario::read(&made.write()), Ok(made.clone()), "{}", one.id);
            assert!(made.heroes().0.contains(&made.you) && made.places().len() == made.who().len());
            assert!(made.missions[0].by_itself);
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
