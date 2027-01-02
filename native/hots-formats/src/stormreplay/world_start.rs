//! Inputs for autonomous replay startup before map scripts run.

use super::{ReplayError, ReplaySchema, ReplayStartup, StartupError, StormReplay};
use crate::stormmap::{
    parse_catalog, parse_map_players, retail_gameplay_family_for_class, CatalogRecord, MapInfo,
    StormMapFormatError,
};
use hots_game_data::{Blob, StormMapError, StormMapStorage};
use hots_replay_core::{
    angle_turn::norm,
    catalog_value::{self, game_time, parse_fixed},
    random::RandomTable,
    sync_checksum::{LobbySlot, MapPlayer, UnsupportedEvent},
    unit_timer::WeightedTimer,
};
use roxmltree::{Document, Node};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::sync::Arc;
use thiserror::Error;

pub mod catalog_link_order; // [wave 11, 2026-12-08] engine link order of catalog entries
mod hero_inspect; // hero/player/catalog audit for the loader stage
mod catalog_links_generated;
mod catalog_link_arrays_generated;
mod catalog_defaults_generated;
mod catalog_generated;
mod catalog_index_enums_generated;
mod catalog_struct_generated;
mod ai_tree;
mod ai_unit; // lane minion / tower think trees: scheduler 0x1cf11e0, evaluation 0x1cf1690
mod context_life;
mod effect_persistent;
mod effect_damage;
mod effect_missile;
mod galaxy_world;
mod behavior_pool;
mod effect_nodes;
mod crc_trigger_pools;
mod crcw_54;
#[cfg(test)]
mod crcw_68;
mod crcw_70;
mod crcw_8c;
mod crcw_ac;
mod crcw_c4;
mod crcw_d0;
mod crcw_8c_live;
mod crcw_ac_live;
mod crcw_c4_live;
mod crcw_d0_live;
#[cfg(test)]
mod crcw_ec;
mod presentation;
mod region;
mod regen;
mod replay_effects;
mod accumulator;
mod cooldowns;
pub mod dialog_crc;
mod crc_events;
mod crc_game; // the game object's CRC word +0x10 (0x975640)
mod data_table; // [wave 12, 2026-12-09] DataTable hash order (0xbf8590, 0x9f98b0, key hash 0x2d1270)
mod game_attribute;
mod requirement;
mod revealer_pool;
mod soundtrack_links;
mod target_sort;
mod unit_pool;
mod unit_speed;
mod vision;
mod vision_layers; // map vision layers: 0x9b09b0, 0xb63b10, 0x98ae80, 0xa47d60 (docs/handover/vision-los.md)
mod vision_los; // line-of-sight vision 0x9ab6b0 / 0x9ac000 (docs/handover/vision-los.md)
mod xray_words;
mod pool7c; // Pool7c notify-area slot pool (0x1ce72f0, CRC word +0x7c)
mod anim_props_generated; // EAnimProp names: static table 0x2be5d88 (decomp/scripts/generate_anim_props.py)
#[allow(dead_code, unused_imports)] // until the world supplies all the creep hooks (docs/handover/morph-type-change.md)
pub mod creep; // Base98785 creep map and CBehaviorCreepSource (creep28)
mod creep_world; // the terrain words the creep map is seeded from, [0x35e2a80]
mod type_change; // the Abils section of a morph, 0x9b9cb0 (docs/handover/morph-type-change.md)
mod transmissions; // transmission list [0x2f6fb80], CRC word 0xec (0x9f0090 / 0x9ef210)
mod ability_costs;
mod behavior_trail;
mod abil_effect_target; // SCmdEvent with a CAbilEffectTarget ability: 0xa532f0 -> 0xba6820 (docs/handover/abil-effect-target.md)
mod charge_list; // a holder's charge list (0xb777f0, 0xb23740, 0xb23670, 0xaada50)
mod cooldown_list; // a holder's cooldown list (0xb77860, 0xb25530, 0xb25940)
mod missile_heading; // orientation of a flying missile and its unit (+0x7c, 0xc71360, 0x9962c0)
mod effect_history;
mod marker_pool; // marker records of orders and effects (0x2f72c00, CRC word 0xbc, 0x970280)
mod placeholder_pool; // placement placeholders of ability orders: 0xa3e410 / 0xa3e610 / 0xa3eab0, CRC word +0x100
mod navmesh_terrain; // [NavMesh wave, 2026-12-08] map sources of the terrain mesh builder 0xb63bc0
pub mod unit_motion; // [wave 9, 2026-12-08] navigation manager, orders and ground movement of the probe
pub use catalog_generated::{TurretFidget, UnitCatalogVitals, UnitFidget};
pub use galaxy_world::{HsimUnit, ReplayNativeWorld};

const UNIT_CATALOG: &str = "Base.StormData/GameData/UnitData.xml";
const USER_CATALOG: &str = "Base.StormData/GameData/UserData.xml";

/// A placement from the map's Objects member. Script-created units are runtime state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupUnit {
    pub unit_type: String,
    pub player: u8,
    pub source_id: u64,
    pub position: [i32; 3],
    pub facing: i32,
    pub catalog_vitals: UnitCatalogVitals,
    pub catalog_fidget: UnitFidget,
    /// The object's `Footprint` attribute (attribute table `0x2f70a50` entry 29): the unit's footprint override
    /// (`unit+0x200`, read before the type's footprint by `0x991520` / `0x992e60`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footprint: Option<String>,
}

pub struct StartupWorld {
    pub replay: ReplayStartup,
    pub map: MapInfo,
    pub players: Vec<MapPlayer>,
    pub placed_units: Vec<StartupUnit>,
    pub points: BTreeMap<u64, MapPoint>,
    point_names: BTreeMap<u64, String>,
    region_names: BTreeMap<u32, String>,
    /// Positions of every `ObjectDoodad` of the map's `Objects`, placement flags ignored: the doodads whose
    /// actor footprint the loader `0xb65cb0` can apply to the shrub map ([`StartupWorld::shrub_sources_near`]).
    doodads: Vec<MapDoodad>,
    /// Positions of the map's `ObjectPoint`s of type `BlockPathing` (the reader list `+0x1b8` of `0xb63bc0`).
    pathing_seeds: Vec<[i32; 2]>,
    ai_trees: BTreeMap<String, Blob>,
    sin_table: Option<hots_replay_core::engine_math::SinTable>,
    asin_table: Option<hots_replay_core::engine_math::AsinTable>,
    /// The map files the terrain mesh builder `0xb63bc0` reads ([`Self::navmesh_terrain_sources`]).
    navmesh_files: navmesh_terrain::MapFiles,
    regions: BTreeMap<u32, region::Region>,
    /// The region ids in the file order of `Regions` (their Galaxy handles are made in this order).
    pub region_order: Vec<u32>,
    map_path: Option<String>,
    blizzard_map: Option<bool>,
    online_competitive: bool,
    online: Option<bool>,
    practice: Option<bool>,
    competitive: Option<bool>,
    cooperative: Option<bool>,
    matchmade: Option<bool>,
    initial_speed: Option<u32>,
    player_type: [u8; 16],
    lobby_player_slots: u16,
    /// The players whose last active user left in the loop-zero batch (`SGameUserLeaveEvent`, 101), in batch
    /// order: `0xb60c10` -> `0x9de8e0` clears the record's playing bit and raises trigger event 0x10
    /// (`0xb9e730`, `PlayerLeft`) with the record's result `+0x1e`, after map init.
    pub loop_zero_leaves: Vec<u8>,
    /// Per-user generation advanced by 0x9d24f0 -> 0x2032030.
    client_disconnects: [u32; 16],
    lobby_teams: [u16; 16],
    /// The alliance tables `[0x35a1c50 + (kind * 16 + player) * 4]` (bit = other player) as the game start
    /// leaves them, before any `PlayerSetAlliance` ([`alliance_start`]).
    pub(super) alliance_start: [[u32; 16]; 9],
    /// What the game start `0x97bc20` and the user options give the game object; `None` when not supported.
    game_start: Option<crc_game::GameStart>,
    startup_bank_messages: bool,
    startup_sound_lengths: BTreeMap<u32, Option<u32>>,
    /// The loop-zero `STriggerSoundLengthSyncEvent` (hash, length) pairs in message order, as `0xc27bf0` hands them
    /// to `0x9fc660`.
    startup_sound_reports: Vec<(u32, u32)>,
    player_start_ids: [Option<u32>; 16],
    player_names: [Option<String>; 16],
    player_handles: [Option<String>; 16],
    player_races: [Option<Arc<str>>; 16],
    /// `SUserOptionsEvent.m_hotkeyProfile` bytes per player (`0x986330` → `0x35c9c20[player]`).
    player_hotkey_profiles: [Vec<u8>; 16],
    /// `SUserOptionsEvent.m_cameraFollow` by user and per player (player-record `+0x40` bit 10).
    user_camera_follow: [bool; 16],
    player_camera_follow: [bool; 16],
    lobby_default_difficulty: u32,
    lobby_loadouts: [[String; LOADOUT_FIELDS.len()]; 16],
    lobby_boost: [Option<bool>; 16],
    lobby_difficulty: [Option<u32>; 16],
    lobby_mastery: [BTreeMap<String, u32>; 16],
    lobby_rewards: [BTreeSet<u32>; 16],
    lobby_hero_duplicates: Option<bool>,
    user_data: UserData,
    script_catalog: ScriptCatalog,
    unit_catalog: StartupCatalog,
    turret_catalog: StartupCatalog,
    footprints: StartupCatalog,
    attributes: Option<super::ReplayAttributes>,
}

/// The alliance tables after the game start (by alliance kind, then player; bit = other player).
///
/// `0x9a6ab0` clears both tables and gives every player itself in every kind. `0x979630` then, for each
/// team mask of the active lobby players (`+0xbb6`), gives each member the team in kinds 0 (passive),
/// 4, 5, 1, 6, 3 and 7 (defeat) (`0x97a030..0x97a0eb`, `0x9a6d30` with set = 1), and makes each neutral
/// player (`+0xb10 == 3`) passive with all players and all players passive with it (`0x97a0f1..0x97a142`).
fn alliance_start(teams: &[u16; 16], neutral: u16) -> [[u32; 16]; 9] {
    let mut tables = [[0u32; 16]; 9];
    for table in &mut tables {
        for (player, bits) in table.iter_mut().enumerate() {
            *bits = 1 << player;
        }
    }
    for &team in teams {
        for player in (0..16).filter(|player| team & (1 << player) != 0) {
            for kind in [0, 4, 5, 1, 6, 3, 7] {
                tables[kind][player] |= u32::from(team);
            }
        }
    }
    for player in (0..16).filter(|player| neutral & (1 << player) != 0) {
        tables[0][player] = u32::MAX;
        for other in &mut tables[0] {
            *other |= 1 << player;
        }
    }
    tables
}

/// Build the 16 runtime slots cleared at 0x97c072 and published by 0x979630.
/// 0x97ce26 copies neutral/hostile control directly. User/computer entries get
/// control at 0x97c54d/0x97c68a only when 0x97bc20 assigns an active lobby slot.
fn startup_players(
    authored: &[MapPlayer],
    lobby: &[LobbySlot],
    client_slots: &[u8; 48],
) -> Result<[MapPlayer; 16], StartupWorldError> {
    let mut players = std::array::from_fn(|id| MapPlayer { id: id as u8, control: 0 });
    for player in authored {
        let runtime = players.get_mut(usize::from(player.id)).ok_or_else(|| {
            data(format!(
                "MapInfo player {}: needs 0x97c216 player id in 0..16",
                player.id,
            ))
        })?;
        if matches!(player.control, 3 | 4) {
            runtime.control = player.control;
        }
    }
    for (slot, &player) in lobby.iter().zip(&client_slots[16..32]) {
        if player >= 16 || slot.observe != 0 {
            continue;
        }
        let runtime = &mut players[usize::from(player)];
        if slot.control == 2 {
            runtime.control = 1;
        } else if slot.control >= 3
            || authored.iter().any(|entry| entry.id == player && entry.control == 2)
        {
            runtime.control = 2;
        }
    }
    Ok(players)
}

#[cfg(test)]
mod startup_player_tests {
    use super::*;
    use hots_replay_core::sync_checksum::client_tables;

    /// 0x97bc20 reserves all slots, and 0x979630 carries both closed and active controls to the world.
    #[test]
    fn startup_players_keeps_unlisted_owner_slots_and_applies_lobby_controls() {
        let authored = [
            MapPlayer { id: 0, control: 3 },
            MapPlayer { id: 3, control: 1 },
            MapPlayer { id: 5, control: 2 },
            MapPlayer { id: 10, control: 2 },
            MapPlayer { id: 15, control: 4 },
        ];
        let lobby = [
            LobbySlot {
                control: 2,
                user_id: Some(0),
                team_id: 0,
                observe: 0,
                tandem_leader_user_id: None,
            },
            LobbySlot {
                control: 3,
                user_id: None,
                team_id: 1,
                observe: 0,
                tandem_leader_user_id: None,
            },
        ];
        let (_, client_slots) = client_tables(&lobby, &authored).unwrap();
        let players = startup_players(&authored, &lobby, &client_slots).unwrap();
        assert_eq!(
            players.map(|player| player.id),
            std::array::from_fn(|id| id as u8),
        );
        assert_eq!(players[0].control, 3);
        assert_eq!(players[3].control, 1);
        assert_eq!(players[5].control, 2);
        assert_eq!(players[10].control, 0);
        assert_eq!(players[14].control, 0);
        assert_eq!(players[15].control, 4);
        assert!(!client_slots[16..32].contains(&14));

        let invalid = [MapPlayer { id: 16, control: 3 }];
        let error = startup_players(&invalid, &[], &[16; 48]).unwrap_err();
        assert!(error.to_string().contains("needs 0x97c216"));
    }
}

const LOADOUT_FIELDS: [(&str, &str); 7] = [
    ("Hero", "m_hero"),
    ("Skin", "m_skin"),
    ("Mount", "m_mount"),
    ("Spray", "m_spray"),
    ("Banner", "m_banner"),
    ("AnnouncerPack", "m_announcerPack"),
    ("VoiceLine", "m_voiceLine"),
];

#[derive(Default)]
struct UserData {
    records: BTreeMap<String, UserClass>,
}

#[derive(Default)]
struct UserClass {
    fields: BTreeMap<String, String>,
    instances: BTreeMap<String, BTreeMap<String, Vec<UserValue>>>,
    order: Vec<String>,
}

enum UserValue {
    Scalar(String),
    AbilityCommand { catalog: String, command: String },
}

const USER_DEFAULT: &str = "[Default]";

impl UserData {
    fn apply(&mut self, data: &Blob) -> Result<(), StartupWorldError> {
        let doc = map_xml(data)?;
        for user in doc
            .root_element()
            .children()
            .filter(|node| node.has_tag_name("CUser"))
        {
            let Some(name) = user.attribute("id") else {
                continue;
            };
            let class = self.records.entry(name.into()).or_default();
            for field in user.children().filter(|node| node.has_tag_name("Fields")) {
                if let (Some(id), Some(kind)) = (xml_value(field, "Id"), xml_value(field, "Type")) {
                    class.fields.insert(id.into(), kind.into());
                }
            }
            for entry in user
                .children()
                .filter(|node| node.has_tag_name("Instances"))
            {
                let Some(instance) = xml_value(entry, "Id") else {
                    continue;
                };
                if instance != USER_DEFAULT && !class.instances.contains_key(instance) {
                    class.order.push(instance.into());
                }
                let data = class.instances.entry(instance.into()).or_default();
                let mut patch: BTreeMap<String, Vec<UserValue>> = BTreeMap::new();
                for node in entry.children().filter(Node::is_element) {
                    let Some(field) = node.children().find(|field| field.has_tag_name("Field"))
                    else {
                        continue;
                    };
                    let kind = node.tag_name().name();
                    let Some(key) = xml_value(field, "Id") else {
                        continue;
                    };
                    let value = if kind == "AbilCmd" {
                        UserValue::AbilityCommand {
                            catalog: xml_value(node, "Abil").unwrap_or("").into(),
                            command: xml_value(node, "Cmd").unwrap_or("0").into(),
                        }
                    } else if let Some(text) = xml_value(node, kind) {
                        UserValue::Scalar(text.into())
                    } else {
                        continue;
                    };
                    patch.entry(key.into()).or_default().push(value);
                }
                data.extend(patch);
            }
        }
        Ok(())
    }

    fn instances(&self, user: &str) -> Result<&[String], String> {
        self.records
            .get(user)
            .map(|record| record.order.as_slice())
            .ok_or_else(|| format!("UserData class {user:?} is missing"))
    }

    fn lookup(
        &self,
        user: &str,
        instance: &str,
        field: &str,
        one_based: u32,
        expected: &str,
    ) -> Result<Option<&UserValue>, String> {
        let class = self
            .records
            .get(user)
            .ok_or_else(|| format!("UserData class {user:?} is missing"))?;
        if class.fields.get(field).map(String::as_str) != Some(expected) {
            return Err(format!(
                "UserData field {user}/{field} is missing or differs in type"
            ));
        }
        let index = one_based
            .checked_sub(1)
            .ok_or("UserData indices start at one")? as usize;
        let instance_fields = class
            .instances
            .get(instance)
            .ok_or_else(|| format!("UserData instance {user}/{instance} is missing"))?;
        // 0xbeb010 looks the field up in the instance `[Override]<instance>` (the map mods' patch, built from the
        // string at 0x26edc50) before the instance itself and then `[Default]`.
        let in_instance = |name: &str| class.instances.get(name)?.get(field)?.get(index);
        Ok(in_instance(&format!("[Override]{instance}"))
            .or_else(|| instance_fields.get(field).and_then(|values| values.get(index)))
            .or_else(|| in_instance(USER_DEFAULT)))
    }
}

fn xml_value<'a>(node: Node<'a, '_>, field: &str) -> Option<&'a str> {
    node.attribute(field).or_else(|| {
        node.children()
            .find(|child| child.has_tag_name(field))?
            .attribute("value")
    })
}

impl StartupWorld {
    pub(super) fn crc_region_name(&self, id: u32) -> Option<&str> {
        self.region_names.get(&id).map(String::as_str)
    }

    pub(super) fn crc_region(&self, id: u32) -> Option<&region::Region> {
        self.regions.get(&id)
    }

    pub fn set_ai_trees(&mut self, trees: BTreeMap<String, Blob>) {
        self.ai_trees = trees;
    }

    pub fn set_sin_table(&mut self, table: hots_replay_core::engine_math::SinTable) {
        self.sin_table = Some(table);
    }

    pub fn set_asin_table(&mut self, table: hots_replay_core::engine_math::AsinTable) {
        self.asin_table = Some(table);
    }

    #[cfg(test)]
    pub(super) fn empty_for_test() -> Self {
        use hots_replay_core::{
            random::seeded_streams,
            sync_checksum::ClientSync,
        };
        Self {
            replay: ReplayStartup {
                lobby_random_seed: 0,
                match_seed: 0,
                streams: seeded_streams(0),
                client: ClientSync {
                    session_hash: 0,
                    players: Default::default(),
                    tick: 0,
                    command_crc: 0,
                    previous: 0,
                    messages: Vec::new(),
                    slots: [0; 48],
                },
            },
            map: MapInfo {
                version: 0,
                width: 256,
                height: 256,
                playable_bounds: [0, 0, 256, 256],
                base_height: 0.0,
                fog_type: Arc::from(""),
                tile_set: Arc::from(""),
            },
            players: Vec::new(),
            placed_units: Vec::new(),
            points: BTreeMap::new(),
            point_names: BTreeMap::new(),
            region_names: BTreeMap::new(),
            doodads: Vec::new(),
            pathing_seeds: Vec::new(),
            ai_trees: BTreeMap::new(),
            sin_table: None,
            asin_table: None,
            navmesh_files: navmesh_terrain::MapFiles::default(),
            regions: BTreeMap::new(),
            region_order: Vec::new(),
            map_path: None,
            blizzard_map: None,
            online_competitive: false,
            online: None,
            practice: None,
            competitive: None,
            cooperative: None,
            matchmade: None,
            initial_speed: None,
            player_type: [0; 16],
            lobby_player_slots: 0,
            loop_zero_leaves: Vec::new(),
            client_disconnects: [0;16],
            lobby_teams: [0; 16],
            alliance_start: [[0; 16]; 9],
            game_start: None,
            startup_bank_messages: false,
            startup_sound_lengths: BTreeMap::new(),
            startup_sound_reports: Vec::new(),
            player_start_ids: [None; 16],
            player_names: Default::default(),
            player_handles: Default::default(),
            player_races: Default::default(),
            player_hotkey_profiles: Default::default(),
            user_camera_follow: [false; 16],
            player_camera_follow: [false; 16],
            lobby_default_difficulty: 0,
            lobby_loadouts: Default::default(),
            lobby_boost: [None; 16],
            lobby_difficulty: [None; 16],
            lobby_mastery: Default::default(),
            lobby_rewards: Default::default(),
            lobby_hero_duplicates: None,
            user_data: UserData {
                records: BTreeMap::new(),
            },
            script_catalog: ScriptCatalog::new(&[]),
            unit_catalog: StartupCatalog::new("CUnit", []),
            turret_catalog: StartupCatalog::new("CTurret", []),
            footprints: StartupCatalog::new("CFootprint", []),
            attributes: None,
        }
    }

    /// [wave 11, 2026-12-08] The engine's catalog link order (`0x15facc0`), from the installed mods' XML; the
    /// scripts' `CatalogEntryCount` / `CatalogEntryGet` list entries in it.
    pub fn set_catalog_link_order(&mut self, order: catalog_link_order::CatalogLinkOrder) {
        self.script_catalog.link_order = Some(order);
    }

    /// Every loaded behavior, effect and validator entry checked at once: behaviors through the buff model
    /// (its first unsupported field), effects and validators by whether their class has an executor.
    /// Reasons have quoted ids folded so one missing feature is one line with its count and examples.
    pub fn catalog_audit(&self) -> serde_json::Value {
        use serde_json::json;
        let catalog = &self.script_catalog;
        let fold = |reason: &str| {
            let mut out = String::new();
            let mut quoted = false;
            for c in reason.chars() {
                if c == '"' {
                    if !quoted {
                        out.push_str("<id>");
                    }
                    quoted = !quoted;
                } else if !quoted {
                    out.push(c);
                }
            }
            out
        };
        let real = |id: &&Arc<str>| !id.starts_with("__");
        let mut behaviors = BTreeMap::<String, (usize, Vec<String>)>::new();
        let mut behavior_ok = 0;
        for id in catalog.entries("behavior").unwrap_or_default().iter().filter(real) {
            match catalog.simple_buff(id) {
                Ok(_) => behavior_ok += 1,
                Err(reason) => {
                    let entry = behaviors.entry(fold(&reason)).or_default();
                    entry.0 += 1;
                    if entry.1.len() < 5 {
                        entry.1.push(id.to_string());
                    }
                }
            }
        }
        let classes = |family: &str, supported: &[&str]| {
            let mut counts = BTreeMap::<String, (usize, Vec<String>)>::new();
            for id in catalog.entries(family).unwrap_or_default().iter().filter(real) {
                let class = catalog
                    .record_layers(family, id)
                    .map(|(class, _)| class.to_owned())
                    .unwrap_or_else(|error| format!("unresolved: {}", fold(&error)));
                let entry = counts.entry(class).or_default();
                entry.0 += 1;
                if entry.1.len() < 5 {
                    entry.1.push(id.to_string());
                }
            }
            let mut rows: Vec<_> = counts
                .into_iter()
                .map(|(class, (count, examples))| {
                    json!({"class": class, "count": count, "supported": supported.contains(&class.as_str()),
                           "examples": examples})
                })
                .collect();
            rows.sort_by_key(|row| std::cmp::Reverse(row["count"].as_u64()));
            rows
        };
        let effects = classes("effect", world_start_effect_classes());
        let validators = classes("validator", world_start_validator_classes());
        let mut behavior_rows: Vec<_> = behaviors
            .into_iter()
            .map(|(reason, (count, examples))| json!({"reason": reason, "count": count, "examples": examples}))
            .collect();
        behavior_rows.sort_by_key(|row| std::cmp::Reverse(row["count"].as_u64()));
        json!({
            "status": "audit",
            "behaviors": {"supported": behavior_ok, "blocked": behavior_rows},
            "effects": effects,
            "validators": validators,
        })
    }

    pub fn unit_vitals(&self, unit_type: &str) -> Result<UnitCatalogVitals, StartupWorldError> {
        UnitCatalogVitals::load(&self.unit_catalog, unit_type)
    }

    pub fn turret_fidget(&self, turret_type: &str) -> Result<TurretFidget, StartupWorldError> {
        TurretFidget::load(&self.turret_catalog, turret_type)
    }

    fn fidget_config(&self, kind: &str) -> Result<(WeightedTimer, Vec<unit_pool::TurretTimer>), String> {
        let (_, layers) = self.script_catalog.record_layers("unit", kind)?;
        let slots = ScriptCatalog::scoped_array_slots(
            &layers.iter().map(|&record| (record, 0)).collect::<Vec<_>>(),
            "WeaponArray",
        )?;
        let mut assigned = BTreeSet::new();
        let mut turrets = Vec::new();
        for scopes in slots.into_values() {
            if let Some(turret) = scopes
                .iter()
                .rev()
                .find_map(|&(record, node)| script_field_at(record, node, "Turret"))
                .filter(|id| !id.is_empty() && assigned.insert(*id))
            {
                let fidget = self
                    .turret_fidget(turret)
                    .map_err(|error| error.to_string())?;
                let timer = Self::fidget_timer(
                    &self.turret_catalog, turret, fidget.delay_min, fidget.delay_max,
                )?;
                let angle = self.turret_catalog.read(turret, "Fidget.TurnAngle", catalog_value::fangle)
                    .map_err(|error| error.to_string())?;
                let rate = self.turret_catalog.read(turret, "Fidget.TurningRate", catalog_value::fangle_rate)
                    .map_err(|error| error.to_string())?;
                let mut state = unit_pool::TurretTimer::new(turret.to_owned(), timer, angle.zip(rate));
                let idle = self.turret_catalog.read(turret, "Idle", |value| Some(value.to_owned()))
                    .map_err(|error| error.to_string())?;
                if matches!(idle.as_deref(), None | Some("Reset" | "ResetIfMoving" | "0" | "1")) {
                    let rate = self.turret_catalog.read(turret, "YawIdleRate", catalog_value::fangle_rate)
                        .map_err(|error| error.to_string())?.unwrap_or(0);
                    let rate = if rate != 0 { rate } else {
                        self.turret_catalog.read(turret, "YawRate", catalog_value::fangle_rate)
                            .map_err(|error| error.to_string())?.unwrap_or(0)
                    };
                    state.reset = Some((matches!(idle.as_deref(), Some("ResetIfMoving" | "1")), rate));
                }
                turrets.push(state);
            }
        }
        let unit = UnitFidget::load(&self.unit_catalog, kind).map_err(|error| error.to_string())?;
        Ok((
            Self::fidget_timer(&self.unit_catalog, kind, unit.delay_min, unit.delay_max)?,
            turrets,
        ))
    }

    fn fidget_timer(
        catalog: &StartupCatalog,
        id: &str,
        min: Option<i32>,
        max: Option<i32>,
    ) -> Result<WeightedTimer, String> {
        let mut weights = [0; 4];
        // SFidget.ChanceArray slots read by 0x978eee.
        for (index, label) in ["Anim", "Idle", "Move", "Turn"].into_iter().enumerate() {
            let field = format!("Fidget.ChanceArray[{label}]");
            let value = catalog
                .lookup(id, |record| script_field(record, &field))
                .map_err(|error| error.to_string())?;
            if let Some(value) = value {
                weights[index] = value
                    .parse()
                    .map_err(|_| format!("invalid {field} for {id}"))?;
            }
        }
        Ok(WeightedTimer {
            min: min.unwrap_or(0),
            max: max.unwrap_or(0),
            weights,
        })
    }

    /// Whether a unit type name resolves to a catalog entry (`0x20c8010` → `0x5eb3b0`).
    pub(super) fn unit_type_exists(&self, unit_type: &str) -> bool {
        self.unit_catalog.records.contains_key(unit_type)
    }

    fn unit_attribute(&self, unit_type: &str, name: &str) -> Result<bool, String> {
        self.unit_indexed_flag(unit_type, "Attributes", name)
    }

    fn unit_flag(&self, unit_type: &str, name: &str) -> Result<bool, String> {
        self.unit_indexed_flag(unit_type, "FlagArray", name)
    }

    /// `UnitTypeTestAttribute` (`0x205ae80`): bit `attribute` of the type's `CUnit.Attributes` (record `+0xfc`,
    /// schema offset 0x6c, `CFlagArray<e_unitAttributeCount>` over `EUnitAttribute`, constructor mask 0); false
    /// above 0x10 or for a type the catalog lacks (`0x290a4d0` finds no record).
    fn unit_type_attribute(&self, unit_type: &str, attribute: u32) -> Result<bool, String> {
        if attribute > 0x10 || !self.unit_type_exists(unit_type) {
            return Ok(false);
        }
        let name = catalog_enum_name("EUnitAttribute", attribute)
            .ok_or_else(|| format!("EUnitAttribute has no value {attribute}"))?;
        self.unit_attribute(unit_type, name)
    }

    /// Whether `CUnit.Footprint` names a footprint (the link 0x9a2af0 resolves with 0x98c460).
    fn unit_has_footprint(&self, unit_type: &str) -> Result<bool, String> {
        Ok(self
            .unit_catalog
            .lookup(unit_type, |record| scalar(record, "Footprint"))
            .map_err(|error| error.to_string())?
            .is_some_and(|link| !link.is_empty()))
    }

    /// `CUnit.FogVisibility` (schema offset 0x58, type record `+0xe8`) as its `EFogVisibility` value, in the order
    /// of the enum's name table 0x2bd4120: Hidden 0, Snapshot 1, Dimmed 2, Visible 3.
    fn unit_fog_visibility(&self, unit_type: &str) -> Result<i32, String> {
        let value = self
            .unit_catalog
            .lookup(unit_type, |record| scalar(record, "FogVisibility"))
            .map_err(|error| error.to_string())?
            .unwrap_or("0"); // CUnit constructor, catalog_defaults_generated
        if let Ok(n @ 0..=3) = value.parse::<i32>() {
            return Ok(n);
        }
        ["Hidden", "Snapshot", "Dimmed", "Visible"]
            .iter()
            .position(|&name| name == value)
            .map(|index| index as i32)
            .ok_or_else(|| format!("unit {unit_type:?} FogVisibility {value:?} is not an EFogVisibility name"))
    }

    /// `0xa486b0`: `CMover.PlacementArray[Require].Bits[Creep]` of the unit's mover (mover link `+0xa0 >> 4 & 1`;
    /// `PlacementArray` is `SPathingData` per `EPlacement` at record `+0x10`, `Bits` a `CFlags` over `EPath`, Creep 4).
    /// The layers apply in order, the last value of the bit wins; a `PlacementArray` without an index fails closed.
    pub(super) fn mover_requires_creep(&self, unit_type: &str) -> Result<bool, String> {
        let mover = self
            .unit_catalog
            .lookup(unit_type, |record| scalar(record, "Mover"))
            .map_err(|error| error.to_string())?
            .ok_or("unit has no mover catalog link")?;
        let (_, layers) = self.script_catalog.record_layers("mover", mover)?;
        let mut creep = false;
        for layer in layers {
            for node in layer.nodes.iter() {
                if node.path.as_ref() != "PlacementArray.Bits" || node.attribute("index") != Some("Creep") {
                    continue;
                }
                let array = node.parent.and_then(|parent| layer.nodes.get(parent as usize));
                match array.and_then(|array| array.attribute("index")) {
                    Some("Require") => creep = node.attribute("value") == Some("1"),
                    Some(_) => {}
                    None => return Err(format!("CMover {mover:?} PlacementArray has no EPlacement index")),
                }
            }
        }
        Ok(creep)
    }

    /// `0xa44200` searches the footprint grid (not ported) for a type with a `Footprint`; without one it is
    /// [`unit_motion::search_placement`], whatever its `PlacementFootprint`. `0x99ff40` fills the type's block
    /// (`0x99fd40`, link `+0x888`) with `+0x10` `DeadFootprint`, `+0x18` `Footprint` and `+0x20`
    /// `PlacementFootprint` (links `+0x600`, `+0x5f8`, `+0x608`), and `0xa44200` branches on `+0x18` alone.
    pub(super) fn check_searched_placement(&self, unit_type: &str) -> Result<(), String> {
        if self.unit_has_footprint(unit_type)? {
            return Err(format!("the footprint of {unit_type} needs the footprint grid search"));
        }
        Ok(())
    }

    /// `CUnit.Height` (fixed 20.12): the constructor value of `unit + 0x6c`
    /// (the producer sees `-8` on `Hell_GiantDemon_*`, `0` on most units).
    pub(super) fn unit_height(&self, unit_type: &str) -> Result<i32, String> {
        let text = self
            .script_catalog
            .get("unit", unit_type, "Height")
            .unwrap_or("0");
        parse_fixed(text).ok_or_else(|| format!("invalid CUnit.Height {text:?} of {unit_type}"))
    }

    /// The facing `0x9badb0` gives a type without `FlagArray[Turnable]` (link `+0xdc & 2`) whatever the creator
    /// asked for: `CUnit.Facing` (link `+0xc8`), whose text setter `0x28b240` divides the 20.12 degrees by 45,
    /// truncating, for the 15-bit turn. `None` for a turnable type.
    pub(super) fn fixed_facing(&self, unit_type: &str) -> Result<Option<i32>, String> {
        if self.unit_flag(unit_type, "Turnable")? {
            return Ok(None);
        }
        let text = self.script_catalog.get("unit", unit_type, "Facing")?;
        parse_fixed(text)
            .map(|degrees| Some(degrees / 45))
            .ok_or_else(|| format!("invalid Facing {text:?} of {unit_type}"))
    }

    fn unit_indexed_flag(&self, unit_type: &str, array: &str, name: &str) -> Result<bool, String> {
        self.unit_catalog
            .lookup(unit_type, |record| {
                record
                    .nodes
                    .iter()
                    .rev()
                    .find(|node| {
                        node.path.as_ref() == array && node.attribute("index") == Some(name)
                    })
                    .and_then(|node| node.attribute("value"))
            })
            .map(|value| value == Some("1"))
            .map_err(|error| error.to_string())
    }

    /// `CUnit.Radius` after the catalog validation `0x9a2af0` and whether the
    /// unit has a footprint (`+0x38 & 0x40`, grid element bit 29 at 0x9a8745).
    ///
    /// 0x97d7f0 runs 0x9a3a40 after each catalog stage over the entries of that
    /// stage only. 0x9a2af0 raises `+0xf0` to the footprint radius
    /// (`[footprint]+0x409c`, rounded up to 1/16 at 0x9a2cab) and then rounds
    /// `+0xf0` itself up to 1/16 (0x9a2d06). A game stage entry starts from the
    /// base stage entry it overrides, so it keeps the radius raised there: in
    /// snapshot_07 `TownTownHallL3` has `Footprint5x5Contour` and Radius
    /// 0x3600 from the base `Footprint6x6Contour`.
    fn unit_grid_shape(&self, unit_type: &str) -> Result<(u32, u8), String> {
        let base = if self.unit_catalog.base.contains_key(unit_type) {
            Some(self.validated_radius(CatalogStage::Base, unit_type, None)?)
        } else {
            None
        };
        if self.unit_catalog.game_overrides(unit_type) || base.is_none() {
            self.validated_radius(
                CatalogStage::Game,
                unit_type,
                base.map(|(radius, _)| radius),
            )
        } else {
            Ok(base.expect("base stage entry"))
        }
    }

    /// The position after 0x990d50 aligns a unit with its footprint: with the
    /// footprint area `(x0, y0, x1, y1)` (object `+0x2068`), an odd width puts
    /// the centre on a half cell, `x' = ((x - h + 0x800) & !0xfff) | h` with
    /// `h = 0x800` for odd `x1 - x0` and 0 for even; the same for y. An empty
    /// area leaves the position unchanged.
    pub(super) fn footprint_position(
        &self,
        unit_type: &str,
        [x, y]: [i32; 2],
    ) -> Result<[i32; 2], String> {
        let link = self
            .unit_catalog
            .lookup(unit_type, |record| scalar(record, "Footprint"))
            .map_err(|error| error.to_string())?;
        let Some(link) = link.filter(|link| !link.is_empty()) else {
            return Ok([x, y]);
        };
        let Some((width, height)) = self.footprint_size(link)? else {
            return Ok([x, y]);
        };
        if width == 0 || height == 0 {
            return Ok([x, y]);
        }
        let align = |value: i32, size: i32| {
            let half = (size & 1) << 11;
            ((value - half + 0x800) & !0xfff) | half
        };
        Ok([align(x, width), align(y, height)])
    }

    /// Width and height of the footprint area. Snapshot_07 shows one area for
    /// all layer slots of the runtime object; the authored layers here agree.
    /// A footprint whose layers disagree has no confirmed rule yet.
    fn footprint_size(&self, link: &str) -> Result<Option<(i32, i32)>, String> {
        let chain = self
            .footprints
            .chain(link)
            .map_err(|error| error.to_string())?;
        let mut layers: BTreeMap<String, (Option<&str>, Option<(i32, i32)>)> = BTreeMap::new();
        for record in &chain {
            let mut rows: BTreeMap<String, Vec<&str>> = BTreeMap::new();
            for (key, value) in record.fields.iter() {
                let Some(rest) = key.strip_prefix("Layers.") else {
                    continue;
                };
                if let Some(layer) = rest.strip_suffix(".Area") {
                    let entry = layers.entry(layer.to_owned()).or_default();
                    entry.0.get_or_insert(value);
                } else if let Some(layer) = rest.strip_suffix(".Rows") {
                    rows.entry(layer.to_owned()).or_default().push(value);
                }
            }
            for (layer, rows) in rows {
                let entry = layers.entry(layer).or_default();
                if entry.1.is_none() {
                    let width = rows.iter().map(|row| row.len()).max().unwrap_or(0);
                    entry.1 = Some((width as i32, rows.len() as i32));
                }
            }
        }
        let mut size = None;
        for (layer, (area, rows)) in &layers {
            let layer_size = match area {
                Some(area) => {
                    let values: Vec<i32> = area
                        .split(',')
                        .map(|value| value.trim().parse())
                        .collect::<Result<_, _>>()
                        .map_err(|_| format!("invalid footprint area {link}/{layer}: {area:?}"))?;
                    let [x0, y0, x1, y1] = values[..] else {
                        return Err(format!("invalid footprint area {link}/{layer}: {area:?}"));
                    };
                    (x1 - x0, y1 - y0)
                }
                None => match rows {
                    Some(rows) => *rows,
                    None => continue,
                },
            };
            // 0x98ae80 clamps the layer area before 0x990d50 reads it: a span over 0x20 becomes 0x20
            // (`x1 = x0 + 0x20`), a negative span resets both ends to 0. Only the spans reach the alignment.
            let clamp_span = |span: i32| if span > 0x20 { 0x20 } else { span.max(0) };
            let layer_size = (clamp_span(layer_size.0), clamp_span(layer_size.1));
            match size {
                None => size = Some(layer_size),
                Some(size) if size == layer_size => {}
                Some(_) => {
                    return Err(format!(
                        "footprint {link} layers have different areas; 0x990d50 alignment needs the runtime area rule"
                    ))
                }
            }
        }
        Ok(size)
    }

    /// The first source of shrub map bits that can reach the cells `0x9b0e60` reads for `point` (its cell and
    /// the 8 neighbours, `0x641b20` for the halves of the cell the point lies in), or `None` when none can.
    ///
    /// The shrub map `[0x2f3d630]` (256×256 bits at `+0x30030`) is zeroed at the game start (`0x9ae420`) and
    /// written only by `0x9b0780`, which only footprint application calls: `0xa47d60` (doodads through the
    /// footprint loader `0xb65cb0`, table `0x26ec428` slot `+0x60` = `0xb66e70`; units through `0x9941c0`),
    /// `0xb63b10` (slot `+0x68` of that table) and `0xa480e0` (units, `0x9976a0`). `0xa47d60` writes only for a
    /// footprint with the `ShrubVision` flag (`+0x4090` bit 11). The other users of the object read the bitmap
    /// (`0x9afec0` copies it to rebuild the list `+0x32030`).
    ///
    /// A footprint writes cells of its layer areas (`Area` = x0, y0, x1, y1 in cells around the object's cell),
    /// turned with the object: every cell lies within `1.5 × max |Area|` cells (√2 for any turn) plus one cell
    /// of alignment of the object's cell. So a source is a map doodad whose actor footprint
    /// ([`Self::doodad_footprint`]; an actor that is not loaded counts) or a unit whose footprint field names a
    /// footprint with `ShrubVision` in any layer, within that reach plus the one cell the read adds.
    pub(super) fn shrub_source_near<'u>(
        &self,
        units: impl IntoIterator<Item = (&'u str, [i32; 2])>,
        [x, y]: [i32; 2],
    ) -> Result<Option<String>, String> {
        let shrub = self.shrub_footprints()?;
        let reach = shrub.values().copied().max().unwrap_or_default();
        if shrub.is_empty() {
            return Ok(None);
        }
        // Cells: written within ceil(1.5 × reach) + 1 of the object's cell, read within 1 of the point's.
        let near = |px: i32, py: i32, extent: i32| {
            let limit = (3 * extent + 1) / 2 + 2;
            ((px >> 12) - (x >> 12)).abs() <= limit && ((py >> 12) - (y >> 12)).abs() <= limit
        };
        for MapDoodad { doodad_type: doodad, position: position @ [px, py, _], .. } in &self.doodads {
            if !near(*px, *py, reach) {
                continue;
            }
            match self.doodad_footprint(doodad) {
                Some(None) => {}
                // Use the particular footprint's area once the actor is resolved.
                Some(Some(footprint)) if !shrub.get(footprint).is_some_and(|&r| near(*px, *py, r)) => {}
                Some(Some(footprint)) => {
                    return Ok(Some(format!("the map doodad {doodad} at {position:?} with footprint {footprint}")))
                }
                None => return Ok(Some(format!("the map doodad {doodad} at {position:?} (actor not loaded)"))),
            }
        }
        for (unit_type, [px, py]) in units {
            if near(px, py, reach) {
                if let Some(footprint) = self.unit_shrub_footprint(&shrub, unit_type)? {
                    return Ok(Some(format!("unit {unit_type} with footprint {footprint}")));
                }
            }
        }
        Ok(None)
    }

    /// The `Footprint` of a map doodad's actor: the doodad `Type` is its `CActorDoodad` id, whose footprint
    /// the loader `0xb65cb0` (`0xb63bc0`, `0xb65683`..`0xb65874`) applies. `None` when the actor or one of its
    /// parents is not in the loaded catalogs; `Some(None)` for an actor without a footprint.
    ///
    /// Checked against `snapshot_07` (Battlefield of Eternity, the map of `replay_join`): its 267 shrub cells
    /// all lie within 3 cells of the 70 doodads whose actors (`heavenhell.stormmod`) name `ShrubFootprint2x2`.
    fn doodad_footprint(&self, doodad: &str) -> Option<Option<&str>> {
        let actors = self.script_catalog.records.get("actor")?;
        let mut id = doodad;
        let mut seen = BTreeSet::new();
        while seen.insert(id) {
            let records = actors.get(id)?;
            if let Some(footprint) = records.iter().rev().find_map(|record| scalar(record, "Footprint")) {
                return Some(Some(footprint).filter(|footprint| !footprint.is_empty()));
            }
            match records.iter().rev().find_map(|record| record.parent.as_deref()).filter(|parent| !parent.is_empty()) {
                Some(parent) => id = parent,
                None => {
                    let default = actors.get("__default__:CActorDoodad").into_iter().flatten();
                    return Some(default.rev().find_map(|record| scalar(record, "Footprint")).filter(|f| !f.is_empty()));
                }
            }
        }
        None
    }

    /// A footprint the unit type's catalog names in any footprint field that has `ShrubVision` in a layer
    /// ([`Self::shrub_source_near`]).
    pub(super) fn unit_shrub_footprint(
        &self,
        shrub: &BTreeMap<&str, i32>,
        unit_type: &str,
    ) -> Result<Option<String>, String> {
        let unit_default = format!("__default__:{}", self.unit_catalog.class);
        let mut chain = self.unit_catalog.chain(unit_type).map_err(|error| error.to_string())?;
        chain.extend(self.unit_catalog.records.get(unit_default.as_str()).into_iter().flatten());
        Ok(chain
            .iter()
            .flat_map(|record| record.fields.iter())
            .find(|(key, value)| key.contains("Footprint") && shrub.contains_key(value.as_ref()))
            .map(|(_, value)| value.to_string()))
    }

    /// The type's `AbilArray` in slot order (`CUnit` record `+0x178` count, `+0x180` links): an entry with `index`
    /// replaces the parent's slot, as in `HeroLucio`, whose slot 1 `LucioAttack` stands instead of `attack`.
    pub(super) fn unit_type_abilities(&self, unit_type: &str) -> Result<Vec<String>, String> {
        let (_, layers) = self.script_catalog.record_layers("unit", unit_type)?;
        Ok(ScriptCatalog::array_slots(&layers, "AbilArray")?
            .values()
            .filter_map(|slot| slot.attribute("Link").filter(|link| !link.is_empty()).map(str::to_owned))
            .collect())
    }

    /// Whether the unit type's `AbilArray` names `ability`.
    pub(super) fn unit_type_has_ability(&self, unit_type: &str, ability: &str) -> Result<bool, String> {
        Ok(self.unit_type_abilities(unit_type)?.iter().any(|link| link == ability))
    }

    /// The footprints with `ShrubVision` in any layer (all of them when the class default has it) and the
    /// largest `|Area|` component for each footprint.
    pub(super) fn shrub_footprints(&self) -> Result<BTreeMap<&str, i32>, String> {
        self.footprints_with_flags(&["ShrubVision"])
    }

    /// The footprints whose layers name any of `flags` (`EPath`), with their largest `|Area|` component.
    pub(super) fn footprints_with_flags(&self, flags: &[&str]) -> Result<BTreeMap<&str, i32>, String> {
        let default = format!("__default__:{}", self.footprints.class);
        let has_flag = |records: &[&CatalogRecord]| {
            records.iter().flat_map(|record| record.nodes.iter()).any(|node| {
                node.attribute("index").is_some_and(|index| flags.iter().any(|flag| index.eq_ignore_ascii_case(flag)))
            })
        };
        let default_records: Vec<&CatalogRecord> =
            self.footprints.records.get(default.as_str()).into_iter().flatten().collect();
        let all = has_flag(&default_records);
        let mut shrub = BTreeMap::new();
        for id in self.footprints.records.keys() {
            if id.as_ref() == default {
                continue;
            }
            let chain = self.footprints.chain(id).map_err(|error| error.to_string())?;
            if !all && !has_flag(&chain) {
                continue;
            }
            let mut found = false;
            let mut reach = 0i32;
            // A layer without `Area` keeps the class default's (`<CFootprint default="1">`: -1,-1,1,1).
            let defaults = default_records.iter().copied();
            for (key, value) in chain.iter().copied().chain(defaults).flat_map(|record| record.fields.iter()) {
                if key.strip_prefix("Layers.").is_some_and(|rest| rest.ends_with(".Area")) {
                    for part in value.split(',') {
                        let part: i32 = part
                            .trim()
                            .parse()
                            .map_err(|_| format!("invalid footprint area {id}: {value:?}"))?;
                        reach = reach.max(part.abs());
                        found = true;
                    }
                }
            }
            if !found {
                return Err(format!("shrub footprint {id} has no layer area"));
            }
            shrub.insert(id.as_ref(), reach);
        }
        Ok(shrub)
    }

    /// `CUnit.DeadRadius` (record `+0xf4`, schema default 0). `0x9a2af0` rounds radii it validates; a value with a
    /// fraction below 1/16 would need that rounding and is refused.
    pub(super) fn unit_dead_radius(&self, unit_type: &str) -> Result<u32, String> {
        let authored = self
            .unit_catalog
            .lookup(unit_type, |record| scalar(record, "DeadRadius"))
            .map_err(|error| error.to_string())?;
        let value = parse_fixed(authored.unwrap_or("0")).ok_or("invalid CUnit DeadRadius")?;
        let value = u32::try_from(value).map_err(|_| "CUnit DeadRadius is negative")?;
        if value & 0xff != 0 {
            return Err(format!("CUnit {unit_type:?} DeadRadius {value:#x}: needs the radius rounding of 0x9a2af0"));
        }
        Ok(value)
    }

    fn validated_radius(
        &self,
        stage: CatalogStage,
        unit_type: &str,
        inherited: Option<u32>,
    ) -> Result<(u32, u8), String> {
        let ceil16 = |value: u32| value.wrapping_add(0xff) & !0xff;
        let authored = |stage| {
            self.unit_catalog
                .lookup_at(stage, unit_type, |record| scalar(record, "Radius"))
                .map_err(|error| error.to_string())
        };
        let radius = match inherited {
            // The game stage entry only changes Radius when its own layers author it.
            Some(radius) if !self.unit_catalog.game_authors(unit_type, "Radius") => radius,
            _ => authored(stage)?
                .and_then(parse_fixed)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or("unit catalog needs a nonnegative Radius")?,
        };
        let link = self
            .unit_catalog
            .lookup_at(stage, unit_type, |record| scalar(record, "Footprint"))
            .map_err(|error| error.to_string())?;
        let Some(link) = link.filter(|link| !link.is_empty()) else {
            return Ok((ceil16(radius), 0));
        };
        let Some(shape) = self
            .footprints
            // `<Shape><Offsets value="x,y;..."/></Shape>` is collected as `Shape.Offsets`.
            .lookup_at(stage, link, |record| scalar(record, "Shape.Offsets"))
            .map_err(|error| error.to_string())?
        else {
            return Ok((ceil16(radius), 0));
        };
        let mut squared = 0u64;
        for pair in shape.split(';').filter(|pair| !pair.trim().is_empty()) {
            let Some((x, y)) = pair.trim().split_once(',') else {
                return Err(format!("invalid footprint shape for {link}"));
            };
            let x = i64::from(parse_fixed(x).ok_or("invalid footprint X")?);
            let y = i64::from(parse_fixed(y).ok_or("invalid footprint Y")?);
            squared = squared.max(x.unsigned_abs().pow(2) + y.unsigned_abs().pow(2));
        }
        let root = squared.isqrt();
        let ceiling = root + u64::from(root * root < squared);
        let footprint = u32::try_from(ceiling.next_multiple_of(256))
            .map_err(|_| "footprint radius exceeds range")?;
        Ok((ceil16(radius.max(footprint)), 2))
    }
}

#[derive(Debug, Error)]
pub enum StartupWorldError {
    #[error(transparent)]
    Archive(#[from] StormMapError),
    #[error(transparent)]
    Map(#[from] StormMapFormatError),
    #[error(transparent)]
    Replay(#[from] ReplayError),
    #[error(transparent)]
    Lobby(#[from] StartupError),
    #[error("unsupported startup event {0:?}")]
    Event(UnsupportedEvent),
    #[error("{0}")]
    Data(String),
}

fn data(message: impl Into<String>) -> StartupWorldError {
    StartupWorldError::Data(message.into())
}

fn map_xml(blob: &Blob) -> Result<Document<'_>, StartupWorldError> {
    let text = std::str::from_utf8(blob.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
    Document::parse(text.trim_start_matches('\u{feff}'))
        .map_err(|error| StormMapFormatError::Xml(error.to_string()).into())
}

fn fixed(text: &str) -> Result<i32, StartupWorldError> {
    parse_fixed(text).ok_or_else(|| data(format!("invalid startup coordinate {text:?}")))
}

fn point(node: Node<'_, '_>) -> Result<[i32; 3], StartupWorldError> {
    let mut values = node
        .attribute("Position")
        .ok_or_else(|| data("map object needs Position"))?
        .split(',');
    let (Some(x), Some(y), Some(z), None) =
        (values.next(), values.next(), values.next(), values.next())
    else {
        return Err(data("map object position needs three components"));
    };
    Ok([fixed(x)?, fixed(y)?, fixed(z)?])
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct MapPoint {
    pub position: [i32; 3],
    pub facing: i32,
}

fn map_point(node: Node<'_, '_>) -> Result<MapPoint, StartupWorldError> {
    // XML radians are rounded to 20.12. The Q16 reciprocal of a full turn is 10430.
    let radians = fixed(node.attribute("Rotation").unwrap_or("0"))?;
    let turn = ((i64::from(radians) * 10_430) >> 13) as u32;
    Ok(MapPoint {
        position: point(node)?,
        facing: norm(turn) as i32,
    })
}

/// An `ObjectDoodad` of the map's `Objects`, with what the doodad entries of `0xb66970` read: the position
/// (`+0xc`), the rotation in 20.12 radians (`+0x18`), the flag bits (`+0x28`, names in the object attribute table
/// `0x2f70a50`, `UnitNoCreate` = bit 0 ... `IsUseable` = bit 14), the `BoostexCliffLevel` byte (`+0x8a4`, the
/// engine's spelling) and the `Footprint` override (`+0x8a8`).
#[derive(Clone, Debug)]
struct MapDoodad {
    id: Option<u64>,
    doodad_type: String,
    position: [i32; 3],
    rotation: i32,
    flags: u32,
    boosted_cliff_level: u8,
    footprint: Option<String>,
}

/// The object flag names of the attribute table `0x2f70a50` (entries 108..=122), by bit.
const MAP_OBJECT_FLAGS: [&str; 15] = [
    "UnitNoCreate",
    "PointHidden",
    "HeightOffset",
    "HeightAbsolute",
    "UnitHidden",
    "ForcePlacement",
    "DeferModelLoad",
    "CameraLockSource",
    "NoDoodadFootprint",
    "CameraHidden",
    "NoSoundEmitters",
    "DisableNoFlyZone",
    "ForceOcclusionHide",
    "SoundFogVisible",
    "IsUseable",
];

fn map_doodad(node: Node<'_, '_>) -> Result<MapDoodad, StartupWorldError> {
    let doodad_type = node.attribute("Type").ok_or_else(|| data("map doodad needs a Type"))?;
    let mut flags = 0u32;
    for flag in node.children().filter(|child| child.has_tag_name("Flag")) {
        let name = flag.attribute("Index").ok_or_else(|| data("map doodad flag needs an Index"))?;
        let bit = MAP_OBJECT_FLAGS
            .iter()
            .position(|known| *known == name)
            .ok_or_else(|| data(format!("unknown map object flag {name:?}")))?;
        if flag.attribute("Value") != Some("0") {
            flags |= 1 << bit;
        }
    }
    let boosted_cliff_level = match node.attribute("BoostexCliffLevel") {
        Some(value) => value.parse().map_err(|_| data(format!("invalid BoostexCliffLevel {value:?}")))?,
        None => 0,
    };
    Ok(MapDoodad {
        id: node.attribute("Id").and_then(|id| id.parse().ok()),
        doodad_type: doodad_type.to_owned(),
        position: point(node)?,
        rotation: fixed(node.attribute("Rotation").unwrap_or("0"))?,
        flags,
        boosted_cliff_level,
        footprint: node.attribute("Footprint").filter(|link| !link.is_empty()).map(str::to_owned),
    })
}

type MapObjects = (Vec<StartupUnit>, BTreeMap<u64, MapPoint>, Vec<MapDoodad>, Vec<[i32; 2]>);

fn map_objects(objects: &Blob, names: &mut BTreeMap<u64, String>) -> Result<MapObjects, StartupWorldError> {
    let document = map_xml(objects)?;
    let mut placed = Vec::new();
    let mut points = BTreeMap::new();
    let mut doodads = Vec::new();
    let mut seeds = Vec::new();
    let mut ids = BTreeSet::new();
    for node in document.root_element().children().filter(Node::is_element) {
        let kind = node.tag_name().name();
        if kind == "ObjectDoodad" {
            doodads.push(map_doodad(node)?);
            continue;
        }
        // Point type 2 of the enum at 0x2b87c10 (Normal, StartLoc, BlockPathing, SoundEmitter, ThreeD, NoFlyZone).
        if kind == "ObjectPoint" && node.attribute("Type") == Some("BlockPathing") {
            let [x, y, _] = point(node)?;
            seeds.push([x, y]);
        }
        if !matches!(kind, "ObjectUnit" | "ObjectPoint") {
            continue;
        }
        let id = node
            .attribute("Id")
            .and_then(|id| id.parse().ok())
            .ok_or_else(|| data("map object needs a numeric Id"))?;
        if !ids.insert(id) {
            return Err(data(format!("duplicate map object Id {id}")));
        }
        if kind == "ObjectPoint" {
            if let Some(name) = node.attribute("Name").filter(|name| !name.is_empty()) {
                names.insert(id, name.to_owned());
            }
            points.insert(id, map_point(node)?);
            continue;
        }
        if node.children().any(|flag| {
            flag.has_tag_name("Flag")
                && flag.attribute("Index").is_some_and(|name| {
                    ["NoCreate", "NotCreated", "NotCreatedInGame"]
                        .iter()
                        .any(|flag| flag.eq_ignore_ascii_case(name))
                })
                && flag.attribute("Value") != Some("0")
        }) {
            continue;
        }
        let player = node
            .attribute("Player")
            .unwrap_or("0")
            .parse()
            .map_err(|_| data(format!("invalid owner of map object {id}")))?;
        let unit_type = node
            .attribute("UnitType")
            .ok_or_else(|| data(format!("missing UnitType of object {id}")))?;
        let placement = map_point(node)?;
        placed.push(StartupUnit {
            unit_type: unit_type.into(),
            player,
            source_id: id,
            position: placement.position,
            facing: placement.facing,
            catalog_vitals: UnitCatalogVitals::default(),
            catalog_fidget: UnitFidget::default(),
            footprint: node.attribute("Footprint").filter(|link| !link.is_empty()).map(str::to_owned),
        });
    }
    placed.sort_unstable_by_key(|unit| unit.source_id);
    Ok((placed, points, doodads, seeds))
}

struct StartupCatalog {
    class: &'static str,
    records: BTreeMap<Arc<str>, Vec<CatalogRecord>>,
    /// Records per id from the base data stage (the layers before the
    /// game's dependency mods and map). 0x97d7f0 validates each stage's
    /// entries separately (0x9a3a40 filters entries by owner `+0x18`).
    base: BTreeMap<Arc<str>, usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CatalogStage {
    Base,
    Game,
}

impl StartupCatalog {
    fn new(class: &'static str, layers: impl IntoIterator<Item = Arc<[CatalogRecord]>>) -> Self {
        Self::staged(class, layers, usize::MAX)
    }

    fn staged(
        class: &'static str,
        layers: impl IntoIterator<Item = Arc<[CatalogRecord]>>,
        base_layers: usize,
    ) -> Self {
        let mut records: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut base = BTreeMap::new();
        for (index, layer) in layers.into_iter().enumerate() {
            for record in layer.iter().filter(|record| record.class.as_ref() == class) {
                let entry = records.entry(record.id.clone()).or_default();
                entry.push(record.clone());
                if index < base_layers {
                    base.insert(record.id.clone(), entry.len());
                }
            }
        }
        Self {
            class,
            records,
            base,
        }
    }

    /// Whether a game stage layer of this id's own entry authors `field`.
    fn game_authors(&self, id: &str, field: &str) -> bool {
        let base = self.base.get(id).copied().unwrap_or(0);
        self.records.get(id).is_some_and(|records| {
            records[base..]
                .iter()
                .any(|record| scalar(record, field).is_some())
        })
    }

    /// Whether a game stage layer authors this id's own entry.
    fn game_overrides(&self, id: &str) -> bool {
        self.records.get(id).map_or(0, Vec::len) > self.base.get(id).copied().unwrap_or(0)
    }

    /// The id's records and its parents', latest layer first.
    fn chain(&self, id: &str) -> Result<Vec<&CatalogRecord>, StartupWorldError> {
        let mut out = Vec::new();
        let mut id = self
            .records
            .get_key_value(id)
            .ok_or_else(|| data(format!("missing {} {id}", self.class)))?
            .0
            .as_ref();
        let mut visited = BTreeSet::new();
        while visited.insert(id) {
            let records = self.records.get(id).map(Vec::as_slice).unwrap_or_default();
            out.extend(records.iter().rev());
            match records
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())
                .filter(|parent| !parent.is_empty())
            {
                Some(parent) => id = parent,
                None => return Ok(out),
            }
        }
        Err(data(format!("catalog parent cycle for {id}")))
    }

    fn lookup<'a>(
        &'a self,
        unit: &str,
        find: impl Fn(&'a CatalogRecord) -> Option<&'a str>,
    ) -> Result<Option<&'a str>, StartupWorldError> {
        self.lookup_at(CatalogStage::Game, unit, find)
    }

    fn lookup_at<'a>(
        &'a self,
        stage: CatalogStage,
        unit: &str,
        find: impl Fn(&'a CatalogRecord) -> Option<&'a str>,
    ) -> Result<Option<&'a str>, StartupWorldError> {
        let stage_records = |id: &str| {
            self.records.get(id).map(|records| match stage {
                CatalogStage::Game => records.as_slice(),
                CatalogStage::Base => &records[..self.base.get(id).copied().unwrap_or(0)],
            })
        };
        let default = format!("__default__:{}", self.class);
        let mut id = self
            .records
            .get_key_value(unit)
            .ok_or_else(|| data(format!("missing {} {unit}", self.class)))?
            .0
            .as_ref();
        let mut visited = BTreeSet::new();
        while visited.insert(id) {
            let records = stage_records(id);
            if let Some(value) = records.into_iter().flatten().rev().find_map(&find) {
                return Ok(Some(value));
            }
            let parent = records
                .into_iter()
                .flatten()
                .rev()
                .find_map(|record| record.parent.as_deref())
                .filter(|parent| !parent.is_empty());
            match parent {
                Some(parent) => id = parent,
                None if id != default => id = &default,
                None => return Ok(None),
            }
        }
        Err(data(format!("catalog parent cycle for {unit}")))
    }

    fn read<T>(
        &self,
        id: &str,
        path: &str,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> Result<Option<T>, StartupWorldError> {
        let value = self.lookup(id, |record| {
            scalar(record, path).or_else(|| {
                let (parent, name) = path.rsplit_once('.')?;
                attribute(record, parent, name)
            })
        })?;
        value
            .map(|value| {
                parse(value).ok_or_else(|| data(format!("invalid {path} for {id}: {value:?}")))
            })
            .transpose()
    }
}

/// The parent record class of `class` (`catalog_struct_generated::RECORD_PARENTS`, from the schema).
fn record_parent_class(class: &str) -> Option<&'static str> {
    let parents = catalog_struct_generated::RECORD_PARENTS;
    parents.binary_search_by(|&(child, _)| child.cmp(class)).ok().map(|index| parents[index].1)
}

fn scalar<'a>(record: &'a CatalogRecord, name: &str) -> Option<&'a str> {
    record
        .fields
        .iter()
        .rev()
        .find(|(key, _)| key.as_ref() == name)
        .map(|(_, value)| value.as_ref())
}

fn attribute<'a>(record: &'a CatalogRecord, path: &str, name: &str) -> Option<&'a str> {
    record
        .nodes
        .iter()
        .rev()
        .filter(|node| node.path.as_ref() == path)
        .flat_map(|node| node.attributes.iter())
        .find(|(key, _)| key.as_ref() == name)
        .map(|(_, value)| value.as_ref())
}

#[derive(Default)]
struct ScriptCatalog {
    records: BTreeMap<String, BTreeMap<Arc<str>, Vec<CatalogRecord>>>,
    entry_order: BTreeMap<String, Vec<Arc<str>>>,
    /// [wave 11, 2026-12-08] The engine's link order per catalog (see [`ScriptCatalog::script_entries`]).
    link_order: Option<catalog_link_order::CatalogLinkOrder>,
    /// [`ScriptCatalog::script_entries`] by catalog index, built on first use.
    script_entries: std::sync::Mutex<BTreeMap<u32, Arc<[Arc<str>]>>>,
    /// Anonymous top-level `<S*>` structure defaults, by structure class, in layer order, each with the record
    /// families of its catalog file: a structure default holds only in the catalog it is declared in (the core
    /// `AbilData.xml` `<SMarker>` sets `MatchFlags[Link]` / `MismatchFlags[Id]` for abilities; an effect's marker
    /// keeps its own flags: `RexxarMishaFocusTargetOff` (`MatchFlags` Id, CasterPlayer) gives the engine record
    /// `0xb6e690` the flags 5 / 0, and no effect run before loop 754 of the eternal reference makes a record).
    struct_defaults: BTreeMap<Arc<str>, Vec<(BTreeSet<String>, CatalogRecord)>>,
    /// Per-entry layers with `##id##` replaced by the entry id, built on first use.
    expanded: BTreeMap<String, BTreeMap<Arc<str>, std::sync::OnceLock<Vec<CatalogRecord>>>>,
}

/// Whether a catalog layer carries a `##name##` token anywhere in its values.
fn mentions_entry_token(record: &CatalogRecord) -> bool {
    record
        .fields
        .iter()
        .any(|(_, value)| value.contains("##"))
        || record.nodes.iter().any(|node| {
            node.attributes
                .iter()
                .any(|(_, value)| value.contains("##"))
        })
}

/// A copy of `record` with every token of the entry replaced: `##id##` by its id and, [wave 11, 2026-12-08],
/// `##name##` by the value of the entry's record attribute `name` (`heroid="AI"`; `catalog_link_order::tokens`).
fn expand_entry_token(record: &CatalogRecord, tokens: &[(String, String)]) -> CatalogRecord {
    let swap = |value: &Arc<str>| -> Arc<str> {
        if value.contains("##") {
            Arc::from(catalog_link_order::substitute(value, tokens))
        } else {
            value.clone()
        }
    };
    CatalogRecord {
        fields: record
            .fields
            .iter()
            .map(|(key, value)| (key.clone(), swap(value)))
            .collect(),
        nodes: record
            .nodes
            .iter()
            .map(|node| crate::stormmap::CatalogNode {
                path: node.path.clone(),
                parent: node.parent,
                attributes: node
                    .attributes
                    .iter()
                    .map(|(key, value)| (key.clone(), swap(value)))
                    .collect(),
            })
            .collect(),
        ..record.clone()
    }
}

struct SimpleBuff {
    duration: i32,
    minimum: i32,
    maximum: i32,
    stack_limit: u32,
    caster_stack_limit: u32,
    permanent: bool,
    enabled_while_dead: bool,
    share_sight: bool,
    move_speed_factor: i32,
    basic_damage_fraction: i32,
    basic_damage_scaled: i32,
    heal_dealt_additive: [i32; 3],
    ability_damage_fraction: i32,
    sort_index: i32,
    categories: BTreeMap<String, bool>,
    state_flags: BTreeMap<String, bool>,
    initial_effect: Option<String>,
    refresh_effect: Option<String>,
    enable_effect: Option<String>,
    disable_effect: Option<String>,
    cancel_effect: Option<String>,
    final_effect: Option<String>,
    expire_effect: Option<String>,
    period: i32,
    period_limit: u32,
    periodic_effect: Option<String>,
    remove_validators: Vec<String>,
    disable_validators: Vec<String>,
    /// `BuffFlags` (`+0x200`) as bits of `BUFF_FLAG_NAMES`.
    buff_flags: u32,
    /// The buff has a `DamageResponse`: it only acts when the unit takes damage, which no ported path deals.
    damage_response: bool,
    /// `DamageResponse.ModifyLimit` (`+0x1720`), `ModifyLimitVitalMaxFractionArray` (`+0x1724`) and
    /// `SuppressModifyLimitOnCreation` (`+0x1757`): the stack shield of `0xa3f500` and whether it starts used up.
    shield: (i32, [i32; 3], bool),
    /// The buff has a `Modification.DeathResponse` (record `+0x1470`). No start, refresh, update or end path
    /// reads it (`0xc157f0`, `0xc1adf0`, `0xc19650`, `0xc1bef0`, `0xc1b620`, `0xc19bd0`, `0xc1c7a0`,
    /// `0xc1bb60`); only the behavior event handlers do: event 10 in `0xc161d0` (`0xc165b7` → `0xa9b3a0`) and
    /// `0xa990f0`, and `0xc15e90` → `0xa98980` (`Effect` `+0x1500`).
    death_response: bool,
    /// The record authors `ArmorModification` (`SBehaviorArmorMod`, schema `0x18a0`). See the parser arm.
    armor_modification: bool,
    /// `Modification.AbilLinkDisableArray` (record `+0xb78`): the modification switch `0xa97740` passes it to
    /// `0xa9c240`, which for each link calls `0xaa59a0` on the unit's abilities (`+0x140`): an ability with
    /// that id is disabled (`0xaa5aab`), otherwise a counter per link in the container's map `+0x20` is
    /// raised (lowered when the modification is removed).
    ability_link_disables: Vec<String>,
    ability_link_enables: Vec<String>,
    /// `Modification.AbilClassDisableArray` / `AbilClassEnableArray` (`SModification` bit masks of
    /// `EClassIdCAbil`, record `+0xb3b`/`+0xb38` etc.): `0xa9c240` calls `0xb12ef0` / `0xb13090` on every
    /// ability of the unit with exactly that class.
    ability_class_disables: Vec<String>,
    ability_class_enables: Vec<String>,
    /// `SModification` vital max / regen overrides (`0xa9a9e0`), parsed eagerly from `CBehaviorBuff`.
    vital_modifications: unit_pool::VitalModifications,
    /// Authored fields this port does not evaluate yet (`path` or `path[index]`), in record order.
    unevaluated: Vec<String>,
}

/// `STokenEvent` (`0x4418e0` -> `0x609290`, `0xc38f40`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TokenEvent {
    pub event_id: String,
    pub effect: Option<String>,
    pub valid_min: i32,
    pub valid_max: i32,
    /// A queued event's item (`0xc3aa50`): `+0xc` the new value, `+0x10` the one before, `+0x14` the context unit.
    pub queued: [i32; 2],
    pub context: u32,
}

/// `STokenConditionalEvent` (`0x441970` -> `0x609230`, `0xc39ed0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TokenConditionalEvent {
    pub compare: String,
    pub compare_value: i32,
    pub event: TokenEvent,
}

/// `STokenDeltaEvent` (`0x441a00` -> `0x609260`, `0xc39ed0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TokenDeltaEvent {
    pub delta: i32,
    pub only_increase: bool,
    pub only_decrease: bool,
    pub fire_for_each_delta: bool,
    pub event: TokenEvent,
}

/// Parsed `CBehaviorTokenCounter` catalog record (`0x441cc0` -> `0x607770` + `0x607890`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TokenCounterSpec {
    pub token_id: String,
    pub min: i32,
    pub max: i32,
    pub init: i32,
    pub categories: BTreeMap<String, bool>,
    pub init_events: Vec<TokenEvent>,
    pub terminate_events: Vec<TokenEvent>,
    pub increase_events: Vec<TokenEvent>,
    pub decrease_events: Vec<TokenEvent>,
    pub at_max_events: Vec<TokenEvent>,
    pub at_min_events: Vec<TokenEvent>,
    pub conditional_events: Vec<TokenConditionalEvent>,
    pub delta_events: Vec<TokenDeltaEvent>,
}

impl TokenCounterSpec {
    /// Initial count clamped by `0xc39720` (`Start`): `min`, or `init` clamped down to `max` when `min <= init`.
    pub(super) fn initial_value(&self) -> i32 {
        let mut value = self.min;
        if value <= self.init {
            value = self.init;
            if self.max < self.init {
                value = self.max;
            }
        }
        value
    }
}

/// `BuffFlags` bit order: the `c_behaviorBuff*` constants of the image (`0x26c5xxx`), which the code tests by
/// the same bits (0xc1bef0: 5 under construction, 6 shield exhausted; 0xc1c7a0: 8; 0xc157f0: 10).
const BUFF_FLAG_NAMES: [&str; 13] = [
    "Channeled",
    "Channeling",
    "Countdown",
    "Crit",
    "Extend",
    "DisableWhileUnderConstruction",
    "RemoveDamageResponseExhausted",
    "RefreshStack",
    "UpdateDurationWhileDisabled",
    "IgnoreCaster",
    "DurationRepresentsUnitLifetime",
    "RefreshPeriod",
    "RefreshPeriodCount",
];
/// RefreshStack (0xc198a0), UpdateDurationWhileDisabled (0xc1ca2b).
const BUFF_FLAGS_PORTED: u32 = 1 | (1 << 7) | (1 << 8) | (1 << 11);

/// The root of `class` in the engine's record class hierarchy (`RECORD_PARENTS`); the class itself when it has no
/// recorded parent.
/// The families a structure default record holds in when its merged catalog names its file's record class
/// (`scope`, see `stormreplay-startup`'s installed metadata); `None` when the record's own layer is its file.
fn scope_families(record: &CatalogRecord) -> Option<BTreeSet<String>> {
    let root = record.nodes.first().filter(|node| node.path.is_empty())?;
    let (_, class) = root.attributes.iter().find(|(name, _)| name.as_ref() == "scope")?;
    Some(script_record_family(class).into_iter().collect())
}

/// The record family of catalog class `class` (lower case).
fn script_record_family(class: &str) -> Option<String> {
    // The importer's broad "requirement" group contains two distinct link spaces.
    // 0xa64ff0 looks up NodeArray links in CRequirementNode, not CRequirement.
    (record_root_class(class) == "CRequirementNode")
        .then_some("requirementnode")
        .or_else(|| retail_gameplay_family_for_class(class))
        .or_else(|| class.starts_with("CReward").then_some("Reward"))
        // Other classes belong to the family of their root class in the engine's record hierarchy
        // (`CGoalBeacon` -> `CGoal` -> "goal").
        .or_else(|| record_root_class(class).strip_prefix('C'))
        .map(str::to_ascii_lowercase)
}

fn record_root_class(class: &str) -> &str {
    let mut class = class;
    while let Ok(index) = catalog_struct_generated::RECORD_PARENTS.binary_search_by(|(child, _)| (*child).cmp(class)) {
        class = catalog_struct_generated::RECORD_PARENTS[index].1;
    }
    class
}

fn script_catalog_family(family: &str) -> String {
    let family = family.to_ascii_lowercase();
    if family == "abil" {
        "ability".into()
    } else {
        family
    }
}

impl ScriptCatalog {
    fn contains(&self, family: &str, id: &str) -> Option<bool> {
        self.records
            .get(&script_catalog_family(family))
            .map(|records| records.contains_key(id))
    }

    fn new(layers: &[Arc<[CatalogRecord]>]) -> Self {
        let mut catalog = Self::default();
        for layer in layers {
            let families: BTreeSet<String> = layer
                .iter()
                .filter(|record| !record.id.starts_with("__struct_default__:"))
                .filter_map(|record| script_record_family(&record.class))
                .collect();
            for record in layer.iter() {
                let class = &record.class;
                if record.id.starts_with("__struct_default__:") {
                    catalog
                        .struct_defaults
                        .entry(class.clone())
                        .or_default()
                        .push((scope_families(record).unwrap_or_else(|| families.clone()), record.clone()));
                    continue;
                }
                let Some(family) = script_record_family(class) else {
                    continue;
                };
                let entries = catalog
                    .records
                    .entry(family.clone())
                    .or_default()
                    .entry(record.id.clone())
                    .or_default();
                if entries.is_empty() {
                    catalog
                        .entry_order
                        .entry(family)
                        .or_default()
                        .push(record.id.clone());
                }
                if !entries
                    .iter()
                    .any(|entry| entry.class == record.class && entry.nodes == record.nodes)
                {
                    entries.push(record.clone());
                }
            }
        }
        catalog.expanded = catalog
            .records
            .iter()
            .map(|(family, entries)| {
                (
                    family.clone(),
                    entries
                        .keys()
                        .map(|id| (id.clone(), std::sync::OnceLock::new()))
                        .collect(),
                )
            })
            .collect();
        for (family, ids) in &mut catalog.entry_order {
            ids.retain(|id| {
                !catalog.records[family][id]
                    .iter()
                    .rev()
                    .find_map(|record| record.nodes.first()?.attribute("default"))
                    .is_some_and(|default| default == "1")
            });
        }
        catalog
    }

    /// The index of `id` in its catalog; `None` for no id, or one the catalog does not have.
    fn link(&self, family: &str, id: &str) -> Option<u16> {
        u16::try_from(self.link_order.as_ref()?.probe_index(family, id)?).ok()
    }

    /// [wave 11, 2026-12-08] The entries `CatalogEntryGet` lists for catalog `index` (`0x20830c0`): the catalog's
    /// links in index order, without links that have no record and records with the default bit (record byte 0
    /// bit 0, `default="1"`). Refused when the link order was not derived.
    fn script_entries(&self, index: u32, family: &str) -> Result<Arc<[Arc<str>]>, String> {
        if let Some(entries) = self.script_entries.lock().map_err(|_| "entry cache poisoned")?.get(&index) {
            return Ok(entries.clone());
        }
        let order = self
            .link_order
            .as_ref()
            .ok_or("catalog link order of the installed mods is not loaded (--install-metadata)")?;
        let links = order.links(index)?;
        let Some(records) = self.records.get(&script_catalog_family(family)) else {
            return Err(format!("catalog family {family} has no loaded XML"));
        };
        let entries: Arc<[Arc<str>]> = links
            .iter()
            .filter(|id| {
                records.get(*id).is_some_and(|layers| {
                    !layers
                        .iter()
                        .rev()
                        .find_map(|record| record.nodes.first()?.attribute("default"))
                        .is_some_and(|default| default == "1")
                })
            })
            .cloned()
            .collect();
        self.script_entries
            .lock()
            .map_err(|_| "entry cache poisoned")?
            .insert(index, entries.clone());
        Ok(entries)
    }

    /// [wave 11, 2026-12-08] `value` of entry `family/id` with the entry's tokens replaced (`##id##`, and
    /// `##name##` by its record attribute `name`).
    pub(super) fn substitute_tokens(&self, family: &str, id: &str, value: &str) -> String {
        if !value.contains("##") {
            return value.to_owned();
        }
        let tokens = match &self.link_order {
            Some(order) => order.tokens(family, id),
            None => vec![("id".to_owned(), id.to_owned())],
        };
        catalog_link_order::substitute(value, &tokens)
    }

    fn entries(&self, family: &str) -> Option<&[Arc<str>]> {
        self.entry_order
            .get(&script_catalog_family(family))
            .map(Vec::as_slice)
    }

    fn get(&self, family: &str, id: &str, path: &str) -> Result<&str, String> {
        let first = path.split('.').next().unwrap_or_default();
        if numbered_item(first).is_some() {
            let (class, layers) = self.record_layers(family, id)?;
            let (scopes, tail) = Self::indexed_scopes(&layers, path)?;
            if let Some(value) = scopes
                .iter()
                .rev()
                .find_map(|&(record, parent)| script_field_at(record, parent, tail))
            {
                return Ok(value);
            }
            if !scopes.is_empty()
                && class == "CBehaviorVeterancy"
                && first.starts_with("VeterancyLevelArray[")
                && tail == "MinVeterancyXP"
            {
                return Ok("0"); // SBehaviorVeterancyLevel's zero-initialized fixed field.
            }
            if !scopes.is_empty() && class == "CConfig" && first.starts_with("MountArray[") {
                // SHeroMount constructor 0x61b060.
                match tail {
                    "ModelScale" => return Ok("1"),
                    "WalkAnimMoveSpeed" => return Ok("3.5"),
                    "HeroPoseAnimGroup" => return Ok(""),
                    _ => {}
                }
            }
            if matches!(numbered_item(first), Some(("RequiredRewardArray", _))) && tail.is_empty() {
                return Ok("");
            }
            if !scopes.is_empty() {
                if let Some(value) = self
                    .structure_default(class, path)
                    .or_else(|| self.constructor_default(class, path))
                {
                    return Ok(value);
                }
            } else if tail.is_empty() {
                if let Some((field, index)) = numbered_item(first) {
                    if let Some(value) = fixed_array_default(class, field, index) {
                        return Ok(value);
                    }
                }
            }
            return Err(format!("catalog field {family}/{id}/{path} is missing"));
        }
        let records = self
            .records
            .get(&script_catalog_family(family))
            .ok_or_else(|| format!("catalog family {family} has no loaded XML"))?;
        let mut current = id;
        let mut visited = BTreeSet::new();
        let mut defaults = None;
        while let Some(layers) = records.get(current) {
            if !visited.insert(current) {
                return Err(format!("catalog parent cycle in {family}/{id}"));
            }
            if let Some(value) = layers
                .iter()
                .rev()
                .find_map(|record| script_field(record, path))
            {
                return Ok(value);
            }
            if let Some(record) = layers.last() {
                defaults.get_or_insert(record.class.as_ref());
            }
            let Some(parent) = layers
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())
                .filter(|parent| !parent.is_empty())
                // The core UI template supplies fields omitted by a mod's Dflt entry.
                .or_else(|| {
                    (family.eq_ignore_ascii_case("gameui")
                        && current == "Dflt"
                        && records.contains_key("CoreDflt"))
                    .then_some("CoreDflt")
                })
            else {
                break;
            };
            if !records.contains_key(parent) {
                return Err(format!(
                    "catalog parent {family}/{parent} of {id} is missing"
                ));
            }
            current = parent;
        }
        if let Some(class) = defaults {
            // The class defaults of the record's class, then of each record class above it (see `record_layers`).
            let mut ancestor = Some(class);
            while let Some(current) = ancestor {
                if let Some(value) = records
                    .get(format!("__default__:{current}").as_str())
                    .into_iter()
                    .flatten()
                    .rev()
                    .find_map(|record| script_field(record, path))
                {
                    return Ok(value);
                }
                ancestor = record_parent_class(current);
            }
            if let Some(value) = self.structure_default(class, path).or_else(|| self.constructor_default(class, path)) {
                return Ok(value);
            }
        }
        Err(format!("catalog field {family}/{id}/{path} is missing"))
    }

    /// [wave 12, 2026-12-09] The set bits of behavior `id`'s `BehaviorCategories` mask (catalog entry `+0x160`, read
    /// by `0xadd000`), lowest first: every `EBehaviorCategory` enumerator, through the record's parents and the
    /// flag-array defaults; a value other than 0 / 1 or a missing one is an error.
    pub(super) fn behavior_category_bits(&self, id: &str) -> Result<Vec<u8>, String> {
        let start = catalog_index_enums_generated::ENUM_ENTRIES.partition_point(|&(e, _, _)| e < "EBehaviorCategory");
        let mut bits = Vec::new();
        for &(_, value, name) in catalog_index_enums_generated::ENUM_ENTRIES[start..]
            .iter()
            .take_while(|&&(e, _, _)| e == "EBehaviorCategory")
            .filter(|&&(_, value, _)| value >= 0)
        {
            let bit = u8::try_from(value).ok().filter(|bit| *bit < 64).ok_or_else(|| {
                format!("EBehaviorCategory {name} = {value} is outside the 64-bit mask")
            })?;
            match self.get("behavior", id, &format!("BehaviorCategories[{name}]"))? {
                "0" => {}
                "1" => bits.push(bit),
                other => return Err(format!("behavior {id} BehaviorCategories[{name}] = {other:?}")),
            }
        }
        Ok(bits)
    }

    /// Constructor default for `family/id/path` from `catalog_defaults_generated` (handlers[0] symbolic
    /// execution over `entry + 0x90` and `[[entry + 0x70] + 0x80]`).
    pub(super) fn catalog_default(&self, family: &str, id: &str, path: &str) -> Option<&'static str> {
        let (class, _) = self.record_layers(family, id).ok()?;
        self.constructor_default(class, path)
    }

    /// Converts `value` to an integer for `family/id/path` following `CatalogFieldValueGetAsInt`
    /// (`0x20843d0`): if the schema field has an enum type, look up `value` in its `0x1601d00` enum
    /// table (`catalog_index_enums_generated::FIELD_VALUE_ENUMS`); otherwise (or for already-numeric
    /// defaults), parse as a signed integer (`0x28a930`).
    pub(super) fn field_int(&self, family: &str, id: &str, path: &str, value: &str) -> Option<i32> {
        if let Some(enum_name) = self.field_value_enum(family, id, path) {
            if let Some(int_value) = catalog_enum_int(enum_name, value) {
                return Some(int_value);
            }
        }
        value.parse().ok()
    }

    fn field_value_enum(&self, family: &str, id: &str, path: &str) -> Option<&'static str> {
        let (mut owner, _) = self.record_layers(family, id).ok()?;
        let mut rest = path;
        while let Some((head, tail)) = rest.split_once('.') {
            let field = head.split_once('[').map_or(head, |(name, _)| name);
            owner = catalog_field_type(owner, field)?;
            rest = tail;
        }
        let field = rest.split_once('[').map_or(rest, |(name, _)| name);
        catalog_field_value_enum(owner, field)
    }

    /// Constructor default for `(class, path)` extracted from Base98785 `handlers[0]` constructors.
    fn constructor_default(&self, class: &str, path: &str) -> Option<&'static str> {
        let mut owner = class;
        let mut rest = path;
        while let Some((head, tail)) = rest.split_once('.') {
            let field = head.split_once('[').map_or(head, |(name, _)| name);
            owner = catalog_field_type(owner, field)?;
            rest = tail;
        }
        if let Some((field, index_part)) = rest.split_once('[') {
            let index_str = index_part.strip_suffix(']')?;
            let index = index_str.parse::<u32>().ok().or_else(|| {
                let enum_name = catalog_field_index_enum(owner, field)?;
                catalog_enum_value(enum_name, index_str)
            })?;
            if let Some(bit_value) = flag_array_default(owner, field, index) {
                return Some(bit_value);
            }
            return fixed_array_default(owner, field, index);
        }
        if let Ok(index) = catalog_defaults_generated::STRUCT_FIELD_DEFAULTS
            .binary_search_by(|&(s, f, _)| (s, f).cmp(&(owner, rest)))
        {
            return Some(catalog_defaults_generated::STRUCT_FIELD_DEFAULTS[index].2);
        }
        // The generated defaults skip CActorModel because its constructor
        // calls through the actor base. 0x36fb34 -> 0x60b6c0 initializes
        // all three CScaleVector components to 1.0 (uniform scale).
        if (owner, rest) == ("CActorModel", "Scale") {
            return Some("1");
        }
        catalog_defaults_generated::CONSTRUCTED_RECORDS
            .binary_search(&owner)
            .ok()?;
        let mut current = owner;
        loop {
            if let Ok(index) = catalog_defaults_generated::RECORD_FIELD_DEFAULTS
                .binary_search_by(|&(c, f, _)| (c, f).cmp(&(current, rest)))
            {
                return catalog_defaults_generated::RECORD_FIELD_DEFAULTS[index].2;
            }
            let parent_index = catalog_struct_generated::RECORD_PARENTS
                .binary_search_by(|&(entry, _)| entry.cmp(current))
                .ok()?;
            current = catalog_struct_generated::RECORD_PARENTS[parent_index].1;
        }
    }

    /// The value a catalog field holds when no record layer authors it.
    ///
    /// The engine builds a record's data with its class constructor (record
    /// handler 0 calls it on `entry + 0x90`), and every dynamic-array element
    /// with the element structure's constructor; the XML structure default
    /// (`<SCost>` at catalog root) is applied over each structure, an outer
    /// structure's default after the defaults of the structures it contains.
    /// Field types and constructor values are generated from the Base98785
    /// schema and image (`catalog_struct_generated`), so `Cost.Charge.Link` of a
    /// `CAbilEffect` resolves through `SCost` and then `SCharge`.
    fn structure_default(&self, class: &str, path: &str) -> Option<&str> {
        use catalog_struct_generated::{
            CONSTRUCTED_RECORDS, CONSTRUCTOR_DEFAULTS, RECORD_CONSTRUCTOR_DEFAULTS, RECORD_PARENTS,
            STRUCT_FIELDS,
        };
        fn field_type(owner: &str, name: &str) -> Option<&'static str> {
            let name = name.split_once('[').map_or(name, |(name, _)| name);
            STRUCT_FIELDS
                .binary_search_by(|&(o, n, _)| (o, n).cmp(&(owner, name)))
                .ok()
                .map(|index| STRUCT_FIELDS[index].2)
        }
        fn parent(record: &str) -> Option<&'static str> {
            RECORD_PARENTS
                .binary_search_by(|&(entry, _)| entry.cmp(record))
                .ok()
                .map(|index| RECORD_PARENTS[index].1)
        }
        let strip = |path: &str| -> String {
            path.split('.')
                .map(|step| step.split_once('[').map_or(step, |(name, _)| name))
                .collect::<Vec<_>>()
                .join(".")
        };
        let indexed = |path: &str| path.contains('[');
        if let Some((first, rest)) = path.split_once('.') {
            let mut owner = class;
            let mut kind = loop {
                if let Some(kind) = field_type(owner, first) {
                    break kind;
                }
                owner = parent(owner)?;
            };
            let outer = kind;
            let mut rest = rest;
            let outer_path = rest;
            let family = script_record_family(class);
            loop {
                if let Some(value) = self
                    .struct_defaults
                    .get(kind)
                    .into_iter()
                    .flatten()
                    .rev()
                    .filter(|(families, _)| family.as_ref().is_some_and(|family| families.contains(family)))
                    .find_map(|(_, record)| script_field(record, rest))
                {
                    return Some(value);
                }
                let Some((step, tail)) = rest.split_once('.') else {
                    break;
                };
                let Some(inner) = field_type(kind, step) else {
                    break;
                };
                kind = inner;
                rest = tail;
            }
            if indexed(first) {
                // A dynamic-array element: its structure's constructor built it, as it built every element of a
                // nested dynamic array (`LevelScalingArray[6].Modifications[0].Value`: SHeroLevelModification).
                let mut element = outer;
                let mut rest = outer_path;
                while let Some((step, tail)) = rest.split_once('.').filter(|(step, _)| indexed(step)) {
                    element = field_type(element, step)?;
                    rest = tail;
                }
                if indexed(rest) {
                    return None;
                }
                let leaf = strip(rest);
                return CONSTRUCTOR_DEFAULTS
                    .binary_search_by(|&(s, p, _)| (s, p).cmp(&(element, leaf.as_str())))
                    .ok()
                    .map(|index| CONSTRUCTOR_DEFAULTS[index].2);
            }
        }
        if indexed(path) {
            return None;
        }
        // The record class constructor; the table stores differences from the parent class.
        CONSTRUCTED_RECORDS.binary_search(&class).ok()?;
        let leaf = strip(path);
        let mut owner = class;
        loop {
            if let Ok(index) = RECORD_CONSTRUCTOR_DEFAULTS
                .binary_search_by(|&(c, p, _)| (c, p).cmp(&(owner, leaf.as_str())))
            {
                return RECORD_CONSTRUCTOR_DEFAULTS[index].2;
            }
            owner = parent(owner)?;
        }
    }

    fn array_count(&self, family: &str, id: &str, field: &str) -> Result<u32, String> {
        // Base98785 0x2080b90 returns zero on an invalid entry link.
        if self.contains(family, id) == Some(false) {
            return Ok(0);
        }
        let (_, layers) = self.record_layers(family, id)?;
        let (scopes, field) = Self::indexed_scopes(&layers, field)?;
        let slots = Self::scoped_array_slots(&scopes, field)?;
        Ok(slots.keys().next_back().map_or(0, |i| i + 1))
    }

    /// Whether the loaded catalogs have an entry `family/id`.
    fn has_record(&self, family: &str, id: &str) -> bool {
        self.records
            .get(&script_catalog_family(family))
            .is_some_and(|records| records.contains_key(id))
    }

    /// The record class of `family/id` (its most derived layer).
    pub(super) fn record_class(&self, family: &str, id: &str) -> Result<&str, String> {
        Ok(self.record_layers(family, id)?.0)
    }

    fn record_layers(&self, family: &str, id: &str) -> Result<(&str, Vec<&CatalogRecord>), String> {
        let records = self
            .records
            .get(&script_catalog_family(family))
            .ok_or_else(|| format!("catalog family {family} has no loaded XML"))?;
        let mut current = id;
        let mut visited = BTreeSet::new();
        let mut layers = Vec::new();
        loop {
            if !visited.insert(current) {
                return Err(format!("catalog parent cycle in {family}/{id}"));
            }
            let entries = records
                .get(current)
                .ok_or_else(|| format!("catalog entry {family}/{current} is missing"))?;
            layers.extend(entries.iter().rev());
            match entries
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())
            {
                Some(parent) if !parent.is_empty() => current = parent,
                _ => break,
            }
        }
        // The class defaults `<CX default="1">` of the record's class and of each record class above it, root
        // first: a `CMoverAvoid` record without a `CMoverAvoid` default reads `HeightMap` from `<CMover default="1">`
        // (the placeholder height `0xa3e0b0` of eternal's cast on 754: CRC word 0x100 matches only with the Ground
        // grid that default names).
        let class: &str = layers[0].class.as_ref();
        let mut classes = vec![class.to_owned()];
        while let Some(parent) = record_parent_class(classes.last().expect("one class")) {
            if classes.iter().any(|class| class == parent) {
                return Err(format!("record class cycle at {parent}"));
            }
            classes.push(parent.to_owned());
        }
        let defaults: Vec<String> = classes.iter().rev().map(|class| format!("__default__:{class}")).collect();
        let layers: Vec<&CatalogRecord> = defaults
            .iter()
            .filter_map(|default| records.get(default.as_str()))
            .flatten()
            .chain(layers.into_iter().rev())
            .collect();
        // The engine replaces the entry's tokens (`##id##` with its own id, `##name##` with its attribute `name`) in
        // every layer it inherits.
        if layers.iter().any(|record| mentions_entry_token(record)) {
            if let Some(cell) = self
                .expanded
                .get(&script_catalog_family(family))
                .and_then(|entries| entries.get(id))
            {
                let expanded = cell.get_or_init(|| {
                    let tokens = match &self.link_order {
                        Some(order) => order.tokens(family, id),
                        None => vec![("id".to_owned(), id.to_owned())],
                    };
                    layers
                        .iter()
                        .map(|record| expand_entry_token(record, &tokens))
                        .collect()
                });
                return Ok((class, expanded.iter().collect()));
            }
        }
        Ok((class, layers))
    }

    fn array_slots<'a>(
        layers: &[&'a CatalogRecord],
        field: &str,
    ) -> Result<BTreeMap<u32, &'a crate::stormmap::CatalogNode>, String> {
        let (scopes, field) = Self::indexed_scopes(layers, field)?;
        Ok(Self::scoped_array_slots(&scopes, field)?
            .into_iter()
            .map(|(index, records)| {
                let &(record, node) = records.last().expect("populated catalog entry");
                (index, &record.nodes[node as usize])
            })
            .collect())
    }

    fn indexed_scopes<'a, 'p>(
        layers: &[&'a CatalogRecord],
        mut path: &'p str,
    ) -> Result<(Vec<ScriptScope<'a>>, &'p str), String> {
        let mut scopes = layers.iter().map(|&record| (record, 0)).collect::<Vec<_>>();
        loop {
            let (component, remaining) = path.split_once('.').unwrap_or((path, ""));
            let Some((field, index)) = numbered_item(component) else {
                break;
            };
            scopes = Self::scoped_array_slots(&scopes, field)?
                .remove(&index)
                .unwrap_or_default();
            path = remaining;
        }
        Ok((scopes, path))
    }

    fn scoped_array_slots<'a>(
        scopes: &[ScriptScope<'a>],
        field: &str,
    ) -> Result<BTreeMap<u32, Vec<ScriptScope<'a>>>, String> {
        let mut count = 0u32;
        let mut slots = BTreeMap::<u32, Vec<ScriptScope<'a>>>::new();
        for &(record, parent) in scopes {
            let parent_path = record
                .nodes
                .get(parent as usize)
                .map_or("", |node| node.path.as_ref());
            let index_enum = resolve_catalog_owner(record.class.as_ref(), parent_path)
                .and_then(|owner| catalog_field_index_enum(owner, field));
            for (node_id, node) in record.nodes.iter().enumerate().filter(|(_, node)| {
                node.parent == Some(parent) && node.path.rsplit('.').next() == Some(field)
            }) {
                let index = match node.attribute("index") {
                    Some(index) => match index.parse::<u32>() {
                        Ok(index) => index,
                        Err(_) => index_enum
                            .and_then(|enum_name| catalog_enum_value(enum_name, index))
                            .ok_or_else(|| format!("named catalog index in {field}"))?,
                    },
                    None => count,
                };
                count = count.max(index.checked_add(1).ok_or("catalog index overflow")?);
                if node.attribute("removed") == Some("1") {
                    slots.remove(&index);
                } else {
                    slots
                        .entry(index)
                        .or_default()
                        .push((record, node_id as u32));
                }
            }
        }
        Ok(slots)
    }

    fn simple_buff(&self, id: &str) -> Result<SimpleBuff, String> {
        self.buff_for_unit(id, None)
    }

    fn buff_for_unit(&self, id: &str, owner: Option<&unit_pool::Unit>) -> Result<SimpleBuff, String> {
        // Parents and the class default resolve like every other catalog entry (0x607890 copies the parent).
        let (_, layers) = self.record_layers("behavior", id)?;
        let mut state_flags = BTreeMap::new();
        let mut permanent = false;
        let mut enabled_while_dead = false;
        let mut share_sight = false;
        let mut categories = BTreeMap::new();
        let mut unevaluated = Vec::new();
        let mut buff_flags = 0u32;
        let mut damage_response = false;
        let mut shield = (0, [0; 3], false);
        let mut shield_implicit = 0usize;
        let mut armor_modification = false;
        let mut death_response = false;
        let mut vital_modifications = unit_pool::VitalModifications::default();
        let mut vital_implicit = [0usize; 7];
        let mut vital_accumulators: [[BTreeMap<usize, &str>; 3]; 5] = Default::default();
        let vital_slot = |index: Option<&str>, implicit: &mut usize, field: &str| -> Result<usize, String> {
            let slot = match index {
                Some(v) if v.eq_ignore_ascii_case("Life") || v == "0" => 0,
                Some(v) if v.eq_ignore_ascii_case("Shields") || v == "1" => 1,
                Some(v) if v.eq_ignore_ascii_case("Energy") || v == "2" => 2,
                Some(other) => {
                    return Err(format!("unknown vital index {other:?} for {id}/{field}"));
                }
                None => {
                    if *implicit >= 3 {
                        return Err(format!("vital index overflow for {id}/{field}"));
                    }
                    *implicit
                }
            };
            *implicit = (slot + 1).min(3);
            Ok(slot)
        };
        let parse_vital_value = |field_idx: usize, raw: &str, path: &str| -> Result<i32, String> {
            if field_idx == 3 {
                hots_replay_core::catalog_value::game_speed(raw)
            } else {
                parse_fixed(raw)
            }
            .ok_or_else(|| format!("invalid vital value for {id}/{path}: {raw:?}"))
        };
        let mut basic_damage_fraction = 0;
        let mut basic_damage_scaled = 0;
        let mut damage_links = BTreeMap::<usize, &str>::new();
        let mut ability_damage_fraction = 0;
        let mut heal_dealt_additive = [0; 3];
        for record in &layers {
            // The class defaults (`<CBehaviorBuff default="1">` and `<CBehavior default="1">` above it) are the
            // baseline every buff starts from and were not evaluated before parents were resolved either; their
            // response, UI and duration bonus fields stay a debt (sim-host.md). Fields the entry or its parents set
            // are still checked.
            if record.id.starts_with("__default__:") {
                continue;
            }
            if record.class.as_ref() != "CBehaviorBuff" {
                return Err(format!("behavior {id:?} needs class evaluation"));
            }
            let mut next_heal = 0;
            let mut next_damage = 0;
            let mut node_vital_slots = vec![None::<usize>; record.nodes.len()];
            let mut next_accumulator = [[0usize; 3]; 5];
            for (node_id, node) in record.nodes.iter().enumerate() {
                match node.path.as_ref() {
                    "Modification" if node.attribute("removed") == Some("1") => {
                        basic_damage_fraction = 0;
                        basic_damage_scaled = 0;
                        damage_links.clear();
                        ability_damage_fraction = 0;
                        heal_dealt_additive = [0; 3];
                        vital_modifications = unit_pool::VitalModifications::default();
                        vital_accumulators = Default::default();
                    }
                    // Damage fractions are consumed by damage resolution, not
                    // by activation. Preserve the layer override on the stack.
                    "Modification.DamageDealtScaled" if node.attribute("index") == Some("Basic") => {
                        if node.attribute("removed") == Some("1") {
                            basic_damage_scaled = 0;
                            damage_links.clear();
                        } else if let Some(value) = node.attribute("value") {
                            basic_damage_scaled = parse_fixed(value)
                                .ok_or_else(|| format!("invalid basic damage scaling for {id}"))?;
                        }
                    }
                    "Modification.DamageDealtScaled.AccumulatorArray" if node.parent
                        .and_then(|i| record.nodes.get(i as usize))
                        .is_some_and(|p| p.attribute("index") == Some("Basic")) => {
                        let key = match node.attribute("index") {
                            Some(index) => index.parse::<usize>().map_err(|_| format!("invalid {id} damage accumulator index"))?,
                            None => next_damage,
                        };
                        next_damage = key.saturating_add(1);
                        if node.attribute("removed") == Some("1") || node.attribute("value") == Some("") {
                            damage_links.remove(&key);
                        } else {
                            let link = node.attribute("value").ok_or_else(|| format!("{id} damage accumulator needs a link"))?;
                            damage_links.insert(key, link);
                        }
                    }
                    "Modification.DamageDealtFraction" if node.attribute("index") == Some("Basic") => {
                        basic_damage_fraction = if node.attribute("removed") == Some("1") { 0 } else {
                            node.attribute("value").and_then(parse_fixed)
                                .ok_or_else(|| format!("invalid basic damage fraction for {id}"))?
                        };
                    }
                    "Modification.DamageDealtFraction" if node.attribute("index") == Some("Ability") => {
                        ability_damage_fraction = if node.attribute("removed") == Some("1") { 0 } else {
                            node.attribute("value").and_then(parse_fixed)
                                .ok_or_else(|| format!("invalid ability damage fraction for {id}"))?
                        };
                    }
                    "Modification.AbilClassDisableArray" | "Modification.AbilClassEnableArray" => {}
                    "Modification.HealDealtAdditiveMultiplier" => {
                        let slot = vital_slot(node.attribute("index"), &mut next_heal, &node.path)?;
                        heal_dealt_additive[slot] = if node.attribute("removed") == Some("1") { 0 } else {
                            node.attribute("value").and_then(parse_fixed)
                                .ok_or_else(|| format!("invalid heal multiplier for {id}"))?
                        };
                    }
                    "SortIndex"
                    | ""
                    | "Modification"
                    | "Duration"
                    | "DurationRandomMin"
                    | "DurationRandomMax"
                    | "MaxStackCount"
                    | "MaxStackCountPerCaster"
                    | "Name"
                    | "EditorCategories"
                    | "EditorComment"
                    | "InfoIcon"
                    // CBehavior `Face` (schema +8) is a CButtonLink: the command-card button and tooltip.
                    | "Face"
                    | "InfoTooltipPriority"
                    | "Tooltip"
                    // Record +0x138. No code of the buff class (0xc13000..0xc3b000) or the behavior list
                    // (0xa90000..0xaa0000) reads that offset: the status display orders its buffs by it.
                    | "DisplayPriority"
                    | "Alignment"
                    | "Modification.UnifiedMoveSpeedFactor"
                    // SModification speed fields are read only when a behavior query asks for them: the buff's
                    // query handler `0xc177d0` -> `0xa99490` switches on the query kind, case 0x13 (move speed:
                    // `+0x2a0`, UnifiedMoveSpeedFactor `+0x2c0`, `+0x2e0`, `+0x280`) and case 2 (attack speed:
                    // `+0x370`, `+0x390`, AdditiveAttackSpeedFactor `+0x3b0`), each value through the accumulator
                    // sum `0x71beb0` at that moment (`0xa99490` is called only from the query handlers `0xbfe347`
                    // and `0xc18105`). No ported path asks those queries (movement and weapons are not ported;
                    // CValidatorUnitCompareSpeed refuses the modified speed), so enabling such a buff only stores
                    // them and `move_speed_factor` keeps the base value without its accumulators.
                    | "Modification.UnifiedMoveSpeedFactor.AccumulatorArray"
                    | "Modification.TurnRateMultiplier"
                    | "Modification.MoveSpeedMaximum"
                    | "Modification.MoveSpeedMinimum"
                    | "Modification.MoveSpeedBonus"
                    | "Modification.MoveSpeedBonus.AccumulatorArray"
                    | "Modification.AdditiveAttackSpeedFactor"
                    | "Modification.AdditiveAttackSpeedFactor.AccumulatorArray"
                    | "InitialEffect"
                    | "RefreshEffect"
                    | "EnableEffect"
                    | "DisableEffect"
                    | "CancelEffect"
                    | "FinalEffect"
                    | "ExpireEffect"
                    | "Period"
                    | "PeriodCount"
                    | "PeriodicEffect"
                    | "RemoveValidatorArray"
                    | "DisableValidatorArray" => {}
                    "BehaviorCategories" => {
                        let name = node
                            .attribute("index")
                            .ok_or("behavior category has no index")?;
                        let enabled = match node.attribute("value") {
                            Some("0") => false,
                            Some("1") => true,
                            _ => {
                                return Err(format!(
                                    "invalid behavior category value for {id}/{name}"
                                ))
                            }
                        };
                        categories.insert(name.to_owned(), enabled);
                    }
                    "InfoFlags" if matches!(node.attribute("index"), Some("Hidden" | "AlwaysUseGameText")) => {}
                    "Modification.ModifyFlags" if matches!(node.attribute("index"),
                        Some("Reveal" | "Detected" | "OrdersUninterruptible" | "DisableAbils" | "DisableWeapons" | "SuppressMoving" | "SuppressTurning")) => {
                        let name = node.attribute("index").unwrap();
                        let enabled = match node.attribute("value") {
                            Some("1") => true,
                            Some("0") => false,
                            _ => return Err(format!("invalid modification {name} for {id}")),
                        };
                        // Keep EBehaviorModify separate from EBehaviorState in the stack dictionary.
                        state_flags.insert(format!("ModifyFlags.{name}"), enabled);
                    }
                    "Modification.BehaviorLinkDisableArray" => {
                        let link = node.attribute("value").filter(|v| !v.is_empty())
                            .ok_or_else(|| format!("{id} has no behavior link to disable"))?;
                        state_flags.insert(format!("DisableBehavior.{link}"), true);
                    }
                    "Modification.ModifyFlags" if node.attribute("index") == Some("ShareSight") => {
                        share_sight = match node.attribute("value") {
                            Some("0") => false,
                            Some("1") => true,
                            _ => return Err(format!("invalid ShareSight value for {id}")),
                        };
                    }
                    "BehaviorFlags" => {
                        let flag = node
                            .attribute("index")
                            .ok_or("behavior flag has no index")?;
                        let destination = match flag {
                            "Permanent" => &mut permanent,
                            "EnabledWhileDead" => &mut enabled_while_dead,
                            _ => {
                                return Err(format!(
                                    "behavior {id:?} needs live evaluation of flag {flag}"
                                ))
                            }
                        };
                        *destination = match node.attribute("value") {
                            Some("0") => false,
                            Some("1") => true,
                            _ => {
                                return Err(format!("invalid behavior flag value for {id}/{flag}"))
                            }
                        };
                    }
                    "BuffFlags" => {
                        let flag = node.attribute("index").ok_or("buff flag has no index")?;
                        let bit = BUFF_FLAG_NAMES
                            .iter()
                            .position(|name| *name == flag)
                            .ok_or_else(|| format!("unknown buff flag {flag}"))?;
                        match node.attribute("value") {
                            Some("0") => buff_flags &= !(1 << bit),
                            Some("1") if BUFF_FLAGS_PORTED & 1 << bit != 0 => buff_flags |= 1 << bit,
                            Some("1") => unevaluated.push(format!("BuffFlags[{flag}]")),
                            _ => return Err(format!("invalid buff flag value for {id}/{flag}")),
                        }
                    }
                    path if path == "DamageResponse" || path.starts_with("DamageResponse.") => {
                        // 0xc157f0 at the start: the unit event 8 subscription (0xc20dd0 && 0xc20d20), inert
                        // until damage, and the stack shield 0xa3f500 = FlatShieldBonus + ModifyLimit +
                        // ModifyLimitVitalMaxFractionArray parts.
                        damage_response = true;
                        let parse = |name: &str, value: &str| {
                            parse_fixed(value).ok_or_else(|| format!("invalid {id} DamageResponse.{name} {value:?}"))
                        };
                        let (own, value) = (path == "DamageResponse", node.attribute("value").unwrap_or_default());
                        if path == "DamageResponse.ModifyLimit" {
                            shield.0 = parse("ModifyLimit", value)?;
                        } else if let Some(value) = node.attribute("ModifyLimit").filter(|_| own) {
                            shield.0 = parse("ModifyLimit", value)?;
                        }
                        if path == "DamageResponse.ModifyLimitVitalMaxFractionArray" {
                            let slot = vital_slot(node.attribute("index"), &mut shield_implicit, path)?;
                            shield.1[slot] = parse("ModifyLimitVitalMaxFractionArray", value)?;
                        }
                        if path == "DamageResponse.SuppressModifyLimitOnCreation" {
                            shield.2 = value == "1";
                        } else if let Some(value) = node.attribute("SuppressModifyLimitOnCreation").filter(|_| own) {
                            shield.2 = value == "1";
                        }
                    }
                    path if path == "ArmorModification" || path.starts_with("ArmorModification.") => {
                        // SBehaviorArmorMod (schema 0x18a0: AllArmorBonus +0x0, ArmorSet[EUnitDamageType] +0x20
                        // (6 x 0x68 SBehaviorArmorTable), StackCount +0x290, Offensive/Defensive
                        // ArmorMitigationOverride +0x294/+0x298). The stack start 0xc157f0 only tests it
                        // (0xc15b17..0xc15b7f: AllArmorBonus value/AccumulatorArray, every table cell, and the
                        // -1 defaults of the last three) and, when anything is set, subscribes the behavior to
                        // query 1 (0x385750(behavior, 1, 1)). The values are read only by that query (0xc177d0
                        // case 1 -> 0xc14ef0 at 0xc1810c, accumulators included) and by the unit event 8 handler
                        // 0xc161d0 (0xc1676f StackCount -> 0xc16c20). Query 1 is sent with a constant only by
                        // 0xa884a0 (0xa885d5), reached from the damage paths 0xa89d60 <- 0xc40990 / 0xc448c0
                        // (CEffectDamage, no executor here); the ported query senders are 0x1f (0xc7fa90,
                        // 0xc2f7b0) and 0x19 (galaxy_world). Event 8 is unit damage, which no ported path deals.
                        // So the field has no effect on the replay world yet; the stack keeps the flag so a damage
                        // port finds it.
                        armor_modification = true;
                    }
                    "DisplayDuration" | "DisplayShield" => {
                        // 0xc157f0 (0xc1596c): a non-zero value subscribes the behavior to unit event 0xb, the
                        // display query 0xa3f430. Only presentation calls it (0x777960 status bar, 0x92d690,
                        // actor 0x1c951a0); no simulation path sends event 0xb.
                    }
                    path if path == "Modification.DeathResponse"
                        || path.starts_with("Modification.DeathResponse.") =>
                    {
                        death_response = true;
                    }
                    "Modification.AbilLinkEnableArray" | "Modification.AbilLinkDisableArray" => {}
                    "TimeScaleSource" | "TimeScaleSource.Value" | "TimeScaleSource.Effect" => {
                        // SEffectWhichTimeScale (record +0x210 Effect, +0x218 Value). Read once, when a stack is
                        // made (0xc1adf0 -> 0xa23e10): the node 0x828fd0 picks by Effect, then Value 0 (Caster) takes
                        // its +0x50 -> +0x288 unit, 1 (Target) its +0xa8/+0xf8 unit; other values and a missing or
                        // dead unit leave no unit. The stack keeps that unit's tag (+0x30), and 0xc1c7a0 steps its
                        // period and duration by that unit's clock (+0x294 scale, +0x298 player; 0 while
                        // +0x3b & 0x20) or, without a unit, by the default clock 0x2f72968 {0x1000, player 16},
                        // each through 0xb17a60 (scale x the player clock chain x the game step).
                        // Every clock the replay world can reach is 1.0, which the fixed step of
                        // `advance_periodic_buffs` already assumes: +0x294 is written only by 0x998af0, called only
                        // by 0xa9a600 for a nonzero Modification.TimeScale (left unevaluated below); +0x3b & 0x20 is
                        // set only by 0x997160 from UnitPauseAll (0x2054e90, no native port) and UnitSetState
                        // state 9 (0x20578d4, refused); a player clock +0x198 is 0x1000 from 0x9dabed and changes only
                        // through 0x9e1b10, called only at 0x20c04c8 (PlayerPauseAllCooldowns 0x20c01f0, no native
                        // port); the game step +0xa0 changes through GameSetGlobalTimeScale (0xacd030, no native
                        // port). So the source does not change the step.
                        let value = node.attribute("Value").or_else(|| node.attribute("value"));
                        if let Some(value) = value.filter(|_| node.path.as_ref() != "TimeScaleSource.Effect") {
                            if !matches!(value, "Unknown" | "Caster" | "Target" | "Global") {
                                return Err(format!("invalid TimeScaleSource value {value:?} for {id}"));
                            }
                        }
                    }
                    "Modification.WeaponScanValidationEnableArray"
                    | "Modification.WeaponScanValidationDisableArray" => {
                        // SModification +0x12b0 / +0x12c8: neither 0xc13f80 -> 0xa975c0 -> 0xa97740 / 0xa9a600
                        // nor any buff lifecycle path (0xc157f0, 0xc19650, 0xc1bb60, 0xc1b620) reads them.
                        // Only 0xa98980 (0xa98fa2) subscribes query 0x25 (unit +0x158 bit 0) for 0xa99490
                        // (0xa9a173), queried only by unported weapon scan 0xbda0c0 (0xbdacbe..0xbdacf4).
                    }
                    path if path == "Modification.WeaponScanBonus"
                        || path.starts_with("Modification.WeaponScanBonus.") =>
                    {
                        // SModification +0x1290: neither 0xc13f80 -> 0xa975c0 -> 0xa97740 / 0xa9a600 nor any
                        // buff lifecycle path reads it. Only 0xa98980 (0xa98d35) subscribes query 0x23
                        // (unit +0x157 bit 6) for 0xa99490 (0xa9a06b), queried only by unported weapon scan
                        // 0xb8ecf0 (0xb8ed90..0xb8ed9b).
                    }
                    "Modification.StateFlags" => {
                        let flag = node.attribute("index").ok_or("state flag has no index")?;
                        let enabled = match node.attribute("value") {
                            Some("0") => false,
                            Some("1") => true,
                            _ => return Err(format!("invalid state flag value for {id}/{flag}")),
                        };
                        state_flags.insert(flag.to_owned(), enabled);
                    }
                    "Modification.VitalMaxArray"
                    | "Modification.VitalMaxFractionArray"
                    | "Modification.VitalMaxAdditiveMultiplierArray"
                    | "Modification.VitalRegenArray"
                    | "Modification.VitalRegenMultiplier" => {
                        let field_idx = match node.path.as_ref() {
                            "Modification.VitalMaxArray" => 0,
                            "Modification.VitalMaxFractionArray" => 1,
                            "Modification.VitalMaxAdditiveMultiplierArray" => 2,
                            "Modification.VitalRegenArray" => 3,
                            _ => 4,
                        };
                        let slot = vital_slot(
                            node.attribute("index"),
                            &mut vital_implicit[field_idx],
                            node.path.as_ref(),
                        )?;
                        node_vital_slots[node_id] = Some(slot);
                        let target = match field_idx {
                            0 => &mut vital_modifications.max_add[slot],
                            1 => &mut vital_modifications.max_fraction[slot],
                            2 => &mut vital_modifications.max_multiplier[slot],
                            3 => &mut vital_modifications.regen_add[slot],
                            _ => &mut vital_modifications.regen_multiplier[slot],
                        };
                        if node.attribute("removed") == Some("1") {
                            *target = 0;
                            vital_accumulators[field_idx][slot].clear();
                        } else {
                            if let Some(raw) =
                                node.attribute("value").or_else(|| node.attribute("Value"))
                            {
                                *target = parse_vital_value(field_idx, raw, node.path.as_ref())?;
                            }
                            if let Some(acc) = node.attribute("AccumulatorArray") {
                                if acc.is_empty() {
                                    vital_accumulators[field_idx][slot].remove(&0);
                                } else {
                                    vital_accumulators[field_idx][slot].insert(0, acc);
                                }
                            }
                        }
                    }
                    "Modification.VitalMaxArray.Value"
                    | "Modification.VitalMaxFractionArray.Value"
                    | "Modification.VitalMaxAdditiveMultiplierArray.Value"
                    | "Modification.VitalRegenArray.Value"
                    | "Modification.VitalRegenMultiplier.Value" => {
                        let field_idx = match node.path.as_ref() {
                            "Modification.VitalMaxArray.Value" => 0,
                            "Modification.VitalMaxFractionArray.Value" => 1,
                            "Modification.VitalMaxAdditiveMultiplierArray.Value" => 2,
                            "Modification.VitalRegenArray.Value" => 3,
                            _ => 4,
                        };
                        let slot = node
                            .parent
                            .and_then(|parent| node_vital_slots.get(parent as usize).copied().flatten())
                            .ok_or_else(|| {
                                format!("vital Value node without parent slot for {id}/{}", node.path)
                            })?;
                        let target = match field_idx {
                            0 => &mut vital_modifications.max_add[slot],
                            1 => &mut vital_modifications.max_fraction[slot],
                            2 => &mut vital_modifications.max_multiplier[slot],
                            3 => &mut vital_modifications.regen_add[slot],
                            _ => &mut vital_modifications.regen_multiplier[slot],
                        };
                        if node.attribute("removed") == Some("1") {
                            *target = 0;
                        } else if let Some(raw) = node.attribute("value") {
                            *target = parse_vital_value(field_idx, raw, node.path.as_ref())?;
                        }
                    }
                    "Modification.VitalMaxArray.AccumulatorArray"
                    | "Modification.VitalMaxFractionArray.AccumulatorArray"
                    | "Modification.VitalMaxAdditiveMultiplierArray.AccumulatorArray"
                    | "Modification.VitalRegenArray.AccumulatorArray"
                    | "Modification.VitalRegenMultiplier.AccumulatorArray" => {
                        let field_idx = match node.path.as_ref() {
                            "Modification.VitalMaxArray.AccumulatorArray" => 0,
                            "Modification.VitalMaxFractionArray.AccumulatorArray" => 1,
                            "Modification.VitalMaxAdditiveMultiplierArray.AccumulatorArray" => 2,
                            "Modification.VitalRegenArray.AccumulatorArray" => 3,
                            _ => 4,
                        };
                        let slot = node
                            .parent
                            .and_then(|parent| node_vital_slots.get(parent as usize).copied().flatten())
                            .ok_or_else(|| {
                                format!(
                                    "vital AccumulatorArray node without parent slot for {id}/{}",
                                    node.path
                                )
                            })?;
                        let entries = &mut vital_accumulators[field_idx][slot];
                        let next = &mut next_accumulator[field_idx][slot];
                        let key = match node.attribute("index") {
                            Some(index) => index.parse::<usize>().map_err(|_| format!("invalid {id} accumulator index"))?,
                            None => *next,
                        };
                        *next = key.saturating_add(1);
                        if node.attribute("removed") == Some("1") || node.attribute("value") == Some("") {
                            entries.remove(&key);
                        } else {
                            let link = node.attribute("value").ok_or_else(|| format!("{id} accumulator needs a link"))?;
                            entries.insert(key, link);
                        }
                    }
                    "Modification.VitalMaxIncreaseAffectsCurrentArray"
                    | "Modification.VitalMaxDecreaseAffectsCurrentArray" => {
                        let is_inc =
                            node.path.as_ref() == "Modification.VitalMaxIncreaseAffectsCurrentArray";
                        let field_idx = if is_inc { 5 } else { 6 };
                        let slot = vital_slot(
                            node.attribute("index"),
                            &mut vital_implicit[field_idx],
                            node.path.as_ref(),
                        )?;
                        let target = if is_inc {
                            &mut vital_modifications.increase_affects_current[slot]
                        } else {
                            &mut vital_modifications.decrease_affects_current[slot]
                        };
                        if node.attribute("removed") == Some("1") {
                            *target = false;
                        } else {
                            *target = match node.attribute("value") {
                                Some("0") => false,
                                Some("1") => true,
                                _ => {
                                    return Err(format!(
                                        "invalid vital affects-current value for {id}/{}",
                                        node.path
                                    ));
                                }
                            };
                        }
                    }
                    field => {
                        let name = match node.attribute("index") {
                            Some(index) => format!("{field}[{index}]"),
                            None => field.to_owned(),
                        };
                        if !unevaluated.contains(&name) {
                            unevaluated.push(name);
                        }
                    }
                }
            }
        }
        const VITAL_NAMES: [&str; 3] = ["Life", "Shields", "Energy"];
        const VITAL_FIELD_NAMES: [&str; 5] = [
            "Modification.VitalMaxArray",
            "Modification.VitalMaxFractionArray",
            "Modification.VitalMaxAdditiveMultiplierArray",
            "Modification.VitalRegenArray",
            "Modification.VitalRegenMultiplier",
        ];
        if !damage_links.is_empty() {
            if let Some(unit) = owner {
                basic_damage_scaled = accumulator::apply_self_tokens(
                    self, unit, basic_damage_scaled, damage_links.values().copied(),
                )?;
            } else {
                unevaluated.push("Modification.DamageDealtScaled[Basic].AccumulatorArray".into());
            }
        }
        for (field_idx, field_name) in VITAL_FIELD_NAMES.iter().enumerate() {
            for (slot, vital_name) in VITAL_NAMES.iter().enumerate() {
                let links = &vital_accumulators[field_idx][slot];
                if links.is_empty() {
                    continue;
                }
                if let Some(unit) = owner {
                    let target = match field_idx {
                        0 => &mut vital_modifications.max_add[slot],
                        1 => &mut vital_modifications.max_fraction[slot],
                        2 => &mut vital_modifications.max_multiplier[slot],
                        3 => &mut vital_modifications.regen_add[slot],
                        _ => &mut vital_modifications.regen_multiplier[slot],
                    };
                    *target = accumulator::apply_self_tokens(self, unit, *target, links.values().copied())?;
                } else {
                    let name = format!("{field_name}[{vital_name}].AccumulatorArray");
                    if !unevaluated.contains(&name) {
                        unevaluated.push(name);
                    }
                }
            }
        }
        let read = |field| {
            layers
                .iter()
                .rev()
                .find_map(|record| script_field(record, field))
                .map_or(Ok(0), |value| {
                    game_time(value).ok_or_else(|| format!("invalid game time for {id}/{field}"))
                })
        };
        let field = |name| {
            layers
                .iter()
                .rev()
                .find_map(|record| script_field(record, name))
        };
        let modification_class_array = |field_name: &str| -> Result<Vec<String>, String> {
            let mut values = BTreeMap::<String, bool>::new();
            for &(record, parent) in &layers.iter().flat_map(|&record| {
                record.nodes.iter().enumerate()
                    .filter(|(_, node)| node.path.as_ref() == "Modification")
                    .map(move |(i, _)| (record, i as u32))
            }).collect::<Vec<_>>() {
                let parent_path = record.nodes.get(parent as usize).map_or("", |node| node.path.as_ref());
                let index_enum = resolve_catalog_owner(record.class.as_ref(), parent_path)
                    .and_then(|owner| catalog_field_index_enum(owner, field_name));
                for node in record.nodes.iter().filter(|node| {
                    node.parent == Some(parent) && node.path.rsplit('.').next() == Some(field_name)
                }) {
                    let raw_index = node.attribute("index").ok_or_else(|| {
                        format!("{id}/{field_name}: named class index expected")
                    })?;
                    let index = if let Ok(number) = raw_index.parse::<u32>() {
                        catalog_enum_name(index_enum.ok_or_else(|| format!("{id}/{field_name}: no index enum"))?, number)
                            .unwrap_or(raw_index).to_owned()
                    } else {
                        raw_index.to_owned()
                    };
                    if node.attribute("removed") == Some("1") {
                        values.remove(&index);
                    } else {
                        let value = node.attribute("value").unwrap_or("");
                        values.insert(index, !value.is_empty() && value != "0");
                    }
                }
            }
            Ok(values.into_iter().filter_map(|(name, on)| on.then_some(name)).collect())
        };
        let effect = |name| {
            field(name)
                .filter(|effect| !effect.is_empty())
                .map(str::to_owned)
        };
        let validators = |name| -> Result<Vec<String>, String> {
            Ok(Self::array_slots(&layers, name)?
                .values()
                .filter_map(|record| record.attribute("value"))
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect())
        };
        Ok(SimpleBuff {
            duration: read("Duration")?,
            minimum: read("DurationRandomMin")?,
            maximum: read("DurationRandomMax")?,
            // The core catalog sets a global cap of one, above the constructor zero.
            stack_limit: self.buff_stack_limit(id, "MaxStackCount")?,
            caster_stack_limit: self.buff_stack_limit(id, "MaxStackCountPerCaster")?,
            permanent,
            enabled_while_dead,
            share_sight,
            basic_damage_fraction,
            basic_damage_scaled,
            ability_damage_fraction,
            heal_dealt_additive,
            sort_index: field("SortIndex").unwrap_or("0").parse()
                .map_err(|_| format!("invalid buff sort index for {id}"))?,
            move_speed_factor: field("Modification.UnifiedMoveSpeedFactor").map_or(
                Ok(0),
                |value| {
                    parse_fixed(value)
                        .ok_or_else(|| format!("invalid move speed factor for {id}: {value:?}"))
                },
            )?,
            categories,
            state_flags,
            initial_effect: effect("InitialEffect"),
            refresh_effect: effect("RefreshEffect"),
            enable_effect: effect("EnableEffect"),
            disable_effect: effect("DisableEffect"),
            cancel_effect: effect("CancelEffect"),
            final_effect: effect("FinalEffect"),
            expire_effect: effect("ExpireEffect"),
            period: read("Period")?,
            period_limit: field("PeriodCount").map_or(Ok(u32::MAX), |value| {
                if value == "-1" {
                    Ok(u32::MAX)
                } else {
                    value
                        .parse()
                        .map_err(|_| format!("invalid period count for {id}: {value:?}"))
                }
            })?,
            periodic_effect: effect("PeriodicEffect"),
            remove_validators: validators("RemoveValidatorArray")?,
            disable_validators: validators("DisableValidatorArray")?,
            buff_flags,
            damage_response,
            shield,
            armor_modification,
            death_response,
            ability_link_disables: {
                let scopes: Vec<_> = layers.iter().flat_map(|&record| {
                    record.nodes.iter().enumerate()
                        .filter(|(_, node)| node.path.as_ref() == "Modification")
                        .map(move |(i, _)| (record, i as u32))
                }).collect();
                Self::scoped_array_slots(&scopes, "AbilLinkDisableArray")?
                    .into_values()
                    .filter_map(|entries| entries.into_iter().rev().find_map(|(record, i)| {
                        record.nodes[i as usize].attribute("value")
                    }))
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect()
            },
            ability_link_enables: {
                let scopes: Vec<_> = layers.iter().flat_map(|&record| {
                    record.nodes.iter().enumerate()
                        .filter(|(_, node)| node.path.as_ref() == "Modification")
                        .map(move |(i, _)| (record, i as u32))
                }).collect();
                Self::scoped_array_slots(&scopes, "AbilLinkEnableArray")?
                    .into_values()
                    .filter_map(|entries| entries.into_iter().rev().find_map(|(record, i)| {
                        record.nodes[i as usize].attribute("value")
                    }))
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect()
            },
            ability_class_disables: modification_class_array("AbilClassDisableArray")?,
            ability_class_enables: modification_class_array("AbilClassEnableArray")?,
            vital_modifications,
            unevaluated,
        })
    }

    fn buff_stack_limit(&self, id: &str, field: &str) -> Result<u32, String> {
        match self.get("behavior", id, field) {
            Ok(value) => value
                .parse()
                .map_err(|_| format!("invalid {field} for behavior {id:?}")),
            Err(_) => Ok(0),
        }
    }

    /// Parse a `CBehaviorTokenCounter` catalog entry (`0x441cc0` -> `0x607770` + `0x607890`), failing
    /// closed on unsupported fields such as `TokenCounterFlags` (`0xc395b0`) or `Cost`.
    pub(super) fn token_counter(&self, id: &str) -> Result<TokenCounterSpec, String> {
        let (_, layers) = self.record_layers("behavior", id)?;
        for record in &layers {
            if record.id.starts_with("__default__:") {
                continue;
            }
            if record.class.as_ref() != "CBehaviorTokenCounter" {
                return Err(format!(
                    "CBehaviorTokenCounter {id:?} has layer class {}: needs class evaluation",
                    record.class
                ));
            }
            for node in record.nodes.iter() {
                match node.path.as_ref() {
                    ""
                    | "TokenId"
                    | "Init"
                    | "Min"
                    | "Max"
                    | "Name"
                    | "Tooltip"
                    | "InfoIcon"
                    // CBehavior `Face` (schema +8) and display fields are UI/tooltip only (`0xc3a320`).
                    | "Face"
                    | "InfoTooltipPriority"
                    | "Alignment"
                    | "InfoFlags"
                    | "SortIndex"
                    | "MinStackCountDisplayed"
                    | "DisplayDurationProxyBehavior"
                    | "EditorCategories"
                    | "EditorComment"
                    // `StackCountAccumulator` (`+0x288`) is read only by display count `0xc3a320` / `0xc39990`,
                    // not by query `0x1f` (`0xc39cc0`) or `0xc39ed0`.
                    | "StackCountAccumulator"
                    | "BehaviorCategories" => {}
                    "BehaviorFlags" => {
                        let flag = node
                            .attribute("index")
                            .ok_or("token counter behavior flag has no index")?;
                        if !matches!(flag, "Permanent" | "EnabledWhileDead") {
                            return Err(format!(
                                "CBehaviorTokenCounter {id:?} BehaviorFlags[{flag}]: needs 0x441cc0 flag evaluation"
                            ));
                        }
                    }
                    "TokenCounterFlags" => {
                        if node.attribute("removed") != Some("1")
                            && node.attribute("value") != Some("0")
                        {
                            return Err(format!(
                                "CBehaviorTokenCounter {id:?} TokenCounterFlags: needs 0xc395b0 flag evaluation"
                            ));
                        }
                    }
                    path if is_token_event_path(path) => {}
                    path if path == "Cost" || path.starts_with("Cost.") => {
                        if node.attribute("removed") != Some("1") {
                            return Err(format!(
                                "CBehaviorTokenCounter {id:?} {path}: needs behavior cost evaluation"
                            ));
                        }
                    }
                    path => {
                        return Err(format!(
                            "CBehaviorTokenCounter {id:?} {path}: needs 0x441cc0 field evaluation"
                        ));
                    }
                }
            }
        }
        let field = |name: &str| -> Option<&str> {
            layers
                .iter()
                .rev()
                .find_map(|record| script_field(record, name))
        };
        let fixed_or = |name: &str, default: i32| -> Result<i32, String> {
            match layers
                .iter()
                .rev()
                .find_map(|record| script_field(record, name))
            {
                Some(raw) => parse_fixed(raw)
                    .ok_or_else(|| format!("invalid {name} for token counter {id:?}: {raw:?}")),
                None => Ok(default),
            }
        };
        let mut categories = BTreeMap::new();
        for node in layers.iter().flat_map(|record| record.nodes.iter()) {
            if node.path.as_ref() == "BehaviorCategories" {
                let name = node
                    .attribute("index")
                    .ok_or("token counter behavior category has no index")?;
                let enabled = match node.attribute("value") {
                    Some("0") => false,
                    Some("1") => true,
                    _ => {
                        return Err(format!(
                            "invalid behavior category value for {id}/{name}"
                        ))
                    }
                };
                categories.insert(name.to_owned(), enabled);
            }
        }
        fn scope_field<'a>(scopes: &[ScriptScope<'a>], path: &str) -> Option<&'a str> {
            scopes
                .iter()
                .rev()
                .find_map(|&(record, node_id)| script_field_at(record, node_id, path))
        }
        let parse_range = |raw: Option<&str>| -> Result<(i32, i32), String> {
            let Some(raw) = raw.filter(|s| !s.is_empty()) else {
                return Ok((i32::MIN, i32::MAX));
            };
            let (lo, hi) = raw
                .split_once(',')
                .ok_or_else(|| format!("invalid ValidRange {raw:?} for token counter {id:?}"))?;
            let lo = parse_fixed(lo.trim())
                .ok_or_else(|| format!("invalid ValidRange min {lo:?} for token counter {id:?}"))?;
            let hi = parse_fixed(hi.trim())
                .ok_or_else(|| format!("invalid ValidRange max {hi:?} for token counter {id:?}"))?;
            Ok((lo, hi))
        };
        let parse_token_event = |scopes: &[ScriptScope<'_>], prefix: &str| -> Result<TokenEvent, String> {
            let sub = |key: &str| {
                if prefix.is_empty() {
                    key.to_owned()
                } else {
                    format!("{prefix}.{key}")
                }
            };
            let event_id = scope_field(scopes, &sub("EventId"))
                .unwrap_or("")
                .to_owned();
            let effect = scope_field(scopes, &sub("Effect"))
                .filter(|value| !value.is_empty())
                .map(str::to_owned);
            let (valid_min, valid_max) = parse_range(scope_field(scopes, &sub("ValidRange")))?;
            Ok(TokenEvent {
                event_id,
                effect,
                valid_min,
                valid_max,
                queued: [0; 2],
                context: 0,
            })
        };
        let parse_events = |path: &str| -> Result<Vec<TokenEvent>, String> {
            let (scopes, field_name) = Self::indexed_scopes(&layers, path)?;
            Self::scoped_array_slots(&scopes, field_name)?
                .into_values()
                .map(|slot| parse_token_event(&slot, ""))
                .collect()
        };
        let conditional_events = {
            let (scopes, field_name) = Self::indexed_scopes(&layers, "ConditionalEvents")?;
            Self::scoped_array_slots(&scopes, field_name)?
                .into_values()
                .map(|slot| {
                    let compare = scope_field(&slot, "Compare")
                        .filter(|s| !s.is_empty())
                        .unwrap_or("EQ")
                        .to_owned();
                    let compare_value = match scope_field(&slot, "CompareValue") {
                        Some(raw) => parse_fixed(raw).ok_or_else(|| {
                            format!("invalid CompareValue {raw:?} for token counter {id:?}")
                        })?,
                        None => 0,
                    };
                    let event = parse_token_event(&slot, "Event")?;
                    Ok(TokenConditionalEvent {
                        compare,
                        compare_value,
                        event,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?
        };
        let delta_events = {
            let (scopes, field_name) = Self::indexed_scopes(&layers, "DeltaEvents")?;
            Self::scoped_array_slots(&scopes, field_name)?
                .into_values()
                .map(|slot| {
                    // `0x609260` initializes `STokenDeltaEvent.Delta` (+0) to `0x2000` (2.0).
                    let delta = match scope_field(&slot, "Delta") {
                        Some(raw) => parse_fixed(raw).ok_or_else(|| {
                            format!("invalid Delta {raw:?} for token counter {id:?}")
                        })?,
                        None => 0x2000,
                    };
                    let flag = |key: &str| -> Result<bool, String> {
                        match scope_field(&slot, key) {
                            None | Some("0") => Ok(false),
                            Some("1") => Ok(true),
                            Some(other) => Err(format!(
                                "invalid {key} {other:?} for token counter {id:?}"
                            )),
                        }
                    };
                    let only_increase = flag("OnlyIncrease")?;
                    let only_decrease = flag("OnlyDecrease")?;
                    let fire_for_each_delta = flag("FireForEachDelta")?;
                    let event = parse_token_event(&slot, "Event")?;
                    Ok(TokenDeltaEvent {
                        delta,
                        only_increase,
                        only_decrease,
                        fire_for_each_delta,
                        event,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?
        };
        Ok(TokenCounterSpec {
            token_id: field("TokenId").unwrap_or("").to_owned(),
            min: fixed_or("Min", 0)?,
            max: fixed_or("Max", 0)?,
            init: fixed_or("Init", 0)?,
            categories,
            init_events: parse_events("InitEvents")?,
            terminate_events: parse_events("TerminateEvents")?,
            increase_events: parse_events("IncreaseEvents")?,
            decrease_events: parse_events("DecreaseEvents")?,
            at_max_events: parse_events("AtMaxEvents")?,
            at_min_events: parse_events("AtMinEvents")?,
            conditional_events,
            delta_events,
        })
    }
}

fn is_token_event_path(path: &str) -> bool {
    for prefix in [
        "InitEvents",
        "TerminateEvents",
        "IncreaseEvents",
        "DecreaseEvents",
        "AtMaxEvents",
        "AtMinEvents",
    ] {
        if path == prefix {
            return true;
        }
        if let Some(rest) = path.strip_prefix(prefix).and_then(|s| s.strip_prefix('.')) {
            if matches!(rest, "EventId" | "Effect" | "ModifyParentBehaviorFace" | "ValidRange") {
                return true;
            }
        }
    }
    if path == "ConditionalEvents" {
        return true;
    }
    if let Some(rest) = path.strip_prefix("ConditionalEvents.") {
        return matches!(
            rest,
            "Compare"
                | "CompareValue"
                | "Event"
                | "Event.EventId"
                | "Event.Effect"
                | "Event.ModifyParentBehaviorFace"
                | "Event.ValidRange"
        );
    }
    if path == "DeltaEvents" {
        return true;
    }
    if let Some(rest) = path.strip_prefix("DeltaEvents.") {
        return matches!(
            rest,
            "Delta"
                | "OnlyIncrease"
                | "OnlyDecrease"
                | "FireForEachDelta"
                | "Event"
                | "Event.EventId"
                | "Event.Effect"
                | "Event.ModifyParentBehaviorFace"
                | "Event.ValidRange"
        );
    }
    false
}

// Walk the ordered XML nodes so a child is read from the selected array item.
fn script_catalog_path<'a>(family: &str, path: &'a str) -> std::borrow::Cow<'a, str> {
    if family.eq_ignore_ascii_case("gameui")
        && (path.starts_with("OverrideColors[") || path.starts_with("ColorBlindColors["))
    {
        for (numeric, named) in [
            (".Value[0]", ".Value[Diffuse]"),
            (".Value[1]", ".Value[Emissive]"),
        ] {
            if let Some(prefix) = path.strip_suffix(numeric) {
                return format!("{prefix}{named}").into();
            }
        }
    }
    path.into()
}

type ScriptScope<'a> = (&'a CatalogRecord, u32);

fn numbered_item(component: &str) -> Option<(&str, u32)> {
    let (field, index) = component.split_once('[')?;
    Some((field, index.strip_suffix(']')?.parse().ok()?))
}

fn script_field<'a>(record: &'a CatalogRecord, path: &str) -> Option<&'a str> {
    script_field_at(record, 0, path)
}

fn script_field_at<'a>(record: &'a CatalogRecord, mut parent: u32, path: &str) -> Option<&'a str> {
    let mut node_path = record.nodes.get(parent as usize)?.path.to_string();
    if path.is_empty() {
        return record.nodes.get(parent as usize)?.attribute("value");
    }
    let mut owner = resolve_catalog_owner(record.class.as_ref(), &node_path);
    let mut steps = path.split('.').peekable();
    while let Some(step) = steps.next() {
        let node = record.nodes.get(parent as usize)?;
        if steps.peek().is_none() {
            if let Some(value) = node.attribute(step) {
                return Some(value);
            }
        }
        let (tag, index) = if let Some((tag, index)) = step.split_once('[') {
            (tag, Some(index.strip_suffix(']')?))
        } else {
            (step, None)
        };
        let index_enum = owner.and_then(|current| catalog_field_index_enum(current, tag));
        if !node_path.is_empty() {
            node_path.push('.');
        }
        node_path.push_str(tag);
        let matches = record.nodes.iter().enumerate().filter(|(_, candidate)| {
            candidate.parent == Some(parent) && candidate.path.as_ref() == node_path
        });
        let (next, child) = if let Some(index) = index {
            let query_num = index
                .parse::<u32>()
                .ok()
                .or_else(|| index_enum.and_then(|enum_name| catalog_enum_value(enum_name, index)));
            let query_name = index
                .parse::<u32>()
                .ok()
                .and_then(|num| index_enum.and_then(|enum_name| catalog_enum_name(enum_name, num)));
            let mut implicit = 0u32;
            matches
                .filter(|(_, candidate)| match candidate.attribute("index") {
                    Some(key) => {
                        let key_num = key.parse::<u32>().ok().or_else(|| {
                            index_enum.and_then(|enum_name| catalog_enum_value(enum_name, key))
                        });
                        if let Some(number) = key_num {
                            implicit = implicit.max(number.saturating_add(1));
                        }
                        key.eq_ignore_ascii_case(index)
                            || query_name.is_some_and(|name| key.eq_ignore_ascii_case(name))
                            || (query_num.is_some() && query_num == key_num)
                    }
                    None => {
                        let number = implicit;
                        implicit = implicit.saturating_add(1);
                        query_num == Some(number)
                    }
                })
                .last()?
        } else {
            matches.last()?
        };
        if child.attribute("removed") == Some("1") {
            return None;
        }
        owner = owner.and_then(|current| catalog_field_type(current, tag));
        parent = next as u32;
    }
    record.nodes.get(parent as usize)?.attribute("value")
}

impl StormReplay {
    /// Decode replay startup inputs and authored placements before starting the script runtime.
    pub fn startup_world(
        &self,
        schema: &ReplaySchema,
        random: &RandomTable,
        archive: &StormMapStorage,
        catalog_layers: &[Blob],
    ) -> Result<StartupWorld, StartupWorldError> {
        self.startup_world_with_user_data(schema, random, archive, catalog_layers, &[])
    }

    pub fn startup_world_with_user_data(
        &self,
        schema: &ReplaySchema,
        random: &RandomTable,
        archive: &StormMapStorage,
        catalog_layers: &[Blob],
        user_layers: &[Blob],
    ) -> Result<StartupWorld, StartupWorldError> {
        self.startup_world_staged(
            schema,
            random,
            archive,
            catalog_layers,
            catalog_layers.len(),
            user_layers,
        )
    }

    /// `catalog_layers[..base_layers]` are the base data stage; the rest (the
    /// game's dependency mods) and the map's own catalog form the game stage.
    pub fn startup_world_staged(
        &self,
        schema: &ReplaySchema,
        random: &RandomTable,
        archive: &StormMapStorage,
        catalog_layers: &[Blob],
        base_layers: usize,
        user_layers: &[Blob],
    ) -> Result<StartupWorld, StartupWorldError> {
        if self.header.protocol_build != 98785
            || self.header.data_build.is_some_and(|build| build != 98785)
        {
            return Err(data("world startup supports Base98785"));
        }
        let map_info = archive.read_member("MapInfo")?;
        let map = MapInfo::parse(&map_info)?;
        let authored_players = parse_map_players(&map_info)?;
        let map_players: Vec<_> = authored_players
            .iter()
            .map(|player| MapPlayer {
                id: player.id,
                control: player.control,
            })
            .collect();
        let mut replay = self.startup(random, &map_players)?;
        let zero = self
            .game_ticks(schema)?
            .next()
            .transpose()?
            .ok_or_else(|| data("missing loop-zero batch"))?;
        let startup_bank_messages = zero
            .events
            .iter()
            .any(|event| matches!(event.event_id, 9..=13));
        let mut startup_sound_lengths = BTreeMap::<u32, Option<u32>>::new();
        let mut startup_sound_reports = Vec::new();
        let mut client_disconnects = [0u32;16];
        let mut loop_zero_leaves = Vec::new();
        let mut user_options = Some(crc_game::UserOptions::default());
        let payload_bytes = |value: &serde_json::Value| -> Option<Vec<u8>> {
            let bytes: Vec<u8> = value
                .as_array()?
                .iter()
                .map(|value| u8::try_from(value.as_u64()?).ok())
                .collect::<Option<_>>()?;
            Some(bytes)
        };
        let mut player_hotkey_profiles: [Vec<u8>; 16] = Default::default();
        let mut user_camera_follow = [false; 16];
        let mut player_camera_follow = [false; 16];
        for event in zero.events {
            if event.name.ends_with(".STriggerSoundLengthSyncEvent") {
                let info = &event.payload["m_syncInfo"];
                let hashes = info["m_soundHash"]
                    .as_array()
                    .ok_or_else(|| data("sound-length hashes are missing"))?;
                let lengths = info["m_length"]
                    .as_array()
                    .filter(|lengths| lengths.len() == hashes.len())
                    .ok_or_else(|| data("sound-length hashes and lengths differ in count"))?;
                for (hash, length) in hashes.iter().zip(lengths) {
                    let hash = hash
                        .as_u64()
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or_else(|| data("invalid sound hash"))?;
                    let length = length
                        .as_u64()
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or_else(|| data("invalid sound length"))?;
                    startup_sound_reports.push((hash, length));
                    startup_sound_lengths
                        .entry(hash)
                        .and_modify(|previous| {
                            if *previous != Some(length) {
                                *previous = None;
                            }
                        })
                        .or_insert(Some(length));
                }
            }
            let message = event
                .replay_message()
                .ok_or_else(|| data("loop-zero event without a user id"))?;
            // 0xb60c10 for an executed leave: 0x9de8e0 runs unless another user of the player is still there
            // (its loop over the users through client vt+0x128 and the user object's +0x30 bit 0), which is
            // refused here, not derived.
            if event.name.ends_with(".SUserOptionsEvent") {
                let player = replay.client.user_player(message.user_id);
                let user = usize::from(message.user_id);
                if player < 16 {
                    if let Some(bytes) = payload_bytes(&event.payload["m_hotkeyProfile"]) {
                        player_hotkey_profiles[usize::from(player)] = bytes;
                    }
                }
                if let Some(follow) = event.payload["m_cameraFollow"].as_bool() {
                    if user < 16 {
                        user_camera_follow[user] = follow;
                    }
                    if player < 16 {
                        player_camera_follow[usize::from(player)] = follow;
                    }
                }
                user_options = user_options.and_then(|mut options| {
                    options.apply(&event.payload, message.user_id, player).map(|()| options)
                });
            }
            let leave = (message.event_id == 101 && replay.client.user_active(message.user_id))
                .then(|| replay.client.user_player(message.user_id));
            replay
                .client
                .execute(&message)
                .map_err(StartupWorldError::Event)?;
            if let Some(player) = leave {
                client_disconnects[message.user_id as usize] += 1; // 0x2032030
                if (0u8..16).any(|user| replay.client.user_active(user) && replay.client.user_player(user) == player) {
                    return Err(data(format!(
                        "loop-zero leave of user {} leaves another user on player {player}: 0xb60c10's user loop is not ported",
                        message.user_id
                    )));
                }
                if player < 16 {
                    loop_zero_leaves.push(player);
                }
            }
        }
        let slots = self
            .lobby_slots()
            .map_err(|error| data(error.to_string()))?;
        let players = startup_players(&map_players, &slots, &replay.client.slots)?;
        let player_type = players.map(|player| player.control as u8);
        let mut lobby_player_slots = 0u16;
        let mut lobby_teams = [0; 16];
        let mut active_teams = [0u16; 16];
        for (index, slot) in slots.iter().enumerate() {
            let player = replay.client.slots[16 + index];
            if player >= 16 || slot.observe != 0 {
                continue;
            }
            // 0x979f12 uses only slots with +0xb08 set for the alliance team masks.
            let active = matches!(player_type[usize::from(player)], 1 | 2);
            if active {
                lobby_player_slots |= 1 << player;
                if let Some(team) = active_teams.get_mut(usize::from(slot.team_id)) {
                    *team |= 1 << player;
                }
            }
            if let Some(team) = lobby_teams.get_mut(usize::from(slot.team_id)) {
                *team |= 1 << player;
            }
        }
        let neutral = players
            .iter()
            .filter(|player| player.control == 3)
            .fold(0u16, |mask, player| mask | 1 << player.id);
        let alliance_start = alliance_start(&active_teams, neutral);
        let mut point_names = BTreeMap::new();
        let mut region_names = BTreeMap::new();
        let (mut placed_units, points, doodads, pathing_seeds) =
            map_objects(&archive.read_member("Objects")?, &mut point_names)?;
        let navmesh_files = navmesh_terrain::MapFiles::read(archive)?;
        let mut player_start_ids = [None; 16];
        let mut player_races: [Option<Arc<str>>; 16] = Default::default();
        for player in authored_players {
            let index = usize::from(player.id);
            if index < 16 {
                player_races[index] = Some(player.race);
                if player.start_location_id != 0
                    && points.contains_key(&u64::from(player.start_location_id))
                {
                    player_start_ids[index] = Some(player.start_location_id);
                }
            }
        }
        // 0x97c090 clears the name of every slot. 0x97ce0d supplies the localized
        // MapInfo name for neutral/hostile entries; the current parser has no such name.
        // The unassigned team is 16 and the race index is 0xff (0x97c0d1).
        // The simulation's PlayerGetColorIndex (0x20be110) returns the player's id.
        let mut player_names =
            std::array::from_fn(|id| (players[id].control == 0).then(String::new));
        let mut player_handles = std::array::from_fn(|_| None);
        let mut lobby_loadouts: [[String; LOADOUT_FIELDS.len()]; 16] = Default::default();
        let mut lobby_difficulty = [None; 16];
        let mut lobby_boost = [None; 16];
        let lobby_default_difficulty = self.init_data["m_syncLobbyState"]["m_lobbyState"]
            ["m_defaultDifficulty"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or(0);
        let mut lobby_mastery = std::array::from_fn(|_| BTreeMap::new());
        let mut lobby_rewards = std::array::from_fn(|_| BTreeSet::new());
        let user_data_init = &self.init_data["m_syncLobbyState"]["m_userInitialData"];
        let decode_string = |value: &serde_json::Value| {
            value.as_array().and_then(|bytes| {
                bytes
                    .iter()
                    .map(|value| u8::try_from(value.as_u64()?).ok())
                    .collect::<Option<Vec<_>>>()
                    .and_then(|bytes| String::from_utf8(bytes).ok())
            })
        };
        let lobby_values = self
            .lobby_slot_values()
            .map_err(|error| data(error.to_string()))?;
        for (index, slot) in slots.iter().enumerate() {
            let slot_player = replay.client.slots[16 + index] as usize;
            if slot_player < 16 && slot.observe == 0 {
                let values = &lobby_values[index];
                lobby_boost[slot_player] = values["m_hasActiveBoost"].as_bool();
                lobby_loadouts[slot_player] = LOADOUT_FIELDS
                    .map(|(_, field)| decode_string(&values[field]).unwrap_or_default());
                lobby_difficulty[slot_player] = values["m_difficulty"]
                    .as_u64()
                    .and_then(|value| u32::try_from(value).ok());
                if let Some(tiers) = values["m_heroMasteryTiers"].as_array() {
                    for tier in tiers {
                        if let (Some(hero), Some(level)) = (
                            decode_string(&tier["m_hero"]),
                            tier["m_tier"]
                                .as_u64()
                                .and_then(|level| u32::try_from(level).ok()),
                        ) {
                            lobby_mastery[slot_player].insert(hero, level);
                        }
                    }
                }
                if let Some(rewards) = values["m_rewards"].as_array() {
                    for reward in rewards {
                        let hash = reward
                            .as_u64()
                            .and_then(|value| u32::try_from(value).ok())
                            .ok_or_else(|| data("invalid lobby reward hash"))?;
                        if hash != 0 {
                            lobby_rewards[slot_player].insert(hash);
                        }
                    }
                }
            }
            let Some(user) = slot.user_id else { continue };
            let player = usize::from(replay.client.user_player(user));
            if player >= 16 || player_names[player].is_some() {
                continue;
            }
            let user_data = &user_data_init[usize::from(user)];
            player_names[player] = decode_string(&user_data["m_name"]);
            player_handles[player] = decode_string(&lobby_values[index]["m_toonHandle"])
                .filter(|handle| !handle.is_empty())
                .or_else(|| decode_string(&user_data["m_toonHandle"]));
        }
        let (regions, region_order) = match archive.read_member("Regions") {
            Ok(member) => region::load(&member, &mut region_names)?,
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => {
                (BTreeMap::new(), Vec::new())
            }
            Err(error) => return Err(error.into()),
        };
        let mut user_data = UserData::default();
        for layer in user_layers {
            user_data.apply(layer)?;
        }
        match archive.read_member(USER_CATALOG) {
            Ok(layer) => user_data.apply(&layer)?,
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let map_catalog = match archive.read_member(UNIT_CATALOG) {
            Ok(blob) => Some(blob),
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let layers = catalog_layers
            .iter()
            .chain(map_catalog.iter())
            .map(parse_catalog)
            .collect::<Result<Vec<_>, _>>()?;
        let layers = resolve_catalog_constants(layers)?;
        let turret_catalog = StartupCatalog::new("CTurret", layers.iter().cloned());
        let footprints = StartupCatalog::staged("CFootprint", layers.iter().cloned(), base_layers);
        let script_catalog = ScriptCatalog::new(&layers);
        let unit_catalog = StartupCatalog::staged("CUnit", layers, base_layers);
        for unit in &mut placed_units {
            // The Objects placement path passes its owner byte through 0xa2df13 /
            // 0x201a5e0 into the create request at 0xa2e344, independently of MapInfo.
            if players.get(usize::from(unit.player)).is_none() {
                return Err(data(format!(
                    "ObjectUnit Player {} for object {}: needs 0xa2cb60 placement outside the 16 runtime slots",
                    unit.player, unit.source_id,
                )));
            }
            unit.catalog_vitals = UnitCatalogVitals::load(&unit_catalog, &unit.unit_type)?;
            unit.catalog_fidget = UnitFidget::load(&unit_catalog, &unit.unit_type)?;
        }
        let description = &self.init_data["m_syncLobbyState"]["m_gameDescription"];
        let active_users = (0u8..16)
            .filter(|&user| replay.client.user_active(user))
            .fold(0u16, |mask, user| mask | 1 << user);
        let game_start = user_options.as_ref().and_then(|options| {
            crc_game::GameStart::new(&self.init_data["m_syncLobbyState"], options, active_users)
        });
        Ok(StartupWorld {
            game_start,
            replay,
            map,
            players: players.into(),
            placed_units,
            points,
            point_names,
            region_names,
            doodads,
            pathing_seeds,
            ai_trees: BTreeMap::new(),
            sin_table: None,
            asin_table: None,
            navmesh_files,
            regions,
            region_order,
            map_path: {
                let bytes = self.init_data["m_syncLobbyState"]["m_gameDescription"]
                    ["m_mapFileName"]
                    .as_array()
                    .and_then(|values| {
                        values
                            .iter()
                            .map(|value| value.as_u64().and_then(|value| u8::try_from(value).ok()))
                            .collect::<Option<Vec<_>>>()
                    });
                bytes.and_then(|bytes| String::from_utf8(bytes).ok())
            },
            blizzard_map: self.details["m_isBlizzardMap"].as_bool(),
            online: description["m_gameOptions"]["m_battleNet"].as_bool(),
            practice: description["m_gameOptions"]["m_practice"].as_bool(),
            competitive: description["m_gameOptions"]["m_competitive"].as_bool(),
            cooperative: description["m_gameOptions"]["m_cooperative"].as_bool(),
            matchmade: description["m_gameOptions"]["m_amm"].as_bool(),
            player_type,
            lobby_player_slots,
            loop_zero_leaves,
            client_disconnects,
            lobby_teams,
            alliance_start,
            startup_bank_messages,
            startup_sound_lengths,
            startup_sound_reports,
            player_start_ids,
            player_names,
            player_handles,
            player_races,
            player_hotkey_profiles,
            user_camera_follow,
            player_camera_follow,
            lobby_default_difficulty,
            lobby_loadouts,
            lobby_boost,
            lobby_difficulty,
            lobby_mastery,
            lobby_rewards,
            lobby_hero_duplicates: description["m_gameOptions"]["m_heroDuplicatesAllowed"]
                .as_bool(),
            initial_speed: description["m_gameSpeed"]
                .as_u64()
                .and_then(|speed| u32::try_from(speed).ok()),
            online_competitive: {
                let options =
                    &self.init_data["m_syncLobbyState"]["m_gameDescription"]["m_gameOptions"];
                options["m_battleNet"].as_bool() == Some(true)
                    && options["m_competitive"].as_bool() == Some(true)
                    && options["m_practice"].as_bool() == Some(false)
            },
            user_data,
            script_catalog,
            unit_catalog,
            turret_catalog,
            footprints,
            attributes: self.attributes.clone(),
        })
    }
}

/// Structure type of `name` on `owner`, walking `RECORD_PARENTS` (`0x15fe200`, `0x1600880`).
fn catalog_field_type(mut owner: &str, name: &str) -> Option<&'static str> {
    loop {
        if let Ok(index) = catalog_struct_generated::STRUCT_FIELDS
            .binary_search_by(|&(o, n, _)| (o, n).cmp(&(owner, name)))
        {
            return Some(catalog_struct_generated::STRUCT_FIELDS[index].2);
        }
        let parent_index = catalog_struct_generated::RECORD_PARENTS
            .binary_search_by(|&(entry, _)| entry.cmp(owner))
            .ok()?;
        owner = catalog_struct_generated::RECORD_PARENTS[parent_index].1;
    }
}

/// Enclosing record class or structure at `node_path` within `record_class`.
fn resolve_catalog_owner<'a>(record_class: &'a str, node_path: &str) -> Option<&'a str> {
    if node_path.is_empty() {
        return Some(record_class);
    }
    let mut owner = record_class;
    for segment in node_path.split('.') {
        owner = catalog_field_type(owner, segment)?;
    }
    Some(owner)
}

/// Index enum type attached to `(owner, field)` via `0x284150(field+0x40, ...)`, walking `RECORD_PARENTS`.
fn catalog_field_index_enum(mut owner: &str, field: &str) -> Option<&'static str> {
    loop {
        if let Ok(index) = catalog_index_enums_generated::FIELD_INDEX_ENUMS
            .binary_search_by(|&(o, f, _)| (o, f).cmp(&(owner, field)))
        {
            return Some(catalog_index_enums_generated::FIELD_INDEX_ENUMS[index].2);
        }
        let parent_index = catalog_struct_generated::RECORD_PARENTS
            .binary_search_by(|&(entry, _)| entry.cmp(owner))
            .ok()?;
        owner = catalog_struct_generated::RECORD_PARENTS[parent_index].1;
    }
}

/// Value enum type of `(owner, field)` (`0x15fe200` / `0x1601980`), walking `RECORD_PARENTS`.
fn catalog_field_value_enum(mut owner: &str, field: &str) -> Option<&'static str> {
    loop {
        if let Ok(index) = catalog_index_enums_generated::FIELD_VALUE_ENUMS
            .binary_search_by(|&(o, f, _)| (o, f).cmp(&(owner, field)))
        {
            return Some(catalog_index_enums_generated::FIELD_VALUE_ENUMS[index].2);
        }
        let parent_index = catalog_struct_generated::RECORD_PARENTS
            .binary_search_by(|&(entry, _)| entry.cmp(owner))
            .ok()?;
        owner = catalog_struct_generated::RECORD_PARENTS[parent_index].1;
    }
}

/// Enumerator name for numeric index `value` in `enum_name` (`0x15fdf20` / `0x4799e0`).
fn catalog_enum_name(enum_name: &str, value: u32) -> Option<&'static str> {
    let value = i32::try_from(value).ok()?;
    let index = catalog_index_enums_generated::ENUM_ENTRIES
        .binary_search_by(|&(e, v, _)| (e, v).cmp(&(enum_name, value)))
        .ok()?;
    Some(catalog_index_enums_generated::ENUM_ENTRIES[index].2)
}

/// Signed enumerator value for `name` in `enum_name` (`0x15fdf20` / `0x1601d00`).
fn catalog_enum_int(enum_name: &str, name: &str) -> Option<i32> {
    let start = catalog_index_enums_generated::ENUM_ENTRIES
        .partition_point(|&(e, _, _)| e < enum_name);
    catalog_index_enums_generated::ENUM_ENTRIES[start..]
        .iter()
        .take_while(|&&(e, _, _)| e == enum_name)
        .find(|&&(_, _, entry)| entry.eq_ignore_ascii_case(name))
        .map(|&(_, value, _)| value)
}

/// Numeric index value for enumerator `name` in `enum_name` (`0x15fdf20` / `0x1601d00`).
fn catalog_enum_value(enum_name: &str, name: &str) -> Option<u32> {
    catalog_enum_int(enum_name, name).and_then(|value| u32::try_from(value).ok())
}

/// Default bit (`"0"` / `"1"`) of `CFlagArray` field `(owner, field)` at bit `index`, walking `RECORD_PARENTS`.
fn flag_array_default(mut owner: &str, field: &str, index: u32) -> Option<&'static str> {
    if index >= 128 {
        return None;
    }
    let enum_name = catalog_field_index_enum(owner, field)?;
    catalog_enum_name(enum_name, index)?;
    loop {
        if let Ok(pos) = catalog_defaults_generated::FLAG_ARRAY_DEFAULTS
            .binary_search_by(|&(o, f, _)| (o, f).cmp(&(owner, field)))
        {
            let mask = catalog_defaults_generated::FLAG_ARRAY_DEFAULTS[pos].2;
            return Some(if (mask >> index) & 1 != 0 { "1" } else { "0" });
        }
        let parent_index = catalog_struct_generated::RECORD_PARENTS
            .binary_search_by(|&(entry, _)| entry.cmp(owner))
            .ok()?;
        owner = catalog_struct_generated::RECORD_PARENTS[parent_index].1;
    }
}

/// Default text of fixed-size inline array field `(owner, field)` at `index`, walking `RECORD_PARENTS`.
fn fixed_array_default(mut owner: &str, field: &str, index: u32) -> Option<&'static str> {
    // 0x4a8410 -> 0x61eb00 initializes the three SAccumulatedFixed
    // values on the secondary record at +0x248, +0x268 and +0x288.
    if (owner, field) == ("CEffectDamage", "LeechFraction") && index < 3 {
        return Some("0");
    }
    loop {
        if let Ok(pos) = catalog_defaults_generated::FIXED_ARRAY_ELEMENT_DEFAULTS
            .binary_search_by(|&(o, f, i, _)| (o, f, i).cmp(&(owner, field, index)))
        {
            return Some(catalog_defaults_generated::FIXED_ARRAY_ELEMENT_DEFAULTS[pos].3);
        }
        let parent_index = catalog_struct_generated::RECORD_PARENTS
            .binary_search_by(|&(entry, _)| entry.cmp(owner))
            .ok()?;
        owner = catalog_struct_generated::RECORD_PARENTS[parent_index].1;
    }
}

/// Catalog constants (`<const id="$Name" value=".."/>`, top-level records of class `const`) replace every
/// field and attribute value that is exactly `$Name`, across all loaded layers; a later definition overrides
/// an earlier one and a constant may name another constant. Constants with `evaluateAsExpression` are left in
/// place: their arithmetic is not ported, so a value that uses one stays visibly unresolved.
fn resolve_catalog_constants(
    layers: Vec<Arc<[CatalogRecord]>>,
) -> Result<Vec<Arc<[CatalogRecord]>>, StartupWorldError> {
    let mut definitions = BTreeMap::<Arc<str>, (Arc<str>, bool)>::new();
    for record in layers.iter().flat_map(|layer| layer.iter()) {
        if !record.class.eq_ignore_ascii_case("const") {
            continue;
        }
        let field = |name: &str| {
            record
                .fields
                .iter()
                .rev()
                .find(|(key, _)| key.as_ref() == name)
                .map(|(_, value)| value.clone())
        };
        if let Some(value) = field("Value") {
            let expression = field("EvaluateAsExpression").is_some_and(|flag| flag.as_ref() == "1");
            definitions.insert(record.id.clone(), (value, expression));
        }
    }
    if definitions.is_empty() {
        return Ok(layers);
    }
    let resolver = ConstResolver {
        longest: definitions.keys().map(|name| name.len()).max().unwrap_or(0),
        definitions,
        cache: RefCell::new(BTreeMap::new()),
    };
    let resolve = |value: &Arc<str>| -> Result<Option<Arc<str>>, StartupWorldError> {
        if !value.contains('$') {
            return Ok(None);
        }
        let text = resolver.substitute(value, 0)?;
        Ok((text.as_str() != value.as_ref()).then(|| Arc::from(text)))
    };
    let mentions = |record: &CatalogRecord| {
        record.fields.iter().any(|(_, value)| value.contains('$'))
            || record
                .nodes
                .iter()
                .any(|node| node.attributes.iter().any(|(_, value)| value.contains('$')))
    };
    layers
        .into_iter()
        .map(|layer| {
            if !layer.iter().any(|record| mentions(record)) {
                return Ok(layer);
            }
            layer
                .iter()
                .map(|record| {
                    if record.class.eq_ignore_ascii_case("const") || !mentions(record) {
                        return Ok(record.clone());
                    }
                    let mut record = record.clone();
                    record.fields = record
                        .fields
                        .iter()
                        .map(|(key, value)| Ok((key.clone(), resolve(value)?.unwrap_or_else(|| value.clone()))))
                        .collect::<Result<Vec<_>, StartupWorldError>>()?
                        .into();
                    record.nodes = record
                        .nodes
                        .iter()
                        .map(|node| {
                            let mut node = node.clone();
                            node.attributes = node
                                .attributes
                                .iter()
                                .map(|(key, value)| {
                                    Ok((key.clone(), resolve(value)?.unwrap_or_else(|| value.clone())))
                                })
                                .collect::<Result<Vec<_>, StartupWorldError>>()?
                                .into();
                            Ok(node)
                        })
                        .collect::<Result<Vec<_>, StartupWorldError>>()?
                        .into();
                    Ok(record)
                })
                .collect::<Result<Vec<_>, StartupWorldError>>()
                .map(Into::into)
        })
        .collect()
}

/// Catalog constant substitution (Base98785 `0x1611e10`): while a value contains a constant's name, the longest one
/// found is replaced by the constant's text. An `evaluateAsExpression` constant's text is substituted the same way,
/// evaluated (`0x1ef5880`) and written back in the short fixed form (`0x286690`), so nested expressions round through
/// text at every level. A constant whose expression the engine cannot evaluate stays unreplaced.
struct ConstResolver {
    definitions: BTreeMap<Arc<str>, (Arc<str>, bool)>,
    longest: usize,
    cache: RefCell<BTreeMap<Arc<str>, Option<String>>>,
}

impl ConstResolver {
    fn substitute(&self, text: &str, depth: usize) -> Result<String, StartupWorldError> {
        if depth > 64 {
            return Err(data(format!("catalog constant nesting too deep in {text:?}")));
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('$') {
            out.push_str(&rest[..at]);
            let tail = &rest[at..];
            let found = (2..=self.longest.min(tail.len()))
                .rev()
                .filter(|&end| tail.is_char_boundary(end))
                .find_map(|end| self.definitions.get_key_value(&tail[..end]));
            let Some((name, _)) = found else {
                out.push('$');
                rest = &tail[1..];
                continue;
            };
            match self.value(name, depth + 1)? {
                Some(value) => out.push_str(&value),
                None => out.push_str(name),
            }
            rest = &tail[name.len()..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn value(&self, name: &Arc<str>, depth: usize) -> Result<Option<String>, StartupWorldError> {
        if let Some(value) = self.cache.borrow().get(name) {
            return Ok(value.clone());
        }
        let (text, expression) = &self.definitions[name];
        let text = self.substitute(text, depth)?;
        let value = if *expression {
            hots_replay_core::catalog_value::evaluate_expression(&text)
                .map(hots_replay_core::catalog_value::format_fixed_short)
        } else {
            Some(text)
        };
        self.cache.borrow_mut().insert(name.clone(), value.clone());
        Ok(value)
    }
}

fn world_start_effect_classes() -> &'static [&'static str] {
    replay_effects::EFFECT_CLASSES
}

fn world_start_validator_classes() -> &'static [&'static str] {
    replay_effects::VALIDATOR_CLASSES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::CatalogNode;

    #[test]
    fn numeric_index_resolves_enum_indexed_array_entry() {
        let record = CatalogRecord {
            class: Arc::from("CBehaviorBuff"),
            id: Arc::from("MuradinAvatar"),
            parent: None,
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from([
                CatalogNode {
                    path: Arc::from(""),
                    parent: None,
                    attributes: Arc::from([(Arc::from("id"), Arc::from("MuradinAvatar"))]),
                },
                CatalogNode {
                    path: Arc::from("Modification"),
                    parent: Some(0),
                    attributes: Arc::from([]),
                },
                CatalogNode {
                    path: Arc::from("Modification.VitalMaxArray"),
                    parent: Some(1),
                    attributes: Arc::from([
                        (Arc::from("index"), Arc::from("Life")),
                        (Arc::from("value"), Arc::from("500")),
                    ]),
                },
                CatalogNode {
                    path: Arc::from("Modification.VitalMaxArray"),
                    parent: Some(1),
                    attributes: Arc::from([
                        (Arc::from("index"), Arc::from("Energy")),
                        (Arc::from("value"), Arc::from("50")),
                    ]),
                },
            ]),
        };
        let layer: Arc<[CatalogRecord]> = Arc::from([record]);
        let catalog = ScriptCatalog::new(&[layer]);
        assert_eq!(
            catalog.get("Behavior", "MuradinAvatar", "Modification.VitalMaxArray[0]"),
            Ok("500")
        );
        assert_eq!(
            catalog.get("Behavior", "MuradinAvatar", "Modification.VitalMaxArray[Life]"),
            Ok("500")
        );
        assert_eq!(
            catalog.get("Behavior", "MuradinAvatar", "Modification.VitalMaxArray[2]"),
            Ok("50")
        );
        // Shields is not authored: the constructor default (catalog_defaults_generated) answers.
        assert_eq!(
            catalog.get("Behavior", "MuradinAvatar", "Modification.VitalMaxArray[1]"),
            catalog.get("Behavior", "MuradinAvatar", "Modification.VitalMaxArray[Shields]")
        );
        assert!(catalog.get("Behavior", "MuradinAvatar", "Modification.VitalMaxArray[1]").is_ok());
    }

    #[test]
    fn constructor_defaults_resolve_accumulated_flags_and_fixed_arrays() {
        let empty = |class: &str, id: &str| CatalogRecord {
            class: Arc::from(class),
            id: Arc::from(id),
            parent: None,
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from([CatalogNode {
                path: Arc::from(""),
                parent: None,
                attributes: Arc::from([(Arc::from("id"), Arc::from(id))]),
            }]),
        };
        let layer: Arc<[CatalogRecord]> = Arc::from([
            empty("CEffectDamage", "XalatathShadowMarkToxicMarkDamage"),
            empty("CMount", "DefaultMount"),
            empty("CHero", "TestHero"),
            empty("CUnit", "TestUnit"),
            empty("CModel", "FailedModel"),
        ]);
        let catalog = ScriptCatalog::new(&[layer]);
        let damage = |field| catalog.get("Effect", "XalatathShadowMarkToxicMarkDamage", field);
        assert_eq!(damage("AmountArray[Quest]"), Ok("0"));
        assert_eq!(damage("AmountArray[0]"), Ok("0"));
        assert!(damage("AmountArray[1]").is_err());
        for vital in ["Life", "Shields", "Energy", "0", "1", "2"] {
            assert_eq!(catalog.get("Effect", "XalatathShadowMarkToxicMarkDamage", &format!("LeechFraction[{vital}]")), Ok("0"));
        }
        assert!(damage("LeechFraction[3]").is_err());
        assert_eq!(
            catalog.get("Effect", "XalatathShadowMarkToxicMarkDamage", "Amount"),
            Ok("0")
        );
        assert_eq!(catalog.get("Mount", "DefaultMount", "Attached"), Ok("1"));
        assert_eq!(catalog.get("Mount", "DefaultMount", "VOArray[0]"), Ok(""));
        assert_eq!(catalog.get("Hero", "TestHero", "Role"), Ok("0"));
        assert_eq!(catalog.get("Hero", "TestHero", "Flags[Flyer]"), Ok("0"));
        assert_eq!(catalog.get("Unit", "TestUnit", "Facing"), Ok("0"));
        assert_eq!(
            catalog.catalog_default("Hero", "TestHero", "HeroAbilArray[0].Flags[ShowInHeroSelect]"),
            Some("0")
        );
        assert_eq!(
            catalog.catalog_default("Mount", "DefaultMount", "CreationActorMessageArray[0].Context"),
            Some("0")
        );
        assert!(catalog.get("Model", "FailedModel", "Flags[Wait]").is_err());
    }

    #[test]
    fn enum_typed_field_converts_via_schema_enum_table() {
        let talent = CatalogRecord {
            class: Arc::from("CTalent"),
            id: Arc::from("LeoricMasteryConsumeVitalitySkeletalSwing"),
            parent: None,
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from([
                CatalogNode {
                    path: Arc::from(""),
                    parent: None,
                    attributes: Arc::from([(
                        Arc::from("id"),
                        Arc::from("LeoricMasteryConsumeVitalitySkeletalSwing"),
                    )]),
                },
                CatalogNode {
                    path: Arc::from("AbilityModificationArray"),
                    parent: Some(0),
                    attributes: Arc::from([]),
                },
                CatalogNode {
                    path: Arc::from("AbilityModificationArray.Modifications"),
                    parent: Some(1),
                    attributes: Arc::from([]),
                },
                CatalogNode {
                    path: Arc::from("AbilityModificationArray.Modifications.Type"),
                    parent: Some(2),
                    attributes: Arc::from([(Arc::from("value"), Arc::from("FlatModification"))]),
                },
            ]),
        };
        let hero = CatalogRecord {
            class: Arc::from("CHero"),
            id: Arc::from("TestHero"),
            parent: None,
            unit_name: None,
            fields: Arc::from([
                (Arc::from("Role"), Arc::from("Warrior")),
                (Arc::from("Universe"), Arc::from("Unknown")),
            ]),
            actions: Arc::from([]),
            nodes: Arc::from([CatalogNode {
                path: Arc::from(""),
                parent: None,
                attributes: Arc::from([(Arc::from("id"), Arc::from("TestHero"))]),
            }]),
        };
        let layer: Arc<[CatalogRecord]> = Arc::from([talent, hero]);
        let catalog = ScriptCatalog::new(&[layer]);
        let raw = catalog
            .get(
                "Talent",
                "LeoricMasteryConsumeVitalitySkeletalSwing",
                "AbilityModificationArray[0].Modifications[0].Type",
            )
            .expect("authored Type");
        assert_eq!(raw, "FlatModification");
        assert_eq!(
            catalog.field_int(
                "Talent",
                "LeoricMasteryConsumeVitalitySkeletalSwing",
                "AbilityModificationArray[0].Modifications[0].Type",
                raw,
            ),
            Some(2)
        );
        assert_eq!(catalog.field_int("Hero", "TestHero", "Role", "Warrior"), Some(0));
        assert_eq!(catalog.field_int("Hero", "TestHero", "Universe", "Unknown"), Some(-1));
        assert_eq!(
            catalog.field_int(
                "Hero",
                "TestHero",
                "LevelScalingArray[0].Modifications[0].Catalog",
                "Effect",
            ),
            Some(29)
        );
        assert_eq!(catalog.field_int("Hero", "TestHero", "Role", "0"), Some(0));
        assert_eq!(catalog.field_int("Hero", "TestHero", "Role", "NotAnEnum"), None);
    }
}

// 0x2067420 and 0xc3e890 use a quarter-turn-biased binary angle.
// Truncate the unsigned magnitude before restoring the sign.
fn polar_offset(table: &hots_replay_core::engine_math::SinTable, angle: u32, length: i32) -> [i32; 2] {
    use hots_replay_core::engine_math::{mul, sin_binary};
    [angle, angle.wrapping_sub(0x2000)].map(|a| {
        let binary = a << 17;
        let sign = (binary as i32) >> 31;
        let sine = ((sin_binary(table, binary) >> 18) ^ sign).wrapping_sub(sign);
        mul(length, sine)
    })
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
