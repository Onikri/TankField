//! Catalog (GameData XML) numeric values exactly as the engine converts them (Base98785).
//!
//! Source: the engine's own code (decompiled from the process image, RVAs of Base98785):
//! - decimal text -> 20.12 fixed: `0x2d2010` (called through `0x28b2a0`);
//! - per-type "from string" handlers installed by the type descriptors that the catalog schema
//!   registration uses (`decomp/scripts/catalog_schema.py`):
//!   `CFixed`/`TUnitRadius` `0x334b00`, `CGameTime` `0x334650`, `CGameSpeed`/`CGameRate` `0x3a2540`,
//!   `CGameAcceleration` `0x44b310`, `CFangle` `0x334ac0` (via `0x28b240`), `CFangleRate` `0x3345d0`.
//! Nothing here is approximated: integer arithmetic, rounding and truncation follow those functions.

const FRACTION_WEIGHTS: [u64; 13] = [
    1_000_000_000_000,
    100_000_000_000,
    10_000_000_000,
    1_000_000_000,
    100_000_000,
    10_000_000,
    1_000_000,
    100_000,
    10_000,
    1_000,
    100,
    10,
    1,
];

fn is_space(byte: u8) -> bool {
    // bit test against 0x100002600: '\t', '\n', '\r', ' '
    byte < 0x21 && (0x1_0000_2600_u64 >> (byte & 0x3f)) & 1 != 0
}

/// Decimal text -> 20.12 fixed, as `0x2d2010`. Returns `None` when the engine reports failure
/// (empty text, no digits, trailing characters other than spaces).
///
/// Integer digits are accumulated in 64 bits and scaled by 4096; at most 12 fractional digits are
/// used and rounded half up to 1/4096; an exponent (`e`/`E`) scales the unsigned 64-bit magnitude by
/// powers of ten (truncating on division); the sign is applied last to the low 32 bits.
pub fn parse_fixed(text: &str) -> Option<i32> {
    let bytes = text.as_bytes();
    let at = |i: usize| -> u8 { bytes.get(i).copied().unwrap_or(0) };
    let mut i = 0usize;
    let mut c = at(i);
    if c == 0 {
        return None;
    }
    while is_space(c) {
        i += 1;
        c = at(i);
        if c == 0 {
            return None;
        }
    }
    let mut negative = false;
    if c == b'-' {
        negative = true;
        i += 1;
        c = at(i);
        if c == 0 {
            return None;
        }
    } else if c == b'+' {
        i += 1;
        c = at(i);
        if c == 0 {
            return None;
        }
    }
    if !c.is_ascii_digit() && c != b'.' {
        return None;
    }
    let mut integer: i64 = 0;
    while c.is_ascii_digit() {
        integer = integer.wrapping_mul(10).wrapping_add(i64::from(c - b'0'));
        i += 1;
        c = at(i);
    }
    let mut magnitude = (integer as u64).wrapping_mul(0x1000);
    if c == b'.' {
        let mut accumulated: u64 = 0;
        let mut digit_index = 0usize;
        loop {
            i += 1;
            c = at(i);
            if !c.is_ascii_digit() {
                break;
            }
            if digit_index < 12 {
                accumulated += FRACTION_WEIGHTS[digit_index + 1] * u64::from(c - b'0');
            }
            digit_index += 1;
        }
        magnitude = magnitude.wrapping_add(
            ((FRACTION_WEIGHTS[0] >> 1) + accumulated * 0x1000) / FRACTION_WEIGHTS[0],
        );
    }
    if c == b'e' || c == b'E' {
        i += 1;
        c = at(i);
        if c == 0 {
            return None;
        }
        let mut exponent_negative = false;
        if c == b'-' {
            exponent_negative = true;
            i += 1;
            c = at(i);
            if c == 0 {
                return None;
            }
        } else if c == b'+' {
            i += 1;
            c = at(i);
            if c == 0 {
                return None;
            }
        }
        if !c.is_ascii_digit() {
            return None;
        }
        let mut exponent: i64 = 0;
        while (c as i8) < b':' as i8 {
            exponent = exponent.wrapping_mul(10).wrapping_add(i64::from(c as i8) - i64::from(b'0'));
            i += 1;
            c = at(i);
            if c == 0 || (c as i8) < b'0' as i8 {
                break;
            }
        }
        let exponent = if exponent_negative { -exponent } else { exponent };
        if exponent > 0 {
            if exponent < 0x13 {
                for _ in 0..exponent {
                    magnitude = magnitude.wrapping_mul(10);
                }
            } else {
                magnitude = u64::MAX;
            }
        } else if exponent < 0 {
            if exponent < -0x12 {
                magnitude = 0;
            } else {
                for _ in 0..-exponent {
                    magnitude /= 10;
                }
            }
        }
    }
    while is_space(c) {
        i += 1;
        c = at(i);
    }
    if c != 0 {
        return None;
    }
    let low = magnitude as i32;
    Some(if negative { low.wrapping_neg() } else { low })
}

/// Signed division by 2^shift rounding toward zero, as the engine writes it:
/// `(x + ((x >> 31) & (2^shift - 1))) >> shift`.
const fn div_pow2_toward_zero(value: i32, shift: u32) -> i32 {
    (value + ((value >> 31) & ((1 << shift) - 1))) >> shift
}

/// `CFixed`, `TUnitRadius`: the 20.12 fixed value itself.
pub fn fixed(text: &str) -> Option<i32> {
    parse_fixed(text)
}

/// `CGameTime`: seconds -> game loops in 20.12 fixed (`fixed << 4`, 16 loops per game second).
pub fn game_time(text: &str) -> Option<i32> {
    parse_fixed(text).map(|v| v.wrapping_shl(4))
}

/// `CGameSpeed`, `CGameRate`: per game second -> per game loop (`fixed / 16`, toward zero).
pub fn game_speed(text: &str) -> Option<i32> {
    parse_fixed(text).map(|v| div_pow2_toward_zero(v, 4))
}

/// `CGameAcceleration`: per second^2 -> per loop^2 (`fixed / 256`, toward zero).
pub fn game_acceleration(text: &str) -> Option<i32> {
    parse_fixed(text).map(|v| div_pow2_toward_zero(v, 8))
}

/// `CFangle`: degrees -> engine angle (`fixed / 45`, toward zero; a full turn is 0x8000).
pub fn fangle(text: &str) -> Option<i32> {
    parse_fixed(text).map(|v| v / 45)
}

/// `CFangleRate`: degrees per second -> engine angle per loop (`(fixed / 45) / 16`, both toward zero),
/// clamped to [-0x4000, 0x3fff].
pub fn fangle_rate(text: &str) -> Option<i32> {
    parse_fixed(text).map(|v| div_pow2_toward_zero(v / 45, 4).clamp(-0x4000, 0x3fff))
}

/// 20.12 fixed -> catalog text in the engine's short form (`0x286690` -> `0x288cf0`): the magnitude is nudged by 4
/// when `magnitude * 1000 & 4095` is at least 3596, then up to four decimals are written, stopping early (when the
/// remainder is outside `500..3596`) once the remaining fraction is small enough.
pub fn format_fixed_short(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let mut magnitude = u64::from(value.unsigned_abs());
    let remainder = magnitude * 1000 & 4095;
    let short = !(500..3596).contains(&remainder);
    if remainder >= 3596 {
        magnitude += 4;
    }
    let mut result = format!("{sign}{}", magnitude >> 12);
    let mut fraction = magnitude & 4095;
    if fraction == 0 {
        return result;
    }
    result.push('.');
    for (place, stop_at) in [40, 409, 4095, 4095].into_iter().enumerate() {
        fraction *= 10;
        result.push(char::from(b'0' + (fraction >> 12) as u8));
        fraction &= 4095;
        if short && (fraction <= stop_at || place == 2) {
            break;
        }
    }
    result
}

/// A catalog constant expression (`evaluateAsExpression="1"`), evaluated as the engine does (`0x1ef5880` ->
/// `0x1ef58b0`), after its `$` references were replaced by their text. A node is a number (an optional `-`, an
/// optional `.`, then a digit: `0x2d2010` over the token) or `name(arguments)` with space-separated arguments.
/// Operators (`0x1ef5db0`, folded over all arguments by `0x1ef5640`, at least two): `+`, `-`, `*` (`a * b >> 12` in
/// 64 bits), `/` (`(a << 12) / b`, truncating; zero fails), `%` (the raw remainder, 0 when `|b| <= 1`
/// signed), `min`, `max`. Functions (`0x1ef60b0`, exactly one argument): `negate`, `floor`, `ceil`, `round`,
/// `sqrt` (`0x30c1e0`; negative fails), `trunc`, `abs`, all on the 20.12 value. `None` where the engine fails.
pub fn evaluate_expression(text: &str) -> Option<i32> {
    let text = text.trim_matches(' ');
    let bytes = text.as_bytes();
    let mut digit = 0;
    if bytes.first() == Some(&b'-') {
        digit += 1;
    }
    if bytes.get(digit) == Some(&b'.') {
        digit += 1;
    }
    if bytes.get(digit).is_some_and(u8::is_ascii_digit) {
        return parse_fixed(text);
    }
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close < open {
        return None;
    }
    let name = text[..open].trim_matches(' ');
    let mut values = Vec::new();
    let inner = &text[open + 1..close];
    let mut start = 0;
    let mut depth = 0u32;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            b' ' if depth == 0 => {
                if index > start {
                    values.push(evaluate_expression(&inner[start..index])?);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    if start < inner.len() {
        values.push(evaluate_expression(&inner[start..])?);
    }
    let unary = |value: i32| -> Option<i32> {
        Some(match name {
            "negate" => value.wrapping_neg(),
            "floor" => value & !0xfff,
            "ceil" => value.wrapping_add(0xfff) & !0xfff,
            "round" => value.wrapping_add(0x800) & !0xfff,
            "sqrt" if value >= 0 => crate::engine_math::sqrt(value as u32) as i32,
            "trunc" => value.wrapping_add((value >> 31) & 0xfff) & !0xfff,
            "abs" => value.wrapping_abs(),
            _ => return None,
        })
    };
    if matches!(name, "negate" | "floor" | "ceil" | "round" | "sqrt" | "trunc" | "abs") {
        return match values.as_slice() {
            [value] => unary(*value),
            _ => None,
        };
    }
    let (&first, rest) = values.split_first()?;
    if rest.is_empty() {
        return None;
    }
    let mut result = first;
    for &value in rest {
        result = match name {
            "+" => result.wrapping_add(value),
            "-" => result.wrapping_sub(value),
            "*" => ((i64::from(value) * i64::from(result)) >> 12) as i32,
            "/" if value != 0 => ((i64::from(result) << 12) / i64::from(value)) as i32,
            "%" if value != 0 => {
                if value.wrapping_abs() <= 1 {
                    0
                } else {
                    result.wrapping_rem(value)
                }
            }
            "min" => result.min(value),
            "max" => result.max(value),
            _ => return None,
        };
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::{evaluate_expression, format_fixed_short};

    #[test]
    fn constant_expressions_follow_the_engine_operators() {
        // 0x1ef5640 / 0x1ef60b0 on 20.12 values.
        assert_eq!(evaluate_expression("+(1 2)"), Some(3 << 12));
        assert_eq!(evaluate_expression("-(10 2 3)"), Some(5 << 12));
        assert_eq!(evaluate_expression("*(1.5 2)"), Some(3 << 12));
        assert_eq!(evaluate_expression("/(1 4)"), Some(1 << 10));
        assert_eq!(evaluate_expression("/(1 0)"), None);
        assert_eq!(evaluate_expression("max(1 -2 3)"), Some(3 << 12));
        assert_eq!(evaluate_expression("negate(+(1 1))"), Some(-2 << 12));
        assert_eq!(evaluate_expression("floor(-1.5)"), Some(-2 << 12));
        assert_eq!(evaluate_expression("trunc(-1.5)"), Some(-1 << 12));
        assert_eq!(evaluate_expression("round(2.5)"), Some(3 << 12));
        assert_eq!(evaluate_expression("sqrt(-1)"), None);
        assert_eq!(evaluate_expression("negate(1 2)"), None);
        assert_eq!(evaluate_expression("+(1)"), None);
        assert_eq!(format_fixed_short(1 << 10), "0.25");
    }

    use super::*;

    #[test]
    fn decimal_text_to_fixed() {
        assert_eq!(parse_fixed("1"), Some(4096));
        assert_eq!(parse_fixed("0.5"), Some(2048));
        assert_eq!(parse_fixed(".5"), Some(2048));
        // 0.4 * 4096 = 1638.4 -> 1638 (half up on the magnitude)
        assert_eq!(parse_fixed("1.4"), Some(5734));
        assert_eq!(parse_fixed("-1.4"), Some(-5734));
        // 1/8192 = 0.0001220703125: only 12 fractional digits are used -> 0.000122070312 -> 0
        assert_eq!(parse_fixed("0.0001220703125"), Some(0));
        // 0.000122070313 rounds up to 1/4096
        assert_eq!(parse_fixed("0.000122070313"), Some(1));
        assert_eq!(parse_fixed("2e1"), Some(81920));
        assert_eq!(parse_fixed("1e-1"), Some(409));
        assert_eq!(parse_fixed("  3\t"), Some(12288));
        assert_eq!(parse_fixed("+3"), Some(12288));
    }

    #[test]
    fn engine_rejects_what_it_rejects() {
        assert_eq!(parse_fixed(""), None);
        assert_eq!(parse_fixed("   "), None);
        assert_eq!(parse_fixed("-"), None);
        assert_eq!(parse_fixed("3x"), None);
        assert_eq!(parse_fixed("x3"), None);
        assert_eq!(parse_fixed("1e"), None);
    }

    #[test]
    fn typed_conversions() {
        assert_eq!(game_time("1"), Some(16 * 4096));
        // 4.8125 = 19712 / 4096 -> 19712 / 16 = 1232 per loop
        assert_eq!(game_speed("4.8125"), Some(1232));
        assert_eq!(game_speed("-0.0001"), Some(0));
        assert_eq!(game_acceleration("1000"), Some(1000 * 4096 / 256));
        assert_eq!(fangle("360"), Some(0x8000));
        assert_eq!(fangle_rate("720"), Some(0x8000 * 2 / 16));
        assert_eq!(fangle_rate("100000"), Some(0x3fff));
        assert_eq!(fangle_rate("-100000"), Some(-0x4000));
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
