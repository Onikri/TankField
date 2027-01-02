use hots_game_data::Blob;
use image_dds::{ddsfile::Dds, Surface};
use std::io::Cursor;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct DecodedTexture {
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
    /// Retail-visible authored DDS mip levels 1..N, decoded to RGBA8.
    /// HotS creates material resources only down to a 4-texel minimum
    /// dimension, omitting the authored 2x/1x tail.
    pub mipmaps: Vec<Vec<u8>>,
}

/// Six-face DDS payload used by M3 Environment layers. `levels[mip][face]`
/// contains one tightly packed RGBA8 cube face. Retail Cursed Hollow binds
/// these as 128x128 TEXTURECUBE resources with six array layers.
#[derive(Debug, Clone)]
pub struct DecodedCubeTexture {
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<Vec<u8>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeBcFormat {
    Bc1,
    Bc2,
    Bc3,
    Bc4,
    Bc5,
    Bc7,
}

#[derive(Debug, Clone)]
pub struct NativeBcTexture {
    pub width: u32,
    pub height: u32,
    pub format: NativeBcFormat,
    pub mipmaps: Vec<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct TextureMetadata {
    pub width: u32,
    pub height: u32,
    pub mipmaps: u32,
    pub layers: u32,
    pub format: String,
}

/// Reads only the DDS container/surface description. Unlike `decode_rgba8`,
/// this does not decompress every mip and is therefore suitable for indexing
/// the complete installed texture corpus.
pub fn inspect_metadata(blob: &Blob) -> Result<TextureMetadata, DdsError> {
    let dds = Dds::read(&mut Cursor::new(blob.bytes()))
        .map_err(|error| DdsError::Container(error.to_string()))?;
    let surface = Surface::from_dds(&dds).map_err(|error| DdsError::Surface(error.to_string()))?;
    Ok(TextureMetadata {
        width: surface.width,
        height: surface.height,
        mipmaps: surface.mipmaps,
        layers: surface.layers,
        format: format!("{:?}", surface.image_format),
    })
}

/// Returns the authored block-compressed DDS payload without expanding it to
/// RGBA8. Callers can upload this directly when the GPU exposes BC support.
/// Unsupported/uncompressed formats return `Ok(None)` for a lossless CPU
/// decode fallback.
pub fn decode_native_bc(blob: &Blob) -> Result<Option<NativeBcTexture>, DdsError> {
    use image_dds::ImageFormat;

    let dds = Dds::read(&mut Cursor::new(blob.bytes()))
        .map_err(|error| DdsError::Container(error.to_string()))?;
    let surface = Surface::from_dds(&dds).map_err(|error| DdsError::Surface(error.to_string()))?;
    if surface.layers != 1 || surface.depth != 1 {
        return Ok(None);
    }
    let format = match surface.image_format {
        ImageFormat::BC1RgbaUnorm | ImageFormat::BC1RgbaUnormSrgb => NativeBcFormat::Bc1,
        ImageFormat::BC2RgbaUnorm | ImageFormat::BC2RgbaUnormSrgb => NativeBcFormat::Bc2,
        ImageFormat::BC3RgbaUnorm | ImageFormat::BC3RgbaUnormSrgb => NativeBcFormat::Bc3,
        ImageFormat::BC4RUnorm => NativeBcFormat::Bc4,
        ImageFormat::BC5RgUnorm => NativeBcFormat::Bc5,
        ImageFormat::BC7RgbaUnorm | ImageFormat::BC7RgbaUnormSrgb => NativeBcFormat::Bc7,
        _ => return Ok(None),
    };
    let mut mipmaps = Vec::with_capacity(surface.mipmaps as usize);
    for mip in 0..surface.mipmaps {
        let width = (surface.width >> mip).max(1);
        let height = (surface.height >> mip).max(1);
        if width < 4 || height < 4 {
            break;
        }
        let bytes = surface
            .get(0, 0, mip)
            .ok_or_else(|| DdsError::Surface(format!("DDS mip {mip} is out of bounds")))?;
        mipmaps.push(bytes.to_vec());
    }
    if mipmaps.is_empty() {
        return Ok(None);
    }
    Ok(Some(NativeBcTexture {
        width: surface.width,
        height: surface.height,
        format,
        mipmaps,
    }))
}

/// Decodes only in memory. The DDS remains an immutable CASC Blob and no
/// converted texture is persisted on disk.
pub fn decode_rgba8(blob: &Blob) -> Result<DecodedTexture, DdsError> {
    let dds = Dds::read(&mut Cursor::new(blob.bytes()))
        .map_err(|error| DdsError::Container(error.to_string()))?;
    let surface = Surface::from_dds(&dds).map_err(|error| DdsError::Surface(error.to_string()))?;
    let decoded = surface
        .decode_layers_mipmaps_rgba8(0..1, 0..1)
        .map_err(|error| DdsError::Surface(error.to_string()))?;
    // Retail HotS D3D11 resources consistently stop authored material DDS
    // mip chains when the smaller dimension reaches 4 texels. The v0.3
    // particle capture proves 1024² BC3 is created with 9 levels (down to
    // 4²) and 512² with 8 levels. Keeping the authored 2²/1² tail in WGPU
    // changes distant flipbook filtering by mixing atlas cells that retail
    // never exposes to the sampler.
    let mut mipmaps = Vec::with_capacity(surface.mipmaps.saturating_sub(1) as usize);
    for mip in 1..surface.mipmaps {
        let width = (surface.width >> mip).max(1);
        let height = (surface.height >> mip).max(1);
        if width < 4 || height < 4 {
            break;
        }
        let decoded_mip = surface
            .decode_layers_mipmaps_rgba8(0..1, mip..mip + 1)
            .map_err(|error| DdsError::Surface(error.to_string()))?;
        mipmaps.push(decoded_mip.data);
    }
    Ok(DecodedTexture {
        width: decoded.width,
        height: decoded.height,
        rgba8: decoded.data,
        mipmaps,
    })
}

/// Decodes the first six DDS array layers as a cube, preserving authored
/// mip levels down to the same 4-texel minimum observed in retail D3D11.
pub fn decode_cube_rgba8(blob: &Blob) -> Result<DecodedCubeTexture, DdsError> {
    let dds = Dds::read(&mut Cursor::new(blob.bytes()))
        .map_err(|error| DdsError::Container(error.to_string()))?;
    let surface = Surface::from_dds(&dds).map_err(|error| DdsError::Surface(error.to_string()))?;
    if surface.layers < 6 {
        return Err(DdsError::Surface(format!(
            "environment DDS has {} layer(s), expected at least 6",
            surface.layers
        )));
    }

    let mut levels = Vec::new();
    for mip in 0..surface.mipmaps {
        let width = (surface.width >> mip).max(1);
        let height = (surface.height >> mip).max(1);
        if width < 4 || height < 4 {
            break;
        }

        let mut faces = Vec::with_capacity(6);
        for layer in 0..6 {
            let decoded = surface
                .decode_layers_mipmaps_rgba8(layer..layer + 1, mip..mip + 1)
                .map_err(|error| DdsError::Surface(error.to_string()))?;
            faces.push(decoded.data);
        }
        levels.push(faces);
    }

    if levels.is_empty() {
        return Err(DdsError::Surface(
            "environment DDS has no decodable mip levels".to_owned(),
        ));
    }

    Ok(DecodedCubeTexture {
        width: surface.width,
        height: surface.height,
        levels,
    })
}

#[derive(Debug, Error)]
pub enum DdsError {
    #[error("повреждённый DDS: {0}")]
    Container(String),
    #[error("неподдерживаемая DDS поверхность: {0}")]
    Surface(String),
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
