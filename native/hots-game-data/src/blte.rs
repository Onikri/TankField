use flate2::read::ZlibDecoder;
use std::{
    fmt,
    io::{self, Cursor, Read, Seek, SeekFrom},
};

const BLTE_MAGIC: [u8; 4] = *b"BLTE";

#[derive(Debug, Clone, Copy)]
struct Block {
    encoded_offset: u64,
    encoded_size: u32,
    decoded_offset: u64,
    decoded_size: u32,
}

enum BlockState {
    Empty,
    Raw { remaining: u64 },
    Decoded(Cursor<Vec<u8>>),
}

/// Lazy BLTE decoder. Uncompressed blocks stay zero-copy and are read directly
/// from the installed CASC segment; only a compressed block is materialized.
pub struct BlteReader<R> {
    source: R,
    blocks: Vec<Block>,
    state: BlockState,
    block_index: usize,
    position: u64,
    length: u64,
}

impl<R: Read + Seek> BlteReader<R> {
    pub fn new(mut source: R) -> Result<Self, BlteError> {
        let encoded_length = source.seek(SeekFrom::End(0)).map_err(BlteError::Io)?;
        source.seek(SeekFrom::Start(0)).map_err(BlteError::Io)?;
        let mut magic = [0_u8; 4];
        source.read_exact(&mut magic).map_err(BlteError::Io)?;
        if magic != BLTE_MAGIC {
            return Err(BlteError::InvalidMagic(magic));
        }
        let header_size = read_u32_be(&mut source)? as u64;
        let mut blocks = Vec::new();

        if header_size == 0 {
            let encoded_size = encoded_length
                .checked_sub(8)
                .and_then(|size| u32::try_from(size).ok())
                .ok_or(BlteError::InvalidHeader("single block exceeds u32"))?;
            blocks.push(Block {
                encoded_offset: 8,
                encoded_size,
                decoded_offset: 0,
                decoded_size: encoded_size.saturating_sub(1),
            });
        } else {
            if header_size < 12 || header_size > encoded_length {
                return Err(BlteError::InvalidHeader("header outside encoded stream"));
            }
            let mut table = [0_u8; 4];
            source.read_exact(&mut table).map_err(BlteError::Io)?;
            let count =
                ((table[1] as usize) << 16) | ((table[2] as usize) << 8) | table[3] as usize;
            if table[0] != 0x0f || count == 0 || header_size != 12 + count as u64 * 24 {
                return Err(BlteError::InvalidHeader("invalid block table"));
            }
            let mut encoded_offset = header_size;
            let mut decoded_offset = 0_u64;
            for _ in 0..count {
                let encoded_size = read_u32_be(&mut source)?;
                let decoded_size = read_u32_be(&mut source)?;
                let mut checksum = [0_u8; 16];
                source.read_exact(&mut checksum).map_err(BlteError::Io)?;
                blocks.push(Block {
                    encoded_offset,
                    encoded_size,
                    decoded_offset,
                    decoded_size,
                });
                encoded_offset = encoded_offset
                    .checked_add(encoded_size as u64)
                    .ok_or(BlteError::InvalidHeader("encoded size overflow"))?;
                decoded_offset = decoded_offset
                    .checked_add(decoded_size as u64)
                    .ok_or(BlteError::InvalidHeader("decoded size overflow"))?;
            }
            if encoded_offset > encoded_length {
                return Err(BlteError::InvalidHeader(
                    "block data outside encoded stream",
                ));
            }
        }

        let length = blocks
            .last()
            .map(|block| block.decoded_offset + block.decoded_size as u64)
            .unwrap_or_default();
        Ok(Self {
            source,
            blocks,
            state: BlockState::Empty,
            block_index: 0,
            position: 0,
            length,
        })
    }

    pub fn len(&self) -> u64 {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    fn load_block(&mut self, index: usize, within: u64) -> Result<(), BlteError> {
        let block = *self
            .blocks
            .get(index)
            .ok_or(BlteError::BlockOutsideStream)?;
        self.source
            .seek(SeekFrom::Start(block.encoded_offset))
            .map_err(BlteError::Io)?;
        let mut mode = [0_u8; 1];
        self.source.read_exact(&mut mode).map_err(BlteError::Io)?;
        match mode[0] {
            b'N' => {
                let raw_length = block.encoded_size.saturating_sub(1) as u64;
                if raw_length != block.decoded_size as u64 || within > raw_length {
                    return Err(BlteError::SizeMismatch { block: index });
                }
                self.source
                    .seek(SeekFrom::Current(within as i64))
                    .map_err(BlteError::Io)?;
                self.state = BlockState::Raw {
                    remaining: raw_length - within,
                };
            }
            b'Z' => {
                let compressed_length = block.encoded_size.saturating_sub(1) as usize;
                let mut compressed = vec![0_u8; compressed_length];
                self.source
                    .read_exact(&mut compressed)
                    .map_err(BlteError::Io)?;
                let mut decoder = ZlibDecoder::new(compressed.as_slice());
                let mut decoded = Vec::with_capacity(block.decoded_size as usize);
                decoder.read_to_end(&mut decoded).map_err(BlteError::Io)?;
                if decoded.len() != block.decoded_size as usize || within > decoded.len() as u64 {
                    return Err(BlteError::SizeMismatch { block: index });
                }
                let mut cursor = Cursor::new(decoded);
                cursor.set_position(within);
                self.state = BlockState::Decoded(cursor);
            }
            b'E' => return Err(BlteError::EncryptedBlock { block: index }),
            b'F' => return Err(BlteError::NestedFrame { block: index }),
            mode => return Err(BlteError::UnknownBlockMode { block: index, mode }),
        }
        self.block_index = index;
        Ok(())
    }

    fn locate(&self, position: u64) -> Option<(usize, u64)> {
        self.blocks.iter().enumerate().find_map(|(index, block)| {
            let end = block.decoded_offset + block.decoded_size as u64;
            (position >= block.decoded_offset && position < end)
                .then_some((index, position - block.decoded_offset))
        })
    }
}

impl<R: Read + Seek> Read for BlteReader<R> {
    fn read(&mut self, mut buffer: &mut [u8]) -> io::Result<usize> {
        let initial = buffer.len();
        while !buffer.is_empty() && self.position < self.length {
            if matches!(self.state, BlockState::Empty) {
                let (index, within) = self.locate(self.position).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "BLTE position gap")
                })?;
                self.load_block(index, within).map_err(io::Error::other)?;
            }
            let read = match &mut self.state {
                BlockState::Empty => 0,
                BlockState::Raw { remaining } => {
                    let count = (*remaining).min(buffer.len() as u64) as usize;
                    let read = self.source.read(&mut buffer[..count])?;
                    *remaining -= read as u64;
                    read
                }
                BlockState::Decoded(cursor) => cursor.read(buffer)?,
            };
            if read == 0 {
                self.state = BlockState::Empty;
                continue;
            }
            self.position += read as u64;
            let (_, rest) = buffer.split_at_mut(read);
            buffer = rest;
            let block_end = self.blocks[self.block_index].decoded_offset
                + self.blocks[self.block_index].decoded_size as u64;
            if self.position == block_end {
                self.state = BlockState::Empty;
            }
        }
        Ok(initial - buffer.len())
    }
}

impl<R: Read + Seek> Seek for BlteReader<R> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let target = match position {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::End(offset) => self.length as i128 + offset as i128,
            SeekFrom::Current(offset) => self.position as i128 + offset as i128,
        };
        if !(0..=self.length as i128).contains(&target) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek outside BLTE stream",
            ));
        }
        self.position = target as u64;
        self.state = BlockState::Empty;
        Ok(self.position)
    }
}

fn read_u32_be(reader: &mut impl Read) -> Result<u32, BlteError> {
    let mut bytes = [0_u8; 4];
    reader.read_exact(&mut bytes).map_err(BlteError::Io)?;
    Ok(u32::from_be_bytes(bytes))
}

#[derive(Debug)]
pub enum BlteError {
    Io(io::Error),
    InvalidMagic([u8; 4]),
    InvalidHeader(&'static str),
    BlockOutsideStream,
    SizeMismatch { block: usize },
    EncryptedBlock { block: usize },
    NestedFrame { block: usize },
    UnknownBlockMode { block: usize, mode: u8 },
}

impl fmt::Display for BlteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::InvalidMagic(magic) => write!(formatter, "ожидался BLTE, получено {magic:02x?}"),
            Self::InvalidHeader(message) => {
                write!(formatter, "некорректный BLTE header: {message}")
            }
            Self::BlockOutsideStream => formatter.write_str("BLTE block отсутствует"),
            Self::SizeMismatch { block } => {
                write!(formatter, "размер BLTE block {block} не совпадает")
            }
            Self::EncryptedBlock { block } => write!(formatter, "BLTE block {block} зашифрован"),
            Self::NestedFrame { block } => write!(
                formatter,
                "вложенный BLTE frame {block} пока не поддерживается"
            ),
            Self::UnknownBlockMode { block, mode } => write!(
                formatter,
                "неизвестный режим BLTE block {block}: 0x{mode:02x}"
            ),
        }
    }
}

impl std::error::Error for BlteError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_single_uncompressed_block() {
        let bytes = Cursor::new(b"BLTE\0\0\0\0Nhello".to_vec());
        let mut reader = BlteReader::new(bytes).unwrap();
        let mut text = String::new();
        reader.read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello");
        assert_eq!(reader.len(), 5);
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
