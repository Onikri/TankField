//! Offset point calculation `0x980a50` (Base98785): rotates a 3D fixed-point offset by the facing from
//! `from` to `to` (or `fallback_angle` when `from == to`), adjusts `z` by the terrain height difference via
//! `0x7e46b0`, and clamps `x`/`y` to the map bounds `[0, map_size - 1]`.

use crate::engine_math::{atan2, sin_binary, sqrt, SinTable};

/// Terrain vertex height grid (`[0x34f0590] + 0x40828`, `0x7e46b0`).
///
/// Each vertex height is stored as a signed `i16` in `1/256` cell units (`<< 4` yields 20.12 fixed).
/// `width` and `height` are vertex counts (`x1 - x0` and `y1 - y0`), and `stride` is the row stride
/// in vertices (`0x101` in the engine).
#[derive(Clone, Copy, Debug)]
pub struct TerrainHeightGrid<'a> {
    pub heights: &'a [i16],
    pub stride: usize,
    pub width: i32,
    pub height: i32,
}

/// Bilinear terrain height at `point` (`[x, y]` in 20.12 fixed) from `0x7e46b0`.
pub fn terrain_height(grid: &TerrainHeightGrid<'_>, point: [i32; 2]) -> Result<i32, String> {
    if grid.width < 2 || grid.height < 2 {
        return Err(format!(
            "0x7e46b0 terrain height: invalid vertex grid size {}x{} (needs >= 2x2)",
            grid.width, grid.height
        ));
    }
    let max_cx = grid.width - 2;
    let max_cy = grid.height - 2;
    let w = grid.width as usize;
    let h = grid.height as usize;
    if grid.stride < w {
        return Err(format!(
            "0x7e46b0 terrain height: stride {} < vertex width {}",
            grid.stride, w
        ));
    }
    let required = (h - 1).saturating_mul(grid.stride).saturating_add(w);
    if grid.heights.len() < required {
        return Err(format!(
            "0x7e46b0 terrain height: height slice len {} < required {}",
            grid.heights.len(),
            required
        ));
    }

    let raw_cx = point[0] >> 12;
    let cx = if raw_cx < 0 { 0 } else { raw_cx.min(max_cx) };
    let raw_cy = point[1] >> 12;
    let cy = if raw_cy < 0 { 0 } else { raw_cy.min(max_cy) };

    let idx = (cy as usize) * grid.stride + (cx as usize);
    let h00 = (grid.heights[idx] as i32).wrapping_shl(4);
    let h10 = (grid.heights[idx + 1] as i32).wrapping_shl(4);
    let h01 = (grid.heights[idx + grid.stride] as i32).wrapping_shl(4);
    let h11 = (grid.heights[idx + grid.stride + 1] as i32).wrapping_shl(4);

    let fx = i64::from(point[0].wrapping_sub(cx.wrapping_shl(12)));
    let fy = i64::from(point[1].wrapping_sub(cy.wrapping_shl(12)));

    let a = (((i64::from(h10.wrapping_sub(h00)) * fx) >> 12) as i32).wrapping_add(h00);
    let b = ((i64::from(h11.wrapping_sub(h01)) * fx) >> 12) as i32;
    let e = h01.wrapping_add(b.wrapping_sub(a));
    Ok((((fy * i64::from(e)) >> 12) as i32).wrapping_add(a))
}

/// Map bounds clamp from `0x980a50` (`0x9805f0` style): clamps each axis to `[0, map_size - 1]`.
fn clamp_to_map(value: i32, map_extent: i32) -> i32 {
    let limit = map_extent.wrapping_sub(1);
    let non_negative = value.wrapping_sub((value >> 31) & value);
    let d = non_negative.wrapping_sub(limit);
    ((d >> 31) & d).wrapping_add(limit)
}

fn rotated_xy(
    point: [i32; 2],
    offset: [i32; 2],
    from: [i32; 2],
    to: [i32; 2],
    fallback_angle: i32,
    sin_table: &SinTable,
) -> [i32; 2] {
    let dx = to[0].wrapping_sub(from[0]);
    let dy = to[1].wrapping_sub(from[1]);
    let base_angle = if dx == 0 && dy == 0 {
        fallback_angle
    } else {
        atan2(dx as u32, dy.wrapping_neg() as u32) as i32
    };

    let offset_angle = atan2(offset[0] as u32, offset[1].wrapping_neg() as u32) as i32;
    let wrapped = ((offset_angle.wrapping_sub(1).wrapping_add(base_angle)).wrapping_shl(17)) >> 17;

    let ox = i64::from(offset[0]);
    let oy = i64::from(offset[1]);
    let dist_sq = ((oy * oy >> 12) as i32).wrapping_add((ox * ox >> 12) as i32) as u32;
    let dist = i64::from(sqrt(dist_sq) as i32);

    let sin_arg = wrapped.wrapping_add(1).wrapping_shl(17);
    let sin_raw = sin_binary(sin_table, sin_arg as u32) >> 18;
    let sin_s = sin_arg >> 31;
    let ux = (sin_raw ^ sin_s).wrapping_sub(sin_s);

    let cos_arg = wrapped.wrapping_sub(0x1fff).wrapping_shl(17);
    let cos_raw = sin_binary(sin_table, cos_arg as u32) >> 18;
    let cos_s = cos_arg >> 31;
    let uy = (cos_raw ^ cos_s).wrapping_sub(cos_s);

    let next_x = point[0].wrapping_add(((i64::from(ux) * dist) >> 12) as i32);
    let next_y = point[1].wrapping_add(((i64::from(uy) * dist) >> 12) as i32);
    [next_x, next_y]
}

/// Exact horizontal projection of 0x980a50 for effect targets carrying only XY.
/// Height sampling affects Z alone and uses the unclamped result in the 3D path.
pub fn offset_point_xy(
    point: [i32; 2],
    offset: [i32; 2],
    from: [i32; 2],
    to: [i32; 2],
    fallback_angle: i32,
    sin_table: &SinTable,
    map_size: [i32; 2],
) -> Result<[i32; 2], String> {
    if map_size.iter().any(|&v| v <= 0) {
        return Err(format!("0x980a50 map clamp: non-positive map_size {map_size:?}"));
    }
    let [x, y] = rotated_xy(point, offset, from, to, fallback_angle, sin_table);
    Ok([clamp_to_map(x, map_size[0]), clamp_to_map(y, map_size[1])])
}

/// Engine `0x980a50(out_point, offset, from, to, &fallback_angle)`:
/// applies a 3D fixed-point `offset` to `point` rotated by the facing from `from` to `to`
/// (or `fallback_angle` when `from == to`), adjusts `z` by `terrain_height(new) - terrain_height(old) + offset[2]`,
/// and clamps `x`/`y` to `[0, map_size - 1]` (20.12 fixed).
#[allow(clippy::too_many_arguments)]
pub fn offset_point(
    point: [i32; 3],
    offset: [i32; 3],
    from: [i32; 2],
    to: [i32; 2],
    fallback_angle: i32,
    sin_table: &SinTable,
    terrain: &TerrainHeightGrid<'_>,
    map_size: [i32; 2],
) -> Result<[i32; 3], String> {
    if map_size[0] <= 0 || map_size[1] <= 0 {
        return Err(format!(
            "0x980a50 map clamp: non-positive map_size {map_size:?} (needs > 0)"
        ));
    }

    let [next_x, next_y] = rotated_xy([point[0], point[1]], [offset[0], offset[1]], from, to, fallback_angle, sin_table);
    let old_h = terrain_height(terrain, [point[0], point[1]])?;
    let new_h = terrain_height(terrain, [next_x, next_y])?;
    let next_z = new_h
        .wrapping_sub(old_h)
        .wrapping_add(point[2])
        .wrapping_add(offset[2]);

    Ok([
        clamp_to_map(next_x, map_size[0]),
        clamp_to_map(next_y, map_size[1]),
        next_z,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine_math::SIN_TABLE_RVA_98785;

    fn load_image_sin_table() -> Option<SinTable> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.codex-local/graphics-capture/big_98785_04/image_r0/HeroesOfTheStorm_x64.exe.7ff6f08f0000.pe"
        );
        let pe = std::fs::read(path).ok()?;
        SinTable::from_executable(&pe, SIN_TABLE_RVA_98785)
    }

    fn test_terrain_grid() -> Vec<i16> {
        let mut heights = vec![0i16; 0x101 * 33];
        for y in 0..33i32 {
            for x in 0..33i32 {
                let mut h = (x * 17 - y * 13 + ((x ^ y) * 7)) & 0x7fff;
                if h > 0x3fff {
                    h -= 0x8000;
                }
                heights[(y as usize) * 0x101 + (x as usize)] = h as i16;
            }
        }
        heights
    }

    #[test]
    fn offset_point_matches_image_oracle_vectors() {
        let Some(sin_table) = load_image_sin_table() else {
            eprintln!("skipped: PE image missing for SinTable");
            return;
        };
        let heights = test_terrain_grid();
        let grid = TerrainHeightGrid {
            heights: &heights,
            stride: 0x101,
            width: 33,
            height: 33,
        };
        let map_size = [0x20000, 0x20000];

        assert_eq!(terrain_height(&grid, [0x5400, 0x7c00]).unwrap(), 978);

        // Vectors generated by executing 0x980a50 in big_98785_04/image_r0/HeroesOfTheStorm_x64.exe.7ff6f08f0000.pe
        let cases: &[([i32; 3], [i32; 3], [i32; 2], [i32; 2], i32, [i32; 3])] = &[
            ([65536, 65536, 8192], [0, 4096, 0], [32768, 32768], [65536, 65536], 0, [62640, 62640, 9584]),
            ([65536, 65536, 8192], [4096, 0, 0], [32768, 32768], [65536, 65536], 0, [62640, 68432, 10274]),
            ([65536, 65536, 8192], [0, -4096, 1280], [32768, 32768], [65536, 65536], 0, [68432, 68432, 9563]),
            ([65536, 65536, 8192], [-4096, 0, -768], [32768, 32768], [32768, 32768], 5461, [63488, 61989, 9204]),
            ([65536, 65536, 8192], [0, 0, 1024], [32768, 32768], [32768, 32768], -8192, [65536, 65536, 9216]),
            ([65536, 65536, 8192], [131072, 131072, 0], [32768, 32768], [65536, 65536], 0, [0, 65536, -5602]),
            ([4096, 4096, 0], [-20480, -20480, 0], [4096, 4096], [4096, 4096], 8192, [24573, 0, 2622]),
            ([20992, -1636, 1640], [-670, -3512, -3620], [26868, 22790], [110604, 8331], -14432, [24336, 0, -1706]),
            ([16369, 49122, -1137], [-29290, -6706, 5554], [57787, 117757], [72926, 1703], -5921, [0, 38683, 3266]),
            ([102593, 81002, 1826], [-12389, -4547, 2837], [26793, 24312], [99595, 25353], 7142, [107315, 68682, 5412]),
            ([81973, 61150, -13537], [27449, -16407, 4211], [20656, 76854], [94800, 50407], -11826, [106643, 81487, -10224]),
            ([3820, 51550, 2581], [-22310, -2256, -4883], [99647, 72869], [118858, 95638], -5725, [22323, 38887, -310]),
            ([88848, 84940, -2654], [2225, -23410, -2585], [64175, 42834], [121178, 99471], 1307, [103883, 103012, -5244]),
            ([137809, 49378, 4868], [-25437, -2747, -7141], [82694, 105162], [70186, 17350], -2558, [112243, 50239, -11321]),
            ([74298, 47546, 16333], [19088, 27374, -3511], [69436, 36603], [64651, 68876], 11693, [59429, 17678, 11384]),
            ([96508, 86703, -2011], [-14637, 31918, -5214], [12351, 28743], [40066, 41938], 11282, [73987, 59767, -5070]),
            ([8461, 92672, 8625], [28580, 185, -7816], [30029, 69946], [89174, 29242], 2850, [24509, 116318, 1319]),
        ];

        for &(pt, off, from, to, fb, expected) in cases {
            let got = offset_point(pt, off, from, to, fb, &sin_table, &grid, map_size).unwrap();
            assert_eq!(got, expected, "pt={pt:?} off={off:?} from={from:?} to={to:?} fb={fb}");
        }
    }

    #[test]
    fn offset_point_fails_closed_on_invalid_grid_or_map_size() {
        let Some(sin_table) = load_image_sin_table() else {
            return;
        };
        let bad_grid = TerrainHeightGrid {
            heights: &[0; 4],
            stride: 2,
            width: 1,
            height: 2,
        };
        assert!(offset_point([0, 0, 0], [0, 0, 0], [0, 0], [0, 0], 0, &sin_table, &bad_grid, [4096, 4096]).is_err());
        let ok_grid = TerrainHeightGrid {
            heights: &[0; 4],
            stride: 2,
            width: 2,
            height: 2,
        };
        assert!(offset_point([0, 0, 0], [0, 0, 0], [0, 0], [0, 0], 0, &sin_table, &ok_grid, [0, 4096]).is_err());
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
