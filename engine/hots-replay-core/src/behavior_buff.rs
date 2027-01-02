//! `CBehaviorBuff` (behavior class 3): the creation of a buff stack `0xc1adf0`, up to the stack's duration - the only
//! place a buff draws the engine RNG (Base98785). Start `0xc157f0` (`vt + 0x68`) and refresh `0xc19650`
//! (`vt + 0x70`) both create one stack through it; the engine around stays behind [`BuffStackHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - machine code of `0xc1adf0`, `0x1f22b70`, `0xa58e90`, `0xc157f0`, `0xc19650` (`decomp/scripts/dis_func.py`);
//!   vtable of `CBehaviorBuff` `0x26ee7b8` (`+0x68` start, `+0x70` refresh, `+0x140` -> 3);
//! - the record layout: `catalog_schema.py`, class `CBehaviorBuff`: per-player block `Duration` +0x10, `Period`
//!   +0x14; record fields (the code reads them at the schema offset + 0x90) `BuffFlags` +0x170 (code +0x200),
//!   `MaxStackCount` +0x174 (+0x204), `MaxStackCountPerCaster` +0x178 (+0x208), `DurationOverride` +0x190 (+0x220:
//!   count, +0x230: elements of 0x20 bytes, duration +0, validator +8), `DurationRandomMin` / `Max` +0x1c4 / +0x1c8
//!   (+0x254 / +0x258), `BehaviorCategories` (CBehavior) +0xd0 (+0x160);
//! - checked on the trace of loops 8016-8025 of snapshot_07 (`snapshot_host.py --trace-region c1a000:c1c000`,
//!   `decomp/scripts/call_fixture.py --entry c1adf0`, sample `testdata/buff_stack_98785_snapshot07.txt`): 63 stacks
//!   (21 from starts, 42 from refreshes), each with exactly one RNG draw, at `0x1f22b70` after `0xb61e60(3)`.

use crate::random::{EngineRandom, RandomTable};

/// Engine stream of the duration draw (`0xb61e60(3)` at `0xc1b0c7`).
pub const BUFF_DURATION_STREAM: usize = 3;

/// `0xc1adf0`'s fourth argument: 2 from the start (`0xc15c55`), 3 from the refresh (`0xc19860`).
pub const STACK_FROM_START: u32 = 2;
pub const STACK_FROM_REFRESH: u32 = 3;

/// `CGameTime` 1.0 / the factor 1.0 of the duration modifiers (20.12 fixed).
pub const ONE: i32 = 0x1000;

/// The duration before the draw: the first `DurationOverride` element whose validator passes (`0xa25bf0` gives code 0,
/// checked in order inside a context `0xa24540`), else the block's `Duration`.
pub fn duration_base(duration: i32, overrides: impl IntoIterator<Item = (i32, bool)>) -> i32 {
    overrides.into_iter().find(|o| o.1).map_or(duration, |o| o.0)
}

/// `0x1f22b70(&[min, max], &out, stream)`: `min + ((r & 0xfff) * (max - min)) >> 12` - the instructions of Galaxy
/// `RandomFixed` (`0x1f1d4e0`), [`EngineRandom::random_fixed`]. One draw, also when `min == max`.
pub fn random_duration(stream: &mut EngineRandom, table: &RandomTable, min: i32, max: i32) -> i32 {
    stream.random_fixed(table, min, max)
}

/// `0xc1b12f..0xc1b154`: `((random + base) * max(ONE + a + b, 0)) >> 12`, negative -> 0; `a`, `b`: the sums of the
/// duration modifiers (`0xa58e90`, query type 0xc), 0 when the unit's list has none (`[list + 0xc] & 0x80` clear).
pub fn stack_duration(base: i32, random: i32, modifiers: (i32, i32)) -> i32 {
    let factor = modifiers.1.wrapping_add(ONE).wrapping_add(modifiers.0);
    let factor = if factor < 0 { 0 } else { factor };
    let total = random.wrapping_add(base);
    let scaled = ((i64::from(factor) * i64::from(total)) >> 12) as i32;
    scaled.max(0)
}

/// What the stack creation asks of the engine, in the order of the code (calls named by the address they stand for).
pub trait BuffStackHost {
    /// `0x63f900([caster] + 0x238)` + `0x201da10`: the buff's record for the caster's player; `0xa3f500(unit,
    /// &record)`: the stack's start time (stack `+0x48`, and `+0x44` when the block's byte `+0x1757` is set;
    /// `0xc175a0` when it is not 0 - never in the trace).
    fn owner(&mut self);
    /// The stack's effect instance (stack `+0x28`): a copy (`0x9b3010`) when the instance has no `+8` and has
    /// `+0x198`, else a new one (`0xa1e580` / `0x9b2f70` / `0x9b2ea0`, `0x201d800` + `0xa22cf0`); then `+0x26c` + 1,
    /// `0x63ef50`, `0xa23630`, `0xa23e10(instance, record + 0x210)` (stack `+0x30`).
    fn instance(&mut self);
    /// The block's `Duration` and the `DurationOverride` elements with their validators' verdicts (`0xa24540`,
    /// `0xa25bf0` per element until one passes, `0x646570` / `0x1a21c20` / `0x9b30b0` / `0x9b2ea0`).
    fn duration(&mut self) -> i32;
    fn overrides(&mut self) -> Vec<(i32, bool)>;
    /// `DurationRandomMin` / `Max`; the draw itself (`0xb61e60(3)` + `0x1f22b70`, [`random_duration`]).
    fn random_range(&mut self) -> (i32, i32);
    fn draw(&mut self, min: i32, max: i32) -> i32;
    /// `0xa58e90(unit + 0x148, {0xc, 0, BehaviorCategories})` when `[unit + 0x148 + 0xc] & 0x80`: the two sums.
    fn modifiers(&mut self) -> Option<(i32, i32)>;
    /// Stack `+0x20` and `+0x38` = the duration; then the rest of `0xc1adf0` (`0x9961d0` onwards: owner player,
    /// stack counts `+0xd0` / `+0xf4`, `0xc16f60` for the first stack, actor messages, `0xc1d880`, `0xc1b620`).
    fn store(&mut self, duration: i32);
}

/// `0xc1adf0(buff, stack, instance, from)`: the stack's duration (the part before `0x9961d0`).
pub fn create_stack<H: BuffStackHost>(host: &mut H) -> i32 {
    host.owner();
    host.instance();
    let duration = host.duration();
    let base = duration_base(duration, host.overrides());
    let (min, max) = host.random_range();
    let random = host.draw(min, max);
    let modifiers = host.modifiers().unwrap_or((0, 0));
    let total = stack_duration(base, random, modifiers);
    host.store(total);
    total
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn duration_like_the_code() {
        assert_eq!(stack_duration(0x2000, 0, (0, 0)), 0x2000);
        assert_eq!(stack_duration(0x2000, 0x800, (0, 0)), 0x2800);
        assert_eq!(stack_duration(0x2000, 0, (-0x800, 0)), 0x1000); // factor 0.5
        assert_eq!(stack_duration(0x2000, 0, (-0x1800, 0)), 0); // factor below 0: 0
        assert_eq!(stack_duration(-0x10, 0, (0, 0)), 0); // negative: 0
        assert_eq!(stack_duration(3, 0, (0x800, 0)), 4); // (3 * 0x1800) >> 12 = 4 (floor)
        assert_eq!(stack_duration(0x7fff_0000, 0x1_0000, (0, 0x1000)), 0); // wraps like the 32-bit add, then < 0
        assert_eq!(duration_base(7, [(1, false), (2, true), (3, true)]), 2);
        assert_eq!(duration_base(7, []), 7);
    }

    #[test]
    fn draw_like_0x1f22b70() {
        let table = RandomTable::from_words(std::array::from_fn(|i| (i as u32).wrapping_mul(0x9e37_79b9)));
        let mut a = EngineRandom::seeded(12345);
        let mut b = a;
        for (min, max) in [(0, 0), (0, 0x3000), (0x1000, 0x800), (-0x2000, 0x2000)] {
            let r = u64::from(b.next(&table) & 0xfff) as i64;
            let expect = ((r * i64::from(max - min)) >> 12) as i32 + min;
            assert_eq!(random_duration(&mut a, &table, min, max), expect);
        }
        assert_eq!(a, b); // one draw each, also for an empty range
    }

    use crate::trace_fixture::{parse, Run};

    struct Recorder {
        traced: Vec<(u32, u32)>,
        calls: Vec<(u32, u32)>,
    }

    impl Recorder {
        fn has(&self, c: (u32, u32)) -> bool {
            self.traced.contains(&c)
        }
    }

    impl BuffStackHost for Recorder {
        fn owner(&mut self) {
            self.calls.extend([(0xc1ae9f, 0x63f900), (0xc1aeb6, 0x201da10), (0xc1aec8, 0xa3f500)]);
        }
        fn instance(&mut self) {
            if self.has((0xc1af43, 0x9b3010)) {
                self.calls.push((0xc1af43, 0x9b3010));
            } else {
                self.calls.extend([(0xc1af55, 0xa1e580), (0xc1af60, 0x9b2f70), (0xc1af69, 0x9b2ea0),
                                   (0xc1af7f, 0x201d800), (0xc1af8a, 0xa22cf0)]);
            }
            self.calls.extend([(0xc1afa8, 0x63ef50), (0xc1afb7, 0xa23630), (0xc1afd4, 0xa23e10)]);
        }
        fn duration(&mut self) -> i32 {
            0x1000
        }
        fn overrides(&mut self) -> Vec<(i32, bool)> {
            assert!(!self.has((0xc1b061, 0xa25bf0)), "DurationOverride is not in the trace");
            Vec::new()
        }
        fn random_range(&mut self) -> (i32, i32) {
            (0, 0)
        }
        fn draw(&mut self, _: i32, _: i32) -> i32 {
            self.calls.extend([(0xc1b0cc, 0xb61e60), (0xc1b0e0, 0x1f22b70)]);
            0
        }
        fn modifiers(&mut self) -> Option<(i32, i32)> {
            assert!(!self.has((0xc1b129, 0xa58e90)), "duration modifiers are not in the trace");
            None
        }
        fn store(&mut self, _: i32) {
            // the rest of 0xc1adf0 stays with the engine: taken over from the trace as it is
            let from = self.traced.iter().position(|c| *c == (0xc1b174, 0x9961d0)).expect("0x9961d0");
            self.calls.extend_from_slice(&self.traced[from..]);
        }
    }

    /// One traced `0xc1adf0` replayed up to the duration (panics on a mismatch). In the ported part the RNG moves
    /// only in the draw `0x1f22b70` right after `0xb61e60(3)`.
    pub(crate) fn check_stack(run: &Run) {
        let traced = run.call_list();
        let mut host = Recorder { traced: traced.clone(), calls: Vec::new() };
        create_stack(&mut host);
        crate::trace_fixture::assert_same_calls(&host.calls, &traced);
        let tail = traced.iter().position(|c| *c == (0xc1b174, 0x9961d0)).unwrap();
        let changed: Vec<_> = run.calls[..tail].iter().filter(|c| c.rng).map(|c| c.call).collect();
        assert!(changed.iter().all(|c| *c == (0xc1b0e0, 0x1f22b70)), "RNG changed by {changed:x?}, loop {}", run.loop_);
    }

    #[test]
    fn stacks_match_the_traced_loops() {
        let runs = parse(include_str!("../testdata/buff_stack_98785_snapshot07.txt"), Some("stack"));
        assert_eq!(runs.len(), 63);
        let from_start = runs.iter().filter(|r| r.caller == 0xc15c5a).count();
        let from_refresh = runs.iter().filter(|r| r.caller == 0xc19865).count();
        assert_eq!((from_start, from_refresh), (21, 42));
        for run in &runs {
            check_stack(run);
            // one RNG change per stack, in 0x1f22b70 right after 0xb61e60(3)
            let changed: Vec<_> = run.calls.iter().filter(|c| c.rng).map(|c| c.call).collect();
            assert_eq!(changed, [(0xc1b0e0, 0x1f22b70)], "loop {}", run.loop_);
        }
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
