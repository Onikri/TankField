use serde::Deserialize;
use serde_json::{Map, Number, Value};
use thiserror::Error;

const MAX_COLLECTION: usize = 1 << 20;
const MAX_DEPTH: u8 = 64;

#[derive(Clone, Copy, Deserialize)]
pub(super) struct Bounds(pub(super) i64, pub(super) u8);

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Type {
    Int {
        bounds: Bounds,
    },
    Bool,
    Array {
        bounds: Bounds,
        element: usize,
    },
    Bitarray {
        bounds: Bounds,
    },
    Blob {
        bounds: Bounds,
    },
    Optional {
        element: usize,
    },
    Choice {
        bounds: Bounds,
        variants: Vec<(i64, String, usize)>,
    },
    Struct {
        fields: Vec<(String, usize, i64)>,
    },
    Fourcc,
    Real32,
    Real64,
    Null,
}

#[derive(Debug, Error)]
pub enum WireError {
    #[error("truncated payload")]
    Truncated,
    #[error("invalid integer, collection length or type width")]
    Bounds,
    #[error("payload nesting exceeds the decoder limit")]
    Depth,
    #[error("protocol type {0} does not exist")]
    Type(usize),
    #[error("expected wire tag {expected}, got {actual}")]
    Tag { expected: u8, actual: u8 },
    #[error("unknown choice tag {0}")]
    Choice(i64),
    #[error("missing or invalid field {0}")]
    Field(&'static str),
}

pub(super) struct Decoder<'a> {
    input: &'a [u8],
    position: usize,
    types: &'a [Type],
    versioned: bool,
    rechunk: Option<Rechunk>,
}

/// [сессия sim-host, 2026-12-03] What was read, written again from bit 0 with the same packing: every read value
/// (`bits`, a whole bit array, aligned `bytes`) is split from its most significant end into pieces that fill the
/// rest of the current byte from its low bit. The split depends on the alignment, so values are re-written whole,
/// never as the pieces they were read in. For a game event payload this
/// is the game's own serialization of the message (virtual `+0x20`), whose zlib CRC32 `0x1351cb0` the client hashes
/// into `replay.sync` (`+0xa13c0`): equal byte for byte on 1810/1810 messages of snapshot_06
/// (`snapshot_host.py --sync-messages`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Rechunk {
    pub(super) bytes: Vec<u8>,
    pub(super) bits: usize,
}

impl Rechunk {
    /// One value, most significant bit first.
    pub(super) fn write_msb_first(&mut self, bits: &[bool]) {
        let mut at = 0;
        while at < bits.len() {
            let used = self.bits % 8;
            if used == 0 {
                self.bytes.push(0);
            }
            let take = (bits.len() - at).min(8 - used);
            let byte = self.bytes.last_mut().expect("pushed above");
            for (k, &bit) in bits[at..at + take].iter().enumerate() {
                if bit {
                    *byte |= 1 << (used + take - 1 - k);
                }
            }
            self.bits += take;
            at += take;
        }
    }

    pub(super) fn write(&mut self, value: u64, width: u8) {
        let bits: Vec<bool> = (0..width).rev().map(|k| value >> k & 1 != 0).collect();
        self.write_msb_first(&bits);
    }

    pub(super) fn align(&mut self) {
        self.bits = self.bits.div_ceil(8) * 8;
    }
}

impl<'a> Decoder<'a> {
    pub(super) fn new(input: &'a [u8], types: &'a [Type], versioned: bool) -> Self {
        Self {
            input,
            position: 0,
            types,
            versioned,
            rechunk: None,
        }
    }

    /// Start recording reads for [`Rechunk`]; [`Self::take_rechunk`] ends it.
    pub(super) fn record_rechunk(&mut self) {
        self.rechunk = Some(Rechunk::default());
    }

    pub(super) fn take_rechunk(&mut self) -> Option<Rechunk> {
        self.rechunk.take()
    }

    pub(super) fn used_bits(&self) -> usize {
        self.position
    }

    pub(super) fn done(&self) -> bool {
        self.position / 8 >= self.input.len()
    }

    pub(super) fn align(&mut self) {
        self.position = self.position.div_ceil(8) * 8;
        if let Some(rechunk) = &mut self.rechunk {
            rechunk.align();
        }
    }

    fn chunk(&mut self, width: u8) -> Result<u8, WireError> {
        let byte = self
            .input
            .get(self.position / 8)
            .ok_or(WireError::Truncated)?;
        let mask = ((1u16 << width) - 1) as u8;
        let bits = (byte >> (self.position % 8)) & mask;
        self.position += usize::from(width);
        Ok(bits)
    }

    fn bits(&mut self, width: u8) -> Result<u64, WireError> {
        if width > 64 {
            return Err(WireError::Bounds);
        }
        let mut remaining = width;
        let mut result = 0u64;
        while remaining > 0 {
            let width = remaining.min(8 - (self.position % 8) as u8);
            result = (result << width) | u64::from(self.chunk(width)?);
            remaining -= width;
        }
        if let Some(rechunk) = &mut self.rechunk {
            rechunk.write(result, width);
        }
        Ok(result)
    }

    fn bytes(&mut self, count: usize) -> Result<&'a [u8], WireError> {
        self.align();
        let start = self.position / 8;
        let end = start.checked_add(count).ok_or(WireError::Bounds)?;
        let bytes = self.input.get(start..end).ok_or(WireError::Truncated)?;
        self.position = end * 8;
        if let Some(rechunk) = &mut self.rechunk {
            for &byte in bytes {
                rechunk.write(u64::from(byte), 8);
            }
        }
        Ok(bytes)
    }

    fn byte(&mut self) -> Result<u8, WireError> {
        self.bits(8).map(|byte| byte as u8)
    }

    fn expect(&mut self, expected: u8) -> Result<(), WireError> {
        let actual = self.byte()?;
        if actual != expected {
            return Err(WireError::Tag { expected, actual });
        }
        Ok(())
    }

    fn vint(&mut self) -> Result<i128, WireError> {
        let first = self.byte()?;
        let mut value = i128::from((first >> 1) & 63);
        let mut byte = first;
        let mut shift = 6;
        while byte & 128 != 0 {
            if shift >= 70 {
                return Err(WireError::Bounds);
            }
            byte = self.byte()?;
            value |= i128::from(byte & 127) << shift;
            shift += 7;
        }
        if value > i128::from(u64::MAX) {
            return Err(WireError::Bounds);
        }
        Ok(if first & 1 != 0 { -value } else { value })
    }

    fn integer(&mut self, bounds: Bounds) -> Result<i128, WireError> {
        Ok(i128::from(bounds.0) + i128::from(self.bits(bounds.1)?))
    }

    fn count(&mut self, tag: u8, bounds: Bounds) -> Result<usize, WireError> {
        let count = if self.versioned {
            self.expect(tag)?;
            self.vint()?
        } else {
            self.integer(bounds)?
        };
        bounded_count(count)
    }

    pub(super) fn read(&mut self, type_id: usize) -> Result<Value, WireError> {
        self.value(type_id, 0)
    }

    fn value(&mut self, type_id: usize, depth: u8) -> Result<Value, WireError> {
        if depth >= MAX_DEPTH {
            return Err(WireError::Depth);
        }
        let schema = self.types.get(type_id).ok_or(WireError::Type(type_id))?;
        match schema {
            Type::Int { bounds } => {
                let value = if self.versioned {
                    self.expect(9)?;
                    self.vint()?
                } else {
                    self.integer(*bounds)?
                };
                Number::from_i128(value)
                    .map(Value::Number)
                    .ok_or(WireError::Bounds)
            }
            Type::Bool => {
                let value = if self.versioned {
                    self.expect(6)?;
                    self.byte()? != 0
                } else {
                    self.bits(1)? != 0
                };
                Ok(Value::Bool(value))
            }
            Type::Array { bounds, element } => {
                let count = self.count(0, *bounds)?;
                let items: Result<Vec<_>, _> = (0..count)
                    .map(|_| self.value(*element, depth + 1))
                    .collect();
                Ok(Value::Array(items?))
            }
            Type::Bitarray { bounds } => {
                let bit_count = self.count(1, *bounds)?;
                if self.versioned {
                    return Ok(serde_json::json!({
                        "bitLength": bit_count,
                        "bytes": self.bytes(bit_count.div_ceil(8))?,
                    }));
                }
                let mut bits = String::with_capacity(bit_count);
                while bits.len() < bit_count {
                    let width = (bit_count - bits.len()).min(8 - self.position % 8) as u8;
                    let chunk = self.chunk(width)?;
                    for shift in (0..width).rev() {
                        bits.push(if chunk & (1 << shift) != 0 { '1' } else { '0' });
                    }
                }
                if let Some(rechunk) = &mut self.rechunk {
                    let whole: Vec<bool> = bits.chars().map(|c| c == '1').collect();
                    rechunk.write_msb_first(&whole);
                }
                Ok(Value::String(bits))
            }
            Type::Blob { bounds } => {
                let count = self.count(2, *bounds)?;
                let bytes = self.bytes(count)?;
                Ok(Value::Array(
                    bytes.iter().copied().map(Value::from).collect(),
                ))
            }
            Type::Optional { element } => {
                let present = if self.versioned {
                    self.expect(4)?;
                    self.byte()? != 0
                } else {
                    self.bits(1)? != 0
                };
                if present {
                    self.value(*element, depth + 1)
                } else {
                    Ok(Value::Null)
                }
            }
            Type::Choice { bounds, variants } => {
                let tag = if self.versioned {
                    self.expect(3)?;
                    self.vint()?
                } else {
                    self.integer(*bounds)?
                };
                let tag = i64::try_from(tag).map_err(|_| WireError::Bounds)?;
                if let Some((_, name, element)) = variants.iter().find(|variant| variant.0 == tag) {
                    let payload = self.value(*element, depth + 1)?;
                    Ok(Value::Object(Map::from_iter([(name.clone(), payload)])))
                } else if self.versioned {
                    self.skip(depth + 1)?;
                    Ok(Value::Object(Map::new()))
                } else {
                    Err(WireError::Choice(tag))
                }
            }
            Type::Struct { fields } => {
                let mut result = Map::new();
                if self.versioned {
                    let mut scalar_parent = None;
                    let count = self.count(5, Bounds(0, 0))?;
                    for _ in 0..count {
                        let tag = self.vint()?;
                        if let Some((name, element, _)) =
                            fields.iter().find(|field| i128::from(field.2) == tag)
                        {
                            let value = self.value(*element, depth + 1)?;
                            if let Some(parent) =
                                insert_field(&mut result, name, value, fields.len())
                            {
                                scalar_parent = Some(parent);
                            }
                        } else {
                            self.skip(depth + 1)?;
                        }
                    }
                    if let Some(parent) = scalar_parent {
                        return Ok(parent);
                    }
                } else {
                    for (name, element, _) in fields {
                        let value = self.value(*element, depth + 1)?;
                        if let Some(parent) = insert_field(&mut result, name, value, fields.len()) {
                            return Ok(parent);
                        }
                    }
                }
                Ok(Value::Object(result))
            }
            Type::Fourcc => {
                let bytes = if self.versioned {
                    self.expect(7)?;
                    let mut result = [0; 4];
                    result.copy_from_slice(self.bytes(4)?);
                    result
                } else {
                    (self.bits(32)? as u32).to_be_bytes()
                };
                Ok(Value::Array(bytes.into_iter().map(Value::from).collect()))
            }
            Type::Real32 => self.real_bits(4, 7),
            Type::Real64 => self.real_bits(8, 8),
            Type::Null => Ok(Value::Null),
        }
    }

    /// One value of the versioned packing, which says its own length: read and not built.
    pub(super) fn pass_over(&mut self) -> Result<(), WireError> {
        self.skip(0)
    }

    // Keep the exact IEEE bits at the format boundary, including NaNs.
    fn real_bits(&mut self, length: usize, tag: u8) -> Result<Value, WireError> {
        let mut bits = 0u64;
        if self.versioned {
            self.expect(tag)?;
            for &byte in self.bytes(length)? {
                bits = (bits << 8) | u64::from(byte);
            }
        } else {
            for _ in 0..length {
                bits = (bits << 8) | u64::from(self.byte()?);
            }
        }
        Ok(Value::from(bits))
    }

    fn skip(&mut self, depth: u8) -> Result<(), WireError> {
        if depth >= MAX_DEPTH {
            return Err(WireError::Depth);
        }
        match self.byte()? {
            0 => {
                for _ in 0..bounded_count(self.vint()?)? {
                    self.skip(depth + 1)?;
                }
            }
            1 => {
                let count = bounded_count(self.vint()?)?;
                self.bytes(count.div_ceil(8))?;
            }
            2 => {
                let count = bounded_count(self.vint()?)?;
                self.bytes(count)?;
            }
            3 => {
                self.vint()?;
                self.skip(depth + 1)?;
            }
            4 => {
                if self.byte()? != 0 {
                    self.skip(depth + 1)?;
                }
            }
            5 => {
                for _ in 0..bounded_count(self.vint()?)? {
                    self.vint()?;
                    self.skip(depth + 1)?;
                }
            }
            6 => {
                self.bytes(1)?;
            }
            7 => {
                self.bytes(4)?;
            }
            8 => {
                self.bytes(8)?;
            }
            9 => {
                self.vint()?;
            }
            tag => {
                return Err(WireError::Tag {
                    expected: 9,
                    actual: tag,
                })
            }
        }
        Ok(())
    }
}

fn bounded_count(value: i128) -> Result<usize, WireError> {
    let count = usize::try_from(value).map_err(|_| WireError::Bounds)?;
    if count > MAX_COLLECTION {
        return Err(WireError::Bounds);
    }
    Ok(count)
}

fn insert_field(
    result: &mut Map<String, Value>,
    name: &str,
    value: Value,
    field_count: usize,
) -> Option<Value> {
    if name == "__parent" {
        if let Value::Object(fields) = value {
            result.extend(fields);
            return None;
        }
        if field_count == 1 {
            return Some(value);
        }
    }
    result.insert(name.to_owned(), value);
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_packed_chunks_preserve_wire_order_across_bytes() {
        let mut decoder = Decoder::new(&[0xe1, 0x2b], &[], false);
        assert_eq!(decoder.bits(3).unwrap(), 1);
        assert_eq!(decoder.bits(8).unwrap(), (28 << 3) | 3);
        assert_eq!(decoder.bits(5).unwrap(), 5);
        assert!(decoder.done());
        assert!(matches!(decoder.bits(1), Err(WireError::Truncated)));
    }

    #[test]
    fn rechunk_writes_the_values_again_from_bit_zero() {
        // 3 bits at offset 5 of the input, then 9 bits: re-packed from bit 0 they keep their values.
        let mut decoder = Decoder::new(&[0xa0, 0xff, 0x01], &[], false);
        decoder.bits(5).unwrap();
        decoder.record_rechunk();
        let (a, b) = (decoder.bits(3).unwrap(), decoder.bits(9).unwrap());
        let rechunk = decoder.take_rechunk().unwrap();
        assert_eq!(rechunk.bits, 12);
        let mut again = Decoder::new(&rechunk.bytes, &[], false);
        assert_eq!((again.bits(3).unwrap(), again.bits(9).unwrap()), (a, b));
    }

    #[test]
    fn camera_update_payload_is_the_games_message_serialization() {
        // Eternal Conflict replay of snapshot_06, game loop 2, user 1: SCameraUpdateEvent, payload at bit 4 of
        // its first byte; reads target none, distance present (16 bits = 8704), pitch/yaw/reason none, follow 0.
        // The game serialized this message as 22 80 00 (22 bits), 0x1351cb0 = 0xff0bd3d7 (host, --sync-messages).
        let mut decoder = Decoder::new(&[0x21, 0x88, 0x00, 0x00], &[], false);
        decoder.bits(4).unwrap();
        decoder.record_rechunk();
        let reads: Vec<u64> = [1, 1, 16, 1, 1, 1, 1].iter().map(|&w| decoder.bits(w).unwrap()).collect();
        assert_eq!(reads[2], 8704);
        let rechunk = decoder.take_rechunk().unwrap();
        assert_eq!((rechunk.bytes.as_slice(), rechunk.bits), (&[0x22, 0x80, 0x00][..], 22));
        assert_eq!(super::super::crc32(&rechunk.bytes), 0xff0b_d3d7);
    }

    #[test]
    fn versioned_struct_skips_an_unknown_tag_before_reading_the_next_field() {
        let types = [
            Type::Int {
                bounds: Bounds(0, 32),
            },
            Type::Struct {
                fields: vec![("value".into(), 0, 0)],
            },
        ];
        // Unknown field 2 is an optional containing a two-byte blob.
        let mut decoder = Decoder::new(&[5, 4, 4, 4, 1, 2, 4, 9, 9, 0, 9, 14], &types, true);
        assert_eq!(decoder.read(1).unwrap()["value"], 7);
        assert!(decoder.done());
    }

    #[test]
    fn versioned_scalar_parent_consumes_the_rest_of_the_struct() {
        let types = [
            Type::Int {
                bounds: Bounds(0, 32),
            },
            Type::Struct {
                fields: vec![("__parent".into(), 0, 0)],
            },
        ];
        let mut decoder = Decoder::new(&[5, 4, 0, 9, 14, 4, 9, 6], &types, true);
        assert_eq!(decoder.read(1).unwrap(), 7);
        assert!(decoder.done());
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
