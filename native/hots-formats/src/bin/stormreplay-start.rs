//! Out of a replay, the start of a match without what the players did in it and without who they were: the lobby, the settings and the list of
//! the map's and the game's files stay as they are; of the events only the client's own reports of the beginning are left (`REPORTS`); names
//! and accounts are overwritten in place.
use hots_formats::mpq_write::{archive, Member};
use hots_formats::stormreplay::{EventStream, ReplaySchema, SchemaPolicy, StormReplay};
use hots_game_data::StormMapStorage;
use serde_json::Value;
use std::{error::Error, fs};

const USAGE: &str = "stormreplay-start REPLAY SCHEMA OUT [--fields] [--rename FROM TO]... (as long as the other one, in bytes: the map's file, its title) [--like REPLAY SUM] (the start is to be of the version this one was recorded in; SUM, hexadecimal: what that version's 0xe040c0 gives over its files)";
/// Kept as they are, in the order the game writes them. The others of the game's eleven are written empty.
const KEPT: [&str; 4] = ["replay.details", "replay.initData", "replay.load.info", "replay.attributes.events"];
const EMPTY: [&str; 7] = [
    "replay.message.events", "replay.game.events", "replay.sync.events", "replay.sync.history", "replay.tracker.events",
    "replay.smartcam.events", "replay.resumable.events",
];
/// What the client reports by itself and the map's script waits for: without them the script of the try mode never makes the hero
/// (with them at loop 91, in the recorded match at 90). Everything else in the stream is what somebody did, or their own settings (banks).
const REPORTS: [&str; 5] = [
    "SUserFinishedLoadingSyncEvent", "SUserOptionsEvent", "STriggerSoundLengthSyncEvent", "STriggerCutsceneBookmarkFiredEvent",
    "STriggerCutsceneEndSceneFiredEvent",
];
/// The fields that say who somebody is; beside them `details.m_playerList[].m_toon.m_id`, the number at the handle's end.
const WHO: [&str; 5] = ["m_name", "m_clanTag", "m_battleTag", "m_toonHandle", "m_hotkeyProfile"];

/// Every field of bytes (the decoder gives them as numbers) with its place.
fn strings(value: &Value, path: &str, out: &mut Vec<(String, Vec<u8>)>) {
    match value {
        Value::Object(fields) => fields.iter().for_each(|(k, v)| strings(v, &format!("{path}.{k}"), out)),
        Value::Array(all) if !all.is_empty() && all.iter().all(|v| v.as_u64().is_some_and(|b| b < 256)) => {
            out.push((path.to_owned(), all.iter().map(|v| v.as_u64().unwrap() as u8).collect()))
        }
        Value::Array(all) => all.iter().for_each(|v| strings(v, &format!("{path}[]"), out)),
        _ => {}
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, schema, output, ..] = &args[..] else { return Err(USAGE.into()) };
    let schema: ReplaySchema = serde_json::from_slice(&fs::read(schema)?)?;
    let replay = StormReplay::open(input, &schema, SchemaPolicy::CompatibilityProbe)?;
    let mut fields = Vec::new();
    strings(&replay.details, "details", &mut fields);
    strings(&replay.init_data, "initData", &mut fields);
    let stream = read_events(&replay, &schema, input, &mut fields)?;
    if args.iter().any(|a| a == "--fields") {
        for (path, s) in &fields { println!("{path} {}", s.len()) }
        return Ok(());
    }
    // Somebody else of the same length for each: nothing in the streams moves, and two fields that said the same say the same again.
    let mut others: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (path, bytes) in &fields {
        if !WHO.contains(&path.rsplit('.').next().unwrap()) || others.iter().any(|(from, _)| from == bytes) { continue }
        let n = others.len() + 1;
        let other = if path.ends_with("m_toonHandle") {
            let head = bytes.iter().rposition(|b| *b == b'-').ok_or("a handle without a number")? + 1;
            let number = std::str::from_utf8(&bytes[head..])?.parse::<u64>()?;
            let new = 10u64.pow((bytes.len() - head) as u32 - 1) + n as u64;
            others.push((number_as_written(number, 0), number_as_written(new, number_as_written(number, 0).len())));
            [&bytes[..head], new.to_string().as_bytes()].concat()
        } else {
            let mut name = format!("Player{n}").into_bytes();
            name.resize(bytes.len(), b'_');
            name
        };
        others.push((bytes.clone(), other));
    }
    others.sort_by_key(|(from, _)| std::cmp::Reverse(from.len())); // a name that is a part of another one comes later

    // For finding what the engine wants: --keep A,B leaves these streams as they were, --names leaves who they were (never for a file of ours).
    let kept_too: Vec<&str> = args.iter().position(|a| a == "--keep").and_then(|k| args.get(k + 1)).map(|l| l.split(',').collect()).unwrap_or_default();
    let names = args.iter().any(|a| a == "--names");
    if names { others.clear() }
    let mut renamed = Vec::new();
    for k in args.iter().enumerate().filter(|(_, a)| *a == "--rename").map(|(k, _)| k) {
        let [from, to] = args.get(k + 1..k + 3).ok_or(USAGE)? else { unreachable!() };
        if from.len() != to.len() { return Err(format!("{from} has {} bytes, {to} {}", from.len(), to.len()).into()) }
        let fields: Vec<&str> = fields.iter().filter(|(_, bytes)| bytes == from.as_bytes()).map(|(path, _)| path.split_once('.').unwrap().1).collect();
        if fields.is_empty() { return Err(format!("no field says {from}").into()) }
        renamed.extend(fields.iter().map(|f| f.rsplit('.').next().unwrap().to_owned()));
        others.push((from.clone().into_bytes(), to.clone().into_bytes()));
    }
    let front_of = |raw: Vec<u8>| -> Result<Vec<u8>, Box<dyn Error>> { let end = u32::from_le_bytes(raw[8..12].try_into()?) as usize; Ok(raw[..end].to_vec()) };
    let mut front = front_of(fs::read(input)?)?;
    // Another version of the game: its number and the key of its data in the header, as a replay of that version has them, its number in the
    // client's own report, and in the lobby the sum over its files. That one is not in the replays of the matchmaking: the client compares it
    // with its own 0xe040c0 only where the game was made by the client itself, as in the try mode.
    let mut numbers = Vec::new();
    if let Some(k) = args.iter().position(|a| a == "--like") {
        let [like, own] = args.get(k + 1..k + 3).ok_or(USAGE)? else { unreachable!() };
        let other = StormReplay::open(like, &schema, SchemaPolicy::CompatibilityProbe)?;
        let sum = |r: &StormReplay| r.init_data["m_syncLobbyState"]["m_gameDescription"]["m_modFileSyncChecksum"].as_u64().map(|n| n as u32).ok_or("no sum over the game's files");
        numbers = vec![(sum(&replay)?, u32::from_str_radix(own, 16)?), (replay.header.build, other.header.build)];
        renamed.extend(["m_modFileSyncChecksum", "m_baseBuildNum", "m_buildNum"].map(str::to_owned));
        let (from, to) = (number_as_written(replay.header.build.into(), 0), number_as_written(other.header.build.into(), 0));
        // the key's sixteen bytes stand before the last of the three numbers, with that one's tag and kind between them
        let key = |front: &[u8], number: &[u8]| front.windows(number.len()).rposition(|w| w == number).and_then(|at| front.get(at.checked_sub(18)?..at - 2)).map(<[u8]>::to_vec).ok_or("no key in the header");
        let keys = (key(&front, &from)?, key(&front_of(fs::read(like)?)?, &to)?);
        if from.len() != to.len() { return Err("the numbers of the versions are not equally long".into()) }
        overwrite(&mut front, &[(from, to), keys]);
    }
    let read = StormMapStorage::open(input)?;
    let mut members = Vec::new();
    for name in KEPT {
        let mut bytes = read.read_member(name)?.bytes().to_vec();
        if name == "replay.details" || name == "replay.initData" {
            overwrite(&mut bytes, &others);
        }
        if name == "replay.initData" { for (from, to) in &numbers { overwrite_number(&mut bytes, *from, *to) } }
        members.push(Member { name: name.into(), bytes });
    }
    for name in EMPTY {
        let mut bytes = match name {
            _ if kept_too.iter().any(|k| name.strip_prefix("replay.") == Some(k)) => read.read_member(name)?.bytes().to_vec(),
            "replay.game.events" => stream.clone(),
            _ => Vec::new(),
        };
        overwrite(&mut bytes, &others);
        for (from, to) in &numbers { overwrite_number(&mut bytes, *from, *to) }
        members.push(Member { name: name.into(), bytes });
    }
    fs::write(output, archive(&front, &members))?;

    // Read again: only who somebody is has changed, and nobody of before is left.
    let written = StormReplay::open(output, &schema, SchemaPolicy::CompatibilityProbe)?;
    let differ = |a: &Value, b: &Value| { let mut out = Vec::new(); differences(a, b, "", &mut out); out };
    let mut changed = differ(&replay.details, &written.details);
    changed.extend(differ(&replay.init_data, &written.init_data));
    if let Some(other) = changed.iter().find(|p| !WHO.contains(&p.rsplit('.').next().unwrap()) && !p.ends_with(".m_toon.m_id") && !renamed.iter().any(|f| p.ends_with(f.as_str()))) {
        fs::remove_file(output)?;
        return Err(format!("{other} would have changed too").into());
    }
    let mut left = Vec::new();
    strings(&written.details, "", &mut left);
    strings(&written.init_data, "", &mut left);
    for event in written.events(&schema, EventStream::Game)? { strings(&event?.payload, "", &mut left) }
    if left.iter().any(|(_, b)| others.iter().any(|(from, to)| from == b && from != to)) {
        fs::remove_file(output)?;
        return Err("somebody of before is still named".into());
    }
    println!("{} bytes, {} fields overwritten: {}", fs::metadata(output)?.len(), changed.len(), changed.join(" "));
    Ok(())
}

/// `REPORTS` out of the stream of events, one after the other as they were, each with the loops since the one before it now.
fn read_events(replay: &StormReplay, schema: &ReplaySchema, input: &str, fields: &mut Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, Box<dyn Error>> {
    let read = StormMapStorage::open(input)?;
    let all = read.read_member("replay.game.events")?;
    let (mut out, mut before) = (Vec::new(), 0);
    for event in replay.events(schema, EventStream::Game)? {
        let event = event?;
        if !REPORTS.contains(&event.name.rsplit('.').next().unwrap()) { continue }
        strings(&event.payload, "events", fields);
        let bytes = &all.bytes()[event.bit_offset / 8..(event.bit_offset + event.bit_length) / 8];
        // First two bits: how many follow for the loops, 6, 14 or 22 (whole bytes with the two) or 32.
        let old = match bytes[0] & 3 { 3 => return Err("an event after more than 4 million loops".into()), k => k as usize + 1 };
        let loops = event.game_loop - before;
        out.extend(match loops {
            0..=0x3f => vec![(loops << 2) as u8],
            0x40..=0x3fff => vec![1 | (loops >> 8 << 2) as u8, loops as u8],
            _ => vec![2 | (loops >> 16 << 2) as u8, (loops >> 8) as u8, loops as u8],
        });
        out.extend(&bytes[old..]);
        before = event.game_loop;
    }
    Ok(out)
}

fn overwrite(bytes: &mut [u8], others: &[(Vec<u8>, Vec<u8>)]) {
    for (from, to) in others {
        let mut at = 0;
        while let Some(k) = bytes[at..].windows(from.len()).position(|w| w == from) {
            bytes[at + k..at + k + to.len()].copy_from_slice(to);
            at += k + to.len();
        }
    }
}

/// A number of 32 bits wherever it stands in a packed stream: from any bit on, the high part first, each byte filled from its low end.
fn overwrite_number(bytes: &mut [u8], from: u32, to: u32) {
    let parts = |start: usize| {
        let mut got = 0;
        std::iter::from_fn(move || {
            let at = start + got;
            let take = (8 - at % 8).min(32 - got);
            got += take;
            (take > 0).then(|| (at / 8, at % 8, (1u32 << take) - 1, 32 - got))
        })
    };
    for start in 0..(bytes.len() * 8).saturating_sub(31) {
        if parts(start).all(|(byte, low, mask, shift)| u32::from(bytes[byte]) >> low & mask == from >> shift & mask) {
            for (byte, low, mask, shift) in parts(start) {
                bytes[byte] = bytes[byte] & !((mask << low) as u8) | ((to >> shift & mask) << low) as u8;
            }
        }
    }
}

/// A number of `replay.details` as its bytes stand there, at least `length` of them.
fn number_as_written(value: u64, length: usize) -> Vec<u8> {
    let (mut out, mut rest) = (vec![((value & 0x3f) << 1) as u8], value >> 6);
    while rest != 0 || out.len() < length {
        *out.last_mut().unwrap() |= 0x80;
        out.push((rest & 0x7f) as u8);
        rest >>= 7;
    }
    out
}

fn differences(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) if x.len() == y.len() => x.iter().for_each(|(k, v)| differences(v, &y[k], &format!("{path}.{k}"), out)),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() && !x.iter().all(Value::is_u64) => {
            x.iter().zip(y).for_each(|(v, w)| differences(v, w, &format!("{path}[]"), out))
        }
        _ if a != b => out.push(path.to_owned()),
        _ => {}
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
