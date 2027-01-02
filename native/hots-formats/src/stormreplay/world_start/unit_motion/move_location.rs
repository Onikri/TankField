//! `MoveLocation` (`SEffectWhichLocation`, ability level `+0x1c8`) of an IsMoveEffect `CAbilEffectTarget`
//! (Base98785).
//!
//! `0xbaebb0` builds the order's effect tree (`+0xb8`) at the end of the order's init (`0xba9e10` jumps to it at
//! `0xba9f7d`) and at every launch (`vt+0x150` = `0xbac6f0` -> `0xbac82e`: Prep, Channel). For IsMoveEffect
//! (`entry+0x17c & 8`) it calls `0xa1f4d0(&tmp, &tree, MoveLocation)`: `0x828a40` evaluates the location into the
//! node's `+0xf8` and sets node `+4` bit 6 exactly when the location projects (ProjectionSourceValue `+0x40` != -1
//! and either ProjectionTargetValue `+0x50` != -1 with a non-zero ProjectionMultiplier `+0x28`, or UsesLineDash
//! `+0x54`). Stage Move (`0xbacbf0`) evaluates the location again; with bit 6 `0xa20a50` returns the cached `+0xf8`
//! (`0xa20d57`). The reference (join `snapshot_07`, loop 662, ETC's L90ETCPowerslide) shows three builds per cast
//! (init, Prep, Channel), each with its own path search.
//!
//! Ported: a point Value with a projection between OriginPoint / TargetPoint (`0xa20a50`, `0xa20d1d..0xa2159a`),
//! LineDash types AllowedInUnpathable and StandardPathing (`0xa1fcb0`). Everything else is refused with its RVA.

use super::*;
use hots_replay_core::engine_math::{atan2, mul, sin_binary, SinTable};
use hots_replay_core::navmesh_path::{find_path, PathRequest, Ring};

/// `EEffectLocation` values of the tree's points (`0x8297f0` maps them to the slots of `0xa21770` / `0xa215c0`).
const TARGET_POINT: i32 = 10;
const ORIGIN_POINT: i32 = 19;

/// The fields of `SEffectWhichLocation` the projection reads (offsets in the struct).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) struct WhichLocation {
    /// `+0x8` Value, `+0x40` ProjectionSourceValue, `+0x50` ProjectionTargetValue (`EEffectLocation`, -1 Unknown).
    pub(in super::super) value: i32,
    source: i32,
    target: i32,
    /// `+0x24` ProjectionAngle (`CFangle`), `+0x28` ProjectionMultiplier, `+0x2c..+0x34` ProjectionOffset.
    angle: i32,
    multiplier: i32,
    pub(in super::super) offset: [i32; 3],
    /// `+0x54` UsesLineDash, `+0x58` LineDashType (`ELineDashConfig`), `+0x5c` ProjectionDistanceScale,
    /// `+0x60` PostProjectionOffsetScale.
    line_dash: bool,
    line_dash_type: i32,
    distance_scale: i32,
    post_scale: i32,
}

impl WhichLocation {
    /// `0xa1f4d0`: whether the location projects (node `+4` bit 6).
    pub(in super::super) fn projects(&self) -> bool {
        self.source != -1 && ((self.target != -1 && self.multiplier != 0) || self.line_dash)
    }
}

fn enum_value(enum_name: &str, text: &str) -> Option<i32> {
    if let Ok(v) = text.parse::<i32>() {
        return Some(v);
    }
    let entries = super::super::catalog_index_enums_generated::ENUM_ENTRIES;
    let start = entries.partition_point(|&(e, _, _)| e < enum_name);
    entries[start..].iter().take_while(|&&(e, _, _)| e == enum_name).find(|&&(_, _, name)| name == text).map(|&(_, v, _)| v)
}

/// Reads `MoveLocation` of `ability` through its parents and the class defaults. The effect links (`+0x0`,
/// ProjectionSourceEffect `+0x38`, ProjectionTargetEffect `+0x48`) pick another tree node (`0x828fd0`) and History
/// (`+0x20`) an older one: both are refused when set.
pub(super) fn read(startup: &StartupWorld, ability: &str) -> Result<WhichLocation, String> {
    let catalog = &startup.script_catalog;
    parse(&format!("abil {ability} MoveLocation"), |field| {
        Ok(catalog.get("abil", ability, &format!("MoveLocation.{field}"))?.to_owned())
    })
}

/// The fields of a location; `get` gives the text of one, empty when it is not set.
pub(in super::super) fn parse(owner: &str, get: impl Fn(&str) -> Result<String, String>) -> Result<WhichLocation, String> {
    use hots_replay_core::catalog_value::{fangle, fixed};
    for field in ["Effect", "ProjectionSourceEffect", "ProjectionTargetEffect"] {
        let link = get(field)?;
        if !link.is_empty() {
            return Err(format!("{owner}.{field} = {link:?}: the node lookup 0x828fd0 is not ported"));
        }
    }
    let history = get("History")?;
    if !matches!(history.as_str(), "" | "-1" | "Unknown") {
        return Err(format!("{owner}.History = {history:?} is not ported"));
    }
    let location = |field: &str| -> Result<i32, String> {
        let text = get(field)?;
        if text.is_empty() {
            return Ok(if field == "Value" { 0 } else { -1 });
        }
        enum_value("EEffectLocation", &text).ok_or_else(|| format!("{owner}.{field} = {text:?}"))
    };
    let number = |field: &str, default: i32, convert: fn(&str) -> Option<i32>| -> Result<i32, String> {
        let text = get(field)?;
        if text.is_empty() {
            return Ok(default);
        }
        convert(&text).ok_or_else(|| format!("{owner}.{field} = {text:?}"))
    };
    let offset = [
        number("ProjectionOffset.X", 0, fixed)?,
        number("ProjectionOffset.Y", 0, fixed)?,
        number("ProjectionOffset.Z", 0, fixed)?,
    ];
    let line_dash_type = get("LineDashType")?;
    Ok(WhichLocation {
        value: location("Value")?,
        source: location("ProjectionSourceValue")?,
        target: location("ProjectionTargetValue")?,
        angle: number("ProjectionAngle", 0, fangle)?,
        multiplier: number("ProjectionMultiplier", 0, fixed)?,
        offset,
        line_dash: number("UsesLineDash", 0, |t| t.parse().ok())? != 0,
        line_dash_type: if line_dash_type.is_empty() {
            0
        } else {
            enum_value("ELineDashConfig", &line_dash_type)
                .ok_or_else(|| format!("{owner}.LineDashType = {line_dash_type:?}"))?
        },
        distance_scale: number("ProjectionDistanceScale", 0, fixed)?,
        post_scale: number("PostProjectionOffsetScale", 0x1000, fixed)?,
    })
}

/// `0xa73a10` / `0xa73b80`: the next slot of the query ring `[0x36351a8]` (its flag byte cleared, the counter `+0`
/// raised modulo 0x20).
fn ring_slot(ring: &mut Ring) -> u32 {
    let slot = u32::from_le_bytes(ring.bytes[0..4].try_into().unwrap());
    ring.bytes[4 + slot as usize] = 0;
    ring.bytes[0..4].copy_from_slice(&((slot + 1) & 0x1f).to_le_bytes());
    slot
}

/// `0x980c40(p, 0x10)`: `p` lies in the rectangle `game + 0xe0 + 0x10 * 0x10` (`[x0, x1) x [y0, y1)`; snapshot_07:
/// every one of the 17 rectangles is the playable bounds << 12, see `playable_rect`).
fn in_rect(rect: [i32; 4], p: (i32, i32)) -> bool {
    p.0 >= rect[0] && p.1 >= rect[1] && p.0 < rect[2] && p.1 < rect[3]
}

fn scale(v: i32, k: i32) -> i32 {
    ((i64::from(v) * i64::from(k)) >> 12) as i32
}

/// `0xa1fd36..0xa1fe79`: the step of a line dash and where it ends.
fn dash_end(rect: [i32; 4], loc: &WhichLocation, source: (i32, i32), target: (i32, i32))
    -> Result<([i32; 2], (i32, i32)), String> {
    let mut d = [target.0.wrapping_sub(source.0), target.1.wrapping_sub(source.1)];
    if d == [0, 0] {
        return Err("0xa1fd66: a line dash onto its source takes the caster's facing (+0x7c): not ported".into());
    }
    normalize(&mut d);
    let step = [scale(d[0], loc.distance_scale), scale(d[1], loc.distance_scale)];
    let end = (source.0.wrapping_add(step[0]), source.1.wrapping_add(step[1]));
    if !in_rect(rect, end) {
        return Err("0xa1fe27: a line dash leaving the rectangle (0x97abc0, 0xa83750) is not ported".into());
    }
    Ok((step, end))
}

/// `0xa1fcb0(node, &out, &source, &target, location)`: the line dash from `source` toward `target`.
fn line_dash(variant: &mut Variant, rect: [i32; 4], loc: &WhichLocation, source: (i32, i32), target: (i32, i32))
    -> Result<(i32, i32), String> {
    // 0xa1fcd0..0xa1fd36: the layer of the root's caster (+0x288, a unit link: 0x63f2d0 -> 0xa84f50), q0 = 0xa73a10.
    let (code, layer_id) = variant.layers.acquire(variant.manager.counter, &variant.layer);
    if code != 3 {
        return Err("0xa1fcb0 -> 0xa84f50: the caster's layer description does not build a layer".into());
    }
    let layer = variant
        .layers
        .get(layer_id, variant.manager.word_388)
        .cloned()
        .ok_or_else(|| "0xa1fcb0: the layer id equals the manager +0x388".to_string())?;
    ring_slot(&mut variant.ring);
    let (step, end) = dash_end(rect, loc, source, target)?;
    match loc.line_dash_type {
        // AllowedInUnpathable: the end point as it is (0xa1fe86 -> 0xa201f0).
        1 => Ok(end),
        // StandardPathing: the path search 0xa7f320 from the source to the end point; the radius is 0x100 (the
        // switch at 0xa1feb9 gives 0x100 for every point value, and the unit branch 0xa1fedb gives it too for a
        // projecting location), the clearance the length of the step (0x30c1e0).
        3 => {
            let squared = (((i64::from(step[0]) * i64::from(step[0])) >> 12) as u32)
                .wrapping_add(((i64::from(step[1]) * i64::from(step[1])) >> 12) as u32);
            let clearance = sqrt(squared) as i32;
            let slot = ring_slot(&mut variant.ring);
            let request = PathRequest { from: source, to: end, radius: 0x100, clearance, limit: 0, scale: 0x1000, flags: None };
            let mut stats = PathStats::default();
            let found = find_path(&mut variant.manager.dynamic_mesh, &layer, &mut variant.ring, layer_id, slot, &request, &mut stats)
                .map_err(|reason| format!("0xa1fff4 -> 0xa7f320: {reason}"))?;
            // 0xa7a4d0: the slot's result block (flag bit 3), its point +0x1c; no path leaves the source.
            if !found || variant.ring.flag(slot) & 8 == 0 {
                return Ok(source);
            }
            let at = Ring::block_offset(slot) + 0x1c;
            let word = |o: usize| i32::from_le_bytes(variant.ring.bytes[o..o + 4].try_into().unwrap());
            Ok((word(at), word(at + 4)))
        }
        other => Err(format!("0xa20032: LineDashType {other} (the ray 0xa76440 / 0xa7a110 / 0xa7a050) is not ported")),
    }
}

/// `0xa22180`: rotate a 20.12 vector by an engine binary angle (full turn `0x8000`). The sine lookup uses the
/// binary angle `angle << 17` and folds the sign exactly like `0x2068130` / `0x2061cb0`.
fn rotate_vector(table: &SinTable, vector: [i32; 2], angle: u32) -> [i32; 2] {
    let sine = |angle: u32| -> i32 {
        let binary = angle.wrapping_shl(17);
        let sign = (binary as i32) >> 31;
        ((sin_binary(table, binary) >> 18) ^ sign).wrapping_sub(sign)
    };
    let sin = sine(angle);
    let cos = sine(angle.wrapping_add(0x2000));
    [
        mul(vector[0], cos).wrapping_sub(mul(vector[1], sin)),
        mul(vector[0], sin).wrapping_add(mul(vector[1], cos)),
    ]
}

/// `0xa20a50` for a projecting location on the tree of a cast order: TargetPoint is the order's target (node
/// `+0xa8`, from the order's `+0x40`), OriginPoint the root's `+0x238`, which holds the caster's position at the
/// build (reference: join `snapshot_07` loop 662, root `+0x238` = ETC's `+0x60` before the dash).
fn project(variant: &mut Variant, codec: &PointCodec, startup: &StartupWorld, rect: [i32; 4], loc: &WhichLocation, order_target: (i32, i32))
    -> Result<(i32, i32), String> {
    let caster = codec.get(variant.unit.w(0x60));
    let place = |value: i32| -> Result<(i32, i32), String> {
        match value {
            TARGET_POINT => Ok(order_target),
            ORIGIN_POINT => Ok(caster),
            other => Err(format!("0xa21770 / 0xa215c0: location value {other} on a cast order's tree is not ported")),
        }
    };
    evaluate(startup.sin_table.as_ref(), rect, loc, place, |source, to| line_dash(variant, rect, loc, source, to))
}

/// `0xa20a50` for a projecting location whose line dash goes over unpathable ground (`0xa1fcb0` takes nothing else from
/// the pathing).
pub(in super::super) fn project_freely(startup: &StartupWorld, loc: &WhichLocation,
    place: impl Fn(i32) -> Result<(i32, i32), String>) -> Result<(i32, i32), String> {
    let rect = playable_rect(startup);
    evaluate(startup.sin_table.as_ref(), rect, loc, place, |source, to| match loc.line_dash_type {
        1 => Ok(dash_end(rect, loc, source, to)?.1),
        other => Err(format!("0xa1fcb0: LineDashType {other} outside a cast order is not ported")),
    })
}

/// `0xa20d1d..0xa2159a`: the projection of the base point.
fn evaluate(table: Option<&SinTable>, rect: [i32; 4], loc: &WhichLocation, point: impl Fn(i32) -> Result<(i32, i32), String>,
    dash: impl FnOnce((i32, i32), (i32, i32)) -> Result<(i32, i32), String>) -> Result<(i32, i32), String> {
    let base = point(loc.value)?;
    let source = point(loc.source)?;
    if loc.target == 0x19 || loc.source == 0x19 {
        return Err("0xa20d77: MousePoint (player +0x38c) is not ported".into());
    }
    let target = point(loc.target)?;
    // 0xa21287: the projection angle is the direction of the unscaled Target - Source.
    let direction = [target.0.wrapping_sub(source.0), target.1.wrapping_sub(source.1)];
    let mut d = direction;
    if loc.multiplier != 0x1000 {
        // 0xa212c0: d scaled to |d| * ProjectionMultiplier.
        let length = normalize(&mut d) as i32;
        let k = scale(loc.multiplier, length);
        d = [scale(d[0], k), scale(d[1], k)];
    }
    if loc.offset != [0; 3] {
        // 0xa21332..0xa21364: the offset is rotated by atan2(dx, -dy) and added to d; only x/y are used here,
        // z is added to the final ground height by the caller (0xa21578).
        let table = table.ok_or("0xa21332: ProjectionOffset needs the engine sine table")?;
        let angle = atan2(direction[0] as u32, 0u32.wrapping_sub(direction[1] as u32));
        let rotated = rotate_vector(table, [loc.offset[0], loc.offset[1]], angle);
        d = [d[0].wrapping_add(rotated[0]), d[1].wrapping_add(rotated[1])];
    }
    if loc.angle != 0 {
        // 0xa2136a..0xa2138e: ProjectionAngle rotates the whole projected vector.
        let table = table.ok_or("0xa2136a: ProjectionAngle needs the engine sine table")?;
        d = rotate_vector(table, d, loc.angle as u32);
    }
    if loc.line_dash {
        let to = (base.0.wrapping_add(d[0]), base.1.wrapping_add(d[1]));
        let out = dash(source, to)?;
        d = [out.0.wrapping_sub(base.0), out.1.wrapping_sub(base.1)];
    }
    if loc.post_scale != 0x1000 {
        d = [scale(d[0], loc.post_scale), scale(d[1], loc.post_scale)];
    }
    let moved = (base.0.wrapping_add(d[0]), base.1.wrapping_add(d[1]));
    Ok(if in_rect(rect, moved) { moved } else { base })
}

/// `0xbaebb0`'s IsMoveEffect part (`0xa1f4d0`): the tree's cached move point (node `+0xf8` with `+4` bit 6), or
/// `None` when the location does not project.
pub(super) fn build(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, abil: &str, target: (i32, i32))
    -> Result<Option<(i32, i32)>, String> {
    let loc = read(startup, abil)?;
    if !loc.projects() {
        return Ok(None);
    }
    let rect = playable_rect(startup);
    let mut point = None;
    for v in &mut mover.variants {
        let got = project(v, codec, startup, rect, &loc, target).map_err(|reason| format!("{abil} MoveLocation: {reason}"))?;
        if point.is_some_and(|p| p != got) {
            return Err(format!("{abil} MoveLocation: the variants disagree on the move point"));
        }
        point = Some(got);
    }
    point.map(Some).ok_or_else(|| "a mover without variants".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dash_parent<'a>(fields: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Result<String, String> + 'a {
        move |field: &str| {
            Ok(fields
                .iter()
                .find(|(name, _)| *name == field)
                .map(|(_, value)| (*value).to_owned())
                .unwrap_or_default())
        }
    }

    #[test]
    fn parses_skillshot_dash_move_location_with_zero_projection_offset_defaults() {
        let loc = parse(
            "L90ETCPowerslide",
            dash_parent(&[
                ("Value", "TargetPoint"),
                ("ProjectionSourceValue", "OriginPoint"),
                ("ProjectionTargetValue", "TargetPoint"),
                ("ProjectionMultiplier", "1"),
                ("UsesLineDash", "1"),
                ("LineDashType", "StandardPathing"),
                ("ProjectionDistanceScale", "8.25"),
            ]),
        )
        .expect("MoveLocation with default ProjectionOffset");
        assert!(loc.projects());
        assert_eq!(loc.offset, [0, 0, 0]);
        assert_eq!(loc.angle, 0);
        assert_eq!(loc.multiplier, 0x1000);
        assert_eq!(loc.distance_scale, 0x8400);
        assert_eq!(loc.post_scale, 0x1000);
        assert!(loc.line_dash);
        assert_eq!(loc.line_dash_type, 3);
    }

    #[test]
    fn parses_projection_offset_and_angle_values() {
        let loc = parse(
            "Effect",
            dash_parent(&[
                ("Value", "TargetPoint"),
                ("ProjectionSourceValue", "OriginPoint"),
                ("ProjectionTargetValue", "TargetPoint"),
                ("ProjectionOffset.X", "0.5"),
                ("ProjectionOffset.Y", "-0.25"),
                ("ProjectionOffset.Z", "1.75"),
                ("ProjectionAngle", "90"),
            ]),
        )
        .expect("MoveLocation with projection offset and angle");
        assert_eq!(loc.offset, [0x800, -0x400, 0x1c00]);
        assert_eq!(loc.angle, 0x2000);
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
