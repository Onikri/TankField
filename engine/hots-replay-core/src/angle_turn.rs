//! The angle turn of a unit's turning objects (Base98785): `0xb76f60(holder, unit)` ([`turn_pass`]), called by the
//! unit pass (`0x999fc8`); per object `0xc227d0(obj)` ([`turn_step`]), which takes the wanted angle from
//! `0xc21cc0(obj, &out)` ([`turn_target`]; there the timer `0x978e70` of [`crate::unit_timer`] draws RNG stream 12)
//! or from a point (`0x63e130` and the arctangent `0x30d620`), clamps it to the record's arc and turns `+0x40` toward
//! it by at most the step's rate.
//!
//! Angles are 15-bit: `norm(x) = ((x - 1) << 17 >> 17) + 1` (`-0x3fff..=0x4000`), as the code computes them.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xb76f60..0xb77014`, `0xc227d0..0xc22b3f` with its jump
//! table at image `0xc22b40`, `0xc21cc0..0xc21fbc`).

/// `0x2f3d450`: the clock used when the unit's `+0x3b & 0x20` (else the unit's `+0x294`).
pub const GLOBAL_CLOCK: u32 = 0x2f3d450;
/// `0x3366118`: the index of the point function `0xc227d0` calls (jump table at image `0xc22b40`, 16 entries).
pub const POINT_INDEX: u32 = 0x3366118;
/// The 16 point functions of the jump table (`target`, the call's return address).
pub const POINT_CALLS: [(u32, u32); 16] = [
    (0x3156a0, 0xc228af),
    (0x315750, 0xc228bd),
    (0x315800, 0xc228cb),
    (0x3158b0, 0xc228d9),
    (0x315960, 0xc228e7),
    (0x315a10, 0xc228f2),
    (0x315ac0, 0xc228fd),
    (0x315b70, 0xc22908),
    (0x315c20, 0xc22913),
    (0x315cd0, 0xc2291e),
    (0x315d80, 0xc22929),
    (0x315e20, 0xc22934),
    (0x315ed0, 0xc2293f),
    (0x315f80, 0xc2294a),
    (0x316030, 0xc22955),
    (0x3160e0, 0xc22960),
];
/// The RNG stream of the side pick (`0xb61e60(0xc)`).
pub const SIDE_STREAM: u32 = 0xc;

/// `((x - 1) << 17 >> 17) + 1`: the 15-bit angle.
pub fn norm(x: u32) -> u32 {
    ((((x.wrapping_sub(1)) << 17) as i32 >> 17) as u32).wrapping_add(1)
}

/// `rate * dt >> 12`, at least 1 for a positive rate and at most -1 for a negative one.
fn step(rate: i32, dt: u32) -> u32 {
    let s = ((rate as i64 * dt as i32 as i64) >> 12) as i32;
    if rate > 0 {
        s.max(1) as u32
    } else if rate < 0 {
        s.min(-1) as u32
    } else {
        s as u32
    }
}

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait TurnHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x980420()`: the game loop.
    fn f980420(&mut self, ret: u32) -> u32;
    /// `0xc227d0(obj)`: [`turn_step`].
    fn fc227d0(&mut self, _ret: u32, obj: u64)
    where
        Self: Sized,
    {
        turn_step(self, obj);
    }
    /// `0xc21cc0(obj, &out)`: [`turn_target`]; the address of the result.
    fn fc21cc0(&mut self, _ret: u32, obj: u64, out: u64) -> u64
    where
        Self: Sized,
    {
        turn_target(self, obj, out)
    }
    /// `0x63f2d0(at)`: the unit of a target (0 = none).
    fn f63f2d0(&mut self, ret: u32, at: u64) -> u64;
    /// One of [`POINT_CALLS`] `(out, unit + 0x60)`: a point.
    fn fpoint(&mut self, ret: u32, target: u32, out: u64, at: u64);
    /// `0x63e130(target, &out)`: the target's point; the address of the result.
    fn f63e130(&mut self, ret: u32, at: u64, out: u64) -> u64;
    /// `0x30d620(x, y)`: the arctangent ([`crate::engine_math`]).
    fn f30d620(&mut self, ret: u32, x: u32, y: u32) -> u32;
    /// `0xc22b80(obj)`: called when the turn has reached its angle.
    fn fc22b80(&mut self, ret: u32, obj: u64);
    /// `0xb17a60(clock, &out)`: the step's time; the address of the result.
    fn fb17a60(&mut self, ret: u32, clock: u64, out: u64) -> u64;
    /// `0xc21bd0(obj, &out, &vector)`: the angle of a vector.
    fn fc21bd0(&mut self, ret: u32, obj: u64, out: u64, vector: u64);
    /// `0xc22d60(obj, &out, angle, step)`.
    fn fc22d60(&mut self, ret: u32, obj: u64, out: u64, angle: u32, step: u32);
    /// `0x9bad60(unit)`: a record of the unit.
    fn f9bad60(&mut self, ret: u32, unit: u64) -> u64;
    /// `0x978e70(config, clock, &timer, &out)` ([`crate::unit_timer::timer_pick`]).
    fn f978e70(&mut self, ret: u32, config: u64, clock: u64, timer: u64, out: u64) -> bool;
    /// `0xb61e60(stream)`, `0x1f1cf40(stream)` ([`crate::random`]).
    fn fb61e60(&mut self, ret: u32, stream: u32) -> u64;
    fn f1f1cf40(&mut self, ret: u32, stream: u64) -> u32;
    /// `0x2026eb0(obj, out)`, `0x1b7a310(out, at)`, `0x9b44b0(unit, at)`, `0x1b7b740(at)`.
    fn f2026eb0(&mut self, ret: u32, obj: u64, out: u64) -> u64;
    fn f1b7a310(&mut self, ret: u32, out: u64, at: u64) -> u64;
    fn f9b44b0(&mut self, ret: u32, unit: u64, at: u64);
    fn f1b7b740(&mut self, ret: u32, at: u64);
}

/// `0xb76f60(holder, unit)`: no list (`[holder]` = 0) or none in it, nothing. With the unit's `+0x30` bit 45, only the
/// objects whose record has `+0xc4`. Each object of the list (`[list + 0x10]`, `[list]` of them) with `+0x48 & 2`
/// and `+0x10` not after the game loop (`0x980420`): [`turn_step`].
pub fn turn_pass<H: TurnHost>(h: &mut H, holder: u64, unit: u64) {
    let list = h.read_u64(holder);
    if list == 0 {
        return;
    }
    let n = h.read_u32(list);
    let only = (h.read_u64(unit + 0x30) >> 0x2d) & 1 != 0;
    for i in 0..n as u64 {
        let list = h.read_u64(holder);
        let items = h.read_u64(list + 0x10);
        let obj = h.read_u64(items + i * 8);
        if only {
            let record = h.read_u64(obj) & !0x1f;
            if h.read_u8(record + 0xc4) == 0 {
                continue;
            }
        }
        if h.read_u8(obj + 0x48) & 2 == 0 {
            continue;
        }
        let at = h.read_u32(obj + 0x10);
        let lp = h.f980420(0xb76fde);
        if at <= lp {
            h.fc227d0(0xb76fea, obj);
        }
    }
}

/// `0xc227d0(obj)`: nothing when `+0x49` > 0 or `+0x48 & 0x20`. The wanted angle: without a target (`+0x38 & 0x30`
/// clear) [`turn_target`]; with `+0x48 & 0x40` the target's unit's `+0x7c` (`0x63f2d0`, target `+0x20` bits 6 and 5)
/// else [`turn_target`]; with `+0x48 & 4` the arctangent of the target's point (`0x63e130`) from the unit's point (one
/// of [`POINT_CALLS`] by `[0x3366118]`); none of these, nothing. A unit-relative angle (record `+0xc5`, `+0xc6` with
/// `+0x48 & 4`) has the unit's `+0x7c` taken off; `+0x4c = 0` except for the first. A record arc (`+0x9c` below
/// `0x8000`) clamps it around `+0x98` (plus the unit's `+0x7c` with `+0xc5`). `+0x40` turns toward it by the step's
/// rate (record `+0xa0`, [`step`]), half a turn's way when the arc's sides differ; reaching `+0x44` clears `+0x48`
/// bit 3; reaching the angle calls `0xc22b80`.
pub fn turn_step<H: TurnHost>(h: &mut H, obj: u64) {
    if h.read_u8(obj + 0x49) as i8 > 0 {
        return;
    }
    let flags = h.read_u8(obj + 0x48);
    if flags & 0x20 != 0 {
        return;
    }
    let target = if h.read_u8(obj + 0x38) & 0x30 != 0 { obj + 0x18 } else { 0 };
    let tmp = h.local(8);
    // 0: the angle as it is, 1: with +0x4c cleared, 2: relative to the unit's angle first
    let (mut angle, from) = if target == 0 {
        let at = h.fc21cc0(0xc2281d, obj, tmp);
        (h.read_u32(at), 0)
    } else if flags & 0x40 != 0 {
        let bits = h.read_u16(target + 0x20) as u8;
        let unit = if (bits >> 6) & 1 != 0 { h.f63f2d0(0xc2283e, target) } else { 0 };
        let bits = if (bits >> 6) & 1 != 0 { h.read_u16(target + 0x20) as u8 } else { bits };
        if (bits >> 5) & 1 != 0 && unit != 0 {
            (h.read_u32(unit + 0x7c), 2)
        } else {
            let at = h.fc21cc0(0xc22868, obj, tmp);
            (h.read_u32(at), 1)
        }
    } else {
        if flags & 4 == 0 {
            return;
        }
        let unit = h.read_u64(obj + 8);
        h.write_u64(tmp, 0);
        let index = h.global(POINT_INDEX);
        let index = h.read_u32(index);
        if let Some(&(f, ret)) = POINT_CALLS.get(index as usize) {
            h.fpoint(ret, f, tmp, unit + 0x60);
        }
        let point = h.local(8);
        let at = h.f63e130(0xc2296c, target, point);
        let y = h.read_u32(at + 4).wrapping_sub(h.read_u32(tmp + 4)).wrapping_neg();
        let x = h.read_u32(at).wrapping_sub(h.read_u32(tmp));
        (h.f30d620(0xc2297e, x, y), 2)
    };
    if from == 2 {
        let record = h.read_u64(obj) & !0x1f;
        let relative = h.read_u8(record + 0xc5) == 0
            && (h.read_u8(record + 0xc6) == 0 || h.read_u8(obj + 0x48) & 4 == 0);
        if relative {
            let unit = h.read_u64(obj + 8);
            angle = norm(angle.wrapping_sub(h.read_u32(unit + 0x7c)));
        }
    }
    if from != 0 {
        h.write_u32(obj + 0x4c, 0);
    }
    let record = h.read_u64(obj) & !0x1f;
    let arc = h.read_u32(record + 0x9c) as i32;
    let center = if h.read_u8(record + 0xc5) != 0 {
        let unit = h.read_u64(obj + 8);
        h.read_u32(unit + 0x7c).wrapping_add(h.read_u32(record + 0x98))
    } else {
        h.read_u32(record + 0x98)
    };
    if arc < 0x8000 {
        let half = arc / 2;
        let low = center.wrapping_sub(half as u32);
        let high = (half as u32).wrapping_add(center);
        if (angle as i32) < low as i32 {
            angle = low;
        } else if (high as i32) < angle as i32 {
            angle = high;
        }
    }
    let current = h.read_u32(obj + 0x40);
    let mut delta = norm(angle.wrapping_sub(current));
    if delta == 0 {
        h.fc22b80(0xc22b2d, obj);
        return;
    }
    if arc < 0x8000 {
        let side = |x: u32| if ((x.wrapping_sub(1)) << 17) as i32 >> 31 != 0 { -1i32 } else { 1 };
        let from_side = side(current.wrapping_sub(center));
        let dir = if delta as i32 > 0 { 1i32 } else { -1 };
        let to_side = side(angle.wrapping_sub(center));
        if from_side != to_side && dir == from_side {
            delta = (((!((dir.wrapping_neg() as u32) << 31)) as i32 >> 0x11) as u32).wrapping_add(1);
        }
    }
    let unit = h.read_u64(obj + 8);
    let rate = h.read_u32(record + 0xa0) as i32;
    let clock = if h.read_u8(unit + 0x3b) & 0x20 != 0 { h.global(GLOBAL_CLOCK) } else { unit + 0x294 };
    let at = h.fb17a60(0xc22aa8, clock, tmp);
    let dt = h.read_u32(at);
    let s = step(rate, dt);
    let turn = if (delta as i32) < (s as i32).wrapping_neg() {
        s.wrapping_neg()
    } else if (s as i32) < delta as i32 {
        s
    } else {
        delta
    };
    let now = norm(h.read_u32(obj + 0x40).wrapping_add(turn));
    h.write_u32(obj + 0x40, now);
    let flags = h.read_u8(obj + 0x48);
    if flags & 8 != 0 && h.read_u32(obj + 0x44) == now {
        h.write_u8(obj + 0x48, flags & 0xf7);
    }
    if norm(angle.wrapping_sub(now)) == 0 {
        h.fc22b80(0xc22b2d, obj);
    }
}

/// `0xc21cc0(obj, &out)`: the wanted angle; `&out`. The step `s` = [`step`] of the record's `+0xa4` (else `+0xa0`).
/// By the record's `+0x94` (0 with `+0x48 & 1`): 2 → `+0x40 + s`; 4 → the unit's `+0x74` vector, 5 → its opposite,
/// each when not zero: `0xc21bd0`; 1 (the unit's `+0xa3` at least 9) and 0 → `0xc22d60` toward the record's `+0x98`
/// (plus the unit's `+0x7c` with `+0xc5`) when `+0x40` is not there. Otherwise: with the unit's `+0x5b` above 0, no
/// `+0x14f & 2` and `0x9bad60`'s `+0x40` bit 9, the timer `0x978e70(record + 0xa8, clock, obj + 0x4c)`: pick 3 → a
/// side by RNG stream 12, `+0x44 = norm(+0x40 ± record +0xbc)`, `+0x48 |= 8`; pick 0 → `0x2026eb0` handed to
/// `0x9b44b0`. Then `+0x48 & 8` → `0xc22d60` toward `+0x44` by the record's `+0xc0`; else `+0x40`.
pub fn turn_target<H: TurnHost>(h: &mut H, obj: u64, out: u64) -> u64 {
    let record = h.read_u64(obj) & !0x1f;
    let mut rate = h.read_u32(record + 0xa4);
    if rate == 0 {
        rate = h.read_u32(record + 0xa0);
    }
    let unit = h.read_u64(obj + 8);
    let global = h.global(GLOBAL_CLOCK);
    let clock = if h.read_u8(unit + 0x3b) & 0x20 != 0 { global } else { unit + 0x294 };
    let tmp = h.local(8);
    let at = h.fb17a60(0xc21d12, clock, tmp);
    let dt = h.read_u32(at);
    let s = step(rate as i32, dt);
    let record = h.read_u64(obj) & !0x1f;
    let kind = if h.read_u8(obj + 0x48) & 1 != 0 { 0 } else { h.read_u32(record + 0x94) };
    let toward = match kind {
        0 => true,
        1 => {
            let unit = h.read_u64(obj + 8);
            h.read_u8(unit + 0xa3) >= 9
        }
        2 => {
            let v = norm(h.read_u32(obj + 0x40).wrapping_add(s));
            h.write_u32(out, v);
            return out;
        }
        4 | 5 => {
            let unit = h.read_u64(obj + 8);
            let v = h.read_u64(unit + 0x74);
            let (mut x, mut y) = (v as u32, (v >> 32) as u32);
            if kind == 5 {
                x = x.wrapping_neg();
                y = y.wrapping_neg();
            }
            h.write_u64(tmp, x as u64 | (y as u64) << 32);
            let sq = |a: u32| ((a as i32 as i64 * a as i32 as i64) >> 12) as u32;
            if sq(y).wrapping_add(sq(x)) != 0 {
                h.fc21bd0(0xc21e19, obj, out, tmp);
                return out;
            }
            false
        }
        _ => false,
    };
    if toward {
        let wide = h.read_u8(record + 0xc5);
        let base = h.read_u32(record + 0x98);
        let wanted = if wide != 0 {
            let unit = h.read_u64(obj + 8);
            h.read_u32(unit + 0x7c).wrapping_add(base)
        } else {
            base
        };
        if h.read_u32(obj + 0x40) != wanted {
            let angle = if wide != 0 {
                let unit = h.read_u64(obj + 8);
                base.wrapping_add(h.read_u32(unit + 0x7c))
            } else {
                base
            };
            h.fc22d60(0xc21e8b, obj, out, angle, s);
            return out;
        }
    }
    let unit = h.read_u64(obj + 8);
    if h.read_u8(unit + 0x5b) as i8 > 0 && h.read_u8(unit + 0x14f) & 2 == 0 {
        let r = h.f9bad60(0xc21eb8, unit);
        if (h.read_u32(r + 0x40) >> 9) & 1 != 0 {
            let unit = h.read_u64(obj + 8);
            let record = h.read_u64(obj) & !0x1f;
            let clock = if h.read_u8(unit + 0x3b) & 0x20 != 0 { global } else { unit + 0x294 };
            let pick = h.local(4);
            if h.f978e70(0xc21efa, record + 0xa8, clock, obj + 0x4c, pick) {
                match h.read_u32(pick) {
                    0 => {
                        let a = h.local(0x50);
                        let v = h.f2026eb0(0xc21f5a, obj, a);
                        let b = h.local(0x70);
                        let v = h.f1b7a310(0xc21f67, b, v);
                        let unit = h.read_u64(obj + 8);
                        h.f9b44b0(0xc21f73, unit, v);
                        h.f1b7b740(0xc21f7d, b);
                    }
                    3 => {
                        let side = h.read_u32(record + 0xbc);
                        let stream = h.fb61e60(0xc21f1c, SIDE_STREAM);
                        let r = h.f1f1cf40(0xc21f24, stream);
                        let sign = ((r & 1) * 2).wrapping_sub(1);
                        let v = norm(sign.wrapping_mul(side).wrapping_add(h.read_u32(obj + 0x40)));
                        h.write_u32(obj + 0x44, v);
                        let f = h.read_u8(obj + 0x48);
                        h.write_u8(obj + 0x48, f | 8);
                    }
                    _ => {}
                }
            }
            if h.read_u8(obj + 0x48) & 8 != 0 {
                let rate = h.read_u32(record + 0xc0);
                let angle = h.read_u32(obj + 0x44);
                h.fc22d60(0xc21f99, obj, out, angle, rate);
                return out;
            }
        }
    }
    let v = h.read_u32(obj + 0x40);
    h.write_u32(out, v);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};

    const HOLDER: u64 = 0x1000;
    const LIST: u64 = 0x2000;
    const ITEMS: u64 = 0x3000;
    const UNIT: u64 = 0x4000;
    const RECORD: u64 = 0x5000;
    /// The objects: one per `0x1000` from here.
    const OBJ: u64 = 0x10_0000;

    /// The recorder: the callees ported here run in place only for the function being checked (`func`); the others
    /// are recorded. `0xc22b80` and `0xc21bd0` share their callers' pages: the trace has no calls of theirs.
    struct Turns {
        r: Recorder,
        func: u32,
        locals: u64,
    }

    impl Turns {
        fn next(&self) -> Option<(u32, u32)> {
            self.r.traced.get(self.r.calls.len()).copied()
        }
    }

    impl TurnHost for Turns {
        fn read_u8(&mut self, at: u64) -> u8 {
            match at {
                a if a >= OBJ && a & 0xfff == 0x48 => {
                    // b76f60 wants bit 1; c21cc0's bit 3 when its last 0xc22d60 follows
                    if self.func == 0xb76f60 {
                        2
                    } else if self.next() == Some((0xc21f99, 0xc22d60)) {
                        8
                    } else {
                        0
                    }
                }
                a if a == UNIT + 0x5b => 1,
                _ => 0,
            }
        }
        fn read_u16(&mut self, _: u64) -> u16 {
            0
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            match at {
                // as many objects as the game loop is asked
                LIST => self.r.traced.iter().filter(|c| c.1 == 0x980420).count() as u32,
                // the time: not after the loop when c227d0 follows the loop's call
                a if a >= OBJ && a & 0xfff == 0x10 => {
                    let i = self.r.calls.len();
                    !self.r.traced.get(i + 1).is_some_and(|c| c.1 == 0xc227d0) as u32
                }
                // c227d0: no arc
                a if a == RECORD + 0x9c => 0x8000,
                // c21cc0: none of the kinds with calls of their own
                a if a == RECORD + 0x94 => 3,
                // 0x9bad60's +0x40: bit 9
                a if a == RECORD + 0x40 => 0x200,
                _ => 0,
            }
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match at {
                HOLDER => LIST,
                a if a == LIST + 0x10 => ITEMS,
                a if (ITEMS..ITEMS + 0x1000).contains(&a) => OBJ + (a - ITEMS) / 8 * 0x1000,
                a if a >= OBJ && a & 0xfff == 0 => RECORD,
                a if a >= OBJ && a & 0xfff == 8 => UNIT,
                _ => 0,
            }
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
        fn f980420(&mut self, ret: u32) -> u32 {
            self.r.call(ret, 0x980420);
            0
        }
        fn fc227d0(&mut self, ret: u32, obj: u64) {
            if self.func == 0xc227d0 {
                turn_step(self, obj);
            } else {
                self.r.call(ret, 0xc227d0);
            }
        }
        fn fc21cc0(&mut self, ret: u32, obj: u64, out: u64) -> u64 {
            if self.func == 0xc21cc0 {
                turn_target(self, obj, out)
            } else {
                self.r.call(ret, 0xc21cc0);
                out
            }
        }
        fn f63f2d0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x63f2d0);
            0
        }
        fn fpoint(&mut self, ret: u32, target: u32, _: u64, _: u64) {
            self.r.call(ret, target);
        }
        fn f63e130(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63e130);
            out
        }
        fn f30d620(&mut self, ret: u32, _: u32, _: u32) -> u32 {
            self.r.call(ret, 0x30d620);
            0
        }
        fn fc22b80(&mut self, _: u32, _: u64) {}
        fn fb17a60(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0xb17a60);
            out
        }
        fn fc21bd0(&mut self, _: u32, _: u64, _: u64, _: u64) {}
        fn fc22d60(&mut self, ret: u32, _: u64, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0xc22d60);
        }
        fn f9bad60(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x9bad60);
            RECORD
        }
        fn f978e70(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64) -> bool {
            self.r.call(ret, 0x978e70);
            // pick 0 when its calls follow (the pick reads 0)
            self.next().is_some_and(|c| c.1 == 0x2026eb0)
        }
        fn fb61e60(&mut self, ret: u32, _: u32) -> u64 {
            self.r.call(ret, 0xb61e60);
            0
        }
        fn f1f1cf40(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x1f1cf40);
            0
        }
        fn f2026eb0(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x2026eb0);
            out
        }
        fn f1b7a310(&mut self, ret: u32, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0x1b7a310);
            out
        }
        fn f9b44b0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9b44b0);
        }
        fn f1b7b740(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1b7b740);
        }
    }

    fn check(run: &Run, func: u32) {
        let mut h = Turns { r: Recorder::new(run), func, locals: 0x1000_0000 };
        match func {
            0xb76f60 => turn_pass(&mut h, HOLDER, UNIT),
            0xc227d0 => turn_step(&mut h, OBJ),
            _ => {
                turn_target(&mut h, OBJ, 0x7000);
            }
        }
        h.r.check();
    }

    pub(crate) fn check_turn_pass(run: &Run) {
        check(run, 0xb76f60);
    }
    pub(crate) fn check_turn_step(run: &Run) {
        check(run, 0xc227d0);
    }
    pub(crate) fn check_turn_target(run: &Run) {
        check(run, 0xc21cc0);
    }

    #[test]
    fn angles() {
        assert_eq!(norm(0x4000), 0x4000);
        assert_eq!(norm(0x4001), (-0x3fffi32) as u32);
        assert_eq!(norm(0), 0);
        assert_eq!(step(0x100, 0x10), 1);
        assert_eq!(step(-0x100, 0x10), (-1i32) as u32);
        assert_eq!(step(0x1000, 0x20), 0x20);
    }

    #[test]
    fn turns_in_the_trace_format() {
        check_turn_pass(&parse("call 1 0 b76f60 999fc8 b76fde:980420 b76fea:c227d0 b76fde:980420\n", None)[0]);
        check_turn_step(&parse("call 1 0 c227d0 b76fea c2281d:c21cc0\n", None)[0]);
        check_turn_target(&parse(
            "call 1 0 c21cc0 c2281d c21d12:b17a60 c21eb8:9bad60 c21efa:978e70 c21f99:c22d60\n",
            None,
        )[0]);
        check_turn_target(&parse(
            "call 1 0 c21cc0 c2281d c21d12:b17a60 c21eb8:9bad60 c21efa:978e70 c21f5a:2026eb0 c21f67:1b7a310 \
             c21f73:9b44b0 c21f7d:1b7b740 c21f99:c22d60\n",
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
