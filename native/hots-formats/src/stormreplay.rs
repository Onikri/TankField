//! MPQ replay input and build-specific wire events for native consumers.

mod attributes;
mod command;
mod game_ticks;
mod local;
pub use local::LocalLobby;
mod startup;
mod sync;
mod wire;
mod world_start;

pub use attributes::{ReplayAttributeEntry, ReplayAttributes};
pub use command::{
    AbilityCommand, Command, CommandPoint, CommandTarget, GameCommand, SelectionDelta,
    SelectionMask, SelectionSubgroup, UnitTarget,
};
pub use game_ticks::{GameTick, GameTicks};
pub use startup::{ReplayStartup, StartupError};
pub use sync::{SyncCheckpoint, SyncError};
pub use wire::WireError;
pub use world_start::dialog_crc;
pub use world_start::unit_motion; // [wave 9, 2026-12-08]
pub use world_start::catalog_link_order; // [wave 11, 2026-12-08]
pub use world_start::{
    HsimUnit, MapPoint, ReplayNativeWorld, StartupUnit, StartupWorld, StartupWorldError,
    TurretFidget, UnitCatalogVitals, UnitFidget,
};

use hots_game_data::{Blob, StormMapError, StormMapStorage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
};
use thiserror::Error;
use wire::{Decoder, Type};

const MAX_REPLAY_BYTES: usize = 64 << 20;
const MAX_MEMBER_BYTES: usize = 128 << 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySchema {
    pub build: u32,
    typeinfos: Vec<Type>,
    game_event_types: BTreeMap<u32, (usize, String)>,
    tracker_event_types: BTreeMap<u32, (usize, String)>,
    ids: SchemaIds,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaIds {
    svaruint32: usize,
    user: usize,
    header: usize,
    details: usize,
    init_data: usize,
    game_event: usize,
    tracker_event: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaPolicy {
    Exact,
    CompatibilityProbe,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayHeader {
    pub build: u32,
    pub protocol_build: u32,
    pub data_build: Option<u32>,
    pub game_loops: u32,
}

impl ReplayHeader {
    /// The header alone: the user data block in front of the archive.
    pub fn read(path: impl AsRef<Path>, schema: &ReplaySchema) -> Result<Self, ReplayError> {
        let mut file = File::open(path)?;
        let mut front = [0; 16];
        file.read_exact(&mut front)?;
        let length = u32::from_le_bytes([front[12], front[13], front[14], front[15]]);
        if !front.starts_with(b"MPQ\x1b") || length > 1 << 16 {
            return Err(ReplayError::Archive("invalid MPQ user header or table boundaries"));
        }
        let mut block = vec![0; length as usize];
        file.read_exact(&mut block)?;
        decode_header(&block, schema)
    }
}

pub struct StormReplay {
    pub header: ReplayHeader,
    pub details: Value,
    pub init_data: Value,
    /// [сессия sim-host, 2026-12-03] The client word `+0xa13b0` from `replay.initData`
    /// (`hots_replay_core::sync_checksum::lobby_hash`).
    pub lobby_hash: u32,
    pub random_seed: u32,
    pub sync_events: Option<Blob>,
    attributes: Option<ReplayAttributes>,
    schema_build: u32,
    game_events: Blob,
    tracker_events: Blob,
}

impl StormReplay {
    pub fn open(
        path: impl AsRef<Path>,
        schema: &ReplaySchema,
        policy: SchemaPolicy,
    ) -> Result<Self, ReplayError> {
        let path = path.as_ref();
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_REPLAY_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::from_bytes(path, bytes, schema, policy)
    }

    /// The same for a replay that is in memory; `path` only names it in errors.
    pub fn from_bytes(
        path: impl AsRef<Path>,
        bytes: Vec<u8>,
        schema: &ReplaySchema,
        policy: SchemaPolicy,
    ) -> Result<Self, ReplayError> {
        Self::unpack(path.as_ref(), bytes, schema, policy, true)
    }

    /// Without the players' commands and the checksums, which are the bulk of the file and take most of the time to unpack: for
    /// who only asks who played and how it ended. `events(.., EventStream::Game)` is then empty and `sync_events` none.
    pub fn from_bytes_without_commands(
        path: impl AsRef<Path>,
        bytes: Vec<u8>,
        schema: &ReplaySchema,
        policy: SchemaPolicy,
    ) -> Result<Self, ReplayError> {
        Self::unpack(path.as_ref(), bytes, schema, policy, false)
    }

    fn unpack(
        path: &Path,
        bytes: Vec<u8>,
        schema: &ReplaySchema,
        policy: SchemaPolicy,
        commands: bool,
    ) -> Result<Self, ReplayError> {
        if bytes.len() > MAX_REPLAY_BYTES {
            return Err(ReplayError::Archive("replay exceeds the file size limit"));
        }

        let raw_header = user_header(&bytes)?;
        let header = decode_header(raw_header, schema)?;
        if policy == SchemaPolicy::Exact && header.protocol_build != schema.build {
            return Err(ReplayError::SchemaBuild {
                expected: header.protocol_build,
                provided: schema.build,
            });
        }

        let archive = StormMapStorage::from_bytes(path, bytes)?;
        let member = |name| archive.read_member_bounded(name, MAX_MEMBER_BYTES);
        let decode = |name, versioned, type_id| {
            let bytes = member(name)?;
            decode_member(bytes.bytes(), schema, versioned, type_id, name)
        };
        let details = decode("replay.details", true, schema.ids.details)?;
        // [сессия sim-host, 2026-12-03] `replay.initData` is the lobby `SyncLobbyState` (type 775) as the game's
        // serializer writes it; re-written from the decoded values it is the stream `0x1339e30` hashes
        // (81 255 bytes, equal byte for byte to the game's on snapshot_06).
        let (init_data, lobby) = {
            let bytes = member("replay.initData")?;
            let mut decoder = Decoder::new(bytes.bytes(), &schema.typeinfos, false);
            decoder.record_rechunk();
            let value =
                decoder
                    .read(schema.ids.init_data)
                    .map_err(|source| ReplayError::Payload {
                        member: "replay.initData",
                        source,
                    })?;
            (value, decoder.take_rechunk().unwrap_or_default())
        };
        let lobby_hash = hots_replay_core::sync_checksum::lobby_hash(&lobby.bytes, lobby.bits);
        let random_seed = integer(
            &init_data["m_syncLobbyState"]["m_gameDescription"],
            "m_randomValue",
        )
        .map_err(|source| ReplayError::Payload {
            member: "replay.initData",
            source,
        })?;
        let sync_events = match commands.then(|| member("replay.sync.events")) {
            Some(Ok(bytes)) => Some(bytes),
            None => None,
            Some(Err(StormMapError::Mpq(error))) if error.kind() == io::ErrorKind::NotFound => None,
            Some(Err(error)) => return Err(error.into()),
        };
        let attributes = match member("replay.attributes.events") {
            Ok(bytes) => Some(ReplayAttributes::parse(bytes.bytes()).map_err(|source| {
                ReplayError::Payload {
                    member: "replay.attributes.events",
                    source,
                }
            })?),
            Err(StormMapError::Mpq(error)) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };

        Ok(Self {
            header,
            details,
            init_data,
            lobby_hash,
            random_seed,
            sync_events,
            attributes,
            schema_build: schema.build,
            game_events: if commands { member("replay.game.events")? } else { Blob::from_vec(Vec::new()) },
            tracker_events: member("replay.tracker.events")?,
        })
    }

    /// [сессия sim-host, 2026-12-03] The lobby slots of `replay.initData` (`m_syncLobbyState.m_lobbyState.m_slots`)
    /// with the fields the client's game start reads (`hots_replay_core::sync_checksum::client_tables`).
    pub fn lobby_slots(
        &self,
    ) -> Result<Vec<hots_replay_core::sync_checksum::LobbySlot>, WireError> {
        let slots = self.lobby_slot_values()?;
        let byte = |value: &Value, key: &'static str| -> Result<u8, WireError> {
            u8::try_from(integer(value, key)?).map_err(|_| WireError::Field(key))
        };
        let optional = |value: &Value, key: &'static str| -> Result<Option<u8>, WireError> {
            match &value[key] {
                Value::Null => Ok(None),
                other => value_as_u32(other)
                    .and_then(|v| u8::try_from(v).ok())
                    .map(Some)
                    .ok_or(WireError::Field(key)),
            }
        };
        slots
            .iter()
            .map(|slot| {
                Ok(hots_replay_core::sync_checksum::LobbySlot {
                    control: byte(slot, "m_control")?,
                    user_id: optional(slot, "m_userId")?,
                    team_id: byte(slot, "m_teamId")?,
                    observe: integer(slot, "m_observe")?,
                    tandem_leader_user_id: optional(slot, "m_tandemLeaderUserId")?,
                })
            })
            .collect()
    }

    fn lobby_state(&self) -> &Value {
        &self.init_data["m_syncLobbyState"]["m_lobbyState"]
    }

    fn lobby_slot_values(&self) -> Result<&[Value], WireError> {
        self.lobby_state()["m_slots"]
            .as_array()
            .filter(|slots| slots.len() <= 16)
            .map(Vec::as_slice)
            .ok_or(WireError::Field("m_slots"))
    }

    /// Returns the compact replay checksums when the archive has a sync stream.
    pub fn sync_checkpoints(&self) -> Result<Option<Vec<SyncCheckpoint>>, SyncError> {
        self.sync_events
            .as_ref()
            .map(|bytes| sync::decode_compact(bytes.bytes()))
            .transpose()
    }

    /// Decoded `replay.attributes.events` attribute store (`0x9f7010`).
    pub fn attributes(&self) -> Option<&ReplayAttributes> {
        self.attributes.as_ref()
    }

    pub fn events<'a>(
        &'a self,
        schema: &'a ReplaySchema,
        stream: EventStream,
    ) -> Result<ReplayEvents<'a>, ReplayError> {
        if self.schema_build != schema.build {
            return Err(ReplayError::SchemaBuild {
                expected: self.schema_build,
                provided: schema.build,
            });
        }
        let input = match stream {
            EventStream::Game => self.game_events.bytes(),
            EventStream::Tracker => self.tracker_events.bytes(),
        };
        Ok(ReplayEvents {
            schema,
            stream,
            decoder: Decoder::new(input, &schema.typeinfos, stream == EventStream::Tracker),
            game_loop: 0,
            ordinal: 0,
            failed: false,
            only: None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EventStream {
    Game,
    Tracker,
}

impl EventStream {
    pub fn member(self) -> &'static str {
        match self {
            Self::Game => "replay.game.events",
            Self::Tracker => "replay.tracker.events",
        }
    }
}

impl std::fmt::Display for EventStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.member())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayEvent<'a> {
    pub stream: EventStream,
    pub event_id: u32,
    pub name: &'a str,
    pub game_loop: u32,
    pub ordinal: usize,
    pub user_id: Option<u32>,
    pub bit_offset: usize,
    pub bit_length: usize,
    pub payload: Value,
    /// [сессия sim-host, 2026-12-03] zlib CRC32 of the payload written again from bit 0 (`wire::Rechunk`): the
    /// game's `0x1351cb0` of this message, hashed into `replay.sync` (client `+0xa13c0`).
    pub payload_crc: u32,
}

pub struct ReplayEvents<'a> {
    schema: &'a ReplaySchema,
    stream: EventStream,
    decoder: Decoder<'a>,
    ordinal: usize,
    game_loop: u32,
    failed: bool,
    only: Option<&'a [&'a str]>,
}

impl<'a> ReplayEvents<'a> {
    /// Only the events whose names end in one of these ("SStatGameEvent"); the others of the tracker's stream are passed over
    /// without being built, which is many times faster. No `payload_crc` is counted then. The game stream is not packed so that
    /// an event could be passed over: of it all are read, as without this.
    pub fn only(mut self, names: &'a [&'a str]) -> Self {
        self.only = Some(names);
        self
    }
}

impl<'a> Iterator for ReplayEvents<'a> {
    type Item = Result<ReplayEvent<'a>, ReplayError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.failed || self.decoder.done() {
                return None;
            }
            let bit_offset = self.decoder.used_bits();
            let event = self.decode_event(bit_offset).transpose();
            self.failed = matches!(event, Some(Err(_)));
            if event.is_some() {
                return event;
            }
        }
    }
}

impl<'a> ReplayEvents<'a> {
    /// None: an event that was passed over (`only`).
    fn decode_event(&mut self, bit_offset: usize) -> Result<Option<ReplayEvent<'a>>, ReplayError> {
        let ids = &self.schema.ids;
        let (event_id_type, types) = match self.stream {
            EventStream::Game => (ids.game_event, &self.schema.game_event_types),
            EventStream::Tracker => (ids.tracker_event, &self.schema.tracker_event_types),
        };
        let (game_loop, user_id, event_id) =
            self.decode_envelope(event_id_type)
                .map_err(|source| ReplayError::Event {
                    stream: self.stream,
                    game_loop: self.game_loop,
                    bit_offset,
                    source,
                })?;
        self.game_loop = game_loop;
        let (type_id, name) = types.get(&event_id).ok_or(ReplayError::UnknownEvent {
            stream: self.stream,
            event_id,
            game_loop,
            bit_offset,
        })?;
        if let Some(only) = self.only.filter(|_| self.stream == EventStream::Tracker) {
            if !only.contains(&name.rsplit('.').next().unwrap_or_default()) {
                self.decoder.pass_over().map_err(|source| ReplayError::Event {
                    stream: self.stream,
                    game_loop,
                    bit_offset,
                    source,
                })?;
                self.decoder.align();
                self.ordinal += 1;
                return Ok(None);
            }
        }
        if self.only.is_none() {
            self.decoder.record_rechunk();
        }
        let payload = self
            .decoder
            .read(*type_id)
            .map_err(|source| ReplayError::Event {
                stream: self.stream,
                game_loop,
                bit_offset,
                source,
            })?;
        let payload_crc = self.decoder.take_rechunk().map_or(0, |r| crc32(&r.bytes));
        self.decoder.align();
        let event = ReplayEvent {
            stream: self.stream,
            event_id,
            name,
            game_loop,
            ordinal: self.ordinal,
            user_id,
            bit_offset,
            bit_length: self.decoder.used_bits() - bit_offset,
            payload,
            payload_crc,
        };
        self.ordinal += 1;
        Ok(Some(event))
    }

    fn decode_envelope(
        &mut self,
        event_id_type: usize,
    ) -> Result<(u32, Option<u32>, u32), WireError> {
        let delta = self.decoder.read(self.schema.ids.svaruint32)?;
        let delta = delta
            .as_object()
            .filter(|fields| fields.len() == 1)
            .and_then(|fields| fields.values().next())
            .and_then(value_as_u32)
            .ok_or(WireError::Field("gameloop delta"))?;
        let game_loop = self.game_loop.checked_add(delta).ok_or(WireError::Bounds)?;
        let user_id = if self.stream == EventStream::Game {
            Some(integer(
                &self.decoder.read(self.schema.ids.user)?,
                "m_userId",
            )?)
        } else {
            None
        };
        let event_id =
            value_as_u32(&self.decoder.read(event_id_type)?).ok_or(WireError::Field("event id"))?;
        Ok((game_loop, user_id, event_id))
    }
}

/// zlib CRC-32 (the game's `0x1a72160` / `0x1a72170` / `0x1a72150`).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

impl ReplayEvent<'_> {
    /// [сессия sim-host, 2026-12-03] The message the client executes for a game event (`replay.sync` input,
    /// `hots_replay_core::sync_checksum::PlaybackSync`); `None` for tracker events.
    pub fn replay_message(&self) -> Option<hots_replay_core::sync_checksum::ReplayMessage> {
        if self.stream != EventStream::Game {
            return None;
        }
        Some(hots_replay_core::sync_checksum::ReplayMessage {
            game_loop: self.game_loop,
            user_id: u8::try_from(self.user_id?).ok()?,
            event_id: self.event_id,
            payload_crc: self.payload_crc,
            join: self.user_join(),
        })
    }

    /// [сессия sim-host, 2026-12-03] `m_observe` and `m_hijackCloneGameUserId` of a user join (game event 102);
    /// `None` for other events or a payload without them (`ClientSync::execute` then refuses the join).
    fn user_join(&self) -> Option<hots_replay_core::sync_checksum::UserJoin> {
        if self.stream != EventStream::Game || self.event_id != 102 {
            return None;
        }
        let observe = value_as_u32(&self.payload["m_observe"])?;
        let hijack_clone_user_id = match &self.payload["m_hijackCloneGameUserId"] {
            Value::Null => None,
            other => Some(value_as_u32(other).and_then(|v| u8::try_from(v).ok())?),
        };
        Some(hots_replay_core::sync_checksum::UserJoin {
            observe,
            hijack_clone_user_id,
        })
    }
}

fn value_as_u32(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|value| u32::try_from(value).ok())
}

fn integer(value: &Value, key: &'static str) -> Result<u32, WireError> {
    value_as_u32(&value[key]).ok_or(WireError::Field(key))
}

fn decode_header(input: &[u8], schema: &ReplaySchema) -> Result<ReplayHeader, ReplayError> {
    let raw = decode_member(input, schema, true, schema.ids.header, "header")?;
    let signature = raw["m_signature"].as_array().is_some_and(|signature| {
        let prefix = b"Heroes of the Storm replay";
        signature.len() >= prefix.len()
            && signature
                .iter()
                .zip(prefix)
                .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte)))
    });
    if !signature {
        return Err(ReplayError::Archive(
            "invalid Heroes of the Storm replay signature",
        ));
    }
    let header = || {
        let version = &raw["m_version"];
        Ok(ReplayHeader {
            build: integer(version, "m_build")?,
            protocol_build: integer(version, "m_baseBuild")?,
            data_build: value_as_u32(&raw["m_dataBuildNum"]),
            game_loops: integer(&raw, "m_elapsedGameLoops")?,
        })
    };
    header().map_err(|source| ReplayError::Payload {
        member: "header",
        source,
    })
}

fn decode_member(
    input: &[u8],
    schema: &ReplaySchema,
    versioned: bool,
    type_id: usize,
    member: &'static str,
) -> Result<Value, ReplayError> {
    Decoder::new(input, &schema.typeinfos, versioned)
        .read(type_id)
        .map_err(|source| ReplayError::Payload { member, source })
}

fn user_header(input: &[u8]) -> Result<&[u8], ReplayError> {
    let invalid = ReplayError::Archive("invalid MPQ user header or table boundaries");
    if !input.starts_with(b"MPQ\x1b") || input.len() < 16 {
        return Err(invalid);
    }
    let u32_at = |data: &[u8], start: usize| {
        u32::from_le_bytes(
            data[start..start + 4]
                .try_into()
                .expect("validated header length"),
        )
    };
    let archive_offset = u32_at(input, 8) as usize;
    let header_length = u32_at(input, 12) as usize;
    let Some(archive) = input.get(archive_offset..) else {
        return Err(invalid);
    };
    if archive_offset < 16
        || header_length > archive_offset - 16
        || !archive.starts_with(b"MPQ\x1a")
        || archive.len() < 32
    {
        return Err(invalid);
    }
    let sector_shift = u16::from_le_bytes([archive[14], archive[15]]);
    let hash_count = u32_at(archive, 24);
    let block_count = u32_at(archive, 28);
    let has_table =
        |offset, count| u64::from(offset) + u64::from(count) * 16 <= archive.len() as u64;
    if sector_shift > 15
        || !hash_count.is_power_of_two()
        || block_count == 0
        || !has_table(u32_at(archive, 16), hash_count)
        || !has_table(u32_at(archive, 20), block_count)
    {
        return Err(invalid);
    }
    Ok(&input[16..16 + header_length])
}

#[derive(Debug, Error)]
pub enum ReplayError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Mpq(#[from] StormMapError),
    #[error("{0}")]
    Archive(&'static str),
    #[error("protocol build {expected} requires its own schema, got {provided}")]
    SchemaBuild { expected: u32, provided: u32 },
    #[error("{member}: {source}")]
    Payload {
        member: &'static str,
        source: WireError,
    },
    #[error("{stream} at tick {game_loop}, bit {bit_offset}: {source}")]
    Event {
        stream: EventStream,
        game_loop: u32,
        bit_offset: usize,
        source: WireError,
    },
    #[error("{stream} at tick {game_loop}, bit {bit_offset}: unknown event id {event_id}")]
    UnknownEvent {
        stream: EventStream,
        event_id: u32,
        game_loop: u32,
        bit_offset: usize,
    },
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
