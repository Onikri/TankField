#![forbid(unsafe_code)]

//! Runtime definitions compiled directly from the ordered HotS GameData
//! catalog stream.  This crate intentionally has no dependency on the legacy
//! replay engine: retail catalog records and their authored defaults are the
//! only source of gameplay definitions.

use hots_formats::stormmap::{
    retail_gameplay_class_default_chain, retail_gameplay_family_for_class, CatalogNode,
    CatalogRecord,
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
    sync::Arc,
};

const CLASS_DEFAULT_PREFIX: &str = "__default__:";
const STRUCT_DEFAULT_PREFIX: &str = "__struct_default__:";

/// Ordered retail catalog layers required by the new runtime.
///
/// Catalog families are added one typed compiler at a time. Unsupported
/// families are retained by the lossless parser but are not interpreted here;
/// they receive no guessed fallback behavior.
#[derive(Debug, Default)]
pub struct RetailRuntimeCatalog {
    ability_layers: HashMap<String, Vec<CatalogRecord>>,
    effect_layers: HashMap<String, Vec<CatalogRecord>>,
    family_layers: HashMap<String, HashMap<String, Vec<CatalogRecord>>>,
    class_defaults: HashMap<String, Vec<CatalogRecord>>,
    struct_defaults: HashMap<String, Vec<CatalogRecord>>,
}

impl RetailRuntimeCatalog {
    pub fn push(&mut self, record: &CatalogRecord) {
        let class_key = canonical(record.class.as_ref());
        if record.id.starts_with(STRUCT_DEFAULT_PREFIX) {
            self.struct_defaults
                .entry(class_key)
                .or_default()
                .push(record.clone());
        } else if record.id.starts_with(CLASS_DEFAULT_PREFIX) {
            self.class_defaults
                .entry(class_key)
                .or_default()
                .push(record.clone());
        } else if let Some(family) = gameplay_family_for_class(record.class.as_ref()) {
            self.family_layers
                .entry(family.to_owned())
                .or_default()
                .entry(canonical(record.id.as_ref()))
                .or_default()
                .push(record.clone());
            if family == "ability" {
                self.ability_layers
                    .entry(canonical(record.id.as_ref()))
                    .or_default()
                    .push(record.clone());
            } else if family == "effect" {
                self.effect_layers
                    .entry(canonical(record.id.as_ref()))
                    .or_default()
                    .push(record.clone());
            }
        }
    }

    /// Compiles an effective record for every gameplay catalog family used by
    /// retail hero data. Unknown fields remain in their original ordered node
    /// form; typed runtime compilers can therefore be added without reparsing
    /// XML or discarding authored data.
    pub fn compile_record(
        &self,
        family: &str,
        id: &str,
    ) -> Result<CompiledCatalogRecord, CatalogCompileError> {
        let family = canonical(family);
        let mut visiting = HashSet::new();
        let mut inherited_layers = Vec::new();
        let (record_id, class) =
            self.collect_family_layers(&family, id, &mut visiting, &mut inherited_layers)?;
        let tokens = record_template_tokens(record_id.as_ref(), &inherited_layers);
        let mut nodes = Vec::new();
        let default_chain = retail_gameplay_class_default_chain(class.as_ref())
            .ok_or_else(|| CatalogCompileError::UnsupportedCatalogClass(class.clone()))?;
        for default_class in default_chain {
            self.append_class_defaults_with_tokens(default_class, &mut nodes, &tokens);
        }
        for layer in inherited_layers {
            append_rebased_nodes_with_tokens(&mut nodes, layer.nodes.as_ref(), &tokens);
        }
        Ok(CompiledCatalogRecord {
            family: Arc::from(family),
            id: record_id,
            class,
            nodes: nodes.into(),
        })
    }

    pub fn compile_effect(&self, id: &str) -> Result<CompiledEffect, CatalogCompileError> {
        let mut visiting = HashSet::new();
        let mut inherited_layers = Vec::new();
        let (effect_id, class) =
            self.collect_effect_layers(id, &mut visiting, &mut inherited_layers)?;

        let mut nodes = Vec::new();
        let default_chain = retail_gameplay_class_default_chain(class.as_ref())
            .ok_or_else(|| CatalogCompileError::UnsupportedCatalogClass(class.clone()))?;
        for default_class in default_chain {
            self.append_class_defaults(default_class, &mut nodes);
        }
        for layer in inherited_layers {
            append_rebased_nodes(&mut nodes, layer.nodes.as_ref());
        }

        let marker = self.compile_effect_marker(effect_id.as_ref(), &nodes);
        Ok(CompiledEffect {
            id: effect_id,
            class,
            marker,
        })
    }

    pub fn compile_ability(&self, id: &str) -> Result<CompiledAbility, CatalogCompileError> {
        let mut visiting = HashSet::new();
        let mut inherited_layers = Vec::new();
        let (ability_id, class) =
            self.collect_ability_layers(id, &mut visiting, &mut inherited_layers)?;
        if retail_gameplay_family_for_class(class.as_ref()) != Some("ability") {
            return Err(CatalogCompileError::UnsupportedAbilityClass(class));
        }
        let default_chain = retail_gameplay_class_default_chain(class.as_ref())
            .ok_or_else(|| CatalogCompileError::UnsupportedCatalogClass(class.clone()))?;

        let mut nodes = Vec::new();
        for default_class in default_chain {
            self.append_class_defaults(default_class, &mut nodes);
        }
        for layer in inherited_layers {
            append_rebased_nodes(&mut nodes, layer.nodes.as_ref());
        }

        let mut command_defaults = Vec::new();
        if let Some(layers) = self.struct_defaults.get(&canonical("SAbilCmdButton")) {
            for layer in layers {
                append_rebased_nodes(&mut command_defaults, layer.nodes.as_ref());
            }
        }
        let mut cost_defaults = Vec::new();
        if let Some(layers) = self.struct_defaults.get(&canonical("SCost")) {
            for layer in layers {
                append_rebased_nodes(&mut cost_defaults, layer.nodes.as_ref());
            }
        }

        Ok(compile_ability_record(
            ability_id,
            class,
            &nodes,
            &command_defaults,
            &cost_defaults,
        ))
    }

    fn collect_ability_layers<'a>(
        &'a self,
        id: &str,
        visiting: &mut HashSet<String>,
        output: &mut Vec<&'a CatalogRecord>,
    ) -> Result<(Arc<str>, Arc<str>), CatalogCompileError> {
        let key = canonical(id);
        if !visiting.insert(key.clone()) {
            return Err(CatalogCompileError::AbilityParentCycle(Arc::from(id)));
        }
        let layers = self
            .ability_layers
            .get(&key)
            .ok_or_else(|| CatalogCompileError::MissingAbility(Arc::from(id)))?;
        let concrete = layers
            .last()
            .expect("ability layer map never stores an empty vector");

        if let Some(parent) = layers
            .iter()
            .rev()
            .find_map(|layer| layer.parent.as_deref())
        {
            self.collect_ability_layers(parent, visiting, output)?;
        }
        output.extend(layers.iter());
        visiting.remove(&key);
        Ok((concrete.id.clone(), concrete.class.clone()))
    }

    fn collect_effect_layers<'a>(
        &'a self,
        id: &str,
        visiting: &mut HashSet<String>,
        output: &mut Vec<&'a CatalogRecord>,
    ) -> Result<(Arc<str>, Arc<str>), CatalogCompileError> {
        let key = canonical(id);
        if !visiting.insert(key.clone()) {
            return Err(CatalogCompileError::ParentCycle(Arc::from(id)));
        }
        let layers = self
            .effect_layers
            .get(&key)
            .ok_or_else(|| CatalogCompileError::MissingEffect(Arc::from(id)))?;
        let concrete = layers
            .last()
            .expect("effect layer map never stores an empty vector");

        if let Some(parent) = layers
            .iter()
            .rev()
            .find_map(|layer| layer.parent.as_deref())
        {
            self.collect_effect_layers(parent, visiting, output)?;
        }
        output.extend(layers.iter());
        visiting.remove(&key);
        Ok((concrete.id.clone(), concrete.class.clone()))
    }

    fn collect_family_layers<'a>(
        &'a self,
        family: &str,
        id: &str,
        visiting: &mut HashSet<String>,
        output: &mut Vec<&'a CatalogRecord>,
    ) -> Result<(Arc<str>, Arc<str>), CatalogCompileError> {
        let key = canonical(id);
        if !visiting.insert(key.clone()) {
            return Err(CatalogCompileError::RecordParentCycle {
                family: Arc::from(family),
                id: Arc::from(id),
            });
        }
        let layers = self
            .family_layers
            .get(family)
            .and_then(|records| records.get(&key))
            .ok_or_else(|| CatalogCompileError::MissingRecord {
                family: Arc::from(family),
                id: Arc::from(id),
            })?;
        let concrete = layers
            .last()
            .expect("gameplay family layer map never stores an empty vector");
        if let Some(parent) = layers
            .iter()
            .rev()
            .find_map(|layer| layer.parent.as_deref())
        {
            self.collect_family_layers(family, parent, visiting, output)?;
        }
        output.extend(layers.iter());
        visiting.remove(&key);
        Ok((concrete.id.clone(), concrete.class.clone()))
    }

    fn append_class_defaults(&self, class: &str, target: &mut Vec<CatalogNode>) {
        if let Some(layers) = self.class_defaults.get(&canonical(class)) {
            for layer in layers {
                append_rebased_nodes(target, layer.nodes.as_ref());
            }
        }
    }

    fn append_class_defaults_with_tokens(
        &self,
        class: &str,
        target: &mut Vec<CatalogNode>,
        tokens: &HashMap<String, Arc<str>>,
    ) {
        if let Some(layers) = self.class_defaults.get(&canonical(class)) {
            for layer in layers {
                append_rebased_nodes_with_tokens(target, layer.nodes.as_ref(), tokens);
            }
        }
    }

    fn compile_effect_marker(&self, effect_id: &str, effect_nodes: &[CatalogNode]) -> EffectMarker {
        let mut builder = MarkerBuilder::default();
        if let Some(defaults) = self.struct_defaults.get(&canonical("SMarker")) {
            for record in defaults {
                builder.apply_nodes(record.nodes.as_ref(), "");
            }
        }
        builder.apply_nodes(effect_nodes, "Marker");
        builder.finish(effect_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledEffect {
    pub id: Arc<str>,
    pub class: Arc<str>,
    pub marker: EffectMarker,
}

#[derive(Debug, Clone)]
pub struct CompiledCatalogRecord {
    pub family: Arc<str>,
    pub id: Arc<str>,
    pub class: Arc<str>,
    pub nodes: Arc<[CatalogNode]>,
}

impl CompiledCatalogRecord {
    pub fn scalar(&self, path: &str, attribute: &str) -> Option<&str> {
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
}

/// Common CAbil data compiled without converting authored expressions
/// to guessed numeric constants. Values such as catalog references and
/// accumulators remain intact until the runtime expression evaluator handles
/// their exact GameData form. Class-specific nodes remain available through
/// `compile_record`; this typed view covers the command/stage contract shared
/// by every class in the exact Base97771 ability-family allow-list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledAbility {
    pub id: Arc<str>,
    pub class: Arc<str>,
    pub effect_id: Option<Arc<str>>,
    pub cursor_effect_id: Option<Arc<str>>,
    pub prep_effect_id: Option<Arc<str>>,
    pub targeting_enter_effect_id: Option<Arc<str>>,
    pub targeting_exit_effect_id: Option<Arc<str>>,
    pub unit_owner_cleanup_effect_id: Option<Arc<str>>,
    pub cast_outro_effect_id: Option<Arc<str>>,
    pub targeting: AbilityTargeting,
    pub timing: AbilityTiming,
    pub flags: Arc<[Arc<str>]>,
    pub shared_flags: Arc<[Arc<str>]>,
    pub stages: AbilityStageRules,
    pub commands: Arc<[AbilityCommand]>,
    pub costs: AbilityCosts,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbilityTargeting {
    pub range: Option<Arc<str>>,
    pub minimum_range: Option<Arc<str>>,
    pub vector_range: Option<Arc<str>>,
    pub follow_range: Option<Arc<str>>,
    pub auto_cast_range: Option<Arc<str>>,
    pub arc: Option<Arc<str>>,
    pub tracking_arc: Option<Arc<str>>,
    pub range_slop: Option<Arc<str>>,
    pub arc_slop: Option<Arc<str>>,
    pub target_filters: Option<Arc<str>>,
    pub auto_cast_filters: Option<Arc<str>>,
    pub auto_cast_acquire_level: Option<Arc<str>>,
    pub set_last_target: Option<Arc<str>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbilityTiming {
    pub prep_time: Option<Arc<str>>,
    pub cast_intro_time: Option<Arc<str>>,
    pub cast_outro_time: Option<Arc<str>>,
    pub finish_time: Option<Arc<str>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbilityStageRules {
    pub refund: Arc<[Arc<str>]>,
    pub use_marker: Arc<[Arc<str>]>,
    pub pauseable: Arc<[Arc<str>]>,
    pub preemptable: Arc<[Arc<str>]>,
    pub validated: Arc<[Arc<str>]>,
    pub auto_queue: Arc<[Arc<str>]>,
    pub uninterruptible: Arc<[Arc<str>]>,
    pub interrupt: Arc<[Arc<str>]>,
    pub cancelable: Arc<[Arc<str>]>,
    pub show_progress: Arc<[Arc<str>]>,
}

/// One effective CmdButtonArray entry. All root attributes are retained so a
/// future command-state machine does not need to reparse XML when a hero uses
/// a less common authored field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbilityCommand {
    pub index: Arc<str>,
    pub fields: Arc<[(Arc<str>, Arc<str>)]>,
    pub flags: Arc<[Arc<str>]>,
}

/// Effective SCost structures for the three CAbilEffect spending paths.
/// Nodes retain every authored attribute so charge/cooldown/vital evaluators
/// can be implemented without reparsing or inventing missing values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbilityCosts {
    pub cast: AuthoredCost,
    pub cancel: AuthoredCost,
    pub interrupt: AuthoredCost,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthoredCost {
    pub nodes: Arc<[AuthoredCostNode]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredCostNode {
    pub path: Arc<str>,
    pub index: Option<Arc<str>>,
    pub attributes: Arc<[(Arc<str>, Arc<str>)]>,
}

fn compile_ability_record(
    ability_id: Arc<str>,
    class: Arc<str>,
    nodes: &[CatalogNode],
    command_defaults: &[CatalogNode],
    cost_defaults: &[CatalogNode],
) -> CompiledAbility {
    let link =
        |path| authored_value(nodes, path).map(|value| expand_id(value, ability_id.as_ref()));
    CompiledAbility {
        id: ability_id.clone(),
        class,
        effect_id: link("Effect"),
        cursor_effect_id: link("CursorEffect"),
        prep_effect_id: link("PrepEffect"),
        targeting_enter_effect_id: link("TargetingEnterEffect"),
        targeting_exit_effect_id: link("TargetingExitEffect"),
        unit_owner_cleanup_effect_id: link("UnitOwnerCleanupEffect"),
        cast_outro_effect_id: link("CastOutroTimeEffect"),
        targeting: AbilityTargeting {
            range: link("Range"),
            minimum_range: link("MinimumRange"),
            vector_range: link("VectorRange"),
            follow_range: link("FollowRange"),
            auto_cast_range: link("AutoCastRange"),
            arc: link("Arc"),
            tracking_arc: link("TrackingArc"),
            range_slop: link("RangeSlop"),
            arc_slop: link("ArcSlop"),
            target_filters: link("TargetFilters"),
            auto_cast_filters: link("AutoCastFilters"),
            auto_cast_acquire_level: link("AutoCastAcquireLevel"),
            set_last_target: link("SetLastTarget"),
        },
        timing: AbilityTiming {
            prep_time: link("PrepTime"),
            cast_intro_time: link("CastIntroTime"),
            cast_outro_time: link("CastOutroTime"),
            finish_time: link("FinishTime"),
        },
        flags: compiled_flags(nodes, "Flags"),
        shared_flags: compiled_flags(nodes, "SharedFlags"),
        stages: AbilityStageRules {
            refund: compiled_flags(nodes, "RefundArray"),
            use_marker: compiled_flags(nodes, "UseMarkerArray"),
            pauseable: compiled_flags(nodes, "PauseableArray"),
            preemptable: compiled_flags(nodes, "PreemptableArray"),
            validated: compiled_flags(nodes, "ValidatedArray"),
            auto_queue: compiled_flags(nodes, "AutoQueueArray"),
            uninterruptible: compiled_flags(nodes, "UninterruptibleArray"),
            interrupt: compiled_flags(nodes, "InterruptArray"),
            cancelable: compiled_flags(nodes, "CancelableArray"),
            show_progress: compiled_flags(nodes, "ShowProgressArray"),
        },
        commands: compile_ability_commands(nodes, ability_id.as_ref(), command_defaults),
        costs: AbilityCosts {
            cast: compile_authored_cost(nodes, "Cost", cost_defaults, ability_id.as_ref()),
            cancel: compile_authored_cost(nodes, "CancelCost", cost_defaults, ability_id.as_ref()),
            interrupt: compile_authored_cost(
                nodes,
                "InterruptCost",
                cost_defaults,
                ability_id.as_ref(),
            ),
        },
    }
}

fn compile_authored_cost(
    ability_nodes: &[CatalogNode],
    prefix: &str,
    cost_defaults: &[CatalogNode],
    ability_id: &str,
) -> AuthoredCost {
    let mut builder = AuthoredCostBuilder::default();
    for node in cost_defaults {
        builder.apply(node, node.path.as_ref(), ability_id);
    }
    for node in ability_nodes {
        if node.path.eq_ignore_ascii_case(prefix) {
            builder.apply(node, "", ability_id);
        } else if node
            .path
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            && node.path.as_bytes().get(prefix.len()) == Some(&b'.')
        {
            builder.apply(node, &node.path[prefix.len() + 1..], ability_id);
        }
    }
    builder.finish()
}

#[derive(Debug, Default)]
struct AuthoredCostBuilder {
    order: Vec<String>,
    nodes: HashMap<String, AuthoredCostNodeBuilder>,
}

#[derive(Debug)]
struct AuthoredCostNodeBuilder {
    path: Arc<str>,
    index: Option<Arc<str>>,
    attribute_order: Vec<String>,
    attributes: HashMap<String, (Arc<str>, Arc<str>)>,
}

impl AuthoredCostBuilder {
    fn apply(&mut self, node: &CatalogNode, relative_path: &str, ability_id: &str) {
        if relative_path.is_empty() && node.attribute("removed") == Some("1") {
            self.order.clear();
            self.nodes.clear();
            return;
        }
        // CAbilEffect Cost is effectively the SCost root. A few retail files
        // spell the only root entry as index="0"; that index must not split
        // it from the unindexed class default.
        let index = (!relative_path.is_empty())
            .then(|| node.attribute("index"))
            .flatten();
        let key = format!(
            "{}|{}",
            canonical(relative_path),
            index.map(canonical).unwrap_or_default()
        );
        if node.attribute("removed") == Some("1") {
            self.nodes.remove(&key);
            self.order.retain(|existing| existing != &key);
            return;
        }
        if !self.nodes.contains_key(&key) {
            self.order.push(key.clone());
        }
        let output = self
            .nodes
            .entry(key)
            .or_insert_with(|| AuthoredCostNodeBuilder {
                path: Arc::from(relative_path),
                index: index.map(Arc::from),
                attribute_order: Vec::new(),
                attributes: HashMap::new(),
            });
        for (name, value) in node.attributes.iter() {
            if name.eq_ignore_ascii_case("index") || name.eq_ignore_ascii_case("removed") {
                continue;
            }
            let attribute_key = canonical(name);
            if !output.attributes.contains_key(&attribute_key) {
                output.attribute_order.push(attribute_key.clone());
            }
            output.attributes.insert(
                attribute_key,
                (name.clone(), expand_id(value.as_ref(), ability_id)),
            );
        }
    }

    fn finish(mut self) -> AuthoredCost {
        AuthoredCost {
            nodes: self
                .order
                .into_iter()
                .filter_map(|key| self.nodes.remove(&key))
                .map(|mut node| AuthoredCostNode {
                    path: node.path,
                    index: node.index,
                    attributes: node
                        .attribute_order
                        .into_iter()
                        .filter_map(|key| node.attributes.remove(&key))
                        .collect::<Vec<_>>()
                        .into(),
                })
                .collect::<Vec<_>>()
                .into(),
        }
    }
}

fn compile_ability_commands(
    nodes: &[CatalogNode],
    ability_id: &str,
    command_defaults: &[CatalogNode],
) -> Arc<[AbilityCommand]> {
    let mut order = Vec::<String>::new();
    let mut builders = HashMap::<String, AbilityCommandBuilder>::new();
    for node in nodes {
        if node.path.eq_ignore_ascii_case("CmdButtonArray") {
            let Some(index) = node.attribute("index") else {
                continue;
            };
            let key = canonical(index);
            if node.attribute("removed") == Some("1") {
                builders.remove(&key);
                order.retain(|existing| existing != &key);
                continue;
            }
            if !builders.contains_key(&key) {
                order.push(key.clone());
            }
            let builder = builders
                .entry(key)
                .or_insert_with(|| AbilityCommandBuilder::new(index, command_defaults));
            builder.apply_root(node);
        } else if node.path.eq_ignore_ascii_case("CmdButtonArray.Flags") {
            let Some(parent) = node.parent.map(|parent| parent as usize) else {
                continue;
            };
            let Some(owner) = nodes.get(parent) else {
                continue;
            };
            if !owner.path.eq_ignore_ascii_case("CmdButtonArray") {
                continue;
            }
            let Some(index) = owner.attribute("index") else {
                continue;
            };
            if let Some(builder) = builders.get_mut(&canonical(index)) {
                builder.flags.apply(node);
            }
        }
    }
    order
        .into_iter()
        .filter_map(|key| builders.remove(&key))
        .map(|builder| builder.finish(ability_id))
        .collect::<Vec<_>>()
        .into()
}

#[derive(Debug)]
struct AbilityCommandBuilder {
    index: Arc<str>,
    field_order: Vec<String>,
    fields: HashMap<String, (Arc<str>, Arc<str>)>,
    flags: OrderedFlags,
}

impl AbilityCommandBuilder {
    fn new(index: &str, command_defaults: &[CatalogNode]) -> Self {
        let mut builder = Self {
            index: Arc::from(index),
            field_order: Vec::new(),
            fields: HashMap::new(),
            flags: OrderedFlags::default(),
        };
        for node in command_defaults {
            if node.path.eq_ignore_ascii_case("Flags") {
                builder.flags.apply(node);
            }
        }
        builder
    }

    fn apply_root(&mut self, node: &CatalogNode) {
        for (name, value) in node.attributes.iter() {
            if name.eq_ignore_ascii_case("index") || name.eq_ignore_ascii_case("removed") {
                continue;
            }
            let key = canonical(name);
            if !self.fields.contains_key(&key) {
                self.field_order.push(key.clone());
            }
            self.fields.insert(key, (name.clone(), value.clone()));
        }
    }

    fn finish(mut self, ability_id: &str) -> AbilityCommand {
        AbilityCommand {
            index: self.index,
            fields: self
                .field_order
                .into_iter()
                .filter_map(|key| self.fields.remove(&key))
                .map(|(name, value)| (name, expand_id(value.as_ref(), ability_id)))
                .collect::<Vec<_>>()
                .into(),
            flags: self.flags.finish(),
        }
    }
}

/// Exact authored effect marker after SMarker, CEffect, derived-class, parent
/// and concrete record layers have been applied in retail order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectMarker {
    pub link: Arc<str>,
    pub match_flags: Arc<[Arc<str>]>,
    pub mismatch_flags: Arc<[Arc<str>]>,
}

#[derive(Debug, Default)]
struct MarkerBuilder {
    link: Option<Arc<str>>,
    match_flags: OrderedFlags,
    mismatch_flags: OrderedFlags,
}

impl MarkerBuilder {
    fn apply_nodes(&mut self, nodes: &[CatalogNode], prefix: &str) {
        let root = prefix;
        let link_path = joined(prefix, "Link");
        let match_path = joined(prefix, "MatchFlags");
        let mismatch_path = joined(prefix, "MismatchFlags");

        for node in nodes {
            if node.path.eq_ignore_ascii_case(root) {
                if node.attribute("removed") == Some("1") {
                    self.link = None;
                    self.match_flags.clear();
                    self.mismatch_flags.clear();
                    continue;
                }
                if let Some(link) = node.attribute("Link") {
                    self.link = Some(Arc::from(link));
                }
            } else if node.path.eq_ignore_ascii_case(&link_path) {
                if node.attribute("removed") == Some("1") {
                    self.link = None;
                } else if let Some(link) = node.attribute("value") {
                    self.link = Some(Arc::from(link));
                }
            } else if node.path.eq_ignore_ascii_case(&match_path) {
                self.match_flags.apply(node);
            } else if node.path.eq_ignore_ascii_case(&mismatch_path) {
                self.mismatch_flags.apply(node);
            }
        }
    }

    fn finish(self, effect_id: &str) -> EffectMarker {
        let link = self.link.unwrap_or_else(|| Arc::from(""));
        EffectMarker {
            link: Arc::from(link.replace("##id##", effect_id)),
            match_flags: self.match_flags.finish(),
            mismatch_flags: self.mismatch_flags.finish(),
        }
    }
}

#[derive(Debug, Default)]
struct OrderedFlags {
    order: Vec<Arc<str>>,
    active: HashMap<String, Arc<str>>,
}

impl OrderedFlags {
    fn apply(&mut self, node: &CatalogNode) {
        let Some(index) = node.attribute("index") else {
            return;
        };
        let key = canonical(index);
        let enabled = node.attribute("removed") != Some("1")
            && node
                .attribute("value")
                .is_none_or(|value| value != "0" && !value.eq_ignore_ascii_case("false"));
        if enabled {
            if !self.active.contains_key(&key) {
                self.order.push(Arc::from(index));
            }
            self.active.insert(key, Arc::from(index));
        } else {
            self.active.remove(&key);
            self.order
                .retain(|existing| !existing.eq_ignore_ascii_case(index));
        }
    }

    fn clear(&mut self) {
        self.order.clear();
        self.active.clear();
    }

    fn finish(self) -> Arc<[Arc<str>]> {
        self.order
            .into_iter()
            .filter(|flag| self.active.contains_key(&canonical(flag.as_ref())))
            .collect::<Vec<_>>()
            .into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogCompileError {
    MissingRecord { family: Arc<str>, id: Arc<str> },
    RecordParentCycle { family: Arc<str>, id: Arc<str> },
    MissingAbility(Arc<str>),
    AbilityParentCycle(Arc<str>),
    UnsupportedAbilityClass(Arc<str>),
    UnsupportedCatalogClass(Arc<str>),
    MissingEffect(Arc<str>),
    ParentCycle(Arc<str>),
}

impl fmt::Display for CatalogCompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRecord { family, id } => {
                write!(formatter, "retail {family} record not found: {id}")
            }
            Self::RecordParentCycle { family, id } => {
                write!(formatter, "retail {family} parent cycle at: {id}")
            }
            Self::MissingAbility(id) => write!(formatter, "retail CAbil record not found: {id}"),
            Self::AbilityParentCycle(id) => {
                write!(formatter, "retail CAbil parent cycle at: {id}")
            }
            Self::UnsupportedAbilityClass(class) => {
                write!(formatter, "retail CAbil class is not compiled yet: {class}")
            }
            Self::UnsupportedCatalogClass(class) => {
                write!(
                    formatter,
                    "retail catalog class has no verified hierarchy: {class}"
                )
            }
            Self::MissingEffect(id) => write!(formatter, "retail CEffect record not found: {id}"),
            Self::ParentCycle(id) => write!(formatter, "retail CEffect parent cycle at: {id}"),
        }
    }
}

impl Error for CatalogCompileError {}

fn canonical(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn gameplay_family_for_class(class: &str) -> Option<&'static str> {
    retail_gameplay_family_for_class(class)
}

fn authored_value<'a>(nodes: &'a [CatalogNode], path: &str) -> Option<&'a str> {
    for node in nodes
        .iter()
        .rev()
        .filter(|node| node.path.eq_ignore_ascii_case(path))
    {
        if node.attribute("removed") == Some("1") {
            return None;
        }
        if let Some(value) = node.attribute("value") {
            return Some(value);
        }
    }
    None
}

fn expand_id(value: &str, id: &str) -> Arc<str> {
    Arc::from(value.replace("##id##", id))
}

fn compiled_flags(nodes: &[CatalogNode], path: &str) -> Arc<[Arc<str>]> {
    let mut flags = OrderedFlags::default();
    for node in nodes
        .iter()
        .filter(|node| node.path.eq_ignore_ascii_case(path))
    {
        flags.apply(node);
    }
    flags.finish()
}

fn joined(prefix: &str, field: &str) -> String {
    if prefix.is_empty() {
        field.to_owned()
    } else {
        format!("{prefix}.{field}")
    }
}

fn append_rebased_nodes(target: &mut Vec<CatalogNode>, source: &[CatalogNode]) {
    let offset = target.len() as u32;
    target.extend(source.iter().cloned().map(|mut node| {
        node.parent = node.parent.map(|parent| parent + offset);
        node
    }));
}

fn record_template_tokens(id: &str, layers: &[&CatalogRecord]) -> HashMap<String, Arc<str>> {
    let mut tokens = HashMap::<String, Arc<str>>::new();
    tokens.insert("id".to_owned(), Arc::from(id));
    for layer in layers {
        if let Some(unit_name) = layer.unit_name.as_ref() {
            tokens.insert("unitname".to_owned(), unit_name.clone());
        }
        for node in layer.nodes.iter().filter(|node| node.path.is_empty()) {
            for (name, value) in node.attributes.iter() {
                if !value.is_empty() {
                    tokens.insert(name.to_ascii_lowercase(), value.clone());
                }
            }
        }
    }
    tokens
}

fn expand_record_tokens(authored: &str, tokens: &HashMap<String, Arc<str>>) -> Arc<str> {
    let Some(mut cursor) = authored.find("##") else {
        return Arc::from(authored);
    };
    let mut output = String::with_capacity(authored.len());
    let mut consumed = 0usize;
    loop {
        output.push_str(&authored[consumed..cursor]);
        let token_start = cursor + 2;
        let Some(relative_end) = authored[token_start..].find("##") else {
            output.push_str(&authored[cursor..]);
            break;
        };
        let token_end = token_start + relative_end;
        let token = &authored[token_start..token_end];
        if let Some(value) = tokens.get(token.to_ascii_lowercase().as_str()) {
            output.push_str(value);
        } else {
            output.push_str(&authored[cursor..token_end + 2]);
        }
        consumed = token_end + 2;
        let Some(relative_next) = authored[consumed..].find("##") else {
            output.push_str(&authored[consumed..]);
            break;
        };
        cursor = consumed + relative_next;
    }
    Arc::from(output)
}

fn append_rebased_nodes_with_tokens(
    target: &mut Vec<CatalogNode>,
    source: &[CatalogNode],
    tokens: &HashMap<String, Arc<str>>,
) {
    let offset = target.len() as u32;
    target.extend(source.iter().cloned().map(|mut node| {
        node.parent = node.parent.map(|parent| parent + offset);
        node.attributes = node
            .attributes
            .iter()
            .map(|(name, value)| (name.clone(), expand_record_tokens(value.as_ref(), tokens)))
            .collect::<Vec<_>>()
            .into();
        node
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_formats::stormmap::parse_catalog;
    use hots_game_data::Blob;

    fn catalog(xml: &[u8]) -> RetailRuntimeCatalog {
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();
        let mut catalog = RetailRuntimeCatalog::default();
        for record in records.iter() {
            catalog.push(record);
        }
        catalog
    }

    #[test]
    fn runtime_catalog_refuses_unregistered_prefix_lookalikes() {
        let catalog = catalog(
            br#"<Catalog>
                <CAbilInvented id="NotAnAbility"/>
                <CEffectInvented id="NotAnEffect"/>
            </Catalog>"#,
        );
        assert!(matches!(
            catalog.compile_record("ability", "NotAnAbility"),
            Err(CatalogCompileError::MissingRecord { .. })
        ));
        assert!(matches!(
            catalog.compile_record("effect", "NotAnEffect"),
            Err(CatalogCompileError::MissingRecord { .. })
        ));
    }

    fn flags(values: &[Arc<str>]) -> Vec<&str> {
        values.iter().map(|value| value.as_ref()).collect()
    }

    fn cost_attribute<'a>(cost: &'a AuthoredCost, path: &str, name: &str) -> Option<&'a str> {
        cost.nodes
            .iter()
            .find(|node| node.path.eq_ignore_ascii_case(path))
            .and_then(|node| {
                node.attributes
                    .iter()
                    .find(|(attribute, _)| attribute.eq_ignore_ascii_case(name))
            })
            .map(|(_, value)| value.as_ref())
    }

    #[test]
    fn effect_marker_keeps_retail_struct_and_effect_defaults() {
        // Exact field shapes from build 2.55.17.97771 core AbilData.xml and
        // EffectData.xml.  SMarker is a structure default, not a CEffect.
        let catalog = catalog(
            br###"<Catalog>
                <SMarker>
                    <Link value="Abil/##id##"/>
                    <MatchFlags index="Link" value="1"/>
                    <MismatchFlags index="Id" value="1"/>
                </SMarker>
                <CEffect default="1">
                    <Chance value="1"/>
                    <Marker Link="Effect/##id##"/>
                </CEffect>
                <CEffectSet id="BounceSearch">
                    <Marker><MatchFlags index="Id" value="1"/></Marker>
                </CEffectSet>
            </Catalog>"###,
        );

        let effect = catalog.compile_effect("bouncesearch").unwrap();
        assert_eq!(effect.id.as_ref(), "BounceSearch");
        assert_eq!(effect.class.as_ref(), "CEffectSet");
        assert_eq!(effect.marker.link.as_ref(), "Effect/BounceSearch");
        assert_eq!(flags(&effect.marker.match_flags), ["Link", "Id"]);
        assert_eq!(flags(&effect.marker.mismatch_flags), ["Id"]);
    }

    #[test]
    fn effect_marker_honors_authored_flag_disable_and_parent_link() {
        let catalog = catalog(
            br#"<Catalog>
                <SMarker>
                    <Link value="Abil/##id##"/>
                    <MatchFlags index="Link" value="1"/>
                    <MismatchFlags index="Id" value="1"/>
                </SMarker>
                <CEffect default="1"><Marker Link="Effect/##id##"/></CEffect>
                <CEffectDamage id="SharedDamage">
                    <Marker Link="Effect/SharedIdentity">
                        <MatchFlags index="Id" value="1"/>
                        <MatchFlags index="Link" value="0"/>
                    </Marker>
                </CEffectDamage>
                <CEffectDamage id="DerivedDamage" parent="SharedDamage"/>
            </Catalog>"#,
        );

        let effect = catalog.compile_effect("DerivedDamage").unwrap();
        assert_eq!(effect.marker.link.as_ref(), "Effect/SharedIdentity");
        assert_eq!(flags(&effect.marker.match_flags), ["Id"]);
        assert_eq!(flags(&effect.marker.mismatch_flags), ["Id"]);
    }

    #[test]
    fn effect_parent_cycles_fail_instead_of_guessing() {
        let catalog = catalog(
            br#"<Catalog>
                <CEffectSet id="A" parent="B"/>
                <CEffectSet id="B" parent="A"/>
            </Catalog>"#,
        );
        assert_eq!(
            catalog.compile_effect("A"),
            Err(CatalogCompileError::ParentCycle(Arc::from("A")))
        );
    }

    #[test]
    fn target_ability_applies_retail_defaults_parent_and_command_struct() {
        // Shapes and defaults are taken from build 2.55.17.97771 core
        // AbilData.xml. Authored values remain strings because retail fields
        // may contain catalog references or accumulator expressions.
        let catalog = catalog(
            br###"<Catalog>
                <SCost>
                    <Charge Link="Abil/##id##"/>
                    <Cooldown Link="Abil/##id##"/>
                </SCost>
                <SAbilCmdButton>
                    <Flags index="AllowMinimap" value="1"/>
                    <Flags index="AllowMinimapUpdateTarget" value="0"/>
                </SAbilCmdButton>
                <CAbil default="1">
                    <SharedFlags index="DisableWhileDead" value="1"/>
                </CAbil>
                <CAbilEffect default="1">
                    <Effect value="##id##"/>
                    <RangeSlop value="1"/>
                    <ArcSlop value="11.25"/>
                    <RefundArray index="Channel" value="1"/>
                    <ValidatedArray index="Cast" value="1"/>
                    <Cost>
                        <Charge Location="Unit"/>
                        <Cooldown Location="Unit"/>
                    </Cost>
                    <CancelCost>
                        <Charge Location="Unit"/>
                        <Cooldown Location="Unit"/>
                    </CancelCost>
                    <InterruptCost>
                        <Charge Location="Unit"/>
                        <Cooldown Location="Unit"/>
                    </InterruptCost>
                </CAbilEffect>
                <CAbilEffectTarget default="1">
                    <CmdButtonArray index="Execute">
                        <Flags index="ShowInGlossary" value="1"/>
                    </CmdButtonArray>
                    <Flags index="CanToggleAutocast" value="1"/>
                    <FollowRange value="5"/>
                </CAbilEffectTarget>
                <CAbilEffectTarget id="BaseShot">
                    <Range value="10"/>
                    <TargetFilters value="Enemy;Player"/>
                    <CmdButtonArray index="Execute" DefaultButtonFace="BaseButton"/>
                    <Cost>
                        <Cooldown TimeUse="4"/>
                        <Vital index="Energy" value="25"/>
                    </Cost>
                </CAbilEffectTarget>
                <CAbilEffectTarget id="HeroShot" parent="BaseShot">
                    <Arc value="90"/>
                    <PrepEffect value="HeroShotPrep"/>
                    <CmdButtonArray index="Execute" DefaultButtonFace="HeroButton">
                        <Flags index="AllowMinimap" value="0"/>
                    </CmdButtonArray>
                </CAbilEffectTarget>
            </Catalog>"###,
        );

        let ability = catalog.compile_ability("heroshot").unwrap();
        assert_eq!(ability.id.as_ref(), "HeroShot");
        assert_eq!(ability.class.as_ref(), "CAbilEffectTarget");
        assert_eq!(ability.effect_id.as_deref(), Some("HeroShot"));
        assert_eq!(ability.prep_effect_id.as_deref(), Some("HeroShotPrep"));
        assert_eq!(ability.targeting.range.as_deref(), Some("10"));
        assert_eq!(ability.targeting.arc.as_deref(), Some("90"));
        assert_eq!(ability.targeting.range_slop.as_deref(), Some("1"));
        assert_eq!(ability.targeting.arc_slop.as_deref(), Some("11.25"));
        assert_eq!(ability.targeting.follow_range.as_deref(), Some("5"));
        assert_eq!(
            ability.targeting.target_filters.as_deref(),
            Some("Enemy;Player")
        );
        assert_eq!(flags(&ability.flags), ["CanToggleAutocast"]);
        assert_eq!(flags(&ability.shared_flags), ["DisableWhileDead"]);
        assert_eq!(flags(&ability.stages.refund), ["Channel"]);
        assert_eq!(flags(&ability.stages.validated), ["Cast"]);
        assert_eq!(
            cost_attribute(&ability.costs.cast, "Charge", "Link"),
            Some("Abil/HeroShot")
        );
        assert_eq!(
            cost_attribute(&ability.costs.cast, "Charge", "Location"),
            Some("Unit")
        );
        assert_eq!(
            cost_attribute(&ability.costs.cast, "Cooldown", "TimeUse"),
            Some("4")
        );
        assert_eq!(
            ability
                .costs
                .cast
                .nodes
                .iter()
                .find(|node| node.path.as_ref() == "Vital")
                .and_then(|node| node.index.as_deref()),
            Some("Energy")
        );
        assert_eq!(
            cost_attribute(&ability.costs.cast, "Vital", "value"),
            Some("25")
        );
        assert_eq!(
            cost_attribute(&ability.costs.interrupt, "Cooldown", "Link"),
            Some("Abil/HeroShot")
        );

        let execute = ability
            .commands
            .iter()
            .find(|command| command.index.as_ref() == "Execute")
            .unwrap();
        assert_eq!(flags(&execute.flags), ["ShowInGlossary"]);
        assert_eq!(
            execute
                .fields
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("DefaultButtonFace"))
                .map(|(_, value)| value.as_ref()),
            Some("HeroButton")
        );
    }

    #[test]
    fn every_exact_retail_ability_class_compiles_shared_command_and_stage_data() {
        let ability_family = hots_formats::stormmap::RETAIL_GAMEPLAY_CATALOG_FAMILIES
            .iter()
            .find(|family| family.family == "ability")
            .expect("retail ability family is registered");
        for class in ability_family.classes {
            let xml = format!(
                r#"<Catalog><{class} id="RetailAbility"><RefundArray index="Channel" value="1"/><CmdButtonArray index="Execute" DefaultButtonFace="RetailButton"/></{class}></Catalog>"#
            );
            let catalog = catalog(xml.as_bytes());
            let ability = catalog
                .compile_ability("RetailAbility")
                .unwrap_or_else(|error| {
                    panic!("{class} failed exact ability compilation: {error}")
                });
            assert_eq!(ability.class.as_ref(), *class);
            assert_eq!(flags(&ability.stages.refund), ["Channel"]);
            assert_eq!(ability.commands.len(), 1);
            assert_eq!(ability.commands[0].index.as_ref(), "Execute");
        }
    }

    #[test]
    fn generic_compiler_retains_every_retail_gameplay_family_losslessly() {
        let catalog = catalog(
            br###"<Catalog>
                <CBehavior default="1"><Duration value="1"/></CBehavior>
                <CBehaviorBuff default="1"><MaxStackCount value="1"/></CBehaviorBuff>
                <CBehaviorBuff id="BaseBuff"><Duration value="4"/></CBehaviorBuff>
                <CBehaviorBuff id="RetailBuff" parent="BaseBuff" token="RetailImpact">
                    <InitialEffect value="##token##"/>
                    <UnknownRetailField Alpha="1" Beta="2"/>
                </CBehaviorBuff>
                <CValidatorCombine id="RetailValidator"/>
                <CWeaponLegacy id="RetailWeapon"/>
                <CMoverMissile id="RetailMover"/>
                <CAccumulatorToken id="RetailAccumulator"/>
                <CTargetSortDistance id="RetailSort"/>
                <CTalent id="RetailTalent"/>
                <CUnit id="RetailUnit"/>
                <CButton id="RetailButton"/>
                <CHero id="RetailHero"/>
                <CRequirement id="RetailRequirement"/>
            </Catalog>"###,
        );

        for (family, id) in [
            ("behavior", "RetailBuff"),
            ("validator", "RetailValidator"),
            ("weapon", "RetailWeapon"),
            ("mover", "RetailMover"),
            ("accumulator", "RetailAccumulator"),
            ("target-sort", "RetailSort"),
            ("talent", "RetailTalent"),
            ("unit", "RetailUnit"),
            ("button", "RetailButton"),
            ("hero", "RetailHero"),
            ("requirement", "RetailRequirement"),
        ] {
            let record = catalog.compile_record(family, id).unwrap();
            assert_eq!(record.family.as_ref(), family);
            assert_eq!(record.id.as_ref(), id);
        }

        let behavior = catalog.compile_record("behavior", "RetailBuff").unwrap();
        assert_eq!(behavior.scalar("Duration", "value"), Some("4"));
        assert_eq!(behavior.scalar("MaxStackCount", "value"), Some("1"));
        assert_eq!(
            behavior.scalar("InitialEffect", "value"),
            Some("RetailImpact")
        );
        assert_eq!(behavior.scalar("UnknownRetailField", "Alpha"), Some("1"));
        assert_eq!(behavior.scalar("UnknownRetailField", "Beta"), Some("2"));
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
