use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port};

/// The 16-byte entry of the global id table that belongs to the low 16 bits of an id.
unsafe fn id_entry(id: u32) -> u64 { r64(img(0x4020980)).wrapping_add((id as u16 as u64) << 4) }

/// Whether the id's entry is of type 0x13 and its object has byte 0x11 set.
port!(0xc29ad0, id_is_flagged_type13(id: u32) -> bool {
    let entry = id_entry(id);
    if r8(entry + 6) != 0x13 { return false; }
    let object = r64(entry + 8);
    object != 0 && r8(object + 0x11) != 0
});

/// Sets byte 0x11 of the object of a type 0x13 id (the one-instruction setter at 0xaee5b0 is jumped to).
port!(0xc29b20, id_set_flag_type13(id: u32, flag: u8) {
    let entry = id_entry(id);
    if r8(entry + 6) != 0x13 { return; }
    let object = r64(entry + 8);
    if object != 0 { w8(object + 0x11, flag); }
});

/// Normalizes three four-component float vectors in place.
port!(0x12b7810, normalize_three_vec4(vectors: u64) {
    let one = rd::<f32>(img(0x263ffc8));
    for k in 0..3u64 {
        let at = vectors + k * 0x10;
        let v: [f32; 4] = rd(at);
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + v[3] * v[3]).sqrt();
        let scale = one / length;
        wr(at, [scale * v[0], scale * v[1], scale * v[2], scale * v[3]]);
    }
});

/// Walks the node chain of a bit-keyed tree (nodes of two child indices) along the caller's bit cursor and returns the
/// node index reached.
unsafe fn bit_tree_walk(tree: u64, cursor: u64, mask: u64) -> u64 {
    let mut index = r32(tree + 0x18).wrapping_sub(1) as u64;
    let nodes = r64(tree + 0x28);
    if r32(nodes + index * 8) == 0 { return index; }
    let mut node = nodes + index * 8;
    loop {
        let byte = r64(cursor);
        let bit = r8(mask);
        index = if r8(byte) & bit != 0 { r32(node + 4) } else { r32(node) } as u64;
        if bit == 0x80 {
            w8(mask, 1);
            w64(cursor, r64(cursor).wrapping_add(1));
        } else {
            w8(mask, bit.wrapping_add(bit));
        }
        let nodes = r64(tree + 0x28);
        if r32(nodes + index * 8) == 0 { return index; }
        node = nodes + index * 8;
    }
}

/// Decodes one 16-bit symbol of a bit stream with a code tree; false when the tree is empty.
port!(0x13ca470, decode_symbol_u16(tree: u64, out: u64, cursor: u64, mask: u64) -> bool {
    if r32(tree + 0x18) == 0 { return false; }
    let index = bit_tree_walk(tree, cursor, mask);
    let value = r16(r64(tree + 0x28) + index * 8 + 4);
    w16(out, value);
    true
});

/// Decodes one 32-bit symbol of a bit stream with a code tree; false when the tree is empty.
port!(0x13d1a10, decode_symbol_u32(tree: u64, out: u64, cursor: u64, mask: u64) -> bool {
    if r32(tree + 0x18) == 0 { return false; }
    let index = bit_tree_walk(tree, cursor, mask);
    let value = r32(r64(tree + 0x28) + index * 8 + 4);
    w32(out, value);
    true
});

/// Runs 0x120e520 on the attached object while it is not suppressed, else 0x1186370 on the owner.
port!(0x118fbb0, forward_to_attached(this: u64, a: u64, b: u64, c: u64) -> u64 {
    let attached = r64(this + 0xb0);
    if attached != 0 && r8(this + 0xa0) == 0 {
        return call!(0x120e520, attached, a, b, c);
    }
    call!(0x1186370, this, a, b, c)
});

/// Consumes a leading '@' marker of a string cursor and continues with the handler 0x14665c0 gives.
port!(0x1428710, after_at_marker_a(cursor: u64) -> u8 {
    if r32(cursor + 8) < 2 || r8(r64(cursor)) != 0x40 { return 1; }
    let handler = call!(0x14665c0);
    if handler == 0 { return 0; }
    w64(cursor, r64(cursor).wrapping_add(1));
    w64(cursor + 8, r64(cursor + 8).wrapping_sub(1));
    callp!(handler, cursor) as u8
});

/// Consumes a leading '@' marker of a string cursor and continues with the handler 0x14666e0 gives.
port!(0x1428870, after_at_marker_b(cursor: u64) -> u8 {
    if r32(cursor + 8) < 2 || r8(r64(cursor)) != 0x40 { return 1; }
    let handler = call!(0x14666e0);
    if handler == 0 { return 0; }
    w64(cursor, r64(cursor).wrapping_add(1));
    w64(cursor + 8, r64(cursor + 8).wrapping_sub(1));
    callp!(handler, cursor) as u8
});

/// Takes over a 64-byte block, counts the revision and runs the object's two virtual refresh steps.
port!(0x11c1690, set_block_and_refresh(this: u64, source: u64) {
    let table = r64(this);
    for k in 0..3u64 { w128(this + 0x10 + k * 0x10, r128(source + k * 0x10)); }
    let last = r128(source + 0x30);
    w32(this + 0x90, r32(this + 0x90).wrapping_add(1));
    w128(this + 0x40, last);
    callp!({ r64(table + 0x10) }, this, source);
    callp!({ r64(r64(this) + 8) }, this);
    call!(0x11c18e0, this);
});

/// Switches flag bit 7 of byte 0x4e and runs 0x14590e0 when it changed.
port!(0x1450a70, set_flag_bit7(this: u64, on: u8) -> u64 {
    let flags = r8(this + 0x4e);
    if (flags & 0x80 != 0) == (on != 0) { return flags as u64; }
    w8(this + 0x4e, if on != 0 { flags | 0x80 } else { flags & 0x7f });
    call!(0x14590e0, this, 0u64)
});

/// Switches flag bit 5 of byte 0x4e and runs 0x14594c0 when it changed.
port!(0x1450ab0, set_flag_bit5(this: u64, on: u8) -> u64 {
    let flags = r8(this + 0x4e);
    if (flags & 0x20 != 0) == (on != 0) { return flags as u64; }
    w8(this + 0x4e, if on != 0 { flags | 0x20 } else { flags & 0xdf });
    call!(0x14594c0, this, 0u64)
});

/// Switches flag bit 6 of byte 0x4e and runs 0x1459730 when it changed.
port!(0x1450af0, set_flag_bit6(this: u64, on: u8) -> u64 {
    let flags = r8(this + 0x4e);
    if (flags & 0x40 != 0) == (on != 0) { return flags as u64; }
    w8(this + 0x4e, if on != 0 { flags | 0x40 } else { flags & 0xbf });
    call!(0x1459730, this, 0u64)
});

/// Calls virtual slot 0x30 with `true` on the object of every node of the list at 0x18.
port!(0x1231110, notify_list(this: u64) -> u64 {
    let mut node = r64(this + 0x18);
    while node != 0 {
        let object = r64(node);
        let next = r64(node + 0x10);
        callp!({ r64(r64(object) + 0x30) }, object, 1u8);
        node = next;
    }
    0
});

/// Hands every marked record (0x68 bytes each) to virtual slot 0x40 of the service and clears its mark.
port!(0x11d62b0, flush_marked_records(this: u64) {
    if r8(this + 0x64) == 0 { return; }
    let mut i = 0u32;
    while i < r32(this + 0x48) {
        let record = r64(this + 0x58).wrapping_add(i as u64 * 0x68);
        if r8(record) != 0 {
            w8(record, 0);
            let service = r64(r64(this + 8) + 0x398);
            callp!({ r64(r64(service) + 0x40) }, service, record + 8, r32(img(0x27b1bb8)), 1u8);
        }
        i += 1;
    }
});

/// Refreshes the bound record and lets 0x1240910 fill a cleared pair at `out`.
port!(0x12b6c10, query_bound_pair(this: u64, out: u64, flag: u64) -> u64 {
    let mut record = r64(this + 0x190);
    if r8(record + 0x33c) != 0 {
        let source = r64(this + 0x198);
        let value = callp!({ r64(r64(source) + 0x50) }, source);
        call!(0x123fd20, r64(this + 0x190), value);
        record = r64(this + 0x190);
    }
    call!(0x11f4f90, record + 0xd0, this + 0x150);
    w64(out, 0);
    w64(out + 8, 0);
    call!(0x1240910, r64(this + 0x190), out, 1u8);
    out
});

/// Finds the entry of a hash table by the hash of a zero-terminated name (chains through +0x30, hash at +0x50).
port!(0x1381010, find_by_name_hash(this: u64, name: u64) -> u64 {
    let mut length = 0u64;
    while r8(name + length) != 0 { length += 1; }
    let hash = call!(0x2d2f90, name, length as u32, 0x18273645u32) as u32;
    let bucket = (r32(this + 0x10).wrapping_sub(1) & hash) as u64;
    let mut entry = r64(r64(this + 8) + bucket * 8);
    while entry != 0 {
        if r32(entry + 0x50) == hash { return entry; }
        entry = r64(entry + 0x30);
    }
    call!(0x1ef3370, 0x10u32, 1u64);
    0
});

/// Builds a temporary with the object's factory and passes it on; without a source the call goes to 0x1473a40.
port!(0xdb7020, with_temporary_a(this: u64, a: u64, b: u64, c: u64, source: u64) -> u64 {
    let f = Frame::exact(0x38);
    if r64(source + 8) == 0 {
        return call!(0x1473a40, this, a, b, c, source);
    }
    let table = r64(this);
    let slot = f.at(0x28);
    w64(slot, 0);
    let made = callp!({ r64(table + 0xc0) }, this);
    let ok = call!(0xdb7630, this, made, source, slot) as u8 != 0;
    if ok { call!(0x7db0d0, c, b, slot, 0u8); }
    let temporary = r64(slot);
    if temporary != 0 { callp!({ r64(r64(temporary) + 0x18) }, temporary); }
    ok as u64
});

/// Like 0xdb7020 with an extra 32-bit argument, using 0xdb6880.
port!(0xdb7250, with_temporary_b(this: u64, a: u64, b: u64, c: u64, source: u64, extra: u32) -> u64 {
    let f = Frame::exact(0x38);
    if r64(source + 8) == 0 {
        return call!(0x14754e0, this, a, b, c, source, extra);
    }
    let table = r64(this);
    let slot = f.at(0x28);
    w64(slot, 0);
    let made = callp!({ r64(table + 0xc0) }, this);
    let mut result = 0u8;
    if call!(0xdb7630, this, made, source, slot) as u8 != 0 {
        result = call!(0xdb6880, c, b, slot, r32(f.at(0x30))) as u8;
    }
    let temporary = r64(slot);
    if temporary != 0 { callp!({ r64(r64(temporary) + 0x18) }, temporary); }
    result as u64
});

/// Updates flag bit 2 of 0x448 from the state record and refreshes the cached value at 0x454.
port!(0x124bc40, refresh_state_flag(this: u64) -> u64 {
    let object = call!(0x123be70, r64(this + 8));
    let state = r64(this + 0x268);
    let mut flag = true;
    if (r32(state + 0x1d0) != 0) == (r32(state + 0x1cc) != 0) {
        flag = call!(0x124b4b0, object, r64(object + 0xa0), state + 0x1c4) as u8 != 0;
    }
    let bits = r32(this + 0x448);
    let state = r64(this + 0x268);
    w32(this + 0x448, if flag { bits & 0xffff_fffb } else { bits | 4 });
    if r32(state + 0x1d8) >> 11 & 1 == 0 { return state; }
    let object = call!(0x123be70, r64(this + 8));
    let value = call!(0x12349e0, object, 1u8);
    if value as u32 != r32(this + 0x454) {
        w32(this + 0x120, r32(this + 0x120) | 0x8000_0000);
        w32(this + 0x454, value as u32);
    }
    w32(this + 0x120, r32(this + 0x120) | 0x8000_0000);
    value
});

/// Switches flag bit 3 of byte 0x49 here and down the chain at 0x50, then pokes the object at 8.
port!(0x1454150, set_flag_bit3_chain(this: u64, wide_on: u64, bits: u64) -> u64 {
    let on = wide_on as u8;
    let flags = r8(this + 0x49);
    if (flags & 8 != 0) == (on != 0) { return flags as u64; }
    let new = if on != 0 { flags | 8 } else { flags & 0xf7 };
    let mut result = new as u64;
    w8(this + 0x49, new);
    let next = r64(this + 0x50);
    if next != 0 && on != 0 {
        let seen = if on != 0 { flags >> 3 } else { !(flags >> 3) };
        result = call!(0x1454150, next, wide_on, seen as u64);
    }
    let target = r64(this + 8);
    if target == 0 { return result; }
    call!(0x14ebb40, target, 1u8)
});

/// Writes an integer as text into `out` through a temporary formatter obtained from 0x11573b0.
port!(0x114ad50, format_integer(out: u64, value: u32, flags: u8, id: u32, kind: u64) {
    let f = Frame::exact(0x58);
    w32(f.at(0x28), r32(kind));
    let writer = call!(0x11573b0, id, f.at(0x28));
    if writer == 0 { return; }
    let text = f.at(-0x38);
    w64(text, r64(img(0x262f270)));
    let mut name = r32(kind);
    w16(f.at(-0x12), 0x200);
    let mut group = 0u8;
    if flags & 1 != 0 {
        if name == r32(img(0x37ebb68)) { name = r32(img(0x37ebbf8)); }
        group = (name != 0x6573_4553 || value.wrapping_add(0x270f) > 0x4e1e) as u8;
    }
    callp!({ r64(r64(writer) + 0xc8) }, writer, group);
    callp!({ r64(r64(writer) + 0xe8) }, writer, 0u32);
    callp!({ r64(r64(writer) + 0xe0) }, writer, 0u32);
    let stream = callp!({ r64(img(0x262f1b8)) }, writer, value, text);
    callp!({ r64(img(0x262f1f0)) }, text, stream);
    let chars = callp!({ r64(img(0x262f210)) }, text);
    let length = if r8(f.at(-0x11)) & 2 != 0 { 0xf } else { r32(f.at(-0x28)) };
    call!(0x283080, out, chars, length);
    callp!({ r64(img(0x262f238)) }, text);
});

/// Records a (value, two bytes) event with the source's name and hands it to the listener list, unless filtered.
port!(0x132d120, report_event(this: u64, value: u32, what: u8, source: u8) -> u64 {
    let f = Frame::exact(0x68);
    let result = callp!({ r64(r64(this) + 0x298) }, this);
    if result as u8 == 0 { return result; }
    let result = callp!({ r64(r64(this) + 0x200) }, this);
    if result as u8 != 0 { return result; }
    let event = f.at(-0x38);
    let text = f.at(-0x30);
    let view = f.at(-0x48);
    w32(event, 0xffff_ffff);
    w16(event + 4, 0x1006);
    call!(0x280b70, text, 0x20u32, 1u32);
    w32(event, value);
    w8(event + 4, what);
    w8(event + 5, source);
    let entry = call!(0x9d1cc0, source);
    if entry != 0 {
        let header = call!(0x9d2130, entry);
        let mut chars = header + 8;
        if r32(header + 4) >> 1 & 1 != 0 { chars = r64(chars); }
        let length = (r32(header) >> 2) as u64;
        w64(view, chars);
        w64(view + 8, length);
        call!(0x282620, text, view);
    }
    let depth = &*((this + 0x1c0) as *const core::sync::atomic::AtomicU32);
    if depth.fetch_add(1, core::sync::atomic::Ordering::SeqCst) == 0 {
        call!(0x1349070, this + 0x1d940, event);
    }
    let result = depth.fetch_sub(1, core::sync::atomic::Ordering::SeqCst) as u64;
    if r32(f.at(-0x2c)) & 3 != 3 { return result; }
    call!(0x280220, r64(f.at(-0x28)), 0u64)
});

/// Samples a track of four-float keys at a time: the neighbouring keys found by 0x1264360, interpolated when asked.
port!(0x1261920, sample_vec4_track(time: u32, interpolate: u32, track: u64, out: u64, hint: u64) -> u8 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x48);
    let lower = f.at(0x28);
    let upper = f.at(-0x18);
    call!(0x1264360, time, track, lower, upper, hint);
    let first = r16(lower);
    if hint != 0 { w16(hint, first); }
    let second = r16(upper);
    let keys = r64(track + 0x18);
    if first == second {
        w128(out, r128(keys + second as u64 * 16));
        return 1;
    }
    let times = r64(track + 4);
    let start = r32(times + first as u64 * 4);
    let end = r32(times + second as u64 * 4);
    if end == start {
        w128(out, r128(keys + second as u64 * 16));
        return 1;
    }
    if interpolate == 0 {
        w128(out, r128(keys + first as u64 * 16));
        return 1;
    }
    let part = (time.wrapping_sub(start) as i32 as f32) / (end.wrapping_sub(start) as i32 as f32);
    let a: __m128 = rd(keys + first as u64 * 16);
    let b: __m128 = rd(keys + second as u64 * 16);
    wr(out, _mm_add_ps(_mm_mul_ps(_mm_sub_ps(b, a), _mm_set1_ps(part)), a));
    1
});

/// Bounding sphere (centre, radius) of the boxes of all nodes that 0x16e1500 walks from the object's root.
port!(0x12f9b00, bounding_sphere(this: u64, out: u64) -> u64 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x78);
    let root = r64(this + 0xa0);
    let mut high: __m128 = rd(img(0x27b8170));
    let mut low: __m128 = rd(img(0x27b8160));
    let mut node = call!(0x16e1120, root);
    while call!(0x16eaf20, r64(img(0x282fe00)), node) as u8 != 0 {
        let bounds = call!(0x16eb760, f.at(-0x48), node);
        low = _mm_min_ps(low, rd(bounds));
        high = _mm_max_ps(high, rd(bounds + 0x10));
        node = call!(0x16e1500, node);
    }
    let half: __m128 = rd(img(0x3abb3a0));
    let extent = _mm_mul_ps(_mm_sub_ps(high, low), half);
    let centre = _mm_mul_ps(_mm_add_ps(high, low), half);
    let squares = _mm_mul_ps(extent, extent);
    let sum = _mm_add_ps(_mm_add_ps(_mm_shuffle_ps::<0x55>(squares, squares), _mm_shuffle_ps::<0>(squares, squares)),
        _mm_shuffle_ps::<0xaa>(squares, squares));
    let radius: [f32; 4] = core::mem::transmute(_mm_sqrt_ps(sum));
    let centre: [f32; 4] = core::mem::transmute(centre);
    wr(out, [centre[0], centre[1]]);
    wr(out + 8, centre[2]);
    wr(out + 0xc, radius[0]);
    out
});

/// This module's thread-local block of the running thread.
unsafe fn thread_block() -> u64 {
    r64(tls() + r32(img(0x3b59358)) as u64 * 8)
}

/// Gives the next write position of a buffer: by arithmetic for its own two modes, else by locking it through the device
/// context (retrying while 0xca2700 says so).
port!(0xcaabf0, buffer_write_position(this: u64, offset: u32, size: u32, discard: u8) -> u64 {
    let f = Frame::exact(0x58);
    if r32(this + 0x14) == 0 {
        w32(this + 0x3c, offset);
        w32(this + 0x40, size);
        if r8(this + 0x38) != 0 && r64(this + 0x50) == img(0xcaabb0) {
            let position = (offset as u64).wrapping_add(r64(this + 0x58));
            w64(this + 0x48, position);
            return position;
        }
        let position = call!(0x136f140, size);
        w64(this + 0x48, position);
        return position;
    }
    let error = thread_block() + 0x30;
    let mapped = f.at(-0x28);
    w32(f.at(8), 0x20000);
    loop {
        let context = r64(r64(img(0x3764660)) + 0xbf0);
        let code = callp!({ r64(r64(context) + 0x70) }, context, r64(this + 0x30), 0u32, ((discard ^ 1) as u32) + 4, 0u32, mapped) as u32;
        w32(error, code);
        if code == 0 { break; }
        call!(0xca2ff0, code, img(0x263ff08));
        if call!(0xca2700, r32(error), f.at(8), img(0x263ff08), 0u64) as u8 == 0 { break; }
    }
    (offset as u64).wrapping_add(r64(mapped))
});

/// Looks a path up by hash after lowering ASCII capitals and turning '/' into '\' (at most 0x104 bytes).
port!(0x1380f50, find_by_path_hash(this: u64, path: u64) -> u64 {
    let f = Frame::exact(0x138);
    let buffer = f.at(-0x118);
    let mut write = buffer;
    let mut room = 0x104u64;
    loop {
        let mut c = r8(path.wrapping_add(write - buffer));
        if c.wrapping_sub(0x41) <= 0x19 { c ^= 0x20; }
        else if c == 0x2f { c = 0x5c; }
        else if c == 0 { break; }
        w8(write, c);
        room -= 1;
        if room == 0 { break; }
        write += 1;
    }
    w8(write, 0);
    let mut length = 0u64;
    while r8(buffer + length) != 0 { length += 1; }
    let hash = call!(0x2d2f90, buffer, length as u32, 0x18273645u32) as u32;
    let bucket = (r32(this + 0x10).wrapping_sub(1) & hash) as u64;
    let mut entry = r64(r64(this + 8) + bucket * 8);
    while entry != 0 {
        if r32(entry + 0x50) == hash { return entry; }
        entry = r64(entry + 0x30);
    }
    call!(0x1ef3370, 0x10u32, 1u64);
    0
});

/// Runs the pending slots of the queued object for each of its 1 or 6 parts, clears the queue and the object's pending bit.
port!(0xcbaa90, flush_pending_slots(this: u64) {
    if r32(this + 0x50) == 0 { return; }
    let object = r64(this + 0x10);
    let mut part = 0u32;
    loop {
        let mut kind = r32(object + 0x58);
        if kind & 0xf000_0000 == 0x3000_0000 {
            let state = r8(object + 0x13);
            if (state as u32).wrapping_sub(4) as u8 & 0xf9 != 0 || state == 0xa || r32(object + 0x5c) & 0x400_0000 != 0 {
                callp!({ r64(r64(object) + 0x60) }, object, state);
                kind = r32(object + 0x58);
            }
        }
        let parts: u32 = if kind & 0xf000_0000 == 0x2000_0000 { 6 } else { 1 };
        if part >= parts { break; }
        let mut i = 0u32;
        while i < r32(this + 0x50) {
            let slot = this + (i as u64 * 3 * 2 + part as u64) * 9 * 8;
            let target = r64(object + 0x68);
            callp!({ r64(r64(target) + 0x10) }, target, object, slot + 0x80, 1u8);
            w64(slot + 0x80, 0);
            w64(slot + 0x90, 0);
            w64(slot + 0x98, 0);
            i += 1;
        }
        part += 1;
    }
    w32(this + 0x50, 0);
    w8(object + 0x75, r8(object + 0x75) & 0xfd);
});

/// The next node of a tagged parent link: an untagged pointer leads 0x18 before it, tag 2 is resolved by 0x818bd0.
unsafe fn linked_node(link: u64) -> Option<u64> {
    if link & 3 == 0 { return Some(if link == 0 { 0 } else { link - 0x18 }); }
    if link & 1 != 0 { return None; }
    Some(call!(0x818bd0, link & !3))
}

/// Marks the object (bit 1 of 0x4f) once, visits its chain of owners with 0x14575a0 and raises the listeners' event.
port!(0x144d240, mark_and_announce(this: u64, unused: u64) -> u64 {
    let f = Frame::exact(0x48);
    let flags = r8(this + 0x4f);
    if flags & 2 == 0 {
        w8(this + 0x4f, flags | 2);
        if let Some(mut node) = linked_node(r64(this + 0x40)) {
            let mut argument = (unused & !0xff) | 1;
            while node != 0 {
                call!(0x14575a0, node, argument);
                argument = 1;
                match linked_node(r64(node + 0x20)) { Some(next) => node = next, None => break }
            }
        }
    }
    call!(0x14590e0, this, 0u64);
    let event = f.at(-0x28);
    w64(event + 8, 0);
    w64(event, img(0x270ad48));
    w32(event + 0x10, 0xffff_ffff);
    w64(event + 0x18, this);
    if call!(0x142c250, this + 0xb8, 8u32) as u8 != 0 {
        let listeners = call!(0x142c0f0, this + 0xb8, 8u32);
        call!(0x2de740, listeners, event);
    }
    0
});

/// Switches flag bit 2 of byte 0x48; on a change marks the object once and visits its chain of owners with 0x14575a0.
port!(0x1452530, set_flag_bit2_announce(this: u64, wide_on: u64) -> u64 {
    let on = wide_on as u8;
    let flags = r8(this + 0x48);
    if (flags & 4 != 0) == (on != 0) { return (!(flags >> 2)) as u64; }
    w8(this + 0x48, if on != 0 { flags | 4 } else { flags & 0xfb });
    let marks = r8(this + 0x4f);
    if marks & 2 != 0 { return marks as u64; }
    let mut result = (marks | 2) as u64;
    w8(this + 0x4f, marks | 2);
    let link = r64(this + 0x40);
    if link & 3 != 0 && link & 1 != 0 { return result; }
    let mut node = linked_node(link).unwrap_or(0);
    let mut argument = (wide_on & !0xff) | 1;
    if link & 3 != 0 { result = node; argument = 1; }
    while node != 0 {
        result = call!(0x14575a0, node, argument);
        argument = 1;
        let link = r64(node + 0x20);
        if link & 3 != 0 && link & 1 != 0 { break; }
        node = linked_node(link).unwrap_or(0);
        if link & 3 != 0 { result = node; }
    }
    result
});

/// Takes the due entries off the front of a time-ordered list: keeps those still running, releases the rest.
port!(0x1230370, expire_due_entries(this: u64, list: u64) {
    if r64(this) == 0 { return; }
    let mut entry = r64(list);
    if entry == 0 { return; }
    let one = rd::<f32>(img(0x263ffc8));
    while entry != 0 {
        let start = i32r(entry + 4);
        let now = i32r(this + 0x430);
        if start > now { break; }
        let mut running = true;
        let definition = r64(entry + 0x10);
        w32(entry + 0x60, now.wrapping_sub(start) as u32);
        if r8(definition + 6) & 4 != 0 {
            let duration = r16(definition + 0xa);
            running = duration != 0 && {
                let elapsed = r32(this + 0x430).wrapping_sub(r32(definition + 0x18)) as i32 as f32;
                let part = elapsed / duration as i32 as f32 + rd::<f32>(definition + 0x28);
                !(part >= one)
            };
        }
        if r8(entry + 0x26) & 8 != 0 && running && i32r(entry + 0x28) > 0 {
            call!(0x122fc90, this, entry, 0u8);
            call!(0x122f680, this, entry);
            call!(0x12304b0, this, entry);
            let state = r16(entry + 0x26);
            if state & 2 != 0 { w16(entry + 0x26, state | 1); }
        } else {
            call!(0x122fc90, this, entry, 1u8);
            call!(0x12304b0, this, entry);
            call!(0x122e8f0, entry);
        }
        if r32(this + 0x480) != 0 { call!(0x122f700, this); }
        entry = r64(list);
    }
});

/// Like 0x1261920 for a track of three-float keys (found by 0x11df610).
port!(0x11da020, sample_vec3_track(time: u32, interpolate: u32, track: u64, out: u64, hint: u64) -> u8 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x48);
    let lower = f.at(0x28);
    let upper = f.at(-0x18);
    call!(0x11df610, time, track, lower, upper, hint);
    let first = r16(lower);
    if hint != 0 { w16(hint, first); }
    let second = r16(upper);
    let copy = |key: u16| {
        let source = r64(track + 0x18) + key as u64 * 12;
        for k in 0..3u64 { w32(out + k * 4, r32(source + k * 4)); }
    };
    if first == second { copy(second); return 1; }
    let times = r64(track + 4);
    let start = r32(times + first as u64 * 4);
    let end = r32(times + second as u64 * 4);
    if end == start { copy(second); return 1; }
    if interpolate == 0 { copy(first); return 1; }
    let part = (time.wrapping_sub(start) as i32 as f32) / (end.wrapping_sub(start) as i32 as f32);
    let keys = r64(track + 0x18);
    let a: __m128 = rd(keys + first as u64 * 12);
    let b: __m128 = rd(keys + second as u64 * 12);
    let mixed: [f32; 4] = core::mem::transmute(_mm_add_ps(_mm_mul_ps(_mm_sub_ps(b, a), _mm_set1_ps(part)), a));
    wr(out, [mixed[0], mixed[1]]);
    wr(out + 8, mixed[2]);
    1
});

/// Like 0x1261920 for keys of two three-float vectors and a scalar (found by 0x12cb260).
port!(0x12c8000, sample_two_vec3_scalar_track(time: u32, interpolate: u32, track: u64, out: u64, hint: u64) -> u8 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x48);
    let lower = f.at(0x28);
    let upper = f.at(-0x18);
    call!(0x12cb260, time, track, lower, upper, hint);
    let first = r16(lower);
    if hint != 0 { w16(hint, first); }
    let second = r16(upper);
    let copy = |key: u16| {
        let source = r64(track + 0x18) + key as u64 * 0x1c;
        for k in 0..7u64 { w32(out + k * 4, r32(source + k * 4)); }
    };
    if first == second { copy(second); return 1; }
    let times = r64(track + 4);
    let start = r32(times + first as u64 * 4);
    let end = r32(times + second as u64 * 4);
    if end == start { copy(second); return 1; }
    if interpolate == 0 { copy(first); return 1; }
    let part = (time.wrapping_sub(start) as i32 as f32) / (end.wrapping_sub(start) as i32 as f32);
    let keys = r64(track + 0x18);
    let a = keys + first as u64 * 0x1c;
    let b = keys + second as u64 * 0x1c;
    for at in [0u64, 0xc] {
        let from: __m128 = rd(a + at);
        let to: __m128 = rd(b + at);
        let mixed: [f32; 4] = core::mem::transmute(_mm_add_ps(_mm_mul_ps(_mm_sub_ps(to, from), _mm_set1_ps(part)), from));
        wr(out + at, [mixed[0], mixed[1]]);
        wr(out + at + 8, mixed[2]);
    }
    let scalar = (rd::<f32>(b + 0x18) - rd::<f32>(a + 0x18)) * part + rd::<f32>(a + 0x18);
    wr(out + 0x18, scalar);
    1
});

/// Detaches a record from its two index tables and releases its entries; without `keep` the record goes to the free list.
port!(0x122fde0, release_record(this: u64, record: u64, keep: u8) {
    if record == 0 || r64(this) == 0 { return; }
    let slot = r32(record);
    if slot != 0xffff_ffff && keep == 0 {
        w64(r64(this + 0x448) + slot as u64 * 8, 0);
        w32(record, 0xffff_ffff);
    }
    let slot = r32(record + 4);
    if slot != 0xffff_ffff && keep == 0 {
        w64(r64(this + 0x460) + slot as u64 * 8, 0);
        w32(record + 4, 0xffff_ffff);
    }
    let owner = r32(record + 0x38);
    if i32r(record + 0x18) > 0 {
        let mut i = 0u32;
        loop {
            let entry = r64(r64(record + 0x10) + i as u64 * 8);
            if entry != 0 && (keep == 0 || r8(entry + 0x26) & 0x80 != 0) {
                if r32(this + 0x498) == 0 { w16(entry + 0x26, r16(entry + 0x26) | 1); }
                if r32(entry + 8) != 0xffff_ffff {
                    let mut k = 0u32;
                    while k < r32(this + 0x480) {
                        let held = r64(this + 0x490) + k as u64 * 8;
                        if r64(held) == entry { w64(held, 0); }
                        w16(entry + 0x26, r16(entry + 0x26) & 0xffbf);
                        k += 1;
                        w32(entry + 8, 0xffff_ffff);
                    }
                }
                if r32(entry + 0xe4) >> 3 & 1 != 0 { call!(0x12304f0, this, entry + 0x40); }
                if owner == 0xffff_ffff || r8(entry + 0x26) & 0x10 != 0 {
                    call!(0x122fc90, this, entry, 1u8);
                } else {
                    call!(0x122fd70, this, entry);
                }
                call!(0x122e8f0, entry);
                i = i.wrapping_sub(1);
            }
            i = i.wrapping_add(1);
            if i as i32 >= i32r(record + 0x18) { break; }
        }
    }
    if keep == 0 {
        w64(record + 0x30, r64(img(0x37f8428)));
        w32(record + 0x18, 0);
        w64(img(0x37f8428), record);
    }
});

/// Consumes '#' markers of a string cursor: a handler of 0x14665d0 takes over, else the rest is looked up as a name and
/// the cursor is replaced by the found text.
port!(0x1425f60, expand_hash_marker(cursor: u64) -> u8 {
    let f = Frame::exact(0x48);
    if r32(cursor + 8) < 2 || r8(r64(cursor)) != 0x23 { return 0; }
    let handler = call!(0x14665d0);
    if handler != 0 {
        w64(cursor, r64(cursor).wrapping_add(1));
        w64(cursor + 8, r64(cursor + 8).wrapping_sub(1));
        return callp!(handler, cursor) as u8;
    }
    if r32(cursor + 8) == 0 { return 0; }
    let mut at = r64(cursor);
    while r8(at) == 0x23 {
        w64(cursor + 8, r64(cursor + 8).wrapping_sub(1));
        at = at.wrapping_add(1);
        let left = r64(cursor + 8);
        w64(cursor, at);
        if left as u32 == 0 { break; }
    }
    let left = r32(cursor + 8);
    if left == 0 { return 0; }
    let name = f.at(-0x28);
    call!(0x280ec0, name, r64(cursor), left, cursor);
    let length = r32(cursor + 8);
    let text = r64(cursor);
    w32(name + 0x10, 0);
    let hash = call!(0x2d2f90, text, length, 0x18273645u32) as u32;
    w32(name + 0x10, hash);
    let entry = call!(0x142a8b0, img(0x2f86320), hash, name);
    if entry == 0 {
        if r32(name + 4) & 3 == 3 { call!(0x280220, r64(name + 8), 0u64); }
        return 0;
    }
    let mut value = r64(entry + 0x20);
    let string = if value != 0 {
        if value & 3 != 0 {
            value = if value & 1 == 0 { call!(0x14298c0, value & !3) } else { 0 };
        }
        value.wrapping_add(0x10)
    } else {
        img(0x2f2f7d0)
    };
    let mut chars = string + 8;
    if r32(string + 4) >> 1 & 1 != 0 { chars = r64(chars); }
    w64(cursor + 8, (r32(string) >> 2) as u64);
    let owned = r32(name + 4) & 3 == 3;
    w64(cursor, chars);
    if owned { call!(0x280220, r64(name + 8), 0u64); }
    1
});

/// Looks a name up in the chained table of `this` (after 0x2d0c60 normalizes it), writes the entry's value and checks it
/// with 0x2ccc50.
port!(0x13f7960, find_checked_by_name(this: u64, name: u64, out: u64) -> u8 {
    let f = Frame::exact(0x178);
    let view = f.at(-0x158);
    let measure = || {
        let mut length = 0u64;
        while r8(name + length) != 0 { length += 1; }
        w32(view + 8, length as u32);
        w64(view + 0xc, !0);
        w32(view + 0x14, 0xffff_ffff);
    };
    w64(view, name);
    measure();
    let start = name.wrapping_add(call!(0x270bc0, view + 8, name) as u32 as u64);
    w64(view + 0x18, start);
    w64(view + 0x20, (r32(view + 8) as u64).wrapping_sub(start).wrapping_add(name));
    let text = f.at(-0x128);
    call!(0x280b20, text, 0x104u64, view + 0x18, 0u32);
    let chars = || if r32(text + 4) >> 1 & 1 != 0 { r64(text + 8) } else { text + 8 };
    call!(0x2d0c60, chars());
    let key = chars();
    let hash = call!(0x1f232d0, key, 0u32) as u32;
    let bucket = (hash % r32(this + 0x10)) as u64;
    let mut node = r64(r64(this + 0x20) + bucket * 8);
    let release = || {
        let flags = r32(text + 4);
        if flags & 2 != 0 && flags & 1 != 0 { call!(0x280220, r64(text + 8), 0u64); }
    };
    loop {
        if node == 0 {
            release();
            return 0;
        }
        if hash == r32(node + 0x10) {
            let offset = r64(node + 8).wrapping_sub(key);
            let mut at = key;
            let equal = loop {
                let a = r8(at);
                let b = r8(at.wrapping_add(offset));
                if a != b { break false; }
                at += 1;
                if b == 0 { break true; }
            };
            if equal { break; }
        }
        node = r64(node);
    }
    w64(out, r64(node + 0x14));
    release();
    let limit = f.at(8);
    w32(limit, 0xf0);
    w64(view, name);
    measure();
    // r9 keeps the node's upper bytes below the flag
    let status = (call!(0x2ccc50, view, limit, 0u32, (node & !0xff) | 1) as u32).wrapping_sub(1);
    (status & 0xffff_fffd == 0) as u8
});

/// Holds a reference of the tagged handle (count at +0x78 in steps of 0x100) while filling `out` with either the value of
/// `this`, the value of the handle's object, or nothing.
port!(0xc83d40, read_handle_value(this: u64, out: u64) -> u64 {
    use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
    let f = Frame::exact(0x38);
    let handle = r64(this);
    let low = (r32(handle) & 0x1f) as u64;
    let held = f.at(8);
    w64(held, low);
    if (low ^ r64(handle)) & !0x1f != 0 {
        let value = (((r64(handle) ^ low) as u32 & 0x1f) as u64) ^ r64(handle);
        w64(held, value);
        if value >= 0x20 { (*(((value & !0x1f) + 0x78) as *const AtomicU32)).fetch_add(0x100, SeqCst); }
    }
    let release = |value: u64| {
        if value < 0x20 { return; }
        let object = value & !0x1f;
        if (*((object + 0x78) as *const AtomicU32)).fetch_sub(0x100, SeqCst) != 0x100 { return; }
        call!(0x16046d0, object);
    };
    if call!(0xc84c70, this, held) as u8 != 0 {
        let first = r32(this + 0x10);
        let value = r64(held);
        w32(out, first);
        w64(out + 8, r64(this + 0x18));
        w64(out + 0x10, r64(this + 0x20));
        w64(out + 0x18, r64(this + 0x28));
        release(value);
        return out;
    }
    let source = r64(this + 0x38);
    let mut own = r64((r64(held) & !0x1f) + 0xf8);
    if r8(source + 0x20) >> 5 & 1 != 0 {
        own = r64(call!(0xc85260, f.at(0x18), source, held));
    }
    let found = call!(0xc85260, f.at(0x20), r64(this + 0x30), held);
    let own_id = if own == 0 { 0xffff } else { r16(own + 0x40) };
    let other = r64(found);
    let other_id = if other == 0 { 0xffff } else { r16(other + 0x40) };
    let value = r64(held);
    let object = value & !0x1f;
    if (own_id == other_id) != (r8(object + 0x100) != 0) {
        w32(out, r32(object + 0x98));
        w64(out + 8, r64(object + 0xa0));
        w64(out + 0x10, r64(object + 0xa8));
        w64(out + 0x18, r64(object + 0xb0));
    } else {
        w32(out, 0);
        w64(out + 0x10, r64(img(0x3364ad0)));
        w64(out + 8, 0);
        w64(out + 0x18, 0);
    }
    release(value);
    out
});

/// Like 0x11da020 for a track given by its header (count, times, keys): finds the two keys by binary search.
port!(0x11da120, sample_vec3_track_search(time: u32, interpolate: u32, track: u64, out: u64) -> u8 {
    use core::arch::x86_64::*;
    let times = r64(track + 4);
    let last = r16(track).wrapping_sub(1);
    let copy = |key: u16| {
        let source = r64(track + 0x18) + key as u64 * 12;
        for k in 0..3u64 { w32(out + k * 4, r32(source + k * 4)); }
    };
    let at = |key: u16| i32r(times + key as u64 * 4);
    if i32r(times) > time as i32 { copy(0); return 1; }
    if at(last) < time as i32 { copy(last); return 1; }
    let (mut low, mut high) = (0u16, last);
    if high > 1 {
        loop {
            let middle = ((low as u32 + high as u32) >> 1) as u16;
            let value = at(middle);
            if value > time as i32 { high = middle; }
            else if value >= time as i32 { copy(middle); return 1; }
            else { low = middle; }
            if high as i32 - low as i32 <= 1 { break; }
        }
    }
    if low == high { copy(high); return 1; }
    let end = r32(times + high as u64 * 4);
    let start = r32(times + low as u64 * 4);
    if end == start { copy(high); return 1; }
    if interpolate == 0 { copy(low); return 1; }
    let keys = r64(track + 0x18);
    let a: __m128 = rd(keys + low as u64 * 12);
    let b: __m128 = rd(keys + high as u64 * 12);
    let part = (time.wrapping_sub(start) as i32 as f32) / (end.wrapping_sub(start) as i32 as f32);
    let mixed: [f32; 4] = core::mem::transmute(_mm_add_ps(_mm_mul_ps(_mm_sub_ps(b, a), _mm_set1_ps(part)), a));
    wr(out, [mixed[0], mixed[1]]);
    wr(out + 8, mixed[2]);
    1
});

/// Announces a unit to the listeners of the other slot owners (event 7), resets the four owner slots to itself and drops
/// the low nibble of 0x28.
port!(0x1436810, reset_owner_slots(this: u64, rest: u64) -> u64 {
    let first = this + 0x68;
    for k in 0..4u64 {
        let owner = r64(first + k * 0x10);
        if owner == 0 { continue; }
        if owner == this {
            let flags = r8(this + 0x4f);
            if flags & 1 != 0 {
                let found = (0..4u64).any(|j| r64(first + j * 0x10) == this);
                w8(this + 0x4f, if found { flags | 1 } else { flags & 0xfe });
            }
        } else if this != 0 && this.wrapping_add(0x10) != 0 {
            if call!(0x142c250, owner + 0xb8, 7u32) as u8 != 0 {
                let listeners = call!(0x142c0f0, owner + 0xb8, 7u32);
                call!(0x2df1c0, listeners, this + 0x10);
            }
        }
    }
    w64(this + 0x68, this);
    w16(this + 0x70, 0x800);
    w32(this + 0x74, 0);
    w64(this + 0x78, this);
    w16(this + 0x80, 0x800);
    w32(this + 0x84, 0);
    w64(this + 0x88, this);
    w16(this + 0x90, 0);
    w32(this + 0x94, 0);
    w64(this + 0x98, this);
    w16(this + 0xa0, 0);
    w32(this + 0xa4, 0);
    w8(this + 0x4f, r8(this + 0x4f) | 1);
    let state = r8(this + 0x28);
    if state & 0xf == 0 { return 0x800; }
    let cleared = state & 0xf0;
    w8(this + 0x28, cleared);
    if state == cleared { return cleared as u64; }
    if r8(this + 0x4e) & 4 != 0 { w8(this + 0x28, cleared); }
    call!(0x143a470, this, 0xfu8)
});

/// The unit's update after a tint change: if 0x142c250/0x2deb20 allow it, looks up (once) the named definition, keeps it
/// at `cache` and applies it with 0x144fa80. `f` is the caller's 0x48-byte frame.
unsafe fn apply_named_definition(f: &Frame, this: u64, cache: u64, name: u64, length: u32) -> u64 {
    let result = call!(0x142c250, this + 0xb8, 0x12u32);
    if result as u8 == 0 { return result; }
    let listeners = call!(0x142c0f0, this + 0xb8, 0x12u32);
    let result = call!(0x2deb20, listeners);
    if result as u8 == 0 { return result; }
    let mut entry = r64(img(cache));
    if entry == 0 {
        let view = f.at(-0x28);
        w64(view + 8, length as u64);
        w64(view, img(name));
        let holder = f.at(8);
        w64(holder, 0);
        let hash = call!(0x2d2f90, img(name), length, 0x18273645u32) as u32;
        call!(0x2d3c30, holder, view, hash);
        let definition = callp!({ r64(r64(this)) }, this);
        let table = r64(definition + 0x18);
        entry = call!(0x1f1c080, table, holder);
        if entry == 0 {
            let value = r64(holder);
            let string = if value != 0 { value + 0x18 } else { img(0x2f2f7d0) };
            let mut chars = string + 8;
            if r32(string + 4) >> 1 & 1 != 0 { chars = r64(chars); }
            let text = f.at(-0x18);
            w64(text, chars);
            w64(text + 8, (r32(string) >> 2) as u64);
            entry = call!(0x1f1bf70, table, text, 0u32);
        }
        let value = r64(holder);
        w64(img(cache), entry);
        if value != 0 {
            callp!({ r64(r64(value) + 0x18) }, value);
            entry = r64(img(cache));
            w64(holder, 0);
        }
    }
    call!(0x144fa80, this, entry)
}

/// Marks the unit once (bit 1 of 0x4f) and visits its chain of owners with 0x14575a0 (`first` is what rdx holds then).
unsafe fn mark_owner_chain(this: u64, first: u64) {
    let flags = r8(this + 0x4f);
    if flags & 2 != 0 { return; }
    w8(this + 0x4f, flags | 2);
    let Some(mut node) = linked_node(r64(this + 0x40)) else { return };
    let mut argument = (first & !0xff) | 1;
    while node != 0 {
        call!(0x14575a0, node, argument);
        argument = 1;
        match linked_node(r64(node + 0x20)) { Some(next) => node = next, None => break }
    }
}

/// Sets the 24-bit color of a unit; on a change marks it and applies the cached "Color" entry.
port!(0x1452350, set_color(this: u64, color: u64) -> u64 {
    let f = Frame::exact(0x48);
    let old = r32(this + 0x124);
    let new = r32(color) & 0xff_ffff;
    if old & 0xff_ffff == new { return new as u64; }
    w32(this + 0x124, (old & 0xff00_0000) | new);
    mark_owner_chain(this, color);
    apply_named_definition(&f, this, 0x3a96b88, 0x2698898, 5)
});

/// Sets the alpha byte of a unit's color; on a change marks it and applies the cached "Alpha" entry.
port!(0x1450510, set_alpha(this: u64, wide_alpha: u64) {
    let f = Frame::exact(0x48);
    let alpha = wide_alpha as u8;
    let old = r8(this + 0x127);
    if old == alpha { return; }
    w32(this + 0x124, r32(this + 0x124) & 0xff_ffff);
    w32(this + 0x124, r32(this + 0x124) | ((alpha as u32) << 24));
    if old == 0 || alpha == 0 { call!(0x14594c0, this, 0u64); }
    mark_owner_chain(this, wide_alpha);
    apply_named_definition(&f, this, 0x3a96b90, 0x27cd8d8, 5);
});

/// Counting sort of the groups' item indices by the bucket 0x70 names: bucket offsets at 0x98, the ordered list at 0xb0.
port!(0x1199740, sort_items_by_bucket(this: u64) {
    let f = Frame::exact(0x38);
    let buckets = r32(r64(this + 0x70) + 0x50);
    let count = buckets.wrapping_add(1);
    call!(0x11a7970, this + 0x98, count);
    // the indices k of one group, as 16-bit counters compared signed against start + length
    let each_item = |group: u64, body: &dyn Fn(u64, u16)| {
        let mut k = r16(group + 0x1e).wrapping_add(r16(group + 0x1a));
        if (k as i16 as i32) >= r16(group + 0x1c) as i32 + r16(group + 0x1a) as i32 { return; }
        loop {
            let position = k as i16 as i32 as u32 as u64;
            let bucket = r16(r64(r64(this + 0x70) + 0x80) + position * 2) as u64;
            body(bucket, k);
            k = k.wrapping_add(1);
            if (k as i16 as i32) >= r16(group + 0x1c) as i32 + r16(group + 0x1a) as i32 { return; }
        }
    };
    let mut i = 0u32;
    while i < r32(r64(this + 0x80) + 0xc) {
        let group = r64(r64(this + 0x80) + 0x10).wrapping_add(i as u64 * 0x30);
        each_item(group, &|bucket, _| {
            let at = r64(this + 0x98) + bucket * 2 + 2;
            w16(at, r16(at).wrapping_add(1));
        });
        i += 1;
    }
    for j in 1..=buckets as u64 {
        let offsets = r64(this + 0x98);
        let at = offsets + j * 2;
        w16(at, r16(at).wrapping_add(r16(offsets + j * 2 - 2)));
    }
    let total = r16(r64(this + 0x98) + buckets as u64 * 2) as i16 as i64 as u64;
    call!(0x11a7ad0, this + 0xb0, total);
    if r64(this + 0xb8) == 0 { return; }
    let size = count as u64 * 2;
    let mut room = size.wrapping_add(0xf);
    if room <= size { room = 0x0fff_ffff_ffff_fff0; }
    room &= !0xf;
    call!(0x1a21ef0);
    let scratch = f.lower(f.at(-0x38).wrapping_sub(room)) + 0x20;
    call!(0x1a282e0, scratch, r64(this + 0x98), size);
    let mut i = 0u32;
    while i < r32(r64(this + 0x80) + 0xc) {
        let group = r64(r64(this + 0x80) + 0x10).wrapping_add(i as u64 * 0x30);
        each_item(group, &|bucket, k| {
            let next = scratch + bucket * 2;
            let position = r16(next) as i16 as i64;
            w16(r64(this + 0xb0).wrapping_add((position * 2) as u64), k);
            w16(next, r16(next).wrapping_add(1));
        });
        i += 1;
    }
});

/// Starts the queued emitters that are due, then runs virtual slot 0x28 of the queued objects and empties both queues.
port!(0x1226230, flush_emitter_queues(this: u64) -> u64 {
    let f = Frame::exact(0x98);
    let mut result = call!(0x2f18b0);
    if result as u8 == 0 {
        let message = f.at(-0x78);
        w32(message, 0x2001_0034);
        w64(message + 8, img(0x263ff08));
        w64(message + 0x10, img(0x263ff08));
        w64(message + 0x20, img(0x263ff08));
        w64(message + 0x18, img(0x27b3df8));
        w32(message + 0x28, 0xffff_ffff);
        return call!(0x27ea80, message);
    }
    let mut i = 0u32;
    while i < r32(this + 0x60) {
        result = r64(this + 0x58);
        let queued = result + i as u64 * 0x18;
        let emitter = r64(queued + 0x10);
        let particle = r64(queued);
        i += 1;
        if rd::<f32>(emitter + 0x110) > rd::<f32>(particle + 0x78) { continue; }
        let owner = r64(queued + 8);
        let names = r32(owner + 0x5b8);
        let random = call!(0x1f1d530, 0u32, 0x7fff_ffffu32, img(0x37f5128)) as u32;
        let option = f.at(0x10);
        w32(option, 0x0200_0001);
        let index = (random % names) as u64;
        let name = r64(r64(owner + 0x5bc) + index * 12 + 4);
        let view = f.at(-0x78);
        w64(view, name);
        let mut length = 0u64;
        while r8(name + length) != 0 { length += 1; }
        let parent = r64(emitter + 0x118);
        w32(view + 8, length as u32);
        w64(view + 0xc, !0);
        w32(view + 0x14, 0xffff_ffff);
        let made = call!(0x1168a50, parent, view, 0u8, option);
        w64(particle + 0xc0, made);
        if r16(emitter + 0x22) >> 5 & 1 != 0 { call!(0x11bde80, made, 0x20u16); }
        if r32(owner + 0x4d4) >> 7 & 1 != 0 {
            let one = rd::<f32>(img(0x263ffc8));
            let from = rd::<f32>(img(0x2649fb4));
            let mut third = 0f32;
            for axis in 0..3u64 {
                third = call!(f32; 0x1f1d570, from, one, img(0x37f5128));
                wr(particle + 0x88 + axis * 4, third);
            }
            w32(particle + 0x94, 0);
            let v: [f32; 4] = rd(particle + 0x88);
            let length = (v[1] * v[1] + v[0] * v[0] + third * third + v[3] * v[3]).sqrt();
            let scale = one / length;
            wr(particle + 0x88, [scale * v[0], scale * v[1], scale * v[2], scale * v[3]]);
        }
        call!(0x12e49d0, emitter, particle);
        let made = r64(particle + 0xc0);
        result = callp!({ r64(r64(made) + 0x18) }, made, 0u32, 1u8);
    }
    w32(this + 0x60, 0);
    let mut i = 0u32;
    while i < r32(this + 0x70) {
        let object = r64(r64(this + 0x68) + i as u64 * 8);
        result = callp!({ r64(r64(object) + 0x28) }, object);
        i += 1;
    }
    w32(this + 0x70, 0);
    result
});

/// Turns linked lists of items (records of 0xa0 bytes, next index at +0x14) into offset tables, the items of every list
/// in reverse order and the list each place belongs to.
port!(0x119ab90, group_list_items(out: u64, input: u64) {
    let f = Frame::exact(0x48);
    let lists = r32(input);
    let count = lists.wrapping_add(1) as u64;
    let starts = call!(0x136f140, count * 2);
    w64(out, starts);
    let counts = call!(0x136f140, count * 2);
    let size = count * 2;
    let starts = r64(out);
    w64(out + 0x10, counts);
    call!(0x1a28750, starts, 0u8, size);
    call!(0x1a28750, r64(out + 0x10), 0u8, size);
    let next = |item: u16| r16(r64(input + 4) + item as u64 * 0xa0 + 0x14);
    let mut list = 0u16;
    while (list as u32) < lists {
        let mut item = list;
        loop {
            let at = r64(out) + list as u64 * 2 + 2;
            w16(at, r16(at).wrapping_add(1));
            let at = r64(out + 0x10) + item as u64 * 2 + 2;
            w16(at, r16(at).wrapping_add(1));
            item = next(item);
            if item == 0xffff { break; }
        }
        list = list.wrapping_add(1);
    }
    if lists != 0 {
        let mut k = 0u16;
        loop {
            let at = k as u64 * 2;
            k = k.wrapping_add(1);
            for table in [out, out + 0x10] {
                let base = r64(table);
                w16(base + at + 2, r16(base + at + 2).wrapping_add(r16(base + at)));
            }
            if (k as u32) >= lists { break; }
        }
    }
    let total = r16(r64(out) + lists as u64 * 2) as u64;
    let items = call!(0x136f140, total * 2);
    w64(out + 8, items);
    let owners = call!(0x136f140, total * 2);
    w64(out + 0x18, owners);
    let mut room = size.wrapping_add(0xf);
    if room <= size { room = 0x0fff_ffff_ffff_fff0; }
    room &= !0xf;
    call!(0x1a21ef0);
    let scratch = f.lower(f.at(-0x48).wrapping_sub(room)) + 0x20;
    call!(0x1a282e0, scratch, r64(out + 0x10), size);
    let mut list = 0u16;
    while (list as u32) < lists {
        let mut item = list;
        let mut end = r16(r64(out) + list as u64 * 2 + 2) as u32;
        loop {
            end = end.wrapping_sub(1);
            w16(r64(out + 8) + end as u64 * 2, item);
            let place = r16(scratch + item as u64 * 2) as u64;
            w16(r64(out + 0x18) + place * 2, list);
            w16(scratch + item as u64 * 2, (place as u16).wrapping_add(1));
            item = next(item);
            if item == 0xffff { break; }
        }
        list = list.wrapping_add(1);
    }
});

/// The lengths of the three rows of a 4x4 matrix go to `scale`, the normalized rows (3x3, packed) to `packed`; a row's
/// direction is normalized by its length including the fourth lane.
unsafe fn split_rows(matrix: u64, scale: u64, packed: u64) {
    let one = rd::<f32>(img(0x263ffc8));
    let rows: [[f32; 4]; 3] = [rd(matrix), rd(matrix + 0x10), rd(matrix + 0x20)];
    let squares = rows.map(|v| v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    for k in 0..3u64 { wr(scale + k * 4, squares[k as usize].sqrt()); }
    for k in 0..3usize {
        let v = rows[k];
        let factor = one / (v[3] * v[3] + squares[k]).sqrt();
        for j in 0..3usize { wr(packed + (k * 3 + j) as u64 * 4, factor * v[j]); }
    }
}

/// Splits a 4x4 transform into the lengths of its three rows (scale), a quaternion of the normalized rows (0x2eeb70) and
/// the translation.
port!(0x11c16e0, decompose_transform(matrix: u64, translation: u64, rotation: u64, scale: u64) -> u64 {
    let f = Frame::exact(0xa8);
    let packed = f.at(-0x88);
    split_rows(matrix, scale, packed);
    call!(0x2eeb70, rotation, packed);
    let x = r32(matrix + 0x30);
    w32(translation + 4, r32(matrix + 0x34));
    w32(translation + 8, r32(matrix + 0x38));
    w32(translation, x);
    x as u64
});

/// Detaches a node from its hierarchy lists (at 0xd8); first, unless `keep`, its world transform (rows at 0x10) is turned
/// into the local scale, rotation and translation.
port!(0x115b720, detach_node(this: u64, keep: u8) -> u64 {
    let f = Frame::exact(0xd8);
    if r64(this + 0x60) != 0 && keep == 0 {
        let translation = f.at(-0xa8);
        let rotation = f.at(-0x98);
        let scale = f.at(-0xb8);
        let identity = r128(img(0x2643320));
        w64(translation, 0);
        w32(translation + 8, 0);
        w128(rotation, identity);
        w64(scale, 0);
        w32(scale + 8, 0);
        call!(0x11c18e0, this);
        let packed = f.at(-0x88);
        split_rows(this + 0x10, scale, packed);
        call!(0x2eeb70, rotation, packed);
        w32(translation, r32(this + 0x40));
        w32(translation + 8, r32(this + 0x48));
        w32(translation + 4, r32(this + 0x44));
        call!(0x11c10b0, this, translation, rotation, scale);
    }
    let child = r64(this + 0x130);
    let node = this + 0xd8;
    let parent = r64(node + 0x18);
    if parent != 0 && r64(parent + 0x20) == node { w64(parent + 0x20, r64(node + 8)); }
    let next = r64(node + 8);
    if next != 0 { w64(next + 0x10, r64(node + 0x10)); }
    let previous = r64(node + 0x10);
    if previous != 0 { w64(previous + 8, r64(node + 8)); }
    w64(node + 0x10, 0);
    w64(node + 8, 0);
    w64(node + 0x18, 0);
    let mut result = 0u64;
    if keep == 0 {
        w64(this + 0x130, 0);
        w64(this + 0x60, 0);
        result = callp!({ r64(r64(this) + 8) }, this);
    }
    if child != 0 { result = callp!({ r64(r64(this) + 0x28) }, this); }
    result
});

/// Returns a small block (capacity up to 32 pointers, heap-owned bit clear) to the shared free list, else frees it.
unsafe fn release_block(block: u64, flags: u32, capacity: u32) {
    if flags & 0x8000_0000 == 0 && capacity.wrapping_mul(8) <= 0x100 {
        pool_block(block);
    } else {
        call!(0x280220, block, 0u64);
    }
}

/// Puts a block on the shared free list under its spin lock, or frees it when the list is full. Gives what rax is left as.
unsafe fn pool_block(block: u64) -> u64 {
    let lock = &*(img(0x3014380) as *const core::sync::atomic::AtomicU32);
    if lock.swap(1, core::sync::atomic::Ordering::SeqCst) == 1 {
        loop {
            while r32(img(0x3014380)) != 0 {}
            if lock.swap(1, core::sync::atomic::Ordering::SeqCst) != 1 { break; }
        }
    }
    if r32(img(0x3014390)) < r32(img(0x3014394)) {
        let head = r64(img(0x3014388));
        w64(block, head);
        w32(img(0x3014390), r32(img(0x3014390)).wrapping_add(1));
        w64(img(0x3014388), block);
        w32(img(0x3014380), 0);
        return head;
    }
    w32(img(0x3014380), 0);
    call!(0x280220, block, 0u64)
}

/// Steps the two-slot (current / next) playback of a track list; each slot goes 0 empty, 1 to load, 2 loaded, 3 ending,
/// 4 done.
port!(0xc6ece0, advance_playlist(this: u64) -> u64 {
    let playlist = r64(this + 0x60);
    let mut cursor = r32(this + 0x2ec);
    if cursor >= r32(playlist + 4) { return playlist; }
    let slot = |index: u32| this + (index & 1) as u64 * 0x108;
    let state = |index: u32| slot(index) + 0x374;
    let mut finished = false;
    let first = state(cursor);
    let value = r32(first);
    let mut result = value as u64;
    if value == 4 {
        w32(first, 0);
        let track = r32(this + 0x2e8) as u64 * 0x38 + this;
        let data = r64(track + 0xf8);
        result = data;
        if r32(data + 0x10) != 0 {
            let time = i32r(data);
            result = time as u32 as u64;
            if time >= i32r(track + 0x110) {
                let limit = i32r(track + 0x114);
                if (limit <= 0 || time < limit) && r32(track + 0x104) != 0 { w32(track + 0x114, time as u32); }
            }
        }
        w32(this + 0x2ec, r32(this + 0x2ec).wrapping_add(1));
        cursor = r32(this + 0x2ec);
    } else if value == 3 {
        finished = true;
    }
    w32(this + 0x2f0, cursor);
    w32(this + 0x300, 0);
    let mut cursor = r32(this + 0x2ec);
    let first = state(cursor);
    if r32(first) == 0 {
        w32(first, 1);
        cursor = r32(this + 0x2ec);
    }
    let current = state(cursor);
    if r32(current) == 1 {
        call!(0xc6ef70, this, cursor);
        w32(current, 2);
        cursor = r32(this + 0x2ec);
    }
    call!(0xc707f0, this, cursor);
    result = call!(0xc70df0, this);
    let mut due = result as u8 != 0;
    if !due {
        if r32(current) == 3 {
            let end = r32(this + 0x2f8);
            result = end as u64;
            due = i32r(this + 0x34c) >= end as i32;
        } else {
            let cursor = r32(this + 0x2ec);
            let playlist = r64(this + 0x60);
            let last = r32(playlist + 4).wrapping_sub(1);
            result = last as u64;
            if cursor < last {
                let item = cursor as u64 * 0x13c + playlist;
                let mut end = r32(item + 0x54);
                let mut moving = r32(item + 0x4c) != end;
                if !moving {
                    end = r32(item + 0x120);
                    moving = r32(item + 0x118) != end;
                }
                result = end as u64;
                if moving {
                    result = call!(0xc70540, this);
                    if result as u8 != 0 { w32(current, 3); }
                }
            }
        }
    }
    if due {
        w32(current, 4);
        result = call!(0xc70770, this, r32(this + 0x2ec));
    }
    if !finished && r32(first) != 3 { return result; }
    w32(this + 0x2f0, r32(this + 0x2f0).wrapping_add(1));
    let mut cursor = r32(this + 0x2f0);
    let next = slot(cursor);
    if r32(next + 0x374) == 0 {
        call!(0xc6c030, r32(this + 0x2e8) as u64 * 0x38 + 0xf8 + this);
        callp!({ r64(r64(next + 0x368) + 8) }, next + 0x368);
        w32(next + 0x374, 1);
        cursor = r32(this + 0x2f0);
    }
    let next = state(cursor);
    let value = r32(next);
    if value == 1 {
        call!(0xc6ef70, this, cursor);
        w32(next, 2);
        cursor = r32(this + 0x2f0);
        call!(0xc707f0, this, cursor);
    } else if value == 2 {
        call!(0xc707f0, this, cursor);
    }
    call!(0xc6d890, this)
});

/// Takes a record from the free list at 0x37f8428, first adding a block of 0x200 records when the list is empty.
port!(0x122e280, take_event_group(a: u64, b: u64) -> u64 {
    let mut record = r64(img(0x37f8428));
    if record == 0 {
        let raw = call!(0x136f140, 0x8008u64);
        let mut block = 0u64;
        if raw != 0 {
            block = raw + 8;
            w64(raw, 0x200);
            for k in 0..0x200u64 {
                let at = block + k * 0x40;
                w64(at + 0x10, 0);
                w64(at + 0x18, 0);
                w32(at + 0x20, 4);
                w64(at + 0x28, 0);
                w64(at + 0x30, 0);
                w32(at + 0x38, 0xffff_ffff);
                w32(at, 0xffff_ffff);
                w32(at + 4, 0xffff_ffff);
                w64(at + 8, 0);
            }
        }
        let used = r32(img(0x2f7e678));
        let capacity = r32(img(0x2f7e680));
        w64(img(0x37f8428), block);
        record = block;
        if used >= capacity && used.wrapping_add(1) > capacity {
            let mut more = used.wrapping_sub(capacity).wrapping_add(1);
            let flags = r32(img(0x2f7e684));
            if flags & 0x7fff_ffff >= more { more = flags & 0x7fff_ffff; }
            let total = capacity.wrapping_add(more);
            let blocks = if (flags as i32) < 0 {
                call!(0x280320, r64(img(0x2f7e688)), (total as u64) << 3, 1u32)
            } else {
                call!(0x24bce0, img(0x3014380), r64(img(0x2f7e688)), capacity.wrapping_mul(8), total.wrapping_mul(8))
            };
            w32(img(0x2f7e680), r32(img(0x2f7e680)).wrapping_add(more));
            record = r64(img(0x37f8428));
            w64(img(0x2f7e688), blocks);
        }
        let blocks = r64(img(0x2f7e688));
        let used = r32(img(0x2f7e678)).wrapping_add(1);
        w32(img(0x2f7e678), used);
        w64(blocks.wrapping_add(used as u64 * 8).wrapping_sub(8), block);
        for k in 0..0x1ffu64 { w64(block + k * 0x40 + 0x30, block + (k + 1) * 0x40); }
        w64(block + 0x7ff0, 0);
    }
    w64(img(0x37f8428), r64(record + 0x30));
    w32(record + 0x18, 0);
    w64(record + 0x28, 0);
    w64(record + 0x30, 0);
    w32(record + 0x38, 0xffff_ffff);
    record
});

// ---- per-player values of script data tables (kind at 0x18, set mask at 0x1c, list at 0x20..0x30) ----

/// Whether the table id at 0x18 names a table of `kind`.
unsafe fn holds_kind(this: u64, kind: u32) -> bool {
    let id = i32r(this + 0x18) as i64;
    (id as u32).wrapping_sub(1) <= 0x51 && r32(img(0x26405c0).wrapping_add((id * 4) as u64)) == kind
}

/// "wrong type" report: a formatter holding the type's name, raised with 0xa90aa0. Returns what is left in rax.
unsafe fn report_wrong_type(name: u64, length: u32, formatter: u64, view: u64, level: u64) -> u64 {
    call!(0x280b70, formatter, 0x50u64, 1u32);
    w64(view + 8, length as u64);
    w64(view, img(name));
    call!(0x282620, formatter, view);
    w32(level, 1);
    call!(0xa90aa0, level);
    let mut result = (r32(formatter + 4) & 3) as u64;
    if result == 3 { result = call!(0x280220, r64(formatter + 8), 0u64); }
    result
}

/// Room for as many entries as the mask has bits set (0x30efc0), before they are added.
unsafe fn reserve_for_mask(this: u64, mask: u64, grow: u32) {
    let wanted = call!(0x30efc0, r32(mask)) as u32;
    let capacity = r32(this + 0x28);
    if wanted > capacity {
        let step = capacity.wrapping_add(r32(this + 0x2c));
        call!(grow, this + 0x20, if step >= wanted { step } else { wanted }, 0u32, 0u32);
    }
}

/// The capacity to grow to when a list of `count` entries takes one more.
unsafe fn grown_capacity(this: u64, count: u32) -> u32 {
    let capacity = r32(this + 0x28);
    let need = count.wrapping_sub(capacity).wrapping_add(1);
    let step = r32(this + 0x2c);
    (if step >= need { step } else { need }).wrapping_add(capacity)
}

/// Sets `value` for every player of the mask in a list of (32-bit value, player) entries.
unsafe fn set_word_for_players(this: u64, mask: u64, value: u64, kind: u32, name: u64, length: u32, grow: u32) -> u64 {
    let f = Frame::exact(0xb8);
    if !holds_kind(this, kind) { return report_wrong_type(name, length, f.at(-0x80), f.at(-0x98), f.at(-0x88)); }
    reserve_for_mask(this, mask, grow);
    for player in 0..0x10u32 {
        if r32(mask) & (1u32 << player) == 0 { continue; }
        let mut count = r32(this + 0x20);
        let mut found = false;
        let mut k = 0u32;
        while k < count {
            let entry = r64(this + 0x30) + k as u64 * 8;
            if r32(entry + 4) == player {
                found = true;
                w32(entry, r32(value));
            }
            count = r32(this + 0x20);
            k += 1;
        }
        if found { continue; }
        let at = count as u64 * 8;
        if count.wrapping_add(1) > r32(this + 0x28) {
            let capacity = grown_capacity(this, count);
            call!(grow, this + 0x20, capacity, count, 1u32);
        } else {
            w64(r64(this + 0x30) + at, 0);
        }
        w32(this + 0x20, r32(this + 0x20).wrapping_add(1));
        w64(r64(this + 0x30) + at, 0);
        let last = r32(this + 0x20).wrapping_sub(1) as u64 * 8;
        w32(last + r64(this + 0x30) + 4, player);
        w32(last + r64(this + 0x30), r32(value));
    }
    let players = r32(mask);
    w32(this + 0x1c, r32(this + 0x1c) | players);
    players as u64
}

/// Script "set Bool for players".
port!(0xc25e80, set_bool_for_players(this: u64, mask: u64, value: u64) -> u64 {
    set_word_for_players(this, mask, value, 5, 0x26eee50, 4, 0xaba360)
});
/// Script "set Color for players".
port!(0xc26110, set_color_for_players(this: u64, mask: u64, value: u64) -> u64 {
    set_word_for_players(this, mask, value, 6, 0x2698898, 5, 0xaba790)
});
/// Script "set Control for players".
port!(0xc263a0, set_control_for_players(this: u64, mask: u64, value: u64) -> u64 {
    set_word_for_players(this, mask, value, 7, 0x2647c10, 7, 0xaba260)
});
/// Script "set Fixed for players".
port!(0xc26630, set_fixed_for_players(this: u64, mask: u64, value: u64) -> u64 {
    set_word_for_players(this, mask, value, 4, 0x26e39d8, 5, 0xaba8a0)
});
/// Script "set Int for players".
port!(0xc268c0, set_int_for_players(this: u64, mask: u64, value: u64) -> u64 {
    set_word_for_players(this, mask, value, 3, 0x26e3a60, 3, 0xaba260)
});
/// Script "set Unit for players".
port!(0xc274b0, set_unit_for_players(this: u64, mask: u64, value: u64) -> u64 {
    set_word_for_players(this, mask, value, 8, 0x264d860, 4, 0xaba680)
});

/// Assigns the engine string `text` to the string object `target` (through a (chars, length) view at `view`).
unsafe fn assign_string(target: u64, text: u64, view: u64) {
    let mut chars = text + 8;
    if r32(text + 4) >> 1 & 1 != 0 { chars = r64(chars); }
    let length = (r32(text) >> 2) as u64;
    w64(view, chars);
    w64(view + 8, length);
    call!(0x282620, target, view);
}

/// Sets the string for every player of the mask in a list of 24-byte entries (string, player at 0x10).
unsafe fn set_string_for_players(this: u64, mask: u64, text: u64, grow: u32, append: u32, found_view: u64, new_view: u64) {
    reserve_for_mask(this, mask, grow);
    for player in 0..0x10u32 {
        if r32(mask) & (1u32 << player) == 0 { continue; }
        let mut count = r32(this + 0x20);
        let mut found = false;
        let mut k = 0u32;
        while k < count {
            let entry = r64(this + 0x30) + k as u64 * 24;
            if r32(entry + 0x10) == player {
                assign_string(entry, text, found_view);
                found = true;
            }
            count = r32(this + 0x20);
            k += 1;
        }
        if found { continue; }
        if count.wrapping_add(1) > r32(this + 0x28) {
            let capacity = grown_capacity(this, count);
            call!(grow, this + 0x20, capacity, count, 1u32);
        } else {
            call!(append, this + 0x20, count, 1u32);
        }
        w32(this + 0x20, r32(this + 0x20).wrapping_add(1));
        let entry = r64(this + 0x30) + count as u64 * 24;
        w32(entry, 1);
        w64(entry + 4, 0x21);
        w64(entry + 0xc, 0);
        let last = r32(this + 0x20).wrapping_sub(1) as u64 * 24;
        w32(last + r64(this + 0x30) + 0x10, player);
        assign_string(r64(this + 0x30) + last, text, new_view);
    }
}

/// Script "set String for players".
port!(0xc26b50, set_string_value_for_players(this: u64, mask: u64, text: u64) -> u64 {
    let f = Frame::exact(0xc8);
    if !holds_kind(this, 2) { return report_wrong_type(0x26e3b0c, 6, f.at(-0x80), f.at(-0x98), f.at(-0x88)); }
    set_string_for_players(this, mask, text, 0xabaac0, 0xab93f0, f.at(-0xa8), f.at(-0x98));
    let players = r32(mask);
    w32(this + 0x1c, r32(this + 0x1c) | players);
    players as u64
});

/// Script "set Text for players": like the String setter, then 0x1149c70 refreshes every listed player's text.
port!(0xc26e50, set_text_value_for_players(this: u64, mask: u64, text: u64) -> u64 {
    let f = Frame::exact(0xd8);
    w64(f.at(0x10), mask);
    if !holds_kind(this, 1) { return report_wrong_type(0x2660bd8, 4, f.at(-0x90), f.at(-0xa8), f.at(-0x98)); }
    set_string_for_players(this, mask, text, 0xaba9a0, 0xab9320, f.at(-0xb8), f.at(-0xa8));
    let players = r32(mask);
    let mut result = players as u64;
    w32(this + 0x1c, r32(this + 0x1c) | players);
    let count = i32r(this + 0x20);
    let mut k = 0i32;
    while k < count {
        let entries = r64(this + 0x30);
        let players = r32(mask);
        result = players as u64;
        if players >> (r32(entries + k as u64 * 24 + 0x10) & 0x1f) & 1 != 0 {
            let style = f.at(8);
            w32(style, r32(img(0x3762b30)));
            result = call!(0x1149c70, entries + k as u32 as u64 * 24, style);
        }
        k += 1;
    }
    result
});

/// For every entry of type 0x2d of the actor: resolves its two names, raises an event on the matching parts of the
/// scene's objects and, when the unit's light is "DefaultLight" or that name, switches it over.
port!(0xdb4780, apply_light_entries(this: u64, actor: u64, side: u8) {
    let f = Frame::exact(0x118);
    let scene = call!(0xd5d580, this);
    if scene == 0 { return; }
    let found = f.at(-0xd0);
    w32(found + 0xc, 0x20);
    w32(found, 0);
    w32(found + 8, 0);
    w64(found + 0x10, 0);
    call!(0x1f331c0, scene, 1u32, found);
    let mut i = r32((r64(actor) & !0x1f) + 0xd0).wrapping_sub(1) as i32 as i64;
    while i >= 0 {
        let entry = r64((r64(actor) & !0x1f) + 0xe0).wrapping_add((i << 5) as u64);
        i -= 1;
        if r32(entry) != 0x2d { continue; }
        let side = side as u64;
        let target = entry + (side + 1) * 8;
        let name = f.at(-0xd8);
        call!(0x5e01a0, name, entry + ((side ^ 1) + 1) * 8);
        let handle = f.at(-0xe0);
        w64(handle, 0x10);
        let kind = f.at(0x20);
        w8(kind, 0x10);
        let other = call!(0x5e01a0, f.at(-0x58), target);
        call!(0x20222d0, handle, other, kind, 0u8);
        if r64(handle) & !0x1f == 0 {
            let kind = f.at(-0xe8);
            w8(kind, 0x10);
            call!(0x20222d0, handle, name, kind, 0u8);
            if r64(handle) & !0x1f == 0 { continue; }
        }
        let mut at = r64(found + 0x10);
        let end = at + r32(found) as u64 * 8;
        while at != end {
            let object = r64(at);
            let parts = callp!({ r64(r64(object) + 0x148) }, object) as u32;
            for k in 0..parts as u64 {
                let part = r64(r64(object + 0x198) + k * 8);
                if r64(part + 0xd8) != r64(target) { continue; }
                let value = r64(name);
                w64(f.at(-0x50), value);
                let event = f.at(-0xa8);
                w64(event + 0x28, value);
                let table = r64(scene);
                w32(event + 0x10, 0);
                w32(event + 0x18, 0);
                w64(event + 0x20, 0);
                w32(event, 0x17);
                w32(event + 4, 0x10101);
                w16(event + 8, 0);
                w32(event + 0x1c, 0x20);
                callp!({ r64(table + 0x48) }, scene, event, 8u32, part, 0u64);
                let block = r64(event + 0x20);
                if block != 0 {
                    release_block(block, r32(event + 0x1c), r32(event + 0x18));
                    w64(event + 0x20, 0);
                }
            }
            at += 8;
        }
        if r32(img(0x37dc298)) & 1 == 0 {
            let view = f.at(-0x78);
            w64(view + 8, 0xc);
            w32(img(0x37dc298), r32(img(0x37dc298)) | 1);
            w64(img(0x37dc290), 0);
            w64(view, img(0x26723b8));
            let hash = call!(0x2d2f90, img(0x26723b8), 0xcu32, 0x18273645u32) as u32;
            call!(0x2d3c30, img(0x37dc290), view, hash);
            call!(0x1a21ec4, img(0x25ec950));
        }
        let current = r64(r64(this + 0x1f0) + 0xa78);
        let light = if current != 0 {
            current + 0x30
        } else {
            if r32(img(0x338abb0)) & 1 == 0 {
                w64(img(0x338aba8), 0);
                w32(img(0x338abb0), r32(img(0x338abb0)) | 1);
                call!(0x1a21ec4, img(0x25d2650));
            }
            img(0x338aba8)
        };
        let light = r64(light);
        if light == r64(img(0x37dc290)) || light == r64(target) {
            let value = r64(name);
            let string = if value != 0 && r64(value + 0x30) != 0 { r64(value + 0x30) + 0x18 } else { img(0x2f2f7d0) };
            let mut chars = string + 8;
            if r32(string + 4) >> 1 & 1 != 0 { chars = r64(chars); }
            let view = f.at(-0x68);
            w64(view, chars);
            w64(view + 8, (r32(string) >> 2) as u64);
            call!(0x80f950, r64(this + 0x1f0), view, 1u8, 0x10u8);
            call!(0x812520, r64(this + 0x1f0), r64(this + 0x1e8));
        }
        let held = r64(handle);
        if held & !0x1f != 0 {
            let object = held & !0x1f;
            let count = &*((object + 0x78) as *const core::sync::atomic::AtomicU32);
            if count.fetch_sub(0x100, core::sync::atomic::Ordering::SeqCst) == 0x100 { call!(0x16046d0, object); }
        }
    }
    let data = r64(found + 0x10);
    if data != 0 { release_block(data, r32(found + 0xc), r32(found + 8)); }
});

/// Switches bit 1 of byte 0x48; when the effective state (bit 6 unless hidden by bit 2) changes, tells the chain of
/// owners and the unit's own vtable, then applies the cached "Enabled" entry.
port!(0x1452cb0, set_enabled(this: u64, wide_on: u64) -> u64 {
    let f = Frame::exact(0x48);
    let on = wide_on as u8;
    let flags = r8(this + 0x48);
    let half = flags >> 1;
    let gate = if on == 0 { !half } else { half };
    if gate & 1 != 0 { return (!half) as u64; }
    let old = if !half & 1 != 0 { 0 } else { (flags >> 6) & 1 };
    let changed = if on == 0 { flags & 0xfd } else { flags | 2 };
    w8(this + 0x48, changed);
    let new = if !(changed >> 1) & 1 != 0 { 0 } else { (changed >> 6) & 1 };
    let mut rdx = wide_on;
    if old != new {
        w8(this + 0x49, r8(this + 0x49) | 0x10);
        if let Some(mut node) = linked_node(r64(this + 0x40)) {
            while node != 0 {
                call!(0x14545d0, node, new as u64);
                match linked_node(r64(node + 0x20)) { Some(next) => node = next, None => break }
            }
        }
        call!(0x1452070, this, 0u8);
        let slot = if new != 0 { 0x1a0 } else { 0x1a8 };
        callp!({ r64(r64(this) + slot) }, this);
        rdx = 0;
    }
    mark_owner_chain(this, rdx);
    apply_named_definition(&f, this, 0x3a96b58, 0x2644c98, 7)
});

/// Whether the two key slots may be swapped for slot `slot`: same owner, both keys set, equal value and time; otherwise,
/// for a slot that is its own and at time 0, asks 0x1436cd0 and reports "UI/Error/TriggerDialog/SelfRelative".
port!(0x143f5c0, check_relative_slot(this: u64, slot: u32) -> u64 {
    let f = Frame::exact(0x1a8);
    let result = callp!({ r64(r64(this) + 0x148) }, this);
    if result as u8 == 0 { return result & !0xff; }
    let scale = rd::<f32>(img(0x2695558));
    let epsilon = rd::<f32>(img(0x2643304));
    let mask = r32(img(0x2643330));
    let small = |x: f32| !(f32::from_bits(x.to_bits() & mask) >= epsilon);
    let entry = this + ((slot as u64) << 4);
    let key = r16(entry + 0x70) as i16;
    let owner = r64(entry + 0x68);
    let time = rd::<f32>(entry + 0x74);
    let value = key as i32 as f32 * scale;
    let other = match slot { 0 => 2u32, 1 => 3, 2 => 0, 3 => 1, _ => 4 };
    let other_entry = this + other as u64 * 2 * 8;
    let other_key = r16(other_entry + 0x70) as i16;
    let other_owner = r64(other_entry + 0x68);
    let other_value = other_key as i32 as f32 * scale;
    let own = owner == this && small(time);
    let same = owner == other_owner && key as u16 & 0xf7ff != 0 && other_key as u16 & 0xf7ff != 0
        && small(value - other_value) && small(time - rd::<f32>(other_entry + 0x74));
    let left = ((other_key as i32 as u32) & !0xff) as u64;
    if !own { return if same { 1 } else { left }; }
    let answer = call!(0x1436cd0, this, slot, value.to_bits());
    if other == answer as u32 {
        if other_owner == this || answer as u32 == 4 { return answer & !0xff; }
        return 1;
    }
    let holder = f.at(8);
    w64(holder, this);
    let dialog = call!(0x645400, f.at(-0xc8));
    if r8(dialog + 0xa4) == 0 {
        if r8(dialog + 0xa5) == 0 {
            let target = r64(dialog + 0x90);
            let view = f.at(-0x168);
            w64(view, img(0x2679998));
            w64(view + 8, 0x23);
            call!(0x2819e0, target, view);
        } else {
            let formatter = f.at(-0x158);
            call!(0x280b70, formatter, 0x80u64, 1u32);
            let view = f.at(-0x188);
            w64(view + 8, 0x23);
            w64(view, img(0x2679998));
            call!(0x2819e0, formatter, view);
            let flags = r32(formatter + 4);
            let chars = if flags >> 1 & 1 != 0 { r64(formatter + 8) } else { formatter + 8 };
            let text = f.at(-0x178);
            w64(text, chars);
            w64(text + 8, (r32(formatter) >> 2) as u64);
            call!(0x2f7fe0, dialog + 0x88, text);
            let flags = r32(formatter + 4);
            if flags & 2 != 0 && flags & 1 != 0 { call!(0x280220, r64(formatter + 8), 0u64); }
            w32(formatter + 4, 0xa);
            w32(formatter, 4);
            w64(formatter + 8, 0xbad);
        }
    }
    call!(0x89b1b0, dialog, holder);
    call!(0x2f7c20, f.at(-0x40));
    let mut result = (r32(f.at(-0xc4)) & 3) as u64;
    if result == 3 { result = call!(0x280220, r64(f.at(-0xc0)), 0u64); }
    result & !0xff
});

/// Re-shapes a texture-like object (width, height, mode, format, mip count), checks its sizes and switches the helper
/// at 0x68 between the empty one and a 0x38 one, then lets it rebuild.
port!(0xc9cd20, set_texture_shape(this: u64, mode: u32, width: u32, height: u32, depth: u32, a6: u32, format: u32, a8: u32, a9: u32) -> u64 {
    callp!({ r64(r64(this) + 0x58) }, this, 0u64);
    if width > 0x2000 || height > 0x2000 || depth > 0xff || a9 > 0xe { return 0x20010000; }
    let device = call!(0xc8d280, r64(img(0x3763520)));
    let mut format = format;
    if format == 8 {
        if r8(device + 0x4c) & 1 == 0 && r8(device + 0x74) & 1 != 0 { format = 0x12; }
    } else if format == 9 {
        if r8(device + 0x50) & 1 == 0 && r8(device + 0x78) & 1 != 0 { format = 0x13; }
    }
    w32(this + 0x5c, r32(this + 0x5c) & 0xffc03c00);
    w8(this + 0x74, depth as u8);
    w32(this + 0x58, ((height & 0x3fff) << 14) | (width & 0x3fff) | (mode << 28));
    w32(this + 0x5c, r32(this + 0x5c) | (((((a9 & 0xf) << 12) | (a6 & 0xf)) << 6) | (format & 0x3f)));
    w16(this + 0x72, a8 as u16);
    let mut flags = r32(this + 0x5c);
    if flags & 0x3c0 == 0 {
        loop {
            let level = (flags >> 6) & 0xf;
            if width >> level == 0 && height >> level == 0 { break; }
            flags ^= (flags.wrapping_add(0x40) ^ flags) & 0x3c0;
            w32(this + 0x5c, flags);
        }
    }
    if mode != 1 {
        flags &= 0xfffc3fff;
        w32(this + 0x5c, flags);
        let least = if format.wrapping_sub(4) <= 2 { 4 } else { 1 };
        let side = width.min(height);
        if side.wrapping_shr(((flags >> 6) & 0xf).wrapping_sub(1)) < least {
            loop {
                flags ^= (flags.wrapping_add(0x4000) ^ flags) & 0x3c000;
                let dropped = (flags >> 14) & 0xf;
                let level = ((flags >> 6) & 0xf).wrapping_sub(dropped).wrapping_sub(1);
                if !(side.wrapping_shr(level) < least) { break; }
            }
            w32(this + 0x5c, flags);
        }
    }
    let compressed = |flags: u32| ((((flags as i32) << 26) >> 26) as u32).wrapping_sub(4) <= 2;
    let power_of_two = |size: u32| {
        let high = size >> 14;
        size.wrapping_sub(1) & size & 0x3fff == 0 && high.wrapping_sub(1) & high & 0x3fff == 0
    };
    if r8(device + 0x29) != 0 && (compressed(flags) || call!(0xc9cba0, this) as u8 > 1) && !power_of_two(r32(this + 0x58)) {
        call!(0x27c9f0, 5u8);
        return 0x20070003;
    }
    let options = r64(img(0x3764418));
    let mut wanted = 1u32;
    'decide: {
        if r8(options + 0xb8) == 0 || r8(img(0x37638e1)) == 0 { wanted = 0; break 'decide; }
        let usage = r16(this + 0x72);
        if usage & 2 == 0 && (r32(this + 0x58) & 0xf000_0000 != 0 || usage & 0x11 != 0) { wanted = 0; break 'decide; }
        if (usage >> 11) & 1 != 0 { wanted = 0; break 'decide; }
        let size = r32(this + 0x58);
        if ((size as i32 >> 28) as u32) & 0xffff_fffd != 0 { wanted = 0; break 'decide; }
        if compressed(r32(this + 0x5c)) {
            if size & 0x3fff >= 4 && size & 3 != 0 { wanted = 0; break 'decide; }
            let high = size >> 14;
            if high & 0x3fff >= 4 && high & 3 != 0 { wanted = 0; break 'decide; }
        }
        if call!(0xc9cba0, this) as u8 > 1 && !power_of_two(r32(this + 0x58)) { wanted = 0; }
    }
    let helper = r64(this + 0x68);
    let kind = callp!({ r64(r64(helper)) }, helper) as u32;
    if wanted != kind {
        let helper = r64(this + 0x68);
        callp!({ r64(r64(helper) + 0x18) }, helper);
        if wanted == 0 {
            w64(this + 0x68, img(0x2f74c80));
        } else {
            let memory = call!(0x136f010, 0x38u64);
            let made = if memory != 0 { call!(0xcb6540, memory, this) } else { 0 };
            w64(this + 0x68, made);
            return callp!({ r64(r64(made) + 0x30) }, made, this);
        }
    }
    let helper = r64(this + 0x68);
    callp!({ r64(r64(helper) + 0x30) }, helper, this)
});

/// Advances a particle-like emitter: by `time` at once when `teleport`, else in `steps` sub-steps of `time` after `dt`,
/// keeping the last 8 positions' average at 0x250.
port!(0x1221e60, advance_emitter(this: u64, teleport: u8, steps: u32, time: f32, dt: f32, span: f32, rest: f32, a8: u64, position: u64, a10: u64) -> u64 {
    call!(0x1ef33c0, 0x15u64);
    w64(this + 0x3e0, 0);
    w32(this + 0x3dc, 0);
    w32(this + 0x3e8, 0);
    let mut k = 0u32;
    while k < r32(this + 0x160) {
        w32(r64(this + 0x3f0) + k as u64 * 4, 0);
        k += 1;
    }
    let world = call!(0x129bc60, this);
    let (x, y, z) = (rd::<f32>(world + 0x30), rd::<f32>(world + 0x34), rd::<f32>(world + 0x38));
    let dx = x - rd::<f32>(this + 0x194);
    let dy = y - rd::<f32>(this + 0x198);
    let dz = z - rd::<f32>(this + 0x19c);
    let spawn = |count: u32| {
        if count != 0 || r32(this + 0x168) != 0 || callp!({ r64(r64(this) + 0x88) }, this) as u32 != 0 {
            callp!({ r64(r64(this) + 0x98) }, this, time, a8, a10);
        }
    };
    if teleport != 0 {
        wr(this + 0x1a0, x);
        wr(this + 0x1a4, y);
        wr(this + 0x1a8, z);
        let count = call!(0x1222470, this, time, 1u8) as u32;
        if count != 0 { wr(this + 0x3e8, span / count as u64 as f32); }
        callp!({ r64(r64(this) + 0x70) }, this);
        call!(0x1222360, this, time, time);
        spawn(count);
    } else {
        callp!({ r64(r64(this) + 0x70) }, this);
        w32(this + 0x1a0, r32(this + 0x194));
        w32(this + 0x1a4, r32(this + 0x198));
        w32(this + 0x1a8, r32(this + 0x19c));
        wr(this + 0x198, y);
        wr(this + 0x194, x);
        wr(this + 0x19c, z);
        let count = call!(0x1222470, this, dt, 1u8) as u32;
        if count != 0 {
            let share = rd::<f32>(img(0x263ffc8)) / count as u64 as f32;
            wr(this + 0x3dc, share * dx);
            wr(this + 0x3e0, share * dy);
            wr(this + 0x3e4, share * dz);
            wr(this + 0x3e8, share * span);
        }
        if steps == 0 {
            call!(0x1222360, this, dt, dt);
            wr(this + 0x3d8, dt + rd::<f32>(this + 0x3d8));
        } else {
            if (r32(this + 0x120) >> 3) & 1 != 0 && r8(r64(this + 8) + 0x3a2) != 0 {
                let slot = r8(this + 0x260).wrapping_add(1) & 7;
                let point = [rd::<f32>(position), rd::<f32>(position + 4), rd::<f32>(position + 8), 1.0f32];
                w8(this + 0x260, slot);
                wr(this + (slot as u64 + 0x1b) * 16, point);
                wr(this + 0x230 + r8(this + 0x260) as u64 * 4, time);
                w64(this + 0x250, 0);
                w64(this + 0x258, 0);
                let mut weight = 0.0f32;
                for i in 0..8u64 {
                    let sample = this + 0x1b0 + i * 16;
                    for lane in 0..4u64 {
                        wr(this + 0x250 + lane * 4, rd::<f32>(sample + lane * 4) + rd::<f32>(this + 0x250 + lane * 4));
                    }
                    weight += rd::<f32>(this + 0x230 + i * 4);
                }
                if weight > 0.0 {
                    // one Newton step on the processor's approximate reciprocal
                    use core::arch::x86_64::*;
                    let w = _mm_set1_ps(weight);
                    let r = _mm_rcp_ps(w);
                    let r = _mm_sub_ps(_mm_add_ps(r, r), _mm_mul_ps(_mm_mul_ps(r, r), w));
                    let sum = _mm_loadu_ps((this + 0x250) as *const f32);
                    _mm_storeu_ps((this + 0x250) as *mut f32, _mm_mul_ps(r, sum));
                }
            }
            let mut at = time - rd::<f32>(this + 0x3d8);
            call!(0x1222360, this, at, dt);
            for i in 0..steps {
                if i != 0 {
                    at += time;
                    call!(0x1222360, this, at, dt);
                }
                spawn(count);
            }
            w32(this + 0x3d8, 0);
            if rest > rd::<f32>(img(0x2649f98)) {
                at += rest;
                at += rd::<f32>(img(0x2649fa0));
                call!(0x1222360, this, at, dt);
                wr(this + 0x3d8, rest);
            }
        }
    }
    call!(0x1ef3420, 0x15u64)
});

/// After loading: numbers the records, resolves their names to ids (0x11bbd80), links the references by 16-bit key and
/// rebuilds the two parallel lists sorted by that key; then drops the object at 0x188.
port!(0x1198d90, resolve_loaded_references(this: u64) {
    let f = Frame::exact(0x58);
    let data = || r64(this + 0x70);
    let mut i = 0u32;
    while i < r32(data() + 0x10) {
        w32(r64(data() + 0x14) + i as u64 * 0x5c + 4, i);
        i += 1;
    }
    let out = f.at(8);
    let mut i = 0u32;
    while i < r32(data() + 0xe4) {
        let entry = r64(data() + 0xe8) + i as u64 * 0x14;
        let view = f.at(-0x38);
        w64(view, img(0x263ff08));
        w64(view + 8, 0);
        let name = r64(entry + 8);
        if name != 0 {
            w64(view, name);
            let mut length = 0u64;
            while r8(name + length) != 0 { length += 1; }
            w64(view + 8, length);
        }
        if call!(0x11bbd80, out, view) as u8 != 0 {
            w32(entry, r32(out));
            w16(r64(data() + 0xf4) + i as u64 * 2, r16(out));
        }
        i += 1;
    }
    let mut n = 0u32;
    while n < r32(data() + 0x318) {
        let reference = r64(data() + 0x31c) + n as u64 * 0x74;
        let key = r32(reference + 4);
        let mut found = u32::MAX;
        for j in 0.. {
            if !(j < r32(data() + 0xe4)) { break; }
            let entry = r64(data() + 0xe8) + j as u64 * 0x14;
            if r16(entry + 0x10) as u32 == key {
                found = r32(entry);
                break;
            }
        }
        w32(reference, found);
        n += 1;
    }
    let count = r32(data() + 0x318);
    if count != 0 {
        let bytes = count as u64 * 4;
        let room = (bytes + 0xf) & !0xf;
        call!(0x1a21ef0);
        let list = f.lower(f.at(-0x58).wrapping_sub(room)) + 0x20;
        let end = list + bytes;
        for k in 0..count {
            let key = r16(r64(data() + 0x31c) + k as u64 * 0x74);
            w16(list + k as u64 * 4 + 2, k as u16);
            w16(list + k as u64 * 4, key);
        }
        call!(0x1197d90, list, end, r8(out));
        let mut at = list + 4;
        while at < end {
            let key = r16(at);
            let mut before = at - 4;
            if !(r16(before) < key) {
                let item = r32(at);
                let mut place = at;
                loop {
                    w32(place, r32(before));
                    place = before;
                    if before <= list { break; }
                    before -= 4;
                    if !(key < r16(before)) { break; }
                }
                w32(place, item);
            }
            at += 4;
        }
        for k in 0..count as u64 {
            w16(r64(data() + 0x328) + k * 2, r16(list + k * 4));
            w16(r64(data() + 0x334) + k * 2, r16(list + k * 4 + 2));
        }
    }
    let held = r64(this + 0x188);
    if held != 0 {
        w64(this + 0x188, 0);
        callp!({ r64(r64(held) + 0x28) }, held);
    }
});

/// Restarts an emitter system: clears its counts, then decides bit 4 of 0x34c (every track is constant and none is
/// animated) and watches the sequence number of the model.
port!(0x12b3b90, restart_emitters(this: u64, second: u64, third: u64, fourth: u64) -> u64 {
    let f = Frame::exact(0x28);
    w32(this + 0x34c, r32(this + 0x34c) & 0xffff_fffe);
    w32(this + 0x34c, r32(this + 0x34c) | 6);
    w32(this + 0x120, r32(this + 0x120) | 0x1000);
    let mut i = 0u32;
    while i < r32(this + 0x160) {
        let back = r32(r64(this + 0x118) + 0xd10).wrapping_neg();
        call!(0x12260a0, this, i, back as u64, fourth);
        i += 1;
    }
    let model = call!(0x123be70, r64(this + 8));
    let still = |track: u64| {
        let (a, b) = (rd::<f32>(track + 8), rd::<f32>(track + 0xc));
        !(a < b || a > b)
    };
    'decide: {
        if (r32(this + 0x120) >> 7) & 1 != 0 {
            w32(this + 0x34c, r32(this + 0x34c) & 0xffff_ffef);
            break 'decide;
        }
        let track = r64(this + 0x268) + 0x194;
        let constant = still(track)
            && call!(0x11df760, model, r64(model + 0xa0), track) as u8 == 0
            && {
                let second = r64(this + 0x268) + 0x2c0;
                r16(second + 0xa) == r16(second + 8) && call!(0x12b39f0, model, r64(model + 0xa0), second) as u8 == 0
            };
        if constant {
            w32(this + 0x34c, r32(this + 0x34c) | 0x10);
        } else {
            w32(this + 0x34c, r32(this + 0x34c) & 0xffff_ffef);
        }
        if r32(this + 0x34c) & 0x10 == 0 || r32(r64(this + 0x268) + 0x5c4) == 0 { break 'decide; }
        let mut k = 0u32;
        loop {
            let at = |k: u32| r64(r64(this + 0x270) + k as u64 * 8);
            let track = at(k);
            let same = still(track)
                && call!(0x11df760, model, r64(model + 0xa0), track) as u8 == 0
                && {
                    let track = at(k);
                    r16(track + 0x1e) == r16(track + 0x1c) && call!(0x12b39f0, model, r64(model + 0xa0), track + 0x14) as u8 == 0
                };
            if !same {
                w32(this + 0x34c, r32(this + 0x34c) & 0xffff_ffef);
                break;
            }
            k += 1;
            if !(k < r32(r64(this + 0x268) + 0x5c4)) { break; }
        }
    }
    let mut result = r64(this + 0x268);
    if (r32(result + 0x4d0) >> 0x1a) & 1 != 0 {
        let model = call!(0x123be70, r64(this + 8));
        result = call!(0x12349e0, model, 1u8);
        if result as u32 != r32(this + 0x3c8) {
            w32(this + 0x120, r32(this + 0x120) | 0x8000_0000);
            w32(this + 0x3c8, result as u32);
        }
    }
    result
});

/// The initial velocity of a particle for the emitter's shape mode (0x228): a cone (rotations of the emitter's angles),
/// the direction of the spawn point, its z side, a sampled shape or a plain scale; then optionally flattened.
port!(0x1224b90, particle_velocity(this: u64, direction: u64, scale: u64, out: u64) -> u64 {
    let f = Frame::exact(0xf8);
    let range = img(0x37f5128);
    let single = |a: u64| rd::<f32>(a);
    let curve = |count: u32, value: u64, rate: u64| -> f32 {
        let keys = r64(this + 0x390);
        let t = single(keys + rate) * single(this + 0x184) + single(this + 0x3a0);
        call!(f32; 0x12e1520, count, t, single(keys + value))
    };
    let random = |low: f32, high: f32| -> f32 { call!(f32; 0x1f1d570, low, high, range) };
    let sine_cosine = |angle: f32| -> (f32, f32) {
        let both = call!(u128; 0x1a22390, angle) as u64;
        (f32::from_bits(both as u32), f32::from_bits((both >> 32) as u32))
    };
    let mut emitter = r64(this + 0x268);
    let mut speed = 0.0f32;
    let count = r32(emitter + 0x374);
    if count != 0 {
        speed = curve(count, 0x10, 0x14);
        emitter = r64(this + 0x268);
    }
    let speed_low = || single(this + 0x2b0);
    let drawn = |speed: f32| random(speed_low(), single(this + 0x2b4));
    match r32(emitter + 0x228) {
        0 => {
            let half = single(img(0x2652668));
            let mut angle = single(this + 0x2b8) * half;
            let count = r32(emitter + 0x31c);
            if count != 0 {
                let v = curve(count, 0, 4);
                emitter = r64(this + 0x268);
                angle += v * half;
            }
            let (a0, a1) = sine_cosine(angle);
            let count = r32(emitter + 0x348);
            let mut angle = single(this + 0x2bc) * half;
            if count != 0 {
                let v = curve(count, 8, 0xc);
                emitter = r64(this + 0x268);
                angle += v * half;
            }
            let (b0, b1) = sine_cosine(angle);
            let sign = r32(img(0x2649fc0));
            let negate = |x: f32| f32::from_bits(x.to_bits() ^ sign);
            let count = r32(emitter + 0x450);
            let mut spread = single(this + 0x318);
            let p = b0 * a1;
            let t = negate(b1 * a0);
            let u = b0 * a0;
            let q = b1 * a1;
            if count != 0 {
                let v = curve(count, 0x38, 0x3c);
                emitter = r64(this + 0x268);
                spread += v;
            }
            let count = r32(emitter + 0x47c);
            let mut tilt = single(this + 0x31c);
            if count != 0 { tilt += curve(count, 0x40, 0x44); }
            let middle = single(img(0x2658884));
            let (c0, c1) = sine_cosine(random(middle - spread, spread + middle));
            let (d0, d1) = sine_cosine(random(negate(tilt), tilt));
            let flags = r8(r64(this + 0x268) + 8);
            let e = c0 * d1;
            let g = negate(c1 * d1);
            let x = g * b0 + e * b1;
            let y = u * e + d0 * a1 + t * g;
            let z = d0 * a0 - e * p + q * g;
            if flags & 1 != 0 {
                let v = drawn(speed);
                wr(out, x * v);
                wr(out + 4, y * v);
                wr(out + 8, z * v);
            } else {
                let v = speed + speed_low();
                wr(out, v * x);
                wr(out + 4, v * y);
                wr(out + 8, v * z);
            }
        }
        1 => {
            let (mut x, mut y, mut z) = (single(direction), single(direction + 4), single(direction + 8));
            let length = y * y + x * x + z * z;
            if length > 0.0 {
                use core::arch::x86_64::*;
                let k = _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(length)));
                x *= k;
                y *= k;
                z *= k;
            }
            let v = if r8(emitter + 8) & 1 != 0 { drawn(speed) } else { speed + speed_low() };
            wr(out, v * x);
            wr(out + 4, v * y);
            wr(out + 8, v * z);
        }
        2 => {
            w64(out, 0);
            let emitter = r64(this + 0x268);
            let side = single(direction + 8);
            let low = speed_low();
            let sign = r32(img(0x2649fc0));
            let negate = |x: f32| f32::from_bits(x.to_bits() ^ sign);
            if r8(emitter + 8) & 1 != 0 {
                let v = random(low, single(this + 0x2b4));
                wr(out + 8, if side >= 0.0 { v } else { negate(v) });
            } else if side >= 0.0 {
                wr(out + 8, low + speed);
            } else {
                wr(out + 8, negate(low) - speed);
            }
        }
        3 => {
            let v = if r8(emitter + 8) & 1 != 0 { drawn(speed) } else { speed + speed_low() };
            let point = call!(0x12278d0, f.at(-0xd0), v, range);
            w32(out, r32(point));
            w32(out + 4, r32(point + 4));
            wr(out + 8, single(point + 8));
        }
        4 => {
            let v = if r8(emitter + 8) & 1 != 0 { drawn(speed) } else { speed + speed_low() };
            let z = v * single(scale + 8);
            let y = v * single(scale + 4);
            let x = v * single(scale);
            wr(out, x);
            wr(out + 4, y);
            wr(out + 8, z);
        }
        _ => {}
    }
    let emitter = r64(this + 0x268);
    if (r32(emitter + 0x4d4) >> 3) & 1 != 0 {
        let (y, x) = (single(out + 4), single(out));
        let flat = x * x + y * y;
        let z = single(out + 8);
        w32(out + 8, 0);
        let horizontal = flat.sqrt();
        let whole = (z * z + flat).sqrt();
        if horizontal > single(img(0x2658848)) {
            let k = single(img(0x263ffc8)) / horizontal;
            wr(out + 4, k * y * whole);
            wr(out, k * x * whole);
        }
    }
    emitter
});

/// Sets the object's "usable" flag (0x38), creates its device resource, keeps the result as the thread's last error and
/// names the resource; returns the naming call's result or 0x20070000.
port!(0xcaaad0, create_device_resource(this: u64) -> u64 {
    let f = Frame::exact(0x48);
    let mut kind = r32(this + 0x14);
    let usable = if r8(this + 0x1c) & 1 != 0 {
        true
    } else if kind == 0 && r8(img(0x37638e1)) != 0 {
        true
    } else {
        false
    };
    w8(this + 0x38, usable as u8);
    let description = f.at(-0x28);
    w32(description + 0x10, 0);
    w32(description, r32(this + 0x18));
    w32(description + 4, if kind != 0 { 2 } else { 0 });
    w32(description + 8, if r32(this + 0x10) != 0 { 1 } else { 2 });
    w32(description + 0xc, if kind != 0 { 0x10000 } else { 0 });
    let device = r64(r64(img(0x3763e00)) + 0x2f8);
    let result = callp!({ r64(r64(device) + 0x18) }, device, description, 0u32, this + 0x30) as u32;
    let error = thread_block() + 0x30;
    w32(error, result);
    if result == 0 { return 0x20070000; }
    call!(0xca2ff0, result, img(0x263ff08));
    call!(0xca2df0, r32(error), img(0x263ff08), 0u64)
});

/// Walks the track nodes of the object (0x18, linked at 0xe8) not yet stamped in the thread's visited table and reports
/// whether one has a value for the key at `key`. al is the answer, the rest of rax is what the code left there.
unsafe fn has_unvisited_value(object: u64, table: u64, key: u64) -> u64 {
    let block = thread_block() + 0x40;
    let mut rax = block - 0x40;
    w32(block + 0x2078, r32(block + 0x2078).wrapping_add(1));
    let visited = block + 0x78;
    let mut stamp = r32(block + 0x2078);
    if stamp == u32::MAX {
        rax = call!(0x1a28750, visited, 0u8, 0x100u64);
        stamp = 1;
        w32(block + 0x2078, stamp);
    }
    let mut node = r64(object + 0x18);
    if node != 0 && r16(node + 6) & 0x4000 != 0 {
        node = r64(node + 0xe8);
        if node != 0 && r16(node + 6) & 0x4000 != 0 {
            rax = call!(0x1168ff0, node);
            node = rax;
        }
    }
    while node != 0 {
        let index = r16(key);
        let mut value = 0u64;
        rax = index as u64;
        if index != 0xffff {
            let at = r64(table + 8).wrapping_mul(index as u64).wrapping_add(r32(node) as u64);
            let limit = r32(table + 0x20) as u64;
            rax = limit;
            if at < limit {
                rax = r64(table + 0x18);
                value = r64(rax.wrapping_add(at.wrapping_mul(8)));
            } else {
                rax = call!(0x27c9f0, 0x18u8);
            }
        }
        let flags = r16(node + 6);
        rax = flags as u64;
        if flags & 4 == 0 && !(flags & 8 != 0 && value == 0) {
            let slot = r16(node + 8) as u64;
            rax = slot;
            if r32(visited + slot * 4) != stamp {
                w32(visited + slot * 4, stamp);
                if value != 0 { return (rax & !0xff) | 1; }
            }
        }
        node = r64(node + 0xe8);
        if node != 0 && r16(node + 6) & 0x4000 != 0 {
            rax = call!(0x1168ff0, node);
            node = rax;
        }
    }
    rax & !0xff
}

/// Whether an unvisited track node of the object has a value for the key.
port!(0x11df760, track_has_value_a(object: u64, table: u64, key: u64) -> u64 {
    let f = Frame::exact(0x38);
    has_unvisited_value(object, table, key)
});

/// The same walk as 0x11df760, a second copy of the code.
port!(0x12b39f0, track_has_value_b(object: u64, table: u64, key: u64) -> u64 {
    let f = Frame::exact(0x38);
    has_unvisited_value(object, table, key)
});

/// Sends an event object out inside a named profile scope, waiting while its queue is busy, and records how long it took.
/// `f` is the caller's 0xb8-byte frame.
unsafe fn send_timed(f: &Frame, this: u64, flag: u8) -> u64 {
    w64(f.at(-0x70), 5);
    w64(f.at(-0x78), img(0x264d6c0));
    w64(f.at(-0x88), img(0x263ff08));
    let name: u128 = r128(f.at(-0x78));
    w64(f.at(-0x68), r64(this + 0x40));
    w64(f.at(-0x60), r32(this + 0x48) as u64);
    w64(f.at(-0x80), 0);
    let label: u128 = r128(f.at(-0x88));
    let scopes = thread_block() + 0x18;
    w64(f.at(-0x58), r64(scopes));
    w128(f.at(-0x50), label);
    w64(scopes, f.at(-0x58));
    let place: u128 = r128(f.at(-0x68));
    w128(f.at(-0x40), name);
    w128(f.at(-0x30), place);
    if call!(0x2f18b0) as u8 != 0 { w64(img(0x3365d38), r64(scopes)); }
    let start = call!(0x2f3510) as u32;
    call!(0x2e5060);
    w32(img(0x37f019c), r32(img(0x37f019c)).wrapping_add(1));
    let kind = r8(this + 0x13);
    if kind <= 8 && (0x121u32 >> kind) & 1 != 0 {
        let visible = r8(this + 0x60) & 1;
        let out = f.at(8);
        w32(out, 0);
        call!(0x1175700, img(0x37efa80), this, visible, 0u8, out);
    } else if kind == 1 {
        let out = f.at(8);
        w32(out, 0);
        call!(0x1382080, this, out);
    }
    if r8(this + 0x13) == 1 {
        while call!(0x1381900) as u8 != 0 {
            if r8(this + 0x13) != 1 { break; }
        }
    }
    call!(0x1174ae0, img(0x37efa80), this, flag);
    call!(0x1380360, 5u32, r8(this + 0x12) as u32);
    let spent = (call!(0x2f3510) as u32).wrapping_sub(start);
    call!(0x13803e0, this, spent);
    w64(scopes, r64(f.at(-0x58)));
    let mut result = call!(0x2f18b0);
    if result as u8 != 0 {
        result = r64(scopes);
        w64(img(0x3365d38), result);
    }
    result
}

port!(0x11a0920, dispatch_timed(this: u64, flag: u8) -> u64 {
    let f = Frame::exact(0xb8);
    send_timed(&f, this, flag)
});

/// The same for one of the classes that may be sent (class 3 only when `flag` is set).
port!(0x1199140, dispatch_timed_checked(this: u64, flag: u8) -> u64 {
    let f = Frame::exact(0xb8);
    let class = r8(this + 0x13);
    let early = (class as u32).wrapping_sub(4) as u64;
    if class.wrapping_sub(4) & 0xf9 == 0 && class != 0xa { return early; }
    if flag == 0 && class == 3 { return early; }
    send_timed(&f, this, flag)
});

/// Creates a view of the object's resource for the given mip (description on the stack), marking the slots that hold it.
port!(0xcadb60, create_resource_view(this: u64, mip: u32) -> u64 {
    let f = Frame::exact(0x48);
    if r64(this + 0x78) == 0 { return 0x20070000; }
    w32(this + 0x5c, r32(this + 0x5c) & 0xffffc3ff);
    w32(this + 0x5c, r32(this + 0x5c) | ((mip & 0xf) << 10));
    let device = r64(img(0x3763e88));
    for i in 0..16u32 {
        if r64(device + 0xa8 + i as u64 * 8) == this {
            w16(device + 0x10d30, r16(device + 0x10d30) | (1u16 << i));
            break;
        }
    }
    let held = r64(this + 0x78);
    callp!({ r64(r64(held) + 0x10) }, held);
    let flags = r32(this + 0x5c);
    let format = ((flags as i32) << 26) >> 26;
    let mut pixel = r32(img(0x26f6240).wrapping_add((format as i64 * 4) as u64));
    if 1u32.wrapping_shl(format as u32) & 0x100c0f00 != 0 {
        pixel = match pixel { 0x28 => 0x29, 0x2d => 0x2e, 0x37 => 0x38, other => other };
    }
    let kind = (r32(this + 0x58) as i32) >> 28;
    let description = f.at(-0x28);
    w32(description, pixel);
    let dimension = match kind { 0 => 4, 1 => 8, 2 => 9, _ => return 0x20070000 };
    w32(description + 4, dimension);
    w32(description + 8, (flags >> 10) & 0xf);
    let mut flags = flags;
    if flags & 0x3c0 == 0x3c0 {
        let class = r8(this + 0x13);
        if class.wrapping_sub(4) & 0xf9 != 0 || class == 0xa || (flags >> 0x1a) & 1 != 0 {
            callp!({ r64(r64(this) + 0x60) }, this);
            flags = r32(this + 0x5c);
        }
    }
    let resource = r64(this + 0x60);
    let levels = (((flags >> 6) & 0xf).wrapping_sub((flags >> 14) & 0xf) & 0xff).wrapping_sub((flags >> 10) & 0xf);
    w32(description + 0xc, levels);
    let api = r64(r64(img(0x3763e00)) + 0x2f8);
    let result = callp!({ r64(r64(api) + 0x38) }, api, resource, description, this + 0x78) as u32;
    let error = thread_block() + 0x30;
    w32(error, result);
    if result == 0 { return 0; }
    call!(0xca2ff0, result, img(0x263ff08));
    call!(0xca2df0, r32(error), img(0x263ff08), 0u64)
});

/// Brings the batch's resources up to date, then sends every attached event out in a timed profile scope.
port!(0x11a0ac0, dispatch_batch(this: u64) {
    let f = Frame::exact(0xd8);
    let mut i = 0u32;
    while i < r32(this + 0xf8) {
        let object = r64(r64(this + 0x108) + i as u64 * 8);
        if object != 0 {
            let class = r8(object + 0x13);
            if class.wrapping_sub(4) & 0xf9 != 0 || class == 0xa || r32(object + 0x5c) & 0x4000000 != 0 {
                callp!({ r64(r64(object) + 0x60) }, object);
            }
        }
        i += 1;
    }
    if r32(this + 0x150) == 0 { return; }
    let slot = tls() + r32(img(0x3b59358)) as u64 * 8;
    let mut i = 0u32;
    loop {
        let object = r64(r64(this + 0x160) + i as u64 * 0x150 + 0x128);
        let skipped = object == 0 || { let class = r8(object + 0x13); class <= 8 && (0x158u32 >> class) & 1 != 0 };
        if !skipped {
            w64(f.at(-0x88), r64(object + 0x40));
            w64(f.at(-0x80), r32(object + 0x48) as u64);
            let scopes = r64(slot) + 0x18;
            w64(f.at(-0xa8), img(0x263ff08));
            w64(f.at(-0x98), img(0x264d6c0));
            w64(f.at(-0xa0), 0);
            w64(f.at(-0x78), r64(scopes));
            let label: u128 = r128(f.at(-0xa8));
            w64(f.at(-0x90), 5);
            let name: u128 = r128(f.at(-0x98));
            w64(scopes, f.at(-0x78));
            w128(f.at(-0x70), label);
            let place: u128 = r128(f.at(-0x88));
            w128(f.at(-0x60), name);
            w128(f.at(-0x50), place);
            if call!(0x2f18b0) as u8 != 0 { w64(img(0x3365d38), r64(scopes)); }
            let start = call!(0x2f3510) as u32;
            call!(0x2e5060);
            w32(img(0x37f019c), r32(img(0x37f019c)).wrapping_add(1));
            let kind = r8(object + 0x13);
            if kind <= 8 && (0x121u32 >> kind) & 1 != 0 {
                let visible = r8(object + 0x60) & 1;
                let out = f.at(8);
                w32(out, 0);
                call!(0x1175700, img(0x37efa80), object, visible, 0u8, out);
            } else if kind == 1 {
                let out = f.at(0x10);
                w32(out, 0);
                call!(0x1382080, object, out);
            }
            if r8(object + 0x13) == 1 {
                while call!(0x1381900) as u8 != 0 {
                    if r8(object + 0x13) != 1 { break; }
                }
            }
            call!(0x1174ae0, img(0x37efa80), object, 0u8);
            call!(0x1380360, 5u32, r8(object + 0x12) as u32);
            let spent = (call!(0x2f3510) as u32).wrapping_sub(start);
            call!(0x13803e0, object, spent);
            w64(scopes, r64(f.at(-0x78)));
            if call!(0x2f18b0) as u8 != 0 { w64(img(0x3365d38), r64(scopes)); }
        }
        i += 1;
        if !(i < r32(this + 0x150)) { break; }
    }
});

/// Ends the activation of the object's track nodes, last to first: each active one is queued (thread buffer, the owner's
/// ring at 0x30 or the owner's list) to be reported.
port!(0x1236d50, finish_track_nodes(this: u64) {
    let f = Frame::exact(0x48);
    if r8(this + 0x20) & 8 == 0 { return; }
    let gated = |node: u64| r16(node + 6) & 0x4000 != 0;
    'walk: {
        let mut node = r64(this + 0x18);
        if node != 0 && gated(node) {
            node = r64(node + 0xe8);
            if node != 0 && gated(node) { node = call!(0x1168ff0, node); }
        }
        if node == 0 { break 'walk; }
        loop {
            let next = r64(node + 0xe8);
            if next == 0 { break; }
            let hidden = gated(next);
            let found = if hidden { call!(0x1168ff0, next) } else { next };
            if found == 0 { break; }
            node = if hidden { call!(0x1168ff0, next) } else { next };
            if node == 0 { break 'walk; }
        }
        let slot = tls() + r32(img(0x3b59358)) as u64 * 8;
        loop {
            let flags = r16(node + 6);
            if flags & 0x200 != 0 && r64(node + 0x40) != 0 {
                let value = r64(node + 0x40);
                w16(node + 6, flags & 0xfdff);
                let block = r64(slot);
                if r8(block + 0x40) != 0 {
                    let place = call!(0x12328e0, block + 0x88);
                    w64(place, r64(this + 0x10));
                    w64(place + 8, r64(node + 0x40));
                    w32(place + 0x10, 0);
                } else {
                    let ring = r64(this + 0x30);
                    if ring != 0 {
                        call!(0x12350e0, ring);
                        let size = r32(ring + 8);
                        let at = size.wrapping_sub(1).wrapping_add(r32(ring + 0xc10));
                        let place = if at >= size {
                            r64(ring + 0xc20) + (at - size) as u64 * 24
                        } else {
                            ring + 0x10 + at as u64 * 24
                        };
                        w64(place, r64(this + 0x10));
                        w64(place + 8, r64(node + 0x40));
                        w32(place + 0x10, 0);
                    } else {
                        call!(0x12309f0, r64(r64(this + 0x10) + 0x40) + 0x828, value);
                    }
                }
            }
            node = r64(node + 0xe0);
            if node != 0 && gated(node) { node = call!(0x1239050, node); }
            if node == 0 { break; }
        }
    }
    w32(this + 0x20, r32(this + 0x20) & 0xffff_fff7);
});

/// Releases a track node: queued on the owner's ring or the thread's deferred list, else unlinked (when `unlink`) and put
/// on the free list at 0x3803550.
port!(0x12345d0, release_track_node(this: u64, node: u64, unlink: u8) -> u64 {
    let f = Frame::exact(0x38);
    if r64(this + 0x30) != 0 {
        let flags = r16(node + 6);
        if flags & 0x4000 != 0 { return flags as u64; }
        w16(node + 6, flags | 0x4000);
        let ring = r64(this + 0x30);
        let count = r32(ring + 0x1858);
        if count != 0x80 {
            let grown = count.wrapping_add(1);
            w32(ring + 0x1858, grown);
            if count < grown {
                let fresh = grown.wrapping_sub(count).min(1);
                call!(0x1a28750, ring + 0x1860 + ((count as u64) << 4), 0u8, (fresh as u64) << 4);
            }
        } else {
            let tail = ring + 0x2060;
            call!(0x1235cd0, tail, r32(tail), 0u64, 0u64, 1u64);
        }
        let size = r32(ring + 0x1858);
        let at = size.wrapping_sub(1).wrapping_add(r32(ring + 0x2060));
        let base = ring + 0x1850;
        let place = if at >= size {
            (((at - size) as u64) << 4).wrapping_add(r64(base + 0x820))
        } else {
            ((at as u64 + 1) << 4) + base
        };
        w64(place, node);
        let owner = r64(this + 0x10);
        w64(place + 8, owner);
        return owner;
    }
    let block = thread_block() + 0x40;
    if r8(block) != 0 {
        let count = r32(block + 0x30);
        let capacity = r32(block + 0x34);
        let items;
        let mut count_now = count;
        if count == capacity {
            let room = capacity.wrapping_add(0x20) as u64;
            items = call!(0x136f140, room.checked_mul(0x10).unwrap_or(u64::MAX));
            let old = r64(block + 0x28);
            w32(block + 0x34, r32(block + 0x34).wrapping_add(0x20));
            if old != 0 {
                call!(0x1a282e0, items, old, (r32(block + 0x30) as u64) << 4);
                call!(0x136f150, r64(block + 0x28));
            }
            count_now = r32(block + 0x30);
            w64(block + 0x28, items);
        } else {
            items = r64(block + 0x28);
        }
        let entry = items + count_now as u64 * 16;
        w32(block + 0x30, count_now.wrapping_add(1));
        w64(entry, node);
        let owner = r64(this + 0x10);
        w64(entry + 8, owner);
        return owner;
    }
    if unlink != 0 {
        let previous = r64(node + 0xe0);
        let next = r64(node + 0xe8);
        if previous != 0 { w64(previous + 0xe8, next); } else { w64(this + 0x18, next); }
        let next = r64(node + 0xe8);
        if next != 0 { w64(next + 0xe0, r64(node + 0xe0)); }
        w64(node + 0xe0, 0);
        w64(node + 0xe8, 0);
    }
    if r64(node + 0xc8) != 0 {
        let mut after = r64(node + 0xd0);
        if after != 0 {
            w64(after + 0xd8, r64(node + 0xd8));
            after = r64(node + 0xd0);
        }
        let before = r64(node + 0xd8);
        if before != 0 { w64(before + 0xd0, after); } else { w64(r64(node + 0xc8), after); }
        w64(node + 0xd8, 0);
        w64(node + 0xd0, 0);
    }
    let value = r64(node + 0x40);
    if value != 0 { call!(0x122fde0, r64(this + 8) + 0x828, value, 0u64); }
    let id = r16(node + 8);
    if id != 0 {
        let owner = r64(this + 0x10);
        let uses = owner + id as u64 + 0x148;
        w8(uses, r8(uses).wrapping_add(0xff));
        if r8(uses) == 0 {
            let free = r8(owner + 0x188);
            w16(owner + free as u64 * 2 + 0xc8, id);
            w8(owner + 0x188, r8(owner + 0x188).wrapping_add(1));
        }
    }
    call!(0x11bbe70, r64(r64(this + 0x10) + 0x98), r16(node + 4) as u32);
    let held = r64(node + 0x48);
    if held != 0 { callp!({ r64(r64(held) + 0x18) }, held); }
    let head = r64(img(0x3803550));
    w64(node + 0x48, 0);
    w64(node + 0xe8, head);
    w16(node + 4, 0xffff);
    w64(img(0x3803550), node);
    0xffff
});

/// Creates the device texture of the object (plain, array/cube or volume description) and the views it needs; on failure
/// falls back to 0xcacf70 for the shared kinds and returns 0x20070000.
port!(0xcad0b0, create_device_texture(this: u64) -> u64 {
    let f = Frame::exact(0xb8);
    let usage = r16(this + 0x72);
    let bit = (usage >> 4) & 1 != 0;
    let access: u32 = if bit { 3 } else { 0 };
    let mut binding: u32 = if bit { 0 } else { 8 };
    let misc: u32 = if bit { 0x30000 } else { 0 };
    let flags = r32(this + 0x5c);
    let format = ((flags as i32) << 26) >> 26;
    let special = 1u32.wrapping_shl(format as u32) & 0x100c0f00;
    if special != 0 { binding = 0x48; } else if usage & 1 != 0 { binding = 0x28; }
    let formats = img(0x26f6240);
    let pixel = r32(formats.wrapping_add((format as i64 * 4) as u64));
    let original = f.at(8);
    w32(original, pixel);
    let mut typeless = pixel;
    if special != 0 {
        typeless = match pixel { 0x28 => 0x27, 0x2d => 0x2c, 0x37 => 0x35, other => other };
    }
    let size = r32(this + 0x58);
    let kind = (size as i32) >> 28;
    let fallback = || -> u64 {
        if binding & 8 != 0 { call!(0xcacf70, this); }
        0x20070000
    };
    if !(0..=2).contains(&kind) { return fallback(); }
    let api = || r64(r64(img(0x3763e00)) + 0x2f8);
    // the result is a handle: kept in the thread's block, named if there is one
    let keep = |slot: u64, result: u32| -> Option<u64> {
        w32(slot, result);
        if result == 0 { return None; }
        call!(0xca2ff0, result, img(0x263ff08));
        Some(call!(0xca2df0, r32(slot), img(0x263ff08), 0u64))
    };
    if kind == 1 {
        let description = f.at(-0x50);
        w32(description, size & 0x3fff);
        w32(description + 8, r8(this + 0x74) as u32);
        w32(description + 4, (size >> 14) & 0x3fff);
        let mips = call!(0xc9cba0, this) as u8;
        w32(description + 0xc, mips as u32);
        let format = ((r32(this + 0x5c) as i32) << 26) >> 26;
        w32(description + 0x14, access);
        w32(description + 0x18, binding);
        w32(description + 0x1c, misc);
        w32(description + 0x10, r32(formats.wrapping_add((format as i64 * 4) as u64)));
        w32(description + 0x20, 0);
        let device = api();
        let result = callp!({ r64(r64(device) + 0x30) }, device, description, 0u32, this + 0x60) as u32;
        let slot = thread_block() + 0x30;
        return match keep(slot, result) { Some(named) => named, None => fallback() };
    }
    let description = f.at(-0x80);
    w32(description, size & 0x3fff);
    w32(description + 4, (size >> 14) & 0x3fff);
    let mips = call!(0xc9cba0, this) as u8;
    let cube = (r32(this + 0x58) as i32) >> 28 == 2;
    w32(description + 8, mips as u32);
    w32(description + 0x24, misc);
    w32(description + 0x10, typeless);
    w64(description + 0x14, 1);
    w32(description + 0xc, if cube { 6 } else { 1 });
    w32(description + 0x1c, access);
    w32(description + 0x20, binding);
    w32(description + 0x28, if cube { 4 } else { 0 });
    let device = api();
    let result = callp!({ r64(r64(device) + 0x28) }, device, description, 0u32, this + 0x60) as u32;
    let slot = thread_block() + 0x30;
    if let Some(named) = keep(slot, result) { return named; }
    let view = f.at(-0x98);
    let result = if special != 0 {
        w32(view, r32(original));
        w64(view + 4, 3);
        w32(view + 0xc, 0);
        let device = api();
        callp!({ r64(r64(device) + 0x50) }, device, r64(this + 0x60), view, this + 0x80) as u32
    } else if r8(this + 0x72) & 1 != 0 {
        w32(view, r32(description + 0x10));
        w64(view + 4, 4);
        let device = api();
        callp!({ r64(r64(device) + 0x48) }, device, r64(this + 0x60), view, this + 0x80) as u32
    } else {
        return fallback();
    };
    match keep(slot, result) { Some(named) => named, None => fallback() }
});

/// Reports an event of a track node: into the thread's deferred list, the owner's ring (0x30), or the global queue at
/// 0x37f8530 which it then dispatches.
port!(0x1238b60, post_node_event(this: u64, node: u64, kind: u32) -> u64 {
    let f = Frame::exact(0x58);
    w32(f.at(0x18), kind);
    let owner = r64(this + 0x10);
    if r64(owner + 0xb0) == 0 { return owner; }
    if kind == 0x18 {
        let flags = r16(node + 6);
        if flags & 0x40 != 0 { return flags as u64; }
        w16(node + 6, flags | 0x40);
    }
    let fill = |entry: u64| {
        w64(entry + 0x18, r64(r64(this + 0x10) + 0xb8));
        w64(entry + 0x20, r64(r64(this + 0x10) + 0xc0));
    };
    let block = thread_block();
    if r8(block + 0x40) != 0 {
        let entry = call!(0x12327a0, block + 0x58);
        w32(entry, kind);
        w64(entry + 8, r64(this + 0x10));
        w64(entry + 0x10, node);
        fill(entry);
        let object = r64(node + 0x48);
        if object != 0 { callp!({ r64(r64(object) + 0x10) }, object); }
        let old = r64(entry + 0x28);
        if old != 0 { callp!({ r64(r64(old) + 0x18) }, old); }
        let object = r64(node + 0x48);
        w64(entry + 0x28, object);
        return object;
    }
    let ring = r64(this + 0x30);
    if ring != 0 {
        let counter = ring + 0xc30;
        let count = r32(counter);
        if count != 0x40 {
            let next;
            if count.wrapping_add(1) > 0x40 {
                let over = count.wrapping_sub(0x3f);
                let keep = over.wrapping_add(0x40);
                if keep < count {
                    let mut at = counter + 0x30 + keep as u64 * 0x30;
                    for _ in 0..count - keep {
                        let object = r64(at);
                        if object != 0 {
                            callp!({ r64(r64(object) + 0x18) }, object);
                            w64(at, 0);
                        }
                        at += 0x30;
                    }
                }
                next = keep;
            } else {
                call!(0x1236200, counter, count, 1u32);
                next = r32(counter);
            }
            w32(counter, next.wrapping_add(1));
            let fresh = counter + count as u64 * 0x30;
            for k in 0..6u64 { w64(fresh + 8 + k * 8, 0); }
        } else {
            let tail = ring + 0x1838;
            call!(0x1235a40, tail, r32(tail), 0u64, 0u64, 1u64);
        }
        let size = r32(counter);
        let at = r32(ring + 0x1838).wrapping_sub(1).wrapping_add(size);
        let entry = if at >= size {
            (((at - size) as u64) * 3 << 4).wrapping_add(r64(ring + 0x1848))
        } else {
            ring + 0xc38 + ((at as u64 * 3) << 4)
        };
        w32(entry, r32(f.at(0x18)));
        w64(entry + 8, r64(this + 0x10));
        w64(entry + 0x10, node);
        fill(entry);
        return call!(0x47c3e0, entry + 0x28, node + 0x48);
    }
    let index = r32(img(0x37f8520));
    let entry = img(0x37f8530).wrapping_add(index as u64 * 0xb0);
    w32(img(0x37f8520), index.wrapping_add(1));
    w32(entry, kind);
    w64(entry + 8, r64(this + 0x10));
    w64(entry + 0x28, node);
    w64(entry + 0x38, r64(r64(this + 0x10) + 0xb8));
    w64(entry + 0x40, r64(r64(this + 0x10) + 0xc0));
    call!(0x47c3e0, entry + 0x48, node + 0x48);
    w32(entry + 0x24, r16(node + 4) as u32);
    callp!({ r64(r64(this + 0x10) + 0xb0) }, entry);
    call!(0x12365b0)
});

/// Updates the sound state of an emitter (its chosen variation at 0x2e4, the audible flag at 0x2e8), queues the change
/// for the audio thread and adds `elapsed` to its clock.
port!(0x123fa00, update_emitter_sound(this: u64, elapsed: u32) -> u64 {
    let f = Frame::exact(0x78);
    let model = call!(0x123be70, r64(this + 8));
    let mut result = call!(0x123fd20, this, model);
    'update: {
        if r8(this + 0x33e) == 0 { break 'update; }
        let info = f.at(0x20);
        w64(info, r64(r64(this + 0x28) + 0xcc8));
        let choice = r64(this + 0x2b0) + 0x160;
        let out = this + 0x2e4;
        let mut audible = r8(r64(this + 0x10) + 0x96) >> 1;
        let model = call!(0x123be70, r64(this + 8));
        let gated = |node: u64| r16(node + 6) & 0x4000 != 0;
        let chosen = 'choose: {
            if r32(choice + 4) == u32::MAX || r16(choice) == 0xffff { break 'choose false; }
            // exactly one active node: the short query
            let single = 'single: {
                let node = r64(model + 0x18);
                if node == 0 { break 'single false; }
                let hidden = gated(node);
                let mut found = node;
                if hidden {
                    found = r64(node + 0xe8);
                    if found == 0 { break 'single false; }
                    if gated(found) { found = call!(0x1168ff0, found); }
                }
                if found == 0 { break 'single false; }
                let mut first = node;
                if hidden {
                    first = r64(node + 0xe8);
                    if first != 0 && gated(first) { first = call!(0x1168ff0, first); }
                }
                let mut second = r64(first + 0xe8);
                if second != 0 && gated(second) { second = call!(0x1168ff0, second); }
                second == 0
            };
            let answer = if single {
                call!(0x123f160, model, r64(model + 0xa0), choice, out, 0u64)
            } else {
                call!(0x123e910, model, r64(model + 0xa0), choice, out, 0xffff_ffffu32, 0u64, f.at(0x18), 0u64)
            };
            answer as u8 != 0
        };
        if !chosen { w32(out, r32(choice + 8)); }
        audible &= (r32(out) != 0) as u8;
        let slot = r32(img(0x3b59358)) as u64 * 8;
        let queue = || call!(0x123cab0, r64(tls() + slot) + 0x78);
        let mut announce = false;
        if r32(this + 0x30) == 0 && audible != r8(this + 0x2e8) {
            w8(this + 0x2e8, audible);
            let entry = queue();
            w64(entry, this);
            w8(entry + 8, 1);
            w16(entry + 0xa, 0);
            w8(entry + 9, (r8(this + 0x2e8) != 0) as u8);
            announce = true;
        } else {
            let filter = r64(this + 0x2f0);
            let mut stopped = false;
            if filter != 0 {
                let kept = call!(0x11c6d10, r64(info), filter) as u8;
                if kept == 0 {
                    w8(this + 0x2e8, kept);
                    let entry = queue();
                    w16(entry + 0xa, 1);
                    w8(entry + 8, 0);
                    w64(entry, this);
                    stopped = true;
                }
            }
            if !stopped { announce = r32(this + 0x30) == 0 && r64(this + 0x2f0) != 0; }
        }
        if announce {
            let mut play = 1u8;
            let listener = r64(r64(this + 0x28) + 0x820);
            if listener != 0 && r8(listener + 0x620) != 0 { play = 0; }
            if r8(r64(this + 0x2b0) + 0x180) & 1 == 0 || play == 0 {
                let entry = queue();
                w16(entry + 0xa, 0x100);
                w8(entry + 8, 0);
                w64(entry, this);
            }
        }
        result = r64(tls() + slot);
        let block = result + 0x40;
        if r8(block) == 0 { result = call!(0x1240ec0, block); }
    }
    w32(this + 0x2b8, r32(this + 0x2b8).wrapping_add(elapsed));
    result
});

/// Creates the plain view of the object's resource (the fallback of 0xcad0b0).
port!(0xcacf70, create_fallback_view(this: u64) {
    let f = Frame::exact(0x48);
    let flags = r32(this + 0x5c);
    let format = ((flags as i32) << 26) >> 26;
    let mut pixel = r32(img(0x26f6240).wrapping_add((format as i64 * 4) as u64));
    if 1u32.wrapping_shl(format as u32) & 0x100c0f00 != 0 {
        pixel = match pixel { 0x28 => 0x29, 0x2d => 0x2e, 0x37 => 0x38, other => other };
    }
    let description = f.at(-0x28);
    w32(description, pixel);
    let kind = (r32(this + 0x58) as i32) >> 28;
    let dimension = match kind { 0 => 4, 1 => 8, 2 => 9, _ => return };
    w32(description + 4, dimension);
    w32(description + 8, (flags >> 10) & 0xf);
    let mips = call!(0xc9cba0, this) as u8 as u32;
    let resource = r64(this + 0x60);
    w32(description + 0xc, mips.wrapping_sub((r32(this + 0x5c) >> 10) & 0xf));
    let api = r64(r64(img(0x3763e00)) + 0x2f8);
    let result = callp!({ r64(r64(api) + 0x38) }, api, resource, description, this + 0x78) as u32;
    let slot = thread_block() + 0x30;
    w32(slot, result);
    if result == 0 { return; }
    call!(0xca2ff0, result, img(0x263ff08));
    call!(0xca2df0, r32(slot), img(0x263ff08), 0u64);
});

// ---- animated values: the track nodes of an object, newest first, give their value at `key` and take a share of the
// weight; the shares and values lie in the thread's block (visited stamps 0x78, weights 0x178, values 0x378) ----

/// The value a node has for the key: `table` maps (key index, node row) to it, 0 when the key is unset.
unsafe fn node_value(table: u64, key: u64, node: u64) -> u64 {
    let index = r16(key);
    if index == 0xffff { return 0; }
    let at = r64(table + 8).wrapping_mul(index as u64).wrapping_add(r32(node) as u64);
    if at < r32(table + 0x20) as u64 { return r64(r64(table + 0x18).wrapping_add(at.wrapping_mul(8))); }
    call!(0x27c9f0, 0x18u8);
    0
}

/// The node's own time now: its clock (0x1238950) scaled, saturated and, for a looping node, taken modulo the length.
unsafe fn node_time(owner: u64, node: u64, value: u64) -> u32 {
    let elapsed = (call!(0x1238950, owner, node) as u32).wrapping_sub(r32(node + 0x24)).wrapping_sub(r32(node + 0x14));
    let scaled = elapsed as i32 as f32 * rd::<f32>(node + 0x34);
    let base = r32(node + 0x20).wrapping_add(r32(node + 0x1c));
    let mut time = h::cvttss2si32(scaled.to_bits()).wrapping_add(base);
    if (time as i32) < 0 && scaled > 0.0 && (base as i32) >= 0 { time = 0x7fffffff; }
    if r8(node + 6) & 1 != 0 {
        let length = i32r(value + 0x10);
        if length > 0 { time = (time as i32 % length) as u32; }
    }
    time
}

/// Takes the next of the four 16-bit key hints the caller may pass, 0 when there is none left.
fn next_hint(hints: &mut u64, end: u64) -> u64 {
    if *hints == 0 || *hints >= end { return 0; }
    *hints += 2;
    *hints - 2
}

unsafe fn next_node(node: u64) -> u64 {
    let next = r64(node + 0xe8);
    if next != 0 && r16(next + 6) & 0x4000 != 0 { call!(0x1168ff0, next) } else { next }
}

/// Starts a pass: a new stamp for the visited table (cleared when the counter runs out).
unsafe fn new_stamp(block: u64) -> u32 {
    w32(block + 0x2078, r32(block + 0x2078).wrapping_add(1));
    let stamp = r32(block + 0x2078);
    if stamp != u32::MAX { return stamp; }
    call!(0x1a28750, block + 0x78, 0u8, 0x100u64);
    w32(block + 0x2078, 1);
    1
}

/// The highest i (at most count - 2, else -1) whose weight together with the next one passes the threshold.
unsafe fn last_overlap(weights: u64, count: u32, threshold: f32) -> i64 {
    let weight = |i: i64| rd::<f32>(weights.wrapping_add((i * 4) as u64));
    let mut i = count.wrapping_sub(2) as i32 as i64;
    while i >= 0 && !(weight(i) + weight(i + 1) > threshold) { i -= 1; }
    i
}

/// What is left of the budget goes onto the last share when the shares overshot it.
unsafe fn give_rest_to_last(weights: u64, count: u32, left: f32) {
    if !(left >= 0.0) {
        let at = weights.wrapping_add((count.wrapping_sub(1) as i64 * 4) as u64);
        wr(at, left + rd::<f32>(at));
    }
}

struct Collected { found: bool, count: u32, left: f32, any: u8 }

/// The walk with fixed shares: every node takes a fixed step of the budget. Muted nodes (flag 4) only count in a
/// second pass, made when the first found nothing. `sum` (if not 0) collects the speeds of the nodes taken.
unsafe fn collect_track(block: u64, this: u64, table: u64, key: u64, offsets: u64, sum: u64, sampler: u32, stride: u64) -> Collected {
    let threshold = rd::<f32>(img(0x2658848));
    let step = rd::<f32>(img(0x2649fb4));
    let one = rd::<f32>(img(0x263ffc8));
    let owner = r64(this + 0x10);
    let end = offsets.wrapping_add(8);
    let mut hints = offsets;
    let mut any = 0u8;
    let mut second = false;
    loop {
        let stamp = new_stamp(block);
        let mut count = 0u32;
        let mut left = one;
        let mut found = false;
        if sum != 0 { w32(sum, 0); }
        let mut node = call!(0x11e1bf0, this);
        while node != 0 {
            let value = node_value(table, key, node);
            let flags = r16(node + 6);
            if flags & 6 != 0 { any = 1; }
            'node: {
                if flags & 4 != 0 && !second { break 'node; }
                if flags & 8 != 0 && value == 0 { break 'node; }
                let slot = r16(node + 8) as u64;
                if r32(block + 0x78 + slot * 4) == stamp { break 'node; }
                w32(block + 0x78 + slot * 4, stamp);
                left += step;
                w32(block + 0x178 + count as u64 * 4, 0x3f800000);
                if sum != 0 { wr(sum, rd::<f32>(node + 0x34) + rd::<f32>(sum)); }
                let item = block + 0x378 + count as u64 * stride;
                if value != 0 {
                    let time = node_time(owner, node, value);
                    let hint = next_hint(&mut hints, end);
                    let held = (!(r16(key + 2) >> 4) & 1) as u32;
                    if call!(sampler, time as u64, held, value, item, hint) as u8 == 0 { break 'node; }
                    found = true;
                } else {
                    for k in 0..stride / 4 { w32(item + k * 4, r32(key + 8 + k * 4)); }
                }
                count += 1;
                if !(left > threshold) { node = 0; }
            }
            if node == 0 { break; }
            node = next_node(node);
        }
        if found || second { return Collected { found, count, left, any }; }
        second = true;
    }
}

/// Booleans combine as "the overlapping ones are all set".
port!(0x123e910, evaluate_flag_track(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xd8);
    let block = thread_block() + 0x40;
    let c = collect_track(block, this, table, key, offsets, 0, 0x123ce60, 4);
    if !c.found {
        if c.any != 0 { w32(out, r32(key + 8)); }
        return c.any as u64;
    }
    let item = |i: i64| block.wrapping_add((0x378 + i * 4) as u64);
    if c.count == 1 || c.left > rd::<f32>(img(0x27b275c)) {
        let value = r32(item(c.count.wrapping_sub(1) as i64));
        w32(out, value);
        return (value as u64 & !0xff) | 1;
    }
    give_rest_to_last(block + 0x178, c.count, c.left);
    let mut i = last_overlap(block + 0x178, c.count, rd::<f32>(img(0x2658848)));
    let mut value = r32(item(i + 1));
    w32(out, value);
    loop {
        value = (value != 0 && r32(item(i)) != 0) as u32;
        i -= 1;
        w32(out, value);
        if i < 0 { break; }
    }
    1
});

/// Floats combine by smoothstep cross-fades, oldest last.
unsafe fn blend_floats(block: u64, c: Collected, key: u64, out: u64) -> u64 {
    if !c.found {
        if c.any != 0 { w32(out, r32(key + 8)); }
        return c.any as u64;
    }
    let item = |i: i64| block.wrapping_add((0x378 + i * 4) as u64);
    let weight = |i: i64| rd::<f32>(block.wrapping_add((0x178 + i * 4) as u64));
    if c.count == 1 || c.left > rd::<f32>(img(0x27b275c)) {
        let value = r32(item(c.count.wrapping_sub(1) as i64));
        w32(out, value);
        return (value as u64 & !0xff) | 1;
    }
    give_rest_to_last(block + 0x178, c.count, c.left);
    let mut i = last_overlap(block + 0x178, c.count, rd::<f32>(img(0x2658848)));
    let three = rd::<f32>(img(0x26400f4));
    w32(out, r32(item(i + 1)));
    let mut total = weight(i + 1);
    loop {
        let w = weight(i);
        total += w;
        let t = w / total;
        let s = (three - (t + t)) * (t * t);
        let difference = rd::<f32>(item(i)) - rd::<f32>(out);
        i -= 1;
        wr(out, s * difference + rd::<f32>(out));
        if i < 0 { break; }
    }
    (item(i) & !0xff) | 1
}

port!(0x11dde20, evaluate_float_track(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xd8);
    let block = thread_block() + 0x40;
    let c = collect_track(block, this, table, key, offsets, 0, 0x11d9f40, 4);
    blend_floats(block, c, key, out)
});

port!(0x11dca80, evaluate_float_track_with_speed(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64, a7: u64, speed: u64) -> u64 {
    let f = Frame::exact(0xd8);
    let block = thread_block() + 0x40;
    let c = collect_track(block, this, table, key, offsets, speed, 0x11d9f40, 4);
    blend_floats(block, c, key, out)
});

/// The walk of the multi-word values: every node's share is its own weight (0x30 * 0x10), and weak ones after a weak one
/// are passed over. Values take `stride` bytes.
unsafe fn collect_weighted(block: u64, this: u64, table: u64, key: u64, offsets: u64, sampler: u32, stride: u64) -> Collected {
    let owner = r64(this + 0x10);
    let end = offsets.wrapping_add(8);
    let mut hints = offsets;
    let mut left = rd::<f32>(img(0x263ffc8));
    let stamp = new_stamp(block);
    let mut count = 0u32;
    let mut found = false;
    let mut any = 0u8;
    let mut node = call!(0x11e1bf0, this);
    let threshold = if node != 0 { rd::<f32>(img(0x2658848)) } else { 0.0 };
    while node != 0 {
        let value = node_value(table, key, node);
        let share = rd::<f32>(node + 0x30) * rd::<f32>(node + 0x10);
        let flags = r16(node + 6);
        if flags & 6 != 0 { any = 1; }
        'node: {
            if !(share >= threshold) && count != 0
                && threshold > rd::<f32>(block + 0x178 + (count - 1) as u64 * 4) { break 'node; }
            if flags & 8 != 0 && value == 0 { break 'node; }
            let slot = r16(node + 8) as u64;
            if r32(block + 0x78 + slot * 4) == stamp { break 'node; }
            w32(block + 0x78 + slot * 4, stamp);
            left -= share;
            wr(block + 0x178 + count as u64 * 4, share);
            let item = block + 0x378 + count as u64 * stride;
            if value != 0 {
                let time = node_time(owner, node, value);
                let hint = next_hint(&mut hints, end);
                let held = (!(r16(key + 2) >> 4) & 1) as u32;
                if call!(sampler, time as u64, held, value, item, hint) as u8 == 0 { break 'node; }
                found = true;
            } else {
                for k in 0..stride / 4 { w32(item + k * 4, r32(key + 8 + k * 4)); }
            }
            count += 1;
            if !(left > threshold) { node = 0; }
        }
        if node == 0 { break; }
        node = next_node(node);
    }
    Collected { found, count, left, any }
}

/// Vectors combine by the same cross-fade as floats, lane by lane.
unsafe fn blend_vectors(block: u64, c: Collected, key: u64, out: u64) -> u64 {
    let item = |i: i64| block.wrapping_add((0x378 + i * 12) as u64);
    let weight = |i: i64| rd::<f32>(block.wrapping_add((0x178 + i * 4) as u64));
    let copy = |to: u64, from: u64| for k in 0..3u64 { w32(to + k * 4, r32(from + k * 4)) };
    if !c.found {
        if c.any != 0 { copy(out, key + 8); }
        return c.any as u64;
    }
    if c.count == 1 || c.left > rd::<f32>(img(0x27b275c)) {
        let last = item(c.count.wrapping_sub(1) as i64);
        copy(out, last);
        return (r32(last + 8) as u64 & !0xff) | 1;
    }
    give_rest_to_last(block + 0x178, c.count, c.left);
    let mut i = last_overlap(block + 0x178, c.count, rd::<f32>(img(0x2658848)));
    let three = rd::<f32>(img(0x26400f4));
    let mut total = weight(i + 1);
    copy(out, item(i + 1));
    loop {
        let w = weight(i);
        let current: [f32; 3] = rd(out);
        total += w;
        let value: [f32; 3] = rd(item(i));
        let t = w / total;
        let s = (three - (t + t)) * (t * t);
        for k in 0..3usize { wr(out + k as u64 * 4, (value[k] - current[k]) * s + current[k]); }
        let done = i;
        i -= 1;
        if i < 0 { return (done as u64 & !0xff) | 1; }
    }
}

port!(0x11dec40, evaluate_vector_track(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xb8);
    let block = thread_block() + 0x40;
    let c = collect_weighted(block, this, table, key, offsets, 0x11da020, 12);
    blend_vectors(block, c, key, out)
});

port!(0x11de2c0, evaluate_vector_track_fixed(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xd8);
    let block = thread_block() + 0x40;
    let c = collect_track(block, this, table, key, offsets, 0, 0x11da020, 12);
    blend_vectors(block, c, key, out)
});

/// Quaternions cross-fade by normalized interpolation (0x2eecb0).
port!(0x1263c80, evaluate_rotation_track(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xb8);
    let block = thread_block() + 0x40;
    let c = collect_weighted(block, this, table, key, offsets, 0x1261920, 16);
    let item = |i: i64| block.wrapping_add((0x378 + i * 16) as u64);
    let weight = |i: i64| rd::<f32>(block.wrapping_add((0x178 + i * 4) as u64));
    if !c.found {
        if c.any != 0 { w128(out, r128(key + 8)); }
        return c.any as u64;
    }
    if c.count == 1 || c.left > rd::<f32>(img(0x27b275c)) {
        w128(out, r128(item(c.count.wrapping_sub(1) as i64)));
        return (out & !0xff) | 1;
    }
    give_rest_to_last(block + 0x178, c.count, c.left);
    let mut i = last_overlap(block + 0x178, c.count, rd::<f32>(img(0x2658848)));
    let three = rd::<f32>(img(0x26400f4));
    let mut total = weight(i + 1);
    w128(out, r128(item(i + 1)));
    loop {
        let w = weight(i);
        total += w;
        let t = w / total;
        let s = (three - (t + t)) * (t * t);
        let mixed = call!(0x2eecb0, f.at(-0x80), s, out, item(i));
        i -= 1;
        w128(out, r128(mixed));
        if i < 0 { return (mixed & !0xff) | 1; }
    }
});

/// Maps the buffer (two kinds, 0x60 or 0x78 of the device context), keeps the status as the thread's last error and raises
/// the out-of-memory report; the returned code is always 0x20070000.
port!(0xcac5c0, map_buffer(this: u64, resource: u64, index: u32) -> u64 {
    let f = Frame::exact(0x38);
    let kind = r32(this + 8);
    let slot = || r64(tls() + r32(img(0x3b59358)) as u64 * 8) + 0x30;
    if kind <= 1 {
        let context = r64(r64(img(0x3763e00)) + 0x2f8);
        let method = if kind == 1 { 0x78 } else { 0x60 };
        let status = callp!({ r64(r64(context) + method) }, context, resource, index as u64, 0u64, this + 0x48) as u32;
        w32(slot(), status);
        if status != 0 { call!(0xca2ff0, status, img(0x263ff08)); }
    }
    if r32(slot()) == 0x8007000e {
        let device = r64(img(0x3763520));
        if callp!({ r64(r64(device) + 0x118) }, device) as u8 != 0 { call!(0x27cb90, 0x20070010u32); }
    }
    0x20070000
});

/// An owner (event 0x18) lets go of this unit: every slot it holds (of four, 0x68..0xa8) that agrees with the event's
/// key mask is noted and optionally restarted; the noted slots then announce the release.
port!(0x144cbc0, release_owner_slots(this: u64, event: u64, third: u64) -> u64 {
    let f = Frame::exact(0x58);
    let owner = r64(event + 0x18);
    if owner == 0 { return 1; }
    let keys = r8(event + 0x20);
    let scale = rd::<f32>(img(0x2695558));
    let mut slots = 0u8;
    let mut rdx = event;
    let mut r8_left = third;
    for i in 0..4u32 {
        let value = this + 0x70 + i as u64 * 16;
        if r64(value - 8) != owner { continue; }
        let level = (r16(value) as i16 as i32 as f32 * scale).to_bits();
        // r8 keeps these bits until the call of 0x143eec0 below
        r8_left = level as u64;
        if keys & call!(0x1436d40, this, i, level) as u8 == 0 { continue; }
        slots |= 1u8 << i;
        if r8(event + 0x21) != 0 {
            let time = r32(img(0x3a9577c)).wrapping_sub(r32(img(0x32c3d78)));
            let id = r32(img(0x3a95778)).wrapping_add(r32(img(0x32c1e70)));
            w64(value - 8, (id as u64) | ((time as u64) << 32));
            w16(value, 0);
            w32(value + 4, 0);
        }
    }
    if r8(event + 0x21) != 0 { call!(0x1458bb0, this, owner); }
    let mut all = false;
    if r8(this + 0x4b) & 0x20 != 0 {
        if callp!({ r64(r64(this) + 0x48) }, this, 1u8) as u8 == 0 {
            all = true;
            if slots & 5 != 0 { slots |= 5; }
            if slots & 0xa != 0 { slots |= 0xa; }
        }
    }
    if slots != 0 {
        let answer = call!(0x143eec0, this, slots, r8_left);
        if owner == this { return 0; }
        if all && answer as u8 == 0 {
            for i in 0..4u32 {
                if slots & (1 << i) == 0 { continue; }
                let flags = this + 0x72 + i as u64 * 16;
                if r8(flags) >> 1 & 1 != 0 { return 0; }
                w16(flags, r16(flags) | 2);
            }
            call!(0x143a470, this, slots);
            for i in 0..4u32 {
                if slots & (1 << i) == 0 { continue; }
                let flags = this + 0x72 + i as u64 * 16;
                w16(flags, r16(flags) & 0xfffd);
            }
        }
    }
    if owner != this && call!(0x142c250, this + 0xb8, 9u32) as u8 != 0 {
        let listeners = call!(0x142c0f0, this + 0xb8, 9u32);
        call!(0x2de740, listeners, event);
    }
    0
});

/// The same fixed-step walk for 28-byte values (two vectors and a number), sampled by 0x12c8000.
port!(0x12ca5d0, evaluate_box_track(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xd8);
    let block = thread_block() + 0x40;
    let c = collect_track(block, this, table, key, offsets, 0, 0x12c8000, 28);
    let item = |i: i64| block.wrapping_add((0x378 + i * 28) as u64);
    let weight = |i: i64| rd::<f32>(block.wrapping_add((0x178 + i * 4) as u64));
    let copy = |to: u64, from: u64| for k in 0..7u64 { w32(to + k * 4, r32(from + k * 4)) };
    if !c.found {
        if c.any != 0 { copy(out, key + 8); }
        return c.any as u64;
    }
    if c.count == 1 || c.left > rd::<f32>(img(0x27b275c)) {
        let last = item(c.count.wrapping_sub(1) as i64);
        copy(out, last);
        return (r32(last + 0x18) as u64 & !0xff) | 1;
    }
    give_rest_to_last(block + 0x178, c.count, c.left);
    let mut i = last_overlap(block + 0x178, c.count, rd::<f32>(img(0x2658848)));
    let three = rd::<f32>(img(0x26400f4));
    let mut total = weight(i + 1);
    let result = (i.wrapping_mul(28) as u64 & !0xff) | 1;
    copy(out, item(i + 1));
    loop {
        let w = weight(i);
        total += w;
        let t = w / total;
        let s = (three - (t + t)) * (t * t);
        for part in [0u64, 0xc] {
            let current: [f32; 3] = rd(out + part);
            let value: [f32; 3] = rd(item(i) + part);
            for k in 0..3usize { wr(out + part + k as u64 * 4, (value[k] - current[k]) * s + current[k]); }
        }
        let last = rd::<f32>(out + 0x18);
        wr(out + 0x18, (rd::<f32>(item(i) + 0x18) - last) * s + last);
        i -= 1;
        if i < 0 { return result; }
    }
});

/// The same fixed-step walk for colours: four bytes cross-faded one by one, each step truncated to a whole number.
port!(0x121d6a0, evaluate_color_track(this: u64, table: u64, key: u64, out: u64, unused: u64, offsets: u64) -> u64 {
    let f = Frame::exact(0xd8);
    let block = thread_block() + 0x40;
    let c = collect_track(block, this, table, key, offsets, 0, 0x121b6d0, 4);
    let item = |i: i64| block.wrapping_add((0x378 + i * 4) as u64);
    let weight = |i: i64| rd::<f32>(block.wrapping_add((0x178 + i * 4) as u64));
    if !c.found {
        if c.any != 0 { w32(out, r32(key + 8)); }
        return c.any as u64;
    }
    if c.count == 1 || c.left > rd::<f32>(img(0x27b275c)) {
        let value = r32(item(c.count.wrapping_sub(1) as i64));
        w32(out, value);
        return (value as u64 & !0xff) | 1;
    }
    give_rest_to_last(block + 0x178, c.count, c.left);
    let mut i = last_overlap(block + 0x178, c.count, rd::<f32>(img(0x2658848)));
    let three = rd::<f32>(img(0x26400f4));
    let first = r32(item(i + 1));
    let mut total = weight(i + 1);
    let (mut c1, mut c2, mut c3) = ((first >> 8) as u8, (first >> 16) as u8, (first >> 24) as u8);
    w32(out, first);
    loop {
        let w = weight(i);
        total += w;
        let t = w / total;
        let s = (three - (t + t)) * (t * t);
        let step = |to: u8, from: u8| h::cvttss2si32(((to as i32 - from as i32) as f32 * s).to_bits()) as u32;
        c2 = c2.wrapping_add(step(r8(item(i) + 2), c2) as u8);
        w8(out + 2, c2);
        let second = step(r8(item(i) + 1), c1);
        let c0 = r8(out);
        c1 = c1.wrapping_add(second as u8);
        w8(out + 1, c1);
        w8(out, c0.wrapping_add(step(r8(item(i)), c0) as u8));
        let fourth = step(r8(item(i) + 3), c3);
        c3 = c3.wrapping_add(fourth as u8);
        w8(out + 3, c3);
        i -= 1;
        if i < 0 { return (fourth as u64 & !0xff) | 1; }
    }
});

/// Takes one record from the pool, adding a fresh 0x410-byte chunk to it when the free list is empty.
unsafe fn take_record(pool: u64) -> u64 {
    if r64(pool + 0xd8) == 0 {
        let chunk = call!(0x12e0230);
        let head = pool + 0xf0;
        let last = r64(head + 0x20);
        let node = chunk + 0x410;
        let parent = r64(node + 0x18);
        if parent != 0 && r64(parent + 0x20) == node { w64(parent + 0x20, r64(node + 8)); }
        let next = r64(node + 8);
        if next != 0 { w64(next + 0x10, r64(node + 0x10)); }
        let previous = r64(node + 0x10);
        if previous != 0 { w64(previous + 8, r64(node + 8)); }
        w64(node + 0x10, 0);
        w64(node + 8, 0);
        w64(node + 0x18, 0);
        let anchor = if last != 0 { last } else { head };
        let mut after = r64(anchor + 0x10);
        w64(anchor + 0x10, node);
        w64(node + 8, anchor);
        w64(node + 0x10, after);
        let owner = r64(anchor + 0x18);
        w64(node + 0x18, owner);
        if r64(owner + 0x20) == anchor {
            w64(owner + 0x20, node);
            after = r64(node + 0x10);
        }
        if after != 0 { w64(after + 8, node); }
        w64(node + 0x18, head);
        let mut link = chunk + 0xc8;
        w64(head + 0x20, node);
        let end = chunk + 0x400;
        w64(pool + 0xd8, chunk);
        let mut record = chunk;
        while link < end {
            w64(record, link);
            record += 0xc8;
            w64(link - 0xc0, 0);
            link += 0xc8;
        }
        record -= 0xc8;
        w64(record, 0);
        w64(pool + 0xe0, record);
    }
    let record = r64(pool + 0xd8);
    w64(pool + 0xd8, r64(record));
    let end = pool + 0x10;
    if r64(pool + 8) != end { w64(r64(pool + 0x18), record); } else { w64(pool + 8, record); }
    w64(record, end);
    w64(record + 8, r64(pool + 0x18));
    w64(pool + 0x18, record);
    if record == r64(pool + 0xe0) { w64(pool + 0xe0, 0); }
    w32(pool + 0xe8, r32(pool + 0xe8).wrapping_add(1));
    record
}

/// The array of 16-byte entries the thread gathers in `block` (data 8, count 0x10, capacity 0x14), grown by 0x20 entries
/// when full. Gives the data and the count.
unsafe fn room_for_entry(block: u64) -> (u64, u32) {
    let count = r32(block + 0x10);
    let capacity = r32(block + 0x14);
    if count != capacity { return (r64(block + 8), count); }
    let new = call!(0x136f140, capacity.wrapping_add(0x20) as u64 * 0x10);
    let old = r64(block + 8);
    w32(block + 0x14, r32(block + 0x14).wrapping_add(0x20));
    if old != 0 {
        call!(0x1a282e0, new, old, (r32(block + 0x10) as u64) << 4);
        call!(0x136f150, r64(block + 8));
    }
    let count = r32(block + 0x10);
    w64(block + 8, new);
    (new, count)
}

/// Creates the records asked for (first those bound to the caller's items, then plain ones) up to the object's limit, and
/// hands the gathered batch to its virtual 0x78.
port!(0x121e2d0, create_records(this: u64, plain: u32, extra: u32, pool: u64, bound: u64, items: u64, stride: u64) -> u64 {
    let f = Frame::exact(0x58);
    let block = thread_block() + 0x40;
    let mut rax = tls();
    let mut bound = bound as u32;
    let mut item = items;
    while bound != 0 {
        rax = r32(this + 0x124) as u64;
        if r32(this + 0x168) >= rax as u32 { break; }
        let record = take_record(pool);
        w32(this + 0x168, r32(this + 0x168).wrapping_add(1));
        let (data, count) = room_for_entry(block);
        bound -= 1;
        rax = count.wrapping_add(1) as u64;
        w32(block + 0x10, rax as u32);
        let entry = data + count as u64 * 16;
        w64(entry + 8, item);
        item = item.wrapping_add(stride as u32 as u64);
        w64(entry, record);
        if r32(block + 0x10) >= 0x80 { rax = callp!({ r64(r64(this) + 0x78) }, this, extra); }
    }
    let mut plain = plain;
    while plain != 0 {
        rax = r32(this + 0x124) as u64;
        if r32(this + 0x168) >= rax as u32 { break; }
        let record = take_record(pool);
        w32(this + 0x168, r32(this + 0x168).wrapping_add(1));
        let (data, count) = room_for_entry(block);
        rax = count.wrapping_add(1) as u64;
        w32(block + 0x10, rax as u32);
        let entry = data + count as u64 * 16;
        w64(entry, record);
        w64(entry + 8, 0);
        plain -= 1;
    }
    if r32(block + 0x10) != 0 { rax = callp!({ r64(r64(this) + 0x78) }, this, extra); }
    rax
});

/// Releases every held object of the list of 0x30-byte items (`count` of them from `first`).
unsafe fn release_slots(first: u64, count: u32, mut rax: u64) -> u64 {
    let mut slot = first;
    for _ in 0..count {
        let held = r64(slot);
        if held != 0 {
            rax = callp!({ r64(r64(held) + 0x18) }, held);
            w64(slot, 0);
        }
        slot += 0x30;
    }
    rax
}

/// Drains a queue that was filled while the owner was busy: hands every queued command to its receiver, drops the
/// references, runs the queued callbacks and releases the dependants of the queued objects, each object once.
port!(0x1233ab0, flush_deferred(this: u64) -> u64 {
    let f = Frame::exact(0x58);
    let queue = r64(this + 0x30);
    w64(this + 0x30, r64(queue + 0x2078));
    let mut spill = r32(queue + 0x1838);
    let mut inline = r32(queue + 0xc30);
    let mut rax = inline.wrapping_add(spill) as u64;
    if rax != 0 {
        let depth = img(0x37f8520);
        let mut index = 0u32;
        loop {
            let command = if index < inline {
                queue + 0xc38 + index as u64 * 0x30
            } else {
                (index - inline) as u64 * 0x30 + r64(queue + 0x1848)
            };
            let level = r32(depth);
            let entry = img(0x37f8530).wrapping_add(level as u64 * 0xb0);
            w32(depth, level.wrapping_add(1));
            w32(entry, r32(command));
            w64(entry + 8, r64(command + 8));
            w64(entry + 0x28, r64(command + 0x10));
            w64(entry + 0x38, r64(command + 0x18));
            w64(entry + 0x40, r64(command + 0x20));
            let held = r64(command + 0x28);
            if held != 0 { callp!({ r64(r64(held) + 0x10) }, held); }
            let old = r64(entry + 0x48);
            if old != 0 { callp!({ r64(r64(old) + 0x18) }, old); }
            w64(entry + 0x48, r64(command + 0x28));
            let kind = r16(r64(command + 0x10) + 4) as u32;
            w32(entry + 0x24, kind);
            let receiver = r64(command + 8);
            callp!({ r64(receiver + 0xb0) }, entry, kind as u64);
            let level = r32(depth).wrapping_sub(1);
            let offset = level as u64 * 0xb0;
            w32(depth, level);
            let held = r64(img(0x37f8578).wrapping_add(offset));
            if held != 0 { callp!({ r64(r64(held) + 0x18) }, held); }
            w64(img(0x37f8578).wrapping_add(offset), 0);
            index += 1;
            spill = r32(queue + 0x1838);
            inline = r32(queue + 0xc30);
            rax = inline.wrapping_add(spill) as u64;
            if index >= rax as u32 { break; }
        }
    }
    if inline != 0 {
        rax = release_slots(queue + 0xc60, inline, rax);
        w32(queue + 0xc30, r32(queue + 0xc30).wrapping_sub(inline));
        spill = r32(queue + 0x1838);
    }
    if spill != 0 {
        rax = release_slots(r64(queue + 0x1848) + 0x28, spill, rax);
        w32(queue + 0x1838, r32(queue + 0x1838).wrapping_sub(spill));
    }

    let mut inline = r32(queue + 8);
    if r32(queue + 0xc10).wrapping_add(inline) != 0 {
        let mut index = 0u32;
        loop {
            let call = if index < inline {
                queue + 0x10 + index as u64 * 24
            } else {
                r64(queue + 0xc20) + (index - inline) as u64 * 24
            };
            let object = r64(call);
            let flag = r32(call + 0x10);
            let argument = r64(call + 8);
            let target = r64(object + 0x40) + 0x828;
            rax = if flag != 0 { call!(0x122df90, target, argument, flag) } else { call!(0x12309f0, target, argument) };
            let extra = r32(queue + 0xc10);
            index += 1;
            inline = r32(queue + 8);
            if index >= extra.wrapping_add(inline) { break; }
        }
    }
    w32(queue + 8, 0);
    w32(queue + 0xc10, 0);
    if r32(queue + 0xc1c) as i32 >= 0 {
        let block = r64(queue + 0xc20);
        if block != 0 {
            let bytes = r32(queue + 0xc18) as u64 * 24;
            rax = bytes;
            if bytes <= 0x100 {
                rax = pool_block(block);
                w64(queue + 0xc20, 0);
                w32(queue + 0xc18, 0);
            }
        }
    }

    // the objects already released, so that each is released once
    let mut seen = 0u64;
    let mut count = 0u32;
    let mut capacity = 0u32;
    let mut inline = r32(queue + 0x1858);
    if r32(queue + 0x2060).wrapping_add(inline) != 0 {
        let mut index = 0u32;
        loop {
            let slot = if index < inline {
                queue + 0x1850 + (index as u64 + 1) * 16
            } else {
                (index - inline) as u64 * 16 + r64(queue + 0x1850 + 0x820)
            };
            rax = slot;
            let dependant = r64(slot + 8);
            let object = r64(slot);
            if dependant != 0 {
                w64(slot, 0);
                let held = r64(object + 0x48);
                if held != 0 { callp!({ r64(r64(held) + 0x18) }, held); }
                w64(object + 0x48, 0);
                let mut known = false;
                for i in 0..count {
                    known |= r64(seen + i as u64 * 8) == object;
                }
                if !known {
                    if count >= capacity && count.wrapping_add(1) > capacity {
                        let more = count.wrapping_sub(capacity).wrapping_add(1).max(0x20);
                        let old = capacity;
                        capacity = capacity.wrapping_add(more);
                        seen = call!(0x24bce0, img(0x3014380), seen, old.wrapping_mul(8), capacity.wrapping_mul(8));
                    }
                    count += 1;
                    w64(seen + (count as u64 - 1) * 8, object);
                    rax = call!(0x12345d0, dependant, object, 1u8);
                }
            }
            let extra = r32(queue + 0x2060);
            index += 1;
            inline = r32(queue + 0x1858);
            if index >= extra.wrapping_add(inline) { break; }
        }
    }
    w32(queue + 0x1858, 0);
    let flags = r32(queue + 0x206c) as i32;
    w32(queue + 0x2060, 0);
    if flags >= 0 {
        let block = r64(queue + 0x2070);
        if block != 0 {
            let bytes = r32(queue + 0x2068) as u64 * 16;
            rax = bytes;
            if bytes <= 0x100 {
                rax = pool_block(block);
                w64(queue + 0x2070, 0);
                w32(queue + 0x2068, 0);
            }
        }
    }
    if seen != 0 {
        rax = if capacity.wrapping_mul(8) <= 0x100 { pool_block(seen) } else { call!(0x280220, seen, 0u64) };
    }
    rax
});

/// Adds `by` to the reference word of a shared 32-byte-aligned block and gives the new value.
unsafe fn add_reference(block: u64, by: u32) -> u32 {
    let word = &*((block + 0x78) as *const core::sync::atomic::AtomicU32);
    word.fetch_add(by, core::sync::atomic::Ordering::SeqCst).wrapping_add(by)
}

/// Drops one reference (0x100) of the block a tagged handle points at, destroying it with the last one.
unsafe fn drop_handle(handle: u64) {
    if handle >= 0x20 && add_reference(handle & !0x1f, 0xffff_ff00) == 0 {
        call!(0x16046d0, handle & !0x1f);
    }
}

/// Fills `out` (a number and three words) for the object a slot refers to: the slot's own cached value when it is still
/// valid, else the object's value chosen by the answers of the providers chain.
port!(0xc82450, resolve_value(this: u64, out: u64) -> u64 {
    let f = Frame::exact(0xb8);
    let handle_at = f.at(8);
    let source = r64(this);
    let mut handle = (r32(source) & 0x1f) as u64;
    w64(handle_at, handle);
    if (r64(source) ^ handle) & !0x1f != 0 {
        handle = ((r64(source) ^ handle) & 0x1f) ^ r64(source);
        w64(handle_at, handle);
        if handle >= 0x20 { add_reference(handle & !0x1f, 0x100); }
    }
    let copy = |from: u64| {
        w32(out, r32(from));
        w64(out + 8, r64(from + 8));
        w64(out + 0x10, r64(from + 0x10));
        w64(out + 0x18, r64(from + 0x18));
    };
    if call!(0xc84c70, this, handle_at) as u8 != 0 {
        let handle = r64(handle_at);
        copy(this + 0x10);
        drop_handle(handle);
        return out;
    }
    let holder = r64(this + 0x30);
    let provider = if r8(holder + 0x20) >> 6 & 1 != 0 { call!(0x63f2d0, holder) } else { 0 };
    if provider == 0 {
        let handle = r64(handle_at);
        let block = handle & !0x1f;
        copy(block + 0xd8);
        if handle >= 0x20 && add_reference(block, 0xffff_ff00) == 0 { call!(0x16046d0, block); }
        return out;
    }
    let number = r32((r64(handle_at) & !0x1f) + 0x110);
    let local = f.at(-0x80);
    let text = f.at(-0x78);
    w64(text, 0x10);
    let present = number != 0xffff_ffff;
    w32(local, 0);
    call!(0x63d3c0, f.at(-0x70));
    w32(f.at(-0x64), 0x4000_0000);
    w16(f.at(-0x60), 0xf);
    w8(f.at(-0x5e), 0);
    if number != 0xffff_ffff {
        let buffer = f.at(-0x58);
        let owner = r64(this + 8);
        let key = (r64(handle_at) & !0x1f) + 0x108;
        let found = call!(0x828a40, r64(owner) & !1, buffer, key);
        if found != local {
            w32(local, r32(found));
            call!(0x6474b0, text, found + 8);
            w16(f.at(-0x60), r16(found + 0x20));
            w8(f.at(-0x5e), r8(found + 0x22));
        }
        drop_handle(r64(f.at(-0x50)));
    }
    let listed = r64(provider + 0x130);
    let first = if listed != 0 { r64(listed) & !1 } else { 0 };
    let query = f.at(-0x98);
    w8(f.at(-0x90), present as u8);
    w64(query, handle_at);
    w64(f.at(-0x88), local);
    let mut node = if first != 0 { first - 8 } else { 0 };
    let mut answer = 0u8;
    if node != 0 {
        answer = call!(0xc7b5a0, query, node) as u8;
        if r8((r64(handle_at) & !0x1f) + 0x102) != 0 {
            loop {
                let next = if r8(node + 8) & 1 != 0 { 0 } else { r64(node + 8) };
                node = if next != 0 { next - 8 } else { 0 };
                if node == 0 || answer != 0 { break; }
                answer = call!(0xc7b5a0, query, node) as u8;
            }
        }
    }
    let block = r64(handle_at) & !0x1f;
    if answer != (r8(block + 0x101) != 0) as u8 {
        copy(block + 0x98);
    } else {
        w32(out, 0);
        w64(out + 0x10, r64(img(0x3364ad0)));
        w64(out + 8, 0);
        w64(out + 0x18, 0);
    }
    drop_handle(r64(text));
    drop_handle(r64(handle_at));
    out
});

/// Takes a four-link node out of its chain (+8 and +0x10 neighbours, +0x18 the owner whose +0x20 may point at it),
/// leaving in `rax` what the original leaves there.
unsafe fn unlink_node(node: u64, rax: &mut u64) {
    let owner = r64(node + 0x18);
    if owner != 0 && r64(owner + 0x20) == node {
        *rax = r64(node + 8);
        w64(owner + 0x20, *rax);
    }
    let before = r64(node + 8);
    if before != 0 {
        *rax = r64(node + 0x10);
        w64(before + 0x10, *rax);
    }
    let after = r64(node + 0x10);
    if after != 0 {
        *rax = r64(node + 8);
        w64(after + 8, *rax);
    }
    w64(node + 0x10, 0);
    w64(node + 8, 0);
    w64(node + 0x18, 0);
}

/// Frees the array held at `slot` (pooling small ones) given the addresses of its flags and capacity, and clears it.
unsafe fn drop_array(slot: u64, flags: u64, capacity: u64, item: u32) {
    let block = r64(slot);
    if block == 0 { return; }
    if (r32(flags) as i32) < 0 {
        call!(0x280220, block, 0u64);
    } else if r32(capacity).wrapping_mul(item) <= 0x100 {
        pool_block(block);
    } else {
        call!(0x280220, block, 0u64);
    }
    w64(slot, 0);
}

port!(0x1167b00, destroy_world(this: u64) -> u64 {
    let f = Frame::exact(0x48);
    w64(this, img(0x27adda8));
    let hook = r64(img(0x37ebf60));
    if hook != 0 { callp!(hook, this); }
    let child = r64(this + 0xcc8);
    if child != 0 {
        call!(0x11c6c00, child);
        let child = r64(this + 0xcc8);
        if child != 0 {
            call!(0x11c4ff0, child);
            call!(0x1a21c20, child, 0x1130u32);
        }
        w64(this + 0xcc8, 0);
    }
    let child = r64(this + 0xcd0);
    if child != 0 {
        call!(0x12436c0, child);
        call!(0x1a21c20, child, 0x20u32);
        w64(this + 0xcd0, 0);
    }
    let service = r64(this + 0x820);
    if service != 0 {
        call!(0x11652d0, service, 0u64);
        let service = r64(this + 0x820);
        if service != 0 { callp!({ r64(r64(service) + 0x18) }, service); }
        w64(this + 0x820, 0);
    }
    w8(this + 0xd08, 0);
    call!(0x1231110, this + 0x670);
    call!(0x1168c10, this);
    for i in 0..2u64 {
        let slot = this + 0x1ac8 + i * 8;
        let held = r64(slot);
        if held != 0 {
            callp!({ r64(r64(held) + 0x28) }, held);
            w64(slot, 0);
        }
    }
    call!(0x1230360, this + 0x828);
    let mut ignored = 0u64;
    let mut node = r64(this + 0x18);
    while node != 0 {
        let object = r64(node);
        let next = r64(node + 0x10);
        if object != 0 && r8(object + 0xa8) != 3 { unlink_node(node, &mut ignored); }
        node = next;
    }
    let mut node = r64(this + 0x18);
    while node != 0 {
        let next = r64(node + 0x10);
        let object = r64(node);
        if object != 0 && r8(object + 0xa8) == 3 { call!(0x11be3e0, object); }
        node = next;
    }
    call!(0x1a21c20, r64(this + 0xcd8), 0x68u32);
    let mut node = r64(this + 0x18);
    let anchor = this + 8;
    while node != 0 {
        let next = r64(node + 0x10);
        w64(node + 0x18, 0);
        w64(node + 8, 0);
        w64(node + 0x10, 0);
        node = next;
    }
    w64(anchor + 0x10, 0);
    w64(anchor + 0x20, anchor);
    call!(0x11f2dc0, this + 0x7f0);
    call!(0x11f2dc0, this + 0x7e0);
    call!(0x1231bb0, this + 0x800);
    call!(0x11c3d70, this + 0x720);
    let held = r64(this + 0x1b50);
    if held != 0 { call!(0x2fd7b0, held); }
    let held = r64(this + 0x1b58);
    if held != 0 { call!(0x2fd7b0, held); }
    drop_array(this + 0x1b40, this + 0x1b3c, this + 0x1b38, 8);
    drop_array(this + 0x1b28, this + 0x1b24, this + 0x1b20, 8);
    drop_array(this + 0x1b10, this + 0x1b0c, this + 0x1b08, 16);
    if r32(this + 0x1af4) & 3 == 3 { call!(0x280220, r64(this + 0x1af8), 0u64); }
    w32(this + 0x1af4, 0xa);
    w32(this + 0x1af0, 4);
    w64(this + 0x1af8, 0xbad);
    let held = r64(this + 0x1ae0);
    if held != 0 {
        callp!({ r64(r64(held) + 0x18) }, held);
        w64(this + 0x1ae0, 0);
    }
    call!(0x2686a0, this + 0x1aa0);
    for i in 1..=4u64 {
        let part = this + 0x17e0 - i * 0x2a8;
        call!(0x24b100, part + 0x18, 0x18u32, 0x1bu32, img(0x1167af0));
        call!(0x136f150, r64(part));
    }
    drop_array(this + 0xcf8, this + 0xcf4, this + 0xcf0, 8);
    call!(0x122db90, this + 0x828);
    let service = r64(this + 0x820);
    if service != 0 {
        callp!({ r64(r64(service) + 0x18) }, service);
        w64(this + 0x820, 0);
    }
    call!(0x1231200, this + 0x800);
    call!(0x11f2da0, this + 0x7f0);
    call!(0x11f2da0, this + 0x7e0);
    call!(0x11c1e10, this + 0x720);
    call!(0x12321e0, this + 0x6d0);
    call!(0x1230b80, this + 0x670);
    call!(0x11a8200, this + 0xf8);
    let mut rax = call!(0x11b40b0, this + 0xd8);
    for offset in [0xb0u64, 0x80, 0x58, 0x30, 8] { unlink_node(this + offset, &mut rax); }
    rax
});

/// Length of the zero-ended text at `text`.
unsafe fn text_length(text: u64) -> u64 {
    let mut length = 0u64;
    while r8(text + length) != 0 { length += 1; }
    length
}

/// Builds the engine's string of `text` into `buffer` (through the text and length pair at `pair`), describes it at
/// `describe`, and tells whether it equals the name `wanted`.
unsafe fn name_matches(text: u64, pair: u64, buffer: u64, describe: u64, mine: u64, theirs: u64, wanted: u64) -> bool {
    w64(pair, text);
    w64(pair + 8, text_length(text));
    call!(0x280b20, buffer, 0x104u32, pair, 0u32);
    w32(describe, r32(buffer) >> 2);
    w64(describe + 4, u64::MAX);
    w32(describe + 0xc, u32::MAX);
    call!(0x2d0cf0, describe, buffer);
    let flags = r32(buffer + 4);
    let held = r64(buffer + 8);
    let length = r32(buffer) >> 2;
    let mut other = wanted + 8;
    w64(mine, if flags >> 1 & 1 != 0 { held } else { buffer + 8 });
    let wanted_flags = r32(wanted + 4);
    w64(mine + 8, length as u64);
    if wanted_flags >> 1 & 1 != 0 { other = r64(other); }
    let wanted_length = r32(wanted) >> 2;
    w64(theirs, other);
    w64(theirs + 8, wanted_length as u64);
    wanted_length == length && call!(0x2820a0, theirs, mine, 0u32) as u32 == 0
}

/// Frees the heap text of an engine string.
unsafe fn free_text(buffer: u64) {
    if r32(buffer + 4) & 3 == 3 { call!(0x280220, r64(buffer + 8), 0u64); }
}

/// Binds every entry of an item (groups are walked recursively) whose name is the wanted one to the target object.
port!(0x123a750, bind_named_entries(this: u64, item: u64, context: u64, sink: u64, value: u64, wanted: u64, lookup: u64, mode: u32, extra: u64) -> u64 {
    let f = Frame::exact(0x358);
    let visit = |child: u64| call!(0x123a750, this, child, context, sink, value, wanted, lookup, mode, extra);
    if r32(item + 8) == 3 {
        if r32(item + 0x78) >> 7 & 1 != 0 {
            let chosen = call!(0x12e93c0, item, f.at(0x10)) as u32;
            let count = call!(0x12725d0, item);
            if chosen >= count as u32 { return count; }
            return visit(call!(0x1271a30, item, chosen));
        }
        let mut rax = call!(0x12725d0, item);
        for i in 0..rax as u32 { rax = visit(call!(0x1271a30, item, i)); }
        return rax;
    }
    let count = |item: u64| callp!({ r64(r64(item) + 0xa0) }, item);
    let mut rax = count(item);
    if rax as u32 == 0 { return rax; }
    let mut index = 0u32;
    loop {
        'entry: {
            let entry;
            let mut slot = 0u32;
            if r32(item + 8) == 0xc {
                let table = r64(item + 0x88);
                if index >= r32(table + 0x30) { break 'entry; }
                let text = r64(r64(table + 0x34) + index as u64 * 12 + 4);
                if text == 0 { break 'entry; }
                let buffer = f.at(-0x168);
                let same = name_matches(text, f.at(-0x2e8), buffer, f.at(-0x58), f.at(-0x2d8), f.at(-0x2c8), wanted);
                free_text(buffer);
                if !same { break 'entry; }
                entry = 0;
            } else {
                entry = callp!({ r64(r64(item) + 0xa8) }, item, index);
                if entry == 0 { break 'entry; }
                let text = r64(entry + 8);
                if text == 0 { break 'entry; }
                let buffer = f.at(-0x288);
                let same = name_matches(text, f.at(-0x2b8), buffer, f.at(-0x178), f.at(-0x2a8), f.at(-0x298), wanted);
                if same { slot = r32(call!(0x1173100, f.at(-0x2f8), lookup, entry, mode)); }
                free_text(buffer);
                w32(buffer + 4, 0xa);
                w32(buffer, 4);
                w64(buffer + 8, 0xbad);
                if !same { break 'entry; }
            }
            let flags = r16(r64(context) + 0x72);
            if flags >> 5 & 1 == 0 {
                let channel = call!(0x12fddf0, 2u32, if mode == 1 { index } else { 0x12 }) as u16;
                w32(f.at(0x10), 0x0200_0001);
                let part = if entry != 0 { entry + 0x68 } else { 0 };
                let wanted_value = r64(value);
                let owner = r64(this + 8);
                let class = r8(owner + 0x13);
                if !(class <= 8 && 0x158u32 >> class & 1 != 0) { call!(0x11a0920, owner, 0u8); }
                let third = r64(r64(owner + 0x70) + 4);
                call!(0x1172d00, r64(sink), slot, context, third, 0u8, part, f.at(0x10), channel, 5u32, 3u32, wanted_value, extra);
                r64(context);
            }
            callp!({ r64(r64(item) + 0xe0) }, item, index);
        }
        index += 1;
        rax = count(item);
        if index >= rax as u32 { return rax; }
    }
});

/// Writes a text and length pair.
unsafe fn put_pair(at: u64, first: u64, second: u64) {
    w64(at, first);
    w64(at + 8, second);
}

/// Writes the text and length of an engine string at `at`.
unsafe fn put_view(at: u64, string: u64) {
    let text = if r32(string + 4) >> 1 & 1 != 0 { r64(string + 8) } else { string + 8 };
    put_pair(at, text, (r32(string) >> 2) as u64);
}

/// Puts an engine string back to its empty state.
unsafe fn reset_text(string: u64) {
    w32(string + 4, 0xa);
    w32(string, 4);
    w64(string + 8, 0xbad);
}

/// Sends a fixed message to a logger unless it is muted (+0x1c): to its own stream, or (+0x1d) through a string built in
/// `buffer`. The last three addresses are where the caller keeps the pairs.
unsafe fn log_message(logger: u64, message: u64, length: u64, buffer: u64, pair: u64, view: u64, short: u64, reset: bool) {
    if r8(logger + 0x1c) != 0 { return; }
    if r8(logger + 0x1d) == 0 {
        put_pair(short, img(message), length);
        call!(0x2819e0, r64(logger + 8), short);
        return;
    }
    call!(0x280b70, buffer, 0x80u32, 1u32);
    put_pair(pair, img(message), length);
    call!(0x2819e0, buffer, pair);
    put_view(view, buffer);
    call!(0x2f7fe0, logger, view);
    free_text(buffer);
    if reset { reset_text(buffer); }
}

/// Destroys a log scope object built by 0x6f1200.
unsafe fn close_scope(scope: u64) {
    call!(0x2f7c20, scope + 0x88);
    free_text(scope);
}

/// Resolves a slash-separated path of names from an object: "." stays, ".." goes to the parent, one name goes to the
/// root, "name+N"/"name-N" steps to a numbered sibling, a bracketed name goes through another lookup and anything else is
/// looked up as a child (how is chosen by `mode`). Failures are logged when `report` is set; `found` gets the name of
/// the result's owner.
port!(0x1426440, resolve_path(path: u64, object: u64, found: u64, report: u8, mode: u32) -> u64 {
    let f = Frame::exact(0x428);
    let same = |text: u64, length: u32, name: u64| -> bool { call!(0x1a288f0, text, r64(img(name)), length) as u32 == 0 };
    let start = r32(path + 8);
    if start == r32(img(0x2f86268)) && same(r64(path), start, 0x2f86260) { return object; }
    let cursor = f.at(-0x3f8);
    let p40 = f.at(-0x3e8);
    let p50 = f.at(-0x3d8);
    let p60 = f.at(-0x3c8);
    let p70 = f.at(-0x3b8);
    let m80 = f.at(-0x3a8);
    let m70 = f.at(-0x398);
    let text_a = f.at(-0x388);
    let p30 = f.at(-0x2f8);
    let text_c = f.at(-0x2e8);
    let text_d = f.at(-0x258);
    let scope_a = f.at(-0x198);
    let scope_c = f.at(-0xe8);
    let number = f.at(8);
    let mut index = 0u32;
    let mut object = object;
    put_pair(cursor, img(0x263ff08), 0);
    w64(p30, object);
    let next = |index: u32| -> u32 { call!(0x284ad0, path, cursor, img(0x2f86250), index, 1u32) as u32 };
    let logger_of = |scope: u64| -> u64 { call!(0x6f1200, scope) + 0x88 };
    if object == 0 {
        index = next(0);
        if index != u32::MAX {
            object = call!(0x14280d0, cursor);
            if object == 0 {
                if report == 0 { return 0; }
                let logger = logger_of(scope_a);
                log_message(logger, 0x27d9048, 0x1d, text_a, p40, p30, m70, true);
                call!(0x2acbf0, logger, cursor);
                close_scope(scope_a);
                return 0;
            }
        } else {
            if report == 0 { return 0; }
            let logger = logger_of(scope_a);
            log_message(logger, 0x27d9028, 0x1c, text_a, p40, p30, m70, true);
            call!(0x2acbf0, logger, path);
            close_scope(scope_a);
            return 0;
        }
    }
    let empty = img(0x2f2f7d0);
    loop {
        index = next(index);
        if index == u32::MAX { break; }
        let mut length = r64(cursor + 8);
        let mut text = r64(cursor);
        if length as u32 == r32(img(0x2f86268)) && same(text, length as u32, 0x2f86260) { continue; }
        if length as u32 == r32(img(0x2f86288)) && same(text, length as u32, 0x2f86280) {
            index = next(index);
            if index == u32::MAX {
                if report == 0 { return 0; }
                let scope = call!(0x6f1200, scope_a);
                log_message(scope + 0x88, 0x27d9068, 0x20, text_c, p50, p50, p50, false);
                close_scope(scope_a);
                return 0;
            }
            object = call!(0x14280d0, cursor);
            if object != 0 { continue; }
            if report == 0 { return 0; }
            let logger = logger_of(scope_a);
            log_message(logger, 0x27d9048, 0x1d, text_a, p50, p70, p60, true);
            call!(0x2acbf0, logger, cursor);
            close_scope(scope_a);
            return 0;
        }
        if length as u32 == r32(img(0x2f86278)) && same(text, length as u32, 0x2f86270) {
            object = r64(object + 0x18);
            if object != 0 { continue; }
            if report == 0 { return 0; }
            w64(number, r64(p30));
            let logger = logger_of(scope_a);
            log_message(logger, 0x27d9090, 0x1b, text_a, p50, p70, p60, true);
            call!(0x2acbf0, logger, path);
            if r8(logger + 0x1c) == 0 {
                if r8(logger + 0x1d) == 0 {
                    call!(0x14e6720, r64(logger + 8), number);
                } else {
                    call!(0x280b70, text_c, 0x80u32, 1u32);
                    call!(0x14e6720, text_c, number);
                    put_view(m80, text_c);
                    call!(0x2f7fe0, logger, m80);
                    free_text(text_c);
                }
            }
            close_scope(scope_a);
            return 0;
        }
        if length as u32 == r32(img(0x2f86298)) && same(text, length as u32, 0x2f86290) {
            let holder = r64(call!(0x70d2a0));
            let name = if holder != 0 { holder + 0x18 } else { empty };
            put_view(f.at(-0x230), name);
            object = call!(0x14e97d0, object, f.at(-0x230), 1u8);
            if object != 0 { continue; }
            return 0;
        }

        // "name+N" / "name-N"
        let mut suffix = r32(img(0x2f862a8));
        let mut matched = false;
        if length as u32 >= suffix {
            put_pair(f.at(-0x220), text, suffix as u64);
            let differs = call!(0x2820a0, f.at(-0x220), img(0x2f862a0), 1u32) as u32 != 0;
            length = r64(cursor + 8);
            suffix = r32(img(0x2f862a8));
            text = r64(cursor);
            matched = !differs;
        }
        if matched {
            let parent = r64(object + 0x18);
            if parent == 0 { return 0; }
            let skip = suffix as i32 as i64 as u64;
            length = length.wrapping_sub(skip);
            w32(number, 0);
            w64(cursor + 8, length);
            let sign_at = skip.wrapping_add(text);
            w64(cursor, sign_at);
            let sign = r8(sign_at);
            if sign != b'+' && sign != b'-' { return 0; }
            w64(cursor, sign_at + 1);
            w64(cursor + 8, length.wrapping_sub(1));
            if call!(0x282210, cursor, number) as u8 == 0 { return 0; }
            let own = r64(object + 0x58);
            let name = if own != 0 { own + 0x18 } else { empty };
            put_view(f.at(-0x210), name);
            call!(0x280b20, text_a, 0x80u32, f.at(-0x210), 1u32);
            // the trailing digits of the object's name
            let mut left = (r32(text_a) >> 2).wrapping_sub(1);
            let mut digits = 0u32;
            if left != 0 {
                let mut scale = 1u32;
                let heap = r32(text_a + 4) >> 1 & 1 != 0;
                let held = r64(text_a + 8);
                let mut at = left as u64;
                loop {
                    let data = if heap { held } else { text_a + 8 };
                    let c = r8(data.wrapping_add(at)) as i8;
                    if c > 0x39 || c < 0x30 { break; }
                    at = at.wrapping_sub(1);
                    digits = digits.wrapping_add(((c as i32 - 0x30) as u32).wrapping_mul(scale));
                    scale = scale.wrapping_mul(10);
                    left = left.wrapping_sub(1);
                    if left == 0 { break; }
                }
            }
            let mut step = r32(number);
            if sign == b'-' { step = step.wrapping_neg(); }
            put_pair(f.at(-0x200), img(0x263ff08), 0);
            call!(0x2833a0, text_a, left.wrapping_add(1), 0xffff_ffffu32, f.at(-0x200));
            call!(0x2814b0, text_a, step.wrapping_add(digits));
            put_view(f.at(-0x1f0), text_a);
            object = call!(0x14e8f50, parent, f.at(-0x1f0));
            if object != 0 {
                free_text(text_a);
                reset_text(text_a);
                continue;
            }
            if report != 0 {
                let logger = logger_of(scope_c);
                log_message(logger, 0x27d90b0, 0x19, text_c, p50, p70, p60, true);
                if r8(logger + 0x1c) == 0 {
                    if r8(logger + 0x1d) == 0 {
                        put_view(m80, text_a);
                        call!(0x2819e0, r64(logger + 8), m80);
                    } else {
                        call!(0x280b70, scope_a, 0x80u32, 1u32);
                        put_view(m80, text_a);
                        call!(0x2819e0, scope_a, m80);
                        put_view(m80, scope_a);
                        call!(0x2f7fe0, logger, m80);
                        free_text(scope_a);
                    }
                }
                close_scope(scope_c);
            }
            free_text(text_a);
            return 0;
        }

        // a bracketed name
        let prefix = r32(img(0x2f862c8));
        if length as u32 >= prefix {
            put_pair(f.at(-0x1e0), text, prefix as u64);
            let differs = call!(0x2820a0, f.at(-0x1e0), img(0x2f862c0), 1u32) as u32 != 0;
            length = r64(cursor + 8);
            if !differs {
                let tail = r32(img(0x2f862d8));
                if length as u32 >= tail {
                    let end = length.wrapping_sub(tail as u64).wrapping_add(r64(cursor));
                    put_pair(f.at(-0x1d0), end, tail as u64);
                    if call!(0x2820a0, f.at(-0x1d0), img(0x2f862d0), 1u32) as u32 == 0 {
                        let begin = r64(cursor);
                        let skip = r32(img(0x2f862c8)) as u64;
                        let full = r64(cursor + 8);
                        let mut inner = skip.wrapping_add(begin);
                        let rest = full.wrapping_sub(inner);
                        w64(p40, inner);
                        let mut size = begin.wrapping_sub(1).wrapping_add(rest);
                        let mut want = r32(img(0x2f862e8));
                        w64(p40 + 8, size);
                        if size as u32 >= want {
                            put_pair(f.at(-0x1c0), inner, want as u64);
                            if call!(0x2820a0, f.at(-0x1c0), img(0x2f862e0), 1u32) as u32 == 0 {
                                let by = r32(img(0x2f862e8)) as i32 as i64 as u64;
                                w64(p40, r64(p40).wrapping_add(by));
                                w64(p40 + 8, r64(p40 + 8).wrapping_sub(by));
                                object = call!(0x14e9280, object, p40, 1u8);
                                if object != 0 { continue; }
                                return 0;
                            }
                            size = r64(p40 + 8);
                            inner = r64(p40);
                        }
                        want = r32(img(0x2f862f8));
                        let mut chosen = None;
                        if size as u32 >= want {
                            put_pair(f.at(-0x1b0), inner, want as u64);
                            if call!(0x2820a0, f.at(-0x1b0), img(0x2f862f0), 1u32) as u32 == 0 {
                                chosen = Some((r32(img(0x2f862f8)), 0u8));
                            } else {
                                size = r64(p40 + 8);
                                inner = r64(p40);
                            }
                        }
                        let (by, flag) = match chosen {
                            Some(it) => it,
                            None => {
                                want = r32(img(0x2f86308));
                                if (size as u32) < want { return 0; }
                                put_pair(m80, inner, want as u64);
                                if call!(0x2820a0, m80, img(0x2f86300), 1u32) as u32 != 0 { return 0; }
                                (r32(img(0x2f86308)), 1u8)
                            }
                        };
                        let by = by as i32 as i64 as u64;
                        w64(p40, r64(p40).wrapping_add(by));
                        w64(p40 + 8, r64(p40 + 8).wrapping_sub(by));
                        object = call!(0x14e97d0, object, p40, flag);
                        if object != 0 { continue; }
                        return 0;
                    }
                    length = r64(cursor + 8);
                }
            }
            text = r64(cursor);
        }

        // a hashed name
        let prefix = r32(img(0x2f862b8));
        let mut hashed = false;
        if length as u32 >= prefix {
            put_pair(p60, text, prefix as u64);
            hashed = call!(0x2820a0, p60, img(0x2f862b0), 1u32) as u32 == 0;
        }
        if hashed {
            call!(0x280b20, text_d, 0x20u32, cursor, 1u32);
            put_pair(p70, img(0x263ff08), 0);
            call!(0x2833a0, text_d, 0u32, 1u32, p70);
            let data = if r32(text_d + 4) >> 1 & 1 != 0 { r64(text_d + 8) } else { text_d + 8 };
            w64(m70, 0);
            let size = (r32(text_d) >> 2) as u64;
            put_pair(p50, data, size);
            let hash = call!(0x2d2f90, data, size, 0x1827_3645u32) as u32;
            call!(0x2d3c30, m70, p50, hash);
            object = call!(0x14eaa80, object, m70);
            let held = r64(m70);
            if held != 0 {
                callp!({ r64(r64(held) + 0x18) }, held);
                w64(m70, 0);
            }
            free_text(text_d);
            if object == 0 { return 0; }
            reset_text(text_d);
            continue;
        }

        object = match mode {
            0 => call!(0x14e8f50, object, cursor),
            1 => call!(0x14e8950, object, cursor),
            2 => call!(0x14e8a00, object, cursor),
            3 => call!(0x14e9360, object, cursor),
            _ => object,
        };
        if object != 0 { continue; }
        if report == 0 { return 0; }
        let logger = logger_of(scope_c);
        log_message(logger, 0x27d90b0, 0x19, text_c, p50, p70, p60, true);
        call!(0x2acbf0, logger, path);
        close_scope(scope_c);
        return 0;
    }
    if object == 0 || found == 0 { return object; }
    let owner = call!(0x14e9110, object);
    if owner != 0 {
        let own = r64(owner + 0x58);
        let name = if own != 0 { own + 0x18 } else { empty };
        let data = if r32(name + 4) >> 1 & 1 != 0 { r64(name + 8) } else { name + 8 };
        w64(found + 8, (r32(name) >> 2) as u64);
        w64(found, data);
    } else if report != 0 {
        let logger = logger_of(scope_c);
        log_message(logger, 0x27d90d0, 0x27, text_c, p50, p70, p60, true);
        call!(0x2acbf0, logger, path);
        close_scope(scope_c);
    }
    object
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
