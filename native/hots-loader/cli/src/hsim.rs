//! `.hsim` writer matching the Base98785 host stream format.
//!
//! Layout (little endian):
//! * header (20 B): `HSIM1\0\0\0`, version `1`, record size `64`, codec variant;
//! * frames: `FSIM`, game time (`loop << 8`), state checksum, flags, unit count,
//!   `count` 64-byte unit records;
//! * end (12 B): `FEND`, game time, reason (`0` replay end, `1` tick limit,
//!   `2` error).
//!
//! The partial-tick world of `bootstrap` does not expose the 64-byte unit
//! records yet, so the loader never invents frames: it only calls this writer
//! when a full set of real 64-byte records is available.

use crate::{LoaderError, LoadResult};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub const HSIM_MAGIC: &[u8; 8] = b"HSIM1\0\0\0";
pub const HSIM_VERSION: u32 = 1;
pub const UNIT_RECORD_SIZE: usize = 64;
pub const DEFAULT_VARIANT: u32 = 14;
pub const FRAME_MAGIC: u32 = 0x4D49_5346; // "FSIM"
pub const END_MAGIC: u32 = 0x444E_4546; // "FEND"
pub const END_REASON_REPLAY_ENDED: u32 = 0;
pub const END_REASON_TICK_LIMIT: u32 = 1;
pub const END_REASON_ERROR: u32 = 2;
pub const HSIM_HEADER_SIZE: usize = 20;
pub const FRAME_HEADER_SIZE: usize = 20;
pub const END_RECORD_SIZE: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub time: u32,
    pub checksum: u32,
    pub flags: u32,
    pub units: Vec<u8>,
}

impl Frame {
    pub fn loop_index(&self) -> u32 {
        self.time >> 8
    }

    pub fn unit_count(&self) -> usize {
        self.units.len() / UNIT_RECORD_SIZE
    }

    pub fn encoded_len(&self) -> usize {
        FRAME_HEADER_SIZE + self.units.len()
    }
}

pub struct HsimWriter<W: Write> {
    out: W,
    variant: u32,
    frames: u64,
    last_time: u32,
    finished: bool,
    end_reason: u32,
}

impl<W: Write> HsimWriter<W> {
    pub fn new(mut out: W, variant: u32) -> io::Result<Self> {
        out.write_all(HSIM_MAGIC)?;
        out.write_all(&HSIM_VERSION.to_le_bytes())?;
        out.write_all(&(UNIT_RECORD_SIZE as u32).to_le_bytes())?;
        out.write_all(&variant.to_le_bytes())?;
        Ok(Self {
            out,
            variant,
            frames: 0,
            last_time: 0,
            finished: false,
            end_reason: END_REASON_REPLAY_ENDED,
        })
    }

    pub fn variant(&self) -> u32 {
        self.variant
    }

    pub fn frames_written(&self) -> u64 {
        self.frames
    }

    pub fn last_time(&self) -> u32 {
        self.last_time
    }

    pub fn set_end_reason(&mut self, reason: u32) {
        self.end_reason = reason;
    }

    pub fn push_frame(
        &mut self,
        time: u32,
        checksum: u32,
        flags: u32,
        units: &[u8],
    ) -> io::Result<()> {
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "hsim writer already finished",
            ));
        }
        if units.len() % UNIT_RECORD_SIZE != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unit records must be 64 bytes each",
            ));
        }
        let count = (units.len() / UNIT_RECORD_SIZE) as u32;
        self.out.write_all(&FRAME_MAGIC.to_le_bytes())?;
        self.out.write_all(&time.to_le_bytes())?;
        self.out.write_all(&checksum.to_le_bytes())?;
        self.out.write_all(&flags.to_le_bytes())?;
        self.out.write_all(&count.to_le_bytes())?;
        self.out.write_all(units)?;
        self.frames += 1;
        self.last_time = time;
        Ok(())
    }

    pub fn push_loop(
        &mut self,
        loop_index: u32,
        checksum: u32,
        flags: u32,
        units: &[u8],
    ) -> io::Result<()> {
        self.push_frame(loop_index << 8, checksum, flags, units)
    }

    pub fn finish_with(&mut self, time: u32, reason: u32) -> io::Result<()> {
        if self.finished {
            return Ok(());
        }
        self.out.write_all(&END_MAGIC.to_le_bytes())?;
        self.out.write_all(&time.to_le_bytes())?;
        self.out.write_all(&reason.to_le_bytes())?;
        self.out.flush()?;
        self.finished = true;
        Ok(())
    }

    pub fn finish(&mut self) -> io::Result<()> {
        self.finish_with(self.last_time, self.end_reason)
    }

    pub fn into_inner(self) -> W {
        self.out
    }
}

impl HsimWriter<BufWriter<File>> {
    pub fn create(path: impl AsRef<Path>, variant: u32) -> io::Result<Self> {
        let file = File::create(path)?;
        Self::new(BufWriter::new(file), variant)
    }
}

/// Parse the 20-byte header of a `.hsim` stream.
pub fn parse_header(bytes: &[u8]) -> LoadResult<(u32, u32, u32)> {
    if bytes.len() < HSIM_HEADER_SIZE || &bytes[..8] != HSIM_MAGIC {
        return Err(LoaderError::msg("hsim: bad or truncated header"));
    }
    Ok((
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        u32::from_le_bytes(bytes[12..16].try_into().unwrap()),
        u32::from_le_bytes(bytes[16..20].try_into().unwrap()),
    ))
}

/// Parse one frame at `offset`, returning the frame and the next offset.
pub fn parse_frame(bytes: &[u8], offset: usize) -> LoadResult<Option<(Frame, usize)>> {
    if bytes.len().saturating_sub(offset) < FRAME_HEADER_SIZE {
        return Ok(None);
    }
    let magic = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
    if magic != FRAME_MAGIC {
        return Ok(None);
    }
    let time = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
    let checksum = u32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap());
    let flags = u32::from_le_bytes(bytes[offset + 12..offset + 16].try_into().unwrap());
    let count = u32::from_le_bytes(bytes[offset + 16..offset + 20].try_into().unwrap()) as usize;
    let units_len = count
        .checked_mul(UNIT_RECORD_SIZE)
        .ok_or_else(|| LoaderError::msg("hsim: unit count overflow"))?;
    let end = offset
        .checked_add(FRAME_HEADER_SIZE)
        .and_then(|v| v.checked_add(units_len))
        .ok_or_else(|| LoaderError::msg("hsim: frame size overflow"))?;
    if bytes.len() < end {
        return Err(LoaderError::msg("hsim: truncated frame"));
    }
    Ok(Some((
        Frame {
            time,
            checksum,
            flags,
            units: bytes[offset + FRAME_HEADER_SIZE..end].to_vec(),
        },
        end,
    )))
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
