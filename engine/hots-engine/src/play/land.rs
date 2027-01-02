//! The ground that is seen, changed while the map is open (the map editor). What the simulation goes by (t3SyncHeightMap, the ways) stays as the
//! map's file has it.
//!
//! The ground is the object at 0x37ec818 (CTerrain3HeightMap). Its corners are the field at +0x70: how many across and up, the square, and at +0x18
//! 40 bytes for each: x +4, y +8, the height +0xc, the same without the file's second height +0x10, that second one +0x14, the height as it was
//! read +0x18 (0x118a420 fills it from t3HeightMap). The game itself changes heights in 0x118a7f0, always from +0x18, and lays the ground anew with
//! 0x118e460(ground, square, the square itself, 1): the pictures of the heights 0x120e900, the ways of the corners 0x1195da0, the blocks 0x11f8c50 and
//! 0x11949a0, the cliffs' feet 0x11f9060, what lies upon it 0x1201350.
//!
//! The paint is two pictures at +0x148 of the object at +0xf0, four layers in each, the first in the highest part of a point and the upper row first
//! (0x11eaca0 fills them from t3TextureMasks); +0x120: they are of half the size.
//!
//! Which layers a cell is drawn with is in the field at +0x78, 4 bytes for each: the lowest eight bits, a bit for a layer. 0x1195050 sets them from the
//! two pictures; a layer that is not there is black. The game lays the cells anew after a change of theirs with 0x118e220(ground, square, 0x273e)
//! (0x11851e0); the bit 1 of the last number is 0x1195050 too.
use super::super::super::call;
use crate::rt::*;

unsafe fn ground() -> u64 { r64(img(0x37ec818)) }

/// `up`: how much higher than the map's file each of these corners is, row by row from below. False: there is no such ground.
pub unsafe fn raise(corner: [u32; 2], size: [u32; 2], up: &[f32]) -> bool {
    let land = ground();
    if land == 0 || r64(land + 0x70) == 0 { return false }
    let field = r64(land + 0x70);
    let ([wide, high], all) = ([r32(field), r32(field + 4)], r64(field + 0x18));
    if all == 0 || size.contains(&0) || corner[0] + size[0] > wide || corner[1] + size[1] > high || up.len() != (size[0] * size[1]) as usize { return false }
    let one = |x: u32, y: u32| all + 40 * u64::from(y * wide + x);
    let number = |at: u64| f32::from_bits(r32(at));
    let scale = number(land + 0x28);
    for (k, up) in up.iter().enumerate() {
        let at = one(corner[0] + k as u32 % size[0], corner[1] + k as u32 / size[0]);
        let height = number(at + 0x18) + up * scale;
        wr::<f32>(at + 0x10, height);
        wr::<f32>(at + 0xc, height + number(at + 0x14));
    }
    // also where the numbers were these already: after a step back in the match they are those of then, the picture is not
    let (from, to) = (one(corner[0], corner[1]), one(corner[0] + size[0] - 1, corner[1] + size[1] - 1));
    let whole = [number(from + 4), number(from + 8), number(to + 4), number(to + 8)];
    // a corner's slope is felt by the cells around it
    let around = [whole[0] - 2.0, whole[1] - 2.0, whole[2] + 2.0, whole[3] + 2.0];
    call(Target::Rva(0x118e460), &[land, around.as_ptr() as u64, around.as_ptr() as u64, 1]);
    true
}
/// All of the paint and the cells that have changed, their left, bottom, right and top: eight parts of four bits a point, the first layer in the lowest, `wide` points a row, row by row from below.
pub unsafe fn paint(wide: u32, points: &[u32], squares: &[[u32; 4]]) -> bool {
    let land = ground();
    let masks = if land == 0 { 0 } else { r64(land + 0xf0) };
    if masks == 0 || wide == 0 || points.len() as u32 % wide != 0 { return false }
    let high = points.len() as u32 / wide;
    let (width, height) = (r32(masks + 0x1ec), r32(masks + 0x1f0));
    let step = if width == wide && height == high { 1 } else if width * 2 == wide && height * 2 == high { 2 } else { return false };
    for half in 0..2u64 {
        let picture = r64(masks + 0x148 + 8 * half);
        if picture == 0 { return false }
        let holder = r64(picture + 0x68);
        // where its points are now; the row's length is at +0xc. The game keeps more behind it than it reads itself (0x40 at the least)
        let mut opened = [0u64; 32];
        let out = opened.as_mut_ptr() as u64;
        if call(Target::Address(r64(r64(holder) + 8)), &[holder, picture, 0, out, 0, 0, 0, 2]) as u32 != 0x20070000 || opened[0] == 0 { return false }
        let (to, long) = (opened[0], (opened[1] >> 32) as u32);
        // four parts of a byte each, or of four bits
        let is_fine = long >= width * 4;
        for y in 0..height {
            let row = to + u64::from((height - 1 - y) * long);
            for x in 0..width {
                let four = points[(y * step * wide + x * step) as usize] >> (16 * half) & 0xffff;
                let part = |k: u32| four >> (4 * k) & 15;
                if is_fine {
                    wr::<u32>(row + 4 * u64::from(x), (0..4).map(|k| part(k) * 0x11 << (24 - 8 * k)).sum());
                } else {
                    wr::<u16>(row + 2 * u64::from(x), (0..4).map(|k| part(k) << (12 - 4 * k)).sum::<u32>() as u16);
                }
            }
        }
        call(Target::Address(r64(r64(holder) + 0x10)), &[holder, picture, out, 0]);
    }
    let (cells, field) = (r64(land + 0x78), r64(land + 0x70));
    if cells == 0 || field == 0 { return false }
    let ([across, up], [corners, _]) = ([r32(cells), r32(cells + 4)], [r32(field), r32(field + 4)]);
    for &[left, bottom, right, top] in squares {
        let [right, top] = [right.min(across), top.min(up)];
        if left >= right || bottom >= top { continue }
        for at in (bottom..top).flat_map(|y| (left..right).map(move |x| r64(cells + 0x18) + 4 * u64::from(y * across + x))) { wr::<u32>(at, r32(at) & !0xff) }
        let place = |x: u32, y: u32| { let at = r64(field + 0x18) + 40 * u64::from(y * corners + x); [f32::from_bits(r32(at + 4)), f32::from_bits(r32(at + 8))] };
        let square = [place(left, bottom), place(right, top)];
        call(Target::Rva(0x118e220), &[land, square.as_ptr() as u64, 0x273f]);
    }
    true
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
