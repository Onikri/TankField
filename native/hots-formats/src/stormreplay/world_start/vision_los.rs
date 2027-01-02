//! The line-of-sight vision of one viewer (`0x9b1160` → `0x9ab6b0` for r ≤ 15, `0x9ac000` for r > 15), as pure
//! functions over 256 × 256 bitmaps (8 u32 per row, bit x of word x >> 5). See `docs/handover/vision-los.md`.
//!
//! The two engine functions are one algorithm at two widths: windows of W = 32 (centre bit C = 15) or W = 64
//! (C = 31) columns starting at `cx − C`, one row per `cy − r ..= cy + r`.

/// One 256 × 256 bitmap: 256 rows of 8 u32.
pub(super) type Bitmap = [u32; 0x800];

#[derive(Clone, Copy)]
struct Width {
    bits: u32,
    centre: u32,
}

impl Width {
    fn of(radius: u32) -> Self {
        if radius > 15 { Self { bits: 64, centre: 31 } } else { Self { bits: 32, centre: 15 } }
    }

    fn full(self) -> u64 {
        if self.bits == 64 { u64::MAX } else { u64::from(u32::MAX) }
    }
}

/// The circle rows of `0x26a9b00` (u32, r ≤ 15) and `0x26a8a10` (u64, r ≤ 31): row `dy` of radius `r` has the
/// columns `|dx|` with `dx² + dy² ≤ r(r + 1)` around the centre bit. Checked against every row of the 32-bit
/// table in the image (r = 0..15).
fn circle_row(width: Width, radius: u32, dy: u32) -> u64 {
    let limit = radius * (radius + 1);
    let mut row = 0u64;
    for dx in 0..=width.centre {
        if dx * dx + dy * dy <= limit {
            row |= 1 << (width.centre + dx);
            row |= 1 << (width.centre - dx);
        }
    }
    row & width.full()
}

/// `0x9b29d0` / `0x9b2a30`: W bits of the bitmap from cell `(x0, y)`, read as one bit stream (`y × 256 + x`): a
/// window that starts left of column 0 takes the end of the previous row, one past column 255 the start of the
/// next. A window outside the bitmap reads memory beyond it, which fails closed.
fn gather(bitmap: &Bitmap, width: Width, x0: i32, y: i32) -> Result<u64, String> {
    let start = y * 256 + x0;
    if start < 0 || start + width.bits as i32 > 0x10000 {
        return Err(format!("0x9b29d0: the window at [{x0}, {y}] reads past the bitmap"));
    }
    let mut out = 0u64;
    for bit in 0..width.bits as i32 {
        let at = (start + bit) as usize;
        if bitmap[at >> 5] >> (at & 31) & 1 != 0 {
            out |= 1 << bit;
        }
    }
    Ok(out)
}

/// Fills every bit below the highest set bit (`v | v >> 1 | v >> 2 | …`).
fn smear_down(value: u64) -> u64 {
    if value == 0 { 0 } else { u64::MAX >> value.leading_zeros() }
}

/// `0x9ad560` / `0x9ad660`: clears the 8-connected set bits around `(bit, row)` in `rows` (W rows), in the
/// engine's visiting order (which does not change the result).
fn flood_clear(rows: &mut [u64], width: Width, bit: u32, row: u32) {
    let mut stack = vec![(bit, row)];
    while let Some((bit, row)) = stack.pop() {
        if bit >= width.bits || row >= width.bits || rows[row as usize] >> bit & 1 == 0 {
            continue;
        }
        rows[row as usize] &= !(1 << bit);
        for (db, dr) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] {
            stack.push(((bit as i32 + db) as u32, (row as i32 + dr) as u32));
        }
    }
}

/// The inputs of one viewer.
pub(super) struct Viewer<'a> {
    pub cell: [i32; 2],
    /// `min(sight >> 12, 31)`.
    pub radius: u32,
    /// `(+0x20030[cell] + ((height × 4) >> 12) + 2) >> 2` in u8 arithmetic.
    pub level: u8,
    /// The slot's level bases (`0x9b1dc0`, 4th argument): blockers per level.
    pub blockers: &'a [Bitmap; 8],
    /// Set A (`+0x400d0`): cells not above each level.
    pub open: &'a [Bitmap; 8],
    /// The shrub bitmap (`+0x30030`) when the viewer stands in a shrub (`0x9b0e60`).
    pub shrub: Option<&'a Bitmap>,
}

/// `0x9ab6b0` / `0x9ac000` up to the write: the first map row and the visible windows (`x0 = cx − C`) of the rows
/// inside the map.
pub(super) fn visible_rows(viewer: &Viewer<'_>) -> Result<(i32, i32, Vec<u64>), String> {
    let width = Width::of(viewer.radius);
    let r = viewer.radius as usize;
    let [cx, cy] = viewer.cell;
    let x0 = cx - width.centre as i32;
    let top = cy - r as i32;
    let full = width.full();
    let mut rows = vec![0u64; 2 * r + 1];
    let first = top.max(0);
    let last = (top + 2 * r as i32 + 1).min(0x100);
    if viewer.level >= 8 {
        for k in 0..=r {
            let row = circle_row(width, viewer.radius, k as u32);
            rows[r + k] = row;
            rows[r - k] = row;
        }
    } else {
        let level = viewer.level as usize;
        let mut open = vec![0u64; width.bits as usize];
        for y in first..last {
            let i = (y - top) as usize;
            rows[i] = gather(&viewer.blockers[level], width, x0, y)?;
            open[i] = gather(&viewer.open[level], width, x0, y)?;
        }
        if let Some(shrub) = viewer.shrub {
            // The viewer's own shrub (the component of its cell, centre bit set) neither blocks nor hides.
            let mut cells = vec![0u64; width.bits as usize];
            for y in first..last {
                cells[(y - top) as usize] = gather(shrub, width, x0, y)?;
            }
            cells[r] |= 1 << width.centre;
            let mut rest = cells.clone();
            flood_clear(&mut rest, width, width.centre, r as u32);
            for i in 0..rows.len() {
                let own = cells[i] ^ rest[i];
                rows[i] &= !own;
                open[i] |= own;
            }
        }
        shadow(&mut rows, width, viewer.radius);
        for y in first..last {
            let i = (y - top) as usize;
            rows[i] &= open[i];
        }
    }
    let _ = full;
    Ok((x0, first, rows[(first - top) as usize..(last - top) as usize].to_vec()))
}

/// The bit-parallel shadow pass (`0x9ab6b0` lines 137–204): the blockers of the rows become the visible cells,
/// row by row outwards from the centre, masked by the circle.
fn shadow(rows: &mut [u64], width: Width, radius: u32) {
    let c = width.centre;
    let full = width.full();
    let r = radius as usize;
    let below = (1u64 << c) - 1; // columns left of the centre
    let to_centre = (1u64 << (c + 1)) - 1; // columns up to the centre
    let from_centre = full & !below; // the centre and right of it
    let shifted = |b: u64| ((b >> 1) & below) | ((b & from_centre) << 1 & full);
    let centre = rows[r];
    let right = centre & full & !to_centre;
    let right = (right.wrapping_neg() | right) & full;
    let left = smear_down(centre & below);
    let blocked = left | right;
    rows[r] = !((left >> 1) | (right << 1 & full)) & circle_row(width, radius, 0) & full;
    let mut state = [blocked, blocked];
    for k in 1..=r {
        let circle = circle_row(width, radius, k as u32);
        for (side, index) in [(0, r + k), (1, r - k)] {
            let b = rows[index];
            let p = state[side];
            let m = b | p;
            let low_mask = to_centre >> k;
            let high_mask = (full << (c as usize + k)) & full;
            let low = low_mask & m;
            let high = high_mask & m;
            let mid_right = (high_mask ^ from_centre) & p;
            let mid_left = (low_mask ^ to_centre) & p;
            let spread_right = (high.wrapping_neg() | high | mid_right) & full;
            let spread_left = (smear_down(low) | mid_left) >> 1;
            let hidden = ((p & shifted(b)) | (spread_right << 1 & full) | spread_left | mid_left | mid_right) & full;
            state[side] = hidden | b;
            rows[index] = !hidden & circle & full;
        }
    }
}

/// The write at the end of `0x9ab6b0` / `0x9ac000`: OR the windows into a slot bitmap, columns outside 0..256
/// dropped. The 64-bit write at `x0 = 224` (`cx = 255`) also spills into the next row; that fails closed.
pub(super) fn write_rows(slot: &mut Bitmap, radius: u32, x0: i32, first: i32, rows: &[u64]) -> Result<(), String> {
    let width = Width::of(radius);
    if width.bits == 64 && x0 == 224 {
        return Err("0x9ac000: a viewer in column 255 spills into the next row".into());
    }
    for (i, &row) in rows.iter().enumerate() {
        let y = first + i as i32;
        for bit in 0..width.bits as i32 {
            let x = x0 + bit;
            if row >> bit & 1 != 0 && (0..0x100).contains(&x) {
                slot[(y as usize) << 3 | (x as usize) >> 5] |= 1 << (x & 31);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_rows_match_the_image_table_shape() {
        let w = Width::of(3);
        assert_eq!(circle_row(w, 1, 0), 0b111 << 14);
        assert_eq!(circle_row(w, 3, 0), 0b1111111 << 12);
        assert_eq!(circle_row(w, 3, 2), 0b11111 << 13);
        assert_eq!(circle_row(w, 3, 3), 0b111 << 14);
        assert_eq!(circle_row(Width::of(15), 15, 0), 0x7fff_ffff);
    }

    #[test]
    fn open_ground_sees_the_circle() {
        let blockers = [[0u32; 0x800]; 8];
        let open = [[u32::MAX; 0x800]; 8];
        let viewer = Viewer { cell: [100, 100], radius: 3, level: 0, blockers: &blockers, open: &open, shrub: None };
        let (x0, first, rows) = visible_rows(&viewer).unwrap();
        assert_eq!((x0, first, rows.len()), (85, 97, 7));
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(*row, circle_row(Width::of(3), 3, (i as i32 - 3).unsigned_abs()));
        }
    }

    #[test]
    fn a_wall_hides_what_is_behind_it() {
        let mut blockers = [[0u32; 0x800]; 8];
        // A blocker two cells right of the viewer on its own row.
        let (x, y) = (102usize, 100usize);
        blockers[0][y << 3 | x >> 5] |= 1 << (x & 31);
        let open = [[u32::MAX; 0x800]; 8];
        let viewer = Viewer { cell: [100, 100], radius: 4, level: 0, blockers: &blockers, open: &open, shrub: None };
        let (x0, first, rows) = visible_rows(&viewer).unwrap();
        let centre = &rows[(100 - first) as usize];
        let col = |x: i32| centre >> (x - x0) & 1;
        assert_eq!((col(101), col(102), col(103), col(104)), (1, 1, 0, 0));
        assert_eq!(col(99), 1);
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
