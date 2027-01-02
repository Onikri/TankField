//! Lobby game attribute lookup (`GameAttributeGameValue`, native 705, `0xacb880`).
//!
//! Engine RVAs (Base98785, image base `0x7ff6f08f0000`):
//! - `0xacb880`: `GameAttributeGameValue(attribute_id)`: resolves Galaxy string handle (`0x1ff6c20`),
//!   queries `0x9fb020 + 0x2638` (`0x3eba5a0 + 0x2638`) via `0x9fb110` with scope `0x10` (16 = game),
//!   formats the `u32` value via `0x29f8f0(..., '?', true)`, and interns via `0x1ff6970` (returning
//!   handle `0` when `attribute_id` is empty or missing).
//! - `0x9fb110`: parses `attribute_id` as either `"[<mod_handle>]<id>"` (`0x2642720` `"["`,
//!   `0x2642724` `"]"`, mod handle parser `0x680a40` -> `*(i32*)(mod + 0x10c)` falling back to
//!   `default_header` when `0`) or bare decimal `<id>` (`0x28a940` using `default_header`), then scans
//!   the `0x10`-byte entries `{i32 header, i32 id, u8 scope, u32 value}` for `(header, id, scope == 0x10)`.
//! - `0x680a40` -> `0x684830`: parses comma-separated `bnet:` and `file:` mod handle segments into
//!   `mod + 0x10c` (`0x685900`) and validates `file:` paths via `0x2d0c40 -> 0x304e20 -> 0x2fe840`.
//! - `0x29f8f0(value, '?', true)`: reads the 4 bytes of `value` big-endian (`value >> 24`, then
//!   `<<= 8` x 4), skips leading `0x00` bytes, and emits ASCII printable bytes (`0x20..=0x7e`,
//!   `0x1a33914` `isprint`) or `'?'` (`0x3f`).

use super::super::ReplayAttributes;

/// Game-scoped attribute scope in `replay.attributes.events` (`0xacb880` passes `0x10` to `0x9fb110`).
pub(super) const GAME_SCOPE: u8 = 0x10;
const DEFAULT_BNET_MOD_HEADER: i32 = 0x3e7;

/// Fail-closed error when `StartupWorld` does not carry `replay.attributes.events`.
pub(super) fn missing_replay_attributes_error(id: &str) -> String {
    format!(
        "GameAttributeGameValue {id:?}: needs 0xacb880 / 0x9f7010 replay.attributes.events on StartupWorld"
    )
}

/// Port of `0xacb880` -> `0x9fb110` -> `0x29f8f0` for scope `0x10` (game).
///
/// Returns `Ok(None)` when `attribute_id` is empty, fails to parse, or has no matching scope-16
/// entry (`0xacb880` returns Galaxy handle `0`).
pub(super) fn lookup_game_value(
    store: &ReplayAttributes,
    attribute_id: &str,
) -> Result<Option<String>, String> {
    if attribute_id.is_empty() {
        return Ok(None);
    }
    let Some((header, attr_id)) = parse_attribute_id(store, attribute_id)? else {
        return Ok(None);
    };
    let Some(entry) = store
        .entries
        .iter()
        .find(|entry| entry.header == header && entry.id == attr_id && entry.scope == GAME_SCOPE)
    else {
        return Ok(None);
    };
    Ok(Some(format_attribute_value(entry.value)))
}

/// Parse `attribute_id` per `0x9fb110` (`"[<mod>]<id>"` or `"<id>"`).
fn parse_attribute_id(
    store: &ReplayAttributes,
    attribute_id: &str,
) -> Result<Option<(i32, i32)>, String> {
    let (header, rest) = if let Some(after_open) = attribute_id.strip_prefix('[') {
        let Some((mod_handle, tail)) = after_open.split_once(']') else {
            return Ok(None);
        };
        let Some(mod_header) = parse_mod_header(attribute_id, mod_handle)? else {
            return Ok(None);
        };
        let header = if mod_header == 0 {
            store.default_header
        } else {
            mod_header
        };
        (header, tail)
    } else {
        (store.default_header, attribute_id)
    };

    let Ok(id) = rest.parse::<i32>() else {
        return Ok(None);
    };
    Ok(Some((header, id)))
}

/// Port of `0x680a40` -> `0x684830` -> `*(i32*)(mod + 0x10c)`.
///
/// Splits `mod_handle` into `,`-separated tokens (skipping leading/repeated commas per `0x284ad0`)
/// and extracts the numeric header stored at `mod + 0x10c` (`0x685900`).
fn parse_mod_header(attribute_id: &str, mod_handle: &str) -> Result<Option<i32>, String> {
    let mut header: Option<i32> = None;
    let mut saw_token = false;

    for token in mod_handle.split(',').filter(|part| !part.is_empty()) {
        saw_token = true;
        if token.starts_with("bnet:") {
            let Some(bnet_header) = parse_bnet_header(token) else {
                return Ok(None);
            };
            header = Some(bnet_header);
        } else if let Some(path) = token.strip_prefix("file:") {
            // `0x684af3` sets `mod + 0x110` without changing `mod + 0x10c`, then runs `0x2fe840(..., 0x1a)`.
            if !is_safe_file_token(path) {
                return Err(format!(
                    "GameAttributeGameValue {attribute_id:?}: needs 0x684af3 / 0x2fe840 file: mod handle validation"
                ));
            }
        } else {
            return Ok(None);
        }
    }

    if !saw_token {
        return Ok(None);
    }
    match header {
        Some(value) => Ok(Some(value)),
        None => Err(format!(
            "GameAttributeGameValue {attribute_id:?}: needs 0x680a40 / 0x684af3 file-only mod header resolution"
        )),
    }
}

/// Port of `0x684830` `"bnet:"` branch (`0x684852..0x684aee`).
fn parse_bnet_header(token: &str) -> Option<i32> {
    let after_prefix = token.strip_prefix("bnet:")?;
    let slash_count = token.bytes().filter(|&b| b == b'/').count();
    let mut parts = after_prefix.split('/').filter(|part| !part.is_empty());

    // `0x6848a2`: 2 slashes -> `bnet:<name>/<major.minor>/<header>`; otherwise skip one leading segment.
    if slash_count != 2 {
        parts.next()?;
    }
    let _name = parts.next()?;

    let Some(version) = parts.next() else {
        // `0x68497c`: no version segment -> major=0, minor=0, header defaults to 0x3e7 (999).
        return Some(DEFAULT_BNET_MOD_HEADER);
    };
    let (major, minor) = version.split_once('.')?;
    major.parse::<u16>().ok()?;
    minor.parse::<u16>().ok()?;

    match parts.next() {
        None => Some(DEFAULT_BNET_MOD_HEADER),
        Some(hdr) => hdr.parse::<i32>().ok(),
    }
}

/// Conservative subset of `0x2fe840(..., 0x1a)` Windows relative-path validation for `,file:<path>`.
fn is_safe_file_token(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with([' ', '.'])
        && !path.ends_with([' ', '.'])
        && !path.split(['/', '\\']).any(|seg| seg == "..")
        && path.bytes().all(|b| {
            b >= 0x20 && b != 0x7f && !matches!(b, b'"' | b'*' | b':' | b'<' | b'>' | b'?' | b'|')
        })
}

/// Format a 4-byte attribute `u32` value per `0x29f8f0(value, '?', true)`.
///
/// Walks the 4 bytes from MSB to LSB, skipping leading `0x00` bytes and replacing any byte outside
/// ASCII printable range `0x20..=0x7e` (`0x1a33914`) with `'?'`.
pub(super) fn format_attribute_value(value: u32) -> String {
    let mut out = String::with_capacity(4);
    let mut skip_leading_zeros = true;
    for byte in value.to_be_bytes() {
        if skip_leading_zeros && byte == 0 {
            continue;
        }
        skip_leading_zeros = false;
        if (0x20..=0x7e).contains(&byte) {
            out.push(byte as char);
        } else {
            out.push('?');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormreplay::ReplayAttributeEntry;

    #[test]
    fn game_attribute_lookup_matches_engine_scope_and_formatting() {
        let mut store = ReplayAttributes {
            source: 0,
            default_header: 999,
            entries: vec![
                // Player-scoped entry (scope 1) with same id must be ignored by scope 16 lookup.
                ReplayAttributeEntry {
                    header: 999,
                    id: 3001,
                    scope: 1,
                    value: u32::from_be_bytes(*b"PLR1"),
                },
                // Game-scoped entry (scope 16) for default header: "\05v5" -> "5v5".
                ReplayAttributeEntry {
                    header: 999,
                    id: 3001,
                    scope: GAME_SCOPE,
                    value: u32::from_be_bytes(*b"\05v5"),
                },
                // Game-scoped entry with non-printable byte -> replaced with '?'.
                ReplayAttributeEntry {
                    header: 999,
                    id: 3002,
                    scope: GAME_SCOPE,
                    value: u32::from_be_bytes([b'A', 0x01, 0x00, b'B']),
                },
                // Mod-prefixed entry with explicit header 777.
                ReplayAttributeEntry {
                    header: 777,
                    id: 4001,
                    scope: GAME_SCOPE,
                    value: u32::from_be_bytes(*b"ARAM"),
                },
                // Mod-prefixed Core (Mod) entry with header 999.
                ReplayAttributeEntry {
                    header: 999,
                    id: 4010,
                    scope: GAME_SCOPE,
                    value: u32::from_be_bytes(*b"stan"),
                },
                // All-zero value -> empty string.
                ReplayAttributeEntry {
                    header: 999,
                    id: 3003,
                    scope: GAME_SCOPE,
                    value: 0,
                },
            ],
        };

        assert_eq!(lookup_game_value(&store, "3001").unwrap(), Some("5v5".into()));
        assert_eq!(lookup_game_value(&store, "3002").unwrap(), Some("A??B".into()));
        assert_eq!(lookup_game_value(&store, "3003").unwrap(), Some(String::new()));
        assert_eq!(
            lookup_game_value(&store, "[bnet:HeroMod/0.0/777,file:Mods/Hero.StormMod]4001").unwrap(),
            Some("ARAM".into())
        );
        // Core (Mod) handle from Silver City even when default_header differs (e.g. 0).
        store.default_header = 0;
        assert_eq!(
            lookup_game_value(&store, "[bnet:Core (Mod)/0.0/999,file:Mods/Core.StormMod]4010")
                .unwrap(),
            Some("stan".into())
        );
        // Omitted trailing header in bnet: defaults to 0x3e7 (999) per 0x684aa7.
        assert_eq!(
            lookup_game_value(&store, "[bnet:Core (Mod)/0.0/]4010").unwrap(),
            Some("stan".into())
        );
        // Mod header 0 falls back to default_header (0 here -> matches nothing, returns None).
        assert_eq!(
            lookup_game_value(&store, "[bnet:ZeroMod/0.0/0]4010").unwrap(),
            None
        );
        store.default_header = 999;
        assert_eq!(
            lookup_game_value(&store, "[bnet:ZeroMod/0.0/0]4010").unwrap(),
            Some("stan".into())
        );
        // Missing id or invalid mod/id returns None (0xacb880 -> handle 0).
        assert_eq!(lookup_game_value(&store, "9999").unwrap(), None);
        assert_eq!(lookup_game_value(&store, "").unwrap(), None);
        assert_eq!(lookup_game_value(&store, "not_an_id").unwrap(), None);
        assert_eq!(lookup_game_value(&store, "[unknown:Mod]4010").unwrap(), None);
        // File-only mod handle fails closed with 0x680a40 / 0x684af3.
        let err = lookup_game_value(&store, "[file:Mods/Core.StormMod]4010").unwrap_err();
        assert!(err.contains("0x680a40"));

        store.entries.clear();
        assert_eq!(lookup_game_value(&store, "3001").unwrap(), None);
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
