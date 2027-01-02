use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};

use thiserror::Error;

const MD34_DISK_MAGIC: [u8; 4] = *b"43DM";
const HEADER_BYTES: u64 = 24;
const INDEX_ENTRY_BYTES: u64 = 16;

#[derive(Debug, Error)]
pub enum M3Error {
    #[error("ошибка чтения M3: {0}")]
    Io(#[from] io::Error),
    #[error("неподдерживаемая сигнатура M3: {0:02x?}")]
    UnsupportedMagic([u8; 4]),
    #[error("повреждённый M3: {0}")]
    Invalid(String),
    #[error("секция M3 {0} отсутствует")]
    MissingSection(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionReference {
    pub entries: u32,
    pub index: u32,
    pub flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M3Header {
    pub index_offset: u32,
    pub index_count: u32,
    pub model: SectionReference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3Section {
    pub tag: String,
    pub offset: u32,
    pub repetitions: u32,
    pub version: u32,
    pub stored_bytes: u64,
}

impl M3Section {
    pub fn probable_stride(&self) -> Option<u64> {
        (self.repetitions != 0 && self.stored_bytes % u64::from(self.repetitions) == 0)
            .then(|| self.stored_bytes / u64::from(self.repetitions))
    }
}

#[derive(Debug, Clone)]
pub struct M3Asset {
    file_len: u64,
    header: M3Header,
    sections: Vec<M3Section>,
}

impl M3Asset {
    /// Reads one compressed CASC payload sequentially, then parses its index.
    /// This is faster than forcing the archive backend to satisfy distant
    /// random seeks while it is still decoding BLTE frames.
    pub fn read<R: Read>(source: &mut R, known_len: u64) -> Result<Self, M3Error> {
        let capacity = usize::try_from(known_len)
            .map_err(|_| M3Error::Invalid("M3 не помещается в адресное пространство".into()))?;
        let mut bytes = Vec::with_capacity(capacity);
        source.take(known_len).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != known_len {
            return Err(M3Error::Invalid(format!(
                "ожидалось {known_len} байт, прочитано {}",
                bytes.len()
            )));
        }
        Self::inspect(&mut io::Cursor::new(bytes))
    }

    /// Reads only the M3 header and index. Geometry and animation sections stay
    /// in CASC until `read_section` is called by the renderer.
    pub fn inspect<R: Read + Seek>(source: &mut R) -> Result<Self, M3Error> {
        let file_len = source.seek(SeekFrom::End(0))?;
        if file_len < HEADER_BYTES {
            return Err(M3Error::Invalid(format!(
                "файл короче заголовка: {file_len} байт"
            )));
        }
        source.seek(SeekFrom::Start(0))?;
        let mut header_bytes = [0_u8; HEADER_BYTES as usize];
        source.read_exact(&mut header_bytes)?;
        let magic = header_bytes[0..4].try_into().expect("fixed slice");
        if magic != MD34_DISK_MAGIC {
            return Err(M3Error::UnsupportedMagic(magic));
        }

        let header = M3Header {
            index_offset: le_u32(&header_bytes, 4),
            index_count: le_u32(&header_bytes, 8),
            model: SectionReference {
                entries: le_u32(&header_bytes, 12),
                index: le_u32(&header_bytes, 16),
                flags: le_u32(&header_bytes, 20),
            },
        };
        validate_header(header, file_len)?;

        source.seek(SeekFrom::Start(u64::from(header.index_offset)))?;
        // CASC can back this stream with compressed BLTE frames. One bulk read
        // avoids hundreds of native calls and repeated decoder setup for an
        // index containing many tiny 16-byte records.
        let index_len = usize::try_from(u64::from(header.index_count) * INDEX_ENTRY_BYTES)
            .map_err(|_| M3Error::Invalid("индекс не помещается в память".into()))?;
        let mut index_bytes = vec![0_u8; index_len];
        source.read_exact(&mut index_bytes)?;
        let mut sections = Vec::with_capacity(header.index_count as usize);
        for entry in index_bytes.chunks_exact(INDEX_ENTRY_BYTES as usize) {
            sections.push(M3Section {
                tag: decode_disk_tag(entry[0..4].try_into().expect("fixed slice")),
                offset: le_u32(&entry, 4),
                repetitions: le_u32(&entry, 8),
                version: le_u32(&entry, 12),
                stored_bytes: 0,
            });
        }
        validate_and_measure_sections(&mut sections, header, file_len)?;
        Ok(Self {
            file_len,
            header,
            sections,
        })
    }

    pub fn file_len(&self) -> u64 {
        self.file_len
    }

    pub fn header(&self) -> M3Header {
        self.header
    }

    pub fn sections(&self) -> &[M3Section] {
        &self.sections
    }

    pub fn model_section(&self) -> Option<&M3Section> {
        self.sections.get(self.header.model.index as usize)
    }

    pub fn tag_histogram(&self) -> BTreeMap<&str, usize> {
        let mut tags = BTreeMap::new();
        for section in &self.sections {
            *tags.entry(section.tag.as_str()).or_default() += 1;
        }
        tags
    }

    pub fn read_section<R: Read + Seek>(
        &self,
        source: &mut R,
        section_index: usize,
    ) -> Result<Vec<u8>, M3Error> {
        let section = self
            .sections
            .get(section_index)
            .ok_or(M3Error::MissingSection(section_index))?;
        let byte_count = usize::try_from(section.stored_bytes).map_err(|_| {
            M3Error::Invalid(format!("секция {section_index} слишком велика для памяти"))
        })?;
        let mut bytes = vec![0_u8; byte_count];
        source.seek(SeekFrom::Start(u64::from(section.offset)))?;
        source.read_exact(&mut bytes)?;
        Ok(bytes)
    }
}

fn validate_header(header: M3Header, file_len: u64) -> Result<(), M3Error> {
    let index_start = u64::from(header.index_offset);
    let index_bytes = u64::from(header.index_count)
        .checked_mul(INDEX_ENTRY_BYTES)
        .ok_or_else(|| M3Error::Invalid("переполнение размера индекса".into()))?;
    let index_end = index_start
        .checked_add(index_bytes)
        .ok_or_else(|| M3Error::Invalid("переполнение смещения индекса".into()))?;
    if index_start < HEADER_BYTES || index_end > file_len {
        return Err(M3Error::Invalid(format!(
            "индекс {index_start}..{index_end} выходит за файл {file_len}"
        )));
    }
    if header.model.entries == 0 || header.model.index >= header.index_count {
        return Err(M3Error::Invalid(format!(
            "некорректная ссылка MODL: entries={}, index={} из {}",
            header.model.entries, header.model.index, header.index_count
        )));
    }
    Ok(())
}

fn validate_and_measure_sections(
    sections: &mut [M3Section],
    header: M3Header,
    file_len: u64,
) -> Result<(), M3Error> {
    let index_offset = u64::from(header.index_offset);
    let mut ordered = sections
        .iter()
        .enumerate()
        .filter(|(_, section)| section.repetitions != 0 && section.offset != 0)
        .map(|(index, section)| (u64::from(section.offset), index))
        .collect::<Vec<_>>();
    ordered.sort_unstable();
    for window_index in 0..ordered.len() {
        let (start, section_index) = ordered[window_index];
        let end = ordered
            .get(window_index + 1)
            .map(|(offset, _)| *offset)
            .unwrap_or(index_offset);
        if start < HEADER_BYTES || start > index_offset || end < start || end > file_len {
            return Err(M3Error::Invalid(format!(
                "секция {section_index} имеет диапазон {start}..{end} вне данных"
            )));
        }
        sections[section_index].stored_bytes = end - start;
    }
    let model = &sections[header.model.index as usize];
    if model.tag != "MODL" {
        return Err(M3Error::Invalid(format!(
            "заголовок ссылается на {}, ожидалась MODL",
            model.tag
        )));
    }
    Ok(())
}

fn le_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed slice"))
}

fn decode_disk_tag(mut bytes: [u8; 4]) -> String {
    bytes.reverse();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn fixture() -> Cursor<Vec<u8>> {
        let mut bytes = vec![0xaa; 96];
        bytes[0..4].copy_from_slice(b"43DM");
        bytes[4..8].copy_from_slice(&64_u32.to_le_bytes());
        bytes[8..12].copy_from_slice(&2_u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&1_u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&0_u32.to_le_bytes());
        bytes[64..68].copy_from_slice(b"____");
        bytes[68..72].copy_from_slice(&24_u32.to_le_bytes());
        bytes[72..76].copy_from_slice(&4_u32.to_le_bytes());
        bytes[76..80].copy_from_slice(&0_u32.to_le_bytes());
        bytes[80..84].copy_from_slice(b"LDOM");
        bytes[84..88].copy_from_slice(&48_u32.to_le_bytes());
        bytes[88..92].copy_from_slice(&1_u32.to_le_bytes());
        bytes[92..96].copy_from_slice(&23_u32.to_le_bytes());
        Cursor::new(bytes)
    }

    #[test]
    fn inspects_header_without_loading_payload_sections() {
        let asset = M3Asset::inspect(&mut fixture()).expect("valid fixture");
        assert_eq!(asset.file_len(), 96);
        assert_eq!(asset.sections().len(), 2);
        assert_eq!(asset.sections()[0].stored_bytes, 24);
        assert_eq!(asset.model_section().unwrap().tag, "MODL");
        assert_eq!(asset.model_section().unwrap().version, 23);
    }

    #[test]
    fn reads_one_section_on_demand() {
        let mut source = fixture();
        let asset = M3Asset::inspect(&mut source).expect("valid fixture");
        assert_eq!(asset.read_section(&mut source, 0).unwrap().len(), 24);
        assert_eq!(source.position(), 48);
    }

    #[test]
    fn rejects_invalid_model_reference() {
        let mut source = fixture();
        source.get_mut()[16..20].copy_from_slice(&9_u32.to_le_bytes());
        assert!(matches!(
            M3Asset::inspect(&mut source),
            Err(M3Error::Invalid(_))
        ));
    }

    #[test]
    fn reads_sequential_asset_payload() {
        let bytes = fixture().into_inner();
        let asset = M3Asset::read(&mut bytes.as_slice(), bytes.len() as u64).unwrap();
        assert_eq!(asset.sections().len(), 2);
        assert_eq!(asset.model_section().unwrap().tag, "MODL");
    }

    #[test]
    fn accepts_zero_offset_empty_sections() {
        let mut source = fixture();
        source.get_mut()[68..72].copy_from_slice(&0_u32.to_le_bytes());
        source.get_mut()[72..76].copy_from_slice(&0_u32.to_le_bytes());
        let asset = M3Asset::inspect(&mut source).expect("empty reference is valid");
        assert_eq!(asset.sections()[0].stored_bytes, 0);
        assert_eq!(asset.model_section().unwrap().stored_bytes, 16);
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
