//! Retail `mods/core.stormmod/base.stormdata/shadercache_dx11.bin` (Base98785).
//!
//! Layout (all proven against the installed file and the running game):
//! - 8 bytes that differ between game builds (98785 `0x6b075bcc, 0`, 98858
//!   `0x6b135bbf, 0`). The game reads them and never looks at them
//!   (`CDDShadercache::Initialize`, `0x11b7c20`), so they identify nothing;
//! - at 8 the group table: `u32 offset, u32 size` for each of the four quality
//!   groups. The game seeks to the group of its quality (`0x11baa40`) and tells
//!   a valid cache by the tags of the chunks alone;
//! - a group is `u32 blob-table offset, u32 blob-region size` followed by
//!   tagged chunks;
//! - chunks (tag, u32 count): `BSDD` modules (count x 32 B), `CVDD`
//!   (count x 32 B), `CPDD` graphs (count x 32 B: u64 TSDD offset, u64 list A,
//!   u64 list B, u16 A count, u16 B count, u32 graph hash), then byte-sized
//!   `BPDD` parameters (40 B records), `VDDD`, `TSDD` strings, `APDD` lists,
//!   `BBDD` binding records, and finally the blob table `BSDD`
//!   `{u32 vertex count, u32 pixel count, u32 offsets[]}` (relative to the
//!   table + 12); each blob is `u32 zsize, zlib(DXBC)`.
//! - list A element (16 B): `u64 BBDD offset, u16 record count, u16 constant
//!   buffer bytes, u16 texture count, u16 pixel shader index` (blob =
//!   vertex count + index). BBDD record (16 B): `u16 parameter, u16 sub,
//!   u16 root, u16 cb offset (or texture slot), u32 size (1 = texture), u32
//!   instance CRC`.
//! - list B element (8 B): `u32 root, u32 parameter CRC` per RailTex.

use super::{u32_at, u64_at, ImportError};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingRecord {
    pub parameter: u16,
    pub sub: u16,
    pub root: u16,
    /// Constant buffer byte offset, or texture/sampler slot when `size == 1`.
    pub offset: u16,
    pub size: u32,
    pub instance_crc: u32,
}

#[derive(Debug, Clone)]
pub struct Permutation {
    pub records: Vec<BindingRecord>,
    pub constant_bytes: u16,
    pub texture_count: u16,
    pub pixel_shader: u16,
}

#[derive(Debug, Clone)]
pub struct GraphEntry {
    pub hash: u32,
    pub wiring: Box<str>,
    pub permutations: Vec<Permutation>,
    /// `(root, parameter CRC)` per bound texture.
    pub textures: Vec<(u32, u32)>,
}

pub struct ShaderGroup {
    pub graphs: HashMap<u32, GraphEntry>,
    pub vertex_count: u32,
    pub pixel_count: u32,
    blob_offsets: Vec<usize>,
}

pub struct ShaderCache {
    bytes: Vec<u8>,
    pub groups: Vec<ShaderGroup>,
    modules: HashMap<u32, ModuleInfo>,
}

/// BSDD module with its BPDD parameters in binding order.
#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub name: String,
    pub params: Vec<ParamInfo>,
}

#[derive(Debug, Clone)]
pub struct ParamInfo {
    pub name: String,
    pub crc: u32,
    /// BPDD type (0 float, 2 float3, 3 float4, 17 texture, 24 colour,
    /// 26 UV transform, 28 UV selection, ...).
    pub ty: u16,
}

fn chunk(bytes: &[u8], at: usize, tag: &[u8; 4], stride: usize) -> Result<(usize, usize, usize), ImportError> {
    if bytes.get(at..at + 4) != Some(&tag[..]) {
        return Err(ImportError::Invalid("unexpected shader cache chunk"));
    }
    let count = u32_at(bytes, at + 4)? as usize;
    let start = at + 8;
    let end = count
        .checked_mul(stride)
        .and_then(|size| start.checked_add(size))
        .ok_or(ImportError::Overflow)?;
    if end > bytes.len() {
        return Err(ImportError::Truncated);
    }
    Ok((start, count, end))
}

fn u16_le(bytes: &[u8], at: usize) -> Result<u16, ImportError> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(ImportError::Truncated)
}

/// Offset of the first chunk of every quality group: past the group's own
/// `u32 absolute blob-table offset, u32 blob-region size`.
pub(crate) fn group_chunks(bytes: &[u8]) -> Result<[usize; 4], ImportError> {
    let mut chunks = [0; 4];
    for (group, at) in chunks.iter_mut().enumerate() {
        let start = u32_at(bytes, 8 + group * 8)? as usize;
        let size = u32_at(bytes, 12 + group * 8)? as usize;
        if start.checked_add(size).ok_or(ImportError::Overflow)? > bytes.len() {
            return Err(ImportError::Truncated);
        }
        *at = start + 8;
    }
    Ok(chunks)
}

impl ShaderCache {
    pub fn parse(bytes: Vec<u8>) -> Result<Self, ImportError> {
        let chunks = group_chunks(&bytes)?;
        let modules = Self::parse_modules(&bytes, chunks[0])?;
        let groups = chunks
            .iter()
            .map(|&at| Self::parse_group(&bytes, at, u32_at(&bytes, at - 8)? as usize))
            .collect::<Result<Vec<_>, ImportError>>()?;
        Ok(Self {
            bytes,
            groups,
            modules,
        })
    }

    fn parse_group(bytes: &[u8], at: usize, table_at: usize) -> Result<ShaderGroup, ImportError> {
        let (_, _, next) = chunk(bytes, at, b"BSDD", 32)?;
        let (_, _, next) = chunk(bytes, next, b"CVDD", 32)?;
        let (graphs_start, graph_count, next) = chunk(bytes, next, b"CPDD", 32)?;
        let (_, _, next) = chunk(bytes, next, b"BPDD", 1)?;
        let (_, _, next) = chunk(bytes, next, b"VDDD", 1)?;
        let (strings, _, next) = chunk(bytes, next, b"TSDD", 1)?;
        let (lists, _, next) = chunk(bytes, next, b"APDD", 1)?;
        let (bindings, _, next) = chunk(bytes, next, b"BBDD", 1)?;
        let next = table_at.max(next);
        if bytes.get(next..next + 4) != Some(b"BSDD") {
            return Err(ImportError::Invalid("missing shader blob table"));
        }
        let vertex_count = u32_at(bytes, next + 4)?;
        let pixel_count = u32_at(bytes, next + 8)?;
        let table = next + 12;
        let blob_offsets = (0..(vertex_count + pixel_count) as usize)
            .map(|index| Ok(table + u32_at(bytes, table + index * 4)? as usize))
            .collect::<Result<Vec<_>, ImportError>>()?;
        let mut graphs = HashMap::new();
        for index in 0..graph_count {
            let record = graphs_start + index * 32;
            let string = strings + u64_at(bytes, record)? as usize;
            let list_a = lists + u64_at(bytes, record + 8)? as usize;
            let list_b = lists + u64_at(bytes, record + 16)? as usize;
            let count_a = u16_le(bytes, record + 24)? as usize;
            let count_b = u16_le(bytes, record + 26)? as usize;
            let hash = u32_at(bytes, record + 28)?;
            let tail = bytes.get(string..).ok_or(ImportError::Truncated)?;
            let end = tail.iter().position(|b| *b == 0).unwrap_or(tail.len());
            let wiring = String::from_utf8_lossy(&tail[..end]).into();
            let mut permutations = Vec::with_capacity(count_a);
            for element in 0..count_a {
                let at = list_a + element * 16;
                let records_at = bindings + u64_at(bytes, at)? as usize;
                // Pixel shader 0xffff = empty permutation slot: its binding
                // fields are not valid, keep it record-less.
                let record_count = if u16_le(bytes, at + 14)? == u16::MAX {
                    0
                } else {
                    u16_le(bytes, at + 8)? as usize
                };
                let mut records = Vec::with_capacity(record_count);
                for r in 0..record_count {
                    let p = records_at + r * 16;
                    records.push(BindingRecord {
                        parameter: u16_le(bytes, p)?,
                        sub: u16_le(bytes, p + 2)?,
                        root: u16_le(bytes, p + 4)?,
                        offset: u16_le(bytes, p + 6)?,
                        size: u32_at(bytes, p + 8)?,
                        instance_crc: u32_at(bytes, p + 12)?,
                    });
                }
                permutations.push(Permutation {
                    records,
                    constant_bytes: u16_le(bytes, at + 10)?,
                    texture_count: u16_le(bytes, at + 12)?,
                    pixel_shader: u16_le(bytes, at + 14)?,
                });
            }
            let textures = (0..count_b)
                .map(|t| Ok((u32_at(bytes, list_b + t * 8)?, u32_at(bytes, list_b + t * 8 + 4)?)))
                .collect::<Result<Vec<_>, ImportError>>()?;
            graphs.insert(
                hash,
                GraphEntry {
                    hash,
                    wiring,
                    permutations,
                    textures,
                },
            );
        }
        Ok(ShaderGroup {
            graphs,
            vertex_count,
            pixel_count,
            blob_offsets,
        })
    }

    pub fn module(&self, crc: u32) -> Option<&ModuleInfo> {
        self.modules.get(&crc)
    }

    pub fn module_by_name(&self, name: &str) -> Option<(u32, &ModuleInfo)> {
        self.modules
            .iter()
            .find(|(_, module)| module.name == name)
            .map(|(crc, module)| (*crc, module))
    }

    fn parse_modules(bytes: &[u8], at: usize) -> Result<HashMap<u32, ModuleInfo>, ImportError> {
        let (modules_start, module_count, next) = chunk(bytes, at, b"BSDD", 32)?;
        let (_, _, next) = chunk(bytes, next, b"CVDD", 32)?;
        let (_, _, next) = chunk(bytes, next, b"CPDD", 32)?;
        let (params, _, next) = chunk(bytes, next, b"BPDD", 1)?;
        let (_, _, next) = chunk(bytes, next, b"VDDD", 1)?;
        let (strings, _, _) = chunk(bytes, next, b"TSDD", 1)?;
        let string = |offset: u64| -> String {
            let at = strings + offset as usize;
            let tail = bytes.get(at..).unwrap_or(&[]);
            let end = tail.iter().position(|b| *b == 0).unwrap_or(tail.len());
            String::from_utf8_lossy(&tail[..end]).into_owned()
        };
        let mut modules = HashMap::new();
        for index in 0..module_count {
            let record = modules_start + index * 32;
            let name = string(u64_at(bytes, record)?);
            let crc = u32_at(bytes, record + 8)?;
            let count = u16_le(bytes, record + 12)? as usize;
            let first = params + u32_at(bytes, record + 16)? as usize;
            let mut list = Vec::with_capacity(count);
            for p in 0..count {
                let at = first + p * 40;
                list.push(ParamInfo {
                    name: string(u64_at(bytes, at)?),
                    crc: u32_at(bytes, at + 24)?,
                    ty: u16_le(bytes, at + 32)?,
                });
            }
            modules.insert(crc, ModuleInfo { name, params: list });
        }
        Ok(modules)
    }

    /// Raw DXBC of a blob (vertex shaders first, then pixel shaders).
    pub fn blob(&self, group: usize, index: usize) -> Result<Vec<u8>, ImportError> {
        let group = self.groups.get(group).ok_or(ImportError::Invalid("shader group"))?;
        let offset = *group.blob_offsets.get(index).ok_or(ImportError::Invalid("shader blob index"))?;
        let size = u32_at(&self.bytes, offset)? as usize;
        let data = self.bytes.get(offset + 4..offset + 4 + size).ok_or(ImportError::Truncated)?;
        inflate_zlib(data)
    }

    pub fn pixel_shader(&self, group: usize, pixel_index: usize) -> Result<Vec<u8>, ImportError> {
        let vertex_count = self.groups.get(group).ok_or(ImportError::Invalid("shader group"))?.vertex_count;
        self.blob(group, vertex_count as usize + pixel_index)
    }
}

/// Inflate a zlib stream that may lack its Adler-32 trailer (the cache stores
/// exactly `zsize` bytes; the reference zlib only accepts it incrementally).
fn inflate_zlib(data: &[u8]) -> Result<Vec<u8>, ImportError> {
    use miniz_oxide::inflate::core::{decompress, inflate_flags, DecompressorOxide};
    use miniz_oxide::inflate::TINFLStatus;
    let mut decompressor = DecompressorOxide::new();
    let mut out = vec![0_u8; data.len().max(64) * 4];
    let mut in_pos = 0;
    let mut out_pos = 0;
    loop {
        let flags = inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER
            | inflate_flags::TINFL_FLAG_IGNORE_ADLER32
            | inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
        let (status, read, written) = decompress(&mut decompressor, &data[in_pos..], &mut out, out_pos, flags);
        in_pos += read;
        out_pos += written;
        match status {
            TINFLStatus::Done => break,
            TINFLStatus::HasMoreOutput => {
                let len = out.len();
                out.resize(len * 2, 0);
            }
            // The stored stream ends without its final block marker: all
            // input consumed with output produced is a complete DXBC.
            TINFLStatus::NeedsMoreInput | TINFLStatus::FailedCannotMakeProgress
                if in_pos >= data.len() && out_pos > 0 =>
            {
                break
            }
            other => {
                if std::env::var_os("SHADER_CACHE_DEBUG").is_some() {
                    eprintln!("inflate {other:?} in={in_pos}/{} out={out_pos} head={:02x?}", data.len(), &data[..data.len().min(8)]);
                }
                return Err(ImportError::Invalid("shader blob inflate failed"));
            }
        }
    }
    out.truncate(out_pos);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rail_material::RailShaderIndex;

    const WIRING: &[u8] = b"MaterialSimpleRailFloat[A]MaterialFinalize\0";

    /// Cache with one graph (hash `100 + group`) in every group. `gap` bytes
    /// lie in front of each group: only the group table tells where it starts.
    fn cache(signature: u32, gap: usize) -> Vec<u8> {
        let mut bytes = signature.to_le_bytes().to_vec();
        bytes.resize(0x28, 0);
        for group in 0..4 {
            bytes.resize(bytes.len() + gap, 0xee);
            let start = bytes.len();
            let mut chunks = Vec::new();
            let mut chunk = |tag: &[u8; 4], count: usize, data: &[u8]| {
                chunks.extend_from_slice(tag);
                chunks.extend_from_slice(&(count as u32).to_le_bytes());
                chunks.extend_from_slice(data);
            };
            let mut graph = [0; 32];
            graph[28..].copy_from_slice(&(100 + group as u32).to_le_bytes());
            chunk(b"BSDD", 0, &[]);
            chunk(b"CVDD", 0, &[]);
            chunk(b"CPDD", 1, &graph);
            chunk(b"BPDD", 0, &[]);
            chunk(b"VDDD", 0, &[]);
            chunk(b"TSDD", WIRING.len(), WIRING);
            chunk(b"APDD", 0, &[]);
            chunk(b"BBDD", 0, &[]);
            let blobs = start + 8 + chunks.len();
            bytes.extend_from_slice(&(blobs as u32).to_le_bytes());
            bytes.extend_from_slice(&12_u32.to_le_bytes());
            bytes.extend_from_slice(&chunks);
            bytes.extend_from_slice(b"BSDD");
            bytes.resize(bytes.len() + 8, 0);
            let size = (bytes.len() - start) as u32;
            bytes[8 + group * 8..12 + group * 8].copy_from_slice(&(start as u32).to_le_bytes());
            bytes[12 + group * 8..16 + group * 8].copy_from_slice(&size.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn every_build_of_the_cache_is_read() {
        // 98785, 98858, and a build that does not exist yet.
        for signature in [0x6b07_5bcc, 0x6b13_5bbf, 0] {
            let bytes = cache(signature, 0);
            assert_eq!(RailShaderIndex::parse(&bytes).unwrap().len(), 1);
            assert_eq!(ShaderCache::parse(bytes).unwrap().groups.len(), 4);
        }
    }

    #[test]
    fn groups_are_found_by_the_group_table() {
        let bytes = cache(0, 5);
        assert_eq!(RailShaderIndex::parse(&bytes).unwrap().len(), 1);
        let cache = ShaderCache::parse(bytes).unwrap();
        for (group, hash) in cache.groups.iter().zip(100..) {
            assert_eq!(group.graphs.keys().copied().collect::<Vec<_>>(), [hash]);
        }
    }

    #[test]
    fn other_files_and_cut_caches_are_rejected() {
        assert!(ShaderCache::parse(vec![0; 64]).is_err());
        assert!(RailShaderIndex::parse(&[0; 64]).is_err());
        let mut bytes = cache(0x6b13_5bbf, 0);
        bytes.pop();
        assert!(RailShaderIndex::parse(&bytes).is_err());
        assert!(ShaderCache::parse(bytes).is_err());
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
