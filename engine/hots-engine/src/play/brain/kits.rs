// Per-unit fight priorities. Mobility and unsupported abilities stay with the native tree.
use std::{collections::HashMap, sync::LazyLock};

pub(super) struct Kit {
    style: &'static str,
    pub caution: f32,
    pub heal: f32,
    moves: [String; 3],
}

static KITS: LazyLock<HashMap<&str, Kit>> = LazyLock::new(|| {
    include_str!("kits.txt")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let w: Vec<_> = l.split_ascii_whitespace().collect();
            let percent = |i: usize| w[i].parse::<f32>().unwrap() / 100.;
            let moves = [4, 5, 6].map(|i| {
                if w[i].starts_with("LostVikings") {
                    w[i].to_owned()
                } else {
                    format!("{}{}", w[0], w[i])
                }
            });
            (
                w[0],
                Kit {
                    style: w[1],
                    caution: percent(2),
                    heal: percent(3),
                    moves,
                },
            )
        })
        .collect()
});

pub(super) fn get(unit: &str) -> Option<&'static Kit> {
    KITS.get(match unit.strip_prefix("Hero").unwrap_or(unit) {
        "DVaMech" => "DVa",
        "AlexstraszaDragon" => "Alexstrasza",
        "MedivhRaven" => "Medivh",
        "TLVBaleog" | "LostVikingsBaleog" => "Baleog",
        "TLVOlaf" | "LostVikingsOlaf" => "Olaf",
        "TLVErik" | "LostVikingsErik" => "Erik",
        "GreymaneWorgen" => "Greymane",
        "AbathurSymbiote" => "Abathur",
        name => name,
    })
}

impl Kit {
    pub fn rank(&self, ability: &str, danger: bool, controlled: bool) -> usize {
        let first = if danger {
            2
        } else if controlled {
            1
        } else {
            0
        };
        if self.moves[first].eq_ignore_ascii_case(ability) {
            0
        } else if self.moves[0].eq_ignore_ascii_case(ability) {
            1
        } else if self.moves[1].eq_ignore_ascii_case(ability) {
            2
        } else {
            3
        }
    }

    // Only rank legal targets. Do not send a ranged hero past the frontline for a bonus.
    pub fn bonus(
        &self,
        life: f32,
        distance: f32,
        in_range: bool,
        diver: bool,
        isolated: bool,
        clustered: bool,
        controlled: bool,
    ) -> f32 {
        match self.style {
            "peel" if diver => 0.95,
            "protect" if diver => 0.65,
            "catch" if isolated => 0.50,
            "finish" if life < 0.37 && (in_range || isolated) => 0.60,
            "frontline" if in_range && distance < 4.0 => 0.40,
            "artillery" if controlled => 0.60,
            "cluster" if clustered => 0.40,
            "siege" if in_range => 0.40,
            _ => 0.0,
        }
    }

    pub fn spacing(&self) -> f32 {
        match self.style {
            "artillery" | "siege" => 1.22,
            "protect" => 1.12,
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roster() {
        let mut count = 0;
        for l in include_str!("kits.txt").lines().skip(1) {
            let name = l.split_whitespace().next().unwrap();
            let k = get(&format!("Hero{name}")).unwrap();
            assert!((1.0..=1.25).contains(&k.spacing()));
            assert!(k.caution > 0.0 && k.caution < 0.7 && (0.0..1.0).contains(&k.heal));
            assert!(matches!(
                k.style,
                "peel"
                    | "protect"
                    | "catch"
                    | "finish"
                    | "frontline"
                    | "artillery"
                    | "cluster"
                    | "siege"
            ));
            count += 1;
        }
        assert_eq!(KITS.len(), count);
        assert!(get("HeroDVaPilot").unwrap().caution > get("HeroDVaMech").unwrap().caution);
        assert!(get("HeroUnknown").is_none());
    }
    #[test]
    fn reacts() {
        let k = get("HeroJaina").unwrap();
        assert_eq!(k.rank("JainaFrostbolt", false, false), 0);
        assert_eq!(k.rank("JainaBlizzard", false, true), 0);
        assert_eq!(k.rank("JainaConeOfCold", true, true), 0);
        let tank = get("HeroMuradin").unwrap();
        assert!(
            tank.bonus(1., 1., true, true, false, false, false)
                > tank.bonus(1., 1., true, false, false, false, false)
        );
    }

    #[test]
    fn forms_and_situational_targets() {
        assert!(get("HeroAlexstraszaDragon").is_some());
        assert!(get("HeroMedivhRaven").is_some());
        assert_eq!(
            get("HeroTLVErik").unwrap().moves,
            get("Erik").unwrap().moves
        );
        assert_eq!(
            get("HeroGreymaneWorgen").unwrap().moves,
            get("Greymane").unwrap().moves
        );
        for k in KITS.values() {
            let score = |life, near, diver, isolated, grouped, held| {
                k.bonus(
                    life,
                    if near { 2. } else { 9. },
                    near,
                    diver,
                    isolated,
                    grouped,
                    held,
                )
            };
            assert_eq!(score(1., false, false, false, false, false), 0.);
            let better = match k.style {
                "protect" | "peel" => score(1., false, true, false, false, false),
                "finish" => {
                    assert_eq!(score(0.1, false, false, false, false, false), 0.);
                    score(0.1, true, false, false, false, false)
                }
                "catch" => score(1., false, false, true, false, false),
                "cluster" => score(1., false, false, false, true, false),
                "artillery" => score(1., false, false, false, false, true),
                "frontline" | "siege" => score(1., true, false, false, false, false),
                _ => panic!("missing test for {}", k.style),
            };
            assert!(better > 0.);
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
