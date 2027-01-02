//! Clean Rust reader/writer for the `.hsim` simulation stream (HotS Base98785).
//!
//! The wire format is documented and implemented by the Python host (`decomp/scripts/snapshot_host.py`,
//! `streams.py`) and read by `engine/hots-replay-core/src/sim_host_stream.rs`:
//!
//! - header (20 bytes): `b"HSIM1\0\0\0"`, u32 version (1), u32 unit record size (64), u32 image codec variant (14
//!   in the reference streams);
//! - frame (20 bytes + `count * 64`): u32 magic `0x4D495346` (`FSIM`), u32 game time (`loop << 8`), u32 state
//!   checksum (`FRAME_OBJECT + 0xA13C4`, written by `0x132cc20`), u32 flags (bit 0: desync byte `+0x79` set),
//!   u32 unit count, then unit records;
//! - end record (12 bytes): u32 magic `0x444E4546` (`FEND`), u32 game time, u32 reason (0 replay ended, 1 tick
//!   limit, 2 error).
//!
//! `push_frame` takes the raw unit-record bytes so a frame read from an existing stream is re-emitted
//! byte-for-byte; `UnitRecord` is the typed view of a 64-byte record.

pub mod hsim;

pub use hsim::{
    EndRecord, Frame, HsimError, HsimHeader, HsimReader, HsimRecord, HsimWriter,
    UnitRecord, END_MAGIC, END_REASON_ERROR, END_REASON_REPLAY_ENDED, END_REASON_TICK_LIMIT,
    FRAME_MAGIC, HSIM_MAGIC, HSIM_VERSION, UNIT_RECORD_SIZE,
};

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
