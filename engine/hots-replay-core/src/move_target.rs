//! A unit's move target (Base98785): `0xb7ff30(unit, target, a, b, c, flags)` ([`unit_target`]) takes the target
//! (with a mover object `+0x1d0`, its virtual `+0x60`, `0xc67fe0` = [`mover_target`]; otherwise the unit's own target
//! points `+0xd0`, `+0xd8`, `+0xe0`, `+0xe8`). [`mover_target`] keeps the mover's target, its points and height and
//! runs [`mover_step`] (`0xc675f0`), whose arc kind plans the arc ([`arc_plan`], `0xc6f2a0`); the arc's height is drawn
//! by [`random_range`] (`0xc8c2e0`, RNG stream 10).
//!
//! Point functions are picked by `[0x3366118]` from 16-entry tables (the code's jump tables), as in
//! [`crate::angle_turn::POINT_CALLS`].
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xb7ff30..0xb805ba` with its tables at image `0xb805bc`,
//! `0xb805fc`, `0xb8063c`, `0xb8067c`; `0xc67fe0..0xc6856b`, `0xc675f0..0xc67911`, `0xc6f2a0..0xc6f602`,
//! `0xc8c2e0..0xc8c325`).

/// `0x3366118`: the index of the point functions.
pub const POINT_INDEX: u32 = 0x3366118;
/// The point set functions (`(dst, &point)`), in table order.
pub const POINT_SET: [u32; 16] = [
    0x3185b0, 0x318610, 0x318680, 0x3186f0, 0x318760, 0x3187d0, 0x318850, 0x3188c0, 0x318930, 0x3189a0, 0x318a10,
    0x318a70, 0x318ae0, 0x318b50, 0x318bc0, 0x318c40,
];
/// The point get functions (`(&out, at)`), in table order.
pub const POINT_GET: [u32; 16] = [
    0x3156a0, 0x315750, 0x315800, 0x3158b0, 0x315960, 0x315a10, 0x315ac0, 0x315b70, 0x315c20, 0x315cd0, 0x315d80,
    0x315e20, 0x315ed0, 0x315f80, 0x316030, 0x3160e0,
];
/// The return addresses of [`unit_target`]'s four table calls, per index (tables at `0xb805bc`, `0xb805fc`,
/// `0xb8063c`, `0xb8067c`).
pub const TARGET_RETS: [[u32; 16]; 4] = [
    [
        0xb8008b, 0xb8009c, 0xb800ad, 0xb800be, 0xb800cf, 0xb800e0, 0xb800f1, 0xb800ff, 0xb8010d, 0xb8011b, 0xb80129,
        0xb80137, 0xb80145, 0xb80153, 0xb80161, 0xb8016f,
    ],
    [
        0xb8019f, 0xb801ad, 0xb801bb, 0xb801c9, 0xb801d7, 0xb801e2, 0xb801ed, 0xb801f8, 0xb80203, 0xb8020e, 0xb80219,
        0xb80224, 0xb8022f, 0xb8023a, 0xb80245, 0xb80250,
    ],
    [
        0xb802bb, 0xb802cc, 0xb802dd, 0xb802ee, 0xb802ff, 0xb80310, 0xb80321, 0xb8032f, 0xb8033d, 0xb8034b, 0xb80359,
        0xb80367, 0xb80375, 0xb80383, 0xb80391, 0xb8039f,
    ],
    [
        0xb804b8, 0xb804c6, 0xb804d4, 0xb804e2, 0xb804f0, 0xb804fb, 0xb80506, 0xb80511, 0xb8051c, 0xb80527, 0xb80532,
        0xb8053d, 0xb80548, 0xb80553, 0xb8055e, 0xb80569,
    ],
];
/// `0x32c1c90`: the 4096-word table of the point hash ([`point_hash`]).
pub const HASH_TABLE: u32 = 0x32c1c90;
/// `0x34f0590` (a pointer, used when not 0) and `0x34f05a0`: the ground of the height (`0x7e46b0`).
pub const GROUND_AT: u32 = 0x34f0590;
pub const GROUND: u32 = 0x34f05a0;
/// [`mover_target`]'s images: the empty name `0x2f2f7d0`, `0x2f967a0`, `0x3b6e350`, the text `0x26f1460` (`0x1c`
/// bytes).
pub const NO_NAME: u32 = 0x2f2f7d0;
pub const NAME_KIND: u32 = 0x2f967a0;
pub const NAME_ARG: u32 = 0x3b6e350;
pub const NAME_TEXT: u32 = 0x26f1460;
/// [`mover_step`]'s images: `0x2f2ffe8` (a point, `+8` at `0x2f2fff0`).
pub const UP: u32 = 0x2f2ffe8;
/// The arc height's RNG stream (`0xc8c2e0(.., 0xa)`).
pub const ARC_STREAM: u32 = 0xa;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait MoveHost {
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
    /// A virtual call `[[object] + offset](object, args..)`.
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64;
    /// A table point function `target(a, b)` (one of [`POINT_SET`], [`POINT_GET`]).
    fn fpoint(&mut self, ret: u32, target: u32, a: u64, b: u64);
    /// `0x6474b0(dst, src)`: the handle copy.
    fn f6474b0(&mut self, ret: u32, dst: u64, src: u64);
    /// `0x63dc00(target, &out)`, `0x63e590(target, &out)`, `0x63e130(target, &out)`: the target's points and
    /// height; the address of the result.
    fn f63dc00(&mut self, ret: u32, target: u64, out: u64) -> u64;
    fn f63e590(&mut self, ret: u32, target: u64, out: u64) -> u64;
    fn f63e130(&mut self, ret: u32, target: u64, out: u64) -> u64;
    /// `0x7e46b0(ground, &out, &point)`: the ground height.
    fn f7e46b0(&mut self, ret: u32, ground: u64, out: u64, point: u64);
    /// `0x201c400(&handle, &out)`: the catalog lookup; the address of the result.
    fn f201c400(&mut self, ret: u32, handle: u64, out: u64) -> u64;
    /// `0xc64f60(out, kind, arg, arg)`: a name check object; its address.
    fn fc64f60(&mut self, ret: u32, out: u64, kind: u64, a: u64, b: u64) -> u64;
    /// The text calls `0x280b70(s, 0x80, 1)`, `0x2819e0(s, &piece)`, `0x2f7fe0(at, &view)`, `0x280220(p, 0)`.
    fn f280b70(&mut self, ret: u32, s: u64, size: u32, n: u32);
    fn f2819e0(&mut self, ret: u32, s: u64, piece: u64);
    fn f2f7fe0(&mut self, ret: u32, at: u64, view: u64);
    fn f280220(&mut self, ret: u32, p: u64, n: u32);
    /// `0xc62bb0(obj, target)`, `0x9b3c10(at)`, `0x2f7c20(at)`: the name check's end.
    fn fc62bb0(&mut self, ret: u32, obj: u64, target: u64);
    fn f9b3c10(&mut self, ret: u32, at: u64);
    fn f2f7c20(&mut self, ret: u32, at: u64);
    /// `0x16046d0(object)`: the release at 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// `0x1a9a3c0(at)`, `0x1c3aeb0(x, 0)`, `0x1c40220(x, &point)`.
    fn f1a9a3c0(&mut self, ret: u32, at: u64) -> u64;
    fn f1c3aeb0(&mut self, ret: u32, x: u64, n: u32) -> u64;
    fn f1c40220(&mut self, ret: u32, x: u64, point: u64);
    /// `0xc675f0(mover, &out, &point)`: [`mover_step`]; the address of the result.
    fn fc675f0(&mut self, _ret: u32, mover: u64, out: u64, point: u64) -> u64
    where
        Self: Sized,
    {
        mover_step(self, mover, out, point)
    }
    /// `0x991190(unit, &point)`, `0x998810(unit, &point)`, `0x998a60(unit, &facing)`.
    fn f991190(&mut self, ret: u32, unit: u64, point: u64);
    fn f998810(&mut self, ret: u32, unit: u64, point: u64);
    fn f998a60(&mut self, ret: u32, unit: u64, at: u64);
    /// `0x30dab0(square)`: the square root ([`crate::engine_math`]).
    fn f30dab0(&mut self, ret: u32, square: u64) -> u32;
    /// `0x30cb10(&v)`, `0x30c740(&v)`: normalize a vector in place (3, 2 components).
    fn f30cb10(&mut self, ret: u32, v: u64);
    fn f30c740(&mut self, ret: u32, v: u64);
    /// `0x2e7160(&out, &a, &b, &c)`: the facing from three axes.
    fn f2e7160(&mut self, ret: u32, out: u64, a: u64, b: u64, c: u64);
    /// `0xc6fb60(mover, 0, &point)`, `0xc70070(mover, 0, &point)`, `0xc6f610(mover, 0)`, `0xc651e0(&v, &up)`.
    fn fc6fb60(&mut self, ret: u32, mover: u64, n: u32, point: u64);
    fn fc70070(&mut self, ret: u32, mover: u64, n: u32, point: u64);
    fn fc6f610(&mut self, ret: u32, mover: u64, n: u32);
    fn fc651e0(&mut self, ret: u32, v: u64, up: u64);
    /// `0xc6f2a0(mover, side)`: [`arc_plan`].
    fn fc6f2a0(&mut self, _ret: u32, mover: u64, side: u32)
    where
        Self: Sized,
    {
        arc_plan(self, mover, side)
    }
    /// `0xc8c2e0(&range, &out, stream)`: [`random_range`]; the address of the result.
    fn fc8c2e0(&mut self, _ret: u32, range: u64, out: u64, stream: u32) -> u64
    where
        Self: Sized,
    {
        random_range(self, range, out, stream)
    }
    /// `0x3101a0(a, b, c, &x1, &x2)`: the quadratic's roots; false without.
    fn f3101a0(&mut self, ret: u32, a: u32, b: u32, c: u32, x1: u64, x2: u64) -> bool;
    /// `0xc6c880(mover, &point, side)`.
    fn fc6c880(&mut self, ret: u32, mover: u64, point: u64, side: u32);
    /// `0xb61e60(stream)`, `0x1f1d4e0(&out, min, max, stream)` ([`crate::random`]): `RandomFixed`'s address.
    fn fb61e60(&mut self, ret: u32, stream: u32) -> u64;
    fn f1f1d4e0(&mut self, ret: u32, out: u64, min: u32, max: u32, stream: u64) -> u64;
    /// `0x980710(&point, k)`, `0x9805f0(&point)`: the point snapped to the grid.
    fn f980710(&mut self, ret: u32, point: u64, k: u8);
    fn f9805f0(&mut self, ret: u32, point: u64);
}

fn mul12(a: u32, b: u32) -> u32 {
    ((a as i32 as i64 * b as i32 as i64) >> 12) as u32
}

fn square(v: &[u32]) -> u64 {
    v.iter().map(|&x| (x as i32 as i64 * x as i32 as i64) as u64).fold(0u64, |a, b| a.wrapping_add(b))
}

fn copy<H: MoveHost>(h: &mut H, dst: u64, src: u64, bytes: u64) {
    for i in (0..bytes).step_by(4) {
        let v = h.read_u32(src + i);
        h.write_u32(dst + i, v);
    }
}

/// The 0x28-byte target `dst = src`: id, the handle `+8` (`0x6474b0`), `+0x20` u16, `+0x22` u8.
fn copy_target<H: MoveHost>(h: &mut H, dst: u64, src: u64, ret: u32) {
    let id = h.read_u32(src);
    h.write_u32(dst, id);
    h.f6474b0(ret, dst + 8, src + 8);
    let v = h.read_u16(src + 0x20);
    h.write_u16(dst + 0x20, v);
    let v = h.read_u8(src + 0x22);
    h.write_u8(dst + 0x22, v);
}

/// The ground of the height: `[0x34f0590]` when not 0, else `0x34f05a0`.
fn ground<H: MoveHost>(h: &mut H) -> u64 {
    let at = h.global(GROUND_AT);
    let g = h.read_u64(at);
    if g != 0 { g } else { h.global(GROUND) }
}

/// The point hash of `(x, y)` (two words): the bits interleaved by `0x55555555`, each half added a word of the
/// table `0x32c1c90`.
pub fn point_hash<H: MoveHost>(h: &mut H, x: u32, y: u32) -> (u32, u32) {
    let mix = (x ^ y) & 0x5555_5555;
    let mut hi = mix ^ y;
    let mut lo = mix ^ x;
    let i = ((hi >> 12).wrapping_add(hi)) & 0xfff;
    lo = !lo;
    hi = !hi;
    let t = h.global(HASH_TABLE);
    lo = lo.wrapping_add(h.read_u32(t + i as u64 * 4));
    let j = lo.wrapping_sub(lo >> 12) & 0xfff;
    hi = hi.wrapping_add(h.read_u32(t + j as u64 * 4));
    (lo, hi)
}

/// `0xc8c2e0(&range, &out, stream)`: `RandomFixed(min, min + span)` of the stream (`range` = {min, span}); `&out`.
pub fn random_range<H: MoveHost>(h: &mut H, range: u64, out: u64, stream: u32) -> u64 {
    let max = h.read_u32(range + 4).wrapping_add(h.read_u32(range));
    let s = h.fb61e60(0xc8c302, stream);
    let min = h.read_u32(range);
    h.f1f1d4e0(0xc8c312, out, min, max, s);
    out
}

/// `0xb7ff30(unit, target, a, b, c, flags)`: with a mover (`+0x1d0`) its virtual `+0x60(target, a, b)`. Otherwise
/// nothing (false) while the unit's `+0x4d` > 0 or `+0x3b & 0x40` and (`+0x4e` > 0, `+0x3b & 0x80` or `+0x43 & 2`);
/// else `+0x3b &= !4`, `+0x3f &= !0x10`, the flags' bits 0..2 into `+0x3a` bit 6, `+0x40` bit 6, `+0x42` bit 2, the
/// target into `+0xa8`, its point into `+0xd0`, the unit's point snapped (`0x980710`, else `0x9805f0` when it moved)
/// into `+0xd0`, the two points' hashes into `+0xd8`, `+0xe0`, `a`, `b`, `c` into `+0xfc..`, `+0xa3 = 9`, the point
/// into `+0xe8`, `+0xf4 = 0`, `+0xf0 = 1`. Each kept target raises `+0xf1` (0 wraps to 1): the result.
pub fn unit_target<H: MoveHost>(h: &mut H, unit: u64, target: u64, a: u32, b: u32, c: u32, flags: u32) -> u8 {
    let mover = h.read_u64(unit + 0x1d0);
    if mover != 0 {
        h.virtual_call(0xb7ff5c, mover, 0x60, &[target, a as u64, b as u64]);
        return raise(h, unit);
    }
    let blocked = h.read_u8(unit + 0x4d) as i8 > 0 || h.read_u8(unit + 0x3b) & 0x40 != 0;
    if blocked
        && (h.read_u8(unit + 0x4e) as i8 > 0 || h.read_u8(unit + 0x3b) & 0x80 != 0 || h.read_u8(unit + 0x43) & 2 != 0)
    {
        return 0;
    }
    let v = h.read_u8(unit + 0x3b);
    h.write_u8(unit + 0x3b, v & 0xfb);
    let v = h.read_u8(unit + 0x3f);
    h.write_u8(unit + 0x3f, v & 0xef);
    let bit = |v: u8, on: bool, b: u8| if on { v | b } else { v & !b };
    let v = h.read_u8(unit + 0x3a);
    h.write_u8(unit + 0x3a, bit(v, flags & 1 != 0, 0x40));
    let v = h.read_u8(unit + 0x40);
    h.write_u8(unit + 0x40, bit(v, (flags >> 1) & 1 != 0, 0x40));
    let v = h.read_u8(unit + 0x42);
    h.write_u8(unit + 0x42, bit(v, (flags >> 2) & 1 != 0, 4));
    if target != unit + 0xa8 {
        copy_target(h, unit + 0xa8, target, 0xb80038);
    }
    // the frame: rbp - 0x20 .. rbp + 0x38
    let rbp = h.local(0x60) + 0x20;
    let point = rbp - 0x18;
    h.f63e130(0xb80055, target, point);
    let index = h.global(POINT_INDEX);
    let index = h.read_u32(index) as usize;
    if index < 16 {
        h.fpoint(TARGET_RETS[0][index], POINT_SET[index], unit + 0xd0, point);
    }
    let here = rbp + 0x30;
    h.write_u64(here, 0);
    if index < 16 {
        h.fpoint(TARGET_RETS[1][index], POINT_GET[index], here, unit + 0x60);
    }
    let snapped = rbp - 0x10;
    let v = h.read_u64(here);
    h.write_u64(snapped, v);
    let k = h.read_u8(unit + 0x44);
    h.f980710(0xb80266, snapped, k);
    let goal = rbp - 0x20;
    let v = h.read_u64(point);
    h.write_u64(goal, v);
    if h.read_u64(snapped) == h.read_u64(here) {
        let k = h.read_u8(unit + 0x44);
        h.f980710(0xb8028c, goal, k);
    } else {
        h.f9805f0(0xb80293, goal);
    }
    if index < 16 {
        h.fpoint(TARGET_RETS[2][index], POINT_SET[index], unit + 0xd0, goal);
    }
    let (x, y) = (h.read_u32(here), h.read_u32(here + 4));
    let (lo, hi) = point_hash(h, x, y);
    h.write_u32(unit + 0xdc, hi);
    h.write_u32(unit + 0xd8, lo);
    let (x, y) = (h.read_u32(goal), h.read_u32(goal + 4));
    let (lo, hi) = point_hash(h, x, y);
    h.write_u32(unit + 0xe4, hi);
    h.write_u32(unit + 0xe0, lo);
    h.write_u32(unit + 0xfc, a);
    h.write_u32(unit + 0x100, b);
    h.write_u32(unit + 0x104, c);
    h.write_u8(unit + 0xa3, 9);
    if index < 16 {
        h.fpoint(TARGET_RETS[3][index], POINT_SET[index], unit + 0xe8, here);
    }
    h.write_u64(unit + 0xf4, 0);
    h.write_u8(unit + 0xf0, 1);
    raise(h, unit)
}

fn raise<H: MoveHost>(h: &mut H, unit: u64) -> u8 {
    let v = h.read_u8(unit + 0xf1).wrapping_add(1);
    h.write_u8(unit + 0xf1, v);
    if v != 0 {
        return v;
    }
    h.write_u8(unit + 0xf1, 1);
    1
}

/// A text `{len << 2, flags, ptr}`: its view `{ptr (inline at +8 without flags bit 1), len}` written at `view`.
fn text_view<H: MoveHost>(h: &mut H, s: u64, view: u64) {
    let ptr = if (h.read_u32(s + 4) >> 1) & 1 != 0 { h.read_u64(s + 8) } else { s + 8 };
    h.write_u64(view, ptr);
    let len = (h.read_u32(s) >> 2) as u64;
    h.write_u64(view + 8, len);
}

/// The text's end: its heap (flags bits 0 and 1) freed (`0x280220`), then `{4, 0xa, 0xbad}`.
fn text_free<H: MoveHost>(h: &mut H, s: u64, ret: u32) {
    if h.read_u32(s + 4) & 3 == 3 {
        let p = h.read_u64(s + 8);
        h.f280220(ret, p, 0);
    }
    h.write_u32(s + 4, 0xa);
    h.write_u32(s, 4);
    h.write_u64(s + 8, 0xbad);
}

/// `0xc67fe0(mover, target, a)`: the mover's target `+0x70` (unless it is that), its points `+0x9c`, `+0xa8`
/// (`0x63dc00`), height `+0x98` (`0x63e590`), `+0x32c = a`, `+8 &= !0x84`. Below the ground at the target's point
/// (`0x7e46b0`): the name check of the mover's catalog object (`0x201c400`, `0xc64f60`, the texts) and `+0xa4` raised to
/// it. Then the point `+0x9c` given to `0x1c40220` of `0x1c3aeb0(0x1a9a3c0(+0x634))` (twice, and the unit's
/// `+0xa3 = 9`, without the old target's `+0x90 & 0x30`; once, with both); the unit's flag `+8` bit 8 from its
/// record's `+0x48` with `+0x2e4`/`+0x2e8` (high byte only), unless the record's `+0xde & 8`; [`mover_step`] into `+0x20`.
pub fn mover_target<H: MoveHost>(h: &mut H, m: u64, target: u64, a: u32) {
    let rsp = h.local(0x340);
    let rbp = rsp + 0x100;
    let kept = h.read_u16(m + 0x90) & 0x30;
    h.write_u16(rbp + 0x230, kept);
    if target != m + 0x70 {
        copy_target(h, m + 0x70, target, 0xc6803b);
    }
    let at = h.f63dc00(0xc68058, target, rbp - 0x68);
    copy(h, m + 0x9c, at, 12);
    let at = h.f63dc00(0xc68079, target, rbp - 0x5c);
    copy(h, m + 0xa8, at, 12);
    let at = h.f63e590(0xc6809d, target, rbp + 0x228);
    let height = h.read_u32(at);
    h.write_u32(m + 0x32c, a);
    h.write_u32(m + 0x98, height);
    let v = h.read_u32(m + 8);
    h.write_u32(m + 8, v & 0xffff_ff7b);
    let g = ground(h);
    let point = h.f63e130(0xc680d3, target, rbp - 0x78);
    h.f7e46b0(0xc680e5, g, rbp + 0x220, point);
    let floor = h.read_u32(rbp + 0x220);
    if (h.read_u32(m + 0xa4) as i32) < floor as i32 {
        name_check(h, m, target, rsp, rbp);
        h.write_u32(m + 0xa4, floor);
    }
    let r = h.f1a9a3c0(0xc68447, m + 0x634);
    let x = h.f1c3aeb0(0xc68451, r, 0);
    if kept != 0 {
        if x != 0 && h.read_u8(m + 0x90) & 0x30 != 0 {
            h.f1c40220(0xc68483, x, m + 0x9c);
        }
    } else {
        if x != 0 {
            h.f1c40220(0xc68495, x, m + 0x9c);
            h.f1c40220(0xc684a0, x, m + 0x9c);
        }
        let unit = h.read_u64(m + 0x10);
        h.write_u8(unit + 0xa3, 9);
    }
    let unit = h.read_u64(m + 0x10);
    let at = if h.read_u8(unit + 0x3a) & 4 != 0 { 0x20 } else { 0x18 };
    let record = h.read_u64(unit + at) & !0x1f;
    if h.read_u8(record + 0xde) & 8 == 0 {
        let o = if (h.read_u8(unit + 0x39) as i8) < 0 { 8 } else { 0 };
        let handle = h.read_u64(unit + o + 0x18);
        let data = h.read_u64((handle & !0x1f) + 0x70);
        let r = h.read_u64(data + (handle & 0x1f) * 8);
        let bits = (h.read_u32(r + 0x48) | h.read_u32(unit + 0x2e4)) & !h.read_u32(unit + 0x2e8);
        let on = bits & 0xff00_0000 != 0 && bits & 0xff_ffff == 0;
        let v = h.read_u32(m + 8);
        h.write_u32(m + 8, if on { v | 0x100 } else { v & !0x100 });
    }
    let out = h.fc675f0(0xc6855c, m, rbp + 0x238, m + 0x24);
    let v = h.read_u32(out);
    h.write_u32(m + 0x20, v);
}

/// [`mover_target`]'s block below the ground: the catalog object of `+0x18` held, its name (`+0x30 + 0x18`, else
/// `0x2f2f7d0`) and the text `0x26f1460` handed to the check object `0xc64f60`; its end `0xc62bb0`.
fn name_check<H: MoveHost>(h: &mut H, m: u64, target: u64, rsp: u64, rbp: u64) {
    let handle = h.read_u64(m + 0x18);
    let held = rsp + 0x20;
    h.write_u64(held, handle);
    if handle & !0x1f != 0 {
        let p = handle & !0x1f;
        let v = h.read_u32(p + 0x78);
        h.write_u32(p + 0x78, v.wrapping_add(0x100));
    }
    let r = h.f201c400(0xc68179, held, rbp - 0x70);
    let p = h.read_u64(r);
    let q = if p != 0 { h.read_u64(p + 0x30) } else { 0 };
    let name = if q != 0 { q + 0x18 } else { h.global(NO_NAME) };
    let (kind, arg) = (h.global(NAME_KIND), h.global(NAME_ARG));
    let obj = h.fc64f60(0xc681b8, rbp + 0xd0, kind, arg, arg);
    let text = h.global(NAME_TEXT);
    if h.read_u8(obj + 0xfc) == 0 && h.read_u8(obj + 0xa4) == 0 {
        if h.read_u8(obj + 0xa5) != 0 {
            let s = rbp - 0x50;
            h.f280b70(0xc681f4, s, 0x80, 1);
            h.write_u64(rsp + 0x28, text);
            h.write_u64(rsp + 0x30, 0x1c);
            h.f2819e0(0xc68217, s, rsp + 0x28);
            text_view(h, s, rsp + 0x38);
            h.f2f7fe0(0xc68249, obj + 0x88, rsp + 0x38);
            text_free(h, s, 0xc6825f);
        } else {
            h.write_u64(rsp + 0x48, text);
            h.write_u64(rsp + 0x50, 0x1c);
            let s = h.read_u64(obj + 0x90);
            h.f2819e0(0xc6829d, s, rsp + 0x48);
        }
    }
    if h.read_u8(obj + 0xfc) == 0 {
        let at = obj + 0x88;
        if h.read_u8(at + 0x1c) == 0 {
            let inline = name + 8;
            let text = |h: &mut H| if (h.read_u32(name + 4) >> 1) & 1 != 0 { h.read_u64(inline) } else { inline };
            if h.read_u8(at + 0x1d) != 0 {
                let s = rbp + 0x40;
                h.f280b70(0xc682de, s, 0x80, 1);
                let t = text(h);
                let len = (h.read_u32(name) >> 2) as u64;
                h.write_u64(rsp + 0x60, len);
                h.write_u64(rsp + 0x58, t);
                h.f2819e0(0xc68308, s, rsp + 0x58);
                text_view(h, s, rsp + 0x68);
                h.f2f7fe0(0xc68336, at, rsp + 0x68);
                text_free(h, s, 0xc6834c);
            } else {
                let t = text(h);
                let len = (h.read_u32(name) >> 2) as u64;
                h.write_u64(rbp - 0x80, len);
                h.write_u64(rsp + 0x78, t);
                let s = h.read_u64(at + 8);
                h.f2819e0(0xc6838d, s, rsp + 0x78);
            }
        }
    }
    h.fc62bb0(0xc683a0, obj, target);
    h.f9b3c10(0xc683ac, rbp + 0x180);
    h.f2f7c20(0xc683b8, rbp + 0x158);
    text_free(h, rbp + 0xd0, 0xc683db);
    let held = h.read_u64(held);
    if held >= 0x20 {
        let p = held & !0x1f;
        let v = h.read_u32(p + 0x78).wrapping_sub(0x100);
        h.write_u32(p + 0x78, v);
        if v == 0 {
            h.f16046d0(0xc68420, p);
        }
    }
}

/// `0xc675f0(mover, &out, &point)`: `0x991190`; the point raised to the ground (`0x7e46b0`) plus the record's
/// (`+0x60`) `+0x28`, by how much into `out` (`0x998810`); `+0x340` the way to `+0x9c`, `+0x350 = +0x358` its length
/// less `+0x32c`. By the record's `+8` (not 3): `0xc6fb60`; 4 → `0xc70070` and the facing `+0x41c`; 1 (the arc,
/// [`arc_plan`]; with the record's `+0xa8` the up `0x2f2ffe8` by `0xc651e0`) and 2 (`0xc6f610`) → the facing from the
/// axes (`0x30cb10`, crosses, `0x2e7160`) into the point's `+0xc`. Unless the virtual `+0xb8`: `0x998a60`. `&out`.
pub fn mover_step<H: MoveHost>(h: &mut H, m: u64, out: u64, point: u64) -> u64 {
    let rbp = h.local(0x98) + 0x60;
    let unit = h.read_u64(m + 0x10);
    h.f991190(0xc6761e, unit, point);
    let g = ground(h);
    let record = h.read_u64(m + 0x60);
    h.f7e46b0(0xc67643, g, rbp + 0x20, point);
    let z = h.read_u32(rbp + 0x20).wrapping_add(h.read_u32(record + 0x28));
    let mut cur = h.read_u32(point + 8);
    h.write_u32(out, 0);
    if z as i32 > cur as i32 {
        h.write_u32(point + 8, z);
        h.write_u32(out, z.wrapping_sub(cur));
        let unit = h.read_u64(m + 0x10);
        h.f998810(0xc6766f, unit, point);
        cur = h.read_u32(point + 8);
    }
    let d = [
        h.read_u32(m + 0x9c).wrapping_sub(h.read_u32(point)),
        h.read_u32(m + 0xa0).wrapping_sub(h.read_u32(point + 4)),
        h.read_u32(m + 0xa4).wrapping_sub(cur),
    ];
    for (i, v) in d.iter().enumerate() {
        h.write_u32(m + 0x340 + i as u64 * 4, *v);
    }
    let len = h.f30dab0(0xc676cf, square(&d));
    let v = len.wrapping_sub(h.read_u32(m + 0x32c));
    h.write_u32(m + 0x350, v);
    h.write_u32(m + 0x358, v);
    if h.read_u32(record + 8) != 3 {
        h.fc6fb60(0xc676f8, m, 0, point);
        let kind = h.read_u32(record + 8);
        if kind == 4 {
            h.fc70070(0xc6770d, m, 0, point);
            copy(h, point + 0xc, m + 0x41c, 16);
        } else if kind == 1 || kind == 2 {
            let (a, ux, uy, uz);
            if kind == 1 {
                h.fc6f2a0(0xc67735, m, 0);
            }
            if kind == 1 && h.read_u32(record + 0xa8) != 0 {
                let l = rbp - 0x30;
                copy(h, l, m + 0x380, 12);
                let up = h.global(UP);
                h.fc651e0(0xc67764, l, up);
                a = [h.read_u32(l).wrapping_neg(), h.read_u32(l + 4).wrapping_neg(), h.read_u32(l + 8).wrapping_neg()];
                ux = h.read_u32(up);
                uy = h.read_u32(up + 4);
                uz = h.read_u32(up + 8);
            } else {
                if kind == 2 {
                    h.fc6f610(0xc6779b, m, 0);
                }
                a = [
                    h.read_u32(m + 0x380).wrapping_neg(),
                    h.read_u32(m + 0x384).wrapping_neg(),
                    h.read_u32(m + 0x388).wrapping_neg(),
                ];
                ux = h.read_u32(m + 0x38c);
                uy = h.read_u32(m + 0x390);
                uz = h.read_u32(m + 0x394);
            }
            let (la, lb, lc, lf) = (rbp - 0x40, rbp - 0x30, rbp - 0x20, rbp - 0x10);
            h.write_u32(lc, ux);
            h.write_u32(lc + 4, uy);
            for (i, v) in a.iter().enumerate() {
                h.write_u32(la + i as u64 * 4, *v);
            }
            h.f30cb10(0xc677d9, la);
            let a = [h.read_u32(la), h.read_u32(la + 4), h.read_u32(la + 8)];
            let b = [
                mul12(a[1], uz).wrapping_sub(mul12(a[2], uy)),
                mul12(ux, a[2]).wrapping_sub(mul12(a[0], uz)),
                mul12(a[0], uy).wrapping_sub(mul12(ux, a[1])),
            ];
            for (i, v) in b.iter().enumerate() {
                h.write_u32(lb + i as u64 * 4, *v);
            }
            h.f30cb10(0xc67843, lb);
            let b = [h.read_u32(lb), h.read_u32(lb + 4), h.read_u32(lb + 8)];
            let c = [
                mul12(b[1], a[2]).wrapping_sub(mul12(b[2], a[1])),
                mul12(b[2], a[0]).wrapping_sub(mul12(b[0], a[2])),
                mul12(b[0], a[1]).wrapping_sub(mul12(b[1], a[0])),
            ];
            h.write_u32(lf, c[0]);
            h.write_u32(lf + 4, c[1]);
            for (i, v) in c.iter().enumerate() {
                h.write_u32(lc + i as u64 * 4, *v);
            }
            h.f2e7160(0xc678c6, lf, lb, la, lc);
            copy(h, point + 0xc, lf, 16);
        }
    }
    if h.virtual_call(0xc678e3, m, 0xb8, &[]) as u8 == 0 {
        let unit = h.read_u64(m + 0x10);
        h.f998a60(0xc678fc, unit, point + 0xc);
    }
    out
}

/// `0xc6f2a0(mover, side)`: the arc of side `side & 1` (`+0x108` each, from the points `+0x3a0` and `+0x3ac`). The
/// flat way `+0x3d8` (its length `+0x3e0`, `0x30dab0`) under 20 or no rise: `+0x42c` = the length, `+0x430` = the
/// rise, `+0x434 = +0x440 = 0`, the mover's `+0x350 = +0x358 = 0`. Otherwise (the way normalized, `0x30c740`) the
/// height `+0x43c` drawn ([`random_range`] of the record `+0x13c * side` `+0xac`, stream 10), the top's distance
/// (a root of `0x3101a0` inside the way, else half of it) `+0x42c`, the curve `+0x434`, `+0x438`, the back way
/// `+0x38c`, the top `+0x3e4`, its distances `+0x3f0`, `+0x3f4` (`0x30dab0`) and `0xc6c880`.
pub fn arc_plan<H: MoveHost>(h: &mut H, m: u64, side: u32) {
    let rsp = h.local(0xa0);
    let b = m + (side & 1) as u64 * 0x108;
    let range = (side as u64 * 0x13c).wrapping_add(h.read_u64(m + 0x60));
    let way = b + 0x3d8;
    let w = [
        h.read_u32(b + 0x3ac).wrapping_sub(h.read_u32(b + 0x3a0)),
        h.read_u32(b + 0x3b0).wrapping_sub(h.read_u32(b + 0x3a4)),
    ];
    h.write_u32(way, w[0]);
    h.write_u32(way + 4, w[1]);
    let len = h.f30dab0(0xc6f31a, square(&w));
    h.write_u32(b + 0x3e0, len);
    let rise = h.read_u32(b + 0x3b4).wrapping_sub(h.read_u32(b + 0x3a8));
    let fail = |h: &mut H| {
        h.write_u32(b + 0x42c, len);
        h.write_u32(b + 0x430, rise);
        h.write_u32(b + 0x434, 0);
        h.write_u32(b + 0x440, 0);
        h.write_u32(m + 0x350, 0);
        h.write_u32(m + 0x358, 0);
    };
    if (len as i32).wrapping_neg().wrapping_abs() < 0x14 {
        return fail(h);
    }
    h.f30c740(0xc6f34c, way);
    let at = h.fc8c2e0(0xc6f364, range + 0xac, rsp + 0x90, ARC_STREAM);
    let up = h.read_u32(at);
    h.write_u32(b + 0x43c, up);
    let top = (if rise as i32 > 0 { rise } else { 0 }).wrapping_add(up);
    if top == 0 {
        return fail(h);
    }
    let q = ((top.wrapping_sub(rise) as i32 as i64) << 12) / top as i32 as i64;
    let (x1, x2) = (rsp + 0x88, rsp + 0x80);
    h.write_u32(x1, 0);
    h.write_u32(x2, 0);
    let c = (((len as i32 as i64 * len as i32 as i64) >> 12) as u32).wrapping_neg();
    let roots = h.f3101a0(0xc6f3d1, (q as u32).wrapping_sub(0x1000), len.wrapping_mul(2), c, x1, x2);
    let at = if roots {
        let r = h.read_u32(x1) as i32;
        if r > 0 && r < len as i32 { r as u32 } else { h.read_u32(x2) }
    } else {
        (len as i32 / 2) as u32
    };
    let n = (at as i32).wrapping_neg().clamp(-0x16a000, 0x16a000) as i64;
    let num = ((((n * n) >> 12) as i32 as i64) << 12) as i64;
    let den = top.wrapping_mul(4) as i32 as i64;
    let curve = num / den;
    h.write_u32(b + 0x434, curve as u32);
    if curve as i32 as i64 != curve || curve as u32 == 0 {
        return fail(h);
    }
    let x0 = h.read_u32(b + 0x3a0);
    h.write_u32(b + 0x42c, at);
    h.write_u32(b + 0x430, top);
    h.write_u32(b + 0x438, (-0x40_0000i64 / curve) as u32);
    let back = [
        h.read_u32(b + 0x3a0).wrapping_sub(h.read_u32(b + 0x3ac)),
        h.read_u32(b + 0x3a4).wrapping_sub(h.read_u32(b + 0x3b0)),
        h.read_u32(b + 0x3a8).wrapping_sub(h.read_u32(b + 0x3b4)),
    ];
    for (i, v) in back.iter().enumerate() {
        h.write_u32(b + 0x38c + i as u64 * 4, *v);
    }
    let px = mul12(h.read_u32(way), at).wrapping_add(x0);
    let py = mul12(h.read_u32(way + 4), at).wrapping_add(h.read_u32(b + 0x3a4));
    h.write_u32(b + 0x3e4, px);
    h.write_u32(b + 0x3e8, py);
    let (z0, z1) = (h.read_u32(b + 0x3a8), h.read_u32(b + 0x3b4));
    let pz = (if (z1 as i32) < z0 as i32 { z0 } else { z1 }).wrapping_add(h.read_u32(b + 0x43c));
    h.write_u32(b + 0x3ec, pz);
    let d = [
        h.read_u32(b + 0x3e4).wrapping_sub(x0),
        h.read_u32(b + 0x3e8).wrapping_sub(h.read_u32(b + 0x3a4)),
        pz.wrapping_sub(h.read_u32(b + 0x3a8)),
    ];
    let v = h.f30dab0(0xc6f541, square(&d));
    h.write_u32(b + 0x3f0, v);
    let d = [
        h.read_u32(b + 0x3e4).wrapping_sub(h.read_u32(b + 0x3ac)),
        h.read_u32(b + 0x3e8).wrapping_sub(h.read_u32(b + 0x3b0)),
        h.read_u32(b + 0x3ec).wrapping_sub(h.read_u32(b + 0x3b4)),
    ];
    let v = h.f30dab0(0xc6f58b, square(&d));
    let start = rsp + 0x30;
    copy(h, start, b + 0x3a0, 12);
    h.write_u32(b + 0x3f4, v);
    h.write_u32(b + 0x440, 0);
    h.fc6c880(0xc6f5c0, m, start, side);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const UNIT: u64 = 0x10_0000;
    const MOVER: u64 = 0x20_0000;
    const RECORD: u64 = 0x30_0000;
    const TARGET: u64 = 0x40_0000;

    /// The recorder: byte memory (0 unless written), the ported callees run in place only for the checked function.
    struct Moves {
        r: Recorder,
        func: u32,
        mem: HashMap<u64, u8>,
        locals: u64,
        kind: Option<u32>,
    }

    impl Moves {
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
    }

    impl MoveHost for Moves {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.get(at, 1) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.get(at, 2) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            if at == RECORD + 8 {
                // c675f0: the record's kind, 1 (the arc) when 0xc6fb60 follows, else 3
                let k = *self.kind.get_or_insert(if self.next().is_some_and(|c| c.1 == 0xc6fb60) { 1 } else { 3 });
                return k;
            }
            if at == POINT_INDEX as u64 {
                return 14;
            }
            self.get(at, 4) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match at {
                // b7ff30: a mover when its virtual call follows
                a if a == UNIT + 0x1d0 => {
                    if self.next().is_some_and(|c| c.0 == 0xb7ff5c) { MOVER } else { 0 }
                }
                a if a == MOVER + 0x60 => RECORD,
                a if a == MOVER + 0x10 => UNIT,
                _ => self.get(at, 8),
            }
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
        fn virtual_call(&mut self, ret: u32, _: u64, _: u32, _: &[u64]) -> u64 {
            // the virtual +0xb8 of c675f0 is not in the trace (its page): recorded only when it is
            if self.r.next_is(ret) {
                self.r.virtual_call(ret);
            }
            0
        }
        fn fpoint(&mut self, ret: u32, target: u32, _: u64, _: u64) {
            self.r.call(ret, target);
        }
        fn f6474b0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x6474b0);
        }
        fn f63dc00(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63dc00);
            out
        }
        fn f63e590(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63e590);
            out
        }
        fn f63e130(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63e130);
            out
        }
        fn f7e46b0(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0x7e46b0);
        }
        fn f201c400(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x201c400);
            out
        }
        fn fc64f60(&mut self, ret: u32, out: u64, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xc64f60);
            out
        }
        fn f280b70(&mut self, ret: u32, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0x280b70);
        }
        fn f2819e0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x2819e0);
        }
        fn f2f7fe0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x2f7fe0);
        }
        fn f280220(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x280220);
        }
        fn fc62bb0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xc62bb0);
        }
        fn f9b3c10(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b3c10);
        }
        fn f2f7c20(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x2f7c20);
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn f1a9a3c0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x1a9a3c0);
            0
        }
        fn f1c3aeb0(&mut self, ret: u32, _: u64, _: u32) -> u64 {
            self.r.call(ret, 0x1c3aeb0);
            // a target when its 0x1c40220 follows
            self.next().is_some_and(|c| c.1 == 0x1c40220) as u64
        }
        fn f1c40220(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x1c40220);
        }
        fn fc675f0(&mut self, ret: u32, mover: u64, out: u64, point: u64) -> u64 {
            if self.func == 0xc675f0 {
                mover_step(self, mover, out, point)
            } else {
                self.r.call(ret, 0xc675f0);
                out
            }
        }
        fn f991190(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x991190);
        }
        fn f998810(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x998810);
        }
        fn f998a60(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x998a60);
        }
        fn f30dab0(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x30dab0);
            0x1000
        }
        fn f30cb10(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x30cb10);
        }
        fn f30c740(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x30c740);
        }
        fn f2e7160(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0x2e7160);
        }
        fn fc6fb60(&mut self, ret: u32, _: u64, _: u32, _: u64) {
            self.r.call(ret, 0xc6fb60);
        }
        fn fc70070(&mut self, ret: u32, _: u64, _: u32, _: u64) {
            self.r.call(ret, 0xc70070);
        }
        fn fc6f610(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0xc6f610);
        }
        fn fc651e0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xc651e0);
        }
        fn fc6f2a0(&mut self, ret: u32, mover: u64, side: u32) {
            if self.func == 0xc6f2a0 {
                arc_plan(self, mover, side);
            } else {
                self.r.call(ret, 0xc6f2a0);
            }
        }
        fn fc8c2e0(&mut self, ret: u32, range: u64, out: u64, stream: u32) -> u64 {
            if self.func == 0xc8c2e0 {
                random_range(self, range, out, stream)
            } else {
                self.r.call(ret, 0xc8c2e0);
                self.put(out, 4, 0x1000);
                out
            }
        }
        fn f3101a0(&mut self, ret: u32, _: u32, _: u32, _: u32, _: u64, _: u64) -> bool {
            self.r.call(ret, 0x3101a0);
            false
        }
        fn fc6c880(&mut self, ret: u32, _: u64, _: u64, _: u32) {
            self.r.call(ret, 0xc6c880);
        }
        fn fb61e60(&mut self, ret: u32, _: u32) -> u64 {
            self.r.call(ret, 0xb61e60);
            0
        }
        fn f1f1d4e0(&mut self, ret: u32, out: u64, _: u32, _: u32, _: u64) -> u64 {
            self.r.call(ret, 0x1f1d4e0);
            out
        }
        fn f980710(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0x980710);
        }
        fn f9805f0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9805f0);
        }
    }

    fn check(run: &Run, func: u32) {
        let mut h = Moves { r: Recorder::new(run), func, mem: HashMap::new(), locals: 0x1000_0000, kind: None };
        match func {
            0xb7ff30 => {
                unit_target(&mut h, UNIT, TARGET, 0, 0, 0, 0);
            }
            0xc67fe0 => mover_target(&mut h, MOVER, TARGET, 0),
            0xc675f0 => {
                mover_step(&mut h, MOVER, 0x50_0000, 0x60_0000);
            }
            0xc6f2a0 => arc_plan(&mut h, MOVER, 0),
            _ => {
                random_range(&mut h, 0x70_0000, 0x50_0000, ARC_STREAM);
            }
        }
        h.r.check();
    }

    pub(crate) fn check_unit_target(run: &Run) {
        check(run, 0xb7ff30);
    }
    pub(crate) fn check_mover_target(run: &Run) {
        check(run, 0xc67fe0);
    }
    pub(crate) fn check_mover_step(run: &Run) {
        check(run, 0xc675f0);
    }
    pub(crate) fn check_arc_plan(run: &Run) {
        check(run, 0xc6f2a0);
    }
    pub(crate) fn check_random_range(run: &Run) {
        check(run, 0xc8c2e0);
    }

    #[test]
    fn moves_in_the_trace_format() {
        check_random_range(&parse("call 1 0 c8c2e0 c6f364 c8c302:b61e60 c8c312:1f1d4e0\n", None)[0]);
        check_arc_plan(&parse(
            "call 1 0 c6f2a0 c67735 c6f31a:30dab0 c6f34c:30c740 c6f364:c8c2e0 c6f3d1:3101a0 c6f541:30dab0 \
             c6f58b:30dab0 c6f5c0:c6c880\n",
            None,
        )[0]);
        check_mover_step(&parse("call 1 0 c675f0 c6855c c6761e:991190 c67643:7e46b0 c676cf:30dab0 c678fc:998a60\n", None)[0]);
        check_mover_step(&parse(
            "call 1 0 c675f0 c6855c c6761e:991190 c67643:7e46b0 c676cf:30dab0 c676f8:c6fb60 c67735:c6f2a0 \
             c677d9:30cb10 c67843:30cb10 c678c6:2e7160 c678fc:998a60\n",
            None,
        )[0]);
        check_mover_target(&parse(
            "call 1 0 c67fe0 b7ff5c c6803b:6474b0 c68058:63dc00 c68079:63dc00 c6809d:63e590 c680d3:63e130 \
             c680e5:7e46b0 c68447:1a9a3c0 c68451:1c3aeb0 c68495:1c40220 c684a0:1c40220 c6855c:c675f0\n",
            None,
        )[0]);
        check_unit_target(&parse("call 1 0 b7ff30 b3d472 b7ff5c:c67fe0\n", None)[0]);
        check_unit_target(&parse(
            "call 1 0 b7ff30 b9a335 b80038:6474b0 b80055:63e130 b80161:318bc0 b80245:316030 b80266:980710 \
             b8028c:980710 b80391:318bc0 b8055e:318bc0\n",
            None,
        )[0]);
    }

    #[test]
    fn hash_mixes_the_table() {
        let mut h = Moves {
            r: Recorder::new(&parse("call 1 0 0 0\n", None)[0]),
            func: 0,
            mem: HashMap::new(),
            locals: 0,
            kind: None,
        };
        // with a zero table the hash is the interleave's complement
        assert_eq!(point_hash(&mut h, 0, 0), (!0, !0));
        assert_eq!(point_hash(&mut h, 0xffff_ffff, 0), (!0xaaaa_aaaa, !0x5555_5555));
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
