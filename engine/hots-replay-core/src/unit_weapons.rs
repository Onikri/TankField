//! The attack ability's tick `0xb927f0` (its `vt + 0xb0`, called by the components step [`crate::unit_components`])
//! and the weapons tick `0xbbce50` (Base98785). The weapons' own ticks (`vt + 0x60` = `0xc888d0`) and the functions
//! they call stay behind the host traits.
//!
//! [сессия sim-host, 2026-12-03] Sources: machine code of `0xb927f0..0xb92928` and `0xbbce50..0xbbd1e3`
//! (`decomp/scripts/dis_func.py`); the earlier models `model_b927f0` / `model_bbce50` of
//! `decomp/scripts/order_model.py` (checked on the order recordings); checked call by call on all attack ticks and
//! weapons ticks of loops 1000-1019 of snapshot_07 (`full_trace_tree.py --fixtures .. --watch b927f0,bbce50`).
//! The window has one weapon per unit: the weapons tick's second and third phase (more than one weapon: `0xbde220`,
//! the period sync `0xbde270`) are ported from the code and not yet seen in a trace.
//!
//! Ability (attack, `0xb927f0`): `+0x18` flags (bit 6 has a target, 7 ticking, 8 / 9 re-sort requests), `+0x20`
//! owner, `+0x6c`, `+0x88` the weapons container.
//! Container: `+0` active mask (u64), `+8` byte (bit 0: turrets), `+0xc` change counter, `+0xd` current weapon (`0x40`
//! = none), `+0xe` sync weapon, `+0x10` weapon count, `+0x20` the weapons (8 bytes each).
//! Weapon: `+8` link (record `+0xf0` period), `+0x18` start time, `+0x50` flags (bit 3 ranged value, 8 needs to be
//! current, 11 aligned, 16 period-synced), `+0x52` byte (bit 0: sync source).

/// "No weapon" in the container's current / sync byte.
pub const NO_WEAPON: u8 = 0x40;
/// `0xb92832`: `+0x6c` of an attack ability without a target.
pub const NO_TARGET_6C: u32 = 0x16b000;

/// The engine as the attack ability's tick sees it.
pub trait AttackHost {
    fn flags(&mut self) -> u32; // ability + 0x18
    fn set_flags(&mut self, v: u32);
    fn set_6c(&mut self, v: u32);
    fn has_owner(&mut self) -> bool; // ability + 0x20 != 0
    fn mask(&mut self) -> u64; // container + 0
    fn turrets(&mut self) -> bool; // container + 8 & 1
    fn b15780(&mut self);
    /// `0xb916f0(ability)`: the head attack order's target (`false` = 0); `second` = the call at `0xb92869`.
    fn target(&mut self, second: bool) -> bool;
    fn b15650(&mut self, at: u32);
    fn b155e0(&mut self);
    fn follow(&mut self); // 0xbbc7d0(container, target)
    fn weapons_tick(&mut self) -> bool; // 0xbbce50(container)
    fn turrets_tick(&mut self); // 0xbbc3e0(container, owner, target)
    fn bbbb00(&mut self, at: u32);
    fn bbb730(&mut self);
}

/// The whole tick `0xb927f0`.
pub fn attack_tick<H: AttackHost>(h: &mut H) {
    h.b15780();
    if !h.target(false) {
        let f = h.flags();
        if f >> 6 & 1 != 0 {
            h.set_flags(f & !0x40);
            h.b15650(0xb9282d);
        }
        h.set_6c(NO_TARGET_6C);
    }
    h.follow();
    let go_on = h.mask() == 0 || h.weapons_tick();
    if go_on && h.has_owner() {
        h.target(true);
        if h.turrets() {
            h.turrets_tick();
        }
    }
    let ticking = h.turrets() || h.mask() != 0;
    let f = h.flags();
    if ticking != (f >> 7 & 1 != 0) {
        h.set_flags(if ticking { f | 0x80 } else { f & !0x80 });
        if ticking {
            h.b155e0();
        } else {
            h.b15650(0xb928c5);
        }
    }
    let mut f = h.flags();
    if f >> 8 & 1 != 0 {
        h.set_flags(f & !0x100);
        h.b15650(0xb928e0);
        h.bbbb00(0xb928e8);
        f = h.flags();
    }
    if f >> 9 & 1 != 0 {
        h.set_flags(f & !0x200);
        h.b15650(0xb92903);
        h.bbb730();
        h.bbbb00(0xb92913);
    }
}

/// The engine as the weapons tick sees it (weapons by index in the container).
pub trait WeaponsHost {
    fn mask(&mut self) -> u64;
    fn set_mask(&mut self, v: u64);
    fn counter(&mut self) -> u8; // +0xc
    fn current(&mut self) -> u8; // +0xd
    fn set_current(&mut self, v: u8);
    fn sync(&mut self) -> u8; // +0xe
    fn set_sync(&mut self, v: u8);
    fn count(&mut self) -> u8; // +0x10
    fn start(&mut self, w: usize) -> u32; // weapon + 0x18
    fn weapon_flags(&mut self, w: usize) -> u32; // weapon + 0x50
    fn sync_source(&mut self, w: usize) -> bool; // weapon + 0x52 & 1
    /// `sext(record + 0xf0)` of the weapon's link.
    fn period_base(&mut self, w: usize) -> i32;
    fn game_time(&mut self) -> u32; // 0x980420
    /// `vt + 0x60(weapon, act, 1)`: the weapon's own tick.
    fn tick(&mut self, w: usize, act: bool);
    fn enabled(&mut self, w: usize, at: u32) -> bool; // 0xbddc10
    fn v88(&mut self, w: usize, at: u32) -> bool; // vt + 0x88
    fn ranged_value(&mut self, w: usize, at: u32) -> i32; // *0xbdc820(weapon, &out)
    fn align(&mut self, w: usize, top: i32, any: bool); // 0xbde220
    /// `sext([0xbda090(weapon) + 0x78])`: the speed.
    fn speed(&mut self, w: usize, at: u32) -> i32;
    fn set_period(&mut self, w: usize, period: i32, v88: bool); // 0xbde270
}

fn set_bit<H: WeaponsHost + ?Sized>(h: &mut H, i: usize, on: bool) {
    let bit = 1u64 << (i & 63);
    let m = h.mask();
    h.set_mask(if on { m | bit } else { m & !bit });
}

/// `(base << 12) / speed`, 64-bit signed (`0xbbd0b8`, `0xbbd150`).
pub fn weapon_period(base: i32, speed: i32) -> i64 {
    (i64::from(base) << 12) / i64::from(speed)
}

/// The whole weapons tick `0xbbce50`; `false` when a weapon's tick changed the container (counter `+0xc`).
pub fn weapons_tick<H: WeaponsHost>(h: &mut H) -> bool {
    let cur = h.current();
    let n = h.count();
    if cur != NO_WEAPON && h.mask() >> (cur & 63) & 1 == 0 {
        h.set_current(NO_WEAPON);
    }
    let (mut top, mut any) = (0i32, false);
    for i in 0..usize::from(n) {
        if h.mask() >> (i & 63) & 1 == 0 {
            continue;
        }
        let start = h.start(i);
        if start > h.game_time() {
            continue;
        }
        let needs_current = h.weapon_flags(i) >> 8 & 1 != 0;
        let counter = h.counter();
        let cur = h.current();
        let act = !(needs_current && cur != NO_WEAPON && i as u8 != cur);
        h.tick(i, act);
        if h.counter() != counter {
            return false;
        }
        let on = h.enabled(i, 0xbbcf2c);
        set_bit(h, i, on);
        if i as u8 == h.current() {
            if !needs_current || !h.v88(i, 0xbbcf58) {
                h.set_current(NO_WEAPON);
            }
        } else if h.current() == NO_WEAPON && needs_current && h.v88(i, 0xbbcf79) {
            h.set_current(i as u8);
            h.set_sync(i as u8);
        }
        if h.weapon_flags(i) >> 3 & 1 != 0 {
            let x = h.ranged_value(i, 0xbbcfa1);
            if top < x {
                top = x;
            }
            any |= h.v88(i, 0xbbcfbc);
        }
    }
    if n <= 1 {
        return true;
    }
    for i in 0..usize::from(n) {
        let f = h.weapon_flags(i);
        if f >> 11 & 1 != 0 && f >> 3 & 1 != 0 {
            h.align(i, top, any);
            let on = h.enabled(i, 0xbbd035);
            set_bit(h, i, on);
        }
    }
    let s = h.sync();
    if s == NO_WEAPON {
        return true;
    }
    let s = usize::from(s);
    if !h.sync_source(s) {
        return true;
    }
    let base = h.period_base(s);
    let speed = h.speed(s, 0xbbd0b1);
    let period = weapon_period(base, speed);
    let x = h.ranged_value(s, 0xbbd0d1);
    let ratio = (i64::from(x) << 12) / i64::from(period as i32);
    for i in 0..usize::from(n) {
        if i == usize::from(h.sync()) {
            continue;
        }
        let f = h.weapon_flags(i);
        if f >> 11 & 1 == 0 || f >> 16 & 1 == 0 {
            continue;
        }
        let base = h.period_base(i);
        let speed = h.speed(i, 0xbbd149);
        let mut p = weapon_period(base, speed);
        if !h.v88(s, 0xbbd168) {
            p = (i64::from(ratio as i32) * i64::from(p as i32)) >> 12;
        }
        let v = h.v88(s, 0xbbd188);
        h.set_period(i, p as i32, v);
        let on = h.enabled(i, 0xbbd19e);
        set_bit(h, i, on);
    }
    true
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run};

    type Call = (u32, u32);

    #[test]
    fn period_like_the_code() {
        assert_eq!(weapon_period(0x1000, 0x1000), 0x1000);
        assert_eq!(weapon_period(3, 2), 0x1800);
        assert_eq!(weapon_period(-3, 2), -0x1800);
        assert_eq!(weapon_period(1, 3), 0x555); // truncates toward 0 (idiv)
        assert_eq!(weapon_period(-1, 3), -0x555);
    }

    fn own(run: &Run, range: std::ops::Range<u32>) -> Vec<Call> {
        run.own_calls(range).into_iter().filter(|c| c.call.0 != 0).map(|c| c.call).collect()
    }

    // --- the attack tick: the ability's flags rebuilt from its calls
    struct Attack {
        traced: Vec<Call>,
        calls: Vec<Call>,
        flags: u32,
        /// The mask after the weapons tick (it can switch the last weapon off).
        mask_after: u64,
        ticked: bool,
    }

    impl Attack {
        fn has(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }
    }

    impl AttackHost for Attack {
        fn flags(&mut self) -> u32 {
            self.flags
        }
        fn set_flags(&mut self, v: u32) {
            self.flags = v;
        }
        fn set_6c(&mut self, _: u32) {}
        fn has_owner(&mut self) -> bool {
            self.has(0xb9286e)
        }
        fn mask(&mut self) -> u64 {
            if self.ticked { self.mask_after } else { self.has(0xb92859) as u64 }
        }
        fn turrets(&mut self) -> bool {
            self.has(0xb92887)
        }
        fn b15780(&mut self) {
            self.calls.push((0xb92807, 0xb15780));
        }
        fn target(&mut self, second: bool) -> bool {
            self.calls.push((if second { 0xb9286e } else { 0xb9280f }, 0xb916f0));
            second || !self.has(0xb92832) // 0 only seen through 0xb15650 (bit 6 was on)
        }
        fn b15650(&mut self, at: u32) {
            self.calls.push((at + 5, 0xb15650));
        }
        fn b155e0(&mut self) {
            self.calls.push((0xb928c3, 0xb155e0));
        }
        fn follow(&mut self) {
            self.calls.push((0xb9284b, 0xbbc7d0));
        }
        fn weapons_tick(&mut self) -> bool {
            self.calls.push((0xb92859, 0xbbce50));
            self.ticked = true;
            true
        }
        fn turrets_tick(&mut self) {
            self.calls.push((0xb92887, 0xbbc3e0));
        }
        fn bbbb00(&mut self, at: u32) {
            self.calls.push((at + 5, 0xbbbb00));
        }
        fn bbb730(&mut self) {
            self.calls.push((0xb92910, 0xbbb730));
        }
    }

    pub(crate) fn check_attack(run: &Run) {
        let traced = own(run, 0xb927f0..0xb92928);
        let has = |s: u32| traced.iter().any(|c| c.0 == s);
        // ticking after the weapons: switched on (0xb155e0) / off (0xb15650 at 0xb928c5), else as before
        let ticking = if has(0xb928c3) { true } else if has(0xb928ca) { false } else { has(0xb92887) || has(0xb92859) };
        let bit7 = if has(0xb928c3) { false } else if has(0xb928ca) { true } else { ticking };
        let flags = (has(0xb92832) as u32) << 6 | (bit7 as u32) << 7 | (has(0xb928e5) as u32) << 8
            | (has(0xb92908) as u32) << 9;
        let mask_after = (ticking && !has(0xb92887)) as u64;
        let mut a = Attack { traced: traced.clone(), calls: Vec::new(), flags, mask_after, ticked: false };
        attack_tick(&mut a);
        crate::trace_fixture::assert_same_calls(&a.calls, &traced);
    }

    // --- the weapons tick: a container of the traced weapons, their fields rebuilt from the calls
    #[derive(Default, Clone)]
    struct Weapon {
        start: u32,
        flags: u32,
    }

    struct Weapons {
        calls: Vec<Call>,
        tick: u32,
        v88: u32,
        mask: u64,
        current: u8,
        sync: u8,
        weapons: Vec<Weapon>,
    }

    impl WeaponsHost for Weapons {
        fn mask(&mut self) -> u64 {
            self.mask
        }
        fn set_mask(&mut self, v: u64) {
            self.mask = v;
        }
        fn counter(&mut self) -> u8 {
            0
        }
        fn current(&mut self) -> u8 {
            self.current
        }
        fn set_current(&mut self, v: u8) {
            self.current = v;
        }
        fn sync(&mut self) -> u8 {
            self.sync
        }
        fn set_sync(&mut self, v: u8) {
            self.sync = v;
        }
        fn count(&mut self) -> u8 {
            self.weapons.len() as u8
        }
        fn start(&mut self, w: usize) -> u32 {
            self.weapons[w].start
        }
        fn weapon_flags(&mut self, w: usize) -> u32 {
            self.weapons[w].flags
        }
        fn sync_source(&mut self, _: usize) -> bool {
            false
        }
        fn period_base(&mut self, _: usize) -> i32 {
            unreachable!("the period sync is not in the trace")
        }
        fn game_time(&mut self) -> u32 {
            self.calls.push((0xbbced8, 0x980420));
            0
        }
        fn tick(&mut self, _: usize, _: bool) {
            self.calls.push((0xbbcf16, self.tick));
        }
        fn enabled(&mut self, _: usize, at: u32) -> bool {
            self.calls.push((at, 0xbddc10));
            true
        }
        fn v88(&mut self, _: usize, at: u32) -> bool {
            self.calls.push((at, self.v88));
            true
        }
        fn ranged_value(&mut self, _: usize, at: u32) -> i32 {
            self.calls.push((at, 0xbdc820));
            0
        }
        fn align(&mut self, _: usize, _: i32, _: bool) {
            self.calls.push((0xbbd02d, 0xbde220));
        }
        fn speed(&mut self, _: usize, _: u32) -> i32 {
            unreachable!()
        }
        fn set_period(&mut self, _: usize, _: i32, _: bool) {
            unreachable!()
        }
    }

    pub(crate) fn check_weapons(run: &Run) {
        let traced = own(run, 0xbbce50..0xbbd1e3);
        let has = |s: u32| traced.iter().any(|c| c.0 == s);
        let target = |s: u32| traced.iter().find(|c| c.0 == s).map_or(0, |c| c.1);
        let ticks = traced.iter().filter(|c| c.0 == 0xbbced8).count();
        assert!(ticks <= 1 && !has(0xbbd02d), "more than one weapon is not in the trace");
        // one weapon: active, its time come when it ticked; bit 8 when 0xbbcf58 / 0xbbcf79 asked vt + 0x88 (it was
        // current already at 0xbbcf58), bit 3 when 0xbdc820 gave its value
        let weapon = Weapon {
            start: if has(0xbbcf16) { 0 } else { 1 },
            flags: ((has(0xbbcf58) || has(0xbbcf79)) as u32) << 8 | (has(0xbbcfa1) as u32) << 3,
        };
        let mut w = Weapons {
            calls: Vec::new(),
            tick: target(0xbbcf16),
            v88: [0xbbcf58, 0xbbcf79, 0xbbcfbc].iter().map(|s| target(*s)).find(|t| *t != 0).unwrap_or(0),
            mask: (ticks > 0) as u64,
            current: if has(0xbbcf58) { 0 } else { NO_WEAPON },
            sync: NO_WEAPON,
            weapons: vec![weapon; ticks.max(1)],
        };
        assert!(weapons_tick(&mut w));
        crate::trace_fixture::assert_same_calls(&w.calls, &traced);
    }

    #[test]
    fn ticks_in_the_trace_format() {
        for run in parse("call 1 0 b927f0 aa64a5 b92807:b15780 b9280f:b916f0 b9284b:bbc7d0 b92859:bbce50:R \
                          b9286e:b916f0 b928c3:b155e0\n", None) {
            check_attack(&run);
        }
        for run in parse("call 1 0 bbce50 b92859 bbced8:980420 bbcf16:c888d0:R bbcf2c:bddc10 bbcf79:c883b0 \
                          bbcfa1:bdc820 bbcfbc:c883b0\n\
                          call 1 0 bbce50 b92859 bbced8:980420 bbcf16:c888d0 bbcf2c:bddc10 bbcfa1:bdc820 \
                          bbcfbc:c883b0\n", None) {
            check_weapons(&run);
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
