use serde::Deserialize;
use std::sync::OnceLock;

/// Compact build-time index generated from the retail HotS catalogs.  It is
/// embedded in the executable so the team picker is available before a map
/// (and therefore the selected HeroMods) has been loaded.  Models, animations,
/// textures and gameplay data are still opened from CASC by their authored ids.
#[derive(Debug, Deserialize)]
struct HeroCatalogDocument {
    heroes: Vec<HeroDefinition>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroDefinition {
    pub id: String,
    pub key: String,
    pub name: String,
    pub role: String,
    pub unit_type: String,
    pub model_path: String,
    pub animation_path: Option<String>,
    pub radius: f32,
    #[serde(default)]
    pub abilities: Vec<HeroAbilityDefinition>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroAbilityDefinition {
    pub key: String,
    pub button: String,
    pub ability: Option<String>,
    pub name: String,
    pub description: String,
    pub icon_source: Option<String>,
    pub icon: Option<String>,
    pub kind: String,
}

static CATALOG: OnceLock<HeroCatalogDocument> = OnceLock::new();

fn catalog() -> &'static HeroCatalogDocument {
    CATALOG.get_or_init(|| {
        let source = include_str!(
            "../../../site/lab/game-assets/tactical-map/replay-engine/heroes-97605/plan-hero-catalog.json"
        );
        serde_json::from_str(source.trim_start_matches('\u{feff}'))
            .expect("embedded HotS hero catalog must be valid")
    })
}

/// Index zero is the explicit empty team slot.  Every actual hero follows in
/// the same deterministic order in UI, scene loading and command routing.
pub fn len() -> usize {
    catalog().heroes.len() + 1
}

pub fn hero(index: usize) -> Option<&'static HeroDefinition> {
    index
        .checked_sub(1)
        .and_then(|index| catalog().heroes.get(index))
}

pub fn heroes() -> impl ExactSizeIterator<Item = &'static HeroDefinition> {
    catalog().heroes.iter()
}

pub fn ability_by_button(
    hero_index: usize,
    button_id: &str,
) -> Option<&'static HeroAbilityDefinition> {
    hero(hero_index)?.abilities.iter().find(|ability| {
        ability.button.eq_ignore_ascii_case(button_id)
            || ability
                .ability
                .as_deref()
                .is_some_and(|ability_id| ability_id.eq_ignore_ascii_case(button_id))
    })
}

pub fn index_by_id(id: &str) -> usize {
    catalog()
        .heroes
        .iter()
        .position(|hero| hero.id.eq_ignore_ascii_case(id))
        .map_or(0, |index| index + 1)
}

/// 0 (no hero) when the embedded catalog is older than the replay's hero.
pub fn index_by_unit_type(unit_type: &str) -> usize {
    catalog()
        .heroes
        .iter()
        .position(|hero| hero.unit_type.eq_ignore_ascii_case(unit_type))
        .map_or(0, |index| index + 1)
}

/// HeroMods normally use the lowercase CHero id.  The Firelord and Cho'Gall
/// are the two retail package names that do not follow that rule.
pub fn mod_stem(index: usize) -> Option<&'static str> {
    let hero = hero(index)?;
    Some(match hero.id.as_str() {
        "Ragnaros" => "thefirelords",
        "Cho" | "Gall" => "chogall",
        _ => hero.key.as_str(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_contains_the_complete_retail_roster() {
        assert_eq!(heroes().len(), 90);
        for id in ["Hanzo", "Jaina", "Rexxar", "Abathur", "LostVikings"] {
            let index = index_by_id(id);
            assert_ne!(index, 0, "missing {id}");
            let hero = hero(index).unwrap();
            assert!(hero.unit_type.starts_with("Hero"));
            assert!(hero.model_path.to_ascii_lowercase().ends_with(".m3"));
        }
    }

    #[test]
    fn hero_mod_package_exceptions_are_exact() {
        assert_eq!(mod_stem(index_by_id("Ragnaros")), Some("thefirelords"));
        assert_eq!(mod_stem(index_by_id("Gall")), Some("chogall"));
        assert_eq!(mod_stem(index_by_id("Hanzo")), Some("hanzo"));
    }
}
