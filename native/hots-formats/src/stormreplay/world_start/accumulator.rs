//! `CAccumulator` catalog evaluation (`0xa85410` -> `0xb1c2a0`, table `0x36d2648`).
//!
//! Engine RVAs (Base98785, image base `0x7ff6f08f0000`):
//! - `0x71beb0` (body `0x71bed7`): `SAccumulatedFixed` evaluator over `AccumulatorArray`:
//!   loops `0xa85410` over each link, sums `Add` into `add_sum` and `Multiply` into `mult_sum`,
//!   and computes `((base as i64 * (mult_sum + 0x1000) as i64) >> 12) as i32 + add_sum`.
//! - `0xa85410`: single `CAccumulator` entry dispatcher; queries `EClassIdCAccumulator` (`0x2bdbf80`,
//!   registered at `0x5ffd50`) via `0x20263b0` and dispatches through `0xb1c2a0` (table `0x36d2648`,
//!   7 slots for class ids `0..=6`):
//!   - `0` `CAccumulator` (abstract base): null
//!   - `1` `CAccumulatorVitals`: `0xb1c270` -> `0xc2eda0` (body `0xc2ef46`)
//!   - `2` `CAccumulatorToken`: `0xb1c210` -> `0xc2f7b0`
//!   - `3` `CAccumulatorTimed`: `0xb1c1e0` -> `0xc2e1f0`
//!   - `4` `CAccumulatorDistance`: `0xb1c180` -> `0xc2d150`
//!   - `5` `CAccumulatorDistanceUnitTraveled`: `0xb1c1b0` -> `0xc2d2b0` (body `0xc2d30e`)
//!   - `6` `CAccumulatorTrackedUnitCount`: `0xb1c240` -> `0xc307f0` (body `0xc309ae` -> `0xc30640`)
//! - `0xa85260`: base clamp and `ApplicationRule` accumulation:
//!   `if value < min { min } else if value > max { max } else { value }`; `0` is not "no limit".
//!   C++ defaults (`0x5fff90`, `0x5fffb0`, `0x366970`, `0x3669b0`): `MinAccumulation = i32::MIN`,
//!   `MaxAccumulation = i32::MAX`, `ApplicationRule = Multiply (0)`.
//! - `0x5ffd50`: enum registration for `EClassIdCAccumulator` (`0x2bdbf80`),
//!   `EVitalsAccumulatorModificationType` (`0x2bdbf20`: `-1 Unknown`, `0 Relative`, `1 PerUnit`,
//!   `2 PerUnitMaxVital`), and `EAccumulatorApplicationRule` (`0x2bdbed0`: `-1 Unknown`,
//!   `0 Multiply`, `1 Add`).
//! - `0x364c40`: catalog schema registration (`0x363420..0x3643d0`).

// Allowed until wired into replay_effects.rs / galaxy_world.rs.
#![allow(dead_code)]

use super::{script_field, ScriptCatalog};
use crate::stormmap::CatalogRecord;
use hots_replay_core::{catalog_value::parse_fixed, engine_math};

/// `EAccumulatorApplicationRule` (`0x2bdbed0`, registered at `0x5ffd50`; default `Multiply` at `0x5fff90`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ApplicationRule {
    Multiply,
    Add,
}

/// `EVitalsAccumulatorModificationType` (`0x2bdbf20`, registered at `0x5ffd50`; default `Relative` at `0x6001b0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VitalModificationType {
    Relative,
    PerUnit,
    PerUnitMaxVital,
}

/// Host state required by the ported `CAccumulator` evaluators (`0xa85410`).
pub(super) trait AccumulatorHost {
    /// Resolve `SEffectWhichUnit` (`UnitSource`) to a unit tag (`0x828fd0` -> `0xa23e80`).
    /// Omitted `value` defaults to `"Caster"` (`0x5f8540`, `EEffectUnit` table `0x2bd4ca0`).
    fn resolve_unit(
        &self,
        value: Option<&str>,
        effect: Option<&str>,
        history: Option<&str>,
    ) -> Result<u32, String>;

    /// Query behavior token count (`0xa58e90` query `0x1f`, `0xc39cc0`, `0xc2f888`) in 20.12 fixed point (`4096 = 1.0`).
    /// Returns `0` when the unit does not carry `token`.
    fn token_count(&self, unit: u32, token: &str) -> Result<i32, String>;

    /// Query unit vital `(current, maximum)` in 20.12 fixed point (`0xaac060`, `0xaaa720`).
    fn vital(&self, unit: u32, vital: &str) -> Result<(i32, i32), String>;

    /// Query `CGame.MaxVitalForFractionalDamage[vital]` in 20.12 fixed point (`0x979030`, `0xc2efad..0xc2f06f`).
    /// Returns `Ok(None)` when unset or non-positive.
    fn max_vital_for_fractional_damage(&self, vital: &str) -> Result<Option<i32>, String>;

    /// Query `(game_time, game_loop)` from the game clock (`0x987b60` -> `GameClock.game_time`, `0x980420` -> current game loop).
    fn game_time_and_loop(&self) -> Result<(i32, u32), String>;

    /// Query elapsed game time (`+0xb8`) of `CBehaviorTimestamp` (`class 8`, `0xc3b4f0`) matching `behavior` on `unit`.
    /// Returns `Ok(None)` when `unit` does not carry that timestamp behavior (`0xc2e2ec`).
    fn behavior_timestamp_elapsed(&self, unit: u32, behavior: &str) -> Result<Option<i32>, String>;

    /// Query creation `game_time` (`node + 0x178`, `0xa1e580`) of the ancestor effect node matching `effect_id` (`0xc2e970`).
    /// Returns `Ok(None)` when no matching effect node is in the current effect history.
    fn effect_start_game_time(&self, effect_id: &str) -> Result<Option<i32>, String>;

    /// Resolve `SEffectWhichLocation` (`StartLocation` / `EndLocation`) to a 2D point `[x, y]` in 20.12 fixed point (`0x828a40` -> `0x63e130`).
    /// Omitted `value` defaults to `"CasterUnit"` (`0x5f84d0`, `EEffectLocation` table `0x2bd5cd8`).
    fn resolve_location_point(
        &self,
        value: Option<&str>,
        effect: Option<&str>,
        history: Option<&str>,
    ) -> Result<[i32; 2], String>;

    /// Query `unit` 2D position `[x, y]` in 20.12 fixed point (`unit + 0x60` decoded via `0x3156a0..0x3160e0`).
    fn unit_position(&self, unit: u32) -> Result<[i32; 2], String>;

    /// Query the anchor 2D position `[+0xbc, +0xc0]` stored on `CBehaviorTimestamp` (`class 8`, `0xc3b500` / `0xc3b350`).
    /// Returns `Ok(None)` when `unit` does not carry `behavior` (`0xc2d3f0`).
    fn behavior_timestamp_anchor(&self, unit: u32, behavior: &str) -> Result<Option<[i32; 2]>, String>;

    /// Query tracked unit tags of `CBehaviorUnitTracker` (`class 2`, `0xa96400`, `0xb1fcf0`) or its persistent shared list (`0xb1fa20`).
    fn tracked_units(&self, tracker_unit: u32, behavior: &str) -> Result<Vec<u32>, String>;

    /// Encode a `TrackedUnitFilters` `"required;excluded"` string into 64-bit masks (`0x640360`).
    fn parse_unit_filter(&self, filters: &str) -> Result<[u64; 2], String>;

    /// Evaluate `0x640360` (`0xc30486`) for `unit` against `tracker_unit` (owner `+0x44`) and `[required, excluded]` masks.
    fn tracked_unit_passes_filter(
        &self,
        tracker_unit: u32,
        unit: u32,
        masks: [u64; 2],
    ) -> Result<bool, String>;

    /// Evaluate `TrackedUnitValidatorArray` (`0xc3058b` -> `0xa25bf0`) with caster `tracker_unit` and target `unit`.
    fn validate_tracked_unit(
        &self,
        tracker_unit: u32,
        unit: u32,
        validators: &[&str],
    ) -> Result<bool, String>;
}

struct BaseParams {
    min: i32,
    max: i32,
    rule: ApplicationRule,
}

/// Evaluate one `CAccumulator` catalog entry (`0xa85410`) and return its clamped 20.12 fixed-point value.
pub(super) fn evaluate(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<i32, String> {
    evaluate_rule(id, fields, host).map(|(_, value)| value)
}

/// Evaluate one `CAccumulator` catalog entry (`0xa85410` -> `0xa85260`), returning `(rule, clamped_value)`.
pub(super) fn evaluate_rule(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let class = fields
        .last()
        .map(|record| record.class.as_ref())
        .ok_or_else(|| format!("CAccumulator {id:?}: missing catalog record layers"))?;

    match class {
        "CAccumulatorToken" => evaluate_token(id, fields, host),
        "CAccumulatorVitals" => evaluate_vitals(id, fields, host),
        "CAccumulatorTimed" => evaluate_timed(id, fields, host),
        "CAccumulatorDistance" => evaluate_distance(id, fields, host),
        "CAccumulatorDistanceUnitTraveled" => evaluate_distance_unit_traveled(id, fields, host),
        "CAccumulatorTrackedUnitCount" => evaluate_tracked_unit_count(id, fields, host),
        "CAccumulator" => Err(format!(
            "CAccumulator {id:?}: abstract base class has no evaluator in 0x36d2648"
        )),
        other => Err(format!(
            "CAccumulator {id:?}: unsupported accumulator class {other:?} (0xa85410)"
        )),
    }
}

/// Apply `AccumulatorArray` entries onto `base` (`SAccumulatedFixed`, `0x71beb0` / `0x71bed7`).
///
/// Computes `((base as i64 * (mult_sum + 0x1000) as i64) >> 12) as i32 + add_sum` with wrapping
/// 32-bit accumulation matching `0x71bf25..0x71bf7e`.
pub(super) fn apply(
    base: i32,
    entries: &[(&str, &[&CatalogRecord])],
    host: &impl AccumulatorHost,
) -> Result<i32, String> {
    apply_rules(base, entries.iter().map(|&(id, fields)| evaluate_rule(id, fields, host)))
}

fn apply_rules(
    base: i32,
    entries: impl Iterator<Item = Result<(ApplicationRule, i32), String>>,
) -> Result<i32, String> {
    let mut add_sum = 0i32;
    let mut mult_sum = 0i32;
    for entry in entries {
        match entry? {
            (ApplicationRule::Add, value) => add_sum = add_sum.wrapping_add(value),
            (ApplicationRule::Multiply, value) => mult_sum = mult_sum.wrapping_add(value),
        }
    }
    let scaled = ((i64::from(base) * i64::from(mult_sum.wrapping_add(0x1000))) >> 12) as i32;
    Ok(scaled.wrapping_add(add_sum))
}

/// `CAccumulatorToken` (`EClassIdCAccumulator` 2, `0xb1c210` -> `0xc2f7b0`).
///
/// Computes `((token_count * Scale) >> 12) + Offset`, clamped to `[MinAccumulation, MaxAccumulation]`
/// via `0xa85260`. C++ defaults (`0x6000f0`, `0x600120`): `Scale = 0`, `Offset = 0`, `UnitSource = Caster`.
fn evaluate_token(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let unit = resolve_unit_source(fields, "UnitSource", host)?;
    token_rule(id, fields, |token| host.token_count(unit, token))
}

/// Vital and movement modifications on self buffs read the current token counter, including changes
/// made by a nested effect. Other source selectors need their own effect history.
pub(super) fn apply_self_tokens(
    catalog: &ScriptCatalog,
    unit: &super::unit_pool::Unit,
    base: i32,
    ids: impl Iterator<Item = impl AsRef<str>>,
) -> Result<i32, String> {
    apply_rules(base, ids.map(|link| {
        let id = link.as_ref();
        let (class, layers) = catalog.record_layers("accumulator", id)?;
        let source = field(&layers, "UnitSource.Value").or_else(|| field(&layers, "UnitSource"));
        if class != "CAccumulatorToken"
            || !matches!(source, None | Some("Caster" | "Target"))
            || field(&layers, "UnitSource.Effect").is_some()
            || field(&layers, "UnitSource.History").is_some()
        {
            return Err(format!("self accumulator {id} needs {class} source {source:?}"));
        }
        token_rule(id, &layers, |token| {
            super::replay_effects::query_token_count_with(catalog, unit, token).map(|pair| pair.0)
        })
    }))
}

fn token_rule(
    id: &str,
    fields: &[&CatalogRecord],
    read_count: impl FnOnce(&str) -> Result<i32, String>,
) -> Result<(ApplicationRule, i32), String> {
    let base = parse_base_params(id, fields)?;
    let token = field(fields, "TokenId").unwrap_or("");
    let scale = fixed_field(id, fields, "Scale", 0)?;
    let offset = fixed_field(id, fields, "Offset", 0)?;

    let count = read_count(token)?;
    let scaled = ((i64::from(count) * i64::from(scale)) >> 12) as i32;
    let raw = scaled.wrapping_add(offset);
    Ok((base.rule, clamp_value(raw, base.min, base.max)))
}

/// `CAccumulatorVitals` (`EClassIdCAccumulator` 1, `0xb1c270` -> `0xc2eda0` / `0xc2ef46`).
///
/// Reads `(current, max)` for `VitalType` (`0xaaa720` / `0xaac060`), optionally clamps `max` to
/// `CGame.MaxVitalForFractionalDamage[VitalType]` (`0x979030`, `0xc2efad..0xc2f06f`), computes
/// `current` or `max - current` clamped to `[0, max]` (`0xc2f23f..0xc2f24c`), applies `ModificationType`
/// (`0xc2f25a..0xc2f414`), multiplies by `Ratio` (`0xc2f422..0xc2f44a`), and clamps via `0xa85260`.
/// When `max == 0`, the engine exits at `0xc2f06f` with status 1 (skipped / 0 contribution).
fn evaluate_vitals(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let base = parse_base_params(id, fields)?;
    let vital_type = match field(fields, "VitalType").unwrap_or("Life") {
        vital @ ("Life" | "Shields" | "Energy") => vital,
        other => {
            return Err(format!(
                "CAccumulatorVitals {id:?}: unsupported VitalType {other:?} (0xc2edd4)"
            ))
        }
    };
    let modification = match field(fields, "ModificationType").unwrap_or("Relative") {
        "Relative" => VitalModificationType::Relative,
        "PerUnit" => VitalModificationType::PerUnit,
        "PerUnitMaxVital" => VitalModificationType::PerUnitMaxVital,
        other => {
            return Err(format!(
                "CAccumulatorVitals {id:?}: unsupported ModificationType {other:?} (0xc2f27b)"
            ))
        }
    };
    let missing = bool_field(id, fields, "Missing", false)?;
    let clamp_fractional = bool_field(id, fields, "ClampToMaxVitalForFractionalDamage", false)?;
    let ratio = fixed_field(id, fields, "Ratio", 0)?;
    let unit = resolve_unit_source(fields, "UnitSource", host)?;

    let (current, mut max) = host.vital(unit, vital_type)?;
    if max < 0 {
        return Err(format!(
            "CAccumulatorVitals {id:?}: negative max vital {max} on unit {unit} (0xc2efad)"
        ));
    }
    if clamp_fractional {
        if let Some(clamp_max) = host.max_vital_for_fractional_damage(vital_type)? {
            if clamp_max > 0 && clamp_max <= max {
                max = clamp_max;
            }
        }
    }
    if max == 0 {
        // 0xc2f06f skips evaluation (status 1) before reaching 0xa85260 clamping.
        return Ok((base.rule, 0));
    }

    let raw_amount = if missing {
        max.wrapping_sub(current)
    } else {
        current
    };
    let amount = clamp_value(raw_amount, 0, max);

    let metric = match modification {
        VitalModificationType::Relative => ((i64::from(amount) << 12) / i64::from(max)) as i32,
        VitalModificationType::PerUnit => amount,
        VitalModificationType::PerUnitMaxVital => max,
    };
    let scaled = ((i64::from(metric) * i64::from(ratio)) >> 12) as i32;
    Ok((base.rule, clamp_value(scaled, base.min, base.max)))
}

/// `CAccumulatorTimed` (`EClassIdCAccumulator` 3, `0xb1c1e0` -> `0xc2e1f0`).
///
/// Computes elapsed game loops since either `TimestampBehavior` on `UnitSource`
/// (`GameClock.game_time - behavior.elapsed`, `0xc2e2e4`) or ancestor `SourceEffect` (`node + 0x178`,
/// `0xc2ea80`), converts `start_loop = (start_game_time as u32) << 4 >> 12` (`0xc2ecca`), divides
/// `current_loop - (start_loop + OffsetStartLoop)` by `StepLoops` (`0xc2ece3`), caps at `MaxStepCount`,
/// multiplies by `MultiplierPerStep` (`0xc2ed29`), and clamps via `0xa85260`.
/// C++ defaults (`0x364c40`): `OffsetStartLoop = 0` (`0x32fac0`), `StepLoops = 1` (`0x3669f0`),
/// `MultiplierPerStep = 0` (`0x330030`), `MaxStepCount = 0` (`0x32fac0`), `CritStep = 0` (`0x32fac0`),
/// `UnitSource = Caster` (`0x364660`).
fn evaluate_timed(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let base = parse_base_params(id, fields)?;
    let offset_start_loop = uint_field(id, fields, "OffsetStartLoop", 0)?;
    let step_loops = uint_field(id, fields, "StepLoops", 1)?;
    let multiplier = fixed_field(id, fields, "MultiplierPerStep", 0)?;
    let max_steps = uint_field(id, fields, "MaxStepCount", 0)?;
    let _crit_step = uint_field(id, fields, "CritStep", 0)?;

    let (game_time, current_loop) = host.game_time_and_loop()?;
    let start_game_time = match field(fields, "TimestampBehavior") {
        Some(behavior) => {
            let unit = resolve_unit_source(fields, "UnitSource", host)?;
            match host.behavior_timestamp_elapsed(unit, behavior)? {
                Some(elapsed) => game_time.wrapping_sub(elapsed),
                // 0xc2e2ec exits with status 1 (skipped / 0 contribution) when behavior is absent.
                None => return Ok((base.rule, 0)),
            }
        }
        None => match field(fields, "SourceEffect") {
            Some(effect_id) => match host.effect_start_game_time(effect_id)? {
                Some(start_time) => start_time,
                // 0xc2e970 exits with status 1 when SourceEffect is absent from effect history.
                None => return Ok((base.rule, 0)),
            },
            None => return Ok((base.rule, 0)),
        },
    };

    if step_loops == 0 {
        // 0xc2eab8 exits with status 1 ("StepLoops cannot equal 0") before reaching 0xa85260.
        return Ok((base.rule, 0));
    }

    let start_loop = ((start_game_time as u32) << 4) >> 12;
    let offset_loop = start_loop.wrapping_add(offset_start_loop);
    let steps = current_loop.wrapping_sub(offset_loop) / step_loops;
    Ok(scale_steps(steps, max_steps, multiplier, &base))
}

/// `CAccumulatorDistance` (`EClassIdCAccumulator` 4, `0xb1c180` -> `0xc2d150`).
///
/// Resolves `StartLocation` and `EndLocation` (`0x828a40` -> `0x63e130`), computes fixed-point Euclidean
/// distance via `0x30c1e0` (`engine_math::distance`), multiplies by `Scale`, and clamps via `0xa85260`.
/// C++ defaults (`0x364c40`): `Scale = 0` (`0x330030`), locations default to `CasterUnit` (`0x5f84d0`).
fn evaluate_distance(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let base = parse_base_params(id, fields)?;
    let scale = fixed_field(id, fields, "Scale", 0)?;
    let start = resolve_location(id, fields, "StartLocation", host)?;
    let end = resolve_location(id, fields, "EndLocation", host)?;

    let dx = end[0].wrapping_sub(start[0]);
    let dy = end[1].wrapping_sub(start[1]);
    let dist_sq = engine_math::mul(dx, dx).wrapping_add(engine_math::mul(dy, dy));
    let dist = engine_math::sqrt(dist_sq as u32) as i32;
    let raw = ((i64::from(scale) * i64::from(dist)) >> 12) as i32;
    Ok((base.rule, clamp_value(raw, base.min, base.max)))
}

/// `CAccumulatorDistanceUnitTraveled` (`EClassIdCAccumulator` 5, `0xb1c1b0` -> `0xc2d2b0` / `0xc2d30e`).
///
/// Computes fixed-point distance (`0x30c1e0` over `0xc3b350` squared distance) between `UnitSource` and
/// `TimestampBehavior`'s creation anchor (`+0xbc`, `+0xc0`) or fallback `Target` unit (`0xa23e80` unit 3).
/// When `dist <= OffsetStartDistance`, exits at `0xc2d87a` with 0 contribution before `0xa85260`; otherwise
/// computes `steps = (((dist - OffsetStartDistance) << 12) / StepDistance) as u32 >> 12` (`0xc2d87c..0xc2d890`),
/// caps at `MaxStepCount`, multiplies by `MultiplierPerStep`, and clamps via `0xa85260`.
/// C++ defaults (`0x364c40`): `OffsetStartDistance = 0` (`0x330030`), `StepDistance = 1.0` (`0x366930`),
/// `MultiplierPerStep = 0` (`0x330030`), `MaxStepCount = 0` (`0x32fac0`), `CritStep = 0` (`0x32fac0`),
/// `UnitSource = Caster` (`0x364660`).
fn evaluate_distance_unit_traveled(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let base = parse_base_params(id, fields)?;
    let offset = fixed_field(id, fields, "OffsetStartDistance", 0)?;
    let step_distance = fixed_field(id, fields, "StepDistance", 0x1000)?;
    let multiplier = fixed_field(id, fields, "MultiplierPerStep", 0)?;
    let max_steps = uint_field(id, fields, "MaxStepCount", 0)?;
    let _crit_step = uint_field(id, fields, "CritStep", 0)?;

    let Some(behavior) = field(fields, "TimestampBehavior") else {
        // 0xc2d2eb exits with status 1 ("InvalidBehavior") when TimestampBehavior is empty.
        return Ok((base.rule, 0));
    };
    let unit = resolve_unit_source(fields, "UnitSource", host)?;
    if step_distance <= 0 {
        // 0xc2d8fd exits with status 1 ("StepDistance cannot be <= 0").
        return Ok((base.rule, 0));
    }

    let unit_pos = host.unit_position(unit)?;
    let anchor_pos = match host.behavior_timestamp_anchor(unit, behavior)? {
        Some(pos) => pos,
        None => {
            // 0xc2d56e falls back to effect node unit 3 ("Target").
            let target = host.resolve_unit(Some("Target"), None, None)?;
            host.unit_position(target)?
        }
    };
    let dist_sq = engine_math::distance_squared(unit_pos[0], unit_pos[1], anchor_pos[0], anchor_pos[1]);
    let dist = engine_math::sqrt(dist_sq as u32) as i32;
    if dist <= offset {
        // 0xc2d87a exits with status 0 before 0xa85260 clamping.
        return Ok((base.rule, 0));
    }

    let steps = (((i64::from(dist.wrapping_sub(offset)) << 12) / i64::from(step_distance)) as u32) >> 12;
    Ok(scale_steps(steps, max_steps, multiplier, &base))
}

/// `CAccumulatorTrackedUnitCount` (`EClassIdCAccumulator` 6, `0xb1c240` -> `0xc307f0` -> `0xc30640`).
///
/// Counts units tracked by `TrackingBehavior` (`CBehaviorUnitTracker`, or its persistent shared list `0xb1fa20`)
/// on `TrackerUnit` matching `TrackedUnitFilters` (`0x640360`) and `TrackedUnitValidatorArray` (`0xc30410`),
/// computes `(Scale * (count << 12)) >> 12` (`0xc309ae`), and clamps via `0xa85260`.
/// C++ defaults (`0x364c40`): `Scale = 1.0` (`0x366a20`), `TrackerUnit = Caster` (`0x364660`).
fn evaluate_tracked_unit_count(
    id: &str,
    fields: &[&CatalogRecord],
    host: &impl AccumulatorHost,
) -> Result<(ApplicationRule, i32), String> {
    let base = parse_base_params(id, fields)?;
    let scale = fixed_field(id, fields, "Scale", 0x1000)?;
    let Some(behavior) = field(fields, "TrackingBehavior") else {
        // 0xc3085f exits with status 1 when TrackingBehavior is empty.
        return Ok((base.rule, 0));
    };
    let tracker_unit = resolve_unit_source(fields, "TrackerUnit", host)?;

    let filter_masks = match field(fields, "TrackedUnitFilters") {
        Some(raw) => host.parse_unit_filter(raw)?,
        None => [0, 0],
    };
    let validators: Vec<&str> = ScriptCatalog::array_slots(fields, "TrackedUnitValidatorArray")?
        .into_values()
        .filter_map(|node| node.attribute("value").filter(|v| !v.is_empty()))
        .collect();

    let tracked = host.tracked_units(tracker_unit, behavior)?;
    let count: i32 = if filter_masks == [0, 0] && validators.is_empty() {
        // 0xc30680..0xc3069f -> 0xb1fc20 returns raw list length without per-unit filtering.
        tracked.len() as i32
    } else {
        // 0xc30640 -> 0xc2ff30 -> 0xc30410 checks 0x640360 filter and TrackedUnitValidatorArray.
        let mut passed = 0i32;
        for unit in tracked {
            if !host.tracked_unit_passes_filter(tracker_unit, unit, filter_masks)? {
                continue;
            }
            if !validators.is_empty() && !host.validate_tracked_unit(tracker_unit, unit, &validators)? {
                continue;
            }
            passed = passed.wrapping_add(1);
        }
        passed
    };

    let raw = ((i64::from(scale) * i64::from(count.wrapping_shl(12))) >> 12) as i32;
    Ok((base.rule, clamp_value(raw, base.min, base.max)))
}

fn scale_steps(steps: u32, max_steps: u32, multiplier: i32, base: &BaseParams) -> (ApplicationRule, i32) {
    let capped = if max_steps != 0 && steps > max_steps {
        max_steps
    } else {
        steps
    };
    let raw = multiplier.wrapping_mul(capped as i32);
    (base.rule, clamp_value(raw, base.min, base.max))
}

fn resolve_location(
    id: &str,
    fields: &[&CatalogRecord],
    path: &str,
    host: &impl AccumulatorHost,
) -> Result<[i32; 2], String> {
    for sub in [
        "LineDashType",
        "MousePosPlayer.Effect",
        "MousePosPlayer.Value",
        "ProjectionSourceEffect",
        "ProjectionSourceValue",
        "ProjectionTargetEffect",
        "ProjectionTargetValue",
    ] {
        if let Some(val) = field(fields, &format!("{path}.{sub}")) {
            if sub == "LineDashType" && val == "0" {
                continue;
            }
            return Err(format!(
                "CAccumulatorDistance {id:?} {path}.{sub}: needs 0x828a40 location resolution"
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
        if fixed_field(id, fields, &format!("{path}.{sub}"), 0)? != 0 {
            return Err(format!(
                "CAccumulatorDistance {id:?} {path}.{sub}: needs 0x828a40 location projection"
            ));
        }
    }
    if fixed_field(id, fields, &format!("{path}.PostProjectionOffsetScale"), 0x1000)? != 0x1000 {
        return Err(format!(
            "CAccumulatorDistance {id:?} {path}.PostProjectionOffsetScale: needs 0x828a40 location projection"
        ));
    }

    let value = field(fields, path).or_else(|| field(fields, &format!("{path}.Value")));
    let effect = field(fields, &format!("{path}.Effect"));
    let history = field(fields, &format!("{path}.History"));
    host.resolve_location_point(value, effect, history)
}

fn parse_base_params(id: &str, fields: &[&CatalogRecord]) -> Result<BaseParams, String> {
    let min = fixed_field(id, fields, "MinAccumulation", i32::MIN)?;
    let max = fixed_field(id, fields, "MaxAccumulation", i32::MAX)?;
    let rule = match field(fields, "ApplicationRule").unwrap_or("Multiply") {
        "Multiply" => ApplicationRule::Multiply,
        "Add" => ApplicationRule::Add,
        other => {
            return Err(format!(
                "CAccumulator {id:?}: unsupported ApplicationRule {other:?} (0xa85272)"
            ))
        }
    };
    Ok(BaseParams { min, max, rule })
}

/// Engine `0xa85263..0xa8526e` clamp: returns `min` when `value < min`, `max` when `value > max`.
fn clamp_value(value: i32, min: i32, max: i32) -> i32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

fn resolve_unit_source(
    fields: &[&CatalogRecord],
    path: &str,
    host: &impl AccumulatorHost,
) -> Result<u32, String> {
    let value = field(fields, path).or_else(|| field(fields, &format!("{path}.Value")));
    let effect = field(fields, &format!("{path}.Effect"));
    let history = field(fields, &format!("{path}.History"));
    host.resolve_unit(value, effect, history)
}

fn field<'a>(layers: &[&'a CatalogRecord], path: &str) -> Option<&'a str> {
    layers
        .iter()
        .rev()
        .find_map(|record| script_field(record, path))
        .filter(|value| !value.is_empty())
}

fn fixed_field(
    id: &str,
    layers: &[&CatalogRecord],
    path: &str,
    default: i32,
) -> Result<i32, String> {
    match field(layers, path) {
        Some(value) => parse_fixed(value)
            .ok_or_else(|| format!("CAccumulator {id:?}: invalid {path} fixed value {value:?}")),
        None => Ok(default),
    }
}

fn uint_field(
    id: &str,
    layers: &[&CatalogRecord],
    path: &str,
    default: u32,
) -> Result<u32, String> {
    match field(layers, path) {
        Some(value) => value
            .parse::<u32>()
            .map_err(|_| format!("CAccumulator {id:?}: invalid {path} integer value {value:?}")),
        None => Ok(default),
    }
}

fn bool_field(
    id: &str,
    layers: &[&CatalogRecord],
    path: &str,
    default: bool,
) -> Result<bool, String> {
    match field(layers, path) {
        Some("0") => Ok(false),
        Some("1") => Ok(true),
        Some(other) => Err(format!(
            "CAccumulator {id:?}: invalid {path} boolean value {other:?}"
        )),
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::CatalogNode;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    const ONE: i32 = 0x1000;

    #[derive(Default)]
    struct FakeHost {
        units: BTreeMap<String, u32>,
        tokens: BTreeMap<(u32, String), i32>,
        vitals: BTreeMap<(u32, String), (i32, i32)>,
        fractional_clamp: BTreeMap<String, i32>,
        game_time: i32,
        game_loop: u32,
        timestamp_elapsed: BTreeMap<(u32, String), i32>,
        effect_start_times: BTreeMap<String, i32>,
        locations: BTreeMap<String, [i32; 2]>,
        positions: BTreeMap<u32, [i32; 2]>,
        timestamp_anchors: BTreeMap<(u32, String), [i32; 2]>,
        tracked: BTreeMap<(u32, String), Vec<u32>>,
        filter_bits: BTreeMap<String, u32>,
        unit_bits: BTreeMap<u32, u64>,
        passing_validators: BTreeMap<(u32, u32, String), bool>,
    }

    impl AccumulatorHost for FakeHost {
        fn resolve_unit(
            &self,
            value: Option<&str>,
            effect: Option<&str>,
            history: Option<&str>,
        ) -> Result<u32, String> {
            if effect.is_some() || history.is_some() {
                return Err("effect history unavailable in fake host".into());
            }
            let key = value.unwrap_or("Caster");
            self.units
                .get(key)
                .copied()
                .ok_or_else(|| format!("unknown unit {key:?}"))
        }

        fn token_count(&self, unit: u32, token: &str) -> Result<i32, String> {
            Ok(self.tokens.get(&(unit, token.to_owned())).copied().unwrap_or(0))
        }

        fn vital(&self, unit: u32, vital: &str) -> Result<(i32, i32), String> {
            self.vitals
                .get(&(unit, vital.to_owned()))
                .copied()
                .ok_or_else(|| format!("missing vital {vital:?} on unit {unit}"))
        }

        fn max_vital_for_fractional_damage(&self, vital: &str) -> Result<Option<i32>, String> {
            Ok(self.fractional_clamp.get(vital).copied())
        }

        fn game_time_and_loop(&self) -> Result<(i32, u32), String> {
            Ok((self.game_time, self.game_loop))
        }

        fn behavior_timestamp_elapsed(&self, unit: u32, behavior: &str) -> Result<Option<i32>, String> {
            Ok(self.timestamp_elapsed.get(&(unit, behavior.to_owned())).copied())
        }

        fn effect_start_game_time(&self, effect_id: &str) -> Result<Option<i32>, String> {
            Ok(self.effect_start_times.get(effect_id).copied())
        }

        fn resolve_location_point(
            &self,
            value: Option<&str>,
            effect: Option<&str>,
            history: Option<&str>,
        ) -> Result<[i32; 2], String> {
            if effect.is_some() || history.is_some() {
                return Err("effect history unavailable in fake host".into());
            }
            let key = value.unwrap_or("CasterUnit");
            self.locations
                .get(key)
                .copied()
                .ok_or_else(|| format!("unknown location {key:?}"))
        }

        fn unit_position(&self, unit: u32) -> Result<[i32; 2], String> {
            self.positions
                .get(&unit)
                .copied()
                .ok_or_else(|| format!("missing position for unit {unit}"))
        }

        fn behavior_timestamp_anchor(&self, unit: u32, behavior: &str) -> Result<Option<[i32; 2]>, String> {
            Ok(self.timestamp_anchors.get(&(unit, behavior.to_owned())).copied())
        }

        fn tracked_units(&self, tracker_unit: u32, behavior: &str) -> Result<Vec<u32>, String> {
            Ok(self
                .tracked
                .get(&(tracker_unit, behavior.to_owned()))
                .cloned()
                .unwrap_or_default())
        }

        fn parse_unit_filter(&self, filters: &str) -> Result<[u64; 2], String> {
            let (req, exc) = filters
                .split_once(';')
                .ok_or_else(|| format!("invalid filter {filters:?}"))?;
            let mut masks = [0u64; 2];
            for (slot, names) in [req, exc].into_iter().enumerate() {
                for name in names.split(',').filter(|n| !n.is_empty() && *n != "-") {
                    let bit = self
                        .filter_bits
                        .get(name)
                        .copied()
                        .ok_or_else(|| format!("unknown filter bit {name:?}"))?;
                    masks[slot] |= 1u64 << bit;
                }
            }
            Ok(masks)
        }

        fn tracked_unit_passes_filter(
            &self,
            _tracker_unit: u32,
            unit: u32,
            [required, excluded]: [u64; 2],
        ) -> Result<bool, String> {
            let Some(&bits) = self.unit_bits.get(&unit) else {
                return Ok(false);
            };
            Ok((bits & required) == required && (bits & excluded) == 0)
        }

        fn validate_tracked_unit(
            &self,
            tracker_unit: u32,
            unit: u32,
            validators: &[&str],
        ) -> Result<bool, String> {
            for &validator in validators {
                let passes = self
                    .passing_validators
                    .get(&(tracker_unit, unit, validator.to_owned()))
                    .copied()
                    .unwrap_or(false);
                if !passes {
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }

    fn make_record(class: &str, id: &str, entries: &[(&str, &str)]) -> CatalogRecord {
        let mut nodes = vec![CatalogNode {
            path: Arc::from(""),
            parent: None,
            attributes: Arc::from([]),
        }];
        for &(path, value) in entries {
            let (node_path, attr_name) = match path.rsplit_once('.') {
                Some((parent, attr)) if attr == "Value" || attr == "Effect" || attr == "History" => {
                    (parent, attr)
                }
                _ => (path, "value"),
            };
            nodes.push(CatalogNode {
                path: Arc::from(node_path),
                parent: Some(0),
                attributes: Arc::from([(Arc::from(attr_name), Arc::from(value))]),
            });
        }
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

    #[test]
    fn accumulator_token_scale_offset_and_clamp() {
        let mut host = FakeHost::default();
        host.units.insert("Caster".into(), 1);
        host.units.insert("Target".into(), 2);
        host.tokens.insert((1, "QuestStack".into()), 5 * ONE);
        host.tokens.insert((2, "NegativeStack".into()), -3 * ONE);

        // Scale * count + Offset = 4 * 5 + 2 = 22.0
        let rec = make_record(
            "CAccumulatorToken",
            "QuestDamage",
            &[("TokenId", "QuestStack"), ("Scale", "4"), ("Offset", "2")],
        );
        let (rule, val) = evaluate_rule("QuestDamage", &[&rec], &host).unwrap();
        assert_eq!(rule, ApplicationRule::Multiply);
        assert_eq!(val, 22 * ONE);
        assert_eq!(evaluate("QuestDamage", &[&rec], &host).unwrap(), 22 * ONE);

        // MaxAccumulation clamp (and 0 is NOT "no limit")
        let capped = make_record(
            "CAccumulatorToken",
            "Capped",
            &[
                ("TokenId", "QuestStack"),
                ("Scale", "4"),
                ("Offset", "2"),
                ("MaxAccumulation", "10"),
            ],
        );
        assert_eq!(evaluate("Capped", &[&capped], &host).unwrap(), 10 * ONE);

        let zero_max = make_record(
            "CAccumulatorToken",
            "ZeroMax",
            &[
                ("TokenId", "QuestStack"),
                ("Scale", "4"),
                ("MaxAccumulation", "0"),
            ],
        );
        assert_eq!(evaluate("ZeroMax", &[&zero_max], &host).unwrap(), 0);

        // Negative values are NOT clamped to 0 when MinAccumulation is omitted (defaults to i32::MIN).
        let neg = make_record(
            "CAccumulatorToken",
            "NegToken",
            &[
                ("UnitSource.Value", "Target"),
                ("TokenId", "NegativeStack"),
                ("Scale", "2"),
                ("Offset", "1"),
            ],
        );
        assert_eq!(evaluate("NegToken", &[&neg], &host).unwrap(), -5 * ONE);

        // Explicit MinAccumulation = 0 clamps negative value to 0.
        let zero_min = make_record(
            "CAccumulatorToken",
            "ZeroMin",
            &[
                ("UnitSource.Value", "Target"),
                ("TokenId", "NegativeStack"),
                ("Scale", "2"),
                ("MinAccumulation", "0"),
            ],
        );
        assert_eq!(evaluate("ZeroMin", &[&zero_min], &host).unwrap(), 0);

        // Missing token on unit yields 0 + Offset.
        let missing_tok = make_record(
            "CAccumulatorToken",
            "MissingTok",
            &[("TokenId", "NonExistent"), ("Scale", "3"), ("Offset", "1.5")],
        );
        assert_eq!(
            evaluate("MissingTok", &[&missing_tok], &host).unwrap(),
            ONE + ONE / 2
        );
    }

    #[test]
    fn accumulator_vitals_modes_and_clamp_to_max() {
        let mut host = FakeHost::default();
        host.units.insert("Caster".into(), 10);
        host.units.insert("Target".into(), 20);
        // Caster: 250 / 1000 Life -> 25% current, 75% missing.
        host.vitals.insert((10, "Life".into()), (250 * ONE, 1000 * ONE));
        // Target: 400 / 500 Shields, 0 / 0 Energy.
        host.vitals.insert((20, "Shields".into()), (400 * ONE, 500 * ONE));
        host.vitals.insert((20, "Energy".into()), (0, 0));
        host.fractional_clamp.insert("Life".into(), 400 * ONE);

        // Relative current (default VitalType = Life, default ModificationType = Relative, Missing = 0)
        // 250/1000 = 0.25 (1024), * Ratio 2 = 0.5 (2048).
        let rel = make_record("CAccumulatorVitals", "RelLife", &[("Ratio", "2")]);
        assert_eq!(evaluate("RelLife", &[&rel], &host).unwrap(), ONE / 2);

        // Relative missing: 750/1000 = 0.75 (3072), * Ratio 0.5 = 0.375 (1536).
        let rel_missing = make_record(
            "CAccumulatorVitals",
            "RelMissing",
            &[("Missing", "1"), ("Ratio", "0.5")],
        );
        assert_eq!(
            evaluate("RelMissing", &[&rel_missing], &host).unwrap(),
            3 * ONE / 8
        );

        // PerUnit on Target Shields with Min/Max clamp: 400 * 0.25 = 100, clamped to Max 80.
        let per_unit = make_record(
            "CAccumulatorVitals",
            "PerUnitShield",
            &[
                ("UnitSource.Value", "Target"),
                ("VitalType", "Shields"),
                ("ModificationType", "PerUnit"),
                ("Ratio", "0.25"),
                ("MaxAccumulation", "80"),
            ],
        );
        assert_eq!(evaluate("PerUnitShield", &[&per_unit], &host).unwrap(), 80 * ONE);

        // PerUnitMaxVital: max 500 * Ratio 0.1 = 50.
        let per_max = make_record(
            "CAccumulatorVitals",
            "PerMaxShield",
            &[
                ("UnitSource.Value", "Target"),
                ("VitalType", "Shields"),
                ("ModificationType", "PerUnitMaxVital"),
                ("Ratio", "0.1"),
            ],
        );
        // parse_fixed("0.1") = round(4096 * 0.1) = 410; (500 * 4096 * 410) >> 12 = 500 * 410 = 205000.
        assert_eq!(
            evaluate("PerMaxShield", &[&per_max], &host).unwrap(),
            500 * parse_fixed("0.1").unwrap()
        );

        // ClampToMaxVitalForFractionalDamage clamps max Life 1000 -> 400 before Missing (400 - 250 = 150).
        let clamped_missing = make_record(
            "CAccumulatorVitals",
            "ClampedMissing",
            &[
                ("Missing", "1"),
                ("ModificationType", "PerUnit"),
                ("ClampToMaxVitalForFractionalDamage", "1"),
                ("Ratio", "1"),
            ],
        );
        assert_eq!(
            evaluate("ClampedMissing", &[&clamped_missing], &host).unwrap(),
            150 * ONE
        );

        // max == 0 skips evaluation (returns 0 even with MinAccumulation = 5).
        let zero_energy = make_record(
            "CAccumulatorVitals",
            "ZeroEnergy",
            &[
                ("UnitSource.Value", "Target"),
                ("VitalType", "Energy"),
                ("Ratio", "1"),
                ("MinAccumulation", "5"),
            ],
        );
        assert_eq!(evaluate("ZeroEnergy", &[&zero_energy], &host).unwrap(), 0);
    }

    #[test]
    fn accumulator_application_rules_and_array_apply() {
        let mut host = FakeHost::default();
        host.units.insert("Caster".into(), 1);
        host.tokens.insert((1, "Stacks".into()), 3 * ONE);

        // Default ApplicationRule is Multiply (0x5fff90); +0.5x multiplier (0.5 * 3 = 1.5).
        let mult = make_record(
            "CAccumulatorToken",
            "MultBonus",
            &[("TokenId", "Stacks"), ("Scale", "0.5")],
        );
        // Explicit Add rule: +2.0 flat per stack = +6.0.
        let add = make_record(
            "CAccumulatorToken",
            "AddBonus",
            &[
                ("TokenId", "Stacks"),
                ("Scale", "2"),
                ("ApplicationRule", "Add"),
            ],
        );
        assert_eq!(
            evaluate_rule("MultBonus", &[&mult], &host).unwrap(),
            (ApplicationRule::Multiply, ONE + ONE / 2)
        );
        assert_eq!(
            evaluate_rule("AddBonus", &[&add], &host).unwrap(),
            (ApplicationRule::Add, 6 * ONE)
        );

        // Base 10.0 * (1.0 + 1.5) + 6.0 = 25.0 + 6.0 = 31.0.
        let total = apply(
            10 * ONE,
            &[("MultBonus", &[&mult]), ("AddBonus", &[&add])],
            &host,
        )
        .unwrap();
        assert_eq!(total, 31 * ONE);

        // Unknown ApplicationRule fails closed.
        let unknown_rule = make_record(
            "CAccumulatorToken",
            "BadRule",
            &[("TokenId", "Stacks"), ("ApplicationRule", "Unknown")],
        );
        assert!(evaluate("BadRule", &[&unknown_rule], &host)
            .unwrap_err()
            .contains("0xa85272"));
    }

    #[test]
    fn accumulator_timed_behavior_source_effect_and_steps() {
        let mut host = FakeHost::default();
        host.units.insert("Caster".into(), 1);
        host.units.insert("Target".into(), 2);
        // Loop 100 -> game_time = 100 * 256 = 25600.
        host.game_loop = 100;
        host.game_time = 100 * 0x100;
        // 30 loops elapsed on Target behavior (30 * 256 = 7680).
        host.timestamp_elapsed.insert((2, "Timer".into()), 30 * 0x100);
        // SourceEffect started at loop 60 (60 * 256 = 15360) -> 40 loops elapsed.
        host.effect_start_times.insert("CastEffect".into(), 60 * 0x100);

        // Behavior branch: 30 loops - OffsetStartLoop 6 = 24 loops / StepLoops 5 = 4 steps * 0.25 = 1.0.
        let beh = make_record(
            "CAccumulatorTimed",
            "TimedBehavior",
            &[
                ("UnitSource.Value", "Target"),
                ("TimestampBehavior", "Timer"),
                ("OffsetStartLoop", "6"),
                ("StepLoops", "5"),
                ("MultiplierPerStep", "0.25"),
            ],
        );
        assert_eq!(evaluate("TimedBehavior", &[&beh], &host).unwrap(), ONE);

        // MaxStepCount = 3 caps 4 -> 3 steps * 0.25 = 0.75.
        let capped = make_record(
            "CAccumulatorTimed",
            "TimedCapped",
            &[
                ("UnitSource.Value", "Target"),
                ("TimestampBehavior", "Timer"),
                ("OffsetStartLoop", "6"),
                ("StepLoops", "5"),
                ("MultiplierPerStep", "0.25"),
                ("MaxStepCount", "3"),
            ],
        );
        assert_eq!(evaluate("TimedCapped", &[&capped], &host).unwrap(), 3 * ONE / 4);

        // SourceEffect branch with default StepLoops = 1: 40 loops * 0.1 = 40 * 410 = 16400.
        let eff = make_record(
            "CAccumulatorTimed",
            "TimedEffect",
            &[("SourceEffect", "CastEffect"), ("MultiplierPerStep", "0.1")],
        );
        assert_eq!(
            evaluate("TimedEffect", &[&eff], &host).unwrap(),
            40 * parse_fixed("0.1").unwrap()
        );

        // StepLoops = 0 skips with 0 even when MinAccumulation = 5.
        let zero_step = make_record(
            "CAccumulatorTimed",
            "ZeroStep",
            &[
                ("SourceEffect", "CastEffect"),
                ("StepLoops", "0"),
                ("MinAccumulation", "5"),
            ],
        );
        assert_eq!(evaluate("ZeroStep", &[&zero_step], &host).unwrap(), 0);
    }

    #[test]
    fn accumulator_distance_point_resolution_and_scale() {
        let mut host = FakeHost::default();
        host.locations.insert("CasterUnit".into(), [0, 0]);
        host.locations.insert("TargetPoint".into(), [3 * ONE, 4 * ONE]);

        // 3-4-5 triangle: distance = 5.0, * Scale 0.5 = 2.5.
        let rec = make_record(
            "CAccumulatorDistance",
            "DistBonus",
            &[("EndLocation.Value", "TargetPoint"), ("Scale", "0.5")],
        );
        assert_eq!(evaluate("DistBonus", &[&rec], &host).unwrap(), 2 * ONE + ONE / 2);

        // Projection fields fail closed.
        let mut proj = make_record("CAccumulatorDistance", "ProjDist", &[("Scale", "1")]);
        let mut nodes = proj.nodes.to_vec();
        nodes.push(CatalogNode {
            path: Arc::from("StartLocation"),
            parent: Some(0),
            attributes: Arc::from([(Arc::from("ProjectionMultiplier"), Arc::from("1"))]),
        });
        proj.nodes = Arc::from(nodes);
        assert!(evaluate("ProjDist", &[&proj], &host)
            .unwrap_err()
            .contains("0x828a40"));
    }

    #[test]
    fn accumulator_distance_unit_traveled_anchor_threshold_and_fallback() {
        let mut host = FakeHost::default();
        host.units.insert("Caster".into(), 1);
        host.units.insert("Target".into(), 2);
        host.positions.insert(1, [6 * ONE, 8 * ONE]);
        host.positions.insert(2, [3 * ONE, 4 * ONE]);
        host.timestamp_anchors.insert((1, "MoveTrack".into()), [0, 0]);

        // Anchor (0,0) -> (6,8) = 10.0; - OffsetStartDistance 2.5 = 7.5; / StepDistance 2.5 = 3 steps * 0.5 = 1.5.
        let rec = make_record(
            "CAccumulatorDistanceUnitTraveled",
            "TravelBonus",
            &[
                ("TimestampBehavior", "MoveTrack"),
                ("OffsetStartDistance", "2.5"),
                ("StepDistance", "2.5"),
                ("MultiplierPerStep", "0.5"),
            ],
        );
        assert_eq!(evaluate("TravelBonus", &[&rec], &host).unwrap(), ONE + ONE / 2);

        // Fallback to Target when TimestampBehavior is absent on Caster: |(6,8)-(3,4)| = 5.0; / default StepDistance 1.0 = 5 steps.
        let fallback = make_record(
            "CAccumulatorDistanceUnitTraveled",
            "TravelFallback",
            &[
                ("TimestampBehavior", "MissingTrack"),
                ("MultiplierPerStep", "2"),
                ("MaxStepCount", "4"),
            ],
        );
        assert_eq!(evaluate("TravelFallback", &[&fallback], &host).unwrap(), 8 * ONE);

        // dist <= OffsetStartDistance skips with 0 even when MinAccumulation = 3.
        let under = make_record(
            "CAccumulatorDistanceUnitTraveled",
            "UnderOffset",
            &[
                ("TimestampBehavior", "MoveTrack"),
                ("OffsetStartDistance", "10"),
                ("MultiplierPerStep", "2"),
                ("MinAccumulation", "3"),
            ],
        );
        assert_eq!(evaluate("UnderOffset", &[&under], &host).unwrap(), 0);
    }

    #[test]
    fn accumulator_tracked_unit_count_filters_validators_and_default_scale() {
        let mut host = FakeHost::default();
        host.units.insert("Caster".into(), 10);
        host.filter_bits.insert("Heroic".into(), 5);
        host.filter_bits.insert("Dead".into(), 6);
        host.unit_bits.insert(101, 1 << 5); // Heroic, alive
        host.unit_bits.insert(102, (1 << 5) | (1 << 6)); // Heroic, Dead
        host.unit_bits.insert(103, 1 << 5); // Heroic, alive
        host.unit_bits.insert(104, 0); // Not Heroic
        host.passing_validators.insert((10, 101, "HasMark".into()), true);
        host.passing_validators.insert((10, 102, "HasMark".into()), true);
        host.passing_validators.insert((10, 103, "HasMark".into()), false);
        host.tracked.insert((10, "Tracker".into()), vec![101, 102, 103, 104]);

        // Unfiltered uses raw list length (4) * default Scale 1.0 (0x366a20) = 4.0.
        let raw = make_record(
            "CAccumulatorTrackedUnitCount",
            "RawCount",
            &[("TrackingBehavior", "Tracker")],
        );
        assert_eq!(evaluate("RawCount", &[&raw], &host).unwrap(), 4 * ONE);

        // Filtered (Heroic;!Dead) + Validator (HasMark): only unit 101 passes -> 1 * Scale 3 = 3.0.
        let mut filtered = make_record(
            "CAccumulatorTrackedUnitCount",
            "FilteredCount",
            &[
                ("TrackingBehavior", "Tracker"),
                ("TrackedUnitFilters", "Heroic;Dead"),
                ("Scale", "3"),
            ],
        );
        let mut nodes = filtered.nodes.to_vec();
        nodes.push(CatalogNode {
            path: Arc::from("TrackedUnitValidatorArray"),
            parent: Some(0),
            attributes: Arc::from([(Arc::from("value"), Arc::from("HasMark"))]),
        });
        filtered.nodes = Arc::from(nodes);
        assert_eq!(evaluate("FilteredCount", &[&filtered], &host).unwrap(), 3 * ONE);
    }

    #[test]
    fn accumulator_unported_classes_fail_closed() {
        let host = FakeHost::default();
        for (class, expected_rva) in [
            ("CAccumulator", "0x36d2648"),
            ("CAccumulatorCustom", "0xa85410"),
        ] {
            let rec = make_record(class, "TestId", &[]);
            let err = evaluate("TestId", &[&rec], &host).unwrap_err();
            assert!(
                err.contains(class) && err.contains(expected_rva),
                "unexpected error for {class}: {err}"
            );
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
