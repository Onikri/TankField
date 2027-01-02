//! The list of `0x170`-byte entries at `0x364f210` (Base98785): its walk `0xa8ed90` ([`walk_entries`]), called by
//! `0xac0c90`, and the check of one entry `0xa8d710` ([`entry_check`]), which on a pass calls `0xa90e60(entry)`.
//!
//! An entry's index: block `index / 11` (pointer words at `0x364f218 + 8 * block`), slot `index % 11`; the next index
//! is the entry's `+4` (u16), `0xffff` ends; the first is `[0x2f71510]`. `[0x364f510]` counts the walks in progress.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xa8ed90..0xa8ee75`, `0xa8d710..0xa8dd77`, jump table of
//! `0xa8d710` at `0xa8dd78`).

use crate::unit_pass::unit_address;

/// The blocks of entries (pointer words at `+8 + 8 * block`).
pub const ENTRY_BLOCKS: u32 = 0x364f210;
/// The walks in progress (a dword).
pub const WALK_DEPTH: u32 = 0x364f510;
/// The first entry's index (a u16).
pub const FIRST_ENTRY: u32 = 0x2f71510;
pub const ENTRY_SIZE: u64 = 0x170;
pub const NO_ENTRY: u16 = 0xffff;
/// The handle table (a pointer; `16` bytes a handle, type `+6`, object `+8`).
pub const HANDLES: u32 = 0x4020980;
/// The flag that `0x9d4d50` is called (else the slot pointer is 0).
pub const SLOT_FLAG: u32 = 0x35c8cd9;
/// The units: count (`0x34f02c4`), page pointer words (`0x34f02c8`), keys.
pub const UNIT_COUNT: u32 = 0x34f02c4;
pub const UNIT_PAGES: u32 = 0x34f02c8;
pub const UNIT_XOR_KEY: u32 = 0x32c38b4;
pub const UNIT_ADD_KEY: u32 = 0x32c55d0;
/// The tables of `0x7ce120` (`0x28` bytes each, by the text object's `+0x20`) and the hash seed of `0x2d2f90`.
pub const TEXT_TABLES: u32 = 0x2f71b58;
pub const TEXT_SEED: u32 = 0x18273645;

/// The engine calls.
pub trait EntryHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0xa8d710`: [`entry_check`].
    fn fa8d710(&mut self, entry: u64) -> u8
    where
        Self: Sized,
    {
        entry_check(self, entry)
    }
    /// `0x9d5130()`.
    fn f9d5130(&mut self) -> u64;
    /// `0x9d4f40(slot, x)`, `0x9d4d50(slot, x)`: a slot's record.
    fn f9d4f40(&mut self, slot: u8, x: u64) -> u64;
    fn f9d4d50(&mut self, slot: u8, x: u64) -> u64;
    /// `0x987b60()`, `0x978f50()`, `0x1ce5d50(&local)`: a time (a pointer to a dword).
    fn f987b60(&mut self) -> u64;
    fn f978f50(&mut self) -> u64;
    fn f1ce5d50(&mut self, at: u64) -> u64;
    /// `0xa8df40(entry + 0x34)`.
    fn fa8df40(&mut self, at: u64) -> u64;
    /// `0xa8fee0(entry, at)`.
    fn fa8fee0(&mut self, entry: u64, at: u64) -> u8;
    /// `0x76a620(&mask, entry + 0x48)`.
    fn f76a620(&mut self, mask_at: u64, at: u64);
    /// `0x9fb020()`, `0x9fda80(x)`, `0xbf6e10(x + 0x26a8)`, `0x9fa310(x, id)`.
    fn f9fb020(&mut self) -> u64;
    fn f9fda80(&mut self, x: u64) -> u32;
    fn fbf6e10(&mut self, at: u64) -> u8;
    fn f9fa310(&mut self, x: u64, id: u32) -> u8;
    /// `0x9f0e10(id)`.
    fn f9f0e10(&mut self, id: u32) -> u64;
    /// `0x9c4750()`, `0x9c8c40(x)`.
    fn f9c4750(&mut self) -> u64;
    fn f9c8c40(&mut self, x: u64) -> u8;
    /// `0x6c4120(id, &mask)`.
    fn f6c4120(&mut self, id: u32, mask_at: u64);
    /// `0x9f4020(id)`, `0xab9610(x)`.
    fn f9f4020(&mut self, id: u32) -> u64;
    fn fab9610(&mut self, x: u64) -> u8;
    /// `0xac4fc0()`, `0xac4f90(x, &id)`.
    fn fac4fc0(&mut self) -> u64;
    fn fac4f90(&mut self, x: u64, at: u64) -> u32;
    /// `0x63d630(&id)`: a unit (0 = none).
    fn f63d630(&mut self, at: u64) -> u64;
    /// `0x280ec0(&text, chars, len, &view)`, `0x2d2f90(chars, len, seed)`, `0x7ce120(table, hash, &text)`,
    /// `0x280220(buffer, 0)`.
    fn f280ec0(&mut self, text: u64, chars: u64, len: u32, view: u64);
    fn f2d2f90(&mut self, chars: u64, len: u32, seed: u32) -> u32;
    fn f7ce120(&mut self, table: u64, hash: u32, text: u64) -> u64;
    fn f280220(&mut self, buffer: u64, n: u64);
    /// `0xa90e60(entry)`: the entry passed ([`entry_pass`]).
    fn fa90e60(&mut self, entry: u64)
    where
        Self: Sized,
    {
        entry_pass(self, entry)
    }
    /// `0x1ff8f80(&local, at)`: the address of a value; `[[local]] + 0x18` called on the local's object when set.
    fn f1ff8f80(&mut self, local: u64, at: u64) -> u64;
    /// `[[object] + offset](object)`.
    fn virtual_call(&mut self, object: u64, offset: u32);
    /// `0x1bcaf70(0x2f93d50, value)`.
    fn f1bcaf70(&mut self, at: u64, value: u16);
    /// `0x1ff71f0(handle)`: a handle whose count (`+4` of its table slot) dropped to 0.
    fn f1ff71f0(&mut self, handle: u32);
    /// `0x7c7a20(&id)`, `0x7c7ad0(&id, 1)`.
    fn f7c7a20(&mut self, at: u64);
    fn f7c7ad0(&mut self, at: u64, flag: u8);
    /// `0x24bce0(0x3014380, data, bytes, new_bytes)`, `0x280320(data, new_bytes, 1)`: the entry stack grown.
    fn f24bce0(&mut self, heap: u64, data: u64, bytes: u32, new_bytes: u32) -> u64;
    fn f280320(&mut self, data: u64, new_bytes: u64, n: u32) -> u64;
    /// `0x1ff4860(entry + 0xc)`: a value for `0xa8e930`.
    fn f1ff4860(&mut self, at: u64) -> u32;
    /// `0xa8e930(entry, value, 1)`.
    fn fa8e930(&mut self, entry: u64, value: u32, flag: u8);
}

/// The stack of entries passing (`0xa90e60`): count, capacity, growth (bit 31: the other allocator), data.
pub const PASS_COUNT: u32 = 0x2f71528;
pub const PASS_CAPACITY: u32 = 0x2f71530;
pub const PASS_GROWTH: u32 = 0x2f71534;
pub const PASS_DATA: u32 = 0x2f71538;
/// The heap of `0x24bce0`.
pub const PASS_HEAP: u32 = 0x3014380;
/// The first argument of `0x1bcaf70` (kind 14).
pub const KIND14_OBJECT: u32 = 0x2f93d50;

/// A handle's count (`+4` of its table slot, u16) lowered; `0x1ff71f0(handle)` at 0.
fn release_ref<H: EntryHost>(h: &mut H, handle: u32) {
    let table = h.global(HANDLES);
    let table = h.read_u64(table);
    let at = table.wrapping_add(((handle & 0xffff) as u64) << 4) + 4;
    let v = h.read_u16(at).wrapping_add(0xffff);
    h.write_u16(at, v);
    if v == 0 {
        h.f1ff71f0(handle);
    }
}

/// `0xa90e60(entry)`: nothing unless `[0x1ff8f80(&local, entry + 0xc)]` is set (the local's object called at
/// `+0x18` either way). Then `0x1bcaf70(0x2f93d50, +0x74)` for kind 14; the entry's condition at `+0x28` emptied (its
/// handles `+0x18`, `+0x3c`, `+0x48` released, the fields cleared: `+0 = -1`, `+0x30 = -1`, `+0x44 = 1`,
/// `+0x4c = 0xffff`, the rest 0, then the empty value's three handles 0 released); `0x7c7a20(&id)` (`+8`); the
/// entry pushed on the stack at `0x2f71528` (grown by `max(needed, [0x2f71534] & 0x7fffffff)`), `0xa8e930(entry,
/// 0x1ff4860(entry + 0xc), 1)`, popped (when the count is above 0); `0x7c7ad0(&id, 1)`.
pub fn entry_pass<H: EntryHost>(h: &mut H, entry: u64) {
    let local = h.local(8);
    h.write_u64(local, 0);
    let p = h.f1ff8f80(local, entry + 0xc);
    let value = h.read_u64(p);
    let object = h.read_u64(local);
    if object != 0 {
        h.virtual_call(object, 0x18);
    }
    if value == 0 {
        return;
    }
    let cond = entry + 0x28;
    if h.read_u32(cond) == 0xe {
        let at = h.global(KIND14_OBJECT);
        let v = h.read_u16(entry + 0x74);
        h.f1bcaf70(at, v);
    }
    for off in [0x18, 0x3c, 0x48] {
        let handle = h.read_u32(cond + off);
        release_ref(h, handle);
    }
    h.write_u64(cond, u64::MAX);
    h.write_u64(cond + 8, 0);
    h.write_u64(cond + 0x10, 0);
    h.write_u32(cond + 0x18, 0);
    h.write_u64(cond + 0x20, 0);
    h.write_u64(cond + 0x28, 0);
    h.write_u32(cond + 0x30, 0xffff_ffff);
    h.write_u64(cond + 0x34, 0);
    h.write_u64(cond + 0x3c, 0);
    h.write_u64(cond + 0x44, 1);
    h.write_u16(cond + 0x4c, 0xffff);
    for _ in 0..3 {
        release_ref(h, 0);
    }
    let id = h.local(4);
    let own = h.read_u32(entry + 8);
    h.write_u32(id, own);
    h.f7c7a20(id);
    let count_at = h.global(PASS_COUNT);
    let capacity_at = h.global(PASS_CAPACITY);
    let data_at = h.global(PASS_DATA);
    let mut count = h.read_u32(count_at);
    let capacity = h.read_u32(capacity_at);
    if count >= capacity && count.wrapping_add(1) > capacity {
        let mut more = count - capacity + 1;
        let growth_at = h.global(PASS_GROWTH);
        let growth = h.read_u32(growth_at);
        if growth & 0x7fff_ffff >= more {
            more = growth & 0x7fff_ffff;
        }
        let new = more.wrapping_add(capacity);
        let data = h.read_u64(data_at);
        let data = if growth as i32 >= 0 {
            let heap = h.global(PASS_HEAP);
            h.f24bce0(heap, data, capacity.wrapping_mul(8), new.wrapping_mul(8))
        } else {
            h.f280320(data, (new as u64) << 3, 1)
        };
        let c = h.read_u32(capacity_at);
        h.write_u32(capacity_at, c.wrapping_add(more));
        count = h.read_u32(count_at);
        h.write_u64(data_at, data);
    }
    let data = h.read_u64(data_at);
    count = count.wrapping_add(1);
    h.write_u32(count_at, count);
    h.write_u64(data + count as u64 * 8 - 8, entry);
    let v = h.f1ff4860(entry + 0xc);
    h.fa8e930(entry, v, 1);
    let count = h.read_u32(count_at);
    if count != 0 {
        h.write_u32(count_at, count - 1);
    }
    let own = h.read_u32(entry + 8);
    h.write_u32(id, own);
    h.f7c7ad0(id, 1);
}

/// The address of entry `index` (0 when its block has none).
fn entry_address<H: EntryHost>(h: &mut H, index: u16) -> u64 {
    let block = (index / 11) as u64;
    let slot = (index % 11) as u64;
    let blocks = h.global(ENTRY_BLOCKS);
    let lo = h.read_u32(blocks + block * 8 + 8) as u64;
    let hi = h.read_u32(blocks + block * 8 + 0xc) as u64;
    (lo | hi << 32).wrapping_add(slot * ENTRY_SIZE)
}

/// `0xa8ed90()`: the walk counted in `[0x364f510]`; each entry from `[0x2f71510]` along `+4` checked (`0xa8d710`) until
/// the index `0xffff` or an entry address of 0. The count is lowered after when above 0 (the value read after the
/// last entry, the raised one when the walk ends at an address of 0 or never starts).
pub fn walk_entries<H: EntryHost>(h: &mut H) {
    let depth = h.global(WALK_DEPTH);
    let mut count = h.read_u32(depth).wrapping_add(1);
    h.write_u32(depth, count);
    let first = h.global(FIRST_ENTRY);
    let mut index = h.read_u16(first);
    if index != NO_ENTRY {
        let mut entry = entry_address(h, index);
        while entry != 0 {
            h.fa8d710(entry);
            index = h.read_u16(entry + 4);
            if index == NO_ENTRY {
                count = h.read_u32(depth);
                break;
            }
            entry = entry_address(h, index);
        }
    }
    if count as i32 > 0 {
        h.write_u32(depth, count - 1);
    }
}

/// The slot loop of kinds 4, 8, 9, 14, 15: no pass (0) at the first slot `0..16` whose record (`0x9d4d50(slot, x)`,
/// a pointer of 0 when `[0x35c8cd9]` is 0) has bit 0 of `+0`, `+0x1d == 1` and its bit clear in the entry's `+0x168`.
fn slots_clear<H: EntryHost>(h: &mut H, entry: u64) -> bool {
    let x = h.f9d5130();
    for slot in 0..16u8 {
        let flag = h.global(SLOT_FLAG);
        let p = if h.read_u8(flag) == 0 { 0 } else { h.f9d4d50(slot, x) };
        if h.read_u8(p) & 1 != 0 && h.read_u8(p + 0x1d) == 1 && h.read_u32(entry + 0x168) >> slot & 1 == 0 {
            return false;
        }
    }
    true
}

/// The handle table's object of the u16 handle at `at` when its type is `kind`.
fn handle_object<H: EntryHost>(h: &mut H, at: u64, kind: u8) -> u64 {
    let handle = h.read_u16(at) as u64;
    let table = h.global(HANDLES);
    let table = h.read_u64(table);
    let slot = table.wrapping_add(handle << 4);
    if h.read_u8(slot + 6) != kind {
        return 0;
    }
    h.read_u64(slot + 8)
}

/// `0xa8d710(entry)`: nothing (0) when the entry's `+0x20` bit 2 is set. Else the mask of slots `0..16` whose
/// `0x9d4f40(slot, 0x9d5130())` record has bit 0, `+0x1d == 1` and no bit in `+0x168`, then by the kind `+0x28`:
/// - 0: a time (`+0x2c`: 0 `0x987b60`, 1 `0x978f50`, 2 `0x1ce5d50`, else no pass) less `+0x124[+0x2c]` at least `+0x30`;
/// - 1: `0xa8df40(+0x34)`'s `+0x20` bit 0 clear (none: no pass); 2: `+0x13c` set;
/// - 3, 6: `0xa8fee0` on handle `+0x40` (type `0xf`, object `+0xa0`) / `0x9f0e10(+0x50)` (`+0x14`), passing without one;
/// - 4: `0x76a620(&mask, +0x48)` and the slot loop; 14, 15: the slot loop;
/// - 5: `0x9fda80(0x9fb020()) == 0`; 13: `0xbf6e10(0x9fb020() + 0x26a8) == 0`;
/// - 7: no pass when `0x9c8c40(0x9c4750())` and its `+0x78 == +0x54`;
/// - 8: id `+0x58` of type `0x10000`: `0x9fa310(0x9fb020(), id) == 0`, else the slot loop;
/// - 9: `0x6c4120(+0x5c, &mask)`; type `0x20000`: `0xab9610(0x9f4020(id))` (passing without one), else the slot loop;
/// - 10: `0xac4fc0()` with `+0 == 0` and `0xac4f90(.., &entry +0) == 0`;
/// - 11: the units of handle `+0x64` (type `0x16`, `0x63d630` each) or unit id `+0x60`, those without `+0x39` bit 3
///   counted, those whose `+0x3c` bit 7 equals `+0x6c == 0` matching; at least `+0x68` (when above 0, else all) match;
/// - 12: the text of handle `+0x70` (type 3) hashed (`0x2d2f90`) and looked up (`0x7ce120`): a pass without a handle,
///   when not found, or found without `+0x25` bit 2;
/// - other: no pass.
///
/// A pass calls `0xa90e60(entry)` and returns 1.
pub fn entry_check<H: EntryHost>(h: &mut H, entry: u64) -> u8 {
    if h.read_u32(entry + 0x20) >> 2 & 1 != 0 {
        return 0;
    }
    let mask = h.local(4);
    h.write_u32(mask, 0);
    let x = h.f9d5130();
    for slot in 0..16u8 {
        let p = h.f9d4f40(slot, x);
        if h.read_u8(p) & 1 != 0 && h.read_u8(p + 0x1d) == 1 {
            let bit = 1u32 << slot;
            if h.read_u32(entry + 0x168) & bit == 0 {
                let m = h.read_u32(mask);
                h.write_u32(mask, m | bit);
            }
        }
    }
    let pass = match h.read_u32(entry + 0x28) {
        0 => {
            let which = h.read_u32(entry + 0x2c);
            let time = match which {
                0 => h.f987b60(),
                1 => h.f978f50(),
                2 => {
                    let tmp = h.local(8);
                    h.f1ce5d50(tmp)
                }
                _ => return 0,
            };
            let which = h.read_u32(entry + 0x2c) as u64;
            let v = h.read_u32(time).wrapping_sub(h.read_u32(entry + which * 4 + 0x124));
            v as i32 >= h.read_u32(entry + 0x30) as i32
        }
        1 => {
            let p = h.fa8df40(entry + 0x34);
            if p == 0 {
                return 0;
            }
            h.read_u8(p + 0x20) & 1 == 0
        }
        2 => h.read_u32(entry + 0x13c) != 0,
        3 => {
            let object = handle_object(h, entry + 0x40, 0xf);
            object == 0 || h.fa8fee0(entry, object + 0xa0) != 0
        }
        4 => {
            h.f76a620(mask, entry + 0x48);
            slots_clear(h, entry)
        }
        5 => {
            let x = h.f9fb020();
            h.f9fda80(x) == 0
        }
        6 => {
            let id = h.read_u32(entry + 0x50);
            let p = h.f9f0e10(id);
            p == 0 || h.fa8fee0(entry, p + 0x14) != 0
        }
        7 => {
            let x = h.f9c4750();
            !(h.f9c8c40(x) != 0 && h.read_u32(x + 0x78) == h.read_u32(entry + 0x54))
        }
        8 => {
            let id = h.read_u32(entry + 0x58);
            if id & 0xffff_0000 == 0x10000 {
                let x = h.f9fb020();
                h.f9fa310(x, id) == 0
            } else {
                slots_clear(h, entry)
            }
        }
        9 => {
            let id = h.read_u32(entry + 0x5c);
            h.f6c4120(id, mask);
            let id = h.read_u32(entry + 0x5c);
            if id & 0xffff_0000 == 0x20000 {
                let p = h.f9f4020(id);
                p == 0 || h.fab9610(p) != 0
            } else {
                slots_clear(h, entry)
            }
        }
        10 => {
            let x = h.fac4fc0();
            if h.read_u32(x) != 0 {
                return 0;
            }
            let id = h.local(4);
            let own = h.read_u32(entry);
            h.write_u32(id, own);
            if h.fac4f90(x, id) != 0 {
                return 0;
            }
            true
        }
        11 => {
            let want = h.read_u32(entry + 0x6c) == 0;
            let (mut all, mut matching) = (0i32, 0i32);
            let list = handle_object(h, entry + 0x64, 0x16);
            if list != 0 {
                let n = h.read_u32(list + 0x18) as i32;
                let ids = h.read_u64(list + 0x28);
                for i in 0..n.max(0) as u64 {
                    let unit = h.f63d630(ids + i * 4);
                    if unit != 0 && h.read_u8(unit + 0x39) & 8 == 0 {
                        all += 1;
                        if (h.read_u8(unit + 0x3c) >> 7 == 1) == want {
                            matching += 1;
                        }
                    }
                }
            } else {
                let id = h.read_u32(entry + 0x60);
                if id.wrapping_sub(1) <= 0xffff_fffd {
                    let index = id >> 22;
                    let count = h.global(UNIT_COUNT);
                    if index < h.read_u32(count) {
                        let pages = h.global(UNIT_PAGES) + (index as u64 >> 4) * 8;
                        let lo = h.read_u32(pages);
                        let hi = h.read_u32(pages + 4);
                        let xor_key = h.global(UNIT_XOR_KEY);
                        let xor_key = h.read_u32(xor_key);
                        let add_key = h.global(UNIT_ADD_KEY);
                        let add_key = h.read_u32(add_key);
                        let unit = unit_address(lo, hi, xor_key, add_key, index as u16).unwrap_or(0);
                        let unit = if h.read_u32(unit + 0x10) == id { unit } else { 0 };
                        if unit != 0 && h.read_u8(unit + 0x39) & 8 == 0 {
                            all = 1;
                            if (h.read_u8(unit + 0x3c) >> 7 == 1) == want {
                                matching = 1;
                            }
                        }
                    }
                }
            }
            let least = h.read_u32(entry + 0x68) as i32;
            matching >= if least > 0 { least } else { all }
        }
        12 => {
            let object = handle_object(h, entry + 0x70, 3);
            if object == 0 {
                true
            } else {
                let flags = h.read_u32(object + 0x14);
                let chars = if flags >> 1 & 1 != 0 { h.read_u64(object + 0x18) } else { object + 0x18 };
                let len = h.read_u32(object + 0x10) >> 2;
                let view = h.local(0x10);
                h.write_u64(view, chars);
                h.write_u64(view + 8, len as u64);
                let text = h.local(0x18);
                h.f280ec0(text, chars, len, view);
                let chars = h.read_u64(view);
                let len = h.read_u32(view + 8);
                let hash = h.f2d2f90(chars, len, TEXT_SEED);
                let kind = h.read_u8(object + 0x20) as u64;
                let table = h.global(TEXT_TABLES) + kind * 0x28;
                let found = h.f7ce120(table, hash, text);
                if h.read_u32(text + 4) & 3 == 3 {
                    let buffer = h.read_u64(text + 8);
                    h.f280220(buffer, 0);
                }
                h.write_u32(text + 4, 0xa);
                h.write_u32(text, 4);
                h.write_u64(text + 8, 0xbad);
                found == 0 || h.read_u8(found + 0x25) >> 2 & 1 == 0
            }
        }
        13 => {
            let x = h.f9fb020();
            h.fbf6e10(x + 0x26a8) == 0
        }
        14 | 15 => slots_clear(h, entry),
        _ => return 0,
    };
    if pass {
        h.fa90e60(entry);
    }
    pass as u8
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};

    const ENTRY: u64 = 0x10_0000;
    /// The slot records of the loops: one that ends it, one that does not.
    const HIT: u64 = 0x7000;
    const MISS: u64 = 0x7100;
    /// The kind by the first call after the mask loop (kind, `+0x2c`).
    const KIND_SITES: [(u32, (u32, u32)); 17] = [
        (0xa8d7ee, (0, 0)), (0xa8d7e7, (0, 1)), (0xa8d7e0, (0, 2)), (0xa8d812, (1, 0)), (0xa8d86c, (3, 0)),
        (0xa8d881, (4, 0)), (0xa8d8df, (5, 0)), (0xa8d972, (6, 0)), (0xa8d998, (7, 0)), (0xa8d9d5, (8, 0)),
        (0xa8d9ef, (8, 0)), (0xa8daa0, (9, 0)), (0xa8db2f, (10, 0)), (0xa8dcc6, (12, 0)), (0xa8d8f7, (13, 0)),
        (0xa8d913, (14, 0)), (0xa8db9b, (11, 0)),
    ];

    struct Entries {
        r: Recorder,
        func: u32,
        locals: u64,
        depth: u32,
        object_at: u64,
    }

    impl Entries {
        fn has(&self, site: u32) -> bool {
            self.r.traced.iter().any(|c| c.0 == site)
        }
        fn passes(&self) -> bool {
            self.has(0xa8dd4d)
        }
        fn kind(&self) -> (u32, u32) {
            // the first call after the 16 of the mask loop
            let first = self.r.traced.get(17).map_or(0, |c| c.0);
            KIND_SITES.iter().find(|(s, _)| *s == first).map_or(
                // no call: kind 15's loop when 0x9d5130 is at a8da40, else kind 2 by the pass
                if first == 0xa8da40 { (15, 0) } else { (2, 0) },
                |(_, k)| *k,
            )
        }
        fn loop_site(&self) -> u32 {
            match self.kind().0 {
                4 => 0xa8d8aa,
                8 => 0xa8da0f,
                9 => 0xa8dafa,
                14 => 0xa8d93a,
                _ => 0xa8da60,
            }
        }
    }

    impl EntryHost for Entries {
        fn read_u8(&mut self, at: u64) -> u8 {
            match at {
                HIT => 1,
                a if a == HIT + 0x1d => 1,
                a if a == SLOT_FLAG as u64 => 1,
                _ => 0,
            }
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            if self.func == 0xa8ed90 {
                // the first entry, then the next ones while the trace has checks
                let n = self.r.calls.len();
                if at == FIRST_ENTRY as u64 {
                    return if self.r.traced.is_empty() { NO_ENTRY } else { 0 };
                }
                return if n < self.r.traced.len() { n as u16 } else { NO_ENTRY };
            }
            0
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            if self.func == 0xa8ed90 {
                return match at {
                    a if a == WALK_DEPTH as u64 => self.depth,
                    // block pointers
                    a if a >= ENTRY_BLOCKS as u64 + 8 && a < WALK_DEPTH as u64 => {
                        if (a - ENTRY_BLOCKS as u64) % 8 == 0 { 0x10_0000 } else { 0 }
                    }
                    _ => 0,
                };
            }
            if self.func == 0xa90e60 {
                let grows = self.has(0xa9101c) || self.has(0xa91036);
                return match at {
                    a if a == ENTRY + 0x28 => if self.has(0xa90ec4) { 0xe } else { 0 },
                    a if a == PASS_CAPACITY as u64 => !grows as u32,
                    a if a == PASS_GROWTH as u64 => if self.has(0xa91036) { 0x8000_0000 } else { 0 },
                    _ => 0,
                };
            }
            match at {
                a if a == ENTRY + 0x20 => if self.r.traced.is_empty() { 4 } else { 0 },
                a if a == ENTRY + 0x28 => self.kind().0,
                a if a == ENTRY + 0x2c => self.kind().1,
                // the time against `+0x30` (1)
                0x9000 => self.passes() as u32,
                a if a == ENTRY + 0x30 => 1,
                a if a == ENTRY + 0x13c => self.passes() as u32,
                _ => 0,
            }
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match at {
                // the value of 0x1ff8f80: set when the pass goes on; the local's object when it is called
                0xa000 => self.has(0xa90fc0) as u64,
                a if a == self.object_at && a != 0 => self.has(0xa90e99) as u64,
                _ => 0,
            }
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            if at == WALK_DEPTH as u64 {
                self.depth = value;
            }
        }
        fn write_u64(&mut self, _: u64, _: u64) {}
        fn write_u16(&mut self, _: u64, _: u16) {}
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn f1ff8f80(&mut self, local: u64, _: u64) -> u64 {
            self.object_at = local;
            self.r.call(0xa90e83, 0x1ff8f80);
            0xa000
        }
        fn virtual_call(&mut self, _: u64, offset: u32) {
            assert_eq!(offset, 0x18);
            self.r.virtual_call(0xa90e99);
        }
        fn f1bcaf70(&mut self, _: u64, _: u16) {
            self.r.call(0xa90ec4, 0x1bcaf70);
        }
        fn f1ff71f0(&mut self, _: u32) {
            let site = self.r.traced.get(self.r.calls.len()).map_or(0, |c| c.0);
            self.r.call(site, 0x1ff71f0);
        }
        fn f7c7a20(&mut self, _: u64) {
            self.r.call(0xa90fc0, 0x7c7a20);
        }
        fn f7c7ad0(&mut self, _: u64, _: u8) {
            self.r.call(0xa9109e, 0x7c7ad0);
        }
        fn f24bce0(&mut self, _: u64, _: u64, _: u32, _: u32) -> u64 {
            self.r.call(0xa9101c, 0x24bce0);
            0
        }
        fn f280320(&mut self, _: u64, _: u64, _: u32) -> u64 {
            self.r.call(0xa91036, 0x280320);
            0
        }
        fn f1ff4860(&mut self, _: u64) -> u32 {
            self.r.call(0xa91066, 0x1ff4860);
            0
        }
        fn fa8e930(&mut self, _: u64, _: u32, _: u8) {
            self.r.call(0xa91073, 0xa8e930);
        }
        fn fa8d710(&mut self, _: u64) -> u8 {
            self.r.call(0xa8ee0d, 0xa8d710);
            0
        }
        fn f9d5130(&mut self) -> u64 {
            let site = if self.r.calls.is_empty() {
                0xa8d754
            } else {
                match self.kind().0 {
                    4 => 0xa8d886,
                    8 => 0xa8d9ef,
                    9 => 0xa8dad4,
                    14 => 0xa8d913,
                    _ => 0xa8da40,
                }
            };
            self.r.call(site, 0x9d5130);
            0
        }
        fn f9d4f40(&mut self, _: u8, _: u64) -> u64 {
            self.r.call(0xa8d76c, 0x9d4f40);
            MISS
        }
        fn f9d4d50(&mut self, _: u8, _: u64) -> u64 {
            let site = self.loop_site();
            self.r.call(site, 0x9d4d50);
            // the loop ends here when the trace's next call is not another of these and there is no pass
            if !self.r.next_is(site) && !self.passes() { HIT } else { MISS }
        }
        fn f987b60(&mut self) -> u64 {
            self.r.call(0xa8d7ee, 0x987b60);
            0x9000
        }
        fn f978f50(&mut self) -> u64 {
            self.r.call(0xa8d7e7, 0x978f50);
            0x9000
        }
        fn f1ce5d50(&mut self, _: u64) -> u64 {
            self.r.call(0xa8d7e0, 0x1ce5d50);
            0x9000
        }
        fn fa8df40(&mut self, _: u64) -> u64 {
            self.r.call(0xa8d812, 0xa8df40);
            if self.r.traced.len() > self.r.calls.len() { 0x9100 } else { 0 }
        }
        fn fa8fee0(&mut self, _: u64, _: u64) -> u8 {
            self.r.call(if self.kind().0 == 3 { 0xa8d86c } else { 0xa8d987 }, 0xa8fee0);
            self.passes() as u8
        }
        fn f76a620(&mut self, _: u64, _: u64) {
            self.r.call(0xa8d881, 0x76a620);
        }
        fn f9fb020(&mut self) -> u64 {
            let site = match self.kind().0 {
                5 => 0xa8d8df,
                13 => 0xa8d8f7,
                _ => 0xa8d9d5,
            };
            self.r.call(site, 0x9fb020);
            0
        }
        fn f9fda80(&mut self, _: u64) -> u32 {
            self.r.call(0xa8d8e7, 0x9fda80);
            !self.passes() as u32
        }
        fn fbf6e10(&mut self, _: u64) -> u8 {
            self.r.call(0xa8d903, 0xbf6e10);
            !self.passes() as u8
        }
        fn f9fa310(&mut self, _: u64, _: u32) -> u8 {
            self.r.call(0xa8d9df, 0x9fa310);
            !self.passes() as u8
        }
        fn f9f0e10(&mut self, _: u32) -> u64 {
            self.r.call(0xa8d972, 0x9f0e10);
            self.has(0xa8d987) as u64 * 0x9200
        }
        fn f9c4750(&mut self) -> u64 {
            self.r.call(0xa8d998, 0x9c4750);
            0x9300
        }
        fn f9c8c40(&mut self, _: u64) -> u8 {
            self.r.call(0xa8d9a3, 0x9c8c40);
            !self.passes() as u8
        }
        fn f6c4120(&mut self, _: u32, _: u64) {
            self.r.call(0xa8daa0, 0x6c4120);
        }
        fn f9f4020(&mut self, _: u32) -> u64 {
            self.r.call(0xa8dab6, 0x9f4020);
            self.has(0xa8dac7) as u64 * 0x9500
        }
        fn fab9610(&mut self, _: u64) -> u8 {
            self.r.call(0xa8dac7, 0xab9610);
            self.passes() as u8
        }
        fn fac4fc0(&mut self) -> u64 {
            self.r.call(0xa8db2f, 0xac4fc0);
            0x9400
        }
        fn fac4f90(&mut self, _: u64, _: u64) -> u32 {
            self.r.call(0xa8db48, 0xac4f90);
            !self.passes() as u32
        }
        fn f63d630(&mut self, _: u64) -> u64 {
            self.r.call(0xa8db9b, 0x63d630);
            0
        }
        fn f280ec0(&mut self, _: u64, _: u64, _: u32, _: u64) {
            self.r.call(0xa8dcc6, 0x280ec0);
        }
        fn f2d2f90(&mut self, _: u64, _: u32, _: u32) -> u32 {
            self.r.call(0xa8dcdb, 0x2d2f90);
            0
        }
        fn f7ce120(&mut self, _: u64, _: u32, _: u64) -> u64 {
            self.r.call(0xa8dcfe, 0x7ce120);
            0
        }
        fn f280220(&mut self, _: u64, _: u64) {
            self.r.call(0xa8dd17, 0x280220);
        }
        fn fa90e60(&mut self, _: u64) {
            self.r.call(0xa8dd4d, 0xa90e60);
        }
    }

    fn entries(run: &Run, func: u32) -> Entries {
        Entries { r: Recorder::new(run), func, locals: 0x20_0000, depth: 0, object_at: 0 }
    }

    pub(crate) fn check_walk(run: &Run) {
        let mut e = entries(run, 0xa8ed90);
        walk_entries(&mut e);
        e.r.check();
        assert_eq!(e.depth, 0, "the walk count is restored");
    }

    pub(crate) fn check_entry(run: &Run) {
        let mut e = entries(run, 0xa8d710);
        entry_check(&mut e, ENTRY);
        e.r.check();
    }

    pub(crate) fn check_pass(run: &Run) {
        let mut e = entries(run, 0xa90e60);
        entry_pass(&mut e, ENTRY);
        e.r.check();
    }

    #[test]
    fn entries_in_the_trace_format() {
        check_pass(&parse(
            "call 1 0 a90e60 a8dd4d a90e83:1ff8f80 a90e99:2bd510 a90fc0:7c7a20 a91066:1ff4860 a91073:a8e930              a9109e:7c7ad0
",
            None,
        )[0]);
        check_pass(&parse("call 1 0 a90e60 a8dd4d a90e83:1ff8f80
", None)[0]);
        check_pass(&parse(
            "call 1 0 a90e60 a8dd4d a90e83:1ff8f80 a90ec4:1bcaf70 a90fc0:7c7a20 a9101c:24bce0 a91066:1ff4860              a91073:a8e930 a9109e:7c7ad0
",
            None,
        )[0]);
        check_walk(&parse("call 1 0 a8ed90 ac0cf0\n", None)[0]);
        check_walk(&parse("call 1 0 a8ed90 ac0cf0 a8ee0d:a8d710 a8ee0d:a8d710 a8ee0d:a8d710\n", None)[0]);
        let mask = "a8d754:9d5130 ".to_string() + &"a8d76c:9d4f40 ".repeat(16);
        check_entry(&parse("call 1 0 a8d710 a8ee0d\n", None)[0]);
        check_entry(&parse(&format!("call 1 0 a8d710 a8ee0d {mask}a8d7ee:987b60\n"), None)[0]);
        check_entry(&parse(&format!("call 1 0 a8d710 a8ee0d {mask}a8d7ee:987b60 a8dd4d:a90e60\n"), None)[0]);
        check_entry(&parse(
            &format!("call 1 0 a8d710 a8ee0d {mask}a8d881:76a620 a8d886:9d5130 a8d8aa:9d4d50 a8d8aa:9d4d50\n"),
            None,
        )[0]);
        check_entry(&parse(
            &format!("call 1 0 a8d710 a8ee0d {mask}a8d881:76a620 a8d886:9d5130 {}a8dd4d:a90e60\n",
                "a8d8aa:9d4d50 ".repeat(16)),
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
