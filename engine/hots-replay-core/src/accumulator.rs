use crate::Fixed;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VitalAccumulationMode {
    Relative,
    PerUnit,
    PerUnitMaxVital,
}

/// Base98025 Vitals arithmetic, RVAs 0xc35d7f and 0xc35f41..0xc35f57.
/// The caller must resolve the vital and any fractional-damage cap first.
/// This does not supply selector defaults or perform final Min/Max accumulation.
pub fn accumulate_vital(
    current: Fixed,
    maximum: Fixed,
    missing: bool,
    mode: VitalAccumulationMode,
    ratio: Fixed,
) -> Option<Fixed> {
    // Live vital maxima are nonnegative; zero represents a nonexistent vital.
    if maximum.raw() <= 0 {
        return None;
    }
    let value = if missing {
        maximum.raw().wrapping_sub(current.raw())
    } else {
        current.raw()
    }.max(0).min(maximum.raw());
    let value = match mode {
        VitalAccumulationMode::Relative =>
            ((i64::from(value) << Fixed::FRACTION_BITS) / i64::from(maximum.raw())) as i32,
        VitalAccumulationMode::PerUnit => value,
        VitalAccumulationMode::PerUnitMaxVital => maximum.raw(),
    };
    Some(Fixed::from_raw(((i64::from(value) * i64::from(ratio.raw()))
        >> Fixed::FRACTION_BITS) as i32))
}

/// Numeric-field accumulation observed in Base98025 (helper RVA 0xa8a7d0,
/// fixed consumers 0xc5bc22 and 0xc4346d). Values supplied here have already
/// been evaluated and clamped by their accumulator. Integer catalog fields
/// have additional conversions and must not use this as an integer evaluator.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FixedAccumulation {
    additive: i32,
    multiplicative: i32,
}

impl FixedAccumulation {
    pub fn add(&mut self, value: Fixed) {
        self.additive = self.additive.wrapping_add(value.raw());
    }

    pub fn multiply(&mut self, value: Fixed) {
        self.multiplicative = self.multiplicative.wrapping_add(value.raw());
    }

    pub fn apply(self, base: Fixed) -> Fixed {
        let factor = self.multiplicative.wrapping_add(Fixed::SCALE);
        // Retail uses SAR, not signed division (which rounds toward zero).
        let product = (i64::from(base.raw()) * i64::from(factor)) >> Fixed::FRACTION_BITS;
        Fixed::from_raw((product as i32).wrapping_add(self.additive))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vital_modes_use_current_missing_or_maximum_and_live_ratio() {
        let current = Fixed::from_int(25);
        let maximum = Fixed::from_int(100);
        for (mode, missing, expected) in [
            (VitalAccumulationMode::Relative, false, Fixed::from_ratio(1, 2)),
            (VitalAccumulationMode::Relative, true, Fixed::from_ratio(3, 2)),
            (VitalAccumulationMode::PerUnit, false, Fixed::from_int(50)),
            (VitalAccumulationMode::PerUnit, true, Fixed::from_int(150)),
            (VitalAccumulationMode::PerUnitMaxVital, false, Fixed::from_int(200)),
            (VitalAccumulationMode::PerUnitMaxVital, true, Fixed::from_int(200)),
        ] {
            assert_eq!(accumulate_vital(current, maximum, missing, mode, Fixed::from_int(2)), Some(expected));
        }
    }

    #[test]
    fn vital_selection_clamps_before_relative_division_and_ratio() {
        let mode = VitalAccumulationMode::Relative;
        let max = Fixed::from_int(100);
        assert_eq!(accumulate_vital(Fixed::from_int(120), max, false, mode, Fixed::from_int(1)), Some(Fixed::from_int(1)));
        assert_eq!(accumulate_vital(Fixed::from_int(120), max, true, mode, Fixed::from_int(1)), Some(Fixed::ZERO));
        assert_eq!(accumulate_vital(Fixed::from_int(-20), max, true, mode, Fixed::from_int(1)), Some(Fixed::from_int(1)));
        assert_eq!(accumulate_vital(Fixed::ZERO, Fixed::ZERO, false, mode, Fixed::from_int(1)), None);
    }

    #[test]
    fn vital_relative_rounds_before_ratio_and_negative_product_uses_sar() {
        assert_eq!(accumulate_vital(Fixed::from_int(1), Fixed::from_int(3), false,
            VitalAccumulationMode::Relative, Fixed::from_int(3)), Some(Fixed::from_raw(4095)));
        assert_eq!(accumulate_vital(Fixed::from_raw(1), Fixed::from_int(1), false,
            VitalAccumulationMode::PerUnit, Fixed::from_ratio(-1, 2)), Some(Fixed::from_raw(-1)));
    }

    #[test]
    fn no_contributions_and_zero_multiplier_preserve_base() {
        let mut sum = FixedAccumulation::default();
        assert_eq!(sum.apply(Fixed::from_int(100)), Fixed::from_int(100));
        sum.multiply(Fixed::ZERO);
        assert_eq!(sum.apply(Fixed::from_int(100)), Fixed::from_int(100));
    }

    #[test]
    fn multipliers_sum_without_cross_terms_and_do_not_scale_additions() {
        let mut sum = FixedAccumulation::default();
        sum.add(Fixed::from_int(10));
        sum.multiply(Fixed::from_ratio(1, 2));
        sum.multiply(Fixed::from_ratio(1, 4));
        assert_eq!(sum.apply(Fixed::from_int(100)), Fixed::from_int(185));
        let mut reverse = FixedAccumulation::default();
        reverse.multiply(Fixed::from_ratio(1, 4));
        reverse.multiply(Fixed::from_ratio(1, 2));
        reverse.add(Fixed::from_int(10));
        assert_eq!(sum, reverse);
    }

    #[test]
    fn negative_fractional_products_use_arithmetic_shift() {
        let mut sum = FixedAccumulation::default();
        sum.multiply(Fixed::from_ratio(-1, 2));
        assert_eq!(sum.apply(Fixed::from_raw(-1)).raw(), -1);
        assert_eq!(sum.apply(Fixed::from_raw(1)).raw(), 0);
    }

    #[test]
    fn register_width_overflow_wraps_without_debug_panics_or_saturation() {
        let mut sum = FixedAccumulation::default();
        sum.add(Fixed::from_raw(i32::MAX));
        sum.add(Fixed::from_raw(1));
        assert_eq!(sum.apply(Fixed::ZERO).raw(), i32::MIN);
        let mut sum = FixedAccumulation::default();
        sum.multiply(Fixed::from_raw(i32::MAX));
        sum.multiply(Fixed::from_raw(1));
        assert_eq!(sum.apply(Fixed::from_int(1)).raw(), i32::MIN + Fixed::SCALE);
        let mut sum = FixedAccumulation::default();
        sum.multiply(Fixed::from_int(1));
        assert_eq!(sum.apply(Fixed::from_raw(i32::MAX)).raw(), -2);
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
