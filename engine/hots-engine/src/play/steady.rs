//! Sines and angles that come out the same to the last bit on every processor. The C library chooses its own code by what the processor knows (with FMA
//! or without), and what it gives differs in the last bit; a place found with it goes into the match, and in a room every computer counts the match for
//! itself. Only what IEEE 754 settles is used here: + - * / and the square root. Whatever decides a deed in the match asks here.

use std::f64::consts::{FRAC_PI_2, PI};

/// The sine and the cosine of an angle in radians.
pub fn sin_cos(angle: f32) -> (f32, f32) {
    let angle = f64::from(angle);
    let quarter = (angle / FRAC_PI_2).round();
    let x = angle - quarter * FRAC_PI_2;
    let xx = x * x;
    // Taylor's rows: at a quarter of pi the first term left out is under 1e-13
    let row = |start: f64, first: u32| {
        let (mut sum, mut term, mut n) = (start, start, first);
        while n < first + 14 { term *= -xx / f64::from(n * (n + 1)); sum += term; n += 2 }
        sum
    };
    let (s, c) = (row(x, 2), row(1.0, 1));
    let (s, c) = match quarter.rem_euclid(4.0) as u8 { 0 => (s, c), 1 => (c, -s), 2 => (-s, -c), _ => (-c, s) };
    (s as f32, c as f32)
}
/// The angle of a way, from -pi to pi, as `f32::atan2` counts it.
pub fn angle(y: f32, x: f32) -> f32 {
    let (y, x) = (f64::from(y), f64::from(x));
    if x == 0.0 && y == 0.0 { return 0.0 }
    let (small, big) = if y.abs() < x.abs() { (y.abs(), x.abs()) } else { (x.abs(), y.abs()) };
    // the angle halved twice, so that the row below is short
    let half = |t: f64| t / (1.0 + (1.0 + t * t).sqrt());
    let t = half(half(small / big));
    let (tt, mut power, mut sum) = (t * t, t, 0.0);
    for k in 0..12 { sum += power / f64::from(2 * k + 1); power *= -tt }
    let first = 4.0 * sum;
    let first = if y.abs() < x.abs() { first } else { FRAC_PI_2 - first };
    let first = if x < 0.0 { PI - first } else { first };
    (if y < 0.0 { -first } else { first }) as f32
}
/// The length of a way.
pub fn long(x: f32, y: f32) -> f32 { (f64::from(x) * f64::from(x) + f64::from(y) * f64::from(y)).sqrt() as f32 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_the_library_counts() {
        for k in -4000..4000 {
            let a = k as f32 * 0.0037;
            let ((s, c), (ts, tc)) = (sin_cos(a), f64::from(a).sin_cos());
            assert!((f64::from(s) - ts).abs() < 1e-7 && (f64::from(c) - tc).abs() < 1e-7, "{a}: {s} {c}, {ts} {tc}");
            let (y, x) = (s * 7.3, c * 7.3);
            assert!((f64::from(angle(y, x)) - f64::from(y).atan2(f64::from(x))).abs() < 3e-7, "{y} {x}");
            assert!((long(x, y) - 7.3).abs() < 2e-6);
        }
        assert_eq!((angle(0.0, 0.0), angle(0.0, 1.0), angle(1.0, 0.0), angle(0.0, -1.0)), (0.0, 0.0, FRAC_PI_2 as f32, PI as f32));
    }
    /// These very bits, on every computer.
    #[test]
    fn to_the_bit() {
        let all = (0..64).flat_map(|k| { let (s, c) = sin_cos(k as f32 * 0.21 - 5.0); [s.to_bits(), c.to_bits(), angle(s, c).to_bits(), long(s * 3.0, c * 5.0).to_bits()] });
        let sum = all.fold(0xcbf2_9ce4_8422_2325u64, |sum, bits| (sum ^ u64::from(bits)).wrapping_mul(0x100_0000_01b3));
        assert_eq!(sum, SUM, "{sum:#x}");
    }
    const SUM: u64 = 0xa828_8e14_31d0_14ff;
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
