use super::context_life::{Hold, Life, Setters, Slot};
use super::{
    catalog_struct_generated,
    effect_missile,
    effect_persistent::{self, PersistentPool},
    galaxy_world::SearchView,
    requirement::Requirements,
    script_field,
    unit_pool::{BuffStack, PeriodicBuff, Unit, UnitPool},
    ScriptCatalog,
};
use crate::stormmap::CatalogRecord;
use hots_replay_core::{
    behavior_buff::{self, BUFF_DURATION_STREAM},
    buff_update,
    catalog_value::{game_time, parse_fixed},
    effect_apply_behavior::{self, AddPath, ApplyBehaviorBlock, ApplyBehaviorHost, Link},
    effect_classes::execute_set_slots,
    effect_run::{self, EffectGuard, CHANCE_ALWAYS},
    unit_grid::SEARCH_LIMIT,
    galaxy_natives::{self, EffectHost, NativeHost, ScriptError, ScriptPoint, EFFECT_NOT_RUN},
    galaxy_runtime::Objects,
    random::{EngineRandom, RandomTable, STREAM_COUNT},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Effects<'a> {
    pub(super) catalog: &'a ScriptCatalog,
    pub(super) table: &'a RandomTable,
    pub(super) streams: &'a mut [EngineRandom; STREAM_COUNT],
    pub(super) units: &'a mut UnitPool,
    pub(super) objects: &'a Objects,
    pub(super) view: SearchView<'a>,
    pub(super) guard: EffectGuard,
    pub(super) error: Option<String>,
    /// Effect tree nodes made during this run (see [`Context::node`]).
    pub(super) nodes: std::cell::RefCell<Vec<EffectNode>>,
    /// Bare point targets keyed by [`Context::node`] when an effect targets a point with `target == 0`.
    pub(super) node_points: std::cell::RefCell<BTreeMap<u32, [i32; 3]>>,
    /// The nodes whose area sizes are replaced (`0xb3bba0`): `+0x274`, the `RectangleHeight` of a search made by a
    /// flying missile (`0x80000000`, none, from `0xa1c460`; a child node does not take it over).
    pub(super) node_lengths: std::cell::RefCell<BTreeMap<u32, i32>>,
    /// `CBehaviorTokenCounter` event queues being dispatched (`+0xd8`, `0xc39670`), keyed by unit and behavior.
    pub(super) token_queues: Vec<((u32, String), Vec<super::TokenEvent>)>,
    pub(super) persistents: &'a mut PersistentPool,
    pub(super) persistents_start_loop: u32,
}

impl<'w> Effects<'w> {
    /// The layers of effect `id` as `0xb2f150` reads them: the shared record, then the caster player's catalog copy.
    pub(super) fn effect_layers(&self, id: &str, ctx: Context) -> Result<(&'w str, Vec<&'w CatalogRecord>), String> {
        let (class, mut layers) = self.catalog.record_layers("effect", id)?;
        let player = self.units.get(ctx.caster).map(|unit| u32::from(unit.owner));
        if let Some(layer) = self.view.player_effect_layer(player, id)? {
            layers.push(layer);
        }
        Ok((class, layers))
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Context {
    pub(super) caster: u32,
    /// Source (+0x58) is the host of a buff, even when another unit cast it.
    pub(super) source: u32,
    pub(super) target: u32,
    /// The effect tree node (1-based index into [`Effects::nodes`]); 0 when its node was made outside
    /// this run (a buff stack keeps its own node, `0xc1adf0`), so the chain above it is unknown.
    pub(super) node: u32,
}

/// An effect tree node: the engine clones one per child run (`0xa1e580`, parent `+8`; called by the
/// child launches of CEffectSet `0xc52ed0`, CEffectSwitch `0xc53430`, CEffectEnumArea `0xc45be0` /
/// `0xc48f50`), and the run sets its effect `+0x1a0` (`0xa22b40`, only while it is unset).
pub(super) struct EffectNode {
    pub(super) effect: String,
    pub(super) ctx: Context,
    pub(super) parent: u32,
    pub(super) life: Life,
    /// The holder of a context made in this run, until its effect has run or something else keeps it.
    pub(super) hold: Option<Hold>,
}

/// The slots a context has from the end of an earlier loop (`0xa204d0`) go before those its effect ran with.
pub(super) fn replaced_slots(life: &Life, ctx: &mut Context, point: &mut Option<[i32; 3]>) {
    let [source, target] = life.replaced();
    if let Some(source) = source {
        ctx.source = source.unit;
    }
    if let Some(target) = target {
        ctx.target = target.unit;
        *point = target.point;
    }
}

/// `0x8297f0` minus 4: the slot an `EEffectLocation` names. 1 source, 2 its outer, 3 target, 4 its outer, 0 any other.
fn location_kind(value: &str) -> u8 {
    let base = value.strip_suffix("UnitOrPoint").or_else(|| value.strip_suffix("Point"))
        .or_else(|| value.strip_suffix("Unit")).unwrap_or(value);
    match base {
        "Source" => 1,
        "SourceOuter" | "Outer" => 2,
        "Target" => 3,
        "TargetOuter" => 4,
        _ => 0,
    }
}

/// Parent of a fresh root node: `0xa57ad0` makes one (`0x9a2bb0`, parent `+8` = 0, effect `+0x1a0` unset) for the
/// behaviors it adds (type behaviors through `0xa40340`, `UnitBehaviorAdd` `0x2049310`), and `0xc1adf0` keeps it
/// as the stack's node (parent 0 and behavior `+0x198` set). The chain above it is known to be empty.
pub(super) const ROOT_PARENT: u32 = u32::MAX;
/// Effect of a root node once a run started from it: whether that run set the root's own `+0x1a0` (`0xa22b40`)
/// is not modelled, so a lookup that reaches it is refused.
const ROOT_USED: &str = "<root used>";

#[allow(clippy::too_many_arguments)]
pub(super) fn invoke(
    catalog: &ScriptCatalog,
    table: &RandomTable,
    streams: &mut [EngineRandom; STREAM_COUNT],
    units: &mut UnitPool,
    objects: &Objects,
    view: SearchView<'_>,
    persistents: &mut PersistentPool,
    start_loop: u32,
    args: &[u32],
) -> Result<u32, String> {
    let mut host = Effects {
        catalog,
        table,
        streams,
        units,
        objects,
        view,
        guard: EffectGuard::default(),
        error: None,
        nodes: Default::default(),
        node_points: Default::default(),
        node_lengths: Default::default(),
        token_queues: Vec::new(),
        persistents,
        persistents_start_loop: start_loop,
    };
    if let [player @ 0..=15, effect, target] = *args {
        let id = objects.string(effect)?;
        if host.units.get(target).is_none() { return Ok(0); }
        let ctx = Context { target, ..Context::default() };
        host.run_from_player(id, ctx, Some(player), Setters::default())?;
        return Ok(0);
    }
    let [caster, effect, target, source_catalog, source] = *args else {
        return Err("invalid unit effect arguments".into());
    };
    galaxy_natives::unit_create_effect_unit_with_source(
        &mut host,
        caster,
        effect,
        target,
        source_catalog as i32,
        source,
    );
    host.error.map_or(Ok(0), Err)
}

/// Effect classes `run_checked` executes; keep in step with its match (the catalog audit reports the rest).
pub(super) const EFFECT_CLASSES: &[&str] = &[
    "CEffectSet",
    "CEffectApplyBehavior",
    "CEffectCreatePersistent",
    "CEffectSwitch",
    "CEffectModifyUnit",
    "CEffectModifyPlayer",
    "CEffectRemoveBehavior",
    "CEffectAddTrackedUnit",
    "CEffectRemoveTrackedUnit",
    "CEffectEnumTrackedUnits",
    "CEffectDamage",
];

/// Validator classes `validate` evaluates; keep in step with its match.
pub(super) const VALIDATOR_CLASSES: &[&str] = &[
    "CValidatorCombine",
    "CValidatorUnitCompareBehaviorCount",
    "CValidatorUnitCompareMarkerCount",
    "CValidatorUnitFilters",
    "CValidatorUnitCompareVital",
    "CValidatorUnitCompareDamageTakenTime",
    "CValidatorPlayerTalent",
    "CValidatorUnitOrderQueue",
    "CValidatorLocationEnumArea",
    "CValidatorLocationShrub",
    "CValidatorPlayerRequirement",
    "CValidatorLocationCompareRange",
    "CValidatorLocationPathable",
    "CValidatorUnitType",
    "CValidatorUnitCompareSpeed",
    "CValidatorUnitCompareBehaviorProbeHits",
    "CValidatorUnitHasBehavior",
    "CValidatorUnitBehaviorAlias",
    "CValidatorUnitCompareTokenCount",
    "CValidatorUnitCompareOrderCount",
    "CValidatorUnitCompareCooldown",
    "CValidatorUnitCompareBehaviorDuration",
    "CValidatorIsUnitTracked",
    "CValidatorCompareTrackedUnitsCount",
    "CValidatorLocationCreep",
];

/// Validator classes whose evaluator (table `0x3760ee8`, class id = index of the `c_classIdCValidator*` name)
/// reads engine state this world does not keep: `validate` refuses them with the missing subsystem.
const UNPORTED_VALIDATORS: &[(&str, &str)] = &[
    ("CValidatorUnitCompareChargeUsed", "ability charges (0xc7dc10)"),
    ("CValidatorUnitCompareAbilStage", "ability stages (0xc7cc50)"),
    ("CValidatorUnitMover", "unit movers (0xc81fa0)"),
    ("CValidatorUnitTimeElapsed", "CBehaviorTimestamp stamps (class 8, 0xc83800)"),
    ("CValidatorUnitState", "unit test states Hosting / pathing blockers (0xc85370)"),
    ("CValidatorUnitOrder", "order targets (0xc821f0 -> 0xa532f0)"),
    ("CValidatorUnitOrderTargetType", "order targets (0xc82c90 -> 0xc84fc0)"),
    ("CValidatorUnitCompareOrderTargetRange", "order targets (0xc7f470 -> 0xc84fc0)"),
    ("CValidatorUnitCompareField", "catalog field paths of live units (0xc7e970)"),
    ("CValidatorUnitCompareWeaponLegacyState", "weapons (0xc80580)"),
    ("CValidatorPlayerCompareHeroMasteryTier", "hero mastery tiers (0xc79b00)"),
    ("CValidatorLocationArc", "location arcs (0xc75360)"),
];

#[allow(clippy::too_many_arguments)]
pub(super) fn advance_periodic_buffs(
    catalog: &ScriptCatalog,
    table: &RandomTable,
    streams: &mut [EngineRandom; STREAM_COUNT],
    units: &mut UnitPool,
    objects: &Objects,
    view: SearchView<'_>,
    persistents: &mut PersistentPool,
    tags: &[u32],
    game_loop: u32,
    step: i32,
) -> Result<usize, String> {
    let mut effects = Effects {
        catalog,
        table,
        streams,
        units,
        objects,
        view,
        guard: EffectGuard::default(),
        error: None,
        nodes: Default::default(),
        node_points: Default::default(),
        node_lengths: Default::default(),
        token_queues: Vec::new(),
        persistents,
        persistents_start_loop: game_loop + 1,
    };
    let mut fired = 0;
    for &tag in tags {
        let Some(unit) = effects.units.get(tag) else {
            continue;
        };
        if unit.update_from > game_loop {
            continue;
        }
        let mut due: Vec<_> = unit
            .buffs
            .iter()
            .filter_map(|(name, stacks)| {
                let first = stacks.first()?;
                (first.update_from <= game_loop).then(|| (first.behavior_id, name.clone(), false))
            })
            // A unit tracker's update (vt+0x130 = 0xb20ac0) never moves its time (+0x18, set by the base
            // constructor 0xa953c0 -> 0x989880 to the creation loop plus one or two, like the unit's
            // `update_from`), so 0xa5a570 runs it on every update of its unit.
            .chain(unit.unit_trackers.iter().map(|(link, tracker)| (tracker.id, link.clone(), true)))
            // A creep source's update (vt+0x130 = 0xc34920) does not move its time either (+0x18).
            .chain(unit.creep_sources.iter().filter(|slot| slot.due_from <= game_loop).map(|slot| (slot.id, String::new(), true)))
            .collect();
        due.sort_unstable_by_key(|&(id, _, _)| id);
        for (behavior_id, name, tracker) in due {
            if tracker && name.is_empty() {
                effects.tick_creep_source(tag, behavior_id, game_loop, step)?;
                continue;
            }
            if tracker {
                effects.update_unit_tracker(tag, &name)?;
                continue;
            }
            // 0xa5a570 visits behaviors. A preceding periodic effect can
            // replace a capped stack before 0xc1c7a0 walks its current stacks.
            let Some(stacks) = effects.units.get(tag).and_then(|u| u.buffs.get(&name)) else { continue };
            let ids: Vec<_> = stacks.iter()
                .filter(|s| s.behavior_id == behavior_id && (s.periodic.is_some() || s.duration > 0
                    || !s.disable_validators.is_empty() || !s.remove_validators.is_empty()))
                .map(|s| s.id)
                .collect();
            for (index, id) in ids.into_iter().enumerate() {
                fired += effects.advance_periodic_stack(tag, &name, id, step, index == 0)?;
            }
        }
        // vt+0x90 (0xc147c0, then 0xc1c2f0) runs after all vt+0x130 updates on this unit.
        effects.units.markers.purge_ended(tag)?;
        let destroyed: Vec<String> = effects
            .units
            .get_mut(tag)
            .map(|unit| {
                std::mem::take(&mut unit.pending_destroy)
                    .into_values()
                    .map(|(name, _)| name)
                    .collect()
            })
            .unwrap_or_default();
        for name in destroyed {
            effects.units.behavior_crc.end(tag, &name);
            effects.persistents.pool7c.clear_behavior(tag, &name);
            effects.behavior_change(tag, &name, 1, None)?;
        }
        effects.units.behavior_crc.sweep(tag);
        effects.units.behavior_crc.destroy_ended(tag)?;
    }
    Ok(fired)
}

/// The world a cast order's stages reach ([`super::unit_motion::CastEffects`]): the effects engine and the record pool
/// of `0xb221d0`.
pub(super) struct CastWorld<'e, 'w> {
    pub(super) effects: &'e mut Effects<'w>,
}

impl super::unit_motion::CastEffects for CastWorld<'_, '_> {
    fn suspended(&mut self, tag: u32, head: Option<super::unit_motion::OrderHead>) {
        self.effects.units.name_suspended_order(tag, head);
    }
    fn set_cast_head(&mut self, tag: u32, abil: Option<&str>) {
        if let Some(abil) = abil {
            self.effects.units.active_casts.insert(tag, abil.to_owned());
        } else {
            self.effects.units.active_casts.remove(&tag);
        }
    }
    fn finish_morph(&mut self, tag: u32, _abil: &str) -> Result<(), String> {
        let was_counted = {
            let unit = self.effects.units.get_mut(tag).ok_or("0x9b9550: the unit is gone")?;
            let Some((new, _)) = unit.morph.take() else {
                return Err(format!("0x9b9550: unit {tag:#x} has no pending type"));
            };
            // 0x9bbd80(unit, &out, 4) (bit 2): leaves the owner's unit count under the old type
            // (+0x38 & 0x20 cleared, 0x9bbe90(unit, 2) raises the tech count change) before the type link moves.
            let old = std::mem::replace(&mut unit.unit_type, new);
            let was_counted = unit.in_tech_count;
            unit.in_tech_count = false;
            (old, was_counted, unit.unit_type.clone(), unit.owner)
        };
        let (old, was_counted, new, owner) = was_counted;
        if was_counted {
            self.effects.units.tech_event("unit-", &old);
            self.effects.units.score_unit_removed(owner, &old);
        }
        // 0x9ba850(unit, &mask 4) (bit 2): adds the count under the new type (0x9ba7b0(unit, 2)).
        if let Some(unit) = self.effects.units.get_mut(tag) {
            unit.in_tech_count = true;
        }
        self.effects.units.tech_event("unit+", &new);
        self.effects.units.score_unit_added(owner, &new);
        // 0x9aa2c0(unit) at the end: rebuild the grid element with the new type's Collide radius and move it,
        // folding both the element and old/new handles into the grid CRC.
        self.effects.units.move_grid_unit(tag);
        Ok(())
    }
    fn morph_pending(&mut self, tag: u32, kind: &str) -> Result<(), String> {
        let unit = self.effects.units.get_mut(tag).ok_or("0x9b9470: the unit is gone")?;
        let pending = unit.morph.as_ref().map_or(unit.unit_type.as_str(), |(pending, _)| pending.as_str());
        if pending != kind && unit.unit_type != kind {
            unit.morph = Some((kind.to_owned(), 0));
        }
        Ok(())
    }
    fn morph_abilities(&mut self, tag: u32, old: &str, new: &str) -> Result<(), String> {
        super::type_change::abilities_section(self.effects, tag, old, new)
    }
    fn morph_section(&mut self, tag: u32, section: usize, abil: &str, end: bool) -> Result<(), String> {
        super::type_change::aspect_section(self.effects, tag, section, abil, end)
    }
    fn order_start_loop(&self) -> u32 {
        self.effects.persistents_start_loop
    }
    fn markers(&mut self) -> &mut super::marker_pool::MarkerPool {
        &mut self.effects.units.markers
    }
    fn position_and_bounds(&self, caster: u32) -> Result<([i32; 2], [i32; 2]), String> {
        let map = &self.effects.view.startup.map;
        let bound = |v| i32::try_from(v).ok().and_then(|n| n.checked_mul(4096))
            .filter(|&n| n > 0).map(|n| n - 1).ok_or("invalid cast map extent");
        let unit = self.effects.units.get(caster).ok_or("cast source disappeared")?;
        Ok((unit.position, [bound(map.width)?, bound(map.height)?]))
    }

    fn next_order_number(&mut self) -> u32 {
        self.effects.units.next_order_number()
    }
    fn cooldowns(&mut self, tag: u32) -> Option<&mut super::cooldown_list::CooldownList> {
        self.effects.units.get_mut(tag).map(|unit| &mut unit.cooldowns)
    }
    fn charges(&mut self, tag: u32) -> Option<&mut super::charge_list::ChargeList> {
        self.effects.units.get_mut(tag)?.charges.as_mut()
    }
    /// The order's effect tree (`0xbaebb0`) is a root of caster and source `caster` on the point `point`, as
    /// [`Effects::run_at_point`] makes it.
    fn launch(&mut self, effect: &str, caster: u32, point: Option<(i32, i32)>, channel: u32, lock: bool) -> Result<u32, String> {
        let previous = std::mem::replace(&mut self.effects.persistents.channel, channel);
        self.effects.persistents.ability.set(self.effects.units.active_casts.get(&caster)
            .and_then(|ability| self.effects.catalog.link("Abil", ability)));
        let result = match point {
            Some((x, y)) => self.effects.run_at_locked_point(effect, caster, [x, y], lock),
            None => self.effects.run_effect(effect, Context { caster, source: caster, target: caster, node: 0 }),
        };
        self.effects.persistents.channel = previous;
        self.effects.persistents.ability.set(None);
        result
    }
    fn channel_active(&self, id: u32) -> bool {
        self.effects.persistents.augments.channel_active(id)
    }
    fn raise(&mut self, events: &mut super::unit_motion::CastEvents) {
        for (event, _) in events.drain(..) {
            self.effects.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Script(event));
        }
    }
    fn effect_description_time(&self, caster: u32, effect: &str) -> Result<Option<i32>, String> {
        let ctx = Context { caster, source: caster, target: caster, node: 0 };
        let (class, layers) = self.effects.effect_layers(effect, ctx)?;
        let (_, base) = self.effects.catalog.record_layers("effect", effect)?;
        match class {
            "CEffectCreatePersistent" => super::effect_persistent::description_time(self.effects.catalog, effect, &base,
                &layers).map(Some),
            other => Err(format!("{effect}: the description time of {other} (0xa8b190, table 0x36de918) is not ported")),
        }
    }
    fn channel_record(&mut self) -> Result<u32, String> {
        self.effects.persistents.augments.allocate_channel(self.effects.view.startup, self.effects.units)
    }
    fn command_point(&mut self, point: Option<([i32; 2], i32)>) -> Option<([i32; 2], i32)> {
        std::mem::replace(&mut self.effects.persistents.command_point, point)
    }
    fn free_channel_record(&mut self, id: u32) -> Result<(), String> {
        self.effects.persistents.augments.free_channel(id)
    }
    fn spend_cost(&mut self, tag: u32, abil: &str, defer_cooldown: bool) -> Result<(), String> {
        self.effects.spend_ability_cost(tag, abil, defer_cooldown)
    }
    fn spend_deferred_cooldown(&mut self, tag: u32, abil: &str) -> Result<(), String> {
        self.effects.spend_deferred_cooldown(tag, abil)
    }
    /// `0x9b6860` for the weapons with a cooldown. The target scan (`0x9b5370` -> `0xb8ecf0` -> `0xbba8b0`) sets the bit
    /// of each weapon that is busy (`0xbddc10`: `+0x60 > 0`) in the ability's mask `+0x88`; the attack ability's tick
    /// `0xb927f0`, which runs only for a non-zero mask, then takes the unit's clock off the cooldown (`0xbbce50`
    /// -> `0xbde3c0`) and clears the bit of a weapon that is ready.
    ///
    /// The scan runs every loop while the unit's `+0x50` is positive (`0xbbc710`: Options[ContinuousScan], record
    /// `+0x10` bit 7), else when `(loop - (tag >> 22)) & 7 == 0`. An idle unit whose DefaultAcquireLevel (`+0xf4`) is
    /// None does not scan; an order asks for its own level, which is at least 1 (vt+0x48 = 0xb18480 / 0xba0780).
    /// A disabled weapon (bit 11 of `+0x50` clear) is skipped. [`Effects::scan_passes`] is `0x9b5370`'s test.
    fn tick_weapons(&mut self, tag: u32, clock: i32, level: i32, ordered: bool) -> Result<(), String> {
        let scans = self.effects.scan_passes(tag, level, ordered)?;
        let catalog = self.effects.catalog;
        let game_loop = self.effects.persistents_start_loop - 1;
        let Some(unit) = self.effects.units.get_mut(tag) else { return Ok(()) };
        if unit.weapon_cooldowns.is_empty() || !unit.is_alive() {
            return Ok(());
        }
        if !unit.modified("DisableWeapons") {
            let mut continuous = false;
            for link in unit.weapon_cooldowns.keys() {
                let (_, layers) = catalog.record_layers("weapon", link)?;
                continuous |= ScriptCatalog::array_slots(&layers, "Options")?.values().any(|slot| {
                    slot.attribute("index") == Some("ContinuousScan") && slot.attribute("value") == Some("1")
                });
            }
            if scans && (continuous || game_loop.wrapping_sub(tag >> 22) & 7 == 0) {
                let busy = unit.weapon_cooldowns.iter().filter(|(_, &left)| left > 0).map(|(link, _)| link.clone());
                unit.active_weapons = busy.collect();
            }
        }
        for link in std::mem::take(&mut unit.active_weapons) {
            let left = unit.weapon_cooldowns.get_mut(&link).ok_or("0xbbce50: an active weapon without a cooldown")?;
            *left = left.wrapping_sub(clock);
            if *left > 0 {
                unit.active_weapons.insert(link);
            } else {
                unit.weapon_cooldowns.remove(&link);
            }
        }
        Ok(())
    }
    fn tick_damage_timers(&mut self, tag: u32, clock: i32) -> [Option<i32>; 2] {
        let Some(unit) = self.effects.units.get_mut(tag) else { return [None; 2] };
        for time in [&mut unit.damage_taken_time, &mut unit.damage_dealt_time].into_iter().flatten() {
            *time = hots_replay_core::unit_update::life_timer(*time, clock);
        }
        [unit.damage_taken_time, unit.damage_dealt_time]
    }
    fn regenerate(&mut self, tag: u32, gates: Option<super::regen::Gates>) -> Result<(), String> {
        super::regen::tick(self.effects.units, &self.effects.view, tag, gates)
    }
    fn turned(&mut self, tag: u32, facing: i32) {
        if let Some(unit) = self.effects.units.get_mut(tag) {
            unit.facing = facing;
        }
    }
    fn unit(&self, tag: u32) -> Option<&super::unit_pool::Unit> {
        self.effects.units.get(tag)
    }
    fn random(&mut self, stream: usize) -> u32 {
        self.effects.streams[stream].next(self.effects.table)
    }
    fn draw(&self, random: &mut hots_replay_core::random::EngineRandom) -> u32 {
        random.next(self.effects.table)
    }
    fn suppress_movement(&mut self, tag: u32, by: i8) -> Result<(), String> {
        let unit = self.effects.units.get_mut(tag).ok_or("movement suppression of a removed unit")?;
        unit.order_suppression = unit.order_suppression.wrapping_add(by);
        Ok(())
    }
    fn morph_place(&mut self, tag: u32, kind: &str, range: i32) -> Result<Option<[i32; 2]>, String> {
        let startup = self.effects.view.startup;
        let unit = self.effects.units.get(tag).ok_or("the place of a removed unit")?;
        let mut query = super::unit_motion::PlacementQuery::for_type_at(startup, kind, &unit.unit_type, unit.position)?;
        query.range = range;
        query.ignore = Some(tag);
        startup.check_searched_placement(kind)?;
        let pathing = self.effects.view.pathing.ok_or("0xa44200: no navigation manager")?;
        super::unit_motion::search_placement(pathing, startup, self.effects.units, kind, &query)
    }
    fn require_free_cost(&mut self, abil: &str) -> Result<(), String> {
        let cost = self.effects.ability_cost(abil)?;
        if let Some(error) = cost.unported {
            return Err(error);
        }
        if cost.vitals.iter().any(|&v| v != (0, 0))
            || cost.charge.applies() || cost.cooldown_time_start != 0 || cost.cooldown_time_use != 0
            || !matches!(cost.cooldown_operation.as_str(), "Default" | "Add" | "Ignore") {
            return Err(format!("{abil}: 0xaae400 checks and 0xaacd60 spends the morph's cost: not ported"));
        }
        Ok(())
    }
}

/// The parts of an ability's `Cost` (`SCost`, level `+0x18`) that `0xaacd60` reads, through its parents and the class
/// defaults (`##id##` is the ability's id: `core-abildata.xml` defaults the links to `Abil/##id##`).
struct AbilityCost {
    /// CostEventEffectArray is not ported.
    unported: Option<String>,
    vitals: [(i32, i32); 3],
    charge: super::charge_list::Charge,
    cooldown_link: String,
    cooldown_location: String,
    cooldown_time_start: i32,
    cooldown_time_use: i32,
    cooldown_operation: String,
}

impl Effects<'_> {
    fn ability_cost(&self, abil: &str) -> Result<AbilityCost, String> {
        let (class, layers) = self.catalog.record_layers("Abil", abil)?;
        if !matches!(class, "CAbilEffectInstant" | "CAbilEffectTarget" | "CAbilMorph") {
            return Err(format!("{abil}: the cost of {class} (0x3604290 + class * 0x2a48 + 0x60)"));
        }
        let field = |path: &str| -> Result<String, String> {
            Ok(self.class_chain_field("ability", class, &layers, path, abil)?.unwrap_or_default())
        };
        let fixed = |path: &str| -> Result<i32, String> {
            let value = field(path)?;
            if value.is_empty() {
                return Ok(0);
            }
            parse_fixed(&value).ok_or_else(|| format!("ability {abil} {path}: invalid value {value:?}"))
        };
        let mut unported = None;
        let mut vitals = [(0, 0); 3];
        for (slot, vital) in ["Life", "Shields", "Energy"].into_iter().enumerate() {
            vitals[slot] = (fixed(&format!("Cost.Vital[{vital}]"))?,
                            fixed(&format!("Cost.VitalFraction[{vital}]"))?);
        }
        for index in 0..5 {
            if !field(&format!("Cost.CostEventEffectArray[{index}]"))?.is_empty() {
                unported = Some(format!("{abil}: Cost.CostEventEffectArray is not ported"));
            }
        }
        let operation = field("Cost.Cooldown.Operation")?;
        Ok(AbilityCost {
            unported,
            vitals,
            charge: super::charge_list::Charge {
                link: field("Cost.Charge.Link")?,
                location: field("Cost.Charge.Location")?,
                count_max: fixed("Cost.Charge.CountMax")?,
                count_start: fixed("Cost.Charge.CountStart")?,
                count_use: fixed("Cost.Charge.CountUse")?,
                time_start: fixed("Cost.Charge.TimeStart")?.wrapping_shl(4),
                time_use: fixed("Cost.Charge.TimeUse")?.wrapping_shl(4),
            },
            cooldown_link: field("Cost.Cooldown.Link")?,
            cooldown_location: field("Cost.Cooldown.Location")?,
            cooldown_time_start: fixed("Cost.Cooldown.TimeStart")?.wrapping_shl(4),
            cooldown_time_use: fixed("Cost.Cooldown.TimeUse")?.wrapping_shl(4),
            cooldown_operation: if operation.is_empty() || operation == "0" { "Default".into() } else { operation },
        })
    }

    /// One vital of a cost (`0xaacf90`). `0x9dfea0(0x9bad60(unit), 0x24 + slot, amount)` adds the amount, converted by
    /// the statistic's type (`[0x37b0ee0]`), to the owner's player statistics `+0x230` (`0x9d4d50`), which only the
    /// CRC word `0x054` (`0x9d5730`, not computed) and the local player's presentation (`0x967780`) read; the world
    /// does not keep them. `0xaa8640` for Energy (slot 2): the current `+0x234` becomes clamp(current - amount, 0,
    /// max `+0x228`); a change goes to `0xaaaa50(unit, new - old, old, max, 4, 5, 0)`, which raises the unit property
    /// event `0x32` only for a script subscribed to it (`0xa3b000`, `UnitPool::property_events`). Life (`0xaab460`)
    /// and Shields (`+0x230` damage, notify 8 / 9 / 1) are refused. Regeneration runs in the unit walk (0xaac220).
    fn spend_vital(&mut self, tag: u32, abil: &str, slot: usize, amount: i32) -> Result<(), String> {
        let vital = ["Life", "Shields", "Energy"][slot];
        if slot != 2 {
            let change = if slot == 0 { "0xaab460" } else { "the shield damage +0x230 with notify 8 / 9 / 1" };
            return Err(format!("{abil}: {vital} cost {amount} Q12: the vital change 0xaa8640 ({change}) is not ported"));
        }
        let unit = self.units.get_mut(tag).ok_or("cost without its unit")?;
        let (old, max) = (unit.current_vitals[2], unit.max_vitals[2]);
        let new = old.wrapping_sub(amount).min(max).max(0);
        if new == old {
            return Ok(());
        }
        unit.current_vitals[2] = new;
        super::regen::notify(self.units, tag, slot);
        Ok(())
    }

    /// `0xaacd60` for a cast order (`0xba8de0`, the cost copy of `0xbaf510`: ability `+0x88`, unit `+0x98`, player
    /// `+0xa8` = `unit+0x44`, all locations `+0xaa = 0x1f`), the same walk as the cost of `CEffectModifyUnit` without
    /// its fractions. A charge (link set, CountMax > 0 or CountUse != 0) at the location Unit goes to the unit's charge
    /// list (`vt+8` -> `0xb23740`, `charge_list`); a cooldown at the location Unit goes to the unit's list (`0xb77860` ->
    /// `0xb25530`); one elsewhere that would change a list is refused.
    pub(super) fn spend_ability_cost(&mut self, tag: u32, abil: &str, defer_cooldown: bool) -> Result<(), String> {
        let mut cost = self.ability_cost(abil)?;
        if defer_cooldown {
            cost.cooldown_time_use = 0;
        }
        let unit = self.units.get(tag).ok_or("cast cost without its unit")?;
        if unit.owner > 15 {
            return Ok(());
        }
        if let Some(error) = cost.unported {
            return Err(error);
        }
        // 0xaacf90, before changing any lists: per slot the amount Vital + (VitalFraction * 0xaaa720(unit, slot)) >> 12;
        // a non-zero amount in a vital the unit does not suppress (`Unit::suppresses_vital`, +0x150 bit 5 + slot)
        // goes to the owner's statistics and then to the vital change 0xaa8640(unit, ctx, slot, &-amount, 0, 0).
        for (slot, (flat, fraction)) in cost.vitals.into_iter().enumerate() {
            if flat == 0 && fraction == 0 {
                continue;
            }
            let unit = self.units.get(tag).expect("unit above");
            let max = hots_replay_core::sim_leaves::unit_vital_max(&unit.max_vitals, slot as u32);
            let amount = flat.wrapping_add(((i64::from(fraction) * i64::from(max)) >> 12) as i32);
            if amount == 0 || unit.suppresses_vital(slot) {
                continue;
            }
            // Statistics take the cost before 0xaa8640 clamps the remaining vital.
            let player = usize::from(unit.owner);
            self.spend_vital(tag, abil, slot, amount)?;
            let counter = &mut self.units.vital_spent[player][slot];
            *counter = counter.wrapping_add(i64::from(amount));
        }
        if cost.charge.applies() {
            if cost.charge.location != "Unit" {
                return Err(format!("{abil}: the charge {} at {:?} (0xb23740) is not ported", cost.charge.link, cost.charge.location));
            }
            let unit = self.units.get_mut(tag).expect("unit above");
            let charges = unit.charges.as_mut()
                .ok_or_else(|| format!("{abil}: the charge list of unit {tag:#x} (0xaada50) is not known"))?;
            charges.apply(&cost.charge);
        }
        self.spend_cooldown(tag, abil, &cost)
    }

    /// `0xbac060`: the cooldown DeferCooldown kept back at the start of the effect (`0xba8de0`), the only part of the
    /// cost in this copy.
    pub(super) fn spend_deferred_cooldown(&mut self, tag: u32, abil: &str) -> Result<(), String> {
        let cost = self.ability_cost(abil)?;
        if self.units.get(tag).ok_or("deferred cooldown without its unit")?.owner > 15 {
            return Ok(());
        }
        self.spend_cooldown(tag, abil, &cost)
    }

    /// The cooldown of a cost: the test `0xaacc60`, then the unit's list (`0xb77860` -> `0xb25530`).
    fn spend_cooldown(&mut self, tag: u32, abil: &str, cost: &AbilityCost) -> Result<(), String> {
        let time = cost.cooldown_time_use;
        let accepted = !cost.cooldown_link.is_empty()
            && (cost.cooldown_time_start != 0
                || match cost.cooldown_operation.as_str() {
                    "Default" | "Add" => time != 0,
                    "Multiply" => (time as u32).wrapping_sub(0x10000) > 0xf,
                    "Min" => time < i32::MAX,
                    "Max" => time > 0,
                    "Set" => true,
                    "Ignore" => false,
                    other => return Err(format!("{abil}: Cost.Cooldown.Operation {other:?}")),
                });
        if !accepted {
            return Ok(());
        }
        if cost.cooldown_time_start != 0 {
            return Err(format!("{abil}: Cost.Cooldown.TimeStart is not ported"));
        }
        if cost.cooldown_location != "Unit" {
            return Err(format!("{abil}: the cooldown {} at {:?} (0xb77860) is not ported", cost.cooldown_link, cost.cooldown_location));
        }
        let operation = super::cooldown_list::Operation::parse(&cost.cooldown_operation)
            .ok_or_else(|| format!("{abil}: Cost.Cooldown.Operation {:?}", cost.cooldown_operation))?;
        let unit = self.units.get_mut(tag).ok_or("cooldown without its unit")?;
        unit.cooldowns.apply(&cost.cooldown_link, operation, time);
        Ok(())
    }

    /// Whether the cooldown of `abil`'s cost still runs on unit `tag`: the command check (`0xaae400`) would refuse
    /// the command, which is not ported.
    pub(super) fn ability_cooldown_running(&self, tag: u32, abil: &str) -> Result<bool, String> {
        let cost = self.ability_cost(abil)?;
        let Some(unit) = self.units.get(tag) else { return Ok(false) };
        Ok(unit.cooldowns.find(&cost.cooldown_link).is_some_and(|entry| entry.remaining > 0))
    }

    /// Whether unit `tag` lacks the charges of `abil`'s cost: `0xaaeed0` (from the command check `0xaae400`) refuses the
    /// command with 0xe when CountUse is above the charges left (`0xaae6a0`).
    pub(super) fn ability_charge_missing(&self, tag: u32, abil: &str) -> Result<bool, String> {
        let charge = self.ability_cost(abil)?.charge;
        if !charge.applies() || charge.count_use <= 0 {
            return Ok(false);
        }
        if charge.location != "Unit" {
            return Err(format!("{abil}: the charge {} at {:?} (0xaae6a0) is not ported", charge.link, charge.location));
        }
        let Some(unit) = self.units.get(tag) else { return Ok(false) };
        let charges = unit.charges.as_ref()
            .ok_or_else(|| format!("{abil}: the charge list of unit {tag:#x} (0xaada50) is not known"))?;
        Ok(charges.available(&charge) < charge.count_use)
    }
}

impl NativeHost for Effects<'_> {
    type Str = String;
    type Unit = u32;

    fn string(&mut self, handle: u32) -> Option<String> {
        match self.objects.string(handle) {
            Ok(text) => Some(text.to_owned()),
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }

    fn release_string(&mut self, _: String) {}

    fn unit(&mut self, handle: u32) -> Option<u32> {
        self.units.get(handle).is_some().then_some(handle)
    }

    fn point(&mut self, _: u32) -> Option<ScriptPoint> {
        None
    }

    fn report(&mut self, error: ScriptError) {
        self.error = Some(format!("{error:?}"));
    }
}

impl EffectHost for Effects<'_> {
    type Effect = String;
    type Instance = Context;

    fn effect(&mut self, id: &String) -> String {
        id.clone()
    }
    fn instance_on_unit(&mut self, unit: u32) -> Context {
        Context {
            caster: unit,
            source: unit,
            target: unit,
            node: 0,
        }
    }
    fn instance_at_point(&mut self, _: u8, _: ScriptPoint) -> Context {
        Context::default()
    }
    /// `0xa22d00(instance, catalog, &link)`: an ability (catalog 0) becomes the root's `+0x128`, which the root
    /// made by the run takes (see `child_node`); behaviors (`+0x198`) and effects (`+0x1a0`) are not ported.
    fn set_source_entry(&mut self, _: &mut Context, catalog: i32, source: &String) {
        match catalog {
            galaxy_natives::CATALOG_NONE if source.is_empty() => {}
            galaxy_natives::CATALOG_ABIL => self.persistents.ability.set(self.catalog.link("Abil", source)),
            _ => self.error = Some(format!("effect source {source:?} of catalog {catalog} (0xa22d00) is not ported")),
        }
    }
    fn set_source_unit(&mut self, instance: &mut Context, caster: u32) {
        instance.caster = caster;
    }
    fn set_target_unit(&mut self, instance: &mut Context, target: u32) {
        instance.target = target;
    }
    fn set_target_point(&mut self, _: &mut Context, _: ScriptPoint) {
        self.error = Some("point effect context is unavailable".into());
    }
    fn run(&mut self, effect: &String, instance: &Context) -> u32 {
        if self.error.is_some() {
            return EFFECT_NOT_RUN;
        }
        match self.run_effect(effect, *instance) {
            Ok(result) => result,
            Err(error) => {
                self.error = Some(error);
                EFFECT_NOT_RUN
            }
        }
    }
    fn run_queued(&mut self, _: &String, _: &Context) -> u32 {
        self.error = Some("queued unit effect is unavailable".into());
        EFFECT_NOT_RUN
    }
    fn release_instance(&mut self, _: Context) {
        self.persistents.ability.set(None);
    }
    fn release_point_context(&mut self) {}
    fn ground_height(&mut self, _: i32, _: i32) -> i32 {
        0
    }
}

/// The `SEffectModifyUnitCost` fields `Effects::modify_unit_cost` ports.
const MODIFY_UNIT_COST_FIELDS: [&str; 6] =
    ["Abil", "CooldownOperation", "CooldownTimeUse", "ChargeCountUse", "ChargeTimeUse", "Fraction"];
/// The `SCostFactor` fields of `Cost.Fraction` (`0xaae2b0`) `Effects::modify_unit_cost` reads.
const MODIFY_UNIT_COST_FRACTION_FIELDS: [&str; 4] = ["Vital", "VitalFraction", "Charge", "Cooldown"];

pub(super) fn field<'a>(layers: &[&'a CatalogRecord], path: &str) -> Option<&'a str> {
    layers
        .iter()
        .rev()
        .find_map(|record| script_field(record, path))
        .filter(|value| !value.is_empty())
}

fn links<'a>(layers: &[&'a CatalogRecord], path: &str) -> Result<BTreeMap<u32, &'a str>, String> {
    Ok(ScriptCatalog::array_slots(layers, path)?
        .into_iter()
        .filter_map(|(slot, node)| {
            node.attribute("value")
                .filter(|value| !value.is_empty())
                .map(|value| (slot, value))
        })
        .collect())
}

pub(super) fn integer(layers: &[&CatalogRecord], path: &str, default: u32) -> Result<u32, String> {
    field(layers, path).map_or(Ok(default), |value| {
        value
            .parse()
            .map_err(|_| format!("invalid {path} integer {value:?}"))
    })
}

pub(super) fn fixed(layers: &[&CatalogRecord], path: &str, default: i32) -> Result<i32, String> {
    field(layers, path).map_or(Ok(default), |value| {
        parse_fixed(value).ok_or_else(|| format!("invalid {path} fixed value {value:?}"))
    })
}

pub(super) fn require_default_flags(layers: &[&CatalogRecord], path: &str) -> Result<(), String> {
    if layers.iter().any(|record| {
        record
            .nodes
            .iter()
            .any(|node| node.path.as_ref() == path && node.attribute("value") != Some("0"))
    }) {
        return Err(format!("{path} needs live effect flag evaluation"));
    }
    Ok(())
}

impl Effects<'_> {
    fn advance_periodic_stack(
        &mut self,
        tag: u32,
        name: &str,
        id: u64,
        step: i32,
        refresh_states: bool,
    ) -> Result<usize, String> {
        let Some(unit) = self.units.get(tag) else {
            return Ok(0);
        };
        let Some(stack) = unit
            .buffs
            .get(name)
            .and_then(|stacks| stacks.iter().find(|stack| stack.id == id))
        else {
            return Ok(0);
        };
        // Behaviors of a unit that only is marked to die (+0x39 bit 1, 0xaa9525) still run once more in full:
        // 0xa5a570 comes before 0xaa6ad0 in the walk.
        if unit.lifecycle_flags & 4 != 0 && !stack.enabled_while_dead {
            // A behavior `0xa3fb10` disabled still refreshes its stacks (`0xc1c7a0` -> `0xc1bb60`).
            if refresh_states && self.units.behavior_crc.is_dead_disabled(tag, name) {
                self.refresh_stack_states(tag, name)?;
            }
            return Ok(0);
        }
        let ctx = self.stack_ctx(stack, tag);
        // 0xc1c7a0 first refreshes the state of every stack of the behavior (0xc1bb60).
        if refresh_states {
            self.refresh_stack_states(tag, name)?;
        }
        let Some(unit) = self.units.get(tag) else {
            return Ok(0);
        };
        let Some(stack) = unit
            .buffs
            .get(name)
            .and_then(|stacks| stacks.iter().find(|stack| stack.id == id))
        else {
            return Ok(0);
        };
        // 0xc1c924 / 0xc1ca2b: a stack that is not enabled skips its period; a disabled one (state 1) keeps
        // counting its duration with BuffFlags UpdateDurationWhileDisabled (bit 8 of `+0x200`).
        let enabled = stack.state == 0;
        if !enabled && !(stack.state == 1 && stack.buff_flags & 1 << 8 != 0) {
            return Ok(0);
        }
        let unit = self.units.get_mut(tag).expect("live buff target");
        let stacks = unit.buffs.get_mut(name).expect("live buff");
        let index = stacks
            .iter()
            .position(|stack| stack.id == id)
            .expect("live buff stack");
        let stack = &mut stacks[index];
        let mut effect = None;
        if let Some(timer) = stack.periodic.as_mut().filter(|_| enabled) {
            if timer.count < timer.limit || timer.limit == u32::MAX {
                timer.remaining = buff_update::period_after_step(timer.remaining, step);
                if timer.remaining <= 0 {
                    timer.remaining = buff_update::reset_period(timer.remaining, timer.interval);
                    timer.count = timer.count.wrapping_add(1);
                    effect = timer.effect.clone();
                }
            }
        }
        let fired = usize::from(effect.is_some());
        let count = stack.periodic.as_ref().map_or(0, |timer| timer.count);
        if let Some(effect) = effect {
            // `0xc1c7a0` passes the count of periods before this one (`+0x30` as it was).
            let parent = (ctx.node != 0).then(|| self.nodes.borrow()[ctx.node as usize - 1].life.clone());
            let link = super::behavior_pool::BehaviorPool::link_index(self.catalog, name).ok();
            let child = self.behavior_context(parent, ctx, tag, link, Some(count.wrapping_sub(1) as u16));
            self.run_effect_with(&effect, child, Setters::default())?;
        }
        // 0xc1c7a0 runs the periodic effect before decrementing duration.
        // The effect can remove or refresh the stack while it executes.
        let Some(unit) = self.units.get_mut(tag) else {
            return Ok(fired);
        };
        let Some(stacks) = unit.buffs.get_mut(name) else {
            return Ok(fired);
        };
        let Some(index) = stacks.iter().position(|stack| stack.id == id) else {
            return Ok(fired);
        };
        let stack = &mut stacks[index];
        if stack.duration > 0 {
            stack.remaining = stack.remaining.wrapping_sub(step);
            if stack.remaining <= 0 {
                let effect = stack.expire_effect.clone();
                if let Some(effect) = effect {
                    self.run_stack_effect(&effect, ctx, name)?;
                }
                // 0xc1cc33: 0xc1b620(stack, 0, no cancel, 2).
                self.end_stack(ctx, name, id, true, false, 2)?;
            }
        }
        Ok(fired)
    }

    /// Stack state of 0xc1bef0 from its validators: remove validators first (2), then disable validators (1).
    /// The earlier checks of 0xc1bef0 (behavior flags `+0x79`, stack shield, BuffFlags bits 5 and 6) and the
    /// disable count `+0x49` stay unported; `simple_buff` refuses the fields that would set them.
    fn stack_state(&self, ctx: Context, name: &str, stack: &BuffStack) -> Result<u8, String> {
        // 0xc1bf43 checks the channel reference stored by 0xc1b24f and released at 0xc1b74e.
        if stack.buff_flags & 1 != 0 && !self.persistents.augments.channel_active(stack.channel) {
            return Ok(2);
        }
        for validator in &stack.remove_validators {
            if !self.validate(validator, ctx, &mut BTreeSet::new())? {
                return Ok(2);
            }
        }
        // 0xc1bb60: with `+0x49` above zero an enabled stack is disabled.
        if self.units.behavior_crc.is_dead_disabled(ctx.target, name) {
            return Ok(1);
        }
        let key = format!("DisableBehavior.{name}");
        if self.units.get(ctx.target).is_some_and(|unit| unit.buffs.values().flatten()
            .any(|s| s.state == 0 && s.id != stack.id && s.flags.get(&key) == Some(&true))) {
            return Ok(1);
        }
        for validator in &stack.disable_validators {
            if !self.validate(validator, ctx, &mut BTreeSet::new())? {
                return Ok(1);
            }
        }
        Ok(0)
    }

    fn active_stacks(&self, tag: u32, name: &str) -> usize {
        self.units
            .get(tag)
            .and_then(|unit| unit.buffs.get(name))
            .map_or(0, |stacks| stacks.iter().filter(|stack| stack.state == 0).count())
    }

    /// 0xc1bb60: every stack whose state changed moves to it. Removed stacks end through 0xc1b620 with
    /// cancel; a newly disabled stack runs DisableEffect when no enabled stack is left (0xc16eb0), a newly
    /// enabled one EnableEffect when it is the first enabled stack (0xc16f60).
    fn refresh_stack_states(&mut self, tag: u32, name: &str) -> Result<(), String> {
        let Some((ids, vital_modifications)) = self
            .units
            .get(tag)
            .and_then(|unit| unit.buffs.get(name))
            .map(|stacks| {
                let ids = stacks.iter().map(|stack| stack.id).collect::<Vec<_>>();
                let mods = stacks.first().map(|stack| stack.vital_modifications);
                (ids, mods)
            })
        else {
            return Ok(());
        };
        let mut sync_mods = false;
        for id in ids {
            let Some(stack) = self
                .units
                .get(tag)
                .and_then(|unit| unit.buffs.get(name))
                .and_then(|stacks| stacks.iter().find(|stack| stack.id == id))
            else {
                continue;
            };
            let ctx = self.stack_ctx(stack, tag);
            let state = self.stack_state(ctx, name, stack)?;
            if state == stack.state {
                continue;
            }
            if state == 2 {
                // 0xc1bb60: 0xc1b620(stack, 0, cancel, 2).
                self.end_stack(ctx, name, id, true, true, 2)?;
                continue;
            }
            sync_mods = true;
            let stack = self
                .units
                .get_mut(tag)
                .and_then(|unit| unit.buffs.get_mut(name))
                .and_then(|stacks| stacks.iter_mut().find(|stack| stack.id == id))
                .expect("live buff stack");
            stack.state = state;
            let effect = if state == 1 {
                stack.disable_effect.clone()
            } else {
                stack.enable_effect.clone()
            };
            // 0xc1bb60 calls vt+0xb0 for every changed state.
            self.units.behavior_crc.relink(tag, name);
            let active = self.active_stacks(tag, name);
            if (state == 1 && active == 0) || (state == 0 && active == 1) {
                if let Some(effect) = effect {
                    self.run_stack_effect(&effect, ctx, name)?;
                }
            }
        }
        if sync_mods {
            if let Some(mods) = vital_modifications {
                self.sync_buff_modifications(tag, name, &mods)?;
            }
        }
        Ok(())
    }

    /// `0xa3fb10` in the death `0xaa6ad0` of a unit: its behaviors end (`0xa57c80` -> `vt+0x78`, for a buff `0xc1c2f0`:
    /// every stack through `0xc1b620(stack, 0, cancel, 2)`), except the Permanent ones (`+0x150` bit 0) and those of
    /// the type's `BehaviorArray` (`+0x380`). The stacks are freed in the unit's next behavior pass.
    pub(super) fn end_death_behaviors(&mut self, tag: u32) -> Result<(), String> {
        let Some(unit) = self.units.get(tag) else { return Ok(()) };
        let mut behaviors: Vec<_> = unit.buffs.iter()
            .filter_map(|(name, stacks)| stacks.first().map(|stack| (stack.behavior_id, name.clone(), stack.permanent)))
            .collect();
        behaviors.sort_unstable_by_key(|&(id, _, _)| id);
        let kind = unit.unit_type.clone();
        let (_, layers) = self.catalog.record_layers("unit", &kind)?;
        let own = ScriptCatalog::array_slots(&layers, "BehaviorArray")?;
        for (_, name, permanent) in behaviors {
            if permanent || own.values().any(|slot| slot.attribute("Link").or_else(|| slot.attribute("value")) == Some(name.as_str())) {
                continue;
            }
            let ids: Vec<_> = self.units.get(tag).and_then(|unit| unit.buffs.get(&name)).into_iter().flatten().map(|stack| stack.id).collect();
            for id in ids {
                let Some(ctx) = self.units.get(tag).and_then(|unit| unit.buffs.get(&name))
                    .and_then(|stacks| stacks.iter().find(|stack| stack.id == id))
                    .map(|stack| self.stack_ctx(stack, tag)) else { continue };
                self.end_stack(ctx, &name, id, true, true, 2)?;
            }
        }
        // 0xa3fb10: what survives the death is disabled unless `BehaviorFlags[EnabledWhileDead]`.
        self.units.behavior_crc.disable_dead(self.catalog, tag);
        Ok(())
    }

    /// 0xc1b620(stack, skip_end, cancel, kind): an enabled stack leaves the enabled count and DisableEffect
    /// (0xc16eb0) runs when it was the last; kind 2 raises the Decrease change (0xc1b8cb); unless `skip_end`
    /// (`r8d == 1`), CancelEffect (`+0x2b8`) runs for a cancel and FinalEffect (`+0x2a0`) when the behavior's
    /// requirements pass (0xa9bcb0: none, since `simple_buff` refuses Requirements).
    fn end_stack(
        &mut self,
        ctx: Context,
        name: &str,
        id: u64,
        end_effects: bool,
        cancel: bool,
        kind: u8,
    ) -> Result<(), String> {
        let Some(unit) = self.units.get_mut(ctx.target) else { return Ok(()) };
        let Some(stacks) = unit.buffs.get_mut(name) else { return Ok(()) };
        let Some(index) = stacks.iter().position(|stack| stack.id == id) else { return Ok(()) };
        // 0xc19f1c hands the used part of a replaced stack to the new one.
        if kind == 3 && stacks[index].shield[0] != 0 {
            return Err(format!("0xc19f1c: replaced stack of {name} with a used shield"));
        }
        let [used, size] = stacks[index].shield;
        // 0xc1b620 starts with it, before the stack is marked removed.
        self.shield_change(ctx.target, used - size)?;
        let Some(stacks) = self.units.get_mut(ctx.target).and_then(|unit| unit.buffs.get_mut(name)) else { return Ok(()) };
        let mut ended = stacks.remove(index);
        self.units.behavior_crc.ghost(ctx.target, name, &ended);
        let stacks = self.units.get_mut(ctx.target).and_then(|unit| unit.buffs.get_mut(name)).expect("live buff stacks");
        let active = stacks.iter().filter(|stack| stack.state == 0).count();
        let emptied = stacks.is_empty();
        if emptied {
            self.units.get_mut(ctx.target).expect("live buff target").buffs.remove(name);
        }
        if let Some(slot) = ended.node_lives.first().and_then(super::context_life::Life::marker) {
            self.units.markers.end_stack_marker(ctx.target, slot);
        }
        self.units.markers.end_stack_context(ctx.target, ended.context.take());
        if ended.buff_flags & 1 != 0 {
            self.persistents.augments.adjust_channel(ended.channel, false)?;
        }
        // 0xc1b620 -> 0x98eb30 at 0xc1b73f: the stack leaves its behavior count.
        self.units.tech_event("buff-", name);
        if ended.state == 0 {
            for link in ended.flags.keys().filter_map(|k| k.strip_prefix("DisableBehavior.")) {
                self.refresh_stack_states(ctx.target, link)?;
            }
        }
        if ended.state == 0 && active == 0 {
            if let Some(effect) = &ended.disable_effect {
                self.run_stack_effect(effect, ctx, name)?;
            }
        }
        // 0xc1b620: vt+0xb0 after the DisableEffect.
        self.units.behavior_crc.relink(ctx.target, name);
        if kind == 2 {
            self.behavior_change(ctx.target, name, 4, None)?;
        }
        // Capped replacement (0xc19bd0, kind 3) is atomic at behavior level.
        // 0xc19650 will refill the stack and raise a single count change.
        if emptied && kind != 3 {
            if let Some(unit) = self.units.get_mut(ctx.target) {
                unit.pending_destroy.insert(ended.behavior_id, (name.to_owned(), ended.update_from));
            }
        }
        if end_effects {
            if cancel {
                if let Some(effect) = &ended.cancel_effect {
                    self.run_stack_effect(effect, ctx, name)?;
                }
            }
            self.sync_buff_modifications(ctx.target, name, &ended.vital_modifications)?;
            if let Some(effect) = &ended.final_effect {
                self.run_stack_effect(effect, ctx, name)?;
            }
        }
        Ok(())
    }

    /// `0xc175a0`: a behavior shield of the unit grew by `change`: property events 13, 15 and, when the combined
    /// fraction moves, 14.
    fn shield_change(&mut self, tag: u32, change: i32) -> Result<(), String> {
        let Some(unit) = self.units.get(tag).filter(|_| change != 0) else { return Ok(()) };
        let sum = |slot: usize| i64::from(unit.max_vitals[slot].max(0));
        let now = |slot: usize| i64::from(unit.current_vitals[slot].max(0));
        let shields = unit.buffs.values().flatten().fold([0i64; 2], |[left, size], stack| {
            [left + i64::from(stack.shield[1] - stack.shield[0]), size + i64::from(stack.shield[1])]
        });
        // Which stacks the unit query 0x1a counts is not ported: the fraction has to move with and without them.
        let moves = |[left, size]: [i64; 2]| {
            let (current, max) = (now(0) + now(1) + left, sum(0) + sum(1) + size);
            let grown = max + i64::from(change);
            (max != 0 && grown != 0).then(|| (current.min(grown) << 12) / grown != (current << 12) / max)
        };
        let (alone, all) = (moves([0; 2]), moves(shields));
        if alone != all {
            return Err("0xc175a0: the shield fraction needs the unit query 0x1a".into());
        }
        let Some(fraction) = all else { return Ok(()) };
        let properties: &[u32] = if fraction { &[13, 15, 14] } else { &[13, 15] };
        self.units.behavior_events.extend(properties.iter().map(|&property| {
            use hots_replay_core::galaxy_runtime::{ScriptEvent, WorldEvent};
            WorldEvent::Script(ScriptEvent::UnitProperty { unit: tag, property })
        }));
        Ok(())
    }

    /// Reconcile per-caster-slot active counts for `name` and apply `SModification` vital deltas
    /// (`0xc13f80` -> `0xa975c0` -> `0xa9a600` -> `0xa9a9e0`).
    fn sync_buff_modifications(
        &mut self,
        tag: u32,
        name: &str,
        mods: &super::unit_pool::VitalModifications,
    ) -> Result<(), String> {
        let Some(unit) = self.units.get_mut(tag) else {
            return Ok(());
        };
        let mut desired = [0u16; 17];
        if let Some(stacks) = unit.buffs.get(name) {
            for stack in stacks.iter().filter(|stack| stack.state == 0) {
                let slot = if stack.buff_flags & (1 << 9) != 0 {
                    0
                } else {
                    usize::from(stack.caster_player).min(16)
                };
                desired[slot] = desired[slot].saturating_add(1);
            }
        }
        let applied = unit.applied_buff_slots.get(name).copied().unwrap_or([0; 17]);
        // 0xc13f80: the behavior is active while its enabled count `+0xf4` (the sum of `+0xd0`) is not zero
        // (bit 6 of `+0x78`); turning active raises Activate (0xc1406d), turning inactive Deactivate (0xc143b6).
        let (was_active, active) = (applied != [0; 17], desired != [0; 17]);
        // The life / shield maximum handlers report every non-zero change to 0xaaa800 (energy and
        // regeneration handlers do not call it).
        let reports = vital_reports(mods);
        let mut events = 0u32;
        for slot in 0..17 {
            let delta = i32::from(desired[slot]) - i32::from(applied[slot]);
            if delta != 0 {
                unit.apply_vital_modifications(mods, delta);
                events = events.saturating_add(reports);
            }
        }
        if desired == [0; 17] {
            unit.applied_buff_slots.remove(name);
        } else {
            unit.applied_buff_slots.insert(name.to_owned(), desired);
        }
        self.units.property_events = self.units.property_events.saturating_add(events);
        if active != was_active {
            self.behavior_change(tag, name, if active { 5 } else { 6 }, None)?;
        }
        Ok(())
    }

    /// Queue a behavior change event (`0xadcf80`, then `0xadd000` per category) for the Galaxy runtime.
    pub(super) fn behavior_change(&mut self, unit: u32, name: &str, kind: i8, unported: Option<&'static str>) -> Result<(), String> {
        self.stack_change(unit, name, kind, unported, 0)
    }

    fn stack_change(&mut self, unit: u32, name: &str, kind: i8, unported: Option<&'static str>, caster: u32) -> Result<(), String> {
        let categories = self.catalog.behavior_category_bits(name)?;
        self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::Behavior(hots_replay_core::galaxy_runtime::BehaviorChange {
            caster,
            unit,
            behavior: name.to_owned(),
            kind,
            unported,
            categories,
            category: None,
        }));
        Ok(())
    }

    /// Enabled stacks of `name` in caster slot `slot` (`CBehaviorBuff + 0xd0[slot]`): the stack keeps slot 0
    /// with BuffFlags bit 9, otherwise its caster's player (`+0x4d`, 0xc1adf0).
    fn enabled_slot_count(&self, tag: u32, name: &str, slot: usize) -> usize {
        self.units
            .get(tag)
            .and_then(|unit| unit.buffs.get(name))
            .map_or(0, |stacks| {
                stacks
                    .iter()
                    .filter(|stack| stack.state == 0)
                    .filter(|stack| {
                        let own = if stack.buff_flags & (1 << 9) != 0 {
                            0
                        } else {
                            usize::from(stack.caster_player).min(16)
                        };
                        own == slot
                    })
                    .count()
            })
    }

    pub(super) fn run_at_point(&mut self, id: &str, caster: u32, point: [i32; 2]) -> Result<u32, String> {
        self.run_at_locked_point(id, caster, point, false)
    }

    /// `lock`: bit 5 of the root's `+0x120`, which `0xb56000` reads.
    pub(super) fn run_at_locked_point(&mut self, id: &str, caster: u32, point: [i32; 2], lock: bool) -> Result<u32, String> {
        let root = self.child_node("", Context { caster, source: caster, target: 0, node: 0 });
        let life = self.nodes.borrow()[root.node as usize - 1].life.clone();
        // 0xbac6f0 with TargetVectorLock: the tree's target becomes the caster's point plus the vector (0xa241f0), then
        // the root's +0x120 bit 5.
        if lock {
            life.retarget();
        }
        life.set_vector_lock(lock);
        // The command recorded the height of its own target.
        let place = match self.persistents.command_point.filter(|(recorded, _)| *recorded == point) {
            Some(([x, y], z)) => [x, y, z],
            None => self.ground(point),
        };
        self.node_points.borrow_mut().insert(root.node, place);
        self.run_effect(id, root)
    }

    pub(super) fn run_effect(&mut self, id: &str, ctx: Context) -> Result<u32, String> {
        if id.is_empty() {
            return Ok(0);
        }
        self.run_from_player(id, ctx, None, Setters::default())
    }

    /// A launch that stores into the slots of its context (see [`super::context_life`]).
    pub(super) fn run_effect_with(&mut self, id: &str, ctx: Context, setters: Setters) -> Result<u32, String> {
        if id.is_empty() {
            return Ok(0);
        }
        self.run_from_player(id, ctx, None, setters)
    }

    fn run_from_player(&mut self, id: &str, ctx: Context, player: Option<u32>, setters: Setters) -> Result<u32, String> {
        if std::env::var_os("TANK_DBG_HS").is_some()
            && matches!(ctx.caster, 218103809 | 222298113)
            || std::env::var_os("TANK_DBG_HS").is_some()
                && matches!(ctx.target, 218103809 | 222298113)
        {
            eprintln!("HS run_effect id={id} ctx={} {} {} node={} loop={}", ctx.caster, ctx.source, ctx.target, ctx.node, self.persistents_start_loop);
        }
        let (allowed, _) = self.guard.enter(0);
        let result = if allowed {
            // 0xb2f150 runs in the context it gets: one made for this launch, whose effect is still unset, is it.
            let made = if ctx.node == 0 { None } else {
                let entry = &mut self.nodes.borrow_mut()[ctx.node as usize - 1];
                entry.hold.take_if(|_| entry.effect.is_empty()).map(|hold| (entry.life.clone(), hold))
            };
            let outer = ctx.node;
            let ctx = self.child_node(id, ctx);
            if std::env::var_os("TANK_DBG_HS").is_some()
                && (matches!(ctx.caster, 218103809 | 222298113) || matches!(ctx.target, 218103809 | 222298113))
            {
                eprintln!("HS node_run id={id} child node={} outer={} caster={}", ctx.node, outer, ctx.caster);
            }
            if made.is_some() {
                // The size a search was given (`+0x274`) is its own context's; other children do not copy it.
                let mut lengths = self.node_lengths.borrow_mut();
                if let Some(length) = lengths.remove(&outer) {
                    lengths.insert(ctx.node, length);
                }
            }
            let slots = [
                Slot { unit: ctx.source, point: None },
                Slot { unit: ctx.target, point: if ctx.target == 0 { self.target_place(ctx) } else { None } },
            ];
            {
                let entry = &mut self.nodes.borrow_mut()[ctx.node as usize - 1];
                if let Some((life, hold)) = made {
                    entry.life = life;
                    entry.hold = Some(hold);
                }
                let facing = slots.map(|slot| self.units.get(slot.unit).map_or(0, |unit| unit.facing));
                entry.life.launch(setters, slots, facing);
                // 0xa22b40.
                let effect = self.catalog.link("Effect", id);
                entry.life.note(|notes| notes.effect = effect);
                entry.life.set_focus(self.caster_place(slots[1].unit).or_else(|| slots[1].point
                    .map(|point| super::context_life::Origin { point, facing: 0, player: 0x10, link: None })));
            }
            let result = self.run_checked(id, ctx, player);
            // The run lets go of its context, which frees its marker record when no other context has it.
            let (hold, marked) = {
                let entry = &mut self.nodes.borrow_mut()[ctx.node as usize - 1];
                (entry.hold.take(), entry.life.marker().is_some())
            };
            drop(hold);
            match result {
                Ok(value) if marked => self.units.markers.collect_nodes().map(|()| value),
                result => result,
            }
        } else {
            Ok(EFFECT_NOT_RUN)
        };
        self.guard.leave();
        result
    }

    /// A child node of `ctx`'s node that runs `effect` (`0xa1e580` + `0xa22b40`).
    pub(super) fn inherited_marker(&self, node: u32) -> Option<u32> {
        self.nodes.borrow().get((node as usize).checked_sub(1)?)?.life.marker()
    }

    pub(super) fn child_node(&self, effect: &str, ctx: Context) -> Context {
        let mut nodes = self.nodes.borrow_mut();
        let parent = ctx.node;
        if let Some(root) = (parent != 0).then(|| &mut nodes[parent as usize - 1]) {
            if root.parent == ROOT_PARENT && root.effect.is_empty() {
                root.effect = ROOT_USED.to_owned();
            }
        }
        let ctx = Context { node: nodes.len() as u32 + 1, ..ctx };
        let (life, hold) = self.persistents.contexts.make((parent != 0).then(|| &nodes[parent as usize - 1].life));
        self.made(&life);
        if parent == 0 {
            life.set_origin(ctx.caster, self.caster_place(ctx.caster));
            // `0xbaebb0`: the ability of the order's tree (`0xa22d00`).
            life.note(|notes| notes.ability = self.persistents.ability.take());
        }
        nodes.push(EffectNode { effect: effect.to_owned(), ctx, parent, life, hold: Some(hold) });
        ctx
    }

    /// `0xa1e580` / `0xa20540`: the time of a new context.
    fn made(&self, life: &super::context_life::Life) {
        life.note(|notes| notes.time = self.units.crcw_loop << 8);
    }

    fn caster_place(&self, caster: u32) -> Option<super::context_life::Origin> {
        let unit = self.units.get(caster)?;
        Some(super::context_life::Origin { point: self.unit_place(caster)?, facing: unit.facing, player: unit.owner,
            link: self.catalog.link("Unit", &unit.unit_type) })
    }

    /// FocusPoint (`+0x260` of the root): where the first target of the tree was.
    fn focus(&self, ctx: Context) -> Option<[i32; 3]> {
        self.nodes.borrow().get((ctx.node as usize).checked_sub(1)?)?.life.focus().map(|focus| focus.point)
    }

    /// OriginPoint (`0x238` of the root): where the caster was when the tree of the context's node was made.
    pub(super) fn origin(&self, ctx: Context) -> Option<super::context_life::Origin> {
        self.nodes.borrow().get((ctx.node as usize).checked_sub(1)?)?.life.origin()
    }

    /// `0xa96180`: a behavior's own effect runs in a child of the behavior's context, or in a new root without
    /// one, with both slots the unit (`0xa94d90`) and the behavior (`0xa22cf0`); `at_258` is what `+0x258` gets
    /// in place of the parent's.
    pub(super) fn behavior_context(&self, parent: Option<super::context_life::Life>, ctx: Context, tag: u32,
        link: Option<u16>, at_258: Option<u16>) -> Context {
        let mut nodes = self.nodes.borrow_mut();
        let from = ctx.node;
        let ctx = Context { node: nodes.len() as u32 + 1, ..ctx };
        let (life, hold) = self.persistents.contexts.make(parent.as_ref());
        self.made(&life);
        if parent.is_none() {
            life.set_origin(tag, self.caster_place(tag));
        }
        let facing = self.units.get(tag).map_or(0, |unit| unit.facing);
        life.launch(Setters::BOTH, [Slot { unit: tag, point: None }; 2], [facing; 2]);
        life.note(|notes| notes.behavior = link);
        if let Some(count) = at_258 {
            life.set_periods(count, u16::MAX);
        }
        let above = if parent.is_none() { ROOT_PARENT } else { from };
        nodes.push(EffectNode { effect: String::new(), ctx, parent: above, life, hold: Some(hold) });
        ctx
    }

    /// An effect of a stack of the behavior `name` (`0xa96180`): run in the context made for it, with `+0x258` 0.
    fn run_stack_effect(&mut self, effect: &str, ctx: Context, name: &str) -> Result<u32, String> {
        let tag = ctx.target;
        let parent = (ctx.node != 0).then(|| self.nodes.borrow()[ctx.node as usize - 1].life.clone());
        let link = super::behavior_pool::BehaviorPool::link_index(self.catalog, name).ok();
        let child = self.behavior_context(parent, Context { source: tag, ..ctx }, tag, link, Some(0));
        self.run_effect(effect, child)
    }

    /// A fresh root (`0x9b2bb0`) with the slots of `ctx`.
    fn root_node(&self, ctx: Context) -> Context {
        let mut nodes = self.nodes.borrow_mut();
        let ctx = Context { node: nodes.len() as u32 + 1, ..ctx };
        let (life, hold) = self.persistents.contexts.make(None);
        self.made(&life);
        life.set_origin(ctx.caster, self.caster_place(ctx.caster));
        life.set_focus(self.caster_place(ctx.target));
        let tags = [ctx.source, ctx.target];
        life.launch(Setters::default(), tags.map(|unit| Slot { unit, point: None }),
            tags.map(|tag| self.units.get(tag).map_or(0, |unit| unit.facing)));
        nodes.push(EffectNode { effect: String::new(), ctx, parent: ROOT_PARENT, life, hold: Some(hold) });
        ctx
    }

    /// `SEffectWhichUnit` (`0xa260a0` / `0x63f2d0`): `Effect` picks the node (`0x828fd0`, see
    /// [`Effects::selector_node`]) whose unit `Value` names; no node gives no unit (tag 0, never a live tag).
    fn unit_selector(&self, layers: &[&CatalogRecord], path: &str, ctx: Context) -> Result<u32, String> {
        self.unit_selector_or(layers, path, ctx, "Target")
    }

    /// `unit_selector` for an effect class whose constructor leaves the selector zeroed (`0x5f8540`: EEffectUnit
    /// 0, Caster): `CEffectAddTrackedUnit` (`0x61e270`) and `CEffectRemoveTrackedUnit` (`0x61fcf0`) zero both
    /// `TrackerUnit` and `TrackedUnit`; `CEffectEnumTrackedUnits` (`0x61f150`) zeroes `TrackerUnit` (`+0xa8`).
    fn zeroed_unit_selector(&self, layers: &[&CatalogRecord], path: &str, ctx: Context) -> Result<u32, String> {
        self.unit_selector_or(layers, path, ctx, "Caster")
    }

    fn unit_selector_or(
        &self,
        layers: &[&CatalogRecord],
        path: &str,
        ctx: Context,
        effect_default: &str,
    ) -> Result<u32, String> {
        if field(layers, &format!("{path}.History")).is_some() {
            return Err(format!("{path} needs effect history selection"));
        }
        let Some(ctx) = self.selector_node(field(layers, &format!("{path}.Effect")), ctx)? else {
            return Ok(0);
        };
        let validator = layers.first().is_some_and(|record| record.class.starts_with("CValidator"));
        let value = if validator {
            // A validator's value comes from its layers or its class defaults along the class hierarchy; the record
            // itself starts zeroed (`0x631c20` -> `0x5f8540`): EEffectUnit 0, Caster (`0x2bd4ca0`).
            self.class_default(layers, &[path, &format!("{path}.Value")])?.unwrap_or("Caster")
        } else {
            field(layers, path).or_else(|| field(layers, &format!("{path}.Value"))).unwrap_or(effect_default)
        };
        match value {
            "Target" | "TargetUnit" => Ok(ctx.target),
            "Caster" | "CasterUnit" => Ok(ctx.caster),
            "Source" | "SourceUnit" => Ok(ctx.source),
            selector => Err(format!("effect unit selector {selector:?} is unavailable")),
        }
    }

    /// A clone of `ctx`'s node that runs no effect (`0xa1e580`: parent `+8` the node, effect `+0x1a0` unset).
    pub(super) fn clone_node(&self, ctx: Context) -> Context {
        let mut nodes = self.nodes.borrow_mut();
        let parent = ctx.node;
        let ctx = Context { node: nodes.len() as u32 + 1, ..ctx };
        let (life, hold) = self.persistents.contexts.make((parent != 0).then(|| &nodes[parent as usize - 1].life));
        self.made(&life);
        if parent == 0 {
            life.set_origin(ctx.caster, self.caster_place(ctx.caster));
        }
        nodes.push(EffectNode { effect: String::new(), ctx, parent, life, hold: Some(hold) });
        ctx
    }

    /// The chain a buff stack keeps from its node (see [`BuffStack::node_chain`]). A root whose effect is still
    /// unset is kept as used: a later run from the stack's node may set it (`0xa22b40`), which is not modelled.
    fn node_chain(&self, node: u32) -> Result<(Vec<(String, u32, u32, u32, Option<[i32; 3]>)>, bool), String> {
        let nodes = self.nodes.borrow();
        let mut chain = Vec::new();
        let mut node = node;
        while node != 0 {
            let entry = &nodes[node as usize - 1];
            let rooted = entry.parent == ROOT_PARENT;
            let effect = if rooted && entry.effect.is_empty() { ROOT_USED.to_owned() } else { entry.effect.clone() };
            // Keep the local point, not the ancestor fallback. A validator can select any node.
            chain.push((effect, entry.ctx.caster, entry.ctx.source, entry.ctx.target,
                self.node_points.borrow().get(&node).copied()));
            if rooted {
                return Ok((chain, true));
            }
            node = entry.parent;
        }
        Ok((chain, false))
    }

    /// 0xa59030 / 0xc19a00. Take the original stack IDs in list order.
    /// End effects may change this list, including reapplying the same link.
    pub(super) fn remove_stacks(
        &mut self,
        target: u32,
        name: &str,
        player: Option<u8>,
        limit: usize,
        cancel: bool,
    ) -> Result<(), String> {
        self.remove_filtered(target, name, limit, cancel, |s| player.is_none_or(|p| p == s.caster_player))
    }

    fn remove_filtered(&mut self, target: u32, name: &str, limit: usize, cancel: bool,
        accepts: impl Fn(&BuffStack) -> bool) -> Result<(), String> {
        let ids = self.units.get(target).and_then(|u| u.buffs.get(name)).into_iter().flatten()
            .filter(|s| accepts(s)).take(limit).map(|s| s.id).collect::<Vec<_>>();
        for id in ids {
            let Some(stack) = self.units.get(target).and_then(|u| u.buffs.get(name))
                .and_then(|stacks| stacks.iter().find(|s| s.id == id)) else { continue };
            let ctx = self.stack_ctx(stack, target);
            self.end_stack(ctx, name, id, true, cancel, 2)?;
        }
        // 0xc19bb7 -> 0xc1c570: a behavior whose stacks have all ended is ended (0xc1c2f0) without waiting for its
        // unit's pass; only the memory of the stacks and of the behavior goes there.
        if let Some(unit) = self.units.get_mut(target).filter(|unit| !unit.buffs.contains_key(name)) {
            if unit.resume_behavior(name).is_some() {
                self.units.behavior_crc.end(target, name);
                self.persistents.pool7c.clear_behavior(target, name);
                self.behavior_change(target, name, 1, None)?;
            }
        }
        Ok(())
    }

    /// `0x20497e0`: the location of a player who is the caster, taken from the unit: its type and point, no tag.
    fn player_place(&self, player: u8, unit: u32) -> Result<super::context_life::Seen, String> {
        let live = self.units.get(unit).ok_or("0x20497e0: the unit of a player's behavior")?;
        let link = self.catalog.link("Unit", &live.unit_type).ok_or("0x20497e0: the unit link")?;
        let point = self.unit_place(unit).ok_or("0x20497e0: the point of the unit")?;
        let mut bytes = Vec::with_capacity(30);
        super::xray_words::write_location(&mut bytes, point, Some((0, link, player, 0)), true);
        bytes[27] = 0xa0;
        bytes.try_into().map_err(|_| "0x20497e0: the size of a location".into())
    }

    /// The context of a buff stack on `target`: its kept node chain rebuilt in this run's tree.
    fn stack_ctx(&self, stack: &BuffStack, target: u32) -> Context {
        let mut nodes = self.nodes.borrow_mut();
        let mut parent = if stack.node_chain_rooted { ROOT_PARENT } else { 0 };
        for (index, (effect, caster, source, target, point)) in stack.node_chain.iter().enumerate().rev() {
            let life = stack.node_lives[index].clone();
            let mut ctx = Context { caster: *caster, source: *source, target: *target, node: nodes.len() as u32 + 1 };
            let mut point = *point;
            replaced_slots(&life, &mut ctx, &mut point);
            if let Some(point) = point {
                self.node_points.borrow_mut().insert(ctx.node, point);
            }
            nodes.push(EffectNode { effect: effect.clone(), ctx, parent, life, hold: None });
            parent = ctx.node;
        }
        let node = if stack.node_chain.is_empty() { 0 } else { parent };
        Context { caster: stack.caster, source: target, target, node }
    }

    /// The point on the terrain. A world without its height grid is a test's.
    pub(super) fn ground(&self, [x, y]: [i32; 2]) -> [i32; 3] {
        [x, y, self.view.startup.navmesh_files.height_at([x, y]).unwrap_or(0)]
    }

    /// `+0x60..+0x68` of a unit.
    pub(super) fn unit_place(&self, tag: u32) -> Option<[i32; 3]> {
        let unit = self.units.get(tag)?;
        let [x, y] = unit.position;
        Some(unit.flight_height.map_or_else(|| self.ground([x, y]), |z| [x, y, z]))
    }

    pub(super) fn target_point(&self, ctx: Context) -> Option<[i32; 2]> {
        self.target_place(ctx).map(|[x, y, _]| [x, y])
    }

    pub(super) fn target_place(&self, ctx: Context) -> Option<[i32; 3]> {
        let node_points = self.node_points.borrow();
        let nodes = self.nodes.borrow();
        let mut node = ctx.node;
        while node != 0 {
            if let Some(&pt) = node_points.get(&node) {
                return Some(pt);
            }
            let entry = &nodes[node as usize - 1];
            if entry.parent == ROOT_PARENT || entry.parent == 0 {
                break;
            }
            node = entry.parent;
        }
        None
    }

    /// `0x828fd0`: the node an effect selector names. Without an `Effect` link, or with a link to an absent
    /// entry (`0x5f1510`), it is `ctx`'s own node; otherwise the nearest node up the parent chain (`+8`)
    /// whose effect (`+0x1a0`) is that link (the engine gives none when the chain has no such node). A chain
    /// that leaves this run's nodes without finding it is refused.
    pub(super) fn selector_node(&self, effect: Option<&str>, ctx: Context) -> Result<Option<Context>, String> {
        let Some(effect) = effect.filter(|effect| self.catalog.contains("effect", effect) != Some(false)) else {
            return Ok(Some(ctx));
        };
        let nodes = self.nodes.borrow();
        let mut node = ctx.node;
        while node != 0 {
            let entry = &nodes[node as usize - 1];
            if entry.effect == ROOT_USED {
                return Err(format!("effect selector {effect:?} needs the effect of a root node after its run (0xa22b40)"));
            }
            if entry.effect == effect {
                return Ok(Some(entry.ctx));
            }
            if entry.parent == ROOT_PARENT {
                return Ok(None);
            }
            node = entry.parent;
        }
        Err(format!("effect selector {effect:?} needs the effect tree above this run (0x828fd0)"))
    }

    /// `0xc3e0e0`: up to `SpawnCount` units, each on its own place ([`Effects::create_unit_site`] sees the units
    /// created before it); the first failed place ends the effect.
    fn create_unit_effect(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<(), String> {
        use hots_replay_core::engine_math::atan2;
        let blocked = |why: &str| format!("0xc3e0e0: {id} needs {why}");
        let flags = Self::create_unit_flags(id, layers)?;
        if field(layers, "SpawnOwner.Effect").is_some()
            || field(layers, "SpawnOwner.Value").is_some_and(|s| s != "Caster")
        {
            return Err(blocked("owner resolution"));
        }
        let kind = field(layers, "SpawnUnit").ok_or_else(|| blocked("the fallback unit type"))?;
        let count = integer(layers, "SpawnCount", 0)?;
        if count == 0 { return Ok(()); }
        let startup = self.view.startup;
        let owner = self.units.get(ctx.caster).ok_or_else(|| blocked("the live caster"))?.owner;
        if self.catalog.get("unit", kind, "InitializerFunction").is_ok_and(|s| !s.is_empty()) {
            return Err(blocked("an effect initializer continuation"));
        }
        // The origin point is read once, before the units exist. A type that is not Turnable keeps its own facing.
        let origin = if flags & 0x80 != 0 && startup.unit_flag(kind, "Turnable")? {
            let origin = self.zeroed_unit_selector(layers, "Origin", ctx)?;
            Some(self.units.get(origin).ok_or_else(|| blocked("the origin unit"))?.position)
        } else {
            None
        };
        for _ in 0..count {
            let Some(place) = self.create_unit_site(id, layers, ctx)? else { break };
            let position = startup.footprint_position(kind, place)?;
            if position[0] as u32 >= startup.map.width << 12 || position[1] as u32 >= startup.map.height << 12 {
                return Err(blocked("out-of-map placement"));
            }
            let facing = origin.map(|origin| atan2(
                position[0].wrapping_sub(origin[0]) as u32, origin[1].wrapping_sub(position[1]) as u32,
            ) as i32);
            let Some(tag) = self.allocate_created_unit(kind, owner, position, facing, ctx.caster)? else { break };
            if let Some(child) = field(layers, "SpawnEffect") {
                // The source of the launch is the Origin, its link the kind of that location (0xc3e64a..0xc3e6b2).
                let source = self.zeroed_unit_selector(layers, "Origin", ctx)?;
                let link = if field(layers, "Origin.Effect").is_some_and(|effect| !effect.is_empty()) { 0 } else {
                    location_kind(field(layers, "Origin").or_else(|| field(layers, "Origin.Value")).unwrap_or("CasterUnit"))
                };
                self.run_effect_with(child, Context { source, target: tag, ..ctx },
                    Setters { source: Some(link), target: Some(0) })?;
            }
        }
        Ok(())
    }

    /// `CreateFlags` (link `+0x200`, `ECreateUnit`). Birth and TechComplete are the ordinary completed unit.
    fn create_unit_flags(id: &str, layers: &[&CatalogRecord]) -> Result<u32, String> {
        let mut flags = 0u32;
        for (index, n) in ScriptCatalog::array_slots(layers, "CreateFlags")? {
            match n.attribute("value") {
                Some("0") => {}
                Some("1") if index < 32 => flags |= 1 << index,
                _ => return Err(format!("0xc3e890: {id} needs a valid CreateFlags entry")),
            }
        }
        // IgnoreBlockers, IgnoreCliffTest and OriginSideOfFootprints are inert with Placement cleared; the last one
        // only reaches the footprint grid search. IgnoreBlockers adds a second search without the units.
        if flags & 0x201 != 0x201 || flags & !0x6bf != 0 || flags & 0xc == 0xc {
            return Err(format!("0xc3e890: {id} needs CreateFlags {flags:#x}"));
        }
        Ok(flags)
    }

    /// `0xc3e890`: the place of one unit of a `CEffectCreateUnit`; `None` when the search finds none.
    ///
    /// The unit stands off the location toward the facing (the location on the origin) or the origin, by the two
    /// radii with OffsetByRadius and 1/256 without; a bare point has neither facing nor origin and the unit stands
    /// on it. A spawn offset replaces that, turned by the same direction. With Placement `0xa44200` then searches
    /// within `SpawnRange`, on the island and cliff level of the location.
    fn create_unit_site(&self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<Option<[i32; 2]>, String> {
        use hots_replay_core::engine_math::{atan2, distance, normalize};
        let blocked = |why: &str| format!("0xc3e890: {id} needs {why}");
        let flags = Self::create_unit_flags(id, layers)?;
        if field(layers, "SelectUnit.Value").is_some_and(|s| s != "Unknown")
            || field(layers, "WhichLocation.ProjectionAngle").is_some()
            || field(layers, "WhichLocation.History").is_some()
        {
            return Err(blocked("selection or projection"));
        }
        let kind = field(layers, "SpawnUnit").ok_or_else(|| blocked("the fallback unit type"))?;
        let startup = self.view.startup;
        // `0x828a40`: a `...Point` value is a bare point (flags `+0x20` = 0x1f: no unit, no facing).
        let value = field(layers, "WhichLocation").or_else(|| field(layers, "WhichLocation.Value")).unwrap_or("CasterUnit");
        let bare = value.strip_suffix("Point").filter(|unit| !unit.ends_with("UnitOr"));
        let (location, unit) = if let Some(name) = bare {
            let Some(ctx) = self.selector_node(field(layers, "WhichLocation.Effect"), ctx)? else { return Ok(None) };
            let tag = match name {
                "Target" => ctx.target,
                "Caster" => ctx.caster,
                "Source" => ctx.source,
                _ => return Err(blocked(&format!("the location {value}"))),
            };
            let point = match self.units.get(tag) {
                Some(unit) => unit.position,
                None if name == "Target" && tag == 0 => self.target_point(ctx).ok_or_else(|| blocked("the target point"))?,
                None => return Err(blocked("the position of a gone location unit")),
            };
            (point, None)
        } else {
            let unit = self.unit_selector(layers, "WhichLocation", ctx)?;
            let unit = self.units.get(unit).ok_or_else(|| blocked("the unit location"))?;
            (unit.position, Some(unit))
        };
        let table = startup.sin_table.as_ref().ok_or_else(|| blocked("the engine sine table"))?;
        let polar = |angle, length| super::polar_offset(table, angle, length);
        let reach = if flags & 2 != 0 {
            let body = match unit {
                // 0x63e590: the dead radius (record +0xf4) while `+0x39 & 6`.
                Some(unit) if !unit.is_alive() => return Err(blocked("the dead radius of the location unit")),
                Some(unit) => unit.radius() as i32,
                None => 0,
            };
            body.wrapping_add(startup.unit_grid_shape(kind)?.0 as i32)
        } else {
            0x10
        };
        // Quantize the short vector *before* rotating the authored offset.
        let direction = if let Some(unit) = unit {
            let origin = self.zeroed_unit_selector(layers, "Origin", ctx)?;
            let origin = self.units.get(origin).ok_or_else(|| blocked("the origin unit"))?.position;
            let mut delta: [i32; 2] = std::array::from_fn(|i| location[i].wrapping_sub(origin[i]));
            if delta == [0, 0] {
                polar(unit.facing as u32, reach)
            } else {
                normalize(&mut delta);
                delta.map(|axis| ((i64::from(axis) * i64::from(-reach)) >> 12) as i32)
            }
        } else {
            [0, 0]
        };
        let mut offsets = ScriptCatalog::array_slots(layers, "SpawnOffset")?;
        if offsets.len() > 1 { return Err(blocked("multiple sorted spawn offsets")); }
        let displacement = if let Some(offset) = offsets.remove(&0) {
            let axis = |key| offset.attribute(key).map_or(Ok(0), |value| {
                parse_fixed(value).ok_or_else(|| blocked("a fixed spawn offset"))
            });
            let mut delta = [axis("X")?, axis("Y")?];
            let length = if flags & (1 << 10) != 0 { reach } else { distance(0, 0, delta[0], delta[1]) };
            normalize(&mut delta);
            let bearing = |v: [i32; 2]| atan2(v[0] as u32, v[1].wrapping_neg() as u32);
            polar(bearing(direction).wrapping_add(bearing(delta)), length)
        } else if !offsets.is_empty() {
            return Err(blocked("a sparse spawn offset array"));
        } else {
            direction
        };
        let position = std::array::from_fn(|i| location[i].wrapping_add(displacement[i]));
        if flags & 4 == 0 {
            return Ok(Some(position));
        }
        startup.check_searched_placement(kind).map_err(|why| blocked(&why))?;
        let mut query = match unit {
            // 0xa44200: a placed location unit (`+0x38 & 0x40`) is searched round its footprint (0xa465a0).
            Some(unit) if unit.grid_flags() & 2 != 0 => return Err(blocked("a place beside a footprint (0xa465a0)")),
            Some(unit) => super::unit_motion::PlacementQuery::for_type_at(startup, kind, &unit.unit_type, position)?,
            None => super::unit_motion::PlacementQuery::for_type(startup, kind, position)?,
        };
        if flags & 0x10 != 0 { query.flags &= !0x20; }
        query.range = fixed(layers, "SpawnRange", 0)?;
        query.anchor = Some(location);
        let pathing = self.view.pathing.ok_or_else(|| blocked("the navigation manager"))?;
        super::unit_motion::search_placement(pathing, startup, self.units, kind, &query)
            .map_err(|why| format!("{id}: {why}"))
    }

    /// The launch and impact units `EventPlayerEffectUsedUnitLaunch` / `...Impact` read (`0x20bb8b0`): the class's
    /// description (`0xb2abf0`, table `0x36de918`) on a fresh context (`0xa1c460`: `+0x190` kinds 0xff, nothing) names
    /// either a location (kind 1, `0xa22ca0` / `0xa22c60`) whose EEffectLocation maps through `0x20bbcbc` to an
    /// EEffectUnit (the Unit and UnitOrPoint values; a Point value or Unknown gives 0), or a unit selector (kind 0,
    /// `0xa22cc0` / `0xa22c80`; Unknown gives 0). Only the selector's value is read (`+8`), then the event context's
    /// slot (`0x8298c0`, `0xa23ea0`). `CEffectCreatePersistent` (`0xb29c30` -> `0xb56e50`) sets both to
    /// `WhichLocation` (`entry+0x130`); `CEffectModifyUnit` (`0xb2a4a0` -> `0xc4fe10`) to `LaunchUnit` (`+0x140`) and
    /// `ImpactUnit` (`+0x150`). Other classes are not ported (`None`).
    fn launch_impact_units(&self, class: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<Option<[u32; 2]>, String> {
        let slot = |unit: &str| -> Result<u32, String> {
            match unit {
                "Caster" => Ok(ctx.caster),
                "Source" => Ok(ctx.source),
                "Target" => Ok(ctx.target),
                other => Err(format!("effect unit {other} needs its context slot (0xa23ea0)")),
            }
        };
        let selector = |path: &str| -> Result<u32, String> {
            // `0x5f8540`: a zeroed selector is EEffectUnit 0, Caster.
            match field(layers, path).or_else(|| field(layers, &format!("{path}.Value"))).unwrap_or("Caster") {
                "Unknown" | "-1" => Ok(0),
                value => slot(value),
            }
        };
        Ok(Some(match class {
            "CEffectCreatePersistent" => {
                // `0x5f84d0`: the constructor's location value is 0, CasterUnit.
                let value =
                    field(layers, "WhichLocation").or_else(|| field(layers, "WhichLocation.Value")).unwrap_or("CasterUnit");
                let unit = match value {
                    "Unknown" | "-1" => 0,
                    _ if value.ends_with("Point") && !value.ends_with("UnitOrPoint") => 0,
                    _ => slot(value.trim_end_matches("OrPoint").trim_end_matches("Unit"))?,
                };
                [unit, unit]
            }
            "CEffectModifyUnit" => [selector("LaunchUnit")?, selector("ImpactUnit")?],
            _ => return Ok(None),
        }))
    }

    fn run_checked(&mut self, id: &str, ctx: Context, source_player: Option<u32>) -> Result<u32, String> {
        let (class, mut layers) = self.effect_layers(id, ctx)?;
        if source_player.is_some() {
            if class != "CEffectApplyBehavior" { return Err(format!("player effect {id} needs {class}")); }
            if let Some(layer) = self.view.player_effect_layer(source_player, id)? { layers.push(layer); }
        }
        let missile = effect_missile::is_launch(class);
        let chance = fixed(&layers, "Chance", CHANCE_ALWAYS)?;
        if chance <= 0 {
            return Ok(EFFECT_NOT_RUN);
        }
        if missile && !effect_missile::check_impact(self, id, &layers, ctx)? {
            return Ok(EFFECT_NOT_RUN);
        }
        let mut visiting = BTreeSet::new();
        for validator in links(&layers, "ValidatorArray")?.into_values() {
            if !self.validate(validator, ctx, &mut visiting)? {
                return Ok(EFFECT_NOT_RUN);
            }
        }
        // The class check (0x36de930 + class * 0x48, slot +0) comes before the chance roll (0xb2f150).
        if class == "CEffectCreatePersistent" && !effect_persistent::check(self, id, &layers, ctx)? {
            return Ok(EFFECT_NOT_RUN);
        }
        // Resolve the impact selector through the effect history before publishing
        // EffectUsed. A point-only target has no unit for 0xc4e3b0 to modify.
        if class == "CEffectModifyUnit"
            && self.units.get(self.unit_selector(&layers, "ImpactUnit", ctx)?).is_none()
        {
            return Ok(EFFECT_NOT_RUN);
        }
        // 0xc3f8a0 looks for the place (0xc3e890) before the effect runs; 0xc3e0e0 looks again.
        if class == "CEffectCreateUnit" && self.create_unit_site(id, &layers, ctx)?.is_none() {
            return Ok(EFFECT_NOT_RUN);
        }
        if class == "CEffectEnumArea" && !self.enum_area_check(id, &layers, ctx)? {
            return Ok(EFFECT_NOT_RUN);
        }
        if matches!(class, "CEffectAddTrackedUnit" | "CEffectRemoveTrackedUnit")
            && !self.tracked_unit_check(id, &layers, ctx)?
        {
            return Ok(EFFECT_NOT_RUN);
        }
        // 0xc32640: the same `TrackerUnit` test (0xa260a0, error 0x45) with no shared-list fallback.
        if class == "CEffectEnumTrackedUnits"
            && self.units.get(self.zeroed_unit_selector(&layers, "TrackerUnit", ctx)?).is_none()
        {
            return Ok(EFFECT_NOT_RUN);
        }
        if !effect_run::chance_passes(chance, || effect_run::chance_roll(self.streams, self.table))
        {
            return Ok(0);
        }
        // 0xb2f150 (0xb2f62a..): the node holds a record of the effect's `Marker` (entry `+0xb8`).
        let player = self.units.get(ctx.caster).map(|unit| u32::from(unit.owner));
        if self.view.player_effect_layer(player, id)?
            .is_some_and(|layer| layer.fields.iter().any(|(key, _)| key.starts_with("Marker")))
        {
            return Err(format!("effect {id:?}: a player catalog copy of its Marker is not ported"));
        }
        let marker = super::marker_pool::Marker::read(self.catalog, "effect", id)?;
        if let Some(slot) = self.units.markers.hold_node(&marker)? {
            let slot = std::sync::Arc::new(slot);
            let caster = self.units.get(ctx.caster).ok_or("effect marker without caster")?;
            let unit = super::unit_motion::marker_unit(self.view.startup, caster.lifecycle_flags, ctx.caster, caster)?;
            self.units.markers.retain_node(&slot, unit, marker);
            self.nodes.borrow()[ctx.node as usize - 1].life.set_marker(slot);
        }
        self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::EffectUsed(
            id.to_owned(), ctx.caster, ctx.source, ctx.target, (ctx.target == 0).then(|| self.target_point(ctx)).flatten(),
            self.launch_impact_units(&class, &layers, ctx)?,
        ));
        // 0xb2f150: the history scope of the caster (`0xb50690(scope, ctx, caster, entry+0x100)` around the class
        // execute): with a CasterHistory (EEffectHistory, -1 Unknown) and a caster of a player below 16, `0xb502a0`
        // adds a record to the caster's history (`unit+0x168`), filled when the scope ends (`0xb4fc70`).
        let history = self.open_history(&layers, "CasterHistory", ctx.caster)?;
        match class {
            class if effect_missile::is_launch(class) => effect_missile::launch(self, id, &layers, ctx)?,
            "CEffectCreateUnit" => self.create_unit_effect(id, &layers, ctx)?,
            "CEffectCreatePersistent" => effect_persistent::execute(self, id, &layers, ctx)?,
            "CEffectDestroyPersistent" => effect_persistent::destroy(self, id, &layers, ctx)?,
            "CEffectEnumArea" => self.enum_area(id, &layers, ctx)?,
            "CEffectSet" => {
                if field(&layers, "TargetLocationType").is_some_and(|kind| {
                    kind != "Point" || ctx.target != 0 || self.target_point(ctx).is_none()
                })
                    || field(&layers, "ReparentEffectChain").is_some()
                    || field(&layers, "OrphanFromEffectChain").is_some_and(|flag| !matches!(flag, "0" | "1"))
                {
                    return Err(format!("effect {id:?} needs target history evaluation"));
                }
                let children = links(&layers, "EffectArray")?;
                let count = children.keys().next_back().map_or(0, |slot| slot + 1);
                execute_set_slots(
                    self,
                    count,
                    // 0x5f1510: an unresolved link in a loaded family is empty.
                    |host, slot| children.get(&slot).copied()
                        .filter(|child| host.catalog.contains("effect", child) != Some(false)),
                    |host, _, child| {
                        // 0xa1e880 starts a separate history for each child, retaining its participants.
                        let parent = if field(&layers, "OrphanFromEffectChain") == Some("1") {
                            if ctx.target == 0 {
                                return Err(format!("effect {id} needs an orphan point context"));
                            }
                            let orphan = host.root_node(ctx);
                            if ctx.node != 0 {
                                let nodes = host.nodes.borrow();
                                nodes[orphan.node as usize - 1].life.adopt(&nodes[ctx.node as usize - 1].life);
                            }
                            orphan
                        } else { ctx };
                        host.run_effect(child, parent).map(|_| ())
                    },
                )?;
            }
            "CEffectApplyBehavior" => {
                require_default_flags(&layers, "ResponseFlags")?;
                require_default_flags(&layers, "Flags")?;
                let behavior =
                    field(&layers, "Behavior").ok_or("effect does not name a behavior")?;
                let target = self.unit_selector(&layers, "WhichUnit", ctx)?;
                let count = integer(&layers, "Count", 1)?;
                let block = ApplyBehaviorBlock {
                    response_flags: 0,
                    count,
                    duration: 0,
                };
                let mut host = Apply {
                    effects: self,
                    behavior,
                    caster: source_player.map_or(BuffSource::Unit(ctx.caster), |p| BuffSource::Player(p as u8)),
                    target,
                    node: ctx.node,
                    block,
                    error: None,
                };
                effect_apply_behavior::execute_apply_behavior(&mut host);
                if let Some(error) = host.error {
                    return Err(error);
                }
            }
            "CEffectSwitch" => {
                for case in ScriptCatalog::array_slots(&layers, "CaseArray")?.into_values() {
                    if let Some(validator) =
                        case.attribute("Validator").filter(|name| !name.is_empty())
                    {
                        if !self.validate(validator, ctx, &mut visiting)? {
                            continue;
                        }
                    }
                    if let Some(effect) = case.attribute("Effect").filter(|name| !name.is_empty()) {
                        self.run_effect(effect, ctx)?;
                        if case.attribute("FallThrough") != Some("1") {
                            return Ok(0);
                        }
                    }
                }
                if let Some(effect) = field(&layers, "CaseDefault") {
                    self.run_effect(effect, ctx)?;
                }
            }
            "CEffectModifyPlayer" => {
                let player = self.effect_player(id, &layers, "WhichPlayer", ctx)?.ok_or("missing effect player")?;
                let entries = ScriptCatalog::array_slots(&layers, "EffectArray")?;
                if entries.is_empty() { return Err(format!("unsupported ModifyPlayer {id}")); }
                for entry in entries.values() {
                    let reference = entry.attribute("Reference").ok_or("missing player catalog reference")?;
                    let parts: Vec<_> = reference.split(',').collect();
                    match (&parts[..], entry.attribute("Operation"), entry.attribute("Value")) {
                        (["Weapon", weapon, option @ "Options[ContinuouslyFaceTarget]"], Some("Set"), Some(value @ ("0" | "1"))) => {
                            self.units.weapon_options.insert((player, "weapon".into(), weapon.to_string(), option.to_string()), value.into());
                        }
                        _ => return Err(format!("unsupported player catalog edit {id}: {reference}")),
                    }
                }
            }
            "CEffectModifyUnit" => self.modify_vitals(id, &layers, ctx)?,
            "CEffectRemoveBehavior" => {
                let target = self.unit_selector(&layers, "WhichUnit", ctx)?;
                let cancel = field(&layers, "CancelBehavior").is_some_and(|value| value != "0");
                let count = integer(&layers, "Count", 0)? as u32;
                let Some((name, required)) = self.removable_behavior(id, &layers, target, ctx)? else { return Ok(0) };
                let unit = self.units.get(target).expect("matched a live stack");
                // A zero Count first counts every stack of every live behavior (vt+0xe0 with an empty
                // functor), which covers all of this one's stacks.
                let limit = if count == 0 {
                    unit.buffs.values().map(Vec::len).sum::<usize>()
                } else {
                    count as usize
                };
                self.remove_filtered(target, &name, limit, cancel, |s| required.is_none_or(|tag| s.caster == tag))?;
            }
            "CEffectModifyTokenCount" => self.modify_token_count(id, &layers, ctx)?,
            "CEffectAddTrackedUnit" => self.change_tracked_unit(id, &layers, ctx, true)?,
            "CEffectRemoveTrackedUnit" => self.change_tracked_unit(id, &layers, ctx, false)?,
            "CEffectEnumTrackedUnits" => self.enum_tracked_units(id, &layers, ctx)?,
            "CEffectDamage" => self.damage(id, &layers, ctx)?,
            "CEffectCancelOrder" => self.cancel_order(id, &layers, ctx)?,
            _ => {
                return Err(format!(
                    "effect {id:?} uses {class}, which needs a live executor"
                ))
            }
        }
        self.close_history(history, ctx)?;
        Ok(0)
    }

    /// `CEffectCancelOrder` (`0xc51a40`): the unit of `WhichUnit` (`+0x130`), `AbilCmd` (`+0x140`, ability and
    /// command index `+0x138`), `Flags` (`+0x158`) and `Count` (`+0xc`) go to the world's order queues
    /// (`Motion::cancel_order_effect`). An `AbilCmd` whose ability is not loaded matches every order (`0x5f11d0`).
    fn cancel_order(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<(), String> {
        if field(layers, "WhichUnit").or_else(|| field(layers, "WhichUnit.Value")).is_none() && ctx.target != ctx.caster {
            return Err(format!("effect {id:?}: the constructor default of CEffectCancelOrder WhichUnit is not read"));
        }
        let unit = self.unit_selector(layers, "WhichUnit", ctx)?;
        let mut flags = 0u32;
        for (bit, name) in ["Active", "Queued", "Uninterruptible"].into_iter().enumerate() {
            match field(layers, &format!("Flags[{name}]")) {
                None | Some("0") => {}
                Some("1") => flags |= 1 << bit,
                Some(other) => return Err(format!("effect {id:?} Flags[{name}] = {other:?}")),
            }
        }
        let count = integer(layers, "Count", 1)? as u32;
        let command = match field(layers, "AbilCmd").filter(|value| !value.is_empty()) {
            None => None,
            Some(value) => {
                let (link, cmd) = value.split_once(',').unwrap_or((value, ""));
                if self.catalog.contains("abil", link) != Some(true) {
                    None
                } else {
                    let commands = match self.catalog.record_class("abil", link)? {
                        "CAbilEffectTarget" => "EAbilEffectTargetCmd",
                        "CAbilEffectInstant" => "EAbilEffectInstantCmd",
                        "CAbilMove" => "EAbilMoveCmd",
                        other => return Err(format!("effect {id:?} AbilCmd of {other} {link}")),
                    };
                    let entries = super::catalog_index_enums_generated::ENUM_ENTRIES;
                    let start = entries.partition_point(|&(e, _, _)| e < commands);
                    let index = entries[start..].iter().take_while(|&&(e, _, _)| e == commands)
                        .find(|&&(_, _, name)| name == cmd.trim())
                        .map(|&(_, index, _)| index)
                        .ok_or_else(|| format!("effect {id:?} AbilCmd {value:?}: no {commands} {cmd:?}"))?;
                    Some((link.to_owned(), u8::try_from(index).map_err(|_| format!("effect {id:?} AbilCmd {value:?}"))?))
                }
            }
        };
        if self.units.get(unit).is_some() {
            self.units.order_cancels.push(super::unit_pool::OrderCancel { unit, command, flags, count });
        }
        Ok(())
    }

    /// The class check of `CEffectAddTrackedUnit` (`0xc322d0`) and `CEffectRemoveTrackedUnit` (`0xc326d0`, the
    /// same code): `TrackerUnit` must name a unit (`0xa260a0`, error 0x45 otherwise) unless the linked tracker
    /// keeps a persistent shared list (`+0x1dc` and `+0x1dd`); then `TrackedUnit` must name a unit, and the
    /// catalog validators run (`0xa25600`, done by `run_checked`).
    fn tracked_unit_check(&self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        let tracker = self.zeroed_unit_selector(layers, "TrackerUnit", ctx)?;
        if self.units.get(tracker).is_none() {
            let link = field(layers, "BehaviorLink")
                .ok_or_else(|| format!("effect {id:?} has no BehaviorLink: needs 0x290d930 on a null behavior link"))?;
            if !tracker_spec(self.catalog, link)?.shared_persistent {
                return Ok(false);
            }
        }
        let tracked = self.zeroed_unit_selector(layers, "TrackedUnit", ctx)?;
        Ok(self.units.get(tracked).is_some())
    }

    /// `CEffectAddTrackedUnit` (`0xc310d0`) and `CEffectRemoveTrackedUnit` (`0xc317f0`): nothing without a
    /// `BehaviorLink` (`+0x130`), a tracked unit (`+0x148`) or a valid link (`0x5f3950`, `0x5f2290`). The tracker
    /// is the first live `CBehaviorUnitTracker` of that link on the `TrackerUnit` (`0xa963d0`, class 2); it adds
    /// (`0xb1f130`) or removes (`0xb20760`) the unit's tag. Without one, a link with a persistent shared list
    /// goes to that list (`0xb1f6b0` creates it on add, `0xb1fa20` only finds it on remove).
    fn change_tracked_unit(&mut self, _id: &str, layers: &[&CatalogRecord], ctx: Context, add: bool) -> Result<(), String> {
        let Some(link) = field(layers, "BehaviorLink") else {
            return Ok(());
        };
        let tracker = self.zeroed_unit_selector(layers, "TrackerUnit", ctx)?;
        let tracked = self.zeroed_unit_selector(layers, "TrackedUnit", ctx)?;
        if self.units.get(tracked).is_none() || self.catalog.contains("behavior", link) != Some(true) {
            return Ok(());
        }
        let spec = tracker_spec(self.catalog, link)?;
        let local = self.units.get_mut(tracker).and_then(|u| u.unit_trackers.get_mut(link));
        let list = match local {
            Some(state) if !state.shared => &mut state.tracked,
            None if !spec.shared_persistent => return Ok(()),
            _ if add => &mut self.units.ensure_tracker(link, spec.shared_persistent).tracked,
            _ => {
                let Some(list) = self.units.shared_trackers.iter_mut().find(|list| list.link == link) else {
                    return Ok(());
                };
                &mut list.tracked
            }
        };
        if add {
            tracker_add(list, tracked, spec);
        } else if let Some(index) = list.iter().position(|&tag| tag == tracked) {
            list.remove(index);
        }
        Ok(())
    }

    /// `CEffectEnumTrackedUnits` (`0xc315b0`): nothing without a `TrackerUnit` or a `BehaviorLink` (`+0x130`).
    /// The list is that of the first `CBehaviorUnitTracker` of the link on the tracker unit (`0x13863d0` class 2,
    /// `0xb1fcf0`), else, for a link with a persistent shared list (`+0x1dc`, `+0x1dd`), that list (`0xb1fa20`).
    ///
    /// The walk `0xc30250` copies the tags first (inline `+8`/`+0x10`, then `+0x30`/`+0x40`), so the child
    /// effects may change the list. For each tag whose unit resolves (`0x63d630`) and passes
    /// `TrackedUnitFilters` (`+0x150`, `0x640360` with the tracker unit and its player `+0x44`, mask
    /// `0x1ffffffffffffff`), it clones the effect's node (`0xa1e580`), sets Source (`+0x58`, `0xa234e0`) to the
    /// tracker unit and Target (`+0xa8`, `0xa23630`) to the listed unit, and runs `Effect` (`+0x148`) on it
    /// (`0xb2f150`). The slots are those of `0x8298c0` -> `0xa20300` (Source 2 -> 5 -> `+0x58`, Target 3 -> 7 ->
    /// `+0xa8`). The original caster survives the clone.
    fn enum_tracked_units(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<(), String> {
        let tracker = self.zeroed_unit_selector(layers, "TrackerUnit", ctx)?;
        let Some(link) = field(layers, "BehaviorLink") else {
            return Ok(());
        };
        let Some((tracked, player)) = self.units.get(tracker).and_then(|unit| {
            Some((self.units.tracker_tags(tracker, link)?.to_vec(), u32::from(unit.owner)))
        }) else {
            return Ok(());
        };
        if tracked.is_empty() {
            return Ok(());
        }
        let filters = field(layers, "TrackedUnitFilters").unwrap_or("-;-");
        let (required, excluded) = filters
            .split_once(';')
            .ok_or_else(|| format!("effect {id:?}: invalid TrackedUnitFilters {filters:?}"))?;
        let mut bits = [0u64; 2];
        for (slot, names) in [required, excluded].into_iter().enumerate() {
            for name in names.split(',').filter(|name| !name.is_empty() && *name != "-") {
                let bit = self.view.filter_bit(name).ok_or_else(|| format!("unknown target filter {name:?}"))?;
                bits[slot] |= 1 << bit;
            }
        }
        let effect = field(layers, "Effect").filter(|effect| !effect.is_empty());
        for tag in tracked {
            if self.units.get(tag).is_none() {
                continue;
            }
            if !self.tracked_unit_filter(id, tag, tracker, player, bits)? {
                continue;
            }
            // 0xb2f150 skips a link to an absent entry (0x5f1510), as the enum-area child launch does.
            let Some(effect) = effect.filter(|effect| self.catalog.contains("effect", effect) != Some(false)) else {
                continue;
            };
            self.run_effect_with(effect, Context { source: tracker, target: tag, ..ctx }, Setters::BOTH)?;
        }
        Ok(())
    }

    /// `0x640360(filter, out, unit, caster, player, mask, ...)`: 0 (pass) unless, with `relevant = mask &
    /// (required | excluded)`, a bit is both required and excluded under the mask (`0x18`); then, for a player
    /// other than 16: bit 0 (Self) needs `unit == caster` to equal the required bit (`0x4f`/`0x50`); bit 48
    /// compares the unit with `0x63dbc0(caster)` (`0x51`/`0x52`, refused here); bit 31 needs the visibility
    /// `0x99dd60(unit, player) == 4` to equal the required bit (`0x8e`/`0x8f`); with any of bits 1..4, the unit's
    /// owner `+0x44` against the player: the player himself fails on excluded bit 1 (`0x54`), an owner in the
    /// kind-7 table `0x35a1e10` on excluded bit 2 (`0x56`), one in the kind-0 table `0x35a1c50` on excluded bit 3
    /// (`0x58`), any other on excluded bit 4 (`0x5a`). Last, the unit bits `0x99db70` under
    /// `0xfffeffff7fffffe0`.
    fn tracked_unit_filter(&self, id: &str, tag: u32, caster: u32, player: u32, [required, excluded]: [u64; 2]) -> Result<bool, String> {
        const MASK: u64 = 0x01ff_ffff_ffff_ffff;
        if MASK & required & excluded != 0 {
            return Ok(false);
        }
        let relevant = MASK & (required | excluded);
        let unit = self.units.get(tag).expect("listed unit checked");
        if player != 0x10 {
            if relevant & 1 != 0 && (tag == caster) != (required & 1 != 0) {
                return Ok(false);
            }
            if relevant & 1 << 48 != 0 && caster != 0 {
                return Err(format!("effect {id:?}: TrackedUnitFilters bit 48 needs 0x63dbc0 (0x640360)"));
            }
            if relevant & 1 << 31 != 0 && self.view.unit_visible_to(unit, player)? != (required >> 31 & 1 != 0) {
                return Ok(false);
            }
            if relevant & 0x1e != 0 {
                let owner = u32::from(unit.owner);
                let fails = if owner == player {
                    excluded & 2 != 0
                } else if owner < 32 && self.view.alliance_mask(7, player) >> owner & 1 != 0 {
                    excluded & 4 != 0
                } else if owner < 32 && self.view.alliance_mask(0, player) >> owner & 1 != 0 {
                    excluded & 8 != 0
                } else {
                    excluded & 0x10 != 0
                };
                if fails {
                    return Ok(false);
                }
            }
        }
        const UNIT_BITS: u64 = 0xfffe_ffff_7fff_ffe0;
        self.view.filter_bits_pass(unit, required, excluded, relevant & UNIT_BITS)
    }

    /// The update of a `CBehaviorUnitTracker` (vt+0x130, `0xb20ac0`): a tracked tag whose unit is gone drops out;
    /// with a `TrackingValidatorArray` (`+0x1c0`) each remaining unit is tested on a clone (`0xa1e580`) of the
    /// tracker's node (`+0x108`, the root `0xa57ad0` made for the type behavior) whose target slots (`+0x58`,
    /// `+0xa8`) are the tracked unit (`0xa25bf0`), and a unit that fails drops out. The rest keep their order.
    fn update_unit_tracker(&mut self, tag: u32, link: &str) -> Result<(), String> {
        let Some(tracked) = self
            .units
            .get(tag)
            .and_then(|unit| unit.unit_trackers.get(link))
            .and_then(|_| self.units.tracker_tags(tag, link).map(<[u32]>::to_vec))
        else {
            return Ok(());
        };
        if tracked.is_empty() {
            return Ok(());
        }
        let (_, layers) = self.catalog.record_layers("behavior", link)?;
        let validators: Vec<String> = links(&layers, "TrackingValidatorArray")?
            .into_values()
            .map(str::to_owned)
            .collect();
        let mut kept = Vec::with_capacity(tracked.len());
        for unit in tracked {
            if self.units.get(unit).is_none() {
                continue;
            }
            if !validators.is_empty() {
                let root = self.root_node(Context { caster: tag, source: tag, target: tag, node: 0 });
                let ctx = self.clone_node(Context { target: unit, ..root });
                let mut passes = true;
                for validator in &validators {
                    let mut visiting = BTreeSet::new();
                    if !self.validate(validator, ctx, &mut visiting)? {
                        passes = false;
                        break;
                    }
                }
                if !passes {
                    continue;
                }
            }
            kept.push(unit);
        }
        if let Some(state) = self.units.get_mut(tag).and_then(|unit| unit.unit_trackers.get_mut(link)) {
            if state.shared {
                if let Some(list) = self.units.shared_trackers.iter_mut().find(|list| list.link == link) {
                    list.tracked = kept;
                }
            } else {
                state.tracked = kept;
            }
        }
        Ok(())
    }

    /// `CValidatorIsUnitTracked` (`0xc31d80`): fails without a `BehaviorLink` (`+0xc0`) or a `TrackedUnit`
    /// (`+0xd8`); with a tracker of the link on the `TrackerUnit` (`+0xc8`, `0xa96400` class 2) it passes when
    /// the tracked unit's presence (`0xb200d0`) equals `Find` (`+0xb8`). Without one it reads a persistent
    /// shared list (`0xb1fa20`).
    fn validate_is_unit_tracked(&self, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        let Some(link) = field(fields, "BehaviorLink") else {
            return Ok(false);
        };
        let tracked = self.unit_selector(fields, "TrackedUnit", ctx)?;
        if self.units.get(tracked).is_none() {
            return Ok(false);
        }
        let tracker = self.unit_selector(fields, "TrackerUnit", ctx)?;
        let find = field(fields, "Find").is_some_and(|value| value != "0");
        Ok(self.units.tracker_tags(tracker, link).is_some_and(|tags| tags.contains(&tracked) == find))
    }

    /// `CValidatorCompareTrackedUnitsCount` (`0xc31a60`): fails without a `BehaviorLink` (`+0xc0`) or a
    /// `TrackerUnit` (`+0xc8`); otherwise compares (`Compare` `+0xb8`, EValueCompare 0x2bd4780; unsigned) the
    /// count of `0xc30640` with `Value` (`+0xbc`). Without `TrackedUnitValidatorArray` and `TrackedUnitFilters`
    /// the count is the tracker's list length (`0xb1fc20`) or, with no tracker, a persistent shared list's
    ///; with either, each unit is tested (`0xc2ff30`), not ported.
    fn validate_tracked_units_count(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        let Some(link) = field(fields, "BehaviorLink") else {
            return Ok(false);
        };
        let tracker = self.unit_selector(fields, "TrackerUnit", ctx)?;
        if self.units.get(tracker).is_none() {
            return Ok(false);
        };
        if !links(fields, "TrackedUnitValidatorArray")?.is_empty() || field(fields, "TrackedUnitFilters").is_some() {
            return Err(format!(
                "validator {id:?} (CValidatorCompareTrackedUnitsCount) needs the per-unit test 0xc2ff30"
            ));
        }
        let count = self.units.tracker_tags(tracker, link).map_or(0, |tags| tags.len()) as u64;
        let value = u64::from(integer(fields, "Value", 0)?);
        let operation = field(fields, "Compare").unwrap_or("Eq");
        Ok(effect_run::compare_validator(count, value, operation).unwrap_or(false))
    }

    fn modify_vitals(
        &mut self,
        id: &str,
        layers: &[&CatalogRecord],
        ctx: Context,
    ) -> Result<(), String> {
        require_default_flags(layers, "ResponseFlags")?;
        for node in layers
            .iter()
            .filter(|record| !record.id.starts_with("__default__:"))
            .flat_map(|record| record.nodes.iter())
        {
            let path = node.path.as_ref();
            if let Some(cost_field) = path.strip_prefix("Cost").filter(|rest| rest.is_empty() || rest.starts_with('.')) {
                // A `Cost` element and its children may only author the ported fields (attributes or elements).
                let names = node
                    .attributes
                    .iter()
                    .map(|(name, _)| name.as_ref())
                    .filter(|name| !name.eq_ignore_ascii_case("index") && !(cost_field.len() > 1 && name.eq_ignore_ascii_case("value")))
                    .chain((cost_field.len() > 1).then(|| &cost_field[1..]));
                let fraction = cost_field.eq_ignore_ascii_case(".Fraction");
                for name in names {
                    let ported: &[&str] = if fraction && name != "Fraction" {
                        &MODIFY_UNIT_COST_FRACTION_FIELDS
                    } else {
                        &MODIFY_UNIT_COST_FIELDS
                    };
                    if !ported.iter().any(|ported| ported.eq_ignore_ascii_case(name)) {
                        return Err(format!("effect {id:?} needs live evaluation of Cost.{name}"));
                    }
                }
                continue;
            }
            if !matches!(
                path,
                "" | "Chance"
                    | "ValidatorArray"
                    | "VitalArray"
                    | "VitalArray.Change"
                    | "VitalArray.ChangeFraction"
                    | "VitalArray.IsSet"
                    | "FacingLocation"
                    | "FacingLocation.Value"
                    | "FacingType"
                    // Read by `modify_unit_weapon` from the attributes of the element.
                    | "Weapon"
                    // Entry `+0x180`: 0xc4e3b0 does not read it, only the display of the change does.
                    | "FloaterCreation"
                    | "ImpactUnit"
                    | "ImpactUnit.Value"
                    | "ImpactUnit.Effect"
                    | "Name"
                    | "EditorCategories"
                    | "EditorComment"
            ) {
                return Err(format!(
                    "effect {id:?} needs live evaluation of {}",
                    node.path
                ));
            }
        }
        // 0xc4e3b0: the unit it modifies is `ImpactUnit` (`+0x150`); none ends the effect.
        let target = self.unit_selector(layers, "ImpactUnit", ctx)?;
        if self.units.get(target).is_none() {
            return Ok(());
        }
        let look_at = match (field(layers, "FacingType"), field(layers, "FacingLocation.Value").or_else(|| field(layers, "FacingLocation"))) {
            (None, None | Some("Unknown")) => None,
            (Some("LookAt"), Some("TargetPoint")) => Some(self.target_point(ctx)
                .or_else(|| self.units.get(ctx.target).map(|u| u.position))
                .ok_or_else(|| format!("{id} LookAt has no target point"))?),
            // The focus names no unit.
            (Some("LookAt"), Some("FocusPoint" | "FocusUnitOrPoint")) => self.focus(ctx).map(|[x, y, _]| Some([x, y]))
                .ok_or_else(|| format!("{id} LookAt has no focus"))?,
            other => return Err(format!("{id} needs 0xc4e3b0 facing selector {other:?}")),
        };
        self.modify_unit_cost(id, layers, ctx, target)?;
        self.modify_unit_weapon(id, layers, target)?;
        let Some(unit) = self.units.get_mut(target) else {
            return Ok(());
        };
        if let Some([x, y]) = look_at.filter(|&p| p != unit.position) {
            unit.facing = hots_replay_core::engine_math::atan2(
                x.wrapping_sub(unit.position[0]) as u32, unit.position[1].wrapping_sub(y) as u32,
            ) as i32;
        }
        for (slot, (name, maximum)) in [
            ("Life", unit.vitals.life_max),
            ("Shields", unit.vitals.shields_max),
            ("Energy", unit.vitals.energy_max),
        ]
        .into_iter()
        .enumerate()
        {
            let prefix = format!("VitalArray[{name}]");
            let read = |key| fixed(layers, &format!("{prefix}.{key}"), 0);
            let change = read("Change")?;
            let fraction = read("ChangeFraction")?;
            let set = field(layers, &format!("{prefix}.IsSet")) == Some("1");
            if change == 0 && fraction == 0 && !set {
                continue;
            }
            let max = maximum.unwrap_or_default();
            let amount = i64::from(change) + (i64::from(max) * i64::from(fraction) >> 12);
            if slot == 0 && (amount < 0 || set) {
                return Err(format!(
                    "effect {id:?} needs life damage or absolute-life handling"
                ));
            }
            let current = i64::from(unit.current_vitals[slot]);
            if !set && amount > 0 {
                unit.current_vitals[slot] =
                    (current + amount.min((i64::from(max) - current).max(0))) as i32;
            } else {
                let updated = if set { amount } else { current + amount };
                unit.current_vitals[slot] = updated.clamp(0, i64::from(max.max(0))) as i32;
            }
        }
        Ok(())
    }

    /// `0x9b5370(unit, head, 0, 0)` up to the attack ability's `vt+0x100` (`0xb8ecf0`, the scan). Level 0 scans
    /// nothing. Level 1, or a unit whose ability container `+0x140` has no attack ability (tag bit 1, seen set on
    /// exactly the units with a `CAbilAttack`), takes the attack ability `0x9b7990` unless its disable count `+0x34`
    /// is positive. Otherwise the abilities of class flag 0x40 (`0xaa5c00`; only the attack ability in the engine
    /// captures) answer `vt+0xe8` = `0xb8f1d0(abil, level, 0)`: 0 when its suppression `+0x31` plus the unit's
    /// `+0x4f` is positive or the unit is in behavior state Passive (`+0x148` bit 7, sim-host eternal 821-822 with
    /// HoldFire), else when no weapon of `+0x88` passes `0xbdd290` (its Disabled count `+0x55`; with a level above 1
    /// Options CanInitiateAttackOrder, else OnlyFireAtAttackOrderTarget refuses and OnlyFireWhileInAttackOrder needs a
    /// target), else AcquirePriority (`+0x208`); that must be at least the head's `+0x24` (0 here). With a head
    /// order this branch first tests its class (`vt+0`) and range, which is not ported.
    pub(super) fn scan_passes(&self, tag: u32, level: i32, ordered: bool) -> Result<bool, String> {
        let Some(unit) = self.units.get(tag) else { return Ok(false) };
        if level == 0 {
            return Ok(false);
        }
        let startup = self.view.startup;
        let attacks: Vec<String> = startup.unit_type_abilities(&unit.unit_type)?.into_iter()
            .filter(|link| startup.script_catalog.record_layers("abil", link).is_ok_and(|(class, _)| class == "CAbilAttack"))
            .collect();
        let [attack] = &attacks[..] else {
            return if attacks.is_empty() { Ok(false) } else {
                Err(format!("0x9b5370: {} has {} attack abilities (0xaa5c00 sorts them)", unit.unit_type, attacks.len()))
            };
        };
        if unit.ability_disables.get(attack).is_some_and(|&count| count > 0) {
            return if level == 1 { Ok(false) } else { Err(format!("0xb8f1d0: a disabled {attack}")) };
        }
        if level == 1 {
            return Ok(true);
        }
        if ordered {
            return Err(format!("0x9b5370: level {level} with a head order (its class and range test) is not ported"));
        }
        let attack_class = startup.script_catalog.record_class("abil", attack)?;
        let suppression = i32::from(unit.ability_suppression(attack, attack_class)) + i32::from(unit.modified("DisableAbils"));
        let passive = unit.buffs.values().flatten().filter(|stack| stack.state == 0)
            .any(|stack| stack.flags.get("Passive") == Some(&true));
        if suppression > 0 || passive {
            return Ok(false);
        }
        let mut armed = false;
        for link in super::type_change::weapons(self, &unit.unit_type)? {
            let (_, layers) = self.catalog.record_layers("weapon", &link)?;
            let slots = ScriptCatalog::array_slots(&layers, "Options")?;
            let option = |name: &str| slots.values().any(|slot| slot.attribute("index") == Some(name) && slot.attribute("value") == Some("1"));
            if option("Disabled") {
                continue;
            }
            if option("CanInitiateAttackOrder") || (!option("OnlyFireAtAttackOrderTarget") && !option("OnlyFireWhileInAttackOrder")) {
                armed = true;
                break;
            }
        }
        if !armed {
            return Ok(false);
        }
        let priority = startup.script_catalog.get("abil", attack, "AcquirePriority")?;
        let priority: u32 = priority.parse().map_err(|_| format!("{attack}: AcquirePriority {priority:?}"))?;
        Ok(priority & 0xff != 0)
    }

    /// `CEffectModifyUnit.Weapon` (`0xc4e3b0` after the costs -> `0x9b8660`): the cooldown of the unit's weapon of that
    /// link. `0x9ba2c0` finds it among the weapons of the unit's attack ability (`0xbbca20`); without it nothing
    /// happens. Seen in the engine: join loop 795, `+0x60` = 0x4000, bit 7 of `+0x50` set.
    fn modify_unit_weapon(&mut self, id: &str, layers: &[&CatalogRecord], target: u32) -> Result<(), String> {
        for element in ScriptCatalog::array_slots(layers, "Weapon")?.values() {
            let Some(link) = element.attribute("Weapon").filter(|link| !link.is_empty()) else { continue };
            for name in ["CooldownFraction", "Stall"] {
                if element.attribute(name).is_some_and(|value| parse_fixed(value) != Some(0)) {
                    return Err(format!("0x9b8660: effect {id:?} Weapon.{name}"));
                }
            }
            let amount = element.attribute("CooldownAmount").map_or(Ok(0), |value| {
                parse_fixed(value).ok_or_else(|| format!("effect {id:?} Weapon.CooldownAmount {value:?}"))
            })?.wrapping_shl(4);
            let operation = element.attribute("CooldownOperation").unwrap_or("Default");
            let operation = super::cooldown_list::Operation::parse(operation)
                .ok_or_else(|| format!("effect {id:?} Weapon.CooldownOperation {operation:?}"))?;
            let Some(kind) = self.units.get(target).map(|unit| unit.unit_type.clone()) else { return Ok(()) };
            if !super::type_change::weapons(self, &kind)?.iter().any(|own| own == link) {
                continue;
            }
            let unit = self.units.get_mut(target).expect("live unit");
            // 0xbdc820: +0x60, or 0 while bit 7 of +0x50 is clear.
            let left = unit.weapon_cooldowns.get(link).map_or(0, |&left| left.max(0));
            use super::cooldown_list::Operation;
            // The switch at 0x9b8824.
            let cooldown = match operation {
                Operation::Default | Operation::Add => left.wrapping_add(amount),
                Operation::Set => amount,
                Operation::Max => amount.max(left),
                Operation::Min => amount.min(left),
                // 0x9b8789: (amount / 16) * left >> 12, the amount rounded towards 0.
                Operation::Multiply => ((i64::from(amount / 16) * i64::from(left)) >> 12) as i32,
                Operation::Ignore => continue,
            };
            unit.weapon_cooldowns.insert(link.to_owned(), cooldown);
        }
        Ok(())
    }

    /// `CEffectModifyUnit.Cost` (`0xc4e3b0`, before the vitals): for each element of the dynamic array
    /// (`SEffectModifyUnitCost`, entry `+0xa0`, stride `0x60`) a cost (`SCost`, `0x5f83f0` zeroed, both players
    /// `+0xa8`/`+0xa9` = 16 and location mask `+0xaa` = `0x1f`) is filled and applied:
    /// - `0x98f410` reads the command of `Abil` (`"Link,Cmd"`); `0x9b7ba0` needs the link, its class
    ///   (`0x5e5400`, class table `0x3604290 + class * 0x2a48`), the class's cost function for the command
    ///   (`0xa27170`: `+0x60 + cmd * 0xa8`, read from the snapshot: `CAbilEffectInstant` (8) has two commands,
    ///   both `0xba49f0`) and the unit's instance of the ability (`0xaa5ad0(unit + 0x140)`). `0xba49f0` copies
    ///   `CAbilEffect.Cost` (`+0x18`, schema) when the command is below 2 (`EAbilEffectInstantCmd`: Execute 0,
    ///   Cancel 1). Without the ability `0x132f5d0` tries `Behavior` (`+0x18`), which must be empty here.
    /// - `0xaae2b0` scales by `Fraction` (`SCostFactor`, constructor zero; no XML `<SCostFactor>` default):
    ///   `Vital`/`VitalFraction` (`+0x4`/`+0x10`), `Charge.CountUse` (`+0x28`) and `Charge.TimeUse` (`+0x40`)
    ///   by `Charge`, `Cooldown.TimeUse` (`+0x5c`) by `Cooldown`; then `+0x28 += ChargeCountUse`,
    ///   `+0x40 += ChargeTimeUse`, `+0x5c += CooldownTimeUse`, `Cooldown.Operation` (`+0x58`) =
    ///   `CooldownOperation`; both players = `Player` (`0xa1e490`, zeroed `SEffectWhichPlayer`: Origin).
    /// - `0xaacd60` applies it at each location (behavior 4, ability 0, unit 1, player 2, global 3). A charge
    ///   is used where `Charge.Location` matches, its link is set and `CountMax > 0` or `CountUse != 0`
    ///   (`vt+8` / `0xb23740`); vital costs are `Vital + VitalFraction * vital >> 12` (`0xaaa720`). The
    ///   cooldown goes to `0xb77860` where `0xaacc60` accepts it: player not 16, `Cooldown.Location` matches,
    ///   link set, and with `TimeStart` 0 the operation must change something (Default/Add: time != 0;
    ///   Multiply: `time - 0x10000` above 15 unsigned; Min: below `i32::MAX`; Max: above 0; Set: always;
    ///   Ignore: never); last the cheat mask `[0x3635158]` (with `[0x3635108]`) must not hold the player.
    ///
    /// Links and locations come from the ability's layers, then the `default="1"` record of its class and of
    /// each parent class (the host trace `cd50` of `replay_join` loop 49 shows `Mount`'s cooldown at the
    /// unit: `CAbilEffect`'s default sets `Location="Unit"`), then the `<SCost>` structure default
    /// (`Abil/##id##`) and the constructor.
    ///
    /// The cost's unit (`+0x98`) is the effect's `ImpactUnit`. A cooldown at the location `Unit` goes to that
    /// unit's list (`0xaad0ac`: `0xb77860(unit)` -> `0xb25530`, see `cooldown_list`); at another location a cooldown
    /// is accepted only when it leaves the remaining time 0 and fires nothing (an accepted operation whose time is
    /// not positive, or Multiply / Ignore), since those lists are not ported. Charge uses and vital costs fail
    /// closed. In `cd50` neither hero's list was created by this call and nothing else left the cost pages.
    fn modify_unit_cost(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context, target: u32) -> Result<(), String> {
        let slots = ScriptCatalog::array_slots(layers, "Cost")?;
        for slot in slots.keys() {
            let read = |name: &str| field(layers, &format!("Cost[{slot}].{name}"));
            if read("Behavior").is_some() {
                return Err(format!("effect {id:?} needs Cost Behavior (0x132f5d0)"));
            }
            let Some(abil) = read("Abil") else {
                continue;
            };
            let (link, command) = abil.split_once(',').unwrap_or((abil, ""));
            let command = command.trim();
            if self.catalog.contains("Abil", link) != Some(true) {
                return Err(format!("effect {id:?} Cost names unknown ability {link:?}"));
            }
            let (class, abil_layers) = self.catalog.record_layers("Abil", link)?;
            if !matches!(class, "CAbilEffectInstant" | "CAbilEffectTarget") {
                return Err(format!(
                    "effect {id:?} Cost of {link} needs the {class} cost function (0x3604290 + class * 0x2a48 + 0x60)"
                ));
            }
            if !matches!(command, "Execute" | "Cancel") {
                return Err(format!("effect {id:?} Cost of {link} needs command {command:?}"));
            }
            let abil_field = |path: &str| -> Result<Option<String>, String> {
                self.class_chain_field("ability", class, &abil_layers, path, link)
            };
            let abil_fixed = |path: &str| -> Result<i32, String> {
                abil_field(path)?.map_or(Ok(0), |value| {
                    parse_fixed(&value).ok_or_else(|| format!("ability {link} {path}: invalid value {value:?}"))
                })
            };
            let fraction = |name: &str| -> Result<i32, String> {
                read(&format!("Fraction.{name}")).map_or(Ok(0), |value| {
                    parse_fixed(value).ok_or_else(|| format!("effect {id:?} Cost Fraction.{name}: {value:?}"))
                })
            };
            let effect_fixed = |name: &str| -> Result<i32, String> {
                read(name).map_or(Ok(0), |value| {
                    parse_fixed(value).ok_or_else(|| format!("effect {id:?} Cost {name}: {value:?}"))
                })
            };
            let scale = |value: i32, factor: i32| (i64::from(value) * i64::from(factor) >> 12) as i32;
            // 0xa1e490 with Origin: the root's origin is the context's caster (see `effect_player`).
            let player = self
                .units
                .get(ctx.caster)
                .map_or(16, |unit| if unit.owner <= 15 { unit.owner } else { 16 });
            if player == 16 {
                continue;
            }
            for (index, vital) in ["Life", "Shields", "Energy"].into_iter().enumerate() {
                let flat = scale(abil_fixed(&format!("Cost.Vital[{vital}]"))?, fraction(&format!("Vital[{vital}]"))?);
                let part = scale(
                    abil_fixed(&format!("Cost.VitalFraction[{vital}]"))?,
                    fraction(&format!("VitalFraction[{vital}]"))?,
                );
                if flat != 0 || part != 0 {
                    return Err(format!("effect {id:?} Cost of {link} needs vital cost {index} (0xaaa720)"));
                }
            }
            let charge_link = abil_field("Cost.Charge.Link")?.unwrap_or_default();
            let count_max = abil_fixed("Cost.Charge.CountMax")?;
            let count_use = scale(abil_fixed("Cost.Charge.CountUse")?, fraction("Charge")?)
                .wrapping_add(effect_fixed("ChargeCountUse")?);
            if !charge_link.is_empty() && (count_max > 0 || count_use != 0) {
                return Err(format!("effect {id:?} Cost of {link} needs charges (vt+8 / 0xb23740)"));
            }
            let cooldown_link = abil_field("Cost.Cooldown.Link")?.unwrap_or_default();
            // SCooldown.TimeStart / TimeUse and SEffectModifyUnitCost.CooldownTimeUse are CGameTime: game loops in
            // 20.12 (`fixed << 4`), the unit the list counts down by 0x1000 a loop.
            let time_start = abil_fixed("Cost.Cooldown.TimeStart")?.wrapping_shl(4);
            let time = scale(abil_fixed("Cost.Cooldown.TimeUse")?.wrapping_shl(4), fraction("Cooldown")?)
                .wrapping_add(effect_fixed("CooldownTimeUse")?.wrapping_shl(4));
            let operation = read("CooldownOperation").unwrap_or("Default");
            let location = abil_field("Cost.Cooldown.Location")?.unwrap_or_default();
            let accepted = !cooldown_link.is_empty()
                && (time_start != 0
                    || match operation {
                        "Default" | "Add" => time != 0,
                        "Multiply" => (time as u32).wrapping_sub(0x10000) > 0xf,
                        "Min" => time < i32::MAX,
                        "Max" => time > 0,
                        "Set" => true,
                        "Ignore" => false,
                        other => return Err(format!("effect {id:?} Cost CooldownOperation {other:?}")),
                    });
            let stays_zero = match operation {
                "Multiply" | "Ignore" => true,
                _ => time <= 0,
            };
            if !accepted {
                continue;
            }
            // 0xaacd60: each location in turn; 0xaacc60 (location 1) accepts a cost of the location Unit.
            if location == "Unit" {
                let operation = super::cooldown_list::Operation::parse(operation)
                    .ok_or_else(|| format!("effect {id:?} Cost CooldownOperation {operation:?}"))?;
                let unit = self.units.get_mut(target).ok_or("CEffectModifyUnit cost without its unit")?;
                unit.cooldowns.apply(&cooldown_link, operation, time);
            } else if !stays_zero {
                return Err(format!(
                    "effect {id:?} Cost of {link} sets cooldown {cooldown_link} at {location:?} to {time}: that list (0xb77860) is not ported"
                ));
            }
        }
        Ok(())
    }

    /// The first value of `path` in `layers`, then in the `default="1"` records of `class` and its parent
    /// classes (`RECORD_PARENTS`, as the engine applies them), then the XML structure default and the
    /// constructor (`ScriptCatalog::structure_default` / `constructor_default`); `##id##` becomes `id`.
    fn class_chain_field(
        &self,
        family: &str,
        class: &str,
        layers: &[&CatalogRecord],
        path: &str,
        id: &str,
    ) -> Result<Option<String>, String> {
        let expand = |value: &str| value.replace("##id##", id);
        if let Some(value) = layers.iter().rev().find_map(|record| script_field(record, path)) {
            return Ok(Some(expand(value)));
        }
        let records = self
            .catalog
            .records
            .get(family)
            .ok_or_else(|| format!("no {family} catalog"))?;
        let mut current = class;
        loop {
            let default = records.get(format!("__default__:{current}").as_str()).into_iter().flatten();
            if let Some(value) = default.rev().find_map(|record| script_field(record, path)) {
                return Ok(Some(expand(value)));
            }
            match catalog_struct_generated::RECORD_PARENTS.binary_search_by(|(child, _)| (*child).cmp(current)) {
                Ok(index) => current = catalog_struct_generated::RECORD_PARENTS[index].1,
                Err(_) => break,
            }
        }
        Ok(self
            .catalog
            .structure_default(class, path)
            .or_else(|| self.catalog.constructor_default(class, path))
            .map(expand))
    }

    /// The behavior count of `0xc7b6b0`: the query `0xa5a080` adds, for every behavior the match
    /// functor `0xc7b990` accepts, its stacks that pass the selector functor `0xc7ba80` (`vt+0x60`).
    /// `casters` are the resolved `ExcludeCasterUnit` / `RequireCasterUnit` units (`None` = unset).
    fn behavior_count(
        &self,
        unit: &Unit,
        behavior: Option<&str>,
        category: Option<&str>,
        casters: (Option<Option<u32>>, Option<Option<u32>>),
    ) -> Result<usize, String> {
        let caster_passes = |caster: u32| {
            let caster = self.units.get(caster).map(|_| caster);
            casters.0.is_none_or(|excluded| excluded != caster)
                && casters.1.is_none_or(|required| required == caster)
        };
        let mut count = unit
            .buffs
            .iter()
            .filter(|(id, _)| behavior.is_none_or(|name| id.as_str() == name))
            .map(|(_, stacks)| {
                stacks
                    .iter()
                    .filter(|stack| {
                        // CBehaviorBuff::count (0xc1abf0): +0x3e/+0x3f in
                        // the list payload must both be clear before testing
                        // the caster. Disabled stacks do not contribute.
                        stack.state == 0 && category
                            .is_none_or(|category| stack.categories.get(category) == Some(&true))
                            && caster_passes(stack.caster)
                    })
                    .count()
            })
            .sum::<usize>();
        for link in unit_type_behavior_links(self.catalog, unit)? {
            let id = link.as_str();
            if behavior.is_some_and(|name| id != name) { continue; }
            if unit.buffs.contains_key(id) || self.catalog.contains("behavior", id) != Some(true) {
                continue;
            }
            let (class, layers) = self.catalog.record_layers("behavior", id)?;
            // Type buffs are added with the unit (0xa40340) and kept in `buffs`: one missing there was removed.
            if class == "CBehaviorBuff" {
                continue;
            }
            if category.is_none_or(|category| {
                field(&layers, &format!("BehaviorCategories[{category}]")) == Some("1")
            }) {
                if casters != (None, None) {
                    return Err(format!("behavior {id:?} needs its class count vt+0x60 with caster selectors (0xc7ba80)"));
                }
                count += 1;
            }
        }
        Ok(count)
    }

    pub(super) fn validate(
        &self,
        id: &str,
        ctx: Context,
        visiting: &mut BTreeSet<String>,
    ) -> Result<bool, String> {
        // A link to an absent entry resolves to no validator object; 0xa256e0 passes a null
        // validator (`cmp [rdx], 0` -> result 0). Core class defaults rely on this:
        // CEffectApplyBehavior inherits `ValidatorArray = ##id##TargetFilters`.
        if self.catalog.contains("validator", id) == Some(false) {
            return Ok(true);
        }
        if visiting.len() >= 64 || !visiting.insert(id.to_owned()) {
            return Err(format!("validator cycle at {id:?}"));
        }
        let result = self.validate_one(id, ctx, visiting);
        visiting.remove(id);
        result
    }

    /// The impact unit of `CEffectEnumArea` (`0xc44b70`, `0xa25d10`).
    fn enum_area_impact(&self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<u32, String> {
        for path in [
            "ImpactLocation.Effect", "ImpactLocation.History", "ImpactLocation.LineDashType",
            "ImpactLocation.MousePosPlayer.Effect", "ImpactLocation.MousePosPlayer.Value",
            "ImpactLocation.PostProjectionOffsetScale", "ImpactLocation.ProjectionSourceEffect",
            "ImpactLocation.ProjectionSourceValue", "ImpactLocation.ProjectionTargetEffect",
            "ImpactLocation.ProjectionTargetValue",
        ] {
            if field(layers, path).is_some() {
                return Err(format!("CEffectEnumArea {id:?} {path}: needs 0xa25d10 location resolution"));
            }
        }
        for path in [
            "ImpactLocation.ProjectionAngle", "ImpactLocation.ProjectionDistanceScale",
            "ImpactLocation.ProjectionMultiplier", "ImpactLocation.ProjectionOffset.X",
            "ImpactLocation.ProjectionOffset.Y", "ImpactLocation.ProjectionOffset.Z", "ImpactLocation.UsesLineDash",
        ] {
            if fixed(layers, path, 0)? != 0 {
                return Err(format!("CEffectEnumArea {id:?} {path}: needs 0xa25d10 location resolution"));
            }
        }
        let location = field(layers, "ImpactLocation.Value")
            .or_else(|| field(layers, "ImpactLocation"))
            .unwrap_or("TargetUnitOrPoint"); // Core EffectData class default.
        let tag = match location {
            "TargetUnit" | "TargetUnitOrPoint" | "TargetPoint" => ctx.target,
            "CasterUnit" | "CasterUnitOrPoint" | "CasterPoint" => ctx.caster,
            "SourceUnit" | "SourceUnitOrPoint" | "SourcePoint" => ctx.source,
            _ => return Err(format!("CEffectEnumArea {id:?} ImpactLocation {location:?}: needs 0xa25d10 location resolution")),
        };
        if tag == 0 && matches!(location, "TargetPoint" | "TargetUnitOrPoint") && self.target_point(ctx).is_some() {
            return Ok(0);
        }
        if self.units.get(tag).is_none() {
            return Err(format!("CEffectEnumArea {id:?} ImpactLocation: needs 0xa25d10 point context"));
        }
        Ok(tag)
    }

    /// `0xc49a40`, the class check of `CEffectEnumArea`: the impact location (`0xa25d10`), its unit
    /// (`0xc44b70`) not `+0x41 & 0x10` nor `+0x4c > 0` along its `+0x28` links (`0x68c990`), the validators
    /// (`0xa25600`) and, with `MinCount` (`+0x5cd0`), a first search (`0xc45510`, `0xc49330`).
    fn enum_area_check(&self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        let impact = self.enum_area_impact(id, layers, ctx)?;
        if self.units.get(impact).is_some_and(|unit| unit.grid_flags() & 8 != 0) {
            return Err(format!("CEffectEnumArea {id:?} ImpactLocation: needs 0x68c990 impact unit state"));
        }
        if integer(layers, "MinCount", 0)? != 0 {
            return Err(format!("CEffectEnumArea {id:?} MinCount: needs 0xc49a40 preliminary search"));
        }
        Ok(true)
    }

    /// `0xc45ff0` `CEffectEnumArea`. `0xb2f0c0` answers the impact unit by `ResponseFlags` bits 0 / 1;
    /// `0x97af80` takes the next number of the game object's counter `+0x9c` (hashed by the sync word
    /// `+0x10`, `0x975640`); `0xc48870` prepares the search and
    /// `0xc45da0` / `0xc49330` search and run the areas' effects; `0xc44f50` makes the revealer
    /// (`RevealerParams.Duration > 0`).
    ///
    /// The search (`0xc48870`): each area's reach is `max(0, Radius + node u16 +0x258 × RadiusBonus)` (the
    /// node's `+0x278` override is 0x80000000 from `0xa1c460`), a rectangle (both sides > 0) its half
    /// diagonal, a polygon (`Procedural` or vertices) its farthest vertex; the search radius is the largest
    /// reach plus, with `ExtendByUnitRadius` (`+0x2a8` bit 1), the impact unit's radius (record `+0xf0`, `+0xf4`
    /// when `+0x39 & 6`), plus `+0x44` (0). The center is the impact point (launch with `CenterAtLaunch`) plus
    /// `AreaRelativeOffset` turned by the facing. `0xc49330` searches the grid (`0x9a8450`) with the
    /// `SearchFilters` for the player of the caster (`0x9aa540([ctx + 0x50] + 0x288)` → `0x63d5c0`), like the
    /// validator search ([`SearchView::circle_units`]); every unit found then gets the per-area test `0xc46aa0`.
    fn enum_area(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<(), String> {
        require_default_flags(layers, "ResponseFlags")
            .map_err(|_| format!("CEffectEnumArea {id:?} ResponseFlags: needs 0xb2f0c0 unit responses"))?;
        let impact = self.enum_area_impact(id, layers, ctx)?;
        self.units.next_effect_number();
        let mut excluded_units = BTreeSet::new();
        if !ScriptCatalog::array_slots(layers, "IncludeArray")?.is_empty() {
            return Err(format!("CEffectEnumArea {id:?}: needs explicit includes"));
        }
        for node in ScriptCatalog::array_slots(layers, "ExcludeArray")?.values() {
            if node.attribute("History").is_some() || node.attribute("Effect").is_some() {
                return Err(format!("CEffectEnumArea {id:?}: needs exclusion history"));
            }
            let tag = match node.attribute("Value") {
                Some("Target") => ctx.target,
                Some("Caster") => ctx.caster,
                Some("Source") => ctx.source,
                other => return Err(format!("CEffectEnumArea {id:?}: exclusion {other:?}")),
            };
            excluded_units.insert(tag);
        }
        if enum_area_has_nested_array(layers, "TargetSorts.SortArray")? {
            return Err(format!("CEffectEnumArea {id:?} TargetSorts: needs 0xb9f3e0 target sorting"));
        }
        if integer(layers, "RecycleCount", 0)? != 0 {
            return Err(format!("CEffectEnumArea {id:?} RecycleCount: needs 0xc49330 result recycling"));
        }
        if field(layers, "ResultsTrackingEffect").is_some() {
            return Err(format!("CEffectEnumArea {id:?} ResultsTrackingEffect: needs 0xc45be0 effect history"));
        }
        let duration = fixed(layers, "RevealerParams.Duration", 0)?;
        let offset = [fixed(layers, "AreaRelativeOffset.X", 0)?, fixed(layers, "AreaRelativeOffset.Y", 0)?];
        let mut search_flags = BTreeMap::new();
        for node in layers.iter().flat_map(|record| record.nodes.iter()) {
            if node.path.as_ref() == "SearchFlags" {
                let name = node.attribute("index").unwrap_or_default();
                let set = match node.attribute("value") {
                    Some("0") => false,
                    Some("1") => true,
                    _ => return Err(format!("CEffectEnumArea {id:?} SearchFlags {name:?}: needs 0xc48870 flag decoding")),
                };
                search_flags.insert(name, set);
            }
        }
        let mut extend = false;
        for (name, set) in search_flags {
            match name {
                _ if !set => {}
                "ExtendByUnitRadius" => extend = true,
                // OffsetAreaByAngle only turns the areas in the per-unit test 0xc46aa0.
                "OffsetAreaByAngle" => {}
                "SameCliff" => return Err(format!("CEffectEnumArea {id:?} SearchFlags.SameCliff: needs 0xb663d0 terrain height")),
                "UseSharedCount" => return Err(format!("CEffectEnumArea {id:?} SearchFlags.UseSharedCount: needs 0xc45da0 effect chain result count")),
                "DoActorSearch" => {} // actor notifications are presentation only

                _ => return Err(format!("CEffectEnumArea {id:?} SearchFlags {name:?}: needs 0xc48870 search setup")),
            }
        }
        let mut areas = Self::enum_area_entries(self.catalog, id, layers)?;
        if let Some(&length) = self.node_lengths.borrow().get(&ctx.node) {
            // 0xc480c0, 0xc48870: `+0x274` stands for the height of a rectangle, `+0x278` for the radius of a disk.
            for area in &mut areas {
                let Some(size) = &mut area.rectangle else {
                    return Err(format!("CEffectEnumArea {id:?}: needs the missile distance 0xb3bba0 +0x278 as radius"));
                };
                size[1] = length;
            }
        }
        if areas.is_empty() {
            return Ok(());
        }
        let mut remaining = enum_area_max_count(id, "MaxCount", field(layers, "MaxCount"))?;
        let center = self.units.get(impact);
        let extension = if let Some(center) = center.filter(|_| extend) {
            if !center.is_alive() {
                return Err(format!("CEffectEnumArea {id:?} SearchFlags.ExtendByUnitRadius: needs 0xc48870 dead impact radius"));
            }
            center.radius() as i32
        } else {
            0
        };
        let [x, y, height] = self.unit_place(impact).or_else(|| self.target_place(ctx)).ok_or("missing area center")?;
        let mut center = [x, y];
        let mut angle = 0;
        if offset != [0, 0] || areas.iter().any(|area| area.rectangle.is_some()) {
            let unit = |tag| self.units.get(tag).map(|unit| (unit.position, unit.facing)).ok_or("area launch unit missing");
            let (from, facing) = match field(layers, "LaunchLocation.Value").or_else(|| field(layers, "LaunchLocation")) {
                Some("OriginPoint") => self.origin(ctx).map(|origin| ([origin.point[0], origin.point[1]], origin.facing))
                    .ok_or("area launch without its origin")?,
                Some("CasterPoint" | "CasterUnit") => unit(ctx.caster)?,
                Some("SourcePoint" | "SourceUnit") => unit(ctx.source)?,
                other => return Err(format!("{id}: unsupported area launch location {other:?}")),
            };
            angle = if center == from {
                facing
            } else {
                hots_replay_core::engine_math::atan2(center[0].wrapping_sub(from[0]) as u32,
                    from[1].wrapping_sub(center[1]) as u32) as i32
            };
            let sin = self.view.startup.sin_table.as_ref().ok_or("area rotation needs sine table")?;
            let shift = rotate_area(sin, offset, angle);
            center = std::array::from_fn(|i| center[i].wrapping_add(shift[i]));
        }
        let radius = areas.iter().fold(0, |radius, area| {
            let reach = area.rectangle.map_or(area.radius, |[w, h]| {
                hots_replay_core::engine_math::distance(0, 0, w, h) / 2
            });
            radius.max(reach)
        }).wrapping_add(extension);
        // The broad phase saturates at the all-cells sentinel like UnitGroupSearch.
        // 0xc46aa0 still tests each area's original radius.
        let radius = radius.min(SEARCH_LIMIT);
        let caster = self
            .units
            .get(ctx.caster)
            .ok_or_else(|| format!("CEffectEnumArea {id:?} SearchFilters: needs 0x63d5c0 context player"))?;
        if caster.grid_flags() & 8 != 0 {
            return Err(format!("CEffectEnumArea {id:?} SearchFilters: needs 0x9aa540 caster state"));
        }
        let filters = field(layers, "SearchFilters").unwrap_or("-;-");
        let (required, excluded) = filters.split_once(';').ok_or("invalid search filter expression")?;
        let mut bits = [0u64; 2];
        for (slot, names) in [required, excluded].into_iter().enumerate() {
            for name in names.split(',').filter(|name| !name.is_empty() && *name != "-") {
                let bit = self.view.filter_bit(name).ok_or_else(|| format!("unknown target filter {name:?}"))?;
                bits[slot] |= 1 << bit;
            }
        }
        // 0x9aa540 drops the caster unit itself for excluded bit 0 (0x9a8d20) and bit 48 (0x9a8d00).
        if bits[1] & (1 << 48) != 0 {
            return Err(format!("CEffectEnumArea {id:?}: needs 0x9a8d00 creator exclusion"));
        }
        let owner = caster.owner;
        let found = self.view.circle_units(
            self.units,
            center,
            radius,
            Some((bits[0], bits[1])),
            u32::from(caster.owner),
            "",
            0,
        ).map_err(|error| format!("CEffectEnumArea {id:?} SearchFilters: needs 0xc49330 grid search ({error})"))?;
        if duration > 0 {
            let flags: Vec<_> = layers.iter().flat_map(|r| r.nodes.iter())
                .filter(|n| n.path.as_ref() == "RevealerParams.RevealFlags" && n.attribute("value") == Some("1"))
                .map(|n| n.attribute("index")).collect();
            if flags != [Some("Unfog")] {
                return Err(format!("0xc44f50 {id} unsupported reveal flags {flags:?}"));
            }
            for path in ["HeightMap", "DetectFilters", "RadarFilters"] {
                if field(layers, &format!("RevealerParams.{path}")).is_some() {
                    return Err(format!("0xc44f50 {id} RevealerParams.{path}"));
                }
            }
            if extension != 0 {
                return Err(format!("0xc44f50 {id}: a revealer of an extended area"));
            }
            let expansion = fixed(layers, "RevealerParams.ShapeExpansion", 0)?;
            let sin = self.view.startup.sin_table.as_ref().ok_or("revealer rotation needs sine table")?;
            for area in &areas {
                let size = area.rectangle.ok_or_else(|| format!("0xc44f50 {id} non-rectangle revealer"))?;
                // 0xaed0d0 tests the size without the expansion.
                if size.iter().all(|n| *n > 0) {
                    // 0xaec220: the corners around the location, turned by the angle.
                    let [w, h] = size.map(|n| (n >> 1).wrapping_add(expansion));
                    let points = [[-w, -h], [w, -h], [w, h], [-w, h]].map(|corner| rotate_area(sin, corner, angle));
                    let size = size.map(|n| n.wrapping_add(expansion.wrapping_mul(2)));
                    let region = super::region::Region::search_rectangle(center, size,
                        |p| rotate_area(sin, p, angle.wrapping_neg()));
                    // 0xc48870: the offset keeps the height above the ground.
                    let z = height.wrapping_add(self.ground(center)[2]).wrapping_sub(self.ground([x, y])[2]);
                    let mut location = Vec::with_capacity(30);
                    super::xray_words::write_location(&mut location, [center[0], center[1], z], None, true);
                    let location = location.try_into().map_err(|_| "0xb5f770: the size of a location")?;
                    self.units.revealers.add_rectangle(owner, location, points.to_vec(), region, duration << 4);
                }
            }
        }
        let mut lists = vec![Vec::new(); areas.len()];
        for tag in found {
            if bits[1] & 1 != 0 && tag == ctx.caster { continue; }
            if excluded_units.contains(&tag) { continue; }
            let target = Context { target: tag, ..ctx };
            if let Some(index) = self.enum_area_match(id, target, center, angle, extension, &areas)? {
                lists[index].push(tag);
            }
        }
        // 0xc45da0 spends both budgets on each list entry, even when the update gate or the child skips it.
        for (area, tags) in areas.into_iter().zip(lists) {
            let limit = area.max_count.min(remaining);
            for tag in tags.into_iter().take(limit as usize) {
                remaining -= 1;
                if let Some(effect) = area.effect {
                    self.enum_area_run_child(id, effect, Context { target: tag, ..ctx })?;
                }
            }
        }
        Ok(())
    }

    /// Circular `SEffectEnumArea` entries in engine index order (`0xc48870`, `0xc45b30`, `0x620100` → `0x61fff0`).
    fn enum_area_entries<'a>(catalog: &'a ScriptCatalog, id: &str, layers: &[&CatalogRecord]) -> Result<Vec<EnumAreaEntry<'a>>, String> {
        let slots = ScriptCatalog::array_slots(layers, "AreaArray")?;
        let mut entries = Vec::with_capacity(slots.len());
        for (&slot, index) in slots.keys().zip(0..) {
            if slot != index {
                return Err(format!("CEffectEnumArea {id:?} AreaArray[{slot}]: needs 0xc46aa0 sparse area entries"));
            }
            let path = format!("AreaArray[{slot}]");
            let area = |name| catalog.get("effect", id, &format!("{path}.{name}"))
                .ok().filter(|value| !value.is_empty());
            let fixed_of = |name, default| -> Result<i32, String> {
                area(name).map_or(Ok(default), |value| {
                    parse_fixed(value).ok_or_else(|| format!("invalid CEffectEnumArea {id:?} {path}.{name} {value:?}"))
                })
            };
            if !matches!(area("Procedural"), None | Some("0"))
                || !ScriptCatalog::array_slots(layers, &format!("{path}.VertexArray"))?.is_empty()
            {
                return Err(format!("CEffectEnumArea {id:?} {path}: needs 0xc47d30 polygon test"));
            }
            for name in ["Radius", "InnerRadius", "RectangleWidth", "RectangleHeight"] {
                if enum_area_has_nested_array(layers, &format!("{path}.{name}.AccumulatorArray"))? {
                    return Err(format!("CEffectEnumArea {id:?} {path}.{name}: needs 0x71beb0 accumulators"));
                }
            }
            let size = [fixed_of("RectangleWidth", 0)?, fixed_of("RectangleHeight", 0)?];
            let rectangle = (size[0] > 0 && size[1] > 0).then_some(size);
            if rectangle.is_some() && fixed_of("Angle", 0)? != 0 {
                return Err(format!("{id}: rotated rectangle with an additional area angle"));
            }
            for name in ["RadiusBonus", "InnerRadiusBonus"] {
                if fixed_of(name, 0)? != 0 {
                    return Err(format!("CEffectEnumArea {id:?} {path}.{name}: needs 0xc47080 context count scaling"));
                }
            }
            let arc = area("Arc").map_or(Ok(0x8000), |value| {
                hots_replay_core::catalog_value::fangle(value)
                    .ok_or_else(|| format!("invalid CEffectEnumArea {id:?} {path}.Arc {value:?}"))
            })?;
            if arc < 0x8000 {
                return Err(format!("CEffectEnumArea {id:?} {path}.Arc: needs 0xc46e60 arc test"));
            }
            entries.push(EnumAreaEntry {
                rectangle,
                radius: fixed_of("Radius", 0)?,
                inner_radius: fixed_of("InnerRadius", 0)?,
                candidate_radius_multiplier: fixed_of("CandidateRadiusMultiplier", 0x1000)?,
                max_count: enum_area_max_count(id, &format!("{path}.MaxCount"), area("MaxCount"))?,
                effect: area("Effect"),
            });
        }
        Ok(entries)
    }

    /// First area whose shape and child effect both accept the candidate (`0xc46aa0`, `0xc47080`, `0xc48f50`).
    fn enum_area_match(
        &self,
        id: &str,
        ctx: Context,
        [cx, cy]: [i32; 2],
        angle: i32,
        extension: i32,
        areas: &[EnumAreaEntry<'_>],
    ) -> Result<Option<usize>, String> {
        let unit = self.units.get(ctx.target).expect("search yields live handles");
        if !unit.is_alive() {
            return Err(format!("CEffectEnumArea {id:?} AreaArray: needs 0xc47080 dead candidate radius"));
        }
        if self.view.unit_has_footprint(&unit.unit_type)? {
            // 0xc47080 -> 0xc47280. In a full disk the outer reach
            // intersects the footprint itself, not the unit's radius.
            let shape = self.view.startup.unit_footprint_shape(&unit.unit_type, unit.footprint.as_deref())?;
            for (index, area) in areas.iter().enumerate() {
                if area.rectangle.is_some() || area.inner_radius != 0 || area.candidate_radius_multiplier != 0x1000 {
                    return Err(format!("0xc47280: {id} needs annular or scaled footprint testing"));
                }
                let reach = area.radius.wrapping_add(extension).max(0);
                if hots_replay_core::navmesh_planner::footprint_within(
                    &shape, (unit.position[0], unit.position[1]), (cx, cy), reach,
                ) && self.enum_area_child_valid(id, area.effect, ctx)? {
                    return Ok(Some(index));
                }
            }
            return Ok(None);
        }
        // 0x992800 shifts the two products separately before adding them.
        let distance = enum_area_square(cx.wrapping_sub(unit.position[0]))
            .wrapping_add(enum_area_square(cy.wrapping_sub(unit.position[1])));
        for (index, area) in areas.iter().enumerate() {
            let hit = if let Some(size) = area.rectangle {
                let sin = self.view.startup.sin_table.as_ref().ok_or("rectangle needs sine table")?;
                let local = rotate_area(sin, [unit.position[0].wrapping_sub(cx), unit.position[1].wrapping_sub(cy)],
                    angle.wrapping_neg());
                let radius = ((i64::from(unit.radius()) * i64::from(area.candidate_radius_multiplier)) >> 12) as i32;
                rectangle_hits(local, size, extension, radius)
            } else {
                enum_area_circle_contains(area, extension, unit.radius() as i32, distance)
            };
            if hit && self.enum_area_child_valid(id, area.effect, ctx)?
            {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    /// Both 0xc3d6d0 (preflight) and 0xc3c9f0 (execution) apply the same
    /// selectors. Preflight must not consume stacks or dispatch change events.
    fn removable_behavior(&self, id: &str, layers: &[&CatalogRecord], target: u32, ctx: Context)
        -> Result<Option<(String, Option<u32>)>, String> {
        // 0xc3c9f0 passes two functors to 0xa59030. The behavior one (0xc3c230) matches a behavior when
        // any of its tests holds: the category mask (effect +0xc & record +0x160), the class (+0x14, off
        // at -1), the link (+0x18) or the alignment (+0x140: 1..4 = Neutral/Positive/Negative/Any; None
        // and Unknown match nothing). The stack one (0xc3bfe0) checks ExcludeOriginPlayer,
        // ExcludeCasterUnit, RequireOriginPlayer and RequireCasterUnit, each off when its selector is
        // -1. Every enum registration table puts "Unknown" at -1 (EClassIdCBehavior 0x2bee0b0,
        // EEffectUnit 0x2bd4ca0, EEffectRemoveBehaviorAlignment 0x2bf96f0, all registered with their
        // names).
        let behavior = field(layers, "BehaviorLink");
        let mut categories = BTreeMap::new();
        for node in layers.iter().flat_map(|record| record.nodes.iter()) {
            if node.path.as_ref() == "BehaviorCategories" {
                let name = node.attribute("index").ok_or("behavior category has no index")?;
                categories.insert(name, node.attribute("value").is_some_and(|value| value != "0"));
            }
        }
        match field(layers, "BehaviorClass") {
            None | Some("CBehaviorUnknown") => {}
            Some(class) => {
                return Err(format!(
                    "effect {id:?} needs a BehaviorClass {class} filter"
                ))
            }
        }
        match field(layers, "BehaviorAlignment") {
            None | Some("Unknown" | "None") => {}
            Some(alignment) => {
                return Err(format!(
                    "effect {id:?} needs a BehaviorAlignment {alignment} filter"
                ))
            }
        }
        for selector in [
            "ExcludeOriginPlayer",
            "ExcludeCasterUnit",
            "RequireOriginPlayer",
        ] {
            match field(layers, selector)
                .or_else(|| field(layers, &format!("{selector}.Value")))
            {
                Some("Unknown") => {}
                value => {
                    return Err(format!(
                        "effect {id:?} needs a {selector} {value:?} stack filter"
                    ))
                }
            }
        }
        let Some(unit) = self.units.get(target) else {
            return Ok(None);
        };
        let required = match field(layers, "RequireCasterUnit").or_else(|| field(layers, "RequireCasterUnit.Value")) {
            Some("Unknown") => None,
            Some(_) => Some(self.unit_selector(layers, "RequireCasterUnit", ctx)?),
            None => return Err(format!("effect {id:?} missing RequireCasterUnit default")),
        };
        let matching: Vec<String> = unit
            .buffs
            .iter()
            .filter(|(_, stacks)| stacks.iter().any(|s| required.is_none_or(|tag| s.caster == tag)))
            .filter(|(name, stacks)| {
                behavior == Some(name.as_str())
                    || stacks.first().is_some_and(|stack| {
                        stack.categories.iter().any(|(category, &on)| {
                            on && categories.get(category.as_str()) == Some(&true)
                        })
                    })
            })
            .map(|(name, _)| name.clone())
            .collect();
        if matching.len() > 1 {
            // 0xa59030 walks the unit's behavior list (0xb9c000) in list order, and its remaining
            // count is shared between the behaviors.
            return Err(format!(
                "effect {id:?} matches {} behaviors and needs the behavior list order",
                matching.len()
            ));
        }
        Ok(matching.into_iter().next().map(|name| (name, required)))
    }

    /// `0xc48f50` tests the area's Effect through `0xb30eb0` → `0xb31100` before adding the target to a list.
    /// This path uses the class check without a chance roll or child execution.
    fn enum_area_child_valid(&self, id: &str, child: Option<&str>, ctx: Context) -> Result<bool, String> {
        let Some(child) = child else {
            return Ok(true);
        };
        // 0x5f1510: a link to an absent entry (no catalog index) skips the test and accepts the candidate.
        if self.catalog.contains("effect", child) == Some(false) {
            return Ok(true);
        }
        // 0xc48f50 clones a node for the candidate (0xa1e580); 0xb31100 sets its effect (0xa22b40).
        let ctx = self.child_node(child, ctx);
        let (class, layers) = self.effect_layers(child, ctx).map_err(|error| {
            format!("CEffectEnumArea {id:?} AreaArray.Effect {child:?}: needs 0xc48f50 effect link ({error})")
        })?;
        if fixed(&layers, "Chance", CHANCE_ALWAYS)? <= 0 {
            return Ok(false);
        }
        match class {
            "CEffectSet" | "CEffectSwitch" => {} // 0xc52eb0 / 0xc53410 run 0xa25600 only.
            "CEffectApplyBehavior" | "CEffectRemoveBehavior" => {
                // 0xc3d510 / 0xc3d6d0 validate WhichUnit (0xa260a0) before the catalog validators.
                let tag = self.unit_selector(&layers, "WhichUnit", ctx).map_err(|error| {
                    format!("CEffectEnumArea {id:?} AreaArray.Effect {child:?}: needs 0xa260a0 WhichUnit ({error})")
                })?;
                if self.units.get(tag).is_none() {
                    return Ok(false);
                }
            }
            "CEffectEnumArea" => {
                self.enum_area_check(child, &layers, ctx)?;
            }
            _ => return Err(format!("CEffectEnumArea {id:?} AreaArray.Effect {child:?} ({class}): needs 0xb31100 child class check")),
        }
        let mut visiting = BTreeSet::new();
        for validator in links(&layers, "ValidatorArray")?.into_values() {
            if !self.validate(validator, ctx, &mut visiting)? {
                return Ok(false);
            }
        }
        if class == "CEffectRemoveBehavior" {
            let tag = self.unit_selector(&layers, "WhichUnit", ctx)?;
            return Ok(self.removable_behavior(child, &layers, tag, ctx)?.is_some());
        }
        Ok(true)
    }

    /// `0xc45da0` runs `0xc45be0` for a listed unit whose creation number `+0x9c` (`0x97ab00`, read at
    /// creation `0x9baeec`) is at most the number this effect took from the same counter (`0x97af80` at
    /// `0xc460a0`, before the search `0xc48870`). Every listed unit was found after that, so the gate only
    /// drops an object created later in a reused slot; here a tag keeps its generation and slots are reused
    /// only after the trigger phase (`0x997430`), so a tag that still resolves is that same unit.
    ///
    /// `0xc45be0` skips an absent effect link (`0x5f1510`), runs the child (`0xb2f150`) and, on success,
    /// appends the target's id to the context history `0xa1d900` (of the ancestor that ran
    /// `ResultsTrackingEffect`, refused above, else of this context). That history is not modelled: every
    /// `History` reader in this port (`WhichUnit`, `WhichLocation`, `ImpactLocation`, `OtherUnit`) refuses.
    fn enum_area_run_child(&mut self, id: &str, child: &str, ctx: Context) -> Result<(), String> {
        if self.catalog.contains("effect", child) == Some(false) {
            return Ok(());
        }
        if self.units.get(ctx.target).is_none() {
            return Err(format!("CEffectEnumArea {id:?} AreaArray.Effect: needs 0xc45da0 retained candidate handle"));
        }
        self.run_effect_with(child, ctx, Setters::target(0))?;
        Ok(())
    }
}

/// Circular `SEffectEnumArea` fields used by `0xc477e0`, `0xc45da0` and `0xc45be0`.
struct EnumAreaEntry<'a> {
    rectangle: Option<[i32; 2]>,
    radius: i32,
    inner_radius: i32,
    candidate_radius_multiplier: i32,
    max_count: u32,
    effect: Option<&'a str>,
}

/// Resolve nested arrays for `0xb9f3e0` (TargetSorts) and `0x71beb0` (accumulators).
fn enum_area_has_nested_array(layers: &[&CatalogRecord], path: &str) -> Result<bool, String> {
    let (scopes, tail) = ScriptCatalog::indexed_scopes(layers, path)?;
    let (structure, array) = tail.split_once('.').expect("path names a nested array");
    let nested: Vec<_> = scopes.into_iter().flat_map(|(record, parent)| {
        record.nodes.iter().enumerate().filter_map(move |(index, node)| {
            (node.parent == Some(parent) && node.path.rsplit('.').next() == Some(structure))
                .then_some((record, index as u32))
        })
    }).collect();
    Ok(!ScriptCatalog::scoped_array_slots(&nested, array)?.is_empty())
}

/// `0xc45da0` treats `0xffffffff` as unlimited. The core class default and `0x61fff0` use that value.
fn enum_area_max_count(id: &str, field: &str, value: Option<&str>) -> Result<u32, String> {
    match value {
        None | Some("-1") => Ok(u32::MAX),
        Some(value) => value.parse().map_err(|_| format!("invalid CEffectEnumArea {id:?} {field} {value:?}")),
    }
}

/// Fixed-point square of a signed 20.12 value (`0x992800`, `0xc477e0`).
// 0xa22180 shifts each product before the add or subtract.
fn rotate_area(table: &hots_replay_core::engine_math::SinTable, [x, y]: [i32; 2], angle: i32) -> [i32; 2] {
    use hots_replay_core::engine_math::{mul, sin_binary};
    let sine = |a: i32| {
        let arg = a << 17;
        let sign = arg >> 31;
        ((sin_binary(table, arg as u32) >> 18) ^ sign).wrapping_sub(sign)
    };
    let (s, c) = (sine(angle), sine(angle.wrapping_add(0x2000)));
    [mul(x, c).wrapping_sub(mul(y, s)), mul(x, s).wrapping_add(mul(y, c))]
}

// 0xc480c0 uses full precision squared distances to the nearest point of the rectangle.
fn rectangle_hits(local: [i32; 2], size: [i32; 2], extension: i32, radius: i32) -> bool {
    let mut dist = 0u64;
    for (x, length) in local.into_iter().zip(size) {
        let half = (length.wrapping_add(extension) >> 1).max(0);
        let d = x.wrapping_sub(x.clamp(-half, half));
        dist += i64::from(d).pow(2) as u64;
    }
    dist <= i64::from(radius).pow(2) as u64
}

fn enum_area_square(value: i32) -> i32 {
    (i64::from(value) * i64::from(value) >> 12) as i32
}

/// `0xc477e0`: scale the candidate radius, add it outside and subtract it inside.
/// `0xc47080` passes the impact radius extension only to the outer reach in this path.
fn enum_area_circle_contains(area: &EnumAreaEntry<'_>, extension: i32, candidate_radius: i32, distance: i32) -> bool {
    let candidate = (i64::from(candidate_radius) * i64::from(area.candidate_radius_multiplier) >> 12) as i32;
    let inner = area.inner_radius.wrapping_sub(candidate);
    let outer = area.radius.wrapping_add(extension).max(0).wrapping_add(candidate);
    (inner < 1 || enum_area_square(inner) <= distance) && distance <= enum_area_square(outer)
}

#[cfg(test)]
mod enum_area_tests {
    use super::{enum_area_circle_contains, enum_area_max_count, enum_area_square, EnumAreaEntry};

    #[test]
    fn rectangle_edges_and_rounded_corners() {
        let size = [8192, 4096];
        assert!(super::rectangle_hits([4096, -2048], size, 0, 0));
        assert!(!super::rectangle_hits([4097, 0], size, 0, 0));
        assert!(super::rectangle_hits([4099, -2052], size, 0, 5));
        assert!(!super::rectangle_hits([4099, -2052], size, 0, 4));
        assert!(super::rectangle_hits([-4097, 2049], size, 2, 0));
    }

    /// `0x992800` and `0xc477e0` use inclusive fixed-point edges and a scaled candidate radius.
    #[test]
    fn enum_area_circle_inclusive_edges_and_candidate_radius() {
        let mut area = EnumAreaEntry {
            rectangle: None,
            radius: 5 << 12,
            inner_radius: 3 << 12,
            candidate_radius_multiplier: 0x800,
            max_count: u32::MAX,
            effect: None,
        };
        let candidate = 1 << 12;
        let extension = 2 << 12;
        let inner_edge = enum_area_square(0x2800);
        let outer_edge = enum_area_square(0x7800);
        assert!(!enum_area_circle_contains(&area, extension, candidate, inner_edge - 1));
        assert!(enum_area_circle_contains(&area, extension, candidate, inner_edge));
        assert!(enum_area_circle_contains(&area, extension, candidate, outer_edge));
        assert!(!enum_area_circle_contains(&area, extension, candidate, outer_edge + 1));

        area.inner_radius = 0;
        area.radius = -(3 << 12);
        assert!(enum_area_circle_contains(&area, extension, candidate, enum_area_square(0x800)));
        assert!(!enum_area_circle_contains(&area, extension, candidate, enum_area_square(0x800) + 1));
    }

    /// `0x61fff0` / `0xc45da0` use an unsigned count with an all-ones sentinel.
    #[test]
    fn enum_area_max_count_preserves_engine_sentinel() {
        assert_eq!(enum_area_max_count("test", "MaxCount", None), Ok(u32::MAX));
        assert_eq!(enum_area_max_count("test", "MaxCount", Some("-1")), Ok(u32::MAX));
        assert_eq!(enum_area_max_count("test", "MaxCount", Some("4294967295")), Ok(u32::MAX));
        assert_eq!(enum_area_max_count("test", "MaxCount", Some("0")), Ok(0));
        assert!(enum_area_max_count("test", "MaxCount", Some("-2")).is_err());
    }
}

impl Effects<'_> {
    /// `CValidatorLocationShrub` (class id 0x18, `0xb50fe0` → `0xc751c0` → table `0x26ebc28` = `0xc77580`):
    /// valid when `0x9b0e60(shrub map [0x2f3d630], location point)` equals `Find` (`+0x130`, class default 1).
    ///
    /// - `0xc751c0`: the location mask `+0x14` of the context (0) skips nothing; `WhichLocation` (`0xc78e90`,
    ///   class default `TargetPoint` from `<CValidatorLocation default="1">`) must resolve, else the result is
    ///   failure 1. Caster, source and target locations of a unit context only.
    /// - `0x63e130`: the point is the unit's position; a unit with `+0x4c > 0`, `+0x3c & 0x10` or
    ///   `+0x41 & 0x10` gives the target point instead (refused).
    /// - The shrub map is the one of the vision layers (`VisionGrid::shrub_at`): refused when a unit with a
    ///   vision footprint came after the last vision pass, or next to a shrub (edge tests `0xf31b20`).
    /// `CValidatorLocationCreep` (class id 0x11, `0xb50de0` → `0xc751c0` → table `0x26ebbf0` = `0xc75ef0`).
    ///
    /// - `0xc751c0`: the location mask `+0x14` of the context (0) skips nothing; `WhichLocation` (`0xc78e90`,
    ///   class default `TargetPoint`) must resolve, else failure 1.
    /// - `0xc75ef0`: unless the context flag `+0x10 & 2` is set (the stack-state context `0xc1bef0` →
    ///   `0xa24540` sets only bit 0), `WhichPlayer` (`+0x120`, `0xa1e490`) must name a player, else success.
    ///   With a location radius (`0x63e590`) of under one cell the point's cell must be visible to that player
    ///   (`0xa41ab0`: vision bit `0x9b1cb0`, then the shrub map `0x640b50`), with a larger one any cell of the
    ///   square around it (`0x9b1770`); otherwise success. Only then is creep read: with `RadiusBonus`
    ///   (`+0x134`) 0 and a location unit, the cells of its footprint (`0xaa0bf0`), else the square of
    ///   `RadiusBonus + radius` (`0x993680`); a cell has creep when its low nibble is set. The result fails
    ///   (`+0x98`) when that differs from `Find` (`+0x130`).
    /// - The creep map is `units.creep` (`creep_world`). While no cell of it has creep, `Find` 0 always succeeds
    ///   and the vision test is not needed. The footprint branch (`RadiusBonus` 0 with a location unit,
    ///   `0xaa0bf0`) is refused once creep exists.
    fn validate_location_creep(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        let Some((location, ctx)) = self.validator_location(id, fields, "WhichLocation", "TargetPoint", ctx)? else {
            return Ok(false);
        };
        let Some((point, radius)) = self.location_point(id, location, ctx)? else {
            return Ok(false);
        };
        let find = match self.class_default(fields, &["Find"])?.unwrap_or("0") {
            "0" => false,
            "1" => true,
            find => return Err(format!("invalid Find {find:?} of validator {id:?}")),
        };
        let Some(player) = self.effect_player(id, fields, "WhichPlayer", ctx)? else {
            // `0xc75ef0`: player `0x10` (None) leaves the vision branch without reaching the creep test (no `goto`
            // to 0xc76140): the result stays 0, the validator passes whatever `Find` is. [review, 2026-12-08]
            return Ok(true);
        };
        let map = self.units.creep.as_deref().map_err(|why| format!("validator {id:?}: {why}"))?;
        let creep_exists = map.any_creep();
        if !find && !creep_exists {
            return Ok(true);
        }
        let vision = self.view.vision()?;
        let r_cells = radius >> 12;
        let visible = if r_cells == 0 {
            if !vision.cell_visible(player, point[0] >> 12, point[1] >> 12)? {
                false
            } else if let Some(shrub) = self.view.shrub_source_near(self.units, point)? {
                return Err(format!(
                    "validator {id:?}: 0x640b50 / 0x9b0780 needs shrub visibility at [{}, {}] near {shrub:?}",
                    point[0] >> 12,
                    point[1] >> 12
                ));
            } else {
                true
            }
        } else {
            if !location.1 {
                let tag = if location.0 == 1 { ctx.target } else { ctx.caster };
                if let Some(unit) = self.units.get(tag) {
                    if self.view.unit_has_footprint(&unit.unit_type)? {
                        return Err(format!(
                            "validator {id:?}: 0x9b1770 needs footprint mask (+0x4090 & 0x2000) for {:?}",
                            unit.unit_type
                        ));
                    }
                }
            }
            let cx = point[0] >> 12;
            let cy = point[1] >> 12;
            vision.rect_visible([cx - r_cells, cy - r_cells, cx + r_cells, cy + r_cells], player)?
        };
        if !visible {
            // `0xc75ef0` line 113 -> 160: an unlit location passes `CValidatorLocationCreep`.
            return Ok(true);
        }
        if !creep_exists {
            // `false != find(true)` fails the validator (`0xc75ef0` line 143).
            return Ok(!find);
        }
        let bonus = self.class_default(fields, &["RadiusBonus"])?.unwrap_or("0");
        let bonus = parse_fixed(bonus).ok_or_else(|| format!("invalid RadiusBonus {bonus:?} of validator {id:?}"))?;
        // 0xc75ef0: with no RadiusBonus (+0x134) the footprint of the location (`0x63d720`) is tested (`0xaa0bf0`);
        // without one, the square of the radius plus the bonus (`0x993680`). `0x63d720` gives a live unit's footprint
        // (`0x992e60`) only while the unit is placed in the pathing (`+0x38 & 0x40`), and none for a unit that is not:
        // the radius test. A unit past its life (`+0x4c > 0`, `+0x3c & 0x10`, `+0x41 & 0x10`) gives its type's
        // footprint through the location's link (`0x98fce0` -> type `+0x18`).
        if bonus == 0 && !location.1 {
            let tag = if location.0 == 1 { ctx.target } else { ctx.caster };
            let unit = self.units.get(tag).ok_or_else(|| format!("validator {id:?}: the location unit is gone"))?;
            if !unit.is_alive() {
                return Err(format!("validator {id:?}: 0x63d720 for a unit past its life (the type's footprint) is not ported"));
            }
            if unit.grid_flags() & 2 != 0 {
                return Err(format!("validator {id:?}: the placed location unit's footprint (0xaa0bf0) on creep is not ported"));
            }
        }
        Ok(map.under_radius(point, bonus.wrapping_add(radius))? == find)
    }

    /// `WhichLocation` from the class defaults along the record class hierarchy (`RECORD_PARENTS`): the
    /// abstract `<CValidatorLocation default="1">` gives every location validator `TargetPoint`, which
    /// `<CValidatorLocationType default="1">` overrides with `TargetUnitOrPoint`.
    fn class_default_location<'a>(&'a self, fields: &[&'a CatalogRecord]) -> Result<Option<&'a str>, String> {
        self.class_default(fields, &["WhichLocation", "WhichLocation.Value"])
    }

    /// The first of `paths` set by a validator's own layers or, failing that, by the `default="1"` record of
    /// its class or of a parent class (`RECORD_PARENTS`): the engine applies each class default along the
    /// record hierarchy, while `record_layers` only adds the record's own class default.
    fn class_default<'a>(&'a self, fields: &[&'a CatalogRecord], paths: &[&str]) -> Result<Option<&'a str>, String> {
        if let Some(value) = paths.iter().find_map(|path| field(fields, path)) {
            return Ok(Some(value));
        }
        let validators = self.catalog.records.get("validator").ok_or("no validator catalog")?;
        let mut class = fields.first().map(|record| record.class.as_ref()).ok_or("validator has no layers")?;
        loop {
            let default = validators.get(format!("__default__:{class}").as_str()).into_iter().flatten();
            if let Some(value) = default
                .rev()
                .find_map(|record| paths.iter().find_map(|path| script_field(record, path)))
            {
                return Ok(Some(value));
            }
            match catalog_struct_generated::RECORD_PARENTS.binary_search_by(|(child, _)| (*child).cmp(class)) {
                Ok(index) => class = catalog_struct_generated::RECORD_PARENTS[index].1,
                Err(_) => return Ok(None),
            }
        }
    }

    /// The player `0xa208d0(node, which)` takes from the context's effect node: `EEffectPlayer` (values from
    /// the constant registration at `0xafcbe7`: 0 Origin, 1 Focus, 2 Creator, 3 Caster, 4 Outer, 5 Source,
    /// 6 Target, 7 TargetOuter, 8 Neutral, 9 Hostile; `SEffectWhichPlayer` is zeroed by `0x5f8520`, so an
    /// unset value is Origin) picks a slot of `0xa1e4a0`: Origin and Caster are the root's origin and caster
    /// blocks (`[node+0x50]+0x238` / `+0x288`), Target the node's target block. A block gives its unit's owner
    /// (`+0x44`) while the unit is valid, otherwise the player stored with it — the same player while owners
    /// do not change. Every effect tree here starts at its caster unit (UnitCreateEffectUnit*, the stacks'
    /// periodic effects with the stack caster; type behaviors take the unit as caster, `0xa40340`), so the
    /// origin is the context's caster. `None`: no player (above 15, `ResultNoPlayer`).
    fn effect_player(&self, id: &str, fields: &[&CatalogRecord], which: &str, ctx: Context) -> Result<Option<u32>, String> {
        if field(fields, &format!("{which}.Effect")).is_some() {
            return Err(format!("validator {id:?} needs {which}.Effect"));
        }
        let value = self.class_default(fields, &[which, &format!("{which}.Value")])?.unwrap_or("Origin");
        let tag = match value {
            "Origin" | "Caster" => ctx.caster,
            "Target" => ctx.target,
            other => return Err(format!("validator {id:?} needs player {other}")),
        };
        let unit = self
            .units
            .get(tag)
            .ok_or_else(|| format!("validator {id:?} needs the player stored with a removed unit"))?;
        Ok((unit.owner <= 15).then_some(u32::from(unit.owner)))
    }

    /// `CValidatorPlayerRequirement` (class id 0x20, `0xb51250` → `0xc79b00` → `0xc7a6a0`).
    ///
    /// - `0xc79b00`: the context's player mask `+0x14` (0 from `0xa24540`) skips nothing. `WhichPlayer` must
    ///   resolve (`0xa1e460` / `0xa24280`), else the result is `ResultNoPlayer`; `OtherPlayer` (`Unknown`
    ///   from the `CValidatorPlayer` default) resolves to none.
    /// - `0xc7a6a0`: no requirement (`Value`, record `+0x100`) is success. The unit is `WhichUnit` (`+0x108`;
    ///   `SEffectWhichUnit` zeroed by `0x5f8540`: `EEffectUnit` 0, Caster). The expected result is `Find`
    ///   (`+0xf8`) or, with another player, the requirement for that player; the result is success exactly
    ///   when `0xc7ad90` for the player gives it.
    fn validate_player_requirement(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        if field(fields, "OtherPlayer.Effect").is_some()
            || self.class_default(fields, &["OtherPlayer", "OtherPlayer.Value"])?.unwrap_or("Origin") != "Unknown"
        {
            return Err(format!("validator {id:?} needs OtherPlayer"));
        }
        let Some(player) = self.effect_player(id, fields, "WhichPlayer", ctx)? else {
            return Ok(false);
        };
        let Some(requirement) = field(fields, "Value") else {
            return Ok(true);
        };
        if field(fields, "WhichUnit.Effect").is_some() || field(fields, "WhichUnit.History").is_some() {
            return Err(format!("validator {id:?} needs WhichUnit history selection"));
        }
        let tag = match field(fields, "WhichUnit").or_else(|| field(fields, "WhichUnit.Value")).unwrap_or("Caster") {
            "Caster" => ctx.caster,
            "Target" => ctx.target,
            other => return Err(format!("validator {id:?} needs unit {other}")),
        };
        let met = Requirements { catalog: self.catalog, view: self.view, units: &*self.units }.met(requirement, player, self.units.get(tag))?;
        Ok(met == (self.catalog.get("validator", id, "Find")? != "0"))
    }

    /// `CValidatorPlayerTalent` (class id 0x22, `0xb512d0` → `0xc79b00` → `0xc7ab70`). `0xc79b00` resolves
    /// `WhichPlayer` as for `CValidatorPlayerRequirement` (none: `ResultNoPlayer`). `0xc7ab70`: an empty or
    /// invalid `Value` (`+0x100`, `0x5f1d50`) is success; otherwise the result is success exactly when the
    /// player's talent bit (`+0x188` at the link's index) equals the expected value, `Find` (`+0xf8`) or, with
    /// another player, that player's bit (`0xc7ad30`).
    fn validate_player_talent(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        if field(fields, "OtherPlayer.Effect").is_some()
            || self.class_default(fields, &["OtherPlayer", "OtherPlayer.Value"])?.unwrap_or("Origin") != "Unknown"
        {
            return Err(format!("validator {id:?} needs OtherPlayer"));
        }
        let Some(player) = self.effect_player(id, fields, "WhichPlayer", ctx)? else {
            return Ok(false);
        };
        let Some(talent) = field(fields, "Value").filter(|link| !link.is_empty()) else {
            return Ok(true);
        };
        if self.catalog.contains("talent", talent) != Some(true) {
            return Ok(true);
        }
        let find = self.class_default(fields, &["Find"])?.unwrap_or("0") != "0";
        Ok(self.view.has_talent(player, talent)? == find)
    }

    /// A validator location (`0xc78e90`): `EEffectLocation` (names at `0x2bd5cc0`: 0 CasterUnit … 25 MousePoint)
    /// picks a block of the context's effect node. The point variants (1, 4, …, 22, 24, 25) turn it into a bare
    /// point (`0x63dc00` then `0x68fef0`, which clears the unit flags `+0x20 & 0xe0` and the unit link `+8`); the
    /// unit variants keep the unit. Caster, source and origin are the context's caster (see
    /// [`Effects::effect_player`]), target its target. `None`: the location does not resolve.
    ///
    /// The result is the point (`0x63e130`: the unit's position) and the radius `0x63e590` adds for range tests:
    /// the type's `Radius` (record `+0xf0`) for a live unit, its dead radius (`+0xf4`, refused) while
    /// `+0x39 & 6`, and 0 for a bare point (no unit link).
    fn validator_location(
        &self,
        id: &str,
        fields: &[&CatalogRecord],
        path: &str,
        default: &'static str,
        ctx: Context,
    ) -> Result<Option<((u32, bool), Context)>, String> {
        for part in ["History", "ProjectionSourceEffect"] {
            if field(fields, &format!("{path}.{part}")).is_some() {
                return Err(format!("validator {id:?} needs {path}.{part}"));
            }
        }
        // The selector's `Effect` picks the node whose units it reads (0x828fd0); no node, no location.
        let Some(ctx) = self
            .selector_node(field(fields, &format!("{path}.Effect")), ctx)
            .map_err(|error| format!("validator {id:?} {path}: {error}"))?
        else {
            return Ok(None);
        };
        let value = self.class_default(fields, &[path, &format!("{path}.Value")])?.unwrap_or(default);
        let (unit, point) = if let Some(base) = value.strip_suffix("UnitOrPoint") {
            (base, false)
        } else if let Some(base) = value.strip_suffix("Point") {
            (base, true)
        } else {
            (value.strip_suffix("Unit").unwrap_or(value), false)
        };
        match unit {
            // A bare point target has no unit: `TargetUnit` does not resolve.
            "Target" if value.ends_with("Unit") && self.units.get(ctx.target).is_none() => Ok(None),
            "Caster" | "Source" | "Origin" | "Target" => Ok(Some(((u32::from(unit == "Target"), point), ctx))),
            _ => Err(format!("validator {id:?} needs location {value}")),
        }
    }

    /// Position and range radius of a resolved [`Effects::validator_location`]; `None` when its unit is gone.
    fn location_point(&self, id: &str, (target, point): (u32, bool), ctx: Context) -> Result<Option<([i32; 2], i32)>, String> {
        let Some(unit) = self.units.get(if target == 1 { ctx.target } else { ctx.caster }) else {
            // The target block of a context without a target unit is its point.
            let point = if target == 1 && ctx.target == 0 { self.target_point(ctx) } else { None };
            return Ok(point.map(|point| (point, 0)));
        };
        if unit.grid_flags() & 8 != 0 {
            return Err(format!("validator {id:?} needs the location unit states +0x4c / +0x41"));
        }
        let radius = if point {
            0
        } else {
            unit.grid_radius() as i32
        };
        Ok(Some((unit.position, radius)))
    }

    /// `CValidatorLocationPathable` (`0xc77030`, after `0xc751c0` resolved `WhichLocation`): the point's pathing type
    /// (`0xa79f10`) is one of `Types` (`+0x121`, a bit per `EPathingType` 0..3) exactly when `Find` (`+0x120`) is set. A
    /// type above 3 fails.
    fn validate_pathable(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        let Some((location, ctx)) = self.validator_location(id, fields, "WhichLocation", "TargetPoint", ctx)? else {
            return Ok(false);
        };
        let Some((point, _)) = self.location_point(id, location, ctx)? else {
            return Ok(false);
        };
        let pathing = self.view.pathing.ok_or_else(|| format!("validator {id:?}: no navigation manager (0xc77030)"))?;
        let name = match super::unit_motion::pathing_type(pathing, point) {
            0 => "None",
            1 => "Ground",
            2 => "Building",
            3 => "Cliff",
            _ => return Ok(false),
        };
        let typed = self.class_default(fields, &[&format!("Types[{name}]")])?.unwrap_or("0") != "0";
        let find = self.class_default(fields, &["Find"])?.unwrap_or("0") != "0";
        Ok(typed == find)
    }

    /// `CValidatorLocationCompareRange` (class id 0xf, `0xb50da0` → `0xc751c0` → `0xc75b60`).
    ///
    /// `WhichLocation` (class default `TargetPoint`) must resolve, else failure 1 (`0xc751c0`); `Value`
    /// (record `+0x130`, zeroed: `CasterUnit`) must resolve, else `ResultFailed`. The range is
    /// `Range + radius(WhichLocation) + (IncludeTargetRadius ? radius(Value) : 0)` (32-bit sum, `+0x124`,
    /// `+0x198`); without `Pathing` (`+0x128`) the squared distance of the two points is compared with the
    /// squared range by `Compare` (`+0x120`, `EValueCompare` names at `0x2bd4780`: Eq NE LT GT LE GE, distance
    /// on the left). `Pathing` measures the path length (`0xa7fd60` / pathing `0x97f040`, refused).
    fn validate_compare_range(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        if field(fields, "Pathing").is_some_and(|value| value != "0") {
            return Err(format!("validator {id:?} needs path distances (Pathing)"));
        }
        let which = self.validator_location(id, fields, "WhichLocation", "TargetPoint", ctx)?;
        let Some((origin, which_radius)) = which.map(|(which, ctx)| self.location_point(id, which, ctx)).transpose()?.flatten() else {
            return Ok(false);
        };
        let value = self.validator_location(id, fields, "Value", "CasterUnit", ctx)?;
        let Some((other, other_radius)) = value.map(|(value, ctx)| self.location_point(id, value, ctx)).transpose()?.flatten() else {
            return Ok(false);
        };
        // 0xc75c87 takes the second 0x63e590 radius unless explicitly
        // disabled. The constructor initializes IncludeTargetRadius to 1.
        let include = self.class_default(fields, &["IncludeTargetRadius"])?.is_none_or(|value| value != "0");
        let range = i64::from(
            fixed(fields, "Range", 0)?
                .wrapping_add(which_radius)
                .wrapping_add(if include { other_radius } else { 0 }),
        );
        let dx = i64::from(other[0]) - i64::from(origin[0]);
        let dy = i64::from(other[1]) - i64::from(origin[1]);
        let operation = field(fields, "Compare").unwrap_or("EQ");
        effect_run::compare_validator((dx * dx + dy * dy) as u64, (range * range) as u64, operation)
            .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))
    }

    /// `OtherUnit` (record `+0xc8`; `Unknown` from the `<CValidatorUnit default="1">` class record, zeroed
    /// `SEffectWhichUnit` is Caster): when it resolves (`0xc84c70` keeps it in `param_1[7]`), the unit
    /// validators compare with that unit instead of their `Value`. Only the unset case is ported.
    fn require_no_other_unit(&self, id: &str, fields: &[&CatalogRecord]) -> Result<(), String> {
        if field(fields, "OtherUnit.Effect").is_some()
            || field(fields, "OtherUnit.History").is_some()
            || self.class_default(fields, &["OtherUnit", "OtherUnit.Value"])?.unwrap_or("Caster") != "Unknown"
        {
            return Err(format!("validator {id:?} needs OtherUnit"));
        }
        Ok(())
    }

    /// The unit `0x63f2d0` gives for a validator's unit block: none while its states `+0x4c`, `+0x3c & 0x10`
    /// or `+0x41 & 0x10` are set (refused here, grid flag bit 3).
    fn require_unit_states(id: &str, unit: &Unit) -> Result<(), String> {
        if unit.grid_flags() & 8 != 0 {
            return Err(format!("validator {id:?} needs the unit states +0x4c / +0x41"));
        }
        Ok(())
    }

    /// Behavior links the unit holds that are not buff stacks: the type's `BehaviorArray` links of other classes
    /// (`add_type_behaviors` keeps no state for them; nothing removes them, and every effect path that would add
    /// or remove one refuses).
    fn other_behaviors(&self, unit: &Unit) -> Result<Vec<String>, String> {
        let (_, layers) = self.catalog.record_layers("unit", &unit.unit_type)?;
        let mut links = Vec::new();
        for link in ScriptCatalog::array_slots(&layers, "BehaviorArray")?
            .values()
            .filter_map(|slot| slot.attribute("Link"))
        {
            if link.is_empty() || self.catalog.contains("behavior", link) != Some(true) {
                continue;
            }
            if self.catalog.record_layers("behavior", link)?.0 != "CBehaviorBuff" {
                links.push(link.to_owned());
            }
        }
        Ok(links)
    }

    /// `0xa582c0(unit + 0x148, -1, link, 0)`: the first behavior of the link not marked removed (`+0x78 & 1`).
    /// Ended stacks leave `buffs` at once (`end_stack`), so a link is held while it has a stack or is one of
    /// [`Effects::other_behaviors`]. No link (null) finds nothing.
    fn has_behavior(&self, unit: &Unit, link: Option<&str>) -> Result<bool, String> {
        let Some(link) = link else {
            return Ok(false);
        };
        Ok(unit.buffs.get(link).is_some_and(|stacks| !stacks.is_empty())
            || self.other_behaviors(unit)?.iter().any(|other| other == link))
    }

    /// `CValidatorUnitBehaviorAlias` (`0xc7c730`): query 0 of the unit's behaviors (`0xa9b540`), answered by an enabled
    /// behavior whose `Aliases` (`+0x100`) pass `Aliases` / `Op` of the validator. Op RequireAny (the class default) is
    /// ported.
    fn validate_behavior_alias(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        if !matches!(self.class_default(fields, &["Op"])?, None | Some("1" | "RequireAny")) {
            return Err(format!("validator {id:?} needs Op of 0x63a6a0"));
        }
        let aliases = |layers: &[&'_ CatalogRecord]| -> Result<BTreeSet<String>, String> {
            Ok(ScriptCatalog::array_slots(layers, "Aliases")?.values()
                .filter_map(|slot| slot.attribute("value")).filter(|alias| !alias.is_empty())
                .map(str::to_owned).collect())
        };
        let wanted = aliases(fields)?;
        let holds = |link: &str| -> Result<bool, String> {
            let (_, layers) = self.catalog.record_layers("behavior", link)?;
            let own = aliases(&layers)?;
            if own.iter().any(|a| wanted.iter().any(|b| a != b && a.eq_ignore_ascii_case(b))) {
                return Err(format!("validator {id:?}: the aliases of {link:?} differ only in case"));
            }
            Ok(!own.is_disjoint(&wanted))
        };
        for link in self.other_behaviors(unit)? {
            if holds(&link)? {
                return Err(format!("validator {id:?} needs the enabled state of behavior {link:?} (0xa9b540)"));
            }
        }
        for (link, stacks) in &unit.buffs {
            if stacks.iter().any(|stack| stack.state == 0) && holds(link)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `CValidatorUnitType` (class id 0x3f, `0xb52350` → `0xc83d40`): valid when the unit's type equals `Value`
    /// (`+0xf8`) exactly when `Find` (`+0x100`, class default 1) asks for it. `Type` (`+0x104`, `EUnitType` names
    /// at `0x2c02170`: 0 Link, 1 LeaderAlias, 2 SelectAlias) picks the unit's type (`0x63f310`: `+0x18`, or `+0x20`
    /// while `+0x39 & 0x20`, a bit no ported path sets) or that type's alias field (`+0x758` / `+0x768`, refused).
    fn validate_unit_type(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        match field(fields, "Type").unwrap_or("Link") {
            "Link" => {}
            other => return Err(format!("validator {id:?} needs unit type {other}")),
        }
        let equal = field(fields, "Value") == Some(unit.unit_type.as_str());
        Ok(equal == (field(fields, "Find").unwrap_or("0") != "0"))
    }

    /// `CValidatorUnitCompareSpeed` (class id 0x55, `0xb51a90` → `0xc7f8a0`): the speed `0xc850e0(unit, Type)`
    /// against `Value` (`+0x104`) by `Compare` (`+0xf8`). `Type` (`+0x100`, `EUnitSpeed` names at `0x2c021d0`:
    /// 0 Current, 1 Maximum, 2 Modifier): Current is the length of the unit's velocity (`+0x74`, `+0x78`), which
    /// the previous movement pass supplies. Maximum and Modifier require the modified speed.
    fn validate_speed(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        match field(fields, "Type").unwrap_or("Current") {
            "Current" => {}
            other => return Err(format!("validator {id:?} needs the {other} speed (unit +0x10c)")),
        }
        let value = hots_replay_core::catalog_value::game_speed(field(fields, "Value").unwrap_or("0"))
            .ok_or_else(|| format!("invalid speed threshold {id}"))?;
        let [x, y] = unit.velocity;
        let speed = hots_replay_core::engine_math::distance(0, 0, x, y);
        let operation = field(fields, "Compare").unwrap_or("EQ");
        effect_run::compare_validator(speed, value, operation)
            .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))
    }

    /// `CValidatorUnitBehaviorState`: `BehaviorState` (`EBehaviorState`; constructor default `Bury`) is present on
    /// `WhichUnit` exactly when `Enabled` (`+0x100`, default 0) is set. The state container is the type's
    /// `FlagArray` plus the enabled stacks' `Modification.StateFlags`.
    fn validate_behavior_state(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        let raw = field(fields, "BehaviorState").unwrap_or("Bury");
        let state = if let Ok(number) = raw.parse::<u32>() {
            super::catalog_enum_name("EBehaviorState", number).unwrap_or(raw)
        } else {
            raw
        };
        let enabled = field(fields, "Enabled").unwrap_or("0") != "0";
        let stack_state = |name: &str| {
            unit.buffs
                .values()
                .flatten()
                .any(|stack| stack.state == 0 && stack.flags.get(name) == Some(&true))
        };
        let present = stack_state(state)
            || match state {
                "Cloak" => self.view.unit_filter_bit(unit, "Cloaked")?,
                "Cloaked" => self.view.unit_filter_bit(unit, "Cloaked")?,
                "Invulnerable" | "Stasis" | "OrdersPaused" | "Silence" => {
                    self.view.unit_filter_bit(unit, if state == "Silence" { "Silenced" } else { state })?
                }
                "Undetectable" | "Buried" | "Uncommandable" | "Unstoppable" | "Benign" | "Resistant" => {
                    self.view.startup.unit_flag(&unit.unit_type, state)?
                }
                _ => false,
            };
        Ok(present == enabled)
    }

    /// `CValidatorUnitHasBehavior` (class id 0x64, `0xb51e50` → `0xc81580`): the behavior `Behavior` (`+0xf8`)
    /// counts when found ([`Effects::has_behavior`]) and either `IncludeDisabled` (`+0x100`) or its disable count
    /// `+0x49` is below 1; no ported path raises that count (see `stack_state`). Valid when that differs from
    /// `Negate` (`+0x101`).
    fn validate_has_behavior(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        Self::require_unit_states(id, unit)?;
        let found = self.has_behavior(unit, field(fields, "Behavior"))?;
        Ok(found != (field(fields, "Negate").unwrap_or("0") != "0"))
    }

    /// `CValidatorUnitCompareTokenCount` (class id 0x57, `0xb51ae0` → `0xc7fa90`): the token query 0x1f
    /// (`TokenId` `+0x100`) goes to the unit's behaviors that take it (`0xa58e90`, query mask of `unit + 0x148`);
    /// a behavior that answers sets the count and the found flag. Not found with `RequireAccess` (`+0x108`, `0x631a80`
    /// default 0) fails; otherwise the count (0 when not found) is compared with `Value` (`+0xfc`, 20.12 fixed)
    /// by `Compare` (`+0xf8`). Only `CBehaviorTokenCounter` (`0xc39cc0`) answers query 0x1f; all other 16 behavior
    /// classes in `EClassIdCBehavior` (`0x2bee0b0`) do not (`0xc177d0`, `0xbfe3a0` -> `0xa99490`, `0xa9b540`,
    /// `0xc33610`, `0xc1e820`, `0xb202f0`).
    fn validate_token_count(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        let (count, found) = self.query_token_count(unit, field(fields, "TokenId").unwrap_or(""))?;
        if !found && field(fields, "RequireAccess").unwrap_or("0") != "0" {
            return Ok(false);
        }
        let operation = field(fields, "Compare").unwrap_or("EQ");
        effect_run::compare_validator(count, fixed(fields, "Value", 0)?, operation)
            .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))
    }

    /// `CValidatorUnitCompareOrderCount` (class id 0x53, `0xb519f0` → `0xc7f270`): `0xc84dc0` counts the items
    /// of the unit's queue abilities (ability parts type 0xd, `+0x68`) and its orders (`+0x130`) that match
    /// `AbilLink` / `AbilCmdIndex`, compared (unsigned) with `Value` (`+0x10c`) by `Compare` (`+0xf8`). No unit
    /// has an order or a queued item in this world (every order path refuses), so the count is 0.
    fn validate_order_count(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        let operation = field(fields, "Compare").unwrap_or("EQ");
        effect_run::compare_validator(0u32, integer(fields, "Value", 0)?, operation)
            .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))
    }

    /// `CValidatorUnitCompareBehaviorDuration` (class id 0x58, `0xb515e0` → `0xc7d4c0`): without the behavior
    /// (`+0x108`, [`Effects::has_behavior`]) the result is `SucceedIfUnitLacksBehavior` (`+0x100`); a found
    /// behavior answers the duration query 0xb (`vt+0x160`, refused).
    fn validate_behavior_duration(&self, id: &str, fields: &[&CatalogRecord], unit: &Unit) -> Result<bool, String> {
        Self::require_unit_states(id, unit)?;
        if self.has_behavior(unit, field(fields, "Behavior"))? {
            return Err(format!("validator {id:?} needs the behavior duration query 0xb"));
        }
        Ok(field(fields, "SucceedIfUnitLacksBehavior").unwrap_or("0") != "0")
    }

    /// `CValidatorUnitCompareCooldown` (`0xc7de70`, `WhichUnit`/`OtherUnit` at `0xc84c70`, unit states `0x63f2d0`):
    /// looks up `CooldownLink` (`+0x100`) remaining (`CGameTime` at entry `+0x18`, else `0`) by `Location`
    /// (`+0x108`, `ECooldownLocation` `0x2bd45d0`, constructor default `0` = `Abil`):
    /// - `Unknown` (`-1`): skips lookup (`0`).
    /// - `Abil` (`0`): `0xaa5ad0(unit + 0x140, Ability +0x110)` → `0xb77a40(abil, CooldownLink)`.
    /// - `Unit` (`1`): `0xb77a40(unit, CooldownLink)`.
    /// - `Player` (`2`): `0x9bad60(unit) + 0x1f0` → `0xc845f0` (`owner <= 15`).
    /// - `Global` (`3`): `0x9795a0() ` → `0xc845f0`.
    /// - `Behavior` (`4`): `0xa582c0(unit + 0x148, -1, Behavior +0x118, 0)` → `0xb77a40(behavior, CooldownLink)`.
    /// Compares the remaining `CGameTime` against `Value` (`+0x120`) by `Compare` (`+0xf8`, default `EQ`).
    ///
    /// Every cooldown writer is unported and fails closed here:
    /// 1. Ability use / orders / weapons: `apply_replay_event` rejects `SCmdEvent` and non-camera/key/selection
    ///    events; `CEffectIssueOrder` (`0xb264c0` → `0xc51c70`) fails closed in `run_checked`; no order or
    ///    weapon firing/acquisition path is ported (`CValidatorUnitCompareWeaponLegacyState` `0xc80580` fails).
    /// 2. Cooldown effects: `CEffectModifyUnit` (`0xb26840` → `0xc4e3b0`) only runs `modify_vitals` whose whitelist
    ///    rejects `Cost.*`, `ModifyCooldown*` and `Weapon.*`; `CEffectModifyPlayer` (`0xb26740` → `0xc4deb0`)
    ///    and `CEffectModifyCatalogNumeric` (`0xb266c0`) fail closed in `run_checked`.
    /// 3. Behavior `Cost.Cooldown.*`: `simple_buff` (`CBehaviorBuff` `0xc157f0`) rejects `Cost.*` and
    ///    `Modification.RateMultiplierArray*` (`DamageResponse.Cost.*` cannot trigger without `CEffectDamage`,
    ///    and `Modification.DeathResponse` fails closed on `UnitKill`); `token_counter` rejects `Cost.*`;
    ///    `add_type_behaviors` only instantiates `CBehaviorBuff` and `CBehaviorUnitTracker`; below we also fail
    ///    closed if the queried `Ability` or held `other_behaviors` sets a non-zero `Cost.Cooldown.TimeStart`.
    /// 4. Galaxy cooldown natives (`UnitAbilityAddCooldown` `0x29ac4e8`/`0x237fd2`, `UnitAddCooldown`
    ///    `0x29ac230`/`0x237b68`, `UnitBehaviorAddCooldown` `0x29acb80`/`0x238996`, `UnitModifyCooldown`
    ///    `0x29ac1f0`/`0x2054140`/`0x237af5`, `UnitClearCooldowns` `0x29ac208`, `PlayerAddCooldown`
    ///    `0x29a9d90`/`0x20bc3b0`/`0x233ecb`, `PlayerPauseAllCooldowns` `0x29a9cb8`/`0x20c01f0`,
    ///    `GameAddCooldown` `0x29a80d0`/`0x95f680`/`0x230e8d`, `GamePauseAllCooldowns` `0x29a8008`):
    ///    none ported in `galaxy_world.rs`.
    /// Thus every reachable cooldown map is empty (`0`), except the unit's own list, which `CEffectModifyUnit.Cost`
    /// now writes (`modify_unit_cost`).
    /// (The list above predates that writer: item 2 no longer holds for a cooldown at the location `Unit`.)
    fn validate_unit_compare_cooldown(
        &self,
        id: &str,
        fields: &[&CatalogRecord],
        unit: &Unit,
    ) -> Result<bool, String> {
        self.require_no_other_unit(id, fields)?;
        Self::require_unit_states(id, unit)?;
        let require_zero_timestart = |family: &str, link: &str| -> Result<(), String> {
            if link.is_empty() || self.catalog.contains(family, link) != Some(true) {
                return Ok(());
            }
            let (_, layers) = self.catalog.record_layers(family, link)?;
            for record in layers {
                if record.id.starts_with("__default__:") {
                    continue;
                }
                for node in record.nodes.iter() {
                    let path = node.path.as_ref();
                    let attr_start = (path == "Cost.Cooldown" || path.ends_with(".Cooldown"))
                        && node.attribute("TimeStart").is_some_and(|v| !v.is_empty() && v != "0");
                    let leaf_start = (path == "Cost.Cooldown.TimeStart" || path.ends_with(".Cooldown.TimeStart"))
                        && node.attribute("removed") != Some("1")
                        && node.attribute("value").is_some_and(|v| !v.is_empty() && v != "0");
                    if attr_start || leaf_start {
                        return Err(format!(
                            "validator {id:?} (CValidatorUnitCompareCooldown 0xc7de70): {family} {link:?} sets {path}"
                        ));
                    }
                }
            }
            Ok(())
        };
        let location = self.class_default(fields, &["Location"])?.unwrap_or("Abil");
        let mut remaining = 0i32;
        match location {
            "Unknown" | "-1" => {}
            "Abil" | "0" => {
                if let Some(ability) = field(fields, "Ability") {
                    require_zero_timestart("abil", ability)?;
                }
            }
            "Unit" | "1" => {
                // 0xb77a40(unit, CooldownLink): the unit's list (see `cooldown_list`).
                let link = field(fields, "CooldownLink").unwrap_or_default();
                if link.contains("##") {
                    return Err(format!("validator {id:?} (CValidatorUnitCompareCooldown 0xc7de70): CooldownLink {link:?} with tokens"));
                }
                remaining = unit.cooldowns.find(link).map_or(0, |entry| entry.remaining);
            }
            "Global" | "3" => {}
            "Player" | "2" => {
                if unit.owner > 15 {
                    return Err(format!(
                        "validator {id:?} (CValidatorUnitCompareCooldown 0xc7de70): player owner {} out of 0..=15 for 0x9bad60",
                        unit.owner
                    ));
                }
            }
            "Behavior" | "4" => {
                if let Some(behavior) = field(fields, "Behavior") {
                    if self.other_behaviors(unit)?.iter().any(|other| other == behavior) {
                        require_zero_timestart("behavior", behavior)?;
                    }
                }
            }
            other => {
                return Err(format!(
                    "validator {id:?} (CValidatorUnitCompareCooldown 0xc7de70): unknown ECooldownLocation {other:?}"
                ));
            }
        }
        let value = match field(fields, "Value") {
            Some(raw) => game_time(raw)
                .ok_or_else(|| format!("invalid Value game time {raw:?} in validator {id:?}"))?,
            None => 0,
        };
        let raw_op = self.class_default(fields, &["Compare"])?.unwrap_or("EQ");
        let operation = match raw_op {
            "0" => "EQ",
            "1" => "NE",
            "2" => "LT",
            "3" => "GT",
            "4" => "LE",
            "5" => "GE",
            other => other,
        };
        effect_run::compare_validator(remaining, value, operation)
            .ok_or_else(|| format!("unsupported validator comparison {raw_op:?}"))
    }

    fn validate_shrub(&self, id: &str, fields: &[&CatalogRecord], ctx: Context) -> Result<bool, String> {
        for path in ["WhichLocation.Effect", "WhichLocation.History", "WhichLocation.ProjectionSourceEffect"] {
            if field(fields, path).is_some() {
                return Err(format!("validator {id:?} needs {path}"));
            }
        }
        let location = match field(fields, "WhichLocation").or_else(|| field(fields, "WhichLocation.Value")) {
            Some(location) => location,
            None => self.class_default_location(fields)?.ok_or_else(|| format!("validator {id:?} has no location"))?,
        };
        // EEffectLocation (names at 0x2bd5cd8): the point variants go through 0xa20a50, which for a node
        // location without projection returns 0xa215c0 → 0x63dc00 of the node's target block: the unit's
        // position while that unit is valid. The unit variants give the same block (0x828a40).
        let tag = match location {
            "TargetUnit" | "TargetPoint" | "TargetUnitOrPoint" => ctx.target,
            "CasterUnit" | "CasterPoint" | "CasterUnitOrPoint" => ctx.caster,
            "SourceUnit" | "SourcePoint" | "SourceUnitOrPoint" => ctx.source,
            other => return Err(format!("validator {id:?} needs location {other}")),
        };
        let Some(unit) = self.units.get(tag) else {
            return Ok(false);
        };
        if unit.grid_flags() & 8 != 0 {
            return Err(format!("validator {id:?} needs the location unit states +0x4c / +0x41"));
        }
        let in_shrub = self
            .view
            .vision()?
            .shrub_at(self.view.startup, self.units, unit.position)
            .map_err(|reason| format!("validator {id:?}: {reason}"))?;
        let find = match self.catalog.get("validator", id, "Find")? {
            "0" => false,
            "1" => true,
            find => return Err(format!("invalid Find {find:?} of validator {id:?}")),
        };
        Ok(in_shrub == find)
    }

    /// `0xc77d30`, the area test of a `CValidatorLocationEnumArea` search for one unit: the index of the first
    /// area (entries `+0x128`, 0x68 bytes: Arc +0x0, Compare +0x4, Count +0x8, Radius +0x10, RadiusBonus +0x30,
    /// InnerRadius +0x38, InnerRadiusBonus +0x58, Validator +0x60) that holds it.
    ///
    /// - The unit's distance is `0x992800`: `((cx - x)^2 >> 12) + ((cy - y)^2 >> 12)` from the search centre.
    /// - SearchFlags bit 3 adds a height test (`0xb663d0`); the caller refuses every flag but OffsetAreaByAngle,
    ///   which only picks the origin of the angle the arc test uses.
    /// - A unit with a footprint (`0x992e60`: the type's CFootprint record, whose `+0x409c...` the shape test
    ///   `0xc78260` reads as `0x9a2af0` does) uses the full disk intersection; otherwise `0xc78780` with the unit radius (record
    ///   `+0xf0`, `+0xf4` when dead): `r = max(0, Radius + node u16 +0x258 × RadiusBonus +
    ///   [+0x48] + [+0x4c])` (the bonus and both extensions are 0 here: ExtendByUnitRadius is refused and `+0x44`
    ///   of `0xc78880` is 0), the arc `0xc78060` (full arcs only), then with `inner = InnerRadius - unit radius
    ///   (+ InnerRadiusBonus term, 0)`: held when `inner < 1` or `inner^2 >> 12 <= distance`, and
    ///   `distance <= (unit radius + r)^2 >> 12`.
    /// - `0xc78cb0` then runs the area's `Validator` on the unit; a unit that fails it tries the next area.
    #[allow(clippy::too_many_arguments)]
    fn enum_area_index(
        &self,
        id: &str,
        tag: u32,
        unit: &Unit,
        [cx, cy]: [i32; 2],
        areas: &[(String, u32, i32, i32, Option<String>)],
        ctx: Context,
        visiting: &mut BTreeSet<String>,
    ) -> Result<Option<usize>, String> {
        if areas.is_empty() {
            return Ok(None);
        }
        let shape = if self.view.unit_has_footprint(&unit.unit_type)? {
            if !unit.is_alive() {
                return Err(format!("validator {id:?} area test needs the dead footprint (type +0x10)"));
            }
            Some(self.view.startup.unit_footprint_shape(&unit.unit_type, unit.footprint.as_deref())?)
        } else {
            None
        };
        let square = |value: i32| (i64::from(value) * i64::from(value) >> 12) as i32;
        let distance = square(cx.wrapping_sub(unit.position[0])).wrapping_add(square(cy.wrapping_sub(unit.position[1])));
        let unit_radius = unit.grid_radius() as i32;
        for (index, (_, _, radius, inner_radius, validator)) in areas.iter().enumerate() {
            let inner = inner_radius.wrapping_sub(unit_radius);
            let intersects = if let Some(shape) = &shape {
                if *inner_radius != 0 {
                    return Err(format!("validator {id:?}: annular footprint needs 0xc78260"));
                }
                hots_replay_core::navmesh_planner::footprint_within(
                    shape, (unit.position[0], unit.position[1]), (cx, cy), (*radius).max(0),
                )
            } else {
                (inner < 1 || square(inner) <= distance) && distance <= square(unit_radius.wrapping_add(*radius))
            };
            if intersects {
                // 0xc78cb0: no Validator (entry +0x60) holds; otherwise a clone of the search's node (`0xa1e580`,
                // parent the search's node, effect unset) gets the unit as its target (`+0x26c += 1`,
                // `0x63ef50(+0xa8, unit)`, `+0x267 = 0`, `0xa23630`) and the validator must answer 0 (`0xbf56e0`).
                let held = match validator {
                    None => true,
                    Some(validator) => {
                        let clone = self.clone_node(Context { target: tag, ..ctx });
                        self.validate(validator, clone, visiting)?
                    }
                };
                if held {
                    return Ok(Some(index));
                }
            }
        }
        Ok(None)
    }

    fn validate_enum_area(
        &self,
        id: &str,
        fields: &[&CatalogRecord],
        ctx: Context,
        visiting: &mut BTreeSet<String>,
    ) -> Result<bool, String> {
        let get = |path: &str| self.catalog.get("validator", id, path);
        for path in ["CachedSearch", "ExcludeArray", "IncludeArray"] {
            if field(fields, path).is_some() || !ScriptCatalog::array_slots(fields, path)?.is_empty() {
                return Err(format!("validator {id:?} needs {path}"));
            }
        }
        if !matches!(field(fields, "CombinedVital"), None | Some("Unknown")) {
            return Err(format!("validator {id:?} needs CombinedVital"));
        }
        let mut search_flags = BTreeMap::new();
        for node in fields.iter().flat_map(|record| record.nodes.iter()) {
            if node.path.as_ref() == "SearchFlags" {
                let name = node.attribute("index").unwrap_or_default();
                search_flags.insert(name, node.attribute("value") == Some("1"));
            }
        }
        for (name, set) in search_flags {
            // OffsetAreaByAngle (bit 2) only turns the areas in the per-unit test 0xc77d30.
            if set && name != "OffsetAreaByAngle" {
                return Err(format!("validator {id:?} needs SearchFlags {name}"));
            }
        }
        // 0xc751c0: `WhichLocation` (class default TargetPoint) must resolve, else failure 1.
        let which = self.validator_location(id, fields, "WhichLocation", "TargetPoint", ctx)?;
        let Some((center, _)) = which.map(|(which, ctx)| self.location_point(id, which, ctx)).transpose()?.flatten() else {
            return Ok(false);
        };
        let areas = ScriptCatalog::array_slots(fields, "AreaArray")?;
        let mut radius = 0i32;
        let mut checks = Vec::new();
        for &slot in areas.keys() {
            let area = |name: &str| get(&format!("AreaArray[{slot}].{name}"));
            if area("Radius.AccumulatorArray[0]").is_ok_and(|value| !value.is_empty()) {
                return Err(format!("validator {id:?} needs radius accumulators"));
            }
            let fixed_of = |name: &str| -> Result<i32, String> {
                area(name).ok().filter(|value| !value.is_empty()).map_or(Ok(0), |value| {
                    parse_fixed(value).ok_or_else(|| format!("invalid {name} {value:?} of validator {id:?}"))
                })
            };
            if fixed_of("RadiusBonus")? != 0 {
                return Err(format!("validator {id:?} needs RadiusBonus"));
            }
            if area("InnerRadius.AccumulatorArray[0]").is_ok_and(|value| !value.is_empty()) {
                return Err(format!("validator {id:?} needs inner radius accumulators"));
            }
            if fixed_of("InnerRadiusBonus")? != 0 {
                return Err(format!("validator {id:?} needs InnerRadiusBonus"));
            }
            // `Arc` (`CFangleArc`, entry +0x0): 0xa031e0 gives CFangle and CFangleArc the same text handler
            // 0xa01f90, so the arc is an engine angle (full turn 0x8000). 0xc78060 accepts at once when
            // `|angle - facing|` in 0x10000-per-turn units (at most 0x8000) is within it: always for a full arc.
            // The entry constructor 0x632290 stores Arc 0x8000, Compare 0, Count 0xffffffff and the value 0 of
            // Radius and InnerRadius.
            let arc = match area("Arc").ok().filter(|value| !value.is_empty()) {
                None => 0x8000,
                Some(arc) => hots_replay_core::catalog_value::fangle(arc)
                    .ok_or_else(|| format!("invalid arc {arc:?} of validator {id:?}"))?,
            };
            if arc < 0x8000 {
                return Err(format!("validator {id:?} needs the area arc test 0xc78060"));
            }
            let outer = fixed_of("Radius")?.max(0);
            radius = radius.max(outer);
            let count: u32 = area("Count")?.parse().map_err(|_| format!("invalid area count of {id:?}"))?;
            let validator = area("Validator").ok().filter(|value| !value.is_empty()).map(str::to_owned);
            checks.push((area("Compare").unwrap_or("EQ").to_owned(), count, outer, fixed_of("InnerRadius")?, validator));
        }
        if radius >= SEARCH_LIMIT {
            return Err(format!("validator {id:?} needs a search beyond the grid limit"));
        }
        let caster = self
            .units
            .get(ctx.caster)
            .ok_or_else(|| format!("validator {id:?} needs the context's stored player"))?;
        if caster.grid_flags() & 8 != 0 {
            return Err(format!("validator {id:?} needs the caster states +0x4c / +0x41"));
        }
        let filters = field(fields, "SearchFilters").unwrap_or("-;-");
        let (required, excluded) = filters.split_once(';').ok_or("invalid search filter expression")?;
        let mut bits = [0u64; 2];
        for (slot, names) in [required, excluded].into_iter().enumerate() {
            for name in names.split(',').filter(|name| !name.is_empty() && *name != "-") {
                let bit = self
                    .view
                    .filter_bit(name)
                    .ok_or_else(|| format!("unknown target filter {name:?}"))?;
                bits[slot] |= 1 << bit;
            }
        }
        let found = self.view.circle_units(
            self.units,
            center,
            radius,
            Some((bits[0], bits[1])),
            u32::from(caster.owner),
            "",
            0,
        ).map_err(|error| format!("validator {id:?} search: {error}"))?;
        // 0xc78fa0 hands every unit found to the area test 0xc77d30; a unit in area `i` is added to that
        // area's list and to the total (no limit: 0xc765a0 passes 0xffffffff).
        let mut counts = vec![0u32; checks.len()];
        let mut total = 0u32;
        for tag in found {
            let unit = self.units.get(tag).expect("search yields live units");
            if let Some(index) = self.enum_area_index(id, tag, unit, center, &checks, ctx, visiting)? {
                counts[index] += 1;
                total += 1;
            }
        }
        let total_count = get("Count")?;
        if total_count != "4294967295" && total_count != "-1" {
            let expected: u32 = total_count.parse().map_err(|_| format!("invalid count of {id:?}"))?;
            let operation = get("Compare").unwrap_or("EQ");
            if !effect_run::compare_validator(total, expected, operation)
                .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))?
            {
                return Ok(false);
            }
        }
        for ((operation, expected, _, _, _), count) in checks.into_iter().zip(counts) {
            if expected != u32::MAX
                && !effect_run::compare_validator(count, expected, &operation)
                    .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn validate_one(
        &self,
        id: &str,
        ctx: Context,
        visiting: &mut BTreeSet<String>,
    ) -> Result<bool, String> {
        let (class, fields) = self.catalog.record_layers("validator", id)?;
        if class == "CValidatorCombine" {
            let all = match field(&fields, "Type").unwrap_or("Or") {
                "And" => true,
                "Or" => false,
                mode => return Err(format!("unknown validator combine mode {mode:?}")),
            };
            // Negate applies to each operand before And/Or short-circuiting.
            let negate = field(&fields, "Negate").unwrap_or("0") != "0";
            for child in links(&fields, "CombineArray")?.into_values() {
                if (self.validate(child, ctx, visiting)? ^ negate) != all {
                    return Ok(!all);
                }
            }
            return Ok(all);
        }
        if class == "CValidatorLocationEnumArea" {
            return self.validate_enum_area(id, &fields, ctx, visiting);
        }
        if class == "CValidatorLocationShrub" {
            return self.validate_shrub(id, &fields, ctx);
        }
        if class == "CValidatorLocationCreep" {
            return self.validate_location_creep(id, &fields, ctx);
        }
        if class == "CValidatorPlayerRequirement" {
            return self.validate_player_requirement(id, &fields, ctx);
        }
        if class == "CValidatorLocationPathable" {
            return self.validate_pathable(id, &fields, ctx);
        }
        if class == "CValidatorLocationCompareRange" {
            return self.validate_compare_range(id, &fields, ctx);
        }
        if class == "CValidatorIsUnitTracked" {
            return self.validate_is_unit_tracked(&fields, ctx);
        }
        if class == "CValidatorCompareTrackedUnitsCount" {
            return self.validate_tracked_units_count(id, &fields, ctx);
        }
        if let Some((_, missing)) = UNPORTED_VALIDATORS.iter().find(|(name, _)| *name == class) {
            return Err(format!("validator {id:?} uses {class}, which needs {missing}"));
        }
        if class == "CValidatorPlayerTalent" {
            return self.validate_player_talent(id, &fields, ctx);
        }
        let Some(unit) = self.units.get(self.unit_selector(&fields, "WhichUnit", ctx)?) else {
            return Ok(false);
        };
        if class == "CValidatorUnitOrderQueue" {
            // 0xc82450 -> 0xc7b5a0: the executing order is visible to its own launch effects.
            let tag = self.unit_selector(&fields, "WhichUnit", ctx)?;
            let found = if let Some(abil) = self.units.active_casts.get(&tag) {
                if field(&fields, "Queued").unwrap_or("0") != "0"
                    || field(&fields, "Target.Value").is_some_and(|v| v != "Unknown")
                    || fields.iter().flat_map(|r| r.nodes.iter()).any(|n| matches!(n.path.as_ref(),
                        "RequiredCmdFlags" | "ExcludedCmdFlags" | "AbilCmdIndex"))
                {
                    return Err(format!("validator {id:?} needs an order queue filter"));
                }
                field(&fields, "AbilLink").is_none_or(|link| link.is_empty() || link == abil)
            } else {
                false
            };
            return match field(&fields, "Find").unwrap_or("0") {
                "0" => Ok(!found),
                "1" => Ok(found),
                find => Err(format!("invalid Find {find:?} of validator {id:?}")),
            };
        }
        match class {
            "CValidatorUnitBehaviorState" => return self.validate_behavior_state(id, &fields, unit),
            "CValidatorUnitType" => return self.validate_unit_type(id, &fields, unit),
            // 0xc818d0 (class id 86, evaluator 0xb51ef0 in table 0x3760ee8): a live unit passes when its filter
            // word `+0x30` has bit 16 (`Heroic`, the type attribute); otherwise, and with no unit, it fails.
            "CValidatorUnitIsHero" => return self.view.unit_filter_bit(unit, "Heroic"),
            "CValidatorUnitCompareBehaviorProbeHits" => {
                let hits = |unit: &Unit, name: &str| unit.pathing_probes.iter()
                    .find(|(key, _)| key == name).map_or(0, |(_, mask)| mask.count_ones() as i32);
                let current = hits(unit, field(&fields, "Behavior").ok_or("missing probe behavior")?);
                let other = match field(&fields, "OtherBehavior").filter(|v| !v.is_empty()) {
                    Some(name) => {
                        let tag = self.unit_selector(&fields, "OtherUnit", ctx)?;
                        hits(self.units.get(tag).ok_or("missing other probe unit")?, name)
                    }
                    None => field(&fields, "Value").unwrap_or("0").parse().map_err(|_| "invalid hit count")?,
                };
                return effect_run::compare_validator(current, other, field(&fields, "Compare").unwrap_or("EQ"))
                    .ok_or_else(|| format!("invalid probe comparison {id}"));
            }
            "CValidatorUnitCompareSpeed" => return self.validate_speed(id, &fields, unit),
            "CValidatorUnitHasBehavior" => return self.validate_has_behavior(id, &fields, unit),
            "CValidatorUnitBehaviorAlias" => return self.validate_behavior_alias(id, &fields, unit),
            "CValidatorUnitCompareTokenCount" => return self.validate_token_count(id, &fields, unit),
            "CValidatorUnitCompareOrderCount" => return self.validate_order_count(id, &fields, unit),
            "CValidatorUnitCompareCooldown" => return self.validate_unit_compare_cooldown(id, &fields, unit),
            "CValidatorUnitCompareBehaviorDuration" => return self.validate_behavior_duration(id, &fields, unit),
            _ => {}
        }
        let operation = field(&fields, "Compare").unwrap_or("EQ");
        let (actual, expected) = match class {
            "CValidatorUnitCompareMarkerCount" => {
                let marker = self.inherited_marker(ctx.node)
                    .ok_or_else(|| format!("{id}: missing marker in the effect tree"))?;
                (self.units.markers.count_on(marker, self.unit_selector(&fields, "WhichUnit", ctx)?)?, i64::from(integer(&fields, "Value", 0)?))
            }
            "CValidatorUnitCompareBehaviorCount" => {
                let behavior = field(&fields, "Behavior");
                let categories = fields
                    .iter()
                    .flat_map(|record| record.nodes.iter())
                    .filter(|node| node.path.as_ref() == "Categories")
                    .filter_map(|node| node.attribute("index"))
                    .filter(|category| {
                        field(&fields, &format!("Categories[{category}]")) == Some("1")
                    })
                    .collect::<BTreeSet<_>>();
                if behavior.is_none() && categories.is_empty() {
                    return Err("behavior count needs a link or category filter".into());
                }
                // 0xc7b990 matches a behavior by its categories (CategoryComparisonMethod) or else by
                // the link; with both set a behavior may match either way.
                if behavior.is_some() && !categories.is_empty() {
                    return Err(format!("validator {id:?} needs the link-or-categories match 0xc7b990"));
                }
                if !categories.is_empty()
                    && field(&fields, "CategoryComparisonMethod").is_some_and(|method| method != "AnyTrue")
                {
                    return Err(format!("validator {id:?} needs CategoryComparisonMethod (0xc7b990)"));
                }
                let set = |selector: &str| {
                    field(&fields, &format!("{selector}.Value"))
                        .or_else(|| field(&fields, selector))
                        .is_some_and(|value| value != "Unknown" && value != "-1")
                };
                // 0xc7ba80 tests ExcludeOriginPlayer (+0x120) first; a set RequireOriginPlayer (+0x140)
                // decides alone, otherwise the caster unit selectors follow.
                for selector in ["ExcludeOriginPlayer", "RequireOriginPlayer"] {
                    if set(selector) {
                        return Err(format!("validator {id:?} needs {selector} (0xc7ba80)"));
                    }
                }
                // The caster unit selectors (+0x130, +0x150) resolve a unit from the validator context
                // (0x828fd0 → 0xa23e80) and compare it with the stack's caster unit (0x63f2d0); a unit
                // that is gone compares as none.
                let resolve = |selector: &str| -> Result<Option<Option<u32>>, String> {
                    if !set(selector) {
                        return Ok(None);
                    }
                    let tag = self.unit_selector(&fields, selector, ctx)
                        .map_err(|error| format!("validator {id:?} {selector}: {error}"))?;
                    Ok(Some(self.units.get(tag).map(|_| tag)))
                };
                let casters = (resolve("ExcludeCasterUnit")?, resolve("RequireCasterUnit")?);
                if categories.len() > 1 {
                    return Err(format!(
                        "validator {id:?} needs multiple-category comparison"
                    ));
                }
                (
                    self.behavior_count(unit, behavior, categories.first().copied(), casters)? as i64,
                    i64::from(integer(&fields, "Value", 0)?),
                )
            }
            "CValidatorUnitFilters" => {
                let specification = field(&fields, "Filters").unwrap_or("-;-");
                let (required, excluded) = specification
                    .split_once(';')
                    .ok_or("invalid target filter expression")?;
                // 0xb51db0 -> 0xc81270 -> 0x63fc50 -> 0x640750: the reference of bits 0..4 is the OtherUnit
                // (`0xc84c70`); `Unknown` leaves the static ref `0x2f74ac0` (no unit, player 16), and with player
                // 16 bits 0..4 are not tested at all (`0x99db70` masks them off).
                let reference = match self.class_default(&fields, &["OtherUnit", "OtherUnit.Value"])? {
                    Some("Unknown") => None,
                    _ => {
                        let other = self.unit_selector(&fields, "OtherUnit", ctx)?;
                        let player = self.units.get(other).map(|other| u32::from(other.owner))
                            .ok_or_else(|| format!("validator {id:?}: OtherUnit without a unit (0x63d5c0)"))?;
                        Some((other, player))
                    }
                };
                for (selection, expected) in [(required, true), (excluded, false)] {
                    for flag in selection
                        .split(',')
                        .filter(|flag| !flag.is_empty() && *flag != "-")
                    {
                        let set = match flag {
                            "Dead" => !unit.is_alive(),
                            // 0x640750 bit 0: the unit is the reference unit `0xc84c70` resolves from `OtherUnit`
                            // (`param_1[7]`, through `0x62f2d0`); `Unknown` leaves no reference unit, so no unit is
                            // `Self`.
                            "Self" | "Player" | "Ally" | "Neutral" | "Enemy" => {
                                let Some((other, player)) = reference else { continue };
                                if flag == "Self" {
                                    self.unit_selector(&fields, "WhichUnit", ctx)? == other
                                } else if !expected {
                                    // Only excluded relation bits are tested: the target's owner (`+0x44`) is the
                                    // player (bit 1), else in the defeat table (kind 7, bit 2), the passive one
                                    // (kind 0, bit 3) or neither (bit 4).
                                    let owner = u32::from(unit.owner);
                                    let relation = if owner == player {
                                        "Player"
                                    } else if self.view.alliance_mask(7, player) >> owner & 1 != 0 {
                                        "Ally"
                                    } else if self.view.alliance_mask(0, player) >> owner & 1 != 0 {
                                        "Neutral"
                                    } else {
                                        "Enemy"
                                    };
                                    relation == flag
                                } else {
                                    continue;
                                }
                            }
                            "ImmuneToFriendlyAbilities" | "Dazed" => {
                                self.catalog.get(
                                    "unit",
                                    &unit.unit_type,
                                    &format!("FlagArray[{flag}]"),
                                ) == Ok("1")
                                    || self.catalog.get(
                                        "unit",
                                        &unit.unit_type,
                                        &format!("Attributes[{flag}]"),
                                    ) == Ok("1")
                                    || unit
                                        .buffs
                                        .values()
                                        .flatten()
                                        .any(|stack| stack.flags.get(flag) == Some(&true))
                            }
                            // 0xc81270 (class id 0x32) tests the unit through 0x63fc50 -> 0x640670 ->
                            // 0x640750, the filter test of the searches.
                            _ => self
                                .view
                                .unit_filter_bit(unit, flag)
                                .map_err(|error| format!("validator {id:?}: {error}"))?,
                        };
                        if set != expected {
                            return Ok(false);
                        }
                    }
                }
                return Ok(true);
            }
            "CValidatorUnitCompareVital" => {
                let (slot, maximum) = match field(&fields, "Vital").unwrap_or("Life") {
                    "Life" => (0, unit.vitals.life_max),
                    "Shields" => (1, unit.vitals.shields_max),
                    "Energy" => (2, unit.vitals.energy_max),
                    vital => return Err(format!("unsupported vital {vital:?}")),
                };
                let current = i64::from(unit.current_vitals[slot]);
                let maximum = i64::from(maximum.unwrap_or_default());
                let expected = i64::from(fixed(&fields, "Value", 0)?);
                match field(&fields, "Type")
                    .or_else(|| field(&fields, "ValueType"))
                    .unwrap_or("Current")
                {
                    "Current" => (current, expected),
                    "Maximum" => (maximum, expected),
                    // 0xc85450 type 2 -> 0xaac150: 0x1000 for a zero maximum, else `min(max, current) << 12 / max`
                    // (a negative current gives 0).
                    "Fraction" => {
                        let fraction = if maximum == 0 {
                            0x1000
                        } else if current < 0 {
                            0
                        } else {
                            (maximum.min(current) << 12) / maximum
                        };
                        (fraction, expected)
                    }
                    kind => return Err(format!("unsupported vital comparison {kind:?}")),
                }
            }
            // 0xc7e340 (class id 0x4c, table 0x3760ee8): the unit's damage-taken time +0x2a4 << 4
            // while +0x3b bit 3 is set (the unit took damage), else 0x7fffffff, against `Value` by `Compare`.
            "CValidatorUnitCompareDamageTakenTime" => {
                let time = unit.damage_taken_time.map_or(i32::MAX, |time| time.wrapping_shl(4));
                (i64::from(time), i64::from(fixed(&fields, "Value", 0)?))
            }
            _ => {
                return Err(format!(
                    "validator {id:?} uses {class}, which needs live evaluation"
                ))
            }
        };
        effect_run::compare_validator(actual, expected, operation)
            .ok_or_else(|| format!("unsupported validator comparison {operation:?}"))
    }
}

struct Apply<'a, 'world> {
    effects: &'a mut Effects<'world>,
    behavior: &'a str,
    caster: BuffSource,
    target: u32,
    /// The applying effect's node: the stack gets a clone of it (`0xc1adf0` -> `0xa1e580`).
    node: u32,
    block: ApplyBehaviorBlock,
    error: Option<String>,
}

impl ApplyBehaviorHost for Apply<'_, '_> {
    fn open_scope(&mut self) {}
    fn close_scope(&mut self) {}
    fn note_which_unit(&mut self) {}
    fn which_unit(&mut self) -> bool {
        self.effects.units.get(self.target).is_some()
    }
    fn response(&mut self, _: u32) {}
    fn caster_player_note(&mut self) {}
    fn behavior_link(&mut self) -> Link {
        Link { id: None }
    }
    fn block(&mut self) -> ApplyBehaviorBlock {
        self.block
    }
    fn flags(&mut self) -> u32 {
        0
    }
    fn add(&mut self, _: Link) -> AddPath {
        if self.error.is_some() {
            return AddPath::NotCreated;
        }
        match self
            .effects
            .add_buff(self.target, self.behavior, self.caster, Some(self.node))
        {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(error);
                AddPath::NotCreated
            }
        }
    }
    fn find_buff(&mut self, _: Link) -> Option<u32> {
        None
    }
    fn set_duration(&mut self, _: i32) {}
}

#[derive(Clone, Copy)]
pub(super) enum BuffSource {
    Unit(u32),
    Player(u8),
}

#[allow(clippy::too_many_arguments)]
pub(super) fn add_buff(
    catalog: &ScriptCatalog,
    table: &RandomTable,
    streams: &mut [EngineRandom; STREAM_COUNT],
    units: &mut UnitPool,
    objects: &Objects,
    view: SearchView<'_>,
    persistents: &mut PersistentPool,
    start_loop: u32,
    target: u32,
    name: &str,
    source: BuffSource,
) -> Result<AddPath, String> {
    Effects {
        catalog,
        table,
        streams,
        units,
        objects,
        view,
        guard: EffectGuard::default(),
        error: None,
        nodes: Default::default(),
        node_points: Default::default(),
        node_lengths: Default::default(),
        token_queues: Vec::new(),
        persistents,
        persistents_start_loop: start_loop,
    }
    // A fresh root node either way: `0xa57ad0` for a unit (type behaviors, `UnitBehaviorAdd`), `0xa57920` for
    // the player of `UnitBehaviorAddPlayer` (`0x20497e0`).
    .add_buff(target, name, source, None)
}

impl Effects<'_> {
    /// `parent`: `None` for the fresh root node of `0xa57ad0`, which `0xc1adf0` keeps; otherwise the stack's node is
    /// a clone of that node (`0xa1e580`, 0 when the node is unknown).
    fn add_buff(&mut self, target: u32, name: &str, source: BuffSource, parent: Option<u32>) -> Result<AddPath, String> {
        // A Galaxy add can install a counter absent from the unit type.
        // 0xc39720 sends Create and initializes the count, with no buff duration draw.
        if std::env::var_os("TANK_DBG_HS").is_some()
            && matches!(target, 218103809 | 222298113) {
            eprintln!("HS add_buff target={target:#x} name={name} parent={parent:?} loop={}", self.persistents_start_loop);
        }
        if self.catalog.record_class("behavior", name)? == "CBehaviorTokenCounter" {
            let unit = self.units.get(target).ok_or("counter needs a live unit")?;
            if unit_type_behavior_links(self.catalog, unit)?.iter().any(|id| id == name) {
                return Err(format!("0xc39720: refreshing existing counter {name}"));
            }
            let spec = self.catalog.token_counter(name)?;
            let initial = initial_token_state(unit, name, &spec)?;
            let owner = self.units.get(target).map_or(0x10, |unit| unit.owner);
            let index = self.units.create_behavior_crc(
                self.catalog, owner, target, name, "CBehaviorTokenCounter", self.persistents_start_loop,
            )?;
            match source {
                BuffSource::Unit(tag) if tag != target => {
                    let player = self.units.get(tag).map_or(16, |unit| unit.owner);
                    self.units.behavior_crc.from_context(index, player);
                }
                BuffSource::Player(player) => self.units.behavior_crc.from_context(index, player),
                BuffSource::Unit(_) => {}
            }
            self.behavior_change(target, name, 0, None)?;
            // 0xc39720 starts with 0xa96540, which adds the behavior's count (0xa96671).
            self.units.tech_event("behavior+", name);
            let unit = self.units.get_mut(target).expect("live counter owner");
            unit.tech_behaviors += 1;
            unit.token_counters.insert(name.to_owned(), initial);
            return Ok(AddPath::Created);
        }
        let (caster, caster_player) = match source {
            BuffSource::Unit(tag) => (tag, self.units.get(tag).map_or(16, |unit| unit.owner)),
            BuffSource::Player(player) => (0, player),
        };
        let owner = if caster == target { self.units.get(target) } else { None };
        let buff = self.catalog.buff_for_unit(name, owner)?;
        if !buff.unevaluated.is_empty() {
            return Err(format!(
                "behavior {name:?} needs live evaluation of {}",
                buff.unevaluated.join(", ")
            ));
        }
        let id = self.units.next_buff_id();
        // A stack can end during a probe callback and be reapplied before
        // vt+0x90 destroys the behavior. The same object takes the refresh
        // path (0xc19865), retaining its original update gate.
        let unit = self.units.get_mut(target).ok_or("behavior needs a live unit")?;
        let existing = unit.resume_behavior(name);
        let created = existing.is_none();
        let (behavior_id, update_from) = existing.unwrap_or((id, self.persistents_start_loop));
        // 0xc19650 keeps the caster slot's enabled count (`+0xd0[0xf2d5c0(caster)]`) for the change it raises
        // at its end (0xc133a0); 0xc157f0 starts with 0xa96540, which raises Create (0xa9683b).
        let slot = usize::from(caster_player).min(16);
        let count_before = self.enabled_slot_count(target, name, slot);
        if created {
            let owner = self.units.get(target).map_or(0x10, |unit| unit.owner);
            let index = self.units.create_behavior_crc(
                self.catalog, owner, target, name, "CBehaviorBuff", update_from,
            )?;
            if caster != target {
                self.units.behavior_crc.from_context(index, caster_player);
            }
            self.behavior_change(target, name, 0, None)?;
        }
        let mut next_period = buff.period;
        let path = if created {
            AddPath::Created
        } else {
            // 0xc19650 tries capped stacks of this caster before the global cap. The default replace mode
            // takes the shortest remaining stack (0xc10c20); 0xc19bd0 ends it through 0xc1b620(stack, 1, no
            // cancel, 3): no Cancel or Final effect, DisableEffect when it was the last enabled stack.
            for (limit, only_caster) in [(buff.caster_stack_limit, true), (buff.stack_limit, false)] {
                if limit == 0 {
                    continue;
                }
                let stacks = &self.units.get(target).expect("live buff target").buffs;
                let Some(stacks) = stacks.get(name) else { continue };
                let eligible = || {
                    stacks.iter().filter(|stack| {
                        !only_caster
                            || (stack.caster == caster
                                && (caster != 0 || stack.caster_player == caster_player))
                    })
                };
                if eligible().count() >= limit as usize {
                    let replaced = eligible()
                        .min_by_key(|stack| stack.remaining)
                        .expect("positive stack cap");
                    let ctx = Context { caster: replaced.caster, source: target, target, node: 0 };
                    // 0xc19bd0 keeps the earliest countdown among replaced
                    // stacks unless RefreshPeriod is set. 0xc19865 restores it.
                    if buff.buff_flags & (1 << 11) == 0 {
                        if let Some(timer) = &replaced.periodic {
                            next_period = next_period.min(timer.remaining);
                        }
                    }
                    let replaced = replaced.id;
                    self.end_stack(ctx, name, replaced, false, false, 3)?;
                }
            }
            AddPath::Refreshed(0)
        };
        let random = behavior_buff::random_duration(
            &mut self.streams[BUFF_DURATION_STREAM],
            self.table,
            buff.minimum,
            buff.maximum,
        );
        let duration = behavior_buff::stack_duration(buff.duration, random, (0, 0));
        // An effect tree keeps the dealt-damage modifiers its root read (0xa862f0), so a stack that ended still counts.
        // Bits of `EDamageKind`: 1 Basic, 2 Ability.
        let modified = u8::from(buff.basic_damage_fraction != 0 || buff.basic_damage_scaled != 0) << 1
            | u8::from(buff.ability_damage_fraction != 0) << 2;
        if modified != 0 {
            *self.units.damage_modified.entry(target).or_default() |= modified;
        }
        // 0xa3f500: the limit and the fractions of the unit's vital maxima (0xaaa720).
        let maxima = self.units.get(target).expect("live buff target").max_vitals;
        let shield = maxima.iter().zip(buff.shield.1).fold(buff.shield.0, |sum, (&max, fraction)| {
            sum.wrapping_add(((i64::from(fraction) * i64::from(max)) >> 12) as i32)
        });
        let stack = BuffStack {
            behavior_id,
            update_from,
            id,
            caster,
            caster_player,
            duration,
            remaining: duration,
            permanent: buff.permanent,
            enabled_while_dead: buff.enabled_while_dead,
            shares_sight: buff.share_sight,
            move_speed_factor: buff.move_speed_factor,
            basic_damage_fraction: buff.basic_damage_fraction,
            basic_damage_scaled: buff.basic_damage_scaled,
            heal_dealt_additive: buff.heal_dealt_additive,
            ability_damage_fraction: buff.ability_damage_fraction,
            sort_index: buff.sort_index,
            categories: buff.categories,
            flags: buff.state_flags,
            state: 0,
            buff_flags: buff.buff_flags,
            damage_response: buff.damage_response,
            shield: [if buff.shield.2 { shield } else { 0 }, shield],
            armor_modification: buff.armor_modification,
            death_response: buff.death_response,
            ability_link_disables: buff.ability_link_disables,
            ability_link_enables: buff.ability_link_enables,
            ability_class_disables: buff.ability_class_disables,
            ability_class_enables: buff.ability_class_enables,
            vital_modifications: buff.vital_modifications,
            enable_effect: buff.enable_effect,
            disable_effect: buff.disable_effect,
            cancel_effect: buff.cancel_effect,
            final_effect: buff.final_effect,
            expire_effect: buff.expire_effect,
            periodic: (buff.period > 0).then_some(PeriodicBuff {
                interval: buff.period,
                remaining: if next_period > 0 { next_period } else { buff.period },
                limit: buff.period_limit,
                count: 0,
                effect: buff.periodic_effect,
            }),
            remove_validators: buff.remove_validators,
            disable_validators: buff.disable_validators,
            node_chain: Vec::new(),
            channel: 0,
            node_lives: Vec::new(),
            context: None,
            node_chain_rooted: false,
        };
        let disabled: Vec<_> = stack.flags.keys().filter_map(|k| k.strip_prefix("DisableBehavior.").map(str::to_owned)).collect();
        let mut stack = stack;
        let mut ctx = Context { caster, source: target, target, node: 0 };
        let link_index = super::behavior_pool::BehaviorPool::link_index(self.catalog, name)
            .map_err(|rva| format!("behavior catalog link {name:?}: 0x{rva:x}"))?;
        let note_behavior = |life: &super::context_life::Life| life.note(|notes| notes.behavior = Some(link_index));
        // `0xc1adf0`: a root with its behavior link set already is kept as the stack's own.
        let kept = parent.filter(|&node| node != 0 && self.nodes.borrow()[node as usize - 1].life.is_behavior_root());
        match parent {
            // `0xa57ad0`'s root, which `0xc1adf0` keeps and sets the target of again.
            None => {
                ctx = self.root_node(ctx);
                let life = self.nodes.borrow()[ctx.node as usize - 1].life.clone();
                note_behavior(&life);
                // `0xa57ad0` / `0x20497e0`: `+0x58` is the caster, or the player's place (no tag, flags 0xa0) at the unit.
                match source {
                    BuffSource::Unit(tag) => {
                        let tags = [tag, target];
                        life.launch(Setters::default(), tags.map(|unit| Slot { unit, point: None }),
                            tags.map(|tag| self.units.get(tag).map_or(0, |unit| unit.facing)));
                    }
                    BuffSource::Player(player) => life.set_place(0, self.player_place(player, target)?),
                }
                life.retarget();
            }
            Some(0) => {}
            Some(_) if kept.is_some() => {
                ctx.node = kept.expect("kept root");
                let entry = &mut self.nodes.borrow_mut()[ctx.node as usize - 1];
                entry.life.retarget();
                entry.hold.get_or_insert_with(|| entry.life.hold());
            }
            Some(node) => {
                ctx = self.clone_node(Context { node, ..ctx });
                // `+0x58` stays the parent's (`0xa22660`); `0xc1adf0` sets the target alone.
                let parent = self.nodes.borrow()[node as usize - 1].life.clone();
                let source = parent.slot(1)?.map_or_else(Slot::default, |(slot, _)| slot);
                self.nodes.borrow()[ctx.node as usize - 1].life.launch(Setters::target(0),
                    [source, Slot { unit: ctx.target, point: None }],
                    [parent.facing(1), self.units.get(ctx.target).map_or(0, |unit| unit.facing)]);
                note_behavior(&self.nodes.borrow()[ctx.node as usize - 1].life);
            }
        }
        // The stack keeps its context (0xc1adf0), and with it only the memory of those above.
        if ctx.node != 0 {
            let mut nodes = self.nodes.borrow_mut();
            stack.context = nodes[ctx.node as usize - 1].hold.take();
            let mut node = ctx.node;
            while node != 0 && node != ROOT_PARENT {
                let entry = &nodes[node as usize - 1];
                stack.node_lives.push(entry.life.clone());
                node = entry.parent;
            }
        }
        (stack.node_chain, stack.node_chain_rooted) = self.node_chain(ctx.node)?;
        if let Some(slot) = self.inherited_marker(ctx.node) {
            self.units.markers.attach(slot, target)?;
        }
        self.shield_change(target, stack.shield[1] - stack.shield[0])?;
        // 0xc1adf0 stores the stack, then its state (0xc1bef0 without the refresh checks) at `+0x4f`. An
        // enabled stack joins the enabled count and the first one runs EnableEffect (0xc16f60); a removed one
        // ends at once through 0xc1b620(stack, 0, cancel, 2).
        if stack.buff_flags & 1 != 0 {
            stack.channel = self.persistents.channel;
            self.persistents.augments.adjust_channel(stack.channel, true)?;
        }
        let enable_effect = stack.enable_effect.clone();
        self.units.behavior_crc.time_scale(self.catalog, target, name, stack.id, caster)?;
        let stacks = self.units.get_mut(target).expect("live buff target").buffs.entry(name.to_owned()).or_default();
        stacks.push(stack);
        // 0xc1adf0 -> 0x98d910 at 0xc1b225: the stack's behavior count for its player.
        self.units.tech_event("buff+", name);
        let stored = &self.units.get(target).expect("live buff target").buffs[name];
        let state = self.stack_state(ctx, name, stored.last().expect("stored stack"))?;
        self.units.get_mut(target).expect("live buff target").buffs.get_mut(name).expect("live buff")
            .last_mut().expect("stored stack").state = state;
        if state == 0 && self.active_stacks(target, name) == 1 {
            if let Some(effect) = enable_effect {
                self.run_stack_effect(&effect, ctx, name)?;
            }
        }
        // 0xc1adf0 ends with vt+0xb0.
        self.units.behavior_crc.relink(target, name);
        if state == 0 {
            for link in disabled { self.refresh_stack_states(target, &link)?; }
        }
        // 0xc1adf0 in the new-behavior mode 2 raises Increase (0xc1b423) before a removed stack ends.
        if created {
            self.stack_change(target, name, 3, None, caster)?;
        }
        if state == 2 {
            self.end_stack(ctx, name, id, true, true, 2)?;
        }
        // 0xc198bf -> 0xc1a830 writes both duration fields of every
        // stack. The duration extension is zero on this application path.
        if !created && buff.buff_flags & (1 << 7) != 0 {
            if let Some(stacks) = self.units.get_mut(target).and_then(|u| u.buffs.get_mut(name)) {
                for stack in stacks {
                    stack.duration = buff.duration.max(0);
                    stack.remaining = stack.duration;
                }
            }
        }
        self.sync_buff_modifications(target, name, &buff.vital_modifications)?;
        // `0xc13df0` refreshes this behavior's area-notify entry before its Initial/Refresh effect runs.
        {
            let point = parent
                .filter(|&node| node != 0)
                .and_then(|node| {
                    self.target_place(Context { caster, source: target, target, node })
                });
            let spec = super::pool7c::behavior_notify_spec(self.catalog, name)?;
            let owner_tag = if caster != 0 { caster } else { target };
            let owner_unit = self.units.get(owner_tag);
            let owner_ok = owner_unit.is_some_and(|unit| unit.is_alive());
            let owner_player = owner_unit.map_or(caster_player, |unit| unit.owner);
            if owner_ok && spec.eligible() {
                let location = super::pool7c::notify_location(&self.view, self.units.get(target), point, target)?;
                self.persistents.pool7c.set_behavior(target, name, spec, owner_ok, owner_player, location);
            } else {
                self.persistents.pool7c.clear_behavior(target, name);
            }
        }
        // A new behavior then runs InitialEffect (0xc157f0, `+0x268` at 0xc15dc3); a stack added to a
        // present one runs RefreshEffect (0xc19650, `+0x270` at 0xc19984).
        let effect = if created { buff.initial_effect } else { buff.refresh_effect };
        if let Some(effect) = effect {
            self.run_stack_effect(&effect, ctx, name)?;
        }
        // 0xc133a0 ends 0xc19650: the slot's count unchanged is Refresh, grown Increase, shrunk Decrease.
        if !created {
            let count_after = self.enabled_slot_count(target, name, slot);
            let kind = match count_before.cmp(&count_after) {
                std::cmp::Ordering::Equal => 2,
                std::cmp::Ordering::Less => 3,
                std::cmp::Ordering::Greater => 4,
            };
            self.stack_change(target, name, kind, None, caster)?;
        }
        Ok(path)
    }
}

impl Effects<'_> {
    pub(super) fn query_token_count(&self, unit: &Unit, token_id: &str) -> Result<(i32, bool), String> {
        query_token_count_with(self.catalog, unit, token_id)
    }

    /// `CEffectModifyTokenCount` (`0xb2e180` / `0xc50d60` check, `0xb267c0` / `0xc50b40` execute).
    ///
    /// Resolves `WhichUnit` (`+0x130`, `0x5f8540` default `"Caster"`), `ContextUnit` (`+0x140`, `0x5f8540`
    /// default `"Caster"`), `TokenId` (`+0x150`), `Operation` (`+0x8` in `*(entry + 0x70)`, `0x61f8a0` default
    /// `0 = Add`), and `Value` (`+0xc`, `0x61f8a0` default `0`), then dispatches message `0` (`0xa58ab0`) to
    /// every matching `CBehaviorTokenCounter` (`0xc39ae0` -> `0xc39ed0` -> `0xc393a0` -> `0xc39670` -> `0xc38f40`).
    fn modify_token_count(
        &mut self,
        id: &str,
        layers: &[&CatalogRecord],
        ctx: Context,
    ) -> Result<(), String> {
        let Some((target, token_id, operation, value)) = token_modify_request(self.units, id, layers, ctx)? else {
            return Ok(());
        };
        let context = token_effect_unit(id, layers, "ContextUnit", ctx)?;
        let context = if self.units.get(context).is_some() { context } else { 0 };
        // Message 0 goes to each behavior of the unit in turn (`0xa58ab0`); a counter that changes queues its
        // events and dispatches them before the next behavior gets the message (`0xc39ed0` -> `0xc39670`).
        for link in token_counter_links(self.catalog, self.units, target, &token_id)? {
            let key = (target, link.clone());
            let active = self.token_queues.iter().position(|(queue, _)| *queue == key);
            let queued = active.map_or(0, |index| self.token_queues[index].1.len());
            let mut events = modify_token_counter(self.catalog, self.units, id, target, &link, &operation, value, queued)?;
            events.iter_mut().for_each(|event| event.context = context);
            refresh_token_vitals(self.catalog, self.units, target)?;
            if let Some(index) = active {
                // Nested change of a counter that is dispatching: `0xc39670` only decrements the depth (`+0xe0`) and
                // the outer dispatch loop runs the appended events.
                self.token_queues[index].1.extend(events);
                continue;
            }
            self.token_queues.push((key.clone(), events));
            let result = self.dispatch_token_events(&key);
            self.token_queues.retain(|(queue, _)| *queue != key);
            result?;
        }
        Ok(())
    }

    /// `0xc39670` -> `0xc38f40`: run the queued events of one counter in order, reading the queue length each step.
    fn dispatch_token_events(&mut self, key: &(u32, String)) -> Result<(), String> {
        let mut index = 0;
        loop {
            let Some(event) = self
                .token_queues
                .iter()
                .find(|(queue, _)| queue == key)
                .and_then(|(_, events)| events.get(index).cloned())
            else {
                return Ok(());
            };
            index += 1;
            if let Some(effect) = &event.effect {
                // `0xc38f40` launches through the behavior (`0xa96180`): a new effect tree whose caster and target
                // are the counter's unit (unit-type behaviors are started by their own unit).
                self.run_effect(effect, Context { caster: key.0, source: key.0, target: key.0, node: 0 })?;
            }
            // The effect (0xa96180) precedes the event (0xadddf0).
            if !event.event_id.is_empty() {
                let spec = self.catalog.token_counter(&key.1)?;
                self.units.behavior_events.push(hots_replay_core::galaxy_runtime::WorldEvent::UnitToken(
                    hots_replay_core::galaxy_runtime::TokenInput {
                        unit: key.0,
                        event: event.event_id.clone(),
                        behavior: key.1.clone(),
                        context: event.context,
                        values: [event.queued[0], event.queued[1], spec.max, spec.min],
                    },
                ));
            }
        }
    }
}

/// The `CBehaviorUnitTracker` fields its list code reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TrackerSpec {
    /// `MaxTrackedUnits` (0 = no limit, `0xb1f130`).
    max: u32,
    /// `UnitAddedAtMaxRule` (`+0x1d8`, EBehaviorUnitTrackerAtMaxRule 0x2bed4f0) is `ReplaceOldest` (1).
    replace_oldest: bool,
    /// `UseSharedList` (`+0x1dc`) and `SharedListPersistsForever` (`+0x1dd`).
    shared_persistent: bool,
}

fn tracker_spec(catalog: &ScriptCatalog, link: &str) -> Result<TrackerSpec, String> {
    let (class, layers) = catalog.record_layers("behavior", link)?;
    if class != "CBehaviorUnitTracker" {
        return Ok(TrackerSpec { max: 0, replace_oldest: false, shared_persistent: false });
    }
    let flag = |path| match field(&layers, path) {
        None | Some("0") => Ok(false),
        Some("1") => Ok(true),
        Some(other) => Err(format!("CBehaviorUnitTracker {link:?} {path} {other:?} is not a bool")),
    };
    let replace_oldest = match field(&layers, "UnitAddedAtMaxRule") {
        None | Some("Ignore") | Some("Unknown") => false,
        Some("ReplaceOldest") => true,
        Some(other) => return Err(format!("CBehaviorUnitTracker {link:?} UnitAddedAtMaxRule {other:?} is unknown")),
    };
    Ok(TrackerSpec {
        max: integer(&layers, "MaxTrackedUnits", 0)?,
        replace_oldest,
        shared_persistent: flag("UseSharedList")? && flag("SharedListPersistsForever")?,
    })
}

/// `0xb1f130`: at the limit (`MaxTrackedUnits` set and reached) only `ReplaceOldest` adds. A tag already in the list
/// moves to the end (`0xb20400` then `0xb1fda0`); a new tag at the limit replaces the oldest (index 0).
fn tracker_add(tracked: &mut Vec<u32>, tag: u32, spec: TrackerSpec) {
    let at_max = spec.max != 0 && tracked.len() as u64 == u64::from(spec.max);
    if at_max && !spec.replace_oldest {
        return;
    }
    if let Some(index) = tracked.iter().position(|&existing| existing == tag) {
        tracked.remove(index);
    } else if at_max {
        tracked.remove(0);
    }
    tracked.push(tag);
}

/// A `CBehaviorUnitTracker` type behavior of a new unit (`0xa40340` -> `0xb1cff0`, init `0xb1fe10`). Its list
/// starts empty; with `UseSharedList` the init joins the shared list of its link (`0xb1f6b0`, made on first use,
/// kept forever with `SharedListPersistsForever`).
pub(super) fn add_unit_tracker(
    catalog: &ScriptCatalog,
    units: &mut UnitPool,
    tag: u32,
    link: &str,
    count: u32,
) -> Result<(), String> {
    let (_, layers) = catalog.record_layers("behavior", link)?;
    let shared = field(&layers, "UseSharedList").is_some_and(|value| value != "0");
    if count != 1 || units.get(tag).is_some_and(|unit| unit.unit_trackers.contains_key(link)) {
        return Err(format!("CBehaviorUnitTracker {link:?}: several instances on one unit need 0xa963d0 ordering"));
    }
    if shared && units.get(tag).is_some() {
        units.ensure_tracker(link, tracker_spec(catalog, link)?.shared_persistent).references += 1;
    }
    let id = units.next_buff_id();
    if let Some(unit) = units.get_mut(tag) {
        unit.unit_trackers.insert(
            link.to_owned(),
            super::unit_pool::UnitTrackerState { id, tracked: Vec::new(), shared },
        );
    }
    Ok(())
}

/// Behavior links on `unit` from its unit type's `BehaviorArray` (`0xa40340` deduplicated in first-slot
/// order, empty and absent links skipped).
pub(super) fn unit_type_behavior_links(catalog: &ScriptCatalog, unit: &Unit) -> Result<Vec<String>, String> {
    let (_, layers) = catalog.record_layers("unit", &unit.unit_type)?;
    let mut links = Vec::new();
    for link in ScriptCatalog::array_slots(&layers, "BehaviorArray")?
        .values()
        .filter_map(|slot| slot.attribute("Link"))
    {
        if link.is_empty() || catalog.contains("behavior", link) != Some(true) {
            continue;
        }
        if !links.iter().any(|existing| existing == link) {
            links.push(link.to_owned());
        }
    }
    for link in &unit.type_change_behaviors {
        if !links.contains(link) {
            links.push(link.clone());
        }
    }
    for link in unit.token_counters.keys() {
        if !links.contains(link) {
            links.push(link.clone());
        }
    }
    Ok(links)
}

fn vital_reports(mods: &super::unit_pool::VitalModifications) -> u32 {
    (0..2)
        .filter(|&vital| {
            mods.max_add[vital] != 0 || mods.max_fraction[vital] != 0 || mods.max_multiplier[vital] != 0
        })
        .count() as u32
}

/// Apply only the difference from the previous token contribution, so changing a counter
/// cannot remove and reapply the entire buff (and adjust current life twice).
pub(super) fn refresh_token_vitals(catalog: &ScriptCatalog, units: &mut UnitPool, tag: u32) -> Result<(), String> {
    let Some(unit) = units.get_mut(tag) else { return Ok(()) };
    let mut events = 0u32;
    let names = unit.buffs.keys().cloned().collect::<Vec<_>>();
    for name in names {
        let Some(old) = unit.buffs[&name].first().map(|stack| stack.vital_modifications) else {
            continue;
        };
        let audit = catalog.simple_buff(&name)?;
        if !audit.unevaluated.iter().any(|field| field.ends_with(".AccumulatorArray")) {
            continue;
        }
        let new = catalog.buff_for_unit(&name, Some(unit))?.vital_modifications;
        if old == new {
            continue;
        }
        let mut delta = new;
        for i in 0..3 {
            delta.max_add[i] = new.max_add[i].wrapping_sub(old.max_add[i]);
            delta.max_fraction[i] = new.max_fraction[i].wrapping_sub(old.max_fraction[i]);
            delta.max_multiplier[i] = new.max_multiplier[i].wrapping_sub(old.max_multiplier[i]);
            delta.regen_add[i] = new.regen_add[i].wrapping_sub(old.regen_add[i]);
            delta.regen_multiplier[i] = new.regen_multiplier[i].wrapping_sub(old.regen_multiplier[i]);
        }
        for stack in unit.buffs.get_mut(&name).expect("existing buff") {
            stack.vital_modifications = new;
        }
        let applied = unit.applied_buff_slots.get(&name).copied().unwrap_or([0; 17]);
        for count in applied.into_iter().filter(|&count| count != 0) {
            unit.apply_vital_modifications(&delta, i32::from(count));
            events = events.saturating_add(vital_reports(&delta));
        }
    }
    units.property_events = units.property_events.saturating_add(events);
    Ok(())
}

/// Query behavior token count (`0xa58e90` query `0x1f`) across all behaviors of `unit`.
///
/// Returns `(sum, found)` in 20.12 fixed point:
/// - `CBehaviorTokenCounter` (`0xc39cc0`): adds its count (`+0xc0`) and sets `found = true` when its
///   `TokenId` (`+0x1c0`) equals `token_id`.
/// - All other 16 concrete behavior classes in `EClassIdCBehavior` (`0x2bee0b0`) have no `0x1f` effect:
///   `CBehaviorBuff` (`0xc177d0`), `CBehaviorVeterancy` (`0xbfe3a0` -> `0xa99490` `case 0x1f: break`),
///   `CBehaviorConjoined` (`0xc33610`), `CBehaviorReveal` (`0xc1e820`), `CBehaviorUnitTracker` (`0xb202f0`),
///   and the remaining classes inheriting `CBehavior::Query` (`0xa9b540`).
pub(super) fn query_token_count_with(
    catalog: &ScriptCatalog,
    unit: &Unit,
    token_id: &str,
) -> Result<(i32, bool), String> {
    let mut count = 0i32;
    let mut found = false;
    for link in unit_type_behavior_links(catalog, unit)? {
        let (class, layers) = catalog.record_layers("behavior", &link)?;
        match class {
            "CBehaviorTokenCounter" => {
                // Use the child's expanded layers, exactly as token_counter does.
                // The inherited raw TokenId can still be the literal ##id##.
                if field(&layers, "TokenId").is_some_and(|token| !token.is_empty() && token != token_id) {
                    continue;
                }
                let spec = catalog.token_counter(&link)?;
                if spec.token_id == token_id {
                    let value = read_token_counter_value(unit, &link, &spec)?;
                    count = count.wrapping_add(value);
                    found = true;
                }
            }
            "CBehaviorBuff"
            | "CBehaviorVeterancy"
            | "CBehaviorAbility"
            | "CBehaviorClickResponse"
            | "CBehaviorConjoined"
            | "CBehaviorCreepSource"
            | "CBehaviorCursorOverride"
            | "CBehaviorHeroPlaystyle"
            | "CBehaviorMousePointUpdater"
            | "CBehaviorPathingTypeProbes"
            | "CBehaviorReveal"
            | "CBehaviorThreat"
            | "CBehaviorTimestamp"
            | "CBehaviorTrail"
            | "CBehaviorUnitTracker"
            | "CBehaviorWander"
            | "CBehavior" => {}
            other => {
                return Err(format!(
                    "behavior {link:?} ({other}) needs query 0x1f handler (0xa58e90)"
                ));
            }
        }
    }
    Ok((count, found))
}

pub(super) fn initial_token_state(
    unit: &Unit,
    behavior_link: &str,
    spec: &super::TokenCounterSpec,
) -> Result<super::unit_pool::TokenCounterState, String> {
    let value = read_token_counter_value(unit, behavior_link, spec)?;
    Ok(super::unit_pool::TokenCounterState {
        value, previous: value, at_max: spec.max <= value, at_min: value <= spec.min,
    })
}

fn read_token_counter_value(
    unit: &Unit,
    behavior_link: &str,
    spec: &super::TokenCounterSpec,
) -> Result<i32, String> {
    if let Some(state) = unit.token_counters.get(behavior_link) {
        return Ok(state.value);
    }
    if let Some(&value) = unit.tokens.get(behavior_link) {
        return Ok(value);
    }
    let init = spec.initial_value();
    for event in &spec.init_events {
        if token_valid_range_matches(event, init, init)
            && (event.effect.is_some() || !event.event_id.is_empty())
        {
            return Err(format!(
                "CBehaviorTokenCounter {behavior_link:?} InitEvents: needs 0xc39720 unit-creation execution"
            ));
        }
    }
    Ok(init)
}

/// Fields of a `CEffectModifyTokenCount` (`0xc50b40`): the unit, `TokenId`, `Operation` and `Value`, or `None` when
/// the selected unit is gone.
fn token_modify_request(
    units: &UnitPool,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<Option<(u32, String, String, i32)>, String> {
    for record in layers {
        if record.id.starts_with("__default__:") {
            continue;
        }
        for node in record.nodes.iter() {
            match node.path.as_ref() {
                ""
                | "Chance"
                | "ValidatorArray"
                | "Name"
                | "EditorCategories"
                | "EditorComment"
                | "DebugTrace"
                | "DisableActorMessages"
                | "CollationId"
                | "EffectCategory"
                | "TokenId"
                | "Operation"
                | "Value"
                | "WhichUnit"
                | "WhichUnit.Value"
                | "WhichUnit.Effect"
                | "WhichUnit.History"
                | "ContextUnit"
                | "ContextUnit.Value"
                | "ContextUnit.Effect"
                | "ContextUnit.History" => {}
                path => {
                    return Err(format!(
                        "CEffectModifyTokenCount {id:?} {path}: needs 0xc50b40 field evaluation"
                    ));
                }
            }
        }
    }
    let target = token_effect_unit(id, layers, "WhichUnit", ctx)?;
    if units.get(target).is_none() {
        return Ok(None);
    }
    let _context_tag = token_effect_unit(id, layers, "ContextUnit", ctx)?;
    let token_id = field(layers, "TokenId").unwrap_or("").to_owned();
    let operation = field(layers, "Operation").unwrap_or("Add").to_owned();
    let value = fixed(layers, "Value", 0)?;
    Ok(Some((target, token_id, operation, value)))
}

/// The `CBehaviorTokenCounter`s of `target` whose `TokenId` (`+0x1c0`) is the message's (`0xc39ae0`).
fn token_counter_links(
    catalog: &ScriptCatalog,
    units: &UnitPool,
    target: u32,
    token_id: &str,
) -> Result<Vec<String>, String> {
    let unit = units.get(target).expect("live token unit");
    let mut links = Vec::new();
    for link in unit_type_behavior_links(catalog, unit)? {
        let (class, _) = catalog.record_layers("behavior", &link)?;
        if class == "CBehaviorTokenCounter" && catalog.token_counter(&link)?.token_id == token_id {
            links.push(link);
        }
    }
    Ok(links)
}

/// Message 0 on one counter (`0xc39ae0`, operations of `0x2bd4570`: Add=0, Multiply=1, Set=2, Min=3, Max=4), returning
/// the events it queues behind the `queued` ones already in its queue.
#[allow(clippy::too_many_arguments)]
fn modify_token_counter(
    catalog: &ScriptCatalog,
    units: &mut UnitPool,
    id: &str,
    target: u32,
    link: &str,
    operation: &str,
    value: i32,
    queued: usize,
) -> Result<Vec<super::TokenEvent>, String> {
    let spec = catalog.token_counter(link)?;
    let cur = read_token_counter_value(units.get(target).expect("live token unit"), link, &spec)?;
    let raw_next = match operation {
        "Add" => cur.wrapping_add(value),
        "Multiply" => ((i64::from(cur) * i64::from(value)) >> 12) as i32,
        "Set" => value,
        "Min" => cur.min(value),
        "Max" => cur.max(value),
        other => {
            return Err(format!("CEffectModifyTokenCount {id:?} Operation {other:?}: needs 0xc39ae0"));
        }
    };
    apply_token_counter_value(units, target, link, &spec, raw_next, queued)
}

/// Test helper: the whole message without dispatching (`0xc50b40` -> `0xc39ae0` per counter).
#[cfg(test)]
fn modify_token_count_with(
    catalog: &ScriptCatalog,
    units: &mut UnitPool,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<Vec<(String, u32, super::TokenEvent)>, String> {
    let Some((target, token_id, operation, value)) = token_modify_request(units, id, layers, ctx)? else {
        return Ok(Vec::new());
    };
    let mut queued = Vec::new();
    for link in token_counter_links(catalog, units, target, &token_id)? {
        for event in modify_token_counter(catalog, units, id, target, &link, &operation, value, 0)? {
            queued.push((link.clone(), target, event));
        }
    }
    Ok(queued)
}

/// Update a `CBehaviorTokenCounter` to `raw_next` (`0xc39ed0` -> `0xc393a0`) and return queued events.
fn apply_token_counter_value(
    units: &mut UnitPool,
    target: u32,
    behavior_link: &str,
    spec: &super::TokenCounterSpec,
    raw_next: i32,
    queued: usize,
) -> Result<Vec<super::TokenEvent>, String> {
    let mut state = {
        let unit = units.get(target).expect("live token unit");
        if let Some(&existing) = unit.token_counters.get(behavior_link) {
            existing
        } else {
            initial_token_state(unit, behavior_link, spec)?
        }
    };
    let old = state.value;
    // `0xc39ed0` lines 61-69: clamp to `min`, then down to `max` (`min <= raw <= max`).
    let mut clamped = raw_next.max(spec.min);
    if spec.max < clamped {
        clamped = spec.max;
    }
    if clamped == old {
        units
            .get_mut(target)
            .expect("live token unit")
            .token_counters
            .entry(behavior_link.to_owned())
            .or_insert(state);
        return Ok(Vec::new());
    }
    state.value = clamped;

    // `0xc3aa50` / `0xc3ab90` cap the queue (`+0xf0`, emptied only after dispatch) at 32 (`*(param_1 + 0xf0) < 0x20`).
    const TOKEN_EVENT_LIMIT: usize = 32;
    let mut pending = Vec::new();
    let push_event = |pending: &mut Vec<super::TokenEvent>,
                      event: &super::TokenEvent,
                      cur: i32,
                      prev: i32| {
        if queued + pending.len() < TOKEN_EVENT_LIMIT && token_valid_range_matches(event, cur, prev) {
            pending.push(super::TokenEvent { queued: [cur, prev], ..event.clone() });
        }
    };

    for ce in &spec.conditional_events {
        let was = effect_run::compare_validator(old, ce.compare_value, &ce.compare)
            .ok_or_else(|| format!("unsupported token conditional comparison {:?}", ce.compare))?;
        let now = effect_run::compare_validator(clamped, ce.compare_value, &ce.compare)
            .ok_or_else(|| format!("unsupported token conditional comparison {:?}", ce.compare))?;
        if !was && now {
            push_event(&mut pending, &ce.event, clamped, old);
        }
    }
    for de in &spec.delta_events {
        if de.delta > 0
            && (!de.only_increase || old < clamped)
            && (!de.only_decrease || clamped < old)
        {
            let cur_step = ((i64::from(clamped) << 12) / i64::from(de.delta)) as i32 >> 12;
            let old_step = ((i64::from(old) << 12) / i64::from(de.delta)) as i32 >> 12;
            let steps = cur_step.wrapping_sub(old_step).unsigned_abs();
            if steps != 0 {
                let count = if de.fire_for_each_delta { steps } else { 1 };
                for _ in 0..count {
                    if queued + pending.len() >= TOKEN_EVENT_LIMIT {
                        break;
                    }
                    push_event(&mut pending, &de.event, clamped, old);
                }
            }
        }
    }
    if old < clamped {
        for event in &spec.increase_events {
            push_event(&mut pending, event, clamped, old);
        }
    } else {
        for event in &spec.decrease_events {
            push_event(&mut pending, event, clamped, old);
        }
    }

    // `0xc393a0` lines 31-75: AtMax / AtMin edge-triggered events using `state.previous` (`+0xc4`).
    if state.value >= spec.max && !state.at_max {
        let cur_at_max = state.value;
        for event in &spec.at_max_events {
            push_event(&mut pending, event, cur_at_max, state.previous);
        }
        state.value = spec.max;
        state.at_max = true;
    } else if state.value < spec.max && state.at_max {
        state.at_max = false;
    }
    if state.value <= spec.min && !state.at_min {
        let cur_at_min = state.value;
        for event in &spec.at_min_events {
            push_event(&mut pending, event, cur_at_min, state.previous);
        }
        state.value = spec.min;
        state.at_min = true;
    } else if spec.min < state.value && state.at_min {
        state.at_min = false;
    }

    {
        let unit = units.get_mut(target).expect("live token unit");
        unit.token_counters.insert(behavior_link.to_owned(), state);
        unit.tokens.insert(behavior_link.to_owned(), state.value);
    }
    Ok(pending)
}

/// `SEffectWhichUnit` resolution for `CEffectModifyTokenCount` (`0x5f8540`: omitted defaults to `"Caster"`).
fn token_effect_unit(
    id: &str,
    layers: &[&CatalogRecord],
    path: &str,
    ctx: Context,
) -> Result<u32, String> {
    if field(layers, &format!("{path}.Effect")).is_some()
        || field(layers, &format!("{path}.History")).is_some()
    {
        return Err(format!(
            "CEffectModifyTokenCount {id:?} {path}: needs effect history selection (0xc50b40)"
        ));
    }
    match field(layers, path)
        .or_else(|| field(layers, &format!("{path}.Value")))
        .unwrap_or("Caster")
    {
        "Target" | "TargetUnit" => Ok(ctx.target),
        "Caster" | "CasterUnit" => Ok(ctx.caster),
        "Source" | "SourceUnit" => Ok(ctx.source),
        selector => Err(format!(
            "CEffectModifyTokenCount {id:?} {path}: needs 0x828fd0 selector {selector:?}"
        )),
    }
}

/// `0xc3aa50` / `0xc3ab90`: `(min <= prev || min <= cur) && (prev <= max || cur <= max)`.
fn token_valid_range_matches(event: &super::TokenEvent, cur: i32, prev: i32) -> bool {
    (event.valid_min <= prev || event.valid_min <= cur)
        && (prev <= event.valid_max || cur <= event.valid_max)
}

#[cfg(test)]
mod token_counter_tests {
    use super::*;
    use super::super::UnitCatalogVitals;
    use crate::stormmap::CatalogNode;
    use std::sync::Arc;

    fn node(path: &str, parent: Option<u32>, attrs: &[(&str, &str)]) -> CatalogNode {
        CatalogNode {
            path: Arc::from(path),
            parent,
            attributes: attrs
                .iter()
                .map(|&(k, v)| (Arc::from(k), Arc::from(v)))
                .collect(),
        }
    }

    fn rec(class: &str, id: &str, parent: Option<&str>, nodes: Vec<CatalogNode>) -> CatalogRecord {
        CatalogRecord {
            class: Arc::from(class),
            id: Arc::from(id),
            parent: parent.map(Arc::from),
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from(nodes),
        }
    }

    fn run_modify_recursive(
        catalog: &ScriptCatalog,
        units: &mut UnitPool,
        effect_id: &str,
        ctx: Context,
    ) -> Result<(), String> {
        let (_, layers) = catalog.record_layers("effect", effect_id)?;
        let pending = modify_token_count_with(catalog, units, effect_id, &layers, ctx)?;
        for (_behavior_link, owner, event) in pending {
            assert!(event.event_id.is_empty());
            if let Some(child) = &event.effect {
                run_modify_recursive(
                    catalog,
                    units,
                    child,
                    Context {
                        caster: owner,
                        source: owner,
                        target: owner,
                        node: 0,
                    },
                )?;
            }
        }
        Ok(())
    }

    #[test]
    fn token_counter_query_and_modify_with_at_max_reset() {
        let layer: Arc<[CatalogRecord]> = vec![
            rec(
                "CUnit",
                "LeoricHero",
                None,
                vec![
                    node("", None, &[]),
                    node("BehaviorArray", Some(0), &[("Link", "HeroDummyVeterancy")]),
                    node("BehaviorArray", Some(0), &[("Link", "LeoricWrathToken")]),
                ],
            ),
            rec("CBehaviorVeterancy", "HeroDummyVeterancy", None, vec![node("", None, &[])]),
            rec(
                "CBehaviorTokenCounter",
                "StormQuestToken",
                None,
                vec![
                    node("", None, &[]),
                    node("TokenId", Some(0), &[("value", "##id##")]),
                    node("AtMaxEvents", Some(0), &[("EventId", "QuestComplete")]),
                ],
            ),
            rec(
                "CBehaviorTokenCounter",
                "LeoricWrathToken",
                Some("StormQuestToken"),
                vec![
                    node("", None, &[]),
                    node("Max", Some(0), &[("value", "3")]),
                    node(
                        "AtMaxEvents",
                        Some(0),
                        &[("index", "0"), ("EventId", ""), ("Effect", "ResetWrath")],
                    ),
                ],
            ),
            rec(
                "CEffectModifyTokenCount",
                "AddWrath",
                None,
                vec![
                    node("", None, &[]),
                    node("WhichUnit", Some(0), &[("Value", "Source")]),
                    node("TokenId", Some(0), &[("value", "LeoricWrathToken")]),
                    node("Value", Some(0), &[("value", "1")]),
                ],
            ),
            rec(
                "CEffectModifyTokenCount",
                "ResetWrath",
                None,
                vec![
                    node("", None, &[]),
                    node("TokenId", Some(0), &[("value", "LeoricWrathToken")]),
                    node("Operation", Some(0), &[("value", "Set")]),
                    node("Value", Some(0), &[("value", "0")]),
                ],
            ),
        ]
        .into();

        let catalog = ScriptCatalog::new(&[layer]);
        let mut units = UnitPool::new();
        let tag = units
            .allocate(Unit::new(
                "LeoricHero".to_owned(),
                1,
                [0, 0],
                0,
                UnitCatalogVitals::default(),
                (0, 0),
            ))
            .unwrap();

        assert_eq!(
            query_token_count_with(&catalog, units.get(tag).unwrap(), "LeoricWrathToken"),
            Ok((0, true))
        );
        assert_eq!(
            query_token_count_with(&catalog, units.get(tag).unwrap(), "AbsentToken"),
            Ok((0, false))
        );

        // A buff on this unit can be cast by another unit. WhichUnit=Source
        // selects the host even if both caster and current target differ.
        run_modify_recursive(&catalog, &mut units, "AddWrath", Context { caster: 0, source: tag, target: 0, node: 0 })
            .unwrap();
        assert_eq!(
            query_token_count_with(&catalog, units.get(tag).unwrap(), "LeoricWrathToken"),
            Ok((1 << 12, true))
        );

        run_modify_recursive(&catalog, &mut units, "AddWrath", Context { caster: tag, source: tag, target: tag, node: 0 })
            .unwrap();
        assert_eq!(
            query_token_count_with(&catalog, units.get(tag).unwrap(), "LeoricWrathToken"),
            Ok((2 << 12, true))
        );

        // +1 hits Max = 3, firing AtMaxEvents -> ResetWrath (Set 0).
        run_modify_recursive(&catalog, &mut units, "AddWrath", Context { caster: tag, source: tag, target: tag, node: 0 })
            .unwrap();
        assert_eq!(
            query_token_count_with(&catalog, units.get(tag).unwrap(), "LeoricWrathToken"),
            Ok((0, true))
        );
        assert!(!units.get(tag).unwrap().token_counters["LeoricWrathToken"].at_max);
        assert!(units.get(tag).unwrap().token_counters["LeoricWrathToken"].at_min);
    }

    #[test]
    fn token_counter_fails_closed_on_token_flags_and_unsupported_operation() {
        let layer: Arc<[CatalogRecord]> = vec![
            rec(
                "CUnit",
                "TestUnit",
                None,
                vec![
                    node("", None, &[]),
                    node("BehaviorArray", Some(0), &[("Link", "FlaggedToken")]),
                ],
            ),
            rec(
                "CBehaviorTokenCounter",
                "FlaggedToken",
                None,
                vec![
                    node("", None, &[]),
                    node("TokenId", Some(0), &[("value", "FlaggedToken")]),
                    node("TokenCounterFlags", Some(0), &[("value", "1")]),
                ],
            ),
            rec(
                "CEffectModifyTokenCount",
                "BadOp",
                None,
                vec![
                    node("", None, &[]),
                    node("TokenId", Some(0), &[("value", "FlaggedToken")]),
                    node("Operation", Some(0), &[("value", "Divide")]),
                ],
            ),
        ]
        .into();

        let catalog = ScriptCatalog::new(&[layer]);
        let err = catalog.token_counter("FlaggedToken").unwrap_err();
        assert!(err.contains("TokenCounterFlags"));
        assert!(err.contains("0xc395b0"));

        // Verify omitted WhichUnit defaults to Caster (`0x5f8540`).
        let ctx = Context { caster: 11, source: 11, target: 22, node: 0 };
        let (_, bad_layers) = catalog.record_layers("effect", "BadOp").unwrap();
        assert_eq!(token_effect_unit("BadOp", &bad_layers, "WhichUnit", ctx).unwrap(), 11);
    }
}

#[cfg(test)]
mod unit_tracker_tests {
    use super::*;
    use super::super::UnitCatalogVitals;
    use crate::stormmap::CatalogNode;
    use std::sync::Arc;

    fn node(path: &str, attrs: &[(&str, &str)]) -> CatalogNode {
        CatalogNode {
            path: Arc::from(path),
            parent: if path.is_empty() { None } else { Some(0) },
            attributes: attrs.iter().map(|&(k, v)| (Arc::from(k), Arc::from(v))).collect(),
        }
    }

    fn tracker(id: &str, fields: &[(&str, &str)]) -> CatalogRecord {
        let mut nodes = vec![node("", &[])];
        nodes.extend(fields.iter().map(|&(path, value)| node(path, &[("value", value)])));
        CatalogRecord {
            class: Arc::from("CBehaviorUnitTracker"),
            id: Arc::from(id),
            parent: None,
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from(nodes),
        }
    }

    fn unit(units: &mut UnitPool) -> u32 {
        units
            .allocate(Unit::new("Dummy".to_owned(), 1, [0, 0], 0, UnitCatalogVitals::default(), (0, 0)))
            .unwrap()
    }

    #[test]
    fn tracker_add_keeps_order_and_limit() {
        let open = TrackerSpec { max: 0, replace_oldest: false, shared_persistent: false };
        let mut list = Vec::new();
        for tag in [1, 2, 3] {
            tracker_add(&mut list, tag, open);
        }
        tracker_add(&mut list, 1, open);
        assert_eq!(list, [2, 3, 1], "a tracked tag moves to the end (0xb20400, 0xb1fda0)");

        let ignore = TrackerSpec { max: 2, replace_oldest: false, shared_persistent: false };
        let mut list = vec![1, 2];
        tracker_add(&mut list, 3, ignore);
        tracker_add(&mut list, 1, ignore);
        assert_eq!(list, [1, 2], "Ignore at the limit adds and moves nothing");

        let replace = TrackerSpec { max: 2, replace_oldest: true, shared_persistent: false };
        let mut list = vec![1, 2];
        tracker_add(&mut list, 3, replace);
        assert_eq!(list, [2, 3], "ReplaceOldest drops index 0");
        tracker_add(&mut list, 2, replace);
        assert_eq!(list, [3, 2], "a tracked tag at the limit only moves");
    }

    #[test]
    fn tracker_spec_and_creation() {
        let layer: Arc<[CatalogRecord]> = vec![
            tracker("Plain", &[("MaxTrackedUnits", "2"), ("UnitAddedAtMaxRule", "ReplaceOldest")]),
            tracker("SharedForever", &[("UseSharedList", "1"), ("SharedListPersistsForever", "1")]),
            tracker("SharedOnly", &[("UseSharedList", "1")]),
            tracker("BadRule", &[("UnitAddedAtMaxRule", "Newest")]),
        ]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        assert_eq!(
            tracker_spec(&catalog, "Plain"),
            Ok(TrackerSpec { max: 2, replace_oldest: true, shared_persistent: false })
        );
        assert!(tracker_spec(&catalog, "SharedForever").unwrap().shared_persistent);
        assert!(!tracker_spec(&catalog, "SharedOnly").unwrap().shared_persistent);
        assert!(tracker_spec(&catalog, "BadRule").is_err());

        let mut units = UnitPool::new();
        let tag = unit(&mut units);
        add_unit_tracker(&catalog, &mut units, tag, "Plain", 1).unwrap();
        add_unit_tracker(&catalog, &mut units, tag, "SharedForever", 1).unwrap();
        add_unit_tracker(&catalog, &mut units, tag, "SharedOnly", 1).unwrap();
        let trackers = &units.get(tag).unwrap().unit_trackers;
        assert!(!trackers["Plain"].shared && trackers["Plain"].tracked.is_empty());
        assert!(trackers["SharedForever"].shared && trackers["SharedOnly"].shared);
        assert!(trackers["Plain"].id < trackers["SharedForever"].id, "ids follow creation order");
        assert_eq!(
            units.shared_trackers.iter().filter(|t| t.persistent).map(|t| t.link.as_str()).collect::<Vec<_>>(),
            ["SharedForever"]
        );
        assert!(add_unit_tracker(&catalog, &mut units, tag, "Plain", 1).is_err(), "a second instance fails closed");
        let other = unit(&mut units);
        assert!(add_unit_tracker(&catalog, &mut units, other, "Plain", 2).is_err());
        units.ensure_tracker("SharedForever", true).tracked.push(tag);
        assert_eq!(units.tracker_tags(other, "SharedForever"), Some([tag].as_slice()));
        assert_eq!(units.tracker_tags(other, "SharedOnly"), None);
        add_unit_tracker(&catalog, &mut units, other, "SharedOnly", 1).unwrap();
        assert!(add_unit_tracker(&catalog, &mut units, other, "SharedOnly", 1).is_err());
        let list = units.ensure_tracker("SharedOnly", false);
        assert_eq!(list.references, 2);
        list.tracked.push(other);
        assert_eq!(units.tracker_tags(tag, "SharedOnly"), Some([other].as_slice()));
    }
}

#[cfg(test)]
mod cooldown_validator_tests {
    use super::super::UnitCatalogVitals;
    use super::*;
    use crate::stormmap::CatalogNode;
    use hots_replay_core::{
        galaxy_runtime::Objects,
        random::{seeded_streams, RandomTable, TABLE_LEN},
    };
    use std::sync::Arc;

    fn test_table() -> RandomTable {
        let mut words = [0u32; TABLE_LEN];
        for (i, w) in words.iter_mut().enumerate() {
            *w = (i as u32).wrapping_mul(0x9e37_79b9).wrapping_add(0x1234_5678);
        }
        RandomTable::from_words(words)
    }

    fn node(path: &str, attrs: &[(&str, &str)]) -> CatalogNode {
        CatalogNode {
            path: Arc::from(path),
            parent: if path.is_empty() { None } else { Some(0) },
            attributes: attrs.iter().map(|&(k, v)| (Arc::from(k), Arc::from(v))).collect(),
        }
    }

    fn rec(class: &str, id: &str, fields: &[(&str, &str)]) -> CatalogRecord {
        let mut nodes = vec![node("", &[])];
        nodes.extend(fields.iter().map(|&(path, value)| node(path, &[("value", value)])));
        CatalogRecord {
            class: Arc::from(class),
            id: Arc::from(id),
            parent: None,
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from(nodes),
        }
    }

    fn unit_rec(id: &str, behavior: &str) -> CatalogRecord {
        let nodes = if behavior.is_empty() {
            vec![node("", &[])]
        } else {
            vec![node("", &[]), node("BehaviorArray", &[("Link", behavior)])]
        };
        CatalogRecord {
            class: Arc::from("CUnit"),
            id: Arc::from(id),
            parent: None,
            unit_name: None,
            fields: Arc::from([]),
            actions: Arc::from([]),
            nodes: Arc::from(nodes),
        }
    }

    #[test]
    fn probe_validators_count_bits_and_negate_each_operand() {
        let layer: Arc<[CatalogRecord]> = vec![
            unit_rec("Hero", ""),
            rec("CValidatorUnitCompareBehaviorProbeHits", "Left", &[
                ("Behavior", "LeftProbe"), ("Compare", "GT"),
            ]),
            rec("CValidatorUnitCompareBehaviorProbeHits", "Right", &[
                ("Behavior", "RightProbe"), ("Compare", "GT"),
            ]),
            rec("CValidatorUnitCompareBehaviorProbeHits", "Pair", &[
                ("Behavior", "LeftProbe"), ("Compare", "EQ"), ("Value", "2"),
            ]),
            rec("CValidatorCombine", "Neither", &[
                ("Type", "And"), ("Negate", "1"),
                ("CombineArray", "Left"), ("CombineArray", "Right"),
            ]),
        ].into();
        let catalog = ScriptCatalog::new(&[layer]);
        let table = test_table();
        let mut streams = seeded_streams(1);
        let mut units = UnitPool::new();
        let tag = units
            .allocate(Unit::new("Hero".to_owned(), 1, [0, 0], 0, UnitCatalogVitals::default(), (0, 0)))
            .unwrap();
        let objects = Objects::default();
        let filters = BTreeMap::new();
        let alliances = BTreeMap::new();
        let upgrades = BTreeMap::new();
        let mut persistents = PersistentPool::default();
        let startup = super::super::StartupWorld::empty_for_test();
        let view = SearchView::for_test(&startup, &filters, &alliances, &upgrades);
        let host = Effects {
            catalog: &catalog,
            table: &table,
            streams: &mut streams,
            units: &mut units,
            objects: &objects,
            view,
            guard: EffectGuard::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut persistents,
            persistents_start_loop: 1,
        };
        let ctx = Context { caster: tag, source: tag, target: tag, node: 0 };
        for (left, right, neither, pair) in [(0, 0, true, false), (0, 8, false, false),
            (6, 0, false, true), (12, 0, false, true), (8, 1, false, false)] {
            host.units.get_mut(tag).unwrap().pathing_probes =
                vec![("LeftProbe".into(), left), ("RightProbe".into(), right)];
            assert_eq!(host.validate("Neither", ctx, &mut BTreeSet::new()).unwrap(), neither);
            assert_eq!(host.validate("Pair", ctx, &mut BTreeSet::new()).unwrap(), pair);
        }
    }

    #[test]
    fn cooldown_validator_locations_comparisons_and_fail_closed() {
        let layer: Arc<[CatalogRecord]> = vec![
            rec("CValidatorUnitCompareCooldown", "__default__:CValidatorUnitCompareCooldown", &[("OtherUnit", "Unknown")]),
            unit_rec("Hero", ""),
            rec("CAbilEffectInstant", "ReadyAbil", &[("Cost.Cooldown.TimeUse", "8")]),
            rec("CAbilEffectInstant", "StartCdAbil", &[("Cost.Cooldown.TimeStart", "10")]),
            rec("CValidatorUnitCompareCooldown", "AbilZero", &[
                ("Ability", "ReadyAbil"),
                ("CooldownLink", "Abil/ReadyAbil"),
            ]),
            rec("CValidatorUnitCompareCooldown", "AbilLtPositive", &[
                ("Location", "Abil"),
                ("Ability", "ReadyAbil"),
                ("Compare", "LT"),
                ("Value", "0.0625"),
            ]),
            rec("CValidatorUnitCompareCooldown", "UnitGtZero", &[
                ("Location", "Unit"),
                ("CooldownLink", "Shared"),
                ("Compare", "GT"),
                ("Value", "0"),
            ]),
            rec("CValidatorUnitCompareCooldown", "PlayerLeNeg", &[
                ("Location", "Player"),
                ("CooldownLink", "TeamCd"),
                ("Compare", "LE"),
                ("Value", "-0.5"),
            ]),
            rec("CValidatorUnitCompareCooldown", "GlobalGeZero", &[
                ("Location", "Global"),
                ("CooldownLink", "MapCd"),
                ("Compare", "GE"),
                ("Value", "0"),
            ]),
            rec("CValidatorUnitCompareCooldown", "BehaviorEqZero", &[
                ("Location", "Behavior"),
                ("Behavior", "SomeBuff"),
                ("CooldownLink", "SomeLink"),
            ]),
            rec("CValidatorUnitCompareCooldown", "UnknownLoc", &[
                ("Location", "Unknown"),
                ("Compare", "NE"),
                ("Value", "1"),
            ]),
            rec("CValidatorUnitCompareCooldown", "StartCdCheck", &[
                ("Location", "Abil"),
                ("Ability", "StartCdAbil"),
            ]),
            rec("CValidatorUnitCompareCooldown", "BadLoc", &[("Location", "Bogus")]),
            rec("CValidatorUnitCompareCooldown", "WithOtherUnit", &[("OtherUnit", "Target")]),
        ]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        let table = test_table();
        let mut streams = seeded_streams(1);
        let mut units = UnitPool::new();
        let tag = units
            .allocate(Unit::new("Hero".to_owned(), 1, [0, 0], 0, UnitCatalogVitals::default(), (0, 0)))
            .unwrap();
        let flagged_tag = units
            .allocate(Unit::new("Hero".to_owned(), 1, [0, 0], 0, UnitCatalogVitals::default(), (0, 8)))
            .unwrap();
        let objects = Objects::default();
        let filters = BTreeMap::new();
        let alliances = BTreeMap::new();
        let upgrades = BTreeMap::new();
        let mut persistents = PersistentPool::default();
        let startup = super::super::StartupWorld::empty_for_test();
        let view = SearchView::for_test(&startup, &filters, &alliances, &upgrades);
        let host = Effects {
            catalog: &catalog,
            table: &table,
            streams: &mut streams,
            units: &mut units,
            objects: &objects,
            view,
            guard: EffectGuard::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut persistents,
            persistents_start_loop: 1,
        };
        let ctx = Context { caster: tag, source: tag, target: tag, node: 0 };
        let run = |v| host.validate(v, ctx, &mut BTreeSet::new());

        assert_eq!(run("AbilZero").unwrap(), true);
        assert_eq!(run("AbilLtPositive").unwrap(), true);
        assert_eq!(run("UnitGtZero").unwrap(), false);
        assert_eq!(run("PlayerLeNeg").unwrap(), false);
        assert_eq!(run("GlobalGeZero").unwrap(), true);
        assert_eq!(run("BehaviorEqZero").unwrap(), true);
        assert_eq!(run("UnknownLoc").unwrap(), true);

        let err = run("StartCdCheck").unwrap_err();
        assert!(err.contains("Cost.Cooldown.TimeStart"), "{err}");
        assert!(run("BadLoc").unwrap_err().contains("ECooldownLocation"));
        assert!(run("WithOtherUnit").unwrap_err().contains("OtherUnit"));

        // Unit state +0x4c / +0x41 (grid bit 3) must fail closed per 0x63f2d0.
        let flagged_ctx = Context { caster: flagged_tag, source: flagged_tag, target: flagged_tag, node: 0 };
        assert!(host.validate("AbilZero", flagged_ctx, &mut BTreeSet::new()).unwrap_err().contains("+0x4c"));
    }

    #[test]
    fn location_creep_validator_checks_vision_grid() {
        let layer: Arc<[CatalogRecord]> = vec![
            unit_rec("Observer", ""),
            rec("CValidatorLocationCreep", "OnCreepPoint", &[
                ("Find", "1"),
                ("WhichLocation.Value", "CasterPoint"),
                ("WhichPlayer.Value", "Caster"),
            ]),
            rec("CValidatorLocationCreep", "NoCreep", &[("Find", "0")]),
        ]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        let table = test_table();
        let mut streams = seeded_streams(1);
        let mut startup = super::super::StartupWorld::empty_for_test();
        startup.map.width = 64;
        startup.map.height = 64;
        for p in 0..16 {
            startup.alliance_start[1][p] = 1 << p;
        }
        let mut obs_rec = rec("CUnit", "Observer", &[]);
        obs_rec.fields = Arc::from([(Arc::from("Sight"), Arc::from("3"))]);
        startup
            .unit_catalog
            .records
            .insert(Arc::from("Observer"), vec![obs_rec]);

        let mut units = UnitPool::new();
        // An empty creep map (no source, no supported terrain).
        units.creep = Ok(Box::new(
            super::super::creep::CreepMap::from_terrain(
                super::super::creep::Rect { min: [0, 0], max: [32, 32] },
                &[0; 32 * 32],
                super::super::creep::CreepGame {
                    blend_time: 0x10000,
                    decay_time: 0x10cccc,
                    decay_limit: 5,
                    decay_weight_multiplier: 2,
                    decay_weight_bonus: 2,
                    density_decay_time: 0,
                    density_persistent: false,
                },
            )
            .unwrap(),
        ));
        let lit_tag = units
            .allocate(Unit::new(
                "Observer".to_owned(),
                1,
                [10 * 4096 + 2048, 10 * 4096 + 2048],
                0,
                UnitCatalogVitals::default(),
                (0, 0),
            ))
            .unwrap();
        let dark_tag = units
            .allocate(Unit::new(
                "Observer".to_owned(),
                2,
                [40 * 4096 + 2048, 40 * 4096 + 2048],
                0,
                UnitCatalogVitals::default(),
                (0, 0),
            ))
            .unwrap();
        let alliances = BTreeMap::new();
        let mut vision = super::super::vision::VisionGrid::new(&startup).with_flat_layers();
        vision
            .update(&startup, &units, &alliances, std::iter::empty(), std::iter::empty())
            .expect("vision update");

        let objects = Objects::default();
        let filters = BTreeMap::new();
        let upgrades = BTreeMap::new();
        let mut persistents = PersistentPool::default();
        let view = SearchView::for_test(&startup, &filters, &alliances, &upgrades).with_vision(&vision);
        let host = Effects {
            catalog: &catalog,
            table: &table,
            streams: &mut streams,
            units: &mut units,
            objects: &objects,
            view,
            guard: EffectGuard::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut persistents,
            persistents_start_loop: 1,
        };

        // Visible cell without creep fails Find=1 (returns false); Find=0 passes (returns true).
        let lit_ctx = Context { caster: lit_tag, source: lit_tag, target: lit_tag, node: 0 };
        assert_eq!(host.validate("OnCreepPoint", lit_ctx, &mut BTreeSet::new()).unwrap(), false);
        assert_eq!(host.validate("NoCreep", lit_ctx, &mut BTreeSet::new()).unwrap(), true);

        // If player 1 cannot see player 2's cell, Find=1 skips creep check and passes (0xc75ef0 line 113 -> 160).
        let layer2: Arc<[CatalogRecord]> = vec![
            unit_rec("Observer", ""),
            rec("CValidatorLocationCreep", "OnCreepTargetForCaster", &[
                ("Find", "1"),
                ("WhichLocation.Value", "TargetPoint"),
                ("WhichPlayer.Value", "Caster"),
            ]),
        ]
        .into();
        let catalog2 = ScriptCatalog::new(&[layer2]);
        let host2 = Effects { catalog: &catalog2, ..host };
        let dark_ctx = Context { caster: lit_tag, source: lit_tag, target: dark_tag, node: 0 };
        assert_eq!(host2.validate("OnCreepTargetForCaster", dark_ctx, &mut BTreeSet::new()).unwrap(), true);
    }
}

#[cfg(test)] #[path = "replay_effects_tests.rs"] mod extra_tests;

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
