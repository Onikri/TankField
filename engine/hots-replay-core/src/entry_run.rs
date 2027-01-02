//! The run of one entry of the `0x170`-byte list at `0x364f210` (Base98785; see `entry_list.rs`), call by call from
//! the machine code: `0xa8e190(entry, &arg, value)` (called by the trigger run `0xac0540` at `0xac06be`) and the
//! functions of its page it runs in place: `0xa8e930` (after the run; also called by `0xa90e60` at `0xa9106e`),
//! `0xa8e6d0` (its tail jump), `0xa8e020` (the entry freed), `0xa8e870` (a pointer pushed on a growing array).
//!
//! `0xa8e190` returns 0 unless the entry's state `+0xc` has a value (`0x1ff8f80`). It then takes over the passing
//! entry's (top of the stack `0x2f71528`) objects `+0x10`/`+0x18` when it has none, stores three values at `+0x148`
//! (`0x987b60`, `0x978f50`, `0x1ce5d50`), pushes itself on the stack and runs the entry's state (`0x1ff4ab0`, the
//! Galaxy interpreter, not ported here). On the result `0x2008006d` with `+0x140` bit 2 it hands an empty value to
//! the passing entry (`+0x28`, its handles in the table `0x4020980`) and `0x1ff3380` resumes that entry. Then
//! `0xa8e930`, the stack popped (bit 3 of `+0x20` carried to the new top), `0x7c7ad0(&id, done)`; the result is
//! the done byte written by `0x1ff4ab0`.
//!
//! Every outside call goes through [`EntryRunHost::call`] with the engine's arguments.

use crate::entry_list::{FIRST_ENTRY, HANDLES, PASS_CAPACITY, PASS_COUNT, PASS_DATA, PASS_GROWTH, PASS_HEAP, WALK_DEPTH};

/// The result of `0x1ff4ab0` (and `0xa8e930`'s value) that sets `+0x20` bit 0 and ends in `0xa8e6d0`.
pub const RESUME: u32 = 0x2008006d;
/// `0xa8e930`: the array of entries to free after the walks (`[0x364f510] > 0`), pushed by `0xa8e870`.
pub const PENDING: u32 = 0x364f1f8;
/// `0xa8e020`: the generation compared with the entry's `+0 >> 22` (the first dword at `0x364f210`).
pub const GENERATION: u32 = 0x364f210;
/// `0xa8e020`: the list fields of `0xa8d4b0` (`+0` of a full index, else by the walks in progress).
pub const LIST_FULL: [u32; 2] = [0x2f71516, 0x2f71522];
pub const LIST_WALKING: [u32; 2] = [0x2f71512, 0x2f7151e];
pub const LIST_IDLE: [u32; 2] = [0x2f71514, 0x2f71520];
/// `0xa8e020`: the fourth argument of `0xa8ff70`.
pub const LIST_TAIL: u32 = 0x2f7151c;

pub trait EntryRunHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, v: u8);
    fn write_u16(&mut self, at: u64, v: u16);
    fn write_u32(&mut self, at: u64, v: u32);
    fn write_u64(&mut self, at: u64, v: u64);
    /// The address of the image's `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A stack buffer of `bytes` (not zeroed: the engine writes before it reads).
    fn local(&mut self, bytes: u32) -> u64;
    /// `target(args…)` returning to `ret`; `rax`.
    fn call(&mut self, ret: u32, target: u32, args: &[u64]) -> u64;
    /// `[[object] + offset](object)` returning to `ret`; `rax`.
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32) -> u64;
}

/// `0xa8e6d0(out)` and `0xa8e262..0xa8e2a4`: `out[0..3] = [0x987b60()], [0x978f50()], [0x1ce5d50(scratch)]`.
fn three_values<H: EntryRunHost>(h: &mut H, out: u64, rets: [u32; 3], scratch: u64) {
    for i in 0..3u64 {
        let p = match i {
            0 => h.call(rets[0], 0x987b60, &[]),
            1 => h.call(rets[1], 0x978f50, &[]),
            _ => h.call(rets[2], 0x1ce5d50, &[scratch]),
        };
        let v = h.read_u32(p);
        h.write_u32(out + i * 4, v);
    }
}

/// `0xa8e6d0(out)`.
pub fn entry_values<H: EntryRunHost>(h: &mut H, out: u64) {
    let scratch = h.local(8);
    three_values(h, out, [0xa8e708, 0xa8e701, 0xa8e6fa], scratch);
}

/// A handle's count (`+4` of its table slot, u16) raised or lowered; `0x1ff71f0(handle)` when lowered to 0.
fn handle_count<H: EntryRunHost>(h: &mut H, handle: u32, up: bool, ret: u32) {
    let table = h.global(HANDLES);
    let table = h.read_u64(table);
    let at = table.wrapping_add(((handle & 0xffff) as u64) << 4) + 4;
    let v = h.read_u16(at).wrapping_add(if up { 1 } else { 0xffff });
    h.write_u16(at, v);
    if !up && v == 0 {
        h.call(ret, 0x1ff71f0, &[handle as u64]);
    }
}

/// `0xa8e190(entry, &arg, value)`: the done byte.
pub fn entry_run<H: EntryRunHost>(h: &mut H, entry: u64, arg: u64, value: u32) -> u8 {
    let slot = h.local(8);
    let p = h.call(0xa8e1bb, 0x1ff8f80, &[slot, entry + 0xc]);
    let state = h.read_u64(p);
    let object = h.read_u64(slot);
    if object != 0 {
        h.virtual_call(0xa8e1cd, object, 0x18);
    }
    if state == 0 {
        return 0;
    }
    let a = h.read_u32(arg);
    h.write_u32(entry + 0x140, a);
    let count_at = h.global(PASS_COUNT);
    let data_at = h.global(PASS_DATA);
    let count = h.read_u32(count_at);
    let passing = if count != 0 {
        let data = h.read_u64(data_at);
        h.read_u64(data + count as u64 * 8 - 8)
    } else {
        0
    };
    h.write_u32(entry + 0x138, 0);
    if h.read_u64(entry + 0x10) == 0 && passing != 0 {
        let old = h.read_u64(entry + 0x18);
        if old != 0 {
            h.call(0xa8e238, 0xa3a860, &[old]);
            h.write_u64(entry + 0x18, 0);
        }
        for (at, ret) in [(0x10, 0xa8e24b), (0x18, 0xa8e25e)] {
            let o = h.read_u64(passing + at);
            if o != 0 {
                let copy = h.virtual_call(ret, o, 0x40);
                h.write_u64(entry + at, copy);
            }
        }
    }
    three_values(h, entry + 0x148, [0xa8e297, 0xa8e290, 0xa8e289], slot);
    let id = h.read_u32(entry + 8);
    h.write_u32(slot, id);
    h.call(0xa8e2b5, 0x7c7a20, &[slot]);
    pass_push(h, entry);
    let done = h.local(1);
    h.write_u8(done, 0);
    let flags = h.read_u32(entry + 0x140);
    let result =
        h.call(0xa8e387, 0x1ff4ab0, &[entry + 0xc, value as u64, done, (flags & 1) as u64, ((flags >> 1) & 1) as u64])
            as u32;
    let mut skip_check = false;
    if result == RESUME {
        let bit2 = (h.read_u32(entry + 0x140) >> 2) & 1 != 0;
        h.write_u8(done, 1);
        if bit2 && passing != 0 {
            resume_passing(h, entry, passing, slot);
        } else {
            skip_check = true;
        }
    }
    if skip_check || h.read_u8(done) != 0 {
        h.call(0xa8e564, 0xa8f7f0, &[entry + 8, 0]);
    }
    let flag = h.read_u8(done);
    entry_finish(h, entry, result, flag);
    // 0xa8e574: the stack popped; bit 3 of the popped entry's +0x20 carried to the new top
    let mut count = h.read_u32(count_at);
    if count != 0 {
        let data = h.read_u64(data_at);
        let top = h.read_u64(data + count as u64 * 8 - 8);
        let carry = top != 0 && (h.read_u32(top + 0x20) >> 3) & 1 != 0;
        count -= 1;
        h.write_u32(count_at, count);
        if carry && count != 0 {
            let below = h.read_u64(data + count as u64 * 8 - 8);
            if below != 0 {
                let f = h.read_u32(below + 0x20) | 8;
                h.write_u32(below + 0x20, f);
            }
        }
    }
    let id = h.read_u32(entry + 8);
    h.write_u32(slot, id);
    let flag = h.read_u8(done);
    h.call(0xa8e5ea, 0x7c7ad0, &[slot, flag as u64]);
    h.read_u8(done)
}

/// `0xa8e2b5..0xa8e35b`: `entry` pushed on the stack at `0x2f71528` (grown by `max(needed, [0x2f71534] &
/// 0x7fffffff)`: `0x24bce0` on the heap `0x3014380`, or `0x280320` with bit 31).
fn pass_push<H: EntryRunHost>(h: &mut H, entry: u64) {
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
            h.call(0xa8e316, 0x24bce0, &[heap, data, capacity.wrapping_mul(8) as u64, new.wrapping_mul(8) as u64])
        } else {
            h.call(0xa8e330, 0x280320, &[data, (new as u64) << 3, 1])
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
}

/// `0xa8e3b4..0xa8e54a`: the passing entry gets an empty value (kind 1, `+0xc` the entry's `+0`) in `+0x28` and is
/// resumed (`0x1ff3380`) when its state has a value; the entry's `+0x138` takes the passing one's `+0`.
fn resume_passing<H: EntryRunHost>(h: &mut H, entry: u64, passing: u64, slot: u64) {
    let own = h.read_u32(entry);
    let empty = h.local(0x50);
    let fields: [(u64, u64, u64); 13] = [
        (0, 4, 1),
        (4, 4, 0xffff_ffff),
        (8, 4, 0),
        (0xc, 4, own as u64),
        (0x10, 8, 0),
        (0x18, 4, 0),
        (0x20, 8, 0),
        (0x28, 8, 0),
        (0x30, 4, 0xffff_ffff),
        (0x34, 8, 0),
        (0x3c, 8, 0),
        (0x44, 8, 1),
        (0x4c, 2, 0xffff),
    ];
    for (at, n, v) in fields {
        match n {
            2 => h.write_u16(empty + at, v as u16),
            4 => h.write_u32(empty + at, v as u32),
            _ => h.write_u64(empty + at, v),
        }
    }
    let p = h.call(0xa8e406, 0x1ff8f80, &[slot, passing + 0xc]);
    let state = h.read_u64(p);
    let object = h.read_u64(slot);
    if object != 0 {
        h.virtual_call(0xa8e418, object, 0x18);
    }
    if state != 0 {
        let cond = passing + 0x28;
        for (at, ret) in [(0x18, 0xa8e456), (0x3c, 0xa8e47a), (0x48, 0xa8e49e)] {
            let handle = h.read_u32(cond + at);
            handle_count(h, handle, false, ret);
        }
        h.write_u32(cond + 4, 0xffff_ffff);
        h.write_u32(cond + 8, 0);
        h.write_u32(cond, 1);
        h.write_u32(cond + 0xc, own);
        h.write_u64(cond + 0x10, 0);
        h.write_u32(cond + 0x18, 0);
        h.write_u64(cond + 0x20, 0);
        h.write_u64(cond + 0x44, 1);
        h.write_u64(cond + 0x3c, 0);
        h.write_u16(cond + 0x4c, 0xffff);
        h.write_u64(cond + 0x28, 0);
        h.write_u32(cond + 0x30, 0xffff_ffff);
        h.write_u64(cond + 0x34, 0);
        for at in [0x18, 0x3c, 0x48] {
            let handle = h.read_u16(cond + at) as u32;
            handle_count(h, handle, true, 0);
        }
        if h.read_u32(cond) != 0xffff_ffff {
            h.write_u32(passing + 0x168, 0);
            h.write_u32(passing + 0x13c, 0);
            h.call(0xa8e53d, 0x1ff3380, &[passing + 0xc]);
        }
    }
    let v = h.read_u32(passing);
    h.write_u32(entry + 0x138, v);
    h.call(0xa8e54f, 0xa8d430, &[empty]);
}

/// `0xa8e930(entry, value, flag)`.
pub fn entry_finish<H: EntryRunHost>(h: &mut H, entry: u64, value: u32, flag: u8) {
    let f = h.read_u32(entry + 0x20);
    h.write_u32(entry + 0x20, if value == RESUME { f | 1 } else { f & !1 });
    if value == 0 {
        let at = entry + 0x138;
        if h.read_u32(at).wrapping_sub(1) <= 0xffff_fffd {
            let other = h.call(0xa8e9e7, 0xa8df40, &[at]);
            if other != 0 {
                h.call(0xa8e9f4, 0xa8d710, &[other]);
            }
        }
    } else if value == RESUME {
        entry_values(h, entry + 0x124);
        return;
    } else {
        // the value and its text: 0x280b70(text, 0x100, 0), 0xac1e10(0xac0060(entry + 8), &value), the text's
        // buffer freed (0x280220) when its flags +4 have both low bits
        let buf = h.local(0x110);
        h.write_u32(buf, value);
        h.call(0xa8e982, 0x280b70, &[buf + 8, 0x100, 0]);
        let o = h.call(0xa8e98b, 0xac0060, &[entry + 8]);
        if o != 0 {
            h.call(0xa8e99d, 0xac1e10, &[o, buf]);
        }
        if h.read_u32(buf + 0xc) & 3 == 3 {
            let p = h.read_u64(buf + 0x10);
            h.call(0xa8e9f4, 0x280220, &[p, 0]);
        }
    }
    if flag != 0 {
        h.call(0xa8ea03, 0xa8f7f0, &[entry + 8, 1]);
    }
    let own = h.local(4);
    let v = h.read_u32(entry);
    h.write_u32(own, v);
    let o = h.call(0xa8ea11, 0xac4fc0, &[]);
    h.call(0xa8ea21, 0xac5000, &[o, own]);
    let mut f = h.read_u32(entry + 0x20);
    if (f >> 1) & 1 != 0 {
        let o = h.call(0xa8ea31, 0x9fb020, &[]);
        h.call(0xa8ea43, 0x9fd6a0, &[o, entry + 0x154, 0]);
        let g = h.read_u32(entry + 0x20) & !2;
        h.write_u32(entry + 0x20, g);
        h.write_u64(entry + 0x154, 0);
        h.write_u64(entry + 0x15c, 0);
        h.write_u32(entry + 0x164, 0);
        f = h.read_u32(entry + 0x20);
    }
    if (f >> 2) & 1 != 0 {
        return;
    }
    h.write_u32(entry + 0x20, f | 4);
    let depth = h.global(WALK_DEPTH);
    if h.read_u32(depth) as i32 > 0 {
        let item = h.local(8);
        h.write_u64(item, entry);
        let list = h.global(PENDING);
        array_push(h, list, item);
    } else {
        entry_free(h, entry);
    }
}

/// `0xa8e870(array, &item)`: `{+0 count, +8 capacity, +0xc growth, +0x10 data}` grown like the pass stack
/// (`0x24bce0`/`0x280320`); the item stored last; its address.
pub fn array_push<H: EntryRunHost>(h: &mut H, array: u64, item: u64) -> u64 {
    let mut count = h.read_u32(array);
    let capacity = h.read_u32(array + 8);
    if count >= capacity && count.wrapping_add(1) > capacity {
        let growth = h.read_u32(array + 0xc);
        let data = h.read_u64(array + 0x10);
        let mut more = count - capacity + 1;
        if growth & 0x7fff_ffff >= more {
            more = growth & 0x7fff_ffff;
        }
        let new = more.wrapping_add(capacity);
        let data = if growth as i32 >= 0 {
            let heap = h.global(PASS_HEAP);
            h.call(0xa8e8d7, 0x24bce0, &[heap, data, capacity.wrapping_mul(8) as u64, new.wrapping_mul(8) as u64])
        } else {
            h.call(0xa8e8ed, 0x280320, &[data, (new as u64) << 3, 1])
        };
        h.write_u64(array + 0x10, data);
        let c = h.read_u32(array + 8);
        h.write_u32(array + 8, c.wrapping_add(more));
        count = h.read_u32(array);
    }
    let n = count.wrapping_add(1);
    h.write_u32(array, n);
    let v = h.read_u64(item);
    let data = h.read_u64(array + 0x10);
    h.write_u64(data + n as u64 * 8 - 8, v);
    let n = h.read_u32(array);
    let data = h.read_u64(array + 0x10);
    data + n as u64 * 8 - 8
}

/// `0xa8e020(entry)`: its state (`0x1ff2c00`), objects `+0x10`/`+0x18` (`0xa3a860`) and `+0x130` (`0x9f98b0`,
/// `0xbf7e40`), lists `+0xf8`, `+0x78`, condition `+0x28` freed; unlinked from the list at `0x2f71510`
/// (`0xa8ff70`), its index `+0` raised in the low 22 bits and linked back by `0xa8d4b0` into the full, walking or
/// idle fields; `0xa8dde0(list, 1)` when its generation is the current one and no walk is in progress.
pub fn entry_free<H: EntryRunHost>(h: &mut H, entry: u64) {
    if entry == 0 {
        return;
    }
    h.call(0xa8e044, 0x1ff2c00, &[entry + 0xc]);
    for (at, ret) in [(0x10, 0xa8e054), (0x18, 0xa8e066)] {
        let o = h.read_u64(entry + at);
        if o != 0 {
            h.call(ret, 0xa3a860, &[o]);
            h.write_u64(entry + at, 0);
        }
    }
    let s = h.read_u64(entry + 0x130);
    if s != 0 {
        h.call(0xa8e07e, 0x9f98b0, &[s]);
        h.call(0xa8e086, 0xbf7e40, &[s]);
        h.write_u64(entry + 0x130, 0);
    }
    h.call(0xa8e099, 0x9f9a50, &[entry + 0xf8]);
    h.call(0xa8e0a2, 0x9fa360, &[entry + 0x78]);
    h.call(0xa8e0ab, 0xa8d430, &[entry + 0x28]);
    let depth = h.global(WALK_DEPTH);
    let walking = h.read_u32(depth) as i32 > 0;
    let list = h.global(FIRST_ENTRY);
    let tail = h.global(LIST_TAIL);
    h.call(0xa8e0d2, 0xa8ff70, &[list, entry, list, tail]);
    let v = h.read_u32(entry);
    let n = ((v.wrapping_add(1) ^ v) & 0x3f_ffff) ^ v;
    h.write_u32(entry, n);
    let full = n & 0x3f_ffff >= 0x3f_ffff;
    let generation = h.global(GENERATION);
    let current = n >> 22 == h.read_u32(generation);
    let fields = if full {
        LIST_FULL
    } else if walking {
        LIST_WALKING
    } else {
        LIST_IDLE
    };
    let a = h.global(fields[0]);
    let b = h.global(fields[1]);
    h.call(0xa8e150, 0xa8d4b0, &[list, entry, a, b]);
    if current && !walking {
        h.call(0xa8e16d, 0xa8dde0, &[list, 1]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const ENTRY: u64 = 0x10_0000;
    const ARG: u64 = 0x11_0000;
    const STATE: u64 = 0x12_0000;
    const OBJECT: u64 = 0x13_0000;
    const STACK: u64 = 0x14_0000;
    const SCRATCH: u64 = 0x15_0000;

    struct Runs {
        r: Recorder,
        markers: Vec<u32>,
        mem: HashMap<u64, u8>,
        locals: u64,
    }

    impl Runs {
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
            let markers = run.calls.iter().filter(|c| c.call.0 == 0).map(|c| c.call.1).collect();
            let mut h = Runs { r: Recorder::new(run), markers, mem: HashMap::new(), locals: 0x1000_0000 };
            // the pass stack: empty, room for 8
            h.put(PASS_CAPACITY as u64, 4, 8);
            h.put(PASS_DATA as u64, 8, STACK);
            // 0xa8e930: +0x20 bit 2 already set unless the entry is freed (0xa8e020) or queued (0xa8e870); a walk in
            // progress queues it, the array full when 0x24bce0 shows
            let freed = h.markers.contains(&0xa8e020);
            let queued = h.markers.contains(&0xa8e870);
            if !freed && !queued {
                h.put(ENTRY + 0x20, 4, 4);
            }
            h.put(WALK_DEPTH as u64, 4, queued as u64);
            if !h.has(0xa8e8d7) {
                h.put(PENDING as u64 + 8, 4, 8);
            }
            // 0xa8e020: the objects when their calls show; the generation differs unless 0xa8dde0 shows
            if h.has(0xa8e054) {
                h.put(ENTRY + 0x10, 8, OBJECT);
            }
            if h.has(0xa8e066) {
                h.put(ENTRY + 0x18, 8, OBJECT);
            }
            if h.has(0xa8e07e) {
                h.put(ENTRY + 0x130, 8, OBJECT);
            }
            h.put(GENERATION as u64, 4, !h.has(0xa8e16d) as u64);
            h
        }

        /// `0xa8e930`'s value: 0x2008006d when 0xa8e6d0 runs, another when the text 0x280b70 shows, else 0.
        fn value(&self) -> u32 {
            if self.markers.contains(&0xa8e6d0) {
                RESUME
            } else if self.has(0xa8e982) {
                1
            } else {
                0
            }
        }
    }

    impl EntryRunHost for Runs {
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
        fn call(&mut self, ret: u32, target: u32, args: &[u64]) -> u64 {
            self.r.call(ret, target);
            match target {
                // the state's value when the run goes on; the local's object when its +0x18 call follows
                0x1ff8f80 => {
                    let object_shows = self.next().is_some_and(|c| c.0 == ret + 0x12);
                    self.put(args[0], 8, object_shows as u64 * OBJECT);
                    let goes_on = if ret == 0xa8e1bb { self.has(0xa8e297) } else { self.has(0xa8e53d) };
                    self.put(STATE, 8, goes_on as u64 * OBJECT);
                    STATE
                }
                // the run's result and its done byte (0xa8f7f0 at 0xa8e564 shows it)
                0x1ff4ab0 => {
                    let done = self.has(0xa8e564);
                    self.put(args[2], 1, done as u64);
                    self.value() as u64
                }
                0x987b60 | 0x978f50 | 0x1ce5d50 => SCRATCH,
                0x24bce0 | 0x280320 => STACK + 0x1000,
                _ => 0,
            }
        }
        fn virtual_call(&mut self, ret: u32, _: u64, _: u32) -> u64 {
            self.r.virtual_call(ret);
            0
        }
    }

    pub(crate) fn check_entry_run(run: &Run) {
        let mut h = Runs::new(run);
        entry_run(&mut h, ENTRY, ARG, 0);
        h.r.check();
    }

    pub(crate) fn check_entry_finish(run: &Run) {
        let mut h = Runs::new(run);
        let value = h.value();
        let flag = h.has(0xa8ea03) as u8;
        entry_finish(&mut h, ENTRY, value, flag);
        h.r.check();
    }

    #[test]
    fn entry_runs_in_the_trace_format() {
        for line in [
            "call 1 0 a8e190 ac06c3 a8e1bb:1ff8f80 a8e1cd:2bd510 a8e297:987b60 a8e290:978f50 a8e289:1ce5d50 \
             a8e2b5:7c7a20 a8e387:1ff4ab0 0:a8e930 a8ea11:ac4fc0 a8ea21:ac5000 0:a8e020 a8e044:1ff2c00 a8e054:a3a860 \
             a8e066:a3a860 a8e099:9f9a50 a8e0a2:9fa360 a8e0ab:a8d430 a8e0d2:a8ff70 a8e150:a8d4b0 a8e5ea:7c7ad0\n",
            "call 1 0 a8e190 ac06c3 a8e1bb:1ff8f80 a8e1cd:2bd510 a8e297:987b60 a8e290:978f50 a8e289:1ce5d50 \
             a8e2b5:7c7a20 a8e387:1ff4ab0 a8e564:a8f7f0 0:a8e930 a8ea03:a8f7f0 a8ea11:ac4fc0 a8ea21:ac5000 0:a8e870 \
             a8e8d7:24bce0 a8e5ea:7c7ad0\n",
            "call 1 0 a8e190 ac06c3 a8e1bb:1ff8f80 a8e1cd:2bd510 a8e297:987b60 a8e290:978f50 a8e289:1ce5d50 \
             a8e2b5:7c7a20 a8e387:1ff4ab0 a8e564:a8f7f0 0:a8e930 a8ea03:a8f7f0 a8ea11:ac4fc0 a8ea21:ac5000 \
             a8e5ea:7c7ad0\n",
        ] {
            check_entry_run(&parse(line, None)[0]);
        }
        for line in [
            "call 1 0 a8e930 a91073 0:a8e6d0 a8e708:987b60 a8e701:978f50 a8e6fa:1ce5d50\n",
            "call 1 0 a8e930 0 a8ea03:a8f7f0 a8ea11:ac4fc0 a8ea21:ac5000 0:a8e020 a8e044:1ff2c00 a8e054:a3a860 \
             a8e066:a3a860 a8e07e:9f98b0 a8e086:bf7e40 a8e099:9f9a50 a8e0a2:9fa360 a8e0ab:a8d430 a8e0d2:a8ff70 \
             a8e150:a8d4b0\n",
        ] {
            check_entry_finish(&parse(line, None)[0]);
        }
    }

    /// `0xa8e020`'s index raise keeps the generation bits: `0x00c0_0005 → 0x00c0_0006`, a full index wraps its low
    /// 22 bits to 0 (`0x003f_ffff → 0`).
    #[test]
    fn entry_index_raise_keeps_the_generation() {
        let mut h = Runs::new(&parse("call 1 0 a8e020 0\n", None)[0]);
        h.put(ENTRY, 4, 0x00c0_0005);
        entry_free(&mut h, ENTRY);
        assert_eq!(h.get(ENTRY, 4), 0x00c0_0006);
        h.put(ENTRY, 4, 0x003f_ffff);
        entry_free(&mut h, ENTRY);
        assert_eq!(h.get(ENTRY, 4), 0);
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
