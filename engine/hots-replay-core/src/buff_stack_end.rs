//! The end of a `CBehaviorBuff` stack (Base98785): `0xc1b620(behavior, stack, mode, effects, kind)`
//! ([`stack_end`]), called by the stacks taken of a refresh (`0xc19bd0`, [`crate::buff_refresh`]) and by
//! `0xc1c2f0`, `0xc1c7a0`, `0xc19a00`: the stack marked ended (`+0x4e`), the behavior's counts (`+0xd0[slot]`,
//! `+0xf4`) lowered, and the catalog object's effects run ([`crate::behavior_effect`], `0xa96180`).
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xc1b620..0xc1b9d5`).

/// The image globals passed to `0xa9bb30` before and after `0xc1a430`, and to `0xc1a430`.
pub const BEFORE_KEY: u32 = 0x37626b8;
pub const AFTER_KEY: u32 = 0x3762708;
pub const C1A430_KEY: u32 = 0x3762640;
/// The global whose object `+0x5e8` gets `0x98eb30`.
pub const OBJECT_98EB30: u32 = 0x3388b18;

/// The engine calls.
pub trait StackEndHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x16046d0(object)`: a catalog object whose count dropped to 0.
    fn f16046d0(&mut self, object: u64);
    /// `0x201da10(&handle, &level)`.
    fn f201da10(&mut self, handle_at: u64, level_at: u64);
    /// `0xc175a0(unit, value, 0, 0)`.
    fn fc175a0(&mut self, unit: u64, value: u32, a: u64, b: u64);
    /// `0x201d800(&handle, &out)`: the address of the result.
    fn f201d800(&mut self, handle_at: u64, out: u64) -> u64;
    /// `0x98eb30(object, id, 3, slot, 2, &flag)`.
    fn f98eb30(&mut self, object: u64, id: u64, a: u32, slot: u8, b: u32, flag_at: u64);
    /// `0xb22ae0(at)`.
    fn fb22ae0(&mut self, at: u64);
    /// `0x9962a0(unit, value)`.
    fn f9962a0(&mut self, unit: u64, value: u64);
    /// `0x9b2d70(at, 0, 1)`.
    fn f9b2d70(&mut self, at: u64, a: u64, b: u8);
    /// `0xa9bb30(behavior, key, at, count)`.
    fn fa9bb30(&mut self, behavior: u64, key: u64, at: u64, count: u16);
    /// `0x9b2ea0(at)`.
    fn f9b2ea0(&mut self, at: u64);
    /// `0x6c5d70(count, value, &ctx, &id)`.
    fn f6c5d70(&mut self, count: u32, value: u32, ctx_at: u64, id_at: u64);
    /// `0xc1a430(behavior, key, stack)`.
    fn fc1a430(&mut self, behavior: u64, key: u64, stack: u64);
    /// `0xc16eb0(behavior, stack)`.
    fn fc16eb0(&mut self, behavior: u64, stack: u64);
    /// `0xadcf80(&id, &value, 4, &handle, at)`.
    fn fadcf80(&mut self, id_at: u64, value_at: u64, n: u32, handle: u64, at: u64);
    /// `0xadd000(&id, 4, &handle, at)`.
    fn fadd000(&mut self, id_at: u64, n: u32, handle: u64, at: u64);
    /// `[[object] + offset](object)`.
    fn virtual_call(&mut self, object: u64, offset: u32);
    /// `0xa96180(behavior, &out, link, &ctx, value)` ([`crate::behavior_effect::behavior_effect`]).
    fn fa96180(&mut self, behavior: u64, out: u64, link: u64, ctx_at: u64, value: u16);
    /// `0xa9bcb0(behavior)` (a byte).
    fn fa9bcb0(&mut self, behavior: u64) -> u8;
    /// `0xc13f80(behavior, value)`.
    fn fc13f80(&mut self, behavior: u64, value: u8);
}

/// `0xc1b620(behavior, stack, mode, effects, kind)`. Nothing when the stack has ended (`+0x4e`). Otherwise, under a
/// counted copy of the behavior's catalog handle (`+0x70`) at the stack's level (`0x201da10(&copy, stack + 0x4c)`):
/// - `0xc175a0(unit, [+0x44] - [+0x48], 0, 0)` when `+0x48` is set (`unit` the behavior's `+0x38`);
/// - `+0x4e = 1`, `+0x4f = 2` (the old `+0x4f` kept);
/// - slot `+0x4d` other than `0x10`: `0x98eb30([[0x3388b18] + 0x5e8], 0x201d800(&copy), 3, slot, 2, &3)`;
/// - `0xb22ae0(stack + 0x34)` when the behavior's `+0x79` bit 0 is set; `0x9962a0(unit, [[stack + 0x28] & ~1] + 0x248)`;
/// - when the old `+0x4f` was 0: `0xa9bb30(behavior, 0x37626b8, ..)` around a `0x9b2d70` local, the behavior's
///   `+0xd0[slot]` (u16) and `+0xf4` lowered by 1, `0x6c5d70([+0x104 + slot * 4], [object + 0x298], ..)` when the
///   slot's count reached 0 and both are above 0, `0xc1a430(behavior, 0x3762640, stack)`, `0xa9bb30(.., 0x3762708, ..)`,
///   and `0xc16eb0(behavior, stack)` when `+0xf4` reached 0;
/// - `kind == 2`: `0xadcf80`, `0xadd000` with the unit's `+0x10`, the behavior's link id (`0x201d800`) and
///   `stack + 0x44` (`0xadcf80` with the stack context owner's `+0x288` when its `+0x2a8` bits 5 and 6 are set);
/// - the behavior's virtual `+0xb0`;
/// - `mode != 1`: the object's `+0x2b8` effect when `effects`, `0xa9bcb0`, `0xc13f80` with its byte unless the behavior's
///   `+0x78` bit 0 is set, the `+0x2a0` effect when the byte is set (both `0xa96180` in the stack's context `+0x28`).
pub fn stack_end<H: StackEndHost>(h: &mut H, behavior: u64, stack: u64, mode: u32, effects: u8, kind: u32) {
    if h.read_u8(stack + 0x4e) != 0 {
        return;
    }
    let copy = h.local(8);
    let full = h.read_u64(behavior + 0x70);
    let low = full & 0x1f;
    h.write_u64(copy, low);
    if full ^ low != 0 {
        // the copy held the low bits (below 0x20, no object) before
        let handle = h.read_u64(behavior + 0x70);
        h.write_u64(copy, handle);
        if handle >= 0x20 {
            let count = (handle & !0x1f) + 0x78;
            let v = h.read_u32(count);
            h.write_u32(count, v.wrapping_add(0x100));
        }
    }
    h.f201da10(copy, stack + 0x4c);
    let less = h.read_u32(stack + 0x48);
    if less != 0 {
        let unit = h.read_u64(behavior + 0x38);
        let value = h.read_u32(stack + 0x44).wrapping_sub(less);
        h.fc175a0(unit, value, 0, 0);
    }
    let old = h.read_u8(stack + 0x4f);
    h.write_u16(stack + 0x4e, 0x201);
    let slot = h.read_u8(stack + 0x4d);
    if slot != 0x10 {
        let object = h.global(OBJECT_98EB30);
        let object = h.read_u64(object);
        let object = h.read_u64(object + 0x5e8);
        let flag = h.local(1);
        h.write_u8(flag, 3);
        let tmp = h.local(8);
        let id = h.f201d800(copy, tmp);
        h.f98eb30(object, id, 3, slot, 2, flag);
    }
    if h.read_u8(behavior + 0x79) & 1 != 0 {
        h.fb22ae0(stack + 0x34);
    }
    let unit = h.read_u64(behavior + 0x38);
    let ctx = h.read_u64(stack + 0x28) & !1;
    let value = h.read_u64(ctx + 0x248);
    h.f9962a0(unit, value);
    if old == 0 {
        let before = h.local(8);
        h.f9b2d70(before, 0, 1);
        let count = h.read_u16(behavior + 0xf4);
        let key = h.global(BEFORE_KEY);
        h.fa9bb30(behavior, key, before, count);
        h.f9b2ea0(before);
        let slot = h.read_u8(stack + 0x4d) as u64;
        let at = behavior + slot * 2 + 0xd0;
        let v = h.read_u16(at).wrapping_add(0xffff);
        h.write_u16(at, v);
        let v = h.read_u16(behavior + 0xf4).wrapping_add(0xffff);
        h.write_u16(behavior + 0xf4, v);
        let slot = h.read_u8(stack + 0x4d) as u64;
        if h.read_u16(behavior + slot * 2 + 0xd0) == 0 {
            let n = h.read_u32(behavior + slot * 4 + 0x104);
            if n as i32 > 0 {
                let object = h.read_u64(copy) & !0x1f;
                let value = h.read_u32(object + 0x298);
                if value != 0 {
                    let id = h.local(4);
                    let unit_id = h.read_u32(behavior + 0x10);
                    h.write_u32(id, unit_id);
                    h.f6c5d70(n, value, stack + 0x28, id);
                }
            }
        }
        let key = h.global(C1A430_KEY);
        h.fc1a430(behavior, key, stack);
        let after = h.local(8);
        h.f9b2d70(after, 0, 1);
        let count = h.read_u16(behavior + 0xf4);
        let key = h.global(AFTER_KEY);
        h.fa9bb30(behavior, key, after, count);
        h.f9b2ea0(after);
        if h.read_u16(behavior + 0xf4) == 0 {
            h.fc16eb0(behavior, stack);
        }
    }
    if kind == 2 {
        let ctx = h.read_u64(stack + 0x28) & !1;
        let owner = h.read_u64(ctx + 0x50);
        let bits = h.read_u8(owner + 0x2a8);
        let value = if bits >> 5 & 1 != 0 && bits >> 6 & 1 != 0 { h.read_u32(owner + 0x288) } else { 0 };
        let value_at = h.local(4);
        h.write_u32(value_at, value);
        let first = h.local(8);
        h.f201d800(behavior + 0x70, first);
        let unit = h.read_u64(behavior + 0x38);
        let unit_id = h.read_u32(unit + 0x10);
        let id = h.local(4);
        h.write_u32(id, unit_id);
        h.fadcf80(id, value_at, 4, first, stack + 0x44);
        let second = h.local(8);
        h.f201d800(behavior + 0x70, second);
        let unit = h.read_u64(behavior + 0x38);
        let unit_id = h.read_u32(unit + 0x10);
        let id = h.local(4);
        h.write_u32(id, unit_id);
        h.fadd000(id, 4, second, stack + 0x44);
    }
    h.virtual_call(behavior, 0xb0);
    if mode != 1 {
        if effects != 0 {
            let object = h.read_u64(copy) & !0x1f;
            let out = h.local(0x20);
            h.fa96180(behavior, out, object + 0x2b8, stack + 0x28, 0);
        }
        let b = h.fa9bcb0(behavior);
        if h.read_u8(behavior + 0x78) & 1 == 0 {
            h.fc13f80(behavior, b);
        }
        if b != 0 {
            let object = h.read_u64(copy) & !0x1f;
            let out = h.local(0x20);
            h.fa96180(behavior, out, object + 0x2a0, stack + 0x28, 0);
        }
    }
    let handle = h.read_u64(copy);
    if handle >= 0x20 {
        let object = handle & !0x1f;
        let v = h.read_u32(object + 0x78).wrapping_sub(0x100);
        h.write_u32(object + 0x78, v);
        if v == 0 {
            h.f16046d0(object);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const BEHAVIOR: u64 = 0x2000;
    const STACK: u64 = 0x3000;

    struct Ends {
        r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
    }

    impl Ends {
        fn has(&self, site: u32) -> bool {
            self.r.traced.iter().any(|c| c.0 == site)
        }
        fn value(&self, at: u64) -> u64 {
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            match at {
                // ended: no calls
                a if a == STACK + 0x4e => self.r.traced.is_empty() as u64,
                a if a == STACK + 0x48 => self.has(0xc1b6e1) as u64,
                a if a == STACK + 0x4f => !self.has(0xc1b782) as u64,
                a if a == STACK + 0x4d => if self.has(0xc1b71e) { 0 } else { 0x10 },
                a if a == BEHAVIOR + 0x79 => self.has(0xc1b753) as u64,
                a if a == BEHAVIOR + 0x78 => !self.has(0xc1b95d) as u64,
                // the slot's count (slot 0 or 0x10) reaches 0 when 0x6c5d70 follows
                a if a == BEHAVIOR + 0xd0 || a == BEHAVIOR + 0xf0 => 1 + !self.has(0xc1b7fd) as u64,
                a if a == BEHAVIOR + 0x104 || a == BEHAVIOR + 0x144 => 1,
                0x298 => 1,
                // the stack count reaches 0 when 0xc16eb0 follows
                a if a == BEHAVIOR + 0xf4 => 1 + !self.has(0xc1b856) as u64,
                _ => 0,
            }
        }
    }

    impl StackEndHost for Ends {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.value(at) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.value(at) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.value(at) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.value(at)
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.memory.insert(at, value as u64);
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            if at == STACK + 0x4e {
                self.memory.insert(at, 1);
                self.memory.insert(at + 1, 2);
            } else {
                self.memory.insert(at, value as u64);
            }
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            self.memory.insert(at, value as u64);
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            self.memory.insert(at, value);
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn f16046d0(&mut self, _: u64) {
            self.r.call(0xc1b9c2, 0x16046d0);
        }
        fn f201da10(&mut self, _: u64, _: u64) {
            self.r.call(0xc1b6c6, 0x201da10);
        }
        fn fc175a0(&mut self, _: u64, _: u32, _: u64, _: u64) {
            self.r.call(0xc1b6e1, 0xc175a0);
        }
        fn f201d800(&mut self, _: u64, _: u64) -> u64 {
            let site = match self.r.calls.iter().filter(|c| c.1 == 0x201d800).count() {
                0 if self.has(0xc1b71e) => 0xc1b71e,
                n if n == self.has(0xc1b71e) as usize => 0xc1b8a6,
                _ => 0xc1b8dd,
            };
            self.r.call(site, 0x201d800);
            0
        }
        fn f98eb30(&mut self, _: u64, _: u64, _: u32, _: u8, _: u32, _: u64) {
            self.r.call(0xc1b744, 0x98eb30);
        }
        fn fb22ae0(&mut self, _: u64) {
            self.r.call(0xc1b753, 0xb22ae0);
        }
        fn f9962a0(&mut self, _: u64, _: u64) {
            self.r.call(0xc1b76b, 0x9962a0);
        }
        fn f9b2d70(&mut self, _: u64, _: u64, _: u8) {
            let site = if self.r.calls.iter().any(|c| c.1 == 0xc1a430) { 0xc1b81d } else { 0xc1b782 };
            self.r.call(site, 0x9b2d70);
        }
        fn fa9bb30(&mut self, _: u64, key: u64, _: u64, _: u16) {
            self.r.call(if key == AFTER_KEY as u64 { 0xc1b838 } else { 0xc1b79d }, 0xa9bb30);
        }
        fn f9b2ea0(&mut self, _: u64) {
            let site = if self.r.calls.iter().any(|c| c.1 == 0xc1a430) { 0xc1b841 } else { 0xc1b7a6 };
            self.r.call(site, 0x9b2ea0);
        }
        fn f6c5d70(&mut self, _: u32, _: u32, _: u64, _: u64) {
            self.r.call(0xc1b7fd, 0x6c5d70);
        }
        fn fc1a430(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xc1b80f, 0xc1a430);
        }
        fn fc16eb0(&mut self, _: u64, _: u64) {
            self.r.call(0xc1b856, 0xc16eb0);
        }
        fn fadcf80(&mut self, _: u64, _: u64, _: u32, _: u64, _: u64) {
            self.r.call(0xc1b8d0, 0xadcf80);
        }
        fn fadd000(&mut self, _: u64, _: u32, _: u64, _: u64) {
            self.r.call(0xc1b8fc, 0xadd000);
        }
        fn virtual_call(&mut self, _: u64, offset: u32) {
            assert_eq!(offset, 0xb0);
            self.r.virtual_call(0xc1b908);
        }
        fn fa96180(&mut self, _: u64, _: u64, link: u64, _: u64, _: u16) {
            self.r.call(if link == 0x2b8 { 0xc1b941 } else { 0xc1b986 }, 0xa96180);
        }
        fn fa9bcb0(&mut self, _: u64) -> u8 {
            self.r.call(0xc1b949, 0xa9bcb0);
            self.has(0xc1b986) as u8
        }
        fn fc13f80(&mut self, _: u64, _: u8) {
            self.r.call(0xc1b95d, 0xc13f80);
        }
    }

    pub(crate) fn check_stack_end(run: &Run) {
        let mut e = Ends { r: Recorder::new(run), memory: HashMap::new(), locals: 0x10_0000 };
        // the arguments as the trace shows them: mode 1 skips the effects; `effects` runs the +0x2b8 one; kind 2
        let mode = if e.has(0xc1b949) { 0 } else { 1 };
        let effects = e.has(0xc1b941) as u8;
        let kind = if e.has(0xc1b8a6) || e.has(0xc1b8d0) { 2 } else { 0 };
        stack_end(&mut e, BEHAVIOR, STACK, mode, effects, kind);
        e.r.check();
    }

    #[test]
    fn stack_ends_in_the_trace_format() {
        check_stack_end(&parse("call 1 0 c1b620 c1a15c\n", None)[0]);
        check_stack_end(&parse(
            "call 1 0 c1b620 c1a15c c1b6c6:201da10 c1b71e:201d800 c1b744:98eb30 c1b76b:9962a0 c1b782:9b2d70 \
             c1b79d:a9bb30 c1b7a6:9b2ea0 c1b80f:c1a430 c1b81d:9b2d70 c1b838:a9bb30 c1b841:9b2ea0 c1b856:c16eb0 \
             c1b908:c1d880\n",
            None,
        )[0]);
        check_stack_end(&parse(
            "call 1 0 c1b620 c1a15c c1b6c6:201da10 c1b71e:201d800 c1b744:98eb30 c1b76b:9962a0 c1b782:9b2d70 \
             c1b79d:a9bb30 c1b7a6:9b2ea0 c1b80f:c1a430 c1b81d:9b2d70 c1b838:a9bb30 c1b841:9b2ea0 c1b856:c16eb0 \
             c1b8a6:201d800 c1b8d0:adcf80 c1b8dd:201d800 c1b8fc:add000 c1b908:c1d880 c1b941:a96180 c1b949:a9bcb0 \
             c1b95d:c13f80 c1b986:a96180\n",
            None,
        )[0]);
        check_stack_end(&parse(
            "call 1 0 c1b620 c1a15c c1b6c6:201da10 c1b71e:201d800 c1b744:98eb30 c1b76b:9962a0 c1b8a6:201d800 \
             c1b8d0:adcf80 c1b8dd:201d800 c1b8fc:add000 c1b908:c1d880 c1b941:a96180 c1b949:a9bcb0 c1b986:a96180\n",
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
