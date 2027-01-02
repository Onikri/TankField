//! The weapon's fire `0xbdc9e0(w, target)` (Base98785), called by the attack step
//! ([`crate::weapon_tick::attack_step`], `0xc8881d`): the attack's effect - its id from the weapon link's record
//! (`+0x108` with bit 14 of `+0x50`, the chance roll [`crate::weapon_tick::chance_roll`], else `+0xf8`), an effect
//! context `0x9b2bb0` on the unit, tagged by `0xbdcf50` with the weapon's fire count `+0x58`, the record's behaviors
//! `+0x158` added before and `+0x170` after the effect run `0xb2f150` ([`crate::effect_run`]) by `0xbdc900`.
//!
//! [сессия sim-host, 2026-12-03] Sources: machine code of `0xbdc9e0..0xbdcd83`, `0xbdcf50..0xbdcfec`,
//! `0xbdc900..0xbdc9d2` (`decomp/scripts/dis_func.py`); checked call by call on all 28 fires of loops 1000-1019 of
//! snapshot_07 (`full_trace_tree.py --fixtures .. --watch bdc9e0`, `tests::check_fire`).
//!
//! Context (`ctx & ~1`): `+0x50` its owner (`+0x13c` the level byte), `+0x58` the unit, `+0xa8` the target,
//! `+0x266` / `+0x267` bytes, `+0x268` / `+0x26c` counters.

/// The engine as the fire sees it.
pub trait FireHost {
    type Weapon: Copy;
    /// The weapon's target as the attack step passes it (`t`).
    type Target;

    fn weapon_u32(&mut self, w: Self::Weapon, offset: u32) -> u32;
    fn set_weapon_u32(&mut self, w: Self::Weapon, offset: u32, value: u32);
    /// The target's u32 `+0x0` (the unit id), byte `+0x20` (bit 5: a unit target, bit 6: a unit is set).
    fn target_id(&mut self, t: &Self::Target) -> u32;
    fn target_flags(&mut self, t: &Self::Target) -> u8;
    /// The weapon link's record (`[w + 8]`): its byte / u64 at `offset`.
    fn record_u8(&mut self, w: Self::Weapon, offset: u32) -> u8;
    fn record_u64(&mut self, w: Self::Weapon, offset: u32) -> u64;
    /// `[[w + 0x10] + 0x10]` (the unit's id).
    fn unit_id(&mut self, w: Self::Weapon) -> u32;

    /// `0xc57280([w + 0x10])`.
    fn c57280(&mut self, w: Self::Weapon) -> bool;
    /// `0x63f2d0(t)`: the target's unit (0 = none).
    fn target_unit(&mut self, t: &Self::Target) -> u64;
    /// `0x201f7b0(&handle, &id, &unit +0x5e, 0)` from the handle `0x10`: the effect handle (low 5 bits an index).
    fn effect_handle(&mut self, w: Self::Weapon, id: u64) -> u64;
    /// The handle released (`0x16046d0` when its count drops to 0).
    fn drop_handle(&mut self, handle: u64);
    /// `0xb221d0(handle)`: `Some(*result)` when not null.
    fn b221d0(&mut self, handle: u64) -> Option<u32>;
    /// `0xadcec0(&target id, &unit id, 0x2020ae0(w + 8, &tmp))`.
    fn adcec0(&mut self, w: Self::Weapon, target_id: u32, unit_id: u32);
    /// The context: a local target of the unit (`{0, 0x10, 0x63d3c0(..), 0x40000000, 0xf, 0}`, `0x63ef50(&local,
    /// unit)`, `0xa22f20(&local, unit)`), `0x9b2bb0(&ctx, &local, 1, 1, 1, 0)`, the local released.
    fn new_context(&mut self, w: Self::Weapon) -> u64;
    fn ctx_add_u32(&mut self, ctx: u64, offset: u32, delta: u32);
    fn ctx_set_u8(&mut self, ctx: u64, offset: u32, value: u8);
    /// `0x63ef50(ctx + 0x58, [w + 0x10])`.
    fn ctx_set_unit(&mut self, ctx: u64, w: Self::Weapon);
    /// `0xa234e0(ctx)`.
    fn a234e0(&mut self, ctx: u64);
    /// `ctx + 0xa8` = the target (u32, handle `0x6474b0`, u16 `+0x20`, u8 `+0x22`).
    fn ctx_set_target(&mut self, ctx: u64, t: &Self::Target);
    /// `0xa23630(ctx)`.
    fn a23630(&mut self, ctx: u64);
    /// `0xa22ef0(ctx, w + 8)`.
    fn a22ef0(&mut self, ctx: u64, w: Self::Weapon);
    /// `0xa22820(ctx, w + 0x5c)`.
    fn a22820(&mut self, ctx: u64, w: Self::Weapon);
    /// `0xb6e740([w + 0x10], record + 0x58)` into the local `{0, 0}` (`0xbf93b0`), `0xa22ce0(ctx, &local)`,
    /// `0xbf93b0(&local, 0)`.
    fn ctx_b6e740(&mut self, ctx: u64, w: Self::Weapon);
    /// `0xb2f150(&out, &id, &ctx)`: the effect run.
    fn effect_run(&mut self, ctx: u64, id: u64);
    /// `0x9b2ea0(&ctx)`.
    fn end_context(&mut self, ctx: u64);

    // 0xbdcf50
    /// `0xb30d10(owner + 8)` (owner = `[ctx + 0x50]`).
    fn b30d10(&mut self, ctx: u64);
    /// `0x634720(key)`.
    fn key_empty(&mut self, key: u32) -> bool;
    /// The tag `{0, 0x634460(.., key), 0, [0x2f35c30], n}` from `0x634690()` (and `[0x2f35c20]` = 8), added by
    /// `0xa1f820(owner + 8, ..)`.
    fn add_tag(&mut self, ctx: u64, key: u32, n: u32);

    // 0xbdc900
    /// `0x5f3950(list, &out, owner +0x13c)` (list = the link object `+offset`): `out` (0 = none).
    fn list_lookup(&mut self, w: Self::Weapon, offset: u32, ctx: u64) -> u64;
    /// `0x5f2290(&out)`.
    fn f2290(&mut self, out: u64) -> bool;
    /// The list's count `+0x8`, flags `+0xc`, value `+0x10`.
    fn list_u32(&mut self, w: Self::Weapon, offset: u32, field: u32) -> u32;
    /// `0xa57760(unit + 0x148, &out, ctx, unit)`: the behavior added ([`crate::effect_apply_behavior`]).
    fn behavior_add(&mut self, w: Self::Weapon, out: u64, ctx: u64);
    /// `0xa963d0(unit, 3, &out, 0)`: the unit's behavior (0 = none).
    fn behavior_search(&mut self, w: Self::Weapon, out: u64) -> u64;
    /// The behavior's `vt + 0x140`.
    fn behavior_kind(&mut self, behavior: u64) -> u32;
    /// `0xc1a830(behavior, value)`.
    fn c1a830(&mut self, behavior: u64, value: u32);
}

/// The tag key of the fire (`0x35d1928`).
pub const FIRE_TAG: u32 = 0x35d1928;

/// `0xbdc9e0(w, t)`: the fire.
pub fn fire<H: FireHost>(h: &mut H, w: H::Weapon, t: &H::Target) {
    if h.target_flags(t) >> 5 & 1 != 0 && h.weapon_u32(w, 0x50) >> 6 & 1 == 0 && h.c57280(w)
        && h.record_u8(w, 0x12) & 1 == 0
    {
        return;
    }
    let flags = h.target_flags(t);
    if flags >> 5 & 1 != 0 && (flags >> 6 & 1 == 0 || h.target_unit(t) == 0) {
        return;
    }
    let slot = if h.weapon_u32(w, 0x50) >> 14 & 1 != 0 { 0x108 } else { 0xf8 };
    let id = h.record_u64(w, slot);
    let handle = h.effect_handle(w, id);
    if handle & !0x1f != 0 {
        if let Some(v) = h.b221d0(handle) {
            h.set_weapon_u32(w, 0x5c, v);
        }
        if h.target_flags(t) >> 6 & 1 != 0 {
            let target = h.target_id(t);
            if target.wrapping_sub(1) <= 0xffff_fffd {
                let unit = h.unit_id(w);
                h.adcec0(w, target, unit);
            }
        }
        let ctx = h.new_context(w);
        h.ctx_add_u32(ctx, 0x268, 1);
        h.ctx_set_unit(ctx, w);
        h.ctx_set_u8(ctx, 0x266, 0);
        h.a234e0(ctx);
        h.ctx_add_u32(ctx, 0x26c, 1);
        h.ctx_set_target(ctx, t);
        h.ctx_set_u8(ctx, 0x267, 0);
        h.a23630(ctx);
        h.a22ef0(ctx, w);
        h.a22820(ctx, w);
        let n = h.weapon_u32(w, 0x58);
        h.set_weapon_u32(w, 0x58, n.wrapping_add(1));
        tag(h, ctx, FIRE_TAG, n);
        h.ctx_b6e740(ctx, w);
        behaviors(h, w, ctx, 0x158);
        h.effect_run(ctx, id);
        behaviors(h, w, ctx, 0x170);
        h.end_context(ctx);
    }
    h.drop_handle(handle);
}

/// `0xbdcf50(ctx, key, n)`: the context's owner tagged with `key` = `n`.
pub fn tag<H: FireHost>(h: &mut H, ctx: u64, key: u32, n: u32) {
    h.b30d10(ctx);
    if h.key_empty(key) {
        return;
    }
    h.add_tag(ctx, key, n);
}

/// `0xbdc900(w, &ctx, list)`: the list's behavior (`+0x8` times) on the unit; with flag `+0xc & 1` a behavior of
/// kind 3 already on the unit gets `0xc1a830(.., +0x10)`.
pub fn behaviors<H: FireHost>(h: &mut H, w: H::Weapon, ctx: u64, list: u32) {
    let out = h.list_lookup(w, list, ctx);
    if out == 0 || h.f2290(out) {
        return;
    }
    for _ in 0..h.list_u32(w, list, 0x8) {
        h.behavior_add(w, out, ctx);
    }
    if h.list_u32(w, list, 0xc) & 1 != 0 {
        let b = h.behavior_search(w, out);
        if b != 0 && h.behavior_kind(b) == 3 {
            let value = h.list_u32(w, list, 0x10);
            h.c1a830(b, value);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run};

    type Call = (u32, u32);

    /// The recorder: the fire's calls with those of `0xbdcf50` / `0xbdc900` (inside its page: in its list);
    /// decisions from the calls in the list.
    struct Recorder {
        traced: Vec<Call>,
        calls: Vec<Call>,
        /// The list being walked (0x158 / 0x170): `0xbdc900`'s two runs.
        list: u32,
    }

    impl Recorder {
        fn has(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }
        fn call(&mut self, site: u32, target: u32) {
            self.calls.push((site, target));
        }
        fn virtual_call(&mut self, site: u32) {
            let target = self.traced.iter().find(|c| c.0 == site).expect("a traced virtual call").1;
            self.call(site, target);
        }
        /// The list's lookup found a behavior (the run after `0x5f3950` goes on) - per list, from the calls between
        /// the two lookups.
        fn found(&self) -> bool {
            let runs: Vec<usize> = self.traced.iter().enumerate().filter(|c| c.1 .0 == 0xbdc939).map(|c| c.0).collect();
            let at = runs[if self.list == 0x158 { 0 } else { 1 }];
            matches!(self.traced.get(at + 1), Some((0xbdc94f, _)))
        }
    }

    impl FireHost for Recorder {
        type Weapon = ();
        type Target = ();

        fn weapon_u32(&mut self, _: (), o: u32) -> u32 {
            match o {
                0x50 => 0,
                0x58 => 0,
                other => panic!("weapon +{other:x} is not read"),
            }
        }
        fn set_weapon_u32(&mut self, _: (), _: u32, _: u32) {}
        fn target_id(&mut self, _: &()) -> u32 {
            if self.has(0xbdcb4a) { 1 } else { 0 }
        }
        fn target_flags(&mut self, _: &()) -> u8 {
            // bit 5 makes 0xc57280 / 0x63f2d0 run; bit 6 the target unit
            (self.has(0xbdca16) as u8) << 5 | ((self.has(0xbdca61) || self.has(0xbdcb4a)) as u8) << 6
        }
        fn record_u8(&mut self, _: (), o: u32) -> u8 {
            assert_eq!(o, 0x12);
            1
        }
        fn record_u64(&mut self, _: (), _: u32) -> u64 {
            1
        }
        fn unit_id(&mut self, _: ()) -> u32 {
            0
        }
        fn c57280(&mut self, _: ()) -> bool {
            self.call(0xbdca16, 0xc57280);
            true
        }
        fn target_unit(&mut self, _: &()) -> u64 {
            self.call(0xbdca61, 0x63f2d0);
            self.has(0xbdcae5) as u64
        }
        fn effect_handle(&mut self, _: (), _: u64) -> u64 {
            self.call(0xbdcae5, 0x201f7b0);
            if self.has(0xbdcb11) { 0x20 } else { 0x10 }
        }
        fn drop_handle(&mut self, _: u64) {}
        fn b221d0(&mut self, _: u64) -> Option<u32> {
            self.call(0xbdcb11, 0xb221d0);
            Some(0)
        }
        fn adcec0(&mut self, _: (), _: u32, _: u32) {
            self.call(0xbdcb4a, 0x2020ae0);
            self.call(0xbdcb5a, 0xadcec0);
        }
        fn new_context(&mut self, _: ()) -> u64 {
            for c in [(0xbdcb76, 0x63d3c0), (0xbdcb96, 0x63ef50), (0xbdcba2, 0xa22f20), (0xbdcbc0, 0x9b2bb0)] {
                self.call(c.0, c.1);
            }
            1
        }
        fn ctx_add_u32(&mut self, _: u64, _: u32, _: u32) {}
        fn ctx_set_u8(&mut self, _: u64, _: u32, _: u8) {}
        fn ctx_set_unit(&mut self, _: u64, _: ()) {
            self.call(0xbdcbf5, 0x63ef50);
        }
        fn a234e0(&mut self, _: u64) {
            self.call(0xbdcc04, 0xa234e0);
        }
        fn ctx_set_target(&mut self, _: u64, _: &()) {
            self.call(0xbdcc28, 0x6474b0);
        }
        fn a23630(&mut self, _: u64) {
            self.call(0xbdcc48, 0xa23630);
        }
        fn a22ef0(&mut self, _: u64, _: ()) {
            self.call(0xbdcc59, 0xa22ef0);
        }
        fn a22820(&mut self, _: u64, _: ()) {
            self.call(0xbdcc6a, 0xa22820);
        }
        fn ctx_b6e740(&mut self, _: u64, _: ()) {
            for c in [(0xbdccad, 0xb6e740), (0xbdccc8, 0xbf93b0), (0xbdccd9, 0xa22ce0), (0xbdcce4, 0xbf93b0)] {
                self.call(c.0, c.1);
            }
        }
        fn effect_run(&mut self, _: u64, _: u64) {
            self.call(0xbdcd10, 0xb2f150);
        }
        fn end_context(&mut self, _: u64) {
            self.call(0xbdcd34, 0x9b2ea0);
        }
        fn b30d10(&mut self, _: u64) {
            self.call(0xbdcf73, 0xb30d10);
        }
        fn key_empty(&mut self, key: u32) -> bool {
            assert_eq!(key, FIRE_TAG);
            self.call(0xbdcf7b, 0x634720);
            !self.has(0xbdcf90)
        }
        fn add_tag(&mut self, _: u64, _: u32, _: u32) {
            for c in [(0xbdcf90, 0x634690), (0xbdcfab, 0x634460), (0xbdcfd1, 0xa1f820)] {
                self.call(c.0, c.1);
            }
        }
        fn list_lookup(&mut self, _: (), list: u32, _: u64) -> u64 {
            self.list = list;
            self.call(0xbdc939, 0x5f3950);
            self.found() as u64
        }
        fn f2290(&mut self, _: u64) -> bool {
            self.call(0xbdc94f, 0x5f2290);
            !self.traced.iter().any(|c| c.0 == 0xbdc978 || c.0 == 0xbdc998)
        }
        fn list_u32(&mut self, _: (), _: u32, field: u32) -> u32 {
            match field {
                0x8 => self.traced.iter().filter(|c| c.0 == 0xbdc978).count() as u32,
                0xc => self.has(0xbdc998) as u32,
                _ => 0,
            }
        }
        fn behavior_add(&mut self, _: (), _: u64, _: u64) {
            self.call(0xbdc978, 0xa57760);
        }
        fn behavior_search(&mut self, _: (), _: u64) -> u64 {
            self.call(0xbdc998, 0xa963d0);
            self.has(0xbdc9ac) as u64
        }
        fn behavior_kind(&mut self, _: u64) -> u32 {
            self.virtual_call(0xbdc9ac);
            if self.has(0xbdc9bc) { 3 } else { 0 }
        }
        fn c1a830(&mut self, _: u64, _: u32) {
            self.call(0xbdc9bc, 0xc1a830);
        }
    }

    /// One traced fire (its list with the calls of `0xbdcf50` and the two `0xbdc900` inside its page).
    pub(crate) fn check_fire(run: &Run) {
        let traced = run.call_list();
        let mut r = Recorder { traced: traced.clone(), calls: Vec::new(), list: 0 };
        fire(&mut r, (), &());
        crate::trace_fixture::assert_same_calls(&r.calls, &traced);
    }

    #[test]
    fn fires_in_the_trace_format() {
        check_fire(&parse("call 1 0 bdc9e0 c88822 bdca16:c57280 bdca61:63f2d0 bdcae5:201f7b0 bdcb11:b221d0 \
                           bdcb4a:2020ae0 bdcb5a:adcec0 bdcb76:63d3c0 bdcb96:63ef50 bdcba2:a22f20 bdcbc0:9b2bb0 \
                           bdcbf5:63ef50 bdcc04:a234e0 bdcc28:6474b0 bdcc48:a23630 bdcc59:a22ef0 bdcc6a:a22820 \
                           0:bdcf50 bdcf73:b30d10 bdcf7b:634720 bdcf90:634690 bdcfab:634460 bdcfd1:a1f820 \
                           bdccad:b6e740 bdccc8:bf93b0 bdccd9:a22ce0 bdcce4:bf93b0 0:bdc900 bdc939:5f3950 \
                           bdcd10:b2f150 0:bdc900 bdc939:5f3950 bdcd34:9b2ea0\n", None)[0]);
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
