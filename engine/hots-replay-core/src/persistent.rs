//! Persistents (Base98785): the start of a new one `0xb57a70` ([`start`], from the new persistent `0xb56130` of
//! `CEffectCreatePersistent`), the pass over all of them `0xb58a50` ([`pass`], from the unit pass `0x999550`) with the
//! step of one `0xb586b0` ([`step`]) and its end `0xb58510` ([`finish`]), the period effect `0xb56620`
//! ([`period_effect`]) and the period chain `0xb581f0` / `0xb583f0` ([`period_next`], [`period_run`]: each ends in a
//! jump to the other), the tests `0xb56100` ([`goes_on`]) and the list walk `0xb581b0` ([`list_next`]).
//!
//! A persistent: `+0` / `+8` list links (low bits: 1 = end, 2 = indirect), `+0x10` start time, `+0x14` flags (bit 0
//! the tracked units `+0x38`, bit 1 the tracked unit `+0x3c`, bit 2 ended), `+0x18` context, `+0x20` the effect's
//! catalog handle (low 5 bits: level), `+0x28` time left in the period, `+0x2c` periods run, `+0x30` periods to
//! run, `+0x34` state (0 initial, 1 periodic, 2 expire, 3 final, 4 done), `+0x40`, `+0x44`, the three targets
//! `+0x48` / `+0x70` / `+0x98` (0x28 bytes: id, handle `+8`, `+0x20` u16, `+0x22` u8) with their kinds
//! `+0xc0..+0xc2` and `+0xc4..+0xcc`, three random streams `+0xf0` / `+0x114` / `+0x138` (RNG stream 7 seeds), the
//! offset `+0x15c` / `+0x160`. The effect's record (`[handle & ~0x1f] + 0x70`, by level): `+0x78` initial delay,
//! `+0x80`.. the initial effect, `+0x94` / `+0x98` the expire delay, `+0x98`.. the effects by state, `+0x100` /
//! `+0x108` the periodic effects, `+0x208` / `+0x210` the periodic offsets, `+0x510` / `+0x518` the periods.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`; `0xb581b0` and `0xb56100` have no unwind entry, read as
//! raw bytes).

/// Images globals: the list head of all persistents, the stand-in catalog id `0xb504f0` gets, the ids `0xa225b0`
/// gets on the start / expire / done / period events, the ids `0xa224e0` gets on removal, the pool.
pub const LIST_HEAD: u32 = 0x3761298;
pub const NO_ID: u32 = 0x263ff08;
pub const EVENT_START: u32 = 0x3761330;
pub const EVENT_EXPIRE: u32 = 0x3761388;
pub const EVENT_DONE: u32 = 0x37612a0;
pub const EVENT_PERIOD: u32 = 0x3761358;
pub const EVENT_REMOVED: u32 = 0x37612c8;
pub const POOL: u32 = 0x37612f0;
/// The result of a run that did not happen (`out + 0x10`).
pub const NO_RUN: u32 = 0x3364ad0;
/// The RNG stream of the persistents.
pub const STREAM: u32 = 7;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it. `enter` / `leave`: the ported functions entered and left (empty in the engine).
pub trait PersistentHost {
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
    fn enter(&mut self, _func: u32) {}
    fn leave(&mut self) {}
    /// `0x16046d0(object)`: a catalog object whose count dropped to 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// `0x9b3010(dst, src)`: a context copied.
    fn f9b3010(&mut self, ret: u32, dst: u64, src: u64);
    /// `0xb31a90(dst, src)`: a catalog handle copied.
    fn fb31a90(&mut self, ret: u32, dst: u64, src: u64);
    /// `0x71bce0(field, ctx)`: a value of the catalog field in the context.
    fn f71bce0(&mut self, ret: u32, field: u64, ctx: u64) -> u32;
    /// `0xb61e60(stream)`: the RNG stream's state.
    fn fb61e60(&mut self, ret: u32, stream: u32) -> u64;
    /// `0x1f1cf40(state)`: a draw.
    fn f1f1cf40(&mut self, ret: u32, state: u64) -> u32;
    /// `0x1f227e0(stream)`: a random stream seeded.
    fn f1f227e0(&mut self, ret: u32, stream: u64);
    /// `0x1f22a00(stream, count, state)`: an index below `count`.
    fn f1f22a00(&mut self, ret: u32, stream: u64, count: u32, state: u64) -> u32;
    /// `0xb504f0(out, ctx, field, &default)`.
    fn fb504f0(&mut self, ret: u32, out: u64, ctx: u64, field: u64, default: u64);
    /// `0xa1f590(out, ctx, field, kind_at, value_at)`: a target; the address of the result.
    fn fa1f590(&mut self, ret: u32, out: u64, ctx: u64, field: u64, kind_at: u64, value_at: u64) -> u64;
    /// `0xa20230(ctx, out, field, kind_at, value_at)`: a target; the address of the result.
    fn fa20230(&mut self, ret: u32, ctx: u64, out: u64, field: u64, kind_at: u64, value_at: u64) -> u64;
    /// `0x6474b0(dst, src)`: a handle assigned.
    fn f6474b0(&mut self, ret: u32, dst: u64, src: u64);
    /// `0x645c50(dst, src)`: a handle copied.
    fn f645c50(&mut self, ret: u32, dst: u64, src: u64);
    /// `0x63e130(target, out)`: the target's point; the address of the result.
    fn f63e130(&mut self, ret: u32, target: u64, out: u64) -> u64;
    /// `0xb56000(persistent)`, `0xb58bc0(persistent)` (true: a target changed).
    fn fb56000(&mut self, ret: u32, p: u64);
    fn fb58bc0(&mut self, ret: u32, p: u64) -> bool;
    /// `0x1ce61e0(at)`, `0x1ce7d70(at)`, `0x1ce7de0(x)`, `0x1ce5d60(at)`.
    fn f1ce61e0(&mut self, ret: u32, at: u64);
    fn f1ce7d70(&mut self, ret: u32, at: u64) -> u64;
    fn f1ce7de0(&mut self, ret: u32, x: u64);
    fn f1ce5d60(&mut self, ret: u32, at: u64);
    /// `0x1ce5e90(a, b, handle_at)`, `0x1ce6010(ctx_at, handle_at)`.
    fn f1ce5e90(&mut self, ret: u32, a: u64, b: u64, handle_at: u64) -> u64;
    fn f1ce6010(&mut self, ret: u32, ctx_at: u64, handle_at: u64) -> u64;
    /// `0xaec630()`.
    fn faec630(&mut self, ret: u32) -> u64;
    /// `0x63d5c0(at)`.
    fn f63d5c0(&mut self, ret: u32, at: u64) -> u8;
    /// `0xaebd30(..)` / `0xaec220(..)`: thirteen arguments each (see [`start`]).
    fn faebd30(&mut self, ret: u32, args: &[u64; 13]);
    fn faec220(&mut self, ret: u32, args: &[u64; 13]);
    /// `0xb22730(at, &value)`.
    fn fb22730(&mut self, ret: u32, at: u64, value_at: u64);
    /// `0x63dc00(target, out)`: the address of the result.
    fn f63dc00(&mut self, ret: u32, target: u64, out: u64) -> u64;
    /// `0xa225b0(ctx, event, x)`, `0xa224e0(ctx, event, field)`.
    fn fa225b0(&mut self, ret: u32, ctx: u64, event: u64, x: u64);
    fn fa224e0(&mut self, ret: u32, ctx: u64, event: u64, field: u64);
    /// `0xb4fbe0(at)`.
    fn fb4fbe0(&mut self, ret: u32, at: u64);
    /// `0x5f20d0(field)`, `0x5f1510(field)`: the catalog link is empty.
    fn f5f20d0(&mut self, ret: u32, field: u64) -> bool;
    fn f5f1510(&mut self, ret: u32, field: u64) -> bool;
    /// `0xa24540(out, ctx_at)`, `0xa256e0(out, field, from)`.
    fn fa24540(&mut self, ret: u32, out: u64, ctx_at: u64);
    fn fa256e0(&mut self, ret: u32, out: u64, field: u64, from: u64);
    /// `0x646570(x)`, `0x1a21c20(x, bytes)`.
    fn f646570(&mut self, ret: u32, x: u64);
    fn f1a21c20(&mut self, ret: u32, x: u64, bytes: u32);
    /// `0x9b30b0(at, flag)`, `0x9b2ea0(at)` (an instance released), `0x9b2e40(at, flag)`, `0x9b2f70(at, from)`.
    fn f9b30b0(&mut self, ret: u32, at: u64, flag: u8);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    fn f9b2e40(&mut self, ret: u32, at: u64, flag: u8);
    fn f9b2f70(&mut self, ret: u32, at: u64, from: u64);
    /// `0xb56620(persistent, out)`: [`period_effect`] (other pages).
    fn fb56620(&mut self, _ret: u32, p: u64, out: u64)
    where
        Self: Sized,
    {
        period_effect(self, p, out);
    }
    /// `0xb56100(persistent)`: [`goes_on`] (another page).
    fn fb56100(&mut self, _ret: u32, p: u64) -> bool
    where
        Self: Sized,
    {
        goes_on(self, p)
    }
    /// `0x980420()`: the game time.
    fn f980420(&mut self, ret: u32) -> u32;
    /// `0xa21cf0(ctx, kind_at, value_at, target)`.
    fn fa21cf0(&mut self, ret: u32, ctx: u64, kind_at: u64, value_at: u64, target: u64);
    /// `0xb56cb0(persistent, out, field)`: the address of the result.
    fn fb56cb0(&mut self, ret: u32, p: u64, out: u64, field: u64) -> u64;
    /// `0xa1e580(ctx, out, 0)`: an instance; the address of the result.
    fn fa1e580(&mut self, ret: u32, ctx: u64, out: u64, n: u64) -> u64;
    /// `0xb2f150(out, field, &instance)`: the effect run ([`crate::effect_run`]).
    fn fb2f150(&mut self, ret: u32, out: u64, field: u64, instance_at: u64);
    /// `0xb22470(at)`, `0xb22270(at)`, `0xb22ae0(at)`.
    fn fb22470(&mut self, ret: u32, at: u64) -> bool;
    fn fb22270(&mut self, ret: u32, at: u64) -> u64;
    fn fb22ae0(&mut self, ret: u32, at: u64);
    /// `0xa23d80(ctx, field)`, `0xb17a60(x, out)`: the step's time; the address of the result.
    fn fa23d80(&mut self, ret: u32, ctx: u64, field: u64) -> u64;
    fn fb17a60(&mut self, ret: u32, x: u64, out: u64) -> u64;
    /// `0xaeb540(at)`, `0xaeb460(x)` (a jump).
    fn faeb540(&mut self, ret: u32, at: u64) -> u64;
    fn faeb460(&mut self, ret: u32, x: u64);
    /// `0xb55f00(persistent, 0)`, `0x1f1eb90(pool, persistent)`.
    fn fb55f00(&mut self, ret: u32, p: u64, n: u32);
    fn f1f1eb90(&mut self, ret: u32, pool: u64, p: u64);
    /// `0x828a40(ctx, out, field)`, `0x63d6a0(x, out)`, `0x980a50(out, &target, a, b, c)`, `0x68fef0(dst, src)`.
    fn f828a40(&mut self, ret: u32, ctx: u64, out: u64, field: u64) -> u64;
    fn f63d6a0(&mut self, ret: u32, x: u64, out: u64) -> u64;
    fn f980a50(&mut self, ret: u32, out: u64, target: u64, a: u64, b: u64, c: u64);
    fn f68fef0(&mut self, ret: u32, dst: u64, src: u64);
    /// `0x9b2bb0(out, ctx, a, b, c, d)`, `0xa22660(instance, ctx)`, `0xb31990(instance, field, 0)`,
    /// `0xa23630(instance)`.
    fn f9b2bb0(&mut self, ret: u32, out: u64, ctx: u64, a: u8, b: u8, c: u8, d: u8);
    fn fa22660(&mut self, ret: u32, instance: u64, ctx: u64);
    fn fb31990(&mut self, ret: u32, instance: u64, field: u64, n: u64);
    fn fa23630(&mut self, ret: u32, instance: u64);
}

/// The level record of the catalog handle at `at` (`[[handle & ~0x1f] + 0x70] + level * 8`).
pub fn record<H: PersistentHost>(h: &mut H, at: u64) -> u64 {
    let handle = h.read_u64(at);
    let table = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(table + (handle & 0x1f) * 8)
}

/// The effect's catalog object (`[p + 0x20] & ~0x1f`).
fn object<H: PersistentHost>(h: &mut H, p: u64) -> u64 {
    h.read_u64(p + 0x20) & !0x1f
}

/// The context (`[p + 0x18] & ~1`).
fn context<H: PersistentHost>(h: &mut H, p: u64) -> u64 {
    h.read_u64(p + 0x18) & !1
}

/// A catalog handle released (`lock add [object + 0x78], -0x100`, `0x16046d0` at 0).
fn release<H: PersistentHost>(h: &mut H, handle: u64, ret: u32) {
    if handle >= 0x20 {
        let object = handle & !0x1f;
        let v = h.read_u32(object + 0x78).wrapping_sub(0x100);
        h.write_u32(object + 0x78, v);
        if v == 0 {
            h.f16046d0(ret, object);
        }
    }
}

/// A target assigned (`dst != src`: id, handle `+8` by `0x6474b0`, `+0x20` u16, `+0x22` u8).
fn assign_target<H: PersistentHost>(h: &mut H, dst: u64, src: u64, ret: u32) {
    if dst == src {
        return;
    }
    let id = h.read_u32(src);
    h.write_u32(dst, id);
    h.f6474b0(ret, dst + 8, src + 8);
    let w = h.read_u16(src + 0x20);
    h.write_u16(dst + 0x20, w);
    let b = h.read_u8(src + 0x22);
    h.write_u8(dst + 0x22, b);
}

/// The flags of the effect's object `+0x278`, bit `n`.
fn flag<H: PersistentHost>(h: &mut H, p: u64, n: u32) -> bool {
    let obj = object(h, p);
    (h.read_u32(obj + 0x278) >> n) & 1 != 0
}

/// `0xb581b0(link)`: the next node of a list link: `[link + 8]`, followed while its bit 1 is set; bit 0 = the end.
pub fn list_next<H: PersistentHost>(h: &mut H, link: u64) -> u64 {
    let mut x = link;
    loop {
        x = h.read_u64(x + 8);
        if x & 3 == 0 {
            return x;
        }
        if x & 1 != 0 {
            return 0;
        }
        x &= !3;
    }
}

/// A link's node: itself (no low bits), none (bit 0), else [`list_next`].
fn link_node<H: PersistentHost>(h: &mut H, link: u64) -> u64 {
    if link & 3 == 0 {
        link
    } else if link & 1 != 0 {
        0
    } else {
        list_next(h, link & !3)
    }
}

/// `0xb56100(p)`: more periods to run - the object's `+0x278` bit 8 (no end) or `+0x2c < +0x30`.
pub fn goes_on<H: PersistentHost>(h: &mut H, p: u64) -> bool {
    if flag(h, p, 8) {
        return true;
    }
    h.read_u32(p + 0x2c) < h.read_u32(p + 0x30)
}

/// The length of a period (`0xb581f0` / `0xb583f0`): with `+0x510` periods, the one picked by stream `+0x138`
/// (`0x1f22a00(+0x138, [obj + 0x2d0], stream 7)`) when the object's `+0x278` bit 7 is set, else `index % count`;
/// `+0x518 + 4 * i` of the record. 0 without periods.
fn period_length<H: PersistentHost>(h: &mut H, p: u64, index: u32, rets: (u32, u32)) -> u32 {
    let rec = record(h, p + 0x20);
    let count = h.read_u32(rec + 0x510);
    if count == 0 {
        return 0;
    }
    if flag(h, p, 7) {
        let obj = object(h, p);
        let n = h.read_u32(obj + 0x2d0);
        let state = h.fb61e60(rets.0, STREAM);
        let i = h.f1f22a00(rets.1, p + 0x138, n, state);
        let rec = record(h, p + 0x20);
        h.read_u32(rec + i as u64 * 4 + 0x518)
    } else {
        h.read_u32(rec + (index % count) as u64 * 4 + 0x518)
    }
}

/// The record's `+0xf8` effect at the persistent's context (`0xb581f0`, `0xb586b0`): when set and not empty
/// (`0x5f20d0`): `0xa24540(&v, p + 0x18)`, `v + 0x10 |= 6`, `0xa256e0(&out, rec + 0xf8, &v)`, `v + 8` freed
/// (`0x646570`, `0x1a21c20(.., 0x18)`), `0x9b30b0(&v, 0)`, `0x9b2ea0(&v)`; true when `out` is set.
fn final_effect<H: PersistentHost>(h: &mut H, p: u64, rets: &[u32; 7]) -> bool {
    let rec = record(h, p + 0x20);
    if h.read_u64(rec + 0xf8) == 0 || h.f5f20d0(rets[0], rec + 0xf8) {
        return false;
    }
    let rec = record(h, p + 0x20);
    let v = h.local(0x18);
    h.fa24540(rets[1], v, p + 0x18);
    let b = h.read_u8(v + 0x10);
    h.write_u8(v + 0x10, b | 6);
    let out = h.local(0x28);
    h.fa256e0(rets[2], out, rec + 0xf8, v);
    let x = h.read_u64(v + 8);
    if x != 0 {
        h.f646570(rets[3], x);
        h.f1a21c20(rets[4], x, 0x18);
    }
    h.f9b30b0(rets[5], v, 0);
    h.f9b2ea0(rets[6], v);
    h.read_u32(out) != 0
}

/// `0xb57a70(p, ctx_at, handle_at)`: a new persistent started. Context `+0x18` (`0x9b3010`) and handle `+0x20`
/// (`0xb31a90`) copied, `+0x28 = 0`, periods to run `+0x30` (`0x71bce0(rec + 0xd8, p + 0x18)`); three random streams
/// seeded from stream 7 (`0x1f1cf40` draw `r`: `+0x18 = (r * 0xffffffff) >> 32`, `+0x14 = 0`, `+0x1c` = the record's
/// `+0x100` / `+0x208` / `+0x510`; `0x1f227e0`); three catalog ids (`0xb504f0` of the handle's `+0x130` / `+0x1a8` /
/// `+0x210`); the three targets (`0xa1f590` / `0xa20230` ×2 of the object's `+0x130` / `+0x1a8` / `+0x210`) and the
/// offset of the third from the second (`0x63e130`); `0xb56000`, `0xb58bc0`; `+0x44` renewed (`0x1ce5e90` with the
/// object's `+0x280` when `+0x288` is set, else `0x1ce6010`); the search (`0xaec630`, `0xaebd30` / `0xaec220`) when the
/// record's `+0x718` or both `+0x724`, `+0x728` are set, its id into `+0x40`; flags from the object's `+0x278` (bit
/// 0: tracked units `0xb22730`, bit 1: tracked unit `+0x3c`, both by the context owner's `+0x124`); the start event
/// (`0xa225b0(ctx, 0x3761330, ..)`); then the initial delay (record `+0x78` > 0) or the initial effect at once
/// ([`period_effect`] and, unless done, [`period_next`]); the ids released (`0xb4fbe0`).
pub fn start<H: PersistentHost>(h: &mut H, p: u64, ctx_at: u64, handle_at: u64) {
    h.enter(0xb57a70);
    h.f9b3010(0xb57a9f, p + 0x18, ctx_at);
    h.fb31a90(0xb57aab, p + 0x20, handle_at);
    h.write_u32(p + 0x28, 0);
    let rec = record(h, handle_at);
    let n = h.f71bce0(0xb57ad7, rec + 0xd8, p + 0x18);
    h.write_u32(p + 0x30, n);
    for (field, stream, rets) in [
        (0x100u64, 0xf0u64, (0xb57b00u32, 0xb57b08u32, 0xb57b2eu32)),
        (0x208, 0x114, (0xb57b54, 0xb57b5c, 0xb57b7c)),
        (0x510, 0x138, (0xb57ba2, 0xb57baa, 0xb57bca)),
    ] {
        let rec = record(h, p + 0x20);
        let count = h.read_u32(rec + field);
        let state = h.fb61e60(rets.0, STREAM);
        let r = h.f1f1cf40(rets.1, state);
        let s = p + stream;
        h.write_u32(s + 0x1c, count);
        h.write_u32(s + 0x14, 0);
        h.write_u32(s + 0x18, ((r as u64 * 0xffff_ffff) >> 32) as u32);
        h.f1f227e0(rets.2, s);
    }
    let no_id = h.global(NO_ID);
    let ids = [h.local(0x10), h.local(0x10), h.local(0x10)];
    for (i, (field, ret)) in [(0x130u64, 0xb57bf8u32), (0x1a8, 0xb57c1f), (0x210, 0xb57c46)].into_iter().enumerate() {
        let default = h.local(0x10);
        h.write_u64(default, no_id);
        h.write_u64(default + 8, 0);
        let obj = h.read_u64(handle_at) & !0x1f;
        h.fb504f0(ret, ids[i], p + 0x18, obj + field, default);
    }
    let out = h.local(0x28);
    let obj = object(h, p);
    let t = h.fa1f590(0xb57c75, out, p + 0x18, obj + 0x130, p + 0xc0, p + 0xc4);
    assign_target(h, p + 0x48, t, 0xb57c92);
    let x = h.read_u64(out + 8);
    release(h, x, 0xb57cc1);
    for (field, target, kind, value, rets) in [
        (0x1a8u64, 0x70u64, 0xc1u64, 0xc8u64, (0xb57cf4u32, 0xb57d11u32, 0xb57d3cu32)),
        (0x210, 0x98, 0xc2, 0xcc, (0xb57d6f, 0xb57d90, 0xb57dc9)),
    ] {
        let obj = object(h, p);
        let ctx = context(h, p);
        let out = h.local(0x28);
        let t = h.fa20230(rets.0, ctx, out, obj + field, p + kind, p + value);
        assign_target(h, p + target, t, rets.1);
        let x = h.read_u64(out + 8);
        release(h, x, rets.2);
    }
    let a = h.local(8);
    let a = h.f63e130(0xb57dd5, p + 0x70, a);
    let b = h.local(8);
    let b = h.f63e130(0xb57de4, p + 0x98, b);
    let dx = h.read_u32(b).wrapping_sub(h.read_u32(a));
    let dy = h.read_u32(b + 4).wrapping_sub(h.read_u32(a + 4));
    h.write_u32(p + 0x15c, dx);
    h.write_u32(p + 0x160, dy);
    h.fb56000(0xb57e10, p);
    h.fb58bc0(0xb57e18, p);
    clear_44(h, p, (0xb57e2b, 0xb57e34, 0xb57e3c));
    let obj = object(h, p);
    let found = if h.read_u64(obj + 0x288) != 0 {
        let ctx = context(h, p);
        let owner = h.read_u64(ctx + 0x50);
        h.f1ce5e90(0xb57e7c, obj + 0x280, owner + 0x288, handle_at)
    } else {
        h.f1ce6010(0xb57e8a, p + 0x18, handle_at)
    };
    if found != 0 {
        let v = h.read_u32(found + 8);
        h.write_u32(p + 0x44, v);
        h.f1ce5d60(0xb57e9e, p + 0x44);
    }
    let rec = record(h, p + 0x20);
    let obj = object(h, p);
    if h.read_u32(rec + 0x718) != 0 || (h.read_u32(rec + 0x724) != 0 && h.read_u32(rec + 0x728) != 0) {
        let flags = h.local(8);
        let b = h.read_u8(obj + 0x27c);
        h.write_u8(flags, b | 0x10);
        let search = h.faec630(0xb57eef);
        if search != 0 {
            let obj = object(h, p);
            let rec = record(h, p + 0x20);
            let owner_ctx = h.read_u64(ctx_at) & !1;
            let owner = h.read_u64(owner_ctx + 0x50);
            let (lo, hi) = (h.local(4), h.local(4));
            h.write_u32(lo, 0);
            h.write_u32(hi, 0);
            let explicit = h.read_u32(rec + 0x718) != 0;
            let rets = if explicit { (0xb57f62, 0xb57f7a, 0xb57fe9) } else { (0xb58008, 0xb58020, 0xb5808b) };
            let shift = h.f63d5c0(rets.0, owner + 0x238);
            let mask = 1u32 << (shift & 31);
            let player = h.f63d5c0(rets.1, owner + 0x238);
            let tail = [obj + 0x2a8, obj + 0x2b8, flags, h.read_u32(rec + 0x738) as u64, player as u64, mask as u64, lo];
            if explicit {
                let args = [search, handle_at, h.read_u32(rec + 0x71c) as u64, h.read_u32(rec + 0x720) as u64,
                            rec + 0x718, hi, tail[0], tail[1], tail[2], tail[3], tail[4], tail[5], tail[6]];
                h.faebd30(rets.2, &args);
            } else {
                let args = [search, handle_at, h.read_u32(rec + 0x720) as u64, rec + 0x724, rec + 0x728, hi,
                            tail[0], tail[1], tail[2], tail[3], tail[4], tail[5], tail[6]];
                h.faec220(rets.2, &args);
            }
            let id = h.read_u32(search);
            h.write_u32(p + 0x40, id);
        }
    }
    let obj = object(h, p);
    if h.read_u8(obj + 0x278) & 1 != 0 {
        let f = h.read_u32(p + 0x14);
        h.write_u32(p + 0x14, f | 1);
    } else if (h.read_u32(obj + 0x278) >> 1) & 1 != 0 {
        let f = h.read_u32(p + 0x14);
        h.write_u32(p + 0x14, f | 2);
    }
    if h.read_u8(p + 0x14) & 1 != 0 {
        let ctx = h.read_u64(ctx_at) & !1;
        let owner = h.read_u64(ctx + 0x50);
        let v = h.local(4);
        let id = h.read_u32(owner + 0x124);
        h.write_u32(v, id);
        h.fb22730(0xb580e9, p + 0x38, v);
    }
    if (h.read_u32(p + 0x14) >> 1) & 1 != 0 {
        let ctx = h.read_u64(ctx_at) & !1;
        let owner = h.read_u64(ctx + 0x50);
        let id = h.read_u32(owner + 0x124);
        h.write_u32(p + 0x3c, id);
    }
    let ctx = context(h, p);
    let tmp = h.local(0x10);
    let x = h.f63dc00(0xb5811a, handle_at, tmp);
    let event = h.global(EVENT_START);
    h.fa225b0(0xb5812c, ctx, event, x);
    let rec = record(h, p + 0x20);
    let delay = h.read_u32(rec + 0x78) as i32;
    if delay > 0 {
        h.write_u32(p + 0x28, delay as u32);
    } else {
        let out = h.local(0x20);
        h.fb56620(0xb5815b, p, out);
        if h.read_u32(p + 0x34) != 4 {
            period_next(h, p);
        }
    }
    h.fb4fbe0(0xb58172, ids[2]);
    h.fb4fbe0(0xb5817b, ids[1]);
    h.fb4fbe0(0xb58184, ids[0]);
    h.leave();
}

/// `+0x44` cleared (`0xb57a70`, `0xb58510`): unless 0 or -1, `0x1ce61e0`, `0x1ce7de0(0x1ce7d70(..))`, then 0.
fn clear_44<H: PersistentHost>(h: &mut H, p: u64, rets: (u32, u32, u32)) {
    let v = h.read_u32(p + 0x44);
    if v.wrapping_sub(1) <= 0xffff_fffd {
        h.f1ce61e0(rets.0, p + 0x44);
        let x = h.f1ce7d70(rets.1, p + 0x44);
        h.f1ce7de0(rets.2, x);
        h.write_u32(p + 0x44, 0);
    }
}

/// `0xb581f0(p)` then, by its jump, `0xb583f0` and back: the period chain from a period's end.
///
/// `0xb581f0`: when the periods are over (the object's `+0x278` bit 8 clear and `+0x2c >= +0x30`): state 2, the
/// expire event (`0xa225b0(ctx, 0x3761388, ..)`) when the record's `+0x94` > 0 and `+0x98` is not set, `+0x28` = the
/// record's `+0x94`. Otherwise state 1, `+0x28 +=` the period's length (by `+0x2c`), the record's `+0xf8` effect
/// (ended when it ran: `+0x14 |= 4`), else jump to `0xb583f0`.
///
/// `0xb583f0`: while `+0x28 <= 0`: [`period_effect`], `+0x2c += 1`; stop unless [`goes_on`]; `+0x28 +=` the length
/// of the period (at least `0x1000` with the object's `+0x278` bit 8). Then, unless `+0x28 > 0`, jump to `0xb581f0`.
pub fn period_next<H: PersistentHost>(h: &mut H, p: u64) {
    let mut at_next = true;
    loop {
        if at_next {
            h.enter(0xb581f0);
            let more = flag(h, p, 8) || h.read_u32(p + 0x2c) < h.read_u32(p + 0x30);
            if !more {
                h.write_u32(p + 0x34, 2);
                let rec = record(h, p + 0x20);
                let mut delay = h.read_u32(rec + 0x94);
                if (delay as i32) > 0 && h.read_u64(rec + 0x98) == 0 {
                    let ctx = context(h, p);
                    let tmp = h.local(0x10);
                    let x = h.f63dc00(0xb58269, p + 0x48, tmp);
                    let event = h.global(EVENT_EXPIRE);
                    h.fa225b0(0xb5827b, ctx, event, x);
                    delay = h.read_u32(rec + 0x94);
                }
                h.write_u32(p + 0x28, delay);
                h.leave();
                return;
            }
            h.write_u32(p + 0x34, 1);
            let index = h.read_u32(p + 0x2c);
            let len = period_length(h, p, index, (0xb582d5, 0xb582e6));
            let left = h.read_u32(p + 0x28);
            h.write_u32(p + 0x28, left.wrapping_add(len));
            if final_effect(h, p, &[0xb58349, 0xb58376, 0xb58391, 0xb583a3, 0xb583b0, 0xb583bc, 0xb583c6]) {
                let f = h.read_u32(p + 0x14);
                h.write_u32(p + 0x14, f | 4);
                h.leave();
                return;
            }
            h.leave();
            at_next = false;
        } else {
            if !period_run(h, p) {
                return;
            }
            at_next = true;
        }
    }
}

/// `0xb583f0(p)` without its jump back: true when it jumps to `0xb581f0` ([`period_next`]).
fn period_run<H: PersistentHost>(h: &mut H, p: u64) -> bool {
    h.enter(0xb583f0);
    if h.read_u32(p + 0x28) as i32 <= 0 {
        loop {
            let out = h.local(0x20);
            h.fb56620(0xb5841d, p, out);
            let index = h.read_u32(p + 0x2c).wrapping_add(1);
            h.write_u32(p + 0x2c, index);
            if !h.fb56100(0xb5842d, p) {
                break;
            }
            let mut len = period_length(h, p, index, (0xb58477, 0xb58488));
            if flag(h, p, 8) {
                len = (len as i32).max(0x1000) as u32;
            }
            let left = h.read_u32(p + 0x28);
            h.write_u32(p + 0x28, left.wrapping_add(len));
            if h.read_u32(p + 0x28) as i32 > 0 {
                break;
            }
        }
    }
    let again = h.read_u32(p + 0x28) as i32 <= 0;
    h.leave();
    again
}

/// [`period_run`] entered first (`0xb583f0` from `0xb586b0`).
pub fn period_run_first<H: PersistentHost>(h: &mut H, p: u64) {
    if period_run(h, p) {
        period_next(h, p);
    }
}

/// `0xb56620(p, out)`: the effect of the persistent's state run. By the state `+0x34`: 0 the record's `+0x80` with
/// target `+0x88`; 1 the periodic effect `+0x108 + 8 i` (`i` by stream `+0xf0` with the object's `+0x278` bit 5,
/// else `+0x2c % +0x100`; none without `+0x100`) with the periodic offset `+0x210 + 12 j` (stream `+0x114`, bit 6,
/// else `+0x2c % +0x208`), value `+0x2c + 1`; 2: `+0x98` / `+0xa8`, 3: `+0xa0` / `+0xb4`, 4: `+0xc0` / `+0xc8`,
/// value `+0x2c + 2`. An empty effect (`0x5f1510`) or another state: `out = {1, 0, [0x3364ad0], 0}`. Else the first
/// target (`+0x48`, moved by the offset when it is set: `0x63dc00`, `0x828a40`, `0x63d6a0`, `0x63e130` of both other
/// targets, `0x980a50`, `0x68fef0`), an instance (`0x9b2e40`) from the context or, with the object's `+0x278` bit 4,
/// a new one on the context owner's `+0x288` target (`0x9b2bb0`, `0xa22660`, `0xb31990`), `0xa1e580` / `0x9b2f70`;
/// its `+0x26c` raised, the target into `+0xa8`, `+0x267`, `0xa23630`, `+0x258` = the value, `+0x25a` = `i`; the run
/// `0xb2f150`; `+0x14 |= 4` by the object's `+0x278` bit 3 (a result) or 2 (none); `out` = the result.
pub fn period_effect<H: PersistentHost>(h: &mut H, p: u64, out: u64) {
    h.enter(0xb56620);
    let state = h.read_u32(p + 0x34);
    let link_at = h.local(8);
    let target = h.local(0x10);
    h.write_u64(link_at, 0);
    h.write_u64(target, 0);
    h.write_u32(target + 8, 0);
    let mut index: u32 = 0xffff;
    let mut link = 0u64;
    let value: u16;
    let count = h.read_u16(p + 0x2c);
    let fixed = |state| match state {
        0 => Some((0x80u64, 0x88u64)),
        2 => Some((0x98, 0xa8)),
        3 => Some((0xa0, 0xb4)),
        4 => Some((0xc0, 0xc8)),
        _ => None,
    };
    match state {
        1 => {
            value = count.wrapping_add(1);
            let rec = record(h, p + 0x20);
            let n = h.read_u32(rec + 0x100);
            if n != 0 {
                index = if flag(h, p, 5) {
                    let obj = object(h, p);
                    let m = h.read_u32(obj + 0x2c8);
                    let s = h.fb61e60(0xb567d0, STREAM);
                    h.f1f22a00(0xb567e1, p + 0xf0, m, s) & 0xffff
                } else {
                    h.read_u32(p + 0x2c) % n & 0xffff
                };
                let rec = record(h, p + 0x20);
                link = h.read_u64(rec + index as u64 * 8 + 0x108);
                h.write_u64(link_at, link);
            }
            let rec = record(h, p + 0x20);
            let n = h.read_u32(rec + 0x208);
            if n != 0 {
                let j = if flag(h, p, 6) {
                    let obj = object(h, p);
                    let m = h.read_u32(obj + 0x2cc);
                    let s = h.fb61e60(0xb56862, STREAM);
                    h.f1f22a00(0xb56873, p + 0x114, m, s) & 0xffff
                } else {
                    h.read_u32(p + 0x2c) % n
                };
                let rec = record(h, p + 0x20);
                let at = rec + (j as u64 + 0x2c) * 12;
                let v = h.read_u64(at);
                h.write_u64(target, v);
                let w = h.read_u32(at + 8);
                h.write_u32(target + 8, w);
            }
        }
        s if fixed(s).is_some() => {
            let (l, t) = fixed(s).unwrap();
            value = if s == 0 { 0 } else { count.wrapping_add(2) };
            let rec = record(h, p + 0x20);
            link = h.read_u64(rec + l);
            h.write_u64(link_at, link);
            let rec = record(h, p + 0x20);
            let v = h.read_u64(rec + t);
            h.write_u64(target, v);
            let w = h.read_u32(rec + t + 8);
            h.write_u32(target + 8, w);
        }
        _ => {
            no_run(h, out);
            h.leave();
            return;
        }
    }
    if link == 0 || h.f5f1510(0xb56917, link_at) {
        no_run(h, out);
        h.leave();
        return;
    }
    let first = h.local(0x28);
    let id = h.read_u32(p + 0x48);
    h.write_u32(first, id);
    h.f645c50(0xb56944, first + 8, p + 0x50);
    let w = h.read_u16(p + 0x68);
    h.write_u16(first + 0x20, w);
    let b = h.read_u8(p + 0x6a);
    h.write_u8(first + 0x22, b);
    let mut keep = h.read_u8(p + 0xc0);
    if h.read_u32(target) != 0 || h.read_u32(target + 4) != 0 || h.read_u32(target + 8) != 0 {
        let moved = h.local(0x28);
        h.f63dc00(0xb56986, first, moved);
        let rec = record(h, p + 0x20);
        let ctx = context(h, p);
        let tmp = h.local(0x10);
        let x = h.f828a40(0xb569b4, ctx, tmp, rec + 0x10);
        let tmp2 = h.local(8);
        let c = h.f63d6a0(0xb569c0, x, tmp2);
        let t1 = h.local(8);
        let d = h.f63e130(0xb569d3, p + 0x98, t1);
        let t2 = h.local(8);
        let e = h.f63e130(0xb569e3, p + 0x70, t2);
        h.f980a50(0xb569fc, moved, target, e, d, c);
        let x = h.read_u64(tmp + 8);
        release(h, x, 0xb56a16);
        h.f68fef0(0xb56a24, first, moved);
        keep = 0;
    }
    let instance_at = h.local(8);
    h.f9b2e40(0xb56a32, instance_at, 1);
    let obj = object(h, p);
    let ctx = context(h, p);
    if (h.read_u32(obj + 0x278) >> 4) & 1 != 0 {
        let owner = h.read_u64(ctx + 0x50);
        let c = h.local(0x28);
        let v = h.read_u32(owner + 0x288);
        h.write_u32(c, v);
        h.f645c50(0xb56a71, c + 8, owner + 0x290);
        let w = h.read_u16(owner + 0x2a8);
        h.write_u16(c + 0x20, w);
        let b = h.read_u8(owner + 0x2aa);
        h.write_u8(c + 0x22, b);
        let v = h.read_u32(owner + 0x2b0);
        h.write_u32(c + 0x28, v);
        let new_at = h.local(8);
        h.f9b2bb0(0xb56aae, new_at, c, 1, 1, 1, 0);
        let x = h.read_u64(c + 8);
        release(h, x, 0xb56ac8);
        let new = h.read_u64(new_at) & !1;
        let ctx = context(h, p);
        h.fa22660(0xb56ade, new, ctx);
        let ctx = context(h, p);
        let owner = h.read_u64(ctx + 0x50);
        let new = h.read_u64(new_at) & !1;
        h.fb31990(0xb56b02, new, owner + 0x288, 0);
        let new = h.read_u64(new_at) & !1;
        let tmp = h.local(8);
        let r = h.fa1e580(0xb56b18, new, tmp, 0);
        h.f9b2f70(0xb56b25, instance_at, r);
        h.f9b2ea0(0xb56b2f, tmp);
        h.f9b2ea0(0xb56b5b, new_at);
    } else {
        let tmp = h.local(8);
        let r = h.fa1e580(0xb56b45, ctx, tmp, 0);
        h.f9b2f70(0xb56b52, instance_at, r);
        h.f9b2ea0(0xb56b5b, tmp);
    }
    let inst = h.read_u64(instance_at) & !1;
    let n = h.read_u32(inst + 0x26c);
    h.write_u32(inst + 0x26c, n.wrapping_add(1));
    assign_target(h, inst + 0xa8, first, 0xb56b92);
    let keep = if h.read_u64(inst + 8) == 0 { 0 } else { keep };
    h.write_u8(inst + 0x267, keep);
    h.fa23630(0xb56bc5, inst);
    let inst = h.read_u64(instance_at) & !1;
    h.write_u16(inst + 0x258, value);
    let inst = h.read_u64(instance_at) & !1;
    h.write_u16(inst + 0x25a, index as u16);
    let result = h.local(0x20);
    h.fb2f150(0xb56bfb, result, link_at, instance_at);
    let obj = object(h, p);
    let flags = h.read_u32(obj + 0x278);
    let r = h.read_u32(result);
    let bit = if r != 0 { (flags >> 3) & 1 } else { (flags >> 2) & 1 };
    if bit != 0 {
        let f = h.read_u32(p + 0x14);
        h.write_u32(p + 0x14, f | 4);
    }
    h.write_u32(out, r);
    for k in [8u64, 0x10, 0x18] {
        let v = h.read_u64(result + k);
        h.write_u64(out + k, v);
    }
    h.f9b2ea0(0xb56c4e, instance_at);
    let x = h.read_u64(first + 8);
    release(h, x, 0xb56c73);
    h.leave();
}

/// `out = {1, 0, [0x3364ad0], 0}`: no run.
fn no_run<H: PersistentHost>(h: &mut H, out: u64) {
    h.write_u32(out, 1);
    let none = h.global(NO_RUN);
    let none = h.read_u64(none);
    h.write_u64(out + 0x10, none);
    h.write_u64(out + 8, 0);
    h.write_u64(out + 0x18, 0);
}

/// `0xb586b0(p)`: one persistent's step; true when it is over. Done (state 4) → over; not started yet (`+0x10` after
/// the game time `0x980420`) → not. The targets refreshed (`0xa21cf0` ×3), `0xb56000`; when a target changed
/// (`0xb58bc0`): the record's `+0x730` (`0xb56cb0`; a result ends it: `+0x14 |= 4`, the done event
/// `0xa225b0(ctx, 0x37612a0, ..)`) and the object's `+0x2a0` effect run (`0xa1e580`, `0xb2f150`). The record's
/// `+0xf8` effect (a result ends it). Over: ended (`+0x14` bit 2); the periods over and no time left; the tracked
/// units gone (`0xb22470`, bit 0) or the tracked unit gone (`0xb22270`, bit 1). Else the time left counts down
/// (`0xa23d80(ctx, obj + 0x198)`, `0xb17a60`); in state 0 at its end: the period event (record `+0x78` > 0 and
/// `+0x80` not set: `0xa225b0(ctx, 0x3761358, ..)`), [`period_effect`], unless done [`period_next`]; in another
/// state, unless the periods are over, `0xb583f0` ([`period_run_first`]).
pub fn step<H: PersistentHost>(h: &mut H, p: u64) -> bool {
    h.enter(0xb586b0);
    let over = step_body(h, p);
    h.leave();
    over
}

fn step_body<H: PersistentHost>(h: &mut H, p: u64) -> bool {
    if h.read_u32(p + 0x34) == 4 {
        return true;
    }
    let now = h.f980420(0xb586d6);
    if h.read_u32(p + 0x10) > now {
        return false;
    }
    for (kind, value, target, ret) in
        [(0xc0u64, 0xc4u64, 0x48u64, 0xb586feu32), (0xc1, 0xc8, 0x70, 0xb5871d), (0xc2, 0xcc, 0x98, 0xb5873f)]
    {
        let ctx = context(h, p);
        h.fa21cf0(ret, ctx, p + kind, p + value, p + target);
    }
    h.fb56000(0xb58747, p);
    let result = h.local(0x20);
    if h.fb58bc0(0, p) {
        let rec = record(h, p + 0x20);
        if h.read_u64(rec + 0x730) != 0 && !h.f5f20d0(0xb58780, rec + 0x730) {
            let rec = record(h, p + 0x20);
            let r = h.fb56cb0(0xb587b1, p, result, rec + 0x730);
            if h.read_u32(r) != 0 {
                let f = h.read_u32(p + 0x14);
                h.write_u32(p + 0x14, f | 4);
                let ctx = context(h, p);
                let tmp = h.local(0x10);
                let x = h.f63dc00(0xb587d0, p + 0x48, tmp);
                let event = h.global(EVENT_DONE);
                h.fa225b0(0xb587e2, ctx, event, x);
            }
        }
        let obj = object(h, p);
        if h.read_u64(obj + 0x2a0) != 0 && !h.f5f1510(0xb587fc, obj + 0x2a0) {
            let ctx = context(h, p);
            let inst = h.local(8);
            h.fa1e580(0xb58815, ctx, inst, 0);
            let obj = object(h, p);
            h.fb2f150(0xb58833, result, obj + 0x2a0, inst);
            h.f9b2ea0(0xb5883d, inst);
        }
    }
    if final_effect(h, p, &[0xb5886a, 0xb58897, 0xb588b2, 0xb588c4, 0xb588d1, 0xb588dd, 0xb588e7]) {
        let f = h.read_u32(p + 0x14);
        h.write_u32(p + 0x14, f | 4);
    }
    let flags = h.read_u32(p + 0x14);
    if (flags >> 2) & 1 != 0 {
        return true;
    }
    if !flag(h, p, 8) && h.read_u32(p + 0x2c) >= h.read_u32(p + 0x30) && h.read_u32(p + 0x28) as i32 <= 0 {
        return true;
    }
    if flags & 1 != 0 && !h.fb22470(0xb58938, p + 0x38) {
        return true;
    }
    if (h.read_u32(p + 0x14) >> 1) & 1 != 0 && h.fb22270(0xb58952, p + 0x3c) == 0 {
        return true;
    }
    let mut left = h.read_u32(p + 0x28);
    if left as i32 > 0 {
        let obj = object(h, p);
        let ctx = context(h, p);
        let x = h.fa23d80(0xb5897e, ctx, obj + 0x198);
        let tmp = h.local(8);
        let dt = h.fb17a60(0xb5898b, x, tmp);
        let dt = h.read_u32(dt);
        let v = h.read_u32(p + 0x28).wrapping_sub(dt);
        h.write_u32(p + 0x28, v);
        left = h.read_u32(p + 0x28);
    }
    if h.read_u32(p + 0x34) != 0 {
        if !flag(h, p, 8) && h.read_u32(p + 0x2c) >= h.read_u32(p + 0x30) {
            return false;
        }
        period_run_first(h, p);
        return false;
    }
    if left as i32 > 0 {
        return false;
    }
    let rec = record(h, p + 0x20);
    if h.read_u32(rec + 0x78) as i32 > 0 && h.read_u64(rec + 0x80) == 0 {
        let ctx = context(h, p);
        let tmp = h.local(0x10);
        let x = h.f63dc00(0xb589db, p + 0x48, tmp);
        let event = h.global(EVENT_PERIOD);
        h.fa225b0(0xb589ed, ctx, event, x);
    }
    h.fb56620(0xb589fa, p, result);
    if h.read_u32(p + 0x34) != 4 {
        period_next(h, p);
    }
    false
}

/// `0xb58510(p)`: a persistent over, unless done: `+0x44` cleared; state 2 (expire) when the periods are over, no
/// time is left, the tracked units / unit are there and it was not ended, else 3 (final); the tracked units
/// released (`0xb22ae0`, bit 0), the tracked unit cleared (bit 1); [`period_effect`] of that state and of state 4;
/// `0xaeb540(+0x40)`, with a result the jump `0xaeb460`.
pub fn finish<H: PersistentHost>(h: &mut H, p: u64) {
    h.enter(0xb58510);
    if h.read_u32(p + 0x34) == 4 {
        h.leave();
        return;
    }
    clear_44(h, p, (0xb5853e, 0xb58546, 0xb5854e));
    let mut expire = false;
    if !flag(h, p, 8) && h.read_u32(p + 0x2c) >= h.read_u32(p + 0x30) && h.read_u32(p + 0x28) as i32 <= 0 {
        let units_ok = h.read_u8(p + 0x14) & 1 == 0 || h.fb22470(0xb5858b, p + 0x38);
        if units_ok {
            let unit_ok = (h.read_u32(p + 0x14) >> 1) & 1 == 0 || h.fb22270(0xb585a3, p + 0x3c) != 0;
            if unit_ok && (h.read_u32(p + 0x14) >> 2) & 1 == 0 {
                expire = true;
            }
        }
    }
    if h.read_u8(p + 0x14) & 1 != 0 {
        h.fb22ae0(0xb585ce, p + 0x38);
    }
    if (h.read_u32(p + 0x14) >> 1) & 1 != 0 {
        h.write_u32(p + 0x3c, 0);
    }
    h.write_u32(p + 0x34, if expire { 2 } else { 3 });
    let out = h.local(0x20);
    h.fb56620(0xb58605, p, out);
    h.write_u32(p + 0x34, 4);
    h.fb56620(0xb58619, p, out);
    let x = h.faeb540(0xb58622, p + 0x40);
    if x != 0 {
        // the jump: the trace sees it at the return address of 0xb58510's call in 0xb58a50
        h.faeb460(0xb58ac5, x);
    }
    h.leave();
}

/// `0xb58a50()`: all persistents (the list at `0x3761298`): [`step`] each; an over one gets [`finish`] (unless done),
/// is unlinked, the removal event (`0xa224e0(ctx, 0x37612c8, obj + 0x130)`), `0xb55f00(p, 0)` and is freed to the
/// pool (`0x1f1eb90(0x37612f0, p)`).
pub fn pass<H: PersistentHost>(h: &mut H) {
    h.enter(0xb58a50);
    let head = h.global(LIST_HEAD);
    let first = h.read_u64(head);
    let mut node = if first & 3 != 0 {
        if first & 1 != 0 {
            h.leave();
            return;
        }
        list_next(h, first & !3)
    } else {
        first
    };
    while node != 0 {
        let p = node;
        if step(h, p) {
            if h.read_u32(p + 0x34) != 4 {
                finish(h, p);
            }
            let next_link = h.read_u64(p + 8);
            let next = link_node(h, next_link);
            let prev = h.read_u64(p);
            if prev != 0 {
                if prev & 1 != 0 && next_link & 1 != 0 {
                    let pa = prev & !3;
                    h.write_u64(pa + 8, 0);
                    h.write_u64(pa, 0);
                } else {
                    let pa = prev & !3;
                    h.write_u64(pa + 8, next_link);
                    let n = h.read_u64(p + 8) & !3;
                    let prev = h.read_u64(p);
                    h.write_u64(n, prev);
                }
                h.write_u64(p + 8, 0);
                h.write_u64(p, 0);
            }
            let obj = object(h, p);
            let ctx = context(h, p);
            let event = h.global(EVENT_REMOVED);
            h.fa224e0(0xb58b52, ctx, event, obj + 0x130);
            h.fb55f00(0xb58b5c, p, 0);
            let pool = h.global(POOL);
            h.f1f1eb90(0xb58b6b, pool, p);
            node = next;
        } else {
            let next_link = h.read_u64(p + 8);
            node = link_node(h, next_link);
        }
    }
    h.leave();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const P: u64 = 0x10_0000;
    const OBJ: u64 = 0x20_0000;
    const RECS: u64 = 0x30_0000;
    const REC: u64 = 0x40_0000;
    const CTX: u64 = 0x50_0000;
    const OWNER: u64 = 0x60_0000;
    const HANDLE_AT: u64 = 0x70_0000;
    const CTX_AT: u64 = 0x80_0000;
    const PREV: u64 = 0x90_0000;
    const FOUND: u64 = 0xa0_0000;
    const RESULT: u64 = 0xb0_0000;
    const DT: u64 = 0xc0_0000;
    const SEARCH: u64 = 0xd0_0000;

    /// Calls after which `0xb586b0` returned true (the end `0xb58510` or the removal).
    const OVER: [u32; 5] = [0xb5853e, 0xb5858b, 0xb585ce, 0xb58605, 0xb58b52];
    /// Calls of `0xb581f0` / `0xb583f0` and of the step's period end.
    const PERIODIC: [u32; 6] = [0xb5841d, 0xb58269, 0xb582d5, 0xb58349, 0xb582e6, 0xb58376];

    pub(crate) struct Persistents {
        pub r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
        stack: Vec<u32>,
        /// reads of +0x30 in this 0xb586b0
        reads_30: u32,
        a256e0_out: u64,
    }

    impl Persistents {
        pub fn new(run: &Run) -> Self {
            Persistents { r: Recorder::new(run), memory: HashMap::new(), locals: 0x1000_0000, stack: Vec::new(),
                          reads_30: 0, a256e0_out: 0 }
        }
        fn func(&self) -> u32 {
            *self.stack.last().unwrap_or(&0)
        }
        fn next(&self) -> Option<u32> {
            self.r.traced.get(self.r.calls.len()).map(|c| c.0)
        }
        fn next_in(&self, sites: &[u32]) -> bool {
            self.next().is_some_and(|s| sites.contains(&s))
        }
        fn has(&self, site: u32) -> bool {
            self.r.traced.iter().any(|c| c.0 == site)
        }
        /// `site` among the calls ahead before one of `stop`.
        fn ahead(&self, site: u32, stop: &[u32]) -> bool {
            for c in &self.r.traced[self.r.calls.len().min(self.r.traced.len())..] {
                if c.0 == site {
                    return true;
                }
                if stop.contains(&c.0) {
                    return false;
                }
            }
            false
        }
        fn remaining(&self) -> usize {
            self.r.traced.len().saturating_sub(self.r.calls.len())
        }
        fn value(&mut self, at: u64) -> u64 {
            // the flags: what was written and the tracked units' bits the calls ahead show
            if at == P + 0x14 {
                let written = self.memory.get(&at).copied().unwrap_or(0);
                return written | self.rule(at);
            }
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            self.rule(at)
        }
        fn rule(&mut self, at: u64) -> u64 {
            let f = self.func();
            match at {
                a if a == P + 0x20 || a == HANDLE_AT => OBJ,
                a if a == OBJ + 0x70 => RECS,
                RECS => REC,
                a if a == P + 0x18 || a == CTX_AT => CTX,
                a if a == CTX + 0x50 => OWNER,
                a if a == LIST_HEAD as u64 => if self.r.traced.is_empty() { 0 } else { P },
                // the next node: the same address again while calls are left (after the removal's three)
                a if a == P + 8 => {
                    let left = if self.next_in(&[0xb58b52]) { 3 } else { 0 };
                    if self.remaining() > left { P } else { 1 }
                }
                a if a == P => PREV,
                a if a == P + 0x34 => {
                    if self.next_in(&[0xb586d6, 0xb5853e, 0xb5858b, 0xb585ce, 0xb58605]) || self.next_in(&PERIODIC) {
                        1
                    } else if self.next_in(&[0xb589db, 0xb589fa]) {
                        0
                    } else if f == 0xb56620 {
                        // the period effect: state 1 shows as its random picks
                        if self.has(0xb567d0) || self.has(0xb56862) { 1 } else { 0 }
                    } else {
                        4
                    }
                }
                a if a == P + 0x10 => if self.next_in(&[0xb586fe]) { 0 } else { 0x200 },
                a if a == P + 0x14 => {
                    let mut v = 0;
                    let stop = [0xb58605, 0xb586d6, 0xb58b52];
                    if self.next_in(&[0xb58938])
                        || f == 0xb58510 && (self.ahead(0xb5858b, &stop) || self.ahead(0xb585ce, &stop))
                    {
                        v |= 1;
                    }
                    if self.next_in(&[0xb58952, 0xb585a3]) {
                        v |= 2;
                    }
                    if f == 0xb586b0 && self.next_in(&OVER) {
                        v |= 4;
                    }
                    v
                }
                a if a == P + 0x2c => 0,
                a if a == P + 0x30 => {
                    let count = self.memory.get(&(P + 0x2c)).copied().unwrap_or(0);
                    let more = match f {
                        0xb581f0 => self.next_in(&[0xb582d5, 0xb58349, 0xb5841d]),
                        0xb586b0 => {
                            self.reads_30 += 1;
                            if self.reads_30 == 1 { !self.next_in(&OVER) } else { self.next_in(&[0xb5841d]) }
                        }
                        0xb58510 => !self.next_in(&[0xb5858b, 0xb585a3]),
                        _ => true,
                    };
                    count + more as u64
                }
                a if a == P + 0x28 => match f {
                    // the time left: some when the countdown follows (and right after it, before the subtraction)
                    0xb586b0 => (self.next_in(&[0xb5897e]) || self.r.calls.last().is_some_and(|c| c.0 == 0xb5898b))
                        as u64,
                    0xb583f0 => !self.next_in(&[0xb5841d]) as u64,
                    _ => 0,
                },
                a if a == P + 0x44 => self.next_in(&[0xb57e2b, 0xb5853e]) as u64,
                DT => self.next_in(&[0xb589db, 0xb589fa, 0xb5841d]) as u64,
                a if a == OBJ + 0x288 => self.next_in(&[0xb57e7c]) as u64,
                a if a == FOUND + 8 => 0,
                a if a == OBJ + 0x278 => {
                    let mut v = 0u64;
                    if f == 0xb57a70 && self.has(0xb580e9) {
                        v |= 1;
                    }
                    if f == 0xb56620 {
                        v |= (self.next_in(&[0xb56a71]) as u64) << 4;
                        v |= (self.has(0xb567d0) as u64) << 5;
                        v |= (self.has(0xb56862) as u64) << 6;
                    }
                    if self.next_in(&[0xb582d5, 0xb58477]) {
                        v |= 1 << 7;
                    }
                    v
                }
                a if a == REC + 0x718 => self.has(0xb57fe9) as u64,
                a if a == REC + 0x724 || a == REC + 0x728 => self.has(0xb57eef) as u64,
                a if a == REC + 0x78 => match f {
                    0xb57a70 => !self.next_in(&[0xb5815b]) as u64,
                    _ => self.next_in(&[0xb589db]) as u64,
                },
                a if a == REC + 0x94 => self.next_in(&[0xb58269]) as u64,
                a if a == REC + 0x510 => 1,
                a if a == REC + 0x518 => match f {
                    0xb581f0 => !self.ahead(0xb5841d, &[0xb586d6, 0xb58b52, 0xb58172]) as u64,
                    _ => !self.next_in(&[0xb5841d]) as u64,
                },
                a if a == REC + 0x730 => self.next_in(&[0xb58780]) as u64,
                a if a == OBJ + 0x2a0 => self.next_in(&[0xb587fc]) as u64,
                a if a == REC + 0xf8 => self.next_in(&[0xb5886a, 0xb58349]) as u64,
                a if a == RESULT => self.next_in(&[0xb587d0]) as u64,
                // the a256e0 result: ends the persistent when the step is over next / no period follows
                a if a == self.a256e0_out && a != 0 => match f {
                    0xb586b0 => self.next_in(&OVER) as u64,
                    _ => !self.next_in(&[0xb5841d]) as u64,
                },
                // the period effect: the effect is set when its run shows, the offset when it is moved
                a if f == 0xb56620 && ([0x80, 0x98, 0xa0, 0xc0].contains(&a.wrapping_sub(REC))
                                       || (REC + 0x108..REC + 0x208).contains(&a)) => self.has(0xb56917) as u64,
                a if f == 0xb56620 && a == REC + 0x100 => 1,
                a if f == 0xb56620 && a == REC + 0x208 => (self.has(0xb56862) || self.has(0xb56986)) as u64,
                a if f == 0xb56620 && ([0x88, 0xa8, 0xb4, 0xc8].contains(&a.wrapping_sub(REC))
                                       || (REC + 0x210..REC + 0x510).contains(&a)) => self.has(0xb56986) as u64,
                _ => 0,
            }
        }
    }

    impl PersistentHost for Persistents {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.value(at) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.value(at) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.value(at) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.value(at)
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.write_u64(at, value as u64);
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            self.write_u64(at, value as u64);
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            self.write_u64(at, value as u64);
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            // the periods to run stay the recorder's answer; everything else keeps what is written
            if at != P + 0x30 {
                self.memory.insert(at, value);
            }
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64 + 0x40;
            self.locals
        }
        fn enter(&mut self, func: u32) {
            if func == 0xb586b0 {
                self.memory.retain(|a, _| !(P..P + 0x200).contains(a));
                self.reads_30 = 0;
            }
            self.stack.push(func);
        }
        fn leave(&mut self) {
            self.stack.pop();
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn f9b3010(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9b3010);
        }
        fn fb31a90(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xb31a90);
        }
        fn f71bce0(&mut self, ret: u32, _: u64, _: u64) -> u32 {
            self.r.call(ret, 0x71bce0);
            1
        }
        fn fb61e60(&mut self, ret: u32, stream: u32) -> u64 {
            assert_eq!(stream, STREAM);
            self.r.call(ret, 0xb61e60);
            0
        }
        fn f1f1cf40(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x1f1cf40);
            0
        }
        fn f1f227e0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1f227e0);
        }
        fn f1f22a00(&mut self, ret: u32, _: u64, _: u32, _: u64) -> u32 {
            self.r.call(ret, 0x1f22a00);
            0
        }
        fn fb504f0(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb504f0);
        }
        fn fa1f590(&mut self, ret: u32, out: u64, _: u64, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa1f590);
            out
        }
        fn fa20230(&mut self, ret: u32, _: u64, out: u64, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa20230);
            out
        }
        fn f6474b0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x6474b0);
        }
        fn f645c50(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x645c50);
        }
        fn f63e130(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63e130);
            out
        }
        fn fb56000(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb56000);
        }
        fn fb58bc0(&mut self, ret: u32, _: u64) -> bool {
            // on the step's page the call is not seen
            if self.func() == 0xb57a70 {
                self.r.call(ret, 0xb58bc0);
            }
            self.next_in(&[0xb58780, 0xb587fc])
        }
        fn f1ce61e0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1ce61e0);
        }
        fn f1ce7d70(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x1ce7d70);
            0
        }
        fn f1ce7de0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1ce7de0);
        }
        fn f1ce5d60(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1ce5d60);
        }
        fn f1ce5e90(&mut self, ret: u32, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0x1ce5e90);
            if self.next_in(&[0xb57e9e]) { FOUND } else { 0 }
        }
        fn f1ce6010(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0x1ce6010);
            if self.next_in(&[0xb57e9e]) { FOUND } else { 0 }
        }
        fn faec630(&mut self, ret: u32) -> u64 {
            self.r.call(ret, 0xaec630);
            if self.next_in(&[0xb57f62, 0xb58008]) { SEARCH } else { 0 }
        }
        fn f63d5c0(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0x63d5c0);
            0
        }
        fn faebd30(&mut self, ret: u32, _: &[u64; 13]) {
            self.r.call(ret, 0xaebd30);
        }
        fn faec220(&mut self, ret: u32, _: &[u64; 13]) {
            self.r.call(ret, 0xaec220);
        }
        fn fb22730(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xb22730);
        }
        fn f63dc00(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63dc00);
            out
        }
        fn fa225b0(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa225b0);
        }
        fn fa224e0(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa224e0);
        }
        fn fb4fbe0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb4fbe0);
        }
        fn f5f20d0(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x5f20d0);
            !self.next_in(&[0xb587b1, 0xb58897, 0xb58376])
        }
        fn f5f1510(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x5f1510);
            !self.next_in(&[0xb58815, 0xb56944])
        }
        fn fa24540(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa24540);
        }
        fn fa256e0(&mut self, ret: u32, out: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa256e0);
            self.a256e0_out = out;
        }
        fn f646570(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x646570);
        }
        fn f1a21c20(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x1a21c20);
        }
        fn f9b30b0(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0x9b30b0);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        fn f9b2e40(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0x9b2e40);
        }
        fn f9b2f70(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9b2f70);
        }
        fn fb56620(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xb56620);
        }
        fn fb56100(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb56100);
            !self.next_in(&[0xb58269, 0xb582d5, 0xb58349])
        }
        fn f980420(&mut self, ret: u32) -> u32 {
            self.r.call(ret, 0x980420);
            0x100
        }
        fn fa21cf0(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa21cf0);
        }
        fn fb56cb0(&mut self, ret: u32, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xb56cb0);
            RESULT
        }
        fn fa1e580(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa1e580);
            out
        }
        fn fb2f150(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb2f150);
        }
        fn fb22470(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb22470);
            !self.next_in(&OVER) || self.func() == 0xb58510
        }
        fn fb22270(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0xb22270);
            (!self.next_in(&OVER) || self.func() == 0xb58510) as u64
        }
        fn fb22ae0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb22ae0);
        }
        fn fa23d80(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa23d80);
            0
        }
        fn fb17a60(&mut self, ret: u32, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xb17a60);
            DT
        }
        fn faeb540(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0xaeb540);
            self.next_in(&[0xb58ac5]) as u64
        }
        fn faeb460(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xaeb460);
        }
        fn fb55f00(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0xb55f00);
        }
        fn f1f1eb90(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x1f1eb90);
        }
        fn f828a40(&mut self, ret: u32, _: u64, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0x828a40);
            out
        }
        fn f63d6a0(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x63d6a0);
            out
        }
        fn f980a50(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0x980a50);
        }
        fn f68fef0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x68fef0);
        }
        fn f9b2bb0(&mut self, ret: u32, _: u64, _: u64, _: u8, _: u8, _: u8, _: u8) {
            self.r.call(ret, 0x9b2bb0);
        }
        fn fa22660(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa22660);
        }
        fn fb31990(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xb31990);
        }
        fn fa23630(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa23630);
        }
    }

    pub(crate) fn check_start(run: &Run) {
        let mut h = Persistents::new(run);
        start(&mut h, P, CTX_AT, HANDLE_AT);
        h.r.check();
    }

    pub(crate) fn check_pass(run: &Run) {
        let mut h = Persistents::new(run);
        pass(&mut h);
        h.r.check();
    }

    pub(crate) fn check_period_effect(run: &Run) {
        let mut h = Persistents::new(run);
        period_effect(&mut h, P, 0xe0_0000);
        h.r.check();
    }

    #[test]
    fn persistents_in_the_trace_format() {
        let start_line = "call 1009 1 b57a70 b5645c b57a9f:9b3010 b57aab:b31a90 b57ad7:71bce0 b57b00:b61e60 \
            b57b08:1f1cf40:R b57b2e:1f227e0 b57b54:b61e60 b57b5c:1f1cf40:R b57b7c:1f227e0 b57ba2:b61e60 \
            b57baa:1f1cf40:R b57bca:1f227e0 b57bf8:b504f0 b57c1f:b504f0 b57c46:b504f0 b57c75:a1f590 b57c92:6474b0 \
            b57cf4:a20230 b57d11:6474b0 b57d6f:a20230 b57d90:6474b0 b57dd5:63e130 b57de4:63e130 b57e10:b56000 \
            b57e18:b58bc0 b57e8a:1ce6010 b57eef:aec630 b57f62:63d5c0 b57f7a:63d5c0 b57fe9:aebd30 b5811a:63dc00 \
            b5812c:a225b0 b5815b:b56620 0:b581f0 b58349:5f20d0 b58376:a24540 b58391:a256e0 b583bc:9b30b0 \
            b583c6:9b2ea0 b58172:b4fbe0 b5817b:b4fbe0 b58184:b4fbe0\n";
        check_start(&parse(start_line, None)[0]);
        check_pass(&parse(
            "call 1000 0 b58a50 99985d 0:b586b0 b586d6:980420 b586fe:a21cf0 b5871d:a21cf0 b5873f:a21cf0 \
             b58747:b56000 b5897e:a23d80 b5898b:b17a60 0:b583f0 b5841d:b56620 b5842d:b56100 b586d6:980420 \
             b586fe:a21cf0 b5871d:a21cf0 b5873f:a21cf0 b58747:b56000 b5897e:a23d80 b5898b:b17a60\n",
            None,
        )[0]);
        check_period_effect(&parse(
            "call 1000 0 b56620 b5841d b56917:5f1510 b56944:645c50 b56986:63dc00 b569b4:828a40 b569c0:63d6a0 \
             b569d3:63e130 b569e3:63e130 b569fc:980a50 b56a24:68fef0 b56a32:9b2e40 b56b45:a1e580 b56b52:9b2f70 \
             b56b5b:9b2ea0 b56b92:6474b0 b56bc5:a23630 b56bfb:b2f150 b56c4e:9b2ea0\n",
            None,
        )[0]);
        check_period_effect(&parse("call 1000 0 b56620 b5841d\n", None)[0]);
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
