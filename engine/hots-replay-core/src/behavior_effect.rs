//! A behavior's effect run (Base98785): `0xa96180(behavior, &out, &link, &ctx, value)` ([`behavior_effect`]), the
//! effect of a catalog link field run ([`crate::effect_run`], `0xb2f150`) in a context of the behavior: the given
//! one (`0xa1e580`), else a new one on the behavior's unit (`+0x38`).
//!
//! Callers: the buff's refresh and start ([`crate::buff_refresh`]), `0xc16f60`, `0xc16eb0`, `0xc1c7a0`.
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xa96180..0xa963ad`).

/// The result of a run that did not happen (`out + 0x10`, an image global).
pub const NO_RUN: u32 = 0x3364ad0;

/// The engine calls.
pub trait EffectHost {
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
    /// `0x5f1510(&link)`: the catalog link is empty.
    fn link_empty(&mut self, link: u64) -> bool;
    /// `0x63d3c0(at)`.
    fn f63d3c0(&mut self, at: u64);
    /// `0x63ef50(ctx, unit)`.
    fn f63ef50(&mut self, ctx: u64, unit: u64);
    /// `0xa22f20(ctx, unit)`.
    fn fa22f20(&mut self, ctx: u64, unit: u64);
    /// `0x9b2bb0(&instance, &ctx, a, b, c, d)`.
    fn f9b2bb0(&mut self, out: u64, ctx: u64, a: u8, b: u8, c: u8, d: u8);
    /// `0xa1e580(ctx & ~1, &instance, 0)`: an instance from a context.
    fn fa1e580(&mut self, ctx: u64, out: u64, n: u64);
    /// `0xa94d90(instance, unit, unit, 0, 0)`.
    fn fa94d90(&mut self, instance: u64, unit: u64, unit2: u64, a: u8, b: u32);
    /// `0x201d800(&handle, &out)`.
    fn f201d800(&mut self, handle: u64, out: u64);
    /// `0xa22cf0(instance, &value)`.
    fn fa22cf0(&mut self, instance: u64, at: u64);
    /// `0x5f2f90(&link, &out, level)`: the effect of the link field; the address of the result.
    fn f5f2f90(&mut self, link: u64, out: u64, level: u8) -> u64;
    /// `0xb2f150(&out, &effect, &instance)`: the effect run ([`crate::effect_run`]).
    fn fb2f150(&mut self, out: u64, effect: u64, instance_at: u64);
    /// `0x9b2ea0(&instance)`: the instance released.
    fn f9b2ea0(&mut self, at: u64);
    /// `0xa96180`: [`behavior_effect`].
    fn fa96180(&mut self, behavior: u64, out: u64, link: u64, ctx_at: u64, value: u16)
    where
        Self: Sized,
    {
        behavior_effect(self, behavior, out, link, ctx_at, value)
    }
    /// `0xa955e0(behavior, flag)`.
    fn fa955e0(&mut self, behavior: u64, flag: u8);
}

/// A counted copy of the behavior's catalog handle (`+0x70`): `[object + 0x78] += 0x100` when it has an object.
fn copy_handle<H: EffectHost>(h: &mut H, behavior: u64) -> u64 {
    let full = h.read_u64(behavior + 0x70);
    let low = full & 0x1f;
    if full ^ low == 0 {
        return low;
    }
    let handle = h.read_u64(behavior + 0x70);
    if handle >= 0x20 {
        let count = (handle & !0x1f) + 0x78;
        let v = h.read_u32(count);
        h.write_u32(count, v.wrapping_add(0x100));
    }
    handle
}

/// A catalog handle released: `[object + 0x78] -= 0x100`, `0x16046d0(object)` at 0.
fn release_handle<H: EffectHost>(h: &mut H, handle: u64) {
    if handle >= 0x20 {
        let object = handle & !0x1f;
        let v = h.read_u32(object + 0x78).wrapping_sub(0x100);
        h.write_u32(object + 0x78, v);
        if v == 0 {
            h.f16046d0(object);
        }
    }
}

/// `0xa96180(behavior, &out, &link, &ctx, value)`: when the link (`[link]`) is set and not empty (`0x5f1510`), an
/// instance - from the context (`0xa1e580(ctx & ~1, &instance, 0)`) when there is one, else from a new context on the
/// behavior's unit `+0x38` (`+0 = 0`, `+8 = 0x10`, `0x63d3c0(+0x10)`, `+0x1c = 0x40000000`, `+0x20 = 0xf` (u16),
/// `+0x22 = 0`, `0x63ef50`, `0xa22f20`, `0x9b2bb0(&instance, &context, 1, 1, 1, 0)`, the context's handle `+8`
/// released) - with the unit (`0xa94d90`), the behavior's catalog handle `+0x70` (`0x201d800`, `0xa22cf0`) and
/// `+0x258 = value`; then the link's effect at the instance's level (`[[instance] + 0x50] + 0x13c`, `0x5f2f90`) run
/// (`0xb2f150(out, ..)`) and the instance released (`0x9b2ea0`). Otherwise `out` = `{1, 0, [0x3364ad0], 0}`.
pub fn behavior_effect<H: EffectHost>(h: &mut H, behavior: u64, out: u64, link: u64, ctx_at: u64, value: u16) {
    if h.read_u64(link) == 0 || h.link_empty(link) {
        h.write_u32(out, 1);
        let none = h.global(NO_RUN);
        let none = h.read_u64(none);
        h.write_u64(out + 0x10, none);
        h.write_u64(out + 8, 0);
        h.write_u64(out + 0x18, 0);
        return;
    }
    let instance_at = h.local(8);
    let ctx = h.read_u64(ctx_at) & !1;
    if ctx == 0 {
        let unit = h.read_u64(behavior + 0x38);
        let context = h.local(0x28);
        h.write_u32(context, 0);
        h.write_u64(context + 8, 0x10);
        h.f63d3c0(context + 0x10);
        h.write_u32(context + 0x1c, 0x4000_0000);
        h.write_u16(context + 0x20, 0xf);
        h.write_u8(context + 0x22, 0);
        h.f63ef50(context, unit);
        h.fa22f20(context, unit);
        h.f9b2bb0(instance_at, context, 1, 1, 1, 0);
        let handle = h.read_u64(context + 8);
        release_handle(h, handle);
    } else {
        h.fa1e580(ctx, instance_at, 0);
    }
    let unit = h.read_u64(behavior + 0x38);
    let instance = h.read_u64(instance_at) & !1;
    h.fa94d90(instance, unit, unit, 0, 0);
    let id = h.local(8);
    h.f201d800(behavior + 0x70, id);
    let instance = h.read_u64(instance_at) & !1;
    h.fa22cf0(instance, id);
    let instance = h.read_u64(instance_at) & !1;
    h.write_u16(instance + 0x258, value);
    let owner = h.read_u64(instance + 0x50);
    let level = h.read_u8(owner + 0x13c);
    let tmp = h.local(8);
    let effect = h.f5f2f90(link, tmp, level);
    h.fb2f150(out, effect, instance_at);
    h.f9b2ea0(instance_at);
}

/// `0xc16f60(behavior, stack)`: `0xa955e0(behavior, 1)`, then the effect of the catalog object's link `+0x2c0` in the
/// stack's context (`stack + 0x28`, [`behavior_effect`] with value 0) under a counted copy of the behavior's handle.
pub fn c16f60<H: EffectHost>(h: &mut H, behavior: u64, stack: u64) {
    h.fa955e0(behavior, 1);
    let handle = copy_handle(h, behavior);
    let out = h.local(0x20);
    h.fa96180(behavior, out, (handle & !0x1f) + 0x2c0, stack + 0x28, 0);
    release_handle(h, handle);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};

    /// Sites by the branch (a new context, the given one).
    const AFTER_EMPTY_NEW: u32 = 0xa961e6;
    const AFTER_EMPTY_CTX: u32 = 0xa962e6;
    const LINK: u64 = 0x1000;
    const CTX_AT: u64 = 0x1100;
    const BEHAVIOR: u64 = 0x2000;
    const OUT: u64 = 0x2100;

    struct Effects {
        r: Recorder,
        locals: u64,
    }

    impl Effects {
        fn new(run: &Run) -> Self {
            Effects { r: Recorder::new(run), locals: 0x10_0000 }
        }
        fn given(&self) -> bool {
            self.r.calls.iter().any(|c| c.1 == 0xa1e580) || self.r.next_is(AFTER_EMPTY_CTX)
        }
        fn site(&self, new: u32, ctx: u32) -> u32 {
            if self.given() { ctx } else { new }
        }
    }

    impl EffectHost for Effects {
        fn read_u8(&mut self, _: u64) -> u8 {
            0
        }
        fn read_u16(&mut self, _: u64) -> u16 {
            0
        }
        fn read_u32(&mut self, _: u64) -> u32 {
            0x100
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match at {
                // the link is set when the trace has the run's calls
                LINK => !self.r.traced.is_empty() as u64,
                CTX_AT => if self.r.next_is(AFTER_EMPTY_CTX) { 0x5000 } else { 0 },
                _ => 0,
            }
        }
        fn write_u8(&mut self, _: u64, _: u8) {}
        fn write_u16(&mut self, _: u64, _: u16) {}
        fn write_u32(&mut self, _: u64, _: u32) {}
        fn write_u64(&mut self, _: u64, _: u64) {}
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes as u64;
            self.locals
        }
        fn f16046d0(&mut self, _: u64) {
            self.r.call(0xa9624d, 0x16046d0);
        }
        fn link_empty(&mut self, _: u64) -> bool {
            self.r.call(0xa961b9, 0x5f1510);
            !(self.r.next_is(AFTER_EMPTY_NEW) || self.r.next_is(AFTER_EMPTY_CTX))
        }
        fn f63d3c0(&mut self, _: u64) {
            self.r.call(0xa961e6, 0x63d3c0);
        }
        fn f63ef50(&mut self, _: u64, _: u64) {
            self.r.call(0xa96206, 0x63ef50);
        }
        fn fa22f20(&mut self, _: u64, _: u64) {
            self.r.call(0xa96212, 0xa22f20);
        }
        fn f9b2bb0(&mut self, _: u64, _: u64, _: u8, _: u8, _: u8, _: u8) {
            self.r.call(0xa96230, 0x9b2bb0);
        }
        fn fa1e580(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xa962e6, 0xa1e580);
        }
        fn fa94d90(&mut self, _: u64, _: u64, _: u64, _: u8, _: u32) {
            let site = self.site(0xa9626c, 0xa96305);
            self.r.call(site, 0xa94d90);
        }
        fn f201d800(&mut self, _: u64, _: u64) {
            let site = self.site(0xa96279, 0xa96312);
            self.r.call(site, 0x201d800);
        }
        fn fa22cf0(&mut self, _: u64, _: u64) {
            let site = self.site(0xa9628a, 0xa96323);
            self.r.call(site, 0xa22cf0);
        }
        fn f5f2f90(&mut self, _: u64, _: u64, _: u8) -> u64 {
            let site = self.site(0xa962bd, 0xa96356);
            self.r.call(site, 0x5f2f90);
            0
        }
        fn fb2f150(&mut self, _: u64, _: u64, _: u64) {
            let site = self.site(0xa962cc, 0xa96365);
            self.r.call(site, 0xb2f150);
        }
        fn f9b2ea0(&mut self, _: u64) {
            let site = self.site(0xa962d5, 0xa9636e);
            self.r.call(site, 0x9b2ea0);
        }
        fn fa96180(&mut self, _: u64, _: u64, _: u64, _: u64, _: u16) {
            self.r.call(0xc16fe0, 0xa96180);
        }
        fn fa955e0(&mut self, _: u64, _: u8) {
            self.r.call(0xc16f77, 0xa955e0);
        }
    }

    pub(crate) fn check_behavior_effect(run: &Run) {
        let mut e = Effects::new(run);
        behavior_effect(&mut e, BEHAVIOR, OUT, LINK, CTX_AT, 0);
        e.r.check();
    }

    pub(crate) fn check_c16f60(run: &Run) {
        let mut e = Effects::new(run);
        c16f60(&mut e, BEHAVIOR, 0x3000);
        e.r.check();
    }

    #[test]
    fn behavior_effects_in_the_trace_format() {
        check_c16f60(&parse("call 1 0 c16f60 c1ae00 c16f77:a955e0 c16fe0:a96180
", None)[0]);
        // no link
        check_behavior_effect(&parse("call 1 0 a96180 c19989\n", None)[0]);
        // the given context
        check_behavior_effect(&parse(
            "call 1 0 a96180 c19989 a961b9:5f1510 a962e6:a1e580 a96305:a94d90 a96312:201d800 a96323:a22cf0 \
             a96356:5f2f90 a96365:b2f150 a9636e:9b2ea0\n",
            None,
        )[0]);
        // a new context on the unit
        check_behavior_effect(&parse(
            "call 1 0 a96180 c19989 a961b9:5f1510 a961e6:63d3c0 a96206:63ef50 a96212:a22f20 a96230:9b2bb0 \
             a9626c:a94d90 a96279:201d800 a9628a:a22cf0 a962bd:5f2f90 a962cc:b2f150 a962d5:9b2ea0\n",
            None,
        )[0]);
        // an empty link
        check_behavior_effect(&parse("call 1 0 a96180 c19989 a961b9:5f1510\n", None)[0]);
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
