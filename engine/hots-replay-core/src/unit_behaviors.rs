//! The pass over a unit's behaviors in the unit update (Base98785): `0xa5a570(unit)` ([`behaviors_pass`]), called by
//! `0x999160` ([`crate::unit_update`]). Two walks of the list at `[unit + 0x18]` with the list iterator `0xb9c050` /
//! `0xb9c140` / `0xb9c0b0`: the behaviors whose time `+0x18` has come (`<= 0x980420()`) get their virtual `+0x130`
//! (`CBehaviorBuff`: `0xc1c7a0`), then every behavior its virtual `+0x90`, and those with `+0x78` bit 1 are taken off
//! (`0xb9be90`, `0xa95f90`).
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xa5a570..0xa5a672`).

/// The engine calls. The iterator is a local `{unit, node, index (u8), u8}` (`0x18` bytes).
pub trait BehaviorsHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u64(&mut self, at: u64, value: u64);
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0xb9c050(&it)`: the first behavior; `0xb9c140(&it)`, `0xb9c0b0(&it)`: the next; `0xb9be90(&it)`.
    fn fb9c050(&mut self, it: u64);
    fn fb9c140(&mut self, it: u64);
    fn fb9c0b0(&mut self, it: u64);
    fn fb9be90(&mut self, it: u64);
    /// `0x980420()`: the game time.
    fn f980420(&mut self) -> u32;
    /// `0xa95f90(behavior)`.
    fn fa95f90(&mut self, behavior: u64);
    /// `[[object] + offset](object)`.
    fn virtual_call(&mut self, object: u64, offset: u32);
}

/// The list's first node: `[[unit + 0x18]] & ~1`, 0 without a list.
fn first_node<H: BehaviorsHost>(h: &mut H, unit: u64) -> u64 {
    let list = h.read_u64(unit + 0x18);
    if list == 0 { 0 } else { h.read_u64(list) & !1 }
}

/// `0xa5a570(unit)`: nothing without a list at `+0x18`. Walk 1 (`0xb9c050`, then `0xb9c140` after each): a behavior
/// (`[node + 8 + 8 * index]`) whose `+0x18` is not above `0x980420()` gets its virtual `+0x130`. Walk 2 (`0xb9c0b0`
/// after each): every behavior its virtual `+0x90`; with `+0x78` bit 1 then `0xb9be90(&it)`, `0xa95f90(behavior)`.
pub fn behaviors_pass<H: BehaviorsHost>(h: &mut H, unit: u64) {
    if h.read_u64(unit + 0x18) == 0 {
        return;
    }
    let it = h.local(0x18);
    h.write_u64(it, unit);
    let node = first_node(h, unit);
    h.write_u64(it + 8, node);
    h.write_u8(it + 0x10, 0);
    h.fb9c050(it);
    loop {
        let node = h.read_u64(it + 8);
        if node == 0 {
            break;
        }
        let index = h.read_u8(it + 0x10) as u64;
        let behavior = h.read_u64(node + index * 8 + 8);
        let now = h.f980420();
        if h.read_u32(behavior + 0x18) <= now {
            h.virtual_call(behavior, 0x130);
        }
        h.fb9c140(it);
    }
    h.write_u64(it, unit);
    let node = first_node(h, unit);
    h.write_u64(it + 8, node);
    h.write_u16(it + 0x10, 0);
    if node == 0 {
        return;
    }
    loop {
        let node = h.read_u64(it + 8);
        let index = h.read_u8(it + 0x10) as u64;
        let behavior = h.read_u64(node + index * 8 + 8);
        h.virtual_call(behavior, 0x90);
        if h.read_u8(behavior + 0x78) & 2 != 0 {
            h.fb9be90(it);
            h.fa95f90(behavior);
        }
        h.fb9c0b0(it);
        if h.read_u64(it + 8) == 0 {
            break;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const UNIT: u64 = 0x10_0000;
    const LIST: u64 = 0x20_0000;
    const NODE: u64 = 0x30_0000;
    const BEHAVIOR: u64 = 0x40_0000;

    struct Pass {
        r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
    }

    impl Pass {
        fn has(&self, site: u32) -> bool {
            self.r.traced.iter().any(|c| c.0 == site)
        }
        /// The iterator's node after a step: set while the trace has more behaviors of the walk.
        fn step(&mut self, it: u64, more: bool) {
            self.memory.insert(it + 8, if more { NODE } else { 0 });
        }
    }

    impl BehaviorsHost for Pass {
        fn read_u8(&mut self, at: u64) -> u8 {
            if at == BEHAVIOR + 0x78 {
                // taken off when 0xb9be90 follows the +0x90 call
                let after = self.r.traced.get(self.r.calls.len()).map(|c| c.0);
                return if after == Some(0xa5a644) { 2 } else { 0 };
            }
            *self.memory.get(&at).unwrap_or(&0) as u8
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            if at == BEHAVIOR + 0x18 {
                // its time has come when the +0x130 call follows
                return if self.r.next_is(0xa5a5e0) { 0 } else { 1 };
            }
            *self.memory.get(&at).unwrap_or(&0) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match at {
                a if a == UNIT + 0x18 => if self.r.traced.is_empty() { 0 } else { LIST },
                // the second walk's first node: there when the trace has its calls
                LIST => if self.has(0xa5a634) { NODE } else { 0 },
                a if (NODE..NODE + 0x100).contains(&a) => BEHAVIOR,
                _ => *self.memory.get(&at).unwrap_or(&0),
            }
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.memory.insert(at, value as u64);
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            self.memory.insert(at, value as u64);
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            self.memory.insert(at, value);
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn fb9c050(&mut self, it: u64) {
            self.r.call(0xa5a5ab, 0xb9c050);
            let more = self.r.next_is(0xa5a5cf);
            self.step(it, more);
        }
        fn fb9c140(&mut self, it: u64) {
            self.r.call(0xa5a5ea, 0xb9c140);
            let more = self.r.next_is(0xa5a5cf);
            self.step(it, more);
        }
        fn fb9c0b0(&mut self, it: u64) {
            self.r.call(0xa5a656, 0xb9c0b0);
            let more = self.r.next_is(0xa5a634);
            self.step(it, more);
        }
        fn fb9be90(&mut self, _: u64) {
            self.r.call(0xa5a644, 0xb9be90);
        }
        fn f980420(&mut self) -> u32 {
            self.r.call(0xa5a5cf, 0x980420);
            0
        }
        fn fa95f90(&mut self, _: u64) {
            self.r.call(0xa5a64c, 0xa95f90);
        }
        fn virtual_call(&mut self, _: u64, offset: u32) {
            self.r.virtual_call(if offset == 0x130 { 0xa5a5e0 } else { 0xa5a634 });
        }
    }

    pub(crate) fn check_behaviors_pass(run: &Run) {
        let mut p = Pass { r: Recorder::new(run), memory: HashMap::new(), locals: 0x50_0000 };
        behaviors_pass(&mut p, UNIT);
        p.r.check();
    }

    #[test]
    fn behavior_passes_in_the_trace_format() {
        check_behaviors_pass(&parse("call 1 0 a5a570 999220\n", None)[0]);
        check_behaviors_pass(&parse(
            "call 1 0 a5a570 999220 a5a5ab:b9c050 a5a5cf:980420 a5a5e0:c1c7a0 a5a5ea:b9c140 a5a5cf:980420 \
             a5a5ea:b9c140 a5a634:c147c0 a5a656:b9c0b0 a5a634:a95b80 a5a644:b9be90 a5a64c:a95f90 a5a656:b9c0b0\n",
            None,
        )[0]);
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
