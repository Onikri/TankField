use serde::Serialize;
use thiserror::Error;

const COMPACT_RECORD_BYTES: usize = 5;
const CHECKPOINT_INTERVAL: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncCheckpoint {
    pub game_loop: u32,
    pub checksum: u16,
}

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("replay.sync.events: incomplete record at byte {offset}")]
    TruncatedRecord { offset: usize },
    #[error("replay.sync.events: unsupported record at byte {offset}")]
    UnsupportedRecord { offset: usize },
    #[error("replay.sync.events: game loop exceeds u32")]
    LoopOverflow,
}

/// Decodes the compact checksum stream, with one checkpoint every 64 loops.
pub(super) fn decode_compact(data: &[u8]) -> Result<Vec<SyncCheckpoint>, SyncError> {
    let records = data.chunks_exact(COMPACT_RECORD_BYTES);
    if !records.remainder().is_empty() {
        return Err(SyncError::TruncatedRecord {
            offset: records.len() * COMPACT_RECORD_BYTES,
        });
    }

    let mut checkpoints = Vec::new();
    let mut game_loop = 0u32;
    for (index, record) in records.enumerate() {
        if record[0] != 1
            || u32::from(record[1]) != CHECKPOINT_INTERVAL
            || record[2] & 1 == 0
            || record[4] > 1
        {
            return Err(SyncError::UnsupportedRecord {
                offset: index * COMPACT_RECORD_BYTES,
            });
        }
        game_loop = game_loop
            .checked_add(CHECKPOINT_INTERVAL)
            .ok_or(SyncError::LoopOverflow)?;

        // The format marker occupies the low bit of record[2]. The final
        // checksum bit is stored separately after the middle eight bits.
        let checksum =
            (u16::from(record[2] & 0xfe) << 8) | (u16::from(record[3]) << 1) | u16::from(record[4]);
        checkpoints.push(SyncCheckpoint {
            game_loop,
            checksum,
        });
    }
    Ok(checkpoints)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_compact_checksums_across_the_byte_boundary() {
        let checkpoints = decode_compact(&[1, 64, 0x55, 0xf2, 0, 1, 64, 0x89, 0x1f, 1]).unwrap();
        assert_eq!(
            checkpoints,
            [
                SyncCheckpoint {
                    game_loop: 64,
                    checksum: 0x55e4,
                },
                SyncCheckpoint {
                    game_loop: 128,
                    checksum: 0x883f,
                },
            ]
        );
    }

    #[test]
    fn reports_the_byte_offset_of_a_malformed_record() {
        let data = [1, 64, 0x55, 0xf2, 0, 1, 64, 0x89, 0x1f, 2];
        assert!(matches!(
            decode_compact(&data),
            Err(SyncError::UnsupportedRecord { offset: 5 })
        ));
        assert!(matches!(
            decode_compact(&data[..9]),
            Err(SyncError::TruncatedRecord { offset: 5 })
        ));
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
