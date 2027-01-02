use crate::{
    BuildConfig, CascKey, ConfigError, GameStorage, IndexError, IndexedFile, LocalIndex,
    StorageError,
};
use std::{fmt, io::Read, path::Path};

const LOCAL_HEADER_BYTES: u64 = 30;

#[derive(Debug, Clone)]
pub struct DirectCascStorage {
    archives: GameStorage,
    build: BuildConfig,
    index: LocalIndex,
}

impl DirectCascStorage {
    pub fn open(game_root: impl AsRef<Path>, build_key: &str) -> Result<Self, DirectCascError> {
        let game_root = game_root.as_ref();
        Ok(Self {
            archives: GameStorage::open(game_root).map_err(DirectCascError::Storage)?,
            build: BuildConfig::read(game_root, build_key).map_err(DirectCascError::Config)?,
            index: LocalIndex::read(game_root).map_err(DirectCascError::Index)?,
        })
    }

    pub fn archives(&self) -> &GameStorage {
        &self.archives
    }

    pub fn build(&self) -> &BuildConfig {
        &self.build
    }

    pub fn index(&self) -> &LocalIndex {
        &self.index
    }

    /// Opens the encoded BLTE container addressed by its CASC encoding key.
    /// The returned reader is a bounded view into the installed `data.NNN` file.
    pub fn open_encoded(&self, key: &CascKey) -> Result<EncodedReader, DirectCascError> {
        let location = self
            .index
            .get(key)
            .ok_or_else(|| DirectCascError::MissingKey(*key))?;
        self.validate_local_header(key, location)?;
        let payload_length = location.size.checked_sub(LOCAL_HEADER_BYTES as u32).ok_or(
            DirectCascError::InvalidLocalHeader {
                key: *key,
                location,
            },
        )? as u64;
        let reader = self
            .archives
            .open_slice(
                location.segment,
                location.offset + LOCAL_HEADER_BYTES,
                payload_length,
            )
            .map_err(DirectCascError::Storage)?;
        Ok(EncodedReader {
            key: *key,
            location,
            reader,
        })
    }

    pub fn open_encoding_table(&self) -> Result<EncodedReader, DirectCascError> {
        self.open_encoded(&self.build.encoding.encoding_key)
    }

    fn validate_local_header(
        &self,
        key: &CascKey,
        location: IndexedFile,
    ) -> Result<(), DirectCascError> {
        let mut header = [0_u8; LOCAL_HEADER_BYTES as usize];
        self.archives
            .read_range(location.segment, location.offset, &mut header)
            .map_err(DirectCascError::Storage)?;
        let mut stored_key = <[u8; 16]>::try_from(&header[..16]).expect("fixed CASC header key");
        stored_key.reverse();
        let stored_size = u32::from_le_bytes(header[16..20].try_into().unwrap());
        let sparse_header = stored_key.iter().all(|byte| *byte == 0) && stored_size == 0;
        if !sparse_header && (stored_key[..9] != key.bytes()[..9] || stored_size != location.size) {
            return Err(DirectCascError::InvalidLocalHeader {
                key: *key,
                location,
            });
        }
        Ok(())
    }
}

pub struct EncodedReader {
    key: CascKey,
    location: IndexedFile,
    reader: crate::SegmentSlice,
}

impl EncodedReader {
    pub fn key(&self) -> CascKey {
        self.key
    }

    pub fn location(&self) -> IndexedFile {
        self.location
    }

    pub fn encoded_len(&self) -> u64 {
        self.reader.len()
    }
}

impl Read for EncodedReader {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.reader.read(buffer)
    }
}

impl std::io::Seek for EncodedReader {
    fn seek(&mut self, position: std::io::SeekFrom) -> std::io::Result<u64> {
        self.reader.seek(position)
    }
}

#[derive(Debug)]
pub enum DirectCascError {
    Storage(StorageError),
    Config(ConfigError),
    Index(IndexError),
    MissingKey(CascKey),
    InvalidLocalHeader { key: CascKey, location: IndexedFile },
}

impl fmt::Display for DirectCascError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => error.fmt(formatter),
            Self::Config(error) => error.fmt(formatter),
            Self::Index(error) => error.fmt(formatter),
            Self::MissingKey(key) => write!(formatter, "CASC-ключ {key} отсутствует в local index"),
            Self::InvalidLocalHeader { key, location } => write!(
                formatter,
                "заголовок {key} не совпадает с index entry data.{:03}@{} ({} байт)",
                location.segment, location.offset, location.size
            ),
        }
    }
}

impl std::error::Error for DirectCascError {}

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
