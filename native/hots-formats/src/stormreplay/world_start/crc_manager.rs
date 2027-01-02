//! Replay branch of 0x9f6960. Keep acquisition order separate from lookup order.
use super::super::data_table::{key_hash, DataTable, Entry};
use super::{data_managed, ReplayNativeWorld, DATA_GLOBAL, DATA_THREADLESS};
use hots_replay_core::sync_checksum::subsystems::{
    Child, DataEntry, DataTable as Table, Field, Input, Missing,
};

/// 0x208b700..0x208bb60 pass this discriminant to 0x208bb80 -> 0xbf8e30.
fn data_entry(key: &str, entry: Entry) -> Result<DataEntry, Missing> {
    let kind = match entry.kind {
        "abilCmd" => 0,
        "actor" => 1,
        "actorScope" => 2,
        "bool" => 4,
        "color" => 7,
        "fixed" => 12,
        "int" => 14,
        "playerGroup" => 20,
        "point" => 21,
        "sound" => 26,
        "soundLink" => 27,
        "string" => 28,
        "text" => 29,
        "timer" => 30,
        "trigger" => 33,
        "unit" => 34,
        "unitGroup" => 36,
        _ => return Err(Missing(0x208bb80)),
    };
    Ok(DataEntry {
        key_hash: Some(key_hash(key.as_bytes())),
        kind,
        managed: u32::from(data_managed(entry.kind)),
        value: entry.value,
    })
}

/// 0xbf7740. The optional pointer belongs to the table, not to its bucket array.
fn table<'a>(source: Option<&DataTable>, entries: &'a mut Vec<DataEntry>) -> Field<'a> {
    let Some(source) = source else {
        return Field::DataTable(None);
    };
    for (key, entry) in source.ordered() {
        match data_entry(key, entry) {
            Ok(entry) => entries.push(entry),
            Err(Missing(rva)) => return Field::Missing(rva),
        }
    }
    Field::DataTable(Some(Table {
        buckets: source.bucket_count() as u32,
        entries,
    }))
}

/// 0x9fc660 (0xc27bf0). First insertion determines position, repeated reports
/// take the maximum ready length. The per-user mask belongs to 0x9fc590 only.
#[derive(Default)]
struct SoundRows(Vec<[u32; 4]>);

impl SoundRows {
    /// 0x9fc660 checks capacity only when appending a new hash.
    fn report(&mut self, hash: u32, length: u32) {
        if let Some(row) = self.0.iter_mut().find(|row| row[0] == hash) {
            row[1] = row[1].max(length);
        } else if self.0.len() < 0x258 {
            self.0.push([hash, length, 1, 0]);
        }
    }
}

/// 0x9f8d10 hashes each distinct token name twice, once via 0x2e3e50
/// and once via the lookup hash at +10. Token values are excluded.
#[derive(Default)]
struct PresentationState {
    tags: u32,
    tokens: DataTable,
}

impl PresentationState {
    /// 0x206aa60 -> 0x9fd860 -> 0x9fdf20. The separator is at 0x2643450.
    /// 0x9fbda0 uses the same bucket and growth rules as 0xbf8590.
    fn token(&mut self, expression: &str, token: &str) {
        let key = format!("{expression}_{token}");
        let hash = key_hash(key.as_bytes());
        self.tokens.set(
            &key,
            Entry {
                kind: "string",
                value: hash,
            },
        );
    }

    /// 0x9f8d10 -> 0x2e3e50 -> 0x2830a0(name, 1).
    fn token_words(&self) -> Vec<u32> {
        let mut words = vec![
            self.tokens.bucket_count() as u32,
            self.tokens.ordered().count() as u32,
        ];
        for (key, entry) in self.tokens.ordered() {
            words.extend([key_hash(key.as_bytes()), entry.value]);
        }
        words
    }
}

/// 0x9f6960 after 0x9f96c0 / 0x9fcfc0. The supported native set has no
/// 0x9fc300 wait pairs, 0x9f8ef0 or 0xbe0950 entries, 0x9f59e0 pool
/// allocations or 0x20346d0 optional storage.
fn checksum(
    world: &ReplayNativeWorld<'_>,
    sounds: &SoundRows,
    presentation: &PresentationState,
) -> Result<(u16, u32), Missing> {
    let mut header = [0; 23];
    header[0] = u32::from(world.null_unit_event_invalid); // 0x204ef80
    header[4] = presentation.tags;
    header[6] = world.next_stat_id; // 0x20d69c0
    let mut global = Vec::new();
    let mut threadless = Vec::new();
    let tokens = presentation.token_words();
    let rows;
    let attributes;
    let attr = if let Some(store) = &world.startup.attributes {
        rows = store
            .entries
            .iter()
            .map(|e| ([e.header as u32, e.id as u32], e.scope, e.value))
            .collect::<Vec<_>>();
        attributes = Child::ManagerRows(store.source as u8, store.default_header as u32, &rows);
        Field::Child(&attributes)
    } else {
        Field::Missing(0x9f5c70)
    };
    let sections = [
        table(world.data.get(&DATA_GLOBAL), &mut global),
        table(world.data.get(&DATA_THREADLESS), &mut threadless),
        Field::Words(&tokens),
        attr,
        Field::Words(&[0, 0]),
        Field::Words(&[0, 0]),
        Field::Words(&[0; 4]),
    ];
    Input::ManagerA8(
        &header,
        Field::Child(&Child::ManagerBank(&sounds.0)),
        &[],
        &sections,
        [0; 2],
        Field::Word(0),
    )
    .checksum()
}

#[derive(Default)]
pub(super) struct ManagerState {
    sounds: Option<SoundRows>,
    presentation: PresentationState,
}

impl ManagerState {
    /// Successful 0x20da040 and 0x206aa60 calls update manager-wide state.
    /// Thread-local UI entries can be destroyed before 0x9f6960 runs.
    pub(super) fn record(&mut self, name: &str, args: &[u32], objects: &super::Objects) {
        match (name, args) {
            ("TextTagCreate", _) => self.presentation.tags = self.presentation.tags.wrapping_add(1),
            ("TextExpressionSetToken", [a, b, _]) if *a != 0 && *b != 0 => {
                if let (Ok(expression), Ok(token)) = (objects.string(*a), objects.string(*b)) {
                    self.presentation.token(expression, token);
                }
            }
            _ => {}
        }
    }
}

impl ReplayNativeWorld<'_> {
    /// 0xc27bf0 -> 0x9fc660. Supply the original startup batch before playback.
    /// The sound lookup map has lost first-insertion order and conflicting lengths.
    pub fn capture_manager_sounds(
        &mut self,
        events: &[super::ReplayEvent<'_>],
    ) -> Result<(), Missing> {
        self.manager_crc.sounds = None;
        let mut rows = SoundRows::default();
        for event in events
            .iter()
            .filter(|e| e.name.ends_with(".STriggerSoundLengthSyncEvent"))
        {
            let info = &event.payload["m_syncInfo"];
            let hashes = info["m_soundHash"].as_array().ok_or(Missing(0xc27bf0))?;
            let lengths = info["m_length"]
                .as_array()
                .filter(|v| v.len() == hashes.len())
                .ok_or(Missing(0xc27bf0))?;
            let number = |value: &serde_json::Value| {
                value
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or(Missing(0xc27bf0))
            };
            for (hash, length) in hashes.iter().zip(lengths) {
                rows.report(number(hash)?, number(length)?);
            }
        }
        if rows.0.len() != self.startup.startup_sound_lengths.len().min(0x258)
            || rows.0.iter().any(
                |row| match self.startup.startup_sound_lengths.get(&row[0]) {
                    Some(Some(length)) => *length != row[1],
                    Some(None) => false,
                    None => true,
                },
            )
        {
            return Err(Missing(0x9f8a50));
        }
        self.manager_crc.sounds = Some(rows);
        Ok(())
    }

    /// 0x9f8a50 rows: a captured batch, else the loop-zero reports in message order (`0xc27bf0` -> `0x9fc660`).
    fn manager_a8_checksum(&self) -> Result<(u16, u32), Missing> {
        let mut startup = SoundRows::default();
        let sounds = if let Some(rows) = &self.manager_crc.sounds {
            rows
        } else {
            for &(hash, length) in &self.startup.startup_sound_reports {
                startup.report(hash, length);
            }
            if startup.0.len() != self.startup.startup_sound_lengths.len().min(0x258) {
                return Err(Missing(0x9f8a50));
            }
            &startup
        };
        checksum(self, sounds, &self.manager_crc.presentation)
    }

    /// 0x9708a0 only publishes a complete 0x9f6960 chain.
    pub(super) fn emit_manager_a8(&self, words: &mut serde_json::Map<String, serde_json::Value>) {
        if let Ok((offset, crc)) = self.manager_a8_checksum() {
            words.insert(format!("{offset:x}"), crc.into());
        }
    }
}

/// 0x9fc660, 0x9f8d10 and 0xbf77c0 preserve insertion order and types.
#[test]
fn crc_manager_inputs() {
    let mut sounds = SoundRows::default();
    for (key, length) in [(7, 8), (2, 4), (7, 3), (2, 9)] {
        sounds.report(key, length);
    }
    assert_eq!(sounds.0, [[7, 8, 1, 0], [2, 9, 1, 0]]);
    let mut state = PresentationState::default();

    state.token("Title", "A");
    state.token("Title", "A");
    let hash = key_hash(b"Title_A");
    assert_eq!(state.token_words(), [16, 1, hash, hash]);

    let managed = data_entry(
        "x",
        Entry {
            kind: "unitGroup",
            value: 17,
        },
    )
    .unwrap();
    assert_eq!((managed.kind, managed.managed, managed.value), (36, 1, 17));
    let plain = data_entry(
        "x",
        Entry {
            kind: "unit",
            value: 12,
        },
    )
    .unwrap();
    assert_eq!((plain.kind, plain.managed, plain.value), (34, 0, 12));
    assert!(matches!(
        data_entry(
            "x",
            Entry {
                kind: "unknown",
                value: 0
            }
        ),
        Err(Missing(0x208bb80))
    ));
}

/// 0x9f5c70 must distinguish absent attributes from a decoded empty store.
#[test]
fn crc_manager_missing_attributes() {
    use hots_replay_core::{
        galaxy_compile::Abi,
        random::{RandomTable, TABLE_LEN},
    };
    let random = RandomTable::from_words([0; TABLE_LEN]);
    let abi = Abi::default();
    let mut startup = super::StartupWorld::empty_for_test();
    startup.attributes = None;
    let world = ReplayNativeWorld::new(&startup, &random, &abi).unwrap();
    assert_eq!(world.manager_a8_checksum(), Err(Missing(0x9f5c70)));
    drop(world);
    startup.attributes = Some(Default::default());
    let world = ReplayNativeWorld::new(&startup, &random, &abi).unwrap();
    let mut bytes = vec![0; 23 * 4 + 2 + 4 + 8 + 8];
    bytes.push(0xff);
    bytes.extend([0; 8 + 8 + 8 + 16 + 8 + 4]);
    assert_eq!(
        world.manager_a8_checksum(),
        Ok((0xa8, hots_replay_core::sync_checksum::crc32(&bytes)))
    );
}

/// 0xc27bf0 -> 0x9fc660 keeps the first position of a repeated sound.
#[test]
fn crc_manager_report_order() {
    use crate::stormreplay::{EventStream, ReplayEvent};
    use hots_replay_core::{
        galaxy_compile::Abi,
        random::{RandomTable, TABLE_LEN},
    };
    let random = RandomTable::from_words([0; TABLE_LEN]);
    let abi = Abi::default();
    let mut startup = super::StartupWorld::empty_for_test();
    startup.attributes = Some(Default::default());
    startup
        .startup_sound_lengths
        .extend([(2, Some(3)), (7, None)]);
    let mut world = ReplayNativeWorld::new(&startup, &random, &abi).unwrap();
    assert_eq!(world.manager_a8_checksum(), Err(Missing(0x9f8a50)));
    let event = ReplayEvent {
        stream: EventStream::Game,
        event_id: 0,
        name: "NNet.Game.STriggerSoundLengthSyncEvent",
        game_loop: 0,
        ordinal: 0,
        user_id: None,
        bit_offset: 0,
        bit_length: 0,
        payload_crc: 0,
        payload: serde_json::json!({"m_syncInfo":{"m_soundHash":[7,2,7],"m_length":[4,3,6]}}),
    };
    world.capture_manager_sounds(&[event]).unwrap();
    assert_eq!(
        world.manager_crc.sounds.as_ref().unwrap().0,
        [[7, 6, 1, 0], [2, 3, 1, 0]]
    );
    assert!(world.manager_a8_checksum().is_ok());
    assert_eq!(world.capture_manager_sounds(&[]), Err(Missing(0x9f8a50)));
    assert_eq!(world.manager_a8_checksum(), Err(Missing(0x9f8a50)));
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
