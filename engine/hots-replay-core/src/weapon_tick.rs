//! A weapon's tick (Base98785): `0xc888d0` (weapon `vt + 0x60`, called by the weapons tick
//! [`crate::unit_weapons::weapons_tick`] at `0xbbcf16`) with the functions of its page that it enters: the attack step
//! `0xc88740` (state 1), the state-4 step `0xc884e0`, the stop event `0xc886b0`, and `0xc88670` (the weapon refresh
//! that re-enters `vt + 0x60` while idle), and the search `0xc87480` (states 0 / 5 and the attack reset: check the
//! target, wait for the cooldown, launch the record's effect and begin an attack). The state handlers `0xc86700` /
//! `0xc86ae0`, the target queries and the effect's own functions stay behind [`WeaponHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources: machine code of `0xc888d0..0xc88b9e` (jump table `0xc88ba0`: states 0..5 ->
//! `0xc88b64`, `0xc889d9`, `0xc88b23`, `0xc88b31`, `0xc88b3f`, `0xc88b4d`), `0xc88740..0xc888cd`, `0xc884e0..0xc88640`,
//! `0xc886b0..0xc8873e`, `0xc88670..0xc886a4`, `0xc88380`, `0xc87480..0xc88304` (point decoder jump table `0xc88304`),
//! `0xbdeff0..0xbdf155`
//! (`decomp/scripts/dis_func.py`); checked call by call on every
//! invocation of loops 1000-1019 of snapshot_07 (`full_trace_tree.py --fixtures .. --watch`, `tests::check_*`).
//!
//! Weapon data: `+0x8` the weapon link (handle, low 5 bits = record index), `+0x10` the unit, `+0x28` the target
//! (u32, handle, .., u16 `+0x20`, u8 `+0x22`), `+0x50` flags (bit 8: face the target, 15: a point target, 18, 19: in an
//! attack, 20, 22: stop event pending, 23, 24: `0 < +0x98 <= +0x94`, 26), `+0x54` the state, `+0x88` the time of the
//! last refresh, `+0x8c` the cooldown, `+0x90` the period divisor, `+0x94` / `+0x98`, `+0x9c` / `+0xa0` a queued
//! cooldown. Unit `+0x30` bits 45 (weapons held) and 51 (reset the attack).
//!
//! The weapon link's object (`[w + 8] & ~0x1f`): `+0x13c` / `+0x140` the period limits, `+0x144` the pre-delay,
//! `+0x14c` the warning lead, `+0x150` the swing, `+0x1b0` / `+0x1b4` the random range, `+0x1b8` / `+0x1bc` the
//! damage point window; its record (`[object + 0x70][index]`): `+0x10` flags, `+0x11c` the turn mode, `+0xf0` the
//! period, `+0x118` flags (bit 4: the damage point window), `+0x68..+0xf0` the effect.

/// The engine as a weapon's tick sees it.
pub trait WeaponHost {
    type Weapon: Copy;
    /// A local copy of the weapon's target (`0x63d3c0`-initialised, released at the end).
    type Target;

    /// The code calls ported function `target` with return address `ret` (no work in the engine; the checks use it
    /// to rebuild the trace's view: a call inside one page is not seen, its callee's calls count as the caller's).
    fn enter(&mut self, _ret: u32, _target: u32) {}
    fn leave(&mut self) {}
    /// The next call is a tail jump (`jmp`): its return address is the current function's own.
    fn tail(&mut self) {}

    fn u8_at(&mut self, w: Self::Weapon, offset: u32) -> u8;
    fn set_u8(&mut self, w: Self::Weapon, offset: u32, value: u8);
    fn u32_at(&mut self, w: Self::Weapon, offset: u32) -> u32;
    fn set_u32(&mut self, w: Self::Weapon, offset: u32, value: u32);
    fn i32_at(&mut self, w: Self::Weapon, offset: u32) -> i32 {
        self.u32_at(w, offset) as i32
    }
    fn set_i32(&mut self, w: Self::Weapon, offset: u32, value: i32) {
        self.set_u32(w, offset, value as u32)
    }
    /// `[[w + 0x10] + 0x30]`.
    fn unit_flags(&mut self, w: Self::Weapon) -> u64;
    /// The weapon link's record: `[([w + 8] & ~0x1f) + 0x70][[w + 8] & 0x1f]`, its `+0x10`.
    fn record_flags(&mut self, w: Self::Weapon) -> u32;

    // 0xc888d0
    /// `0xbde3c0(w)`.
    fn bde3c0(&mut self, w: Self::Weapon);
    /// `*0xb17a60(scale, &tmp)`: the time step; scale = unit `+0x294`, or the global `0x2f3d450` when unit
    /// `+0x3b & 0x20`.
    fn time_step(&mut self, w: Self::Weapon) -> i32;
    /// The local target `{0, handle 0x10, 0x63d3c0(..), +0x1c = 0x40000000, +0x20 = 0xf, +0x22 = 0}`.
    fn new_target(&mut self) -> Self::Target;
    /// `0xbddce0(w, w + 0x28, 0x11)`.
    fn target_in_range(&mut self, w: Self::Weapon) -> bool;
    /// `0xbdde20(w, 0x63e130(w + 0x28, &tmp), 0x10)`.
    fn target_point_in_range(&mut self, w: Self::Weapon) -> bool;
    /// The local target = `w + 0x28` (u32, handle `0x6474b0`, u16 `+0x20`, u8 `+0x22`).
    fn copy_target(&mut self, w: Self::Weapon, t: &mut Self::Target);
    /// `0xbdc330(w, t, 1)`.
    fn bdc330(&mut self, w: Self::Weapon, t: &mut Self::Target, mode: u32);
    /// The byte `+0x20` of the local target.
    fn target_flags(&mut self, t: &Self::Target) -> u8;
    /// The local target's handle released (`0x16046d0` when its count drops to 0).
    fn drop_target(&mut self, t: Self::Target);
    /// `vt + 0xe8` (stop).
    fn stop(&mut self, w: Self::Weapon);
    /// `vt + 0x90` (busy: `0xc88380` for this class).
    fn busy(&mut self, w: Self::Weapon) -> bool;
    /// `0xc87480(w, active)`: the search (states 0 / 5, the attack reset).
    fn search(&mut self, w: Self::Weapon, active: bool) -> u32;
    /// `0xc86700(w, active)` (state 2).
    fn c86700(&mut self, w: Self::Weapon, active: bool) -> u32;
    /// `0xc86ae0(w, active)` (state 3).
    fn c86ae0(&mut self, w: Self::Weapon, active: bool) -> u32;

    // 0xc88740
    /// `0xbde190(w, what)` (`what` an address: `0x37633e8`, `0x3763368`, `0x37632f0`).
    fn bde190(&mut self, w: Self::Weapon, what: u32);
    /// `0xbda090(w)`: an object (the attack step compares its byte `+0x94` across `0xbdc9e0`; the search divides by
    /// its i32 `+0x78`).
    fn bda090(&mut self, w: Self::Weapon) -> u64;
    fn object_u8(&mut self, object: u64, offset: u32) -> u8;
    fn object_i32(&mut self, object: u64, offset: u32) -> i32;
    /// `0xbde0b0(w)`.
    fn bde0b0(&mut self, w: Self::Weapon);
    /// `0xbdc9e0(w, t)`: the fire ([`crate::weapon_fire::fire`]).
    fn bdc9e0(&mut self, w: Self::Weapon, t: &Self::Target);
    /// `0xc868a0(w, &local)` -> the handle's record, its i32 `+0x150` (the handle released after).
    fn c868a0_150(&mut self, w: Self::Weapon) -> i32;
    /// `0xbdc7a0(w)`.
    fn bdc7a0(&mut self, w: Self::Weapon);

    // 0xc886b0
    /// The event: `0x2020ae0(w + 8, &tmp)`, `0x6344a0(&local, ..)`, `0x1b7b6b0(&event, &local, 0x37633b8)`,
    /// `0x1aba6d0([unit + 0x210], ..)`, `0x1b7b740(&event)`, the local's `vt + 0x18` when not 0.
    fn stop_event(&mut self, w: Self::Weapon);

    // 0xc884e0
    /// `0xbdbe10(w, w + 0x28, 0xc)`.
    fn bdbe10(&mut self, w: Self::Weapon) -> bool;
    /// A copy of the weapon link checked by `0x2020aa0(&copy, 1)` (failed: the handle `0x10`), its record's i32 `+0x120`.
    fn link_record_120(&mut self, w: Self::Weapon) -> i32;

    // 0xc88670
    /// `0x980420()`.
    fn game_time(&mut self) -> u32;
    /// `vt + 0x60(w, 0, 0)` (`0xc888d0` for this class: [`weapon_tick`]).
    fn tick_virtual(&mut self, w: Self::Weapon);

    // 0xc87480
    /// The effect copy of the record (`0x5f83f0`-initialised local, released at the end).
    type Effect;
    fn unit_u8(&mut self, w: Self::Weapon, offset: u32) -> u8;
    fn unit_i32(&mut self, w: Self::Weapon, offset: u32) -> i32;
    /// `0xbdc820(w, &a)`: `a` (i32; < 0, = 0 or > 0: the time left).
    fn bdc820(&mut self, w: Self::Weapon) -> i32;
    /// `0xbdc2e0(w)`.
    fn bdc2e0(&mut self, w: Self::Weapon);
    /// A copy of the weapon link `[w + 8]` checked by `0x2020aa0(&copy, 1)` (failed: the handle `0x10`).
    fn link_checked(&mut self, w: Self::Weapon) -> u64;
    /// The copy released (`0x16046d0` when its count drops to 0).
    fn link_drop(&mut self, link: u64);
    /// The link's record (`[(link & ~0x1f) + 0x70][link & 0x1f]`): its u32 at `offset`.
    fn link_record_u32(&mut self, link: u64, offset: u32) -> u32;
    /// The link's object (`link & ~0x1f`): its i32 at `offset`.
    fn link_object_i32(&mut self, link: u64, offset: u32) -> i32;
    /// The local target = `w + 0x28` (u32, handle `0x645c50`, u16 `+0x20`, u8 `+0x22`).
    fn load_target(&mut self, w: Self::Weapon) -> Self::Target;
    /// `0xbe0110(w, &result, t, flags)`: the result's code (its handle copied by `0x335b20`).
    fn be0110(&mut self, w: Self::Weapon, t: &Self::Target, flags: u32) -> u32;
    /// `0xbe02a0(w, &result, point, flags)`: the result's code (its handle copied by `0x335b20`).
    fn be02a0(&mut self, w: Self::Weapon, point: u64, flags: u32) -> u32;
    /// `0xbdbe10(w, t, 0xc)`.
    fn bdbe10_at(&mut self, w: Self::Weapon, t: &Self::Target) -> bool;
    /// `0x63e130(t, &tmp)`: the target's point.
    fn target_point(&mut self, t: &Self::Target) -> u64;
    /// `0x63f2d0(t)`: the target's unit (0 = none).
    fn target_unit(&mut self, t: &Self::Target) -> u64;
    /// The point codec's variant `[0x3366118]`.
    fn point_variant(&mut self) -> u32;
    /// Decoder `variant` ([`crate::unit_pass::POINT_DECODERS`]) on the unit's point `unit + 0x60`.
    fn decode_point(&mut self, variant: usize, unit: u64) -> u64;
    /// `0xbdd320(w, point, early)`: facing the point.
    fn bdd320(&mut self, w: Self::Weapon, point: u64, early: bool) -> bool;
    /// `0x5f83f0(&e)`, then `e` = the record's `+0x68..+0xf0` (the references `+0x98` / `+0xb0` taken by their
    /// `vt + 0x10`, the local's old ones released by `vt + 0x18`), `e + 0x88` = the unit, `e + 0x78` = `object`,
    /// `e + 0x98` / `+0x99` = unit `+0x44`.
    fn effect_from_record(&mut self, w: Self::Weapon, link: u64, object: u64, unit_44: u8) -> Self::Effect;
    /// `0xaae400(&out, &e, 0)`: `out.0` (0 = the effect can run).
    fn aae400(&mut self, e: &Self::Effect) -> u32;
    /// `0xaacd60(&e)`: the effect launched.
    fn aacd60(&mut self, e: &Self::Effect);
    /// The local effect's references `+0x38`, `+0x20` released (`vt + 0x18` when not 0).
    fn effect_drop(&mut self, e: Self::Effect);
    /// `0xb61e60(stream)`.
    fn random_stream(&mut self, stream: u32) -> u64;
    /// `0x1f1cf40(stream)` ([`crate::random::EngineRandom::next`]).
    fn random_next(&mut self, stream: u64) -> u32;
    /// `*0x1f22b70(&[lo, hi], &out, stream)`.
    fn random_fixed(&mut self, lo: i32, hi: i32, stream: u64) -> i32;
    /// The warning `0x280e60(.., 0x26f1b40)` .. `0x280220` (link object `+0x13c` > `+0x140`).
    fn warn_period_limits(&mut self, link: u64);
    /// The warning `0x280e60(.., 0x26f1bc0)` .. `0x280220` (link object `+0x13c` < `0x1000`).
    fn warn_period_short(&mut self, link: u64);
    /// The attack event: `0x2020ae0(w + 8, &tmp)`, `0x6344a0(&local, ..)`, `0x1b7b5f0(&event, &local, 0x3763410,
    /// w + 0x28, factor * 2^-12 as f32)`, `0x1aba6d0([unit + 0x210], ..)`, `0x1b7b740(&event)`, the local's
    /// `vt + 0x18` when not 0.
    fn attack_event(&mut self, w: Self::Weapon, factor: i32);
    /// `0xbde370(w, period)`.
    fn bde370(&mut self, w: Self::Weapon, period: i32);
    /// `0xaddd80(&[unit + 0x10], &[target unit + 0x10], 0x2020ae0(&link, &tmp))`.
    fn target_unit_event(&mut self, w: Self::Weapon, link: u64, unit: u64);

    // 0xbdeff0
    /// The weapon link's record (`[w + 8]`): its u32 at `offset`.
    fn record_u32(&mut self, w: Self::Weapon, offset: u32) -> u32;
    /// The chance modifiers (multiplier, addend, flat) of the local `{6, 0, 0x1000, 0, 0}`, changed by
    /// `0xa58e90(unit + 0x148, &local)` when unit `+0x154 & 2`.
    fn chance_modifiers(&mut self, w: Self::Weapon) -> (i32, i32, i32);
    /// The event of bit 14 switched: `0x2020ae0(w + 8, &tmp)`, `0x6344a0(&local, ..)`, `0x1b7b560(&event, &local,
    /// on ? 0x37622f8 : 0x37622d0)`, `0x9b44b0(unit, ..)`, `0x1b7b740(&event)`, the local's `vt + 0x18` when not 0.
    fn chance_event(&mut self, w: Self::Weapon, on: bool);
}

fn update_u32<H: WeaponHost>(h: &mut H, w: H::Weapon, offset: u32, f: impl FnOnce(u32) -> u32) {
    let v = h.u32_at(w, offset);
    h.set_u32(w, offset, f(v));
}

/// `0xc888d0(w, active, tick)`: one weapon tick.
pub fn weapon_tick<H: WeaponHost>(h: &mut H, w: H::Weapon, active: bool, tick: bool) {
    h.bde3c0(w);
    if tick {
        for offset in [0x8c, 0x98] {
            if h.i32_at(w, offset) > 0 {
                let step = h.time_step(w);
                let left = h.i32_at(w, offset).wrapping_sub(step);
                h.set_i32(w, offset, left);
            }
        }
    }
    let left = h.i32_at(w, 0x98);
    let on = left > 0 && left <= h.i32_at(w, 0x94);
    update_u32(h, w, 0x50, |f| if on { f | 1 << 24 } else { f & !(1 << 24) });
    if h.record_flags(w) >> 17 & 1 == 0 && h.unit_flags(w) >> 45 & 1 != 0 {
        return;
    }
    // the handlers' results; 0 for the paths that go straight to the tail (0xc88b77)
    let result = match h.u8_at(w, 0x54) {
        0 => h.search(w, active),
        1 => state_attack(h, w, active),
        2 => h.c86700(w, active),
        3 => h.c86ae0(w, active),
        4 => {
            h.enter(0xc88b4b, 0xc884e0);
            let r = state_4(h, w, active);
            h.leave();
            r
        }
        5 if h.i32_at(w, 0x8c) <= 0 => {
            h.set_u8(w, 0x54, 0);
            h.set_i32(w, 0x8c, 0);
            h.search(w, active)
        }
        _ => 0,
    };
    if result == 1 {
        return;
    }
    if !h.busy(w) {
        h.enter(0xc88b8f, 0xc886b0);
        stop_event(h, w);
        h.leave();
        update_u32(h, w, 0x50, |f| f & !(1 << 26));
    }
}

/// State 1 of `0xc888d0` (`0xc889d9`): the target still in range -> the attack step on a copy of it; else stop, and
/// the attack step on the empty copy only when the stop left the state at 1.
fn state_attack<H: WeaponHost>(h: &mut H, w: H::Weapon, active: bool) -> u32 {
    let mut t = h.new_target();
    let ok = if h.u32_at(w, 0x50) >> 15 & 1 == 0 { h.target_in_range(w) } else { h.target_point_in_range(w) };
    if ok {
        h.copy_target(w, &mut t);
        if h.u32_at(w, 0x50) >> 15 & 1 != 0 {
            h.bdc330(w, &mut t, 1);
        }
    } else {
        h.stop(w);
        if h.u8_at(w, 0x54) != 1 {
            h.drop_target(t);
            return 0;
        }
    }
    h.enter(0xc88ac4, 0xc88740);
    let r = attack_step(h, w, active, &mut t);
    h.leave();
    h.drop_target(t);
    r
}

/// `0xc88740(w, active, target)`: the attack step. 1 = still attacking (the object's `+0x94` changed across
/// `0xbdc9e0`); a reset (the queued cooldown ran out or unit bit 51) re-enters the search; otherwise, once the cooldown
/// is over, state 2 with the cooldown += `(record +0x150 << 12) / +0x90` and on to `0xc86700`.
pub fn attack_step<H: WeaponHost>(h: &mut H, w: H::Weapon, active: bool, t: &mut H::Target) -> u32 {
    update_u32(h, w, 0x50, |f| f | 1 << 19);
    if h.u32_at(w, 0x50) >> 23 & 1 != 0 {
        h.bde190(w, 0x37633e8);
        update_u32(h, w, 0x50, |f| f & !(1 << 23));
    }
    let reset = if h.u8_at(w, 0xa0) != 0 {
        let queued = h.i32_at(w, 0x9c);
        h.set_u8(w, 0xa0, 0);
        h.set_u8(w, 0x54, 5);
        h.set_i32(w, 0x8c, queued);
        if queued > 0 {
            return 0;
        }
        true
    } else {
        h.unit_flags(w) >> 51 & 1 != 0
    };
    if reset {
        h.set_u8(w, 0x54, 0);
        h.set_i32(w, 0x8c, 0);
        h.tail();
        return h.search(w, false);
    }
    if h.i32_at(w, 0x8c) > 0 {
        return 0;
    }
    let object = h.bda090(w);
    if h.target_flags(t) & 0x30 != 0 {
        let before = h.object_u8(object, 0x94);
        if h.u32_at(w, 0x50) >> 8 & 1 != 0 {
            h.bde0b0(w);
        }
        h.bdc9e0(w, t);
        if before != h.object_u8(object, 0x94) {
            return 1;
        }
        if h.u8_at(w, 0x54) != 1 {
            return 0;
        }
    }
    h.set_u8(w, 0x54, 2);
    let swing = h.c868a0_150(w) as i64;
    let divisor = h.i32_at(w, 0x90) as i64;
    let cooldown = h.i32_at(w, 0x8c).wrapping_add(((swing << 12) / divisor) as i32);
    h.set_i32(w, 0x8c, cooldown);
    h.bdc7a0(w);
    h.tail();
    h.c86700(w, active)
}

/// `0xc886b0(w)`: the stop event, once per `+0x50` bit 22.
pub fn stop_event<H: WeaponHost>(h: &mut H, w: H::Weapon) {
    let f = h.u32_at(w, 0x50);
    if f >> 22 & 1 == 0 {
        return;
    }
    h.set_u32(w, 0x50, f & !(1 << 22));
    h.stop_event(w);
}

/// `0xc884e0(w, active)` (state 4): the bit-18 target check, wait for the cooldown, then back to the search (state
/// 0; the cooldown cleared when the link record's `+0x120` > 0).
pub fn state_4<H: WeaponHost>(h: &mut H, w: H::Weapon, active: bool) -> u32 {
    if h.u32_at(w, 0x50) >> 18 & 1 != 0 && !h.bdbe10(w) {
        update_u32(h, w, 0x50, |f| f & !(1 << 18));
        update_u32(h, w, 0x50, |f| f | 1 << 20);
    }
    if h.i32_at(w, 0x8c) > 0 {
        return 0;
    }
    if h.link_record_120(w) > 0 {
        h.set_i32(w, 0x8c, 0);
    }
    h.set_u8(w, 0x54, 0);
    h.tail();
    h.search(w, active)
}

/// `0xc88670(w)`: the refresh time, and an idle weapon (state 0) ticks once more without time (`vt + 0x60(w, 0, 0)`).
pub fn refresh<H: WeaponHost>(h: &mut H, w: H::Weapon) {
    let now = h.game_time();
    h.set_u32(w, 0x88, now);
    if h.u8_at(w, 0x54) == 0 {
        h.tail();
        h.tick_virtual(w);
    }
}

/// Bit 23 of `+0x50` cleared with `0xbde190(w, 0x3763368)` (the search's exits).
fn clear_23<H: WeaponHost>(h: &mut H, w: H::Weapon) {
    let f = h.u32_at(w, 0x50);
    if f >> 23 & 1 != 0 {
        h.set_u32(w, 0x50, f & !(1 << 23));
        h.bde190(w, 0x3763368);
    }
}

/// `0xc87480(w, active)`: the search. Bits 18..21 of `+0x50` cleared (19 restored before the attack); the time left
/// `a` (`0xbdc820`); no target (bit 25, no bit 5 or target flags `+0x48 & 0x30` = 0) or bit 26 -> 0. The target check
/// (`0xbe0110`, or for a point target `0xbdc330` + `0xbe02a0`; codes `0xbf` / `0x46` with `0xbdbe10`: drop the target),
/// the turn mode (record `+0x11c`), facing (`0xbdd320`); then, active and not held, the warning, and with `a <= 0` the
/// attack: the effect (`0xaae400` code 0, `0xbdeff0`, `0xaacd60`), the period, the speed factor `+0x90`, state 1, the
/// cooldown `+0x8c`, the damage point window `+0x94` / `+0x98`, and the attack step [`attack_step`].
pub fn search<H: WeaponHost>(h: &mut H, w: H::Weapon, active: bool) -> u32 {
    let f0 = h.u32_at(w, 0x50);
    let (was_18, keep_19, was_20, was_21) = (f0 >> 18 & 1 != 0, f0 >> 19 & 1 != 0, f0 >> 20 & 1 != 0, f0 >> 21 & 1 != 0);
    h.set_u32(w, 0x50, f0 & 0xffc3_ffff);
    let a = h.bdc820(w);
    if a < 0 {
        h.bdc2e0(w);
    }
    let f = h.u32_at(w, 0x50);
    if f >> 25 & 1 != 0 || f >> 5 & 1 == 0 || h.u8_at(w, 0x48) & 0x30 == 0 {
        clear_23(h, w);
        return 0;
    }
    let link = h.link_checked(w);
    if h.u32_at(w, 0x50) >> 26 & 1 != 0 {
        clear_23(h, w);
        update_u32(h, w, 0x50, |f| f & 0xfbff_7fdf);
        h.link_drop(link);
        return 0;
    }
    let turn = h.link_record_u32(link, 0x11c);
    let now = h.game_time();
    let f = h.u32_at(w, 0x50);
    let early = h.u32_at(w, 0x88) < now && was_20 && !was_21 && f & 0x20010 == 0;
    let face = f >> 8 & 1 != 0;
    let mut t = h.load_target(w);
    let unit_state = h.unit_u8(w, 0xa3);
    let r = 'body: {
        let code = if h.u32_at(w, 0x50) >> 15 & 1 == 0 {
            let code = h.be0110(w, &t, (early as u32) << 4 | 0x41);
            if (code == 0xbf || code == 0x46) && h.bdbe10_at(w, &t) {
                clear_23(h, w);
                h.enter(0xc87767, 0xc886b0);
                stop_event(h, w);
                h.leave();
                if was_18 && face && unit_state == 4 {
                    h.stop(w);
                } else {
                    update_u32(h, w, 0x50, |f| f | 1 << 18);
                }
                break 'body 0;
            }
            code
        } else {
            h.bdc330(w, &mut t, early as u32);
            let point = h.target_point(&t);
            h.be02a0(w, point, (early as u32) << 4)
        };
        if code != 0 {
            clear_23(h, w);
            update_u32(h, w, 0x50, |f| f & 0xffff_7fdf);
            break 'body 0;
        }
        // the turn mode: 0 waits while the unit moves (unless in states 6, 7, 0xb and slower than +0x114)
        let mode_bit = |h: &mut H| if h.link_record_u32(link, 0x10) >> 2 & 1 != 0 { 1 << 20 } else { 1 << 18 };
        match turn {
            0 => {
                update_u32(h, w, 0x50, |f| f | 1 << 20);
                let allowed = unit_state.wrapping_sub(6) <= 1 || unit_state == 0xb;
                let (vx, vy) = (h.unit_i32(w, 0x74), h.unit_i32(w, 0x78));
                if vx | vy != 0 {
                    if !allowed {
                        break 'body 0;
                    }
                    let limit = h.unit_i32(w, 0x114) as i64;
                    let (vx, vy) = (vx as i64, vy as i64);
                    if (vx * vx + vy * vy) as u64 >= (limit * limit) as u64 {
                        break 'body 0;
                    }
                }
            }
            1 => {
                let settled = unit_state.wrapping_sub(6) & 0xfa == 0 && unit_state != 0xa;
                if unit_state > 5 && !settled {
                    let bit = mode_bit(h);
                    update_u32(h, w, 0x50, |f| f | bit);
                    break 'body 0;
                }
                update_u32(h, w, 0x50, |f| f | 1 << 20);
            }
            2 => {
                let bit = mode_bit(h);
                update_u32(h, w, 0x50, |f| f | bit);
            }
            _ => {}
        }
        let unit = if h.target_flags(&t) >> 6 & 1 != 0 { h.target_unit(&t) } else { 0 };
        let facing = if unit != 0 {
            let variant = h.point_variant();
            let point = if variant <= 15 { h.decode_point(variant as usize, unit) } else { 0 };
            h.bdd320(w, point, early)
        } else {
            let point = h.target_point(&t);
            h.bdd320(w, point, early)
        };
        if !facing {
            break 'body 0;
        }
        if !active {
            clear_23(h, w);
            break 'body 0;
        }
        if h.unit_flags(w) >> 51 & 1 != 0 || (h.unit_u8(w, 0x14d) as i8) < 0 {
            break 'body 0;
        }
        if keep_19 {
            update_u32(h, w, 0x50, |f| f | 1 << 19);
        }
        let lead = h.link_object_i32(link, 0x14c);
        if lead > 0 && a < lead {
            let f = h.u32_at(w, 0x50);
            if f >> 19 & 1 != 0 && f >> 23 & 1 == 0 {
                h.bde190(w, 0x37632f0);
                update_u32(h, w, 0x50, |f| f | 1 << 23);
            }
        }
        if a > 0 {
            break 'body 0;
        }
        let unit_44 = h.unit_u8(w, 0x44);
        let object = h.bda090(w);
        let effect = h.effect_from_record(w, link, object, unit_44);
        let r = 'attack: {
            if h.aae400(&effect) != 0 {
                break 'attack 0;
            }
            h.enter(0xc87d98, 0xbdeff0);
            chance_roll(h, w);
            h.leave();
            h.aacd60(&effect);
            let base = (h.link_record_u32(link, 0xf0) as i32 as i64) << 12;
            let mut p = (base / h.object_i32(object, 0x78) as i64) as i32;
            let (lo, hi) = (h.link_object_i32(link, 0x1b0), h.link_object_i32(link, 0x1b4));
            if hi >= lo {
                let stream = h.random_stream(0xe);
                p = h.random_fixed(lo, hi, stream).wrapping_add(p);
            }
            let (min, max) = (h.link_object_i32(link, 0x13c), h.link_object_i32(link, 0x140));
            let clamped = if p < min { min } else if max < p { max } else { p };
            let total = a.wrapping_add(clamped);
            if min > max {
                h.warn_period_limits(link);
            }
            if h.link_object_i32(link, 0x13c) < 0x1000 {
                h.warn_period_short(link);
            }
            let period = if total >= 0x1000 { total } else { 0x1000 };
            let pre = h.link_object_i32(link, 0x144).wrapping_add(a).max(0);
            let rounded = (period.wrapping_add(0xfff) as u32 & 0xffff_f000) as i32;
            let swing = h.link_object_i32(link, 0x150).wrapping_add(pre);
            let factor =
                if swing > rounded { ((((swing as i64) << 12) / rounded as i64) as i32).wrapping_add(1) } else { 0x1000 };
            h.set_i32(w, 0x90, factor);
            h.enter(0xc88099, 0xc886b0);
            stop_event(h, w);
            h.leave();
            let f = h.u32_at(w, 0x50);
            if f >> 5 & 1 != 0 && h.u8_at(w, 0x48) & 0x30 != 0 {
                h.set_u32(w, 0x50, f | 1 << 22);
                h.attack_event(w, factor);
            }
            h.set_u8(w, 0x54, 1);
            update_u32(h, w, 0x50, |f| f | 1 << 21);
            let cooldown = (((pre as i64) << 12) / h.i32_at(w, 0x90) as i64) as i32;
            h.set_i32(w, 0x8c, cooldown);
            h.bde370(w, period);
            let (window_lo, window_hi) = if h.link_record_u32(link, 0x118) >> 4 & 1 != 0 {
                let start = if h.u8_at(w, 0x52) & 1 != 0 { 0 } else { h.link_object_i32(link, 0x1b8) };
                let length = h.link_object_i32(link, 0x1bc);
                let room = 0x7fff_ffffi32.wrapping_sub(start);
                let length = if length < 0 { 0 } else if room < length { room } else { length };
                let divisor = h.i32_at(w, 0x90) as i64;
                let end = length.wrapping_add(start);
                let hi = (((end.min(period) as i64) << 12) / divisor) as i32;
                let lo = hi.wrapping_sub((((start.min(period) as i64) << 12) / divisor) as i32);
                (lo, hi)
            } else {
                (0, 0)
            };
            h.set_i32(w, 0x94, window_lo);
            h.set_i32(w, 0x98, window_hi);
            let on = window_hi > 0 && window_hi <= window_lo;
            update_u32(h, w, 0x50, |f| if on { f | 1 << 24 } else { f & !(1 << 24) });
            if unit != 0 {
                h.target_unit_event(w, link, unit);
            }
            h.enter(0xc882a1, 0xc88740);
            let r = attack_step(h, w, active, &mut t);
            h.leave();
            r
        };
        h.effect_drop(effect);
        r
    };
    h.drop_target(t);
    h.link_drop(link);
    r
}

/// `0xbdeff0(w)`: the chance roll before an attack: bit 14 of `+0x50` = a draw of stream `0xe` (`& 0xfff`) below
/// `((record +0x100 + addend) * multiplier >> 12) + flat`; a switch of the bit sends its event.
pub fn chance_roll<H: WeaponHost>(h: &mut H, w: H::Weapon) {
    let (multiplier, addend, flat) = h.chance_modifiers(w);
    let before = h.u32_at(w, 0x50) >> 14 & 1 != 0;
    let base = (h.record_u32(w, 0x100) as i32).wrapping_add(addend) as i64;
    let chance = ((base.wrapping_mul(multiplier as i64) >> 12) as i32).wrapping_add(flat);
    let stream = h.random_stream(0xe);
    let on = ((h.random_next(stream) & 0xfff) as i32) < chance;
    update_u32(h, w, 0x50, |f| if on { f | 1 << 14 } else { f & !(1 << 14) });
    if on != before {
        h.chance_event(w, on);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run};
    use crate::unit_pass::POINT_DECODERS;
    use std::collections::HashMap;

    type Call = (u32, u32);

    /// The return addresses of the 16 decoder calls of `0xc87480` (jump table `0xc88304`, variant order).
    const DECODER_SITES: [u32; 16] = [
        0xc87a0c, 0xc87a1b, 0xc87a2a, 0xc87a39, 0xc87a48, 0xc87a57, 0xc87a63, 0xc87a6f, 0xc87a7b, 0xc87a87, 0xc87a93,
        0xc87a9f, 0xc87aab, 0xc87ab7, 0xc87ac3, 0xc87acf,
    ];
    /// The exits of `0xc87480` that clear bit 23 (`0xbde190` return addresses).
    const SEARCH_CLEAR_23: [u32; 5] = [0xc882f3, 0xc875ed, 0xc8775f, 0xc8783c, 0xc87b46];

    struct Frame {
        ret: u32,
        target: u32,
        inferred: bool,
    }

    /// The recorder: the calls of one traced invocation as the page trace shows them - a call inside one page is
    /// not seen and its callee's calls count as the caller's (an inferred frame); a ported function entered by a
    /// real call has a frame of its own (its calls are not in the list); a tail jump of an inferred frame is a call
    /// from its return address, a tail jump of the traced function itself puts the target's calls in its list.
    /// Decisions (flags, state, results) come from the calls in the list; the call sites from the function the code
    /// is in.
    struct Recorder {
        full: Vec<Call>,
        traced: Vec<Call>,
        calls: Vec<Call>,
        root: u32,
        root_inferred: bool,
        stack: Vec<Frame>,
        tail: bool,
        mem: HashMap<u32, u32>,
        steps: u32,
        reads_94: u32,
        /// The last function called from behind the host.
        last: u32,
        unit_point: bool,
    }

    impl Recorder {
        fn new(run: &Run, root: u32) -> Self {
            let full: Vec<Call> = run.calls.iter().map(|c| c.call).collect();
            let traced = run.call_list();
            let mut r = Recorder { full, traced, calls: Vec::new(), root, root_inferred: run.caller == 0,
                                   stack: Vec::new(), tail: false, mem: HashMap::new(), steps: 0, reads_94: 0,
                                   last: 0, unit_point: false };
            let bit = |on: bool, n: u32| (on as u32) << n;
            let flags = bit(true, 5)
                | bit(r.has(0xc88817) || r.has(0xc8778b), 8)
                | bit(r.has(0xc88a4e) || r.has(0xc87860), 15)
                | bit(r.has(0xc8850e) || r.has(0xc8778b), 18)
                | bit(r.has(0xc87bba), 19)
                | bit(r.has(0xc886dc), 22)
                | bit(SEARCH_CLEAR_23.iter().any(|s| r.has(*s)) || (r.has(0xc88770) && !r.has(0xc87bba)), 23)
                | bit(r.has(0xc874e1) && !r.has(0xc87599), 25)
                | bit(r.has(0xc87599) && !r.has(0xc8762e), 26);
            let state = match root {
                0xc88740 => 1,
                0xc88670 => (!r.marker(0xc888d0)) as u32,
                _ if r.has(0xc889f4) => 1,
                _ if r.has(0xc88b2f) => 2,
                _ if r.has(0xc88b3d) => 3,
                _ if r.has(0xc885af) || r.has(0xc8850e) => 4,
                _ if r.has(0xc88b70) => 0,
                _ => 6, // straight to the tail
            };
            let cooldown = match root {
                0xc888d0 => r.has(0xc8891c) as u32,
                0xc88740 => !r.has(0xc887ef) as u32,
                0xc884e0 => !r.has(0xc885af) as u32,
                _ => 0,
            };
            r.mem.extend([(0x50, flags), (0x54, state), (0x8c, cooldown), (0x98, r.has(0xc8894e) as u32),
                          (0x94, 1), (0x90, 1), (0x9c, 0), (0xa0, 0), (0x88, 0), (0x48, 0x30), (0x52, 0)]);
            r
        }

        fn has(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }

        fn marker(&self, target: u32) -> bool {
            self.full.contains(&(0, target))
        }

        fn current(&self) -> u32 {
            self.stack.last().map_or(self.root, |f| f.target)
        }

        fn emit(&mut self, c: Call) {
            if self.stack.iter().all(|f| f.inferred) {
                self.calls.push(c);
            }
        }

        /// A call of a function behind the host from `site` (or, after [`WeaponHost::tail`], a tail jump to it).
        fn leaf(&mut self, site: u32, target: u32) {
            self.last = target;
            if !std::mem::take(&mut self.tail) {
                self.emit((site, target));
                return;
            }
            match self.stack.last() {
                Some(f) if f.inferred => {
                    let ret = f.ret;
                    self.emit((ret, target));
                }
                Some(_) => {}
                None if self.root_inferred => {} // the caller's list has it
                None => {
                    // the traced function jumped: the target's calls are in its list after the marker
                    let at = self.full.iter().position(|c| *c == (0, target)).expect("a marker of the tail jump");
                    let rest: Vec<Call> = self.full[at + 1..].iter().copied().filter(|c| c.0 != 0).collect();
                    self.calls.extend(rest);
                }
            }
        }

        /// A virtual call at `site`: the trace's target, else `default` when it is on another page.
        fn virtual_call(&mut self, site: u32, default: u32) {
            let target = self.traced.iter().find(|c| c.0 == site).map_or(default, |c| c.1);
            if (site ^ target) >> 12 != 0 {
                self.emit((site, target));
            }
        }

        /// A virtual call at `site` made when the trace shows it (a reference that is not 0).
        fn virtual_if_traced(&mut self, site: u32) {
            if self.has(site) {
                self.virtual_call(site, 0);
            }
        }

        fn site(&self, by: &[(u32, u32)]) -> u32 {
            let f = self.current();
            by.iter().find(|(func, _)| *func == f).unwrap_or_else(|| panic!("no call site in {f:x}")).1
        }

        /// The handlers' result: not 1 when the tail's stop event shows.
        fn handler_result(&self) -> u32 {
            if self.marker(0xc886b0) { 0 } else { 1 }
        }

        fn decoder(&self) -> Option<usize> {
            self.traced.iter().find_map(|c| POINT_DECODERS.iter().position(|d| *d == c.1))
        }

        /// The search goes on to the attack (the time left `a` <= 0 and facing).
        fn search_fires(&self) -> bool {
            self.has(0xc87bf5)
        }
    }

    impl WeaponHost for Recorder {
        type Weapon = ();
        type Target = ();
        type Effect = ();

        fn enter(&mut self, ret: u32, target: u32) {
            let inferred = (ret ^ target) >> 12 == 0;
            if !inferred {
                self.emit((ret, target));
            }
            self.stack.push(Frame { ret, target, inferred });
        }
        fn leave(&mut self) {
            self.stack.pop();
        }
        fn tail(&mut self) {
            self.tail = true;
        }
        fn u8_at(&mut self, _: (), o: u32) -> u8 {
            self.u32_at((), o) as u8
        }
        fn set_u8(&mut self, _: (), o: u32, v: u8) {
            self.mem.insert(o, v as u32);
        }
        fn u32_at(&mut self, _: (), o: u32) -> u32 {
            *self.mem.get(&o).unwrap_or_else(|| panic!("weapon +{o:x} is not read"))
        }
        fn set_u32(&mut self, _: (), o: u32, v: u32) {
            self.mem.insert(o, v);
        }
        fn unit_flags(&mut self, _: ()) -> u64 {
            // bit 51: the attack step reset into the search (a tail jump from the inferred step: a call from 0xc88ac4)
            (self.traced.contains(&(0xc88ac4, 0xc87480)) as u64) << 51
        }
        fn record_flags(&mut self, _: ()) -> u32 {
            1 << 17
        }
        fn bde3c0(&mut self, _: ()) {
            self.leaf(0xc888e7, 0xbde3c0);
        }
        fn time_step(&mut self, _: ()) -> i32 {
            self.steps += 1;
            let for_cooldown = self.steps == 1 && self.has(0xc8891c);
            self.leaf(if for_cooldown { 0xc8891c } else { 0xc8894e }, 0xb17a60);
            // the cooldown stays > 0 (the attack step waits) unless the step went on to 0xbda090
            if for_cooldown && !self.has(0xc887ef) && self.has(0xc889f4) { 0 } else { 1 }
        }
        fn new_target(&mut self) {
            self.leaf(0xc889f4, 0x63d3c0);
        }
        fn target_in_range(&mut self, _: ()) -> bool {
            self.leaf(0xc88a37, 0xbddce0);
            self.has(0xc88a85)
        }
        fn target_point_in_range(&mut self, _: ()) -> bool {
            self.leaf(0xc88a4e, 0x63e130);
            self.leaf(0xc88a5f, 0xbdde20);
            self.has(0xc88a85)
        }
        fn copy_target(&mut self, _: (), _: &mut ()) {
            self.leaf(0xc88a85, 0x6474b0);
        }
        fn bdc330(&mut self, _: (), _: &mut (), _: u32) {
            let site = self.site(&[(0xc888d0, 0xc88ab3), (0xc87480, 0xc87860)]);
            self.leaf(site, 0xbdc330);
        }
        fn target_flags(&mut self, _: &()) -> u8 {
            (if self.has(0xc88822) { 0x30 } else { 0 }) | (if self.has(0xc879c9) { 0x40 } else { 0 })
        }
        fn drop_target(&mut self, _: ()) {}
        fn stop(&mut self, _: ()) {
            let site = self.site(&[(0xc888d0, 0xc88afd), (0xc87480, 0xc8778b)]);
            self.virtual_call(site, 0xc86660);
            if !self.marker(0xc88740) {
                self.mem.insert(0x54, 0);
            }
        }
        fn busy(&mut self, _: ()) -> bool {
            self.virtual_call(0xc88b83, 0xc88380);
            false
        }
        fn search(&mut self, w: (), active: bool) -> u32 {
            if self.tail && self.stack.is_empty() && !self.root_inferred {
                // a tail jump of the traced function: the ported search, its calls in the list
                self.tail = false;
                let root = std::mem::replace(&mut self.root, 0xc87480);
                let r = super::search(self, w, active);
                self.root = root;
                return r;
            }
            let site = if self.tail { 0 } else { self.site(&[(0xc888d0, 0xc88b70)]) };
            self.leaf(site, 0xc87480);
            self.handler_result()
        }
        fn c86700(&mut self, _: (), _: bool) -> u32 {
            let site = if self.tail { 0 } else { self.site(&[(0xc888d0, 0xc88b2f)]) };
            self.leaf(site, 0xc86700);
            self.handler_result()
        }
        fn c86ae0(&mut self, _: (), _: bool) -> u32 {
            self.leaf(0xc88b3d, 0xc86ae0);
            self.handler_result()
        }
        fn bde190(&mut self, _: (), what: u32) {
            let site = match (self.current(), what) {
                (0xc88740, 0x37633e8) => 0xc88770,
                (0xc87480, 0x37632f0) => 0xc87bba,
                // the search's exits: the one after the last call
                (0xc87480, 0x3763368) => match self.last {
                    0xbdc820 | 0xbdc2e0 => 0xc882f3,
                    0x2020aa0 => 0xc875ed,
                    0xbdbe10 => 0xc8775f,
                    0x335b20 => 0xc8783c,
                    0xbdd320 => 0xc87b46,
                    other => panic!("bit 23 cleared after {other:x}"),
                },
                other => panic!("0xbde190 {other:x?}"),
            };
            self.leaf(site, 0xbde190);
        }
        fn bda090(&mut self, _: ()) -> u64 {
            let site = self.site(&[(0xc88740, 0xc887ef), (0xc87480, 0xc87bf5)]);
            self.leaf(site, 0xbda090);
            0
        }
        fn object_u8(&mut self, _: u64, o: u32) -> u8 {
            assert_eq!(o, 0x94);
            self.reads_94 += 1;
            // changed across 0xbdc9e0 (result 1) unless the step went on to state 2
            (self.reads_94 == 2 && !self.has(0xc8885a)) as u8
        }
        fn object_i32(&mut self, _: u64, o: u32) -> i32 {
            assert_eq!(o, 0x78);
            0x1000
        }
        fn bde0b0(&mut self, _: ()) {
            self.leaf(0xc88817, 0xbde0b0);
        }
        fn bdc9e0(&mut self, _: (), _: &()) {
            self.leaf(0xc88822, 0xbdc9e0);
        }
        fn c868a0_150(&mut self, _: ()) -> i32 {
            self.leaf(0xc8885a, 0xc868a0);
            0x1000
        }
        fn bdc7a0(&mut self, _: ()) {
            self.leaf(0xc888a4, 0xbdc7a0);
        }
        fn stop_event(&mut self, _: ()) {
            for c in [(0xc886dc, 0x2020ae0), (0xc886f2, 0x6344a0), (0xc88713, 0x1b7b6b0), (0xc8871e, 0x1aba6d0),
                      (0xc88728, 0x1b7b740)] {
                self.leaf(c.0, c.1);
            }
            self.virtual_if_traced(0xc88738);
        }
        fn bdbe10(&mut self, _: ()) -> bool {
            self.leaf(0xc8850e, 0xbdbe10);
            true
        }
        fn link_record_120(&mut self, _: ()) -> i32 {
            self.leaf(0xc885af, 0x2020aa0);
            0
        }
        fn game_time(&mut self) -> u32 {
            let site = self.site(&[(0xc88670, 0xc8867e), (0xc87480, 0xc8762e)]);
            self.leaf(site, 0x980420);
            0
        }
        fn tick_virtual(&mut self, w: ()) {
            // a tail jump of the traced function to 0xc888d0: its calls are in the list
            assert!(std::mem::take(&mut self.tail) && self.stack.is_empty());
            assert!(self.marker(0xc888d0), "vt + 0x60 is 0xc888d0 in the trace");
            let root = std::mem::replace(&mut self.root, 0xc888d0);
            weapon_tick(self, w, false, false);
            self.root = root;
        }

        fn unit_u8(&mut self, _: (), o: u32) -> u8 {
            match o {
                0xa3 => if self.has(0xc8778b) { 4 } else { 0 },
                0x14d | 0x44 => 0,
                other => panic!("unit +{other:x} is not read"),
            }
        }
        fn unit_i32(&mut self, _: (), o: u32) -> i32 {
            match o {
                0x74 | 0x78 | 0x114 => 0,
                other => panic!("unit +{other:x} is not read"),
            }
        }
        fn bdc820(&mut self, _: ()) -> i32 {
            self.leaf(0xc874e1, 0xbdc820);
            // the time left: < 0 with 0xbdc2e0; > 0 stops before the attack
            if self.has(0xc874f2) { -1 } else if self.search_fires() { 0 } else { 1 }
        }
        fn bdc2e0(&mut self, _: ()) {
            self.leaf(0xc874f2, 0xbdc2e0);
        }
        fn link_checked(&mut self, _: ()) -> u64 {
            self.leaf(0xc87599, 0x2020aa0);
            0x20
        }
        fn link_drop(&mut self, _: u64) {}
        fn link_record_u32(&mut self, _: u64, o: u32) -> u32 {
            match o {
                0x11c => 3, // no turn mode: no call depends on it
                0xf0 => 0x1000,
                0x118 | 0x10 => 0,
                other => panic!("record +{other:x} is not read"),
            }
        }
        fn link_object_i32(&mut self, _: u64, o: u32) -> i32 {
            match o {
                // the warning lead: above the time left when 0xbde190(.., 0x37632f0) shows
                0x14c => if self.has(0xc87bba) { 2 } else { 0 },
                0x13c => 0x1000,
                0x140 => 0x10000,
                // a pre-delay keeps the cooldown > 0 (also with the time left a = -1): the attack step waits
                // unless it shows
                0x144 => if self.marker(0xc88740) { 0 } else { 2 },
                0x150 | 0x1b0 | 0x1b8 | 0x1bc => 0,
                0x1b4 => if self.has(0xc87df7) { 0 } else { -1 },
                other => panic!("link object +{other:x} is not read"),
            }
        }
        fn load_target(&mut self, _: ()) {
            self.leaf(0xc87681, 0x645c50);
        }
        fn be0110(&mut self, _: (), _: &(), _: u32) -> u32 {
            self.leaf(0xc876e7, 0xbe0110);
            self.leaf(0xc876fe, 0x335b20);
            if self.has(0xc87733) { 0xbf } else if self.has(0xc879c9) || self.has(0xc87afb) { 0 } else { 1 }
        }
        fn be02a0(&mut self, _: (), _: u64, _: u32) -> u32 {
            self.leaf(0xc87888, 0xbe02a0);
            self.leaf(0xc8789f, 0x335b20);
            if self.has(0xc879c9) || self.has(0xc87afb) { 0 } else { 1 }
        }
        fn bdbe10_at(&mut self, _: (), _: &()) -> bool {
            self.leaf(0xc87733, 0xbdbe10);
            self.has(0xc87767)
        }
        fn target_point(&mut self, _: &()) -> u64 {
            let site = if self.last == 0xbdc330 { 0xc87873 } else { 0xc87afb };
            self.leaf(site, 0x63e130);
            0
        }
        fn target_unit(&mut self, _: &()) -> u64 {
            self.leaf(0xc879c9, 0x63f2d0);
            self.unit_point = self.decoder().is_some();
            self.unit_point as u64
        }
        fn point_variant(&mut self) -> u32 {
            self.decoder().map_or(16, |v| v as u32)
        }
        fn decode_point(&mut self, variant: usize, _: u64) -> u64 {
            self.leaf(DECODER_SITES[variant], POINT_DECODERS[variant]);
            0
        }
        fn bdd320(&mut self, _: (), _: u64, _: bool) -> bool {
            self.leaf(if self.unit_point { 0xc87adf } else { 0xc87b09 }, 0xbdd320);
            self.search_fires() || self.has(0xc87bba) || self.has(0xc87b46)
        }
        fn effect_from_record(&mut self, _: (), _: u64, _: u64, _: u8) {
            self.leaf(0xc87c01, 0x5f83f0);
            for site in [0xc87c8e, 0xc87c9d, 0xc87cde, 0xc87ced] {
                self.virtual_if_traced(site);
            }
        }
        fn aae400(&mut self, _: &()) -> u32 {
            self.leaf(0xc87d83, 0xaae400);
            !self.has(0xc87d98) as u32
        }
        fn aacd60(&mut self, _: &()) {
            self.leaf(0xc87da1, 0xaacd60);
        }
        fn effect_drop(&mut self, _: ()) {
            self.virtual_if_traced(0xc882b2);
            self.virtual_if_traced(0xc882c9);
        }
        fn random_stream(&mut self, stream: u32) -> u64 {
            assert_eq!(stream, 0xe);
            let site = self.site(&[(0xc87480, 0xc87df7), (0xbdeff0, 0xbdf095)]);
            self.leaf(site, 0xb61e60);
            0
        }
        fn random_next(&mut self, _: u64) -> u32 {
            self.leaf(0xbdf09d, 0x1f1cf40);
            0
        }
        fn record_u32(&mut self, _: (), o: u32) -> u32 {
            assert_eq!(o, 0x100);
            // bit 14 (0) switches on with a chance above the draw (0) when the event shows
            self.has(0xbdf0e7) as u32
        }
        fn chance_modifiers(&mut self, _: ()) -> (i32, i32, i32) {
            if self.has(0xbdf042) {
                self.leaf(0xbdf042, 0xa58e90);
            }
            (0x1000, 0, 0)
        }
        fn chance_event(&mut self, _: (), _: bool) {
            for c in [(0xbdf0e7, 0x2020ae0), (0xbdf103, 0x6344a0), (0xbdf118, 0x1b7b560), (0xbdf124, 0x9b44b0),
                      (0xbdf12e, 0x1b7b740)] {
                self.leaf(c.0, c.1);
            }
            self.virtual_if_traced(0xbdf141);
        }
        fn random_fixed(&mut self, _: i32, _: i32, _: u64) -> i32 {
            self.leaf(0xc87e07, 0x1f22b70);
            0
        }
        fn warn_period_limits(&mut self, _: u64) {
            panic!("the period limits warning is not in the trace");
        }
        fn warn_period_short(&mut self, _: u64) {
            panic!("the short period warning is not in the trace");
        }
        fn attack_event(&mut self, _: (), _: i32) {
            for c in [(0xc880ca, 0x2020ae0), (0xc880dc, 0x6344a0), (0xc88119, 0x1b7b5f0), (0xc88124, 0x1aba6d0),
                      (0xc88156, 0x1b7b740)] {
                self.leaf(c.0, c.1);
            }
            self.virtual_if_traced(0xc88166);
        }
        fn bde370(&mut self, _: (), _: i32) {
            self.leaf(0xc88196, 0xbde370);
        }
        fn target_unit_event(&mut self, _: (), _: u64, _: u64) {
            self.leaf(0xc8827f, 0x2020ae0);
            self.leaf(0xc88291, 0xaddd80);
        }
    }

    fn check(run: &Run, root: u32, body: impl FnOnce(&mut Recorder)) {
        let mut r = Recorder::new(run, root);
        body(&mut r);
        crate::trace_fixture::assert_same_calls(&r.calls, &r.traced);
    }

    /// One traced `0xc888d0` (the tick flag: a time step in the list; `active` changes no call).
    pub(crate) fn check_tick(run: &Run) {
        let tick = run.calls.iter().any(|c| c.call.1 == 0xb17a60);
        check(run, 0xc888d0, |r| weapon_tick(r, (), true, tick));
    }

    pub(crate) fn check_attack_step(run: &Run) {
        check(run, 0xc88740, |r| {
            attack_step(r, (), true, &mut ());
        });
    }

    pub(crate) fn check_state_4(run: &Run) {
        check(run, 0xc884e0, |r| {
            state_4(r, (), true);
        });
    }

    pub(crate) fn check_refresh(run: &Run) {
        check(run, 0xc88670, |r| refresh(r, ()));
    }

    pub(crate) fn check_chance(run: &Run) {
        check(run, 0xbdeff0, |r| chance_roll(r, ()));
    }

    /// One traced `0xc87480` (not active: bit 23 cleared after facing).
    pub(crate) fn check_search(run: &Run) {
        let active = !run.calls.iter().any(|c| c.call.0 == 0xc87b46);
        check(run, 0xc87480, |r| {
            search(r, (), active);
        });
    }

    #[test]
    fn ticks_in_the_trace_format() {
        let runs = parse("call 1 0 c888d0 bbcf16 c888e7:bde3c0 c88b70:c87480\n\
                          call 1 0 c888d0 bbcf16 c888e7:bde3c0 c8891c:b17a60 c889f4:63d3c0 c88a37:bddce0 c88a85:6474b0\n\
                          call 1 0 c888d0 bbcf16 c888e7:bde3c0 c8891c:b17a60 c8894e:b17a60 c889f4:63d3c0 c88a37:bddce0 \
                          c88a85:6474b0 0:c88740 c887ef:bda090 c88817:bde0b0 c88822:bdc9e0 c8885a:c868a0 \
                          c888a4:bdc7a0 c88ac4:c86700\n\
                          call 1 0 c888d0 bbcf16 c888e7:bde3c0 c88b70:c87480 0:c886b0 c886dc:2020ae0 c886f2:6344a0 \
                          c88713:1b7b6b0 c8871e:1aba6d0 c88728:1b7b740 c88738:25d5a0\n", None);
        for run in &runs {
            check_tick(run);
        }
        check_refresh(&parse("call 1 0 c88670 bdf808 c8867e:980420 0:c888d0 c888e7:bde3c0 c88b70:c87480\n", None)[0]);
        check_state_4(&parse("call 1 0 c884e0 c86d8a c885af:2020aa0 0:c87480 c874e1:bdc820\n", None)[0]);
        check_attack_step(&parse("call 1 0 c88740 0 c887ef:bda090 c88822:bdc9e0 c8885a:c868a0 c888a4:bdc7a0\n",
                                 None)[0]);
    }

    #[test]
    fn searches_in_the_trace_format() {
        let head = "call 1 0 c87480 c88b70 c874e1:bdc820 c87599:2020aa0 c8762e:980420 c87681:645c50 c876e7:be0110 \
                    c876fe:335b20";
        for tail in ["", " c87733:bdbe10 c87767:c886b0", " c879c9:63f2d0 c87ac3:316030 c87adf:bdd320",
                     " c879c9:63f2d0 c87ac3:316030 c87adf:bdd320 c87bf5:bda090 c87c01:5f83f0 c87cde:25d8e0 \
                     c87d83:aae400 c87d98:bdeff0 c87da1:aacd60 c87df7:b61e60 c87e07:1f22b70 c880ca:2020ae0 \
                     c880dc:6344a0 c88119:1b7b5f0 c88124:1aba6d0 c88156:1b7b740 c88166:25d5a0 c88196:bde370 \
                     c8827f:2020ae0 c88291:addd80 0:c88740 c887ef:bda090 c88817:bde0b0 c88822:bdc9e0 c8885a:c868a0 \
                     c888a4:bdc7a0 c882a1:c86700 c882b2:25d5a0"] {
            check_search(&parse(&format!("{head}{tail}\n"), None)[0]);
        }
        check_search(&parse("call 1 0 c87480 c88b70 c874e1:bdc820\n", None)[0]);
    }

    #[test]
    fn swing_adds_to_the_cooldown_like_idiv() {
        // (record +0x150 << 12) / +0x90, truncated toward zero
        assert_eq!(((-3i64 << 12) / 7) as i32, -1755);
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
