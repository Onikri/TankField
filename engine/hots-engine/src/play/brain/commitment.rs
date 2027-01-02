//! Decide when a lone Viking or an unsupported diver should break contact.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Viking {
    Erik,
    Baleog,
    Olaf,
}

pub fn viking(path: &str) -> Option<Viking> {
    let file = path.split('~').next()?.rsplit(['/', '\\']).next()?;
    let stem = file.split('.').next()?;
    if stem.eq_ignore_ascii_case("tlverik") {
        Some(Viking::Erik)
    } else if stem.eq_ignore_ascii_case("tlvbaleog") {
        Some(Viking::Baleog)
    } else if stem.eq_ignore_ascii_case("tlvolaf") {
        Some(Viking::Olaf)
    } else {
        None
    }
}

impl Viking {
    pub fn retreat(self, hp: f32, nearest: f32, enemies: usize, backup: usize) -> bool {
        let (distance, life) = match self {
            Self::Erik => (8.5, 0.78),
            Self::Baleog => (7.5, 0.68),
            Self::Olaf => (6.5, 0.52),
        };
        enemies > 0 && nearest < distance && backup == 0 && (hp < life || enemies >= 2)
    }
}

pub fn disengage(unit: &str, hp: f32, enemies: usize, backup: usize, finish: bool) -> bool {
    let limit = match unit {
        "HeroGenji" => 0.51,
        "HeroTracer" => 0.54,
        "HeroGreymaneWorgen" => 0.46,
        "HeroIllidan" => 0.39,
        "HeroChen" => 0.32,
        _ => return false,
    };
    enemies >= backup + 2 && hp < limit && !(finish && hp > 0.28 && enemies == 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_viking_trees() {
        assert_eq!(viking("AI/TLVErik.aitree~00112233"), Some(Viking::Erik));
        assert_eq!(viking("AI\\TLVBaleog.aitree"), Some(Viking::Baleog));
        assert_eq!(viking("tlvolaf"), Some(Viking::Olaf));
        assert_eq!(viking("TLVBaseViking.aitree"), None);
        assert_eq!(viking("TLVErikClone"), None);
    }
    #[test]
    fn solo_lane() {
        assert!(Viking::Erik.retreat(0.7, 7., 1, 0));
        assert!(!Viking::Olaf.retreat(0.7, 6., 1, 0));
        assert!(Viking::Olaf.retreat(0.9, 6., 2, 0));
        assert!(!Viking::Baleog.retreat(0.4, 7., 1, 1));
        assert!(!Viking::Baleog.retreat(0.4, 10., 2, 0));
    }
    #[test]
    fn preserve_favorable_fights() {
        assert!(disengage("HeroGenji", 0.45, 2, 0, false));
        assert!(!disengage("HeroGenji", 0.45, 2, 1, false));
        assert!(!disengage("HeroGenji", 0.45, 2, 0, true));
        assert!(disengage("HeroGenji", 0.20, 2, 0, true));
        assert!(!disengage("HeroGreymane", 0.30, 2, 0, false));
        assert!(disengage("HeroGreymaneWorgen", 0.30, 2, 0, false));
        assert!(!disengage("HeroChen", 0.45, 2, 0, false));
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
