//! The step of a unit object of vtable `0x26e91f0` (the `+0x1c8` object of [`crate::unit_object_1c8`]; Base98785).
//!
//! - `0xb3dfb0` ([`object_step`], vtable `+8`, called from the object pass `0x999550`): with flag bit 0 the object
//!   advances (`0xb3e1a0`), its timer `+0xf4` lowered by the time of `0xb17a60` (the unit's `+0x294`, or the global
//!   clock `0x2f3d450` when the unit's `+0x3b & 0x20`), the repeated effect ([`object_repeat`]); when its virtual
//!   `+0x50` ([`object_check`]) and `+0x60` ([`object_finish`]) both give 1, it ends ([`object_end`], tail jump).
//! - `0xb3d7d0` ([`object_repeat`]): the record's effect `+0x120` (not empty) run while the timer is not above 0,
//!   counted in `+0xf0` against the record's limit `+0x118` (-1: none), the timer raised by the record's `+0x128`
//!   each time; the target from the record's `+0x10` (kind `+0x18`, `0x20a50`/`0x68fef0` or `0x828fd0` + `0x8297f0` +
//!   `0xa20300`, byte table at image `0xb3db1c`).
//! - `0xb3e030` ([`object_check`], vtable `+0x50`): flag bit 6 or the virtual `+0x10` (`0xb3c5a0`) giving non-zero:
//!   by the unit's `+0xa3` (table at image `0xb3e164`: 0, 1 -> 1; 2..=4 -> `0xb7fe50` and a tail jump to the virtual
//!   `+0x58`; 5..=12 -> 0); else flag bit 6 set, the instance's `+4 |= 0x80`, the record's effect `+0x110` run at
//!   the object's `+0xb0`, 1.
//! - `0xb3af10` ([`object_effect`], vtable `+0x58`): the target (`+0x88`; `0x63f2d0`, else the unit's point
//!   `0xb806c0`), the record's effect `+0xf8` run on it; flag bit 3 set unless it ran and bit 3 was clear.
//! - `0xb3de70` ([`object_finish`], vtable `+0x60`): the catalog's `+0x130` bit 1 (`0xb22ae0`), the record's event
//!   `+0x158` (13 with flag bit 2) to the unit ([`unit_event`]); 1.
//! - `0xb3b280` ([`object_end`]): the catalog held, the virtual `+0x48` ([`object_stop`]), the instance copied
//!   (`0x9b2d80`), flag bit 0: `0xb8dee0`; without flag bit 2 the record's effect `+0x100` run at the target of
//!   `0x828a40`.
//! - `0xb3b3c0` ([`object_stop`], vtable `+0x48`): with flag bit 0: the point of the unit (`[0x3366118]` table at
//!   image `0xb3b678`) to the instance (`0xa225b0`, `0xa1d870`) unless flag bit 3; `0xb22ae0`, the event 13; flags
//!   `&= 0xffffff92`; the unit's `+0x3d` bit 6 cleared, `0xb7deb0` when its kinds differ, `0xb80ac0` when its order
//!   is this object's.
//! - `0xb3b9c0` ([`run_effect`]): an effect link (not empty) run (`0xb2f150`) with an instance of the context
//!   (`0xa1e580`) or a new one of the unit (`0x9b2bb0`), the unit as caster and the target (`0xb31a10`); else the
//!   result `{1, 0, [0x3364ad0], 0}`. Nearly `0xa96180` ([`crate::behavior_effect`]).
//! - `0xb3b870` ([`unit_event`]): unless the unit's `+0x39 & 6`, an instance of the unit (caster and target) with the
//!   event at `+0x192` handed to `0xaa90f0`.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xb3dfb0..0xb3e02c`, `0xb3d7d0..0xb3db13`,
//! `0xb3e030..0xb3e162`, `0xb3af10..0xb3b139`, `0xb3de70..0xb3def2`, `0xb3b280..0xb3b3bd`, `0xb3b3c0..0xb3b676`,
//! `0xb3b9c0..0xb3bb98`, `0xb3b870..0xb3b9bf`); the vtable at image `0x26e91f0` (`+0` `0xb3cda0`, `+8` `0xb3dfb0`,
//! `+0x10` `0xb3c5a0`, `+0x48` `0xb3b3c0`, `+0x50` `0xb3e030`, `+0x58` `0xb3af10`, `+0x60` `0xb3de70`).

/// The global clock (`0xb17a60`'s source when the unit's `+0x3b & 0x20`).
pub const GLOBAL_CLOCK: u32 = 0x2f3d450;
/// The empty result of [`run_effect`] (`+0x10`).
pub const NO_RESULT: u32 = 0x3364ad0;
/// `0xa225b0`'s table.
pub const POINT_TABLE: u32 = 0x36dfc78;
/// The point read index and the return addresses of [`object_stop`]'s table calls
/// ([`crate::move_target::POINT_GET`] by index).
pub const POINT_INDEX: u32 = 0x3366118;
pub const POINT_RETS: [u32; 16] = [
    0xb3b43d, 0xb3b44b, 0xb3b459, 0xb3b467, 0xb3b475, 0xb3b480, 0xb3b48b, 0xb3b496, 0xb3b4a1, 0xb3b4ac, 0xb3b4b7,
    0xb3b4c2, 0xb3b4cd, 0xb3b4d8, 0xb3b4e3, 0xb3b4ee,
];
/// [`object_check`]'s table (image `0xb3e164`) by the unit's `+0xa3`: 1, the tail jump, 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    One,
    Tail,
    Zero,
}
const CHECKS: [Check; 13] = [
    Check::One,
    Check::One,
    Check::Tail,
    Check::Tail,
    Check::Tail,
    Check::Zero,
    Check::Zero,
    Check::Zero,
    Check::Zero,
    Check::Zero,
    Check::Zero,
    Check::Zero,
    Check::Zero,
];
/// [`object_repeat`]'s byte table (image `0xb3db1c`) by the record's kind - 1: 0 = the target of `0xa20a50`, 1 = by
/// the record's `+0x50` / `+0x60` / `+0x38` / `+0x64`.
const REPEAT_KINDS: [u8; 25] = [0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 0, 0];

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait StepHost {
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
    /// A virtual call `[[object] + offset](object, args..)`: the object's methods `+0x48` ([`object_stop`]), `+0x50`
    /// ([`object_check`], with `ret` for its tail jump), `+0x58` ([`object_effect`]), `+0x60` ([`object_finish`]).
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64;
    /// `0xb3b9c0`: [`run_effect`].
    fn fb3b9c0(&mut self, _ret: u32, out: u64, link: u64, unit: u64, ctx_at: u64, target: u64) -> u64
    where
        Self: Sized,
    {
        run_effect(self, out, link, unit, ctx_at, target)
    }
    /// `0xb3d7d0`: [`object_repeat`]; `0xb3b870`: [`unit_event`].
    fn fb3d7d0(&mut self, _ret: u32, object: u64)
    where
        Self: Sized,
    {
        object_repeat(self, object)
    }
    fn fb3b870(&mut self, _ret: u32, object: u64, event: u32)
    where
        Self: Sized,
    {
        unit_event(self, object, event)
    }
    fn fb3e1a0(&mut self, ret: u32, object: u64);
    /// `0xb17a60(clock, &out)`: the address of a time.
    fn fb17a60(&mut self, ret: u32, clock: u64, out: u64) -> u64;
    fn f5f1510(&mut self, ret: u32, at: u64) -> bool;
    /// The target struct: `0x63d3c0(at)`, `0x68fef0(target, &point)`, `0x645c50(&handle, &handle)`, `0x6474b0(&handle,
    /// &handle)`, `0x63f2d0(&target)`.
    fn f63d3c0(&mut self, ret: u32, at: u64);
    fn f68fef0(&mut self, ret: u32, target: u64, point: u64);
    fn f645c50(&mut self, ret: u32, dst: u64, src: u64);
    fn f6474b0(&mut self, ret: u32, dst: u64, src: u64);
    fn f63f2d0(&mut self, ret: u32, target: u64) -> u64;
    /// The record's target: `0xa20a50(instance, out, at)` (a point's address), `0x828fd0(instance, at)`,
    /// `0x8297f0(kind)`, `0xa20300(x, k)` (a target's address), `0x828a40(instance, out, at)` (its address).
    fn fa20a50(&mut self, ret: u32, instance: u64, out: u64, at: u64) -> u64;
    fn f828fd0(&mut self, ret: u32, instance: u64, at: u64) -> u64;
    fn f8297f0(&mut self, ret: u32, kind: u32) -> u32;
    fn fa20300(&mut self, ret: u32, x: u64, k: u32) -> u64;
    fn f828a40(&mut self, ret: u32, instance: u64, out: u64, at: u64) -> u64;
    /// `0x16046d0(object)`: the release at 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// The instance: `0x63ef50(at, unit)`, `0xa22f20(at, unit)`, `0x9b2bb0(out, &target, 1, 1, 1, 0)`, `0xa1e580(ctx,
    /// out, 0)`, `0x9b2d80(out, &instance, 1)`, `0xa234e0`, `0xa23630`, `0xb31a10(instance, &target, 0)`,
    /// `0x9b2ea0(&instance)`, `0xa225b0(instance, table, &point)`, `0xa1d870(instance)`.
    fn f63ef50(&mut self, ret: u32, at: u64, unit: u64);
    fn fa22f20(&mut self, ret: u32, at: u64, unit: u64);
    fn f9b2bb0(&mut self, ret: u32, out: u64, target: u64, a: u8, b: u8, c: u8, d: u8);
    fn fa1e580(&mut self, ret: u32, ctx: u64, out: u64, n: u64);
    fn f9b2d80(&mut self, ret: u32, out: u64, at: u64, k: u8);
    fn fa234e0(&mut self, ret: u32, instance: u64);
    fn fa23630(&mut self, ret: u32, instance: u64);
    fn fb31a10(&mut self, ret: u32, instance: u64, target: u64, k: u64);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    fn fa225b0(&mut self, ret: u32, instance: u64, table: u64, point: u64);
    fn fa1d870(&mut self, ret: u32, instance: u64);
    /// `0xb2f150(out, &link, &instance)`: the effect run.
    fn fb2f150(&mut self, ret: u32, out: u64, link: u64, instance_at: u64);
    /// The unit: `0xb8dee0(unit)`, `0xb806c0(unit, out)` (a point's address), `0xb7fe50(unit)`, `0xb7deb0(unit)`,
    /// `0xb80ac0(unit, at)`, `0xaa90f0(unit, instance)`, one of [`crate::move_target::POINT_GET`] `(out, at)`.
    fn fb8dee0(&mut self, ret: u32, unit: u64);
    fn fb806c0(&mut self, ret: u32, unit: u64, out: u64) -> u64;
    fn fb7fe50(&mut self, ret: u32, unit: u64) -> u32;
    fn fb7deb0(&mut self, ret: u32, unit: u64);
    fn fb80ac0(&mut self, ret: u32, unit: u64, at: u64);
    fn faa90f0(&mut self, ret: u32, unit: u64, instance: u64);
    fn point_get(&mut self, ret: u32, function: u32, out: u64, at: u64);
    /// The object's `+0xd8`: `0xb22470(at)`, `0xb22ae0(at)`. `0x201c400(at, out)`: the address of a link.
    fn fb22470(&mut self, ret: u32, at: u64) -> bool;
    fn fb22ae0(&mut self, ret: u32, at: u64);
    fn f201c400(&mut self, ret: u32, at: u64, out: u64) -> u64;
}

/// The record of a catalog handle: `[[handle & !0x1f] + 0x70] + level * 8`.
fn record<H: StepHost>(h: &mut H, handle: u64) -> u64 {
    let data = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(data + (handle & 0x1f) * 8)
}

/// A held handle let go: `[object + 0x78] -= 0x100`, at 0 `0x16046d0(object)`.
fn release<H: StepHost>(h: &mut H, handle: u64, ret: u32) {
    if handle & !0x1f == 0 {
        return;
    }
    let p = handle & !0x1f;
    let v = h.read_u32(p + 0x78).wrapping_sub(0x100);
    h.write_u32(p + 0x78, v);
    if v == 0 {
        h.f16046d0(ret, p);
    }
}

/// An empty target struct at `t` (id 0, handle `0x10`, `0x63d3c0` on `+0x10`, `+0x1c = 0x40000000`, `+0x20 = 0xf`,
/// `+0x22 = 0` unless `keep_22`).
fn empty_target<H: StepHost>(h: &mut H, t: u64, ret: u32, keep_22: bool) {
    h.write_u32(t, 0);
    h.write_u64(t + 8, 0x10);
    h.f63d3c0(ret, t + 0x10);
    h.write_u32(t + 0x1c, 0x4000_0000);
    h.write_u16(t + 0x20, 0xf);
    if !keep_22 {
        h.write_u8(t + 0x22, 0);
    }
}

/// `0xb3dfb0(object)`: see the module.
pub fn object_step<H: StepHost>(h: &mut H, object: u64, ret: u32) {
    if h.read_u8(object + 0x50) & 1 == 0 {
        return;
    }
    let rsp = h.local(0x40);
    h.fb3e1a0(0xb3dfc8, object);
    let unit = h.read_u64(object + 0xf8);
    let clock = if h.read_u8(unit + 0x3b) & 0x20 != 0 { h.global(GLOBAL_CLOCK) } else { unit + 0x294 };
    let t = h.fb17a60(0xb3dfed, clock, rsp + 0x30);
    let dt = h.read_u32(t);
    let v = h.read_u32(object + 0xf4);
    h.write_u32(object + 0xf4, v.wrapping_sub(dt));
    h.fb3d7d0(0xb3dffd, object);
    if h.virtual_call(0xb3e006, object, 0x50, &[]) as u32 != 1 {
        return;
    }
    if h.virtual_call(0xb3e014, object, 0x60, &[]) as u32 != 1 {
        return;
    }
    object_end(h, object, ret);
}

/// `0xb3d7d0(object)`: see the module.
pub fn object_repeat<H: StepHost>(h: &mut H, object: u64) {
    let rsp = h.local(0x108);
    let rbp = rsp + 0xa9;
    h.write_u32(rbp + 0x67, 0);
    let handle = h.read_u64(object + 0x100);
    let rec = record(h, handle);
    let link = rec + 0x120;
    if h.read_u64(link) == 0 || h.f5f1510(0xb3d821, link) || h.read_u32(object + 0xf4) as i32 > 0 {
        return;
    }
    let mut held = 0u32;
    loop {
        let handle = h.read_u64(object + 0x100);
        let rec = record(h, handle);
        if h.read_u32(rec + 0x118) != u32::MAX {
            let n = h.read_u32(object + 0xf0).wrapping_add(1);
            h.write_u32(object + 0xf0, n);
            let handle = h.read_u64(object + 0x100);
            let rec = record(h, handle);
            if h.read_u32(rec + 0x118) <= n {
                return;
            }
        }
        let inst = h.read_u64(object + 0x58) & !1;
        let rec = record(h, handle);
        let kind = h.read_u32(rec + 0x18);
        let by_point = match REPEAT_KINDS.get(kind.wrapping_sub(1) as usize) {
            Some(0) => true,
            _ => {
                if h.read_u32(rec + 0x50) == u32::MAX {
                    false
                } else if h.read_u32(rec + 0x60) != u32::MAX && h.read_u32(rec + 0x38) != 0 {
                    true
                } else {
                    h.read_u8(rec + 0x64) != 0
                }
            }
        };
        let target = rbp - 0x79;
        if by_point {
            let p = h.fa20a50(0xb3d91c, inst, rbp - 1, rec + 0x10);
            h.write_u32(target, 0);
            h.write_u64(target + 8, 0x10);
            h.f63d3c0(0xb3d934, target + 0x10);
            h.write_u32(target + 0x1c, 0x4000_0000);
            h.write_u16(target + 0x20, 0xf);
            h.f68fef0(0xb3d94c, target, p);
        } else {
            let found = h.f828fd0(0xb3d95d, inst, rec + 0x10);
            let src = if found != 0 {
                held |= 1;
                let k = h.read_u32(rec + 0x18);
                let k = h.f8297f0(0xb3d970, k);
                let t = h.fa20300(0xb3d97a, found, k);
                let id = h.read_u32(t);
                h.write_u32(rbp - 0x29, id);
                h.f645c50(0xb3d98f, rbp - 0x21, t + 8);
                let w = h.read_u16(t + 0x20);
                h.write_u16(rbp - 9, w);
                let b = h.read_u8(t + 0x22);
                h.write_u8(rbp - 7, b);
                rbp - 0x29
            } else {
                held |= 2;
                empty_target(h, rbp - 0x51, 0xb3d9c2, false);
                rbp - 0x51
            };
            let id = h.read_u32(src);
            h.write_u32(target, id);
            h.f645c50(0xb3d9ee, target + 8, src + 8);
            let w = h.read_u16(src + 0x20);
            h.write_u16(target + 0x20, w);
            let b = h.read_u8(src + 0x22);
            h.write_u8(target + 0x22, b);
            if held & 2 != 0 {
                held &= !2;
                let c = h.read_u64(rbp - 0x49);
                release(h, c, 0xb3da26);
            }
            if held & 1 != 0 {
                held &= !1;
                let c = h.read_u64(rbp - 0x21);
                release(h, c, 0xb3da4f);
            }
        }
        let handle = h.read_u64(object + 0x100);
        let rec = record(h, handle);
        let unit = h.read_u64(object + 0xf8);
        h.fb3b9c0(0xb3da90, rbp + 0xf, rec + 0x120, unit, object + 0x58, target);
        let c = h.read_u64(target + 8);
        release(h, c, 0xb3dab0);
        let handle = h.read_u64(object + 0x100);
        let rec = record(h, handle);
        let add = h.read_u32(rec + 0x128);
        let v = h.read_u32(object + 0xf4).wrapping_add(add);
        h.write_u32(object + 0xf4, v);
        if v as i32 > 0 {
            return;
        }
    }
}

/// `0xb3e030(object)`: see the module. `ret` is where it was called from: its tail jump (the virtual `+0x58`)
/// returns there.
pub fn object_check<H: StepHost>(h: &mut H, object: u64, ret: u32) -> u32 {
    if h.read_u64(object + 0x100) & !0x1f == 0 {
        return 1;
    }
    let rsp = h.local(0x58);
    let flags = h.read_u32(object + 0x50);
    let mut sil = 1u8;
    if (flags >> 6) & 1 == 0 {
        let a = (flags >> 1) & 1;
        let b = (flags >> 4) & 1;
        let al = h.virtual_call(0xb3e08e, object, 0x10, &[object + 0x88, a as u64, b as u64, object + 0xdc]) as u8;
        sil = al;
        if al == 0 {
            let v = h.read_u32(object + 0x50);
            h.write_u32(object + 0x50, v | 0x40);
            let p = h.read_u64(object + 0x58) & !1;
            let w = h.read_u16(p + 4);
            h.write_u16(p + 4, w | 0x80);
            let handle = h.read_u64(object + 0x100);
            let rec = record(h, handle);
            let unit = h.read_u64(object + 0xf8);
            h.fb3b9c0(0xb3e0ee, rsp + 0x30, rec + 0x110, unit, object + 0x58, object + 0xb0);
            return 1;
        }
    }
    let unit = h.read_u64(object + 0xf8);
    let k = h.read_u8(unit + 0xa3);
    match CHECKS.get(k as usize) {
        None | Some(Check::One) => 1,
        Some(Check::Zero) => 0,
        Some(Check::Tail) => {
            let n = h.fb7fe50(0xb3e142, unit);
            h.virtual_call(ret, object, 0x58, &[sil as u64, n as u64]) as u32
        }
    }
}

/// `0xb3af10(object, flag)`: see the module; 1.
pub fn object_effect<H: StepHost>(h: &mut H, object: u64, flag: u8) -> u32 {
    if h.read_u64(object + 0x100) & !0x1f == 0 {
        return 1;
    }
    let rsp = h.local(0x98);
    let t = rsp + 0x60;
    empty_target(h, t, 0xb3af4f, false);
    if effect_on_target(h, object, flag, rsp) {
        let handle = h.read_u64(object + 0x100);
        let rec = record(h, handle);
        let unit = h.read_u64(object + 0xf8);
        h.fb3b9c0(0xb3b0db, rsp + 0x40, rec + 0xf8, unit, object + 0x58, t);
        let ran = h.read_u32(rsp + 0x40) != 0 && (h.read_u32(object + 0x50) >> 3) & 1 == 0;
        let v = h.read_u32(object + 0x50);
        h.write_u32(object + 0x50, if ran { v & !8 } else { v | 8 });
    }
    let c = h.read_u64(t + 8);
    if c >= 0x20 {
        release(h, c, 0xb3b123);
    }
    1
}

/// `0xb3af4f..0xb3b098`: whether [`object_effect`] runs its effect, its target at `rsp + 0x60` set.
fn effect_on_target<H: StepHost>(h: &mut H, object: u64, flag: u8, rsp: u64) -> bool {
    let t = rsp + 0x60;
    if h.read_u64(object + 0x100) & !0x1f == 0 {
        return false;
    }
    let unit = h.read_u64(object + 0xf8);
    let m = h.read_u64(unit + 0x1d0);
    if m != 0 && h.virtual_call(0xb3af99, m, 0x100, &[]) as u8 != 0 {
        return false;
    }
    let cat = h.read_u64(object + 0x100) & !0x1f;
    if (h.read_u32(cat + 0x130) >> 1) & 1 != 0 && !h.fb22470(0xb3afc5, object + 0xd8) {
        return false;
    }
    if (h.read_u32(object + 0x50) >> 2) & 1 != 0 {
        return false;
    }
    let src = object + 0x88;
    if src != t {
        let id = h.read_u32(src);
        h.write_u32(t, id);
        h.f6474b0(0xb3b008, t + 8, src + 8);
        let w = h.read_u16(src + 0x20);
        h.write_u16(t + 0x20, w);
        let b = h.read_u8(src + 0x22);
        h.write_u8(t + 0x22, b);
    }
    let mut cl = h.read_u8(t + 0x20);
    if flag != 0 && (cl >> 6) & 1 != 0 {
        if h.f63f2d0(0xb3b048, t) != 0 {
            return true;
        }
        cl = h.read_u8(t + 0x20);
    }
    if (cl >> 4) & 1 == 0 {
        let cat = h.read_u64(object + 0x100) & !0x1f;
        if (h.read_u32(cat + 0x130) >> 2) & 1 == 0 {
            return false;
        }
    }
    let unit = h.read_u64(object + 0xf8);
    let p = h.fb806c0(0xb3b08b, unit, rsp + 0x30);
    h.f68fef0(0xb3b098, t, p);
    true
}

/// `0xb3de70(object)`: see the module; 1.
pub fn object_finish<H: StepHost>(h: &mut H, object: u64) -> u32 {
    let handle = h.read_u64(object + 0x100);
    let cat = handle & !0x1f;
    if cat != 0 && (h.read_u32(cat + 0x130) >> 1) & 1 != 0 {
        h.fb22ae0(0xb3dea4, object + 0xd8);
    }
    let handle = h.read_u64(object + 0x100);
    let rec = record(h, handle);
    let event = h.read_u32(rec + 0x158);
    if event != u32::MAX {
        let event = if (h.read_u32(object + 0x50) >> 2) & 1 != 0 { 0xd } else { event };
        h.fb3b870(0xb3dee7, object, event);
    }
    1
}

/// `0xb3b280(object)`: see the module. Entered by [`object_step`]'s tail jump (`ret`: where that was called from).
pub fn object_end<H: StepHost>(h: &mut H, object: u64, _ret: u32) {
    let rsp = h.local(0xa8);
    let flags = h.read_u32(object + 0x50);
    let keep = (flags >> 2) & 1 != 0;
    let first = flags & 1 != 0;
    let handle = h.read_u64(object + 0x100);
    if handle >= 0x20 {
        let p = handle & !0x1f;
        let v = h.read_u32(p + 0x78);
        h.write_u32(p + 0x78, v.wrapping_add(0x100));
    }
    h.virtual_call(0xb3b2d1, object, 0x48, &[]);
    let inst_at = rsp + 0xa0;
    h.f9b2d80(0xb3b2e5, inst_at, object + 0x58, 1);
    let unit = h.read_u64(object + 0xf8);
    if first {
        h.fb8dee0(0xb3b2f9, unit);
    }
    if !keep && unit != 0 && h.read_u64(inst_at) & !1 != 0 && handle & !0x1f != 0 {
        let rec = record(h, handle);
        let inst = h.read_u64(inst_at) & !1;
        let target = h.f828a40(0xb3b33c, inst, rsp + 0x50, rec + 0x78);
        h.fb3b9c0(0xb3b35d, rsp + 0x30, rec + 0x100, unit, inst_at, target);
        let c = h.read_u64(rsp + 0x58);
        if c >= 0x20 {
            release(h, c, 0xb3b377);
        }
    }
    h.f9b2ea0(0xb3b384, inst_at);
    if handle >= 0x20 {
        release(h, handle, 0xb3b3a5);
    }
}

/// `0xb3b3c0(object)`: see the module.
pub fn object_stop<H: StepHost>(h: &mut H, object: u64) {
    if h.read_u8(object + 0x50) & 1 == 0 {
        return;
    }
    let rsp = h.local(0x38);
    let rbp = rsp + 0x30;
    let flags = h.read_u32(object + 0x50);
    if (flags >> 3) & 1 == 0 && h.read_u64(object + 0x58) & !1 != 0 {
        let unit = h.read_u64(object + 0xf8);
        h.write_u64(rbp + 0x10, 0);
        let index = h.global(POINT_INDEX);
        let i = h.read_u32(index);
        if i <= 0xf {
            h.point_get(POINT_RETS[i as usize], crate::move_target::POINT_GET[i as usize], rbp + 0x10, unit + 0x60);
        }
        let z = h.read_u32(unit + 0x68);
        let x = h.read_u32(rbp + 0x10);
        h.write_u32(rbp - 0x10, x);
        let y = h.read_u32(rbp + 0x14);
        h.write_u32(rbp - 0xc, y);
        h.write_u32(rbp - 8, z);
        let inst = h.read_u64(object + 0x58) & !1;
        let table = h.global(POINT_TABLE);
        h.fa225b0(0xb3b518, inst, table, rbp - 0x10);
        let inst = h.read_u64(object + 0x58) & !1;
        h.fa1d870(0xb3b525, inst);
    }
    let cat = h.read_u64(object + 0x100) & !0x1f;
    if cat == 0 {
        return;
    }
    if (h.read_u32(cat + 0x130) >> 1) & 1 != 0 {
        h.fb22ae0(0xb3b54e, object + 0xd8);
    }
    let unit = h.read_u64(object + 0xf8);
    if h.read_u8(unit + 0x39) & 6 == 0 {
        let handle = h.read_u64(object + 0x100);
        let rec = record(h, handle);
        if h.read_u32(rec + 0x158) != u32::MAX {
            h.fb3b870(0xb3b58e, object, 0xd);
        }
    }
    let flags = h.read_u32(object + 0x50);
    h.write_u32(object + 0x50, flags & 0xffff_ff92);
    if flags & 1 == 0 {
        return;
    }
    let unit = h.read_u64(object + 0xf8);
    let b = h.read_u8(unit + 0x3d);
    h.write_u8(unit + 0x3d, b & 0xbf);
    let unit = h.read_u64(object + 0xf8);
    let at = if h.read_u8(unit + 0x3a) & 2 != 0 { 0x20 } else { 0x18 };
    let handle = h.read_u64(unit + at);
    let rec = record(h, handle);
    let r = h.f201c400(0xb3b5e8, unit + 0x1d8, rbp + 0x10);
    let c = h.read_u64(r);
    let a = if c != 0 { h.read_u16(c + 0x40) } else { 0xffff };
    let c = h.read_u64(rec + 0x88);
    let b = if c != 0 { h.read_u16(c + 0x40) } else { 0xffff };
    if a != b {
        let unit = h.read_u64(object + 0xf8);
        h.fb7deb0(0xb3b61e, unit);
    }
    let unit = h.read_u64(object + 0xf8);
    let p = h.read_u64(unit + 0x130);
    let first = if p != 0 { h.read_u64(p) & !1 } else { 0 };
    let order = if first != 0 { first - 8 } else { 0 };
    let id = if order != 0 { h.read_u32(order + 0x18) } else { 0 };
    if id == h.read_u32(object + 8) {
        h.fb80ac0(0xb3b661, unit, object + 0x10);
    }
}

/// `0xb3b9c0(out, &link, unit, &ctx, &target)`: see the module; `out`.
pub fn run_effect<H: StepHost>(h: &mut H, out: u64, link: u64, unit: u64, ctx_at: u64, target: u64) -> u64 {
    if h.read_u64(link) == 0 || h.f5f1510(0xb3b9f2, link) {
        h.write_u32(out, 1);
        let g = h.global(NO_RESULT);
        let v = h.read_u64(g);
        h.write_u64(out + 0x10, v);
        h.write_u64(out + 8, 0);
        h.write_u64(out + 0x18, 0);
        return out;
    }
    let rsp = h.local(0xa8);
    let ctx = h.read_u64(ctx_at) & !1;
    let (inst_at, rets) = if ctx == 0 {
        let t = rsp + 0x38;
        empty_target(h, t, 0xb3ba1e, false);
        h.f63ef50(0xb3ba42, t, unit);
        h.fa22f20(0xb3ba4f, t, unit);
        h.f9b2bb0(0xb3ba6f, rsp + 0x30, t, 1, 1, 1, 0);
        let c = h.read_u64(t + 8);
        if c >= 0x20 {
            release(h, c, 0xb3ba8d);
        }
        (rsp + 0x30, [0xb3baa8, 0xb3bab7, 0xb3baca, 0xb3bada, 0xb3bae4])
    } else {
        h.fa1e580(0xb3baf9, ctx, rsp + 0x88, 0);
        (rsp + 0x88, [0xb3bb17, 0xb3bb26, 0xb3bb42, 0xb3bb55, 0xb3bb62])
    };
    let inst = h.read_u64(inst_at) & !1;
    let v = h.read_u32(inst + 0x268);
    h.write_u32(inst + 0x268, v.wrapping_add(1));
    h.f63ef50(rets[0], inst + 0x58, unit);
    h.write_u8(inst + 0x266, 0);
    h.fa234e0(rets[1], inst);
    let inst = h.read_u64(inst_at) & !1;
    h.fb31a10(rets[2], inst, target, 0);
    h.fb2f150(rets[3], out, link, inst_at);
    h.f9b2ea0(rets[4], inst_at);
    out
}

/// `0xb3b870(object, event)`: see the module.
pub fn unit_event<H: StepHost>(h: &mut H, object: u64, event: u32) {
    let unit = h.read_u64(object + 0xf8);
    if h.read_u8(unit + 0x39) & 6 != 0 {
        return;
    }
    let rsp = h.local(0x88);
    let t = rsp + 0x30;
    empty_target(h, t, 0xb3b8b5, false);
    h.f63ef50(0xb3b8d9, t, unit);
    h.fa22f20(0xb3b8e6, t, unit);
    let inst_at = rsp + 0x70;
    h.f9b2bb0(0xb3b906, inst_at, t, 1, 1, 1, 0);
    let c = h.read_u64(t + 8);
    if c >= 0x20 {
        release(h, c, 0xb3b924);
    }
    let inst = h.read_u64(inst_at) & !1;
    let unit = h.read_u64(object + 0xf8);
    let v = h.read_u32(inst + 0x268);
    h.write_u32(inst + 0x268, v.wrapping_add(1));
    h.f63ef50(0xb3b946, inst + 0x58, unit);
    h.write_u8(inst + 0x266, 0);
    h.fa234e0(0xb3b955, inst);
    let v = h.read_u32(inst + 0x26c);
    h.write_u32(inst + 0x26c, v.wrapping_add(1));
    h.f63ef50(0xb3b96a, inst + 0xa8, unit);
    h.write_u8(inst + 0x267, 0);
    h.fa23630(0xb3b979, inst);
    let inst = h.read_u64(inst_at) & !1;
    h.write_u8(inst + 0x192, event as u8);
    let unit = h.read_u64(object + 0xf8);
    let inst = h.read_u64(inst_at) & !1;
    h.faa90f0(0xb3b99e, unit, inst);
    h.f9b2ea0(0xb3b9a3, inst_at);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const OBJ: u64 = 0x10_0000;
    const CAT: u64 = 0x11_0000;
    const DATA: u64 = 0x12_0000;
    const REC: u64 = 0x13_0000;
    const UNIT: u64 = 0x14_0000;
    const INST: u64 = 0x15_0000;
    const MOD: u64 = 0x16_0000;
    const LINK: u64 = 0x17_0000;
    const ZERO: u64 = 0x18_0000;
    const NAMED: u64 = 0x19_0000;
    const OUT: u64 = 0x1a_0000;
    const CTX: u64 = 0x1b_0000;

    struct Steps {
        r: Recorder,
        func: u32,
        mem: HashMap<u64, u8>,
        locals: u64,
    }

    impl Steps {
        fn has(&self, site: u32) -> bool {
            self.r.traced.iter().any(|c| c.0 == site)
        }
        fn next(&self) -> Option<(u32, u32)> {
            self.r.traced.get(self.r.calls.len()).copied()
        }
        fn get(&self, at: u64, n: u64) -> u64 {
            (0..n).map(|i| (*self.mem.get(&(at + i)).unwrap_or(&0) as u64) << (i * 8)).sum()
        }
        fn put(&mut self, at: u64, n: u64, v: u64) {
            for i in 0..n {
                self.mem.insert(at + i, (v >> (i * 8)) as u8);
            }
        }
        /// A call the trace shows at `ret` is recorded; else the function ran inside the caller's page.
        fn shown(&mut self, ret: u32, target: u32) -> bool {
            if self.r.next_is(ret) {
                self.r.call(ret, target);
                return true;
            }
            false
        }

        fn new(run: &Run, func: u32) -> Self {
            let mut h = Steps { r: Recorder::new(run), func, mem: HashMap::new(), locals: 0x1000_0000 };
            h.put(OBJ + 0x100, 8, CAT);
            h.put(CAT + 0x70, 8, DATA);
            h.put(DATA, 8, REC);
            h.put(CAT + 0x78, 4, 0x100);
            h.put(OBJ + 0xf8, 8, UNIT);
            h.put(OBJ + 0x58, 8, INST);
            h.put(UNIT + 0x18, 8, CAT);
            h.put(UNIT + 0x1d0, 8, MOD);
            h.put(ZERO, 8, 0);
            // the object's flags: bit 0 (stepping), bit 3 (no point to the instance) unless 0xa225b0 shows
            let flags = 1 | if h.has(0xb3b518) { 0 } else { 8 };
            h.put(OBJ + 0x50, 4, flags);
            // 0xb3e030: the unit's +0xa3 (2..=4: the tail jump; 5..: 0)
            h.put(UNIT + 0xa3, 1, if h.has(0xb3e142) { 2 } else { 5 });
            // the record's event (0xb3b870) when the trace shows it
            let event = h.has(0xb3dee7) || h.has(0xb3b8b5);
            h.put(REC + 0x158, 4, if event { 5 } else { 0xffff_ffff });
            // the effects: +0x120 (0xb3d7d0) and +0x100 (0xb3b280) not in these runs, +0xf8 (0xb3af10) and the
            // caller-less 0xb3b9c0 runs when 0x5f1510 shows
            if h.has(0xb3b9f2) {
                for at in [0xf8, 0x100, 0x110, 0x120] {
                    h.put(REC + at, 8, LINK);
                }
            }
            if func == 0xb3b9c0 {
                h.put(CTX, 8, if h.has(0xb3baf9) { INST } else { 0 });
            }
            // 0xb3af10's target: bit 6 (0x63f2d0) or bit 4 (the unit's point)
            h.put(OBJ + 0xa8, 2, if h.has(0xb3b048) { 0x40 } else { 0x10 });
            h
        }
    }

    impl StepHost for Steps {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.get(at, 1) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.get(at, 2) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.get(at, 4) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.get(at, 8)
        }
        fn write_u8(&mut self, at: u64, v: u8) {
            self.put(at, 1, v as u64);
        }
        fn write_u16(&mut self, at: u64, v: u16) {
            self.put(at, 2, v as u64);
        }
        fn write_u32(&mut self, at: u64, v: u32) {
            self.put(at, 4, v as u64);
        }
        fn write_u64(&mut self, at: u64, v: u64) {
            self.put(at, 8, v);
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes as u64 + 0x100;
            self.locals
        }
        fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64 {
            match (object, offset) {
                (OBJ, 0x48) => {
                    object_stop(self, object);
                    0
                }
                (OBJ, 0x50) if !self.r.next_is(ret) => object_check(self, object, ret) as u64,
                (OBJ, 0x58) if self.func == 0xb3af10 => object_effect(self, object, args[0] as u8) as u64,
                (OBJ, 0x10) => {
                    self.r.virtual_call(ret);
                    // 0: the record's effect +0x110 follows
                    !self.r.next_is(0xb3e0ee) as u64
                }
                (MOD, 0x100) => {
                    self.r.virtual_call(ret);
                    // 0 when the effect's target follows
                    !self.next().is_some_and(|c| matches!(c.0, 0xb3b008 | 0xb3afc5)) as u64
                }
                _ => {
                    if self.r.next_is(ret) {
                        self.r.virtual_call(ret);
                    }
                    1
                }
            }
        }
        fn fb3b9c0(&mut self, ret: u32, out: u64, link: u64, unit: u64, ctx_at: u64, target: u64) -> u64 {
            if self.func != 0xb3b9c0 && self.shown(ret, 0xb3b9c0) {
                return out;
            }
            run_effect(self, out, link, unit, ctx_at, target)
        }
        fn fb3d7d0(&mut self, ret: u32, object: u64) {
            if !self.shown(ret, 0xb3d7d0) {
                object_repeat(self, object);
            }
        }
        fn fb3b870(&mut self, ret: u32, object: u64, event: u32) {
            if !self.shown(ret, 0xb3b870) {
                unit_event(self, object, event);
            }
        }
        fn fb3e1a0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb3e1a0);
        }
        fn fb17a60(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xb17a60);
            ZERO
        }
        fn f5f1510(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x5f1510);
            !self.next().is_some_and(|c| matches!(c.0, 0xb3baf9 | 0xb3ba1e))
        }
        fn f63d3c0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x63d3c0);
        }
        fn f68fef0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x68fef0);
        }
        fn f645c50(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x645c50);
        }
        fn f6474b0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x6474b0);
        }
        fn f63f2d0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x63f2d0);
            !self.next().is_some_and(|c| c.0 == 0xb3b08b) as u64
        }
        fn fa20a50(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa20a50);
            out
        }
        fn f828fd0(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0x828fd0);
            self.next().is_some_and(|c| c.0 == 0xb3d970) as u64 * NAMED
        }
        fn f8297f0(&mut self, ret: u32, _: u32) -> u32 {
            self.r.call(ret, 0x8297f0);
            0
        }
        fn fa20300(&mut self, ret: u32, _: u64, _: u32) -> u64 {
            self.r.call(ret, 0xa20300);
            NAMED
        }
        fn f828a40(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0x828a40);
            out
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn f63ef50(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x63ef50);
        }
        fn fa22f20(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa22f20);
        }
        fn f9b2bb0(&mut self, ret: u32, out: u64, _: u64, _: u8, _: u8, _: u8, _: u8) {
            self.r.call(ret, 0x9b2bb0);
            self.put(out, 8, INST);
        }
        fn fa1e580(&mut self, ret: u32, _: u64, out: u64, _: u64) {
            self.r.call(ret, 0xa1e580);
            self.put(out, 8, INST);
        }
        fn f9b2d80(&mut self, ret: u32, out: u64, _: u64, _: u8) {
            self.r.call(ret, 0x9b2d80);
            self.put(out, 8, INST);
        }
        fn fa234e0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa234e0);
        }
        fn fa23630(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa23630);
        }
        fn fb31a10(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb31a10);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        fn fa225b0(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa225b0);
        }
        fn fa1d870(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa1d870);
        }
        fn fb2f150(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb2f150);
        }
        fn fb8dee0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb8dee0);
        }
        fn fb806c0(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0xb806c0);
            out
        }
        fn fb7fe50(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0xb7fe50);
            0
        }
        fn fb7deb0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb7deb0);
        }
        fn fb80ac0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xb80ac0);
        }
        fn faa90f0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xaa90f0);
        }
        fn point_get(&mut self, ret: u32, function: u32, _: u64, _: u64) {
            self.r.call(ret, function);
        }
        fn fb22470(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb22470);
            true
        }
        fn fb22ae0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb22ae0);
        }
        fn f201c400(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x201c400);
            // the unit's kinds differ when 0xb7deb0 follows: a link with id 0 against none (0xffff)
            let differ = self.next().is_some_and(|c| c.0 == 0xb3b61e);
            self.put(out, 8, differ as u64 * NAMED);
            out
        }
    }

    fn check(run: &Run, func: u32) {
        let mut h = Steps::new(run, func);
        match func {
            0xb3dfb0 => object_step(&mut h, OBJ, run.caller),
            0xb3d7d0 => object_repeat(&mut h, OBJ),
            0xb3e030 => {
                object_check(&mut h, OBJ, 0);
            }
            0xb3af10 => {
                object_effect(&mut h, OBJ, 1);
            }
            0xb3de70 => {
                object_finish(&mut h, OBJ);
            }
            _ => {
                run_effect(&mut h, OUT, REC + 0x100, UNIT, CTX, ZERO);
            }
        }
        h.r.check();
    }

    pub(crate) fn check_object_step(run: &Run) {
        check(run, 0xb3dfb0);
    }
    pub(crate) fn check_object_repeat(run: &Run) {
        check(run, 0xb3d7d0);
    }
    pub(crate) fn check_object_check(run: &Run) {
        check(run, 0xb3e030);
    }
    pub(crate) fn check_object_effect(run: &Run) {
        check(run, 0xb3af10);
    }
    pub(crate) fn check_object_finish(run: &Run) {
        check(run, 0xb3de70);
    }
    pub(crate) fn check_run_effect(run: &Run) {
        check(run, 0xb3b9c0);
    }

    #[test]
    fn steps_in_the_trace_format() {
        check_object_step(&parse(
            "call 1 0 b3dfb0 999ab4 b3dfc8:b3e1a0 b3dfed:b17a60 0:b3e030 b3e08e:b3c5a0\n",
            None,
        )[0]);
        check_object_step(&parse(
            "call 1 0 b3dfb0 999ab4 b3dfc8:b3e1a0 b3dfed:b17a60 0:b3e030 b3e08e:b3c5a0 b3e142:b7fe50 \
             b3e006:b3af10 b3e014:b3de70 0:b3b3c0 b3b5e8:201c400 b3b61e:b7deb0 b3b661:b80ac0 0:b3b280 \
             b3b2e5:9b2d80 b3b2f9:b8dee0 b3b33c:828a40 b3b384:9b2ea0\n",
            None,
        )[0]);
        check_object_effect(&parse(
            "call 1 0 b3af10 b3e006 b3af4f:63d3c0 b3af99:b45bf0 b3b008:6474b0 b3b048:63f2d0 0:b3b9c0 \
             b3b9f2:5f1510 b3baf9:a1e580 b3bb17:63ef50 b3bb26:a234e0 b3bb42:b31a10 b3bb55:b2f150 b3bb62:9b2ea0\n",
            None,
        )[0]);
        check_object_effect(&parse(
            "call 1 0 b3af10 b3e006 b3af4f:63d3c0 b3af99:b45bf0 b3b008:6474b0 b3b08b:b806c0 b3b098:68fef0 \
             0:b3b9c0 b3b9f2:5f1510 b3baf9:a1e580 b3bb17:63ef50 b3bb26:a234e0 b3bb42:b31a10 b3bb55:b2f150 \
             b3bb62:9b2ea0\n",
            None,
        )[0]);
        check_object_finish(&parse("call 1 0 b3de70 b3e014 b3dee7:b3b870\n", None)[0]);
        check_object_check(&parse("call 1 0 b3e030 b3d61b b3e08e:b3c5a0\n", None)[0]);
        check_object_repeat(&parse("call 1 0 b3d7d0 b3cd50\n", None)[0]);
        check_run_effect(&parse("call 1 0 b3b9c0 b3ccb8\n", None)[0]);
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
