//! Engine fixed-point math (Base98785), transcribed from the game code and checked against the original
//! machine code (test vectors produced by `decomp/scripts/engine_math_oracle.py`, which executes the
//! game's own functions copied from the process image).
//!
//! Sources (image RVAs): fixed multiply in the point natives (`DistanceSquaredBetweenPoints` `0x20620f0`,
//! `MidPoint` `0x2063b00`): `(i64(a) * i64(b)) >> 12`; `FixedToInt` `0x2062500`: `x >> 12`;
//! square root `0x30c1e0`; sine `0x30d980` (table of 128+1 nodes at RVA `0x2f310b0`, read from the
//! installed executable); arctangent `0x30d620`; natives `Sin` `0x2068130`, `Cos` `0x2061cb0`,
//! `ATan2` `0x2060c70`, `AngleBetweenPoints` `0x2060cd0`, `DistanceBetweenPoints` `0x2061cf0`.
//! Angles: engine angle units have a full turn of 0x8000 (`CFangle` = degrees / 45 in 20.12 fixed).

/// RVA of the sine node table (Base98785).
pub const SIN_TABLE_RVA_98785: u32 = 0x2f31_0b0;
pub const SIN_NODES: usize = 129;
/// The nodes of `0x30d570`; the values for arguments of `0xfe1` and more follow them at `0x2f31030`.
pub const ASIN_TABLE_RVA_98785: u32 = 0x2f3_0c20;
const ASIN_NODES: usize = 129;
const ASIN_END_RVA_98785: u32 = 0x2f3_1030;

/// 20.12 fixed multiply as the engine does it: 64-bit product, arithmetic shift (rounds toward -inf).
pub const fn mul(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 12) as i32
}

/// `FixedToInt`: arithmetic shift (toward -inf).
pub const fn to_int(x: i32) -> i32 {
    x >> 12
}

/// `IntToFixed`.
pub const fn from_int(x: i32) -> i32 {
    x.wrapping_shl(12)
}

/// `DistanceSquaredBetweenPoints`: each axis squared and shifted separately.
pub fn distance_squared(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    let dx = ax.wrapping_sub(bx);
    let dy = ay.wrapping_sub(by);
    mul(dy, dy).wrapping_add(mul(dx, dx))
}

/// `DistanceBetweenPoints`: engine square root of the per-axis shifted sum.
pub fn distance(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    let dx = ax.wrapping_sub(bx);
    let dy = ay.wrapping_sub(by);
    sqrt(mul(dx, dx).wrapping_add(mul(dy, dy)) as u32) as i32
}

/// Engine square root of a 20.12 fixed value (`0x30c1e0`), result in 20.12 fixed.
/// Bit-by-bit restoring root, transcribed step by step.
pub fn sqrt(v: u32) -> u32 {
    let w = |x: u32| x;
    let (mut rem, mut root);
    if v < 0x4000_0000 {
        rem = v;
        root = 0u32;
    } else {
        rem = v.wrapping_add(0xc000_0000);
        root = 0x40_0000;
    }
    // coarse steps: (root + bit) * scale compared with the remainder
    if w((root + 0x10_0000).wrapping_mul(0x100)) <= rem {
        rem = rem.wrapping_sub((root + 0x10_0000).wrapping_mul(0x100));
        root += 0x20_0000;
    }
    let step = |rem: u32, root: u32, add: u32, scale: u32, inc: u32| -> (u32, u32) {
        let t = (root.wrapping_add(add)).wrapping_mul(scale);
        if rem < t {
            (rem, root)
        } else {
            (rem.wrapping_sub(t), root.wrapping_add(inc))
        }
    };
    (rem, root) = step(rem, root, 0x8_0000, 0x80, 0x10_0000);
    (rem, root) = step(rem, root, 0x4_0000, 0x40, 0x8_0000);
    (rem, root) = step(rem, root, 0x2_0000, 0x20, 0x4_0000);
    (rem, root) = step(rem, root, 0x1_0000, 0x10, 0x2_0000);
    // fine steps: compare with root * k + bit
    let fine = |rem: u32, root: u32, mulk: u32, bit: u32, inc: u32| -> (u32, u32) {
        let t = root.wrapping_mul(mulk).wrapping_add(bit);
        if rem < t {
            (rem, root)
        } else {
            (rem.wrapping_sub(t), root.wrapping_add(inc))
        }
    };
    (rem, root) = fine(rem, root, 8, 0x4_0000, 0x1_0000);
    (rem, root) = fine(rem, root, 4, 0x1_0000, 0x8000);
    (rem, root) = fine(rem, root, 2, 0x4000, 0x4000);
    // shifting steps: rem doubles, compared with root + bit
    let shift = |rem: u32, root: u32, bit: u32| -> (u32, u32) {
        let t = root.wrapping_add(bit);
        if rem < t {
            (rem, root)
        } else {
            (rem.wrapping_sub(t), root.wrapping_add(bit * 2))
        }
    };
    (rem, root) = shift(rem, root, 0x1000);
    for bit in [0x800u32, 0x400, 0x200, 0x100, 0x80, 0x40, 0x20, 0x10, 8, 4, 2] {
        (rem, root) = shift(rem.wrapping_mul(2), root, bit);
    }
    if rem.wrapping_mul(2) >= root.wrapping_add(1) {
        root = root.wrapping_add(2);
    }
    root >> 1
}

/// Engine rounded integer square root `0x30dab0` (Base98785): `round(sqrt(v))` for the used range, but transcribed
/// instruction for instruction because the engine normalises `v` to ~30 significant bits first, so large inputs
/// round differently from a plain `round(sqrt)`. `v` goes in `rcx`, the `u32` result comes back in `eax`.
pub fn isqrt64(v: u64) -> u32 {
    // The 8-iteration digit loop shared by both paths. `m` is `v` normalised into `(2^28, 2^30]`.
    fn core(m: u32, start_d: u32) -> u32 {
        let (mut c, mut b, mut d) = (m, m, start_d);
        let mut s = 0u32;
        for _ in 0..8 {
            d = d.wrapping_shl(1);
            b >>= 1;
            let a = b.wrapping_add(c.wrapping_mul(2));
            let (r8, mut r9) = if a > d { (c, d) } else { (b.wrapping_add(c), d.wrapping_sub(a)) };
            b >>= 1;
            let r10 = b.wrapping_add(r8.wrapping_mul(2));
            r9 = r9.wrapping_shl(1);
            if r10 > r9 {
                s = r8;
                d = r9;
            } else {
                s = r8.wrapping_add(b);
                d = r9.wrapping_sub(r10);
            }
            c = s;
        }
        s
    }
    const BASE: u32 = 0x4000_0000;
    if v > u64::from(BASE) {
        // Normalise down by two bits at a time until it lands in `(2^28, 2^30]`.
        let mut r11 = 0u32;
        let mut rcx = v;
        loop {
            r11 += 1;
            rcx >>= 2;
            if rcx <= u64::from(BASE) {
                break;
            }
        }
        let m = rcx as u32;
        let s = core(m, BASE.wrapping_sub(m));
        let add = 0x0e_u32.wrapping_sub(r11) & 31;
        let fin = 0x0f_u32.wrapping_sub(r11) & 31;
        (1u32.wrapping_shl(add)).wrapping_add(s).wrapping_shr(fin)
    } else {
        let mut ecx = v as u32;
        if ecx == 0 {
            return 0;
        }
        // Normalise up by two bits at a time until it passes `2^28`.
        let mut r11 = 0u32;
        if ecx <= 0x1000_0000 {
            loop {
                ecx = ecx.wrapping_mul(4);
                r11 += 1;
                if ecx > 0x1000_0000 {
                    break;
                }
            }
        }
        let s = core(ecx, BASE.wrapping_sub(ecx));
        let add = r11.wrapping_add(0x0e) & 31;
        let fin = r11.wrapping_add(0x0f) & 31;
        (1u32.wrapping_shl(add)).wrapping_add(s).wrapping_shr(fin)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SinTable(Vec<(i32, u32)>);

impl SinTable {
    pub fn from_pairs(pairs: Vec<(i32, u32)>) -> Self {
        assert_eq!(pairs.len(), SIN_NODES);
        Self(pairs)
    }

    /// Reads the node table from the installed executable (file layout, PE sections).
    pub fn from_executable(file: &[u8], rva: u32) -> Option<Self> {
        let words = crate::random::read_rva_words(file, rva, SIN_NODES * 2)?;
        Some(Self(words.chunks(2).map(|w| (w[0] as i32, w[1])).collect()))
    }
}

/// Engine sine over a 32-bit binary angle (`0x30d980`). Bit 31 of the angle is ignored (half-turn
/// period); scale of the result is 2^30. Quadratic interpolation between table nodes.
pub fn sin_binary(table: &SinTable, angle: u32) -> i32 {
    let idx = (((angle as i32) >> 24) & 0x7f) as usize;
    let frac = u64::from((angle & 0x00ff_ffff) << 7) as i64;
    let a = i64::from(table.0[idx].0);
    let b = table.0[idx].1;
    let c = table.0[idx + 1].1;
    let r1 = ((a * frac) >> 32) as u32;
    let t = c
        .wrapping_add(r1.wrapping_mul(2))
        .wrapping_sub(b)
        .wrapping_sub(a as u32) as i32;
    let r2 = ((i64::from(t) * frac) >> 32) as u32;
    b.wrapping_add(r2.wrapping_add(4).wrapping_mul(2)) as i32
}

/// The tables of `0x30d570`: the nodes, and the last 32 values one by one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsinTable {
    nodes: Vec<(i32, i32)>,
    end: Vec<i32>,
}

impl AsinTable {
    pub fn from_executable(file: &[u8]) -> Option<Self> {
        let nodes = crate::random::read_rva_words(file, ASIN_TABLE_RVA_98785, ASIN_NODES * 2)?;
        let end = crate::random::read_rva_words(file, ASIN_END_RVA_98785, 32)?;
        Some(Self {
            nodes: nodes.chunks(2).map(|w| (w[0] as i32, w[1] as i32)).collect(),
            end: end.into_iter().map(|v| v as i32).collect(),
        })
    }
}

/// `0x30d570`: the arc sine of `-0x1000..=0x1000` (20.12) as an angle whose full turn is `0x8000`.
pub fn asin(table: &AsinTable, x: i32) -> i32 {
    let size = x.wrapping_abs();
    let value = if size >= 0xfe1 {
        table.end[(size.wrapping_sub(1) & 0x1f) as usize]
    } else {
        let (slope, from) = table.nodes[(size >> 5) as usize];
        let to = table.nodes[(size >> 5) as usize + 1].1;
        let part = i64::from(size & 0x1f) << 26;
        let along = ((i64::from(slope) * part) >> 32) as i32;
        let bend = to.wrapping_add(along.wrapping_mul(2)).wrapping_sub(from).wrapping_sub(slope);
        from.wrapping_add((((i64::from(bend) * part) >> 32) as i32).wrapping_mul(2))
    } >> 17;
    if x < 0 { -value } else { value }
}

/// Galaxy `Sin(degrees)` (`0x2068130`), degrees and result in 20.12 fixed.
pub fn sin_degrees(table: &SinTable, degrees: i32) -> i32 {
    let angle = (degrees / 45).wrapping_mul(0x2_0000);
    let s = angle >> 31;
    ((sin_binary(table, angle as u32) >> 18) ^ s).wrapping_sub(s)
}

/// Galaxy `Cos(degrees)` (`0x2061cb0`).
pub fn cos_degrees(table: &SinTable, degrees: i32) -> i32 {
    let angle = (degrees / 45 + 0x2000).wrapping_mul(0x2_0000);
    let s = angle >> 31;
    ((sin_binary(table, angle as u32) >> 18) ^ s).wrapping_sub(s)
}

/// Engine arctangent (`0x30d620`), CORDIC over integers; returns an engine angle (full turn 0x8000).
pub fn atan2(p1: u32, p2: u32) -> u32 {
    let u16_ = ((p2 as i32) >> 31) as u32;
    let u15 = ((p1 as i32) >> 31) as u32;
    let i19 = (u16_ ^ p2).wrapping_sub(u16_) as i32;
    let i17 = (u15 ^ p1).wrapping_sub(u15) as i32;
    if i17 == 0 {
        return u16_ & 0x4000;
    }
    let mut u14 = i17.wrapping_sub(i19) as u32;
    u14 &= ((u14 as i32) >> 31) as u32;
    let mut u18 = (i17 as u32).wrapping_sub(u14);
    let mut u1 = u14.wrapping_add(i19 as u32);
    // normalisation (shifts chosen from u18 / the shifted x)
    let mut u2 = if 0x100 < u18 as i32 { u18 } else { u18.wrapping_mul(0x10000) };
    let mut u3 = if 0x100 < u18 as i32 { u1 } else { u1.wrapping_mul(0x10000) };
    u1 = if 0x10000 < u2 as i32 { u2 } else { u2 << 8 };
    u18 = if 0x10000 < u2 as i32 { u3 } else { u3 << 8 };
    u2 = if 0x40_0000 < u1 as i32 { u1 } else { u1 << 4 };
    u3 = if 0x40_0000 < u1 as i32 { u18 } else { u18 << 4 };
    u1 = if 0x40_0000 < u2 as i32 { u2 } else { u2.wrapping_mul(4) };
    u18 = if 0x40_0000 < u2 as i32 { u3 } else { u3.wrapping_mul(4) };
    u2 = if 0x80_0000 < u1 as i32 { u1 } else { u1.wrapping_mul(2) };
    u3 = if 0x80_0000 < u1 as i32 { u18 } else { u18.wrapping_mul(2) };
    // CORDIC iterations
    let s = |x: i32| (x >> 31) as u32;
    let u1s = s(u2 as i32);
    let mut x = ((u2 ^ u1s).wrapping_sub(u1s)).wrapping_add(u3) as i32;
    let mut y = (u2.wrapping_sub(u3 ^ u1s)).wrapping_add(u1s) as i32;
    let mut signs = [0u32; 12];
    for (k, sign) in signs.iter_mut().enumerate().take(10) {
        let sh = k as u32 + 1;
        let sy = s(y);
        *sign = sy;
        let nx = x.wrapping_add((((y >> sh) as u32 ^ sy).wrapping_sub(sy)) as i32);
        let ny = y.wrapping_add((sy.wrapping_sub((x >> sh) as u32 ^ sy)) as i32);
        x = nx;
        y = ny;
    }
    let u13 = s(y);
    signs[10] = u13;
    let i19b = y.wrapping_add((u13.wrapping_sub((x >> 0xb) as u32 ^ u13)) as i32);
    let u2b = s(i19b);
    signs[11] = u2b;
    let xb = (((y >> 0xb) as u32 ^ u13).wrapping_add((x as u32).wrapping_sub(u13))) as i32;
    let u18b = s((u2b.wrapping_sub(((xb >> 0xc) as u32) ^ u2b)).wrapping_add(i19b as u32) as i32);
    let k = |c: u32, sg: u32| (sg ^ c).wrapping_sub(sg);
    let sum = k(0x145f3, u18b)
        .wrapping_add(0x10000)
        .wrapping_add(k(0x2000_0000, u1s))
        .wrapping_add(k(0x12e4_051d, signs[0]))
        .wrapping_add(k(0x9fb_385b, signs[1]))
        .wrapping_add(k(0x511_11d4, signs[2]))
        .wrapping_add(k(0x28b_0d43, signs[3]))
        .wrapping_add(k(0x145_d7e1, signs[4]))
        .wrapping_add(k(0xa2_f61e, signs[5]))
        .wrapping_add(k(0x51_7c55, signs[6]))
        .wrapping_add(k(0x28_be53, signs[7]))
        .wrapping_add(k(0x14_5f2e, signs[8]))
        .wrapping_add(k(0xa_2f98, signs[9]))
        .wrapping_add(k(0x5_17cc, signs[10]))
        .wrapping_add(k(0x2_8be6, signs[11]));
    let mut angle = (sum as i32) >> 0x11;
    angle = angle.wrapping_add((0x1000i32.wrapping_sub(angle)).wrapping_mul(2) & ((u14 as i32) >> 31));
    ((((0x2000i32.wrapping_sub(angle)).wrapping_mul(2) as u32 & u16_).wrapping_add(angle as u32) ^ u15)).wrapping_sub(u15)
}

/// Engine vector normalization `0x30c740` (Base98785): scales `v` in place to length 4096 (1.0 in 20.12)
/// and returns its length, both from one bit-by-bit square root of `x² + y²`. Instruction-faithful port:
/// 32-bit wrapping arithmetic, x86 shift counts masked to 5 bits, arithmetic shifts of the components.
/// `(0, 0)` stays untouched and returns 0. Used e.g. on the unit velocity `unit+0x74` by the mover
/// (`0xb79f80`, `0x996ac0`).
pub fn normalize(v: &mut [i32; 2]) -> u32 {
    normalize_components(v)
}

/// 0x30cb10 uses the same fixed-point iteration as 0x30c740, with the height included.
pub fn normalize3(v: &mut [i32; 3]) -> u32 {
    normalize_components(v)
}

/// `0x30cfb0`: the same for a quaternion.
pub fn normalize4(v: &mut [i32; 4]) -> u32 {
    normalize_components(v)
}

fn normalize_components<const N: usize>(v: &mut [i32; N]) -> u32 {
    let mut r8 = v.iter().fold(0u64, |sum, &x| sum.wrapping_add(i64::from(x).pow(2) as u64));
    let mut r11: u32 = 0x4000_0000;
    let mut shifts: u32 = 0;
    let large = r8 > u64::from(r11);
    if large {
        while r8 > u64::from(r11) {
            shifts += 1;
            r8 >>= 2;
        }
        for x in v.iter_mut() { *x >>= shifts & 31; }
    } else {
        if r8 as u32 == 0 {
            return 0;
        }
        let mut s = r8 as u32;
        while s <= 0x1000_0000 {
            s = s.wrapping_mul(4);
            shifts += 1;
        }
        r8 = u64::from(s);
        for x in v.iter_mut() { *x = x.wrapping_shl(shifts); }
    }
    let mut r8 = r8 as u32;
    r11 = r11.wrapping_sub(r8);
    let mut r9 = r8;
    let mut add = *v;
    for step in 0..16 {
        if step % 2 == 0 {
            for x in v.iter_mut() { *x = x.wrapping_mul(2); }
        } else {
            for x in &mut add { *x >>= 1; }
        }
        r11 = r11.wrapping_mul(2);
        r9 >>= 1;
        let c = r9.wrapping_add(r8.wrapping_mul(2));
        if c <= r11 {
            for (x, a) in v.iter_mut().zip(add) { *x = x.wrapping_add(a); }
            r11 = r11.wrapping_sub(c);
            r8 = r8.wrapping_add(r9);
        }
    }
    let (round, shift) = if large {
        (1u32.wrapping_shl(14u32.wrapping_sub(shifts)), 15u32.wrapping_sub(shifts))
    } else {
        (1u32.wrapping_shl(shifts + 14), shifts + 15)
    };
    for x in v.iter_mut() { *x = x.wrapping_add(0x400) >> 11; }
    round.wrapping_add(r8).wrapping_shr(shift)
}

/// Galaxy `ATan2(y, x)`-style native (`0x2060c70`): engine angle * 45 (degrees in 20.12 fixed).
pub fn atan2_degrees(p1: i32, p2: i32) -> i32 {
    (atan2(p1 as u32, p2 as u32) as i32).wrapping_mul(45)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiply_rounds_toward_negative_infinity() {
        assert_eq!(mul(-1, 1), -1);
        assert_eq!(mul(4096, 4096), 4096);
        assert_eq!(to_int(-1), -1);
    }

    /// Vectors produced by running the game's own machine code (`engine_math_oracle.py`).
    #[test]
    fn matches_engine_machine_code_vectors() {
        let path = std::env::var("ENGINE_MATH_VECTORS").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/reports/engine-math-vectors-98785.txt")
                .to_string()
        });
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("skipped: {path} not found");
            return;
        };
        let exe = std::fs::read(
            std::env::var("HOTS_EXE").unwrap_or_else(|_| {
                r"D:\BattleNet\Heroes of the Storm\Versions\Base98785\HeroesOfTheStorm_x64.exe".to_string()
            }),
        )
        .ok();
        let table = exe.as_deref().and_then(|b| SinTable::from_executable(b, SIN_TABLE_RVA_98785));
        let mut checked = 0;
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let n = |i: usize| u32::from_str_radix(f[i], 16).unwrap();
            match f[0] {
                "sqrt" => assert_eq!(sqrt(n(1)), n(2), "sqrt {:x}", n(1)),
                "atan2" => assert_eq!(atan2(n(1), n(2)), n(3), "atan2 {:x} {:x}", n(1), n(2)),
                "normalize" => {
                    let mut v = [n(1) as i32, n(2) as i32];
                    let length = normalize(&mut v);
                    assert_eq!((length, v[0] as u32, v[1] as u32), (n(3), n(4), n(5)), "normalize {:x} {:x}", n(1), n(2));
                }
                "sin" => {
                    if let Some(table) = &table {
                        assert_eq!(sin_binary(table, n(1)) as u32, n(2), "sin {:x}", n(1));
                    } else {
                        continue;
                    }
                }
                _ => continue,
            }
            checked += 1;
        }
        assert!(checked > 0);
    }

    /// `0x30dab0` run on edge cases, perfect-square neighbourhoods, powers of two and random `u64` by the game's
    /// own machine code (`decomp/scripts/engine_isqrt64_oracle.py`).
    #[test]
    fn isqrt64_matches_engine_machine_code() {
        let path =
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/reports/engine-isqrt64-98785.txt").to_string();
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("skipped: {path} not found");
            return;
        };
        let mut checked = 0u64;
        for line in text.lines().filter(|line| line.starts_with("isqrt64 ")) {
            let f: Vec<&str> = line.split_whitespace().collect();
            let v: u64 = f[1].parse().unwrap();
            let expected: u32 = f[2].parse().unwrap();
            assert_eq!(isqrt64(v), expected, "isqrt64({v})");
            checked += 1;
        }
        assert!(checked > 0);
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
