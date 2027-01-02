//! The start and refresh of a `CBehaviorBuff` (Base98785): `0xc157f0(behavior, &ctx)` ([`buff_start`]) and
//! `0xc19650(behavior, &ctx)` ([`buff_refresh`]), its behavior's
//! method called by the behavior add (`0xa57760`) when the buff is already on the unit, and `0xc19bd0` on its page
//! ([`stacks_take`]): the best of the behavior's stacks taken (`0xc1b620`) when enough of them count.
//!
//! The new stack is made by `0xc11d00` and filled by `0xc1adf0` ([`crate::behavior_buff`], the duration's draw).
//! Source: Ghidra's C (`decomp/out/targets/c19650.c`) checked against the machine code (`decomp/scripts/dis_func.py`).

use crate::effect_classes::{LAUNCH_KIND, LAUNCH_KIND_GLOBAL};

/// The pairs of functions (value, better) of `0xc19bd0` by the buff's `+0x308` (0, 1): the stack's value
/// `(&{entry, value}, unit, &handle)`, and whether it beats the best so far `(&{entry, value}, &best)`.
pub const STACK_ORDER: [(u32, u32); 2] = [(0xc10c50, 0xc10c20), (0xc10c40, 0xc10c10)];

/// The empty text record (an image global).
pub const EMPTY_TEXT: u32 = 0x2f2f7d0;

/// The engine calls. `ctx_at` is the address of the context value (the engine passes `&ctx`).
pub trait RefreshHost {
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
    /// `0x16046d0(object)`: a catalog object whose count dropped to 0.
    fn f16046d0(&mut self, object: u64);
    /// `[[object]](object, 1)`: an object whose count (`+8`) dropped to 0 destroyed.
    fn destroy(&mut self, object: u64);
    /// `0x63d5c0(at)`, `0x63f900(at)`: bytes of the owner's `+0x238`.
    fn f63d5c0(&mut self, at: u64) -> u8;
    fn f63f900(&mut self, at: u64) -> u8;
    /// `0x201da10(&handle, &level)`: the handle at the level.
    fn f201da10(&mut self, handle: u64, level: u64);
    /// `0xc1b4e0(behavior, &range)`: the range of the behavior's stacks (two iterators of `0x30` bytes: `+0` node,
    /// `+8` list head, `+0x10` position, `+0x28` the end position).
    fn fc1b4e0(&mut self, behavior: u64, range: u64);
    /// `0x63e790(at, filter, 0)`.
    fn f63e790(&mut self, at: u64, filter: u64) -> bool;
    /// The first of a [`STACK_ORDER`] pair: `(&{entry, value}, unit, &handle)`.
    fn stack_value(&mut self, function: u32, item: u64, unit: u64, handle: u64);
    /// The second: `(&{entry, value}, &best)`.
    fn stack_better(&mut self, function: u32, item: u64, best: u64) -> bool;
    /// One of [`LAUNCH_KIND`] `(&out, at)`.
    fn launch_kind(&mut self, function: u32, out: u64, at: u64);
    /// `0xa20a50(ctx & ~1, &out, at)`: an address (the point, `x`, `y`: i32).
    fn a20a50(&mut self, ctx: u64, out: u64, at: u64) -> u64;
    /// `0xc1b620(behavior, entry, 1, 0, 3)`: the stack taken.
    fn fc1b620(&mut self, behavior: u64, entry: u64, a: u32, b: u32, c: u32);
    /// `0xc11d00(behavior, &out)`: the new stack (counted: `+8`).
    fn fc11d00(&mut self, behavior: u64, out: u64);
    /// `0xc1adf0(behavior, stack, &ctx, 3)`: the stack's duration ([`crate::behavior_buff`]).
    fn fc1adf0(&mut self, behavior: u64, stack: u64, ctx_at: u64, n: u32);
    /// `0xc1a830(behavior, value)`.
    fn fc1a830(&mut self, behavior: u64, value: u32);
    /// `0xc13df0(behavior, owner + 0x288, ctx + 0xf8 or + 0xa8)`.
    fn fc13df0(&mut self, behavior: u64, at: u64, at2: u64);
    /// `0xa9bcb0(behavior)`, `0xc13f80(behavior, that)`.
    fn fa9bcb0(&mut self, behavior: u64) -> u8;
    fn fc13f80(&mut self, behavior: u64, value: u8);
    fn fc16020(&mut self, behavior: u64);
    /// `0xc1da20(behavior, &ctx, &handle)`.
    fn fc1da20(&mut self, behavior: u64, ctx_at: u64, handle: u64);
    /// `0xa96180(behavior, &out, object + 0x270, stack + 0x28, 0)`: the buff's effects.
    fn fa96180(&mut self, behavior: u64, out: u64, at: u64, at2: u64, value: u16);
    /// `0xc133a0(&scope)`: the scope `{&n, &word, behavior, &ctx, 1}` ended.
    fn fc133a0(&mut self, scope: u64);

    // 0xc157f0
    /// `0xa96540(behavior, &ctx)`.
    fn fa96540(&mut self, behavior: u64, ctx_at: u64);
    /// `0x5f1510(&link)`: whether a catalog link is empty.
    fn link_empty(&mut self, link: u64) -> bool;
    /// `0xa95750(behavior, n, 1)`, `0xa95650(behavior, n, 1)`, `0xa9bc50(behavior, n, value)`.
    fn fa95750(&mut self, behavior: u64, n: u32, flag: u8);
    fn fa95650(&mut self, behavior: u64, n: u32, flag: u8);
    fn fa9bc50(&mut self, behavior: u64, n: u32, value: u8);
    /// `0xc20e30(at)`, `0xc20dc0(at)` on the record's `+0x1758`; `0xc20dd0(at)`, `0xc20d20(at)`, `0xc20b40(at)` on
    /// its `+0x15d8`.
    fn fc20e30(&mut self, at: u64) -> bool;
    fn fc20dc0(&mut self, at: u64) -> bool;
    fn fc20dd0(&mut self, at: u64) -> bool;
    fn fc20d20(&mut self, at: u64) -> bool;
    fn fc20b40(&mut self, at: u64) -> bool;
    /// `0x959fb0(behavior, 0)`.
    fn f959fb0(&mut self, behavior: u64, value: u32);
}

/// The catalog record of a handle: `[(handle & ~0x1f) + 0x70][handle & 0x1f]`.
fn catalog_record<H: RefreshHost>(h: &mut H, handle: u64) -> u64 {
    let records = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(records + (handle & 0x1f) * 8)
}

/// A copy of the behavior's catalog handle (`+0x70`) into `at`, counted (`[object + 0x78] += 0x100`).
fn copy_handle<H: RefreshHost>(h: &mut H, behavior: u64, at: u64) {
    let full = h.read_u64(behavior + 0x70);
    let low = full & 0x1f;
    h.write_u64(at, low);
    if full & !0x1f != 0 {
        let full = h.read_u64(behavior + 0x70);
        let handle = ((full ^ low) & 0x1f) ^ full;
        h.write_u64(at, handle);
        if handle >= 0x20 {
            let count = (handle & !0x1f) + 0x78;
            let v = h.read_u32(count);
            h.write_u32(count, v.wrapping_add(0x100));
        }
    }
}

/// A catalog handle released: `[object + 0x78] -= 0x100`, `0x16046d0(object)` at 0.
fn release_handle<H: RefreshHost>(h: &mut H, handle: u64) {
    if handle >= 0x20 {
        let object = handle & !0x1f;
        let v = h.read_u32(object + 0x78).wrapping_sub(0x100);
        h.write_u32(object + 0x78, v);
        if v == 0 {
            h.f16046d0(object);
        }
    }
}

/// A counted object (count `+8`) released; destroyed at 0.
fn release<H: RefreshHost>(h: &mut H, object: u64) {
    let v = h.read_u32(object + 8).wrapping_sub(1);
    h.write_u32(object + 8, v);
    if v == 0 {
        h.destroy(object);
    }
}

fn add_ref<H: RefreshHost>(h: &mut H, object: u64) {
    let v = h.read_u32(object + 8);
    h.write_u32(object + 8, v.wrapping_add(1));
}

/// `0xc19650(behavior, &ctx)`: the buff's catalog handle at the owner's level (`0x63f900`, `0x201da10`); two passes of
/// [`stacks_take`] - the object's `+0x208` stacks of the owner's (`+0x288`), then `+0x204` of anyone's - and, when
/// both pass, a new stack (`0xc11d00`, `0xc1adf0`) with the taken stacks' time: the shortest `+0x3c` (when above 0),
/// `+0x40` cleared (flag bit 12), the added time (`0xc1a830` with flag bit 7, else `+0x38`, `+0x20`), `+0x44` from the
/// longest remaining (record `+0x1757`); then `0xc13df0` .. `0xc1da20` and the buff's effects (`0xa96180`).
pub fn buff_refresh<H: RefreshHost>(h: &mut H, behavior: u64, ctx_at: u64) {
    let c = h.read_u64(ctx_at) & !1;
    let owner = h.read_u64(c + 0x50);
    let n = h.local(4);
    h.write_u32(n, 0);
    let level = h.f63d5c0(owner + 0x238);
    let word = h.local(2);
    let w = h.read_u16(behavior + 0xd0 + level as u64 * 2);
    h.write_u16(word, w);
    let scope = h.local(0x28);
    h.write_u64(scope, n);
    h.write_u64(scope + 8, word);
    h.write_u64(scope + 0x10, behavior);
    h.write_u64(scope + 0x18, ctx_at);
    h.write_u8(scope + 0x20, 1);
    let handle = h.local(8);
    copy_handle(h, behavior, handle);
    let c = h.read_u64(ctx_at) & !1;
    let owner = h.read_u64(c + 0x50);
    let at_level = h.local(1);
    let v = h.f63f900(owner + 0x238);
    h.write_u8(at_level, v);
    h.f201da10(handle, at_level);
    let added = h.local(4);
    h.write_u32(added, 0);
    let flag = h.local(1);
    h.write_u8(flag, 0);
    let remaining = h.local(4);
    h.write_u32(remaining, 0);
    let current = h.read_u64(handle);
    let record = catalog_record(h, current);
    let shortest = h.local(4);
    let v = h.read_u32(record + 0x14);
    h.write_u32(shortest, v);
    let count = h.read_u32((current & !0x1f) + 0x208);
    let c = h.read_u64(ctx_at) & !1;
    let owner = h.read_u64(c + 0x50);
    let mut taken = stacks_take(h, behavior, count, ctx_at, owner + 0x288, added, shortest, n, remaining, flag);
    if taken {
        let current = h.read_u64(handle);
        let count = h.read_u32((current & !0x1f) + 0x204);
        taken = stacks_take(h, behavior, count, ctx_at, 0, added, shortest, n, remaining, flag);
    }
    if taken {
        let out = h.local(8);
        h.fc11d00(behavior, out);
        let stack = h.read_u64(out);
        h.fc1adf0(behavior, stack, ctx_at, 3);
        let v = h.read_u32(shortest) as i32;
        if v > 0 {
            h.write_u32(stack + 0x3c, v as u32);
        }
        let current = h.read_u64(handle);
        if h.read_u32((current & !0x1f) + 0x200) >> 12 & 1 != 0 {
            h.write_u32(stack + 0x40, 0);
        }
        let current = h.read_u64(handle);
        if h.read_u32((current & !0x1f) + 0x200) >> 7 & 1 != 0 {
            let record = catalog_record(h, current);
            let v = h.read_u32(record + 0x10).wrapping_add(h.read_u32(added));
            h.fc1a830(behavior, v);
        } else {
            let a = h.read_u32(added);
            for at in [0x38, 0x20] {
                let v = h.read_u32(stack + at);
                h.write_u32(stack + at, v.wrapping_add(a));
            }
        }
        if h.read_u8(flag) != 0 {
            let current = h.read_u64(handle);
            let record = catalog_record(h, current);
            if h.read_u8(record + 0x1757) != 0 {
                let v = (h.read_u32(stack + 0x48) as i32).wrapping_sub(h.read_u32(remaining) as i32);
                h.write_u32(stack + 0x44, v.max(0) as u32);
            }
        }
        let c = h.read_u64(ctx_at) & !1;
        let at = if h.read_u8(c + 4) >> 6 & 1 != 0 { 0xf8 } else { 0xa8 };
        let owner = h.read_u64(c + 0x50);
        h.fc13df0(behavior, owner + 0x288, c + at);
        let v = h.fa9bcb0(behavior);
        h.fc13f80(behavior, v);
        h.fc16020(behavior);
        h.fc1da20(behavior, ctx_at, handle);
        let current = h.read_u64(handle);
        let out = h.local(0x48);
        h.fa96180(behavior, out, (current & !0x1f) + 0x270, stack + 0x28, 0);
        if stack != 0 {
            release(h, stack);
        }
    }
    let current = h.read_u64(handle);
    release_handle(h, current);
    h.fc133a0(scope);
}

/// `0xc19bd0(behavior, count, &ctx, filter, &added, &shortest, &n, &remaining, &flag)`: with `count` 0 it passes
/// (`flag` cleared). Else, with the buff's catalog handle at the owner's level and its `+0x308` order (0, 1; any other
/// passes), the behavior's stacks (`0xc1b4e0`) that are live (`+0x4e` 0) and pass the filter (`0x63e790` on their
/// context owner's `+0x288`, when given) are counted and the best kept ([`STACK_ORDER`]). With a best and at least
/// `count` of them: order 1 fails when the distance (squared) from the unit's point (the launch kind on its `+0x60`)
/// to the point of the record's `+0x310` is above the best's value; else the best's `+0x38` is added (flag bit 4),
/// `+0x44` added to `n`, `remaining` = max(`+0x48` - `+0x44`), `shortest` = min(`+0x3c`) (unless flag bit 11), the
/// best taken (`0xc1b620`) and `flag` set. Every node visited is counted while held (`+8` before the node).
#[allow(clippy::too_many_arguments)]
pub fn stacks_take<H: RefreshHost>(h: &mut H, behavior: u64, count: u32, ctx_at: u64, filter: u64, added: u64,
                                    shortest: u64, n: u64, remaining: u64, flag: u64) -> bool {
    h.write_u8(flag, 0);
    if count == 0 {
        return true;
    }
    let handle = h.local(8);
    copy_handle(h, behavior, handle);
    let c = h.read_u64(ctx_at) & !1;
    let owner = h.read_u64(c + 0x50);
    let at_level = h.local(1);
    let v = h.f63f900(owner + 0x238);
    h.write_u8(at_level, v);
    h.f201da10(handle, at_level);
    let current = h.read_u64(handle);
    let order = h.read_u32((current & !0x1f) + 0x308);
    let Some(&(value_of, better)) = STACK_ORDER.get(order as usize) else {
        let current = h.read_u64(handle);
        release_handle(h, current);
        return true;
    };
    let mut counted = 0u32;
    let best = h.local(0x10);
    h.write_u64(best, 0);
    h.write_u64(best + 8, 0);
    let range = h.local(0x60);
    h.fc1b4e0(behavior, range);
    let (begin_node, head, begin_pos, begin_end) =
        (h.read_u64(range), h.read_u64(range + 8), h.read_u64(range + 0x10), h.read_u64(range + 0x28));
    let (end_node, end_pos, end_end) = (h.read_u64(range + 0x30), h.read_u64(range + 0x40), h.read_u64(range + 0x58));
    if begin_pos != begin_end {
        add_ref(h, begin_node - 0x10);
    }
    if end_pos != end_end {
        add_ref(h, end_node - 0x10);
    }
    let (mut node, mut pos) = (begin_node, begin_pos);
    while pos != end_pos {
        let entry = node - 0x10;
        if h.read_u8(node + 0x3e) == 0 {
            let passes = filter == 0 || {
                let c = h.read_u64(entry + 0x28) & !1;
                let owner = h.read_u64(c + 0x50);
                h.f63e790(owner + 0x288, filter)
            };
            if passes {
                add_ref(h, entry);
                counted += 1;
                let item = h.local(0x10);
                h.write_u64(item + 8, 0);
                h.write_u64(item, entry);
                let unit = h.read_u64(behavior + 0x38);
                h.stack_value(value_of, item, unit, handle);
                if h.stack_better(better, item, best) {
                    let new = h.read_u64(item);
                    let old = h.read_u64(best);
                    if new != old {
                        if old != 0 {
                            release(h, old);
                        }
                        h.write_u64(best, new);
                        if new != 0 {
                            add_ref(h, new);
                        }
                    }
                    let v = h.read_u64(item + 8);
                    h.write_u64(best + 8, v);
                }
                let e = h.read_u64(item);
                if e != 0 {
                    release(h, e);
                }
            }
        }
        let old = node;
        node = h.read_u64(node);
        pos = if node == head { 0 } else { pos.wrapping_sub(1) };
        if pos != begin_end {
            add_ref(h, node - 0x10);
        }
        release(h, old - 0x10);
    }
    if end_pos != end_end {
        release(h, end_node - 0x10);
    }
    if pos != begin_end {
        release(h, node - 0x10);
    }
    if end_pos != end_end {
        release(h, end_node - 0x10);
    }
    if begin_pos != begin_end {
        release(h, begin_node - 0x10);
    }
    let first = h.read_u64(best);
    let mut passed = true;
    if first != 0 && counted >= count {
        let current = h.read_u64(handle);
        let object = current & !0x1f;
        let mut near = true;
        if h.read_u32(object + 0x308) == 1 {
            let unit = h.read_u64(behavior + 0x38);
            let out = h.local(8);
            h.write_u64(out, 0);
            let at = h.global(LAUNCH_KIND_GLOBAL);
            if let Some(&function) = LAUNCH_KIND.get(h.read_u32(at) as usize) {
                h.launch_kind(function, out, unit + 0x60);
            }
            let c = h.read_u64(ctx_at) & !1;
            let p_out = h.local(12);
            let p = h.a20a50(c, p_out, object + 0x310);
            let dx = h.read_u32(p).wrapping_sub(h.read_u32(out)) as i32 as i64;
            let dy = h.read_u32(p + 4).wrapping_sub(h.read_u32(out + 4)) as i32 as i64;
            let d2 = (dx * dx).wrapping_add(dy * dy) as u64;
            near = d2 <= h.read_u64(best + 8);
        }
        if near {
            let first = h.read_u64(best);
            let current = h.read_u64(handle);
            let flags = h.read_u32((current & !0x1f) + 0x200);
            if flags >> 4 & 1 != 0 {
                let v = h.read_u32(added).wrapping_add(h.read_u32(first + 0x38));
                h.write_u32(added, v);
            }
            let v = h.read_u32(n).wrapping_add(h.read_u32(first + 0x44));
            h.write_u32(n, v);
            let left = (h.read_u32(first + 0x48) as i32).wrapping_sub(h.read_u32(first + 0x44) as i32);
            let r = h.read_u32(remaining) as i32;
            h.write_u32(remaining, r.max(left) as u32);
            let flags = h.read_u32((current & !0x1f) + 0x200);
            if flags >> 11 & 1 == 0 {
                let v = h.read_u32(first + 0x3c) as i32;
                let s = h.read_u32(shortest) as i32;
                h.write_u32(shortest, s.min(v) as u32);
            }
            h.fc1b620(behavior, first, 1, 0, 3);
            h.write_u8(flag, 1);
        } else {
            passed = false;
        }
    }
    let first = h.read_u64(best);
    if first != 0 {
        release(h, first);
    }
    let current = h.read_u64(handle);
    release_handle(h, current);
    passed
}

/// `0xc157f0(behavior, &ctx)`: the buff's start (`0xa96540`), its catalog handle at the owner's level, the cleared
/// `+0xf6` (`0x1010`), `+0xf8`, `+0x100`; flags of the behavior's `+0x78`, `+0x79` and the parts switched on
/// (`0xa95750` / `0xa95650` with a part number, `0xa9bc50`) from the catalog (object `+0x200`, `+0x278`, `+0x280`,
/// `+0x2a8`, `+0x1c0`, `+0x300`, `+0x1b0`, `+0x2d0`, `+0x2e0`, `+0x238`..`+0x254`; record `+0x1608`, `+0x1758`,
/// `+0x15d8`, `+0x18a0`); the duration (`0xc1a830` with the record's `+0x10`), the first stack (`0xc11d00`,
/// `0xc1adf0`, its `+0x3c` from the record's `+0x14`), then `0xc13df0` .. `0x959fb0`, `0xc1da20` and the buff's effects
/// (`0xa96180` on the object's `+0x268`).
pub fn buff_start<H: RefreshHost>(h: &mut H, behavior: u64, ctx_at: u64) {
    h.fa96540(behavior, ctx_at);
    let handle = h.local(8);
    copy_handle(h, behavior, handle);
    let c = h.read_u64(ctx_at) & !1;
    let owner = h.read_u64(c + 0x50);
    let at_level = h.local(1);
    let v = h.f63f900(owner + 0x238);
    h.write_u8(at_level, v);
    h.f201da10(handle, at_level);
    h.write_u16(behavior + 0xf6, 0x1010);
    h.write_u64(behavior + 0xf8, 0);
    h.write_u32(behavior + 0x100, 0);
    let or = |h: &mut H, at: u64, bits: u8| {
        let v = h.read_u8(at);
        h.write_u8(at, v | bits);
    };
    let current = h.read_u64(handle);
    let object = current & !0x1f;
    let record = catalog_record(h, current);
    if h.read_u32(record + 0x1608) != 0 {
        let names = h.read_u64(record + 0x1610);
        let t = if names != 0 { names + 0x18 } else { h.global(EMPTY_TEXT) };
        if h.read_u32(t) & 0xffff_fffc != 0 {
            or(h, behavior + 0x79, 4);
        }
    }
    if h.read_u8(object + 0x200) & 1 != 0 {
        or(h, behavior + 0x79, 1);
    } else if h.read_u32(object + 0x200) >> 1 & 1 != 0 {
        or(h, behavior + 0x79, 2);
    }
    if h.read_u64(object + 0x278) != 0 && !h.link_empty(object + 0x278) {
        or(h, behavior + 0x78, 0x80);
    }
    // a part on when a link is set and not empty
    let linked = |h: &mut H, at: u64| h.read_u64(at) != 0 && !h.link_empty(at);
    let current = h.read_u64(handle);
    let object = current & !0x1f;
    if h.read_u32(object + 0x280) > 0 || linked(h, object + 0x2a8) {
        h.fa95750(behavior, 0xd, 1);
    }
    let object = h.read_u64(handle) & !0x1f;
    if h.read_u32(object + 0x1c0) != 0 || h.read_u32(object + 0x1c4) != 0 {
        h.fa95750(behavior, 0xb, 1);
    }
    let object = h.read_u64(handle) & !0x1f;
    if h.read_u32(object + 0x300) != u32::MAX {
        h.fa95750(behavior, 0x12, 1);
    }
    let object = h.read_u64(handle) & !0x1f;
    if h.read_u32(object + 0x200) >> 10 & 1 != 0 {
        h.fa95750(behavior, 0x21, 1);
    }
    let current = h.read_u64(handle);
    let record = catalog_record(h, current);
    if h.fc20e30(record + 0x1758) && h.fc20dc0(record + 0x1758) {
        h.fa95650(behavior, 7, 1);
        let current = h.read_u64(handle);
        let record = catalog_record(h, current);
        let v = h.read_u8(record + 0x1870);
        h.fa9bc50(behavior, 7, v);
    }
    let current = h.read_u64(handle);
    let record = catalog_record(h, current);
    if h.fc20dd0(record + 0x15d8) && h.fc20d20(record + 0x15d8) {
        h.fa95650(behavior, 8, 1);
        let current = h.read_u64(handle);
        let record = catalog_record(h, current);
        let v = h.read_u8(record + 0x16f0);
        h.fa9bc50(behavior, 8, v);
        let current = h.read_u64(handle);
        let record = catalog_record(h, current);
        if h.fc20b40(record + 0x15d8) {
            h.fa95750(behavior, 0xe, 1);
        }
    }
    let current = h.read_u64(handle);
    let at = catalog_record(h, current) + 0x18a0;
    let mut set = h.read_u32(at) != 0
        || h.read_u32(at + 8) != 0
        || h.read_u32(at + 0x290) != u32::MAX
        || h.read_u32(at + 0x294) != u32::MAX
        || h.read_u32(at + 0x298) != u32::MAX;
    // six groups of `0x68` bytes from `+0x20`, three entries of `0x20` each: `+0`, `+8`
    let mut group = at + 0x20;
    while !set && group != at + 0x20 + 0x270 {
        let mut entry = group;
        while !set && entry != group + 0x60 {
            set = h.read_u32(entry) != 0 || h.read_u32(entry + 8) != 0;
            entry += 0x20;
        }
        group += 0x68;
    }
    if set {
        h.fa95750(behavior, 1, 1);
    }
    let object = h.read_u64(handle) & !0x1f;
    if linked(h, object + 0x1b0) {
        h.fa95750(behavior, 0x1d, 1);
    }
    let object = h.read_u64(handle) & !0x1f;
    if linked(h, object + 0x2d0) {
        h.fa95750(behavior, 0x1c, 1);
    }
    let object = h.read_u64(handle) & !0x1f;
    if h.read_u32(object + 0x2e0) != u32::MAX {
        h.fa95650(behavior, 0xf, 1);
    }
    let current = h.read_u64(handle);
    let record = catalog_record(h, current);
    let v = h.read_u32(record + 0x10);
    h.fc1a830(behavior, v);
    let out = h.local(8);
    h.fc11d00(behavior, out);
    let stack = h.read_u64(out);
    h.fc1adf0(behavior, stack, ctx_at, 2);
    let current = h.read_u64(handle);
    let record = catalog_record(h, current);
    let v = h.read_u32(record + 0x14) as i32;
    if v > 0 {
        h.write_u32(stack + 0x3c, v as u32);
    }
    if h.read_u32(stack + 0x48) != 0 {
        h.fa95750(behavior, 0x1a, 1);
    }
    // bit 5 of `+0x78`: any of the object's `+0x238`..`+0x254` set
    let object = h.read_u64(handle) & !0x1f;
    let b = h.read_u8(behavior + 0x78);
    let b = if h.read_u32(object + 0x238) != 0 { b | 0x20 } else { b & !0x20 };
    h.write_u8(behavior + 0x78, b);
    for from in [0x23c, 0x248] {
        let start = (h.read_u64(handle) & !0x1f) + from;
        let mut at = start;
        while at != start + 0xc {
            let b = h.read_u8(behavior + 0x78);
            if b & 0x20 != 0 {
                break;
            }
            let b = if h.read_u32(at) != 0 { b | 0x20 } else { b & !0x20 };
            h.write_u8(behavior + 0x78, b);
            at += 4;
        }
    }
    let c = h.read_u64(ctx_at) & !1;
    let at = if h.read_u8(c + 4) >> 6 & 1 != 0 { 0xf8 } else { 0xa8 };
    let owner = h.read_u64(c + 0x50);
    h.fc13df0(behavior, owner + 0x288, c + at);
    let v = h.fa9bcb0(behavior);
    h.fc13f80(behavior, v);
    h.fc16020(behavior);
    h.f959fb0(behavior, 0);
    h.fc1da20(behavior, ctx_at, handle);
    let current = h.read_u64(handle);
    let out = h.local(0x48);
    h.fa96180(behavior, out, (current & !0x1f) + 0x268, stack + 0x28, 0);
    if stack != 0 {
        release(h, stack);
    }
    let current = h.read_u64(handle);
    release_handle(h, current);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    /// The recorder: locals keep what is written to them; the other reads decide the path by the trace.
    struct Refresh {
        r: Recorder,
        func: u32,
        markers: usize,
        locals: u64,
        memory: HashMap<u64, u64>,
        /// in 0xc19bd0: its pass (1, 2), the stacks of its range
        pass: u32,
        stacks: u64,
    }

    const BEHAVIOR: u64 = 0x2000;
    const CTX_AT: u64 = 0x2800;
    const CTX: u64 = 0x3000;
    const OWNER: u64 = 0x4000;
    const HANDLE: u64 = 0x7000;
    const RECORDS: u64 = 0xc000;
    const RECORD: u64 = 0xd000;
    const NODES: u64 = 0x9000;
    const HEAD: u64 = 0x9f00;
    const STACK: u64 = 0xa000;
    const LOCALS: u64 = 0x10_0000;
    /// The sites of 0xc19bd0's own calls.
    const TAKE_SITES: [u32; 7] = [0xc19c9e, 0xc19cb1, 0xc19d2f, 0xc19dc1, 0xc19df0, 0xc19dfd, 0xc1a15c];
    const KIND_SITES: [u32; 16] = [
        0xc19fa4, 0xc19fb3, 0xc19fc2, 0xc19fd1, 0xc19fe0, 0xc19fef, 0xc19ffb, 0xc1a007, 0xc1a013, 0xc1a01f, 0xc1a02b,
        0xc1a037, 0xc1a043, 0xc1a04f, 0xc1a05b, 0xc1a067,
    ];

    impl Refresh {
        fn new(run: &Run, func: u32) -> Self {
            let markers = run.calls.iter().filter(|c| c.call == (0, 0xc19bd0)).count();
            Refresh { r: Recorder::new(run), func, markers, locals: LOCALS, memory: HashMap::new(), pass: 0, stacks: 0 }
        }
        fn call(&mut self, site: u32, target: u32) {
            self.r.call(site, target);
        }
        fn traced(&self, target: u32) -> bool {
            self.r.traced.iter().any(|c| c.1 == target)
        }
        /// The traced calls of the 0xc19bd0 that starts at the next call.
        fn block(&self) -> Vec<(u32, u32)> {
            let rest = &self.r.traced[self.r.calls.len()..];
            if rest.first().map(|c| c.0) != Some(0xc19c9e) {
                return Vec::new();
            }
            let mut out = vec![rest[0]];
            out.extend(rest[1..].iter().take_while(|c| c.0 != 0xc19c9e && TAKE_SITES.contains(&c.0)));
            out
        }
        fn stored(&self, at: u64) -> Option<u64> {
            self.memory.get(&at).copied()
        }
        /// The site in 0xc19650 or in 0xc157f0.
        fn at(&self, refresh: u32, start: u32) -> u32 {
            if self.func == 0xc157f0 { start } else { refresh }
        }
    }

    impl RefreshHost for Refresh {
        fn read_u8(&mut self, at: u64) -> u8 {
            if let Some(v) = self.stored(at) {
                return v as u8;
            }
            0
        }
        fn read_u16(&mut self, _: u64) -> u16 {
            0
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            if let Some(v) = self.stored(at) {
                return v as u32;
            }
            if self.func == 0xc157f0 {
                let next = |s: u32| self.r.next_is(s) as u32;
                return match at {
                    // the parts: on when their call follows
                    a if a == HANDLE + 0x280 => next(0xc15961),
                    a if a == HANDLE + 0x1c0 => next(0xc1598e),
                    a if a == HANDLE + 0x300 => if self.r.next_is(0xc159b2) { 0 } else { u32::MAX },
                    a if a == HANDLE + 0x200 => (self.r.traced.iter().any(|c| c.0 == 0xc159db) as u32) << 10,
                    a if a == HANDLE + 0x2e0 => if self.r.next_is(0xc15c15) { 0 } else { u32::MAX },
                    a if a == RECORD + 0x18a0 => next(0xc15b8f),
                    a if a == RECORD + 0x18a0 + 0x290 || a == RECORD + 0x18a0 + 0x294 || a == RECORD + 0x18a0 + 0x298 => {
                        u32::MAX
                    }
                    a if a == STACK + 0x48 => next(0xc15c97),
                    _ => 0,
                };
            }
            match at {
                // the counts of the two passes: a pass with calls counts 1 stack (u32::MAX when none is taken); the
                // first pass made no calls when one 0xc19bd0 shows and it filters nothing
                a if a == HANDLE + 0x208 => {
                    let block = self.block();
                    if block.is_empty() || self.markers == 1 && !block.iter().any(|c| c.1 == 0x63e790) {
                        self.pass = 2;
                        0
                    } else {
                        self.pass = 1;
                        if block.iter().any(|c| c.0 == 0xc1a15c) { 1 } else { u32::MAX }
                    }
                }
                a if a == HANDLE + 0x204 => {
                    self.pass = 2;
                    let block = self.block();
                    if block.is_empty() {
                        0
                    } else if block.iter().any(|c| c.0 == 0xc1a15c) {
                        1
                    } else {
                        u32::MAX
                    }
                }
                a if a == HANDLE + 0x308 => self.traced(0xc10c40) as u32,
                a if a == HANDLE + 0x200 => (self.traced(0xc1a830) as u32) << 7,
                a if a == LAUNCH_KIND_GLOBAL as u64 => {
                    let next = self.r.traced.get(self.r.calls.len()).map(|c| c.1);
                    LAUNCH_KIND.iter().position(|&f| Some(f) == next).unwrap_or(16) as u32
                }
                _ => 0,
            }
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            if let Some(v) = self.stored(at) {
                return v;
            }
            match at {
                CTX_AT => CTX,
                a if a == CTX + 0x50 => OWNER,
                a if a == BEHAVIOR + 0x70 => HANDLE,
                a if a == HANDLE + 0x70 => RECORDS,
                RECORDS => RECORD,
                // a stack node: the next one, the head after the last
                a if (NODES..HEAD).contains(&a) && (a - NODES) % 0x100 == 0x10 => {
                    let i = (a - NODES) / 0x100;
                    if i + 1 < self.stacks { a + 0x100 } else { HEAD }
                }
                a if (NODES..HEAD).contains(&a) && (a - NODES) % 0x100 == 0x28 => CTX,
                // 0xc157f0: a link is set when its 0x5f1510 follows
                a if self.func == 0xc157f0 && [0x278, 0x2a8, 0x1b0, 0x2d0].iter().any(|&o| a == HANDLE + o) => {
                    let site = match a - HANDLE {
                        0x278 => 0xc1591f,
                        0x2a8 => 0xc1594d,
                        0x1b0 => 0xc15bac,
                        _ => 0xc15bdd,
                    };
                    self.r.next_is(site) as u64
                }
                _ => 0,
            }
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            if at >= LOCALS {
                self.memory.insert(at, value as u64);
            }
        }
        fn write_u16(&mut self, _: u64, _: u16) {}
        fn write_u32(&mut self, at: u64, value: u32) {
            if at >= LOCALS {
                self.memory.insert(at, value as u64);
            }
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            if at >= LOCALS {
                self.memory.insert(at, value);
            }
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, _: u32) -> u64 {
            let at = self.locals;
            self.locals += 0x100;
            at
        }
        fn f16046d0(&mut self, _: u64) {
            panic!("a catalog object released to 0");
        }
        fn destroy(&mut self, _: u64) {
            panic!("a stack destroyed");
        }
        fn f63d5c0(&mut self, _: u64) -> u8 {
            self.call(0xc19691, 0x63d5c0);
            0
        }
        fn f63f900(&mut self, _: u64) -> u8 {
            let site = if self.func == 0xc157f0 {
                0xc1587c
            } else if self.r.calls.iter().any(|c| c.1 == 0x63f900) || self.pass != 0 {
                0xc19c9e
            } else {
                0xc19748
            };
            self.call(site, 0x63f900);
            0
        }
        fn f201da10(&mut self, _: u64, _: u64) {
            let site = if self.func == 0xc157f0 {
                0xc1588c
            } else if self.r.calls.iter().filter(|c| c.1 == 0x201da10).count() > 0 || self.pass != 0 {
                0xc19cb1
            } else {
                0xc19759
            };
            self.call(site, 0x201da10);
        }
        fn fc1b4e0(&mut self, _: u64, range: u64) {
            self.call(0xc19d2f, 0xc1b4e0);
            // the stacks visited: one 0x63e790 each with a filter, else one value call each
            let block: Vec<_> = self.r.traced[self.r.calls.len()..].iter().take_while(|c| TAKE_SITES.contains(&c.0)
                && c.0 != 0xc19c9e).copied().collect();
            let filtered = block.iter().filter(|c| c.0 == 0xc19dc1).count();
            let valued = block.iter().filter(|c| c.0 == 0xc19df0).count();
            self.stacks = filtered.max(valued) as u64;
            let first = NODES + 0x10;
            self.memory.insert(range, first);
            self.memory.insert(range + 8, HEAD);
            self.memory.insert(range + 0x10, self.stacks);
            self.memory.insert(range + 0x28, u64::MAX);
            self.memory.insert(range + 0x30, HEAD);
            self.memory.insert(range + 0x40, 0);
            self.memory.insert(range + 0x58, 0);
        }
        fn f63e790(&mut self, _: u64, _: u64) -> bool {
            self.call(0xc19dc1, 0x63e790);
            self.r.next_is(0xc19df0)
        }
        fn stack_value(&mut self, function: u32, _: u64, _: u64, _: u64) {
            self.call(0xc19df0, function);
        }
        fn stack_better(&mut self, function: u32, _: u64, _: u64) -> bool {
            self.call(0xc19dfd, function);
            true
        }
        fn launch_kind(&mut self, function: u32, _: u64, _: u64) {
            let i = LAUNCH_KIND.iter().position(|&f| f == function).unwrap();
            self.call(KIND_SITES[i], function);
        }
        fn a20a50(&mut self, _: u64, out: u64, _: u64) -> u64 {
            self.call(0xc1a08e, 0xa20a50);
            out
        }
        fn fc1b620(&mut self, _: u64, _: u64, _: u32, _: u32, _: u32) {
            self.call(0xc1a15c, 0xc1b620);
        }
        fn fc11d00(&mut self, _: u64, out: u64) {
            let site = self.at(0xc1984c, 0xc15c42);
            self.call(site, 0xc11d00);
            self.memory.insert(out, STACK);
        }
        fn fc1adf0(&mut self, _: u64, _: u64, _: u64, _: u32) {
            let site = self.at(0xc19865, 0xc15c5a);
            self.call(site, 0xc1adf0);
        }
        fn fc1a830(&mut self, _: u64, _: u32) {
            let site = self.at(0xc198c4, 0xc15c36);
            self.call(site, 0xc1a830);
        }
        fn fc13df0(&mut self, _: u64, _: u64, _: u64) {
            let site = self.at(0xc19938, 0xc15d6e);
            self.call(site, 0xc13df0);
        }
        fn fa9bcb0(&mut self, _: u64) -> u8 {
            let site = self.at(0xc19940, 0xc15d76);
            self.call(site, 0xa9bcb0);
            0
        }
        fn fc13f80(&mut self, _: u64, _: u8) {
            let site = self.at(0xc1994b, 0xc15d81);
            self.call(site, 0xc13f80);
        }
        fn fc16020(&mut self, _: u64) {
            let site = self.at(0xc19953, 0xc15d89);
            self.call(site, 0xc16020);
        }
        fn fc1da20(&mut self, _: u64, _: u64, _: u64) {
            let site = self.at(0xc19963, 0xc15da2);
            self.call(site, 0xc1da20);
        }
        fn fa96180(&mut self, _: u64, _: u64, _: u64, _: u64, _: u16) {
            let site = self.at(0xc19989, 0xc15dc8);
            self.call(site, 0xa96180);
        }
        fn fc133a0(&mut self, _: u64) {
            self.call(0xc199ed, 0xc133a0);
        }
        fn fa96540(&mut self, _: u64, _: u64) {
            self.call(0xc15809, 0xa96540);
        }
        fn link_empty(&mut self, link: u64) -> bool {
            let (site, then) = match link - HANDLE {
                0x278 => (0xc1591f, 0),
                0x2a8 => (0xc1594d, 0xc15961),
                0x1b0 => (0xc15bac, 0xc15bc0),
                _ => (0xc15bdd, 0xc15bf1),
            };
            self.call(site, 0x5f1510);
            !self.r.next_is(then)
        }
        fn fa95750(&mut self, _: u64, n: u32, _: u8) {
            let site = match n {
                0xd => 0xc15961,
                0xb => 0xc1598e,
                0x12 => 0xc159b2,
                0x21 => 0xc159db,
                0xe => 0xc15afb,
                1 => 0xc15b8f,
                0x1d => 0xc15bc0,
                0x1c => 0xc15bf1,
                _ => 0xc15c97,
            };
            self.call(site, 0xa95750);
        }
        fn fa95650(&mut self, _: u64, n: u32, _: u8) {
            let site = match n {
                7 => 0xc15a21,
                8 => 0xc15a98,
                _ => 0xc15c15,
            };
            self.call(site, 0xa95650);
        }
        fn fa9bc50(&mut self, _: u64, n: u32, _: u8) {
            self.call(if n == 7 { 0xc15a4e } else { 0xc15ac5 }, 0xa9bc50);
        }
        fn fc20e30(&mut self, _: u64) -> bool {
            self.call(0xc159fd, 0xc20e30);
            self.r.next_is(0xc15a0d)
        }
        fn fc20dc0(&mut self, _: u64) -> bool {
            self.call(0xc15a0d, 0xc20dc0);
            self.r.next_is(0xc15a21)
        }
        fn fc20dd0(&mut self, _: u64) -> bool {
            self.call(0xc15a70, 0xc20dd0);
            self.r.next_is(0xc15a84)
        }
        fn fc20d20(&mut self, _: u64) -> bool {
            self.call(0xc15a84, 0xc20d20);
            self.r.next_is(0xc15a98)
        }
        fn fc20b40(&mut self, _: u64) -> bool {
            self.call(0xc15ae7, 0xc20b40);
            self.r.next_is(0xc15afb)
        }
        fn f959fb0(&mut self, _: u64, _: u32) {
            self.call(0xc15d93, 0x959fb0);
        }
    }

    pub(crate) fn check_start(run: &Run) {
        let mut r = Refresh::new(run, 0xc157f0);
        buff_start(&mut r, BEHAVIOR, CTX_AT);
        r.r.check();
    }

    pub(crate) fn check_refresh(run: &Run) {
        let mut r = Refresh::new(run, 0xc19650);
        buff_refresh(&mut r, BEHAVIOR, CTX_AT);
        r.r.check();
    }

    #[test]
    fn refreshes_in_the_trace_format() {
        // the first pass with no count, the second takes one stack
        check_refresh(&parse(
            "call 1 0 c19650 a5797a c19691:63d5c0 c19748:63f900 c19759:201da10 0:c19bd0 c19c9e:63f900 \
             c19cb1:201da10 c19d2f:c1b4e0 c19df0:c10c50 c19dfd:c10c20 c1a15c:c1b620 c1984c:c11d00 c19865:c1adf0 \
             c19938:c13df0 c19940:a9bcb0 c1994b:c13f80 c19953:c16020 c19963:c1da20 c19989:a96180 c199ed:c133a0\n",
            None,
        )[0]);
        // both passes: the first filters two stacks and takes one, the second finds none
        check_refresh(&parse(
            "call 1 0 c19650 a5797a c19691:63d5c0 c19748:63f900 c19759:201da10 0:c19bd0 c19c9e:63f900 \
             c19cb1:201da10 c19d2f:c1b4e0 c19dc1:63e790 c19dc1:63e790 c19df0:c10c50 c19dfd:c10c20 c1a15c:c1b620 \
             0:c19bd0 c19c9e:63f900 c19cb1:201da10 c19d2f:c1b4e0 c1984c:c11d00 c19865:c1adf0 c19938:c13df0 \
             c19940:a9bcb0 c1994b:c13f80 c19953:c16020 c19963:c1da20 c19989:a96180 c199ed:c133a0\n",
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
