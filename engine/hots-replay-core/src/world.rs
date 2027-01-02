use crate::fixed::{Fixed, Vec2Fixed};
use crate::fog::{FogOfWar, SightSource, DEFAULT_TEAM_COUNT};
use crate::pathing::{DynamicObstacle, PathingGrid};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const LOOPS_PER_SECOND: i32 = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnitConfig {
    pub radius: Fixed,
    pub separation_radius: Fixed,
    pub speed: Fixed,
    pub acceleration: Fixed,
    /// Authored CUnit.TurningRate in degrees per second while translating.
    pub turning_rate: Fixed,
    /// Authored CUnit.StationaryTurningRate in degrees per second.
    pub stationary_turning_rate: Fixed,
    pub collide_mask: u32,
    pub collision_plane: u32,
    pub push_priority: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommandKind {
    Move {
        target: Vec2Fixed,
    },
    QueueMove {
        target: Vec2Fixed,
    },
    Stop,
    BeginAbilityTargeting {
        link: u32,
    },
    CancelAbilityTargeting {
        link: u32,
    },
    CancelActiveAbility {
        link: u32,
    },
    Ability {
        link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
        turn_to_target: bool,
    },
    QueueAbility {
        link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
        turn_to_target: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayCommand {
    pub game_loop: u32,
    pub user_id: u8,
    pub sequence: u32,
    pub unit_id: u32,
    pub kind: CommandKind,
}

/// Deterministic outputs accepted by the simulation. Rendering and actor
/// playback consume these events, but may never manufacture an accepted cast:
/// costs, cooldown and command ordering are decided by `World` first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorldEvent {
    AbilityTargetingEntered {
        game_loop: u32,
        sequence: u32,
        unit_id: u32,
        ability_link: u32,
    },
    AbilityTargetingExited {
        game_loop: u32,
        sequence: u32,
        unit_id: u32,
        ability_link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
        cancelled: bool,
    },
    AbilityPrepStarted {
        game_loop: u32,
        sequence: u32,
        unit_id: u32,
        ability_link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
    },
    AbilityStarted {
        game_loop: u32,
        sequence: u32,
        unit_id: u32,
        ability_link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
    },
    AbilityEnded {
        game_loop: u32,
        sequence: u32,
        unit_id: u32,
        ability_link: u32,
        reason: AbilityEndReason,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatTickPhase {
    ValidateActiveAbilities,
    ApplyEffects,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AbilityEndReason {
    Cancelled,
    Interrupted,
    Finished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VitalState {
    pub current: Fixed,
    pub maximum: Fixed,
    pub regeneration_per_second: Fixed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VitalCostConfig {
    pub vital_link: u32,
    pub amount: Fixed,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AbilityResourceScope {
    Unit,
    Player,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AbilityChargeConfig {
    pub pool_link: u32,
    pub scope: AbilityResourceScope,
    pub maximum: u32,
    pub starting: u32,
    pub use_count: u32,
    pub hide_count: bool,
    pub recharge_loops: u32,
    pub restore_all_on_cooldown: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbilityConfig {
    pub link: u32,
    pub cooldown_loops: u32,
    pub cooldown_pool_link: u32,
    pub cooldown_scope: AbilityResourceScope,
    pub charge: Option<AbilityChargeConfig>,
    pub prep_loops: u32,
    pub cast_intro_loops: u32,
    pub cast_outro_loops: u32,
    pub finish_loops: u32,
    pub has_prep_effect: bool,
    pub allow_movement: bool,
    pub costs: Vec<VitalCostConfig>,
    pub lifecycle: AbilityLifecycleConfig,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AbilityStageMask(u8);

impl AbilityStageMask {
    pub const PREP: Self = Self(1 << 0);
    pub const CAST: Self = Self(1 << 1);
    pub const CHANNEL: Self = Self(1 << 2);
    pub const OUTRO: Self = Self(1 << 3);
    pub const FINISH: Self = Self(1 << 4);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, stage: AbilityTimingStage) -> bool {
        let bit = match stage {
            AbilityTimingStage::Prep => Self::PREP.0,
            AbilityTimingStage::Cast => Self::CAST.0,
            AbilityTimingStage::Channel => Self::CHANNEL.0,
            AbilityTimingStage::Outro => Self::OUTRO.0,
            AbilityTimingStage::Finish => Self::FINISH.0,
        };
        self.0 & bit != 0
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AbilityLifecycleConfig {
    pub refund_stages: AbilityStageMask,
    pub preemptable_stages: AbilityStageMask,
    pub validated_stages: AbilityStageMask,
    pub auto_queue_stages: AbilityStageMask,
    pub uninterruptible_stages: AbilityStageMask,
    pub interrupt_stages: AbilityStageMask,
    pub cancelable_stages: AbilityStageMask,
    pub show_progress_stages: AbilityStageMask,
    pub cancel_costs: Vec<VitalCostConfig>,
    pub interrupt_costs: Vec<VitalCostConfig>,
    /// Authored `RefundFraction.Cooldown`. `None` and the retail -1 sentinel
    /// retain the default full refund selected by `RefundArray`.
    pub refund_cooldown_fraction: Option<Fixed>,
    /// Authored `RefundFraction.Charge`. `None` and the retail -1 sentinel
    /// retain the default full charge refund selected by `RefundArray`.
    pub refund_charge_fraction: Option<Fixed>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbilityState {
    pub config: AbilityConfig,
    pub cooldown_until: u32,
    pub charge_count: Option<u32>,
    pub charge_recharge_until: u32,
    /// Duration of the currently running sequential pool recharge. This is
    /// captured from the ability which spent the charge; aliases in one pool
    /// are not allowed to change it merely by catalog iteration order.
    pub charge_recharge_loops: u32,
    pub charge_restore_all_on_cooldown: bool,
    /// Runtime availability after effective CBehavior.Modification ability
    /// masks have been applied. Cooldown and costs remain untouched while an
    /// ability is disabled.
    pub enabled: bool,
}

/// The authored CAbil timing stage currently owned by a unit. Channel duration
/// is attached by the effect/behavior runtime; the core never invents it from
/// an unrelated CAbil timing scalar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AbilityTimingStage {
    Prep,
    Cast,
    Channel,
    Outro,
    Finish,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActiveAbilityTiming {
    pub sequence: u32,
    pub ability_link: u32,
    pub stage: AbilityTimingStage,
    pub stage_started_loop: u32,
    pub stage_ends_loop: u32,
    pub target: Vec2Fixed,
    pub target_unit: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: u32,
    incarnation: u64,
    pub position: Vec2Fixed,
    pub velocity: Vec2Fixed,
    /// Last non-zero movement direction. The renderer keeps this direction
    /// after Stop so Stand blends in without snapping back to the spawn angle.
    pub facing: Vec2Fixed,
    pub config: UnitConfig,
    pub team: u8,
    pub sight: Fixed,
    pub provides_vision: bool,
    pub order: Option<CommandKind>,
    move_ability_enabled: bool,
    ground_motion: Option<GroundMotion>,
    path: VecDeque<Vec2Fixed>,
    queued_orders: VecDeque<QueuedOrder>,
}

/// Runtime ground-mover parameters, in Q12 per loop squared.
#[derive(Clone, Copy, Debug)]
struct GroundMotion {
    deceleration: i32,
    lateral_limit: i32,
    state: u8,
}

/// A unit identity that remains invalid after a runtime slot is recycled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnitHandle {
    pub id: u32,
    incarnation: u64,
}

#[derive(Clone, Debug)]
struct QueuedOrder {
    sequence: u32,
    /// Target identity and last position used for the current cast approach.
    approach: Option<(UnitHandle, Vec2Fixed)>,
    kind: QueuedOrderKind,
}

impl QueuedOrder {
    fn command(&self) -> CommandKind {
        match self.kind {
            QueuedOrderKind::Move { target } => CommandKind::Move { target },
            QueuedOrderKind::Ability { link, target, target_unit, turn_to_target } => {
                CommandKind::Ability { link, target, target_unit, turn_to_target }
            }
        }
    }
}

#[derive(Clone, Debug)]
enum QueuedOrderKind {
    Move {
        target: Vec2Fixed,
    },
    Ability {
        link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
        turn_to_target: bool,
    },
}

#[derive(Clone, Debug)]
struct ActiveAbilityOrder {
    sequence: u32,
    link: u32,
    target: Vec2Fixed,
    target_unit: Option<u32>,
    target_handle: Option<UnitHandle>,
    begin_loop: u32,
    prep_end_loop: u32,
    execute_loop: u32,
    channel_start_loop: Option<u32>,
    channel_end_loop: Option<u32>,
    outro_end_loop: u32,
    finish_loop: u32,
    executed: bool,
    allow_movement: bool,
}

fn active_stage_at_loop(active: &ActiveAbilityOrder, game_loop: u32) -> AbilityTimingStage {
    if game_loop < active.prep_end_loop {
        AbilityTimingStage::Prep
    } else if game_loop < active.execute_loop {
        AbilityTimingStage::Cast
    } else if active
        .channel_end_loop
        .is_some_and(|channel_end_loop| game_loop < channel_end_loop)
    {
        AbilityTimingStage::Channel
    } else if game_loop < active.outro_end_loop {
        AbilityTimingStage::Outro
    } else {
        AbilityTimingStage::Finish
    }
}

fn validation_stage_at_loop(active: &ActiveAbilityOrder, game_loop: u32) -> AbilityTimingStage {
    let observed_loop = if !active.executed && game_loop >= active.execute_loop {
        active.execute_loop.saturating_sub(1).max(active.begin_loop)
    } else {
        game_loop
    };
    active_stage_at_loop(active, observed_loop)
}

impl Unit {
    fn active_approach(&self) -> Option<&QueuedOrder> {
        self.queued_orders.front().filter(|pending| pending.approach.is_some())
    }

    fn cancel_approach(&mut self) {
        if self.active_approach().is_some() {
            self.queued_orders.pop_front();
            self.path.clear();
            self.order = None;
            self.velocity = Vec2Fixed::ZERO;
        }
    }

    /// Exact remaining result of the deterministic pathfinder. Renderers may
    /// visualize it, but cannot mutate simulation state through this view.
    pub fn planned_path(&self) -> impl Iterator<Item = Vec2Fixed> + '_ {
        self.path.iter().copied()
    }
}

#[derive(Clone, Debug)]
pub struct TraceSample {
    pub game_loop: u32,
    pub state_hash: u64,
}

pub struct World {
    game_loop: u32,
    next_incarnation: u64,
    pathing: PathingGrid,
    fog: FogOfWar,
    units: BTreeMap<u32, Unit>,
    unit_players: BTreeMap<u32, u32>,
    unit_vitals: BTreeMap<u32, BTreeMap<u32, VitalState>>,
    unit_abilities: BTreeMap<u32, BTreeMap<u32, AbilityState>>,
    /// Effective cast distance for a concrete command after authored range,
    /// slop and unit-radius flags have been resolved by the catalog runtime.
    /// Point-target commands are clamped before entering the core; this map is
    /// used only to approach a live unit target without spending early.
    ability_approach_ranges: BTreeMap<(u32, u32), Fixed>,
    /// Effective half-arc accepted by an ability turn. Zero means the unit
    /// must finish facing the target; 180 means no turn is required.
    ability_turn_deviations: BTreeMap<(u32, u32), Fixed>,
    /// Ability orders waiting for the authored stationary turn to complete.
    /// Cost/cooldown commitment starts only after this order is released.
    turning_abilities: BTreeMap<u32, QueuedOrder>,
    active_abilities: BTreeMap<u32, ActiveAbilityOrder>,
    targeting_abilities: BTreeMap<u32, u32>,
    static_sight_sources: BTreeMap<u64, SightSource>,
    static_sight_dirty: bool,
    commands: VecDeque<ReplayCommand>,
    events: VecDeque<WorldEvent>,
    trace: Vec<TraceSample>,
}

impl World {
    pub fn new(pathing: PathingGrid) -> Self {
        let fog = FogOfWar::new(&pathing, DEFAULT_TEAM_COUNT);
        Self {
            game_loop: 0,
            next_incarnation: 1,
            pathing,
            fog,
            units: BTreeMap::new(),
            unit_players: BTreeMap::new(),
            unit_vitals: BTreeMap::new(),
            unit_abilities: BTreeMap::new(),
            ability_approach_ranges: BTreeMap::new(),
            ability_turn_deviations: BTreeMap::new(),
            turning_abilities: BTreeMap::new(),
            active_abilities: BTreeMap::new(),
            targeting_abilities: BTreeMap::new(),
            static_sight_sources: BTreeMap::new(),
            static_sight_dirty: false,
            commands: VecDeque::new(),
            events: VecDeque::new(),
            trace: Vec::new(),
        }
    }

    pub const fn game_loop(&self) -> u32 {
        self.game_loop
    }

    pub fn spawn(&mut self, id: u32, position: Vec2Fixed, config: UnitConfig) -> bool {
        self.spawn_with_vision(id, position, config, u8::MAX, Fixed::ZERO)
    }

    pub fn spawn_with_vision(
        &mut self,
        id: u32,
        position: Vec2Fixed,
        config: UnitConfig,
        team: u8,
        sight: Fixed,
    ) -> bool {
        if self.units.contains_key(&id) || !self.pathing.position_is_clear(position, config.radius)
        {
            return false;
        }
        self.units.insert(
            id,
            Unit {
                id,
                incarnation: self.next_incarnation,
                position,
                velocity: Vec2Fixed::ZERO,
                facing: Vec2Fixed::from_ints(1, 0),
                config,
                team,
                sight,
                provides_vision: sight > Fixed::ZERO,
                order: None,
                move_ability_enabled: true,
                ground_motion: None,
                path: VecDeque::new(),
                queued_orders: VecDeque::new(),
            },
        );
        self.next_incarnation = self.next_incarnation.wrapping_add(1);
        self.unit_players.insert(id, id);
        true
    }

    pub fn unit(&self, id: u32) -> Option<&Unit> {
        self.units.get(&id)
    }

    pub fn unit_handle(&self, id: u32) -> Option<UnitHandle> {
        Some(UnitHandle { id, incarnation: self.unit(id)?.incarnation })
    }

    pub fn resolve_unit_handle(&self, handle: UnitHandle) -> Option<&Unit> {
        self.unit(handle.id).filter(|unit| unit.incarnation == handle.incarnation)
    }

    pub fn despawn(&mut self, id: u32) -> bool {
        let removed = self.units.remove(&id).is_some();
        self.unit_players.remove(&id);
        self.unit_vitals.remove(&id);
        self.unit_abilities.remove(&id);
        self.ability_approach_ranges
            .retain(|(unit_id, _), _| *unit_id != id);
        self.ability_turn_deviations
            .retain(|(unit_id, _), _| *unit_id != id);
        self.turning_abilities.remove(&id);
        self.active_abilities.remove(&id);
        removed
    }

    /// Assigns the owning player used by retail resource pools whose
    /// `Location` is `Player`. Unit-scoped pools remain isolated.
    pub fn set_unit_player_owner(&mut self, unit_id: u32, player_id: u32) -> bool {
        if !self.units.contains_key(&unit_id) {
            return false;
        }
        self.unit_players.insert(unit_id, player_id);
        true
    }

    fn resource_unit_ids(&self, unit_id: u32, scope: AbilityResourceScope) -> Vec<u32> {
        if scope == AbilityResourceScope::Unit {
            return vec![unit_id];
        }
        let owner = self.unit_players.get(&unit_id).copied().unwrap_or(unit_id);
        self.unit_players
            .iter()
            .filter_map(|(candidate, candidate_owner)| {
                (*candidate_owner == owner && self.units.contains_key(candidate))
                    .then_some(*candidate)
            })
            .collect()
    }

    fn resource_owner_key(&self, unit_id: u32, scope: AbilityResourceScope) -> u32 {
        match scope {
            AbilityResourceScope::Unit => unit_id,
            AbilityResourceScope::Player => {
                self.unit_players.get(&unit_id).copied().unwrap_or(unit_id)
            }
        }
    }

    pub fn set_unit_facing(&mut self, id: u32, facing: Vec2Fixed) -> bool {
        if facing == Vec2Fixed::ZERO {
            return false;
        }
        let Some(unit) = self.units.get_mut(&id) else {
            return false;
        };
        unit.facing = facing.with_length(Fixed::from_int(1));
        true
    }

    pub fn configure_ground_motion(&mut self, id: u32, deceleration: i32, lateral_acceleration: i32) -> bool {
        let Some(unit) = self.units.get_mut(&id) else { return false };
        if deceleration < 0 || lateral_acceleration < 0 {
            return false;
        }
        unit.ground_motion = Some(GroundMotion {
            deceleration,
            lateral_limit: lateral_acceleration.saturating_mul(4),
            state: 9,
        });
        true
    }

    /// Installs the displacement and orientation sampled in the same recorded tick.
    pub fn set_recorded_motion(
        &mut self, id: u32, position: Vec2Fixed, velocity: Vec2Fixed, facing: Vec2Fixed,
    ) -> bool {
        let Some(unit) = self.units.get_mut(&id) else {
            return false;
        };
        unit.position = position;
        unit.velocity = velocity;
        if facing != Vec2Fixed::ZERO {
            unit.facing = facing.with_length(Fixed::from_int(1));
        }
        true
    }

    /// Effect movers own their collision/arrival semantics, so projectiles
    /// need a deterministic relocation primitive that does not invoke the
    /// ground pathfinder used by ordinary Move orders.
    pub fn relocate_unit(&mut self, id: u32, position: Vec2Fixed) -> bool {
        let Some(unit) = self.units.get_mut(&id) else {
            return false;
        };
        unit.position = position;
        true
    }

    /// Applies one authored simulation-loop displacement without changing the
    /// unit's facing. HotS force effects are commonly repeated by a behavior at
    /// 1/16 s intervals, so the effect runtime converts force speed to this
    /// per-loop delta before calling the deterministic world.
    pub fn displace_unit(&mut self, id: u32, delta: Vec2Fixed, allow_unpathable: bool) -> bool {
        if delta == Vec2Fixed::ZERO {
            return false;
        }
        let Some(unit) = self.units.get(&id) else {
            return false;
        };
        let origin = unit.position;
        let candidate = origin + delta;
        let radius = unit.config.radius;
        let collision_plane = unit.config.collision_plane;
        if !allow_unpathable
            && !self.pathing.segment_is_clear_at(
                origin,
                candidate,
                radius,
                collision_plane,
                self.game_loop,
            )
        {
            return false;
        }
        let Some(unit) = self.units.get_mut(&id) else {
            return false;
        };
        unit.position = candidate;
        unit.velocity = delta;
        true
    }

    pub fn cancel_unit_order(&mut self, id: u32) -> bool {
        let Some(unit) = self.units.get_mut(&id) else {
            return false;
        };
        unit.cancel_approach();
        unit.order = None;
        unit.path.clear();
        unit.velocity = Vec2Fixed::ZERO;
        self.turning_abilities.remove(&id);
        true
    }

    pub fn units(&self) -> impl Iterator<Item = &Unit> {
        self.units.values()
    }

    pub fn current_unit_order(&self, unit_id: u32) -> Option<CommandKind> {
        let unit = self.unit(unit_id)?;
        if let Some(pending) = unit.active_approach() {
            return Some(pending.command());
        }
        unit.order.clone()
    }

    pub fn queued_unit_orders(&self, unit_id: u32) -> impl Iterator<Item = CommandKind> + '_ {
        self.units.get(&unit_id).into_iter().flat_map(|unit| {
            unit.queued_orders.iter().filter(|order| order.approach.is_none()).map(QueuedOrder::command)
        })
    }

    pub fn unit_order_may_be_ability_approach(&self, unit_id: u32) -> bool {
        self.unit(unit_id).and_then(Unit::active_approach).is_some()
    }

    pub fn configure_unit_vital(
        &mut self,
        unit_id: u32,
        vital_link: u32,
        state: VitalState,
    ) -> bool {
        if !self.units.contains_key(&unit_id) || state.maximum < Fixed::ZERO {
            return false;
        }
        self.unit_vitals.entry(unit_id).or_default().insert(
            vital_link,
            VitalState {
                current: state.current.clamp(Fixed::ZERO, state.maximum),
                ..state
            },
        );
        true
    }

    pub fn unit_vital(&self, unit_id: u32, vital_link: u32) -> Option<&VitalState> {
        self.unit_vitals.get(&unit_id)?.get(&vital_link)
    }

    pub fn modify_unit_vital(&mut self, unit_id: u32, vital_link: u32, delta: Fixed) -> bool {
        let Some(vital) = self
            .unit_vitals
            .get_mut(&unit_id)
            .and_then(|vitals| vitals.get_mut(&vital_link))
        else {
            return false;
        };
        vital.current = (vital.current + delta).clamp(Fixed::ZERO, vital.maximum);
        true
    }

    pub fn unit_vitals(&self, unit_id: u32) -> impl Iterator<Item = (&u32, &VitalState)> {
        self.unit_vitals.get(&unit_id).into_iter().flatten()
    }

    pub fn configure_unit_ability(&mut self, unit_id: u32, config: AbilityConfig) -> bool {
        if !self.units.contains_key(&unit_id) {
            return false;
        }
        let shared_charge_state = config.charge.and_then(|charge| {
            self.resource_unit_ids(unit_id, charge.scope)
                .into_iter()
                .find_map(|resource_unit_id| {
                    self.unit_abilities
                        .get(&resource_unit_id)
                        .and_then(|abilities| {
                            abilities.values().find_map(|ability| {
                                (ability.config.charge.is_some_and(|value| {
                                    value.pool_link == charge.pool_link
                                        && value.scope == charge.scope
                                }))
                                .then_some((
                                    ability.charge_count,
                                    ability.charge_recharge_until,
                                    ability.charge_recharge_loops,
                                    ability.charge_restore_all_on_cooldown,
                                ))
                            })
                        })
                })
        });
        let shared_cooldown_until = (config.charge.is_none())
            .then(|| {
                self.resource_unit_ids(unit_id, config.cooldown_scope)
                    .into_iter()
                    .find_map(|resource_unit_id| {
                        self.unit_abilities
                            .get(&resource_unit_id)
                            .and_then(|abilities| {
                                abilities.values().find_map(|ability| {
                                    (ability.config.charge.is_none()
                                        && ability.config.cooldown_pool_link
                                            == config.cooldown_pool_link
                                        && ability.config.cooldown_scope == config.cooldown_scope)
                                        .then_some(ability.cooldown_until)
                                })
                            })
                    })
            })
            .flatten()
            .unwrap_or(0);
        let charge_count = shared_charge_state
            .and_then(|(count, _, _, _)| count)
            .or_else(|| {
                config
                    .charge
                    .map(|charge| charge.starting.min(charge.maximum))
            });
        let charge_recharge_until = shared_charge_state.map_or(0, |(_, until, _, _)| until);
        let charge_recharge_loops = shared_charge_state.map_or(0, |(_, _, loops, _)| loops);
        let charge_restore_all_on_cooldown =
            shared_charge_state.is_some_and(|(_, _, _, restore_all)| restore_all);
        self.unit_abilities.entry(unit_id).or_default().insert(
            config.link,
            AbilityState {
                config,
                cooldown_until: shared_cooldown_until,
                charge_count,
                charge_recharge_until,
                charge_recharge_loops,
                charge_restore_all_on_cooldown,
                enabled: true,
            },
        );
        true
    }

    pub fn set_unit_ability_enabled(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        enabled: bool,
    ) -> bool {
        {
            let Some(ability) = self
                .unit_abilities
                .get_mut(&unit_id)
                .and_then(|abilities| abilities.get_mut(&ability_link))
            else {
                return false;
            };
            ability.enabled = enabled;
        }
        if !enabled {
            if let Some(unit) = self.units.get_mut(&unit_id) {
                if unit.active_approach().is_some_and(|order| {
                    matches!(order.kind, QueuedOrderKind::Ability { link, .. } if link == ability_link)
                }) {
                    unit.cancel_approach();
                }
            }
        }
        if !enabled && self.targeting_abilities.get(&unit_id).copied() == Some(ability_link) {
            self.targeting_abilities.remove(&unit_id);
        }
        if !enabled
            && self.turning_abilities.get(&unit_id).is_some_and(|order| {
                matches!(&order.kind, QueuedOrderKind::Ability { link, .. } if *link == ability_link)
            })
        {
            self.turning_abilities.remove(&unit_id);
            if let Some(unit) = self.units.get_mut(&unit_id) {
                unit.order = None;
            }
        }
        if !enabled
            && self
                .active_abilities
                .get(&unit_id)
                .is_some_and(|active| active.link == ability_link)
        {
            self.interrupt_active_ability(unit_id, 0);
        }
        true
    }

    pub fn set_unit_move_ability_enabled(&mut self, unit_id: u32, enabled: bool) -> bool {
        let Some(unit) = self.units.get_mut(&unit_id) else {
            return false;
        };
        unit.move_ability_enabled = enabled;
        true
    }

    /// Replaces authored cooldown/cost data without resetting an in-flight
    /// cooldown. This is used when CTalent catalog modifications become
    /// active during a deterministic match.
    pub fn update_unit_ability_config(&mut self, unit_id: u32, config: AbilityConfig) -> bool {
        let Some(ability) = self
            .unit_abilities
            .get_mut(&unit_id)
            .and_then(|abilities| abilities.get_mut(&config.link))
        else {
            return false;
        };
        ability.config = config;
        true
    }

    pub fn unit_ability(&self, unit_id: u32, ability_link: u32) -> Option<&AbilityState> {
        self.unit_abilities.get(&unit_id)?.get(&ability_link)
    }

    /// Read a named charge pool in its authored scope. Conflicting pool
    /// maxima/counts across aliases have no single observable value here.
    pub fn unit_charge_pool_balance(
        &self,
        unit_id: u32,
        pool_link: u32,
        scope: AbilityResourceScope,
    ) -> Option<(u32, u32)> {
        let mut aliases = self
            .resource_unit_ids(unit_id, scope)
            .into_iter()
            .filter_map(|id| self.unit_abilities.get(&id))
            .flat_map(BTreeMap::values)
            .filter_map(|state| {
                let charge = state.config.charge?;
                (charge.pool_link == pool_link && charge.scope == scope)
                    .then(|| state.charge_count.map(|count| (charge.maximum, count)))
                    .flatten()
            });
        let balance = aliases.next()?;
        aliases.all(|alias| alias == balance).then_some(balance)
    }

    /// Installs the exact runtime distance accepted by the native catalog
    /// resolver for a unit-target command. `None` explicitly disables
    /// approach behavior for point/instant commands.
    pub fn set_unit_ability_approach_range(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        maximum_range: Option<Fixed>,
    ) -> bool {
        if self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&ability_link))
            .is_none()
        {
            return false;
        }
        if let Some(maximum_range) = maximum_range {
            self.ability_approach_ranges
                .insert((unit_id, ability_link), maximum_range.max(Fixed::ZERO));
        } else {
            self.ability_approach_ranges
                .remove(&(unit_id, ability_link));
        }
        true
    }

    /// Installs the effective authored ability half-arc used by the deterministic
    /// pre-cast turn. `None` retains legacy immediate execution for callers
    /// without catalog data; zero requires exact facing.
    pub fn set_unit_ability_turn_deviation(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        maximum_deviation: Option<Fixed>,
    ) -> bool {
        if self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&ability_link))
            .is_none()
        {
            return false;
        }
        if let Some(maximum_deviation) = maximum_deviation {
            self.ability_turn_deviations.insert(
                (unit_id, ability_link),
                maximum_deviation.clamp(Fixed::ZERO, Fixed::from_int(180)),
            );
        } else {
            self.ability_turn_deviations
                .remove(&(unit_id, ability_link));
        }
        true
    }

    pub fn active_ability_timing(&self, unit_id: u32) -> Option<ActiveAbilityTiming> {
        let active = self.active_abilities.get(&unit_id)?;
        // `game_loop` is the next loop to process; exposed state represents
        // the loop which has just completed.
        let observed_loop = self.game_loop.saturating_sub(1);
        let (stage, stage_started_loop, stage_ends_loop) = if observed_loop < active.prep_end_loop {
            (
                AbilityTimingStage::Prep,
                active.begin_loop,
                active.prep_end_loop,
            )
        } else if observed_loop < active.execute_loop {
            (
                AbilityTimingStage::Cast,
                active.prep_end_loop,
                active.execute_loop,
            )
        } else if active
            .channel_end_loop
            .is_some_and(|channel_end_loop| observed_loop < channel_end_loop)
        {
            (
                AbilityTimingStage::Channel,
                active.channel_start_loop.unwrap_or(active.execute_loop),
                active.channel_end_loop.unwrap_or(active.execute_loop),
            )
        } else if observed_loop < active.outro_end_loop {
            (
                AbilityTimingStage::Outro,
                active.execute_loop,
                active.outro_end_loop,
            )
        } else {
            (
                AbilityTimingStage::Finish,
                active.outro_end_loop,
                active.finish_loop,
            )
        };
        Some(ActiveAbilityTiming {
            sequence: active.sequence,
            ability_link: active.link,
            stage,
            stage_started_loop,
            stage_ends_loop,
            target: active.target,
            target_unit: active.target_unit,
        })
    }

    pub fn active_ability_validation_stage(&self, unit_id: u32) -> Option<AbilityTimingStage> {
        self.active_abilities
            .get(&unit_id)
            .map(|active| validation_stage_at_loop(active, self.game_loop))
    }

    pub fn active_ability_target_unit(&self, unit_id: u32) -> Option<&Unit> {
        let handle = self.active_abilities.get(&unit_id)?.target_handle?;
        self.resolve_unit_handle(handle)
    }

    /// Apply a deterministic external interrupt (stun, silence or behavior
    /// transition). The authored stage arrays decide whether it succeeds.
    pub fn interrupt_active_ability(&mut self, unit_id: u32, sequence: u32) -> bool {
        self.end_active_ability(unit_id, sequence, AbilityEndReason::Interrupted, false)
    }

    /// Ends an order whose authored CAbil validators failed in a stage marked
    /// by `ValidatedArray`. Validation failure is an engine-owned cancellation:
    /// it bypasses the user `CancelableArray` gate but keeps authored refund
    /// and cancel-cost semantics for the exact current stage.
    pub fn invalidate_active_ability(&mut self, unit_id: u32, sequence: u32) -> bool {
        let Some(active) = self.active_abilities.get(&unit_id).cloned() else {
            return false;
        };
        if active.sequence != sequence {
            return false;
        }
        let Some(config) = self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&active.link))
            .map(|ability| ability.config.clone())
        else {
            return false;
        };
        let stage = validation_stage_at_loop(&active, self.game_loop);
        if !config.lifecycle.validated_stages.contains(stage) {
            return false;
        }
        self.events.retain(|event| {
            !matches!(
                event,
                WorldEvent::AbilityStarted {
                    sequence: event_sequence,
                    unit_id: event_unit_id,
                    ..
                } if *event_sequence == active.sequence && *event_unit_id == unit_id
            )
        });
        self.end_active_ability_checked(unit_id, sequence, AbilityEndReason::Cancelled, false, true)
    }

    /// Hand the post-cast stage to an authored effect/behavior lifetime. The
    /// caller supplies the exact expiration loop compiled from GameData.
    pub fn begin_behavior_channel(
        &mut self,
        unit_id: u32,
        sequence: u32,
        ability_link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
        channel_end_loop: u32,
    ) -> bool {
        if channel_end_loop <= self.game_loop || !self.units.contains_key(&unit_id) {
            return false;
        }
        let Some(config) = self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&ability_link))
            .map(|ability| ability.config.clone())
        else {
            return false;
        };
        let channel_start_loop = self.game_loop;
        let outro_end_loop = channel_end_loop.saturating_add(config.cast_outro_loops);
        let finish_loop = outro_end_loop.saturating_add(config.finish_loops);
        if let Some(active) = self
            .active_abilities
            .get_mut(&unit_id)
            .filter(|active| active.link == ability_link && active.sequence == sequence)
        {
            active.channel_start_loop = Some(channel_start_loop);
            active.channel_end_loop = Some(channel_end_loop);
            active.outro_end_loop = outro_end_loop;
            active.finish_loop = finish_loop;
        } else {
            let target_handle = target_unit.and_then(|id| self.unit_handle(id));
            self.active_abilities.insert(
                unit_id,
                ActiveAbilityOrder {
                    sequence,
                    link: ability_link,
                    target,
                    target_unit,
                    target_handle,
                    begin_loop: channel_start_loop,
                    prep_end_loop: channel_start_loop,
                    execute_loop: channel_start_loop,
                    channel_start_loop: Some(channel_start_loop),
                    channel_end_loop: Some(channel_end_loop),
                    outro_end_loop,
                    finish_loop,
                    executed: true,
                    allow_movement: config.allow_movement,
                },
            );
        }
        if let Some(unit) = self.units.get_mut(&unit_id) {
            unit.order = Some(CommandKind::Ability {
                link: ability_link,
                target,
                target_unit,
                turn_to_target: false,
            });
            if !config.allow_movement {
                unit.path.clear();
                unit.velocity = Vec2Fixed::ZERO;
            }
        }
        true
    }

    /// End a channel because its authoritative behavior/effect owner ended.
    /// This is a normal graph completion, not a user cancel or external
    /// interrupt, so refund/interrupt arrays are intentionally not applied.
    pub fn finish_behavior_channel(&mut self, unit_id: u32, ability_link: u32) -> bool {
        let Some(active) = self.active_abilities.get(&unit_id).cloned() else {
            return false;
        };
        if active.link != ability_link
            || active_stage_at_loop(&active, self.game_loop) != AbilityTimingStage::Channel
        {
            return false;
        }
        self.active_abilities.remove(&unit_id);
        if let Some(unit) = self.units.get_mut(&unit_id) {
            if matches!(unit.order, Some(CommandKind::Ability { link, .. }) if link == ability_link)
            {
                unit.order = None;
            }
        }
        self.events.push_back(WorldEvent::AbilityEnded {
            game_loop: self.game_loop,
            sequence: active.sequence,
            unit_id,
            ability_link,
            reason: AbilityEndReason::Finished,
        });
        true
    }

    pub fn set_unit_ability_cooldown_duration(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        cooldown_loops: u32,
    ) -> bool {
        let Some(ability) = self
            .unit_abilities
            .get_mut(&unit_id)
            .and_then(|abilities| abilities.get_mut(&ability_link))
        else {
            return false;
        };
        ability.config.cooldown_loops = cooldown_loops;
        true
    }

    pub fn set_unit_ability_vital_cost(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        vital_link: u32,
        amount: Fixed,
    ) -> bool {
        let Some(ability) = self
            .unit_abilities
            .get_mut(&unit_id)
            .and_then(|abilities| abilities.get_mut(&ability_link))
        else {
            return false;
        };
        if let Some(cost) = ability
            .config
            .costs
            .iter_mut()
            .find(|cost| cost.vital_link == vital_link)
        {
            cost.amount = amount.max(Fixed::ZERO);
        } else {
            ability.config.costs.push(VitalCostConfig {
                vital_link,
                amount: amount.max(Fixed::ZERO),
            });
        }
        true
    }

    pub fn set_unit_ability_cooldown_remaining(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        remaining_loops: u32,
    ) -> bool {
        let Some(config) = self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&ability_link))
            .map(|ability| ability.config.clone())
        else {
            return false;
        };
        let until = self.game_loop.saturating_add(remaining_loops);
        if let Some(charge) = config.charge {
            for resource_unit_id in self.resource_unit_ids(unit_id, charge.scope) {
                let Some(abilities) = self.unit_abilities.get_mut(&resource_unit_id) else {
                    continue;
                };
                for ability in abilities.values_mut().filter(|ability| {
                    ability.config.charge.is_some_and(|value| {
                        value.pool_link == charge.pool_link && value.scope == charge.scope
                    })
                }) {
                    ability.charge_recharge_until = until;
                    ability.cooldown_until = until;
                }
            }
        } else {
            for resource_unit_id in self.resource_unit_ids(unit_id, config.cooldown_scope) {
                let Some(abilities) = self.unit_abilities.get_mut(&resource_unit_id) else {
                    continue;
                };
                for ability in abilities.values_mut().filter(|ability| {
                    ability.config.charge.is_none()
                        && ability.config.cooldown_pool_link == config.cooldown_pool_link
                        && ability.config.cooldown_scope == config.cooldown_scope
                }) {
                    ability.cooldown_until = until;
                }
            }
        }
        true
    }

    pub fn add_unit_ability_cooldown(
        &mut self,
        unit_id: u32,
        ability_link: u32,
        delta_loops: i32,
    ) -> bool {
        let Some(ability) = self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&ability_link))
        else {
            return false;
        };
        let remaining = ability.cooldown_until.saturating_sub(self.game_loop);
        let adjusted = if delta_loops >= 0 {
            remaining.saturating_add(delta_loops as u32)
        } else {
            remaining.saturating_sub(delta_loops.unsigned_abs())
        };
        self.set_unit_ability_cooldown_remaining(unit_id, ability_link, adjusted)
    }

    pub const fn pathing(&self) -> &PathingGrid {
        &self.pathing
    }

    pub fn pathing_mut(&mut self) -> &mut PathingGrid {
        &mut self.pathing
    }

    pub const fn fog(&self) -> &FogOfWar {
        &self.fog
    }

    pub fn fog_mut(&mut self) -> &mut FogOfWar {
        &mut self.fog
    }

    /// Registers a stationary retail visibility emitter without forcing it
    /// onto the movement grid. Structures normally occupy their own blocked
    /// footprint, so representing them as movable `Unit`s would reject the
    /// spawn and silently remove their vision.
    pub fn upsert_static_sight_source(&mut self, id: u64, source: SightSource) {
        if self.static_sight_sources.get(&id) != Some(&source) {
            self.static_sight_sources.insert(id, source);
            self.static_sight_dirty = true;
        }
    }

    pub fn remove_static_sight_source(&mut self, id: u64) -> Option<SightSource> {
        let removed = self.static_sight_sources.remove(&id);
        self.static_sight_dirty |= removed.is_some();
        removed
    }

    pub fn static_sight_sources(&self) -> impl Iterator<Item = (&u64, &SightSource)> {
        self.static_sight_sources.iter()
    }

    pub fn reveal_permanent_circle(&mut self, team: u8, center: Vec2Fixed, radius: Fixed) {
        self.fog
            .reveal_permanent_circle(&self.pathing, team, center, radius);
    }

    pub fn reveal_permanent_rect(&mut self, team: u8, minimum: Vec2Fixed, maximum: Vec2Fixed) {
        self.fog
            .reveal_permanent_rect(&self.pathing, team, minimum, maximum);
    }

    pub fn reveal_permanent_diamond(
        &mut self,
        team: u8,
        center: Vec2Fixed,
        width: Fixed,
        height: Fixed,
    ) {
        self.fog
            .reveal_permanent_diamond(&self.pathing, team, center, width, height);
    }

    pub fn upsert_obstacle(&mut self, obstacle: DynamicObstacle) {
        self.pathing.upsert_dynamic_obstacle(obstacle);
        self.static_sight_dirty = true;
        self.repath_all_moving_units();
    }

    pub fn remove_obstacle(&mut self, id: u64) {
        if self.pathing.remove_dynamic_obstacle(id).is_some() {
            self.static_sight_dirty = true;
            self.repath_all_moving_units();
        }
    }

    pub fn queue_command(&mut self, command: ReplayCommand) {
        let key = command_key(&command);
        let index = self
            .commands
            .partition_point(|item| command_key(item) <= key);
        self.commands.insert(index, command);
    }

    pub fn drain_events(&mut self) -> impl Iterator<Item = WorldEvent> + '_ {
        self.events.drain(..)
    }

    pub fn step(&mut self, loops: u32) {
        self.step_with_effects(loops, |_, _| {});
    }

    /// Run the caller's combat effects after each world update and record the
    /// resulting world state. State owned by the caller is outside this trace.
    pub fn step_with_effects(
        &mut self,
        loops: u32,
        mut run_combat_phase: impl FnMut(&mut Self, CombatTickPhase),
    ) {
        for _ in 0..loops {
            self.advance_ability_charges();
            self.apply_commands();
            self.regenerate_vitals();
            run_combat_phase(self, CombatTickPhase::ValidateActiveAbilities);
            self.advance_active_abilities();
            self.advance_ability_turns();
            self.refresh_ability_approaches();
            self.advance_orders();
            self.advance_queued_orders();
            self.resolve_dynamic_collisions();
            let obstacle_count = self.pathing.dynamic_obstacles().count();
            self.pathing.prune_expired_obstacles(self.game_loop);
            self.static_sight_dirty |= self.pathing.dynamic_obstacles().count() != obstacle_count;
            self.refresh_fog();
            self.game_loop = self.game_loop.wrapping_add(1);
            run_combat_phase(self, CombatTickPhase::ApplyEffects);
            self.trace.push(TraceSample {
                game_loop: self.game_loop,
                state_hash: self.state_hash(),
            });
        }
    }

    pub fn state_hash(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325_u64;
        fn write(hash: &mut u64, value: u64) {
            for byte in value.to_le_bytes() {
                *hash ^= byte as u64;
                *hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        write(&mut hash, self.game_loop as u64);
        write(&mut hash, self.next_incarnation);
        for unit in self.units.values() {
            write(&mut hash, unit.id as u64);
            write(&mut hash, unit.incarnation);
            write(
                &mut hash,
                self.unit_players
                    .get(&unit.id)
                    .copied()
                    .map_or(unit.id as u64, u64::from),
            );
            write(&mut hash, unit.position.x.raw() as u32 as u64);
            write(&mut hash, unit.position.y.raw() as u32 as u64);
            write(&mut hash, unit.velocity.x.raw() as u32 as u64);
            write(&mut hash, unit.velocity.y.raw() as u32 as u64);
            write(&mut hash, unit.facing.x.raw() as u32 as u64);
            write(&mut hash, unit.facing.y.raw() as u32 as u64);
            for value in [
                unit.config.radius,
                unit.config.separation_radius,
                unit.config.speed,
                unit.config.acceleration,
                unit.config.turning_rate,
                unit.config.stationary_turning_rate,
            ] {
                write(&mut hash, value.raw() as u32 as u64);
            }
            write(&mut hash, u64::from(unit.config.collide_mask));
            write(&mut hash, u64::from(unit.config.collision_plane));
            write(&mut hash, u64::from(unit.config.push_priority));
            write(&mut hash, u64::from(unit.team));
            write(&mut hash, u64::from(unit.move_ability_enabled));
            if let Some(motion) = unit.ground_motion {
                write(&mut hash, motion.deceleration as u64);
                write(&mut hash, motion.lateral_limit as u64);
                write(&mut hash, motion.state as u64);
            }
            write(&mut hash, unit.path.len() as u64);
            for waypoint in &unit.path {
                write(&mut hash, waypoint.x.raw() as u32 as u64);
                write(&mut hash, waypoint.y.raw() as u32 as u64);
            }
            write(&mut hash, unit.queued_orders.len() as u64);
            for queued in &unit.queued_orders {
                write(&mut hash, queued.sequence as u64);
                if let Some((handle, position)) = queued.approach {
                    write(&mut hash, handle.incarnation);
                    write(&mut hash, position.x.raw() as u32 as u64);
                    write(&mut hash, position.y.raw() as u32 as u64);
                }
                match &queued.kind {
                    QueuedOrderKind::Move { target } => {
                        write(&mut hash, 1);
                        write(&mut hash, target.x.raw() as u32 as u64);
                        write(&mut hash, target.y.raw() as u32 as u64);
                    }
                    QueuedOrderKind::Ability {
                        link,
                        target,
                        target_unit,
                        turn_to_target,
                    } => {
                        write(&mut hash, 2);
                        write(&mut hash, *link as u64);
                        write(&mut hash, target.x.raw() as u32 as u64);
                        write(&mut hash, target.y.raw() as u32 as u64);
                        write(&mut hash, target_unit.map_or(u64::MAX, u64::from));
                        write(&mut hash, u64::from(*turn_to_target));
                    }
                }
            }
        }
        for (unit_id, vitals) in &self.unit_vitals {
            write(&mut hash, *unit_id as u64);
            for (vital_link, vital) in vitals {
                write(&mut hash, *vital_link as u64);
                write(&mut hash, vital.current.raw() as u32 as u64);
                write(&mut hash, vital.maximum.raw() as u32 as u64);
                write(&mut hash, vital.regeneration_per_second.raw() as u32 as u64);
            }
        }
        for (unit_id, abilities) in &self.unit_abilities {
            write(&mut hash, *unit_id as u64);
            for (ability_link, ability) in abilities {
                write(&mut hash, *ability_link as u64);
                write(&mut hash, ability.cooldown_until as u64);
                write(&mut hash, ability.charge_count.map_or(u64::MAX, u64::from));
                write(&mut hash, ability.charge_recharge_until as u64);
                write(&mut hash, ability.charge_recharge_loops as u64);
                write(&mut hash, u64::from(ability.charge_restore_all_on_cooldown));
                write(&mut hash, u64::from(ability.enabled));
            }
        }
        for ((unit_id, ability_link), maximum_range) in &self.ability_approach_ranges {
            write(&mut hash, *unit_id as u64);
            write(&mut hash, *ability_link as u64);
            write(&mut hash, maximum_range.raw() as u32 as u64);
        }
        for ((unit_id, ability_link), maximum_deviation) in &self.ability_turn_deviations {
            write(&mut hash, *unit_id as u64);
            write(&mut hash, *ability_link as u64);
            write(&mut hash, maximum_deviation.raw() as u32 as u64);
        }
        for (unit_id, order) in &self.turning_abilities {
            write(&mut hash, *unit_id as u64);
            write(&mut hash, order.sequence as u64);
            if let Some((handle, _)) = order.approach {
                write(&mut hash, handle.incarnation);
            }
            if let QueuedOrderKind::Ability {
                link,
                target,
                target_unit,
                turn_to_target,
            } = &order.kind
            {
                write(&mut hash, *link as u64);
                write(&mut hash, target.x.raw() as u32 as u64);
                write(&mut hash, target.y.raw() as u32 as u64);
                write(&mut hash, target_unit.map_or(u64::MAX, u64::from));
                write(&mut hash, u64::from(*turn_to_target));
            }
        }
        for (unit_id, active) in &self.active_abilities {
            write(&mut hash, *unit_id as u64);
            write(&mut hash, active.sequence as u64);
            write(&mut hash, active.link as u64);
            write(&mut hash, active.target.x.raw() as u32 as u64);
            write(&mut hash, active.target.y.raw() as u32 as u64);
            write(&mut hash, active.target_unit.map_or(u64::MAX, u64::from));
            write(&mut hash, active.target_handle.map_or(0, |handle| handle.incarnation));
            write(&mut hash, active.begin_loop as u64);
            write(&mut hash, active.prep_end_loop as u64);
            write(&mut hash, active.execute_loop as u64);
            write(
                &mut hash,
                active.channel_start_loop.map_or(u64::MAX, u64::from),
            );
            write(
                &mut hash,
                active.channel_end_loop.map_or(u64::MAX, u64::from),
            );
            write(&mut hash, active.outro_end_loop as u64);
            write(&mut hash, active.finish_loop as u64);
            write(&mut hash, u64::from(active.executed));
            write(&mut hash, u64::from(active.allow_movement));
        }
        for (unit_id, ability_link) in &self.targeting_abilities {
            write(&mut hash, *unit_id as u64);
            write(&mut hash, *ability_link as u64);
        }
        for (id, source) in &self.static_sight_sources {
            write(&mut hash, *id);
            write(&mut hash, source.team as u64);
            write(&mut hash, source.position.x.raw() as u32 as u64);
            write(&mut hash, source.position.y.raw() as u32 as u64);
            write(&mut hash, source.radius.raw() as u32 as u64);
            write(&mut hash, u64::from(source.enabled));
        }
        hash
    }

    pub fn trace(&self) -> &[TraceSample] {
        &self.trace
    }

    fn apply_commands(&mut self) {
        while self
            .commands
            .front()
            .is_some_and(|command| command.game_loop <= self.game_loop)
        {
            let command = self.commands.pop_front().expect("front existed");
            if !self.units.contains_key(&command.unit_id) {
                continue;
            }
            match command.kind {
                CommandKind::Move { target } => {
                    self.turning_abilities.remove(&command.unit_id);
                    if let Some(unit) = self
                        .units
                        .get_mut(&command.unit_id)
                        .filter(|unit| unit.move_ability_enabled)
                    {
                        unit.queued_orders.clear();
                        self.start_move_order(command.unit_id, command.sequence, target);
                    }
                }
                CommandKind::QueueMove { target } => {
                    self.enqueue_or_start(
                        command.unit_id,
                        QueuedOrder {
                            sequence: command.sequence,
                            approach: None,
                            kind: QueuedOrderKind::Move { target },
                        },
                    );
                }
                CommandKind::Stop => {
                    if self.active_abilities.contains_key(&command.unit_id)
                        && !self.end_active_ability(
                            command.unit_id,
                            command.sequence,
                            AbilityEndReason::Cancelled,
                            false,
                        )
                    {
                        continue;
                    }
                    if let Some(unit) = self.units.get_mut(&command.unit_id) {
                        unit.order = Some(CommandKind::Stop);
                        unit.path.clear();
                        unit.queued_orders.clear();
                        unit.velocity = Vec2Fixed::ZERO;
                    }
                    self.turning_abilities.remove(&command.unit_id);
                }
                CommandKind::BeginAbilityTargeting { link } => {
                    if self
                        .unit_abilities
                        .get(&command.unit_id)
                        .and_then(|abilities| abilities.get(&link))
                        .is_none_or(|ability| !ability.enabled)
                    {
                        continue;
                    }
                    if let Some(previous) = self.targeting_abilities.insert(command.unit_id, link) {
                        if previous == link {
                            continue;
                        }
                        let target = self
                            .units
                            .get(&command.unit_id)
                            .map(|unit| unit.position)
                            .unwrap_or(Vec2Fixed::ZERO);
                        self.events.push_back(WorldEvent::AbilityTargetingExited {
                            game_loop: self.game_loop,
                            sequence: command.sequence,
                            unit_id: command.unit_id,
                            ability_link: previous,
                            target,
                            target_unit: None,
                            cancelled: true,
                        });
                    }
                    self.events.push_back(WorldEvent::AbilityTargetingEntered {
                        game_loop: self.game_loop,
                        sequence: command.sequence,
                        unit_id: command.unit_id,
                        ability_link: link,
                    });
                }
                CommandKind::CancelAbilityTargeting { link } => {
                    if self.targeting_abilities.get(&command.unit_id).copied() != Some(link) {
                        continue;
                    }
                    self.targeting_abilities.remove(&command.unit_id);
                    let target = self
                        .units
                        .get(&command.unit_id)
                        .map(|unit| unit.position)
                        .unwrap_or(Vec2Fixed::ZERO);
                    self.events.push_back(WorldEvent::AbilityTargetingExited {
                        game_loop: self.game_loop,
                        sequence: command.sequence,
                        unit_id: command.unit_id,
                        ability_link: link,
                        target,
                        target_unit: None,
                        cancelled: true,
                    });
                }
                CommandKind::CancelActiveAbility { link } => {
                    if let Some(unit) = self.units.get_mut(&command.unit_id) {
                        if unit.active_approach().is_some_and(|order| {
                            matches!(order.kind, QueuedOrderKind::Ability { link: pending, .. } if pending == link)
                        }) {
                            unit.cancel_approach();
                        }
                    }
                    let cancels_turn = self.turning_abilities.get(&command.unit_id).is_some_and(
                        |order| {
                            matches!(&order.kind, QueuedOrderKind::Ability { link: turning_link, .. } if *turning_link == link)
                        },
                    );
                    if cancels_turn {
                        self.turning_abilities.remove(&command.unit_id);
                        if let Some(unit) = self.units.get_mut(&command.unit_id) {
                            unit.order = None;
                            unit.velocity = Vec2Fixed::ZERO;
                        }
                    }
                    if self
                        .active_abilities
                        .get(&command.unit_id)
                        .is_some_and(|active| active.link == link)
                    {
                        self.end_active_ability(
                            command.unit_id,
                            command.sequence,
                            AbilityEndReason::Cancelled,
                            false,
                        );
                    }
                }
                CommandKind::Ability {
                    link,
                    target,
                    target_unit,
                    turn_to_target,
                } => {
                    if let Some(active) = self.active_abilities.get(&command.unit_id) {
                        let auto_queue = self
                            .unit_abilities
                            .get(&command.unit_id)
                            .and_then(|abilities| abilities.get(&active.link))
                            .is_some_and(|state| {
                                state
                                    .config
                                    .lifecycle
                                    .auto_queue_stages
                                    .contains(active_stage_at_loop(active, self.game_loop))
                            });
                        if !self.end_active_ability(
                            command.unit_id,
                            command.sequence,
                            AbilityEndReason::Cancelled,
                            true,
                        ) {
                            if auto_queue {
                                self.enqueue_or_start(
                                    command.unit_id,
                                    QueuedOrder {
                                        sequence: command.sequence,
                                        approach: None,
                                        kind: QueuedOrderKind::Ability {
                                            link,
                                            target,
                                            target_unit,
                                            turn_to_target,
                                        },
                                    },
                                );
                            }
                            continue;
                        }
                    }
                    if let Some(unit) = self.units.get_mut(&command.unit_id) {
                        unit.cancel_approach();
                        unit.queued_orders.clear();
                    }
                    self.turning_abilities.remove(&command.unit_id);
                    self.exit_targeting_after_cast(
                        command.unit_id,
                        command.sequence,
                        link,
                        target,
                        target_unit,
                    );
                    self.start_queued_order(
                        command.unit_id,
                        QueuedOrder {
                            sequence: command.sequence,
                            approach: None,
                            kind: QueuedOrderKind::Ability {
                                link,
                                target,
                                target_unit,
                                turn_to_target,
                            },
                        },
                    );
                }
                CommandKind::QueueAbility {
                    link,
                    target,
                    target_unit,
                    turn_to_target,
                } => {
                    self.exit_targeting_after_cast(
                        command.unit_id,
                        command.sequence,
                        link,
                        target,
                        target_unit,
                    );
                    self.enqueue_or_start(
                        command.unit_id,
                        QueuedOrder {
                            sequence: command.sequence,
                            approach: None,
                            kind: QueuedOrderKind::Ability {
                                link,
                                target,
                                target_unit,
                                turn_to_target,
                            },
                        },
                    );
                }
            }
        }
    }

    fn exit_targeting_after_cast(
        &mut self,
        unit_id: u32,
        sequence: u32,
        link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
    ) {
        if self.targeting_abilities.get(&unit_id).copied() != Some(link) {
            return;
        }
        self.targeting_abilities.remove(&unit_id);
        self.events.push_back(WorldEvent::AbilityTargetingExited {
            game_loop: self.game_loop,
            sequence,
            unit_id,
            ability_link: link,
            target,
            target_unit,
            cancelled: false,
        });
    }

    fn start_move_order(&mut self, unit_id: u32, sequence: u32, target: Vec2Fixed) {
        let blocks_movement = self
            .active_abilities
            .get(&unit_id)
            .is_some_and(|ability| !ability.allow_movement);
        if blocks_movement
            && !self.end_active_ability(unit_id, sequence, AbilityEndReason::Cancelled, false)
        {
            return;
        }
        let Some(unit) = self.units.get_mut(&unit_id) else {
            return;
        };
        if !unit.move_ability_enabled {
            return;
        }
        if let Some(motion) = &mut unit.ground_motion { motion.state = 9; }
        unit.order = Some(CommandKind::Move { target });
        unit.path = self
            .pathing
            .find_path_at(
                unit.position,
                target,
                unit.config.radius,
                unit.config.collision_plane,
                self.game_loop,
            )
            .into();
    }

    fn enqueue_or_start(&mut self, unit_id: u32, order: QueuedOrder) {
        let busy = self
            .units
            .get(&unit_id)
            .is_some_and(|unit| !unit.path.is_empty() || !unit.queued_orders.is_empty())
            || self.active_abilities.contains_key(&unit_id)
            || self.turning_abilities.contains_key(&unit_id);
        if busy {
            if let Some(unit) = self.units.get_mut(&unit_id) {
                unit.queued_orders.push_back(order);
            }
        } else {
            self.start_queued_order(unit_id, order);
        }
    }

    fn start_queued_order(&mut self, unit_id: u32, order: QueuedOrder) {
        if order.approach.is_some_and(|(handle, _)| self.resolve_unit_handle(handle).is_none()) {
            return;
        }
        if self
            .begin_unit_target_ability_approach(unit_id, &order)
            .is_some()
        {
            return;
        }
        if self.begin_ability_turn(unit_id, &order) {
            return;
        }
        match order.kind {
            QueuedOrderKind::Move { target } => {
                self.start_move_order(unit_id, order.sequence, target)
            }
            QueuedOrderKind::Ability {
                link,
                target,
                target_unit,
                turn_to_target,
            } => {
                self.execute_ability_order(
                    unit_id,
                    order.sequence,
                    link,
                    target,
                    target_unit,
                    turn_to_target,
                );
            }
        }
    }

    fn begin_unit_target_ability_approach(
        &mut self,
        unit_id: u32,
        order: &QueuedOrder,
    ) -> Option<bool> {
        let QueuedOrderKind::Ability {
            link,
            target_unit: Some(target_unit),
            ..
        } = &order.kind
        else {
            return None;
        };
        let Some(maximum_range) = self.ability_approach_ranges.get(&(unit_id, *link)).copied()
        else {
            return None;
        };
        let Some(handle) = self.unit_handle(*target_unit) else { return Some(false) };
        let Some((source, target)) = self
            .units
            .get(&unit_id)
            .zip(self.units.get(target_unit))
            .map(|(source, target)| (source.position, target.position))
        else {
            return Some(false);
        };
        let displacement = target - source;
        let distance = displacement.length();
        if distance <= maximum_range || displacement == Vec2Fixed::ZERO {
            return None;
        }
        let approach_target = target - displacement.with_length(maximum_range);
        let Some(unit) = self
            .units
            .get(&unit_id)
            .filter(|unit| unit.move_ability_enabled)
        else {
            return Some(false);
        };
        let path = self.pathing.find_path_at(
            unit.position,
            approach_target,
            unit.config.radius,
            unit.config.collision_plane,
            self.game_loop,
        );
        if path.is_empty() {
            return Some(false);
        }
        let unit = self.units.get_mut(&unit_id).expect("ability owner exists");
        if let Some(motion) = &mut unit.ground_motion { motion.state = 9; }
        unit.order = Some(CommandKind::Move {
            target: approach_target,
        });
        unit.path = path.into();
        let mut pending = order.clone();
        pending.approach = Some((handle, target));
        unit.queued_orders.push_front(pending);
        Some(true)
    }

    fn begin_ability_turn(&mut self, unit_id: u32, order: &QueuedOrder) -> bool {
        let QueuedOrderKind::Ability {
            link,
            target,
            target_unit,
            turn_to_target: true,
        } = &order.kind
        else {
            return false;
        };
        let Some(maximum_deviation) = self.ability_turn_deviations.get(&(unit_id, *link)).copied()
        else {
            return false;
        };
        let Some(unit) = self.units.get(&unit_id) else {
            return true;
        };
        let target = target_unit
            .and_then(|target_id| self.units.get(&target_id).map(|target| target.position))
            .unwrap_or(*target);
        let direction = target - unit.position;
        if direction == Vec2Fixed::ZERO
            || unit.facing.is_within_degrees(direction, maximum_deviation)
        {
            return false;
        }
        if unit.config.stationary_turning_rate <= Fixed::ZERO {
            return true;
        }
        self.turning_abilities.insert(unit_id, order.clone());
        if let Some(unit) = self.units.get_mut(&unit_id) {
            unit.order = Some(CommandKind::Ability {
                link: *link,
                target,
                target_unit: *target_unit,
                turn_to_target: true,
            });
            unit.velocity = Vec2Fixed::ZERO;
        }
        true
    }

    fn execute_ability_order(
        &mut self,
        unit_id: u32,
        sequence: u32,
        link: u32,
        target: Vec2Fixed,
        target_unit: Option<u32>,
        turn_to_target: bool,
    ) -> bool {
        if self.active_abilities.contains_key(&unit_id) {
            return false;
        }
        let target = target_unit
            .and_then(|target_id| self.units.get(&target_id).map(|unit| unit.position))
            .unwrap_or(target);
        let facing_target = target;
        let Some(ability) = self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&link))
            .cloned()
        else {
            return false;
        };
        if !ability.enabled {
            return false;
        }
        let has_required_charge = ability
            .config
            .charge
            .is_some_and(|charge| ability.charge_count.unwrap_or(0) >= charge.use_count);
        if ability.config.charge.is_some() && !has_required_charge {
            return false;
        }
        if ability.config.charge.is_none() && ability.cooldown_until > self.game_loop {
            return false;
        }
        let can_pay = ability.config.costs.iter().all(|cost| {
            self.unit_vitals
                .get(&unit_id)
                .and_then(|vitals| vitals.get(&cost.vital_link))
                .is_some_and(|vital| vital.current >= cost.amount)
        });
        if !ability.config.costs.is_empty() && !can_pay {
            return false;
        }
        if let Some(vitals) = self.unit_vitals.get_mut(&unit_id) {
            for cost in &ability.config.costs {
                if let Some(vital) = vitals.get_mut(&cost.vital_link) {
                    vital.current = (vital.current - cost.amount).max(Fixed::ZERO);
                }
            }
        }
        let config = ability.config.clone();
        self.commit_ability_resource_use(unit_id, &config);
        self.exit_targeting_after_cast(unit_id, sequence, link, target, target_unit);
        let authored_turn = self.ability_turn_deviations.contains_key(&(unit_id, link));
        if let Some(unit) = self.units.get_mut(&unit_id) {
            let direction = facing_target - unit.position;
            if turn_to_target && !authored_turn && direction != Vec2Fixed::ZERO {
                unit.facing = direction.with_length(Fixed::from_int(1));
            }
            if !config.allow_movement {
                unit.path.clear();
                unit.velocity = Vec2Fixed::ZERO;
            }
            unit.order = Some(CommandKind::Ability {
                link,
                target,
                target_unit,
                turn_to_target,
            });
        }
        if config.has_prep_effect || config.prep_loops != 0 {
            self.events.push_back(WorldEvent::AbilityPrepStarted {
                game_loop: self.game_loop,
                sequence,
                unit_id,
                ability_link: link,
                target,
                target_unit,
            });
        }
        let begin_loop = self.game_loop;
        let prep_end_loop = begin_loop.saturating_add(config.prep_loops);
        let execute_loop = prep_end_loop.saturating_add(config.cast_intro_loops);
        let outro_end_loop = execute_loop.saturating_add(config.cast_outro_loops);
        let finish_loop = outro_end_loop.saturating_add(config.finish_loops);
        let executed = execute_loop == self.game_loop;
        if executed {
            self.events.push_back(WorldEvent::AbilityStarted {
                game_loop: self.game_loop,
                sequence,
                unit_id,
                ability_link: link,
                target,
                target_unit,
            });
        }
        if finish_loop > self.game_loop {
            let target_handle = target_unit.and_then(|id| self.unit_handle(id));
            self.active_abilities.insert(
                unit_id,
                ActiveAbilityOrder {
                    sequence,
                    link,
                    target,
                    target_unit,
                    target_handle,
                    begin_loop,
                    prep_end_loop,
                    execute_loop,
                    channel_start_loop: None,
                    channel_end_loop: None,
                    outro_end_loop,
                    finish_loop,
                    executed,
                    allow_movement: config.allow_movement,
                },
            );
        } else if let Some(unit) = self.units.get_mut(&unit_id) {
            unit.order = None;
        }
        true
    }

    fn commit_ability_resource_use(&mut self, unit_id: u32, config: &AbilityConfig) {
        if let Some(charge) = config.charge {
            let resource_unit_ids = self.resource_unit_ids(unit_id, charge.scope);
            let current = resource_unit_ids
                .iter()
                .find_map(|resource_unit_id| {
                    self.unit_abilities
                        .get(resource_unit_id)
                        .and_then(|abilities| {
                            abilities.values().find_map(|ability| {
                                ability
                                    .config
                                    .charge
                                    .is_some_and(|value| {
                                        value.pool_link == charge.pool_link
                                            && value.scope == charge.scope
                                    })
                                    .then_some(ability.charge_count)
                                    .flatten()
                            })
                        })
                })
                .unwrap_or(charge.starting.min(charge.maximum));
            let remaining = current.saturating_sub(charge.use_count);
            let recharge_until = if remaining < charge.maximum {
                self.game_loop.saturating_add(charge.recharge_loops.max(1))
            } else {
                0
            };
            for resource_unit_id in resource_unit_ids {
                let Some(abilities) = self.unit_abilities.get_mut(&resource_unit_id) else {
                    continue;
                };
                for ability in abilities.values_mut().filter(|ability| {
                    ability.config.charge.is_some_and(|value| {
                        value.pool_link == charge.pool_link && value.scope == charge.scope
                    })
                }) {
                    let maximum = ability
                        .config
                        .charge
                        .map_or(charge.maximum, |value| value.maximum);
                    ability.charge_count = Some(remaining.min(maximum));
                    if ability.charge_recharge_until <= self.game_loop {
                        ability.charge_recharge_until = recharge_until;
                        ability.charge_recharge_loops = charge.recharge_loops.max(1);
                        ability.charge_restore_all_on_cooldown = charge.restore_all_on_cooldown;
                    }
                    ability.cooldown_until = ability.charge_recharge_until;
                }
            }
        } else {
            let until = self.game_loop.saturating_add(config.cooldown_loops);
            for resource_unit_id in self.resource_unit_ids(unit_id, config.cooldown_scope) {
                let Some(abilities) = self.unit_abilities.get_mut(&resource_unit_id) else {
                    continue;
                };
                for ability in abilities.values_mut().filter(|ability| {
                    ability.config.charge.is_none()
                        && ability.config.cooldown_pool_link == config.cooldown_pool_link
                        && ability.config.cooldown_scope == config.cooldown_scope
                }) {
                    ability.cooldown_until = until;
                }
            }
        }
    }

    fn end_active_ability(
        &mut self,
        unit_id: u32,
        sequence: u32,
        reason: AbilityEndReason,
        preempting: bool,
    ) -> bool {
        self.end_active_ability_checked(unit_id, sequence, reason, preempting, false)
    }

    fn end_active_ability_checked(
        &mut self,
        unit_id: u32,
        sequence: u32,
        reason: AbilityEndReason,
        preempting: bool,
        validation_failure: bool,
    ) -> bool {
        let Some(active) = self.active_abilities.get(&unit_id).cloned() else {
            return false;
        };
        let Some(config) = self
            .unit_abilities
            .get(&unit_id)
            .and_then(|abilities| abilities.get(&active.link))
            .map(|ability| ability.config.clone())
        else {
            return false;
        };
        let stage = if validation_failure {
            validation_stage_at_loop(&active, self.game_loop)
        } else {
            active_stage_at_loop(&active, self.game_loop)
        };
        let allowed = validation_failure
            || match reason {
                AbilityEndReason::Cancelled if preempting => {
                    config.lifecycle.preemptable_stages.contains(stage)
                }
                AbilityEndReason::Cancelled => config.lifecycle.cancelable_stages.contains(stage),
                AbilityEndReason::Interrupted => {
                    config.lifecycle.interrupt_stages.contains(stage)
                        && !config.lifecycle.uninterruptible_stages.contains(stage)
                }
                AbilityEndReason::Finished => true,
            };
        if !allowed {
            return false;
        }

        self.active_abilities.remove(&unit_id);
        if config.lifecycle.refund_stages.contains(stage) {
            if let Some(vitals) = self.unit_vitals.get_mut(&unit_id) {
                for cost in &config.costs {
                    if let Some(vital) = vitals.get_mut(&cost.vital_link) {
                        vital.current = (vital.current + cost.amount).min(vital.maximum);
                    }
                }
            }
            if let Some(charge) = config.charge {
                let fraction = config
                    .lifecycle
                    .refund_charge_fraction
                    .unwrap_or(Fixed::from_int(1))
                    .clamp(Fixed::ZERO, Fixed::from_int(1));
                let refunded = ((charge.use_count as i64 * fraction.raw() as i64)
                    / Fixed::SCALE as i64) as u32;
                self.refund_ability_charges(unit_id, charge, refunded);
            } else if let Some(remaining) = self
                .unit_abilities
                .get(&unit_id)
                .and_then(|abilities| abilities.get(&active.link))
                .map(|ability| ability.cooldown_until.saturating_sub(self.game_loop))
            {
                let fraction = config
                    .lifecycle
                    .refund_cooldown_fraction
                    .unwrap_or(Fixed::from_int(1))
                    .clamp(Fixed::ZERO, Fixed::from_int(1));
                let refunded =
                    ((remaining as i64 * fraction.raw() as i64) / Fixed::SCALE as i64) as u32;
                let _ = self.set_unit_ability_cooldown_remaining(
                    unit_id,
                    active.link,
                    remaining.saturating_sub(refunded),
                );
            }
        }

        let end_costs: &[VitalCostConfig] = match reason {
            AbilityEndReason::Interrupted => &config.lifecycle.interrupt_costs,
            AbilityEndReason::Cancelled => &config.lifecycle.cancel_costs,
            AbilityEndReason::Finished => &[],
        };
        if let Some(vitals) = self.unit_vitals.get_mut(&unit_id) {
            for cost in end_costs {
                if let Some(vital) = vitals.get_mut(&cost.vital_link) {
                    vital.current = (vital.current - cost.amount).max(Fixed::ZERO);
                }
            }
        }
        if let Some(unit) = self.units.get_mut(&unit_id) {
            if matches!(unit.order, Some(CommandKind::Ability { link, .. }) if link == active.link)
            {
                unit.order = None;
            }
        }
        self.events.push_back(WorldEvent::AbilityEnded {
            game_loop: self.game_loop,
            sequence,
            unit_id,
            ability_link: active.link,
            reason,
        });
        true
    }

    fn advance_active_abilities(&mut self) {
        let unit_ids = self.active_abilities.keys().copied().collect::<Vec<_>>();
        for unit_id in unit_ids {
            let execute = self
                .active_abilities
                .get(&unit_id)
                .is_some_and(|ability| !ability.executed && self.game_loop >= ability.execute_loop);
            if execute {
                let live_target = self.active_ability_target_unit(unit_id)
                    .map(|unit| (unit.id, unit.position));
                let ability = self
                    .active_abilities
                    .get_mut(&unit_id)
                    .expect("active ability existed");
                ability.executed = true;
                self.events.push_back(WorldEvent::AbilityStarted {
                    game_loop: self.game_loop,
                    sequence: ability.sequence,
                    unit_id,
                    ability_link: ability.link,
                    target: live_target.map_or(ability.target, |(_, position)| position),
                    target_unit: live_target.map(|(id, _)| id),
                });
            }
            let finished = self
                .active_abilities
                .get(&unit_id)
                .is_some_and(|ability| self.game_loop >= ability.finish_loop);
            if finished {
                let finished = self
                    .active_abilities
                    .remove(&unit_id)
                    .expect("active ability existed");
                if let Some(unit) = self.units.get_mut(&unit_id) {
                    if matches!(
                        unit.order,
                        Some(CommandKind::Ability { link, .. }) if link == finished.link
                    ) {
                        unit.order = None;
                    }
                }
                self.events.push_back(WorldEvent::AbilityEnded {
                    game_loop: self.game_loop,
                    sequence: finished.sequence,
                    unit_id,
                    ability_link: finished.link,
                    reason: AbilityEndReason::Finished,
                });
            }
        }
    }

    fn advance_ability_charges(&mut self) {
        let mut pools = BTreeSet::new();
        for (unit_id, abilities) in &self.unit_abilities {
            for ability in abilities.values() {
                if let Some(charge) = ability.config.charge {
                    pools.insert((
                        charge.scope,
                        self.resource_owner_key(*unit_id, charge.scope),
                        charge.pool_link,
                    ));
                }
            }
        }
        for (scope, owner_key, pool_link) in pools {
            let resource_unit_ids = match scope {
                AbilityResourceScope::Unit => vec![owner_key],
                AbilityResourceScope::Player => self
                    .unit_players
                    .iter()
                    .filter_map(|(unit_id, player_id)| {
                        (*player_id == owner_key && self.units.contains_key(unit_id))
                            .then_some(*unit_id)
                    })
                    .collect(),
            };
            let Some((mut count, maximum, recharge_loops, restore_all, mut recharge_until)) =
                resource_unit_ids.iter().find_map(|resource_unit_id| {
                    self.unit_abilities
                        .get(resource_unit_id)
                        .and_then(|abilities| {
                            abilities.values().find_map(|ability| {
                                let charge = ability.config.charge?;
                                (charge.pool_link == pool_link && charge.scope == scope).then_some(
                                    (
                                        ability.charge_count.unwrap_or(0),
                                        charge.maximum,
                                        ability.charge_recharge_loops.max(1),
                                        ability.charge_restore_all_on_cooldown,
                                        ability.charge_recharge_until,
                                    ),
                                )
                            })
                        })
                })
            else {
                continue;
            };
            if count >= maximum || recharge_until == 0 || self.game_loop < recharge_until {
                continue;
            }
            while count < maximum && self.game_loop >= recharge_until {
                count = if restore_all {
                    maximum
                } else {
                    count.saturating_add(1).min(maximum)
                };
                recharge_until = if count < maximum {
                    recharge_until.saturating_add(recharge_loops)
                } else {
                    0
                };
            }
            for resource_unit_id in resource_unit_ids {
                let Some(abilities) = self.unit_abilities.get_mut(&resource_unit_id) else {
                    continue;
                };
                for ability in abilities.values_mut().filter(|ability| {
                    ability.config.charge.is_some_and(|charge| {
                        charge.pool_link == pool_link && charge.scope == scope
                    })
                }) {
                    let local_maximum = ability
                        .config
                        .charge
                        .map_or(maximum, |charge| charge.maximum);
                    ability.charge_count = Some(count.min(local_maximum));
                    ability.charge_recharge_until = recharge_until;
                    ability.charge_recharge_loops = if recharge_until == 0 {
                        0
                    } else {
                        recharge_loops
                    };
                    ability.charge_restore_all_on_cooldown = recharge_until != 0 && restore_all;
                    ability.cooldown_until = recharge_until;
                }
            }
        }
    }

    fn refund_ability_charges(&mut self, unit_id: u32, charge: AbilityChargeConfig, refunded: u32) {
        if refunded == 0 {
            return;
        }
        let resource_unit_ids = self.resource_unit_ids(unit_id, charge.scope);
        let Some((count, maximum)) = resource_unit_ids.iter().find_map(|resource_unit_id| {
            self.unit_abilities
                .get(resource_unit_id)
                .and_then(|abilities| {
                    abilities.values().find_map(|ability| {
                        let ability_charge = ability.config.charge?;
                        (ability_charge.pool_link == charge.pool_link
                            && ability_charge.scope == charge.scope)
                            .then_some((ability.charge_count.unwrap_or(0), ability_charge.maximum))
                    })
                })
        }) else {
            return;
        };
        let count = count.saturating_add(refunded).min(maximum);
        for resource_unit_id in resource_unit_ids {
            let Some(abilities) = self.unit_abilities.get_mut(&resource_unit_id) else {
                continue;
            };
            for ability in abilities.values_mut().filter(|ability| {
                ability.config.charge.is_some_and(|ability_charge| {
                    ability_charge.pool_link == charge.pool_link
                        && ability_charge.scope == charge.scope
                })
            }) {
                let local_maximum = ability
                    .config
                    .charge
                    .map_or(maximum, |ability_charge| ability_charge.maximum);
                ability.charge_count = Some(count.min(local_maximum));
                if count >= maximum {
                    ability.charge_recharge_until = 0;
                    ability.charge_recharge_loops = 0;
                    ability.charge_restore_all_on_cooldown = false;
                }
                ability.cooldown_until = ability.charge_recharge_until;
            }
        }
    }

    fn regenerate_vitals(&mut self) {
        let loops = Fixed::from_int(LOOPS_PER_SECOND);
        for vitals in self.unit_vitals.values_mut() {
            for vital in vitals.values_mut() {
                if vital.regeneration_per_second != Fixed::ZERO && vital.current < vital.maximum {
                    vital.current = (vital.current + vital.regeneration_per_second / loops)
                        .clamp(Fixed::ZERO, vital.maximum);
                }
            }
        }
    }

    fn advance_ability_turns(&mut self) {
        let unit_ids = self.turning_abilities.keys().copied().collect::<Vec<_>>();
        for unit_id in unit_ids {
            let Some(order) = self.turning_abilities.get(&unit_id).cloned() else {
                continue;
            };
            let QueuedOrderKind::Ability {
                link,
                target,
                target_unit,
                turn_to_target: true,
            } = order.kind
            else {
                self.turning_abilities.remove(&unit_id);
                continue;
            };
            let target = if let Some(target_id) = target_unit {
                let Some(target_unit_state) = self.units.get(&target_id) else {
                    self.turning_abilities.remove(&unit_id);
                    if let Some(unit) = self.units.get_mut(&unit_id) {
                        unit.order = None;
                    }
                    continue;
                };
                target_unit_state.position
            } else {
                target
            };
            let maximum_deviation = self
                .ability_turn_deviations
                .get(&(unit_id, link))
                .copied()
                .unwrap_or(Fixed::ZERO);
            let completed = {
                let Some(unit) = self.units.get_mut(&unit_id) else {
                    self.turning_abilities.remove(&unit_id);
                    continue;
                };
                let direction = target - unit.position;
                if direction == Vec2Fixed::ZERO {
                    true
                } else {
                    let maximum_step =
                        unit.config.stationary_turning_rate / Fixed::from_int(LOOPS_PER_SECOND);
                    unit.facing = unit.facing.rotate_towards_degrees(direction, maximum_step);
                    unit.facing.is_within_degrees(direction, maximum_deviation)
                }
            };
            if completed {
                self.turning_abilities.remove(&unit_id);
                self.start_queued_order(
                    unit_id,
                    QueuedOrder {
                        sequence: order.sequence,
                        approach: order.approach,
                        kind: QueuedOrderKind::Ability {
                            link,
                            target,
                            target_unit,
                            turn_to_target: true,
                        },
                    },
                );
            }
        }
    }

    fn refresh_ability_approaches(&mut self) {
        // Decide from the same pre-movement world for both player orders.
        let retries: Vec<_> = self.units.values().filter_map(|unit| {
            let pending = unit.queued_orders.front()?;
            let (handle, last_position) = pending.approach?;
            let QueuedOrderKind::Ability { link, .. } = pending.kind else { return None };
            let target = self.resolve_unit_handle(handle);
            let range = self.ability_approach_ranges.get(&(unit.id, link));
            let changed = target.zip(range).is_none_or(|(target, range)| {
                target.position != last_position || unit.position.distance(target.position) <= *range
            });
            changed.then_some(unit.id)
        }).collect();
        for id in retries {
            let unit = self.units.get_mut(&id).expect("approaching unit exists");
            unit.path.clear();
            unit.order = None;
            unit.velocity = Vec2Fixed::ZERO;
            let order = unit.queued_orders.pop_front().expect("approach order exists");
            self.start_queued_order(id, order);
        }
    }

    fn advance_orders(&mut self) {
        for unit in self.units.values_mut() {
            if !unit.move_ability_enabled
                || self.turning_abilities.contains_key(&unit.id)
                || matches!(unit.order, Some(CommandKind::Stop) | None)
            {
                unit.velocity = Vec2Fixed::ZERO;
                continue;
            }
            let Some(waypoint) = unit.path.front().copied() else {
                unit.velocity = Vec2Fixed::ZERO;
                continue;
            };
            let remaining = waypoint - unit.position;
            let max_step = unit.config.speed / Fixed::from_int(LOOPS_PER_SECOND);
            let mut crossed_waypoint = false;
            let step = match &mut unit.ground_motion {
                Some(motion) => {
                    let target = *unit.path.back().expect("route contains the current waypoint");
                    let raw = |v: Vec2Fixed| [v.x.raw(), v.y.raw()];
                    let input = crate::engine_mover::MoverInput {
                        position: raw(unit.position),
                        velocity: raw(unit.velocity),
                        waypoint: raw(waypoint),
                        target: raw(target),
                        state: motion.state,
                        arrival_radius: 0,
                        max_speed: max_step.raw(),
                        acceleration: unit.config.acceleration.raw() / 256,
                        deceleration: motion.deceleration,
                        lateral_limit: motion.lateral_limit,
                        stops_instantly: false,
                        normalize_avoidance: false,
                    };
                    let result = crate::engine_mover::ground_velocity_step(input, |_| 0);
                    motion.state = result.state;
                    let velocity = Vec2Fixed::from_raw(result.velocity[0], result.velocity[1]);
                    if !result.integrate {
                        Vec2Fixed::ZERO
                    } else if let Some(&next) = unit.path.get(1).filter(|_| result.clears_stops_instantly) {
                        // The recorded mover can overshoot an intermediate waypoint.
                        // Accept that endpoint only if it stays in the navigable corridor.
                        let endpoint = unit.position + velocity;
                        let clear = |a, b| self.pathing.segment_is_clear_at(
                            a, b, unit.config.radius, unit.config.collision_plane, self.game_loop,
                        );
                        if clear(unit.position, endpoint) && clear(endpoint, next) {
                            crossed_waypoint = true;
                            velocity
                        } else {
                            remaining
                        }
                    } else {
                        velocity
                    }
                }
                None => remaining.with_length(max_step.min(remaining.length())),
            };
            let candidate = unit.position + step;
            if self.pathing.segment_is_clear_at(
                unit.position,
                candidate,
                unit.config.radius,
                unit.config.collision_plane,
                self.game_loop,
            ) {
                unit.position = candidate;
                unit.velocity = step;
                if step != Vec2Fixed::ZERO {
                    unit.facing = step.with_length(Fixed::from_int(1));
                }
                if crossed_waypoint {
                    unit.path.pop_front();
                } else if unit.position.distance(waypoint).raw() <= 1 {
                    unit.position = waypoint;
                    unit.path.pop_front();
                }
            } else {
                unit.velocity = Vec2Fixed::ZERO;
                if let Some(CommandKind::Move { target }) = unit.order.clone() {
                    unit.path = self
                        .pathing
                        .find_path_at(
                            unit.position,
                            target,
                            unit.config.radius,
                            unit.config.collision_plane,
                            self.game_loop,
                        )
                        .into();
                } else {
                    unit.path.clear();
                }
            }

        }
    }

    fn advance_queued_orders(&mut self) {
        let unit_ids = self.units.keys().copied().collect::<Vec<_>>();
        for unit_id in unit_ids {
            loop {
                let next = {
                    let Some(unit) = self.units.get_mut(&unit_id) else {
                        break;
                    };
                    if !unit.path.is_empty() {
                        break;
                    }
                    if self.active_abilities.contains_key(&unit_id) {
                        break;
                    }
                    if self.turning_abilities.contains_key(&unit_id) {
                        break;
                    }
                    unit.velocity = Vec2Fixed::ZERO;
                    unit.queued_orders.pop_front()
                };
                let Some(next) = next else {
                    if let Some(unit) = self.units.get_mut(&unit_id) {
                        if matches!(unit.order, Some(CommandKind::Move { .. })) {
                            unit.order = None;
                        }
                    }
                    break;
                };
                self.start_queued_order(unit_id, next);
            }
        }
    }

    fn resolve_dynamic_collisions(&mut self) {
        let ids: Vec<u32> = self.units.keys().copied().collect();
        for left_index in 0..ids.len() {
            for right_index in (left_index + 1)..ids.len() {
                let left_id = ids[left_index];
                let right_id = ids[right_index];
                let (left, right) = {
                    let left = self.units.get(&left_id).expect("known unit");
                    let right = self.units.get(&right_id).expect("known unit");
                    (left.clone(), right.clone())
                };
                if left.config.collision_plane & right.config.collision_plane == 0
                    || left.config.collide_mask & right.config.collide_mask == 0
                {
                    continue;
                }
                let delta = right.position - left.position;
                let distance = delta.length();
                let minimum = left.config.separation_radius + right.config.separation_radius;
                if distance >= minimum || minimum == Fixed::ZERO {
                    continue;
                }
                let overlap = minimum - distance;
                let direction = if distance == Fixed::ZERO {
                    Vec2Fixed::from_raw(
                        if left_id < right_id {
                            Fixed::SCALE
                        } else {
                            -Fixed::SCALE
                        },
                        0,
                    )
                } else {
                    delta.with_length(Fixed::from_int(1))
                };
                let (left_share, right_share) =
                    if left.config.push_priority > right.config.push_priority {
                        (Fixed::ZERO, overlap)
                    } else if right.config.push_priority > left.config.push_priority {
                        (overlap, Fixed::ZERO)
                    } else {
                        (overlap / Fixed::from_int(2), overlap / Fixed::from_int(2))
                    };
                let left_candidate = left.position - direction.with_length(left_share);
                let right_candidate = right.position + direction.with_length(right_share);
                if left_share != Fixed::ZERO
                    && self.pathing.position_is_clear_at(
                        left_candidate,
                        left.config.radius,
                        left.config.collision_plane,
                        self.game_loop,
                    )
                {
                    self.units.get_mut(&left_id).expect("known unit").position = left_candidate;
                }
                if right_share != Fixed::ZERO
                    && self.pathing.position_is_clear_at(
                        right_candidate,
                        right.config.radius,
                        right.config.collision_plane,
                        self.game_loop,
                    )
                {
                    self.units.get_mut(&right_id).expect("known unit").position = right_candidate;
                }
            }
        }
    }

    fn refresh_fog(&mut self) {
        if self.static_sight_dirty {
            let static_sources = self
                .static_sight_sources
                .values()
                .copied()
                .collect::<Vec<_>>();
            self.fog
                .rebuild_static_visibility(&self.pathing, &static_sources, self.game_loop);
            self.static_sight_dirty = false;
        }
        let sources = self
            .units
            .values()
            .map(|unit| SightSource {
                team: unit.team,
                position: unit.position,
                radius: unit.sight,
                origin_clearance: Fixed::ZERO,
                enabled: unit.provides_vision,
            })
            .collect::<Vec<_>>();
        self.fog.update(&self.pathing, &sources, self.game_loop);
    }

    fn repath_all_moving_units(&mut self) {
        for unit in self.units.values_mut() {
            let Some(CommandKind::Move { target }) = unit.order.clone() else {
                continue;
            };
            unit.path = self
                .pathing
                .find_path_at(
                    unit.position,
                    target,
                    unit.config.radius,
                    unit.config.collision_plane,
                    self.game_loop,
                )
                .into();
        }
    }
}

fn command_key(command: &ReplayCommand) -> (u32, u8, u32) {
    (command.game_loop, command.user_id, command.sequence)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> UnitConfig {
        UnitConfig {
            radius: Fixed::from_ratio(1, 2),
            separation_radius: Fixed::from_ratio(1, 2),
            speed: Fixed::from_int(4),
            acceleration: Fixed::from_int(1000),
            turning_rate: Fixed::from_int(720),
            stationary_turning_rate: Fixed::from_int(720),
            collide_mask: 1,
            collision_plane: 1,
            push_priority: 400,
        }
    }

    #[test]
    fn move_order_matches_captured_isolated_ground_step() {
        // mover-steps-98785: isolated state-9 order with the final waypoint already known.
        let mut world = World::new(PathingGrid::new(192, 96, vec![0; 192 * 96]));
        let origin = Vec2Fixed::from_raw(645129, 318851);
        let target = Vec2Fixed::from_raw(595890, 305813);
        let config = UnitConfig { speed: Fixed::from_raw(1610 * 16), ..config() };
        assert!(world.spawn(1, origin, config));
        assert!(world.configure_ground_motion(1, 16000, 736));
        assert!(world.set_recorded_motion(1, origin, Vec2Fixed::from_raw(-1561, -391), Vec2Fixed::ZERO));
        world.queue_command(ReplayCommand {
            game_loop: 0, sequence: 1, user_id: 0, unit_id: 1, kind: CommandKind::Move { target },
        });
        world.step(1);
        let unit = world.unit(1).unwrap();
        let displacement = Vec2Fixed::from_raw(-1556, -411);
        assert_eq!(unit.velocity, displacement);
        assert_eq!(unit.position, origin + displacement);
    }

    #[test]
    fn identical_command_streams_produce_identical_hashes() {
        fn run() -> Vec<u64> {
            let grid = PathingGrid::new(16, 16, vec![0; 16 * 16]);
            let mut world = World::new(grid);
            assert!(world.spawn(7, Vec2Fixed::from_ints(2, 2), config()));
            world.queue_command(ReplayCommand {
                game_loop: 0,
                user_id: 3,
                sequence: 10,
                unit_id: 7,
                kind: CommandKind::Move {
                    target: Vec2Fixed::from_ints(12, 9),
                },
            });
            world.step(80);
            world
                .trace()
                .iter()
                .map(|sample| sample.state_hash)
                .collect()
        }
        assert_eq!(run(), run());
    }

    #[test]
    fn state_hash_distinguishes_units_with_different_movement_configurations() {
        let run = |speed| {
            let mut world = World::new(PathingGrid::new(8, 8, vec![0; 64]));
            assert!(world.spawn(
                1,
                Vec2Fixed::from_ints(2, 2),
                UnitConfig { speed, ..config() },
            ));
            world.state_hash()
        };
        assert_ne!(run(Fixed::from_int(8)), run(Fixed::from_int(16)));
    }

    #[test]
    fn command_order_is_loop_user_then_sequence() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        world.queue_command(ReplayCommand {
            game_loop: 3,
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::Stop,
        });
        world.queue_command(ReplayCommand {
            game_loop: 3,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Move {
                target: Vec2Fixed::from_ints(6, 6),
            },
        });
        world.step(4);
        assert_eq!(
            world.unit(1).and_then(|unit| unit.order.clone()),
            Some(CommandKind::Stop)
        );
    }

    #[test]
    fn ability_cost_and_cooldown_are_applied_deterministically() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_vital(
            1,
            10,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 32,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: true,
                costs: vec![VitalCostConfig {
                    vital_link: 10,
                    amount: Fixed::from_int(50),
                }],
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        for sequence in 1..=2 {
            world.queue_command(ReplayCommand {
                game_loop: 0,
                user_id: 1,
                sequence,
                unit_id: 1,
                kind: CommandKind::Ability {
                    link: 20,
                    target: Vec2Fixed::from_ints(4, 4),
                    target_unit: None,
                    turn_to_target: true,
                },
            });
        }
        world.step(1);
        assert_eq!(
            world.unit_vital(1, 10).unwrap().current,
            Fixed::from_int(50)
        );
        assert_eq!(world.unit_ability(1, 20).unwrap().cooldown_until, 32);

        world.step(31);
        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 3,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target: Vec2Fixed::from_ints(4, 4),
                target_unit: None,
                turn_to_target: true,
            },
        });
        world.step(1);
        assert_eq!(world.unit_vital(1, 10).unwrap().current, Fixed::ZERO);
        assert_eq!(
            world.drain_events().collect::<Vec<_>>(),
            vec![
                WorldEvent::AbilityStarted {
                    game_loop: 0,
                    sequence: 1,
                    unit_id: 1,
                    ability_link: 20,
                    target: Vec2Fixed::from_ints(4, 4),
                    target_unit: None,
                },
                WorldEvent::AbilityStarted {
                    game_loop: 32,
                    sequence: 3,
                    unit_id: 1,
                    ability_link: 20,
                    target: Vec2Fixed::from_ints(4, 4),
                    target_unit: None,
                },
            ]
        );
    }

    #[test]
    fn disabled_ability_rejects_targeting_and_execution_without_spending() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_vital(
            1,
            10,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 32,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: true,
                costs: vec![VitalCostConfig {
                    vital_link: 10,
                    amount: Fixed::from_int(50),
                }],
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        assert!(world.set_unit_ability_enabled(1, 20, false));
        assert!(world.set_unit_move_ability_enabled(1, false));
        for (sequence, kind) in [
            (1, CommandKind::BeginAbilityTargeting { link: 20 }),
            (
                2,
                CommandKind::Ability {
                    link: 20,
                    target: Vec2Fixed::from_ints(4, 4),
                    target_unit: None,
                    turn_to_target: true,
                },
            ),
            (
                3,
                CommandKind::Move {
                    target: Vec2Fixed::from_ints(6, 6),
                },
            ),
        ] {
            world.queue_command(ReplayCommand {
                game_loop: 0,
                user_id: 1,
                sequence,
                unit_id: 1,
                kind,
            });
        }
        world.step(1);
        assert_eq!(
            world.unit_vital(1, 10).unwrap().current,
            Fixed::from_int(100)
        );
        assert_eq!(world.unit_ability(1, 20).unwrap().cooldown_until, 0);
        assert_eq!(world.unit(1).unwrap().position, Vec2Fixed::from_ints(2, 2));
        assert!(world.drain_events().next().is_none());
    }

    #[test]
    fn targeting_enter_cancel_and_confirm_emit_ordered_retail_lifecycle_events() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 3), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 0,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: true,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));

        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::BeginAbilityTargeting { link: 20 },
        });
        world.queue_command(ReplayCommand {
            game_loop: 1,
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::CancelAbilityTargeting { link: 20 },
        });
        world.queue_command(ReplayCommand {
            game_loop: 2,
            user_id: 1,
            sequence: 3,
            unit_id: 1,
            kind: CommandKind::BeginAbilityTargeting { link: 20 },
        });
        world.queue_command(ReplayCommand {
            game_loop: 3,
            user_id: 1,
            sequence: 4,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target: Vec2Fixed::from_ints(6, 5),
                target_unit: None,
                turn_to_target: true,
            },
        });
        world.step(4);

        assert_eq!(
            world.drain_events().collect::<Vec<_>>(),
            vec![
                WorldEvent::AbilityTargetingEntered {
                    game_loop: 0,
                    sequence: 1,
                    unit_id: 1,
                    ability_link: 20,
                },
                WorldEvent::AbilityTargetingExited {
                    game_loop: 1,
                    sequence: 2,
                    unit_id: 1,
                    ability_link: 20,
                    target: Vec2Fixed::from_ints(2, 3),
                    target_unit: None,
                    cancelled: true,
                },
                WorldEvent::AbilityTargetingEntered {
                    game_loop: 2,
                    sequence: 3,
                    unit_id: 1,
                    ability_link: 20,
                },
                WorldEvent::AbilityTargetingExited {
                    game_loop: 3,
                    sequence: 4,
                    unit_id: 1,
                    ability_link: 20,
                    target: Vec2Fixed::from_ints(6, 5),
                    target_unit: None,
                    cancelled: false,
                },
                WorldEvent::AbilityStarted {
                    game_loop: 3,
                    sequence: 4,
                    unit_id: 1,
                    ability_link: 20,
                    target: Vec2Fixed::from_ints(6, 5),
                    target_unit: None,
                },
            ]
        );
    }

    #[test]
    fn targeted_ability_turns_to_current_target_unit_only_when_authored() {
        let grid = PathingGrid::new(12, 12, vec![0; 12 * 12]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.spawn(2, Vec2Fixed::from_ints(2, 8), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 0,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: true,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));

        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                // A unit target is resolved at execution time; this stale point
                // deliberately faces another direction.
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: Some(2),
                turn_to_target: true,
            },
        });
        world.step(1);
        let authored_facing = world.unit(1).unwrap().facing;
        assert_eq!(authored_facing.x, Fixed::ZERO);
        assert!(authored_facing.y > Fixed::ZERO);

        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        assert_eq!(world.unit(1).unwrap().facing, authored_facing);
    }

    #[test]
    fn authored_ability_timeline_delays_execution_and_blocks_shift_queue_until_finish() {
        let grid = PathingGrid::new(12, 12, vec![0; 12 * 12]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 32,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 2,
                cast_intro_loops: 3,
                cast_outro_loops: 4,
                finish_loops: 1,
                has_prep_effect: true,
                allow_movement: false,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::QueueAbility {
                link: 20,
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: None,
                turn_to_target: true,
            },
        });
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::QueueMove {
                target: Vec2Fixed::from_ints(2, 8),
            },
        });

        world.step(1);
        assert_eq!(
            world.drain_events().collect::<Vec<_>>(),
            vec![WorldEvent::AbilityPrepStarted {
                game_loop: 0,
                sequence: 1,
                unit_id: 1,
                ability_link: 20,
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: None,
            }]
        );
        assert_eq!(
            world.active_ability_timing(1),
            Some(ActiveAbilityTiming {
                sequence: 1,
                ability_link: 20,
                stage: AbilityTimingStage::Prep,
                stage_started_loop: 0,
                stage_ends_loop: 2,
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: None,
            })
        );
        world.step(4);
        assert!(world.drain_events().next().is_none());
        assert_eq!(world.unit(1).unwrap().position, Vec2Fixed::from_ints(2, 2));
        assert_eq!(
            world.active_ability_timing(1).map(|timing| timing.stage),
            Some(AbilityTimingStage::Cast)
        );

        world.step(1);
        assert_eq!(
            world.drain_events().collect::<Vec<_>>(),
            vec![WorldEvent::AbilityStarted {
                game_loop: 5,
                sequence: 1,
                unit_id: 1,
                ability_link: 20,
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: None,
            }]
        );
        assert_eq!(
            world.active_ability_timing(1).map(|timing| timing.stage),
            Some(AbilityTimingStage::Outro)
        );
        world.step(4);
        assert_eq!(
            world.active_ability_timing(1),
            Some(ActiveAbilityTiming {
                sequence: 1,
                ability_link: 20,
                stage: AbilityTimingStage::Finish,
                stage_started_loop: 9,
                stage_ends_loop: 10,
                target: Vec2Fixed::from_ints(8, 2),
                target_unit: None,
            })
        );
        world.step(1);
        assert_eq!(world.unit(1).unwrap().position, Vec2Fixed::from_ints(2, 2));
        assert!(world.active_ability_timing(1).is_none());
        world.step(1);
        assert!(world.unit(1).unwrap().position.y > Fixed::from_int(2));
    }

    #[test]
    fn authored_cancel_stage_refunds_cast_cost_and_applies_cancel_cost() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_vital(
            1,
            10,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 100,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 10,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: true,
                allow_movement: false,
                costs: vec![VitalCostConfig {
                    vital_link: 10,
                    amount: Fixed::from_int(30),
                }],
                lifecycle: AbilityLifecycleConfig {
                    cancelable_stages: AbilityStageMask::PREP,
                    refund_stages: AbilityStageMask::PREP,
                    cancel_costs: vec![VitalCostConfig {
                        vital_link: 10,
                        amount: Fixed::from_int(5),
                    }],
                    refund_cooldown_fraction: Some(Fixed::from_ratio(1, 2)),
                    ..AbilityLifecycleConfig::default()
                },
            },
        ));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target: Vec2Fixed::from_ints(5, 2),
                target_unit: None,
                turn_to_target: true,
            },
        });
        world.step(1);
        assert_eq!(
            world.unit_vital(1, 10).unwrap().current,
            Fixed::from_int(70)
        );
        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::CancelActiveAbility { link: 20 },
        });
        world.step(1);

        assert!(world.active_ability_timing(1).is_none());
        assert_eq!(
            world.unit_vital(1, 10).unwrap().current,
            Fixed::from_int(95)
        );
        assert_eq!(world.unit_ability(1, 20).unwrap().cooldown_until, 51);
        assert!(world.drain_events().any(|event| matches!(
            event,
            WorldEvent::AbilityEnded {
                ability_link: 20,
                reason: AbilityEndReason::Cancelled,
                ..
            }
        )));
    }

    #[test]
    fn uninterruptible_stage_rejects_external_interrupt() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 0,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 10,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: false,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig {
                    interrupt_stages: AbilityStageMask::CAST,
                    uninterruptible_stages: AbilityStageMask::CAST,
                    ..AbilityLifecycleConfig::default()
                },
            },
        ));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target: Vec2Fixed::from_ints(5, 2),
                target_unit: None,
                turn_to_target: true,
            },
        });
        world.step(1);
        assert!(!world.interrupt_active_ability(1, 2));
        assert_eq!(
            world.active_ability_timing(1).map(|timing| timing.stage),
            Some(AbilityTimingStage::Cast)
        );
    }

    #[test]
    fn effect_cooldown_modification_uses_remaining_game_loops() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 160,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: true,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        assert!(world.set_unit_ability_cooldown_remaining(1, 20, 80));
        assert_eq!(world.unit_ability(1, 20).unwrap().cooldown_until, 80);
        world.step(16);
        assert!(world.add_unit_ability_cooldown(1, 20, -32));
        assert_eq!(world.unit_ability(1, 20).unwrap().cooldown_until, 48);
        assert!(world.add_unit_ability_cooldown(1, 20, 16));
        assert_eq!(world.unit_ability(1, 20).unwrap().cooldown_until, 64);
        assert!(world.set_unit_ability_cooldown_duration(1, 20, 48));
        assert_eq!(world.unit_ability(1, 20).unwrap().config.cooldown_loops, 48);
        assert!(world.set_unit_ability_vital_cost(1, 20, 10, Fixed::from_int(25),));
        assert_eq!(
            world.unit_ability(1, 20).unwrap().config.costs[0].amount,
            Fixed::from_int(25),
        );
    }

    #[test]
    fn queued_move_keeps_the_existing_route() {
        let grid = PathingGrid::new(32, 32, vec![0; 32 * 32]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Move {
                target: Vec2Fixed::from_ints(10, 2),
            },
        });
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::QueueMove {
                target: Vec2Fixed::from_ints(10, 10),
            },
        });
        world.step(80);
        let unit = world.unit(1).expect("spawned unit");
        assert!(unit.position.y > Fixed::from_int(2));
    }

    #[test]
    fn queued_ability_executes_between_authored_shift_orders() {
        let grid = PathingGrid::new(32, 32, vec![0; 32 * 32]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_vital(
            1,
            10,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 32,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: true,
                costs: vec![VitalCostConfig {
                    vital_link: 10,
                    amount: Fixed::from_int(50),
                }],
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        for (sequence, kind) in [
            (
                1,
                CommandKind::Move {
                    target: Vec2Fixed::from_ints(10, 2),
                },
            ),
            (
                2,
                CommandKind::QueueAbility {
                    link: 20,
                    target: Vec2Fixed::from_ints(10, 2),
                    target_unit: None,
                    turn_to_target: true,
                },
            ),
            (
                3,
                CommandKind::QueueMove {
                    target: Vec2Fixed::from_ints(10, 10),
                },
            ),
        ] {
            world.queue_command(ReplayCommand {
                game_loop: 0,
                user_id: 1,
                sequence,
                unit_id: 1,
                kind,
            });
        }

        world.step(1);
        assert_eq!(
            world.unit_vital(1, 10).unwrap().current,
            Fixed::from_int(100)
        );
        assert!(world.drain_events().next().is_none());

        world.step(80);
        assert_eq!(
            world.unit_vital(1, 10).unwrap().current,
            Fixed::from_int(50)
        );
        assert!(matches!(
            world.drain_events().next(),
            Some(WorldEvent::AbilityStarted {
                sequence: 2,
                ability_link: 20,
                ..
            })
        ));
        let unit = world.unit(1).expect("spawned unit");
        assert!(unit.position.y > Fixed::from_int(2));
    }

    #[test]
    fn movement_updates_and_stop_preserves_facing() {
        let grid = PathingGrid::new(16, 16, vec![0; 16 * 16]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Move {
                target: Vec2Fixed::from_ints(2, 10),
            },
        });
        world.step(2);
        let moving_facing = world.unit(1).expect("spawned unit").facing;
        assert!(moving_facing.y > Fixed::ZERO);
        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::Stop,
        });
        world.step(1);
        let stopped = world.unit(1).expect("spawned unit");
        assert_eq!(stopped.velocity, Vec2Fixed::ZERO);
        assert_eq!(stopped.facing, moving_facing);
    }

    #[test]
    fn authored_force_displacement_preserves_facing_and_cancel_clears_order() {
        let grid = PathingGrid::new(16, 16, vec![0; 16 * 16]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        let facing = world.unit(1).unwrap().facing;
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Move {
                target: Vec2Fixed::from_ints(10, 2),
            },
        });
        world.step(1);
        assert!(world.displace_unit(1, Vec2Fixed::from_ints(0, 1), true));
        assert_eq!(world.unit(1).unwrap().facing, facing);
        assert!(world.cancel_unit_order(1));
        let unit = world.unit(1).unwrap();
        assert!(unit.order.is_none());
        assert!(unit.path.is_empty());
        assert_eq!(unit.velocity, Vec2Fixed::ZERO);
    }

    #[test]
    fn authored_behavior_channel_owns_progress_and_accepts_channel_cancel() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 0,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 2,
                finish_loops: 1,
                has_prep_effect: false,
                allow_movement: false,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig {
                    cancelable_stages: AbilityStageMask::CHANNEL,
                    show_progress_stages: AbilityStageMask::CHANNEL,
                    ..AbilityLifecycleConfig::default()
                },
            },
        ));
        let target = Vec2Fixed::from_ints(6, 2);
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 7,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target,
                target_unit: None,
                turn_to_target: true,
            },
        });
        world.step(1);
        assert!(matches!(
            world.drain_events().next(),
            Some(WorldEvent::AbilityStarted { sequence: 7, .. })
        ));
        assert!(world.begin_behavior_channel(1, 7, 20, target, None, world.game_loop() + 32));
        assert_eq!(
            world.active_ability_timing(1).map(|timing| timing.stage),
            Some(AbilityTimingStage::Channel)
        );

        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 8,
            unit_id: 1,
            kind: CommandKind::Stop,
        });
        world.step(1);
        assert!(world.active_ability_timing(1).is_none());
        assert!(matches!(
            world.drain_events().next(),
            Some(WorldEvent::AbilityEnded {
                reason: AbilityEndReason::Cancelled,
                ability_link: 20,
                ..
            })
        ));
    }

    #[test]
    fn charge_and_cooldown_pools_share_exact_runtime_state() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        let charged = |link, cooldown_loops, recharge_loops| AbilityConfig {
            link,
            cooldown_loops,
            cooldown_pool_link: link,
            cooldown_scope: AbilityResourceScope::Unit,
            charge: Some(AbilityChargeConfig {
                pool_link: 99,
                scope: AbilityResourceScope::Unit,
                maximum: 3,
                starting: 3,
                use_count: 1,
                hide_count: false,
                recharge_loops,
                restore_all_on_cooldown: false,
            }),
            prep_loops: 0,
            cast_intro_loops: 0,
            cast_outro_loops: 0,
            finish_loops: 0,
            has_prep_effect: false,
            allow_movement: true,
            costs: Vec::new(),
            lifecycle: AbilityLifecycleConfig::default(),
        };
        assert!(world.configure_unit_ability(1, charged(20, 1, 4)));
        assert!(world.configure_unit_ability(1, charged(21, 2, 9)));

        for (sequence, link) in [(1, 21), (2, 20), (3, 20)] {
            world.queue_command(ReplayCommand {
                game_loop: 0,
                user_id: 1,
                sequence,
                unit_id: 1,
                kind: CommandKind::Ability {
                    link,
                    target: Vec2Fixed::from_ints(4, 2),
                    target_unit: None,
                    turn_to_target: false,
                },
            });
        }
        world.step(1);
        assert_eq!(world.drain_events().count(), 3);
        for link in [20, 21] {
            let state = world.unit_ability(1, link).unwrap();
            assert_eq!(state.charge_count, Some(0));
            assert_eq!(state.charge_recharge_until, 9);
            assert_eq!(state.charge_recharge_loops, 9);
        }

        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 4,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 21,
                target: Vec2Fixed::from_ints(4, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        assert_eq!(world.drain_events().count(), 0);
        while world.game_loop() <= 9 {
            world.step(1);
        }
        for link in [20, 21] {
            let state = world.unit_ability(1, link).unwrap();
            assert_eq!(state.charge_count, Some(1));
            assert_eq!(state.charge_recharge_until, 18);
        }

        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                charge: Some(AbilityChargeConfig {
                    pool_link: 100,
                    scope: AbilityResourceScope::Unit,
                    maximum: 3,
                    starting: 3,
                    use_count: 1,
                    hide_count: false,
                    recharge_loops: 5,
                    restore_all_on_cooldown: true,
                }),
                ..charged(22, 1, 5)
            },
        ));
        for sequence in [40, 41] {
            world.queue_command(ReplayCommand {
                game_loop: world.game_loop(),
                user_id: 1,
                sequence,
                unit_id: 1,
                kind: CommandKind::Ability {
                    link: 22,
                    target: Vec2Fixed::from_ints(4, 2),
                    target_unit: None,
                    turn_to_target: false,
                },
            });
        }
        world.step(1);
        assert_eq!(world.unit_ability(1, 22).unwrap().charge_count, Some(1));
        let restore_loop = world.unit_ability(1, 22).unwrap().charge_recharge_until;
        while world.game_loop() <= restore_loop {
            world.step(1);
        }
        assert_eq!(world.unit_ability(1, 22).unwrap().charge_count, Some(3));

        let cooldown = |link| AbilityConfig {
            link,
            cooldown_loops: 12,
            cooldown_pool_link: 88,
            cooldown_scope: AbilityResourceScope::Unit,
            charge: None,
            prep_loops: 0,
            cast_intro_loops: 0,
            cast_outro_loops: 0,
            finish_loops: 0,
            has_prep_effect: false,
            allow_movement: true,
            costs: Vec::new(),
            lifecycle: AbilityLifecycleConfig::default(),
        };
        assert!(world.configure_unit_ability(1, cooldown(30)));
        assert!(world.configure_unit_ability(1, cooldown(31)));
        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 5,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 30,
                target: Vec2Fixed::from_ints(4, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        let shared_until = world.unit_ability(1, 30).unwrap().cooldown_until;
        assert_eq!(
            world.unit_ability(1, 31).unwrap().cooldown_until,
            shared_until
        );
        world.drain_events().for_each(drop);
        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 6,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 31,
                target: Vec2Fixed::from_ints(4, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        assert_eq!(world.drain_events().count(), 0);
    }

    #[test]
    fn player_location_pools_share_across_owned_units_only() {
        let grid = PathingGrid::new(12, 12, vec![0; 144]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.spawn(2, Vec2Fixed::from_ints(2, 5), config()));
        assert!(world.spawn(3, Vec2Fixed::from_ints(8, 8), config()));
        assert!(world.set_unit_player_owner(1, 7));
        assert!(world.set_unit_player_owner(2, 7));
        assert!(world.set_unit_player_owner(3, 8));

        let charged = |link| AbilityConfig {
            link,
            cooldown_loops: 1,
            cooldown_pool_link: link,
            cooldown_scope: AbilityResourceScope::Player,
            charge: Some(AbilityChargeConfig {
                pool_link: 700,
                scope: AbilityResourceScope::Player,
                maximum: 3,
                starting: 3,
                use_count: 1,
                hide_count: false,
                recharge_loops: 4,
                restore_all_on_cooldown: false,
            }),
            prep_loops: 0,
            cast_intro_loops: 0,
            cast_outro_loops: 0,
            finish_loops: 0,
            has_prep_effect: false,
            allow_movement: true,
            costs: Vec::new(),
            lifecycle: AbilityLifecycleConfig::default(),
        };
        for unit_id in [1, 2, 3] {
            assert!(world.configure_unit_ability(unit_id, charged(40)));
        }

        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 7,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 40,
                target: Vec2Fixed::from_ints(4, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        assert_eq!(world.unit_ability(1, 40).unwrap().charge_count, Some(2));
        assert_eq!(world.unit_ability(2, 40).unwrap().charge_count, Some(2));
        assert_eq!(world.unit_ability(3, 40).unwrap().charge_count, Some(3));

        let cooldown = |link| AbilityConfig {
            link,
            cooldown_loops: 12,
            cooldown_pool_link: 701,
            cooldown_scope: AbilityResourceScope::Player,
            charge: None,
            prep_loops: 0,
            cast_intro_loops: 0,
            cast_outro_loops: 0,
            finish_loops: 0,
            has_prep_effect: false,
            allow_movement: true,
            costs: Vec::new(),
            lifecycle: AbilityLifecycleConfig::default(),
        };
        for unit_id in [1, 2, 3] {
            assert!(world.configure_unit_ability(unit_id, cooldown(50)));
        }
        assert!(world.set_unit_ability_cooldown_remaining(1, 50, 9));
        let shared_until = world.game_loop() + 9;
        assert_eq!(
            world.unit_ability(1, 50).unwrap().cooldown_until,
            shared_until
        );
        assert_eq!(
            world.unit_ability(2, 50).unwrap().cooldown_until,
            shared_until
        );
        assert_eq!(world.unit_ability(3, 50).unwrap().cooldown_until, 0);
    }

    #[test]
    fn movement_disable_stops_an_already_active_route() {
        let grid = PathingGrid::new(16, 16, vec![0; 256]);
        let mut world = World::new(grid);
        let start = Vec2Fixed::from_ints(2, 2);
        assert!(world.spawn(1, start, config()));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Move {
                target: Vec2Fixed::from_ints(10, 2),
            },
        });
        world.step(1);
        let position = world.unit(1).unwrap().position;
        assert_ne!(position, start);

        assert!(world.set_unit_move_ability_enabled(1, false));
        world.step(2);
        let unit = world.unit(1).unwrap();
        assert_eq!(unit.position, position);
        assert_eq!(unit.velocity, Vec2Fixed::ZERO);
    }

    #[test]
    fn authored_stationary_turn_finishes_before_ability_spend() {
        let grid = PathingGrid::new(12, 12, vec![0; 144]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(6, 6), config()));
        assert!(world.configure_unit_vital(
            1,
            1,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 54,
                cooldown_loops: 16,
                cooldown_pool_link: 54,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: false,
                costs: vec![VitalCostConfig {
                    vital_link: 1,
                    amount: Fixed::from_int(10),
                }],
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        assert!(world.set_unit_ability_turn_deviation(1, 54, Some(Fixed::ZERO)));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Move {
                target: Vec2Fixed::from_ints(10, 6),
            },
        });
        world.step(1);
        let turning_position = world.unit(1).unwrap().position;
        assert_ne!(turning_position, Vec2Fixed::from_ints(6, 6));

        world.queue_command(ReplayCommand {
            game_loop: 1,
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 54,
                target: Vec2Fixed::from_ints(2, 6),
                target_unit: None,
                turn_to_target: true,
            },
        });

        world.step(3);
        assert_eq!(world.unit(1).unwrap().position, turning_position);
        assert_eq!(
            world.unit_vital(1, 1).unwrap().current,
            Fixed::from_int(100)
        );
        assert_eq!(world.unit_ability(1, 54).unwrap().cooldown_until, 0);
        assert!(world.drain_events().next().is_none());

        world.step(1);
        assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(90));
        assert_eq!(world.unit(1).unwrap().facing, Vec2Fixed::from_ints(-1, 0));
        assert!(matches!(
            world.drain_events().next(),
            Some(WorldEvent::AbilityStarted {
                ability_link: 54,
                game_loop: 4,
                ..
            })
        ));
    }

    fn world_approaching_target() -> World {
        let grid = PathingGrid::new(16, 16, vec![0; 16 * 16]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.spawn(2, Vec2Fixed::from_ints(10, 2), config()));
        assert!(world.configure_unit_vital(
            1,
            1,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 55,
                cooldown_loops: 16,
                cooldown_pool_link: 55,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: false,
                allow_movement: false,
                costs: vec![VitalCostConfig {
                    vital_link: 1,
                    amount: Fixed::from_int(10),
                }],
                lifecycle: AbilityLifecycleConfig::default(),
            },
        ));
        assert!(world.set_unit_ability_approach_range(1, 55, Some(Fixed::from_int(3))));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 55,
                target: Vec2Fixed::from_ints(10, 2),
                target_unit: Some(2),
                turn_to_target: true,
            },
        });

        world.step(4);
        assert_eq!(
            world.unit_vital(1, 1).unwrap().current,
            Fixed::from_int(100)
        );
        assert_eq!(world.unit_ability(1, 55).unwrap().cooldown_until, 0);
        assert_eq!(world.drain_events().count(), 0);
        world
    }

    #[test]
    fn target_entering_range_starts_cast_before_another_move_step() {
        let mut world = world_approaching_target();
        assert!(matches!(world.current_unit_order(1), Some(CommandKind::Ability { link: 55, .. })));
        assert_eq!(world.queued_unit_orders(1).count(), 0);
        let source = world.unit(1).unwrap().position;
        let target = source + Vec2Fixed::from_ints(2, 0);
        world.relocate_unit(2, target);
        world.step(1);
        assert_eq!(world.unit(1).unwrap().position, source);
        assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(90));
        assert!(world.drain_events().any(|e| matches!(e, WorldEvent::AbilityStarted {
            game_loop: 4, target_unit: Some(2), target: point, ..
        } if point == target)));
    }

    #[test]
    fn approach_drops_target_when_its_slot_is_reused() {
        let mut world = world_approaching_target();
        assert!(world.despawn(2));
        assert!(world.spawn(2, Vec2Fixed::from_ints(5, 2), config()));
        world.step(8);
        assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(100));
        assert!(world.unit(1).unwrap().order.is_none());
        assert_eq!(world.drain_events().count(), 0);
    }

    #[test]
    fn unit_target_ability_approaches_live_target_before_spending_and_casting() {
        let mut world = world_approaching_target();
        assert!(world.displace_unit(2, Vec2Fixed::from_ints(0, 4), true));

        let before = world.unit(1).unwrap().position;
        world.step(1);
        assert!(world.unit(1).unwrap().position.y > before.y);
        world.step(79);
        assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(90));
        assert!(world.unit_ability(1, 55).unwrap().cooldown_until > 0);
        let target_position = world.unit(2).unwrap().position;
        let started = world.drain_events().find_map(|event| match event {
            WorldEvent::AbilityStarted {
                target,
                target_unit,
                ..
            } => Some((target, target_unit)),
            _ => None,
        });
        assert_eq!(started, Some((target_position, Some(2))));
        assert!(world.unit(1).unwrap().position.distance(target_position) <= Fixed::from_int(3));
    }

    #[test]
    fn validated_stage_failure_cancels_before_the_started_event_escapes() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_vital(
            1,
            1,
            VitalState {
                current: Fixed::from_int(100),
                maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            },
        ));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 60,
                cooldown_loops: 32,
                cooldown_pool_link: 60,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: None,
                prep_loops: 0,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 8,
                has_prep_effect: false,
                allow_movement: false,
                costs: vec![VitalCostConfig {
                    vital_link: 1,
                    amount: Fixed::from_int(10),
                }],
                lifecycle: AbilityLifecycleConfig {
                    validated_stages: AbilityStageMask::FINISH,
                    refund_stages: AbilityStageMask::FINISH,
                    ..AbilityLifecycleConfig::default()
                },
            },
        ));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 7,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 60,
                target: Vec2Fixed::from_ints(4, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(90));
        assert!(world.invalidate_active_ability(1, 7));
        assert!(world.active_ability_timing(1).is_none());
        assert_eq!(
            world.unit_vital(1, 1).unwrap().current,
            Fixed::from_int(100)
        );
        let events = world.drain_events().collect::<Vec<_>>();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0],
            WorldEvent::AbilityEnded {
                reason: AbilityEndReason::Cancelled,
                ability_link: 60,
                ..
            }
        ));
    }

    #[test]
    fn terminal_cast_checks_target_before_finish_and_uses_cast_refund() {
        for recycle_target in [false, true] {
            let mut world = World::new(PathingGrid::new(8, 8, vec![0; 64]));
            let target = Vec2Fixed::from_ints(4, 2);
            assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
            assert!(world.spawn(2, target, config()));
            assert!(world.configure_unit_vital(1, 1, VitalState {
                current: Fixed::from_int(100), maximum: Fixed::from_int(100),
                regeneration_per_second: Fixed::ZERO,
            }));
            assert!(world.configure_unit_ability(1, AbilityConfig {
                link: 60, cooldown_loops: 32, cooldown_pool_link: 60,
                cooldown_scope: AbilityResourceScope::Unit, charge: None,
                prep_loops: 0, cast_intro_loops: 1, cast_outro_loops: 0, finish_loops: 0,
                has_prep_effect: false, allow_movement: false,
                costs: vec![VitalCostConfig { vital_link: 1, amount: Fixed::from_int(10) }],
                lifecycle: AbilityLifecycleConfig {
                    validated_stages: AbilityStageMask::CAST,
                    refund_stages: AbilityStageMask::CAST,
                    ..AbilityLifecycleConfig::default()
                },
            }));
            world.queue_command(ReplayCommand {
                game_loop: 0, user_id: 1, sequence: 7, unit_id: 1,
                kind: CommandKind::Ability {
                    link: 60, target, target_unit: Some(2), turn_to_target: false,
                },
            });
            world.step(1);
            assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(90));
            let moved_target = Vec2Fixed::from_ints(5, 3);
            if recycle_target {
                assert!(world.despawn(2));
                assert!(world.spawn(2, moved_target, config()));
            } else {
                assert!(world.relocate_unit(2, moved_target));
            }
            world.step_with_effects(1, |world, phase| {
                if phase == CombatTickPhase::ValidateActiveAbilities {
                    assert_eq!(world.active_ability_validation_stage(1), Some(AbilityTimingStage::Cast));
                    if world.active_ability_target_unit(1).is_none() {
                        assert!(world.invalidate_active_ability(1, 7));
                    }
                }
            });
            let events = world.drain_events().collect::<Vec<_>>();
            if recycle_target {
                assert!(matches!(events.as_slice(), [WorldEvent::AbilityEnded {
                    reason: AbilityEndReason::Cancelled, ..
                }]));
                assert_eq!(world.unit_vital(1, 1).unwrap().current, Fixed::from_int(100));
            } else {
                assert!(matches!(events.as_slice(), [WorldEvent::AbilityStarted {
                    target, target_unit: Some(2), ..
                }, WorldEvent::AbilityEnded { reason: AbilityEndReason::Finished, .. }]
                    if *target == moved_target));
            }
        }
    }

    #[test]
    fn cancelling_a_refundable_charge_cast_restores_the_shared_pool() {
        let grid = PathingGrid::new(8, 8, vec![0; 64]);
        let mut world = World::new(grid);
        assert!(world.spawn(1, Vec2Fixed::from_ints(2, 2), config()));
        assert!(world.configure_unit_ability(
            1,
            AbilityConfig {
                link: 20,
                cooldown_loops: 16,
                cooldown_pool_link: 20,
                cooldown_scope: AbilityResourceScope::Unit,
                charge: Some(AbilityChargeConfig {
                    pool_link: 99,
                    scope: AbilityResourceScope::Unit,
                    maximum: 1,
                    starting: 1,
                    use_count: 1,
                    hide_count: false,
                    recharge_loops: 16,
                    restore_all_on_cooldown: false,
                }),
                prep_loops: 16,
                cast_intro_loops: 0,
                cast_outro_loops: 0,
                finish_loops: 0,
                has_prep_effect: true,
                allow_movement: false,
                costs: Vec::new(),
                lifecycle: AbilityLifecycleConfig {
                    refund_stages: AbilityStageMask::PREP,
                    cancelable_stages: AbilityStageMask::PREP,
                    refund_charge_fraction: Some(Fixed::from_int(1)),
                    ..AbilityLifecycleConfig::default()
                },
            },
        ));
        world.queue_command(ReplayCommand {
            game_loop: 0,
            user_id: 1,
            sequence: 1,
            unit_id: 1,
            kind: CommandKind::Ability {
                link: 20,
                target: Vec2Fixed::from_ints(4, 2),
                target_unit: None,
                turn_to_target: false,
            },
        });
        world.step(1);
        assert_eq!(world.unit_ability(1, 20).unwrap().charge_count, Some(0));
        world.drain_events().for_each(drop);
        world.queue_command(ReplayCommand {
            game_loop: world.game_loop(),
            user_id: 1,
            sequence: 2,
            unit_id: 1,
            kind: CommandKind::Stop,
        });
        world.step(1);
        let state = world.unit_ability(1, 20).unwrap();
        assert_eq!(state.charge_count, Some(1));
        assert_eq!(state.charge_recharge_until, 0);
    }

    #[test]
    fn blocked_structure_can_provide_team_vision() {
        let mut grid = PathingGrid::new(32, 32, vec![0; 32 * 32]);
        for y in 11..=13 {
            for x in 11..=13 {
                grid.set_static_cell(x, y, true, true);
            }
        }
        let mut world = World::new(grid);
        let position = world.pathing().cell_center(12, 12);
        world.upsert_static_sight_source(
            99,
            SightSource {
                team: crate::fog::TEAM_BLUE,
                position,
                radius: Fixed::from_int(5),
                origin_clearance: Fixed::from_int(2),
                enabled: true,
            },
        );
        world.step(1);
        let [_, _, visible] = world.fog().counts(crate::fog::TEAM_BLUE);
        assert!(
            visible > 1,
            "structure sight must reveal beyond its blocked footprint"
        );
        assert_eq!(
            world.fog().cell(crate::fog::TEAM_BLUE, 17, 12),
            crate::fog::FogCell::Visible,
        );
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
