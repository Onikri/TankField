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
