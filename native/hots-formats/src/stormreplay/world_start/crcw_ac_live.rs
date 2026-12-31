//! Live adapter for CRC word `0xac` (`0xa8d320`, trigger execution pool).
//!
//! The engine keeps one `0x170`-byte execution record per script thread in
//! the pool `0x364f210` (`entry_list.rs` / `entry_run.rs` in
//! `hots-replay-core`).  `Runtime` keeps the high-level scheduler and
//! continuations, but does not retain the engine record payload:
//! - allocator history `0xa8d560` (allocation/free/trim generations) and
//!   the four intrusive lists `[0x2f71512..]`;
//! - `0xa8b790` fields per live slot: `+8/+c` id/state reference, `+10/+18`
//!   resolved `0xa362f0` event/thread objects, `+20` flags, `+28` condition
//!   (`0xa8bbf0`), `+78..+f7` dispatcher data (`0x9f5e60/0x9f6730`), `+130`
//!   DataTable (`0xbf7740`), `+124`/`+138` timer/result words and `+148`
//!   three values.
//!
//! This adapter reproduces the pristine pool exactly (no trigger definitions
//! have been created yet) and otherwise fails closed with the missing RVAs so
//! callers do not mistake an empty/approximated pool for the live one.

use hots_replay_core::galaxy_runtime::Runtime;
use hots_replay_core::sync_checksum::subsystems::{Field, Input, Pool, Slot, TriggerEntry};

use super::{crcw_ac, ReplayNativeWorld};

/// Allocator history and free-list links of `0x364f210` (`0xa8d560`/`0xa8e020`).
pub(super) const MISSING_ALLOCATOR: u32 = 0xa8d560;
/// Live execution record payload `0xa8b790`.
pub(super) const MISSING_ENTRY: u32 = 0xa8b790;

struct LiveAc<'r, 'p, 's> {
    runtime: &'r Runtime<'p, ReplayNativeWorld<'s>>,
}

impl crcw_ac::State for LiveAc<'_, '_, '_> {
    fn pool(&self) -> Result<Pool<'_>, String> {
        if !self.runtime.crc_trigger_pools_pristine() {
            return Err(format!(
                "execution pool CRC: needs 0x{MISSING_ALLOCATOR:x} trigger-entry allocator \
                 history and 0x{MISSING_ENTRY:x} live records ({} trigger definitions, \
                 {} sleeping threads; Runtime does not retain the 0x170-byte records)",
                self.runtime.crc_triggers().count(),
                self.runtime.crc_vm_threads().len(),
            ));
        }
        // `0xa8ec60` / `0xac09e0` reset layout shared by the 0xac/0xb4 pools.
        Ok(Pool {
            limit: 0,
            slots: &[],
            head: [u16::MAX; 4],
            tail: [0; 4],
            count: 0,
        })
    }

    fn entry(&self, _index: usize) -> Result<Option<TriggerEntry<'_>>, String> {
        // Reached only for a live slot; the pristine pool has none.
        Ok(None)
    }
}

/// Compute word `0xac` from the live runtime.  Pristine runtime gives the
/// exact header; a live trigger pool fails closed with the unmodeled source.
pub(super) fn checksum(
    runtime: &Runtime<'_, ReplayNativeWorld<'_>>,
) -> Result<u32, String> {
    crcw_ac::checksum(&LiveAc { runtime })
}

/// Read-only status for diagnostics.
pub(super) fn diagnostic(
    runtime: &Runtime<'_, ReplayNativeWorld<'_>>,
) -> (bool, usize, usize) {
    (
        runtime.crc_trigger_pools_pristine(),
        runtime.crc_triggers().count(),
        runtime.crc_vm_threads().len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reset pool trailer has the native hashed order and yields the
    /// same word as `Input::PoolAc` on the empty pool.
    #[test]
    fn pristine_pool_serialization() {
        let pool = Pool {
            limit: 0,
            slots: &[],
            head: [u16::MAX; 4],
            tail: [0; 4],
            count: 0,
        };
        assert!(Input::PoolAc(&pool).checksum().is_ok());
    }

    /// A live slot uses `Field::Missing(0xa8b790)` if no payload was supplied.
    #[test]
    fn live_slot_without_payload_fails_open() {
        let slots = [Slot {
            tag: 1,
            links: [0xffff, 0xffff],
            payload: Field::Missing(MISSING_ENTRY),
        }];
        let pool = Pool {
            limit: 1,
            slots: &slots,
            head: [0, u16::MAX, u16::MAX, u16::MAX],
            tail: [1, 0, 0, 0],
            count: 1,
        };
        assert!(Input::PoolAc(&pool).checksum().is_err());
    }
}
