use crate::gameplay_catalog::{GameplayCatalog, ResolvedGameplayRecord};
use hots_formats::stormmap::CatalogNode;
use std::{collections::HashSet, sync::Arc};

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogNumber {
    /// Exact authored GameData expression. Keep it even when the current
    /// constant layer can resolve it so replay/build audits remain possible.
    pub authored: Arc<str>,
    pub resolved: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectAreaNumberDefinition {
    pub base: Option<CatalogNumber>,
    pub accumulators: Arc<[EffectCatalogAccumulatorDefinition]>,
}

/// The same authored number/AccumulatorArray structure is used outside search
/// areas, including damage, healing and fractional vital changes.
pub type EffectNumberDefinition = EffectAreaNumberDefinition;

#[derive(Debug, Clone, PartialEq)]
pub struct EffectAreaDefinition {
    pub catalog_index: Arc<str>,
    pub effect_id: Option<Arc<str>>,
    pub facing_adjustment: Option<EffectAreaNumberDefinition>,
    pub arc: Option<EffectAreaNumberDefinition>,
    pub inner_radius: Option<EffectAreaNumberDefinition>,
    pub radius: Option<EffectAreaNumberDefinition>,
    pub radius_bonus: Option<EffectAreaNumberDefinition>,
    pub candidate_radius_multiplier: Option<EffectAreaNumberDefinition>,
    pub rectangle_width: Option<EffectAreaNumberDefinition>,
    pub rectangle_height: Option<EffectAreaNumberDefinition>,
    pub max_count: Option<EffectAreaNumberDefinition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectLocationDefinition {
    pub reference: EffectLocationReferenceDefinition,
    pub offset_start: Option<EffectLocationReferenceDefinition>,
    pub offset_end: Option<EffectLocationReferenceDefinition>,
    pub projection_source_value: Option<Arc<str>>,
    pub projection_target_value: Option<Arc<str>>,
    pub projection_multiplier: Option<CatalogNumber>,
    pub projection_angle: Option<CatalogNumber>,
    pub projection_distance_scale: Option<CatalogNumber>,
    pub post_projection_offset_scale: Option<CatalogNumber>,
    pub uses_line_dash: bool,
    pub mouse_pos_player: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectSwitchCaseDefinition {
    pub validator_id: Option<Arc<str>>,
    pub effect_id: Arc<str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectVitalChangeDefinition {
    pub vital: Arc<str>,
    pub change: Option<CatalogNumber>,
    pub change_fraction: Option<CatalogNumber>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectCooldownChangeDefinition {
    pub ability_id: Arc<str>,
    pub command: Arc<str>,
    pub operation: Arc<str>,
    pub time: CatalogNumber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectUnitReferenceDefinition {
    pub effect_id: Option<Arc<str>>,
    pub value: Arc<str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectLocationReferenceDefinition {
    pub effect_id: Option<Arc<str>>,
    pub value: Arc<str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectOffsetDefinition {
    pub location: EffectLocationReferenceDefinition,
    pub vector_start: EffectLocationReferenceDefinition,
    pub vector_end: EffectLocationReferenceDefinition,
    pub offset_type: Arc<str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackedUnitOperation {
    Add,
    Remove,
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EffectCatalogAccumulatorKind {
    Token {
        token_id: Option<Arc<str>>,
    },
    Distance {
        start_location: EffectLocationDefinition,
        end_location: EffectLocationDefinition,
    },
    Timed {
        timestamp_behavior: Option<Arc<str>>,
        offset_start_loop: Option<CatalogNumber>,
        step_loops: Option<CatalogNumber>,
        multiplier_per_step: Option<CatalogNumber>,
        max_step_count: Option<CatalogNumber>,
        crit_step: Option<CatalogNumber>,
    },
    Vitals {
        unit_source: EffectUnitReferenceDefinition,
        ratio: Option<CatalogNumber>,
        missing: Option<bool>,
        vital_type: Option<Arc<str>>,
        modification_type: Option<Arc<str>>,
        clamp_to_max_vital_for_fractional_damage: Option<bool>,
    },
    TrackedUnitCount {
        tracker_unit: Option<Arc<str>>,
        tracking_behavior: Option<Arc<str>>,
        tracked_unit_validators: Arc<[Arc<str>]>,
        tracked_unit_filters: Option<Arc<str>>,
    },
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectCatalogAccumulatorDefinition {
    pub accumulator_id: Arc<str>,
    pub catalog_class: Arc<str>,
    pub unit_source: Arc<str>,
    pub application_rule: Arc<str>,
    pub scale: CatalogNumber,
    pub offset: CatalogNumber,
    pub minimum: Option<CatalogNumber>,
    pub maximum: Option<CatalogNumber>,
    pub kind: EffectCatalogAccumulatorKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectCatalogModificationDefinition {
    pub reference: Arc<str>,
    pub operation: Arc<str>,
    pub value: CatalogNumber,
    pub base_value: Option<CatalogNumber>,
    pub accumulators: Arc<[EffectCatalogAccumulatorDefinition]>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EffectOperation {
    Set {
        effects: Arc<[Arc<str>]>,
    },
    Damage {
        amount: Option<EffectNumberDefinition>,
        vital_fraction_max: Arc<[EffectVitalChangeDefinition]>,
        kill: bool,
        impact_location: Option<Arc<str>>,
    },
    Heal {
        impact_unit: Arc<str>,
        vital: Arc<str>,
        amount: Option<EffectNumberDefinition>,
        fraction_of_maximum: Option<EffectNumberDefinition>,
        final_effect_id: Option<Arc<str>>,
    },
    ApplyBehavior {
        behavior_id: Arc<str>,
        which_unit: Arc<str>,
        count: u32,
        /// Effective CEffectApplyBehavior.Duration, but only when the authored
        /// `Flags[UseDuration]` bit is active. Otherwise CBehavior.Duration is
        /// authoritative.
        duration: Option<CatalogNumber>,
    },
    RemoveBehavior {
        behavior_id: Arc<str>,
        which_unit: Arc<str>,
    },
    TransferBehavior {
        behavior_id: Arc<str>,
        launch_unit: EffectUnitReferenceDefinition,
        impact_unit: EffectUnitReferenceDefinition,
        count: Option<CatalogNumber>,
        copy: bool,
        preserve: bool,
    },
    CreateUnit {
        unit_id: Arc<str>,
        count: u32,
        which_location: Arc<str>,
        spawn_effect_id: Option<Arc<str>>,
        spawn_range: Option<CatalogNumber>,
    },
    CreatePersistent {
        initial_effect_id: Option<Arc<str>>,
        periodic_effect_ids: Arc<[Arc<str>]>,
        periodic_validator_ids: Arc<[Arc<str>]>,
        final_effect_id: Option<Arc<str>>,
        initial_delay: Option<CatalogNumber>,
        expire_delay: Option<CatalogNumber>,
        period_count: Option<u32>,
        periods: Arc<[CatalogNumber]>,
        which_location: Arc<str>,
        persist_until_destroyed: bool,
        channeled: bool,
    },
    DestroyPersistent {
        persistent_effect_id: Option<Arc<str>>,
        count: u32,
        radius: Option<CatalogNumber>,
        which_location: Arc<str>,
    },
    ModifyBehaviorDuration {
        behavior_id: Arc<str>,
        operation: Arc<str>,
        value: CatalogNumber,
    },
    ApplyForce {
        which_unit: Arc<str>,
        which_location: Arc<str>,
        amount: CatalogNumber,
        allow_unpathable: bool,
    },
    ApplyKinetic {
        kinetic_id: Arc<str>,
        impact_unit: Arc<str>,
    },
    RemoveKinetic {
        kinetic_id: Arc<str>,
        impact_unit: Arc<str>,
    },
    UseMagazine {
        target_location: Arc<str>,
        ammo_effect_id: Option<Arc<str>>,
    },
    CancelOrder {
        which_unit: Arc<str>,
    },
    AbortMissile {
        which_unit: EffectUnitReferenceDefinition,
    },
    ApplyOffset {
        effect_id: Arc<str>,
        source_offset: EffectOffsetDefinition,
        target_offset: EffectOffsetDefinition,
    },
    ModifyPlayer {
        which_player: Arc<str>,
        catalog_modifications: Arc<[EffectCatalogModificationDefinition]>,
        cooldown_changes: Arc<[EffectCooldownChangeDefinition]>,
    },
    ModifyCatalogNumeric {
        which_player: Arc<str>,
        catalog_modifications: Arc<[EffectCatalogModificationDefinition]>,
    },
    SearchArea {
        areas: Arc<[EffectAreaDefinition]>,
        filters: Option<Arc<str>>,
        include_units: Arc<[EffectUnitReferenceDefinition]>,
        exclude_units: Arc<[EffectUnitReferenceDefinition]>,
        min_count: Option<CatalogNumber>,
        max_count: CatalogNumber,
        recycle_count: Option<CatalogNumber>,
        min_count_error: Option<Arc<str>>,
        launch_location: EffectLocationDefinition,
        impact_location: EffectLocationDefinition,
        search_flags: Arc<[Arc<str>]>,
        target_sort_ids: Arc<[Arc<str>]>,
        target_sort_request_count: Option<CatalogNumber>,
        target_sort_request_percentage: Option<CatalogNumber>,
    },
    LaunchMissile {
        ammo_unit_id: Option<Arc<str>>,
        /// `CEffectLaunchMissileAdvanced` moves an existing unit (normally the
        /// caster) through a mover instead of creating an `AmmoUnit`. HotS uses
        /// this for leaps, dashes and swaps such as Hanzo's Natural Agility.
        launches_source_unit: bool,
        mover_ids: Arc<[Arc<str>]>,
        launch_effect_id: Option<Arc<str>>,
        impact_effect_id: Option<Arc<str>>,
        search_effect_id: Option<Arc<str>>,
        mesh_collision_effect_id: Option<Arc<str>>,
        mesh_collision_response: Option<Arc<str>>,
        impact_location: Option<Arc<str>>,
        projection_angle: Option<CatalogNumber>,
        projection_distance: Option<CatalogNumber>,
    },
    RedirectMissile {
        which_unit: Arc<str>,
        impact_location: Option<Arc<str>>,
        projection_angle: Option<CatalogNumber>,
        projection_distance: Option<CatalogNumber>,
    },
    Switch {
        cases: Arc<[EffectSwitchCaseDefinition]>,
        default_effect_id: Option<Arc<str>>,
    },
    ModifyUnit {
        impact_unit: Arc<str>,
        vital_changes: Arc<[EffectVitalChangeDefinition]>,
        cooldown_changes: Arc<[EffectCooldownChangeDefinition]>,
        facing_location: Option<Arc<str>>,
        facing_type: Option<Arc<str>>,
    },
    IssueOrder {
        which_unit: Arc<str>,
        ability_id: Arc<str>,
        command: Arc<str>,
        target: Arc<str>,
        effect_id: Option<Arc<str>>,
    },
    Teleport {
        which_unit: Arc<str>,
        target_location: Arc<str>,
    },
    Tracker {
        operation: TrackedUnitOperation,
        behavior_id: Arc<str>,
        tracker_unit: Arc<str>,
        tracked_unit: Arc<str>,
    },
    EnumerateTrackedUnits {
        behavior_id: Arc<str>,
        tracker_unit: Arc<str>,
        effect_id: Arc<str>,
    },
    Token {
        token_id: Arc<str>,
        value: i32,
        operation: Arc<str>,
        which_unit: Arc<str>,
    },
    Other,
}

#[derive(Debug, Clone)]
pub struct EffectNodeDefinition {
    pub id: Arc<str>,
    pub class: Arc<str>,
    pub operation: EffectOperation,
    pub chance: Option<CatalogNumber>,
    /// All referenced validators needed by the node and its conditional parts.
    /// This dependency list must never be used as an unconditional cast gate.
    pub validator_ids: Arc<[Arc<str>]>,
    /// Conditions on executing this node, excluding critical-hit, score,
    /// damage-modifier, leech and individual-area conditions.
    pub execution_validator_ids: Arc<[Arc<str>]>,
    pub effect_dependencies: Arc<[Arc<str>]>,
    pub behavior_dependencies: Arc<[Arc<str>]>,
    pub unit_dependencies: Arc<[Arc<str>]>,
    /// Lossless effective record after parent inheritance and active mod
    /// overlays. Typed fields above are the fast runtime view; this source is
    /// retained for less common HotS operations instead of inventing defaults.
    pub source: ResolvedGameplayRecord,
}

#[derive(Debug, Clone)]
pub struct EffectGraphDefinition {
    pub root_effect_id: Arc<str>,
    pub nodes: Arc<[EffectNodeDefinition]>,
    pub missing_effect_ids: Arc<[Arc<str>]>,
}

impl EffectGraphDefinition {
    pub fn node(&self, id: &str) -> Option<&EffectNodeDefinition> {
        self.nodes
            .iter()
            .find(|node| node.id.eq_ignore_ascii_case(id))
    }
}

impl GameplayCatalog {
    /// Compiles the complete effect dependency closure rooted at an authored
    /// CAbil effect. This follows retail links (sets, missiles, searches,
    /// persistents, switches and spawn callbacks) and never substitutes a
    /// hero-specific Rust implementation.
    pub fn compile_effect_graph(&self, root_effect_id: &str) -> Option<EffectGraphDefinition> {
        self.compile_effect_graph_with_catalog_reference_resolver(root_effect_id, &|reference| {
            self.catalog_reference_number(reference)
        })
    }

    /// Compile the graph while resolving CEffectModifyCatalogNumeric bases
    /// through the caller's exact retail catalog indexes.  GameplayCatalog
    /// remains the default authority; CatalogResolver extends that authority
    /// only to its explicitly registered Actor/Shape/Armor families.
    pub fn compile_effect_graph_with_catalog_reference_resolver<F>(
        &self,
        root_effect_id: &str,
        catalog_reference_number: &F,
    ) -> Option<EffectGraphDefinition>
    where
        F: Fn(&str) -> Option<f32>,
    {
        self.effect(root_effect_id)?;
        let mut pending = vec![Arc::<str>::from(root_effect_id)];
        let mut seen = HashSet::<String>::new();
        let mut missing = Vec::<Arc<str>>::new();
        let mut nodes = Vec::<EffectNodeDefinition>::new();

        while let Some(effect_id) = pending.pop() {
            let key = effect_id.to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let Some(record) = self.effect(&effect_id) else {
                missing.push(effect_id);
                continue;
            };
            let node = compile_effect_node(self, record, catalog_reference_number);
            // CBehavior callbacks are part of the same retail execution graph
            // even though the XML links cross catalog families.  Include them
            // now so periodic/expire/final effects never require a later CASC
            // lookup or a hero-specific implementation.
            for behavior_id in node.behavior_dependencies.iter() {
                let Some(behavior) = self.behavior_definition(behavior_id) else {
                    continue;
                };
                for dependency in [
                    behavior.initial_effect_id,
                    behavior.periodic_effect_id,
                    behavior.expire_effect_id,
                    behavior.final_effect_id,
                ]
                .into_iter()
                .flatten()
                .rev()
                {
                    if !seen.contains(&dependency.to_ascii_lowercase()) {
                        pending.push(dependency);
                    }
                }
            }
            for dependency in node.effect_dependencies.iter().rev() {
                if !seen.contains(&dependency.to_ascii_lowercase()) {
                    pending.push(dependency.clone());
                }
            }
            nodes.push(node);
        }

        Some(EffectGraphDefinition {
            root_effect_id: Arc::from(root_effect_id),
            nodes: nodes.into(),
            missing_effect_ids: missing.into(),
        })
    }
}

fn compile_effect_node<F>(
    catalog: &GameplayCatalog,
    source: ResolvedGameplayRecord,
    catalog_reference_number: &F,
) -> EffectNodeDefinition
where
    F: Fn(&str) -> Option<f32>,
{
    let effect_dependencies = effect_dependencies(catalog, &source);
    let mut execution_validator_ids = scalar_dependency_values(&source, |path, attribute| {
        matches!(path, "Validator" | "TeleportValidator" | "ImpactUnitValidator")
            && attribute.eq_ignore_ascii_case("value")
    });
    execution_validator_ids.extend(ordered_values(&source, "ValidatorArray", "value"));
    let mut execution_seen = HashSet::new();
    execution_validator_ids.retain(|id| execution_seen.insert(id.to_ascii_lowercase()));
    let mut validator_ids = scalar_dependency_values(&source, |path, attribute| {
        matches!(
            path,
            "Validator"
                | "TeleportValidator"
                | "ImpactUnitValidator"
                | "LeechValidator"
                | "SnapshotValidator"
                | "MultiplicativeModifierArray.Validator"
        ) && attribute.eq_ignore_ascii_case("value")
    });
    let mut seen_validator_ids = validator_ids
        .iter()
        .map(|value| value.to_ascii_lowercase())
        .collect::<HashSet<_>>();
    // A switch case validator controls selection of that one branch. It is
    // intentionally absent here: CaseArray.Validator is not a validator for
    // the CEffectSwitch node itself.
    for (path, attribute) in [
        ("ValidatorArray", "value"),
        ("CritValidatorArray", "value"),
        ("AmountScoreArray", "Validator"),
        ("FlatModifierArray", "Validator"),
        ("MultiplicativeModifierArray", "Validator"),
        ("AreaArray", "Validator"),
        ("LeechFlatModifierArray", "Validator"),
        ("LeechMultiplicativeModifierArray", "Validator"),
        ("LeechScoreArray", "Validator"),
        ("VitalArray.ScoreArray", "Validator"),
    ] {
        for (_, node) in source.effective_numeric_array_nodes_at(path) {
            let Some(value) = node.attribute(attribute).filter(|value| !value.is_empty()) else {
                continue;
            };
            if seen_validator_ids.insert(value.to_ascii_lowercase()) {
                validator_ids.push(Arc::from(value));
            }
        }
    }

    let behavior_dependency_path = if source.class.eq_ignore_ascii_case("CEffectApplyBehavior")
        || source
            .class
            .eq_ignore_ascii_case("CEffectModifyBehaviorBuffDuration")
        || source.class.eq_ignore_ascii_case("CEffectTransferBehavior")
    {
        Some("Behavior")
    } else if source.class.eq_ignore_ascii_case("CEffectRemoveBehavior")
        || matches!(
            source.class.as_ref(),
            "CEffectAddTrackedUnit"
                | "CEffectRemoveTrackedUnit"
                | "CEffectClearTrackedUnits"
                | "CEffectEnumTrackedUnits"
        )
    {
        Some("BehaviorLink")
    } else {
        None
    };
    let mut behavior_dependencies = behavior_dependency_path
        .map(|dependency_path| {
            scalar_dependency_values(&source, |path, attribute| {
                path.eq_ignore_ascii_case(dependency_path)
                    && attribute.eq_ignore_ascii_case("value")
            })
        })
        .unwrap_or_default();
    let unit_dependency_path = match source.class.as_ref() {
        "CEffectCreateUnit" => Some("SpawnUnit"),
        "CEffectLaunchMissile" | "CEffectLaunchMissileAdvanced" => Some("AmmoUnit"),
        _ => None,
    };
    let unit_dependencies = unit_dependency_path
        .map(|dependency_path| {
            scalar_dependency_values(&source, |path, attribute| {
                path.eq_ignore_ascii_case(dependency_path)
                    && attribute.eq_ignore_ascii_case("value")
            })
        })
        .unwrap_or_default();
    // A CUnit spawned by CreateUnit/LaunchMissile enters the world with its
    // effective BehaviorArray already attached.  Treat those authored links
    // as dependencies of the spawning effect so their lifecycle callbacks are
    // compiled into this same closed graph.  This keeps summoned creatures,
    // wards and missile-units on the same data path as hero-owned behaviors.
    let mut seen_behavior_dependencies = behavior_dependencies
        .iter()
        .map(|behavior_id| behavior_id.to_ascii_lowercase())
        .collect::<HashSet<_>>();
    for unit_id in unit_dependencies.iter() {
        let Some(unit) = catalog.unit_definition(unit_id) else {
            continue;
        };
        for behavior_id in unit.behavior_ids.iter() {
            if seen_behavior_dependencies.insert(behavior_id.to_ascii_lowercase()) {
                behavior_dependencies.push(behavior_id.clone());
            }
        }
    }

    let operation = if source.class.eq_ignore_ascii_case("CEffectSet") {
        EffectOperation::Set {
            effects: ordered_values(&source, "EffectArray", "value").into(),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectDamage") {
        EffectOperation::Damage {
            amount: effect_number(catalog, &source, "Amount"),
            vital_fraction_max: indexed_value_changes(
                catalog,
                &source,
                "VitalFractionMax",
                "value",
                true,
            )
            .into(),
            kill: source
                .nodes_at("Flags")
                .any(|node| node.attribute("index") == Some("Kill") && truthy(node)),
            impact_location: nested_scalar(&source, "ImpactLocation", "Value", "value")
                .or_else(|| source.scalar("ImpactLocation", "Value"))
                .map(Arc::from),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectCreateHealer") {
        EffectOperation::Heal {
            impact_unit: Arc::from(
                source
                    .scalar("ImpactUnit", "Value")
                    .or_else(|| source.scalar("ImpactUnit", "value"))
                    .unwrap_or("Target"),
            ),
            vital: Arc::from(source.scalar("RechargeVital", "value").unwrap_or("Life")),
            amount: effect_number(catalog, &source, "RechargeVitalRate"),
            fraction_of_maximum: effect_number(catalog, &source, "RechargeVitalFraction"),
            final_effect_id: source.scalar("FinalEffect", "value").map(Arc::from),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectApplyBehavior") {
        let use_duration = active_flags(&source, "Flags")
            .iter()
            .any(|flag| flag.eq_ignore_ascii_case("UseDuration"));
        EffectOperation::ApplyBehavior {
            behavior_id: Arc::from(source.scalar("Behavior", "value").unwrap_or_default()),
            which_unit: Arc::from(which_unit(&source)),
            count: source
                .scalar("Count", "value")
                .and_then(|value| catalog.number(value))
                .map(|value| value.max(0.0).round() as u32)
                .unwrap_or(1),
            duration: use_duration
                .then(|| source.scalar("Duration", "value"))
                .flatten()
                .map(|value| catalog_number(catalog, value)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectRemoveBehavior") {
        EffectOperation::RemoveBehavior {
            behavior_id: Arc::from(
                source
                    .scalar("BehaviorLink", "value")
                    .or_else(|| source.scalar("Behavior", "value"))
                    .unwrap_or_default(),
            ),
            which_unit: Arc::from(which_unit(&source)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectTransferBehavior") {
        EffectOperation::TransferBehavior {
            behavior_id: Arc::from(source.scalar("Behavior", "value").unwrap_or_default()),
            launch_unit: unit_reference(&source, "LaunchUnit", "Unknown"),
            impact_unit: unit_reference(&source, "ImpactUnit", "Unknown"),
            count: source
                .scalar("Count", "value")
                .map(|value| catalog_number(catalog, value)),
            copy: scalar_truthy(&source, "Copy"),
            preserve: scalar_truthy(&source, "Preserve"),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectCreateUnit") {
        EffectOperation::CreateUnit {
            unit_id: Arc::from(source.scalar("SpawnUnit", "value").unwrap_or_default()),
            count: source
                .scalar("SpawnCount", "value")
                .and_then(|value| catalog.number(value))
                .map(|value| value.max(0.0).round() as u32)
                .unwrap_or(1),
            which_location: Arc::from(which_location(&source)),
            spawn_effect_id: source.scalar("SpawnEffect", "value").map(Arc::from),
            spawn_range: source
                .scalar("SpawnRange", "value")
                .map(|value| catalog_number(catalog, value)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectCreatePersistent") {
        EffectOperation::CreatePersistent {
            initial_effect_id: source.scalar("InitialEffect", "value").map(Arc::from),
            periodic_effect_ids: ordered_values(&source, "PeriodicEffectArray", "value").into(),
            periodic_validator_ids: source
                .scalar("PeriodicValidator", "value")
                .filter(|value| !value.is_empty())
                .map(|value| vec![Arc::from(value)])
                .unwrap_or_default()
                .into(),
            final_effect_id: source.scalar("FinalEffect", "value").map(Arc::from),
            initial_delay: source
                .scalar("InitialDelay", "value")
                .map(|value| catalog_number(catalog, value)),
            expire_delay: source
                .scalar("ExpireDelay", "value")
                .map(|value| catalog_number(catalog, value)),
            period_count: source
                .scalar("PeriodCount", "value")
                .and_then(|value| catalog.number(value))
                .map(|value| value.max(0.0).round() as u32),
            periods: ordered_values(&source, "PeriodicPeriodArray", "value")
                .iter()
                .map(|value| catalog_number(catalog, value))
                .collect::<Vec<_>>()
                .into(),
            which_location: Arc::from(which_location(&source)),
            persist_until_destroyed: source.nodes_at("Flags").any(|node| {
                node.attribute("index") == Some("PersistUntilDestroyed") && truthy(node)
            }),
            channeled: active_flags(&source, "Flags")
                .iter()
                .any(|flag| flag.eq_ignore_ascii_case("Channeled")),
        }
    } else if source
        .class
        .eq_ignore_ascii_case("CEffectDestroyPersistent")
    {
        EffectOperation::DestroyPersistent {
            persistent_effect_id: source.scalar("Effect", "value").map(Arc::from),
            count: source
                .scalar("Count", "value")
                .and_then(|value| catalog.number(value))
                .map(|value| value.max(0.0).round() as u32)
                .unwrap_or(1),
            radius: source
                .scalar("Radius", "value")
                .map(|value| catalog_number(catalog, value)),
            which_location: Arc::from(which_location(&source)),
        }
    } else if source
        .class
        .eq_ignore_ascii_case("CEffectModifyBehaviorBuffDuration")
    {
        EffectOperation::ModifyBehaviorDuration {
            behavior_id: Arc::from(source.scalar("Behavior", "value").unwrap_or_default()),
            operation: Arc::from(source.scalar("Operation", "value").unwrap_or("Add")),
            value: catalog_number(catalog, source.scalar("Value", "value").unwrap_or("0")),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectApplyKinetic") {
        EffectOperation::ApplyKinetic {
            kinetic_id: Arc::from(source.scalar("Kinetic", "value").unwrap_or_default()),
            impact_unit: Arc::from(
                source
                    .scalar("ImpactUnit", "Value")
                    .or_else(|| source.scalar("ImpactUnit", "value"))
                    .unwrap_or("Target"),
            ),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectRemoveKinetic") {
        EffectOperation::RemoveKinetic {
            kinetic_id: Arc::from(source.scalar("KineticLink", "value").unwrap_or_default()),
            impact_unit: Arc::from(
                source
                    .scalar("ImpactUnit", "Value")
                    .or_else(|| source.scalar("ImpactUnit", "value"))
                    .unwrap_or("Target"),
            ),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectUseMagazine") {
        EffectOperation::UseMagazine {
            target_location: Arc::from(
                source
                    .scalar("TargetLocation", "Value")
                    .or_else(|| source.scalar("TargetLocation", "value"))
                    .unwrap_or("TargetUnit"),
            ),
            ammo_effect_id: source
                .scalar("AmmoEffect", "value")
                .filter(|value| !value.is_empty())
                .map(Arc::from),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectApplyForce") {
        EffectOperation::ApplyForce {
            which_unit: Arc::from(which_unit(&source)),
            which_location: Arc::from(
                nested_scalar(&source, "WhichLocation", "Value", "value")
                    .or_else(|| source.scalar("WhichLocation", "Value"))
                    .or_else(|| source.scalar("WhichLocation", "value"))
                    .unwrap_or("SourceUnitOrPoint"),
            ),
            amount: catalog_number(catalog, source.scalar("Amount", "value").unwrap_or("0")),
            allow_unpathable: nested_scalar(&source, "WhichLocation", "LineDashType", "value")
                .is_some_and(|value| value.eq_ignore_ascii_case("AllowedInUnpathable")),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectCancelOrder") {
        EffectOperation::CancelOrder {
            which_unit: Arc::from(which_unit(&source)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectAbortMissile") {
        EffectOperation::AbortMissile {
            which_unit: unit_reference(&source, "WhichUnit", "Target"),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectApplyOffset") {
        EffectOperation::ApplyOffset {
            effect_id: Arc::from(source.scalar("Effect", "value").unwrap_or_default()),
            source_offset: effect_offset(&source, "SourceOffset"),
            target_offset: effect_offset(&source, "TargetOffset"),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectModifyPlayer") {
        EffectOperation::ModifyPlayer {
            which_player: Arc::from(
                source
                    .scalar("WhichPlayer", "Value")
                    .or_else(|| source.scalar("WhichPlayer", "value"))
                    .unwrap_or("Target"),
            ),
            catalog_modifications: catalog_modifications(
                catalog,
                &source,
                "EffectArray",
                catalog_reference_number,
            )
            .into(),
            cooldown_changes: modify_player_cooldown_changes(catalog, &source).into(),
        }
    } else if source
        .class
        .eq_ignore_ascii_case("CEffectModifyCatalogNumeric")
    {
        EffectOperation::ModifyCatalogNumeric {
            which_player: Arc::from(
                source
                    .scalar("WhichPlayer", "Value")
                    .or_else(|| source.scalar("WhichPlayer", "value"))
                    .unwrap_or("Target"),
            ),
            catalog_modifications: catalog_modifications(
                catalog,
                &source,
                "CatalogModifications",
                catalog_reference_number,
            )
            .into(),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectEnumArea")
        || source.class.eq_ignore_ascii_case("CEffectSearch")
    {
        EffectOperation::SearchArea {
            areas: effect_areas(catalog, &source).into(),
            filters: source.scalar("SearchFilters", "value").map(Arc::from),
            include_units: effect_unit_reference_array(&source, "IncludeArray").into(),
            exclude_units: effect_unit_reference_array(&source, "ExcludeArray").into(),
            min_count: source
                .scalar("MinCount", "value")
                .map(|value| catalog_number(catalog, value)),
            max_count: catalog_number(
                catalog,
                source.scalar("MaxCount", "value").unwrap_or("4294967295"),
            ),
            recycle_count: source
                .scalar("RecycleCount", "value")
                .map(|value| catalog_number(catalog, value)),
            min_count_error: source.scalar("MinCountError", "value").map(Arc::from),
            launch_location: effect_location(catalog, &source, "LaunchLocation", "SourceUnit"),
            impact_location: effect_location(
                catalog,
                &source,
                "ImpactLocation",
                "TargetUnitOrPoint",
            ),
            search_flags: active_flags(&source, "SearchFlags").into(),
            target_sort_ids: effective_link_array(&source, "TargetSorts.SortArray", "value").into(),
            target_sort_request_count: source
                .scalar("TargetSorts", "RequestCount")
                .map(|value| catalog_number(catalog, value)),
            target_sort_request_percentage: source
                .scalar("TargetSorts", "RequestPercentage")
                .map(|value| catalog_number(catalog, value)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectLaunchMissile")
        || source
            .class
            .eq_ignore_ascii_case("CEffectLaunchMissileAdvanced")
    {
        EffectOperation::LaunchMissile {
            ammo_unit_id: source.scalar("AmmoUnit", "value").map(Arc::from),
            launches_source_unit: source
                .class
                .eq_ignore_ascii_case("CEffectLaunchMissileAdvanced"),
            mover_ids: ordered_values_multi_attribute(&source, "Movers", &["Link", "value"]).into(),
            launch_effect_id: source.scalar("LaunchEffect", "value").map(Arc::from),
            impact_effect_id: source.scalar("ImpactEffect", "value").map(Arc::from),
            search_effect_id: source.scalar("SearchEffect", "value").map(Arc::from),
            mesh_collision_effect_id: source.scalar("MeshCollisionEffect", "value").map(Arc::from),
            mesh_collision_response: source
                .scalar("MeshCollisionResponse", "value")
                .map(Arc::from),
            impact_location: nested_scalar(&source, "ImpactLocation", "Value", "value")
                .or_else(|| source.scalar("ImpactLocation", "Value"))
                .map(Arc::from),
            projection_angle: source
                .scalar("ImpactLocation", "ProjectionAngle")
                .map(|value| catalog_number(catalog, value)),
            projection_distance: source
                .scalar("ImpactLocation", "ProjectionDistanceScale")
                .map(|value| catalog_number(catalog, value)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectRedirectMissile") {
        EffectOperation::RedirectMissile {
            which_unit: Arc::from(which_unit(&source)),
            impact_location: nested_scalar(&source, "ImpactLocation", "Value", "value")
                .or_else(|| source.scalar("ImpactLocation", "Value"))
                .map(Arc::from),
            projection_angle: source
                .scalar("ImpactLocation", "ProjectionAngle")
                .map(|value| catalog_number(catalog, value)),
            projection_distance: source
                .scalar("ImpactLocation", "ProjectionDistanceScale")
                .map(|value| catalog_number(catalog, value)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectSwitch") {
        EffectOperation::Switch {
            cases: switch_cases(&source).into(),
            default_effect_id: source.scalar("CaseDefault", "value").map(Arc::from),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectModifyUnit") {
        EffectOperation::ModifyUnit {
            impact_unit: Arc::from(
                source
                    .scalar("ImpactUnit", "Value")
                    .or_else(|| source.scalar("ImpactUnit", "value"))
                    .unwrap_or_else(|| which_unit(&source)),
            ),
            vital_changes: modify_unit_vital_changes(catalog, &source).into(),
            cooldown_changes: modify_unit_cooldown_changes(catalog, &source).into(),
            facing_location: source
                .scalar("FacingLocation", "Value")
                .or_else(|| source.scalar("FacingLocation", "value"))
                .map(Arc::from),
            facing_type: source.scalar("FacingType", "value").map(Arc::from),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectIssueOrder") {
        let authored_ability = source.scalar("Abil", "value").unwrap_or_default();
        let (ability_id, command) = authored_ability
            .split_once(',')
            .unwrap_or((authored_ability, "Execute"));
        EffectOperation::IssueOrder {
            which_unit: Arc::from(which_unit(&source)),
            ability_id: Arc::from(ability_id),
            command: Arc::from(command),
            target: Arc::from(
                source
                    .scalar("Target", "Value")
                    .or_else(|| source.scalar("Target", "value"))
                    .unwrap_or("TargetPoint"),
            ),
            effect_id: catalog
                .ability(ability_id)
                .and_then(|ability| ability.scalar("Effect", "value").map(Arc::from)),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectTeleport") {
        EffectOperation::Teleport {
            which_unit: Arc::from(which_unit(&source)),
            target_location: Arc::from(
                source
                    .scalar("TargetLocation", "Value")
                    .or_else(|| source.scalar("TargetLocation", "value"))
                    .unwrap_or("TargetPoint"),
            ),
        }
    } else if matches!(
        source.class.as_ref(),
        "CEffectAddTrackedUnit" | "CEffectRemoveTrackedUnit" | "CEffectClearTrackedUnits"
    ) {
        EffectOperation::Tracker {
            operation: match source.class.as_ref() {
                "CEffectAddTrackedUnit" => TrackedUnitOperation::Add,
                "CEffectRemoveTrackedUnit" => TrackedUnitOperation::Remove,
                "CEffectClearTrackedUnits" => TrackedUnitOperation::Clear,
                _ => unreachable!("class was exhaustively matched above"),
            },
            behavior_id: Arc::from(source.scalar("BehaviorLink", "value").unwrap_or_default()),
            tracker_unit: Arc::from(
                source
                    .scalar("TrackerUnit", "Value")
                    .or_else(|| source.scalar("TrackerUnit", "value"))
                    .unwrap_or("Source"),
            ),
            tracked_unit: Arc::from(
                source
                    .scalar("TrackedUnit", "Value")
                    .or_else(|| source.scalar("TrackedUnit", "value"))
                    .unwrap_or("Target"),
            ),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectEnumTrackedUnits") {
        EffectOperation::EnumerateTrackedUnits {
            behavior_id: Arc::from(source.scalar("BehaviorLink", "value").unwrap_or_default()),
            tracker_unit: Arc::from(
                source
                    .scalar("TrackerUnit", "Value")
                    .or_else(|| source.scalar("TrackerUnit", "value"))
                    .unwrap_or("Source"),
            ),
            effect_id: Arc::from(source.scalar("Effect", "value").unwrap_or_default()),
        }
    } else if source.class.eq_ignore_ascii_case("CEffectModifyTokenCount") {
        EffectOperation::Token {
            token_id: Arc::from(source.scalar("TokenId", "value").unwrap_or_default()),
            value: source
                .scalar("Value", "value")
                .and_then(|value| catalog.number(value))
                .map(|value| value.round() as i32)
                .unwrap_or(1),
            operation: Arc::from(source.scalar("Operation", "value").unwrap_or("Add")),
            which_unit: Arc::from(which_unit(&source)),
        }
    } else {
        EffectOperation::Other
    };

    EffectNodeDefinition {
        id: source.id.clone(),
        class: source.class.clone(),
        operation,
        chance: source
            .scalar("Chance", "value")
            .map(|value| catalog_number(catalog, value)),
        validator_ids: validator_ids.into(),
        execution_validator_ids: execution_validator_ids.into(),
        effect_dependencies: effect_dependencies.into(),
        behavior_dependencies: behavior_dependencies.into(),
        unit_dependencies: unit_dependencies.into(),
        source,
    }
}

fn effect_dependencies(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
) -> Vec<Arc<str>> {
    let mut result = Vec::new();
    let mut seen = HashSet::<String>::new();
    let mut push = |value: &str| {
        if value.is_empty() {
            return;
        }
        let key = value.to_ascii_lowercase();
        if seen.insert(key) {
            result.push(Arc::from(value));
        }
    };
    if source.class.eq_ignore_ascii_case("CEffectIssueOrder") {
        let authored = source.scalar("Abil", "value").unwrap_or_default();
        let ability_id = authored
            .split_once(',')
            .map_or(authored, |(ability, _)| ability);
        if let Some(effect_id) = catalog
            .ability(ability_id)
            .and_then(|ability| ability.scalar("Effect", "value").map(Arc::<str>::from))
        {
            push(&effect_id);
        }
    }

    // Exact direct-child execution fields present on installed retail CEffect
    // classes. `CEffectModifyPlayer.EffectArray`, by contrast, is a catalog
    // modification array (`Reference` + `Value`) and must never be traversed
    // as an effect graph.
    let scalar_paths: &[&str] = match source.class.as_ref() {
        "CEffectApplyOffset" | "CEffectDestroyPersistent" | "CEffectEnumTrackedUnits" => {
            &["Effect"]
        }
        "CEffectCreateHealer" => &["FinalEffect"],
        "CEffectCreatePersistent" => &[
            "InitialEffect",
            "FinalEffect",
            "ExpireEffect",
            "CancelEffect",
        ],
        "CEffectCreateUnit" => &["SpawnEffect"],
        "CEffectUseMagazine" => &["AmmoEffect"],
        "CEffectLaunchMissile" | "CEffectLaunchMissileAdvanced" => &[
            "FinishEffect",
            "ImpactEffect",
            "InterruptEffect",
            "LaunchEffect",
            "MeshCollisionEffect",
            "PeriodicEffect",
            "SearchEffect",
        ],
        "CEffectSwitch" => &["CaseDefault"],
        _ => &[],
    };
    for path in scalar_paths {
        if let Some(value) = source.scalar(path, "value") {
            push(value);
        }
    }
    let array_paths: &[(&str, &str)] = match source.class.as_ref() {
        "CEffectSet" => &[("EffectArray", "value")],
        "CEffectCreatePersistent" => &[("PeriodicEffectArray", "value")],
        "CEffectEnumArea" => &[("AreaArray", "Effect")],
        "CEffectSwitch" => &[("CaseArray", "Effect")],
        _ => &[],
    };
    for (path, attribute) in array_paths {
        for (_, node) in source.effective_numeric_array_nodes_at(path) {
            if let Some(value) = node.attribute(attribute) {
                push(value);
            }
        }
    }
    result
}

fn scalar_dependency_values(
    source: &ResolvedGameplayRecord,
    predicate: impl Fn(&str, &str) -> bool,
) -> Vec<Arc<str>> {
    let mut fields = Vec::<(Arc<str>, Arc<str>)>::new();
    let mut seen_fields = HashSet::<(String, String)>::new();
    for node in source.nodes.iter() {
        for (attribute, _) in node.attributes.iter() {
            if !predicate(&node.path, attribute) {
                continue;
            }
            let key = (
                node.path.to_ascii_lowercase(),
                attribute.to_ascii_lowercase(),
            );
            if seen_fields.insert(key) {
                fields.push((node.path.clone(), attribute.clone()));
            }
        }
    }

    let mut result = Vec::new();
    let mut seen_values = HashSet::<String>::new();
    for (path, attribute) in fields {
        let Some(value) = source
            .scalar(path.as_ref(), attribute.as_ref())
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        if seen_values.insert(value.to_ascii_lowercase()) {
            result.push(Arc::from(value));
        }
    }
    result
}

fn indexed_value_changes(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
    path: &str,
    attribute: &str,
    fraction: bool,
) -> Vec<EffectVitalChangeDefinition> {
    source
        .nodes_at(path)
        .filter(|node| node.attribute("removed") != Some("1"))
        .filter_map(|node| {
            let value = catalog_number(catalog, node.attribute(attribute)?);
            Some(EffectVitalChangeDefinition {
                vital: Arc::from(node.attribute("index")?),
                change: (!fraction).then_some(value.clone()),
                change_fraction: fraction.then_some(value),
            })
        })
        .collect()
}

fn modify_unit_vital_changes(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
) -> Vec<EffectVitalChangeDefinition> {
    source
        .indexed_nodes_at("VitalArray")
        .filter(|(_, node)| node.attribute("removed") != Some("1"))
        .filter_map(|(index, node)| {
            let vital = Arc::from(node.attribute("index")?);
            let change = child_scalar(source, index, "VitalArray.Change", "value")
                .map(|value| catalog_number(catalog, value));
            let change_fraction = child_scalar(source, index, "VitalArray.ChangeFraction", "value")
                .map(|value| catalog_number(catalog, value));
            (change.is_some() || change_fraction.is_some()).then_some(EffectVitalChangeDefinition {
                vital,
                change,
                change_fraction,
            })
        })
        .collect()
}

fn modify_unit_cooldown_changes(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
) -> Vec<EffectCooldownChangeDefinition> {
    source
        .nodes_at("Cost")
        .filter(|node| node.attribute("removed") != Some("1"))
        .filter_map(|node| {
            let authored = node.attribute("Abil")?;
            let (ability_id, command) = authored.split_once(',').unwrap_or((authored, "Execute"));
            let time = node.attribute("CooldownTimeUse")?;
            Some(EffectCooldownChangeDefinition {
                ability_id: Arc::from(ability_id),
                command: Arc::from(command),
                operation: Arc::from(node.attribute("CooldownOperation").unwrap_or("Add")),
                time: catalog_number(catalog, time),
            })
        })
        .collect()
}

fn structured_array_layers<'a>(
    source: &'a ResolvedGameplayRecord,
    path: &str,
) -> Vec<(Arc<str>, Vec<(usize, &'a CatalogNode)>)> {
    let mut result = Vec::<(Arc<str>, Vec<(usize, &'a CatalogNode)>)>::new();
    let mut implicit_index = 0usize;
    for (node_index, node) in source
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.path.eq_ignore_ascii_case(path))
    {
        let catalog_index: Arc<str> = if let Some(index) = node.attribute("index") {
            Arc::from(index)
        } else {
            let index = Arc::from(implicit_index.to_string());
            implicit_index += 1;
            index
        };
        let existing = result
            .iter()
            .position(|(index, _)| index.eq_ignore_ascii_case(catalog_index.as_ref()));
        if node.attribute("removed") == Some("1") {
            if let Some(existing) = existing {
                result.remove(existing);
            }
            continue;
        }
        if let Some(existing) = existing {
            result[existing].1.push((node_index, node));
        } else {
            result.push((catalog_index, vec![(node_index, node)]));
        }
    }
    result
}

fn direct_child<'a>(
    source: &'a ResolvedGameplayRecord,
    parent: usize,
    path: &str,
) -> Option<(usize, &'a CatalogNode)> {
    source.nodes.iter().enumerate().rev().find(|(_, node)| {
        node.parent == Some(parent as u32) && node.path.eq_ignore_ascii_case(path)
    })
}

/// Replay field and numeric-array overlays together. Replacing only the base
/// value must retain inherited accumulators; removing the field clears both.
fn effect_number(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
    field: &str,
) -> Option<EffectNumberDefinition> {
    let array_path = format!("{field}.AccumulatorArray");
    let mut base = None;
    let mut slots: Vec<Option<Arc<str>>> = Vec::new();
    let mut present = false;
    for node in source.nodes.iter() {
        if node.path.eq_ignore_ascii_case(field) {
            if node.attribute("removed") == Some("1") {
                base = None;
                slots.clear();
                present = false;
            } else {
                present = true;
                if let Some(value) = node.attribute("value").or_else(|| node.attribute("Value")) {
                    base = Some(catalog_number(catalog, value));
                }
            }
        } else if node.path.eq_ignore_ascii_case(&array_path) {
            let link = (node.attribute("removed") != Some("1"))
                .then(|| node.attribute("value").or_else(|| node.attribute("Value")))
                .flatten()
                .filter(|value| !value.is_empty())
                .map(Arc::from);
            if let Some(index) = node.attribute("index").and_then(|value| value.parse::<usize>().ok()) {
                if slots.len() <= index {
                    slots.resize(index + 1, None);
                }
                slots[index] = link;
            } else if link.is_some() {
                slots.push(link);
            }
        }
    }
    present.then(|| EffectNumberDefinition {
        base,
        accumulators: slots.into_iter().flatten().map(|id| {
            // A missing link must remain executable evidence of an unsupported
            // formula, never silently disappear and leave base-only damage.
            catalog_accumulator(catalog, &id).unwrap_or_else(|| EffectCatalogAccumulatorDefinition {
                accumulator_id: id,
                catalog_class: Arc::from("<missing>"),
                unit_source: Arc::from(""),
                application_rule: Arc::from(""),
                scale: CatalogNumber { authored: Arc::from(""), resolved: None },
                offset: CatalogNumber { authored: Arc::from(""), resolved: None },
                minimum: None,
                maximum: None,
                kind: EffectCatalogAccumulatorKind::Other,
            })
        }).collect::<Vec<_>>().into(),
    })
}

fn effect_area_number(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
    layers: &[(usize, &CatalogNode)],
    field: &str,
) -> Option<EffectAreaNumberDefinition> {
    let child_path = format!("AreaArray.{field}");
    for (area_index, area) in layers.iter().rev() {
        if let Some((field_index, field_node)) = direct_child(source, *area_index, &child_path) {
            if field_node.attribute("removed") == Some("1") {
                return None;
            }
            let base = field_node
                .attribute("value")
                .or_else(|| field_node.attribute("Value"))
                .filter(|value| !value.is_empty())
                .map(|value| catalog_number(catalog, value));
            let accumulator_path = format!("{child_path}.AccumulatorArray");
            let accumulators = source
                .nodes
                .iter()
                .filter(|node| {
                    node.parent == Some(field_index as u32)
                        && node.path.eq_ignore_ascii_case(&accumulator_path)
                        && node.attribute("removed") != Some("1")
                })
                .filter_map(|node| node.attribute("value").or_else(|| node.attribute("Value")))
                .filter_map(|id| catalog_accumulator(catalog, id))
                .collect::<Vec<_>>();
            return (base.is_some() || !accumulators.is_empty()).then_some(
                EffectAreaNumberDefinition {
                    base,
                    accumulators: accumulators.into(),
                },
            );
        }
        if let Some(value) = area.attribute(field) {
            return (!value.is_empty()).then_some(EffectAreaNumberDefinition {
                base: Some(catalog_number(catalog, value)),
                accumulators: Arc::from([]),
            });
        }
    }
    None
}

fn effect_area_link(
    source: &ResolvedGameplayRecord,
    layers: &[(usize, &CatalogNode)],
    field: &str,
) -> Option<Arc<str>> {
    let child_path = format!("AreaArray.{field}");
    for (area_index, area) in layers.iter().rev() {
        if let Some((_, child)) = direct_child(source, *area_index, &child_path) {
            if child.attribute("removed") == Some("1") {
                return None;
            }
            return child
                .attribute("value")
                .or_else(|| child.attribute("Value"))
                .filter(|value| !value.is_empty())
                .map(Arc::from);
        }
        if let Some(value) = area.attribute(field) {
            return (!value.is_empty()).then(|| Arc::from(value));
        }
    }
    None
}

fn effect_areas(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
) -> Vec<EffectAreaDefinition> {
    structured_array_layers(source, "AreaArray")
        .into_iter()
        .map(|(catalog_index, layers)| EffectAreaDefinition {
            catalog_index,
            effect_id: effect_area_link(source, &layers, "Effect"),
            facing_adjustment: effect_area_number(catalog, source, &layers, "FacingAdjustment"),
            arc: effect_area_number(catalog, source, &layers, "Arc"),
            inner_radius: effect_area_number(catalog, source, &layers, "InnerRadius"),
            radius: effect_area_number(catalog, source, &layers, "Radius"),
            radius_bonus: effect_area_number(catalog, source, &layers, "RadiusBonus"),
            candidate_radius_multiplier: effect_area_number(
                catalog,
                source,
                &layers,
                "CandidateRadiusMultiplier",
            ),
            rectangle_width: effect_area_number(catalog, source, &layers, "RectangleWidth"),
            rectangle_height: effect_area_number(catalog, source, &layers, "RectangleHeight"),
            max_count: effect_area_number(catalog, source, &layers, "MaxCount"),
        })
        .collect()
}

fn effect_unit_reference_array(
    source: &ResolvedGameplayRecord,
    path: &str,
) -> Vec<EffectUnitReferenceDefinition> {
    structured_array_layers(source, path)
        .into_iter()
        .map(|(_, layers)| {
            let mut effect_id = None::<Arc<str>>;
            let mut value = None::<Arc<str>>;
            for (_, node) in layers {
                if let Some(authored) = node.attribute("Effect") {
                    effect_id = (!authored.is_empty()).then(|| Arc::from(authored));
                }
                if let Some(authored) = node.attribute("Value").or_else(|| node.attribute("value"))
                {
                    value = (!authored.is_empty()).then(|| Arc::from(authored));
                }
            }
            EffectUnitReferenceDefinition {
                effect_id,
                value: value.unwrap_or_else(|| Arc::from("Unknown")),
            }
        })
        .collect()
}

fn effective_link_array(
    source: &ResolvedGameplayRecord,
    path: &str,
    attribute: &str,
) -> Vec<Arc<str>> {
    structured_array_layers(source, path)
        .into_iter()
        .filter_map(|(_, layers)| {
            layers
                .iter()
                .rev()
                .find_map(|(_, node)| {
                    node.attribute(attribute)
                        .or_else(|| node.attribute("Value"))
                        .filter(|value| !value.is_empty())
                })
                .map(Arc::from)
        })
        .collect()
}

fn effect_location(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
    path: &str,
    default: &str,
) -> EffectLocationDefinition {
    let nested_reference = |child: &str| {
        let child_path = format!("{path}.{child}");
        let value = source
            .scalar(&child_path, "Value")
            .or_else(|| source.scalar(&child_path, "value"))
            .filter(|value| !value.is_empty())?;
        Some(EffectLocationReferenceDefinition {
            effect_id: source.scalar(&child_path, "Effect").map(Arc::from),
            value: Arc::from(value),
        })
    };
    let text = |child: &str| {
        let child_path = format!("{path}.{child}");
        source
            .scalar(&child_path, "value")
            .or_else(|| source.scalar(&child_path, "Value"))
            .filter(|value| !value.is_empty())
            .map(Arc::from)
    };
    let number = |child: &str| {
        let child_path = format!("{path}.{child}");
        source
            .scalar(&child_path, "value")
            .or_else(|| source.scalar(&child_path, "Value"))
            .filter(|value| !value.is_empty())
            .map(|value| catalog_number(catalog, value))
    };
    let reference = nested_scalar(source, path, "Value", "Value")
        .or_else(|| nested_scalar(source, path, "Value", "value"))
        .filter(|value| !value.is_empty())
        .map(|value| EffectLocationReferenceDefinition {
            effect_id: source.scalar(path, "Effect").map(Arc::from),
            value: Arc::from(value),
        })
        .unwrap_or_else(|| location_reference(source, path, default));
    EffectLocationDefinition {
        reference,
        offset_start: nested_reference("OffsetStart"),
        offset_end: nested_reference("OffsetEnd"),
        projection_source_value: text("ProjectionSourceValue"),
        projection_target_value: text("ProjectionTargetValue"),
        projection_multiplier: number("ProjectionMultiplier"),
        projection_angle: number("ProjectionAngle"),
        projection_distance_scale: number("ProjectionDistanceScale"),
        post_projection_offset_scale: number("PostProjectionOffsetScale"),
        uses_line_dash: source
            .scalar(&format!("{path}.UsesLineDash"), "value")
            .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false")),
        mouse_pos_player: text("MousePosPlayer"),
    }
}

fn active_flags(source: &ResolvedGameplayRecord, path: &str) -> Vec<Arc<str>> {
    let mut active = Vec::<Arc<str>>::new();
    for node in source.nodes_at(path) {
        let Some(index) = node.attribute("index") else {
            continue;
        };
        active.retain(|value| !value.eq_ignore_ascii_case(index));
        if node.attribute("removed") == Some("1") {
            continue;
        }
        if node
            .attribute("value")
            .is_none_or(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
        {
            active.push(Arc::from(index));
        }
    }
    active
}

fn switch_cases(source: &ResolvedGameplayRecord) -> Vec<EffectSwitchCaseDefinition> {
    source
        .effective_numeric_array_nodes_at("CaseArray")
        .into_iter()
        .filter_map(|(_, node)| {
            Some(EffectSwitchCaseDefinition {
                validator_id: node.attribute("Validator").map(Arc::from),
                effect_id: Arc::from(node.attribute("Effect")?),
            })
        })
        .collect()
}

fn ordered_values(source: &ResolvedGameplayRecord, path: &str, attribute: &str) -> Vec<Arc<str>> {
    source
        .effective_numeric_array_nodes_at(path)
        .into_iter()
        .filter_map(|(_, node)| node.attribute(attribute).filter(|value| !value.is_empty()))
        .map(Arc::from)
        .collect()
}

fn ordered_values_multi_attribute(
    source: &ResolvedGameplayRecord,
    path: &str,
    attributes: &[&str],
) -> Vec<Arc<str>> {
    source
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

fn unit_reference(
    source: &ResolvedGameplayRecord,
    path: &str,
    default: &str,
) -> EffectUnitReferenceDefinition {
    EffectUnitReferenceDefinition {
        effect_id: source.scalar(path, "Effect").map(Arc::from),
        value: Arc::from(
            source
                .scalar(path, "Value")
                .or_else(|| source.scalar(path, "value"))
                .filter(|value| !value.is_empty())
                .unwrap_or(default),
        ),
    }
}

fn location_reference(
    source: &ResolvedGameplayRecord,
    path: &str,
    default: &str,
) -> EffectLocationReferenceDefinition {
    EffectLocationReferenceDefinition {
        effect_id: source.scalar(path, "Effect").map(Arc::from),
        value: Arc::from(
            source
                .scalar(path, "Value")
                .or_else(|| source.scalar(path, "value"))
                .filter(|value| !value.is_empty())
                .unwrap_or(default),
        ),
    }
}

fn effect_offset(source: &ResolvedGameplayRecord, path: &str) -> EffectOffsetDefinition {
    EffectOffsetDefinition {
        location: location_reference(
            source,
            &format!("{path}.WhichLocation"),
            "TargetUnitOrPoint",
        ),
        vector_start: location_reference(
            source,
            &format!("{path}.OffsetVectorStartLocation"),
            "SourceUnitOrPoint",
        ),
        vector_end: location_reference(
            source,
            &format!("{path}.OffsetVectorEndLocation"),
            "TargetUnitOrPoint",
        ),
        offset_type: Arc::from(source.scalar(path, "OffsetType").unwrap_or("None")),
    }
}

fn catalog_modifications<F>(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
    path: &str,
    catalog_reference_number: &F,
) -> Vec<EffectCatalogModificationDefinition>
where
    F: Fn(&str) -> Option<f32>,
{
    source
        .indexed_nodes_at(path)
        .filter(|(_, node)| node.attribute("removed") != Some("1"))
        .filter_map(|(index, node)| {
            let reference = node.attribute("Reference")?;
            let value_node = source.nodes.iter().enumerate().rev().find(|(_, child)| {
                child.parent == Some(index as u32)
                    && child.path.eq_ignore_ascii_case(&format!("{path}.Value"))
                    && child.attribute("removed") != Some("1")
            });
            let authored_value = node
                .attribute("Value")
                .or_else(|| value_node.and_then(|(_, child)| child.attribute("value")))
                .unwrap_or("0");
            let accumulators = value_node
                .map(|(value_index, _)| {
                    source
                        .nodes
                        .iter()
                        .filter(|child| {
                            child.parent == Some(value_index as u32)
                                && child
                                    .path
                                    .eq_ignore_ascii_case(&format!("{path}.Value.AccumulatorArray"))
                                && child.attribute("removed") != Some("1")
                        })
                        .filter_map(|child| child.attribute("value"))
                        .filter_map(|accumulator_id| catalog_accumulator(catalog, accumulator_id))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Some(EffectCatalogModificationDefinition {
                reference: Arc::from(reference),
                operation: Arc::from(node.attribute("Operation").unwrap_or("Add")),
                value: catalog_number(catalog, authored_value),
                base_value: catalog_reference_number(reference).map(|resolved| CatalogNumber {
                    authored: Arc::from(resolved.to_string()),
                    resolved: Some(resolved),
                }),
                accumulators: accumulators.into(),
            })
        })
        .collect()
}

fn catalog_accumulator(
    catalog: &GameplayCatalog,
    accumulator_id: &str,
) -> Option<EffectCatalogAccumulatorDefinition> {
    let accumulator = catalog.accumulator(accumulator_id)?;
    let optional_number = |path: &str| {
        accumulator
            .scalar(path, "value")
            .map(|value| catalog_number(catalog, value))
    };
    let optional_bool = |path: &str| accumulator.scalar(path, "value").map(|value| value == "1");
    let kind = if accumulator.class.eq_ignore_ascii_case("CAccumulatorToken") {
        EffectCatalogAccumulatorKind::Token {
            token_id: accumulator.scalar("TokenId", "value").map(Arc::from),
        }
    } else if accumulator
        .class
        .eq_ignore_ascii_case("CAccumulatorDistance")
    {
        EffectCatalogAccumulatorKind::Distance {
            start_location: effect_location(
                catalog,
                &accumulator,
                "StartLocation",
                "SourceUnitOrPoint",
            ),
            end_location: effect_location(
                catalog,
                &accumulator,
                "EndLocation",
                "TargetUnitOrPoint",
            ),
        }
    } else if accumulator.class.eq_ignore_ascii_case("CAccumulatorTimed") {
        EffectCatalogAccumulatorKind::Timed {
            timestamp_behavior: accumulator
                .scalar("TimestampBehavior", "value")
                .map(Arc::from),
            offset_start_loop: optional_number("OffsetStartLoop"),
            step_loops: optional_number("StepLoops"),
            multiplier_per_step: optional_number("MultiplierPerStep"),
            max_step_count: optional_number("MaxStepCount"),
            crit_step: optional_number("CritStep"),
        }
    } else if accumulator.class.eq_ignore_ascii_case("CAccumulatorVitals") {
        EffectCatalogAccumulatorKind::Vitals {
            // Unknown is an explicit unresolved selector, not a guessed Source.
            unit_source: unit_reference(&accumulator, "UnitSource", "Unknown"),
            ratio: optional_number("Ratio"),
            missing: optional_bool("Missing"),
            vital_type: accumulator.scalar("VitalType", "value").map(Arc::from),
            modification_type: accumulator
                .scalar("ModificationType", "value")
                .map(Arc::from),
            clamp_to_max_vital_for_fractional_damage: optional_bool(
                "ClampToMaxVitalForFractionalDamage",
            ),
        }
    } else if accumulator
        .class
        .eq_ignore_ascii_case("CAccumulatorTrackedUnitCount")
    {
        EffectCatalogAccumulatorKind::TrackedUnitCount {
            tracker_unit: accumulator
                .scalar("TrackerUnit", "Value")
                .or_else(|| accumulator.scalar("TrackerUnit", "value"))
                .map(Arc::from),
            tracking_behavior: accumulator
                .scalar("TrackingBehavior", "value")
                .map(Arc::from),
            tracked_unit_validators: accumulator
                .nodes_at("TrackedUnitValidatorArray")
                .filter(|node| node.attribute("removed") != Some("1"))
                .filter_map(|node| node.attribute("value"))
                .map(Arc::from)
                .collect::<Vec<_>>()
                .into(),
            tracked_unit_filters: accumulator
                .scalar("TrackedUnitFilters", "value")
                .map(Arc::from),
        }
    } else {
        EffectCatalogAccumulatorKind::Other
    };
    Some(EffectCatalogAccumulatorDefinition {
        accumulator_id: accumulator.id.clone(),
        catalog_class: accumulator.class.clone(),
        unit_source: Arc::from(
            accumulator
                .scalar("UnitSource", "Value")
                .or_else(|| accumulator.scalar("UnitSource", "value"))
                .unwrap_or("Source"),
        ),
        application_rule: Arc::from(
            accumulator
                .scalar("ApplicationRule", "value")
                // Base98025: registration 0x3685aa -> fixed +0x10;
                // constructor 0x60377c writes 0, enum 0x2bddf58 = Multiply.
                .unwrap_or("Multiply"),
        ),
        scale: catalog_number(catalog, accumulator.scalar("Scale", "value").unwrap_or("1")),
        offset: catalog_number(
            catalog,
            accumulator.scalar("Offset", "value").unwrap_or("0"),
        ),
        minimum: accumulator
            .scalar("MinAccumulation", "value")
            .map(|value| catalog_number(catalog, value)),
        maximum: accumulator
            .scalar("MaxAccumulation", "value")
            .map(|value| catalog_number(catalog, value)),
        kind,
    })
}

fn modify_player_cooldown_changes(
    catalog: &GameplayCatalog,
    source: &ResolvedGameplayRecord,
) -> Vec<EffectCooldownChangeDefinition> {
    let mut result = Vec::new();
    for (cost_index, cost) in source.indexed_nodes_at("Cost") {
        if cost.attribute("removed") == Some("1") {
            continue;
        }
        if let (Some(authored), Some(time)) =
            (cost.attribute("Abil"), cost.attribute("CooldownTimeUse"))
        {
            let (ability_id, command) = authored.split_once(',').unwrap_or((authored, "Execute"));
            result.push(EffectCooldownChangeDefinition {
                ability_id: Arc::from(ability_id),
                command: Arc::from(command),
                operation: Arc::from(cost.attribute("CooldownOperation").unwrap_or("Add")),
                time: catalog_number(catalog, time),
            });
            continue;
        }
        let Some((cooldown_index, _)) = source.nodes.iter().enumerate().rev().find(|(_, node)| {
            node.parent == Some(cost_index as u32)
                && node.path.eq_ignore_ascii_case("Cost.Cooldown")
                && node.attribute("removed") != Some("1")
        }) else {
            continue;
        };
        let nested = |path: &str| {
            source
                .nodes
                .iter()
                .rev()
                .find(|node| {
                    node.parent == Some(cooldown_index as u32)
                        && node.path.eq_ignore_ascii_case(path)
                        && node.attribute("removed") != Some("1")
                })
                .and_then(|node| node.attribute("value"))
        };
        let Some(link) = nested("Cost.Cooldown.Link") else {
            continue;
        };
        let ability_id = link.strip_prefix("Abil/").unwrap_or(link);
        let Some(time) = nested("Cost.Cooldown.TimeUse") else {
            continue;
        };
        result.push(EffectCooldownChangeDefinition {
            ability_id: Arc::from(ability_id),
            command: Arc::from("Execute"),
            operation: Arc::from(nested("Cost.Cooldown.Operation").unwrap_or("Add")),
            time: catalog_number(catalog, time),
        });
    }
    result
}

fn which_unit(source: &ResolvedGameplayRecord) -> &str {
    source
        .scalar("WhichUnit", "Value")
        .or_else(|| source.scalar("WhichUnit", "value"))
        .unwrap_or("Target")
}

fn which_location(source: &ResolvedGameplayRecord) -> &str {
    source
        .scalar("WhichLocation", "Value")
        .or_else(|| source.scalar("WhichLocation", "value"))
        .unwrap_or("TargetPoint")
}

fn catalog_number(catalog: &GameplayCatalog, authored: &str) -> CatalogNumber {
    CatalogNumber {
        authored: Arc::from(authored),
        resolved: catalog.number(authored),
    }
}

fn truthy(node: &CatalogNode) -> bool {
    node.attribute("value")
        .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
}

fn scalar_truthy(source: &ResolvedGameplayRecord, path: &str) -> bool {
    source
        .scalar(path, "value")
        .or_else(|| source.scalar(path, "Value"))
        .is_some_and(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
}

fn child_scalar<'a>(
    source: &'a ResolvedGameplayRecord,
    parent: usize,
    path: &str,
    attribute: &str,
) -> Option<&'a str> {
    source
        .nodes
        .iter()
        .rev()
        .find(|node| {
            node.parent == Some(parent as u32)
                && node.path.eq_ignore_ascii_case(path)
                && node.attribute("removed") != Some("1")
        })
        .and_then(|node| node.attribute(attribute))
}

fn nested_scalar<'a>(
    source: &'a ResolvedGameplayRecord,
    parent_path: &str,
    child_name: &str,
    attribute: &str,
) -> Option<&'a str> {
    source
        .scalar(&format!("{parent_path}.{child_name}"), attribute)
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_formats::stormmap::parse_catalog;
    use hots_game_data::Blob;

    fn catalog(xml: &[u8]) -> GameplayCatalog {
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();
        let mut catalog = GameplayCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        catalog
    }

    #[test]
    fn combat_numbers_retain_accumulator_overlays_and_unresolved_links() {
        let catalog = catalog(br#"<Catalog>
            <CAccumulatorToken id="A"><TokenId value="CounterA"/></CAccumulatorToken>
            <CAccumulatorToken id="B"><TokenId value="CounterB"/></CAccumulatorToken>
            <CEffectDamage id="Parent"><Amount value="10">
                <AccumulatorArray value="A"/><AccumulatorArray value="B"/>
            </Amount></CEffectDamage>
            <CEffectDamage id="Child" parent="Parent"><Amount value="20">
                <AccumulatorArray index="0" removed="1"/>
                <AccumulatorArray index="1" value="Missing"/>
                <AccumulatorArray value="A"/>
            </Amount></CEffectDamage>
            <CEffectDamage id="Removed" parent="Parent"><Amount removed="1"/></CEffectDamage>
            <CEffectDamage id="Readded" parent="Removed"><Amount value="30"/></CEffectDamage>
        </Catalog>"#);
        let amount = |id| match catalog.compile_effect_graph(id).unwrap().node(id).unwrap().operation.clone() {
            EffectOperation::Damage { amount, .. } => amount,
            _ => panic!("expected damage"),
        };
        let child = amount("Child").unwrap();
        assert_eq!(child.base.unwrap().resolved, Some(20.0));
        assert_eq!(child.accumulators.iter().map(|a| a.accumulator_id.as_ref()).collect::<Vec<_>>(), ["Missing", "A"]);
        assert_eq!(child.accumulators[0].kind, EffectCatalogAccumulatorKind::Other);
        assert!(amount("Removed").is_none());
        assert!(amount("Readded").unwrap().accumulators.is_empty());
    }

    #[test]
    fn conditional_damage_validators_are_dependencies_not_execution_gates() {
        let catalog = catalog(br#"<Catalog>
            <CEffectDamage id="Damage"><Amount value="10"/>
                <ValidatorArray value="CanDamage"/>
                <CritValidatorArray value="IsCritical"/>
                <MultiplicativeModifierArray index="Talent" Validator="HasTalent" Modifier="0.5"/>
                <FlatModifierArray Validator="HasFlat" Modifier="2"/>
                <LeechValidator value="CanLeech"/>
                <AmountScoreArray Validator="CanScore"/>
            </CEffectDamage>
        </Catalog>"#);
        let graph = catalog.compile_effect_graph("Damage").unwrap();
        let node = graph.node("Damage").unwrap();
        assert_eq!(node.execution_validator_ids.as_ref(), [Arc::<str>::from("CanDamage")]);
        for dependency in ["CanDamage", "IsCritical", "HasTalent", "HasFlat", "CanLeech", "CanScore"] {
            assert!(node.validator_ids.iter().any(|id| id.as_ref() == dependency));
        }
    }

    #[test]
    fn accumulator_default_rule_is_retail_multiply_and_authored_add_overrides_it() {
        let catalog = catalog(br#"<Catalog>
            <CAccumulatorToken id="Default"><TokenId value="Hits"/></CAccumulatorToken>
            <CAccumulatorToken id="Add" parent="Default"><ApplicationRule value="Add"/></CAccumulatorToken>
            <CEffectDamage id="Damage"><Amount value="10">
                <AccumulatorArray value="Default"/><AccumulatorArray value="Add"/>
            </Amount></CEffectDamage>
        </Catalog>"#);
        let graph = catalog.compile_effect_graph("Damage").unwrap();
        let EffectOperation::Damage { amount: Some(amount), .. } = &graph.node("Damage").unwrap().operation else {
            panic!("expected damage formula");
        };
        assert_eq!(amount.accumulators[0].application_rule.as_ref(), "Multiply");
        assert_eq!(amount.accumulators[1].application_rule.as_ref(), "Add");
    }

    #[test]
    fn switch_case_validator_is_not_promoted_to_a_node_validator() {
        let catalog = catalog(
            br#"<Catalog>
                <CEffectSwitch id="DistanceSwitch">
                    <ValidatorArray value="CasterCanCast"/>
                    <CaseArray Validator="CasterIsNear" Effect="Near"/>
                    <CaseDefault value="Far"/>
                </CEffectSwitch>
                <CEffectSet id="Near"/><CEffectSet id="Far"/>
            </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("DistanceSwitch").unwrap();
        let node = graph.node("DistanceSwitch").unwrap();
        assert_eq!(
            node.validator_ids.iter().map(AsRef::as_ref).collect::<Vec<_>>(),
            ["CasterCanCast"]
        );
        assert!(matches!(
            &node.operation,
            EffectOperation::Switch { cases, default_effect_id }
                if cases.len() == 1
                    && cases[0].validator_id.as_deref() == Some("CasterIsNear")
                    && cases[0].effect_id.as_ref() == "Near"
                    && default_effect_id.as_deref() == Some("Far")
        ));
    }

    #[test]
    fn enum_area_preserves_retail_search_pipeline_without_shape_heuristics() {
        let catalog = catalog(
            br#"<Catalog>
                <CEffect default="1"><Chance value="1"/></CEffect>
                <CEffectEnumArea default="1">
                    <MaxCount value="4294967295"/>
                    <LaunchLocation Value="SourceUnit"/>
                    <ImpactLocation Value="TargetUnitOrPoint"/>
                    <SearchFlags index="OffsetAreaByAngle" value="1"/>
                </CEffectEnumArea>
                <CAccumulator id="BaseAccumulator">
                    <MinAccumulation value="0"/><MaxAccumulation value="100"/>
                </CAccumulator>
                <CAccumulatorDistance id="EyeDistance" parent="BaseAccumulator">
                    <MinAccumulation value="-524288"/>
                    <MaxAccumulation value="524287.9997"/>
                    <ApplicationRule value="Add"/>
                    <StartLocation Value="OriginPoint"/>
                    <EndLocation>
                        <Value value="CasterPoint"/>
                        <ProjectionMultiplier value="1"/>
                        <ProjectionSourceValue value="CasterPoint"/>
                        <ProjectionTargetValue value="MousePoint"/>
                        <ProjectionDistanceScale value="500"/>
                        <MousePosPlayer Value="Caster"/>
                    </EndLocation>
                    <Scale value="1"/>
                </CAccumulatorDistance>
                <CEffectEnumArea id="BaseSearch">
                    <SearchFilters value="Visible;Self,Player,Dead,Hidden"/>
                    <IncludeArray Effect="IncludeEffect"/>
                    <ExcludeArray Value="Caster"/>
                    <AreaArray Effect="BaseImpact">
                        <Radius value="7.25"/>
                    </AreaArray>
                </CEffectEnumArea>
                <CEffectEnumArea id="RetailSearch" parent="BaseSearch">
                    <MinCount value="1"/>
                    <RecycleCount value="2"/>
                    <MinCountError value="CantFindEnoughTargets"/>
                    <ImpactLocation Effect="OuterPersistent">
                        <Value Value="CasterPoint"/>
                        <OffsetStart Value="CasterPoint"/>
                        <OffsetEnd Value="MousePoint"/>
                        <ProjectionSourceValue value="CasterPoint"/>
                        <ProjectionTargetValue value="FocusPoint"/>
                        <ProjectionMultiplier value="1"/>
                        <UsesLineDash value="1"/>
                        <ProjectionDistanceScale value="500"/>
                        <PostProjectionOffsetScale value="0.5"/>
                        <MousePosPlayer Value="Caster"/>
                    </ImpactLocation>
                    <TargetSorts RequestCount="1" RequestPercentage="0.5"><SortArray value="DistanceFromCaster"/></TargetSorts>
                    <AreaArray index="0" Arc="45" FacingAdjustment="180" RadiusBonus="1.04" CandidateRadiusMultiplier="1.25" MaxCount="2" Effect="Impact">
                        <InnerRadius value="6.25"/>
                        <RectangleWidth value="1"/>
                        <RectangleHeight value="0"><AccumulatorArray value="EyeDistance"/></RectangleHeight>
                    </AreaArray>
                    <SearchFlags index="CenterAtLaunch" value="1"/>
                    <SearchFlags index="OffsetAreaByAngle" value="0"/>
                </CEffectEnumArea>
                <CEffectSet id="BaseImpact"/><CEffectSet id="Impact"/>
                <CEffectSet id="IncludeEffect"/>
            </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("RetailSearch").unwrap();
        let search = graph.node("RetailSearch").unwrap();
        let EffectOperation::SearchArea {
            areas,
            filters,
            include_units,
            exclude_units,
            min_count,
            max_count,
            recycle_count,
            min_count_error,
            launch_location,
            impact_location,
            search_flags,
            target_sort_ids,
            target_sort_request_count,
            target_sort_request_percentage,
        } = &search.operation
        else {
            panic!("expected SearchArea");
        };
        assert_eq!(filters.as_deref(), Some("Visible;Self,Player,Dead,Hidden"));
        assert_eq!(include_units.len(), 1);
        assert_eq!(include_units[0].effect_id.as_deref(), Some("IncludeEffect"));
        assert_eq!(include_units[0].value.as_ref(), "Unknown");
        assert_eq!(exclude_units.len(), 1);
        assert_eq!(exclude_units[0].value.as_ref(), "Caster");
        assert_eq!(min_count.as_ref().and_then(|v| v.resolved), Some(1.0));
        assert_eq!(max_count.resolved, Some(4294967295.0));
        assert_eq!(recycle_count.as_ref().and_then(|v| v.resolved), Some(2.0));
        assert_eq!(min_count_error.as_deref(), Some("CantFindEnoughTargets"));
        assert_eq!(launch_location.reference.value.as_ref(), "SourceUnit");
        assert_eq!(impact_location.reference.value.as_ref(), "CasterPoint");
        assert_eq!(
            impact_location.reference.effect_id.as_deref(),
            Some("OuterPersistent")
        );
        assert_eq!(
            impact_location
                .offset_start
                .as_ref()
                .unwrap()
                .value
                .as_ref(),
            "CasterPoint"
        );
        assert_eq!(
            impact_location.offset_end.as_ref().unwrap().value.as_ref(),
            "MousePoint"
        );
        assert_eq!(
            impact_location.projection_source_value.as_deref(),
            Some("CasterPoint")
        );
        assert_eq!(
            impact_location.projection_target_value.as_deref(),
            Some("FocusPoint")
        );
        assert_eq!(
            impact_location
                .projection_multiplier
                .as_ref()
                .and_then(|v| v.resolved),
            Some(1.0)
        );
        assert_eq!(
            impact_location
                .projection_distance_scale
                .as_ref()
                .and_then(|v| v.resolved),
            Some(500.0)
        );
        assert_eq!(
            impact_location
                .post_projection_offset_scale
                .as_ref()
                .and_then(|v| v.resolved),
            Some(0.5)
        );
        assert_eq!(impact_location.mouse_pos_player.as_deref(), Some("Caster"));
        assert!(impact_location.uses_line_dash);
        assert_eq!(search_flags.as_ref(), [Arc::<str>::from("CenterAtLaunch")]);
        assert_eq!(
            target_sort_ids.as_ref(),
            [Arc::<str>::from("DistanceFromCaster")]
        );
        assert_eq!(
            target_sort_request_count.as_ref().and_then(|v| v.resolved),
            Some(1.0)
        );
        assert_eq!(
            target_sort_request_percentage
                .as_ref()
                .and_then(|v| v.resolved),
            Some(0.5)
        );

        assert_eq!(areas.len(), 1);
        let area = &areas[0];
        assert_eq!(area.catalog_index.as_ref(), "0");
        assert_eq!(area.effect_id.as_deref(), Some("Impact"));
        assert_eq!(
            area.facing_adjustment
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(180.0)
        );
        assert_eq!(
            area.arc
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(45.0)
        );
        // Radius is inherited from BaseSearch even though index 0 only overrides
        // other members of the retail SEffectEnumArea struct.
        assert_eq!(
            area.radius
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(7.25)
        );
        assert_eq!(
            area.radius_bonus
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(1.04)
        );
        assert_eq!(
            area.candidate_radius_multiplier
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(1.25)
        );
        assert_eq!(
            area.inner_radius
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(6.25)
        );
        assert_eq!(
            area.rectangle_width
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(1.0)
        );
        let height = area.rectangle_height.as_ref().unwrap();
        assert_eq!(height.base.as_ref().and_then(|v| v.resolved), Some(0.0));
        assert_eq!(height.accumulators.len(), 1);
        let distance = &height.accumulators[0];
        assert_eq!(distance.accumulator_id.as_ref(), "EyeDistance");
        assert_eq!(distance.catalog_class.as_ref(), "CAccumulatorDistance");
        let EffectCatalogAccumulatorKind::Distance {
            start_location,
            end_location,
        } = &distance.kind
        else {
            panic!("EyeDistance did not compile as a distance accumulator");
        };
        assert_eq!(start_location.reference.value.as_ref(), "OriginPoint");
        assert_eq!(end_location.reference.value.as_ref(), "CasterPoint");
        assert_eq!(
            end_location.projection_target_value.as_deref(),
            Some("MousePoint")
        );
        assert_eq!(
            area.max_count
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .and_then(|v| v.resolved),
            Some(2.0)
        );
    }

    #[test]
    fn scalar_catalog_links_replace_tokenized_class_defaults() {
        let catalog = catalog(
            br###"<Catalog>
                <CEffectApplyBehavior default="1"><Behavior value="##id##"/></CEffectApplyBehavior>
                <CEffectLaunchMissile default="1"><AmmoUnit value="##id##Weapon"/></CEffectLaunchMissile>
                <CEffectRemoveBehavior default="1"><BehaviorLink value="##id##"/></CEffectRemoveBehavior>
                <CEffectSet id="Root">
                    <EffectArray value="ApplyRetailBuff"/>
                    <EffectArray value="LaunchRetailMissile"/>
                </CEffectSet>
                <CEffectApplyBehavior id="ApplyRetailBuff"><Behavior value="RetailBuff"/></CEffectApplyBehavior>
                <CEffectLaunchMissile id="LaunchRetailMissile"><AmmoUnit value="RetailMissile"/></CEffectLaunchMissile>
                <CEffectRemoveBehavior id="RemoveRetailBuff"><CancelBehavior value="1"/><Count value="1"/></CEffectRemoveBehavior>
                <CBehaviorBuff id="RetailBuff"/>
                <CUnit id="RetailMissile"/>
            </Catalog>"###,
        );

        let graph = catalog.compile_effect_graph("Root").unwrap();
        let apply = graph.node("ApplyRetailBuff").unwrap();
        assert_eq!(
            apply.behavior_dependencies.as_ref(),
            [Arc::<str>::from("RetailBuff")]
        );
        let launch = graph.node("LaunchRetailMissile").unwrap();
        assert_eq!(
            launch.unit_dependencies.as_ref(),
            [Arc::<str>::from("RetailMissile")]
        );
        let remove = catalog.compile_effect_graph("RemoveRetailBuff").unwrap();
        assert_eq!(
            remove.nodes[0].behavior_dependencies.as_ref(),
            [Arc::<str>::from("RemoveRetailBuff")]
        );
    }

    #[test]
    fn effect_arrays_apply_retail_numeric_index_operations() {
        let catalog = catalog(
            br#"<Catalog>
                <CEffectSet id="BaseSet">
                    <EffectArray value="OldZero"/>
                    <EffectArray value="OldOne"/>
                </CEffectSet>
                <CEffectSet id="DerivedSet" parent="BaseSet">
                    <EffectArray index="0" removed="1"/>
                    <EffectArray index="1" value="ReplacementOne"/>
                    <EffectArray value="AppendedTwo"/>
                </CEffectSet>
                <CEffectSet id="OldZero"/><CEffectSet id="OldOne"/>
                <CEffectSet id="ReplacementOne"/><CEffectSet id="AppendedTwo"/>
            </Catalog>"#,
        );

        let graph = catalog.compile_effect_graph("DerivedSet").unwrap();
        let root = graph.node("DerivedSet").unwrap();
        let EffectOperation::Set { effects } = &root.operation else {
            panic!("expected set operation");
        };
        assert_eq!(
            effects.as_ref(),
            [
                Arc::<str>::from("ReplacementOne"),
                Arc::<str>::from("AppendedTwo")
            ]
        );
        assert!(graph.node("OldZero").is_none());
        assert!(graph.node("OldOne").is_none());
    }

    #[test]
    fn compiles_hanzo_scatter_mesh_collision_into_seven_retail_branches() {
        let catalog = catalog(br#"<Catalog>
            <CEffectSet id="HanzoScatterArrowInitialSet"><EffectArray value="HanzoScatterArrowLaunchMissile"/></CEffectSet>
            <CEffectLaunchMissile id="HanzoScatterArrowLaunchMissile"><AmmoUnit value="HanzoScatterArrowInitialMissile"/><MeshCollisionEffect value="HanzoScatterArrowRicochetLaunchAllSet"/></CEffectLaunchMissile>
            <CEffectSet id="HanzoScatterArrowRicochetLaunchAllSet">
                <EffectArray value="Bounce1"/><EffectArray value="Bounce2"/><EffectArray value="Bounce3"/><EffectArray value="Bounce4"/>
                <EffectArray value="Bounce5"/><EffectArray value="Bounce6"/><EffectArray value="Bounce7"/>
            </CEffectSet>
            <CEffectLaunchMissile id="Bounce1"/><CEffectLaunchMissile id="Bounce2"/><CEffectLaunchMissile id="Bounce3"/>
            <CEffectLaunchMissile id="Bounce4"/><CEffectLaunchMissile id="Bounce5"/><CEffectLaunchMissile id="Bounce6"/><CEffectLaunchMissile id="Bounce7"/>
        </Catalog>"#);
        let graph = catalog
            .compile_effect_graph("HanzoScatterArrowInitialSet")
            .unwrap();
        assert_eq!(graph.nodes.len(), 10);
        let launch = graph.node("HanzoScatterArrowLaunchMissile").unwrap();
        assert!(matches!(
            &launch.operation,
            EffectOperation::LaunchMissile { mesh_collision_effect_id: Some(link), .. }
                if link.as_ref() == "HanzoScatterArrowRicochetLaunchAllSet"
        ));
        let branches = graph.node("HanzoScatterArrowRicochetLaunchAllSet").unwrap();
        assert!(matches!(
            &branches.operation,
            EffectOperation::Set { effects } if effects.len() == 7
        ));
    }

    #[test]
    fn advanced_launch_moves_the_source_unit_without_an_ammo_unit() {
        let catalog = catalog(
            br#"<Catalog>
            <CEffectLaunchMissileAdvanced id="Leap">
                <Movers Link="LeapMover"/>
                <ImpactEffect value="Land"/>
            </CEffectLaunchMissileAdvanced>
            <CEffectSet id="Land"/>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("Leap").unwrap();
        assert!(matches!(
            &graph.node("Leap").unwrap().operation,
            EffectOperation::LaunchMissile {
                ammo_unit_id: None,
                launches_source_unit: true,
                mover_ids,
                ..
            } if mover_ids.as_ref() == [Arc::<str>::from("LeapMover")]
        ));
    }

    #[test]
    fn healer_preserves_authored_vital_amount_fraction_and_target() {
        let catalog = catalog(
            br#"<Catalog>
            <const id="$Heal" value="80"/>
            <CEffectCreateHealer id="HealSelf">
                <ImpactUnit Value="Caster"/>
                <RechargeVital value="Energy"/>
                <RechargeVitalRate value="$Heal"/>
                <RechargeVitalFraction value="0.1"/>
                <FinalEffect value="AfterHeal"/>
            </CEffectCreateHealer>
            <CEffectSet id="AfterHeal"/>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("HealSelf").unwrap();
        assert!(matches!(
            &graph.node("HealSelf").unwrap().operation,
            EffectOperation::Heal {
                impact_unit,
                vital,
                amount: Some(amount),
                fraction_of_maximum: Some(fraction),
                final_effect_id: Some(final_effect_id),
            } if impact_unit.as_ref() == "Caster"
                && vital.as_ref() == "Energy"
                && amount.base.as_ref().and_then(|value| value.resolved) == Some(80.0)
                && fraction.base.as_ref().and_then(|value| value.resolved) == Some(0.1)
                && final_effect_id.as_ref() == "AfterHeal"
        ));
    }

    #[test]
    fn persistent_control_preserves_retail_match_and_duration_operations() {
        let catalog = catalog(
            br#"<Catalog>
            <CEffectSet id="Root">
                <EffectArray value="Create"/>
                <EffectArray value="Extend"/>
                <EffectArray value="Destroy"/>
            </CEffectSet>
            <CEffectCreatePersistent id="Create">
                <WhichLocation Value="CasterUnit"/>
                <PeriodicEffectArray value="Tick"/>
                <PeriodicValidator value="CasterCanContinue"/>
                <Flags index="PersistUntilDestroyed" value="1"/>
                <Flags index="Channeled" value="1"/>
            </CEffectCreatePersistent>
            <CEffectSet id="Tick"/>
            <CEffectModifyBehaviorBuffDuration id="Extend">
                <Behavior value="Chilled"/>
                <Operation value="Set"/>
                <Value value="2.5"/>
            </CEffectModifyBehaviorBuffDuration>
            <CEffectDestroyPersistent id="Destroy">
                <WhichLocation Value="TargetUnitOrPoint"/>
                <Effect value="Create"/>
                <Count value="3"/>
                <Radius value="4.5"/>
            </CEffectDestroyPersistent>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("Root").unwrap();
        assert!(matches!(
            &graph.node("Create").unwrap().operation,
            EffectOperation::CreatePersistent {
                persist_until_destroyed: true,
                channeled: true,
                periodic_validator_ids,
                ..
            } if periodic_validator_ids.as_ref() == &[Arc::from("CasterCanContinue")]
        ));
        assert!(graph.node("Create").unwrap().validator_ids.is_empty());
        assert!(matches!(
            &graph.node("Extend").unwrap().operation,
            EffectOperation::ModifyBehaviorDuration {
                behavior_id,
                operation,
                value,
            } if behavior_id.as_ref() == "Chilled"
                && operation.as_ref() == "Set"
                && value.resolved == Some(2.5)
        ));
        assert!(matches!(
            &graph.node("Destroy").unwrap().operation,
            EffectOperation::DestroyPersistent {
                persistent_effect_id: Some(effect_id),
                count: 3,
                radius: Some(radius),
                which_location,
            } if effect_id.as_ref() == "Create"
                && radius.resolved == Some(4.5)
                && which_location.as_ref() == "TargetUnitOrPoint"
        ));
    }

    #[test]
    fn force_and_order_cancel_preserve_authored_targeting() {
        let catalog = catalog(
            br#"<Catalog>
            <CEffectSet id="Root"><EffectArray value="Push"/><EffectArray value="Cancel"/></CEffectSet>
            <CEffectApplyForce id="Push">
                <WhichUnit Value="Target"/>
                <WhichLocation>
                    <Value value="OriginPoint"/>
                    <LineDashType value="AllowedInUnpathable"/>
                </WhichLocation>
                <Amount value="16"/>
            </CEffectApplyForce>
            <CEffectCancelOrder id="Cancel"><WhichUnit Value="Target"/></CEffectCancelOrder>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("Root").unwrap();
        assert!(matches!(
            &graph.node("Push").unwrap().operation,
            EffectOperation::ApplyForce {
                which_unit,
                which_location,
                amount,
                allow_unpathable: true,
            } if which_unit.as_ref() == "Target"
                && which_location.as_ref() == "OriginPoint"
                && amount.resolved == Some(16.0)
        ));
        assert!(matches!(
            &graph.node("Cancel").unwrap().operation,
            EffectOperation::CancelOrder { which_unit }
                if which_unit.as_ref() == "Target"
        ));
    }

    #[test]
    fn compiles_jaina_summon_with_constant_vitals_and_spawn_callback() {
        let catalog = catalog(br#"<Catalog>
            <const id="$ElementalHealth" value="1000"/>
            <const id="$ElementalDuration" value="40"/>
            <const id="$ElementalDecay" value="/($ElementalHealth $ElementalDuration)"/>
            <CUnit id="JainaWaterElemental">
                <Radius value="0.75"/><SeparationRadius value="0.75"/>
                <Speed value="3"/><Acceleration value="1000"/><Sight value="10"/>
                <LifeStart value="$ElementalHealth"/><LifeMax value="$ElementalHealth"/><LifeRegenRate value="-$ElementalDecay"/>
                <BehaviorArray Link="JainaElementalBirthBehavior"/>
            </CUnit>
            <CBehaviorBuff id="JainaElementalBirthBehavior"><InitialEffect value="JainaElementalBirthSet"/></CBehaviorBuff>
            <CEffectSet id="JainaElementalBirthSet"/>
            <CEffectSet id="JainaWaterElementalInitialSet"><EffectArray value="JainaSummonWaterElementalCreateUnit"/></CEffectSet>
            <CEffectCreateUnit id="JainaSummonWaterElementalCreateUnit"><SpawnUnit value="JainaWaterElemental"/><SpawnEffect value="JainaSummonWaterElementalSpawnSet"/></CEffectCreateUnit>
            <CEffectSet id="JainaSummonWaterElementalSpawnSet"><EffectArray value="JainaSummonWaterElementalApplyBehavior"/></CEffectSet>
            <CEffectApplyBehavior id="JainaSummonWaterElementalApplyBehavior"><Behavior value="JainaWaterElementalTimedLife"/></CEffectApplyBehavior>
        </Catalog>"#);
        assert_eq!(catalog.number("$ElementalHealth"), Some(1000.0));
        assert_eq!(catalog.number("-$ElementalDecay"), Some(-25.0));
        let summon = catalog.unit_definition("JainaWaterElemental").unwrap();
        assert_eq!(summon.vitals[0].regeneration_per_second, -25.0);
        let graph = catalog
            .compile_effect_graph("JainaWaterElementalInitialSet")
            .unwrap();
        let create = graph.node("JainaSummonWaterElementalCreateUnit").unwrap();
        assert!(matches!(
            &create.operation,
            EffectOperation::CreateUnit { unit_id, spawn_effect_id: Some(link), .. }
                if unit_id.as_ref() == "JainaWaterElemental"
                    && link.as_ref() == "JainaSummonWaterElementalSpawnSet"
        ));
        assert!(create
            .behavior_dependencies
            .iter()
            .any(|behavior| behavior.as_ref() == "JainaElementalBirthBehavior"));
        assert!(graph.node("JainaElementalBirthSet").is_some());
        assert!(graph
            .node("JainaSummonWaterElementalApplyBehavior")
            .is_some());
    }

    #[test]
    fn compiles_retail_behavior_count_vitals_cooldown_orders_and_teleport() {
        let catalog = catalog(br#"<Catalog>
            <CAbilEffectTarget id="Dash"><Effect value="DashTeleport"/></CAbilEffectTarget>
            <CEffectSet id="Root">
                <EffectArray value="ApplyStacks"/><EffectArray value="PercentDamage"/>
                <EffectArray value="Modify"/><EffectArray value="Order"/>
            </CEffectSet>
            <CEffectApplyBehavior id="ApplyStacks"><Behavior value="ArmorDown"/><Count value="3"/><Flags index="UseDuration" value="1"/><Duration value="4"/></CEffectApplyBehavior>
            <CBehaviorBuff id="ArmorDown"><Duration value="3"/><MaxStackCount value="20"/></CBehaviorBuff>
            <CEffectDamage id="PercentDamage"><Amount value="25"/><VitalFractionMax index="Life" value="0.1"/></CEffectDamage>
            <CEffectModifyUnit id="Modify">
                <ImpactUnit Value="Caster"/>
                <VitalArray index="Energy"><Change value="5"/><ChangeFraction value="0.02"/></VitalArray>
                <Cost Abil="Dash,Execute" CooldownOperation="Add" CooldownTimeUse="-3"/>
            </CEffectModifyUnit>
            <CEffectIssueOrder id="Order"><WhichUnit Value="Caster"/><Abil value="Dash"/><Target Value="TargetPoint"/></CEffectIssueOrder>
            <CEffectTeleport id="DashTeleport"><WhichUnit Value="Caster"/><TargetLocation Value="TargetPoint"/></CEffectTeleport>
        </Catalog>"#);
        let graph = catalog.compile_effect_graph("Root").unwrap();
        assert!(matches!(
            &graph.node("ApplyStacks").unwrap().operation,
            EffectOperation::ApplyBehavior { count: 3, duration: Some(duration), .. }
                if duration.resolved == Some(4.0)
        ));
        assert!(matches!(
            &graph.node("PercentDamage").unwrap().operation,
            EffectOperation::Damage { vital_fraction_max, .. }
                if vital_fraction_max[0].vital.as_ref() == "Life"
                    && vital_fraction_max[0].change_fraction.as_ref().and_then(|value| value.resolved) == Some(0.1)
        ));
        assert!(matches!(
            &graph.node("Modify").unwrap().operation,
            EffectOperation::ModifyUnit { vital_changes, cooldown_changes, .. }
                if vital_changes[0].vital.as_ref() == "Energy"
                    && vital_changes[0].change.as_ref().and_then(|value| value.resolved) == Some(5.0)
                    && cooldown_changes[0].time.resolved == Some(-3.0)
        ));
        assert!(matches!(
            &graph.node("Order").unwrap().operation,
            EffectOperation::IssueOrder { effect_id: Some(effect), .. }
                if effect.as_ref() == "DashTeleport"
        ));
        assert!(matches!(
            &graph.node("DashTeleport").unwrap().operation,
            EffectOperation::Teleport { target_location, .. }
                if target_location.as_ref() == "TargetPoint"
        ));
    }

    #[test]
    fn compiles_abort_offset_and_player_scoped_catalog_operations() {
        let catalog = catalog(
            br#"<Catalog>
            <CAccumulatorToken id="BaseAccumulator"><Scale value="1"/><Offset value="0"/><UnitSource Value="Source"/></CAccumulatorToken>
            <CAccumulatorToken id="QuestDamage" parent="BaseAccumulator"><TokenId value="QuestStack"/><Scale value="4"/><MaxAccumulation value="40"/></CAccumulatorToken>
            <CEffectSet id="Root">
                <EffectArray value="Abort"/><EffectArray value="Offset"/>
                <EffectArray value="Player"/><EffectArray value="Catalog"/>
            </CEffectSet>
            <CEffectAbortMissile id="Abort"><WhichUnit Effect="Launch" Value="TargetUnit"/></CEffectAbortMissile>
            <CEffectApplyOffset id="Offset">
                <Effect value="Damage"/>
                <SourceOffset>
                    <WhichLocation Effect="Root" Value="CasterUnit"/>
                    <OffsetVectorStartLocation Effect="Root" Value="CasterUnit"/>
                    <OffsetVectorEndLocation Effect="Root" Value="TargetUnit"/>
                </SourceOffset>
                <TargetOffset OffsetType="OffsetByUnitRadius">
                    <WhichLocation Effect="Root" Value="TargetUnit"/>
                    <OffsetVectorStartLocation Effect="Root" Value="CasterUnit"/>
                    <OffsetVectorEndLocation Effect="Root" Value="TargetUnit"/>
                </TargetOffset>
            </CEffectApplyOffset>
            <CEffectDamage id="Damage"><Amount value="10"/></CEffectDamage>
            <CEffectModifyPlayer id="Player">
                <WhichPlayer Value="Caster"/>
                <EffectArray Operation="Set" Reference="Effect,Damage,Amount" Value="25"/>
                <Cost><Cooldown><Link value="Abil/Blink"/><Location value="Player"/><Operation value="Add"/><TimeUse value="-5"/></Cooldown></Cost>
            </CEffectModifyPlayer>
            <CEffectModifyCatalogNumeric id="Catalog">
                <WhichPlayer Value="Caster"/>
                <CatalogModifications Operation="Add" Reference="Effect,Damage,Amount">
                    <Value value="0"><AccumulatorArray value="QuestDamage"/></Value>
                </CatalogModifications>
            </CEffectModifyCatalogNumeric>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("Root").unwrap();
        assert!(graph.node("Damage").is_some());
        assert!(matches!(
            &graph.node("Abort").unwrap().operation,
            EffectOperation::AbortMissile { which_unit }
                if which_unit.effect_id.as_deref() == Some("Launch")
                    && which_unit.value.as_ref() == "TargetUnit"
        ));
        assert!(matches!(
            &graph.node("Offset").unwrap().operation,
            EffectOperation::ApplyOffset { effect_id, target_offset, .. }
                if effect_id.as_ref() == "Damage"
                    && target_offset.offset_type.as_ref() == "OffsetByUnitRadius"
                    && target_offset.location.effect_id.as_deref() == Some("Root")
        ));
        assert!(matches!(
            &graph.node("Player").unwrap().operation,
            EffectOperation::ModifyPlayer { which_player, catalog_modifications, cooldown_changes }
                if which_player.as_ref() == "Caster"
                    && catalog_modifications[0].value.resolved == Some(25.0)
                    && catalog_modifications[0].base_value.as_ref().and_then(|value| value.resolved) == Some(10.0)
                    && cooldown_changes[0].ability_id.as_ref() == "Blink"
                    && cooldown_changes[0].time.resolved == Some(-5.0)
        ));
        assert!(matches!(
            &graph.node("Catalog").unwrap().operation,
            EffectOperation::ModifyCatalogNumeric { catalog_modifications, .. }
                if matches!(
                    &catalog_modifications[0].accumulators[0].kind,
                    EffectCatalogAccumulatorKind::Token { token_id }
                        if token_id.as_deref() == Some("QuestStack")
                )
                    && catalog_modifications[0].accumulators[0].scale.resolved == Some(4.0)
                    && catalog_modifications[0].accumulators[0].maximum.as_ref().and_then(|value| value.resolved) == Some(40.0)
        ));
    }

    #[test]
    fn compiles_retail_timed_vitals_and_tracked_unit_accumulator_fields_losslessly() {
        let catalog = catalog(
            br#"<Catalog>
            <CAccumulatorTimed id="Timed">
                <TimestampBehavior value="SlowTimestamp"/>
                <OffsetStartLoop value="2"/><StepLoops value="16"/>
                <MultiplierPerStep value="0.1"/><MaxStepCount value="9"/><CritStep value="4"/>
            </CAccumulatorTimed>
            <CAccumulatorVitals id="Vitals">
                <Ratio value="0.02"/><Missing value="1"/><VitalType value="Life"/>
                <ModificationType value="PerUnit"/>
                <ClampToMaxVitalForFractionalDamage value="1"/>
            </CAccumulatorVitals>
            <CAccumulatorTrackedUnitCount id="Tracked">
                <TrackerUnit Value="Source"/><TrackingBehavior value="UnitTracker"/>
                <TrackedUnitValidatorArray value="HeroOnly"/>
                <TrackedUnitValidatorArray value="AliveOnly"/>
                <TrackedUnitFilters value="Visible;Enemy"/>
            </CAccumulatorTrackedUnitCount>
            </Catalog>"#,
        );

        let timed = catalog_accumulator(&catalog, "Timed").unwrap();
        assert!(matches!(
            timed.kind,
            EffectCatalogAccumulatorKind::Timed {
                ref timestamp_behavior,
                ref offset_start_loop,
                ref step_loops,
                ref multiplier_per_step,
                ref max_step_count,
                ref crit_step,
            } if timestamp_behavior.as_deref() == Some("SlowTimestamp")
                && offset_start_loop.as_ref().and_then(|value| value.resolved) == Some(2.0)
                && step_loops.as_ref().and_then(|value| value.resolved) == Some(16.0)
                && multiplier_per_step.as_ref().and_then(|value| value.resolved) == Some(0.1)
                && max_step_count.as_ref().and_then(|value| value.resolved) == Some(9.0)
                && crit_step.as_ref().and_then(|value| value.resolved) == Some(4.0)
        ));

        let vitals = catalog_accumulator(&catalog, "Vitals").unwrap();
        assert!(matches!(
            vitals.kind,
            EffectCatalogAccumulatorKind::Vitals {
                ref ratio,
                missing: Some(true),
                ref vital_type,
                ref modification_type,
                clamp_to_max_vital_for_fractional_damage: Some(true),
                ..
            } if ratio.as_ref().and_then(|value| value.resolved) == Some(0.02)
                && vital_type.as_deref() == Some("Life")
                && modification_type.as_deref() == Some("PerUnit")
        ));

        let tracked = catalog_accumulator(&catalog, "Tracked").unwrap();
        assert!(matches!(
            tracked.kind,
            EffectCatalogAccumulatorKind::TrackedUnitCount {
                ref tracker_unit,
                ref tracking_behavior,
                ref tracked_unit_validators,
                ref tracked_unit_filters,
            } if tracker_unit.as_deref() == Some("Source")
                && tracking_behavior.as_deref() == Some("UnitTracker")
                && tracked_unit_validators.iter().map(AsRef::as_ref).collect::<Vec<&str>>()
                    == ["HeroOnly", "AliveOnly"]
                && tracked_unit_filters.as_deref() == Some("Visible;Enemy")
        ));
    }

    #[test]
    fn compiles_each_retail_tracked_unit_operation_without_class_name_heuristics() {
        let catalog = catalog(
            br#"<Catalog>
            <CEffectSet id="Root">
                <EffectArray value="Add"/><EffectArray value="Remove"/>
                <EffectArray value="Clear"/><EffectArray value="Enumerate"/>
            </CEffectSet>
            <CEffectAddTrackedUnit id="Add">
                <BehaviorLink value="TrackerBehavior"/>
                <TrackerUnit Value="Caster"/><TrackedUnit Value="Target"/>
            </CEffectAddTrackedUnit>
            <CEffectRemoveTrackedUnit id="Remove">
                <BehaviorLink value="TrackerBehavior"/>
                <TrackerUnit Value="Caster"/><TrackedUnit Value="Target"/>
            </CEffectRemoveTrackedUnit>
            <CEffectClearTrackedUnits id="Clear">
                <BehaviorLink value="TrackerBehavior"/><TrackerUnit Value="Caster"/>
            </CEffectClearTrackedUnits>
            <CEffectEnumTrackedUnits id="Enumerate">
                <BehaviorLink value="TrackerBehavior"/><TrackerUnit Value="Caster"/>
                <Effect value="Child"/>
            </CEffectEnumTrackedUnits>
            <CEffectSet id="Child"/>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("Root").unwrap();
        assert!(matches!(
            &graph.node("Add").unwrap().operation,
            EffectOperation::Tracker {
                operation: TrackedUnitOperation::Add,
                behavior_id,
                tracker_unit,
                tracked_unit,
            } if behavior_id.as_ref() == "TrackerBehavior"
                && tracker_unit.as_ref() == "Caster"
                && tracked_unit.as_ref() == "Target"
        ));
        assert!(matches!(
            &graph.node("Remove").unwrap().operation,
            EffectOperation::Tracker {
                operation: TrackedUnitOperation::Remove,
                ..
            }
        ));
        assert!(matches!(
            &graph.node("Clear").unwrap().operation,
            EffectOperation::Tracker {
                operation: TrackedUnitOperation::Clear,
                ..
            }
        ));
        assert!(matches!(
            &graph.node("Enumerate").unwrap().operation,
            EffectOperation::EnumerateTrackedUnits {
                behavior_id,
                tracker_unit,
                effect_id,
            } if behavior_id.as_ref() == "TrackerBehavior"
                && tracker_unit.as_ref() == "Caster"
                && effect_id.as_ref() == "Child"
        ));
        assert!(graph.node("Child").is_some());
    }

    #[test]
    fn transfer_behavior_preserves_authored_units_count_and_flags() {
        let catalog = catalog(
            br#"<Catalog>
            <CEffectTransferBehavior id="TransferQuestStack">
                <LaunchUnit Effect="LaunchContext" Value="Source"/>
                <ImpactUnit Value="Target"/>
                <Behavior value="QuestToken"/>
                <Count value="1"/>
                <Copy value="1"/>
                <Preserve value="1"/>
            </CEffectTransferBehavior>
            <CBehaviorTokenCounter id="QuestToken"/>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("TransferQuestStack").unwrap();
        assert!(matches!(
            &graph.node("TransferQuestStack").unwrap().operation,
            EffectOperation::TransferBehavior {
                behavior_id,
                launch_unit,
                impact_unit,
                count: Some(count),
                copy: true,
                preserve: true,
            } if behavior_id.as_ref() == "QuestToken"
                && launch_unit.effect_id.as_deref() == Some("LaunchContext")
                && launch_unit.value.as_ref() == "Source"
                && impact_unit.effect_id.is_none()
                && impact_unit.value.as_ref() == "Target"
                && count.resolved == Some(1.0)
        ));
    }

    #[test]
    fn kinetic_effects_compile_to_typed_operations_with_exact_units() {
        let catalog = catalog(
            br#"<Catalog>
            <CEffectSet id="Root">
                <EffectArray value="ApplyOrbit"/><EffectArray value="RemoveOrbit"/>
                <EffectArray value="UseGhoul"/>
            </CEffectSet>
            <CEffectApplyKinetic id="ApplyOrbit">
                <Kinetic value="OrbitSet"/><ImpactUnit Value="Source"/>
            </CEffectApplyKinetic>
            <CEffectRemoveKinetic id="RemoveOrbit">
                <KineticLink value="OrbitSet"/>
            </CEffectRemoveKinetic>
            <CEffectUseMagazine id="UseGhoul">
                <TargetLocation Value="TargetPoint"/>
                <AmmoEffect value="ApplyGhoulController"/>
            </CEffectUseMagazine>
            <CEffectSet id="ApplyGhoulController"/>
        </Catalog>"#,
        );
        let graph = catalog.compile_effect_graph("Root").unwrap();
        assert!(matches!(
            &graph.node("ApplyOrbit").unwrap().operation,
            EffectOperation::ApplyKinetic { kinetic_id, impact_unit }
                if kinetic_id.as_ref() == "OrbitSet" && impact_unit.as_ref() == "Source"
        ));
        assert!(matches!(
            &graph.node("RemoveOrbit").unwrap().operation,
            EffectOperation::RemoveKinetic { kinetic_id, impact_unit }
                if kinetic_id.as_ref() == "OrbitSet" && impact_unit.as_ref() == "Target"
        ));
        assert!(matches!(
            &graph.node("UseGhoul").unwrap().operation,
            EffectOperation::UseMagazine { target_location, ammo_effect_id }
                if target_location.as_ref() == "TargetPoint"
                    && ammo_effect_id.as_deref() == Some("ApplyGhoulController")
        ));
        assert!(graph.node("ApplyGhoulController").is_some());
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
