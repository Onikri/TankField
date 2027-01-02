//! Decoder for the MPQ `replay.attributes.events` member (`0x9f7010`).
//!
//! Engine RVAs (Base98785, image base `0x7ff6f08f0000`):
//! - `0x134b370`, `0x134c6d0`, `0x134cf50`: replay archive member `"replay.attributes.events"` (`0x393e138`).
//! - `0xd012b0` (`0xd0194d..0xd0196f`): during replay load, if the member stream is non-empty, resets
//!   the cursor and calls `0x9f59c0` -> `0x9f7010` targeting `0x3eba5a0 + 0x2638` (`0x9fb020`).
//! - `0x9f7010`: reads `source` (`i8`, sign-extended to `i32` at `+0`), `default_header` (`i32` LE at `+4`),
//!   `count` (`u32` LE at `+8`), then `count` 13-byte records into `+0x18`: `{i32 header, i32 id, u8 scope,
//!   u32 value}` (`header`, `id` as 4-byte LE, `scope` as `u8`, `value` via `0x2d53e0(..., 1)` 4-byte raw
//!   copy on LE x86_64). All scopes are preserved verbatim.
//! - `0x9f8220`: serializer mirror writing the exact same 9-byte header + `count * 13`-byte records.

use super::wire::WireError;

const MAX_ATTRIBUTES: usize = 1 << 20;
const HEADER_BYTES: usize = 9;
const RECORD_BYTES: usize = 13;

/// One 13-byte record from `replay.attributes.events` stored in the `0x10`-byte runtime entry
/// `{i32 header, i32 id, u8 scope, u32 value}` (`0x9f7010`, `0x9fb110`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayAttributeEntry {
    pub header: i32,
    pub id: i32,
    pub scope: u8,
    pub value: u32,
}

/// Decoded `replay.attributes.events` store matching `0x3eba5a0 + 0x2638` (`0x9f7010`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayAttributes {
    /// Version / source byte (`*(i32*)(store + 0)`), `-1` when empty (`0x9f9751`), `0` in saved replays.
    pub source: i32,
    /// Default header (`*(i32*)(store + 4)`).
    pub default_header: i32,
    /// All decoded records across every scope (`*(store + 0x18)`).
    pub entries: Vec<ReplayAttributeEntry>,
}

impl Default for ReplayAttributes {
    /// Initialized empty store state (`0x9f9751`: `source = -1`, `default_header = 0`, `entries = []`).
    fn default() -> Self {
        Self {
            source: -1,
            default_header: 0,
            entries: Vec::new(),
        }
    }
}

impl ReplayAttributes {
    /// Decode `replay.attributes.events` bytes per `0xd01959` + `0x9f7010`.
    pub fn parse(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.is_empty() {
            // `0xd01959` skips `0x9f59c0 -> 0x9f7010` when the stream is empty, leaving `0x9f9751` defaults.
            return Ok(Self::default());
        }
        if bytes.len() < HEADER_BYTES {
            return Err(WireError::Truncated);
        }
        let source = i32::from(bytes[0] as i8);
        let default_header = i32::from_le_bytes(bytes[1..5].try_into().expect("4 bytes"));
        let raw_count = i32::from_le_bytes(bytes[5..9].try_into().expect("4 bytes"));
        let count = usize::try_from(raw_count).map_err(|_| WireError::Bounds)?;
        if count > MAX_ATTRIBUTES {
            return Err(WireError::Bounds);
        }
        let expected_len = count
            .checked_mul(RECORD_BYTES)
            .and_then(|body| body.checked_add(HEADER_BYTES))
            .ok_or(WireError::Bounds)?;
        if bytes.len() < expected_len {
            return Err(WireError::Truncated);
        }
        if bytes.len() != expected_len {
            return Err(WireError::Bounds);
        }

        let mut entries = Vec::with_capacity(count);
        for chunk in bytes[HEADER_BYTES..].chunks_exact(RECORD_BYTES) {
            entries.push(ReplayAttributeEntry {
                header: i32::from_le_bytes(chunk[0..4].try_into().expect("4 bytes")),
                id: i32::from_le_bytes(chunk[4..8].try_into().expect("4 bytes")),
                scope: chunk[8],
                // `0x2d53e0(..., 1)` copies 4 raw bytes into the LE `u32` at `+0xc`.
                value: u32::from_le_bytes(chunk[9..13].try_into().expect("4 bytes")),
            });
        }

        Ok(Self {
            source,
            default_header,
            entries,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_header_and_mixed_scopes_matching_9f7010() {
        let mut bytes = Vec::new();
        bytes.push(0xfe); // i8 = -2, sign-extended to -2
        bytes.extend_from_slice(&999i32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        // Entry 0: player scope 1, "Part" (LE raw bytes 't','r','a','P')
        bytes.extend_from_slice(&999i32.to_le_bytes());
        bytes.extend_from_slice(&3007i32.to_le_bytes());
        bytes.push(1);
        bytes.extend_from_slice(b"traP");
        // Entry 1: game scope 0x10, "\05v5" (LE raw bytes '5','v','5','\0')
        bytes.extend_from_slice(&999i32.to_le_bytes());
        bytes.extend_from_slice(&2001i32.to_le_bytes());
        bytes.push(0x10);
        bytes.extend_from_slice(b"5v5\0");

        let parsed = ReplayAttributes::parse(&bytes).unwrap();
        assert_eq!(parsed.source, -2);
        assert_eq!(parsed.default_header, 999);
        assert_eq!(
            parsed.entries,
            vec![
                ReplayAttributeEntry {
                    header: 999,
                    id: 3007,
                    scope: 1,
                    value: u32::from_be_bytes(*b"Part"),
                },
                ReplayAttributeEntry {
                    header: 999,
                    id: 2001,
                    scope: 0x10,
                    value: u32::from_be_bytes(*b"\05v5"),
                },
            ]
        );
    }

    #[test]
    fn empty_and_truncated_inputs_match_engine_rules() {
        assert_eq!(ReplayAttributes::parse(&[]).unwrap(), ReplayAttributes::default());
        assert!(matches!(ReplayAttributes::parse(&[0, 1, 2]), Err(WireError::Truncated)));

        let mut truncated_record = Vec::new();
        truncated_record.push(0);
        truncated_record.extend_from_slice(&999i32.to_le_bytes());
        truncated_record.extend_from_slice(&1u32.to_le_bytes());
        truncated_record.extend_from_slice(&[0; 12]);
        assert!(matches!(
            ReplayAttributes::parse(&truncated_record),
            Err(WireError::Truncated)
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
