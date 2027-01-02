//! The unit pass's movement step (Base98785), call by call from the machine code: `0x996ac0` (called by the unit
//! pass at `0x999c44`), the step `0xb80b60` it calls or tail-jumps to, and the actor value `0x9b4a00 → 0x1abe680`
//! it ends with.
//!
//! `0xb80b60` dispatches by the unit's mover object (`unit+0x1d0`, its vtable `+0x50` is `0xc68570` in the
//! trace) or by the movement kind of the unit's link `unit+0x1d8` (`0x201c340`: 1 → `0xb816f0`, the ground mover
//! modelled in `engine_mover.rs`; 2 → `0xb849c0`). Without either it slows the unit (`+0xa3 == 7`) or pushes it
//! away from the units around it (search `0x9a8450`, `0x9a9170`/`0x9a9e20` per unit, `0x9a87f0`).
//!
//! Fields read here (20.12 values): `+0x60` position, `+0x74` velocity, `+0x7c` facing, `+0xa3` move state,
//! `+0xd0` move target, `+0xf4` counter of the push pass, `+0xfc` reach, `+0x10c` max speed, `+0x114`
//! deceleration, `+0x294` (`0xb17a60`) and `+0x29c` the value passed to the actor `+0x210`.

/// The table of point reads indexed by `[0x3366118]` (one of `crate::move_target::POINT_GET`) and their return
/// sites in `0xb80b60`, per call: own point `unit+0x60` (table at `0xb81624`), move target `unit+0xd0`
/// (`0xb81664`), the other unit's point (`0xb816a4`).
pub const OWN_POINT_RETS: [u32; 16] = [
    0xb80e18, 0xb80e26, 0xb80e34, 0xb80e42, 0xb80e50, 0xb80e5b, 0xb80e66, 0xb80e71, 0xb80e7c, 0xb80e87, 0xb80e92,
    0xb80e9d, 0xb80ea8, 0xb80eb3, 0xb80ebe, 0xb80ec9,
];
pub const TARGET_POINT_RETS: [u32; 16] = [
    0xb80ef8, 0xb80f06, 0xb80f14, 0xb80f22, 0xb80f30, 0xb80f3b, 0xb80f46, 0xb80f51, 0xb80f5c, 0xb80f67, 0xb80f72,
    0xb80f7d, 0xb80f88, 0xb80f93, 0xb80f9e, 0xb80fa9,
];
pub const OTHER_POINT_RETS: [u32; 16] = [
    0xb8116b, 0xb81179, 0xb81187, 0xb81195, 0xb811a3, 0xb811ae, 0xb811b9, 0xb811c4, 0xb811cf, 0xb811da, 0xb811e5,
    0xb811f0, 0xb811fb, 0xb81206, 0xb81211, 0xb8121c,
];
/// The point-table index (`[0x3366118]`, 16 entries; others read no point).
pub const POINT_INDEX: u32 = 0x3366118;
/// `[0x2f7356c]`: the cap of the push step (`0xb80d94`).
pub const PUSH_STEP_CAP: u32 = 0x2f7356c;
/// The per-player masks `[0x35a1cd0 + p*4] & [0x35a1f20 + p*4]` (`p = unit+0x44`) of the search (`0xb80ff9`).
pub const PLAYER_MASKS: [u32; 2] = [0x35a1cd0, 0x35a1f20];
/// `0x1abe680`: the factor of the actor value, f32 at `0x264262c` (bytes `00 00 80 39`, 1/4096).
pub const ACTOR_VALUE_SCALE: u32 = 0x3980_0000;
/// `0xb816f0`'s code (one chunk `0xb816f0..0xb8376c`, `decomp/scripts/dis_func.py`).
pub const GROUND_MOVER: std::ops::Range<u32> = 0xb816f0..0xb8376c;

pub trait MoveStepHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, v: u8);
    fn write_u32(&mut self, at: u64, v: u32);
    fn write_u64(&mut self, at: u64, v: u64);
    /// The address of the image's `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A zeroed stack buffer of `bytes`.
    fn local(&mut self, bytes: u32) -> u64;
    /// `call [[object] + offset]` returning to `ret`; `rax`.
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64;
    /// `jmp [[object] + offset]`: a tail jump (no return site in this function).
    fn virtual_jump(&mut self, object: u64, offset: u32);

    /// `0xb80b60(unit)` called from `ret` (0: the tail jump `0x996b6e`).
    fn fb80b60(&mut self, _ret: u32, unit: u64)
    where
        Self: Sized,
    {
        move_step(self, unit);
    }
    fn fb898f0(&mut self, ret: u32, unit: u64);
    /// `0x201c400(&handle, &out)`: the link's catalog entry; the address of the result.
    fn f201c400(&mut self, ret: u32, handle: u64, out: u64) -> u64;
    fn fb884e0(&mut self, ret: u32, unit: u64);
    /// `0x30c740(&v)`: normalizes `v` in place, returns its length (`crate::engine_math::normalize`).
    fn f30c740(&mut self, ret: u32, v: u64) -> u32;
    fn fb7df50(&mut self, ret: u32, unit: u64) -> bool;
    fn f9961b0(&mut self, ret: u32, unit: u64) -> u8;
    /// One of `crate::move_target::POINT_GET` `(out, at)`.
    fn fpoint(&mut self, ret: u32, target: u32, out: u64, at: u64);
    /// `0x828f80(unit)`: the address of its radius.
    fn f828f80(&mut self, ret: u32, unit: u64) -> u64;
    /// `0x9a8450(search, &point, radius)`, `0x9a8d40(search, unit)`, `0x9a9bd0(search)`, `0x9a87f0(search)`.
    fn f9a8450(&mut self, ret: u32, search: u64, point: u64, radius: u32);
    fn f9a8d40(&mut self, ret: u32, search: u64, unit: u64);
    fn f9a9bd0(&mut self, ret: u32, search: u64);
    fn f9a87f0(&mut self, ret: u32, search: u64);
    /// `0x9a9170(search)`: another unit found.
    fn f9a9170(&mut self, ret: u32, search: u64) -> bool;
    /// `0x9a9e20(search)`: the found unit (0 = none).
    fn f9a9e20(&mut self, ret: u32, search: u64) -> u64;
    /// `0x63f2d0(at)`: the unit of a target (0 = none).
    fn f63f2d0(&mut self, ret: u32, at: u64) -> u64;
    /// `0x30d980(angle)`: the engine sine (`crate::engine_math::sin_binary`).
    fn f30d980(&mut self, ret: u32, angle: u32) -> i32;
    fn f992e60(&mut self, ret: u32, unit: u64) -> u64;
    /// `0x98acf0(at, &from, &to, reach)`.
    fn f98acf0(&mut self, ret: u32, at: u64, from: u64, to: u64, reach: u32) -> bool;
    /// `0x201c340(&handle)`: the link's movement kind.
    fn f201c340(&mut self, ret: u32, handle: u64) -> u32;
    fn fb816f0(&mut self, ret: u32, unit: u64);
    fn fb849c0(&mut self, ret: u32, unit: u64);
    /// `0xb17a60(at, &out)`: the address of the result.
    fn fb17a60(&mut self, ret: u32, at: u64, out: u64) -> u64;
    fn f980420(&mut self, ret: u32, actor: u64) -> u32;
}

fn i8_at<H: MoveStepHost>(h: &mut H, at: u64) -> i8 {
    h.read_u8(at) as i8
}

/// The catalog record of the field `[unit + at]`: `[[field & ~0x1f] + 0x70] + (field & 0x1f) * 8`.
fn record<H: MoveStepHost>(h: &mut H, unit: u64, at: u64) -> u64 {
    let field = h.read_u64(unit + at);
    let table = h.read_u64((field & !0x1f) + 0x70);
    h.read_u64(table + (field & 0x1f) * 8)
}

/// `+0x18`, or `+0x20` when bit 7 of `+0x39` is set (`movsx; sar 0x3f; and 8`).
fn type_field<H: MoveStepHost>(h: &mut H, unit: u64) -> u64 {
    if i8_at(h, unit + 0x39) < 0 {
        0x20
    } else {
        0x18
    }
}

/// `[entry + 0x40]` of a catalog entry pointer, `0xffff` for none (`0xb80c22..0xb80c40`).
fn entry_id<H: MoveStepHost>(h: &mut H, entry: u64) -> u16 {
    if entry == 0 {
        0xffff
    } else {
        h.read_u16(entry + 0x40)
    }
}

/// A point read through the table `[0x3366118]` into the zeroed `out` (no call for an index above 15).
fn read_point<H: MoveStepHost>(h: &mut H, rets: &[u32; 16], out: u64, at: u64) {
    h.write_u64(out, 0);
    let index_at = h.global(POINT_INDEX);
    let index = h.read_u32(index_at) as usize;
    if index <= 0xf {
        h.fpoint(rets[index], crate::move_target::POINT_GET[index], out, at);
    }
}

fn scale12(v: i32, by: i32) -> i32 {
    ((v as i64 * by as i64) >> 12) as i32
}

/// `0x9b4a00(unit, value)`: `0x1abe680(unit+0x210, value)`.
pub fn actor_value<H: MoveStepHost>(h: &mut H, unit: u64, value: i32) {
    let actor = h.read_u64(unit + 0x210);
    actor_value_set(h, actor, value);
}

/// `0x1abe680(actor, value)`: `+0x2f4 = +0x2f0`, `+0x2fc = 0x980420(actor)`, `+0x2f0 = f32(value) / 4096`.
pub fn actor_value_set<H: MoveStepHost>(h: &mut H, actor: u64, value: i32) {
    let e = h.f980420(0x1abe694, actor);
    let old = h.read_u32(actor + 0x2f0);
    h.write_u32(actor + 0x2f4, old);
    h.write_u32(actor + 0x2fc, e);
    let v = value as f32 * f32::from_bits(ACTOR_VALUE_SCALE);
    h.write_u32(actor + 0x2f0, v.to_bits());
}

/// `((i64)[p] << 8) >> 12` of the `0xb17a60` result (`0x996af2`, `0x996b9f`).
fn step_value<H: MoveStepHost>(h: &mut H, ret: u32, unit: u64) -> i32 {
    let out = h.local(8);
    let p = h.fb17a60(ret, unit + 0x294, out);
    let v = h.read_u32(p) as i32 as i64;
    ((v << 8) >> 12) as i32
}

/// `0x996ac0(unit)`.
pub fn unit_move_pass<H: MoveStepHost>(h: &mut H, unit: u64) {
    let mover = h.read_u64(unit + 0x1d0);
    if mover == 0 {
        h.fb80b60(0x996ae1, unit);
        let d = step_value(h, 0x996af2, unit);
        let mut v = d.wrapping_add(h.read_u32(unit + 0x29c) as i32);
        if v < 0 {
            v = 0x7fff_ffff;
        }
        h.write_u32(unit + 0x29c, v as u32);
        actor_value(h, unit, v);
        return;
    }
    if h.read_u8(unit + 0xa3) != 0xa {
        let ready = h.virtual_call(0x996b36, mover, 0x110, &[]) as u8;
        if ready == 0 {
            if h.read_u8(unit + 0x39) & 6 != 0 && h.read_u8(unit + 0xa3) != 4 {
                let mover = h.read_u64(unit + 0x1d0);
                h.virtual_jump(mover, 0x48);
            } else {
                h.fb80b60(0, unit);
            }
            return;
        }
    }
    let old = h.read_u32(unit + 0x29c) as i32;
    let d = step_value(h, 0x996b94, unit);
    let cur = h.read_u32(unit + 0x29c) as i32;
    let mut delta = d.wrapping_add(old);
    if delta < 0 {
        delta = 0x7fff_ffff;
    }
    let delta = delta.wrapping_sub(old);
    let mut v = cur.wrapping_add(delta);
    if v < 0 {
        v = 0x7fff_ffff;
    }
    h.write_u32(unit + 0x29c, v as u32);
    let mover = h.read_u64(unit + 0x1d0);
    h.virtual_call(0x996bcb, mover, 0x70, &[delta as u32 as u64]);
    if h.read_u8(unit + 0x39) & 6 != 0 && h.read_u8(unit + 0xa3) != 4 {
        let mover = h.read_u64(unit + 0x1d0);
        h.virtual_call(0x996be7, mover, 0x48, &[]);
    } else {
        h.fb80b60(0x996bf1, unit);
    }
    if i8_at(h, unit + 0x4d) > 0 || h.read_u8(unit + 0x3b) & 0x40 != 0 {
        let mover = h.read_u64(unit + 0x1d0);
        let kind = h.read_u64(mover + 0x18) & !0x1f;
        if h.read_u8(kind + 0x94) & 1 == 0 {
            h.virtual_call(0x996c1d, mover, 0x78, &[delta as u32 as u64]);
            h.write_u32(unit + 0x29c, if old < 0 { 0x7fff_ffff } else { old as u32 });
            actor_value(h, unit, old);
            return;
        }
    }
    let v = h.read_u32(unit + 0x29c) as i32;
    actor_value(h, unit, v);
}

/// `0xb80b60(unit)`.
pub fn move_step<H: MoveStepHost>(h: &mut H, unit: u64) {
    h.fb898f0(0xb80b78, unit);
    if i8_at(h, unit + 0x4d) > 0 || h.read_u8(unit + 0x3b) & 0x40 != 0 {
        let mover = h.read_u64(unit + 0x1d0);
        let ready = mover != 0 && {
            let kind = h.read_u64(mover + 0x18) & !0x1f;
            h.read_u8(kind + 0x94) & 1 != 0
        };
        if !ready {
            // 0xb815f6: state 7 → 0, above → 8
            let state = h.read_u8(unit + 0xa3);
            if state >= 7 {
                h.write_u8(unit + 0xa3, if state <= 7 { 0 } else { 8 });
            }
            return;
        }
    }
    if h.read_u64(unit + 0x1d8) & !0x1f == 0 || h.read_u8(unit + 0x39) & 6 != 0 {
        return;
    }
    if h.read_u8(unit + 0x3d) & 0x40 == 0 {
        let at = if h.read_u8(unit + 0x3a) & 2 != 0 { 0x20 } else { 0x18 };
        let rec = record(h, unit, at);
        let out = h.local(8);
        let found = h.f201c400(0xb80c1f, unit + 0x1d8, out);
        let entry = h.read_u64(found);
        let have = entry_id(h, entry);
        let entry = h.read_u64(rec + 0x88);
        let want = entry_id(h, entry);
        if have != want {
            h.fb884e0(0xb80c4d, unit);
        }
    }
    let mover = h.read_u64(unit + 0x1d0);
    if mover != 0 {
        let state = h.read_u8(unit + 0xa3);
        let mut mover = mover;
        if matches!(state, 0 | 7 | 8) {
            let s = h.virtual_call(0xb80c76, mover, 0x120, &[]) as u8;
            h.write_u8(unit + 0xa3, s);
            mover = h.read_u64(unit + 0x1d0);
        }
        h.virtual_call(0xb80c8a, mover, 0x50, &[]);
        return;
    }
    if h.read_u8(unit + 0x3f) & 2 != 0 {
        return;
    }
    if h.read_u8(unit + 0x3d) & 8 != 0 || i8_at(h, unit + 0x53) > 0 || h.read_u8(unit + 0x3b) & 0x20 != 0 {
        h.write_u64(unit + 0x74, 0);
        return;
    }
    let state = h.read_u8(unit + 0xa3);
    if state == 7 {
        let decel = h.read_u32(unit + 0x114) as i32;
        let len = h.f30c740(0xb80cd8, unit + 0x74) as i32;
        let mut left = len.wrapping_sub(decel);
        if left <= 0 {
            left = 0;
            h.write_u8(unit + 0xa3, 0);
            h.write_u32(unit + 0xfc, 0x8000);
            let x = h.read_u32(unit + 0x60);
            h.write_u32(unit + 0xd0, x);
            let y = h.read_u32(unit + 0x64);
            h.write_u32(unit + 0xd4, y);
        }
        scale_velocity(h, unit, left);
        return;
    }
    if state > 7 {
        let kind = h.f201c340(0xb815d0, unit + 0x1d8);
        match kind {
            1 => h.fb816f0(0xb815ec, unit),
            2 => h.fb849c0(0xb815e2, unit),
            _ => {}
        }
        return;
    }
    let speed = h.read_u32(unit + 0x10c) as i32;
    let quarter = speed / 4;
    let (limit, step) = if h.fb7df50(0xb80d7c, unit) {
        let mut step = quarter / 4;
        let cap_at = h.global(PUSH_STEP_CAP);
        let cap = h.read_u32(cap_at) as i32;
        if step >= cap {
            step = if cap < quarter { cap } else { quarter };
        }
        if state <= 6 {
            let count = h.read_u32(unit + 0xf4).wrapping_add(1);
            h.write_u32(unit + 0xf4, count);
            if count > 8 {
                let still = h.read_u32(unit + 0x78) | h.read_u32(unit + 0x74) == 0;
                let blocked = still && h.f9961b0(0xb80ddd, unit) & 7 != 0;
                if !blocked && push_apart(h, unit, quarter, step) {
                    return;
                }
            }
        }
        if h.read_u8(unit + 0xa3) == 6 {
            return;
        }
        (quarter, step)
    } else {
        (speed, quarter)
    };
    // 0xb8152f: the velocity shrinks to at most `limit − step`, less `step`
    if h.read_u32(unit + 0x78) | h.read_u32(unit + 0x74) == 0 {
        return;
    }
    let mut left = limit.wrapping_sub(step);
    let len = h.f30c740(0xb81545, unit + 0x74) as i32;
    if len < left {
        left = len;
    }
    left = left.wrapping_sub(step);
    if left < 0 {
        left = 0;
    }
    scale_velocity(h, unit, left);
}

/// `+0x74 = +0x74 · by >> 12`, `+0x78` the same (the velocity is normalized by then).
fn scale_velocity<H: MoveStepHost>(h: &mut H, unit: u64, by: i32) {
    let x = h.read_u32(unit + 0x74) as i32;
    h.write_u32(unit + 0x74, scale12(x, by) as u32);
    let y = h.read_u32(unit + 0x78) as i32;
    h.write_u32(unit + 0x78, scale12(y, by) as u32);
}

/// `0xb80de5..0xb81525`: the pass over the units around; true when it stored the velocity and returned
/// (`0xb815b1`).
fn push_apart<H: MoveStepHost>(h: &mut H, unit: u64, limit: i32, step: i32) -> bool {
    let own = h.local(8);
    read_point(h, &OWN_POINT_RETS, own, unit + 0x60);
    let target = h.local(8);
    read_point(h, &TARGET_POINT_RETS, target, unit + 0xd0);
    let radius_at = h.f828f80(0xb80fb1, unit);
    let radius = h.read_u32(radius_at).wrapping_add(0x1000);
    let search = h.local(0x50);
    h.f9a8450(0xb80fc8, search, own, radius);
    h.f9a8d40(0xb80fd4, search, unit);
    let player = h.read_u8(unit + 0x44) as u64;
    let v = h.read_u32(search + 0x2c) | 0x5000_0000;
    h.write_u32(search + 0x2c, v);
    let own_mask = h.read_u32(unit + 0x2e8);
    h.write_u8(search + 0x44, 1);
    let a = h.global(PLAYER_MASKS[0]);
    let b = h.global(PLAYER_MASKS[1]);
    let mask = h.read_u32(a + player * 4) & h.read_u32(b + player * 4);
    h.write_u32(search + 0x28, mask);
    let flags = (h.read_u32(search + 0x30) & !(1 << 30)) | (1 << 28);
    h.write_u32(search + 0x30, flags);
    let at = type_field(h, unit);
    let rec = record(h, unit, at);
    let kinds = h.read_u32(rec + 0x48) | h.read_u32(unit + 0x2e4);
    let vector = h.local(8);
    h.f9a9bd0(0xb81054, search);
    let mut more = h.f9a9170(0xb8105d, search);
    while more {
        let other = h.f9a9e20(0xb8106e, search);
        let places = Places { own, target, vector };
        if other != 0 && push_from(h, unit, other, places, own_mask, kinds, limit, step) {
            let push = h.read_u64(vector);
            h.write_u64(unit + 0x74, push);
            h.f9a87f0(0xb815c2, search);
            return true;
        }
        more = h.f9a9170(0xb81514, search);
    }
    h.f9a87f0(0xb81525, search);
    false
}

/// The stack places of [`push_apart`]: own point (`rbp+0x7f`), move target (`rbp−0x69`), the vector
/// (`rbp−0x79`: the distance, then the new velocity).
#[derive(Clone, Copy)]
struct Places {
    own: u64,
    target: u64,
    vector: u64,
}

/// One found unit of [`push_apart`] (`0xb8107a..0xb81502`); true at `0xb815b1` with the new velocity in
/// `places.vector`.
#[allow(clippy::too_many_arguments)]
fn push_from<H: MoveStepHost>(
    h: &mut H,
    unit: u64,
    other: u64,
    places: Places,
    own_mask: u32,
    kinds: u32,
    limit: i32,
    step: i32,
) -> bool {
    if h.read_u8(other + 0xa3) > 6
        || i8_at(h, other + 0x4c) > 0
        || h.read_u8(other + 0x3c) & 0x10 != 0
        || h.read_u8(other + 0x41) & 0x10 != 0
    {
        return false;
    }
    let at = type_field(h, other);
    let rec = record(h, other, at);
    let open = !(h.read_u32(other + 0x2e8) | own_mask);
    let their = (h.read_u32(rec + 0x48) | h.read_u32(other + 0x2e4)) & open;
    if kinds & their == 0 {
        return false;
    }
    let at = if h.read_u8(other + 0x3a) & 4 != 0 { 0x20 } else { 0x18 };
    let kind = h.read_u64(other + at) & !0x1f;
    if h.read_u8(kind + 0xde) & 8 != 0 {
        return false;
    }
    let theirs = if (h.read_u8(other + 0xa8 + 0x20) >> 6) & 1 != 0 { h.f63f2d0(0xb81125, other + 0xa8) } else { 0 };
    if theirs == unit {
        return false;
    }
    let Places { own, target, .. } = places;
    let point = h.local(8);
    read_point(h, &OTHER_POINT_RETS, point, other + 0x60);
    let (ox, oy) = (h.read_u32(own) as i32, h.read_u32(own + 4) as i32);
    let (px, py) = (h.read_u32(point) as i32, h.read_u32(point + 4) as i32);
    let diff = places.vector;
    h.write_u32(diff, ox.wrapping_sub(px) as u32);
    h.write_u32(diff + 4, oy.wrapping_sub(py) as u32);
    let dist = h.f30c740(0xb8123a, diff) as i32;
    let their_radius = body_radius(h, other);
    let own_radius = body_radius(h, unit);
    if dist >= own_radius.wrapping_add(their_radius) {
        return false;
    }
    let (x, y) = if dist == 0 {
        let own_id = h.read_u32(unit + 0x10) & 0xffc0_0000;
        let their_id = h.read_u32(other + 0x10) & 0xffc0_0000;
        if own_id < their_id {
            let facing = h.read_u32(unit + 0x7c);
            let (x, y) = facing_vector(h, facing, [0xb812c4, 0xb812eb]);
            h.write_u32(diff, x as u32);
            (x, y)
        } else {
            let facing = h.read_u32(other + 0x7c);
            let (x, y) = facing_vector(h, facing, [0xb81311, 0xb81338]);
            h.write_u32(diff, x.wrapping_neg() as u32);
            h.write_u32(diff + 4, y.wrapping_neg() as u32);
            (x.wrapping_neg(), y.wrapping_neg())
        }
    } else {
        (h.read_u32(diff) as i32, h.read_u32(diff + 4) as i32)
    };
    let vx = h.read_u32(unit + 0x74) as i32;
    let vy = h.read_u32(unit + 0x78) as i32;
    let mut nx = scale12(x, step).wrapping_add(vx);
    let mut ny = scale12(y, step).wrapping_add(vy);
    h.write_u32(diff, nx as u32);
    h.write_u32(diff + 4, ny as u32);
    let len2 = (nx as i64 * nx as i64).wrapping_add(ny as i64 * ny as i64) as u64;
    let limit64 = limit as i64;
    if len2 > (limit64 * limit64) as u64 {
        h.f30c740(0xb813bc, diff);
        nx = ((h.read_u32(diff) as i32 as i64 * limit64) >> 12) as i32;
        ny = ((h.read_u32(diff + 4) as i32 as i64 * limit64) >> 12) as i32;
        h.write_u32(diff, nx as u32);
        h.write_u32(diff + 4, ny as u32);
    }
    if h.read_u8(unit + 0xa3) < 4 {
        return true;
    }
    let (tx, ty) = (h.read_u32(target) as i32, h.read_u32(target + 4) as i32);
    let dy = oy.wrapping_sub(ty);
    let dx = ox.wrapping_sub(tx);
    let sq = |v: i32| (v as i64 * v as i64) as u64;
    let before = sq(dx).wrapping_add(sq(dy));
    let after = sq(dx.wrapping_add(nx)).wrapping_add(sq(dy.wrapping_add(ny)));
    if before >= after {
        return true;
    }
    let extra = if h.read_u8(unit + 0x42) & 4 != 0 {
        let at = h.f828f80(0xb8143f, unit);
        h.read_u32(at)
    } else {
        0
    };
    let mut reach = h.read_u32(unit + 0xfc).wrapping_add(extra);
    if (h.read_u8(unit + 0xa8 + 0x20) >> 6) & 1 != 0 {
        let aim = h.f63f2d0(0xb8146b, unit + 0xa8);
        if aim != 0 {
            if h.read_u8(aim + 0x38) & 0x40 != 0 {
                let ahead = h.local(8);
                h.write_u32(ahead, ox.wrapping_add(nx.wrapping_mul(4)) as u32);
                h.write_u32(ahead + 4, oy.wrapping_add(ny.wrapping_mul(4)) as u32);
                let m = h.f992e60(0xb814b3, aim);
                return h.f98acf0(0xb814ca, m + 0x4098, point, ahead, reach);
            }
            let at = h.f828f80(0xb81486, aim);
            reach = reach.wrapping_add(h.read_u32(at));
        }
    }
    let far = sq(dx.wrapping_add(nx.wrapping_mul(4))).wrapping_add(sq(dy.wrapping_add(ny.wrapping_mul(4))));
    far <= sq(reach as i32)
}

/// `[type + 0x5d8]` of the unit's type (`+0x18`/`+0x20` by bit 7 of `+0x39`), 0 when `+0x39 & 6`.
fn body_radius<H: MoveStepHost>(h: &mut H, unit: u64) -> i32 {
    if h.read_u8(unit + 0x39) & 6 != 0 {
        return 0;
    }
    let at = type_field(h, unit);
    let kind = h.read_u64(unit + at) & !0x1f;
    h.read_u32(kind + 0x5d8) as i32
}

/// `0xb812b4..0xb812fc`: `(|sin(f << 17)| >> 18, |sin((f − 0x2000) << 17)| >> 18)`, each with the sign of its
/// angle word (`sar 0x12; xor s; sub s` with `s = angle >> 31`).
fn facing_vector<H: MoveStepHost>(h: &mut H, facing: u32, rets: [u32; 2]) -> (i32, i32) {
    let a = facing << 17;
    let s = h.f30d980(rets[0], a);
    let sa = (a as i32) >> 31;
    let x = ((s >> 18) ^ sa).wrapping_sub(sa);
    let b = facing.wrapping_add(0xffff_e000) << 17;
    let s = h.f30d980(rets[1], b);
    let sb = (b as i32) >> 31;
    let y = ((s >> 18) ^ sb).wrapping_sub(sb);
    (x, y)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const UNIT: u64 = 0x10_0000;
    const MOVER: u64 = 0x11_0000;
    const MOVER_KIND: u64 = 0x12_0000;
    const CAT: u64 = 0x13_0000;
    const DATA: u64 = 0x14_0000;
    const REC: u64 = 0x15_0000;
    const ACTOR: u64 = 0x16_0000;
    const LINK: u64 = 0x17_0020;

    struct Moves {
        r: Recorder,
        mem: HashMap<u64, u8>,
        locals: u64,
    }

    impl Moves {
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

        fn new(run: &Run) -> Self {
            let mut h = Moves { r: Recorder::new(run), mem: HashMap::new(), locals: 0x1000_0000 };
            h.put(UNIT + 0x18, 8, CAT);
            h.put(CAT + 0x70, 8, DATA);
            h.put(DATA, 8, REC);
            h.put(UNIT + 0x210, 8, ACTOR);
            h.put(MOVER + 0x18, 8, MOVER_KIND);
            // 0x996ac0: a mover object when its calls show (0xc65e10 at 0x996b36, 0xb17a60 at 0x996b94); state
            // 0xa skips 0xc65e10
            if h.has(0x996b36) || h.has(0x996b94) || h.has(0xb80c8a) {
                h.put(UNIT + 0x1d0, 8, MOVER);
            }
            // the link (0x201c400 or the mover's step show it), +0x3d bit 6 skips the link check
            if h.has(0xb80c1f) || h.has(0xb80c8a) {
                h.put(UNIT + 0x1d8, 8, LINK);
            }
            if !h.has(0xb80c1f) {
                h.put(UNIT + 0x3d, 1, 0x40);
            }
            // the state: 0xa (0x996b94 without 0xc65e10), 9 (0x201c340), 1 (the mover's step), else 0
            let state = if h.has(0x996b94) && !h.has(0x996b36) {
                0xa
            } else if h.has(0xb815d0) {
                9
            } else if h.has(0xb80c8a) || h.has(0x996b36) {
                1
            } else {
                0
            };
            h.put(UNIT + 0xa3, 1, state);
            // 0x996b5d: the tail jump [vt+0x48] when no step 0xb80b60 shows after 0xc65e10
            if h.has(0x996b36) && !h.has(0xb80b78) {
                h.put(UNIT + 0x39, 1, 2);
            }
            h
        }
    }

    impl MoveStepHost for Moves {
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
        fn virtual_call(&mut self, ret: u32, _: u64, offset: u32, _: &[u64]) -> u64 {
            self.r.virtual_call(ret);
            // +0x110: ready when the step 0xb17a60 follows; +0x120: the state
            match offset {
                0x110 => self.next().is_some_and(|c| c.0 == 0x996b94) as u64,
                0x120 => 1,
                _ => 0,
            }
        }
        fn virtual_jump(&mut self, _: u64, _: u32) {}
        fn fb80b60(&mut self, ret: u32, unit: u64) {
            if self.r.next_is(ret) {
                self.r.call(ret, 0xb80b60);
            } else {
                move_step(self, unit);
            }
        }
        fn fb898f0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb898f0);
        }
        fn f201c400(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x201c400);
            self.put(out, 8, 0);
            out
        }
        fn fb884e0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb884e0);
        }
        fn f30c740(&mut self, ret: u32, v: u64) -> u32 {
            self.r.call(ret, 0x30c740);
            let mut p = [self.get(v, 4) as i32, self.get(v + 4, 4) as i32];
            let len = crate::engine_math::normalize(&mut p);
            self.put(v, 4, p[0] as u32 as u64);
            self.put(v + 4, 4, p[1] as u32 as u64);
            len
        }
        fn fb7df50(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb7df50);
            // the push pass shows only when the step went on (0x9961b0 or a point read follow)
            self.next().is_some_and(|c| (0xb80ddd..=0xb81545).contains(&c.0))
        }
        fn f9961b0(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0x9961b0);
            0
        }
        fn fpoint(&mut self, ret: u32, target: u32, _: u64, _: u64) {
            self.r.call(ret, target);
        }
        fn f828f80(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x828f80);
            0x20_0000
        }
        fn f9a8450(&mut self, ret: u32, _: u64, _: u64, _: u32) {
            self.r.call(ret, 0x9a8450);
        }
        fn f9a8d40(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9a8d40);
        }
        fn f9a9bd0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9a9bd0);
        }
        fn f9a87f0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9a87f0);
        }
        fn f9a9170(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x9a9170);
            false
        }
        fn f9a9e20(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x9a9e20);
            0
        }
        fn f63f2d0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x63f2d0);
            0
        }
        fn f30d980(&mut self, ret: u32, _: u32) -> i32 {
            self.r.call(ret, 0x30d980);
            0
        }
        fn f992e60(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x992e60);
            0
        }
        fn f98acf0(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u32) -> bool {
            self.r.call(ret, 0x98acf0);
            false
        }
        fn f201c340(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x201c340);
            // 1: the ground mover's calls follow; 2: 0xb849c0
            match self.next() {
                Some((site, _)) if GROUND_MOVER.contains(&site) => 1,
                Some((0xb815e2, _)) => 2,
                _ => 0,
            }
        }
        /// `0xb816f0` runs inside this page and is modelled (not call by call) in `engine_mover.rs`: its own calls
        /// (sites in [`GROUND_MOVER`]) are taken from the trace.
        fn fb816f0(&mut self, _: u32, _: u64) {
            while let Some((site, target)) = self.next().filter(|c| GROUND_MOVER.contains(&c.0)) {
                self.r.call(site, target);
            }
        }
        fn fb849c0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb849c0);
        }
        fn fb17a60(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0xb17a60);
            out
        }
        fn f980420(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x980420);
            0
        }
    }

    pub(crate) fn check_unit_move_pass(run: &Run) {
        let mut h = Moves::new(run);
        unit_move_pass(&mut h, UNIT);
        h.r.check();
    }

    pub(crate) fn check_move_step(run: &Run) {
        // every entry of 0xb80b60 calls 0xb898f0 (another page) first; the caller-less frames without it pair the
        // return of 0xb86b70 into 0xa84f50 (site 0xa84f76, under 0xb816f0's call 0xb8199b) with this open frame
        if run.call_list().first() != Some(&(0xb80b78, 0xb898f0)) {
            assert_eq!(run.caller, 0, "a called 0xb80b60 without 0xb898f0");
            return;
        }
        let mut h = Moves::new(run);
        move_step(&mut h, UNIT);
        h.r.check();
    }

    #[test]
    fn move_steps_in_the_trace_format() {
        for line in [
            "call 1 0 996ac0 999c49 996ae1:b80b60 996af2:b17a60 0:1abe680 1abe694:980420\n",
            "call 1 0 996ac0 999c49 996b94:b17a60 996bcb:c6ced0 996bf1:b80b60 0:1abe680 1abe694:980420\n",
            "call 1 0 996ac0 999c49 996b36:c65e10\n",
            "call 1 0 996ac0 999c49 996b36:c65e10 0:b80b60 b80b78:b898f0 b80c8a:c68570\n",
        ] {
            check_unit_move_pass(&parse(line, None)[0]);
        }
        for line in [
            "call 1 0 b80b60 996ae1 b80b78:b898f0\n",
            "call 1 0 b80b60 996ae1 b80b78:b898f0 b80c1f:201c400 b80d7c:b7df50\n",
            "call 1 0 b80b60 996ae1 b80b78:b898f0 b80c1f:201c400 b815d0:201c340 0:b816f0 b8199b:a84f50 \
             b819cb:b83810 b833cf:9805f0 b81ed2:b88fb0\n",
            "call 1 0 b80b60 996bf1 b80b78:b898f0 b80c8a:c68570\n",
            "call 1 1 b80b60 0 b815d0:a84f76\n",
        ] {
            check_move_step(&parse(line, None)[0]);
        }
    }

    /// One found unit of the push pass on made-up values: own point (0x1000, 0), the other unit's at the origin
    /// (table index past 15: no point read, the zeroed point stays), radii 0x1000 each, step 0x20: the new
    /// velocity points away from the other unit, `(0x20, 0)`, and state 1 (< 4) stores it.
    #[test]
    fn push_from_moves_away_from_a_close_unit() {
        let mut h = Moves::new(&parse("call 1 0 b80b60 0 b80b78:b898f0
", None)[0]);
        let other = 0x30_0000u64;
        let kind = 0x31_0000u64;
        h.put(UNIT + 0xa3, 1, 1);
        h.put(UNIT + 0x18, 8, kind);
        h.put(other + 0x18, 8, kind);
        h.put(kind + 0x70, 8, DATA);
        h.put(kind + 0x5d8, 4, 0x1000);
        h.put(REC + 0x48, 4, 1);
        h.put(POINT_INDEX as u64, 4, 0x10);
        let own = 0x40_0000u64;
        h.put(own, 4, 0x1000);
        let places = Places { own, target: own + 0x20, vector: own + 0x40 };
        assert!(push_from(&mut h, UNIT, other, places, 0, 1, 0x100, 0x20));
        assert_eq!((h.get(own + 0x40, 4) as i32, h.get(own + 0x44, 4) as i32), (0x20, 0));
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
