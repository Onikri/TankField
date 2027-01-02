//! Behavior events and the value behaviors (Base98785).
//!
//! `0xa58ab0(holder, event)` ([`behaviors_event`]) hands an event to the behaviors of a holder (iterator `0xb9c000` /
//! `0xb9c0b0`): each behavior whose event bits (`node + 0x59 + kind`, one per slot) are set gets its virtual
//! `+0x168(event)`; events 7 and 8 go in the order of the behaviors' priorities (`node + 0x51` / `+0x49` per slot,
//! sorted by `0xa563e0` and an insertion pass with `0xa576e0`), skipping those with `+0x78 & 1`. Then the event's
//! virtual `+8`.
//!
//! The behaviors of vtable `0x26f02c8` (no RTTI; neutral names) keep a value `+0xc0`: their `+0x168`
//! ([`value_event`], `0xc39ae0`) takes event 0 of their own source and sets the value ([`value_set`], `0xc39ed0`,
//! clamped to the record's `+0x10..=+0x14`; events 0xe and 0xd to the behaviors, thresholds `+0x1d8` and steps
//! `+0x1f0` (`0xc3aa50`), up / down `0xc3ab90`, `0xc393a0`), then flush their queue `+0xd8` ([`queue_flush`],
//! `0xc39670`): each item ([`queue_item`], `0xc38f40`) runs its effect (`0xa96180`) and its message.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xa58ab0..0xa58d88`, `0xa58440..0xa58871`,
//! `0xa58910..0xa5896d`, `0xc39ae0..0xc39cbf`, `0xc39ed0..0xc3a2ea` with its tables at image `0xc3a2ec`, `0xc3a304`,
//! `0xc39670..0xc396fd`, `0xc38f40..0xc39396`, `0x9b8a00..0x9b8b2c`); the vtable at image `0x26f02c8` (`0xc39ae0` at `+0x168`), the event
//! vtables `0x26f0458` (event 0xe) and `0x26f0448` (event 0xd).

/// The events [`value_set`] sends: their vtables and kinds.
pub const EVENT_E: u32 = 0x26f0458;
pub const EVENT_D: u32 = 0x26f0448;
/// `0xa576e0`: the priority compare (handed to `0xa563e0`).
pub const COMPARE: u32 = 0xa576e0;
/// [`queue_item`]'s images: the empty name `0x2f2f7d0`, the kind names `0x2f743e8` (C strings by the item's `+8`),
/// the shared empty reference `0x338aba8` with its guard `0x338abb0` and exit function `0x25d2650`.
pub const NO_NAME: u32 = 0x2f2f7d0;
pub const KIND_NAMES: u32 = 0x2f743e8;
pub const EMPTY_REF: u32 = 0x338aba8;
pub const EMPTY_GUARD: u32 = 0x338abb0;
pub const EMPTY_EXIT: u32 = 0x25d2650;
/// The units ([`crate::entry_list`]): count `0x34f02c4`, page pointer words `0x34f02c8`, keys `0x32c38b4` (xor, low
/// word) / `0x32c55d0` (add, high word); `0x2f0` bytes a unit, its id at `+0x10`.
pub const UNIT_COUNT: u32 = 0x34f02c4;
pub const UNIT_PAGES: u32 = 0x34f02c8;
pub const UNIT_XOR_KEY: u32 = 0x32c38b4;
pub const UNIT_ADD_KEY: u32 = 0x32c55d0;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it (0: a tail jump).
pub trait ValueHost {
    fn read_u8(&mut self, at: u64) -> u8;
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
    /// The behaviors' iterator: `0xb9c000(&it)`, `0xb9c0b0(&it)` (`it` = {holder, node, slot}).
    fn fb9c000(&mut self, ret: u32, it: u64);
    fn fb9c0b0(&mut self, ret: u32, it: u64);
    /// The list: `0xa56540(at)`, `0xa59df0(list, n, at, k)`, `0x1a28750(p, 0, bytes)` (zeroing), `0xa56a70(list)`.
    fn fa56540(&mut self, ret: u32, at: u64);
    fn fa59df0(&mut self, ret: u32, list: u64, n: u32, at: u32, k: u32);
    fn f1a28750(&mut self, ret: u32, p: u64, value: u32, bytes: u64);
    fn fa56a70(&mut self, ret: u32, list: u64);
    /// `0xa563e0(begin, end, compare)`, `0xa576e0(&a, &b)`.
    fn fa563e0(&mut self, ret: u32, begin: u64, end: u64, compare: u64);
    fn fa576e0(&mut self, ret: u32, a: u64, b: u64) -> i32;
    /// `0xa58ab0(holder, event)`: [`behaviors_event`].
    fn fa58ab0(&mut self, _ret: u32, holder: u64, event: u64)
    where
        Self: Sized,
    {
        behaviors_event(self, holder, event)
    }
    /// `0xaa8800(unit)`: a unit of event 0xd's set.
    fn faa8800(&mut self, ret: u32, unit: u64);
    /// `0xa9af00(behavior, event)`.
    fn fa9af00(&mut self, ret: u32, behavior: u64, event: u64);
    /// `0x16046d0(object)`: the release at 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// `0xc3aa50(behavior, at, &change)`, `0xc3ab90(behavior, at, &change)`, `0xc393a0(behavior, &source)`.
    fn fc3aa50(&mut self, ret: u32, behavior: u64, at: u64, change: u64);
    fn fc3ab90(&mut self, ret: u32, behavior: u64, at: u64, change: u64);
    fn fc393a0(&mut self, ret: u32, behavior: u64, source: u64);
    /// `0xc39670(queue)`: [`queue_flush`].
    fn fc39670(&mut self, _ret: u32, queue: u64)
    where
        Self: Sized,
    {
        queue_flush(self, queue)
    }
    /// `0x9ba3a0(at, x)`: the event's list freed.
    fn f9ba3a0(&mut self, ret: u32, at: u64, x: u64);
    /// `0xc38f40(owner, &item)`: [`queue_item`].
    fn fc38f40(&mut self, _ret: u32, owner: u64, item: u64)
    where
        Self: Sized,
    {
        queue_item(self, owner, item)
    }
    /// `0x5f1510(at)`, `0x5f1210(at)`: empty links.
    fn f5f1510(&mut self, ret: u32, at: u64) -> bool;
    fn f5f1210(&mut self, ret: u32, at: u64) -> bool;
    /// `0xa96180(behavior, &out, &link, &ctx, value)` ([`crate::behavior_effect`]).
    fn fa96180(&mut self, ret: u32, behavior: u64, out: u64, link: u64, ctx_at: u64, value: u16);
    /// `0x63f900(at)`, `0x63d5c0(at)`: flags of the instance's `+0x50 + 0x238`.
    fn f63f900(&mut self, ret: u32, at: u64) -> u8;
    fn f63d5c0(&mut self, ret: u32, at: u64) -> u8;
    /// The message: `0x1b2ad50(out, &piece, 0x48, 1)`, `0x201d800(&handle, &out)` (the address of the result),
    /// `0x1a21ec4(f)` (exit function), `0x1b77a50(out, &ref, at, &ctx, f1, f2, at)`, `0x1aba6d0(x, at)`,
    /// `0xadddf0(item, at, at, at, a, b, c, d)`, `0x9b2ea0(at)`, `0x1b7b740(at)`, `0x1b2af70(at)`,
    /// `0x73beb0(f2, &a, &b, &c, x, y)`.
    fn f1b2ad50(&mut self, ret: u32, out: u64, piece: u64, n: u32, k: u32);
    fn f201d800(&mut self, ret: u32, handle_at: u64, out: u64) -> u64;
    fn f1a21ec4(&mut self, ret: u32, f: u64);
    #[allow(clippy::too_many_arguments)]
    fn f1b77a50(&mut self, ret: u32, out: u64, r: u64, at: u64, ctx: u64, f1: u8, f2: u8, x: u64);
    fn f1aba6d0(&mut self, ret: u32, x: u64, at: u64);
    #[allow(clippy::too_many_arguments)]
    fn fadddf0(&mut self, ret: u32, item: u64, a: u64, b: u64, c: u64, d: u32, e: u32, f: u32, g: u32);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    fn f1b7b740(&mut self, ret: u32, at: u64);
    fn f1b2af70(&mut self, ret: u32, at: u64);
    #[allow(clippy::too_many_arguments)]
    fn f73beb0(&mut self, ret: u32, f2: u8, a: u64, b: u64, c: u64, x: u32, y: u32);
}

fn copy16<H: ValueHost>(h: &mut H, dst: u64, src: u64) {
    let a = h.read_u64(src);
    let b = h.read_u64(src + 8);
    h.write_u64(dst, a);
    h.write_u64(dst + 8, b);
}

/// A catalog handle held: `[at]` with its object's `+0x78` raised by `0x100` (written at `held`).
fn hold<H: ValueHost>(h: &mut H, at: u64, held: u64) -> u64 {
    let handle = h.read_u64(at);
    h.write_u64(held, handle);
    if handle & !0x1f != 0 {
        let p = handle & !0x1f;
        let v = h.read_u32(p + 0x78);
        h.write_u32(p + 0x78, v.wrapping_add(0x100));
    }
    handle
}

/// A held handle let go: `[object + 0x78] -= 0x100`, at 0 `0x16046d0(object)`.
fn release<H: ValueHost>(h: &mut H, handle: u64, ret: u32) {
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

fn record<H: ValueHost>(h: &mut H, handle: u64) -> u64 {
    let data = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(data + (handle & 0x1f) * 8)
}

/// `0xa58440(list)`: a new zeroed entry at the end (16 bytes); its address. A list `{count, capacity, step, ptr,
/// inline..}` past its inline room moves to the heap first (`0xa59df0(list, 0x41, 0, 0x41)`, the `0x40` inline entries
/// copied); past its capacity it grows (`0xa59df0`), otherwise the slot is opened (`0xa58910`: the entries from it
/// moved up, the slot zeroed by `0x1a28750`).
pub fn list_push<H: ValueHost>(h: &mut H, list: u64) -> u64 {
    let count = h.read_u32(list);
    let cap = h.read_u32(list + 8);
    if count.wrapping_add(1) > cap && h.read_u32(list + 0xc) == 0 && h.read_u64(list + 0x10) == list + 0x18 {
        h.write_u32(list + 8, 0);
        h.write_u64(list + 0x10, 0);
        h.write_u32(list + 0xc, 0x10);
        h.write_u32(list, 0);
        h.fa59df0(0xa584a4, list, 0x41, 0, 0x41);
        let v = h.read_u32(list);
        h.write_u32(list, v.wrapping_add(0x40));
        let p = h.read_u64(list + 0x10);
        for i in (0..0x400).step_by(16) {
            copy16(h, p + i, list + 0x18 + i);
        }
    }
    let count = h.read_u32(list);
    let cap = h.read_u32(list + 8);
    if count.wrapping_add(1) > cap {
        let need = count.wrapping_sub(cap).wrapping_add(1);
        let step = h.read_u32(list + 0xc);
        let grow = if step >= need { step } else { need };
        h.fa59df0(0xa5882a, list, grow.wrapping_add(cap), count, 1);
    } else {
        // 0xa58910(list, count, 1)
        let n = h.read_u32(list).wrapping_sub(count);
        let p = h.read_u64(list + 0x10);
        let mut src = p + (n as u64 + count as u64) * 16;
        let mut dst = src + 16;
        for _ in 0..n {
            src -= 16;
            dst -= 16;
            copy16(h, dst, src);
        }
        let p = h.read_u64(list + 0x10);
        h.f1a28750(0xa5883a, p + count as u64 * 16, 0, 16);
    }
    let v = h.read_u32(list);
    h.write_u32(list, v.wrapping_add(1));
    let p = h.read_u64(list + 0x10);
    let e = p + count as u64 * 16;
    h.write_u64(e, 0);
    h.write_u8(e + 8, 0);
    h.write_u32(e + 0xc, 0);
    let n = h.read_u32(list) as u64;
    h.read_u64(list + 0x10).wrapping_sub(0x10) + n * 16
}

/// `0xa58ab0(holder, event)`: see the module. The iterator `{holder, node, slot}` starts at `[[holder + 0x18]] & !1`.
pub fn behaviors_event<H: ValueHost>(h: &mut H, holder: u64, event: u64) {
    let rsp = h.local(0x4c0);
    let it = rsp + 0x20;
    let first = |h: &mut H| {
        let p = h.read_u64(holder + 0x18);
        if p != 0 { h.read_u64(p) & !1 } else { 0 }
    };
    let bit = |h: &mut H, node: u64| {
        let slot = h.read_u8(it + 0x10);
        let kind = h.read_u32(event + 8) as u64;
        let mask = (1u32 << (slot & 0x1f)) as u8;
        (h.read_u8(node + kind + 0x59) & mask != 0, slot)
    };
    let kind = h.read_u32(event + 8);
    let order = match kind {
        7 => Some(0x51u64),
        8 => Some(0x49),
        _ => None,
    };
    let Some(order) = order else {
        let f = first(h);
        h.write_u64(it, holder);
        h.write_u64(it + 8, f);
        h.write_u16(it + 0x10, 0x100);
        h.fb9c000(0xa58b0e, it);
        loop {
            let node = h.read_u64(it + 8);
            if node == 0 {
                break;
            }
            let (on, slot) = bit(h, node);
            if on {
                let b = h.read_u64(node + slot as u64 * 8 + 8);
                h.virtual_call(0xa58b4b, b, 0x168, &[event]);
            }
            h.fb9c0b0(0xa58b55, it);
        }
        h.virtual_call(0, event, 8, &[]);
        return;
    };
    let list = rsp + 0x50;
    h.write_u32(list, 0);
    h.fa56540(0xa58b94, rsp + 0x68);
    h.write_u64(list + 8, 0x40);
    h.write_u64(list + 0x10, rsp + 0x68);
    let (mut low, mut high) = (0i8, 0i8);
    let f = first(h);
    h.write_u64(it, holder);
    h.write_u64(it + 8, f);
    h.write_u16(it + 0x10, 0x100);
    h.fb9c000(0xa58bdd, it);
    loop {
        let node = h.read_u64(it + 8);
        if node == 0 {
            break;
        }
        let (on, slot) = bit(h, node);
        if on {
            let e = list_push(h, list);
            let node = h.read_u64(it + 8);
            let slot = h.read_u8(it + 0x10) as u64;
            let b = h.read_u64(node + slot * 8 + 8);
            h.write_u64(e, b);
            let p = h.read_u8(node + slot + order) as i8;
            h.write_u8(e + 8, p as u8);
            let n = h.read_u32(list).wrapping_sub(1);
            h.write_u32(e + 0xc, n);
            low = low.min(p);
            high = high.max(p);
        }
        let _ = slot;
        h.fb9c0b0(0xa58c6f, it);
    }
    if low != high {
        let base = h.read_u64(list + 0x10);
        let end = (h.read_u32(list) as u64) * 16 + base;
        let compare = h.global(COMPARE);
        h.fa563e0(0xa58ca4, base, end, compare);
        let (tmp, key) = (rsp + 0x20, rsp + 0x38);
        let mut cur = base + 0x10;
        while cur < end {
            if h.fa576e0(0xa58cc5, cur - 0x10, cur) >= 0 {
                copy16(h, tmp, cur);
                copy16(h, key, cur);
                let mut dst = cur;
                let mut at = cur - 0x10;
                loop {
                    copy16(h, dst, at);
                    dst = at;
                    if at <= base {
                        break;
                    }
                    at -= 0x10;
                    if h.fa576e0(0xa58cff, key, at) >= 0 {
                        break;
                    }
                }
                copy16(h, dst, tmp);
            }
            cur += 0x10;
        }
    }
    let n = h.read_u32(list);
    for i in 0..n as u64 {
        let p = h.read_u64(list + 0x10);
        let b = h.read_u64(p + i * 16);
        if h.read_u8(b + 0x78) & 1 == 0 {
            h.virtual_call(0xa58d5b, b, 0x168, &[event]);
        }
    }
    h.fa56a70(0xa58d6f, list);
    h.virtual_call(0, event, 8, &[]);
}

/// `0x9b8a00(event)`: event 0xd's virtual `+8` (tail of [`behaviors_event`]). Its set of unit ids (a tree with the
/// header at `+0x48`: root `+0`, first `+8`, last `+0x10`; nodes: parent `+0`, left `+8`, right `+0x10`, id `+0x20`)
/// in order: each id other than 0 and -1 whose unit (page `id >> 22`, below the count) has that id gets `0xaa8800`.
/// Then the tree freed (`0x9ba3a0(event + 0x40, root)`) and emptied.
pub fn unit_set_end<H: ValueHost>(h: &mut H, event: u64) {
    let end = event + 0x48;
    let mut n = h.read_u64(event + 0x50);
    while n != end {
        let id = h.read_u32(n + 0x20);
        if id.wrapping_sub(1) <= 0xffff_fffd {
            let index = id >> 22;
            let count = h.global(UNIT_COUNT);
            if index < h.read_u32(count) {
                let pages = h.global(UNIT_PAGES);
                let word = pages + (index as u64 >> 4) * 8;
                let xor = h.global(UNIT_XOR_KEY);
                let add = h.global(UNIT_ADD_KEY);
                let lo = h.read_u32(word) ^ h.read_u32(xor);
                let hi = h.read_u32(word + 4).wrapping_add(h.read_u32(add));
                let unit = (((hi as u64) << 32) | lo as u64) + (index & 0xf) as u64 * 0x2f0;
                if h.read_u32(unit + 0x10) == id {
                    h.faa8800(0x9b8a92, unit);
                }
            }
        }
        let right = h.read_u64(n + 0x10);
        if right != 0 {
            n = right;
            loop {
                let left = h.read_u64(n + 8);
                if left == 0 {
                    break;
                }
                n = left;
            }
        } else {
            let mut c = n;
            let mut p = h.read_u64(n);
            if c == h.read_u64(p + 0x10) {
                loop {
                    c = p;
                    p = h.read_u64(p);
                    if c != h.read_u64(p + 0x10) {
                        break;
                    }
                }
            }
            n = if h.read_u64(c + 0x10) != p { p } else { c };
        }
    }
    let root = h.read_u64(event + 0x48);
    h.f9ba3a0(0x9b8b06, event + 0x40, root);
    h.write_u64(event + 0x50, end);
    h.write_u64(event + 0x58, end);
    h.write_u64(end, 0);
    h.write_u64(event + 0x68, 0);
}

/// `0xc39ae0(behavior, event)`: `0xa9af00`; for event 0 its source `+0x10` (held: virtual `+0x10` / `+0x18`) when it
/// is the catalog's `+0x1c0` (held too): the value set ([`value_set`]) by the event's `+0x18` way (0: add `+0x1c`, 1:
/// scale, 2: set, 3: the lower, 4: the higher; other: none) with the event's `+0x20` source id (0 or -1: the
/// behavior's `+0x38`'s `+0x10`).
pub fn value_event<H: ValueHost>(h: &mut H, b: u64, event: u64) {
    h.fa9af00(0xc39af2, b, event);
    if h.read_u32(event + 8) != 0 {
        return;
    }
    let rsp = h.local(0x80);
    let src = h.read_u64(event + 0x10);
    if src != 0 {
        h.virtual_call(0xc39b27, src, 0x10, &[]);
    }
    let held = hold(h, b + 0x70, rsp + 0x70);
    let own = h.read_u64((held & !0x1f) + 0x1c0);
    if own != 0 {
        h.virtual_call(0xc39bc0, own, 0x10, &[]);
    }
    let held = h.read_u64(rsp + 0x70);
    release(h, held, 0xc39be8);
    if src == own {
        let id = rsp + 0x68;
        let v = h.read_u32(event + 0x20);
        h.write_u32(id, v);
        if v.wrapping_add(1) & !1 == 0 {
            let p = h.read_u64(b + 0x38);
            let v = h.read_u32(p + 0x10);
            h.write_u32(id, v);
        }
        let by = h.read_u32(event + 0x1c);
        let cur = h.read_u32(b + 0xc0);
        let value = match h.read_u32(event + 0x18) {
            0 => Some(cur.wrapping_add(by)),
            1 => Some(((cur as i32 as i64 * by as i32 as i64) >> 12) as u32),
            2 => Some(by),
            3 => Some(if (cur as i32) < by as i32 { cur } else { by }),
            4 => Some(if (cur as i32) < by as i32 { by } else { cur }),
            _ => None,
        };
        if let Some(v) = value {
            value_set(h, b, v, id);
        }
    }
    if own != 0 {
        h.virtual_call(0xc39c9b, own, 0x18, &[]);
    }
    if src != 0 {
        h.virtual_call(0xc39ca9, src, 0x18, &[]);
    }
}

/// One compare of [`value_set`]'s thresholds (ops 0..=5: `==`, `!=`, `<`, `>`, `<=`, `>=`); `None` above 5.
fn compare(op: i32, a: u32, b: u32) -> Option<bool> {
    let (a, b) = (a as i32, b as i32);
    Some(match op {
        0 => a == b,
        1 => a != b,
        2 => a < b,
        3 => a > b,
        4 => a <= b,
        5 => a >= b,
        _ => return None,
    })
}

/// `0xc39ed0(behavior, value, &source)`: the value clamped to the record's `+0x10..=+0x14`; unchanged, nothing.
/// Otherwise event 0xe (`0x26f0458`) to the `+0x38`'s behaviors `+0x148` with its `+0x159 & 0x80`; `+0xc0` = the
/// value; event 0xd (`0x26f0448`) with `& 0x40`; `+0xe0` raised. The change `{6, new, old, source}`: each threshold
/// (`+0x1d8`, `+0x1c8` of them, 0x28 bytes: op, value) the old one did not meet and the new one does, and each step
/// (`+0x1f0`, `+0x1e0`: size, up only, down only, per step) crossed: `0xc3aa50`. Up `0xc3ab90(+0x1f8)`, down
/// `0xc3ab90(+0x210)`; `0xc393a0`, the queue `+0xd8` flushed ([`queue_flush`]), event 0xd's list freed (`0x9ba3a0`).
pub fn value_set<H: ValueHost>(h: &mut H, b: u64, value: u32, source: u64) {
    let rsp = h.local(0x100);
    let rbp = rsp + 0x77;
    let at = rbp + 0x6f;
    h.write_u32(at, value);
    let held = hold(h, b + 0x70, rbp + 0x67);
    let old = h.read_u32(b + 0xc0);
    let rec = record(h, held);
    let lo = h.read_u32(rec + 0x10);
    let hi = h.read_u32(rec + 0x14);
    let v = if (h.read_u32(at) as i32) < lo as i32 { lo } else { h.read_u32(at) };
    let new = if (v as i32) < hi as i32 { v } else { hi };
    h.write_u32(at, new);
    if new != old {
        changed(h, b, rbp, held, old, new, source);
    }
    let held = h.read_u64(rbp + 0x67);
    release(h, held, 0xc3a2df);
}

fn changed<H: ValueHost>(h: &mut H, b: u64, rbp: u64, held: u64, old: u32, new: u32, source: u64) {
    let e1 = rbp - 0x59;
    let vt = h.global(EVENT_E);
    h.write_u32(e1 + 8, 0xe);
    h.write_u64(e1, vt);
    let mut t = h.read_u64(b + 0x38);
    if h.read_u8(t + 0x159) & 0x80 != 0 {
        h.fa58ab0(0xc39fe2, t + 0x148, e1);
        t = h.read_u64(b + 0x38);
    }
    h.write_u32(b + 0xc0, new);
    let e2 = rbp - 0x49;
    h.write_u32(e2 + 8, 0xd);
    h.write_u64(e2 + 0x38, e2 + 0x10);
    h.write_u64(e2 + 0x40, e2 + 0x10);
    h.write_u64(e2 + 0x50, e2 + 0x48);
    h.write_u64(e2 + 0x58, e2 + 0x48);
    let vt = h.global(EVENT_D);
    h.write_u64(e2, vt);
    h.write_u64(e2 + 0x48, 0);
    h.write_u8(e2 + 0x60, 0);
    h.write_u64(e2 + 0x68, 0);
    if h.read_u8(t + 0x159) & 0x40 != 0 {
        h.fa58ab0(0xc3a04a, t + 0x148, e2);
    }
    let v = h.read_u32(b + 0xe0);
    h.write_u32(b + 0xe0, v.wrapping_add(1));
    let change = rbp - 0x69;
    let now = h.read_u32(b + 0xc0);
    h.write_u32(change + 4, now);
    let s = h.read_u32(source);
    h.write_u32(change + 0xc, s);
    h.write_u32(change, 6);
    h.write_u32(change + 8, old);
    let cat = held & !0x1f;
    let list = h.read_u64(cat + 0x1d8);
    let n = h.read_u32(cat + 0x1c8) as u64;
    for i in 0..n {
        let e = list + i * 0x28;
        let op = h.read_u32(e) as i32;
        let mark = h.read_u32(e + 4);
        if compare(op, old, mark) == Some(false) {
            let cur = h.read_u32(b + 0xc0);
            if compare(op, cur, mark) == Some(true) {
                h.fc3aa50(0xc3a166, b, e + 8, change);
            }
        }
    }
    let list = h.read_u64(cat + 0x1f0);
    let n = h.read_u32(cat + 0x1e0) as u64;
    for i in 0..n {
        let e = list + i * 0x28;
        let size = h.read_u32(e) as i32 as i64;
        if size <= 0 {
            continue;
        }
        let cur = h.read_u32(b + 0xc0) as i32 as i64;
        let old = old as i32 as i64;
        if h.read_u8(e + 4) != 0 && old >= cur {
            continue;
        }
        if h.read_u8(e + 5) != 0 && cur >= old {
            continue;
        }
        let a = (((cur << 12) / size) as i32) >> 12;
        let c = (((old << 12) / size) as i32) >> 12;
        let steps = a.wrapping_sub(c).wrapping_abs();
        if steps == 0 {
            continue;
        }
        if h.read_u8(e + 6) != 0 {
            if steps > 0 {
                for _ in 0..steps {
                    h.fc3aa50(0xc3a210, b, e + 8, change);
                }
            }
        } else {
            h.fc3aa50(0xc3a228, b, e + 8, change);
        }
    }
    let cur = h.read_u32(b + 0xc0) as i32;
    if cur > old as i32 {
        h.fc3ab90(0xc3a277, b, cat + 0x1f8, change);
    } else if cur < old as i32 {
        h.fc3ab90(0xc3a277, b, cat + 0x210, change);
    }
    h.fc393a0(0xc3a282, b, source);
    h.fc39670(0xc3a28e, b + 0xd8);
    let x = h.read_u64(e2 + 0x48);
    h.f9ba3a0(0xc3a29b, e2 + 0x40, x);
}

/// `0xc39670(queue)`: a nested flush (`+8` above 1) only lowers `+8`. Otherwise each item (`+0x10`, `+0x18` of them,
/// 0x18 bytes) copied and run by [`queue_item`] with the owner `[queue]`; `+8` lowered, `+0x18 = 0`.
pub fn queue_flush<H: ValueHost>(h: &mut H, q: u64) {
    let depth = h.read_u32(q + 8);
    if depth != 1 {
        h.write_u32(q + 8, depth.wrapping_sub(1));
        return;
    }
    let item = h.local(0x18);
    let mut i = 0u32;
    while (i as u64) < h.read_u64(q + 0x18) {
        let e = h.read_u64(q + 0x10) + i as u64 * 0x18;
        let owner = h.read_u64(q);
        let p = h.read_u64(e);
        h.write_u64(item, p);
        for k in (8..0x18).step_by(4) {
            let v = h.read_u32(e + k);
            h.write_u32(item + k, v);
        }
        h.fc38f40(0xc396cd, owner, item);
        i += 1;
    }
    let depth = h.read_u32(q + 8);
    h.write_u32(q + 8, depth.wrapping_sub(1));
    h.write_u64(q + 0x18, 0);
}

/// `0xc38f40(owner, &item)`: nothing without the owner's context `+0xd0`. The item's `[+0]` entry: its link `+8` (not
/// empty) runs the effect (`0xa96180`), its `+0x10` (not empty) into `+0xb8`. With a name (`+0x18` of the entry's
/// `[+0]`) the message: `0x1b2ad50`, the catalog's `+0x30` reference (`0x201d800`, else the shared empty one),
/// `0x1b77a50`, `0x1aba6d0`, `0xadddf0` and their ends. With the catalog's `+0x160` bit 12: `0x73beb0` with the names
/// and the kind name of the item's `+8`.
pub fn queue_item<H: ValueHost>(h: &mut H, owner: u64, item: u64) {
    if h.read_u64(owner + 0xd0) & !1 == 0 {
        return;
    }
    let rsp = h.local(0x1c0);
    let rbp = rsp + 0x100;
    let entry = h.read_u64(item);
    if h.read_u64(entry + 8) != 0 && !h.f5f1510(0xc38f92, entry + 8) {
        h.write_u16(rsp + 0x20, 0);
        h.fa96180(0xc38fb3, owner, rbp + 0x40, entry + 8, owner + 0xd0, 0);
    }
    if h.read_u64(entry + 0x10) != 0 && !h.f5f1210(0xc38fc7, entry + 0x10) {
        let v = h.read_u64(entry + 0x10);
        h.write_u64(owner + 0xb8, v);
    }
    let ctx = |h: &mut H| {
        let c = h.read_u64(owner + 0xd0) & !1;
        h.read_u64(c + 0x50) + 0x238
    };
    let at = ctx(h);
    let f1 = h.f63f900(0xc38ff0, at);
    h.write_u8(rbp + 0xb0, f1);
    let at = ctx(h);
    let f2 = h.f63d5c0(0xc39011, at);
    h.write_u8(rbp + 0xa0, f2);
    let held_at = rsp + 0x40;
    hold(h, owner + 0x70, held_at);
    let no_name = h.global(NO_NAME);
    let text = |h: &mut H, s: u64| {
        let ptr = if (h.read_u32(s + 4) >> 1) & 1 != 0 { h.read_u64(s + 8) } else { s + 8 };
        (ptr, (h.read_u32(s) >> 2) as u64)
    };
    let p = h.read_u64(entry);
    let name = if p != 0 { p + 0x18 } else { no_name };
    let mut flag = f2;
    if h.read_u32(name) >= 4 {
        let (ptr, len) = text(h, name);
        h.write_u64(rsp + 0x60, ptr);
        h.write_u64(rsp + 0x68, len);
        h.f1b2ad50(0xc390f4, rbp - 0x50, rsp + 0x60, 0x48, 1);
        let r = h.f201d800(0xc39102, held_at, rbp - 0x80);
        let got = h.read_u64(r);
        let refs = if got != 0 {
            got + 0x30
        } else {
            let guard = h.global(EMPTY_GUARD);
            let g = h.read_u32(guard);
            if g & 1 == 0 {
                let empty = h.global(EMPTY_REF);
                h.write_u64(empty, 0);
                h.write_u32(guard, g | 1);
                let f = h.global(EMPTY_EXIT);
                h.f1a21ec4(0xc3913a, f);
            }
            h.global(EMPTY_REF)
        };
        h.write_u64(rsp + 0x48, 0);
        let o = h.read_u64(refs);
        if o != 0 {
            h.virtual_call(0xc39158, o, 0x10, &[]);
            let old = h.read_u64(rsp + 0x48);
            if old != 0 {
                h.virtual_call(0xc39168, old, 0x18, &[]);
            }
        }
        let o = h.read_u64(refs);
        h.write_u64(rsp + 0x48, o);
        let f1 = h.read_u8(rbp + 0xb0);
        let f2 = h.read_u8(rbp + 0xa0);
        h.f1b77a50(0xc391a8, rbp - 0x20, rsp + 0x48, rbp - 0x50, owner + 0xd0, f1, f2, item + 0x14);
        let o = h.read_u64(rsp + 0x48);
        if o != 0 {
            h.virtual_call(0xc391b8, o, 0x18, &[]);
        }
        let t = h.read_u64(owner + 0x38);
        let x = h.read_u64(t + 0x210);
        h.f1aba6d0(0xc391cc, x, rbp - 0x20);
        let held = h.read_u64(held_at);
        let rec = record(h, held);
        let t = h.read_u64(owner + 0x38);
        let v = h.read_u32(t + 0x10);
        h.write_u32(rbp + 0xb8, v);
        let r = h.f201d800(0xc3920b, held_at, rbp - 0x78);
        let (d, e, f, g) =
            (h.read_u32(item + 0xc), h.read_u32(item + 0x10), h.read_u32(rec + 0x14), h.read_u32(rec + 0x10));
        h.fadddf0(0xc3923f, entry, rbp + 0xb8, r, item + 0x14, d, e, f, g);
        h.f9b2ea0(0xc39248, rbp + 0x20);
        h.f1b7b740(0xc39251, rbp - 0x20);
        h.f1b2af70(0xc3925a, rbp - 0x50);
        flag = h.read_u8(rbp + 0xa0);
    }
    let held = h.read_u64(held_at);
    let cat = held & !0x1f;
    if (h.read_u32(cat + 0x160) >> 0xc) & 1 != 0 {
        let p = h.read_u64(entry);
        let s = if p != 0 { p + 0x18 } else { no_name };
        let (ptr, len) = text(h, s);
        h.write_u64(rbp - 0x70, ptr);
        h.write_u64(rbp - 0x68, len);
        let c = h.read_u64(cat + 0x1c0);
        let s = if c != 0 { c + 0x18 } else { no_name };
        let (ptr, len) = text(h, s);
        h.write_u64(rbp - 0x60, ptr);
        h.write_u64(rbp - 0x58, len);
        let names = h.global(KIND_NAMES);
        let k = h.read_u32(item + 8) as u64;
        let c = h.read_u64(names + k * 8);
        let mut n = 0u64;
        while h.read_u8(c + n) != 0 {
            n += 1;
        }
        h.write_u64(rsp + 0x70, c);
        h.write_u64(rsp + 0x78, n);
        let (x, y) = (h.read_u32(item + 0xc), h.read_u32(item + 0x10));
        h.f73beb0(0xc39343, flag, rbp - 0x60, rbp - 0x70, rsp + 0x70, x, y);
    }
    let held = h.read_u64(held_at);
    release(h, held, 0xc39380);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const HOLDER: u64 = 0x10_0000;
    const EVENT: u64 = 0x11_0000;
    const NODE: u64 = 0x12_0000;
    const BEH: u64 = 0x20_0000;
    const CAT: u64 = 0x21_0000;
    const DATA: u64 = 0x22_0000;
    const REC: u64 = 0x23_0000;
    const SRC: u64 = 0x24_0000;
    const OTHER: u64 = 0x25_0000;
    const T38: u64 = 0x26_0000;
    const QUEUE: u64 = 0x27_0000;
    const ITEM: u64 = 0x28_0000;
    const ENTRY: u64 = 0x29_0000;
    const UNITS: u64 = 0x2a_0000;
    const SET: u64 = 0x2b_0000;

    struct Values {
        r: Recorder,
        func: u32,
        mem: HashMap<u64, u8>,
        locals: u64,
        /// c39ae0: the value is set (its calls are in the trace)
        sets: bool,
    }

    impl Values {
        fn new(run: &Run, func: u32) -> Self {
            let mut h = Values { r: Recorder::new(run), func, mem: HashMap::new(), locals: 0x1000_0000, sets: false };
            h.sets = h.r.traced.iter().any(|c| (0xc39ed0..0xc3a2ea).contains(&c.0));
            let n = h.r.traced.iter().filter(|c| c.1 == 0xc38f40).count() as u64;
            let sorted = h.r.traced.iter().any(|c| c.0 == 0xa58bdd);
            h.put(EVENT + 8, 4, if sorted { 7 } else { 0 });
            h.put(BEH + 0x70, 8, CAT);
            h.put(CAT + 0x70, 8, DATA);
            h.put(CAT + 0x78, 4, 0x100);
            h.put(DATA, 8, REC);
            h.put(REC + 0x14, 4, 100);
            h.put(EVENT + 0x10, 8, SRC);
            h.put(EVENT + 0x1c, 4, 1);
            h.put(BEH + 0x38, 8, T38);
            h.put(T38 + 0x159, 1, 0xc0);
            h.put(QUEUE + 8, 4, 1);
            h.put(QUEUE + 0x18, 8, n);
            h.put(BEH + 0xd0, 8, 2);
            h.put(ITEM, 8, ENTRY);
            h.put(ENTRY + 8, 8, 1);
            let named = h.r.traced.iter().any(|c| c.1 == 0x73beb0);
            h.put(CAT + 0x160, 4, if named { 0x1000 } else { 0 });
            // event 0xd ends in 0x9b8a00: its set holds one unit (id 1) per 0xaa8800, a right spine
            if h.r.traced.iter().any(|c| c.0 == 0x9b8b06) {
                h.put(EVENT, 8, EVENT_D as u64);
                let k = h.r.traced.iter().filter(|c| c.1 == 0xaa8800).count() as u64;
                let end = EVENT + 0x48;
                h.put(end, 8, if k > 0 { SET } else { 0 });
                h.put(end + 8, 8, if k > 0 { SET } else { end });
                h.put(end + 0x10, 8, if k > 0 { SET + (k - 1) * 0x40 } else { end });
                for i in 0..k {
                    let n = SET + i * 0x40;
                    h.put(n, 8, if i == 0 { end } else { n - 0x40 });
                    h.put(n + 0x10, 8, if i + 1 < k { n + 0x40 } else { 0 });
                    h.put(n + 0x20, 4, 1);
                }
                h.put(UNIT_COUNT as u64, 4, 1);
                h.put(UNIT_PAGES as u64, 8, UNITS);
                h.put(UNITS + 0x10, 4, 1);
            }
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

    impl ValueHost for Values {
        fn read_u8(&mut self, at: u64) -> u8 {
            if (NODE..NODE + 0x100).contains(&at) {
                // a slot's bit / priority: on when its call follows; priorities differ when the sort follows
                if at >= NODE + 0x59 {
                    let on = self.next().is_some_and(|c| [0xa58b4b, 0xa5883a, 0xa5882a].contains(&c.0));
                    return if on { 0xff } else { 0 };
                }
                return self.r.traced.iter().any(|c| c.0 == 0xa58ca4) as u8;
            }
            if at == 0x78 {
                // the sorted behaviors' +0x78 bit 0: off when their call follows
                return !self.r.next_is(0xa58d5b) as u8;
            }
            self.get(at, 1) as u8
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.get(at, 4) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            if at == CAT + 0x1c0 {
                return if self.sets { SRC } else { OTHER };
            }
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
        fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, _: &[u64]) -> u64 {
            if ret == 0 && offset == 8 && self.get(object, 8) == EVENT_D as u64 {
                unit_set_end(self, object);
            }
            if ret != 0 && self.r.next_is(ret) {
                self.r.virtual_call(ret);
            }
            0
        }
        fn fb9c000(&mut self, ret: u32, it: u64) {
            self.r.call(ret, 0xb9c000);
            self.fb9c0b0(0, it);
        }
        fn fb9c0b0(&mut self, ret: u32, it: u64) {
            if ret != 0 {
                self.r.call(ret, 0xb9c0b0);
            }
            // a node while the loop's calls follow
            let more = self.next().is_some_and(|c| {
                [0xa58b4b, 0xa58b55, 0xa5883a, 0xa5882a, 0xa58c6f].contains(&c.0)
            });
            self.put(it + 8, 8, if more { NODE } else { 0 });
        }
        fn fa56540(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa56540);
        }
        fn fa59df0(&mut self, ret: u32, _: u64, _: u32, _: u32, _: u32) {
            self.r.call(ret, 0xa59df0);
        }
        fn f1a28750(&mut self, ret: u32, _: u64, _: u32, _: u64) {
            self.r.call(ret, 0x1a28750);
        }
        fn fa56a70(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa56a70);
        }
        fn fa563e0(&mut self, ret: u32, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa563e0);
        }
        fn fa576e0(&mut self, ret: u32, _: u64, _: u64) -> i32 {
            self.r.call(ret, 0xa576e0);
            // in order unless an insertion step follows
            if self.r.next_is(0xa58cff) { 0 } else { -1 }
        }
        fn fa58ab0(&mut self, ret: u32, holder: u64, event: u64) {
            if self.func == 0xa58ab0 {
                behaviors_event(self, holder, event);
            } else {
                self.r.call(ret, 0xa58ab0);
            }
        }
        fn faa8800(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xaa8800);
        }
        fn fa9af00(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa9af00);
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn fc3aa50(&mut self, _: u32, _: u64, _: u64, _: u64) {}
        fn fc3ab90(&mut self, _: u32, _: u64, _: u64, _: u64) {}
        fn fc393a0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xc393a0);
        }
        fn fc39670(&mut self, ret: u32, q: u64) {
            if self.func == 0xc39670 {
                queue_flush(self, q);
            } else {
                self.r.call(ret, 0xc39670);
            }
        }
        fn f9ba3a0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9ba3a0);
        }
        fn fc38f40(&mut self, ret: u32, owner: u64, item: u64) {
            if self.func == 0xc38f40 {
                queue_item(self, owner, item);
            } else {
                self.r.call(ret, 0xc38f40);
            }
        }
        fn f5f1510(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x5f1510);
            !self.next().is_some_and(|c| c.1 == 0xa96180)
        }
        fn f5f1210(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x5f1210);
            true
        }
        fn fa96180(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u16) {
            self.r.call(ret, 0xa96180);
        }
        fn f63f900(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0x63f900);
            0
        }
        fn f63d5c0(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0x63d5c0);
            0
        }
        fn f1b2ad50(&mut self, ret: u32, _: u64, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0x1b2ad50);
        }
        fn f201d800(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x201d800);
            out
        }
        fn f1a21ec4(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1a21ec4);
        }
        fn f1b77a50(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u8, _: u8, _: u64) {
            self.r.call(ret, 0x1b77a50);
        }
        fn f1aba6d0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x1aba6d0);
        }
        fn fadddf0(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u32, _: u32, _: u32, _: u32) {
            self.r.call(ret, 0xadddf0);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        fn f1b7b740(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1b7b740);
        }
        fn f1b2af70(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1b2af70);
        }
        fn f73beb0(&mut self, ret: u32, _: u8, _: u64, _: u64, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0x73beb0);
        }
    }

    fn check(run: &Run, func: u32) {
        let mut h = Values::new(run, func);
        match func {
            0xa58ab0 => behaviors_event(&mut h, HOLDER, EVENT),
            0xc39ae0 => value_event(&mut h, BEH, EVENT),
            0xc39670 => {
                h.put(QUEUE, 8, BEH);
                queue_flush(&mut h, QUEUE)
            }
            _ => queue_item(&mut h, BEH, ITEM),
        }
        h.r.check();
    }

    pub(crate) fn check_behaviors_event(run: &Run) {
        check(run, 0xa58ab0);
    }
    pub(crate) fn check_value_event(run: &Run) {
        check(run, 0xc39ae0);
    }
    pub(crate) fn check_queue_flush(run: &Run) {
        check(run, 0xc39670);
    }
    pub(crate) fn check_queue_item(run: &Run) {
        check(run, 0xc38f40);
    }

    #[test]
    fn values_in_the_trace_format() {
        check_behaviors_event(&parse(
            "call 1 0 a58ab0 c50ca6 a58b0e:b9c000 a58b55:b9c0b0 a58b4b:c39ae0 a58b55:b9c0b0\n",
            None,
        )[0]);
        check_behaviors_event(&parse(
            "call 1 0 a58ab0 c50ca6 a58b94:a56540 a58bdd:b9c000 a5883a:1a28750 a58c6f:b9c0b0 a58ca4:a563e0 \
             a58d5b:c161d0 a58d6f:a56a70\n",
            None,
        )[0]);
        check_behaviors_event(&parse(
            "call 1 0 a58ab0 c3a04a a58b0e:b9c000 a58b4b:c161d0 a58b55:b9c0b0 9b8a92:aa8800 9b8a92:aa8800 \
             9b8b06:9ba3a0\n",
            None,
        )[0]);
        check_value_event(&parse(
            "call 1 0 c39ae0 a58b4b c39af2:a9af00 c39b27:25d8e0 c39bc0:25d8e0 c39fe2:a58ab0 c3a04a:a58ab0 \
             c3a282:c393a0 c3a28e:c39670 c3a29b:9ba3a0 c39c9b:25d5a0 c39ca9:25d5a0\n",
            None,
        )[0]);
        check_value_event(&parse(
            "call 1 0 c39ae0 a58b4b c39af2:a9af00 c39b27:25d8e0 c39bc0:25d8e0 c39c9b:25d5a0 c39ca9:25d5a0\n",
            None,
        )[0]);
        check_queue_flush(&parse("call 1 0 c39670 c3a28e c396cd:c38f40\n", None)[0]);
        check_queue_item(&parse(
            "call 1 0 c38f40 c396cd c38f92:5f1510 c38fb3:a96180 c38ff0:63f900 c39011:63d5c0 c39343:73beb0\n",
            None,
        )[0]);
        assert_eq!(compare(2, (-1i32) as u32, 0), Some(true));
        assert_eq!(compare(6, 0, 0), None);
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
