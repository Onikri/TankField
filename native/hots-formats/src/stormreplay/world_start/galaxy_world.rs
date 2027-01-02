//! Script-facing data from the launched replay. The native dispatcher stops
//! when it reaches a simulation operation whose live state is still missing.

#[path = "crc_catalog.rs"]
mod crc_catalog;
#[path = "crc_clients.rs"]
mod crc_clients;
#[path = "crc_banks.rs"]
mod crc_banks;
#[path = "crc_manager.rs"]
mod crc_manager;
#[path = "crc_pending.rs"]
mod crc_pending;

#[path = "ai_lanes.rs"]
mod ai_lanes;

use super::{
    effect_persistent::{self, PersistentPool},
    presentation::Presentation,
    region::Region,
    replay_effects::{self, BuffSource},
    script_catalog_path,
    unit_pool::{Unit, UnitPool},
    StartupWorld, UserValue, LOADOUT_FIELDS,
};
use crate::stormreplay::{GameCommand, ReplayEvent, SelectionMask};
use hots_replay_core::{
    engine_math,
    galaxy_compile::Abi,
    galaxy_natives::{
        self, NativeHost, OwnerHost, ScriptError, ScriptPoint, UNIT_CREATE_IGNORE_ISLANDS,
        UNIT_CREATE_IGNORE_PLACEMENT,
    },
    galaxy_runtime::{KeyInput, PingInput, NativeWorld, Object, Objects, RegionChange},
    random::{EngineRandom, RandomTable, GALAXY_STREAM, STREAM_COUNT},
    sync_checksum::{ClientSync, RngSync},
    tick::GameClock,
    unit_create::ACTOR_STREAM,
    unit_grid::{CircleSearch, SEARCH_LIMIT},
};
use crate::stormmap::CatalogRecord;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const CURRENT_SELECTION: u8 = 10;

// Base98785 0x2062510 selects the short format (0x286690) for negative precision.
fn galaxy_fixed_string(value: i32, precision: i32) -> String {
    if precision >= 0 {
        let sign = if value < 0 { "-" } else { "" };
        let magnitude = u64::from(value.unsigned_abs());
        let digits = precision.min(12) as usize;
        let scale = 10u128.pow(digits as u32);
        let decimal = (u128::from(magnitude) * scale + 2048) / 4096;
        let whole = decimal / scale;
        if digits == 0 {
            return format!("{sign}{whole}");
        }
        let fraction = decimal % scale;
        return format!("{sign}{whole}.{fraction:0digits$}");
    }

    hots_replay_core::catalog_value::format_fixed_short(value)
}

// Scalar defaults come from the Base98785 catalog constructors via ScriptCatalog::catalog_default.

/// An entry of the region tracker (`0xb4add0`, 0x40 bytes): `+0` the region handle, `+4` the registrations,
/// `+8` set until the first pass scanned the region's box (`+4`, the registration count, only matters to removal), `+0x20` the units inside. The unit-attached offsets
/// `+0xc..+0x1c` stay 0 for `TriggerAddEventUnitRegion` (`0xadcb20` passes zeros).
struct WatchedRegion {
    registrations: u32,
    handle: u32,
    unscanned: bool,
    inside: Vec<u32>,
}

/// Writes to a custom score retain their game time for CScoreValueSnapshot.
#[derive(Default)]
struct ScoreHistory(Vec<(i32, u32)>);

impl ScoreHistory {
    fn set(&mut self, time: i32, value: u32) {
        if let Some((_, last)) = self.0.last_mut().filter(|(at, _)| *at == time) {
            *last = value;
        } else {
            self.0.push((time, value));
        }
    }

    fn at(&self, time: i32) -> u32 {
        let end = self.0.partition_point(|(at, _)| *at <= time);
        self.0[..end].last().map_or(0, |&(_, value)| value)
    }

    fn delta(&self, now: i32, seconds: i32, count: i32) -> Result<u32, String> {
        let step = seconds.checked_mul(4096).filter(|&v| v > 0).ok_or("invalid score interval")?;
        let span = step.checked_mul(count).filter(|&v| v > 0).ok_or("invalid score window")?;
        let sample = now - now.rem_euclid(step);
        Ok(self.at(sample).wrapping_sub(self.at(sample.saturating_sub(span))))
    }
}

/// The fields of one `.hsim` 64-byte unit record, reconstructed from the pure
/// Rust world. `type_id` is not included: the engine's numeric catalog type id
/// (`type record + 0x48`) is an engine-internal index table not present in the
/// standalone Rust catalogs; callers map `type_name` or emit `0xFFFFFFFF`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HsimUnit {
    pub index: u16,
    pub flags: u16,
    pub tag: u32,
    pub type_name: String,
    /// The type's link index in the Unit catalog (`+0x40` of the link, `+2` of the unit's link word).
    pub type_id: Option<u16>,
    pub player: u8,
    pub control_player: u8,
    pub movement_state: u8,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub facing: i32,
    pub vx: i32,
    pub vy: i32,
    pub life_max: i32,
    pub life_damage: i32,
    pub shield_max: i32,
    pub shield_damage: i32,
    pub energy_max: i32,
    pub energy: i32,
}

pub struct ReplayNativeWorld<'a> {
    startup: &'a StartupWorld,
    client: ClientSync,
    client_crc: Option<crc_clients::Clients>,
    banks_crc: crc_banks::Banks,
    /// The game object's own fields (CRC word +0x10); `None` once an input of them is not supported.
    game_object: Option<super::crc_game::GameObject>,
    /// Players whose loop-zero leave `0x9de8e0` has run (its clear of the player record's "playing" bit `+0`).
    /// The client mask already lost the user at startup; the record keeps the bit until then (after `InitMap`).
    loop_zero_left: u16,
    /// `STriggerSoundtrackDoneEvent`s applied this loop: (player, soundtrack link index), for the runtime.
    soundtracks_done: Vec<(u8, u16)>,
    sound_offsets: Vec<(u8, u32)>,
    ability_costs: super::ability_costs::Costs,
    event_registry: Option<Box<hots_replay_core::sync_checksum::subsystems::EventRegistry>>,
    upgrade_generation: u32,
    selection_banks: hots_replay_core::sync_checksum::subsystems::Selections,
    user_selection: [BTreeSet<u32>; 16],
    player_selection: [BTreeSet<u32>; 16],
    /// For each listener, the players whose ping notifications are muted.
    muted_pings: [u16; 16],
    /// Ground movement (wave 9): built at the first move order (`unit_motion`).
    motion: Option<super::unit_motion::Motion>,
    /// The navigation manager of `motion`, which effects read while the motion runs them.
    pathing: Option<super::unit_motion::Pathing>,
    order_serial: hots_replay_core::sync_checksum::subsystems::OrderSerial,
    last_script_order: Option<(i32, u32, String, u8)>,
    /// The region tracker `[0x36e00f8]`: its regions (`+0x10`, count `+0`) and the units to test (`+0x30`).
    watched_regions: Vec<WatchedRegion>,
    region_candidates: Vec<u32>,
    /// Trigger events raised outside a native: (registering native, what raised it), for the runtime to refuse
    /// when a script listens.
    trigger_events: Vec<(hots_replay_core::galaxy_runtime::ScriptEvent, String)>,
    random: &'a RandomTable,
    streams: [EngineRandom; STREAM_COUNT],
    audio_random: EngineRandom,
    audio_draws: u64,
    periodic_effects: usize,
    persistents: PersistentPool,
    units: UnitPool,
    map_units: BTreeMap<u64, u32>,
    map_registry: Option<Vec<u32>>,
    map_points: BTreeMap<u32, u32>,
    map_regions: BTreeMap<u32, u32>,
    /// The DataTables by scope: `DATA_GLOBAL`, `DATA_THREADLESS`, a thread (record `+0x130`), `DATA_EVENT | event`.
    data: BTreeMap<u64, super::data_table::DataTable>,
    /// The generic event each thread record holds (`+0x10`), for `DataTableGet`.
    thread_event: BTreeMap<u64, u64>,
    catalog_names: BTreeMap<u32, &'a str>,
    catalog_vital_max: BTreeMap<(u8, String, usize), i32>,
    /// Per-player copies of the effect records `player_catalog` changes ([`PlayerEffectRecords`]).
    player_effect_records: PlayerEffectRecords,
    custom_scores: BTreeMap<(u32, String), ScoreHistory>,
    player_catalog: BTreeMap<(u32, String, String, String), String>,
    /// `CatalogLinkReplace` table (`0x1464740` on `[0x3c78b18] + 0x5e8 + 0x290`): player, catalog family, link.
    link_replacements: BTreeMap<(u8, &'a str, String), String>,
    /// `[0x3b76c50]`: the empty unit group made at game start (`0x1ce60e0`).
    map_unit_group_handle: Option<u32>,
    /// The transmission list `[0x2f6fb80]` (CRC word 0xec).
    transmissions: super::transmissions::Transmissions,
    /// A thread's last sent transmission (thread record `+0x68`, cleared by each send `0x20db340`).
    transmission_last: BTreeMap<u64, u32>,
    upgrades: BTreeMap<(u32, String), u8>,
    hero_ability_flags: BTreeMap<u32, &'a str>,
    presentation: Presentation,
    manager_crc: crc_manager::ManagerState,
    /// Per script context (see [`Self::context`]): the block's last created unit (`+0x2c`) and unit group
    /// (`+0x38`, one reference).
    last_units: BTreeMap<u64, (u32, u32)>,
    /// The threads run outside any trigger entry: `lib*_InitLib` and `InitMap` (`0x6ac300` calls them through
    /// `0x28e4cc0`). Their natives use the block at `0x2f6fc50`, which nothing releases.
    entryless: BTreeSet<u64>,
    filter_names: BTreeMap<u32, &'a str>,
    unit_flags: BTreeMap<u32, &'a str>,
    game_speed: Option<u32>,
    game_speed_locked: bool,
    score_timer: u32,
    null_unit_event_invalid: bool,
    banks: BTreeMap<(u32, String), u32>,
    bank_loads: Vec<(u32, String)>,
    last_banks: BTreeMap<u64, u32>,
    bank_values: BTreeMap<(u32, String, String), (i32, bool)>,
    alliances: BTreeMap<(u32, u32, u32), bool>,
    player_colors: [Option<u8>; 16],
    player_allow_ai: u16,
    players_under_ai: u16,
    returning_players: u16,
    ai_game_started: bool,
    /// Units placed into the pathing (`+0x38 & 0x40`, `0x990d50` for the map placements) and their footprint.
    placed_footprints: BTreeMap<u32, hots_replay_core::navmesh_build::UnitFootprint>,
    ai_difficulty: [Option<u32>; 16],
    ai_controllers: BTreeMap<u32, String>,
    ai_programs: BTreeMap<String, super::ai_tree::Tree>,
    ai_state: BTreeMap<u32, super::ai_tree::Controller>,
    /// Frames of the period trees by path, their instances by unit, and the scheduler counters
    /// (`mgr+0x220 + 4p`, `0x1cf11e0`).
    ai_layouts: BTreeMap<String, super::ai_unit::Layout>,
    unit_ai: BTreeMap<u32, super::ai_unit::Instance>,
    unit_ai_counters: [u32; 17],
    /// The script's `const int` values (`0x206c190` reads the AI custom value indexes by name).
    script_int_constants: BTreeMap<String, i32>,
    ai_team_cursor: usize,
    ai_unit_phase: bool,
    /// AI team representatives (`0x3b760c0 +0x58/+0x68`), `(player, unit)` in insertion order.
    ai_team_representatives: Vec<(u32, u32)>,
    /// Talent tree hero level per player (`0x3678230`), written by SetTalentTreeHeroLevel.
    talent_tree_levels: [u32; 16],
    /// 0x3677a30, zero-based CHero.TalentTreeArray indices by player and tier.
    selected_talents: [[Option<u32>; 32]; 16],
    /// Player +0x188. Set independently by PlayerAddTalent.
    learned_talents: [BTreeSet<String>; 16],
    ability_disables: BTreeSet<(u32, String)>,
    /// Enabled talent tiers (`0x3678270`); the world reset 0x986f30 -> 0xb10c10 -> 0xb103f0
    /// enables all 32.
    talent_tiers_enabled: u32,
    ai_player_units: Vec<u32>,
    ai_danger_units: Vec<u32>,
    ai_lane_cores: BTreeMap<u8, u32>,
    /// The AI state the word `0xd0` hashes (`0x3b760c0`).
    ai_state_0d0: ai_lanes::AiState,
    /// AI points of interest (`[0x3b76c48]`, 0x30-byte entries appended by `0x1cee700`), in insertion order.
    ai_interests: Vec<AiInterest>,
    player_loadouts: [[String; LOADOUT_FIELDS.len()]; 16],
    player_hero_units: [u32; 16],
    death_timers: [u32; 16],
    /// Per-player camera tuple committed by `0xb60110` -> `0x9e0ae0` at the start of a loop.
    player_camera_commit: [[u32; 5]; 16],
    player_follow_commit: [bool; 16],
    /// Builtin score array at `CPlayer+0x230` (`EScoreValue`, 40 qwords per player).
    player_scores: std::cell::RefCell<PlayerScores>,
    crcw_54_static: Option<super::crcw_54::StaticData>,
    clock_pause: u32,
    lanes: BTreeMap<u32, Lane>,
    lane_calc: LaneClosestData,
    explored: [Vec<bool>; 16],
    /// Set once the loop steps (0x983100) begin: only they walk the revealers (0xaed480 at 0x985910); the initial
    /// phase 0x986a40 runs the trigger logic (0xac0c90 at 0x986cfa) without that walk.
    loop_steps: bool,
    last_revealers: BTreeMap<u64, u32>,
    vision: super::vision::VisionGrid,
    game_time: i32,
    mission_time: i32,
    next_stat_id: u32,
    last_stat_ids: BTreeMap<u64, u32>,
    stat_pending: BTreeMap<u32, StatEvent>,
    stat_sent: BTreeMap<String, u32>,
}

struct StatEvent {
    name: String,
    fields: BTreeMap<(&'static str, String), Value>,
}

struct PlayerScores {
    values: [[u64; 40]; 16],
    applied: usize,
    /// `CPlayer+0x110` of each player, kept in the order the units were added.
    revivable: [Vec<u32>; 16],
    /// `CPlayer+8` of each player: the client's camera target last seen, the value the player holds and the
    /// count of `CameraPan` calls applied to it.
    camera: [Option<([u32; 2], [u32; 2], u32)>; 16],
    /// Where the heroes and followed units stood when the previous loop ended: the player update `0x9e2290` runs
    /// before the loop moves them.
    stood: BTreeMap<u32, [i32; 2]>,
}

impl Default for PlayerScores {
    fn default() -> Self {
        Self { values: [[0; 40]; 16], applied: 0, revivable: Default::default(), camera: [None; 16], stood: BTreeMap::new() }
    }
}

/// Case addresses of `UnitSetState`'s jump table (`0x2057b58`), states 8..=35; `0x2057b44` is the no-op.
const UNIT_SET_STATE_TARGETS: [u32; 28] = [
    0x20578b8, 0x20578d4, 0x2057907, 0x205793f, 0x205795b, 0x2057b44, 0x2057b44, 0x2057b44, 0x2057977,
    0x2057993, 0x20579af, 0x20579cb, 0x20579ff, 0x2057a1b, 0x2057b44, 0x2057b44, 0x2057a37, 0x2057a56,
    0x2057a75, 0x2057b44, 0x2057b44, 0x2057a91, 0x2057aad, 0x2057ac9, 0x2057ae5, 0x2057b01, 0x2057b1d,
    0x2057b39,
];

/// One AI point of interest (`0x1d51d40`): the key of `0x20cafc0` plus radius, duration and index. Radius,
/// duration and index are read by the AI goal pass, which the replay world does not run yet.
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct AiInterest {
    unit: u32,
    point: [i32; 2],
    goal: String,
    team: u32,
    radius: i32,
    duration: i32,
    index: u32,
}

#[derive(Default)]
pub(super) struct Lane {
    pub(super) waypoints: Vec<[i32; 2]>,
    pub(super) hero_min_chaos: u32,
    pub(super) hero_max_order: u32,
    pub(super) units: Vec<(u32, u32)>,
}

/// Closest-lane-waypoint query result (`0x388a840..0x388a85c`), written by
/// `AILaneWaypointCalcClosestDataForLane` (`0x1cfcab0`) and read by the four
/// `AILaneWaypointGetCalcData*` getters (`0x1cfd5a0`, `0x1cfd5b0`, `0x1cfd780`, `0x1cfd790`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LaneClosestData {
    /// `0x2f9a840`: zero-based lane index (`1cfcab0` stores `lane - 1`).
    pub(super) lane: u32,
    /// `0x2f9a844`/`0x2f9a848`: query point passed to `1cfcab0`.
    pub(super) query: [i32; 2],
    /// `0x2f9a84c`: rounded closest waypoint (`1cfcab0`).
    pub(super) closest_index: u32,
    /// `0x2f9a850`: adjacent waypoint.
    pub(super) secondary_index: u32,
    /// `0x2f9a854`/`0x2f9a858`: closest projected point.
    pub(super) closest_point: [i32; 2],
    /// `0x2f9a85c`.
    pub(super) closest_dist: i32,
}

impl Default for LaneClosestData {
    fn default() -> Self {
        Self {
            lane: 0,
            query: [-4096, -4096],
            closest_index: 0,
            secondary_index: 0,
            closest_point: [-4096, -4096],
            closest_dist: i32::MAX,
        }
    }
}

#[derive(Clone, Copy)]
struct SpawnSettings<'a> {
    colors: &'a [Option<u8>; 16],
    catalog: &'a BTreeMap<(u32, String, String, String), String>,
    vital_max: &'a BTreeMap<(u8, String, usize), i32>,
    effect_records: &'a PlayerEffectRecords,
}

/// The effect records a player's catalog copy changes, keyed by (player, effect id): one extra layer holding the
/// changed scalar fields, or why the change cannot be layered (an array or nested field that differs from the
/// shared record).
pub(super) type PlayerEffectRecords = BTreeMap<(u32, String), Result<CatalogRecord, String>>;

/// Builds [`PlayerEffectRecords`] from the player catalog writes of the `effect` family.
fn player_effect_records(
    catalog: &super::ScriptCatalog,
    writes: &BTreeMap<(u32, String, String, String), String>,
) -> PlayerEffectRecords {
    use crate::stormmap::CatalogNode;
    use std::sync::Arc;
    let mut grouped: BTreeMap<(u32, String), Vec<(&str, &str)>> = BTreeMap::new();
    for ((player, family, id, path), value) in writes {
        if family == "effect" {
            grouped.entry((*player, id.clone())).or_default().push((path.as_str(), value.as_str()));
        }
    }
    let mut records = BTreeMap::new();
    for ((player, id), fields) in grouped {
        let record = (|| -> Result<Option<CatalogRecord>, String> {
            let (class, _) = catalog.record_layers("effect", &id)?;
            let mut nodes = vec![CatalogNode { path: Arc::from(""), parent: None, attributes: Arc::from(Vec::new()) }];
            for (path, value) in fields {
                let base = catalog.get("effect", &id, path).ok();
                let same = base == Some(value)
                    || base.zip(Some(value)).is_some_and(|(a, b)| {
                        let (a, b) = (hots_replay_core::catalog_value::parse_fixed(a), hots_replay_core::catalog_value::parse_fixed(b));
                        a.is_some() && a == b
                    });
                if same {
                    continue;
                }
                if !path.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Err(format!("effect {id:?} player {player} catalog field {path} = {value:?}: needs nested player catalog layers"));
                }
                nodes.push(CatalogNode {
                    path: Arc::from(path),
                    parent: Some(0),
                    attributes: Arc::from(vec![(Arc::from("value"), Arc::from(value))]),
                });
            }
            if nodes.len() == 1 {
                return Ok(None);
            }
            Ok(Some(CatalogRecord {
                class: Arc::from(class),
                id: Arc::from(id.as_str()),
                parent: None,
                unit_name: None,
                fields: Arc::from(Vec::new()),
                actions: Arc::from(Vec::new()),
                nodes: Arc::from(nodes),
            }))
        })();
        match record {
            Ok(None) => {}
            Ok(Some(record)) => { records.insert((player, id), Ok(record)); }
            Err(error) => { records.insert((player, id), Err(error)); }
        }
    }
    records
}

/// The world state target filters and searches read ([`ReplayNativeWorld::view`]), borrowed apart from the
/// unit pool so effects that change units can search too.
#[derive(Clone, Copy)]
pub(super) struct SearchView<'a> {
    pub(super) startup: &'a StartupWorld,
    filter_names: &'a BTreeMap<u32, &'a str>,
    alliances: &'a BTreeMap<(u32, u32, u32), bool>,
    /// Upgrade levels per (player, upgrade) from `TechTreeUpgradeAddLevel`.
    upgrades: &'a BTreeMap<(u32, String), u8>,
    vision: Option<&'a super::vision::VisionGrid>,
    /// The navigation manager; `None` before the first crowd pass built it.
    pub(super) pathing: Option<&'a super::unit_motion::Pathing>,
    spawn: Option<SpawnSettings<'a>>,
    /// Each player's talent bits (player `+0x188`, set by `PlayerAddTalent`, `0x9db640`).
    talents: Option<&'a [BTreeSet<String>; 16]>,
}

impl<'a> SearchView<'a> {
    pub(super) fn unit_override(&self, owner: u8, kind: &str, field: &str) -> Option<&str> {
        self.spawn?.catalog.get(&(u32::from(owner), "unit".into(), kind.into(), field.into())).map(String::as_str)
    }

    #[cfg(test)]
    pub(super) fn for_test(
        startup: &'a StartupWorld,
        filter_names: &'a BTreeMap<u32, &'a str>,
        alliances: &'a BTreeMap<(u32, u32, u32), bool>,
        upgrades: &'a BTreeMap<(u32, String), u8>,
    ) -> SearchView<'a> {
        SearchView {
            startup,
            filter_names,
            alliances,
            upgrades,
            vision: None,
            pathing: None,
            spawn: None,
            talents: None,
        }
    }

    #[cfg(test)]
    pub(super) fn with_vision(mut self, vision: &'a super::vision::VisionGrid) -> Self {
        self.vision = Some(vision);
        self
    }

    /// The extra layer of effect `id` in `player`'s catalog copy (`0xb2f150` reads the record through
    /// `0x201f7b0` for the player `0x63f900` gives: the caster unit's owner `+0x5e`). `None` when the
    /// caster is unknown: then a copy of the record for any player is refused.
    pub(super) fn player_effect_layer(&self, player: Option<u32>, id: &str) -> Result<Option<&'a CatalogRecord>, String> {
        let Some(settings) = self.spawn else { return Ok(None) };
        let Some(player) = player else {
            return match settings.effect_records.keys().find(|(_, effect)| effect == id) {
                Some((player, _)) => Err(format!("effect {id:?} has a player {player} catalog copy but no caster player")),
                None => Ok(None),
            };
        };
        match settings.effect_records.get(&(player, id.to_owned())) {
            None => Ok(None),
            Some(Ok(record)) => Ok(Some(record)),
            Some(Err(error)) => Err(error.clone()),
        }
    }

    pub(super) fn vision(&self) -> Result<&super::vision::VisionGrid, String> {
        self.vision
            .ok_or_else(|| "SearchView has no vision grid attached".to_owned())
    }
    /// Whether `player` holds the talent `link` (bit of the link's index in player `+0x188`, `0xc7ab70`).
    pub(super) fn has_talent(&self, player: u32, link: &str) -> Result<bool, String> {
        let talents = self.talents.ok_or("SearchView has no player talents attached")?;
        Ok(talents.get(player as usize).is_some_and(|set| set.contains(link)))
    }
    /// The complete count of an upgrade tech entry for `player` (`0x9e76b0`, `+0xcc` per player): its level.
    pub(super) fn upgrade_level(&self, player: u32, upgrade: &str) -> u8 {
        self.upgrades.get(&(player, upgrade.to_owned())).copied().unwrap_or_default()
    }

    /// [`StartupWorld::shrub_source_near`] for the units of `units`.
    pub(super) fn shrub_source_near(&self, units: &UnitPool, point: [i32; 2]) -> Result<Option<String>, String> {
        self.startup
            .shrub_source_near(units.iter().map(|(_, unit)| (unit.unit_type.as_str(), unit.position)), point)
    }

    /// Whether `0x99dd60(unit, player, flags)` returns 4 (visible) for the circle search's flags `0xf`
    /// (`[0x2f3d5e0]`, passed at 0x9aa4a8):
    /// - bit 0: `+0x4c > 0`, `+0x3c & 0x10` or `+0x41 & 0x10` returns 0 — the search already refused such units;
    /// - the unit's owner `+0x44` is the player, or bit owner of `[0x35a1ee0 + player * 4]` is set: that is the
    ///   reverse alliance table `0x35a1ea0 + kind * 0x40` of kind 1, which `0x9a6bc0` keeps as the mirror of the
    ///   forward table `0x35a1c50` (bit `target` of `[kind][source]` ⇔ bit `source` of reverse `[kind][target]`) — 4;
    /// - otherwise the behavior query 25 (`+0x156 & 0x10`, `0xa58e90`) may still return 4; then flag bit 2 runs the
    ///   fog test only while the type's `FogVisibility` (`+0xe8`) is below Visible (3): `0x99e2d0` (fog of war) and
    ///   the revealed masks `0x99ee20` (`+0x28c | +0x290 |` query 23); flag bit 1 then sends a `Cloaked` unit
    ///   (filter word `+0x30` bit 30) to the detection mask `0x99e110` (`+0x27c | +0x280 |` query 10), 1 if undetected.
    /// The behavior queries, fog and detection are not modeled, so every case that reaches them is refused.
    /// Whether the unit type has a footprint (`CUnit.Footprint`, the CFootprint record `0x992e60` returns for a
    /// live unit; a behavior override at unit `+0x200` is not modeled by this world).
    pub(super) fn unit_has_footprint(&self, unit_type: &str) -> Result<bool, String> {
        self.startup.unit_has_footprint(unit_type)
    }

    pub(super) fn unit_visible_to(&self, unit: &Unit, player: u32) -> Result<bool, String> {
        let owner = u32::from(unit.owner);
        if owner == player || (owner < 16 && self.alliance_mask(1, owner) >> player & 1 != 0) {
            return Ok(true);
        }
        let revealed = |flag: &str| unit.buffs.values().flatten().any(|s| {
            let p = u32::from(s.caster_player);
            s.state == 0 && p < 16 && (p == player || self.alliance_mask(1, p) >> player & 1 != 0)
                && s.flags.get(flag) == Some(&true)
        });
        if revealed("ModifyFlags.Reveal") && (revealed("ModifyFlags.Detected") || !self.unit_filter_bit(unit, "Cloaked")?) {
            return Ok(true);
        }
        let fog = self.startup.unit_fog_visibility(&unit.unit_type)?;
        if fog < 3 {
            let grid = self.vision()?;
            let [x, y] = unit.position;
            let (cx, cy) = (x >> 12, y >> 12);
            if !grid.cell_visible(player, cx, cy)? {
                // 0x99fc70 -> 0x20345b0, no footprint. If the entire rectangle
                // is dark, the center-only flag cannot change the answer.
                let footprint = self.startup.unit_catalog.lookup(&unit.unit_type, |r| super::scalar(r, "Footprint"))
                    .map_err(|e| e.to_string())?;
                if unit.footprint.is_none() && footprint.unwrap_or("").is_empty() {
                    let r = (((unit.radius() as i64 - 0x100) * 0xb50) >> 12) as i32;
                    if r <= 0 || !grid.rect_visible([
                        (x - r) >> 12, (y - r) >> 12,
                        (x + r + 4095) >> 12, (y + r + 4095) >> 12,
                    ], player)? {
                        return Ok(false);
                    }
                }
            } else {
                // Even at a shrub boundary 0x640b50 accepts a visible neighbor
                // in the triangle selected by the fractional position.
                let (u, v) = (x & 4095, y & 4095);
                let (dx, dy) = match (v > u, u + v < 4096) {
                    (false, false) => (1, 0),
                    (false, true) => (0, -1),
                    (true, false) => (0, 1),
                    (true, true) => (-1, 0),
                };
                if grid.cell_visible(player, cx + dx, cy + dy)? && !self.unit_filter_bit(unit, "Cloaked")? {
                    return Ok(true);
                }
            }
            return Err(format!(
                "visibility of {:?} (FogVisibility {fog}) for player {player} needs the fog of war 0x99e2d0",
                unit.unit_type
            ));
        }
        if self.unit_filter_bit(unit, "Cloaked")? {
            return Err(format!(
                "visibility of cloaked {:?} for player {player} needs the detection mask 0x99e110",
                unit.unit_type
            ));
        }
        // Query 25 can only turn the result into 4, which it already is.
        Ok(true)
    }

    pub(super) fn unit_filter_bit(&self, unit: &Unit, name: &str) -> Result<bool, String> {
        let buff_flag = |name| {
            unit.buffs
                .values()
                .flatten()
                .filter(|stack| stack.state == 0)
                .filter_map(|stack| stack.flags.get(name))
                .any(|&value| value)
        };
        Ok(match name {
            "Dead" => !unit.is_alive(),
            "Hidden" | "Stasis" | "Hallucination" | "Passive" => buff_flag(name),
            // Bit 30 of the unit's filter word `+0x30`, set by 0x99d530 (0x99d643..0x99d6b6): the behavior state
            // `Cloak` (container `+0x148` bit 2: `EBehaviorState` 1, names at 0x2bee7b0, one bit up) or the
            // type's `FlagArray[Cloaked]` (`+0xdf & 8`, `EUnitFlag` 27, names at 0x2bf4b10), while the unit is
            // alive (`+0x39 & 6`), has no `SuppressCloak` (`+0x14e & 2`, state 48) and its type no
            // `FlagArray[Uncloakable]` (`+0xde & 4`, flag 18). The container states are those of enabled stacks.
            "Cloaked" => {
                let state = |flag: &str| {
                    unit.buffs
                        .values()
                        .flatten()
                        .filter(|stack| stack.state == 0)
                        .any(|stack| stack.flags.get(flag) == Some(&true))
                };
                (state("Cloak") || self.startup.unit_flag(&unit.unit_type, "Cloaked")?)
                    && unit.is_alive()
                    && !state("SuppressCloak")
                    && !self.startup.unit_flag(&unit.unit_type, "Uncloakable")?
            }
            // Bit 38 of `+0x30` (0x99d530, 0x99c9e8, 0x99c680): `+0x46 & 2` or the behavior state `Invulnerable`
            // (`+0x148 & 0x20`, `EBehaviorState` 4), unless `SuppressInvulnerability` (`+0x14f & 0x10`, state 59).
            // `+0x46 & 2` is the type's `FlagArray[Invulnerable]` (`+0xdf & 2`, `EUnitFlag` 25) until UnitSetState
            // state 8 (0x99c680) sets `+0x48 & 2`; that setter fails closed here.
            "Invulnerable" => {
                (self.startup.unit_flag(&unit.unit_type, name)? || buff_flag(name)) && !buff_flag("SuppressInvulnerability")
            }
            // Bit 45 (0x99d530 / UnitSetState 31): `+0x3f` bit 7 or the behavior state `OrdersPaused` (`+0x149 & 8`,
            // `EBehaviorState` 10), unless `SuppressOrderPause` (`+0x150 & 2`, state 64). Only UnitSetState 31 sets
            // `+0x3f` bit 7, and its setter fails closed here.
            "OrdersPaused" => buff_flag("OrdersPaused") && !buff_flag("SuppressOrderPause"),
            // Bit 50 (0x99d1f0): `+0x42` bit 7 (only UnitSetState 34, failing closed here) or the behavior state
            // `Silence` (`+0x149 & 2`, state 8), unless `SuppressSilence` (`+0x150 & 1`, state 63).
            "Silenced" => buff_flag("Silence") && !buff_flag("SuppressSilence"),
            "Creep"
            | "Tower"
            | "Minion"
            | "ImmuneToAOE"
            | "Merc"
            | "NoMinionAggro"
            | "ImmuneToSkillshots"
            | "Structure"
            | "ImmuneToFriendlyAbilities"
            | "Heroic"
            | "Summoned"
            | "User1"
            | "MapBoss"
            | "MapCreature"
            | "PhaseShifted"
            | "AITargetableStructure"
            | "IgnoredByTowerAI" => self.startup.unit_attribute(&unit.unit_type, name)?,
            "Worker" | "Missile" | "Destructible" | "PreventDefeat" | "PreventReveal" | "Item"
            | "Buried" | "Uncommandable" | "Unstoppable" | "Benign" | "Resistant" => {
                self.startup.unit_flag(&unit.unit_type, name)?
            }
            _ => {
                return Err(format!(
                    "target filter {name:?} needs live gameplay evaluation"
                ))
            }
        })
    }

    /// The bits `asked` of a filter: a required bit must be set, an excluded one clear.
    pub(super) fn filter_bits_pass(
        &self,
        unit: &Unit,
        required: u64,
        excluded: u64,
        asked: u64,
    ) -> Result<bool, String> {
        let mut flags = asked;
        while flags != 0 {
            let bit = flags.trailing_zeros();
            let mask = 1u64 << bit;
            flags &= !mask;
            let name = self
                .filter_names
                .get(&bit)
                .copied()
                .ok_or("unknown target filter bit")?;
            let enabled = self.unit_filter_bit(unit, name)?;
            if (required & mask != 0 && !enabled) || (excluded & mask != 0 && enabled) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `[0x35a1c50 + (kind * 16 + player) * 4]`: the start tables with every `PlayerSetAlliance` since
    /// (`0x9a6bc0` sets or clears bit `target` of `kind`/`source`).
    pub(super) fn alliance_mask(&self, kind: u32, player: u32) -> u32 {
        let start = self.startup.alliance_start[kind as usize][player as usize];
        self.alliances
            .range((player, kind, 0)..=(player, kind, 15))
            .fold(start, |mask, (&(_, _, target), &enabled)| {
                if enabled {
                    mask | 1 << target
                } else {
                    mask & !(1 << target)
                }
            })
    }

    /// `0x640aa0(filter, player)`: the owners a filter's excluded relation bits leave. Bit 1 (Player)
    /// drops the player; with any of bits 2..4, defeat = kind 7, passive = kind 0 without defeat,
    /// enemy = neither; bit 3 (Neutral) drops passive, bit 2 (Ally) defeat, bit 4 (Enemy) enemy - each
    /// without the player himself.
    pub(super) fn filter_owners(&self, excluded: u64, player: u32) -> u32 {
        let mut owners = u32::MAX;
        if excluded & 2 != 0 {
            owners &= !(1 << player);
        }
        if excluded & 0x1c != 0 {
            let defeat = self.alliance_mask(7, player);
            let passive = self.alliance_mask(0, player) & !defeat;
            let enemy = !(passive | defeat);
            for (bit, mask) in [(3, passive), (2, defeat), (4, enemy)] {
                if excluded >> bit & 1 != 0 {
                    owners &= !(mask & !(1 << player));
                }
            }
        }
        owners
    }


    /// The filter bit of a target filter name (`filter_names`, from the ABI).
    pub(super) fn filter_bit(&self, name: &str) -> Option<u32> {
        self.filter_names.iter().find(|(_, &n)| n == name).map(|(&bit, _)| bit)
    }

    /// `0x9aa620(search, player)` after the filter went to `+0x68` / `+0x70`: excluded or required Hidden (36) /
    /// Missile (21) test element bits 31 / 30, the owners are `0x640aa0`'s, the searcher `+0x64` the player.
    /// For any player (`0x9aa6b0`) it is not ported.
    fn apply_search_filter(
        &self,
        search: &mut CircleSearch,
        required: u64,
        excluded: u64,
        player: u32,
    ) -> Result<(), String> {
        if player > 15 {
            return Err("a filtered unit search for any player needs 0x9aa6b0".into());
        }
        for (bit, element) in [(36, 31), (21, 30)] {
            if (required | excluded) >> bit & 1 != 0 {
                search.flag_mask |= 1 << element;
                search.flag_value =
                    search.flag_value & !(1 << element) | u32::from(excluded >> bit & 1 == 0) << element;
            }
        }
        search.owners = self.filter_owners(excluded, player);
        Ok(())
    }

    /// `0x20c5640(player, alliance, region, filter, count, &group)` for `UnitGroupAlliance` (`0x20c70a0`): a
    /// region (kind 0xd) is searched as the rectangle of its bounds (`0xac3500` -> `0x9a8370`, not clamped), the
    /// filter (kind 0x15, else none) loses bits 1..4 when an alliance is given and gains the excluded bits of
    /// the alliance (1: 0x18, 2: 0xe, 3: 0x1a, 4: 2); each unit `0x9aa3d0` passes must have its position in the
    /// region (`0x20c7160` -> `0xac4730(.., 1, 0)`), until `count` (when > 0) is reached.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn region_units(
        &self,
        units: &UnitPool,
        region: &Region,
        filter: (u64, u64),
        alliance: u32,
        player: u32,
        count: u32,
        map_size: [i32; 2],
    ) -> Result<Vec<u32>, String> {
        let (mut required, mut excluded) = filter;
        if alliance != 0 {
            required &= !0x1e;
            excluded &= !0x1e;
        }
        excluded |= match alliance {
            1 => 0x18,
            2 => 0xe,
            3 => 0x1a,
            4 => 2,
            _ => 0,
        };
        let Some([left, bottom, right, top]) = region.search_bounds()? else {
            return Err("UnitGroupAlliance over a region without shapes".into());
        };
        let mut prepared = Ok(());
        let (search, candidates) =
            units.rect_candidates([left, bottom], [right, top], map_size, SEARCH_LIMIT, |search| {
                search.flag_mask &= 0x7fff_ffff;
                search.flag_value &= 0x7fff_ffff;
                prepared = self.apply_search_filter(search, required, excluded, player);
            });
        prepared?;
        const ASKED: u64 = 0x1fe_ffef_7fff_ffe0;
        let asked = ASKED & (required | excluded);
        let visibility = (required | excluded) >> 31 & 1 != 0;
        let mut group = Vec::new();
        for (tag, element) in candidates {
            if search.rejects(element, SEARCH_LIMIT) {
                continue;
            }
            let unit = units.get(tag).expect("grid unit is live");
            if unit.grid_flags() & 8 != 0 {
                return Err("region unit search needs the unit states +0x4c / +0x41".into());
            }
            if visibility
                && self
                    .unit_visible_to(unit, player)
                    .map_err(|error| format!("UnitGroupAlliance visibility filter: {error}"))?
                    != (required >> 31 & 1 != 0)
            {
                continue;
            }
            if asked & required & excluded != 0
                || !self.filter_bits_pass(unit, required & asked, excluded & asked, asked)?
            {
                continue;
            }
            if !region.contains(unit.position)? {
                continue;
            }
            group.push(tag);
            if count > 0 && group.len() >= count as usize {
                break;
            }
        }
        Ok(group)
    }

    /// The circle search of `UnitGroupSearch` and of effect searches, in the order of the grid search
    /// `0x9a8450` / `0x9aa3d0`.
    ///
    /// - without a filter the search keeps `+0x68 = 0`, `+0x70 = 1 << 34` (dead excluded) and for a player
    ///   `<= 15` owners `1 << player`; with one, `+0x68/+0x70` = the filter and `0x9aa620`: excluded or
    ///   required Hidden (36) / Missile (21) test element bits 31 / 30, owners = `0x640aa0`;
    /// - each element the grid visits ([`UnitPool::circle_candidates`]) is tested again from the unit
    ///   (`0x9a8520`, `0x9a9050`), then `0x9aa3d0`: the unit (`0x63dbc0`, its tag `+0x28`) must not be
    ///   `+0x41 & 0x10` or `+0x4c > 0`; below the limit its distance (`0x995260`: `(cx - x)^2 + (cy - y)^2
    ///   <= (radius + record +0xf0)^2`, `+0xf4` when dead, the footprint shape `0x98acf0` with `+0x38 & 0x40`);
    ///   visibility (bit 31) for a player; the filter bits `0x640750(filter, unit, 0, 0x10, mask
    ///   0x1feffef7fffffe0)`;
    /// - the count (when > 0) stops the search once reached; the type compares the unit's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn circle_units(
        &self,
        units: &UnitPool,
        [cx, cy]: [i32; 2],
        radius: i32,
        filter: Option<(u64, u64)>,
        player: u32,
        kind: &str,
        count: u32,
    ) -> Result<Vec<u32>, String> {
        let mut search = CircleSearch::new([cx, cy], radius, units.grid_max_radius());
        search.flag_mask &= 0x7fff_ffff;
        search.flag_value &= 0x7fff_ffff;
        let (required, excluded, searcher) = match filter {
            Some((required, excluded)) => {
                self.apply_search_filter(&mut search, required, excluded, player)?;
                (required, excluded, player)
            }
            None => {
                if player <= 15 {
                    search.owners = 1 << player;
                }
                (0, 1 << 34, 0x10)
            }
        };
        const ASKED: u64 = 0x1fe_ffef_7fff_ffe0;
        let asked = ASKED & (required | excluded);
        let visibility = searcher != 0x10 && (required | excluded) >> 31 & 1 != 0;
        let map_size = [
            (self.startup.map.width as i32) << 12,
            (self.startup.map.height as i32) << 12,
        ];
        let mut group = Vec::new();
        for (tag, element) in units.circle_candidates(&search, map_size, SEARCH_LIMIT)
        {
            if count > 0 && group.len() >= count as usize {
                break;
            }
            if search.rejects(element, SEARCH_LIMIT) {
                continue;
            }
            let unit = units.get(tag).expect("grid unit is live");
            if unit.grid_flags() & 8 != 0 {
                return Err("circle search needs the unit states +0x4c / +0x41".into());
            }
            if !kind.is_empty() && unit.unit_type != kind {
                continue;
            }
            // 0x9aa3d0 tests the distance, then the visibility (0x9aa490..0x9aa4cc: rejected when
            // `0x99dd60(...) == 4` differs from bit 31 of the required filter `+0x68`), then the filter bits.
            if radius < SEARCH_LIMIT {
                if unit.grid_flags() & 2 != 0 {
                    // 0x995260 with +0x38 & 0x40: 0x98acf0 over the footprint shape (+0x4098) of the object's
                    // override (+0x200), else the type's Footprint (+0x18); +0x39 & 4 takes the type's +0x10.
                    if unit.lifecycle_flags & 4 != 0 {
                        return Err("circle search of a footprint unit with +0x39 & 4 needs the type's +0x10 footprint".into());
                    }
                    let shape = self.startup.unit_footprint_shape(&unit.unit_type, unit.footprint.as_deref())?;
                    let within = hots_replay_core::navmesh_planner::footprint_within(
                        &shape,
                        (unit.position[0], unit.position[1]),
                        (cx, cy),
                        radius,
                    );
                    if !within {
                        continue;
                    }
                } else {
                    // 0x828f80: the dead radius of a dying unit.
                    let reach = (unit.grid_radius() as i32).wrapping_add(radius);
                    let dx = i64::from(cx.wrapping_sub(unit.position[0]));
                    let dy = i64::from(cy.wrapping_sub(unit.position[1]));
                    let reach = i64::from(reach);
                    if reach < 0 || ((reach * reach) as u64) < (dx * dx + dy * dy) as u64 {
                        continue;
                    }
                }
            }
            if visibility
                && self
                    .unit_visible_to(unit, searcher)
                    .map_err(|error| format!("UnitGroupSearch visibility filter: {error}"))?
                    != (required >> 31 & 1 != 0)
            {
                continue;
            }
            if asked & required & excluded != 0
                || !self.filter_bits_pass(unit, required & asked, excluded & asked, asked)?
            {
                continue;
            }
            group.push(tag);
        }
        Ok(group)
    }
}

impl<'a> ReplayNativeWorld<'a> {
    /// The key of `0x9fafd0()`'s block for a thread: the thread (its trigger entry `+0x78`), or 0 (`0x2f6fc50`)
    /// outside any entry.
    fn context(&self, thread: u64) -> u64 {
        if self.entryless.contains(&thread) {
            0
        } else {
            thread
        }
    }

    /// Bit `flag` (`EBehaviorCategory`) of a behavior record's `BehaviorCategories` (`+0x160`).
    fn behavior_category(&self, id: &str, flag: u32) -> Result<bool, String> {
        let (_, category) = super::catalog_index_enums_generated::ENUM_ENTRIES
            .iter()
            .filter(|(name, _, _)| *name == "EBehaviorCategory")
            .map(|&(_, value, name)| (value, name))
            .find(|&(value, _)| value as u32 == flag)
            .ok_or("behavior category flag")?;
        let (_, layers) = self.startup.script_catalog.record_layers("behavior", id)?;
        Ok(replay_effects::field(&layers, &format!("BehaviorCategories[{category}]")) == Some("1"))
    }

    fn player_status(&self, player: u8) -> u32 {
        let Some(&kind) = self.startup.player_type.get(usize::from(player)) else {
            return 0;
        };
        match kind {
            0 => 0,
            _ if self.startup.lobby_player_slots & (1 << player) == 0 => 2,
            // 0x20c4730: `((~[record]) & 1) + 1` of `0x9d4d50(player, 0)`. A loop-zero leave clears that bit only
            // when 0x9de8e0 runs for it, after `InitMap` ([`Self::apply_loop_zero_leave`]).
            1 if !(0u8..16).any(|user| {
                let client = &self.client;
                client.user_player(user) == player && client.user_active(user)
            }) && (self.loop_zero_left & (1 << player) != 0
                || !self.startup.loop_zero_leaves.contains(&player)) =>
            {
                2
            }
            _ => 1,
        }
    }

    pub fn new(
        startup: &'a StartupWorld,
        random: &'a RandomTable,
        abi: &'a Abi,
    ) -> Result<Self, String> {
        let mut units = UnitPool::new();
        units.creep = startup.creep_map().map(Box::new);
        let mut map_units = BTreeMap::new();
        let mut placed_footprints = BTreeMap::new();
        let mut streams = startup.replay.streams;
        for placement in &startup.placed_units {
            let [x, y] = startup.footprint_position(
                &placement.unit_type,
                [placement.position[0], placement.position[1]],
            )?;
            let shape = startup.unit_grid_shape(&placement.unit_type)?;
            // 0x9badb0: a type without FlagArray[Turnable] takes its catalog
            // CUnit.Facing whatever the creator asked for.
            let facing = startup
                .fixed_facing(&placement.unit_type)?
                .unwrap_or(placement.facing);
            let mut unit = Unit::new(
                placement.unit_type.clone(),
                placement.player,
                [x, y],
                facing,
                placement.catalog_vitals.clone(),
                shape,
            );
            unit.footprint = placement.footprint.clone();
            unit.z = startup.unit_height(&placement.unit_type)?;
            Self::attach_fidget_config(startup, &mut unit)?;
            let tag = units
                .allocate(unit)
                .ok_or("map placements exceed the engine unit table")?;
            // Authored units use the same 0x9badb0 -> 0x9b3d10
            // constructor as units allocated by a Galaxy script.
            units.get_mut(tag).expect("fresh unit").actor_seed =
                Some(streams[ACTOR_STREAM as usize].next(random));
            map_units.insert(placement.source_id, tag);
            // 0x9badb0 at 0x9bbc01, as for a script's unit.
            if startup.unit_flag(&placement.unit_type, "CreateAITreeOnSpawn")? {
                let path = unit_ai_tree(startup, &placement.unit_type)?;
                if !path.is_empty() {
                    units.register_ai_tree(tag, path, 4);
                }
            }
            if let Some(footprint) = startup.navmesh_unit_footprint(placement)? {
                placed_footprints.insert(tag, footprint);
            }
        }
        let client_crc = crc_clients::Clients::new(startup);
        let mut player_camera_commit = [[0u32; 5]; 16];
        let mut player_follow_commit = [false; 16];
        if let Some(clients) = &client_crc {
            let default_camera = (0..16u8)
                .find(|&user| startup.replay.client.user_player(user) >= 16)
                .and_then(|user| clients.user_camera(usize::from(user)))
                .or_else(|| clients.user_camera(0))
                .unwrap_or([0; 5]);
            for camera in &mut player_camera_commit {
                *camera = [
                    default_camera[0] as u32,
                    default_camera[1] as u32,
                    default_camera[2] as u32,
                    default_camera[3] as u32,
                    default_camera[4] as u32,
                ];
            }
            for user in 0..16u8 {
                let player = startup.replay.client.user_player(user);
                if player >= 16 {
                    continue;
                }
                if let Some(camera) = clients.user_camera(usize::from(user)) {
                    player_camera_commit[usize::from(player)] = [
                        camera[0] as u32,
                        camera[1] as u32,
                        camera[2] as u32,
                        camera[3] as u32,
                        camera[4] as u32,
                    ];
                }
                if let Some(follow) = clients.user_follow(usize::from(user)) {
                    player_follow_commit[usize::from(player)] = follow;
                }
            }
        }
        let crcw_54_static = super::crcw_54::StaticData::new(startup).ok();
        let mut presentation = Presentation::default();
        presentation.player_state_bits = [0x4f40; 16];
        for (index, player) in startup.players.iter().enumerate() {
            if matches!(player.control, 3 | 4) {
                presentation.player_state_bits[index] &= !0x100;
            }
        }
        let mut persistents = PersistentPool::default();
        persistents.contexts = units.contexts.clone();
        Ok(Self {
            startup,
            client: startup.replay.client.clone(),
            client_crc,
            banks_crc: crc_banks::Banks::new(startup),
            game_object: super::crc_game::GameObject::new(startup),
            loop_zero_left: 0,
            ability_costs: Default::default(),
            event_registry: Some(Box::default()),
            upgrade_generation: 0,
            selection_banks: Default::default(),
            user_selection: Default::default(),
            soundtracks_done: Vec::new(),
            sound_offsets: Vec::new(),
            player_selection: Default::default(),
            muted_pings: [0; 16],
            motion: None,
            pathing: None,
            order_serial: Default::default(),
            last_script_order: None,
            watched_regions: Vec::new(),
            region_candidates: Vec::new(),
            trigger_events: Vec::new(),
            random,
            units,
            map_units,
            map_registry: None,
            map_points: BTreeMap::new(),
            map_regions: BTreeMap::new(),
            streams,
            // 0x7bf1f0 returns the process audio/presentation generator, outside
            // 0xb61e60's synchronized array. A replay-local seed makes diagnostics stable.
            audio_random: EngineRandom::seeded(startup.replay.match_seed),
            audio_draws: 0,
            periodic_effects: 0,
            persistents,
            game_speed: startup.initial_speed,
            game_speed_locked: true, // 0xd015b3, at the game start
            score_timer: 0,
            null_unit_event_invalid: false,
            banks: BTreeMap::new(),
            bank_loads: Vec::new(),
            last_banks: BTreeMap::new(),
            bank_values: BTreeMap::new(),
            alliances: BTreeMap::new(),
            player_colors: [None; 16],
            player_allow_ai: 0,
            players_under_ai: 0,
            returning_players: 0,
            ai_game_started: false,
            placed_footprints,
            ai_difficulty: [None; 16],
            ai_controllers: BTreeMap::new(),
            ai_programs: BTreeMap::new(),
            ai_state: BTreeMap::new(),
            ai_layouts: BTreeMap::new(),
            unit_ai: BTreeMap::new(),
            unit_ai_counters: [0; 17],
            script_int_constants: BTreeMap::new(),
            ai_team_cursor: 0,
            ai_unit_phase: false,
            ai_team_representatives: Vec::new(),
            talent_tree_levels: [0; 16],
            selected_talents: [[None; 32]; 16],
            learned_talents: Default::default(),
            ability_disables: BTreeSet::new(),
            talent_tiers_enabled: u32::MAX,
            ai_player_units: Vec::new(),
            ai_danger_units: Vec::new(),
            ai_lane_cores: BTreeMap::new(),
            ai_state_0d0: Default::default(),
            ai_interests: Vec::new(),
            player_loadouts: startup.lobby_loadouts.clone(),
            player_hero_units: [0; 16],
            death_timers: [0; 16],
            player_camera_commit,
            player_follow_commit,
            player_scores: std::cell::RefCell::new(PlayerScores::default()),
            crcw_54_static,
            clock_pause: 0,
            lanes: BTreeMap::new(),
            lane_calc: LaneClosestData::default(),
            explored: Default::default(),
            loop_steps: false,
            last_revealers: BTreeMap::new(),
            vision: super::vision::VisionGrid::new(startup),
            game_time: 0,
            mission_time: 0,
            next_stat_id: 0,
            last_stat_ids: BTreeMap::new(),
            stat_pending: BTreeMap::new(),
            stat_sent: BTreeMap::new(),
            data: BTreeMap::new(),
            thread_event: BTreeMap::new(),
            catalog_names: abi
                .integer_constants
                .iter()
                .filter(|(name, _)| name.starts_with("c_gameCatalog"))
                .filter_map(|(name, value)| {
                    let name = abi.string_constants.get(&format!("{name}Name"))?;
                    Some((*value as u32, name.as_str()))
                })
                .collect(),
            hero_ability_flags: abi
                .integer_constants
                .iter()
                .filter_map(|(name, &value)| {
                    Some((value as u32, name.strip_prefix("c_heroAbilFlag")?))
                })
                .collect(),
            presentation,
            manager_crc: crc_manager::ManagerState::default(),
            catalog_vital_max: BTreeMap::new(),
            player_effect_records: BTreeMap::new(),
            custom_scores: BTreeMap::new(),
            player_catalog: BTreeMap::new(),
            link_replacements: BTreeMap::new(),
            map_unit_group_handle: None,
            transmissions: Default::default(),
            transmission_last: BTreeMap::new(),
            upgrades: BTreeMap::new(),
            last_units: BTreeMap::new(),
            entryless: BTreeSet::new(),
            filter_names: abi
                .integer_constants
                .iter()
                .filter_map(|(name, &value)| {
                    let suffix = name.strip_prefix("c_targetFilter")?;
                    let label = abi
                        .string_constants
                        .get(&format!("{name}Name"))
                        .map_or(suffix, String::as_str);
                    u32::try_from(value)
                        .ok()
                        .filter(|&bit| bit < 64)
                        .map(|bit| (bit, label))
                })
                .collect(),
            unit_flags: abi
                .integer_constants
                .iter()
                .filter_map(|(name, &value)| {
                    let name = name.strip_prefix("c_unitFlag")?;
                    Some((u32::try_from(value).ok()?, name))
                })
                .collect(),
        })
    }

    fn create_units(
        &mut self,
        thread: u64,
        args: &[u32],
        objects: &mut Objects,
    ) -> Result<u32, String> {
        let [count, kind, flags, player, at, facing, creator] = *args else {
            return Err("invalid UnitCreate arguments".into());
        };
        let kind = objects.string(kind)?.to_owned();
        let player = u8::try_from(player)
            .ok()
            .filter(|&player| player < 16)
            .ok_or("UnitCreate player is outside the engine player table")?;
        let [x, y, _] = objects
            .point_position(at)
            .ok_or("UnitCreate needs a live point")?;
        if x < 0
            || y < 0
            || x as u32 >= self.startup.map.width << 12
            || y as u32 >= self.startup.map.height << 12
        {
            return Err("UnitCreate point is outside the world".into());
        }
        if creator != 0 || flags & !(UNIT_CREATE_IGNORE_PLACEMENT | UNIT_CREATE_IGNORE_ISLANDS) != 0
        {
            return Err(format!(
                "UnitCreate({kind}) needs the creation context flags"
            ));
        }
        // 0x205e62e: the placement query (0xa41d80), bit 0 cleared, bit 4 too with IgnoreIslands.
        let query = if flags & UNIT_CREATE_IGNORE_PLACEMENT == 0 && (count as i32) > 0 {
            self.startup.check_searched_placement(&kind).map_err(|reason| {
                format!("UnitCreate({kind}) at [{x}, {y}] (0xa44200): {reason}")
            })?;
            let mut query = super::unit_motion::PlacementQuery::for_type(self.startup, &kind, [x, y])?;
            query.flags &= !1;
            if flags & UNIT_CREATE_IGNORE_ISLANDS != 0 {
                query.flags &= !0x10;
            }
            Some(query)
        } else {
            None
        };
        let mut group = Vec::new();
        let handle = objects.create_map_object(Object::UnitGroup(Vec::new()))?;
        for _ in 0..(count as i32).max(0) {
            // Each unit searches from the given point again (0xa44200), seeing the units created before it.
            let point = match &query {
                Some(query) => {
                    // The manager exists from the map load on (0xb66ea0).
                    if self.motion.is_none() {
                        self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
                        self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
                    }
                    let motion = self.motion.as_mut().expect("motion built above");
                    let found = motion
                        .search_placement(self.startup, &self.units, &kind, query)
                        .map_err(|reason| format!("UnitCreate({kind}) at [{x}, {y}] (0xa44200): {reason}"))?;
                    let Some(point) = found else { break };
                    point
                }
                None => [x, y],
            };
            let position = self.startup.footprint_position(&kind, point)?;
            let facing = galaxy_natives::unit_create_angle(facing as i32);
            let Some(tag) = self.live_effects(objects).allocate_created_unit(
                &kind, player, position, Some(facing), creator,
            )? else { break };
            self.add_region_candidate(tag);
            // The initializer belongs to the unit type. In the engine the callback's natives
            // execute within UnitCreate, before the next instruction of the creating script.
            if let Ok(function) = self.startup.script_catalog.get("unit", &kind, "InitializerFunction") {
                if !function.is_empty() {
                    objects.queue_unit_initializer(function);
                }
            }
            group.push(tag);
        }
        let last = group.last().copied().unwrap_or(0);
        *objects.get_mut(handle).expect("fresh group") = Object::UnitGroup(group);
        if let Some((_, old_group)) = self.last_units.insert(self.context(thread), (last, handle)) {
            objects.release(old_group);
        }
        Ok(handle)
    }

    /// The behaviors a new unit gets from its type (`0xa40340(unit + 0x148, null, &record)` during creation):
    /// `CUnit.BehaviorArray` links, empty and invalid ones (`0x5f2290`) skipped, counted per link and added in
    /// the order of their first slot (sort `0xa3f1b0` on the entry's `+0x1c`), each `count` times through
    /// `0xa57ad0` -> `0xa57760` (start `vt+0x68` the first time, refresh `vt+0x70` after). Only `CBehaviorBuff`
    /// (class 3) draws the generator there, one stack each (`0xc1adf0`, stream 3); the other classes keep no
    /// state here and are read from the type's record where queried.
    /// Creation loop gate `0x989880`: `game_loop + 1` once gameplay is stepping (`game_time > 0`), else `2`.
    fn persistent_start_loop(&self) -> u32 {
        if self.game_time > 0 {
            (self.game_time / hots_replay_core::tick::TICK) as u32 + 1
        } else {
            2
        }
    }

    /// The map's placed units were created at map load, before any script ran: their type behaviors.
    pub fn add_placed_unit_behaviors(&mut self, objects: &Objects) -> Result<(), String> {
        let mut placed: Vec<u32> = self.map_units.values().copied().collect();
        placed.sort_unstable();
        for tag in placed {
            self.live_effects(objects).add_type_behaviors(tag)?;
        }
        // No trigger exists yet, so 0xadcf80 raises nothing (0xa3b000).
        self.units.behavior_events.clear();
        Ok(())
    }

    fn attach_fidget_config(startup: &StartupWorld, unit: &mut Unit) -> Result<(), String> {
        let (idle, turrets) = startup.fidget_config(&unit.unit_type)?;
        unit.fidget = (idle, 0);
        unit.turret_fidgets = turrets;
        Ok(())
    }

    fn add_behavior(
        &mut self,
        unit: u32,
        name: &str,
        source: BuffSource,
        count: u32,
        objects: &Objects,
    ) -> Result<u32, String> {
        // 0x2049310 / 0x20497e0: a link the catalog lacks (0x5f2290) adds nothing; a valid one is added `count`
        // times in a row, each through 0xa57ad0.
        if self.units.get(unit).is_none()
            || name.is_empty()
            || self.startup.script_catalog.contains("behavior", name) == Some(false)
        {
            return Ok(0);
        }
        for _ in 0..(count as i32).max(0) {
            self.add_behavior_once(unit, name, source, objects)?;
        }
        Ok(0)
    }

    fn add_behavior_once(&mut self, unit: u32, name: &str, source: BuffSource, objects: &Objects) -> Result<u32, String> {
        let source = match source {
            BuffSource::Unit(caster) if self.units.get(caster).is_none() => BuffSource::Unit(unit),
            _ => source,
        };
        let start_loop = self.persistent_start_loop();
        if self.startup.script_catalog.record_class("behavior", name)? == "CBehaviorUnitTracker" {
            let owner = self.units.get(unit).map_or(0x10, |unit| unit.owner);
            let index = self.units.create_behavior_crc(
                &self.startup.script_catalog, owner, unit, name, "CBehaviorUnitTracker", start_loop,
            )?;
            match source {
                BuffSource::Unit(caster) if caster != unit => {
                    let player = self.units.get(caster).map_or(16, |unit| unit.owner);
                    self.units.behavior_crc.from_context(index, player);
                }
                BuffSource::Player(player) => self.units.behavior_crc.from_context(index, player),
                BuffSource::Unit(_) => {}
            }
            replay_effects::add_unit_tracker(&self.startup.script_catalog, &mut self.units, unit, name, 1)?;
            // 0xb1fe10 starts with 0xa96540, which adds the behavior's count (0xa96671).
            self.units.tech_event("behavior+", name);
            self.units.get_mut(unit).expect("tracker owner").tech_behaviors += 1;
            self.live_effects(objects).behavior_change(unit, name, 0, None)?;
            return Ok(0);
        }
        replay_effects::add_buff(
            &self.startup.script_catalog,
            self.random,
            &mut self.streams,
            &mut self.units,
            objects,
                    SearchView { startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances, upgrades: &self.upgrades, spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents) },
            &mut self.persistents,
            start_loop,
            unit,
            name,
            source,
        )?;
        Ok(0)
    }

    /// The catalog field getters of `CatalogFieldValueCount` / `Get` / `GetAsInt` / `GetAsFixed` on one entry.
    fn catalog_field_value(
        &mut self,
        name: &str,
        family: &'a str,
        id: &str,
        path: &str,
        player: u32,
        objects: &mut Objects,
    ) -> Result<u32, String> {
        let family = &family;
        let player = &player;
        let path = script_catalog_path(family, path);
        let path = if *family == "Unit" && name != "CatalogFieldValueCount" {
            // Catalog path resolution defaults the index slot to zero;
            // CFlagArray's getter 0x58b690 formats that one bit.
            let index = if path == "FlagArray" {
                Some(0)
            } else {
                path.strip_prefix("FlagArray[")
                    .and_then(|index| index.strip_suffix(']'))
                    .and_then(|index| index.parse::<u32>().ok())
            };
            if let Some(flag) = index.and_then(|index| self.unit_flags.get(&index)) {
                format!("FlagArray[{flag}]").into()
            } else {
                path
            }
        } else {
            path
        };
        let path = path
            .split_once(".Flags[")
            .and_then(|(base, flag)| {
                if *family != "Hero" || !base.starts_with("HeroAbilArray[") {
                    return None;
                }
                let index = flag.strip_suffix(']')?.parse::<u32>().ok()?;
                Some(format!(
                    "{base}.Flags[{}]",
                    self.hero_ability_flags.get(&index)?
                ))
            })
            .map_or(path, std::borrow::Cow::Owned);
        // CatalogFieldValueGet returns a null string for an invalid entry link.
        if name == "CatalogFieldValueGet"
            && self.startup.script_catalog.contains(family, id) == Some(false)
        {
            return Ok(0);
        }
        // A negative index never resolves: the index parsers fall back to 0x28a940 → 0x2d1ec0,
        // which reads blanks, an optional `+` and digits only, so `-` fails the parse (dynamic
        // arrays: 0x4799e0 → 0x20010023). The path walk 0x1603bb0 then fails, 0x63be70 reports
        // 0x20010013, and the getters log it (0x2084aa0) and return 0: the null string (0x2084260),
        // fixed 0 (0x2084310) and integer 0 (0x20843d0, which walks 0x1603bb0 itself).
        if name != "CatalogFieldValueCount" && catalog_path_has_negative_index(&path) {
            return Ok(0);
        }
        if let Some(value) = Unit::vital_slot(&path)
            .filter(|_| *family == "Unit" && *player < 16)
            .and_then(|slot| {
                self.catalog_vital_max
                    .get(&(*player as u8, id.to_owned(), slot))
            })
        {
            return match name {
                "CatalogFieldValueGetAsFixed" => Ok(*value as u32),
                "CatalogFieldValueGetAsInt" => Ok(engine_math::to_int(*value) as u32),
                "CatalogFieldValueGet" => {
                    objects.create(Object::String(galaxy_fixed_string(*value, -1)))
                }
                _ => Err("a scalar vital maximum has no array extent".into()),
            };
        }
        if name == "CatalogFieldValueCount" {
            let count = self.startup.script_catalog.array_count(family, id, &path);
            if std::env::var_os("TANK_TRACE_CATALOG_COUNT").is_some() {
                eprintln!("CatalogFieldValueCount {family} {id} {path} -> {count:?} (entry {:?})", self.startup.script_catalog.contains(family, id));
            }
            return count;
        }
        let key = (
            *player,
            family.to_ascii_lowercase(),
            id.to_owned(),
            path.to_string(),
        );
        let value = match self.units.weapon_options.get(&key).or_else(|| self.player_catalog.get(&key)) {
            Some(value) => value.as_str(),
            None => match self.startup.script_catalog.get(family, id, &path) {
                Ok(value) => value,
                Err(error) => {
                    let flag = (*family == "Unit")
                        .then(|| {
                            path.strip_prefix("FlagArray[")
                                .and_then(|path| path.strip_suffix(']'))
                        })
                        .flatten();
                    let fallback = if let Some(flag) = flag
                        .filter(|flag| self.unit_flags.values().any(|name| name == flag))
                    {
                        Some(if self.startup.unit_flag(id, flag)? {
                            "1"
                        } else {
                            "0"
                        })
                    } else {
                        self.startup
                            .script_catalog
                            .catalog_default(family, id, &path)
                    };
                    let Some(value) = fallback else {
                        return Err(error);
                    };
                    self.startup.script_catalog.record_layers(family, id)?;
                    value
                }
            },
        };
        match name {
            "CatalogFieldValueGetAsInt" => self
                .startup
                .script_catalog
                .field_int(family, id, &path, value)
                .map(|value| value as u32)
                .ok_or_else(|| {
                    format!(
                        "invalid integer catalog value {family}/{id}/{path} = {value:?}"
                    )
                }),
            "CatalogFieldValueGetAsFixed" => {
                hots_replay_core::catalog_value::parse_fixed(value)
                    .map(|value| value as u32)
                    .ok_or_else(|| format!("invalid fixed catalog value {value:?}"))
            }
            // [wave 11, 2026-12-08] 0x2084260 makes the string with 0x1ff6970: an empty value is the shared handle 1.
            _ => objects.create_string(self.startup.script_catalog.substitute_tokens(family, id, value)),
        }
    }

    fn token_value(
        &self,
        unit_type: &str,
        token_id: &str,
        field: &str,
    ) -> Result<Option<i32>, String> {
        let catalog = &self.startup.script_catalog;
        if token_id.is_empty() || catalog.contains("behavior", token_id) != Some(true) {
            return Ok(None);
        }
        let (class, layers) = catalog.record_layers("behavior", token_id)?;
        if class != "CBehaviorTokenCounter" {
            return Ok(None);
        }
        let (_, unit_layers) = catalog.record_layers("unit", unit_type)?;
        if !super::ScriptCatalog::array_slots(&unit_layers, "BehaviorArray")?
            .values()
            .any(|entry| entry.attribute("Link") == Some(token_id))
        {
            return Ok(None);
        }
        if layers.iter().any(|layer| {
            layer.nodes.iter().any(|node| {
                node.path.ends_with("Events") || node.path.as_ref() == "StackCountAccumulator"
            })
        }) {
            return Err(format!(
                "token {token_id:?} needs its behavior event effects"
            ));
        }
        let value = match catalog.get("behavior", token_id, field) {
            Ok(value) => hots_replay_core::catalog_value::parse_fixed(value)
                .ok_or_else(|| format!("invalid {field} for token {token_id:?}"))?,
            Err(_) if field == "Max" => i32::MAX,
            Err(_) => 0,
        };
        Ok(Some(value))
    }

    fn veterancy_links(&self, unit_type: &str) -> Result<Vec<&str>, String> {
        let catalog = &self.startup.script_catalog;
        let (_, layers) = catalog.record_layers("unit", unit_type)?;
        let slots = super::ScriptCatalog::array_slots(&layers, "BehaviorArray")?;
        let mut result = Vec::new();
        for id in slots.values().filter_map(|record| record.attribute("Link")) {
            if catalog.contains("behavior", id) == Some(true)
                && catalog.record_layers("behavior", id)?.0 == "CBehaviorVeterancy"
                && !result.contains(&id)
            {
                result.push(id);
            }
        }
        Ok(result)
    }

    /// Veterancy level index for raw (20.12) experience: 0xbfe480 walks levels from 0 while
    /// experience >= MinXP(level) << 12 and stores the last passed index (-1 if none) at +0xd0.
    /// MinXP is 0xbfd910: VeterancyLevelArray[i].MinVeterancyXP (0xbfd850, no runtime override
    /// is ported), summed over levels 0..=i when the record's Flags bit 1 (+0x1c0) is set.
    fn veterancy_level(&self, id: &str, experience: i32) -> Result<i32, String> {
        let catalog = &self.startup.script_catalog;
        let count = catalog.array_count("behavior", id, "VeterancyLevelArray")?;
        // [plain, cumulative]: (still passing, level index).
        let mut walks = [(true, -1i32); 2];
        let mut sum = 0u32;
        for index in 0..count {
            let path = format!("VeterancyLevelArray[{index}].MinVeterancyXP");
            let value: u32 = catalog
                .get("behavior", id, &path)?
                .parse()
                .map_err(|_| format!("invalid {id}/{path}"))?;
            sum = sum.wrapping_add(value);
            for (walk, minimum) in walks.iter_mut().zip([value, sum]) {
                if walk.0 && i64::from(experience) >= i64::from(minimum) << 12 {
                    walk.1 = index as i32;
                } else {
                    walk.0 = false;
                }
            }
        }
        if walks[0].1 != walks[1].1 {
            return Err(format!(
                "veterancy {id:?} level depends on the unnamed cumulative Flags bit 1"
            ));
        }
        Ok(walks[0].1)
    }

    fn add_experience(
        &mut self,
        tag: u32,
        requested: &str,
        delta: i32,
        objects: &mut Objects,
    ) -> Result<u32, String> {
        let Some(unit) = self.units.get(tag) else {
            return Ok(0);
        };
        let catalog = &self.startup.script_catalog;
        let filtered =
            !requested.is_empty() && catalog.contains("behavior", requested) == Some(true);
        let mut updates = Vec::new();
        for id in self.veterancy_links(&unit.unit_type)? {
            if filtered && id != requested {
                continue;
            }
            let current = unit.experience.get(id).copied().unwrap_or(0);
            let updated = current.wrapping_add(delta);
            if delta != 0 {
                // 0xbfe480 applies unit/behavior gain flags for positive XP,
                // then updates level modifiers and fires level transition events.
                return Err(format!(
                    "veterancy {id:?} needs gain gates and level updates for {delta} raw XP"
                ));
            }
            updates.push((id.to_owned(), updated));
        }
        let unit = self.units.get_mut(tag).expect("resolved experience unit");
        for (id, value) in updates {
            unit.experience.insert(id, value);
            // 0xbfe67a emits the experience event even when XP is unchanged.
            objects.queue_experience(tag, unit.owner, delta);
        }
        Ok(0)
    }

    /// Live unit/behavior/ability state at the current tick for the hero
    /// loader audit. The summary mirrors what the native world retains today;
    /// it is deliberately read-only and never changes the simulation.
    pub fn hero_live_snapshot(&self) -> Value {
        let mut units = Vec::new();
        for (tag, unit) in self.units.iter() {
            let abilities = self.startup.unit_type_abilities(&unit.unit_type).ok();
            let behavior_links = replay_effects::unit_type_behavior_links(
                &self.startup.script_catalog,
                unit,
            )
            .ok();
            let buffs: Vec<Value> = unit
                .buffs
                .iter()
                .map(|(name, stacks)| {
                    json!({
                        "link": name,
                        "stacks": stacks.len(),
                        "states": stacks.iter().map(|s| s.state).collect::<Vec<_>>(),
                        "remaining": stacks.iter().map(|s| s.remaining).collect::<Vec<_>>(),
                        "duration": stacks.iter().map(|s| s.duration).collect::<Vec<_>>(),
                        "permanent": stacks.iter().map(|s| s.permanent).collect::<Vec<_>>(),
                        "caster": stacks.iter().map(|s| s.caster).collect::<Vec<_>>(),
                        "caster_player": stacks.iter().map(|s| s.caster_player).collect::<Vec<_>>(),
                    })
                })
                .collect();
            let trackers: Vec<Value> = unit
                .unit_trackers
                .iter()
                .map(|(link, state)| {
                    json!({
                        "link": link,
                        "tracked": state.tracked,
                        "shared": state.shared,
                    })
                })
                .collect();
            let counters: Vec<Value> = unit
                .token_counters
                .iter()
                .map(|(link, state)| {
                    json!({
                        "link": link,
                        "value": state.value,
                        "previous": state.previous,
                        "at_max": state.at_max,
                        "at_min": state.at_min,
                    })
                })
                .collect();
            let ai_trees: Vec<Value> = self
                .units
                .ai_trees
                .iter()
                .filter(|slot| slot.tag == tag)
                .map(|slot| json!({"path": slot.path, "period": slot.period}))
                .collect();
            units.push(json!({
                "tag": tag,
                "unit_type": unit.unit_type,
                "owner": unit.owner,
                "is_hero": self.player_hero_units.contains(&tag) || unit.unit_type.starts_with("Hero"),
                "position": unit.position,
                "facing": unit.facing,
                "radius": unit.radius(),
                "grid_flags": unit.grid_flags(),
                "vitals": unit.vitals,
                "current_vitals": unit.current_vitals,
                "max_vitals": unit.max_vitals,
                "actor_seed": unit.actor_seed,
                "creator": unit.creator,
                "update_from": unit.update_from,
                "flight_height": unit.flight_height,
                "flying": unit.flying,
                "tech_abilities": unit.tech_abilities,
                "tech_behaviors": unit.tech_behaviors,
                "technologies": unit.tech_abilities + unit.tech_behaviors,
                "abilities": abilities,
                "behaviors": buffs,
                "behavior_links": behavior_links,
                "type_change_behaviors": unit.type_change_behaviors,
                "unit_trackers": trackers,
                "token_counters": counters,
                "ability_disables": unit.ability_disables,
                "ability_locks": unit.ability_locks,
                "order_suppression": unit.order_suppression,
                "ai_trees": ai_trees,
                "pending_removal": unit.removal_timer.is_some(),
            }));
        }
        json!({
            "player_loadouts": self.player_loadouts,
            "player_hero_units": self.player_hero_units,
            "unit_count": self.units.iter().count(),
            "units": units,
            "ai_controllers": self.ai_controllers.len(),
            "ai_programs": self.ai_programs.keys().collect::<Vec<_>>(),
            "ai_player_units": self.ai_player_units,
            "ai_team_representatives": self.ai_team_representatives,
            "lanes": self.lanes.len(),
            "ai_interests": self.ai_interests.len(),
            "loop_zero_left": self.loop_zero_left,
            "selected_talents": self.selected_talents,
            "learned_talents": self.learned_talents,
        })
    }

    pub fn startup_mutations(&self) -> Value {
        let mut units = Vec::new();
        let mut buffs = Vec::new();
        let mut pending_removals = Vec::new();
        let authored: BTreeSet<_> = self.map_units.values().copied().collect();
        for (tag, unit) in self.units.iter() {
            if let Some(seed) = unit.actor_seed.filter(|_| !authored.contains(&tag)) {
                units.push(json!({
                    "tag": tag, "type": unit.unit_type, "owner": unit.owner,
                    "position": unit.position, "actorSeed": seed, "catalogVitals": unit.vitals,
                }));
            }
            if !unit.buffs.is_empty() {
                buffs.push(json!({ "tag": tag, "behaviors": unit.buffs }));
            }
            if unit.removal_timer.is_some() {
                pending_removals.push(tag);
            }
        }
        json!({
            "createdUnits": units, "appliedBehaviors": buffs,
            "pendingUnitRemovals": pending_removals,
            "userSelections": self.user_selection,
            "presentationRandomDraws": self.audio_draws,
            "periodicBehaviorEffects": self.periodic_effects,
            "aiDifficulty": self.ai_difficulty,
            "laneWaypointCounts": self.lanes.iter().map(|(lane, data)| [*lane, data.waypoints.len() as u32]).collect::<Vec<_>>(),
            "visibilityRevealers": self.units.revealers.len(),
            "visibilityExploredCells": self.explored.each_ref().map(|cells| {
                cells.iter().filter(|&&explored| explored).count()
            }),
            "visibilityDetectors": self.units.revealers.detectors(),
            "statEventCounts": self.stat_sent,
        })
    }

    /// The players whose users left in the loop-zero batch ([`StartupWorld::loop_zero_leaves`]).
    pub fn loop_zero_leaves(&self) -> &[u8] {
        &self.startup.loop_zero_leaves
    }

    /// The loop steps (0x983100) begin: from now on each clock advance walks the revealers (0xaed480).
    pub fn begin_loop_steps(&mut self) {
        self.sample_score_banks();
        self.loop_steps = true;
    }

    /// `0x9deb80 -> 0x9e2290` player score update for builtin index 12 (run once per gameplay loop).
    pub fn advance_uncontested_combat(&mut self, game_loop: u32) {
        self.banks_crc.advance_uncontested(&self.units.damage_times, game_loop);
    }

    /// `0x9de8e0` for a loop-zero leave: clears the player's "playing" bit, which `PlayerStatus` (`0x20c4730`) reads.
    pub fn apply_loop_zero_leave(&mut self, player: u8) {
        if player < 16 {
            self.loop_zero_left |= 1 << player;
        }
    }

    pub fn starting_clock(&self) -> GameClock {
        GameClock {
            flags: self.clock_pause,
            ..GameClock::default()
        }
    }

    /// The soundtrack-done reports of the events applied since the last call: (player, link index).
    pub fn take_sound_offsets(&mut self) -> Vec<(u8, u32)> {
        std::mem::take(&mut self.sound_offsets)
    }

    pub fn take_soundtracks_done(&mut self) -> Vec<(u8, u16)> {
        std::mem::take(&mut self.soundtracks_done)
    }

    pub fn apply_replay_event(
        &mut self,
        event: &ReplayEvent<'_>,
        objects: &Objects,
    ) -> Result<Option<KeyInput>, String> {
        let message = event.replay_message().ok_or("game event has no user")?;
        let player = self.client.user_player(message.user_id);
        // A user leave (event 101) of an active user: the client clears the user's mask bit, and the game then
        // runs the player-left path (Galaxy `TriggerAddEventPlayerLeft` handlers: `libGame_gt_PlayerLeavesGame*`
        // add `IsHumanPlayer` to the hero on loop 79 of replay_join), which is not traced.
        if message.event_id == 101 && self.client.user_active(message.user_id) {
            return Err(format!(
                "user {} (player {player}) leaves: the game's player-left path (TriggerAddEventPlayerLeft) is not ported",
                message.user_id
            ));
        }
        if !self
            .client
            .execute(&message)
            .map_err(|error| error.to_string())?
        {
            return Ok(None);
        }
        if message.is_user_session() {
            if message.event_id == 102 {
                let owner = self.client.user_player(message.user_id);
                if owner < 16 {
                    self.returning_players |= 1 << owner;
                }
            }
            return Ok(None);
        }
        let kind = event.name.rsplit('.').next().unwrap_or(event.name);
        self.client_crc = self.client_crc.take().and_then(|mut clients| {
            clients.observe(kind, &event.payload, message.user_id, player, self.order_serial.value())?;
            Some(clients)
        });
        if let Some(&control) = self.startup.player_type.get(usize::from(player)) {
            self.banks_crc.observe(kind, &event.payload, player, control, event.game_loop);
        }
        match kind {
            "SCameraUpdateEvent" => {
                let initial_target = self
                    .startup
                    .player_start_ids
                    .get(usize::from(player))
                    .copied()
                    .flatten()
                    .and_then(|id| self.startup.points.get(&u64::from(id)))
                    .map(|point| [point.position[0], point.position[1]]);
                let map = &self.startup.map;
                self.presentation.apply_camera_update(
                    &event.payload,
                    message.user_id,
                    player,
                    [map.width, map.height],
                    initial_target,
                )?;
            }
            "STriggerKeyPressedEvent" => {
                let key = event.payload["m_key"]
                    .as_i64()
                    .ok_or("key input has no key")? as i8;
                let flags = event.payload["m_flags"]
                    .as_u64()
                    .ok_or("key input has no flags")? as u8;
                return Ok(Some(KeyInput { player, key, flags }));
            }
            "SHeroTalentTreeSelectedEvent" => {
                let Some(GameCommand::Talent { index }) = event.game_command().map_err(|e| e.to_string())? else {
                    return Err("invalid replay talent index".into());
                };
                self.select_talent(player, index)?;
            }
            "SSelectionDeltaEvent" => {
                match event.game_command().map_err(|error| error.to_string())? {
                    Some(GameCommand::Selection {
                        control_group: CURRENT_SELECTION,
                        delta,
                    }) if matches!(delta.removed, SelectionMask::None)
                        && usize::from(message.user_id) < self.user_selection.len()
                        && delta
                            .subgroups
                            .iter()
                            .map(|group| usize::from(group.count))
                            .sum::<usize>()
                            == delta.units.len() =>
                    {
                        let selection = &mut self.user_selection[usize::from(message.user_id)];
                        let group = &mut self.selection_banks.users[usize::from(message.user_id)];
                        if selection.is_empty() {
                            *group = Default::default();
                            group.active = delta.active_subgroup;
                            group.tags.clone_from(&delta.units);
                            for (i, subgroup) in delta.subgroups.iter().enumerate() {
                                let [lo, hi] = subgroup.unit_link.to_le_bytes();
                                group.subgroups.push([lo, hi, 0xff, 3, subgroup.priority, subgroup.intra_priority, subgroup.count]);
                                group.indices.extend(std::iter::repeat_n(i as u8, subgroup.count as usize));
                            }
                        }
                        for tag in delta.units {
                            if self.units.get(tag).is_some() && selection.insert(tag) {
                                self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Selection(player, tag, true));
                            }
                        }
                    }
                    _ => return Err("unsupported selection group or removal mask".into()),
                }
            }
            "STriggerTransmissionCompleteEvent" => {
                // Case 8 of the trigger listener 0xc27af0 -> 0x9f0c90 (`m_transmissionId` +0x30, the player +0x2a).
                let id = event.payload["m_transmissionId"]
                    .as_u64()
                    .and_then(|id| u32::try_from(id).ok())
                    .ok_or("transmission complete event has no transmission id")?;
                self.transmissions.complete(id, player);
            }
            "STriggerSoundtrackDoneEvent" => {
                // Message 0x30040, case 6 of the trigger listener 0xc27af0: the u16 soundtrack index names a link
                // of the soundtrack catalog (0x5e1940: game +0x228, links +0xa0, count +0x90), and 0xa8f5b0 marks
                // the player done on every thread waiting on that link. The runtime holds the waits.
                let index = event.payload["m_soundtrack"]
                    .as_u64()
                    .ok_or("soundtrack done event has no soundtrack")? as u16;
                self.soundtracks_done.push((player, index));
            }
            "STriggerSoundOffsetEvent" => {
                // Case 5 of 0xc27af0: m_sound (+0x30) is a script handle. For a live sound 0xac60e0 marks the
                // player in sound +0xd0 and, once every player of +0xa0 reported, resets the audio-side offset
                // (+0xc8 = -1, +0xcc = 0; 0xfb5cd0 only with an audio voice at +0xc4). Then 0xa8f4b0 marks the
                // player on every kind-3 wait on that handle; the runtime holds the waits.
                let handle = event.payload["m_sound"]
                    .as_u64()
                    .and_then(|handle| u32::try_from(handle).ok())
                    .ok_or("sound offset event has no sound handle")?;
                self.sound_offsets.push((player, handle));
            }
            "SCmdEvent" | "SCmdUpdateTargetPointEvent" => {
                // Message 0x3001b / 0x30068 (0x2de740 -> 0xb58dd0 -> 0xb603c0 / 0xb60520): unit_motion ports the
                // smart point move of one selected unit (`.codex-local/briefs/w9order/order_chain.md`).
                let selection = self
                    .first_player_user(player)
                    .map_or(&self.player_selection[usize::from(player)], |user| &self.user_selection[user])
                    .clone();
                let payload = &event.payload;
                if kind == "SCmdEvent" && payload["m_cmdFlags"].as_u64() == Some(0x2000100)
                    && payload["m_data"].get("None").is_some()
                    && payload["m_abil"]["m_abilCmdIndex"].as_u64() == Some(0)
                    && payload["m_abil"]["m_abilCmdData"].is_null()
                    && payload["m_unitGroup"].is_null() && payload["m_otherUnit"].is_null()
                    && payload["m_vector"].is_null() && selection.len() == 1
                {
                    let tag = *selection.first().unwrap();
                    let link = payload["m_abil"]["m_abilLink"].as_u64()
                        .and_then(|v| u32::try_from(v).ok()).ok_or("missing ability link")?;
                    let catalog = &self.startup.script_catalog;
                    let id = catalog.link_order.as_ref().and_then(|links| links.known_link("Abil", link))
                        .ok_or_else(|| format!("unknown ability link {link}"))?.to_owned();
                    let unit = self.units.get(tag).ok_or("selected unit is gone")?;
                    if unit.owner != player || catalog.record_class("abil", &id)? != "CAbilStop" {
                        return Err(format!("unsupported untargeted command {id} for {}", unit.unit_type));
                    }
                    if self.motion.is_none() {
                        self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
                        self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
                    }
                    self.motion.as_mut().unwrap().begin_command(message.user_id as u8)?;
                    self.issue_order(objects, tag, &id, 0, 0, &None)?;
                    if let Some(clients) = &mut self.client_crc { clients.orders_done(self.order_serial.value()); }
                    return Ok(None);
                }
                if kind == "SCmdEvent" {
                    if let Some(command) = super::abil_effect_target::resolve(
                        self.startup, &self.units, &selection, player, &event.payload,
                    )? {
                        let catalog = &command.ability;
                        let params = super::abil_effect_target::params(self.startup, catalog)?;
                        let unit = self.units.get(command.caster).ok_or("caster is gone")?;
                        // CAbil vt+0xd0 = 0xb131c0: the signed disable counter and +0x4f refuse the command.
                        let command_class = self.startup.script_catalog.record_class("abil", catalog)?;
                        let disabled = i32::from(i8::from(self.ability_disables.contains(&(command.caster, catalog.clone())))
                            .wrapping_add(unit.ability_suppression(catalog, command_class)))
                            + i32::from(unit.modified("DisableAbils")) > 0;
                        if disabled {
                            return Err(format!("{catalog}: a disabled ability refuses the command (0xb131c0 error)"));
                        }
                        // 0xba6bb0: the cost check 0xaae400 and the target check 0xbaf710 are not ported. Until the
                        // cast spends its cost (0xbac570 fails closed), no charge or cooldown of the ability is used.
                        super::abil_effect_target::unported_target_and_cost_check(&command)?;

                        let queued = self.motion.as_ref().and_then(|motion| motion.queue_head(command.caster));
                        for validator in super::unit_motion::order_validator_links(self.startup, catalog, Some(command.index), queued)? {
                            if !self.order_validator_passes(objects, &validator, command.caster)? {
                                return Err(format!("{catalog}: order fails {validator:?}: 0xb8a850 drops it (not ported)"));
                            }
                        }
                        if self.motion.is_none() {
                            self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
                            self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
                        }
                        let unit = self.units.get(command.caster).ok_or("caster is gone")?.clone();
                        // 0x989880 adds two before 0x98313b sets the step flag (reset at
                        // 0x985a17). The clock still holds the previous tick during replay input.
                        let start_loop = (self.game_time / hots_replay_core::tick::TICK) as u32 + 2;
                        let motion = self.motion.as_mut().expect("motion built above");
                        let user = message.user_id as u8;
                        motion.begin_command(user)?;
                        let payload = &event.payload;
                        let sequence = payload["m_sequence"].as_u64().ok_or("SCmdEvent has no sequence")? as u32;
                        let z = command.target.map(|_| payload["m_data"]["TargetPoint"]["z"]
                            .as_i64().map(|z| z as i32).ok_or("target point z")).transpose()?;
                        let mut effects = replay_effects::Effects {
                            catalog: &self.startup.script_catalog,
                            table: self.random,
                            streams: &mut self.streams,
                            units: &mut self.units,
                            objects,
                            view: SearchView {
                                startup: self.startup,
                                filter_names: &self.filter_names,
                                alliances: &self.alliances,
                                upgrades: &self.upgrades,
                                spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents),
                            },
                            guard: Default::default(),
                            error: None,
                            nodes: Default::default(),
                            node_points: Default::default(),
                            node_lengths: Default::default(),
                            token_queues: Vec::new(),
                            persistents: &mut self.persistents,
                            persistents_start_loop: start_loop,
                        };
                        if effects.ability_cooldown_running(command.caster, catalog)? {
                            return Err(format!("{catalog}: a command while its cooldown runs (0xaae400) is not ported"));
                        }
                        if effects.ability_charge_missing(command.caster, catalog)? {
                            return Err(format!("{catalog}: a command without a charge left (0xaaeed0) is not ported"));
                        }
                        let mut world = replay_effects::CastWorld {
                            effects: &mut effects,
                        };
                        // 0xa547d0 -> 0xb8a850 issues the order on the command's own loop; a Transient order runs its
                        // stages and effects there (0xb8d2b0).
                        world.effects.persistents.command_point = command.target.zip(z).map(|((x, y), z)| ([x, y], z));
                        let cast = motion.cast(self.startup, &unit, &mut world, command.caster, catalog, command.index, command.target,
                            params, (user, sequence, z, player), command.flags, &mut self.order_serial);
                        world.effects.persistents.command_point = None;
                        cast?;
                        if let Some(error) = effects.error.take() {
                            return Err(error);
                        }
                        if let Some(clients) = &mut self.client_crc { clients.orders_done(self.order_serial.value()); }
                        route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
                        return Ok(None);
                    }
                }
                if kind == "SCmdEvent" {
                    let validators = super::unit_motion::order_validators(
                        self.startup, &self.units, self.motion.as_ref(), &selection, &event.payload,
                    )?;
                    for (validator, unit) in validators {
                        if !self.order_validator_passes(objects, &validator, unit)? {
                            return Err(format!("order of unit {unit:#x} fails {validator:?}: 0xb8a850 drops it (not ported)"));
                        }
                    }
                }
                if self.motion.is_none() {
                    self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
                    self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
                }
                let motion = self.motion.as_mut().expect("motion built above");
                let user = message.user_id as u8;
                if kind == "SCmdEvent" {
                    motion.command(self.startup, &mut self.units, &selection, user, player, &event.payload, &mut self.order_serial)?;
                } else {
                    motion.update_target(self.startup, &mut self.units, &selection, &mut self.order_serial, user, &event.payload)?;
                }
                route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
                self.free_cancelled_channels()?;
            }
            "SCommandManagerResetEvent" => {
                let user = message.user_id;
                if event.payload["m_sequence"].as_u64().is_none()
                    || self.motion.as_ref().is_some_and(|motion| motion.has_manager(user))
                {
                    return Err("command reset needs existing manager teardown".into());
                }
            }
            "SCommandManagerStateEvent" => {
                // Message 0x30067 -> 0xb606a0: only the command manager object changes.
                if let Some(motion) = self.motion.as_mut() {
                    motion.manager_state(message.user_id as u8, &event.payload)?;
                } else if event.payload["m_state"].as_u64() != Some(0) {
                    return Err(format!("SCommandManagerStateEvent {}: re-executes a command", event.payload));
                }
            }
            "STriggerPingEvent" => {
                let payload = &event.payload;
                let signed = |value: &serde_json::Value| value.as_i64().and_then(|x| i32::try_from(x).ok())
                    .ok_or("invalid signed ping field");
                let unit = payload["m_unit"].as_u64().and_then(|v| u32::try_from(v).ok())
                    .ok_or("invalid ping unit tag")?;
                let point = &payload["m_point"];
                // A friendly ping on a controlled hero requests Follow for
                // the next team assignment. The current unit pass keeps its goal.
                if player < 16 && self.ai_controllers.contains_key(&unit) {
                    let owner = self.units.get(unit).ok_or("missing pinged controller")?.owner;
                    let leader = self.player_hero_units[player as usize];
                    if leader != unit && self.units.get(leader).is_some_and(Unit::is_alive)
                        && self.muted_pings[owner as usize] & (1 << player) == 0
                        && self.view().alliance_mask(0, owner.into()) & (1 << player) != 0
                    {
                        self.ai_state.entry(unit).or_default().follow_request = Some(leader);
                    }
                }
                self.ai_ping(u32::from(player), unit, [signed(&point["x"])?, signed(&point["y"])?], signed(&payload["m_option"])?);
                // Keep pings in message order with talents and unit events.
                self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Ping(PingInput {
                    player,
                    point: [signed(&point["x"])?, signed(&point["y"])?],
                    unit: if self.units.get(unit).is_some() { unit } else { 0 },
                    minimap: payload["m_pingedMinimap"].as_bool().ok_or("invalid minimap flag")?,
                    option: signed(&payload["m_option"])?,
                }));
            }
            "STriggerChatMessageEvent" => {
                let bytes = event.payload["m_chatMessage"].as_array().ok_or("missing chat message")?
                    .iter().map(|b| b.as_u64().and_then(|v| u8::try_from(v).ok()))
                    .collect::<Option<Vec<_>>>().ok_or("invalid chat bytes")?;
                let text = String::from_utf8(bytes).map_err(|_| "invalid chat encoding")?;
                self.trigger_events.push((
                    hots_replay_core::galaxy_runtime::ScriptEvent::ChatMessage { player, text },
                    format!("chat message from player {player}"),
                ));
            }
            "STriggerTargetModeUpdateEvent" => {
                // Case 0x1b of 0xc27af0: 0xab4cd0(player, 0x5de620(link), index, state) queues trigger event 0x1e
                // on 0xac1370 when a script registered one (0xa3b000).
                let payload = &event.payload;
                let link = payload["m_abilLink"].as_u64().and_then(|v| u32::try_from(v).ok())
                    .ok_or("invalid target mode ability link")?;
                let abil = self.startup.script_catalog.link_order.as_ref()
                    .and_then(|links| links.known_link("Abil", link))
                    .ok_or_else(|| format!("unknown target mode ability link {link}"))?.to_owned();
                let index = payload["m_abilCmdIndex"].as_u64().and_then(|v| u8::try_from(v).ok())
                    .ok_or("invalid target mode command index")?;
                let state = payload["m_state"].as_i64().and_then(|v| i8::try_from(v).ok())
                    .ok_or("invalid target mode state")? as u8;
                self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::TargetMode(
                    hots_replay_core::galaxy_runtime::TargetModeInput { player, abil, index, state },
                ));
            }
            "STriggerDialogControlEvent" => {
                // Message 0x30037, case 15 of 0xc27af0: 0x9f4cd0 writes nothing for event types 6 and 7; 0xb0da60
                // builds trigger event 0x11 (TriggerAddEventDialogControl) when a script listens.
                let Some(kind @ (6 | 7)) = event.payload["m_eventType"].as_u64()
                    .filter(|_| event.payload["m_eventData"].get("None").is_some()) else {
                    return Err(format!("STriggerDialogControlEvent {}: needs 0x9f4cd0", event.payload));
                };
                self.trigger_events.push((
                    hots_replay_core::galaxy_runtime::ScriptEvent::DialogControl {
                        player,
                        control: event.payload["m_controlId"].as_u64().and_then(|v| u32::try_from(v).ok())
                            .ok_or("invalid replay dialog control id")?,
                        kind: kind as u32,
                    },
                    format!("dialog control event {}", event.payload),
                ));
            }
            _ => return Err(format!("unimplemented replay event {kind}: {}", event.payload)),
        }
        if let Some(clients) = &mut self.client_crc { clients.orders_done(self.order_serial.value()); }
        Ok(None)
    }

    fn talent_slot(&self, player: u8, index: u32) -> Result<(u32, u32), String> {
        let catalog = &self.startup.script_catalog;
        let hero = &self.player_loadouts[player as usize][0];
        let number = |key| -> Result<u32, String> {
            let path = format!("TalentTreeArray[{index}].{key}");
            catalog.get("hero", hero, &path)?.parse().map_err(|_| format!("invalid {hero}/{path}"))
        };
        Ok((number("Tier")?, number("Column")?))
    }

    /// 0xb10650 -> 0xb0e7a0. A replay selection and a selection from Galaxy
    /// share the same gate. A second selection cannot raise the event twice.
    fn select_talent(&mut self, player: u8, index: u32) -> Result<(), String> {
        if player >= 16 { return Ok(()); }
        let p = player as usize;
        let hero = &self.player_loadouts[p][0];
        let catalog = &self.startup.script_catalog;
        if index >= catalog.array_count("hero", hero, "TalentTreeArray")? { return Ok(()); }
        let (tier, _) = self.talent_slot(player, index)?;
        if tier >= 32 || self.talent_tiers_enabled & (1 << tier) == 0
            || self.selected_talents[p][tier as usize].is_some() {
            return Ok(());
        }
        let talent = format!("TalentTreeArray[{index}]");
        for (field, required) in [("PrerequisiteTalentArray", true), ("RestrictedTalentArray", false)] {
            let array = format!("{talent}.{field}");
            for i in 0..catalog.array_count("hero", hero, &array)? {
                let link = catalog.get("hero", hero, &format!("{array}[{i}]"))?;
                if self.learned_talents[p].contains(link) != required { return Ok(()); }
            }
        }
        // 0xb0e610 checks earlier enabled tiers which exist in the hero catalog.
        let mut level = None;
        for i in 0..catalog.array_count("hero", hero, "TalentTierArray")? {
            let number = |key| -> Result<u32, String> {
                let path = format!("TalentTierArray[{i}].{key}");
                catalog.get("hero", hero, &path)?.parse().map_err(|_| format!("invalid {hero}/{path}"))
            };
            let earlier = number("Tier")?;
            if earlier == tier {
                level = Some(number("Level")?);
            } else if earlier < tier && self.talent_tiers_enabled & (1 << earlier) != 0
                && self.selected_talents[p][earlier as usize].is_none() {
                return Ok(());
            }
        }
        let level = level.ok_or_else(|| format!("0xb0e610: {hero} missing tier {tier}"))?;
        if self.talent_tree_levels[p] < level { return Ok(()); }
        self.selected_talents[p][tier as usize] = Some(index);
        self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::TalentSelected(player));
        Ok(())
    }

    fn first_player_user(&self, player: u8) -> Option<usize> {
        // Client virtuals +0x118 and +0x128 (0x1325020 / 0x1324fc0)
        // read the user-to-player mapping independently of the active mask.
        self.client.slots[..16]
            .iter()
            .position(|&slot| slot == player)
    }

    /// `0x9bca00` and `0x992580` for a unit whose removal timer ended; its abilities go at the end of the walk.
    fn forget_unit(&mut self, objects: &mut Objects, tag: u32) {
        // The unit is freed in the unit pass, before the next region pass (phase 1), so that pass skips its
        // tag (0xb4a940) whether or not 0x9b9cb0 -> 0xb4b980 dropped it from the region lists first: no event
        // either way. The tag is dropped here; tags are never reused (the generation grows).
        self.detach_from_regions(tag);
        self.units.behavior_crc.free_unit(tag).expect("the unit's behavior slots are live");
        self.units.markers.detach_unit(tag).expect("the unit's markers are live");
        objects.remove_unit_from_groups(tag);
        self.presentation.remove_unit(tag);
        for selection in self
            .user_selection
            .iter_mut()
            .chain(&mut self.player_selection)
        {
            selection.remove(&tag);
        }
        // 0x992580 -> 0x1cf44e0: a player unit's controller instance goes with the unit.
        if self.ai_controllers.remove(&tag).is_some() {
            self.units.unregister_ai_tree(tag);
        }
        self.ai_state.remove(&tag);
        self.ability_disables.retain(|(owner, _)| *owner != tag);
        if let Some(index) = self.ai_player_units.iter().position(|&unit| unit == tag) {
            self.ai_player_units.swap_remove(index);
        }
    }

    /// `0xc378a0`, `vt+0x130` of a `CBehaviorTrail`.
    fn update_trails(&mut self, objects: &Objects, tag: u32, game_loop: u32) -> Result<(), String> {
        for (index, name) in self.units.behavior_crc.trails(tag, game_loop) {
            let catalog = &self.startup.script_catalog;
            let (_, layers) = catalog.record_layers("behavior", &name)?;
            let ctx = replay_effects::Context { caster: tag, source: tag, target: tag, node: 0 };
            let mut failed = [false; 2];
            for (fails, path) in failed.iter_mut().zip(["RemoveValidatorArray", "DisableValidatorArray"]) {
                for check in super::ScriptCatalog::array_slots(&layers, path)?.values() {
                    let validator = check.attribute("value").ok_or("missing trail validator")?;
                    if !self.live_effects(objects).validate(validator, ctx, &mut BTreeSet::new())? {
                        *fails = true;
                        break;
                    }
                }
            }
            let unit = self.units.get(tag).ok_or("missing trail owner")?;
            // 0x991190: a unit a mover carries takes its rotation from the mover, not ported.
            if unit.flying && !failed[0] && !failed[1] {
                return Err("0x997e30: the rotation of a carried unit".into());
            }
            let pose = super::behavior_trail::Pose {
                position: unit.position, height: unit.flight_height, facing: unit.facing,
            };
            let order = unit.created_order;
            self.units.behavior_crc
                .update_trail(self.startup, index, failed[0], failed[1], &pose, order)
                .map_err(|rva| format!("behavior {name}: 0x{rva:x}"))?;
        }
        Ok(())
    }

    fn update_pathing_probes(&mut self, objects: &Objects, tag: u32, game_loop: u32) -> Result<(), String> {
        use hots_replay_core::{catalog_value::{fangle, parse_fixed}, engine_math::{atan2, mul, sin_binary}};
        let Some(motion) = self.motion.as_ref() else { return Ok(()) };
        let velocity = motion.velocity(tag);
        let pending = self.units.get(tag)
            .filter(|unit| unit.is_alive() && (!unit.pathing_probes.is_empty() || velocity.is_some()))
            .map(|unit| (tag, unit.position, unit.pathing_probes.clone()));
        let catalog = &self.startup.script_catalog;
        for (tag, pos, probes) in pending {
            let v = velocity.unwrap_or_default();
            self.units.get_mut(tag).ok_or("missing mover")?.velocity = v;
            let ctx = replay_effects::Context { caster: tag, source: tag, target: tag, node: 0 };
            for (slot, (name, old)) in probes.into_iter().enumerate() {
                // 0xa5a570 updates a behavior from its `+0x18` on.
                if !self.units.behavior_crc.due(tag, &name, game_loop) {
                    continue;
                }
                let (_, layers) = catalog.record_layers("behavior", &name)?;
                let mut enabled = true;
                for check in super::ScriptCatalog::array_slots(&layers, "DisableValidatorArray")?.values() {
                    let validator = check.attribute("value").ok_or("missing probe validator")?;
                    if !self.live_effects(objects).validate(validator, ctx, &mut BTreeSet::new())? {
                        enabled = false;
                        break;
                    }
                }
                // 0xc36340: a failing disable validator sets `+0x78 & 0x40` and counts into `+0x49`.
                self.units.behavior_crc.set_disabled(tag, &name, !enabled);
                let mut hits = 0;
                if enabled {
                    for mask in ["Unpathable", "Building", "Cliff"] {
                        if catalog.get("behavior", &name, &format!("HitMask[{mask}]"))? != "1" {
                            return Err(format!("unsupported pathing mask on {name}"));
                        }
                    }
                    // 0xc35e5e scales velocity before CORDIC. The offset is
                    // rotated directly, with four independent fixed products.
                    let bearing = atan2((v[0] as u32) << 4, (v[1].wrapping_neg() as u32) << 4);
                    let table = self.startup.sin_table.as_ref().ok_or("missing probe sine table")?;
                    for (n, offset) in super::ScriptCatalog::array_slots(&layers, "Offsets")? {
                        if offset.attribute("RelativeFacing") != Some("Velocity") || v == [0, 0] {
                            return Err(format!("unsupported probe facing on {name}"));
                        }
                        let angle = offset.attribute("OffsetAngle").and_then(fangle).ok_or("invalid probe angle")?;
                        let axis = |key| -> Result<i32, String> {
                            let path = format!("Offsets[{n}].OffsetVector.{key}");
                            let value = replay_effects::field(&layers, &path).unwrap_or("0");
                            parse_fixed(value).ok_or_else(|| format!("invalid {name} {path}"))
                        };
                        let [dx, dy] = [axis("X")?, axis("Y")?];
                        let rotation = bearing.wrapping_add(angle as u32);
                        let sine = |a: u32| {
                            let binary = a << 17;
                            let sign = (binary as i32) >> 31;
                            ((sin_binary(table, binary) >> 18) ^ sign).wrapping_sub(sign)
                        };
                        let (sin, cos) = (sine(rotation), sine(rotation.wrapping_add(0x2000)));
                        let x = mul(dx, cos) - mul(dy, sin);
                        let y = mul(dy, cos) + mul(dx, sin);
                        let blocked = !self.motion.as_mut().unwrap().pathing_passable((pos[0] + x, pos[1] + y));
                        if blocked {
                            // +0xc0 stores a bit per offset. A different set of
                            // contacts can trigger the effect even at equal count.
                            hits |= 1u32 << (n & 31);
                        }
                    }
                }
                if hits != old {
                    // 0xc35c40 on disable notifies while the old mask is
                    // still visible. A normal scan publishes the new mask first.
                    if enabled {
                        self.units.get_mut(tag).ok_or("missing probe owner")?.pathing_probes[slot].1 = hits;
                    }
                    let effect = catalog.get("behavior", &name, "HitsChangedEffect")?;
                    if !effect.is_empty() {
                        // `0xc35c40` -> `0xa96180`: in a child of the probe behavior's context.
                        let link = super::behavior_pool::BehaviorPool::link_index(catalog, &name).ok();
                        let parent = link.and_then(|link| self.units.behavior_crc.context_of(tag, link));
                        let mut effects = self.live_effects(objects);
                        let ctx = effects.behavior_context(parent, ctx, tag, link, Some(0));
                        effects.run_effect(effect, ctx)?;
                    }
                    if !enabled {
                        self.units.get_mut(tag).ok_or("missing probe owner")?.pathing_probes[slot].1 = 0;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn advance_periodic_buffs(&mut self, objects: &mut Objects, game_loop: u32) -> Result<(), String> {
        // 0x98589d samples the score banks after the AI pass and before the unit walk.
        self.sample_score_banks();
        let step = hots_replay_core::tick::TICK << 4;
        // The second walk of 0x999550. A unit made during it has +0x94 = 0x989880 (the next loop), so 0x999773 skips it.
        let tags: Vec<u32> = self.units.tags_in_list_order().collect();
        let mut removed = Vec::new();
        for tag in tags {
            // 0x999788 -> 0x999160 up to the behaviors.
            self.units.walked = tag;
            let mut arrived = false;
            if let Some(mut motion) = self.motion.take() {
                let mut serial = std::mem::take(&mut self.order_serial);
                let mut effects = self.live_effects(objects);
                let mut world = replay_effects::CastWorld { effects: &mut effects };
                let result = motion.begin_unit_update(world.effects.view.startup, tag, &mut world, &mut serial);
                let error = effects.error.take();
                self.order_serial = serial;
                self.motion = Some(motion);
                arrived = result?;
                error.map_or(Ok(()), Err)?;
            }
            self.update_pathing_probes(objects, tag, game_loop)?;
            self.update_trails(objects, tag, game_loop)?;
            self.units.count_tokens(tag, game_loop);
            // 0x99921b: 0xa5a570.
            self.periodic_effects += replay_effects::advance_periodic_buffs(
                &self.startup.script_catalog,
                self.random,
                &mut self.streams,
                &mut self.units,
                objects,
                SearchView { startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances, upgrades: &self.upgrades, spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents) },
                &mut self.persistents,
                &[tag],
                game_loop,
                step,
            )?;
            // 0x999238 .. 0x999331: the cooldowns, the order queue and the regeneration.
            if let Some(mut motion) = self.motion.take() {
                let mut effects = self.live_effects(objects);
                let mut world = replay_effects::CastWorld { effects: &mut effects };
                let result = motion.finish_unit_update(world.effects.view.startup, tag, arrived, &mut world);
                let error = effects.error.take();
                self.motion = Some(motion);
                result?;
                error.map_or(Ok(()), Err)?;
            }
            // 0x999798: 0xaa6ad0 for a unit only marked so far (+0x39 & 2).
            if super::effect_missile::end_death(&mut self.units, &mut self.persistents.flights, tag) {
                self.live_effects(objects).end_death_behaviors(tag)?;
                self.leave_pathing(tag)?;
                self.detach_from_regions(tag);
            }
            // 0x9997a1: the removal timer. A unit the persistents or the movers kill starts it in the next loop.
            if self.units.advance_removal(tag, step) {
                self.forget_unit(objects, tag);
                removed.push(tag);
            }
        }
        self.units.walked = 0;
        // A unit created before this pass already holds its abilities (`register_new`).
        self.ability_costs.register_new(self.startup, &mut self.units);
        // Pending ability lists are drained last owner first.
        for &tag in removed.iter().rev() {
            self.ability_costs.remove(tag);
        }
        // 0x999550 walk 3 calls 0xb58a50 (persistents pass) at 0x99985d after behaviors (0xa5a570).
        self.periodic_effects += effect_persistent::advance_persistents(
            &self.startup.script_catalog,
            self.random,
            &mut self.streams,
            &mut self.units,
            objects,
            SearchView { startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances, upgrades: &self.upgrades, spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents) },
            &mut self.persistents,
            game_loop,
            step,
        )?;
        self.settle_hits()
    }

    /// The last walk of `0x999550`, after the crowd pass.
    pub fn advance_missile_searches(&mut self, objects: &Objects) -> Result<(), String> {
        // The unit walk before it (0xb9cbe0).
        self.units.markers.expire_attached()?;
        if !self.persistents.flights.is_empty() {
            super::effect_missile::search(&mut self.live_effects(objects))?;
            self.settle_hits()?;
        }
        if let Some(motion) = self.motion.as_mut() {
            motion.end_unit_walk();
        }
        Ok(())
    }

    /// `0x9b8fc0` -> `0x9b90f0` -> `0x9b5370` for one hit. A unit whose order acquires nothing (a move or a cast,
    /// `vt+0x48` at most Passive), whose `Response` is Nothing or whose own acquire level is at most Passive does not
    /// answer. The weapon scan `0xbda0c0` reaches `0xbde0e0`: the larger of `Range` and `MinScanRange` past both radii;
    /// a source inside it would get an attack order, which is not ported.
    fn answer_hit(&self, hit: &super::unit_pool::DamageHit) -> Result<(), String> {
        let (Some(target), Some(source)) = (self.units.get(hit.target), self.units.get(hit.source)) else { return Ok(()) };
        let catalog = &self.startup.script_catalog;
        let kind = target.unit_type.as_str();
        if !target.is_alive()
            || matches!(catalog.get("unit", kind, "Response").unwrap_or("0"), "0" | "Nothing")
            || matches!(catalog.get("unit", kind, "DefaultAcquireLevel").unwrap_or("0"), "0" | "None" | "1" | "Passive")
            || self.motion.as_ref().is_some_and(|motion| motion.has_order(hit.target))
        {
            return Ok(());
        }
        let (_, layers) = catalog.record_layers("unit", kind)?;
        let mut reach = None;
        for slot in super::ScriptCatalog::array_slots(&layers, "WeaponArray")?.values() {
            let Some(link) = slot.attribute("Link").filter(|link| !link.is_empty()) else { continue };
            for name in ["Range", "MinScanRange"] {
                let text = catalog.get("weapon", link, name).ok().or_else(|| catalog.catalog_default("weapon", link, name));
                let value = text.as_deref().and_then(hots_replay_core::catalog_value::parse_fixed)
                    .ok_or_else(|| format!("weapon {link}.{name}: {text:?}"))?;
                reach = reach.max(Some(i64::from(value)));
            }
        }
        let Some(reach) = reach else { return Ok(()) };
        let reach = reach + i64::from(target.radius()) + i64::from(source.radius());
        let [dx, dy] = [0, 1].map(|axis| i64::from(target.position[axis]) - i64::from(source.position[axis]));
        if dx * dx + dy * dy > reach * reach {
            return Ok(());
        }
        Err(format!("0x9b5370: unit {:#x} ({kind}) answers the hit of effect {:?}", hit.target, hit.effect))
    }

    /// What the hits since the last call leave to the world: the answers of the damaged units and the custom scores
    /// (`0x9dff40`).
    fn settle_hits(&mut self) -> Result<(), String> {
        // 0x9976a0 and 0x99aac0 of the deaths that ended inside an effect.
        for tag in std::mem::take(&mut self.units.left_world) {
            self.leave_pathing(tag)?;
            self.detach_from_regions(tag);
        }
        for hit in std::mem::take(&mut self.units.damage_hits) {
            self.answer_hit(&hit)?;
        }
        self.add_effect_scores();
        self.apply_order_cancels()?;
        Ok(())
    }

    /// The `CEffectCancelOrder` runs of the effects (`0xc51a40` -> `Motion::cancel_order_effect`); the deleted
    /// orders give their marker slots back (`vt+0x10`, `0xb473d0`).
    fn apply_order_cancels(&mut self) -> Result<(), String> {
        for cancel in std::mem::take(&mut self.units.order_cancels) {
            let Some(motion) = self.motion.as_mut() else { continue };
            let command = cancel.command.as_ref().map(|(link, index)| (link.as_str(), *index));
            for slot in motion.cancel_order_effect(self.startup, cancel.unit, command, cancel.flags, cancel.count)? {
                self.units.markers.release(slot)?;
            }
            route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
        }
        Ok(())
    }

    /// The channel records of the casts a command cancelled (`Motion::freed_channels`, `0xbad210`).
    fn free_cancelled_channels(&mut self) -> Result<(), String> {
        let Some(motion) = self.motion.as_mut() else { return Ok(()) };
        for id in std::mem::take(&mut motion.freed_channels) {
            self.persistents.augments.free_channel(id)?;
        }
        Ok(())
    }

    /// `0x9dff40`: the custom scores effects added since the last call.
    fn add_effect_scores(&mut self) {
        let time = self.game_time;
        for (player, score, value) in self.units.score_updates.drain(..) {
            let history = self.custom_scores.entry((player, score)).or_default();
            history.set(time, history.at(time).wrapping_add(value as u32));
        }
    }

    /// The table a `global = false` set or get reaches (0x208bb80 / 0x208b5f0): the thread record's, or 0x9fb0a0's
    /// without a record; `global = true` reaches 0x9fb030's.
    fn data_scope(&self, thread: u64, global: bool) -> u64 {
        if global {
            DATA_GLOBAL
        } else if self.entryless.contains(&thread) {
            DATA_THREADLESS
        } else {
            thread
        }
    }

    /// 0x208c700: whether the table holds `key` (of any type).
    fn data_has_key(&self, scope: u64, key: &str) -> bool {
        self.data.get(&scope).is_some_and(|table| table.contains(key))
    }

    /// 0x9f98b0: a table destroyed, its references released in bucket order (0xbf7db0).
    fn destroy_data(&mut self, scope: u64, objects: &mut Objects) {
        if let Some(table) = self.data.remove(&scope) {
            for (_, entry) in table.ordered() {
                if data_managed(entry.kind) {
                    objects.release(entry.value);
                }
            }
        }
    }

    /// 0xaec7a0 at 0x98599c (after phase 1): the revealers queued by 0xaed480 destroyed in queue order; 0xaeb5b0
    /// releases each one's region.
    pub fn destroy_queued_revealers(&mut self, objects: &mut Objects) {
        for region in self.units.revealers.retire() {
            objects.release(region);
        }
    }

    /// A catalog link index for a model, unit type or portrait actor name (`0x5ebdb0` / `0x15facc0`
    /// for actors, `0x20db980` for models, `0x20dbdf0` for unit types). An empty name is the null link.
    fn source_catalog_link(&self, family: &str, name: &str, rva: u32) -> Result<u16, String> {
        if name.is_empty() {
            return Ok(u16::MAX);
        }
        let order = self
            .startup
            .script_catalog
            .link_order
            .as_ref()
            .ok_or_else(|| format!("{family} link {name:?}: needs catalog link order (0x{rva:x})"))?;
        let index = order
            .known_index(family, name)
            .or_else(|| order.probe_index(family, name))
            .ok_or_else(|| format!("{family} link {name:?}: not in the loaded catalog link order (0x{rva:x})"))?;
        u16::try_from(index)
            .map_err(|_| format!("{family} link {name:?}: index {index} does not fit a u16 link"))
    }

    /// The per-player Sound replacement of `name` from the equipped Skin/Mount (`ReplacementArray`
    /// `Catalog="Sound"` / `"VoiceOver"`), or an explicit script `CatalogLinkReplace` (`0x1464740`).
    /// Skin layers run before mount layers; within one record the first matching entry wins.
    fn sound_replacement(&self, player: u32, name: &str) -> Result<Option<String>, String> {
        if player >= 16 {
            return Ok(None);
        }
        if let Some(replacement) = self.link_replacements.get(&(player as u8, "Sound", name.to_owned())) {
            return Ok(Some(replacement.clone()));
        }
        let catalog = &self.startup.script_catalog;
        for (family, index) in [("Skin", 1usize), ("Mount", 2usize)] {
            let id = &self.player_loadouts[player as usize][index];
            if id.is_empty() {
                continue;
            }
            let (_, layers) = catalog.record_layers(family, id)?;
            for layer in layers {
                for node in layer.nodes.iter() {
                    if node.path.as_ref() == "ReplacementArray"
                        && matches!(node.attribute("Catalog"), Some("Sound" | "VoiceOver"))
                        && node.attribute("From") == Some(name)
                    {
                        if let Some(to) = node.attribute("To") {
                            return Ok(Some(to.to_owned()));
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    /// `0x5dc9a0`: resolve a sound record for a player and take its `+0x40` Sound link index. A remapped
    /// name follows the same record/default lookup; `0xffff` is a known null (empty, missing or default
    /// record). An existing record whose Sound link index cannot be derived is an error (`0x5ed190`).
    fn resolved_sound_index(&self, player: u32, name: &str) -> Result<u16, String> {
        if name.is_empty() {
            return Ok(u16::MAX);
        }
        let resolved = match self.sound_replacement(player, name)? {
            Some(replacement) => replacement,
            None => name.to_owned(),
        };
        if resolved.is_empty() {
            return Ok(u16::MAX);
        }
        let catalog = &self.startup.script_catalog;
        match catalog.contains("Sound", &resolved) {
            Some(true) => {}
            Some(false) => return Ok(u16::MAX),
            None => return Err(format!("transmission sound {resolved:?}: Sound catalog XML is not loaded")),
        }
        let (_, layers) = catalog.record_layers("Sound", &resolved)?;
        // The layers run root first: the entry itself is last.
        if layers.last().and_then(|record| record.nodes.first()).and_then(|node| node.attribute("default")) == Some("1") {
            return Ok(u16::MAX);
        }
        catalog
            .link_order
            .as_ref()
            .and_then(|order| order.known_index("Sound", &resolved))
            .and_then(|index| u16::try_from(index).ok())
            .ok_or_else(|| format!("transmission sound {resolved:?}: needs 0x5ed190 Sound link index (known Sound link order)"))
    }

    /// The sound link a transmission keeps at `+0x1a8`: `0x201be80` resolves the handle through
    /// `0x5f3470` -> `0x5dc9a0` (per-player ReplacementArray remap, then the Sound record), and
    /// `0x201be40` -> `0x5e1710` reads the resolved record's `+0x40` index (0xffff when none).
    fn transmission_sound(&self, handle: u32, player: u32, objects: &Objects) -> Result<u16, String> {
        let Some(Object::SoundLink { catalog: name, .. }) = objects.get(handle) else {
            return Ok(u16::MAX);
        };
        let name = name.clone();
        self.resolved_sound_index(player, &name)
    }

    /// `0x20db2d0` / `0x20db340` -> `0x9f11b0` -> `0x9f04a0`: build the transmission node.
    #[allow(clippy::too_many_arguments)]
    fn send_transmission(
        &mut self,
        thread: u64,
        group: u32,
        source_handle: u32,
        target: u32,
        portrait_actor: u32,
        portrait_anim: u32,
        sound_handle: u32,
        duration: u32,
        duration_type: u32,
        wait: u32,
        source_player: u32,
        at_1e0: u16,
        objects: &mut Objects,
    ) -> Result<u32, String> {
        // 0x20db340: the thread's last sent transmission starts at 0.
        self.transmission_last.insert(thread, 0);
        if source_player > 16 {
            return Ok(0);
        }
        let Some(Object::PlayerGroup(audience)) = objects.get(group) else {
            return Ok(0);
        };
        let audience = u32::from(*audience);
        let Some(source) = self.transmission_source(source_handle, objects)? else {
            return Ok(0);
        };
        let actor = objects.string(portrait_actor)?.to_owned();
        let portrait_actor = self.source_catalog_link("Actor", &actor, 0x5dddf0)?;
        let portrait_anim_props = super::transmissions::anim_props(objects.string(portrait_anim)?)?;
        let sound = self.transmission_sound(sound_handle, source_player, objects)?;
        let id = self.transmissions.send(super::transmissions::Send {
            audience,
            playing_users: u32::from(self.soundtrack_wait_players()),
            source,
            target,
            portrait_actor,
            portrait_anim_props,
            sound: Some(sound),
            duration,
            duration_type,
            source_player: source_player as u8,
            at_1e0,
        });
        self.transmission_last.insert(thread, id);
        if wait != 0 && !self.transmissions.is_complete(id) {
            return Err("transmission suspension needs replay completion inputs".into());
        }
        Ok(id)
    }

    /// Resolve a transmission source handle (`0x20daf70` object behind type 0x14): unit sources fill
    /// kind_and_tag, model/unit-type sources one of the two source links, and movie sources the name.
    fn transmission_source(&self, handle: u32, objects: &Objects) -> Result<Option<super::transmissions::Source>, String> {
        if let Some(stored) = self.presentation.transmission_source(handle) {
            let mut links = [u16::MAX; 2];
            let mut name = String::new();
            if let Some(model) = &stored.model {
                links[1] = self.source_catalog_link("Model", model, 0x20db980)?;
            }
            if let Some(unit_type) = &stored.unit_type {
                links[0] = self.source_catalog_link("Unit", unit_type, 0x20dbdf0)?;
            }
            if let Some(movie) = &stored.movie {
                name = movie.clone();
            }
            return Ok(Some(super::transmissions::Source {
                unit: stored.unit,
                flags: stored.flags,
                anim_props: stored.anim_props.clone(),
                links,
                name,
            }));
        }
        match objects.get(handle) {
            Some(Object::TransmissionSource { unit, flags, anim_props, unported }) => {
                if let Some(constructor) = unported {
                    return Err(format!("transmission from {constructor}: its source fields are not ported"));
                }
                Ok(Some(super::transmissions::Source::unit(*unit, *flags, anim_props.clone())))
            }
            _ => Ok(None),
        }
    }

    /// `0xb224b0` at `0x9859a6`: the augment records freed in the step become reusable and the pool is trimmed.
    pub fn retire_augment_records(&mut self) {
        self.persistents.augments.retire();
    }

    /// `0xa9b400` at `0x9859ab`: the behavior slots retired in the step join the free list.
    pub fn recycle_behavior_slots(&mut self) {
        self.units.behavior_crc.retire_freed();
    }

    pub fn recycle_removed_units(&mut self) {
        self.units.recycle_removed_slots();
    }

    pub fn advance_fidgets(&mut self, game_loop: u32) -> Result<(), String> {
        let step = hots_replay_core::tick::TICK << 4;
        self.units.advance_fidgets(
            game_loop,
            step,
            &mut self.streams[ACTOR_STREAM as usize],
            |tag| self.motion.as_ref().is_some_and(|motion| motion.has_order(tag)),
            |tag, turret| self.presentation.fidget_animation(tag, turret),
            self.random,
        )
    }

    pub fn relink_units(&mut self) {
        self.units
            .relink(&mut self.streams[ACTOR_STREAM as usize], self.random);
    }

    /// `0xa25bf0` over an order's validator (`0xb8a850`): the node's Source and Target are the unit, which this
    /// port's context keeps as caster and target.
    // Script and replay orders share ability resolution, validation and execution.
    fn issue_order(&mut self, objects: &Objects, tag: u32, catalog: &String, index: u8,
        queue: u32, point: &Option<[i32; 2]>) -> Result<u32, String> {
        let Some(unit) = self.units.get(tag) else { return Ok(0) };
        if !self.has_abil(catalog) {
            return Ok(0);
        }
        let class = self.startup.script_catalog.record_class("abil", catalog)?;
        // 0xa532f0 replaces the command link with the resolved
        // instance link before validation, execution and order events.
        let instance;
        let catalog = if (class, index, queue, point.is_none()) == ("CAbilStop", 0, 0, true) {
            let Some(link) = super::unit_motion::stop_ability(self.startup, &unit.unit_type, catalog)? else {
                return Ok(0);
            };
            instance = link;
            &instance
        } else {
            if !self.startup.unit_type_has_ability(&unit.unit_type, catalog)? {
                return Ok(0);
            }
            catalog
        };
        // 0xb96710 -> 0xb968b0 -> 0xb131c0. 0xb134c0 combines
        // the signed disable counter and the unit's +0x4f flag.
        // Rejection precedes order allocation, movement and events.
        let disabled = i32::from(i8::from(self.ability_disables.contains(&(tag, catalog.clone())))
            .wrapping_add(unit.ability_suppression(&catalog, class)))
            + i32::from(unit.modified("DisableAbils")) > 0;
        if disabled && matches!((class, index), ("CAbilMove" | "CAbilStop", 0)) {
            return Ok(0);
        }
        // 0x2053940 -> 0x205d4a0 -> 0x205d790 -> 0xa53180.
        // c_orderQueueReplace uses the ordinary unit queue, without
        // a selection, user command sequence or command manager.
        // Index 3 is the acquiring move the unit think trees issue (0x1d75490); 2 is HoldPos.
        let move_point = match (class, index, queue, point) {
            ("CAbilMove", 0 | 2 | 3, 0, Some([x, y])) => Some((*x, *y)),
            _ => None,
        };
        if (point.is_some() && move_point.is_none()) || disabled {
            return Err(format!("0xa53180: {class} {catalog}[{index}] queue {queue}, point {point:?}, disabled {disabled}"));
        }
        if move_point.is_none() && (class, index, queue) != ("CAbilStop", 0, 0) {
            return Err(format!("0xa53180: {class} {catalog}[{index}] queue {queue}"));
        }
        if move_point.is_some() && super::unit_motion::move_abil(self.startup, &unit.unit_type)? != *catalog {
            return Err(format!("0xa53180: ambiguous point move ability {catalog}"));
        }
        let queued = self.motion.as_ref().and_then(|motion| motion.queue_head(tag));
        for validator in super::unit_motion::order_validator_links(self.startup, catalog, u8::try_from(index).ok(), queued)? {
            if !self.order_validator_passes(objects, &validator, tag)? {
                return Ok(0);
            }
        }
        if let Some(target) = move_point {
            if self.motion.is_none() {
                self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
                self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
            }
            let motion = self.motion.as_mut().expect("motion built above");
            motion.replace_move_command(self.startup, &mut self.units, tag, target, index, None, &mut self.order_serial)?;
            route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
            self.free_cancelled_channels()?;
            return Ok(1);
        }
        use hots_replay_core::galaxy_runtime::ScriptEvent;
        if let Some(motion) = &mut self.motion {
            motion.stop(tag)?;
            route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
        }
        self.order_serial.allocate();
        // Stop completes synchronously. 0xb185f0 and 0xb185b0
        // report execute and completion before 0xadd670.
        let mut events = Vec::new();
        for stage in [-3, -6] {
            events.push((
                ScriptEvent::UnitAbility { unit: tag, target: None, abil: catalog.clone(), index: index, stage },
                format!("order stage {stage} of unit {tag:#x} (0xb189b0)"),
            ));
        }
        events.push((
            ScriptEvent::UnitOrder { unit: tag, abil: catalog.clone(), index: index, target: None },
            format!("order of unit {tag:#x} (0xadd670)"),
        ));
        route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut events);
        Ok(1)
    }

    /// `0x1d74590` -> `0x13430e0`: AI `AbilityEnqueue` with a point target, using the same `Motion::cast`
    /// execution as a replay `SCmdEvent` (non-user manager, flags `0x800`). Returns false when a validator drops
    /// the order; unit-target orders and the AI throttle fail closed in the caller.
    fn ai_ability_cast(
        &mut self,
        objects: &Objects,
        tag: u32,
        ability: &str,
        target: [i32; 2],
        cmd_flags: u32,
    ) -> Result<bool, String> {
        let unit = self.units.get(tag).ok_or("AbilityEnqueue caster is gone")?.clone();
        let params = super::abil_effect_target::params(self.startup, ability)?;
        let queued_head = self.motion.as_ref().and_then(|motion| motion.queue_head(tag));
        let validators = super::unit_motion::order_validator_links(
            self.startup, ability, Some(0), queued_head,
        )?;
        for validator in validators {
            if !self.order_validator_passes(objects, &validator, tag)? {
                return Ok(false);
            }
        }
        if self.motion.is_none() {
            self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
            self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
        }
        let start_loop = (self.game_time / hots_replay_core::tick::TICK) as u32 + 2;
        let motion = self.motion.as_mut().expect("motion built above");
        let mut effects = replay_effects::Effects {
            catalog: &self.startup.script_catalog,
            table: self.random,
            streams: &mut self.streams,
            units: &mut self.units,
            objects,
            view: SearchView {
                startup: self.startup,
                filter_names: &self.filter_names,
                alliances: &self.alliances,
                upgrades: &self.upgrades,
                spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }),
                vision: Some(&self.vision),
                pathing: self.pathing.as_ref(),
                talents: Some(&self.learned_talents),
            },
            guard: Default::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut self.persistents,
            persistents_start_loop: start_loop,
        };
        if effects.ability_cooldown_running(tag, ability)? {
            return Err(format!("{ability}: AI command while its cooldown runs (0xaae400) is not ported"));
        }
        if effects.ability_charge_missing(tag, ability)? {
            return Err(format!("{ability}: AI command without a charge left (0xaaeed0) is not ported"));
        }
        let mut cast_world = replay_effects::CastWorld { effects: &mut effects };
        let cast = motion.cast(
            self.startup,
            &unit,
            &mut cast_world,
            tag,
            ability,
            0,
            Some((target[0], target[1])),
            params,
            (0, 0, None, unit.owner),
            cmd_flags,
            &mut self.order_serial,
        );
        cast?;
        if let Some(error) = effects.error.take() {
            return Err(error);
        }
        route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
        Ok(true)
    }

    fn order_validator_passes(&mut self, objects: &Objects, validator: &str, unit: u32) -> Result<bool, String> {
        let effects = self.live_effects(objects);
        let context = super::replay_effects::Context { caster: unit, source: unit, target: unit, ..Default::default() };
        effects.validate(validator, context, &mut BTreeSet::new())
    }

    fn live_effects<'w>(&'w mut self, objects: &'w Objects) -> replay_effects::Effects<'w> {
        let start_loop = self.persistent_start_loop();
        super::replay_effects::Effects {
            catalog: &self.startup.script_catalog,
            table: self.random,
            streams: &mut self.streams,
            units: &mut self.units,
            objects,
            view: SearchView {
                startup: self.startup,
                filter_names: &self.filter_names,
                alliances: &self.alliances,
                upgrades: &self.upgrades,
                spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents),
            },
            guard: Default::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut self.persistents,
            persistents_start_loop: start_loop,
        }
    }

    /// Players whose join (event 102) waits for the next loop's trigger walk, in the order it raises them.
    pub fn pending_player_joins(&self) -> impl Iterator<Item = u8> + '_ {
        (0..16).filter(|player| self.returning_players & (1 << player) != 0)
    }

    /// The start of a loop's replay events.
    pub fn begin_loop_events(&mut self, _objects: &Objects) -> Result<(), String> {
        // Before `clock.advance` the engine's global notify clock equals the previous tick time.
        self.persistents.pool7c.g_time = self.game_time;
        self.presentation.begin_frame();
        if let Some(motion) = self.motion.as_mut() {
            motion.begin_loop();
        }
        // User joins update ClientSync immediately. The corresponding
        // change of control takes effect in the next simulation frame.
        let returning = std::mem::take(&mut self.returning_players);
        for player in 0..16 {
            if returning & (1 << player) != 0 {
                self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::PlayerJoin(player));
            }
        }
        Ok(())
    }

    /// 0x1d4fda0, 0x1d50750. Only the initial single-controller assignment with
    /// no explicit interests and intact lanes. Stop when candidate ranking matters.
    fn staging_goal(&self, team: u32) -> Result<super::ai_tree::LaneGoal, String> {
        let catalog = &self.startup.script_catalog;
        // 0x1d4fdbb stops generating staging candidates after the gates open.
        if self.ai_game_started {
            return Err("0x1d488fc: post-start AI goal assignment needs live lane priorities".into());
        }
        let records = catalog.records.get("goal").ok_or("0x1d4fda0: no goal catalog")?;
        let mut candidates = records.iter().filter(|(id, defs)| !id.starts_with("__default__")
            && defs.iter().any(|r| r.class.as_ref() == "CGoalLaneStaging"));
        let (id, _) = candidates.next().ok_or("0x1d4fda0: missing lane staging class")?;
        if candidates.next().is_some() || !self.ai_interests.is_empty() {
            return Err("0x1d4fda0: competing goal records or explicit interests".into());
        }
        let max = catalog.get("goal", id, "MaxStagingRange")?;
        let distance = hots_replay_core::catalog_value::parse_fixed(max).ok_or("invalid staging range")?;
        // 0x1d4fda0 emits equally weighted (0x1000) candidates in lane
        // registration order when no explicit interests were selected.
        // 0x1d37930 selects +0x20 vs +0x88 by alliance table 5,
        // bit 11. The team need not itself be a team player slot.
        let low_side = self.view().alliance_mask(5, team) & (1 << 11) != 0;
        let mut first = None;
        for (&lane, data) in &self.lanes {
            let position = data.staging_point(&self.units, team, low_side, distance)?;
            first.get_or_insert(super::ai_tree::LaneGoal::staging(lane, position));
        }
        first.ok_or("0x1d4fda0: no lane assignment".into())
    }

    /// 0x1ce4270 alternates team and unit work for each representative.
    /// Reverse kind-0 alliances assign an owner only to a unique team.
    pub fn advance_player_ai(&mut self) -> Result<(), String> {
        // No player enabled at manager +0xb0: 0x1ce4270 returns before advancing the cursor.
        if self.ai_difficulty.iter().all(Option::is_none) || self.ai_team_representatives.is_empty() {
            return Ok(());
        }
        if self.ai_team_cursor >= self.ai_team_representatives.len() {
            self.ai_team_cursor = 0;
            self.ai_unit_phase = false;
        }
        let team = self.ai_team_representatives[self.ai_team_cursor].0;
        let mut active = Vec::new();
        for &tag in &self.ai_player_units {
            let Some(path) = self.ai_controllers.get(&tag) else { continue };
            let Some(unit) = self.units.get(tag) else { continue };
            let Some(difficulty) = self.ai_difficulty[usize::from(unit.owner)] else { continue };
            if !unit.is_alive() { continue; }
            let mask = self.view().alliance_mask(0, u32::from(unit.owner));
            let mut teams = self.ai_team_representatives.iter().filter(|(p, _)| mask & (1 << *p) != 0);
            if teams.next().map(|t| t.0) == Some(team) && teams.next().is_none() {
                active.push((tag, path, difficulty));
            }
        }
        if active.len() > 1 {
            return Err("0x1ce4270: multi-controller goal assignment needs the team solver".into());
        }
        for (tag, path, difficulty) in active {
            let unit = self.units.get(tag).expect("live AI registration");
            if self.ai_unit_phase {
                let tree = self.ai_programs.get(path).ok_or_else(|| format!("0x1cf1840: no tree for {tag:#x}"))?;
                let order = self.motion.as_ref().and_then(|m| m.point_order(tag));
                let has_order = order.is_some();
                let goal = self.ai_state.get(&tag).and_then(|state| state.goal);
                if let Some(leader) = goal.and_then(|g| g.target) {
                    let center = self.units.get(leader).ok_or("lost Follow target")?.position;
                    let allies = self.view().alliance_mask(0, unit.owner.into());
                    let range = self.startup.script_catalog.get("goal", "Follow", "MaxFollowRange")?;
                    let reach = hots_replay_core::catalog_value::parse_fixed(range).ok_or("invalid Follow range")?
                        + unit.radius() as i32;
                    if unit.current_vitals[0] != unit.max_vitals[0] || self.units.iter().any(|(_, enemy)| {
                        let dx = i64::from(enemy.position[0] - center[0]);
                        let dy = i64::from(enemy.position[1] - center[1]);
                        enemy.owner != 0 && enemy.owner < 11 && allies & (1 << enemy.owner) == 0
                            && enemy.is_alive() && dx * dx + dy * dy <= i64::from(reach).pow(2)
                    }) {
                        return Err("Follow needs combat or recovery evaluation".into());
                    }
                } else if has_order {
                    return Err(format!("0x1cf81f0: AI unit {tag:#x} needs current order handling"));
                }
                let controller = self.ai_state.entry(tag).or_default();
                controller.safe_point = controller.assigned_safe_point;
                controller.evaluate(tree, unit, &self.units, self.startup, difficulty, order, &mut self.streams[2], self.random)
                    .map_err(|why| format!("0x2473510: {path} unit {tag:#x}: {why}"))?;
                if let Some(point) = controller.desired {
                    let motion = self.motion.as_mut().ok_or("Follow requires the navigation manager")?;
                    if controller.refresh_move(self.game_time as u32, unit.position, point) {
                        let dest = motion.pace_destination(self.startup, &self.units, tag, point)?;
                        controller.requested_point = Some(point);
                        controller.refresh = self.game_time as u32 + 0xb00;
                        controller.destination = Some(dest);
                    }
                    let dest = controller.destination.unwrap();
                    if motion.point_order(tag).map(|(_, p)| p) != Some(dest) {
                        motion.replace_move(self.startup, &mut self.units, tag, (dest[0], dest[1]), None, &mut self.order_serial)?;
                        route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
                        for id in std::mem::take(&mut motion.freed_channels) {
                            self.persistents.augments.free_channel(id)?;
                        }
                    }
                }
            } else {
                let goal = match self.ai_state.get(&tag).and_then(|c| c.follow_request) {
                    Some(leader) => {
                        let target = self.units.get(leader).filter(|u| u.is_alive()).ok_or("lost Follow leader")?;
                        super::ai_tree::LaneGoal::follow(leader, target.position)
                    }
                    None => self.staging_goal(team)?,
                };
                // 0x1d4c360 -> 0x1d461d0: Follow passes the midpoint
                // to the lane search. Each squared component is shifted
                // separately at 0x1d37ab0. Mask 0x38 tests the zero-based
                // kind. AILaneUnitCreated sends one-based values.
                let allies = self.view().alliance_mask(0, unit.owner.into());
                let safe_point = goal.target.and_then(|_| {
                    let center = [0, 1].map(|i| (unit.position[i] + goal.position[i]) / 2);
                    self.ai_lane_cores.values().copied()
                        .chain(self.lanes.values().flat_map(|lane| lane.units.iter()
                            .filter_map(|&(tag, kind)| (4..=6).contains(&kind).then_some(tag))))
                        .filter_map(|tag| self.units.get(tag))
                        .filter(|building| building.is_alive() && allies & (1 << building.owner) != 0)
                        .map(|building| building.position)
                        .min_by_key(|p| (i64::from(p[0] - center[0]).pow(2) >> 12)
                            + (i64::from(p[1] - center[1]).pow(2) >> 12))
                });
                let state = self.ai_state.entry(tag).or_default();
                state.assigned_safe_point = safe_point;
                state.goal = Some(goal);
            }
        }
        if self.ai_unit_phase {
            self.ai_team_cursor += 1;
        }
        self.ai_unit_phase = !self.ai_unit_phase;
        Ok(())
    }

    /// `0x9976a0`: a unit placed into the pathing leaves it. Only the navigation part is ported: `0xb66170` removes
    /// the footprint from mesh B (kind 2 stays). The pathing cell map `0xa480e0`, the overlapping units' footprints
    /// applied again (`0x9941c0`), `0xaa3280` and `0xaa1b80` have no state in this world: their readers (live
    /// placement searches, the shrub map) fail closed.
    fn leave_pathing(&mut self, tag: u32) -> Result<(), String> {
        let Some(footprint) = self.placed_footprints.remove(&tag) else { return Ok(()) };
        if let Some(unit) = self.units.get_mut(tag) {
            unit.leave_placement();
        }
        if footprint.shape.kind == 2 {
            return Ok(());
        }
        let Some(motion) = self.motion.as_mut() else {
            return Err(format!("0x9976a0: unit {tag:#x} leaves the pathing before the navigation manager exists"));
        };
        motion.remove_footprint(&footprint);
        Ok(())
    }

    /// `0xb66660`: the footprints of the units still placed, in unit-list order, coded by the current owner
    /// (`+0x44`: `player + 4`, `player + 0x14` for kind 1). The other codes (`0x990630` true: 0x24) need unit states
    /// this world does not keep; the map placements start without them ([`StartupWorld::navmesh_unit_footprints`]).
    fn live_footprints(
        units: &UnitPool,
        placed: &BTreeMap<u32, hots_replay_core::navmesh_build::UnitFootprint>,
    ) -> Vec<hots_replay_core::navmesh_build::UnitFootprint> {
        units
            .tags_in_list_order()
            .filter_map(|tag| {
                let footprint = placed.get(&tag)?;
                if footprint.shape.kind == 2 {
                    return None;
                }
                let owner = units.get(tag)?.owner;
                let code = owner.wrapping_add(if footprint.shape.kind == 1 { 0x14 } else { 4 });
                Some(hots_replay_core::navmesh_build::UnitFootprint { code, ..footprint.clone() })
            })
            .collect()
    }

    /// The world's inputs of a unit's ground layer and slide mask ([`super::unit_motion::Hypothesis`]).
    fn layer_inputs(&self, unit: &Unit) -> Result<super::unit_motion::Hypothesis, String> {
        let owner = u32::from(unit.owner);
        let view = self.view();
        // 0x9a6bc0 sets bit `source` of B[kind][target] with bit `target` of A[kind][source].
        let alliance = (0..16u32)
            .filter(|&player| view.alliance_mask(7, player) & (1 << owner) != 0)
            .fold(0, |mask, player| mask | 1 << player);
        let player_blocks = match self.startup.player_type.get(usize::from(unit.owner)) {
            Some(2) => Some(true),
            Some(1) if self.startup.unit_flag(&unit.unit_type, "AIForceTactical")? => {
                // Record bit 0 is set while the player plays (`0x20c4730`: status `((~[record]) & 1) + 1`); bit 9 is
                // `PlayerSetUnderAIControl` (`0x20c3e00`).
                Some(self.player_status(unit.owner) != 1 || self.players_under_ai & (1 << unit.owner) != 0)
            }
            _ => Some(false),
        };
        Ok(super::unit_motion::Hypothesis {
            alliance,
            player_blocks,
            hostile_bit: view.unit_filter_bit(unit, "Heroic")?,
            flags_14f: super::unit_motion::Hypothesis::gate_flags(unit),
        })
    }

    /// The ability and augment slots of the units created after the unit pass (trigger phase 1): the engine allocates
    /// them in the unit's creation (`0xa40340`), before the loop's sync record.
    pub fn register_created_units(&mut self) {
        self.persistents.augments.update(self.startup, &self.units);
        self.ability_costs.register_new(self.startup, &mut self.units);
    }

    /// The walk of `0x999550` over the movers, in unit list order: for each unit its missile controller (`+0x1c8`,
    /// `effect_missile::step`) and then its mover, an object (`+0x1d0`) or its own ground movement. A unit made
    /// meanwhile stands at the end of the list and is walked too.
    fn walk_movers(&mut self, motion: &mut super::unit_motion::Motion, objects: &Objects, game_loop: u32)
        -> Result<super::unit_motion::Walk, String> {
        use super::effect_missile::{self, Step};
        let mut walk = motion.begin_walk(self.startup, &self.units)?;
        let mut done = BTreeSet::new();
        loop {
            let tags: Vec<u32> = self.units.tags_in_list_order().filter(|tag| !done.contains(tag)).collect();
            if tags.is_empty() {
                return Ok(walk);
            }
            // Units with a missile mover (+0x1d0) are advanced by their flight, not the ground planner.
            motion.adopt_idle_units(self.startup, &self.units, |tag| {
                self.placed_footprints.contains_key(&tag) || self.persistents.flights.iter().any(|f| f.ammo == tag)
            })?;
            for tag in tags {
                done.insert(tag);
                if self.units.get(tag).is_none() {
                    continue;
                }
                self.units.walked = tag;
                if self.units.get(tag).is_some_and(|unit| unit.flying) && !motion.flies(tag) {
                    motion.attach_flight(tag, &mut self.units)?;
                }
                if !self.persistents.flights.is_empty() {
                    let mut step = effect_missile::step(&mut self.live_effects(objects), tag)?;
                    if let Step::Landed(flight) = step {
                        motion.detach_flight(self.startup, tag, &mut self.units)?;
                        effect_missile::finish_landed(&mut self.live_effects(objects), flight)?;
                        // The FinishEffect may launch the unit again.
                        step = Step::Still;
                        if self.units.get(tag).is_some_and(|unit| unit.flying) {
                            motion.attach_flight(tag, &mut self.units)?;
                            step = effect_missile::step(&mut self.live_effects(objects), tag)?;
                        }
                    }
                    if matches!(step, Step::Moved) {
                        self.add_region_candidate(tag);
                    }
                }
                let flight = self.units.get(tag).filter(|unit| unit.flying)
                    .and_then(|_| effect_missile::arrived(&self.persistents.flights, tag));
                let fact = match self.units.get(tag) {
                    Some(unit) if motion.has_mover(tag) => Some(self.layer_inputs(unit)?),
                    _ => None,
                };
                let view = SearchView {
                    startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances,
                    upgrades: &self.upgrades, vision: Some(&self.vision), pathing: self.pathing.as_ref(), spawn: None, talents: Some(&self.learned_talents),
                };
                motion.walk_unit(&mut walk, view, &self.units, tag, fact, flight, game_loop)?;
            }
        }
    }

    /// The mover walk of the unit pass `0x999550` and the crowd pass `0xb855b0` (`unit_motion`).
    pub fn advance_motion(&mut self, objects: &Objects, game_loop: u32) -> Result<(), String> {
        // The first crowd pass initializes the navigation manager even before
        // a move order. An unsupported map leaves +0x28 absent and still
        // reports its construction error on the first actual path query.
        if game_loop == 2 && self.motion.is_none() {
            self.motion = super::unit_motion::Motion::new(self.startup).ok();
            self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
        }
        let Some(mut motion) = self.motion.take() else {
            if !self.persistents.flights.is_empty() {
                return Err("0x999550: a flight in a world without the navigation manager".into());
            }
            self.persistents.augments.update(self.startup, &self.units);
            self.ability_costs.update(self.startup, &mut self.units, game_loop);
            return Ok(());
        };
        self.units.mover_walk = true;
        let walk = self.walk_movers(&mut motion, objects, game_loop);
        self.units.mover_walk = false;
        self.units.walked = 0;
        self.motion = Some(motion);
        let walk = walk?;
        self.settle_hits()?;
        self.persistents.augments.update(self.startup, &self.units);
        self.ability_costs.update(self.startup, &mut self.units, game_loop);
        let view = SearchView {
            startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances,
            upgrades: &self.upgrades, vision: Some(&self.vision), pathing: self.pathing.as_ref(), spawn: None, talents: Some(&self.learned_talents),
        };
        let footprints = Self::live_footprints(&self.units, &self.placed_footprints);
        let motion = self.motion.as_mut().expect("put back above");
        motion.crowd(&walk, view, &mut self.units, &footprints, game_loop)?;
        if let Some(tag) = std::env::var("TANK_DBG_MOVER").ok().and_then(|s| u32::from_str_radix(&s, 16).ok()) {
            motion.debug_raw(tag, game_loop);
        }
        let before = self.order_serial.value();
        motion.repeat_active_moves(self.startup, &mut self.units, &self.user_selection, &mut self.order_serial)?;
        if let Some(clients) = &mut self.client_crc { clients.orders(before, self.order_serial.value()); }
        route_script_events(&mut self.units.behavior_events, &mut self.trigger_events, &mut motion.trigger_events);
        for (tag, retyped) in std::mem::take(&mut motion.moved_units) {
            // 0x9b9cb0 -> 0xb4b980: the tag leaves the region lists and the candidates first.
            if retyped {
                self.detach_from_regions(tag);
            }
            self.add_region_candidate(tag);
        }
        Ok(())
    }

    /// Whether the abil catalog has the entry `link` (`0x5f11d0` is false for it).
    pub fn has_abil(&self, link: &str) -> bool {
        self.startup.script_catalog.contains("abil", link) == Some(true)
    }

    /// The trigger events raised since the last call, with what raised them.
    pub fn take_trigger_events(&mut self) -> Vec<(hots_replay_core::galaxy_runtime::ScriptEvent, String)> {
        std::mem::take(&mut self.trigger_events)
    }

    pub fn advance_grid_pass(&mut self) -> u32 {
        let word = self.units.update_grid();
        self.relink_units();
        word
    }

    /// `0x9858fa`: the creep map's tick, after the unit walk `0x999550` and before phase 1 (`creep_world`).
    pub fn advance_creep(&mut self, objects: &Objects, game_loop: u32) -> Result<(), String> {
        if self.units.creep.is_err() {
            return Ok(());
        }
        let start_loop = self.persistent_start_loop();
        let mut effects = replay_effects::Effects {
            catalog: &self.startup.script_catalog,
            table: self.random,
            streams: &mut self.streams,
            units: &mut self.units,
            objects,
            view: SearchView { startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances, upgrades: &self.upgrades, spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents) },
            guard: Default::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut self.persistents,
            persistents_start_loop: start_loop,
        };
        effects.tick_creep_map(game_loop, hots_replay_core::tick::TICK << 4)
    }

    /// `0x98591c` -> `0xa204d0`: the effect contexts at the end of the loop.
    pub fn advance_contexts(&mut self) -> Result<(), String> {
        let mut seen = std::collections::HashMap::new();
        let (startup, units) = (self.startup, &self.units);
        self.persistents.contexts.end_loop(&mut |tag| {
            if let Some(location) = seen.get(&tag) {
                return Ok(*location);
            }
            let location = super::effect_persistent::unit_location(startup, units, tag)?;
            seen.insert(tag, location);
            Ok(location)
        })
    }

    /// `0x99a190`: rebuild per-slot 256x256 vision grid (`+0x200d0` of `[0x35c7980]`).
    pub fn advance_vision(&mut self) -> Result<(), String> {
        self.vision.update(
            self.startup,
            &self.units,
            &self.alliances,
            self.units.revealers.areas(),
            self.placed_footprints.keys().copied(),
        )
    }

    pub fn grid_crc(&self) -> u32 {
        self.units.grid_crc()
    }

    /// 0x1cef970: the think tree instances in the manager's order ([`UnitPool::ai_trees`]). A controller (period 0)
    /// hashes its running path's locals; a unit tree's evaluation by the scheduler `0x1cf11e0` (`0x1cf1690`) is not
    /// ported, so it hashes no locals, and an instance whose unit is gone (the scheduler drops it) fails closed.
    fn emit_ai_banks(&self, game_loop: u32, mut emit: impl FnMut(hots_replay_core::sync_checksum::subsystems::Input<'_>)) -> Option<()> {
        use hots_replay_core::sync_checksum::subsystems::{AiEntry, Field, Input};
        let catalog = &self.startup.script_catalog;
        let mut registrations = Vec::new();
        for slot in &self.units.ai_trees {
            self.units.get(slot.tag)?;
            let bank = if slot.period == 0 {
                match self.ai_state.get(&slot.tag) {
                    Some(state) if state.passes > 0 => state.bank(self.ai_programs.get(&slot.path)?, catalog)?,
                    _ => (0, Vec::new()),
                }
            } else {
                // Entry +0x18 and the buffer +8 below it (0x1cf1690 keeps the running size only after a run).
                match self.unit_ai.get(&slot.tag) {
                    Some(instance) if instance.running > 0 => {
                        let tree = self.ai_programs.get(&slot.path)?;
                        let layout = self.ai_layouts.get(&slot.path)?;
                        (instance.running, super::ai_unit::bank(tree, layout, instance)?)
                    }
                    _ => (0, Vec::new()),
                }
            };
            registrations.push((slot.path.replace('/', "\\"), slot.tag, slot.period, bank));
        }
        // Diagnostic (`TANK_DBG_AIBANK`): the entries as the xray lists them.
        if std::env::var_os("TANK_DBG_AIBANK").is_some() {
            for (path, tag, period, (size, locals)) in &registrations {
                let hex: String = locals.iter().map(|b| format!("{b:02x}")).collect();
                eprintln!("AIBANK {game_loop} {path} {tag:#x} {period} {size} {hex}");
            }
        }
        let periods = std::array::from_fn(|i| game_loop.checked_rem(i as u32).unwrap_or(0));
        let entries = registrations.iter().map(|(path, tag, period, (size, locals))| AiEntry {
            data: path.as_bytes(), metadata: [*tag, *period, *size], children: Field::Bytes(locals),
        }).collect::<Vec<_>>();
        emit(Input::AiBanks(Some((&periods, &entries))));
        Some(())
    }

    pub(super) fn event_data(&self, id: u64) -> Option<&super::data_table::DataTable> {
        self.data.get(&(DATA_EVENT | id))
    }

    pub(super) fn startup(&self) -> &StartupWorld {
        self.startup
    }

    /// Runtime-dependent children of 0x9708a0, from 0xa8d320 and 0xabf000.
    /// Read-only views for the CRC input adapters (`crcw_*_live.rs`).
    pub(super) fn crc_units(&self) -> &UnitPool {
        &self.units
    }

    pub(super) fn crc_lanes(&self) -> &BTreeMap<u32, Lane> {
        &self.lanes
    }

    pub(super) fn crc_lane_calc(&self) -> LaneClosestData {
        self.lane_calc
    }

    pub(super) fn crc_ai_interests(&self) -> &[AiInterest] {
        &self.ai_interests
    }

    pub fn crc_ai_interest_count(&self) -> usize {
        self.ai_interests.len()
    }

    pub(super) fn crc_ai_team_representatives(&self) -> &[(u32, u32)] {
        &self.ai_team_representatives
    }

    pub(super) fn crc_empty_group_handle(&self) -> Option<u32> {
        self.map_unit_group_handle
    }

    pub fn crc_bank_keys(&self) -> Vec<(u32, u32, String)> {
        self.banks.iter().map(|(&(player, ref name), &handle)| (handle, player, name.clone())).collect()
    }

    pub fn crc_point_id(&self, handle: u32) -> Option<u32> {
        self.map_points.iter().find_map(|(&id, &h)| (h == handle).then_some(id))
    }

    pub fn crc_region_id(&self, handle: u32) -> Option<u32> {
        self.map_regions.iter().find_map(|(&id, &h)| (h == handle).then_some(id))
    }

    pub fn crc_catalog_link(&self, family: &str, id: &str) -> Option<u16> {
        let links = self.startup.script_catalog.link_order.as_ref()?;
        u16::try_from(links.probe_index(family, id)?).ok()
    }

    pub fn crc_ai_ids(&self) -> &[u32] { &[] }

    /// Diagnostics for the live overrides (not part of the checksum).
    pub fn crcw_live_debug(&self, game_loop: u32) -> Value {
        let calc = self.lane_calc;
        let lanes: Vec<_> = self.lanes.iter().map(|(lane, data)| json!({
            "lane": lane, "waypoints": data.waypoints.len(), "waypoint0": data.waypoints.first(),
            "heroMin": data.hero_min_chaos, "heroMax": data.hero_max_order,
            "units": data.units.len(), "unitsHead": data.units.iter().take(4).collect::<Vec<_>>(),
        })).collect();
        let (head, count) = self.units.crc_list();
        let units: Vec<_> = (0..self.units.crc_slot_count().min(6)).filter_map(|i| {
            self.units.crc_slot(i).map(|(tag, links, unit)| json!({
                "index": i, "tag": tag, "links": links,
                "unit": unit.map(|u| json!({
                    "type": u.unit_type, "owner": u.owner, "position": u.position,
                    "facing": u.facing, "radius": u.radius(),
                }))
            }))
        }).collect();
        if let Ok(path) = std::env::var("TANK_DBG_UNITS") {
            let mut out = String::new();
            let (head, live_count) = self.units.crc_list();
            out.push_str(&format!(
                "limit {} count {} head {} tail {}\n",
                self.units.crc_slot_count(), self.units.crc_allocations(), head, live_count
            ));
            for index in 0..self.units.crc_slot_count() {
                if let Some((tag, links, unit)) = self.units.crc_slot(index) {
                    out.push_str(&format!(
                        "{index} {tag:08x} {} {} {}\n",
                        links[0], links[1], unit.is_some() as u8
                    ));
                }
            }
            let _ = std::fs::write(path, out);
        }
        json!({
            "gameLoop": game_loop, "laneCalc": {
                "lane": calc.lane, "query": calc.query, "closestIndex": calc.closest_index,
                "secondaryIndex": calc.secondary_index, "closestPoint": calc.closest_point,
                "closestDist": calc.closest_dist,
            },
            "lanes": lanes, "aiInterests": self.ai_interests.len(),
            "aiTeamRepresentatives": self.ai_team_representatives,
            "emptyGroupHandle": self.map_unit_group_handle,
            "unitPool": { "head": head, "count": count, "slots": self.units.crc_slot_count(), "first": units },
            "bankKeys": self.crc_bank_keys().iter().map(|(handle, player, name)| json!({
                "handle": handle, "player": player, "name": name,
                "hash": crate::stormreplay::world_start::data_table::key_hash(name.as_bytes()),
            })).collect::<Vec<_>>(),
            "regions": self.startup.region_order.iter().map(|&id| {
                let shapes = self.startup.crc_region(id).map_or_else(Vec::new, |r| r.crc_shapes());
                json!({ "id": id, "name": self.startup.crc_region_name(id), "shapes": shapes })
            }).collect::<Vec<_>>(),
        })
    }

    pub fn record_galaxy_crc(runtime: &hots_replay_core::galaxy_runtime::Runtime<'_, Self>, tick: &mut Value) {
        super::crc_trigger_pools::record(runtime, tick);
        fn first_rva(message: &str) -> Option<String> {
            let start = message.find("0x")?;
            let rest = &message[start + 2..];
            let len = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
            (len > 0).then(|| format!("0x{}", &rest[..len]))
        }
        let results = [
            ("ac", super::crcw_ac_live::checksum(runtime)),
            ("c4", super::crcw_c4_live::checksum(runtime)),
        ];
        let mut errors = serde_json::Map::new();
        for (key, result) in results {
            match result {
                Ok(word) => {
                    tick["words"][key] = json!(word);
                    if let Some(missing) = tick["state"]["missingCrcChildren"].as_object_mut() {
                        missing.remove(key);
                    }
                }
                Err(error) => {
                    if let Some(rva) = first_rva(&error) {
                        if tick["state"]["missingCrcChildren"][key].is_string() {
                            tick["state"]["missingCrcChildren"][key] = json!(rva);
                        }
                    }
                    errors.insert(key.to_owned(), json!(error));
                }
            }
        }
        if let Some(state) = tick["state"].as_object_mut() {
            state.insert("crcwAdapterErrors".into(), Value::Object(errors));
            state.insert(
                "crcwC4".into(),
                super::crcw_c4_live::diagnostic(runtime),
            );
        }
    }

    pub fn debug_crc_world(&self, game_loop: u32) -> Value {
        let mut units = Vec::new();
        let mut buff_stacks = 0usize;
        let mut buff_names = 0usize;
        let mut behavior_estimate = 0usize;
        for (tag, unit) in self.units.iter() {
            let stacks: usize = unit.buffs.values().map(Vec::len).sum();
            buff_stacks += stacks;
            buff_names += unit.buffs.len();
            behavior_estimate += stacks + usize::from(unit.tech_behaviors);
            units.push(json!({
                "tag": tag, "type": unit.unit_type, "owner": unit.owner,
                "buffs": unit.buffs.iter().map(|(k, v)| json!([k, v.len(), v.first().map(|s| s.update_from)])).collect::<Vec<_>>(),
                "buffs_stacks": stacks, "tech_behaviors": unit.tech_behaviors,
                "token_counters": unit.token_counters, "unit_trackers": unit.unit_trackers,
                "experience": unit.experience,
            }));
        }
        let link_counts = self.startup.script_catalog.link_order.as_ref().map(|order| {
            let mut out = serde_json::Map::new();
            for i in 0..92u32 {
                let name = super::catalog_link_order::CatalogLinkOrder::catalog_name(i).unwrap_or("?");
                if let Ok(links) = order.links(i) {
                    out.insert(format!("{i}:{name}"), json!(links.len()));
                }
            }
            Value::Object(out)
        });
        json!({
            "loop": game_loop,
            "player_type": self.startup.player_type,
            "lobby_player_slots": self.startup.lobby_player_slots,
            "lobby_teams": self.startup.lobby_teams,
            "player_start_ids": self.startup.player_start_ids,
            "loop_zero_leaves": self.startup.loop_zero_leaves,
            "loop_zero_left": self.loop_zero_left,
            "players": self.startup.players.iter().map(|p| json!([p.id, p.control])).collect::<Vec<_>>(),
            "player_handles": self.startup.player_handles,
            "client_disconnects": self.startup.client_disconnects,
            "player_loadouts": self.player_loadouts,
            "player_hero_units": self.player_hero_units,
            "player_colors": self.player_colors,
            "player_allow_ai": self.player_allow_ai,
            "players_under_ai": self.players_under_ai,
            "ai_difficulty": self.ai_difficulty,
            "learned_talents": self.learned_talents,
            "talent_tree_levels": self.talent_tree_levels,
            "game_time": self.game_time,
            "persistents_start_loop": self.persistent_start_loop(),
            "unit_count": units.len(),
            "buff_names": buff_names, "buff_stacks": buff_stacks,
            "behavior_estimate": behavior_estimate,
            "link_counts": link_counts,
            "units": units,
        })
    }

    /// Replay the unit count events queued by `UnitPool` into the builtin score
    /// array (`0x9e73a0` on add, `0x9e9140` on remove).
    fn apply_score_events(&self) -> Result<(), String> {
        let mut scores = self.player_scores.borrow_mut();
        while scores.applied < self.units.score_events.len() {
            let event = self.units.score_events[scores.applied].clone();
            scores.applied += 1;
            let (owner, unit_type, added) = match event {
                super::unit_pool::ScoreUnitEvent::Added { owner, unit_type } => (owner, unit_type, true),
                super::unit_pool::ScoreUnitEvent::Removed { owner, unit_type } => (owner, unit_type, false),
            };
            if usize::from(owner) >= 16 {
                continue;
            }
            if self.startup.unit_flag(&unit_type, "NoScore")? {
                continue;
            }
            let structure = self.startup.unit_attribute(&unit_type, "Structure")?;
            let (total, peak, active) = if structure { (20, 23, 26) } else { (13, 16, 19) };
            let scores = &mut scores.values[usize::from(owner)];
            if added {
                scores[active] = scores[active].wrapping_add(1);
                scores[total] = scores[total].wrapping_add(1);
                if scores[active] > scores[peak] {
                    scores[peak] = scores[active];
                }
            } else {
                scores[active] = scores[active].wrapping_sub(1);
            }
        }
        Ok(())
    }

    /// `0x9db5f0` (from creation `0x9badb0` and the owner change `0x9bbf40`) appends a unit whose type has
    /// PlayerRevivable, a DeathTime and a ReviveDelay to its owner's `+0x110`; `0x9dfbd0` removes it at the owner
    /// change and at destruction.
    fn update_revivable(&self) -> Result<(), String> {
        let mut scores = self.player_scores.borrow_mut();
        for (player, list) in scores.revivable.iter_mut().enumerate() {
            list.retain(|&tag| self.units.get(tag).is_some_and(|unit| usize::from(unit.owner) == player));
        }
        let mut added = Vec::new();
        for (tag, unit) in self.units.iter() {
            let player = usize::from(unit.owner);
            if player >= 16
                || scores.revivable[player].contains(&tag)
                || !self.startup.unit_flag(&unit.unit_type, "PlayerRevivable")?
            {
                continue;
            }
            let time = |field: &str| {
                let text = self.startup.script_catalog.get("Unit", &unit.unit_type, field).unwrap_or("0");
                hots_replay_core::catalog_value::game_time(text)
                    .ok_or_else(|| format!("CPlayer CRC: 0x9badb0 {field} {text:?} of {}", unit.unit_type))
            };
            if time("DeathTime")? != 0 && time("ReviveDelay")? < i32::MAX {
                added.push((unit.created_order, player, tag));
            }
        }
        added.sort_unstable();
        for (_, player, tag) in added {
            scores.revivable[player].push(tag);
        }
        Ok(())
    }

    /// The camera follow of `0x9e2290` (player `+0` bit 10): `0x2032f90` puts the camera on the follow group's
    /// centre, each unit weighted by `max(SeparationRadius, 0x800)` (0 while `+0x39 & 6`), summed as
    /// `(x * w) >> 12` and divided back (`0x2033431..`). The velocity lookahead `0x9e2290` passes is 0. Hidden
    /// units (`+0x4c`, `+0x3c`, `+0x41`) are left out. The camera keeps that value until the client moves it.
    fn follow_cameras(&self, camera: &mut [[u32; 5]; 16], follow: &[bool; 16]) -> Result<(), String> {
        let mut scores = self.player_scores.borrow_mut();
        for player in 0..16 {
            let client = [camera[player][0], camera[player][1]];
            let (mut value, panned) = match scores.camera[player] {
                Some((seen, value, panned)) => (if seen == client { value } else { client }, panned),
                None => (client, 0),
            };
            // CameraPan (0x207bd60 -> 0x9e0cc0) of this loop's triggers, before the player update.
            let (pans, point) = self.presentation.camera_pans[player];
            if pans != panned {
                value = point.map(|at| at as u32);
            }
            if follow[player] {
                let mut members = self.presentation.camera_follow[player].iter().filter_map(|&tag| {
                    self.units.get(tag).filter(|unit| unit.grid_flags() & 8 == 0)
                });
                if let Some(unit) = members.next() {
                    if members.next().is_some() {
                        return Err("CPlayer CRC: 0x2032f90 clusters a follow group of several units by their height".into());
                    }
                    // 0x99def0 lets a player's own units through; other owners need its visibility rules.
                    if usize::from(unit.owner) != player {
                        return Err("CPlayer CRC: 0x99def0 of another player's followed unit".into());
                    }
                    let weight = if unit.is_alive() {
                        let text = self.startup.script_catalog.get("Unit", &unit.unit_type, "SeparationRadius").unwrap_or("0");
                        hots_replay_core::catalog_value::fixed(text)
                            .ok_or_else(|| format!("CPlayer CRC: SeparationRadius {text:?} of {}", unit.unit_type))?
                    } else {
                        0
                    };
                    let weight = i64::from(weight.max(0x800));
                    let tag = self.presentation.camera_follow[player].iter()
                        .find(|&&tag| self.units.get(tag).is_some_and(|unit| unit.grid_flags() & 8 == 0));
                    let at = tag.and_then(|tag| scores.stood.get(tag)).copied().unwrap_or(unit.position);
                    value = at.map(|at| {
                        let sum = i64::from(((i64::from(at) * weight) >> 12) as i32);
                        ((sum << 12) / weight) as u32
                    });
                }
            }
            scores.camera[player] = Some((client, value, pans));
            camera[player][..2].copy_from_slice(&value);
        }
        scores.stood = self.presentation.camera_follow.iter().flatten().chain(&self.player_hero_units)
            .filter_map(|&tag| Some((tag, self.units.get(tag)?.position)))
            .collect();
        Ok(())
    }

    pub fn partial_tick_state(&self, sounds: &[u32], signature: u32, game_loop: u32, grid_before: u32, grid_word: u32) -> Value {
        if let Some(path) = std::env::var_os("TANK_DBG_CRCW_OUT") {
            let text = serde_json::to_string(&self.debug_crc_world(game_loop)).unwrap();
            let _ = std::fs::write(std::path::PathBuf::from(path).with_extension(format!("{game_loop}.json")), text);
        }
        let (live_grid_crc, mut state) = self.units.grid_diagnostics();
        let streams: BTreeMap<_, _> = self
            .streams
            .iter()
            .enumerate()
            .map(|(index, stream)| (index, [stream.acc, stream.packed]))
            .collect();
        let rng = RngSync {
            streams: self.streams,
            ..RngSync::seeded(self.startup.replay.match_seed)
        };
        state["rng"] = json!({"streams": streams});
        if let Some(motion) = &self.motion { state["velocities"] = json!(motion.velocities()); }
        if !self.ai_state.is_empty() { state["ai"] = json!(self.ai_state); }
        // Subsystem words of a full record in replay playback (mode 4): 0x987bd0 hands 0x9708a0 the pair
        // {crc = -1, flag = (mode != 4)}, each word is ~crc after its hasher. 0xb5f730 (+0x24) and 0x82c800 (+0x9c)
        // are empty; 0xa9cc10 (+0x30), 0xaa2910 (+0x34), 0x9a4200 (+0x38), 0x9aa720 (+0x3c), 0xb4c9d0 (+0x40)
        // and 0xa40c50 (+0x44) hash only when the flag is set. So all eight are 0 in a replay.
        let mut words = serde_json::Map::new();
        if std::env::var_os("TANK_DBG_TECH").is_some() {
            eprintln!("TECHLOOP {game_loop} {}", self.units.tech_epoch);
        }
        use hots_replay_core::sync_checksum::subsystems::Input;
        let view = self.view();
        let alliances = std::array::from_fn(|kind| {
            std::array::from_fn(|player| view.alliance_mask(kind as u32, player as u32))
        });
        // 0xa18040 walks four ordered lists per player. In the supported
        // startup path PlayerSetHeroUnit supplies the sole hero in list 1.
        let player_lists = std::array::from_fn(|i| {
            let hero = &self.player_hero_units[i];
            let mut lists = [&[][..]; 4];
            if *hero != 0 {
                lists[1] = std::slice::from_ref(hero);
            }
            lists
        });
        let mut emit = |input: Input<'_>| {
            if let Ok((offset, crc)) = input.checksum() {
                words.insert(format!("{offset:x}"), json!(crc));
            }
        };
        for input in [
            Input::Random(&rng), self.units.grid_input(), Input::Alliances(&alliances), Input::PlayerLists(&player_lists),
            Input::Order(&self.order_serial), Input::Empty24, Input::Empty9c,
            Input::Replay30, Input::Replay34, Input::Replay38, Input::Replay3c,
            Input::Replay40, Input::Replay44, Input::WorldCounter(self.units.tech_epoch),
        ] {
            emit(input);
        }
        if let Some(motion) = &self.motion {
            emit(motion.navigation_input());
        }
        self.emit_ai_banks(game_loop, &mut emit);
        if let Some(clients) = &self.client_crc { clients.emit(&self.client, &mut emit); }
        if let (Some(game), Some(clients), Some(speed)) = (&self.game_object, &self.client_crc, self.game_speed) {
            state["game"] = json!(game.emit(self.startup, &super::crc_game::Live {
                game_loop,
                grid_word,
                pause: self.clock_pause,
                speed_locked: self.game_speed_locked,
                speed,
                command: clients.command(),
                game_time: self.game_time,
                mission_time: self.mission_time,
                orders: self.units.order_counter,
                effects: self.units.effect_counter,
            }, &mut emit));
        }
        self.banks_crc.emit(&mut emit);
        crc_catalog::emit(&mut emit);
        emit(Input::ArrayB0(sounds));
        emit(Input::GalaxyCode(signature));
        emit(Input::Manager228(self.upgrade_generation));
        super::xray_words::emit_talents(
            &self.selected_talents,
            &self.talent_tree_levels,
            self.talent_tiers_enabled,
            &mut emit,
        );
        if let Some(registry) = &self.event_registry {
            emit(Input::Manager98(registry));
        }
        self.persistents.augments.emit(&mut emit);
        self.ability_costs.emit(&mut emit);
        self.ability_costs.emit_abilities(
            &self.units, &self.ability_disables, self.motion.as_ref(), &mut emit,
        );
        if let Some(path) = std::env::var_os("TANK_DBG_BP68_OUT") {
            let dump = self.units.behavior_crc.debug_dump(
                &self.startup.script_catalog, &self.units, &self.ability_costs, self.startup, game_loop,
            );
            let _ = std::fs::write(
                std::path::PathBuf::from(path).with_extension(format!("{game_loop}.json")),
                serde_json::to_string(&dump).unwrap(),
            );
        }
        let behavior_missing = self.units.behavior_crc.emit(
            &self.startup.script_catalog, &self.units, &self.ability_costs, self.startup, &mut emit,
        );
        self.units.revealers.emit(&mut emit);
        if game_loop >= 2 {
            self.presentation.dialogs.emit(&mut emit);
        }
        self.presentation.emit_paths(self.startup, &self.units, &mut emit);
        self.presentation.emit_ui(&self.startup.script_catalog, &mut emit);
        self.presentation.emit_pings(&self.startup.script_catalog, &mut emit);
        if self.player_selection.iter().all(BTreeSet::is_empty)
            && self.user_selection.iter().zip(&self.selection_banks.users).all(|(set, group)| {
                set.len() == group.tags.len() && group.tags.iter().all(|tag| set.contains(tag))
            }) {
            emit(Input::Selection(&self.selection_banks));
        }
        if !self.startup.startup_bank_messages {
            super::xray_words::emit_banks(&self.bank_loads, &self.banks, &self.bank_values, &mut emit);
        }
        if let Some(registry) = &self.map_registry {
            emit(Input::Manager94(0, hots_replay_core::sync_checksum::subsystems::Field::Words(registry)));
        }
        let regions: Vec<_> = self.watched_regions.iter().map(|region| {
            hots_replay_core::sync_checksum::subsystems::RegionRecord {
                header: [region.handle, region.registrations, u32::from(region.unscanned), 0, 0, 0, 0, 0],
                inside: &region.inside,
            }
        }).collect();
        emit(Input::Regions(&regions, &[], &self.region_candidates));
        super::xray_words::emit_startup_managers(&self.persistents.pool7c, &mut emit);
        self.transmissions.emit(&mut emit);
        match &self.motion {
            Some(motion) => motion.placeholders.emit(&mut emit),
            None => super::placeholder_pool::PlaceholderPool::default().emit(&mut emit),
        }
        self.units.markers.emit(&mut emit);
        self.units.history.emit(&mut emit);
        super::xray_words::emit_starts(self.startup, &mut emit);
        if !self.units.tracker_slot_retired {
            super::xray_words::emit_trackers(&self.units.shared_trackers, &mut emit);
        }
        if self.persistents.len() > 0 {
            if let Some(bytes) = self.persistents.sync_bytes(&self.startup.script_catalog) {
                emit(Input::Persistents(self.persistents.len() as u32, &[
                    hots_replay_core::sync_checksum::subsystems::Field::Bytes(&bytes),
                ]));
            }
        }
        super::xray_words::emit_proven_words(self.persistents.len(), emit);
        self.emit_manager_a8(&mut words);
        let effect_result = super::effect_nodes::checksum(&self.persistents.contexts, self.startup, &self.units);
        if let Ok(word) = effect_result {
            words.insert("70".to_owned(), json!(word));
        }
        let mut crcw_54_error = match self.apply_score_events() {
            Ok(()) => None,
            Err(error) => Some(error),
        };
        if crcw_54_error.is_none() {
        if let Some(static_data) = &self.crcw_54_static {
            let status: [u32; 16] = std::array::from_fn(|player| self.player_status(player as u8));
            let mut camera = self.player_camera_commit;
            let mut follow = self.player_follow_commit;
            if let Some(clients) = &self.client_crc {
                for user in 0..16u8 {
                    let player = self.client.user_player(user);
                    if player >= 16 {
                        continue;
                    }
                    if let Some(values) = clients.user_camera(usize::from(user)) {
                        camera[usize::from(player)] = [
                            values[0] as u32,
                            values[1] as u32,
                            values[2] as u32,
                            values[3] as u32,
                            values[4] as u32,
                        ];
                    }
                    if let Some(value) = clients.user_follow(usize::from(user)) {
                        follow[usize::from(player)] = value;
                    }
                }
            }
            let cameras = self.follow_cameras(&mut camera, &follow);
            let revivable = self.update_revivable();
            let scores = self.player_scores.borrow();
            let banks: Result<Vec<_>, String> = (0..16).map(|player| self.banks_crc.live_scores(player)).collect();
            let talents: Result<Vec<Vec<u16>>, String> = self.learned_talents.iter().map(|learned| learned.iter().map(|name| {
                self.startup.script_catalog.link("Talent", name)
                    .ok_or_else(|| format!("CPlayer CRC: 0x9db640 talent link {name:?} is not in the catalog order"))
            }).collect()).collect();
            let lists = self.ability_costs.player_rows()
                .ok_or_else(|| "CPlayer CRC: 0xaada50 after an ability slot that was not followed".to_owned())
                .and_then(|rows| (0..16).map(|player| super::crcw_54::player_lists(rows, player)).collect::<Result<Vec<_>, _>>());
            let custom_ids = self.banks_crc.custom_scores().map(|ids| ids.collect::<Vec<_>>());
            match cameras.and(revivable).and(banks).and_then(|banks| Ok((banks, talents?, lists?, custom_ids?))).and_then(|(banks, talents, mut lists, custom_ids)| {
                let live: [super::crcw_54::Live<'_>; 16] = std::array::from_fn(|player| {
                    let mut values = scores.values[player];
                    // +0x230 also takes the damage (27, 28, 30, 31) and the vitals spent (36..38) as they happen.
                    for (slot, value) in [0x1b, 0x1c, 0x1e, 0x1f].into_iter().zip(self.units.damage_scores[player]) {
                        values[slot] = value as u64;
                    }
                    for (slot, value) in (0x24..).zip(self.units.vital_spent[player]) {
                        values[slot] = value as u64;
                    }
                    for (index, value) in banks[player].builtin {
                        values[index] = value as u64;
                    }
                    super::crcw_54::Live {
                        // 0x9dff40: the values scripts and effects set, as the score banks read them.
                        custom: custom_ids.iter().map(|id| {
                            id.and_then(|id| self.custom_scores.get(&(player as u32, id.to_owned())))
                                .map_or(0, |history| i64::from(history.at(self.game_time) as i32) as u64)
                        }).collect(),
                        scores: values,
                        // +0x34 and +0x38: the loops of the last damage dealt and taken (0x9e1040, 0x9e1060).
                        at_24: {
                            let [control, selection, action] = banks[player].action_loops;
                            let [dealt, taken] = self.units.damage_times[player];
                            [control, selection, action, 0, dealt as u32, taken as u32]
                        },
                        hero: self.player_hero_units[player],
                        revivable: scores.revivable[player].iter().map(|&tag| [tag, 0]).collect(),
                        talents: talents[player].clone(),
                        charges: std::mem::take(&mut lists[player].0),
                        cooldowns: std::mem::take(&mut lists[player].1),
                        follow_group: &self.presentation.camera_follow[player],
                        rows: banks[player].rows,
                        uncontested_timer: banks[player].uncontested_timer,
                    }
                });
                super::crcw_54::live_checksum(
                self.startup,
                &status,
                self.player_allow_ai,
                self.players_under_ai,
                &camera,
                &follow,
                &self.presentation.player_state_bits,
                &self.death_timers,
                &live,
                static_data,
                )
            }) {
                Ok(word) => {
                    words.insert("54".to_owned(), json!(word));
                }
                Err(error) => crcw_54_error = Some(error),
            }
        } else {
            crcw_54_error = Some("0x9d9400: catalog link order is missing".to_owned());
        }
        }
        state["missingCrcChildren"] = crc_pending::missing_children(&words);
        if let Some(error) = crcw_54_error {
            state["missingCrcChildren"]["54"] = json!(error);
        }
        let mut adapter_errors = serde_json::Map::new();
        // 0x9708a0 makes this word itself, beside the table of hashers: the global [0x34ef5b0]
        if let Some(game) = self.game_sync(game_loop, grid_word) {
            words.insert("c".to_owned(), json!(!hots_replay_core::sync_checksum::crc_words(!0, &[game.global])));
        }
        let live = [
            ("8c", super::crcw_8c_live::checksum(self)),
            ("d0", super::crcw_d0_live::checksum(self, game_loop)),
        ];
        for (key, result) in live {
            match result {
                Ok(word) => {
                    words.insert(key.to_owned(), json!(word));
                    if let Some(missing) = state["missingCrcChildren"].as_object_mut() {
                        missing.remove(key);
                    }
                }
                Err(error) => {
                    if let Some(start) = error.find("0x") {
                        let rest = &error[start + 2..];
                        let len = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
                        if len > 0 {
                            state["missingCrcChildren"][key] = json!(format!("0x{}", &rest[..len]));
                        }
                    }
                    adapter_errors.insert(key.to_owned(), json!(error));
                }
            }
        }
        state["crcwAdapterErrors"] = Value::Object(adapter_errors);
        if let Some(rva) = self.banks_crc.missing_rva() {
            state["missingCrcChildren"]["fc"] = json!(format!("0x{rva:x}"));
        }
        if let Err(rva) = behavior_missing {
            state["missingCrcChildren"]["68"] = json!(format!("0x{rva:x}"));
        }
        if let Err(rva) = effect_result {
            state["missingCrcChildren"]["70"] = json!(rva);
        }
        state["orderSerial"] = json!(self.order_serial.value());
        if let Some(order) = &self.last_script_order { state["lastScriptOrder"] = json!(order); }
        json!({
            "loop": game_loop, "grid_crc": live_grid_crc, "grid_sync_word": grid_word,
            "gridBeforeSpatialPass": grid_before,
            "words": words,
            "command_crc": self.client.command_crc, "state": state, "units_complete": true,
        })
    }

    /// `0xb4bad0`: a unit joins the candidates once, while the tracker has a region (or an attachment, `+0x18`,
    /// which nothing here makes).
    // 0x9b9cb0 -> 0xb4b980 removes the tag from every watch and the
    // pending list. Forced removal can precede freeing the unit by a tick.
    fn detach_from_regions(&mut self, tag: u32) {
        for entry in &mut self.watched_regions {
            entry.inside.retain(|&inside| inside != tag);
        }
        self.region_candidates.retain(|&candidate| candidate != tag);
    }

    fn add_region_candidate(&mut self, tag: u32) {
        if !self.watched_regions.is_empty() && !self.region_candidates.contains(&tag) {
            self.region_candidates.push(tag);
        }
    }

    /// `0xb4a270` (the attachment loop `+0x18` has nothing to move): every unscanned region adds the live units
    /// its box finds, then every region tests the candidates (taken before the region loop) and raises event 0x33
    /// (`0xaddc00`) for each that entered or left; the candidates are cleared at the end (`0x6e5480`).
    fn region_pass(&mut self, objects: &Objects) -> Result<Vec<RegionChange>, String> {
        let map_size = [
            (self.startup.map.width as i32) << 12,
            (self.startup.map.height as i32) << 12,
        ];
        for index in 0..self.watched_regions.len() {
            if !self.watched_regions[index].unscanned {
                continue;
            }
            let handle = self.watched_regions[index].handle;
            let Some(region) = self.region(handle, objects) else {
                continue;
            };
            let Some([left, bottom, right, top]) = region.search_bounds()? else {
                return Err("0xb4a270: a tracked region without shapes".into());
            };
            // 0xb4a575..0xb4a5d2: clamped to the map (0x97ac40), searched only when not empty.
            let min = [left.max(0), bottom.max(0)];
            let max = [right.min(map_size[0]), top.min(map_size[1])];
            if min[0] < max[0] && min[1] < max[1] {
                // 0xb4a5ff..0xb4a618: element bit 31 no longer rejects (`+0x2c` / `+0x30` lose it), radius
                // `+0x60` = the limit, searcher `+0x64` = 16, required `+0x68` = 0, excluded `+0x70` = dead (34).
                let (search, candidates) = self.units.rect_candidates(min, max, map_size, SEARCH_LIMIT, |search| {
                    search.flag_mask &= 0x7fff_ffff;
                    search.flag_value &= 0x7fff_ffff;
                });
                const ASKED: u64 = 0x1fe_ffef_7fff_ffe0;
                let excluded = 1u64 << 34;
                let asked = ASKED & excluded;
                let mut found = Vec::new();
                for (tag, element) in candidates {
                    // 0x9aa3d0: the element again, the unit states, then the filter bits (no distance, no view).
                    if search.rejects(element, SEARCH_LIMIT) {
                        continue;
                    }
                    let unit = self.units.get(tag).expect("grid unit is live");
                    if unit.grid_flags() & 8 != 0 {
                        return Err("region box search needs the unit states +0x4c / +0x41".into());
                    }
                    if !self.view().filter_bits_pass(unit, 0, excluded & asked, asked)? {
                        continue;
                    }
                    found.push(tag);
                }
                if std::env::var_os("TANK_TRACE_REGIONS").is_some() {
                    eprintln!("region scan {handle:#x} {min:?}..{max:?} found {}", found.len());
                }
                for tag in found {
                    if !self.region_candidates.contains(&tag) {
                        self.region_candidates.push(tag);
                    }
                }
            }
            self.watched_regions[index].unscanned = false;
        }
        let candidates = self.region_candidates.clone();
        let mut changes = Vec::new();
        for index in 0..self.watched_regions.len() {
            let handle = self.watched_regions[index].handle;
            let Some(region) = self.region(handle, objects) else {
                continue;
            };
            let (mut entered, mut left) = (Vec::new(), Vec::new());
            for &tag in &candidates {
                // 0xb4a940..0xb4a9b3: a tag that no longer names a live unit is skipped.
                let Some(unit) = self.units.get(tag) else {
                    continue;
                };
                let was = self.watched_regions[index].inside.contains(&tag);
                // 0xac4730(region, unit +0x60, 1, 0) > 0.
                let now = region.contains(unit.position)?;
                if now != was {
                    if now { entered.push(tag) } else { left.push(tag) }
                    changes.push(RegionChange { unit: tag, region: handle, entered: now });
                }
            }
            let inside = &mut self.watched_regions[index].inside;
            inside.retain(|tag| !left.contains(tag));
            inside.extend(entered);
        }
        self.region_candidates.clear();
        if std::env::var_os("TANK_TRACE_REGIONS").is_some() {
            for change in &changes {
                let unit = self.units.get(change.unit).map(|u| (u.unit_type.clone(), u.owner, u.position));
                eprintln!("region change {change:x?} {unit:?} candidates {}", candidates.len());
            }
        }
        Ok(changes)
    }

    fn region(&self, handle: u32, objects: &Objects) -> Option<Region> {
        match objects.get(handle)? {
            Object::MapRegion(id) => self.startup.regions.get(id).cloned(),
            Object::MapBounds(bounds) => Some(Region::rect(*bounds)),
            Object::CircleRegion { center, radius } => Some(Region::circle(*center, *radius)),
            _ => None,
        }
    }

    // 0x20e1e60 / 0x787110 fill rectangular regions in whole fog tiles.
    // The top and right edges are exclusive, after fixed-point truncation.
    fn explore_area(
        &mut self,
        player: usize,
        region: &Region,
        explored: bool,
    ) -> Result<(), String> {
        let rects = region.fog_rectangles()?;
        let width = self.startup.map.width.min(256) as usize;
        let height = self.startup.map.height.min(256) as usize;
        let plane = &mut self.explored[player];
        plane.resize(width * height, false);
        for [left, bottom, right, top] in rects {
            let left = left.clamp(0, width as i32) as usize;
            let right = right.clamp(0, width as i32) as usize;
            let bottom = bottom.clamp(0, height as i32) as usize;
            let top = top.clamp(0, height as i32) as usize;
            if left < right {
                for row in bottom..top {
                    let start = row * width;
                    plane[start + left..start + right].fill(explored);
                }
            }
        }
        Ok(())
    }

    fn step_audio_random(&mut self, catalog: &str) -> Result<(), String> {
        self.startup
            .script_catalog
            .record_layers("sound", catalog)?;
        self.draw_audio_random();
        Ok(())
    }

    fn draw_audio_random(&mut self) -> u32 {
        self.audio_draws += 1;
        self.audio_random.next(self.random)
    }

    fn soundtrack_cue(&mut self, catalog: &str, cue: u32) -> Result<Option<u32>, String> {
        let (_, layers) = self
            .startup
            .script_catalog
            .record_layers("soundtrack", catalog)?;
        let cues = super::ScriptCatalog::array_slots(&layers, "CueArray")?;
        if cues.is_empty() {
            return Ok(None);
        }
        let cue = if cue as u16 == u16::MAX {
            let weighted = cues
                .iter()
                .map(|(&index, node)| {
                    let weight = node
                        .attribute("Weight")
                        .unwrap_or("1")
                        .parse::<u32>()
                        .map_err(|_| "invalid soundtrack cue weight")?;
                    Ok((index, weight))
                })
                .collect::<Result<Vec<_>, &str>>()?;
            let weight_sum = weighted.iter().try_fold(0u32, |sum, &(_, weight)| {
                sum.checked_add(weight)
                    .ok_or("soundtrack cue weight overflow")
            })?;
            // 0x76d220 advances the isolated audiovisual stream for a nonzero
            // weight sum, even when the catalog contains only one cue.
            if weight_sum == 0 {
                weighted.first().map(|&(index, _)| index)
            } else {
                let mut sample =
                    (u64::from(self.draw_audio_random()) * u64::from(weight_sum) >> 32) as u32;
                weighted.into_iter().find_map(|(index, weight)| {
                    if sample < weight {
                        Some(index)
                    } else {
                        sample -= weight;
                        None
                    }
                })
            }
        } else {
            let cue = u32::from(cue as u16);
            cues.contains_key(&cue).then_some(cue)
        };
        if cue.is_some() {
            // 0x76c170 draws for the soundtrack delay, including equal bounds.
            self.draw_audio_random();
        }
        Ok(cue)
    }

    /// 0x20e44e0 resolves the skin override before the hero default.
    fn voice_definition(&self, player: u32) -> Result<(&str, &str, &str), String> {
        let catalog = &self.startup.script_catalog;
        let [hero, skin, ..] = &self.player_loadouts[player as usize];
        let resolved = |id: &str| catalog.contains("vodefinition", id) == Some(true);
        if !skin.is_empty() {
            if let Ok(id) = catalog.get("skin", skin, "VODefinition") {
                if resolved(id) { return Ok((hero, skin, id)); }
            }
        }
        let (_, layers) = catalog.record_layers("hero", hero)?;
        let id = layers.iter().rev().find_map(|r| super::script_field(r, "VODefinition"))
            .ok_or_else(|| format!("0x20e44e0: no voice definition for {hero}"))?;
        Ok((hero, skin, id))
    }

    /// 0x20e37f0 and 0x20e3a10: choose the caller's question and the other
    /// player's response independently. Only a complete pair overrides hero VO.
    fn intro_voice(&self, caller: u32, respondent: u32) -> Result<[String; 2], String> {
        use super::ScriptCatalog;
        let catalog = &self.startup.script_catalog;
        let a = self.voice_definition(caller)?;
        let b = self.voice_definition(respondent)?;
        let select = |(_, _, id): (&str, &str, &str), (target, _, other): (&str, &str, &str),
                      side: &str| -> Result<Option<String>, String> {
            let (_, layers) = catalog.record_layers("vodefinition", id)?;
            let list = |path: &str| -> Result<Vec<String>, String> {
                ScriptCatalog::array_slots(&layers, path)?.values().map(|n| {
                    n.attribute("value").map(str::to_owned).ok_or_else(|| format!("missing {id}/{path} link"))
                }).collect()
            };
            let mut first = None;
            for (i, n) in ScriptCatalog::array_slots(&layers, "HeroIntroArray")? {
                if n.attribute("Target") != Some(target) { continue; }
                let excludes = list(&format!("HeroIntroArray[{i}].ExcludedVODefinitions"))?;
                let requires = list(&format!("HeroIntroArray[{i}].RequiredVODefinitions"))?;
                if excludes.iter().any(|s| s == other) || !requires.is_empty() && !requires.iter().any(|s| s == other) {
                    continue;
                }
                if !["Question", "Response"].iter().all(|&key| n.attribute(key)
                    .is_some_and(|s| catalog.contains("sound", s) == Some(true))) { continue; }
                let sound = n.attribute(side).unwrap().to_owned();
                if !requires.is_empty() { return Ok(Some(sound)); }
                first.get_or_insert(sound);
            }
            if first.is_some() { return Ok(first); }
            let (_, dst) = catalog.record_layers("vodefinition", other)?;
            let groups = ScriptCatalog::array_slots(&dst, "GroupArray")?;
            for (i, n) in ScriptCatalog::array_slots(&layers, "GroupIntroArray")? {
                let need = list(&format!("GroupIntroArray[{i}].GroupArray"))?;
                if !need.is_empty() && need.iter().all(|g| groups.values().any(|n| n.attribute("value") == Some(g))) {
                    return Ok(n.attribute(side).map(str::to_owned));
                }
            }
            Ok(None)
        };
        let pair = [select(a, b, "Question")?, select(b, a, "Response")?];
        let mut sounds = [String::new(), String::new()];
        let fallback = pair.iter().any(|s| s.as_ref().is_none_or(|id| catalog.contains("sound", id) != Some(true)));
        for (i, ((hero, skin, _), field)) in [(a, "IntroQuestion"), (b, "IntroResponse")].into_iter().enumerate() {
            let sound = if fallback {
                let index = super::catalog_enum_value("EHeroVO", field).ok_or("missing EHeroVO")?;
                catalog.get("hero", hero, &format!("VOArray[{index}]"))?
            } else {
                pair[i].as_deref().unwrap()
            };
            let specific = format!("{sound}_{skin}");
            sounds[i] = if !skin.is_empty() && catalog.contains("sound", &specific) == Some(true) {
                specific
            } else {
                sound.to_owned()
            };
        }
        Ok(sounds)
    }

    /// `0x20d61c0(link, player, group, volume, offset)`: a player-group handle (type 0xb) gives its mask
    /// (`+0x10`), any other handle `0xffffffff`; `0xac5ed0` keeps it at sound `+0xa0` for `SoundWait`.
    fn sound_players(group: u32, objects: &Objects) -> u32 {
        match objects.get(group) {
            Some(Object::PlayerGroup(mask)) => u32::from(*mask),
            _ => u32::MAX,
        }
    }

    fn play_sound(
        &mut self,
        thread: u64,
        handle: u32,
        volume: i32,
        players: u32,
        objects: &mut Objects,
    ) -> Result<u32, String> {
        let catalog = match objects.get(handle) {
            Some(Object::SoundLink { catalog, .. }) if !catalog.is_empty() => catalog.clone(),
            _ => {
                self.presentation.set_last_sound(thread, None, objects)?;
                return Ok(0);
            }
        };
        // 0xac65b0 calls 0x691c80 in random-volume mode when normalized
        // volume differs from 1.0; the latter draws only for a resolved sound.
        if volume < 100 << 12 {
            self.step_audio_random(&catalog)?;
        }
        self.presentation
            .set_last_sound(thread, Some((catalog, players)), objects)?;
        Ok(0)
    }

    /// One target filter bit of a unit. The type's static bits are `0x99bde0` (stored at type `+0x88c`):
    /// the attributes `+0xfc..+0xfe` and the flags `+0xdc..` give the filter bit of the same name
    /// (attribute 0 Creep -> bit 7 .. 9 Heroic -> 16 .. 16 IgnoredByTowerAI -> 56; flag 3 Worker -> 18,
    /// 19 Missile -> 21, 26 Destructible -> 22, 67 Benign -> 41, ..).
    pub(super) fn view(&self) -> SearchView<'_> {
        SearchView {
            startup: self.startup,
            filter_names: &self.filter_names,
            alliances: &self.alliances,
            upgrades: &self.upgrades,
            spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents),
        }
    }

    fn matches_filter(&self, unit: &Unit, filter: [u32; 4]) -> Result<bool, String> {
        let [lo, hi, excluded_lo, excluded_hi] = filter;
        let required = u64::from(lo) | (u64::from(hi) << 32);
        let excluded = u64::from(excluded_lo) | (u64::from(excluded_hi) << 32);
        self.view().filter_bits_pass(unit, required, excluded, required | excluded)
    }

    /// `UnitGroupSearch` (`0x20ca650`): the units around a point ([`SearchView::circle_units`]).
    ///
    /// - the type (`0x20c8010`): unknown -> empty group; a point that is not one -> empty group;
    /// - the radius is clamped to `[0, 0x16b000]`.
    fn unit_group_search(&self, args: &[u32], objects: &mut Objects) -> Result<u32, String> {
        let [kind, player, at, radius, filter, count] = *args else {
            return Err("invalid UnitGroupSearch arguments".into());
        };
        let kind = objects.string(kind)?;
        let Some([cx, cy, _]) = objects.point_position(at) else {
            return objects.create(Object::UnitGroup(Vec::new()));
        };
        if !kind.is_empty() && !self.startup.unit_type_exists(&kind) {
            return objects.create(Object::UnitGroup(Vec::new()));
        }
        let filter = match objects.get(filter) {
            Some(Object::UnitFilter([lo, hi, excluded_lo, excluded_hi])) => Some((
                u64::from(*lo) | (u64::from(*hi) << 32),
                u64::from(*excluded_lo) | (u64::from(*excluded_hi) << 32),
            )),
            None if filter == 0 => None,
            _ => return Err("UnitGroupSearch needs a filter".into()),
        };
        let radius = (radius as i32).clamp(0, SEARCH_LIMIT);
        let group = self.view().circle_units(&self.units, [cx, cy], radius, filter, player, &kind, count)?;
        objects.create(Object::UnitGroup(group))
    }

    fn unit_group(&self, args: &[u32], objects: &mut Objects) -> Result<u32, String> {
        let [kind, player, at, filter, limit] = *args else {
            return Err("invalid UnitGroup arguments".into());
        };
        let kind = objects.string(kind)?;
        let region = match objects.get(at) {
            Some(Object::MapRegion(id)) => {
                Some(self.startup.regions.get(id).ok_or("unknown map region")?)
            }
            None if at == 0 => None,
            Some(Object::MapBounds(_) | Object::CircleRegion { .. }) => None,
            _ => return Err("UnitGroup needs live region geometry".into()),
        };
        let filter = match objects.get(filter) {
            Some(Object::UnitFilter(bits)) => *bits,
            None if filter == 0 => [0; 4],
            _ => return Err("UnitGroup needs a filter".into()),
        };
        let mut group = Vec::new();
        let tags: Vec<_> = if at != 0 {
            self.units.tags_in_grid_order().collect()
        } else {
            self.units.tags_in_list_order().collect()
        };
        for tag in tags {
            let unit = self.units.get(tag).expect("live unit list");
            if (player < 16 && player != u32::from(unit.owner))
                || (!kind.is_empty() && unit.unit_type != kind)
            {
                continue;
            }
            if let Some(region) = region {
                if !region.contains(unit.position)? {
                    continue;
                }
            }
            if let Some(Object::MapBounds([left, bottom, right, top])) = objects.get(at) {
                let [x, y] = unit.position;
                if !(*left..=*right).contains(&x) || !(*bottom..=*top).contains(&y) {
                    continue;
                }
            }
            if let Some(Object::CircleRegion { center, radius }) = objects.get(at) {
                if !super::region::circle_contains(unit.position, *center, *radius) {
                    continue;
                }
            }
            if self.matches_filter(unit, filter)? {
                group.push(tag);
            }
        }
        if limit != 0 {
            group.truncate(limit as usize);
        }
        objects.create(Object::UnitGroup(group))
    }
}

struct OwnerChange<'a> {
    units: &'a mut UnitPool,
    error: Option<ScriptError>,
}

impl NativeHost for OwnerChange<'_> {
    type Str = ();
    type Unit = u32;
    fn string(&mut self, _: u32) -> Option<()> {
        None
    }
    fn release_string(&mut self, _: ()) {}
    fn unit(&mut self, handle: u32) -> Option<u32> {
        self.units.get(handle).is_some().then_some(handle)
    }
    fn point(&mut self, _: u32) -> Option<ScriptPoint> {
        None
    }
    fn report(&mut self, error: ScriptError) {
        self.error = Some(error);
    }
}

impl OwnerHost for OwnerChange<'_> {
    fn set_owner(&mut self, unit: Self::Unit, player: u8, change_color: bool) {
        self.units.set_owner(unit, player, change_color);
    }
}

fn player_mask(player: u32) -> Result<u16, String> {
    1u16.checked_shl(player)
        .ok_or_else(|| format!("player {player} outside the Galaxy player table"))
}

fn loadout_field(name: &str, prefix: &str) -> Option<usize> {
    let field = name.strip_prefix(prefix)?;
    LOADOUT_FIELDS.iter().position(|(name, _)| *name == field)
}

// Base98785 0x2d2f90 and 0x2d0f30 share the lookup3 arithmetic.
fn catalog_text_hash(mut bytes: &[u8]) -> u32 {
    use std::num::Wrapping;
    let mut a = Wrapping(0x18273645u32 + bytes.len() as u32);
    let mut b = a;
    let mut c = a;
    while bytes.len() > 12 {
        a += Wrapping(u32::from_le_bytes(bytes[..4].try_into().unwrap()));
        b += Wrapping(u32::from_le_bytes(bytes[4..8].try_into().unwrap()));
        c += Wrapping(u32::from_le_bytes(bytes[8..12].try_into().unwrap()));
        a = (a - c) ^ Wrapping(c.0.rotate_left(4));
        c += b;
        b = (b - a) ^ Wrapping(a.0.rotate_left(6));
        a += c;
        c = (c - b) ^ Wrapping(b.0.rotate_left(8));
        b += a;
        a = (a - c) ^ Wrapping(c.0.rotate_left(16));
        c += b;
        b = (b - a) ^ Wrapping(a.0.rotate_left(19));
        a += c;
        c = (c - b) ^ Wrapping(b.0.rotate_left(4));
        b += a;
        bytes = &bytes[12..];
    }
    if bytes.is_empty() {
        return c.0;
    }
    for (word, part) in [&mut a, &mut b, &mut c].into_iter().zip(bytes.chunks(4)) {
        let mut padded = [0; 4];
        padded[..part.len()].copy_from_slice(part);
        *word += Wrapping(u32::from_le_bytes(padded));
    }
    c = (c ^ b) - Wrapping(b.0.rotate_left(14));
    a = (a ^ c) - Wrapping(c.0.rotate_left(11));
    b = (b ^ a) - Wrapping(a.0.rotate_left(25));
    c = (c ^ b) - Wrapping(b.0.rotate_left(16));
    a = (a ^ c) - Wrapping(c.0.rotate_left(4));
    b = (b ^ a) - Wrapping(a.0.rotate_left(14));
    ((c ^ b) - Wrapping(b.0.rotate_left(24))).0
}

/// The global DataTable (`0x9fb030`: `[0x35ca5a0 + 0x2628]`), for `global = true`.
const DATA_GLOBAL: u64 = 0;
/// The table `global = false` reaches without a thread record (`0xa8e600` null: `lib*_InitLib`, `InitMap`):
/// `0x9fb0a0`, `[0x35ca5a0 + 0x2630]`.
const DATA_THREADLESS: u64 = 1;
/// A generic event's table (`+0x28`, built by `0xbfaf30`).
const DATA_EVENT: u64 = 1 << 62;

/// Whether a DataTable value of this kind holds a Galaxy reference (`+0x10` of the entry, as `data_kind` sets it).
fn data_managed(kind: &str) -> bool {
    !matches!(kind, "int" | "bool" | "fixed" | "unit" | "color" | "trigger")
}

fn data_kind(name: &str, prefix: &str) -> Option<(&'static str, bool)> {
    Some(match name.strip_prefix(prefix)? {
        "Int" => ("int", false),
        "Bool" => ("bool", false),
        "Fixed" => ("fixed", false),
        "Unit" => ("unit", false),
        "Color" => ("color", false),
        "Trigger" => ("trigger", false),
        "String" => ("string", true),
        "Text" => ("text", true),
        "Point" => ("point", true),
        "PlayerGroup" => ("playerGroup", true),
        "UnitGroup" => ("unitGroup", true),
        "Timer" => ("timer", true),
        "AbilCmd" => ("abilCmd", true),
        "Actor" => ("actor", true),
        "ActorScope" => ("actorScope", true),
        // DataTableSetSound 0x208ba00 / DataTableSetSoundLink 0x208ba20: 0x208bb80 with types 0x1a / 0x1b and
        // the reference-counted flag set, as for Actor (0x208b720) and String (0x208ba40).
        "Sound" => ("sound", true),
        "SoundLink" => ("soundLink", true),
        _ => return None,
    })
}

// Color and ColorWithAlpha (Base98785 0x2061a20 / 0x2061c30, channel at 0xc8a330).
/// Whether a catalog field path has an index like `[-1]` (see the `CatalogFieldValueGet` arm).
fn catalog_path_has_negative_index(path: &str) -> bool {
    path.split('[').skip(1).any(|segment| {
        segment
            .split(']')
            .next()
            .is_some_and(|index| index.trim_start().starts_with('-'))
    })
}

fn color_channel(value: u32) -> u8 {
    let input = i64::from((value as i32).clamp(0, 100 << 12));
    (((input * 0x28cc >> 12) + 0x800) >> 12) as u8
}

fn format_clock_text(template: &str, seconds: u32) -> Result<String, String> {
    if (seconds as i32) < 0 {
        return Err("negative TextTimeFormat duration".into());
    }
    let text = template
        .replace("<mintotal/>", &(seconds / 60).to_string())
        .replace("<min2/>", &format!("{:02}", seconds / 60 % 60))
        .replace("<sec2/>", &format!("{:02}", seconds % 60));
    if text.contains("/>") {
        return Err(format!("unsupported TextTimeFormat token in {template:?}"));
    }
    Ok(text)
}

#[test]
fn clock_text_distinguishes_elapsed_minutes_from_clock_minutes() {
    assert_eq!(format_clock_text("<mintotal/>:<sec2/>", 3723).unwrap(), "62:03");
    assert_eq!(format_clock_text("<min2/>:<sec2/>", 3723).unwrap(), "02:03");
    assert!(format_clock_text("<unknown/>", 0).is_err());
}

/// `CUnit.AIThinkTree` of a type (record `+0x110`), lowercase with `/` separators, empty when it has none.
fn unit_ai_tree(startup: &StartupWorld, kind: &str) -> Result<String, String> {
    let catalog = &startup.script_catalog;
    let path = catalog
        .get("unit", kind, "AIThinkTree")
        .or_else(|error| catalog.catalog_default("unit", kind, "AIThinkTree").ok_or(error))?;
    Ok(path.to_ascii_lowercase().replace('\\', "/"))
}

impl ReplayNativeWorld<'_> {
    /// Snapshot of the live units in unit-list order for the `.hsim` writer.
    /// Values are read from the pure world's `UnitPool`/`Motion`; fields not
    /// modeled by the simulation are documented in the loader report.
    pub fn hsim_units(&self) -> Vec<HsimUnit> {
        let mut out = Vec::new();
        for tag in self.units.tags_in_list_order() {
            let Some(unit) = self.units.get(tag) else { continue };
            let index = (tag >> 22) as u16;
            // +0x38: bit 5 is set on live units, bit 6 mirrors the grid element's
            // footprint bit (`grid_flags & 2`, the only +0x38 bit modeled).
            let alive = unit.lifecycle_flags & 6 == 0;
            let byte38 = u8::from(alive) * 0x20
                | if unit.grid_flags() & 2 != 0 { 0x40 } else { 0 };
            let flags = u16::from(byte38) | (u16::from(unit.lifecycle_flags) << 8);
            let (movement_state, [vx, vy]) = self
                .motion
                .as_ref()
                .and_then(|motion| motion.state_velocity(tag))
                .unwrap_or((0, [0, 0]));
            let [life_max, shield_max, energy_max] = unit.max_vitals;
            let [life, shield, energy] = unit.current_vitals;
            out.push(HsimUnit {
                index,
                flags,
                tag,
                type_name: unit.unit_type.clone(),
                type_id: self.crc_catalog_link("Unit", &unit.unit_type),
                player: unit.owner,
                control_player: unit.owner,
                movement_state,
                x: unit.position[0],
                y: unit.position[1],
                z: unit.z,
                facing: unit.facing,
                vx,
                vy,
                life_max,
                life_damage: life_max.wrapping_sub(life),
                shield_max,
                shield_damage: shield_max.wrapping_sub(shield),
                energy_max,
                energy,
            });
        }
        out
    }

    /// The game-object words hashed by `0x985a40` (record word +0x08). The
    /// raw words come from the same `crc_game::GameObject::emit` used by
    /// `partial_tick_state`; `field_0` is the Base98785 build constant.
    pub fn game_sync(&self, game_loop: u32, grid_word: u32) -> Option<hots_replay_core::sync_checksum::GameObjectSync> {
        use hots_replay_core::sync_checksum::GameObjectSync;
        let game = self.game_object.as_ref()?;
        let speed = self.game_speed?;
        let value = game.emit(
            self.startup,
            &super::crc_game::Live {
                game_loop,
                grid_word,
                pause: self.clock_pause,
                speed_locked: self.game_speed_locked,
                speed,
                command: self.client.command_crc,
                game_time: self.game_time,
                mission_time: self.mission_time,
                orders: self.units.order_counter,
                effects: self.units.effect_counter,
            },
            |_| {},
        )?;
        let raw: Vec<u32> = value["words"]
            .as_array()?
            .iter()
            .map(|word| word.as_u64().map(|value| value as u32))
            .collect::<Option<_>>()?;
        Some(GameObjectSync {
            field_0: 98785,
            field_4: *raw.get(1)?,
            field_c: *raw.get(3)?,
            value_14: *raw.get(5)?,
            global: 0,
        })
    }

    /// End-of-tick `0x1ce7fb0`: recycle list 1 and trim trailing free slots.
    pub fn finish_tick_pool7c(&mut self) {
        self.persistents.pool7c.tick_trim();
        self.persistents.pool7c.g_time = self.game_time;
    }

    /// The script's `const int` declarations ([`hots_replay_core::galaxy_compile::Program::int_constants`]).
    pub fn set_script_int_constants(&mut self, constants: BTreeMap<String, i32>) {
        self.script_int_constants = constants;
    }

    /// `0x1cf11e0`, once per loop after `0x1ce4270`: the period instances in this loop's window of their period
    /// run `0x1cf1690`. A missing unit would be removed (`0x1cf0f00`), which is not ported.
    pub fn advance_unit_ai(&mut self, objects: &Objects) -> Result<(), String> {
        // 0x1ce6190 -> 0x1ce4270 runs before the think trees (0x1cf11e0).
        self.advance_ai_lanes();
        let slots: Vec<(u32, String, u32)> =
            self.units.ai_trees.iter().map(|slot| (slot.tag, slot.path.clone(), slot.period)).collect();
        let periods: Vec<u32> = slots.iter().map(|slot| slot.2).collect();
        let picked = super::ai_unit::schedule(&mut self.unit_ai_counters, &periods);
        for ((tag, path, _), on) in slots.into_iter().zip(picked) {
            if !on {
                continue;
            }
            if self.units.get(tag).is_none() {
                return Err(format!("0x1cf11e0: think tree of a missing unit {tag:#x} (0x1cf0f00 is not ported)"));
            }
            if !self.ai_programs.contains_key(&path) {
                let tree = super::ai_tree::Tree::load(self.startup, &path).map_err(|e| format!("0x1cf0320: {e}"))?;
                self.ai_programs.insert(path.clone(), tree);
            }
            if !self.ai_layouts.contains_key(&path) {
                let layout = super::ai_unit::Layout::new(&self.ai_programs[&path])?;
                self.ai_layouts.insert(path.clone(), layout);
            }
            let tree = self.ai_programs.remove(&path).expect("loaded above");
            let layout = self.ai_layouts.remove(&path).expect("built above");
            let mut instance = self.unit_ai.remove(&tag).unwrap_or_default();
            let result = super::ai_unit::evaluate(&tree, &layout, &mut instance, &mut UnitAiHost { world: self, objects }, tag);
            self.ai_programs.insert(path.clone(), tree);
            self.ai_layouts.insert(path.clone(), layout);
            self.unit_ai.insert(tag, instance);
            result.map_err(|e| format!("0x1cf1690 {path} unit {tag:#x}: {e}"))?;
        }
        Ok(())
    }
}

/// The world as the unit think tree nodes see it.
struct UnitAiHost<'h, 'w> {
    world: &'h mut ReplayNativeWorld<'w>,
    objects: &'h Objects,
}

impl UnitAiHost<'_, '_> {
    fn unit(&self, tag: u32) -> Result<&Unit, String> {
        self.world.units.get(tag).ok_or_else(|| format!("AI unit {tag:#x} is gone"))
    }

    fn compare(value: i32, expected: i32, op: &str) -> Result<bool, String> {
        Ok(match op {
            "EQ" | "Eq" | "Equal" => value == expected,
            "NE" | "NEq" | "NotEqual" => value != expected,
            "LT" | "Less" => value < expected,
            "GT" | "Greater" => value > expected,
            "LE" | "LessOrEqual" => value <= expected,
            "GE" | "GreaterOrEqual" => value >= expected,
            other => return Err(format!("unported comparison {other}")),
        })
    }

    fn behavior_category(catalog: &super::ScriptCatalog, link: &str, name: &str) -> Result<bool, String> {
        if catalog.record_class("behavior", link).is_err() {
            return Ok(false);
        }
        Ok(catalog
            .get("behavior", link, &format!("BehaviorCategories[{name}]"))
            .is_ok_and(|v| v == "1"))
    }

    fn category_mask_match(&self, link: &str, names: &[&str], any: bool) -> Result<bool, String> {
        let catalog = &self.world.startup.script_catalog;
        if names.is_empty() {
            return Ok(any); // an empty required/excluded set passes; an empty any-of set is unused by the caller
        }
        let mut matched = false;
        for name in names {
            if Self::behavior_category(catalog, link, name)? {
                if any {
                    return Ok(true);
                }
                matched = true;
            } else if !any {
                return Ok(false);
            }
        }
        Ok(if any { matched } else { true })
    }

    fn parse_category_property(node: &super::ai_tree::TreeNode, key: &str) -> Result<Vec<String>, String> {
        let Some(value) = node.property(key, Some("literal"))? else { return Ok(Vec::new()) };
        Ok(value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect())
    }

    fn weapon_range(&self, unit: &Unit) -> Result<Option<i32>, String> {
        let catalog = &self.world.startup.script_catalog;
        let (_, layers) = catalog.record_layers("unit", &unit.unit_type)?;
        let mut range: Option<i32> = None;
        for slot in super::ScriptCatalog::array_slots(&layers, "WeaponArray")?.values() {
            let Some(link) = slot.attribute("Link").filter(|s| !s.is_empty()) else { continue };
            let value = catalog.get("weapon", link, "Range").ok()
                .or_else(|| catalog.catalog_default("weapon", link, "Range"));
            let Some(value) = value.as_deref().and_then(hots_replay_core::catalog_value::parse_fixed) else { continue };
            range = Some(range.map_or(value, |old: i32| old.max(value)));
        }
        Ok(range)
    }

    fn attack_ability(&self, unit: &Unit) -> Result<Option<String>, String> {
        let catalog = &self.world.startup.script_catalog;
        let attacks: Vec<String> = self.world.startup.unit_type_abilities(&unit.unit_type)?
            .into_iter()
            .filter(|link| catalog.record_class("abil", link).is_ok_and(|class| class == "CAbilAttack"))
            .collect();
        match attacks.as_slice() {
            [] => Ok(None),
            [.., last] if attacks.len() == 1 => Ok(Some(last.clone())),
            _ => Err(format!("{} has several CAbilAttack abilities; 0x9b7990 slot order is not ported", unit.unit_type)),
        }
    }
}

impl super::ai_unit::Host for UnitAiHost<'_, '_> {
    fn position(&self, unit: u32) -> Result<[i32; 2], String> {
        Ok(self.unit(unit)?.position)
    }

    fn radius(&self, unit: u32) -> Result<i32, String> {
        Ok(self.unit(unit)?.grid_radius() as i32)
    }

    fn custom_value(&self, unit: u32, index: u32) -> Option<i32> {
        self.world.units.get(unit)?.custom_values.get(index as usize).copied()
    }

    fn set_custom_value(&mut self, unit: u32, index: u32, value: i32) {
        // 0x1d6e650: indexes from 0x40 on are dropped; the record grows to the index.
        let Some(unit) = self.world.units.get_mut(unit) else { return };
        if index >= 0x40 {
            return;
        }
        let index = index as usize;
        if unit.custom_values.len() <= index {
            unit.custom_values.resize(index + 1, 0);
        }
        unit.custom_values[index] = value;
    }

    fn int_constant(&self, name: &str) -> Result<i32, String> {
        self.world
            .script_int_constants
            .get(name)
            .copied()
            .ok_or_else(|| format!("0x206c190: no script constant {name}"))
    }

    fn lane_count(&self) -> Result<u32, String> {
        // 0x1d38960 grows the table to the highest lane added.
        Ok(self.world.lanes.keys().next_back().copied().unwrap_or(0))
    }

    fn lane_waypoints(&self, lane: u32) -> Result<Vec<[i32; 2]>, String> {
        self.world
            .lanes
            .get(&(lane + 1))
            .map(|lane| lane.waypoints.clone())
            .ok_or_else(|| format!("lane {} below an added lane needs 0x1d38960 lane table growth", lane + 1))
    }

    fn lane_side_bit(&self, unit: u32) -> Result<bool, String> {
        let owner = u32::from(self.unit(unit)?.owner);
        Ok(self.world.view().alliance_mask(5, owner) & (1 << 11) != 0)
    }

    fn units(&self) -> Vec<u32> {
        self.world.units.tags_in_list_order().collect()
    }

    fn unit_owner(&self, unit: u32) -> Result<u8, String> {
        Ok(self.unit(unit)?.owner)
    }

    fn unit_type(&self, unit: u32) -> Result<String, String> {
        Ok(self.unit(unit)?.unit_type.clone())
    }

    fn unit_facing(&self, unit: u32) -> Result<i32, String> {
        Ok(self.unit(unit)?.facing)
    }

    fn unit_velocity(&self, unit: u32) -> [i32; 2] {
        self.world.units.get(unit).map_or([0, 0], |unit| unit.velocity)
    }

    fn unit_flag(&self, unit: u32, name: &str) -> Result<bool, String> {
        let unit = self.unit(unit)?;
        self.world.startup.unit_flag(&unit.unit_type, name)
    }

    fn unit_filter_bit(&self, unit: u32, name: &str) -> Result<bool, String> {
        let unit = self.unit(unit)?;
        self.world.view().unit_filter_bit(unit, name)
    }

    fn relation_match(&self, source: u32, target: u32, relation: super::ai_unit::Relation) -> Result<bool, String> {
        use super::ai_unit::Relation;
        let source_owner = u32::from(self.unit_owner(source)?);
        let target_owner = u32::from(self.unit_owner(target)?);
        if source_owner == target_owner {
            return Ok(relation == Relation::SameOwner);
        }
        let view = self.world.view();
        let ally = view.alliance_mask(7, source_owner) & (1 << target_owner) != 0;
        let neutral = !ally && view.alliance_mask(0, source_owner) & (1 << target_owner) != 0;
        Ok(match relation {
            Relation::SameOwner => false,
            Relation::Ally => ally,
            Relation::Neutral => neutral,
            Relation::Enemy => !ally && !neutral,
        })
    }

    fn ai_eval_factor(&self, unit: u32) -> Result<i32, String> {
        let unit = self.unit(unit)?;
        let value = self.world.startup.script_catalog
            .get("unit", &unit.unit_type, "AIEvalFactor")
            .or_else(|e| self.world.startup.script_catalog.catalog_default("unit", &unit.unit_type, "AIEvalFactor").ok_or(e))?;
        hots_replay_core::catalog_value::parse_fixed(&value).ok_or_else(|| format!("{}: invalid AIEvalFactor {value:?}", unit.unit_type))
    }

    fn ai_difficulty(&self, unit: u32) -> Result<u32, String> {
        let owner = usize::from(self.unit_owner(unit)?);
        Ok(self.world.ai_difficulty.get(owner).copied().flatten().unwrap_or(0))
    }

    fn life_fraction(&self, unit: u32) -> Result<i32, String> {
        let unit = self.unit(unit)?;
        let max = i64::from(unit.max_vitals[0]);
        if max <= 0 {
            return Ok(0x1000);
        }
        let life = i64::from(unit.current_vitals[0]).clamp(0, max);
        Ok(((life << 12) / max) as i32)
    }

    fn weapon_max_range(&self, unit: u32) -> Result<Option<i32>, String> {
        self.weapon_range(self.unit(unit)?)
    }

    fn behavior_matches(&self, unit: u32, node: &super::ai_tree::TreeNode) -> Result<bool, String> {
        let catalog = &self.world.startup.script_catalog;
        let literal = |key| node.property(key, Some("literal"));
        let Some(link) = literal("Behavior")? else { return Ok(false) };
        if link.is_empty() {
            return Ok(false);
        }
        let caster: Option<u32> = match literal("BehaviorRequiredCaster")? {
            None | Some("") => None,
            Some(v) => Some(v.parse::<u32>().map_err(|_| format!("BehaviorRequiredCaster {v:?}"))?),
        };
        let class = match catalog.record_class("behavior", link) {
            Ok(class) => class,
            Err(_) => return Ok(false),
        };
        let unit_ref = self.unit(unit)?;
        let n = if class == "CBehaviorBuff" {
            unit_ref.buffs.get(link).into_iter().flatten()
                .filter(|s| s.state == 0 && caster.is_none_or(|tag| s.caster == tag))
                .count()
        } else {
            let links = super::replay_effects::unit_type_behavior_links(catalog, unit_ref)?;
            if links.iter().any(|l| l == link) && caster.is_none_or(|tag| tag == unit) { 1 } else { 0 }
        };
        let expected = literal("StackCount")?.filter(|v| !v.is_empty()).unwrap_or("0")
            .parse::<i32>().map_err(|_| "invalid StackCount")?;
        let mut pass = Self::compare(n as i32, expected, literal("StackComparison")?.unwrap_or("GT"))?;
        if pass {
            if let Some(time_text) = literal("TimeRemaining")?.filter(|v| !v.is_empty()) {
                let threshold = hots_replay_core::catalog_value::parse_fixed(time_text)
                    .ok_or_else(|| format!("invalid TimeRemaining {time_text:?}"))?;
                if threshold > 0 {
                    let remaining = unit_ref.buffs.get(link).into_iter().flatten()
                        .filter(|s| s.state == 0 && caster.is_none_or(|tag| s.caster == tag))
                        .map(|s| s.remaining)
                        .max()
                        .unwrap_or(0);
                    pass = Self::compare(remaining, threshold, literal("TimeRemainingComparison")?.unwrap_or("GT"))?;
                }
            }
        }
        Ok(pass)
    }

    fn behavior_category_matches(&self, unit: u32, node: &super::ai_tree::TreeNode) -> Result<bool, String> {
        let unit_ref = self.unit(unit)?;
        let catalog = &self.world.startup.script_catalog;
        let mut links: Vec<String> = Vec::new();
        for (link, stacks) in &unit_ref.buffs {
            if stacks.iter().any(|s| s.state == 0) {
                links.push(link.clone());
            }
        }
        for link in super::replay_effects::unit_type_behavior_links(catalog, unit_ref)? {
            if !links.contains(&link) {
                links.push(link);
            }
        }
        let any = Self::parse_category_property(node, "Categories")?;
        let required = Self::parse_category_property(node, "RequiredCategories")?;
        let excluded = Self::parse_category_property(node, "ExcludeCategories")?;
        let excluded_refs: Vec<&str> = excluded.iter().map(String::as_str).collect();
        for link in &links {
            if !excluded_refs.is_empty() && self.category_mask_match(link, &excluded_refs, true)? {
                return Ok(false);
            }
        }
        if !any.is_empty() {
            let refs: Vec<&str> = any.iter().map(String::as_str).collect();
            if !links.iter().any(|link| self.category_mask_match(link, &refs, true).unwrap_or(false)) {
                return Ok(false);
            }
        }
        for name in &required {
            if !links.iter().any(|link| Self::behavior_category(catalog, link, name).unwrap_or(false)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn tracker_targets(&self, source: u32, link: &str) -> Result<Vec<u32>, String> {
        Ok(self.world.units.tracker_tags(source, link).map(|tags| tags.to_vec()).unwrap_or_default())
    }

    fn behind_gate(
        &self,
        source: u32,
        target_pos: [i32; 2],
        search_center: [i32; 2],
        relation: super::ai_unit::Relation,
        max_dist: i32,
    ) -> Result<bool, String> {
        use hots_replay_core::engine_math::sin_binary;
        let source_owner = u32::from(self.unit_owner(source)?);
        let table = self.world.startup.sin_table.as_ref().ok_or("gate filter needs the sine table")?;
        let sin_q12 = |angle: u32| -> i32 {
            let s = (angle as i32) >> 31;
            ((sin_binary(table, angle) >> 18) ^ s).wrapping_sub(s)
        };
        let view = self.world.view();
        for tag in self.world.units.tags_in_list_order() {
            let Some(unit) = self.world.units.get(tag) else { continue };
            if !self.world.startup.unit_flag(&unit.unit_type, "TownStructureGate")? {
                continue;
            }
            let owner = u32::from(unit.owner);
            let match_relation = match relation {
                super::ai_unit::Relation::Enemy => {
                    owner != source_owner
                        && view.alliance_mask(7, source_owner) & (1 << owner) == 0
                        && view.alliance_mask(0, source_owner) & (1 << owner) == 0
                }
                super::ai_unit::Relation::Ally => {
                    // 0x1d79940 is called with relation index 2 (strict Ally); same-owner is relation 3.
                    owner != source_owner
                        && view.alliance_mask(7, source_owner) & (1 << owner) != 0
                }
                super::ai_unit::Relation::Neutral => {
                    owner != source_owner
                        && view.alliance_mask(7, source_owner) & (1 << owner) == 0
                        && view.alliance_mask(0, source_owner) & (1 << owner) != 0
                }
                super::ai_unit::Relation::SameOwner => owner == source_owner,
            };
            if !match_relation {
                continue;
            }
            let distance = hots_replay_core::engine_math::distance(
                search_center[0], search_center[1], unit.position[0], unit.position[1]);
            if max_dist > 0 && distance.saturating_sub(unit.grid_radius() as i32) > max_dist {
                continue;
            }
            let facing = unit.facing as u32;
            let v13 = sin_q12(facing.wrapping_shl(17));
            let v16 = sin_q12(facing.wrapping_sub(0x2000).wrapping_shl(17));
            let v17 = -v16;
            let v15 = search_center[1].wrapping_sub(unit.position[1]);
            let v20 = hots_replay_core::engine_math::mul(search_center[0].wrapping_sub(unit.position[0]), v13);
            let mut v19 = v16;
            let mut v21 = v13;
            if hots_replay_core::engine_math::mul(v19, v15).wrapping_add(v20) > 0 {
                v21 = -v13;
                v19 = -v19;
            }
            let v4 = ((i64::from(v21) << 13) >> 12) as i32;
            let v4b = ((i64::from(v19) << 13) >> 12) as i32;
            let v22 = hots_replay_core::engine_math::mul(
                target_pos[0].wrapping_sub(unit.position[0]).wrapping_add(v4), v13);
            let v23 = hots_replay_core::engine_math::mul(
                target_pos[1].wrapping_sub(unit.position[1]).wrapping_add(v4b), v17).wrapping_sub(v22);
            let v2 = hots_replay_core::engine_math::mul(v17, v15).wrapping_sub(v20);
            if hots_replay_core::engine_math::mul(v23, v2) < 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn dangerous_area(&self, _source: u32, _target_pos: [i32; 2]) -> Result<bool, String> {
        Err("0x1cf3c10: FilterTargetsInDangerousArea needs the AI danger area table".into())
    }

    fn pathable(&mut self, unit: u32, target: [i32; 2]) -> Result<bool, String> {
        let position = self.position(unit)?;
        if position == target {
            return Ok(true);
        }
        if self.world.motion.is_none() {
            self.world.motion = Some(super::unit_motion::Motion::new(self.world.startup)?);
            self.world.pathing = self.world.motion.as_ref().map(|motion| motion.pathing());
        }
        let motion = self.world.motion.as_mut().expect("motion built above");
        Ok(motion.pathing_passable((target[0], target[1])))
    }

    fn attack_ready(&self, unit: u32) -> Result<Option<i32>, String> {
        let unit_ref = self.unit(unit)?;
        let Some(attack) = self.attack_ability(unit_ref)? else { return Ok(None) };
        let attack_class = self.world.startup.script_catalog.record_class("abil", &attack)?;
        let disabled = i32::from(self.world.ability_disables.contains(&(unit, attack.clone())))
            + i32::from(unit_ref.ability_disables.get(&attack).copied().unwrap_or(0) > 0)
            + i32::from(unit_ref.ability_suppression(&attack, attack_class))
            + i32::from(unit_ref.modified("DisableAbils"));
        if disabled > 0 {
            return Ok(None);
        }
        Ok(self.weapon_range(unit_ref)?.filter(|&range| range >= 0))
    }

    fn attack_target(&mut self, unit: u32, target: u32, _move_flag: bool) -> Result<bool, String> {
        let info = self.world.units.get(target).map(|u| (u.unit_type.clone(), u.owner, u.position));
        Err(format!(
            "0x1d75210: AI CAbilAttack unit-target order for unit {unit:#x} target {target:#x} {info:?} needs \
             the attack order class (0x202a770 / 0x63ef50 target unit, Motion keeps only CAbilMove and \
             CAbilEffectTarget point orders)"
        ))
    }

    fn ai_move(
        &mut self,
        unit: u32,
        target: [i32; 2],
        distance_squared: i32,
        range_squared: i32,
        acquire: bool,
        move_flag: bool,
    ) -> Result<bool, String> {
        let _ = move_flag; // flags bit 1 of 0x202a770; no perspective writes because ctx+0x98 stays 0
        let world = &mut *self.world;
        let me = world.units.get(unit).ok_or("AI move of a missing unit")?;
        let abil = super::unit_motion::move_abil(world.startup, &me.unit_type)?;
        let abil_class = world.startup.script_catalog.record_class("abil", &abil)?;
        let disabled = i32::from(
            i8::from(world.ability_disables.contains(&(unit, abil.clone())))
                .wrapping_add(me.ability_suppression(&abil, abil_class)),
        ) + i32::from(me.modified("DisableAbils"))
            > 0;
        if disabled {
            return Ok(false);
        }
        let hold_limit = 0x29.max(range_squared);
        let command = if distance_squared < hold_limit {
            2
        } else if acquire {
            3
        } else {
            0
        };
        if let Some((link, index, data, point)) = world.motion.as_ref().and_then(|m| m.move_command(unit)) {
            if link == abil && (index == command || (acquire && data == 2)) && point == target {
                return Ok(true);
            }
        }
        Ok(world.issue_order(self.objects, unit, &abil, command, 0, &Some(target))? != 0)
    }

    fn ability_enqueue(&mut self, unit: u32, request: &super::ai_unit::AbilityRequest) -> Result<bool, String> {
        let unit_ref = self.unit(unit)?;
        let catalog = &self.world.startup.script_catalog;
        if !self.world.startup.unit_type_has_ability(&unit_ref.unit_type, &request.ability)? {
            return Ok(false);
        }
        let class = catalog.record_class("abil", &request.ability)?;
        let disabled = i32::from(self.world.ability_disables.contains(&(unit, request.ability.clone())))
            + i32::from(unit_ref.ability_disables.get(&request.ability).copied().unwrap_or(0) > 0)
            + i32::from(unit_ref.ability_suppression(&request.ability, class))
            + i32::from(unit_ref.modified("DisableAbils"));
        if disabled > 0 {
            return Ok(false);
        }
        if class != "CAbilEffectTarget" {
            return Err(format!("0x1d74590: AbilityEnqueue of {class} {} is not ported", request.ability));
        }
        // CAbilEffectTarget orders only support a point; the unit-target bit +0x60 bit 5 is a separate order path.
        if let Some(tag) = request.target_unit {
            let target_info = self.world.units.get(tag).map(|u| {
                (u.unit_type.clone(), u.owner, u.position)
            });
            return Err(format!(
                "0x1d74590: unit-target AbilityEnqueue {} needs the target-unit order path (0x1d75210/0x1d74590); target {tag:#x} {target_info:?}",
                request.ability
            ));
        }
        if !request.do_not_throttle {
            return Err(format!(
                "0x1d74590: {} without DoNotThrottle needs the AI ability throttle 0x1d34310/0x1d34440",
                request.ability
            ));
        }
        let Some(mut target) = request.target_point else { return Ok(false) };
        if request.use_max_range {
            let range_text = catalog.get("abil", &request.ability, "Range")?;
            let range = hots_replay_core::catalog_value::parse_fixed(range_text)
                .ok_or_else(|| format!("{}: invalid Range {range_text:?}", request.ability))?;
            let caster = self.position(unit)?;
            let distance = hots_replay_core::engine_math::distance(caster[0], caster[1], target[0], target[1]);
            if range > 0 && distance > range {
                let scale = ((i64::from(range) << 12) / i64::from(distance)) as i32;
                target = [
                    caster[0].wrapping_add(hots_replay_core::engine_math::mul(target[0].wrapping_sub(caster[0]), scale)),
                    caster[1].wrapping_add(hots_replay_core::engine_math::mul(target[1].wrapping_sub(caster[1]), scale)),
                ];
            }
        }
        let objects = self.objects;
        let world = &mut *self.world;
        let ok = world
            .ai_ability_cast(objects, unit, &request.ability, target, 0x800)
            .map_err(|e| format!("0x1d74590 {e}"))?;
        Ok(ok)
    }

    fn has_behavior(&self, unit: u32, node: &super::ai_tree::TreeNode) -> Result<bool, String> {
        self.behavior_matches(unit, node)
    }
}

impl NativeWorld for ReplayNativeWorld<'_> {
    fn after_native(&mut self, objects: &mut Objects) {
        if let Some(clients) = &mut self.client_crc { clients.after_native(self.order_serial.value()); }
        objects.queue_unit_property(std::mem::take(&mut self.units.property_events));
        for event in std::mem::take(&mut self.units.behavior_events) {
            if let hots_replay_core::galaxy_runtime::WorldEvent::UnitCreated(created) = &event {
                self.add_region_candidate(created.unit);
            }
            objects.queue_world_event(event);
        }
    }

    fn catalog_link(&self, family: &str, id: &str) -> Option<bool> {
        self.startup.script_catalog.contains(family, id)
    }

    fn event_subscription(&mut self, event: &hots_replay_core::galaxy_runtime::Subscription<'_>, objects: &Objects, enabled: bool) {
        if let Some(registry) = &mut self.event_registry {
            if super::xray_words::subscription(registry, self.startup, event, objects, enabled).is_none() {
                self.event_registry = None;
            }
        }
    }

    fn watch_region(&mut self, region: u32, objects: &Objects) -> Result<bool, String> {
        if self.region(region, objects).is_none() {
            return Ok(false);
        }
        // 0xb4add0: one entry per region handle; a new one is unscanned (`+8` = 1); `+4` counts registrations.
        if let Some(entry) = self.watched_regions.iter_mut().find(|entry| entry.handle == region) {
            entry.registrations += 1;
        } else {
            self.watched_regions.push(WatchedRegion { handle: region, registrations: 1, unscanned: true, inside: Vec::new() });
        }
        Ok(true)
    }

    fn region_changes(&mut self, objects: &Objects) -> Result<Vec<RegionChange>, String> {
        self.region_pass(objects)
    }

    fn soundtrack_link(&self, catalog: &str) -> bool {
        self.startup.script_catalog.contains("soundtrack", catalog) == Some(true)
    }

    fn soundtrack_wait_players(&self) -> u16 {
        // 0xa8d710 kind 4 over the player records 0x9d4d50: playing (PlayerStatus 1, `+0` bit 0) and type 1 (`+0x1d`).
        (0u8..16)
            .filter(|&player| {
                self.startup.player_type.get(usize::from(player)) == Some(&1) && self.player_status(player) == 1
            })
            .fold(0, |mask, player| mask | 1 << player)
    }

    fn unit_owner(&self, tag: u32) -> Option<u8> {
        self.units.get(tag).map(|unit| unit.owner)
    }

    fn unit_position(&self, tag: u32) -> Option<[i32; 2]> {
        self.units.get(tag).filter(|unit| unit.is_alive()).map(|unit| unit.position)
    }

    /// Game start before the Galaxy constants (handle slots 2..118 of `snapshot_07`): `0x97b010` -> `0x1ce60e0`
    /// makes an empty unit group, kept in `[0x3b76c50]` (count 1); the map object loaders then give each region of
    /// `Regions` (file order) and each `ObjectPoint` (`0xa2cb60` sorts the objects by type, then id `0xa2cb40`) a
    /// handle, which `0xae6bd0` files under the object's kind and id (count 1) for `RegionFromId` /
    /// `PointFromId` (`0xae6d00`: the record's `+0x24`).
    fn map_object_handles(&mut self, objects: &mut Objects) -> Result<(), String> {
        self.map_unit_group_handle = Some(objects.create_map_object(Object::UnitGroup(Vec::new()))?);
        for &id in &self.startup.region_order {
            let handle = objects.create_map_object(Object::MapRegion(id))?;
            self.map_regions.insert(id, handle);
        }
        for (&id, point) in &self.startup.points {
            let id = u32::try_from(id).map_err(|_| format!("map point id {id} exceeds 32 bits"))?;
            let handle = objects.create_map_object(Object::PointWithFacing {
                position: point.position,
                facing: point.facing,
            })?;
            self.map_points.insert(id, handle);
        }
        self.map_registry = super::xray_words::map_registry(
            self.startup, &self.map_regions, &self.map_points, &self.map_units,
        );
        Ok(())
    }

    fn advance_clock(&mut self, clock: &GameClock, objects: &mut Objects) {
        if let Some(game) = &mut self.game_object {
            let steps = clock.game_time.wrapping_sub(self.game_time) / hots_replay_core::tick::TICK;
            game.advance(steps, self.game_speed.unwrap_or_default(), self.clock_pause, self.units.order_counter);
        }
        self.game_time = clock.game_time;
        self.units.crcw_loop = (self.game_time / hots_replay_core::tick::TICK) as u32;
        // `0x1ce6190` advances the global notify clock after the tick body; during the tick it is one
        // step behind the game clock (observed slot +0x14 = 0x29500 on loop 662).
        self.persistents.pool7c.g_time = self.game_time.wrapping_sub(hots_replay_core::tick::TICK);
        self.presentation.advance_pings(clock.game_time as u32, objects);
        self.mission_time = clock.mission_time;
    }

    fn advance_revealers(&mut self, _objects: &mut Objects) {
        // [wave 11, 2026-12-08] 0xaed480, once per step after the unit pass and before phase 1 (0x985910 precedes
        // 0xac0c90 at 0x985952): the walk follows the list from its head [0x2f725f0], where 0xaeb1f0 links each new
        // revealer, so newest first. A timed revealer whose time runs out is queued (0xaeb460: [0x36779d1] is set
        // during the walk); 0xaec7a0 destroys the queue after phase 1 (`destroy_queued_revealers`).
        if !self.loop_steps {
            return;
        }
        let mut revealers = std::mem::take(&mut self.units.revealers);
        revealers.step(|tag| super::effect_persistent::unit_location(self.startup, &self.units, tag).ok());
        self.units.revealers = revealers;
    }

    fn begin_entryless(&mut self, thread: u64) {
        self.entryless.insert(thread);
    }

    fn send_event(&mut self, sender: u64, name: &str, event: u64, objects: &mut Objects) -> Result<(), String> {
        // 0xbfb130: only a sender with a thread record (0xa8e600) has a table to copy (0xa8e730(thread, 0)).
        if self.entryless.contains(&sender) {
            return Ok(());
        }
        // 0xbfaf30 -> 0xbf7e60: the entries keyed `event.<name>.` copied, a managed value with a reference of its own.
        let prefix = format!("event.{name}.");
        let Some(source) = self.data.get(&sender) else {
            return Ok(());
        };
        let copies: Vec<_> = source
            .ordered()
            .filter(|(key, _)| key.starts_with(&prefix))
            .map(|(key, entry)| (key.to_owned(), entry))
            .collect();
        if copies.is_empty() {
            return Ok(());
        }
        let mut table = super::data_table::DataTable::default();
        for (key, entry) in copies {
            if data_managed(entry.kind) {
                objects.retain(entry.value)?;
            }
            table.set(&key, entry);
        }
        self.data.insert(DATA_EVENT | event, table);
        Ok(())
    }

    fn bind_event(&mut self, thread: u64, event: u64) {
        self.thread_event.insert(thread, event);
    }

    fn drop_event(&mut self, event: u64, objects: &mut Objects) -> Result<(), String> {
        self.destroy_data(DATA_EVENT | event, objects);
        Ok(())
    }

    fn finish_thread(&mut self, thread: u64, objects: &mut Objects) {
        // 0xa8e020 frees the record's table (+0x130, 0x9f98b0) before its block.
        self.destroy_data(thread, objects);
        // 0x9fa360(entry + 0x78): the block's handles in the order +0..+0xc (actors, scopes), ..., +0x38 (group),
        // ..., +0x28 (sound); the global block of an entryless thread stays.
        if !self.entryless.remove(&thread) {
            self.presentation.release_last_actors(thread, objects);
            if let Some((_, group)) = self.last_units.remove(&thread) {
                objects.release(group);
            }
        }
        self.presentation.finish_thread(thread, objects);
        self.last_banks.remove(&thread);
        self.last_revealers.remove(&thread);
        self.last_stat_ids.remove(&thread);
        self.thread_event.remove(&thread);
    }

    fn invoke(
        &mut self,
        thread: u64,
        name: &str,
        args: &[u32],
        objects: &mut Objects,
    ) -> Result<u32, String> {
        self.presentation.context = self.context(thread);
        if let Some(clients) = &mut self.client_crc {
            clients.native(name, args, objects, &self.units, self.order_serial.value());
        }
        self.game_object = self.game_object.take().and_then(|mut game| {
            game.native(self.startup, name, args, objects).map(|()| game)
        });
        if let Some(value) = hots_replay_core::sim_leaves::invoke(name, args) {
            return Ok(value);
        }
        match (name, args) {
            // 0x2067bf0.
            ("Round", [value]) => Ok(value.wrapping_add(0x800) & 0xffff_f000),
            ("FixedToInt", [value]) => Ok(engine_math::to_int(*value as i32) as u32),
            ("IntToFixed", [value]) => Ok(engine_math::from_int(*value as i32) as u32),
            ("MinI" | "MinF", [left, right]) => Ok((*left as i32).min(*right as i32) as u32),
            ("MaxI" | "MaxF", [left, right]) => Ok((*left as i32).max(*right as i32) as u32),
            ("AbsI" | "AbsF", [value]) => Ok((*value as i32).wrapping_abs() as u32),
            ("ModI" | "ModF", [left, right]) => {
                let right = *right as i32;
                Ok(
                    if right == 0 || (name == "ModF" && right.wrapping_abs() < 2) {
                        0
                    } else {
                        (i64::from(*left as i32) % i64::from(right)) as u32
                    },
                )
            }
            // 0x206b2b0: `(x + ((x >> 31) & 0xfff)) >> 12`, toward zero.
            ("TruncI", [fixed]) => {
                let x = *fixed as i32;
                Ok((x.wrapping_add((x >> 31) & 0xfff) >> 12) as u32)
            }
            ("FloorI" | "CeilingI" | "RoundI", [fixed]) => {
                let offset = match name {
                    "CeilingI" => 4095,
                    "RoundI" => 2048,
                    _ => 0,
                };
                Ok(engine_math::to_int((*fixed as i32).wrapping_add(offset)) as u32)
            }
            ("Color", [r, g, b]) => Ok(u32::from_be_bytes([
                255,
                color_channel(*r),
                color_channel(*g),
                color_channel(*b),
            ])),
            ("ColorWithAlpha", [r, g, b, a]) => Ok(u32::from_be_bytes([
                color_channel(*a),
                color_channel(*r),
                color_channel(*g),
                color_channel(*b),
            ])),
            ("RandomInt", [minimum, maximum]) => Ok(galaxy_natives::random_int(
                &mut self.streams,
                self.random,
                *minimum as i32,
                *maximum as i32,
            ) as u32),
            ("RandomFixed", [minimum, maximum]) => Ok(self.streams[GALAXY_STREAM].random_fixed(
                self.random,
                *minimum as i32,
                *maximum as i32,
            ) as u32),
            ("PlayerGroupEmpty", []) => objects.create(Object::PlayerGroup(0)),
            ("PlayerGroupAll", []) => objects.create(Object::PlayerGroup(u16::MAX)),
            ("PlayerGroupActive", []) => {
                let mask = (0u8..16)
                    .filter(|&player| self.player_status(player) == 1)
                    .fold(0, |mask, player| mask | (1 << player));
                objects.create(Object::PlayerGroup(mask))
            }
            ("PlayerGroupCopy", [group]) => {
                let Some(Object::PlayerGroup(mask)) = objects.get(*group) else {
                    return Ok(0);
                };
                objects.create(Object::PlayerGroup(*mask))
            }
            ("PlayerGroupClear", [group]) => {
                if let Some(Object::PlayerGroup(mask)) = objects.get_mut(*group) {
                    *mask = 0;
                }
                Ok(0)
            }
            ("GameAttributePlayersForTeam", [team]) => {
                let mask = team
                    .checked_sub(1)
                    .and_then(|n| self.startup.lobby_teams.get(n as usize))
                    .copied()
                    .unwrap_or_default();
                objects.create(Object::PlayerGroup(mask))
            }
            ("GameAttributeGameValue", [attribute]) => {
                let id = objects.string(*attribute)?;
                let Some(attributes) = self.startup.attributes.as_ref() else {
                    return Err(super::game_attribute::missing_replay_attributes_error(id));
                };
                match super::game_attribute::lookup_game_value(attributes, id)? {
                    None => Ok(0),
                    Some(text) if text.is_empty() => Ok(1),
                    Some(text) => objects.create(Object::String(text)),
                }
            }
            ("PlayerType", [player]) => Ok(self
                .startup
                .player_type
                .get(*player as usize)
                .copied()
                .map_or(0, u32::from)),
            ("PlayerDifficulty", [player @ 0..=15]) => self.startup.lobby_difficulty
                [*player as usize]
                .ok_or_else(|| format!("player {player} has no lobby difficulty")),
            // 0x20bedf0 returns bit 14 in the player flags from the lobby slot.
            ("PlayerHasActiveBoost", [player @ 0..=15]) => self.startup.lobby_boost[*player as usize]
                .map(u32::from).ok_or_else(|| format!("0x20bedf0: no boost flag for player {player}")),
            ("PlayerHeroMasteryTier", [player @ 0..=15, hero]) => {
                let hero = objects.string(*hero)?;
                let tiers = &self.startup.lobby_mastery[*player as usize];
                if tiers.is_empty()
                    || self.startup.script_catalog.contains("hero", hero) != Some(true)
                {
                    return Ok(0);
                }
                let attribute = self
                    .startup
                    .script_catalog
                    .get("hero", hero, "AttributeId")?;
                Ok(tiers.get(attribute).copied().unwrap_or_default())
            }
            ("PlayerHasReward", [player @ 0..=15, reward]) => {
                let reward = objects.string(*reward)?;
                let owned = self.startup.lobby_rewards[*player as usize]
                    .contains(&catalog_text_hash(reward.as_bytes()));
                if !owned || self.startup.script_catalog.contains("reward", reward) != Some(true) {
                    return Ok(0);
                }
                if self
                    .startup
                    .script_catalog
                    .get("reward", reward, "Race")
                    .is_ok_and(|race| !race.is_empty())
                {
                    return Err(format!("reward {reward} needs the player's resolved race"));
                }
                Ok(1)
            }
            ("PlayerSetAllowAIControl" | "PlayerSetUnderAIControl", [player @ 0..=15, enabled]) => {
                let mask = player_mask(*player)?;
                let states = if name == "PlayerSetAllowAIControl" {
                    &mut self.player_allow_ai
                } else {
                    &mut self.players_under_ai
                };
                *states = (*states & !mask) | if *enabled != 0 { mask } else { 0 };
                Ok(0)
            }
            ("PlayerAIControlAllowed" | "PlayerIsUnderAIControl", [player @ 0..=15]) => {
                let states = if name == "PlayerAIControlAllowed" {
                    self.player_allow_ai
                } else {
                    self.players_under_ai
                };
                Ok(u32::from(states & player_mask(*player)? != 0))
            }
            ("AIAddTeamRepresentative", [player @ 0..=15, unit]) => {
                // 0x1cf9a80 -> 0x1ce3c10: update the player's entry, or append a new one.
                if *unit == 0 || self.units.get(*unit).is_some() {
                    match self
                        .ai_team_representatives
                        .iter_mut()
                        .find(|(entry, _)| entry == player)
                    {
                        Some(entry) => entry.1 = *unit,
                        None => self.ai_team_representatives.push((*player, *unit)),
                    }
                }
                Ok(0)
            }
            // 0x1cfb2d0 -> 0x1ce39c0. This enabled mask is distinct from
            // PlayerSetUnderAIControl. Only already registered units get +0x218.
            // 0x1cfdd20 sets the AI manager byte at 0x3b76c38.
            ("AISetFollowPingDisabled", [disabled]) => {
                self.ai_follow_ping_disabled(*disabled != 0);
                Ok(0)
            }
            ("AINotifyGameStarted", []) => {
                self.ai_game_started = true;
                Ok(0)
            }
            ("AIDisableForPlayer", [player @ 0..=15]) => {
                self.ai_difficulty[*player as usize] = None;
                self.ai_record(*player, None);
                for &tag in &self.ai_player_units {
                    if self.units.get(tag).is_some_and(|u| u.owner == *player as u8) {
                        // 0x1ce38c0 -> 0x1cf44e0 -> 0x1cf0990.
                        if self.ai_controllers.remove(&tag).is_some() {
                            self.units.unregister_ai_tree(tag);
                        }
                        self.ai_state.remove(&tag);
                    }
                }
                Ok(0)
            }
            ("AIEnableForPlayer", [player @ 0..=15, difficulty]) => {
                // CGame.AIDifficultySettings spans 0x380 bytes, stride 0x40.
                if *difficulty >= 0x380 / 0x40 {
                    return Err(format!("CGame.AIDifficultySettings[{difficulty}] out of range"));
                }
                self.ai_difficulty[*player as usize] = Some(*difficulty);
                self.ai_record(*player, Some(*difficulty));
                for tag in &self.ai_player_units {
                    let Some(unit) = self.units.get(*tag) else { continue };
                    if u32::from(unit.owner) != *player || self.ai_controllers.contains_key(tag) {
                        continue;
                    }
                    let catalog = &self.startup.script_catalog;
                    let tree = catalog.get("unit", &unit.unit_type, "AIThinkTree")
                        .or_else(|e| catalog.catalog_default("unit", &unit.unit_type, "AIThinkTree").ok_or(e))?;
                    let key = tree.to_ascii_lowercase().replace('\\', "/");
                    if !key.is_empty() && !self.ai_programs.contains_key(&key) {
                        let program = super::ai_tree::Tree::load(self.startup, &key)
                            .map_err(|e| format!("0x1cf0320: {e}"))?;
                        self.ai_programs.insert(key.clone(), program);
                    }
                    // 0x1ce39c0 -> 0x1cf4410: the controller's instance, period 0.
                    self.units.register_ai_tree(*tag, key.clone(), 0);
                    self.ai_controllers.insert(*tag, key);
                }
                Ok(0)
            }
            // 0x1d01fb0: a live unit whose type has an AIThinkTree loses its instance (0x1cf18c0, 0x1cf0990) and
            // gets a new one at the end with period 4 (0x1cf0320).
            ("UnitCreateAIThinkTree", [tag]) => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let path = unit_ai_tree(self.startup, &unit.unit_type.clone())?;
                if !path.is_empty() {
                    self.units.unregister_ai_tree(*tag);
                    self.unit_ai.remove(tag);
                    self.units.register_ai_tree(*tag, path, 4);
                }
                Ok(0)
            }
            // 0x1d020d0 / 0x1d02120: by the tag, without a unit lookup.
            ("UnitDestroyAIThinkTree", [tag]) => {
                self.units.unregister_ai_tree(*tag);
                self.unit_ai.remove(tag);
                Ok(0)
            }
            ("UnitHasAIThinkTree", [tag]) => Ok(u32::from(self.units.ai_trees.iter().any(|slot| slot.tag == *tag))),
            ("AIAddPlayerUnit" | "AIRemovePlayerUnit", [tag]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let (owner, add) = (unit.owner, name == "AIAddPlayerUnit");
                self.ai_player_unit(*tag, add);
                let unit = self.units.get(*tag).filter(|u| u.owner == owner).ok_or("AI player unit")?;
                if self.players_under_ai & (1 << unit.owner) != 0 || self.ai_difficulty[usize::from(unit.owner)].is_some() {
                    return Err("unit needs live AI control allocation".into());
                }
                // 0x1ce3b60 appends once, including human-controlled units.
                // 0x1ce5080 fills a vacated position with the last entry.
                let index = self.ai_player_units.iter().position(|unit| unit == tag);
                match (name, index) {
                    ("AIAddPlayerUnit", None) => self.ai_player_units.push(*tag),
                    ("AIRemovePlayerUnit", Some(index)) => {
                        if self.ai_controllers.remove(tag).is_some() {
                            self.units.unregister_ai_tree(*tag);
                        }
                        self.ai_state.remove(tag);
                        self.ai_player_units.swap_remove(index);
                    }
                    _ => {}
                }
                Ok(0)
            }
            // `AddUnitOfInterest` `0x20cb3f0` / `AddPointOfInterest` `0x20cb0e0` (unit or point, radius, duration,
            // goal, goal team, index). A dead unit or a non-point handle only reports a script error. The goal
            // string must name a Goal catalog record (`0x5dfaa0`, `0x5f1690`) and the team be at most 2. The key
            // (`0x20cafc0`: unit id or 0, point, goal link, team) is skipped when `0x1cee7a0` finds an equal one
            // (`0x1d51ce0`: same team, goal and unit id; the point too when the id is 0 or -1); otherwise
            // `0x1cee700` appends the entry (`0x1d51d40`: radius, duration, index; the start and expiry times come
            // from the AI clock `0x1ce5d50` and are not modelled).
            ("AddUnitOfInterest" | "AddPointOfInterest", [target, radius, duration, goal, team, index]) => {
                let (unit, point) = if name == "AddUnitOfInterest" {
                    match self.units.get(*target) {
                        Some(entity) => (*target, [entity.position[0], entity.position[1]]),
                        None => return Ok(0),
                    }
                } else {
                    match objects.get(*target) {
                        Some(Object::Point([x, y]))
                        | Some(Object::PointWithFacing { position: [x, y, _], .. }) => (0, [*x, *y]),
                        _ => return Ok(0),
                    }
                };
                let goal = objects.string(*goal)?.to_owned();
                match self.startup.script_catalog.contains("goal", &goal) {
                    None => return Err("point of interest needs the Goal catalog".into()),
                    Some(false) => return Ok(0),
                    Some(true) if *team > 2 => return Ok(0),
                    Some(true) => {}
                }
                let same = |entry: &AiInterest| {
                    entry.team == *team
                        && entry.goal == goal
                        && entry.unit == unit
                        && (unit.wrapping_add(1) & !1 != 0 || entry.point == point)
                };
                if !self.ai_interests.iter().any(same) {
                    self.ai_interests.push(AiInterest {
                        unit,
                        point,
                        goal,
                        team: *team,
                        radius: *radius as i32,
                        duration: *duration as i32,
                        index: *index,
                    });
                }
                Ok(0)
            }
            // `UnitSetState` `0x2057870`: a dead unit, or a state outside the switch (8..=35 without 13..=15, 22, 23,
            // 27, 28), does nothing. StatusBar (19) only builds an actor message (`0x1b79570`, type 0x1d5) and sends
            // it to the unit's actor (`0x9b44b0`: unit `+0x210`) - presentation. The other states change unit flags
            // through their own setters (jump table `0x2057b58`), not ported yet.
            ("UnitSetState", [unit, state, _]) => {
                if self.units.get(*unit).is_none()
                    || !matches!(*state, 8..=12 | 16..=21 | 24..=26 | 29..=35)
                    || *state == 19
                {
                    return Ok(0);
                }
                let target = UNIT_SET_STATE_TARGETS[(*state - 8) as usize];
                Err(format!("unit state {state} needs its setter port (case 0x{target:x})"))
            }
            ("AITrackUnitDanger", [unit]) => {
                if self.units.get(*unit).is_some() && !self.ai_danger_units.contains(unit) {
                    self.ai_danger_units.push(*unit);
                }
                Ok(0)
            }
            ("AILaneUnitCreated", [lane, unit, kind @ 0..=6]) => {
                if self.units.get(*unit).is_some() {
                    self.ai_lane_unit(*lane, *unit, *kind);
                }
                let Some(entity) = self.units.get(*unit) else {
                    return Ok(0);
                };
                if *kind == 6 {
                    self.ai_lane_cores.insert(entity.owner, *unit);
                } else if let Some(lane) = self.lanes.get_mut(lane) {
                    if !lane.units.iter().any(|&(tag, _)| tag == *unit) {
                        lane.units.push((*unit, *kind));
                    }
                }
                Ok(0)
            }
            ("GameAreHeroDuplicatesAllowed", []) => self
                .startup
                .lobby_hero_duplicates
                .map(u32::from)
                .ok_or_else(|| "lobby hero-duplicates rule unavailable".into()),
            (name, [player @ 0..=15]) if loadout_field(name, "Player").is_some() => {
                let field = loadout_field(name, "Player").unwrap();
                let value = &self.player_loadouts[*player as usize][field];
                if value.is_empty() {
                    Ok(1)
                } else {
                    objects.create(Object::String(value.clone()))
                }
            }
            (name, [player @ 0..=15, value]) if loadout_field(name, "PlayerSet").is_some() => {
                let field = loadout_field(name, "PlayerSet").unwrap();
                self.player_loadouts[*player as usize][field] = objects.string(*value)?.to_owned();
                Ok(0)
            }
            ("PlayerSetHeroUnit", [player @ 0..=15, unit]) => {
                if *unit == 0 || self.units.get(*unit).is_some() {
                    self.player_hero_units[*player as usize] = *unit;
                }
                Ok(0)
            }
            ("PlayerHandle", [player @ 0..=15]) => {
                match &self.startup.player_handles[*player as usize] {
                    Some(handle) if !handle.is_empty() => {
                        objects.create(Object::String(handle.clone()))
                    }
                    _ => Ok(1), // Galaxy's immutable empty string.
                }
            }
            ("PlayerStatus", [player @ 0..=15]) => Ok(self.player_status(*player as u8)),
            ("PlayerStatus", [_]) => Ok(0),
            ("PlayerScoreValueGetAsFixed" | "PlayerScoreValueGetAsInt", [player @ 0..=15, score]) => {
                let id = objects.string(*score)?;
                let catalog = &self.startup.script_catalog;
                if id.is_empty() || catalog.contains("scorevalue", id) == Some(false) {
                    return Ok(0);
                }
                let field = |key| catalog.get("scorevalue", id, key);
                let source = match catalog.record_class("scorevalue", id)? {
                    "CScoreValueCustom" => id,
                    "CScoreValueSnapshot" if matches!(field("Collapse")?, "Delta" | "3") => field("ScoreToObserve")?,
                    class => return Err(format!("{name}: unsupported score {class} {id}")),
                };
                if catalog.record_class("scorevalue", source)? != "CScoreValueCustom" {
                    return Err(format!("{name}: unsupported snapshot source {source}"));
                }
                let empty = ScoreHistory::default();
                let history = self.custom_scores.get(&(*player, source.to_owned())).unwrap_or(&empty);
                let raw = if source == id {
                    history.at(self.game_time)
                } else {
                    let number = |key| field(key)?.parse::<i32>().map_err(|_| format!("invalid {id}.{key}"));
                    history.delta(self.game_time, number("SampleIntervalInSeconds")?, number("SampleCount")?)?
                };
                let fixed = name == "PlayerScoreValueGetAsFixed";
                match catalog.get("scorevalue", source, "Type")? {
                    "Fixed" | "1" => Ok(if fixed { raw } else { (raw as i32 >> 12) as u32 }),
                    "Integer" | "0" => Ok(if fixed { raw << 12 } else { raw }),
                    kind => Err(format!("{name}: unsupported score type {kind}")),
                }
            }
            // 0x20c12c0. Keep Galaxy fixed values in their native 20.12 representation.
            ("PlayerScoreValueSetFromFixed" | "PlayerScoreValueSetFromInt", [player @ 0..=15, score, value]) => {
                let id = objects.string(*score)?;
                let catalog = &self.startup.script_catalog;
                if id.is_empty() || catalog.contains("scorevalue", id) == Some(false) {
                    return Ok(0);
                }
                let (class, _) = catalog.record_layers("scorevalue", id)?;
                let kind = catalog.get("scorevalue", id, "Type")?;
                let direct = match name {
                    "PlayerScoreValueSetFromFixed" => matches!(kind, "Fixed" | "1"),
                    _ => matches!(kind, "Integer" | "0"),
                };
                if class != "CScoreValueCustom" || !direct {
                    return Err(format!("{name}: unsupported conversion to {class} {id} ({kind})"));
                }
                self.custom_scores.entry((*player, id.to_owned())).or_default().set(self.game_time, *value);
                Ok(0)
            }
            // 0x20be420 over the record 0x9d4d50(player, 0): 0 (Handicap) is 100.0; 3 / 4 (DamageDealtTime /
            // DamageTakenTime) are the record's +0x34 / +0x38 game loop << 8. The constructor 0x9da950 leaves both
            // at the allocation's 0 (all 16 records hold 0 on loops 2-83, `.codex-local/sim-host/xray/pl82.xray.jsonl`)
            // and only damage writes them, which this world never deals (every damage path refuses). 1 / 2 read
            // 0x20c0300 (+0x1d8 / +0x1dc and the global mask 0x3635118 / 0x3635168), 5 is +0x198, the rest 0.
            ("PlayerGetPropertyFixed", [0..=15, 0]) => Ok(0x64000),
            ("PlayerGetPropertyFixed", [player @ 0..=15, which @ (3 | 4)]) => {
                Ok((self.units.damage_times[*player as usize][*which as usize - 3] << 8) as u32)
            }
            ("PlayerGetPropertyFixed", [player, property]) => Err(format!(
                "PlayerGetPropertyFixed({player}, {property}): 0x20c0300, +0x198 and the out-of-range error path of 0x20be420 are not ported"
            )),
            ("PlayerSetAlliance", [source @ 0..=15, kind @ 0..=8, target @ 0..=15, enabled]) => {
                self.alliances
                    .insert((*source, *kind, *target), *enabled != 0);
                Ok(0)
            }
            ("PlayerSetColorIndex", [player @ 0..=15, color @ 0..=255, existing]) => {
                self.player_colors[*player as usize] = Some(*color as u8);
                if *existing != 0 {
                    self.units.set_player_color(*player as u8, *color as u8);
                }
                Ok(0)
            }
            ("PlayerGetColorIndex", [player @ 0..=15]) => self.player_colors[*player as usize]
                .map(u32::from)
                .ok_or_else(|| format!("player {player} needs the lobby color accessor")),
            // 0x20bdba0: bit `target` of [0x35a1c50 + (kind * 16 + source) * 4].
            ("PlayerGetAlliance", [source @ 0..=15, kind @ 0..=8, target @ 0..=15]) => {
                Ok(self.view().alliance_mask(*kind, *source) >> target & 1)
            }
            ("PlayerGroupCount", [group]) => {
                let Some(Object::PlayerGroup(mask)) = objects.get(*group) else {
                    return Err("native needs a player group".into());
                };
                Ok(mask.count_ones())
            }
            ("PlayerGroupPlayer", [group, index]) => {
                let Some(Object::PlayerGroup(mask)) = objects.get(*group) else {
                    return Ok(u32::MAX);
                };
                Ok(index
                    .checked_sub(1)
                    .and_then(|index| {
                        (0..16)
                            .filter(|player| mask & (1 << player) != 0)
                            .nth(index as usize)
                    })
                    .unwrap_or(u32::MAX))
            }
            ("PlayerGroupNextPlayer", [group, previous]) => {
                let Some(Object::PlayerGroup(mask)) = objects.get(*group) else {
                    return Err("PlayerGroupNextPlayer needs a player group".into());
                };
                let bits =
                    u32::from(*mask) & (u32::MAX << (i64::from(*previous as i32) + 1).clamp(0, 16));
                Ok(if bits == 0 {
                    u32::MAX
                } else {
                    bits.trailing_zeros()
                })
            }
            ("PlayerGroupMuting", [1, player, reverse]) if *player < 16 => {
                let bit = player_mask(*player)?;
                let mask = if *reverse == 0 {
                    self.muted_pings[*player as usize]
                } else {
                    self.muted_pings.iter().enumerate().fold(0, |mask, (i, muted)| {
                        if muted & bit != 0 { mask | (1 << i) } else { mask }
                    })
                };
                objects.create(Object::PlayerGroup(mask))
            }
            ("PlayerGroupMath", [a, b, operation]) => {
                let (Some(Object::PlayerGroup(a)), Some(Object::PlayerGroup(b))) =
                    (objects.get(*a), objects.get(*b)) else {
                    return Err("PlayerGroupMath needs two groups".into());
                };
                let result = match operation {
                    0 => a & b,
                    1 => !(a & b),
                    2 => a | b,
                    3 => a ^ b,
                    4 => !(a | b),
                    5 => a & !b,
                    _ => return Err(format!("unknown player group operation {operation}")),
                };
                objects.create(Object::PlayerGroup(result))
            }
            ("PlayerGroupSingle", [player]) => {
                objects.create(Object::PlayerGroup(player_mask(*player)?))
            }
            ("PlayerGroupAdd" | "PlayerGroupRemove" | "PlayerGroupHasPlayer", [group, player]) => {
                let bit = player_mask(*player)?;
                let Some(Object::PlayerGroup(mask)) = objects.get_mut(*group) else {
                    return Err("native needs a player group".into());
                };
                match name {
                    "PlayerGroupAdd" => {
                        *mask |= bit;
                        Ok(0)
                    }
                    "PlayerGroupRemove" => {
                        *mask &= !bit;
                        Ok(0)
                    }
                    _ => Ok(u32::from(*mask & bit != 0)),
                }
            }
            ("Point", [x, y]) => objects.create(Object::Point([*x as i32, *y as i32])),
            ("PointPathingPassable", [point]) => {
                let Some([x, y, _]) = objects.point_position(*point) else { return Ok(0) };
                if self.motion.is_none() {
                    self.motion = Some(super::unit_motion::Motion::new(self.startup)?);
                    self.pathing = self.motion.as_ref().map(|motion| motion.pathing());
                }
                Ok(u32::from(self.motion.as_mut().unwrap().pathing_passable((x, y))))
            }
            ("CameraGetTarget", [player]) => {
                let Some(start) = self.startup.player_start_ids.get(*player as usize) else {
                    return Ok(0);
                };
                // 0x9da950 initializes the target at the origin. Before
                // MapInit, 0x986bf9 replaces it with the player's authored start.
                let position = self
                    .presentation
                    .camera_target(*player, objects)
                    .unwrap_or_else(|| {
                        let [x, y, _] = start
                            .and_then(|id| self.startup.points.get(&u64::from(id)))
                            .map_or([0; 3], |point| point.position);
                        [x, y]
                    });
                objects.create(Object::Point(position))
            }
            ("PlayerStartLocation", [player @ 0..=15]) => {
                let id = self.startup.player_start_ids[*player as usize]
                    .ok_or_else(|| format!("player {player} needs start-location assignment"))?;
                // [wave 11, 2026-12-08] 0x20c4320: a new point on every call (0xa306e0), not the map point's
                // handle: 0xa4bd40 copies the player's start location (table [0x3602ab0] stride 0x18: +4 xy,
                // +0xc facing), and the object stores xy at +0x14 and the facing at +0x1c.
                let point = self
                    .startup
                    .points
                    .get(&u64::from(id))
                    .ok_or_else(|| format!("player {player} start location {id} is not a map point"))?;
                objects.create(Object::PointWithFacing { position: point.position, facing: point.facing })
            }
            ("PlayerName", [player @ 0..=15]) => {
                let name = self.startup.player_names[*player as usize]
                    .as_ref()
                    .ok_or_else(|| format!("player {player} needs a replay display name"))?;
                objects.create(Object::TextLiteral(name.clone()))
            }
            ("PointFromId", [id]) => {
                if let Some(&handle) = self.map_points.get(id) {
                    return Ok(handle);
                }
                let Some(point) = self.startup.points.get(&u64::from(*id)) else {
                    return Ok(0);
                };
                let handle = objects.create_map_object(Object::PointWithFacing {
                    position: point.position,
                    facing: point.facing,
                })?;
                self.map_points.insert(*id, handle);
                Ok(handle)
            }
            ("RegionFromId", [id]) => {
                if let Some(&handle) = self.map_regions.get(id) {
                    return Ok(handle);
                }
                if !self.startup.regions.contains_key(id) {
                    return Ok(0);
                }
                let handle = objects.create_map_object(Object::MapRegion(*id))?;
                self.map_regions.insert(*id, handle);
                Ok(handle)
            }
            ("UnitFromId", [id]) => Ok(self.map_units.get(&u64::from(*id)).copied().unwrap_or(0)),
            // 0x20553c0 copies the unit value into a fresh reference (no acquire).
            ("UnitRefFromUnit", [unit]) => objects.create(Object::UnitRefUnit(*unit)),
            ("UnitRefFromVariable", [variable]) => {
                // The event evaluates the named expression when it consumes the reference.
                objects.create(Object::UnitRefVariable(
                    objects.string(*variable)?.to_owned(),
                ))
            }
            ("UnitFilterMatch", [tag, player, filter]) if *player < 16 => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let Some(Object::UnitFilter(bits)) = objects.get(*filter) else {
                    return Err("UnitFilterMatch needs a filter".into());
                };
                let [required, high, excluded, excluded_high] = *bits;
                let view = self.view();
                if required & excluded != 0 || high & excluded_high != 0
                    || view.filter_owners(u64::from(excluded), *player) & (1 << unit.owner) == 0
                {
                    return Ok(0);
                }
                let visible = 1 << 31;
                if (required | excluded) & visible != 0
                    && view.unit_visible_to(unit, *player)? != (required & visible != 0)
                {
                    return Ok(0);
                }
                let rest = [required & !visible, high, excluded & !(visible | 0x1e), excluded_high];
                self.matches_filter(unit, rest).map(u32::from)
            }
            ("UnitFilter", [required, required_high, excluded, excluded_high]) => {
                objects.create(Object::UnitFilter([
                    *required,
                    *required_high,
                    *excluded,
                    *excluded_high,
                ]))
            }
            ("UnitGroupAddUnitGroup" | "UnitGroupRemoveUnitGroup", [destination, source]) => {
                let Some(Object::UnitGroup(source)) = objects.get(*source) else {
                    return Ok(0);
                };
                let source = source.clone();
                let Some(Object::UnitGroup(destination)) = objects.get_mut(*destination) else {
                    return Ok(0);
                };
                if name == "UnitGroupAddUnitGroup" {
                    for unit in source {
                        if self.units.get(unit).is_some() && !destination.contains(&unit) {
                            destination.push(unit);
                        }
                    }
                } else {
                    destination.retain(|unit| !source.contains(unit));
                }
                Ok(0)
            }
            ("UnitGroupCopy", [group]) => {
                let Some(Object::UnitGroup(units)) = objects.get(*group) else {
                    return Ok(0);
                };
                objects.create(Object::UnitGroup(units.clone()))
            }
            ("UnitGroupClear", [group]) => {
                if let Some(Object::UnitGroup(units)) = objects.get_mut(*group) {
                    units.clear();
                }
                Ok(0)
            }
            ("UnitGroupHasUnit", [group, unit]) => Ok(u32::from(
                matches!(objects.get(*group), Some(Object::UnitGroup(units)) if units.contains(unit)),
            )),
            ("UnitGroupSelected", [player]) if *player < 16 => {
                let tags = if let Some(user) = self.first_player_user(*player as u8) {
                    let live = &self.user_selection[user];
                    let ordered = &self.selection_banks.users[user].tags;
                    if !live.iter().all(|tag| ordered.contains(tag)) {
                        return Err("selection order for incremental edits is unavailable".into());
                    }
                    ordered.iter().copied().filter(|tag| live.contains(tag)).collect()
                } else {
                    let selected = &self.player_selection[*player as usize];
                    if selected.len() > 1 {
                        return Err("player bank selection order is unavailable".into());
                    }
                    selected.iter().copied().collect()
                };
                objects.create(Object::UnitGroup(tags))
            }
            ("UnitGroupEmpty", []) => objects.create(Object::UnitGroup(Vec::new())),
            ("UnitGroup", _) => self.unit_group(args, objects),
            ("UnitGroupSearch", _) => self.unit_group_search(args, objects),
            ("UnitGroupAlliance", [player, alliance, region, filter, count]) => {
                let Some(area) = self.region(*region, objects) else {
                    // 0x20c590c: without a region the unit list is walked instead (not ported).
                    return Err("UnitGroupAlliance without a region needs the unit list walk 0x20c590c".into());
                };
                let filter = match objects.get(*filter) {
                    Some(Object::UnitFilter([lo, hi, excluded_lo, excluded_hi])) => (
                        u64::from(*lo) | (u64::from(*hi) << 32),
                        u64::from(*excluded_lo) | (u64::from(*excluded_hi) << 32),
                    ),
                    _ => (0, 0),
                };
                let map_size = [
                    (self.startup.map.width as i32) << 12,
                    (self.startup.map.height as i32) << 12,
                ];
                let group =
                    self.view().region_units(&self.units, &area, filter, *alliance, *player, *count, map_size)?;
                if std::env::var_os("TANK_TRACE_REGIONS").is_some() {
                    let types: Vec<_> = group.iter().map(|t| (format!("{t:#x}"), self.units.get(*t).map(|u| (u.unit_type.clone(), u.owner, u.position)))).collect();
                    eprintln!("UnitGroupAlliance p{player} a{alliance} filter {filter:x?} -> {types:?}");
                }
                objects.create(Object::UnitGroup(group))
            }
            ("UnitGroupCount", [group, mode]) => {
                if *group == 0 {
                    return Ok(0);
                }
                let Some(Object::UnitGroup(units)) = objects.get(*group) else {
                    return Err("native needs a unit group".into());
                };
                let count = match mode {
                    0 => units.len(),
                    1 | 2 => units
                        .iter()
                        .filter_map(|&tag| self.units.get(tag))
                        .filter(|unit| unit.is_alive() == (*mode == 1))
                        .count(),
                    _ => 0,
                };
                Ok(count as u32)
            }
            ("UnitGroupUnit" | "UnitGroupUnitFromEnd", [group, index]) => {
                if *group == 0 {
                    return Ok(0);
                }
                let Some(Object::UnitGroup(units)) = objects.get(*group) else {
                    return Err("native needs a unit group".into());
                };
                let index = if name == "UnitGroupUnitFromEnd" {
                    (*index != 0)
                        .then(|| units.len().checked_sub(*index as usize))
                        .flatten()
                } else {
                    index.checked_sub(1).map(|index| index as usize)
                };
                Ok(index
                    .and_then(|index| units.get(index))
                    .copied()
                    .unwrap_or(0))
            }
            ("UnitGroupAdd" | "UnitGroupRemove", [group, unit]) => {
                let Some(Object::UnitGroup(units)) = objects.get_mut(*group) else {
                    return Err("native needs a unit group".into());
                };
                if name == "UnitGroupAdd" {
                    if self.units.get(*unit).is_some() && !units.contains(unit) {
                        units.push(*unit);
                    }
                } else {
                    units.retain(|tag| tag != unit);
                }
                Ok(0)
            }
            (name, [global, key, value]) if data_kind(name, "DataTableSet").is_some() => {
                let key = objects.string(*key)?.to_owned();
                // 0x208bb80: global -> 0x9fb030; else the thread record's table (0xa8e730), or 0x9fb0a0 without one.
                let scope = self.data_scope(thread, *global != 0);
                let (kind, managed) = data_kind(name, "DataTableSet").unwrap();
                // 0xbf8e30: the new value's reference first, then the replaced entry's (its +0x10).
                if managed {
                    objects.retain(*value)?;
                }
                let entry = super::data_table::Entry { kind, value: *value };
                if let Some(old) = self.data.entry(scope).or_default().set(&key, entry) {
                    if data_managed(old.kind) {
                        objects.release(old.value);
                    }
                }
                Ok(0)
            }
            (name, [global, key]) if data_kind(name, "DataTableGet").is_some() => {
                let key = objects.string(*key)?.to_owned();
                // 0x208b5f0: with global = false, the current generic event's table when it holds the key
                // (0x208c700), else as for a set.
                let event = self.thread_event.get(&thread).map(|&event| DATA_EVENT | event);
                let scope = match event {
                    Some(event) if *global == 0 && self.data_has_key(event, &key) => event,
                    _ => self.data_scope(thread, *global != 0),
                };
                // A value of another type reads as 0 (0x208b6c5).
                let kind = data_kind(name, "DataTableGet").unwrap().0;
                Ok(self
                    .data
                    .get(&scope)
                    .and_then(|table| table.get(&key))
                    .filter(|entry| entry.kind == kind)
                    .map_or(0, |entry| entry.value))
            }
            ("PlayerSetDeathTimer", [player @ 0..=15, timer]) => {
                if *timer != 0 && !matches!(objects.get(*timer), Some(Object::Timer(_))) {
                    return Err("PlayerSetDeathTimer needs a Galaxy timer".into());
                }
                objects.retain(*timer)?;
                objects.release(std::mem::replace(
                    &mut self.death_timers[*player as usize],
                    *timer,
                ));
                Ok(0)
            }
            ("AILaneWaypointClearAll", []) => {
                self.lanes.clear();
                self.ai_waypoints_clear();
                self.lane_calc = LaneClosestData::default();
                Ok(0)
            }
            ("AILaneWaypointCalcClosestDataForLane", [lane, point]) => {
                self.lane_calc = LaneClosestData::default();
                if *lane == 0 {
                    return Ok(0);
                }
                let Some(lane_data) = self.lanes.get(lane) else {
                    // 0x1cfcab0 checks `lane - 1` against the lane table count (`0x3b760d0`); `AILaneWaypointAdd`
                    // grows that table through 0x1d38960, so a lane below an added one may exist without
                    // waypoints (stored point, `0x7fffffff`). This map only holds lanes that were named.
                    if self.lanes.range(*lane..).next().is_some() {
                        return Err(format!(
                            "AILaneWaypointCalcClosestDataForLane lane {lane} below an added lane needs 0x1d38960 lane table growth"
                        ));
                    }
                    return Ok(0);
                };
                let Some([px, py, _]) = objects.point_position(*point) else {
                    return Ok(0);
                };
                let mut calc = calc_closest_lane_data(&lane_data.waypoints, [px, py]);
                calc.lane = lane.saturating_sub(1);
                calc.query = [px, py];
                self.lane_calc = calc;
                Ok(0)
            }
            ("AILaneWaypointGetCalcDataClosestDist", []) => Ok(self.lane_calc.closest_dist as u32),
            ("AILaneWaypointGetCalcDataClosestPoint", []) => {
                objects.create(Object::Point(self.lane_calc.closest_point))
            }
            ("AILaneWaypointGetCalcDataClosestWaypointIndex", []) => {
                Ok(self.lane_calc.closest_index + 1)
            }
            ("AILaneWaypointGetCalcDataSecondWaypointIndex", []) => {
                Ok(self.lane_calc.secondary_index + 1)
            }
            ("AILaneWaypointAdd", [lane, point]) => {
                let [x, y, _] = objects
                    .point_position(*point)
                    .ok_or("lane waypoint needs a live point")?;
                self.lanes.entry(*lane).or_default().waypoints.push([x, y]);
                self.ai_waypoint_add(*lane, [x, y]);
                Ok(0)
            }
            (
                "AILaneWaypointSetHeroMinChaosWaypointIndex"
                | "AILaneWaypointSetHeroMaxOrderWaypointIndex",
                [lane, index],
            ) => {
                let chaos = name == "AILaneWaypointSetHeroMinChaosWaypointIndex";
                self.ai_hero_waypoint(*lane, usize::from(!chaos), *index);
                let lane = self.lanes.entry(*lane).or_default();
                if name == "AILaneWaypointSetHeroMinChaosWaypointIndex" {
                    lane.hero_min_chaos = *index;
                } else {
                    lane.hero_max_order = *index;
                }
                Ok(0)
            }
            ("GameTimeOfDayPause" | "GameSetMissionTimePaused", [paused]) => {
                let bit = if name == "GameTimeOfDayPause" {
                    1
                } else {
                    1 << 11
                };
                self.clock_pause = (self.clock_pause & !bit) | if *paused == 0 { 0 } else { bit };
                Ok(0)
            }
            ("GameGetMissionTime", []) => Ok(self.mission_time as u32),
            ("GameIsMissionTimePaused", []) => Ok(u32::from(self.clock_pause & (1 << 11) != 0)),
            ("BankLoad", [asset, player @ 0..=15]) => {
                if self.startup.startup_bank_messages {
                    return Err("initial Galaxy banks need their replay messages decoded".into());
                }
                let name: String = objects
                    .string(*asset)?
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .collect();
                if name.is_empty() {
                    self.last_banks.remove(&thread);
                    return Ok(0);
                }
                let key = (*player, name);
                self.bank_loads.push(key.clone());
                let handle = if let Some(&id) = self.banks.get(&key) {
                    id
                } else {
                    let id = objects.create_map_object(Object::Bank)?;
                    self.banks.insert(key, id);
                    id
                };
                self.last_banks.insert(thread, handle);
                Ok(0)
            }
            ("BankLastCreated", []) => {
                Ok(self.last_banks.get(&thread).copied().unwrap_or_default())
            }
            ("BankKeyExists" | "BankValueGetAsInt" | "BankValueGetAsFlag", [id, section, key]) => {
                let key = (
                    *id,
                    objects.string(*section)?.to_owned(),
                    objects.string(*key)?.to_owned(),
                );
                let value = self.bank_values.get(&key);
                Ok(match name {
                    "BankKeyExists" => u32::from(value.is_some()),
                    "BankValueGetAsInt" => value
                        .filter(|(_, flag)| !flag)
                        .map_or(0, |(value, _)| *value as u32),
                    _ => value
                        .filter(|(_, flag)| *flag)
                        .map_or(0, |(value, _)| u32::from(*value != 0)),
                })
            }
            ("BankValueSetFromInt" | "BankValueSetFromFlag", [id, section, key, value]) => {
                if matches!(objects.get(*id), Some(Object::Bank)) {
                    let key = (
                        *id,
                        objects.string(*section)?.to_owned(),
                        objects.string(*key)?.to_owned(),
                    );
                    self.bank_values
                        .insert(key, (*value as i32, name == "BankValueSetFromFlag"));
                }
                Ok(0)
            }
            ("BankSave", [_]) => Ok(0),
            ("SetScoreTimer", [timer]) if matches!(objects.get(*timer), Some(Object::Timer(_))) => {
                objects.retain(*timer)?;
                objects.release(std::mem::replace(&mut self.score_timer, *timer));
                Ok(0)
            }
            ("UnitEventSetNullVariableInvalid", [flag]) => {
                self.null_unit_event_invalid = *flag != 0;
                Ok(0)
            }
            ("IntToString", [value]) => objects.create(Object::String((*value as i32).to_string())),
            ("StringFind", [haystack, needle, case]) => {
                let haystack = objects.string(*haystack)?;
                let needle = objects.string(*needle)?;
                let position = if *case != 0 {
                    haystack.find(needle)
                } else {
                    haystack
                        .to_ascii_lowercase()
                        .find(&needle.to_ascii_lowercase())
                };
                Ok(position.map_or(0, |offset| haystack[..offset].chars().count() as u32 + 1))
            }
            ("StringLength", [string]) => Ok(objects.string(*string)?.chars().count() as u32),
            ("StringCase", [string, upper]) => {
                let string = objects.string(*string)?;
                let string = if *upper == 0 {
                    string.to_lowercase()
                } else {
                    string.to_uppercase()
                };
                objects.create(Object::String(string))
            }
            ("StringSub", [string, start, end]) => {
                let substring = objects
                    .string(*string)?
                    .chars()
                    .skip((*start as i32).max(1) as usize - 1)
                    .take(
                        (i64::from(*end as i32) - i64::from((*start as i32).max(1)) + 1).max(0)
                            as usize,
                    )
                    .collect();
                objects.create(Object::String(substring))
            }
            ("StringToFixed", [string]) => Ok(hots_replay_core::catalog_value::parse_fixed(
                objects.string(*string)?.trim(),
            )
            .unwrap_or_default() as u32),
            ("DoodadFromId", [id]) => Ok(*id),
            ("FixedToString", [value, precision]) => objects.create(Object::String(
                galaxy_fixed_string(*value as i32, *precision as i32),
            )),
            ("FixedToText", [value, precision]) => objects.create(Object::FixedText {
                value: *value as i32,
                precision: *precision as i32,
            }),
            // 0x206ae60 creates a new text and passes the integer seconds
            // and format to 0x6cbd10. The argument stays owned by the caller.
            ("TextTimeFormat", [format, seconds]) => {
                let Some(Object::TextLiteral(template)) = objects.get(*format) else {
                    return Err("TextTimeFormat needs a literal format".into());
                };
                objects.create(Object::TextLiteral(format_clock_text(template, *seconds)?))
            }
            ("IntToText", [value]) => {
                objects.create(Object::TextLiteral((*value as i32).to_string()))
            }
            ("StringToText", [string]) => {
                objects.create(Object::TextLiteral(objects.string(*string)?.to_owned()))
            }
            ("StringExternal", [key]) => {
                objects.create(Object::ExternalText(objects.string(*key)?.to_owned()))
            }
            ("VoiceGetIntroQuestion" | "VoiceGetIntroResponse", [a @ 0..=15, b @ 0..=15]) => {
                let [question, response] = self.intro_voice(*a, *b)?;
                objects.create(Object::String(if name == "VoiceGetIntroQuestion" { question } else { response }))
            }
            ("SoundLink", [catalog, variant]) => objects.create(Object::SoundLink {
                catalog: objects.string(*catalog)?.to_owned(),
                variant: *variant as i32,
            }),
            ("SoundLinkNoIndex", [catalog]) => objects.create(Object::SoundLink {
                catalog: objects.string(*catalog)?.to_owned(),
                variant: -1,
            }),
            ("SoundLengthSync", [link]) => {
                let Some(Object::SoundLink { catalog, .. }) = objects.get(*link) else {
                    return Ok(0);
                };
                let Some(file) = self
                    .startup
                    .script_catalog
                    .get("sound", catalog, "AssetArray[0].File")
                    .ok()
                    .filter(|file| !file.is_empty())
                else {
                    return Ok(0);
                };
                // 0x9fd990 hashes the lowercased asset path with forward slashes.
                let path = file
                    .replace("##id##", catalog)
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                let length = match self
                    .startup
                    .startup_sound_lengths
                    .get(&catalog_text_hash(path.as_bytes()))
                {
                    Some(Some(length)) => *length,
                    Some(None) => {
                        return Err(format!("conflicting replay lengths for sound asset {path}"))
                    }
                    None => 0, // 0x20d3610 returns zero for an unreported length.
                };
                Ok(((u64::from(length) << 12) / 1000) as u32)
            }
            ("SoundPortraitModel", [link]) => {
                let Some(Object::SoundLink { catalog, .. }) = objects.get(*link) else {
                    return Ok(0);
                };
                match self
                    .startup
                    .script_catalog
                    .get("sound", catalog, "Portrait")
                {
                    Ok(model) if !model.is_empty() => {
                        objects.create(Object::String(model.replace("##id##", catalog)))
                    }
                    _ => Ok(0),
                }
            }
            ("SoundPlayForPlayer", [link, 0..=16, group, volume, _]) => {
                let players = Self::sound_players(*group, objects);
                self.play_sound(thread, *link, *volume as i32, players, objects)
            }
            ("SoundPlayAtPointForPlayer", [link, 0..=16, group, point, _, volume, _]) => {
                if objects.point_position(*point).is_none() {
                    self.presentation.set_last_sound(thread, None, objects)?;
                    return Ok(0);
                }
                let players = Self::sound_players(*group, objects);
                self.play_sound(thread, *link, *volume as i32, players, objects)
            }
            ("SoundPlayOnUnitForPlayer", [link, 0..=16, group, unit, _, volume, _]) => {
                if self.units.get(*unit).is_none() {
                    self.presentation.set_last_sound(thread, None, objects)?;
                    return Ok(0);
                }
                let players = Self::sound_players(*group, objects);
                self.play_sound(thread, *link, *volume as i32, players, objects)
            }
            ("SoundPlaySceneFile", [link, group, scene, cue]) => {
                objects.string(*scene)?;
                objects.string(*cue)?;
                // 0x20d44e0 calls 0x20d61c0(link, 16, group, 100%, 0): fixed 100% to 0xac65b0.
                let players = Self::sound_players(*group, objects);
                self.play_sound(thread, *link, 100 << 12, players, objects)
            }
            ("SoundPlaySceneForPlayer", [link, 0..=16, players, group, animation]) => {
                if !matches!(objects.get(*group), Some(Object::UnitGroup(_))) {
                    self.presentation.set_last_sound(thread, None, objects)?;
                    return Ok(0);
                }
                objects.string(*animation)?;
                // 0x20d478c passes fixed 100%; the scene then targets the live group.
                let players = Self::sound_players(*players, objects);
                self.play_sound(thread, *link, 100 << 12, players, objects)
            }
            ("SoundSetReverbForPlayers", [_, reverb, _, _, _]) => {
                // Its taken branches end at 0x6c8ec0 or 0x6c8f10. The rough
                // scan previously continued past its epilogue into SoundSetVolume.
                objects.string(*reverb)?;
                Ok(0)
            }
            ("SoundSetVolume", [handle, _]) => {
                if let Some(Object::SoundPlayback {
                    catalog,
                    stopped: false,
                    ..
                }) = objects.get(*handle)
                {
                    self.step_audio_random(catalog)?;
                }
                Ok(0)
            }
            ("SoundtrackPlay", [group, 0..=1, catalog, cue, _, _]) => {
                let catalog = objects.string(*catalog)?.to_owned();
                if !catalog.is_empty() && self.soundtrack_cue(&catalog, *cue)?.is_some() {
                    self.presentation.play_soundtrack(*group, objects)?;
                }
                Ok(0)
            }
            ("StatEventCreate", [event_name]) => {
                self.last_stat_ids.remove(&thread);
                let name = objects.string(*event_name)?.to_owned();
                if name.is_empty() {
                    return Ok(u32::MAX);
                }
                self.next_stat_id = self
                    .next_stat_id
                    .checked_add(1)
                    .ok_or("stat event IDs exhausted")?;
                let id = self.next_stat_id;
                self.stat_pending.insert(
                    id,
                    StatEvent {
                        name,
                        fields: BTreeMap::new(),
                    },
                );
                self.last_stat_ids.insert(thread, id);
                Ok(id)
            }
            ("StatEventLastCreated", []) => {
                Ok(self.last_stat_ids.get(&thread).copied().unwrap_or(0))
            }
            (
                "StatEventAddDataFixed" | "StatEventAddDataInt" | "StatEventAddDataString",
                [id, key, value],
            ) => {
                let Some(event) = self.stat_pending.get_mut(id) else {
                    return Ok(0);
                };
                let key = objects.string(*key)?.to_owned();
                if !key.is_empty() {
                    let (kind, value) = match name {
                        "StatEventAddDataFixed" => ("fixed", json!(*value as i32)),
                        "StatEventAddDataInt" => ("int", json!(*value as i32)),
                        _ => ("string", json!(objects.string(*value)?)),
                    };
                    event.fields.insert((kind, key), value);
                }
                Ok(0)
            }
            ("StatEventSend", [id]) => {
                if let Some(event) = self.stat_pending.remove(id) {
                    *self.stat_sent.entry(event.name).or_default() += 1;
                }
                Ok(0)
            }
            ("ActorScopeFromUnit", [unit]) => {
                let live = self.units.get(*unit).is_some();
                self.presentation.actor_unit_scope(*unit, live, objects)
            }
            // 0x20adf20 -> 0x20b0850 copies the ability link and command byte.
            // The order must survive release of the AbilityCommand handle.
            ("OrderTargetingPoint", [cmd, target]) => {
                let Some([x, y, _]) = objects.point_position(*target) else { return Ok(1) };
                let Some(Object::AbilityCommand { catalog, index }) = objects.get(*cmd) else { return Ok(1) };
                objects.create(Object::Order {
                    catalog: catalog.clone(), index: *index as u8, point: Some([x, y]),
                })
            }
            ("Order", [cmd]) => match objects.get(*cmd) {
                Some(Object::AbilityCommand { catalog, index }) => objects.create(Object::Order {
                    catalog: catalog.clone(), index: *index as u8, point: None,
                }),
                _ => Ok(1),
            },
            // 0x2054560, 0x2054380. The only live queue writer so far is Motion,
            // which rejects queued orders. An absent order uses the invalid handle 1.
            ("UnitOrderCount", [tag]) => Ok(u32::from(self.motion.as_ref().is_some_and(|m| m.has_order(*tag)))),
            ("UnitOrder", [tag, index @ 0..=31]) => {
                if let Some((abil, cmd, point)) = self.motion.as_ref().and_then(|m| m.script_order(*tag, *index)) {
                    return objects.create(Object::Order {
                        catalog: abil.to_owned(), index: cmd.into(), point,
                    });
                }
                Ok(1)
            }
            // 0x20ae5a0: bit 4 of +0x40 selects a point (also tested at 0x20ae064).
            ("OrderGetTargetType", [order]) => Ok(u32::from(matches!(
                objects.get(*order), Some(Object::Order { point: Some(_), .. })
            ))),
            ("OrderGetTargetUnit", [0 | 1]) | ("OrderGetAbilityCommand", [0 | 1]) => Ok(0),
            // The implemented orders have either no target or a point.
            ("OrderGetTargetUnit", [order]) if matches!(objects.get(*order), Some(Object::Order { .. })) => Ok(0),
            // 0x20ae380 resolves the stored target position into a fresh point.
            ("OrderGetTargetPosition", [order]) => match objects.get(*order) {
                Some(Object::Order { point: Some(point), .. }) => objects.create(Object::Point(*point)),
                Some(Object::Order { point: None, .. }) => Err("0x63e130: targetless order position".into()),
                _ => Ok(1),
            },
            ("OrderGetTargetPoint", [order]) => match objects.get(*order) {
                Some(Object::Order { point: Some([x, y]), .. }) => objects.create(Object::Point([*x, *y])),
                _ => Ok(0),
            },
            ("OrderGetAbilityCommand", [order]) => {
                let Some(Object::Order { catalog, index, .. }) = objects.get(*order) else {
                    return Err("0x20adf40 needs an order".into());
                };
                objects.create(Object::AbilityCommand { catalog: catalog.clone(), index: i32::from(*index) })
            }
            ("UnitAbilityCheck" | "UnitAbilityEnable", [tag, link, enabled]) => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let link = objects.string(*link)?;
                if !self.startup.unit_type_has_ability(&unit.unit_type, link)? { return Ok(0); }
                // 0x2048120 checks the signed suppression count at ability +0x31
                // plus one if the unit suppression counter at +0x4f is positive.
                let key = (*tag, link.to_owned());
                let prior = i8::from(self.ability_disables.contains(&key));
                if name == "UnitAbilityCheck" {
                    let class = self.startup.script_catalog.record_class("abil", link)?;
                    let suppressed = i32::from(prior.wrapping_add(unit.ability_suppression(link, class)))
                        + i32::from(unit.modified("DisableAbils"));
                    return Ok(u32::from((suppressed > 0) ^ (*enabled != 0)));
                }
                // 0x2048370 changes +0x31 only when the script bit (+0x18, bit 3) changes.
                if *enabled != 0 {
                    self.ability_disables.remove(&key);
                } else {
                    self.ability_disables.insert(key);
                }
                Ok(0)
            }
            ("UnitIssueOrder", [tag, handle, queue]) => {
                if self.units.get(*tag).is_none() { return Ok(0); }
                let Some(Object::Order { catalog, index, point }) = objects.get(*handle) else { return Ok(0) };
                self.last_script_order = Some((self.game_time, *tag, catalog.clone(), *index));
                self.issue_order(objects, *tag, catalog, *index, *queue, point)
            }
            ("AbilityCommand", [catalog, index]) => objects.create(Object::AbilityCommand {
                catalog: objects.string(*catalog)?.to_owned(),
                index: *index as i32,
            }),
            ("CatalogEntryIsValid", [catalog, id]) => {
                let family = self
                    .catalog_names
                    .get(catalog)
                    .ok_or("unknown catalog family")?;
                let id = objects.string(*id)?;
                Ok(u32::from(
                    self.startup.script_catalog.contains(family, id) == Some(true),
                ))
            }
            ("CatalogEntryCount", [catalog]) | ("CatalogEntryGet", [catalog, _]) => {
                let family = self
                    .catalog_names
                    .get(catalog)
                    .ok_or("unknown catalog family")?;
                // [wave 11, 2026-12-08] 0x20830c0: the catalog's links in index order (see `script_entries`).
                let entries = self.startup.script_catalog.script_entries(*catalog, family)?;
                if let [_, index] = args {
                    return match index.checked_sub(1).and_then(|i| entries.get(i as usize)) {
                        Some(id) => objects.create(Object::String(id.to_string())),
                        None => Ok(0),
                    };
                }
                Ok(entries.len() as u32)
            }
            ("TechTreeUpgradeAddLevel", [player @ 0..=15, id, amount]) => {
                let id = objects.string(*id)?;
                let key = (*player, id.to_owned());
                let old = self.upgrades.get(&key).copied().unwrap_or_default();
                // 0x20d9670 passes the signed low byte through to the upgrade subsystem.
                let amount = *amount as i8;
                // 0x20d978b resolves the link (0x201cd90); an id without a catalog entry gives none and
                // the native returns at 0x20d97f4 without touching the upgrade.
                if !self.startup.script_catalog.has_record("upgrade", id) {
                    return Ok(0);
                }
                // 0xa01220 increments the manager generation (+0x228)
                // once per resolved add call, including clamped amounts.
                self.upgrade_generation = self.upgrade_generation.wrapping_add(1);
                // Even a zero delta reaches 0x20d97ba and 0xa01576.
                if amount == 0 {
                    return Ok(0);
                }
                let (_, layers) = self.startup.script_catalog.record_layers("upgrade", id)?;
                let effects = super::ScriptCatalog::array_slots(&layers, "EffectArray")?;
                // The class default names each upgrade its own leader (`LeaderAlias` `##id##`): only another
                // leader is an alias.
                if effects.is_empty()
                    && !layers.iter().any(|record| {
                        record.nodes.iter().any(|node| match node.path.as_ref() {
                            "TechAliasArray" | "AffectedUnitArray" => true,
                            "LeaderAlias" => node.attribute("value").is_some_and(|alias| !alias.is_empty() && alias != id),
                            _ => false,
                        })
                    })
                {
                    let max = match self.startup.script_catalog.get("upgrade", id, "MaxLevel") {
                        Ok(max) => max.parse::<u8>().map_err(|_| "invalid upgrade maximum")?,
                        Err(_) => 1,
                    };
                    let new = (i16::from(old) + i16::from(amount)).clamp(0, i16::from(max)) as u8;
                    self.upgrades.insert(key, new);
                    // 0xa01220: one count add (0xa014ae) or remove (0xa014f7) per level of the clamped change.
                    for _ in 0..(i16::from(new) - i16::from(old)).unsigned_abs() {
                        self.units.tech_event("upgrade", id);
                    }
                    return Ok(0);
                }
                let mut writes = Vec::new();
                for effect in effects.into_values() {
                    let reference = effect
                        .attribute("Reference")
                        .ok_or("upgrade effect has no reference")?;
                    let mut parts = reference.splitn(3, ',');
                    let (Some(family), Some(record), Some(path)) =
                        (parts.next(), parts.next(), parts.next())
                    else {
                        return Err(format!("invalid upgrade reference {reference:?}"));
                    };
                    if !family.eq_ignore_ascii_case("gameui")
                        || effect.attribute("Operation") != Some("Set")
                        || amount != 1
                        || old != 0
                    {
                        return Err(format!(
                            "upgrade {id:?} needs gameplay application for {reference:?}"
                        ));
                    }
                    let value = effect
                        .attribute("Value")
                        .ok_or("upgrade effect has no value")?;
                    writes.push((
                        (
                            *player,
                            family.to_ascii_lowercase(),
                            record.to_owned(),
                            script_catalog_path(family, path).into_owned(),
                        ),
                        value.to_owned(),
                    ));
                }
                if writes.is_empty() {
                    return Err(format!("upgrade {id:?} needs its live tech-tree effects"));
                }
                self.player_catalog.extend(writes);
                self.player_effect_records = player_effect_records(&self.startup.script_catalog, &self.player_catalog);
                self.upgrades.insert(key, 1);
                self.units.tech_event("upgrade", id);
                Ok(0)
            }
            ("TechTreeUpgradeCount", [player @ 0..=15, id, 4]) => {
                let id = objects.string(*id)?;
                Ok(u32::from(
                    self.upgrades
                        .get(&(*player, id.to_owned()))
                        .copied()
                        .unwrap_or_default(),
                ))
            }
            // Set (0x2081fc0) is Modify (0x2081bb0) with operation Set (4): the text goes to the same
            // typed setter and unit refresh (0x2084880 -> 0xa016c0) as the fixed variants below.
            ("CatalogFieldValueSet" | "CatalogFieldValueSetInt", [catalog, id, path, player, value]) => {
                let family = self
                    .catalog_names
                    .get(catalog)
                    .ok_or("unknown catalog family")?;
                let id = objects.string(*id)?;
                let path = script_catalog_path(family, objects.string(*path)?).into_owned();
                let owner = u8::try_from(*player)
                    .ok()
                    .filter(|owner| *owner < 16)
                    .ok_or("catalog write needs a live player")?;
                self.startup.script_catalog.record_layers(family, id)?;
                let text = if name == "CatalogFieldValueSetInt" {
                    (*value as i32).to_string()
                } else {
                    objects.string(*value)?.to_owned()
                };
                match Unit::vital_slot(&path).filter(|_| *family == "Unit") {
                    Some(slot) => {
                        let updated = hots_replay_core::catalog_value::parse_fixed(&text)
                            .filter(|value| *value >= 0)
                            .ok_or("invalid unit vital maximum")?;
                        self.catalog_vital_max
                            .insert((owner, id.to_owned(), slot), updated);
                        self.units.set_vital_max(owner, id, slot, updated);
                    }
                    None => {
                        if *family == "Unit" && path.contains("Regen") {
                            self.units.regen_rates.remove(&(owner, id.to_owned()));
                        }
                        self.player_catalog.insert(
                            (*player, family.to_ascii_lowercase(), id.to_owned(), path),
                            text,
                        );
                        self.player_effect_records = player_effect_records(&self.startup.script_catalog, &self.player_catalog);
                    }
                }
                Ok(1)
            }
            // SetFixed (0x2081fe0) is ModifyFixed (0x2081fa0 -> 0x207e630) with operation Set (4).
            ("CatalogFieldValueSetFixed", [catalog, id, path, player, value])
            | ("CatalogFieldValueModifyFixed", [catalog, id, path, player, value, _]) => {
                let operation = if name == "CatalogFieldValueSetFixed" {
                    4
                } else {
                    args[5]
                };
                let family = self
                    .catalog_names
                    .get(catalog)
                    .ok_or("unknown catalog family")?;
                let id = objects.string(*id)?;
                let path = script_catalog_path(family, objects.string(*path)?).into_owned();
                let owner = u8::try_from(*player)
                    .ok()
                    .filter(|owner| *owner < 16)
                    .ok_or("catalog write needs a live player")?;
                self.startup.script_catalog.record_layers(family, id)?;
                // 0x207e630 routes the short CFixed serialization through the typed catalog setter.
                let serialized = galaxy_fixed_string(*value as i32, -1);
                let operand = hots_replay_core::catalog_value::parse_fixed(&serialized)
                    .ok_or("invalid fixed catalog operand")?;
                let slot = Unit::vital_slot(&path).filter(|_| *family == "Unit");
                // After a Unit catalog write 0xa016c0 runs 0x9bccc0 on the owner's live units of the type:
                // 0xaabf10 recomputes the three vital maxima from the record (below) and 0x9b6960 calls each
                // ability's virtual +0x160 (a plain `ret` 0xb15950 for all ability classes in snapshot_01
                // but 0x26ecbd0's 0xb92d40, whose ability state the sim does not model yet: sim-host.md).
                // Every other field is only read from the owner's copy when it is used.
                let key = (
                    *player,
                    family.to_ascii_lowercase(),
                    id.to_owned(),
                    path.clone(),
                );
                let current = || -> Result<i32, String> {
                    if let Some(value) = slot
                        .and_then(|slot| self.catalog_vital_max.get(&(owner, id.to_owned(), slot)))
                    {
                        return Ok(*value);
                    }
                    let text = match self.player_catalog.get(&key) {
                        Some(text) => text.as_str(),
                        None => self.startup.script_catalog.get(family, id, &path)?,
                    };
                    hots_replay_core::catalog_value::parse_fixed(text)
                        .ok_or_else(|| format!("catalog field {family}/{id}/{path} is not fixed"))
                };
                let updated = match operation {
                    4 => operand,
                    0 => current()?.wrapping_add(operand),
                    1 => current()?.wrapping_sub(operand),
                    _ => {
                        return Err(format!(
                            "catalog operation {operation} on {family}/{id}/{path} needs its fixed rounding"
                        ))
                    }
                };
                match slot {
                    Some(slot) => {
                        if updated < 0 {
                            return Err("invalid unit vital maximum".into());
                        }
                        self.catalog_vital_max
                            .insert((owner, id.to_owned(), slot), updated);
                        self.units.set_vital_max(owner, id, slot, updated);
                    }
                    None => {
                        if *family == "Unit" && path.contains("Regen") {
                            self.units.regen_rates.remove(&(owner, id.to_owned()));
                        }
                        self.player_catalog
                            .insert(key, galaxy_fixed_string(updated, -1));
                        self.player_effect_records = player_effect_records(&self.startup.script_catalog, &self.player_catalog);
                    }
                }
                Ok(1)
            }
            // 0x2082020: a player above 15 or a catalog above 0x5b only logs; a dead string handle (0x8e6c20)
            // logs too; otherwise 0x1464740 records the replacement. Only Sound links are replaced here: the
            // catalog reads of this world do not go through the table.
            ("CatalogLinkReplace", [player, catalog, link, replacement]) => {
                if *player > 15 || *catalog > 0x5b || *link == 0 || *replacement == 0 {
                    return Ok(0);
                }
                let family = *self.catalog_names.get(catalog).ok_or("unknown catalog family")?;
                if family != "Sound" {
                    return Err(format!(
                        "CatalogLinkReplace of {family} links needs catalog reads through the replacement table (0x1464740)"
                    ));
                }
                let link = objects.string(*link)?.to_owned();
                let replacement = objects.string(*replacement)?.to_owned();
                self.link_replacements.insert((*player as u8, family, link), replacement);
                Ok(0)
            }
            (
                "CatalogFieldValueCount"
                | "CatalogFieldValueGet"
                | "CatalogFieldValueGetAsInt"
                | "CatalogFieldValueGetAsFixed",
                [catalog, id, path, player],
            ) => {
                let family = *self
                    .catalog_names
                    .get(catalog)
                    .ok_or("unknown catalog family")?;
                let id = objects.string(*id)?.to_owned();
                let path = objects.string(*path)?.to_owned();
                self.catalog_field_value(name, family, &id, &path, *player, objects)
            }
            // 0x2082960 / 0x2082af0: 0x63b620 splits the reference at `,` into catalog (by name, 0xc10730), entry
            // and field path, each trimmed (0xb74770); a failed split or a missing catalog or entry returns 0.
            // Otherwise the getters of CatalogFieldValueGetAsFixed / AsInt (0x2084310 / 0x20843d0) run on it.
            ("CatalogReferenceGetAsFixed" | "CatalogReferenceGetAsInt", [reference, player]) => {
                let reference = objects.string(*reference)?.to_owned();
                let mut parts = reference.split(',').map(str::trim);
                let (Some(catalog), Some(id), Some(path), None) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    return Err(format!("catalog reference {reference:?}: 0x63b620 split not ported for this shape"));
                };
                let Some(family) = self
                    .catalog_names
                    .values()
                    .copied()
                    .find(|family| *family == catalog)
                else {
                    return Err(format!("catalog reference {reference:?}: catalog name lookup 0xc10730 not ported"));
                };
                if self.startup.script_catalog.contains(family, id) == Some(false) {
                    return Ok(0);
                }
                let getter = if name == "CatalogReferenceGetAsFixed" {
                    "CatalogFieldValueGetAsFixed"
                } else {
                    "CatalogFieldValueGetAsInt"
                };
                self.catalog_field_value(getter, family, id, path, *player, objects)
            }
            ("GameMapPath", []) => match self.startup.map_path.as_deref() {
                Some("") => Ok(1),
                Some(path) => objects.create(Object::String(path.to_owned())),
                None => Err("replay game description has no usable map path".into()),
            },
            ("GameMapIsBlizzard", []) => self
                .startup
                .blizzard_map
                .map(u32::from)
                .ok_or_else(|| "replay details do not identify the map publisher".into()),
            ("GameTerrainSet", []) => {
                objects.create(Object::String(self.startup.map.tile_set.to_string()))
            }
            ("GameIsOnline", []) => self
                .startup
                .online
                .map(u32::from)
                .ok_or_else(|| "replay lobby does not identify online mode".into()),
            (
                "GameIsPractice" | "GameIsCompetitive" | "GameIsCooperative" | "GameIsMatchmade",
                [],
            ) => match name {
                "GameIsPractice" => self.startup.practice,
                "GameIsCompetitive" => self.startup.competitive,
                "GameIsCooperative" => self.startup.cooperative,
                _ => self.startup.matchmade,
            }
            .map(u32::from)
            .ok_or_else(|| format!("replay lobby flag for {name} is missing")),
            ("GameIsExaminable", []) if self.startup.online_competitive => Ok(0),
            ("GameGetSpeedValue", []) => self
                .game_speed
                .ok_or_else(|| "replay lobby has no game speed".into()),
            ("GameSetSpeedValue", [speed @ 0..=4]) => {
                self.game_speed = Some(*speed);
                Ok(0)
            }
            ("GameSetSpeedLocked", [locked]) => {
                self.game_speed_locked = *locked != 0;
                Ok(0)
            }
            ("GameIsSpeedLocked", []) => Ok(u32::from(self.game_speed_locked)),
            // Base98785 0xacc190 queries the public and development game flags.
            ("GameCheatsEnabled", [0 | 1]) if self.startup.online_competitive => Ok(0),
            // Base98785 0xacd690 reads the editor test configuration, zero
            // for the original online competitive replay startup.
            ("GameTestConfigType", []) if self.startup.online_competitive => Ok(0),
            ("UserDataInstanceCount", [user]) => Ok(self
                .startup
                .user_data
                .instances(objects.string(*user)?)?
                .len() as u32),
            ("UserDataInstance", [user, index]) => {
                let instances = self.startup.user_data.instances(objects.string(*user)?)?;
                let name = index
                    .checked_sub(1)
                    .and_then(|index| instances.get(index as usize));
                match name {
                    Some(name) => objects.create(Object::String(name.clone())),
                    None => Ok(0),
                }
            }
            (name, [user, instance, field, index])
                if matches!(
                    name,
                    "UserDataGetInt"
                        | "UserDataGetFixed"
                        | "UserDataGetString"
                        | "UserDataGetText"
                        | "UserDataGetGameLink"
                        | "UserDataGetAbilCmd"
                ) =>
            {
                let (user, instance, field) = (
                    objects.string(*user)?,
                    objects.string(*instance)?,
                    objects.string(*field)?,
                );
                let kind = name.strip_prefix("UserDataGet").expect("UserData accessor");
                let value = self
                    .startup
                    .user_data
                    .lookup(user, instance, field, *index, kind)?;
                match (kind, value) {
                    // 0x20ddf40 makes the command whenever 0x20dda80 resolves the three strings; the lookup 0xbe49d0
                    // then fills `+0x10` / `+0x18`, left null / 0 for a field the instance lacks.
                    ("AbilCmd", None) => objects.create(Object::AbilityCommand {
                        catalog: String::new(),
                        index: 0,
                    }),
                    (_, None) => Ok(0),
                    ("Int", Some(UserValue::Scalar(value))) => value
                        .parse::<i32>()
                        .map(|n| n as u32)
                        .map_err(|error| error.to_string()),
                    ("Fixed", Some(UserValue::Scalar(value))) => {
                        hots_replay_core::catalog_value::parse_fixed(value)
                            .map(|n| n as u32)
                            .ok_or_else(|| "invalid fixed UserData value".into())
                    }
                    ("String" | "GameLink", Some(UserValue::Scalar(value))) => {
                        objects.create(Object::String(value.clone()))
                    }
                    ("Text", Some(UserValue::Scalar(value))) => {
                        objects.create(Object::ExternalText(value.clone()))
                    }
                    ("AbilCmd", Some(UserValue::AbilityCommand { catalog, command })) => objects
                        .create(Object::AbilityCommand {
                            catalog: catalog.clone(),
                            index: command.parse().map_err(|_| {
                                format!("unresolved ability command {catalog}/{command}")
                            })?,
                        }),
                    _ => Err("UserData field type differs from the native".into()),
                }
            }
            // `RegionEntireMap` `0x20d0390` / `RegionPlayableMap` `0x20d10d0`: a rectangle region from the game's cell
            // rectangle (`0x97ab40`: game `+0xd0`, `[0, 0, width, height]`; `0x97ab80(16)`: game `+0x2f0`, player 16's
            // playable rectangle, which snapshot_07 shows equal to MapInfo's playable bounds for every player), each
            // side `<< 12` (`0x1f1e2d0`) and clamped to `[-256, 512]` in fixed point (`0xfff00000`..`0x200000`).
            ("RegionEntireMap" | "RegionPlayableMap", []) => {
                let map = &self.startup.map;
                let cells = if name == "RegionEntireMap" {
                    [0, 0, map.width, map.height]
                } else {
                    map.playable_bounds
                };
                let bounds = cells.map(|v| ((v as i32) << 12).clamp(-0x10_0000, 0x20_0000));
                objects.create(Object::MapBounds(bounds))
            }
            ("RegionGetBoundsMin" | "RegionGetBoundsMax", [id]) => {
                let region = self
                    .region(*id, objects)
                    .ok_or("region bounds need a region")?;
                let [left, bottom, right, top] = region.bounds()?;
                let point = if name == "RegionGetBoundsMax" {
                    [right, top]
                } else {
                    [left, bottom]
                };
                objects.create(Object::Point(point))
            }
            ("RegionCircle", [point, radius]) => {
                let [x, y, _] = objects
                    .point_position(*point)
                    .ok_or("RegionCircle needs a live point")?;
                let radius = (*radius as i32).max(0);
                objects.create(Object::CircleRegion {
                    center: [x, y],
                    radius,
                })
            }
            ("VisExploreArea", [player @ 0..=15, area, explore, 0]) => {
                let region = self
                    .region(*area, objects)
                    .ok_or("fog fill needs a region")?;
                self.explore_area(*player as usize, &region, *explore != 0)?;
                Ok(0)
            }
            ("VisRevealArea" | "VisRevealerCreate", [player @ 0..=15, region, rest @ ..]) => {
                let area = self
                    .region(*region, objects)
                    .ok_or("visibility revealer needs live region geometry")?;
                let duration = match rest {
                    [duration @ 0..=0x07ff_fffe, _] => (*duration as i32) << 4,
                    [] => 0,
                    _ => return Err("unsupported visibility revealer duration".into()),
                };
                let detector = rest.last().is_some_and(|&flag| flag != 0);
                let Some(id) = self.units.revealers.add_region(*player as u8, *region, area, detector, duration) else {
                    return Ok(0);
                };
                objects.retain(*region)?;
                if name == "VisRevealerCreate" {
                    self.last_revealers.insert(thread, id);
                    return Ok(id);
                }
                Ok(0)
            }
            ("VisRevealerLastCreated", []) => Ok(self
                .last_revealers
                .get(&thread)
                .copied()
                .unwrap_or_default()),
            ("VisRevealerEnable", [id, enabled]) => {
                self.units.revealers.enable(*id, *enabled != 0);
                Ok(0)
            }
            ("VisIsVisibleForPlayer", [player @ 0..=15, point]) => {
                let [x, y, _] = objects
                    .point_position(*point)
                    .ok_or("visibility check needs a point")?;
                if self.units.revealers.reveals(*player, [x, y])? {
                    return Ok(1);
                }
                self.vision.cell_visible(*player, x >> 12, y >> 12).map(u32::from)
            }
            ("RegionContainsPoint", [region, point]) => {
                let Some(region) = self.region(*region, objects) else {
                    return Ok(0);
                };
                let Some([x, y, _]) = objects.point_position(*point) else {
                    return Ok(0);
                };
                region.contains([x, y]).map(u32::from)
            }
            ("RegionGetCenter", [region]) => {
                let Some(Object::MapBounds([left, bottom, right, top])) = objects.get(*region)
                else {
                    return Err("region center needs live region shape weights".into());
                };
                objects.create(Object::Point([(*left + *right) / 2, (*bottom + *top) / 2]))
            }
            ("PointWithOffsetPolar", [point, length, degrees]) => {
                let Some([x, y, _]) = objects.point_position(*point) else { return Ok(1) };
                let table = self.startup.sin_table.as_ref().ok_or("0x2067420 needs sine table")?;
                let angle = hots_replay_core::galaxy_natives::unit_create_angle(*degrees as i32);
                let [dx, dy] = super::polar_offset(table, angle as u32, *length as i32);
                objects.create(Object::Point([x.wrapping_add(dx), y.wrapping_add(dy)]))
            }
            ("PointWithOffset", [point, dx, dy]) => {
                let [x, y, _] = objects.point_position(*point).ok_or("0x20671e0 needs a point")?;
                objects.create(Object::Point([x.wrapping_add(*dx as i32), y.wrapping_add(*dy as i32)]))
            }
            ("DistanceBetweenPoints", [from, to]) => {
                let [x, y, _] = objects.point_position(*from).ok_or("0x2061cf0 needs the first point")?;
                let [tx, ty, _] = objects.point_position(*to).ok_or("0x2061cf0 needs the second point")?;
                Ok(engine_math::distance(x, y, tx, ty) as u32)
            }
            ("AngleBetweenPoints", [from, to]) => {
                let [x, y, _] = objects.point_position(*from).ok_or("0x2060cd0 needs the first point")?;
                let [tx, ty, _] = objects.point_position(*to).ok_or("0x2060cd0 needs the second point")?;
                let a = engine_math::atan2(tx.wrapping_sub(x) as u32, y.wrapping_sub(ty) as u32);
                Ok((((a.wrapping_sub(0x2001) as i32) << 17 >> 17) + 1).wrapping_mul(45) as u32)
            }
            ("PointSetFacing", [point, angle]) => {
                // 0x2066fd0 converts fixed degrees to the signed engine angle.
                let facing = (((*angle as i32 / 45 + 0x1fff) << 17) >> 17) + 1;
                match objects.get_mut(*point) {
                    Some(Object::PointWithFacing { facing: current, .. }) => *current = facing,
                    Some(obj @ Object::Point(_)) => {
                        let Object::Point([x, y]) = *obj else { unreachable!() };
                        *obj = Object::PointWithFacing { position: [x, y, 0], facing };
                    }
                    _ => return Err("PointSetFacing needs a live point".into()),
                }
                Ok(0)
            }
            ("PointSetHeight", [point, height]) => {
                match objects.get_mut(*point) {
                    Some(Object::PointWithFacing { position, .. }) => position[2] = *height as i32,
                    Some(obj @ Object::Point(_)) => {
                        let Object::Point([x, y]) = *obj else { unreachable!() };
                        *obj = Object::PointWithFacing { position: [x, y, *height as i32], facing: 0 };
                    }
                    _ => return Err("PointSetHeight needs a live point".into()),
                }
                Ok(0)
            }
            ("PointGetX" | "PointGetY" | "PointGetHeight", [point]) => {
                let coords = objects
                    .point_position(*point)
                    .ok_or("native needs a point")?;
                let index = match name {
                    "PointGetX" => 0,
                    "PointGetY" => 1,
                    _ => 2,
                };
                Ok(coords[index] as u32)
            }
            ("PointGetFacing", [point]) => {
                let angle = match objects.get(*point) {
                    Some(Object::PointWithFacing { facing, .. }) => *facing,
                    Some(Object::Point(_)) => 0,
                    _ => return Err("PointGetFacing needs a live point".into()),
                };
                Ok((((angle - 0x2001) << 17 >> 17) + 1).wrapping_mul(45) as u32)
            }
            ("PathCreateForUnit", [players, tag]) => {
                let unit = self.units.get(*tag).map(|unit| (*tag, unit.facing));
                self.presentation
                    .create_unit_path(thread, *players, unit, objects)
            }
            ("UnitCreate", _) => self.create_units(thread, args, objects),
            ("UnitSelect", [tag, player @ 0..=15, select]) => {
                let player = *player as u8;
                // 0xa28640 selects directly only for an owner without users.
                // For a user, 0x75ceb0 / 0x75f370 request a local UI action.
                // In playback its synchronized result arrives as a replay event.
                if self.first_player_user(player).is_none()
                    && self
                        .units
                        .get(*tag)
                        .is_some_and(|unit| unit.owner == player)
                {
                    let selection = &mut self.player_selection[usize::from(player)];
                    let changed = if *select == 0 { selection.remove(tag) } else { selection.insert(*tag) };
                    if changed {
                        self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Selection(player, *tag, *select != 0));
                    }
                }
                Ok(0)
            }
            ("UnitIsSelected", [tag, player @ 0..=15]) => {
                let selection = self
                    .first_player_user(*player as u8)
                    .map_or(&self.player_selection[*player as usize], |user| {
                        &self.user_selection[user]
                    });
                Ok(u32::from(selection.contains(tag)))
            }
            ("UnitRemove", [tag]) => {
                if let Some(unit) = self.units.get_mut(*tag) {
                    // A dying unit's behaviors get the unit events of its death; the death response
                    // handlers (event 10, 0xc161d0 / 0xa990f0) are not ported.
                    if unit.buffs.values().flatten().any(|stack| stack.death_response) {
                        return Err(format!("UnitRemove of unit {tag} needs the behavior death response"));
                    }
                    // The shrub check (`StartupWorld::shrub_source_near`) looks at the units of the pool; a
                    // removed unit's footprint bits (`0x9976a0` → `0xa480e0`) would no longer be seen.
                    let shrub = self.startup.shrub_footprints()?;
                    if let Some(footprint) = self.startup.unit_shrub_footprint(&shrub, &unit.unit_type)? {
                        return Err(format!(
                            "UnitRemove of unit {tag} needs the shrub footprint removal of {footprint}"
                        ));
                    }
                    let dead_radius = self.startup.unit_dead_radius(&unit.unit_type)?;
                    unit.request_removal(dead_radius);
                    unit.finish_death();
                    // 0xaa90f0 -> 0xaa6ad0 -> 0xa3fb10.
                    self.units.behavior_crc.disable_dead(&self.startup.script_catalog, *tag);
                    let unit = self.units.get_mut(*tag).expect("removed above");
                    // The dying unit leaves its owner's count (0x9bbe90 -> 0x9e9140 -> 0x9e5c90).
                    let kind = unit.unit_type.clone();
                    let owner = unit.owner;
                    let was_counted = unit.in_tech_count;
                    unit.in_tech_count = false;
                    self.units.tech_event("unit-", &kind);
                    if was_counted {
                        self.units.score_unit_removed(owner, &kind);
                    }
                    self.leave_pathing(*tag)?;
                    self.detach_from_regions(*tag);
                    // 0xaaaca0 hands reason 1 to 0xaa90f0, which raises event 0x2f (0xaddc80, at 0xaa9341).
                    self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::UnitRemoved(*tag));
                }
                Ok(0)
            }
            ("UnitLastCreated", []) => Ok(self.last_units.get(&self.context(thread)).map_or(0, |pair| pair.0)),
            ("UnitLastCreatedGroup", []) => {
                Ok(self.last_units.get(&self.context(thread)).map_or(0, |pair| pair.1))
            }
            ("UnitBehaviorAdd", [unit, name, caster, count]) => self.add_behavior(
                *unit,
                objects.string(*name)?,
                BuffSource::Unit(*caster),
                *count,
                objects,
            ),
            ("UnitBehaviorAddPlayer", [unit, name, player @ 0..=15, count]) => self.add_behavior(
                *unit,
                objects.string(*name)?,
                BuffSource::Player(*player as u8),
                *count,
                objects,
            ),
            ("UnitBehaviorRemove", [tag, link, count])
            | ("UnitBehaviorRemovePlayer", [tag, link, 0..=15, count]) => {
                if (*count as i32) < -1 || self.units.get(*tag).is_none() {
                    return Ok(0);
                }
                let link = objects.string(*link)?;
                if link.is_empty() {
                    return Err("removing all behaviors needs the unit's authored behavior list".into());
                }
                // 0x204b460 -> 0x204b940 -> 0xa58f20, cancel=false.
                // 0x204b810 adds a caster-player predicate to the same walk.
                let player = (args.len() == 4).then(|| args[2] as u8);
                let limit = if *count == 0 { usize::MAX } else { *count as usize };
                self.live_effects(objects).remove_stacks(*tag, link, player, limit, false)?;
                Ok(0)
            }
            // 0x20c5fe0: 0 allies, 1 enemies of the player among those of status 1 or 2 (the kind-7 table), any player
            // above 15 all of them.
            ("PlayerGroupAlliance", [kind, player]) => {
                let allied = if *player > 15 { 0 } else { self.view().alliance_mask(7, *player) };
                let mask = (0u8..16).filter(|&other| {
                    matches!(self.player_status(other), 1 | 2)
                        && (*player > 15
                            || u32::from(other) != *player && *kind <= 1 && (allied >> other & 1 != 0) == (*kind == 0))
                });
                objects.create(Object::PlayerGroup(mask.fold(0, |mask, other| mask | 1 << other)))
            }
            // 0x20a0170: the text over a unit, for the clients only.
            ("FloatingCombatElementCreateTextAtUnit", [group, template, style, tag, text, seed]) => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let position = [unit.position[0], unit.position[1], 0];
                self.presentation.add_combat_text([*group, *template, *style, *text, *seed], position, objects)?;
                Ok(1)
            }
            // 0x2053430 -> 0x203f130 on every behavior, 0x204afe0 on a record: bit `flag` of `BehaviorCategories`
            // (`+0x160`).
            ("UnitHasBehaviorWithCategoryFlag", [tag, flag @ 0..=0x35]) => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let mut links: BTreeSet<&str> = unit.buffs.keys().map(String::as_str).collect();
                links.extend(unit.token_counters.keys().map(String::as_str));
                let catalog = &self.startup.script_catalog;
                let typed = replay_effects::unit_type_behavior_links(catalog, unit)?;
                for id in &typed {
                    // A type buff missing from `buffs` was removed.
                    if catalog.contains("behavior", id) == Some(true) && catalog.record_class("behavior", id)? != "CBehaviorBuff" {
                        links.insert(id);
                    }
                }
                for id in links {
                    if self.behavior_category(id, *flag)? {
                        return Ok(1);
                    }
                }
                Ok(0)
            }
            ("UnitBehaviorHasCategoryFlag", [link, flag @ 0..=0x35]) => {
                let link = objects.string(*link)?;
                Ok(u32::from(self.startup.script_catalog.contains("behavior", link) == Some(true)
                    && self.behavior_category(link, *flag)?))
            }
            // 0x204a740 -> 0xc14cf0 and 0x204a5f0 -> 0xc14b10: the unit or player of a stack's node, the index-th stack,
            // none from the enabled count (`+0xf4`) on.
            ("UnitBehaviorEffectUnit" | "UnitBehaviorEffectPlayer", [tag, link, which, index]) => {
                let player = name == "UnitBehaviorEffectPlayer";
                let none = if player { 16 } else { 0 };
                let link = objects.string(*link)?;
                let Some(unit) = self.units.get(*tag) else { return Ok(none) };
                let Some(stacks) = unit.buffs.get(link) else {
                    if unit.token_counters.contains_key(link)
                        || replay_effects::unit_type_behavior_links(&self.startup.script_catalog, unit)?.iter().any(|id| id == link)
                    {
                        return Err(format!("{name}: behavior {link:?} is no buff (vt+0xd8)"));
                    }
                    return Ok(none);
                };
                if *index as usize >= stacks.iter().filter(|stack| stack.state == 0).count() {
                    return Ok(none);
                }
                let stack = &stacks[*index as usize];
                match (player, which) {
                    (true, 3) => Ok(u32::from(stack.caster_player)),
                    (false, 0) => Ok(stack.caster),
                    (false, 3) => Ok(*tag),
                    _ => Err(format!("{name}: selector {which} of behavior {link:?} (0xa1e490)")),
                }
            }
            // 0x204c0e0 -> 0xc1a830: both times of every stack.
            ("UnitBehaviorSetDuration", [tag, link, time]) => {
                let link = objects.string(*link)?;
                let stacks = self.units.get_mut(*tag).and_then(|unit| unit.buffs.get_mut(link));
                for stack in stacks.into_iter().flatten() {
                    stack.duration = ((*time as i32) << 4).max(0);
                    stack.remaining = stack.duration;
                }
                Ok(0)
            }
            // 0x204c1a0 -> 0xc1a960: every stack with a duration, clamped to it.
            ("UnitBehaviorSetDurationRemaining", [tag, link, time]) => {
                let link = objects.string(*link)?;
                let stacks = self.units.get_mut(*tag).and_then(|unit| unit.buffs.get_mut(link));
                for stack in stacks.into_iter().flatten().filter(|stack| stack.duration > 0) {
                    stack.remaining = ((*time as i32) << 4).max(0).min(stack.duration);
                }
                Ok(0)
            }
            ("UnitBehaviorDuration" | "UnitBehaviorDurationTotal", [tag, link]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let link = objects.string(*link)?;
                if link.is_empty() {
                    return Ok(0);
                }
                if let Some(stacks) = unit.buffs.get(link) {
                    // 0xc15250 / 0xc150c0 take the maximum active stack time.
                    // An indefinite stack returns the engine's max game time in Galaxy fixed.
                    let mut duration = 0;
                    for stack in stacks {
                        if stack.duration == 0 {
                            return Ok((i32::MAX >> 4) as u32);
                        }
                        let time = if name == "UnitBehaviorDurationTotal" {
                            stack.duration
                        } else {
                            stack.remaining
                        };
                        duration = duration.max(time);
                    }
                    return Ok((duration >> 4) as u32);
                }
                let catalog = &self.startup.script_catalog;
                if catalog.contains("behavior", link) == Some(true) {
                    let (_, layers) = catalog.record_layers("unit", &unit.unit_type)?;
                    let authored = super::ScriptCatalog::array_slots(&layers, "BehaviorArray")?;
                    if authored
                        .values()
                        .any(|entry| entry.attribute("Link") == Some(link))
                    {
                        let (class, _) = catalog.record_layers("behavior", link)?;
                        if class == "CBehaviorBuff" {
                            return Err(format!(
                                "duration needs live stacks for authored buff {link}"
                            ));
                        }
                    }
                }
                Ok(0)
            }
            ("UnitTechTreeBehaviorCount", [tag, link, 1]) | ("UnitBehaviorEnabled", [tag, link]) => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let link = objects.string(*link)?;
                let catalog = &self.startup.script_catalog;
                if catalog.contains("behavior", link) == Some(false) { return Ok(0); }
                if catalog.record_class("behavior", link)? != "CBehaviorBuff" {
                    return Err(format!("{name}: non-buff {link} needs behavior instance state"));
                }
                // This path models installed buffs. A disabled stack is
                // still present on the unit but contributes no tech count.
                let active = unit.buffs.get(link).into_iter().flatten()
                    .filter(|stack| stack.state == 0).count() as u32;
                Ok(if name == "UnitBehaviorEnabled" {
                    u32::from(active != 0)
                } else {
                    active
                })
            }
            ("UnitBehaviorCount" | "UnitHasBehavior" | "UnitHasBehavior2", [tag, link]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let link = objects.string(*link)?;
                let catalog = &self.startup.script_catalog;
                let (_, layers) = catalog.record_layers("unit", &unit.unit_type)?;
                let authored = super::ScriptCatalog::array_slots(&layers, "BehaviorArray")?;
                let count = if link.is_empty() || catalog.contains("behavior", link) == Some(false)
                {
                    if name != "UnitBehaviorCount" {
                        return Ok(0);
                    }
                    unit.buffs.len() + authored.len() + unit.token_counters.keys()
                        .filter(|id| !authored.values().any(|entry| entry.attribute("Link") == Some(id.as_str())))
                        .count()
                } else if let Some(stacks) = unit.buffs.get(link) {
                    stacks.len()
                } else {
                    usize::from(
                        unit.token_counters.contains_key(link) || authored
                            .values()
                            .any(|entry| entry.attribute("Link") == Some(link)),
                    )
                };
                Ok(if name == "UnitBehaviorCount" {
                    count as u32
                } else {
                    u32::from(count != 0)
                })
            }
            ("UnitCreateEffectPointWithSource", [caster, link, point, catalog, source]) => {
                if self.units.get(*caster).is_none() { return Ok(0); }
                let effect = objects.string(*link)?;
                // 0x204ddb0 -> 0xa22d00: an ability source becomes the root's `+0x128`.
                let ability = match (*catalog as i32, objects.string(*source)?) {
                    (hots_replay_core::galaxy_natives::CATALOG_NONE, "") => None,
                    (hots_replay_core::galaxy_natives::CATALOG_ABIL, id) => self.startup.script_catalog.link("Abil", id),
                    (other, id) => return Err(format!("point effect {effect} with source {id:?} of catalog {other} (0xa22d00)")),
                };
                let position = match objects.get(*point) {
                    Some(Object::Point(p)) => *p,
                    Some(Object::PointWithFacing { position: [x, y, _], .. }) => [*x, *y],
                    _ => return Err(format!("missing target point for {effect}")),
                };
                self.persistents.ability.set(ability);
                let run = self.live_effects(objects).run_at_point(effect, *caster, position);
                self.persistents.ability.set(None);
                run?;
                self.settle_hits()?;
                Ok(0)
            }
            ("UnitCreateEffectUnitWithSource", _) | ("PlayerCreateEffectUnit", [0..=15, _, _]) => {
                let start_loop = self.persistent_start_loop();
                let result = replay_effects::invoke(
                    &self.startup.script_catalog,
                    self.random,
                    &mut self.streams,
                    &mut self.units,
                    objects,
                    SearchView { startup: self.startup, filter_names: &self.filter_names, alliances: &self.alliances, upgrades: &self.upgrades, spawn: Some(SpawnSettings { colors: &self.player_colors, catalog: &self.player_catalog, vital_max: &self.catalog_vital_max, effect_records: &self.player_effect_records }), vision: Some(&self.vision), pathing: self.pathing.as_ref(), talents: Some(&self.learned_talents) },
                    &mut self.persistents,
                    start_loop,
                    args,
                );
                self.settle_hits()?;
                result
            }
            ("UnitXPAddXP", [tag, link, delta]) => {
                let id = objects.string(*link)?.to_owned();
                self.add_experience(*tag, &id, *delta as i32, objects)
            }
            ("UnitGetPropertyFixed", [tag, 22, 1]) | ("UnitXPGetCurrentXP", [tag, 0]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let id = self.veterancy_links(&unit.unit_type)?.into_iter().next();
                Ok(id
                    .and_then(|id| unit.experience.get(id).copied())
                    .unwrap_or(0) as u32)
            }
            // 0x20508c0 case 1 (c_unitPropLifePercent, current): 0xaaa3f0 life fraction of max `+0x220` and
            // damage `+0x22c` (here max - current), times 0x64000 >> 12; a missing unit (0x64bfe0) gives 0.
            // 0x20508c0 case 29 (c_unitPropMovementSpeedCurrent, current): the rounded root (0x30dab0) of the
            // squared velocity `+0x74` / `+0x78`, shifted left by 4; a missing unit gives 0.
            ("UnitGetPropertyFixed", [tag, 29, 1]) => {
                if self.units.get(*tag).is_none() {
                    return Ok(0);
                }
                // The movers' velocities are the live `+0x74` / `+0x78`; a unit without one stands still.
                let velocity = self.motion.as_ref().and_then(|m| m.velocities().get(tag).copied()).unwrap_or_default();
                let [vx, vy] = velocity.map(i64::from);
                Ok(engine_math::isqrt64((vx * vx + vy * vy) as u64) << 4)
            }
            // Cases 0, 4, 8 (life, energy and shields left, not below 0) and 2, 6, 10 (their maxima `+0x220`, `+0x228`,
            // `+0x224`), current.
            ("UnitGetPropertyFixed", [tag, property @ (0 | 2 | 4 | 6 | 8 | 10), 1]) => {
                let Some(unit) = self.units.get(*tag) else { return Ok(0) };
                let slot = [0, 2, 1][*property as usize / 4];
                Ok(if property % 4 == 2 { unit.max_vitals[slot] } else { unit.current_vitals[slot].max(0) } as u32)
            }
            ("UnitGetPropertyFixed", [tag, 1, 1]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let max = i64::from(unit.max_vitals[0]);
                let fraction = if max == 0 {
                    0x1000
                } else {
                    let life = max - (max - i64::from(unit.current_vitals[0]));
                    if life < 0 {
                        0
                    } else {
                        ((life.min(max) << 12) / max) as i32
                    }
                };
                Ok(((i64::from(fraction) * 0x64000) >> 12) as u32)
            }
            // 0x2053b60: the first veterancy behavior (0xa963d0 kind 0xc) level +0xd0, plus one.
            ("UnitLevel", [tag]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let Some(id) = self.veterancy_links(&unit.unit_type)?.into_iter().next() else {
                    return Ok(0);
                };
                let experience = unit.experience.get(id).copied().unwrap_or(0);
                Ok((self.veterancy_level(id, experience)? + 1) as u32)
            }
            ("UnitIsValid", [handle]) => Ok(u32::from(self.units.get(*handle).is_some())),
            ("UnitTypeTestAttribute", [id, attribute]) => {
                if *id == 0 {
                    return Ok(0);
                }
                let id = objects.string(*id)?;
                self.startup.unit_type_attribute(id, *attribute).map(u32::from)
            }
            ("UnitTypeTestFlag", [id, flag]) => {
                let id = objects.string(*id)?;
                let flag = self
                    .unit_flags
                    .get(flag)
                    .ok_or("unknown catalog unit flag")?;
                self.startup.unit_flag(id, flag).map(u32::from)
            }
            ("UnitSetCustomValue", [unit, index @ 0..=63, value]) => {
                if let Some(unit) = self.units.get_mut(*unit) {
                    let index = *index as usize;
                    if unit.custom_values.len() <= index {
                        unit.custom_values.resize(index + 1, 0);
                    }
                    unit.custom_values[index] = *value as i32;
                }
                Ok(0)
            }
            ("UnitGetCustomValue", [unit, index]) => Ok(self
                .units
                .get(*unit)
                .and_then(|unit| unit.custom_values.get(*index as usize))
                .copied()
                .unwrap_or_default()
                as u32),
            // These natives accept stale and null unit handles. The owner sentinel
            // at 0x20503ee is one past the last player and 0x20521fe returns the empty string.
            ("UnitGetOwner", [handle]) => Ok(self
                .units
                .get(*handle)
                .map_or(galaxy_natives::MAX_PLAYER + 1, |unit| u32::from(unit.owner))),
            ("UnitGetTag", [handle]) => Ok(unit_get_tag(*handle)),
            ("UnitGetType", [handle]) => match self.units.get(*handle) {
                Some(unit) => objects.create(Object::String(unit.unit_type.clone())),
                None => Ok(1),
            },
            ("UnitGetTokenCount", [tag, token]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let token = objects.string(*token)?;
                let (value, _) = replay_effects::query_token_count_with(
                    &self.startup.script_catalog, unit, token,
                )?;
                Ok(value as u32)
            }
            ("UnitSetTokenCount", [tag, token, value, _]) => {
                let Some(unit) = self.units.get(*tag) else {
                    return Ok(0);
                };
                let token = objects.string(*token)?;
                if unit.token_counters.contains_key(token) {
                    // The counter already changed through `CEffectModifyTokenCount`, so its at-max/at-min state and
                    // events (`0xc39ed0`, `0xc393a0`) are live; this native does not model them.
                    return Err(format!("UnitSetTokenCount on live token counter {token:?} needs 0xc39ed0"));
                }
                if let Some(max) = self.token_value(&unit.unit_type, token, "Max")? {
                    let min = self
                        .token_value(&unit.unit_type, token, "Min")?
                        .unwrap_or(0);
                    if min > max {
                        return Err(format!("invalid bounds for token {token:?}"));
                    }
                    self.units
                        .get_mut(*tag)
                        .expect("live token unit")
                        .tokens
                        .insert(token.to_owned(), (*value as i32).clamp(min, max));
                    replay_effects::refresh_token_vitals(&self.startup.script_catalog, &mut self.units, *tag)?;
                }
                Ok(0)
            }
            ("UnitTypeGetName" | "UnitGetName", [arg]) => {
                let kind = if name == "UnitGetName" {
                    let Some(unit) = self.units.get(*arg) else { return Ok(0) };
                    unit.unit_type.as_str()
                } else {
                    objects.string(*arg)?
                };
                if self.startup.script_catalog.contains("unit", kind) != Some(true) {
                    return Ok(0);
                }
                let key = self
                    .startup
                    .script_catalog
                    .get("unit", kind, "Name")
                    .map(str::to_owned)
                    .unwrap_or_else(|_| format!("Unit/Name/{kind}"));
                objects.create(Object::ExternalText(key))
            }
            // 0x20b8ee0 -> 0xb109f0. A changed level is also stored for the first AI team
            // representative allied with the player (0x1ce4180: alliance kind 5 bit of the
            // representative, 0x1d43870); 0x94ad00 then posts a level message on the bus
            // 0x34ef4b0 through 0x2de740.
            // 0x20b89a0 -> 0xb0f7c0 / 0x20b8df0 -> 0xb10bb0; a tier above 31 reaches the
            // script error path.
            ("TalentTreeGetSelectedHeroTalentTreeColumn", [player @ 0..=15, tier @ 0..=31]) => {
                match self.selected_talents[*player as usize][*tier as usize] {
                    Some(index) => Ok(self.talent_slot(*player as u8, index)?.1),
                    None => Ok(0),
                }
            }
            ("TalentTreeSetSelectedHeroTalent", [player @ 0..=15, tier, column]) => {
                let hero = &self.player_loadouts[*player as usize][0];
                for index in 0..self.startup.script_catalog.array_count("hero", hero, "TalentTreeArray")? {
                    if self.talent_slot(*player as u8, index)? == (*tier, *column) {
                        self.select_talent(*player as u8, index)?;
                        break;
                    }
                }
                Ok(0)
            }
            // 0x20bc6f0 -> 0x9db640 resolves the link before setting the player's talent bit.
            ("PlayerAddTalent", [player @ 0..=15, link]) => {
                let name = objects.string(*link)?;
                if self.startup.script_catalog.contains("talent", name).ok_or("0x9db640 needs talent catalog")? {
                    self.learned_talents[*player as usize].insert(name.to_owned());
                }
                Ok(0)
            }
            ("PlayerHasTalent", [player @ 0..=15, link]) => {
                let name = objects.string(*link)?;
                let valid = self.startup.script_catalog.contains("talent", name)
                    .ok_or("0x20bf3a0 needs the talent catalog")?;
                Ok(u32::from(valid && self.learned_talents[*player as usize].contains(name)))
            }
            ("GetTalentTierEnabled", [tier @ 0..=31]) => Ok(self.talent_tiers_enabled >> tier & 1),
            ("SetTalentTierEnabled", [tier @ 0..=31, enabled]) => {
                // The enabled argument is a bool byte (`test dl, dl`).
                if *enabled & 0xff != 0 {
                    self.talent_tiers_enabled |= 1 << tier;
                } else {
                    self.talent_tiers_enabled &= !(1 << tier);
                }
                Ok(0)
            }
            ("SetTalentTreeHeroLevel", [player, level]) => {
                if *player > 15 {
                    return Err(
                        "SetTalentTreeHeroLevel player above 15 reaches the script error 0x20b8efd"
                            .into(),
                    );
                }
                if self.talent_tree_levels[*player as usize] != *level {
                    self.talent_tree_levels[*player as usize] = *level;
                    let allies = self.view().alliance_mask(5, *player);
                    if let Some(&(representative, _)) = self
                        .ai_team_representatives
                        .iter()
                        .find(|(entry, _)| allies >> entry & 1 != 0)
                    {
                        self.talent_tree_levels[representative as usize] = *level;
                    }
                }
                Ok(0)
            }
            // 0x204f840: no unit -> 0; otherwise the charge node for the link in the unit's
            // container (0xb777d0 / 0xb77de0, node +0x1c). Containers are created only by
            // 0xb777f0 (charge use, UnitAddChargeUsed); every loop-1 snapshot (snapshot_04..07,
            // 273 unit handles) has none, and the host ports no creator yet, so the node is absent.
            ("UnitGetChargeUsed", [_, link]) => {
                objects.string(*link)?;
                Ok(0)
            }
            // 0x2058580: no unit -> false; then the state's field (jump table 0x2058818).
            ("UnitTestState", [handle, state]) => {
                let Some(unit) = self.units.get(*handle) else {
                    return Ok(0);
                };
                match state {
                    // The behavior states SuppressAttack, Stasis and Hallucination: +0x14d & 0x80, +0x149 & 4,
                    // +0x148 & 0x10.
                    5 | 6 | 7 => {
                        let name = ["SuppressAttack", "Stasis", "Hallucination"][*state as usize - 5];
                        let enabled = unit.buffs.values().flatten().filter(|stack| stack.state == 0);
                        Ok(u32::from(enabled.into_iter().any(|stack| stack.flags.get(name) == Some(&true))))
                    }
                    // c_unitStateInvulnerable: bit 38 of +0x30 (0x2058633).
                    8 => Ok(u32::from(self.view().unit_filter_bit(unit, "Invulnerable")?)),
                    // +0x4c > 0, +0x3c & 0x10 or +0x41 & 0x10: grid element bit 31 (0x9a8520).
                    10 => Ok(u32::from(unit.grid_flags() & 8 != 0)),
                    // +0x38 & 2. Only loading into a transport sets it; this world has no transports.
                    14 => Ok(0),
                    // +0x39 & 6.
                    22 => Ok(u32::from(!unit.is_alive())),
                    _ => Err(format!("unit state {state} needs live gameplay evaluation")),
                }
            }
            ("UnitIsAlive", [handle]) => Ok(u32::from(
                self.units.get(*handle).is_some_and(Unit::is_alive),
            )),
            // 0x204faf0 reads the motion goal (+0xd0 at 0xb806c0). 0x9badb0 copies
            // the position there on creation; the mover bytes keep it afterwards.
            ("UnitGetGoalPosition", [handle]) if self.motion.as_ref().is_some_and(|m| m.has_mover(*handle)) => {
                let goal = self.motion.as_ref().expect("checked above").goal(*handle)?.expect("mover checked above");
                let unit = self.units.get(*handle).ok_or("mover of a removed unit")?;
                objects.create(Object::PointWithFacing { position: [goal[0], goal[1], 0], facing: unit.facing })
            }
            ("UnitGetPosition" | "UnitGetGoalPosition", [handle]) => match self.units.get(*handle) {
                Some(unit) => objects.create(Object::PointWithFacing {
                    position: [unit.position[0], unit.position[1], 0],
                    facing: unit.facing,
                }),
                None => Ok(0),
            },
            ("UnitGetFacing", [handle]) => {
                let Some(unit) = self.units.get(*handle) else {
                    return Ok(0);
                };
                Ok((((unit.facing - 0x2001) << 17 >> 17) + 1).wrapping_mul(45) as u32)
            }
            ("UnitSetFacing", [handle, angle, 0]) => {
                if let Some(unit) = self.units.get_mut(*handle) {
                    unit.facing = galaxy_natives::unit_create_angle(*angle as i32);
                }
                Ok(0)
            }
            ("UnitSetOwner", [unit, owner, color]) => {
                let mut host = OwnerChange {
                    units: &mut self.units,
                    error: None,
                };
                galaxy_natives::unit_set_owner(&mut host, *unit, *owner, *color != 0);
                host.error.map_or(Ok(0), |error| Err(format!("{error:?}")))
            }
            // `CameraSetChannel` (`0x207c770 -> 0x7d6310`): binds a unit model's camera to a client
            // camera channel only when the local viewer matches `player` (`0x7d6260`). Headless
            // simulation has no local viewer (`0x10`) and no channel getters exist.
            ("CameraSetChannel", [player, _unit, camera, _channel, _duration]) => {
                camera_set_channel(*player, *camera, objects)
            }
            (
                "TransmissionSendForPlayer",
                [group, source, target, portrait_actor, portrait_anim, sound, _speaker, _subtitle, duration, duration_type, wait, source_player],
            ) => self.send_transmission(
                thread, *group, *source, *target, *portrait_actor, *portrait_anim, *sound, *duration, *duration_type,
                *wait, *source_player, 0, objects,
            ),
            (
                "TransmissionSendForPlayerSelect",
                [group, source, target, portrait_actor, portrait_anim, sound, _speaker, _subtitle, duration, duration_type, wait, source_player, select],
            ) => self.send_transmission(
                thread, *group, *source, *target, *portrait_actor, *portrait_anim, *sound, *duration, *duration_type,
                *wait, *source_player, if *select != 0 { 2 } else { 0 }, objects,
            ),
            ("TransmissionLastSent", []) => Ok(self.transmission_last.get(&thread).copied().unwrap_or(0)),
            ("TransmissionClear", [id]) => {
                self.transmissions.clear(*id);
                Ok(0)
            }
            ("TransmissionClearAll", []) => {
                self.transmissions.clear_all();
                Ok(0)
            }
            ("TransmissionClearGroup", [group]) => {
                if let Some(Object::PlayerGroup(mask)) = objects.get(*group) {
                    self.transmissions.clear_group(u32::from(*mask));
                }
                Ok(0)
            }
            ("TransmissionIsComplete", [id]) => Ok(u32::from(self.transmissions.is_complete(*id))),
            ("TransmissionPlayerHasActiveTransmission", [player]) => {
                Ok(u32::from(*player <= 15 && self.transmissions.player_has_active(*player)))
            }
            ("TransmissionWait", [id, _]) => {
                if self.transmissions.is_complete(*id) {
                    Ok(0)
                } else {
                    Err("transmission suspension needs replay completion inputs".into())
                }
            }
            // 0x20db870: options 0 and 1 go to 0x9f13c0; another only logs.
            ("TransmissionSetOption", [option, value]) => {
                if *option <= 1 {
                    self.transmissions.set_option(*option, *value != 0);
                }
                Ok(0)
            }
            _ => self.presentation.invoke(thread, name, args, objects)
                .inspect(|_| self.manager_crc.record(name, args, objects)),
        }
    }
}

/// `UnitGetTag` (`0x2004f14 -> 0x2051db0`): the Galaxy unit handle is the unit's 32-bit tag and is
/// returned unchanged without dereferencing live, dead, or null state.
fn unit_get_tag(handle: u32) -> u32 {
    handle
}

/// Validates `CameraSetChannel` (`0x207c770 -> 0x7d6310`) player (`0..=15`) and non-null camera name;
/// mutating a local viewer's camera channel (`0x7d6260`) is a no-op in headless replay playback.
fn camera_set_channel(player: u32, camera: u32, objects: &Objects) -> Result<u32, String> {
    if player > 15 {
        return Err("CameraSetChannel player above 15 reaches the script error in 0x207c770".into());
    }
    if camera == 0 {
        return Err("CameraSetChannel null camera reaches the script error in 0x207c770".into());
    }
    objects.string(camera)?;
    Ok(0)
}

impl Lane {
    /// 0x1d37930 and 0x1d38a20, back off from the outermost friendly gate.
    fn staging_point(&self, units: &UnitPool, team: u32, low_side: bool, distance: i32) -> Result<[i32; 2], String> {
        let points = &self.waypoints;
        if points.len() < 2 || distance < 0 { return Err("0x1d38a20: invalid lane".into()); }
        let mut gates = Vec::new();
        for &(tag, kind) in &self.units {
            if kind != 2 { continue; }
            let gate = units.get(tag).ok_or("0x1d38a20: lost lane structure")?;
            if !gate.is_alive() { return Err("0x1d38a20: destroyed lane structure".into()); }
            if u32::from(gate.owner) == team {
                gates.push(closest_lane_waydist(points, gate.position));
            }
        }
        let dir = if low_side { -1 } else { 1 };
        let start = if low_side { gates.into_iter().min() } else { gates.into_iter().max() }
            .ok_or("0x1d38a20: missing friendly gate")?;
        let mut u = start;
        let mut idx = if dir > 0 { (u + 4095) >> 12 } else { u >> 12 };
        let at = |i: i32| points[i as usize];
        let length = |a: [i32; 2], b: [i32; 2]| engine_math::distance(a[0], a[1], b[0], b[1]);
        let mut left = distance;
        if u & 4095 != 0 {
            let len = length(at(idx), at(idx - dir));
            if len <= 0 { return Err("0x1d38a20: degenerate waypoint segment".into()); }
            let partial = length(lane_point(points, u), at(idx));
            u += engine_math::mul(dir * partial.min(left), 0x1000000 / len);
            left -= partial;
        }
        while left > 0 {
            let next = idx + dir;
            if !(0..points.len() as i32).contains(&next) { return Ok(at(idx)); }
            let len = length(at(idx), at(next));
            if len <= 0 { return Err("0x1d38a20: degenerate lane".into()); }
            u += dir * ((i64::from(left.min(len)) << 12) / i64::from(len)) as i32;
            left -= len;
            idx = next;
        }
        Ok(lane_point(points, u.clamp(0, (points.len() as i32 - 1) << 12)))
    }
}

/// 0x1d37e50 truncates the two products separately.
fn lane_point(points: &[[i32; 2]], u: i32) -> [i32; 2] {
    let a = points[(u >> 12) as usize];
    let b = points[((u + 4095) >> 12) as usize];
    let t = u & 4095;
    std::array::from_fn(|i| engine_math::mul(a[i], 4096 - t).wrapping_add(engine_math::mul(b[i], t)))
}

/// Fixed-point 20.12 projection parameter `t` in `[0, 0x1000]` of `p` onto segment `a -> b` (`0x30d4d0`).
fn project_point_on_segment(a: [i32; 2], b: [i32; 2], p: [i32; 2]) -> i32 {
    let dx = i64::from(b[0].wrapping_sub(a[0]));
    let dy = i64::from(b[1].wrapping_sub(a[1]));
    let len2 = (((dx * dx) >> 12) as i32).wrapping_add(((dy * dy) >> 12) as i32);
    if len2 != 0 {
        let px = i64::from(p[0].wrapping_sub(a[0]));
        let py = i64::from(p[1].wrapping_sub(a[1]));
        let dot = (((py * dy) >> 12) as i32).wrapping_add(((px * dx) >> 12) as i32);
        if dot > 0 {
            if len2 <= dot {
                return 0x1000;
            }
            return ((i64::from(dot) << 12) / i64::from(len2)) as i32;
        }
    }
    0
}

/// Closest waydist (in 20.12 waypoint-index units) along `waypoints` to `p` (`0x1d37f00`).
fn closest_lane_waydist(waypoints: &[[i32; 2]], p: [i32; 2]) -> i32 {
    let count = waypoints.len();
    if count < 2 {
        return 0;
    }
    let mut best_idx = 0usize;
    let mut best_d2 = i32::MAX;
    for (idx, &w) in waypoints.iter().enumerate() {
        let d2 = engine_math::distance_squared(p[0], p[1], w[0], w[1]);
        if d2 < best_d2 {
            best_d2 = d2;
            best_idx = idx;
        }
    }
    if best_idx == 0 {
        return project_point_on_segment(waypoints[0], waypoints[1], p);
    }
    let anchor = (best_idx as i32) * 0x1000;
    if best_idx == count - 1 {
        return anchor - project_point_on_segment(waypoints[best_idx], waypoints[best_idx - 1], p);
    }
    let t_next = project_point_on_segment(waypoints[best_idx], waypoints[best_idx + 1], p);
    let t_prev = project_point_on_segment(waypoints[best_idx], waypoints[best_idx - 1], p);
    let seg_d2 = |other: [i32; 2], t: i32| -> i32 {
        let t = i64::from(t);
        let inv = 0x1000 - t;
        let cur = waypoints[best_idx];
        let dx = i64::from(
            p[0].wrapping_sub(((i64::from(other[0]) * t) >> 12) as i32)
                .wrapping_sub(((i64::from(cur[0]) * inv) >> 12) as i32),
        );
        let dy = i64::from(
            p[1].wrapping_sub(((i64::from(other[1]) * t) >> 12) as i32)
                .wrapping_sub(((i64::from(cur[1]) * inv) >> 12) as i32),
        );
        (((dx * dx) >> 12) as i32).wrapping_add(((dy * dy) >> 12) as i32)
    };
    if seg_d2(waypoints[best_idx + 1], t_next) < seg_d2(waypoints[best_idx - 1], t_prev) {
        anchor + t_next
    } else {
        anchor - t_prev
    }
}

/// Evaluates `AILaneWaypointCalcClosestDataForLane` (`0x1cfcab0` -> `0x1d37d70` -> `0x1d37f00`)
/// over a lane's waypoints for a live 2D point.
fn calc_closest_lane_data(waypoints: &[[i32; 2]], p: [i32; 2]) -> LaneClosestData {
    if waypoints.is_empty() {
        return LaneClosestData {
            lane: 0,
            query: p,
            closest_index: 0,
            secondary_index: 0,
            closest_point: p,
            closest_dist: i32::MAX,
        };
    }
    let waydist = closest_lane_waydist(waypoints, p);
    let u = waydist as u32;
    let [cx, cy] = lane_point(waypoints, waydist);

    let rounded = if (u & 0xfff) > 0x7ff {
        u.wrapping_add(0xfff)
    } else {
        u
    };
    let closest_index = rounded >> 12;
    let secondary_index = if closest_index == 0 {
        u32::from(waypoints.len() != 1)
    } else if closest_index == (waypoints.len() as u32) - 1
        || (u & 0xfff).wrapping_sub(1) > 0x7fe
    {
        closest_index - 1
    } else {
        closest_index + 1
    };
    let closest_dist = engine_math::distance(p[0], p[1], cx, cy);
    LaneClosestData {
        lane: 0,
        query: p,
        closest_index,
        secondary_index,
        closest_point: [cx, cy],
        closest_dist,
    }
}

#[cfg(test)]
mod tests {
    use super::{calc_closest_lane_data, camera_set_channel, unit_get_tag, LaneClosestData};
    use hots_replay_core::galaxy_runtime::{Object, Objects};

    #[test]
    fn score_delta_uses_sample_boundaries_and_last_write() {
        let mut history = super::ScoreHistory::default();
        history.set(1024, 3);
        history.set(4096, 5);
        history.set(4096, 8);
        history.set(8193, 13);
        assert_eq!(history.delta(4095, 1, 2).unwrap(), 0);
        assert_eq!(history.delta(8193, 1, 2).unwrap(), 8);
        assert_eq!(history.delta(12288, 1, 2).unwrap(), 5);
        assert!(history.delta(1, 0, 3).is_err());
    }

    #[test]
    fn unit_get_tag_returns_handle_for_live_stale_and_null_units() {
        assert_eq!(unit_get_tag(0), 0);
        assert_eq!(unit_get_tag((3 << 22) | 1), (3 << 22) | 1);
        assert_eq!(unit_get_tag(u32::MAX), u32::MAX);
    }

    #[test]
    fn camera_set_channel_validates_player_and_camera_name() {
        let mut objects = Objects::default();
        let camera = objects
            .create(Object::String("Camera01".into()))
            .expect("string handle");
        assert_eq!(camera_set_channel(1, camera, &objects), Ok(0));
        assert!(camera_set_channel(16, camera, &objects).is_err());
        assert!(camera_set_channel(1, 0, &objects).is_err());
    }

    #[test]
    fn calc_closest_lane_data_projects_and_selects_adjacent_waypoints() {
        let waypoints = [
            [0, 0],
            [10 * 4096, 0],
            [20 * 4096, 10 * 4096],
        ];
        // Near first segment at (2.5, 4.0): closest_point (2.5, 0.0), closest_index 0, secondary 1, dist 4.0
        assert_eq!(
            calc_closest_lane_data(&waypoints, [2 * 4096 + 2048, 4 * 4096]),
            LaneClosestData {
                lane: 0,
                query: [2 * 4096 + 2048, 4 * 4096],
                closest_index: 0,
                secondary_index: 1,
                closest_point: [2 * 4096 + 2048, 0],
                closest_dist: 4 * 4096,
            }
        );
        // Past 0.5 along segment 0->1 at (7.5, 4.0): rounds up to closest_index 1, secondary 0
        assert_eq!(
            calc_closest_lane_data(&waypoints, [7 * 4096 + 2048, 4 * 4096]),
            LaneClosestData {
                lane: 0,
                query: [7 * 4096 + 2048, 4 * 4096],
                closest_index: 1,
                secondary_index: 0,
                closest_point: [7 * 4096 + 2048, 0],
                closest_dist: 4 * 4096,
            }
        );
        // Empty lane keeps query point and i32::MAX dist
        assert_eq!(
            calc_closest_lane_data(&[], [3 * 4096, 5 * 4096]),
            LaneClosestData {
                lane: 0,
                query: [3 * 4096, 5 * 4096],
                closest_index: 0,
                secondary_index: 0,
                closest_point: [3 * 4096, 5 * 4096],
                closest_dist: i32::MAX,
            }
        );
    }
}

impl replay_effects::Effects<'_> {
    /// Shared 0x996c50 / 0x9badb0 path. Only Galaxy creates a last-created group.
    pub(super) fn allocate_created_unit(
        &mut self, kind: &str, player: u8, position: [i32; 2], facing: Option<i32>, creator: u32,
    ) -> Result<Option<u32>, String> {
        let startup = self.view.startup;
        let settings = self.view.spawn.ok_or("unit creation needs the live player catalog")?;
        let vitals = startup.unit_vitals(kind).map_err(|error| error.to_string())?;
        let mut grid_shape = startup.unit_grid_shape(kind)?;
        // 0x9a8520 copies CUnit +0xde bit 3 (EUnitFlag::Missile) to grid word bit 30.
        if startup.unit_flag(kind, "Missile")? {
            grid_shape.1 |= 4;
        }
        let facing = startup.fixed_facing(kind)?.or(facing);
        let z = startup.unit_height(kind)?;
        let kind = kind.to_owned();
        let mut unit = Unit::new(
            kind.clone(),
            player,
            position,
            facing.unwrap_or(i32::MAX),
            vitals.clone(),
            grid_shape,
        );
        unit.z = z;
        ReplayNativeWorld::attach_fidget_config(startup, &mut unit)?;
        unit.update_from = self.persistents_start_loop;
        unit.creator = (creator != 0).then_some(creator);
        if let Some(color) = settings.colors[usize::from(player)] {
            unit.color = color;
        }
        for (slot, field) in ["LifeStart", "ShieldsStart", "EnergyStart"]
            .into_iter()
            .enumerate()
        {
            let key = (
                u32::from(player),
                "unit".to_owned(),
                kind.clone(),
                field.to_owned(),
            );
            if let Some(text) = settings.catalog.get(&key) {
                unit.current_vitals[slot] = hots_replay_core::catalog_value::parse_fixed(text)
                    .ok_or_else(|| format!("invalid {kind}/{field} player catalog value"))?;
            }
        }
        for slot in 0..3 {
            if let Some(&value) = settings.vital_max.get(&(player, kind.clone(), slot)) {
                let start = ["LifeStart", "ShieldsStart", "EnergyStart"][slot];
                if slot < 2 && [vitals.life_start, vitals.shields_start][slot]
                    .is_none()
                    && !settings.catalog.contains_key(&(
                        u32::from(player),
                        "unit".to_owned(),
                        kind.clone(),
                        start.to_owned(),
                    ))
                {
                    unit.current_vitals[slot] = value;
                }
                unit.set_vital_max(slot, value);
            }
        }
        let Some(tag) = self.units.allocate_unplaced(unit) else {
            return Ok(None);
        };
        // 0x9badb0 chooses an unspecified facing before the actor seed.
        if facing.is_none() {
            let angle = self.streams[ACTOR_STREAM as usize].random_fixed(self.table, 0, 0x8000);
            self.units.get_mut(tag).expect("fresh unit").facing = angle;
        }
        let seed = self.streams[ACTOR_STREAM as usize].next(self.table);
        self.units.get_mut(tag).expect("fresh unit").actor_seed = Some(seed);
        // 0x9badb0: type behaviors (0xa40340) first, the grid insert (0x9a8fa0) after them.
        self.add_type_behaviors(tag)?;
        self.units.place_in_grid(tag);
        // 0x9badb0 then raises event 0x2e (0xadd2b0, at 0x9bba87) with the creator `spec+0x50`: UnitCreate
        // (0x205dfd0) copies its 7th argument there ([rbp+0xa20] -> [rbp-0x70]); no ability or behavior made it.
        self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::UnitCreated(
            hots_replay_core::galaxy_runtime::UnitCreated { creator, unit: tag, abil: None, behavior: None },
        ));
        // 0x9bbc01: a type with FlagArray[CreateAITreeOnSpawn] (link +0xe2 & 0x10) and an AIThinkTree (record
        // +0x110) gets its instance with period 4 (0x1cf0320).
        if startup.unit_flag(&kind, "CreateAITreeOnSpawn")? {
            let path = unit_ai_tree(startup, &kind)?;
            if !path.is_empty() {
                self.units.register_ai_tree(tag, path, 4);
            }
        }
        Ok(Some(tag))
    }

    fn add_type_behaviors(&mut self, tag: u32) -> Result<(), String> {
        let catalog = self.catalog;
        let Some(unit) = self.units.get(tag) else {
            return Ok(());
        };
        let kind = unit.unit_type.clone();
        self.change_type_behaviors(tag, None, &kind)?;
        let (_, layers) = catalog.record_layers("unit", &kind)?;
        // Direct Create links only. Run their normal validators and selectors in creation order.
        if let Some(effect) = layers.iter().rev().find_map(|r| super::script_field(r, "EffectArray[Create]")) {
            if catalog.record_layers("effect", effect).is_ok_and(|(class, _)| class == "CEffectAddTrackedUnit") {
                self.run_effect(effect, replay_effects::Context { caster: tag, source: tag, target: tag, node: 0 })?;
            }
        }
        Ok(())
    }

    /// `0xa40340(unit, old, new)`: the `BehaviorArray` links of `new` (empty and invalid ones skipped, `0x5f2290`)
    /// counted in the order of their first slot, those of `old` counting down; the unit's behaviors of the links
    /// below 0 would go (`0xa57c80`, not ported here: fails closed), the links above 0 get as many adds in the order
    /// of their first slot (sort `0xa3f1b0` on the entry's `+0x1c`).
    pub(super) fn change_type_behaviors(&mut self, tag: u32, old: Option<&str>, new: &str) -> Result<(), String> {
        let catalog = self.catalog;
        let behaviors = |kind: &str| -> Result<Vec<String>, String> {
            let (_, layers) = catalog.record_layers("unit", kind)?;
            Ok(super::ScriptCatalog::array_slots(&layers, "BehaviorArray")?
                .values()
                .filter_map(|slot| slot.attribute("Link"))
                .filter(|link| !link.is_empty() && catalog.contains("behavior", link) == Some(true))
                .map(str::to_owned)
                .collect())
        };
        let mut table: Vec<(String, i32)> = Vec::new();
        let count = |table: &mut Vec<(String, i32)>, link: String, by: i32| {
            match table.iter_mut().find(|(name, _)| *name == link) {
                Some((_, count)) => *count += by,
                None => table.push((link, by)),
            }
        };
        for link in behaviors(new)? {
            count(&mut table, link, 1);
        }
        if let Some(old) = old {
            for link in behaviors(old)? {
                count(&mut table, link, -1);
            }
        }
        if let Some((link, _)) = table.iter().find(|(_, count)| *count < 0) {
            return Err(format!("0xa40340: type behavior {link} of {} leaving on a type change (0xa57c80) is not \
                ported", old.unwrap_or_default()));
        }
        let links: Vec<(String, u32)> = table.into_iter().filter(|(_, count)| *count > 0)
            .map(|(link, count)| (link, count as u32)).collect();
        for (link, count) in links {
            let class = catalog.record_layers("behavior", &link)?.0;
            if class != "CBehaviorBuff" {
                // The first add starts the behavior (vt+0x68), whose 0xa96540 adds its count (0xa96671).
                let owner = self.units.get(tag).map_or(0x10, |unit| unit.owner);
                for _ in 0..count {
                    self.units.create_behavior_crc(
                        catalog, owner, tag, &link, class, self.persistents_start_loop,
                    )?;
                }
                self.units.tech_event("behavior+", &link);
                let unit = self.units.get_mut(tag).expect("new unit");
                unit.tech_behaviors += 1;
                if old.is_some() && !unit.type_change_behaviors.contains(&link) {
                    unit.type_change_behaviors.push(link.clone());
                }
                // Each class's OnAdd raises Create through 0xa96540 (callers 0xb1fe10, 0xbfd3f0, 0xc10290, ...);
                // which OnAdd belongs to which class is not mapped here.
                for _ in 0..count {
                    self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Behavior(hots_replay_core::galaxy_runtime::BehaviorChange {
                        caster: 0,
                        unit: tag,
                        behavior: link.clone(),
                        kind: 0,
                        unported: Some("the behavior class's OnAdd (0xa96540 callers)"),
                        categories: catalog.behavior_category_bits(&link)?,
                        category: None,
                    }));
                }
                if class == "CBehaviorVeterancy" {
                    // The veterancy start 0xbfd3f0 (vt+0x68) runs 0xbfe480(behavior, 0) after 0xa96540 (0xbfd5e9),
                    // which raises the experience event (0xbfe67a -> 0xbfe270) whatever the delta.
                    let player = self.units.get(tag).expect("new unit").owner;
                    self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Experience {
                        unit: tag,
                        player,
                        delta: 0,
                    });
                }
            }
            match class {
                "CBehaviorBuff" => {}
                "CBehaviorPathingTypeProbes" => {
                    self.units.get_mut(tag).ok_or("missing probe unit")?.pathing_probes.push((link, 0));
                    continue;
                }
                "CBehaviorUnitTracker" => {
                    replay_effects::add_unit_tracker(catalog, self.units, tag, &link, count)
                        .map_err(|error| format!("type behavior {link} of a new unit: {error}"))?;
                    continue;
                }
                "CBehaviorCreepSource" => {
                    let game_loop = self.persistents_start_loop.saturating_sub(1);
                    self.attach_creep_source(tag, &link, count, game_loop, hots_replay_core::tick::TICK << 4)
                        .map_err(|error| format!("type behavior {link}: {error}"))?;
                    continue;
                }
                _ => continue,
            }
            let start_loop = self.persistents_start_loop;
            for _ in 0..count {
                replay_effects::add_buff(
                    catalog,
                    self.table,
                    self.streams,
                    self.units,
                    self.objects,
                    self.view,
                    self.persistents,
                    start_loop,
                    tag,
                    &link,
                    BuffSource::Unit(tag),
                )
                .map_err(|error| format!("type behavior {link} of a new unit: {error}"))?;
            }
        }
        Ok(())
    }

}

/// Unit order and ability events (`0xadcda0`, `0xadd670`, `0xadcf30`) go to the engine's one event queue
/// (`0xac1370`) in the order they are raised, with the world's other events; the rest wait for the replay's
/// fail-closed check (their dispatch is not ported).
fn route_script_events(
    queue: &mut Vec<hots_replay_core::galaxy_runtime::WorldEvent>,
    held: &mut Vec<(hots_replay_core::galaxy_runtime::ScriptEvent, String)>,
    events: &mut Vec<(hots_replay_core::galaxy_runtime::ScriptEvent, String)>,
) {
    use hots_replay_core::galaxy_runtime::{ScriptEvent, WorldEvent};
    for (event, what) in events.drain(..) {
        match event {
            ScriptEvent::UnitAbility { .. } | ScriptEvent::UnitOrder { .. } | ScriptEvent::UnitBecomesIdle { .. } => {
                queue.push(WorldEvent::Script(event))
            }
            _ => held.push((event, what)),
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
