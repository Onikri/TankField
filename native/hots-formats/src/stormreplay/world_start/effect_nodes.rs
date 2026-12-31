//! CRC word 0x70 (`0xa1bbd0` -> `0xa18aa0`): the living effect contexts, oldest first. The list and the lives
//! are [`super::context_life`]; no count goes before them.

use super::{context_life::Contexts, unit_pool::UnitPool, StartupWorld};
use hots_replay_core::sync_checksum::subsystems::{Field, Input};

pub(super) fn checksum(contexts: &Contexts, startup: &StartupWorld, units: &UnitPool) -> Result<u32, String> {
    let bytes = contexts.sync_bytes(&mut |tag| super::effect_persistent::unit_location(startup, units, tag))?;
    Input::Objects(&[Field::Bytes(&bytes)])
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("effect node CRC: needs 0x{:x} live fields", rva.0))
}
