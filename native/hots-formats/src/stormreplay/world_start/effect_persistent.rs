//! `CEffectCreatePersistent` (class 13) and live persistent execution.
//!
//! Mirrors Base98785 (image base `0x7ff6f08f0000`):
//! - Class check `0xb58cb0` (`0xa25d10` `WhichLocation`, `0xa25600` `ValidatorArray`)
//! - Class execute `0xb563d0` (`0x828a40`, `0xb2f0c0` `ResponseFlags`, `0xb56130`, `0xb57a70`)
//! - Start `0xb57a70`, constructor `0xb55c60` (`0x989880` start loop), period chain `0xb581f0` / `0xb583f0`
//! - Pass `0xb58a50` (called from `0x999550` walk 3 at `0x99985d`), step `0xb586b0`, finish `0xb58510`
//! - Period effect `0xb56620`, goes-on test `0xb56100`
//! - List walk modes `0x1f227e0`, `0x1f22840`, `0x1f22a00` (`EListWalkMode` `0x2bf9530`, stream 7)

use super::{
    context_life::{Hold, Life, Setters},
    galaxy_world::SearchView,
    replay_effects::{
        field, fixed, integer, require_default_flags, Context, EffectNode, Effects, ROOT_PARENT,
    },
    unit_pool::UnitPool,
    ScriptCatalog,
};
use crate::stormmap::CatalogRecord;
use hots_replay_core::{
    catalog_value::{game_time, parse_fixed},
    effect_run::EffectGuard,
    galaxy_natives::EFFECT_NOT_RUN,
    galaxy_runtime::Objects,
    random::{EngineRandom, RandomTable, STREAM_COUNT},
};
use std::collections::BTreeSet;

/// Engine RNG stream used by persistents (`0xb57a70`, `0xb56620`, `0xb581f0`, `0xb583f0`: `0xb61e60(7)`).
pub(super) const PERSISTENT_STREAM: usize = 7;

/// Minimum periodic step when `Flags.PersistUntilDestroyed` (bit 8) is set (`0xb583f0`: `max(0x1000)`).
const MIN_PERSIST_PERIOD: i32 = 0x1000;

/// `ECreatePersistent` (`0x2bf99b0`): `Flags` bit indices.
const FLAG_EFFECT_SUCCESS: u32 = 2;
const FLAG_EFFECT_FAILURE: u32 = 3;
const FLAG_RANDOM_EFFECT: u32 = 5;
const FLAG_RANDOM_OFFSET: u32 = 6;
const FLAG_RANDOM_PERIOD: u32 = 7;
const FLAG_PERSIST_UNTIL_DESTROYED: u32 = 8;

/// `EListWalkMode` (`0x2bf9530`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListWalkMode {
    Random = 0,
    RandomNoRepeat = 1,
    Shuffle = 2,
}

impl ListWalkMode {
    fn parse(id: &str, path: &str, value: Option<&str>) -> Result<Self, String> {
        match value {
            None | Some("0" | "Random") => Ok(Self::Random),
            Some("1" | "RandomNoRepeat") => Ok(Self::RandomNoRepeat),
            Some("2" | "Shuffle") => Ok(Self::Shuffle),
            Some(other) => Err(format!(
                "CEffectCreatePersistent {id:?} {path} {other:?}: needs 0x1f22a00 list walk mode"
            )),
        }
    }
}

/// Engine `0x1f227e0` / `0x1f22840` / `0x1f22a00` list walk state (`+0xf0`, `+0x114`, `+0x138`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ListWalkState {
    pow2_cap: u32,
    hi_bits: u32,
    lo_bits: u32,
    hi_mask: u32,
    lo_mask: u32,
    cursor: u32,
    seed: u32,
    count: u32,
    last: u32,
}

impl ListWalkState {
    /// `0xb57a70` + `0x1f227e0`: always draws once from RNG stream 7 even when `count == 0`.
    fn seeded(count: u32, stream: &mut EngineRandom, table: &RandomTable) -> Self {
        let r = stream.next(table);
        let seed = ((u64::from(r) * 0xffff_ffff) >> 32) as u32;
        let bits = if count < 5 {
            2
        } else {
            31 - count.leading_zeros()
        };
        let mut pow2_cap = 1u32 << (bits & 31);
        let mut total_bits = bits;
        if pow2_cap < count {
            pow2_cap *= 2;
            total_bits += 1;
        }
        let lo_bits = total_bits >> 1;
        let hi_bits = total_bits - lo_bits;
        Self {
            pow2_cap,
            hi_bits,
            lo_bits,
            hi_mask: ((1u32 << (hi_bits & 31)) - 1) << (lo_bits & 31),
            lo_mask: (1u32 << (lo_bits & 31)) - 1,
            cursor: 0,
            seed,
            count,
            last: u32::MAX,
        }
    }

    /// `0x1f22840`: 5-round Feistel permutation over `pow2_cap`.
    fn feistel(&self, mut x: u32) -> u32 {
        for _ in 0..5 {
            let r = self.lo_mask & x;
            let mut h = r.wrapping_mul(0x5bd1_e995);
            h = (h >> 24 ^ h).wrapping_mul(0x5bd1_e995)
                ^ (self.seed ^ 4).wrapping_mul(0x5bd1_e995);
            h = (h >> 13 ^ h).wrapping_mul(0x5bd1_e995);
            x = ((h >> 15 ^ h) & self.lo_mask)
                ^ ((self.hi_mask & x) >> (self.lo_bits & 31))
                | (r << (self.hi_bits & 31));
        }
        x
    }

    /// `0x1f22a00(state, mode, rng)`. Caller ensures `self.count > 0`.
    fn next_index(
        &mut self,
        mode: ListWalkMode,
        stream: &mut EngineRandom,
        table: &RandomTable,
    ) -> u32 {
        match mode {
            ListWalkMode::Random => {
                let r = stream.next(table);
                ((u64::from(r) * u64::from(self.count)) >> 32) as u32
            }
            ListWalkMode::RandomNoRepeat => {
                let r = stream.next(table);
                if self.count <= self.last {
                    let idx = ((u64::from(r) * u64::from(self.count)) >> 32) as u32;
                    self.last = idx;
                    idx
                } else {
                    let raw = self.last
                        + 1
                        + (((u64::from(r) * u64::from(self.count - 1)) >> 32) as u32);
                    let idx = if raw < self.count {
                        raw
                    } else {
                        raw - self.count
                    };
                    self.last = idx;
                    idx
                }
            }
            ListWalkMode::Shuffle => {
                while self.cursor < self.pow2_cap {
                    let c = self.cursor;
                    self.cursor = c + 1;
                    let v = self.feistel(c);
                    if v < self.count {
                        return v;
                    }
                }
                let r = stream.next(table);
                self.cursor = 0;
                self.seed = ((u64::from(r) * 0xffff_ffff) >> 32) as u32;
                for c in 0..self.pow2_cap {
                    self.cursor = c + 1;
                    let v = self.feistel(c);
                    if v < self.count {
                        return v;
                    }
                }
                0
            }
        }
    }
}

/// Snapshot of an [`EffectNode`] ancestor chain kept by a persistent across game loops.
#[derive(Clone)]
pub(super) struct StoredNode {
    effect: String,
    caster: u32,
    source: u32,
    target: u32,
    point: Option<[i32; 3]>,
    parent_is_root: bool,
    life: Life,
}

/// Target stored in a persistent (`0x28` bytes in `0xb57a70`: unit link or bare point).
#[derive(Clone, Copy, Debug)]
struct TargetSlot {
    unit: Option<u32>,
    point: [i32; 2],
    /// The height of the unit the slot was taken from; `None`: the ground.
    height: Option<i32>,
}

/// Parsed `CEffectCreatePersistent` record fields (`0x4a7c30` / `0x61e740` / `0x61e7f0`).
#[derive(Clone)]
struct PersistentSpec {
    flags: u32,
    effect_rand_mode: ListWalkMode,
    offset_rand_mode: ListWalkMode,
    period_rand_mode: ListWalkMode,
    initial_delay: i32,
    initial_effect: String,
    initial_offset: [i32; 3],
    expire_delay: i32,
    expire_effect: String,
    expire_offset: [i32; 3],
    cancel_effect: String,
    cancel_offset: [i32; 3],
    final_effect: String,
    final_offset: [i32; 3],
    period_count: u32,
    periodic_validator: String,
    periodic_effects: Vec<String>,
    periodic_offsets: Vec<[i32; 3]>,
    periodic_periods: Vec<i32>,
    /// `RevealRadius` with `RevealFlags.Unfog` and `HeightMap` (record `+0x738`, 0 from 0x61e7f0).
    reveal: Option<(i32, u8)>,
}

/// Live `CEffectCreatePersistent` instance (`0xb55c60` / `0xb57a70` / `0xb586b0`).
#[derive(Clone)]
pub(super) struct Persistent {
    channel: u32,
    id: u64,
    effect_id: String,
    spec: PersistentSpec,
    /// Creation loop gate (`+0x10`, `0x989880`): `step` waits until `game_loop >= start_loop`.
    start_loop: u32,
    /// Persistent flags (`+0x14`): bit 2 = ended.
    ended: bool,
    /// Context caster/target/node chain (`+0x18`, `0x9b3010`).
    caster: u32,
    source: u32,
    target: u32,
    node_chain: Vec<StoredNode>,
    _context: Hold,
    /// `0xb57a70`: `+0x28` time left, `+0x2c` periods run, `+0x30` periods to run, `+0x34` state.
    time_left: i32,
    count: u32,
    period_count: u32,
    state: u32,
    /// Resolved `WhichLocation` (`+0x48`).
    location: TargetSlot,
    vector_start: Option<TargetSlot>,
    vector_end: Option<TargetSlot>,
    /// Captured positions, angles and selectors are independent of later movement.
    sync: Option<PersistentLocations>,
    /// `+0x40`: its revealer, 0 for none.
    revealer: u32,
    /// Three stream-7 list walkers (`+0xf0`, `+0x114`, `+0x138`).
    effect_walk: ListWalkState,
    offset_walk: ListWalkState,
    period_walk: ListWalkState,
}

/// Live persistent list owned by [`super::galaxy_world::ReplayNativeWorld`] (`0x3761298`).
#[derive(Default)]
pub(super) struct PersistentPool {
    pub(super) flights: Vec<super::effect_missile::Flight>,
    pub(super) augments: super::xray_words::AugmentPool,
    pub(super) pool7c: super::pool7c::Pool7c,
    pub(super) channel: u32,
    pub(super) contexts: super::context_life::Contexts,
    next_id: u64,
    items: Vec<Persistent>,
    /// Full point carried by the current pre-step command, including its recorded Q12 height.
    pub(super) command_point: Option<([i32; 2], i32)>,
    /// The ability of the next root, set around the launch of a cast.
    pub(super) ability: std::cell::Cell<Option<u16>>,
}

impl PersistentPool {
    pub(super) fn len(&self) -> usize {
        self.items.len()
    }
}

/// The three target slots of 0xb54e20. Only the local Source/Target
/// selectors are covered. A reference to a different effect needs history.
#[derive(Clone)]
struct PersistentLocations {
    player: u8,
    slots: Vec<u8>,
    selectors: [u8; 3],
    revisions: [u32; 3],
    delta: [i32; 2],
}

/// The bytes of a slot (`0x686820`).
fn slot_location(effects: &Effects<'_>, slot: TargetSlot, copied: bool) -> Option<super::context_life::Seen> {
    let world = effects.view.startup;
    let [x, y] = slot.point;
    let z = slot.height.or_else(|| world.navmesh_files.height_at(slot.point))?;
    let unit = if let Some(tag) = slot.unit {
        let links = world.script_catalog.link_order.as_ref()?;
        let u = effects.units.get(tag)?;
        let link = u16::try_from(links.probe_index("Unit", &u.unit_type)?).ok()?;
        Some((tag, link, u.owner, u.facing))
    } else {
        None
    };
    let mut bytes = Vec::with_capacity(30);
    super::xray_words::write_location(&mut bytes, [x, y, z], unit, true);
    // 0x828a40 makes a new location for a `Point` selector; `UnitOrPoint` copies the slot, whose own flags are those of
    // the order's target.
    if copied && slot.unit.is_none() {
        bytes[27] = 0x10;
    }
    bytes.try_into().ok()
}

impl PersistentLocations {
    fn capture(
        effects: &Effects<'_>,
        ctx: Context,
        selectors: [Option<WhichLocation<'_>>; 3],
        slots: [Option<TargetSlot>; 3],
    ) -> Option<Self> {
        let player = effects.units.get(ctx.caster)?.owner;
        let mut bytes = Vec::with_capacity(90);
        let mut kinds = [0; 3];
        for (i, selector) in selectors.into_iter().enumerate() {
            let selector = selector?;
            if selector.effect.is_some_and(|s| !s.is_empty()) {
                return None;
            }
            kinds[i] = if selector.is_target { 3 } else { u8::from(selector.is_source) };
            let slot = slots[i]?;
            bytes.extend(slot_location(effects, slot, !selector.bare_point)?);
        }
        let start = slots[1]?.point;
        let end = slots[2]?.point;
        // 0xa1f590 copies +0x268 / +0x26c of the context, 0 for a location that is neither its source nor its target.
        let life = effects.nodes.borrow()[ctx.node as usize - 1].life.clone();
        let mut revisions = [0; 3];
        for (revision, kind) in revisions.iter_mut().zip(kinds) {
            *revision = life.slot(kind).ok()?.map_or(0, |(_, revision)| revision);
        }
        Some(Self { player, slots: bytes, selectors: kinds, revisions,
            delta: [end[0].wrapping_sub(start[0]),end[1].wrapping_sub(start[1])] })
    }
}

impl PersistentPool {
    /// 0xb55a20 walks the intrusive list oldest first. 0x9b2ac0 (the
    /// context pointer) contributes nothing. Preserve the three independently
    /// seeded walk states even when the corresponding catalog array is empty.
    pub(super) fn sync_bytes(&self, catalog: &ScriptCatalog) -> Option<Vec<u8>> {
        let links = catalog.link_order.as_ref()?;
        let mut out = Vec::with_capacity(self.items.len() * 236);
        let words = |out: &mut Vec<u8>, values: &[u32]| {
            for v in values { out.extend(v.to_le_bytes()); }
        };
        for p in &self.items {
            let sync = p.sync.as_ref()?;
            let link = u16::try_from(links.probe_index("Effect", &p.effect_id)?).ok()?;
            words(&mut out, &[p.start_loop, (p.spec.flags & 3) | (u32::from(p.ended) << 2)]);
            out.extend(link.to_le_bytes());
            out.push(sync.player);
            // No attached ability, behavior or additional offsets on this path.
            words(&mut out, &[p.time_left as u32, p.count, p.period_count, p.state,
                if flag_set(p, 0) { p.channel } else { 0 }, if flag_set(p, 1) { p.channel } else { 0 }, p.revealer, 0]);
            out.extend(&sync.slots);
            out.extend(sync.selectors);
            if std::env::var_os("TANK_DBG_88").is_some() { eprintln!("TMP88 {} {} {:?} {:?} state {} {:?}", p.start_loop, p.effect_id, sync.selectors, sync.revisions, p.state, p.node_chain.iter().map(|n| (n.effect.as_str(), &n.life)).collect::<Vec<_>>()); }
            words(&mut out, &sync.revisions);
            words(&mut out, &[0; 8]);
            for walk in [p.effect_walk, p.offset_walk, p.period_walk] {
                words(&mut out, &[walk.last, walk.cursor, walk.seed, walk.count]);
            }
            words(&mut out, &sync.delta.map(|v| v as u32));
            if std::env::var_os("TANK_DBG_88").is_some() { let n = out.len() - 227 - 12; let _ = n; eprintln!("TMPHEX {} {} {}", p.effect_id, out.len(), sync.slots.iter().map(|b| format!("{b:02x}")).collect::<String>()); eprintln!("TMPF time {} count {} limit {} state {} ended {} flags {:x} walks {:?} delta {:?}", p.time_left, p.count, p.period_count, p.state, p.ended, p.spec.flags, [p.effect_walk, p.offset_walk, p.period_walk].map(|w| (w.last, w.cursor, format!("{:x}", w.seed.swap_bytes()), w.count)), sync.delta); }
        }
        Some(out)
    }
}

/// Parsed `SEffectWhichLocation` selector (`0xa25d10`, `0x828a40`).
#[derive(Clone, Copy)]
struct WhichLocation<'a> {
    effect: Option<&'a str>,
    is_target: bool,
    is_source: bool,
    is_origin: bool,
    unit_only: bool,
    bare_point: bool,
}

fn validate_which_location<'a>(
    id: &str,
    layers: &[&'a CatalogRecord],
    path: &str,
) -> Result<Option<WhichLocation<'a>>, String> {
    if let Some(history) = field(layers, &format!("{path}.History")) {
        if history != "Unknown" && history != "-1" {
            return Err(format!(
                "CEffectCreatePersistent {id:?} {path}.History: needs 0xa25d10 / 0x828a40 location history"
            ));
        }
    }
    for sub in [
        "LineDashType",
        "MousePosPlayer.Effect",
        "MousePosPlayer.Value",
        "ProjectionSourceEffect",
        "ProjectionTargetEffect",
    ] {
        if let Some(val) = field(layers, &format!("{path}.{sub}")) {
            if sub == "LineDashType" && val == "0" {
                continue;
            }
            return Err(format!(
                "CEffectCreatePersistent {id:?} {path}.{sub}: needs 0xa25d10 / 0x828a40 location resolution"
            ));
        }
    }
    for sub in [
        "ProjectionAngle",
        "ProjectionDistanceScale",
        "ProjectionMultiplier",
        "ProjectionOffset.X",
        "ProjectionOffset.Y",
        "ProjectionOffset.Z",
        "UsesLineDash",
    ] {
        if fixed(layers, &format!("{path}.{sub}"), 0)? != 0 {
            return Err(format!(
                "CEffectCreatePersistent {id:?} {path}.{sub}: needs 0xa25d10 / 0x828a40 location projection"
            ));
        }
    }
    if fixed(layers, &format!("{path}.PostProjectionOffsetScale"), 0x1000)? != 0x1000 {
        return Err(format!(
            "CEffectCreatePersistent {id:?} {path}.PostProjectionOffsetScale: needs 0xa25d10 / 0x828a40 location projection"
        ));
    }

    // `0x5f84d0`: constructor default is `0 = CasterUnit` (`Core` sets defaults via `__default__:CEffectCreatePersistent`).
    let value = field(layers, path)
        .or_else(|| field(layers, &format!("{path}.Value")))
        .unwrap_or("CasterUnit");
    if value == "Unknown" {
        return Ok(None);
    }
    let effect = field(layers, &format!("{path}.Effect"));
    let (base, unit_only, bare_point) = if let Some(b) = value.strip_suffix("UnitOrPoint") {
        (b, false, false)
    } else if let Some(b) = value.strip_suffix("Point") {
        (b, false, true)
    } else if let Some(b) = value.strip_suffix("Unit") {
        (b, true, false)
    } else {
        (value, true, false)
    };
    let is_target = match base {
        "Caster" | "Source" | "Origin" => false,
        "Target" => true,
        _ => {
            return Err(format!(
                "CEffectCreatePersistent {id:?} {path} {value:?}: needs 0xa25d10 / 0x828a40 location resolution"
            ));
        }
    };
    Ok(Some(WhichLocation {
        effect,
        is_target,
        is_source: base == "Source",
        is_origin: base == "Origin",
        unit_only,
        bare_point,
    }))
}

/// Resolve a validated `WhichLocation` (`0xa25d10` / `0x828a40`).
/// Returns `Ok(None)` when the check fails cleanly (`EFFECT_NOT_RUN`, e.g. missing `*Unit` or `Unknown`).
fn resolve_location(
    effects: &Effects<'_>,
    id: &str,
    path: &str,
    loc: Option<WhichLocation<'_>>,
    ctx: Context,
) -> Result<Option<TargetSlot>, String> {
    let Some(loc) = loc else {
        return Ok(None);
    };
    let Some(sel_ctx) = effects.selector_node(loc.effect, ctx)? else {
        if loc.unit_only {
            return Ok(None);
        }
        return Err(format!(
            "CEffectCreatePersistent {id:?} {path}: needs 0xa20a50 point context"
        ));
    };
    if loc.is_origin {
        // The origin names no unit.
        if loc.unit_only {
            return Ok(None);
        }
        let origin = effects.origin(sel_ctx)
            .ok_or_else(|| format!("CEffectCreatePersistent {id:?} {path}: the tree has no origin (0xa22f90)"))?;
        let [x, y, z] = origin.point;
        return Ok(Some(TargetSlot { unit: None, point: [x, y], height: Some(z) }));
    }
    let tag = if loc.is_target {
        sel_ctx.target
    } else if loc.is_source {
        sel_ctx.source
    } else {
        sel_ctx.caster
    };
    if let Some(unit) = effects.units.get(tag) {
        if unit.grid_flags() & 8 != 0 {
            return Err(format!(
                "CEffectCreatePersistent {id:?} {path}: needs 0x68c990 location unit state"
            ));
        }
        return Ok(Some(TargetSlot {
            unit: if loc.bare_point { None } else { Some(tag) },
            point: unit.position,
            height: unit.flight_height,
        }));
    }
    if loc.unit_only {
        return Ok(None);
    }
    if loc.is_target {
        if let Some([x, y, z]) = effects.target_place(sel_ctx) {
            return Ok(Some(TargetSlot {
                unit: None,
                point: [x, y],
                height: Some(z),
            }));
        }
    }
    Err(format!(
        "CEffectCreatePersistent {id:?} {path}: needs 0xa25d10 / 0xa20a50 point context"
    ))
}

/// `0xb58cb0`: class check of `CEffectCreatePersistent` (slot 0 of class 13).
/// Checks `WhichLocation` (`0xa25d10`); `ValidatorArray` (`0xa25600`) is run by `run_checked`.
/// The time of a `CEffectCreatePersistent`'s description (`0xa8b190`: the class's function of the table `0x36de918`,
/// `0xb29c30` -> `0xb56e50`), which `0xba2840` reads (`+0x174`) as a cast order's channel time (CastOutroTimeEffect):
/// `InitialDelay` (record `+0x78`) + `ExpireDelay` (`+0x94`) + the periods: none with `Flags[PersistUntilDestroyed]`
/// (the link object's `+0x278` bit 8, its first level) or an empty `PeriodicPeriodArray` (count `+0x510`), else
/// `PeriodicPeriodArray[i % n]` (`+0x518`) summed for `i` below `PeriodCount` (`0x71bce0`, accumulators refused). The description's child nodes (`0x130e580`, the children's own descriptions) come and go without
/// touching the simulation. `base` is the effect's catalog record, `layers` the caster player's.
/// Sim-host, eternal loop 782: TassadarShockRayOffsetPersistent (ExpireDelay 0.6875, PeriodCount 1, period 0) gives
/// `0xbad020(order, 4, 0xb000)`.
pub(super) fn description_time(catalog: &ScriptCatalog, id: &str, base: &[&CatalogRecord], layers: &[&CatalogRecord])
    -> Result<i32, String> {
    if !ScriptCatalog::array_slots(layers, "PeriodCount.AccumulatorArray")?.is_empty() {
        return Err(format!("CEffectCreatePersistent {id:?} PeriodCount.AccumulatorArray: needs 0x71bce0 accumulator"));
    }
    let first_level = flag_mask(id, base)?;
    if (first_level ^ flag_mask(id, layers)?) >> FLAG_PERSIST_UNTIL_DESTROYED & 1 != 0 {
        return Err(format!("CEffectCreatePersistent {id:?}: Flags[PersistUntilDestroyed] of the player's level differs \
            from the link object's (+0x278) in 0xb56e50"));
    }
    let periods = periodic_periods(catalog, id, layers)?;
    let periodic = if periods.is_empty() || first_level >> FLAG_PERSIST_UNTIL_DESTROYED & 1 != 0 {
        0
    } else {
        let count: u32 = integer(layers, "PeriodCount", 0)?;
        (0..count).fold(0i32, |sum, i| sum.wrapping_add(periods[i as usize % periods.len()]))
    };
    let initial = parse_game_time(id, "InitialDelay", field(layers, "InitialDelay"))?;
    let expire = parse_game_time(id, "ExpireDelay", field(layers, "ExpireDelay"))?;
    Ok(initial.wrapping_add(expire).wrapping_add(periodic))
}

pub(super) fn check(
    effects: &Effects<'_>,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<bool, String> {
    let loc = validate_which_location(id, layers, "WhichLocation")?;
    Ok(resolve_location(effects, id, "WhichLocation", loc, ctx)?.is_some())
}

pub(super) fn parse_offset(
    catalog: &ScriptCatalog,
    id: &str,
    layers: &[&CatalogRecord],
    prefix: &str,
) -> Result<[i32; 3], String> {
    let axis = |name: &str| -> Result<i32, String> {
        let val = catalog
            .get("effect", id, &format!("{prefix}.{name}"))
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| field(layers, &format!("{prefix}.{name}")));
        match val {
            None => Ok(0),
            Some(text) => parse_fixed(text)
                .ok_or_else(|| format!("invalid CEffectCreatePersistent {id:?} {prefix}.{name} {text:?}")),
        }
    };
    Ok([axis("X")?, axis("Y")?, axis("Z")?])
}

fn parse_game_time(id: &str, path: &str, value: Option<&str>) -> Result<i32, String> {
    match value {
        None | Some("") => Ok(0),
        Some(text) => game_time(text)
            .ok_or_else(|| format!("invalid CEffectCreatePersistent {id:?} {path} {text:?}")),
    }
}

fn parse_flags(id: &str, layers: &[&CatalogRecord]) -> Result<u32, String> {
    let mut mask = flag_mask(id, layers)?;
    // 0xb57a70: a Channeled persistent is not Channeling as well (`+0x14`).
    if mask & 1 != 0 {
        mask &= !2;
    }
    if mask & (1 << 4) != 0 {
        return Err(format!(
            "CEffectCreatePersistent {id:?} Flags.OrphanParams: needs 0xb56a71 (0xb56620)"
        ));
    }
    Ok(mask)
}

/// `Flags` (`ECreatePersistent` bits) as the layers set them.
fn flag_mask(id: &str, layers: &[&CatalogRecord]) -> Result<u32, String> {
    let mut mask = 0u32;
    for record in layers {
        for node in record
            .nodes
            .iter()
            .filter(|n| n.path.as_ref() == "Flags")
        {
            let name = node
                .attribute("index")
                .ok_or_else(|| format!("CEffectCreatePersistent {id:?} Flags missing index"))?;
            let bit = match name {
                "Channeled" => 0,
                "Channeling" => 1,
                "EffectSuccess" => FLAG_EFFECT_SUCCESS,
                "EffectFailure" => FLAG_EFFECT_FAILURE,
                "OrphanParams" => 4,
                "RandomEffect" => FLAG_RANDOM_EFFECT,
                "RandomOffset" => FLAG_RANDOM_OFFSET,
                "RandomPeriod" => FLAG_RANDOM_PERIOD,
                "PersistUntilDestroyed" => FLAG_PERSIST_UNTIL_DESTROYED,
                other => {
                    return Err(format!(
                        "CEffectCreatePersistent {id:?} Flags.{other}: unknown flag (0x2bf99b0)"
                    ));
                }
            };
            let on = node.attribute("value").is_some_and(|v| v != "0");
            if on {
                mask |= 1u32 << bit;
            } else {
                mask &= !(1u32 << bit);
            }
        }
    }
    Ok(mask)
}

fn validate_unported_fields(id: &str, layers: &[&CatalogRecord]) -> Result<(), String> {
    require_default_flags(layers, "ResponseFlags").map_err(|_| {
        format!("CEffectCreatePersistent {id:?} ResponseFlags: needs 0xb2f0c0 unit responses (0xb563ff)")
    })?;

    if field(layers, "TimeScaleSource.Effect").is_some() {
        return Err(format!(
            "CEffectCreatePersistent {id:?} TimeScaleSource.Effect: needs 0xa23d80 time scale source"
        ));
    }
    if let Some(ts) = field(layers, "TimeScaleSource")
        .or_else(|| field(layers, "TimeScaleSource.Value"))
    {
        if !matches!(ts, "Unknown" | "Caster" | "Target" | "Global") {
            return Err(format!(
                "CEffectCreatePersistent {id:?} TimeScaleSource {ts:?}: needs 0xa23d80 time scale source"
            ));
        }
    }

    if !ScriptCatalog::array_slots(layers, "PeriodCount.AccumulatorArray")?.is_empty() {
        return Err(format!(
            "CEffectCreatePersistent {id:?} PeriodCount.AccumulatorArray: needs 0x71bce0 accumulator"
        ));
    }

    if field(layers, "AINotifySettings.AreaEffect").is_some()
        || fixed(layers, "AINotifySettings.DelayTime", 0)? != 0
        || integer(layers, "AINotifySettings.AreaArrayIndex", 0)? != 0
        || layers.iter().any(|r| {
            r.nodes
                .iter()
                .any(|n| n.path.as_ref() == "AINotifySettings.Flags" && n.attribute("value") != Some("0"))
        })
    {
        return Err(format!(
            "CEffectCreatePersistent {id:?} AINotifySettings: needs 0x1ce5e90 AI notify (0xb57e7c)"
        ));
    }

    let reveal_r = fixed(layers, "RevealRadius", 0)?;
    let reveal_w = fixed(layers, "RevealRectangleWidth", 0)?;
    let reveal_h = fixed(layers, "RevealRectangleHeight", 0)?;
    // 0x61e7f0: `RevealArc` starts as the full circle; 0xaebd30 makes a polygon of any other.
    if (reveal_r == 0 && reveal_w != 0 && reveal_h != 0)
        || (reveal_r != 0 && field(layers, "RevealArc").is_some())
    {
        return Err(format!(
            "CEffectCreatePersistent {id:?} Reveal*: needs the 0xaebd30 / 0xaec220 polygon revealer (0xb57eef)"
        ));
    }
    // 0xaed5e0 detects and tags for `Detect` / `Radar`, 0x9b1160 needs `LoS`. 0xb57a70 sets `Permanent` on every one.
    if layers.iter().any(|r| {
        r.nodes.iter().any(|n| {
            n.path.as_ref() == "RevealFlags"
                && n.attribute("value") != Some("0")
                && !matches!(n.attribute("index"), Some("Unfog" | "0" | "Permanent" | "4"))
        })
    }) || field(layers, "DetectFilters").is_some()
        || field(layers, "RadarFilters").is_some()
    {
        return Err(format!(
            "CEffectCreatePersistent {id:?} Reveal*/Filters: needs 0xb57eef revealer"
        ));
    }

    if layers.iter().any(|r| {
        r.nodes
            .iter()
            .any(|n| n.path.as_ref() == "TeleportTrack" && n.attribute("value") != Some("0"))
    }) || field(layers, "TeleportValidator").is_some()
        || field(layers, "TeleportResponseEffect").is_some()
    {
        return Err(format!(
            "CEffectCreatePersistent {id:?} Teleport*: needs 0xb58bc0 teleport tracking"
        ));
    }

    Ok(())
}

fn parse_spec(
    catalog: &ScriptCatalog,
    id: &str,
    layers: &[&CatalogRecord],
) -> Result<PersistentSpec, String> {
    validate_unported_fields(id, layers)?;
    let flags = parse_flags(id, layers)?;
    let effect_rand_mode = ListWalkMode::parse(id, "EffectRandMode", field(layers, "EffectRandMode"))?;
    let offset_rand_mode = ListWalkMode::parse(id, "OffsetRandMode", field(layers, "OffsetRandMode"))?;
    let period_rand_mode = ListWalkMode::parse(id, "PeriodRandMode", field(layers, "PeriodRandMode"))?;

    let effect_slots = ScriptCatalog::array_slots(layers, "PeriodicEffectArray")?;
    let effect_count = effect_slots.keys().next_back().map_or(0, |&k| k + 1);
    let mut periodic_effects = Vec::with_capacity(effect_count as usize);
    for i in 0..effect_count {
        let link = effect_slots
            .get(&i)
            .and_then(|node| node.attribute("value"))
            .unwrap_or("")
            .to_owned();
        periodic_effects.push(link);
    }

    let offset_slots = ScriptCatalog::array_slots(layers, "PeriodicOffsetArray")?;
    let offset_count = offset_slots.keys().next_back().map_or(0, |&k| k + 1);
    let mut periodic_offsets = Vec::with_capacity(offset_count as usize);
    for i in 0..offset_count {
        let off = if offset_slots.contains_key(&i) {
            parse_offset(catalog, id, layers, &format!("PeriodicOffsetArray[{i}]"))?
        } else {
            [0, 0, 0]
        };
        periodic_offsets.push(off);
    }

    let periodic_periods = periodic_periods(catalog, id, layers)?;

    Ok(PersistentSpec {
        flags,
        effect_rand_mode,
        offset_rand_mode,
        period_rand_mode,
        initial_delay: parse_game_time(id, "InitialDelay", field(layers, "InitialDelay"))?,
        initial_effect: field(layers, "InitialEffect").unwrap_or("").to_owned(),
        initial_offset: parse_offset(catalog, id, layers, "InitialOffset")?,
        expire_delay: parse_game_time(id, "ExpireDelay", field(layers, "ExpireDelay"))?,
        expire_effect: field(layers, "ExpireEffect").unwrap_or("").to_owned(),
        expire_offset: parse_offset(catalog, id, layers, "ExpireOffset")?,
        cancel_effect: field(layers, "CancelEffect").unwrap_or("").to_owned(),
        cancel_offset: parse_offset(catalog, id, layers, "CancelOffset")?,
        final_effect: field(layers, "FinalEffect").unwrap_or("").to_owned(),
        final_offset: parse_offset(catalog, id, layers, "FinalOffset")?,
        period_count: integer(layers, "PeriodCount", 0)?,
        periodic_validator: field(layers, "PeriodicValidator").unwrap_or("").to_owned(),
        periodic_effects,
        periodic_offsets,
        periodic_periods,
        reveal: match fixed(layers, "RevealRadius", 0)? {
            0 => None,
            radius => {
                let unfog = layers.iter().rev().flat_map(|r| r.nodes.iter())
                    .find(|n| n.path.as_ref() == "RevealFlags" && matches!(n.attribute("index"), Some("Unfog" | "0")))
                    .is_some_and(|n| n.attribute("value") == Some("1"));
                if !unfog {
                    return Err(format!("CEffectCreatePersistent {id:?} RevealRadius without RevealFlags.Unfog (0xaed960)"));
                }
                let height_map = match field(layers, "HeightMap") {
                    None | Some("Air" | "0") => 0,
                    Some("Glide" | "1") => 1,
                    Some("Ground" | "2") => 2,
                    Some(other) => return Err(format!("CEffectCreatePersistent {id:?} HeightMap {other:?}")),
                };
                Some((radius, height_map))
            }
        },
    })
}

/// `PeriodicPeriodArray` (record `+0x510` count, `+0x518` values).
fn periodic_periods(catalog: &ScriptCatalog, id: &str, layers: &[&CatalogRecord]) -> Result<Vec<i32>, String> {
    let period_slots = ScriptCatalog::array_slots(layers, "PeriodicPeriodArray")?;
    let period_count_arr = period_slots.keys().next_back().map_or(0, |&k| k + 1);
    let mut periodic_periods = Vec::with_capacity(period_count_arr as usize);
    for i in 0..period_count_arr {
        let p = if period_slots.contains_key(&i) {
            let val = catalog
                .get("effect", id, &format!("PeriodicPeriodArray[{i}]"))
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| period_slots.get(&i).and_then(|n| n.attribute("value")));
            parse_game_time(id, &format!("PeriodicPeriodArray[{i}]"), val)?
        } else {
            0
        };
        periodic_periods.push(p);
    }
    Ok(periodic_periods)
}

pub(super) fn capture_node_chain(effects: &Effects<'_>, mut node: u32) -> Result<Vec<StoredNode>, String> {
    let nodes = effects.nodes.borrow();
    let mut chain = Vec::new();
    while node != 0 {
        let entry = &nodes[node as usize - 1];
        let parent_is_root = entry.parent == ROOT_PARENT;
        chain.push(StoredNode {
            effect: entry.effect.clone(),
            caster: entry.ctx.caster,
            source: entry.ctx.source,
            target: entry.ctx.target,
            point: effects.node_points.borrow().get(&node).copied(),
            parent_is_root,
            life: entry.life.clone(),
        });
        if parent_is_root || entry.parent == 0 {
            break;
        }
        node = entry.parent;
    }
    chain.reverse();
    Ok(chain)
}

/// The kept contexts as nodes of this run; the last one is the keeper's own.
pub(super) fn hydrate_node_chain(effects: &Effects<'_>, chain: &[StoredNode]) -> Context {
    let mut nodes = effects.nodes.borrow_mut();
    let mut parent = if chain[0].parent_is_root { ROOT_PARENT } else { 0 };
    let mut leaf = Context::default();
    for stored in chain {
        let idx = nodes.len() as u32 + 1;
        let mut ctx = Context { caster: stored.caster, source: stored.source, target: stored.target, node: idx };
        let mut point = stored.point;
        super::replay_effects::replaced_slots(&stored.life, &mut ctx, &mut point);
        if let Some(point) = point {
            effects.node_points.borrow_mut().insert(idx, point);
        }
        nodes.push(EffectNode {
            effect: stored.effect.clone(),
            ctx,
            parent,
            life: stored.life.clone(),
            hold: None,
        });
        parent = idx;
        leaf = ctx;
    }
    leaf
}

/// `0xb563d0` + `0xb56130` + `0xb57a70`: execute `CEffectCreatePersistent` (slot 1 of class 13).
pub(super) fn execute(
    effects: &mut Effects<'_>,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<(), String> {
    let spec = parse_spec(effects.catalog, id, layers)?;
    let which_loc = validate_which_location(id, layers, "WhichLocation")?;
    let start_loc = validate_which_location(id, layers, "OffsetVectorStartLocation")?;
    let end_loc = validate_which_location(id, layers, "OffsetVectorEndLocation")?;
    validate_which_location(id, layers, "OffsetFacingFallback")?;

    let location = resolve_location(effects, id, "WhichLocation", which_loc, ctx)?
        .ok_or_else(|| format!("CEffectCreatePersistent {id:?} WhichLocation: needs 0xa1f590"))?;
    let vector_start = resolve_location(effects, id, "OffsetVectorStartLocation", start_loc, ctx)?;
    let vector_end = resolve_location(effects, id, "OffsetVectorEndLocation", end_loc, ctx)?;

    // `0xb57a70` always seeds three stream-7 list walkers in order: effects, offsets, periods.
    let stream = &mut effects.streams[PERSISTENT_STREAM];
    let effect_walk = ListWalkState::seeded(spec.periodic_effects.len() as u32, stream, effects.table);
    let offset_walk = ListWalkState::seeded(spec.periodic_offsets.len() as u32, stream, effects.table);
    let period_walk = ListWalkState::seeded(spec.periodic_periods.len() as u32, stream, effects.table);

    let persistent_id = {
        effects.persistents.next_id += 1;
        effects.persistents.next_id
    };
    let channel = effects.persistents.channel;
    if spec.flags & 1 != 0 {
        effects.persistents.augments.adjust_channel(channel, true)?;
    }
    let node_chain = capture_node_chain(effects, ctx.node)?;
    let context = effects.nodes.borrow()[ctx.node as usize - 1].life.hold();
    // `0xa1f590`: the context keeps the resolved `WhichLocation` at `+0xf8`.
    let place = slot_location(effects, location, which_loc.is_some_and(|which| !which.bare_point))
        .ok_or_else(|| format!("CEffectCreatePersistent {id:?}: the location its context keeps (0xa1f590)"))?;
    effects.nodes.borrow()[ctx.node as usize - 1].life.set_location_f8(place);
    let mut persistent = Persistent {
        channel,
        id: persistent_id,
        effect_id: id.to_owned(),
        period_count: spec.period_count,
        spec,
        start_loop: effects.persistents_start_loop,
        sync: PersistentLocations::capture(effects, ctx, [which_loc, start_loc, end_loc],
            [Some(location), vector_start, vector_end]),
        revealer: 0,
        ended: false,
        caster: ctx.caster,
        source: ctx.source,
        target: ctx.target,
        node_chain,
        _context: context,
        time_left: 0,
        count: 0,
        state: 0,
        location,
        vector_start,
        vector_end,
        effect_walk,
        offset_walk,
        period_walk,
    };

    // 0xb57e0b.
    keep_vector(effects, &mut persistent)?;
    if let Some((radius, height_map)) = persistent.spec.reveal {
        // 0xb57f3d: the revealer's player is the context's (`+0x238`), its place the persistent's `+0x48`.
        let player = effects.units.get(ctx.caster).map(|unit| unit.owner).ok_or_else(|| {
            format!("CEffectCreatePersistent {id:?}: the revealer of a caster that is gone (0x63d5c0)")
        })?;
        let place = slot_location(effects, location, which_loc.is_some_and(|which| !which.bare_point))
            .ok_or_else(|| format!("CEffectCreatePersistent {id:?}: the place of its revealer (0xaebd30)"))?;
        persistent.revealer = effects.units.revealers.add_circle(player, place, radius, height_map).unwrap_or(0);
    }

    if persistent.spec.initial_delay > 0 {
        persistent.time_left = persistent.spec.initial_delay;
    } else {
        period_effect(effects, &mut persistent)?;
        if persistent.state != 4 {
            period_next(effects, &mut persistent)?;
        }
    }

    if std::env::var_os("TANK_TRACE_PERSISTENTS").is_some() {
        eprintln!(
            "persistent {} {id} caster {:#x} target {:#x} at loop {} sync {}",
            persistent.id, ctx.caster, ctx.target, persistent.start_loop, persistent.sync.is_some()
        );
    }
    effects.persistents.items.push(persistent);
    Ok(())
}

/// `0xb56470` `CEffectDestroyPersistent`: in the scope of `WhichLocation` (`entry+0x130`; `0xb504f0`), a unit at the
/// location gets `0xb2f0c0` (ResponseFlags, refused unless default); `0xb561e0` then finishes (`0xb58510`) the
/// persistents of the list (`0x3761298 + 8`, oldest first) that are not over (`+0x34` = 4), whose effect is `Effect`
/// (`entry+0xa0`, the link's `+0x40`, when set) and whose point (`+0x48`) is within `Radius` (`entry+0xac`;
/// `(d * d) >> 12` per axis against `(r * r) >> 12`), at most `Count` (`entry+0xa8`; 0: all), and whose context
/// matches the owner filters: RequireCaster (`+0x198`, `SEffectWhichUnit` zeroed: Effect none, Value 0 Caster) gives
/// the unit of that slot of the effect's context (`0xa23ea0` with `0x8298c0(Value)`: Caster is slot 3, `+0x288` when
/// `+0x2a8` bit 6), which a persistent's context must have in the same slot (no filter for none); RequireCreator
/// (`+0x1a8`, `SEffectWhichPlayer` Value 0 Origin, `0xa1e490`) the player, which must be the persistent context's
/// `+0x13c` (no filter for 0x10). The port's persistent keeps its context's caster; its player is that unit's owner.
pub(super) fn destroy(
    effects: &mut Effects<'_>,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<(), String> {
    require_default_flags(layers, "ResponseFlags")
        .map_err(|_| format!("CEffectDestroyPersistent {id:?} ResponseFlags: needs 0xb2f0c0 unit responses"))?;
    for path in ["RequireCaster.Effect", "RequireCaster.History", "RequireCreator.Effect"] {
        if field(layers, path).is_some_and(|value| !value.is_empty() && value != "-1" && value != "Unknown") {
            return Err(format!("CEffectDestroyPersistent {id:?} {path}: the owner filter of 0xb561e0 is not ported"));
        }
    }
    let require_caster = match field(layers, "RequireCaster.Value") {
        None | Some("0" | "Caster") => ctx.caster,
        // Unknown (-1) names no unit: 0x828fd0 gives none and the filter is off.
        Some("-1" | "Unknown") => 0,
        Some(other) => return Err(format!("CEffectDestroyPersistent {id:?} RequireCaster.Value {other:?}")),
    };
    let require_creator = match field(layers, "RequireCreator.Value") {
        None | Some("0" | "Origin" | "3" | "Caster") => {
            effects.units.get(ctx.caster).map_or(16, |unit| if unit.owner <= 15 { unit.owner } else { 16 })
        }
        // Unknown (-1): 0xa1e490 gives 0x10, the filter is off.
        Some("-1" | "Unknown") => 16,
        Some(other) => return Err(format!("CEffectDestroyPersistent {id:?} RequireCreator.Value {other:?}")),
    };
    let which = validate_which_location(id, layers, "WhichLocation")?;
    let location = resolve_location(effects, id, "WhichLocation", which, ctx)?
        .ok_or_else(|| format!("CEffectDestroyPersistent {id:?} WhichLocation: needs 0xa1f590"))?;
    let effect = field(layers, "Effect").unwrap_or("").to_owned();
    let count = integer(layers, "Count", 0)?;
    let radius = fixed(layers, "Radius", 0)?;
    let mut left = if count == 0 { effects.persistents.items.len() as u32 } else { count };
    let point = location.point;
    let ids: Vec<u64> = effects.persistents.items.iter().map(|p| p.id).collect();
    for pid in ids {
        if left == 0 {
            break;
        }
        let Some(index) = effects.persistents.items.iter().position(|p| p.id == pid) else { continue };
        let p = &effects.persistents.items[index];
        if p.state == 4 {
            continue;
        }
        if require_caster != 0 && p.caster != require_caster {
            continue;
        }
        if require_creator != 16 {
            let owner = effects.units.get(p.caster).map(|unit| unit.owner).ok_or_else(|| {
                format!("CEffectDestroyPersistent {id:?}: the player of a persistent whose caster is gone")
            })?;
            if owner != require_creator {
                continue;
            }
        }
        if !effect.is_empty() && p.effect_id != effect {
            continue;
        }
        let [x, y] = point;
        let [px, py] = p.location.point;
        let dx = i64::from(x.wrapping_sub(px));
        let dy = i64::from(y.wrapping_sub(py));
        let r = i64::from(radius);
        let d = ((dy * dy) >> 12) as i32;
        let d = d.wrapping_add(((dx * dx) >> 12) as i32);
        if d > ((r * r) >> 12) as i32 {
            continue;
        }
        let mut p = effects.persistents.items.remove(index);
        let result = finish(effects, &mut p);
        let at = index.min(effects.persistents.items.len());
        effects.persistents.items.insert(at, p);
        result?;
        left -= 1;
    }
    Ok(())
}

/// `0xb56100`: whether more periods remain (`Flags.PersistUntilDestroyed` or `count < period_count`).
fn goes_on(p: &Persistent) -> bool {
    (p.spec.flags >> FLAG_PERSIST_UNTIL_DESTROYED) & 1 != 0 || p.count < p.period_count
}

fn flag_set(p: &Persistent, bit: u32) -> bool {
    (p.spec.flags >> bit) & 1 != 0
}

/// Length of a period (`0xb581f0` / `0xb583f0`).
fn period_length(effects: &mut Effects<'_>, p: &mut Persistent, index: u32) -> i32 {
    let count = p.spec.periodic_periods.len();
    if count == 0 {
        return 0;
    }
    let idx = if flag_set(p, FLAG_RANDOM_PERIOD) {
        p.period_walk.next_index(
            p.spec.period_rand_mode,
            &mut effects.streams[PERSISTENT_STREAM],
            effects.table,
        ) as usize
    } else {
        (index as usize) % count
    };
    p.spec.periodic_periods[idx]
}

/// `PeriodicValidator` check (`0xb581f0`, `0xb586b0`): returns `true` when the validator FAILS (ending the persistent).
fn periodic_validator_failed(effects: &Effects<'_>, p: &Persistent) -> Result<bool, String> {
    let link = &p.spec.periodic_validator;
    if link.is_empty() || effects.catalog.contains("validator", link) == Some(false) {
        return Ok(false);
    }
    let ctx = hydrate_node_chain(effects, &p.node_chain);
    let mut visiting = BTreeSet::new();
    Ok(!effects.validate(link, ctx, &mut visiting)?)
}

/// `0xb56620`: execute the effect of the persistent's current state.
fn period_effect(effects: &mut Effects<'_>, p: &mut Persistent) -> Result<usize, String> {
    let previous = std::mem::replace(&mut effects.persistents.channel, p.channel);
    let result = run_period_effect(effects, p);
    effects.persistents.channel = previous;
    result
}

fn run_period_effect(effects: &mut Effects<'_>, p: &mut Persistent) -> Result<usize, String> {
    // `+0x25a` of the context the period runs in: the index of the periodic effect in its list.
    let mut listed = u16::MAX;
    let (effect, offset): (String, [i32; 3]) = match p.state {
        1 => {
            let link = if p.spec.periodic_effects.is_empty() {
                String::new()
            } else {
                let idx = if flag_set(p, FLAG_RANDOM_EFFECT) {
                    p.effect_walk.next_index(
                        p.spec.effect_rand_mode,
                        &mut effects.streams[PERSISTENT_STREAM],
                        effects.table,
                    ) as usize
                } else {
                    (p.count as usize) % p.spec.periodic_effects.len()
                };
                listed = idx as u16;
                p.spec.periodic_effects[idx].clone()
            };
            let offset = if p.spec.periodic_offsets.is_empty() {
                [0, 0, 0]
            } else {
                let idx = if flag_set(p, FLAG_RANDOM_OFFSET) {
                    p.offset_walk.next_index(
                        p.spec.offset_rand_mode,
                        &mut effects.streams[PERSISTENT_STREAM],
                        effects.table,
                    ) as usize
                } else {
                    (p.count as usize) % p.spec.periodic_offsets.len()
                };
                p.spec.periodic_offsets[idx]
            };
            (link, offset)
        }
        0 => (p.spec.initial_effect.clone(), p.spec.initial_offset),
        2 => (p.spec.expire_effect.clone(), p.spec.expire_offset),
        3 => (p.spec.cancel_effect.clone(), p.spec.cancel_offset),
        4 => (p.spec.final_effect.clone(), p.spec.final_offset),
        _ => return Ok(0),
    };

    if effect.is_empty() || effects.catalog.contains("effect", &effect) == Some(false) {
        return Ok(0);
    }

    let base_ctx = hydrate_node_chain(effects, &p.node_chain);
    let mut location = p.location;
    if offset != [0, 0, 0] {
        // 0xb56978..0xb569f7 resolves live unit slots at each period. The
        // offset child receives a point, never the parent's target unit.
        let startup = effects.view.startup;
        let error = || format!("CEffectCreatePersistent {:?} offset {offset:?}: missing 0x980a50 XY inputs", p.effect_id);
        let sin = startup.sin_table.as_ref().ok_or_else(error)?;
        if offset[2] != 0 {
            return Err(format!("CEffectCreatePersistent {:?}: 0x980a50 needs a 3D target", p.effect_id));
        }
        let position = |slot: TargetSlot| match slot.unit {
            Some(tag) => effects.units.get(tag).map(|u| u.position).ok_or_else(error),
            None => Ok(slot.point),
        };
        let from = position(p.vector_start.ok_or_else(error)?)?;
        let to = position(p.vector_end.ok_or_else(error)?)?;
        let angle = if from == to {
            let (_, layers) = effects.effect_layers(&p.effect_id, base_ctx)?;
            let fallback = validate_which_location(&p.effect_id, &layers, "OffsetFacingFallback")?;
            resolve_location(effects, &p.effect_id, "OffsetFacingFallback", fallback, base_ctx)?
                .and_then(|s| s.unit).and_then(|tag| effects.units.get(tag))
                .map(|unit| unit.facing).ok_or_else(error)?
        } else {
            0 // 0x980a50 derives the angle from the vector.
        };
        let extent = |v: u32| i32::try_from(v).ok().and_then(|v| v.checked_mul(4096)).ok_or_else(error);
        location.point = hots_replay_core::offset_point::offset_point_xy(
            position(location)?, [offset[0], offset[1]], from, to, angle, sin,
            [extent(startup.map.width)?, extent(startup.map.height)?],
        )?;
        location.unit = None;
        location.height = None;
    }
    // The child's target follows the slot of the location, unless an offset made it a point of its own (0xb56b13).
    let link = if offset != [0; 3] { 0 } else { p.sync.as_ref().map_or(0, |sync| sync.selectors[0]) };
    let mut child_ctx = effects.clone_node(base_ctx);
    match location.unit {
        Some(tag) => child_ctx.target = tag,
        None => {
            child_ctx.target = 0;
            let [x, y] = location.point;
            let place = location.height.map_or_else(|| effects.ground([x, y]), |z| [x, y, z]);
            effects
                .node_points
                .borrow_mut()
                .insert(child_ctx.node, place);
        }
    }

    // `0xb56620`: `+0x258` counts the periods: one more for a period, two more for the effects after them.
    let periods = match p.state {
        0 => 0,
        1 => (p.count as u16).wrapping_add(1),
        _ => (p.count as u16).wrapping_add(2),
    };
    effects.nodes.borrow()[child_ctx.node as usize - 1].life.set_periods(periods, listed);
    let res = effects.run_effect_with(&effect, child_ctx, Setters::target(link))?;
    let end_bit = if res != 0 {
        FLAG_EFFECT_FAILURE
    } else {
        FLAG_EFFECT_SUCCESS
    };
    if flag_set(p, end_bit) {
        p.ended = true;
    }
    Ok(usize::from(res != EFFECT_NOT_RUN))
}

/// `0xb581f0` + `0xb583f0`: advance the period chain from a period boundary.
fn period_next(effects: &mut Effects<'_>, p: &mut Persistent) -> Result<usize, String> {
    let mut fired = 0;
    let mut at_next = true;
    loop {
        if at_next {
            if !goes_on(p) {
                p.state = 2;
                p.time_left = p.spec.expire_delay;
                return Ok(fired);
            }
            p.state = 1;
            let len = period_length(effects, p, p.count);
            p.time_left = p.time_left.wrapping_add(len);
            if periodic_validator_failed(effects, p)? {
                p.ended = true;
                return Ok(fired);
            }
            at_next = false;
        } else {
            if !period_run(effects, p, &mut fired)? {
                return Ok(fired);
            }
            at_next = true;
        }
    }
}

/// `0xb583f0`: fire due periodic effects while `time_left <= 0`. Returns `true` to jump back to `0xb581f0`.
fn period_run(
    effects: &mut Effects<'_>,
    p: &mut Persistent,
    fired: &mut usize,
) -> Result<bool, String> {
    if p.time_left <= 0 {
        loop {
            *fired += period_effect(effects, p)?;
            p.count = p.count.wrapping_add(1);
            if !goes_on(p) {
                break;
            }
            let mut len = period_length(effects, p, p.count);
            if flag_set(p, FLAG_PERSIST_UNTIL_DESTROYED) {
                len = len.max(MIN_PERSIST_PERIOD);
            }
            p.time_left = p.time_left.wrapping_add(len);
            if p.time_left > 0 {
                break;
            }
        }
    }
    Ok(p.time_left <= 0)
}

/// `0xb586b0`: step one persistent for the current game loop. Returns `true` when it is over.
fn channel_valid(pool: &PersistentPool, p: &Persistent) -> bool {
    (!flag_set(p, 0) || pool.augments.channel_active(p.channel))
        && (!flag_set(p, 1) || pool.augments.channel_live(p.channel))
}

/// The start of `0xb586b0`: each location follows its slot of the persistent's context (`0xa21cf0`), with the place the
/// unit has now.
/// `0x63f3b0`: the location of a unit, `None` when it is gone.
pub(super) fn unit_location(world: &super::StartupWorld, units: &UnitPool, tag: u32)
    -> Result<Option<super::context_life::Seen>, String> {
    let Some(unit) = units.get(tag) else { return Ok(None) };
    let links = world.script_catalog.link_order.as_ref().ok_or("0x63f3b0: the unit links")?;
    let link = links.probe_index("Unit", &unit.unit_type).and_then(|link| u16::try_from(link).ok())
        .ok_or("0x63f3b0: the unit link")?;
    let [x, y] = unit.position;
    let z = unit.flight_height.or_else(|| world.navmesh_files.height_at(unit.position))
        .ok_or("0x63f3b0: the height at the unit")?;
    let mut bytes = Vec::with_capacity(30);
    super::xray_words::write_location(&mut bytes, [x, y, z], Some((tag, link, unit.owner, unit.facing)), true);
    bytes.try_into().map(Some).map_err(|_| "0x63f3b0: the size of a location".into())
}

fn follow_context(effects: &Effects<'_>, p: &mut Persistent) -> Result<(), String> {
    let life = &p.node_chain.last().expect("the persistent's own context").life;
    let Some(sync) = p.sync.as_mut() else { return Ok(()) };
    for i in 0..3 {
        let Some((slot, revision)) = life.slot(sync.selectors[i])? else { continue };
        if sync.revisions[i] == revision || !slot.is_set() {
            continue;
        }
        sync.revisions[i] = revision;
        if slot.unit == 0 {
            continue;
        }
        // 0x728620 copies the context's slot, which 0x63f3b0 filled at the last end of a loop.
        let bytes = match life.seen(sync.selectors[i]) {
            Some(seen) => seen,
            None => {
                let mut bytes = unit_location(effects.view.startup, effects.units, slot.unit)?
                    .ok_or_else(|| format!("0xa21cf0: {} follows a unit that is gone and was never seen", p.effect_id))?;
                bytes[19..23].copy_from_slice(&((life.facing(sync.selectors[i]) << 6) >> 6).to_le_bytes());
                bytes
            }
        };
        let size = sync.slots.len() / 3;
        let own = &mut sync.slots[i * size..][..size];
        if own[27] & 0x10 != 0 {
            // 0x68fef0: a slot that holds a point (`+0x20` bit 4) takes the point (0x63dc00) alone.
            own[7..19].copy_from_slice(&bytes[7..19]);
        } else {
            own.copy_from_slice(&bytes);
        }
    }
    Ok(())
}

/// `0xb56000`: below a TargetVectorLock cast the end point of the offset vector stays at its delta from the start.
fn keep_vector(effects: &Effects<'_>, p: &mut Persistent) -> Result<(), String> {
    let life = &p.node_chain.last().expect("the persistent's own context").life;
    let (Some(sync), Some(start), Some(end)) = (p.sync.as_mut(), p.vector_start, p.vector_end.as_mut()) else {
        return Ok(());
    };
    if end.unit.is_some() || !life.vector_lock() {
        return Ok(());
    }
    // 0x63e130: the unit's point, the last one of the slot when it is gone.
    let size = sync.slots.len() / 3;
    let word = |o: usize| i32::from_le_bytes(sync.slots[size + o..][..4].try_into().unwrap());
    let from = start.unit.and_then(|tag| effects.units.get(tag)).map_or_else(|| [word(7), word(11)], |unit| unit.position);
    end.point = [from[0].wrapping_add(sync.delta[0]), from[1].wrapping_add(sync.delta[1])];
    let z = effects.view.startup.navmesh_files.height_at(end.point).ok_or("0x63ecb0: the height at the end of the vector")?;
    let mut bytes = Vec::with_capacity(size);
    super::xray_words::write_location(&mut bytes, [end.point[0], end.point[1], z], None, true);
    sync.slots[2 * size..].copy_from_slice(&bytes);
    Ok(())
}

fn step(
    effects: &mut Effects<'_>,
    p: &mut Persistent,
    game_loop: u32,
    step_dt: i32,
) -> Result<(bool, usize), String> {
    if p.state == 4 {
        return Ok((true, 0));
    }
    if p.start_loop > game_loop {
        return Ok((false, 0));
    }
    follow_context(effects, p)?;
    keep_vector(effects, p)?;
    if let Some(tag) = p.location.unit {
        if let Some(unit) = effects.units.get(tag) {
            p.location.point = unit.position;
        }
    }
    if periodic_validator_failed(effects, p)? {
        p.ended = true;
    }
    if p.ended || !channel_valid(effects.persistents, p) {
        return Ok((true, 0));
    }
    if !flag_set(p, FLAG_PERSIST_UNTIL_DESTROYED)
        && p.count >= p.period_count
        && p.time_left <= 0
    {
        return Ok((true, 0));
    }
    if p.time_left > 0 {
        p.time_left = p.time_left.wrapping_sub(step_dt);
    }
    let mut fired = 0;
    if p.state != 0 {
        if !goes_on(p) {
            return Ok((false, 0));
        }
        if period_run(effects, p, &mut fired)? {
            fired += period_next(effects, p)?;
        }
        return Ok((false, fired));
    }
    if p.time_left > 0 {
        return Ok((false, 0));
    }
    fired += period_effect(effects, p)?;
    if p.state != 4 {
        fired += period_next(effects, p)?;
    }
    Ok((false, fired))
}

/// `0xb58510`: finish a persistent that has ended (`ExpireEffect`/`CancelEffect`, then `FinalEffect`).
fn finish(effects: &mut Effects<'_>, p: &mut Persistent) -> Result<usize, String> {
    if p.state == 4 {
        return Ok(0);
    }
    let expire = !flag_set(p, FLAG_PERSIST_UNTIL_DESTROYED)
        && p.count >= p.period_count
        && p.time_left <= 0
        && !p.ended && channel_valid(effects.persistents, p);
    if flag_set(p, 0) {
        effects.persistents.augments.adjust_channel(p.channel, false)?;
    }
    p.state = if expire { 2 } else { 3 };
    let mut fired = period_effect(effects, p)?;
    p.state = 4;
    fired += period_effect(effects, p)?;
    effects.units.revealers.end(std::mem::take(&mut p.revealer));
    Ok(fired)
}

/// `0xb58a50`: advance all live persistents in creation order (called from `0x999550` walk 3 at `0x99985d`).
#[allow(clippy::too_many_arguments)]
pub(super) fn advance_persistents(
    catalog: &ScriptCatalog,
    table: &RandomTable,
    streams: &mut [EngineRandom; STREAM_COUNT],
    units: &mut UnitPool,
    objects: &Objects,
    view: SearchView<'_>,
    persistents: &mut PersistentPool,
    game_loop: u32,
    step_dt: i32,
) -> Result<usize, String> {
    let ids: Vec<u64> = persistents.items.iter().map(|p| p.id).collect();
    if ids.is_empty() {
        return Ok(0);
    }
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
    for id in ids {
        let Some(idx) = effects.persistents.items.iter().position(|p| p.id == id) else {
            continue;
        };
        let mut p = effects.persistents.items.remove(idx);
        let (over, count) = match step(&mut effects, &mut p, game_loop, step_dt) {
            Ok(res) => res,
            Err(err) => {
                effects.persistents.items.insert(idx.min(effects.persistents.items.len()), p);
                return Err(err);
            }
        };
        fired += count;
        if over {
            if p.state != 4 {
                fired += finish(&mut effects, &mut p)?;
            }
        } else {
            let pos = effects
                .persistents
                .items
                .iter()
                .position(|other| other.id > p.id)
                .unwrap_or(effects.persistents.items.len());
            effects.persistents.items.insert(pos, p);
        }
    }
    Ok(fired)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::CatalogNode;
    use crate::stormreplay::world_start::{StartupWorld, UnitCatalogVitals};
    use hots_replay_core::random::{seeded_streams, TABLE_LEN};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn test_table() -> RandomTable {
        let mut words = [0u32; TABLE_LEN];
        for (i, w) in words.iter_mut().enumerate() {
            *w = (i as u32).wrapping_mul(0x9e37_79b9).wrapping_add(0x1234_5678);
        }
        RandomTable::from_words(words)
    }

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

    /// A level map of one cell and the links of the units used here, for the locations the contexts keep.
    fn flat_world() -> StartupWorld {
        let mut world = StartupWorld::empty_for_test();
        let mut raw = vec![0; 64 + 4 * 2];
        raw[8..12].copy_from_slice(&2u32.to_le_bytes());
        raw[12..16].copy_from_slice(&2u32.to_le_bytes());
        world.navmesh_files.height_map = Some(raw);
        let links = super::super::catalog_link_order::CatalogLinkOrder::for_test("Unit", &["Dummy", "TestHero"]);
        world.script_catalog.link_order = Some(links.into());
        world
    }

    #[test]
    fn list_walk_modes_mirror_engine_feistel_and_no_repeat() {
        let table = test_table();
        let mut stream = EngineRandom::seeded(0x1234_5678);

        // Shuffle (`0x1f227e0` + `0x1f22840` + `0x1f22a00`): yields a full permutation of 0..5.
        let mut shuf = ListWalkState::seeded(5, &mut stream, &table);
        let mut seen = Vec::new();
        for _ in 0..5 {
            seen.push(shuf.next_index(ListWalkMode::Shuffle, &mut stream, &table));
        }
        let mut sorted = seen.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4]);

        // RandomNoRepeat: never repeats the previous element when count > 1.
        let mut nr = ListWalkState::seeded(4, &mut stream, &table);
        let mut prev = nr.next_index(ListWalkMode::RandomNoRepeat, &mut stream, &table);
        for _ in 0..20 {
            let cur = nr.next_index(ListWalkMode::RandomNoRepeat, &mut stream, &table);
            assert_ne!(cur, prev);
            prev = cur;
        }
    }

    #[test]
    fn persistent_lifecycle_initial_periodic_expire_final_and_rng_draws() {
        // Build a catalog with a buff applying a persistent that has:
        // InitialDelay=0.125 (2 loops), InitialEffect, PeriodCount=2, PeriodicPeriod=0.0625 (1 loop),
        // PeriodicEffect, ExpireDelay=0.0625 (1 loop), ExpireEffect, FinalEffect.
        // Each effect modifies Life on Target.
        let layer: Arc<[CatalogRecord]> = vec![
            rec(
                "CUnit",
                "TestHero",
                None,
                vec![node("", None, &[])],
            ),
            rec(
                "CEffectCreatePersistent",
                "TestPersistent",
                None,
                vec![
                    node("", None, &[]),
                    node("WhichLocation", Some(0), &[("Value", "TargetUnit")]),
                    node("InitialDelay", Some(0), &[("value", "0.125")]),
                    node("InitialEffect", Some(0), &[("value", "Add1Life")]),
                    node("PeriodCount", Some(0), &[("value", "2")]),
                    node("PeriodicPeriodArray", Some(0), &[("value", "0.0625")]),
                    node("PeriodicEffectArray", Some(0), &[("value", "Add10Life")]),
                    node("ExpireDelay", Some(0), &[("value", "0.0625")]),
                    node("ExpireEffect", Some(0), &[("value", "Add100Life")]),
                    node("FinalEffect", Some(0), &[("value", "Add1000Life")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add1Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "1")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add10Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "10")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add100Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "100")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add1000Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "1000")]),
                ],
            ),
        ]
        .into();

        let catalog = ScriptCatalog::new(&[layer]);
        let table = test_table();
        let mut streams = seeded_streams(0x9999);
        let expected_after_3 = {
            let mut s = streams[PERSISTENT_STREAM];
            for _ in 0..3 {
                s.next(&table);
            }
            s
        };

        let mut units = UnitPool::new();
        let mut vitals = UnitCatalogVitals::default();
        vitals.life_max = Some(10_000 << 12);
        vitals.life_start = Some(0);
        let tag = units
            .allocate(super::super::unit_pool::Unit::new(
                "TestHero".to_owned(),
                1,
                [0, 0],
                0,
                vitals,
                (0, 0),
            ))
            .unwrap();
        let objects = Objects::default();
        let startup = flat_world();
        let filter_names = BTreeMap::new();
        let alliances = BTreeMap::new();
        let upgrades = BTreeMap::new();
        let view = SearchView::for_test(&startup, &filter_names, &alliances, &upgrades);
        let mut persistents = PersistentPool::default();

        // Invoke at startup (start_loop = 2).
        let args = [tag, 0, tag, 0, 0];
        let _ = args;
        let mut effects = Effects {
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
            persistents_start_loop: 2,
        };
        effects.run_effect("TestPersistent", Context { caster: tag, source: tag, target: tag, node: 0 }).unwrap();
        // `0xb57a70` draws exactly 3 times from stream 7.
        assert_eq!(streams[PERSISTENT_STREAM], expected_after_3);
        assert_eq!(persistents.len(), 1);
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 0);

        let step_dt = 0x1000;
        // Loop 1: start_loop == 2 > 1 -> skipped.
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 1, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 0);
        // Loop 2: initial_delay 2.0 -> 1.0 -> still waiting.
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 2, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 0);
        // Loop 3: initial_delay 1.0 -> 0.0 -> InitialEffect (+1), period_next sets left = 1.0.
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 3, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 1 << 12);
        // Loop 4: period 0 -> PeriodicEffect (+10), left = 1.0.
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 4, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 11 << 12);
        // Loop 5: period 1 -> PeriodicEffect (+10), period_next enters state 2 with expire_delay = 1.0.
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 5, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 21 << 12);
        // Loop 6: expire_delay 1.0 -> 0.0 (ticks down, finishes next loop per 0xb586b0).
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 6, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 21 << 12);
        // Loop 7: finish -> ExpireEffect (+100) + FinalEffect (+1000), removed from pool.
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 7, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 1121 << 12);
        assert_eq!(persistents.len(), 0);
    }

    #[test]
    fn persist_until_destroyed_stops_on_periodic_validator_and_runs_cancel_final() {
        let layer: Arc<[CatalogRecord]> = vec![
            rec("CUnit", "TestHero", None, vec![node("", None, &[])]),
            rec(
                "CValidatorUnitCompareVital",
                "LifeBelow10",
                None,
                vec![
                    node("", None, &[]),
                    node("Vital", Some(0), &[("value", "Life")]),
                    node("Compare", Some(0), &[("value", "LT")]),
                    node("Value", Some(0), &[("value", "10")]),
                ],
            ),
            rec(
                "CEffectCreatePersistent",
                "LoopUntil10",
                None,
                vec![
                    node("", None, &[]),
                    node("WhichLocation", Some(0), &[("Value", "TargetUnit")]),
                    node("Flags", Some(0), &[("index", "PersistUntilDestroyed"), ("value", "1")]),
                    node("PeriodicPeriodArray", Some(0), &[("value", "0.0625")]),
                    node("PeriodicEffectArray", Some(0), &[("value", "Add5Life")]),
                    node("PeriodicValidator", Some(0), &[("value", "LifeBelow10")]),
                    node("CancelEffect", Some(0), &[("value", "Add100Life")]),
                    node("FinalEffect", Some(0), &[("value", "Add1000Life")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add5Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "5")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add100Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "100")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "Add1000Life",
                None,
                vec![
                    node("", None, &[]),
                    node("VitalArray", Some(0), &[("index", "Life"), ("Change", "1000")]),
                ],
            ),
        ]
        .into();

        let catalog = ScriptCatalog::new(&[layer]);
        let table = test_table();
        let mut streams = seeded_streams(0x5555);
        let mut units = UnitPool::new();
        let mut vitals = UnitCatalogVitals::default();
        vitals.life_max = Some(10_000 << 12);
        vitals.life_start = Some(0);
        let tag = units
            .allocate(super::super::unit_pool::Unit::new(
                "TestHero".to_owned(),
                1,
                [0, 0],
                0,
                vitals,
                (0, 0),
            ))
            .unwrap();
        let objects = Objects::default();
        let startup = flat_world();
        let filter_names = BTreeMap::new();
        let alliances = BTreeMap::new();
        let upgrades = BTreeMap::new();
        let view = SearchView::for_test(&startup, &filter_names, &alliances, &upgrades);
        let mut persistents = PersistentPool::default();

        let mut effects = Effects {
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
            persistents_start_loop: 2,
        };
        effects.run_effect("LoopUntil10", Context { caster: tag, source: tag, target: tag, node: 0 }).unwrap();
        assert_eq!(persistents.len(), 1);

        let step_dt = 0x1000;
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 2, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 5 << 12);
        assert_eq!(persistents.len(), 1);
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 3, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 10 << 12);
        assert_eq!(persistents.len(), 1);
        advance_persistents(&catalog, &table, &mut streams, &mut units, &objects, view, &mut persistents, 4, step_dt).unwrap();
        assert_eq!(units.get(tag).unwrap().current_vitals[0], 1110 << 12);
        assert_eq!(persistents.len(), 0);
    }

    #[test]
    fn persistent_fails_closed_on_unported_flags_and_offsets() {
        let layer: Arc<[CatalogRecord]> = vec![
            rec(
                "CEffectCreatePersistent",
                "ChanneledP",
                None,
                vec![
                    node("", None, &[]),
                    node("Flags", Some(0), &[("index", "Channeled"), ("value", "1")]),
                ],
            ),
            rec(
                "CEffectCreatePersistent",
                "ChannelingP",
                None,
                vec![
                    node("", None, &[]),
                    node("Flags", Some(0), &[("index", "Channeling"), ("value", "1")]),
                ],
            ),
            rec(
                "CEffectCreatePersistent",
                "OrphanP",
                None,
                vec![
                    node("", None, &[]),
                    node("Flags", Some(0), &[("index", "OrphanParams"), ("value", "1")]),
                ],
            ),
            rec(
                "CEffectCreatePersistent",
                "RevealP",
                None,
                vec![
                    node("", None, &[]),
                    node("RevealRadius", Some(0), &[("value", "5")]),
                    node("RevealArc", Some(0), &[("value", "90")]),
                ],
            ),
            rec(
                "CEffectCreatePersistent",
                "OffsetP",
                None,
                vec![
                    node("", None, &[]),
                    node("InitialEffect", Some(0), &[("value", "DummyChild")]),
                    node("InitialOffset", Some(0), &[("Y", "-1")]),
                ],
            ),
            rec(
                "CEffectModifyUnit",
                "DummyChild",
                None,
                vec![node("", None, &[])],
            ),
        ]
        .into();
        let catalog = ScriptCatalog::new(&[layer]);
        for (id, bit) in [("ChanneledP", 1), ("ChannelingP", 2)] {
            let (_, layers) = catalog.record_layers("effect", id).unwrap();
            assert_eq!(parse_flags(id, &layers).unwrap() & 3, bit);
        }
        for (id, expected_rva) in [
            ("OrphanP", "0xb56a71"),
            ("RevealP", "0xaebd30"),
        ] {
            let (_, layers) = catalog.record_layers("effect", id).unwrap();
            let err = parse_spec(&catalog, id, &layers).err().unwrap();
            assert!(err.contains("CEffectCreatePersistent"), "{err}");
            assert!(err.contains(expected_rva), "{err}");
        }

        let table = test_table();
        let mut streams = seeded_streams(1);
        let mut units = UnitPool::new();
        let tag = units
            .allocate(super::super::unit_pool::Unit::new(
                "Dummy".to_owned(),
                1,
                [0, 0],
                0,
                UnitCatalogVitals::default(),
                (0, 0),
            ))
            .unwrap();
        let objects = Objects::default();
        let startup = flat_world();
        let filter_names = BTreeMap::new();
        let alliances = BTreeMap::new();
        let upgrades = BTreeMap::new();
        let view = SearchView::for_test(&startup, &filter_names, &alliances, &upgrades);
        let mut persistents = PersistentPool::default();
        let mut effects = Effects {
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
            persistents_start_loop: 2,
        };
        let err = effects
            .run_effect("OffsetP", Context { caster: tag, source: tag, target: tag, node: 0 })
            .unwrap_err();
        assert!(err.contains("CEffectCreatePersistent"));
        assert!(err.contains("0x980a50"));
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
