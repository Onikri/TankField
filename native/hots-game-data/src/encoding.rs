use crate::CascKey;
use std::{fmt, io, io::Read, io::Seek, io::SeekFrom};

const ENCODING_MAGIC: [u8; 2] = *b"EN";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodingEntry {
    pub encoding_key: CascKey,
    pub decoded_size: u64,
    pub alternate_keys: u8,
}

#[derive(Debug, Clone, Copy)]
struct ContentPage {
    first_key: CascKey,
    offset: u64,
}

/// Page-backed content-key lookup over a decoded CASC encoding stream.
/// Only the compact page directory is retained; each lookup reads one page.
pub struct EncodingTable<R> {
    source: R,
    content_key_length: u8,
    encoding_key_length: u8,
    content_page_size: u64,
    content_pages: Vec<ContentPage>,
}

impl<R: Read + Seek> EncodingTable<R> {
    pub fn new(mut source: R) -> Result<Self, EncodingError> {
        source.seek(SeekFrom::Start(0)).map_err(EncodingError::Io)?;
        let mut magic = [0_u8; 2];
        source.read_exact(&mut magic).map_err(EncodingError::Io)?;
        if magic != ENCODING_MAGIC {
            return Err(EncodingError::InvalidMagic(magic));
        }

        let version = read_u8(&mut source)?;
        let content_key_length = read_u8(&mut source)?;
        let encoding_key_length = read_u8(&mut source)?;
        if version != 1 || content_key_length != 16 || encoding_key_length != 16 {
            return Err(EncodingError::UnsupportedHeader {
                version,
                content_key_length,
                encoding_key_length,
            });
        }
        let content_page_size = read_u16_be(&mut source)? as u64 * 1024;
        let _encoding_page_size = read_u16_be(&mut source)? as u64 * 1024;
        let content_page_count = read_u32_be(&mut source)? as usize;
        let encoding_page_count = read_u32_be(&mut source)? as usize;
        let _reserved = read_u8(&mut source)?;
        let spec_bytes = read_u32_be(&mut source)? as u64;
        source
            .seek(SeekFrom::Current(spec_bytes as i64))
            .map_err(EncodingError::Io)?;

        let directory_start = source.stream_position().map_err(EncodingError::Io)?;
        let page_data_start = directory_start
            .checked_add(content_page_count as u64 * 32)
            .ok_or(EncodingError::SizeOverflow)?;
        let mut content_pages = Vec::with_capacity(content_page_count);
        for index in 0..content_page_count {
            let first_key = read_key(&mut source)?;
            let mut page_checksum = [0_u8; 16];
            source
                .read_exact(&mut page_checksum)
                .map_err(EncodingError::Io)?;
            content_pages.push(ContentPage {
                first_key,
                offset: page_data_start + index as u64 * content_page_size,
            });
        }

        if !content_pages
            .windows(2)
            .all(|pages| pages[0].first_key <= pages[1].first_key)
        {
            return Err(EncodingError::UnsortedDirectory);
        }

        let content_data_bytes = content_page_count as u64 * content_page_size;
        let required = page_data_start
            .checked_add(content_data_bytes)
            .and_then(|value| value.checked_add(encoding_page_count as u64 * 32))
            .ok_or(EncodingError::SizeOverflow)?;
        let stream_length = source.seek(SeekFrom::End(0)).map_err(EncodingError::Io)?;
        if required > stream_length {
            return Err(EncodingError::Truncated {
                required,
                available: stream_length,
            });
        }

        Ok(Self {
            source,
            content_key_length,
            encoding_key_length,
            content_page_size,
            content_pages,
        })
    }

    pub fn content_page_count(&self) -> usize {
        self.content_pages.len()
    }

    pub fn resident_directory_bytes(&self) -> usize {
        self.content_pages.len() * std::mem::size_of::<ContentPage>()
    }

    pub fn lookup(&mut self, content_key: CascKey) -> Result<Option<EncodingEntry>, EncodingError> {
        let insertion = self
            .content_pages
            .partition_point(|page| page.first_key <= content_key);
        let Some(page) = insertion
            .checked_sub(1)
            .and_then(|index| self.content_pages.get(index))
            .copied()
        else {
            return Ok(None);
        };

        self.source
            .seek(SeekFrom::Start(page.offset))
            .map_err(EncodingError::Io)?;
        let mut page_bytes = vec![0_u8; self.content_page_size as usize];
        self.source
            .read_exact(&mut page_bytes)
            .map_err(EncodingError::Io)?;
        let mut cursor = io::Cursor::new(page_bytes);

        loop {
            let alternate_keys = read_u8(&mut cursor)?;
            if alternate_keys == 0 {
                return Ok(None);
            }
            let decoded_size = read_u40_be(&mut cursor)?;
            let current_key = read_key(&mut cursor)?;
            let mut first_encoding_key = CascKey::ZERO;
            for index in 0..alternate_keys {
                let key = read_key(&mut cursor)?;
                if index == 0 {
                    first_encoding_key = key;
                }
            }

            if current_key == content_key {
                return Ok(Some(EncodingEntry {
                    encoding_key: first_encoding_key,
                    decoded_size,
                    alternate_keys,
                }));
            }
            if current_key > content_key {
                return Ok(None);
            }
        }
    }

    pub fn key_lengths(&self) -> (u8, u8) {
        (self.content_key_length, self.encoding_key_length)
    }
}

fn read_key(reader: &mut impl Read) -> Result<CascKey, EncodingError> {
    let mut bytes = [0_u8; 16];
    reader.read_exact(&mut bytes).map_err(EncodingError::Io)?;
    Ok(CascKey::from_bytes(bytes))
}

fn read_u8(reader: &mut impl Read) -> Result<u8, EncodingError> {
    let mut bytes = [0_u8; 1];
    reader.read_exact(&mut bytes).map_err(EncodingError::Io)?;
    Ok(bytes[0])
}

fn read_u16_be(reader: &mut impl Read) -> Result<u16, EncodingError> {
    let mut bytes = [0_u8; 2];
    reader.read_exact(&mut bytes).map_err(EncodingError::Io)?;
    Ok(u16::from_be_bytes(bytes))
}

fn read_u32_be(reader: &mut impl Read) -> Result<u32, EncodingError> {
    let mut bytes = [0_u8; 4];
    reader.read_exact(&mut bytes).map_err(EncodingError::Io)?;
    Ok(u32::from_be_bytes(bytes))
}

fn read_u40_be(reader: &mut impl Read) -> Result<u64, EncodingError> {
    let mut bytes = [0_u8; 5];
    reader.read_exact(&mut bytes).map_err(EncodingError::Io)?;
    Ok(bytes
        .into_iter()
        .fold(0_u64, |value, byte| (value << 8) | byte as u64))
}

#[derive(Debug)]
pub enum EncodingError {
    Io(io::Error),
    InvalidMagic([u8; 2]),
    UnsupportedHeader {
        version: u8,
        content_key_length: u8,
        encoding_key_length: u8,
    },
    UnsortedDirectory,
    SizeOverflow,
    Truncated {
        required: u64,
        available: u64,
    },
}

impl fmt::Display for EncodingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::InvalidMagic(magic) => write!(formatter, "ожидался EN, получено {magic:02x?}"),
            Self::UnsupportedHeader {
                version,
                content_key_length,
                encoding_key_length,
            } => write!(
                formatter,
                "неподдерживаемый encoding header: version={version}, ckey={content_key_length}, ekey={encoding_key_length}"
            ),
            Self::UnsortedDirectory => formatter.write_str("страницы encoding не отсортированы"),
            Self::SizeOverflow => formatter.write_str("размер encoding переполнен"),
            Self::Truncated { required, available } => write!(
                formatter,
                "encoding обрезан: нужно {required} байт, доступно {available}"
            ),
        }
    }
}

impl std::error::Error for EncodingError {}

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
