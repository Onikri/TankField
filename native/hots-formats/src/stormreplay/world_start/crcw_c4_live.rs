//! Live inputs for CRC word `0x0c4` (`0x1ff1690`, Galaxy VM).
//!
//! `ReplayNativeWorld`/`Runtime` provide the live handle table: slot
//! generation, reference count, stale free link (`Objects::crc_slot_link`),
//! live objects and their free stack.  Every object class present in the
//! replay probe (`0x1ff5df0`) has its class-specific `+68` serializer below:
//! `0xae8260` AbilityCommand, `0xae8370` Actor (empty), `0xae8490` Bank,
//! `0xacf680` PlayerGroup, `0xa33050` Point, `0xa350e0` Region (with
//! `0xa351e0/a351a0/a35160` shapes), `0xae9270` SoundPlayback,
//! `0xae8df0` SoundLink, `0xae8e30` String, `0xacf640` Text (empty),
//! `0xae92b0` Timer, `0xae92f0` UnitFilter, `0xae9330` UnitGroup and
//! `0xae90e0` UnitRef.
//!
//! The complete `0x0c4` word still fails closed: the VM state object pool
//! (`0x1ff75f0`, header/limit/capacity `0x41209a8`) owns eight root objects
//! and their allocation history, and hashes all capacity slots `0..capacity`
//! including never-used slots beyond `limit` whose tags are allocator
//! garbage (join loop 2: slots 25..28 = `3,12,2,34`; eternal loop 2 has a
//! different tail).  The engine VM records also store the engine compiler's
//! code offsets and stack bytes, while the standalone host compiler emits a
//! different bytecode layout (join loop 2 function `0x6d7`/pc `0x59cbf` vs
//! engine `0x6d8`/pc `0x327ba`).  Sound playback additionally has fields not
//! retained by `Object::SoundPlayback` (`0xac5510`: `+0xa4` volume,
//! `+0xac..+0xae`, `+0xbc..+0xd0`).  This adapter therefore builds the exact
//! handle-table input for diagnostics/tests and reports the remaining gaps
//! instead of fabricating a different word.

use std::collections::BTreeMap;

use hots_replay_core::galaxy_runtime::{Object, Runtime};
use hots_replay_core::sync_checksum::crc_bytes;
use hots_replay_core::sync_checksum::subsystems::Field;

use super::data_table::key_hash;
use super::ReplayNativeWorld;

/// `0x1ff1430`, eight root VM objects (`status 0x2008006f`).
pub(super) const MISSING_ROOTS: u32 = 0x1ff1430;
/// `0x1ff75f0`, VM object allocator pool.
pub(super) const MISSING_OBJECT_POOL: u32 = 0x1ff75f0;
/// `0x1ff5df0`, handle table.
pub(super) const MISSING_HANDLES: u32 = 0x1ff5df0;
/// `0xac5510`, SoundPlayback virtual body.
pub(super) const MISSING_SOUND_PLAYBACK: u32 = 0xac5510;
/// `0xae92b0`, Timer virtual body.
pub(super) const MISSING_TIMER: u32 = 0xae92b0;
/// `0x1d33740`, UnitRefVariable global offset.
pub(super) const MISSING_UNIT_VARIABLE: u32 = 0x1d33740;
/// `0xac2720`, region virtual body.
pub(super) const MISSING_REGION: u32 = 0xac2720;

/// Owned handle-slot record: `([generation, +2 free link, +4 refs], +6 kind, +68 bytes)`.
#[derive(Clone, Debug)]
pub(super) struct HandleRecord {
    pub header: [u16; 3],
    pub flag: u8,
    pub body: Option<Vec<u8>>,
}

/// The handle table `0x1ff5df0` built from live `Objects`.
#[derive(Clone, Debug)]
pub(super) struct HandleTable {
    pub at_10000c: u32,
    pub at_100000: u32,
    pub slots: Vec<HandleRecord>,
    pub live: usize,
    pub free: usize,
}

impl HandleTable {
    pub(super) fn handles(&self) -> Vec<([u16; 3], u8, Option<Field<'_>>)> {
        self.slots
            .iter()
            .map(|record| {
                (
                    record.header,
                    record.flag,
                    record.body.as_deref().map(Field::Bytes),
                )
            })
            .collect()
    }
}

/// `0x1ff7280` assigns handle kinds by the concrete class.
pub(super) fn object_kind(object: &Object) -> Result<u8, String> {
    Ok(match object {
        Object::AbilityCommand { .. } => 0x00,
        Object::Actor(_) => 0x01,
        Object::ActorScope(_) => 0x02,
        Object::Bank => 0x03,
        Object::Order { .. } => 0x08,
        Object::PlayerGroup(_) => 0x0b,
        Object::Point(_) | Object::PointWithFacing { .. } => 0x0c,
        Object::MapRegion(_) | Object::MapBounds(_) | Object::CircleRegion { .. } => 0x0d,
        Object::SoundPlayback { .. } => 0x0f,
        Object::SoundLink { .. } => 0x10,
        Object::String(_) => 0x11,
        Object::TextLiteral(_) | Object::ExternalText(_) | Object::TextParts(_)
        | Object::FixedText { .. } | Object::TextExpression { .. } => 0x12,
        Object::Timer(_) => 0x13,
        Object::TransmissionSource { .. } => 0x14,
        Object::UnitFilter(_) => 0x15,
        Object::UnitGroup(_) => 0x16,
        Object::UnitRefUnit(_) | Object::UnitRefVariable(_) => 0x17,
        Object::CameraInfo { .. } => {
            return Err(format!("Galaxy VM CRC: no handle kind for CameraInfo {object:?}"))
        }
    })
}

/// `0xae8260`: resolved ability link `u16` then command byte.
pub(super) fn ability_command_bytes(link: Option<u16>, index: i32) -> Vec<u8> {
    let mut out = link.unwrap_or(u16::MAX).to_le_bytes().to_vec();
    out.push(index as u8);
    out
}

/// `0xae8490`: bank name hash (`0x2e3e50`) and player byte.
pub(super) fn bank_bytes(name_hash: u32, player: u32) -> Result<Vec<u8>, String> {
    let player = u8::try_from(player).map_err(|_| format!("Galaxy VM CRC: bank player {player} exceeds u8"))?;
    let mut out = name_hash.to_le_bytes().to_vec();
    out.push(player);
    Ok(out)
}

/// `0xa33050` -> `0xae15b0`: point id, x, y, facing, height.
pub(super) fn point_bytes(id: u32, x: i32, y: i32, facing: i32, height: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    for word in [id, x as u32, y as u32, facing as u32, height as u32] {
        out.extend(word.to_le_bytes());
    }
    out
}

/// `0xa350e0` -> `0xac2720` plus shape serializers.
pub(super) fn region_bytes(
    id: u32,
    name_hash: u32,
    color: [u8; 4],
    count_or_extra: [u32; 2],
    shapes: &[(bool, u8, [u32; 4])],
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.extend(id.to_le_bytes());
    out.extend(name_hash.to_le_bytes());
    out.extend(color);
    for word in count_or_extra {
        out.extend(word.to_le_bytes());
    }
    out.extend(u32::try_from(shapes.len()).map_err(|_| "Galaxy VM CRC: region shape count exceeds u32")?.to_le_bytes());
    for &(negative, kind, words) in shapes {
        let geometry = match kind {
            0 | 2 => 4,
            1 => 3,
            _ => return Err(format!("Galaxy VM CRC: unsupported region shape kind {kind}")),
        };
        // `0xac2720`: the shape kind is hashed as one byte (`vt+0x28`).
        out.push(kind);
        // `0x1d35450`/shape `vt+0x18`: positive flag and weight(0), then geometry.
        out.extend(u32::from(!negative).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        for word in &words[..geometry] {
            out.extend(word.to_le_bytes());
        }
    }
    Ok(out)
}

/// `0xae8e30` -> `0x2d2fa0`: presence byte and interned string key hash.
pub(super) fn string_bytes(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(5);
    out.push(1);
    out.extend(key_hash(text.as_bytes()).to_le_bytes());
    out
}

/// `0xae8df0`: resolved sound link (`0xffff` when null).
pub(super) fn sound_link_bytes(link: Option<u16>) -> Vec<u8> {
    link.unwrap_or(u16::MAX).to_le_bytes().to_vec()
}

/// `0xae92b0` -> `0xaedc50`: order is `+10`, `+14`, `+11`, `+12`, `+13`,
/// then `+18` elapsed, `+1c` duration and `+20` last sampled time.
pub(super) fn timer_bytes(
    duration: i32,
    elapsed: i32,
    last_game_time: Option<i32>,
    periodic: bool,
    paused: bool,
    expired: bool,
    event_timer: bool,
    clock: i32,
    game_time: i32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(17);
    out.push(u8::from(periodic)); // +0x10
    out.push(clock as u8); // +0x14 low byte (engine `movsx` hashes this byte)
    out.push(u8::from(paused)); // +0x11
    out.push(u8::from(expired)); // +0x12
    out.push(u8::from(event_timer)); // +0x13
    for word in [
        elapsed as u32,                               // +0x18
        duration as u32,                              // +0x1c
        last_game_time.unwrap_or(game_time) as u32,   // +0x20
    ] {
        out.extend(word.to_le_bytes());
    }
    out
}

/// `0xae9330` -> `0xae1790`: 64-bit slot-index bloom `u64`, count, tag array.
/// The bloom bit is `(tag >> 22) & 63` (verified on the four live groups of
/// join loop 2, including the nine-member group at slot 18976).
pub(super) fn unit_group_bytes(tags: &[u32]) -> Result<Vec<u8>, String> {
    let mut mask = 0u64;
    for &tag in tags {
        mask |= 1u64 << ((tag >> 22) & 63);
    }
    let mut out = Vec::with_capacity(12 + 4 * tags.len());
    out.extend(mask.to_le_bytes());
    out.extend(u32::try_from(tags.len()).map_err(|_| "Galaxy VM CRC: unit group exceeds u32")?.to_le_bytes());
    for &tag in tags {
        out.extend(tag.to_le_bytes());
    }
    Ok(out)
}

/// `0xae92f0`: four filter words.
pub(super) fn unit_filter_bytes(words: &[u32; 4]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// `0xae90e0`: `[+0x10, +0x14]`.
pub(super) fn unit_ref_bytes(first: u32, second: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(8);
    out.extend(first.to_le_bytes());
    out.extend(second.to_le_bytes());
    out
}

/// Build the exact `+68` byte sequence of an object.
pub(super) fn object_bytes(
    handle: u32,
    object: &Object,
    runtime: &Runtime<'_, ReplayNativeWorld<'_>>,
) -> Result<Vec<u8>, String> {
    let world = runtime.world();
    match object {
        Object::AbilityCommand { catalog, index } => {
            let link = if catalog.is_empty() {
                None
            } else {
                Some(world.crc_catalog_link("Abil", catalog).ok_or_else(|| {
                    format!("Galaxy VM CRC: ability catalog {catalog:?} has no link order index")
                })?)
            };
            Ok(ability_command_bytes(link, *index))
        }
        Object::Actor(_) => Ok(Vec::new()),
        Object::Bank => {
            let (_, player, name) = world
                .crc_bank_keys()
                .into_iter()
                .find(|(bank_handle, _, _)| *bank_handle == handle)
                .ok_or_else(|| format!("Galaxy VM CRC: bank handle {handle:#x} has no BankLoad key"))?;
            bank_bytes(key_hash(name.as_bytes()), player)
        }
        Object::PlayerGroup(mask) => Ok(u32::from(*mask).to_le_bytes().to_vec()),
        Object::Point([x, y]) => {
            let id = world.crc_point_id(handle).unwrap_or(0);
            Ok(point_bytes(id, *x, *y, 0, 0))
        }
        Object::PointWithFacing { position: [x, y, z], facing } => {
            let id = world.crc_point_id(handle).unwrap_or(0);
            Ok(point_bytes(id, *x, *y, *facing, *z))
        }
        Object::MapRegion(id) => {
            let region = world
                .startup()
                .crc_region(*id)
                .ok_or_else(|| format!("Galaxy VM CRC: map region {id} is absent from startup"))?;
            let name = world.startup().crc_region_name(*id).unwrap_or("");
            region_bytes(
                *id,
                key_hash(name.as_bytes()),
                region.crc_color(),
                [0, 0],
                &region.crc_shapes(),
            )
        }
        Object::MapBounds(bounds) => region_bytes(
            0,
            key_hash(b""),
            [0; 4],
            [0, 0],
            &[(false, 0, bounds.map(|value| value as u32))],
        ),
        Object::CircleRegion { center: [x, y], radius } => region_bytes(
            0,
            key_hash(b""),
            [0; 4],
            [0, 0],
            &[(false, 1, [*x as u32, *y as u32, *radius as u32, 0])],
        ),
        Object::TextLiteral(_) | Object::ExternalText(_) | Object::TextParts(_)
        | Object::FixedText { .. } | Object::TextExpression { .. } => Ok(Vec::new()),
        Object::String(text) => Ok(string_bytes(text)),
        Object::SoundLink { catalog, .. } => {
            let link = if catalog.is_empty() {
                None
            } else {
                Some(world.crc_catalog_link("Sound", catalog).ok_or_else(|| {
                    format!("Galaxy VM CRC: sound catalog {catalog:?} has no link order index")
                })?)
            };
            Ok(sound_link_bytes(link))
        }
        Object::SoundPlayback { id, catalog, stopped, players } => Err(format!(
            "Galaxy VM CRC: needs 0x{MISSING_SOUND_PLAYBACK:x} SoundPlayback fields \
             (+a4 volume, +ac..+ae mode, +bc..+d0 state) for handle {handle:#x} \
             (id={id}, catalog={catalog:?}, stopped={stopped}, players={players:#x})"
        )),
        Object::Timer(timer) => {
            let (duration, elapsed, last, periodic, paused, expired) = timer.crc_fields();
            let (event_timer, clock) = timer.crc_event_and_clock();
            Ok(timer_bytes(
                duration, elapsed, last, periodic, paused, expired,
                event_timer, clock, runtime.crc_game_time(),
            ))
        }
        Object::UnitFilter(words) => Ok(unit_filter_bytes(words)),
        Object::UnitGroup(tags) => unit_group_bytes(tags),
        Object::UnitRefUnit(unit) => Ok(unit_ref_bytes(*unit, u32::MAX)),
        Object::UnitRefVariable(name) => {
            let offset = runtime.crc_unit_variable(name).ok_or_else(|| {
                format!("Galaxy VM CRC: needs 0x{MISSING_UNIT_VARIABLE:x} offset for unit reference variable {name:?}")
            })?;
            Ok(unit_ref_bytes(0, offset))
        }
        other => Err(format!("Galaxy VM CRC: no class serializer for {other:?} handle {handle:#x}")),
    }
}

/// Reconstruct `0x1ff5df0` from live `Objects` (slots 2..next, including free
/// entries and retained stale `+2` links).
pub(super) fn handle_table(
    runtime: &Runtime<'_, ReplayNativeWorld<'_>>,
) -> Result<HandleTable, String> {
    let objects = runtime.objects();
    let (next, free, live) = objects.crc_table();
    let mut live_by_slot: BTreeMap<u16, (u32, u16, &Object)> = BTreeMap::new();
    for (handle, refs, object) in live {
        let slot = u16::try_from(handle & 0xffff).map_err(|_| "Galaxy handle slot exceeds u16")?;
        live_by_slot.insert(slot, (handle, refs, object));
    }
    let mut free_by_slot: BTreeMap<u16, u16> = BTreeMap::new();
    for &(slot, next_generation) in free {
        free_by_slot.insert(slot, next_generation);
    }
    let mut slots = Vec::with_capacity(next.saturating_sub(2) as usize);
    let mut live_count = 0;
    let mut free_count = 0;
    for slot in 2..next {
        let slot_u16 = u16::try_from(slot).map_err(|_| "Galaxy handle slot index exceeds u16")?;
        let link = objects.crc_slot_link(slot_u16);
        if let Some(&(handle, refs, object)) = live_by_slot.get(&slot_u16) {
            let flag = object_kind(object)?;
            let body = object_bytes(handle, object, runtime)?;
            let generation = u16::try_from(handle >> 16).map_err(|_| "Galaxy handle generation exceeds u16")?;
            slots.push(HandleRecord { header: [generation, link, refs], flag, body: Some(body) });
            live_count += 1;
        } else if let Some(&next_generation) = free_by_slot.get(&slot_u16) {
            // `Objects::free` stores the generation the next allocation will
            // assign; the engine slot (`+0`) still holds the current one.
            slots.push(HandleRecord {
                header: [next_generation.wrapping_sub(1), link, 0],
                flag: 0xff,
                body: None,
            });
            free_count += 1;
        } else {
            return Err(format!(
                "Galaxy VM CRC: handle slot {slot} is neither live nor on the free stack"
            ));
        }
    }
    // Both live and free slots from the Objects list must be represented.
    if live_by_slot.len() != live_count || free_by_slot.len() != free_count {
        return Err("Galaxy VM CRC: handle slot outside table count".into());
    }
    Ok(HandleTable {
        at_10000c: 0,
        at_100000: objects.crc_free_head(),
        slots,
        live: live_count,
        free: free_count,
    })
}

/// Header + slot metadata stream (`VmHandles` without virtual `+68` bodies)
/// for verifying the allocator reconstruction against a probe.
pub(super) fn slot_metadata(runtime: &Runtime<'_, ReplayNativeWorld<'_>>) -> Result<(Vec<u8>, u32, usize, usize), String> {
    let objects = runtime.objects();
    let (next, free, live) = objects.crc_table();
    let mut live_by_slot: BTreeMap<u16, (u32, u16, &Object)> = BTreeMap::new();
    for (handle, refs, object) in live {
        let slot = u16::try_from(handle & 0xffff).map_err(|_| "Galaxy handle slot exceeds u16")?;
        live_by_slot.insert(slot, (handle, refs, object));
    }
    let mut free_by_slot: BTreeMap<u16, u16> = BTreeMap::new();
    for &(slot, generation) in free {
        free_by_slot.insert(slot, generation);
    }
    let mut bytes = Vec::new();
    bytes.extend(0u32.to_le_bytes());
    bytes.extend(next.to_le_bytes());
    bytes.extend(objects.crc_free_head().to_le_bytes());
    let mut live_count = 0;
    let mut free_count = 0;
    for slot in 2..next {
        let slot_u16 = u16::try_from(slot).map_err(|_| "Galaxy handle slot index exceeds u16")?;
        let link = objects.crc_slot_link(slot_u16);
        if let Some(&(handle, refs, object)) = live_by_slot.get(&slot_u16) {
            let flag = object_kind(object)?;
            let generation = u16::try_from(handle >> 16).map_err(|_| "Galaxy handle generation exceeds u16")?;
            for value in [generation, link, refs] { bytes.extend(value.to_le_bytes()); }
            bytes.push(flag);
            live_count += 1;
        } else if let Some(&generation) = free_by_slot.get(&slot_u16) {
            for value in [generation.wrapping_sub(1), link, 0] { bytes.extend(value.to_le_bytes()); }
            bytes.push(0xff);
            free_count += 1;
        } else {
            return Err(format!("handle slot {slot} missing from live and free lists"));
        }
    }
    Ok((bytes, objects.crc_free_head(), live_count, free_count))
}

/// Live diagnostic for the handle table (`TANK_DBG_LIVE`).
pub(super) fn diagnostic(
    runtime: &Runtime<'_, ReplayNativeWorld<'_>>,
) -> serde_json::Value {
    let objects = runtime.objects();
    let (next, free, live) = objects.crc_table();
    let mut base = serde_json::json!({
        "handleNext": next,
        "handleFreeHead": objects.crc_free_head(),
        "handleFree": free.len(),
        "handleLive": live.count(),
    });
    match slot_metadata(runtime) {
        Ok((bytes, head, live_count, free_count)) => {
            let crc = crc_bytes(!0, &bytes);
            base["slotsCrc"] = serde_json::json!(crc);
            base["slotsLive"] = serde_json::json!(live_count);
            base["slotsFree"] = serde_json::json!(free_count);
            base["slotsHead"] = serde_json::json!(head);
            if let Ok(path) = std::env::var("TANK_DBG_C4_DUMP") {
                let _ = std::fs::write(path, &bytes);
            }
        }
        Err(error) => base["slotsError"] = serde_json::json!(error),
    }
    match handle_table(runtime) {
        Ok(table) => {
            base["handleBodies"] = serde_json::json!(format!(
                "{} live bodies, {} free", table.live, table.free
            ));
        }
        Err(error) => base["handleBodyError"] = serde_json::json!(error),
    }
    base
}

/// Compute word `0x0c4` from the live runtime.  Fails closed with the exact
/// remaining VM inputs; see the module comment.
pub(super) fn checksum(
    runtime: &Runtime<'_, ReplayNativeWorld<'_>>,
) -> Result<u32, String> {
    // Keep the handle table serializer exercised so diagnostics surface unknown
    // classes and stale free links; the engine object pool/roots are the
    // remaining blockers for a complete word.
    let handles = handle_table(runtime);
    let handle_note = match &handles {
        Ok(table) => format!(
            "handle table reconstructed ({} live, {} free, free head {})",
            table.live, table.free, table.at_100000
        ),
        Err(error) => format!("handle table unavailable: {error}"),
    };
    Err(format!(
        "Galaxy VM CRC: needs 0x{MISSING_ROOTS:x} eight root VM objects and \
         0x{MISSING_OBJECT_POOL:x} VM state pool (capacity slots beyond limit \
         hold allocator garbage; engine bytecode PC/stack layout differs from \
         the standalone compiler); {handle_note}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn ability_bank_and_point_bytes_match_probe_records() {
        assert_eq!(hex(&ability_command_bytes(Some(24), 3)), "180003");
        assert_eq!(hex(&ability_command_bytes(Some(0x1234), 0x45)), "341245");
        assert_eq!(hex(&ability_command_bytes(None, 0)), "ffff00");
        assert_eq!(hex(&bank_bytes(0xdf77_6804, 1).unwrap()), "046877df01");
        assert_eq!(hex(&bank_bytes(0xdf77_6804, 10).unwrap()), "046877df0a");
        assert_eq!(
            hex(&point_bytes(1, 452608, 260096, -12329, 0)),
            "0100000000e8060000f80300d7cfffff00000000"
        );
    }

    #[test]
    fn region_bytes_match_probe_records() {
        let shapes = [(false, 0u8, [0x31400, 0x3d5d2, 0x52c00, 0x5fa31])];
        let bytes = region_bytes(12, 0x8fe0_f866, [0; 4], [0, 0], &shapes).unwrap();
        assert_eq!(
            hex(&bytes),
            "0c00000066f8e08f0000000000000000000000000100000000010000000000000000140300d2d50300002c050031fa0500"
        );
        let bytes = region_bytes(0, 0x1827_3645, [0; 4], [0, 0], &[(false, 1, [495001, 680345, 12288, 0])]).unwrap();
        assert_eq!(
            hex(&bytes),
            "000000004536271800000000000000000000000001000000010100000000000000998d070099610a0000300000"
        );
        // BGRA color from XML `255,255,128,0` -> `0xffff8000` in the raw stream.
        let bytes = region_bytes(17, 0, [0, 128, 255, 255], [0, 0], &[]).unwrap();
        assert_eq!(&bytes[8..12], &[0, 128, 255, 255]);
    }

    #[test]
    fn timer_bytes_match_probe_patterns() {
        // Fresh TimerCreate, game time 512.
        assert_eq!(
            hex(&timer_bytes(0, 0, None, false, true, false, false, 1, 512)),
            "0001010000000000000000000000020000"
        );
        // Periodic event timer, duration 256, game time 512.
        assert_eq!(
            hex(&timer_bytes(256, 0, Some(512), true, false, false, true, 0, 512)),
            "0100000001000000000001000000020000"
        );
        // Non-periodic TimerStart, duration 32768, game time 768.
        assert_eq!(
            hex(&timer_bytes(32768, 0, Some(768), false, false, false, false, 0, 768)),
            "0000000000000000000080000000030000"
        );
    }

    #[test]
    fn unit_group_and_filter_bytes_match_probe_records() {
        assert_eq!(hex(&unit_group_bytes(&[]).unwrap()), "000000000000000000000000");
        let tags = [0x0d00_0001, 0x0d40_0001];
        assert_eq!(
            hex(&unit_group_bytes(&tags).unwrap()),
            "0000000000003000020000000100000d0100400d"
        );
        let mut group = [0u64; 1];
        let nine = [0x13c0_0001, 0x4000_0001, 0x2f40_0001, 0x0d40_0001, 0x2f80_0001,
                    0x3900_0001, 0x1780_0001, 0x37c0_0001, 0x1580_0001];
        for &tag in &nine { group[0] |= 1u64 << ((tag >> 22) & 63); }
        assert_eq!(group[0], 0x6020_0010_c040_8001);
        assert_eq!(hex(&unit_filter_bytes(&[0x8000_0000, 0, 0, 0])), "00000080000000000000000000000000");
        assert_eq!(hex(&unit_ref_bytes(0, u32::MAX)), "00000000ffffffff");
        assert_eq!(hex(&string_bytes("x")).len(), 10);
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
