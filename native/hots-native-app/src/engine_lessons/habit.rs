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
    Flee { of: u8 },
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combo {
    pub at: u8,
    /// Seconds from one to the next.
    pub every: f32,
    /// How well he aims ahead, in percent.
    pub aim: f32,
    pub range: f32,
    pub steps: Vec<String>,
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
    /// Cooldowns and mana as new before every combo.
    pub fresh: bool,
    pub combos: Vec<Combo>,
}
impl Default for Habit {
    fn default() -> Self {
        Self { moves: Moves::Stand, leash: None, dodge: 0.0, react: 250.0, attack: None, fresh: true, combos: Vec::new() }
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
        Combo { at, every: 6.0, aim: 70.0, range: self.range, steps: self.steps.iter().map(|step| (*step).to_owned()).collect() }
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
        let moves = match &self.moves {
            Moves::Stand | Moves::Chase { .. } | Moves::Flee { .. } | Moves::Strafe { .. } => true,
            Moves::Wander { zone } => real(zone),
            Moves::Box { at, size } => real(at) && real(size),
            Moves::Route { points, .. } => points.iter().all(|at| real(at)),
            Moves::Keep { near, far, .. } => real(&[*near, *far]),
            Moves::Guard { far, .. } => real(&[*far]),
        };
        let word = |step: &String| !step.is_empty() && step.chars().all(|c| c.is_ascii_alphanumeric() || "@>._".contains(c));
        moves && self.leash.is_none_or(|leash| real(&leash)) && real(&[self.dodge, self.react]) && self.combos.iter().all(|combo| real(&[combo.every, combo.aim, combo.range]) && combo.steps.iter().all(word))
    }
    /// A place on the ground it needs has not been shown yet.
    pub fn lacks_a_place(&self) -> bool {
        match &self.moves {
            Moves::Wander { zone } => zone[2] <= 0.0,
            Moves::Box { size, .. } => size[0] <= 0.0 || size[1] <= 0.0,
            Moves::Route { points, .. } => points.is_empty(),
            _ => false,
        }
    }
    /// The line of `Command::Behave`.
    pub fn line(&self) -> String {
        let mut parts = vec![match &self.moves {
            Moves::Stand => "stand".to_owned(),
            Moves::Wander { zone: [x, y, r] } => format!("wander {x} {y} {r}"),
            Moves::Box { at: [x, y], size: [w, h] } => format!("box {x} {y} {w} {h}"),
            Moves::Route { points, turn } => {
                let turn = match turn { Turn::Once => "once", Turn::Loop => "loop", Turn::Back => "back" };
                format!("route {turn} {}", points.iter().map(|[x, y]| format!("{x},{y}")).collect::<Vec<_>>().join(" "))
            }
            Moves::Keep { of, near, far } => format!("keep {of} {near} {far}"),
            Moves::Chase { of } => format!("chase {of}"),
            Moves::Flee { of } => format!("flee {of}"),
            Moves::Strafe { of } => format!("strafe {of}"),
            Moves::Guard { whom, from, far } => format!("guard {whom} {from} {far}"),
        }];
        parts.extend(self.leash.map(|[x, y, r]| format!("leash {x} {y} {r}")));
        if self.dodge > 0.0 {
            parts.push(format!("dodge {} {:.0}", self.dodge, self.react * 16.0 / 1000.0));
        }
        parts.extend(self.attack.map(|of| format!("attack {of}")));
        if !self.fresh {
            parts.push("fresh 0".to_owned());
        }
        parts.extend(self.combos.iter().filter(|combo| !combo.steps.is_empty()).map(|combo| format!("cast {} {} {} {} {}", combo.at, combo.every, combo.aim, combo.range, combo.steps.join(" "))));
        parts.join("; ")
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
