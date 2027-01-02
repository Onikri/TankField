use super::UnitCatalogVitals;
use hots_replay_core::{
    galaxy_natives::MAX_PLAYER,
    grid_element,
    random::{EngineRandom, RandomTable},
    unit_free::TAG_LOW,
    unit_grid::{CircleSearch, GridElement, UnitGrid, UnitList, BIG_RADIUS},
    unit_pass::{self, Timer},
    unit_timer::WeightedTimer,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

/// `SModification` vital fields (`0xa9a9e0`): `VitalMaxArray` (`+0x8d8`), `VitalMaxFractionArray`
/// (`+0x938`), `VitalMaxAdditiveMultiplierArray` (`+0x998`), `VitalRegenArray` (`+0x9f8`),
/// `VitalRegenMultiplier` (`+0xa58`), `VitalMaxIncreaseAffectsCurrentArray` (`+0x8d0`),
/// `VitalMaxDecreaseAffectsCurrentArray` (`+0x8d1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct VitalModifications {
    pub max_add: [i32; 3],
    pub max_fraction: [i32; 3],
    pub max_multiplier: [i32; 3],
    pub regen_add: [i32; 3],
    pub regen_multiplier: [i32; 3],
    pub increase_affects_current: [bool; 3],
    pub decrease_affects_current: [bool; 3],
}

/// Runtime state of a `CBehaviorTokenCounter` instance (`0xc38dd0`, `0xc39720`, `0xc39ed0`,
/// `0xc393a0`): current count (`+0xc0`), previous count (`+0xc4`), `at_max` (`+0xc8`), and
/// `at_min` (`+0xca`) in 20.12 fixed point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TokenCounterState {
    pub value: i32,
    pub previous: i32,
    pub at_max: bool,
    pub at_min: bool,
}

/// A `CBehaviorUnitTracker` (class 2) of a unit (constructor `0xb1cff0`, vtable `0x26e87c8`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct UnitTrackerState {
    /// Place in the unit's behavior update list, from the counter buff stacks use (`0xa5a570` order).
    pub id: u64,
    /// Tracked unit tags, oldest first: 8 inline slots (`+0x8` count, `+0x10`) then the overflow array
    /// (`+0x30` count, `+0x40`); appends go last (`0xb1fda0`) and removals keep the order (`0xb20400`).
    pub tracked: Vec<u32>,
    /// `UseSharedList`: the tracker reads and writes the shared list of its link (`+0x110`, `0xb1fc40`) instead.
    pub shared: bool,
}

// 0x9909b0 assigns the next fresh high index and generation one.
// Index 0x3ff is the engine's null index.
pub(super) const UNIT_CAPACITY: u16 = 0x3ff;

/// Idle turret state relative to its starting facing (0xc21cc0).
#[derive(Clone)]
pub(super) struct TurretTimer {
    catalog: String,
    parameters: WeightedTimer,
    left: i32,
    turn: Option<(i32, i32)>,
    offset: i32,
    pub(super) reset: Option<(bool, i32)>,
    target: Option<i32>,
}

impl TurretTimer {
    pub(super) fn new(catalog: String, parameters: WeightedTimer, turn: Option<(i32, i32)>) -> Self {
        Self { catalog, parameters, left: 0, turn, offset: 0, reset: None, target: None }
    }

    fn wrap(angle: i32) -> i32 {
        ((angle.wrapping_sub(1) << 17) >> 17) + 1
    }

    /// 0xc21cc0 returns after turning back toward YawStart. The idle
    /// timer and the pending fidget target both survive that tick.
    fn returning_to_idle(&mut self, moving: bool) -> bool {
        let Some((requires_move, rate)) = self.reset else { return false };
        if (requires_move && !moving) || self.offset == 0 { return false; }
        let limit = rate.abs();
        self.offset = Self::wrap(self.offset + Self::wrap(-self.offset).clamp(-limit, limit));
        self.reach_target();
        true
    }

    /// 0xc22b0a: after the turn of 0xc227d0, a yaw equal to the fidget target (`+0x44`) clears the pending flag (`+0x48 & 8`).
    fn reach_target(&mut self) {
        if self.target == Some(self.offset) {
            self.target = None;
        }
    }

    fn advance(&mut self, step: i32, stream: &mut EngineRandom, table: &RandomTable) -> Result<bool, String> {
        let action = self.parameters.advance(&mut self.left, step, stream, table);
        match action {
            Some(3) => {
                // 0xc21f1c draws the direction even when TurnAngle is zero.
                let (angle, _) = self.turn.ok_or("incomplete turret fidget turn configuration")?;
                let sign = (stream.next(table) & 1) as i32 * 2 - 1;
                self.target = Some(Self::wrap(self.offset + sign * angle));
            }
            _ => {}
        }
        // 0xc22d60 takes the shortest signed arc and limits this tick's turn.
        if let (Some(target), Some((_, rate))) = (self.target, self.turn) {
            let limit = rate.abs();
            self.offset = Self::wrap(self.offset + Self::wrap(target - self.offset).clamp(-limit, limit));
            self.reach_target();
        }
        Ok(action == Some(0))
    }
}

/// One unit creation/removal that changes the owner's built-in player score
/// values (`EScoreValue` 13..19 units, 20..26 structures; `0x9e73a0`/`0x9e9140`).
#[derive(Clone)]
pub(super) enum ScoreUnitEvent {
    Added { owner: u8, unit_type: String },
    Removed { owner: u8, unit_type: String },
}

#[derive(Clone)]
pub(super) struct Unit {
    /// `+0x18`: the type; a morph changes it only when the unit completes (`0x9b9550`).
    pub unit_type: String,
    /// `+0x20` the type a morph is changing the unit to (`0x9b9470`) and the aspects already read from it
    /// (`+0x39`: 0x20 Abils, 0x40 Actor, 0x80 Collide; `+0x3a` 1 Facing, 2 Mover, 4 Stats, here bits 0..5 in the
    /// order of `EAbilMorphSection`).
    pub morph: Option<(String, u8)>,
    /// The disable counts of the unit's abilities (`abil+0x34`, `0xb12d10` / `0xb12440`), by link; an ability with a
    /// count is out of the unit's ability set `+0x140 -> +0x40` (no tick, no command).
    pub ability_disables: BTreeMap<String, u16>,
    /// `abil+0x32` by link: raised by `CAbilMorph`'s vt+0x188 (`0xb12a30`, the first disable), which also suppresses
    /// the ability once (`0xb12ef0(abil, 0)`: `+0x31` up, see [`Unit::ability_suppression`]).
    pub ability_locks: BTreeMap<String, u8>,
    pub owner: u8,
    pub color: u8,
    pub position: [i32; 2],
    /// Diagnostic `unit + 0x6c` (`z`) carried by the map placement (0 for
    /// script-created units). The simulation keeps flight height separately.
    pub z: i32,
    /// `+0x68` of a unit its missile mover carries (`0x99b360`); `None` stands on the ground.
    pub flight_height: Option<i32>,
    /// The unit is the missile of a launch itself (`+0x3d & 0x40`).
    pub flying: bool,
    pub facing: i32,
    pub vitals: UnitCatalogVitals,
    pub current_vitals: [i32; 3],
    /// `+0x2a4` while `+0x3b` bit 3 is set: the time since the unit took damage (`0xa89d60`, advanced by `0x999160`).
    pub damage_taken_time: Option<i32>,
    /// `+0x2a0` while `+0x42` bit 6 is set: the time since it dealt damage.
    pub damage_dealt_time: Option<i32>,
    /// Live vital maxima (`+0x220`, `+0x224`, `+0x228`), initialized and recomputed by `0xaabf10`.
    pub max_vitals: [i32; 3],
    /// `SModification.VitalMaxArray` aggregate (`+0x238`, `+0x23c`, `+0x240`), initially 0 (`0x98fee0`).
    pub vital_max_flat: [i32; 3],
    /// `SModification.VitalMaxFractionArray` aggregate (`+0x244`, `+0x248`, `+0x24c`), initially `0x1000` (`0x9badb0`).
    pub vital_max_fraction: [i32; 3],
    /// `SModification.VitalMaxAdditiveMultiplierArray` aggregate (`+0x250`, `+0x254`, `+0x258`), initially `0x1000` (`0x9badb0`).
    pub vital_max_multiplier: [i32; 3],
    /// `SModification.VitalRegenArray` aggregate (`+0x25c`, `+0x260`, `+0x264`), initially 0 (`0x98fee0`).
    pub vital_regen_flat: [i32; 3],
    /// `SModification.VitalRegenMultiplier` aggregate (`+0x268`, `+0x26c`, `+0x270`), initially `0x1000` (`0x9badb0`).
    pub vital_regen_multiplier: [i32; 3],
    pub lifecycle_flags: u8,
    pub removal_timer: Option<i32>,
    pub custom_values: Vec<i32>,
    pub actor_seed: Option<u32>,
    pub buffs: BTreeMap<String, Vec<BuffStack>>,
    /// Abilities and non-buff behaviors holding a tech tree count for the owner (see `UnitPool::tech_epoch`).
    pub tech_abilities: u16,
    pub tech_behaviors: u16,
    /// Non-buff behaviors a type change gave the unit (`0xa40340(unit, old, new)` adds the links of `new` above
    /// those of `old`), held from that add on whatever `unit_type` says: the Stats aspect that moves the type comes
    /// later in the morph. A type change never takes one away here (`0xa57c80` fails closed), so the unit holds
    /// the links of its type plus these (see `replay_effects::unit_type_behavior_links`).
    pub type_change_behaviors: Vec<String>,
    /// The unit holds its owner's unit count (`0x9ba850` on creation with `spec+0x18` bit 2, complete, `+0x38 |= 0x20`;
    /// left by `0x9bbd80` / `0x9bbe90`). See `UnitPool::unit_count`.
    pub in_tech_count: bool,
    /// `+0x98` and `+0x9c`: the game's order and effect numbers at the unit's creation (`0x9baee0`, `0x9baeec`).
    pub created_order: u32,
    pub created_effect: u32,
    /// Empty behaviors await the second walk of 0xa5a570 in list order.
    pub pending_destroy: BTreeMap<u64, (String, u32)>,
    /// Already-applied active stack counts per behavior and caster slot (`CBehaviorBuff + 0x4a[0..17]`, `0xc13f80`).
    pub applied_buff_slots: BTreeMap<String, [u16; 17]>,
    /// The unit's cooldown list (`unit + 8` -> `+8`, see `cooldown_list`).
    pub cooldowns: super::cooldown_list::CooldownList,
    /// Per weapon link, the cooldown an effect gave the weapon (`+0x60`, bit 7 of `+0x50`; `0x9b8660`), counted down
    /// by `tick_weapons`; the weapons' own shots are not ported.
    pub weapon_cooldowns: BTreeMap<String, i32>,
    /// The weapons whose bit is set in the attack ability's mask `+0x88` (`0xbddc10` at the last scan or tick).
    pub active_weapons: std::collections::BTreeSet<String>,
    /// The unit's charge list (`unit + 8` -> `+0`, see `charge_list`); `None` until its abilities are registered, and
    /// for good when one of them is not modelled.
    pub charges: Option<super::charge_list::ChargeList>,
    /// The running orders' part of the counts `+0x4d` / `+0x4e` (`0x9b98c0`, `0x9b9980`), besides the behaviors'.
    pub order_suppression: i8,
    /// `+0x2c`: the unit that made it.
    pub creator: Option<u32>,
    pub tokens: BTreeMap<String, i32>,
    /// Velocity at the start of the behavior pass, after completed orders stop.
    pub velocity: [i32; 2],
    pub pathing_probes: Vec<(String, u32)>,
    /// Per-behavior runtime state for `CBehaviorTokenCounter` (`0xc38dd0`, `0xc39720`).
    pub token_counters: BTreeMap<String, TokenCounterState>,
    /// `CBehaviorUnitTracker` type behaviors of this unit by behavior link (`0xa40340` adds them).
    pub unit_trackers: BTreeMap<String, UnitTrackerState>,
    /// `CBehaviorCreepSource` behaviors of this unit, in the order they were added (`creep_world`).
    pub creep_sources: Vec<super::creep_world::CreepSourceSlot>,
    pub experience: BTreeMap<String, i32>,
    pub update_from: u32,
    pub fidget: (WeightedTimer, i32),
    pub turret_fidgets: Vec<TurretTimer>,
    radius: u32,
    grid_flags: u8,
    /// `CUnit.DeadRadius` (record `+0xf4`), taken when the unit is marked dying (`+0x39 & 6`).
    dead_radius: u32,
    /// The object's `Footprint` override (`+0x200`): a map placement's, else none.
    pub footprint: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(Clone)]
pub(super) struct BuffStack {
    /// Behavior +0x18, shared by all stacks of the same behavior.
    pub update_from: u32,
    pub behavior_id: u64,
    pub id: u64,
    pub caster: u32,
    pub caster_player: u8,
    pub duration: i32,
    pub remaining: i32,
    pub permanent: bool,
    pub enabled_while_dead: bool,
    pub shares_sight: bool,
    pub move_speed_factor: i32,
    pub basic_damage_fraction: i32,
    pub basic_damage_scaled: i32,
    pub heal_dealt_additive: [i32; 3],
    pub ability_damage_fraction: i32,
    pub sort_index: i32,
    pub categories: BTreeMap<String, bool>,
    pub flags: BTreeMap<String, bool>,
    /// Stack state byte `+0x4f` (0xc1bef0): 0 enabled, 1 disabled, 2 removed.
    pub state: u8,
    /// `BuffFlags` of the record (`+0x200`).
    pub buff_flags: u32,
    /// The record has a `DamageResponse` (unit event 8); no ported path deals damage yet.
    pub damage_response: bool,
    /// `+0x44`, `+0x48`: the shield used and its size (`0xa3f500`).
    pub shield: [i32; 2],
    /// The record authors `ArmorModification`: the stack answers the armor query 1 (`0xc157f0` ->
    /// `0xc177d0` case 1) and its `StackCount` feeds unit event 8 (`0xc161d0` -> `0xc16c20`). Both come only
    /// from damage, which no ported path deals yet.
    pub armor_modification: bool,
    /// The record has a `Modification.DeathResponse`, read only by the behavior event 10 handlers
    /// (`0xc161d0`, `0xa990f0`); no ported path delivers that event.
    pub death_response: bool,
    /// `Modification.AbilLinkDisableArray`: the ability links this stack's modification disables while enabled.
    pub ability_link_disables: Vec<String>,
    pub ability_link_enables: Vec<String>,
    /// `Modification.AbilClassDisableArray` / `AbilClassEnableArray`: ability class names (`EClassIdCAbil`)
    /// whose abilities get the `0xb12ef0` (+0x31) / `0xb13090` suppression counter while the stack is enabled.
    pub ability_class_disables: Vec<String>,
    pub ability_class_enables: Vec<String>,
    pub vital_modifications: VitalModifications,
    pub enable_effect: Option<String>,
    pub disable_effect: Option<String>,
    pub cancel_effect: Option<String>,
    pub final_effect: Option<String>,
    pub expire_effect: Option<String>,
    pub periodic: Option<PeriodicBuff>,
    pub remove_validators: Vec<String>,
    pub disable_validators: Vec<String>,
    /// The effect-tree node the stack keeps (`0xc1adf0`) and its ancestors, nearest first:
    /// `(effect +0x1a0, caster, source, target, explicit point)`. `node_chain_rooted`: the last entry is a root (`0xa57ad0`, parent 0);
    /// otherwise the chain above it is unknown (empty for a stack whose node was made outside a run).
    pub node_chain: Vec<(String, u32, u32, u32, Option<[i32; 3]>)>,
    pub node_chain_rooted: bool,
    pub channel: u32,
    /// The contexts of `node_chain` and the holder of the stack's own (see `context_life`).
    #[serde(skip)]
    pub(super) node_lives: Vec<super::context_life::Life>,
    #[serde(skip)]
    pub(super) context: Option<super::context_life::Hold>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PeriodicBuff {
    pub interval: i32,
    pub remaining: i32,
    pub limit: u32,
    pub count: u32,
    pub effect: Option<String>,
}

/// 0xb1f6b0 allocates in first-use order. A persistent list can outlive all its owners.
pub(super) struct SharedTracker {
    pub link: String,
    pub tracked: Vec<u32>,
    pub references: u32,
    pub persistent: bool,
}

impl UnitPool {
    pub fn ensure_tracker(&mut self, link: &str, persistent: bool) -> &mut SharedTracker {
        let index = self.shared_trackers.iter().position(|list| list.link == link).unwrap_or_else(|| {
            self.shared_trackers.push(SharedTracker {
                link: link.to_owned(), tracked: Vec::new(), references: 0, persistent,
            });
            self.shared_trackers.len() - 1
        });
        &mut self.shared_trackers[index]
    }

    pub fn tracker_tags(&self, tag: u32, link: &str) -> Option<&[u32]> {
        let state = self.get(tag)?.unit_trackers.get(link);
        if let Some(local) = state.filter(|s| !s.shared) {
            return Some(&local.tracked);
        }
        self.shared_trackers.iter().find(|list| list.link == link && (state.is_some() || list.persistent))
            .map(|list| list.tracked.as_slice())
    }
}

/// A `CEffectCancelOrder` (`0xc51a40`): the unit, its `AbilCmd` as ability and command index (`None` matches every
/// order), the flags (`+0x158`: Active, Queued, Uninterruptible) and `Count` (`+0xc`).
#[derive(Debug, Clone)]
pub(super) struct OrderCancel {
    pub unit: u32,
    pub command: Option<(String, u8)>,
    pub flags: u32,
    pub count: u32,
}

/// A hit whose target may answer it (`0x9b8fc0`).
pub(super) struct DamageHit {
    pub target: u32,
    pub source: u32,
    pub effect: String,
}

pub(super) struct UnitPool {
    slots: Vec<UnitSlot>,
    crc_allocations: u32,
    high: u16,
    pending_free: Vec<u16>,
    free: Vec<u16>,
    owners: [BTreeSet<u32>; MAX_PLAYER as usize + 1],
    list: UnitList,
    grid: UnitGrid,
    pub(super) new_ability_owners: Vec<u32>,
    next_buff_id: u64,
    /// Calls of `0xaaa800` with a non-zero change since the last native: the life / shield maximum
    /// handlers of `SModification` (`0xaa7490`, `0xaa75a0`, `0xaa7720`, `0xaa7840`, `0xaa7a40`) report a
    /// change there, which fires the trigger event 0x32 (`TriggerAddEventUnitProperty`, `0x204696c`)
    /// when a script subscribed to it (`0xa3b000`).
    pub property_events: u32,
    pub(super) regen_rates: BTreeMap<(u8, String), [super::regen::Rate; 3]>,
    /// Behavior change events (`0xadcf80`) raised since they were last handed to the Galaxy runtime.
    pub weapon_options: BTreeMap<(u32, String, String, String), String>,
    pub behavior_events: Vec<hots_replay_core::galaxy_runtime::WorldEvent>,
    pub shared_trackers: Vec<SharedTracker>,
    /// Free slots require the pool generation and free-list links (0xb1dd30).
    pub tracker_slot_retired: bool,
    /// The creep map `[0x3653728]` (built with the world, `0x97a2db`; the error says why this map has none).
    pub creep: Result<Box<super::creep::CreepMap>, String>,
    /// The marker record pool `0x2f72c00` (CRC word `+0xbc`): the cast orders' records and the effect nodes'.
    /// 0xaacd60 -> 0x9dfea0, cumulative per-owner score counters 0x24..0x26 in Q12.
    pub(super) vital_spent: [[i64; 3]; 16],
    /// `0x2f725f0`.
    pub(super) history: super::effect_history::EffectHistory,
    pub(super) revealers: super::revealer_pool::RevealerPool,
    /// `0x9dfea0`, per player: builtin score counters 0x1b, 0x1c (life and shields damaged), 0x1e, 0x1f (lost), Q12.
    pub(super) damage_scores: [[i64; 4]; 16],
    /// Player record `+0x34` / `+0x38`: the loops of the last damage dealt and taken (`0xa85df0`).
    pub(super) damage_times: [[i32; 2]; 16],
    /// Unit count changes for the player record's builtin score array (`+0x230`).
    pub(super) score_events: Vec<ScoreUnitEvent>,
    /// Custom score additions of effects (player, score, value), taken by the world (`0x9dff40`).
    pub(super) score_updates: Vec<(u32, String, i32)>,
    /// Hits whose `ResponseFlags` let the target answer them (`0x9b8fc0`), taken by the world.
    pub(super) damage_hits: Vec<DamageHit>,
    /// `CEffectCancelOrder` runs (`0xc51a40`) for the world's order queues, taken by the world.
    pub(super) order_cancels: Vec<OrderCancel>,
    /// `[0x34f0288]` (`0x993040`): the unit the walks of `0x999550` are at, 0 between them (the persistents pass
    /// `0xb58a50` runs without one). It decides whether a death ends at once (`0xaa952c`).
    pub(super) walked: u32,
    /// `[0x34f0281]`: the walk of the movers runs.
    pub(super) mover_walk: bool,
    /// Units whose death ended inside an effect: the world takes them out of the pathing and the regions.
    pub(super) left_world: Vec<u32>,
    /// Units that had a buff changing their dealt damage: bit 0 Basic, bit 1 Ability.
    pub(super) damage_modified: BTreeMap<u32, u8>,
    pub(super) markers: super::marker_pool::MarkerPool,
    /// Behavior pool `0x2f715c8` (CRC word 0x68): live behavior creation order and allocator state.
    pub(super) behavior_crc: super::behavior_pool::BehaviorPool,
    /// The living effect contexts (CRC word 0x70), the list `PersistentPool::contexts` also holds.
    pub(super) contexts: super::context_life::Contexts,
    /// Current replay loop (game_time / TICK), for node creation stamps and behavior gates.
    pub(super) crcw_loop: u32,
    /// The think tree manager `[0x3eb7c20]`'s instances (`+0x1e8`, `+0x1f0` of them, 0x20 bytes: program, locals,
    /// unit tag `+0x10`, period `+0x14`), in their order.
    pub ai_trees: Vec<AiTreeSlot>,
    /// The tech tree's change epoch (`[tech + 0x176c8]`, `0x98ea60` sets 1 at map init): every add (`0x9e7220`,
    /// unit `0x9e73a0`) and remove (`0x9e8fd0`, unit `0x9e9140`) of a unit, ability, behavior or upgrade count
    /// that resolves its link adds one. Replay checksums hash it as word +0x48 (`0x98c8f0`).
    pub tech_epoch: u32,
    /// The game object's `+0x94` (`0x978080`): one number per unit creation (`0x9badb0`), ability approach
    /// (`0xbac170`), missile start (`0xb3cda0`) and unit teleport (`0x998cc0`).
    pub order_counter: u32,
    /// Current cast head, also visible while the mover is executing the order.
    pub active_casts: BTreeMap<u32, String>,
    /// The game object's `+0x9c` (`0x97af80`): one number per `CEffectEnumArea` (`0xc45ff0`) and damage.
    pub effect_counter: u32,
    /// A count change this port does not follow happened (a buff's owner change, `0xc1cd70`): the epoch is unknown.
    pub tech_unknown: bool,
}

/// A think tree instance: the unit, its `AIThinkTree` path (lowercase, `/` separated) and its period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AiTreeSlot {
    pub tag: u32,
    pub path: String,
    pub period: u32,
}

struct UnitSlot {
    generation: u32,
    unit: Option<Unit>,
}

impl Unit {
    /// Recover the behavior identity and update gate before adding a stack.
    pub(super) fn resume_behavior(&mut self, name: &str) -> Option<(u64, u32)> {
        if let Some(first) = self.buffs.get(name).and_then(|stacks| stacks.first()) {
            return Some((first.behavior_id, first.update_from));
        }
        let (&id, _) = self.pending_destroy.iter().find(|(_, (link, _))| link == name)?;
        self.pending_destroy.remove(&id).map(|(_, gate)| (id, gate))
    }

    /// `CUnit.Radius` after the catalog validation (record `+0xf0`).
    pub fn radius(&self) -> u32 {
        self.radius
    }

    /// The morph's Collide section (`0x9b9fe0`, `type_change.rs`): the radius of the type the Collide aspect reads.
    pub fn set_collide_radius(&mut self, radius: u32) {
        self.radius = radius;
    }

    /// Grid element flag bits 28..31 (`0x9a8520`); bit 1 (element bit 29) is `+0x38 & 0x40`, a footprint.
    pub fn grid_flags(&self) -> u8 {
        self.grid_flags
    }

    /// 0xaa59a0 / 0xa9c240 apply the per-link and per-class counters independently of DisableAbils.
    pub fn ability_suppression(&self, link: &str, class: &str) -> i8 {
        self.buffs.values().flatten().filter(|stack| stack.state == 0)
            .fold(i8::from(self.removal_timer.is_some()), |n, stack| {
                let count = |links: &[String]| links.iter().filter(|name| name.as_str() == link).count() as i8;
                let classes = |names: &[String]| {
                    names.iter().filter(|name| name.as_str() == class).count() as i8
                };
                n.wrapping_add(count(&stack.ability_link_disables))
                    .wrapping_sub(count(&stack.ability_link_enables))
                    .wrapping_add(classes(&stack.ability_class_disables))
                    .wrapping_sub(classes(&stack.ability_class_enables))
            })
            .wrapping_add(self.ability_locks.get(link).copied().unwrap_or(0) as i8)
    }

    /// Unit `+0x150` bits 5..7: bits 69..71 of the modification state set `+0x148` (bit = state + 1, as
    /// `SuppressCollision` 49 is `+0x14e` bit 2), `EBehaviorState` 68..70 `SuppressLife` / `SuppressShields` /
    /// `SuppressEnergy`, set while an enabled behavior stack carries the state. The cost check `0xaae400`
    /// (`0xaae4dc`) refuses a cost in a suppressed vital (error `0xb + slot`), the spend `0xaacd60` (`0xaacfc7`)
    /// skips it; `0xb346e4` reads them the same way.
    pub fn suppresses_vital(&self, slot: usize) -> bool {
        let name = ["SuppressLife", "SuppressShields", "SuppressEnergy"][slot];
        self.buffs.values().flatten().any(|s| s.state == 0 && s.flags.get(name) == Some(&true))
    }

    /// An enabled buff sets SModification.ModifyFlags[name].
    pub fn modified(&self, name: &str) -> bool {
        let key = format!("ModifyFlags.{name}");
        self.buffs.values().flatten().any(|s| s.state == 0 && s.flags.get(&key) == Some(&true))
    }

    // Galaxy UnitIsAlive and UnitGroupCount both use the unit flags at +0x39.
    pub fn is_alive(&self) -> bool {
        self.lifecycle_flags & 6 == 0
    }

    /// The radius `0x9a8520` puts into the grid element: record `+0xf4` while `+0x39 & 6`, else `+0xf0`.
    pub fn grid_radius(&self) -> u32 {
        if self.lifecycle_flags & 6 != 0 { self.dead_radius } else { self.radius }
    }

    /// `0x9976a0` clears `+0x38 & 0x40` (grid element bit 29).
    pub fn leave_placement(&mut self) {
        self.grid_flags &= !2;
    }

    /// `dead_radius` is the type's `DeadRadius` (record `+0xf4`), the grid radius from now on.
    /// `0xaa6b85`: `0xaa6ad0` has run, the unit is dead and no longer only marked (`+0x39` bit 1).
    pub fn finish_death(&mut self) {
        self.lifecycle_flags = self.lifecycle_flags & !2 | 4;
    }

    pub fn request_removal(&mut self, dead_radius: u32) {
        // UnitRemove submits forced reason 1 (0xaaaf75). On the ordinary
        // lifecycle path 0xaa943e arms the removal timer and 0xaa952c
        // marks the unit dying. The handle and grid stay live until the unit pass.
        // The dying unit remains in the CRC list with full life damage.
        self.current_vitals[0] = 0;
        self.dead_radius = dead_radius;
        self.lifecycle_flags |= 2;
        self.removal_timer = Some(1);
    }

    pub fn vital_slot(field: &str) -> Option<usize> {
        match field {
            "LifeMax" => Some(0),
            "ShieldsMax" => Some(1),
            "EnergyMax" => Some(2),
            _ => None,
        }
    }

    pub fn set_vital_max(&mut self, slot: usize, value: i32) {
        match slot {
            0 => self.vitals.life_max = Some(value),
            1 => self.vitals.shields_max = Some(value),
            2 => self.vitals.energy_max = Some(value),
            _ => unreachable!("vital slot"),
        }
        // The catalog refresh at 0xa016c0 recomputes limits without writing
        // current vitals. Damage, healing and regeneration advance separately.
        self.recompute_vital_max(slot);
    }

    /// Recompute `max_vitals[slot]` from catalog max and buff aggregates (`0xaabf10`).
    pub fn recompute_vital_max(&mut self, slot: usize) -> i32 {
        let base = [
            self.vitals.life_max,
            self.vitals.shields_max,
            self.vitals.energy_max,
        ][slot]
        .unwrap_or_default();
        let frac = ((i64::from(base) * i64::from(self.vital_max_fraction[slot])) >> 12) as i32;
        let combined = frac.wrapping_add(self.vital_max_flat[slot]);
        let scaled = ((i64::from(combined) * i64::from(self.vital_max_multiplier[slot])) >> 12) as i32;
        let min_max = if slot == 0 { 0x1000 } else { 0 };
        let max = scaled.max(min_max);
        self.max_vitals[slot] = max;
        max
    }

    /// Apply `delta_stacks` (`new - old` slot count) of `mods` to unit vitals (`0xa9a9e0`).
    ///
    /// Mirrors `0xa9a9e0` (`param_5 = 0` from `0xc13f80` -> `0xa975c0` -> `0xa9a600`) and its per-vital
    /// handlers: `0xaa79c0` (`VitalMaxArray`: `0xaa7490`/`0xaa7720`/`0xaa6eb0`), `0xaa7c80`
    /// (`VitalMaxFractionArray`: `0xaa75a0`/`0xaa7840`/`0xaa7250`), `0xaa7a40`
    /// (`VitalMaxAdditiveMultiplierArray`: `0xaa7a40`/`0xaa7080`), `0xaa8340` (`VitalRegenArray`), and
    /// `0xaa8040` (`VitalRegenMultiplier`).
    pub fn apply_vital_modifications(&mut self, mods: &VitalModifications, delta_stacks: i32) {
        if delta_stacks == 0 {
            return;
        }
        let scale = i64::from(delta_stacks.wrapping_mul(0x1000));
        for slot in 0..3 {
            let inc = mods.increase_affects_current[slot];
            let dec = mods.decrease_affects_current[slot];
            let base = [
                self.vitals.life_max,
                self.vitals.shields_max,
                self.vitals.energy_max,
            ][slot]
            .unwrap_or_default();

            let max_delta = ((i64::from(mods.max_add[slot]) * scale) >> 12) as i32;
            if max_delta != 0 {
                let old_max = self.max_vitals[slot];
                self.vital_max_flat[slot] = self.vital_max_flat[slot].wrapping_add(max_delta);
                let new_max = self.recompute_vital_max(slot);
                self.adjust_vital_current(slot, old_max, new_max, max_delta, max_delta, inc, dec);
            }

            let frac_delta = ((i64::from(mods.max_fraction[slot]) * scale) >> 12) as i32;
            if frac_delta != 0 {
                let old_max = self.max_vitals[slot];
                self.vital_max_fraction[slot] = self.vital_max_fraction[slot].wrapping_add(frac_delta);
                let new_max = self.recompute_vital_max(slot);
                let current_delta = ((i64::from(base) * i64::from(frac_delta)) >> 12) as i32;
                self.adjust_vital_current(
                    slot,
                    old_max,
                    new_max,
                    frac_delta,
                    current_delta,
                    inc,
                    dec,
                );
            }

            let mult_delta = ((i64::from(mods.max_multiplier[slot]) * scale) >> 12) as i32;
            if mult_delta != 0 {
                let old_max = self.max_vitals[slot];
                self.vital_max_multiplier[slot] =
                    self.vital_max_multiplier[slot].wrapping_add(mult_delta);
                let new_max = self.recompute_vital_max(slot);
                let delta = new_max.wrapping_sub(old_max);
                self.adjust_vital_current(slot, old_max, new_max, delta, delta, inc, dec);
            }

            let regen_delta = ((i64::from(mods.regen_add[slot]) * scale) >> 12) as i32;
            if regen_delta != 0 {
                self.vital_regen_flat[slot] = self.vital_regen_flat[slot].wrapping_add(regen_delta);
            }

            let regen_mult_delta = ((i64::from(mods.regen_multiplier[slot]) * scale) >> 12) as i32;
            if regen_mult_delta != 0 {
                self.vital_regen_multiplier[slot] =
                    self.vital_regen_multiplier[slot].wrapping_add(regen_mult_delta);
            }
        }
    }

    fn adjust_vital_current(
        &mut self,
        slot: usize,
        old_max: i32,
        new_max: i32,
        sign_val: i32,
        delta_val: i32,
        inc: bool,
        dec: bool,
    ) {
        if slot < 2 {
            let mut damage = old_max.wrapping_sub(self.current_vitals[slot]);
            if (sign_val < 0 && !dec) || (sign_val > 0 && !inc) {
                damage = damage.wrapping_add(delta_val);
            }
            damage = damage.clamp(0, new_max);
            self.current_vitals[slot] = new_max.wrapping_sub(damage);
        } else {
            let mut current = self.current_vitals[2];
            if (sign_val < 0 && dec) || (sign_val > 0 && inc) {
                current = current.wrapping_add(delta_val);
            }
            self.current_vitals[2] = current.clamp(0, new_max);
        }
    }

    pub fn new(
        unit_type: String,
        owner: u8,
        position: [i32; 2],
        facing: i32,
        vitals: UnitCatalogVitals,
        grid_shape: (u32, u8),
    ) -> Self {
        let max_vitals = [
            vitals.life_max.unwrap_or_default().max(0x1000),
            vitals.shields_max.unwrap_or_default().max(0),
            vitals.energy_max.unwrap_or_default().max(0),
        ];
        let current_vitals = [
            vitals.life_start.or(vitals.life_max).unwrap_or_default(),
            vitals
                .shields_start
                .or(vitals.shields_max)
                .unwrap_or_default(),
            // EnergyStart defaults to zero independently of EnergyMax.
            vitals.energy_start.unwrap_or_default(),
        ];
        Self {
            unit_type,
            owner,
            color: owner,
            position,
            z: 0,
            flight_height: None,
            flying: false,
            facing,
            vitals,
            current_vitals,
            max_vitals,
            vital_max_flat: [0; 3],
            vital_max_fraction: [0x1000; 3],
            vital_max_multiplier: [0x1000; 3],
            vital_regen_flat: [0; 3],
            vital_regen_multiplier: [0x1000; 3],
            lifecycle_flags: 0,
            removal_timer: None,
            custom_values: Vec::new(),
            actor_seed: None,
            buffs: BTreeMap::new(),
            tech_abilities: 0,
            tech_behaviors: 0,
            type_change_behaviors: Vec::new(),
            morph: None,
            ability_disables: BTreeMap::new(),
            ability_locks: BTreeMap::new(),
            in_tech_count: false,
            created_order: 0,
            created_effect: 0,
            pending_destroy: BTreeMap::new(),
            applied_buff_slots: BTreeMap::new(),
            cooldowns: Default::default(),
            weapon_cooldowns: Default::default(),
            active_weapons: Default::default(),
            charges: None,
            order_suppression: 0,
            creator: None,
            damage_taken_time: None,
            damage_dealt_time: None,
            tokens: BTreeMap::new(),
            velocity: [0; 2],
            pathing_probes: Vec::new(),
            token_counters: BTreeMap::new(),
            unit_trackers: BTreeMap::new(),
            creep_sources: Vec::new(),
            experience: BTreeMap::new(),
            update_from: 2,
            fidget: Default::default(),
            turret_fidgets: Vec::new(),
            radius: grid_shape.0,
            grid_flags: grid_shape.1,
            dead_radius: 0,
            footprint: None,
        }
    }
}

impl UnitPool {
    pub fn set_player_color(&mut self, player: u8, color: u8) {
        for unit in self
            .slots
            .iter_mut()
            .filter_map(|slot| slot.unit.as_mut())
            .filter(|unit| unit.owner == player)
        {
            unit.color = color;
        }
    }

    pub fn set_vital_max(&mut self, owner: u8, kind: &str, slot: usize, value: i32) {
        for unit in self
            .slots
            .iter_mut()
            .filter_map(|slot| slot.unit.as_mut())
            .filter(|unit| unit.owner == owner && unit.unit_type == kind)
        {
            // A live unit keeps life and shields as damage (+0x22c, +0x230 against the maxima at +0x220,
            // +0x224) and energy as its current amount (+0x234). So a new maximum moves current life and
            // shields with it and leaves energy as it is.
            if slot < 2 {
                let old = unit.max_vitals[slot];
                let damage = i64::from(old) - i64::from(unit.current_vitals[slot]);
                unit.set_vital_max(slot, value);
                unit.current_vitals[slot] = (i64::from(unit.max_vitals[slot]) - damage) as i32;
            } else {
                unit.set_vital_max(slot, value);
            }
        }
    }

    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            crc_allocations: 0,
            high: 0,
            pending_free: Vec::new(),
            free: Vec::new(),
            owners: Default::default(),
            list: UnitList::new(),
            grid: UnitGrid::new(true),
            new_ability_owners: Vec::new(),
            next_buff_id: 0,
            property_events: 0,
            regen_rates: BTreeMap::new(),
            weapon_options: BTreeMap::new(),
            behavior_events: Vec::new(),
            shared_trackers: Vec::new(),
            tracker_slot_retired: false,
            creep: Err("the creep map is built with the world (0x97a2db)".into()),
            vital_spent: [[0; 3]; 16],
            history: Default::default(),
            revealers: Default::default(),
            damage_scores: [[0; 4]; 16],
            damage_times: [[0; 2]; 16],
            score_events: Vec::new(),
            score_updates: Vec::new(),
            damage_hits: Vec::new(),
            order_cancels: Vec::new(),
            walked: 0,
            mover_walk: false,
            left_world: Vec::new(),
            damage_modified: BTreeMap::new(),
            markers: Default::default(),
            behavior_crc: Default::default(),
            contexts: Default::default(),
            crcw_loop: 0,
            ai_trees: Vec::new(),
            tech_epoch: 1,
            order_counter: 0,
            active_casts: BTreeMap::new(),
            effect_counter: 0,
            tech_unknown: false,
        }
    }

    /// Record a completed unit entering or leaving its owner's score counts.
    pub fn score_unit_added(&mut self, owner: u8, unit_type: &str) {
        self.score_events.push(ScoreUnitEvent::Added { owner, unit_type: unit_type.to_owned() });
    }

    pub fn score_unit_removed(&mut self, owner: u8, unit_type: &str) {
        self.score_events.push(ScoreUnitEvent::Removed { owner, unit_type: unit_type.to_owned() });
    }

    /// One tech tree count change (see `tech_epoch`).
    pub fn tech_event(&mut self, what: &str, link: &str) {
        if std::env::var_os("TANK_DBG_BT").is_some_and(|w| w.to_str() == Some(link)) { eprintln!("TMPORD {what} {link} {}", std::backtrace::Backtrace::force_capture()); }
        self.tech_epoch = self.tech_epoch.wrapping_add(1);
        if std::env::var_os("TANK_DBG_TECH").is_some() {
            eprintln!("TECH {what} {link}");
        }
    }

    /// `0x1cf0320(mgr, program, &tag, period)`: a unit with an instance keeps its place and takes the new period
    /// (at most 0x10) and program; another is appended.
    pub fn register_ai_tree(&mut self, tag: u32, path: String, period: u32) {
        let period = period.min(0x10);
        match self.ai_trees.iter_mut().find(|slot| slot.tag == tag) {
            Some(slot) => {
                slot.period = period;
                slot.path = path;
            }
            None => self.ai_trees.push(AiTreeSlot { tag, path, period }),
        }
    }

    /// `0x1cf0990(mgr, &tag)` -> `0x1cf0f00`: the last instance takes the removed one's place.
    pub fn unregister_ai_tree(&mut self, tag: u32) -> bool {
        match self.ai_trees.iter().position(|slot| slot.tag == tag) {
            Some(index) => {
                self.ai_trees.swap_remove(index);
                true
            }
            None => false,
        }
    }

    /// `0x978080`: the game object's `+0x94` after adding one.
    #[track_caller]
    pub fn next_order_number(&mut self) -> u32 {
        if std::env::var_os("TANK_DBG_TECH").is_some() { eprintln!("TMPORD {} {}", self.order_counter + 1, std::panic::Location::caller()); }
        self.order_counter = self.order_counter.wrapping_add(1);
        self.order_counter
    }

    /// The event `0xb189b0(order, -7)` of `0xb18920`, raised where the launch suspends the orders of the unit; its
    /// order is known to the motion (`name_suspended_order`).
    pub fn suspend_orders(&mut self, tag: u32) {
        use hots_replay_core::galaxy_runtime::{ScriptEvent, WorldEvent};
        self.behavior_events.push(WorldEvent::Script(ScriptEvent::UnitAbility {
            unit: tag, abil: String::new(), index: 0, stage: -7, target: None,
        }));
    }

    /// The head of the unit's queue for the event of [`Self::suspend_orders`]; a unit without orders raises none.
    pub(super) fn name_suspended_order(&mut self, tag: u32, head: Option<super::unit_motion::OrderHead>) {
        use hots_replay_core::galaxy_runtime::{ScriptEvent, WorldEvent};
        let Some(at) = self.behavior_events.iter().rposition(|event| matches!(event,
            WorldEvent::Script(ScriptEvent::UnitAbility { unit, abil, stage: -7, .. }) if *unit == tag && abil.is_empty()))
        else { return };
        match head {
            Some((abil, index, target)) => self.behavior_events[at] = WorldEvent::Script(
                ScriptEvent::UnitAbility { unit: tag, abil, index, stage: -7, target }),
            None => { self.behavior_events.remove(at); }
        }
    }

    /// `0x97af80`: the game object's `+0x9c` before adding one.
    pub fn next_effect_number(&mut self) -> u32 {
        let number = self.effect_counter;
        self.effect_counter = number.wrapping_add(1);
        number
    }

    /// Record a behavior slot; one that is no buff keeps its own root context (`0xa57ad0`).
    pub(super) fn create_behavior_crc(
        &mut self,
        catalog: &super::ScriptCatalog,
        owner: u8,
        unit_tag: u32,
        link: &str,
        class: &str,
        update_from: u32,
    ) -> Result<u32, String> {
        let index = self.behavior_crc.create_behavior(
            catalog, owner, unit_tag, link, class, update_from,
        )?;
        if let Some(unit) = self.get(unit_tag) {
            let pose = super::behavior_trail::Pose {
                position: unit.position, height: unit.flight_height, facing: unit.facing,
            };
            self.behavior_crc.slots[index as usize].born = pose;
        }
        if class != "CBehaviorBuff" && class != "CBehaviorClickResponse" {
            let link_index = self.behavior_crc.slots[index as usize].link_index;
            let node = self.behavior_root(catalog, unit_tag, link_index);
            self.behavior_crc.slots[index as usize].node = Some(node);
        }
        Ok(index)
    }

    /// `0xa57ad0`: the root of a behavior whose unit is its own caster.
    fn behavior_root(&mut self, catalog: &super::ScriptCatalog, tag: u32, link_index: u16)
        -> super::context_life::Hold {
        let (life, hold) = self.contexts.make(None);
        let time = self.crcw_loop << 8;
        life.note(|notes| (notes.time, notes.behavior) = (time, Some(link_index)));
        let facing = self.get(tag).map_or(0, |unit| unit.facing);
        life.set_origin(tag, self.get(tag).and_then(|unit| Some(super::context_life::Origin {
            point: [unit.position[0], unit.position[1], unit.flight_height.unwrap_or_default()],
            facing,
            player: unit.owner,
            link: catalog.link("Unit", &unit.unit_type),
        })));
        life.launch(Default::default(), [super::context_life::Slot { unit: tag, point: None }; 2], [facing; 2]);
        hold
    }

    pub fn next_buff_id(&mut self) -> u64 {
        self.next_buff_id += 1;
        self.next_buff_id
    }

    pub fn allocate(&mut self, unit: Unit) -> Option<u32> {
        let tag = self.allocate_unplaced(unit)?;
        self.place_in_grid(tag);
        Some(tag)
    }

    /// A unit in the table and the unit list but not yet in the search grid. The creation `0x9badb0` adds the
    /// type behaviors (`0xa40340`) before it inserts the unit into the grid (`0x9a8fa0` -> `0x9989c0`, CRC
    /// `0x2f3d5b4`), so searches run by those behaviors do not find the new unit itself.
    pub fn allocate_unplaced(&mut self, mut unit: Unit) -> Option<u32> {
        let reused = self.free.last().copied();
        let index = reused.or_else(|| {
            (self.high..UNIT_CAPACITY).find(|&index| {
                self.slots
                    .get(usize::from(index))
                    .is_none_or(|slot| slot.generation < TAG_LOW)
            })
        })?;
        let generation = self
            .slots
            .get(usize::from(index))
            .map_or(1, |slot| slot.generation);
        let tag = (u32::from(index) << 22) | generation;
        let element = grid_element::from_unit_fields(
            index,
            unit.owner,
            unit.position,
            unit.grid_radius(),
            unit.grid_flags,
        );
        if element.radius <= BIG_RADIUS && (element.x >= 128 || element.y >= 128) {
            return None;
        }
        self.owners.get_mut(usize::from(unit.owner))?.insert(tag);
        self.list.push_front(index);
        self.new_ability_owners.push(tag);
        // 0x9badb0 -> 0x9ba850 -> 0x9ba7b0: the unit's count for its owner (0x9e73a0).
        self.tech_event("unit+", &unit.unit_type);
        unit.in_tech_count = true;
        self.score_unit_added(unit.owner, &unit.unit_type);
        // 0x9baee0, 0x9baeec: the unit's +0x98 takes the next order number, its +0x9c the effect number in use.
        unit.created_order = self.next_order_number();
        unit.created_effect = self.effect_counter;
        if reused.is_some() {
            self.free.pop();
        } else {
            self.high = index + 1;
        }
        if let Some(slot) = self.slots.get_mut(usize::from(index)) {
            slot.unit = Some(unit);
        } else {
            self.slots.push(UnitSlot {
                generation,
                unit: Some(unit),
            });
        }
        self.crc_allocations = self.crc_allocations.wrapping_add(1);
        Some(tag)
    }

    /// Insert a unit made by `allocate_unplaced` into the search grid (`0x9a8fa0`).
    pub fn place_in_grid(&mut self, tag: u32) {
        let index = (tag >> 22) as u16;
        let unit = self.slots[usize::from(index)].unit.as_ref().expect("live unit to place");
        let element = grid_element::from_unit_fields(index, unit.owner, unit.position, unit.grid_radius(), unit.grid_flags);
        self.grid.insert_unit(index, element);
    }

    pub fn advance_fidgets(
        &mut self,
        tick: u32,
        step: i32,
        stream: &mut EngineRandom,
        has_order: impl Fn(u32) -> bool,
        mut animate: impl FnMut(u32, Option<&str>),
        table: &RandomTable,
    ) -> Result<(), String> {
        let order = self.list.order();
        // 0x9992f6 updates unit idle timers in walk 2. The turret timers
        // at 0xc21efa are processed in the subsequent walk.
        for turrets in [false, true] {
            for &index in &order {
                let tag = self.tag(index);
                let unit = self.slots[usize::from(index)]
                    .unit
                    .as_mut()
                    .expect("live fidget unit");
                if tick < unit.update_from
                    || !unit.is_alive()
                    || unit
                        .buffs
                        .values()
                        .flatten()
                        .any(|stack| stack.flags.get("SuppressFidgeting") == Some(&true))
                {
                    continue;
                }
                if turrets {
                    for turret in &mut unit.turret_fidgets {
                        if turret.returning_to_idle(has_order(tag)) { continue; }
                        if turret.advance(step, stream, table)
                            .map_err(|why| format!("unit slot {index}: {why}"))? {
                            animate(tag, Some(&turret.catalog));
                        }
                    }
                } else if has_order(tag) {
                    // 0x999160 clears the idle clock while a move order owns the unit.
                    unit.fidget.1 = 0;
                } else {
                    if let Some(action) = unit.fidget.0.advance(&mut unit.fidget.1, step, stream, table) {
                        if action == 0 {
                            animate(tag, None);
                        } else if action != 1 {
                            return Err(format!("unit fidget action {action} for unit slot {index} needs its mover/actor"));
                        }
                        unit.fidget.1 = 0;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, tag: u32) -> Option<&Unit> {
        let slot = self.slots.get((tag >> 22) as usize)?;
        (slot.generation == tag & TAG_LOW)
            .then_some(slot.unit.as_ref())
            .flatten()
    }

    /// See `BehaviorPool::count_tokens`.
    pub fn count_tokens(&mut self, tag: u32, game_loop: u32) {
        let Some(slot) = self.slots.get_mut((tag >> 22) as usize) else { return };
        if slot.generation == tag & TAG_LOW {
            if let Some(unit) = slot.unit.as_mut() {
                self.behavior_crc.count_tokens(tag, unit, game_loop);
            }
        }
    }

    pub fn get_mut(&mut self, tag: u32) -> Option<&mut Unit> {
        let slot = self.slots.get_mut((tag >> 22) as usize)?;
        (slot.generation == tag & TAG_LOW)
            .then_some(slot.unit.as_mut())
            .flatten()
    }

    pub fn set_owner(&mut self, tag: u32, owner: u8, change_color: bool) {
        let unit = self.slots[(tag >> 22) as usize]
            .unit
            .as_mut()
            .expect("resolved owner change");
        if unit.owner != owner {
            // The score counts move too: 0x9bbe90 takes the unit from the old owner's active count (0x9e9140 -> +0x230),
            // 0x9ba7b0 adds it to the new owner's (0x9e73a0).
            if unit.is_alive() {
                self.score_events.push(ScoreUnitEvent::Removed { owner: unit.owner, unit_type: unit.unit_type.clone() });
                self.score_events.push(ScoreUnitEvent::Added { owner, unit_type: unit.unit_type.clone() });
            }
            // The unit's count moves to the new owner (0x9bbe90, 0x9ba7b0), and so does each ability's
            // (0xb15890) and other behavior's (0xa9af00): one remove and one add each.
            let changes = 2 * (1 + u32::from(unit.tech_abilities) + u32::from(unit.tech_behaviors));
            self.tech_epoch = self.tech_epoch.wrapping_add(changes);
            if !unit.buffs.is_empty() {
                self.tech_unknown = true;
            }
            if std::env::var_os("TANK_DBG_TECH").is_some() {
                eprintln!("TECH owner {} {} -> {owner} {changes}", unit.unit_type, unit.owner);
            }
            self.owners[usize::from(unit.owner)].remove(&tag);
            self.owners[usize::from(owner)].insert(tag);
            unit.owner = owner;
            self.behavior_crc.owner_changed(tag, owner);
            let index = (tag >> 22) as u16;
            let element = grid_element::from_unit_fields(
                index,
                owner,
                unit.position,
                unit.grid_radius(),
                unit.grid_flags,
            );
            self.grid.move_unit(index, element);
        }
        if change_color {
            unit.color = owner;
        }
    }

    /// The complete count of unit link `alias` for `player` (`0x9e76b0` on the kind 0 entry, `+0xcc`). `0x9e73a0`
    /// adds a counted unit under its own type (`entry+0x30`) and under each link of its type's `TechAliasArray`
    /// (record `+0x778` count, `+0x788` links), at its owner `+0x5e`; an owner change moves it (`set_owner`).
    /// Every creation passes `spec+0x18` bit 2 (complete): `0x204` from the spec constructors (`0xc4c712`,
    /// `0x205e084`, `0xbb3578`, `0xc3e247`, `0x204c733`), Galaxy `UnitCreate` `0x4` without
    /// `c_unitCreateConstruct` (refused here; with it `0x203`, in progress). `unit+0x150` bit 2, which skips the
    /// count, is zeroed by the constructor (`0x990063` -> `0x9900b2`) and no unit code writes it as a byte; all
    /// 273 units of snapshot_06 have `+0x38 & 0x38 == 0x20` and that bit clear. `aliases` gives a type's
    /// `TechAliasArray`.
    pub fn unit_count(
        &self,
        player: u32,
        alias: &str,
        mut aliases: impl FnMut(&str) -> Result<Vec<String>, String>,
    ) -> Result<u16, String> {
        let mut count = 0u16;
        for (_, unit) in self.iter() {
            if !unit.in_tech_count || u32::from(unit.owner) != player {
                continue;
            }
            if unit.unit_type == alias || aliases(&unit.unit_type)?.iter().any(|link| link == alias) {
                // The u16 counter of 0x9e6f40 saturates.
                count = count.saturating_add(1);
            }
        }
        Ok(count)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &Unit)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            Some(((index as u32) << 22 | slot.generation, slot.unit.as_ref()?))
        })
    }

    /// The allocator view the unit-pool hasher `0xb683a0` reads.  Live slots
    /// use `index << 22 | generation` with the live list links; freed slots
    /// invert the index bits (`0x3ff ^ index`) and keep the intrusive links of
    /// the pending-free (`0x2f3d472`, list 1) or ready-free (`0x2f3d474`,
    /// list 2) stack.  The ready list's last element is its head.
    pub(super) fn crc_slot(&self, index: usize) -> Option<(u32, [u16; 2], Option<&Unit>)> {
        let slot = self.slots.get(index)?;
        if slot.unit.is_some() {
            let (next, prev) = self.list.crc_links(index as u16);
            return Some((((index as u32) << 22) | slot.generation, [next, prev], slot.unit.as_ref()));
        }
        let links = |list: &[u16]| -> Option<[u16; 2]> {
            let i = list.iter().position(|&s| usize::from(s) == index)?;
            let next = if i == 0 { u16::MAX } else { list[i - 1] };
            let prev = if i + 1 == list.len() { u16::MAX } else { list[i + 1] };
            Some([next, prev])
        };
        let tag = (((0x3ffu32) ^ index as u32) << 22) | slot.generation;
        if let Some(links) = links(&self.pending_free) {
            return Some((tag, links, None));
        }
        if let Some(links) = links(&self.free) {
            return Some((tag, links, None));
        }
        // A slot trimmed past `high` has its index bits cleared (`0x991d50`).
        let (next, prev) = self.list.crc_links(index as u16);
        Some((slot.generation, [next, prev], None))
    }

    pub(super) fn crc_pending_free(&self) -> &[u16] {
        &self.pending_free
    }

    pub(super) fn crc_free(&self) -> &[u16] {
        &self.free
    }

    pub(super) fn crc_slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Allocation counter (`0x2f3d470 + 8` trailer); increments on every
    /// successful unit slot allocation, including a reused slot.
    pub(super) fn crc_allocations(&self) -> u32 {
        self.crc_allocations
    }

    /// Head and length of the live unit list (`0x2f3d470`, `0x2f3d47c`).
    pub(super) fn crc_list(&self) -> (u16, u16) {
        (self.list.head, self.list.count)
    }

    pub fn tags_in_list_order(&self) -> impl Iterator<Item = u32> + '_ {
        self.list.order().into_iter().map(|index| self.tag(index))
    }

    /// The units of the grid elements a circle search visits ([`UnitGrid::circle_candidates`]), in its order,
    /// each with its fresh element (`0x9aa3d0` rebuilds it with `0x9a8520` before testing it again).
    pub fn circle_candidates(
        &self,
        search: &CircleSearch,
        map_size: [i32; 2],
        limit: i32,
    ) -> Vec<(u32, GridElement)> {
        self.fresh_elements(self.grid.circle_candidates(search, map_size, limit))
    }

    /// The units of the grid elements a rectangle search visits (`0x9a8370`, [`UnitGrid::rect_search`]), in its
    /// order, each with its fresh element.
    pub fn rect_candidates(
        &self,
        min: [i32; 2],
        max: [i32; 2],
        map_size: [i32; 2],
        limit: i32,
        prepare: impl FnOnce(&mut CircleSearch),
    ) -> (CircleSearch, Vec<(u32, GridElement)>) {
        let (mut search, bounds) = self.grid.rect_search(min, max, limit);
        prepare(&mut search);
        let elements = self.grid.box_candidates(&search, bounds, map_size, limit);
        (search, self.fresh_elements(elements))
    }

    fn fresh_elements(&self, elements: Vec<GridElement>) -> Vec<(u32, GridElement)> {
        elements
            .into_iter()
            .filter_map(|element| {
                let index = element.unit_index();
                let unit = self.slots.get(usize::from(index))?.unit.as_ref()?;
                let fresh = grid_element::from_unit_fields(
                    index,
                    unit.owner,
                    unit.position,
                    unit.grid_radius(),
                    unit.grid_flags,
                );
                Some((self.tag(index), fresh))
            })
            .collect()
    }

    /// `[0x35b2128]`: the largest radius of a cell element.
    pub fn grid_max_radius(&self) -> u32 {
        self.grid.max_radius
    }

    pub fn tags_in_grid_order(&self) -> impl Iterator<Item = u32> + '_ {
        self.grid
            .indices_in_query_order()
            .map(|index| self.tag(index))
    }

    fn tag(&self, index: u16) -> u32 {
        (u32::from(index) << 22) | self.slots[usize::from(index)].generation
    }

    pub fn relink(&mut self, stream: &mut EngineRandom, table: &RandomTable) {
        self.list.relink(stream, table);
    }

    /// `0x9aa2c0`: rebuild one unit's grid element and move it now, updating the grid CRC.
    pub fn move_grid_unit(&mut self, tag: u32) {
        let Some(unit) = self.get(tag) else { return };
        let index = (tag >> 22) as u16;
        let element = grid_element::from_unit_fields(
            index,
            unit.owner,
            unit.position,
            unit.grid_radius(),
            unit.grid_flags,
        );
        self.grid.move_unit(index, element);
    }

    pub fn update_grid(&mut self) -> u32 {
        // The spatial pass at 0x999fa4 visits each current unit in list order.
        // Even a unit that stayed in its cell contributes to the running CRC.
        for index in self.list.order() {
            let unit = self.slots[usize::from(index)]
                .unit
                .as_ref()
                .expect("live unit list");
            let element = grid_element::from_unit_fields(
                index,
                unit.owner,
                unit.position,
                unit.grid_radius(),
                unit.grid_flags,
            );
            self.grid.move_unit(index, element);
        }
        self.grid.sync_word()
    }

    pub fn grid_diagnostics(&self) -> (u32, Value) {
        let order = self.list.order();
        let mut units = BTreeMap::new();
        let mut handles = BTreeMap::new();
        let mut elements = BTreeMap::new();
        let trace_vitals = std::env::var_os("HOTS_TRACE_VITALS").is_some();
        for &index in &order {
            let unit = self.slots[usize::from(index)]
                .unit
                .as_ref()
                .expect("live unit list");
            units.insert(index, json!({
                "tag": self.tag(index), "owner": unit.owner,
                "idleTimer": unit.fidget.1,
                "turretTimers": unit.turret_fidgets.iter().map(|turret| turret.left).collect::<Vec<_>>(),
            }));
            if trace_vitals {
                // Same storage order as the X-ray record at unit+0x220.
                let [life, shield, energy] = unit.max_vitals;
                let [hp, sp, ep] = unit.current_vitals;
                units.get_mut(&index).unwrap()["vitals"] = json!([
                    life, shield, energy, life.wrapping_sub(hp), shield.wrapping_sub(sp), ep
                ]);
            }
            handles.insert(index, self.grid.handles[usize::from(index)]);
            let element = grid_element::from_unit_fields(
                index,
                unit.owner,
                unit.position,
                unit.grid_radius(),
                unit.grid_flags,
            );
            let mut hex = String::with_capacity(24);
            for byte in element.to_bytes() {
                write!(hex, "{byte:02x}").expect("write to string");
            }
            elements.insert(index, hex);
        }
        (
            self.grid.crc,
            json!({"unitList": order, "units": units, "grid": {"handles": handles, "elements": elements}}),
        )
    }

    pub(super) fn grid_input(&self) -> hots_replay_core::sync_checksum::subsystems::Input<'_> {
        hots_replay_core::sync_checksum::subsystems::Input::Grid(&self.grid)
    }

    pub fn grid_crc(&self) -> u32 {
        self.grid.crc
    }

    /// The removal timer of one unit (`0x9997a1..0x99983b`), at the end of its turn in the second walk of
    /// `0x999550`. True when the unit left the world.
    pub fn advance_removal(&mut self, tag: u32, step: i32) -> bool {
        if self.get(tag).is_none() {
            return false;
        }
        let index = (tag >> 22) as u16;
        let slot = &mut self.slots[usize::from(index)];
        let unit = slot.unit.as_mut().expect("live unit list");
        let Some(timer) = &mut unit.removal_timer else {
            return false;
        };
        match unit_pass::timer_step(*timer, 0x20) {
            Timer::CountDown => {
                *timer = timer.wrapping_sub(step);
                false
            }
            Timer::Expire => {
                // The unit left its owner's count when it died (`tech_death`). Its destruction ends every
                // buff stack (0xc1b620 -> 0x98eb30 at 0xc1b73f) and removes each ability's and other
                // behavior's count.
                let stacks: usize = unit.buffs.values().map(Vec::len).sum();
                let changes = stacks + usize::from(unit.tech_abilities) + usize::from(unit.tech_behaviors);
                self.tech_epoch = self.tech_epoch.wrapping_add(changes as u32);
                if std::env::var_os("TANK_DBG_TECH").is_some() {
                    for (link, list) in &unit.buffs {
                        for _ in list {
                            eprintln!("TECH buff- {link}");
                        }
                    }
                    for _ in 0..unit.tech_abilities {
                        eprintln!("TECH abil {}", unit.unit_type);
                    }
                    for _ in 0..unit.tech_behaviors {
                        eprintln!("TECH behavior- {}", unit.unit_type);
                    }
                }
                self.owners[usize::from(unit.owner)].remove(&tag);
                self.grid.remove_unit(index);
                self.list.unlink(index);
                for (link, state) in &unit.unit_trackers {
                    if state.shared {
                        if let Some(list) = self.shared_trackers.iter_mut().find(|list| &list.link == link) {
                            list.references -= 1;
                            if list.references == 0 && !list.persistent {
                                self.tracker_slot_retired = true;
                                self.shared_trackers.retain(|list| &list.link != link);
                            }
                        }
                    }
                }
                slot.unit = None;
                slot.generation += 1;
                if slot.generation < TAG_LOW {
                    self.pending_free.push(index);
                }
                true
            }
            _ => unreachable!("forced removal uses the expiration flag"),
        }
    }

    pub fn recycle_removed_slots(&mut self) {
        // 0x997430 moves the pending list to the ready list after the second
        // trigger phase. Each move pops one head and pushes it on the other.
        self.free.extend(self.pending_free.drain(..).rev());
        // 0x991d50 trims the fresh-slot cursor while keeping stored generations.
        while self.high > 0 && self.slots[usize::from(self.high - 1)].unit.is_none() {
            self.high -= 1;
            if let Some(index) = self.free.iter().position(|&slot| slot == self.high) {
                self.free.remove(index);
            }
        }
    }
}

#[cfg(test)]
mod turret_timer_tests {
    use super::{EngineRandom, RandomTable, TurretTimer, WeightedTimer};

    #[test]
    fn zero_angle_still_draws_direction_before_the_next_timer() {
        let table = RandomTable::from_words([0; hots_replay_core::random::TABLE_LEN]);
        let mut stream = EngineRandom::seeded(123);
        let mut expected = stream;
        let config = WeightedTimer { min: 20, max: 30, weights: [0, 0, 0, 1] };
        let mut turret = TurretTimer::new("Test".into(), config, Some((0, 113)));
        turret.left = 1;
        turret.advance(4, &mut stream, &table).unwrap();
        expected.next(&table);
        expected.next(&table);
        assert_eq!(stream, expected);
        // A zero turn reaches the target at once, so 0xc22b10 clears the pending flag in the same tick.
        assert_eq!(turret.target, None);
        assert_eq!(turret.left, -3);
        turret.advance(4, &mut stream, &table).unwrap();
        assert_eq!(turret.left, expected.random_fixed(&table, 20, 30));
        assert_eq!(stream, expected);
    }

    #[test]
    fn reset_if_moving_keeps_pending_fidget_until_next_tick() {
        let mut turret = TurretTimer::new("Test".into(), WeightedTimer::default(), Some((4096, 113)));
        turret.reset = Some((true, 568));
        turret.offset = -113;
        turret.target = Some(-4096);
        assert!(!turret.returning_to_idle(false));
        assert!(turret.returning_to_idle(true));
        assert_eq!(turret.offset, 0);
        assert_eq!(turret.target, Some(-4096));
        assert!(!turret.returning_to_idle(true));
    }

    #[test]
    fn reached_fidget_target_is_cleared() {
        let table = RandomTable::from_words([0; hots_replay_core::random::TABLE_LEN]);
        let mut stream = EngineRandom::seeded(1);
        let mut turret = TurretTimer::new("Test".into(), WeightedTimer::default(), Some((4096, 113)));
        turret.reset = Some((true, 568));
        turret.target = Some(100);
        turret.left = 1 << 20;
        turret.advance(4, &mut stream, &table).unwrap();
        assert_eq!(turret.offset, 100);
        assert_eq!(turret.target, None);
        // Back at YawStart while moving, nothing turns the turret away again.
        assert!(turret.returning_to_idle(true));
        assert_eq!(turret.offset, 0);
        assert!(!turret.returning_to_idle(true));
        turret.advance(4, &mut stream, &table).unwrap();
        assert_eq!(turret.offset, 0);
    }

    #[test]
    fn turn_crosses_the_signed_half_circle_on_the_short_arc() {
        let mut turret = TurretTimer::new("Test".into(), WeightedTimer::default(), Some((4096, 113)));
        turret.offset = 16380;
        turret.target = Some(-16000);
        let table = RandomTable::from_words([0; hots_replay_core::random::TABLE_LEN]);
        turret.advance(1, &mut EngineRandom::seeded(1), &table).unwrap();
        assert_eq!(turret.offset, -16275);
    }
}

#[cfg(test)]
mod buff_modification_tests {
    use super::super::{ScriptCatalog, UnitCatalogVitals};
    use super::{Unit, VitalModifications};
    use crate::stormmap::{CatalogNode, CatalogRecord};
    use std::sync::Arc;

    fn make_buff_record(id: &str, nodes: Vec<(&str, Vec<(&str, &str)>)>) -> CatalogRecord {
        make_buff_tree_record(
            id,
            None,
            nodes
                .into_iter()
                .map(|(path, attrs)| (path, Some(0), attrs))
                .collect(),
        )
    }

    fn make_buff_tree_record(
        id: &str,
        parent: Option<&str>,
        nodes: Vec<(&str, Option<u32>, Vec<(&str, &str)>)>,
    ) -> CatalogRecord {
        let mut built = vec![CatalogNode {
            path: Arc::from(""),
            parent: None,
            attributes: Arc::from([]),
        }];
        for (path, node_parent, attrs) in nodes {
            built.push(CatalogNode {
                path: Arc::from(path),
                parent: node_parent,
                attributes: attrs
                    .into_iter()
                    .map(|(k, v)| (Arc::from(k), Arc::from(v)))
                    .collect::<Vec<_>>()
                    .into(),
            });
        }
        CatalogRecord {
            class: Arc::from("CBehaviorBuff"),
            id: Arc::from(id),
            parent: parent.map(Arc::from),
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: built.into(),
        }
    }

    fn make_test_unit(life_max: i32, life_cur: i32, shields_max: i32, energy_max: i32, energy_cur: i32) -> Unit {
        Unit::new(
            "TestUnit".to_owned(),
            1,
            [0, 0],
            0,
            UnitCatalogVitals {
                life_start: Some(life_cur),
                life_max: Some(life_max),
                shields_start: Some(shields_max),
                shields_max: Some(shields_max),
                energy_start: Some(energy_cur),
                energy_max: Some(energy_max),
            },
            (0, 0),
        )
    }

    #[test]
    fn energy_capacity_does_not_supply_start_and_removal_preserves_capacity() {
        let vitals = UnitCatalogVitals {
            life_start: Some(4096), life_max: Some(4096), shields_start: None,
            shields_max: None, energy_start: None, energy_max: Some(8192),
        };
        let mut unit = Unit::new("example".into(), 1, [0; 2], 0, vitals, (0, 0));
        assert_eq!(unit.current_vitals, [4096, 0, 0]);
        unit.request_removal(0);
        assert_eq!(unit.max_vitals, [4096, 0, 8192]);
        assert_eq!(unit.current_vitals, [0; 3]);
    }

    #[test]
    fn reapplying_before_destroy_recovers_only_the_matching_behavior() {
        let mut unit = make_test_unit(4096, 4096, 0, 0, 0);
        unit.pending_destroy.insert(12, ("First".into(), 5));
        unit.pending_destroy.insert(18, ("Second".into(), 9));
        assert_eq!(unit.resume_behavior("Second"), Some((18, 9)));
        assert_eq!(unit.resume_behavior("Second"), None);
        assert_eq!(unit.resume_behavior("Missing"), None);
        assert_eq!(unit.resume_behavior("First"), Some((12, 5)));
        assert!(unit.pending_destroy.is_empty());
    }

    #[test]
    fn refresh_stack_and_disabled_duration_are_independent_flags() {
        let layer: Arc<[CatalogRecord]> = vec![make_buff_record(
            "RefreshDuration",
            vec![
                ("BuffFlags", vec![("index", "RefreshStack"), ("value", "1")]),
                ("BuffFlags", vec![("index", "UpdateDurationWhileDisabled"), ("value", "1")]),
                ("Duration", vec![("value", "0.1875")]),
            ],
        )].into();
        let catalog = ScriptCatalog::new(&[layer]);
        let buff = catalog.simple_buff("RefreshDuration").unwrap();
        assert!(buff.unevaluated.is_empty());
        assert_eq!(buff.buff_flags, (1 << 7) | (1 << 8));
        assert_eq!(buff.duration, 3 * (hots_replay_core::tick::TICK << 4));
    }

    #[test]
    fn outgoing_modifiers_preserve_independent_damage_and_vital_indices() {
        let layer: Arc<[CatalogRecord]> = vec![make_buff_tree_record(
            "Outgoing", None, vec![
                ("SortIndex", Some(0), vec![("value", "7")]),
                ("Modification", Some(0), vec![]),
                ("Modification.DamageDealtScaled", Some(2), vec![("index", "Basic"), ("value", "0.125")]),
                ("Modification.DamageDealtFraction", Some(2), vec![("index", "Basic"), ("value", "0.5")]),
                ("Modification.DamageDealtFraction", Some(2), vec![("index", "Ability"), ("value", "0.25")]),
                ("Modification.HealDealtAdditiveMultiplier", Some(2), vec![("index", "Shields"), ("value", "-0.5")]),
            ],
        )].into();
        let catalog = ScriptCatalog::new(&[layer]);
        let buff = catalog.simple_buff("Outgoing").unwrap();
        assert!(buff.unevaluated.is_empty());
        assert_eq!(buff.sort_index, 7);
        assert_eq!(buff.basic_damage_fraction, 2048);
        assert_eq!(buff.basic_damage_scaled, 512);
        assert_eq!(buff.ability_damage_fraction, 1024);
        assert_eq!(buff.heal_dealt_additive, [0, -2048, 0]);
    }

    #[test]
    fn ability_disables_resolve_inside_modification() {
        let layer: Arc<[CatalogRecord]> = vec![make_buff_tree_record(
            "Suppress", None, vec![
                ("Modification", Some(0), vec![]),
                ("Modification.AbilLinkDisableArray", Some(1), vec![("value", "First")]),
                ("Modification.AbilLinkDisableArray", Some(1), vec![("value", "Second")]),
                ("Modification.AbilLinkEnableArray", Some(1), vec![("value", "Third")]),
                ("Modification.AbilClassDisableArray", Some(1), vec![("index", "CAbilEffectInstant"), ("value", "1")]),
                ("Modification.AbilClassDisableArray", Some(1), vec![("index", "CAbilEffectTarget"), ("value", "1")]),
                ("Modification.AbilClassEnableArray", Some(1), vec![("index", "CAbilMorph"), ("value", "1")]),
            ],
        )].into();
        let catalog = ScriptCatalog::new(&[layer]);
        assert_eq!(catalog.simple_buff("Suppress").unwrap().ability_link_enables, ["Third"]);
        assert_eq!(catalog.simple_buff("Suppress").unwrap().ability_link_disables, ["First", "Second"]);
        assert_eq!(
            catalog.simple_buff("Suppress").unwrap().ability_class_disables,
            ["CAbilEffectInstant", "CAbilEffectTarget"]
        );
        assert_eq!(catalog.simple_buff("Suppress").unwrap().ability_class_enables, ["CAbilMorph"]);
    }

    #[test]
    fn simple_buff_accepts_weapon_scan_modification_fields() {
        let layer: Arc<[CatalogRecord]> = vec![make_buff_record(
            "XalatathWeaponScanTest",
            vec![
                ("Modification", vec![]),
                (
                    "Modification.WeaponScanValidationEnableArray",
                    vec![("value", "HeroWeapon")],
                ),
                (
                    "Modification.WeaponScanValidationDisableArray",
                    vec![("value", "OtherWeapon")],
                ),
                ("Modification.WeaponScanBonus", vec![("value", "2")]),
                (
                    "Modification.WeaponScanBonus.AccumulatorArray",
                    vec![("value", "SomeAcc")],
                ),
            ],
        )]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        let buff = catalog.simple_buff("XalatathWeaponScanTest").unwrap();
        assert!(buff.unevaluated.is_empty(), "unexpected unevaluated: {:?}", buff.unevaluated);
    }

    #[test]
    fn simple_buff_parses_vital_modifications_and_inheritance() {
        let layer: Arc<[CatalogRecord]> = vec![
            make_buff_tree_record(
                "ParentVitalBuff",
                None,
                vec![
                    ("Modification", Some(0), vec![]),
                    (
                        "Modification.VitalMaxArray",
                        Some(1),
                        vec![("index", "Life"), ("value", "100")],
                    ),
                    (
                        "Modification.VitalMaxArray.AccumulatorArray",
                        Some(2),
                        vec![("value", "IgnoredWhenRemoved")],
                    ),
                    (
                        "Modification.VitalMaxFractionArray",
                        Some(1),
                        vec![("index", "Shields")],
                    ),
                    (
                        "Modification.VitalMaxFractionArray.Value",
                        Some(4),
                        vec![("value", "0.25")],
                    ),
                    (
                        "Modification.VitalRegenArray",
                        Some(1),
                        vec![("index", "Life"), ("Value", "16")],
                    ),
                    (
                        "Modification.VitalMaxIncreaseAffectsCurrentArray",
                        Some(1),
                        vec![("index", "Life"), ("value", "1")],
                    ),
                ],
            ),
            make_buff_tree_record(
                "ChildVitalBuff",
                Some("ParentVitalBuff"),
                vec![
                    ("Modification", Some(0), vec![]),
                    (
                        "Modification.VitalMaxArray",
                        Some(1),
                        vec![("index", "Life"), ("removed", "1")],
                    ),
                    (
                        "Modification.VitalMaxAdditiveMultiplierArray",
                        Some(1),
                        vec![("index", "Energy"), ("value", "0.5")],
                    ),
                    (
                        "Modification.VitalRegenMultiplier",
                        Some(1),
                        vec![("index", "Energy"), ("value", "0.25")],
                    ),
                    (
                        "Modification.VitalMaxDecreaseAffectsCurrentArray",
                        Some(1),
                        vec![("index", "0"), ("value", "1")],
                    ),
                ],
            ),
        ]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        let buff = catalog.simple_buff("ChildVitalBuff").unwrap();
        assert!(buff.unevaluated.is_empty(), "unexpected unevaluated: {:?}", buff.unevaluated);
        assert_eq!(
            buff.vital_modifications,
            VitalModifications {
                max_add: [0, 0, 0],
                max_fraction: [0, 0x400, 0],
                max_multiplier: [0, 0, 0x800],
                regen_add: [0x1000, 0, 0],
                regen_multiplier: [0, 0, 0x400],
                increase_affects_current: [true, false, false],
                decrease_affects_current: [true, false, false],
            }
        );
    }

    #[test]
    fn simple_buff_fails_closed_on_vital_accumulator_array() {
        let layer: Arc<[CatalogRecord]> = vec![make_buff_tree_record(
            "VitalAccBuff",
            None,
            vec![
                ("Modification", Some(0), vec![]),
                (
                    "Modification.VitalMaxArray",
                    Some(1),
                    vec![("index", "Life"), ("value", "100")],
                ),
                (
                    "Modification.VitalMaxArray.AccumulatorArray",
                    Some(2),
                    vec![("value", "HeroScaleAcc")],
                ),
                (
                    "Modification.VitalRegenArray",
                    Some(1),
                    vec![("index", "Energy"), ("AccumulatorArray", "RegenAcc"), ("value", "8")],
                ),
            ],
        )]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        let buff = catalog.simple_buff("VitalAccBuff").unwrap();
        assert_eq!(
            buff.unevaluated,
            vec![
                "Modification.VitalMaxArray[Life].AccumulatorArray",
                "Modification.VitalRegenArray[Energy].AccumulatorArray",
            ]
        );
    }

    #[test]
    fn vital_modifications_update_max_current_and_damage_preservation() {
        // Base unit: 100/100 life (actually 80/100 so damage=20), 50/50 shields, 40/100 energy.
        let mut unit = make_test_unit(100 * 0x1000, 80 * 0x1000, 50 * 0x1000, 100 * 0x1000, 40 * 0x1000);

        // Buff A: +100 flat life (IncreaseAffectsCurrent=0 -> current stays 80, damage rises to 120),
        // +0.25 shield fraction (+12.5 -> 62.5, current stays 50), +0.50 energy multiplier (+50 -> 150, current=40).
        let buff_a = VitalModifications {
            max_add: [100 * 0x1000, 0, 0],
            max_fraction: [0, 0x400, 0],
            max_multiplier: [0, 0, 0x800],
            ..VitalModifications::default()
        };
        unit.apply_vital_modifications(&buff_a, 1);
        assert_eq!(unit.max_vitals, [200 * 0x1000, 62 * 0x1000 + 0x800, 150 * 0x1000]);
        assert_eq!(unit.current_vitals, [80 * 0x1000, 50 * 0x1000, 40 * 0x1000]);

        // Buff B (2 stacks): +0.50 life fraction each (+100 max from base 100) with
        // IncreaseAffectsCurrent=1 & DecreaseAffectsCurrent=1 -> damage stays 120, so current rises to 180.
        let buff_b = VitalModifications {
            max_fraction: [0x800, 0, 0],
            increase_affects_current: [true, false, false],
            decrease_affects_current: [true, false, false],
            ..VitalModifications::default()
        };
        unit.apply_vital_modifications(&buff_b, 2);
        assert_eq!(unit.max_vitals[0], 300 * 0x1000);
        assert_eq!(unit.current_vitals[0], 180 * 0x1000);

        // Remove Buff B (2 stacks) and Buff A (1 stack) -> restores initial state cleanly.
        unit.apply_vital_modifications(&buff_b, -2);
        unit.apply_vital_modifications(&buff_a, -1);
        assert_eq!(unit.max_vitals, [100 * 0x1000, 50 * 0x1000, 100 * 0x1000]);
        assert_eq!(unit.current_vitals, [80 * 0x1000, 50 * 0x1000, 40 * 0x1000]);

        // Negative VitalMaxArray clamps Life floor to 1.0 (0x1000) per 0xaabf10.
        let debuff = VitalModifications {
            max_add: [-200 * 0x1000, 0, -200 * 0x1000],
            ..VitalModifications::default()
        };
        unit.apply_vital_modifications(&debuff, 1);
        assert_eq!(unit.max_vitals[0], 0x1000);
        assert_eq!(unit.max_vitals[2], 0);
        assert_eq!(unit.current_vitals[2], 0);
    }

    #[test]
    fn vital_regen_modifications_scale_flat_and_multiplier() {
        let mut unit = make_test_unit(100 * 0x1000, 100 * 0x1000, 0, 100 * 0x1000, 100 * 0x1000);
        let buff = VitalModifications {
            regen_add: [0x800, 0, -0x400],
            regen_multiplier: [0x400, 0, 0x800],
            ..VitalModifications::default()
        };
        unit.apply_vital_modifications(&buff, 2);
        assert_eq!(unit.vital_regen_flat, [0x1000, 0, -0x800]);
        assert_eq!(unit.vital_regen_multiplier, [0x1800, 0x1000, 0x2000]);

        unit.apply_vital_modifications(&buff, -1);
        assert_eq!(unit.vital_regen_flat, [0x800, 0, -0x400]);
        assert_eq!(unit.vital_regen_multiplier, [0x1400, 0x1000, 0x1800]);

        unit.apply_vital_modifications(&buff, -1);
        assert_eq!(unit.vital_regen_flat, [0, 0, 0]);
        assert_eq!(unit.vital_regen_multiplier, [0x1000, 0x1000, 0x1000]);
    }
}

#[cfg(test)] #[path = "unit_pool_tests.rs"] mod extra_tests;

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
