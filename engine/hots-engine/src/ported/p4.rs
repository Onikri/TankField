use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port};

/// Forwards to the object at +0x50 when there is one, else to the generic path of the same object.
port!(0x1bcc9f0, forward_to_member_or_self(this: u64) -> u64 {
    let member = r64(this + 0x50);
    if member != 0 { call!(0x1bce3e0, member) } else { call!(0x1bcca10, this) }
});

/// Value behind the holder at +0x10 of a functor, 0 without one.
unsafe fn bound_value(functor: u64) -> u64 {
    let holder = r64(functor + 0x10);
    if holder != 0 { r64(holder) } else { 0 }
}

/// Delegate thunk: calls 1aa0960 with the bound value, the functor and the two arguments.
port!(0x1bf0320, thunk_1aa0960(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa0960, bound_value(functor), functor, a, b)
});
/// Delegate thunk for 1aa09e0.
port!(0x1bf0480, thunk_1aa09e0_1(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa09e0, bound_value(functor), functor, a, b)
});
port!(0x1bf0550, thunk_1aa09e0_2(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa09e0, bound_value(functor), functor, a, b)
});
port!(0x1bf05b0, thunk_1aa09e0_3(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa09e0, bound_value(functor), functor, a, b)
});
port!(0x1bf05e0, thunk_1aa09e0_4(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa09e0, bound_value(functor), functor, a, b)
});
port!(0x1bf0650, thunk_1aa09e0_5(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa09e0, bound_value(functor), functor, a, b)
});
port!(0x1bf06e0, thunk_1aa09e0_6(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa09e0, bound_value(functor), functor, a, b)
});
/// Delegate thunk for 1aa8ac0.
port!(0x1bf1ad0, thunk_1aa8ac0_1(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa8ac0, bound_value(functor), functor, a, b)
});
port!(0x1bf1b00, thunk_1aa8ac0_2(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa8ac0, bound_value(functor), functor, a, b)
});
port!(0x1bf1b30, thunk_1aa8ac0_3(functor: u64, a: u64, b: u64) -> u64 {
    call!(0x1aa8ac0, bound_value(functor), functor, a, b)
});

/// 3100f0: cubic Hermite step of `value` between two edges (0 below the first, 1 from the second on).
unsafe fn smoothstep(value: f32, low: f32, high: f32) -> f32 {
    if !(value >= low) { return 0.0; }
    if value >= high { return rd::<f32>(img(0x263ffc8)); }
    let t = (value - low) / (high - low);
    (rd::<f32>(img(0x26400f4)) - (t + t)) * (t * t)
}
/// Smoothed position of the middle of a (from, value, to) triple within its range.
port!(0x1c11120, range_smoothstep(range: u64) -> f32 {
    let from = rd::<f32>(range);
    let span = rd::<f32>(range + 8) - from;
    let one = rd::<f32>(img(0x263ffc8));
    // ucomiss against 0: equal or unordered takes the zero path.
    if span != 0.0 && !span.is_nan() {
        smoothstep((rd::<f32>(range + 4) - from) / span, 0.0, one)
    } else {
        smoothstep(0.0, 0.0, one)
    }
});

/// Sets the object's flag bit 0x20 to the opposite of "the source has a value at +0x40"; on a change tells 1ab14a0.
port!(0x1c7aae0, sync_enabled_flag(object: u64, source: u64) -> u64 {
    let has = r32(source + 0x40) != 0;
    let flags = r8(object + 9);
    let wanted = (!has) as u8;
    if (flags >> 5) & 1 == wanted { return wanted as u64; }
    w8(object + 9, if has { flags & 0xdf } else { flags | 0x20 });
    call!(0x1ab14a0, object)
});

port!(0x1cfd790, counter_next() -> u32 {
    r32(img(0x2f9a850)).wrapping_add(1)
});

port!(0x1cfdd20, set_flag_3b76c38() {
    w8(img(0x3b76c38), 1);
});

/// Object of a handle of the table at 0x4020990 (low 16 bits: slot from 1 on, high: generation), 0 when stale.
unsafe fn resolve_generation_handle(handle: u32) -> u64 {
    let slot = handle as u16;
    if slot < 2 { return 0; }
    let entry = img(0x4020990) + slot as u64 * 16;
    if (handle >> 16) as u16 != r16(entry) { return 0; }
    r64(entry + 8)
}
/// Joins two handles: the only live one, or what the first's virtual method +0x38 answers for the second.
port!(0x1ff64c0, merge_handles(first: u32, second: u64) -> u64 {
    let a = resolve_generation_handle(first);
    let b = resolve_generation_handle(second as u32);
    if a == 0 {
        return if b == 0 { 0 } else { second as u32 as u64 };
    }
    if b == 0 { return first as u64; }
    let method = r64(r64(a) + 0x38);
    callp!(method, a, second)
});

/// Reads the value at 0x412099c and clears it.
port!(0x1ff65e0, take_412099c() -> u32 {
    let value = r32(img(0x412099c));
    w32(img(0x412099c), 0);
    value
});

// 6ca6b0 -> 7777e0 are only ever jumped to: their body stands here.
/// Takes the node of the id at `key` out of the intrusive hash table at 0x2f38ba8 and frees it.
port!(0x2058120, remove_from_table_2f38ba8(key: u64) -> u64 {
    let id = r32(key);
    let inverted = !id;
    let table = |k: u32, byte: u32| r32(img(0x2648210) + k as u64 * 0x400 + (byte & 0xff) as u64 * 4);
    let hash = !(table(1, inverted >> 16) ^ table(2, inverted >> 8) ^ table(0, inverted >> 24) ^ table(3, inverted));
    let count = r32(img(0x2f38ba8));
    if count == 0 { return id as u64; }
    let mask = count.wrapping_sub(1);
    let buckets = r64(img(0x2f38bb8));
    let head = r64(buckets + (hash & mask) as u64 * 8);
    if head == 0 { return id as u64; }
    let first = r64(head) & !1;
    if first == 0 { return id as u64; }
    let link_offset = r64(img(0x2f38c28));
    let mut link = first;
    let node = loop {
        let node = link.wrapping_sub(link_offset);
        if r32(node) == hash && r32(node + 4) == id { break node; }
        if link != u64::MAX {
            if r8(link) & 1 != 0 { return id as u64; }
            link = r64(link);
        } else {
            link = first;
        }
        if link == 0 { return id as u64; }
    };
    let slot = buckets + (mask & r32(node)) as u64 * 8;
    let bucket = r64(slot);
    if bucket != 0 {
        let start = r64(bucket) & !1;
        let mut at = start;
        let mut previous = 0u64;
        while at != 0 {
            if node == at.wrapping_sub(link_offset) {
                if previous != 0 {
                    if r8(at) & 1 != 0 { w64(slot, previous); }
                    w64(previous, r64(at));
                    w64(at, 0);
                } else if r8(start) & 1 != 0 {
                    w64(slot, 0);
                    w64(start, 0);
                } else {
                    w64(bucket, r64(start) | 1);
                    w64(start, 0);
                }
                w32(img(0x2f38bc0), r32(img(0x2f38bc0)).wrapping_sub(1));
                break;
            }
            if at != u64::MAX {
                if r8(at) & 1 != 0 { break; }
                previous = at;
                at = r64(at);
            } else {
                at = start;
            }
        }
    }
    call!(0x1a21c20, node, 0x18u64)
});

port!(0x2060cb0, abs_i32(value: i32) -> i32 {
    value.wrapping_abs()
});

/// Integer to 20.12 fixed point, saturating.
port!(0x2062860, int_to_fixed_saturating(value: i32) -> i32 {
    if value <= 0xfff7_ffff_u32 as i32 { return i32::MIN; }
    if value >= 0x80000 { return i32::MAX; }
    value << 12
});

port!(0x2063ae0, max_i32(a: i32, b: i32) -> i32 {
    if a < b { b } else { a }
});

port!(0x2063af0, max_i32_b(a: i32, b: i32) -> i32 {
    if a >= b { a } else { b }
});

port!(0x2064050, min_i32(a: i32, b: i32) -> i32 {
    if b < a { b } else { a }
});

/// Remainder, 0 for divisors of magnitude up to 1.
port!(0x2064060, remainder_checked(value: i32, divisor: i32) -> i32 {
    if divisor.wrapping_abs() <= 1 { 0 } else { value % divisor }
});

/// Remainder, 0 for a zero divisor.
port!(0x2064080, remainder_or_zero(value: i32, divisor: i32) -> i32 {
    if divisor == 0 { 0 } else { value.wrapping_rem(divisor) }
});

// 206be00 is only jumped to from here: its body stands here.
/// Fetches the external string `id` (given by 1ff6c20) into `target`, or appends it to the script result.
port!(0x2068ca0, get_external_string_5e0(id: u32) -> u32 {
    let target = r64(r64(img(0x3388b18)) + 0x5e0);
    let f = Frame::exact(0x158);
    let held = f.at(0x18);
    w64(held, 0);
    let found = call!(0x1ff6c20, id, held);
    let result;
    if found == 0 {
        // bad argument: build the error message and raise it
        let message = f.at(-0x128);
        let expected = f.at(-0xd0);
        let name = f.at(-0x78);
        let text = f.at(-0x138);
        call!(0x280b70, message, 0x50u64, 1u32);
        call!(0x280b70, expected, 0x50u64, 1u32);
        call!(0x280b70, name, 0x50u64, 1u32);
        call!(0x281560, expected, id);
        w64(text, img(0x29b5a68)); // "sGetExternalString"
        w64(text + 8, 0x12);
        call!(0x282620, message, text);
        w64(text, img(0x29b5a40)); // "str"
        w64(text + 8, 3);
        call!(0x282620, name, text);
        call!(0xa90660, message);
        call!(0xacaf10, message);
        result = 1;
    } else {
        let state = call!(0xacd9d0);
        let empty = img(0x2f2f7d0);
        let output = state + 0x10;
        let text = f.at(-0x138);
        // (data, length) of the string object held by 1ff6c20's answer
        let string_view = |object: u64| {
            let s = if object != 0 { object + 0x18 } else { empty };
            let data = if (r32(s + 4) >> 1) & 1 != 0 { r64(s + 8) } else { s + 8 };
            (data, (r32(s) >> 2) as u64)
        };
        let mut done = false;
        if target != 0 {
            let (data, length) = string_view(r64(held));
            w64(text, data);
            w64(text + 8, length);
            done = call!(u8; 0x2e4790, target, text, output) != 0;
        }
        if !done {
            let (data, length) = string_view(r64(held));
            w64(text, data);
            w64(text + 8, length);
            call!(0x282620, output, text);
        }
        result = r32(state + 8);
    }
    let object = r64(held);
    if object != 0 {
        let release = r64(r64(object) + 0x18);
        callp!(release, object);
    }
    result
});

/// 20.12 fixed point to integer, truncating towards zero.
port!(0x206b2b0, fixed_to_int(value: i32) -> i32 {
    value.wrapping_add((value >> 31) & 0xfff) >> 12
});


// 9f3e00 is only ever jumped to: its body stands here.
/// Walks the list at 0x2f6fbd8 until 9f3c60 takes `id`.
port!(0x208eae0, offer_to_list_2f6fbd8(id: u32) {
    let _f = Frame::exact(0x28);
    let mut node = r64(img(0x2f6fbd8));
    if node & 3 != 0 {
        if node & 1 != 0 { return; }
        node = call!(0x9f4cb0, node & !3);
    }
    while node != 0 {
        if call!(u8; 0x9f3c60, node, id) != 0 { break; }
        node = r64(node + 8);
        if node & 3 != 0 {
            if node & 1 != 0 { break; }
            node = call!(0x9f4cb0, node & !3);
        }
    }
});

port!(0x2096af0, tail_9f3e70_checked(id: u32) -> u64 {
    call!(0x9f3e70, id, 1u8)
});

/// Object behind a 16-bit handle of the table at [0x4020980] if its type byte is `kind`, else 0.
unsafe fn typed_object(handle: u16, kind: u8) -> u64 {
    let entry = r64(img(0x4020980)).wrapping_add(handle as u64 * 16);
    if r8(entry + 6) != kind { return 0; }
    r64(entry + 8)
}
/// Field +0xa8 of the index-th (from 1) element of a type 6 object, 0 when absent.
port!(0x209a3f0, element_field_a8(handle: u16, index: u32) -> u32 {
    let list = typed_object(handle, 6);
    if list == 0 { return 0; }
    let k = index.wrapping_sub(1);
    if k >= r32(list + 0x10) { return 0; }
    let element = r64(r64(list + 0x20) + k as u64 * 8);
    if element == 0 { return 0; }
    r32(element + 0xa8)
});

/// Field +0x20 of a type 10 object whose flags 0x20 and 0x40 at +0x40 are both set, else 0.
port!(0x20ae600, flagged_object_value(handle: u16) -> u32 {
    let object = typed_object(handle, 0xa);
    if object == 0 { return 0; }
    let flags = r8(object + 0x40);
    if (flags >> 5) & 1 == 0 || (flags >> 6) & 1 == 0 { return 0; }
    r32(object + 0x20)
});

/// Sets bit `bit` (0..=15) of the word at +0x10 of a type 11 object.
port!(0x20c5f90, set_object_bit(handle: u16, bit: u32) {
    let object = typed_object(handle, 0xb);
    if object == 0 || bit > 0xf { return; }
    w32(object + 0x10, r32(object + 0x10) | (1u32 << bit));
});

/// Passes a type 15 object on to ac6710.
port!(0x20d5380, with_type15_object(handle: u16, a: u64, b: u64) {
    let object = typed_object(handle, 0xf);
    if object != 0 { call!(0xac6710, object, a, b); }
});

// 6cb770 is only ever jumped to: its body stands here.
/// Looks `id` up and hands it the two integers scaled to floats.
port!(0x20dad50, set_scaled_pair(id: u32, x: i32, y: i32) -> u64 {
    let _f = Frame::exact(0x28);
    let owner = r64(r64(img(0x338b2e8)) + 0x248) + 0xca70;
    let object = call!(0x806c90, owner, id);
    if object == 0 { return 0; }
    let scale = rd::<f32>(img(0x264262c));
    call!(0x8058b0, object, x as f32 * scale, y as f32 * scale)
});

port!(0x1ece1a0, tail_1ed0f60(value: u32) {
    call!(0x1ed0f60, value);
});

/// First node of a tagged intrusive list (head at `head`) whose u32 at `key_offset` equals `id`; low bits of a link:
/// 1 = end of the list, 2 = relative, resolved by `resolve`. Returns (found node, the word the scan stopped on).
unsafe fn find_in_tagged_list(head: u64, key_offset: u64, id: u32, resolve: u32) -> (u64, u64) {
    let resolve_link = |raw: u64| unsafe { enter(Target::Rva(resolve), [pass(raw & !3)]) };
    let mut node = r64(head);
    if node & 3 != 0 {
        if node & 1 != 0 { return (0, node); }
        node = resolve_link(node);
    }
    while node != 0 {
        if r32(node + key_offset) == id { return (node, node); }
        node = r64(node + 8);
        if node & 3 != 0 {
            if node & 1 != 0 { return (0, node); }
            node = resolve_link(node);
        }
    }
    (0, 0)
}

// a692a0 is only ever jumped to: its body stands here.
/// Finds the entry `id` (+0x88) of the list at 0x2f713d0 and hands it (or 0) to a69300.
port!(0x20b1f50, release_by_id_2f713d0(id: u32) {
    let found = {
        let _f = Frame::exact(0x28);
        find_in_tagged_list(img(0x2f713d0), 0x88, id, 0xa69620).0
    };
    call!((); 0xa69300, found);
});

// 9d3fe0 is only ever jumped to: its body stands here.
/// Finds the entry `id` (+0x10) of the list at 0x2f6fa40 and hands it to 9d4050.
port!(0x20b69c0, release_by_id_2f6fa40(id: u32) -> u64 {
    let (found, last) = {
        let _f = Frame::exact(0x28);
        find_in_tagged_list(img(0x2f6fa40), 0x10, id, 0x9d4200)
    };
    if found != 0 { call!(0x9d4050, found) } else { last }
});

/// Calls `visit` with every element of a container (virtual +0x10: count, +8: slot address of the k-th) and two arguments.
unsafe fn for_each_element(container: u64, visit: u32, a: u64, b: u64) -> u64 {
    let method = r64(r64(container) + 0x10);
    let mut result = callp!(method, container);
    let count = result as u32;
    let mut k = 0u32;
    while k < count {
        let at = r64(r64(container) + 8);
        let slot = callp!(at, container, k);
        result = enter(Target::Rva(visit), [pass(r64(slot)), pass(a), pass(b)]);
        k += 1;
    }
    result
}
port!(0x1cdd940, for_each_1cddfb0(container: u64, a: u64, b: u64) -> u64 {
    let _f = Frame::exact(0x28);
    for_each_element(container, 0x1cddfb0, a, b)
});
port!(0x1cddd60, for_each_1cde490(container: u64, a: u64, b: u64) -> u64 {
    let _f = Frame::exact(0x28);
    for_each_element(container, 0x1cde490, a, b)
});

/// Calls 1cde3d0 on every element that is there, then the container's virtual +0x50.
port!(0x1cddcf0, close_elements(container: u64) -> u64 {
    {
        let _f = Frame::exact(0x28);
        let count = r64(r64(container) + 0x10);
        if callp!(u32; count, container) != 0 {
            let mut k = 0u32;
            loop {
                let at = r64(r64(container) + 8);
                if r64(callp!(at, container, k)) != 0 {
                    let at = r64(r64(container) + 8);
                    let slot = callp!(at, container, k);
                    call!(0x1cde3d0, r64(slot));
                }
                k = k.wrapping_add(1);
                let count = r64(r64(container) + 0x10);
                if k >= callp!(u32; count, container) { break; }
            }
        }
    }
    let last = r64(r64(container) + 0x50);
    callp!(last, container)
});

/// Looks the request's key (+0x90) up in the registry of the owner and lets the found handler process it.
port!(0x1f58570, dispatch_to_handler(owner: u64, request: u64, log: u64) -> u64 {
    let _f = Frame::exact(0x28);
    let method = r64(r64(owner));
    if r64(callp!(method, owner) + 0x18) == 0 { return 0; }
    let method = r64(r64(owner));
    let registry = r64(callp!(method, owner) + 0x18);
    let handler = call!(0x1f1c080, registry, request + 0x90);
    if handler == 0 { return 0; }
    if log != 0 { call!(0x1fe1f50, log, owner, request + 0x90); }
    let process = r64(r64(handler) + 0x28);
    callp!(process, handler, owner, request + 0x30, 0u64);
    call!(0x1f2ab00, request + 0x10, owner + 0x20);
    0x40084
});

/// Writes the position of entry `id` of the registry at +0x6f0 into `out`; without one (or id -1) the virtual +0x2a8 does.
port!(0x1adbee0, position_of_entry(this: u64, out: u64, id: u32) -> u64 {
    let _f = Frame::exact(0x28);
    if id == u32::MAX {
        let own = r64(r64(this) + 0x2a8);
        callp!(own, this, out);
        return out;
    }
    let entry = call!(0x1265d50, r64(this + 0x6f0), id);
    if entry == 0 {
        let own = r64(r64(this) + 0x2a8);
        callp!(own, this, out);
        return out;
    }
    call!(0x11c18e0, entry, id);
    let (x, y, z) = (r32(entry + 0x40), r32(entry + 0x44), r32(entry + 0x48));
    w32(out, x);
    w32(out + 4, y);
    w32(out + 8, z);
    out
});

/// Message handler: kind 4 merges the owner's data into the request, kind 0x33 goes to the registered handler.
port!(0x1f58470, handle_request(owner: u64, request: u64, log: u64) -> u64 {
    let _f = Frame::exact(0x28);
    let kind = r32(request);
    if kind == 4 {
        call!(0x1f2ab00, request + 0x10, owner + 0x20);
        return 0;
    }
    if kind != 0x33 { return 0; }
    let method = r64(r64(owner));
    if r64(callp!(method, owner) + 0x18) == 0 { return 0; }
    let method = r64(r64(owner));
    let registry = r64(callp!(method, owner) + 0x18);
    let handler = call!(0x1f1c080, registry, request + 0x90);
    if handler == 0 { return 0; }
    if log != 0 { call!(0x1fe1f50, log, owner, request + 0x90); }
    let process = r64(r64(handler) + 0x28);
    callp!(process, handler, owner, request + 0x30, 0u64);
    call!(0x1f2ab00, request + 0x10, owner + 0x20);
    0x40084
});

/// Empties the sink (virtual +0x40) and feeds it (virtual +0x30) every dword of the source list.
port!(0x1c905c0, copy_into_sink(sink: u64, source: u64) -> u64 {
    let f = Frame::exact(0x28);
    let clear = r64(r64(sink) + 0x40);
    callp!(clear, sink);
    let size = r64(r64(source) + 0x10);
    let mut result = callp!(size, source);
    let count = result as u32;
    let mut k = 0u32;
    while k < count {
        let size = r64(r64(source) + 0x10);
        let now = callp!(u32; size, source);
        let table = r64(source);
        let slot = if now > k {
            let at = r64(table + 8);
            callp!(at, source, k)
        } else {
            let first = r64(table);
            callp!(first, source)
        };
        w32(f.at(8), r32(slot));
        let push = r64(r64(sink) + 0x30);
        result = callp!(push, sink, f.at(8));
        k += 1;
    }
    result
});

/// The head shared by the typed field codecs: (codec, stream, object, has_offset, check). With a fixed offset (+0x20) the
/// field itself goes to `finish`.
unsafe fn codec_direct(codec: u64, object: u64, has_offset: bool) -> Option<u64> {
    let offset = r64(codec + 0x20);
    if has_offset && offset != u64::MAX { Some(object.wrapping_add(offset)) } else { None }
}
/// Virtual +0x10: whether the codec is a container.
unsafe fn codec_is_container(codec: u64) -> bool {
    let method = r64(r64(codec) + 0x10);
    callp!(u8; method, codec) != 0
}
/// Container: every element (virtual +8: count) goes through virtual +0x38; rax is that of the last call.
unsafe fn codec_elements(codec: u64, stream: u64, object: u64, has_offset: bool, check: u8) -> u64 {
    let method = r64(r64(codec) + 8);
    let mut result = callp!(method, codec, object);
    let count = result as u32;
    let mut k = 0u32;
    while k < count {
        let element = r64(r64(codec) + 0x38);
        result = callp!(element, codec, stream, object, k, k, has_offset as u8, check);
        k += 1;
    }
    result
}
/// Reads a scalar field into `local`: by the accessor at +0xd8 (virtual +8 writes through `out`) or else from the offset.
unsafe fn codec_fetch(codec: u64, object: u64, has_offset: bool, local: u64, out: u64, argument: u64, size: u64) {
    let at = codec + 0xd8;
    let tagged = r8(at) & 1 != 0;
    let accessor = if tagged { r64(at) & !1 } else { at };
    let offset = r64(codec + 0x20);
    let from = if accessor != 0 && !(has_offset && offset != u64::MAX) {
        w64(argument, object);
        let holder = if tagged { r64(at) & !1 } else { at };
        let get = r64(r64(holder) + 8);
        callp!(get, holder, out, argument);
        out
    } else if offset != u64::MAX {
        offset.wrapping_add(object)
    } else {
        return;
    };
    match size {
        4 => w32(local, r32(from)),
        8 => w64(local, r64(from)),
        _ => w128(local, r128(from)),
    }
}

port!(0x1f45330, codec_pair(codec: u64, stream: u64, object: u64, has_offset: u8, check: u8) -> u64 {
    let has = has_offset != 0;
    if let Some(field) = codec_direct(codec, object, has) { return call!(0x1f54b50, codec, stream, field, check); }
    let f = Frame::exact(0x68);
    if codec_is_container(codec) { return codec_elements(codec, stream, object, has, check); }
    let local = f.at(-0x28);
    w64(local, 0);
    w32(local + 8, 0);
    call!((); 0x1f502d0, codec, object, local, has_offset);
    call!(0x1f54b50, codec, stream, local, check)
});

/// The same for a string: the local is an empty small string that is freed afterwards when it went to the heap.
port!(0x1f455e0, codec_string(codec: u64, stream: u64, object: u64, has_offset: u8, check: u8) -> u64 {
    let has = has_offset != 0;
    if let Some(field) = codec_direct(codec, object, has) { return call!(0x146b650, codec, stream, field, check); }
    let f = Frame::exact(0x68);
    if codec_is_container(codec) { return codec_elements(codec, stream, object, has, check); }
    let local = f.at(-0x28);
    w32(local, 1);
    w32(local + 0xc, 0);
    w64(local + 4, 0x21);
    call!(0xdb6e40, codec, object, local, has_offset);
    call!(0x146b650, codec, stream, local, check);
    let flags = r32(local + 4);
    if flags & 2 == 0 || flags & 1 == 0 { return flags as u64; }
    call!(0x280220, r64(local + 8), 0u64)
});

port!(0x1f451d0, codec_dword(codec: u64, stream: u64, object: u64, has_offset: u8, check: u8) -> u64 {
    let has = has_offset != 0;
    if let Some(field) = codec_direct(codec, object, has) { return call!(0x1f54a80, codec, stream, field, check); }
    let f = Frame::exact(0x78);
    if codec_is_container(codec) { return codec_elements(codec, stream, object, has, check); }
    let local = f.at(0x20);
    w32(local, 0);
    codec_fetch(codec, object, has, local, f.at(-0x38), f.at(-0x30), 4);
    call!(0x1f54a80, codec, stream, local, check)
});

port!(0x1f57550, codec_qword(codec: u64, stream: u64, object: u64, has_offset: u8, check: u8) -> u64 {
    let has = has_offset != 0;
    if let Some(field) = codec_direct(codec, object, has) { return call!(0x1f59200, codec, stream, field, check); }
    let f = Frame::exact(0x78);
    if codec_is_container(codec) { return codec_elements(codec, stream, object, has, check); }
    let local = f.at(-0x38);
    w64(local, 0);
    codec_fetch(codec, object, has, local, f.at(-0x28), f.at(-0x30), 8);
    call!(0x1f59200, codec, stream, local, check)
});

port!(0x1f45460, codec_oword(codec: u64, stream: u64, object: u64, has_offset: u8, check: u8) -> u64 {
    let has = has_offset != 0;
    if let Some(field) = codec_direct(codec, object, has) { return call!(0x1f54c30, codec, stream, field, check); }
    let f = Frame::exact(0x88);
    if codec_is_container(codec) { return codec_elements(codec, stream, object, has, check); }
    let local = f.at(-0x40);
    w128(local, 0);
    codec_fetch(codec, object, has, local, f.at(-0x30), f.at(-0x48), 16);
    call!(0x1f54c30, codec, stream, local, check)
});

port!(0x1fc6490, codec_vector2(codec: u64, stream: u64, object: u64, has_offset: u8, check: u8) -> u64 {
    let has = has_offset != 0;
    if let Some(field) = codec_direct(codec, object, has) { return call!(0x1fc9b10, codec, stream, field, check); }
    let f = Frame::exact(0x78);
    if codec_is_container(codec) { return codec_elements(codec, stream, object, has, check); }
    let local = f.at(-0x38);
    w64(local, 0);
    codec_fetch(codec, object, has, local, f.at(-0x30), f.at(-0x28), 8);
    call!(0x1fc9b10, codec, stream, local, check)
});

/// Puts an object into a free slot of the handle table at 0x4020990 and writes its handle (generation, slot) to +8.
port!(0x1ff7280, register_handle(object: u64) -> u64 {
    let _f = Frame::exact(0x28);
    if object == 0 {
        w32(object + 8, object as u32);
        return 0;
    }
    let table = img(0x4020990);
    let mut slot = r32(img(0x4120990));
    if slot != 0 {
        // free list: the entry's second word names the next one
        let next = r16(table.wrapping_add((slot as i32 as i64 as u64).wrapping_mul(16)) + 2);
        w32(img(0x4120990), next as u32);
    } else {
        slot = r32(img(0x4120994));
        if slot as i32 >= 0x10000 {
            let size = r64(r64(object) + 0x28);
            let result = callp!(size, object);
            w32(img(0x41209a4), r32(img(0x41209a4)).wrapping_add(result as u32));
            w32(img(0x412099c), 0x2008_0081);
            w32(object + 8, 0);
            return result;
        }
        w32(img(0x4120994), slot.wrapping_add(1));
    }
    let entry = table.wrapping_add((slot as i32 as i64 as u64).wrapping_mul(16));
    w64(entry + 8, object);
    let kind = r64(r64(object) + 0x20);
    let kind = callp!(u8; kind, object);
    w8(entry + 6, kind);
    let generation = r16(entry).wrapping_add(1);
    w16(entry, generation);
    w32(object + 8, (generation as u32) << 16 | slot as u16 as u32);
    slot as u16 as u64
});

/// Takes every item `next` yields for (owner, query) into a list on the stack (room for +0x110 of them), then closes
/// each that is not closed yet (flag 2 at +0x11) and drops those flagged 1. Returns rax as the last callee left it.
unsafe fn collect_and_close(owner: u64, query: u64, next: u32) -> u64 {
    let f = Frame::exact(0x28);
    let capacity = r32(owner + 0x110);
    if capacity == 0 { return 0; }
    let size = (capacity.wrapping_mul(8) as u64 + 0xf) & !0xf;
    call!((); 0x1a21ef0);
    let list = f.lower(f.at(-0x28).wrapping_sub(size)) + 0x20;
    let mut item = enter(Target::Rva(next), [pass(owner), pass(query)]);
    if item == 0 { return 0; }
    let mut count = 0u32;
    while item != 0 {
        w64(list + count as u64 * 8, item);
        count = count.wrapping_add(1);
        item = enter(Target::Rva(next), [pass(owner), pass(query)]);
    }
    let mut result = 0u64;
    let mut k = 0u32;
    while k < count {
        let item = r64(list + k as u64 * 8);
        if r8(item + 0x11) & 2 == 0 {
            result = call!(0x1bd3bd0, item);
            if r8(item + 0x11) & 1 != 0 { result = call!(0x1c14160, owner, item); }
        }
        k += 1;
    }
    result
}
port!(0x1c13730, close_matching_a(owner: u64, query: u64) {
    collect_and_close(owner, query, 0x1c138f0);
});
port!(0x1c13810, close_matching_b(owner: u64, query: u64) -> u64 {
    collect_and_close(owner, query, 0x1c13ac0)
});

/// The child whose key (+0x20) equals `key`; else, when `deep`, what a child group (+0x60, +0x50 of them) finds.
port!(0x1f5e160, find_child(node: u64, key: u64, deep: u8) -> u64 {
    let _f = Frame::exact(0x28);
    let count = r64(r64(node) + 0x148);
    if callp!(u32; count, node) != 0 {
        let mut k = 0u32;
        loop {
            let get = r64(r64(node) + 0x158);
            let child = callp!(get, node, k);
            let wanted = ((r32(key + 4) as u64) << 32).wrapping_add(r32(key) as u64);
            let table = r64(node);
            let have = ((r32(child + 0x24) as u64) << 32).wrapping_add(r32(child + 0x20) as u64);
            if have == wanted {
                let get = r64(table + 0x158);
                return callp!(get, node, k);
            }
            k = k.wrapping_add(1);
            let count = r64(table + 0x148);
            if k >= callp!(u32; count, node) { break; }
        }
    }
    if deep != 0 {
        let mut k = 0u32;
        while k < r32(node + 0x50) {
            let group = r64(r64(node + 0x60) + k as u64 * 8);
            let find = r64(r64(group) + 0xa0);
            let found = callp!(find, group, key, 1u8);
            if found != 0 { return found; }
            k += 1;
        }
    }
    0
});

/// Writes a position into `out`: the related object's virtual +0x2a8, else (flag 2 at +0xc) the value decoded from
/// +0x3cc..+0x3d4, else the unit's own virtual +0x2a8.
port!(0x1c08810, position_into(unit: u64, out: u64) -> u64 {
    {
        let _f = Frame::exact(0x28);
        let link = r64(unit + 0x3a8);
        if link != 0 {
            let other = call!(0x1c071f0, link);
            if other != 0 {
                drop(_f);
                let method = r64(r64(other) + 0x2a8);
                return callp!(method, other, out);
            }
        }
    }
    if r8(unit + 0xc) & 2 != 0 {
        let a = r32(unit + 0x3cc);
        let b = !(r32(unit + 0x3d0).wrapping_sub(a));
        let z = !r32(unit + 0x3d4);
        let c = a.wrapping_sub(b);
        w32(out + 8, z);
        w32(out, ((b ^ c) & 0x5555_5555) ^ c);
        let y = ((b ^ c) & 0x5555_5555) ^ b;
        w32(out + 4, y);
        return y as u64;
    }
    let method = r64(r64(unit) + 0x2a8);
    callp!(method, unit, out)
});

/// Runs the object's handler (a27230 picks it from the class of 2031790 and the byte at +8) on (value, handled).
port!(0x2031890, run_handler(this: u64, value: u64, handled: u64) -> u64 {
    let flags = r32(this + 0xc);
    if (flags >> 3) & 1 != 0 && r64(this) == 0 {
        return call!(0xa93000, this, value, handled);
    }
    if (flags >> 6) & 1 != 0 {
        w8(handled, 0);
        return (((flags >> 3) & 0xffff_ff00) | 1) as u64;
    }
    let handler = {
        let _f = Frame::exact(0x28);
        let class = call!(0x2031790, this);
        if class == 0 { return 0; }
        call!(0xa27230, class, r8(this + 8))
    };
    if handler == 0 { return 0; }
    callp!(handler, this, value, handled)
});

/// Re-evaluates the object's range after a change: moves it inside its animation or turns it off.
port!(0x1fd3040, refresh_timed_state(this: u64) {
    let _f = Frame::exact(0x28);
    if r64(this + 0xd8) == 0 { return; }
    let now = h::cvttss2si32(r32(r64(this + 8) + 0x80)) as i32;
    let start = { let m = r64(r64(this) + 0x118); callp!(i32; m, this) };
    let parent = r64(this + 8);
    let active = { let m = r64(r64(parent) + 0x88); callp!(u8; m, parent) };
    let end = || unsafe { let m = r64(r64(this) + 0xe0); callp!(i32; m, this) };
    if active != 0 {
        if now < start || now > end() { call!(0x1fcf460, this, r32(this + 0xf8)); }
        if now < start || now >= end() { return; }
    } else {
        call!(0x1fcf460, this, 0u32);
        if now < start { return; }
        if now > end().wrapping_add(i32r(this + 0xf8)) { return; }
    }
    let target = r64(this + 0x18);
    if target == 0 { return; }
    if call!(u8; 0x1f5fc90, target) == 0 { return; }
    call!(0x1fd22e0, this, now.wrapping_sub(start) as u32);
});

/// Attaches (once) the fade controller of the unit's model at +0x7d8 and starts it with the constant at 0x27b1bb8.
unsafe fn start_fade_controller(unit: u64) {
    let model = r64(unit + 0x6f0);
    let model = if model != 0 { r64(model + 0x398) } else { 0 };
    let name = img(0x3b5b1a8);
    if r64(unit + 0x7d8) == 0 {
        let source = call!(0x1c18f30, model, name);
        if source == 0 { return; }
        let mut controller = call!(0x136f010, 0x58u64);
        if controller != 0 {
            w64(controller, 0);
            w32(controller + 0x10, 0);
            w64(controller + 8, img(0x2652648));
            w32(controller + 0x28, 0xffff_ffff);
            w64(controller + 0x30, 0);
            w32(controller + 0x38, 0);
            w32(controller + 0x3c, r32(img(0x27b1bb8)));
            w32(controller + 0x40, r32(img(0x27b1bb8)));
            w64(controller + 0x44, 0x3f80_0000);
            w64(controller + 0x4c, 0);
        }
        w64(unit + 0x7d8, controller);
        call!(0x1ace790, controller, source);
    }
    let play = r64(r64(model) + 0x40);
    callp!(play, model, name, r32(img(0x27b1bb8)), 1u8);
}

/// Acts once on a pending flag (bit 2 of +0x10).
port!(0x1b03a30, apply_pending_fade(unit: u64) {
    let _f = Frame::exact(0x28);
    let flags = r8(unit + 0x10);
    if flags & 2 == 0 { return; }
    w8(unit + 0x10, flags & 0xfd);
    start_fade_controller(unit);
});

/// The same unless bit 0x80 of +0xc is set.
port!(0x1ade410, apply_pending_fade_if_enabled(unit: u64) {
    let _f = Frame::exact(0x28);
    if (r8(unit + 0xc) as i8) < 0 { return; }
    let flags = r8(unit + 0x10);
    if flags & 2 == 0 { return; }
    w8(unit + 0x10, flags & 0xfd);
    start_fade_controller(unit);
});

/// Adds to the set at +0x50 every pointer of the list (inline part at +0x20, overflow at +0x48) that it does not hold yet.
port!(0x1be1400, merge_into_set(this: u64) {
    let _f = Frame::exact(0x28);
    let total = r32(this + 0x38).wrapping_add(r32(this + 0x18));
    let set = this + 0x50;
    let mut k = 0u32;
    while k < total {
        let inline = r32(this + 0x18);
        let slot = if k < inline { this + (k as u64 + 4) * 8 } else { r64(this + 0x48) + (k - inline) as u64 * 8 };
        let held_inline = r32(set + 8);
        let mut at = r32(set + 0x28).wrapping_sub(1).wrapping_add(held_inline);
        let value = r64(slot);
        let mut found = false;
        if at as i32 >= 0 {
            loop {
                let entry = if at < held_inline {
                    set + (at as u64 + 2) * 8
                } else {
                    r64(set + 0x38) + at.wrapping_sub(held_inline) as u64 * 8
                };
                if r64(entry) == value { found = at != u32::MAX; break; }
                at = at.wrapping_sub(1);
                if (at as i32) < 0 { break; }
            }
        }
        if !found { call!(0x1bde4d0, this, set, value); }
        k += 1;
    }
});

/// System_SComp::Decompress: raw blocks are copied, else the first byte picks the codec chain run by 1ee8470.
port!(0x1ee7d40, scomp_decompress(out: u64, out_size: u64, input: u64, input_size: u32) -> u64 {
    let f = Frame::exact(0x448);
    let expected = r32(out_size);
    if expected < input_size || input_size < 1 {
        let message = call!(0x1ecb4e0, f.at(-0x408), img(0x2990800), img(0x29907e0), expected, input_size, out_size);
        return call!(0x1ecb520, 0x57u32, message, 4u32) & !0xff;
    }
    if input_size == expected {
        let mut rax = expected as u64;
        if out != input { rax = call!(0x1a282e0, out, input, input_size as u64); }
        return rax & !0xff | 1;
    }
    let kind = r8(input) as u32;
    let chain = f.at(-0x418);
    w64(chain, 0);
    w64(chain + 8, 0);
    let (first, second) = match kind {
        0x02 => (0x1ee86c0, 0),
        0x08 => (0x1ee7fa0, 0),
        0x10 => (0x1ee7630, 0),
        0x12 => (0x1ee7f10, 0),
        0x20 => (0x1ee82a0, 0),
        0x22 => (0x1ee86c0, 0x1ee82a0),
        0x30 => (0x1ee7630, 0x1ee82a0),
        _ => return call!(0x1ecb520, kind, img(0x2990820), 4u32) & !0xff,
    };
    w64(chain, img(first));
    if second != 0 { w64(chain + 8, img(second)); }
    call!(0x1ee8470, f.at(0x20), out, out_size, input + 1, input_size - 1, chain)
});

/// Replaces the object's observer (+0xa8): the old one is told of the new, the two states go to 1aae760, the new one is
/// told of the old. A hook still holding the shared default is only called when its data (+0x10 on) is set.
unsafe fn swap_observer(this: u64, new: u64) {
    let f = Frame::exact(0x68);
    let mut old = r64(this + 0xa8);
    let hook = r64(old + 0x50);
    let skip = hook == img(0x1aa0760) && (hook == 0 || (r32(old + 0x58) == 0 && r32(old + 0x5c) == 0 && r32(old + 0x60) == 0));
    if !skip {
        callp!(hook, this, new);
        old = r64(this + 0xa8);
    }
    w64(this + 0xa8, new);
    let before = f.at(-0x48);
    let after = f.at(-0x28);
    w64(f.at(-0x40), 0);
    w128(before, r128(old + 0x20));
    w64(before + 0x10, r64(old + 0x30));
    w128(after, r128(new + 0x20));
    w64(after + 0x10, r64(new + 0x30));
    call!(0x1aae760, this, after, before);
    let current = r64(this + 0xa8);
    w64(f.at(-0x20), 0);
    let hook = r64(current + 0x38);
    let skip = hook == img(0x1aa0740) && (hook == 0 || (r32(current + 0x40) == 0 && r32(current + 0x44) == 0 && r32(current + 0x48) == 0));
    if !skip { callp!(hook, this, old); }
}
port!(0x1c42430, set_observer_a(this: u64, observer: u64) {
    swap_observer(this, observer);
});
port!(0x1c792b0, set_observer_b(this: u64, observer: u64) {
    swap_observer(this, observer);
});
port!(0x1cb9260, set_observer_c(this: u64, observer: u64) {
    swap_observer(this, observer);
});

/// Records (name, value) in the unit's list at +0x4d8 when the model's track of that name may be driven by it,
/// otherwise starts it at once through the model's virtual +0x40.
port!(0x1ad3790, request_model_track(unit: u64, name: u64, value: u32, unused: u64) -> u64 {
    let f = Frame::exact(0x78);
    if r64(name) == 0 { return 0; }
    let model = r64(unit + 0x6f0);
    let model = if model != 0 { r64(model + 0x398) } else { 0 };
    let play = || unsafe {
        let method = r64(r64(model) + 0x40);
        callp!(method, model, name, value, 1u8)
    };
    let direct = 'direct: {
        if r64(img(0x3b6ea90)) == 0 { break 'direct true; }
        let holder = f.at(0x10);
        call!(0x201b940, unit + 0x6f8, holder);
        let held = r64(holder);
        let filter = if held != 0 {
            held + 0x30
        } else {
            let once = r32(img(0x338abb0));
            if once & 1 == 0 {
                w64(img(0x338aba8), 0);
                w32(img(0x338abb0), once | 1);
                call!(0x1a21ec4, img(0x25d2650));
            }
            img(0x338aba8)
        };
        if call!(u8; 0x1c4a660, filter) == 0 || value != r32(img(0x27b1bb8)) { break 'direct true; }
        let track = call!(0x1c18f30, model, name);
        if track == 0 { break 'direct true; }
        if call!(u8; 0x1c4aff0, filter, model, track + 0x78) == 0 { break 'direct true; }
        false
    };
    if direct {
        drop(f);
        return play();
    }
    let track = call!(0x1c18f30, model, name);
    let mut key = r64(name);
    w64(f.at(-0x50), img(0x2652648));
    if key != 0 {
        let retain = r64(r64(key) + 0x10);
        callp!(retain, key);
        key = r64(name);
    }
    let mut length = r32(track + 0x10);
    w64(f.at(-0x58), key);
    w32(f.at(-0x48), length);
    let buffer = f.at(-0x40);
    if length != 0 {
        call!(0x1a282e0, buffer, track + 0x18, length as u64 * 2);
        length = r32(f.at(-0x48));
        key = r64(f.at(-0x58));
    }
    let list = unit + 0x4d8;
    w32(f.at(-0x30), value);
    let count = r32(list);
    let capacity = r32(list + 8);
    if count < capacity {
        let slot = (count as u64 * 3 << 4).wrapping_add(r64(list + 0x10));
        for k in 0..6 { w64(slot + k * 8, 0); }
    } else {
        let mut grow = count.wrapping_sub(capacity).wrapping_add(1);
        if r32(list + 0xc) >= grow { grow = r32(list + 0xc); }
        call!(0x1b00470, list, grow.wrapping_add(capacity), count, 1u32);
    }
    let count = r32(list);
    let entry = (count as u64 * 3 << 4).wrapping_add(r64(list + 0x10));
    w32(list, count.wrapping_add(1));
    w64(entry, key);
    if key != 0 {
        let retain = r64(r64(key) + 0x10);
        callp!(retain, key);
    }
    let mut rax = img(0x2652628);
    w64(entry + 8, rax);
    w32(entry + 0x10, length);
    if length != 0 {
        rax = call!(0x1a282e0, entry + 0x18, buffer, length as u64 * 2);
    }
    w64(entry + 8, img(0x2652648));
    w32(entry + 0x28, value);
    if key != 0 {
        let release = r64(r64(key) + 0x18);
        rax = callp!(release, key);
    }
    rax & !0xff
});

/// Per-frame follow-up of a unit's state: reports a pending creation, refreshes the model's flags and switches the
/// linked effect (+0x2f0) on or off when the condition flag (bit 3 of +0x10) changes.
port!(0x1b07b00, update_unit_links(unit: u64) {
    let _f = Frame::exact(0x28);
    if r8(unit + 0x710) == 0 {
        let flags = r8(unit + 0x7e4);
        if flags & 1 != 0 {
            w8(unit + 0x7e4, flags & 0xfe);
            let listener = r64(img(0x38059a0));
            let method = r64(r64(listener) + 0x20);
            callp!(method, listener, r64(unit + 0x6f0), 0u32);
        }
    }
    if call!(u32; 0x1add480, unit) == 2 {
        let on = call!(u32; 0x1a9bb60, unit) != 3 && call!(u8; 0x1a9ec70, unit) != 0;
        call!(0x1b02700, r64(unit + 0x6f0), 0x1000u64, on as u8);
    }
    let link = r64(unit + 0x2f0);
    if link == 0 { return; }
    let effect = r64(link + 0x58);
    if effect == 0 { return; }
    let wanted = if r8(img(0x339feb0)) != 0 { call!(u8; 0x657ee0) } else { 0x10 };
    let before = r8(unit + 0x10);
    let on = r64(link + 0x28) != 0 && (wanted == 0x10 || call!(u8; 0x1ab9e30, r64(unit + 0x20)) == wanted);
    if on {
        w8(unit + 0x10, r8(unit + 0x10) | 8);
    } else {
        w8(unit + 0x10, r8(unit + 0x10) & 0xf7);
    }
    let was = before & 8 != 0;
    if was == on { return; }
    call!(0x1b032a0, effect, img(0x3b5b460), on as u8);
});

/// Reads `*size` bytes at `offset` of the file (handle at +0) into `buffer`; reading past the end of the file is reported
/// as error 7, any other failure as error 5.
port!(0x1ecc6b0, file_read_at(file: u64, buffer: u64, offset: u64, size: u64) -> u8 {
    let f = Frame::exact(0x468);
    if r32(size) == 0 { return 1; }
    // OVERLAPPED
    let overlapped = f.at(-0x430);
    w32(overlapped + 0x10, offset as u32);
    w64(overlapped, 0);
    w64(overlapped + 8, 0);
    w64(overlapped + 0x18, 0);
    w32(overlapped + 0x14, ((offset as i64) >> 32) as u32);
    let transferred = f.at(0x20);
    let read_file = r64(img(0x262e700));
    let ok = callp!(u32; read_file, r64(file), buffer, r32(size), transferred, overlapped);
    let got = r32(transferred);
    w32(size, got);
    w32(img(0x3b821a8), r32(img(0x3b821a8)).wrapping_add(1));
    w64(img(0x3b821b0), r64(img(0x3b821b0)).wrapping_add(got as u64));
    if ok != 0 { return 1; }
    let get_last_error = r64(img(0x262e928));
    let text = f.at(-0x410);
    if callp!(u32; get_last_error) == 0x26 {
        let get_file_size = r64(img(0x262e458));
        let length = f.at(-0x438);
        if callp!(u32; get_file_size, r64(file), length) != 0 {
            let position = (r32(overlapped + 0x14) as u64) << 32 | r32(overlapped + 0x10) as u64;
            if position as i64 <= i64r(length) {
                let errors = call!(0x1ecb3c0);
                w32(errors + 8, 7);
                let message = call!(0x1ecb4e0, text, img(0x298f630), r64(file + 0x20));
                call!(0x1ecb520, 7u32, message, 1u32);
                return 1;
            }
        }
    }
    let code = callp!(u32; get_last_error);
    let errors = call!(0x1ecb3c0);
    w32(errors + 8, 5);
    let got = r32(transferred);
    let message = call!(0x1ecb4e0, text, img(0x298f650), code, r64(file + 0x20), size, got);
    call!(0x1ecb520, 5u32, message, 1u32);
    0
});

/// Assigns a list of counted pointers and what follows it (+0x28): elements of `source` go through virtual +0x30 too.
port!(0x1b0cbc0, assign_pointer_list(this: u64, source: u64) -> u64 {
    let f = Frame::exact(0x48);
    let clear = r64(r64(this) + 0x40);
    callp!(clear, this);
    let size = r64(r64(source) + 0x10);
    let count = callp!(u32; size, source);
    let mut k = 0u32;
    while k < count {
        let size = r64(r64(source) + 0x10);
        let now = callp!(u32; size, source);
        let table = r64(source);
        let item = if now > k {
            let at = r64(table + 8);
            callp!(at, source, k)
        } else {
            let first = r64(table);
            callp!(first, source)
        };
        let held = f.at(8);
        w64(held, 0);
        call!(0x634460, held, item);
        let push = r64(r64(this) + 0x30);
        callp!(push, this, held);
        let object = r64(held);
        if object != 0 {
            let release = r64(r64(object) + 0x18);
            callp!(release, object);
            w64(held, 0);
        }
        k += 1;
    }
    let mut left = r32(this + 0x10);
    let own = this + 0x18;
    let mut slot = own;
    let n = r32(source + 0x10);
    let theirs = source + 0x18;
    while left != 0 {
        let object = r64(slot);
        left -= 1;
        if object != 0 {
            let release = r64(r64(object) + 0x18);
            callp!(release, object);
            w64(slot, 0);
        }
        slot += 8;
    }
    w32(this + 0x10, 0);
    if n != 0 {
        if n > 1 {
            let grow = if n - 1 != 0 { n } else { 1 };
            call!((); 0x3eafc0, this + 0x10, grow, 0u32, n);
        } else {
            call!((); 0x3e63d0, this + 0x10, 0u32, n);
        }
        w32(this + 0x10, r32(this + 0x10).wrapping_add(n));
        let step = theirs.wrapping_sub(own);
        for k in 0..n as u64 {
            let to = own + k * 8;
            w64(to, 0);
            call!(0x634460, to, to.wrapping_add(step));
        }
    }
    call!(0x3a75a0, this + 0x28, source + 0x28);
    this
});

/// Collects everything 1c138f0 iterates over, then detaches (1c13b60) and frees (1bd3970) each.
port!(0x1c13e80, destroy_all_children(owner: u64) {
    let f = Frame::exact(0x88);
    call!(0x1c14040, owner);
    let capacity = r32(owner + 0x110);
    if capacity == 0 { return; }
    let buckets = r32(owner + 8);
    let it = f.at(-0x68);
    for k in [0x2cu64, 0x34, 0x3c, 0x44] { w64(it + k, 0); }
    w32(it + 0x4c, 0);
    w64(it, owner);
    w32(it + 8, u32::MAX);
    w128(it + 0x10, 0);
    w64(it + 0x20, 0);
    w32(it + 0x28, 0);
    let mut index = u32::MAX;
    loop {
        index = index.wrapping_add(1);
        w32(it + 8, index);
        if index >= buckets {
            w64(it, 0);
            w128(it + 0x10, 0);
            w32(it + 8, u32::MAX);
            w64(it + 0x20, 0);
            break;
        }
        let slot = owner + (index as u64 + 2) * 8;
        w64(it + 0x18, 0);
        w64(it + 0x10, slot);
        let head = r64(slot);
        let current = if head != 0 { r64(head) & !1 } else { 0 };
        w64(it + 0x20, current);
        if current != 0 { break; }
    }
    let mut item = call!(0x1c138f0, owner, it);
    let size = (capacity.wrapping_mul(8) as u64 + 0xf) & !0xf;
    call!((); 0x1a21ef0);
    let list = f.lower(f.at(-0x88).wrapping_sub(size)) + 0x20;
    if item != 0 {
        let mut count = 0u32;
        while item != 0 {
            w64(list + count as u64 * 8, item);
            count = count.wrapping_add(1);
            item = call!(0x1c138f0, owner, it);
        }
        for k in 0..count as u64 {
            let child = r64(list + k * 8);
            w64(f.at(8), child);
            call!((); 0x1c13b60, owner, child + 8, f.at(8));
            call!((); 0x1bd3970, child);
        }
    }
    call!(0xa21920, owner);
});

/// Virtual +0x118 and the counters at [+8]+0xa8/+0x328, then the flag at +0x12c.
unsafe fn node_is_visible(node: u64) -> bool {
    let check = r64(r64(node) + 0x118);
    if callp!(u8; check, node) != 0 {
        let data = r64(node + 8);
        if r32(data + 0xa8) == 0 || r32(data + 0x328) == 0 { return false; }
    }
    r32(node + 0x12c) != 0
}
/// Recomputes whether the node (and, below it, its children) is shown; on a change the virtual +0x1d0 is told.
port!(0x1f5b190, refresh_node_visibility(node: u64) {
    let _f = Frame::exact(0x28);
    let before = r32(node + 0x128) != 0 && node_is_visible(node);
    let parent = r64(node + 0x18);
    let now = if parent != 0 && r32(parent + 0x128) == 0 {
        w32(node + 0x128, 0);
        false
    } else {
        let name = r64(node + 0x120);
        let empty = img(0x2f2f7d0);
        let kind = if name != 0 { name + 0x18 } else { empty };
        let mut shown = (r32(kind) < 4) as u32;
        w32(node + 0x128, shown);
        let data = r64(node + 8);
        if data != 0 {
            let name = r64(node + 0x120);
            let text = if name != 0 { name + 0x18 } else { empty };
            if r32(text) & 0xffff_fffc != 0 {
                if r32(data + 0x2c0).wrapping_add(r32(data + 0x290)) != 0 {
                    shown = call!(u8; 0x1f5dca0, node) as u32;
                    w32(node + 0x128, shown);
                }
            } else {
                let parent = r64(node + 0x18);
                if parent != 0 {
                    shown = (r32(parent + 0x128) != 0) as u32;
                    w32(node + 0x128, shown);
                }
            }
        }
        shown != 0 && node_is_visible(node)
    };
    if now != before {
        let changed = r64(r64(node) + 0x1d0);
        callp!(changed, node);
    }
    let mut k = r32(node + 0x50).wrapping_sub(1) as i32 as i64;
    while k >= 0 {
        let child = r64(r64(node + 0x60).wrapping_add((k * 8) as u64));
        call!((); 0x1f5b190, child);
        k -= 1;
    }
});
/// Handles a named message of an actor: two special names first, then the generic handler and the model's effect update.
port!(0x1fc9420, handle_named_message(this: u64, name: u64, data: u64) {
    let f = Frame::exact(0xc8);
    if name == r64(img(0x3b8bfc8)) {
        let message = f.at(-0x68);
        w32(message + 0x40, 1);
        for k in 0..8u64 { w64(message + k * 8, 0); }
        let read = r64(r64(data));
        w64(message + 0x44, 0x21);
        w32(message + 0x4c, 0);
        w64(message + 0x50, 0);
        w32(message + 0x58, 0x27);
        callp!(read, data, message);
        let value = if r32(message + 0x58) == r32(img(0x2f37288)) { r32(message) } else { 0 };
        let apply = r64(r64(this) + 0x120);
        callp!(apply, this, value);
        let held = r64(message + 0x50);
        if held != 0 {
            let release = r64(r64(held) + 0x18);
            callp!(release, held);
            w64(message + 0x50, 0);
        }
        if r32(message + 0x44) & 3 == 3 { call!(0x280220, r64(message + 0x48), 0u64); }
    }
    if name == r64(img(0x3b8c430)) {
        let owner = r64(this + 0x18);
        if owner != 0 {
            let method = r64(r64(owner) + 0x1b8);
            callp!(method, owner, 1u8);
        }
    }
    call!((); 0x1f652a0, this, name, data);
    let owner = r64(this + 0x18);
    if owner == 0 { return; }
    let actor = r64(this + 8);
    let event = f.at(-0x98);
    w32(event, 0x3b);
    w32(event + 4, 0x10100);
    w16(event + 8, 0);
    w32(event + 0x10, 0);
    w32(event + 0x18, 0);
    w64(event + 0x20, 0);
    w32(event + 0x1c, 0x20);
    let send = r64(r64(actor) + 0x48);
    callp!(send, actor, event, 8u32, owner, 0u64);
    let buffer = r64(event + 0x20);
    if buffer == 0 { return; }
    if r32(event + 0x1c) as i32 >= 0 {
        call!(0x25f5e0, img(0x3014380), buffer, r32(event + 0x18).wrapping_mul(8));
    } else {
        call!(0x280220, buffer, 0u64);
    }
});

/// Takes a block from the free list at 0x2f72dd8, fills it with the clamped box of 1f1e2d0 and hands it to the object.
port!(0x20d10d0, create_bounds_entry() -> u32 {
    let f = Frame::exact(0x38);
    let object = call!(0xadcc50);
    let mut block = r64(img(0x2f72dd8));
    if block != 0 {
        w64(img(0x2f72de0), r64(img(0x2f72de0)).wrapping_sub(1));
        w64(img(0x2f72dd8), r64(block));
    } else {
        block = call!(0x2800f0, r64(img(0x2f72de8)), 1u64);
    }
    if block != 0 {
        w64(block + 8, 1);
        w64(block, img(0x26ac0c0));
        w64(block + 0x10, 0);
        w64(block + 0x18, 0);
    }
    let bounds = f.at(-0x18);
    w64(bounds, 0);
    w64(bounds + 8, 0);
    let source = call!(0x97ab80, 0x10u8);
    call!(0x1f1e2d0, bounds, source);
    w128(block + 0x10, r128(bounds));
    for k in 0..4u64 {
        let at = block + 0x10 + k * 4;
        let value = i32r(at).max(0xfff0_0000_u32 as i32).min(0x20_0000);
        i32w(at, value);
    }
    call!(0xac4640, object, block);
    r32(object + 0x128)
});

/// Refreshes slot `index` of the table (inline at +0x70, overflow at +0x1f0, 0xb8 each): its name, its resolved id at
/// +0x98 and the bits of +0xb0; answers whether it has something bound (+0xa0) when nothing changed.
port!(0x1c15da0, refresh_slot(table: u64, index: u32, replay: u8, loop_wanted: u8) -> u8 {
    let f = Frame::exact(0x858);
    let inline = r32(table + 0x68);
    let slot = if index < inline {
        (table + 0x70).wrapping_add(index as u64 * 0xb8)
    } else {
        (index.wrapping_sub(inline) as u64 * 0xb8).wrapping_add(r64(table + 0x1f0))
    };
    w32(slot + 0x60, 0);
    let used = r32(table + 0x38);
    w32(slot + 0x60, used);
    let limit = r32(table + 0x38);
    if used != 0 {
        call!(0x1a282e0, slot + 0x68, table + 0x40, used.min(limit) as u64 * 2);
    }
    let bound = |slot: u64| unsafe { (r64(slot + 0xa0) != 0) as u8 };
    let length = r32(slot + 0x10);
    if length == 0 {
        let mut id = r32(slot + 0x28);
        if id == u32::MAX {
            if r64(slot + 0x30) == 0 { return bound(slot); }
            id = call!(u32; 0x1c15fc0, table, slot + 0x30);
        }
        if r32(slot + 0x98) == id { return bound(slot); }
        w32(slot + 0x98, id);
        return 0;
    }
    let string = f.at(-0x838);
    w32(string + 8, length);
    w64(string, img(0x2652628));
    call!(0x1a282e0, string + 0x10, slot + 0x18, length as u64 * 2);
    w64(string, img(0x2652648));
    call!(0x115aa60, string, slot + 0x58);
    let owner = r64(table + 0x28);
    let query = f.at(-0x818);
    w32(query, 0);
    call!(0x1c42c30, owner, query, string, slot + 0x38);
    let kind = r32(slot + 0x38) & 0x202;
    let current = r32(slot + 0x98);
    if kind == 0x202 || replay != 0 {
        if call!(u8; 0x1c42b20, query, current) != 0 { return bound(slot); }
    } else {
        call!((); 0x1c43250, query, current);
    }
    let found = call!(0x1c43140, query);
    if found == 0 { return bound(slot); }
    let id = r32(found + 0x28);
    if id == u32::MAX || r32(slot + 0x98) == id { return bound(slot); }
    let kind = r32(slot + 0x38) & 6;
    let start = loop_wanted != 0 && r32(query) == 1 && kind == 2 && (r8(table + 0x260) >> 1) & 1 == 0;
    let flags = r32(slot + 0xb0);
    w32(slot + 0xb0, if start { flags | 0x20 } else { flags & !0x20 });
    w32(slot + 0x98, id);
    call!(0xa2ae40, slot + 0x78, found + 8);
    let flags = r32(slot + 0xb0);
    w32(slot + 0xb0, if (r32(found) >> 3) & 1 != 0 { flags | 1 } else { flags & !1 });
    0
});

/// Gives the message builder a position: the source object's own (virtual +0x2b0) at `at`.
unsafe fn take_position(source: u64, scratch: u64, at: u64) {
    let method = r64(r64(source) + 0x2b0);
    let p = callp!(method, source, scratch);
    for k in 0..3u64 { w32(at + k * 4, r32(p + k * 4)); }
}
/// The fixed-point position of `source` as floats.
unsafe fn scaled_position(source: u64, scratch: u64) -> [f32; 3] {
    let p = call!(0x63dc00, source, scratch);
    let scale = rd::<f32>(img(0x264262c));
    [i32r(p) as f32 * scale, i32r(p + 4) as f32 * scale, i32r(p + 8) as f32 * scale]
}

/// Builds the description of an effect (parent `template`, source object or else the place's position) and launches it.
port!(0x1c78a80, launch_effect_at(owner: u64, target: u64, source: u64, extra: u64, parent: u64, kind: u32, place: u64) -> u64 {
    let f = Frame::exact(0x478);
    let builder = f.at(-0x438);
    let template = call!(0x1aae030, owner, f.at(0x18));
    call!(0x1b326a0, builder, template);
    w64(f.at(-0x358), source);
    let vector = f.at(-0x458);
    w64(vector, 0);
    w32(vector + 8, 0);
    w64(f.at(-0x370), r64(parent));
    w32(f.at(-0x240), kind);
    let position = f.at(-0x14);
    if source != 0 {
        take_position(source, f.at(-0x448), position);
        w64(f.at(-0x398), position);
    } else if r8(place + 0x20) & 0x30 != 0 {
        let p = scaled_position(place, f.at(-0x448));
        for k in 0..3u64 { wr::<f32>(vector + k * 4, p[k as usize]); }
        w64(f.at(-0x3b8), vector);
        w64(f.at(-0x398), position);
        for k in 0..3u64 { wr::<f32>(position + k * 4, p[k as usize]); }
        call!(0x1b32d40, builder, 0xau8, 1u8);
    }
    call!(0x1b32d40, builder, 7u8, 1u8);
    let made = call!(0x1ab5930, target, f.at(-0x448), extra, builder);
    call!((); 0x1c337f0, r64(made), 0u32);
    call!(0x6b6930, builder)
});

/// The same from a description record: links it, then either schedules (1adddd0) or remembers (1c74230) the result.
port!(0x1c78560, launch_effect_from_record(owner: u64, source: u64, record: u64, place: u64) -> u64 {
    let f = Frame::exact(0x488);
    let builder = f.at(-0x448);
    let template = call!(0x1aae030, owner, f.at(0x10));
    call!(0x1b326a0, builder, template);
    let name = r64(r64(record));
    let flags = r64(record + 0x10);
    w64(f.at(-0x390), name);
    w64(f.at(-0x368), source);
    call!((); 0x1b32eb0, builder, flags);
    w32(f.at(-0x250), r32(record + 0xdc));
    if source != 0 {
        take_position(source, f.at(-0x458), f.at(-0x24));
        w64(f.at(-0x3a8), f.at(-0x24));
    } else if r8(place + 0x20) & 0x30 != 0 {
        let p = scaled_position(place, f.at(-0x458));
        let position = f.at(-0x30);
        w64(f.at(-0x3c8), position);
        for k in 0..3u64 { wr::<f32>(position + k * 4, p[k as usize]); }
        call!(0x1b32d40, builder, 0xau8, 1u8);
    }
    call!(0x1b32d40, builder, 7u8, 1u8);
    w64(f.at(-0x240), r64(record + 8));
    let actor = call!(0x1c71d60, owner, record);
    let made = f.at(-0x468);
    call!(0x1ab5930, actor, made, r64(record + 0x38), builder);
    if r32(made + 8) as i32 >= 2 {
        call!(0x1adddd0, r64(made), 0u32);
    } else if r32(record + 0x12c) == 2 {
        call!(0x1c74230, owner, r64(made));
    }
    call!(0x6b6930, builder)
});

/// 4x4 single-precision matrix product out = a * b (rows of b combined by the elements of a's rows).
port!(0x1f1ec10, matrix_multiply_4x4(out: u64, a: u64, b: u64) {
    let mut m = [[0f32; 4]; 4];
    let mut n = [[0f32; 4]; 4];
    for r in 0..4u64 {
        for c in 0..4u64 {
            m[r as usize][c as usize] = rd::<f32>(a + r * 16 + c * 4);
            n[r as usize][c as usize] = rd::<f32>(b + r * 16 + c * 4);
        }
    }
    for r in 0..4 {
        for c in 0..4 {
            // the original's order of the additions: second row of b first
            let value = ((m[r][1] * n[1][c] + m[r][0] * n[0][c]) + m[r][2] * n[2][c]) + m[r][3] * n[3][c];
            wr::<f32>(out + (r * 16 + c * 4) as u64, value);
        }
    }
});

/// The unit's pose into `out` (position, rotation quaternion): from the animation when it has one, else the virtual +0x2c8.
port!(0x1b10460, unit_pose(unit: u64, out: u64, handle: u64) -> u64 {
    let f = Frame::exact(0x78);
    let source = if r64(handle) & !0x1f != 0 { r64(r64(unit + 0x20) + 0x258) } else { 0 };
    if source == 0 {
        let method = r64(r64(unit) + 0x2c8);
        let pose = callp!(method, unit);
        let result = call!(0x1a282e0, out, pose, 0xcu64);
        w128(out + 0xc, r128(pose + 0xc));
        return result;
    }
    // {position, quaternion, ..} in fixed point
    let state = f.at(-0x40);
    w32(state + 0x18, 0x1000);
    w64(state + 0x10, 0);
    w128(state, 0);
    call!(0xa26270, state, source, handle);
    let has_override = call!(u8; 0x1aee240, unit, 0x3au32) != 0;
    let scale = rd::<f32>(img(0x264262c));
    let fixed = |at: u64| unsafe { i32r(at) as f32 * scale };
    let position = if has_override {
        call!(0x1adbee0, unit, f.at(-0x4c), 0x3au32)
    } else {
        let local = f.at(-0x58);
        wr::<f32>(local, fixed(state));
        wr::<f32>(local + 4, fixed(state + 4));
        wr::<f32>(local + 8, fixed(state + 8));
        local
    };
    let a = r32(position);
    let b = r32(position + 4);
    let c = r32(position + 8);
    let mixed = ((a ^ b) & 0x5555_5555) ^ b;
    let other = ((a ^ b) & 0x5555_5555) ^ a;
    let first = mixed.wrapping_add(other);
    w32(out + 8, !c);
    w32(out, first);
    w32(out + 4, (!mixed).wrapping_add(first));
    wr::<f32>(out + 0xc, fixed(state + 0xc));
    wr::<f32>(out + 0x10, fixed(state + 0x10));
    wr::<f32>(out + 0x14, fixed(state + 0x14));
    let w = i32r(state + 0x18) as f32;
    wr::<f32>(out + 0x18, w * scale);
    let ww = (w * w) * rd::<f32>(img(0x2649f94));
    let x = rd::<f32>(out + 0xc);
    let y = rd::<f32>(out + 0x10);
    let z = rd::<f32>(out + 0x14);
    let inverse = rd::<f32>(img(0x263ffc8)) / (((x * x + y * y) + z * z) + ww).sqrt();
    for k in 0..4u64 {
        let at = out + 0xc + k * 4;
        wr::<f32>(at, inverse * rd::<f32>(at));
    }
    other as u64
});

/// Splits the bone matrix of the unit's attachment into per-row scales (into `out`) and a normalized rotation (2eeb70).
port!(0x1b11760, attachment_scale(unit: u64, out: u64) -> u8 {
    let f = Frame::exact(0xb8);
    for k in 0..3u64 { w32(out + k * 4, r32(img(0x2f2f018) + k * 4)); }
    let id = call!(u32; 0x1adc1e0, unit);
    if id == u32::MAX { return 0; }
    let entry = call!(0x1ad5d90, unit, id);
    if entry == 0 { return 0; }
    let rotation = f.at(-0x98);
    w128(rotation, r128(img(0x2643320)));
    call!((); 0x11c18e0, entry);
    let mut m = [[0f32; 4]; 4];
    for r in 0..4u64 {
        for c in 0..4u64 { m[r as usize][c as usize] = rd::<f32>(entry + 0x10 + r * 16 + c * 4); }
    }
    w128(f.at(-0x58), r128(entry + 0x40));
    let square = |v: &[f32; 4]| (v[0] * v[0] + v[1] * v[1]) + v[2] * v[2];
    let sums = [square(&m[0]), square(&m[1]), square(&m[2])];
    for k in 0..3 { wr::<f32>(out + k as u64 * 4, sums[k].sqrt()); }
    let one = rd::<f32>(img(0x263ffc8));
    let matrix = f.at(-0x88);
    for r in 0..3 {
        let inverse = one / (m[r][3] * m[r][3] + sums[r]).sqrt();
        for c in 0..3 { wr::<f32>(matrix + (r * 3 + c) as u64 * 4, m[r][c] * inverse); }
    }
    call!(0x2eeb70, rotation, matrix);
    1
});

/// Gives the block of a finished message back: small ones to the shared free list, others to 280220.
unsafe fn release_message(message: u64) {
    let block = r64(message + 0x20);
    if block == 0 { return; }
    if r32(message + 0x1c) & 0x8000_0000 == 0 && r32(message + 0x18).wrapping_mul(8) <= 0x100 {
        let lock = &*(img(0x3014380) as *const core::sync::atomic::AtomicU32);
        use core::sync::atomic::Ordering::SeqCst;
        if lock.swap(1, SeqCst) == 1 {
            loop {
                while lock.load(SeqCst) != 0 {}
                if lock.swap(1, SeqCst) != 1 { break; }
            }
        }
        if r32(img(0x3014390)) < r32(img(0x3014394)) {
            w64(block, r64(img(0x3014388)));
            w32(img(0x3014390), r32(img(0x3014390)).wrapping_add(1));
            w64(img(0x3014388), block);
            lock.store(0, SeqCst);
            return;
        }
        lock.store(0, SeqCst);
    }
    call!(0x280220, block, 0u64);
}
/// Matches two child lists by key (+0x20): matched ones are updated from the other side, unmatched own ones are told to
/// the actor (message 0x4f), and missing ones are created, attached and updated.
port!(0x1f5b780, sync_children(node: u64, other: u64, a: u64, b: u64) -> u64 {
    let f = Frame::exact(0x78);
    let count = r64(r64(node) + 0x148);
    let mut result = callp!(count, node);
    let mut i = (result as u32).wrapping_sub(1) as i32;
    while i >= 0 {
        let get = r64(r64(node) + 0x150);
        let child = callp!(get, node, i as u32);
        let find = r64(r64(other) + 0xa0);
        let found = callp!(find, other, child + 0x20, 0u8);
        if found != 0 {
            let get = r64(r64(node) + 0x150);
            let child = callp!(get, node, i as u32);
            let update = r64(r64(child) + 0x90);
            callp!(update, child, found, a, b);
        } else {
            let actor = r64(node + 8);
            let message = f.at(-0x48);
            w32(message, 0x4f);
            w32(message + 4, 0x10101);
            w16(message + 8, 0);
            w32(message + 0x10, 0);
            w32(message + 0x18, 0);
            w64(message + 0x20, 0);
            w32(message + 0x1c, 0x20);
            w32(message + 0x28, i as u32);
            let send = r64(r64(actor) + 0x48);
            callp!(send, actor, message, 8u32, node, 0u64);
            release_message(message);
        }
        i -= 1;
    }
    let count = r64(r64(other) + 0x148);
    result = callp!(count, other);
    if result as u32 == 0 { return result; }
    let mut k = 0u32;
    loop {
        let get = r64(r64(other) + 0x158);
        let item = callp!(get, other, k);
        let find = r64(r64(node) + 0xa0);
        if callp!(find, node, item + 0x20, 0u8) == 0 {
            let get = r64(r64(other) + 0x158);
            let item = callp!(get, other, k);
            let class_of = r64(r64(item));
            let class = callp!(class_of, item);
            let factory = call!(0x1f1b140);
            let made = call!(0x1f1ac00, factory, class);
            call!((); 0x1f58ff0, made, r64(node + 8));
            let attach = r64(r64(made) + 0x58);
            callp!(attach, made, node);
            let get = r64(r64(other) + 0x158);
            let item = callp!(get, other, k);
            call!((); 0x1f59110, made, item + 0x20);
            let table = r64(made);
            let get = r64(r64(other) + 0x158);
            let item = callp!(get, other, k);
            let update = r64(table + 0x90);
            callp!(update, made, item, a, b);
            let added = r64(r64(node) + 0x1d8);
            callp!(added, node, made, b);
        }
        k = k.wrapping_add(1);
        let count = r64(r64(other) + 0x148);
        result = callp!(count, other);
        if k >= result as u32 { break; }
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
