//! A picture of one's own as a texture of the ground: the files of the map that go with it, in the form the game's own ones have (all 159 are 1024 by
//! 1024, DXT5 with 11 levels): the colours and in the fourth part how much it shines; beside it the slopes, across in the fourth part and up in the
//! second, with the height for the soft mixing of textures in the first.
use crate::mpq_write::Member;

pub const SIDE: usize = 1024;
/// The names in the map's list of textures begin so.
pub const PREFIX: &str = "TankFieldOwn";
const LEVELS: u32 = SIDE.ilog2() + 1;

/// Its file in the game's data, by the name in the map's list.
pub fn picture_of(name: &str) -> String {
    format!("Assets\\Textures\\{name}.dds")
}
/// `pixels`: SIDE rows from above.
pub fn members(name: &str, pixels: &[[u8; 3]]) -> Result<Vec<Member>, String> {
    if pixels.len() != SIDE * SIDE {
        return Err(format!("картинка земли не {SIDE} на {SIDE}"));
    }
    let member = |ending: &str, bytes: Vec<u8>| Member { name: format!("Base.StormAssets\\Assets\\Textures\\{name}{ending}.dds"), bytes };
    // it does not shine, and it is flat: a picture has no slopes to tell of
    let colors = pixels.iter().map(|[r, g, b]| [*r, *g, *b, 0]).collect();
    Ok(vec![member("", dxt5(colors)), member("normal", dxt5(vec![[128, 127, 0, 127]; SIDE * SIDE]))])
}

fn dxt5(mut level: Vec<[u8; 4]>) -> Vec<u8> {
    let mut out = head();
    let mut side = SIDE;
    loop {
        for y in (0..side).step_by(4) {
            for x in (0..side).step_by(4) {
                let one: [[u8; 4]; 16] = std::array::from_fn(|k| level[(y + k / 4).min(side - 1) * side + (x + k % 4).min(side - 1)]);
                out.extend(fourth(&one));
                out.extend(colors(&one));
            }
        }
        if side == 1 {
            return out;
        }
        side /= 2;
        level = (0..side * side)
            .map(|k| {
                let (x, y) = (k % side * 2, k / side * 2);
                let four = [level[y * side * 2 + x], level[y * side * 2 + x + 1], level[(y + 1) * side * 2 + x], level[(y + 1) * side * 2 + x + 1]];
                std::array::from_fn(|c| ((four.iter().map(|one| u32::from(one[c])).sum::<u32>() + 2) / 4) as u8)
            })
            .collect();
    }
}
fn head() -> Vec<u8> {
    let side = SIDE as u32;
    let mut words = [0u32; 32];
    words[0] = u32::from_le_bytes(*b"DDS ");
    // caps, height, width, format, levels, size of the first
    words[1..8].copy_from_slice(&[124, 0x1 | 0x2 | 0x4 | 0x1000 | 0x2_0000 | 0x8_0000, side, side, side * side, 0, LEVELS]);
    words[19..22].copy_from_slice(&[32, 0x4, u32::from_le_bytes(*b"DXT5")]);
    words[27] = 0x1000 | 0x8 | 0x40_0000;
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}
/// Eight steps from the greatest to the least.
fn fourth(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let (most, least) = block.iter().fold((0u8, 255u8), |(most, least), one| (most.max(one[3]), least.min(one[3])));
    let mut out = [most, least, 0, 0, 0, 0, 0, 0];
    if most > least {
        let wide = u32::from(most - least);
        let mut bits = 0u64;
        for (k, one) in block.iter().enumerate() {
            let step = (u32::from(most - one[3]) * 7 + wide / 2) / wide;
            bits |= match step { 0 => 0, 7 => 1, step => u64::from(step) + 1 } << (3 * k);
        }
        out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    }
    out
}
/// Four steps along the line the block's colours lie nearest to.
fn colors(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let color = |one: &[u8; 4]| [0, 1, 2].map(|c| f32::from(one[c]));
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mean = [0, 1, 2].map(|c| block.iter().map(|one| f32::from(one[c])).sum::<f32>() / 16.0);
    let off = |one: &[u8; 4]| { let color = color(one); [0, 1, 2].map(|c| color[c] - mean[c]) };
    let mut way = [1.0f32; 3];
    for _ in 0..6 {
        let next = block.iter().map(off).fold([0.0; 3], |sum, off| { let by = dot(off, way); [0, 1, 2].map(|c| sum[c] + off[c] * by) });
        let long = dot(next, next).sqrt();
        if long < 1e-3 {
            break;
        }
        way = next.map(|x| x / long);
    }
    let long = dot(way, way).sqrt();
    let way = way.map(|x| x / long);
    let (least, most) = block.iter().map(|one| dot(off(one), way)).fold((0.0f32, 0.0f32), |(least, most), at| (least.min(at), most.max(at)));
    let end = |at: f32| {
        let [r, g, b] = [0, 1, 2].map(|c| (mean[c] + way[c] * at).clamp(0.0, 255.0));
        ((r * 31.0 / 255.0).round() as u16) << 11 | ((g * 63.0 / 255.0).round() as u16) << 5 | (b * 31.0 / 255.0).round() as u16
    };
    let (a, b) = (end(most).max(end(least)), end(most).min(end(least)));
    let mut out = [0; 8];
    out[..2].copy_from_slice(&a.to_le_bytes());
    out[2..4].copy_from_slice(&b.to_le_bytes());
    if a > b {
        let open = |x: u16| [u32::from(x >> 11) * 255 / 31, u32::from(x >> 5 & 63) * 255 / 63, u32::from(x & 31) * 255 / 31];
        let (a, b) = (open(a), open(b));
        let steps = [a, b, [0, 1, 2].map(|c| (2 * a[c] + b[c]) / 3), [0, 1, 2].map(|c| (a[c] + 2 * b[c]) / 3)];
        let mut bits = 0u32;
        for (k, one) in block.iter().enumerate() {
            let far = |step: &[u32; 3]| (0..3).map(|c| (step[c] as i32 - i32::from(one[c])).pow(2)).sum::<i32>();
            bits |= ((0..4).min_by_key(|n| far(&steps[*n])).unwrap_or(0) as u32) << (2 * k);
        }
        out[4..].copy_from_slice(&bits.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn our_own_reader_sees_the_same_picture() {
        let pixels: Vec<[u8; 3]> = (0..SIDE * SIDE).map(|k| [(k % SIDE / 5) as u8, (k / SIDE / 6) as u8, if k / 64 % 2 == 0 { 40 } else { 200 }]).collect();
        let all = members("TankFieldOwn1", &pixels).unwrap();
        assert_eq!(all[0].name, "Base.StormAssets\\Assets\\Textures\\TankFieldOwn1.dds");
        // as long as the game's own ones
        assert_eq!((all[0].bytes.len(), all[1].bytes.len()), (1_398_256, 1_398_256));
        let read = crate::dds::decode_rgba8(&hots_game_data::Blob::from_vec(all[0].bytes.clone())).unwrap();
        let far = pixels.iter().zip(read.rgba8.chunks_exact(4)).map(|(a, b)| (0..3).map(|c| i64::from(a[c].abs_diff(b[c]))).max().unwrap()).sum::<i64>();
        assert!(far < 6 * pixels.len() as i64, "{}", far as f64 / pixels.len() as f64);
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
