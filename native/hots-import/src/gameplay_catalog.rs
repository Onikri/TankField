use hots_formats::stormmap::{
    retail_gameplay_class_default_chain, retail_gameplay_family_for_class, CatalogNode,
    CatalogRecord,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

const FAMILY_HERO: &str = "hero";
const FAMILY_UNIT: &str = "unit";
const FAMILY_BUTTON: &str = "button";
const FAMILY_TALENT: &str = "talent";
const FAMILY_ABILITY: &str = "ability";
const FAMILY_EFFECT: &str = "effect";

#[derive(Debug, Clone, PartialEq)]
pub struct VitalCostDefinition {
    pub vital: Arc<str>,
    pub amount: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbilityChargeDefinition {
    pub link: Arc<str>,
    pub location: Arc<str>,
    pub count_max: u32,
    pub count_start: u32,
    pub count_use: u32,
    pub hide_count: bool,
    pub time_use: f32,
    pub restore_all_charges_on_cooldown: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeroVitalGameplayDefinition {
    pub vital: Arc<str>,
    pub current: f32,
    pub maximum: f32,
    pub regeneration_per_second: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeroAbilityGameplayDefinition {
    pub ability_id: Arc<str>,
    pub command: Arc<str>,
    /// Effective `CmdButtonArray[command].ShowValidator`.  Retail command cards
    /// use this to swap multiple commands which share one face/slot (for
    /// example Yrel's channel and release commands).
    pub command_show_validator_id: Option<Arc<str>>,
    /// Effective `CmdButtonArray[command].Requirements`. This is a
    /// CRequirement graph (separate from validators) and controls both
    /// command-card visibility and command use for authored recasts.
    pub command_requirement_id: Option<Arc<str>>,
    /// Exact CTalent id required to expose a talent-granted active command.
    /// Ordinary unit command-card abilities leave this unset.
    pub required_talent_id: Option<Arc<str>>,
    pub button_id: Arc<str>,
    pub slot: Arc<str>,
    pub catalog_class: Arc<str>,
    pub behavior_ids: Arc<[Arc<str>]>,
    pub toggle: bool,
    pub toggled_on: bool,
    pub parent_ability_id: Option<Arc<str>>,
    pub icon_path: Option<Arc<str>>,
    pub effect_id: Option<Arc<str>>,
    pub cursor_effect_id: Option<Arc<str>>,
    pub prep_effect_id: Option<Arc<str>>,
    pub targeting_enter_effect_id: Option<Arc<str>>,
    pub targeting_exit_effect_id: Option<Arc<str>>,
    pub prep_time: Option<f32>,
    pub cast_intro_time: Option<f32>,
    pub cast_outro_time: Option<f32>,
    pub finish_time: Option<f32>,
    pub targeting_mode: HeroAbilityTargetingMode,
    pub target_filters: Option<Arc<str>>,
    pub target_cursor_validator_ids: Arc<[Arc<str>]>,
    /// Effective CAbil.ValidatorArray. Unlike cursor validators these are
    /// re-evaluated during every stage enabled by `ValidatedArray`.
    pub validator_ids: Arc<[Arc<str>]>,
    pub range: Option<f32>,
    pub minimum_range: Option<f32>,
    pub range_slop: Option<f32>,
    pub follow_range: Option<f32>,
    pub arc: Option<f32>,
    pub arc_slop: Option<f32>,
    pub flags: Arc<[Arc<str>]>,
    pub cursor_range_flags: Arc<[Arc<str>]>,
    pub refund_stages: Arc<[Arc<str>]>,
    pub use_marker_stages: Arc<[Arc<str>]>,
    pub pauseable_stages: Arc<[Arc<str>]>,
    pub preemptable_stages: Arc<[Arc<str>]>,
    pub validated_stages: Arc<[Arc<str>]>,
    pub auto_queue_stages: Arc<[Arc<str>]>,
    pub uninterruptible_stages: Arc<[Arc<str>]>,
    pub interrupt_stages: Arc<[Arc<str>]>,
    pub cancelable_stages: Arc<[Arc<str>]>,
    pub show_progress_stages: Arc<[Arc<str>]>,
    /// A named CAbil record (the ability itself or one of its named parents)
    /// explicitly enables Channel semantics. Class-default Channel array
    /// entries are intentionally excluded because their presence applies to
    /// non-channel abilities as well.
    pub authored_channel_stage: bool,
    pub refund_fraction_charge: Option<Arc<str>>,
    pub refund_fraction_cooldown: Option<Arc<str>>,
    pub cooldown: Option<f32>,
    pub cooldown_link: Arc<str>,
    pub cooldown_location: Arc<str>,
    pub charge: Option<AbilityChargeDefinition>,
    pub costs: Arc<[VitalCostDefinition]>,
    pub cancel_costs: Arc<[VitalCostDefinition]>,
    pub interrupt_costs: Arc<[VitalCostDefinition]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RequirementNodeGameplayDefinition {
    pub node_id: Arc<str>,
    pub catalog_class: Arc<str>,
    pub operands: Arc<[Arc<str>]>,
    pub count_link: Option<Arc<str>>,
    pub count_state: Option<Arc<str>>,
    pub constant_value: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandRequirementGameplayDefinition {
    pub requirement_id: Arc<str>,
    pub show_root_id: Option<Arc<str>>,
    pub use_root_id: Option<Arc<str>>,
    pub nodes: Arc<[RequirementNodeGameplayDefinition]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeroAbilityTargetingMode {
    Immediate,
    Target,
    Unsupported,
}

impl HeroAbilityTargetingMode {
    fn from_catalog_class(class: &str) -> Self {
        if matches!(
            class,
            "CAbilEffectInstant" | "CAbilBehavior" | "CAbilAugment" | "CAbilRedirectInstant"
        ) {
            Self::Immediate
        } else if matches!(
            class,
            "CAbilEffectTarget" | "CAbilRedirectTarget" | "CAbilMorphPlacement"
        ) {
            Self::Target
        } else {
            Self::Unsupported
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeroTalentGameplayDefinition {
    pub talent_id: Arc<str>,
    pub tier: u8,
    pub column: u8,
    pub button_id: Option<Arc<str>>,
    pub face_id: Option<Arc<str>>,
    pub icon_path: Option<Arc<str>>,
    pub ability_id: Option<Arc<str>>,
    pub active: bool,
    pub prerequisite_talent_id: Option<Arc<str>>,
    pub behavior_ids: Arc<[Arc<str>]>,
    pub ability_modifications: Arc<[TalentAbilityModificationDefinition]>,
}

/// One authored `CTalent.AbilityModificationArray.Modifications` entry.  The
/// reference stays in catalog form so the runtime can apply it to the same
/// per-player override table used by retail CEffect catalog modifications.
#[derive(Debug, Clone, PartialEq)]
pub struct TalentAbilityModificationDefinition {
    pub modification_type: Arc<str>,
    pub catalog: Option<Arc<str>>,
    pub entry: Arc<str>,
    pub field: Arc<str>,
    pub value: Option<f32>,
    pub authored_value: Option<Arc<str>>,
    /// Exact SAbilityModification.StringReplacement payload. This is distinct
    /// from numeric Value: fielded Type=StringReplacement changes one catalog
    /// member, while fieldless Type=CatalogReplacement redirects an entire
    /// catalog entry (for example Jaina's Frostbolt mover talent).
    pub string_replacement: Option<Arc<str>>,
    pub base_value: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeroGameplayDefinition {
    pub hero_id: Arc<str>,
    pub unit_id: Arc<str>,
    pub abilities: Arc<[HeroAbilityGameplayDefinition]>,
    pub talents: Arc<[HeroTalentGameplayDefinition]>,
    pub vitals: Arc<[HeroVitalGameplayDefinition]>,
    pub level_scaling: Arc<[HeroLevelScalingDefinition]>,
}

/// Ordered CHero.LevelScalingArray data consumed by heroeslib/gamelib.
/// Missing values stay unresolved until their engine defaults are proven.
#[derive(Debug, Clone, PartialEq)]
pub struct HeroLevelScalingDefinition {
    pub catalog_index: usize,
    pub source_node: usize,
    pub ability: Option<Arc<str>>,
    pub modifications: Arc<[HeroLevelModificationDefinition]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeroLevelModificationDefinition {
    pub catalog_index: usize,
    pub source_node: usize,
    pub catalog: Option<Arc<str>>,
    pub entry: Option<Arc<str>>,
    pub field: Option<Arc<str>>,
    pub authored_value: Option<Arc<str>>,
    pub value: Option<f32>,
    pub field_is_integer: Option<bool>,
    pub affected_by_ability_power: Option<bool>,
    pub affected_by_overdrive: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnitGameplayDefinition {
    pub unit_id: Arc<str>,
    /// Effective CUnit.Mover link. Retail missile effects commonly leave
    /// CEffectLaunchMissile.Movers empty and obtain motion from AmmoUnit.
    pub mover_id: Option<Arc<str>>,
    pub radius: f32,
    pub separation_radius: f32,
    pub speed: f32,
    pub acceleration: f32,
    pub sight: f32,
    pub vitals: Arc<[HeroVitalGameplayDefinition]>,
    pub ability_ids: Arc<[Arc<str>]>,
    pub behavior_ids: Arc<[Arc<str>]>,
    pub weapon_ids: Arc<[Arc<str>]>,
    /// Effective CUnit.Attributes entries after retail inheritance/overrides.
    pub attributes: Arc<[Arc<str>]>,
    /// Effective enabled CUnit.FlagArray entries after retail inheritance/overrides.
    pub flags: Arc<[Arc<str>]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeaponGameplayDefinition {
    pub weapon_id: Arc<str>,
    pub effect_id: Option<Arc<str>>,
    pub display_effect_id: Option<Arc<str>>,
    pub target_filters: Option<Arc<str>>,
    pub scan_validator_ids: Arc<[Arc<str>]>,
    pub options: Arc<[Arc<str>]>,
    pub legacy_options: Arc<[Arc<str>]>,
    pub allowed_movement: Option<Arc<str>>,
    pub range: Option<f32>,
    pub range_slop: Option<f32>,
    pub min_scan_range: Option<f32>,
    pub arc: Option<f32>,
    pub arc_slop: Option<f32>,
    pub period: Option<f32>,
    pub damage_point: Option<f32>,
    pub backswing: Option<f32>,
    pub preswing_before_attack: Option<f32>,
    pub preswing_between_attacks: Option<f32>,
    pub uninterruptible_delay: Option<f32>,
    pub uninterruptible_duration: Option<f32>,
    pub random_delay_min: Option<f32>,
    pub random_delay_max: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BehaviorGameplayDefinition {
    pub behavior_id: Arc<str>,
    pub catalog_class: Arc<str>,
    pub duration: Option<f32>,
    pub period: Option<f32>,
    pub periodic_effect_id: Option<Arc<str>>,
    pub expire_effect_id: Option<Arc<str>>,
    pub initial_effect_id: Option<Arc<str>>,
    pub final_effect_id: Option<Arc<str>>,
    /// Authored behavior lifecycle callbacks. Cancel fires when a remove
    /// validator invalidates the behavior; Enable/Disable follow transitions
    /// of the effective DisableValidatorArray state.
    pub cancel_effect_id: Option<Arc<str>>,
    pub enable_effect_id: Option<Arc<str>>,
    pub disable_effect_id: Option<Arc<str>>,
    /// Validators which must remain true while the behavior is active. The
    /// engine removes the behavior as soon as one becomes false.
    pub remove_validator_ids: Arc<[Arc<str>]>,
    /// Validators which gate the behavior's modifications without removing it.
    pub disable_validator_ids: Arc<[Arc<str>]>,
    /// Effective CBehavior.Modification.StateFlags after retail inheritance.
    pub state_flags: Arc<[Arc<str>]>,
    /// Native locomotion modifiers used by LineMovement buffs (dashes and
    /// forced forward movement). These are authored behavior fields, not
    /// ability-specific movement guesses.
    pub acceleration_bonus: Option<f32>,
    pub move_speed_bonus: Option<f32>,
    pub move_speed_factor: Option<f32>,
    pub move_speed_minimum: Option<f32>,
    pub move_speed_maximum: Option<f32>,
    /// Per-second vital deltas authored by
    /// CBehavior.Modification.VitalRegenArray. These remain attached to the
    /// behavior because disable/remove validators can toggle them at runtime.
    pub vital_regeneration: Arc<[(Arc<str>, f32)]>,
    /// Effective CBehavior.Modification.ModifyFlags[DisableAbils].
    pub disable_abilities: bool,
    /// Ability-link exceptions and explicit masks authored by the behavior.
    /// These remain catalog links rather than stable hashes so both the live
    /// command card and deterministic world consume the same retail identity.
    pub ability_link_enable_ids: Arc<[Arc<str>]>,
    pub ability_link_disable_ids: Arc<[Arc<str>]>,
    /// Ability-class exceptions and explicit masks authored by the behavior.
    pub ability_class_enable_ids: Arc<[Arc<str>]>,
    pub ability_class_disable_ids: Arc<[Arc<str>]>,
    pub max_stack_count: u32,
    pub refresh_stack: bool,
    pub permanent: bool,
    pub token_initial: Option<i32>,
    pub token_minimum: Option<i32>,
    pub token_maximum: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoverGameplayDefinition {
    pub mover_id: Arc<str>,
    pub motion_phases: Arc<[MoverMotionPhaseGameplayDefinition]>,
    pub speed: Option<f32>,
    pub minimum_speed: Option<f32>,
    pub maximum_speed: Option<f32>,
    pub acceleration: Option<f32>,
    pub flight_time: Option<f32>,
    pub check_mesh_collision: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoverMotionPhaseGameplayDefinition {
    pub driver: Option<Arc<str>>,
    pub speed: Option<f32>,
    pub minimum_speed: Option<f32>,
    pub maximum_speed: Option<f32>,
    pub acceleration: Option<f32>,
    pub gravity: Option<f32>,
    pub clearance: Option<f32>,
    /// Retail stores this as a numeric pair (for example `0.5,-1`). Keep the
    /// complete authored range instead of silently discarding its second
    /// component.
    pub flight_time: Arc<[f32]>,
    /// Retail `BlendAt,StopAt` transition distances. Positive distances are
    /// launch-relative and negative distances are target-relative, as stated
    /// by the shipped `Missile/*` validation diagnostics.
    pub outro: Arc<[f32]>,
    pub outro_altitude: Arc<[f32]>,
    pub throw_vector: Arc<[f32]>,
    pub blend_type: Option<Arc<str>>,
    pub adaptable_parabola_clearance: Option<f32>,
    pub adaptable_parabola_is_upright: bool,
    /// Named distance bands used by the retail AdaptableParabola driver.
    /// Their enum identities are significant and must survive inheritance.
    pub adaptable_parabola_distances: Arc<[MoverIndexedValueGameplayDefinition]>,
    /// Named acceleration bands used by the retail AdaptableParabola driver.
    pub adaptable_parabola_accelerations: Arc<[MoverIndexedValueGameplayDefinition]>,
    pub check_mesh_collision: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoverIndexedValueGameplayDefinition {
    pub index: Arc<str>,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KineticLocationGameplayDefinition {
    pub effect_id: Option<Arc<str>>,
    pub value: Arc<str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KineticOperationGameplayDefinition {
    Follow {
        where_location: KineticLocationGameplayDefinition,
        follow: Arc<str>,
    },
    Rotate {
        around: KineticLocationGameplayDefinition,
        yaw: f32,
    },
    Distance {
        away_from: KineticLocationGameplayDefinition,
        distance: f32,
    },
    Translate {
        x_offset: f32,
        y_offset: f32,
        z_offset: f32,
        apply_as_velocity: bool,
    },
    Set {
        kinetic_ids: Arc<[Arc<str>]>,
    },
    Sequence {
        kinetic_ids: Arc<[Arc<str>]>,
    },
    Unsupported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KineticGameplayDefinition {
    pub kinetic_id: Arc<str>,
    pub catalog_class: Arc<str>,
    pub cycles: Option<f32>,
    pub duration: Option<f32>,
    pub validator_ids: Arc<[Arc<str>]>,
    pub operation: KineticOperationGameplayDefinition,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArmMagazineGameplayDefinition {
    pub ability_id: Arc<str>,
    pub ammo_unit_ids: Arc<[Arc<str>]>,
    pub launch_effect_id: Option<Arc<str>>,
    pub maximum_count: Option<u32>,
}

/// One catalog record after HotS parent inheritance and active-mod overlay
/// ordering have been applied. Nodes remain ordered because repeated catalog
/// arrays are semantic instruction streams, not ordinary Rust maps.
#[derive(Debug, Clone)]
pub struct ResolvedGameplayRecord {
    pub family: Arc<str>,
    pub class: Arc<str>,
    pub id: Arc<str>,
    pub nodes: Arc<[CatalogNode]>,
    /// Exact authored layer which contributed each effective node. This array
    /// is index-aligned with `nodes`; audit/runtime code can therefore
    /// distinguish class defaults, named parents and concrete records without
    /// inferring semantics from generated link names.
    pub node_origins: Arc<[CatalogNodeOrigin]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogNodeOriginKind {
    ClassDefault,
    NamedRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogNodeOrigin {
    pub kind: CatalogNodeOriginKind,
    pub class: Arc<str>,
    pub id: Arc<str>,
    /// Exact installed GameData document which authored this layer. Synthetic
    /// fixtures and legacy callers may omit it, but CASC/runtime loaders pass
    /// the canonical logical path so HeroMod overlays are directly provable.
    pub source_path: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogLayerProvenance {
    pub class: Arc<str>,
    pub id: Arc<str>,
    pub source_path: Option<Arc<str>>,
    pub authored_node_count: usize,
    pub authored_removal_node_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogNumericExpressionDefinition {
    pub id: Arc<str>,
    pub authored_value: Arc<str>,
    pub resolved_value: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CatalogReferenceNumberResolution {
    Resolved(f32),
    ResolvedEngineDefault(f32),
    MalformedReference,
    UnsupportedFamily,
    MissingRecord,
    MissingAuthoredValue,
    NonNumericAuthoredValue,
}

impl CatalogReferenceNumberResolution {
    pub fn value(self) -> Option<f32> {
        match self {
            Self::Resolved(value) | Self::ResolvedEngineDefault(value) => Some(value),
            _ => None,
        }
    }

    pub fn status(self) -> &'static str {
        match self {
            Self::Resolved(_) => "resolved",
            Self::ResolvedEngineDefault(_) => "resolvedEngineDefault",
            Self::MalformedReference => "malformedReference",
            Self::UnsupportedFamily => "unsupportedFamily",
            Self::MissingRecord => "missingRecord",
            Self::MissingAuthoredValue => "missingAuthoredValue",
            Self::NonNumericAuthoredValue => "nonNumericAuthoredValue",
        }
    }
}

/// Numeric constructor defaults proven against the decoded retail
/// Base97771 engine image. These are deliberately keyed by catalog family,
/// concrete schema class and exact field path; an absent entry remains a hard
/// refusal instead of becoming a generic zero/one fallback.
///
/// Evidence: `docs/retail-engine-defaults-Base97771.json`.
pub fn retail_engine_implicit_numeric_default(
    family: &str,
    class: &str,
    path: &str,
) -> Option<f32> {
    let family = family.trim();
    let class = class.trim();
    let path = path.trim();

    if family.eq_ignore_ascii_case(FAMILY_ABILITY)
        && path.eq_ignore_ascii_case("Cost.Charge.CountMax")
    {
        return Some(0.0);
    }
    if family.eq_ignore_ascii_case(FAMILY_EFFECT)
        && class.eq_ignore_ascii_case("CEffectCreateHealer")
        && path.eq_ignore_ascii_case("RechargeVitalRate")
    {
        return Some(0.0);
    }
    if family.eq_ignore_ascii_case("actor")
        && class.eq_ignore_ascii_case("CActorModel")
        && path.eq_ignore_ascii_case("Scale")
    {
        return Some(1.0);
    }
    if family.eq_ignore_ascii_case("behavior")
        && class.eq_ignore_ascii_case("CBehaviorBuff")
        && (indexed_engine_default_field(path, "Modification.HealDealtAdditiveMultiplier")
            || indexed_engine_default_field(path, "Modification.DamageDealtFraction")
            || indexed_engine_default_field(path, "Modification.VitalMaxFractionArray"))
    {
        return Some(0.0);
    }
    None
}

fn indexed_engine_default_field(path: &str, field: &str) -> bool {
    path.len() > field.len() + 2
        && path
            .get(..field.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(field))
        && path.as_bytes()[field.len()] == b'['
        && path.ends_with(']')
}

#[derive(Debug, Clone)]
struct CatalogConstantLayer {
    id: Arc<str>,
    value: Arc<str>,
    evaluate_as_expression: bool,
}

impl ResolvedGameplayRecord {
    pub fn scalar(&self, path: &str, attribute: &str) -> Option<&str> {
        // Structured catalog fields inherit per attribute. A derived
        // `<ImpactLocation History="Damage"/>` does not erase the
        // inherited `Value="TargetUnitOrPoint"`; only removed="1"
        // clears the complete field. Walk effective layers backwards
        // until this exact authored attribute is found.
        for node in self
            .nodes
            .iter()
            .rev()
            .filter(|node| node.path.eq_ignore_ascii_case(path))
        {
            if node.attribute("removed") == Some("1") {
                return None;
            }
            if let Some(value) = node.attribute(attribute) {
                return Some(value);
            }
        }
        None
    }
    pub fn nodes_at<'a>(&'a self, path: &'a str) -> impl Iterator<Item = &'a CatalogNode> + 'a {
        self.nodes
            .iter()
            .filter(move |node| node.path.eq_ignore_ascii_case(path))
    }

    pub fn indexed_nodes_at<'a>(
        &'a self,
        path: &'a str,
    ) -> impl Iterator<Item = (usize, &'a CatalogNode)> + 'a {
        self.nodes
            .iter()
            .enumerate()
            .filter(move |(_, node)| node.path.eq_ignore_ascii_case(path))
    }

    /// Resolve a retail catalog array whose elements use implicit append
    /// positions and optional numeric `index` overrides/removals. Parent and
    /// mod layers are already ordered in `nodes`, so replaying the authored
    /// operations yields the same effective slots without deriving identity
    /// from link values or names.
    pub fn effective_numeric_array_nodes_at<'a>(
        &'a self,
        path: &'a str,
    ) -> Vec<(usize, &'a CatalogNode)> {
        self.effective_numeric_array_node_layers_at(path)
            .into_iter()
            .filter_map(|layers| layers.last().copied())
            .collect()
    }

    /// Resolve every effective numeric array slot while retaining the ordered
    /// structure layers which contribute to it. An explicit `index` updates a
    /// slot member-by-member; it does not erase unauthored members inherited
    /// from the earlier structure layer.
    pub fn effective_numeric_array_node_layers_at<'a>(
        &'a self,
        path: &'a str,
    ) -> Vec<Vec<(usize, &'a CatalogNode)>> {
        let mut slots = Vec::<Vec<(usize, &'a CatalogNode)>>::new();
        for (node_index, node) in self.indexed_nodes_at(path) {
            let explicit_index = node
                .attribute("index")
                .and_then(|value| value.parse::<usize>().ok());
            if let Some(index) = explicit_index {
                if slots.len() <= index {
                    slots.resize_with(index + 1, Vec::new);
                }
                if node.attribute("removed") == Some("1") {
                    slots[index].clear();
                } else {
                    slots[index].push((node_index, node));
                }
            } else if node.attribute("removed") != Some("1") {
                slots.push(vec![(node_index, node)]);
            }
        }
        slots
    }

    fn numeric_array_member_scalar<'a>(
        &'a self,
        path: &str,
        layers: &[(usize, &'a CatalogNode)],
        member: &str,
        attribute: &str,
    ) -> Option<&'a str> {
        let child_path = format!("{path}.{member}");
        for (node_index, node) in self.nodes.iter().enumerate().rev() {
            if node.path.eq_ignore_ascii_case(&child_path)
                && node.parent.is_some_and(|parent| {
                    layers
                        .iter()
                        .any(|(layer_index, _)| *layer_index == parent as usize)
                })
            {
                if node.attribute("removed") == Some("1") {
                    return None;
                }
                if let Some(value) = node.attribute(attribute) {
                    return Some(value);
                }
            }
            if layers
                .iter()
                .any(|(layer_index, _)| *layer_index == node_index)
            {
                if let Some(value) = node.attribute(member) {
                    return Some(value);
                }
            }
        }
        None
    }

    /// Resolve an indexed child array belonging to one effective numeric
    /// structure slot. The child identity is its authored enum `index`, while
    /// the parent structure may itself have several inheritance/override
    /// layers. Replaying nodes in source order preserves replacement and
    /// removal semantics without flattening sibling bands together.
    fn numeric_array_member_indexed_values<'a>(
        &'a self,
        path: &str,
        layers: &[(usize, &'a CatalogNode)],
        member: &str,
        attribute: &str,
    ) -> Vec<(Arc<str>, &'a str)> {
        let child_path = format!("{path}.{member}");
        let mut order = Vec::<Arc<str>>::new();
        let mut values = HashMap::<Arc<str>, &'a str>::new();
        let mut implicit_index = 0_u64;
        for node in self.nodes.iter().filter(|node| {
            node.path.eq_ignore_ascii_case(&child_path)
                && node.parent.is_some_and(|parent| {
                    layers
                        .iter()
                        .any(|(layer_index, _)| *layer_index == parent as usize)
                })
        }) {
            let identity: Arc<str> = node
                .attribute("index")
                .filter(|value| !value.is_empty())
                .map(Arc::from)
                .unwrap_or_else(|| {
                    implicit_index += 1;
                    Arc::from(format!("#{implicit_index}"))
                });
            if node.attribute("removed") == Some("1") {
                values.remove(identity.as_ref());
                order.retain(|existing| !existing.eq_ignore_ascii_case(identity.as_ref()));
                continue;
            }
            let Some(value) = node.attribute(attribute) else {
                continue;
            };
            if let Some(existing) = order
                .iter()
                .find(|existing| existing.eq_ignore_ascii_case(identity.as_ref()))
                .cloned()
            {
                values.insert(existing, value);
            } else {
                order.push(identity.clone());
                values.insert(identity, value);
            }
        }
        order
            .into_iter()
            .filter_map(|identity| {
                values
                    .remove(identity.as_ref())
                    .map(|value| (identity, value))
            })
            .collect()
    }

    pub fn node_origin(&self, node_index: usize) -> Option<&CatalogNodeOrigin> {
        self.node_origins.get(node_index)
    }

    /// Resolve a scalar through the exact bracketed path syntax used by retail
    /// catalog references (`AreaArray[0].Radius`, `Cost.Vital[Energy]`, ...).
    /// Array selectors are matched against authored `index` operations and
    /// implicit numeric slots; malformed or absent selectors return `None`
    /// instead of falling back to an unrelated unindexed field.
    pub fn scalar_at_catalog_reference_path(&self, path: &str, attribute: &str) -> Option<&str> {
        let segments = parse_catalog_reference_path(path)?;
        let mut parent_layers = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.path.is_empty() && node.parent.is_none())
            .map(|(node_index, _)| Some(node_index as u32))
            .collect::<Vec<_>>();
        if parent_layers.is_empty() {
            return None;
        }
        let mut node_path = String::new();

        let segment_count = segments.len();
        for (segment_index, (name, selector)) in segments.into_iter().enumerate() {
            if !node_path.is_empty() {
                node_path.push('.');
            }
            node_path.push_str(name);
            let candidates = self
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| {
                    node.path.eq_ignore_ascii_case(&node_path)
                        && parent_layers.contains(&node.parent)
                })
                .collect::<Vec<_>>();
            // Retail CatalogReference paths name scalar structure members as
            // their final dot segment even when GameData serializes that
            // member as an attribute on the selected structure node, e.g.
            // `Cost[0].Cooldown.TimeUse` and
            // `MultiplicativeModifierArray[0].Modifier`.
            if candidates.is_empty() && selector.is_none() && segment_index + 1 == segment_count {
                return parent_layers
                    .into_iter()
                    .rev()
                    .find_map(|node_index| self.nodes.get(node_index? as usize)?.attribute(name));
            }
            let mut selected = Vec::<usize>::new();
            match selector {
                Some(selector) => {
                    if let Ok(slot) = selector.parse::<usize>() {
                        if candidates
                            .iter()
                            .all(|(_, node)| node.attribute("index").is_none())
                        {
                            // An unindexed retail structured field may still
                            // be addressed as slot zero by CatalogReference.
                            // Every inherited occurrence is a layer of that
                            // same structure; retaining all layers lets its
                            // children continue normal attribute inheritance.
                            if slot == 0 {
                                for (node_index, node) in candidates {
                                    if node.attribute("removed") == Some("1") {
                                        selected.clear();
                                    } else {
                                        selected.push(node_index);
                                    }
                                }
                            }
                        } else {
                            let mut slots = Vec::<Vec<usize>>::new();
                            for (node_index, node) in candidates {
                                if let Some(explicit) = node
                                    .attribute("index")
                                    .and_then(|value| value.parse::<usize>().ok())
                                {
                                    if slots.len() <= explicit {
                                        slots.resize_with(explicit + 1, Vec::new);
                                    }
                                    if node.attribute("removed") == Some("1") {
                                        slots[explicit].clear();
                                    } else {
                                        slots[explicit].push(node_index);
                                    }
                                } else if node.attribute("removed") != Some("1") {
                                    slots.push(vec![node_index]);
                                }
                            }
                            selected = slots.get(slot).cloned().unwrap_or_default();
                        }
                    } else {
                        for (node_index, node) in candidates {
                            if node
                                .attribute("index")
                                .is_some_and(|index| index.eq_ignore_ascii_case(selector))
                            {
                                if node.attribute("removed") == Some("1") {
                                    selected.clear();
                                } else {
                                    selected.push(node_index);
                                }
                            }
                        }
                    }
                }
                None => {
                    for (node_index, node) in candidates {
                        if node.attribute("removed") == Some("1") {
                            selected.clear();
                        } else {
                            selected.push(node_index);
                        }
                    }
                }
            }
            if selected.is_empty() {
                return None;
            }
            parent_layers = selected
                .into_iter()
                .map(|node_index| Some(node_index as u32))
                .collect();
        }

        parent_layers
            .into_iter()
            .rev()
            .find_map(|node_index| self.nodes.get(node_index? as usize)?.attribute(attribute))
    }

    /// Ordered class-default layers which actually contributed nodes to this
    /// effective record. This is diagnostic evidence from the resolver's
    /// applied layers; it never reconstructs inheritance from class names.
    pub fn applied_class_default_chain(&self) -> Vec<Arc<str>> {
        let mut chain = Vec::<Arc<str>>::new();
        for origin in self
            .node_origins
            .iter()
            .filter(|origin| origin.kind == CatalogNodeOriginKind::ClassDefault)
        {
            if chain
                .last()
                .is_none_or(|class| !class.eq_ignore_ascii_case(origin.class.as_ref()))
            {
                chain.push(origin.class.clone());
            }
        }
        chain
    }
}

/// Gameplay-only HotS catalog index. The renderer keeps its existing typed
/// indexes; this index retains the catalog families needed by simulation and
/// avoids inventing per-hero Rust tables.
#[derive(Debug, Default)]
pub struct GameplayCatalog {
    families: HashMap<Arc<str>, HashMap<Arc<str>, Vec<CatalogRecord>>>,
    /// Source paths are index-aligned with `families[family][id]`. Keeping the
    /// parsed format lossless and source-agnostic avoids embedding loader
    /// policy in `hots-formats`, while the gameplay resolver can still expose
    /// exact document provenance for every applied layer.
    layer_sources: HashMap<Arc<str>, HashMap<Arc<str>, Vec<Option<Arc<str>>>>>,
    canonical_ids: HashMap<Arc<str>, HashMap<Arc<str>, Arc<str>>>,
    constants: HashMap<Arc<str>, Vec<CatalogConstantLayer>>,
}

impl GameplayCatalog {
    pub fn accepts(class: &str) -> bool {
        family_for_class(class).is_some()
    }

    pub fn push(&mut self, record: &CatalogRecord) {
        self.push_with_source(record, None);
    }

    pub fn push_with_source(&mut self, record: &CatalogRecord, source_path: Option<&str>) {
        if record.class.eq_ignore_ascii_case("const") {
            if let Some(value) = record
                .nodes
                .first()
                .and_then(|node| node.attribute("value"))
            {
                self.constants
                    .entry(Arc::from(record.id.to_ascii_lowercase()))
                    .or_default()
                    .push(CatalogConstantLayer {
                        id: record.id.clone(),
                        value: Arc::from(value),
                        evaluate_as_expression: record.nodes.iter().any(|node| {
                            node.path.is_empty()
                                && node.attribute("evaluateAsExpression") == Some("1")
                        }),
                    });
            }
            return;
        }
        let Some(family) = family_for_class(record.class.as_ref()) else {
            return;
        };
        let family: Arc<str> = Arc::from(family);
        self.canonical_ids
            .entry(family.clone())
            .or_default()
            .insert(Arc::from(record.id.to_ascii_lowercase()), record.id.clone());
        self.families
            .entry(family.clone())
            .or_default()
            .entry(record.id.clone())
            .or_default()
            .push(record.clone());
        self.layer_sources
            .entry(family)
            .or_default()
            .entry(record.id.clone())
            .or_default()
            .push(source_path.map(Arc::from));
    }

    pub fn record_count(&self) -> usize {
        self.families
            .values()
            .flat_map(HashMap::values)
            .map(Vec::len)
            .sum::<usize>()
            + self.constants.values().map(Vec::len).sum::<usize>()
    }

    /// Exact record-presence query for audit tooling. This does not resolve
    /// parents/defaults and therefore remains valid for a corpus-wide index
    /// assembled only to classify authored links outside the active scope.
    pub fn contains_record(&self, family: &str, id: &str) -> bool {
        self.canonical_id(family, id).is_some()
    }

    /// Raw authored layers for one exact record in application order. This is
    /// audit evidence only: no parent/default resolution or source-path
    /// classification changes the effective value compiler.
    pub fn layer_provenance(&self, family: &str, id: &str) -> Vec<CatalogLayerProvenance> {
        let Some(canonical) = self.canonical_id(family, id) else {
            return Vec::new();
        };
        let Some(layers) = self
            .families
            .get(family.to_ascii_lowercase().as_str())
            .and_then(|catalog| catalog.get(canonical.as_ref()))
        else {
            return Vec::new();
        };
        let sources = self
            .layer_sources
            .get(family.to_ascii_lowercase().as_str())
            .and_then(|catalog| catalog.get(canonical.as_ref()));
        layers
            .iter()
            .enumerate()
            .map(|(index, layer)| CatalogLayerProvenance {
                class: layer.class.clone(),
                id: layer.id.clone(),
                source_path: sources
                    .and_then(|sources| sources.get(index))
                    .cloned()
                    .flatten(),
                authored_node_count: layer.nodes.len(),
                authored_removal_node_count: layer
                    .nodes
                    .iter()
                    .filter(|node| node.attribute("removed") == Some("1"))
                    .count(),
            })
            .collect()
    }

    /// Return every supported gameplay family that contains this exact id.
    /// Cross-family id reuse is legal in retail catalogs, so callers must not
    /// infer the requested family from the id text.
    pub fn families_containing_id(&self, id: &str) -> Vec<Arc<str>> {
        let mut families = self
            .families
            .keys()
            .filter(|family| self.contains_record(family, id))
            .cloned()
            .collect::<Vec<_>>();
        families.sort_unstable();
        families
    }

    /// Exact corpus of constants explicitly marked by retail GameData with
    /// `evaluateAsExpression="1"`. Non-numeric actor/string constants are not
    /// selected through name or value-shape heuristics.
    pub fn numeric_expression_definitions(&self) -> Vec<CatalogNumericExpressionDefinition> {
        let mut expressions = self
            .constants
            .values()
            .filter_map(|layers| layers.last())
            .filter(|layer| layer.evaluate_as_expression)
            .map(|layer| CatalogNumericExpressionDefinition {
                id: layer.id.clone(),
                authored_value: layer.value.clone(),
                resolved_value: self.number(layer.value.as_ref()),
            })
            .collect::<Vec<_>>();
        expressions.sort_unstable_by(|left, right| left.id.cmp(&right.id));
        expressions
    }

    pub fn resolve(&self, family: &str, id: &str) -> Option<ResolvedGameplayRecord> {
        let canonical = self.canonical_id(family, id)?;
        let layers = self
            .families
            .get(family.to_ascii_lowercase().as_str())?
            .get(canonical.as_ref())?;
        let tokens = record_template_tokens(canonical.as_ref(), layers);
        self.resolve_inner(
            family,
            canonical.as_ref(),
            &mut HashSet::new(),
            &tokens,
            true,
        )
    }

    pub fn effect(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve(FAMILY_EFFECT, id)
    }

    pub fn ability(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve(FAMILY_ABILITY, id)
    }

    pub fn unit(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve(FAMILY_UNIT, id)
    }

    pub fn behavior(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve("behavior", id)
    }

    pub fn validator(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve("validator", id)
    }

    pub fn mover(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve("mover", id)
    }

    pub fn kinetic(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve("kinetic", id)
    }

    pub fn accumulator(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve("accumulator", id)
    }

    pub fn target_sort(&self, id: &str) -> Option<ResolvedGameplayRecord> {
        self.resolve("target-sort", id)
    }

    /// Reports authored parent links which cannot be resolved inside the
    /// active retail catalog layer, including exact cycle chains. Resolution
    /// intentionally remains available for a record with a missing parent so
    /// audit tooling can distinguish the authored child from the lost base.
    pub fn parent_chain_issues(&self, family: &str, id: &str) -> Vec<Arc<str>> {
        let Some(mut current) = self.canonical_id(family, id) else {
            return Vec::new();
        };
        let mut chain = Vec::<Arc<str>>::new();
        let mut seen = HashSet::<Arc<str>>::new();
        loop {
            if !seen.insert(current.clone()) {
                chain.push(current.clone());
                return vec![Arc::from(format!(
                    "cycle:{}",
                    chain
                        .iter()
                        .map(AsRef::as_ref)
                        .collect::<Vec<&str>>()
                        .join("->")
                ))];
            }
            chain.push(current.clone());
            let Some(layers) = self
                .families
                .get(family.to_ascii_lowercase().as_str())
                .and_then(|records| records.get(current.as_ref()))
            else {
                return vec![Arc::from(format!("missing-record:{current}"))];
            };
            let Some(parent) = layers
                .iter()
                .rev()
                .find_map(|record| record.parent.as_ref())
            else {
                return Vec::new();
            };
            let Some(parent_canonical) = self.canonical_id(family, parent) else {
                return vec![Arc::from(format!("{current}->{parent}"))];
            };
            current = parent_canonical;
        }
    }

    /// Resolve the numeric base value addressed by HotS runtime catalog
    /// references such as `Effect,Foo,Amount` or `Abil,Bar,Range`.
    /// Runtime player/catalog effects keep their own scoped overrides, while
    /// this method supplies the inherited retail value they modify.
    pub fn catalog_reference_number(&self, reference: &str) -> Option<f32> {
        self.catalog_reference_number_resolution(reference).value()
    }

    pub fn catalog_reference_number_resolution(
        &self,
        reference: &str,
    ) -> CatalogReferenceNumberResolution {
        let mut parts = reference.splitn(3, ',');
        let Some(family) = parts
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return CatalogReferenceNumberResolution::MalformedReference;
        };
        let Some(id) = parts
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return CatalogReferenceNumberResolution::MalformedReference;
        };
        let Some(path) = parts
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return CatalogReferenceNumberResolution::MalformedReference;
        };
        let family = match family.to_ascii_lowercase().as_str() {
            "hero" => FAMILY_HERO,
            "button" => FAMILY_BUTTON,
            "talent" => FAMILY_TALENT,
            "abil" | "ability" => FAMILY_ABILITY,
            "effect" => FAMILY_EFFECT,
            "behavior" => "behavior",
            "validator" => "validator",
            "weapon" => "weapon",
            "mover" => "mover",
            "unit" => FAMILY_UNIT,
            "accumulator" => "accumulator",
            "requirement" => "requirement",
            "targetsort" | "target-sort" => "target-sort",
            "upgrade" => "upgrade",
            _ => return CatalogReferenceNumberResolution::UnsupportedFamily,
        };
        let Some(record) = self.resolve(family, id) else {
            return CatalogReferenceNumberResolution::MissingRecord;
        };
        let Some(authored) = record
            .scalar_at_catalog_reference_path(path, "value")
            .or_else(|| record.scalar_at_catalog_reference_path(path, "Value"))
        else {
            if let Some(value) =
                retail_engine_implicit_numeric_default(family, record.class.as_ref(), path)
            {
                return CatalogReferenceNumberResolution::ResolvedEngineDefault(value);
            }
            return CatalogReferenceNumberResolution::MissingAuthoredValue;
        };
        self.number(authored)
            .map(CatalogReferenceNumberResolution::Resolved)
            .unwrap_or(CatalogReferenceNumberResolution::NonNumericAuthoredValue)
    }

    pub fn unit_definition(&self, unit_id: &str) -> Option<UnitGameplayDefinition> {
        let unit = self.unit(unit_id)?;
        let flags = active_index_values(&unit, "FlagArray");
        // Retail missile CUnits inherit Radius/SeparationRadius from the
        // authored MISSILE parent, but intentionally leave ordinary unit
        // Speed/Acceleration/Sight at their zero-valued engine state. Their
        // motion comes from CMover. Requiring hero locomotion fields here made
        // every missile archetype disappear before a mover could launch it.
        let mover_driven_missile = flags
            .iter()
            .any(|flag| flag.eq_ignore_ascii_case("Missile"));
        let runtime_number = |path: &str| {
            self.record_number(&unit, path)
                .or_else(|| mover_driven_missile.then_some(0.0))
        };
        Some(UnitGameplayDefinition {
            unit_id: unit.id.clone(),
            mover_id: unit
                .scalar("Mover", "value")
                .filter(|value| !value.is_empty())
                .map(Arc::from),
            radius: self.record_number(&unit, "Radius")?,
            separation_radius: self.record_number(&unit, "SeparationRadius")?,
            speed: runtime_number("Speed")?,
            acceleration: runtime_number("Acceleration")?,
            sight: runtime_number("Sight")?,
            vitals: self.unit_vitals(&unit).into(),
            ability_ids: ordered_record_links(&unit, "AbilArray", &["Link", "value"]).into(),
            behavior_ids: ordered_record_links(&unit, "BehaviorArray", &["Link", "value"]).into(),
            weapon_ids: ordered_record_links(&unit, "WeaponArray", &["Link", "value"]).into(),
            attributes: active_index_values(&unit, "Attributes").into(),
            flags: flags.into(),
        })
    }

    pub fn weapon_definition(&self, weapon_id: &str) -> Option<WeaponGameplayDefinition> {
        let weapon = self.resolve("weapon", weapon_id)?;
        if !weapon.class.eq_ignore_ascii_case("CWeaponLegacy") {
            return None;
        }
        let text = |field| non_empty_scalar(&weapon, field, "value");
        let number = |field| self.record_number(&weapon, field);
        Some(WeaponGameplayDefinition {
            weapon_id: weapon.id.clone(),
            effect_id: text("Effect"),
            display_effect_id: text("DisplayEffect"),
            target_filters: text("TargetFilters"),
            scan_validator_ids: ordered_record_links(&weapon, "ScanValidationArray", &["value"]).into(),
            options: active_index_values(&weapon, "Options").into(),
            legacy_options: active_index_values(&weapon, "LegacyOptions").into(),
            allowed_movement: text("AllowedMovement"),
            range: number("Range"),
            range_slop: number("RangeSlop"),
            min_scan_range: number("MinScanRange"),
            arc: number("Arc"),
            arc_slop: number("ArcSlop"),
            period: number("Period"),
            damage_point: number("DamagePoint"),
            backswing: number("Backswing"),
            preswing_before_attack: number("PreswingBeforeAttack"),
            preswing_between_attacks: number("PreswingBetweenAttacks"),
            uninterruptible_delay: number("UninterruptibleDelay"),
            uninterruptible_duration: number("UninterruptibleDuration"),
            random_delay_min: number("RandomDelayMin"),
            random_delay_max: number("RandomDelayMax"),
        })
    }

    pub fn kinetic_definition(&self, kinetic_id: &str) -> Option<KineticGameplayDefinition> {
        let kinetic = self.kinetic(kinetic_id)?;
        let location = |path: &str, default: &str| KineticLocationGameplayDefinition {
            effect_id: kinetic
                .scalar(path, "Effect")
                .filter(|value| !value.is_empty())
                .map(Arc::from),
            value: Arc::from(
                kinetic
                    .scalar(path, "Value")
                    .or_else(|| kinetic.scalar(path, "value"))
                    .filter(|value| !value.is_empty())
                    .unwrap_or(default),
            ),
        };
        let operation = if kinetic.class.eq_ignore_ascii_case("CKineticFollow") {
            KineticOperationGameplayDefinition::Follow {
                where_location: location("Where", "Unknown"),
                follow: Arc::from(kinetic.scalar("Follow", "value").unwrap_or("Position")),
            }
        } else if kinetic.class.eq_ignore_ascii_case("CKineticRotate") {
            KineticOperationGameplayDefinition::Rotate {
                around: location("Around", "Unknown"),
                yaw: self.record_number(&kinetic, "Yaw")?,
            }
        } else if kinetic.class.eq_ignore_ascii_case("CKineticDistance") {
            KineticOperationGameplayDefinition::Distance {
                away_from: location("DistanceAwayFrom", "Unknown"),
                distance: self.record_number(&kinetic, "Distance")?,
            }
        } else if kinetic.class.eq_ignore_ascii_case("CKineticTranslate") {
            KineticOperationGameplayDefinition::Translate {
                x_offset: self.record_number(&kinetic, "XOffset").unwrap_or(0.0),
                y_offset: self.record_number(&kinetic, "YOffset").unwrap_or(0.0),
                z_offset: self.record_number(&kinetic, "ZOffset").unwrap_or(0.0),
                apply_as_velocity: self
                    .record_number(&kinetic, "ApplyAsVelocity")
                    .is_some_and(|value| value != 0.0),
            }
        } else if kinetic.class.eq_ignore_ascii_case("CKineticSet") {
            KineticOperationGameplayDefinition::Set {
                kinetic_ids: ordered_record_links(&kinetic, "KineticArray", &["value", "Link"])
                    .into(),
            }
        } else if kinetic.class.eq_ignore_ascii_case("CKineticSequence") {
            KineticOperationGameplayDefinition::Sequence {
                kinetic_ids: ordered_record_links(&kinetic, "KineticArray", &["value", "Link"])
                    .into(),
            }
        } else {
            KineticOperationGameplayDefinition::Unsupported
        };
        Some(KineticGameplayDefinition {
            kinetic_id: kinetic.id.clone(),
            catalog_class: kinetic.class.clone(),
            cycles: self.record_number(&kinetic, "Cycles"),
            duration: self.record_number(&kinetic, "Duration"),
            validator_ids: ordered_record_links(&kinetic, "ValidatorArray", &["value", "Link"])
                .into(),
            operation,
        })
    }

    pub fn ability_produced_unit_ids(&self, ability_id: &str) -> Arc<[Arc<str>]> {
        let Some(ability) = self.ability(ability_id) else {
            return Arc::from(Vec::<Arc<str>>::new());
        };
        Arc::from(ordered_record_links(
            &ability,
            "ProducedUnitArray",
            &["value", "Unit"],
        ))
    }

    pub fn arm_magazine_definition(
        &self,
        ability_id: &str,
    ) -> Option<ArmMagazineGameplayDefinition> {
        let ability = self.ability(ability_id)?;
        if !ability.class.eq_ignore_ascii_case("CAbilArmMagazine") {
            return None;
        }
        let ammo_unit_ids = effective_indexed_attribute_values(&ability, "InfoArray", "Unit");
        let launch_effect_id =
            effective_named_index_attribute(&ability, "EffectArray", "Launch", "value")
                .filter(|value| !value.is_empty());
        let maximum_count = self
            .record_number(&ability, "MaxCount")
            .map(|value| value.max(0.0).round().clamp(0.0, u32::MAX as f32) as u32);
        Some(ArmMagazineGameplayDefinition {
            ability_id: ability.id.clone(),
            ammo_unit_ids: ammo_unit_ids.into(),
            launch_effect_id,
            maximum_count,
        })
    }

    pub fn behavior_definition(&self, behavior_id: &str) -> Option<BehaviorGameplayDefinition> {
        let behavior = self.behavior(behavior_id)?;
        Some(BehaviorGameplayDefinition {
            behavior_id: behavior.id.clone(),
            catalog_class: behavior.class.clone(),
            duration: self.record_number(&behavior, "Duration"),
            period: self.record_number(&behavior, "Period"),
            periodic_effect_id: non_empty_scalar(&behavior, "PeriodicEffect", "value"),
            expire_effect_id: non_empty_scalar(&behavior, "ExpireEffect", "value"),
            initial_effect_id: non_empty_scalar(&behavior, "InitialEffect", "value"),
            final_effect_id: non_empty_scalar(&behavior, "FinalEffect", "value"),
            cancel_effect_id: non_empty_scalar(&behavior, "CancelEffect", "value"),
            enable_effect_id: non_empty_scalar(&behavior, "EnableEffect", "value"),
            disable_effect_id: non_empty_scalar(&behavior, "DisableEffect", "value"),
            remove_validator_ids: ordered_record_links(
                &behavior,
                "RemoveValidatorArray",
                &["value", "Link"],
            )
            .into(),
            disable_validator_ids: ordered_record_links(
                &behavior,
                "DisableValidatorArray",
                &["value", "Link"],
            )
            .into(),
            state_flags: active_index_values(&behavior, "Modification.StateFlags").into(),
            acceleration_bonus: self.record_number(&behavior, "Modification.AccelerationBonus"),
            move_speed_bonus: self.record_number(&behavior, "Modification.MoveSpeedBonus"),
            move_speed_factor: self
                .record_number(&behavior, "Modification.UnifiedMoveSpeedFactor"),
            move_speed_minimum: self.record_number(&behavior, "Modification.MoveSpeedMinimum"),
            move_speed_maximum: self.record_number(&behavior, "Modification.MoveSpeedMaximum"),
            vital_regeneration: effective_array(
                behavior.indexed_nodes_at("Modification.VitalRegenArray"),
                |node| node.attribute("index"),
            )
            .into_iter()
            .filter_map(|(_, node)| {
                let vital = node.attribute("index")?;
                let amount = self.number(node.attribute("value")?)?;
                Some((Arc::from(vital), amount))
            })
            .collect::<Vec<_>>()
            .into(),
            disable_abilities: active_index_flag(
                &behavior,
                "Modification.ModifyFlags",
                "DisableAbils",
            ),
            ability_link_enable_ids: ordered_record_links(
                &behavior,
                "Modification.AbilLinkEnableArray",
                &["value", "Link"],
            )
            .into(),
            ability_link_disable_ids: ordered_record_links(
                &behavior,
                "Modification.AbilLinkDisableArray",
                &["value", "Link"],
            )
            .into(),
            ability_class_enable_ids: active_index_values(
                &behavior,
                "Modification.AbilClassEnableArray",
            )
            .into(),
            ability_class_disable_ids: active_index_values(
                &behavior,
                "Modification.AbilClassDisableArray",
            )
            .into(),
            max_stack_count: self
                .record_number(&behavior, "MaxStackCount")
                .map(|value| value.max(1.0).round() as u32)
                .unwrap_or(1),
            refresh_stack: active_index_flag(&behavior, "BuffFlags", "RefreshStack"),
            permanent: active_index_flag(&behavior, "BehaviorFlags", "Permanent"),
            token_initial: self
                .record_number(&behavior, "Init")
                .map(|value| value.round() as i32),
            token_minimum: self
                .record_number(&behavior, "Min")
                .map(|value| value.round() as i32),
            token_maximum: self
                .record_number(&behavior, "Max")
                .map(|value| value.round() as i32),
        })
    }

    /// Compile the exact CRequirement Show/Use roots referenced by a command.
    /// Requirement nodes share one catalog family but form their own numeric
    /// expression graph; keeping authored operands intact lets the runtime
    /// evaluate command-card alternatives without deriving state from ids.
    pub fn command_requirement_definition(
        &self,
        requirement_id: &str,
    ) -> Option<CommandRequirementGameplayDefinition> {
        let requirement = self.resolve("requirement", requirement_id)?;
        let roots = effective_array(requirement.indexed_nodes_at("NodeArray"), |node| {
            node.attribute("index")
        });
        let root = |kind: &str| {
            roots
                .iter()
                .find(|(_, node)| {
                    node.attribute("index")
                        .is_some_and(|index| index.eq_ignore_ascii_case(kind))
                })
                .and_then(|(_, node)| node.attribute("Link"))
                .filter(|value| !value.is_empty())
                .map(Arc::<str>::from)
        };
        let show_root_id: Option<Arc<str>> = root("Show");
        let use_root_id: Option<Arc<str>> = root("Use");
        let mut pending = show_root_id
            .iter()
            .chain(use_root_id.iter())
            .cloned()
            .collect::<Vec<_>>();
        let mut visited = HashSet::<Arc<str>>::new();
        let mut nodes = Vec::new();
        while let Some(node_id) = pending.pop() {
            if !visited.insert(Arc::from(node_id.to_ascii_lowercase())) {
                continue;
            }
            let Some(node) = self.resolve("requirement", &node_id) else {
                continue;
            };
            let operands = ordered_record_links(&node, "OperandArray", &["value", "Link"]);
            for operand in operands.iter() {
                if self.number(operand).is_none() && self.contains_record("requirement", operand) {
                    pending.push(operand.clone());
                }
            }
            nodes.push(RequirementNodeGameplayDefinition {
                node_id: node.id.clone(),
                catalog_class: node.class.clone(),
                operands: operands.into(),
                count_link: node
                    .scalar("Count", "Link")
                    .or_else(|| node.scalar("Count", "value"))
                    .filter(|value| !value.is_empty())
                    .map(Arc::from),
                count_state: node
                    .scalar("Count", "State")
                    .filter(|value| !value.is_empty())
                    .map(Arc::from),
                constant_value: self.record_number(&node, "Value"),
            });
        }
        Some(CommandRequirementGameplayDefinition {
            requirement_id: requirement.id,
            show_root_id,
            use_root_id,
            nodes: nodes.into(),
        })
    }

    pub fn mover_definition(&self, mover_id: &str) -> Option<MoverGameplayDefinition> {
        let mover = self.mover(mover_id)?;
        let motion_phases = mover
            .effective_numeric_array_node_layers_at("MotionPhases")
            .into_iter()
            // Authenticated Base97771 constructs exactly five 0x13c phase
            // slots in CMoverMissile's payload initializer (RVA 0x62a0e0).
            .take(5)
            .filter(|layers| !layers.is_empty())
            .map(|layers| {
                let scalar = |member: &str| {
                    mover.numeric_array_member_scalar("MotionPhases", &layers, member, "value")
                };
                let number = |member: &str| scalar(member).and_then(|value| self.number(value));
                let numbers = |member: &str| {
                    scalar(member)
                        .into_iter()
                        .flat_map(|value| value.split(','))
                        .filter_map(|value| self.number(value.trim()))
                        .collect::<Vec<_>>()
                };
                let flight_time = numbers("FlightTime");
                let outro = numbers("Outro");
                let outro_altitude = numbers("OutroAltitude");
                let throw_vector = numbers("ThrowVector");
                let indexed_numbers = |member: &str| {
                    mover
                        .numeric_array_member_indexed_values(
                            "MotionPhases",
                            &layers,
                            member,
                            "value",
                        )
                        .into_iter()
                        .filter_map(|(index, value)| {
                            self.number(value)
                                .map(|value| MoverIndexedValueGameplayDefinition { index, value })
                        })
                        .collect::<Vec<_>>()
                };
                MoverMotionPhaseGameplayDefinition {
                    driver: scalar("Driver")
                        .filter(|value| !value.is_empty())
                        .map(Arc::from),
                    speed: number("Speed"),
                    minimum_speed: number("MinSpeed"),
                    maximum_speed: number("MaxSpeed"),
                    acceleration: number("Acceleration"),
                    gravity: number("Gravity"),
                    clearance: number("Clearance"),
                    flight_time: flight_time.into(),
                    outro: outro.into(),
                    outro_altitude: outro_altitude.into(),
                    throw_vector: throw_vector.into(),
                    blend_type: scalar("BlendType")
                        .filter(|value| !value.is_empty())
                        .map(Arc::from),
                    adaptable_parabola_clearance: number("AdaptableParabolaClearance"),
                    adaptable_parabola_is_upright: scalar("AdaptableParabolaIsUpright")
                        .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false")),
                    adaptable_parabola_distances: indexed_numbers("AdaptableParabolaDistances")
                        .into(),
                    adaptable_parabola_accelerations: indexed_numbers("AdaptableParabolaAccels")
                        .into(),
                    check_mesh_collision: scalar("CheckMeshCollision")
                        .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false")),
                }
            })
            .collect::<Vec<_>>();
        let first_phase = motion_phases.first();
        Some(MoverGameplayDefinition {
            mover_id: mover.id.clone(),
            speed: first_phase.and_then(|phase| phase.speed),
            minimum_speed: first_phase.and_then(|phase| phase.minimum_speed),
            maximum_speed: first_phase.and_then(|phase| phase.maximum_speed),
            acceleration: first_phase.and_then(|phase| phase.acceleration),
            flight_time: first_phase.and_then(|phase| phase.flight_time.first().copied()),
            check_mesh_collision: motion_phases.iter().any(|phase| phase.check_mesh_collision),
            motion_phases: motion_phases.into(),
        })
    }

    /// Evaluates the numeric subset used by retail GameData. Gameplay values
    /// are commonly stored as `$Constant` links or prefix expressions rather
    /// than literals; dropping those expressions silently turns hero health,
    /// damage, radii and summon lifetimes into missing data.
    pub fn number(&self, value: &str) -> Option<f32> {
        self.number_inner(value, &mut HashSet::new())
    }

    pub fn hero_definition(
        &self,
        hero_id: &str,
        fallback_unit_id: &str,
    ) -> Option<HeroGameplayDefinition> {
        let hero = self.resolve(FAMILY_HERO, hero_id)?;
        let unit_id = hero
            .scalar("Unit", "value")
            .filter(|value| !value.is_empty())
            .unwrap_or(fallback_unit_id);
        let unit = self.resolve(FAMILY_UNIT, unit_id);

        let hero_abilities = effective_array(hero.indexed_nodes_at("HeroAbilArray"), |node| {
            node.attribute("Button")
                .or_else(|| node.attribute("Abil"))
                .or_else(|| node.attribute("index"))
        });
        let layout_buttons = unit
            .as_ref()
            .map(|unit| {
                unit.indexed_nodes_at("CardLayouts.LayoutButtons")
                    .filter(|(_, node)| node.attribute("removed") != Some("1"))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let mut abilities = Vec::new();
        for (_, hero_ability) in hero_abilities {
            let button_id = hero_ability.attribute("Button").unwrap_or_default();
            let authored_ability = hero_ability.attribute("Abil").unwrap_or_default();
            let layout = layout_buttons
                .iter()
                .find(|(_, layout)| {
                    layout
                        .attribute("AbilCmd")
                        .is_some_and(|value| value.split(',').next() == Some(authored_ability))
                })
                .or_else(|| {
                    layout_buttons
                        .iter()
                        .find(|(_, layout)| layout.attribute("Face") == Some(button_id))
                });
            let ability_command = layout
                .and_then(|(_, layout)| layout.attribute("AbilCmd"))
                .unwrap_or(authored_ability);
            let mut command_parts = ability_command.split(',');
            let ability_id = command_parts.next().unwrap_or(authored_ability).trim();
            if ability_id.is_empty() {
                continue;
            }
            let command = command_parts.next().unwrap_or("Execute").trim();
            let button_id = if button_id.is_empty() {
                layout.and_then(|(_, layout)| layout.attribute("Face")).unwrap_or_default()
            } else {
                button_id
            };
            let slot = layout
                .and_then(|(_, layout)| layout.attribute("Slot"))
                .unwrap_or_default();
            if let Some(definition) =
                self.hero_ability_definition(ability_id, command, button_id, slot)
            {
                abilities.push(definition);
            }
        }

        // A retail command card may contain several AbilCmd records with the
        // same Face/Slot.  They are alternatives selected by the effective
        // command ShowValidator, not duplicate UI buttons.  Preserve every
        // authored alternative so the runtime can perform that selection.
        let hero_button_ids = abilities
            .iter()
            .map(|ability| ability.button_id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        let primary_ability_ids = abilities
            .iter()
            .map(|ability| ability.ability_id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        for (_, layout) in &layout_buttons {
            let Some(button_id) = layout.attribute("Face") else {
                continue;
            };
            let Some(ability_command) = layout.attribute("AbilCmd") else {
                continue;
            };
            let mut command_parts = ability_command.split(',');
            let ability_id = command_parts.next().unwrap_or_default().trim();
            let command = command_parts.next().unwrap_or("Execute").trim();
            let slot = layout.attribute("Slot").unwrap_or_default();
            let is_parented_alternative = self
                .resolve(FAMILY_ABILITY, ability_id)
                .and_then(|record| non_empty_scalar(&record, "ParentAbil", "value"))
                .is_some_and(|parent| primary_ability_ids.contains(&parent.to_ascii_lowercase()));
            if !hero_button_ids.contains(&button_id.to_ascii_lowercase())
                && !is_parented_alternative
            {
                continue;
            }
            if ability_id.is_empty()
                || abilities.iter().any(|ability| {
                    ability.ability_id.eq_ignore_ascii_case(ability_id)
                        && ability.command.eq_ignore_ascii_case(command)
                })
            {
                continue;
            }
            if let Some(definition) =
                self.hero_ability_definition(ability_id, command, button_id, slot)
            {
                abilities.push(definition);
            }
        }
        // Toggle abilities normally occupy one command-card slot. Their Off
        // face is authored only in CAbilBehavior.CmdButtonArray rather than as
        // a second LayoutButtons entry, so expand both commands from the
        // effective ability record itself.
        let toggle_seeds = abilities
            .iter()
            .filter(|ability| ability.toggle)
            .cloned()
            .collect::<Vec<_>>();
        for seed in toggle_seeds {
            let Some(record) = self.resolve(FAMILY_ABILITY, &seed.ability_id) else {
                continue;
            };
            for (_, command_node) in
                effective_array(record.indexed_nodes_at("CmdButtonArray"), |node| {
                    node.attribute("index")
                })
            {
                let Some(command) = command_node.attribute("index") else {
                    continue;
                };
                if !command.eq_ignore_ascii_case("On") && !command.eq_ignore_ascii_case("Off") {
                    continue;
                }
                if abilities.iter().any(|ability| {
                    ability.ability_id.eq_ignore_ascii_case(&seed.ability_id)
                        && ability.command.eq_ignore_ascii_case(command)
                }) {
                    continue;
                }
                let button_id = command_node
                    .attribute("DefaultButtonFace")
                    .filter(|value| !value.is_empty())
                    .unwrap_or(&seed.button_id);
                if let Some(definition) =
                    self.hero_ability_definition(&seed.ability_id, command, button_id, &seed.slot)
                {
                    abilities.push(definition);
                }
            }
        }
        abilities.sort_by_key(|ability| {
            layout_buttons
                .iter()
                .position(|(_, layout)| {
                    layout.attribute("AbilCmd").is_some_and(|value| {
                        let mut parts = value.split(',');
                        parts.next().is_some_and(|ability_id| {
                            ability_id.trim().eq_ignore_ascii_case(&ability.ability_id)
                        }) && parts
                            .next()
                            .unwrap_or("Execute")
                            .trim()
                            .eq_ignore_ascii_case(&ability.command)
                    })
                })
                .unwrap_or(usize::MAX)
        });

        let talents = effective_array(hero.indexed_nodes_at("TalentTreeArray"), |node| {
            node.attribute("Talent").or_else(|| node.attribute("index"))
        })
        .into_iter()
        .filter_map(|(node_index, node)| {
            let prerequisite_talent_id = hero
                .nodes
                .iter()
                .find(|child| {
                    child.parent == Some(node_index as u32)
                        && child
                            .path
                            .eq_ignore_ascii_case("TalentTreeArray.PrerequisiteTalentArray")
                        && child.attribute("removed") != Some("1")
                })
                .and_then(|child| child.attribute("value"))
                .map(Arc::from);
            let talent_id = node.attribute("Talent")?;
            let talent = self.resolve(FAMILY_TALENT, talent_id);
            let behavior_ids = talent
                .as_ref()
                .map(|talent| {
                    ordered_record_links(talent, "RankArray.BehaviorArray", &["value", "Link"])
                })
                .unwrap_or_default();
            let ability_modifications = talent
                .as_ref()
                .map(|talent| self.talent_ability_modifications(talent))
                .unwrap_or_default();
            Some(HeroTalentGameplayDefinition {
                talent_id: Arc::from(talent_id),
                tier: node.attribute("Tier")?.parse().ok()?,
                column: node.attribute("Column")?.parse().ok()?,
                button_id: node.attribute("Button").map(Arc::from),
                icon_path: node.attribute("Button")
                    .or_else(|| talent.as_ref().and_then(|talent| talent.scalar("Face", "value")))
                    .and_then(|id| self.resolve(FAMILY_BUTTON, id))
                    .and_then(|button| button.scalar("Icon", "value").map(Arc::from)),
                face_id: talent
                    .as_ref()
                    .and_then(|talent| talent.scalar("Face", "value"))
                    .map(Arc::from),
                ability_id: talent
                    .as_ref()
                    .and_then(|talent| talent.scalar("Abil", "value"))
                    .map(Arc::from),
                active: talent.as_ref().is_some_and(|talent| {
                    talent
                        .scalar("Active", "value")
                        .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
                }),
                prerequisite_talent_id,
                behavior_ids: behavior_ids.into(),
                ability_modifications: ability_modifications.into(),
            })
        })
        .collect::<Vec<_>>();

        // CTalent.Active commands are not required to be present in
        // CHero.HeroAbilArray. Retail commonly injects them through a selected
        // CBehaviorAbility (for example Deathwing Bellowing Roar and
        // Elementium Plating). Compile those exact command records into the
        // same runtime ability table and gate them by their authored talent.
        let mut active_slot = 0_u8;
        for talent in talents.iter().filter(|talent| talent.active) {
            let Some(ability_id) = talent.ability_id.as_deref() else {
                continue;
            };
            if abilities
                .iter()
                .any(|ability| ability.ability_id.eq_ignore_ascii_case(ability_id))
            {
                continue;
            }
            let layout = layout_buttons.iter().find(|(_, layout)| {
                layout.attribute("AbilCmd").is_some_and(|command| {
                    command
                        .split(',')
                        .next()
                        .is_some_and(|id| id.trim().eq_ignore_ascii_case(ability_id))
                })
            });
            let behavior_button = talent.behavior_ids.iter().find_map(|behavior_id| {
                let behavior = self.behavior(behavior_id)?;
                let button = behavior
                    .nodes_at("Buttons")
                    .find(|node| {
                        node.attribute("AbilCmd").is_some_and(|command| {
                            command
                                .split(',')
                                .next()
                                .is_some_and(|id| id.trim().eq_ignore_ascii_case(ability_id))
                        })
                    })
                    .cloned();
                button
            });
            let ability = self.ability(ability_id);
            let command_text = layout
                .and_then(|(_, node)| node.attribute("AbilCmd"))
                .or_else(|| {
                    behavior_button
                        .as_ref()
                        .and_then(|node| node.attribute("AbilCmd"))
                })
                .unwrap_or(ability_id);
            let mut command_parts = command_text.split(',');
            let resolved_ability_id = command_parts.next().unwrap_or(ability_id).trim();
            let command = command_parts.next().unwrap_or("Execute").trim();
            let default_button_face = ability.as_ref().and_then(|ability| {
                effective_array(ability.indexed_nodes_at("CmdButtonArray"), |node| {
                    node.attribute("index")
                })
                .into_iter()
                .find(|(_, node)| {
                    node.attribute("index")
                        .is_some_and(|index| index.eq_ignore_ascii_case(command))
                })
                .and_then(|(_, node)| node.attribute("DefaultButtonFace").map(Arc::<str>::from))
            });
            let button_id = layout
                .and_then(|(_, node)| node.attribute("Face"))
                .or_else(|| {
                    behavior_button
                        .as_ref()
                        .and_then(|node| node.attribute("Face"))
                })
                .or_else(|| talent.face_id.as_deref())
                .or(default_button_face.as_deref());
            let Some(button_id) = button_id.filter(|button| !button.is_empty()) else {
                continue;
            };
            let slot = layout
                .and_then(|(_, node)| node.attribute("Slot"))
                .filter(|slot| !slot.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    // `CTalent.Active` does not imply a heroic slot: retail
                    // uses it for ordinary numbered actives at every talent
                    // tier (DeathwingBellowingRoar is one such tier-4 entry).
                    // Heroic placement is accepted only when the authored
                    // unit command card supplies `Slot="Heroic"` above.
                    active_slot = active_slot.saturating_add(1);
                    format!("Active{active_slot}")
                });
            if let Some(mut definition) =
                self.hero_ability_definition(resolved_ability_id, command, button_id, &slot)
            {
                definition.required_talent_id = Some(talent.talent_id.clone());
                abilities.push(definition);
            }
        }

        let vitals = unit
            .as_ref()
            .map(|unit| self.unit_vitals(unit))
            .unwrap_or_default();

        Some(HeroGameplayDefinition {
            hero_id: Arc::from(hero_id),
            unit_id: Arc::from(unit_id),
            abilities: abilities.into(),
            talents: talents.into(),
            vitals: vitals.into(),
            level_scaling: self.hero_level_scaling(&hero).into(),
        })
    }

    fn hero_level_scaling(&self, hero: &ResolvedGameplayRecord) -> Vec<HeroLevelScalingDefinition> {
        // Resolved records already carry effective inheritance and parent links.
        // Never flatten modifications from separate groups into the same slot.
        hero.effective_numeric_array_node_layers_at("LevelScalingArray")
            .into_iter().enumerate().filter(|(_, layers)| !layers.is_empty())
            .map(|(group_slot, groups)| {
                let group_index = groups.last().unwrap().0;
                let mut slots: Vec<Vec<(usize, &CatalogNode)>> = Vec::new();
                for (index, node) in hero.indexed_nodes_at("LevelScalingArray.Modifications")
                    .filter(|(_, node)| node.parent.is_some_and(|parent|
                        groups.iter().any(|(index, _)| *index == parent as usize))) {
                    if let Some(slot) = node.attribute("index").and_then(|value| value.parse::<usize>().ok()) {
                        if slots.len() <= slot { slots.resize_with(slot + 1, Vec::new); }
                        if node.attribute("removed") == Some("1") { slots[slot].clear(); }
                        else { slots[slot].push((index, node)); }
                    } else if node.attribute("removed") != Some("1") {
                        slots.push(vec![(index, node)]);
                    }
                }
                let modifications = slots.into_iter().enumerate().filter(|(_, layers)| !layers.is_empty())
                    .map(|(slot, layers)| {
                        let index = layers.last().unwrap().0;
                        let field = |name: &str| {
                            hero.numeric_array_member_scalar("LevelScalingArray.Modifications", &layers, name, "value")
                        };
                        let flag = |name: &str| field(name).and_then(|value| match value {
                            "1" => Some(true), "0" => Some(false), _ => None,
                        });
                        HeroLevelModificationDefinition {
                            catalog_index: slot,
                            source_node: index,
                            catalog: field("Catalog").map(Arc::from),
                            entry: field("Entry").map(Arc::from),
                            field: field("Field").map(Arc::from),
                            authored_value: field("Value").map(Arc::from),
                            value: field("Value").and_then(|value| self.number(value)),
                            field_is_integer: flag("FieldIsInteger"),
                            affected_by_ability_power: flag("AffectedByAbilityPower"),
                            affected_by_overdrive: flag("AffectedByOverdrive"),
                        }
                    }).collect::<Vec<_>>();
                HeroLevelScalingDefinition {
                    catalog_index: group_slot,
                    source_node: group_index,
                    ability: hero.numeric_array_member_scalar("LevelScalingArray", &groups, "Ability", "value").map(Arc::from),
                    modifications: modifications.into(),
                }
            }).collect()
    }

    fn hero_ability_definition(
        &self,
        ability_id: &str,
        command: &str,
        button_id: &str,
        slot: &str,
    ) -> Option<HeroAbilityGameplayDefinition> {
        let ability = self.resolve(FAMILY_ABILITY, ability_id)?;
        let command_node = effective_array(ability.indexed_nodes_at("CmdButtonArray"), |node| {
            node.attribute("index")
        })
        .into_iter()
        .find(|(_, node)| {
            node.attribute("index")
                .is_some_and(|index| index.eq_ignore_ascii_case(command))
        })
        .map(|(_, node)| node);
        // CHero.HeroAbilArray may list an ability without a Button (e.g.
        // secondary commands). Use that command's authored default face;
        // never infer an icon filename from the hero or ability name.
        let button_id = if button_id.is_empty() {
            command_node.and_then(|node| node.attribute("DefaultButtonFace")).unwrap_or_default()
        } else {
            button_id
        };
        let command_cost_path = if command.eq_ignore_ascii_case("Off") {
            "OffCost"
        } else {
            "Cost"
        };
        let vital_cost_path = format!("{command_cost_path}.Vital");
        let charge_cost_path = format!("{command_cost_path}.Charge");
        let cooldown_cost_path = format!("{command_cost_path}.Cooldown");
        let costs = effective_array(ability.indexed_nodes_at(&vital_cost_path), |node| {
            node.attribute("index")
        })
        .into_iter()
        .filter_map(|(_, node)| {
            Some(VitalCostDefinition {
                vital: Arc::from(node.attribute("index")?),
                amount: self.number(node.attribute("value")?)?,
            })
        })
        .collect::<Vec<_>>();
        let lifecycle_costs = |path: &str| {
            effective_array(ability.indexed_nodes_at(path), |node| {
                node.attribute("index")
            })
            .into_iter()
            .filter_map(|(_, node)| {
                Some(VitalCostDefinition {
                    vital: Arc::from(node.attribute("index")?),
                    amount: self.number(node.attribute("value")?)?,
                })
            })
            .collect::<Vec<_>>()
        };
        let cancel_costs = lifecycle_costs("CancelCost.Vital");
        let interrupt_costs = lifecycle_costs("InterruptCost.Vital");
        let charge_count_max = structured_field_scalar(&ability, &charge_cost_path, "CountMax")
            .and_then(|value| self.number(value))
            .map(|value| value.max(0.0).round() as u32)
            .filter(|value| *value != 0);
        let charge = charge_count_max.map(|count_max| AbilityChargeDefinition {
            link: Arc::from(
                structured_field_scalar(&ability, &charge_cost_path, "Link")
                    .filter(|value| !value.is_empty())
                    .unwrap_or(ability_id),
            ),
            location: Arc::from(
                structured_field_scalar(&ability, &charge_cost_path, "Location")
                    .filter(|value| !value.is_empty())
                    .unwrap_or("Unit"),
            ),
            count_max,
            count_start: structured_field_scalar(&ability, &charge_cost_path, "CountStart")
                .and_then(|value| self.number(value))
                .map(|value| value.max(0.0).round() as u32)
                .unwrap_or(count_max)
                .min(count_max),
            count_use: structured_field_scalar(&ability, &charge_cost_path, "CountUse")
                .and_then(|value| self.number(value))
                .map(|value| value.max(0.0).round() as u32)
                .unwrap_or(1),
            hide_count: structured_field_scalar(&ability, &charge_cost_path, "HideCount")
                .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false")),
            time_use: structured_field_scalar(&ability, &charge_cost_path, "TimeUse")
                .and_then(|value| self.number(value))
                .unwrap_or(0.0)
                .max(0.0),
            restore_all_charges_on_cooldown: active_index_values(
                &ability,
                &format!("{command_cost_path}.Charge.Flags"),
            )
            .iter()
            .any(|flag| flag.eq_ignore_ascii_case("RestoreAllChargesOnCooldown")),
        });
        let button = self.resolve(FAMILY_BUTTON, button_id);
        Some(HeroAbilityGameplayDefinition {
            ability_id: Arc::from(ability_id),
            command: Arc::from(command),
            command_show_validator_id: command_node
                .and_then(|node| node.attribute("ShowValidator"))
                .filter(|value| !value.is_empty())
                .map(Arc::from),
            command_requirement_id: command_node
                .and_then(|node| node.attribute("Requirements"))
                .filter(|value| !value.is_empty())
                .map(Arc::from),
            required_talent_id: None,
            button_id: Arc::from(button_id),
            slot: Arc::from(slot),
            catalog_class: ability.class.clone(),
            behavior_ids: ordered_record_links(&ability, "BehaviorArray", &["value", "Link"])
                .into(),
            toggle: active_named_index_flag(&ability, "Flags", "Toggle"),
            toggled_on: active_named_index_flag(&ability, "Flags", "ToggledOn"),
            parent_ability_id: non_empty_scalar(&ability, "ParentAbil", "value"),
            icon_path: button
                .as_ref()
                .and_then(|button| button.scalar("Icon", "value"))
                .map(Arc::from),
            effect_id: non_empty_scalar(&ability, "Effect", "value"),
            cursor_effect_id: non_empty_scalar(&ability, "CursorEffect", "value"),
            prep_effect_id: non_empty_scalar(&ability, "PrepEffect", "value"),
            targeting_enter_effect_id: non_empty_scalar(&ability, "TargetingEnterEffect", "value"),
            targeting_exit_effect_id: non_empty_scalar(&ability, "TargetingExitEffect", "value"),
            prep_time: ability
                .scalar("PrepTime", "value")
                .and_then(|value| self.number(value)),
            cast_intro_time: ability
                .scalar("CastIntroTime", "value")
                .and_then(|value| self.number(value)),
            cast_outro_time: ability
                .scalar("CastOutroTime", "value")
                .and_then(|value| self.number(value)),
            finish_time: ability
                .scalar("FinishTime", "value")
                .and_then(|value| self.number(value)),
            targeting_mode: HeroAbilityTargetingMode::from_catalog_class(&ability.class),
            target_filters: ability.scalar("TargetFilters", "value").map(Arc::from),
            target_cursor_validator_ids: ordered_record_links(
                &ability,
                "TargetCursorValidators",
                &["value", "Link"],
            )
            .into(),
            validator_ids: ordered_record_links(&ability, "ValidatorArray", &["value", "Link"])
                .into(),
            range: ability
                .scalar("Range", "value")
                .and_then(|value| self.number(value)),
            minimum_range: ability
                .scalar("MinimumRange", "value")
                .and_then(|value| self.number(value)),
            range_slop: ability
                .scalar("RangeSlop", "value")
                .and_then(|value| self.number(value)),
            follow_range: ability
                .scalar("FollowRange", "value")
                .and_then(|value| self.number(value)),
            arc: ability
                .scalar("Arc", "value")
                .and_then(|value| self.number(value)),
            arc_slop: ability
                .scalar("ArcSlop", "value")
                .and_then(|value| self.number(value)),
            flags: active_index_values(&ability, "Flags").into(),
            cursor_range_flags: active_index_values(&ability, "CursorRangeFlags").into(),
            refund_stages: active_index_values(&ability, "RefundArray").into(),
            use_marker_stages: active_index_values(&ability, "UseMarkerArray").into(),
            pauseable_stages: active_index_values(&ability, "PauseableArray").into(),
            preemptable_stages: active_index_values(&ability, "PreemptableArray").into(),
            validated_stages: active_index_values(&ability, "ValidatedArray").into(),
            auto_queue_stages: active_index_values(&ability, "AutoQueueArray").into(),
            uninterruptible_stages: active_index_values(&ability, "UninterruptibleArray").into(),
            interrupt_stages: active_index_values(&ability, "InterruptArray").into(),
            cancelable_stages: active_index_values(&ability, "CancelableArray").into(),
            show_progress_stages: active_index_values(&ability, "ShowProgressArray").into(),
            authored_channel_stage: active_named_index_flag(&ability, "Flags", "Channeled")
                || [
                    "RefundArray",
                    "UseMarkerArray",
                    "PauseableArray",
                    "PreemptableArray",
                    "ValidatedArray",
                    "AutoQueueArray",
                    "UninterruptibleArray",
                    "InterruptArray",
                    "CancelableArray",
                    "ShowProgressArray",
                ]
                .iter()
                .any(|path| active_named_index_flag(&ability, path, "Channel")),
            refund_fraction_charge: ability
                .nodes_at("RefundFraction")
                .filter_map(|node| node.attribute("Charge"))
                .last()
                .map(Arc::from),
            refund_fraction_cooldown: ability
                .nodes_at("RefundFraction")
                .filter_map(|node| node.attribute("Cooldown"))
                .last()
                .map(Arc::from),
            cooldown: structured_field_scalar(&ability, &cooldown_cost_path, "TimeUse")
                .and_then(|value| self.number(value)),
            cooldown_link: Arc::from(
                structured_field_scalar(&ability, &cooldown_cost_path, "Link")
                    .filter(|value| !value.is_empty())
                    .unwrap_or(ability_id),
            ),
            cooldown_location: Arc::from(
                structured_field_scalar(&ability, &cooldown_cost_path, "Location")
                    .filter(|value| !value.is_empty())
                    .unwrap_or("Unit"),
            ),
            charge,
            costs: costs.into(),
            cancel_costs: cancel_costs.into(),
            interrupt_costs: interrupt_costs.into(),
        })
    }

    fn talent_ability_modifications(
        &self,
        talent: &ResolvedGameplayRecord,
    ) -> Vec<TalentAbilityModificationDefinition> {
        talent
            .indexed_nodes_at("AbilityModificationArray.Modifications")
            .filter(|(_, node)| node.attribute("removed") != Some("1"))
            .filter_map(|(parent, node)| {
                let value = |field: &str| {
                    node.attribute(field).or_else(|| {
                        talent.nodes.iter().rev().find_map(|child| {
                            (child.parent == Some(parent as u32)
                                && child.path.eq_ignore_ascii_case(&format!(
                                    "AbilityModificationArray.Modifications.{field}"
                                ))
                                && child.attribute("removed") != Some("1"))
                            .then(|| {
                                child
                                    .attribute("value")
                                    .or_else(|| child.attribute("Value"))
                            })
                            .flatten()
                        })
                    })
                };
                let entry = value("Entry")?;
                let modification_type = value("Type").unwrap_or("FlatModification");
                let field = value("Field").unwrap_or("");
                if field.is_empty() && !modification_type.eq_ignore_ascii_case("CatalogReplacement")
                {
                    return None;
                }
                let catalog = value("Catalog").map(Arc::<str>::from);
                let authored_value = value("Value").map(Arc::<str>::from);
                let string_replacement = value("StringReplacement").map(Arc::<str>::from);
                // Blizzard's SAbilityModification schema defaults an omitted
                // Catalog to Abil. Preserve an explicit catalog verbatim;
                // this is what lets talents modify Effect/Behavior data too.
                let reference = format!("{},{entry},{field}", catalog.as_deref().unwrap_or("Abil"));
                Some(TalentAbilityModificationDefinition {
                    modification_type: Arc::from(modification_type),
                    catalog,
                    entry: Arc::from(entry),
                    field: Arc::from(field),
                    value: authored_value
                        .as_deref()
                        .and_then(|authored| self.number(authored)),
                    authored_value,
                    string_replacement,
                    base_value: self.catalog_reference_number(&reference),
                })
            })
            .collect()
    }

    fn resolve_inner(
        &self,
        family: &str,
        id: &str,
        seen: &mut HashSet<(Arc<str>, Arc<str>)>,
        tokens: &HashMap<String, Arc<str>>,
        apply_class_defaults: bool,
    ) -> Option<ResolvedGameplayRecord> {
        let canonical = self.canonical_id(family, id)?;
        let seen_key = (Arc::from(family.to_ascii_lowercase()), canonical.clone());
        if !seen.insert(seen_key.clone()) {
            return None;
        }
        let layers = self
            .families
            .get(family.to_ascii_lowercase().as_str())?
            .get(canonical.as_ref())?;
        let layer_sources = self
            .layer_sources
            .get(family.to_ascii_lowercase().as_str())
            .and_then(|catalog| catalog.get(canonical.as_ref()));
        let mut nodes = Vec::new();
        let mut node_origins = Vec::new();
        let parent = layers
            .iter()
            .rev()
            .find_map(|record| record.parent.as_ref());

        // Anonymous `default=1` records are authored engine class defaults.
        // Apply the complete exact class chain once for the requested concrete
        // record, before every named-parent layer. Recursive parent resolution
        // deliberately omits defaults so a cross-class named parent cannot
        // replace or reorder the child's concrete default.
        if apply_class_defaults && !canonical.starts_with("__default__:") {
            let concrete_class = layers.last()?.class.as_ref();
            let default_classes = retail_gameplay_class_default_chain(concrete_class)?;
            for default_class in default_classes {
                let default_id = format!("__default__:{default_class}");
                let Some(default_canonical) = self.canonical_id(family, &default_id) else {
                    continue;
                };
                let Some(default_layers) = self
                    .families
                    .get(family.to_ascii_lowercase().as_str())
                    .and_then(|catalog| catalog.get(default_canonical.as_ref()))
                else {
                    continue;
                };
                let default_sources = self
                    .layer_sources
                    .get(family.to_ascii_lowercase().as_str())
                    .and_then(|catalog| catalog.get(default_canonical.as_ref()));
                for (layer_index, layer) in default_layers.iter().enumerate() {
                    append_rebased_nodes_with_tokens(
                        &mut nodes,
                        &mut node_origins,
                        layer.nodes.as_ref(),
                        None,
                        CatalogNodeOrigin {
                            kind: CatalogNodeOriginKind::ClassDefault,
                            class: layer.class.clone(),
                            id: layer.id.clone(),
                            source_path: default_sources
                                .and_then(|sources| sources.get(layer_index))
                                .cloned()
                                .flatten(),
                        },
                        tokens,
                    );
                }
            }
        }

        if let Some(parent) = parent {
            if let Some(parent) = self.resolve_inner(family, parent, seen, tokens, false) {
                append_rebased_nodes_with_tokens(
                    &mut nodes,
                    &mut node_origins,
                    parent.nodes.as_ref(),
                    Some(parent.node_origins.as_ref()),
                    CatalogNodeOrigin {
                        kind: CatalogNodeOriginKind::NamedRecord,
                        class: parent.class.clone(),
                        id: parent.id.clone(),
                        source_path: None,
                    },
                    tokens,
                );
            }
        }
        for (layer_index, layer) in layers.iter().enumerate() {
            append_rebased_nodes_with_tokens(
                &mut nodes,
                &mut node_origins,
                layer.nodes.as_ref(),
                None,
                CatalogNodeOrigin {
                    kind: if layer.id.starts_with("__default__:") {
                        CatalogNodeOriginKind::ClassDefault
                    } else {
                        CatalogNodeOriginKind::NamedRecord
                    },
                    class: layer.class.clone(),
                    id: layer.id.clone(),
                    source_path: layer_sources
                        .and_then(|sources| sources.get(layer_index))
                        .cloned()
                        .flatten(),
                },
                tokens,
            );
        }
        seen.remove(&seen_key);
        Some(ResolvedGameplayRecord {
            family: Arc::from(family),
            class: layers.last()?.class.clone(),
            id: canonical,
            nodes: nodes.into(),
            node_origins: node_origins.into(),
        })
    }

    fn canonical_id(&self, family: &str, id: &str) -> Option<Arc<str>> {
        let family = family.to_ascii_lowercase();
        let catalog = self.families.get(family.as_str())?;
        if let Some((canonical, _)) = catalog.get_key_value(id) {
            return Some(canonical.clone());
        }
        self.canonical_ids
            .get(family.as_str())?
            .get(id.to_ascii_lowercase().as_str())
            .filter(|canonical| catalog.contains_key(canonical.as_ref()))
            .cloned()
    }

    fn record_number(&self, record: &ResolvedGameplayRecord, path: &str) -> Option<f32> {
        record
            .scalar(path, "value")
            .and_then(|value| self.number(value))
    }

    fn unit_vitals(&self, unit: &ResolvedGameplayRecord) -> Vec<HeroVitalGameplayDefinition> {
        let mut vitals = Vec::new();
        for vital in ["Life", "Energy", "Shields"] {
            let maximum = self.record_number(unit, &format!("{vital}Max"));
            let current = self
                .record_number(unit, &format!("{vital}Start"))
                .or(maximum);
            if let (Some(current), Some(maximum)) = (current, maximum) {
                vitals.push(HeroVitalGameplayDefinition {
                    vital: Arc::from(vital),
                    current,
                    maximum,
                    regeneration_per_second: self
                        .record_number(unit, &format!("{vital}RegenRate"))
                        .unwrap_or(0.0),
                });
            }
        }
        vitals
    }

    fn number_inner(&self, value: &str, seen: &mut HashSet<Arc<str>>) -> Option<f32> {
        let value = value.trim();
        if let Ok(number) = value.parse::<f32>() {
            return number.is_finite().then_some(number);
        }
        if let Some(operand) = value
            .strip_prefix('-')
            .filter(|operand| !operand.is_empty() && !operand.starts_with('('))
        {
            return self.number_inner(operand, seen).map(|number| -number);
        }
        if let Some(operand) = value
            .strip_prefix('+')
            .filter(|operand| !operand.is_empty() && !operand.starts_with('('))
        {
            return self.number_inner(operand, seen);
        }
        if value.starts_with('$')
            && !value
                .chars()
                .any(|character| character.is_whitespace() || character == '(' || character == ')')
        {
            let key: Arc<str> = Arc::from(value.to_ascii_lowercase());
            if !seen.insert(key.clone()) {
                return None;
            }
            let resolved = self
                .constants
                .get(key.as_ref())
                .and_then(|layers| layers.last())
                .and_then(|constant| self.number_inner(&constant.value, seen));
            seen.remove(&key);
            return resolved;
        }
        if value.starts_with('(') && value.ends_with(')') {
            return self.number_inner(&value[1..value.len() - 1], seen);
        }
        let open = value.find('(')?;
        if !value.ends_with(')') {
            return None;
        }
        let operation = value[..open].trim().to_ascii_lowercase();
        let arguments = split_catalog_expression_arguments(&value[open + 1..value.len() - 1]);
        let mut numbers = arguments
            .iter()
            .map(|argument| self.number_inner(argument, seen))
            .collect::<Option<Vec<_>>>()?;
        if numbers.is_empty() {
            return None;
        }
        let first = numbers.remove(0);
        let result = match operation.as_str() {
            "+" | "add" => numbers.into_iter().fold(first, |value, next| value + next),
            "-" | "subtract" => numbers.into_iter().fold(first, |value, next| value - next),
            "*" | "multiply" => numbers.into_iter().fold(first, |value, next| value * next),
            "/" | "divide" => numbers
                .into_iter()
                .try_fold(first, |value, next| (next != 0.0).then_some(value / next))?,
            "negate" => numbers.is_empty().then_some(-first)?,
            "abs" => numbers.is_empty().then_some(first.abs())?,
            "sqrt" => numbers
                .is_empty()
                .then(|| (first >= 0.0).then(|| first.sqrt()))??,
            "floor" => numbers.is_empty().then(|| first.floor())?,
            "min" => numbers.into_iter().fold(first, f32::min),
            "max" => numbers.into_iter().fold(first, f32::max),
            "pow" => (numbers.len() == 1).then(|| first.powf(numbers[0]))?,
            _ => return None,
        };
        result.is_finite().then_some(result)
    }
}

fn family_for_class(class: &str) -> Option<&'static str> {
    retail_gameplay_family_for_class(class)
}

fn parse_catalog_reference_path(path: &str) -> Option<Vec<(&str, Option<&str>)>> {
    let mut segments = Vec::new();
    for segment in path.split('.') {
        if segment.is_empty() {
            return None;
        }
        if let Some(open) = segment.find('[') {
            let name = &segment[..open];
            let selector = segment.get(open + 1..segment.len().checked_sub(1)?)?;
            if name.is_empty()
                || selector.is_empty()
                || !segment.ends_with(']')
                || selector.contains(['[', ']'])
            {
                return None;
            }
            segments.push((name, Some(selector)));
        } else {
            if segment.contains(']') {
                return None;
            }
            segments.push((segment, None));
        }
    }
    (!segments.is_empty()).then_some(segments)
}

fn record_template_tokens(
    canonical_id: &str,
    layers: &[CatalogRecord],
) -> HashMap<String, Arc<str>> {
    let mut tokens = HashMap::<String, Arc<str>>::new();
    tokens.insert("id".to_owned(), Arc::from(canonical_id));
    for layer in layers {
        if let Some(unit_name) = layer.unit_name.as_ref() {
            tokens.insert("unitname".to_owned(), unit_name.clone());
        }
        for root in layer.nodes.iter().filter(|node| node.path.is_empty()) {
            for (name, value) in root.attributes.iter() {
                if !value.is_empty() {
                    tokens.insert(name.to_ascii_lowercase(), value.clone());
                }
            }
        }
    }
    tokens
}

fn substitute_record_template_tokens(
    authored: &str,
    tokens: &HashMap<String, Arc<str>>,
) -> Arc<str> {
    let Some(mut cursor) = authored.find("##") else {
        return Arc::from(authored);
    };
    let mut resolved = String::with_capacity(authored.len());
    let mut consumed = 0usize;
    loop {
        resolved.push_str(&authored[consumed..cursor]);
        let token_start = cursor + 2;
        let Some(relative_end) = authored[token_start..].find("##") else {
            resolved.push_str(&authored[cursor..]);
            break;
        };
        let token_end = token_start + relative_end;
        let token = &authored[token_start..token_end];
        if let Some(value) = tokens.get(token.to_ascii_lowercase().as_str()) {
            resolved.push_str(value);
        } else {
            resolved.push_str(&authored[cursor..token_end + 2]);
        }
        consumed = token_end + 2;
        let Some(relative_next) = authored[consumed..].find("##") else {
            resolved.push_str(&authored[consumed..]);
            break;
        };
        cursor = consumed + relative_next;
    }
    Arc::from(resolved)
}

fn append_rebased_nodes_with_tokens(
    target: &mut Vec<CatalogNode>,
    target_origins: &mut Vec<CatalogNodeOrigin>,
    source: &[CatalogNode],
    source_origins: Option<&[CatalogNodeOrigin]>,
    fallback_origin: CatalogNodeOrigin,
    tokens: &HashMap<String, Arc<str>>,
) {
    debug_assert!(source_origins.is_none_or(|origins| origins.len() == source.len()));
    let offset = target.len() as u32;
    for (index, mut node) in source.iter().cloned().enumerate() {
        node.parent = node.parent.map(|parent| parent + offset);
        node.attributes = node
            .attributes
            .iter()
            .map(|(name, value)| {
                (
                    name.clone(),
                    substitute_record_template_tokens(value.as_ref(), tokens),
                )
            })
            .collect::<Vec<_>>()
            .into();
        target.push(node);
        target_origins.push(
            source_origins
                .and_then(|origins| origins.get(index))
                .cloned()
                .unwrap_or_else(|| fallback_origin.clone()),
        );
    }
}

fn non_empty_scalar(
    record: &ResolvedGameplayRecord,
    path: &str,
    attribute: &str,
) -> Option<Arc<str>> {
    record
        .scalar(path, attribute)
        .filter(|value| !value.is_empty())
        .map(Arc::from)
}

/// Resolve an SC2 structured scalar in both encodings used by retail data:
/// `<Charge CountMax="3"/>` and `<Charge><CountMax value="3"/></Charge>`.
/// Walking the merged effective nodes backwards preserves mod/parent override
/// order across the two encodings instead of assigning either syntax an
/// artificial global priority.
fn structured_field_scalar<'a>(
    record: &'a ResolvedGameplayRecord,
    structure_path: &str,
    field: &str,
) -> Option<&'a str> {
    let nested_path = format!("{structure_path}.{field}");
    for node in record.nodes.iter().rev() {
        if node.path.eq_ignore_ascii_case(&nested_path) {
            if node.attribute("removed") == Some("1") {
                return None;
            }
            if let Some(value) = node.attribute("value") {
                return Some(value);
            }
        } else if node.path.eq_ignore_ascii_case(structure_path) {
            if node.attribute("removed") == Some("1") {
                return None;
            }
            if let Some(value) = node.attribute(field) {
                return Some(value);
            }
            // A scalar shorthand such as `<Cooldown value="8"/>` denotes
            // TimeUse for SCost.Cooldown.
            if field.eq_ignore_ascii_case("TimeUse") {
                if let Some(value) = node.attribute("value") {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn ordered_record_links(
    record: &ResolvedGameplayRecord,
    path: &str,
    attributes: &[&str],
) -> Vec<Arc<str>> {
    record
        .effective_numeric_array_nodes_at(path)
        .into_iter()
        .filter_map(|(_, node)| {
            attributes
                .iter()
                .find_map(|attribute| node.attribute(attribute))
                .filter(|value| !value.is_empty())
        })
        .map(Arc::from)
        .collect()
}

fn effective_indexed_attribute_values(
    record: &ResolvedGameplayRecord,
    path: &str,
    attribute: &str,
) -> Vec<Arc<str>> {
    let mut slots = Vec::<(String, Option<Arc<str>>)>::new();
    let mut implicit_index = 0_usize;
    for (_, node) in record.indexed_nodes_at(path) {
        let explicit = node
            .attribute("index")
            .map(|value| value.to_ascii_lowercase());
        let key = explicit
            .clone()
            .unwrap_or_else(|| format!("#{implicit_index}"));
        if explicit.is_none() {
            implicit_index = implicit_index.saturating_add(1);
        }
        if node.attribute("removed") == Some("1") {
            if let Some(index) = slots.iter().position(|(slot, _)| slot == &key) {
                slots.remove(index);
            }
            continue;
        }
        let authored = node
            .attribute(attribute)
            .filter(|value| !value.is_empty())
            .map(Arc::from);
        if let Some((_, current)) = slots.iter_mut().find(|(slot, _)| slot == &key) {
            if authored.is_some() {
                *current = authored;
            }
        } else {
            slots.push((key, authored));
        }
    }
    slots.into_iter().filter_map(|(_, value)| value).collect()
}

fn effective_named_index_attribute(
    record: &ResolvedGameplayRecord,
    path: &str,
    index: &str,
    attribute: &str,
) -> Option<Arc<str>> {
    let mut value = None;
    for (_, node) in record.indexed_nodes_at(path) {
        if !node
            .attribute("index")
            .is_some_and(|authored| authored.eq_ignore_ascii_case(index))
        {
            continue;
        }
        if node.attribute("removed") == Some("1") {
            value = None;
        } else if let Some(authored) = node.attribute(attribute) {
            value = Some(Arc::from(authored));
        }
    }
    value
}

fn active_index_values(record: &ResolvedGameplayRecord, path: &str) -> Vec<Arc<str>> {
    effective_array(record.indexed_nodes_at(path), |node| {
        node.attribute("index")
    })
    .into_iter()
    .filter_map(|(_, node)| {
        let index = node.attribute("index")?;
        node.attribute("value")
            .is_none_or(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
            .then(|| Arc::from(index))
    })
    .collect()
}

fn active_index_flag(record: &ResolvedGameplayRecord, path: &str, index: &str) -> bool {
    effective_array(record.indexed_nodes_at(path), |node| {
        node.attribute("index")
    })
    .into_iter()
    .find(|(_, node)| {
        node.attribute("index")
            .is_some_and(|value| value.eq_ignore_ascii_case(index))
    })
    .is_some_and(|(_, node)| {
        node.attribute("value")
            .is_none_or(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
    })
}

fn active_named_index_flag(record: &ResolvedGameplayRecord, path: &str, index: &str) -> bool {
    effective_array(record.indexed_nodes_at(path), |node| {
        node.attribute("index")
    })
    .into_iter()
    .find(|(_, node)| {
        node.attribute("index")
            .is_some_and(|value| value.eq_ignore_ascii_case(index))
    })
    .is_some_and(|(node_index, node)| {
        record
            .node_origin(node_index)
            .is_some_and(|origin| origin.kind == CatalogNodeOriginKind::NamedRecord)
            && node
                .attribute("value")
                .is_none_or(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
    })
}

fn effective_array<'a, I, F>(nodes: I, key: F) -> Vec<(usize, &'a CatalogNode)>
where
    I: Iterator<Item = (usize, &'a CatalogNode)>,
    F: Fn(&CatalogNode) -> Option<&str>,
{
    let mut order = Vec::<Arc<str>>::new();
    let mut values = HashMap::<Arc<str>, (usize, &'a CatalogNode)>::new();
    let mut unkeyed = 0_u64;
    for (node_index, node) in nodes {
        let identity: Arc<str> = key(node)
            .filter(|value| !value.is_empty())
            .map(Arc::from)
            .unwrap_or_else(|| {
                unkeyed += 1;
                Arc::from(format!("__unkeyed__{unkeyed}"))
            });
        if node.attribute("removed") == Some("1") {
            values.remove(identity.as_ref());
            order.retain(|existing| existing.as_ref() != identity.as_ref());
            continue;
        }
        if !values.contains_key(identity.as_ref()) {
            order.push(identity.clone());
        }
        values.insert(identity, (node_index, node));
    }
    order
        .into_iter()
        .filter_map(|identity| values.remove(identity.as_ref()))
        .collect()
}

fn split_catalog_expression_arguments(value: &str) -> Vec<&str> {
    let mut arguments = Vec::new();
    let mut depth = 0_u32;
    let mut start = None;
    for (index, character) in value.char_indices() {
        match character {
            '(' => {
                depth += 1;
                start.get_or_insert(index);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                start.get_or_insert(index);
            }
            ',' | ' ' | '\t' | '\r' | '\n' if depth == 0 => {
                if let Some(begin) = start.take() {
                    let argument = value[begin..index].trim();
                    if !argument.is_empty() {
                        arguments.push(argument);
                    }
                }
            }
            _ => {
                start.get_or_insert(index);
            }
        }
    }
    if let Some(begin) = start {
        let argument = value[begin..].trim();
        if !argument.is_empty() {
            arguments.push(argument);
        }
    }
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_formats::stormmap::parse_catalog;
    use hots_game_data::Blob;

    #[test]
    fn resolves_hanzo_style_ability_cost_cursor_and_effect_from_catalogs() {
        let xml = br#"<Catalog>
            <CHero id="Hanzo"><Unit value="HeroHanzo"/><HeroAbilArray Abil="HanzoScatterArrow" Button="HanzoScatterArrow"/></CHero>
            <CUnit id="HeroHanzo"><CardLayouts><LayoutButtons Face="HanzoScatterArrow" Slot="Ability2" Type="AbilCmd" AbilCmd="HanzoScatterArrow,Execute"/></CardLayouts></CUnit>
            <CButton id="HanzoScatterArrow"><Icon value="Assets\\Textures\\storm_btn_hanzo_scatterarrow.dds"/></CButton>
            <CAbilEffectTarget id="HanzoScatterArrow">
                <Range value="10"/><Arc value="360"/><Effect value="HanzoScatterArrowInitialSet"/><CursorEffect value="HanzoScatterArrowCursor"/>
                <PrepEffect value="HanzoScatterArrowPrep"/><TargetingEnterEffect value="HanzoScatterArrowTargetingEnter"/>
                <TargetingExitEffect value="HanzoScatterArrowTargetingExit"/><PrepTime value="0.125"/>
                <CastIntroTime value="0.25"/><CastOutroTime value="0.375"/><FinishTime value="0.5"/>
                <RefundArray index="Prep" value="1"/><RefundArray index="Cast" value="1"/>
                <CancelableArray index="Channel" value="1"/><InterruptArray index="Cast" value="1"/>
                <UninterruptibleArray index="Finish" value="1"/><ShowProgressArray index="Prep" value="1"/>
                <ValidatedArray index="Cast" value="1"/><ValidatorArray value="CasterCanFire"/>
                <RefundFraction Charge="-1" Cooldown="0.5"/>
                <Cost><Vital index="Energy" value="50"/><Cooldown TimeUse="10"/></Cost>
                <CancelCost><Vital index="Energy" value="5"/></CancelCost>
                <InterruptCost><Vital index="Energy" value="7"/></InterruptCost>
            </CAbilEffectTarget>
            <CEffectSet id="HanzoScatterArrowInitialSet"><EffectArray value="HanzoScatterArrowCreateMissile"/></CEffectSet>
        </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let hanzo = catalog.hero_definition("Hanzo", "HeroHanzo").unwrap();
        assert_eq!(hanzo.unit_id.as_ref(), "HeroHanzo");
        assert_eq!(hanzo.abilities.len(), 1);
        let scatter = &hanzo.abilities[0];
        assert_eq!(scatter.catalog_class.as_ref(), "CAbilEffectTarget");
        assert_eq!(scatter.slot.as_ref(), "Ability2");
        assert_eq!(
            scatter.effect_id.as_deref(),
            Some("HanzoScatterArrowInitialSet")
        );
        assert_eq!(
            scatter.cursor_effect_id.as_deref(),
            Some("HanzoScatterArrowCursor")
        );
        assert_eq!(scatter.cooldown, Some(10.0));
        assert_eq!(
            scatter.prep_effect_id.as_deref(),
            Some("HanzoScatterArrowPrep")
        );
        assert_eq!(
            scatter.targeting_enter_effect_id.as_deref(),
            Some("HanzoScatterArrowTargetingEnter")
        );
        assert_eq!(
            scatter.targeting_exit_effect_id.as_deref(),
            Some("HanzoScatterArrowTargetingExit")
        );
        assert_eq!(scatter.prep_time, Some(0.125));
        assert_eq!(scatter.cast_intro_time, Some(0.25));
        assert_eq!(scatter.cast_outro_time, Some(0.375));
        assert_eq!(scatter.finish_time, Some(0.5));
        assert_eq!(
            scatter
                .refund_stages
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["Prep", "Cast"]
        );
        assert_eq!(
            scatter
                .cancelable_stages
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["Channel"]
        );
        assert!(scatter.authored_channel_stage);
        assert_eq!(
            scatter
                .interrupt_stages
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["Cast"]
        );
        assert_eq!(
            scatter
                .uninterruptible_stages
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["Finish"]
        );
        assert_eq!(
            scatter
                .show_progress_stages
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["Prep"]
        );
        assert_eq!(scatter.refund_fraction_charge.as_deref(), Some("-1"));
        assert_eq!(scatter.refund_fraction_cooldown.as_deref(), Some("0.5"));
        assert_eq!(
            scatter.validator_ids.as_ref(),
            [Arc::<str>::from("CasterCanFire")]
        );
        assert_eq!(
            scatter.validated_stages.as_ref(),
            [Arc::<str>::from("Cast")]
        );
        assert_eq!(scatter.costs[0].vital.as_ref(), "Energy");
        assert_eq!(scatter.costs[0].amount, 50.0);
        assert_eq!(scatter.cancel_costs[0].vital.as_ref(), "Energy");
        assert_eq!(scatter.cancel_costs[0].amount, 5.0);
        assert_eq!(scatter.interrupt_costs[0].vital.as_ref(), "Energy");
        assert_eq!(scatter.interrupt_costs[0].amount, 7.0);
        let effect = catalog.effect("hanzoscatterarrowinitialset").unwrap();
        assert_eq!(effect.class.as_ref(), "CEffectSet");
        assert_eq!(
            effect.scalar("EffectArray", "value"),
            Some("HanzoScatterArrowCreateMissile")
        );
    }

    #[test]
    fn preserves_ordered_mover_phases_and_member_inheritance_per_slot() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CMoverMissile id="ParentMover">
                <MotionPhases>
                    <Driver value="Guidance"/>
                    <Acceleration value="-8"/>
                    <Speed value="50"/>
                    <MinSpeed value="20"/>
                    <MaxSpeed value="35"/>
                    <Outro value="-4,-2"/>
                    <Gravity value="9.8"/>
                    <Clearance value="2"/>
                    <OutroAltitude value="-0.5,-0.1"/>
                    <BlendType value="Cubic"/>
                    <AdaptableParabolaDistances index="Launch" value="1"/>
                    <AdaptableParabolaDistances index="PreApex" value="0.5"/>
                    <AdaptableParabolaAccels index="Launch" value="3"/>
                </MotionPhases>
                <MotionPhases Driver="Ballistic" MaxSpeed="30">
                    <FlightTime value="0.53,-1"/>
                    <ThrowVector value="1,2,3"/>
                    <AdaptableParabolaClearance value="4"/>
                    <AdaptableParabolaIsUpright value="1"/>
                    <CheckMeshCollision value="1"/>
                </MotionPhases>
            </CMoverMissile>
            <CMoverMissile id="ChildMover" parent="ParentMover">
                <MotionPhases index="0">
                    <Speed value="60"/>
                    <AdaptableParabolaDistances index="Launch" value="2"/>
                    <AdaptableParabolaDistances index="PreApex" removed="1"/>
                    <AdaptableParabolaDistances index="PostApex" value="0.75"/>
                    <AdaptableParabolaAccels index="Ascent" value="4"/>
                </MotionPhases>
                <MotionPhases index="1" MaxSpeed="40"/>
                <MotionPhases Driver="Third"/>
                <MotionPhases Driver="Fourth"/>
                <MotionPhases Driver="Fifth"/>
                <MotionPhases Driver="RejectedSixth"/>
            </CMoverMissile>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let mover = catalog.mover_definition("ChildMover").unwrap();
        assert_eq!(mover.motion_phases.len(), 5);
        assert_eq!(mover.speed, Some(60.0));
        assert_eq!(mover.maximum_speed, Some(35.0));
        assert_eq!(mover.acceleration, Some(-8.0));

        let first = &mover.motion_phases[0];
        assert_eq!(first.driver.as_deref(), Some("Guidance"));
        assert_eq!(first.speed, Some(60.0));
        assert_eq!(first.minimum_speed, Some(20.0));
        assert_eq!(first.maximum_speed, Some(35.0));
        assert_eq!(first.acceleration, Some(-8.0));
        assert_eq!(first.gravity, Some(9.8));
        assert_eq!(first.clearance, Some(2.0));
        assert_eq!(first.outro.as_ref(), [-4.0, -2.0]);
        assert_eq!(first.outro_altitude.as_ref(), [-0.5, -0.1]);
        assert_eq!(first.blend_type.as_deref(), Some("Cubic"));
        assert_eq!(
            first
                .adaptable_parabola_distances
                .iter()
                .map(|entry| (entry.index.as_ref(), entry.value))
                .collect::<Vec<_>>(),
            [("Launch", 2.0), ("PostApex", 0.75)]
        );
        assert_eq!(
            first
                .adaptable_parabola_accelerations
                .iter()
                .map(|entry| (entry.index.as_ref(), entry.value))
                .collect::<Vec<_>>(),
            [("Launch", 3.0), ("Ascent", 4.0)]
        );

        let second = &mover.motion_phases[1];
        assert_eq!(second.driver.as_deref(), Some("Ballistic"));
        assert_eq!(second.maximum_speed, Some(40.0));
        assert_eq!(second.flight_time.as_ref(), [0.53, -1.0]);
        assert_eq!(second.throw_vector.as_ref(), [1.0, 2.0, 3.0]);
        assert_eq!(second.adaptable_parabola_clearance, Some(4.0));
        assert!(second.adaptable_parabola_is_upright);
        assert!(second.outro.is_empty());
        assert!(second.check_mesh_collision);
        assert!(mover.check_mesh_collision);
        assert_eq!(mover.motion_phases[4].driver.as_deref(), Some("Fifth"));
    }

    #[test]
    fn compiles_authored_charge_and_shared_cooldown_pools_without_default_channel_false_positive() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CAbilEffect default="1">
                <CancelableArray index="Channel" value="1"/>
                <Cost><Cooldown Location="Unit"/></Cost>
            </CAbilEffect>
            <CHero id="PoolHero">
                <Unit value="HeroPool"/>
                <HeroAbilArray Abil="Charged" Button="ChargedFace"/>
                <HeroAbilArray Abil="Shared" Button="SharedFace"/>
            </CHero>
            <CUnit id="HeroPool"><CardLayouts>
                <LayoutButtons Face="ChargedFace" Slot="Ability1" Type="AbilCmd" AbilCmd="Charged,Execute"/>
                <LayoutButtons Face="SharedFace" Slot="Ability2" Type="AbilCmd" AbilCmd="Shared,Execute"/>
            </CardLayouts></CUnit>
            <CButton id="ChargedFace"/><CButton id="SharedFace"/>
            <CAbilEffectInstant id="Charged">
                <Cost>
                    <Charge>
                        <Link value="SharedAmmo"/><Location value="Unit"/>
                        <CountMax value="3"/><CountStart value="2"/><CountUse value="1"/>
                        <HideCount value="1"/><TimeUse value="8"/>
                        <Flags index="RestoreAllChargesOnCooldown" value="1"/>
                    </Charge>
                    <Cooldown Link="SharedRecovery" Location="Unit" TimeUse="6"/>
                </Cost>
            </CAbilEffectInstant>
            <CAbilEffectInstant id="Shared">
                <Cost><Cooldown Link="SharedRecovery" Location="Unit" TimeUse="6"/></Cost>
            </CAbilEffectInstant>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let hero = catalog.hero_definition("PoolHero", "HeroPool").unwrap();
        let charged = hero
            .abilities
            .iter()
            .find(|ability| ability.ability_id.as_ref() == "Charged")
            .unwrap();
        assert!(!charged.authored_channel_stage);
        assert_eq!(charged.cooldown, Some(6.0));
        assert_eq!(charged.cooldown_link.as_ref(), "SharedRecovery");
        assert_eq!(charged.cooldown_location.as_ref(), "Unit");
        let charge = charged.charge.as_ref().unwrap();
        assert_eq!(charge.link.as_ref(), "SharedAmmo");
        assert_eq!(charge.location.as_ref(), "Unit");
        assert_eq!(charge.count_max, 3);
        assert_eq!(charge.count_start, 2);
        assert_eq!(charge.count_use, 1);
        assert!(charge.hide_count);
        assert_eq!(charge.time_use, 8.0);
        assert!(charge.restore_all_charges_on_cooldown);
        let shared = hero
            .abilities
            .iter()
            .find(|ability| ability.ability_id.as_ref() == "Shared")
            .unwrap();
        assert_eq!(shared.cooldown_link.as_ref(), "SharedRecovery");
        assert!(!shared.authored_channel_stage);
    }

    #[test]
    fn weapon_definition_retains_effect_and_inherited_timing_fields() {
        let xml = br#"<Catalog>
          <CWeaponLegacy id="BaseWeapon" default="1">
            <DamagePoint value="0.1875"/><Backswing value="0.1875"/>
            <Options index="ContinuousScan" value="1"/>
            <TargetFilters value="Visible;Ally,Dead"/>
          </CWeaponLegacy>
          <CWeaponLegacy id="TestWeapon" parent="BaseWeapon">
            <Period value="0.9"/><Range value="1"/>
            <PreswingBeforeAttack value="0.75"/><PreswingBetweenAttacks value="0.25"/>
            <Effect value="WeaponImpactSet"/><DisplayEffect value="WeaponDamage"/>
            <Options index="Melee" value="1"/>
          </CWeaponLegacy>
        </Catalog>"#;
        let blob = hots_game_data::Blob::from_vec(xml.to_vec());
        let mut catalog = GameplayCatalog::default();
        for record in hots_formats::stormmap::parse_catalog(&blob).unwrap().iter() {
            catalog.push(record);
        }
        let weapon = catalog.weapon_definition("testweapon").unwrap();
        assert_eq!(weapon.effect_id.as_deref(), Some("WeaponImpactSet"));
        assert_eq!(weapon.display_effect_id.as_deref(), Some("WeaponDamage"));
        assert_eq!(weapon.damage_point, Some(0.1875));
        assert_eq!(weapon.backswing, Some(0.1875));
        assert_eq!(weapon.period, Some(0.9));
        assert_eq!(weapon.preswing_before_attack, Some(0.75));
        assert_eq!(weapon.preswing_between_attacks, Some(0.25));
        assert_eq!(weapon.target_filters.as_deref(), Some("Visible;Ally,Dead"));
        assert!(weapon.options.iter().any(|option| option.as_ref() == "Melee"));
        assert!(weapon.options.iter().any(|option| option.as_ref() == "ContinuousScan"));
    }

    #[test]
    fn preserves_command_card_variants_and_their_show_validators() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CHero id="ChargedHero"><Unit value="HeroCharged"/><HeroAbilArray Abil="ChargeChannel" Button="ChargeFace"/></CHero>
            <CUnit id="HeroCharged"><CardLayouts>
                <LayoutButtons Face="ChargeFace" Slot="Ability2" Type="AbilCmd" AbilCmd="ChargeRelease,Execute"/>
                <LayoutButtons Face="ChargeFace" Slot="Ability2" Type="AbilCmd" AbilCmd="ChargeChannel,Execute"/>
            </CardLayouts></CUnit>
            <CButton id="ChargeFace"/>
            <CAbilEffectTarget id="ChargeRelease"><CmdButtonArray index="Execute" ShowValidator="HasCharge"/></CAbilEffectTarget>
            <CAbilEffectInstant id="ChargeChannel"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let hero = catalog
            .hero_definition("ChargedHero", "HeroCharged")
            .unwrap();
        assert_eq!(hero.abilities.len(), 2);
        assert_eq!(hero.abilities[0].ability_id.as_ref(), "ChargeRelease");
        assert_eq!(
            hero.abilities[0].command_show_validator_id.as_deref(),
            Some("HasCharge")
        );
        assert_eq!(hero.abilities[1].ability_id.as_ref(), "ChargeChannel");
        assert_eq!(hero.abilities[1].command_show_validator_id, None);
        assert!(hero
            .abilities
            .iter()
            .all(|ability| ability.slot.as_ref() == "Ability2"));
    }

    #[test]
    fn preserves_parented_recast_with_a_different_face_and_compiles_requirement_graph() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CHero id="ChannelHero"><Unit value="HeroChannel"/><HeroAbilArray Abil="Channel" Button="ChannelFace"/></CHero>
            <CUnit id="HeroChannel"><CardLayouts>
                <LayoutButtons Face="CancelFace" Slot="Ability3" Type="AbilCmd" AbilCmd="ChannelCancel,Execute"/>
                <LayoutButtons Face="ChannelFace" Slot="Ability3" Type="AbilCmd" AbilCmd="Channel,Execute"/>
            </CardLayouts></CUnit>
            <CButton id="ChannelFace"/><CButton id="CancelFace"/>
            <CAbilEffectTarget id="Channel"/>
            <CAbilEffectInstant id="ChannelCancel">
                <ParentAbil value="Channel"/>
                <CmdButtonArray index="Execute" DefaultButtonFace="CancelFace" Requirements="ChannelIsActive"/>
            </CAbilEffectInstant>
            <CRequirement id="ChannelIsActive"><NodeArray index="Show" Link="EqActiveOne"/></CRequirement>
            <CRequirementCountBehavior id="CountActive"><Count Link="ChannelBehavior" State="CompleteOnlyAtUnit"/></CRequirementCountBehavior>
            <CRequirementEq id="EqActiveOne"><OperandArray index="0" value="CountActive"/><OperandArray index="1" value="1"/></CRequirementEq>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let hero = catalog
            .hero_definition("ChannelHero", "HeroChannel")
            .unwrap();
        assert_eq!(hero.abilities.len(), 2);
        let cancel = hero
            .abilities
            .iter()
            .find(|ability| ability.ability_id.as_ref() == "ChannelCancel")
            .unwrap();
        assert_eq!(cancel.parent_ability_id.as_deref(), Some("Channel"));
        assert_eq!(cancel.button_id.as_ref(), "CancelFace");
        assert_eq!(cancel.slot.as_ref(), "Ability3");
        assert_eq!(
            cancel.command_requirement_id.as_deref(),
            Some("ChannelIsActive")
        );
        let requirement = catalog
            .command_requirement_definition("ChannelIsActive")
            .unwrap();
        assert_eq!(requirement.show_root_id.as_deref(), Some("EqActiveOne"));
        assert_eq!(requirement.nodes.len(), 2);
        let count = requirement
            .nodes
            .iter()
            .find(|node| node.node_id.as_ref() == "CountActive")
            .unwrap();
        assert_eq!(count.count_link.as_deref(), Some("ChannelBehavior"));
        assert_eq!(count.count_state.as_deref(), Some("CompleteOnlyAtUnit"));
    }

    #[test]
    fn compiles_behavior_toggle_commands_with_exact_on_and_off_costs() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CHero id="AuraHero"><Unit value="HeroAura"/><HeroAbilArray Abil="ToggleAura" Button="AuraOn"/></CHero>
            <CUnit id="HeroAura"><CardLayouts>
                <LayoutButtons Face="AuraOn" Slot="Trait" Type="AbilCmd" AbilCmd="ToggleAura,On"/>
                <LayoutButtons Face="AuraOff" Slot="Trait" Type="AbilCmd" AbilCmd="ToggleAura,Off"/>
            </CardLayouts></CUnit>
            <CButton id="AuraOn"/><CButton id="AuraOff"/>
            <CAbilBehavior id="ToggleAura">
                <CmdButtonArray index="On" DefaultButtonFace="AuraOn"/>
                <CmdButtonArray index="Off" DefaultButtonFace="AuraOff"/>
                <Flags index="Toggle" value="1"/><Flags index="ToggledOn" value="1"/>
                <BehaviorArray value="AuraBehavior"/>
                <Cost><Vital index="Energy" value="10"/><Cooldown TimeUse="0.5"/></Cost>
                <OffCost><Vital index="Energy" value="3"/><Cooldown TimeUse="0.75"/></OffCost>
            </CAbilBehavior>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        let hero = catalog.hero_definition("AuraHero", "HeroAura").unwrap();
        let on = hero
            .abilities
            .iter()
            .find(|ability| ability.command.as_ref() == "On")
            .unwrap();
        let off = hero
            .abilities
            .iter()
            .find(|ability| ability.command.as_ref() == "Off")
            .unwrap();
        assert!(on.toggle && on.toggled_on);
        assert_eq!(on.behavior_ids.as_ref(), [Arc::<str>::from("AuraBehavior")]);
        assert_eq!(on.cooldown, Some(0.5));
        assert_eq!(on.costs[0].amount, 10.0);
        assert_eq!(off.cooldown, Some(0.75));
        assert_eq!(off.costs[0].amount, 3.0);
    }

    #[test]
    fn compiles_active_talent_command_from_behavior_ability_buttons() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CHero id="Dragon"><Unit value="HeroDragon"/><TalentTreeArray Talent="DragonArmor" Tier="4" Column="2"/></CHero>
            <CUnit id="HeroDragon"><Radius value="1"/><SeparationRadius value="1"/><Speed value="4"/><Acceleration value="1000"/><Sight value="12"/><BehaviorArray Link="DragonForm"/></CUnit>
            <CTalent id="DragonArmor"><Face value="DragonArmorTalent"/><Abil value="DragonArmor"/><Active value="1"/><RankArray><BehaviorArray value="DragonArmorAbility"/></RankArray></CTalent>
            <CBehaviorAbility id="DragonArmorAbility"><Buttons Face="DragonArmorButton" Type="AbilCmd" AbilCmd="DragonArmor,Execute"/></CBehaviorAbility>
            <CBehaviorBuff id="DragonForm"/>
            <CButton id="DragonArmorButton"><Icon value="Assets\Textures\dragon_armor.dds"/></CButton>
            <CButton id="DragonArmorTalent"><Icon value="Assets\Textures\dragon_armor_talent.dds"/></CButton>
            <CAbilEffectInstant id="DragonArmor"><CmdButtonArray index="Execute" DefaultButtonFace="DragonArmorButton"/><Effect value="DragonArmorApply"/></CAbilEffectInstant>
            <CEffectSet id="DragonArmorApply"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let hero = catalog.hero_definition("Dragon", "HeroDragon").unwrap();
        assert_eq!(hero.talents.len(), 1);
        assert!(hero.talents[0].active);
        assert_eq!(hero.talents[0].icon_path.as_deref(), Some("Assets\\Textures\\dragon_armor_talent.dds"));
        assert_eq!(hero.abilities.len(), 1);
        let active = &hero.abilities[0];
        assert_eq!(active.ability_id.as_ref(), "DragonArmor");
        assert_eq!(active.button_id.as_ref(), "DragonArmorButton");
        assert_eq!(active.slot.as_ref(), "Active1");
        assert_eq!(active.required_talent_id.as_deref(), Some("DragonArmor"));
        assert_eq!(
            active.icon_path.as_deref(),
            Some("Assets\\Textures\\dragon_armor.dds")
        );
        let unit = catalog.unit_definition("HeroDragon").unwrap();
        assert_eq!(unit.behavior_ids.as_ref(), [Arc::<str>::from("DragonForm")]);
    }

    #[test]
    fn level_scaling_inherits_updates_and_removes_only_addressed_slots() {
        let records = parse_catalog(&Blob::from_vec(br#"<Catalog>
            <CHero id="Parent"><Unit value="HeroTest"/>
                <LevelScalingArray index="0" Ability="Q">
                    <Modifications index="0" Catalog="Effect" Entry="Damage" Field="Amount" Value="0.04"/>
                    <Modifications index="1" Catalog="Unit" Entry="HeroTest" Field="LifeMax" Value="0.04"/>
                </LevelScalingArray>
                <LevelScalingArray index="1" Ability="W"><Modifications Entry="Other" Value="1"/></LevelScalingArray>
                <LevelScalingArray index="3" Ability="E"><Modifications index="2" Entry="Sparse" Value="2"/></LevelScalingArray>
            </CHero>
            <CHero id="Child" parent="Parent">
                <LevelScalingArray index="0"><Modifications index="0" Value="0.05"/>
                    <Modifications index="1" removed="1"/>
                </LevelScalingArray>
                <LevelScalingArray index="1" removed="1"/>
            </CHero><CUnit id="HeroTest"/>
        </Catalog>"#.to_vec())).unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() { catalog.push(record); }
        let hero = catalog.hero_definition("Child", "HeroTest").unwrap();
        assert_eq!(hero.level_scaling.len(), 2);
        assert_eq!(hero.level_scaling[0].catalog_index, 0);
        assert_eq!(hero.level_scaling[1].catalog_index, 3);
        assert_eq!(hero.level_scaling[1].modifications[0].catalog_index, 2);
        assert_eq!(hero.level_scaling[0].ability.as_deref(), Some("Q"));
        assert_eq!(hero.level_scaling[0].modifications.len(), 1);
        let value = &hero.level_scaling[0].modifications[0];
        assert_eq!(value.entry.as_deref(), Some("Damage"));
        assert_eq!(value.field.as_deref(), Some("Amount"));
        assert_eq!(value.value, Some(0.05));
    }

    #[test]
    fn level_scaling_preserves_groups_values_and_unresolved_defaults() {
        let records = parse_catalog(&Blob::from_vec(br#"<Catalog>
            <CHero id="Test"><Unit value="HeroTest"/>
                <LevelScalingArray Ability="Shared"><Modifications>
                    <Catalog value="Game"/><Entry value="Dflt"/>
                    <Field value="MaxVitalForFractionalDamage[Life]"/>
                    <Value value="0.04"/><AffectedByOverdrive value="1"/>
                </Modifications></LevelScalingArray>
                <LevelScalingArray Ability="Q"><Modifications Catalog="Effect" Entry="Damage" Field="Amount" Value="2" FieldIsInteger="0"/>
                    <Modifications Entry="Unresolved"><Value value="UnknownConstant"/></Modifications>
                </LevelScalingArray>
            </CHero><CUnit id="HeroTest"/>
        </Catalog>"#.to_vec())).unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() { catalog.push(record); }
        let hero = catalog.hero_definition("Test", "HeroTest").unwrap();
        assert_eq!(hero.level_scaling.len(), 2);
        assert_eq!(hero.level_scaling[0].ability.as_deref(), Some("Shared"));
        assert_eq!(hero.level_scaling[0].modifications.len(), 1);
        let shared = &hero.level_scaling[0].modifications[0];
        assert_eq!(shared.value, Some(0.04));
        assert_eq!(shared.affected_by_overdrive, Some(true));
        assert_eq!(shared.field_is_integer, None);
        assert_eq!(hero.level_scaling[1].modifications.len(), 2);
        assert_eq!(hero.level_scaling[1].modifications[0].value, Some(2.0));
        let unresolved = &hero.level_scaling[1].modifications[1];
        assert_eq!(unresolved.authored_value.as_deref(), Some("UnknownConstant"));
        assert_eq!(unresolved.value, None);
        assert_eq!(unresolved.catalog, None);
    }

    #[test]
    fn missing_hero_button_uses_authored_layout_or_command_face() {
        let records = parse_catalog(&Blob::from_vec(br#"<Catalog>
            <CHero id="Test"><Unit value="HeroTest"/><HeroAbilArray Abil="Cast"/></CHero>
            <CUnit id="HeroTest"/>
            <CAbilEffectInstant id="Cast"><CmdButtonArray index="Execute" DefaultButtonFace="CastDefault"/></CAbilEffectInstant>
            <CButton id="CastDefault"><Icon value="Assets\Textures\default.dds"/></CButton>
            <CButton id="CastLayout"><Icon value="Assets\Textures\layout.dds"/></CButton>
        </Catalog>"#.to_vec())).unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() { catalog.push(record); }
        let hero = catalog.hero_definition("Test", "HeroTest").unwrap();
        assert_eq!(hero.abilities[0].button_id.as_ref(), "CastDefault");
        assert_eq!(hero.abilities[0].icon_path.as_deref(), Some("Assets\\Textures\\default.dds"));
        let layout = parse_catalog(&Blob::from_vec(br#"<Catalog><CUnit id="HeroTest"><CardLayouts>
            <LayoutButtons Face="CastLayout" AbilCmd="Cast,Execute" Slot="Ability1"/>
        </CardLayouts></CUnit></Catalog>"#.to_vec())).unwrap();
        for record in layout.iter() { catalog.push(record); }
        let hero = catalog.hero_definition("Test", "HeroTest").unwrap();
        assert_eq!(hero.abilities[0].button_id.as_ref(), "CastLayout");
        assert_eq!(hero.abilities[0].icon_path.as_deref(), Some("Assets\\Textures\\layout.dds"));
    }

    #[test]
    fn unit_target_metadata_uses_effective_attributes_and_flags() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CUnit default="1">
                <Radius value="0.5"/><SeparationRadius value="0.5"/>
                <Speed value="0"/><Acceleration value="1000"/><Sight value="0"/>
            </CUnit>
            <CUnit id="BaseTarget">
                <Attributes index="Heroic" value="1"/>
                <Attributes index="ImmuneToAOE" value="1"/>
                <FlagArray index="Invulnerable" value="1"/>
                <FlagArray index="Unselectable" value="1"/>
            </CUnit>
            <CUnit id="Target" parent="BaseTarget">
                <Attributes index="Structure" value="1"/>
                <Attributes index="ImmuneToAOE" value="0"/>
                <FlagArray index="Invulnerable" value="0"/>
            </CUnit>
        </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        let target = catalog.unit_definition("Target").unwrap();
        assert_eq!(
            target.attributes.as_ref(),
            [Arc::<str>::from("Heroic"), Arc::<str>::from("Structure")]
        );
        assert_eq!(target.flags.as_ref(), [Arc::<str>::from("Unselectable")]);
    }

    #[test]
    fn parent_layers_and_removed_array_entries_follow_mod_order() {
        let base = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CHero id="BaseMage"><TalentTreeArray Talent="OldTalent" Tier="1" Column="1"/></CHero>
                <CHero id="Jaina" parent="BaseMage"><Unit value="HeroJaina"/></CHero>
            </Catalog>"#.to_vec(),
        ))
        .unwrap();
        let overlay = parse_catalog(&Blob::from_vec(
            br#"<Catalog><CHero id="Jaina"><TalentTreeArray Talent="OldTalent" removed="1"/><TalentTreeArray Talent="NewTalent" Tier="1" Column="2"/></CHero></Catalog>"#.to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in base.iter() {
            catalog.push_with_source(
                record,
                Some("mods/heroesdata.stormmod/base.stormdata/gamedata/heroes/jainadata.xml"),
            );
        }
        for record in overlay.iter() {
            catalog.push_with_source(
                record,
                Some("mods/heromods/jaina.stormmod/base.stormdata/gamedata/jainadata.xml"),
            );
        }
        let jaina = catalog.hero_definition("Jaina", "HeroJaina").unwrap();
        assert_eq!(jaina.talents.len(), 1);
        assert_eq!(jaina.talents[0].talent_id.as_ref(), "NewTalent");
        let layers = catalog.layer_provenance("hero", "Jaina");
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[1].authored_removal_node_count, 1);
        assert_eq!(
            layers[1].source_path.as_deref(),
            Some("mods/heromods/jaina.stormmod/base.stormdata/gamedata/jainadata.xml")
        );
        let resolved = catalog.resolve("hero", "Jaina").unwrap();
        let new_talent_index = resolved
            .nodes
            .iter()
            .position(|node| node.attribute("Talent") == Some("NewTalent"))
            .unwrap();
        assert_eq!(
            resolved
                .node_origin(new_talent_index)
                .and_then(|origin| origin.source_path.as_deref()),
            Some("mods/heromods/jaina.stormmod/base.stormdata/gamedata/jainadata.xml")
        );
    }

    #[test]
    fn enum_area_inherits_generic_and_exact_retail_defaults_once() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
            <CEffect default="1">
                <Chance value="1"/>
                <Marker Link="Effect/##id##"/>
            </CEffect>
            <CEffectEnumArea default="1">
                <MaxCount value="4294967295"/>
                <ImpactLocation Value="TargetUnitOrPoint"/>
                <SearchFlags index="OffsetAreaByAngle" value="1"/>
            </CEffectEnumArea>
            <CEffectEnumArea id="BaseSearch">
                <ImpactLocation Value="TargetPoint"/>
                <SearchFilters value="Heroic;Dead,Hidden"/>
            </CEffectEnumArea>
            <CEffectEnumArea id="DerivedSearch" parent="BaseSearch">
                <AreaArray Radius="2.25" Effect="Impact"/>
            </CEffectEnumArea>
        </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let search = catalog.effect("DerivedSearch").unwrap();
        assert_eq!(search.scalar("Chance", "value"), Some("1"));
        assert_eq!(search.scalar("MaxCount", "value"), Some("4294967295"));
        assert_eq!(
            search.scalar("ImpactLocation", "Value"),
            Some("TargetPoint")
        );
        assert_eq!(
            search.scalar("SearchFilters", "value"),
            Some("Heroic;Dead,Hidden")
        );
        assert_eq!(
            search
                .nodes_at("SearchFlags")
                .filter(|node| node.attribute("index") == Some("OffsetAreaByAngle"))
                .count(),
            1
        );
    }

    #[test]
    fn effective_records_expand_retail_default_and_named_parent_tokens() {
        let records = parse_catalog(&Blob::from_vec(
            br###"<Catalog>
                <CEffect default="1"><Marker Link="Effect/##id##"/></CEffect>
                <CEffectSet default="1" id="TokenEffectParent">
                    <?token id="effect" type="CEffectLink"?>
                    <EffectArray value="##effect##"/>
                </CEffectSet>
                <CEffectSet id="TokenEffectChild" parent="TokenEffectParent" effect="RetailImpact"/>
                <CUnit default="1"><LeaderAlias value="Hero##unitName##"/></CUnit>
                <CUnit id="HeroRecord" unitName="Jaina"/>
                <CHero default="1"><Unit value="Hero##id##"/></CHero>
                <CHero default="1" id="LegacyVOHero"><VOArray value="##id##_Attack"/></CHero>
                <CHero id="DemonHunter" parent="LegacyVOHero"/>
            </Catalog>"###
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let child = catalog.effect("TokenEffectChild").unwrap();
        assert_eq!(child.scalar("EffectArray", "value"), Some("RetailImpact"));
        assert_eq!(child.nodes.len(), child.node_origins.len());
        let effect_array_index = child
            .nodes
            .iter()
            .position(|node| node.path.eq_ignore_ascii_case("EffectArray"))
            .unwrap();
        assert_eq!(
            child.node_origin(effect_array_index),
            Some(&CatalogNodeOrigin {
                kind: CatalogNodeOriginKind::NamedRecord,
                class: Arc::from("CEffectSet"),
                id: Arc::from("TokenEffectParent"),
                source_path: None,
            })
        );

        let marker_index = child
            .nodes
            .iter()
            .position(|node| node.path.eq_ignore_ascii_case("Marker"))
            .unwrap();
        assert_eq!(
            child.node_origin(marker_index).map(|origin| origin.kind),
            Some(CatalogNodeOriginKind::ClassDefault)
        );

        let standalone = catalog.effect("TokenEffectParent").unwrap();
        assert_eq!(
            standalone.scalar("Marker", "Link"),
            Some("Effect/TokenEffectParent")
        );

        let unit = catalog.unit("HeroRecord").unwrap();
        assert_eq!(unit.scalar("LeaderAlias", "value"), Some("HeroJaina"));

        let legacy_child = catalog.resolve("hero", "DemonHunter").unwrap();
        assert_eq!(
            legacy_child.scalar("Unit", "value"),
            Some("HeroDemonHunter")
        );
        assert_eq!(
            legacy_child.scalar("VOArray", "value"),
            Some("DemonHunter_Attack")
        );
    }

    #[test]
    fn parent_chain_audit_reports_missing_links_and_exact_cycles() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CEffectSet id="MissingParentChild" parent="NotInstalled"/>
                <CEffectSet id="CycleA" parent="CycleB"/>
                <CEffectSet id="CycleB" parent="CycleA"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        assert_eq!(
            catalog.parent_chain_issues("effect", "MissingParentChild"),
            [Arc::<str>::from("MissingParentChild->NotInstalled")]
        );
        assert_eq!(
            catalog.parent_chain_issues("effect", "CycleA"),
            [Arc::<str>::from("cycle:CycleA->CycleB->CycleA")]
        );
    }

    #[test]
    fn retail_expression_audit_uses_authored_marker_and_supports_floor() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <const id="$Stacks" value="7"/>
                <const id="$Display" value="floor(*($Stacks 0.5))" evaluateAsExpression="1"/>
                <const id="$Sum" value="+($Stacks 2)" evaluateAsExpression="1"/>
                <const id="$Difference" value="-($Stacks 2)" evaluateAsExpression="1"/>
                <const id="$ActorText" value="AnimPlay Spell Spell"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        assert_eq!(
            catalog.numeric_expression_definitions(),
            [
                CatalogNumericExpressionDefinition {
                    id: Arc::from("$Difference"),
                    authored_value: Arc::from("-($Stacks 2)"),
                    resolved_value: Some(5.0),
                },
                CatalogNumericExpressionDefinition {
                    id: Arc::from("$Display"),
                    authored_value: Arc::from("floor(*($Stacks 0.5))"),
                    resolved_value: Some(3.0),
                },
                CatalogNumericExpressionDefinition {
                    id: Arc::from("$Sum"),
                    authored_value: Arc::from("+($Stacks 2)"),
                    resolved_value: Some(9.0),
                },
            ]
        );
    }

    #[test]
    fn structured_scalar_attributes_inherit_independently_until_removed() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CEffect default="1"><Chance value="1"/></CEffect>
                <CEffectDamage default="1">
                    <ImpactLocation Value="TargetUnitOrPoint"/>
                </CEffectDamage>
                <CEffectDamage default="1" id="StormDamage">
                    <ImpactLocation History="Damage"/>
                </CEffectDamage>
                <CEffectDamage id="DerivedSpell" parent="StormDamage">
                    <ImpactLocation Effect="SomeOtherEffect"/>
                </CEffectDamage>
                <CEffectDamage id="ClearedSpell" parent="DerivedSpell">
                    <ImpactLocation removed="1"/>
                </CEffectDamage>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let derived = catalog.effect("DerivedSpell").unwrap();
        assert_eq!(
            derived.scalar("ImpactLocation", "Value"),
            Some("TargetUnitOrPoint")
        );
        assert_eq!(derived.scalar("ImpactLocation", "History"), Some("Damage"));
        assert_eq!(
            derived.scalar("ImpactLocation", "Effect"),
            Some("SomeOtherEffect")
        );

        let cleared = catalog.effect("ClearedSpell").unwrap();
        assert_eq!(cleared.scalar("ImpactLocation", "Value"), None);
        assert_eq!(cleared.scalar("ImpactLocation", "History"), None);
        assert_eq!(cleared.scalar("ImpactLocation", "Effect"), None);
    }
    #[test]
    fn catalog_family_and_exact_class_defaults_feed_target_sort_resolution() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CTargetSort default="1"><WhichUnit Value="Unknown"/></CTargetSort>
                <CTargetSortDistance default="1"><UseRadius value="1"/></CTargetSortDistance>
                <CTargetSortDistance id="AnaDistance"><Descending value="1"/></CTargetSortDistance>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        let sort = catalog.target_sort("AnaDistance").unwrap();
        assert_eq!(sort.scalar("WhichUnit", "Value"), Some("Unknown"));
        assert_eq!(sort.scalar("UseRadius", "value"), Some("1"));
        assert_eq!(sort.scalar("Descending", "value"), Some("1"));
    }

    #[test]
    fn gameplay_catalog_refuses_unregistered_prefix_lookalikes() {
        assert!(GameplayCatalog::accepts("CAbilEffectTarget"));
        assert!(GameplayCatalog::accepts("CEffectDamage"));
        assert!(!GameplayCatalog::accepts("CAbilInvented"));
        assert!(!GameplayCatalog::accepts("CEffectInvented"));
        assert!(!GameplayCatalog::accepts("cabilEffectTarget"));

        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CAbilInvented id="ShouldNotLoad"/>
                <CEffectInvented id="ShouldNotLoadEither"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        assert_eq!(catalog.record_count(), 0);
    }

    #[test]
    fn corpus_presence_keeps_cross_family_ids_explicit() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CButton id="SharedRetailId"/>
                <CBehaviorBuff id="SharedRetailId"/>
                <CEffectSet id="OnlyEffect"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        assert!(!catalog.contains_record("ability", "SharedRetailId"));
        assert_eq!(
            catalog.families_containing_id("SharedRetailId"),
            [Arc::<str>::from("behavior"), Arc::<str>::from("button")]
        );
        assert_eq!(
            catalog.families_containing_id("OnlyEffect"),
            [Arc::<str>::from("effect")]
        );
    }

    #[test]
    fn behavior_lifecycle_and_stack_flags_are_source_driven() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CBehaviorBuff id="BaseBuff">
                    <Duration value="4"/><Period value="0.25"/>
                    <BehaviorFlags index="Permanent" value="1"/>
                    <BuffFlags index="RefreshStack" value="1"/>
                    <MaxStackCount value="20"/>
                    <InitialEffect value="Start"/><PeriodicEffect value="Tick"/>
                    <ExpireEffect value="Expired"/><FinalEffect value="Removed"/>
                    <CancelEffect value="Cancelled"/><EnableEffect value="Enabled"/>
                    <DisableEffect value="Disabled"/>
                    <RemoveValidatorArray value="KeepAlive"/>
                    <DisableValidatorArray value="KeepEnabled"/>
                    <Modification>
                        <AccelerationBonus value="1000"/>
                        <MoveSpeedBonus value="2"/>
                        <UnifiedMoveSpeedFactor value="0.25"/>
                        <MoveSpeedMinimum value="20"/>
                        <MoveSpeedMaximum value="20"/>
                        <VitalRegenArray index="Energy" value="-30"/>
                        <ModifyFlags index="DisableAbils" value="1"/>
                        <StateFlags index="Invulnerable" value="1"/>
                        <StateFlags index="Stasis" value="1"/>
                        <AbilLinkEnableArray value="AllowedAbility"/>
                        <AbilLinkDisableArray value="BlockedAbility"/>
                        <AbilClassEnableArray index="CAbilMove" value="1"/>
                        <AbilClassDisableArray index="CAbilAttack" value="1"/>
                    </Modification>
                </CBehaviorBuff>
                <CBehaviorBuff id="DerivedBuff" parent="BaseBuff">
                    <BehaviorFlags index="Permanent" removed="1"/>
                    <Modification>
                        <AbilLinkDisableArray index="0" removed="1"/>
                        <AbilClassDisableArray index="CAbilAttack" value="0"/>
                    </Modification>
                </CBehaviorBuff>
                <CBehaviorBuff id="EmptyCallbacks">
                    <InitialEffect value=""/><PeriodicEffect value=""/>
                    <ExpireEffect value=""/><FinalEffect value=""/>
                </CBehaviorBuff>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        let behavior = catalog.behavior_definition("DerivedBuff").unwrap();
        assert_eq!(behavior.duration, Some(4.0));
        assert_eq!(behavior.period, Some(0.25));
        assert_eq!(behavior.max_stack_count, 20);
        assert!(behavior.refresh_stack);
        assert!(!behavior.permanent);
        assert_eq!(behavior.initial_effect_id.as_deref(), Some("Start"));
        assert_eq!(behavior.periodic_effect_id.as_deref(), Some("Tick"));
        assert_eq!(behavior.expire_effect_id.as_deref(), Some("Expired"));
        assert_eq!(behavior.final_effect_id.as_deref(), Some("Removed"));
        assert_eq!(behavior.cancel_effect_id.as_deref(), Some("Cancelled"));
        assert_eq!(behavior.enable_effect_id.as_deref(), Some("Enabled"));
        assert_eq!(behavior.disable_effect_id.as_deref(), Some("Disabled"));
        assert_eq!(
            behavior.remove_validator_ids.as_ref(),
            [Arc::<str>::from("KeepAlive")]
        );
        assert_eq!(
            behavior.disable_validator_ids.as_ref(),
            [Arc::<str>::from("KeepEnabled")]
        );
        assert_eq!(
            behavior.state_flags.as_ref(),
            [Arc::<str>::from("Invulnerable"), Arc::<str>::from("Stasis")]
        );
        assert_eq!(behavior.acceleration_bonus, Some(1000.0));
        assert_eq!(behavior.move_speed_bonus, Some(2.0));
        assert_eq!(behavior.move_speed_factor, Some(0.25));
        assert_eq!(behavior.move_speed_minimum, Some(20.0));
        assert_eq!(behavior.move_speed_maximum, Some(20.0));
        assert_eq!(
            behavior.vital_regeneration.as_ref(),
            [(Arc::<str>::from("Energy"), -30.0)]
        );
        assert!(behavior.disable_abilities);
        assert_eq!(
            behavior.ability_link_enable_ids.as_ref(),
            [Arc::<str>::from("AllowedAbility")]
        );
        assert!(behavior.ability_link_disable_ids.is_empty());
        assert_eq!(
            behavior.ability_class_enable_ids.as_ref(),
            [Arc::<str>::from("CAbilMove")]
        );
        assert!(behavior.ability_class_disable_ids.is_empty());
        let empty = catalog.behavior_definition("EmptyCallbacks").unwrap();
        assert_eq!(empty.initial_effect_id, None);
        assert_eq!(empty.periodic_effect_id, None);
        assert_eq!(empty.expire_effect_id, None);
        assert_eq!(empty.final_effect_id, None);
        assert_eq!(empty.cancel_effect_id, None);
        assert_eq!(empty.enable_effect_id, None);
        assert_eq!(empty.disable_effect_id, None);
    }

    #[test]
    fn numeric_catalog_arrays_apply_indexed_overrides_and_removals() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CUnit id="BaseUnit">
                    <Radius value="1"/><SeparationRadius value="1"/>
                    <Speed value="4"/><Acceleration value="1000"/><Sight value="12"/>
                    <Mover value="MissileDefault"/>
                    <AbilArray Link="OldZero"/><AbilArray Link="OldOne"/>
                </CUnit>
                <CUnit id="DerivedUnit" parent="BaseUnit">
                    <AbilArray index="0" removed="1"/>
                    <AbilArray index="1" Link="ReplacementOne"/>
                    <AbilArray Link="AppendedTwo"/>
                </CUnit>
                <CBehaviorBuff id="BaseBehavior">
                    <RemoveValidatorArray value="OldValidatorZero"/>
                    <RemoveValidatorArray value="OldValidatorOne"/>
                </CBehaviorBuff>
                <CBehaviorBuff id="DerivedBehavior" parent="BaseBehavior">
                    <RemoveValidatorArray index="0" removed="1"/>
                    <RemoveValidatorArray index="1" value="ReplacementValidatorOne"/>
                </CBehaviorBuff>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let unit = catalog.unit_definition("DerivedUnit").unwrap();
        assert_eq!(unit.mover_id.as_deref(), Some("MissileDefault"));
        assert_eq!(
            unit.ability_ids.as_ref(),
            [
                Arc::<str>::from("ReplacementOne"),
                Arc::<str>::from("AppendedTwo")
            ]
        );
        let behavior = catalog.behavior_definition("DerivedBehavior").unwrap();
        assert_eq!(
            behavior.remove_validator_ids.as_ref(),
            [Arc::<str>::from("ReplacementValidatorOne")]
        );
    }

    #[test]
    fn mover_driven_missile_does_not_require_hero_locomotion_fields() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CUnit id="MISSILE">
                    <Radius value="0"/>
                    <SeparationRadius value="0"/>
                    <Mover value="MissileDefault"/>
                    <FlagArray index="Missile" value="1"/>
                </CUnit>
                <CUnit id="TestMissile" parent="MISSILE"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let missile = catalog.unit_definition("TestMissile").unwrap();
        assert_eq!(missile.mover_id.as_deref(), Some("MissileDefault"));
        assert_eq!(missile.speed, 0.0);
        assert_eq!(missile.acceleration, 0.0);
        assert_eq!(missile.sight, 0.0);
    }

    #[test]
    fn exact_intermediate_and_child_class_defaults_precede_named_parent_layers() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CAbil default="1"><Range value="1"/></CAbil>
                <CAbilEffect default="1"><Cost><Vital index="Energy"><Amount value="12"/></Vital></Cost></CAbilEffect>
                <CAbilEffectTarget default="1"><Arc value="360"/></CAbilEffectTarget>
                <CAbilEffectTarget id="BaseShot"><Range value="7"/></CAbilEffectTarget>
                <CAbilEffectTarget id="HeroShot" parent="BaseShot"><Effect value="Damage"/></CAbilEffectTarget>

                <CAccumulator default="1"><Scale value="1"/></CAccumulator>
                <CAccumulatorDistance default="1"><Scale value="2"/></CAccumulatorDistance>
                <CAccumulator id="BaseAccumulator"><Offset value="3"/></CAccumulator>
                <CAccumulatorDistance id="HeroDistance" parent="BaseAccumulator"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let ability = catalog.ability("HeroShot").unwrap();
        assert_eq!(
            ability.applied_class_default_chain(),
            [
                Arc::<str>::from("CAbil"),
                Arc::<str>::from("CAbilEffect"),
                Arc::<str>::from("CAbilEffectTarget"),
            ]
        );
        assert_eq!(ability.scalar("Cost.Vital.Amount", "value"), Some("12"));
        assert_eq!(ability.scalar("Arc", "value"), Some("360"));
        assert_eq!(ability.scalar("Range", "value"), Some("7"));
        assert_eq!(ability.scalar("Effect", "value"), Some("Damage"));

        let accumulator = catalog.accumulator("HeroDistance").unwrap();
        assert_eq!(
            accumulator.applied_class_default_chain(),
            [
                Arc::<str>::from("CAccumulator"),
                Arc::<str>::from("CAccumulatorDistance"),
            ]
        );
        assert_eq!(accumulator.scalar("Scale", "value"), Some("2"));
        assert_eq!(accumulator.scalar("Offset", "value"), Some("3"));
    }

    #[test]
    fn requirement_node_uses_its_independent_retail_engine_root() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CRequirement default="1"><Use value="RequirementRoot"/></CRequirement>
                <CRequirementNode default="1"><Use value="NodeRoot"/></CRequirementNode>
                <CRequirementAnd default="1"><Compare value="AndDefault"/></CRequirementAnd>
                <CRequirementAnd id="HeroRequirement"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let requirement = catalog.resolve("requirement", "HeroRequirement").unwrap();
        assert_eq!(
            requirement.applied_class_default_chain(),
            [
                Arc::<str>::from("CRequirementNode"),
                Arc::<str>::from("CRequirementAnd"),
            ]
        );
        assert_eq!(requirement.scalar("Use", "value"), Some("NodeRoot"));
        assert_eq!(requirement.scalar("Compare", "value"), Some("AndDefault"));
        assert_ne!(requirement.scalar("Use", "value"), Some("RequirementRoot"));
    }

    #[test]
    fn kinetic_definition_preserves_exact_authored_operation_and_links() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CKinetic default="1"><Cycles value="1"/></CKinetic>
                <CKineticRotate default="1"><Duration value="1.25"/></CKineticRotate>
                <CKineticRotate id="TwinCleaveOrbit">
                    <Cycles value="2"/><Yaw value="-360"/>
                    <Around Effect="TwinCleaveCenter" Value="TargetPoint"/>
                    <ValidatorArray value="CasterAlive"/>
                </CKineticRotate>
                <CKineticSet id="TwinCleaveSet">
                    <KineticArray value="TwinCleaveOrbit"/>
                    <KineticArray value="TwinCleaveOffset"/>
                </CKineticSet>
                <CAbilEffectInstant id="Army"><ProducedUnitArray value="Ghoul"/></CAbilEffectInstant>
                <CAbilArmMagazine id="GhoulMagazine">
                    <InfoArray index="Ammo1" Unit="Ghoul"/>
                    <EffectArray index="Launch" value="TrackGhoul"/>
                    <MaxCount value="6"/>
                </CAbilArmMagazine>
                <CAbilArmMagazine id="MasterGhoulMagazine" parent="GhoulMagazine">
                    <InfoArray index="Ammo1" Distance="1"/>
                </CAbilArmMagazine>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let rotate = catalog.kinetic_definition("TwinCleaveOrbit").unwrap();
        assert_eq!(rotate.cycles, Some(2.0));
        assert_eq!(rotate.duration, Some(1.25));
        assert_eq!(
            rotate.validator_ids.as_ref(),
            [Arc::<str>::from("CasterAlive")]
        );
        let KineticOperationGameplayDefinition::Rotate { around, yaw } = rotate.operation else {
            panic!("expected CKineticRotate");
        };
        assert_eq!(yaw, -360.0);
        assert_eq!(around.effect_id.as_deref(), Some("TwinCleaveCenter"));
        assert_eq!(around.value.as_ref(), "TargetPoint");

        let set = catalog.kinetic_definition("TwinCleaveSet").unwrap();
        let KineticOperationGameplayDefinition::Set { kinetic_ids } = set.operation else {
            panic!("expected CKineticSet");
        };
        assert_eq!(
            kinetic_ids.as_ref(),
            [
                Arc::<str>::from("TwinCleaveOrbit"),
                Arc::<str>::from("TwinCleaveOffset"),
            ]
        );
        assert_eq!(
            catalog.ability_produced_unit_ids("Army").as_ref(),
            [Arc::<str>::from("Ghoul")]
        );
        let magazine = catalog.arm_magazine_definition("GhoulMagazine").unwrap();
        assert_eq!(magazine.ammo_unit_ids.as_ref(), [Arc::<str>::from("Ghoul")]);
        assert_eq!(magazine.launch_effect_id.as_deref(), Some("TrackGhoul"));
        assert_eq!(magazine.maximum_count, Some(6));
        let mastery = catalog
            .arm_magazine_definition("MasterGhoulMagazine")
            .unwrap();
        assert_eq!(mastery.ammo_unit_ids.as_ref(), [Arc::<str>::from("Ghoul")]);
        assert_eq!(mastery.launch_effect_id.as_deref(), Some("TrackGhoul"));
    }

    #[test]
    fn kinetic_definition_preserves_authenticated_constructor_defaults() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CKinetic default="1"><Chance value="1"/></CKinetic>
                <CKineticFollow default="1"/>
                <CKineticRotate default="1"/>
                <CKineticDistance default="1"/>
                <CKineticTranslate default="1"/>
                <CKineticFollow id="ImplicitFollow"/>
                <CKineticRotate id="ImplicitRotate"><Yaw value="90"/></CKineticRotate>
                <CKineticDistance id="ImplicitDistance"><Distance value="2"/></CKineticDistance>
                <CKineticTranslate id="ImplicitTranslate"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let follow = catalog.kinetic_definition("ImplicitFollow").unwrap();
        let KineticOperationGameplayDefinition::Follow { where_location, .. } = follow.operation
        else {
            panic!("expected CKineticFollow");
        };
        assert_eq!(where_location.value.as_ref(), "Unknown");
        assert!(where_location.effect_id.is_none());

        let rotate = catalog.kinetic_definition("ImplicitRotate").unwrap();
        let KineticOperationGameplayDefinition::Rotate { around, yaw } = rotate.operation else {
            panic!("expected CKineticRotate");
        };
        assert_eq!(around.value.as_ref(), "Unknown");
        assert!(around.effect_id.is_none());
        assert_eq!(yaw, 90.0);

        let distance = catalog.kinetic_definition("ImplicitDistance").unwrap();
        let KineticOperationGameplayDefinition::Distance {
            away_from,
            distance,
        } = distance.operation
        else {
            panic!("expected CKineticDistance");
        };
        assert_eq!(away_from.value.as_ref(), "Unknown");
        assert!(away_from.effect_id.is_none());
        assert_eq!(distance, 2.0);

        let translate = catalog.kinetic_definition("ImplicitTranslate").unwrap();
        let KineticOperationGameplayDefinition::Translate {
            x_offset,
            y_offset,
            z_offset,
            apply_as_velocity,
        } = translate.operation
        else {
            panic!("expected CKineticTranslate");
        };
        assert_eq!(x_offset, 0.0);
        assert_eq!(y_offset, 0.0);
        assert_eq!(z_offset, 0.0);
        assert!(!apply_as_velocity);
    }

    #[test]
    fn catalog_reference_numbers_follow_exact_numeric_and_named_indexes() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CEffectDamage id="IndexedDamage">
                    <MultiplicativeModifierArray index="0" Modifier="1.5"/>
                    <LeechFlatModifierArray index="OverwhelmingPowerProc" Modifier="0.25"/>
                </CEffectDamage>
                <CEffectEnumArea id="IndexedArea">
                    <AreaArray index="0" Radius="3.75"/>
                    <Chance value="not-a-number"/>
                </CEffectEnumArea>
                <CAbilEffect default="1"><Cost><Cooldown Location="Unit"/></Cost></CAbilEffect>
                <CAbilEffectTarget id="IndexedAbility">
                    <Cost><Cooldown TimeUse="8"/><Vital index="Energy" value="40"/></Cost>
                </CAbilEffectTarget>
                <CEffectCreateHealer id="ImplicitHealer"/>
                <CBehaviorBuff id="ImplicitBuff"/>
                <CWeapon id="IndexedWeapon"><Period value="1.25"/></CWeapon>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        assert_eq!(
            catalog.catalog_reference_number(
                "Effect,IndexedDamage,MultiplicativeModifierArray[0].Modifier"
            ),
            Some(1.5)
        );
        assert_eq!(
            catalog.catalog_reference_number(
                "Effect,IndexedDamage,LeechFlatModifierArray[OverwhelmingPowerProc].Modifier"
            ),
            Some(0.25)
        );
        assert_eq!(
            catalog.catalog_reference_number("Effect,IndexedArea,AreaArray[0].Radius"),
            Some(3.75)
        );
        assert_eq!(
            catalog.catalog_reference_number("Abil,IndexedAbility,Cost.Vital[Energy]"),
            Some(40.0)
        );
        assert_eq!(
            catalog.catalog_reference_number("Abil,IndexedAbility,Cost[0].Cooldown.TimeUse"),
            Some(8.0)
        );
        assert_eq!(
            catalog.catalog_reference_number("Weapon,IndexedWeapon,Period"),
            Some(1.25)
        );
        assert_eq!(
            catalog.catalog_reference_number_resolution("Abil,IndexedAbility,Cost.Charge.CountMax"),
            CatalogReferenceNumberResolution::ResolvedEngineDefault(0.0)
        );
        assert_eq!(
            catalog.catalog_reference_number_resolution("Effect,ImplicitHealer,RechargeVitalRate"),
            CatalogReferenceNumberResolution::ResolvedEngineDefault(0.0)
        );
        assert_eq!(
            catalog.catalog_reference_number_resolution(
                "Behavior,ImplicitBuff,Modification.DamageDealtFraction[Ability]"
            ),
            CatalogReferenceNumberResolution::ResolvedEngineDefault(0.0)
        );
        assert_eq!(
            catalog.catalog_reference_number("Effect,IndexedArea,AreaArray[1].Radius"),
            None
        );
        assert_eq!(
            catalog.catalog_reference_number("Effect,IndexedArea,AreaArray[].Radius"),
            None
        );
        assert_eq!(
            catalog
                .catalog_reference_number_resolution("Actor,Guide,Scale")
                .status(),
            "unsupportedFamily"
        );
        assert_eq!(
            catalog
                .catalog_reference_number_resolution("Effect,Missing,Amount")
                .status(),
            "missingRecord"
        );
        assert_eq!(
            catalog
                .catalog_reference_number_resolution("Effect,IndexedArea,Missing")
                .status(),
            "missingAuthoredValue"
        );
        assert_eq!(
            catalog
                .catalog_reference_number_resolution("Effect,IndexedArea,Chance")
                .status(),
            "nonNumericAuthoredValue"
        );
        assert_eq!(
            catalog
                .catalog_reference_number_resolution("Effect,IndexedArea")
                .status(),
            "malformedReference"
        );
    }

    #[test]
    fn talent_preserves_fieldless_catalog_and_fielded_string_replacements() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CHero id="Mage"><Unit value="MageUnit"/><TalentTreeArray Talent="LongBolt" Tier="1" Column="1"/></CHero>
                <CUnit id="MageUnit"/>
                <CTalent id="LongBolt">
                    <AbilityModificationArray>
                        <Modifications>
                            <Type value="CatalogReplacement"/><Catalog value="Mover"/>
                            <Entry value="BoltMover"/><StringReplacement value="LongBoltMover"/>
                        </Modifications>
                        <Modifications>
                            <Type value="StringReplacement"/><Catalog value="Unit"/>
                            <Entry value="BoltMissile"/><Field value="Mover"/>
                            <StringReplacement value="LongBoltMover"/>
                        </Modifications>
                    </AbilityModificationArray>
                </CTalent>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }

        let hero = catalog.hero_definition("Mage", "MageUnit").unwrap();
        let modifications = &hero.talents[0].ability_modifications;
        assert_eq!(modifications.len(), 2);
        assert!(modifications[0].field.is_empty());
        assert_eq!(
            modifications[0].string_replacement.as_deref(),
            Some("LongBoltMover")
        );
        assert_eq!(modifications[1].field.as_ref(), "Mover");
        assert_eq!(
            modifications[1].string_replacement.as_deref(),
            Some("LongBoltMover")
        );
    }

    #[test]
    fn frostbolt_range_talent_preserves_actor_effect_and_mover_catalog_changes() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <const id="$FrostboltRange" value="11"/>
                <const id="$RangeModifier" value="0.3"/>
                <const id="$RangeIncrease" value="*($FrostboltRange $RangeModifier)" evaluateAsExpression="1"/>
                <CHero id="Jaina">
                    <Unit value="HeroJaina"/>
                    <TalentTreeArray Talent="JainaFrostboltWintersReach" Tier="1" Column="1"/>
                </CHero>
                <CUnit id="HeroJaina"/>
                <CActorQuad id="JainaFrostboltGuide">
                    <Height value="$FrostboltRange"/>
                    <Width value="1"/>
                </CActorQuad>
                <CEffectLaunchMissile id="JainaFrostboltLaunchMissile">
                    <ImpactLocation>
                        <ProjectionDistanceScale value="$FrostboltRange"/>
                    </ImpactLocation>
                </CEffectLaunchMissile>
                <CMoverMissile id="JainaFrostboltMissile"/>
                <CMoverMissile id="JainaFrostboltWintersReachMissile"/>
                <CTalent id="JainaFrostboltWintersReach">
                    <AbilityModificationArray>
                        <Modifications>
                            <Type value="FlatModification"/><Catalog value="Actor"/>
                            <Entry value="JainaFrostboltGuide"/><Field value="Height"/>
                            <Value value="$RangeIncrease"/>
                        </Modifications>
                        <Modifications>
                            <Type value="CatalogReplacement"/><Catalog value="Mover"/>
                            <Entry value="JainaFrostboltMissile"/>
                            <StringReplacement value="JainaFrostboltWintersReachMissile"/>
                        </Modifications>
                        <Modifications>
                            <Type value="FlatModification"/><Catalog value="Effect"/>
                            <Entry value="JainaFrostboltLaunchMissile"/>
                            <Field value="ImpactLocation.ProjectionDistanceScale"/>
                            <Value value="$RangeIncrease"/>
                        </Modifications>
                    </AbilityModificationArray>
                </CTalent>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = crate::CatalogResolver::default();
        resolver.push(&records);

        let hero = resolver
            .hero_gameplay_definition("Jaina", "HeroJaina")
            .unwrap();
        let modifications = &hero.talents[0].ability_modifications;
        let actor = modifications
            .iter()
            .find(|modification| modification.catalog.as_deref() == Some("Actor"))
            .unwrap();
        assert_eq!(actor.field.as_ref(), "Height");
        assert!((actor.value.unwrap() - 3.3).abs() < 0.0001);
        assert_eq!(actor.base_value, Some(11.0));

        let mover = modifications
            .iter()
            .find(|modification| modification.catalog.as_deref() == Some("Mover"))
            .unwrap();
        assert!(mover.field.is_empty());
        assert_eq!(
            mover.string_replacement.as_deref(),
            Some("JainaFrostboltWintersReachMissile")
        );

        let effect = modifications
            .iter()
            .find(|modification| modification.catalog.as_deref() == Some("Effect"))
            .unwrap();
        assert!((effect.value.unwrap() - 3.3).abs() < 0.0001);
        assert_eq!(effect.base_value, Some(11.0));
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
