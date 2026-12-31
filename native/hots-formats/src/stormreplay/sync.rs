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
