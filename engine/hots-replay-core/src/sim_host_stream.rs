//! Reader of the sim-host stream (`.hsim`): the state of every unit after every game loop, produced by running the
//! game's own simulation on a full memory snapshot (`decomp/scripts/snapshot_host.py`).
//!
//! [сессия sim-host, 2026-12-01] Format (little endian), written by `snapshot_host.py`:
//! - header: `b"HSIM1\0\0\0"`, u32 version (1), u32 unit record size (64), u32 position codec variant;
//! - frame: u32 magic `0x4D495346`, u32 game time (`loop << 8`), u32 state checksum (`0x132cc20`, frame object
//!   `+0xa13c4`), u32 flags (bit 0: the game's desync flag `+0x79`), u32 unit count, then the unit records.
//!   The frame computes the checksum before its step: the checksum in the frame of loop L is that of the state
//!   after loop L - 1, the one the game compared with replay.sync checkpoint L - 1 [сессия sim-host, 2026-12-02];
//! - end: u32 magic `0x444E4546`, u32 game time, u32 reason (0 replay ended, 1 tick limit, 2 error).
//!
//! Unit record (64 bytes), fields as the game keeps them (`unit +offset`): u16 list index, u16 flags (`+0x38`,
//! `+0x39 << 8`; `+0x39 & 4` = dead), u32 tag (`+0x10`, `index << 22 | recycle`), u32 type id (type record `+0x48`),
//! u8 player (`+0x44`), u8 control player (`+0x5e`), u8 movement state (`+0xa3`), u8 padding, i32 x, i32 y (decoded
//! `+0x60`, 1/4096 cell), i32 z (`+0x6c`), i32 facing (`+0x7c`), i32 vx, i32 vy (`+0x74`, per loop), i32 life max
//! (`+0x220`), life damage (`+0x22c`), shield max (`+0x224`), shield damage (`+0x230`), energy max (`+0x228`),
//! energy (`+0x234`) - vitals in 1/4096.

use crate::fixed::Vec2Fixed;
use std::{
    fmt,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

pub const SIM_HOST_MAGIC: &[u8; 8] = b"HSIM1\0\0\0";
const FRAME_MAGIC: u32 = 0x4D49_5346;
const END_MAGIC: u32 = 0x444E_4546;
pub const SIM_HOST_UNIT_RECORD: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimHostUnit {
    pub index: u16,
    pub flags: u16,
    pub tag: u32,
    pub type_id: u32,
    pub player: u8,
    pub control_player: u8,
    pub movement_state: u8,
    pub position: Vec2Fixed,
    pub z: i32,
    pub facing: i32,
    pub velocity: Vec2Fixed,
    pub life_max: i32,
    pub life_damage: i32,
    pub shield_max: i32,
    pub shield_damage: i32,
    pub energy_max: i32,
    pub energy: i32,
}

impl SimHostUnit {
    /// `+0x39 & 4`: dead (heroes stay in the unit list while dead).
    pub fn is_dead(&self) -> bool {
        self.flags & 0x0400 != 0 || (self.life_max > 0 && self.life_damage >= self.life_max)
    }

    /// The tag in the replay tracker's form (`index << 18 | recycle`).
    pub fn tracker_tag(&self) -> u32 {
        (self.tag >> 22) << 18 | (self.tag & 0x3_FFFF)
    }

    pub fn life(&self) -> i32 {
        self.life_max - self.life_damage
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimHostFrame {
    pub game_loop: u32,
    pub checksum: u32,
    pub desync: bool,
    pub units: Vec<SimHostUnit>,
}

#[derive(Debug)]
pub enum SimHostError {
    Io(io::Error),
    Format(&'static str),
}

impl fmt::Display for SimHostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "sim-host stream: {error}"),
            Self::Format(what) => write!(f, "sim-host stream: {what}"),
        }
    }
}

impl std::error::Error for SimHostError {}

impl From<io::Error> for SimHostError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

enum Source {
    Memory(Vec<u8>),
    File(File),
}

impl Source {
    /// Fills `buffer` from `at`; false when the source is shorter.
    fn read(&self, at: usize, buffer: &mut [u8]) -> io::Result<bool> {
        match self {
            Self::Memory(data) => {
                let Some(found) = data.get(at..at + buffer.len()) else {
                    return Ok(false);
                };
                buffer.copy_from_slice(found);
                Ok(true)
            }
            Self::File(file) => {
                let mut file = file; // reading through &File moves the shared cursor: every read seeks first
                file.seek(SeekFrom::Start(at as u64))?;
                match file.read_exact(buffer) {
                    Ok(()) => Ok(true),
                    Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
                    Err(error) => Err(error),
                }
            }
        }
    }
}

/// A stream with an index of its frames by game loop. The units stay in the file and are read frame by frame; a stream
/// that is still being written grows with `refresh`.
pub struct SimHostStream {
    source: Source,
    /// (game loop, byte offset of the frame header, units)
    frames: Vec<(u32, usize, u32)>,
    /// Where the next frame header is expected.
    next: usize,
    pub variant: u32,
    /// `Some(reason)` when the stream ends with an end record.
    pub end_reason: Option<u32>,
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn i32_at(data: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

impl SimHostStream {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, SimHostError> {
        Self::from_source(Source::File(File::open(path)?))
    }

    /// Accepts a stream that is still being written: a torn last frame is left out.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, SimHostError> {
        Self::from_source(Source::Memory(data))
    }

    fn from_source(source: Source) -> Result<Self, SimHostError> {
        let mut head = [0; 20];
        if !source.read(0, &mut head)? || &head[..8] != SIM_HOST_MAGIC {
            return Err(SimHostError::Format("not a sim-host stream"));
        }
        let version = u32_at(&head, 8).unwrap();
        let record = u32_at(&head, 12).unwrap() as usize;
        if version != 1 || record != SIM_HOST_UNIT_RECORD {
            return Err(SimHostError::Format("unsupported version or record size"));
        }
        let mut stream = Self {
            source,
            frames: Vec::new(),
            next: 20,
            variant: u32_at(&head, 16).unwrap(),
            end_reason: None,
        };
        stream.refresh()?;
        Ok(stream)
    }

    /// Takes in the frames written since the last call; returns how many.
    pub fn refresh(&mut self) -> Result<usize, SimHostError> {
        let before = self.frames.len();
        while self.end_reason.is_none() {
            let mut head = [0; 12];
            if !self.source.read(self.next, &mut head)? {
                break;
            }
            match u32_at(&head, 0).unwrap() {
                END_MAGIC => self.end_reason = u32_at(&head, 8),
                FRAME_MAGIC => {
                    let mut count = [0; 4];
                    if !self.source.read(self.next + 16, &mut count)? {
                        break;
                    }
                    let count = u32::from_le_bytes(count);
                    let end = self.next + 20 + count as usize * SIM_HOST_UNIT_RECORD;
                    if !self.source.read(end - 1, &mut [0])? {
                        break;
                    }
                    self.frames.push((u32_at(&head, 4).unwrap() >> 8, self.next, count));
                    self.next = end;
                }
                _ => return Err(SimHostError::Format("bad frame magic")),
            }
        }
        Ok(self.frames.len() - before)
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn first_loop(&self) -> Option<u32> {
        self.frames.first().map(|frame| frame.0)
    }

    pub fn last_loop(&self) -> Option<u32> {
        self.frames.last().map(|frame| frame.0)
    }

    /// The state after `game_loop`, or after the last loop before it that the stream holds.
    pub fn frame_at(&self, game_loop: u32) -> Option<SimHostFrame> {
        let slot = match self.frames.binary_search_by_key(&game_loop, |frame| frame.0) {
            Ok(slot) => slot,
            Err(0) => return None,
            Err(slot) => slot - 1,
        };
        let (_, at, count) = self.frames[slot];
        let mut data = vec![0; 20 + count as usize * SIM_HOST_UNIT_RECORD];
        self.source.read(at, &mut data).ok()?.then(|| Self::decode(&data))
    }

    fn decode(data: &[u8]) -> SimHostFrame {
        let time = u32_at(data, 4).unwrap();
        let checksum = u32_at(data, 8).unwrap();
        let flags = u32_at(data, 12).unwrap();
        let count = u32_at(data, 16).unwrap() as usize;
        let units = (0..count)
            .map(|k| {
                let r = 20 + k * SIM_HOST_UNIT_RECORD;
                SimHostUnit {
                    index: u16::from_le_bytes([data[r], data[r + 1]]),
                    flags: u16::from_le_bytes([data[r + 2], data[r + 3]]),
                    tag: u32_at(data, r + 4).unwrap(),
                    type_id: u32_at(data, r + 8).unwrap(),
                    player: data[r + 12],
                    control_player: data[r + 13],
                    movement_state: data[r + 14],
                    position: Vec2Fixed::from_raw(i32_at(data, r + 16), i32_at(data, r + 20)),
                    z: i32_at(data, r + 24),
                    facing: i32_at(data, r + 28),
                    velocity: Vec2Fixed::from_raw(i32_at(data, r + 32), i32_at(data, r + 36)),
                    life_max: i32_at(data, r + 40),
                    life_damage: i32_at(data, r + 44),
                    shield_max: i32_at(data, r + 48),
                    shield_damage: i32_at(data, r + 52),
                    energy_max: i32_at(data, r + 56),
                    energy: i32_at(data, r + 60),
                }
            })
            .collect();
        SimHostFrame {
            game_loop: time >> 8,
            checksum,
            desync: flags & 1 != 0,
            units,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(index: u16, tag: u32, x: i32, y: i32, flags: u16) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend_from_slice(&index.to_le_bytes());
        r.extend_from_slice(&flags.to_le_bytes());
        r.extend_from_slice(&tag.to_le_bytes());
        r.extend_from_slice(&7u32.to_le_bytes());
        r.extend_from_slice(&[3, 3, 4, 0]);
        for v in [x, y, 0, 0, 1, 2, 4096, 0, 0, 0, 0, 0] {
            r.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(r.len(), SIM_HOST_UNIT_RECORD);
        r
    }

    fn stream(frames: &[(u32, Vec<Vec<u8>>)], end: bool) -> Vec<u8> {
        let mut data = SIM_HOST_MAGIC.to_vec();
        for v in [1u32, SIM_HOST_UNIT_RECORD as u32, 14] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        for (game_loop, units) in frames {
            for v in [FRAME_MAGIC, game_loop << 8, 0xABCD, 0, units.len() as u32] {
                data.extend_from_slice(&v.to_le_bytes());
            }
            for unit in units {
                data.extend_from_slice(unit);
            }
        }
        if end {
            for v in [END_MAGIC, 0, 0] {
                data.extend_from_slice(&v.to_le_bytes());
            }
        }
        data
    }

    #[test]
    fn frames_by_loop() {
        let tag = 285 << 22 | 1;
        let data = stream(
            &[
                (10, vec![record(285, tag, 4096 * 120, 4096 * 60, 0x20)]),
                (11, vec![record(285, tag, 4096 * 121, 4096 * 60, 0x400)]),
            ],
            true,
        );
        let s = SimHostStream::from_bytes(data).unwrap();
        assert_eq!((s.first_loop(), s.last_loop(), s.end_reason), (Some(10), Some(11), Some(0)));
        assert!(s.frame_at(9).is_none());
        let frame = s.frame_at(12).unwrap();
        assert_eq!(frame.game_loop, 11);
        let unit = frame.units[0];
        assert_eq!(unit.position, Vec2Fixed::from_ints(121, 60));
        assert!(unit.is_dead());
        assert_eq!(unit.tracker_tag(), 285 << 18 | 1);
        assert!(!s.frame_at(10).unwrap().units[0].is_dead());
    }

    #[test]
    fn torn_tail_is_left_out() {
        let mut data = stream(&[(5, vec![record(1, 1 << 22, 0, 0, 0)])], false);
        data.extend_from_slice(&FRAME_MAGIC.to_le_bytes());
        data.extend_from_slice(&(6u32 << 8).to_le_bytes());
        let s = SimHostStream::from_bytes(data).unwrap();
        assert_eq!(s.frame_count(), 1);
        assert_eq!(s.end_reason, None);
    }

    #[test]
    fn a_growing_file_is_followed() {
        let path = std::env::temp_dir().join(format!("hsim-growing-{}.hsim", std::process::id()));
        let whole = stream(&[(1, vec![record(1, 1 << 22, 4096, 0, 0)]), (2, vec![record(1, 1 << 22, 8192, 0, 0)])], true);
        std::fs::write(&path, &whole[..20 + 84 + 30]).unwrap();
        let mut s = SimHostStream::open(&path).unwrap();
        assert_eq!((s.last_loop(), s.refresh().unwrap()), (Some(1), 0));
        std::fs::write(&path, &whole).unwrap();
        assert_eq!((s.refresh().unwrap(), s.last_loop(), s.end_reason), (1, Some(2), Some(0)));
        assert_eq!(s.frame_at(2).unwrap().units[0].position, Vec2Fixed::from_ints(2, 0));
        std::fs::remove_file(&path).unwrap();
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
