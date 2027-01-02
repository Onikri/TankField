//! A timer with a weighted pick (Base98785): `0x978e70(config, clock, &timer, &out)` ([`timer_pick`]), called by the
//! unit update (`0x999160`, [`crate::unit_update`], with the link's `+0x848`, the unit's `+0x294`, `+0x90`) and by
//! `0xc21cc0`. It draws RNG stream 12: `RandomFixed` for a new time, a stream step for the pick.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0x978e70..0x978f4f`).

/// The RNG stream both draws use (`0xb61e60(0xc)`).
pub const TIMER_STREAM: u32 = 0xc;

use crate::random::{EngineRandom, RandomTable};

/// Catalog data for 0x978e70 in a Rust-owned unit or turret.
#[derive(Clone, Copy, Default)]
pub struct WeightedTimer {
    pub min: i32,
    pub max: i32,
    pub weights: [u8; 4],
}

fn pick_weight(weights: [u8; 4], mut total: u32, draw: u32) -> Option<u32> {
    let sample = ((u64::from(draw) * u64::from(total)) >> 32) as u32;
    for (index, weight) in weights.into_iter().enumerate().rev() {
        total -= u32::from(weight);
        if sample >= total {
            return Some(index as u32);
        }
    }
    None
}

impl WeightedTimer {
    pub fn advance(&self, left: &mut i32, step: i32, stream: &mut EngineRandom, table: &RandomTable) -> Option<u32> {
        if self.max == 0 {
            return None;
        }
        if *left <= 0 {
            *left = stream.random_fixed(table, self.min, self.max);
            return None;
        }
        *left = left.wrapping_sub(step);
        if *left > 0 {
            return None;
        }
        let total = self.weights.into_iter().map(u32::from).sum();
        let draw = if total > 0 { stream.next(table) } else { 0 };
        pick_weight(self.weights, total, draw)
    }
}

/// The engine calls.
pub trait TimerHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn write_u32(&mut self, at: u64, value: u32);
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0xb61e60(stream)`: the RNG stream.
    fn fb61e60(&mut self, stream: u32) -> u64;
    /// `0x1f1d4e0(&out, min, max, stream)`: `RandomFixed` ([`crate::random`]); the address of the result.
    fn f1f1d4e0(&mut self, out: u64, min: u32, max: u32, stream: u64) -> u64;
    /// `0x1f1cf40(stream)`: a stream step ([`crate::random`]).
    fn f1f1cf40(&mut self, stream: u64) -> u32;
    /// `0xb17a60(clock, &out)`: the step's time; the address of the result.
    fn fb17a60(&mut self, clock: u64, out: u64) -> u64;
}

/// `0x978e70(config, clock, &timer, &out)`: false when the config's `+4` is 0. A timer at 0 or below gets
/// `RandomFixed(+8, +4)` of stream 12 (false). Otherwise the step's time (`0xb17a60(clock)`) is taken off it; while
/// above 0, false. At 0 or below: of the weights `+0..+4` (bytes, total `t`), a draw `r = step * t >> 32` (0 when
/// `t` is 0) picks the last index `i` (from 3 down) whose weights `+0..=i` sum above `r`: `out = i`, true; none, false.
pub fn timer_pick<H: TimerHost>(h: &mut H, config: u64, clock: u64, timer_at: u64, out_at: u64) -> bool {
    // 0x978e83 / 0x978e9c: config max and min. 0x978e96: signed timer dword.
    let max = h.read_u32(config + 4);
    if max == 0 {
        return false;
    }
    if h.read_u32(timer_at) as i32 <= 0 {
        let min = h.read_u32(config + 8);
        let stream = h.fb61e60(TIMER_STREAM);
        let out = h.local(4);
        let at = h.f1f1d4e0(out, min, max, stream);
        let v = h.read_u32(at);
        h.write_u32(timer_at, v);
        return false;
    }
    let tmp = h.local(4);
    let at = h.fb17a60(clock, tmp);
    let dt = h.read_u32(at);
    let left = h.read_u32(timer_at).wrapping_sub(dt);
    h.write_u32(timer_at, left);
    if h.read_u32(timer_at) as i32 > 0 {
        return false;
    }
    // 0x978eee..0x978efe and 0x978f38: four byte weights at config +0..+3.
    let weights = std::array::from_fn(|i| h.read_u8(config + i as u64));
    let total = weights.into_iter().map(u32::from).sum::<u32>();
    let draw = if total != 0 {
        let stream = h.fb61e60(TIMER_STREAM);
        h.f1f1cf40(stream)
    } else {
        0
    };
    if let Some(index) = pick_weight(weights, total, draw) {
        h.write_u32(out_at, index);
        true
    } else {
        false
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const CONFIG: u64 = 0x1000;
    const TIMER: u64 = 0x2000;
    const OUT: u64 = 0x2100;
    const TIME: u64 = 0x3000;
    const DRAW: u64 = 0x3100;

    struct Timers {
        r: Option<Recorder>,
        memory: HashMap<u64, u32>,
        locals: u64,
        step: u32,
    }

    impl TimerHost for Timers {
        fn read_u8(&mut self, at: u64) -> u8 {
            *self.memory.get(&at).unwrap_or(&1) as u8
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            *self.memory.get(&at).unwrap_or(&0)
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            self.memory.insert(at, value);
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn fb61e60(&mut self, _: u32) -> u64 {
            if let Some(r) = &mut self.r {
                let site = if r.calls.iter().any(|c| c.1 == 0xb17a60) { 0x978f0f } else { 0x978ea9 };
                r.call(site, 0xb61e60);
            }
            0
        }
        fn f1f1d4e0(&mut self, _: u64, _: u32, _: u32, _: u64) -> u64 {
            if let Some(r) = &mut self.r {
                r.call(0x978ebb, 0x1f1d4e0);
            }
            self.memory.insert(DRAW, 7);
            DRAW
        }
        fn f1f1cf40(&mut self, _: u64) -> u32 {
            if let Some(r) = &mut self.r {
                r.call(0x978f17, 0x1f1cf40);
            }
            self.step
        }
        fn fb17a60(&mut self, _: u64, _: u64) -> u64 {
            if let Some(r) = &mut self.r {
                r.call(0x978ee3, 0xb17a60);
            }
            TIME
        }
    }

    pub(crate) fn check_timer(run: &Run) {
        let r = Recorder::new(run);
        let has = |site: u32| r.traced.iter().any(|c| c.0 == site);
        let mut memory = HashMap::new();
        // no calls: no config time; the clock taken: a running timer; the pick: the step reaches it
        memory.insert(CONFIG + 4, !r.traced.is_empty() as u32);
        memory.insert(TIMER, if has(0x978ee3) { 5 } else { 0 });
        memory.insert(TIME, if has(0x978f0f) { 5 } else { 1 });
        let mut t = Timers { r: Some(r), memory, locals: 0x10_0000, step: 0 };
        timer_pick(&mut t, CONFIG, 0, TIMER, OUT);
        t.r.unwrap().check();
    }

    #[test]
    fn timers_in_the_trace_format() {
        check_timer(&parse("call 1 0 978e70 9992f6\n", None)[0]);
        check_timer(&parse("call 1 0 978e70 9992f6 978ee3:b17a60\n", None)[0]);
        check_timer(&parse("call 1 0 978e70 9992f6 978ea9:b61e60 978ebb:1f1d4e0\n", None)[0]);
        check_timer(&parse("call 1 0 978e70 9992f6 978ee3:b17a60 978f0f:b61e60 978f17:1f1cf40\n", None)[0]);
    }

    #[test]
    fn the_weighted_pick() {
        // weights 1, 0, 2, 1 (total 4): r = step * 4 >> 32; r 0 -> 0, 1 -> 2, 2 -> 2, 3 -> 3
        for (step, want) in [(0u32, 0u32), (0x4000_0000, 2), (0x8000_0000, 2), (0xc000_0000, 3)] {
            let mut memory = HashMap::from([(CONFIG, 1), (CONFIG + 1, 0), (CONFIG + 2, 2), (CONFIG + 3, 1)]);
            memory.insert(CONFIG + 4, 10);
            memory.insert(TIMER, 1);
            memory.insert(TIME, 1);
            let mut t = Timers { r: None, memory, locals: 0x10_0000, step };
            assert!(timer_pick(&mut t, CONFIG, 0, TIMER, OUT));
            assert_eq!(t.memory[&OUT], want, "step {step:x}");
        }
        // a new time from RandomFixed
        let mut t = Timers { r: None, memory: HashMap::from([(CONFIG + 4, 10)]), locals: 0x10_0000, step: 0 };
        assert!(!timer_pick(&mut t, CONFIG, 0, TIMER, OUT));
        assert_eq!(t.memory[&TIMER], 7);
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
