//! What a map has beside its ground and its things: what is heard on it, how far the camera goes, who walks in the waves, a picture to draw after,
//! and the words of its own for the game's script.
use crate::{
    place::{At, Fixed},
    project::Project,
};
use serde::{Deserialize, Serialize};

/// The music of a match by its names in the game's data (CSoundtrack): at the beginning, then from the levels 1, 10 and 20 on
/// (`libCore_gv_mAPMapSoundtrack`).
pub type Music = [String; 4];
pub struct Tune {
    pub label: &'static str,
    pub names: [&'static str; 4],
}
const fn whole(label: &'static str, names: [&'static str; 4]) -> Tune {
    Tune { label, names }
}
const fn one(label: &'static str, name: &'static str) -> Tune {
    Tune { label, names: [name; 4] }
}
/// Those of the set all maps have (heroesdata.stormmod, soundtrackdata.xml).
pub const TUNES: [Tune; 22] = [
    whole("Вороний двор", ["MX_RavensCourt_Intro", "MX_RavensCourt_LVL_1", "MX_RavensCourt_LVL_10", "MX_RavensCourt_LVL_20"]),
    whole("Небесный храм", ["MX_SkyTemple_Intro", "MX_SkyTemple_LVL_1", "MX_SkyTemple_LVL_10", "MX_SkyTemple_LVL_20"]),
    whole("Причалы", ["MX_Docks_Intro", "MX_Docks_LVL_1", "MX_Docks_LVL_10", "MX_Docks_LVL_20"]),
    whole("Драконий край", ["MX_Dragonshire_Intro", "MX_Dragonshire_LVL_1", "MX_Dragonshire_LVL_10", "MX_Dragonshire_LVL_20"]),
    whole("Призрачные копи", ["MX_HauntedMines_Intro", "MX_HauntedMines_LVL_01", "MX_HauntedMines_LVL_10", "MX_HauntedMines_LVL_20"]),
    one("Тема «Кел'Тузад»", "MX_Heroes_KelThuzad"),
    one("Тема «Рагнарос»", "MX_Heroes_Ragnaros"),
    one("Тема «Смертокрыл»", "MX_Heroes_Deathwing"),
    one("Тема «Алекстраза»", "MX_Heroes_Alexstrasza"),
    one("Тема «Вариан»", "MX_Heroes_Varian"),
    one("Тема «Мефисто»", "MX_Heroes_Mephisto"),
    one("Тема «Империй»", "MX_Heroes_Imperius"),
    one("Тема «Малтаэль»", "MX_Heroes_Malthael"),
    one("Тема «Орфея»", "MX_Heroes_Orphea"),
    one("Тема «Ана»", "MX_Heroes_Ana"),
    one("Тема «Хандзо»", "MX_Heroes_Hanzo"),
    one("Тема «Гэндзи»", "MX_Heroes_Genji"),
    one("Тема «Стуков»", "MX_Heroes_InfestedStukov"),
    one("Рок-опера", "MX_Heroes_RockOpera"),
    one("Киберпанк", "MX_Heroes_Cyberpunk"),
    one("Хеллоуин", "MX_Heroes_Halloween24"),
    one("Без музыки", "Storm_Soundtrack_No_Sound"),
];

/// Something heard at a place of the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    /// Its name in the game's data (CSound).
    pub name: String,
    pub at: At,
    /// Seconds from one time to the next; 0: it goes on without an end by itself.
    #[serde(default)]
    pub every: Fixed,
}
/// No more of them: the engine has so many channels for all that is heard.
pub const MOST_SOUNDS: usize = 24;
/// The sounds of places all maps have and one can hear (heroesdata.stormmod, sounddata.xml: children of `Ambience_Object`; many others of them have the
/// volume -96, silence), and how often one is heard: 0 is one that goes on by itself (`LoopCount` -1).
pub const NOISES: [(&str, &str, u32); 22] = [
    ("Amb_3D_CampFire_Small_LP", "Костёр", 0),
    ("Amb_3D_CampFire_Med_LP", "Костёр побольше", 0),
    ("Amb_3D_Fire_Lrg_LP", "Большой огонь", 0),
    ("Doodad_Fountain_Small", "Фонтан", 0),
    ("Doodad_WaterWheel_LP", "Водяное колесо", 0),
    ("Doodad_Windmill_Loop", "Мельница", 0),
    ("Amb_3D_Steamvent_LP", "Пар", 0),
    ("Amb_3D_Creaks_WoodRope_LP", "Скрипят дерево и канаты", 0),
    ("Amb_3D_Creaks_RopeLight_LP", "Скрипит верёвка", 0),
    ("Amb_3D_Creaks_RopeHeavy_LP", "Скрипит канат", 0),
    ("Amb_3D_Docks_Buoy_LP", "Колокол на буе", 0),
    ("Amb_3D_DogsBarking_LP", "Лают собаки", 0),
    ("Critter_Pig_Vox", "Свиньи", 0),
    ("Critter_Squirrel_Vox_Chatter_LP", "Белка", 0),
    ("HallOfStorms_Heal_Loop", "Гул исцеления", 0),
    ("Gen_Nexus_Spawn_Loop", "Гул портала", 0),
    ("TutorialBeacon_Ambience", "Гул маяка", 0),
    ("Critter_Peasant_Hammering", "Стук молотка", 3),
    ("Critter_Peasant_ChoppingWood", "Рубят дрова", 4),
    ("Critter_Peasant_Sawing_Fwd", "Пилят", 4),
    ("Amb_3D_Bird_FlyAway", "Взлетают птицы", 15),
    ("Amb_3D_CreaksWood", "Скрипит мост", 8),
];

/// Some of one kind that walk in a wave together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub unit: String,
    pub many: u8,
}
/// The troops of the lanes when they are not the game's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waves {
    /// Seconds from one wave to the next.
    pub every: Fixed,
    /// The first walks in front.
    pub blue: Vec<Group>,
    /// None: the same as the blue ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub red: Option<Vec<Group>>,
}
/// The game's script keeps so many groups of a wave (`libCore_gv_dataMinionWaveCompositionMaxGroupCount`).
pub const MOST_GROUPS: usize = 5;
pub const MOST_OF_A_GROUP: u8 = 10;
/// Who can walk in a wave: the four the game sends itself, by the numbers of its script (`libCore_ge_MinionTypes_...`), and others all maps have.
pub const TROOPS: [(&str, &str, i32); 13] = [
    ("FootmanMinion", "Пехотинцы", 1),
    ("WizardMinion", "Маги", 2),
    ("RangedMinion", "Стрелки", 3),
    ("CatapultMinion", "Катапульта", 4),
    ("MercLanerSiegeGiant", "Осадные великаны", 0),
    ("MercLanerMeleeKnight", "Рыцари", 0),
    ("MercLanerRangedMage", "Чародеи", 0),
    ("MercSiegeTrooperLaner", "Копейщики", 0),
    ("TerranHellbat", "Геллитроны", 0),
    ("MercGoblinSapperLaner", "Гоблины-сапёры", 0),
    ("MercSummonerLaner", "Падший шаман", 0),
    ("MercLanerSentinel", "Часовой", 0),
    ("JungleGraveGolemLaner", "Босс", 0),
];
/// The script's numbers for units of one's own choice: the two it treats as catapults (8, 12) come only when a town has fallen.
const FREE: [i32; 10] = [5, 6, 7, 9, 10, 11, 13, 14, 15, 16];
impl Default for Waves {
    /// As the game has it: every 30 seconds (`libCore_gv_bALMinionWaveInterval`), and libCore_gt_DataMinionWaveCompositionData_Func.
    fn default() -> Self {
        let group = |unit: &str, many| Group { unit: unit.to_owned(), many };
        Self { every: Fixed::of(30.0), blue: vec![group("FootmanMinion", 3), group("WizardMinion", 1), group("RangedMinion", 3), group("CatapultMinion", 1)], red: None }
    }
}
/// One group as the script is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// 1: the blue side, 2: the red one.
    pub team: i32,
    /// So many groups the side's wave has, and which of them this is, from 1.
    pub count: i32,
    pub place: i32,
    /// The script's number of its kind.
    pub kind: i32,
    pub unit: String,
    pub many: i32,
}
impl Waves {
    pub fn told(&self) -> Vec<Told> {
        let mut free = FREE.into_iter();
        let mut own: Vec<(String, i32)> = Vec::new();
        let mut all = Vec::new();
        for (team, groups) in [(1, &self.blue), (2, self.red.as_ref().unwrap_or(&self.blue))] {
            let groups: Vec<&Group> = groups.iter().filter(|group| group.many > 0 && !group.unit.is_empty()).take(MOST_GROUPS).collect();
            for (k, group) in groups.iter().enumerate() {
                let known = TROOPS.iter().find(|one| one.0 == group.unit && one.2 > 0).map(|one| one.2).or_else(|| own.iter().find(|one| one.0 == group.unit).map(|one| one.1));
                let kind = known.unwrap_or_else(|| {
                    let kind = free.next().unwrap_or(1); // ten groups at the most
                    own.push((group.unit.clone(), kind));
                    kind
                });
                all.push(Told { team, count: groups.len() as i32, place: k as i32 + 1, kind, unit: group.unit.clone(), many: i32::from(group.many.min(MOST_OF_A_GROUP)) });
            }
        }
        all
    }
}

/// A picture that lies over the ground while the map is edited: a plan drawn elsewhere. It is in the map's own folder and never in the match.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Backdrop {
    /// The file's name in the map's folder.
    pub file: String,
    /// Its middle, and how many cells it is wide and high.
    pub at: At,
    pub size: [Fixed; 2],
    /// Hundredths: 100 hides the ground.
    pub strength: u8,
}

/// The least square the camera can be shut in, in cells.
pub const LEAST_VIEW: f64 = 16.0;
impl Project {
    /// Left, bottom, right, top of where the camera goes; none: everywhere.
    pub fn view_bounds(&self) -> Option<[f64; 4]> {
        let [[ax, ay], [bx, by]] = self.bounds?.map(At::real);
        let [left, bottom, right, top] = [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)];
        (right - left >= LEAST_VIEW && top - bottom >= LEAST_VIEW).then_some([left, bottom, right, top])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wave_has_numbers_the_script_knows() {
        let told = Waves::default().told();
        assert_eq!(told.len(), 8);
        assert_eq!(told[..4].iter().map(|one| (one.team, one.kind, one.many)).collect::<Vec<_>>(), [(1, 1, 3), (1, 2, 1), (1, 3, 3), (1, 4, 1)]);
        let group = |unit: &str| Group { unit: unit.to_owned(), many: 200 };
        let waves = Waves { blue: ["a", "b", "c", "d", "e", "f"].map(group).to_vec(), red: Some(["f", "g", "h", "a", "j"].map(group).to_vec()), ..Waves::default() };
        let told = waves.told();
        assert_eq!(told.len(), 10);
        assert!(told.iter().all(|one| one.many == 10 && one.count == 5 && ![0, 1, 2, 3, 4, 8, 12].contains(&one.kind)));
        // the same unit is the same number on both sides
        assert_eq!(told[0].kind, told[8].kind);
        let mut kinds: Vec<i32> = told.iter().map(|one| one.kind).collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), 9);
    }
}

/// A picture file's bytes (JPEG): in the map's files two letters for each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Picture(pub std::sync::Arc<Vec<u8>>);
/// So many of one's own among the ground's textures; each no longer than this, a room sends them with the map.
pub const MOST_PICTURES: usize = 4;
pub const LONGEST_PICTURE: usize = 300 << 10;
impl From<Picture> for String {
    fn from(picture: Picture) -> Self {
        picture.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}
impl TryFrom<String> for Picture {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        if text.len() > 2 * LONGEST_PICTURE || text.len() % 2 != 0 || !text.is_ascii() {
            return Err("картинка земли слишком велика или обрывается".to_owned());
        }
        let bytes: Result<Vec<u8>, _> = (0..text.len() / 2).map(|k| u8::from_str_radix(&text[2 * k..2 * k + 2], 16)).collect();
        bytes.map(|bytes| Self(bytes.into())).map_err(|why| why.to_string())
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
