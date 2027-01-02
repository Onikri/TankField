//! Rebuild `.hsim` frames from pure-world tick snapshots and fold the
//! playback client checksum (`0x132cc20` / `hots_replay_core::sync_checksum`).

use crate::Probe;
use hots_formats::stormreplay::{HsimUnit, ReplayEvent};
use hots_hsim::{HsimWriter, UnitRecord};
use hots_replay_core::sync_checksum::{
    GameObjectSync, PlaybackSync, ReplayMessage, SyncRecord,
    ClientSync,
};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingLoopZero {
    Empty,
    LoopZero,
}

pub struct FrameOutput {
    pub loop_: u32,
    pub checksum: u32,
    pub units: usize,
    pub checksum_error: Option<String>,
}

pub struct HsimBuild {
    pub frames: Vec<FrameOutput>,
    pub bytes: Vec<u8>,
    pub variant: u32,
}

fn parse_game_sync(value: &Value) -> Option<GameObjectSync> {
    Some(GameObjectSync {
        field_0: u32::try_from(value["field0"].as_u64()?).ok()?,
        field_4: u32::try_from(value["field4"].as_u64()?).ok()?,
        field_c: u32::try_from(value["fieldc"].as_u64()?).ok()?,
        value_14: u32::try_from(value["value14"].as_u64()?).ok()?,
        global: u32::try_from(value["global"].as_u64()?).ok()?,
    })
}

fn game_sync_from_tick(tick: &Value) -> Option<GameObjectSync> {
    let raw = tick["state"]["game"]["words"].as_array()?;
    let word = |index: usize| raw.get(index)?.as_u64().map(|value| value as u32);
    Some(GameObjectSync {
        field_0: 98785,
        field_4: word(1)?,
        field_c: word(3)?,
        value_14: word(5)?,
        global: 0,
    })
}

fn replay_messages(probe: &Probe) -> Result<(Vec<ReplayMessage>, BTreeMap<u32, Vec<ReplayMessage>>), Box<dyn std::error::Error>> {
    let mut by_loop: BTreeMap<u32, Vec<ReplayMessage>> = BTreeMap::new();
    let mut loop_zero = Vec::new();
    for batch in probe.bundle.replay.game_ticks(&probe.bundle.schema)? {
        let batch = batch?;
        let mut messages = Vec::new();
        for event in &batch.events {
            if let Some(message) = ReplayEvent::replay_message(event) {
                messages.push(message);
            }
        }
        if batch.game_loop == 0 {
            loop_zero = messages;
        } else {
            by_loop.insert(batch.game_loop, messages);
        }
    }
    Ok((loop_zero, by_loop))
}

fn checksum_series(
    startup: &ClientSync,
    initial_game: &GameObjectSync,
    loop_zero: &[ReplayMessage],
    by_loop: &BTreeMap<u32, Vec<ReplayMessage>>,
    ticks: &[Value],
    pending_loop_zero: PendingLoopZero,
) -> Vec<(u32, Result<u32, String>)> {
    let pending = match pending_loop_zero {
        PendingLoopZero::Empty => Vec::new(),
        PendingLoopZero::LoopZero => loop_zero.to_vec(),
    };
    let mut playback = PlaybackSync::new(
        startup.clone(),
        SyncRecord::playback(initial_game),
        pending,
    );
    let mut out = Vec::new();
    for tick in ticks {
        let Some(loop_) = tick["loop"].as_u64().map(|value| value as u32) else { continue };
        let Some(game) = game_sync_from_tick(tick) else {
            out.push((loop_, Err("tick has no game object words".into())));
            continue;
        };
        let messages = by_loop.get(&loop_).map(Vec::as_slice).unwrap_or(&[]);
        match playback.frame(messages, &game) {
            Ok(sum) => out.push((loop_, Ok(sum))),
            Err(error) => out.push((loop_, Err(error.to_string()))),
        }
    }
    out
}

pub struct TypeMap {
    by_name: BTreeMap<String, u32>,
}

impl TypeMap {
    /// Load a `snapshot_host`/`replay_simulate` `*.hsim.types.json` table
    /// (`{"id": "unitTypeCatalogName"}`) and invert it by name.
    pub fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let raw: BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut by_name = BTreeMap::new();
        for (id, name) in raw {
            if let Ok(id) = id.parse::<u32>() {
                by_name.entry(name).or_insert(id);
            }
        }
        Ok(Self { by_name })
    }

    pub fn id(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }
}

fn unit_record(unit: &HsimUnit, types: Option<&TypeMap>) -> UnitRecord {
    UnitRecord {
        index: unit.index,
        flags: unit.flags,
        tag: unit.tag,
        type_id: types.map_or(unit.type_id.map(u32::from), |map| map.id(&unit.type_name)).unwrap_or(0xFFFF_FFFF),
        player: unit.player,
        control_player: unit.control_player,
        movement_state: unit.movement_state,
        padding: 0,
        x: unit.x,
        y: unit.y,
        z: unit.z,
        facing: unit.facing,
        vx: unit.vx,
        vy: unit.vy,
        life_max: unit.life_max,
        life_damage: unit.life_damage,
        shield_max: unit.shield_max,
        shield_damage: unit.shield_damage,
        energy_max: unit.energy_max,
        energy: unit.energy,
    }
}

/// Build the `.hsim` stream from the collected tick snapshots.
///
/// `seed_previous` is the frame-object checksum `+0xa13c4` already present
/// before the first replay frame. A fresh `ClientSync` starts at `0xFFFFFFFF`;
/// the `w30longj` snapshot carried a stale value (`0x91870E51`) from the host
/// snapshot, so passing it reproduces the reference frame checksums from loop 2.
pub fn build_hsim(
    probe: &Probe,
    types: Option<&TypeMap>,
    pending_loop_zero: PendingLoopZero,
    seed_previous: Option<u32>,
    debug_checksums: bool,
) -> Result<HsimBuild, Box<dyn std::error::Error>> {
    let ticks = &probe.run.ticks;
    let Some(first_tick) = ticks.first() else {
        return Ok(HsimBuild { frames: Vec::new(), bytes: Vec::new(), variant: 14 });
    };
    let initial_game = parse_game_sync(&first_tick["initialGame"])
        .ok_or("loop 1 tick has no initialGame snapshot")?;
    let (loop_zero, by_loop) = replay_messages(probe)?;
    let seed = seed_previous.unwrap_or(probe.startup_client.previous);

    let direct = checksum_series(
        &probe.startup_client,
        &initial_game,
        &loop_zero,
        &by_loop,
        ticks,
        pending_loop_zero,
    );
    if debug_checksums {
        eprintln!("startup_client = {:?}", probe.startup_client);
        eprintln!("initial_game = {:?}", initial_game);
        eprintln!(
            "seed_previous = {seed:08x} loop_zero_messages={} loop1_messages={}",
            loop_zero.len(),
            by_loop.get(&1).map_or(0, Vec::len)
        );
        let head: Vec<_> = direct
            .iter()
            .take(5)
            .map(|(loop_, sum)| {
                (
                    *loop_,
                    sum.as_ref()
                        .map(|value| format!("{value:08x}"))
                        .unwrap_or_else(|error| format!("err:{error}")),
                )
            })
            .collect();
        eprintln!("fold from startup state: {head:?}");
    }

    // Snapshot-host frame 1 is emitted before any fold: its checksum is the
    // existing `+0xa13c4` (`seed`). Frame 2 is the first fold, which consumes
    // the record of loop 1 and the client state after loop 1's messages.
    let pending = match pending_loop_zero {
        PendingLoopZero::Empty => Vec::new(),
        PendingLoopZero::LoopZero => loop_zero.clone(),
    };
    let mut playback = PlaybackSync::new(
        probe.startup_client.clone(),
        SyncRecord::playback(&initial_game),
        pending,
    );
    let mut chosen = Vec::new();
    for tick in ticks {
        let Some(loop_) = tick["loop"].as_u64().map(|value| value as u32) else { continue };
        let Some(game) = game_sync_from_tick(tick) else {
            chosen.push((loop_, Err("tick has no game object words".into())));
            continue;
        };
        let messages = by_loop.get(&loop_).map(Vec::as_slice).unwrap_or(&[]);
        let sum = match playback.frame(messages, &game) {
            Ok(sum) => {
                if loop_ == 1 {
                    playback.client.previous = seed;
                    Ok(seed)
                } else {
                    Ok(sum)
                }
            }
            Err(error) => Err(error.to_string()),
        };
        chosen.push((loop_, sum));
    }

    let mut bytes = Vec::new();
    let mut frames = Vec::new();
    {
        let mut writer = HsimWriter::new(&mut bytes, 14)?;
        for (tick, (loop_, sum)) in ticks.iter().zip(chosen.iter()) {
            let Some(units_value) = tick.get("hsimUnits").cloned() else { continue };
            let units: Vec<HsimUnit> = serde_json::from_value(units_value)?;
            let records: Vec<UnitRecord> = units.iter().map(|unit| unit_record(unit, types)).collect();
            let (checksum, checksum_error) = match sum {
                Ok(value) => (*value, None),
                Err(error) => (0, Some(error.clone())),
            };
            writer.push_frame(
                loop_.wrapping_shl(8),
                checksum,
                0,
                &UnitRecord::encode_all(&records),
            )?;
            frames.push(FrameOutput {
                loop_: *loop_,
                checksum,
                units: records.len(),
                checksum_error,
            });
        }
        writer.finish_with(
            frames.last().map_or(0, |frame| frame.loop_.wrapping_shl(8)),
            1,
        )?;
    }
    Ok(HsimBuild { frames, bytes, variant: 14 })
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
