use std::{
    fmt,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct ArchiveSegment {
    pub index: u16,
    pub path: PathBuf,
    pub length: u64,
}

#[derive(Debug, Clone)]
pub struct GameStorage {
    root: PathBuf,
    segments: Vec<ArchiveSegment>,
    total_bytes: u64,
}

impl GameStorage {
    pub fn open(game_root: impl AsRef<Path>) -> Result<Self, StorageError> {
        let root = game_root.as_ref().join("HeroesData");
        let data_root = root.join("data");
        let mut segments = Vec::new();

        for entry in fs::read_dir(&data_root).map_err(StorageError::Io)? {
            let entry = entry.map_err(StorageError::Io)?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(raw_index) = name.strip_prefix("data.") else {
                continue;
            };
            let Ok(index) = raw_index.parse::<u16>() else {
                continue;
            };
            let metadata = entry.metadata().map_err(StorageError::Io)?;
            if metadata.is_file() {
                segments.push(ArchiveSegment {
                    index,
                    path: entry.path(),
                    length: metadata.len(),
                });
            }
        }

        segments.sort_by_key(|segment| segment.index);
        if segments.is_empty() {
            return Err(StorageError::NoArchiveSegments(data_root));
        }
        for (expected, segment) in segments.iter().enumerate() {
            if segment.index as usize != expected {
                return Err(StorageError::MissingArchiveSegment(expected as u16));
            }
        }
        let total_bytes = segments.iter().map(|segment| segment.length).sum();
        Ok(Self {
            root,
            segments,
            total_bytes,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn segments(&self) -> &[ArchiveSegment] {
        &self.segments
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn open_segment(&self, index: u16) -> Result<SegmentReader, StorageError> {
        let segment = self
            .segments
            .get(index as usize)
            .filter(|segment| segment.index == index)
            .ok_or(StorageError::MissingArchiveSegment(index))?;
        let file = File::open(&segment.path).map_err(StorageError::Io)?;
        Ok(SegmentReader {
            file,
            length: segment.length,
            position: 0,
        })
    }

    pub fn open_slice(
        &self,
        segment: u16,
        offset: u64,
        length: u64,
    ) -> Result<SegmentSlice, StorageError> {
        let archive = self
            .segments
            .get(segment as usize)
            .filter(|archive| archive.index == segment)
            .ok_or(StorageError::MissingArchiveSegment(segment))?;
        let end = offset
            .checked_add(length)
            .ok_or(StorageError::RangeOutsideSegment {
                segment,
                offset,
                length: usize::try_from(length).unwrap_or(usize::MAX),
            })?;
        if end > archive.length {
            return Err(StorageError::RangeOutsideSegment {
                segment,
                offset,
                length: usize::try_from(length).unwrap_or(usize::MAX),
            });
        }
        let mut file = File::open(&archive.path).map_err(StorageError::Io)?;
        file.seek(SeekFrom::Start(offset))
            .map_err(StorageError::Io)?;
        Ok(SegmentSlice {
            file,
            start: offset,
            length,
            position: 0,
        })
    }

    /// Reads only the requested byte range from an installed archive segment.
    /// No persistent unpacked copy is created.
    pub fn read_range(
        &self,
        segment: u16,
        offset: u64,
        destination: &mut [u8],
    ) -> Result<(), StorageError> {
        let mut reader = self.open_segment(segment)?;
        let end = offset.checked_add(destination.len() as u64).ok_or(
            StorageError::RangeOutsideSegment {
                segment,
                offset,
                length: destination.len(),
            },
        )?;
        if end > reader.length {
            return Err(StorageError::RangeOutsideSegment {
                segment,
                offset,
                length: destination.len(),
            });
        }
        reader
            .seek(SeekFrom::Start(offset))
            .map_err(StorageError::Io)?;
        reader.read_exact(destination).map_err(StorageError::Io)
    }
}

pub struct SegmentReader {
    file: File,
    length: u64,
    position: u64,
}

pub struct SegmentSlice {
    file: File,
    start: u64,
    length: u64,
    position: u64,
}

impl SegmentSlice {
    pub fn len(&self) -> u64 {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }
}

impl Read for SegmentSlice {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let remaining = self.length.saturating_sub(self.position);
        let requested = usize::try_from(remaining.min(buffer.len() as u64)).unwrap_or(buffer.len());
        let read = self.file.read(&mut buffer[..requested])?;
        self.position += read as u64;
        Ok(read)
    }
}

impl Seek for SegmentSlice {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let relative = match position {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::End(offset) => self.length as i128 + offset as i128,
            SeekFrom::Current(offset) => self.position as i128 + offset as i128,
        };
        if !(0..=self.length as i128).contains(&relative) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek outside CASC slice",
            ));
        }
        let relative = relative as u64;
        self.file.seek(SeekFrom::Start(self.start + relative))?;
        self.position = relative;
        Ok(relative)
    }
}

impl Read for SegmentReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let remaining = self.length.saturating_sub(self.position);
        let requested = usize::try_from(remaining.min(buffer.len() as u64)).unwrap_or(buffer.len());
        let read = self.file.read(&mut buffer[..requested])?;
        self.position += read as u64;
        Ok(read)
    }
}

impl Seek for SegmentReader {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let absolute = match position {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::End(offset) => self.length as i128 + offset as i128,
            SeekFrom::Current(offset) => self.position as i128 + offset as i128,
        };
        if !(0..=self.length as i128).contains(&absolute) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek outside CASC segment",
            ));
        }
        let absolute = absolute as u64;
        self.file.seek(SeekFrom::Start(absolute))?;
        self.position = absolute;
        Ok(absolute)
    }
}

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    NoArchiveSegments(PathBuf),
    MissingArchiveSegment(u16),
    RangeOutsideSegment {
        segment: u16,
        offset: u64,
        length: usize,
    },
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::NoArchiveSegments(path) => {
                write!(
                    formatter,
                    "в {} не найдены CASC-сегменты data.NNN",
                    path.display()
                )
            }
            Self::MissingArchiveSegment(index) => {
                write!(formatter, "отсутствует CASC-сегмент data.{index:03}")
            }
            Self::RangeOutsideSegment {
                segment,
                offset,
                length,
            } => write!(
                formatter,
                "диапазон {offset}..{} выходит за data.{segment:03}",
                offset.saturating_add(*length as u64)
            ),
        }
    }
}

impl std::error::Error for StorageError {}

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
