//! The unit's object `+0x1c8` (Base98785): `0xb7e790(unit, &instance, link)` ([`object_start`]), called by
//! `0xc4cdba`, makes the object (`0xb3d740` from the instance's `+0x1a0`, or keeps the one there when its catalog
//! entry matches), checks it (`0xb3dcd0`) and, with a mover (`link`'s `0xb87ef0`, else the unit's `+0x1d0`), launches
//! it: [`object_launch`] (`0xb3ca40`), whose virtual `+0` is [`object_begin`] (`0xb3cda0`: the targets `+0x60`,
//! `+0x88`, `+0xb0`, the facing, the unit's move target by `0xb7ff30` ([`crate::move_target::unit_target`]) and the
//! near / far step).
//!
//! The object: `+0x50` flags, `+0x58` the instance (bit 0 a tag), `+0xf8` the unit, `+0x100` its catalog handle
//! (low 5 bits the level; the record `[[handle & !0x1f] + 0x70] + level * 8`).
//!
//! With the unit's `+0x39 & 6`, and without a mover, the code writes log lines (`0x2f7bf0`, the texts at `0x26eca00`,
//! `0x26eca1c`, `0x26eca28`, `0x2643250`, `0x26eca40`, `0x26eca98`): ported call for call.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xb7e790..0xb7f34e`, `0xb3ca40..0xb3cd7b` with its tables
//! at image `0xb3cd7c`/`0xb3cd84`, `0xb3cda0..0xb3d68d` with its tables at `0xb3d690`/`0xb3d698`, `0xb3d6b4`,
//! `0xb3d6f4`).

use crate::move_target::{POINT_GET, POINT_INDEX};

/// `0x2f2f7d0`: the empty name; `0x263ff08`: the empty text.
pub const NO_NAME: u32 = 0x2f2f7d0;
pub const NO_TEXT: u32 = 0x263ff08;
/// The log's images: `0x3a74d30`, `0x2f36778` (`0x2f7bf0`'s arguments).
pub const LOG_KIND: u32 = 0x3a74d30;
pub const LOG_ARG: u32 = 0x2f36778;
/// `0x34f0590` (a pointer, used when not 0) and `0x34f05a0`: the ground; a layer is `0x20414` bytes.
pub const GROUND_AT: u32 = 0x34f0590;
pub const GROUND: u32 = 0x34f05a0;
pub const LAYER_BYTES: u64 = 0x20414;
/// `0x2f72ca8`: the squared distance under which [`object_begin`] takes the near step.
pub const NEAR: u32 = 0x2f72ca8;
/// [`object_launch`]: the record's kind `+0x18` (1..=25, index `kind - 1`): 0 → no made object, 1 → the check of
/// `+0x50`, `+0x60`, `+0x38`, `+0x64` (image bytes at `0xb3cd84`; others: the check).
pub const LAUNCH_KINDS: [u8; 25] = [0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 0, 0];
/// [`object_begin`]: the record's `+0x80` (0..=25): 1 → the target's point set (`0x63dc00`, `0x68fef0`) (image bytes
/// at `0xb3d698`).
pub const BEGIN_KINDS: [u8; 26] = [0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 1];
/// [`object_begin`]'s two point gets' return addresses (tables at `0xb3d6b4`, `0xb3d6f4`).
pub const BEGIN_RETS: [[u32; 16]; 2] = [
    [
        0xb3d204, 0xb3d213, 0xb3d222, 0xb3d231, 0xb3d240, 0xb3d24f, 0xb3d25b, 0xb3d267, 0xb3d273, 0xb3d27f, 0xb3d28b,
        0xb3d297, 0xb3d2a3, 0xb3d2af, 0xb3d2bb, 0xb3d2c7,
    ],
    [
        0xb3d4ad, 0xb3d4bb, 0xb3d4c9, 0xb3d4d7, 0xb3d4e5, 0xb3d4f0, 0xb3d4fb, 0xb3d506, 0xb3d511, 0xb3d51c, 0xb3d527,
        0xb3d532, 0xb3d53d, 0xb3d548, 0xb3d553, 0xb3d55e,
    ],
];

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait ObjectHost {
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
    /// A virtual call `[[object] + offset](object, args..)`. The object's `+0` is [`object_begin`].
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64;
    /// A table point function `target(a, b)` ([`POINT_GET`]).
    fn fpoint(&mut self, ret: u32, target: u32, a: u64, b: u64);
    /// The log: `0x201a3a0(at, &out)` (an id), `0x2f7bf0(log, kind, 3, arg, s)`, `0x2f8330(log)`, `0x2f7c20(log)`,
    /// `0xb77f60(s, &piece)`; the texts `0x280b70(s, 0x80, 1)`, `0x2819e0(s, &piece)`, `0x5e4ed0(s, &id)`,
    /// `0x2f7fe0(log, &view)`, `0x280220(p, 0)`.
    fn f201a3a0(&mut self, ret: u32, at: u64, out: u64);
    fn f2f7bf0(&mut self, ret: u32, log: u64, kind: u64, n: u32, arg: u64, s: u64);
    fn f2f8330(&mut self, ret: u32, log: u64);
    fn f2f7c20(&mut self, ret: u32, log: u64);
    fn fb77f60(&mut self, ret: u32, s: u64, piece: u64) -> u64;
    fn f280b70(&mut self, ret: u32, s: u64, size: u32, n: u32);
    fn f2819e0(&mut self, ret: u32, s: u64, piece: u64);
    fn f5e4ed0(&mut self, ret: u32, s: u64, id: u64);
    fn f2f7fe0(&mut self, ret: u32, log: u64, view: u64);
    fn f280220(&mut self, ret: u32, p: u64, n: u32);
    /// `0x201f580(at)`, `0x5e54b0(at)`: the catalog ids compared.
    fn f201f580(&mut self, ret: u32, at: u64) -> u32;
    fn f5e54b0(&mut self, ret: u32, at: u64) -> u32;
    /// `0x63f900(at)`: a flag of the instance's `+0x50 + 0x238`.
    fn f63f900(&mut self, ret: u32, at: u64) -> u8;
    /// `0xb3b780(object)`: the object's end; `0xb3de10(object, at, &flag)`; `0xb3d740(at, &flag)`: a new object;
    /// `0xb3dcd0(object)`: its check.
    fn fb3b780(&mut self, ret: u32, object: u64);
    fn fb3de10(&mut self, ret: u32, object: u64, at: u64, flag: u64);
    fn fb3d740(&mut self, ret: u32, at: u64, flag: u64) -> u64;
    fn fb3dcd0(&mut self, ret: u32, object: u64) -> bool;
    /// `0xb87ef0(unit, link)`: the link's mover.
    fn fb87ef0(&mut self, ret: u32, unit: u64, link: u64) -> u64;
    /// `0x9b9870(unit, on)`.
    fn f9b9870(&mut self, ret: u32, unit: u64, on: u8);
    /// `0x30c740(&v)`: normalize in place.
    fn f30c740(&mut self, ret: u32, v: u64);
    /// `0xb3ca40(object)`: [`object_launch`].
    fn fb3ca40(&mut self, _ret: u32, object: u64) -> bool
    where
        Self: Sized,
    {
        object_launch(self, object)
    }
    /// `0x993040()`: the current unit; `0x994ea0()`; `0x999160(unit)`: the unit update ([`crate::unit_update`]).
    fn f993040(&mut self, ret: u32) -> u64;
    fn f994ea0(&mut self, ret: u32) -> bool;
    fn f999160(&mut self, ret: u32, unit: u64);
    /// `0x9b3010(at)`, `0xb22730(at, &v)`.
    fn f9b3010(&mut self, ret: u32, at: u64);
    fn fb22730(&mut self, ret: u32, at: u64, v: u64);
    /// `0x828fd0(instance, at)`, `0x8297f0(kind)`, `0xa23e80(x, n)`: the made object.
    fn f828fd0(&mut self, ret: u32, instance: u64, at: u64) -> u64;
    fn f8297f0(&mut self, ret: u32, kind: u32) -> u32;
    fn fa23e80(&mut self, ret: u32, x: u64, n: u32) -> u64;
    /// `0xa20a50(instance, &out, at)`, `0x828a40(instance, &out, at)`: the instance's points and targets; the
    /// address of the result.
    fn fa20a50(&mut self, ret: u32, instance: u64, out: u64, at: u64) -> u64;
    fn f828a40(&mut self, ret: u32, instance: u64, out: u64, at: u64) -> u64;
    /// `0x980a50(&p, at, &p, &v, &n)`, `0x998810(unit, &point)`, `0x998a60(unit, &facing)`.
    fn f980a50(&mut self, ret: u32, p: u64, at: u64, q: u64, v: u64, n: u64);
    fn f998810(&mut self, ret: u32, unit: u64, point: u64);
    fn f998a60(&mut self, ret: u32, unit: u64, at: u64);
    /// `0xb3b9c0(&out, at, unit, &instance, &target)`.
    fn fb3b9c0(&mut self, ret: u32, out: u64, at: u64, unit: u64, instance_at: u64, target: u64);
    /// `0x16046d0(object)`: the release at 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// `0xb3d7d0(object)`.
    fn fb3d7d0(&mut self, ret: u32, object: u64);
    /// The target calls: `0x6474b0(dst, src)`, `0x645c50(dst, src)` (handle copies), `0x63d5c0(at)`,
    /// `0x63f3b0(target, b, 0)`, `0x63dc00(target, &out)`, `0x63e130(target, &out)`, `0x68fef0(target, &point)`,
    /// `0x63f2d0(target)` (its unit).
    fn f6474b0(&mut self, ret: u32, dst: u64, src: u64);
    fn f645c50(&mut self, ret: u32, dst: u64, src: u64);
    fn f63d5c0(&mut self, ret: u32, at: u64) -> u8;
    fn f63f3b0(&mut self, ret: u32, target: u64, b: u8, n: u32);
    fn f63dc00(&mut self, ret: u32, target: u64, out: u64) -> u64;
    fn f63e130(&mut self, ret: u32, target: u64, out: u64) -> u64;
    fn f68fef0(&mut self, ret: u32, target: u64, point: u64);
    fn f63f2d0(&mut self, ret: u32, target: u64) -> u64;
    /// `0x993c20(unit, &out)`: the unit's height; the address of the result.
    fn f993c20(&mut self, ret: u32, unit: u64, out: u64) -> u64;
    /// `0xa22400(instance, at, target)`, `0xa22360(instance, target)`, `0xa222f0(instance)`.
    fn fa22400(&mut self, ret: u32, instance: u64, at: u64, target: u64);
    fn fa22360(&mut self, ret: u32, instance: u64, target: u64);
    fn fa222f0(&mut self, ret: u32, instance: u64);
    /// `0x2e7f80(&out, &v)`: the facing of a way.
    fn f2e7f80(&mut self, ret: u32, out: u64, v: u64);
    /// `0x9961d0(unit, x)`, `0xb7c870(unit)`, `0x9b2ea0(at)`, `0x978080()`, `0xc57280(unit, target)`.
    fn f9961d0(&mut self, ret: u32, unit: u64, x: u64);
    fn fb7c870(&mut self, ret: u32, unit: u64) -> u8;
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    fn f978080(&mut self, ret: u32) -> u32;
    fn fc57280(&mut self, ret: u32, unit: u64, target: u64) -> bool;
    /// `0xb7ff30(unit, target, a, b, c, flags)` ([`crate::move_target::unit_target`]).
    fn fb7ff30(&mut self, ret: u32, unit: u64, target: u64, a: u32, b: u32, c: u32, flags: u32) -> u8;
    /// `0xb3b280(object)`.
    fn fb3b280(&mut self, ret: u32, object: u64);
}

/// The record of a catalog handle at `at`.
pub fn record<H: ObjectHost>(h: &mut H, at: u64) -> u64 {
    let handle = h.read_u64(at);
    let data = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(data + (handle & 0x1f) * 8)
}

/// A held handle let go: `[object + 0x78] -= 0x100`, at 0 `0x16046d0(object)`.
fn release<H: ObjectHost>(h: &mut H, handle: u64, ret: u32) {
    if handle < 0x20 {
        return;
    }
    let p = handle & !0x1f;
    let v = h.read_u32(p + 0x78).wrapping_sub(0x100);
    h.write_u32(p + 0x78, v);
    if v == 0 {
        h.f16046d0(ret, p);
    }
}

/// The 0x28-byte target `dst = src`: id, the handle `+8` (`0x6474b0`), `+0x20` u16, `+0x22` u8.
fn copy_target<H: ObjectHost>(h: &mut H, dst: u64, src: u64, ret: u32) {
    let id = h.read_u32(src);
    h.write_u32(dst, id);
    h.f6474b0(ret, dst + 8, src + 8);
    let v = h.read_u16(src + 0x20);
    h.write_u16(dst + 0x20, v);
    let v = h.read_u8(src + 0x22);
    h.write_u8(dst + 0x22, v);
}

/// The name text of a catalog object (`+0x30 + 0x18`, else `0x2f2f7d0`) as a piece `{ptr, len}` at `piece`.
fn name_piece<H: ObjectHost>(h: &mut H, object: u64, piece: u64) {
    let q = if object != 0 { h.read_u64(object + 0x30) } else { 0 };
    let s = if q != 0 { q + 0x18 } else { h.global(NO_NAME) };
    let ptr = if (h.read_u32(s + 4) >> 1) & 1 != 0 { h.read_u64(s + 8) } else { s + 8 };
    let len = (h.read_u32(s) >> 2) as u64;
    h.write_u64(piece + 8, len);
    h.write_u64(piece, ptr);
}

/// What a log line gets: a text of the image (`rva`, `len`) or an id (`0x5e4ed0`).
#[derive(Clone, Copy)]
enum Piece {
    Text(u32, u64),
    Id(u64),
}

/// One log append's locals and return addresses: the text `tmp`, the piece for it, its view, the direct piece;
/// `0x280b70`, the add, `0x2f7fe0`, `0x280220`, the direct add.
struct Append {
    tmp: u64,
    piece: u64,
    view: u64,
    direct: u64,
    rets: [u32; 5],
}

/// The log `log` (`+0x1c` off, `+0x1d` through a text, else straight into `[+8]`) gets `what`. False when off.
fn append<H: ObjectHost>(h: &mut H, log: u64, what: Piece, a: &Append) -> bool {
    if h.read_u8(log + 0x1c) != 0 {
        return false;
    }
    let add = |h: &mut H, s: u64, piece: u64, ret: u32| match what {
        Piece::Text(rva, len) => {
            let t = h.global(rva);
            h.write_u64(piece, t);
            h.write_u64(piece + 8, len);
            h.f2819e0(ret, s, piece);
        }
        Piece::Id(id) => h.f5e4ed0(ret, s, id),
    };
    if h.read_u8(log + 0x1d) != 0 {
        h.f280b70(a.rets[0], a.tmp, 0x80, 1);
        add(h, a.tmp, a.piece, a.rets[1]);
        let ptr = if (h.read_u32(a.tmp + 4) >> 1) & 1 != 0 { h.read_u64(a.tmp + 8) } else { a.tmp + 8 };
        h.write_u64(a.view, ptr);
        let len = (h.read_u32(a.tmp) >> 2) as u64;
        h.write_u64(a.view + 8, len);
        h.f2f7fe0(a.rets[2], log, a.view);
        if h.read_u32(a.tmp + 4) & 3 == 3 {
            let p = h.read_u64(a.tmp + 8);
            h.f280220(a.rets[3], p, 0);
        }
        h.write_u32(a.tmp + 4, 0xa);
        h.write_u32(a.tmp, 4);
        h.write_u64(a.tmp + 8, 0xbad);
    } else {
        let s = h.read_u64(log + 8);
        add(h, s, a.direct, a.rets[4]);
    }
    true
}

/// The log line's start: the unit's id (`0x201a3a0` of `+0x18`, `+0x20` with `+0x39 & 0x20`) into `id`, the text
/// `rbp - 0x70`, the log `rbp + 0x18` (`0x2f7bf0`, `0x2f8330`).
fn log_start<H: ObjectHost>(h: &mut H, unit: u64, rbp: u64, rsp: u64, rets: [u32; 4]) {
    let at = if h.read_u8(unit + 0x39) & 0x20 != 0 { 0x20 } else { 0x18 };
    h.f201a3a0(rets[0], unit + at, rbp + 0x4b0);
    h.f280b70(rets[1], rbp - 0x70, 0x80, 1);
    h.write_u64(rsp + 0x20, rbp - 0x70);
    let (kind, arg) = (h.global(LOG_KIND), h.global(LOG_ARG));
    h.f2f7bf0(rets[2], rbp + 0x18, kind, 3, arg, rbp - 0x70);
    h.f2f8330(rets[3], rbp + 0x18);
}

/// The log line's end: `0x2f7c20` and the text's heap freed.
fn log_end<H: ObjectHost>(h: &mut H, rbp: u64, rets: [u32; 2]) {
    h.f2f7c20(rets[0], rbp + 0x18);
    if h.read_u32(rbp - 0x6c) & 3 == 3 {
        let p = h.read_u64(rbp - 0x68);
        h.f280220(rets[1], p, 0);
    }
}

/// `0xb7e790(unit, &instance, link)`: with the unit's `+0x39 & 6` a log line (the instance's and the link's names, the
/// unit's id). Nothing (with `link`) while `+0x3d & 0x40`. The object `+0x1c8`: one whose catalog id differs from the
/// instance's `+0x1a0` ends (`0xb3b780`), one that matches is renewed (`0xb3de10`); none, a new one (`0xb3d740`,
/// its `+0xf8` the unit). Its check (`0xb3dcd0`) failing: nothing. The mover (`link`'s `0xb87ef0`, else `+0x1d0`):
/// none, a log line; one: `+0x3d |= 0x40`, `0x9b9870(unit, 1)`, `+0x74 = 0` (scaled to `+0x10c` above it),
/// [`object_launch`], the unit updated (`0x999160`) when it is not the current one and `0x994ea0` without
/// `+0x42 & 8`, `0x9b9870(unit, 0)`. The unit's `+0xa3`.
pub fn object_start<H: ObjectHost>(h: &mut H, unit: u64, instance_at: u64, link: u64) -> u8 {
    let rsp = h.local(0x600);
    let rbp = rsp + 0x100;
    let flags = h.read_u8(unit + 0x39);
    if flags & 6 != 0 {
        let inst = h.read_u64(instance_at) & !1;
        let a = if inst != 0 {
            let c = h.read_u64(inst + 0x1a0);
            name_piece(h, c, rbp + 0x40);
            rbp + 0x40
        } else {
            let t = h.global(NO_TEXT);
            h.write_u64(rbp + 0x50, t);
            h.write_u64(rbp + 0x58, 0);
            rbp + 0x50
        };
        let b = if link != 0 {
            let c = h.read_u64(link);
            name_piece(h, c, rbp + 0x60);
            rbp + 0x60
        } else {
            let t = h.global(NO_TEXT);
            h.write_u64(rbp + 0x70, t);
            h.write_u64(rbp + 0x78, 0);
            rbp + 0x70
        };
        log_start(h, unit, rbp, rsp, [0xb7e8af, 0xb7e8c1, 0xb7e8e7, 0xb7e8f0]);
        let log = rbp + 0x18;
        let lines = [
            (Piece::Text(0x26eca00, 0x1a), rbp + 0x240, rbp + 0x80, rbp + 0x90, rbp + 0xa0,
             [0xb7e919, 0xb7e945, 0xb7e986, 0xb7e9a2, 0xb7e9ec]),
            (Piece::Text(0x26eca1c, 5), rbp + 0x2d0, rbp + 0xb0, rbp + 0xc0, rbp + 0xd0,
             [0xb7ea15, 0xb7ea41, 0xb7ea82, 0xb7ea9e, 0xb7eae8]),
            (Piece::Id(rbp + 0x4b0), rbp + 0x360, 0, rbp + 0xe0, 0, [0xb7eb11, 0xb7eb24, 0xb7eb65, 0xb7eb81, 0xb7ebb2]),
            (Piece::Text(0x26eca28, 8), rbp + 0x3f0, rbp + 0xf0, rbp + 0x100, rbp + 0x110,
             [0xb7ebdb, 0xb7ec07, 0xb7ec48, 0xb7ec64, 0xb7ecae]),
        ];
        for (what, tmp, piece, view, direct, rets) in lines {
            if !append(h, log, what, &Append { tmp, piece, view, direct, rets }) {
                break;
            }
        }
        let s = h.fb77f60(0xb7ecba, rbp - 0x70, b);
        let log2 = s + 0x88;
        let lines = [
            (Piece::Text(0x2643250, 1), rbp + 0x120, rsp + 0x30, rsp + 0x40, rsp + 0x50,
             [0xb7eced, 0xb7ed13, 0xb7ed4d, 0xb7ed69, 0xb7edad]),
            (Piece::Text(0x26eca40, 0x55), rbp + 0x1b0, rsp + 0x60, rsp + 0x70, rbp - 0x80,
             [0xb7edd6, 0xb7edfc, 0xb7ee36, 0xb7ee52, 0xb7ee93]),
        ];
        for (what, tmp, piece, view, direct, rets) in lines {
            if !append(h, log2, what, &Append { tmp, piece, view, direct, rets }) {
                break;
            }
        }
        h.fb77f60(0xb7ee9e, s, a);
        log_end(h, rbp, [0xb7eea7, 0xb7eebc]);
    }
    if link != 0 && h.read_u8(unit + 0x3d) & 0x40 != 0 {
        return h.read_u8(unit + 0xa3);
    }
    let mut object = h.read_u64(unit + 0x1c8);
    if object != 0 {
        let inst = h.read_u64(instance_at) & !1;
        let a = h.f201f580(0xb7eef1, object + 0x100);
        let b = h.f5e54b0(0xb7eeff, inst + 0x1a0);
        if a != b {
            let o = h.read_u64(unit + 0x1c8);
            h.fb3b780(0xb7efc6, o);
            h.write_u64(unit + 0x1c8, 0);
            object = 0;
        } else {
            let i = h.read_u64(instance_at) & !1;
            let x = h.read_u64(i + 0x50) + 0x238;
            let f = h.f63f900(0xb7ef1f, x);
            let o = h.read_u64(unit + 0x1c8);
            h.write_u8(rbp + 0x4b0, f);
            h.fb3de10(0xb7ef3f, o, inst + 0x1a0, rbp + 0x4b0);
            object = h.read_u64(unit + 0x1c8);
        }
    }
    if object == 0 {
        let i = h.read_u64(instance_at) & !1;
        let x = h.read_u64(i + 0x50) + 0x238;
        let f = h.f63f900(0xb7ef65, x);
        let i = h.read_u64(instance_at) & !1;
        h.write_u8(rbp + 0x4b0, f);
        let o = h.fb3d740(0xb7ef86, i + 0x1a0, rbp + 0x4b0);
        h.write_u64(unit + 0x1c8, o);
        h.write_u64(o + 0xf8, unit);
        object = h.read_u64(unit + 0x1c8);
    }
    if !h.fb3dcd0(0xb7efa0, object) {
        return h.read_u8(unit + 0xa3);
    }
    let mover = if link != 0 { h.fb87ef0(0xb7efb8, unit, link) } else { h.read_u64(unit + 0x1d0) };
    if mover == 0 {
        let piece = if link != 0 {
            let c = h.read_u64(link);
            name_piece(h, c, rbp - 0x80);
            rbp - 0x80
        } else {
            let t = h.global(NO_TEXT);
            h.write_u64(rsp + 0x78, 0);
            h.write_u64(rsp + 0x70, t);
            rsp + 0x70
        };
        log_start(h, unit, rbp, rsp, [0xb7f059, 0xb7f06b, 0xb7f091, 0xb7f09a]);
        let log = rbp + 0x18;
        let lines = [
            (Piece::Text(0x26eca98, 0x21), rbp + 0x1b0, rsp + 0x60, rsp + 0x50, rsp + 0x40,
             [0xb7f0c3, 0xb7f0e9, 0xb7f124, 0xb7f140, 0xb7f184]),
            (Piece::Id(rbp + 0x4b0), rbp + 0x120, 0, rsp + 0x30, 0, [0xb7f1ad, 0xb7f1c0, 0xb7f1fb, 0xb7f217, 0xb7f248]),
        ];
        for (what, tmp, p, view, direct, rets) in lines {
            if !append(h, log, what, &Append { tmp, piece: p, view, direct, rets }) {
                break;
            }
        }
        h.fb77f60(0xb7f254, rbp - 0x70, piece);
        log_end(h, rbp, [0xb7f25d, 0xb7f276]);
        return h.read_u8(unit + 0xa3);
    }
    let v = h.read_u8(unit + 0x3d);
    h.write_u8(unit + 0x3d, v | 0x40);
    h.f9b9870(0xb7f289, unit, 1);
    let limit = h.read_u32(unit + 0x10c) as i32 as i64;
    h.write_u64(rbp + 0x4b0, 0);
    let v = h.read_u64(rbp + 0x4b0);
    h.write_u64(unit + 0x74, v);
    let (x, y) = (h.read_u32(unit + 0x74) as i32 as i64, h.read_u32(unit + 0x78) as i32 as i64);
    if ((limit * limit) as u64) < (x * x + y * y) as u64 {
        h.f30c740(0xb7f2ce, unit + 0x74);
        for at in [unit + 0x74, unit + 0x78] {
            let v = ((h.read_u32(at) as i32 as i64 * limit) >> 12) as u32;
            h.write_u32(at, v);
        }
    }
    let o = h.read_u64(unit + 0x1c8);
    h.fb3ca40(0xb7f2fb, o);
    if h.f993040(0xb7f300) != unit && h.f994ea0(0xb7f30a) && h.read_u8(unit + 0x42) & 8 == 0 {
        h.f999160(0xb7f31c, unit);
    }
    h.f9b9870(0xb7f326, unit, 0);
    h.read_u8(unit + 0xa3)
}

/// `0xb3ca40(object)`: false with `+0x50 & 1` or no catalog handle (`0x9b3010(+0x58)` before the latter). With the
/// catalog's `+0x130` bit 1 `0xb22730(+0xd8, instance's +0x50 +0x124)`. A made object (`0x828fd0`, `0x8297f0`,
/// `0xa23e80`) by the record's kind ([`LAUNCH_KINDS`]); when it is not the unit, or the record's `+0xe0..+0xe8` vector
/// is not zero: the unit put at the instance's point (`0xa20a50`; with the vector `0x980a50` from `+0x78`'s point,
/// `0x998810`). Then `0xb3b9c0` with the record's `+0xf0` and the instance's target of `+0x10`, the virtual `+0`
/// ([`object_begin`]) with the target of `+0x78`, `0xb3d7d0`: its result is 0.
pub fn object_launch<H: ObjectHost>(h: &mut H, o: u64) -> bool {
    if h.read_u8(o + 0x50) & 1 != 0 {
        return false;
    }
    h.f9b3010(0xb3ca61, o + 0x58);
    let handle = h.read_u64(o + 0x100);
    if handle & !0x1f == 0 {
        return false;
    }
    let rsp = h.local(0x110);
    if (h.read_u32((handle & !0x1f) + 0x130) >> 1) & 1 != 0 {
        let inst = h.read_u64(o + 0x58) & !1;
        let p = h.read_u64(inst + 0x50);
        let v = h.read_u32(p + 0x124);
        h.write_u32(rsp + 0xf0, v);
        h.fb22730(0xb3cac9, o + 0xd8, rsp + 0xf0);
    }
    let rec = record(h, o + 0x100);
    let data = rec + 0x10;
    let sq = |h: &mut H, at: u64| {
        let v = h.read_u32(at) as i32 as i64;
        ((v * v) >> 12) as u32
    };
    let size = sq(h, rec + 0xe4).wrapping_add(sq(h, rec + 0xe0)).wrapping_add(sq(h, rec + 0xe8));
    let inst = h.read_u64(o + 0x58) & !1;
    let kind = h.read_u32(data + 8);
    let check = LAUNCH_KINDS.get(kind.wrapping_sub(1) as usize).is_none_or(|&k| k == 1);
    let mut made = 0;
    if check {
        let make = h.read_u32(data + 0x40) == u32::MAX
            || ((h.read_u32(data + 0x50) == u32::MAX || h.read_u32(data + 0x28) == 0) && h.read_u8(data + 0x54) == 0);
        if make {
            let x = h.f828fd0(0xb3cb72, inst, data);
            if x != 0 {
                let k = h.read_u32(data + 8);
                let n = h.f8297f0(0xb3cb82, k);
                made = h.fa23e80(0xb3cb8c, x, n);
            }
        }
    }
    if h.read_u64(o + 0xf8) != made || size != 0 {
        let inst = h.read_u64(o + 0x58) & !1;
        let p = rsp + 0x30;
        h.fa20a50(0xb3cbb6, inst, p, data);
        if size != 0 {
            let rec = record(h, o + 0x100);
            h.write_u32(rsp + 0x100, 0);
            let inst = h.read_u64(o + 0x58) & !1;
            let r = h.fa20a50(0xb3cbfe, inst, rsp + 0x40, rec + 0x78);
            let v = h.read_u64(r);
            h.write_u64(rsp + 0x108, v);
            let rec = record(h, o + 0x100);
            h.f980a50(0xb3cc51, p, rec + 0xe0, p, rsp + 0x108, rsp + 0x100);
        }
        let unit = h.read_u64(o + 0xf8);
        h.f998810(0xb3cc62, unit, p);
    }
    let rec = record(h, o + 0x100);
    let inst = h.read_u64(o + 0x58) & !1;
    let target = h.f828a40(0xb3cc94, inst, rsp + 0x50, data);
    let unit = h.read_u64(o + 0xf8);
    h.fb3b9c0(0xb3ccb8, rsp + 0xa0, rec + 0xf0, unit, o + 0x58, target);
    let held = h.read_u64(rsp + 0x58);
    release(h, held, 0xb3ccdf);
    let rec = record(h, o + 0x100);
    let inst = h.read_u64(o + 0x58) & !1;
    let target = h.f828a40(0xb3cd15, inst, rsp + 0x78, rec + 0x78);
    let r = h.virtual_call(0xb3cd1d, o, 0, &[target]) as u32;
    let held = h.read_u64(rsp + 0x80);
    release(h, held, 0xb3cd48);
    h.fb3d7d0(0xb3cd50, o);
    r == 0
}

/// `0xb3cda0(object, target)`: 1 without a catalog handle. The target into `+0x60`; `+0x50 |= 0x10`, `+0xdc..+0xec`
/// cleared; the instance's target of the record's `+0x10` (`0x828a40`) held; a copy of `target` (`0x63f3b0` with
/// `0x63d5c0` of the instance's `+0x50 + 0x238`). The unit's mover (`+0x1d0`): its virtual `+8`; with `+0x50 & 1`
/// its `+0xf8` and not `+0x108`: 1. The unit's `+0x3b &= !1`, `+0x1e0 = 0`. The record's `+0x80` kind
/// ([`BEGIN_KINDS`]) sets the copy's point (`0x63dc00`, `0x68fef0`); into `+0x88`; with the catalog's `+0x130` bit 0
/// its height: the ground layer's (`+0x1d8`'s `+0x98`, else 2) bilinear height at its point plus the unit's record
/// `+0x14c` and `0x993c20` (`0x68fef0`). Into `+0xb0`; `0xa22400`; with `+0x50 & 1` `0xa22360`, else `0xa222f0` and
/// (no mover, or its virtual `+0xb8` false) the unit faced to the target (`0x2e7f80`, `0x998a60`). The `+0x88`
/// target's unit `0x9961d0`; the unit's `+0xa3` (`0xb7c870` with `+0x50 & 1`, else 9); the mover's virtuals `+0x138`,
/// `+0x130`, `+0x140`. `+0xec = 0x978080()`, `+0x50 |= 1`, bit 1 by `0xc57280`; the unit's move target
/// (`0xb7ff30` with the record's `+0x108`, flags 4). Far (the catalog's `+0x130` bit 13, or squared distance above
/// `[0x2f72ca8]`): the virtual `+0x50`'s result; near: the virtual `+0x10` (the `+0x88` target, `+0x50` bits 1 and 4,
/// `+0xdc`) into the virtual `+0x58(.., 2)`; 1 → `0xb3b280` and 1, else 0.
pub fn object_begin<H: ObjectHost>(h: &mut H, o: u64, target: u64) -> u32 {
    let rsp = h.local(0x150);
    let rbp = rsp + 0xc9;
    h.write_u32(rbp + 0x77, 0);
    if h.read_u64(o + 0x100) & !0x1f == 0 {
        return 1;
    }
    if target != o + 0x60 {
        copy_target(h, o + 0x60, target, 0xb3ce0c);
    }
    let v = h.read_u32(o + 0x50);
    h.write_u32(o + 0x50, v | 0x10);
    let inst_at = o + 0x58;
    h.write_u64(o + 0xdc, 0);
    h.write_u64(o + 0xe4, 0);
    let alone = h.read_u8(o + 0x50) & 1;
    h.write_u8(rbp + 0x67, alone);
    let rec = record(h, o + 0x100);
    let inst = h.read_u64(inst_at) & !1;
    let got = rbp - 1;
    h.f828a40(0xb3ce7a, inst, got, rec + 0x10);
    let t = rsp + 0x38;
    let id = h.read_u32(target);
    h.write_u32(t, id);
    h.f645c50(0xb3ce8e, t + 8, target + 8);
    let v = h.read_u16(target + 0x20);
    h.write_u16(t + 0x20, v);
    let v = h.read_u8(target + 0x22);
    h.write_u8(t + 0x22, v);
    let inst = h.read_u64(inst_at) & !1;
    let x = h.read_u64(inst + 0x50) + 0x238;
    let b = h.f63d5c0(0xb3ceb4, x);
    h.f63f3b0(0xb3cec4, t, b, 0);
    let unit = h.read_u64(o + 0xf8);
    let mover = h.read_u64(unit + 0x1d0);
    if mover != 0 {
        if alone == 0 {
            h.virtual_call(0xb3cee5, mover, 8, &[]);
        } else if h.virtual_call(0xb3cf49, mover, 0xf8, &[]) as u8 != 0
            && h.virtual_call(0xb3cf59, mover, 0x108, &[]) as u8 == 0
        {
            return begin_end(h, rsp, rbp, 1);
        }
    }
    let unit = h.read_u64(o + 0xf8);
    let v = h.read_u8(unit + 0x3b);
    h.write_u8(unit + 0x3b, v & 0xfe);
    let unit = h.read_u64(o + 0xf8);
    h.write_u8(unit + 0x1e0, 0);
    let rec = record(h, o + 0x100);
    let kind = h.read_u32(rec + 0x80) as i32 as i64 as u64;
    if BEGIN_KINDS.get(kind as usize).is_some_and(|&k| k == 1) {
        let p = h.f63dc00(0xb3cf75, t, rbp - 0x29);
        h.f68fef0(0xb3cf82, t, p);
    }
    let kept = o + 0x88;
    copy_target(h, kept, t, 0xb3cfa9);
    let cat = h.read_u64(o + 0x100) & !0x1f;
    if h.read_u8(cat + 0x130) & 1 != 0 {
        let unit = h.read_u64(o + 0xf8);
        let c = h.read_u64(unit + 0x1d8) & !0x1f;
        let layer = if c != 0 { h.read_u32(c + 0x98) } else { 2 };
        let at = h.global(GROUND_AT);
        let g = h.read_u64(at);
        let g = if g != 0 { g } else { h.global(GROUND) };
        let p = h.f63e130(0xb3d016, t, rbp - 0x49);
        let grid = (layer as u64).wrapping_mul(LAYER_BYTES).wrapping_add(g);
        let (x, y) = (h.read_u32(p), h.read_u32(p + 4));
        let cell = |h: &mut H, v: u32, lo: u64, hi: u64| {
            let max = h.read_u32(grid + hi).wrapping_sub(h.read_u32(grid + lo)).wrapping_add(-2i32 as u32) as i32;
            let c = v as i32 >> 12;
            if c < 0 { 0 } else if c > max { max } else { c }
        };
        let cx = cell(h, x, 0, 8);
        let cy = cell(h, y, 4, 0xc);
        let idx = (cy as i64 * 0x101 + cx as i64) as u64;
        let word = |h: &mut H, at: u64| (h.read_u16(at) as i16 as i32) << 4;
        let h00 = word(h, grid.wrapping_add(idx * 2) + 0x10);
        let row = grid.wrapping_add(idx * 2);
        let fx = x.wrapping_sub((cx as u32) << 12) as i32 as i64;
        let h10 = word(h, row + 0x12);
        let fy = y.wrapping_sub((cy as u32) << 12) as i32 as i64;
        let a = ((((h10.wrapping_sub(h00)) as i64 * fx) >> 12) as i32).wrapping_add(h00);
        let h11 = word(h, row + 0x214);
        let h01 = word(h, row + 0x212);
        let b = (((h11.wrapping_sub(h01)) as i64 * fx) >> 12) as i32;
        let e = h01.wrapping_add(b.wrapping_sub(a));
        let z = (((fy * e as i64) >> 12) as i32).wrapping_add(a) as u32;
        let unit = h.read_u64(o + 0xf8);
        let off = if h.read_u8(unit + 0x3a) & 2 != 0 { 0x20 } else { 0x18 };
        let urec = h.read_u64(unit + off) & !0x1f;
        let r = h.f993c20(0xb3d10d, unit, rbp + 0x7f);
        let top = h.read_u32(urec + 0x14c).wrapping_add(h.read_u32(r)).wrapping_add(z);
        let p = h.f63e130(0xb3d125, t, rbp - 0x41);
        let q = rbp - 0x69;
        h.write_u32(q + 8, top);
        let (px, py) = (h.read_u32(p), h.read_u32(p + 4));
        h.write_u32(q, px);
        h.write_u32(q + 4, py);
        h.f68fef0(0xb3d141, t, q);
    }
    copy_target(h, o + 0xb0, t, 0xb3d16a);
    let inst = h.read_u64(inst_at) & !1;
    h.fa22400(0xb3d18e, inst, got, t);
    let inst = h.read_u64(inst_at) & !1;
    let index = h.global(POINT_INDEX);
    let index = h.read_u32(index) as usize;
    if alone != 0 {
        h.fa22360(0xb3d1a4, inst, t);
    } else {
        h.fa222f0(0xb3d1ae, inst);
        if mover == 0 || h.virtual_call(0xb3d1bf, mover, 0xb8, &[]) as u8 == 0 {
            let unit = h.read_u64(o + 0xf8);
            let here = rsp + 0x30;
            h.write_u64(here, 0);
            if index < 16 {
                h.fpoint(BEGIN_RETS[0][index], POINT_GET[index], here, unit + 0x60);
            }
            let (x, y, z) = (h.read_u32(here), h.read_u32(here + 4), h.read_u32(unit + 0x68));
            let p = h.f63dc00(0xb3d2e0, t, rbp - 0x1d);
            let d = rbp - 0x5d;
            let (px, py, pz) = (h.read_u32(p), h.read_u32(p + 4), h.read_u32(p + 8));
            h.write_u32(d + 4, py.wrapping_sub(y));
            h.write_u32(d + 8, pz.wrapping_sub(z));
            h.write_u32(d, px.wrapping_sub(x));
            h.f2e7f80(0xb3d304, rbp - 0x39, d);
            let unit = h.read_u64(o + 0xf8);
            h.f998a60(0xb3d314, unit, rbp - 0x39);
        }
    }
    if (h.read_u8(kept + 0x20) >> 6) & 1 != 0 {
        let u = h.f63f2d0(0xb3d330, kept);
        if u != 0 {
            let inst = h.read_u64(inst_at) & !1;
            let x = h.read_u64(inst + 0x248);
            h.f9961d0(0xb3d34b, u, x);
        }
    }
    let state = if alone == 1 {
        let unit = h.read_u64(o + 0xf8);
        h.fb7c870(0xb3d35d, unit)
    } else {
        9
    };
    let unit = h.read_u64(o + 0xf8);
    h.write_u8(unit + 0xa3, state);
    if mover != 0 {
        let (free, call) = if alone == 1 {
            let r = h.virtual_call(0xb3d392, mover, 0x138, &[rbp - 0x51]);
            (true, h.read_u64(r) & !1 == 0)
        } else {
            (false, true)
        };
        if free {
            h.f9b2ea0(0xb3d3b6, rbp - 0x51);
        }
        if call {
            h.virtual_call(0xb3d3ca, mover, 0x130, &[o + 0x58]);
        }
        h.write_u8(rbp + 0x67, 0);
        h.virtual_call(0xb3d3de, mover, 0x140, &[rbp + 0x67]);
    }
    let v = h.f978080(0xb3d3e3);
    h.write_u32(o + 0xec, v);
    let f = h.read_u32(o + 0x50);
    h.write_u32(o + 0x50, f | 1);
    let ok = if (h.read_u8(t + 0x20) >> 5) & 1 != 0 {
        let unit = h.read_u64(o + 0xf8);
        h.fc57280(0xb3d40b, unit, t)
    } else {
        true
    };
    let f = h.read_u32(o + 0x50);
    h.write_u32(o + 0x50, if ok { f | 2 } else { f & !2 });
    let rec = record(h, o + 0x100);
    let v = h.read_u32(rec + 0x108);
    let unit = h.read_u64(o + 0xf8);
    h.fb7ff30(0xb3d472, unit, t, v, v, 0, 4);
    let unit = h.read_u64(o + 0xf8);
    let here = rbp + 0x77;
    h.write_u64(here, 0);
    if index < 16 {
        h.fpoint(BEGIN_RETS[1][index], POINT_GET[index], here, unit + 0x60);
    }
    let (x, y, z) = (h.read_u32(here), h.read_u32(here + 4), h.read_u32(unit + 0x68));
    let p = h.f63dc00(0xb3d576, t, rbp - 0x11);
    let cat = h.read_u64(o + 0x100) & !0x1f;
    let dx = h.read_u32(p).wrapping_sub(x) as i32 as i64;
    let dy = h.read_u32(p + 4).wrapping_sub(y) as i32 as i64;
    let far = (h.read_u32(cat + 0x130) >> 0xd) & 1 != 0 || {
        let dz = h.read_u32(p + 8).wrapping_sub(z) as i32 as i64;
        let near = h.global(NEAR);
        ((dx * dx + dy * dy + dz * dz) as u64) > h.read_u64(near)
    };
    let result = if far {
        h.virtual_call(0xb3d61b, o, 0x50, &[]) as u32
    } else {
        let f = h.read_u32(o + 0x50);
        let r = h.virtual_call(0xb3d5f5, o, 0x10, &[kept, ((f >> 1) & 1) as u64, ((f >> 4) & 1) as u64, o + 0xdc]);
        let r = h.virtual_call(0xb3d604, o, 0x58, &[r as u8 as u64, 2]);
        if r as u32 == 1 {
            h.fb3b280(0xb3d610, o);
            1
        } else {
            0
        }
    };
    begin_end(h, rsp, rbp, result)
}

/// [`object_begin`]'s end: the copy's handle and the held target's let go.
fn begin_end<H: ObjectHost>(h: &mut H, rsp: u64, rbp: u64, result: u32) -> u32 {
    let held = h.read_u64(rsp + 0x40);
    release(h, held, 0xb3d65a);
    let held = h.read_u64(rbp + 7);
    release(h, held, 0xb3d67c);
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const UNIT: u64 = 0x10_0000;
    const OBJ: u64 = 0x20_0000;
    const INST_AT: u64 = 0x30_0000;
    const INST: u64 = 0x31_0000;
    const CAT: u64 = 0x40_0000;
    const DATA: u64 = 0x41_0000;
    const REC: u64 = 0x42_0000;
    const MOVER: u64 = 0x50_0000;
    const LINK: u64 = 0x70_0000;

    /// The recorder: byte memory (0 unless written or set here); the object's virtual `+0` runs [`object_begin`] in
    /// place; virtual calls are recorded when the trace has them (others are on their caller's page).
    pub(crate) struct Objects {
        pub r: Recorder,
        mem: HashMap<u64, u8>,
        locals: u64,
    }

    impl Objects {
        pub fn new(run: &Run) -> Self {
            let mut h = Objects { r: Recorder::new(run), mem: HashMap::new(), locals: 0x1000_0000 };
            h.put(OBJ + 0x100, 8, CAT);
            h.put(CAT + 0x70, 8, DATA);
            h.put(DATA, 8, REC);
            h.put(OBJ + 0xf8, 8, UNIT);
            h.put(OBJ + 0x58, 8, INST);
            h.put(INST_AT, 8, INST);
            h.put(REC + 0x50, 4, 0xffff_ffff);
            h.put(UNIT + 0x1d0, 8, MOVER);
            h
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
    }

    impl ObjectHost for Objects {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.read_u32(at) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            if at == CAT + 0x130 {
                return self.read_u32(at) as u16;
            }
            self.get(at, 2) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            if at == CAT + 0x130 {
                // bit 13 (the far step) when its virtual +0x50 follows
                return if self.r.next_is(0xb3d61b) { 0x2000 } else { 0 };
            }
            if at == POINT_INDEX as u64 {
                return 14;
            }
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
            if object == OBJ && offset == 0 {
                return object_begin(self, object, args[0]) as u64;
            }
            if self.r.next_is(ret) {
                self.r.virtual_call(ret);
            }
            // the mover's +0xb8: true unless the unit is faced (its point get follows)
            (offset == 0xb8 && !self.r.next_is(BEGIN_RETS[0][14])) as u64
        }
        fn fpoint(&mut self, ret: u32, target: u32, _: u64, _: u64) {
            self.r.call(ret, target);
        }
        fn f201a3a0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x201a3a0);
        }
        fn f2f7bf0(&mut self, ret: u32, _: u64, _: u64, _: u32, _: u64, _: u64) {
            self.r.call(ret, 0x2f7bf0);
        }
        fn f2f8330(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x2f8330);
        }
        fn f2f7c20(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x2f7c20);
        }
        fn fb77f60(&mut self, ret: u32, s: u64, _: u64) -> u64 {
            self.r.call(ret, 0xb77f60);
            s
        }
        fn f280b70(&mut self, ret: u32, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0x280b70);
        }
        fn f2819e0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x2819e0);
        }
        fn f5e4ed0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x5e4ed0);
        }
        fn f2f7fe0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x2f7fe0);
        }
        fn f280220(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x280220);
        }
        fn f201f580(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x201f580);
            0
        }
        fn f5e54b0(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x5e54b0);
            0
        }
        fn f63f900(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0x63f900);
            0
        }
        fn fb3b780(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb3b780);
        }
        fn fb3de10(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb3de10);
        }
        fn fb3d740(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xb3d740);
            OBJ
        }
        fn fb3dcd0(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb3dcd0);
            true
        }
        fn fb87ef0(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xb87ef0);
            MOVER
        }
        fn f9b9870(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0x9b9870);
        }
        fn f30c740(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x30c740);
        }
        fn fb3ca40(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb3ca40);
            false
        }
        fn f993040(&mut self, ret: u32) -> u64 {
            self.r.call(ret, 0x993040);
            0
        }
        fn f994ea0(&mut self, ret: u32) -> bool {
            self.r.call(ret, 0x994ea0);
            self.next().is_some_and(|c| c.1 == 0x999160)
        }
        fn f999160(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x999160);
        }
        fn f9b3010(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b3010);
        }
        fn fb22730(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xb22730);
        }
        fn f828fd0(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0x828fd0);
            self.next().is_some_and(|c| c.1 == 0x8297f0) as u64
        }
        fn f8297f0(&mut self, ret: u32, _: u32) -> u32 {
            self.r.call(ret, 0x8297f0);
            0
        }
        fn fa23e80(&mut self, ret: u32, _: u64, _: u32) -> u64 {
            self.r.call(ret, 0xa23e80);
            0
        }
        fn fa20a50(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa20a50);
            out
        }
        fn f828a40(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0x828a40);
            // the target's +0x20 bits 6 (its unit, 0x63f2d0) and 5 (0xc57280)
            self.put(out + 0x20, 2, 0x60);
            out
        }
        fn f980a50(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0x980a50);
        }
        fn f998810(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x998810);
        }
        fn f998a60(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x998a60);
        }
        fn fb3b9c0(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb3b9c0);
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn fb3d7d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb3d7d0);
        }
        fn f6474b0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x6474b0);
        }
        fn f645c50(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x645c50);
        }
        fn f63d5c0(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0x63d5c0);
            0
        }
        fn f63f3b0(&mut self, ret: u32, _: u64, _: u8, _: u32) {
            self.r.call(ret, 0x63f3b0);
        }
        fn f63dc00(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63dc00);
            out
        }
        fn f63e130(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63e130);
            out
        }
        fn f68fef0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x68fef0);
        }
        fn f63f2d0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x63f2d0);
            self.next().is_some_and(|c| c.1 == 0x9961d0) as u64
        }
        fn f993c20(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x993c20);
            out
        }
        fn fa22400(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa22400);
        }
        fn fa22360(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa22360);
        }
        fn fa222f0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa222f0);
        }
        fn f2e7f80(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x2e7f80);
        }
        fn f9961d0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9961d0);
        }
        fn fb7c870(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0xb7c870);
            9
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        fn f978080(&mut self, ret: u32) -> u32 {
            self.r.call(ret, 0x978080);
            0
        }
        fn fc57280(&mut self, ret: u32, _: u64, _: u64) -> bool {
            self.r.call(ret, 0xc57280);
            false
        }
        fn fb7ff30(&mut self, ret: u32, _: u64, _: u64, _: u32, _: u32, _: u32, _: u32) -> u8 {
            self.r.call(ret, 0xb7ff30);
            0
        }
        fn fb3b280(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb3b280);
        }
    }

    pub(crate) fn check_object_start(run: &Run) {
        let mut h = Objects::new(run);
        let link = if h.r.traced.iter().any(|c| c.0 == 0xb7efb8) { LINK } else { 0 };
        object_start(&mut h, UNIT, INST_AT, link);
        h.r.check();
    }

    pub(crate) fn check_object_launch(run: &Run) {
        let mut h = Objects::new(run);
        object_launch(&mut h, OBJ);
        h.r.check();
    }

    #[test]
    fn objects_in_the_trace_format() {
        check_object_start(&parse(
            "call 1 0 b7e790 c4cdba b7ef65:63f900 b7ef86:b3d740 b7efa0:b3dcd0 b7efb8:b87ef0 b7f289:9b9870 \
             b7f2fb:b3ca40 b7f300:993040 b7f30a:994ea0 b7f326:9b9870\n",
            None,
        )[0]);
        check_object_launch(&parse(
            "call 1 0 b3ca40 b7f2fb b3ca61:9b3010 b3cb72:828fd0 b3cb82:8297f0 b3cb8c:a23e80 b3cbb6:a20a50 \
             b3cc62:998810 b3cc94:828a40 b3ccb8:b3b9c0 b3cd15:828a40 b3ce0c:6474b0 b3ce7a:828a40 b3ce8e:645c50 \
             b3ceb4:63d5c0 b3cec4:63f3b0 b3cee5:c67210 b3cfa9:6474b0 b3d16a:6474b0 b3d18e:a22400 b3d1ae:a222f0 \
             b3d1bf:c67ef0 b3d2bb:316030 b3d2e0:63dc00 b3d304:2e7f80 b3d314:998a60 b3d330:63f2d0 b3d34b:9961d0 \
             b3d3ca:c6bc50 b3d3de:c6ceb0 b3d3e3:978080 b3d40b:c57280 b3d472:b7ff30 b3d553:316030 b3d576:63dc00 \
             b3d61b:b3e030 b3cd50:b3d7d0\n",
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
