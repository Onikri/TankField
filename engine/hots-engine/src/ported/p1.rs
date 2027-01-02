use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port};
use core::arch::x86_64::*;
use core::arch::x86_64::cmpxchg16b;
use core::sync::atomic::{AtomicU32, Ordering};
use core::mem::transmute;

/// Scales four lanes to unit length: rsqrtps with one Newton step.
unsafe fn normalize_quat(v: __m128) -> __m128 {
    let c_three: __m128 = transmute(r128(img(0x2649fe0)));
    let c_half: __m128 = transmute(r128(img(0x2649ff0)));
    let squares = _mm_mul_ps(v, v);
    let pairs = _mm_add_ps(_mm_shuffle_ps::<0xb1>(squares, squares), squares);
    let len2 = _mm_add_ps(_mm_shuffle_ps::<0x4e>(pairs, pairs), pairs);
    let estimate = _mm_rsqrt_ps(len2);
    let error = _mm_sub_ps(_mm_mul_ps(_mm_mul_ps(len2, estimate), estimate), c_three);
    _mm_mul_ps(_mm_mul_ps(error, _mm_mul_ps(estimate, c_half)), v)
}

/// Quaternion normalized lerp: `b` is negated when it points away from `a`, then normalized (one Newton step on rsqrtps).
port!(0x2eecb0, quat_nlerp(out: u64, t: f32, a: u64, b: u64) -> u64 {
    let qa: __m128 = transmute(r128(a));
    let qb: __m128 = transmute(r128(b));
    let c_sign: __m128 = transmute(r128(img(0x2649fd0)));
    let product = _mm_mul_ps(qb, qa);
    let pairs = _mm_add_ps(_mm_shuffle_ps::<0xb1>(product, product), product);
    let tv: __m128 = transmute(t.to_bits() as u128);
    let tv = _mm_shuffle_ps::<0>(tv, tv);
    let dot = _mm_add_ps(_mm_shuffle_ps::<0x4e>(pairs, pairs), pairs);
    let near = _mm_xor_ps(_mm_and_ps(dot, c_sign), qb);
    let mixed = _mm_add_ps(_mm_mul_ps(_mm_sub_ps(near, qa), tv), qa);
    w128(out, transmute(normalize_quat(mixed)));
    out
});

/// Whether an address lies inside the main module of the process (read through the PEB).
port!(0x3050b0, in_main_image(address: u64) -> bool {
    let peb: u64;
    core::arch::asm!("mov {}, gs:[0x60]", out(reg) peb);
    let base = r64(peb + 0x10);
    if address < base { return false; }
    let header = base.wrapping_add(i32r(base + 0x3c) as u64);
    address < base.wrapping_add(r32(header + 0x50) as u64)
});

/// The key word behind the engine's encoded value pairs.
unsafe fn pair_key() -> u32 { r32(r64(img(0x3388ae0))) }
/// Entry of the engine's table of 4096 words that encoded values are mixed with.
unsafe fn mix(index: u32) -> u32 { r32(img(0x32c1c90) + (index & 0xfff) as u64 * 4) }
/// The two words of `p` with their even and odd bits exchanged: (even of the first, odd of the second) and the reverse.
unsafe fn interleave(p: u64) -> (u32, u32) {
    let (first, second) = (r32(p), r32(p + 4));
    let swap = (first ^ second) & 0x5555_5555;
    (swap ^ second, swap ^ first)
}

/// Re-encodes a pair of words (variant of 0x317dc0); returns the last table index used.
port!(0x317dc0, recode_pair_a(out: u64, input: u64) -> u64 {
    let (x, y) = interleave(input);
    let low = y.wrapping_sub(mix((!x).wrapping_sub(x >> 12)));
    let key = pair_key() ^ x;
    let index = (low >> 12).wrapping_add(low) & 0xfff;
    w32(out + 4, key.wrapping_sub(mix(index)));
    w32(out, low);
    index as u64
});

/// Re-encodes a pair of words (second variant); returns the last table index used.
port!(0x318bc0, recode_pair_b(out: u64, input: u64) -> u64 {
    let (x, y) = interleave(input);
    let key = !(pair_key() ^ x);
    let low = y.wrapping_sub(mix((x >> 12).wrapping_add(x)));
    let index = (!low).wrapping_sub(low >> 12) & 0xfff;
    w32(out + 4, key.wrapping_add(mix(index)));
    w32(out, low);
    index as u64
});

/// Re-encodes a pair of words (third variant); returns the second word written.
port!(0x31c1a0, recode_pair_c(out: u64, input: u64) -> u64 {
    let (x, y) = interleave(input);
    let low = mix(x.wrapping_sub(x >> 12)) ^ y;
    let key = pair_key() ^ x;
    let high = mix((!low).wrapping_add(low >> 12)).wrapping_add(key);
    w32(out, low);
    w32(out + 4, high);
    high as u64
});

/// With the list at +0x10 holding one entry, hands over to 0x3df3c0 on +0x28; else clears the next slot, counts it
/// and runs 0x634460 on the slot after the old count.
port!(0x3d9e40, f_3d9e40(object: u64, a2: u64) -> u64 {
    let count = r32(object + 0x10);
    if count == 1 { return call!(0x3df3c0, object + 0x28, a2); }
    w64(object + count as u64 * 8 + 0x18, 0);
    let old = r32(object + 0x10);
    w32(object + 0x10, old.wrapping_add(1));
    let slot = object + 0x18 + old as u64 * 8;
    w64(slot, 0);
    call!(0x634460, slot, a2)
});

/// Stores whether the flags of `source` apply to `target` (+0x170), then runs 0x8371d0 on it.
port!(0x73a930, f_73a930(flags: u64, source: u64, target: u64) {
    if target == 0 { return; }
    let mut on = 0u8;
    if source != 0 {
        on = (r8(flags + 1) != 0 && r32(source + 0xf4) != 0) as u8;
        if r8(flags + 2) == 0 && r32(source + 8) == 0 { on = 0; }
    }
    w8(target + 0x170, on);
    let second = on != 0 && r8(flags + 3) != 0;
    call!(0x8371d0, target, second as u8);
});

/// Sets or clears bit 7 of the flags at +0x158 and updates through 0x860dc0.
port!(0x8601a0, set_flag_158_80(object: u64, on: u64) -> u64 {
    let flags = r16(object + 0x158);
    w16(object + 0x158, if on as u8 != 0 { flags | 0x80 } else { flags & !0x80 });
    call!(0x860dc0, object, on)
});

/// Brings bit 5 of the byte at +0x40 in line with whether the linked owner differs from +0x6c; notifies on a change.
port!(0x99afa0, f_99afa0(unit: u64) {
    if r64(unit + 0x210) == 0 { return; }
    let link = if r8(unit + 0x3a) & 2 != 0 { 0x20 } else { 0x18 };
    let own = r32(unit + 0x6c);
    let flags = r8(unit + 0x40);
    let other = r32((r64(unit + link) & !0x1f) + 0x14c);
    let differs = other != own;
    if (flags >> 5) & 1 == differs as u8 { return; }
    w8(unit + 0x40, if differs { flags | 0x20 } else { flags & !0x20 });
    call!(0x9b47e0, unit, differs as u8);
});

/// The body of the leaf 0x99cea0, reached by a tail jump: bit 6 of +0x30 follows whether the counter at +0x58 is positive.
unsafe fn refresh_kind0(unit: u64) -> u64 {
    let old = r64(unit + 0x30);
    w64(unit + 0x30, if i8r(unit + 0x58) <= 0 { old & !0x40 } else { old | 0x40 });
    old & !0x40
}

/// Counts down the byte counter `kind` at +0x58 and refreshes what depends on it.
port!(0x9b6d90, count_down_kind(unit: u64, kind: u32) -> u64 {
    let index = kind.wrapping_add(0xc) as u64;
    let counter = index + unit + 0x4c;
    w8(counter, r8(counter).wrapping_sub(1));
    match kind {
        0 => refresh_kind0(unit),
        1 => call!(0x99cc40, unit),
        _ => index,
    }
});

/// Counts up the byte counter `kind` at +0x58 and refreshes what depends on it.
port!(0x9b8030, count_up_kind(unit: u64, kind: u32) -> u64 {
    let index = kind.wrapping_add(0xc) as u64;
    let counter = index + unit + 0x4c;
    w8(counter, r8(counter).wrapping_add(1));
    match kind {
        0 => refresh_kind0(unit),
        1 => call!(0x99cc40, unit),
        _ => index,
    }
});

/// Adds one to the byte counter at +0x4f when `on`, else takes one off.
port!(0x9b9850, count_4f(object: u64, on: u8) {
    let step = on.wrapping_add(on).wrapping_sub(1);
    w8(object + 0x4f, r8(object + 0x4f).wrapping_add(step));
});

/// A byte property of an object selected by `which`; 0x10 for an unknown selector.
port!(0xa1e4a0, property_byte(object: u64, which: u32) -> u8 {
    let list = match which {
        0 => return r8(r64(object + 0x50) + 0x13c),
        1 => r64(object + 0x50).wrapping_add(0x238),
        2 => r64(object + 0x50).wrapping_add(0x260),
        3 => r64(object + 0x50).wrapping_add(0x288),
        4 => object + 0x120,
        5 => object + 0x58,
        6 => object + 0x80,
        7 => object + if (r8(object + 4) >> 6) & 1 != 0 { 0xf8 } else { 0xa8 },
        8 => object + 0xd0,
        _ => return 0x10,
    };
    call!(u8; 0x63d5c0, list)
});

/// Runs 0xb774a0 with the data of the object at +0x38 (a fixed default when its flag 0x20 at +0x3b is set).
port!(0xa9c210, f_a9c210(object: u64) -> u64 {
    let data = r64(object + 0x38);
    let value = if r8(data + 0x3b) & 0x20 != 0 { img(0x2f3d450) } else { data + 0x294 };
    call!(0xb774a0, object, value)
});

/// Sets or clears bit 17 of a word in an object whose address is stored encoded (the body of 0x98a170, a tail jump).
port!(0xacd3c0, set_encoded_flag_17(on: u8) -> u64 {
    let low = r32(img(0x34f01c0)) ^ r32(img(0x32c4880));
    let high = r32(img(0x32c2130)).wrapping_add(r32(img(0x34f01c4)).wrapping_add(0x6d6afafc));
    let object = (high as u64) << 32 | low as u64;
    let old = r32(object + 4);
    let cleared = old & !(1 << 17);
    w32(object + 4, if on != 0 { old | 1 << 17 } else { cleared });
    cleared as u64
});

/// Merges `from` into `into`: the first three words add up, the next three take the larger, the low flag bits unite.
port!(0xb2fa70, merge_stats(into: u64, from: u64) {
    w32(into, r32(into).wrapping_add(r32(from)));
    w32(into + 4, r32(into + 4).wrapping_add(r32(from + 4)));
    w32(into + 8, r32(into + 8).wrapping_add(r32(from + 8)));
    for offset in [0xc, 0x10, 0x14] {
        let (mine, theirs) = (i32r(into + offset), i32r(from + offset));
        i32w(into + offset, mine.max(theirs));
    }
    for bit in [1u8, 2, 4] {
        let flags = r8(into + 0x18);
        let on = flags & bit != 0 || r8(from + 0x18) & bit != 0;
        w8(into + 0x18, if on { flags | bit } else { flags & !bit });
    }
});

/// Zeroes a block of 0x400 bytes and returns it.
port!(0xc12890, zero_400(block: u64) -> u64 {
    for k in 0..0x80 { w64(block + k * 8, 0); }
    block
});

/// Advances a unit's timed entry: records a new one in the list at +0x1a8 when the tick in `now` moved past +0x70.
port!(0x997f50, f_997f50(unit: u64, kind: u32, now: u64, duration: u64) -> u64 {
    let tick = r32(now);
    let elapsed = tick.wrapping_sub(r32(unit + 0x70));
    let mut result;
    if elapsed == 0 {
        result = call!(0x99afa0, unit);
    } else {
        let extra = r64(unit + 0x1c8);
        if r32(duration) == 0 && (extra == 0 || r8(extra + 0x50) & 1 == 0) {
            result = call!(0x99abb0, unit, tick, now, duration);
            w8(unit + 0x39, r8(unit + 0x39) | 0x10);
        } else {
            let node = call!(0x1f1eb20, img(0x34f04d0), 1u32);
            w64(node + 0x20, 0);
            w64(node + 8, 0);
            w64(node, 0);
            w64(node + 0x10, 0);
            w64(node + 0x18, 0);
            let length = i32r(duration).max(1);
            w32(node + 0x10, kind);
            w32(node + 0x14, elapsed);
            i32w(node + 0x1c, length);
            i32w(node + 0x20, length);
            let head = unit + 0x1a8;
            w64(node + 8, r64(head + 8));
            w64(node, head);
            w64(head + 8, node);
            result = r64(node + 8);
            w64(result, node);
        }
    }
    if r32(duration) == 0 { result = call!(0x9b4a10, unit); }
    result
});

/// Atomically replaces the (head, generation) pair at `list` if it still is `old`; returns what was there.
unsafe fn swap_head(list: u64, old: u128, head: u64) -> u128 {
    let tag = (old >> 64) as u64;
    let new = head as u128 | (tag.wrapping_add(1) as u128) << 64;
    cmpxchg16b(list as *mut u128, old, new, Ordering::SeqCst, Ordering::SeqCst)
}

/// Pops an item of a lock-free pool, growing the pool by one block under its lock when it is empty.
port!(0x2d0790, pool_take(pool: u64) -> u64 {
    loop {
        let mut head = r128(pool);
        while head as u64 != 0 {
            let item = head as u64;
            let seen = swap_head(pool, head, r64(item));
            if seen == head {
                w64(item, 0);
                if r8(pool + 0x60) & 2 != 0 { call!(0x1a28750, item, 0u8, r64(pool + 0x50)); }
                return item;
            }
            head = seen;
        }
        let count = r64(pool + 0x48);
        call!(0x19d4fa0, pool + 0x20);
        if r64(pool) == 0 {
            let align = r64(pool + 0x58);
            let step = r64(pool + 0x50).wrapping_sub(1).wrapping_add(align) & !align.wrapping_sub(1);
            let body = step.wrapping_mul(count).wrapping_add(8);
            let size = align.wrapping_add(body);
            let block = call!(0x136f140, size);
            if block != 0 {
                if r8(pool + 0x60) & 1 != 0 { call!(0x1a28750, block, 0u8, r64(pool + 0x58).wrapping_add(body)); }
                let mut head = r128(pool + 0x10);
                loop {
                    w64(block, head as u64);
                    let seen = swap_head(pool + 0x10, head, block);
                    if seen == head { break; }
                    head = seen;
                }
                let align = r64(pool + 0x58);
                let mut item = block.wrapping_add(7).wrapping_add(align) & align.wrapping_neg();
                for _ in 0..count {
                    let mut head = r128(pool);
                    loop {
                        w64(item, head as u64);
                        let seen = swap_head(pool, head, item);
                        if seen == head { break; }
                        head = seen;
                    }
                    item = item.wrapping_add(step);
                }
            }
        }
        call!(0x19d4fe0, pool + 0x20);
    }
});

/// Releases the arrays of `count` records of 0x18 bytes (count at +0, pointer at +0x10): each element, then the array.
port!(0x76aa60, release_arrays(records: u64, count: u32, a3: u64) {
    let mut slot = records + 0x10;
    for _ in 0..count {
        let n = r32(slot - 0x10);
        if n != 0 {
            let mut element = r64(slot) + 8;
            for _ in 0..n {
                call!(0x694270, element, 1u8, 1u8, 0u64, 0u64);
                call!(0x646ea0, element);
                element += 0x90;
            }
        }
        let array = r64(slot);
        if array != 0 {
            call!(0x280220, array, 0u64);
            w64(slot, 0);
        }
        slot += 0x18;
    }
});

/// Moves `count` elements of 0x30 bytes from `from` to `into`; the part at +0x10 goes through 0x9b2d80 / 0x9b2ea0.
port!(0xc14a20, move_elements_30(into: u64, from: u64, count: u32) {
    let mut dst = into;
    let mut src = from;
    for _ in 0..count {
        w32(dst, r32(src));
        w16(dst + 4, r16(src + 4));
        w64(dst + 8, r64(src + 8));
        call!(0x9b2d80, dst + 0x10, src + 0x10, 1u8);
        for offset in [0x18, 0x1c, 0x20, 0x24, 0x28] { w32(dst + offset, r32(src + offset)); }
        call!(0x9b2ea0, src + 0x10);
        dst += 0x30;
        src += 0x30;
    }
});

/// Frees a tree (children at +8 and +0x10), leaving out nodes that lie in the 0x28 bytes kept inside the owner.
port!(0x9ba3a0, free_tree(owner: u64, node: u64) {
    let mut node = node;
    while node != 0 {
        call!(0x9ba3a0, owner, r64(node + 8));
        let inside = r64(owner);
        let next = r64(node + 0x10);
        if inside == 0 || node < inside || node >= inside.wrapping_add(0x28) { call!(0x280520, node); }
        node = next;
    }
});

/// Adds to the reference count (in units of 0x100) of the object a tagged handle points at; returns the count before.
unsafe fn add_refs(handle: u64, delta: u32) -> u32 {
    (*(((handle & !0x1f) + 0x78) as *const AtomicU32)).fetch_add(delta, Ordering::SeqCst)
}
/// Drops one reference of a tagged handle; destroys the object with the last one.
unsafe fn release(handle: u64) {
    if handle >= 0x20 && add_refs(handle, 0x100u32.wrapping_neg()) == 0x100 { call!(0x16046d0, handle & !0x1f); }
}

/// For the first entries of `list` (as many as the owner allows) that 0xc1bef0 does not know yet, builds and submits
/// a request through 0xc1f920 / 0xc200e0.
port!(0xc16c20, request_missing(owner: u64, list: u64, a3: u64) -> u64 {
    let f = Frame::exact(0xb8);
    let (lookup, request, slot) = (f.at(-0x88), f.at(-0x78), f.at(8));
    let handle = r64(owner + 0x70);
    if handle >= 0x20 { add_refs(handle, 0x100); }
    let kind = r64(r64((handle & !0x1f) + 0x70) + (handle & 0x1f) * 8);
    if r32(kind + 0x1b30) != 0 {
        let mut item = r64(list + 0x10);
        let end = item + r32(list) as u64 * 8;
        let mut made = 0i32;
        while item != end {
            if call!(u32; 0xc1bef0, owner, r64(item), 1u8) == 0 {
                let entry = r64(item);
                w64(slot, 0x10);
                call!(0x201d800, owner + 0x70, lookup);
                call!(0x201d930, slot, lookup, entry + 0x4c, 0u8);
                let found = if call!(u8; 0x201d7c0, slot, 3u32) != 0 {
                    r64(slot)
                } else {
                    release(r64(slot));
                    w64(slot, 0x10);
                    0x10
                };
                if found & !0x1f != 0 {
                    let source = r64(r64((found & !0x1f) + 0x70) + (found & 0x1f) * 8) + 0x15d8;
                    call!(0xc1f920, request, owner, r64(item), source, a3);
                    call!(0xc200e0, request);
                    let held = r64(slot);
                    made = made.wrapping_add(1);
                    if made >= i32r(kind + 0x1b30) {
                        release(held);
                        break;
                    }
                    if held & !0x1f != 0 { release(held); }
                }
            }
            item += 8;
        }
    }
    if handle < 0x20 { return handle; }
    let before = add_refs(handle, 0x100u32.wrapping_neg());
    if before != 0x100 { return before.wrapping_sub(0x100) as u64; }
    call!(0x16046d0, handle & !0x1f)
});

/// The unit record named by a 16-bit id: a page of 16 records of 0x2f0 bytes whose address is stored encoded.
unsafe fn record_2f0(id: u16) -> u64 {
    if id == 0xffff { return 0; }
    let entry = img(0x34f02c0) + (id >> 4) as u64 * 8;
    let low = r32(entry + 8) ^ r32(img(0x32c38b4));
    let high = r32(entry + 0xc).wrapping_add(r32(img(0x32c55d0)));
    ((id & 0xf) as u64 * 0x2f0).wrapping_add((high as u64) << 32 | low as u64)
}

/// Gives the player slot at +0x22 the state `state` (only once), then applies what that state asks for.
port!(0x9e10e0, set_slot_state(slot: u64, state: u32, a3: u64, a4: u64) -> u64 {
    let player = r8(slot + 0x22);
    let fresh = state != 0 && r8(slot + 0x1e) == 0;
    if fresh {
        call!(0xa103a0, player);
        call!(0x133d860, player);
        w8(slot + 0x1e, state as u8);
        let value = call!(0x980420);
        w32(slot + 0x30, value as u32);
        call!(0x81a420, player);
    }
    if r8(slot + 0x1e) == 2 {
        for other in 0u8..0x10 {
            call!(0x9a6bc0, player, 0u32, other, 1u8);
            if other != player { call!(0x9a6bc0, player, 1u32, other, 0u8); }
            for kind in 2u32..6 { call!(0x9a6bc0, player, kind, other, 0u8); }
            if other != player {
                for kind in 1u32..6 { call!(0x9a6bc0, other, kind, player, 0u8); }
            }
        }
        let mut record = record_2f0(r16(img(0x2f3d470)));
        let mut key = r32(img(0x32c55d0));
        while record != 0 {
            if r8(record + 0x44) == player {
                call!(0xb8b790, record, 1u64, (key & !0xff) as u64 | 1);
                key = r32(img(0x32c55d0));
            }
            record = record_2f0(r16(record + 0x14));
        }
    }
    let first = r8(slot) & 1;
    let mut now = r8(slot + 0x1e);
    if now == 0 { return 0; }
    if r8(slot + 0x1d) == 2 {
        w32(slot, r32(slot) & !1);
        now = r8(slot + 0x1e);
    }
    if now == 0 { return 0; }
    if first != 0 && fresh {
        call!(0xb9e730, player, now as i8 as i32);
        now = r8(slot + 0x1e);
    }
    call!(0x6c8d70, player, now as i8 as i32, a3, fresh as u8)
});

/// The node an intrusive list head at `head` points at (0 when there is no head block).
unsafe fn list_first(head: u64) -> u64 {
    let block = r64(head);
    if block == 0 { 0 } else { r64(block) & !1 }
}

/// Takes the node `current` out of the list (`previous` is the node before it, 0 for the first one); returns where
/// the walk goes on: `previous`, or all ones to start again at the head.
unsafe fn unlink(head: u64, previous: u64, current: u64) -> u64 {
    if previous != 0 {
        if r8(current) & 1 != 0 { w64(head, previous); }
        w64(previous, r64(current));
        w64(current, 0);
        return previous;
    }
    let block = r64(head);
    if block != 0 {
        let first = r64(block) & !1;
        if first != 0 {
            if r8(first) & 1 != 0 { w64(head, 0); } else { w64(block, r64(first) | 1); }
            w64(first, 0);
        }
    }
    u64::MAX
}

/// Appends a node to the circular queue of objects to destroy when the outermost release scope ends.
unsafe fn queue_release(link: u64) {
    let queue = r64(img(0x37616f8));
    if queue != 0 {
        w64(link, r64(queue) & !1);
        w64(r64(img(0x37616f8)), link | 1);
    } else {
        w64(img(0x37616f8), link);
        w64(link, link | 1);
    }
}

/// The level of the entry in front of the list at +0x130 (or of the linked type when the list is empty).
unsafe fn front_level(object: u64, front: u64) -> u32 {
    if i8r(object + 0x51) > 0 {
        0
    } else if front != 0 {
        callp!(u32; { r64(r64(front) + 0x48) }, front)
    } else {
        let link = if r8(object + 0x3a) & 4 != 0 { 0x20 } else { 0x18 };
        r32((r64(object + link) & !0x1f) + 0xf4)
    }
}

/// Leaves the deferred-release scope: the last one out destroys everything queued at 0x37616f8.
unsafe fn leave_release_scope() {
    let depth = r32(img(0x37616f0)).wrapping_sub(1);
    w32(img(0x37616f0), depth);
    if depth != 0 { return; }
    let queue = r64(img(0x37616f8));
    if queue != 0 {
        let mut node = r64(queue) & !1;
        while node != 0 {
            let next = if r8(node) & 1 != 0 { 0 } else { r64(node) };
            w64(node, 0);
            let object = node.wrapping_sub(8);
            if object != 0 { callp!({ r64(r64(object) + 0x10) }, object, 1u32); }
            node = next;
        }
    }
    w64(img(0x37616f8), 0);
}

/// Drops the finished entries of a unit's list at +0x130, refills an empty list and reacts when the front level rose.
port!(0xb8c760, f_b8c760(object: u64, a2: u64) {
    let f = Frame::exact(0x98);
    w32(img(0x37616f0), r32(img(0x37616f0)).wrapping_add(1));
    let head = object + 0x130;
    let node = list_first(head);
    let front = if node != 0 { node - 8 } else { 0 };
    let level = front_level(object, front);
    if front != 0 {
        if r8(object + 0x3d) & 4 != 0 {
            call!(0xb8b790, object, (a2 & !0xff) | 1, 0u64);
        } else if callp!(u8; { r64(r64(front) + 0xb0) }, front) != 0 {
            call!(0xb8b280, object, 1u8);
        } else {
            call!(0xb8d890, object);
        }
        let mut previous = list_first(head);
        if previous != 0 && r8(previous) & 1 == 0 {
            let mut current = r64(previous);
            while current != 0 {
                let entry = current - 8;
                if callp!(u8; { r64(r64(entry) + 0xb0) }, entry) != 0 {
                    current = unlink(head, previous, current);
                    call!(0xb18580, entry);
                    queue_release(entry + 8);
                }
                if current == u64::MAX {
                    current = list_first(head);
                } else {
                    if r8(current) & 1 != 0 { break; }
                    previous = current;
                    current = r64(current);
                }
            }
        }
        if r64(head) == 0 { call!(0x9b6430, object); }
    }
    let mut react = true;
    if r64(head) == 0 {
        let link = if r8(object + 0x39) & 0x20 != 0 { 0x20 } else { 0x18 };
        let index = (r8(object + link) & 0x1f) as u64;
        let ability = r64(r64((r64(object + link) & !0x1f) + 0x70) + index * 8) + 0x148;
        if r64(ability) != 0 && call!(u8; 0x5f11d0, ability) == 0 {
            let kind = call!(u32; 0x5e5400, ability);
            let data = call!(0xa51930, kind);
            if data != 0 {
                let variant = call!(u8; 0x98f410, ability);
                if call!(u8; 0xa26ec0, data, variant) == 1 && (call!(u32; 0x5e5400, ability) != 0x11 || variant != 0) {
                    let buffer = f.at(-0x78);
                    call!(0x202a770, buffer, ability, variant, r8(object + 0x44));
                    call!(0xa547d0, object, buffer);
                    release(r64(f.at(-0x60)));
                }
            }
        }
        react = r64(head) == 0;
    }
    if react && front != 0 {
        let counts = r64(object + 0x140) & !3;
        if counts != 0 {
            let mut sum = 0u32;
            for k in 0..8 { sum = sum.wrapping_add(call!(u32; 0x30efc0, r8(counts + 0x40 + k) as u32)); }
            if sum != 0 {
                let node = list_first(head);
                let now = if node != 0 { node - 8 } else { 0 };
                let new_level = front_level(object, now) as i32;
                if (now == 0 && new_level > 1) || (now == front && new_level > level as i32) {
                    let change = call!(0xb8a430, object, now);
                    if change != 0 { call!(0xb8a5f0, object, change); }
                }
            }
        }
    }
    leave_release_scope();
});

/// Looks up the object for `key` in the owner's table at +0x70 through the handle at `slot`; 0x10 when there is none.
unsafe fn look_up(table: u64, scratch: u64, slot: u64, key: u64) -> u64 {
    call!(0x201d800, table, scratch);
    call!(0x201d930, slot, scratch, key, 0u8);
    if call!(u8; 0x201d7c0, slot, 3u32) != 0 { return r64(slot); }
    release(r64(slot));
    w64(slot, 0x10);
    0x10
}

/// Announces the change of the 17 ids at +0x4a against those at +0xd0 (with the change of the count at +0xf4),
/// and remembers in bit 6 of +0x78 whether the count is shown.
port!(0xc13f80, sync_shown_ids(object: u64, shown: u8, a3: u64) -> u8 {
    let f = Frame::exact(0x1b8);
    let count = if shown != 0 { r16(object + 0xf4) as u32 } else { 0 };
    let mut flag = (r8(object + 0x78) >> 6) as u32;
    if count == 0 { flag = (flag as u8 ^ 0xff) as u32; }
    let flag = flag & 1;
    if flag == 0 && count != 0 {
        let event = f.at(-0x108);
        call!(0x9b2d70, event, 0u64, 1u8);
        call!(0xa9ba20, object, img(0x3762690), event);
        call!(0x9b2ea0, event);
        w32(f.at(8), 0);
        call!(0x201d800, object + 0x70, f.at(-0xf8));
        let data = r64(object + 0x38);
        w32(f.at(0x18), 0);
        w32(f.at(0x20), r32(data + 0x10));
        w64(f.at(-0x198), f.at(8));
        call!(0xadcf80, f.at(0x20), f.at(0x18), 5u64, f.at(-0xf8), f.at(8));
        w32(f.at(-0x148), 0);
        call!(0x201d800, object + 0x70, f.at(-0xf0));
        w32(f.at(-0x144), r32(r64(object + 0x38) + 0x10));
        call!(0xadd000, f.at(-0x144), 5u8, f.at(-0xf0), f.at(-0x148));
        call!(0x95a070, object, 1u8);
    }
    let (changed, slot) = (f.at(0x10), f.at(-0x178));
    // the outgoing stack slots are only written bytewise: the rest of each keeps what was there
    let (fifth, sixth, seventh) = (f.at(-0x198), f.at(-0x190), f.at(-0x188));
    for k in 0..17u64 {
        let (old, new) = (object + 0x4a + k * 2, object + 0xd0 + k * 2);
        if r16(old) == r16(new) { continue; }
        w8(changed, k as u8);
        w64(slot, 0x10);
        let found = look_up(object + 0x70, f.at(-0xe8), slot, changed);
        if found & !0x1f == 0 { continue; }
        let id = if shown != 0 { r16(new) as u32 } else { 0 };
        let entry = r64(r64((found & !0x1f) + 0x70) + (found & 0x1f) * 8);
        let holder = f.at(-0xe0);
        let value = call!(0xc153c0, object, holder, r8(changed));
        w8(seventh, 0);
        w8(sixth, 1);
        w8(fifth, k as u8);
        call!(0xa975c0, object, entry + 0x20, value, id, r64(fifth), r64(sixth), r64(seventh));
        call!(0x9b2ea0, holder);
        let held = r64(slot);
        if held & !0x1f != 0 { release(held); }
    }
    if flag == 0 && count == 0 {
        let event = f.at(-0x100);
        call!(0x9b2d70, event, 0u64, 1u8);
        call!(0xa9ba20, object, img(0x3762668), event);
        call!(0x9b2ea0, event);
        w32(f.at(-0x140), 0);
        call!(0x201d800, object + 0x70, f.at(-0x128));
        let data = r64(object + 0x38);
        w32(f.at(-0x13c), 0);
        w32(f.at(-0x138), r32(data + 0x10));
        call!(0xadcf80, f.at(-0x138), f.at(-0x13c), 6u64, f.at(-0x128), f.at(-0x140));
        w32(f.at(-0x134), 0);
        call!(0x201d800, object + 0x70, f.at(-0x118));
        w32(f.at(-0x130), r32(r64(object + 0x38) + 0x10));
        call!(0xadd000, f.at(-0x130), 6u8, f.at(-0x118), f.at(-0x134));
        call!(0x95a070, object, 0u8);
    }
    let flags = r8(object + 0x78);
    let flags = if count != 0 { flags | 0x40 } else { flags & 0xbf };
    w8(object + 0x78, flags);
    flags
});

/// Removes every entry of the list at +0x130 that refuses to stay (the front one may be only marked), and reacts to a
/// new front entry.
port!(0xb8aff0, f_b8aff0(object: u64, a2: u8, a3: u8) {
    w32(img(0x37616f0), r32(img(0x37616f0)).wrapping_add(1));
    let head = object + 0x130;
    let node = list_first(head);
    let front = if node != 0 { node - 8 } else { 0 };
    let mut previous = 0;
    let mut current = list_first(head);
    while current != 0 {
        let entry = current - 8;
        if callp!(u8; { r64(r64(entry) + 0x80) }, entry, a2, a3) == 0 {
            let marked = entry == front && r8(entry + 0x20) & 2 == 0
                && (call!(u8; 0xb8c6e0, object) != 0 || callp!(u8; { r64(r64(entry) + 0x60) }, entry) != 0);
            if marked {
                w8(entry + 0x20, r8(entry + 0x20) | 8);
            } else {
                current = unlink(head, previous, current);
                call!(0xb18580, entry);
                queue_release(entry + 8);
            }
        }
        if current == u64::MAX {
            current = list_first(head);
        } else {
            if r8(current) & 1 != 0 { break; }
            previous = current;
            current = r64(current);
        }
    }
    let node = list_first(head);
    if node != 0 && node != 8 && front != node - 8 { call!(0xb8bfb0, object, 1u8); }
    let other = r64(object + 0x138);
    if other != 0 {
        queue_release(other + 8);
        w64(object + 0x138, 0);
    }
    leave_release_scope();
});

/// Decides the flag at +0x1c once: set by bit 2 of +0x18, or by the global switch when the hook does not object.
port!(0x2f8330, decide_flag_1c(object: u64) {
    if r8(object + 0x1c) != 0 { return; }
    let hook = r64(img(0x3365ed8));
    let fallback = r8(img(0x2f30264));
    let objects = if hook != 0 { callp!(u8; hook) } else { 0 };
    let on = (r32(object + 0x18) >> 2) & 1 != 0 || (objects == 0 && fallback != 0);
    w8(object + 0x1c, on as u8);
});

/// Passes a notification to the child at +0xe8 (vtable +0x38), then to the base part 0xa0 bytes below through 0x115ba20.
port!(0x836610, f_836610(object: u64, a2: u64, a3: u64) -> u64 {
    let child = r64(object + 0xe8);
    let mut third = a3;
    if child != 0 {
        callp!({ r64(r64(child) + 0x38) }, child, a2, 1u8);
        third = 0;
    }
    call!(0x115ba20, object - 0xa0, a2, (third & !0xff) | 1)
});

/// Advances through the entries (index at +0x134) until 0x9cc300 takes one; past the end hands over to 0x9cbf90.
port!(0x9cc680, advance_entry(object: u64, a2: u64, a3: u64) -> u64 {
    let count = i32r(object + 0xf8);
    let mut third = a3;
    loop {
        let next = r32(object + 0x134).wrapping_add(1);
        if (next as i32) < 0 || next as i32 >= count { return call!(0x9cbf90, object, next, third); }
        let taken = call!(0x9cc300, object, next, (third & !0xff) as u8 | 1);
        if taken as u8 != 0 { return taken; }
        third = 0;
    }
});

/// Makes a 0x38-byte object holding `value` and hands it to 0x8419d0.
port!(0x943210, f_943210(value: u32) {
    let object = call!(0x136f010, 0x38u64);
    if object != 0 {
        w64(object + 8, 0);
        w32(object + 0x10, 0x30030);
        w32(object + 0x20, 0);
        w16(object + 0x28, 0x1010);
        w64(object, img(0x26a6480));
        w64(object + 0x18, img(0x26a64e8));
        w8(object + 0x2a, 0x10);
        w32(object + 0x2c, 0);
        w32(object + 0x30, value);
    } else {
        w32(0x30, value);
    }
    call!(0x8419d0, object);
});

/// Destroys an object through its first virtual and pushes its memory onto the free list of its pool.
port!(0x2d3660, pool_return(object: u64) {
    let pool = call!(0x2d32e0, object);
    let vtable = r64(object);
    callp!({ r64(vtable) }, object, 0u32);
    let list = pool + 0x200020;
    let mut head = r128(list);
    loop {
        w64(object, head as u64);
        let seen = swap_head(list, head, object);
        if seen == head { break; }
        head = seen;
    }
});

/// Follows a link whose low bits say it has to be resolved (bit 0: end of the list).
unsafe fn resolve_link(link: u64) -> u64 {
    if link & 3 == 0 { return link; }
    if link & 1 != 0 { return 0; }
    call!(0xa69620, link & !3)
}

/// Runs 0x63f3b0 on both parts (+0x90, +0x10) of every node of the list at 0x2f713d0.
port!(0xa696b0, f_a696b0(a1: u64, a2: u64) {
    let mut node = resolve_link(r64(img(0x2f713d0)));
    while node != 0 {
        let id = r32(node + 0x8c);
        call!(0x63f3b0, node + 0x90, 0x10u8, id);
        call!(0x63f3b0, node + 0x10, 0x10u8, id);
        node = resolve_link(r64(node + 8));
    }
});

/// Converts seven fixed-point integers (position, rotation) to floats: the position is stored encoded, the rotation
/// normalized. Returns the encoded third word.
port!(0x2e8cf0, unpack_transform(out: u64, packed: u64) -> u64 {
    let scale = rd::<f32>(img(0x264262c));
    let fixed = |offset: u64| i32r(packed + offset) as f32;
    let bits = encode_position(fixed(0) * scale, fixed(4) * scale, fixed(8) * scale);
    w32(out, bits.0);
    w32(out + 4, bits.1);
    w32(out + 8, bits.2);
    wr::<f32>(out + 0xc, fixed(0xc) * scale);
    wr::<f32>(out + 0x10, fixed(0x10) * scale);
    wr::<f32>(out + 0x14, fixed(0x14) * scale);
    let w = fixed(0x18);
    wr::<f32>(out + 0x18, w * scale);
    let w_squared = w * w * rd::<f32>(img(0x2649f94));
    let (x, y, z) = (rd::<f32>(out + 0xc), rd::<f32>(out + 0x10), rd::<f32>(out + 0x14));
    let inverse = rd::<f32>(img(0x263ffc8)) / (x * x + y * y + z * z + w_squared).sqrt();
    let rotation: __m128 = transmute(r128(out + 0xc));
    w128(out + 0xc, transmute(_mm_mul_ps(_mm_set1_ps(inverse), rotation)));
    bits.2 as u64
});

/// The stored form of a position: x and y with their odd bits exchanged, summed and subtracted; z inverted.
fn encode_position(x: f32, y: f32, z: f32) -> (u32, u32, u32) {
    let (x, y) = (x.to_bits(), y.to_bits());
    let swap = (x ^ y) & 0x5555_5555;
    let (even_x, even_y) = (swap ^ x, swap ^ y);
    let first = even_y.wrapping_add(even_x);
    (first, (!even_y).wrapping_add(first), !z.to_bits())
}

/// Writes through a reader/writer object: in place when its offset at +0x20 is set, else in as many parts as it wants,
/// or through a temporary made by 0x7e4380.
port!(0x7dfec0, f_7dfec0(sink: u64, a2: u64, source: u64, direct: u8, a5: u64) -> u64 {
    let f = Frame::exact(0x68);
    if direct != 0 {
        let offset = r64(sink + 0x20);
        if offset != u64::MAX { return call!(0x7ee880, sink, a2, source.wrapping_add(offset), a5 as u8); }
    }
    if callp!(u8; { r64(r64(sink) + 0x10) }, sink) != 0 {
        let parts = callp!(u32; { r64(r64(sink) + 8) }, sink, source);
        let mut result = parts as u64;
        for k in 0..parts {
            result = callp!({ r64(r64(sink) + 0x38) }, sink, a2, source, k, k, direct, a5 as u8);
        }
        return result;
    }
    let local = f.at(-0x28);
    w64(local, 0);
    call!(0x7e4380, sink, source, local, direct);
    let mut result = call!(0x7ee880, sink, a2, local, a5 as u8);
    let temporary = r64(local);
    if temporary != 0 { result = callp!({ r64(r64(temporary) + 0x18) }, temporary); }
    result
});

/// First use of the static at 0x30087f8.
unsafe fn init_transform_static() {
    let guard = r32(img(0x3008804));
    if guard & 1 == 0 {
        w32(img(0x30087f8), 0);
        w32(img(0x3008804), guard | 1);
        w64(img(0x30087fc), u64::MAX);
    }
}

/// Unpacks seven fixed-point integers: writes the encoded position (12 bytes) to `position` and returns the rotation
/// normalized as a whole.
unsafe fn unpack_parts(packed: u64, position: u64) -> u128 {
    let scale = rd::<f32>(img(0x264262c));
    let fixed = |offset: u64| i32r(packed + offset) as f32;
    let bits = encode_position(fixed(0) * scale, fixed(4) * scale, fixed(8) * scale);
    w32(position, bits.0);
    w32(position + 4, bits.1);
    w32(position + 8, bits.2);
    let (a, b, c, d) = (fixed(0xc), fixed(0x10), fixed(0x14), fixed(0x18));
    let squares = (b * b + a * a + c * c + d * d) * rd::<f32>(img(0x2649f94));
    let inverse = rd::<f32>(img(0x263ffc8)) / squares.sqrt();
    let rotation = _mm_setr_ps(a * scale, b * scale, c * scale, d * scale);
    transmute(_mm_mul_ps(rotation, _mm_set1_ps(inverse)))
}

/// Unpacks a transform into `out`: encoded position, then the rotation at +0xc.
port!(0x7286e0, unpack_transform_to(packed: u64, out: u64) {
    let f = Frame::exact(0x88);
    init_transform_static();
    let position = f.at(-0x58);
    let rotation = unpack_parts(packed, position);
    w128(f.at(-0x4c), rotation);
    call!(0x1a282e0, out, position, 0xcu64);
    w128(out + 0xc, rotation);
});

/// Unpacks a transform and hands it to 0x1abbad0.
port!(0xa3e890, set_packed_transform(object: u64, packed: u64, mode: u8) -> u64 {
    let f = Frame::exact(0xa8);
    init_transform_static();
    let (position, transform) = (f.at(-0x60), f.at(-0x7c));
    let rotation = unpack_parts(packed, position);
    w128(f.at(-0x54), rotation);
    call!(0x1a282e0, transform, position, 0xcu64);
    w128(transform + 0xc, rotation);
    call!(0x1abbad0, object, transform, mode)
});

// The engine's string: +0 length << 2 | flags (2: frozen), +4 capacity << 2 | flags (1: may grow, 2: on the heap),
// +8 the characters themselves or their address.

/// The size a string is (re)allocated with and the allocator class for it.
unsafe fn string_block(capacity_word: u32, need: u32) -> (u64, u64) {
    let kind = if call!(u8; 0x2e6050, capacity_word as u64) != 0 { 3u64 } else { 1 };
    ((need.wrapping_add(0xf) & 0xffff_fff0) as u64, kind)
}
/// Records the usable size of a new heap block; returns the capacity word.
unsafe fn string_recapacity(string: u64) -> u32 {
    let usable = call!(u32; 0x280270, r64(string + 8));
    let word = (r32(string + 4) & 3) | usable.wrapping_mul(4);
    w32(string + 4, word);
    word
}
/// Makes room for `need` bytes keeping the contents; returns the room there is and the capacity word.
unsafe fn string_grow(string: u64, need: u32) -> (u32, u32) {
    let mut word = r32(string + 4);
    if need <= word >> 2 { return (need, word); }
    if word & 1 == 0 { return (word >> 2, word); }
    let mut need = need;
    let (size, kind) = string_block(word, need);
    if r32(string + 4) & 2 != 0 {
        let block = call!(0x280320, r64(string + 8), size, kind);
        if block != 0 { w64(string + 8, block); } else { need = r32(string + 4) >> 2; }
    } else {
        let block = call!(0x2800f0, size, kind);
        if block != 0 {
            call!(0x1a282e0, block, string + 8, (r32(string) >> 2).wrapping_add(1) as u64);
            w32(string + 4, r32(string + 4) | 2);
            w64(string + 8, block);
        } else {
            need = r32(string + 4) >> 2;
        }
    }
    word = string_recapacity(string);
    (need, word)
}
unsafe fn string_chars(string: u64, capacity_word: u32) -> u64 {
    if capacity_word & 2 != 0 { r64(string + 8) } else { string + 8 }
}
/// Sets the new length and tells 0x284250 whether the text was cut short.
unsafe fn string_finish(string: u64, length: u32, cut: bool) -> u64 {
    w32(string, r32(string) & 3);
    w32(string, r32(string) | length.wrapping_mul(4));
    call!(0x284250, string, cut as u8)
}

/// Appends the string `other` (characters at +0, length at +8).
port!(0x2819e0, string_append(string: u64, other: u64) -> u64 {
    let head = r32(string);
    if (head >> 1) & 1 != 0 { return (head >> 1) as u64; }
    let added = r32(other + 8);
    if added == 0 { return 0; }
    let length = head >> 2;
    let total = length.wrapping_add(added);
    let (room, word) = string_grow(string, total.wrapping_add(1).min(0x3fff_fff0));
    let new_length = room.wrapping_sub(1);
    let chars = string_chars(string, word);
    if new_length != length {
        call!(0x1a282e0, chars + length as u64, r64(other), new_length.wrapping_sub(length) as u64);
        w8(chars + new_length as u64, 0);
    }
    string_finish(string, new_length, new_length < total)
});

/// Appends `count` copies of the byte `fill`.
port!(0x281b50, string_append_fill(string: u64, fill: u8, count: i32) -> u64 {
    let head = r32(string);
    if (head >> 1) & 1 != 0 || count <= 0 { return (head >> 1) as u64; }
    let length = head >> 2;
    let total = length.wrapping_add(count as u32);
    let (room, word) = string_grow(string, total.wrapping_add(1).min(0x3fff_fff0));
    let new_length = room.wrapping_sub(1);
    let chars = string_chars(string, word);
    if new_length != length {
        call!(0x1a28750, chars + length as u64, fill, new_length.wrapping_sub(length) as u64);
        w8(chars + new_length as u64, 0);
    }
    string_finish(string, new_length, new_length < total)
});

/// Replaces the contents with the string `other` (the old characters are not kept when it has to grow).
port!(0x282620, string_assign(string: u64, other: u64) -> u64 {
    let added = r32(other + 8);
    let mut need = added.wrapping_add(1).min(0x3fff_fff0);
    let mut word = r32(string + 4);
    if need > word >> 2 {
        if word & 1 == 0 {
            need = word >> 2;
        } else {
            let (size, kind) = string_block(word, need);
            if r32(string + 4) & 2 != 0 {
                let block = call!(0x280110, r64(string + 8), size, kind as u8);
                if block != 0 {
                    w64(string + 8, block);
                } else {
                    call!(0x280220, r64(string + 8), 0u64);
                    w32(string + 4, r32(string + 4) & 3);
                    w32(string, r32(string) & 3);
                    let block = call!(0x2800f0, size, kind);
                    w64(string + 8, block);
                    if block != 0 { w8(block, 0); } else { need = r32(string + 4) >> 2; }
                }
            } else {
                let block = call!(0x2800f0, size, kind);
                if block != 0 {
                    w8(block, 0);
                    w32(string, r32(string) & 3);
                    w32(string + 4, r32(string + 4) | 2);
                    w64(string + 8, block);
                } else {
                    need = r32(string + 4) >> 2;
                }
            }
            word = string_recapacity(string);
        }
    }
    let new_length = need.wrapping_sub(1);
    let chars = string_chars(string, word);
    if new_length != 0 { call!(0x1a282e0, chars, r64(other), new_length as u64); }
    w8(chars + new_length as u64, 0);
    string_finish(string, new_length, new_length < added)
});

/// A data block reads one of its values: from the reader if it offers it, else from the field descriptor `field`
/// (a mapped name at +0x128, a getter at +0xd8, or a plain offset at +0x20 into `source`), then reports the change.
unsafe fn read_value(object: u64, a2: u64, source: u64, field: u64, index: u64, byte: bool) -> u8 {
    let f = Frame::exact(0x38);
    let (local, value) = (f.at(-0x18), f.at(0x20));
    if callp!(u8; { r64(r64(field) + 0x20) }, field) == 0 {
        call!(0x146ea40, object, a2);
        return 0;
    }
    let store = |v: u64| if byte { w8(object + 0x18, v as u8) } else { w32(object + 0x18, v as u32) };
    let mut given = false;
    if callp!(u8; { r64(r64(field) + 0x10) }, field) != 0 {
        let chosen = r32(index);
        if chosen != u32::MAX {
            w32(value, chosen);
            let mut names = field + 0x128;
            w64(local, source);
            if r8(names) & 1 != 0 { names = r64(names) & !1; }
            store(callp!({ r64(r64(names) + 8) }, names, local, value));
            given = true;
        }
    }
    if !given {
        let mut getter = field + 0xd8;
        let tagged = r8(getter) & 1 != 0;
        let present = if tagged { r64(getter) & !1 } else { getter };
        if present != 0 {
            w64(value, source);
            if tagged { getter = r64(getter) & !1; }
            store(callp!({ r64(r64(getter) + 8) }, getter, value));
        } else {
            let offset = r64(field + 0x20);
            if offset != u64::MAX {
                let at = offset.wrapping_add(source);
                store(if byte { r8(at) as u64 } else { r32(at) as u64 });
            }
        }
    }
    callp!({ r64(r64(object) + 0x180) }, object, 1u8);
    1
}

/// Reads a 32-bit value of a data block.
port!(0x7eea70, read_value_32a(object: u64, a2: u64, source: u64, field: u64, index: u64) -> u8 {
    read_value(object, a2, source, field, index, false)
});
/// Reads a 32-bit value of a data block (same body as 0x7eea70).
port!(0x92cc30, read_value_32b(object: u64, a2: u64, source: u64, field: u64, index: u64) -> u8 {
    read_value(object, a2, source, field, index, false)
});
/// Reads a byte value of a data block.
port!(0x66e850, read_value_8a(object: u64, a2: u64, source: u64, field: u64, index: u64) -> u8 {
    read_value(object, a2, source, field, index, true)
});
/// Reads a byte value of a data block (same body as 0x66e850).
port!(0x7ee970, read_value_8b(object: u64, a2: u64, source: u64, field: u64, index: u64) -> u8 {
    read_value(object, a2, source, field, index, true)
});

/// Whether kind 0x1a is usable right now (the test of 0x8c4ba0).
unsafe fn kind_1a_usable() -> bool {
    let value = call!(u8; 0x657ee0);
    call!(u8; 0xa07030, value, 0x1au32) != 0 && call!(u8; 0x657970) == 0
}

/// A message handler of the object 0x10 bytes below: reports through vtable +0x40 whether kind 0x1a is usable.
port!(0x8c4ba0, f_8c4ba0(part: u64, message: u64, code: u64) -> u64 {
    let code32 = code as u32;
    if code32 == 0 {
        if r32(message + 0x20) != 0x1a { return 1; }
        if r8(message + 0x18) != call!(u8; 0x657ee0) { return 1; }
    } else if !(1..=3).contains(&code32) {
        return call!(0x14411c0, part, message, code);
    }
    let owner = part - 0x10;
    let usable = kind_1a_usable();
    callp!({ r64(r64(owner) + 0x40) }, owner, usable as u8);
    0
});

/// Moves the object to entry `id` of the table at 0x4020980 (keeping the entries' use counts) and refreshes it.
port!(0xade500, set_entry_id(object: u64, id: u32, mode: u8) {
    if r32(object + 0x30) != 0 {
        let old = r32(object + 0x28);
        if old != 0 {
            let (first, second) = (r32(img(0x36e00f8)), r32(img(0x36e00fc)));
            let y = !second.wrapping_sub(mix(first.wrapping_sub(first >> 12)));
            let x = first.wrapping_sub(mix((y >> 12) ^ y));
            let swap = (y ^ x) & 0x5555_5555;
            let owner = ((swap ^ y) as u64) << 32 | (swap ^ x) as u64;
            call!(0xb4afd0, owner, old);
        }
    }
    let uses = r64(img(0x4020980)) + (id as u16 as u64) * 16 + 4;
    w16(uses, r16(uses).wrapping_add(1));
    let old = r32(object + 0x28);
    let uses = r64(img(0x4020980)) + (old as u16 as u64) * 16 + 4;
    let left = r16(uses).wrapping_add(0xffff);
    w16(uses, left);
    if left == 0 { call!(0x1ff71f0, old as u16); }
    w32(object + 0x28, id);
    w32(object + 0x30, mode as u32);
    call!(0xadcb20, object, 1u8);
});

/// Copies the string at +0x88 of the object a tagged handle names into `slot` (left 0x10, "nothing", for a null one).
unsafe fn copy_name(handle: u64, slot: u64, empty: u64) -> u64 {
    w64(slot, 0x10);
    if handle & !0x1f != 0 {
        w8(empty, 0x10);
        let object = r64(r64((handle & !0x1f) + 0x70) + (handle & 0x1f) * 8);
        call!(0x201c530, slot, object + 0x88, empty, 0u8);
    }
    r64(slot)
}
/// Whether the object of a handle is missing or has nothing at +0x9c.
unsafe fn is_blank(handle: u64) -> bool {
    let object = handle & !0x1f;
    object == 0 || r32(object + 0x9c) == 0
}

/// Writes the flag word of 0xa47ba0 to `out` with bits 4-5 set when both names are blank.
port!(0xa47a50, f_a47a50(out: u64, first: u64, second: u64, a4: u64) -> u64 {
    let f = Frame::exact(0x48);
    call!(0xa47ba0, f.at(0x20), second, second, a4);
    let (slot_a, slot_b) = (f.at(-0x28), f.at(-0x20));
    let a = copy_name(r64(first), slot_a, f.at(0x10));
    let b = copy_name(r64(second), slot_b, f.at(0x18));
    let both_blank = is_blank(r64(slot_a)) && is_blank(b);
    let mut flags = r16(f.at(0x20)) & 0xffcf;
    w16(f.at(0x20), flags);
    if both_blank { flags |= 0x30; }
    w16(out, flags);
    release(b);
    release(r64(slot_a));
    out
});

/// Handles the two messages of this object (0: finish, 0x2008006d: restart at +0x124) and queues it for an update once.
port!(0xa8e930, f_a8e930(object: u64, message: u32, more: u8) -> u64 {
    let f = Frame::exact(0x138);
    let flags = r32(object + 0x20);
    w32(object + 0x20, if message == 0x2008006d { flags | 1 } else { flags & !1 });
    if message == 0x2008006d {
        return call!(0xa8e6d0, object + 0x124);
    }
    if message != 0 {
        let (event, text) = (f.at(-0x118), f.at(-0x110));
        w32(event, message);
        call!(0x280b70, text, 0x100u64, 0u32);
        let target = call!(0xac0060, object + 8);
        if target != 0 { call!(0xac1e10, target, event); }
        if r32(f.at(-0x10c)) & 3 == 3 { call!(0x280220, r64(f.at(-0x108)), 0u64); }
    } else {
        let holder = object + 0x138;
        if r32(holder).wrapping_sub(1) <= 0xffff_fffd {
            let found = call!(0xa8df40, holder);
            if found != 0 { call!(0xa8d710, found); }
        }
    }
    if more != 0 { call!(0xa8f7f0, object + 8, 1u8); }
    w32(f.at(0x10), r32(object));
    let registry = call!(0xac4fc0);
    call!(0xac5000, registry, f.at(0x10));
    let mut flags = r32(object + 0x20);
    if (flags >> 1) & 1 != 0 {
        let owner = call!(0x9fb020);
        call!(0x9fd6a0, owner, object + 0x154, 0u8);
        w32(object + 0x20, r32(object + 0x20) & !2);
        w64(object + 0x154, 0);
        w64(object + 0x15c, 0);
        w32(object + 0x164, 0);
        flags = r32(object + 0x20);
    }
    if (flags >> 2) & 1 != 0 { return (flags >> 2) as u64; }
    w64(f.at(8), object);
    w32(object + 0x20, flags | 4);
    if i32r(img(0x364f510)) <= 0 {
        call!(0xa8e020, object)
    } else {
        call!(0xa8e870, img(0x364f1f8), f.at(8))
    }
});

/// Like the value readers above, but the named getter writes into its own out slot.
port!(0x8579a0, read_value_32c(object: u64, a2: u64, source: u64, field: u64, index: u64) -> u8 {
    let f = Frame::exact(0x38);
    let (out, local, value) = (f.at(-0x18), f.at(-0x10), f.at(0x20));
    if callp!(u8; { r64(r64(field) + 0x20) }, field) == 0 {
        call!(0x146ea40, object, a2);
        return 0;
    }
    let mut given = false;
    if callp!(u8; { r64(r64(field) + 0x10) }, field) != 0 {
        let chosen = r32(index);
        if chosen != u32::MAX {
            w32(value, chosen);
            let mut names = field + 0x128;
            w64(local, source);
            if r8(names) & 1 != 0 { names = r64(names) & !1; }
            callp!({ r64(r64(names) + 8) }, names, out, local, value);
            w32(object + 0x18, r32(out));
            given = true;
        }
    }
    if !given {
        let mut getter = field + 0xd8;
        let tagged = r8(getter) & 1 != 0;
        let present = if tagged { r64(getter) & !1 } else { getter };
        if present != 0 {
            w64(local, source);
            if tagged { getter = r64(getter) & !1; }
            callp!({ r64(r64(getter) + 8) }, getter, value, local);
            w32(object + 0x18, r32(value));
        } else {
            let offset = r64(field + 0x20);
            if offset != u64::MAX { w32(object + 0x18, r32(offset.wrapping_add(source))); }
        }
    }
    callp!({ r64(r64(object) + 0x180) }, object, 1u8);
    1
});

/// The entry with `key` of a typed list (records of 0x18 bytes, count at +0x20, array at +0x30); an empty record when
/// the list is not of kind `want` (which is reported) or has no such key.
unsafe fn find_entry(list: u64, key: u8, want: u32, empty: u64, type_name: u64, name_length: u64) -> u64 {
    let f = Frame::exact(0x98);
    let kind = i32r(list + 0x18) as i64;
    if (kind.wrapping_sub(1) as u32) <= 0x51 && r32(img(0x26405c0).wrapping_add((kind as u64).wrapping_mul(4))) == want {
        let entries = r64(list + 0x30);
        for k in 0..r32(list + 0x20) as u64 {
            if r32(entries + k * 0x18 + 0x10) == key as u32 { return entries + k * 0x18; }
        }
        return img(empty);
    }
    let (message, name, flag) = (f.at(-0x60), f.at(-0x78), f.at(-0x68));
    call!(0x280b70, message, 0x50u64, 1u32);
    w64(name + 8, name_length);
    w64(name, img(type_name));
    call!(0x282620, message, name);
    w32(flag, 0);
    call!(0xa90aa0, flag);
    if r32(message + 4) & 3 == 3 { call!(0x280220, r64(message + 8), 0u64); }
    img(empty)
}

/// The string entry with `key`.
port!(0xc24fc0, find_string_entry(list: u64, key: u8) -> u64 {
    find_entry(list, key, 2, 0x3762a28, 0x26e3b0c, 6)
});

/// The entry with `key` of a list of kind 1.
port!(0xc25140, find_kind1_entry(list: u64, key: u8) -> u64 {
    find_entry(list, key, 1, 0x37628c8, 0x2660bd8, 4)
});


/// Runs down the timed entries (+0x1a8) of every live record and applies what their values changed by.
port!(0x993a20, advance_record_timers() -> u64 {
    let f = Frame::exact(0x58);
    let scratch = f.at(8);
    let mut id = r16(img(0x2f3d470));
    let mut record = record_2f0(id);
    while record != 0 {
        let extra = r64(record + 0x1c8);
        if r8(record + 0x3b) & 0x20 == 0 && (extra == 0 || r8(extra + 0x50) & 1 == 0) {
            let head = record + 0x1a8;
            let mut total = 0u32;
            let mut node = r64(head);
            while node != head {
                let source = call!(0x999340, record, 0u8);
                let step = call!(0xb17a60, source, scratch);
                let left = r32(node + 0x20).wrapping_sub(r32(step));
                w32(node + 0x20, left);
                let ended = left as i32 <= 0 || call!(u8; 0x994e20, record) != 0;
                let amount = if ended {
                    r32(node + 0x14)
                } else {
                    let done = (((left as i32 as i64) << 12) / i32r(node + 0x1c) as i64) as u32;
                    ((0x1000u32.wrapping_sub(done) as i32 as i64 * i32r(node + 0x14) as i64) >> 12) as u32
                };
                total = total.wrapping_add(amount.wrapping_sub(r32(node + 0x18)));
                w32(node + 0x18, amount);
                if ended {
                    let next = r64(node);
                    if next != 0 {
                        w64(r64(node + 8), next);
                        w64(r64(node) + 8, r64(node + 8));
                    }
                    w64(node + 8, 0);
                    w64(node, 0);
                    call!(0x1f1eb90, img(0x34f04d0), node);
                    node = r64(next + 8);
                }
                node = r64(node);
            }
            if total != 0 {
                call!(0x99abb0, record, total.wrapping_add(r32(record + 0x70)));
                w8(record + 0x39, r8(record + 0x39) | 0x10);
            }
        }
        id = r16(record + 0x14);
        record = record_2f0(id);
    }
    id as u64
});

/// On event 9 of a ready object (with a nonzero argument only when its flags allow it): gives every unit that
/// 0xa58e90 lists this object's settings and files it with its group.
port!(0xb88fb0, spread_settings(object: u64, event: u32, value: u64) {
    if event != 9 { return; }
    let f = Frame::exact(0xa8);
    if r8(object + 0xa3) < 0xa { return; }
    if r32(object + 0x74) == 0 && r32(object + 0x78) == 0 { return; }
    if r32(value) != 0 || r32(value + 4) != 0 {
        let flags = r8(object + 0x3f);
        if flags & 8 == 0 || flags & 4 != 0 { return; }
    }
    let list = f.at(-0x80);
    w32(list, 0x1c);
    w8(list + 4, 0);
    w128(list + 8, 0);
    w64(list + 0x18, 0);
    if r8(object + 0x148 + 0xe) & 0x80 != 0 { call!(0xa58e90, object + 0x148, list); }
    let (mut data, mut count) = (r64(list + 8), r64(list + 0x10));
    let end = (count << 5).wrapping_add(data);
    if data != end {
        let (holder, unit_handle, filed) = (f.at(-0x88), f.at(0x20), f.at(-0x60));
        let mut group = data;
        while group != end {
            let mut item = r64(group + 8);
            let item_end = item.wrapping_add(r64(group + 0x10).wrapping_mul(8));
            while item != item_end {
                let handle = call!(0x9b2d80, holder, item, 1u8);
                call!(0xa1e580, r64(handle) & !1, unit_handle, 0u64);
                call!(0x9b2ea0, holder);
                let unit = r64(unit_handle) & !1;
                w32(unit + 0x26c, r32(unit + 0x26c).wrapping_add(1));
                let (from, to) = (object + 0xa8, unit + 0xa8);
                if from != to {
                    w32(to, r32(from));
                    call!(0x6474b0, to + 8, from + 8);
                    w16(to + 0x20, r16(from + 0x20));
                    w8(to + 0x22, r8(from + 0x22));
                }
                w8(unit + 0x267, 0);
                call!(0xa23630, unit);
                call!(0xb2f150, filed, r64(group), unit_handle);
                call!(0x9b2ea0, unit_handle);
                item += 8;
            }
            group += 0x20;
        }
        count = r64(list + 0x10);
        data = r64(list + 8);
    }
    call!(0xb79cf0, data, (count << 5).wrapping_add(data));
    if i64r(list + 0x18) >= 0 { call!(0x280520, r64(list + 8)); }
});

/// Advances the running timers (type 0x13) of the list at 0x2f72680 and reports those that reached their end.
port!(0xaee4e0, tick_timers() {
    let f = Frame::exact(0x28);
    let (now, restarted) = (f.at(8), f.at(0x10));
    let mut k = 0i32;
    while k >= 0 && k < i32r(img(0x2f72670)) {
        let id = r16(r64(img(0x2f72680)) + k as u64 * 4);
        let entry = (id as u64 * 16).wrapping_add(r64(img(0x4020980)));
        k += 1;
        if r8(entry + 6) != 0x13 { continue; }
        let timer = r64(entry + 8);
        if timer == 0 || r8(timer + 0x12) != 0 { continue; }
        call!(0xa8e670, now, r32(timer + 0x14) as u64);
        let mut finished = false;
        let mut third = 0u64;
        if r8(timer + 0x11) == 0 {
            let value = r32(timer + 0x18).wrapping_sub(r32(timer + 0x20)).wrapping_add(r32(now));
            third = value as u64;
            w32(timer + 0x18, value);
            let limit = i32r(timer + 0x1c);
            if limit >= 0 && value as i32 >= limit {
                w8(timer + 0x12, 1);
                if r8(timer + 0x10) != 0 {
                    w16(timer + 0x11, 0);
                    w32(timer + 0x18, 0);
                    call!(0xa8e670, restarted, r32(timer + 0x14) as u64);
                }
                finished = true;
            }
        }
        w32(timer + 0x20, r32(now));
        if finished { call!(0xbfaab0, r32(timer + 8), (r32(timer + 0x14) & !0xff) as u64 | 1, third); }
    }
});

/// Gives the unit at `source`+0x28 the owner's settings, asks 0xb2eee0 for its share and, when there is one, adds a
/// weighted entry to the list at +0x10 of `sink`.
port!(0xc13b60, add_contribution(owner: u64, sink: u64, query: u64, source: u64, weight: u32, tag: u32) {
    if weight < 1 { return; }
    let f = Frame::exact(0xa8);
    let (holder, unit_handle) = (f.at(-0x80), f.at(-0x88));
    call!(0x9b2d80, holder, source + 0x28, 1u8);
    call!(0xa1e580, r64(holder) & !1, unit_handle, 0u64);
    call!(0x9b2ea0, holder);
    let unit = r64(unit_handle) & !1;
    let settings = r64(owner + 0x38);
    w32(unit + 0x268, r32(unit + 0x268).wrapping_add(1));
    call!(0x63ef50, unit + 0x58, settings);
    w8(unit + 0x266, 0);
    call!(0xa234e0, unit);
    w32(unit + 0x26c, r32(unit + 0x26c).wrapping_add(1));
    call!(0x63ef50, unit + 0xa8, settings);
    w8(unit + 0x267, 0);
    call!(0xa23630, unit);
    call!(0x201d800, owner + 0x70, holder);
    call!(0xa22cf0, r64(unit_handle) & !1, holder);
    // the question: owner's settings, the unit, two values of the sink; the answer from +0x20 on
    let ask = f.at(-0x48);
    w64(ask, r64(owner + 0x38));
    w64(ask + 0x28, 0);
    w64(ask + 8, unit_handle);
    w32(ask + 0x10, r32(sink + 8));
    w64(ask + 0x18, r64(sink + 0x30));
    w32(ask + 0x20, 0);
    w16(ask + 0x24, 0);
    if call!(u8; 0xb2eee0, query, ask) != 0 {
        let share = (((i32r(sink + 0xc) as i64 * i32r(ask + 0x2c) as i64) >> 12) as u32).wrapping_add(r32(ask + 0x28));
        if share != 0 {
            let mask = r32(ask + 0x20);
            w32(sink + 0x28, r32(sink + 0x28) | mask);
            w8(sink + 0x2c, r8(sink + 0x2c) | r8(ask + 0x24));
            w8(sink + 0x2d, r8(sink + 0x2d) | r8(ask + 0x25));
            let head = f.at(-0x78);
            w16(head + 4, r16(ask + 0x24));
            w32(head, mask);
            w64(head + 8, r64(query));
            let entry = f.at(-0x68);
            call!(0x9b2d80, entry, unit_handle, 1u8);
            w32(entry + 8, weight);
            w32(entry + 0xc, tag);
            w64(entry + 0x10, 0);
            w32(entry + 0x18, 0x1000);
            let (count, room) = (r32(sink + 0x10), r32(sink + 0x18));
            if count < room {
                let at = r64(sink + 0x20) + count as u64 * 0x30;
                for k in 0..6 { w64(at + k * 8, 0); }
            } else {
                let more = count.wrapping_sub(room).wrapping_add(1).max(r32(sink + 0x1c));
                call!(0xc1a4f0, sink + 0x10, more.wrapping_add(room), count, 1u32);
            }
            let count = r32(sink + 0x10);
            w32(sink + 0x10, count.wrapping_add(1));
            let at = r64(sink + 0x20).wrapping_add(count as u64 * 0x30);
            w32(at, r32(head));
            w16(at + 4, r16(head + 4));
            w64(at + 8, r64(head + 8));
            call!(0x9b2d80, at + 0x10, entry, 1u8);
            for k in 0..5 { w32(at + 0x18 + k * 4, r32(entry + 8 + k * 4)); }
            let count = r32(sink + 0x10);
            let entries = r64(sink + 0x20);
            call!(0x9b2ea0, entry);
            let weighted = ((weight << 12) as i32 as i64).wrapping_mul(share as i32 as i64) as u64 >> 12;
            w32(entries.wrapping_add(count as u64 * 0x30).wrapping_sub(0x10), weighted as u32);
        }
    }
    call!(0x9b2ea0, unit_handle);
});

/// Frees a node's object at +0x40, its children (array at +0x60, count at +0x50) and the array, and returns the node
/// to its free list.
port!(0x2fd7b0, destroy_node(node: u64) {
    let owned = r64(node + 0x40);
    if owned != 0 {
        call!(0x2fdc00, owned);
        w64(node + 0x40, 0);
    }
    let mut count = r32(node + 0x50);
    while count != 0 {
        call!(0x2fd7b0, r64(r64(node + 0x60) + (count - 1) as u64 * 8));
        count = r32(node + 0x50);
        let less = count.wrapping_sub(1);
        if less < count {
            w32(node + 0x50, less);
            count = less;
        }
    }
    (*(img(0x3365ef4) as *const AtomicU32)).fetch_sub(1, Ordering::SeqCst);
    let array = r64(node + 0x60);
    if array != 0 {
        if i32r(node + 0x5c) >= 0 {
            call!(0x25f5e0, img(0x3014380), array, r32(node + 0x58) << 3);
        } else {
            call!(0x280220, array, 0u64);
        }
        w64(node + 0x60, 0);
    }
    w32(node, 4);
    w8(node + 0x4d, 1);
    // back onto the free list of nodes
    let list = img(0x3365f00);
    let mut head = r128(list);
    loop {
        w64(node, head as u64);
        let seen = swap_head(list, head, node);
        if seen == head { break; }
        head = seen;
    }
});

/// Writes a 16-byte value through a sink: in place when its offset at +0x20 is set, in parts when it wants them,
/// else after reading the value from `source` (getter at +0xd8 or the plain offset).
port!(0x6f3f70, f_6f3f70(sink: u64, a2: u64, source: u64, direct: u8, a5: u64) -> u64 {
    let f = Frame::exact(0x88);
    let offset = r64(sink + 0x20);
    if direct != 0 && offset != u64::MAX {
        return call!(0x6fc5d0, sink, a2, source.wrapping_add(offset), a5 as u8);
    }
    if callp!(u8; { r64(r64(sink) + 0x10) }, sink) != 0 {
        let parts = callp!(u32; { r64(r64(sink) + 8) }, sink, source);
        let mut result = parts as u64;
        for k in 0..parts {
            result = callp!({ r64(r64(sink) + 0x38) }, sink, a2, source, k, k, direct, a5 as u8);
        }
        return result;
    }
    let value = f.at(-0x40);
    let mut getter = sink + 0xd8;
    let tagged = r8(getter) & 1 != 0;
    w64(value, img(0x263ff08));
    w64(value + 8, 0);
    let present = if tagged { r64(getter) & !1 } else { getter };
    if present != 0 && (direct == 0 || r64(sink + 0x20) == u64::MAX) {
        let (from, out) = (f.at(-0x48), f.at(-0x30));
        w64(from, source);
        if tagged { getter = r64(getter) & !1; }
        callp!({ r64(r64(getter) + 8) }, getter, out, from);
        w64(value, r64(out));
        w64(value + 8, r64(out + 8));
    } else {
        let offset = r64(sink + 0x20);
        if offset != u64::MAX {
            let at = offset.wrapping_add(source);
            w64(value, r64(at));
            w64(value + 8, r64(at + 8));
        }
    }
    call!(0x6fc5d0, sink, a2, value, a5 as u8)
});

/// Quaternion of a rotation matrix given by its three rows, normalized.
port!(0x2ee9d0, quat_from_rows(out: u64, row0: u64, row1: u64, row2: u64) {
    let m = |row: u64, k: u64| rd::<f32>(row + k * 4);
    let one = rd::<f32>(img(0x263ffc8));
    let (m00, m11, m22) = (m(row0, 0), m(row1, 1), m(row2, 2));
    let trace = m00 + one + m11 + m22;
    let q = if trace > one {
        _mm_setr_ps(m(row1, 2) - m(row2, 1), m(row2, 0) - m(row0, 2), m(row0, 1) - m(row1, 0), trace)
    } else if m00 > m11 && m00 > m22 {
        _mm_setr_ps(m00 + one - m11 - m22, m(row0, 1) + m(row1, 0), m(row0, 2) + m(row2, 0), m(row1, 2) - m(row2, 1))
    } else {
        let u = m(row2, 1) + m(row1, 2);
        if m11 > m22 {
            _mm_setr_ps(m(row1, 0) + m(row0, 1), m11 + one - m00 - m22, u, m(row2, 0) - m(row0, 2))
        } else {
            _mm_setr_ps(m(row0, 2) + m(row2, 0), u, m22 + one - m00 - m11, m(row0, 1) - m(row1, 0))
        }
    };
    w128(out, transmute(q));
    let stored: __m128 = transmute(r128(out));
    w128(out, transmute(normalize_quat(stored)));
});

/// Inverse of a 4x4 matrix: the adjugate of 0x6ddce0 divided by the determinant computed here.
port!(0x6e1b40, invert_matrix(matrix: u64, out: u64) -> u64 {
    let f = Frame::exact(0x108);
    let m = |offset: u64| rd::<f32>(matrix + offset);
    let (m00, m04, m08, m0c) = (m(0), m(4), m(8), m(0xc));
    let (m10, m14, m18, m1c) = (m(0x10), m(0x14), m(0x18), m(0x1c));
    let (m20, m24, m28, m2c) = (m(0x20), m(0x24), m(0x28), m(0x2c));
    let (m30, m34, m38, m3c) = (m(0x30), m(0x34), m(0x38), m(0x3c));
    let a = m18 * m2c * m34 + m14 * m28 * m3c + m1c * m24 * m38 - m1c * m28 * m34 - m18 * m24 * m3c - m14 * m2c * m38;
    let b = m28 * m10 * m3c + m18 * m2c * m30 + m1c * m20 * m38 - m1c * m28 * m30 - m18 * m20 * m3c - m2c * m10 * m38;
    let c = m10 * m24 * m3c + m14 * m2c * m30 + m1c * m20 * m34 - m1c * m24 * m30 - m20 * m14 * m3c - m2c * m10 * m34;
    let d = m10 * m24 * m38 + m14 * m28 * m30 + m18 * m20 * m34 - m18 * m24 * m30 - m20 * m14 * m38 - m28 * m10 * m34;
    let determinant = a * m00 - b * m04 + c * m08 - d * m0c;
    let inverse = _mm_set1_ps(rd::<f32>(img(0x263ffc8)) / determinant);
    let adjugate = call!(0x6ddce0, matrix, f.at(-0xe8));
    let row = |k: u64| _mm_mul_ps(transmute(r128(adjugate + k)), inverse);
    let (row0, row1) = (row(0), row(0x10));
    w128(out, transmute(row0));
    let row2 = row(0x20);
    w128(out + 0x10, transmute(row1));
    let row3 = row(0x30);
    w128(out + 0x20, transmute(row2));
    w128(out + 0x30, transmute(row3));
    out
});

/// Writes an empty result (its kind and the shared empty buffer) to `out`.
unsafe fn empty_result(out: u64, kind: u32) {
    w32(out, kind);
    w64(out + 0x10, r64(img(0x3364ad0)));
    w64(out + 8, 0);
    w64(out + 0x18, 0);
}

/// Fills `node` from the kind-9 object `key` names and marks it (bit 0) by the last test of its conditions;
/// `out` gets an empty result of kind 0, or 1 when something is missing.
port!(0xba54d0, f_ba54d0(out: u64, key: u64, node: u64) -> u64 {
    let f = Frame::exact(0x48);
    let (name, slot, list_slot, empty) = (f.at(0x10), f.at(-0x28), f.at(-0x20), f.at(0x20));
    w8(name, r8(key + 0xa));
    w64(slot, 0x10);
    call!(0x201d360, slot, key, name, 0u8);
    let found = if call!(u8; 0x201d1f0, slot, 9u32) != 0 {
        r64(slot)
    } else {
        release(r64(slot));
        w64(slot, 0x10);
        0x10
    };
    let object = found & !0x1f;
    if object == 0 {
        empty_result(out, 1);
        return out;
    }
    let flags = r32(node + 8) & !4;
    w8(empty, 0x10);
    w32(node + 8, flags);
    w32(node + 8, if r8(object + 0x560) & 1 != 0 { flags | 0x20 } else { flags & !0x20 });
    w64(node, r64(object + 0x568));
    w64(list_slot, 0x10);
    call!(0x201a4d0, list_slot, node, empty, 0u8);
    let mut list = r64(list_slot);
    if list & !0x1f == 0 {
        empty_result(out, 1);
    } else {
        let mut met = false;
        let mut k = r32((list & !0x1f) + 0x610);
        while k != 0 {
            k -= 1;
            if met { break; }
            let condition = (((k << 4) as u64)).wrapping_add(r64((list & !0x1f) + 0x620));
            met = false;
            if r64(condition) != 0 {
                let passed = call!(u8; 0x5f2010, condition);
                list = r64(list_slot);
                met = passed == 0;
            }
        }
        let flags = r32(node + 8);
        w32(node + 8, if met { flags | 1 } else { flags & !1 });
        empty_result(out, 0);
        release(list);
    }
    release(r64(slot));
    out
});

/// The object a 32-slot-block handle names.
unsafe fn handle_object(slot: u64) -> u64 {
    let h = r64(slot);
    r64(r64((h & !0x1f) + 0x70) + (h & 0x1f) * 8)
}

/// Stores a handle into `slot`, taking a reference for it.
unsafe fn hold(slot: u64, h: u64) {
    w64(slot, h);
    if h >= 0x20 { add_refs(h, 0x100); }
}

/// Describes `object` (with the flags of `key` and of its owner) into `node` and tears the working state down.
port!(0xc03390, describe_object(object: u64, key: u64, node: u64) -> u64 {
    let f = Frame::exact(0xe8);
    let state = f.at(-0xc8);
    let slot = f.at(8);
    call!(0xb134c0, object, key, node);
    call!(0x5f83f0, state);
    let h = r64(object + 0x28);
    w64(state + 0x88, 0);
    w128(state + 0x90, 0);
    w64(state + 0xa0, 0);
    w16(state + 0xa8, 0x1010);
    w8(state + 0xaa, 0x1f);
    w128(state + 0xb0, 0);
    w64(slot, h & 0x1f);
    if h & !0x1f != 0 { hold(slot, h); }
    let h = r64(slot);
    let item = r64(r64((h & !0x1f) + 0x70) + (h & 0x1f) * 8);
    call!(0x3526b0, state, item + 8);
    release(r64(slot));
    let info = r64(object + 0x20);
    w64(state + 0x98, info);
    w64(state + 0x88, object);
    w8(state + 0xa8, r8(info + 0x44));
    w8(state + 0xa9, r8(key + 0xa));
    call!(0xaae6a0, state, node);
    let mut flags = r32(node);
    flags = if r32(object + 0x68) != 0 { flags | 2 } else { flags & !2 };
    w32(node, flags);
    let first = call!(u8; 0xc02600, object) != 0;
    let flags = if first { r32(node) | 4 } else { r32(node) & !4 };
    w32(node, flags);
    let second = first && (r32(object + 0x18) >> 6) & 1 != 0;
    w32(node, if second { flags | 8 } else { flags & !8 });
    let mut result = call!(0xc02680, object);
    let flags = r32(node);
    w32(node, if result as u8 != 0 { flags | 0x10 } else { flags & !0x10 });
    let owned = r64(state + 0x48);
    if owned != 0 {
        result = callp!({ r64(r64(owned) + 0x18) }, owned);
        w64(state + 0x48, 0);
    }
    let owned = r64(state + 0x30);
    if owned != 0 { result = callp!({ r64(r64(owned) + 0x18) }, owned); }
    result
});

/// Amount of an effect on the thing `target` names: the base plus its bonus, then its modifiers and the scale.
port!(0xa873b0, effect_amount(out: u64, target: u64, a3: u64, base: u64, source: u64) -> u64 {
    let f = Frame::exact(0x98);
    let (bonus, total_extra, scratch) = (f.at(8), f.at(0x10), f.at(0x20));
    w32(bonus, 0);
    call!(0x71beb0, handle_object(target) + 0x1c0, bonus, source);
    let block = r64(target) & !0x1f;
    let mut value = r32(bonus).wrapping_add(r32(handle_object(target) + 0x1e0));
    w32(bonus, value);
    if r32(block + 0x218) == 0 {
        let answer = call!(0xa87fe0, scratch, target, a3, value, source);
        value = r32(answer);
    }
    w32(out, r32(base).wrapping_add(value));
    let slot = f.at(-0x60);
    let mut held = false;
    let mut flag = true;
    if call!(u32; 0x201f580, target) == 0xf {
        let low = r64(target) & 0x1f;
        w64(slot, low);
        if r64(target) & !0x1f != 0 { hold(slot, r64(target)); }
        if call!(u8; 0x201f640, slot, 0xfu32) == 0 {
            release(r64(slot));
            w64(slot, 0x10);
        }
        held = true;
        flag = (r32(handle_object(slot) + 0x1ac) >> 7) & 1 == 0;
    }
    let object = handle_object(target);
    let sums = f.at(-0x58);
    w32(sums + 0x10, 0);
    w16(sums + 0x14, 0);
    w8(sums + 0x16, flag as u8);
    w64(sums, object + 0x10);
    w64(sums + 8, object + 0x98);
    if held { release(r64(slot)); }
    if (r32(handle_object(target) + 0x1ac) >> 7) & 1 == 0 {
        call!(0xa876a0, target, out);
        call!(0xc1f6c0, source, sums);
        if r8(sums + 0x15) != 0 {
            let at = (r64(source) & !1) + 4;
            w16(at, r16(at) | 0x100);
        }
        w32(out, r32(out).wrapping_add(r32(sums + 0x10)));
    }
    w32(total_extra, 0);
    call!(0xa87980, target, total_extra);
    w32(sums + 0x10, 0);
    w8(sums + 0x14, 1);
    call!(0xc1f6c0, source, sums);
    if r8(sums + 0x15) != 0 {
        let at = (r64(source) & !1) + 4;
        w16(at, r16(at) | 0x100);
    }
    let factor = i32r(img(0x2f714b4)).max(r32(total_extra).wrapping_add(r32(sums + 0x10)) as i32);
    let scaled = ((factor as i64 * i32r(out) as i64) >> 12) as u32;
    w32(out, scaled);
    if r32((r64(target) & !0x1f) + 0x218) == 1 {
        let answer = call!(0xa87fe0, f.at(-0x68), target, a3, scaled, source);
        w32(out, r32(answer));
    }
    out
});

/// 0x9b4a00 and the leaf 0x1abe680 it jumps to: hands the counter to the object at +0x210, keeping the previous value.
unsafe fn publish_counter(object: u64, value: u32) -> u64 {
    let shown = r64(object + 0x210);
    let time = call!(0x980420);
    w32(shown + 0x2f4, r32(shown + 0x2f0));
    w32(shown + 0x2fc, time as u32);
    wr::<f32>(shown + 0x2f0, value as i32 as f32 * rd::<f32>(img(0x264262c)));
    time
}

/// Grows the counter at +0x29c by a sixteenth of what +0x294 names (saturating) and publishes it.
port!(0x996ac0, advance_counter(object: u64) -> u64 {
    let f = Frame::exact(0x28);
    let scratch = f.at(8);
    let rate = || {
        let value = call!(0xb17a60, object + 0x294, scratch);
        ((i32r(value) as i64) << 8 >> 12) as u32
    };
    let logic = r64(object + 0x1d0);
    if logic == 0 {
        call!(0xb80b60, object);
        let step = rate();
        let mut total = step.wrapping_add(r32(object + 0x29c));
        if (total as i32) < 0 { total = 0x7fff_ffff; }
        w32(object + 0x29c, total);
        return publish_counter(object, total);
    }
    let own = r8(object + 0xa3) == 0xa || callp!(u8; { r64(r64(logic) + 0x110) }, logic) != 0;
    if !own {
        return if r8(object + 0x39) & 6 != 0 && r8(object + 0xa3) != 4 {
            let logic = r64(object + 0x1d0);
            callp!({ r64(r64(logic) + 0x48) }, logic)
        } else {
            call!(0xb80b60, object)
        };
    }
    let before = r32(object + 0x29c);
    let step = rate();
    let now = r32(object + 0x29c);
    let mut capped = step.wrapping_add(before);
    if (capped as i32) < 0 { capped = 0x7fff_ffff; }
    let delta = capped.wrapping_sub(before);
    let mut total = now.wrapping_add(delta);
    if (total as i32) < 0 { total = 0x7fff_ffff; }
    w32(object + 0x29c, total);
    let logic = r64(object + 0x1d0);
    callp!({ r64(r64(logic) + 0x70) }, logic, delta);
    if r8(object + 0x39) & 6 != 0 && r8(object + 0xa3) != 4 {
        let logic = r64(object + 0x1d0);
        callp!({ r64(r64(logic) + 0x48) }, logic);
    } else {
        call!(0xb80b60, object);
    }
    if i8r(object + 0x4d) > 0 || r8(object + 0x3b) & 0x40 != 0 {
        let logic = r64(object + 0x1d0);
        if r8((r64(logic + 0x18) & !0x1f) + 0x94) & 1 == 0 {
            callp!({ r64(r64(logic) + 0x78) }, logic, delta);
            let kept = if (before as i32) < 0 { 0x7fff_ffff } else { before };
            w32(object + 0x29c, kept);
            return publish_counter(object, before);
        }
    }
    let total = r32(object + 0x29c);
    publish_counter(object, total)
});

/// Turns the offset from `origin` to `point` about a centre by the angle step (two ways of clipping it), moves the
/// result to the ground and keeps the height difference.
port!(0xa91e70, steer_point(point: u64, centre: u64, facing: u64, flags: u32, near: u64, far: u64) -> u64 {
    let f = Frame::exact(0x78);
    let (spot, work, angle_slot) = (f.at(-0x58), f.at(-0x50), f.at(0x28));
    let (near_length, far_length) = (near as u32 as i32, far as u32 as i32);
    w64(f.at(8), point);
    w64(f.at(0x10), centre);
    w64(f.at(0x18), facing);
    w64(f.at(0x20), r64(f.at(0x20)));
    w64(angle_slot, near);
    w64(f.at(0x30), far);
    let mut dx = r32(point).wrapping_sub(r32(centre));
    let mut dy = r32(point + 4).wrapping_sub(r32(centre + 4));
    let far_squared = (far_length as i64).wrapping_mul(far_length as i64) as u64;
    let near_squared = (near_length as i64).wrapping_mul(near_length as i64) as u64;
    w64(work, far_squared);
    let length_squared = ((dx as i32 as i64 * dx as i32 as i64) as u64).wrapping_add((dy as i32 as i64 * dy as i32 as i64) as u64);
    let angle = if length_squared != 0 {
        let answer = call!(0x30d620, dx, dy.wrapping_neg());
        w32(angle_slot, answer as u32);
        angle_slot
    } else {
        call!(0x63d6a0, facing, f.at(0x30))
    };
    let mut angle = r32(angle);
    let past_near = (flags >> 1) & 1 != 0 && length_squared > near_squared;
    let cos_sin = |angle: u32| {
        let scaled = angle << 0x11;
        let sine = (call!(u32; 0x30d980, scaled) as i32) >> 0x12;
        (sine, scaled as i32 >> 31)
    };
    let turned = if past_near || near_length.wrapping_sub(far_length) <= 1 {
        let (sine, sign) = cos_sin(angle);
        let length = if near_length <= 0 { 0 } else { near_length - 1 };
        angle = angle.wrapping_add(0xffff_e000);
        Some((length as i64, sine, sign))
    } else if flags & 1 != 0 && length_squared < far_squared {
        let (sine, sign) = cos_sin(angle);
        let length = far_length.wrapping_add(1).max(0);
        angle = angle.wrapping_add(0xffff_e000);
        Some((length as i64, sine, sign))
    } else {
        None
    };
    if let Some((length, sine, sign)) = turned {
        let scaled = angle << 0x11;
        let other = call!(u32; 0x30d980, scaled) as i32;
        let sine = (sine ^ sign).wrapping_sub(sign);
        let top = scaled as i32 >> 31;
        let cosine = ((other >> 0x12) ^ top).wrapping_sub(top);
        dy = ((cosine as i64).wrapping_mul(length) >> 0xc) as u32;
        dx = ((sine as i64).wrapping_mul(length) >> 0xc) as u32;
    }
    let b = r64(f.at(0x10));
    w32(spot, dx.wrapping_add(r32(b)));
    w32(spot + 4, r32(b + 4).wrapping_add(dy));
    let ground = call!(u8; 0x63d5c0, r64(f.at(0x18)));
    call!(0x980710, spot, ground);
    let at = r64(f.at(8));
    let own = r64(img(0x34f0590));
    let map = if own != 0 { own } else { img(0x34f05a0) };
    let first = call!(0x7e46b0, map, angle_slot, at);
    let height = r32(at + 8).wrapping_sub(r32(first));
    w32(work, r32(spot));
    w32(work + 4, r32(spot + 4));
    let second = call!(0x7e46b0, map, angle_slot, spot);
    let copy = r64(work);
    let z = r32(second).wrapping_add(height);
    w64(at, copy);
    w32(at + 8, z);
    z as u64
});

/// Offsets a closed outline of `count` points: each moves along the sum of its two edge normals, times `scale`.
port!(0xaeb7c0, offset_outline(points: u64, count: u32, scale: u64) {
    let f = Frame::exact(0x78);
    let pair = f.at(8);
    let normal = f.at(-0x58);
    let moved = f.at(0x20);
    w64(f.at(0x18), scale);
    let size = count as u64 * 8;
    let mut room = size.wrapping_add(0xf);
    if room <= size { room = 0x0fff_ffff_ffff_fff0; }
    room &= !0xf;
    call!(0x1a21ef0);
    let shift = f.lower(f.at(-0x78).wrapping_sub(room)) + 0x20;
    call!(0x1a28750, shift, 0u8, size);
    let last = count.wrapping_sub(1) as u64;
    w32(pair, r32(points + 4).wrapping_sub(r32(points + last * 8 + 4)));
    w32(pair + 4, r32(points + last * 8).wrapping_sub(r32(points)));
    call!(0x30c740, pair);
    if count == 0 { return; }
    let mut current = points;
    for i in 0..count {
        let previous = r64(pair);
        w64(normal, previous);
        let next = ((i + 1) % count) as u64;
        let following = points + next * 8;
        w32(pair, r32(following + 4).wrapping_sub(r32(current + 4)));
        w32(pair + 4, r32(current).wrapping_sub(r32(following)));
        current = following;
        call!(0x30c740, pair);
        w32(moved, r32(pair).wrapping_add(previous as u32));
        w32(moved + 4, r32(normal + 4).wrapping_add(r32(pair + 4)));
        let slot = shift + i as u64 * 8;
        w64(slot, r64(moved));
        call!(0x30c740, slot);
        let factor = i32r(r64(f.at(0x18))) as i64;
        w32(slot, ((i32r(slot) as i64 * factor) >> 0xc) as u32);
        w32(slot + 4, ((i32r(slot + 4) as i64 * factor) >> 0xc) as u32);
    }
    for i in 0..count as u64 {
        let (to, from) = (points + i * 8, shift + i * 8);
        w32(to, r32(to).wrapping_add(r32(from)));
        w32(to + 4, r32(to + 4).wrapping_add(r32(from + 4)));
    }
});

/// Re-reads an ability instance of the unit `key` names into `record` and runs its refresh steps.
port!(0xa89d60, refresh_record(unit: u64, record: u64) -> u64 {
    let f = Frame::exact(0x78);
    let (handle, probe, probe_out, unused, value) = (f.at(0x18), f.at(-0x58), f.at(-0x40), f.at(0x10), f.at(0x10));
    let _ = unused;
    call!(0x9b2d80, handle, record, 1u8);
    let settings = record + 0x10;
    let target = r64(record + 8);
    let own = r64((r64(handle) & !1) + 0x50) + 0x288;
    if own != settings {
        w32(settings, r32(own));
        call!(0x6474b0, settings + 8, own + 8);
        w16(settings + 0x20, r16(own + 0x20));
        w8(settings + 0x22, r8(own + 0x22));
    }
    let data = r64((r64(handle) & !1) + 0x50);
    w32(record + 0x38, r32(data + 0x2b0));
    call!(0x9b9870, unit, 1u8);
    call!(0xa85b10, unit, target, handle);
    if r8((r64(handle) & !1) + 5) & 1 == 0 {
        let block = r64(target) & !0x1f;
        if r32(block + 0x390) != 0 {
            call!(0xa24540, probe, handle);
            let answer = call!(0xa25bf0, probe_out, block + 0x390, probe);
            let owned = r64(probe + 8);
            let count = r32(answer);
            if owned != 0 {
                call!(0x646570, owned);
                call!(0x1a21c20, owned);
            }
            call!(0x9b30b0, probe, 0u64);
            call!(0x9b2ea0, probe);
            if count == 0 {
                let at = (r64(handle) & !1) + 4;
                w16(at, r16(at) | 0x100);
            }
        }
    }
    call!(0xa8a760, unit, record);
    call!(0xa884a0, unit, record);
    w32(record + 0x70, r32(record + 0x68));
    w8(record + 0x94, 1);
    call!(0xa85df0, unit, value, record);
    call!(0xa8a990, unit, record);
    let extra = if (r8(settings + 0x20) >> 6) & 1 != 0 { call!(0x63f2d0, settings) } else { 0 };
    if i32r(record + 0x8c) > 0 || i32r(record + 0x78) > 0 {
        let data = r64((r64(record) & !1) + 0x50);
        if (r32(data + 0x120) >> 4) & 1 == 0
            && (r32(handle_object(r64(record + 8)) + 0x1ac) >> 0x14) & 1 == 0 {
            if extra != 0 {
                w8(extra + 0x42, r8(extra + 0x42) | 0x40);
                w32(extra + 0x2a0, 0);
            }
            w8(unit + 0x3b, r8(unit + 0x3b) | 8);
            w32(unit + 0x2a4, 0);
        }
    }
    let target = r64(record + 8);
    if i32r(record + 0x78) > 0 || r8(handle_object(target) + 8) & 3 != 0 {
        let ground = call!(u8; 0x63d5c0, settings);
        if call!(u8; 0xa27800, unit, 5u32, ground, 0u32) == 0
            && (r8(settings + 0x20) >> 6) & 1 != 0 {
            let found = call!(0x63f2d0, settings);
            if found != 0 {
                let list = r64(unit + 0x218);
                if list != 0 {
                    w32(value, r32(found + 0x10));
                    call!(0x1cf7510, list, value);
                }
            }
        }
    }
    call!(0x9b9870, unit, 0u8);
    call!(0x9b2ea0, handle)
});

/// Publishes, for every record flagged 0x40 whose owner is not of kind 2, a value chosen by the game's mode.
port!(0xb66660, publish_record_values() -> u64 {
    let f = Frame::exact(0x88);
    let (sink, packet) = (f.at(-0x58), f.at(8));
    let board = r64(img(0x33aae68));
    call!(0xa7a230, board, sink, r64(board + 0x24810));
    let size = ((r32(img(0x34f02c0)).wrapping_add(0xf) >> 4) as u64) << 3;
    let mut room = size.wrapping_add(0xf);
    if room <= size { room = 0x0fff_ffff_ffff_fff0; }
    room &= !0xf;
    call!(0x1a21ef0);
    let cache = f.lower(f.at(-0x88).wrapping_sub(room)) + 0x30;
    call!(0x1a28750, cache, 0u8, size);
    let mut id = r16(img(0x2f3d470));
    let mut record = record_2f0(id);
    let writers = [0x3156a0u32, 0x315750, 0x315800, 0x3158b0, 0x315960, 0x315a10, 0x315ac0, 0x315b70, 0x315c20,
                   0x315cd0, 0x315d80, 0x315e20, 0x315ed0, 0x315f80, 0x316030, 0x3160e0];
    let mut last = id as u64;
    while record != 0 {
        if r8(record + 0x38) & 0x40 != 0 {
            let owner = call!(0x992e60, record);
            if r32(owner + 0x4098) != 2 {
                let mut kind = r8(record + 0x44);
                if call!(u8; 0x990630, record) != 0 {
                    kind = 0x24;
                } else {
                    let owner_again = call!(0x992e60, record);
                    kind = if owner_again == 0 {
                        2
                    } else if r32(owner_again + 0x4098) == 1 {
                        kind.wrapping_add(0x14)
                    } else {
                        kind.wrapping_add(4)
                    };
                }
                let mode = r32(img(0x3366118));
                let what = record + 0x60;
                w64(packet, 0);
                if mode <= 0xf {
                    match writers[mode as usize] {
                        0x3156a0 => { call!(0x3156a0, packet, what); }
                        0x315750 => { call!(0x315750, packet, what); }
                        0x315800 => { call!(0x315800, packet, what); }
                        0x3158b0 => { call!(0x3158b0, packet, what); }
                        0x315960 => { call!(0x315960, packet, what); }
                        0x315a10 => { call!(0x315a10, packet, what); }
                        0x315ac0 => { call!(0x315ac0, packet, what); }
                        0x315b70 => { call!(0x315b70, packet, what); }
                        0x315c20 => { call!(0x315c20, packet, what); }
                        0x315cd0 => { call!(0x315cd0, packet, what); }
                        0x315d80 => { call!(0x315d80, packet, what); }
                        0x315e20 => { call!(0x315e20, packet, what); }
                        0x315ed0 => { call!(0x315ed0, packet, what); }
                        0x315f80 => { call!(0x315f80, packet, what); }
                        0x316030 => { call!(0x316030, packet, what); }
                        _ => { call!(0x3160e0, packet, what); }
                    }
                }
                let target = call!(0xa74600, sink);
                call!(0xa7c430, board, target, owner + 0x4098, packet, kind as u64);
            }
        }
        id = r16(record + 0x14);
        last = id as u64;
        if id == 0xffff { break; }
        let chunk = cache + (id >> 4) as u64 * 8;
        let mut base = r64(chunk);
        if base == 0 {
            let entry = img(0x34f02c0) + (id >> 4) as u64 * 8;
            let low = r32(entry + 8) ^ r32(img(0x32c38b4));
            let high = r32(entry + 0xc).wrapping_add(r32(img(0x32c55d0)));
            base = (high as u64) << 32 | low as u64;
            w64(chunk, base);
        }
        last = (id & 0xf) as u64 * 0x2f0;
        record = last.wrapping_add(base);
    }
    last
});

/// Handles one input message of the panel whose listener part is at `this`; 0 when it was taken.
port!(0x8c40c0, handle_panel_message(this: u64, message: u64, kind: u32) -> u64 {
    let f = Frame::exact(0x38);
    let text = f.at(-0x18);
    let panel = this.wrapping_sub(0x10);
    let same_player = || r8(message + 0x18) == call!(u8; 0x657ee0);
    let refresh = || {
        let player = call!(u8; 0x657ee0);
        let on = call!(u8; 0xa07030, player, 0x14u32) != 0 && call!(u8; 0x657970) == 0;
        callp!({ r64(r64(panel) + 0x40) }, panel, on as u8);
    };
    match kind {
        0 => return call!(0x8c4480, panel),
        1 => {
            if r32(message + 0x20) != 0x14 || !same_player() { return 1; }
            refresh();
        }
        2 => {
            if !same_player() { return 1; }
            let found = call!(0xa06e70, call!(u8; 0x657ee0));
            w32(r64(this + 0x120) + 0xeffc, r32(found));
        }
        3 => {
            if !same_player() { return 1; }
            let value = call!(u8; 0xa071c0, call!(u8; 0x657ee0));
            call!(0x7ed960, r64(this + 0x120), value as u64);
        }
        4 => {
            if r32(message + 0x10) != 0x18 || r8(message + 0x30) != 0 { return 1; }
            if call!(u8; 0x657980) == 0 { return 1; }
            if r8(r64(img(0x338b2e8)) + 0x1d0) & 0x20 != 0 { return 1; }
            if r32(message + 0x20) != 0x87 { return 1; }
            if call!(u8; 0x143f9c0, r64(this + 0x128), 1u8) == 0 { return 1; }
            let target = r64(this + 0x128);
            if callp!(u8; { r64(r64(target) + 0x48) }, target, 1u8) == 0 { return 1; }
            call!(0x1487350, r64(this + 0x128), 0u32);
            call!(0x8c4480, panel);
        }
        5 | 6 | 7 => refresh(),
        8 | 9 => {
            let on = call!(u8; 0x761130);
            callp!({ r64(r64(panel) + 0x50) }, panel, on);
        }
        10 | 11 => {
            let name = if call!(u8; 0x269ea0) == 0 { img(0x268c888) } else { img(0x268c898) };
            w64(text, name);
            let mut length = 0u64;
            while r8(name + length) != 0 { length += 1; }
            let target = r64(this + 0x128);
            w64(text + 8, length);
            callp!({ r64(r64(target) + 0x78) }, target, text);
            w32(this + 0x130, r32(this + 0x130) | 1);
        }
        12 => {
            if callp!(u8; { r64(r64(panel) + 0x110) }, panel) == 0 { return 1; }
            let what = r32(message + 0x10);
            match what {
                0 => {
                    let argument = r64(message + 0x18);
                    if call!(0x980450) != 0 {
                        let found = call!(0x980450);
                        call!(0x7ee050, r64(this + 0x120), found);
                    }
                    call!(0x7d86b0, r64(this + 0x120), argument);
                }
                1 => { call!(0x7d88c0, r64(this + 0x120), r64(message + 0x18)); }
                2 => { call!(0x7d84d0, r64(this + 0x120), r64(message + 0x18)); }
                3 => { call!(0x7d87e0, r64(this + 0x120), r64(message + 0x18)); }
                _ => return 1,
            }
        }
        _ => return call!(0x14411c0, this, message, kind),
    }
    0
});

/// Gives the unit its visual object (+0x210), names it, asks the unit model check of its type and sends it the
/// starting position and rotation.
port!(0x9b3d10, attach_visual(unit: u64, source: u64) {
    let f = Frame::exact(0x298);
    let visual = call!(0x1ab6c10, unit, source);
    w64(unit + 0x210, visual);
    let at = if r8(unit + 0x3a) & 4 != 0 { 0x20 } else { 0x18 };
    let kind = r64(unit + at) & !0x1f;
    if r8(kind + 0xde) & 8 != 0 {
        let parent = r64(source) & !1;
        if parent != 0 {
            call!(0x63ef50, parent + 0x120, unit);
            w16(parent + 0x140, r16(parent + 0x140) & 0xfffd);
            call!(0x63f170, parent + 0x120);
            w16(parent + 0x140, r16(parent + 0x140) & 0xfffe);
        } else {
            let message = f.at(-0x1e8);
            let report = f.at(-0x160);
            call!(0x280b70, message, 0x80u64, 1u32);
            call!(0x2f7bf0, report, img(0x3a74d30), 3u32, img(0x2f36778), message);
            call!(0x2f8330, report);
            let enabled = r32(img(0x3a74d60)) > 0;
            let call_block = f.at(-0x138);
            let done = f.at(8);
            w64(call_block, message);
            w64(f.at(-0x108), 0);
            w64(done, 0);
            w128(f.at(-0x118), r128(img(0x26a9ec0)));
            call!(0x1c2ecf0, f.at(-0x130), 0u64, 0u64, done);
            for k in 0..4 { w64(f.at(-0x130 + k as i64 * 8), r64(img(0x2f967a0) + k * 8)); }
            w128(f.at(-0x100), 0);
            w32(f.at(-0xf0), 3);
            w8(f.at(-0xec), enabled as u8);
            call!(0x9b3c90, f.at(-0x110), img(0x2f967c0));
            call!(0x634460, f.at(-0x108), img(0x2f967c8));
            call!(0x1c2e970, call_block);
            if r8(f.at(-0x144)) != 0 { call!(0x281fa0, message); }
            call!(0x634460, f.at(-0x100), img(0x3b6e350));
            call!(0x1c2ebe0, call_block);
            call!(0x634460, f.at(-0xf8), img(0x3b6e350));
            call!(0x1c2ebe0, call_block);
            if r8(f.at(-0xec)) == 0 && r8(f.at(-0x144)) == 0 {
                let view = f.at(-0x268);
                if r8(f.at(-0x143)) != 0 {
                    let text = f.at(-0xe8);
                    call!(0x280b70, text, 0x80u64, 1u32);
                    w64(view, img(0x26a9e98));
                    w64(view + 8, 0x1e);
                    call!(0x2819e0, text, view);
                    let chars = if (r32(text + 4) >> 1) & 1 != 0 { r64(text + 8) } else { text + 8 };
                    w64(view, chars);
                    w64(view + 8, (r32(text) >> 2) as u64);
                    call!(0x2f7fe0, report, view);
                    let flags = r32(text + 4);
                    if flags & 2 != 0 && flags & 1 != 0 { call!(0x280220, r64(text + 8), 0u64); }
                } else {
                    let out = r64(f.at(-0x158));
                    w64(view, img(0x26a9e98));
                    w64(view + 8, 0x1e);
                    call!(0x2819e0, out, view);
                }
            }
            call!(0x9b3c10, call_block);
            call!(0x2f7c20, report);
            if r32(f.at(-0x1e4)) & 3 == 3 { call!(0x280220, r64(f.at(-0x1e0)), 0u64); }
        }
    }
    let registry = call!(0xb61e60, 0xcu32);
    let name = call!(0x1f1cf40, registry) as u32;
    call!(0x1abe7d0, r64(unit + 0x210), name);
    call!(0x1abe8d0, r64(unit + 0x210), name);
    let placed = f.at(-0x248);
    w64(placed, 0);
    w64(placed + 8, 0);
    w64(placed + 0x10, 0);
    w32(placed + 0x18, 0x1000);
    call!(0x991190, unit, placed);
    let flags = r32(img(0x3008804));
    let visual = r64(unit + 0x210);
    if flags & 1 == 0 {
        w32(img(0x3008804), flags | 1);
        w32(img(0x30087f8), 0);
        w64(img(0x30087fc), u64::MAX);
    }
    let unit_scale = rd::<f32>(img(0x264262c));
    let raw = |k: u64| i32r(placed + k * 4) as f32;
    let (x, y, z) = (raw(0) * unit_scale, raw(1) * unit_scale, raw(2) * unit_scale);
    let (q0, q1, q2, q3) = (raw(3), raw(4), raw(5), raw(6));
    let length = ((q1 * q1 + q0 * q0) + q2 * q2 + q3 * q3) * rd::<f32>(img(0x2649f94));
    let inverse = rd::<f32>(img(0x263ffc8)) / length.sqrt();
    let rotation = [q0 * unit_scale * inverse, q1 * unit_scale * inverse, q2 * unit_scale * inverse,
                    q3 * unit_scale * inverse];
    let view = f.at(-0x268);
    let packed = f.at(-0x228);
    wr::<f32>(view, x);
    wr::<f32>(view + 4, y);
    wr::<f32>(view + 8, z);
    let (first, second, third) = encode_position(x, y, z);
    w32(packed + 4, second);
    w32(packed, first);
    w32(packed + 8, third);
    for k in 0..4 { wr::<f32>(packed + 0xc + k as u64 * 4, rotation[k]); }
    call!(0x1a282e0, view, packed, 0xcu64);
    for k in 0..4 { wr::<f32>(view + 0xc + k as u64 * 4, rotation[k]); }
    call!(0x1abe6d0, visual, view, 1u8);
    let at = if r8(unit + 0x39) & 0x40 != 0 { 0x20 } else { 0x18 };
    let found = call!(0x201a3a0, unit + at, f.at(0x18));
    let held = f.at(8);
    w64(held, 0);
    call!(0x6344a0, held, found);
    let built = call!(0x1b7a9c0, packed, held);
    call!(0x1aba6d0, r64(unit + 0x210), built);
    call!(0x1b7b740, packed);
    let owned = r64(held);
    if owned != 0 { callp!({ r64(r64(owned) + 0x18) }, owned); }
});

/// Fills the view description from the camera settings at `this` (with its point list when `points` is set), applies
/// it and copies the colour block into the renderer.
port!(0x6c9130, apply_view_settings(this: u64, points: u8) -> u64 {
    let f = Frame::exact(0xd8);
    let s = f.at(-0xb8);
    call!(0x11ac5f0, s, r64(img(0x37ec8c8)) + 0x18);
    for (to, from) in [(0, 0x24), (4, 0x28), (8, 0x44), (0x10, 0x34), (0xc, 0x40), (0x1c, 0x6c), (0x18, 0x64),
                       (0x20, 0x68), (0x38, 0x80), (0x44, 0x88), (0x3c, 0x8c), (0x40, 0x84)] {
        w32(s + to, r32(this + from));
    }
    w8(s + 0x34, (r32(this + 0x178) != 0) as u8);
    w32(s + 0x14, i8r(this + 0x1c) as i32 as u32);
    w128(s + 0x24, r128(this + 0x70));
    if points != 0 {
        let flags = r32(s + 0x54);
        let data = r64(s + 0x58);
        w32(s + 0x48, 0);
        if (flags as i32) >= 0 && data != 0 {
            let room = r32(s + 0x50);
            if room as u64 * 12 <= 0x100 {
                call!(0x25f5e0, img(0x3014380), data, room.wrapping_mul(12));
                w64(s + 0x58, 0);
                w32(s + 0x50, 0);
            }
        }
        for i in 0..r32(this + 0x180) {
            let item = r64(this + 0x190) + i as u64 * 12;
            let pair = r64(item);
            let third = r32(item + 8);
            w64(s + 0x60, pair);
            w32(s + 0x70, pair as u32);
            w32(s + 0x74, (pair >> 32) as u32);
            let count = r32(s + 0x48);
            let room = r32(s + 0x50);
            let mut data = r64(s + 0x58);
            if count >= room && count.wrapping_add(1) > room {
                let flags = r32(s + 0x54);
                let more = count.wrapping_sub(room).wrapping_add(1).max(flags & 0x7fff_ffff);
                let wanted = more.wrapping_add(room);
                data = if flags as i32 >= 0 {
                    call!(0x24bce0, img(0x3014380), data, room.wrapping_mul(12), wanted.wrapping_mul(12))
                } else {
                    call!(0x280320, data, wanted.wrapping_mul(12) as u64, 1u64)
                };
                w32(s + 0x50, r32(s + 0x50).wrapping_add(more));
                w64(s + 0x58, data);
            }
            let count = r32(s + 0x48).wrapping_add(1);
            w32(s + 0x48, count);
            let at = data.wrapping_add((count as u64 * 3) * 4);
            w64(at - 0xc, r64(s + 0x70));
            w32(at - 4, third);
        }
    }
    call!(0x117b860, r64(img(0x37ec8c8)), s, 1u8);
    let colour = r128(this + 0x90);
    let block = f.at(-0x38);
    w8(f.at(-0x24), (r32(this + 0x17c) != 0) as u8);
    let renderer = r64(img(0x37ec8c8));
    w128(block + 4, colour);
    w32(block, 8);
    let (first, second) = (r128(block), r32(block + 0x10));
    let third = r32(block + 0x14);
    w128(renderer + 0x160, first);
    w32(renderer + 0x170, second);
    w32(renderer + 0x174, third);
    w32(renderer + 0x178, r32(this + 0xa0));
    w32(renderer + 0x17c, r32(this + 0xa4));
    w64(renderer + 0x180, r32(this + 0xa8) as u64 | (r32(this + 0xac) as u64) << 32);
    call!(0x11ac720, s + 0x48)
});

/// Gives slot `slot` the choice `value`: checks it, records it against the step it belongs to and drops the later
/// choices that no longer apply; 1 when it was taken.
port!(0xb10650, choose(slot: u8, value: u32) -> u64 {
    let f = Frame::exact(0x98);
    let table = img(0x3677a30);
    let mine = table + ((slot as u64) << 7);
    let extra = if slot < 0x10 { r32(table + slot as u64 * 4 + 0x800) } else { 0 };
    let hero = call!(0x9d4f40, slot, 0u64);
    if hero == 0 { return 0; }
    if call!(u8; 0xb0e7a0, hero + 0x50, mine, extra as u64, value as u64) == 0 { return 0; }
    let step = f.at(-0x78);
    call!(0x615700, step);
    let mut taken = 0u64;
    'work: {
        let hero = call!(0x9d4f40, slot, 0u64);
        if hero == 0 { break 'work; }
        let (handle, name) = (f.at(0x18), f.at(8));
        w64(handle, 0x10);
        w8(name, 0x10);
        call!(0x201e5c0, handle, hero + 0x50, name, 0u8);
        let h = r64(handle);
        let list = h & !0x1f;
        if list == 0 { break 'work; }
        if r32(list + 0x500) <= value {
            release(h);
            break 'work;
        }
        call!(0x50c330, step, ((value as u64) << 6).wrapping_add(r64(list + 0x510)));
        release(r64(handle));
        let index = r32(step + 8);
        let at = table + (index as u64 + ((slot as u64) << 5)) * 4;
        if r32(at) == value { break 'work; }
        let hero = call!(0x9d4f40, slot, 0u64);
        if hero == 0 { break 'work; }
        w32(at, value);
        call!(0x94b040, slot, value);
        let mut later = index.wrapping_add(1);
        while later < 0x20 {
            let other = table + (later as u64 + ((slot as u64) << 5)) * 4;
            if call!(u8; 0xb10150, hero + 0x50, mine, r32(other)) == 0 {
                call!(0xb0ebb0, slot, later);
                break;
            }
            later += 1;
        }
        taken = 1;
    }
    let mut count = r32(step + 0x28);
    if count != 0 {
        let mut at = r64(step + 0x38) + 0x10;
        while count != 0 {
            let owned = r64(at);
            count -= 1;
            if owned != 0 {
                call!(0x280220, owned, 0u64);
                w64(at, 0);
            }
            at += 0x18;
        }
    }
    if r64(step + 0x38) != 0 {
        call!(0x280220, r64(step + 0x38), 0u64);
        w64(step + 0x38, 0);
    }
    if r64(step + 0x20) != 0 { call!(0x280220, r64(step + 0x20), 0u64); }
    taken
});

/// Handles one message of the view controller whose listener part is at `this`; 0 when it was taken.
port!(0x74ddb0, handle_view_message(this: u64, message: u64, kind: u64) -> u64 {
    let f = Frame::exact(0x38);
    let (out, q) = (f.at(0x20), f.at(-0x18));
    let owner = this.wrapping_sub(0x10);
    // two sealed 64-bit handles of the controller
    let unseal = |at: u64| {
        let low = r32(at).wrapping_sub(r32(img(0x32c56b4))).wrapping_add(0x24f8_3ddb);
        let high = r32(at + 4).wrapping_add(r32(img(0x32c2528)));
        (high as u64) << 32 | low as u64
    };
    let current = || {
        let low = r32(img(0x3a95778)).wrapping_add(r32(img(0x32c1e70)));
        let high = r32(img(0x3a9577c)).wrapping_sub(r32(img(0x32c3d78)));
        w32(q, low);
        w32(q + 4, high);
        r64(q)
    };
    match kind as u32 {
        0 => {
            if call!(u8; 0x761130) != 0 { return 0; }
            w8(this + 0xcab0, 0);
            let sealed = unseal(this + 0xca90);
            w64(out, sealed);
            call!(0x6eb890, sealed);
            call!(0x6eb890, r64(this + 0xc910));
            if (r32(this + 0xc900) >> 1) & 1 != 0 { call!(0x749430, owner); }
            call!(0x748750, owner);
        }
        1 => {
            if r8(message + 0x18) != call!(u8; 0x657ee0) { return 1; }
            call!(0x753040, owner);
        }
        2 => {
            call!(0x753040, owner);
            let player = call!(u8; 0x657ee0);
            call!(0x6a4e60, (player as u64 * 0xbb8).wrapping_add(0x1d8).wrapping_add(owner));
            call!(0x6cd750);
        }
        3 | 4 => {
            let sealed = unseal(this + 0xca90);
            w64(out, sealed);
            if sealed != 0 { call!(0x6e69d0, sealed, 0u64, 0u64, 1u8); }
            let view = r64(this + 0xc910);
            if view != 0 { call!(0x6e69d0, view, 0u64, 0u64, 1u8); }
        }
        5 | 6 | 7 => { call!(0x753040, owner); }
        8 => {
            let sealed = unseal(this + 0xca90);
            w64(out, sealed);
            if sealed != 0 { call!(0x6e0f40, sealed, r8(img(0x3002861)) as u64); }
        }
        9 => {
            w32(owner + 0xc910, r32(owner + 0xc910) | 0x80);
            let holder = call!(0x143ce00, owner);
            if holder != 0 { w32(holder + 0x1d0, r32(holder + 0x1d0) | 2); }
            call!(0x1424cf0, current());
            w64(out, 0);
            call!(0x292790, out);
            call!(0x752f00, owner, out);
            call!(0x748750, owner);
            let sealed = unseal(owner + 0xcaa0);
            w64(q, sealed);
            if sealed != 0 { call!(0x6e0e30, sealed, 1u8); }
        }
        10 => {
            let flags = r32(owner + 0xc910);
            if (flags >> 7) & 1 == 0 { return 1; }
            w32(owner + 0xc910, flags & !0x80);
            let holder = call!(0x143ce00, owner);
            if holder != 0 { w32(holder + 0x1d0, r32(holder + 0x1d0) & !2); }
            if call!(0x1422250, current()) == owner { call!(0x1424cf0, current()); }
            w64(out, 0);
            call!(0x292790, out);
            call!(0x752f00, owner, out);
            let sealed = unseal(owner + 0xcaa0);
            w64(q, sealed);
            if sealed != 0 { call!(0x6e0e30, sealed, 0u8); }
        }
        11 => return call!(0x74d570, owner, message, kind, img(0x74e1af)),
        _ => return call!(0x14411c0, this),
    }
    0
});

/// Writes the stored form of a placement to `out`: position (in units) and unit rotation from the raw integers, the
/// position sealed, the whole handed to 0x1abe6d0 for `visual`. `packed` receives the sealed words.
unsafe fn send_placement(visual: u64, out: u64, packed: u64, at: [u32; 3], raw: [u32; 4]) -> u64 {
    let scale = rd::<f32>(img(0x264262c));
    let (x, y, z) = (at[0] as i32 as f32 * scale, at[1] as i32 as f32 * scale, at[2] as i32 as f32 * scale);
    let q = [raw[0] as i32 as f32, raw[1] as i32 as f32, raw[2] as i32 as f32, raw[3] as i32 as f32];
    let length = ((q[1] * q[1] + q[0] * q[0]) + q[2] * q[2] + q[3] * q[3]) * rd::<f32>(img(0x2649f94));
    let inverse = rd::<f32>(img(0x263ffc8)) / length.sqrt();
    let rotation = q.map(|v| v * scale * inverse);
    let (first, second, third) = encode_position(x, y, z);
    w32(packed + 4, second);
    w32(packed, first);
    w32(packed + 8, third);
    for k in 0..4 { wr::<f32>(packed + 0xc + k as u64 * 4, rotation[k]); }
    call!(0x1a282e0, out, packed, 0xcu64);
    for k in 0..4 { wr::<f32>(out + 0xc + k as u64 * 4, rotation[k]); }
    call!(0x1abe6d0, visual, out, 1u8)
}

/// Brings the placement, facing and attachment of an actor up to date and pushes it to its visual object.
port!(0xa22f90, refresh_actor(actor: u64) -> u64 {
    let f = Frame::exact(0x128);
    if r64(actor + 8) != 0 { return f.at(0); }
    let data = || r64(actor + 0x50);
    let ground = || {
        let found = call!(u8; 0x63d5c0, data() + 0x238);
        if r64(actor + 8) == 0 {
            w8(data() + 0x13c, found);
            w8(data() + 0x13d, 0x10);
        }
    };
    let first = data();
    let bits = r16(first + 0x258);
    if bits & 0x30 == 0 {
        w16(first + 0x258, bits & 0xfffd);
        let d = data();
        w16(d + 0x258, r16(d + 0x258) & 0xfff7);
        let d = data();
        w16(d + 0x258, r16(d + 0x258) & 0xfffe);
        call!(0x751930, data() + 0x238, first + 0x290);
        if r8(data() + 0x13c) == 0x10 { ground(); }
    }
    if r8(data() + 0x13c) == 0x10 { ground(); }
    let link = data() + 0x288;
    let flags = r8(link + 0x20);
    if (flags >> 6) & 1 == 0 { return (flags >> 6) as u64; }
    let found = call!(0x63f2d0, link);
    if found == 0 { return 0; }
    let mut target = found;
    if r32(found + 0x2c).wrapping_sub(1) <= 0xffff_fffd { target = call!(0x63d630, found + 0x2c); }
    if r64(actor + 8) == 0 {
        call!(0x63ef50, data() + 0x210, if target != 0 { target } else { found });
        let d = data();
        w16(d + 0x230, r16(d + 0x230) & 0xfffd);
        let d = data();
        w16(d + 0x230, r16(d + 0x230) & 0xfff7);
        call!(0x63f170, data() + 0x210);
        let d = data();
        w16(d + 0x230, r16(d + 0x230) & 0xfffe);
    }
    call!(0xa22850, actor, found, 0u8);
    let turn = r8(found + 0x14e) & 0x10;
    let d = data();
    let bits = r32(d + 0x120);
    w32(d + 0x120, if turn != 0 { bits | 0x10 } else { bits & !0x10 });
    let d = data();
    if r64(d + 0x148) == 0 { return d; }
    call!(0x1abe7b0, r64(d + 0x148), found);
    let query = f.at(-0xb8);
    call!(0x5f84d0, query);
    w32(query + 8, 2);
    let area = f.at(-0x108);
    let place = call!(0xa20a50, actor, area, query);
    let position = f.at(-0xf8);
    w64(position, r64(place));
    let height = r32(place + 8);
    let parent = call!(0x828fd0, actor, query);
    if parent != 0 {
        let index = call!(0x8297f0, r32(query + 8));
        let joint = call!(0xa20300, parent, index as u32);
        let angle = call!(0x63d6a0, joint, f.at(8));
        let half = (i32r(angle) / 2) as u32;
        let scaled = half << 0x11;
        let sine = (call!(u32; 0x30d980, scaled) as i32) >> 0x12;
        let sign = scaled as i32 >> 31;
        let shifted = half.wrapping_add(0x2000) << 0x11;
        let cosine = (call!(u32; 0x30d980, shifted) as i32) >> 0x12;
        let top = shifted as i32 >> 31;
        w32(f.at(-0x100), (sine ^ sign).wrapping_sub(sign) as u32);
        w32(f.at(-0xfc), (cosine ^ top).wrapping_sub(top) as u32);
    } else {
        w32(f.at(-0xfc), 0x1000);
        w32(f.at(-0x100), 0);
    }
    w64(area, 0);
    w128(f.at(-0xec), r128(area));
    let visual = r64(data() + 0x148);
    let flags = r32(img(0x3008804));
    if flags & 1 == 0 {
        w32(img(0x3008804), flags | 1);
        w32(img(0x30087f8), 0);
        w64(img(0x30087fc), u64::MAX);
    }
    let at = [r32(position), r32(position + 4), height];
    let raw = [r32(f.at(-0xec)), r32(f.at(-0xe8)), r32(f.at(-0xe4)), r32(f.at(-0xe0))];
    wr::<f32>(area, at[0] as i32 as f32 * rd::<f32>(img(0x264262c)));
    wr::<f32>(area + 4, at[1] as i32 as f32 * rd::<f32>(img(0x264262c)));
    wr::<f32>(area + 8, at[2] as i32 as f32 * rd::<f32>(img(0x264262c)));
    let out = position;
    let packed = f.at(-0xd8);
    let mut result = send_placement(visual, out, packed, at, raw);
    w128(f.at(-0xec), r128(out + 0xc));
    for slot in [-0x70, -0x80, -0xa8, -0xb8] {
        let owned = r64(f.at(slot));
        if owned != 0 { result = call!(0x336220, r64(img(0x3388b18)) + 0x8d8, owned); }
    }
    result
});

/// The integer normalizer shared by the vector routines: `root` is the reduced squared length in [2^28, 2^30], the
/// vector at `out` is the already shifted one. Refines the root bit by bit while scaling the vector along, twice over.
unsafe fn refine_root<const N: usize>(out: u64, mut root: u32) -> u32 {
    let mut step = [0u32; N];
    for k in 0..N { step[k] = r32(out + k as u64 * 4); }
    let mut rest = 0x4000_0000u32.wrapping_sub(root);
    let mut bit = root;
    for _ in 0..2 {
        for i in 0..8 {
            if i % 2 == 0 {
                for k in 0..N {
                    let at = out + k as u64 * 4;
                    w32(at, r32(at).wrapping_mul(2));
                }
            } else {
                for k in 0..N { step[k] = (step[k] as i32 >> 1) as u32; }
            }
            rest = rest.wrapping_mul(2);
            bit >>= 1;
            let need = bit.wrapping_add(root.wrapping_mul(2));
            if need <= rest {
                for k in 0..N {
                    let at = out + k as u64 * 4;
                    w32(at, r32(at).wrapping_add(step[k]));
                }
                rest -= need;
                root = root.wrapping_add(bit);
            }
        }
    }
    root
}

/// Normalizes the integer vector at `vector` to length 4096 in place and returns its length.
unsafe fn normalize_integer<const N: usize>(vector: u64) -> u64 {
    let mut values = [0i32; N];
    let mut square = 0u64;
    for k in 0..N {
        values[k] = i32r(vector + k as u64 * 4);
        square = square.wrapping_add((values[k] as i64 * values[k] as i64) as u64);
    }
    let (length_bit, length_shift);
    let root;
    if square > 0x4000_0000 {
        let mut shift = 0u32;
        let mut reduced = square;
        while reduced > 0x4000_0000 { shift += 1; reduced >>= 2; }
        for k in 0..N { w32(vector + k as u64 * 4, (values[k] >> (shift & 31)) as u32); }
        root = refine_root::<N>(vector, reduced as u32);
        length_bit = 0xeu32.wrapping_sub(shift);
        length_shift = 0xfu32.wrapping_sub(shift);
    } else {
        let mut reduced = square as u32;
        if reduced == 0 { return 0; }
        let mut shift = 0u32;
        while reduced <= 0x1000_0000 { reduced = reduced.wrapping_mul(4); shift += 1; }
        for k in 0..N { w32(vector + k as u64 * 4, (values[k] as u32).wrapping_shl(shift)); }
        root = refine_root::<N>(vector, reduced);
        length_bit = shift + 0xe;
        length_shift = shift + 0xf;
    }
    let length = 1u32.wrapping_shl(length_bit).wrapping_add(root);
    for k in 0..N {
        let at = vector + k as u64 * 4;
        w32(at, (r32(at).wrapping_add(0x400) as i32 >> 0xb) as u32);
    }
    length.wrapping_shr(length_shift) as u64
}

port!(0x30c740, normalize2(vector: u64) -> u64 { normalize_integer::<2>(vector) });

port!(0x30cb10, normalize3(vector: u64) -> u64 { normalize_integer::<3>(vector) });

port!(0x30cfb0, normalize4(vector: u64) -> u64 { normalize_integer::<4>(vector) });

/// Handles one input message of the talent bar whose listener part is at `this`; 0 when it was taken.
port!(0x8ab9e0, handle_talent_message(this: u64, message: u64, kind: u32) -> u64 {
    let panel = this.wrapping_sub(0x10);
    let refresh = || {
        let player = call!(u8; 0x657ee0);
        let on = call!(u8; 0xa07030, player, 0x1bu32) != 0 && call!(u8; 0x657970) == 0;
        callp!({ r64(r64(panel) + 0x40) }, panel, on as u8);
    };
    match kind {
        0 => {
            let hero = r64(message + 0x40);
            if hero == 0 { return 1; }
            let player = r8(hero + 0x218);
            let allowed = call!(u32; 0x26a3e0, this, message) != 3;
            match r16(message + 0x24) {
                1 => {
                    call!(0x66c6e0, 5u64, 1u64);
                    if player >= 0xa { return 1; }
                    return call!(0x8abdb0, panel, player);
                }
                2 => {
                    if !allowed { return 1; }
                    return call!(0x8ab200, panel, player, ((r32(message + 0x2c) >> 2) & 1) | 2);
                }
                4 => {
                    if !allowed { return 1; }
                    let which = (r32(message + 0x2c) >> 2) & 1;
                    call!(0x66c6e0, 3u64, 1u64);
                    return call!(0x8ab200, panel, player, which);
                }
                _ => return 1,
            }
        }
        1 => {
            if r32(message + 0x10) != 0x18 { return 1; }
            if call!(u8; 0x143f9c0, panel, 1u8) == 0 { return 1; }
            if callp!(u8; { r64(r64(panel) + 0x48) }, panel, 1u8) == 0 { return 1; }
            if r8(r64(img(0x338b2e8)) + 0x1d0) & 0x20 != 0 { return 1; }
            let code = r32(message + 0x20);
            let offset = code.wrapping_sub(0x45);
            if offset > 0x31 { return 1; }
            let (choice, column) = match offset {
                0..=9 => ((code as u8).wrapping_sub(0x45), 2u32),
                10..=19 => ((code as u8).wrapping_sub(0x4f), 3),
                20..=29 => {
                    call!(0x66c6e0, 4u64, 1u64);
                    (r8(message + 0x20).wrapping_sub(0x59), 0)
                }
                30..=39 => {
                    call!(0x66c6e0, 4u64, 1u64);
                    (r8(message + 0x20).wrapping_sub(0x63), 1)
                }
                _ => {
                    call!(0x66c6e0, 6u64, 1u64);
                    (r8(message + 0x20).wrapping_sub(0x6d), 4)
                }
            };
            if choice == 0xff { return 1; }
            let count = r32(panel + 0x130);
            if choice as u32 <= count {
                let k = if choice != 0 { choice - 1 } else { (count as u8).wrapping_sub(1) };
                let button = r64(r64(panel + 0x140) + k as u64 * 8);
                if column == 4 {
                    if call!(u8; 0x143f9c0, button, 1u8) == 0 { return 1; }
                    if r8(button + 0x234) & 1 != 0 { return 1; }
                }
                call!(0x1487350, button, 0u32);
            }
            return call!(0x8ab200, panel, choice, column);
        }
        2 => {
            if r32(message + 0x20) != 0x1b || r8(message + 0x18) != call!(u8; 0x657ee0) { return 1; }
            refresh();
        }
        3 | 6 | 7 => refresh(),
        4 | 5 => {
            let on = call!(u8; 0x761130);
            callp!({ r64(r64(panel) + 0x50) }, panel, on);
        }
        8 => {
            w8(this + 0x138, 0xff);
            w32(this + 0x13c, 0);
        }
        _ => return call!(0x14411c0, this),
    }
    0
});

/// Adds up into `sums` (+0x10 amount, +0x15 flag) the modifiers of one of its two tables that hold for `subject`.
port!(0xc1f6c0, sum_modifiers(subject: u64, sums: u64) -> u64 {
    let f = Frame::exact(0xa8);
    w64(f.at(8), subject);
    let table = if r8(sums + 0x14) != 0 { r64(sums) } else { r64(sums + 8) };
    let mut count = r32(table + 0x4c);
    let mut index = 0u32;
    let mut word = 0u32;
    let mut low = 0u32;
    let mut found = false;
    let mut result = 0u64;
    while index < count {
        let offset = index & 0x1f;
        word = if offset == 0 { r32(r64(table + 0x58) + (index >> 5) as u64 * 4) } else { word ^ (1u32 << low) };
        if word == 0 {
            let skip = 0x20 - offset;
            index = index.wrapping_add(skip);
            // a gap before the first item returns the empty word, a gap after one the distance skipped
            result = if found { skip as u64 } else { 0 };
            if index >= count { break; }
            continue;
        }
        found = true;
        low = word.trailing_zeros();
        index = index.wrapping_add(low.wrapping_sub(offset));
        let per_page = r32(table);
        let page = r64(table + 0x50) + (index / per_page) as u64 * 8;
        let base = r64(page);
        w64(f.at(0x10), base);
        let item = ((index % per_page) as u64).wrapping_mul(r64(table + 0x18)).wrapping_add(base);
        let mut rejected = false;
        if r64(item + 0x1c) != 0 && call!(u8; 0x5f20d0, item + 0x1c) == 0 {
            let probe = f.at(-0x78);
            call!(0xa24540, probe, r64(f.at(8)));
            w8(probe + 0x10, r8(probe + 0x10) | 6);
            let answer = call!(0xa256e0, f.at(-0x58), item + 0x1c, probe);
            let owned = r64(probe + 8);
            rejected = r32(answer) != 0;
            if owned != 0 {
                call!(0x646570, owned);
                call!(0x1a21c20, owned);
            }
            call!(0x9b30b0, probe, 0u64);
            result = call!(0x9b2ea0, probe);
        }
        if !rejected {
            if r64(item + 0x24) != 0 && call!(u8; 0x5f0fd0, item + 0x24) == 0 {
                let holder = f.at(-0x88);
                let answer = f.at(-0x78);
                call!(0x9b2d80, holder, r64(f.at(8)), 1u8);
                w64(holder + 8, 0);
                call!(0xa85410, answer, holder, item + 0x24);
                if r32(answer) == 0 {
                    if r8(sums + 0x16) != 0 { w32(sums + 0x10, r32(sums + 0x10).wrapping_add(r32(holder + 8))); }
                    w32(sums + 0x10, r32(sums + 0x10).wrapping_add(r32(holder + 0xc)));
                }
                call!(0x9b30b0, holder, 0u64);
                call!(0x9b2ea0, holder);
            }
            let amount = r32(item + 0x2c);
            w32(sums + 0x10, r32(sums + 0x10).wrapping_add(amount));
            let flag = (r8(item + 0x30) != 0) as u8;
            w8(sums + 0x15, r8(sums + 0x15) | flag);
            result = (amount & !0xff) as u64 | flag as u64;
        }
        count = r32(table + 0x4c);
        index = index.wrapping_add(1);
    }
    result
});

/// Files a report's text in its "seen" set, logs "context: text" through the hook when asked, and emits it.
port!(0x2f7c20, flush_report(report: u64) -> u64 {
    let f = Frame::exact(0x128);
    // a counted string: length << 2, flags, then the characters or a pointer to them
    let chars = |s: u64| if (r32(s + 4) >> 1) & 1 != 0 { r64(s + 8) } else { s + 8 };
    let text = r64(report + 8);
    let length = r32(text);
    if length < 4 { return f.at(0); }
    let flags = r32(report + 0x18);
    let (copy, view, hash_at) = (f.at(-0xf8), f.at(-0xe0), f.at(-0xe8));
    if (flags >> 3) & 1 != 0 {
        w64(view, chars(text));
        w64(view + 8, (length >> 2) as u64);
        call!(0x280ec0, copy, r64(view), (length >> 2) as u64, view);
        w32(hash_at, 0);
        let hash = call!(0x2d2f90, r64(view), r32(view + 8) as u64, 0x1827_3645u64) as u32;
        let set = r64(report + 0x10);
        w32(hash_at, hash);
        if call!(0x2f8530, set, hash as u64, copy) != 0 {
            let kind = r32(copy + 4) & 3;
            if kind != 3 { return kind as u64; }
            return call!(0x280220, r64(copy + 8), 0u64);
        }
        let item = call!(0x136f010, 0x20u64);
        let offset = if item != 0 {
            call!(0x280ca0, item, copy);
            w32(item + 0x10, r32(hash_at));
            w64(item + 0x18, 0);
            w64(img(0x2f2fa50), 0x18);
            0x18
        } else {
            r64(img(0x2f2fa50))
        };
        let set = r64(report + 0x10);
        let link = offset.wrapping_add(item);
        let mut buckets = r32(set + 8);
        if buckets == 0 {
            let stack = f.at(-0x108);
            w32(stack, 0x10);
            call!(0x2f8390, set + 8, 0u32, 0u64, 0u64, r64(stack));
            buckets = r32(set + 8);
        }
        let hash = r32(item + 0x10);
        let mut index = buckets.wrapping_sub(1) & hash;
        if r32(set + 0x14) & 0x7fff_ffff != 0 && buckets < 0x1000 {
            let head = r64(r64(set + 0x18) + index as u64 * 8);
            let mut node = if head != 0 { r64(head) & !1 } else { 0 };
            let mut chain = 0u32;
            while node != 0 {
                chain += 1;
                if r8(node) & 1 != 0 { break; }
                node = r64(node);
            }
            let bits = if buckets != 0 { 32 - buckets.leading_zeros() } else { 0 };
            if chain > bits + 3 {
                call!(0x2f8150, set, buckets.wrapping_mul(2));
                buckets = r32(set + 8);
                index = buckets.wrapping_sub(1) & hash;
            }
        }
        let slot = r64(set + 0x18) + index as u64 * 8;
        let first = r64(slot);
        if first != 0 {
            w64(link, r64(first) & !1);
            w64(r64(slot), link | 1);
        } else {
            w64(slot, link);
            w64(link, link | 1);
        }
        w32(set + 0x20, r32(set + 0x20).wrapping_add(1));
        if r32(copy + 4) & 3 == 3 { call!(0x280220, r64(copy + 8), 0u64); }
    }
    if (r32(report + 0x18) >> 1) & 1 != 0 {
        let (message, part) = (f.at(-0xb8), f.at(-0xd0));
        call!(0x280b70, message, 0x80u64, 1u32);
        // the context name is a counted string at +0x48 of the report's owner
        let owner = r64(report);
        w64(view, chars(owner + 0x48));
        w64(view + 8, (r32(owner + 0x48) >> 2) as u64);
        call!(0x2819e0, message, view);
        w64(part + 8, 2);
        w64(part, img(0x2645068));
        call!(0x2819e0, message, part);
        let text = r64(report + 8);
        w64(copy, chars(text));
        w64(copy + 8, (r32(text) >> 2) as u64);
        call!(0x2819e0, message, copy);
        let owner = r64(report);
        let state = r32(message + 4);
        let data = if (state >> 1) & 1 != 0 { r64(message + 8) } else { message + 8 };
        w64(copy, data);
        w64(copy + 8, (r32(message) >> 2) as u64);
        let name = chars(owner + 0x48);
        w64(part + 8, (r32(owner + 0x48) >> 2) as u64);
        let hook = r64(img(0x3365ec8));
        w64(part, name);
        if hook != 0 { callp!(hook, part, copy, report + 0x18); }
        let state = r32(message + 4);
        if state & 2 != 0 && state & 1 != 0 { call!(0x280220, r64(message + 8), 0u64); }
    }
    let text = r64(report + 8);
    w64(copy, chars(text));
    w64(copy + 8, (r32(text) >> 2) as u64);
    call!(0x2a3110, r64(report), copy, 1u8);
    call!(0x281fa0, r64(report + 8))
});

/// Releases a resource request: logs it, moves its bytes out of the owner's live counters and the global totals, and
/// takes the request off its lists.
port!(0x2b7370, release_request(request: u64) {
    let f = Frame::exact(0x108);
    let state = r32(request + 0x300) as i32;
    let how = img(if state == 5 { 0x2645438 } else if state == 6 { 0x2645440 } else { 0x2645448 });
    // two counted strings of the request: name and source
    let (name, source) = (f.at(-0xb8), f.at(-0xa0));
    for (to, length, flags, chars) in [(name, 0x180, 0x184, 0x188), (source, 0x60, 0x64, 0x68)] {
        let at = request + chars;
        w64(to, if (r32(request + flags) >> 1) & 1 != 0 { r64(at) } else { at });
        w32(to + 8, r32(request + length) >> 2);
        w64(to + 0xc, u64::MAX);
        w32(to + 0x14, u32::MAX);
    }
    let pair = f.at(8);
    w32(pair + 8, r32(request + 0x58));
    let version = ((r8(request + 0x2d8) as i8 as i32 as u32) << 0x18) | (r8(request + 0x2d9) as u32) << 0x10
        | r16(request + 0x2da) as u32;
    call!(0x2dfcc0, pair);
    if call!(u8; 0x2dfea0) != 0 {
        let log = call!(0x2dfcf0, pair, r32(pair + 8), version, r64(request + 0x2c8), r64(request + 0x2d0),
                        request + 0x2a0, r64(request + 0x2f8), source, name);
        let (prefix, reason) = (f.at(-0x88), f.at(-0x78));
        w64(prefix + 8, 0x12);
        w64(prefix, img(0x2645458));
        call!(0x2819e0, log, prefix);
        w64(reason, how);
        let mut length = 0u64;
        while r8(how + length) != 0 { length += 1; }
        w64(reason + 8, length);
        call!(0x2819e0, log, reason);
    }
    call!(0x2dfce0);
    let bytes = r64(request + 0x308).wrapping_sub(r64(request + 0x310));
    let stats = r64(request + 0x2e0);
    if stats != 0 {
        let take = |to: u64| {
            w64(stats + 0x28, r64(stats + 0x28).wrapping_sub(bytes));
            w64(stats + to, r64(stats + to).wrapping_add(bytes));
        };
        let count = |to: u64| {
            w32(stats + 0x14, r32(stats + 0x14).wrapping_sub(1));
            w32(stats + to, r32(stats + to).wrapping_add(1));
        };
        match state {
            6 => {
                if r32(stats + 0x88) < 4 && r32(request + 0x340) & 0xffff_fffc != 0 {
                    call!(0x2730b0, stats + 0x88, request + 0x340);
                    let message = f.at(-0x68);
                    let at = request + 0x320;
                    w64(message, if (r32(request + 0x31c) >> 1) & 1 != 0 { r64(at) } else { at });
                    w64(message + 8, (r32(request + 0x318) >> 2) as u64);
                    call!(0x282620, stats + 0x60, message);
                }
                take(0x30);
                count(0x18);
            }
            2..=4 => take(0x48),
            5 => { take(0x48); count(0x20); }
            7 => { take(0x38); count(0x1c); }
            _ => {}
        }
        if r8(request + 0x305) != 0 {
            w64(stats + 0x28, r64(stats + 0x28).wrapping_sub(r64(request + 0x2d0)));
            w32(stats + 0x10, r32(stats + 0x10).wrapping_sub(1));
        }
        let previous = r64(request + 0x40);
        if previous != 0 {
            if previous & 1 != 0 && r8(request + 0x48) & 1 != 0 {
                w64((previous & !3) + 8, 0);
                w64(previous & !3, 0);
            } else {
                w64((previous & !3) + 8, r64(request + 0x48));
                w64(r64(request + 0x48) & !3, r64(request + 0x40));
            }
            w64(request + 0x48, 0);
            w64(request + 0x40, 0);
        }
        let owner = r64(request + 0x2e0);
        if owner != 0 { callp!({ r64(r64(owner) + 0x18) }, owner); }
        w64(request + 0x2e0, 0);
    }
    w64(img(0x307e4a8), r64(img(0x307e4a8)).wrapping_sub(bytes));
    let (number, total) = match state {
        5 => (0x307e4a4, 0x307e4b0),
        7 => (0x307e4b8, 0x307e4c0),
        _ => (0x307e4bc, 0x307e4c8),
    };
    w32(img(number), r32(img(number)).wrapping_add(1));
    w64(img(total), r64(img(total)).wrapping_add(bytes));
    let blank = f.at(-0x58);
    w64(blank + 0x10, 0);
    w64(blank, 0);
    w64(blank + 8, 0);
    let first = r128(blank);
    w8(blank + 0x18, 0xff);
    let second = r128(blank + 0x10);
    w128(request + 0x2a0, first);
    w128(request + 0x2b0, second);
    callp!({ r64(r64(request) + 0x18) }, request);
});

/// The number a requirement amounts to: the largest of its sources, scaled and adjusted, at least 0; written to `out`.
/// `invalid` is set when the source's limit is unbounded.
port!(0x80a400, required_count(this: u64, out: u64, invalid: u64, a4: u64) -> u64 {
    let _ = a4;
    if r32(this + 0x14) == 0 || (r32(this + 0x10) >> 9) & 1 == 0 {
        w32(out, 0);
        return out;
    }
    let f = Frame::exact(0x98);
    let mut amount = 0u32;
    w8(invalid, 0);
    if call!(u8; 0x68d650, this + 0x40) != 0 {
        let (key, size, slot, name, kept) = (f.at(-0x58), f.at(-0x64), f.at(-0x60), f.at(8), f.at(0x20));
        w64(key, r64(this + 0x60));
        let each = call!(0x68ed40, this + 0x40) as u32;
        w32(size, each);
        w64(slot, 0x10);
        w8(name, 0x10);
        call!(0x201bf70, slot, key, name, 0u8);
        amount = each;
        if r64(slot) & !0x1f != 0 {
            let table = call!(0x1eef4f0, slot);
            let k = r16(this + 0xc8) as u32;
            if k < r32(table) {
                let mut limit = r32(r64(table + 0x10) + k as u64 * 0xc0 + 0x10);
                if limit == 0 { limit = r32(handle_object(slot) + 0x148); }
                if limit != u32::MAX {
                    amount = amount.wrapping_mul(limit + 1);
                    w32(size, amount);
                } else {
                    w8(invalid, 1);
                }
            }
        }
        w32(kept, amount);
        let h = r64(slot);
        if h >= 0x20 {
            release(h);
            amount = r32(kept);
        }
    }
    let mut flags = r32(this + 0xd0);
    if (flags >> 5) & 1 != 0 {
        let mut data = 0u64;
        if (flags >> 1) & 1 != 0 {
            let link = this + 0x130;
            if (r8(link + 0x20) >> 6) & 1 != 0 {
                let found = call!(0x63f2d0, link);
                flags = r8(this + 0xd0) as u32;
                if found != 0 { data = r64(r64(found + 0x210) + 0x260); }
            }
            if data != 0 { data = r64(data + 0x6f0); }
        }
        if flags & 1 != 0 {
            let holder = call!(0x1a9a3c0, this + 0x128);
            let found = call!(0x1adba80, holder, 0u32);
            data = if found != 0 { r64(found + 0x6f0) } else { 0 };
        }
        if data != 0 {
            let rule = r64(data + 0x538);
            let value = if rule != 0 {
                call!(0x11d64a0, rule, r32(this + 0xf8), r32(this + 0xfc)) as u32
            } else {
                0
            };
            amount = amount.max(value);
        }
    }
    if (r32(this + 0xd0) >> 9) & 1 != 0 {
        let player = call!(0x650550, r64(img(0x338b2e8)), r32(this + 0x2b0));
        if player != 0 {
            let value = f.at(-0x68);
            w32(value, 0);
            // counted strings: length << 2, flags, characters or a pointer to them
            let view = |from: u64, to: u64| {
                let owner = r64(from);
                let s = if owner != 0 { owner + 0x18 } else { img(0x2f2f7d0) };
                let chars = if (r32(s + 4) >> 1) & 1 != 0 { r64(s + 8) } else { s + 8 };
                w64(to + 8, (r32(s) >> 2) as u64);
                w64(to, chars);
            };
            let (first, second) = (f.at(-0x50), f.at(-0x40));
            view(this + 0xe8, first);
            view(this + 0xe0, second);
            if call!(u8; 0x7f8b40, player, second, first, value, this + 0xf0) != 0 {
                amount = amount.max(r32(value));
            }
        }
    }
    if (r32(this + 0xd0) >> 4) & 1 != 0 {
        let player = call!(0x650550, r64(img(0x338b2e8)), r32(this + 0x2b0));
        let special = player != 0 && (r32(player + 0x1d0) >> 2) & 1 != 0;
        let value = call!(0x147ce80, this + 0x190, special as u8) as u32;
        amount = amount.max(value);
    }
    let how = r32(this + 0x2e0);
    let mut result = h::cvttss2si32((amount as u64 as f32 * rd::<f32>(img(0x267233c))).to_bits());
    match how {
        1 => result = result.wrapping_add(r32(this + 0x2e4)),
        2 => result = result.wrapping_sub(r32(this + 0x2e4)),
        3 => result = r32(this + 0x2e4),
        _ => {}
    }
    w32(out, if (result as i32) >= 0 { result } else { 0 });
    out
});

/// Picks which of the object's four show bits applies to the local player's relation to it and passes it to
/// 0x1457c50.
port!(0x860dc0, update_shown(object: u64, context: u64) -> u64 {
    let bits = r8(object + 0x158);
    if (bits >> 7) & 1 == 0 || (bits >> 6) & 1 != 0 {
        return call!(0x1457c50, object, context & !0xff);
    }
    if (bits >> 4) & 1 == 0 { return call!(0x1457c50, object, (context & !0xff) | 1); }
    let found = call!(0x63d630, object + 0x15c);
    let relation = if found == 0 {
        u32::MAX
    } else {
        let player = call!(u8; 0x657ee0);
        call!(u32; 0x9df360, player, r8(found + 0x44))
    };
    let shown = match relation {
        0 => (r8(object + 0x158) >> 1) & 1,
        1 => (r8(object + 0x158) >> 2) & 1,
        3 => (r8(object + 0x158) >> 3) & 1,
        _ => 1,
    };
    call!(0x1457c50, object, shown)
});

/// Copies to `out` the string of the first item of the list at +0xc0 whose kind is `kind` (default string if none).
port!(0xc153c0, find_text_by_kind(this: u64, out: u64, kind: u32) -> u64 {
    let f = Frame::exact(0x98);
    let text = f.at(8);
    call!(0x9b2e40, text, 1u8);
    let head = this + 0xc0;
    let first = r64(head);
    let (at, mirror) = (f.at(-0x78), f.at(-0x48));
    w64(at, first);
    w64(at + 8, head);
    let mut left = if first == head { 0 } else { r16(this + 0xf2) as u64 };
    w64(f.at(-0x68), left);
    let hold = |node: u64| w32(node - 8, r32(node - 8).wrapping_add(1));
    // the list's holder sits 0x10 before the link; dropping its last reference destroys it
    let drop_ref = |node: u64| {
        let count = r32(node - 8).wrapping_sub(1);
        w32(node - 8, count);
        if count == 0 {
            let holder = node - 0x10;
            callp!(r64(r64(holder)), holder, 1u32);
        }
    };
    if left != 0 { hold(first); }
    w64(f.at(-0x38), r64(f.at(-0x68)));
    let mut snapshot = r128(at);
    w128(mirror, snapshot);
    if left != 0 {
        hold(first);
        left = r64(f.at(-0x38));
        let mut node = r64(mirror);
        let end = r64(mirror + 8);
        loop {
            if r8(node + 0x3d) as u32 == kind {
                call!(0x9b3010, text, node + 0x18);
                if left != 0 { drop_ref(node); }
                break;
            }
            let next = r64(node);
            w64(mirror, next);
            node = next;
            w128(at, snapshot);
            if next != end {
                left -= 1;
                if left != 0 { hold(next); }
            } else {
                left = 0;
            }
            drop_ref(r64(at));
            if left == 0 { break; }
            snapshot = r128(mirror);
        }
        drop_ref(first);
    }
    call!(0x9b2cd0, out, text, 1u8);
    call!(0x9b2ea0, text);
    out
});

/// Rebuilds the flags, icons and sections of the panel at `this` from the unit data its handle (+0x70) names, for the
/// unit of `source`.
port!(0xc157f0, rebuild_unit_panel(this: u64, source: u64) -> u64 {
    let f = Frame::exact(0x78);
    let slot = f.at(0x10);
    call!(0xa96540, this, source);
    let h = r64(this + 0x70);
    w64(slot, h & 0x1f);
    if h & !0x1f != 0 { hold(slot, r64(this + 0x70)); }
    let unit = r64((r64(source) & !1) + 0x50);
    let kind = call!(u8; 0x63f900, unit + 0x238);
    let name = f.at(8);
    w8(name, kind);
    call!(0x201da10, slot, name);
    w16(this + 0xf6, 0x1010);
    w64(this + 0xf8, 0);
    w32(this + 0x100, 0);
    let block = || r64(slot) & !0x1f;
    let object = || handle_object(slot);
    let mark = |at: u64, bits: u8| w8(this + at, r8(this + at) | bits);
    let set = |section: u32| { call!(0xa95750, this, section as u64, 1u8); };
    // a test structure counts when it is empty or 0x5f1510 rejects it
    let failing = |at: u64| r64(at) != 0 && call!(u8; 0x5f1510, at) == 0;
    let data = object();
    if r32(data + 0x1608) != 0 {
        let s = r64(data + 0x1610);
        let s = if s != 0 { s + 0x18 } else { img(0x2f2f7d0) };
        if r32(s) & 0xffff_fffc != 0 { mark(0x79, 4); }
    }
    let flags = r32(block() + 0x200);
    if flags & 1 != 0 { mark(0x79, 1); } else if (flags >> 1) & 1 != 0 { mark(0x79, 2); }
    if failing(block() + 0x278) { mark(0x78, 0x80); }
    if r32(block() + 0x280) != 0 || failing(block() + 0x2a8) { set(0xd); }
    if r32(block() + 0x1c0) != 0 || r32(block() + 0x1c4) != 0 { set(0xb); }
    if r32(block() + 0x300) != u32::MAX { set(0x12); }
    if (r32(block() + 0x200) >> 0xa) & 1 != 0 { set(0x21); }
    let data = object();
    if call!(u8; 0xc20e30, data + 0x1758) != 0 && call!(u8; 0xc20dc0, data + 0x1758) != 0 {
        call!(0xa95650, this, 7u64, 1u8);
        call!(0xa9bc50, this, 7u32, r8(object() + 0x1870));
    }
    let data = object();
    if call!(u8; 0xc20dd0, data + 0x15d8) != 0 && call!(u8; 0xc20d20, data + 0x15d8) != 0 {
        call!(0xa95650, this, 8u64, 1u8);
        call!(0xa9bc50, this, 8u32, r8(object() + 0x16f0));
        if call!(u8; 0xc20b40, object() + 0x15d8) != 0 { set(0xe); }
    }
    let p = object() + 0x18a0;
    let mut used = r32(p) != 0 || r32(p + 8) != 0 || r32(p + 0x290) != u32::MAX || r32(p + 0x294) != u32::MAX
        || r32(p + 0x298) != u32::MAX;
    if !used {
        let mut row = p + 0x20;
        let end = row + 0x270;
        'rows: while row != end {
            let mut cell = row;
            while cell != row + 0x60 {
                if r32(cell) != 0 || r32(cell + 8) != 0 {
                    used = true;
                    break 'rows;
                }
                cell += 0x20;
            }
            row += 0x68;
        }
    }
    if used { set(1); }
    if failing(block() + 0x1b0) { set(0x1d); }
    if failing(block() + 0x2d0) { set(0x1c); }
    if r32(block() + 0x2e0) != u32::MAX { call!(0xa95650, this, 0xfu64, 1u8); }
    call!(0xc1a830, this, r32(object() + 0x10));
    let out = f.at(0x18);
    call!(0xc11d00, this, out);
    let view = r64(out);
    call!(0xc1adf0, this, view, source, 2u32);
    let level = r32(object() + 0x14);
    if level as i32 > 0 { w32(view + 0x3c, level); }
    if r32(view + 0x48) != 0 { set(0x1a); }
    let flags_at = this + 0x78;
    let base = block();
    let bits = r8(flags_at);
    w8(flags_at, if r32(base + 0x238) != 0 { bits | 0x20 } else { bits & !0x20 });
    w64(f.at(0x20), flags_at);
    for offset in [0x23cu64, 0x248] {
        let from = block() + offset;
        for k in 0..3 {
            let bits = r8(flags_at);
            if bits & 0x20 != 0 { break; }
            w8(flags_at, if r32(from + k * 4) != 0 { bits | 0x20 } else { bits & !0x20 });
        }
    }
    let item = r64(source) & !1;
    let at = if (r8(item + 4) >> 6) & 1 != 0 { 0xf8 } else { 0xa8 };
    call!(0xc13df0, this, r64(item + 0x50) + 0x288, item + at);
    let mode = call!(u8; 0xa9bcb0, this);
    call!(0xc13f80, this, mode);
    call!(0xc16020, this);
    call!(0x959fb0, this, 0u8);
    call!(0xc1da20, this, source, slot);
    let stack = f.at(-0x58);
    let list = block() + 0x268;
    w16(stack, 0);
    let mut result = call!(0xa96180, this, f.at(-0x48), list, view + 0x28, r64(stack));
    if view != 0 {
        let count = r32(view + 8).wrapping_sub(1);
        w32(view + 8, count);
        if count == 0 { result = callp!(r64(r64(view)), view, 1u32); }
    }
    let h = r64(slot);
    if h >= 0x20 {
        let p = (h & !0x1f) + 0x78;
        let old = (*(p as *const AtomicU32)).fetch_add(0xffff_ff00, Ordering::SeqCst);
        result = old.wrapping_sub(0x100) as u64;
        if old == 0x100 { result = call!(0x16046d0, h & !0x1f); }
    }
    result
});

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
