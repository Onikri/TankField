//! Behavior adds with an instance of their own (Base98785).
//!
//! - `0xa57ad0(list, &link, caster, unit)` ([`add_with_instance`]): an instance made for the caster (`0x9b2bb0`) with
//!   the caster (`+0x58`) and the unit (`+0xa8`), the link noted (`0xa22cf0`), the add `0xa57760`
//!   ([`crate::effect_apply_behavior::add_behavior`]) and the instance released.
//! - `0x2049310(unit id, name, caster id, count)` ([`add_by_name`]): the unit (`0x64bfe0`), the link of the name
//!   (`0x1ff6c20` + `0x5e30f0`), the caster (the unit when none) and `count` adds.
//! - `0xa40340(unit, &first, &second)` ([`catalog_behaviors_change`]): a table of the behavior links of the first
//!   catalog object (`0xa3f010` on its `+0x380`) whose counts the second's links (`+0x380` of them at `+0x388`)
//!   lower; the unit's behaviors (`0xa574b0` / `0xa5a3d0` / `0xa96020`) of the links counted below 0 go
//!   (`0xa57c80`), raising them; the links counted above 0, in the order of `0x2e0630` (compare `0xa3f1b0`), get as
//!   many adds ([`add_with_instance`], the unit its own caster).
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xa57ad0..0xa57c19`, `0x2049310..0x20493d4`,
//! `0xa40340..0xa40c4f`). The table entries are `0x20` bytes: hash `+0`, link id `+4` (the link object's `+0x40`),
//! chain `+8` (at the offset `[0x2f37820]` from the entry; bit 0: the chain's end), link object `+0x10`, count `+0x18`,
//! `+0x1c` the table's count when it was put in. The table: buckets `+8` (a power of two), `+0x10`, `+0x14`, bucket
//! pointers `+0x18`, count `+0x20`. The frees go to the pool at `0x3014380` (lock `+0`, head `+8`, count `+0x10`, room
//! `+0x14`) when they are at most `0x100` bytes and there is room, else to `0x280220`; the pool lock is taken by an
//! exchange that spins while it is held: the simulation runs one thread, so it is never held.

/// `0x2f37820`: the offset of an entry's chain link (set to 8 when an entry is made).
pub const CHAIN_OFFSET: u32 = 0x2f37820;
/// The pool of small blocks: lock, head, count, room.
pub const POOL: u32 = 0x3014380;
pub const POOL_HEAD: u32 = 0x3014388;
pub const POOL_COUNT: u32 = 0x3014390;
pub const POOL_ROOM: u32 = 0x3014394;
/// The sort's compare function and the vtable of its holder (slot 0: `0xa3f170`).
pub const COMPARE: u32 = 0xa3f1b0;
pub const COMPARE_HOLDER: u32 = 0x26ae2c8;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait AddsHost {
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
    /// `0x63d3c0(at)`, `0x63ef50(at, unit)`, `0xa22f20(at, unit)`: the target struct.
    fn f63d3c0(&mut self, ret: u32, at: u64);
    fn f63ef50(&mut self, ret: u32, at: u64, unit: u64);
    fn fa22f20(&mut self, ret: u32, at: u64, unit: u64);
    /// `0x9b2bb0(&instance, &target, 1, 1, 1, 0)`: an instance.
    fn f9b2bb0(&mut self, ret: u32, out: u64, target: u64, a: u8, b: u8, c: u8, d: u8);
    /// `0x16046d0(object)`: the release at 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// `0xa234e0(instance)`, `0xa23630(instance)`, `0xa22cf0(instance, &link)`, `0x9b2ea0(&instance)`.
    fn fa234e0(&mut self, ret: u32, instance: u64);
    fn fa23630(&mut self, ret: u32, instance: u64);
    fn fa22cf0(&mut self, ret: u32, instance: u64, link_at: u64);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    /// `0xa57760(list, &link, &instance, unit)` (inside the page: [`crate::effect_apply_behavior::add_behavior`]).
    fn fa57760(&mut self, ret: u32, list: u64, link_at: u64, instance_at: u64, unit: u64) -> u64;
    /// `0xa57ad0(list, &link, caster, unit)`: [`add_with_instance`].
    fn fa57ad0(&mut self, _ret: u32, list: u64, link_at: u64, caster: u64, unit: u64) -> u64
    where
        Self: Sized,
    {
        add_with_instance(self, list, link_at, caster, unit)
    }
    /// `0x64bfe0(id)`: a unit (0 = none). `0x1ff6c20(name, &ref)`: the name's text (a counted reference).
    /// `0x5e30f0(&link, &ref)`: its link. `0x5f2290(&link)`: past the catalog's record count.
    fn f64bfe0(&mut self, ret: u32, id: u64) -> u64;
    fn f1ff6c20(&mut self, ret: u32, name: u32, ref_at: u64) -> u64;
    fn f5e30f0(&mut self, ret: u32, link_at: u64, ref_at: u64);
    fn f5f2290(&mut self, ret: u32, link_at: u64) -> bool;
    /// The table: `0xa3f010(&table, list)`, `0x16020b0(link object)` (hash), `0x136f010(bytes)`, `0x9a20e0(&table,
    /// entry)`, `0x99fac0(&table)`.
    fn fa3f010(&mut self, ret: u32, table: u64, list: u64);
    fn f16020b0(&mut self, ret: u32, object: u64) -> u32;
    fn f136f010(&mut self, ret: u32, bytes: u64) -> u64;
    fn f9a20e0(&mut self, ret: u32, table: u64, entry: u64);
    fn f99fac0(&mut self, ret: u32, table: u64);
    /// The unit's behaviors: `0xa574b0(list)` (count), `0x891b60(&ids, at, 0, 0, n)`, `0xa5a3d0(list, ids, n)`,
    /// `0xa96020(&id)`, `0x201d800(at, &out)` (the address of the result), `0xa57c80(list, behavior)`.
    fn fa574b0(&mut self, ret: u32, list: u64) -> u32;
    fn f891b60(&mut self, ret: u32, ids: u64, at: u32, a: u64, b: u64, n: u32);
    fn fa5a3d0(&mut self, ret: u32, list: u64, ids: u64, n: u32);
    fn fa96020(&mut self, ret: u32, id_at: u64) -> u64;
    fn f201d800(&mut self, ret: u32, at: u64, out: u64) -> u64;
    fn fa57c80(&mut self, ret: u32, list: u64, behavior: u64);
    /// `0x24bce0(pool, old, old bytes, bytes)`, `0x2e0630(items, n, 8, &compare)`, `0x280520(p)`, `0x280220(p, 0)`.
    fn f24bce0(&mut self, ret: u32, pool: u64, old: u64, old_bytes: u32, bytes: u32) -> u64;
    fn f2e0630(&mut self, ret: u32, items: u64, n: u32, size: u32, compare: u64);
    fn f280520(&mut self, ret: u32, p: u64);
    fn f280220(&mut self, ret: u32, p: u64, x: u64);
}

/// `0xa57ad0(list, &link, caster, unit)`: see the module; `0xa57760`'s result.
pub fn add_with_instance<H: AddsHost>(h: &mut H, list: u64, link_at: u64, caster: u64, unit: u64) -> u64 {
    let rsp = h.local(0x78);
    let target = rsp + 0x38;
    h.write_u32(target, 0);
    h.write_u64(target + 8, 0x10);
    h.f63d3c0(0xa57b0d, target + 0x10);
    h.write_u32(rsp + 0x54, 0x4000_0000);
    h.write_u16(rsp + 0x58, 0xf);
    h.write_u8(rsp + 0x5a, 0);
    h.f63ef50(0xa57b31, target, caster);
    h.fa22f20(0xa57b3e, target, caster);
    h.f9b2bb0(0xa57b5e, rsp + 0x30, target, 1, 1, 1, 0);
    let handle = h.read_u64(target + 8);
    if handle >= 0x20 {
        let p = handle & !0x1f;
        let v = h.read_u32(p + 0x78).wrapping_sub(0x100);
        h.write_u32(p + 0x78, v);
        if v == 0 {
            h.f16046d0(0xa57b7c, p);
        }
    }
    let inst = h.read_u64(rsp + 0x30) & !1;
    let v = h.read_u32(inst + 0x268);
    h.write_u32(inst + 0x268, v.wrapping_add(1));
    h.f63ef50(0xa57b97, inst + 0x58, caster);
    h.write_u8(inst + 0x266, 0);
    h.fa234e0(0xa57ba6, inst);
    let v = h.read_u32(inst + 0x26c);
    h.write_u32(inst + 0x26c, v.wrapping_add(1));
    h.f63ef50(0xa57bbb, inst + 0xa8, unit);
    h.write_u8(inst + 0x267, 0);
    h.fa23630(0xa57bca, inst);
    let inst = h.read_u64(rsp + 0x30) & !1;
    h.fa22cf0(0xa57bdb, inst, link_at);
    let result = h.fa57760(0xa57bee, list, link_at, rsp + 0x30, unit);
    h.f9b2ea0(0xa57bfb, rsp + 0x30);
    result
}

/// `0x2049310(unit id, name, caster id, count)`: see the module. No unit, no name or an invalid link: nothing
/// added; the name's reference let go (virtual `+0x18`).
pub fn add_by_name<H: AddsHost>(h: &mut H, unit_id: u64, name: u32, caster_id: u64, count: u32) {
    let rsp = h.local(0x38);
    let unit = h.f64bfe0(0x2049331, unit_id);
    if unit == 0 {
        return;
    }
    let (link, text) = (rsp + 0x20, rsp + 0x28);
    h.write_u64(text, 0);
    if h.f1ff6c20(0x2049352, name, text) != 0 {
        h.f5e30f0(0x2049366, link, text);
        if h.read_u64(link) != 0 && !h.f5f2290(0x2049378, link) {
            let caster = h.f64bfe0(0x2049384, caster_id);
            let caster = if caster != 0 { caster } else { unit };
            if count as i32 > 0 {
                for _ in 0..count {
                    h.fa57ad0(0x20493a9, unit + 0x148, link, caster, unit);
                }
            }
        }
    }
    let r = h.read_u64(text);
    if r != 0 {
        h.virtual_call(0x20493bf, r, 0x18, &[]);
    }
}

/// The table's entry of `(hash, id)` (0 = none): bucket `hash & (buckets - 1)`, its chain from the link the bucket
/// points at (a link of -1 starts the bucket again, bit 0 ends the chain).
fn find<H: AddsHost>(h: &mut H, table: u64, hash: u32, id: u32) -> u64 {
    let n = h.read_u32(table + 8);
    if n == 0 {
        return 0;
    }
    let buckets = h.read_u64(table + 0x18);
    let bucket = h.read_u64(buckets + (n.wrapping_sub(1) & hash) as u64 * 8);
    if bucket == 0 {
        return 0;
    }
    let first = h.read_u64(bucket) & !1;
    if first == 0 {
        return 0;
    }
    let at = h.global(CHAIN_OFFSET);
    let offset = h.read_u64(at);
    let mut link = first;
    loop {
        let e = link.wrapping_sub(offset);
        if h.read_u32(e) == hash && h.read_u32(e + 4) == id {
            return e;
        }
        link = if link == u64::MAX {
            first
        } else if h.read_u8(link) & 1 != 0 {
            return 0;
        } else {
            h.read_u64(link)
        };
        if link == 0 {
            return 0;
        }
    }
}

/// A block back to the pool (when `small` and the pool has room) or to `0x280220`.
fn pool_free<H: AddsHost>(h: &mut H, p: u64, small: bool, ret: u32) {
    if small {
        let lock = h.global(POOL);
        h.write_u32(lock, 1);
        let count = h.global(POOL_COUNT);
        let room = h.global(POOL_ROOM);
        if h.read_u32(count) < h.read_u32(room) {
            let head = h.global(POOL_HEAD);
            let v = h.read_u64(head);
            h.write_u64(p, v);
            let c = h.read_u32(count);
            h.write_u32(count, c.wrapping_add(1));
            h.write_u64(head, p);
            h.write_u32(lock, 0);
            return;
        }
        h.write_u32(lock, 0);
    }
    h.f280220(ret, p, 0);
}

/// `0xa40340(unit, &second, &first)`: see the module.
pub fn catalog_behaviors_change<H: AddsHost>(h: &mut H, unit: u64, second_at: u64, first_at: u64) {
    let rsp = h.local(0x190);
    let rbp = rsp + 0x100;
    h.write_u64(rbp + 0x70, unit);
    let table = rbp - 0x58;
    h.write_u32(table, 0);
    h.write_u32(table + 8, 0);
    h.write_u64(table + 0x18, 0);
    h.write_u32(table + 0x10, 0);
    h.write_u32(table + 0x20, 0);
    h.write_u32(table + 0x14, 0x20);
    let first = h.read_u64(first_at) & !0x1f;
    if first != 0 {
        h.fa3f010(0xa403a5, table, first + 0x380);
    }
    let second = h.read_u64(second_at) & !0x1f;
    if second != 0 {
        let n = h.read_u32(second + 0x380);
        for i in 0..n as u64 {
            let p = second + 0x388 + i * 8;
            if h.read_u64(p) == 0 || h.f5f2290(0xa403f1, p) {
                continue;
            }
            let object = h.read_u64(p);
            let mut e = 0;
            if object != 0 {
                let id = h.read_u16(object + 0x40) as u32;
                let hash = h.f16020b0(0xa4040d, object);
                e = find(h, table, hash, id);
            }
            if e == 0 {
                let node = h.f136f010(0xa4047a, 0x20);
                if node != 0 {
                    h.write_u64(node, 0);
                    h.write_u64(node + 8, 0);
                    let at = h.global(CHAIN_OFFSET);
                    h.write_u64(at, 8);
                    h.write_u64(node + 0x10, object);
                    h.write_u64(node + 0x18, 0);
                    let id = h.read_u16(object + 0x40) as u32;
                    h.write_u32(node + 4, id);
                    let hash = h.f16020b0(0xa404ab, object);
                    h.write_u32(node, hash);
                }
                h.f9a20e0(0xa404be, table, node);
                let count = h.read_u32(table + 0x20);
                h.write_u32(node + 0x1c, count);
                e = node;
            }
            let v = h.read_u32(e + 0x18);
            h.write_u32(e + 0x18, v.wrapping_sub(1));
        }
    }
    // the unit's behaviors
    let list = unit + 0x148;
    let ids = rbp - 0x70;
    h.write_u32(ids, 0);
    h.write_u64(ids + 0x10, 0);
    h.write_u32(ids + 8, 0);
    h.write_u32(ids + 0xc, 0x40);
    h.write_u32(rbp - 0x30, 0);
    h.write_u64(rbp - 0x18, list);
    let n = h.fa574b0(0xa404ff, list);
    let c = h.read_u32(ids);
    if c < n {
        h.f891b60(0xa4051d, ids, c, 0, 0, n - c);
    } else if c > n {
        h.write_u32(ids, n);
    }
    let c = h.read_u32(ids);
    let p = h.read_u64(ids + 0x10);
    h.fa5a3d0(0xa40540, list, p, c);
    let c = h.read_u32(ids);
    for i in 0..c as u64 {
        let at = h.read_u64(ids + 0x10) + i * 4;
        let b = h.fa96020(0xa4055d, at);
        if b == 0 {
            continue;
        }
        let r = h.f201d800(0xa40576, b + 0x70, rbp + 0x18);
        let object = h.read_u64(r);
        if object == 0 {
            continue;
        }
        let id = h.read_u16(object + 0x40) as u32;
        let hash = h.f16020b0(0xa4058b, object);
        let e = find(h, table, hash, id);
        if e != 0 && (h.read_u32(e + 0x18) as i32) < 0 {
            h.fa57c80(0xa40600, list, b);
            let v = h.read_u32(e + 0x18);
            h.write_u32(e + 0x18, v.wrapping_add(1));
        }
    }
    // the entries counted (not 0)
    let pool = h.global(POOL);
    let total = h.read_u32(table + 0x20);
    let (mut items, mut room) = (0u64, 0u32);
    if total != 0 {
        room = total.max(0x20);
        items = h.f24bce0(0xa40668, pool, 0, 0, room.wrapping_mul(8));
    }
    let at = h.global(CHAIN_OFFSET);
    let offset = h.read_u64(at);
    let mut n = 0u32;
    let mut i = 0u64;
    while i < h.read_u32(table + 8) as u64 {
        let slot = h.read_u64(table + 0x18) + i * 8;
        let b = h.read_u64(slot);
        let mut link = if b != 0 { h.read_u64(b) & !1 } else { 0 };
        while link != 0 {
            let e = link.wrapping_sub(offset);
            if h.read_u32(e + 0x18) != 0 {
                if n >= room && n + 1 > room {
                    let grow = (n - room + 1).max(0x20);
                    let new = room + grow;
                    items = h.f24bce0(0xa40798, pool, items, room.wrapping_mul(8), new.wrapping_mul(8));
                    room = new;
                }
                n += 1;
                h.write_u64(items + (n as u64 - 1) * 8, e);
            }
            link = if link == u64::MAX {
                let b = h.read_u64(slot);
                if b != 0 { h.read_u64(b) & !1 } else { 0 }
            } else if h.read_u8(link) & 1 != 0 {
                0
            } else {
                h.read_u64(link)
            };
        }
        i += 1;
    }
    let compare = h.global(COMPARE);
    h.write_u64(rbp + 0x88, compare);
    if n >= 2 {
        let holder = rbp - 0x10;
        h.write_u64(rbp - 8, rbp + 0x88);
        let vt = h.global(COMPARE_HOLDER);
        h.write_u64(holder, vt);
        h.f2e0630(0xa40a24, items, n, 8, holder);
        let v = h.read_u64(holder);
        if !(v & 1 != 0 && v & !1 == 0) {
            let object = if v & 1 != 0 { v & !1 } else { holder };
            h.virtual_call(0xa40a56, object, 0, &[0]);
            if h.read_u8(holder) & 1 != 0 {
                h.f280520(0xa40a64, object);
            }
        }
    }
    let link = rbp + 0x70;
    for k in 0..n as u64 {
        let e = h.read_u64(items + k * 8);
        let object = h.read_u64(e + 0x10);
        h.write_u64(link, object);
        if object == 0 || h.f5f2290(0xa40a99, link) {
            continue;
        }
        while (h.read_u32(e + 0x18) as i32) > 0 {
            let list = h.read_u64(rbp - 0x18);
            h.fa57ad0(0xa40ab5, list, link, unit, unit);
            let v = h.read_u32(e + 0x18);
            h.write_u32(e + 0x18, v.wrapping_sub(1));
        }
    }
    h.f99fac0(0xa40ad6, table);
    if items != 0 {
        pool_free(h, items, room.wrapping_mul(8) <= 0x100, 0xa40b82);
    }
    let p = h.read_u64(ids + 0x10);
    if p != 0 {
        h.f280220(0xa40b9a, p, 0);
        h.write_u64(ids + 0x10, 0);
    }
    h.f99fac0(0xa40bab, table);
    let buckets = h.read_u64(table + 0x18);
    if buckets != 0 {
        let small = (h.read_u32(table + 0x14) as i32) >= 0 && h.read_u32(table + 0x10).wrapping_mul(8) <= 0x100;
        pool_free(h, buckets, small, 0xa40c46);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run, TracedCall};
    use std::collections::HashMap;

    const UNIT: u64 = 0x10_0000;
    const LINK: u64 = 0x11_0000;
    const INST: u64 = 0x12_0000;
    const FIRST: u64 = 0x13_0000;
    const SECOND: u64 = 0x14_0000;
    const ENTRIES: u64 = 0x15_0000;
    const BUCKETS: u64 = 0x16_0000;
    const OBJECT: u64 = 0x17_0000;

    struct Adds {
        r: Recorder,
        run: Run,
        func: u32,
        mem: HashMap<u64, u8>,
        locals: u64,
        /// 0xa40340: the adds per table entry (from the trace)
        counts: Vec<u32>,
    }

    impl Adds {
        fn new(run: &Run, func: u32) -> Self {
            let mut h = Adds {
                r: Recorder::new(run),
                run: run.clone(),
                func,
                mem: HashMap::new(),
                locals: 0x1000_0000,
                counts: Vec::new(),
            };
            for c in &h.r.traced {
                match c.0 {
                    0xa40a99 => h.counts.push(0),
                    0xa40ab5 => *h.counts.last_mut().expect("an add after its link") += 1,
                    _ => {}
                }
            }
            h.put(POOL_ROOM as u64, 4, 1000);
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

    impl AddsHost for Adds {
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
        fn virtual_call(&mut self, ret: u32, _: u64, _: u32, _: &[u64]) -> u64 {
            if self.r.next_is(ret) {
                self.r.virtual_call(ret);
            }
            0
        }
        fn f63d3c0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x63d3c0);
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
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn fa234e0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa234e0);
        }
        fn fa23630(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa23630);
        }
        fn fa22cf0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa22cf0);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        /// The add, checked in place by its own replay (`effect_apply_behavior.rs`) on the traced calls up to the
        /// instance's release.
        fn fa57760(&mut self, _: u32, _: u64, _: u64, _: u64, _: u64) -> u64 {
            let from = self.r.calls.len();
            let to = self.r.traced[from..].iter().position(|c| c.0 == 0xa57bfb).map_or(self.r.traced.len(), |p| from + p);
            let calls: Vec<TracedCall> =
                self.run.calls.iter().filter(|c| c.call.0 != 0).skip(from).take(to - from).cloned().collect();
            let add = Run { loop_: self.run.loop_, depth: self.run.depth + 1, caller: 0xa57bee, calls };
            crate::effect_apply_behavior::tests::check_add(&add);
            self.r.calls.extend(add.call_list());
            0
        }
        fn fa57ad0(&mut self, ret: u32, list: u64, link_at: u64, caster: u64, unit: u64) -> u64 {
            if self.func == 0xa57ad0 {
                return add_with_instance(self, list, link_at, caster, unit);
            }
            self.r.call(ret, 0xa57ad0);
            0
        }
        fn f64bfe0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x64bfe0);
            UNIT
        }
        fn f1ff6c20(&mut self, ret: u32, _: u32, ref_at: u64) -> u64 {
            self.r.call(ret, 0x1ff6c20);
            // the name's reference, let go at the end when the trace does
            let held = self.r.traced.iter().any(|c| c.0 == 0x20493bf);
            self.put(ref_at, 8, held as u64 * OBJECT);
            self.next().is_some_and(|c| c.0 == 0x2049366) as u64
        }
        fn f5e30f0(&mut self, ret: u32, link_at: u64, _: u64) {
            self.r.call(ret, 0x5e30f0);
            let some = self.next().is_some_and(|c| c.0 == 0x2049378);
            self.put(link_at, 8, some as u64 * LINK);
        }
        fn f5f2290(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x5f2290);
            // valid when the trace goes on with its uses
            !self.next().is_some_and(|c| matches!(c.0, 0x2049384 | 0xa40ab5 | 0x20493a9))
                && !(ret == 0x2049378 && self.next().is_some_and(|c| c.0 == 0x2049384))
        }
        fn fa3f010(&mut self, ret: u32, table: u64, _: u64) {
            self.r.call(ret, 0xa3f010);
            // one bucket per entry, one entry per bucket (chain offset 8, link tagged as the chain's end)
            let k = self.counts.len() as u64;
            self.put(CHAIN_OFFSET as u64, 8, 8);
            self.put(table + 8, 4, k);
            self.put(table + 0x18, 8, if k > 0 { BUCKETS } else { 0 });
            self.put(table + 0x20, 4, k);
            for (i, &c) in self.counts.clone().iter().enumerate() {
                let (i, e) = (i as u64, ENTRIES + i as u64 * 0x40);
                self.put(BUCKETS + i * 8, 8, e + 0x30);
                self.put(e + 0x30, 8, e + 8);
                self.put(e + 8, 8, 1);
                self.put(e + 0x10, 8, OBJECT);
                self.put(e + 0x18, 4, c as u64);
            }
        }
        fn f16020b0(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0x16020b0);
            0
        }
        fn f136f010(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x136f010);
            self.local(0x20)
        }
        fn f9a20e0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x9a20e0);
        }
        fn f99fac0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x99fac0);
        }
        fn fa574b0(&mut self, ret: u32, _: u64) -> u32 {
            self.r.call(ret, 0xa574b0);
            self.r.traced.iter().filter(|c| c.0 == 0xa4055d).count() as u32
        }
        fn f891b60(&mut self, ret: u32, ids: u64, _: u32, _: u64, _: u64, n: u32) {
            self.r.call(ret, 0x891b60);
            let c = self.get(ids, 4);
            self.put(ids, 4, c + n as u64);
            let p = self.local(n * 4);
            self.put(ids + 0x10, 8, p);
        }
        fn fa5a3d0(&mut self, ret: u32, _: u64, _: u64, _: u32) {
            self.r.call(ret, 0xa5a3d0);
        }
        fn fa96020(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0xa96020);
            (self.next().is_some_and(|c| c.0 == 0xa40576)) as u64 * INST
        }
        fn f201d800(&mut self, ret: u32, _: u64, out: u64) -> u64 {
            self.r.call(ret, 0x201d800);
            out
        }
        fn fa57c80(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa57c80);
        }
        fn f24bce0(&mut self, ret: u32, _: u64, _: u64, _: u32, bytes: u32) -> u64 {
            self.r.call(ret, 0x24bce0);
            self.local(bytes)
        }
        fn f2e0630(&mut self, ret: u32, _: u64, _: u32, _: u32, _: u64) {
            self.r.call(ret, 0x2e0630);
        }
        fn f280520(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x280520);
        }
        fn f280220(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x280220);
        }
    }

    /// One traced run of `0xa57ad0`. Frames the trace put in without a call (caller 0) are left out: `0xa57ad0` is
    /// called from other pages only (`0xa40ab5`, `0x20493a9`), so such a frame comes from a passage inside
    /// `0xa22cf0` whose `[rsp]` still holds the return address `0xa57bdb`.
    pub(crate) fn check_add_with_instance(run: &Run) {
        if run.caller == 0 {
            return;
        }
        let mut h = Adds::new(run, 0xa57ad0);
        add_with_instance(&mut h, UNIT + 0x148, LINK, UNIT, UNIT);
        h.r.check();
    }

    pub(crate) fn check_add_by_name(run: &Run) {
        let mut h = Adds::new(run, 0x2049310);
        let n = h.r.traced.iter().filter(|c| c.0 == 0x20493a9).count() as u32;
        add_by_name(&mut h, 1, 1, 1, n);
        h.r.check();
    }

    pub(crate) fn check_catalog_behaviors_change(run: &Run) {
        let mut h = Adds::new(run, 0xa40340);
        h.put(UNIT, 8, FIRST);
        h.put(UNIT + 8, 8, SECOND);
        catalog_behaviors_change(&mut h, UNIT, UNIT + 8, UNIT);
        h.r.check();
    }

    #[test]
    fn adds_in_the_trace_format() {
        check_add_with_instance(&parse(
            "call 1 0 a57ad0 a40ab5 a57b0d:63d3c0 a57b31:63ef50 a57b3e:a22f20 a57b5e:9b2bb0 a57b97:63ef50 \
             a57ba6:a234e0 a57bbb:63ef50 a57bca:a23630 a57bdb:a22cf0 0:a57760 a577c0:201d930 a577e5:5f2290 \
             a57816:b9c050 a578ad:a9ac10 0:a57060 a57091:136f010 a5709e:a569c0 a570f2:a9bc80 a578cf:b1fe10 \
             a57bfb:9b2ea0\n",
            None,
        )[0]);
        check_add_with_instance(&parse("call 1 1 a57ad0 0 a57bdb:27fc6d\n", None)[0]);
        check_add_by_name(&parse(
            "call 1 0 2049310 20061c0 2049331:64bfe0 2049352:1ff6c20 2049366:5e30f0 2049378:5f2290 \
             2049384:64bfe0 20493a9:a57ad0 20493a9:a57ad0 20493bf:25d5a0\n",
            None,
        )[0]);
        check_add_by_name(&parse(
            "call 1 0 2049310 20061c0 2049331:64bfe0 2049352:1ff6c20 2049366:5e30f0 20493bf:25d5a0\n",
            None,
        )[0]);
        check_catalog_behaviors_change(&parse(
            "call 1 0 a40340 9bb957 a403a5:a3f010 a404ff:a574b0 a40540:a5a3d0 a40ad6:99fac0 a40bab:99fac0\n",
            None,
        )[0]);
        check_catalog_behaviors_change(&parse(
            "call 1 0 a40340 9bb957 a403a5:a3f010 a404ff:a574b0 a40540:a5a3d0 a40668:24bce0 a40a24:2e0630 \
             a40a56:a3f170 a40a99:5f2290 a40ab5:a57ad0 a40a99:5f2290 a40ab5:a57ad0 a40ad6:99fac0 a40bab:99fac0\n",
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
