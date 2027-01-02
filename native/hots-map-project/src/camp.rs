//! A camp of mercenaries. Who guards it, the times and the places are those of the game's own battlegrounds: docs/handover/map-editor.md.
use crate::place::{Angle, At, Fixed};
use serde::{Deserialize, Serialize};

/// The game's script keeps so many of them (`libMapM_gv_jungleCreepCamps`).
pub const MOST_CAMPS: usize = 15;

/// And so many guards, and so many who go with the winner (`libMapM_gv_dataJungleMaxNumberOfDefendersPerCamp`, `...OfMercsSpawned`).
pub const MOST_GUARDS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampKind {
    Siege,
    Knights,
    Boss,
    Troopers,
    Hellbats,
    Sappers,
    Summoner,
    Sentinel,
    Turret,
    Healing,
    Bruisers,
    Goliaths,
    Slime,
    Archangel,
    Ent,
}
/// What is known of a kind.
struct Known {
    /// As the map's script knows it (`TankField_CampKind`, hots-formats/arena.rs), or as the script's own list of the guards has it.
    name: &'static str,
    label: &'static str,
    /// The script's numbers for those that guard it and for those that go with the side that has taken it.
    numbers: [u8; 2],
    guards: &'static [&'static str],
    /// Where they stand, the banner, and what gives out a turret or healing: from the middle, in cells, for a camp that faces 270°.
    posts: &'static [[f64; 2]],
    flag: [f64; 2],
    chest: Option<[f64; 2]>,
    mercs: &'static [&'static str],
    /// Seconds until they come, and until they come again.
    times: [f64; 2],
    /// The set of data (`PACKS`) they are in.
    pack: Option<&'static str>,
}
const ENT_GUARDS: [&str; 1] = [crate::role::ENT[0]];
const ENT_MERCS: [&str; 1] = [crate::role::ENT[1]];
const KNIGHT: &str = "MercDefenderMeleeKnight";
const THREE: &[[f64; 2]] = &[[0.35, 2.59], [0.76, -2.17], [1.96, 0.18]];
impl CampKind {
    pub const ALL: [Self; 15] = [
        Self::Siege,
        Self::Knights,
        Self::Boss,
        Self::Ent,
        Self::Turret,
        Self::Healing,
        Self::Hellbats,
        Self::Bruisers,
        Self::Goliaths,
        Self::Troopers,
        Self::Sappers,
        Self::Summoner,
        Self::Sentinel,
        Self::Slime,
        Self::Archangel,
    ];
    /// Guards, times and rewards are those of the game's scripts, the places those of its battlegrounds: docs/handover/map-editor.md.
    fn known(self) -> Known {
        let of = |name, label, numbers, guards, posts, flag, mercs, times| Known { name, label, numbers, guards, posts, flag, chest: None, mercs, times, pack: None };
        let boss: (&[[f64; 2]], [f64; 2]) = (&[[0.0, 0.0]], [-4.0, 4.5]);
        match self {
            Self::Siege => of("SiegeGiants", "Осадный лагерь", [1, 1], &["MercDefenderSiegeGiant"; 2], &[[1.5, -1.5], [-1.5, 1.5]], [-2.0, 1.0], &["MercLanerSiegeGiant"; 2], [30.0, 180.0]),
            Self::Knights => of(
                "Knights",
                "Лагерь рыцарей",
                [2, 2],
                &[KNIGHT, KNIGHT, KNIGHT, "MercDefenderRangedMage"],
                &[[1.5, 1.5], [-1.5, 1.5], [-1.5, -1.5], [1.5, -1.5]],
                [3.5, 3.5],
                &["MercLanerMeleeKnight", "MercLanerMeleeKnight", "MercLanerMeleeKnight", "MercLanerRangedMage"],
                [30.0, 240.0],
            ),
            Self::Boss => of("GraveGolem", "Босс", [3, 3], &["JungleGraveGolemDefender"], boss.0, boss.1, &["JungleGraveGolemLaner"], [300.0, 300.0]),
            // a boss of our own, made like the one before
            Self::Ent => of("Ent", "Босс «Хранительница Зимнего Покрова»", [3, 3], &ENT_GUARDS, boss.0, [-5.0, 5.5], &ENT_MERCS, [30.0, 300.0]),
            // the Battlefield of Eternity
            Self::Troopers => of("SiegeTroopers", "Копейщики", [6, 6], &["MercSiegeTrooperDefender"; 3], &[[2.15, -1.1], [0.15, 0.9], [-1.85, -1.1]], [2.65, 3.4], &["MercSiegeTrooperLaner"; 3], [30.0, 180.0]),
            Self::Summoner => of(
                "Summoner",
                "Падший шаман",
                [9, 9],
                &["MercSummonerDefender", "MercSummonerDefenderMinion", "MercSummonerDefenderMinion"],
                &[[1.57, 0.2], [0.07, 2.2], [0.07, -1.8]],
                [1.57, 3.7],
                &["MercSummonerLaner"],
                [30.0, 240.0],
            ),
            // Alterac Pass
            Self::Hellbats => of("Hellbats", "Геллитроны", [6, 6], &["TerranHellbatDefender"; 3], THREE, [2.0, 3.5], &["TerranHellbat"; 3], [30.0, 180.0]),
            Self::Sappers => of("Sappers", "Гоблины-сапёры", [6, 6], &["MercGoblinSapperDefender"; 3], THREE, [2.0, 3.5], &["MercGoblinSapperLaner"; 3], [30.0, 180.0]),
            // Hanamura
            Self::Sentinel => of("Sentinel", "Часовой", [2, 2], &["MercDefenderSentinel"], &[[0.0, 0.0]], [3.73, -1.88], &["MercLanerSentinel"], [30.0, 150.0]),
            // Volskaya
            Self::Turret => Known {
                chest: Some([0.0, 4.84]),
                pack: Some("overwatchdata"),
                ..of("Turret", "Лагерь с турелью", [5, 5], &["OverwatchTurret", "OverwatchMechanic"], &[[0.0, 0.0], [1.5, 2.0]], [2.5, 4.5], &[], [30.0, 150.0])
            },
            Self::Healing => Known {
                chest: Some([0.0, 3.71]),
                pack: Some("overwatchdata"),
                ..of("Healing", "Лагерь лечения", [10, 10], &["MercDefenderMeleeIndividual"], &[[0.0, 2.0]], [2.75, 3.25], &[], [30.0, 180.0])
            },
            Self::Bruisers => Known {
                pack: Some("overwatchdata"),
                ..of(
                    "Bruisers",
                    "Брузаки",
                    [7, 7],
                    &["MercDefenderMeleeBruiser", "MercDefenderMeleeBruiser2", "MercDefenderMeleeBruiser3"],
                    &[[1.88, 1.23], [0.12, -2.26], [-2.02, 1.02]],
                    [3.5, -1.0],
                    &[],
                    [30.0, 120.0],
                )
            },
            // Braxis, Warhead Junction
            Self::Goliaths => Known {
                pack: Some("starcraft"),
                ..of(
                    "Goliaths",
                    "Голиафы и ворон",
                    [8, 8],
                    &["TerranGoliathDefender", "TerranGoliathDefender", "TerranGoliathDefender", "TerranRavenDefender"],
                    &[[-2.0, 2.0], [-2.0, -2.0], [1.5, 2.0], [1.5, -2.0]],
                    [3.5, 2.0],
                    &["TerranGoliath", "TerranGoliath", "TerranGoliath", "TerranRaven"],
                    [30.0, 240.0],
                )
            },
            Self::Slime => Known { pack: Some("warheadjunctiondata"), ..of("Slime", "Босс-слизевик", [11, 11], &["SlimeBossDefender"], boss.0, boss.1, &["SlimeBossLaner"], [300.0, 300.0]) },
            Self::Archangel => Known { pack: Some("braxisholdoutdata"), ..of("Archangel", "Босс «Архангел»", [3, 3], &["TerranArchangelDefender"], boss.0, boss.1, &["TerranArchangelLaner"], [300.0, 250.0]) },
        }
    }
    pub fn name(self) -> &'static str {
        self.known().name
    }
    pub fn label(self) -> &'static str {
        self.known().label
    }
    pub fn numbers(self) -> [u8; 2] {
        self.known().numbers
    }
    /// The units at the posts, one by one.
    pub fn guards(self) -> &'static [&'static str] {
        self.known().guards
    }
    /// Those that go along the lane with the side that has taken it.
    pub fn mercs(self) -> &'static [&'static str] {
        self.known().mercs
    }
    /// Its units are on a ground of the map's own alone.
    pub fn needs_own_ground(self) -> bool {
        self.guards().iter().any(|unit| crate::role::needs_own_ground(unit))
    }
    pub fn pack(self) -> Option<&'static str> {
        self.known().pack
    }
    /// The script knows it without being told anything more: all it had before 28.12.2026.
    fn is_plain(self) -> bool {
        matches!(self, Self::Siege | Self::Knights | Self::Boss)
    }
}
/// One that stands at a camp: from its middle, for a camp that faces 270°.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guard {
    pub unit: String,
    pub at: At,
    /// Beside the camp's own.
    #[serde(default)]
    pub facing: Angle,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camp {
    pub kind: CampKind,
    /// Seconds until the guards come, and until they come again after it was taken.
    pub first: Fixed,
    pub again: Fixed,
    /// Seconds to stand in the circle, and how wide it is.
    pub capture: Fixed,
    pub radius: Fixed,
    /// How far from the middle the guards go after a hero.
    pub leash: Fixed,
    /// Whoever stands there and goes with the winner, when it is not what the kind has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guards: Option<Vec<Guard>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mercs: Option<Vec<String>>,
}
impl Camp {
    pub fn new(kind: CampKind) -> Self {
        let [first, again] = kind.known().times;
        Self { kind, first: Fixed::of(first), again: Fixed::of(again), capture: Fixed::of(1.5), radius: Fixed::of(3.0), leash: Fixed::of(12.0), guards: None, mercs: None }
    }
    pub fn guards(&self) -> Vec<Guard> {
        let of_the_kind = || {
            let known = self.kind.known();
            known.guards.iter().zip(known.posts).map(|(unit, [x, y])| Guard { unit: (*unit).to_owned(), at: At::of(*x, *y), facing: Angle::default() }).collect()
        };
        self.guards.clone().unwrap_or_else(of_the_kind)
    }
    pub fn mercs(&self) -> Vec<String> {
        self.mercs.clone().unwrap_or_else(|| self.kind.mercs().iter().map(|unit| (*unit).to_owned()).collect())
    }
    /// The script has to be told who stands there.
    pub fn is_told(&self) -> bool {
        self.guards.is_some() || self.mercs.is_some() || !self.kind.is_plain()
    }
    /// Who stands where on the map, and which way.
    pub fn posts(&self, at: At, facing: Angle) -> Vec<Guard> {
        self.guards().into_iter().map(|guard| Guard { at: placed(guard.at, at, facing), facing: guard.facing.turned(facing), ..guard }).collect()
    }
    /// The guards as `posts` has them, told where they are to stand on the map.
    pub fn set_posts(&mut self, posts: Vec<Guard>, at: At, facing: Angle) {
        let back = Angle::of(270.0 - facing.degrees());
        self.guards = Some(posts.into_iter().take(MOST_GUARDS).map(|guard| Guard { at: guard.at.around(at, back).minus(at), facing: guard.facing.turned(Angle::of(-facing.degrees())), ..guard }).collect());
    }
    /// Without it inside the leash the game leaves the camp out.
    pub fn flag(&self, at: At, facing: Angle) -> At {
        let [x, y] = self.kind.known().flag;
        placed(At::of(x, y), at, facing)
    }
    pub fn chest(&self, at: At, facing: Angle) -> Option<At> {
        self.kind.known().chest.map(|[x, y]| placed(At::of(x, y), at, facing))
    }
    pub(crate) fn mirror(&mut self) {
        for guard in self.guards.iter_mut().flatten() {
            guard.at.x = Fixed(-guard.at.x.0);
            guard.facing = Angle::of(-guard.facing.degrees());
        }
    }
}
fn placed(post: At, at: At, facing: Angle) -> At {
    at.plus(post).around(at, Angle::of(facing.degrees() - 270.0))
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
