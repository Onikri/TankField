use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// SC2/HotS command coordinates are encoded with twelve fractional bits.
/// Keeping the same grid avoids browser-dependent floating-point drift.
#[derive(Clone, Copy, Default, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct Fixed(i32);

impl Fixed {
    pub const FRACTION_BITS: u32 = 12;
    pub const SCALE: i32 = 1 << Self::FRACTION_BITS;
    pub const ZERO: Self = Self(0);

    pub const fn from_raw(raw: i32) -> Self {
        Self(raw)
    }

    pub const fn from_int(value: i32) -> Self {
        Self(value.saturating_mul(Self::SCALE))
    }

    pub fn from_ratio(numerator: i32, denominator: i32) -> Self {
        assert_ne!(denominator, 0);
        Self(((numerator as i64 * Self::SCALE as i64) / denominator as i64) as i32)
    }

    pub const fn raw(self) -> i32 {
        self.0
    }

    pub const fn abs(self) -> Self {
        Self(self.0.saturating_abs())
    }

    pub const fn min(self, other: Self) -> Self {
        if self.0 <= other.0 {
            self
        } else {
            other
        }
    }

    pub const fn max(self, other: Self) -> Self {
        if self.0 >= other.0 {
            self
        } else {
            other
        }
    }

    pub const fn clamp(self, minimum: Self, maximum: Self) -> Self {
        self.max(minimum).min(maximum)
    }
}

impl Add for Fixed {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Fixed {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for Fixed {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl SubAssign for Fixed {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl Neg for Fixed {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self(self.0.saturating_neg())
    }
}

impl Mul for Fixed {
    type Output = Self;
    /// Engine fixed multiply: 64-bit product, arithmetic shift (toward -inf), see `engine_math::mul`.
    fn mul(self, rhs: Self) -> Self::Output {
        Self(crate::engine_math::mul(self.0, rhs.0))
    }
}

impl Div for Fixed {
    type Output = Self;
    fn div(self, rhs: Self) -> Self::Output {
        assert_ne!(rhs.0, 0);
        Self(((self.0 as i64 * Self::SCALE as i64) / rhs.0 as i64) as i32)
    }
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub struct Vec2Fixed {
    pub x: Fixed,
    pub y: Fixed,
}

impl Vec2Fixed {
    pub const ZERO: Self = Self {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    pub const fn from_raw(x: i32, y: i32) -> Self {
        Self {
            x: Fixed::from_raw(x),
            y: Fixed::from_raw(y),
        }
    }

    pub const fn from_ints(x: i32, y: i32) -> Self {
        Self {
            x: Fixed::from_int(x),
            y: Fixed::from_int(y),
        }
    }

    /// Exact integer length. NOTE: the engine's `DistanceBetweenPoints` is
    /// `engine_math::distance` (per-axis engine multiply + engine square root); it is not used here yet
    /// because the engine's vector normalisation (used with this length in `with_length`) is not
    /// identified - switching only one half would produce neither behaviour.
    pub fn length(self) -> Fixed {
        let x = self.x.raw() as i64;
        let y = self.y.raw() as i64;
        Fixed::from_raw(integer_sqrt((x * x + y * y) as u64) as i32)
    }

    pub fn with_length(self, length: Fixed) -> Self {
        let current = self.length().raw() as i64;
        if current == 0 {
            return Self::ZERO;
        }
        let target = length.raw() as i64;
        Self::from_raw(
            (self.x.raw() as i64 * target / current) as i32,
            (self.y.raw() as i64 * target / current) as i32,
        )
    }

    pub fn distance(self, other: Self) -> Fixed {
        (self - other).length()
    }

    /// Returns whether `other` lies inside the unsigned angular deviation from
    /// this vector.  The comparison stays on the Storm fixed-point grid; no
    /// platform trigonometry participates in simulation state.
    pub fn is_within_degrees(self, other: Self, maximum_degrees: Fixed) -> bool {
        if self == Self::ZERO || other == Self::ZERO {
            return true;
        }
        if maximum_degrees >= Fixed::from_int(180) {
            return true;
        }
        let left = self.with_length(Fixed::from_int(1));
        let right = other.with_length(Fixed::from_int(1));
        let dot = i64::from(left.x.raw()) * i64::from(right.x.raw())
            + i64::from(left.y.raw()) * i64::from(right.y.raw());
        if maximum_degrees <= Fixed::ZERO {
            let cross = i64::from(left.x.raw()) * i64::from(right.y.raw())
                - i64::from(left.y.raw()) * i64::from(right.x.raw());
            return cross == 0 && dot > 0;
        }
        let (_, cosine) = fixed_sin_cos_degrees(maximum_degrees);
        dot >= i64::from(cosine.raw()) * i64::from(Fixed::SCALE)
    }

    /// Rotates this direction toward `other` by at most the authored angular
    /// distance.  CORDIC supplies deterministic sine/cosine values in integer
    /// turn space, then the result is normalized back to the 12-bit grid.
    pub fn rotate_towards_degrees(self, other: Self, maximum_degrees: Fixed) -> Self {
        if self == Self::ZERO || other == Self::ZERO || maximum_degrees <= Fixed::ZERO {
            return self;
        }
        let source = self.with_length(Fixed::from_int(1));
        let target = other.with_length(Fixed::from_int(1));
        if source.is_within_degrees(target, maximum_degrees) {
            return target;
        }
        let cross = i64::from(source.x.raw()) * i64::from(target.y.raw())
            - i64::from(source.y.raw()) * i64::from(target.x.raw());
        let (sine, cosine) = fixed_sin_cos_degrees(maximum_degrees.min(Fixed::from_int(180)));
        let signed_sine = if cross < 0 { -sine } else { sine };
        Self::from_raw(
            ((i64::from(source.x.raw()) * i64::from(cosine.raw())
                - i64::from(source.y.raw()) * i64::from(signed_sine.raw()))
                / i64::from(Fixed::SCALE)) as i32,
            ((i64::from(source.x.raw()) * i64::from(signed_sine.raw())
                + i64::from(source.y.raw()) * i64::from(cosine.raw()))
                / i64::from(Fixed::SCALE)) as i32,
        )
        .with_length(Fixed::from_int(1))
    }

    /// Rotates a vector by a signed authored angle while preserving its fixed
    /// length. Positive values rotate counter-clockwise in map coordinates.
    pub fn rotate_degrees(self, degrees: Fixed) -> Self {
        if self == Self::ZERO || degrees == Fixed::ZERO {
            return self;
        }
        let length = self.length();
        let (sine, cosine) = fixed_sin_cos_degrees(degrees);
        Self::from_raw(
            ((i64::from(self.x.raw()) * i64::from(cosine.raw())
                - i64::from(self.y.raw()) * i64::from(sine.raw()))
                / i64::from(Fixed::SCALE)) as i32,
            ((i64::from(self.x.raw()) * i64::from(sine.raw())
                + i64::from(self.y.raw()) * i64::from(cosine.raw()))
                / i64::from(Fixed::SCALE)) as i32,
        )
        .with_length(length)
    }
}

/// Deterministic CORDIC sine/cosine. Angles use signed Q32 turns internally;
/// vector components use Q30 and are converted to Storm's Q12 at the edge.
fn fixed_sin_cos_degrees(degrees: Fixed) -> (Fixed, Fixed) {
    const FULL_TURN: i64 = 1_i64 << 32;
    const HALF_TURN: i64 = 1_i64 << 31;
    const QUARTER_TURN: i64 = 1_i64 << 30;
    const CORDIC_GAIN_INVERSE_Q30: i64 = 652_032_874;
    const ATAN_TURNS_Q32: [i64; 31] = [
        536_870_912,
        316_933_406,
        167_458_907,
        85_004_756,
        42_667_331,
        21_354_465,
        10_679_838,
        5_340_245,
        2_670_163,
        1_335_087,
        667_544,
        333_772,
        166_886,
        83_443,
        41_722,
        20_861,
        10_430,
        5_215,
        2_608,
        1_304,
        652,
        326,
        163,
        81,
        41,
        20,
        10,
        5,
        3,
        1,
        1,
    ];

    let mut angle = i64::from(degrees.raw()) * FULL_TURN / (360_i64 * i64::from(Fixed::SCALE));
    angle = (angle + HALF_TURN).rem_euclid(FULL_TURN) - HALF_TURN;
    let mut sign = 1_i64;
    if angle > QUARTER_TURN {
        angle -= HALF_TURN;
        sign = -1;
    } else if angle < -QUARTER_TURN {
        angle += HALF_TURN;
        sign = -1;
    }

    let mut x = CORDIC_GAIN_INVERSE_Q30;
    let mut y = 0_i64;
    let mut z = angle;
    for (index, atan) in ATAN_TURNS_Q32.into_iter().enumerate() {
        let old_x = x;
        if z >= 0 {
            x -= y >> index;
            y += old_x >> index;
            z -= atan;
        } else {
            x += y >> index;
            y -= old_x >> index;
            z += atan;
        }
    }
    let to_fixed = |value: i64| {
        Fixed::from_raw((value * sign * i64::from(Fixed::SCALE) / (1_i64 << 30)) as i32)
    };
    (to_fixed(y), to_fixed(x))
}

impl Add for Vec2Fixed {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

impl Sub for Vec2Fixed {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}

fn integer_sqrt(value: u64) -> u64 {
    if value < 2 {
        return value;
    }
    let mut x = value;
    let mut y = (x + 1) >> 1;
    while y < x {
        x = y;
        y = (x + value / x) >> 1;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_math_is_integer_and_repeatable() {
        assert_eq!(
            (Fixed::from_ratio(3, 2) * Fixed::from_int(4)).raw(),
            6 * Fixed::SCALE
        );
        assert_eq!(Vec2Fixed::from_ints(3, 4).length(), Fixed::from_int(5));
        assert_eq!(
            Vec2Fixed::from_ints(3, 4).with_length(Fixed::from_int(10)),
            Vec2Fixed::from_ints(6, 8)
        );
    }

    #[test]
    fn deterministic_rotation_obeys_authored_angular_step() {
        let east = Vec2Fixed::from_ints(1, 0);
        let north = Vec2Fixed::from_ints(0, 1);
        let first = east.rotate_towards_degrees(north, Fixed::from_int(45));
        assert!(first.x > Fixed::ZERO);
        assert!(first.y > Fixed::ZERO);
        assert!(!east.is_within_degrees(north, Fixed::from_int(45)));
        assert!(first.is_within_degrees(north, Fixed::from_int(45)));
        assert_eq!(
            first.rotate_towards_degrees(north, Fixed::from_int(45)),
            north
        );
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
