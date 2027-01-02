//! What a unit that was put on the map does when the map is played: when it comes, how many of it, and where they go.
use crate::place::{At, Fixed};
use serde::{Deserialize, Serialize};

/// No more of one thing at once, and no more places of a way.
pub const MOST_OF_IT: u8 = 20;
pub const LONGEST_WAY: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Habit {
    /// It stays where it is and does what its kind does by itself.
    #[default]
    Stand,
    /// It fights what comes near and goes back to its place.
    Guard,
    /// From place to place along the way, back again, and so on, fighting on the way.
    Patrol,
    /// From the last place on to the first.
    Round,
    /// Along the way to its end, fighting all it meets, and it stays there.
    Attack,
    /// The same without looking at anybody.
    Walk,
    /// A hero alone: the game's own AI plays him.
    Plays,
}
impl Habit {
    /// The habit, what the user calls it, and what he is told of it.
    pub const ALL: [(Self, &'static str, &'static str, &'static str); 6] = [
        (Self::Stand, "stand", "Стоит", "Остаётся на месте"),
        (Self::Guard, "guard", "Охраняет место", "Отходит за врагом и возвращается"),
        (Self::Patrol, "patrol", "Ходит туда и обратно", "По точкам пути до конца и назад, нападает на врагов"),
        (Self::Round, "round", "Ходит по кругу", "По точкам пути, после последней снова к первой"),
        (Self::Attack, "attack", "Идёт в атаку", "По точкам пути до последней, нападает на всех по дороге"),
        (Self::Walk, "walk", "Идёт мирно", "По точкам пути до последней, ни на кого не отвлекается"),
    ];
    /// The same of a hero.
    pub const OF_A_HERO: [(Self, &'static str, &'static str, &'static str); 7] = [
        (Self::Stand, "stand", "Стоит", "Ждёт того, кто будет им играть"),
        (Self::Plays, "plays", "Играет сам", "Его ведёт ИИ игры: линии, бои, способности"),
        Self::ALL[1],
        Self::ALL[2],
        Self::ALL[3],
        Self::ALL[4],
        Self::ALL[5],
    ];
    pub fn has_a_way(self) -> bool {
        !matches!(self, Self::Stand | Self::Guard | Self::Plays)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Duty {
    pub habit: Habit,
    /// The places it goes to one after another, as seen from its own: a way moves, turns and is copied with the one that goes it.
    pub way: Vec<At>,
    /// How many come at once.
    pub many: u8,
    /// Seconds until they come, 0: they are there; and until the next ones come, 0: there are no next ones.
    pub first: Fixed,
    pub again: Fixed,
    /// No new ones come while so many of them live.
    pub most: u8,
    /// How far from its place one that guards goes, in cells.
    pub leash: Fixed,
    /// They come when a rule of the map calls them, not by the clock.
    pub called: bool,
    /// How well the AI plays the hero, 7 to 13 (ailib_h.galaxy).
    pub skill: u8,
}

impl Default for Duty {
    fn default() -> Self {
        Self { habit: Habit::Stand, way: Vec::new(), many: 1, first: Fixed(0), again: Fixed(0), most: 10, leash: Fixed::of(10.0), called: false, skill: 12 }
    }
}
impl Duty {
    /// It is as if there was none.
    pub fn is_none(&self) -> bool {
        self.habit == Habit::Stand && self.many <= 1 && self.first.0 <= 0 && self.again.0 <= 0 && !self.called
    }
    /// The places on the map, its own one first.
    pub fn places(&self, at: At) -> Vec<At> {
        let way = if self.habit.has_a_way() { &self.way[..self.way.len().min(LONGEST_WAY)] } else { &[] };
        std::iter::once(at).chain(way.iter().map(|to| to.plus(at))).collect()
    }
    /// The place after this one, by their numbers in `places`; none: it has come to the end.
    pub fn next(&self, now: usize, back: bool) -> Option<(usize, bool)> {
        let last = self.places(At::default()).len() - 1;
        match self.habit {
            _ if last == 0 => None,
            Habit::Stand | Habit::Guard | Habit::Plays => None,
            Habit::Attack | Habit::Walk => (now < last).then_some((now + 1, false)),
            Habit::Round => Some(((now + 1) % (last + 1), false)),
            Habit::Patrol if back && now > 0 => Some((now - 1, true)),
            Habit::Patrol if back || now < last => Some((now + 1, false)),
            Habit::Patrol => Some((now - 1, true)),
        }
    }
    /// Where the `k`th of them stands: the first in the middle, the others in rings about it.
    pub fn stands(&self, k: usize) -> At {
        if k == 0 {
            return At::default();
        }
        // six in the first ring, twelve in the next one
        let (ring, of) = if k <= 6 { (1.0, (k - 1, 6)) } else { (2.0, (k - 7, 12)) };
        let turn = of.0 as f64 / f64::from(of.1) * std::f64::consts::TAU;
        At::of(1.4 * ring * turn.cos(), 1.4 * ring * turn.sin())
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
