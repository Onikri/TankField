//! The effect on each tracked unit (Base98785): `0xc30250(list, args)` ([`effect_on_tracked`]), called by
//! `CEffectEnumTrackedUnits` ([`crate::effect_classes`], `0xc315b0`): the unit ids of the tracked list are copied
//! (inline part `+0x10..`, `+8` of them, then the heap part `[+0x40]`, `+0x30` of them) and each unit that is there
//! and passes the filter (`0x640360`) gets the effect `+0x148` of the catalog object run on it.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xc30250..0xc3040b`).

/// The filter's extra argument (an image global) and its "any" mask.
pub const FILTER_TABLE: u32 = 0x2f74268;
pub const ANY: u64 = 0x1ff_ffff_ffff_ffff;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait TrackedHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x1a21ef0`: the stack probe of the ids' room (`bytes`).
    fn f1a21ef0(&mut self, ret: u32, bytes: u64);
    /// `0x63d630(&id)`: a unit (0 = none).
    fn f63d630(&mut self, ret: u32, id_at: u64) -> u64;
    /// `0x640360(filter, out, unit, caster, player, &mask, table)`.
    fn f640360(&mut self, ret: u32, args: &[u64; 7]);
    /// `0xa1e580(ctx, out, 0)`: an instance.
    fn fa1e580(&mut self, ret: u32, ctx: u64, out: u64, n: u64) -> u64;
    /// `0x63ef50(at, unit)`, `0xa234e0(instance)`, `0xa23630(instance)`.
    fn f63ef50(&mut self, ret: u32, at: u64, unit: u64);
    fn fa234e0(&mut self, ret: u32, instance: u64);
    fn fa23630(&mut self, ret: u32, instance: u64);
    /// `0xb2f150(out, field, &instance)` ([`crate::effect_run`]), `0x9b2ea0(&instance)`.
    fn fb2f150(&mut self, ret: u32, out: u64, field: u64, instance_at: u64);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
}

/// `0xc30250(list, args)`: `args` = {`&ctx`, `&caster`, `&handle`, filter}. Each id of the list: the unit
/// (`0x63d630`); the filter `0x640360(filter, &out, unit, caster, caster's player +0x44, &ANY, 0x2f74268)` passing
/// (`out` = 0): an instance of the context (`0xa1e580`) with the caster (`+0x268` raised, `+0x58` by `0x63ef50`,
/// `+0x266 = 0`, `0xa234e0`) and the unit as target (`+0x26c` raised, `+0xa8`, `+0x267 = 0`, `0xa23630`), the
/// effect `[handle] & ~0x1f + 0x148` run (`0xb2f150`) and the instance released.
pub fn effect_on_tracked<H: TrackedHost>(h: &mut H, list: u64, args: u64) {
    let n = h.read_u32(list + 0x30).wrapping_add(h.read_u32(list + 8));
    if n == 0 {
        return;
    }
    let bytes = n as u64 * 4;
    let room = if bytes + 0xf > bytes { bytes + 0xf } else { 0x0fff_ffff_ffff_fff0 } & !0xf;
    h.f1a21ef0(0xc302a5, room);
    let ids = h.local(room as u32);
    for i in 0..n {
        let inline = h.read_u32(list + 8);
        let src = if i < inline {
            list + (i as u64 + 4) * 4
        } else {
            h.read_u64(list + 0x40) + (i - inline) as u64 * 4
        };
        let id = h.read_u32(src);
        h.write_u32(ids + i as u64 * 4, id);
    }
    let table = h.global(FILTER_TABLE);
    for i in 0..n as u64 {
        let unit = h.f63d630(0xc3030a, ids + i * 4);
        if unit == 0 {
            continue;
        }
        let mask = h.local(8);
        h.write_u64(mask, ANY);
        let out = h.local(0x20);
        let caster_at = h.read_u64(args + 8);
        let caster = h.read_u64(caster_at);
        let player = h.read_u8(caster + 0x44) as u64;
        let filter = h.read_u64(args + 0x18);
        h.f640360(0xc30348, &[filter, out, unit, caster, player, mask, table]);
        if h.read_u32(out) != 0 {
            continue;
        }
        let ctx_at = h.read_u64(args);
        let ctx = h.read_u64(ctx_at) & !1;
        let instance_at = h.local(8);
        h.fa1e580(0xc30368, ctx, instance_at, 0);
        let inst = h.read_u64(instance_at) & !1;
        let v = h.read_u32(inst + 0x268);
        h.write_u32(inst + 0x268, v.wrapping_add(1));
        let caster_at = h.read_u64(args + 8);
        let caster = h.read_u64(caster_at);
        h.f63ef50(0xc30386, inst + 0x58, caster);
        h.write_u8(inst + 0x266, 0);
        h.fa234e0(0xc30395, inst);
        let inst = h.read_u64(instance_at) & !1;
        let v = h.read_u32(inst + 0x26c);
        h.write_u32(inst + 0x26c, v.wrapping_add(1));
        h.f63ef50(0xc303b2, inst + 0xa8, unit);
        h.write_u8(inst + 0x267, 0);
        h.fa23630(0xc303c1, inst);
        let handle_at = h.read_u64(args + 0x10);
        let handle = h.read_u64(handle_at);
        h.fb2f150(0xc303e0, out, (handle & !0x1f) + 0x148, instance_at);
        h.f9b2ea0(0xc303e9, instance_at);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};

    const LIST: u64 = 0x10_0000;
    const ARGS: u64 = 0x20_0000;

    struct Tracked {
        r: Recorder,
        locals: u64,
        out: u64,
    }

    impl TrackedHost for Tracked {
        fn read_u8(&mut self, _: u64) -> u8 {
            0
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            match at {
                // the ids: as many as the units asked for
                a if a == LIST + 8 => self.r.traced.iter().filter(|c| c.0 == 0xc3030a).count() as u32,
                a if a == self.out => !self.r.traced.get(self.r.calls.len()).is_some_and(|c| c.0 == 0xc30368) as u32,
                _ => 0,
            }
        }
        fn read_u64(&mut self, _: u64) -> u64 {
            0
        }
        fn write_u8(&mut self, _: u64, _: u8) {}
        fn write_u32(&mut self, _: u64, _: u32) {}
        fn write_u64(&mut self, _: u64, _: u64) {}
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64 + 0x40;
            self.locals
        }
        fn f1a21ef0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1a21ef0);
        }
        fn f63d630(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x63d630);
            self.r.traced.get(self.r.calls.len()).is_some_and(|c| c.0 == 0xc30348) as u64
        }
        fn f640360(&mut self, ret: u32, args: &[u64; 7]) {
            self.r.call(ret, 0x640360);
            self.out = args[1];
        }
        fn fa1e580(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa1e580);
            out
        }
        fn f63ef50(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x63ef50);
        }
        fn fa234e0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa234e0);
        }
        fn fa23630(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa23630);
        }
        fn fb2f150(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb2f150);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
    }

    pub(crate) fn check_effect_on_tracked(run: &Run) {
        let mut h = Tracked { r: Recorder::new(run), locals: 0x1000_0000, out: 0 };
        effect_on_tracked(&mut h, LIST, ARGS);
        h.r.check();
    }

    #[test]
    fn tracked_in_the_trace_format() {
        check_effect_on_tracked(&parse(
            "call 1 0 c30250 c316ac c302a5:1a21ef0 c3030a:63d630 c30348:640360 c30368:a1e580 c30386:63ef50 \
             c30395:a234e0 c303b2:63ef50 c303c1:a23630 c303e0:b2f150 c303e9:9b2ea0 c3030a:63d630\n",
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
