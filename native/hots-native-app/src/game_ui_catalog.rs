use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Debug, Deserialize)]
struct UiCatalogDocument {
    #[serde(default)]
    talents: HashMap<String, UiTalentDefinition>,
    #[serde(default)]
    buttons: HashMap<String, UiButtonDefinition>,
    #[serde(default)]
    abilities: HashMap<String, UiAbilityDefinition>,
}

#[derive(Debug, Deserialize)]
struct UiAbilityDefinition {
    face: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiButtonDefinition {
    pub name: String,
    pub description: String,
    pub icon_source: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiTalentDefinition {
    pub face: String,
    pub name: String,
    pub description: String,
    pub icon_source: Option<String>,
    pub icon: Option<String>,
}

static CATALOG: OnceLock<UiCatalogDocument> = OnceLock::new();

fn catalog() -> &'static UiCatalogDocument {
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../site/lab/game-assets/tactical-map/replay-engine/talents-97039/manifest.json"
        ))
        .expect("embedded HotS button/talent UI catalog must be valid")
    })
}

pub fn button(id: &str) -> Option<&'static UiButtonDefinition> {
    catalog().buttons.get(id).or_else(|| {
        catalog()
            .buttons
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(id))
            .map(|(_, value)| value)
    })
}

/// The name of an ability: of the button that is called as it is, else of the face its data give.
pub fn icon_by_label(label:&str)->Option<&'static str>{
    static ICONS:OnceLock<HashMap<&'static str,&'static str>>=OnceLock::new();
    ICONS.get_or_init(||{
        let mut result=HashMap::new();
        let mut buttons=catalog().buttons.iter().collect::<Vec<_>>();
        buttons.sort_by_key(|(id,_)|id.len());
        for (_,b) in buttons {
            if let Some(icon)=b.icon_source.as_deref(){ result.entry(b.name.as_str()).or_insert(icon); }
        }
        for t in catalog().talents.values(){
            if let Some(icon)=t.icon_source.as_deref(){ result.entry(t.name.as_str()).or_insert(icon); }
        }
        result
    }).get(label).copied()
}

pub fn ability_name(id: &str) -> Option<&'static str> {
    let face = || {
        let abilities = &catalog().abilities;
        let known = abilities.get(id).or_else(|| abilities.iter().find(|(key, _)| key.eq_ignore_ascii_case(id)).map(|(_, value)| value));
        button(known?.face.as_deref()?)
    };
    button(id).or_else(face).map(|one| one.name.as_str())
}

/// The button of the game an effect belongs to, by the game's own data (tools/effects/effect_names.py): its name and its icon.
/// `hero`: whose effect it was, where the same one is several heroes'.
pub fn of_effect(effect: &str, hero: &str) -> Option<(&'static str, Option<&'static str>)> {
    static EFFECTS: OnceLock<HashMap<&'static str, Vec<(&'static str, &'static str)>>> = OnceLock::new();
    let all = EFFECTS.get_or_init(|| {
        let mut all: HashMap<_, Vec<_>> = HashMap::new();
        for line in include_str!("effects.tsv").lines() {
            let mut parts = line.split('\t');
            if let (Some(effect), Some(hero), Some(button)) = (parts.next(), parts.next(), parts.next()) {
                all.entry(effect).or_default().push((hero, button));
            }
        }
        all
    });
    let of = all.get(effect)?;
    let id = of.iter().find(|one| one.0 == hero).or(of.first())?.1;
    if id == "*" {
        return Some(("Автоатака", Some("Assets/Textures/storm_ui_icon_talent_autoattack_base.dds")));
    }
    let (name, icon) = button(id).map(|one| (one.name.as_str(), one.icon_source.as_deref())).filter(|one| !one.0.is_empty())
        .or_else(|| talent(id).map(|one| (one.name.as_str(), one.icon_source.as_deref())))?;
    Some((name.split(" - ").next().unwrap_or(name).trim(), icon))
}

/// An effect upon a unit, or a condition of a damage effect: the button it belongs to, and whether it changes the damage its bearer deals.
#[derive(Clone, Copy, Default)]
pub struct Upon {
    pub name: Option<&'static str>,
    pub icon: Option<&'static str>,
    pub deals: bool,
}
/// By the game's own data (tools/effects/effect_names.py, UPON). `heroes`: whose it may be, the likeliest first, where the same one is several heroes'.
pub fn of_upon(id: &str, heroes: &[&str]) -> Upon {
    static UPON: OnceLock<HashMap<&'static str, Vec<(&'static str, &'static str, bool)>>> = OnceLock::new();
    let all = UPON.get_or_init(|| {
        let mut all: HashMap<_, Vec<_>> = HashMap::new();
        for line in include_str!("upon.tsv").lines() {
            let mut parts = line.split('\t');
            if let (Some(name), Some(hero), Some(button), Some(deals)) = (parts.next(), parts.next(), parts.next(), parts.next()) {
                all.entry(name).or_default().push((hero, button, deals == "1"));
            }
        }
        all
    });
    let Some(of) = all.get(id) else { return Upon::default() };
    let one = heroes.iter().chain(&[""]).find_map(|hero| of.iter().find(|one| one.0 == *hero)).unwrap_or(&of[0]);
    let found = button(one.1).map(|one| (one.name.as_str(), one.icon_source.as_deref())).filter(|one| !one.0.is_empty())
        .or_else(|| talent(one.1).map(|one| (one.name.as_str(), one.icon_source.as_deref())));
    Upon { name: found.map(|one| one.0.split(" - ").next().unwrap_or(one.0).trim()), icon: found.and_then(|one| one.1), deals: one.2 }
}

pub fn talent(id: &str) -> Option<&'static UiTalentDefinition> {
    catalog().talents.get(id).or_else(|| {
        catalog()
            .talents
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(id))
            .map(|(_, value)| value)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ability_is_called_as_in_the_game() {
        assert_eq!(super::ability_name("NovaTripleTap"), Some("Тройной выстрел")); // its face in the data is "Cancel"
        assert_eq!(super::ability_name("TinkerRoboGoblin"), Some("Робогоблин")); // no button of this name, only the face
        assert_eq!(super::ability_name("NoSuchAbility"), None);
    }

    #[test]
    fn contains_hanzo_and_jaina_retail_ui_records() {
        let scatter = button("HanzoScatterArrow").unwrap();
        assert!(!scatter.name.is_empty());
        assert!(scatter
            .icon
            .as_deref()
            .is_some_and(|path| path.ends_with(".webp")));
        let elemental = talent("JainaHeroicSummonWaterElemental").unwrap();
        assert_eq!(elemental.face, "JainaSummonWaterElemental");
        assert!(!elemental.description.is_empty());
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
