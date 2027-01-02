//! The unit's components step `0x9b6860` (Base98785), called by the unit update ([`crate::unit_update`],
//! `0x99920f`): the head order's ability check `0x9b5370` / `0xb8a5f0`, the step `0x9b5c70` and the tick of every
//! active ability: `0xaa6420` walks the 64-bit active mask and calls each ability's `vt + 0xb0` (`0xb927f0` attack,
//! `0xbc97e0`, `0xc06e00` in the trace). The abilities' own ticks stay behind [`ComponentsHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources: machine code of `0x9b6860..0x9b6954`, `0xaa6420..0xaa6594` and the head of
//! `0x9b5c70` (`decomp/scripts/dis_func.py`); checked call by call on all 2831 component steps of loops 1000-1019 of
//! snapshot_07 (`full_trace_tree.py --fixtures .. --watch 9b6860,9b5c70,aa6420`, `tests::check_*`).
//!
//! Unit data: `+0x140` the ability list word (bit 0: the list exists, bit 1: no check needed; `& ~3` = the list:
//! `+0x58` the active mask (u64), `+0x68` the abilities, 8 bytes each, one per mask bit).
//!
//! `0x9b5c70` is ported up to its first exits: every step of the window left there (no call after `0x1ce6180`);
//! the rest of its body (`0x9bad60`, the point decoders, the grid queries `0x9aa3d0` / `0x9aa5d0`, ..) was not run
//! in the window and stays behind [`ComponentsHost::step_body`] until a trace shows it.

/// The abilities' calls `vt + 0xb0` of `0xaa6420` in mask order: the indices of the set bits, lowest first (the code
/// shifts its local copy of the 8 mask bytes right by one bit per ability, byte by byte, and stops when it is 0).
pub fn active_indices(mask: u64) -> impl Iterator<Item = usize> {
    (0..64).filter(move |i| mask >> i & 1 != 0)
}

/// The engine as the components step sees it.
pub trait ComponentsHost {
    type Unit: Copy;

    fn u8_at(&mut self, unit: Self::Unit, offset: u32) -> u8;
    /// `[([unit + link] & ~0x1f) + offset]` (a byte).
    fn link_object_u8(&mut self, unit: Self::Unit, link: u32, offset: u32) -> u8;
    /// `0xaa4d20(unit + 0x140, 1)` != 0.
    fn ability_list_ready(&mut self, unit: Self::Unit) -> bool;
    /// `0x9961b0(unit) & 7`.
    fn state_9961b0(&mut self, unit: Self::Unit) -> u8;
    /// `0x9b5370(unit, head order or 0, 0, 0)`: the ability the head order needs to be checked against (0 = none).
    fn order_ability(&mut self, unit: Self::Unit) -> bool;
    /// `0xb8a5f0(unit, ability)`.
    fn order_ability_check(&mut self, unit: Self::Unit);
    /// The active mask `[([unit + 0x140] & ~3) + 0x58]`.
    fn active_mask(&mut self, unit: Self::Unit) -> u64;
    /// Ability `index` (`[list + 0x68 + 8 * index]`): its `vt + 0xb0`.
    fn ability_tick(&mut self, unit: Self::Unit, index: usize);

    // 0x9b5c70
    /// `0x1ce6180(unit)` != 0.
    fn step_1ce6180(&mut self, unit: Self::Unit) -> bool;
    /// The record of the unit's link (`+0x20` with `+0x3a & 4`, else `+0x18`): `[[link] + 0x70][link & 0x1f]`, its
    /// `+0x108` (pointer) -> `[p + 0x18]` or, for 0, the default `[0x2f2f7d0]` (u32).
    fn step_count(&mut self, unit: Self::Unit) -> u32;
    /// `unit + 0x218`: `Some(+0x50 & 1)` of the object, `None` for 0.
    fn step_object_flag(&mut self, unit: Self::Unit) -> Option<bool>;
    /// The rest of `0x9b5c70` from `0x9b5d11` (not ported: not run in the traced window).
    fn step_body(&mut self, unit: Self::Unit);
}

/// `0x9b5c70` up to its first exits.
pub fn step_9b5c70<H: ComponentsHost>(host: &mut H, u: H::Unit) {
    if host.step_1ce6180(u) {
        return;
    }
    if host.step_count(u) < 4 {
        return;
    }
    if host.step_object_flag(u) == Some(true) {
        return;
    }
    host.step_body(u);
}

/// The whole components step `0x9b6860`.
pub fn components_step<H: ComponentsHost>(host: &mut H, u: H::Unit) {
    'check: {
        if (host.u8_at(u, 0x140) >> 1) & 1 == 0 && !host.ability_list_ready(u) {
            break 'check;
        }
        let link = if host.u8_at(u, 0x3a) & 4 != 0 { 0x20 } else { 0x18 };
        if host.link_object_u8(u, link, 0xe0) & 0x40 != 0 {
            break 'check;
        }
        if host.u8_at(u, 0x50) as i8 <= 0 && host.state_9961b0(u) & 7 != 0 {
            break 'check;
        }
        if host.order_ability(u) {
            host.order_ability_check(u);
        }
    }
    step_9b5c70(host, u);
    if host.u8_at(u, 0x140) & 1 != 0 {
        let mask = host.active_mask(u);
        if mask != 0 {
            for i in active_indices(mask) {
                host.ability_tick(u, i);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run, TracedCall};

    type Call = (u32, u32);

    #[test]
    fn mask_walk_like_0xaa6420() {
        assert_eq!(active_indices(0b1011).collect::<Vec<_>>(), [0, 1, 3]);
        assert_eq!(active_indices(1 << 63 | 1 << 8).collect::<Vec<_>>(), [8, 63]); // bit 7 of byte 0 <- bit 0 of byte 1
        assert_eq!(active_indices(0).count(), 0);
    }

    /// The recorder: the component step's own calls and those of `0xaa6420` (the abilities' `vt + 0xb0`), in order.
    struct Recorder {
        traced: Vec<Call>,
        ticks: Vec<u32>,
        calls: Vec<Call>,
    }

    impl Recorder {
        fn has(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }
    }

    impl ComponentsHost for Recorder {
        type Unit = ();
        fn u8_at(&mut self, _: (), o: u32) -> u8 {
            match o {
                // bit 1: aa4d20 not called; bit 0: the mask walk
                0x140 => (if self.has(0x9b6888) { 0 } else { 2 }) | (!self.ticks.is_empty() || self.has(0x9b6949)) as u8,
                0x3a => 0,
                0x50 => 1,
                other => panic!("field {other:x} is not read"),
            }
        }
        fn link_object_u8(&mut self, _: (), _: u32, _: u32) -> u8 {
            // 0xe0 & 0x40 stops before 0x9b5370; without aa4d20 stopping it either, 0x9b5370 is in the trace
            if self.has(0x9b68f4) || self.has(0x9b6888) { 0 } else { 0x40 }
        }
        fn ability_list_ready(&mut self, _: ()) -> bool {
            self.calls.push((0x9b6888, 0xaa4d20));
            self.has(0x9b68f4)
        }
        fn state_9961b0(&mut self, _: ()) -> u8 {
            panic!("0x9961b0 is not in the trace")
        }
        fn order_ability(&mut self, _: ()) -> bool {
            self.calls.push((0x9b68f4, 0x9b5370));
            self.has(0x9b6904)
        }
        fn order_ability_check(&mut self, _: ()) {
            self.calls.push((0x9b6904, 0xb8a5f0));
        }
        fn active_mask(&mut self, _: ()) -> u64 {
            self.calls.push((0x9b6949, 0xaa6420));
            (1u64 << self.ticks.len()) - 1
        }
        fn ability_tick(&mut self, _: (), i: usize) {
            self.calls.push((0xaa64a5, self.ticks[i]));
        }
        fn step_1ce6180(&mut self, _: ()) -> bool {
            self.calls.push((0x9b690c, 0x9b5c70));
            self.calls.push((0x9b5c8c, 0x1ce6180));
            true // the traced steps all leave before 0x9bad60; which of the three exits does not change the calls
        }
        fn step_count(&mut self, _: ()) -> u32 {
            unreachable!()
        }
        fn step_object_flag(&mut self, _: ()) -> Option<bool> {
            unreachable!()
        }
        fn step_body(&mut self, _: ()) {
            unreachable!()
        }
    }

    fn own(run: &Run, range: std::ops::Range<u32>) -> Vec<Call> {
        run.own_calls(range).into_iter().filter(|c| c.call.0 != 0).map(|c: &TracedCall| c.call).collect()
    }

    /// One traced components step replayed with the calls of its `0x9b5c70` and `0xaa6420` (the fixtures of those
    /// give them; here the step's own list holds `0x9b690c:9b5c70` / `0x9b6949:aa6420` and the recorder expands
    /// them from `ticks` - the targets `0xaa6420` called, from its own fixture line of the same order).
    pub(crate) fn check_step(run: &Run, ticks: &[u32]) {
        let mut traced = Vec::new();
        for c in own(run, 0x9b6860..0x9b6954) {
            traced.push(c);
            match c {
                (0x9b690c, 0x9b5c70) => traced.push((0x9b5c8c, 0x1ce6180)),
                (0x9b6949, 0xaa6420) => traced.extend(ticks.iter().map(|t| (0xaa64a5, *t))),
                _ => {}
            }
        }
        let mut r = Recorder { traced: traced.clone(), ticks: ticks.to_vec(), calls: Vec::new() };
        components_step(&mut r, ());
        crate::trace_fixture::assert_same_calls(&r.calls, &traced);
    }

    /// Every traced step of `0x9b6860` (`steps`) with the lists of its `0x9b5c70` (`inner`) and `0xaa6420` (`walks`)
    /// matched in order (each step makes one `0x9b5c70` and at most one `0xaa6420`).
    pub(crate) fn check_all(steps: &[Run], inner: &[Run], walks: &[Run]) -> Vec<String> {
        assert_eq!(steps.len(), inner.len(), "one 0x9b5c70 per step");
        let mut walk = walks.iter();
        let mut failures = Vec::new();
        for (step, inner) in steps.iter().zip(inner) {
            let ticks: Vec<u32> = if step.calls.iter().any(|c| c.call == (0x9b6949, 0xaa6420)) {
                walk.next().expect("an 0xaa6420 list").call_list().iter().map(|c| c.1).collect()
            } else {
                Vec::new()
            };
            let result = std::panic::catch_unwind(|| {
                assert_eq!(inner.call_list(), [(0x9b5c8c, 0x1ce6180)], "0x9b5c70 left before 0x9bad60");
                check_step(step, &ticks);
            });
            if let Err(e) = result {
                let text = e.downcast_ref::<String>().cloned().unwrap_or_default();
                failures.push(format!("loop {}: {text}", step.loop_));
            }
        }
        assert!(walk.next().is_none(), "every 0xaa6420 list belongs to a step");
        failures
    }

    #[test]
    fn steps_in_the_trace_format() {
        let steps = parse("call 1 0 9b6860 999214 9b6888:aa4d20 9b690c:9b5c70\n\
                           call 1 0 9b6860 999214 9b68f4:9b5370 9b690c:9b5c70 9b6949:aa6420:R\n\
                           call 1 0 9b6860 999214 9b690c:9b5c70\n", None);
        let inner = parse("call 1 0 9b5c70 9b690c 9b5c8c:1ce6180\n".repeat(3).as_str(), None);
        let walks = parse("call 1 0 aa6420 9b6949 aa64a5:c06e00 aa64a5:b927f0:R\n", None);
        assert!(check_all(&steps, &inner, &walks).is_empty());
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
