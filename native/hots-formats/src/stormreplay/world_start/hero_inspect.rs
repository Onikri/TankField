//! Hero/player/catalog audit for Base98785 `StartupWorld`.
//!
//! This module only reads the already-built world and its merged catalog
//! layers. It mirrors the catalog reads of `libCore_gf_DataLoadHeroDataIntoIndex`,
//! `libCore_gf_DataLoadSkinDataIntoIndex`, `libCore_gf_DataMountsLoadMountDataIntoIndex`
//! and the unit type reads used by the native world, so a missing XML layer,
//! link-order entry or default is reported with the exact `family/id/path`.

use super::{ScriptCatalog, StartupWorld};
use hots_replay_core::catalog_value::parse_fixed;
use serde_json::{json, Map, Value};

const HERO_ABIL_FLAGS: [&str; 9] = [
    "ShowInHeroSelect",
    "ShowInQuickCastSetting",
    "UsesCharges",
    "AffectedByCooldownReduction",
    "AffectedByOverdrive",
    "Heroic",
    "Trait",
    "MountReplacement",
    "HideHotkey",
];

fn substitute(catalog: &ScriptCatalog, family: &str, id: &str, value: &str) -> String {
    catalog.substitute_tokens(family, id, value)
}

/// Read a catalog field the way `ReplayNativeWorld::catalog_field_value` does.
fn read_field(world: &StartupWorld, family: &str, id: &str, path: &str) -> Result<String, String> {
    let catalog = &world.script_catalog;
    match catalog.get(family, id, path) {
        Ok(value) => Ok(substitute(catalog, family, id, value)),
        Err(error) => {
            if family.eq_ignore_ascii_case("unit") {
                if let Some(flag) = path
                    .strip_prefix("FlagArray[")
                    .and_then(|rest| rest.strip_suffix(']'))
                {
                    if let Ok(value) = world.unit_flag(id, flag) {
                        return Ok(if value { "1" } else { "0" }.to_owned());
                    }
                }
            }
            if let Some(value) = catalog.catalog_default(family, id, path) {
                return Ok(value.to_owned());
            }
            Err(error)
        }
    }
}

fn field_or_issue(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    family: &str,
    id: &str,
    path: &str,
) -> Option<String> {
    match read_field(world, family, id, path) {
        Ok(value) => Some(value),
        Err(error) => {
            issues.push(format!("{family}/{id}/{path}: {error}"));
            None
        }
    }
}

fn optional_field(world: &StartupWorld, family: &str, id: &str, path: &str) -> Value {
    match read_field(world, family, id, path) {
        Ok(value) => json!(value),
        Err(_) => Value::Null,
    }
}

fn int_field(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    family: &str,
    id: &str,
    path: &str,
) -> Option<(String, i32)> {
    let raw = field_or_issue(world, issues, family, id, path)?;
    match world.script_catalog.field_int(family, id, path, &raw) {
        Some(value) => Some((raw, value)),
        None => {
            issues.push(format!(
                "{family}/{id}/{path}: value {raw:?} is not an integer or enum member"
            ));
            None
        }
    }
}

fn fixed_field(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    family: &str,
    id: &str,
    path: &str,
) -> Option<i32> {
    let raw = field_or_issue(world, issues, family, id, path)?;
    match parse_fixed(&raw) {
        Some(value) => Some(value),
        None => {
            issues.push(format!("{family}/{id}/{path}: value {raw:?} is not fixed"));
            None
        }
    }
}

fn bool_flag(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    family: &str,
    id: &str,
    path: &str,
) -> Option<bool> {
    let raw = field_or_issue(world, issues, family, id, path)?;
    match raw.as_str() {
        "0" | "false" | "" => Some(false),
        "1" | "true" => Some(true),
        _ => {
            issues.push(format!("{family}/{id}/{path}: value {raw:?} is not a flag"));
            None
        }
    }
}

fn array_values(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    family: &str,
    id: &str,
    field: &str,
) -> Vec<String> {
    let catalog = &world.script_catalog;
    let count = match catalog.array_count(family, id, field) {
        Ok(count) => count,
        Err(error) => {
            issues.push(format!("{family}/{id}/{field} count: {error}"));
            return Vec::new();
        }
    };
    let mut out = Vec::with_capacity(count as usize);
    for index in 0..count {
        let path = format!("{field}[{index}]");
        match read_field(world, family, id, &path) {
            Ok(value) => out.push(value),
            Err(error) => {
                issues.push(format!("{family}/{id}/{path}: {error}"));
                out.push(String::new());
            }
        }
    }
    out
}

fn array_count(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    family: &str,
    id: &str,
    field: &str,
) -> u32 {
    match world.script_catalog.array_count(family, id, field) {
        Ok(count) => count,
        Err(error) => {
            issues.push(format!("{family}/{id}/{field} count: {error}"));
            0
        }
    }
}

const CATALOG_ABIL: u8 = 0;
const CATALOG_BEHAVIOR: u8 = 13;
const CATALOG_HERO: u8 = 40;
const CATALOG_MOUNT: u8 = 49;
const CATALOG_SKIN: u8 = 64;
const CATALOG_UNIT: u8 = 83;

fn link_in_order(world: &StartupWorld, catalog_index: u8, link: &str) -> Result<Option<usize>, String> {
    let Some(order) = world.script_catalog.link_order.as_ref() else {
        return Err("catalog link order of the installed mods is not loaded".into());
    };
    let links = order.known_prefix(catalog_index);
    Ok(links.iter().position(|id| id.as_ref() == link))
}

fn link_order_summary(world: &StartupWorld) -> Value {
    let Some(order) = world.script_catalog.link_order.as_ref() else {
        return Value::Null;
    };
    let rows: Vec<Value> = order
        .dump()
        .into_iter()
        .filter(|(name, _, _)| {
            matches!(*name, "Abil" | "Behavior" | "Config" | "Hero" | "Mount" | "Skin" | "Unit" | "Ability")
        })
        .map(|(name, links, uncertain)| {
            json!({
                "catalog": name,
                "links": links.len(),
                "uncertain": uncertain,
            })
        })
        .collect();
    json!(rows)
}

fn ability_cost_fields(world: &StartupWorld, issues: &mut Vec<String>, id: &str) -> Value {
    let catalog = &world.script_catalog;
    let Some(class) = catalog.record_class("ability", id).ok() else {
        return Value::Null;
    };
    let mut out = Map::new();
    out.insert("class".into(), json!(class));
    let costs: &[&str] = match class {
        "CAbilBehavior" => &["Cost", "OffCost"],
        "CAbilEffectTarget" | "CAbilEffectInstant" | "CAbilAugment" | "CAbilMorph" => &["Cost"],
        "CAbilStop" | "CAbilMove" | "CAbilAttack" | "CAbilQueue" => &[],
        _ => {
            issues.push(format!("ability/{id}: class {class} is not supported by ability_costs::Costs::layout"));
            out.insert("cost_supported".into(), json!(false));
            return Value::Object(out);
        }
    };
    let mut rows = Vec::new();
    for cost in costs {
        let mut row = Map::new();
        row.insert("field".into(), json!(cost));
        let read = |path: &str, issues: &mut Vec<String>| -> Option<String> {
            let full = format!("{cost}.{path}");
            match read_field(world, "ability", id, &full) {
                Ok(value) => Some(value),
                Err(error) => {
                    issues.push(format!("ability/{id}/{full}: {error}"));
                    None
                }
            }
        };
        let time_use = read("Cooldown.TimeUse", issues);
        let time_start = read("Cooldown.TimeStart", issues);
        let cooldown_link = read("Cooldown.Link", issues);
        let charge_use = read("Charge.TimeUse", issues);
        let charge_count = read("Charge.CountUse", issues);
        let has_charge = charge_use
            .as_deref()
            .and_then(hots_replay_core::catalog_value::game_time)
            .is_some_and(|v| v != 0)
            || charge_count.as_deref().and_then(|v| v.parse::<i32>().ok()).is_some_and(|v| v != 0);
        if has_charge {
            for key in ["Charge.Link", "Charge.Location", "Charge.CountMax", "Charge.CountStart", "Charge.CountUse", "Charge.TimeStart", "Charge.TimeUse"] {
                let _ = read(key, issues);
            }
        }
        row.insert("cooldown_time_use".into(), json!(time_use));
        row.insert("cooldown_time_start".into(), json!(time_start));
        row.insert("cooldown_link".into(), json!(cooldown_link));
        row.insert("has_charge".into(), json!(has_charge));
        rows.push(Value::Object(row));
    }
    out.insert("cost_supported".into(), json!(true));
    out.insert("costs".into(), json!(rows));
    Value::Object(out)
}

fn ability_info(world: &StartupWorld, issues: &mut Vec<String>, id: &str) -> Value {
    let catalog = &world.script_catalog;
    let exists = catalog.contains("ability", id).unwrap_or(false);
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("exists".into(), json!(exists));
    out.insert("link_index".into(), json!(link_in_order(world, CATALOG_ABIL, id).ok().flatten()));
    if id.is_empty() {
        out.insert("empty".into(), json!(true));
        return Value::Object(out);
    }
    if !exists {
        // `0x5f2290` / `ability_costs::Costs::layout` skip an AbilArray link
        // without an ability record (for example a button-only id such as
        // LucioAmpItUpUpToEleven); record it without failing the hero.
        out.insert("skipped_missing_record".into(), json!(true));
        return Value::Object(out);
    }
    let class = catalog.record_class("ability", id).unwrap_or("?");
    out.insert("class".into(), json!(class));
    out.insert("cost".into(), ability_cost_fields(world, issues, id));
    out.insert("name".into(), optional_field(world, "ability", id, "Name"));
    if let Some(value) = catalog.get("ability", id, "Cost[0].Cooldown.Link").ok() {
        let link = substitute(catalog, "ability", id, value);
        out.insert("cooldown_link".into(), json!(link));
    }
    Value::Object(out)
}

fn behavior_info(world: &StartupWorld, issues: &mut Vec<String>, id: &str) -> Value {
    let catalog = &world.script_catalog;
    let exists = catalog.contains("behavior", id).unwrap_or(false);
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("exists".into(), json!(exists));
    out.insert("link_index".into(), json!(link_in_order(world, CATALOG_BEHAVIOR, id).ok().flatten()));
    if !exists {
        out.insert("skipped_missing_record".into(), json!(true));
        return Value::Object(out);
    }
    let class = catalog.record_class("behavior", id).unwrap_or("?");
    out.insert("class".into(), json!(class));
    out.insert("category_bits".into(), match catalog.behavior_category_bits(id) {
        Ok(bits) => json!(bits),
        Err(error) => {
            issues.push(format!("behavior/{id}/BehaviorCategories: {error}"));
            Value::Null
        }
    });
    let stack_class = match class {
        "CBehaviorBuff" => "crc_buff_0xc1db10",
        "CBehaviorUnitTracker" => "tracker",
        "CBehaviorTokenCounter" => "token_counter",
        "CBehaviorVeterancy" => "veterancy",
        "CBehaviorAbility" => "ability_provider",
        _ => "non_buff_tech",
    };
    out.insert("world_storage".into(), json!(stack_class));
    Value::Object(out)
}

fn skin_probe(world: &StartupWorld, issues: &mut Vec<String>, id: &str, role: &str) -> Value {
    let catalog = &world.script_catalog;
    let exists = catalog.contains("skin", id).unwrap_or(false);
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("role".into(), json!(role));
    out.insert("exists".into(), json!(exists));
    out.insert("link_index".into(), json!(link_in_order(world, CATALOG_SKIN, id).ok().flatten()));
    if !exists {
        if id != "Default" {
            issues.push(format!("skin/{id}: missing catalog record (from hero {role})"));
        }
        return Value::Object(out);
    }
    out.insert("class".into(), json!(catalog.record_class("skin", id).unwrap_or("?")));
    let variations = array_values(world, issues, "skin", id, "VariationArray");
    out.insert("variation_count".into(), json!(variations.len()));
    let rewards = array_count(world, issues, "skin", id, "RequiredRewardArray");
    out.insert("required_reward_count".into(), json!(rewards));
    let messages = array_count(world, issues, "skin", id, "CreationActorMessageArray");
    out.insert("actor_message_count".into(), json!(messages));
    let mount_cats = array_values(world, issues, "skin", id, "AdditionalMountCategoryArray");
    out.insert("mount_categories".into(), json!(mount_cats));
    let _ = messages;
    for index in 0..messages {
        let context = format!("CreationActorMessageArray[{index}].Context");
        let send = format!("CreationActorMessageArray[{index}].Send");
        let _ = int_field(world, issues, "skin", id, &context);
        let _ = field_or_issue(world, issues, "skin", id, &send);
    }
    Value::Object(out)
}

fn mount_probe(world: &StartupWorld, issues: &mut Vec<String>, id: &str, role: &str) -> Value {
    let catalog = &world.script_catalog;
    let exists = catalog.contains("mount", id).unwrap_or(false);
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("role".into(), json!(role));
    out.insert("exists".into(), json!(exists));
    out.insert("link_index".into(), json!(link_in_order(world, CATALOG_MOUNT, id).ok().flatten()));
    if !exists {
        if !id.is_empty() {
            issues.push(format!("mount/{id}: missing catalog record (from {role})"));
        }
        return Value::Object(out);
    }
    out.insert("class".into(), json!(catalog.record_class("mount", id).unwrap_or("?")));
    let mut fields = Map::new();
    for (key, path) in [
        ("model", "Model"),
        ("actor", "Actor"),
        ("category", "MountCategory"),
        ("attached", "Attached"),
        ("flags_freepay", "Flags[FreePlay]"),
        ("flags_ismorphmount", "Flags[IsMorphMount]"),
    ] {
        fields.insert(key.into(), optional_field(world, "mount", id, path));
    }
    out.insert("fields".into(), Value::Object(fields));
    let rewards = array_count(world, issues, "mount", id, "RequiredRewardArray");
    out.insert("required_reward_count".into(), json!(rewards));
    let messages = array_count(world, issues, "mount", id, "CreationActorMessageArray");
    out.insert("actor_message_count".into(), json!(messages));
    for index in 0..messages {
        let context = format!("CreationActorMessageArray[{index}].Context");
        let send = format!("CreationActorMessageArray[{index}].Send");
        let _ = int_field(world, issues, "mount", id, &context);
        let _ = field_or_issue(world, issues, "mount", id, &send);
    }
    for key in ["Mounted", "Dismounted", "Looping", "Moving", "Stationary", "StartMoving", "StopMoving", "Turbo"] {
        let _ = field_or_issue(world, issues, "mount", id, &format!("VOArray[{key}]"));
    }
    Value::Object(out)
}

fn unit_info(
    world: &StartupWorld,
    issues: &mut Vec<String>,
    unit_type: &str,
) -> Value {
    let catalog = &world.script_catalog;
    let exists = world.unit_type_exists(unit_type);
    let script_exists = catalog.contains("unit", unit_type).unwrap_or(false);
    let mut out = Map::new();
    out.insert("type".into(), json!(unit_type));
    out.insert("exists".into(), json!(exists));
    out.insert("script_exists".into(), json!(script_exists));
    if !exists || !script_exists {
        issues.push(format!("unit/{unit_type}: missing catalog record (unit_catalog={exists}, script_catalog={script_exists})"));
        return Value::Object(out);
    }
    out.insert("class".into(), json!(catalog.record_class("unit", unit_type).unwrap_or("?")));
    out.insert("link_index".into(), json!(link_in_order(world, CATALOG_UNIT, unit_type).ok().flatten()));

    let vitals = match world.unit_vitals(unit_type) {
        Ok(vitals) => json!(vitals),
        Err(error) => {
            issues.push(format!("unit/{unit_type} vitals: {error}"));
            Value::Null
        }
    };
    out.insert("vitals".into(), vitals);

    let mut fields = Map::new();
    for (key, path) in [
        ("radius", "Radius"),
        ("inner_radius", "InnerRadius"),
        ("dead_radius", "DeadRadius"),
        ("footprint", "Footprint"),
        ("placement_footprint", "PlacementFootprint"),
        ("dead_footprint", "DeadFootprint"),
        ("mover", "Mover"),
        ("facing", "Facing"),
        ("fog_visibility", "FogVisibility"),
        ("speed", "Speed"),
        ("life_regen_rate", "LifeRegenRate"),
        ("energy_regen_rate", "EnergyRegenRate"),
        ("shield_regen_rate", "ShieldRegenRate"),
        ("ai_think_tree", "AIThinkTree"),
        ("initializer", "InitializerFunction"),
        ("destruction", "DestructionFunction"),
        ("default_acquire_level", "DefaultAcquireLevel"),
        ("effect_history_damage", "EffectHistoryLimit[Damage]"),
        ("effect_history_healing", "EffectHistoryLimit[Healing]"),
    ] {
        // Optional fields are recorded only when the catalog can answer; the
        // mandatory ones are checked below with their exact error text.
        fields.insert(key.into(), optional_field(world, "unit", unit_type, path));
    }
    let attributes = ["Hero", "Heroic", "Creep", "Worker", "NotReflectable"];
    let mut attrs = Map::new();
    for attr in attributes {
        match world.unit_attribute(unit_type, attr) {
            Ok(value) => {
                attrs.insert(attr.into(), json!(value));
            }
            Err(error) => {
                issues.push(format!("unit/{unit_type}/Attributes[{attr}]: {error}"));
            }
        }
    }
    fields.insert("attributes".into(), Value::Object(attrs));
    let flags = [
        "Turnable", "Movable", "Missile", "CreateAITreeOnSpawn", "SelectableWhileDead",
        "Unclickable", "UseLineOfSight", "Heroic",
    ];
    let mut f = Map::new();
    for flag in flags {
        match world.unit_flag(unit_type, flag) {
            Ok(value) => {
                f.insert(flag.into(), json!(value));
            }
            Err(error) => {
                issues.push(format!("unit/{unit_type}/FlagArray[{flag}]: {error}"));
            }
        }
    }
    fields.insert("flags".into(), Value::Object(f));
    out.insert("fields".into(), Value::Object(fields));

    // Mandatory unit fields used by Unit::new/allocate_created_unit/map placement.
    for path in [
        "LifeStart", "LifeMax", "ShieldsStart", "ShieldsMax", "EnergyStart", "EnergyMax",
        "Radius", "InnerRadius", "DeadRadius", "Footprint", "Mover", "Facing",
        "FogVisibility", "AIThinkTree",
    ] {
        let _ = field_or_issue(world, issues, "unit", unit_type, path);
    }
    if world.unit_type_exists(unit_type) {
        if let Err(error) = world.unit_grid_shape(unit_type) {
            issues.push(format!("unit/{unit_type} grid shape: {error}"));
        }
        if let Err(error) = world.fixed_facing(unit_type) {
            issues.push(format!("unit/{unit_type} fixed_facing: {error}"));
        }
        if let Err(error) = world.fidget_config(unit_type) {
            issues.push(format!("unit/{unit_type} fidget: {error}"));
        }
        match world.unit_fog_visibility(unit_type) {
            Ok(_) => {}
            Err(error) => issues.push(format!("unit/{unit_type} FogVisibility: {error}")),
        }
    }

    // Ability slot/cost registration layout (`ability_costs::Costs::layout`):
    // requires every ability class to be supported, its link in the known mod
    // link order and a supported morph/charge configuration.
    let (cost_layout_ok, cost_layout_slots) =
        super::ability_costs::Costs::layout_summary(world, unit_type);
    out.insert("cost_layout_ok".into(), json!(cost_layout_ok));
    out.insert("cost_layout_slots".into(), json!(cost_layout_slots));
    if !cost_layout_ok {
        issues.push(format!(
            "unit/{unit_type}: ability_costs::Costs::layout returned None (unsupported ability class/morph/charge or link outside known Abil order)"
        ));
    }

    // AbilArray and BehaviorArray with slot indices, as the engine reads them.
    let layers = match catalog.record_layers("unit", unit_type) {
        Ok((_, layers)) => layers,
        Err(error) => {
            issues.push(format!("unit/{unit_type} layers: {error}"));
            return Value::Object(out);
        }
    };
    let mut abilities = Vec::new();
    match ScriptCatalog::array_slots(&layers, "AbilArray") {
        Ok(slots) => {
            for (slot, node) in slots {
                let link = node.attribute("Link").unwrap_or("");
                let mut row = Map::new();
                row.insert("slot".into(), json!(slot));
                row.insert("link".into(), json!(link));
                if link.is_empty() {
                    row.insert("exists".into(), json!(false));
                    row.insert("skipped_missing_record".into(), json!(true));
                } else {
                    let info = ability_info(world, issues, link);
                    row.insert("exists".into(), info.get("exists").cloned().unwrap_or(Value::Null));
                    row.insert("class".into(), info.get("class").cloned().unwrap_or(Value::Null));
                    row.insert("name".into(), info.get("name").cloned().unwrap_or(Value::Null));
                    row.insert("link_index".into(), info.get("link_index").cloned().unwrap_or(Value::Null));
                    row.insert("cost".into(), info.get("cost").cloned().unwrap_or(Value::Null));
                    if info.get("skipped_missing_record").is_some() {
                        row.insert("skipped_missing_record".into(), json!(true));
                    }
                }
                abilities.push(Value::Object(row));
            }
        }
        Err(error) => issues.push(format!("unit/{unit_type}/AbilArray: {error}")),
    }
    out.insert("abilities".into(), json!(abilities));

    let mut behaviors = Vec::new();
    match ScriptCatalog::array_slots(&layers, "BehaviorArray") {
        Ok(slots) => {
            for (slot, node) in slots {
                let link = node.attribute("Link").unwrap_or("");
                let mut row = Map::new();
                row.insert("slot".into(), json!(slot));
                row.insert("link".into(), json!(link));
                if link.is_empty() {
                    row.insert("exists".into(), json!(false));
                    row.insert("skipped_missing_record".into(), json!(true));
                } else {
                    let info = behavior_info(world, issues, link);
                    row.insert("exists".into(), info.get("exists").cloned().unwrap_or(Value::Null));
                    row.insert("class".into(), info.get("class").cloned().unwrap_or(Value::Null));
                    row.insert("world_storage".into(), info.get("world_storage").cloned().unwrap_or(Value::Null));
                    row.insert("link_index".into(), info.get("link_index").cloned().unwrap_or(Value::Null));
                    if info.get("skipped_missing_record").is_some() {
                        row.insert("skipped_missing_record".into(), json!(true));
                    }
                }
                behaviors.push(Value::Object(row));
            }
        }
        Err(error) => issues.push(format!("unit/{unit_type}/BehaviorArray: {error}")),
    }
    out.insert("behaviors".into(), json!(behaviors));

    let mut weapons = Vec::new();
    let mut missing_weapons = Vec::new();
    match ScriptCatalog::array_slots(&layers, "WeaponArray") {
        Ok(slots) => {
            for (slot, node) in slots {
                let link = node.attribute("Link").unwrap_or("");
                let exists = catalog.contains("weapon", link) == Some(true);
                if !exists && !link.is_empty() {
                    missing_weapons.push(link.to_owned());
                }
                weapons.push(json!({
                    "slot": slot,
                    "link": link,
                    "exists": exists,
                    "class": catalog.record_class("weapon", link).ok(),
                    "skipped_missing_record": !exists,
                }));
            }
        }
        Err(error) => issues.push(format!("unit/{unit_type}/WeaponArray: {error}")),
    }
    out.insert("weapons".into(), json!(weapons));
    out.insert("weapons_missing_records".into(), json!(missing_weapons));

    // Skin actors: the unit's actor record is named after the unit type and
    // carries the model / attach data; a missing CActorUnit or CModel is a
    // real gap for model/skin resolution even though the simulation does not
    // render the scene.
    let actor_exists = catalog.contains("actor", unit_type).unwrap_or(false);
    let actor_model = read_field(world, "actor", unit_type, "Model").unwrap_or_default();
    let model_exists = !actor_model.is_empty()
        && (catalog.contains("model", &actor_model) == Some(true)
            || catalog.contains("actor", &actor_model) == Some(true));
    out.insert("actor".into(), json!({
        "id": unit_type,
        "exists": actor_exists,
        "class": catalog.record_class("actor", unit_type).ok(),
        "model": actor_model,
        "model_exists": model_exists,
        "model_class": catalog.record_class("model", &actor_model).ok(),
        "unit_name": optional_field(world, "actor", unit_type, "unitName"),
    }));
    if !actor_exists {
        issues.push(format!("actor/{unit_type}: missing CActorUnit record"));
    }
    if !model_exists {
        issues.push(format!(
            "model/{}: missing CModel record referenced by actor/{unit_type}",
            actor_model
        ));
    }
    let ai_tree = read_field(world, "unit", unit_type, "AIThinkTree").unwrap_or_default();
    let ai_tree_key = ai_tree.replace('\\', "/").to_ascii_lowercase();
    let ai_tree_file_exists = ai_tree.is_empty()
        || world.ai_trees.contains_key(&ai_tree_key)
        || world
            .ai_trees
            .contains_key(ai_tree_key.strip_prefix("base.stormdata/").unwrap_or(&ai_tree_key));
    out.insert("ai_tree_file".into(), json!({
        "path": ai_tree,
        "exists": ai_tree_file_exists,
    }));
    if !ai_tree_file_exists {
        issues.push(format!("ai tree {ai_tree:?} of unit/{unit_type} is missing from the loaded .aitree set"));
    }
    let mover = read_field(world, "unit", unit_type, "Mover").unwrap_or_default();
    if !mover.is_empty() {
        let mover_exists = catalog.contains("mover", &mover).unwrap_or(false);
        out.insert("mover".into(), json!({
            "id": mover,
            "exists": mover_exists,
            "class": catalog.record_class("mover", &mover).ok(),
        }));
        if mover_exists {
            for key in ["MotionType", "MinSpeed", "MaxSpeed", "Acceleration", "Deceleration", "MaxTurnRate"] {
                let _ = read_field(world, "mover", &mover, key);
            }
        }
    }
    Value::Object(out)
}

fn hero_info(
    world: &StartupWorld,
    hero: &str,
    loadout_skin: &str,
    loadout_mount: &str,
) -> Value {
    let catalog = &world.script_catalog;
    let mut issues = Vec::new();
    let found = catalog.contains("hero", hero).unwrap_or(false);
    let mut out = Map::new();
    out.insert("id".into(), json!(hero));
    out.insert("found".into(), json!(found));
    if !found {
        issues.push(format!("hero/{hero}: missing catalog record"));
        out.insert("issues".into(), json!(issues));
        return Value::Object(out);
    }
    out.insert("class".into(), json!(catalog.record_class("hero", hero).unwrap_or("?")));
    out.insert("link_index".into(), json!(link_in_order(world, CATALOG_HERO, hero).ok().flatten()));

    let unit_raw = field_or_issue(world, &mut issues, "hero", hero, "Unit");
    let unit_type = unit_raw
        .as_deref()
        .map(|raw| substitute(catalog, "hero", hero, raw))
        .unwrap_or_default();
    out.insert("unit_type".into(), json!(unit_type));
    out.insert("unit_raw".into(), json!(unit_raw));
    out.insert("model_raw".into(), json!(optional_field(world, "hero", hero, "Model")));

    let mut fields = Map::new();
    for (key, path) in [
        ("attribute_id", "AttributeId"),
        ("description", "Description"),
        ("portrait", "Portrait"),
        ("leaderboard_image", "LeaderboardImage"),
        ("loading_screen_image", "LoadingScreenImage"),
        ("party_frame_image", "PartyFrameImage"),
        ("select_screen_button_image", "SelectScreenButtonImage"),
        ("default_mount", "DefaultMount"),
    ] {
        fields.insert(key.into(), optional_field(world, "hero", hero, path));
    }
    for key in ["Role", "ExpandedRole", "Universe", "Gender", "IntroCutsceneSize", "Difficulty", "Melee", "Level"] {
        match int_field(world, &mut issues, "hero", hero, key) {
            Some((raw, value)) => {
                fields.insert(
                    format!("{}_int", key.to_ascii_lowercase()),
                    json!(value),
                );
                fields.insert(key.to_ascii_lowercase(), json!(raw));
                if key == "Melee" {
                    fields.insert("is_melee".into(), json!(value != 0));
                }
            }
            None => {}
        }
    }
    let mut flags = Map::new();
    for flag in [
        "Flyer", "AllowAIRandomSelection", "AllowHumanRandomSelection",
        "IsSharedControlHero", "UsesMount", "ShowInStore",
    ] {
        match bool_flag(world, &mut issues, "hero", hero, &format!("Flags[{flag}]")) {
            Some(value) => {
                flags.insert(flag.into(), json!(value));
            }
            None => {}
        }
    }
    fields.insert("flags".into(), Value::Object(flags));

    let alternate_units = array_values(world, &mut issues, "hero", hero, "AlternateUnitArray");
    fields.insert("alternate_units".into(), json!(alternate_units));
    let mount_categories = array_values(world, &mut issues, "hero", hero, "AllowedMountCategoryArray");
    fields.insert("allowed_mount_categories".into(), json!(mount_categories));
    let voice_lines = array_values(world, &mut issues, "hero", hero, "VoiceLineArray");
    fields.insert("voice_line_count".into(), json!(voice_lines.len()));
    let talent_tree_count = array_count(world, &mut issues, "hero", hero, "TalentTreeArray");
    let talent_tier_count = array_count(world, &mut issues, "hero", hero, "TalentTierArray");
    fields.insert("talent_tree_count".into(), json!(talent_tree_count));
    fields.insert("talent_tier_count".into(), json!(talent_tier_count));
    let mut talents_missing = Vec::new();
    if let Ok((_, layers)) = catalog.record_layers("hero", hero) {
        if let Ok(slots) = ScriptCatalog::array_slots(&layers, "TalentTreeArray") {
            for node in slots.values() {
                if let Some(talent) = node.attribute("Talent") {
                    if !talent.is_empty() && catalog.contains("talent", talent) != Some(true) {
                        talents_missing.push(talent.to_owned());
                    }
                }
            }
        }
    }
    talents_missing.sort();
    talents_missing.dedup();
    fields.insert("talents_missing_records".into(), json!(talents_missing));
    if !talents_missing.is_empty() {
        issues.push(format!(
            "hero/{hero}: {} TalentTreeArray talents have no CTalent record (first {:?})",
            talents_missing.len(),
            talents_missing.first()
        ));
    }
    let heroic_abils = array_count(world, &mut issues, "hero", hero, "HeroicAbilArray");
    fields.insert("heroic_abil_count".into(), json!(heroic_abils));

    // HeroAbilArray: the exact fields DataLoadHeroDataIntoIndex reads.
    let hero_abils = array_count(world, &mut issues, "hero", hero, "HeroAbilArray");
    let mut abil_rows = Vec::new();
    for index in 0..hero_abils {
        let mut row = Map::new();
        row.insert("index".into(), json!(index));
        let abil = field_or_issue(world, &mut issues, "hero", hero, &format!("HeroAbilArray[{index}].Abil"));
        let button = optional_field(world, "hero", hero, &format!("HeroAbilArray[{index}].Button"));
        let mut flag_values = Map::new();
        for flag in HERO_ABIL_FLAGS {
            let path = format!("HeroAbilArray[{index}].Flags[{flag}]");
            match bool_flag(world, &mut issues, "hero", hero, &path) {
                Some(value) => {
                    flag_values.insert(flag.into(), json!(value));
                }
                None => {}
            }
        }
        row.insert("abil".into(), json!(abil));
        row.insert("button".into(), button);
        row.insert("flags".into(), Value::Object(flag_values));
        if let Some(abil) = &abil {
            if abil.is_empty() {
                // A button-only hero entry (for example a trait UI button):
                // DataLoadHeroDataIntoIndex stores the empty string as a null
                // ability handle; no CAbil record is required.
                row.insert("button_only".into(), json!(true));
            } else {
                let info = ability_info(world, &mut issues, abil);
                row.insert("ability".into(), info);
            }
        }
        abil_rows.push(Value::Object(row));
    }
    let hero_abil_links: Vec<String> = abil_rows
        .iter()
        .filter_map(|row| row.get("ability"))
        .filter(|info| info.get("exists").and_then(Value::as_bool) == Some(true))
        .filter_map(|info| info.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    fields.insert("hero_abils".into(), json!(abil_rows));

    // LevelScalingArray: reads by DataLoadHeroDataIntoIndex (all modifications).
    let level_count = array_count(world, &mut issues, "hero", hero, "LevelScalingArray");
    let mut mod_count_total = 0u32;
    let mut scaling_issues = 0u32;
    let mut scaling_samples: Vec<String> = Vec::new();
    for i in 0..level_count {
        let mods = match catalog.array_count(
            "hero",
            hero,
            &format!("LevelScalingArray[{i}].Modifications"),
        ) {
            Ok(count) => count,
            Err(error) => {
                issues.push(format!("hero/{hero}/LevelScalingArray[{i}].Modifications count: {error}"));
                scaling_issues += 1;
                continue;
            }
        };
        mod_count_total += mods;
        for j in 0..mods {
            let base = format!("LevelScalingArray[{i}].Modifications[{j}]");
            for path in [
                "AffectedByAbilityPower",
                "AffectedByOverdrive",
                "Catalog",
                "Entry",
                "Field",
                "FieldIsInteger",
                "Value",
            ] {
                let full = format!("{base}.{path}");
                let before = issues.len();
                match path {
                    "AffectedByAbilityPower" | "AffectedByOverdrive" | "FieldIsInteger" => {
                        let _ = int_field(world, &mut issues, "hero", hero, &full);
                    }
                    "Catalog" => {
                        let _ = int_field(world, &mut issues, "hero", hero, &full);
                    }
                    "Value" => {
                        let _ = fixed_field(world, &mut issues, "hero", hero, &full);
                    }
                    _ => {
                        let _ = field_or_issue(world, &mut issues, "hero", hero, &full);
                    }
                }
                if issues.len() > before {
                    scaling_issues += 1;
                    if scaling_samples.len() < 12 {
                        scaling_samples.extend(issues[before..].iter().cloned());
                    }
                }
            }
        }
    }
    fields.insert("level_scaling_array_count".into(), json!(level_count));
    fields.insert("level_scaling_modifications".into(), json!(mod_count_total));
    fields.insert("level_scaling_missing".into(), json!(scaling_issues));
    fields.insert("level_scaling_missing_samples".into(), json!(scaling_samples));
    if scaling_issues > 0 {
        issues.push(format!("hero/{hero}: {scaling_issues} LevelScalingArray fields missing"));
    }

    // Skin list and validity (DataHeroesAddHeroSkinIDToDataTable / AddSkinPlusVariationsToHero).
    let skin_array = array_values(world, &mut issues, "hero", hero, "SkinArray");
    let variation_array = array_values(world, &mut issues, "hero", hero, "VariationArray");
    let mut valid_skins = vec!["Default".to_owned()];
    let mut skin_rows = Vec::new();
    for skin in &skin_array {
        let info = skin_probe(world, &mut issues, skin, "SkinArray");
        let variations = match catalog.array_count("skin", skin, "VariationArray") {
            Ok(n) => n,
            Err(_) => 0,
        };
        for k in 0..variations {
            if let Ok(v) = read_field(world, "skin", skin, &format!("VariationArray[{k}]")) {
                valid_skins.push(v);
            }
        }
        valid_skins.push(skin.clone());
        skin_rows.push(info);
    }
    for variation in &variation_array {
        skin_rows.push(skin_probe(world, &mut issues, variation, "VariationArray"));
        valid_skins.push(variation.clone());
    }
    fields.insert("skins".into(), json!(skin_rows));
    let selected_skin = if loadout_skin.is_empty() { "Default".to_owned() } else { loadout_skin.to_owned() };
    let skin_valid = selected_skin == "Default" || valid_skins.iter().any(|s| s == &selected_skin);
    let selected_skin_info = if selected_skin == "Default" {
        json!({"id": "Default", "exists": true, "valid_for_hero": true, "role": "loadout"})
    } else {
        let mut info = skin_probe(world, &mut issues, &selected_skin, "loadout");
        if let Some(map) = info.as_object_mut() {
            map.insert("valid_for_hero".into(), json!(skin_valid));
        }
        info
    };
    fields.insert("selected_skin".into(), selected_skin_info.clone());
    if !skin_valid {
        issues.push(format!("loadout skin {selected_skin:?} is not valid for hero {hero}"));
    }

    // Mount checks: loadout mount, fallback hero default mount. Heroes with
    // `Flags[UsesMount] == 0` (Lucio, Deathwing, ...) legitimately have no mount.
    let uses_mount = fields
        .get("flags")
        .and_then(|value| value.get("UsesMount"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let default_mount = read_field(world, "hero", hero, "DefaultMount").unwrap_or_default();
    let selected_mount = if loadout_mount.is_empty() { default_mount.clone() } else { loadout_mount.to_owned() };
    let mount_info = mount_probe(world, &mut issues, &selected_mount, if loadout_mount.is_empty() { "default_fallback" } else { "loadout" });
    fields.insert("selected_mount".into(), mount_info);
    let mount_category = if selected_mount.is_empty() {
        None
    } else {
        read_field(world, "mount", &selected_mount, "MountCategory").ok()
    };
    // `DataMountMountIsValidForHeroSkin` checks the hero's AllowedMountCategoryArray
    // plus the selected skin's AdditionalMountCategoryArray.
    let mut allowed_mount_categories = mount_categories.clone();
    if let Some(skin_categories) = selected_skin_info
        .get("mount_categories")
        .and_then(Value::as_array)
    {
        for category in skin_categories.iter().filter_map(Value::as_str) {
            if !allowed_mount_categories.iter().any(|c| c == category) {
                allowed_mount_categories.push(category.to_owned());
            }
        }
    }
    let mount_category_ok = match (&mount_category, allowed_mount_categories.is_empty(), selected_mount.is_empty()) {
        (_, _, true) => true,
        (Some(cat), false, false) => allowed_mount_categories.iter().any(|c| c == cat),
        (Some(_), true, false) => true,
        (None, _, false) => false,
    };
    fields.insert("mount_category_ok".into(), json!(mount_category_ok));
    fields.insert("uses_mount".into(), json!(uses_mount));
    if !mount_category_ok {
        issues.push(format!("mount {selected_mount:?} category {mount_category:?} not allowed for hero {hero}"));
    }
    if uses_mount && selected_mount.is_empty() {
        issues.push(format!("hero {hero}: UsesMount is set but loadout mount and DefaultMount are empty"));
    }

    out.insert("fields".into(), Value::Object(fields));

    // Unit type details.
    if unit_type.is_empty() {
        issues.push(format!("hero/{hero}: Unit field did not resolve to a unit type"));
    } else {
        let unit = unit_info(world, &mut issues, &unit_type);
        let unit_links: std::collections::BTreeSet<&str> = unit["abilities"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["exists"].as_bool() == Some(true))
            .filter_map(|row| row["link"].as_str())
            .collect();
        let not_on_unit: Vec<String> = hero_abil_links
            .iter()
            .filter(|link| !unit_links.contains(link.as_str()))
            .cloned()
            .collect();
        out.insert("hero_abils_not_on_unit".into(), json!(not_on_unit));
        out.insert("unit".into(), unit);
    }

    // Global Config.HeroArray membership and Hero index (GetIndexFromHero).
    let hero_array = array_values(world, &mut issues, "config", "Config", "HeroArray");
    let hero_pos = hero_array.iter().position(|h| h == hero);
    out.insert("config".into(), json!({
        "hero_total_count": hero_array.len(),
        "hero_index_one_based": hero_pos.map(|i| i + 1),
        "mount_total_count": array_count(world, &mut issues, "config", "Config", "MountArray"),
    }));
    if hero_pos.is_none() {
        issues.push(format!("config/Config/HeroArray does not list hero {hero}"));
    }

    issues.sort();
    issues.dedup();
    out.insert("issues".into(), json!(issues));
    Value::Object(out)
}

pub(super) fn report(world: &StartupWorld) -> Value {
    let mut players = Vec::new();
    let mut all_issues = Vec::new();
    let mut hero_count = 0usize;
    let mut missing_hero_count = 0usize;
    for player in 0..16usize {
        let hero = world.lobby_loadouts[player][0].clone();
        let control = world.player_type.get(player).copied().unwrap_or(0);
        if hero.is_empty() && control == 0 {
            continue;
        }
        let active_slot = world.lobby_player_slots & (1 << player) != 0;
        let team_mask = world
            .lobby_teams
            .iter()
            .copied()
            .find(|mask| mask & (1 << player) != 0)
            .unwrap_or(0);
        let mut row = Map::new();
        row.insert("player".into(), json!(player));
        row.insert("control".into(), json!(control));
        row.insert("slot_active".into(), json!(active_slot));
        row.insert("name".into(), json!(world.player_names[player]));
        row.insert("handle".into(), json!(world.player_handles[player]));
        row.insert("team_mask".into(), json!(team_mask));
        row.insert("teams".into(), json!(world.lobby_teams.to_vec()));
        row.insert("alliances".into(), json!(world.alliance_start.iter().map(|t| t[player]).collect::<Vec<_>>()));
        row.insert("start_location_id".into(), json!(world.player_start_ids[player]));
        row.insert("boost".into(), json!(world.lobby_boost[player]));
        row.insert("difficulty".into(), json!(world.lobby_difficulty[player]));
        row.insert("hero_duplicates_allowed".into(), json!(world.lobby_hero_duplicates));
        row.insert("mastery_tier_count".into(), json!(world.lobby_mastery[player].len()));
        row.insert("reward_count".into(), json!(world.lobby_rewards[player].len()));
        let loadout: Map<String, Value> = super::LOADOUT_FIELDS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.to_ascii_lowercase(), json!(world.lobby_loadouts[player][i])))
            .collect();
        row.insert("loadout".into(), Value::Object(loadout));
        if hero.is_empty() {
            row.insert("hero".into(), Value::Null);
            row.insert("issues".into(), json!(["lobby loadout hero is empty"]));
            players.push(Value::Object(row));
            continue;
        }
        hero_count += 1;
        let info = hero_info(world, &hero, &world.lobby_loadouts[player][1], &world.lobby_loadouts[player][2]);
        let found = info.get("found").and_then(Value::as_bool).unwrap_or(false);
        if !found {
            missing_hero_count += 1;
        }
        if let Some(issues) = info.get("issues").and_then(Value::as_array) {
            for issue in issues {
                if let Some(text) = issue.as_str() {
                    all_issues.push(format!("player {player} ({hero}): {text}"));
                }
            }
        }
        row.insert("hero".into(), info);
        players.push(Value::Object(row));
    }
    all_issues.sort();
    all_issues.dedup();
    json!({
        "summary": {
            "players_with_hero": hero_count,
            "heroes_found": hero_count - missing_hero_count,
            "heroes_missing": missing_hero_count,
            "issues": all_issues.len(),
            "first_issues": all_issues.iter().take(40).collect::<Vec<_>>(),
        },
        "catalog_link_order": link_order_summary(world),
        "issues": all_issues,
        "players": players,
    })
}

impl StartupWorld {
    /// Full player -> hero -> unit/abilities/behaviors/catalog audit summary.
    pub fn hero_audit(&self) -> Value {
        report(self)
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
