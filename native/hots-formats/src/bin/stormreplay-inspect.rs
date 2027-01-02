use hots_formats::stormreplay::{
    EventStream, ReplayError, ReplaySchema, SchemaPolicy, StormReplay, SyncCheckpoint, WireError,
};
use serde::Serialize;
use serde_json::{json, Value};
use hots_replay_core::sync_checksum::{
    client_tables, fold16, user_mask, ClientSync, MapPlayer, GameObjectSync, PlaybackSync, ReplayMessage, SyncRecord,
};
use std::{
    collections::BTreeMap,
    error::Error,
    fs::File,
    io::{self, BufReader, Write},
    path::{Path, PathBuf},
};

const USAGE: &str = "Usage: stormreplay-inspect REPLAY.StormReplay SCHEMA.json \
    [--compatibility-probe] [--unknown PATH] [--verify-sync RUN.hsim.sync.json] [--verify-stream RUN.hsim] \
    [--verify-messages RUN.records.jsonl] [--startup-exe GAME.exe] [--stormmap MAP.stormmap]     [--dump-game-events FROM THROUGH]";

const COMPACT_CHECKSUM_MESSAGE: u32 = 0x40002;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct StreamReport {
    events: usize,
    typed_commands: usize,
    last_game_loop: Option<u32>,
    bits: usize,
    event_counts: BTreeMap<String, usize>,
}

fn inspect(
    replay: &StormReplay,
    schema: &ReplaySchema,
    stream: EventStream,
    unknown: &mut Vec<Value>,
) -> Result<StreamReport, Box<dyn Error>> {
    let mut report = StreamReport::default();
    for decoded in replay.events(schema, stream)? {
        let event = match decoded {
            Ok(event) => event,
            Err(error) => {
                match &error {
                    ReplayError::UnknownEvent {
                        stream,
                        event_id,
                        game_loop,
                        bit_offset,
                    } => unknown.push(json!({
                        "stream": stream, "eventId": event_id,
                        "gameLoop": game_loop, "bitOffset": bit_offset,
                    })),
                    ReplayError::Event {
                        stream,
                        game_loop,
                        bit_offset,
                        source: WireError::Choice(tag),
                    } => unknown.push(json!({
                        "stream": stream, "choiceTag": tag,
                        "gameLoop": game_loop, "bitOffset": bit_offset,
                    })),
                    _ => {}
                }
                return Err(error.into());
            }
        };
        match event.game_command() {
            Ok(Some(_)) => report.typed_commands += 1,
            Ok(None) => {}
            Err(error) => {
                unknown.push(json!({
                    "stream": event.stream, "eventId": event.event_id,
                    "name": event.name, "gameLoop": event.game_loop,
                    "bitOffset": event.bit_offset, "reason": error.to_string(),
                }));
                return Err(error.into());
            }
        }
        report.events += 1;
        report.last_game_loop = Some(event.game_loop);
        report.bits += event.bit_length;
        *report
            .event_counts
            .entry(event.name.to_owned())
            .or_default() += 1;
    }
    Ok(report)
}

fn write_unknown(path: &Path, unknown: &[Value]) -> Result<(), Box<dyn Error>> {
    let mut file = File::create(path)?;
    serde_json::to_writer_pretty(&mut file, unknown)?;
    writeln!(file)?;
    Ok(())
}

fn verify_sync(checkpoints: &[SyncCheckpoint], path: &Path) -> Result<(), Box<dyn Error>> {
    if checkpoints.is_empty() {
        return Err("replay.sync.events contains no compact checksums".into());
    }

    // The run log stores tuples of (loop, message type, recorded checksum, computed checksum).
    let rows: Vec<(u32, u32, u32, u32)> =
        serde_json::from_reader(BufReader::new(File::open(path)?))?;
    if checkpoints.len() != rows.len() {
        return Err(format!(
            "expected {} compact checksum rows, got {}",
            checkpoints.len(),
            rows.len(),
        )
        .into());
    }

    for (checkpoint, (game_loop, message, recorded, computed)) in checkpoints.iter().zip(rows) {
        let expected = u32::from(checkpoint.checksum);
        if checkpoint.game_loop != game_loop || message != COMPACT_CHECKSUM_MESSAGE {
            return Err(format!(
                "expected compact checksum at tick {}, got message 0x{message:x} at tick {game_loop}",
                checkpoint.game_loop,
            )
            .into());
        }
        if expected != recorded || expected != computed {
            return Err(format!(
                "checksum mismatch at tick {game_loop}: replay 0x{expected:04x}, log recorded 0x{recorded:04x}, log computed 0x{computed:04x}",
            )
            .into());
        }
    }
    Ok(())
}

/// [сессия sim-host, 2026-12-02] Compare a sim-host stream (`.hsim`, `decomp/scripts/snapshot_host.py`) with the
/// replay's compact checksums: every frame holds the state checksum (frame object `+0xa13c4`, `0x132cc20`) and the
/// game's desync flag (`+0x79`); the game compares `(cs >> 16) ^ cs` with checkpoint K in the frame that then runs
/// step K + 1 (`0x132a7a0`). Returns (checkpoints compared, frames, frames with the desync flag).
fn verify_stream(checkpoints: &[SyncCheckpoint], path: &Path) -> Result<(usize, usize, usize), Box<dyn Error>> {
    let data = std::fs::read(path)?;
    let word = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?)) };
    if data.get(..8) != Some(b"HSIM1\0\0\0".as_slice()) {
        return Err("not a sim-host stream".into());
    }
    let record = word(12).ok_or("short header")? as usize;
    let mut checksums = BTreeMap::new();
    let mut flagged = 0;
    let mut at = 20;
    while let Some(magic) = word(at) {
        if magic != 0x4D49_5346 {
            break; // end record (0x444E4546) or torn tail
        }
        let (Some(time), Some(checksum), Some(flags), Some(count)) =
            (word(at + 4), word(at + 8), word(at + 12), word(at + 16))
        else {
            break;
        };
        checksums.insert(time >> 8, checksum);
        flagged += usize::from(flags & 1 != 0);
        at += 20 + count as usize * record;
    }
    for checkpoint in checkpoints {
        // the frame computes the checksum before its step (0x132b3b4, then the step at 0x132b474): the stream frame
        // of loop L holds the checksum of the state after loop L - 1, which the game compared with checkpoint L - 1
        let checksum = checksums
            .get(&(checkpoint.game_loop + 1))
            .ok_or_else(|| format!("no frame for checkpoint at tick {}", checkpoint.game_loop))?;
        let fold = ((checksum >> 16) ^ checksum) & 0xFFFF;
        if fold != u32::from(checkpoint.checksum) {
            return Err(format!(
                "checksum mismatch at tick {}: replay 0x{:04x}, stream 0x{fold:04x}",
                checkpoint.game_loop, checkpoint.checksum
            )
            .into());
        }
    }
    Ok((checkpoints.len(), checksums.len(), flagged))
}

/// [сессия sim-host, 2026-12-03] Replay playback sums from the replay file, checked against the original client
/// (`snapshot_host.py --sync-records <jsonl>`: per frame the client fields from `+0xa13b0`, the message list of
/// `+0xbfdd8` as [player +0x21, +0x22, tick +0x24, 0x1351cb0, ...], the game object words and the sum `+0xa13c4`).
/// The first frame of the log gives the starting state ([`PlaybackSync`]); every later frame is computed from the
/// replay's game events of its loop and that frame's game object words only, then compared with:
/// - the executed messages (same players and `0x1351cb0`, in order);
/// - the game's sum and its client fields after the frame;
/// - the replay's own compact checksum: frame L's sum folded equals checkpoint L - 1 (`0x132a7a0`).
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct MessagesReport {
    frames: usize,
    messages: usize,
    sums: usize,
    replay_checkpoints: usize,
    /// [сессия sim-host, 2026-12-03] the first record's user mask `+0xa13b8` equals the one derived from
    /// `replay.initData` (`user_mask`)
    user_mask_from_init_data: bool,
    /// the first record's lobby hash `+0xa13b0` equals `lobby_hash` of `replay.initData`
    lobby_hash_from_init_data: bool,
    /// the first record's tables `+0xa13c8..+0xa13f8` equal those derived from `replay.initData` and the map's
    /// MapInfo player list (`client_tables`); `None` without `--stormmap`
    client_tables_from_init_data_and_map: Option<bool>,
}

fn verify_messages(
    replay: &StormReplay,
    schema: &ReplaySchema,
    checkpoints: &[SyncCheckpoint],
    path: &Path,
    map_players: Option<&[MapPlayer]>,
) -> Result<MessagesReport, Box<dyn Error>> {
    let mut by_loop: BTreeMap<u32, Vec<ReplayMessage>> = BTreeMap::new();
    for tick in replay.game_ticks(schema)? {
        let tick = tick?;
        if tick.events.is_empty() {
            continue;
        }
        let messages = tick.events.iter()
            .map(|event| event.replay_message().ok_or("game event without a user id"))
            .collect::<Result<_, _>>()?;
        by_loop.insert(tick.game_loop, messages);
    }
    let checkpoint_at: BTreeMap<u32, u16> = checkpoints.iter().map(|c| (c.game_loop, c.checksum)).collect();
    let hex = |text: &str| -> Result<Vec<u8>, Box<dyn Error>> {
        (0..text.len())
            .step_by(2)
            .map(|i| Ok(u8::from_str_radix(text.get(i..i + 2).ok_or("odd hex")?, 16)?))
            .collect()
    };
    let word = |bytes: &[u8], at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    let mut report = MessagesReport::default();
    let mut sync: Option<PlaybackSync> = None;
    for line in std::fs::read_to_string(path)?.lines() {
        let record: Value = serde_json::from_str(line)?;
        let (Some(game_loop), Some(client), Some(nodes), Some(game), Some(sum)) = (
            record["loop"].as_u64(),
            record["client"].as_str(),
            record["nodes"].as_array(),
            record["game"].as_str(),
            record["checksum"].as_u64(),
        ) else {
            continue;
        };
        let (game_loop, sum) = (game_loop as u32, sum as u32);
        let events = by_loop.get(&game_loop).cloned().unwrap_or_default();
        let executed: Vec<(u64, u64, u64)> = nodes
            .iter()
            .map(|n| (n[0].as_u64().unwrap_or(0), n[2].as_u64().unwrap_or(0), n[3].as_u64().unwrap_or(0)))
            .collect();
        let expected: Vec<(u64, u64, u64)> = events
            .iter()
            .filter(|m| !m.is_user_session())
            .map(|m| (u64::from(m.user_id), u64::from(m.game_loop), u64::from(m.payload_crc)))
            .collect();
        if executed != expected {
            return Err(format!("frame {game_loop}: replay events {expected:x?}, executed {executed:x?}").into());
        }
        let game = hex(game)?;
        let game = GameObjectSync {
            field_0: word(&game, 0),
            field_4: word(&game, 4),
            field_c: word(&game, 0xc),
            value_14: record["plain14"].as_u64().ok_or("plain14")? as u32,
            global: record["extra"].as_u64().ok_or("extra")? as u32,
        };
        let client = ClientSync::from_raw(
            &hex(client)?,
            events.iter().filter(|m| !m.is_user_session()).map(|&m| m.into()).collect(),
        )
            .ok_or("short client fields")?;
        match &mut sync {
            None => {
                let slots = replay.lobby_slots()?;
                // [сессия sim-host, 2026-12-03] the game-start values, then the user leaves and joins up to the first
                // record's loop (executed in their own frames, `PlaybackSync::frame`)
                let after_sessions = |players: [u8; 2], tables: [u8; 48]| -> Result<ClientSync, Box<dyn Error>> {
                    let mut start = ClientSync { players, slots: tables, messages: Vec::new(), ..client.clone() };
                    for message in by_loop.range(..=game_loop).flat_map(|(_, m)| m).filter(|m| m.is_user_session()) {
                        start.execute(message)?;
                    }
                    Ok(start)
                };
                report.user_mask_from_init_data = client.players == after_sessions(user_mask(&slots), client.slots)?.players;
                report.lobby_hash_from_init_data = client.session_hash == replay.lobby_hash;
                if let Some(players) = map_players {
                    let (mask, tables) = client_tables(&slots, players).map_err(|e| format!("{e:?}"))?;
                    let start = after_sessions(mask, tables)?;
                    report.client_tables_from_init_data_and_map =
                        Some(start.players == client.players && start.slots == client.slots);
                }
                sync = Some(PlaybackSync::new(client, SyncRecord::playback(&game), events.clone()));
            }
            Some(state) => {
                if state.next_loop() != game_loop {
                    return Err(format!("frame {game_loop} follows frame {}", state.client.tick).into());
                }
                let computed = state.frame(&events, &game)?;
                if computed != sum || state.client != client {
                    return Err(format!(
                        "frame {game_loop}: sum 0x{sum:08x}, from the replay 0x{computed:08x} (client fields equal: {})
                         game   {:x?}
replay {:x?}",
                        state.client == client,
                        client,
                        state.client
                    )
                    .into());
                }
                report.sums += 1;
                if let Some(&checkpoint) = checkpoint_at.get(&(game_loop - 1)) {
                    if fold16(computed) != checkpoint {
                        return Err(format!(
                            "frame {game_loop}: replay checkpoint 0x{checkpoint:04x}, computed 0x{:04x}",
                            fold16(computed)
                        )
                        .into());
                    }
                    report.replay_checkpoints += 1;
                }
            }
        }
        report.frames += 1;
        report.messages += events.len();
    }
    Ok(report)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let replay_path = args.next().ok_or(USAGE)?;
    let schema_path = args.next().ok_or(USAGE)?;
    let mut policy = SchemaPolicy::Exact;
    let mut unknown_path = None;
    let mut verify_sync_path = None;
    let mut verify_stream_path = None;
    let mut verify_messages_path = None;
    let mut stormmap_path = None;
    let mut startup_exe = None;
    let mut dump_events: Option<(u32, u32)> = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--compatibility-probe") => policy = SchemaPolicy::CompatibilityProbe,
            Some("--unknown") if unknown_path.is_none() => {
                unknown_path = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--verify-sync") if verify_sync_path.is_none() => {
                verify_sync_path = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--verify-stream") if verify_stream_path.is_none() => {
                verify_stream_path = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--verify-messages") if verify_messages_path.is_none() => {
                verify_messages_path = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--stormmap") if stormmap_path.is_none() => {
                stormmap_path = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--dump-game-events") if dump_events.is_none() => {
                let mut loop_arg = || -> Result<u32, Box<dyn Error>> {
                    Ok(args.next().ok_or(USAGE)?.to_str().ok_or(USAGE)?.parse()?)
                };
                dump_events = Some((loop_arg()?, loop_arg()?));
            }
            Some("--startup-exe") if startup_exe.is_none() => {
                startup_exe = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            _ => return Err(USAGE.into()),
        }
    }
    if startup_exe.is_some() && stormmap_path.is_none() {
        return Err("--startup-exe requires the replay's --stormmap".into());
    }

    let schema: ReplaySchema = serde_json::from_reader(BufReader::new(File::open(schema_path)?))?;
    let replay = StormReplay::open(replay_path, &schema, policy)?;
    if let Some((from, through)) = dump_events {
        // One JSON line per game event in the loop range: the decoded payload as the probe receives it.
        let stdout = io::stdout();
        let mut out = stdout.lock();
        for event in replay.events(&schema, EventStream::Game)? {
            let event = event?;
            if (from..=through).contains(&event.game_loop) {
                serde_json::to_writer(&mut out, &event)?;
                writeln!(out)?;
            }
        }
        return Ok(());
    }
    let mut unknown = Vec::new();
    let report = (|| {
        let game = inspect(&replay, &schema, EventStream::Game, &mut unknown)?;
        let tracker = inspect(&replay, &schema, EventStream::Tracker, &mut unknown)?;
        let mut sync = replay.sync_events.as_ref().map(|bytes| {
            json!({
                "bytes": bytes.len(),
                "sha256": format!("{:?}", bytes.id()),
                "decoded": false,
            })
        });
        if let Some(path) = verify_sync_path {
            let checkpoints = replay
                .sync_checkpoints()?
                .ok_or("replay.sync.events is missing")?;
            verify_sync(&checkpoints, &path)?;
            if let Some(report) = &mut sync {
                report["decoded"] = json!(true);
                report["verifiedCheckpoints"] = json!(checkpoints.len());
            }
        }
        if let Some(path) = verify_stream_path {
            let checkpoints = replay
                .sync_checkpoints()?
                .ok_or("replay.sync.events is missing")?;
            let (compared, frames, flagged) = verify_stream(&checkpoints, &path)?;
            if let Some(report) = &mut sync {
                report["decoded"] = json!(true);
                report["streamCheckpoints"] = json!(compared);
                report["streamFrames"] = json!(frames);
                report["streamDesyncFlagFrames"] = json!(flagged);
            }
        }
        let map_players = stormmap_path.as_ref().map(|map| {
            let info = hots_game_data::StormMapStorage::open(map)?.read_member("MapInfo")?;
            let players = hots_formats::stormmap::parse_map_players(&info)?;
            Ok::<_, Box<dyn Error>>(players.iter()
                .map(|p| MapPlayer { id: p.id, control: p.control }).collect::<Vec<_>>())
        }).transpose()?;
        let startup = startup_exe.as_ref().map(|exe| {
            use hots_replay_core::random::{RandomTable, TABLE_RVA_98785};
            if replay.header.protocol_build != 98785 || replay.header.data_build.is_some_and(|build| build != 98785) {
                return Err("startup RNG table location is supported for Base98785".into());
            }
            let random = RandomTable::from_executable(&std::fs::read(exe)?, TABLE_RVA_98785)
                .map_err(|error| format!("random table: {error:?}"))?;
            let start = replay.startup(&random, map_players.as_deref().unwrap())?;
            let mut loop_zero = start.client.clone();
            if let Some(tick) = replay.game_ticks(&schema)?.next().transpose()? {
                for event in tick.events {
                    let message = event.replay_message().ok_or("game event without a user id")?;
                    loop_zero.execute(&message)?;
                }
            }
            Ok::<_, Box<dyn Error>>(json!({
                "lobbyRandomSeed": start.lobby_random_seed,
                "matchSeed": start.match_seed,
                "streams": start.streams.map(|r| [r.acc, r.packed]),
                "lobbyHash": start.client.session_hash,
                "userMask": start.client.players,
                "playerTables": start.client.slots.as_slice(),
                "commandCrc": start.client.command_crc,
                "previousCrc": start.client.previous,
                "commandCrcAfterLoopZero": loop_zero.command_crc,
                "userMaskAfterLoopZero": loop_zero.players,
            }))
        }).transpose()?;
        let messages = match &verify_messages_path {
            Some(path) => {
                let checkpoints = replay.sync_checkpoints()?.unwrap_or_default();
                serde_json::to_value(verify_messages(&replay, &schema, &checkpoints, path, map_players.as_deref())?)?
            }
            None => Value::Null,
        };
        Ok::<_, Box<dyn Error>>(json!({
            "header": replay.header,
            "messages": messages,
            "schemaBuild": schema.build,
            "exactSchemaBuild": replay.header.protocol_build == schema.build,
            "randomSeed": replay.random_seed,
            "game": game,
            "tracker": tracker,
            "sync": sync,
            "startup": startup,
            "unknown": unknown,
        }))
    })();
    if let Some(path) = unknown_path {
        write_unknown(&path, &unknown)?;
    }
    let mut output = io::stdout().lock();
    serde_json::to_writer_pretty(&mut output, &report?)?;
    writeln!(output)?;
    Ok(())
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
