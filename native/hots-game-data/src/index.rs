use crate::CascKey;
use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const INDEX_BUCKETS: u8 = 16;
const ENTRY_BYTES: u32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedFile {
    pub segment: u16,
    pub offset: u64,
    pub size: u32,
}

#[derive(Debug, Clone)]
pub struct LocalIndex {
    files: Vec<PathBuf>,
    entries: HashMap<[u8; 9], IndexedFile>,
}

impl LocalIndex {
    pub fn read(game_root: impl AsRef<Path>) -> Result<Self, IndexError> {
        let data_root = game_root.as_ref().join("HeroesData").join("data");
        let files = current_index_files(&data_root)?;
        let mut entries = HashMap::new();
        for path in &files {
            parse_index(path, &mut entries)?;
        }
        Ok(Self { files, entries })
    }

    pub fn get(&self, key: &CascKey) -> Option<IndexedFile> {
        self.entries.get(&key.prefix9()).copied()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }
}

fn current_index_files(data_root: &Path) -> Result<Vec<PathBuf>, IndexError> {
    let mut newest = BTreeMap::<u8, PathBuf>::new();
    for entry in fs::read_dir(data_root).map_err(IndexError::Io)? {
        let entry = entry.map_err(IndexError::Io)?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(stem) = name.strip_suffix(".idx") else {
            continue;
        };
        if stem.len() < 3 || !stem.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(bucket) = u8::from_str_radix(&name[..2], 16) else {
            continue;
        };
        if bucket >= INDEX_BUCKETS {
            continue;
        }
        newest
            .entry(bucket)
            .and_modify(|current| {
                if path.file_name() > current.file_name() {
                    *current = path.clone();
                }
            })
            .or_insert(path);
    }
    if newest.len() != INDEX_BUCKETS as usize {
        return Err(IndexError::MissingBuckets {
            root: data_root.to_path_buf(),
            found: newest.keys().copied().collect(),
        });
    }
    Ok(newest.into_values().collect())
}

fn parse_index(path: &Path, entries: &mut HashMap<[u8; 9], IndexedFile>) -> Result<(), IndexError> {
    let mut reader = BufReader::new(File::open(path).map_err(IndexError::Io)?);
    let header_length = read_u32_le(&mut reader)? as u64;
    let _header_checksum = read_u32_le(&mut reader)?;
    let data_position = align(8 + header_length, 16);
    reader
        .seek(SeekFrom::Start(data_position))
        .map_err(IndexError::Io)?;
    let data_length = read_u32_le(&mut reader)?;
    let _data_checksum = read_u32_le(&mut reader)?;
    if data_length % ENTRY_BYTES != 0 {
        return Err(IndexError::MisalignedEntries {
            path: path.to_path_buf(),
            bytes: data_length,
        });
    }

    for _ in 0..(data_length / ENTRY_BYTES) {
        let mut prefix = [0_u8; 9];
        reader.read_exact(&mut prefix).map_err(IndexError::Io)?;
        let mut index_high = [0_u8; 1];
        reader.read_exact(&mut index_high).map_err(IndexError::Io)?;
        let index_low = read_u32_be(&mut reader)?;
        let size = read_u32_le(&mut reader)?;
        let segment = ((index_high[0] as u16) << 2) | ((index_low >> 30) as u16);
        let offset = (index_low & 0x3fff_ffff) as u64;
        entries.entry(prefix).or_insert(IndexedFile {
            segment,
            offset,
            size,
        });
    }
    Ok(())
}

fn read_u32_le(reader: &mut impl Read) -> Result<u32, IndexError> {
    let mut bytes = [0_u8; 4];
    reader.read_exact(&mut bytes).map_err(IndexError::Io)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u32_be(reader: &mut impl Read) -> Result<u32, IndexError> {
    let mut bytes = [0_u8; 4];
    reader.read_exact(&mut bytes).map_err(IndexError::Io)?;
    Ok(u32::from_be_bytes(bytes))
}

fn align(value: u64, alignment: u64) -> u64 {
    (value + alignment - 1) & !(alignment - 1)
}

#[derive(Debug)]
pub enum IndexError {
    Io(io::Error),
    MissingBuckets { root: PathBuf, found: Vec<u8> },
    MisalignedEntries { path: PathBuf, bytes: u32 },
}

impl fmt::Display for IndexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(
                formatter,
                "не удалось прочитать локальный CASC index: {error}"
            ),
            Self::MissingBuckets { root, found } => write!(
                formatter,
                "в {} найдены не все 16 CASC index buckets: {found:?}",
                root.display()
            ),
            Self::MisalignedEntries { path, bytes } => write!(
                formatter,
                "таблица записей {} имеет некорректный размер {bytes}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for IndexError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_index_sections() {
        assert_eq!(align(8, 16), 16);
        assert_eq!(align(33, 16), 48);
        assert_eq!(align(4096, 4096), 4096);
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
