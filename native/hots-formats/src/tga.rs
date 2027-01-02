//! TGA images of a StormMap. The game's maps hold only one kind: uncompressed
//! 32-bit BGRA (image type 2).

use crate::dds::DecodedTexture;
use hots_game_data::Blob;
use thiserror::Error;

const HEADER: usize = 18;
const TRUE_COLOR: u8 = 2;
/// Image descriptor bits: rows from the right, rows from the top.
const RIGHT_TO_LEFT: u8 = 0x10;
const TOP_TO_BOTTOM: u8 = 0x20;

#[derive(Debug, Error)]
pub enum TgaError {
    #[error("обрезанный TGA: {0} байт")]
    Truncated(usize),
    #[error("неподдерживаемый TGA: тип {image_type}, {bits} бит, дескриптор {descriptor:#04x}")]
    Unsupported { image_type: u8, bits: u8, descriptor: u8 },
}

/// The image as RGBA8, first row on top.
pub fn decode_tga(blob: &Blob) -> Result<DecodedTexture, TgaError> {
    let bytes = blob.bytes();
    let header = bytes.get(..HEADER).ok_or(TgaError::Truncated(bytes.len()))?;
    let (id_length, color_map, image_type) = (header[0], header[1], header[2]);
    let (bits, descriptor) = (header[16], header[17]);
    let width = u32::from(u16::from_le_bytes([header[12], header[13]]));
    let height = u32::from(u16::from_le_bytes([header[14], header[15]]));
    if color_map != 0
        || image_type != TRUE_COLOR
        || bits != 32
        || descriptor & RIGHT_TO_LEFT != 0
        || width == 0
        || height == 0
    {
        return Err(TgaError::Unsupported { image_type, bits, descriptor });
    }
    let start = HEADER + usize::from(id_length);
    let row = width as usize * 4;
    let pixels = bytes
        .get(start..start + row * height as usize)
        .ok_or(TgaError::Truncated(bytes.len()))?;
    let mut rgba8 = Vec::with_capacity(pixels.len());
    let mut push = |line: &[u8]| {
        for bgra in line.chunks_exact(4) {
            rgba8.extend_from_slice(&[bgra[2], bgra[1], bgra[0], bgra[3]]);
        }
    };
    if descriptor & TOP_TO_BOTTOM != 0 {
        pixels.chunks_exact(row).for_each(&mut push);
    } else {
        pixels.chunks_exact(row).rev().for_each(&mut push);
    }
    Ok(DecodedTexture { width, height, rgba8, mipmaps: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(descriptor: u8) -> Vec<u8> {
        let mut bytes = vec![0; HEADER];
        bytes[2] = TRUE_COLOR;
        bytes[12] = 1;
        bytes[14] = 2;
        bytes[16] = 32;
        bytes[17] = descriptor;
        bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        bytes
    }

    #[test]
    fn channels_and_row_order() {
        let top_first = decode_tga(&Blob::from_vec(image(0x28))).unwrap();
        assert_eq!((top_first.width, top_first.height), (1, 2));
        assert_eq!(top_first.rgba8, [3, 2, 1, 4, 7, 6, 5, 8]);
        let bottom_first = decode_tga(&Blob::from_vec(image(0x08))).unwrap();
        assert_eq!(bottom_first.rgba8, [7, 6, 5, 8, 3, 2, 1, 4]);
    }

    #[test]
    fn other_files_are_refused() {
        let mut short = image(0x28);
        short.pop();
        assert!(matches!(decode_tga(&Blob::from_vec(short)), Err(TgaError::Truncated(_))));
        let mut packed = image(0x28);
        packed[2] = 10;
        assert!(matches!(decode_tga(&Blob::from_vec(packed)), Err(TgaError::Unsupported { .. })));
        assert!(decode_tga(&Blob::from_vec(Vec::new())).is_err());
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
