//! Replay inputs to 0xa8d320 and 0xabf000.

use super::{crc_events::registration, data_table::key_hash, ReplayNativeWorld};
use hots_replay_core::{
    galaxy_runtime::{NativeWorld, Runtime, SyncEvent, TriggerRecord},
    sync_checksum::{
        crc_words,
        subsystems::{Child, Field, Input, Missing, Pool, Slot},
    },
};
use serde_json::{json, Value};

/// Reset layout common to 0xa8ec60 and 0xac09e0.
const PRISTINE_POOL: Pool<'static> = Pool {
    limit: 0,
    slots: &[],
    head: [u16::MAX; 4],
    tail: [0; 4],
    count: 0,
};

/// The events on 0xac1370's queue at the hash, as 0xabf000 walks them: none, the one deferred player join, or
/// something whose virtual body (0xa362f0) is not ported.
enum Queue {
    Empty,
    /// Event 0xf (vtable 0x26acde8): 0x13262f0 hashes the type, then 0xa35500 the player byte `+0x20`.
    PlayerJoin(u8),
    Records(Vec<Vec<u8>>),
    Unported,
}

/// 0xabf000 hashes the queued virtual events, then 0xaee020's timer IDs,
/// then 0xabde60's trigger definition pool.
fn threads(queue: Queue, triggers: &[(TriggerRecord<'_>, Vec<u8>)], timers: &[u32]) -> Result<(u16, u32), Missing> {
    let unresolved_event = [Field::Missing(0xa362f0)];
    let join;
    let join_event;
    let fields;
    let queued = match queue {
        Queue::Records(ref records) => {
            fields = records.iter().map(|record| Field::Bytes(record)).collect::<Vec<_>>();
            fields.as_slice()
        }
        Queue::Empty => &[][..],
        Queue::PlayerJoin(player) => {
            join = [0x0f, player];
            join_event = [Field::Bytes(&join)];
            &join_event[..]
        }
        Queue::Unported => &unresolved_event,
    };
    let scheduler = Child::Scheduler(timers);
    // 0xabe290. The string +0x18 is the function's name.
    let payloads: Vec<_> = triggers
        .iter()
        .map(|(trigger, events)| {
            let [tested, failed, runs] = trigger.counts;
            [
                Field::Word(u32::from(trigger.enabled)),
                Field::Word(tested),
                Field::Word(failed),
                Field::Word(runs),
                Field::Word(key_hash(trigger.name.as_bytes())),
                Field::Word(u32::from(trigger.function)),
                Field::Bytes(events),
            ]
        })
        .collect();
    // 0xabfc00 gives a new trigger the next slot, generation 1, and links it at the head of the active list.
    let count = triggers.len() as u32;
    let slots: Vec<_> = payloads
        .iter()
        .zip(0u32..)
        .map(|(payload, index)| Slot {
            tag: index << 20 | 1,
            links: [
                index.checked_sub(1).map_or(u16::MAX, |next| next as u16),
                if index + 1 == count { u16::MAX } else { index as u16 + 1 },
            ],
            payload: Field::Record(payload),
        })
        .collect();
    let pool = Child::ThreadPool(&Pool {
        limit: count,
        slots: &slots,
        head: [count.checked_sub(1).map_or(u16::MAX, |head| head as u16), u16::MAX, u16::MAX, u16::MAX],
        tail: [count as u16, 0, 0, 0],
        count,
    });
    Input::Threads(queued, Field::Child(&scheduler), Field::Child(&pool)).checksum()
}

/// Each trigger with its event count and events.
fn triggers<'a>(runtime: &'a Runtime<'_, ReplayNativeWorld<'_>>) -> Result<Vec<(TriggerRecord<'a>, Vec<u8>)>, Missing> {
    let mut lists: Vec<(u32, Vec<u8>)> = Vec::new();
    let records: Vec<_> = runtime.crc_triggers().collect();
    lists.resize_with(records.len(), Default::default);
    for event in runtime.crc_subscriptions() {
        let body = match event.body.get() {
            Some(body) => body,
            None => {
                let body = registration(runtime.world().startup(), event, runtime.objects()).map_err(|rva| {
                    if std::env::var_os("TANK_DBG_CRC").is_some() {
                        eprintln!("CRC event {} {:x?} needs {rva:#x}", event.native, event.args);
                    }
                    Missing(rva)
                })?;
                event.body.get_or_init(|| body)
            }
        };
        let (count, bytes) = &mut lists[event.trigger as usize - 1];
        *count += 1;
        bytes.extend(body);
    }
    Ok(records
        .into_iter()
        .zip(lists)
        .map(|(record, (count, events))| (record, [&count.to_le_bytes()[..], &events].concat()))
        .collect())
}

/// 0xa8d320 -> 0xa8b360 hashes execution slots, including recycled entries.
/// 0xa8d560 and 0xa8e020 must supply their allocation and release history.
fn execution_pool(pristine: bool) -> Result<(u16, u32), Missing> {
    if !pristine {
        return Err(Missing(0xa8d560));
    }
    Input::PoolAc(&PRISTINE_POOL).checksum()
}

fn pending(runtime: &Runtime<'_, ReplayNativeWorld<'_>>) -> Option<Vec<Vec<u8>>> {
    let world = runtime.world();
    let link = |family: &str, id: &str| {
        let links = world.startup().script_catalog.link_order.as_ref()?;
        u16::try_from(links.probe_index(family, id)?).ok()
    };
    let mut records = Vec::new();
    for event in runtime.sync_events() {
        if std::env::var_os("TANK_TRACE_QUEUE").is_some() {
            eprintln!("sync event {event:?}");
        }
        let mut bytes = Vec::new();
        match event {
            SyncEvent::Removal(tag) => {
                bytes.push(0x2f);
                bytes.extend(0u32.to_le_bytes());
                bytes.extend(tag.to_le_bytes());
            }
            SyncEvent::Behavior(b) if b.category.is_none() => {
                bytes.push(0x3e);
                bytes.extend(0u32.to_le_bytes());
                bytes.extend(b.unit.to_le_bytes());
                bytes.push(b.kind as u8);
                bytes.extend(link("Behavior", &b.behavior)?.to_le_bytes());
                // 0xad26de hashes +0x3c before the stack caster at +0x38.
                bytes.extend(0u32.to_le_bytes());
                bytes.extend(b.caster.to_le_bytes());
            }
            SyncEvent::Generic(name, id) => {
                bytes.extend([4, u8::from(!name.is_empty())]);
                if !name.is_empty() { bytes.extend(key_hash(name.as_bytes()).to_le_bytes()); }
                let table = world.event_data(id);
                bytes.extend(u32::from(table.is_some()).to_le_bytes());
                if let Some(table) = table {
                    // 0xbf77c0 walks buckets in order, hashing each interned key, type,
                    // managed flag and value. The type bytes come from DataTableSet*.
                    bytes.extend((table.bucket_count() as u32).to_le_bytes());
                    bytes.extend((table.ordered().count() as u32).to_le_bytes());
                    for (key, entry) in table.ordered() {
                        let (kind, managed) = match entry.kind {
                            "int" => (0xe, 0u32),
                            "sound" => (0x1a, 1),
                            "bool" => (4, 0),
                            "fixed" => (0xc, 0),
                            "unit" => (0x22, 0),
                            _ => return None,
                        };
                        bytes.push(1);
                        bytes.extend(key_hash(key.as_bytes()).to_le_bytes());
                        bytes.push(kind);
                        bytes.extend(managed.to_le_bytes());
                        bytes.extend(entry.value.to_le_bytes());
                    }
                }
            }
            SyncEvent::Effect(id, caster) => {
                let player = world.unit_owner(caster)?;
                let effect = link("Effect", id)?.to_le_bytes();
                records.push(vec![0x1f, player, effect[0], effect[1]]);
                bytes.extend([0x20, player, effect[0], effect[1]]);
                let class = world.startup().script_catalog.record_class("effect", id).ok()?;
                bytes.extend(key_hash(class.as_bytes()).to_le_bytes());
            }
            // 0xad44b0.
            SyncEvent::Token(input) => {
                bytes.push(0x47);
                bytes.extend(0u32.to_le_bytes());
                bytes.extend(input.unit.to_le_bytes());
                bytes.push(1);
                bytes.extend(key_hash(input.event.as_bytes()).to_le_bytes());
                bytes.extend(link("Behavior", &input.behavior)?.to_le_bytes());
                bytes.extend(input.context.to_le_bytes());
                for value in input.values { bytes.extend(value.to_le_bytes()); }
            }
            _ => return None,
        }
        records.push(bytes);
    }
    Some(records)
}

/// Append the 0x9708a0 words whose runtime inputs are available. The
/// 0xaee020 subhash remains available to compare independently of 0xabde60.
pub(super) fn record(runtime: &Runtime<'_, ReplayNativeWorld<'_>>, tick: &mut Value) {
    let timers: Vec<_> = runtime.crc_timer_ids().collect();
    let timer_count_crc = crc_words(!0, &[timers.len() as u32]);
    tick["state"]["crcTimerScheduler"] = json!(!crc_words(timer_count_crc, &timers));
    let pristine = runtime.crc_trigger_pools_pristine();
    // A user join (0x1d4f...) queues event 0xf at once; the world holds it back to the next loop's trigger walk
    // (begin_loop_events), so the hash of this loop sees it on the queue (replay_join 355).
    let joins: Vec<u8> = runtime.world().pending_player_joins().collect();
    let queue = match (runtime.crc_event_queue_empty(), joins.as_slice()) {
        (true, []) => Queue::Empty,
        (true, [player]) => Queue::PlayerJoin(*player),
        (false, []) => pending(runtime).map_or(Queue::Unported, Queue::Records),
        _ => Queue::Unported,
    };
    // Diagnostic (`TANK_DBG_CRC=pool`): the trigger records, for a comparison with a memory snapshot.
    if std::env::var("TANK_DBG_CRC").is_ok_and(|mode| mode == "pool") {
        for (index, (trigger, events)) in triggers(runtime).unwrap_or_default().iter().enumerate() {
            let hex: String = events.iter().map(|b| format!("{b:02x}")).collect();
            eprintln!(
                "CRCTRIG {} {index} {} {} {} {:?} {hex}",
                tick["loop"], trigger.name, trigger.function, trigger.enabled, trigger.counts
            );
        }
        eprintln!("CRCTIMERS {} {timers:x?}", tick["loop"]);
    }
    for (offset, result) in [
        (0xac, execution_pool(pristine)),
        (0xb4, triggers(runtime).and_then(|triggers| threads(queue, &triggers, &timers))),
    ] {
        let key = format!("{offset:x}");
        match result {
            Ok((_, word)) => {
                tick["words"][&key] = json!(word);
                if let Some(missing) = tick["state"]["missingCrcChildren"].as_object_mut() {
                    missing.remove(&key);
                }
            }
            Err(Missing(rva)) => {
                tick["state"]["missingCrcChildren"][&key] = json!(format!("0x{rva:x}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_replay_core::sync_checksum::crc_bytes;

    /// Engine reset fields in 0xa8ec60 / 0xac09e0, in 0xa8b360 / 0xabde60 order.
    #[test]
    fn crc_trigger_pools_reset_layout() {
        let reset = [
            0, 0, 0, 0, 0, 0, 0, 0, // high water marks
            255, 255, 0, 0, 0, 0, 0, 0, // head, live count, tail
            255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0,
        ];
        assert_eq!(execution_pool(true), Ok((0xac, !crc_bytes(!0, &reset))));
        let crc = crc_words(!0, &[0, 2, 0x10003, 0x20002]);
        assert_eq!(
            threads(Queue::Empty, &[], &[0x10003, 0x20002]),
            Ok((0xb4, !crc_bytes(crc, &reset)))
        );
    }

    /// 0xa362f0, 0xabe290 and 0xa8d560 must keep incomplete words out of 0x9708a0.
    #[test]
    fn crc_trigger_pools_withhold_unknown_live_payloads() {
        assert_eq!(threads(Queue::Unported, &[], &[]), Err(Missing(0xa362f0)));
        // A queued player join is one record: its type and player byte (0x13262f0, 0xa35500).
        let (_, word) = threads(Queue::PlayerJoin(9), &[], &[]).unwrap();
        let (_, empty) = threads(Queue::Empty, &[], &[]).unwrap();
        assert_ne!(word, empty);
        assert_eq!(execution_pool(false), Err(Missing(0xa8d560)));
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
