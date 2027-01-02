//! The unit update `0x999160` (Base98785), called by the unit pass ([`crate::unit_pass`], walk 2) for every unit
//! whose time has come: the life timers, the fixed chain of component updates, the order queue's answer and the idle
//! timer, then the tail call `0xaac220`. The functions it calls stay behind [`UnitUpdateHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources: machine code of `0x999160..0x999336` (`decomp/scripts/dis_func.py`); the
//! earlier byte-by-byte model `decomp/scripts/update_model.py` (same flags and timers, checked on the unit bytes
//! around every call); checked call by call on all 2831 updates of loops 1000-1019 of snapshot_07
//! (`full_trace_tree.py --fixtures .. --watch 999160`, `tests::check_update`).
//!
//! Order:
//! 1. `+0x42 |= 8`, `+0x43 &= ~2`;
//! 2. `+0x42 & 0x40`: `+0x2a0 += dt` and `+0x3b & 8`: `+0x2a4 += dt` ([`life_timer`]; `dt` = `*0xb17a60(unit +
//!    0x294)`, read anew for each);
//! 3. `0xb89670`, `0xb79f80` (unless `+0x38 & 0x40`), `0x99a660(unit, 0)`, `0x99ee80`, `0xb8df50`, `0x9b6860`,
//!    `0xa5a570(unit + 0x148)` (the behaviors), `0x9bbd70` (unless `+0x3b & 0x20`; when it gives 0:
//!    `0xb774f0(unit, unit)`), `0xb8c760` (the order queue);
//! 4. the head order `[unit + 0x130]` (object = `([head] & ~1) - 8`) answers `vt + 0x70` (`0xb18c70` for every
//!    order class in the trace); 0 -> step 6;
//! 5. unless `+0x39 & 6`: with `+0x4c > 0`, `+0x3c & 0x10` or `+0x41 & 0x10` -> step 6; otherwise with `+0x5b > 0`,
//!    no `+0x14f & 2` and bit 9 of `0x9bad60(unit) + 0x40`: the idle timer `0x978e70(link + 0x848, unit + 0x294,
//!    unit + 0x90, &out)` (link `+0x20` with `+0x39 & 0x40`, else `+0x18`), when it fires `0x992b20(unit, out)`;
//!    then the end;
//! 6. unless `+0x39 & 6`: `+0x90 = 0`;
//! 7. `jmp 0xaac220(unit)`.

/// `0x999191..0x9991a5`: `timer + (dt << 8 >> 12)` in 64 bits, the low 32 bits; a negative sum becomes `0x7fffffff`.
pub fn life_timer(timer: i32, dt: i32) -> i32 {
    let add = ((i64::from(dt) << 8) >> 12) as i32;
    let sum = add.wrapping_add(timer);
    if sum < 0 { i32::MAX } else { sum }
}

/// The engine as the update sees it (unit fields by offset, read when the machine code reads them).
pub trait UnitUpdateHost {
    type Unit: Copy;

    fn u8_at(&mut self, unit: Self::Unit, offset: u32) -> u8;
    fn set_u8_at(&mut self, unit: Self::Unit, offset: u32, value: u8);
    fn i32_at(&mut self, unit: Self::Unit, offset: u32) -> i32;
    fn set_i32_at(&mut self, unit: Self::Unit, offset: u32, value: i32);

    /// `*0xb17a60(unit + 0x294, tmp)` (the call at `0x99918c` / `0x9991bd`).
    fn step_time(&mut self, unit: Self::Unit, second: bool) -> i32;
    fn b89670(&mut self, unit: Self::Unit);
    fn movement_state(&mut self, unit: Self::Unit); // 0xb79f80
    fn b99a660(&mut self, unit: Self::Unit); // 0x99a660(unit, 0)
    fn b99ee80(&mut self, unit: Self::Unit);
    fn b8df50(&mut self, unit: Self::Unit);
    fn components(&mut self, unit: Self::Unit); // 0x9b6860
    fn behaviors(&mut self, unit: Self::Unit); // 0xa5a570(unit + 0x148)
    fn b9bbd70(&mut self, unit: Self::Unit) -> bool;
    fn b774f0(&mut self, unit: Self::Unit);
    fn order_queue(&mut self, unit: Self::Unit); // 0xb8c760
    /// The head order's `vt + 0x70`; `None` = no order (`[unit + 0x130] == 0`).
    fn head_order_answer(&mut self, unit: Self::Unit) -> Option<bool>;
    /// Bit 9 of `[0x9bad60(unit) + 0x40]`.
    fn idle_allowed(&mut self, unit: Self::Unit) -> bool;
    /// `0x978e70(link + 0x848, unit + 0x294, unit + 0x90, &out)`: `Some(out)` when it fires.
    fn idle_timer(&mut self, unit: Self::Unit, link: u32) -> Option<i32>;
    fn idle_fire(&mut self, unit: Self::Unit, value: i32); // 0x992b20
    fn tail(&mut self, unit: Self::Unit); // jmp 0xaac220
}

/// The whole update `0x999160`.
pub fn update_unit<H: UnitUpdateHost>(host: &mut H, u: H::Unit) {
    let f42 = host.u8_at(u, 0x42) | 8;
    host.set_u8_at(u, 0x42, f42);
    let f43 = host.u8_at(u, 0x43) & !2;
    host.set_u8_at(u, 0x43, f43);
    if host.u8_at(u, 0x42) & 0x40 != 0 {
        let dt = host.step_time(u, false);
        let t = life_timer(host.i32_at(u, 0x2a0), dt);
        host.set_i32_at(u, 0x2a0, t);
    }
    if host.u8_at(u, 0x3b) & 8 != 0 {
        let dt = host.step_time(u, true);
        let t = life_timer(host.i32_at(u, 0x2a4), dt);
        host.set_i32_at(u, 0x2a4, t);
    }
    host.b89670(u);
    if host.u8_at(u, 0x38) & 0x40 == 0 {
        host.movement_state(u);
    }
    host.b99a660(u);
    host.b99ee80(u);
    host.b8df50(u);
    host.components(u);
    host.behaviors(u);
    if host.u8_at(u, 0x3b) & 0x20 == 0 && !host.b9bbd70(u) {
        host.b774f0(u);
    }
    host.order_queue(u);

    let clear = 'idle: {
        if host.head_order_answer(u) == Some(false) {
            break 'idle true;
        }
        if host.u8_at(u, 0x39) & 6 != 0 {
            break 'idle false;
        }
        if host.u8_at(u, 0x4c) as i8 > 0 || host.u8_at(u, 0x3c) & 0x10 != 0 || host.u8_at(u, 0x41) & 0x10 != 0 {
            break 'idle true;
        }
        if host.u8_at(u, 0x5b) as i8 <= 0 || host.u8_at(u, 0x14f) & 2 != 0 || !host.idle_allowed(u) {
            break 'idle false;
        }
        let link = if host.u8_at(u, 0x39) & 0x40 != 0 { 0x20 } else { 0x18 };
        if let Some(value) = host.idle_timer(u, link) {
            host.idle_fire(u, value);
        }
        false
    };
    if clear && host.u8_at(u, 0x39) & 6 == 0 {
        host.set_i32_at(u, 0x90, 0);
    }
    host.tail(u);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run};

    type Call = (u32, u32);

    #[test]
    fn life_timer_like_the_code() {
        assert_eq!(life_timer(100, 0x1000), 100 + 0x100); // (0x1000 << 8) >> 12
        assert_eq!(life_timer(0, 0x10), 1);
        assert_eq!(life_timer(0, 0xf), 0); // floors
        assert_eq!(life_timer(0x7fff_ff00, 0x2000), i32::MAX); // overflow: negative -> max
        assert_eq!(life_timer(-5, 0), i32::MAX); // a negative sum is max as well
    }

    // Call-by-call check: the recorder answers the update's tests from the traced calls of the same update.
    struct Recorder {
        traced: Vec<Call>,
        calls: Vec<Call>,
    }

    impl Recorder {
        fn has(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }
    }

    impl UnitUpdateHost for Recorder {
        type Unit = ();
        fn u8_at(&mut self, _: (), o: u32) -> u8 {
            match o {
                0x42 => if self.has(0x999191) { 0x40 } else { 0 },
                0x3b => (if self.has(0x9991c2) { 8 } else { 0 }) | (if self.has(0x99922e) { 0 } else { 0x20 }),
                0x38 => if self.has(0x9991f2) { 0 } else { 0x40 },
                0x43 | 0x39 | 0x4c | 0x3c | 0x41 | 0x14f => 0,
                0x5b => self.has(0x9992b3) as u8,
                other => panic!("field {other:x} is not read"),
            }
        }
        fn set_u8_at(&mut self, _: (), _: u32, _: u8) {}
        fn i32_at(&mut self, _: (), _: u32) -> i32 {
            0
        }
        fn set_i32_at(&mut self, _: (), _: u32, _: i32) {}
        fn step_time(&mut self, _: (), second: bool) -> i32 {
            self.calls.push((if second { 0x9991c2 } else { 0x999191 }, 0xb17a60));
            0
        }
        fn b89670(&mut self, _: ()) {
            self.calls.push((0x9991e4, 0xb89670));
        }
        fn movement_state(&mut self, _: ()) {
            self.calls.push((0x9991f2, 0xb79f80));
        }
        fn b99a660(&mut self, _: ()) {
            self.calls.push((0x9991fc, 0x99a660));
        }
        fn b99ee80(&mut self, _: ()) {
            self.calls.push((0x999204, 0x99ee80));
        }
        fn b8df50(&mut self, _: ()) {
            self.calls.push((0x99920c, 0xb8df50));
        }
        fn components(&mut self, _: ()) {
            self.calls.push((0x999214, 0x9b6860));
        }
        fn behaviors(&mut self, _: ()) {
            self.calls.push((0x999220, 0xa5a570));
        }
        fn b9bbd70(&mut self, _: ()) -> bool {
            self.calls.push((0x99922e, 0x9bbd70));
            !self.has(0x99923d)
        }
        fn b774f0(&mut self, _: ()) {
            self.calls.push((0x99923d, 0xb774f0));
        }
        fn order_queue(&mut self, _: ()) {
            self.calls.push((0x999245, 0xb8c760));
        }
        fn head_order_answer(&mut self, _: ()) -> Option<bool> {
            let call = self.traced.iter().copied().find(|c| c.0 == 0x999268)?; // vt + 0x70 of the order class
            self.calls.push(call);
            Some(self.has(0x9992b3))
        }
        fn idle_allowed(&mut self, _: ()) -> bool {
            self.calls.push((0x9992b3, 0x9bad60));
            self.has(0x9992f6)
        }
        fn idle_timer(&mut self, _: (), _: u32) -> Option<i32> {
            self.calls.push((0x9992f6, 0x978e70));
            self.has(0x999306).then_some(0)
        }
        fn idle_fire(&mut self, _: (), _: i32) {
            self.calls.push((0x999306, 0x992b20));
        }
        fn tail(&mut self, _: ()) {} // 0xaac220: a jump, its return address is the pass's (checked there)
    }

    /// One traced update replayed (panics on a mismatch).
    pub(crate) fn check_update(run: &Run) {
        let traced: Vec<Call> =
            run.own_calls(0x999160..0x999336).into_iter().filter(|c| c.call.0 != 0).map(|c| c.call).collect();
        let mut r = Recorder { traced: traced.clone(), calls: Vec::new() };
        update_unit(&mut r, ());
        crate::trace_fixture::assert_same_calls(&r.calls, &traced);
    }

    #[test]
    fn updates_in_the_trace_format() {
        let text = "call 1 0 999160 0 9991e4:b89670 9991fc:99a660 999204:99ee80 99920c:b8df50 999214:9b6860 \
                    999220:a5a570 99922e:9bbd70 99923d:b774f0 999245:b8c760 9992b3:9bad60 9992f6:978e70 \
                    999306:992b20:R\n\
                    call 1 0 999160 0 999191:b17a60 9991c2:b17a60 9991e4:b89670 9991f2:b79f80 9991fc:99a660 \
                    999204:99ee80 99920c:b8df50 999214:9b6860 999220:a5a570 99922e:9bbd70 99923d:b774f0 \
                    999245:b8c760 999268:b18c70\n";
        for run in parse(text, None) {
            check_update(&run);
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
