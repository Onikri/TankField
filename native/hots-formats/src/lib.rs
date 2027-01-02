use hots_game_data::Blob;
use std::sync::Arc;
use thiserror::Error;

pub mod arena;
pub mod arena_fight;
pub mod arena_river;
pub mod cliffs;
pub mod dds;
pub mod mind;
pub mod mpq_write;
pub mod own_ground;
pub mod own_units;
pub mod repaint;
pub mod reshape;
pub mod rewater;
pub mod scene_script;
pub mod sight;
pub mod stormmap;
pub mod stormreplay;
pub mod tga;
pub mod walk;

const MD34_DISK_MAGIC: [u8; 4] = *b"43DM";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionIndex(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionReference {
    pub entries: u32,
    pub index: SectionIndex,
    pub flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionMeta {
    pub tag: [u8; 4],
    pub offset: u32,
    pub count: u32,
    pub version: u32,
    pub stored_bytes: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct SectionView<'a> {
    pub meta: SectionMeta,
    pub bytes: &'a [u8],
}

impl<'a> SectionView<'a> {
    pub fn stride(self) -> Result<usize, FormatError> {
        if self.meta.count == 0 {
            return Ok(0);
        }
        if let Some(stride) = known_stride(self.meta.tag, self.meta.version) {
            let required = stride
                .checked_mul(self.meta.count as usize)
                .ok_or(FormatError::Overflow)?;
            if required > self.bytes.len() {
                return Err(FormatError::InvalidStride(self.meta.tag));
            }
            return Ok(stride);
        }
        let count = self.meta.count as usize;
        if self.bytes.len() % count != 0 {
            return Err(FormatError::InvalidStride(self.meta.tag));
        }
        Ok(self.bytes.len() / count)
    }

    pub fn entry(self, index: usize) -> Result<&'a [u8], FormatError> {
        let stride = self.stride()?;
        let start = index.checked_mul(stride).ok_or(FormatError::Overflow)?;
        self.bytes
            .get(start..start + stride)
            .ok_or(FormatError::Truncated)
    }
}

fn known_stride(tag: [u8; 4], version: u32) -> Option<usize> {
    match (&tag, version) {
        (b"CHAR" | b"U8__", _) => Some(1),
        (b"U16_", _) => Some(2),
        (b"I16_", _) => Some(2),
        (b"U32_" | b"I32_" | b"REAL" | b"SR32", _) => Some(4),
        (b"VEC2", _) => Some(8),
        (b"VEC3" | b"SVC3", _) => Some(12),
        (b"VEC4" | b"QUAT", _) => Some(16),
        (b"MATM", 0) => Some(8),
        (b"SCHR", 0) => Some(12),
        (b"MADD", 1) => Some(140),
        (b"MADD", 2) => Some(152),
        (b"MADD", 3) => Some(160),
        (b"DIS_", 4) => Some(68),
        (b"TER_", 0) => Some(24),
        (b"TER_", 1) => Some(28),
        (b"VOL_", 0) => Some(84),
        (b"CREP", 0) => Some(24),
        (b"CREP", 1) => Some(28),
        (b"VON_", 0) => Some(268),
        (b"STBM", 0) => Some(48),
        (b"REF_", 1) => Some(84),
        (b"REF_", 2) => Some(156),
        (b"REF_", 3) => Some(160),
        (b"LFLR", 2) => Some(80),
        (b"LFLR", 3) => Some(152),
        (b"CMP_", 2) => Some(28),
        (b"CMS_", 0) => Some(24),
        (b"BAT_", 1) => Some(14),
        (b"DIV_", 2) => Some(52),
        (b"REGN", 2) => Some(28),
        (b"REGN", 3) => Some(36),
        (b"REGN", 4) => Some(40),
        (b"REGN", 5) => Some(48),
        (b"BONE", 1) => Some(160),
        (b"SEQS", 2) => Some(92),
        (b"STS_", 0) => Some(28),
        (b"STC_", 4) => Some(204),
        (b"STG_", 0) => Some(24),
        (
            b"SDEV" | b"SDU6" | b"SDFG" | b"SDS6" | b"SDR3" | b"SD2V" | b"SD3V" | b"SD4Q" | b"SDCC"
            | b"SDMB" | b"FLAG",
            0,
        ) => Some(32),
        (b"PROJ", 4 | 5) => Some(388),
        (b"PAR_", 10) => Some(1300),
        (b"PAR_", 11) => Some(1304),
        (b"PAR_", 12) => Some(1316),
        (b"PAR_", 14) => Some(1356),
        (b"PAR_", 17) => Some(1460),
        (b"PAR_", 18 | 19 | 21) => Some(1464),
        (b"PAR_", 22) => Some(1484),
        (b"PAR_", 23) => Some(1492),
        (b"PAR_", 24) => Some(1496),
        (b"RIB_", 4) => Some(744),
        (b"RIB_", 5 | 6) => Some(748),
        (b"RIB_", 8) => Some(756),
        (b"RIB_", 9) => Some(760),
        (b"LITE", 7) => Some(212),
        (b"IREF", _) => Some(64),
        (b"ATT_", 1) => Some(20),
        (b"MAT_", 15) => Some(268),
        (b"MAT_", 16..=18) => Some(280),
        (b"MAT_", 19) => Some(340),
        (b"MAT_", 20) => Some(352),
        (b"LAYR", 20..=22) => Some(356),
        (b"LAYR", 23) => Some(428),
        (b"LAYR", 24) => Some(436),
        (b"LAYR", 25) => Some(468),
        (b"LAYR", 26) => Some(464),
        (b"MODL", 20) => Some(748),
        (b"MODL", 21) => Some(760),
        (b"MODL", 23) => Some(784),
        (b"MODL", 24) => Some(796),
        (b"MODL", 25) => Some(808),
        (b"MODL", 26) => Some(820),
        (b"MODL", 28) => Some(844),
        (b"MODL", 29) => Some(856),
        (b"MODL", 30) => Some(868),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModelView {
    pub version: u32,
    pub vertex_flags: u32,
    pub sequences: SectionReference,
    pub sequence_transformation_sets: SectionReference,
    pub sequence_transformation_collections: SectionReference,
    pub sequence_transformation_groups: SectionReference,
    pub bones: SectionReference,
    pub vertices: SectionReference,
    pub divisions: SectionReference,
    pub bone_lookup: SectionReference,
    pub attachments: SectionReference,
    pub material_references: SectionReference,
    pub standard_materials: SectionReference,
    pub displacement_materials: SectionReference,
    pub composite_materials: SectionReference,
    pub terrain_materials: SectionReference,
    pub volume_materials: SectionReference,
    pub creep_materials: SectionReference,
    pub volume_noise_materials: Option<SectionReference>,
    pub splat_terrain_bake_materials: Option<SectionReference>,
    pub reflection_materials: Option<SectionReference>,
    pub lens_flare_materials: Option<SectionReference>,
    pub buffer_materials: Option<SectionReference>,
    pub lights: SectionReference,
    pub particles: SectionReference,
    pub ribbons: SectionReference,
    pub projections: SectionReference,
    pub inverse_bind: SectionReference,
}

#[derive(Clone)]
pub struct M3Document {
    blob: Blob,
    model: SectionReference,
    sections: Arc<[SectionMeta]>,
}

impl M3Document {
    pub fn parse(blob: Blob) -> Result<Self, FormatError> {
        let bytes = blob.bytes();
        if bytes.len() < 24 {
            return Err(FormatError::Truncated);
        }
        if bytes[0..4] != MD34_DISK_MAGIC {
            return Err(FormatError::Magic(bytes[0..4].try_into().unwrap()));
        }
        let index_offset = le_u32(bytes, 4)? as usize;
        let index_count = le_u32(bytes, 8)? as usize;
        let model = SectionReference {
            entries: le_u32(bytes, 12)?,
            index: SectionIndex(le_u32(bytes, 16)?),
            flags: le_u32(bytes, 20)?,
        };
        let index_bytes = index_count.checked_mul(16).ok_or(FormatError::Overflow)?;
        let index_end = index_offset
            .checked_add(index_bytes)
            .ok_or(FormatError::Overflow)?;
        if index_offset < 24 || index_end > bytes.len() {
            return Err(FormatError::Truncated);
        }
        let mut sections = Vec::with_capacity(index_count);
        for entry in bytes[index_offset..index_end].chunks_exact(16) {
            let mut tag: [u8; 4] = entry[0..4].try_into().unwrap();
            tag.reverse();
            sections.push(SectionMeta {
                tag,
                offset: le_u32(entry, 4)?,
                count: le_u32(entry, 8)?,
                version: le_u32(entry, 12)?,
                stored_bytes: 0,
            });
        }
        let mut ordered = sections
            .iter()
            .enumerate()
            .filter(|(_, section)| section.count != 0 && section.offset != 0)
            .map(|(index, section)| (section.offset as usize, index))
            .collect::<Vec<_>>();
        ordered.sort_unstable();
        for position in 0..ordered.len() {
            let (start, section_index) = ordered[position];
            let end = ordered
                .get(position + 1)
                .map(|entry| entry.0)
                .unwrap_or(index_offset);
            if start < 24 || start > index_offset || end < start || end > index_offset {
                return Err(FormatError::InvalidSection(section_index));
            }
            sections[section_index].stored_bytes =
                u32::try_from(end - start).map_err(|_| FormatError::Overflow)?;
        }
        let model_index = model.index.0 as usize;
        if model.entries == 0
            || sections.get(model_index).map(|section| section.tag) != Some(*b"MODL")
        {
            return Err(FormatError::InvalidModelReference);
        }
        Ok(Self {
            blob,
            model,
            sections: sections.into(),
        })
    }

    pub fn blob(&self) -> &Blob {
        &self.blob
    }
    pub fn model(&self) -> SectionReference {
        self.model
    }
    pub fn sections(&self) -> &[SectionMeta] {
        &self.sections
    }
    pub fn section(&self, index: SectionIndex) -> Result<&[u8], FormatError> {
        let meta = self
            .sections
            .get(index.0 as usize)
            .ok_or(FormatError::MissingSection(index.0))?;
        if meta.count == 0 || meta.stored_bytes == 0 {
            return Ok(&[]);
        }
        let start = meta.offset as usize;
        let end = start
            .checked_add(meta.stored_bytes as usize)
            .ok_or(FormatError::Overflow)?;
        self.blob
            .bytes()
            .get(start..end)
            .ok_or(FormatError::Truncated)
    }

    pub fn view(&self, reference: SectionReference) -> Result<SectionView<'_>, FormatError> {
        let meta = *self
            .sections
            .get(reference.index.0 as usize)
            .ok_or(FormatError::MissingSection(reference.index.0))?;
        // Nothing refers to the header's own section: a reference of zeros is an array without entries.
        if reference.entries == 0 && reference.index.0 == 0 {
            return Ok(SectionView {
                meta: SectionMeta { count: 0, stored_bytes: 0, ..meta },
                bytes: &[],
            });
        }
        if reference.entries != 0 && meta.count != reference.entries {
            return Err(FormatError::ReferenceCount {
                expected: reference.entries,
                actual: meta.count,
            });
        }
        Ok(SectionView {
            meta,
            bytes: self.section(reference.index)?,
        })
    }

    pub fn model_view(&self) -> Result<ModelView, FormatError> {
        let section = self.view(self.model)?;
        if section.meta.tag != *b"MODL" {
            return Err(FormatError::InvalidModelReference);
        }
        let bytes = section.entry(0)?;
        if !matches!(
            section.meta.version,
            20 | 21 | 23 | 24 | 25 | 26 | 28 | 29 | 30
        ) {
            return Err(FormatError::UnsupportedVersion {
                tag: section.meta.tag,
                version: section.meta.version,
            });
        }
        let projection_offset = match section.meta.version {
            20 | 21 | 23 | 24 => 432,
            25 => 444,
            26 => 456,
            28 => 468,
            29 => 480,
            30 => 492,
            _ => unreachable!("model version checked above"),
        };
        let particle_offset = projection_offset - 36;
        Ok(ModelView {
            version: section.meta.version,
            vertex_flags: le_u32(bytes, 96)?,
            sequences: reference(bytes, 16)?,
            sequence_transformation_sets: reference(bytes, 68)?,
            sequence_transformation_collections: reference(bytes, 28)?,
            sequence_transformation_groups: reference(bytes, 40)?,
            bones: reference(bytes, 80)?,
            vertices: reference(bytes, 100)?,
            divisions: reference(bytes, 112)?,
            bone_lookup: reference(bytes, 124)?,
            // MODL stores ATT_ immediately after the bounding sphere and the
            // sixteen legacy unknown u32 values. This offset is stable across
            // all supported MODL v20-v30 layouts; later versions only insert
            // material families after offset 384.
            attachments: reference(bytes, 228)?,
            material_references: reference(bytes, 300)?,
            standard_materials: reference(bytes, 312)?,
            displacement_materials: reference(bytes, 324)?,
            composite_materials: reference(bytes, 336)?,
            terrain_materials: reference(bytes, 348)?,
            volume_materials: reference(bytes, 360)?,
            creep_materials: reference(bytes, 384)?,
            volume_noise_materials: (section.meta.version >= 25)
                .then(|| reference(bytes, 396))
                .transpose()?,
            splat_terrain_bake_materials: (section.meta.version >= 26)
                .then(|| reference(bytes, 408))
                .transpose()?,
            reflection_materials: (section.meta.version >= 28)
                .then(|| reference(bytes, 420))
                .transpose()?,
            lens_flare_materials: (section.meta.version >= 29)
                .then(|| reference(bytes, 432))
                .transpose()?,
            buffer_materials: (section.meta.version >= 30)
                .then(|| reference(bytes, 444))
                .transpose()?,
            lights: reference(bytes, 252)?,
            particles: reference(bytes, particle_offset)?,
            ribbons: reference(bytes, projection_offset - 12)?,
            projections: reference(bytes, projection_offset)?,
            // IREF follows the version-dependent projection block at a fixed
            // +168 byte distance. Older MODL layouts therefore place it at
            // 600/612/624/636, not at the v29 offset (648). Reading every
            // pre-v30 model at 648 turns the following bounds fields into a
            // bogus reference such as entries=1/index=0xffff and rejects valid
            // retail terrain objects.
            inverse_bind: reference(bytes, projection_offset + 168)?,
        })
    }
}

fn le_u32(bytes: &[u8], offset: usize) -> Result<u32, FormatError> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or(FormatError::Truncated)?
            .try_into()
            .unwrap(),
    ))
}

fn reference(bytes: &[u8], offset: usize) -> Result<SectionReference, FormatError> {
    Ok(SectionReference {
        entries: le_u32(bytes, offset)?,
        index: SectionIndex(le_u32(bytes, offset + 4)?),
        flags: le_u32(bytes, offset + 8)?,
    })
}

#[derive(Debug, Error)]
pub enum FormatError {
    #[error("файл формата обрезан")]
    Truncated,
    #[error("неверная сигнатура M3: {0:02x?}")]
    Magic([u8; 4]),
    #[error("переполнение смещения")]
    Overflow,
    #[error("некорректная секция {0}")]
    InvalidSection(usize),
    #[error("отсутствует секция {0}")]
    MissingSection(u32),
    #[error("некорректная ссылка на MODL")]
    InvalidModelReference,
    #[error("неподдерживаемая версия {tag:?} v{version}")]
    UnsupportedVersion { tag: [u8; 4], version: u32 },
    #[error("размер секции {0:?} не делится на количество элементов")]
    InvalidStride([u8; 4]),
    #[error("ссылка ожидает {expected} элементов, секция содержит {actual}")]
    ReferenceCount { expected: u32, actual: u32 },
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
