//! Score accumulation and the two serialized player banks at 0xa09350.

use super::{ReplayNativeWorld, StartupWorld};
use super::super::crcw_54::SnapshotRow;
use hots_replay_core::{
    sync_checksum::subsystems::{BankState, Field, Input},
    tick::TICK,
};
use serde_json::Value;
use std::{collections::{BTreeMap, VecDeque}, sync::Arc};

const PLAYER_COUNT: usize = 16;
const BUILTIN_COUNT: usize = 40;
// 0xa14080 divides the interval at 0x2f6fe14 by 64, and converts the
// window at 0x2f6fe18 to a sample count with 20.12 rounding.
const SAMPLE_INTERVAL: i32 = 0x10000 / 64;
const RATE_WINDOW: usize = (0x5000 / SAMPLE_INTERVAL) as usize;
const RING_CAPACITY: usize = 64;
const COMPACTED_CAPACITY: usize = 32;
const MINUTE: i64 = 60 * 4096;
// 0x9df26f compares the 0x980420 tick difference with 0x2f6fb0c.
const SELECTION_COMMAND_WINDOW: u32 = 16;
const ACTIONS: std::ops::Range<usize> = 0..4;
const COMMANDS: std::ops::Range<usize> = 6..10;

struct CustomScore {
    id: Arc<str>,
    collapse: u32,
    snapshot: bool,
}

struct ScoreCatalog {
    values: Vec<CustomScore>,
    snapshots: Vec<[u32; 6]>,
    /// The score each snapshot observes and its ring size, in the order of `snapshots` (`0xa16f10`).
    observed: Vec<Result<Observed, u32>>,
}

/// A snapshot score: `interval` (`SampleIntervalInSeconds`), `capacity` (`SampleCount`) and the custom score
/// `ScoreToObserve` names; `fixed` marks `Type` Fixed, stored as `value >> 12` (`0x9e0160` -> `0xa177d0`).
#[derive(Clone, Copy)]
struct Observed {
    interval: i32,
    capacity: u32,
    custom: usize,
    fixed: bool,
}

impl ScoreCatalog {
    /// 0xa11390 classifies the ScoreValue links by catalog index, omitting defaults
    /// and standard score aliases. 0xa16040 sizes each score row to the custom count.
    fn new(startup: &StartupWorld) -> Result<Self, u32> {
        const SCORE_CATALOG: u8 = 62;
        const MISSING: u32 = 0xa11390;
        let catalog = &startup.script_catalog;
        let order = catalog.link_order.as_ref().ok_or(MISSING)?;
        let known = order.known_prefix(SCORE_CATALOG).len();
        let (_, links, _) = order.dump().into_iter().nth(usize::from(SCORE_CATALOG)).ok_or(MISSING)?;
        let mut values = Vec::new();
        let mut snapshots = Vec::new();
        let mut observed_names = Vec::new();
        let mut unordered = false;
        for (index, id) in links.into_iter().enumerate() {
            let Some(layers) = catalog.records.get("scorevalue").and_then(|records| records.get(id.as_ref())) else {
                continue;
            };
            if layers.iter().rev().find_map(|r| r.nodes.first()?.attribute("default")) == Some("1") {
                continue;
            }
            let snapshot = match catalog.record_class("scorevalue", &id).map_err(|_| MISSING)? {
                "CScoreValueCustom" => false,
                "CScoreValueSnapshot" => true,
                "CScoreValue" | "CScoreValueStandard" => continue,
                _ => return Err(MISSING),
            };
            // An unordered suffix with one contributing link has a unique serialized order.
            if index >= known && std::mem::replace(&mut unordered, true) {
                return Err(MISSING);
            }
            let get = |field| catalog.get("scorevalue", &id, field).map_err(|_| MISSING);
            let collapse = match get("Collapse")? {
                "Maximize" | "0" => 0,
                "Average" | "1" => 1,
                "Latest" | "2" => 2,
                "Delta" | "3" => 3,
                _ => return Err(MISSING),
            };
            if snapshot {
                let interval = hots_replay_core::catalog_value::parse_fixed(get("SampleIntervalInSeconds")?)
                    .filter(|&value| value > 0).ok_or(MISSING)?;
                snapshots.push([interval as u32, collapse, 0, 0, 0, 0]);
                let capacity = catalog.get("scorevalue", &id, "SampleCount").ok().and_then(|text| text.parse::<u32>().ok());
                let source = catalog.get("scorevalue", &id, "ScoreToObserve").ok().map(str::to_owned);
                observed_names.push((interval, capacity, source));
            }
            values.push(CustomScore { id, collapse, snapshot });
        }
        // 0xa17700: the observed score is a builtin, a custom or a snapshot score; only custom ones are ported.
        let observed = observed_names.into_iter().map(|(interval, capacity, source)| {
            let source = source.ok_or(0x9e0160u32)?;
            let custom = values.iter().position(|value: &CustomScore| value.id.as_ref() == source && !value.snapshot)
                .ok_or(0x9e0160u32)?;
            let fixed = matches!(catalog.get("scorevalue", &source, "Type"), Ok("Fixed" | "1"));
            Ok(Observed { interval, capacity: capacity.filter(|&n| n > 0).ok_or(0xa16f10u32)?, custom, fixed })
        }).collect();
        Ok(Self { values, snapshots, observed })
    }
}

#[derive(Clone)]
struct ScoreRow {
    duration: i32,
    time: i32,
    builtin: [i64; BUILTIN_COUNT],
    custom: Vec<i64>,
}

impl ScoreRow {
    /// 0xa16040 zeros a row while retaining the catalog-sized custom array.
    fn new(custom_count: usize) -> Self {
        Self { duration: 0, time: 0, builtin: [0; BUILTIN_COUNT], custom: vec![0; custom_count] }
    }

    /// 0xa08f00 and 0x2d7d60 serialize the clock, qwords, and counted custom qwords.
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.duration.to_le_bytes());
        out.extend(self.time.to_le_bytes());
        for value in self.builtin {
            out.extend(value.to_le_bytes());
        }
        out.extend((self.custom.len() as u32).to_le_bytes());
        for value in &self.custom {
            out.extend(value.to_le_bytes());
        }
    }

    /// 0xa15e60 accumulates a row using the builtin table at 0x35d0e40 and
    /// the collapse operator of each custom score at bank+0xc6fa4.
    fn accumulate(&mut self, sample: &Self, catalog: &ScoreCatalog) {
        let fraction = (i64::from(sample.duration) << 26) / i64::from(self.duration + sample.duration);
        self.duration = self.duration.wrapping_add(sample.duration);
        for (index, (total, &value)) in self.builtin.iter_mut().zip(&sample.builtin).enumerate() {
            collapse(total, value, u32::from(matches!(index, 5 | 11)), fraction);
        }
        for ((total, &value), score) in self.custom.iter_mut().zip(&sample.custom).zip(&catalog.values) {
            collapse(total, value, score.collapse, fraction);
        }
    }
}

/// 0xa15e60 applies maximize, duration-weighted average or latest in 26-bit fixed point.
fn collapse(total: &mut i64, value: i64, kind: u32, fraction: i64) {
    match kind {
        0 => *total = (*total).max(value),
        1 => {
            let previous = (1 << 26) - fraction;
            let weighted = previous.wrapping_mul(*total)
                .wrapping_add(value.wrapping_mul(fraction))
                .wrapping_add(1 << 25);
            *total = ((weighted as u64) >> 26) as i64;
        }
        2 => *total = value,
        _ => {}
    }
}

#[derive(Default)]
struct PlayerScores {
    counters: [i64; 10],
    active: [i64; 2],
    peak: [i64; 2],
    total: [i64; 2],
    rates: [i64; 2],
    history: VecDeque<(i32, [i64; 2])>,
    /// `+0x24`, `+0x28`, `+0x2c`: the game loops of the last control group update, selection and action.
    control_loop: u32,
    selection_loop: u32,
    action_loop: u32,
    /// Builtin scores 4, 5, 10 and 11 as the last `0xa14080` call left them at `CPlayer+0x230`.
    averages: [i64; 4],
}

impl PlayerScores {
    /// 0xa14080 samples cumulative actions and commands, then computes minute-normalized rates.
    fn sample(&mut self, row: &mut ScoreRow) {
        let totals = [self.counters[ACTIONS].iter().sum::<i64>(), self.counters[COMMANDS].iter().sum()];
        if self.history.back().is_none_or(|(time, _)| row.time - time >= SAMPLE_INTERVAL) {
            if self.history.len() == RING_CAPACITY {
                self.history.pop_front();
            }
            self.history.push_back((row.time, totals));
            let (time, before) = self.history[self.history.len().saturating_sub(RATE_WINDOW + 1)];
            let divisor = i64::from((row.time - time).max(4096));
            self.rates = std::array::from_fn(|i| ((totals[i] - before[i]) * MINUTE + divisor - 1) / divisor);
        }
        row.builtin[..10].copy_from_slice(&self.counters);
        for (slot, (rate, total)) in [4, 10].into_iter().zip(self.rates.into_iter().zip(totals)) {
            row.builtin[slot] = rate;
            let seconds = i64::from(row.time >> 12);
            row.builtin[slot + 1] = if i64::from(row.time) > MINUTE {
                let multiplier = (MINUTE << 8) / seconds;
                (total * multiplier + 0x80000) >> 20
            } else {
                total
            };
        }
        self.averages = [row.builtin[4], row.builtin[5], row.builtin[10], row.builtin[11]];
        for (kind, first) in [13, 20].into_iter().enumerate() {
            row.builtin[first] = self.total[kind];
            row.builtin[first + 3] = self.peak[kind];
            row.builtin[first + 6] = self.active[kind];
        }
    }
}

/// The timer `+0x388` and builtin score 12 (UncontestedCombatTime) of one player (`0x9e2290`).
#[derive(Clone, Copy, Default)]
struct Uncontested {
    timer: i32,
    score: i64,
}

pub(super) struct Banks {
    catalog: Result<ScoreCatalog, u32>,
    players: [PlayerScores; PLAYER_COUNT],
    uncontested: [Uncontested; PLAYER_COUNT],
    uncontested_period: Option<i32>,
    first: [ScoreRow; PLAYER_COUNT],
    second: [ScoreRow; PLAYER_COUNT],
    completed: [Vec<ScoreRow>; PLAYER_COUNT],
    units: BTreeMap<u32, (usize, usize)>,
    missing: Option<u32>,
    next_rollover: i32,
    rollover_interval: i32,
    /// `CPlayer+0x370`, one row per snapshot score.
    rows: [Vec<SnapshotRow>; PLAYER_COUNT],
}

/// The score fields of one `CPlayer` kept here, for the word `0x054`.
pub(super) struct LiveScores<'a> {
    /// Builtin scores this module owns, at their `EScoreValue` indices.
    pub(super) builtin: [(usize, i64); 13],
    /// `+0x24`, `+0x28`, `+0x2c`.
    pub(super) action_loops: [u32; 3],
    /// `+0x388`, the UncontestedCombatTime timer.
    pub(super) uncontested_timer: u32,
    /// `+0x370`.
    pub(super) rows: &'a [SnapshotRow],
}

impl Banks {
    /// 0xa0d1c0 initializes the interval to one second and both banks to empty rows.
    pub(super) fn new(startup: &StartupWorld) -> Self {
        let catalog = ScoreCatalog::new(startup);
        let count = catalog.as_ref().map_or(0, |catalog| catalog.values.len());
        Self {
            catalog,
            players: std::array::from_fn(|_| PlayerScores::default()),
            uncontested: [Uncontested::default(); PLAYER_COUNT],
            uncontested_period: startup.script_catalog.get("game", "Dflt", "UncontestedCombatPeriod").ok()
                .and_then(|text| hots_replay_core::catalog_value::game_time(&text)),
            first: std::array::from_fn(|_| ScoreRow::new(count)),
            second: std::array::from_fn(|_| ScoreRow::new(count)),
            completed: std::array::from_fn(|_| Vec::new()),
            units: BTreeMap::new(),
            missing: None,
            next_rollover: 0,
            rollover_interval: 1,
            rows: std::array::from_fn(|_| Vec::new()),
        }
        .with_rows()
    }

    /// Each player starts with empty rows of the snapshot scores' capacities.
    fn with_rows(mut self) -> Self {
        if let Ok(catalog) = &self.catalog {
            let row: Vec<SnapshotRow> = catalog.observed.iter().map(|observed| SnapshotRow {
                time: 0,
                values: Vec::new(),
                ring: [0, 0, 0, observed.as_ref().map_or(0, |observed| observed.capacity)],
            }).collect();
            self.rows = std::array::from_fn(|_| row.clone());
        }
        self
    }

    /// The custom scores in the order of `CPlayer+0x218` (`0xa11390`); `None` for a snapshot score.
    pub(super) fn custom_scores(&self) -> Result<impl Iterator<Item = Option<&str>>, String> {
        let catalog = self.catalog.as_ref().map_err(|rva| format!("CPlayer CRC: score catalog needs 0x{rva:x}"))?;
        Ok(catalog.values.iter().map(|value| (!value.snapshot).then_some(value.id.as_ref())))
    }

    /// The live score fields of `player`; an error when one of their writers is not ported.
    pub(super) fn live_scores(&self, player: usize) -> Result<LiveScores<'_>, String> {
        let catalog = self.catalog.as_ref().map_err(|rva| format!("CPlayer CRC: score catalog needs 0x{rva:x}"))?;
        if let Some(rva) = self.missing {
            return Err(format!("CPlayer CRC: player scores need 0x{rva:x}"));
        }
        if let Some(Err(rva)) = catalog.observed.iter().find(|observed| observed.is_err()) {
            return Err(format!("CPlayer CRC: a snapshot score needs 0x{rva:x}"));
        }
        let scores = &self.players[player];
        let mut builtin = [(0, 0); 13];
        for (slot, (index, value)) in builtin.iter_mut().zip(
            [0, 1, 2, 3, 6, 7, 8, 9].into_iter().map(|i| (i, scores.counters[i]))
                .chain([4, 5, 10, 11].into_iter().zip(scores.averages))
                .chain([(12, self.uncontested[player].score)]),
        ) {
            *slot = (index, value);
        }
        Ok(LiveScores {
            builtin,
            action_loops: [scores.control_loop, scores.selection_loop, scores.action_loop],
            uncontested_timer: self.uncontested[player].timer as u32,
            rows: &self.rows[player],
        })
    }

    /// The tail of `0x9e2290`, for builtin score 12 (`EScoreValue` UncontestedCombatTime). Damage taken in the previous
    /// loop (`+0x38`) stops the timer, otherwise damage dealt in it (`+0x34`) sets it to CGame.UncontestedCombatPeriod
    /// (`[CGame+0x2bd0]`). While it runs the score counts loops (`0xa171f0(2, 0x100)` = 1), then it is 0 again.
    pub(super) fn advance_uncontested(&mut self, damage_times: &[[i32; 2]; PLAYER_COUNT], game_loop: u32) {
        let previous = game_loop.saturating_sub(1) as i32;
        for (state, &[dealt, taken]) in self.uncontested.iter_mut().zip(damage_times) {
            if taken == previous {
                state.timer = 0;
            } else if dealt == previous {
                match self.uncontested_period {
                    Some(period) => state.timer = period,
                    None => self.missing = Some(0x9e2723),
                }
            }
            if state.timer <= 0 {
                state.score = 0;
            } else {
                // 0xb17a60: one loop at unit time scale.
                state.timer = state.timer.wrapping_sub(hots_replay_core::tick::TICK << 4);
                state.score += 1;
            }
        }
    }

    /// 0xb60730 -> 0x9df2c0 records control group updates, 0xb61410 -> 0x9df310 selections of the active group (10),
    /// 0xb603c0 -> 0x9df200 credits the newer of the two, if recent, to a command; 0x97a6a0 counts orders and targets.
    pub(super) fn observe(&mut self, kind: &str, payload: &Value, player: u8, control: u8, game_loop: u32) {
        let Some(scores) = self.players.get_mut(usize::from(player)) else { return };
        match kind {
            "SControlGroupUpdateEvent" => {
                scores.counters[1] += 1;
                scores.control_loop = game_loop;
                scores.action_loop = game_loop;
            }
            "SSelectionDeltaEvent" => {
                if payload["m_controlGroupId"].as_u64() != Some(10) {
                    return;
                }
                scores.counters[2] += 1;
                scores.selection_loop = game_loop;
                scores.action_loop = game_loop;
            }
            "SCmdEvent" => {
                scores.action_loop = game_loop;
                let (control_loop, selection_loop) = (scores.control_loop, scores.selection_loop);
                if control_loop != 0 || selection_loop != 0 {
                    let (slot, at) = if control_loop <= selection_loop { (8, selection_loop) } else { (7, control_loop) };
                    if game_loop.wrapping_sub(at) < SELECTION_COMMAND_WINDOW {
                        scores.counters[slot] += 1;
                    }
                    (scores.control_loop, scores.selection_loop) = (0, 0);
                }
                let Some(flags) = payload["m_cmdFlags"].as_u64() else {
                    self.missing.get_or_insert(0x97a6a0);
                    return;
                };
                if flags & 0x900 != 0 {
                    scores.counters[0] += 1;
                    let targeted = flags & 8 == 0 && control != 2 && (payload["m_data"].get("TargetPoint").is_some()
                        || payload["m_data"].get("TargetUnit").is_some());
                    scores.counters[3] += i64::from(targeted);
                    if flags & 0x10000 == 0 {
                        scores.counters[6] += 1;
                        scores.counters[9] += i64::from(targeted);
                    }
                }
            }
            _ => {}
        }
    }

    /// The unsupported child to report for 0xa09350 when its input is unavailable.
    pub(super) fn missing_rva(&self) -> Option<u32> {
        self.missing.or_else(|| self.catalog.as_ref().err().copied())
    }

    /// 0xa09350 hashes the two 0xa08f00 banks followed by the rollover and catalog arrays.
    pub(super) fn emit(&self, emit: &mut impl FnMut(Input<'_>)) {
        let mut data = [Vec::new(), Vec::new()];
        let (first, ids, masks, snapshots) = match (self.catalog.as_ref(), self.missing_rva()) {
            (Ok(catalog), None) => {
                for (bank, bytes) in [&self.first, &self.second].into_iter().zip(&mut data) {
                    for row in bank {
                        row.encode(bytes);
                    }
                }
                ([Field::Bytes(&data[0]), Field::Bytes(&data[1])],
                    catalog.values.iter().map(|value| value.collapse).collect(),
                    vec![Field::Word(0); catalog.values.len()], catalog.snapshots.as_slice())
            }
            (_, Some(rva)) => ([Field::Missing(rva); 2], Vec::new(), Vec::new(), &[][..]),
            (Err(_), None) => unreachable!("an invalid score catalog marks its missing child"),
        };
        emit(Input::Banks(&BankState {
            first,
            header: [self.rollover_interval as u32, self.next_rollover as u32],
            ids: &ids,
            records: &masks,
            entries: snapshots,
            // 0xa163d0 clears the freezes, result flags and training queue serial.
            // The supported playback path has no score-enable, result or training-queue writes.
            extra: Field::Words(&[0; BUILTIN_COUNT]),
            short: 0,
            end: [0; 2],
        }));
    }
}

/// 0xa139a0 appends a completed interval, and 0xa0ec10 compacts a full
/// 64-entry history to 32 entries by merging each adjacent pair in place.
fn finish_interval(history: &mut Vec<ScoreRow>, row: &mut ScoreRow, catalog: &ScoreCatalog) -> bool {
    if row.duration == 0 { return false; }
    history.push(std::mem::replace(row, ScoreRow::new(catalog.values.len())));
    if history.len() < RING_CAPACITY { return false; }
    for index in (0..COMPACTED_CAPACITY).rev() {
        let sample = history.remove(index * 2 + 1);
        history[index * 2].accumulate(&sample, catalog);
    }
    true
}

impl ReplayNativeWorld<'_> {
    /// 0x986d2d and 0x98589d call 0xa16950 after their Galaxy phase. It samples
    /// eligible live players and 0xa139a0 flushes the interval when due.
    pub(super) fn sample_score_banks(&mut self) {
        let banks = &mut self.banks_crc;
        let Ok(catalog) = &banks.catalog else { return };
        if banks.missing.is_some() { return; }
        let mut current = BTreeMap::new();
        for (tag, unit) in self.units.iter().filter(|(_, unit)| unit.is_alive()) {
            let player = usize::from(unit.owner);
            if !matches!(self.startup.player_type[player], 1 | 2) { continue; }
            if let Some(&known) = banks.units.get(&tag) {
                if known.0 != player {
                    banks.missing = Some(0x9bbe90);
                    return;
                }
                current.insert(tag, known);
                continue;
            }
            let (Ok(no_score), Ok(structure)) = (
                self.startup.unit_flag(&unit.unit_type, "NoScore"),
                self.startup.unit_attribute(&unit.unit_type, "Structure"),
            ) else {
                banks.missing = Some(0x9e73a0);
                return;
            };
            if no_score { continue; }
            let kind = usize::from(structure);
            current.insert(tag, (player, kind));
            banks.players[player].total[kind] += 1;
        }
        banks.units = current;
        for scores in &mut banks.players { scores.active = [0; 2]; }
        for &(player, kind) in banks.units.values() { banks.players[player].active[kind] += 1; }
        for (player, scores) in banks.players.iter_mut().enumerate() {
            if !matches!(self.startup.player_type[player], 1 | 2) { continue; }
            for kind in 0..2 { scores.peak[kind] = scores.peak[kind].max(scores.active[kind]); }
            let mut sample = ScoreRow::new(catalog.values.len());
            sample.duration = TICK;
            sample.time = self.game_time;
            scores.sample(&mut sample);
            sample.builtin[0x24..0x27].copy_from_slice(&self.units.vital_spent[player]);
            for (slot, value) in [0x1b, 0x1c, 0x1e, 0x1f].into_iter().zip(self.units.damage_scores[player]) {
                sample.builtin[slot] = value;
            }
            sample.builtin[12] = banks.uncontested[player].score;
            if !self.custom_scores.is_empty() {
                for (output, score) in sample.custom.iter_mut().zip(&catalog.values) {
                    if score.snapshot { continue; }
                    let key = (player as u32, score.id.to_string());
                    if let Some(history) = self.custom_scores.get(&key) {
                        *output = i64::from(history.at(self.game_time) as i32);
                    }
                }
            }
            banks.first[player].time = sample.time;
            banks.first[player].accumulate(&sample, catalog);
            // 0xa16f10, at the end of 0xa14080: a snapshot score takes the observed value once per interval.
            for (row, observed) in banks.rows[player].iter_mut().zip(&catalog.observed) {
                let Ok(observed) = observed else { continue };
                if self.game_time.wrapping_sub(row.time) < observed.interval {
                    continue;
                }
                let value = sample.custom[observed.custom];
                row.push(if observed.fixed { value >> 12 } else { value } as u64);
                row.time = self.game_time;
            }
        }
        if self.game_time >> 12 >= banks.next_rollover {
            let mut compacted = false;
            for (history, row) in banks.completed.iter_mut().zip(&mut banks.first) {
                compacted |= finish_interval(history, row, catalog);
            }
            if compacted { banks.rollover_interval <<= 1; }
            banks.next_rollover += banks.rollover_interval;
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
