//! What the engine has written of the loops (match.hsim, play/hsim.rs): every unit after every loop.
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const HEADER: usize = 20;
const FRAME_HEADER: usize = 20;
const ROW: usize = 64;
const FRAME: u32 = 0x4D49_5346;

pub struct Frame {
    pub at: u32,
    rows: Vec<u8>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Row {
    pub tag: u32,
    pub kind: u32,
    pub player: u8,
    /// A dead hero keeps his unit, with a whole life of its own (as replay-analytics, telemetry.rs, `alive`).
    pub alive: bool,
    pub at: [f32; 3],
    pub life: f32,
    pub life_max: f32,
    pub shield: f32,
}
impl Frame {
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        self.rows.chunks_exact(ROW).map(|row| {
            let word = |k: usize| u32::from_le_bytes(row[k..k + 4].try_into().unwrap());
            let real = |k: usize| word(k) as i32 as f32 / 4096.0;
            Row { tag: word(4), kind: word(8), player: row[12], alive: row[3] & 0x06 == 0, at: [real(16), real(20), real(24)], life: real(40) - real(44), life_max: real(40), shield: real(48) - real(52) }
        })
    }
    pub fn is_as(&self, other: &Self) -> bool {
        self.rows == other.rows
    }
    /// The same for these units alone, by tag.
    pub fn is_as_for(&self, other: &Self, units: &[(u32, u8)]) -> bool {
        let of = |frame: &Self| -> Vec<Vec<u8>> {
            let is_one = |row: &&[u8]| units.iter().any(|unit| unit.0.to_le_bytes() == row[4..8]);
            frame.rows.chunks_exact(ROW).filter(is_one).map(<[u8]>::to_vec).collect()
        };
        of(self) == of(other)
    }
}

/// The loops `from` to `to`. None: the last of them is not in the file yet.
pub fn read(stream: &Path, from: u32, to: u32) -> std::io::Result<Option<Vec<Frame>>> {
    let (frames, is_whole) = read_written(stream, from, to)?;
    Ok(is_whole.then_some(frames))
}
/// Those of them that are in the file already, and whether these are all.
pub fn read_written(stream: &Path, from: u32, to: u32) -> std::io::Result<(Vec<Frame>, bool)> {
    let mut file = BufReader::with_capacity(1 << 20, File::open(stream)?);
    let mut frames = Vec::new();
    let mut head = [0u8; FRAME_HEADER];
    file.read_exact(&mut head[..HEADER])?;
    loop {
        if file.read_exact(&mut head).is_err() {
            return Ok((frames, false));
        }
        let word = |k: usize| u32::from_le_bytes(head[k..k + 4].try_into().unwrap());
        if word(0) != FRAME {
            return Ok((frames, false));
        }
        let (at, size) = (word(4) >> 8, word(16) as usize * ROW);
        if at < from {
            file.seek_relative(size as i64)?;
            continue;
        }
        let mut rows = vec![0; size];
        if file.read_exact(&mut rows).is_err() {
            return Ok((frames, false));
        }
        frames.push(Frame { at, rows });
        if at >= to {
            return Ok((frames, true));
        }
    }
}

/// What a player's hero has gone through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Total {
    /// Life and shields it lost, and life it got back, each loop for itself.
    pub lost: f32,
    pub healed: f32,
    pub deaths: u32,
    /// The part of its life at the end.
    pub left: f32,
}
/// `heroes`: tag and player.
pub fn totals(frames: &[Frame], heroes: &[(u32, u8)]) -> BTreeMap<u8, Total> {
    let mut totals: BTreeMap<u8, Total> = heroes.iter().map(|(_, player)| (*player, Total::default())).collect();
    for (tag, player) in heroes {
        let total = totals.get_mut(player).unwrap();
        let mut before: Option<Row> = None;
        for frame in frames {
            let row = frame.rows().find(|row| row.tag == *tag).filter(|row| row.alive && row.life > 0.0);
            match (before, row) {
                (Some(before), Some(row)) => {
                    let life = row.life - before.life;
                    total.lost += (-life).max(0.0) + (before.shield - row.shield).max(0.0);
                    total.healed += life.max(0.0);
                }
                (Some(before), None) => (total.lost, total.deaths) = (total.lost + before.life, total.deaths + 1),
                _ => {}
            }
            before = row;
        }
        total.left = before.map_or(0.0, |row| row.life / row.life_max.max(1.0));
    }
    totals
}
/// Where the heroes went, a place every `step` loops, until they died or the frames end.
pub fn ways(frames: &[Frame], heroes: &[(u32, u8)], step: u32) -> BTreeMap<u8, Vec<[f32; 2]>> {
    let way = |tag: u32| {
        let rows = frames.iter().step_by(step.max(1) as usize).map(move |frame| frame.rows().find(|row| row.tag == tag && row.alive && row.life > 0.0));
        rows.take_while(Option::is_some).flatten().map(|row| [row.at[0], row.at[1]]).collect()
    };
    heroes.iter().map(|(tag, player)| (*player, way(*tag))).collect()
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
