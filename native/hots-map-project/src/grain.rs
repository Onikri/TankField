//! What a texture lies like: evenly, in spots, as cracks or the joints of stones. The strength at a place comes of the place alone, so a stroke that
//! goes over it twice, or another program, makes the same.
use crate::{
    area::{cloud, hash, noise, part},
    lines::smooth,
    place::Fixed,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrainForm {
    #[default]
    Even,
    Spots,
    /// Small ones, each by itself.
    Specks,
    /// Long thin ones that lie one way.
    Streaks,
    Cracks,
    /// The joints between laid stones.
    Joints,
    /// Ripples of sand, furrows.
    Waves,
    /// Where the brush ends.
    Rim,
    /// Two tracks along the way of the brush.
    Ruts,
}
impl GrainForm {
    pub const ALL: [(Self, &'static str, &'static str, &'static str); 9] = [
        (Self::Even, "even", "Ровно", "Сплошной слой"),
        (Self::Spots, "spots", "Пятна", "Неровные пятна разной величины"),
        (Self::Specks, "specks", "Крапинки", "Мелкие отдельные точки"),
        (Self::Streaks, "streaks", "Штрихи", "Длинные тонкие мазки в одну сторону"),
        (Self::Cracks, "cracks", "Трещины", "Сетка трещин"),
        (Self::Joints, "joints", "Кладка", "Швы между камнями"),
        (Self::Waves, "waves", "Волны", "Рябь или борозды"),
        (Self::Rim, "rim", "Кайма", "Только по краю кисти"),
        (Self::Ruts, "ruts", "Колеи", "Две полосы вдоль мазка"),
    ];
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.iter().find(|one| one.1 == key).map(|one| one.0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grain {
    pub form: GrainForm,
    /// Cells from one spot, stone or ripple to the next.
    pub size: Fixed,
    /// 0 to 1: how much of the ground it takes.
    pub share: Fixed,
}
impl Default for Grain {
    fn default() -> Self {
        Self { form: GrainForm::Even, size: Fixed::of(2.0), share: Fixed::of(0.5) }
    }
}
fn bump(value: f64, middle: f64, wide: f64) -> f64 {
    smooth(1.0 - (value - middle).abs() / wide)
}
impl Grain {
    pub fn new(form: GrainForm, size: f64, share: f64) -> Self {
        Self { form, size: Fixed::of(size), share: Fixed::of(share) }
    }
    /// 0 to 1 at a place given in cells; `brush`: how strong the brush itself is there.
    pub fn strength(&self, [x, y]: [f64; 2], brush: f64, salt: u64) -> f64 {
        let (size, share) = (self.size.real().max(0.25), self.share.real().clamp(0.0, 1.0));
        let (u, v) = (x / size, y / size);
        // of all places of such a noise that share lies above the line
        let spots = |value: f64, soft: f64| smooth((value - (0.5 + (0.5 - share) * 0.46)) / soft + 0.5);
        match self.form {
            GrainForm::Even => brush,
            GrainForm::Spots => brush * spots(cloud([u, v], salt), 0.07),
            GrainForm::Specks => {
                let (i, j) = (u.floor() as i64, v.floor() as i64);
                let dot = |a: i64, b: i64| {
                    let h = |n: u64| part(hash(i + a, j + b, salt ^ n));
                    let radius = 0.2 + 0.28 * h(3);
                    let (dx, dy) = (u - (i + a) as f64 - 0.2 - 0.6 * h(1), v - (j + b) as f64 - 0.2 - 0.6 * h(2));
                    if h(4) < share { smooth((radius - dx.hypot(dy)) / 0.16 + 0.5) } else { 0.0 }
                };
                brush * (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).map(|(a, b)| dot(a, b)).fold(0.0, f64::max)
            }
            GrainForm::Streaks => {
                let bent = noise([u / 4.0, v / 4.0], salt ^ 11) * 1.4;
                brush * spots(cloud([(u + v * 0.35) / 3.2, (v - u * 0.35 + bent) * 1.6], salt), 0.12)
            }
            GrainForm::Cracks => {
                // crooked, not of straight pieces
                let (u, v) = (u + (noise([u * 2.3, v * 2.3], salt ^ 12) - 0.5) * 0.35, v + (noise([u * 2.3 + 7.0, v * 2.3], salt ^ 13) - 0.5) * 0.35);
                let (i, j) = (u.floor() as i64, v.floor() as i64);
                let (mut first, mut second) = (f64::MAX, f64::MAX);
                for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))) {
                    let h = |n: u64| part(hash(i + a, j + b, salt ^ n));
                    let far = (u - (i + a) as f64 - h(1)).hypot(v - (j + b) as f64 - h(2));
                    if far < first { (first, second) = (far, first) } else { second = second.min(far) }
                }
                brush * smooth((share * 0.32 - (second - first)) / 0.09 + 0.5)
            }
            GrainForm::Joints => {
                let row = v.floor();
                let u = (u / 1.5) + if row as i64 % 2 == 0 { 0.0 } else { 0.5 } + (part(hash(row as i64, 0, salt)) - 0.5) * 0.16;
                let rough = (noise([x * 2.1, y * 2.1], salt ^ 14) - 0.5) * 0.12;
                let to_a_joint = ((0.5 - (u.fract().rem_euclid(1.0) - 0.5).abs()) * 1.5).min(0.5 - (v - row - 0.5).abs());
                brush * smooth((share * 0.24 + rough - to_a_joint) / 0.1 + 0.5)
            }
            GrainForm::Waves => {
                let bent = (noise([u / 3.0, v / 3.0], salt ^ 15) - 0.5) * 2.2 + (noise([u, v], salt ^ 16) - 0.5) * 0.35;
                let wave = 0.5 + 0.5 * ((v + u * 0.25 + bent) * std::f64::consts::TAU).sin();
                brush * smooth((wave - (1.0 - share)) / 0.3 + 0.5)
            }
            // these two are made of the brush: 0 at its rim, 1 in its middle
            GrainForm::Rim => bump(brush, 0.3, 0.3) * (0.35 + 1.1 * share * noise([u, v], salt ^ 17)).min(1.0),
            GrainForm::Ruts => bump(brush, 0.52, 0.1 + 0.25 * share) * (0.45 + 0.75 * noise([u, v], salt ^ 18)).min(1.0),
        }
    }
}

/// One texture of a mix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stain {
    /// Which of the eight of each of the map's sets it is.
    pub layers: [Option<u8>; 8],
    pub grain: Grain,
    /// 0 to 256.
    pub force: i32,
}
pub const MOST_STAINS: usize = 4;

/// What a texture is for: each family of the game's grounds has one of its own for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Grass,
    Earth,
    Mud,
    Road,
    Rock,
    Shore,
    Paved,
}
/// Paint of several textures, one over the other.
pub struct Mix {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// What it is best drawn with: how soft the brush is.
    pub soft: f64,
    pub stains: &'static [(Stuff, GrainForm, f64, f64, f64)],
}
use GrainForm::{Cracks, Even, Joints, Rim, Ruts, Specks, Spots, Streaks, Waves};
use Stuff::{Earth, Grass, Mud, Paved, Road, Rock, Shore};
/// The texture, how it lies, its size in cells, its share, its force.
pub const MIXES: [Mix; 26] = [
    Mix { key: "path", group: "Дороги", label: "Тропинка", about: "Протоптанная земля, края заросли", soft: 0.7, stains: &[(Road, Even, 2.0, 0.5, 0.95), (Mud, Specks, 0.9, 0.35, 0.6), (Grass, Rim, 0.8, 0.8, 0.8)] },
    Mix { key: "ruts", group: "Дороги", label: "Колея", about: "Две полосы от телег, между ними трава", soft: 1.0, stains: &[(Earth, Spots, 2.5, 0.55, 0.7), (Mud, Ruts, 1.6, 0.6, 1.0)] },
    Mix { key: "cobbles", group: "Дороги", label: "Мостовая", about: "Камень, в швах земля", soft: 0.25, stains: &[(Paved, Even, 2.0, 0.5, 1.0), (Earth, Joints, 1.3, 0.4, 0.75)] },
    Mix { key: "old_cobbles", group: "Дороги", label: "Старая мостовая", about: "Камень, сквозь который проросла трава", soft: 0.5, stains: &[(Paved, Even, 2.0, 0.5, 1.0), (Grass, Joints, 1.4, 0.5, 0.85), (Grass, Spots, 3.5, 0.3, 0.9)] },
    Mix { key: "gravel", group: "Дороги", label: "Щебёнка", about: "Земля, засыпанная мелким камнем", soft: 0.45, stains: &[(Road, Even, 2.0, 0.5, 0.85), (Rock, Specks, 0.55, 0.75, 0.95)] },
    Mix { key: "kerb", group: "Дороги", label: "Дорога с обочиной", about: "Ровное полотно и каменистый край", soft: 0.6, stains: &[(Road, Even, 2.0, 0.5, 1.0), (Rock, Rim, 0.7, 0.9, 1.0)] },
    Mix { key: "meadow", group: "Трава", label: "Луг", about: "Трава с редкими пятнами земли", soft: 0.8, stains: &[(Grass, Even, 2.0, 0.5, 1.0), (Earth, Spots, 5.0, 0.22, 0.65)] },
    Mix { key: "bald", group: "Трава", label: "Проплешины", about: "Пятна голой земли поверх того, что есть", soft: 0.7, stains: &[(Earth, Spots, 3.0, 0.45, 1.0)] },
    Mix { key: "dry", group: "Трава", label: "Сухостой", about: "Земля, по которой легли длинные стебли", soft: 0.8, stains: &[(Earth, Even, 2.0, 0.5, 0.8), (Grass, Streaks, 1.0, 0.5, 1.0)] },
    Mix { key: "tufts", group: "Трава", label: "Кочки", about: "Отдельные клочки травы", soft: 0.6, stains: &[(Grass, Specks, 1.3, 0.75, 1.0)] },
    Mix { key: "worn", group: "Трава", label: "Вытоптано", about: "Как у прилавков и ворот: середина голая", soft: 1.0, stains: &[(Earth, Even, 2.0, 0.5, 0.9), (Mud, Spots, 1.8, 0.4, 0.6), (Grass, Rim, 0.7, 1.0, 0.9)] },
    Mix { key: "litter", group: "Лес", label: "Лесная подстилка", about: "Тёмная земля, мох и труха", soft: 0.7, stains: &[(Mud, Even, 2.0, 0.5, 0.95), (Grass, Spots, 2.6, 0.35, 0.8), (Earth, Specks, 0.7, 0.45, 0.75)] },
    Mix { key: "moss", group: "Лес", label: "Мох на камне", about: "Скала под рваным зелёным ковром", soft: 0.5, stains: &[(Rock, Even, 2.0, 0.5, 1.0), (Grass, Spots, 1.8, 0.45, 0.95)] },
    Mix { key: "roots", group: "Лес", label: "Корни", about: "Извилистые тёмные жилы", soft: 0.7, stains: &[(Mud, Cracks, 2.6, 0.55, 0.9)] },
    Mix { key: "cliff", group: "Камень", label: "Треснувшая скала", about: "Камень с глубокими трещинами", soft: 0.4, stains: &[(Rock, Even, 2.0, 0.5, 1.0), (Mud, Cracks, 2.6, 0.35, 0.9)] },
    Mix { key: "scree", group: "Камень", label: "Осыпь", about: "Крупные и мелкие обломки", soft: 0.7, stains: &[(Earth, Even, 2.0, 0.5, 0.75), (Rock, Spots, 1.7, 0.45, 1.0), (Rock, Specks, 0.6, 0.5, 0.9)] },
    Mix { key: "slabs", group: "Камень", label: "Плиты", about: "Большие плиты с тёмными швами", soft: 0.2, stains: &[(Paved, Even, 2.0, 0.5, 1.0), (Mud, Joints, 2.6, 0.22, 0.85)] },
    Mix { key: "broken_slabs", group: "Камень", label: "Разбитые плиты", about: "Плиты в трещинах, местами земля", soft: 0.35, stains: &[(Paved, Even, 2.0, 0.5, 1.0), (Mud, Joints, 2.6, 0.22, 0.8), (Mud, Cracks, 1.9, 0.2, 0.8), (Earth, Spots, 3.2, 0.25, 0.95)] },
    Mix { key: "drought", group: "Земля", label: "Растрескалась", about: "Высохшая земля в сетке трещин", soft: 0.6, stains: &[(Earth, Even, 2.0, 0.5, 1.0), (Mud, Cracks, 1.5, 0.4, 0.95)] },
    Mix { key: "mire", group: "Земля", label: "Грязь", about: "Мокрая земля с лужами", soft: 0.7, stains: &[(Mud, Even, 2.0, 0.5, 1.0), (Shore, Spots, 2.2, 0.35, 0.7), (Earth, Rim, 0.8, 0.8, 0.8)] },
    Mix { key: "furrows", group: "Земля", label: "Пашня", about: "Борозды одна за другой", soft: 0.2, stains: &[(Earth, Even, 2.0, 0.5, 1.0), (Mud, Waves, 1.1, 0.5, 1.0)] },
    Mix { key: "scorched", group: "Земля", label: "Выжжено", about: "Тёмное пятно с рваным краем", soft: 0.9, stains: &[(Mud, Even, 2.0, 0.5, 1.0), (Rock, Spots, 1.6, 0.35, 0.7), (Mud, Streaks, 0.9, 0.45, 0.8)] },
    Mix { key: "beach", group: "Берег", label: "Берег", about: "Песок с галькой, край мокрый", soft: 0.7, stains: &[(Shore, Even, 2.0, 0.5, 1.0), (Rock, Specks, 0.6, 0.3, 0.8), (Mud, Rim, 0.9, 0.8, 0.8)] },
    Mix { key: "ripples", group: "Берег", label: "Рябь", about: "Песок, по которому прошла вода", soft: 0.6, stains: &[(Shore, Even, 2.0, 0.5, 1.0), (Earth, Waves, 1.3, 0.4, 0.6)] },
    Mix { key: "pebbles", group: "Берег", label: "Галька", about: "Россыпь мелких камней поверх того, что есть", soft: 0.7, stains: &[(Rock, Specks, 0.5, 0.6, 1.0)] },
    Mix { key: "silt", group: "Берег", label: "Ил", about: "Мокрые полосы вдоль воды", soft: 0.8, stains: &[(Mud, Streaks, 1.4, 0.6, 1.0), (Shore, Specks, 0.8, 0.25, 0.6)] },
];
impl Mix {
    pub fn of(key: &str) -> Option<&'static Self> {
        MIXES.iter().find(|one| one.key == key)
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
