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
