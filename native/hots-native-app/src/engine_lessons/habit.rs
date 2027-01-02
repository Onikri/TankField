//! A habit as a scenario keeps it: what a hero does over and over (play/drill.rs of the engine does it, and reads the line made here).
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Moves {
    #[default]
    Stand,
    /// Walks at random in a circle, or in a rectangle (its middle, its width and height).
    Wander { zone: [f32; 3] },
    Box { at: [f32; 2], size: [f32; 2] },
    Route { points: Vec<[f32; 2]>, turn: Turn },
    /// Player 0 here and below: the nearest enemy.
    Keep { of: u8, near: f32, far: f32 },
    Chase { of: u8 },
    /// Only while he is nearer than so.
    Flee { of: u8, #[serde(default = "far_enough", skip_serializing_if = "is_far_enough")] far: f32 },
    Strafe { of: u8 },
    /// Between two others: so far from the one toward the other, whose missiles hit him first.
    Guard { whom: u8, from: u8, far: f32 },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    Once,
    #[default]
    Loop,
    Back,
}
/// What `flee` of the engine means when it is told no distance.
pub const FAR_ENOUGH: f32 = 14.0;
fn far_enough() -> f32 {
    FAR_ENOUGH
}
fn is_far_enough(x: &f32) -> bool {
    *x == FAR_ENOUGH
}
fn is_nothing(x: &f32) -> bool {
    *x == 0.0
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combo {
    pub at: u8,
    /// Seconds from one to the next.
    pub every: f32,
    /// How well he aims ahead, in percent.
    pub aim: f32,
    pub range: f32,
    /// Nor from nearer than so.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub least: f32,
    pub steps: Vec<String>,
}
impl Combo {
    /// It has to do with what others do: a turn of theirs is waited for, or somebody of one's own is meant.
    pub fn is_shared(&self) -> bool {
        self.steps.iter().any(|step| step.starts_with("after") || step == "use" || step.rsplit_once('@').is_some_and(|(_, at)| at.parse::<u8>().is_ok()))
    }
}
/// When a habit is another one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Sees {
    /// The hero of this player (0: he himself) has less life than so many percent.
    Weak { of: u8, percent: f32 },
    /// He (0: the nearest enemy) is nearer, or further.
    Near { of: u8, far: f32 },
    Far { of: u8, far: f32 },
}
/// What he does instead as long as it is so; of several the first one holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub when: Sees,
    pub moves: Moves,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<u8>,
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub apart: f32,
    /// He goes on with his combos.
    pub casts: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habit {
    pub moves: Moves,
    /// No further away from there than so.
    pub leash: Option<[f32; 3]>,
    /// Steps out of so many of a hundred missiles, so many milliseconds after he has seen them; 0: of none.
    pub dodge: f32,
    pub react: f32,
    pub attack: Option<u8>,
    /// Not while whom he shoots at is nearer than so, edge to edge.
    #[serde(skip_serializing_if = "is_nothing")]
    pub apart: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    /// Cooldowns and mana as new before every combo.
    pub fresh: bool,
    /// The first combo is done one time, so many seconds after this is told; until it is over he does nothing else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub once: Option<f32>,
    /// What the heroes are to take down when the combo is done stands here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siege: Option<[f32; 2]>,
    /// His own hands do it: it is only watched whether he presses in so many seconds when it is his turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judge: Option<f32>,
    pub combos: Vec<Combo>,
}
impl Default for Habit {
    fn default() -> Self {
        Self { moves: Moves::Stand, leash: None, dodge: 0.0, react: 250.0, attack: None, apart: 0.0, rules: Vec::new(), fresh: true, once: None, siege: None, judge: None, combos: Vec::new() }
    }
}
/// A combo that is there from the beginning, for whoever plays this hero (his name in the data).
pub struct Known {
    pub hero: &'static str,
    pub title: &'static str,
    pub range: f32,
    pub steps: &'static [&'static str],
}
impl Known {
    pub fn combo(&self, at: u8) -> Combo {
        Combo { at, every: 6.0, aim: 70.0, range: self.range, least: 0.0, steps: self.steps.iter().map(|step| (*step).to_owned()).collect() }
    }
}
/// The heroes' own buttons as the data has them: Ability1 to 3 are Q, W and E. Every one of them is tried by `tools/trainings/combos.py`.
pub const KNOWN: &[Known] = &[
    Known { hero: "Alarak", title: "Аларак: притянуть, молчание, молния", range: 7.0, steps: &["Ability2", "wait0.25", "Ability1", "Ability3@unit"] },
    Known { hero: "Alarak", title: "Аларак: отбросить", range: 7.0, steps: &["Ability2>away"] },
    // the second chain goes from the one who is caught to another hero or to the spike (his quest gives it), and draws the two together; the spike cannot be caught in its first second (KelThuzadGlacialSpikeBirth)
    Known { hero: "KelThuzad", title: "Кел'Тузад: цепи, шип, стянуть, звезда, разложение", range: 11.0, steps: &["Ability3", "hit", "Trait@between", "wait1.1", "Ability3@other", "Ability2@again", "Ability1@again"] },
    Known { hero: "KelThuzad", title: "Кел'Тузад: звезда и разложение", range: 9.0, steps: &["Ability2", "wait0.4", "Ability1"] },
    Known { hero: "KelThuzad", title: "Кел'Тузад: ледяная звезда", range: 9.0, steps: &["Ability2"] },
    Known { hero: "Stitches", title: "Стежок: крюк", range: 13.0, steps: &["Ability1"] },
    Known { hero: "Stitches", title: "Стежок: крюк и удар", range: 13.0, steps: &["Ability1", "hit", "Ability2"] },
    Known { hero: "Diablo", title: "Диабло: рывок и бросок", range: 6.0, steps: &["Ability1@unit", "wait0.3", "Ability3@unit"] },
    Known { hero: "Muradin", title: "Мурадин: молот и гром", range: 9.0, steps: &["Ability1", "hit", "Ability2"] },
    Known { hero: "Jaina", title: "Джайна: стрела, вьюга, конус", range: 8.0, steps: &["Ability1", "Ability2", "Ability3"] },
    Known { hero: "Kaelthas", title: "Кель'тас: гравитация и огненный столб", range: 9.0, steps: &["Ability3", "hit", "Ability1"] },
    Known { hero: "Wizard", title: "Ли-Мин: сфера и ракеты", range: 10.0, steps: &["Ability2", "Ability1"] },
    Known { hero: "L90ETC", title: "E.T.C.: подкат и соло", range: 7.0, steps: &["Ability1", "Ability2"] },
    Known { hero: "Garrosh", title: "Гаррош: раскол и бросок", range: 7.0, steps: &["Ability1", "hit", "Ability2@unit"] },
    Known { hero: "Kerrigan", title: "Керриган: хватка, клинки, опустошение", range: 5.0, steps: &["Ability3", "Ability2", "Ability1@unit"] },
    Known { hero: "Chromie", title: "Хроми: песок и дыхание", range: 14.0, steps: &["Ability2", "wait0.3", "Ability1"] },
    Known { hero: "Tyrande", title: "Тиранда: лунная вспышка", range: 11.0, steps: &["Ability3"] },
    Known { hero: "Arthas", title: "Артас: воющий ветер", range: 9.0, steps: &["Ability2"] },
    Known { hero: "Anubarak", title: "Ануб'арак: рывок и пронзание", range: 9.0, steps: &["Ability3", "wait1.2", "Ability1"] },
    Known { hero: "Nova", title: "Нова: снайперский выстрел", range: 13.0, steps: &["Ability1"] },
    Known { hero: "Hanzo", title: "Хандзо: штормовая стрела", range: 13.0, steps: &["Ability1"] },
    Known { hero: "Malfurion", title: "Малфурион: корни", range: 9.0, steps: &["Ability3"] },
    Known { hero: "Mephisto", title: "Мефисто: черепа и молнии", range: 8.0, steps: &["Ability1"] },
];
/// By level: how well one aims and dodges, the time he needs to see it, how much longer he waits between two combos.
const LEVELS: [(f32, f32, f32, f32); 4] = [(35.0, 20.0, 500.0, 1.5), (60.0, 45.0, 330.0, 1.2), (85.0, 70.0, 220.0, 1.0), (100.0, 92.0, 130.0, 0.8)];
impl Habit {
    /// He aims, dodges and hurries as one of this level (0 to 3) does. Who does not dodge at all goes on not dodging.
    pub fn plays_at(&mut self, level: usize) {
        let (aim, dodge, react, slow) = LEVELS[level.min(3)];
        if self.dodge > 0.0 {
            self.dodge = dodge;
        }
        self.react = react;
        for combo in &mut self.combos {
            (combo.aim, combo.every) = (aim, (6.0 * slow * 10.0).round() / 10.0);
        }
    }
    /// The same habit made easier or harder: 1 is as it was written. For a scenario that is played at a level of the pupil's choice.
    pub fn eased(&mut self, level: usize) {
        let (aim, dodge, react, slow) = LEVELS[level.min(3)];
        let was = LEVELS[1];
        self.dodge = (self.dodge * dodge / was.1).min(100.0);
        self.react *= react / was.2;
        for combo in &mut self.combos {
            combo.aim = (combo.aim * aim / was.0).min(100.0);
            combo.every *= slow / was.3;
        }
    }
    pub fn is_real(&self) -> bool {
        let real = |all: &[f32]| all.iter().all(|x| x.is_finite());
        let moves = |moves: &Moves| match moves {
            Moves::Stand | Moves::Chase { .. } | Moves::Strafe { .. } => true,
            Moves::Flee { far, .. } => real(&[*far]),
            Moves::Wander { zone } => real(zone),
            Moves::Box { at, size } => real(at) && real(size),
            Moves::Route { points, .. } => points.iter().all(|at| real(at)),
            Moves::Keep { near, far, .. } => real(&[*near, *far]),
            Moves::Guard { far, .. } => real(&[*far]),
        };
        let word = |step: &String| !step.is_empty() && step.chars().all(|c| c.is_ascii_alphanumeric() || "@>._".contains(c));
        let rules = self.rules.iter().all(|rule| moves(&rule.moves) && real(&[rule.apart, match rule.when { Sees::Weak { percent, .. } => percent, Sees::Near { far, .. } | Sees::Far { far, .. } => far }]));
        moves(&self.moves) && rules && self.leash.is_none_or(|leash| real(&leash)) && self.siege.is_none_or(|at| real(&at)) && real(&[self.dodge, self.react, self.apart, self.once.unwrap_or(0.0), self.judge.unwrap_or(0.0)]) && self.combos.iter().all(|combo| real(&[combo.every, combo.aim, combo.range, combo.least]) && combo.steps.iter().all(word))
    }
    /// A place on the ground it needs has not been shown yet.
    pub fn lacks_a_place(&self) -> bool {
        std::iter::once(&self.moves).chain(self.rules.iter().map(|rule| &rule.moves)).any(|moves| match moves {
            Moves::Wander { zone } => zone[2] <= 0.0,
            Moves::Box { size, .. } => size[0] <= 0.0 || size[1] <= 0.0,
            Moves::Route { points, .. } => points.is_empty(),
            _ => false,
        })
    }
    /// The line of `Command::Behave`.
    pub fn line(&self) -> String {
        let goes = |moves: &Moves| match moves {
            Moves::Stand => "stand".to_owned(),
            Moves::Wander { zone: [x, y, r] } => format!("wander {x} {y} {r}"),
            Moves::Box { at: [x, y], size: [w, h] } => format!("box {x} {y} {w} {h}"),
            Moves::Route { points, turn } => {
                let turn = match turn { Turn::Once => "once", Turn::Loop => "loop", Turn::Back => "back" };
                format!("route {turn} {}", points.iter().map(|[x, y]| format!("{x},{y}")).collect::<Vec<_>>().join(" "))
            }
            Moves::Keep { of, near, far } => format!("keep {of} {near} {far}"),
            Moves::Chase { of } => format!("chase {of}"),
            Moves::Flee { of, far } => format!("flee {of} {far}"),
            Moves::Strafe { of } => format!("strafe {of}"),
            Moves::Guard { whom, from, far } => format!("guard {whom} {from} {far}"),
        };
        let shoots = |of: u8, apart: f32| if apart > 0.0 { format!("attack {of} {apart}") } else { format!("attack {of}") };
        let mut parts = vec![goes(&self.moves)];
        parts.extend(self.leash.map(|[x, y, r]| format!("leash {x} {y} {r}")));
        if self.dodge > 0.0 {
            parts.push(format!("dodge {} {:.0}", self.dodge, self.react * 16.0 / 1000.0));
        }
        parts.extend(self.attack.map(|of| shoots(of, self.apart)));
        parts.extend(self.rules.iter().map(|rule| {
            let when = match rule.when { Sees::Weak { of, percent } => format!("weak {of} {percent}"), Sees::Near { of, far } => format!("near {of} {far}"), Sees::Far { of, far } => format!("far {of} {far}") };
            let shot = rule.attack.map_or(String::new(), |of| format!(" & {}", shoots(of, rule.apart)));
            format!("if {when} {} {}{shot}", if rule.casts { "cast" } else { "hold" }, goes(&rule.moves))
        }));
        if !self.fresh {
            parts.push("fresh 0".to_owned());
        }
        parts.extend(self.once.map(|after| format!("once {after}")));
        parts.extend(self.siege.map(|[x, y]| format!("siege {x} {y}")));
        parts.extend(self.judge.map(|window| format!("judge {window}")));
        parts.extend(self.combos.iter().filter(|combo| !combo.steps.is_empty()).map(|combo| {
            let far = if combo.least > 0.0 { format!("{}-{}", combo.least, combo.range) } else { combo.range.to_string() };
            format!("cast {} {} {} {far} {}", combo.at, combo.every, combo.aim, combo.steps.join(" "))
        }));
        parts.join("; ")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_is_written() {
        let habit = Habit {
            moves: Moves::Keep { of: 1, near: 6.0, far: 9.0 }, attack: Some(1), apart: 2.5,
            rules: vec![
                Rule { when: Sees::Weak { of: 0, percent: 30.0 }, moves: Moves::Flee { of: 1, far: 12.0 }, attack: None, apart: 0.0, casts: false },
                Rule { when: Sees::Near { of: 1, far: 5.0 }, moves: Moves::Chase { of: 1 }, attack: Some(1), apart: 0.0, casts: true },
            ], ..Habit::default()
        };
        assert_eq!(habit.line(), "keep 1 6 9; attack 1 2.5; if weak 0 30 hold flee 1 12; if near 1 5 cast chase 1 & attack 1");
        assert!(habit.is_real() && !habit.lacks_a_place());
        assert_eq!(serde_json::from_str::<Habit>(&serde_json::to_string(&habit).unwrap()).unwrap(), habit);
    }
    /// A file of before knows nothing of how far and how near.
    #[test]
    fn an_older_one() {
        let old: Habit = serde_json::from_str(r#"{"moves":{"is":"flee","of":1},"attack":2}"#).unwrap();
        assert_eq!((old.moves.clone(), old.apart, old.line().as_str()), (Moves::Flee { of: 1, far: FAR_ENOUGH }, 0.0, "flee 1 14; attack 2"));
        assert!(!serde_json::to_string(&old).unwrap().contains("far"));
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
