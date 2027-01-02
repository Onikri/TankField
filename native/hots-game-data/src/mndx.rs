use std::{fmt, io, io::Read, io::Seek};

const MNDX_MAGIC: [u8; 4] = *b"MNDX";
const MAR_INFO_BYTES: u32 = 20;
const ROOT_ENTRY_BYTES: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MndxHeader {
    pub header_version: u32,
    pub format_version: u32,
    pub build_primary: Option<u32>,
    pub build_secondary: Option<u32>,
    pub mar_info_offset: u32,
    pub mar_info_count: u32,
    pub mar_info_size: u32,
    pub entries_offset: u32,
    pub entries_total: u32,
    pub entries_valid: u32,
    pub entry_size: u32,
}

impl MndxHeader {
    pub fn read(reader: &mut (impl Read + Seek)) -> Result<Self, MndxError> {
        let mut magic = [0_u8; 4];
        reader.read_exact(&mut magic).map_err(MndxError::Io)?;
        if magic != MNDX_MAGIC {
            return Err(MndxError::InvalidMagic(magic));
        }
        let header_version = read_u32_le(reader)?;
        let format_version = read_u32_le(reader)?;
        if !(1..=2).contains(&format_version) || header_version > 2 {
            return Err(MndxError::UnsupportedVersion {
                header_version,
                format_version,
            });
        }
        let (build_primary, build_secondary) = if header_version == 2 {
            (Some(read_u32_le(reader)?), Some(read_u32_le(reader)?))
        } else {
            (None, None)
        };
        let header = Self {
            header_version,
            format_version,
            build_primary,
            build_secondary,
            mar_info_offset: read_u32_le(reader)?,
            mar_info_count: read_u32_le(reader)?,
            mar_info_size: read_u32_le(reader)?,
            entries_offset: read_u32_le(reader)?,
            entries_total: read_u32_le(reader)?,
            entries_valid: read_u32_le(reader)?,
            entry_size: read_u32_le(reader)?,
        };
        header.validate()?;
        Ok(header)
    }

    fn validate(&self) -> Result<(), MndxError> {
        if self.mar_info_count > 3 || self.mar_info_size != MAR_INFO_BYTES {
            return Err(MndxError::InvalidMarDirectory {
                count: self.mar_info_count,
                entry_size: self.mar_info_size,
            });
        }
        if self.entry_size != ROOT_ENTRY_BYTES || self.entries_valid > self.entries_total {
            return Err(MndxError::InvalidRootDirectory {
                total: self.entries_total,
                valid: self.entries_valid,
                entry_size: self.entry_size,
            });
        }
        Ok(())
    }
}

fn read_u32_le(reader: &mut impl Read) -> Result<u32, MndxError> {
    let mut bytes = [0_u8; 4];
    reader.read_exact(&mut bytes).map_err(MndxError::Io)?;
    Ok(u32::from_le_bytes(bytes))
}

#[derive(Debug)]
pub enum MndxError {
    Io(io::Error),
    InvalidMagic([u8; 4]),
    UnsupportedVersion {
        header_version: u32,
        format_version: u32,
    },
    InvalidMarDirectory {
        count: u32,
        entry_size: u32,
    },
    InvalidRootDirectory {
        total: u32,
        valid: u32,
        entry_size: u32,
    },
}

impl fmt::Display for MndxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::InvalidMagic(magic) => write!(formatter, "ожидался MNDX, получено {magic:02x?}"),
            Self::UnsupportedVersion {
                header_version,
                format_version,
            } => write!(
                formatter,
                "неподдерживаемая версия MNDX header={header_version}, format={format_version}"
            ),
            Self::InvalidMarDirectory { count, entry_size } => write!(
                formatter,
                "некорректный каталог MNDX MAR: count={count}, entry_size={entry_size}"
            ),
            Self::InvalidRootDirectory {
                total,
                valid,
                entry_size,
            } => write!(
                formatter,
                "некорректный каталог MNDX root: total={total}, valid={valid}, entry_size={entry_size}"
            ),
        }
    }
}

impl std::error::Error for MndxError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_version_two_header() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MNDX");
        for value in [2_u32, 2, 97650, 97650, 48, 3, 20, 108, 10, 4, 24] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let header = MndxHeader::read(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(header.build_primary, Some(97650));
        assert_eq!(header.mar_info_count, 3);
        assert_eq!(header.entries_valid, 4);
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
