use crate::Fixed;

/// Timing for a continuous attack order with a stable weapon and eligible target.
/// Durations use Q12 game loops. The caller supplies the first eligible windup
/// tick after checking range, facing and target state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SustainedAttackTiming {
    period: Fixed,
    damage_point: Fixed,
    backswing: Fixed,
    preswing_between_attacks: Fixed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttackCycle {
    pub windup_started: u32,
    pub impact: u32,
    pub backswing_ended: u32,
    pub next_preswing_started: u32,
    pub next_windup_started: u32,
    /// Signed Q12 time left in the phase at its first observed tick.
    pub windup_timer_at_start: Fixed,
    pub backswing_timer_at_impact: Fixed,
}

impl SustainedAttackTiming {
    /// The phases must fit within one period for this continuous-order model.
    pub fn new(
        period: Fixed,
        damage_point: Fixed,
        backswing: Fixed,
        preswing_between_attacks: Fixed,
    ) -> Option<Self> {
        let occupied = i64::from(damage_point.raw())
            + i64::from(backswing.raw())
            + i64::from(preswing_between_attacks.raw());
        if period <= Fixed::ZERO
            || damage_point < Fixed::ZERO
            || backswing < Fixed::ZERO
            || preswing_between_attacks < Fixed::ZERO
            || occupied > i64::from(period.raw())
        {
            return None;
        }
        Some(Self {
            period,
            damage_point,
            backswing,
            preswing_between_attacks,
        })
    }

    /// Resolve an attack by its zero-based ordinal within the same order.
    /// Retain the fractional deadline across attacks and round at observation.
    pub fn cycle(self, first_windup: u32, ordinal: u32) -> Option<AttackCycle> {
        let scale = u64::from(Fixed::SCALE as u32);
        let start = u64::from(first_windup) * scale + u64::from(ordinal) * self.period.raw() as u64;
        let impact = start + self.damage_point.raw() as u64;
        let backswing_end = impact + self.backswing.raw() as u64;
        let next_start = start + self.period.raw() as u64;
        let next_preswing = next_start - self.preswing_between_attacks.raw() as u64;
        let tick = |deadline: u64| u32::try_from(deadline.div_ceil(scale)).ok();
        let windup_tick = tick(start)?;
        let impact_tick = tick(impact)?;
        let remaining = |deadline: u64, observed: u32| {
            let now = u64::from(observed) * scale;
            // The difference fits in i32. A duration is bounded by the period,
            // and the rounded observation is less than one tick after its deadline.
            Fixed::from_raw((deadline as i64 - now as i64) as i32)
        };
        Some(AttackCycle {
            windup_started: windup_tick,
            impact: impact_tick,
            backswing_ended: tick(backswing_end)?,
            next_preswing_started: tick(next_preswing)?,
            next_windup_started: tick(next_start)?,
            windup_timer_at_start: remaining(impact, windup_tick),
            backswing_timer_at_impact: remaining(backswing_end, impact_tick),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_muradin_attack_matches_the_base98785_trace() {
        // Taken from base98785-muradin-autoattack-26875.csv. The last recorded
        // attack hit on tick 27008. Its subsequent phases are outside the sample.
        let timing = SustainedAttackTiming::new(
            Fixed::from_raw(58_976),
            Fixed::from_int(3),
            Fixed::from_int(3),
            Fixed::from_int(4),
        )
        .unwrap();
        let observed = [
            (26875, 26878, 26881, 26886, 26890, 12288),
            (26890, 26893, 26896, 26900, 26904, 9824),
            (26904, 26907, 26910, 26915, 26919, 11456),
            (26919, 26922, 26925, 26929, 26933, 8992),
            (26933, 26936, 26939, 26943, 26947, 10624),
            (26947, 26950, 26953, 26958, 26962, 12256),
            (26962, 26965, 26968, 26972, 26976, 9792),
            (26976, 26979, 26982, 26987, 26991, 11424),
            (26991, 26994, 26997, 27001, 27005, 8960),
        ];
        for (ordinal, expected) in observed.into_iter().enumerate() {
            let cycle = timing.cycle(26875, ordinal as u32).unwrap();
            assert_eq!(
                (
                    cycle.windup_started,
                    cycle.impact,
                    cycle.backswing_ended,
                    cycle.next_preswing_started,
                    cycle.next_windup_started,
                    cycle.windup_timer_at_start.raw(),
                ),
                expected,
                "attack {ordinal}"
            );
            assert_eq!(cycle.backswing_timer_at_impact.raw(), expected.5);
        }
        let last = timing.cycle(26875, 9).unwrap();
        assert_eq!(
            (
                last.windup_started,
                last.impact,
                last.windup_timer_at_start.raw()
            ),
            (27005, 27008, 10592)
        );
    }

    #[test]
    fn continuous_timing_rejects_unrepresentable_cycles() {
        let unit = Fixed::from_int(1);
        let zero = Fixed::ZERO;
        assert!(SustainedAttackTiming::new(zero, zero, zero, zero).is_none());
        assert!(SustainedAttackTiming::new(unit, unit, unit, zero).is_none());
        let timing = SustainedAttackTiming::new(unit, zero, zero, zero).unwrap();
        assert!(timing.cycle(u32::MAX, 0).is_none());
        let long = SustainedAttackTiming::new(Fixed::from_raw(i32::MAX), zero, zero, zero).unwrap();
        assert!(long.cycle(u32::MAX, u32::MAX).is_none());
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
