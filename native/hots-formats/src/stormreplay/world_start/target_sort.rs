//! `CTargetSort` catalog evaluation and target sorting (`0xb9f3e0` -> `0x36d2598`).
//!
//! Engine RVAs (Base98785, image base `0x7ff6f08f0000`):
//! - `0xb9f3e0`: `STargetSorts` driver: clamps `target_count` from `RequestPercentage * n >> 12` (`+0x1c`)
//!   or `RequestCount` (`+0x18`), builds `0x18`-byte `{u64 unit, i32 key, i32 group, u32 orig_idx}` records,
//!   loops `SortArray`: skips missing entries (`0x5f1dd0`), reads `EClassIdCTargetSort` (`0x5e56f0`),
//!   dispatches `0xb1b010` (`0x36d2598[class]`), sorts via `0x2e0630` with comparator `0x26ed5f0` (`0xba18f0`),
//!   re-groups equal `(group, key)` pairs with early-out when no ties remain (or top `target_count` groups
//!   are tie-free), permutes `units` back by `orig_idx`, and returns the group-0 tie count.
//! - `0x2e0630`: unstable in-place quicksort (pivot at `count >> 1`, selection sort for `count <= 8`)
//!   using `0xba18f0` (`(a.group - b.group)` then `(a.key - b.key)`).
//! - `0x36d2598` dispatch table (`0xb1b020 + 0xc0 * k` wrappers -> real sorters, `EClassIdCTargetSort` `0x26e0aa8..`):
//!   - `0` `CTargetSort` (abstract): null
//!   - `1` `CTargetSortAlliance`: `0xc2af00`
//!   - `2` `CTargetSortAngle`: `0xc2b060` (unported)
//!   - `3` `CTargetSortBehaviorCount`: `0xc2b5d0`
//!   - `4` `CTargetSortBehaviorDuration`: `0xc2b760` (unported)
//!   - `5` `CTargetSortChargeCount`: `0xc2b8d0` (unported)
//!   - `6` `CTargetSortChargeRegen`: `0xc2baa0` (unported)
//!   - `7` `CTargetSortCooldown`: `0xc2bd10` (unported)
//!   - `8` `CTargetSortDistance`: `0xc2bf30`
//!   - `9` `CTargetSortField`: `0xc2c610`
//!   - `10` `CTargetSortInterruptible`: `0xc2c8a0`
//!   - `11` `CTargetSortMarker`: `0xc2ca60`
//!   - `12` `CTargetSortPriority`: `0xc2cb50` (unported)
//!   - `13` `CTargetSortRandom`: `0xc2cc60` (RNG stream `7` via `0xb61e60(7)` -> `0x1f1cf40`)
//!   - `14` `CTargetSortVeterancy`: `0xc2ccc0` (unported)
//!   - `15` `CTargetSortVital`: `0xc2cea0`
//!   - `16` `CTargetSortVitalFraction`: `0xc2cf90`
//! - `0x57b300..0x57be00`: catalog schema registration (`UseRadius` `0x57b375`, `Field`/`Value` `0x57b4e0`,
//!   `Vital`/`Value` `0x57ba62`, etc.).

// Allowed until wired into replay_effects.rs / effect_persistent.rs.
#![allow(dead_code)]

use super::script_field;
use crate::stormmap::CatalogRecord;
use hots_replay_core::{catalog_value::parse_fixed, engine_math};

/// `EUnitVital` (`0x2b9f7d8`, `0xc2cea0` / `0xc2cf90`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum UnitVital {
    Life,
    Shields,
    Energy,
}

/// Parsed `SEffectWhichUnit` (`0x5f8540`, `core.stormmod` `CTargetSort` default `"Unknown"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WhichUnitSpec {
    pub value: Option<String>,
    pub effect: Option<String>,
    pub history: Option<String>,
}

/// Parsed `SEffectWhichLocation` (`0x5f84d0`, `0x828a40`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WhichLocationSpec {
    pub value: Option<String>,
    pub effect: Option<String>,
    pub history: Option<String>,
}

/// Parsed `CTargetSort` catalog entry (`0xb9f3e0` -> `0x36d2598`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SortSpec {
    pub id: String,
    which_unit: WhichUnitSpec,
    descending: bool,
    kind: SortKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SortKind {
    Alliance {
        alliance: u8,
        with_player_value: Option<String>,
        with_player_effect: Option<String>,
    },
    BehaviorCount {
        behavior: Option<String>,
        value: i32,
    },
    Distance {
        location: WhichLocationSpec,
        use_radius: bool,
    },
    Field {
        field: String,
        value: String,
    },
    Interruptible {
        value: bool,
    },
    Marker {
        value: i32,
    },
    Random,
    Vital {
        vital: UnitVital,
        value: i32,
    },
    VitalFraction {
        vital: UnitVital,
        value: i32,
    },
    Unsupported {
        class: String,
        rva: &'static str,
    },
}

/// Host state required by `CTargetSort` evaluators (`0xb9f3e0`).
pub(super) trait TargetSortHost {
    /// Resolve `SEffectWhichUnit` (`0x828fd0` -> `0xa23e80`) to a unit tag, or `Ok(None)` when `"Unknown"`
    /// or missing (`0xc2bf30`, `0xc2c610`, etc. fall back to `0` or the entry's `Value`).
    fn try_resolve_unit(
        &self,
        value: Option<&str>,
        effect: Option<&str>,
        history: Option<&str>,
    ) -> Result<Option<u32>, String>;

    /// Resolve `SEffectWhichLocation` (`0x828a40` -> `0x63e130`) to a 2D point `[x, y]` in 20.12 fixed point.
    fn resolve_location_point(
        &self,
        value: Option<&str>,
        effect: Option<&str>,
        history: Option<&str>,
    ) -> Result<[i32; 2], String>;

    /// Query `unit` 2D position `[x, y]` in 20.12 fixed point (`unit + 0x60` decoded via `0x3156a0..0x3160e0`).
    fn unit_position(&self, unit: u32) -> Result<[i32; 2], String>;

    /// Query `unit` radius in 20.12 fixed point (`record + 0xf0` alive / `record + 0xf4` dead, `0xc2bf30`).
    fn unit_radius(&self, unit: u32) -> Result<i32, String>;

    /// Compare a unit's `CUnit` catalog field `field` against `value` (`0x63bae0` -> `vt+0x70`,
    /// returning `actual - expected` as `i32`, `0` when equal or missing).
    fn unit_catalog_field_diff(&self, unit: u32, field: &str, value: &str) -> Result<i32, String>;

    /// Query behavior count on `unit`: total active behaviors (`0xa574b0`) when `behavior` is `None`,
    /// or matching `behavior` stack/instance count (`0xa59f00`) when `Some`.
    fn behavior_count(&self, unit: u32, behavior: Option<&str>) -> Result<i32, String>;

    /// Draw the next `u32` from synchronized RNG stream `7` (`0xb61e60(7)` -> `0x1f1cf40`, `0xc2cc60`).
    fn next_random_stream_7(&self) -> Result<u32, String>;

    /// Query `unit` vital in 20.12 fixed point (`0xaac060`: `Life`, `Shields`, `Energy`).
    fn vital_current(&self, unit: u32, vital: UnitVital) -> Result<i32, String>;

    /// Query `unit` vital fraction in 20.12 fixed point `0..=0x1000` (`0xaac150`; `0x1000` when max is `0`).
    fn vital_fraction(&self, unit: u32, vital: UnitVital) -> Result<i32, String>;

    /// Query summed marker count on `unit` matching the current effect's marker (`0x996240`, `effect + 0x248`).
    fn effect_marker_count(&self, unit: u32) -> Result<i32, String>;

    /// Resolve `SEffectWhichPlayer` (`0x61e490`, default `"Origin"` when omitted) to player index `0..=16`.
    fn resolve_player(&self, value: Option<&str>, effect: Option<&str>) -> Result<u8, String>;

    /// Query `unit` owner player index `0..=15` (`unit + 0x44`, `0xc2af00`).
    fn unit_owner(&self, unit: u32) -> Result<u8, String>;

    /// Query alliance bit (`0x35a1c50 + (kind * 16 + owner) * 4`, `0xc2af00`) whether `owner` has `kind`
    /// (`EAllianceId` `0..=8`) toward `with_player`.
    fn player_has_alliance(&self, owner: u8, with_player: u8, kind: u8) -> Result<bool, String>;

    /// Query whether `unit` is interruptible (`0xc2c9f0`, `0xc2c8a0`).
    fn unit_is_interruptible(&self, unit: u32) -> Result<bool, String>;
}

#[derive(Clone, Copy)]
struct SortRecord {
    unit_slot: usize,
    key: i32,
    group: i32,
    orig_idx: usize,
}

/// Parse one `CTargetSort` catalog entry from its resolved record layers (`0x57b300..0x57be00`).
pub(super) fn parse_sort_spec(id: &str, fields: &[&CatalogRecord]) -> Result<SortSpec, String> {
    let class = fields
        .last()
        .map(|record| record.class.as_ref())
        .ok_or_else(|| format!("CTargetSort {id:?}: missing catalog record layers"))?;

    let which_unit = WhichUnitSpec {
        value: field(fields, "WhichUnit")
            .or_else(|| field(fields, "WhichUnit.Value"))
            .map(str::to_owned),
        effect: field(fields, "WhichUnit.Effect").map(str::to_owned),
        history: field(fields, "WhichUnit.History").map(str::to_owned),
    };
    let descending = bool_field(id, fields, "Descending", false)?;

    let kind = match class {
        "CTargetSortAlliance" => SortKind::Alliance {
            alliance: parse_alliance_id(id, field(fields, "Alliance").unwrap_or("Passive"))?,
            with_player_value: field(fields, "WithPlayer")
                .or_else(|| field(fields, "WithPlayer.Value"))
                .map(str::to_owned),
            with_player_effect: field(fields, "WithPlayer.Effect").map(str::to_owned),
        },
        "CTargetSortBehaviorCount" => SortKind::BehaviorCount {
            behavior: field(fields, "Behavior").map(str::to_owned),
            value: int_field(id, fields, "Value", 0)?,
        },
        "CTargetSortDistance" => SortKind::Distance {
            location: parse_which_location(id, fields, "WhichLocation")?,
            use_radius: bool_field(id, fields, "UseRadius", false)?,
        },
        "CTargetSortField" => SortKind::Field {
            field: field(fields, "Field").unwrap_or("").to_owned(),
            value: field(fields, "Value").unwrap_or("").to_owned(),
        },
        "CTargetSortInterruptible" => SortKind::Interruptible {
            value: bool_field(id, fields, "Value", false)?,
        },
        "CTargetSortMarker" => SortKind::Marker {
            value: int_field(id, fields, "Value", 0)?,
        },
        "CTargetSortRandom" => SortKind::Random,
        "CTargetSortVital" => SortKind::Vital {
            vital: parse_vital(id, field(fields, "Vital").unwrap_or("Life"))?,
            value: fixed_field(id, fields, "Value", 0)?,
        },
        "CTargetSortVitalFraction" => SortKind::VitalFraction {
            vital: parse_vital(id, field(fields, "Vital").unwrap_or("Life"))?,
            value: fixed_field(id, fields, "Value", 0)?,
        },
        "CTargetSort" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0x36d2598",
        },
        "CTargetSortAngle" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2b060",
        },
        "CTargetSortBehaviorDuration" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2b760",
        },
        "CTargetSortChargeCount" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2b8d0",
        },
        "CTargetSortChargeRegen" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2baa0",
        },
        "CTargetSortCooldown" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2bd10",
        },
        "CTargetSortPriority" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2cb50",
        },
        "CTargetSortVeterancy" => SortKind::Unsupported {
            class: class.to_owned(),
            rva: "0xc2ccc0",
        },
        other => SortKind::Unsupported {
            class: other.to_owned(),
            rva: "0xb1b010",
        },
    };

    Ok(SortSpec {
        id: id.to_owned(),
        which_unit,
        descending,
        kind,
    })
}

/// Sort `units` in place using `sorts` (`0xb9f3e0` with `RequestCount = 0`, `RequestPercentage = 0`).
pub(super) fn sort_targets(
    sorts: &[SortSpec],
    units: &mut Vec<u32>,
    host: &impl TargetSortHost,
) -> Result<(), String> {
    sort_targets_with_request(sorts, 0, 0, units, host).map(|_| ())
}

/// Full `0xb9f3e0` entry point including `RequestCount` (`param_1[6]`), `RequestPercentage` (`param_1[7]`),
/// and returning the leading group-0 tie count (`uVar21`).
pub(super) fn sort_targets_with_request(
    sorts: &[SortSpec],
    request_count: u32,
    request_percentage: i32,
    units: &mut Vec<u32>,
    host: &impl TargetSortHost,
) -> Result<usize, String> {
    let n = units.len();
    if sorts.is_empty() || n <= 1 {
        return Ok(n);
    }

    // 0xb9f43f..0xb9f45e: target_count = (RequestPercentage * n) >> 12, fallback RequestCount, clamped to n.
    let pct_count = ((request_percentage.wrapping_mul(n as i32)) as u32) >> 12;
    let mut target_count = if pct_count != 0 {
        pct_count as usize
    } else {
        request_count as usize
    };
    if target_count == 0 || target_count > n {
        target_count = n;
    }

    let mut records: Vec<SortRecord> = (0..n)
        .map(|idx| SortRecord {
            unit_slot: idx,
            key: 0,
            group: 0,
            orig_idx: idx,
        })
        .collect();

    for spec in sorts {
        evaluate_sort(spec, units, &mut records, host)?;
        engine_sort(&mut records);

        // 0xb9f5eb..0xb9f663: re-assign group ids and stop early when ties are resolved.
        let mut has_ties = false;
        let mut next_group = 0i32;
        let mut i = 0usize;
        while i < n {
            let prev_group = records[i].group;
            records[i].group = next_group;
            let tied_with_next = i + 1 < n
                && records[i + 1].group == prev_group
                && records[i + 1].key == records[i].key;
            if tied_with_next {
                has_ties = true;
            } else {
                next_group += 1;
                if (next_group as usize) >= target_count && !has_ties {
                    break;
                }
            }
            i += 1;
        }
        if !has_ties {
            break;
        }
    }

    // 0xb9f690..0xb9f6fe: reorder `units` in place by `records[i].orig_idx`.
    let original = units.clone();
    for (dst, rec) in records.iter().enumerate() {
        units[dst] = original[rec.orig_idx];
    }

    // 0xb9f710..0xb9f751: return count of elements tied in group 0.
    let mut group0_count = 1usize;
    while group0_count < n && records[group0_count].group == records[group0_count - 1].group {
        group0_count += 1;
    }
    Ok(group0_count)
}

/// Engine `0x2e0630` unstable in-place quicksort / selection sort with comparator `0xba18f0` (`0x26ed5f0`).
fn engine_sort(slice: &mut [SortRecord]) {
    if slice.len() < 2 {
        return;
    }
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut lo = 0usize;
    let mut hi = slice.len() - 1;

    loop {
        let count = hi - lo + 1;
        if count <= 8 {
            // 0x2e06b5..0x2e076d: selection sort picking maximum element into `hi`.
            while hi > lo {
                let mut best = lo;
                let mut j = lo + 1;
                while j <= hi {
                    if cmp_record(&slice[j], &slice[best]) > 0 {
                        best = j;
                    }
                    j += 1;
                }
                slice.swap(best, hi);
                hi -= 1;
            }
        } else {
            // 0x2e079c..0x2e09ed: Hoare-style quicksort with midpoint pivot moved to `lo`.
            let mid = lo + (count >> 1);
            slice.swap(lo, mid);
            let mut i = lo;
            let mut j = hi + 1;
            loop {
                loop {
                    i += 1;
                    if i > hi || cmp_record(&slice[i], &slice[lo]) > 0 {
                        break;
                    }
                }
                loop {
                    j -= 1;
                    if j <= lo || cmp_record(&slice[j], &slice[lo]) < 0 {
                        break;
                    }
                }
                if j < i {
                    break;
                }
                slice.swap(i, j);
            }
            slice.swap(lo, j);

            let left_len = j - lo;
            let right_len = hi - i;
            if left_len > right_len {
                if lo + 1 < j {
                    stack.push((lo, j - 1));
                }
                if i < hi {
                    lo = i;
                    continue;
                }
            } else {
                if i < hi {
                    stack.push((i, hi));
                }
                if lo + 1 < j {
                    hi = j - 1;
                    continue;
                }
            }
        }

        match stack.pop() {
            Some((next_lo, next_hi)) => {
                lo = next_lo;
                hi = next_hi;
            }
            None => break,
        }
    }
}

/// Comparator `0xba18f0` (vtable `0x26ed5f0 + 8`): compares `(a.group - b.group)`, then `(a.key - b.key)`.
fn cmp_record(a: &SortRecord, b: &SortRecord) -> i32 {
    let g = a.group.wrapping_sub(b.group);
    if g != 0 {
        g
    } else {
        a.key.wrapping_sub(b.key)
    }
}

fn evaluate_sort(
    spec: &SortSpec,
    units: &[u32],
    records: &mut [SortRecord],
    host: &impl TargetSortHost,
) -> Result<(), String> {
    let resolve_ref = || {
        host.try_resolve_unit(
            spec.which_unit.value.as_deref(),
            spec.which_unit.effect.as_deref(),
            spec.which_unit.history.as_deref(),
        )
    };
    let finish = |key: i32| if spec.descending { key.wrapping_neg() } else { key };

    match &spec.kind {
        SortKind::Alliance {
            alliance,
            with_player_value,
            with_player_effect,
        } => {
            let with_player = host.resolve_player(
                with_player_value.as_deref(),
                with_player_effect.as_deref(),
            )?;
            if with_player == 0x10 {
                return Ok(());
            }
            let score = |unit: u32| -> Result<i32, String> {
                let owner = host.unit_owner(unit)?;
                if owner == with_player {
                    Ok(0)
                } else if host.player_has_alliance(owner, with_player, *alliance)? {
                    Ok(1)
                } else {
                    Ok(2)
                }
            };
            let ref_score = match resolve_ref()? {
                Some(r) => score(r)?,
                None => 0,
            };
            for rec in records {
                let cand = score(units[rec.unit_slot])?;
                rec.key = finish(cand.wrapping_sub(ref_score));
            }
            Ok(())
        }
        SortKind::BehaviorCount { behavior, value } => {
            let ref_val = match resolve_ref()? {
                Some(r) => host.behavior_count(r, behavior.as_deref())?.wrapping_shl(12),
                None => value.wrapping_shl(12),
            };
            for rec in records {
                let cand = host
                    .behavior_count(units[rec.unit_slot], behavior.as_deref())?
                    .wrapping_shl(12);
                rec.key = finish(abs_diff(cand, ref_val));
            }
            Ok(())
        }
        SortKind::Distance {
            location,
            use_radius,
        } => {
            let loc = host.resolve_location_point(
                location.value.as_deref(),
                location.effect.as_deref(),
                location.history.as_deref(),
            )?;
            let dist_for = |unit: u32| -> Result<i32, String> {
                let pos = host.unit_position(unit)?;
                let dx = loc[0].wrapping_sub(pos[0]);
                let dy = loc[1].wrapping_sub(pos[1]);
                let d2 = engine_math::mul(dx, dx).wrapping_add(engine_math::mul(dy, dy));
                let dist = engine_math::sqrt(d2 as u32) as i32;
                let radius = if *use_radius {
                    host.unit_radius(unit)?
                } else {
                    0
                };
                Ok(dist.wrapping_sub(radius))
            };
            let ref_dist = match resolve_ref()? {
                Some(r) => dist_for(r)?,
                None => 0,
            };
            for rec in records {
                let cand = dist_for(units[rec.unit_slot])?;
                rec.key = finish(cand.wrapping_sub(ref_dist));
            }
            Ok(())
        }
        SortKind::Field { field, value } => {
            let ref_val = match resolve_ref()? {
                Some(r) => host.unit_catalog_field_diff(r, field, value)?,
                None => 0,
            };
            for rec in records {
                let cand = host.unit_catalog_field_diff(units[rec.unit_slot], field, value)?;
                rec.key = finish(abs_diff(cand, ref_val));
            }
            Ok(())
        }
        SortKind::Interruptible { value } => {
            let ref_val = match resolve_ref()? {
                Some(r) => i32::from(host.unit_is_interruptible(r)?),
                None => i32::from(*value),
            };
            for rec in records {
                let cand = i32::from(host.unit_is_interruptible(units[rec.unit_slot])?);
                rec.key = finish(abs_diff(cand, ref_val));
            }
            Ok(())
        }
        SortKind::Marker { value } => {
            let ref_val = match resolve_ref()? {
                Some(r) => host.effect_marker_count(r)?,
                None => *value,
            };
            for rec in records {
                let cand = host.effect_marker_count(units[rec.unit_slot])?;
                rec.key = finish(abs_diff(cand, ref_val));
            }
            Ok(())
        }
        SortKind::Random => {
            for rec in records {
                rec.key = host.next_random_stream_7()? as i32;
            }
            Ok(())
        }
        SortKind::Vital { vital, value } => {
            let ref_val = match resolve_ref()? {
                Some(r) => host.vital_current(r, *vital)?,
                None => *value,
            };
            for rec in records {
                let cand = host.vital_current(units[rec.unit_slot], *vital)?;
                rec.key = finish(abs_diff(cand, ref_val));
            }
            Ok(())
        }
        SortKind::VitalFraction { vital, value } => {
            let ref_val = match resolve_ref()? {
                Some(r) => host.vital_fraction(r, *vital)?.wrapping_mul(100),
                None => *value,
            };
            for rec in records {
                let cand = host
                    .vital_fraction(units[rec.unit_slot], *vital)?
                    .wrapping_mul(100);
                rec.key = finish(abs_diff(cand, ref_val));
            }
            Ok(())
        }
        SortKind::Unsupported { class, rva } => Err(format!(
            "{class} {:?}: needs {rva} target sort evaluator",
            spec.id
        )),
    }
}

/// Bit-exact `abs(a - b)` matching `(a - b ^ ((a - b) >> 31)) - ((a - b) >> 31)`.
fn abs_diff(a: i32, b: i32) -> i32 {
    let diff = a.wrapping_sub(b);
    let sign = diff >> 31;
    (diff ^ sign).wrapping_sub(sign)
}

fn parse_which_location(
    id: &str,
    fields: &[&CatalogRecord],
    path: &str,
) -> Result<WhichLocationSpec, String> {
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
                "CTargetSortDistance {id:?} {path}.{sub}: needs 0x828a40 location resolution"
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
                "CTargetSortDistance {id:?} {path}.{sub}: needs 0x828a40 location projection"
            ));
        }
    }
    if fixed_field(id, fields, &format!("{path}.PostProjectionOffsetScale"), 0x1000)? != 0x1000 {
        return Err(format!(
            "CTargetSortDistance {id:?} {path}.PostProjectionOffsetScale: needs 0x828a40 location projection"
        ));
    }

    Ok(WhichLocationSpec {
        value: field(fields, path)
            .or_else(|| field(fields, &format!("{path}.Value")))
            .map(str::to_owned),
        effect: field(fields, &format!("{path}.Effect")).map(str::to_owned),
        history: field(fields, &format!("{path}.History")).map(str::to_owned),
    })
}

fn parse_vital(id: &str, raw: &str) -> Result<UnitVital, String> {
    match raw {
        "Life" | "0" => Ok(UnitVital::Life),
        "Shields" | "1" => Ok(UnitVital::Shields),
        "Energy" | "2" => Ok(UnitVital::Energy),
        other => Err(format!(
            "CTargetSort {id:?}: unsupported Vital {other:?} (0xaac060)"
        )),
    }
}

fn parse_alliance_id(id: &str, raw: &str) -> Result<u8, String> {
    match raw {
        "Passive" | "0" => Ok(0),
        "Vision" | "1" => Ok(1),
        "Control" | "2" => Ok(2),
        "Trade" | "3" => Ok(3),
        "SeekHelp" | "4" => Ok(4),
        "GiveHelp" | "5" => Ok(5),
        "Chat" | "6" => Ok(6),
        "Defeat" | "7" => Ok(7),
        "Power" | "8" => Ok(8),
        other => Err(format!(
            "CTargetSortAlliance {id:?}: unsupported Alliance {other:?} (0xc2af00)"
        )),
    }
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
            .ok_or_else(|| format!("CTargetSort {id:?}: invalid {path} fixed value {value:?}")),
        None => Ok(default),
    }
}

fn int_field(id: &str, layers: &[&CatalogRecord], path: &str, default: i32) -> Result<i32, String> {
    match field(layers, path) {
        Some(value) => value
            .parse::<i32>()
            .map_err(|_| format!("CTargetSort {id:?}: invalid {path} integer value {value:?}")),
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
        Some("0" | "false") => Ok(false),
        Some("1" | "true") => Ok(true),
        Some(other) => Err(format!(
            "CTargetSort {id:?}: invalid {path} boolean value {other:?}"
        )),
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::CatalogNode;
    use hots_replay_core::random::{EngineRandom, RandomTable, TABLE_LEN};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    const ONE: i32 = 0x1000;

    struct FakeHost {
        units: BTreeMap<String, u32>,
        locations: BTreeMap<String, [i32; 2]>,
        positions: BTreeMap<u32, [i32; 2]>,
        radii: BTreeMap<u32, i32>,
        field_values: BTreeMap<(u32, String), String>,
        behaviors: BTreeMap<(u32, String), i32>,
        vitals: BTreeMap<(u32, UnitVital), (i32, i32)>,
        markers: BTreeMap<u32, i32>,
        owners: BTreeMap<u32, u8>,
        alliances: BTreeMap<(u8, u8, u8), bool>,
        interruptible: BTreeMap<u32, bool>,
        players: BTreeMap<String, u8>,
        rng: RefCell<EngineRandom>,
        table: RandomTable,
    }

    impl Default for FakeHost {
        fn default() -> Self {
            let mut words = [0u32; TABLE_LEN];
            for (i, w) in words.iter_mut().enumerate() {
                *w = (i as u32).wrapping_mul(0x9e37_79b9).wrapping_add(1);
            }
            Self {
                units: BTreeMap::new(),
                locations: BTreeMap::new(),
                positions: BTreeMap::new(),
                radii: BTreeMap::new(),
                field_values: BTreeMap::new(),
                behaviors: BTreeMap::new(),
                vitals: BTreeMap::new(),
                markers: BTreeMap::new(),
                owners: BTreeMap::new(),
                alliances: BTreeMap::new(),
                interruptible: BTreeMap::new(),
                players: BTreeMap::new(),
                rng: RefCell::new(EngineRandom::seeded(0x1234_5678)),
                table: RandomTable::from_words(words),
            }
        }
    }

    impl TargetSortHost for FakeHost {
        fn try_resolve_unit(
            &self,
            value: Option<&str>,
            effect: Option<&str>,
            history: Option<&str>,
        ) -> Result<Option<u32>, String> {
            if effect.is_some() || history.is_some() {
                return Err("effect history unavailable in fake host".into());
            }
            let key = value.unwrap_or("Caster");
            if key == "Unknown" {
                return Ok(None);
            }
            Ok(self.units.get(key).copied())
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

        fn unit_radius(&self, unit: u32) -> Result<i32, String> {
            Ok(self.radii.get(&unit).copied().unwrap_or(0))
        }

        fn unit_catalog_field_diff(&self, unit: u32, field: &str, value: &str) -> Result<i32, String> {
            let actual = self
                .field_values
                .get(&(unit, field.to_owned()))
                .map(String::as_str)
                .unwrap_or("0");
            let a = parse_fixed(actual).unwrap_or(0);
            let b = parse_fixed(value).unwrap_or(0);
            Ok(a.wrapping_sub(b))
        }

        fn behavior_count(&self, unit: u32, behavior: Option<&str>) -> Result<i32, String> {
            match behavior {
                Some(name) => Ok(self
                    .behaviors
                    .get(&(unit, name.to_owned()))
                    .copied()
                    .unwrap_or(0)),
                None => Ok(self
                    .behaviors
                    .iter()
                    .filter(|((u, _), _)| *u == unit)
                    .map(|(_, c)| *c)
                    .sum()),
            }
        }

        fn next_random_stream_7(&self) -> Result<u32, String> {
            Ok(self.rng.borrow_mut().next(&self.table))
        }

        fn vital_current(&self, unit: u32, vital: UnitVital) -> Result<i32, String> {
            Ok(self.vitals.get(&(unit, vital)).copied().unwrap_or((0, 0)).0)
        }

        fn vital_fraction(&self, unit: u32, vital: UnitVital) -> Result<i32, String> {
            let (cur, max) = self.vitals.get(&(unit, vital)).copied().unwrap_or((0, 0));
            if max == 0 {
                return Ok(ONE);
            }
            let clamped = cur.clamp(0, max);
            Ok(((i64::from(clamped) << 12) / i64::from(max)) as i32)
        }

        fn effect_marker_count(&self, unit: u32) -> Result<i32, String> {
            Ok(self.markers.get(&unit).copied().unwrap_or(0))
        }

        fn resolve_player(&self, value: Option<&str>, effect: Option<&str>) -> Result<u8, String> {
            if effect.is_some() {
                return Err("effect player unavailable in fake host".into());
            }
            let key = value.unwrap_or("Origin");
            self.players
                .get(key)
                .copied()
                .ok_or_else(|| format!("unknown player {key:?}"))
        }

        fn unit_owner(&self, unit: u32) -> Result<u8, String> {
            self.owners
                .get(&unit)
                .copied()
                .ok_or_else(|| format!("missing owner for unit {unit}"))
        }

        fn player_has_alliance(&self, owner: u8, with_player: u8, kind: u8) -> Result<bool, String> {
            Ok(self
                .alliances
                .get(&(kind, owner, with_player))
                .copied()
                .unwrap_or(false))
        }

        fn unit_is_interruptible(&self, unit: u32) -> Result<bool, String> {
            Ok(self.interruptible.get(&unit).copied().unwrap_or(false))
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
    fn target_sort_distance_with_radius_and_tie_breaker_chain() {
        let mut host = FakeHost::default();
        host.locations.insert("CasterUnit".into(), [0, 0]);
        // Unit 1: dist 10, radius 1 -> edge 9, Heroic = 0
        // Unit 2: dist 11, radius 2 -> edge 9 (tie with 1!), Heroic = 1
        // Unit 3: dist 5, radius 0 -> edge 5, Heroic = 0
        // Unit 4: dist 15, radius 0 -> edge 15, Heroic = 1
        host.positions.insert(1, [10 * ONE, 0]);
        host.radii.insert(1, ONE);
        host.field_values.insert((1, "Attributes[Heroic]".into()), "0".into());

        host.positions.insert(2, [11 * ONE, 0]);
        host.radii.insert(2, 2 * ONE);
        host.field_values.insert((2, "Attributes[Heroic]".into()), "1".into());

        host.positions.insert(3, [5 * ONE, 0]);
        host.radii.insert(3, 0);
        host.field_values.insert((3, "Attributes[Heroic]".into()), "0".into());

        host.positions.insert(4, [15 * ONE, 0]);
        host.radii.insert(4, 0);
        host.field_values.insert((4, "Attributes[Heroic]".into()), "1".into());

        let dist = parse_sort_spec(
            "TSDistance",
            &[&make_record(
                "CTargetSortDistance",
                "TSDistance",
                &[("WhichUnit.Value", "Unknown"), ("UseRadius", "1")],
            )],
        )
        .unwrap();
        let heroic = parse_sort_spec(
            "TSHeroic",
            &[&make_record(
                "CTargetSortField",
                "TSHeroic",
                &[
                    ("WhichUnit.Value", "Unknown"),
                    ("Field", "Attributes[Heroic]"),
                    ("Value", "1"),
                ],
            )],
        )
        .unwrap();

        let mut units = vec![1, 2, 3, 4];
        sort_targets(&[dist, heroic], &mut units, &host).unwrap();
        // Unit 3 (dist 5) first; Units 1 & 2 tied at dist 9 -> TSHeroic puts Unit 2 (Heroic=1) before Unit 1; Unit 4 (dist 15) last.
        assert_eq!(units, vec![3, 2, 1, 4]);
    }

    #[test]
    fn target_sort_request_count_stops_early_after_top_group() {
        let mut host = FakeHost::default();
        host.locations.insert("CasterUnit".into(), [0, 0]);
        host.positions.insert(10, [1 * ONE, 0]); // unique closest
        host.positions.insert(20, [5 * ONE, 0]); // tied at 5
        host.positions.insert(30, [5 * ONE, 0]); // tied at 5
        host.vitals.insert((10, UnitVital::Life), (50 * ONE, 100 * ONE));
        host.vitals.insert((20, UnitVital::Life), (90 * ONE, 100 * ONE));
        host.vitals.insert((30, UnitVital::Life), (10 * ONE, 100 * ONE));

        let dist = parse_sort_spec(
            "TSDistance",
            &[&make_record(
                "CTargetSortDistance",
                "TSDistance",
                &[("WhichUnit.Value", "Unknown")],
            )],
        )
        .unwrap();
        // Second sort is an unsupported class: with RequestCount = 1, unit 10 is already uniquely in group 0
        // with no ties, so 0xb9f3e0 exits before reaching the second SortArray element!
        let unported = parse_sort_spec(
            "TSAngle",
            &[&make_record("CTargetSortAngle", "TSAngle", &[])],
        )
        .unwrap();

        let mut units = vec![20, 30, 10];
        let g0 = sort_targets_with_request(&[dist, unported], 1, 0, &mut units, &host).unwrap();
        // 0xb9f64d jumps directly to 0xb9f688 when next_group (1) >= target_count (1) and !has_ties,
        // skipping `unported` and leaving records[1..].group at 0 so 0xb9f720 returns 3.
        assert_eq!(g0, 3);
        assert_eq!(units[0], 10);
    }

    #[test]
    fn target_sort_quicksort_over_eight_and_request_percentage() {
        let mut host = FakeHost::default();
        host.locations.insert("CasterUnit".into(), [0, 0]);
        // 10 units so engine_sort enters the >8 quicksort path (0x2e079c).
        // Distances: 9, 4, 7, 4, 1, 8, 3, 6, 2, 5. Units at dist 4 (id=2, id=4) tie on distance;
        // Heroic=1 on id=4 breaks the tie.
        let dists = [9, 4, 7, 4, 1, 8, 3, 6, 2, 5];
        for (idx, &d) in dists.iter().enumerate() {
            let unit = (idx + 1) as u32;
            host.positions.insert(unit, [d * ONE, 0]);
            host.field_values.insert(
                (unit, "Attributes[Heroic]".into()),
                if unit == 4 { "1" } else { "0" }.into(),
            );
        }

        let dist = parse_sort_spec(
            "TSDistance",
            &[&make_record(
                "CTargetSortDistance",
                "TSDistance",
                &[("WhichUnit.Value", "Unknown")],
            )],
        )
        .unwrap();
        let heroic = parse_sort_spec(
            "TSHeroic",
            &[&make_record(
                "CTargetSortField",
                "TSHeroic",
                &[
                    ("WhichUnit.Value", "Unknown"),
                    ("Field", "Attributes[Heroic]"),
                    ("Value", "1"),
                ],
            )],
        )
        .unwrap();

        let mut units: Vec<u32> = (1..=10).collect();
        // RequestPercentage = 0.5 (2048) -> (2048 * 10) >> 12 = 5 targets requested.
        let g0 = sort_targets_with_request(&[dist, heroic], 0, 2048, &mut units, &host).unwrap();
        assert_eq!(g0, 1);
        assert_eq!(units, vec![5, 9, 7, 4, 2, 10, 8, 3, 6, 1]);
    }

    #[test]
    fn target_sort_behavior_vital_marker_alliance_interruptible_and_random() {
        let mut host = FakeHost::default();
        host.behaviors.insert((1, "Bounce".into()), 2);
        host.behaviors.insert((2, "Bounce".into()), 0);
        host.vitals.insert((1, UnitVital::Life), (25 * ONE, 100 * ONE)); // 25%
        host.vitals.insert((2, UnitVital::Life), (80 * ONE, 100 * ONE)); // 80%
        host.markers.insert(1, 3);
        host.markers.insert(2, 1);
        host.players.insert("Origin".into(), 1);
        host.owners.insert(1, 2); // enemy
        host.owners.insert(2, 1); // self
        host.interruptible.insert(1, false);
        host.interruptible.insert(2, true);

        // BehaviorCount: 2 has 0 stacks, 1 has 2 stacks -> 2 before 1.
        let beh = parse_sort_spec(
            "TSNoBounce",
            &[&make_record(
                "CTargetSortBehaviorCount",
                "TSNoBounce",
                &[("WhichUnit.Value", "Unknown"), ("Behavior", "Bounce")],
            )],
        )
        .unwrap();
        let mut units = vec![1, 2];
        sort_targets(&[beh], &mut units, &host).unwrap();
        assert_eq!(units, vec![2, 1]);

        // VitalFraction Descending: 80% (2) before 25% (1).
        let vf = parse_sort_spec(
            "TSLifeFractionDesc",
            &[&make_record(
                "CTargetSortVitalFraction",
                "TSLifeFractionDesc",
                &[("WhichUnit.Value", "Unknown"), ("Descending", "true")],
            )],
        )
        .unwrap();
        let mut units = vec![1, 2];
        sort_targets(&[vf], &mut units, &host).unwrap();
        assert_eq!(units, vec![2, 1]);

        // Vital ascending: 25 (1) before 80 (2).
        let vital = parse_sort_spec(
            "TSLife",
            &[&make_record(
                "CTargetSortVital",
                "TSLife",
                &[("WhichUnit.Value", "Unknown")],
            )],
        )
        .unwrap();
        let mut units = vec![2, 1];
        sort_targets(&[vital], &mut units, &host).unwrap();
        assert_eq!(units, vec![1, 2]);

        // Marker ascending: 1 marker (unit 2) before 3 markers (unit 1).
        let marker = parse_sort_spec(
            "TSMarker",
            &[&make_record(
                "CTargetSortMarker",
                "TSMarker",
                &[("WhichUnit.Value", "Unknown")],
            )],
        )
        .unwrap();
        let mut units = vec![1, 2];
        sort_targets(&[marker], &mut units, &host).unwrap();
        assert_eq!(units, vec![2, 1]);

        // Alliance: unit 2 (owner == Origin -> score 0) before unit 1 (enemy -> score 2).
        let alliance = parse_sort_spec(
            "TSAlliance",
            &[&make_record(
                "CTargetSortAlliance",
                "TSAlliance",
                &[("WhichUnit.Value", "Unknown")],
            )],
        )
        .unwrap();
        let mut units = vec![1, 2];
        sort_targets(&[alliance], &mut units, &host).unwrap();
        assert_eq!(units, vec![2, 1]);

        // Interruptible (Value = 1): unit 2 (true -> diff 0) before unit 1 (false -> diff 1).
        let intr = parse_sort_spec(
            "TSInterruptible",
            &[&make_record(
                "CTargetSortInterruptible",
                "TSInterruptible",
                &[("WhichUnit.Value", "Unknown"), ("Value", "1")],
            )],
        )
        .unwrap();
        let mut units = vec![1, 2];
        sort_targets(&[intr], &mut units, &host).unwrap();
        assert_eq!(units, vec![2, 1]);

        // Random uses host RNG stream 7 deterministically.
        let rand_spec = parse_sort_spec(
            "TSRandom",
            &[&make_record("CTargetSortRandom", "TSRandom", &[])],
        )
        .unwrap();
        let mut units_a = vec![1, 2, 3, 4];
        let mut units_b = vec![1, 2, 3, 4];
        sort_targets(&[rand_spec.clone()], &mut units_a, &host).unwrap();
        let fresh_host = FakeHost::default();
        sort_targets(&[rand_spec], &mut units_b, &fresh_host).unwrap();
        assert_eq!(units_a, units_b);
    }

    #[test]
    fn target_sort_unported_classes_fail_closed() {
        let host = FakeHost::default();
        for (class, expected_rva) in [
            ("CTargetSort", "0x36d2598"),
            ("CTargetSortAngle", "0xc2b060"),
            ("CTargetSortBehaviorDuration", "0xc2b760"),
            ("CTargetSortChargeCount", "0xc2b8d0"),
            ("CTargetSortChargeRegen", "0xc2baa0"),
            ("CTargetSortCooldown", "0xc2bd10"),
            ("CTargetSortPriority", "0xc2cb50"),
            ("CTargetSortVeterancy", "0xc2ccc0"),
        ] {
            let spec = parse_sort_spec("TestSort", &[&make_record(class, "TestSort", &[])]).unwrap();
            let mut units = vec![1, 2];
            let err = sort_targets(&[spec], &mut units, &host).unwrap_err();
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
