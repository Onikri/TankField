use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port};

// Stack arguments as the machine code stores them: a store narrower than the slot leaves the rest of it as it was.
unsafe fn arg64(slot: u64, v: u64) -> u64 { w64(slot, v); v }
unsafe fn arg32(slot: u64, v: u32) -> u64 { w32(slot, v); r64(slot) }
unsafe fn arg16(slot: u64, v: u16) -> u64 { w16(slot, v); r64(slot) }
unsafe fn arg8(slot: u64, v: u8) -> u64 { w8(slot, v); r64(slot) }

/// The record at the 16-byte handle slot `index` when its kind byte is 0x16, else 0.
unsafe fn handle_of_kind_16(index: u16) -> u64 {
    let slot = ((index as u64) << 4).wrapping_add(r64(img(0x4020980)));
    if r8(slot + 6) != 0x16 { return 0; }
    r64(slot + 8)
}

/// Removes the listener `*id` from the event object behind the handle, when the id is a real one.
port!(0x20ca580, handle_event_remove(index: u16, id: u64) {
    let event = handle_of_kind_16(index);
    if event == 0 || r32(id).wrapping_sub(1) > 0xffff_fffd { return; }
    call!(0x20c6930, event, id);
});

/// Forwards to the event object behind the handle.
port!(0x20c7a70, handle_event_forward(index: u16) {
    let event = handle_of_kind_16(index);
    if event != 0 { call!(0xae3c50, event); }
});

/// Stores the flag byte at g36782f4 and announces the change.
port!(0x20b9010, set_flag_36782f4(on: u8) {
    if (r32(img(0x36782f4)) != 0) as u8 == on { return; }
    w32(img(0x36782f4), on as u32);
    let f = Frame::exact(0x48);
    w64(f.at(-0x28), img(0x2642220));
    w64(f.at(-0x20), 0);
    w32(f.at(-0x18), 0xffff_ffff);
    call!(0x2de740, img(0x34ef4d8), f.at(-0x28));
});

/// The current element of the cursor's array.
port!(0x1f23ef0, cursor_current(cursor: u64) -> u64 {
    call!(0x1f1c100, r64(r64(cursor + 8) + 0x18), r32(cursor + 0x10))
});

/// Hands the object to 0x1aae890 with the class object held in `global`, once that exists.
unsafe fn with_class(object: u64, global: u64) {
    let class = r64(img(global));
    if class != 0 { call!(0x1aae890, object, class); }
}
port!(0x1cb8270, with_class_3b75990(object: u64) { with_class(object, 0x3b75990) });
port!(0x1c742c0, with_class_3b73a30(object: u64) { with_class(object, 0x3b73a30) });
port!(0x1c3e540, with_class_3b6e730(object: u64) { with_class(object, 0x3b6e730) });

/// The entry of the table at +0x18 (48 bytes each) whose key at +0x28 is `key`: first at index `key`, then by search.
port!(0x1c42be0, find_by_key_48(table: u64, key: u32) -> u64 {
    let count = r32(table + 8);
    if key < count {
        let entry = r64(table + 0x18).wrapping_add(48 * key as u64);
        if r32(entry + 0x28) == key { return entry; }
    }
    if count == 0 { return 0; }
    let base = r64(table + 0x18);
    let mut k = 0u32;
    loop {
        let entry = base.wrapping_add(48 * k as u64);
        if r32(entry + 0x28) == key { return entry; }
        k += 1;
        if k >= count { return 0; }
    }
});

/// 2 while the object cannot tell yet, else what 0x1b10cc0 says.
port!(0x1c3b3e0, state_or_pending(object: u64) -> u64 {
    let owner = r64(r64(object + 0x20) + 0x258);
    if owner == 0 || r64(owner + 0x1d0) != 0 || r64(object + 0xa8) == img(0x3b6e7c0) || r32(object + 0xee8) != 0 { return 2; }
    call!(0x1b10cc0, object)
});

/// The member list at +0x3f8 handles the request.
port!(0x1a79ca0, forward_to_member_3f8(object: u64, argument: u64) -> u64 {
    call!(0x1b247e0, object + 0x3f8, argument)
});

/// Formats with the six arguments as they came (tail jump).
port!(0x1a3aea4, format_forward(options: u64, buffer: u64, size: u64, format: u64, locale: u64, arguments: u64) -> u64 {
    call!(0x1a350f8, options, buffer, size, format, locale, arguments)
});

/// Allocation of `count * size` bytes (both 32-bit, the product too).
port!(0x1a1a560, allocate_product(heap: u64, count: u32, size: u32) -> u64 {
    call!(0x1a58c9c, count.wrapping_mul(size) as u64)
});

/// Passes all eight arguments on to the member at +0x38, its part at +0x10.
port!(0xc8d090, forward_to_part(object: u64, a2: u64, a3: u32, a4: u64, a5: u64, a6: u64, a7: u64, a8: u64) -> u64 {
    call!(0xcaec00, r64(object + 0x38).wrapping_add(0x10), a2, a3, a4, a5, a6, a7, a8)
});

/// Takes the pending bit 4 of +0x21 and refreshes the owner when the kind at +0xc4 is the owner's.
port!(0xbad390, take_pending_refresh(object: u64) {
    let flags = r8(object + 0x21);
    if flags & 0x10 == 0 { return; }
    w8(object + 0x21, flags & 0xef);
    let kind = r8(object + 0xc4);
    if kind == r8(img(0x26ec970)) { return; }
    let owner = r64(object + 0x10);
    if kind == r8(owner + 0xf1) { call!(0xb884b0, owner); }
});

/// Runs `callee` on the slot of the ring at +0x140 that the byte `cursor` points at, when it is marked and filled.
/// The result is what rax holds on the way out (nothing defined when there is no ring).
unsafe fn with_ring_slot(object: u64, cursor: u64, callee: u32) -> u64 {
    let ring = r64(object + 0x140) & !3;
    if ring == 0 { return 0; }
    let at = r8(ring + cursor) as u64;
    if at as u8 >= r8(ring + 0x62) { return 0; }
    if r8((at >> 3) + ring + 0x40) as u32 & (1u32 << (at as u32 & 7)) == 0 { return at >> 3; }
    let item = r64(ring + at * 8 + 0x68);
    if item == 0 { return at; }
    crate::rt::enter(crate::rt::Target::Rva(callee), [crate::rt::pass(item), crate::rt::pass(0u64)])
}
port!(0x9b7330, ring_slot_61_call_b13090(object: u64) { with_ring_slot(object, 0x61, 0xb13090); });
port!(0x9b72e0, ring_slot_60_call_b13090(object: u64) { with_ring_slot(object, 0x60, 0xb13090); });
port!(0x9b7030, ring_slot_61_call_b12ef0(object: u64) -> u64 { with_ring_slot(object, 0x61, 0xb12ef0) });

port!(0x724e10, call_724e20_if_set(object: u64) {
    if object != 0 { call!(0x724e20, object); }
});

/// Tail call of 0x634b50 with both values the arguments point at.
port!(0x349b00, call_634b50_deref(left: u64, right: u64) -> u64 {
    call!(0x634b50, r64(left), r64(right))
});

/// Looks the handle up in the generation table 3b6d1b0 (256 slots of 16 bytes per page) and returns its object.
port!(0x1a9a3c0, object_of_handle_3b6d1b0(handle: u64) -> u64 {
    let id = r32(handle);
    let index = id >> 16;
    if id.wrapping_sub(1) > 0xffff_fffd || index >= r32(img(0x3b6d1b4)) { return 0; }
    let page = r64(img(0x3b6d1b0) + (index >> 8) as u64 * 8 + 8);
    let slot = page.wrapping_add((index as u8 as u64) << 4);
    if r32(slot) != id || slot == 0 { return 0; }
    r64(slot + 8)
});

/// Looks `key` up in the list of 3-digit codes at `list` (+8 count, +0x10 values): for a multiple of 50 any code with the
/// same hundreds counts; every other key goes to 0x115aad0.
port!(0x1a88830, has_code(list: u64, key: u16) -> u64 {
    let code = key as u32;
    let (hundreds, rest) = (code / 100, code % 100);
    if rest != 0 && code % 50 != 0 { return call!(0x115aad0, list, key); }
    let count = r32(list + 8);
    let mut k = 0u32;
    while k < count {
        let value = r16(list + 0x10 + 2 * k as u64) as u32;
        if value / 100 == hundreds && (rest == 0 || code % 50 == 0 || value != code) { return 1; }
        k += 1;
    }
    0
});

/// Passes the object found by name (+4 past the entry) or null to 0x1bd98f0.
port!(0x1bdf080, forward_named_entry(object: u64, a2: u64, a3: u64) -> u64 {
    let entry = call!(0x4b7730, img(0x2f941f0), a2, a3);
    call!(0x1bd98f0, if entry == 0 { 0 } else { entry + 4 }, object)
});

/// Appends `value` to the 32-bit array at +0x148 (count), +0x150 (capacity), +0x154, +0x158 (data) and announces it.
port!(0x84f780, push_value_and_notify(object: u64, value: u32) -> u64 {
    let count = r32(object + 0x148);
    let capacity = r32(object + 0x150);
    let mut next = count.wrapping_add(1);
    if count >= capacity {
        if next > capacity {
            let flags = r32(object + 0x154);
            let data = r64(object + 0x158);
            let mut grow = count.wrapping_sub(capacity).wrapping_add(1);
            if flags & 0x7fff_ffff >= grow { grow = flags & 0x7fff_ffff; }
            let total = grow.wrapping_add(capacity);
            let new = if (flags as i32) >= 0 {
                call!(0x24bce0, img(0x3014380), data, capacity.wrapping_mul(4), total.wrapping_mul(4))
            } else {
                call!(0x280320, data, (total as u64) << 2, 1u64)
            };
            w64(object + 0x158, new);
            w32(object + 0x150, r32(object + 0x150).wrapping_add(grow));
        }
        next = r32(object + 0x148).wrapping_add(1);
    }
    w32(object + 0x148, next);
    let data = r64(object + 0x158);
    w32(data.wrapping_add(next as u64 * 4).wrapping_sub(4), value);
    call!(0x1450a70, object, 1u8)
});

/// Drops the pending request at +0x68/+0x6c, if there is one.
port!(0xc038c0, cancel_request(object: u64) {
    if r32(object + 0x68) == 0 { return; }
    w32(object + 0x68, 0);
    w32(object + 0x18, r32(object + 0x18) & 0xffff_ff7f);
    let request = call!(0xb22270, object + 0x6c);
    if request != 0 { w32(request + 8, r32(request + 8).wrapping_sub(1)); }
    call!(0xb15650, object);
});

/// Variadic front of 0x1cfff30: the register arguments are spilled and the list from the second one handed over.
port!(0x1cfff00, format_variadic(format: u64, a2: u64, a3: u64, a4: u64) -> u64 {
    let f = Frame::exact(0x28);
    w64(f.at(8), format);
    w64(f.at(0x10), a2);
    w64(f.at(0x18), a3);
    w64(f.at(0x20), a4);
    call!(0x1cfff30, format, f.at(0x10))
});

/// Asks the object (first virtual) and hands what it returns on with the argument.
port!(0x1f20100, resolve_and_forward(object: u64, argument: u64) -> u64 {
    let what = callp!(r64(r64(object)), object);
    call!(0x1f1a9d0, what, argument)
});

/// Looks up the entry for the id at +0x40 of `item` and applies 0x1a9cf60 to it.
port!(0x1ab8800, apply_to_found_entry(object: u64, item: u64, a3: u64, a4: u64) {
    let entry = call!(0x1c4bfb0, object + 0x1f0, r64(item + 0x40) & !1u64, a3, a4);
    if entry != 0 { call!(0x1a9cf60, entry, item); }
});

/// Updates the object, then queues it with its owner unless it is flagged or 0x1caae60 takes it.
port!(0x1cab380, update_and_queue(object: u64, argument: u64) -> u64 {
    call!(0x1aa0fb0, object, argument);
    let holder = r64(object + 0x330) & !0x1f;
    if r8(holder + 0x200) & 1 != 0 { return holder; }
    if r32(object + 0x1d0).wrapping_add(r32(object + 0x1a8)) != 0 {
        let kind = call!(0x1cc1e90) as u16;
        let taken = call!(0x1caae60, object, kind);
        if taken as u8 != 0 { return taken; }
    }
    call!(0x1ac1d20, r64(object + 0x28), object)
});

port!(0x9b44b0, apply_to_member_210(object: u64, item: u64) {
    let member = r64(object + 0x210);
    if member == 0 { return; }
    let found = call!(0x1ab9e70, member);
    if found != 0 {
        call!(0x1a9cf60, found, item);
    } else {
        call!(0x1aba6d0, r64(object + 0x210), item);
    }
});

/// The member at +0xd0 takes the whole call (seven arguments).
port!(0x98eb40, forward_to_member_d0_a(object: u64, a2: u64, a3: u8, a4: u32, a5: u64, a6: u64, a7: u64) -> u64 {
    call!(0x9e9140, object + 0xd0, a2, a3, a4, a5, a6, a7)
});

/// The member at +0xd0 takes the whole call (five arguments).
port!(0x98d920, forward_to_member_d0_b(object: u64, a2: u64, a3: u8, a4: u32, a5: u64) -> u64 {
    call!(0x9e73a0, object + 0xd0, a2, a3, a4, a5)
});

/// Prepares the object, then lets its member at +0x10 do the work.
port!(0x1bce9f0, prepare_and_forward(object: u64, a2: u64, a3: u64) -> u64 {
    call!(0x1bcd890, object);
    call!(0x1bce7f0, r64(object + 0x10), a2, a3)
});

port!(0xa786f0, f_a786f0(rcx: u64, rdx: u64, r8: u32, r9: u64, stack_28: u64, stack_30: u64, stack_38: u64, stack_40: u64) -> u64 {
    let fr = Frame::exact(0x98);
    let mut v7: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u32 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u32 = 0;
    let mut v6: u32 = 0;
    let mut v8: u64 = 0;
    let mut v9: u32 = 0;
    let mut v10: u32 = 0;
    let mut v11: u32 = 0;
    let mut v12: u32 = 0;
    let mut v13: u32 = 0;
    let mut v14: u32 = 0;
    let mut v15: u32 = 0;
    let mut v16: u32 = 0;
    let mut v17: u32 = 0;
    let mut v18: u32 = 0;
    let mut v19: u32 = 0;
    let mut v20: u32 = 0;
    let mut v21: u32 = 0;
    let mut v22: u32 = 0;
    let mut v23: u32 = 0;
    let mut v24: u32 = 0;
    let mut v25: u32 = 0;
    let mut v26: u32 = 0;
    let mut v27: u64 = 0;
    let t1_ = r8; wr::<u32>(fr.at(0x18), t1_);
    v1 = call!(0xa838c0, rcx, r9, fr.at(0x28), fr.at(-0x4c), arg64(fr.at(-0x78), (fr.at(-0x54)) as u64));
    if ((((v1 as u8)) as i32) == 0i32) {
        return v1;
    }
    v2 = rd::<u32>(fr.at(0x40));
    v3 = rdx;
    v4 = r9;
    'l1: loop {
        'l2: {
            v1 = call!(0xa838c0, rcx, v3, fr.at(0x18), fr.at(-0x48), arg64(fr.at(-0x78), (fr.at(-0x54)) as u64));
            if ((((v1 as u8)) as i32) == 0i32) {
                break 'l1;
            }
            v5 = rd::<u32>(fr.at(-0x48));
            v6 = rd::<u32>(fr.at(-0x4c));
            if (v5 == v6) {
                break 'l1;
            }
            call!(0xa830e0, rcx, fr.at(0x18), fr.at(-0x54), v4);
            v7 = ((rd::<u32>(fr.at(0x18))) as u64);
            v8 = v7.wrapping_mul((4i32 as u64));
            v9 = (((((((rd::<u32>(fr.at(-0x54))).wrapping_sub((2i32 as u32))) as i32)).wrapping_shr(31)) as u32) & (rd::<u32>(fr.at(-0x54))).wrapping_add((1i32 as u32)));
            v10 = (rd::<u32>(rcx.wrapping_add((((v9 as u64)).wrapping_add(v8.wrapping_add((0x1004i32 as u64)))).wrapping_mul((4i32 as u64)))) & (0x7fffi32 as u32));
            v11 = (rd::<u32>(rcx.wrapping_add(((((((((((v9.wrapping_sub((2i32 as u32))) as i32)).wrapping_shr(31)) as u32)) as u64) & ((v9.wrapping_add((1i32 as u32))) as u64))).wrapping_add(v8.wrapping_add((0x1004i32 as u64)))).wrapping_mul((4i32 as u64)))) & (0x7fffi32 as u32));
            if (v10 == v6) {
                return call!(0xa78630, rcx, v7, rd::<u8>(fr.at(0x30)), rd::<u8>(fr.at(0x38)), arg32(fr.at(-0x78), (v2) as u32));
            }
            if (v11 == v6) {
                v7 = ((rd::<u16>((rcx.wrapping_add((((v9 as u64)).wrapping_add(v8)).wrapping_mul((4i32 as u64)))).wrapping_add((0x4012i32 as u64)))) as u64);
                return call!(0xa78630, rcx, v7, rd::<u8>(fr.at(0x30)), rd::<u8>(fr.at(0x38)), arg32(fr.at(-0x78), (v2) as u32));
            }
            v12 = rd::<u32>((rcx.wrapping_add(((v6 as u64)).wrapping_mul((4i32 as u64)))).wrapping_add((0x10i32 as u64)));
            v13 = rd::<u32>((rcx.wrapping_add(((v5 as u64)).wrapping_mul((4i32 as u64)))).wrapping_add((0x10i32 as u64)));
            let t3_ = v13; wr::<u32>((fr.at(-0x48)).wrapping_add(0x4), t3_);
            v14 = (v13.wrapping_shr(12) & (0xfffi32 as u32));
            let t5_ = v14; wr::<u32>((fr.at(-0x48)).wrapping_add(0xc), t5_);
            v3 = rcx.wrapping_add((((v10 as u64)).wrapping_add((4i32 as u64))).wrapping_mul((4i32 as u64)));
            v15 = rd::<u32>(v3);
            v16 = (v12.wrapping_shr(12) & (0xfffi32 as u32));
            let t7_ = v12; wr::<u32>((fr.at(-0x48)).wrapping_add(0x8), t7_);
            let t9_ = (v13 & (0xfffi32 as u32)); wr::<u32>(fr.at(-0x50), t9_);
            let t11_ = v14.wrapping_sub(v16); wr::<u32>(fr.at(-0x58), t11_);
            v17 = ((v13 & (0xfffi32 as u32))).wrapping_sub((v12 & (0xfffi32 as u32)));
            if ((((v15.wrapping_shr(12) & (0xfffi32 as u32))).wrapping_sub(v16)).wrapping_mul(v17) != (((v15 & (0xfffi32 as u32))).wrapping_sub((v12 & (0xfffi32 as u32)))).wrapping_mul(rd::<u32>(fr.at(-0x58)))) {
                v3 = rcx.wrapping_add((((v11 as u64)).wrapping_add((4i32 as u64))).wrapping_mul((4i32 as u64)));
                v18 = rd::<u32>(v3);
                if ((((v18.wrapping_shr(12) & (0xfffi32 as u32))).wrapping_sub(v16)).wrapping_mul(v17) != (((v18 & (0xfffi32 as u32))).wrapping_sub((v12 & (0xfffi32 as u32)))).wrapping_mul(rd::<u32>(fr.at(-0x58)))) {
                    v19 = rd::<u32>((fr.at(-0x48)).wrapping_add(0x4));
                    v20 = v16.wrapping_sub(rd::<u32>((fr.at(-0x48)).wrapping_add(0xc)));
                    v21 = ((v12 & (0xfffi32 as u32))).wrapping_sub(rd::<u32>(fr.at(-0x50)));
                    let t13_ = rd::<u32>(fr.at(0x18)); wr::<u32>(fr.at(-0x58), t13_);
                    v22 = ((((rd::<u32>((fr.at(-0x48)).wrapping_add(0x8))).wrapping_shr(24) & (0xfi32 as u32))).wrapping_sub((v19.wrapping_shr(24) & (0xfi32 as u32)))).wrapping_add((1i32 as u32));
                    v23 = ((((((((v20.wrapping_sub(((((v20 as i32)).wrapping_shr(31)) as u32))) as i32)).wrapping_shr(1)) as u32)).wrapping_shl(12)).wrapping_add(v19) & (0xfff000i32 as u32));
                    v24 = (((((((v21.wrapping_sub(((((v21 as i32)).wrapping_shr(31)) as u32))) as i32)).wrapping_shr(1)) as u32)).wrapping_add(v19) & (0xfffi32 as u32));
                    let t15_ = ((((((((((v22.wrapping_sub(((((v22 as i32)).wrapping_shr(31)) as u32))) as i32)).wrapping_shr(1)) as u32)).wrapping_shl(24)).wrapping_add(v19) & (0xf000000i32 as u32)) | v23) | v24); wr::<u32>(fr.at(-0x50), t15_);
                    v1 = call!(0xa838c0, rcx, fr.at(-0x50), fr.at(-0x58), fr.at(-0x38), arg64(fr.at(-0x78), (fr.at(-0x34)) as u64));
                    if ((((v1 as u8)) as i32) == 0i32) {
                        break 'l1;
                    }
                    v25 = rd::<u32>(fr.at(-0x38));
                    v26 = rd::<u32>(fr.at(-0x58));
                    if (v25 != v5) {
                        v1 = call!(0xa786f0, rcx, rcx.wrapping_add((((v5 as u64)).wrapping_add((4i32 as u64))).wrapping_mul((4i32 as u64))), v7, rcx.wrapping_add((((v25 as u64)).wrapping_add((4i32 as u64))).wrapping_mul((4i32 as u64))), arg32(fr.at(-0x78), (v26) as u32), arg8(fr.at(-0x70), (rd::<u8>(fr.at(0x30))) as u8), arg8(fr.at(-0x68), (rd::<u8>(fr.at(0x38))) as u8), arg32(fr.at(-0x60), (v2) as u32));
                    }
                    if (v25 == v6) {
                        break 'l1;
                    }
                    let t17_ = v26; wr::<u32>(fr.at(0x18), t17_);
                    v3 = rcx.wrapping_add((((v25 as u64)).wrapping_add((4i32 as u64))).wrapping_mul((4i32 as u64)));
                } else {
                    v27 = ((rd::<u8>(fr.at(0x38))) as u64);
                    call!(0xa78630, rcx, rd::<u16>((rcx.wrapping_add((((v9 as u64)).wrapping_add(v8)).wrapping_mul((4i32 as u64)))).wrapping_add((0x4012i32 as u64))), rd::<u8>(fr.at(0x30)), v27, arg32(fr.at(-0x78), (v2) as u32));
                }
            } else {
                call!(0xa78630, rcx, v7, rd::<u8>(fr.at(0x30)), rd::<u8>(fr.at(0x38)), arg32(fr.at(-0x78), (v2) as u32));
            }
            v4 = rcx.wrapping_add((((v6 as u64)).wrapping_add((4i32 as u64))).wrapping_mul((4i32 as u64)));
            v1 = call!(0xa838c0, rcx, v4, fr.at(0x28), fr.at(-0x4c), arg64(fr.at(-0x78), (fr.at(-0x54)) as u64));
        }
        if !(((((v1 as u8)) as i32) != 0i32)) { break 'l1; }
    }
    return v1;
});

port!(0xa82930, f_a82930(rcx: u64, rdx: u64, r8: u64, r9: u8, stack_28: u64, stack_30: u64) {
    let fr = Frame::exact(0x4f8);
    let mut v3: u32 = 0;
    let mut v4: u32 = 0;
    let mut v16: u32 = 0;
    let mut v1: bool = false;
    let mut v2: u32 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u64 = 0;
    let mut v8: u32 = 0;
    let mut v9: u32 = 0;
    let mut v10: u8 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u64 = 0;
    let mut v14: u64 = 0;
    let mut v15: u32 = 0;
    v1 = (rd::<u32>(rdx.wrapping_add((8i32 as u64))) == (0i32 as u32));
    if v1 {
        return;
    }
    v2 = rd::<u32>(rdx.wrapping_add((0x30ci32 as u64)));
    if ((rd::<u32>(rdx.wrapping_add((0x30ci32 as u64))) == (0i32 as u32)) || (rd::<u32>(rdx.wrapping_add((0x318i32 as u64))) == (1i32 as u32))) {
        return;
    }
    let t15_ = { let t13_ = { let t11_ = { let t9_ = { let t7_ = { let t5_ = { let t3_ = { let t1_ = (0i32 as u64); let t2_ = fr.at(-0x480); wr::<u64>(t2_, t1_); t1_ }; let t4_ = fr.at(-0x488); wr::<u64>(t4_, t3_); t3_ }; let t6_ = fr.at(-0x490); wr::<u64>(t6_, t5_); t5_ }; let t8_ = fr.at(-0x498); wr::<u64>(t8_, t7_); t7_ }; let t10_ = fr.at(-0x4a0); wr::<u64>(t10_, t9_); t9_ }; let t12_ = fr.at(-0x4a8); wr::<u64>(t12_, t11_); t11_ }; let t14_ = fr.at(-0x4b0); wr::<u64>(t14_, t13_); t13_ }; wr::<u64>(fr.at(-0x4b8), t15_);
    let t31_ = { let t29_ = { let t27_ = { let t25_ = { let t23_ = { let t21_ = { let t19_ = { let t17_ = (0i32 as u64); let t18_ = fr.at(-0x440); wr::<u64>(t18_, t17_); t17_ }; let t20_ = fr.at(-0x448); wr::<u64>(t20_, t19_); t19_ }; let t22_ = fr.at(-0x450); wr::<u64>(t22_, t21_); t21_ }; let t24_ = fr.at(-0x458); wr::<u64>(t24_, t23_); t23_ }; let t26_ = fr.at(-0x460); wr::<u64>(t26_, t25_); t25_ }; let t28_ = fr.at(-0x468); wr::<u64>(t28_, t27_); t27_ }; let t30_ = fr.at(-0x470); wr::<u64>(t30_, t29_); t29_ }; wr::<u64>(fr.at(-0x478), t31_);
    let t47_ = { let t45_ = { let t43_ = { let t41_ = { let t39_ = { let t37_ = { let t35_ = { let t33_ = (0i32 as u64); let t34_ = fr.at(-0x400); wr::<u64>(t34_, t33_); t33_ }; let t36_ = fr.at(-0x408); wr::<u64>(t36_, t35_); t35_ }; let t38_ = fr.at(-0x410); wr::<u64>(t38_, t37_); t37_ }; let t40_ = fr.at(-0x418); wr::<u64>(t40_, t39_); t39_ }; let t42_ = fr.at(-0x420); wr::<u64>(t42_, t41_); t41_ }; let t44_ = fr.at(-0x428); wr::<u64>(t44_, t43_); t43_ }; let t46_ = fr.at(-0x430); wr::<u64>(t46_, t45_); t45_ }; wr::<u64>(fr.at(-0x438), t47_);
    let t63_ = { let t61_ = { let t59_ = { let t57_ = { let t55_ = { let t53_ = { let t51_ = { let t49_ = (0i32 as u64); let t50_ = fr.at(-0x3c0); wr::<u64>(t50_, t49_); t49_ }; let t52_ = fr.at(-0x3c8); wr::<u64>(t52_, t51_); t51_ }; let t54_ = fr.at(-0x3d0); wr::<u64>(t54_, t53_); t53_ }; let t56_ = fr.at(-0x3d8); wr::<u64>(t56_, t55_); t55_ }; let t58_ = fr.at(-0x3e0); wr::<u64>(t58_, t57_); t57_ }; let t60_ = fr.at(-0x3e8); wr::<u64>(t60_, t59_); t59_ }; let t62_ = fr.at(-0x3f0); wr::<u64>(t62_, t61_); t61_ }; wr::<u64>(fr.at(-0x3f8), t63_);
    let t79_ = { let t77_ = { let t75_ = { let t73_ = { let t71_ = { let t69_ = { let t67_ = { let t65_ = (0i32 as u64); let t66_ = fr.at(-0x380); wr::<u64>(t66_, t65_); t65_ }; let t68_ = fr.at(-0x388); wr::<u64>(t68_, t67_); t67_ }; let t70_ = fr.at(-0x390); wr::<u64>(t70_, t69_); t69_ }; let t72_ = fr.at(-0x398); wr::<u64>(t72_, t71_); t71_ }; let t74_ = fr.at(-0x3a0); wr::<u64>(t74_, t73_); t73_ }; let t76_ = fr.at(-0x3a8); wr::<u64>(t76_, t75_); t75_ }; let t78_ = fr.at(-0x3b0); wr::<u64>(t78_, t77_); t77_ }; wr::<u64>(fr.at(-0x3b8), t79_);
    let t95_ = { let t93_ = { let t91_ = { let t89_ = { let t87_ = { let t85_ = { let t83_ = { let t81_ = (0i32 as u64); let t82_ = fr.at(-0x340); wr::<u64>(t82_, t81_); t81_ }; let t84_ = fr.at(-0x348); wr::<u64>(t84_, t83_); t83_ }; let t86_ = fr.at(-0x350); wr::<u64>(t86_, t85_); t85_ }; let t88_ = fr.at(-0x358); wr::<u64>(t88_, t87_); t87_ }; let t90_ = fr.at(-0x360); wr::<u64>(t90_, t89_); t89_ }; let t92_ = fr.at(-0x368); wr::<u64>(t92_, t91_); t91_ }; let t94_ = fr.at(-0x370); wr::<u64>(t94_, t93_); t93_ }; wr::<u64>(fr.at(-0x378), t95_);
    let t97_ = (0i32 as u32); wr::<u32>(fr.at(0x10), t97_);
    if !v1 {
        v3 = (0i32 as u32);
        'l1: loop {
            'l2: {
                v4 = v3;
                v5 = rdx.wrapping_add(((v4 as u64)).wrapping_mul((8i32 as u64)));
                v6 = ((v4 as u64)).wrapping_mul((4i32 as u64));
                v7 = (fr.at(-0x4b8)).wrapping_add(v6);
                v8 = ((((((((rd::<u32>(v5.wrapping_add((0xci32 as u64)))).wrapping_add(rd::<u32>(r8))) as i32)).wrapping_shr(8)) as u32)).wrapping_add((1i32 as u32)) & (0xffei32 as u32));
                let t99_ = ((((((((((rd::<u32>(v5.wrapping_add((0x10i32 as u64)))).wrapping_add(rd::<u32>(r8.wrapping_add(0x4)))) as i32)).wrapping_shr(8)) as u32)).wrapping_add((1i32 as u32))).wrapping_shl(12) & (0xffe000i32 as u32)) | v8); wr::<u32>(v7, t99_);
                if (((((call!(0xa838c0, rcx, v7, fr.at(0x10), (fr.at(-0x1a8)).wrapping_add(v6), arg64(fr.at(-0x4d8), (fr.at(-0x338)) as u64))) as u8)) as i32) == 0i32) {
                    return;
                }
                v3 = v4.wrapping_add((1i32 as u32));
                let t101_ = rd::<u32>(fr.at(0x10)); wr::<u32>(((fr.at(-0x3f8)).wrapping_add(v6)).wrapping_add((0xd0i32 as u64)), t101_);
            }
            if !((v4.wrapping_add((1i32 as u32)) < rd::<u32>(rdx.wrapping_add((8i32 as u64))))) { break 'l1; }
        }
        v2 = rd::<u32>(rdx.wrapping_add((0x30ci32 as u64)));
    }
    if (v2 == (0i32 as u32)) {
        return;
    }
    v9 = rd::<u32>(fr.at(0x30));
    v10 = rd::<u8>(fr.at(0x28));
    v11 = (0i32 as u64);
    'l3: loop {
        'l4: {
            v12 = rdx.wrapping_add((v11.wrapping_add(v11.wrapping_mul((2i32 as u64)))).wrapping_mul((4i32 as u64)));
            if (rd::<u32>(v12.wrapping_add((0x318i32 as u64))) == (2i32 as u32)) {
                v13 = (((rd::<u32>(v12.wrapping_add((0x314i32 as u64)))) as u64)).wrapping_mul((4i32 as u64));
                v14 = (((rd::<u32>(v12.wrapping_add((0x310i32 as u64)))) as u64)).wrapping_mul((4i32 as u64));
                v15 = rd::<u32>(((fr.at(-0x3f8)).wrapping_add(v13)).wrapping_add((0xd0i32 as u64)));
                call!(0xa786f0, rcx, (fr.at(-0x4b8)).wrapping_add(v14), rd::<u32>(((fr.at(-0x3f8)).wrapping_add(v14)).wrapping_add((0xd0i32 as u64))), (fr.at(-0x4b8)).wrapping_add(v13), arg32(fr.at(-0x4d8), (v15) as u32), arg8(fr.at(-0x4d0), (r9) as u8), arg8(fr.at(-0x4c8), (v10) as u8), arg32(fr.at(-0x4c0), (v9) as u32));
            }
            v16 = ((v11.wrapping_add((1i32 as u64))) as u32);
            v11 = (v16 as u64);
        }
        if !((v16 < rd::<u32>(rdx.wrapping_add((0x30ci32 as u64))))) { break 'l3; }
    }
});

port!(0xa82c90, f_a82c90(rcx: u64, rdx: u64, r8: u64) {
    let fr = Frame::exact(0x4e8);
    let mut v3: u32 = 0;
    let mut v4: u32 = 0;
    let mut v10: u32 = 0;
    let mut v1: bool = false;
    let mut v2: u32 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u64 = 0;
    let mut v8: u32 = 0;
    let mut v9: u32 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u64 = 0;
    let mut v14: u32 = 0;
    v1 = (rd::<u32>(rdx.wrapping_add((8i32 as u64))) == (0i32 as u32));
    if v1 {
        return;
    }
    v2 = rd::<u32>(rdx.wrapping_add((0x30ci32 as u64)));
    if ((rd::<u32>(rdx.wrapping_add((0x30ci32 as u64))) == (0i32 as u32)) || (rd::<u32>(rdx.wrapping_add((0x318i32 as u64))) == (1i32 as u32))) {
        return;
    }
    let t15_ = { let t13_ = { let t11_ = { let t9_ = { let t7_ = { let t5_ = { let t3_ = { let t1_ = (0i32 as u64); let t2_ = fr.at(-0x470); wr::<u64>(t2_, t1_); t1_ }; let t4_ = fr.at(-0x478); wr::<u64>(t4_, t3_); t3_ }; let t6_ = fr.at(-0x480); wr::<u64>(t6_, t5_); t5_ }; let t8_ = fr.at(-0x488); wr::<u64>(t8_, t7_); t7_ }; let t10_ = fr.at(-0x490); wr::<u64>(t10_, t9_); t9_ }; let t12_ = fr.at(-0x498); wr::<u64>(t12_, t11_); t11_ }; let t14_ = fr.at(-0x4a0); wr::<u64>(t14_, t13_); t13_ }; wr::<u64>(fr.at(-0x4a8), t15_);
    let t31_ = { let t29_ = { let t27_ = { let t25_ = { let t23_ = { let t21_ = { let t19_ = { let t17_ = (0i32 as u64); let t18_ = fr.at(-0x430); wr::<u64>(t18_, t17_); t17_ }; let t20_ = fr.at(-0x438); wr::<u64>(t20_, t19_); t19_ }; let t22_ = fr.at(-0x440); wr::<u64>(t22_, t21_); t21_ }; let t24_ = fr.at(-0x448); wr::<u64>(t24_, t23_); t23_ }; let t26_ = fr.at(-0x450); wr::<u64>(t26_, t25_); t25_ }; let t28_ = fr.at(-0x458); wr::<u64>(t28_, t27_); t27_ }; let t30_ = fr.at(-0x460); wr::<u64>(t30_, t29_); t29_ }; wr::<u64>(fr.at(-0x468), t31_);
    let t47_ = { let t45_ = { let t43_ = { let t41_ = { let t39_ = { let t37_ = { let t35_ = { let t33_ = (0i32 as u64); let t34_ = fr.at(-0x3f0); wr::<u64>(t34_, t33_); t33_ }; let t36_ = fr.at(-0x3f8); wr::<u64>(t36_, t35_); t35_ }; let t38_ = fr.at(-0x400); wr::<u64>(t38_, t37_); t37_ }; let t40_ = fr.at(-0x408); wr::<u64>(t40_, t39_); t39_ }; let t42_ = fr.at(-0x410); wr::<u64>(t42_, t41_); t41_ }; let t44_ = fr.at(-0x418); wr::<u64>(t44_, t43_); t43_ }; let t46_ = fr.at(-0x420); wr::<u64>(t46_, t45_); t45_ }; wr::<u64>(fr.at(-0x428), t47_);
    let t63_ = { let t61_ = { let t59_ = { let t57_ = { let t55_ = { let t53_ = { let t51_ = { let t49_ = (0i32 as u64); let t50_ = fr.at(-0x3b0); wr::<u64>(t50_, t49_); t49_ }; let t52_ = fr.at(-0x3b8); wr::<u64>(t52_, t51_); t51_ }; let t54_ = fr.at(-0x3c0); wr::<u64>(t54_, t53_); t53_ }; let t56_ = fr.at(-0x3c8); wr::<u64>(t56_, t55_); t55_ }; let t58_ = fr.at(-0x3d0); wr::<u64>(t58_, t57_); t57_ }; let t60_ = fr.at(-0x3d8); wr::<u64>(t60_, t59_); t59_ }; let t62_ = fr.at(-0x3e0); wr::<u64>(t62_, t61_); t61_ }; wr::<u64>(fr.at(-0x3e8), t63_);
    let t79_ = { let t77_ = { let t75_ = { let t73_ = { let t71_ = { let t69_ = { let t67_ = { let t65_ = (0i32 as u64); let t66_ = fr.at(-0x370); wr::<u64>(t66_, t65_); t65_ }; let t68_ = fr.at(-0x378); wr::<u64>(t68_, t67_); t67_ }; let t70_ = fr.at(-0x380); wr::<u64>(t70_, t69_); t69_ }; let t72_ = fr.at(-0x388); wr::<u64>(t72_, t71_); t71_ }; let t74_ = fr.at(-0x390); wr::<u64>(t74_, t73_); t73_ }; let t76_ = fr.at(-0x398); wr::<u64>(t76_, t75_); t75_ }; let t78_ = fr.at(-0x3a0); wr::<u64>(t78_, t77_); t77_ }; wr::<u64>(fr.at(-0x3a8), t79_);
    let t95_ = { let t93_ = { let t91_ = { let t89_ = { let t87_ = { let t85_ = { let t83_ = { let t81_ = (0i32 as u64); let t82_ = fr.at(-0x330); wr::<u64>(t82_, t81_); t81_ }; let t84_ = fr.at(-0x338); wr::<u64>(t84_, t83_); t83_ }; let t86_ = fr.at(-0x340); wr::<u64>(t86_, t85_); t85_ }; let t88_ = fr.at(-0x348); wr::<u64>(t88_, t87_); t87_ }; let t90_ = fr.at(-0x350); wr::<u64>(t90_, t89_); t89_ }; let t92_ = fr.at(-0x358); wr::<u64>(t92_, t91_); t91_ }; let t94_ = fr.at(-0x360); wr::<u64>(t94_, t93_); t93_ }; wr::<u64>(fr.at(-0x368), t95_);
    let t97_ = (0i32 as u32); wr::<u32>(fr.at(0x10), t97_);
    if !v1 {
        v3 = (0i32 as u32);
        'l1: loop {
            'l2: {
                v4 = v3;
                v5 = rdx.wrapping_add(((v4 as u64)).wrapping_mul((8i32 as u64)));
                v6 = ((v4 as u64)).wrapping_mul((4i32 as u64));
                v7 = (fr.at(-0x4a8)).wrapping_add(v6);
                v8 = ((((((((rd::<u32>(v5.wrapping_add((0xci32 as u64)))).wrapping_add(rd::<u32>(r8))) as i32)).wrapping_shr(8)) as u32)).wrapping_add((1i32 as u32)) & (0xffei32 as u32));
                let t99_ = ((((((((((rd::<u32>(v5.wrapping_add((0x10i32 as u64)))).wrapping_add(rd::<u32>(r8.wrapping_add(0x4)))) as i32)).wrapping_shr(8)) as u32)).wrapping_add((1i32 as u32))).wrapping_shl(12) & (0xffe000i32 as u32)) | v8); wr::<u32>(v7, t99_);
                if (((((call!(0xa838c0, rcx, v7, fr.at(0x10), (fr.at(-0x1a8)).wrapping_add(v6), arg64(fr.at(-0x4c8), (fr.at(0x20)) as u64))) as u8)) as i32) == 0i32) {
                    return;
                }
                v3 = v4.wrapping_add((1i32 as u32));
                let t101_ = rd::<u32>(fr.at(0x10)); wr::<u32>(((fr.at(-0x3e8)).wrapping_add(v6)).wrapping_add((0xc0i32 as u64)), t101_);
            }
            if !((v4.wrapping_add((1i32 as u32)) < rd::<u32>(rdx.wrapping_add((8i32 as u64))))) { break 'l1; }
        }
        v2 = rd::<u32>(rdx.wrapping_add((0x30ci32 as u64)));
    }
    if (v2 == (0i32 as u32)) {
        return;
    }
    v9 = (0i32 as u32);
    'l3: loop {
        'l4: {
            v10 = v9;
            v11 = rdx.wrapping_add((((v10 as u64)).wrapping_add(((v10 as u64)).wrapping_mul((2i32 as u64)))).wrapping_mul((4i32 as u64)));
            if (rd::<u32>(v11.wrapping_add((0x318i32 as u64))) != (1i32 as u32)) {
                v12 = (((rd::<u32>(v11.wrapping_add((0x314i32 as u64)))) as u64)).wrapping_mul((4i32 as u64));
                v13 = (((rd::<u32>(v11.wrapping_add((0x310i32 as u64)))) as u64)).wrapping_mul((4i32 as u64));
                v14 = rd::<u32>(((fr.at(-0x3e8)).wrapping_add(v12)).wrapping_add((0xc0i32 as u64)));
                call!(0xa786f0, rcx, (fr.at(-0x4a8)).wrapping_add(v13), rd::<u32>(((fr.at(-0x3e8)).wrapping_add(v13)).wrapping_add((0xc0i32 as u64))), (fr.at(-0x4a8)).wrapping_add(v12), arg32(fr.at(-0x4c8), (v14) as u32), arg8(fr.at(-0x4c0), (1i32) as u8), arg8(fr.at(-0x4b8), (0xffi32) as u8), arg32(fr.at(-0x4b0), (0i32) as u32));
            }
            v9 = v10.wrapping_add((1i32 as u32));
        }
        if !((v10.wrapping_add((1i32 as u32)) < rd::<u32>(rdx.wrapping_add((0x30ci32 as u64))))) { break 'l3; }
    }
});

port!(0xa85df0, f_a85df0(rcx: u64, rdx: u64, r8: u64, r9: u64) {
    let fr = Frame::exact(0xd8);
    let entry3 = r9 as u64;
    let mut v11: u8 = 0;
    let mut v24: u32 = 0;
    let mut v25: u32 = 0;
    let mut v2: u64 = 0;
    let mut v15: u64 = 0;
    let mut v21: u64 = 0;
    let mut v23: u64 = 0;
    let mut v1: u64 = 0;
    let mut v3: u8 = 0;
    let mut v4: u8 = 0;
    let mut v5: u8 = 0;
    let mut v6: bool = false;
    let mut v7: u8 = 0;
    let mut v8: u32 = 0;
    let mut v9: u32 = 0;
    let mut v10: u8 = 0;
    let mut v12: u64 = 0;
    let mut v13: u32 = 0;
    let mut v14: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u32 = 0;
    let mut v19: u64 = 0;
    let mut v20: u32 = 0;
    let mut v22: u32 = 0;
    let mut v26: u32 = 0;
    let mut v27: u32 = 0;
    let mut v28: u64 = 0;
    let mut v29: u32 = 0;
    let mut v30: u64 = 0;
    let mut v31: u8 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u32 = 0;
    let mut v35: u8 = 0;
    let mut v36: u64 = 0;
    call!(0x9b2d80, fr.at(-0xa0), r8, ((r8 & 0xffffffffffffff00u64) | (1i32 as u64)), entry3);
    v1 = rd::<u64>(r8.wrapping_add(0x8));
    if (((((((((rd::<u8>(r8.wrapping_add(0x30))) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) {
        v2 = (0i32 as u64);
    } else {
        v2 = call!(0x63f2d0, r8.wrapping_add(0x10));
    }
    let t1_ = v2; wr::<u64>((fr.at(-0xa0)).wrapping_add(0x8), t1_);
    v3 = ((call!(0x63d5c0, (rd::<u64>(((rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8);
    v4 = ((call!(0xa27800, rcx, 0i32, v3, 0i32)) as u8);
    v5 = rd::<u8>(rcx.wrapping_add(0x3c));
    v6 = ((v4 as i32) == 0i32);
    v7 = ((((0u64 & 0xffffffffffffff00u64) | (v6 as u64))) as u8);
    let t3_ = ((((v5 as i32) | 4i32)) as u8); wr::<u8>(rcx.wrapping_add(0x3c), t3_);
    v8 = (rd::<u32>(rcx.wrapping_add(0x224))).wrapping_sub(rd::<u32>(rcx.wrapping_add(0x230)));
    v9 = (rd::<u32>(rcx.wrapping_add(0x220))).wrapping_sub(rd::<u32>(rcx.wrapping_add(0x22c)));
    let t5_ = (v6 as u8); wr::<u8>(fr.at(0x8), t5_);
    let t7_ = ((if ((v9 as i32) > 0i32) { v9 } else { (0i32 as u32) })).wrapping_add((if ((v8 as i32) > 0i32) { v8 } else { (0i32 as u32) })); wr::<u32>(r8.wrapping_add(0x74), t7_);
    call!(0xaaa6c0, rcx, fr.at(0x18));
    call!(0xaaba60, rcx, fr.at(0x20));
    call!(0xa8a020, rcx, fr.at(-0xa8), r8);
    v10 = rd::<u8>(rcx.wrapping_add(0x3c));
    if (((v5 as i32) & 4i32) == 0i32) {
        v11 = (((((v10 as u64) & 0xffffffffffffff00u64) | ((((((v10 as i32) & 0xfbi32)) as u8)) as u64))) as u8);
    } else {
        v11 = (((((v10 as u64) & 0xffffffffffffff00u64) | ((((((v10 as i32) | 4i32)) as u8)) as u64))) as u8);
    }
    let t9_ = v11; wr::<u8>(rcx.wrapping_add(0x3c), t9_);
    let t11_ = rd::<u32>(r8.wrapping_add(0x78)); wr::<u32>(((rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64)).wrapping_add((0x1cci32 as u64)), t11_);
    call!(0xa1d7d0, (rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64), rd::<u32>(r8.wrapping_add(0x78)), v6);
    call!(0xa1d7a0, (rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64), r8.wrapping_add(0x8c));
    v12 = (rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64);
    if (((rd::<u8>(v12.wrapping_add((0x193i32 as u64)))) as i32) == 0i32) {
        call!(0xa1da80, v12, rd::<u32>(r8.wrapping_add(0x78)), v6);
    }
    let t13_ = (0i32 as u32); wr::<u32>(fr.at(-0x90), t13_);
    let t15_ = fr.at(-0x78); wr::<u64>((fr.at(-0x90)).wrapping_add(0x10), t15_);
    let t17_ = (1i32 as u32); wr::<u32>((fr.at(-0x90)).wrapping_add(0x8), t17_);
    let t19_ = (0x40i32 as u32); wr::<u32>((fr.at(-0x90)).wrapping_add(0xc), t19_);
    v13 = (rd::<u32>(((rd::<u64>(v1) & 0xffffffffffffffe0u64)).wrapping_add((0x250i32 as u64)))).wrapping_sub((1i32 as u32));
    v14 = (((v13 as i32)) as u64);
    if ((v13 as i32) >= 0i32) {
        v15 = v14.wrapping_shl(4);
        'l1: loop {
            'l2: {
                v16 = (rd::<u64>(v1) & 0xffffffffffffffe0u64);
                v17 = call!(0x828fd0, (rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64), (v16.wrapping_add((0x258i32 as u64))).wrapping_add(v15));
                if (v17 != (0i32 as u64)) {
                    v18 = ((call!(0x8298c0, rd::<u32>((v16.wrapping_add(v15)).wrapping_add((0x260i32 as u64))))) as u32);
                    v19 = call!(0xa23e80, v17, v18);
                    if (v19 != (0i32 as u64)) {
                        v20 = rd::<u32>(fr.at(-0x90));
                        v21 = rd::<u64>((fr.at(-0x90)).wrapping_add(0x10));
                        v22 = v20.wrapping_sub((1i32 as u32));
                        v23 = (v22 as u64);
                        if ((v22 as i32) < 0i32) {
                            v24 = rd::<u32>(v19.wrapping_add(0x10));
                            if (v20 >= rd::<u32>((fr.at(-0x90)).wrapping_add(0x8))) {
                                call!(0x64ed80, fr.at(-0x90), 1i32, v20, v21);
                                v21 = rd::<u64>((fr.at(-0x90)).wrapping_add(0x10));
                                v25 = rd::<u32>(fr.at(-0x90));
                            } else {
                                v25 = v20.wrapping_add((1i32 as u32));
                                let t21_ = v20.wrapping_add((1i32 as u32)); wr::<u32>(fr.at(-0x90), t21_);
                            }
                            let t23_ = v24; wr::<u32>((v21.wrapping_add(((v25 as u64)).wrapping_mul((4i32 as u64)))).wrapping_sub((4i32 as u64)), t23_);
                            call!(0xa88e80, v19, fr.at(-0xa0), v1, rcx);
                        } else {
                            v26 = rd::<u32>(v19.wrapping_add(0x10));
                            'l3: loop {
                                if !((v26 != rd::<u32>(v21.wrapping_add(v23.wrapping_mul((4i32 as u64)))))) { break 'l3; }
                                v27 = ((v23.wrapping_sub((1i32 as u64))) as u32);
                                v23 = (v27 as u64);
                                if ((v27 as i32) < 0i32) {
                                    v24 = rd::<u32>(v19.wrapping_add(0x10));
                                    if (v20 >= rd::<u32>((fr.at(-0x90)).wrapping_add(0x8))) {
                                        call!(0x64ed80, fr.at(-0x90), 1i32, v20, v21);
                                        v21 = rd::<u64>((fr.at(-0x90)).wrapping_add(0x10));
                                        v25 = rd::<u32>(fr.at(-0x90));
                                    } else {
                                        v25 = v20.wrapping_add((1i32 as u32));
                                        let t25_ = v20.wrapping_add((1i32 as u32)); wr::<u32>(fr.at(-0x90), t25_);
                                    }
                                    let t27_ = v24; wr::<u32>((v21.wrapping_add(((v25 as u64)).wrapping_mul((4i32 as u64)))).wrapping_sub((4i32 as u64)), t27_);
                                    call!(0xa88e80, v19, fr.at(-0xa0), v1, rcx);
                                    break 'l3;
                                }
                            }
                        }
                    }
                }
                v15 = v15.wrapping_sub((0x10i32 as u64));
                v14 = v14.wrapping_sub((1i32 as u64));
            }
            if !(((v14 as i64) >= (0i32 as i64))) { break 'l1; }
        }
        v7 = rd::<u8>(fr.at(0x8));
    }
    if ((v7 as i32) == 0i32) {
        let t29_ = (((((rd::<u8>(rcx.wrapping_add(0x3e))) as i32) | 0x10i32)) as u8); wr::<u8>(rcx.wrapping_add(0x3e), t29_);
    } else {
        if (((rd::<u8>(img(0x35c8cd9))) as i32) != 0i32) {
            v28 = call!(0x9d4d50, rd::<u8>(rcx.wrapping_add(0xa2)), 0i32);
            if (v28 != (0i32 as u64)) {
                call!(0x9e1040, v28);
                call!(0x9e1060, call!(0x9bad60, rcx));
            }
        }
        v29 = (rd::<u32>(r8.wrapping_add(0x8c))).wrapping_add(rd::<u32>(r8.wrapping_add(0x78)));
        v30 = (rd::<u64>(v1) & 0xffffffffffffffe0u64);
        let t31_ = (0i32 as u32); wr::<u32>(fr.at(-0x70), t31_);
        let t33_ = (0x10i32 as u64); wr::<u64>((fr.at(-0x70)).wrapping_add(0x8), t33_);
        call!(0x63d3c0, fr.at(-0x60));
        let t35_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0x60)).wrapping_add(0xc), t35_);
        let t37_ = (0xfi32 as u16); wr::<u16>((fr.at(-0x60)).wrapping_add(0x10), t37_);
        call!(0x63ef50, fr.at(-0x70), rcx);
        v31 = ((call!(0x63d5c0, (rd::<u64>(((rd::<u64>(fr.at(-0xa0)) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8);
        call!(0x9e0800, v31, fr.at(-0xa0), fr.at(-0x70), v30.wrapping_add((0x360i32 as u64)), arg32(fr.at(-0xb8), (v29) as u32));
        v32 = rd::<u64>((fr.at(-0x70)).wrapping_add(0x8));
        if (v32 >= (0x20i32 as u64)) {
            v33 = ((v32 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v34 = rd::<u32>(v33);
            let t39_ = v34.wrapping_sub((0x100i32 as u32)); wr::<u32>(v33, t39_);
            if (v34 == (0x100i32 as u32)) {
                call!(0x16046d0, (v32 & 0xffffffffffffffe0u64));
            }
        }
        v35 = ((((((rd::<u8>(rcx.wrapping_add(0x39))) as i32) & 6i32) != 0i32)) as u8);
        call!(0xa0f6c0, r8.wrapping_add(0x10), rcx, fr.at(-0xa0), (rd::<u32>(r8.wrapping_add(0x6c))).wrapping_add(rd::<u32>(r8.wrapping_add(0x8c))), arg8(fr.at(-0xb8), (v35) as u8));
        v36 = rd::<u64>((fr.at(-0xa0)).wrapping_add(0x8));
        call!(0x133f120, rcx, v36);
        if (v36 != (0i32 as u64)) {
            call!(0x83d2c0, v36, rcx);
        }
    }
    let t41_ = rd::<u32>(r8.wrapping_add(0x78)); wr::<u32>(rdx, t41_);
    call!(0x6dd890, fr.at(-0x90));
    call!(0x9b2ea0, fr.at(-0xa0));
});

port!(0xa88e80, f_a88e80(rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let fr = Frame::exact(0x548);
    let mut v14: u8 = 0;
    let mut v36: u8 = 0;
    let mut v22: u64 = 0;
    let mut v34: u64 = 0;
    let mut v46: u64 = 0;
    let mut v47: u64 = 0;
    let mut v50: u64 = 0;
    let mut v28: u64 = 0;
    let mut v13: u64 = 0;
    let mut v29: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u8 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v8: u32 = 0;
    let mut v9: u64 = 0;
    let mut v10: u64 = 0;
    let mut v11: u32 = 0;
    let mut v12: u8 = 0;
    let mut v15: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u32 = 0;
    let mut v18: u32 = 0;
    let mut v19: u32 = 0;
    let mut v20: u32 = 0;
    let mut v21: u32 = 0;
    let mut v23: u64 = 0;
    let mut v24: u32 = 0;
    let mut v25: u64 = 0;
    let mut v26: i64 = 0;
    let mut v27: u32 = 0;
    let mut v30: u32 = 0;
    let mut v31: u64 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v35: u64 = 0;
    let mut v37: u64 = 0;
    let mut v38: u64 = 0;
    let mut v39: u32 = 0;
    let mut v40: u64 = 0;
    let mut v41: u64 = 0;
    let mut v42: u64 = 0;
    let mut v43: u32 = 0;
    let mut v44: u64 = 0;
    let mut v45: u32 = 0;
    let mut v48: u64 = 0;
    let mut v49: u64 = 0;
    let mut v51: u64 = 0;
    let mut v52: u32 = 0;
    let mut v53: u64 = 0;
    let mut v54: u64 = 0;
    let mut v55: u64 = 0;
    let mut v56: u64 = 0;
    let mut v57: u64 = 0;
    let mut v58: u64 = 0;
    let mut v59: u8 = 0;
    let mut v60: u64 = 0;
    let mut v61: u8 = 0;
    let mut v62: u64 = 0;
    let mut v63: u32 = 0;
    let mut v64: u32 = 0;
    let mut v65: u64 = 0;
    let mut v66: u64 = 0;
    let mut v67: u32 = 0;
    let mut v68: u32 = 0;
    let mut v69: u64 = 0;
    let mut v70: u32 = 0;
    let mut v71: u64 = 0;
    let mut v72: u64 = 0;
    let mut v73: u32 = 0;
    let mut v74: u32 = 0;
    let mut v75: u8 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            let t1_ = r9; wr::<u64>(fr.at(0x20), t1_);
            let t3_ = r8; wr::<u64>(fr.at(0x18), t3_);
            let t5_ = rcx; wr::<u64>(fr.at(0x8), t5_);
            pc_ = if ((((rd::<u8>(rcx.wrapping_add(0x39))) as i32) & 6i32) != 0i32) { 1 } else { 2 };
        }
        1 => {
            return fr.at(0x0);
        }
        2 => {
            pc_ = 3;
        }
        3 => {
            v1 = (((((rd::<u8>(r8)) as u32) & (0x1fi32 as u32))) as u64);
            v2 = rd::<u64>(rdx);
            v3 = (v2 & 0xfffffffffffffffeu64);
            v4 = rd::<u8>(rcx.wrapping_add(0x3a));
            v5 = (v4 as u64);
            v6 = ((((((rd::<u8>(v3.wrapping_add((0x193i32 as u64)))) as i8)) as u32)) as u64);
            v7 = rd::<u32>(v3.wrapping_add((0x1cci32 as u64)));
            v8 = v7;
            v9 = (rd::<u64>((rd::<u64>(((rd::<u64>(r8) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(v1.wrapping_mul((8i32 as u64))))).wrapping_add((0x1aci32 as u64));
            let t7_ = v9; wr::<u64>(fr.at(-0x4a8), t7_);
            v10 = (rd::<u64>(rcx.wrapping_add((((((if (((v4 as i32) & 4i32) == 0i32) { 0x18i32 } else { 0x20i32 })) as u32)) as u64))) & 0xffffffffffffffe0u64);
            pc_ = if ((((rd::<u8>(v10.wrapping_add((0xe3i32 as u64)))) as i32) & 0x10i32) != 0i32) { 4 } else { 5 };
        }
        4 => {
            v8 = v7.wrapping_add(rd::<u32>(v3.wrapping_add((0x1d4i32 as u64))));
            pc_ = 6;
        }
        5 => {
            pc_ = 6;
        }
        6 => {
            v11 = v8;
            pc_ = if (v11 == (0i32 as u32)) { 7 } else { 8 };
        }
        7 => {
            return v10;
        }
        8 => {
            pc_ = 9;
        }
        9 => {
            let t9_ = (0xfi32 as u32); wr::<u32>(fr.at(-0x488), t9_);
            v12 = rd::<u8>(rcx.wrapping_add(0x155));
            let t11_ = (0i32 as u8); wr::<u8>(fr.at(-0x484), t11_);
            let t15_ = { let t13_ = (0i32 as u64); let t14_ = fr.at(-0x410); wr::<u64>(t14_, t13_); t13_ }; wr::<u64>(fr.at(-0x424), t15_);
            let t17_ = (0i32 as u32); wr::<u32>(fr.at(-0x418), t17_);
            let t19_ = (0x10i32 as u32); wr::<u32>(fr.at(-0x414), t19_);
            let t23_ = { let t21_ = (0x1000i32 as u32); let t22_ = fr.at(-0x474); wr::<u32>(t22_, t21_); t21_ }; wr::<u32>(fr.at(-0x480), t23_);
            let t35_ = { let t33_ = { let t31_ = { let t29_ = { let t27_ = { let t25_ = (0i32 as u64); let t26_ = fr.at(-0x42c); wr::<u64>(t26_, t25_); t25_ }; let t28_ = fr.at(-0x438); wr::<u64>(t28_, t27_); t27_ }; let t30_ = fr.at(-0x444); wr::<u64>(t30_, t29_); t29_ }; let t32_ = fr.at(-0x450); wr::<u64>(t32_, t31_); t31_ }; let t34_ = fr.at(-0x45c); wr::<u64>(t34_, t33_); t33_ }; wr::<u64>(fr.at(-0x468), t35_);
            let t43_ = { let t41_ = { let t39_ = { let t37_ = (0x1000i32 as u32); let t38_ = fr.at(-0x46c); wr::<u32>(t38_, t37_); t37_ }; let t40_ = fr.at(-0x478); wr::<u32>(t40_, t39_); t39_ }; let t42_ = fr.at(-0x470); wr::<u32>(t42_, t41_); t41_ }; wr::<u32>(fr.at(-0x47c), t43_);
            let t53_ = { let t51_ = { let t49_ = { let t47_ = { let t45_ = (0i32 as u32); let t46_ = fr.at(-0x430); wr::<u32>(t46_, t45_); t45_ }; let t48_ = fr.at(-0x43c); wr::<u32>(t48_, t47_); t47_ }; let t50_ = fr.at(-0x448); wr::<u32>(t50_, t49_); t49_ }; let t52_ = fr.at(-0x454); wr::<u32>(t52_, t51_); t51_ }; wr::<u32>(fr.at(-0x460), t53_);
            let t55_ = rcx.wrapping_add(0x148); wr::<u64>(fr.at(-0x3f0), t55_);
            pc_ = if (((v12 as i32) & 4i32) != 0i32) { 10 } else { 11 };
        }
        10 => {
            call!(0xa58e90, rcx.wrapping_add(0x148), fr.at(-0x488), v5, v9);
            v13 = rd::<u64>(fr.at(0x8));
            v9 = rd::<u64>(fr.at(-0x4a8));
            v5 = ((rd::<u8>(v13.wrapping_add(0x3a))) as u64);
            v14 = (1i32 as u8);
            pc_ = 12;
        }
        11 => {
            v14 = ((((v1 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            v13 = rcx;
            pc_ = 12;
        }
        12 => {
            let t57_ = v14; wr::<u8>(fr.at(-0x508), t57_);
            v15 = (rd::<u64>(v13.wrapping_add((((if ((v5 & (4i32 as u64)) == (0i32 as u64)) { 0x18i32 } else { 0x20i32 })) as u64))) & 0xffffffffffffffe0u64);
            let t59_ = (0i32 as u32); wr::<u32>(fr.at(-0x500), t59_);
            v16 = v15.wrapping_add(v6.wrapping_mul(4));
            let t61_ = rd::<u32>(v16.wrapping_add(0x10c)); wr::<u32>(fr.at(-0x4a0), t61_);
            let t63_ = rd::<u32>(v16.wrapping_add(0x13c)); wr::<u32>(fr.at(-0x49c), t63_);
            v17 = rd::<u32>(v16.wrapping_add(0x124));
            let t65_ = (1i32 as u32); wr::<u32>(fr.at(-0x504), t65_);
            let t67_ = v17; wr::<u32>(fr.at(-0x498), t67_);
            v18 = (1i32 as u32);
            v19 = (0i32 as u32);
            v20 = (0i32 as u32);
            v21 = (0i32 as u32);
            pc_ = 13;
        }
        13 => {
            pc_ = if true { 14 } else { 15 };
        }
        14 => {
            v22 = (v11 as u64);
            pc_ = if ((v14 as i32) != 0i32) { 16 } else { 17 };
        }
        15 => {
            v69 = (rd::<u64>(v28) & 0xffffffffffffffe0u64);
            v10 = call!(0x9bad60, v29);
            pc_ = if (v10 != (0i32 as u64)) { 117 } else { 118 };
        }
        16 => {
            v23 = (fr.at(-0x448)).wrapping_add(((v19 as u64)).wrapping_mul((4i32 as u64)));
            v24 = (rd::<u32>(v23.wrapping_sub(0x14))).wrapping_add(((rd::<u32>(v23.wrapping_add(0x4))).wrapping_add((0x1000i32 as u32))).wrapping_add(rd::<u32>(v23.wrapping_sub(0x8))));
            v18 = rd::<u32>(fr.at(-0x504));
            v25 = (((((if ((v24 as i32) < 0i32) { (0i32 as u32) } else { v24 })) as i32)) as u64);
            v26 = (((((((((((((((((rd::<u32>(v23.wrapping_sub(0x2c))) as i32)) as u64)).wrapping_mul((((v22 as i32)) as u64))) as i64)).wrapping_shr(12)) as u64)) as i32)) as u64)).wrapping_mul(v25)) as i64);
            v22 = ((v26.wrapping_shr(12)) as u64);
            pc_ = 18;
        }
        17 => {
            pc_ = 18;
        }
        18 => {
            v27 = (v22 as u32);
            pc_ = if (v27 == (0i32 as u32)) { 19 } else { 20 };
        }
        19 => {
            v28 = rd::<u64>(fr.at(0x18));
            v29 = rd::<u64>(fr.at(0x8));
            pc_ = 21;
        }
        20 => {
            v30 = v19;
            v20 = (((((if (v30 != (0i32 as u32)) { v20 } else { v27 })) as u64)) as u32);
            v31 = ((((rd::<u32>(((fr.at(-0x448)).wrapping_add(((((v30 as i32)) as u64)).wrapping_mul((4i32 as u64)))).wrapping_sub((0x58i32 as u64)))) as i32)) as u64);
            pc_ = if (((v31 as u32) != (0i32 as u32)) && ((rd::<u32>(v9) & v18.rotate_left((0xei32 as u32))) == (0i32 as u32))) { 22 } else { 23 };
        }
        21 => {
            v9 = rd::<u64>(fr.at(-0x4a8));
            v67 = v19.wrapping_add((1i32 as u32));
            v19 = v67;
            v14 = rd::<u8>(fr.at(-0x508));
            v68 = v18.rotate_left((1i32 as u32));
            v18 = v68;
            let t151_ = v67; wr::<u32>(fr.at(-0x500), t151_);
            let t153_ = v68; wr::<u32>(fr.at(-0x504), t153_);
            pc_ = if (v67 >= (3i32 as u32)) { 114 } else { 115 };
        }
        22 => {
            let t69_ = (((((((v31.wrapping_mul((((v27 as i32)) as u64))) as i64)).wrapping_shr(12)) as u64)) as u32); wr::<u32>(fr.at(-0x4d0), t69_);
            call!(0xaa8640, v13, fr.at(-0x4f0), v30, fr.at(-0x4d0), arg64(fr.at(-0x528), (0i32) as u64), arg64(fr.at(-0x520), (0i32) as u64));
            call!(0xa1daf0, (rd::<u64>(rdx) & 0xfffffffffffffffeu64), v30, rd::<u32>(fr.at(-0x4f0)));
            call!(0xa1db50, (rd::<u64>(rdx) & 0xfffffffffffffffeu64), v30, rd::<u32>(fr.at(-0x4f0)));
            let t71_ = img(0x26b1994); wr::<u64>(fr.at(-0x370), t71_);
            let t73_ = (5i32 as u64); wr::<u64>(fr.at(-0x368), t73_);
            call!(0xb50690, fr.at(-0x300), rdx, rd::<u64>(fr.at(0x8)), 2i32, arg64(fr.at(-0x528), fr.at(-0x370)));
            call!(0xb4fbe0, fr.at(-0x300));
            pc_ = 24;
        }
        23 => {
            pc_ = 24;
        }
        24 => {
            v28 = rd::<u64>(fr.at(0x18));
            v32 = (((((rd::<u8>(v28)) as u32) & (0x1fi32 as u32))) as u64);
            v33 = (rd::<u64>(v28) & 0xffffffffffffffe0u64);
            v34 = ((rd::<u64>((rd::<u64>(v33.wrapping_add((0x70i32 as u64)))).wrapping_add(v32.wrapping_mul((8i32 as u64))))).wrapping_add((0x248i32 as u64))).wrapping_add(((v30 as u64)).wrapping_shl(5));
            let t75_ = v34; wr::<u64>(fr.at(-0x3f8), t75_);
            pc_ = if (rd::<u32>(v34) != (0i32 as u32)) { 25 } else { 26 };
        }
        25 => {
            pc_ = 28;
        }
        26 => {
            pc_ = if (rd::<u32>(v34.wrapping_add((8i32 as u64))) <= (0i32 as u32)) { 111 } else { 112 };
        }
        27 => {
            v18 = rd::<u32>(fr.at(-0x504));
            pc_ = 21;
        }
        28 => {
            v35 = (v33.wrapping_add(((v30 as u64)).wrapping_mul((8i32 as u64)))).wrapping_add((0x220i32 as u64));
            pc_ = if (rd::<u64>(v35) == (0i32 as u64)) { 29 } else { 30 };
        }
        29 => {
            v36 = ((((v34 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 31;
        }
        30 => {
            v34 = call!(0x5f20d0, v35, v32, v33, v30);
            pc_ = if ((((v34 as u8)) as i32) != 0i32) { 32 } else { 33 };
        }
        31 => {
            pc_ = if ((v36 as i32) == 0i32) { 35 } else { 36 };
        }
        32 => {
            v36 = ((((v34 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 34;
        }
        33 => {
            v36 = ((((v34 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            pc_ = 34;
        }
        34 => {
            pc_ = 31;
        }
        35 => {
            pc_ = 38;
        }
        36 => {
            call!(0xa24540, fr.at(-0x4c8), rdx, v33, v30);
            let t149_ = ((((((rd::<u8>(fr.at(-0x4b8))) as i32) | 2i32) | 4i32)) as u8); wr::<u8>(fr.at(-0x4b8), t149_);
            v65 = call!(0xa256e0, fr.at(-0x58), v35, fr.at(-0x4c8));
            v66 = rd::<u64>(fr.at(-0x4c0));
            pc_ = if (rd::<u32>(v65) == (0i32 as u32)) { 102 } else { 103 };
        }
        37 => {
            pc_ = 27;
        }
        38 => {
            v37 = rd::<u64>((rd::<u64>(((rd::<u64>(v28) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v28)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
            let t77_ = (0x100i32 as u16); wr::<u16>(fr.at(-0x4d3), t77_);
            let t79_ = (0i32 as u32); wr::<u32>(fr.at(-0x4d8), t79_);
            let t81_ = (0i32 as u8); wr::<u8>(fr.at(-0x4d4), t81_);
            let t83_ = v37.wrapping_add((0x2a8i32 as u64)); wr::<u64>(fr.at(-0x4e8), t83_);
            let t85_ = v37.wrapping_add((0x330i32 as u64)); wr::<u64>(fr.at(-0x4e0), t85_);
            call!(0xc1f6c0, rdx, fr.at(-0x4e8));
            pc_ = if (((rd::<u8>(fr.at(-0x4d3))) as i32) != 0i32) { 39 } else { 40 };
        }
        39 => {
            v38 = ((rd::<u64>(rdx) & 0xfffffffffffffffeu64)).wrapping_add((4i32 as u64));
            let t87_ = (((((rd::<u16>(v38)) as i32) | 0x200i32)) as u16); wr::<u16>(v38, t87_);
            pc_ = 41;
        }
        40 => {
            pc_ = 41;
        }
        41 => {
            v39 = rd::<u32>(fr.at(-0x4d8));
            let t89_ = (0x1000i32 as u32); wr::<u32>(fr.at(-0x4d8), t89_);
            let t91_ = (1i32 as u8); wr::<u8>(fr.at(-0x4d4), t91_);
            call!(0xc1f6c0, rdx, fr.at(-0x4e8));
            pc_ = if (((rd::<u8>(fr.at(-0x4d3))) as i32) != 0i32) { 42 } else { 43 };
        }
        42 => {
            v40 = ((rd::<u64>(rdx) & 0xfffffffffffffffeu64)).wrapping_add((4i32 as u64));
            let t93_ = (((((rd::<u16>(v40)) as i32) | 0x200i32)) as u16); wr::<u16>(v40, t93_);
            pc_ = 44;
        }
        43 => {
            pc_ = 44;
        }
        44 => {
            v41 = ((((rd::<u32>(fr.at(-0x4d8))) as i32)) as u64);
            v42 = call!(0x71beb0, rd::<u64>(fr.at(-0x3f8)), fr.at(-0x408), rdx);
            v43 = rd::<u32>(fr.at(-0x500));
            v44 = (((v27 as i32)) as u64);
            v45 = (((((((((((((((((((((((rd::<u32>(v42)).wrapping_add(v39)) as i32)) as u64)).wrapping_mul(v41)) as i64)).wrapping_shr(12)) as u64)) as i32)) as u64)).wrapping_mul(v44)) as i64)).wrapping_shr(12)) as u64)) as u32);
            call!(0xa88bb0, rd::<u64>(fr.at(0x8)), fr.at(-0x4ec), rdx, rd::<u64>(fr.at(0x20)), arg32(fr.at(-0x528), (1i32) as u32), arg32(fr.at(-0x520), (v43) as u32), arg32(fr.at(-0x518), (v45) as u32));
            pc_ = if (v43 != (1i32 as u32)) { 45 } else { 46 };
        }
        45 => {
            v46 = (rd::<u64>(rdx) & 0xfffffffffffffffeu64);
            v47 = ((rd::<u32>(call!(0xaa8640, rd::<u64>(fr.at(0x8)), fr.at(-0x400), v43, fr.at(-0x4ec), arg64(fr.at(-0x528), (v46) as u64), arg64(fr.at(-0x520), (0i32) as u64)))) as u64);
            pc_ = 47;
        }
        46 => {
            v48 = rd::<u64>(fr.at(0x18));
            v49 = (rd::<u64>((rd::<u64>(((rd::<u64>(v48) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v48)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x3b8i32 as u64));
            pc_ = if (rd::<u64>(v49) == (0i32 as u64)) { 48 } else { 49 };
        }
        47 => {
            v64 = (v47 as u32);
            call!(0xa1daf0, (rd::<u64>(rdx) & 0xfffffffffffffffeu64), v43, v64);
            call!(0xa1db50, (rd::<u64>(rdx) & 0xfffffffffffffffeu64), v43, v64);
            v29 = rd::<u64>(fr.at(0x8));
            let t145_ = img(0x26b1994); wr::<u64>(fr.at(-0x380), t145_);
            let t147_ = (5i32 as u64); wr::<u64>(fr.at(-0x378), t147_);
            v21 = v21.wrapping_add(v64);
            call!(0xb50690, fr.at(-0x2f0), rdx, v29, 2i32, arg64(fr.at(-0x528), fr.at(-0x380)));
            call!(0xb4fbe0, fr.at(-0x2f0));
            v28 = rd::<u64>(fr.at(0x18));
            v19 = rd::<u32>(fr.at(-0x500));
            pc_ = 37;
        }
        48 => {
            v46 = (rd::<u64>(rdx) & 0xfffffffffffffffeu64);
            v47 = ((rd::<u32>(call!(0xaa8640, rd::<u64>(fr.at(0x8)), fr.at(-0x400), v43, fr.at(-0x4ec), arg64(fr.at(-0x528), (v46) as u64), arg64(fr.at(-0x520), (0i32) as u64)))) as u64);
            pc_ = 50;
        }
        49 => {
            let t95_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x4f8), t95_);
            let t97_ = rd::<u8>((rd::<u64>(fr.at(0x8))).wrapping_add((0x5ei32 as u64))); wr::<u8>(fr.at(-0x507), t97_);
            call!(0x201d930, fr.at(-0x4f8), v49, fr.at(-0x507), 0i32);
            pc_ = if (((((call!(0x201d7c0, fr.at(-0x4f8), 3i32)) as u8)) as i32) != 0i32) { 51 } else { 52 };
        }
        50 => {
            pc_ = 47;
        }
        51 => {
            v50 = rd::<u64>(fr.at(-0x4f8));
            pc_ = 53;
        }
        52 => {
            v51 = (rd::<u64>(fr.at(-0x4f8)) & 0xffffffffffffffe0u64);
            pc_ = if (v51 != (0i32 as u64)) { 54 } else { 55 };
        }
        53 => {
            v53 = (v50 & 0xffffffffffffffe0u64);
            pc_ = if (v53 != (0i32 as u64)) { 60 } else { 61 };
        }
        54 => {
            v52 = rd::<u32>(v51.wrapping_add(0x78));
            let t99_ = v52.wrapping_sub((0x100i32 as u32)); wr::<u32>(v51.wrapping_add(0x78), t99_);
            pc_ = if (v52 == (0x100i32 as u32)) { 57 } else { 58 };
        }
        55 => {
            pc_ = 56;
        }
        56 => {
            let t101_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x4f8), t101_);
            v50 = (0x10i32 as u64);
            pc_ = 53;
        }
        57 => {
            call!(0x16046d0, v51);
            pc_ = 59;
        }
        58 => {
            pc_ = 59;
        }
        59 => {
            pc_ = 56;
        }
        60 => {
            pc_ = if (rd::<u32>((rd::<u64>((rd::<u64>(v53.wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v50 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x1714i32 as u64))) == (1i32 as u32)) { 63 } else { 64 };
        }
        61 => {
            v60 = rd::<u64>((rd::<u64>(((rd::<u64>(v48) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v48)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
            call!(0x280b70, fr.at(-0x1b8), 0x80i32, 1i32);
            call!(0x2f7bf0, fr.at(-0x130), img(0x3a74d30), 3i32, img(0x2f36778), arg64(fr.at(-0x528), (fr.at(-0x1b8)) as u64));
            call!(0x2f8330, fr.at(-0x130), img(0x3a74d30), 3i32, img(0x2f36778));
            pc_ = if (((rd::<u8>(fr.at(-0x114))) as i32) == 0i32) { 84 } else { 85 };
        }
        62 => {
            v62 = (rd::<u64>(fr.at(-0x4f8)) & 0xffffffffffffffe0u64);
            pc_ = if (v62 != (0i32 as u64)) { 96 } else { 97 };
        }
        63 => {
            call!(0xa1e580, (rd::<u64>(rdx) & 0xfffffffffffffffeu64), fr.at(-0x4b0), 0i32);
            v54 = rd::<u64>(fr.at(0x8));
            v55 = call!(0xa57760, rd::<u64>(fr.at(-0x3f0)), (rd::<u64>((rd::<u64>(((rd::<u64>(v48) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v48)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x3b8i32 as u64)), fr.at(-0x4b0), v54);
            pc_ = if (v55 == (0i32 as u64)) { 66 } else { 67 };
        }
        64 => {
            v58 = rd::<u64>((rd::<u64>(((rd::<u64>(v48) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v48)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
            call!(0x280b70, fr.at(-0x108), 0x80i32, 1i32);
            call!(0x2f7bf0, fr.at(-0x80), img(0x3a74d30), 3i32, img(0x2f36778), arg64(fr.at(-0x528), (fr.at(-0x108)) as u64));
            call!(0x2f8330, fr.at(-0x80), img(0x3a74d30), 3i32, img(0x2f36778));
            pc_ = if (((rd::<u8>(fr.at(-0x64))) as i32) == 0i32) { 72 } else { 73 };
        }
        65 => {
            pc_ = 62;
        }
        66 => {
            v47 = (0i32 as u64);
            pc_ = 68;
        }
        67 => {
            v56 = call!(0xc15570, v55, fr.at(-0x404), rd::<u32>(fr.at(-0x4ec)));
            v47 = ((rd::<u32>(v56)) as u64);
            pc_ = if (((rd::<u32>(v56)) as i32) > 0i32) { 69 } else { 70 };
        }
        68 => {
            call!(0x9b2ea0, fr.at(-0x4b0));
            pc_ = 65;
        }
        69 => {
            v57 = (rd::<u64>(rdx) & 0xfffffffffffffffeu64);
            let t103_ = (0i32 as u16); wr::<u16>(fr.at(-0x3e0), t103_);
            let t105_ = v55; wr::<u64>(fr.at(-0x3e8), t105_);
            call!(0xc175a0, rd::<u64>(fr.at(0x8)), v47, v57, fr.at(-0x3e8));
            pc_ = 71;
        }
        70 => {
            pc_ = 71;
        }
        71 => {
            pc_ = 68;
        }
        72 => {
            pc_ = if (((rd::<u8>(fr.at(-0x63))) as i32) == 0i32) { 75 } else { 76 };
        }
        73 => {
            pc_ = 74;
        }
        74 => {
            call!(0xa85760, fr.at(-0x108), v58.wrapping_add((0x3b8i32 as u64)));
            call!(0x2f7c20, fr.at(-0x80));
            pc_ = if ((rd::<u32>(fr.at(-0x104)) & (3i32 as u32)) == (3i32 as u32)) { 81 } else { 82 };
        }
        75 => {
            let t107_ = img(0x26b19d0); wr::<u64>(fr.at(-0x390), t107_);
            let t109_ = (0x28i32 as u64); wr::<u64>(fr.at(-0x388), t109_);
            call!(0x2819e0, rd::<u64>(fr.at(-0x78)), fr.at(-0x390));
            pc_ = 77;
        }
        76 => {
            call!(0x280b70, fr.at(-0x248), 0x80i32, 1i32);
            let t111_ = (0x28i32 as u64); wr::<u64>(fr.at(-0x3a8), t111_);
            let t113_ = img(0x26b19d0); wr::<u64>(fr.at(-0x3b0), t113_);
            call!(0x2819e0, fr.at(-0x248), fr.at(-0x3b0), 1i32);
            let t115_ = (if (((rd::<u32>(fr.at(-0x244))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x240)) } else { fr.at(-0x240) }); wr::<u64>(fr.at(-0x3a0), t115_);
            let t117_ = (((rd::<u32>(fr.at(-0x248))) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x398), t117_);
            call!(0x2f7fe0, fr.at(-0x80), fr.at(-0x3a0));
            v59 = ((rd::<u32>(fr.at(-0x244))) as u8);
            pc_ = if ((((v59 as i32) & 2i32) != 0i32) && (((v59 as i32) & 1i32) != 0i32)) { 78 } else { 79 };
        }
        77 => {
            pc_ = 74;
        }
        78 => {
            call!(0x280220, rd::<u64>(fr.at(-0x240)), 0i32);
            pc_ = 80;
        }
        79 => {
            pc_ = 80;
        }
        80 => {
            let t119_ = (0xai32 as u32); wr::<u32>(fr.at(-0x244), t119_);
            let t121_ = (4i32 as u32); wr::<u32>(fr.at(-0x248), t121_);
            let t123_ = (0xbadi32 as u64); wr::<u64>(fr.at(-0x240), t123_);
            pc_ = 77;
        }
        81 => {
            call!(0x280220, rd::<u64>(fr.at(-0x100)), 0i32);
            pc_ = 83;
        }
        82 => {
            pc_ = 83;
        }
        83 => {
            v47 = (0i32 as u64);
            pc_ = 65;
        }
        84 => {
            pc_ = if (((rd::<u8>(fr.at(-0x113))) as i32) == 0i32) { 87 } else { 88 };
        }
        85 => {
            pc_ = 86;
        }
        86 => {
            call!(0xa85760, fr.at(-0x1b8), v60.wrapping_add((0x3b8i32 as u64)));
            call!(0x2f7c20, fr.at(-0x130));
            pc_ = if ((rd::<u32>(fr.at(-0x1b4)) & (3i32 as u32)) == (3i32 as u32)) { 93 } else { 94 };
        }
        87 => {
            let t125_ = img(0x26b19a0); wr::<u64>(fr.at(-0x340), t125_);
            let t127_ = (0x2ci32 as u64); wr::<u64>(fr.at(-0x338), t127_);
            call!(0x2819e0, rd::<u64>(fr.at(-0x128)), fr.at(-0x340));
            pc_ = 89;
        }
        88 => {
            call!(0x280b70, fr.at(-0x2d8), 0x80i32, 1i32);
            let t129_ = (0x2ci32 as u64); wr::<u64>(fr.at(-0x358), t129_);
            let t131_ = img(0x26b19a0); wr::<u64>(fr.at(-0x360), t131_);
            call!(0x2819e0, fr.at(-0x2d8), fr.at(-0x360), 1i32);
            let t133_ = (if (((rd::<u32>(fr.at(-0x2d4))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x2d0)) } else { fr.at(-0x2d0) }); wr::<u64>(fr.at(-0x350), t133_);
            let t135_ = (((rd::<u32>(fr.at(-0x2d8))) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x348), t135_);
            call!(0x2f7fe0, fr.at(-0x130), fr.at(-0x350));
            v61 = ((rd::<u32>(fr.at(-0x2d4))) as u8);
            pc_ = if ((((v61 as i32) & 2i32) != 0i32) && (((v61 as i32) & 1i32) != 0i32)) { 90 } else { 91 };
        }
        89 => {
            pc_ = 86;
        }
        90 => {
            call!(0x280220, rd::<u64>(fr.at(-0x2d0)), 0i32);
            pc_ = 92;
        }
        91 => {
            pc_ = 92;
        }
        92 => {
            let t137_ = (0xai32 as u32); wr::<u32>(fr.at(-0x2d4), t137_);
            let t139_ = (4i32 as u32); wr::<u32>(fr.at(-0x2d8), t139_);
            let t141_ = (0xbadi32 as u64); wr::<u64>(fr.at(-0x2d0), t141_);
            pc_ = 89;
        }
        93 => {
            call!(0x280220, rd::<u64>(fr.at(-0x1b0)), 0i32);
            pc_ = 95;
        }
        94 => {
            pc_ = 95;
        }
        95 => {
            v47 = (0i32 as u64);
            pc_ = 62;
        }
        96 => {
            v63 = rd::<u32>(v62.wrapping_add(0x78));
            let t143_ = v63.wrapping_sub((0x100i32 as u32)); wr::<u32>(v62.wrapping_add(0x78), t143_);
            pc_ = if (v63 == (0x100i32 as u32)) { 99 } else { 100 };
        }
        97 => {
            pc_ = 98;
        }
        98 => {
            pc_ = 50;
        }
        99 => {
            call!(0x16046d0, v62);
            pc_ = 101;
        }
        100 => {
            pc_ = 101;
        }
        101 => {
            pc_ = 98;
        }
        102 => {
            pc_ = if (v66 != (0i32 as u64)) { 105 } else { 106 };
        }
        103 => {
            pc_ = 104;
        }
        104 => {
            pc_ = if (v66 != (0i32 as u64)) { 108 } else { 109 };
        }
        105 => {
            call!(0x646570, v66);
            call!(0x1a21c20, v66, 0x18i32);
            pc_ = 107;
        }
        106 => {
            pc_ = 107;
        }
        107 => {
            call!(0x9b30b0, fr.at(-0x4c8), 0i32);
            call!(0x9b2ea0, fr.at(-0x4c8));
            pc_ = 38;
        }
        108 => {
            call!(0x646570, v66);
            call!(0x1a21c20, v66, 0x18i32);
            pc_ = 110;
        }
        109 => {
            pc_ = 110;
        }
        110 => {
            call!(0x9b30b0, fr.at(-0x4c8), 0i32);
            call!(0x9b2ea0, fr.at(-0x4c8));
            v19 = rd::<u32>(fr.at(-0x500));
            v29 = rd::<u64>(fr.at(0x8));
            pc_ = 37;
        }
        111 => {
            v29 = rd::<u64>(fr.at(0x8));
            pc_ = 113;
        }
        112 => {
            pc_ = 28;
        }
        113 => {
            pc_ = 27;
        }
        114 => {
            pc_ = 15;
        }
        115 => {
            pc_ = 116;
        }
        116 => {
            v13 = rd::<u64>(fr.at(0x8));
            pc_ = 13;
        }
        117 => {
            v70 = v21;
            pc_ = if (v70 != (0i32 as u32)) { 120 } else { 121 };
        }
        118 => {
            pc_ = 119;
        }
        119 => {
            v74 = v20;
            pc_ = if (v74 != (0i32 as u32)) { 129 } else { 130 };
        }
        120 => {
            let t155_ = (0i32 as u32); wr::<u32>(fr.at(-0x3d8), t155_);
            let t157_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x3d0), t157_);
            call!(0x63d3c0, fr.at(-0x3c8));
            let t159_ = (0x40000000i32 as u32); wr::<u32>(fr.at(-0x3bc), t159_);
            let t161_ = (0xfi32 as u16); wr::<u16>(fr.at(-0x3b8), t161_);
            call!(0x63ef50, fr.at(-0x3d8), v29);
            v10 = call!(0x9e0450, v10, rdx, fr.at(-0x3d8), v69.wrapping_add((0x238i32 as u64)), arg32(fr.at(-0x528), (v70) as u32));
            v71 = rd::<u64>(fr.at(-0x3d0));
            pc_ = if (v71 >= (0x20i32 as u64)) { 123 } else { 124 };
        }
        121 => {
            pc_ = 122;
        }
        122 => {
            pc_ = 119;
        }
        123 => {
            v72 = ((v71 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v73 = rd::<u32>(v72);
            let t163_ = v73.wrapping_sub((0x100i32 as u32)); wr::<u32>(v72, t163_);
            pc_ = if (v73 == (0x100i32 as u32)) { 126 } else { 127 };
        }
        124 => {
            pc_ = 125;
        }
        125 => {
            pc_ = 122;
        }
        126 => {
            v10 = call!(0x16046d0, (v71 & 0xffffffffffffffe0u64));
            pc_ = 128;
        }
        127 => {
            pc_ = 128;
        }
        128 => {
            pc_ = 125;
        }
        129 => {
            v75 = rd::<u8>(v29.wrapping_add(0x159));
            let t165_ = img(0x26b18d8); wr::<u64>(fr.at(-0x330), t165_);
            v10 = rd::<u64>(fr.at(0x20));
            let t167_ = v10; wr::<u64>(fr.at(-0x308), t167_);
            let t169_ = (9i32 as u32); wr::<u32>(fr.at(-0x328), t169_);
            let t171_ = (0i32 as u32); wr::<u32>(fr.at(-0x320), t171_);
            let t173_ = rdx; wr::<u64>(fr.at(-0x318), t173_);
            let t175_ = v74; wr::<u32>(fr.at(-0x310), t175_);
            pc_ = if (((v75 as i32) & 4i32) != 0i32) { 132 } else { 133 };
        }
        130 => {
            pc_ = 131;
        }
        131 => {
            pc_ = if (rd::<u64>(fr.at(-0x410)) == (0i32 as u64)) { 135 } else { 136 };
        }
        132 => {
            v10 = call!(0xa58ab0, v29.wrapping_add(0x148), fr.at(-0x330));
            pc_ = 134;
        }
        133 => {
            pc_ = 134;
        }
        134 => {
            pc_ = 131;
        }
        135 => {
            return v10;
        }
        136 => {
            pc_ = 137;
        }
        137 => {
            return call!(0x280220, rd::<u64>(fr.at(-0x410)), 0i32);
        }
        _ => unreachable!(),
    } }
});

port!(0xa8a990, f_a8a990(rcx: u64, rdx: u64, r8: u64, r9: u64) {
    let fr = Frame::exact(0x258);
    let entry3 = r9 as u64;
    let mut v13: u32 = 0;
    let mut v15: u64 = 0;
    let mut v28: u64 = 0;
    let mut v1: u32 = 0;
    let mut v2: u32 = 0;
    let mut v3: u64 = 0;
    let mut v4: u32 = 0;
    let mut v5: u32 = 0;
    let mut v6: u32 = 0;
    let mut v7: u8 = 0;
    let mut v8: u64 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u8 = 0;
    let mut v14: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u32 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v20: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u64 = 0;
    let mut v23: u64 = 0;
    let mut v24: u8 = 0;
    let mut v25: u8 = 0;
    let mut v26: u8 = 0;
    let mut v27: u64 = 0;
    let mut v29: u64 = 0;
    let mut v30: u64 = 0;
    let mut v31: u8 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u32 = 0;
    let mut v35: u32 = 0;
    let mut v36: u32 = 0;
    let mut v37: u8 = 0;
    let mut v38: u64 = 0;
    let mut v39: u64 = 0;
    let mut v40: u32 = 0;
    let t1_ = rdx; wr::<u64>(fr.at(0x10), t1_);
    call!(0x9b2d80, fr.at(-0x1f8), rdx, ((r8 & 0xffffffffffffff00u64) | (1i32 as u64)), entry3);
    v1 = (rd::<u32>(rcx.wrapping_add(0x224))).wrapping_sub(rd::<u32>(rcx.wrapping_add(0x230)));
    v2 = (rd::<u32>(rcx.wrapping_add(0x220))).wrapping_sub(rd::<u32>(rcx.wrapping_add(0x22c)));
    v3 = rd::<u64>(rdx.wrapping_add((8i32 as u64)));
    v4 = rd::<u32>(rdx.wrapping_add((0x74i32 as u64)));
    v5 = rd::<u32>(img(0x2f71490));
    let t3_ = rdx.wrapping_add((0x84i32 as u64)); wr::<u64>((fr.at(-0x1a8)).wrapping_add(0x10), t3_);
    v6 = rd::<u32>(rdx.wrapping_add((0x84i32 as u64)));
    let t5_ = v3; wr::<u64>((fr.at(-0x1f0)).wrapping_add(0x10), t5_);
    if (((v6 as i32) >= (v4 as i32)) && ((((rd::<u8>(rcx.wrapping_add(0x39))) as i32) & 6i32) != 0i32)) {
        v5 = ((((if ((v2 as i32) > 0i32) { v2 } else { (0i32 as u32) })).wrapping_add((if ((v1 as i32) > 0i32) { v1 } else { (0i32 as u32) }))).wrapping_sub(v4)).wrapping_add(v6);
    }
    v7 = rd::<u8>(rcx.wrapping_add(0x39));
    v8 = call!(0x201a3a0, rcx.wrapping_add((((((if (((v7 as i32) & 0x40i32) == 0i32) { 0x18i32 } else { 0x20i32 })) as u32)) as u64)), fr.at(-0xb8), v6);
    let t7_ = (0i32 as u64); wr::<u64>(fr.at(-0x1f0), t7_);
    call!(0x6344a0, fr.at(-0x1f0), v8);
    v9 = v5;
    v10 = call!(0x1b7aa10, fr.at(-0xa8), fr.at(-0x1f0), fr.at(-0x1f8), (((v7 as i32) & 6i32) != 0i32), arg32(fr.at(-0x238), (rd::<u32>(rdx.wrapping_add((0x90i32 as u64)))) as u32), arg32(fr.at(-0x230), (v9) as u32));
    call!(0x1aba6d0, rd::<u64>(rcx.wrapping_add(0x210)), v10);
    call!(0x9b2ea0, fr.at(-0x68));
    call!(0x1b7b740, fr.at(-0xa8));
    v11 = rd::<u64>(fr.at(-0x1f0));
    if (v11 != (0i32 as u64)) {
        callp!(u64; rd::<u64>((rd::<u64>(v11)).wrapping_add((0x18i32 as u64))), v11);
    }
    let t9_ = rd::<u32>(rcx.wrapping_add(0x10)); wr::<u32>(fr.at(0x8), t9_);
    v12 = (((((rd::<u8>(rdx.wrapping_add((0x30i32 as u64)))) as i32)).wrapping_shr(6)) as u8);
    let t11_ = rdx.wrapping_add((0x10i32 as u64)); wr::<u64>((fr.at(-0x1f0)).wrapping_add(0x8), t11_);
    if (((v12 as i32) & 1i32) == 0i32) {
        v13 = (0i32 as u32);
    } else {
        v13 = rd::<u32>(rdx.wrapping_add((0x10i32 as u64)));
    }
    v14 = ((rd::<u32>(rdx.wrapping_add((0x78i32 as u64)))) as u64);
    let t13_ = v13; wr::<u32>(fr.at(0x18), t13_);
    let t15_ = rdx.wrapping_add((0x78i32 as u64)); wr::<u64>((fr.at(-0x1a8)).wrapping_add(0x8), t15_);
    call!(0x81ce30, img(0x2f39e70), fr.at(0x18), fr.at(0x8), v14);
    let t17_ = rd::<u128>(img(0x2665550)); wr::<u128>((fr.at(-0x188)).wrapping_add(0x10), t17_);
    let t19_ = img(0x26ad3f8); wr::<u64>(fr.at(-0x188), t19_);
    let t23_ = { let t21_ = (0i32 as u64); let t22_ = (fr.at(-0x188)).wrapping_add(0x20); wr::<u64>(t22_, t21_); t21_ }; wr::<u64>((fr.at(-0x188)).wrapping_add(0x8), t23_);
    let t25_ = 0xffffffffu32; wr::<u32>((fr.at(-0x188)).wrapping_add(0x28), t25_);
    let t35_ = { let t33_ = { let t31_ = { let t29_ = { let t27_ = (0i32 as u64); let t28_ = (fr.at(-0x188)).wrapping_add(0x4c); wr::<u64>(t28_, t27_); t27_ }; let t30_ = (fr.at(-0x188)).wrapping_add(0x44); wr::<u64>(t30_, t29_); t29_ }; let t32_ = (fr.at(-0x188)).wrapping_add(0x3c); wr::<u64>(t32_, t31_); t31_ }; let t34_ = (fr.at(-0x188)).wrapping_add(0x34); wr::<u64>(t34_, t33_); t33_ }; wr::<u64>((fr.at(-0x188)).wrapping_add(0x2c), t35_);
    let t37_ = (0x10i32 as u64); wr::<u64>((fr.at(-0x188)).wrapping_add(0x58), t37_);
    call!(0x63d3c0, fr.at(-0x128));
    let t39_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0x128)).wrapping_add(0xc), t39_);
    let t41_ = (0xfi32 as u16); wr::<u16>((fr.at(-0x128)).wrapping_add(0x10), t41_);
    let t43_ = (0i32 as u128); wr::<u128>((fr.at(-0x128)).wrapping_add(0x30), t43_);
    let t45_ = (0i32 as u8); wr::<u8>((fr.at(-0x128)).wrapping_add(0x12), t45_);
    let t47_ = 0xffffffffffffffffu64; wr::<u64>((fr.at(-0x128)).wrapping_add(0x18), t47_);
    let t49_ = (0i32 as u32); wr::<u32>((fr.at(-0x128)).wrapping_add(0x20), t49_);
    let t53_ = { let t51_ = (0i32 as u64); let t52_ = (fr.at(-0x128)).wrapping_add(0x40); wr::<u64>(t52_, t51_); t51_ }; wr::<u64>((fr.at(-0x128)).wrapping_add(0x24), t53_);
    call!(0xade2a0, fr.at(-0x188), fr.at(-0x1f8));
    call!(0xade0a0, fr.at(-0x188), rcx, rdx);
    call!(0xadd520, fr.at(-0x188));
    if ((((rd::<u8>(rcx.wrapping_add(0x39))) as i32) & 6i32) != 0i32) {
        if (((((rd::<u8>(((rd::<u64>(rcx.wrapping_add((((if ((((rd::<u8>(rcx.wrapping_add(0x3a))) as i32) & 4i32) == 0i32) { 0x18i32 } else { 0x20i32 })) as u64))) & 0xffffffffffffffe0u64)).wrapping_add((0xe0i32 as u64)))) as i32) & 2i32) != 0i32) || ((((rd::<u8>(rcx.wrapping_add(0x3c))) as i32) & 4i32) != 0i32)) {
            v15 = rdx.wrapping_add((0x10i32 as u64));
        } else {
            v16 = (rd::<u64>(fr.at(-0x1f8)) & 0xfffffffffffffffeu64);
            v17 = ((((rd::<u8>(v16.wrapping_add((0x193i32 as u64)))) as i8)) as u32);
            v18 = rd::<u64>((rd::<u64>(((rd::<u64>(v3) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v3)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
            let t55_ = rd::<u32>(rcx.wrapping_add(0x10)); wr::<u32>(fr.at(0x20), t55_);
            v19 = call!(0x201f680, rd::<u64>((fr.at(-0x1f0)).wrapping_add(0x10)), fr.at(-0xb0));
            v20 = call!(0xa1e370, v16, fr.at(-0x1b0), 0xci32, 0i32);
            v21 = call!(0xa1e370, v16, fr.at(-0x1ac), 0xbi32, 0i32);
            v22 = call!(0xa1e370, v16, fr.at(-0x1a8), 0xai32, 0i32);
            v23 = rd::<u64>(fr.at(0x10));
            call!(0xaddf50, fr.at(0x20), rd::<u32>(v18.wrapping_add(0x3c0)), rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x10)), rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x8)), arg64(fr.at(-0x238), (v23.wrapping_add((0x88i32 as u64))) as u64), arg64(fr.at(-0x230), (v23.wrapping_add((0x8ci32 as u64))) as u64), arg64(fr.at(-0x228), (v22) as u64), arg64(fr.at(-0x220), (v21) as u64), arg64(fr.at(-0x218), (v20) as u64), arg64(fr.at(-0x210), (rd::<u64>((fr.at(-0x1f0)).wrapping_add(0x8))) as u64), arg32(fr.at(-0x208), (v17) as u32), arg64(fr.at(-0x200), (v19) as u64));
            let t57_ = (((((rd::<u8>(rcx.wrapping_add(0x3c))) as i32) | 4i32)) as u8); wr::<u8>(rcx.wrapping_add(0x3c), t57_);
            v15 = rd::<u64>((fr.at(-0x1f0)).wrapping_add(0x8));
            v3 = rd::<u64>((fr.at(-0x1f0)).wrapping_add(0x10));
        }
        if (((((rd::<u8>(rcx.wrapping_add(0x148))) as i32) & 0x10i32) == 0i32) && (((((rd::<u8>(((rd::<u64>(rcx.wrapping_add((((if ((((rd::<u8>(rcx.wrapping_add(0x3a))) as i32) & 4i32) == 0i32) { 0x18i32 } else { 0x20i32 })) as u64))) & 0xffffffffffffffe0u64)).wrapping_add((0xdei32 as u64)))) as i8)) as i32) < 0i32)) {
            v24 = ((((rd::<u32>((rd::<u64>((rd::<u64>(((rd::<u64>(v3) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v3)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x1aci32 as u64)))).wrapping_shr(4) ^ (0xffi32 as u32))) as u8);
            if (((v24 as i32) & 1i32) != 0i32) {
                v25 = ((call!(0x63d5c0, (rd::<u64>(((rd::<u64>(fr.at(-0x1f8)) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8);
                v26 = ((call!(0xa27800, rcx, 0i32, v25, 0i32)) as u8);
                v27 = v15.wrapping_add((0x20i32 as u64));
                if (((((((((rd::<u8>(v27)) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) {
                    v28 = (0i32 as u64);
                } else {
                    v28 = call!(0x63f2d0, v15);
                }
                let t59_ = rd::<u32>(v15); wr::<u32>(fr.at(-0x1d8), t59_);
                call!(0x645c50, fr.at(-0x1d0), v15.wrapping_add((8i32 as u64)));
                let t61_ = rd::<u16>(v27); wr::<u16>((fr.at(-0x1d0)).wrapping_add(0x18), t61_);
                let t63_ = rd::<u8>(v15.wrapping_add((0x22i32 as u64))); wr::<u8>((fr.at(-0x1d0)).wrapping_add(0x1a), t63_);
                if ((v28 != (0i32 as u64)) && ((((rd::<u8>(v28.wrapping_add((0x39i32 as u64)))) as i32) & 6i32) == 0i32)) {
                    call!(0x63ef50, fr.at(-0x1d8), call!(0xa883b0, v28));
                    if (((((((((((rd::<u16>((fr.at(-0x1d0)).wrapping_add(0x18))) as u8)) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) {
                        v28 = (0i32 as u64);
                    } else {
                        v28 = call!(0x63f2d0, fr.at(-0x1d8));
                    }
                }
                v29 = (rd::<u64>(fr.at(-0x1f8)) & 0xfffffffffffffffeu64);
                if (fr.at(-0x1d8) != v29.wrapping_add((0x148i32 as u64))) {
                    let t65_ = rd::<u32>(fr.at(-0x1d8)); wr::<u32>(v29.wrapping_add((0x148i32 as u64)), t65_);
                    call!(0x6474b0, v29.wrapping_add((0x150i32 as u64)), fr.at(-0x1d0));
                    let t67_ = rd::<u16>((fr.at(-0x1d0)).wrapping_add(0x18)); wr::<u16>(v29.wrapping_add((0x168i32 as u64)), t67_);
                    let t69_ = rd::<u8>((fr.at(-0x1d0)).wrapping_add(0x1a)); wr::<u8>(v29.wrapping_add((0x16ai32 as u64)), t69_);
                }
                if (v28 != (0i32 as u64)) {
                    if ((v26 as i32) == 0i32) {
                        call!(0xa88460, v28);
                    }
                    let t71_ = (0xfi32 as u32); wr::<u32>((fr.at(-0xd8)).wrapping_add(0x8), t71_);
                    let t73_ = img(0x26b18e8); wr::<u64>(fr.at(-0xd8), t73_);
                    v30 = v28.wrapping_add((0x148i32 as u64));
                    let t75_ = rcx; wr::<u64>((fr.at(-0xd8)).wrapping_add(0x10), t75_);
                    v31 = rd::<u8>(v28.wrapping_add((0x15ai32 as u64)));
                    let t77_ = rd::<u64>(((rd::<u64>(fr.at(-0x1f8)) & 0xfffffffffffffffeu64)).wrapping_add((0x1a0i32 as u64))); wr::<u64>((fr.at(-0xd8)).wrapping_add(0x18), t77_);
                    if (((v31 as i32) & 1i32) != 0i32) {
                        call!(0xa58ab0, v30, fr.at(-0xd8));
                    }
                }
                if ((v26 as i32) == 0i32) {
                    call!(0xa1da10, (rd::<u64>(fr.at(-0x1f8)) & 0xfffffffffffffffeu64));
                }
                v32 = rd::<u64>(fr.at(-0x1d0));
                if (v32 >= (0x20i32 as u64)) {
                    v33 = ((v32 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                    v34 = rd::<u32>(v33);
                    let t79_ = v34.wrapping_sub((0x100i32 as u32)); wr::<u32>(v33, t79_);
                    if (v34 == (0x100i32 as u32)) {
                        call!(0x16046d0, (v32 & 0xffffffffffffffe0u64));
                    }
                }
            }
        }
    } else {
        v35 = ((rd::<u8>(v3)) as u32);
        let t81_ = rd::<u32>(img(0x2f71480)); wr::<u32>(fr.at(0x10), t81_);
        v36 = rd::<u32>((rd::<u64>((rd::<u64>(((rd::<u64>(v3) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((v35 & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((8i32 as u64)));
        v37 = (((v36.wrapping_shr(1) & (1i32 as u32))) as u8);
        call!(0x9b8fc0, rcx, rdx.wrapping_add((0x10i32 as u64)), 2i32, (((v36 & (1i32 as u32))) as u8), arg8(fr.at(-0x238), (v37) as u8), arg64(fr.at(-0x230), (fr.at(0x10)) as u64));
    }
    v38 = rd::<u64>((fr.at(-0x188)).wrapping_add(0x58));
    if (v38 >= (0x20i32 as u64)) {
        v39 = ((v38 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
        v40 = rd::<u32>(v39);
        let t83_ = v40.wrapping_sub((0x100i32 as u32)); wr::<u32>(v39, t83_);
        if (v40.wrapping_sub((0x100i32 as u32)) == (0i32 as u32)) {
            call!(0x16046d0, (v38 & 0xffffffffffffffe0u64));
        }
    }
    call!(0xad7d90, fr.at(-0x188));
    call!(0x9b2ea0, fr.at(-0x1f8));
});

port!(0xb32e50, f_b32e50(rcx: u64) -> u64 {
    let fr = Frame::exact(0x288);
    let mut v18: u8 = 0;
    let mut v45: u8 = 0;
    let mut v65: u8 = 0;
    let mut v46: u32 = 0;
    let mut v3: u64 = 0;
    let mut v8: u64 = 0;
    let mut v11: u64 = 0;
    let mut v17: u64 = 0;
    let mut v31: u64 = 0;
    let mut v51: u64 = 0;
    let mut v52: u64 = 0;
    let mut v43: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v4: u32 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u64 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u64 = 0;
    let mut v14: u32 = 0;
    let mut v15: u8 = 0;
    let mut v19: u32 = 0;
    let mut v20: u32 = 0;
    let mut v21: u64 = 0;
    let mut v22: u64 = 0;
    let mut v23: u64 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u32 = 0;
    let mut v27: u32 = 0;
    let mut v16: u32 = 0;
    let mut v28: u32 = 0;
    let mut v29: u64 = 0;
    let mut v30: u64 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u32 = 0;
    let mut v35: u32 = 0;
    let mut v36: u32 = 0;
    let mut v37: u64 = 0;
    let mut v38: u64 = 0;
    let mut v39: u32 = 0;
    let mut v40: u32 = 0;
    let mut v41: u32 = 0;
    let mut v42: u64 = 0;
    let mut v44: u8 = 0;
    let mut v47: u64 = 0;
    let mut v48: u64 = 0;
    let mut v49: u64 = 0;
    let mut v50: u32 = 0;
    let mut v53: u64 = 0;
    let mut v54: u64 = 0;
    let mut v55: u64 = 0;
    let mut v56: u64 = 0;
    let mut v57: u64 = 0;
    let mut v58: u32 = 0;
    let mut v59: u64 = 0;
    let mut v60: u64 = 0;
    let mut v61: u64 = 0;
    let mut v62: u32 = 0;
    let mut v63: u64 = 0;
    let mut v64: u64 = 0;
    let mut v66: u64 = 0;
    let mut v67: u64 = 0;
    let mut v68: u32 = 0;
    let mut v69: u32 = 0;
    let mut v70: u64 = 0;
    let mut v71: u64 = 0;
    let mut v72: u32 = 0;
    let mut v73: i32 = 0;
    let mut v74: bool = false;
    let mut v75: u32 = 0;
    let mut v76: u32 = 0;
    let mut v77: u32 = 0;
    let mut v78: u32 = 0;
    let mut v79: u64 = 0;
    let mut v80: u32 = 0;
    let mut v81: u32 = 0;
    let mut v82: u32 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            v1 = (rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64);
            v2 = call!(0x828fd0, (rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64), v1.wrapping_add((0x130i32 as u64)));
            pc_ = if (v2 == (0i32 as u64)) { 1 } else { 2 };
        }
        1 => {
            v3 = (0i32 as u64);
            pc_ = 3;
        }
        2 => {
            v4 = ((call!(0x8298c0, rd::<u32>(v1.wrapping_add((0x138i32 as u64))))) as u32);
            v3 = call!(0xa23e80, v2, v4);
            pc_ = 3;
        }
        3 => {
            v5 = (rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64);
            v6 = (rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64);
            let t1_ = v3; wr::<u64>(fr.at(-0x230), t1_);
            v7 = call!(0x828fd0, v6, v5.wrapping_add((0x140i32 as u64)));
            pc_ = if (v7 == (0i32 as u64)) { 4 } else { 5 };
        }
        4 => {
            v8 = (0i32 as u64);
            pc_ = 6;
        }
        5 => {
            v9 = ((call!(0x8298c0, rd::<u32>(v5.wrapping_add((0x148i32 as u64))))) as u32);
            v7 = call!(0xa23e80, v7, v9);
            v8 = v7;
            pc_ = 6;
        }
        6 => {
            pc_ = if ((v3 == (0i32 as u64)) || (v8 == (0i32 as u64))) { 7 } else { 8 };
        }
        7 => {
            return ((v7 & 0xffffffffffffff00u64) | (1i32 as u64));
        }
        8 => {
            pc_ = 9;
        }
        9 => {
            v10 = rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)));
            pc_ = if (((rd::<u8>(img(0x35c8cd9))) as i32) != 0i32) { 10 } else { 11 };
        }
        10 => {
            v11 = call!(0x9d4d50, rd::<u8>(v10.wrapping_add(0x13c)), 0i32);
            pc_ = 12;
        }
        11 => {
            v11 = (0i32 as u64);
            pc_ = 12;
        }
        12 => {
            let t3_ = v11; wr::<u64>(fr.at(-0x228), t3_);
            v12 = call!(0x9bad60, v3);
            v7 = call!(0x9bad60, v8);
            let t5_ = v7; wr::<u64>(fr.at(-0x210), t5_);
            pc_ = if (((v11 == (0i32 as u64)) || (v12 == (0i32 as u64))) || (v7 == (0i32 as u64))) { 13 } else { 14 };
        }
        13 => {
            return ((v7 & 0xffffffffffffff00u64) | (1i32 as u64));
        }
        14 => {
            pc_ = 15;
        }
        15 => {
            v13 = (rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64);
            v14 = rd::<u32>(v13.wrapping_add(0x16c));
            let t7_ = rd::<u32>(v13.wrapping_add(0x168)); wr::<u32>((fr.at(-0x23c)).wrapping_add(0x8), t7_);
            let t9_ = v14; wr::<u32>((fr.at(-0x248)).wrapping_add(0x4), t9_);
            let t11_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x220), t11_);
            v15 = ((call!(0xb32150, rcx.wrapping_add(0x20), v8, fr.at(0x18), fr.at(-0x220))) as u8);
            let t13_ = v15; wr::<u8>((fr.at(0x18)).wrapping_add(0x8), t13_);
            let t15_ = (0i32 as u64); wr::<u64>((fr.at(-0x208)).wrapping_add(0x8), t15_);
            pc_ = if ((v15 as i32) != 0i32) { 16 } else { 17 };
        }
        16 => {
            pc_ = if (((rd::<u8>(fr.at(0x18))) as i32) != 0i32) { 19 } else { 20 };
        }
        17 => {
            pc_ = 18;
        }
        18 => {
            v16 = rd::<u32>(call!(0xaaa720, v8, fr.at(-0xc4), v14));
            v17 = ((v16.wrapping_sub(rd::<u32>(call!(0xaac060, v8, fr.at(-0xc0), v14)))) as u64);
            pc_ = 25;
        }
        19 => {
            v19 = rd::<u32>(((rd::<u64>(fr.at(-0x220)) & 0xffffffffffffffe0u64)).wrapping_add((0x204i32 as u64)));
            v20 = (rd::<u32>(call!(0xa3f500, v8, fr.at(-0xc8), fr.at(-0x220)))).wrapping_mul(v19);
            v17 = (v20 as u64);
            call!(0xa1e580, (rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64), fr.at(-0x208), 0i32);
            v21 = (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(rcx.wrapping_add(0x20))) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x188i32 as u64));
            v22 = call!(0xa57760, v8.wrapping_add((0x148i32 as u64)), v21, fr.at(-0x208), v8);
            let t17_ = v22; wr::<u64>((fr.at(-0x208)).wrapping_add(0x8), t17_);
            pc_ = if (v22 != (0i32 as u64)) { 22 } else { 23 };
        }
        20 => {
            pc_ = 21;
        }
        21 => {
            v18 = ((((v12 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            pc_ = 26;
        }
        22 => {
            v23 = rd::<u64>(v22);
            let t19_ = (0x1ai32 as u32); wr::<u32>(fr.at(-0x1f8), t19_);
            let t21_ = (0i32 as u8); wr::<u8>((fr.at(-0x1f8)).wrapping_add(0x4), t21_);
            let t25_ = { let t23_ = (0i32 as u32); let t24_ = (fr.at(-0x1f8)).wrapping_add(0xc); wr::<u32>(t24_, t23_); t23_ }; wr::<u32>((fr.at(-0x1f8)).wrapping_add(0x8), t25_);
            callp!(u64; rd::<u64>(v23.wrapping_add(0x160)), v22, fr.at(-0x1f8), v23);
            v17 = ((v20.wrapping_sub(rd::<u32>((fr.at(-0x1f8)).wrapping_add(0x8)))) as u64);
            pc_ = 24;
        }
        23 => {
            pc_ = 24;
        }
        24 => {
            call!(0x9b2ea0, fr.at(-0x208));
            pc_ = 25;
        }
        25 => {
            v28 = (v17 as u32);
            let t29_ = v28; wr::<u32>((fr.at(-0x248)).wrapping_add(0x8), t29_);
            let t31_ = (0xfi32 as u32); wr::<u32>(fr.at(-0x148), t31_);
            let t33_ = (0i32 as u8); wr::<u8>((fr.at(-0x148)).wrapping_add(0x4), t33_);
            let t39_ = { let t37_ = (({ let t35_ = (0i32 as u64); let t36_ = (fr.at(-0x148)).wrapping_add(0x78); wr::<u64>(t36_, t35_); t35_ }) as u32); let t38_ = (fr.at(-0x148)).wrapping_add(0x68); wr::<u32>(t38_, t37_); t37_ }; wr::<u32>((fr.at(-0x148)).wrapping_add(0x64), t39_);
            let t41_ = (0i32 as u32); wr::<u32>((fr.at(-0x148)).wrapping_add(0x70), t41_);
            let t53_ = { let t51_ = { let t49_ = { let t47_ = { let t45_ = { let t43_ = (0i32 as u64); let t44_ = (fr.at(-0x148)).wrapping_add(0x5c); wr::<u64>(t44_, t43_); t43_ }; let t46_ = (fr.at(-0x148)).wrapping_add(0x50); wr::<u64>(t46_, t45_); t45_ }; let t48_ = (fr.at(-0x148)).wrapping_add(0x44); wr::<u64>(t48_, t47_); t47_ }; let t50_ = (fr.at(-0x148)).wrapping_add(0x38); wr::<u64>(t50_, t49_); t49_ }; let t52_ = (fr.at(-0x148)).wrapping_add(0x2c); wr::<u64>(t52_, t51_); t51_ }; wr::<u64>((fr.at(-0x148)).wrapping_add(0x20), t53_);
            let t65_ = { let t63_ = { let t61_ = { let t59_ = { let t57_ = { let t55_ = (0i32 as u32); let t56_ = fr.at(-0x23c); wr::<u32>(t56_, t55_); t55_ }; let t58_ = (fr.at(-0x148)).wrapping_add(0x58); wr::<u32>(t58_, t57_); t57_ }; let t60_ = (fr.at(-0x148)).wrapping_add(0x4c); wr::<u32>(t60_, t59_); t59_ }; let t62_ = (fr.at(-0x148)).wrapping_add(0x40); wr::<u32>(t62_, t61_); t61_ }; let t64_ = (fr.at(-0x148)).wrapping_add(0x34); wr::<u32>(t64_, t63_); t63_ }; wr::<u32>((fr.at(-0x148)).wrapping_add(0x28), t65_);
            let t67_ = (0i32 as u8); wr::<u8>(fr.at(0x8), t67_);
            let t69_ = (0x10i32 as u32); wr::<u32>((fr.at(-0x148)).wrapping_add(0x74), t69_);
            let t81_ = { let t79_ = { let t77_ = { let t75_ = { let t73_ = { let t71_ = (0x1000i32 as u32); let t72_ = (fr.at(-0x148)).wrapping_add(0x1c); wr::<u32>(t72_, t71_); t71_ }; let t74_ = (fr.at(-0x148)).wrapping_add(0x10); wr::<u32>(t74_, t73_); t73_ }; let t76_ = (fr.at(-0x148)).wrapping_add(0x18); wr::<u32>(t76_, t75_); t75_ }; let t78_ = (fr.at(-0x148)).wrapping_add(0xc); wr::<u32>(t78_, t77_); t77_ }; let t80_ = (fr.at(-0x148)).wrapping_add(0x14); wr::<u32>(t80_, t79_); t79_ }; wr::<u32>((fr.at(-0x148)).wrapping_add(0x8), t81_);
            call!(0xb31b10, rcx.wrapping_add(0x20), rcx.wrapping_add(0x18), fr.at(-0x148), fr.at(-0x23c), arg64(fr.at(-0x268), (fr.at(0x8)) as u64));
            pc_ = if (((rd::<u8>(fr.at(0x8))) as i32) != 0i32) { 33 } else { 34 };
        }
        26 => {
            v24 = rd::<u64>(fr.at(-0x220));
            pc_ = if (v24 >= (0x20i32 as u64)) { 27 } else { 28 };
        }
        27 => {
            v25 = ((v24 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v26 = rd::<u32>(v25);
            let t27_ = v26.wrapping_sub((0x100i32 as u32)); wr::<u32>(v25, t27_);
            v27 = v26.wrapping_sub((0x100i32 as u32));
            pc_ = if (v27 == (0i32 as u32)) { 30 } else { 31 };
        }
        28 => {
            pc_ = 29;
        }
        29 => {
            return (v18 as u64);
        }
        30 => {
            call!(0x16046d0, (v24 & 0xffffffffffffffe0u64), v27);
            pc_ = 32;
        }
        31 => {
            pc_ = 32;
        }
        32 => {
            pc_ = 29;
        }
        33 => {
            v29 = ((rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64)).wrapping_add((4i32 as u64));
            let t83_ = (((((rd::<u16>(v29)) as i32) | 0x200i32)) as u16); wr::<u16>(v29, t83_);
            pc_ = 35;
        }
        34 => {
            pc_ = 35;
        }
        35 => {
            v30 = ((((rd::<u32>((fr.at(-0x148)).wrapping_add(0x68))) as u64)).wrapping_shl(4)).wrapping_add(rd::<u64>((fr.at(-0x148)).wrapping_add(0x78)));
            let t85_ = (0i32 as u8); wr::<u8>((fr.at(0x8)).wrapping_add(0x8), t85_);
            pc_ = if (rd::<u64>((fr.at(-0x148)).wrapping_add(0x78)) != v30) { 36 } else { 37 };
        }
        36 => {
            v31 = (rd::<u64>((fr.at(-0x148)).wrapping_add(0x78))).wrapping_add((8i32 as u64));
            pc_ = 39;
        }
        37 => {
            pc_ = 38;
        }
        38 => {
            v38 = call!(0xa88bb0, v8, fr.at(-0xbc), rcx.wrapping_add(0x18), v3, arg32(fr.at(-0x268), (0i32) as u32), arg32(fr.at(-0x260), (rd::<u32>((fr.at(-0x248)).wrapping_add(0x4))) as u32), arg32(fr.at(-0x258), (rd::<u32>(fr.at(-0x23c))) as u32));
            v39 = rd::<u32>(img(0x3635114));
            v40 = rd::<u32>(v38);
            let t91_ = v40; wr::<u32>(fr.at(-0x23c), t91_);
            v41 = (if ((v28 as i32) > (v40 as i32)) { v40 } else { v28 });
            v42 = (v41 as u64);
            let t93_ = v41; wr::<u32>(fr.at(-0x248), t93_);
            let t95_ = (0i32 as u32); wr::<u32>((fr.at(-0x23c)).wrapping_add(0x4), t95_);
            pc_ = if ((v39 == 0xffffffffu32) || ((((((((rd::<u8>((((v39 as u64)).wrapping_shr(3)).wrapping_add(img(0x3635148)))) as i32) & ((((((1i32 as u32)).wrapping_shl(((((((((v39 & (7i32 as u32))) as u8)) as i32) & 0x1fi32)) as u32))) as u8)) as i32))) as u8)) as i32) != 0i32)) { 54 } else { 55 };
        }
        39 => {
            pc_ = if true { 40 } else { 41 };
        }
        40 => {
            v32 = call!(0xa963e0, v31.wrapping_sub((8i32 as u64)));
            pc_ = if (v32 != (0i32 as u64)) { 42 } else { 43 };
        }
        41 => {
            v3 = rd::<u64>(fr.at(-0x230));
            pc_ = 38;
        }
        42 => {
            v33 = rd::<u64>(v32);
            pc_ = if (((callp!(u64; rd::<u64>(v33.wrapping_add(0x140)), v32, v33)) as u32) == (3i32 as u32)) { 45 } else { 46 };
        }
        43 => {
            pc_ = 44;
        }
        44 => {
            pc_ = if (v31.wrapping_add((8i32 as u64)) == v30) { 51 } else { 52 };
        }
        45 => {
            v34 = rd::<u32>(v31.wrapping_add((4i32 as u64)));
            v35 = v28.wrapping_sub(v34);
            pc_ = if ((v35 as i32) > 0i32) { 48 } else { 49 };
        }
        46 => {
            pc_ = 47;
        }
        47 => {
            pc_ = 44;
        }
        48 => {
            v36 = (rd::<u32>(v31)).wrapping_sub(v34);
            let t87_ = (1i32 as u8); wr::<u8>((fr.at(0x8)).wrapping_add(0x8), t87_);
            v37 = (v32.wrapping_add((((rd::<u8>(v31.wrapping_sub((4i32 as u64)))) as u64)).wrapping_mul((4i32 as u64)))).wrapping_add((0x104i32 as u64));
            let t89_ = (rd::<u32>(v37)).wrapping_add((if ((v35 as i32) < (v36 as i32)) { v35 } else { v36 })); wr::<u32>(v37, t89_);
            pc_ = 50;
        }
        49 => {
            pc_ = 50;
        }
        50 => {
            pc_ = 47;
        }
        51 => {
            pc_ = 41;
        }
        52 => {
            pc_ = 53;
        }
        53 => {
            v31 = v31.wrapping_add((0x10i32 as u64));
            pc_ = 39;
        }
        54 => {
            v43 = rd::<u64>(fr.at(-0x230));
            v44 = rd::<u8>(v43.wrapping_add(0x44));
            pc_ = if ((v44 as i32) == 0x10i32) { 57 } else { 58 };
        }
        55 => {
            pc_ = 63;
        }
        56 => {
            pc_ = 64;
        }
        57 => {
            v45 = (((((v44 as u64) & 0xffffffffffffff00u64) | (((rd::<u32>(img(0x3635164)) != (0i32 as u32))) as u64))) as u8);
            pc_ = 59;
        }
        58 => {
            v45 = ((((((rd::<u32>(img(0x3635164))) as u64) & 0xffffffffffffff00u64) | ((((((rd::<u32>(img(0x3635164))).wrapping_shr(((v44 as u32) & (0x1fi32 as u32))) & (1i32 as u32))) as u8)) as u64))) as u8);
            pc_ = 59;
        }
        59 => {
            pc_ = if ((v45 as i32) == 0i32) { 60 } else { 61 };
        }
        60 => {
            pc_ = 63;
        }
        61 => {
            pc_ = 62;
        }
        62 => {
            v46 = (0i32 as u32);
            pc_ = 56;
        }
        63 => {
            v69 = rd::<u32>((rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(rcx.wrapping_add(0x20))) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x13ci32 as u64)));
            v70 = (((v69 ^ 0x80000000u32)) as u64);
            v71 = (((((((((v42 as i32)) as u64)).wrapping_mul(v70.wrapping_sub((0x80000000u32 as u64)))) as i64)).wrapping_shr(12)) as u64);
            v72 = (v71 as u32);
            v73 = (v72 as i32);
            v74 = (((v70.wrapping_sub((0x80000000u32 as u64))) as u32) == (0i32 as u32));
            pc_ = if (!v74 && (v41 != (0i32 as u32))) { 107 } else { 108 };
        }
        64 => {
            call!(0x9dfea0, rd::<u64>(fr.at(-0x210)), (rd::<u32>((fr.at(-0x248)).wrapping_add(0x4))).wrapping_add((0x21i32 as u32)), v42, v39);
            call!(0x9dfea0, rd::<u64>(fr.at(-0x228)), (rd::<u32>((fr.at(-0x23c)).wrapping_add(0x8))).wrapping_add((0x24i32 as u32)), v46);
            v47 = (rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64);
            let t97_ = (0i32 as u32); wr::<u32>(fr.at(-0xa0), t97_);
            let t99_ = (0x10i32 as u64); wr::<u64>((fr.at(-0xa0)).wrapping_add(0x8), t99_);
            call!(0x63d3c0, fr.at(-0x90));
            let t101_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0x90)).wrapping_add(0xc), t101_);
            let t103_ = (0xfi32 as u16); wr::<u16>((fr.at(-0x90)).wrapping_add(0x10), t103_);
            call!(0x63ef50, fr.at(-0xa0), v8);
            call!(0x9e0450, rd::<u64>(fr.at(-0x228)), rcx.wrapping_add(0x18), fr.at(-0xa0), v47.wrapping_add((0x170i32 as u64)), arg32(fr.at(-0x268), (rd::<u32>(fr.at(-0x248))) as u32));
            v48 = rd::<u64>((fr.at(-0xa0)).wrapping_add(0x8));
            pc_ = if (v48 >= (0x20i32 as u64)) { 65 } else { 66 };
        }
        65 => {
            v49 = ((v48 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v50 = rd::<u32>(v49);
            let t105_ = v50.wrapping_sub((0x100i32 as u32)); wr::<u32>(v49, t105_);
            pc_ = if (v50 == (0x100i32 as u32)) { 68 } else { 69 };
        }
        66 => {
            pc_ = 67;
        }
        67 => {
            pc_ = if (((rd::<u8>((fr.at(0x18)).wrapping_add(0x8))) as i32) == 0i32) { 71 } else { 72 };
        }
        68 => {
            call!(0x16046d0, (v48 & 0xffffffffffffffe0u64));
            pc_ = 70;
        }
        69 => {
            pc_ = 70;
        }
        70 => {
            v46 = rd::<u32>((fr.at(-0x23c)).wrapping_add(0x4));
            v17 = ((rd::<u32>((fr.at(-0x248)).wrapping_add(0x8))) as u64);
            pc_ = 67;
        }
        71 => {
            v51 = call!(0xaa8640, v8, fr.at(-0x228), rd::<u32>((fr.at(-0x248)).wrapping_add(0x4)), fr.at(-0x248), arg64(fr.at(-0x268), (0i32) as u64), arg64(fr.at(-0x260), (0i32) as u64));
            v52 = ((rd::<u32>(v51)) as u64);
            pc_ = 73;
        }
        72 => {
            pc_ = if (rd::<u64>((fr.at(-0x208)).wrapping_add(0x8)) == (0i32 as u64)) { 74 } else { 75 };
        }
        73 => {
            call!(0xa1daf0, (rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64), rd::<u32>((fr.at(-0x248)).wrapping_add(0x4)), v52);
            v53 = (rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64);
            let t107_ = ((0i32 as u32)).wrapping_sub(v46); wr::<u32>(fr.at(-0x214), t107_);
            v54 = ((rd::<u32>(call!(0xaa8640, v43, fr.at(-0x230), rd::<u32>((fr.at(-0x23c)).wrapping_add(0x8)), fr.at(-0x214), arg64(fr.at(-0x268), (0i32) as u64), arg64(fr.at(-0x260), (0i32) as u64)))) as u64);
            call!(0xa1daf0, v53, rd::<u32>((fr.at(-0x23c)).wrapping_add(0x8)), v54);
            call!(0xa1d990, (rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64), rd::<u32>(fr.at(-0x248)), v54);
            pc_ = if (((((((((rd::<u16>(((rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64)).wrapping_add((4i32 as u64)))) as i32)).wrapping_shr(9)) as u16)) as i32) & 1i32) == 0i32) { 77 } else { 78 };
        }
        74 => {
            v52 = (0i32 as u64);
            pc_ = 76;
        }
        75 => {
            v51 = call!(0xc15570, rd::<u64>((fr.at(-0x208)).wrapping_add(0x8)), fr.at(-0x210), rd::<u32>(fr.at(-0x248)));
            v52 = ((rd::<u32>(v51)) as u64);
            pc_ = 76;
        }
        76 => {
            pc_ = 73;
        }
        77 => {
            v55 = ((rd::<u64>(rcx.wrapping_add(0x20)) & 0xffffffffffffffe0u64)).wrapping_add((0x1a0i32 as u64));
            pc_ = if (rd::<u32>(v55) != (0i32 as u32)) { 80 } else { 81 };
        }
        78 => {
            pc_ = 79;
        }
        79 => {
            let t111_ = rd::<u128>(img(0x2665550)); wr::<u128>((fr.at(-0x1e8)).wrapping_add(0x10), t111_);
            let t117_ = (({ let t115_ = { let t113_ = (0i32 as u32); let t114_ = (fr.at(-0x1e8)).wrapping_add(0x24); wr::<u32>(t114_, t113_); t113_ }; let t116_ = (fr.at(-0x1e8)).wrapping_add(0x20); wr::<u32>(t116_, t115_); t115_ }) as u64); wr::<u64>((fr.at(-0x1e8)).wrapping_add(0x8), t117_);
            let t119_ = img(0x26ad468); wr::<u64>(fr.at(-0x1e8), t119_);
            let t121_ = (0i32 as u32); wr::<u32>((fr.at(-0x1e8)).wrapping_add(0x28), t121_);
            let t123_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x1b8), t123_);
            call!(0x63d3c0, fr.at(-0x1b0));
            let t125_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0x1b0)).wrapping_add(0xc), t125_);
            let t127_ = (0xfi32 as u16); wr::<u16>((fr.at(-0x1b0)).wrapping_add(0x10), t127_);
            let t129_ = (0i32 as u8); wr::<u8>((fr.at(-0x1b0)).wrapping_add(0x12), t129_);
            let t131_ = 0xffffffffu32; wr::<u32>((fr.at(-0x1b0)).wrapping_add(0x18), t131_);
            let t137_ = (({ let t135_ = { let t133_ = (0i32 as u8); let t134_ = (fr.at(-0x1b0)).wrapping_add(0x1f); wr::<u8>(t134_, t133_); t133_ }; let t136_ = (fr.at(-0x1b0)).wrapping_add(0x1e); wr::<u8>(t136_, t135_); t135_ }) as u16); wr::<u16>((fr.at(-0x1b0)).wrapping_add(0x1c), t137_);
            let t141_ = { let t139_ = (0i32 as u32); let t140_ = (fr.at(-0x1b0)).wrapping_add(0x24); wr::<u32>(t140_, t139_); t139_ }; wr::<u32>((fr.at(-0x1b0)).wrapping_add(0x20), t141_);
            let t143_ = (0i32 as u32); wr::<u32>((fr.at(-0x1b0)).wrapping_add(0x28), t143_);
            let t145_ = (0i32 as u64); wr::<u64>((fr.at(-0x1b0)).wrapping_add(0x30), t145_);
            let t147_ = (0i32 as u32); wr::<u32>(fr.at(-0x178), t147_);
            let t149_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x170), t149_);
            call!(0x63d3c0, fr.at(-0x168));
            let t151_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0x168)).wrapping_add(0xc), t151_);
            let t153_ = (0xfi32 as u16); wr::<u16>((fr.at(-0x168)).wrapping_add(0x10), t153_);
            call!(0x63ef50, fr.at(-0x178), v43);
            let t155_ = rd::<u32>(fr.at(-0x178)); wr::<u32>((fr.at(-0x1e8)).wrapping_add(0x28), t155_);
            call!(0x6474b0, fr.at(-0x1b8), fr.at(-0x170));
            v60 = rd::<u64>(fr.at(-0x170));
            let t157_ = rd::<u16>((fr.at(-0x168)).wrapping_add(0x10)); wr::<u16>((fr.at(-0x1b0)).wrapping_add(0x10), t157_);
            let t159_ = rd::<u8>((fr.at(-0x168)).wrapping_add(0x12)); wr::<u8>((fr.at(-0x1b0)).wrapping_add(0x12), t159_);
            pc_ = if (v60 >= (0x20i32 as u64)) { 89 } else { 90 };
        }
        80 => {
            call!(0xa24540, fr.at(-0xb8), rcx.wrapping_add(0x18));
            v56 = call!(0xa25bf0, fr.at(-0x70), v55, fr.at(-0xb8));
            v57 = rd::<u64>(fr.at(-0xb0));
            v58 = rd::<u32>(v56);
            pc_ = if (v57 != (0i32 as u64)) { 83 } else { 84 };
        }
        81 => {
            pc_ = 82;
        }
        82 => {
            pc_ = 79;
        }
        83 => {
            call!(0x646570, v57);
            call!(0x1a21c20, v57, 0x18i32);
            pc_ = 85;
        }
        84 => {
            pc_ = 85;
        }
        85 => {
            call!(0x9b30b0, fr.at(-0xb8), 0i32);
            call!(0x9b2ea0, fr.at(-0xb8));
            pc_ = if (v58 == (0i32 as u32)) { 86 } else { 87 };
        }
        86 => {
            v59 = ((rd::<u64>(rcx.wrapping_add(0x18)) & 0xfffffffffffffffeu64)).wrapping_add((4i32 as u64));
            let t109_ = (((((rd::<u16>(v59)) as i32) | 0x200i32)) as u16); wr::<u16>(v59, t109_);
            pc_ = 88;
        }
        87 => {
            pc_ = 88;
        }
        88 => {
            pc_ = 82;
        }
        89 => {
            v61 = ((v60 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v62 = rd::<u32>(v61);
            let t161_ = v62.wrapping_sub((0x100i32 as u32)); wr::<u32>(v61, t161_);
            pc_ = if (v62 == (0x100i32 as u32)) { 92 } else { 93 };
        }
        90 => {
            pc_ = 91;
        }
        91 => {
            v63 = rd::<u64>(rcx.wrapping_add(0x18));
            let t163_ = rd::<u32>(v8.wrapping_add((0x10i32 as u64))); wr::<u32>((fr.at(-0x1e8)).wrapping_add(0x24), t163_);
            let t165_ = rd::<u32>((fr.at(-0x248)).wrapping_add(0x4)); wr::<u32>((fr.at(-0x1b0)).wrapping_add(0x18), t165_);
            let t167_ = rd::<u32>(fr.at(-0x248)); wr::<u32>((fr.at(-0x1b0)).wrapping_add(0x20), t167_);
            call!(0xade3b0, fr.at(-0x1e8), (v63 & 0xfffffffffffffffeu64));
            v64 = call!(0x201f680, rcx.wrapping_add(0x20), fr.at(-0x78));
            let t169_ = rd::<u64>(v64); wr::<u64>((fr.at(-0x1b0)).wrapping_add(0x30), t169_);
            pc_ = if (((((rd::<u8>((fr.at(0x8)).wrapping_add(0x8))) as i32) == 0i32) || ((v17 as u32) == (0i32 as u32))) || (rd::<u32>(fr.at(-0x248)) != (0i32 as u32))) { 95 } else { 96 };
        }
        92 => {
            call!(0x16046d0, (v60 & 0xffffffffffffffe0u64));
            pc_ = 94;
        }
        93 => {
            pc_ = 94;
        }
        94 => {
            v17 = ((rd::<u32>((fr.at(-0x248)).wrapping_add(0x8))) as u64);
            pc_ = 91;
        }
        95 => {
            v65 = ((((v64 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 97;
        }
        96 => {
            v65 = ((((v64 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            pc_ = 97;
        }
        97 => {
            let t171_ = v65; wr::<u8>((fr.at(-0x1b0)).wrapping_add(0x1e), t171_);
            call!(0xadd570, fr.at(-0x1e8));
            v66 = rd::<u64>(fr.at(-0x1b8));
            v18 = ((((v17 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = if (v66 >= (0x20i32 as u64)) { 98 } else { 99 };
        }
        98 => {
            v67 = ((v66 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v68 = rd::<u32>(v67);
            let t173_ = v68.wrapping_sub((0x100i32 as u32)); wr::<u32>(v67, t173_);
            pc_ = if (v68 == (0x100i32 as u32)) { 101 } else { 102 };
        }
        99 => {
            pc_ = 100;
        }
        100 => {
            call!(0xad7d90, fr.at(-0x1e8));
            pc_ = if (rd::<u64>((fr.at(-0x148)).wrapping_add(0x78)) != (0i32 as u64)) { 104 } else { 105 };
        }
        101 => {
            call!(0x16046d0, (v66 & 0xffffffffffffffe0u64));
            pc_ = 103;
        }
        102 => {
            pc_ = 103;
        }
        103 => {
            pc_ = 100;
        }
        104 => {
            call!(0x280220, rd::<u64>((fr.at(-0x148)).wrapping_add(0x78)), 0i32);
            let t175_ = (0i32 as u64); wr::<u64>((fr.at(-0x148)).wrapping_add(0x78), t175_);
            pc_ = 106;
        }
        105 => {
            pc_ = 106;
        }
        106 => {
            pc_ = 26;
        }
        107 => {
            v71 = (((if ((v72 as i32) < 1i32) { (1i32 as u32) } else { v72 })) as u64);
            v73 = (v71 as i32);
            pc_ = 109;
        }
        108 => {
            pc_ = 109;
        }
        109 => {
            call!(0xaac060, rd::<u64>(fr.at(-0x230)), fr.at(-0x218), rd::<u32>((fr.at(-0x23c)).wrapping_add(0x8)), v39);
            v75 = (if (v73 > ((rd::<u32>(fr.at(-0x218))) as i32)) { rd::<u32>(fr.at(-0x218)) } else { (v71 as u32) });
            v76 = v75;
            pc_ = if (((v70.wrapping_add((0x7fffffffi32 as u64))) as u32) <= (0xffei32 as u32)) { 110 } else { 111 };
        }
        110 => {
            v77 = ((((((((v70.wrapping_sub((0x80000000u32 as u64))).wrapping_mul((0x7fffffffi32 as u64))) as i64)).wrapping_shr(12)) as u64)) as u32);
            v76 = (((((if ((v75 as i32) < (v77 as i32)) { v75 } else { v77 })) as u64)) as u32);
            pc_ = 112;
        }
        111 => {
            pc_ = 112;
        }
        112 => {
            v78 = rd::<u32>(fr.at(-0x248));
            pc_ = if (!v74 && (rd::<u32>(fr.at(-0x248)) != (0i32 as u32))) { 113 } else { 114 };
        }
        113 => {
            v79 = ((((v76 as i32)) as u64)).wrapping_shl(12);
            v80 = ((((((v79 as i64)).wrapping_div(((v70.wrapping_sub((0x80000000u32 as u64))) as i64))) as u64)) as u32);
            v78 = (((((if ((v80 as i32) < 1i32) { (1i32 as u32) } else { v80 })) as u64)) as u32);
            pc_ = 115;
        }
        114 => {
            pc_ = 115;
        }
        115 => {
            v43 = rd::<u64>(fr.at(-0x230));
            v81 = v78;
            v82 = (if ((v81 as i32) < (v28 as i32)) { v81 } else { v28 });
            v42 = (v82 as u64);
            let t177_ = v82; wr::<u32>(fr.at(-0x248), t177_);
            v46 = (((((((((((v42 as i32)) as u64)).wrapping_mul(v70.wrapping_sub((0x80000000u32 as u64)))) as i64)).wrapping_shr(12)) as u64)) as u32);
            let t179_ = v46; wr::<u32>((fr.at(-0x23c)).wrapping_add(0x4), t179_);
            pc_ = 64;
        }
        _ => unreachable!(),
    } }
});

port!(0xbfe480, f_bfe480(rcx: u64, rdx: u32, r8: u64, r9: u64) -> u64 {
    let fr = Frame::exact(0x1b8);
    let mut v12: u32 = 0;
    let mut v13: u32 = 0;
    let mut v14: u32 = 0;
    let mut v18: u32 = 0;
    let mut v21: u32 = 0;
    let mut v38: u32 = 0;
    let mut v50: u32 = 0;
    let mut v65: u32 = 0;
    let mut v66: u32 = 0;
    let mut v67: u32 = 0;
    let mut v2: u64 = 0;
    let mut v20: u64 = 0;
    let mut v28: u64 = 0;
    let mut v29: u64 = 0;
    let mut v54: u64 = 0;
    let mut v57: u64 = 0;
    let mut v80: u64 = 0;
    let mut v82: u64 = 0;
    let mut v1: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u32 = 0;
    let mut v7: u64 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u32 = 0;
    let mut v11: u32 = 0;
    let mut v15: u32 = 0;
    let mut v16: u64 = 0;
    let mut v17: u32 = 0;
    let mut v19: u64 = 0;
    let mut v22: u64 = 0;
    let mut v23: u32 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    let mut v27: u32 = 0;
    let mut v30: u64 = 0;
    let mut v31: u32 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u64 = 0;
    let mut v35: u32 = 0;
    let mut v36: u32 = 0;
    let mut v37: u64 = 0;
    let mut v39: u64 = 0;
    let mut v40: u64 = 0;
    let mut v41: u64 = 0;
    let mut v42: u32 = 0;
    let mut v43: u64 = 0;
    let mut v44: u8 = 0;
    let mut v45: u64 = 0;
    let mut v46: u32 = 0;
    let mut v47: u64 = 0;
    let mut v48: u32 = 0;
    let mut v49: u64 = 0;
    let mut v51: u64 = 0;
    let mut v52: u64 = 0;
    let mut v53: u64 = 0;
    let mut v55: u64 = 0;
    let mut v56: u64 = 0;
    let mut v58: u64 = 0;
    let mut v59: u32 = 0;
    let mut v60: u64 = 0;
    let mut v61: u64 = 0;
    let mut v62: u64 = 0;
    let mut v63: u32 = 0;
    let mut v64: u32 = 0;
    let mut v68: u32 = 0;
    let mut v69: u64 = 0;
    let mut v70: u64 = 0;
    let mut v71: u32 = 0;
    let mut v72: u64 = 0;
    let mut v73: u64 = 0;
    let mut v74: u64 = 0;
    let mut v75: u64 = 0;
    let mut v76: u64 = 0;
    let mut v77: u64 = 0;
    let mut v78: u32 = 0;
    let mut v79: u64 = 0;
    let mut v81: u64 = 0;
    let mut v83: u64 = 0;
    let mut v84: u64 = 0;
    let mut v85: u64 = 0;
    let mut v86: u32 = 0;
    let mut v87: u64 = 0;
    let t1_ = r9; wr::<u64>(fr.at(0x20), t1_);
    let t3_ = r8; wr::<u64>(fr.at(0x18), t3_);
    let t5_ = (0i32 as u32); wr::<u32>(fr.at(0x10), t5_);
    let t7_ = (0i32 as u64); wr::<u64>(fr.at(-0xb8), t7_);
    v1 = call!(0xa963d0, rd::<u64>(rcx.wrapping_add(0x38)), 0xci32, fr.at(-0xb8), 0i32);
    if ((rdx as i32) > 0i32) {
        v2 = call!(0x9bce60, rd::<u64>(rcx.wrapping_add(0x38)));
        if ((((rd::<u32>(v2.wrapping_add((0x40i32 as u64)))).wrapping_shr(7) & (1i32 as u32)) != (0i32 as u32)) || ((((rd::<u8>(rcx.wrapping_add(0x78))) as i32) & 0x20i32) != 0i32)) {
            return v2;
        }
        v2 = rd::<u64>(rcx.wrapping_add(0x38));
        if ((((rd::<u8>(v2.wrapping_add((0x151i32 as u64)))) as i32) & 8i32) != 0i32) {
            return v2;
        }
        if (v1 == rcx) {
            let t9_ = rd::<u32>(v2.wrapping_add((0x10i32 as u64))); wr::<u32>(fr.at(-0x138), t9_);
            call!(0xadd810, fr.at(-0x138), 0x16i32, rdx, 0i32, arg64(fr.at(-0x198), (0i32) as u64));
        }
    }
    let t11_ = (rd::<u32>(rcx.wrapping_add((0xcci32 as u64)))).wrapping_add(rdx); wr::<u32>(rcx.wrapping_add((0xcci32 as u64)), t11_);
    v3 = rd::<u64>(rcx.wrapping_add(0x70));
    v4 = ((((v3 as u32) & (0x1fi32 as u32))) as u64);
    let t13_ = 0xffffffffu32; wr::<u32>(fr.at(0x8), t13_);
    let t15_ = v4; wr::<u64>(fr.at(-0x150), t15_);
    if (((v3 ^ v4) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
        if (v4 >= (0x20i32 as u64)) {
            v5 = (v4 & 0xffffffffffffffe0u64);
            v6 = rd::<u32>((0x78i32 as u64));
            let t17_ = v6.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t17_);
            if (v6 == (0x100i32 as u32)) {
                call!(0x16046d0, v5, 0x78i32);
            }
            v4 = rd::<u64>(fr.at(-0x150));
        }
        v4 = ((((((v4 as u32) ^ rd::<u32>(rcx.wrapping_add(0x70))) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
        let t19_ = v4; wr::<u64>(fr.at(-0x150), t19_);
        if (v4 >= (0x20i32 as u64)) {
            v7 = ((v4 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            let t21_ = (rd::<u32>(v7)).wrapping_add((0x100i32 as u32)); wr::<u32>(v7, t21_);
            v4 = rd::<u64>(fr.at(-0x150));
        }
    }
    v8 = (v4 & 0xffffffffffffffe0u64);
    v9 = rd::<u64>((rd::<u64>(v8.wrapping_add(0x70))).wrapping_add((((((((v4 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
    v10 = rd::<u32>(v9.wrapping_add(0x10));
    if (v4 >= (0x20i32 as u64)) {
        v11 = rd::<u32>(v8.wrapping_add(0x78));
        let t23_ = v11.wrapping_sub((0x100i32 as u32)); wr::<u32>(v8.wrapping_add(0x78), t23_);
        if (v11 == (0x100i32 as u32)) {
            call!(0x16046d0, v8, v9, v8, 0xffffff00u32);
        }
    }
    let t25_ = (0i32 as u32); wr::<u32>(fr.at(-0x168), t25_);
    if (v10 == (0i32 as u32)) {
        v12 = (0i32 as u32);
    } else {
        v13 = (0i32 as u32);
        v12 = (0i32 as u32);
        'l1: loop {
            'l2: {
                v14 = v13;
                let t27_ = v12; wr::<u32>(fr.at(-0x168), t27_);
                v15 = ((call!(0xbfd910, rcx, v14)) as u32);
                v12 = v15;
                if (((rd::<u32>(rcx.wrapping_add((0xcci32 as u64)))) as i32) < ((v15.wrapping_shl(12)) as i32)) {
                    break 'l1;
                }
                let t29_ = v14; wr::<u32>(fr.at(0x8), t29_);
                v13 = v14.wrapping_add((1i32 as u32));
            }
            if !((v14.wrapping_add((1i32 as u32)) < v10)) { break 'l1; }
        }
    }
    v16 = rd::<u64>(fr.at(0x18));
    v17 = rd::<u32>(fr.at(0x8));
    let t31_ = rd::<u32>(rcx.wrapping_add(0xd0)); wr::<u32>(fr.at(0x10), t31_);
    let t33_ = v17; wr::<u32>(rcx.wrapping_add(0xd0), t33_);
    if (((((((((rd::<u8>(v16.wrapping_add(0x20))) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) {
        v18 = (0i32 as u32);
    } else {
        v18 = rd::<u32>(v16);
    }
    let t35_ = v18; wr::<u32>(fr.at(-0x134), t35_);
    v2 = call!(0xbfe270, rcx, 7i32, rdx, fr.at(-0x134), arg64(fr.at(-0x198), (rd::<u64>(fr.at(0x20))) as u64));
    v19 = ((rd::<u32>(fr.at(0x10))) as u64);
    if (v17 == rd::<u32>(fr.at(0x10))) {
        return v2;
    }
    if (v1 == rcx) {
        let t37_ = rd::<u32>((rd::<u64>(rcx.wrapping_add(0x38))).wrapping_add((0x10i32 as u64))); wr::<u32>(fr.at(-0x130), t37_);
        call!(0xadd7a0, fr.at(-0x130), 0x17i32, v17.wrapping_sub(rd::<u32>(fr.at(0x10))), v19);
        v19 = ((rd::<u32>(fr.at(0x10))) as u64);
    }
    if ((v19 as u32) >= v10) {
        v20 = rd::<u64>(fr.at(-0x160));
        let t39_ = (0i32 as u64); wr::<u64>(fr.at(0x8), t39_);
        v21 = (0i32 as u32);
    } else {
        v20 = (((((rd::<u64>(rcx.wrapping_add(0x70))) as u32) & (0x1fi32 as u32))) as u64);
        let t41_ = v20; wr::<u64>(fr.at(-0x160), t41_);
        if (((rd::<u64>(rcx.wrapping_add(0x70)) ^ v20) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
            if (v20 >= (0x20i32 as u64)) {
                v22 = (v20 & 0xffffffffffffffe0u64);
                v23 = rd::<u32>((0x78i32 as u64));
                let t43_ = v23.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t43_);
                if (v23 == (0x100i32 as u32)) {
                    call!(0x16046d0, v22, v22);
                    v19 = ((rd::<u32>(fr.at(0x10))) as u64);
                }
                v20 = rd::<u64>(fr.at(-0x160));
            }
            v20 = (((((((v20 ^ rd::<u64>(rcx.wrapping_add(0x70)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
            let t45_ = v20; wr::<u64>(fr.at(-0x160), t45_);
            if (v20 >= (0x20i32 as u64)) {
                v24 = ((v20 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                let t47_ = (rd::<u32>(v24)).wrapping_add((0x100i32 as u32)); wr::<u32>(v24, t47_);
                v20 = rd::<u64>(fr.at(-0x160));
            }
        }
        v25 = rd::<u64>((rd::<u64>((rd::<u64>(((v20 & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v20 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x20i32 as u64)));
        let t49_ = (((((v19 as u32)) as u64)).wrapping_mul((0x15d8i32 as u64))).wrapping_add(v25); wr::<u64>(fr.at(0x8), t49_);
        v21 = (1i32 as u32);
    }
    if ((v21 & (1i32 as u32)) != (0i32 as u32)) {
        v21 = (v21 & 0xfffffffeu32);
        if (v20 >= (0x20i32 as u64)) {
            v26 = (v20 & 0xffffffffffffffe0u64);
            v27 = rd::<u32>(v26.wrapping_add(0x78));
            let t51_ = v27.wrapping_sub((0x100i32 as u32)); wr::<u32>(v26.wrapping_add(0x78), t51_);
            if (v27 == (0x100i32 as u32)) {
                call!(0x16046d0, v26, v26);
            }
        }
    }
    if (v17 >= v10) {
        v28 = rd::<u64>(fr.at(-0x158));
        v29 = (0i32 as u64);
    } else {
        v21 = (v21 | (2i32 as u32));
        v28 = (((((rd::<u64>(rcx.wrapping_add(0x70))) as u32) & (0x1fi32 as u32))) as u64);
        let t53_ = v28; wr::<u64>(fr.at(-0x158), t53_);
        if (((rd::<u64>(rcx.wrapping_add(0x70)) ^ v28) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
            if (v28 >= (0x20i32 as u64)) {
                v30 = (v28 & 0xffffffffffffffe0u64);
                v31 = rd::<u32>((0x78i32 as u64));
                let t55_ = v31.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t55_);
                if (v31 == (0x100i32 as u32)) {
                    call!(0x16046d0, v30, v30);
                }
                v28 = rd::<u64>(fr.at(-0x158));
            }
            v28 = (((((((v28 ^ rd::<u64>(rcx.wrapping_add(0x70)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
            let t57_ = v28; wr::<u64>(fr.at(-0x158), t57_);
            if (v28 >= (0x20i32 as u64)) {
                v32 = ((v28 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                let t59_ = (rd::<u32>(v32)).wrapping_add((0x100i32 as u32)); wr::<u32>(v32, t59_);
                v28 = rd::<u64>(fr.at(-0x158));
            }
        }
        v33 = rd::<u64>((rd::<u64>((rd::<u64>(((v28 & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v28 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x20i32 as u64)));
        v29 = (((v17 as u64)).wrapping_mul((0x15d8i32 as u64))).wrapping_add(v33);
    }
    let t61_ = v29; wr::<u64>(fr.at(-0x110), t61_);
    if (((v21 & (2i32 as u32)) != (0i32 as u32)) && (v28 >= (0x20i32 as u64))) {
        v34 = (v28 & 0xffffffffffffffe0u64);
        v35 = rd::<u32>(v34.wrapping_add(0x78));
        let t63_ = v35.wrapping_sub((0x100i32 as u32)); wr::<u32>(v34.wrapping_add(0x78), t63_);
        if (v35 == (0x100i32 as u32)) {
            call!(0x16046d0, v34, v34);
        }
    }
    if (rd::<u64>(fr.at(0x8)) != v29) {
        call!(0x9b2d70, fr.at(-0xe0), 0i32, 1i32);
        call!(0xa9bb30, rcx, img(0x37624a8), fr.at(-0xe0), rd::<u32>(fr.at(0x10)));
        call!(0x9b2ea0, fr.at(-0xe0));
        call!(0x9b2d70, fr.at(-0xd8), 0i32, 1i32);
        call!(0xa9bb30, rcx, img(0x37624d0), fr.at(-0xd8), v17);
        call!(0x9b2ea0, fr.at(-0xd8));
    }
    let t65_ = (0i32 as u64); wr::<u64>(fr.at(-0xf0), t65_);
    let t67_ = (0i32 as u32); wr::<u32>(fr.at(-0xe8), t67_);
    let t69_ = (0i32 as u64); wr::<u64>(fr.at(-0x100), t69_);
    let t71_ = (0i32 as u32); wr::<u32>(fr.at(-0xf8), t71_);
    v36 = (0i32 as u32);
    v37 = (0i32 as u64);
    'l3: loop {
        'l4: {
            v38 = v36;
            let t73_ = rd::<u32>(call!(0xaac060, rd::<u64>(rcx.wrapping_add(0x38)), fr.at(-0xc8), v38)); wr::<u32>(((fr.at(-0xb8)).wrapping_add(v37)).wrapping_sub((0x38i32 as u64)), t73_);
            v39 = call!(0xaaa720, rd::<u64>(rcx.wrapping_add(0x38)), fr.at(-0xc4), v38);
            v36 = v38.wrapping_add((1i32 as u32));
            v37 = v37.wrapping_add((4i32 as u64));
            let t75_ = rd::<u32>(v39); wr::<u32>(((fr.at(-0xb8)).wrapping_add(v37)).wrapping_sub((0x4ci32 as u64)), t75_);
        }
        if !((v38.wrapping_add((1i32 as u32)) < (3i32 as u32))) { break 'l3; }
    }
    v40 = (((((rd::<u64>(rcx.wrapping_add(0x70))) as u32) & (0x1fi32 as u32))) as u64);
    let t77_ = v40; wr::<u64>(fr.at(-0x148), t77_);
    if (((rd::<u64>(rcx.wrapping_add(0x70)) ^ v40) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
        if (v40 >= (0x20i32 as u64)) {
            v41 = (v40 & 0xffffffffffffffe0u64);
            v42 = rd::<u32>((0x78i32 as u64));
            let t79_ = v42.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t79_);
            if (v42 == (0x100i32 as u32)) {
                call!(0x16046d0, v41, 0x78i32);
            }
            v40 = rd::<u64>(fr.at(-0x148));
        }
        v40 = (((((((v40 ^ rd::<u64>(rcx.wrapping_add(0x70)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
        let t81_ = v40; wr::<u64>(fr.at(-0x148), t81_);
        if (v40 >= (0x20i32 as u64)) {
            v43 = ((v40 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            let t83_ = (rd::<u32>(v43)).wrapping_add((0x100i32 as u32)); wr::<u32>(v43, t83_);
            v40 = rd::<u64>(fr.at(-0x148));
        }
    }
    v44 = (((v40 & (0x1fi32 as u64))) as u8);
    if (v40 >= (0x20i32 as u64)) {
        v45 = (v40 & 0xffffffffffffffe0u64);
        v46 = rd::<u32>(v45.wrapping_add(0x78));
        let t85_ = v46.wrapping_sub((0x100i32 as u32)); wr::<u32>(v45.wrapping_add(0x78), t85_);
        if (v46 == (0x100i32 as u32)) {
            call!(0x16046d0, v45);
        }
    }
    if (rd::<u64>(fr.at(0x8)) != (0i32 as u64)) {
        call!(0xa975c0, rcx, rd::<u64>(rcx.wrapping_add(0xb8)), rcx.wrapping_add(0xc0), 0i32, arg8(fr.at(-0x198), (v44) as u8), arg8(fr.at(-0x190), (1i32) as u8), arg8(fr.at(-0x188), (1i32) as u8));
    }
    call!(0xbff5c0, rcx);
    v47 = rd::<u64>(fr.at(-0x110));
    let t87_ = rd::<u32>(fr.at(-0x168)); wr::<u32>(rcx.wrapping_add(0xd8), t87_);
    let t89_ = v12; wr::<u32>(rcx.wrapping_add((0xd4i32 as u64)), t89_);
    if (v47 != (0i32 as u64)) {
        call!(0xa975c0, rcx, rd::<u64>(rcx.wrapping_add(0xb8)), rcx.wrapping_add(0xc0), 1i32, arg8(fr.at(-0x198), (v44) as u8), arg8(fr.at(-0x190), (1i32) as u8), arg8(fr.at(-0x188), (1i32) as u8));
    }
    v48 = (0i32 as u32);
    v49 = (0i32 as u64);
    'l5: loop {
        'l6: {
            v50 = v48;
            call!(0xaaa720, rd::<u64>(rcx.wrapping_add(0x38)), fr.at(-0x12c), v50);
            v51 = (fr.at(-0xb8)).wrapping_add(v49);
            v52 = ((((rd::<u32>(v51.wrapping_sub((0x48i32 as u64)))) as i32)) as u64);
            v53 = ((((rd::<u32>(fr.at(-0x12c))) as i32)) as u64);
            if ((v52 as u32) != (v53 as u32)) {
                if ((v52 as u32) == (0i32 as u32)) {
                    let t91_ = (v53 as u32); wr::<u32>(fr.at(-0x124), t91_);
                    v54 = fr.at(-0x124);
                } else {
                    v55 = (((((rd::<u32>(v51.wrapping_sub((0x38i32 as u64)))) as i32)) as u64)).wrapping_mul(v53);
                    let t93_ = ((((((v55 as i64)).wrapping_div((v52 as i64))) as u64)) as u32); wr::<u32>(fr.at(-0x128), t93_);
                    v54 = fr.at(-0x128);
                }
                call!(0xaab8f0, rd::<u64>(rcx.wrapping_add(0x38)), fr.at(-0xc0), v50, v54);
            }
            v48 = v50.wrapping_add((1i32 as u32));
            v49 = v49.wrapping_add((4i32 as u64));
        }
        if !((v50.wrapping_add((1i32 as u32)) < (3i32 as u32))) { break 'l5; }
    }
    v56 = ((rd::<u32>(fr.at(0x10))) as u64);
    if (v17 > rd::<u32>(fr.at(0x10))) {
        v57 = (((((rd::<u64>(rcx.wrapping_add(0x70))) as u32) & (0x1fi32 as u32))) as u64);
        let t95_ = v57; wr::<u64>(fr.at(-0x140), t95_);
        if (((rd::<u64>(rcx.wrapping_add(0x70)) ^ v57) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
            if (v57 >= (0x20i32 as u64)) {
                v58 = (v57 & 0xffffffffffffffe0u64);
                v59 = rd::<u32>((0x78i32 as u64));
                let t97_ = v59.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t97_);
                if (v59 == (0x100i32 as u32)) {
                    call!(0x16046d0, v58, 0x78i32);
                }
                v57 = rd::<u64>(fr.at(-0x140));
            }
            v57 = (((((((v57 ^ rd::<u64>(rcx.wrapping_add(0x70)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
            let t99_ = v57; wr::<u64>(fr.at(-0x140), t99_);
            if (v57 >= (0x20i32 as u64)) {
                v60 = ((v57 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                let t101_ = (rd::<u32>(v60)).wrapping_add((0x100i32 as u32)); wr::<u32>(v60, t101_);
                v57 = rd::<u64>(fr.at(-0x140));
            }
        }
        v61 = (v57 & 0xffffffffffffffe0u64);
        v62 = rd::<u64>((rd::<u64>(v61.wrapping_add(0x70))).wrapping_add((((((((v57 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
        v63 = rd::<u32>(v62.wrapping_add(0x10));
        if (v57 >= (0x20i32 as u64)) {
            v64 = rd::<u32>(v61.wrapping_add(0x78));
            let t103_ = v64.wrapping_sub((0x100i32 as u32)); wr::<u32>(v61.wrapping_add(0x78), t103_);
            if (v64 == (0x100i32 as u32)) {
                call!(0x16046d0, v61, v62, v61);
            }
        }
        v65 = (rd::<u32>(rcx.wrapping_add((0xcci32 as u64)))).wrapping_sub(rdx);
        if (v63 == (0i32 as u32)) {
            v56 = ((rd::<u32>(fr.at(0x10))) as u64);
        } else {
            v66 = (0i32 as u32);
            'l7: loop {
                'l8: {
                    v67 = v66;
                    v68 = ((call!(0xbfd910, rcx, v67)) as u32);
                    if (v67 > rd::<u32>(fr.at(0x10))) {
                        v69 = rd::<u64>(rcx.wrapping_add(0x70));
                        v70 = ((((v69 as u32) & (0x1fi32 as u32))) as u64);
                        let t105_ = (0i32 as u64); wr::<u64>(fr.at(-0xb0), t105_);
                        let t107_ = (0i32 as u32); wr::<u32>(fr.at(-0x120), t107_);
                        let t109_ = v70; wr::<u64>(fr.at(-0x118), t109_);
                        v71 = (v68.wrapping_shl(12)).wrapping_sub(v65);
                        if (((v70 ^ v69) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
                            v72 = ((v69 & 0xffffffffffffffe0u64) | v70);
                            let t111_ = v72; wr::<u64>(fr.at(-0x118), t111_);
                            if (v72 >= (0x20i32 as u64)) {
                                v73 = ((v72 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                                let t113_ = (rd::<u32>(v73)).wrapping_add((0x100i32 as u32)); wr::<u32>(v73, t113_);
                            }
                        }
                        v74 = rd::<u64>(rcx.wrapping_add(0x38));
                        v75 = ((rd::<u8>(v74.wrapping_add(0x5e))) as u64);
                        let t115_ = rd::<u32>(v74.wrapping_add(0x10)); wr::<u32>(fr.at(-0x11c), t115_);
                        v76 = call!(0x201d800, fr.at(-0x118), fr.at(-0x78));
                        call!(0xaddeb0, 8i32, fr.at(-0x11c), v75, v76, arg32(fr.at(-0x198), (v71) as u32), arg32(fr.at(-0x190), (rd::<u32>(rcx.wrapping_add((0xcci32 as u64)))) as u32), arg32(fr.at(-0x188), (rd::<u32>(rcx.wrapping_add(0xd0))) as u32), arg64(fr.at(-0x180), (fr.at(-0x120)) as u64), arg64(fr.at(-0x178), (fr.at(-0xb0)) as u64));
                        v77 = (rd::<u64>(fr.at(-0x118)) & 0xffffffffffffffe0u64);
                        if (v77 != (0i32 as u64)) {
                            v78 = rd::<u32>(v77.wrapping_add(0x78));
                            let t117_ = v78.wrapping_sub((0x100i32 as u32)); wr::<u32>(v77.wrapping_add(0x78), t117_);
                            if (v78 == (0x100i32 as u32)) {
                                call!(0x16046d0, v77);
                            }
                        }
                        if (v67 == v17) {
                            break 'l7;
                        }
                        v65 = v68.wrapping_shl(12);
                    }
                    v66 = v67.wrapping_add((1i32 as u32));
                }
                if !((v67.wrapping_add((1i32 as u32)) < v63)) { break 'l7; }
            }
            v56 = ((rd::<u32>(fr.at(0x10))) as u64);
        }
    }
    v79 = rd::<u64>(fr.at(-0x110));
    if (v79 == (0i32 as u64)) {
        v80 = (0i32 as u64);
    } else {
        v80 = rd::<u64>(v79.wrapping_add(0x15c8));
    }
    v81 = rd::<u64>(fr.at(0x8));
    if (v81 == (0i32 as u64)) {
        v82 = (0i32 as u64);
    } else {
        v82 = rd::<u64>(v81.wrapping_add(0x15d0));
    }
    v2 = (if (v17 > (v56 as u32)) { v80 } else { v82 });
    let t119_ = v2; wr::<u64>(fr.at(-0xd0), t119_);
    if (v2 == (0i32 as u64)) {
        return v2;
    }
    v2 = call!(0x5f1510, fr.at(-0xd0), v56);
    if ((((v2 as u8)) as i32) != 0i32) {
        return v2;
    }
    v83 = rd::<u64>(rcx.wrapping_add(0x38));
    let t121_ = (0i32 as u32); wr::<u32>(fr.at(-0xa8), t121_);
    let t123_ = (0x10i32 as u64); wr::<u64>(fr.at(-0xa0), t123_);
    call!(0x63d3c0, fr.at(-0x98));
    let t125_ = (0x40000000i32 as u32); wr::<u32>(fr.at(-0x8c), t125_);
    let t127_ = (0xfi32 as u16); wr::<u16>(fr.at(-0x88), t127_);
    let t129_ = (0i32 as u8); wr::<u8>(fr.at(-0x86), t129_);
    call!(0x63ef50, fr.at(-0xa8), v83);
    call!(0xa22f20, fr.at(-0xa8), v83);
    call!(0x9b2bb0, fr.at(-0x108), fr.at(-0xa8), 1i32, 1i32, arg8(fr.at(-0x198), (1i32) as u8), arg8(fr.at(-0x190), (0i32) as u8));
    v84 = rd::<u64>(fr.at(-0xa0));
    if (v84 >= (0x20i32 as u64)) {
        v85 = ((v84 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
        v86 = rd::<u32>(v85);
        let t131_ = v86.wrapping_sub((0x100i32 as u32)); wr::<u32>(v85, t131_);
        if (v86 == (0x100i32 as u32)) {
            call!(0x16046d0, (v84 & 0xffffffffffffffe0u64));
        }
    }
    v87 = (rd::<u64>(fr.at(-0x108)) & 0xfffffffffffffffeu64);
    let t133_ = (rd::<u32>(v87.wrapping_add(0x268))).wrapping_add((1i32 as u32)); wr::<u32>(v87.wrapping_add(0x268), t133_);
    call!(0x63ef50, v87.wrapping_add(0x58), rd::<u64>(rcx.wrapping_add(0x38)));
    let t135_ = (0i32 as u8); wr::<u8>(v87.wrapping_add(0x266), t135_);
    call!(0xa234e0, v87);
    let t137_ = (rd::<u32>(v87.wrapping_add(0x26c))).wrapping_add((1i32 as u32)); wr::<u32>(v87.wrapping_add(0x26c), t137_);
    call!(0x63ef50, v87.wrapping_add(0xa8), rd::<u64>(rcx.wrapping_add(0x38)));
    let t139_ = (0i32 as u8); wr::<u8>(v87.wrapping_add(0x267), t139_);
    call!(0xa23630, v87);
    call!(0xa96180, rcx, fr.at(-0x70), fr.at(-0xd0), fr.at(-0x108), arg16(fr.at(-0x198), (0i32) as u16));
    return call!(0x9b2ea0, fr.at(-0x108));
});

port!(0xc161d0, f_c161d0(rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let fr = Frame::exact(0x2b8);
    let entry2 = r8 as u64;
    let entry3 = r9 as u64;
    let mut v114: u8 = 0;
    let mut v18: u32 = 0;
    let mut v29: u32 = 0;
    let mut v32: u32 = 0;
    let mut v48: u32 = 0;
    let mut v50: u32 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v7: u64 = 0;
    let mut v20: u64 = 0;
    let mut v24: u64 = 0;
    let mut v36: u64 = 0;
    let mut v53: u64 = 0;
    let mut v56: u64 = 0;
    let mut v60: u64 = 0;
    let mut v82: u64 = 0;
    let mut v85: u64 = 0;
    let mut v89: u64 = 0;
    let mut v13: u64 = 0;
    let mut v42: u64 = 0;
    let mut v54: u64 = 0;
    let mut v57: u64 = 0;
    let mut v64: u64 = 0;
    let mut v90: u64 = 0;
    let mut v110: u64 = 0;
    let mut v30: u64 = 0;
    let mut v1: u32 = 0;
    let mut v2: u32 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v8: u64 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v14: u64 = 0;
    let mut v15: u32 = 0;
    let mut v16: u32 = 0;
    let mut v17: u64 = 0;
    let mut v19: u32 = 0;
    let mut v21: u64 = 0;
    let mut v22: u32 = 0;
    let mut v23: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    let mut v27: u32 = 0;
    let mut v28: u32 = 0;
    let mut v31: u64 = 0;
    let mut v33: u32 = 0;
    let mut v34: u64 = 0;
    let mut v35: u64 = 0;
    let mut v37: u64 = 0;
    let mut v38: u32 = 0;
    let mut v39: u64 = 0;
    let mut v40: u64 = 0;
    let mut v41: u64 = 0;
    let mut v43: u64 = 0;
    let mut v44: u32 = 0;
    let mut v45: u32 = 0;
    let mut v46: u64 = 0;
    let mut v47: u32 = 0;
    let mut v49: u64 = 0;
    let mut v51: u32 = 0;
    let mut v52: u64 = 0;
    let mut v55: u64 = 0;
    let mut v58: u64 = 0;
    let mut v59: u64 = 0;
    let mut v61: u64 = 0;
    let mut v62: u32 = 0;
    let mut v63: u64 = 0;
    let mut v65: u64 = 0;
    let mut v66: u32 = 0;
    let mut v67: u32 = 0;
    let mut v68: u64 = 0;
    let mut v69: u64 = 0;
    let mut v70: u32 = 0;
    let mut v71: u64 = 0;
    let mut v72: u32 = 0;
    let mut v73: u64 = 0;
    let mut v74: u64 = 0;
    let mut v75: u32 = 0;
    let mut v76: u64 = 0;
    let mut v77: u32 = 0;
    let mut v78: u64 = 0;
    let mut v79: u64 = 0;
    let mut v80: u32 = 0;
    let mut v81: u64 = 0;
    let mut v83: u128 = 0;
    let mut v84: u64 = 0;
    let mut v86: u64 = 0;
    let mut v87: u64 = 0;
    let mut v88: u64 = 0;
    let mut v91: u64 = 0;
    let mut v92: u64 = 0;
    let mut v93: u32 = 0;
    let mut v94: u64 = 0;
    let mut v95: u32 = 0;
    let mut v96: u64 = 0;
    let mut v97: u32 = 0;
    let mut v98: u64 = 0;
    let mut v99: u32 = 0;
    let mut v100: u64 = 0;
    let mut v101: u32 = 0;
    let mut v102: u64 = 0;
    let mut v103: u32 = 0;
    let mut v104: u64 = 0;
    let mut v105: u8 = 0;
    let mut v106: u64 = 0;
    let mut v107: u64 = 0;
    let mut v108: u64 = 0;
    let mut v109: u64 = 0;
    let mut v111: u64 = 0;
    let mut v112: u32 = 0;
    let mut v113: u32 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            let t1_ = rdx; wr::<u64>(fr.at(0x10), t1_);
            call!(0xa9af00, rcx, rdx, entry2, entry3);
            v1 = rd::<u32>(rdx.wrapping_add((8i32 as u64)));
            pc_ = if (rd::<u32>(rdx.wrapping_add((8i32 as u64))) == (0xci32 as u32)) { 1 } else { 2 };
        }
        1 => {
            let t3_ = (((((rd::<u8>(rcx.wrapping_add(0x79))) as i32) | 8i32)) as u8); wr::<u8>(rcx.wrapping_add(0x79), t3_);
            v1 = rd::<u32>(rdx.wrapping_add((8i32 as u64)));
            pc_ = 3;
        }
        2 => {
            pc_ = 3;
        }
        3 => {
            v2 = v1;
            pc_ = if (v2 == (7i32 as u32)) { 4 } else { 5 };
        }
        4 => {
            let t5_ = (0x20i32 as u32); wr::<u32>(fr.at(-0x23c), t5_);
            let t7_ = (0i32 as u32); wr::<u32>(fr.at(-0x248), t7_);
            let t9_ = (0i32 as u64); wr::<u64>(fr.at(-0x238), t9_);
            let t11_ = (0i32 as u32); wr::<u32>(fr.at(-0x240), t11_);
            call!(0xc14560, rcx, fr.at(-0x248), img(0xc14ae0));
            v3 = rd::<u64>(fr.at(-0x238));
            v4 = ((rd::<u32>(fr.at(-0x248))) as u64);
            v5 = v3.wrapping_add(v4.wrapping_mul((8i32 as u64)));
            pc_ = if (v3 != v5) { 7 } else { 8 };
        }
        5 => {
            pc_ = if (v2 == (8i32 as u32)) { 52 } else { 53 };
        }
        6 => {
            pc_ = if (v3 != (0i32 as u64)) { 272 } else { 273 };
        }
        7 => {
            pc_ = 10;
        }
        8 => {
            pc_ = 9;
        }
        9 => {
            pc_ = if ((v4 as u32) != (0i32 as u32)) { 40 } else { 41 };
        }
        10 => {
            pc_ = if (((call!(0xc1bef0, rcx, rd::<u64>(v3), 1i32)) as u32) == (0i32 as u32)) { 13 } else { 14 };
        }
        11 => {
            pc_ = if (v3 != v5) { 10 } else { 12 };
        }
        12 => {
            v3 = rd::<u64>(fr.at(-0x238));
            v4 = ((rd::<u32>(fr.at(-0x248))) as u64);
            pc_ = 9;
        }
        13 => {
            v6 = rd::<u64>(v3);
            let t13_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x280), t13_);
            call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0x1f0));
            call!(0x201d930, fr.at(-0x280), fr.at(-0x1f0), v6.wrapping_add((0x4ci32 as u64)), 0i32);
            pc_ = if (((((call!(0x201d7c0, fr.at(-0x280), 3i32)) as u8)) as i32) != 0i32) { 16 } else { 17 };
        }
        14 => {
            pc_ = 15;
        }
        15 => {
            v3 = v3.wrapping_add((8i32 as u64));
            pc_ = 11;
        }
        16 => {
            v7 = rd::<u64>(fr.at(-0x280));
            pc_ = 18;
        }
        17 => {
            v8 = (rd::<u64>(fr.at(-0x280)) & 0xffffffffffffffe0u64);
            pc_ = if (v8 != (0i32 as u64)) { 19 } else { 20 };
        }
        18 => {
            v10 = (v7 & 0xffffffffffffffe0u64);
            pc_ = if (v10 != (0i32 as u64)) { 25 } else { 26 };
        }
        19 => {
            v9 = rd::<u32>(v8.wrapping_add(0x78));
            let t15_ = v9.wrapping_sub((0x100i32 as u32)); wr::<u32>(v8.wrapping_add(0x78), t15_);
            pc_ = if (v9 == (0x100i32 as u32)) { 22 } else { 23 };
        }
        20 => {
            pc_ = 21;
        }
        21 => {
            let t17_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x280), t17_);
            v7 = (0x10i32 as u64);
            pc_ = 18;
        }
        22 => {
            call!(0x16046d0, v8);
            pc_ = 24;
        }
        23 => {
            pc_ = 24;
        }
        24 => {
            pc_ = 21;
        }
        25 => {
            v11 = rd::<u64>(v3);
            v12 = (rd::<u64>((rd::<u64>(v10.wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v7 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x1758i32 as u64));
            call!(0xc1f960, fr.at(-0xb0), rcx, v11, v12, arg64(fr.at(-0x298), (rdx) as u64));
            call!(0xc200e0, fr.at(-0xb0), rcx, v11, v12);
            v13 = (rd::<u64>(fr.at(-0x280)) & 0xffffffffffffffe0u64);
            pc_ = if (v13 != (0i32 as u64)) { 28 } else { 29 };
        }
        26 => {
            pc_ = if (v10 != (0i32 as u64)) { 34 } else { 35 };
        }
        27 => {
            pc_ = 15;
        }
        28 => {
            v14 = v13.wrapping_add(0x78);
            v15 = rd::<u32>(v14);
            let t19_ = v15.wrapping_sub((0x100i32 as u32)); wr::<u32>(v14, t19_);
            pc_ = if (v15 == (0x100i32 as u32)) { 31 } else { 32 };
        }
        29 => {
            pc_ = 30;
        }
        30 => {
            pc_ = 27;
        }
        31 => {
            call!(0x16046d0, v13);
            pc_ = 33;
        }
        32 => {
            pc_ = 33;
        }
        33 => {
            pc_ = 30;
        }
        34 => {
            v16 = rd::<u32>((0x78i32 as u64));
            let t21_ = v16.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t21_);
            pc_ = if (v16 == (0x100i32 as u32)) { 37 } else { 38 };
        }
        35 => {
            pc_ = 36;
        }
        36 => {
            pc_ = 27;
        }
        37 => {
            v13 = (0i32 as u64);
            call!(0x16046d0, v13);
            pc_ = 39;
        }
        38 => {
            pc_ = 39;
        }
        39 => {
            pc_ = 36;
        }
        40 => {
            pc_ = 43;
        }
        41 => {
            pc_ = 42;
        }
        42 => {
            pc_ = 6;
        }
        43 => {
            v17 = rd::<u64>(v3);
            v18 = (v4 as u32);
            v4 = ((v18.wrapping_sub((1i32 as u32))) as u64);
            pc_ = if (v17 != (0i32 as u64)) { 46 } else { 47 };
        }
        44 => {
            pc_ = if (v18 != (1i32 as u32)) { 43 } else { 45 };
        }
        45 => {
            v3 = rd::<u64>(fr.at(-0x238));
            pc_ = 42;
        }
        46 => {
            v19 = rd::<u32>(v17.wrapping_add(0x8));
            let t23_ = v19.wrapping_sub((1i32 as u32)); wr::<u32>(v17.wrapping_add(0x8), t23_);
            pc_ = if (v19 == (1i32 as u32)) { 49 } else { 50 };
        }
        47 => {
            pc_ = 48;
        }
        48 => {
            v3 = v3.wrapping_add((8i32 as u64));
            pc_ = 44;
        }
        49 => {
            callp!(u64; rd::<u64>(rd::<u64>(v17)), v17, 1i32);
            pc_ = 51;
        }
        50 => {
            pc_ = 51;
        }
        51 => {
            pc_ = 48;
        }
        52 => {
            let t25_ = (0x20i32 as u32); wr::<u32>(fr.at(-0x264), t25_);
            let t27_ = (0i32 as u32); wr::<u32>(fr.at(-0x270), t27_);
            let t29_ = (0i32 as u64); wr::<u64>(fr.at(-0x260), t29_);
            let t31_ = (0i32 as u32); wr::<u32>(fr.at(-0x268), t31_);
            call!(0xc14560, rcx, fr.at(-0x270), img(0xc14ae0));
            v20 = (((((rd::<u64>(rcx.wrapping_add(0x70))) as u32) & (0x1fi32 as u32))) as u64);
            let t33_ = v20; wr::<u64>(fr.at(-0x288), t33_);
            pc_ = if (((rd::<u64>(rcx.wrapping_add(0x70)) ^ v20) & 0xffffffffffffffe0u64) != (0i32 as u64)) { 55 } else { 56 };
        }
        53 => {
            v52 = ((v2.wrapping_sub((0xai32 as u32))) as u64);
            pc_ = if (v2 == (0xai32 as u32)) { 142 } else { 143 };
        }
        54 => {
            pc_ = 6;
        }
        55 => {
            pc_ = if (v20 >= (0x20i32 as u64)) { 58 } else { 59 };
        }
        56 => {
            pc_ = 57;
        }
        57 => {
            pc_ = if (rd::<u32>((rd::<u64>((rd::<u64>(((v20 & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v20 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x1b30i32 as u64))) != 0xffffffffu32) { 67 } else { 68 };
        }
        58 => {
            v21 = (v20 & 0xffffffffffffffe0u64);
            v22 = rd::<u32>((0x78i32 as u64));
            let t35_ = v22.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t35_);
            pc_ = if (v22 == (0x100i32 as u32)) { 61 } else { 62 };
        }
        59 => {
            pc_ = 60;
        }
        60 => {
            v20 = (((((((v20 ^ rd::<u64>(rcx.wrapping_add(0x70)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
            let t37_ = v20; wr::<u64>(fr.at(-0x288), t37_);
            pc_ = if (v20 >= (0x20i32 as u64)) { 64 } else { 65 };
        }
        61 => {
            call!(0x16046d0, v21, v21);
            pc_ = 63;
        }
        62 => {
            pc_ = 63;
        }
        63 => {
            v20 = rd::<u64>(fr.at(-0x288));
            pc_ = 60;
        }
        64 => {
            v23 = ((v20 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            let t39_ = (rd::<u32>(v23)).wrapping_add((0x100i32 as u32)); wr::<u32>(v23, t39_);
            v20 = rd::<u64>(fr.at(-0x288));
            pc_ = 66;
        }
        65 => {
            pc_ = 66;
        }
        66 => {
            pc_ = 57;
        }
        67 => {
            v24 = call!(0xc16c20, rcx, fr.at(-0x270), rdx);
            v25 = rd::<u64>(fr.at(-0x288));
            pc_ = if (v25 >= (0x20i32 as u64)) { 70 } else { 71 };
        }
        68 => {
            pc_ = 69;
        }
        69 => {
            v3 = rd::<u64>(fr.at(-0x260));
            v34 = v3.wrapping_add((((rd::<u32>(fr.at(-0x270))) as u64)).wrapping_mul((8i32 as u64)));
            pc_ = if (v3 != v34) { 91 } else { 92 };
        }
        70 => {
            v26 = ((v25 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v27 = rd::<u32>(v26);
            let t41_ = v27.wrapping_sub((0x100i32 as u32)); wr::<u32>(v26, t41_);
            v28 = v27.wrapping_sub((0x100i32 as u32));
            v24 = (v28 as u64);
            pc_ = if (v28 == (0i32 as u32)) { 73 } else { 74 };
        }
        71 => {
            pc_ = 72;
        }
        72 => {
            v29 = rd::<u32>(fr.at(-0x270));
            v30 = rd::<u64>(fr.at(-0x260));
            pc_ = if (rd::<u32>(fr.at(-0x270)) != (0i32 as u32)) { 76 } else { 77 };
        }
        73 => {
            v24 = call!(0x16046d0, (v25 & 0xffffffffffffffe0u64));
            pc_ = 75;
        }
        74 => {
            pc_ = 75;
        }
        75 => {
            pc_ = 72;
        }
        76 => {
            pc_ = 79;
        }
        77 => {
            pc_ = 78;
        }
        78 => {
            pc_ = if (v30 != (0i32 as u64)) { 88 } else { 89 };
        }
        79 => {
            v31 = rd::<u64>(v30);
            v32 = v29;
            v29 = v32.wrapping_sub((1i32 as u32));
            pc_ = if (v31 != (0i32 as u64)) { 82 } else { 83 };
        }
        80 => {
            pc_ = if (v32 != (1i32 as u32)) { 79 } else { 81 };
        }
        81 => {
            v30 = rd::<u64>(fr.at(-0x260));
            pc_ = 78;
        }
        82 => {
            v33 = rd::<u32>(v31.wrapping_add(0x8));
            let t43_ = v33.wrapping_sub((1i32 as u32)); wr::<u32>(v31.wrapping_add(0x8), t43_);
            pc_ = if (v33 == (1i32 as u32)) { 85 } else { 86 };
        }
        83 => {
            pc_ = 84;
        }
        84 => {
            v30 = v30.wrapping_add(0x8);
            pc_ = 80;
        }
        85 => {
            v24 = callp!(u64; rd::<u64>(rd::<u64>(v31)), v31, 1i32);
            pc_ = 87;
        }
        86 => {
            pc_ = 87;
        }
        87 => {
            pc_ = 84;
        }
        88 => {
            v24 = call!(0x280220, v30, 0i32);
            pc_ = 90;
        }
        89 => {
            pc_ = 90;
        }
        90 => {
            return v24;
        }
        91 => {
            pc_ = 94;
        }
        92 => {
            pc_ = 93;
        }
        93 => {
            pc_ = if (v20 >= (0x20i32 as u64)) { 124 } else { 125 };
        }
        94 => {
            pc_ = if (((call!(0xc1bef0, rcx, rd::<u64>(v3), 1i32)) as u32) == (0i32 as u32)) { 97 } else { 98 };
        }
        95 => {
            pc_ = if (v3 != v34) { 94 } else { 96 };
        }
        96 => {
            v3 = rd::<u64>(fr.at(-0x260));
            v20 = rd::<u64>(fr.at(-0x288));
            pc_ = 93;
        }
        97 => {
            v35 = rd::<u64>(v3);
            let t45_ = (0x10i32 as u64); wr::<u64>(fr.at(0x20), t45_);
            call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0x1f8));
            call!(0x201d930, fr.at(0x20), fr.at(-0x1f8), v35.wrapping_add((0x4ci32 as u64)), 0i32);
            pc_ = if (((((call!(0x201d7c0, fr.at(0x20), 3i32)) as u8)) as i32) != 0i32) { 100 } else { 101 };
        }
        98 => {
            pc_ = 99;
        }
        99 => {
            v3 = v3.wrapping_add((8i32 as u64));
            pc_ = 95;
        }
        100 => {
            v36 = rd::<u64>(fr.at(0x20));
            pc_ = 102;
        }
        101 => {
            v37 = (rd::<u64>(fr.at(0x20)) & 0xffffffffffffffe0u64);
            pc_ = if (v37 != (0i32 as u64)) { 103 } else { 104 };
        }
        102 => {
            v39 = (v36 & 0xffffffffffffffe0u64);
            pc_ = if (v39 != (0i32 as u64)) { 109 } else { 110 };
        }
        103 => {
            v38 = rd::<u32>(v37.wrapping_add(0x78));
            let t47_ = v38.wrapping_sub((0x100i32 as u32)); wr::<u32>(v37.wrapping_add(0x78), t47_);
            pc_ = if (v38 == (0x100i32 as u32)) { 106 } else { 107 };
        }
        104 => {
            pc_ = 105;
        }
        105 => {
            let t49_ = (0x10i32 as u64); wr::<u64>(fr.at(0x20), t49_);
            v36 = (0x10i32 as u64);
            pc_ = 102;
        }
        106 => {
            call!(0x16046d0, v37);
            pc_ = 108;
        }
        107 => {
            pc_ = 108;
        }
        108 => {
            pc_ = 105;
        }
        109 => {
            v40 = rd::<u64>(v3);
            v41 = (rd::<u64>((rd::<u64>(v39.wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v36 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x15d8i32 as u64));
            call!(0xc1f920, fr.at(-0x78), rcx, v40, v41, arg64(fr.at(-0x298), (rdx) as u64));
            call!(0xc200e0, fr.at(-0x78), rcx, v40, v41);
            v42 = (rd::<u64>(fr.at(0x20)) & 0xffffffffffffffe0u64);
            pc_ = if (v42 != (0i32 as u64)) { 112 } else { 113 };
        }
        110 => {
            pc_ = if (v39 != (0i32 as u64)) { 118 } else { 119 };
        }
        111 => {
            pc_ = 99;
        }
        112 => {
            v43 = v42.wrapping_add(0x78);
            v44 = rd::<u32>(v43);
            let t51_ = v44.wrapping_sub((0x100i32 as u32)); wr::<u32>(v43, t51_);
            pc_ = if (v44 == (0x100i32 as u32)) { 115 } else { 116 };
        }
        113 => {
            pc_ = 114;
        }
        114 => {
            pc_ = 111;
        }
        115 => {
            call!(0x16046d0, v42);
            pc_ = 117;
        }
        116 => {
            pc_ = 117;
        }
        117 => {
            pc_ = 114;
        }
        118 => {
            v45 = rd::<u32>((0x78i32 as u64));
            let t53_ = v45.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t53_);
            pc_ = if (v45 == (0x100i32 as u32)) { 121 } else { 122 };
        }
        119 => {
            pc_ = 120;
        }
        120 => {
            pc_ = 111;
        }
        121 => {
            v42 = (0i32 as u64);
            call!(0x16046d0, v42);
            pc_ = 123;
        }
        122 => {
            pc_ = 123;
        }
        123 => {
            pc_ = 120;
        }
        124 => {
            v46 = (v20 & 0xffffffffffffffe0u64);
            v47 = rd::<u32>(v46.wrapping_add(0x78));
            let t55_ = v47.wrapping_sub((0x100i32 as u32)); wr::<u32>(v46.wrapping_add(0x78), t55_);
            pc_ = if (v47 == (0x100i32 as u32)) { 127 } else { 128 };
        }
        125 => {
            pc_ = 126;
        }
        126 => {
            v48 = rd::<u32>(fr.at(-0x270));
            pc_ = if (rd::<u32>(fr.at(-0x270)) != (0i32 as u32)) { 130 } else { 131 };
        }
        127 => {
            call!(0x16046d0, v46, v46);
            pc_ = 129;
        }
        128 => {
            pc_ = 129;
        }
        129 => {
            v3 = rd::<u64>(fr.at(-0x260));
            pc_ = 126;
        }
        130 => {
            pc_ = 133;
        }
        131 => {
            pc_ = 132;
        }
        132 => {
            pc_ = 54;
        }
        133 => {
            v49 = rd::<u64>(v3);
            v50 = v48;
            v48 = v50.wrapping_sub((1i32 as u32));
            pc_ = if (v49 != (0i32 as u64)) { 136 } else { 137 };
        }
        134 => {
            pc_ = if (v50 != (1i32 as u32)) { 133 } else { 135 };
        }
        135 => {
            v3 = rd::<u64>(fr.at(-0x260));
            pc_ = 132;
        }
        136 => {
            v51 = rd::<u32>(v49.wrapping_add(0x8));
            let t57_ = v51.wrapping_sub((1i32 as u32)); wr::<u32>(v49.wrapping_add(0x8), t57_);
            pc_ = if (v51 == (1i32 as u32)) { 139 } else { 140 };
        }
        137 => {
            pc_ = 138;
        }
        138 => {
            v3 = v3.wrapping_add((8i32 as u64));
            pc_ = 134;
        }
        139 => {
            callp!(u64; rd::<u64>(rd::<u64>(v49)), v49, 1i32);
            pc_ = 141;
        }
        140 => {
            pc_ = 141;
        }
        141 => {
            pc_ = 138;
        }
        142 => {
            call!(0xc1b4e0, rcx, fr.at(-0x1a8), v52);
            v53 = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x10));
            v54 = ((rd::<u128>(fr.at(-0x1a8))) as u64);
            let t59_ = rd::<u128>(fr.at(-0x1a8)); wr::<u128>(fr.at(-0x230), t59_);
            let t61_ = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x10)); wr::<u64>(fr.at(-0x220), t61_);
            pc_ = if (v53 != rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x28))) { 145 } else { 146 };
        }
        143 => {
            pc_ = if (v2 != (0xfi32 as u32)) { 217 } else { 218 };
        }
        144 => {
            let t133_ = (0i32 as u8); wr::<u8>(fr.at(-0xc8), t133_);
            let t135_ = rcx.wrapping_add(0xd0); wr::<u64>(fr.at(-0xd0), t135_);
            let t137_ = rd::<u128>(fr.at(-0xd0)); wr::<u128>(fr.at(-0x258), t137_);
            pc_ = 271;
        }
        145 => {
            v55 = v54.wrapping_sub(0x8);
            let t63_ = (rd::<u32>(v55)).wrapping_add((1i32 as u32)); wr::<u32>(v55, t63_);
            pc_ = 147;
        }
        146 => {
            pc_ = 147;
        }
        147 => {
            v56 = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x58));
            v57 = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x30));
            pc_ = if (rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x40)) != v56) { 148 } else { 149 };
        }
        148 => {
            v58 = v57.wrapping_sub(0x8);
            let t65_ = (rd::<u32>(v58)).wrapping_add((1i32 as u32)); wr::<u32>(v58, t65_);
            pc_ = 150;
        }
        149 => {
            pc_ = 150;
        }
        150 => {
            pc_ = if (v53 != rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x40))) { 151 } else { 152 };
        }
        151 => {
            pc_ = 154;
        }
        152 => {
            pc_ = 153;
        }
        153 => {
            pc_ = if (rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x40)) != v56) { 193 } else { 194 };
        }
        154 => {
            v59 = rd::<u64>(fr.at(-0x230));
            pc_ = if (((call!(0xc1bef0, rcx, v59.wrapping_sub((0x10i32 as u64)), 1i32)) as u32) == (0i32 as u32)) { 157 } else { 158 };
        }
        155 => {
            pc_ = if (rd::<u64>(fr.at(-0x220)) != rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x40))) { 154 } else { 156 };
        }
        156 => {
            v56 = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x58));
            v57 = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x30));
            v53 = rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x10));
            v54 = ((rd::<u128>(fr.at(-0x1a8))) as u64);
            pc_ = 153;
        }
        157 => {
            let t67_ = (0x10i32 as u64); wr::<u64>(fr.at(0x18), t67_);
            call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0x200));
            call!(0x201d930, fr.at(0x18), fr.at(-0x200), v59.wrapping_add((0x3ci32 as u64)), 0i32);
            pc_ = if (((((call!(0x201d7c0, fr.at(0x18), 3i32)) as u8)) as i32) != 0i32) { 160 } else { 161 };
        }
        158 => {
            pc_ = 159;
        }
        159 => {
            v68 = rd::<u64>(rd::<u64>(fr.at(-0x230)));
            let t77_ = rd::<u128>(fr.at(-0x230)); wr::<u128>(fr.at(-0xe8), t77_);
            let t79_ = v68; wr::<u64>(fr.at(-0x230), t79_);
            pc_ = if (v68 == rd::<u64>(fr.at(-0x228))) { 184 } else { 185 };
        }
        160 => {
            v60 = rd::<u64>(fr.at(0x18));
            pc_ = 162;
        }
        161 => {
            v61 = (rd::<u64>(fr.at(0x18)) & 0xffffffffffffffe0u64);
            pc_ = if (v61 != (0i32 as u64)) { 163 } else { 164 };
        }
        162 => {
            v63 = (v60 & 0xffffffffffffffe0u64);
            pc_ = if (v63 != (0i32 as u64)) { 169 } else { 170 };
        }
        163 => {
            v62 = rd::<u32>(v61.wrapping_add(0x78));
            let t69_ = v62.wrapping_sub((0x100i32 as u32)); wr::<u32>(v61.wrapping_add(0x78), t69_);
            pc_ = if (v62 == (0x100i32 as u32)) { 166 } else { 167 };
        }
        164 => {
            pc_ = 165;
        }
        165 => {
            let t71_ = (0x10i32 as u64); wr::<u64>(fr.at(0x18), t71_);
            v60 = (0x10i32 as u64);
            pc_ = 162;
        }
        166 => {
            call!(0x16046d0, v61);
            pc_ = 168;
        }
        167 => {
            pc_ = 168;
        }
        168 => {
            pc_ = 165;
        }
        169 => {
            call!(0xa9b3a0, rcx, (rd::<u64>((rd::<u64>(v63.wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v60 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x1470i32 as u64)), rdx, v59.wrapping_add((0x18i32 as u64)));
            v64 = (rd::<u64>(fr.at(0x18)) & 0xffffffffffffffe0u64);
            pc_ = if (v64 != (0i32 as u64)) { 172 } else { 173 };
        }
        170 => {
            pc_ = if (v63 != (0i32 as u64)) { 178 } else { 179 };
        }
        171 => {
            pc_ = 159;
        }
        172 => {
            v65 = v64.wrapping_add(0x78);
            v66 = rd::<u32>(v65);
            let t73_ = v66.wrapping_sub((0x100i32 as u32)); wr::<u32>(v65, t73_);
            pc_ = if (v66 == (0x100i32 as u32)) { 175 } else { 176 };
        }
        173 => {
            pc_ = 174;
        }
        174 => {
            pc_ = 171;
        }
        175 => {
            call!(0x16046d0, v64);
            pc_ = 177;
        }
        176 => {
            pc_ = 177;
        }
        177 => {
            pc_ = 174;
        }
        178 => {
            v67 = rd::<u32>((0x78i32 as u64));
            let t75_ = v67.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t75_);
            pc_ = if (v67 == (0x100i32 as u32)) { 181 } else { 182 };
        }
        179 => {
            pc_ = 180;
        }
        180 => {
            pc_ = 171;
        }
        181 => {
            v64 = (0i32 as u64);
            call!(0x16046d0, v64);
            pc_ = 183;
        }
        182 => {
            pc_ = 183;
        }
        183 => {
            pc_ = 180;
        }
        184 => {
            let t81_ = (0i32 as u64); wr::<u64>(fr.at(-0x220), t81_);
            pc_ = 186;
        }
        185 => {
            let t83_ = (rd::<u64>(fr.at(-0x220))).wrapping_sub((1i32 as u64)); wr::<u64>(fr.at(-0x220), t83_);
            pc_ = 186;
        }
        186 => {
            pc_ = if (rd::<u64>(fr.at(-0x220)) != rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x28))) { 187 } else { 188 };
        }
        187 => {
            let t85_ = (rd::<u32>(v68.wrapping_sub((8i32 as u64)))).wrapping_add((1i32 as u32)); wr::<u32>(v68.wrapping_sub((8i32 as u64)), t85_);
            pc_ = 189;
        }
        188 => {
            pc_ = 189;
        }
        189 => {
            v69 = rd::<u64>(fr.at(-0xe8));
            v70 = rd::<u32>(v69.wrapping_sub(0x8));
            let t87_ = v70.wrapping_sub((1i32 as u32)); wr::<u32>(v69.wrapping_sub(0x8), t87_);
            pc_ = if (v70 == (1i32 as u32)) { 190 } else { 191 };
        }
        190 => {
            callp!(u64; rd::<u64>(rd::<u64>(v69.wrapping_sub(0x10))), v69.wrapping_sub(0x10), 1i32);
            pc_ = 192;
        }
        191 => {
            pc_ = 192;
        }
        192 => {
            pc_ = 155;
        }
        193 => {
            v71 = v57.wrapping_sub(0x8);
            v72 = rd::<u32>(v71);
            let t89_ = v72.wrapping_sub((1i32 as u32)); wr::<u32>(v71, t89_);
            v73 = v57.wrapping_sub(0x10);
            pc_ = if (v72 == (1i32 as u32)) { 196 } else { 197 };
        }
        194 => {
            pc_ = 195;
        }
        195 => {
            pc_ = if (rd::<u64>(fr.at(-0x220)) != rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x28))) { 199 } else { 200 };
        }
        196 => {
            callp!(u64; rd::<u64>(rd::<u64>(v73)), v73, 1i32);
            pc_ = 198;
        }
        197 => {
            pc_ = 198;
        }
        198 => {
            pc_ = 195;
        }
        199 => {
            v74 = rd::<u64>(fr.at(-0x230));
            v75 = rd::<u32>(v74.wrapping_sub(0x8));
            let t91_ = v75.wrapping_sub((1i32 as u32)); wr::<u32>(v74.wrapping_sub(0x8), t91_);
            pc_ = if (v75 == (1i32 as u32)) { 202 } else { 203 };
        }
        200 => {
            pc_ = 201;
        }
        201 => {
            pc_ = if (rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x40)) != v56) { 205 } else { 206 };
        }
        202 => {
            callp!(u64; rd::<u64>(rd::<u64>(v74.wrapping_sub(0x10))), v74.wrapping_sub(0x10), 1i32);
            pc_ = 204;
        }
        203 => {
            pc_ = 204;
        }
        204 => {
            pc_ = 201;
        }
        205 => {
            v76 = v57.wrapping_sub(0x8);
            v77 = rd::<u32>(v76);
            let t93_ = v77.wrapping_sub((1i32 as u32)); wr::<u32>(v76, t93_);
            v78 = v57.wrapping_sub(0x10);
            pc_ = if (v77 == (1i32 as u32)) { 208 } else { 209 };
        }
        206 => {
            pc_ = 207;
        }
        207 => {
            pc_ = if (v53 != rd::<u64>((fr.at(-0x1a8)).wrapping_add(0x28))) { 211 } else { 212 };
        }
        208 => {
            callp!(u64; rd::<u64>(rd::<u64>(v78)), v78, 1i32);
            pc_ = 210;
        }
        209 => {
            pc_ = 210;
        }
        210 => {
            pc_ = 207;
        }
        211 => {
            v79 = v54.wrapping_sub(0x8);
            v80 = rd::<u32>(v79);
            let t95_ = v80.wrapping_sub((1i32 as u32)); wr::<u32>(v79, t95_);
            v81 = v54.wrapping_sub(0x10);
            pc_ = if (v80 == (1i32 as u32)) { 214 } else { 215 };
        }
        212 => {
            pc_ = 213;
        }
        213 => {
            v82 = rdx;
            pc_ = 144;
        }
        214 => {
            callp!(u64; rd::<u64>(rd::<u64>(v81)), v81, 1i32);
            pc_ = 216;
        }
        215 => {
            pc_ = 216;
        }
        216 => {
            pc_ = 213;
        }
        217 => {
            v82 = rdx;
            pc_ = 219;
        }
        218 => {
            call!(0xc1b4e0, rcx, fr.at(-0x148), v52);
            v83 = rd::<u128>(fr.at(-0x148));
            v84 = rd::<u64>(fr.at(-0x138));
            v85 = rd::<u64>(fr.at(-0x120));
            let t99_ = { let t97_ = v83; let t98_ = fr.at(-0x1d8); wr::<u128>(t98_, t97_); t97_ }; wr::<u128>(fr.at(-0x258), t99_);
            let t101_ = rd::<u64>(fr.at(-0x138)); wr::<u64>(fr.at(0x18), t101_);
            let t103_ = rd::<u64>(fr.at(-0x138)); wr::<u64>(fr.at(-0x1c8), t103_);
            pc_ = if (v84 != v85) { 220 } else { 221 };
        }
        219 => {
            pc_ = 144;
        }
        220 => {
            v86 = (rd::<u64>(fr.at(-0x148))).wrapping_sub((8i32 as u64));
            let t105_ = (rd::<u32>(v86)).wrapping_add((1i32 as u32)); wr::<u32>(v86, t105_);
            pc_ = 222;
        }
        221 => {
            pc_ = 222;
        }
        222 => {
            v87 = rd::<u64>(fr.at(-0x108));
            pc_ = if (v87 != rd::<u64>(fr.at(-0xf0))) { 223 } else { 224 };
        }
        223 => {
            v88 = (rd::<u64>(fr.at(-0x118))).wrapping_sub((8i32 as u64));
            let t107_ = (rd::<u32>(v88)).wrapping_add((1i32 as u32)); wr::<u32>(v88, t107_);
            pc_ = 225;
        }
        224 => {
            pc_ = 225;
        }
        225 => {
            v89 = rd::<u64>(fr.at(-0x1c8));
            v90 = rd::<u64>(fr.at(-0x1d8));
            pc_ = if (v84 != v87) { 226 } else { 227 };
        }
        226 => {
            pc_ = 229;
        }
        227 => {
            pc_ = 228;
        }
        228 => {
            v94 = rd::<u64>(fr.at(-0x118));
            pc_ = if (v87 != rd::<u64>(fr.at(-0xf0))) { 247 } else { 248 };
        }
        229 => {
            pc_ = if true { 230 } else { 231 };
        }
        230 => {
            pc_ = if (((call!(0xc1bef0, rcx, v90.wrapping_sub(0x10), 1i32)) as u32) == (0i32 as u32)) { 232 } else { 233 };
        }
        231 => {
            pc_ = 228;
        }
        232 => {
            call!(0xa1da10, (rd::<u64>(v90.wrapping_add(0x18)) & 0xfffffffffffffffeu64));
            pc_ = 234;
        }
        233 => {
            pc_ = 234;
        }
        234 => {
            v90 = rd::<u64>(v90);
            let t109_ = v90; wr::<u64>(fr.at(-0x1d8), t109_);
            let t111_ = rd::<u64>(fr.at(0x18)); wr::<u64>(fr.at(-0x238), t111_);
            let t113_ = rd::<u128>(fr.at(-0x258)); wr::<u128>(fr.at(-0x248), t113_);
            pc_ = if (v90 == rd::<u64>(fr.at(-0x1d0))) { 235 } else { 236 };
        }
        235 => {
            v89 = (0i32 as u64);
            pc_ = 237;
        }
        236 => {
            v89 = v89.wrapping_sub((1i32 as u64));
            pc_ = 237;
        }
        237 => {
            v85 = rd::<u64>(fr.at(-0x120));
            let t115_ = v89; wr::<u64>(fr.at(-0x1c8), t115_);
            pc_ = if (v89 != v85) { 238 } else { 239 };
        }
        238 => {
            v91 = v90.wrapping_sub(0x8);
            let t117_ = (rd::<u32>(v91)).wrapping_add((1i32 as u32)); wr::<u32>(v91, t117_);
            pc_ = 240;
        }
        239 => {
            pc_ = 240;
        }
        240 => {
            v92 = rd::<u64>(fr.at(-0x248));
            v93 = rd::<u32>(v92.wrapping_sub(0x8));
            let t119_ = v93.wrapping_sub((1i32 as u32)); wr::<u32>(v92.wrapping_sub(0x8), t119_);
            pc_ = if (v93 == (1i32 as u32)) { 241 } else { 242 };
        }
        241 => {
            callp!(u64; rd::<u64>(rd::<u64>(v92.wrapping_sub(0x10))), v92.wrapping_sub(0x10), 1i32);
            pc_ = 243;
        }
        242 => {
            pc_ = 243;
        }
        243 => {
            pc_ = if (v89 == v87) { 244 } else { 245 };
        }
        244 => {
            pc_ = 231;
        }
        245 => {
            pc_ = 246;
        }
        246 => {
            let t121_ = rd::<u64>(fr.at(-0x1c8)); wr::<u64>(fr.at(0x18), t121_);
            let t123_ = rd::<u128>(fr.at(-0x1d8)); wr::<u128>(fr.at(-0x258), t123_);
            pc_ = 229;
        }
        247 => {
            v95 = rd::<u32>(v94.wrapping_sub(0x8));
            let t125_ = v95.wrapping_sub((1i32 as u32)); wr::<u32>(v94.wrapping_sub(0x8), t125_);
            pc_ = if (v95 == (1i32 as u32)) { 250 } else { 251 };
        }
        248 => {
            pc_ = 249;
        }
        249 => {
            pc_ = if (v89 != v85) { 253 } else { 254 };
        }
        250 => {
            callp!(u64; rd::<u64>(rd::<u64>(v94.wrapping_sub(0x10))), v94.wrapping_sub(0x10), 1i32);
            pc_ = 252;
        }
        251 => {
            pc_ = 252;
        }
        252 => {
            pc_ = 249;
        }
        253 => {
            v96 = v90.wrapping_sub(0x8);
            v97 = rd::<u32>(v96);
            let t127_ = v97.wrapping_sub((1i32 as u32)); wr::<u32>(v96, t127_);
            v98 = v90.wrapping_sub(0x10);
            pc_ = if (v97 == (1i32 as u32)) { 256 } else { 257 };
        }
        254 => {
            pc_ = 255;
        }
        255 => {
            pc_ = if (v87 != rd::<u64>(fr.at(-0xf0))) { 259 } else { 260 };
        }
        256 => {
            callp!(u64; rd::<u64>(rd::<u64>(v98)), v98, 1i32);
            pc_ = 258;
        }
        257 => {
            pc_ = 258;
        }
        258 => {
            pc_ = 255;
        }
        259 => {
            v99 = rd::<u32>(v94.wrapping_sub(0x8));
            let t129_ = v99.wrapping_sub((1i32 as u32)); wr::<u32>(v94.wrapping_sub(0x8), t129_);
            pc_ = if (v99 == (1i32 as u32)) { 262 } else { 263 };
        }
        260 => {
            pc_ = 261;
        }
        261 => {
            pc_ = if (rd::<u64>(fr.at(-0x138)) != v85) { 265 } else { 266 };
        }
        262 => {
            callp!(u64; rd::<u64>(rd::<u64>(v94.wrapping_sub(0x10))), v94.wrapping_sub(0x10), 1i32);
            pc_ = 264;
        }
        263 => {
            pc_ = 264;
        }
        264 => {
            pc_ = 261;
        }
        265 => {
            v100 = rd::<u64>(fr.at(-0x148));
            v101 = rd::<u32>(v100.wrapping_sub(0x8));
            let t131_ = v101.wrapping_sub((1i32 as u32)); wr::<u32>(v100.wrapping_sub(0x8), t131_);
            pc_ = if (v101 == (1i32 as u32)) { 268 } else { 269 };
        }
        266 => {
            pc_ = 267;
        }
        267 => {
            v82 = rd::<u64>(fr.at(0x10));
            pc_ = 219;
        }
        268 => {
            callp!(u64; rd::<u64>(rd::<u64>(v100.wrapping_sub(0x10))), v100.wrapping_sub(0x10), 1i32);
            pc_ = 270;
        }
        269 => {
            pc_ = 270;
        }
        270 => {
            pc_ = 267;
        }
        271 => {
            let t145_ = rd::<u8>(fr.at(-0x250)); wr::<u8>(fr.at(0x10), t145_);
            let t147_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x278), t147_);
            call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0x1e8));
            call!(0x201d930, fr.at(-0x278), fr.at(-0x1e8), fr.at(0x10), 0i32);
            pc_ = if (((((call!(0x201d7c0, fr.at(-0x278), 3i32)) as u8)) as i32) != 0i32) { 278 } else { 279 };
        }
        272 => {
            call!(0x280220, v3, 0i32);
            pc_ = 274;
        }
        273 => {
            pc_ = 274;
        }
        274 => {
            v82 = rdx;
            let t139_ = (0i32 as u8); wr::<u8>(fr.at(-0xc8), t139_);
            let t141_ = rcx.wrapping_add(0xd0); wr::<u64>(fr.at(-0xd0), t141_);
            let t143_ = rd::<u128>(fr.at(-0xd0)); wr::<u128>(fr.at(-0x258), t143_);
            pc_ = 271;
        }
        275 => {
            pc_ = 271;
        }
        276 => {
            pc_ = if ((v114 as i32) != 0x10i32) { 275 } else { 277 };
        }
        277 => {
            pc_ = if (rd::<u32>(v82.wrapping_add((8i32 as u64))) != (0xbi32 as u32)) { 302 } else { 303 };
        }
        278 => {
            v24 = rd::<u64>(fr.at(-0x278));
            pc_ = 280;
        }
        279 => {
            v102 = (rd::<u64>(fr.at(-0x278)) & 0xffffffffffffffe0u64);
            pc_ = if (v102 != (0i32 as u64)) { 281 } else { 282 };
        }
        280 => {
            v104 = (v24 & 0xffffffffffffffe0u64);
            pc_ = if (v104 != (0i32 as u64)) { 287 } else { 288 };
        }
        281 => {
            v103 = rd::<u32>(v102.wrapping_add(0x78));
            let t149_ = v103.wrapping_sub((0x100i32 as u32)); wr::<u32>(v102.wrapping_add(0x78), t149_);
            pc_ = if (v103 == (0x100i32 as u32)) { 284 } else { 285 };
        }
        282 => {
            pc_ = 283;
        }
        283 => {
            let t151_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x278), t151_);
            v24 = (0x10i32 as u64);
            pc_ = 280;
        }
        284 => {
            call!(0x16046d0, v102);
            pc_ = 286;
        }
        285 => {
            pc_ = 286;
        }
        286 => {
            pc_ = 283;
        }
        287 => {
            v105 = (v24 as u8);
            v106 = ((rd::<u8>(fr.at(-0x250))) as u64);
            v107 = rd::<u64>((rd::<u64>(v104.wrapping_add((0x70i32 as u64)))).wrapping_add((((((v105 as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
            v108 = ((rd::<u16>((rd::<u64>(fr.at(-0x258))).wrapping_add(v106.wrapping_mul((2i32 as u64))))) as u64);
            v109 = call!(0xc153c0, rcx, fr.at(-0x1e0), v106);
            call!(0xa990f0, rcx, v107.wrapping_add((0x20i32 as u64)), v109, v108, arg8(fr.at(-0x298), (((((v105 as i32) & 0x1fi32)) as u8)) as u8), v82);
            v24 = call!(0x9b2ea0, fr.at(-0x1e0));
            v110 = (rd::<u64>(fr.at(-0x278)) & 0xffffffffffffffe0u64);
            pc_ = if (v110 != (0i32 as u64)) { 290 } else { 291 };
        }
        288 => {
            pc_ = if (v104 != (0i32 as u64)) { 296 } else { 297 };
        }
        289 => {
            v114 = rd::<u8>(fr.at(-0x250));
            let t157_ = ((((v114 as i32)).wrapping_add(1i32)) as u8); wr::<u8>(fr.at(-0x250), t157_);
            pc_ = 276;
        }
        290 => {
            v111 = v110.wrapping_add(0x78);
            v112 = rd::<u32>(v111);
            let t153_ = v112.wrapping_sub((0x100i32 as u32)); wr::<u32>(v111, t153_);
            pc_ = if (v112 == (0x100i32 as u32)) { 293 } else { 294 };
        }
        291 => {
            pc_ = 292;
        }
        292 => {
            pc_ = 289;
        }
        293 => {
            v24 = call!(0x16046d0, v110);
            pc_ = 295;
        }
        294 => {
            pc_ = 295;
        }
        295 => {
            pc_ = 292;
        }
        296 => {
            v113 = rd::<u32>((0x78i32 as u64));
            let t155_ = v113.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t155_);
            pc_ = if (v113 == (0x100i32 as u32)) { 299 } else { 300 };
        }
        297 => {
            pc_ = 298;
        }
        298 => {
            pc_ = 289;
        }
        299 => {
            v110 = (0i32 as u64);
            v24 = call!(0x16046d0, v110);
            pc_ = 301;
        }
        300 => {
            pc_ = 301;
        }
        301 => {
            pc_ = 298;
        }
        302 => {
            return v24;
        }
        303 => {
            pc_ = 304;
        }
        304 => {
            let t159_ = (((((rd::<u8>(rcx.wrapping_add(0x79))) as i32) & 0xf7i32)) as u8); wr::<u8>(rcx.wrapping_add(0x79), t159_);
            return v24;
        }
        _ => unreachable!(),
    } }
});

port!(0xc1adf0, f_c1adf0(rcx: u64, rdx: u64, r8: u64, r9: u32) -> u64 {
    let fr = Frame::exact(0x1a8);
    let mut v36: u8 = 0;
    let mut v30: u32 = 0;
    let mut v46: u32 = 0;
    let mut v15: u64 = 0;
    let mut v22: u64 = 0;
    let mut v31: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u32 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u32 = 0;
    let mut v7: u64 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u64 = 0;
    let mut v14: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v20: u32 = 0;
    let mut v21: u64 = 0;
    let mut v23: u64 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u32 = 0;
    let mut v27: u32 = 0;
    let mut v28: u64 = 0;
    let mut v29: u64 = 0;
    let mut v32: u32 = 0;
    let mut v33: u32 = 0;
    let mut v34: u32 = 0;
    let mut v35: u64 = 0;
    let mut v37: u8 = 0;
    let mut v38: u64 = 0;
    let mut v39: u64 = 0;
    let mut v40: u64 = 0;
    let mut v41: u8 = 0;
    let mut v42: u64 = 0;
    let mut v43: u64 = 0;
    let mut v44: u64 = 0;
    let mut v45: u64 = 0;
    let mut v47: u64 = 0;
    let mut v48: u64 = 0;
    let mut v49: u64 = 0;
    let mut v50: u32 = 0;
    let t1_ = r9; wr::<u32>((fr.at(0x18)).wrapping_add(0x8), t1_);
    v1 = rd::<u64>(rcx.wrapping_add(0x70));
    v2 = ((((v1 as u32) & (0x1fi32 as u32))) as u64);
    let t3_ = v2; wr::<u64>(fr.at(-0x178), t3_);
    if (((v1 ^ v2) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
        if (v2 >= (0x20i32 as u64)) {
            v3 = rd::<u32>((0x78i32 as u64));
            let t5_ = v3.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t5_);
            if (v3 == (0x100i32 as u32)) {
                call!(0x16046d0, (v2 & 0xffffffffffffffe0u64), 0x78i32);
            }
        }
        v4 = (((((((rd::<u64>(rcx.wrapping_add(0x70)) ^ rd::<u64>(fr.at(-0x178)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
        let t7_ = v4; wr::<u64>(fr.at(-0x178), t7_);
        if (v4 >= (0x20i32 as u64)) {
            v5 = ((v4 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            let t9_ = (rd::<u32>(v5)).wrapping_add((0x100i32 as u32)); wr::<u32>(v5, t9_);
        }
    }
    let t11_ = ((call!(0x63f900, (rd::<u64>(((rd::<u64>(r8) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8); wr::<u8>(fr.at(0x8), t11_);
    call!(0x201da10, fr.at(-0x178), fr.at(0x8));
    v6 = rd::<u32>(call!(0xa3f500, rd::<u64>(rcx.wrapping_add(0x38)), fr.at(-0x108), fr.at(-0x178)));
    v7 = rd::<u64>(fr.at(-0x178));
    let t13_ = v6; wr::<u32>(rdx.wrapping_add(0x48), t13_);
    if (((rd::<u8>((rd::<u64>((rd::<u64>(((v7 & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v7 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x1757i32 as u64)))) as i32) != 0i32) {
        let t15_ = v6; wr::<u32>(rdx.wrapping_add(0x44), t15_);
    }
    if (v6 != (0i32 as u32)) {
        v8 = ((v6.wrapping_sub(rd::<u32>(rdx.wrapping_add(0x44)))) as u64);
        v9 = (rd::<u64>(r8) & 0xfffffffffffffffeu64);
        v10 = rd::<u64>(rcx.wrapping_add(0x38));
        let t17_ = (0i32 as u16); wr::<u16>((fr.at(-0xe8)).wrapping_add(0x8), t17_);
        let t19_ = rcx; wr::<u64>(fr.at(-0xe8), t19_);
        call!(0xc175a0, v10, v8, v9, fr.at(-0xe8));
    }
    v11 = (rd::<u64>(r8) & 0xfffffffffffffffeu64);
    if ((rd::<u64>(v11.wrapping_add(0x8)) != (0i32 as u64)) || (rd::<u64>(v11.wrapping_add(0x198)) == (0i32 as u64))) {
        v12 = call!(0xa1e580, v11, fr.at(-0x100), 0i32);
        call!(0x9b2f70, rdx.wrapping_add(0x28), v12);
        call!(0x9b2ea0, fr.at(-0x100));
        v13 = (rd::<u64>(rdx.wrapping_add(0x28)) & 0xfffffffffffffffeu64);
        v14 = call!(0x201d800, fr.at(-0x178), fr.at(-0xd8));
        call!(0xa22cf0, v13, v14);
        v15 = rdx.wrapping_add(0x28);
    } else {
        call!(0x9b3010, rdx.wrapping_add(0x28), r8);
        v15 = rdx.wrapping_add(0x28);
    }
    v16 = (rd::<u64>(v15) & 0xfffffffffffffffeu64);
    let t21_ = (rd::<u32>(v16.wrapping_add((0x26ci32 as u64)))).wrapping_add((1i32 as u32)); wr::<u32>(v16.wrapping_add((0x26ci32 as u64)), t21_);
    call!(0x63ef50, v16.wrapping_add((0xa8i32 as u64)), rd::<u64>(rcx.wrapping_add(0x38)));
    let t23_ = (0i32 as u8); wr::<u8>(v16.wrapping_add((0x267i32 as u64)), t23_);
    call!(0xa23630, v16);
    v17 = call!(0xa23e10, (rd::<u64>(v15) & 0xfffffffffffffffeu64), ((rd::<u64>(fr.at(-0x178)) & 0xffffffffffffffe0u64)).wrapping_add((0x210i32 as u64)));
    if (v17 != (0i32 as u64)) {
        let t25_ = rd::<u32>(v17.wrapping_add((0x10i32 as u64))); wr::<u32>(rdx.wrapping_add(0x30), t25_);
    }
    v18 = rd::<u64>(fr.at(-0x178));
    v19 = (v18 & 0xffffffffffffffe0u64);
    v20 = rd::<u32>((rd::<u64>((rd::<u64>(v19.wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v18 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x10i32 as u64)));
    if (rd::<u32>(v19.wrapping_add((0x220i32 as u64))) > (0i32 as u32)) {
        call!(0xa24540, fr.at(-0x120), v15, v19);
        let t27_ = (((((rd::<u8>((fr.at(-0x120)).wrapping_add(0x10))) as i32) | 6i32)) as u8); wr::<u8>((fr.at(-0x120)).wrapping_add(0x10), t27_);
        v21 = (rd::<u64>(fr.at(-0x178)) & 0xffffffffffffffe0u64);
        v22 = rd::<u64>(v21.wrapping_add(0x230));
        v23 = ((((rd::<u32>(v21.wrapping_add(0x220))) as u64)).wrapping_shl(5)).wrapping_add(v22);
        if (v22 != v23) {
            'l1: loop {
                if (rd::<u32>(call!(0xa25bf0, fr.at(-0x68), v22.wrapping_add((8i32 as u64)), fr.at(-0x120))) == (0i32 as u32)) {
                    v20 = rd::<u32>(v22);
                    break 'l1;
                }
                v22 = v22.wrapping_add((0x20i32 as u64));
                if (v22 == v23) {
                    break 'l1;
                }
            }
        }
        v24 = rd::<u64>((fr.at(-0x120)).wrapping_add(0x8));
        if (v24 != (0i32 as u64)) {
            call!(0x646570, v24);
            call!(0x1a21c20, v24, 0x18i32);
        }
        call!(0x9b30b0, fr.at(-0x120), 0i32);
        call!(0x9b2ea0, fr.at(-0x120));
        v18 = rd::<u64>(fr.at(-0x178));
    }
    v25 = (v18 & 0xffffffffffffffe0u64);
    v26 = rd::<u32>(v25.wrapping_add(0x254));
    v27 = rd::<u32>(v25.wrapping_add(0x258));
    let t29_ = v26; wr::<u32>(fr.at(-0x150), t29_);
    let t31_ = v27; wr::<u32>((fr.at(-0x150)).wrapping_add(0x4), t31_);
    v28 = call!(0xb61e60, 3i32, v26);
    call!(0x1f22b70, fr.at(-0x150), fr.at(0x18), v28);
    v29 = rd::<u64>(rcx.wrapping_add(0x38));
    let t33_ = (0xci32 as u32); wr::<u32>(fr.at(-0x138), t33_);
    let t35_ = (0i32 as u8); wr::<u8>((fr.at(-0x138)).wrapping_add(0x4), t35_);
    let t37_ = rd::<u64>(((rd::<u64>(fr.at(-0x178)) & 0xffffffffffffffe0u64)).wrapping_add((0x160i32 as u64))); wr::<u64>((fr.at(-0x138)).wrapping_add(0x8), t37_);
    let t41_ = { let t39_ = (0i32 as u32); let t40_ = (fr.at(-0x138)).wrapping_add(0x14); wr::<u32>(t40_, t39_); t39_ }; wr::<u32>((fr.at(-0x138)).wrapping_add(0x10), t41_);
    if ((((rd::<u8>(v29.wrapping_add(0x154))) as i32) & 0x80i32) == 0i32) {
        v30 = (0i32 as u32);
        v31 = (0i32 as u64);
    } else {
        call!(0xa58e90, v29.wrapping_add(0x148), fr.at(-0x138));
        v31 = ((rd::<u32>((fr.at(-0x138)).wrapping_add(0x14))) as u64);
        v30 = rd::<u32>((fr.at(-0x138)).wrapping_add(0x10));
    }
    v32 = (((v31.wrapping_add((0x1000i32 as u64))).wrapping_add((v30 as u64))) as u32);
    v33 = (((((((((((((if ((v32 as i32) < 0i32) { (0i32 as u32) } else { v32 })) as i32)) as u64)).wrapping_mul((((((rd::<u32>(fr.at(0x18))).wrapping_add(v20)) as i32)) as u64))) as i64)).wrapping_shr(12)) as u64)) as u32);
    v34 = (if ((v33 as i32) < 0i32) { (0i32 as u32) } else { v33 });
    let t45_ = { let t43_ = v34; let t44_ = rdx.wrapping_add(0x38); wr::<u32>(t44_, t43_); t43_ }; wr::<u32>(rdx.wrapping_add(0x20), t45_);
    call!(0x9961d0, rd::<u64>(rcx.wrapping_add(0x38)), rd::<u64>(((rd::<u64>(r8) & 0xfffffffffffffffeu64)).wrapping_add((0x248i32 as u64))));
    v35 = rd::<u64>(((rd::<u64>(r8) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)));
    if (((((((((rd::<u8>(v35.wrapping_add(0x258))) as i32)).wrapping_shr(5)) as u8)) as i32) & 1i32) != 0i32) {
        let t47_ = ((call!(0x63f900, v35.wrapping_add(0x238))) as u8); wr::<u8>(rdx.wrapping_add(0x4c), t47_);
        if (((rd::<u32>(((rd::<u64>(fr.at(-0x178)) & 0xffffffffffffffe0u64)).wrapping_add((0x200i32 as u64)))).wrapping_shr(9) & (1i32 as u32)) == (0i32 as u32)) {
            v36 = ((call!(0x63d5c0, (rd::<u64>(((rd::<u64>(r8) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8);
        } else {
            v36 = (0i32 as u8);
        }
        v37 = v36;
        let t49_ = v37; wr::<u8>(rdx.wrapping_add(0x4d), t49_);
        v38 = rd::<u64>(img(0x3388b18));
        let t51_ = (3i32 as u8); wr::<u8>(fr.at(0x10), t51_);
        v39 = rd::<u64>(v38.wrapping_add(0x5e8));
        v40 = call!(0x201d800, fr.at(-0x178), fr.at(-0xd0));
        call!(0x98d910, v39, v40, 3i32, v37, arg32(fr.at(-0x188), (2i32) as u32), arg64(fr.at(-0x180), (fr.at(0x10)) as u64));
    }
    if ((((rd::<u8>(rcx.wrapping_add((0x79i32 as u64)))) as i32) & 1i32) != 0i32) {
        let t53_ = rd::<u32>((rd::<u64>(((rd::<u64>(r8) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x124i32 as u64))); wr::<u32>(fr.at(-0x170), t53_);
        call!(0xb22730, rdx.wrapping_add(0x34), fr.at(-0x170));
    }
    if (rd::<u32>(((rd::<u64>(fr.at(-0x178)) & 0xffffffffffffffe0u64)).wrapping_add((0x298i32 as u64))) == (1i32 as u32)) {
        let t55_ = rd::<u32>(rcx.wrapping_add(0x10)); wr::<u32>(fr.at(-0x16c), t55_);
        call!(0x6c47e0, v15, fr.at(-0x16c));
    }
    v41 = ((call!(0xc1bef0, rcx, rdx, 0i32)) as u8);
    let t57_ = v41; wr::<u8>(rdx.wrapping_add(0x4f), t57_);
    if ((v41 as i32) == 0i32) {
        call!(0x9b2d70, fr.at(-0x148), 0i32, 1i32);
        call!(0xa9bb30, rcx, img(0x37626b8), fr.at(-0x148), rd::<u16>(rcx.wrapping_add((0xf4i32 as u64))));
        call!(0x9b2ea0, fr.at(-0x148));
        v42 = (rcx.wrapping_add((((rd::<u8>(rdx.wrapping_add(0x4d))) as u64)).wrapping_mul((2i32 as u64)))).wrapping_add((0xd0i32 as u64));
        let t59_ = (((((rd::<u16>(v42)) as i32)).wrapping_add(1i32)) as u16); wr::<u16>(v42, t59_);
        let t61_ = (((((rd::<u16>(rcx.wrapping_add((0xf4i32 as u64)))) as i32)).wrapping_add(1i32)) as u16); wr::<u16>(rcx.wrapping_add((0xf4i32 as u64)), t61_);
        if (((rd::<u16>(rcx.wrapping_add((0xf4i32 as u64)))) as i32) == 1i32) {
            call!(0xc16f60, rcx, rdx);
        }
        v43 = call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0xc8));
        let t63_ = (0i32 as u64); wr::<u64>(fr.at(-0x158), t63_);
        call!(0x6344a0, fr.at(-0x158), v43);
        call!(0x1b77990, fr.at(-0xb8), fr.at(-0x158), img(0x37626e0), rd::<u8>(rdx.wrapping_add(0x4c)), arg8(fr.at(-0x188), (rd::<u8>(rdx.wrapping_add(0x4d))) as u8));
        v44 = rd::<u64>(fr.at(-0x158));
        if (v44 != (0i32 as u64)) {
            callp!(u64; rd::<u64>((rd::<u64>(v44)).wrapping_add((0x18i32 as u64))), v44);
        }
        call!(0x1aba6d0, rd::<u64>((rd::<u64>(rcx.wrapping_add(0x38))).wrapping_add((0x210i32 as u64))), fr.at(-0xb8));
        call!(0x9b2ea0, fr.at(-0x78));
        call!(0x1b7b740, fr.at(-0xb8));
        call!(0x9b2d70, fr.at(-0x140), 0i32, 1i32);
        call!(0xa9bb30, rcx, img(0x3762708), fr.at(-0x140), rd::<u16>(rcx.wrapping_add((0xf4i32 as u64))));
        call!(0x9b2ea0, fr.at(-0x140));
    }
    if (rd::<u32>((fr.at(0x18)).wrapping_add(0x8)) == (2i32 as u32)) {
        v45 = rd::<u64>(((rd::<u64>(r8) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)));
        if ((((((((((rd::<u8>(v45.wrapping_add(0x2a8))) as i32)).wrapping_shr(5)) as u8)) as i32) & 1i32) == 0i32) || (((((((((rd::<u8>(v45.wrapping_add(0x2a8))) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32)) {
            v46 = (0i32 as u32);
        } else {
            v46 = rd::<u32>(v45.wrapping_add(0x288));
        }
        let t65_ = v46; wr::<u32>(fr.at(-0x168), t65_);
        call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0xf8));
        let t67_ = rd::<u32>((rd::<u64>(rcx.wrapping_add(0x38))).wrapping_add((0x10i32 as u64))); wr::<u32>(fr.at(-0x164), t67_);
        call!(0xadcf80, fr.at(-0x164), fr.at(-0x168), 3i32, fr.at(-0xf8), arg64(fr.at(-0x188), (rdx.wrapping_add(0x44)) as u64));
        call!(0x201d800, rcx.wrapping_add(0x70), fr.at(-0xf0));
        let t69_ = rd::<u32>((rd::<u64>(rcx.wrapping_add(0x38))).wrapping_add((0x10i32 as u64))); wr::<u32>(fr.at(-0x160), t69_);
        call!(0xadd000, fr.at(-0x160), 3i32, fr.at(-0xf0), rdx.wrapping_add(0x44));
    }
    v47 = callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0xb0i32 as u64))), rcx);
    if (((rd::<u8>(rdx.wrapping_add(0x4f))) as i32) == 2i32) {
        v47 = call!(0xc1b620, rcx, rdx, 0i32, 1i32, arg32(fr.at(-0x188), (2i32) as u32));
    }
    v48 = rd::<u64>(fr.at(-0x178));
    if (v48 < (0x20i32 as u64)) {
        return v47;
    }
    v49 = ((v48 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
    v50 = rd::<u32>(v49);
    let t71_ = v50.wrapping_sub((0x100i32 as u32)); wr::<u32>(v49, t71_);
    if (v50 != (0x100i32 as u32)) {
        return v47;
    }
    return call!(0x16046d0, (v48 & 0xffffffffffffffe0u64));
});

port!(0xc20e80, f_c20e80(rcx: u64, rdx: u64, r8: u32) -> u64 {
    let fr = Frame::exact(0x108);
    let mut v20: u8 = 0;
    let mut v15: u32 = 0;
    let mut v7: u64 = 0;
    let mut v8: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u8 = 0;
    let mut v4: u32 = 0;
    let mut v5: u32 = 0;
    let mut v6: u64 = 0;
    let mut v9: u8 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u64 = 0;
    let mut v14: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u64 = 0;
    let mut v23: u64 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u32 = 0;
    let mut v27: u64 = 0;
    let mut v28: u64 = 0;
    let mut v29: u64 = 0;
    let mut v30: u64 = 0;
    let mut v31: u32 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u32 = 0;
    let mut v35: u64 = 0;
    let mut v36: u64 = 0;
    let mut v37: u64 = 0;
    let mut v38: u64 = 0;
    v1 = rd::<u64>((rd::<u64>(rcx.wrapping_add(0x8))).wrapping_add((0x38i32 as u64)));
    v2 = (rd::<u64>((rd::<u64>(rcx.wrapping_add(0x20))).wrapping_add((0x10i32 as u64))) & 0xfffffffffffffffeu64);
    v3 = ((call!(0x63d5c0, (rd::<u64>(v2.wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)), rdx, v2)) as u8);
    v4 = ((((r8 as i32)).wrapping_shr(31)) as u32);
    v5 = ((r8 ^ v4)).wrapping_sub(v4);
    v6 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((0x44i32 as u64));
    let t1_ = (rd::<u32>(v6)).wrapping_add(v5); wr::<u32>(v6, t1_);
    if (((rd::<u8>(rcx.wrapping_add(0x38))) as i32) != 0i32) {
        v7 = (r8 as u64);
        v8 = ((v7 & 0xffffffffffffff00u64) | (1i32 as u64));
    } else {
        v7 = rd::<u64>(rcx.wrapping_add(0x18));
        if ((((rd::<u8>(v7.wrapping_add((0x130i32 as u64)))) as i32) == 0i32) || (r8 == (0i32 as u32))) {
            v8 = ((v7 & 0xffffffffffffff00u64) | (0i32 as u64));
        } else {
            v8 = ((v7 & 0xffffffffffffff00u64) | (1i32 as u64));
        }
    }
    v9 = (v8 as u8);
    let t3_ = v9; wr::<u8>(rcx.wrapping_add(0x38), t3_);
    if ((((rd::<u8>(rcx.wrapping_add(0x28))) as i32) != 0i32) || ((v9 as i32) != 0i32)) {
        v8 = ((v8 & 0xffffffffffffff00u64) | (1i32 as u64));
    }
    let t5_ = (v8 as u8); wr::<u8>(rcx.wrapping_add(0x28), t5_);
    v10 = (rd::<u64>(rcx.wrapping_add(0x20))).wrapping_add((0x58i32 as u64));
    let t7_ = (rd::<u32>(v10)).wrapping_add(r8); wr::<u32>(v10, t7_);
    if (((rd::<u8>((rd::<u64>(rcx.wrapping_add(0x18))).wrapping_add((0x158i32 as u64)))) as i32) != 0i32) {
        let t9_ = (1i32 as u8); wr::<u8>((rd::<u64>(rcx.wrapping_add(0x20))).wrapping_add((0x60i32 as u64)), t9_);
    }
    if ((((((call!(0xa27800, v1, 0i32, v3, 0i32)) as u8)) as i32) == 0i32) && (r8 != (0i32 as u32))) {
        v11 = ((((0i32 as u32)).wrapping_sub(r8)) as u64);
        call!(0xa1d720, (rd::<u64>((rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((0x28i32 as u64))) & 0xfffffffffffffffeu64), v11);
        v12 = ((rd::<u8>(v1.wrapping_add(0x44))) as u64);
        call!(0x201d800, (rd::<u64>(rcx.wrapping_add(0x8))).wrapping_add((0x70i32 as u64)), fr.at(-0xd8));
        call!(0x959dc0, fr.at(-0xd8), v12, rd::<u32>((rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((0x44i32 as u64))), v11);
    }
    v13 = rd::<u64>(rcx.wrapping_add(0x30));
    call!(0xc1a220, rd::<u64>(rcx.wrapping_add(0x8)), img(0x3762828), v13.wrapping_add(0x28), rd::<u8>(v13.wrapping_add(0x4c)), arg8(fr.at(-0xe8), (rd::<u8>(v13.wrapping_add(0x4d))) as u8));
    if (r8 != (0i32 as u32)) {
        v14 = rd::<u64>(((rd::<u64>((rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((0x28i32 as u64))) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)));
        if (((((((((rd::<u8>(v14.wrapping_add(0x2a8))) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) {
            v15 = (0i32 as u32);
        } else {
            v15 = rd::<u32>(v14.wrapping_add(0x288));
        }
        v16 = rd::<u64>(rcx.wrapping_add(0x20));
        v17 = (rd::<u64>(rcx.wrapping_add(0x8))).wrapping_add((0x70i32 as u64));
        let t11_ = v15; wr::<u32>(fr.at(0x18), t11_);
        let t13_ = ((0i32 as u32)).wrapping_sub(r8); wr::<u32>(fr.at(0x8), t13_);
        call!(0x201d800, v17, fr.at(-0xd0));
        let t15_ = rd::<u32>(v1.wrapping_add(0x10)); wr::<u32>(fr.at(0x10), t15_);
        call!(0xadd330, fr.at(0x10), fr.at(-0xd0), fr.at(0x8), v16.wrapping_add((0x18i32 as u64)), arg64(fr.at(-0xe8), (fr.at(0x18)) as u64));
    }
    v18 = call!(0x5f2f90, (rd::<u64>(rcx.wrapping_add(0x18))).wrapping_add((0x90i32 as u64)), fr.at(-0x90), rd::<u8>((rd::<u64>(((rd::<u64>(rdx) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x13ci32 as u64))));
    v19 = call!(0xb2f150, fr.at(-0x88), v18, rdx);
    if (((((rd::<u8>(rcx.wrapping_add(0x28))) as i32) != 0i32) || (r8 != (0i32 as u32))) || (rd::<u32>(fr.at(-0x88)) == (0i32 as u32))) {
        v20 = ((((v19 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
    } else {
        v20 = ((((v19 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
    }
    let t17_ = v20; wr::<u8>(rcx.wrapping_add(0x28), t17_);
    v21 = rd::<u64>(rcx.wrapping_add(0x30));
    if (((rd::<u8>(v21.wrapping_add((0x4fi32 as u64)))) as i32) != 0i32) {
        return v21;
    }
    v22 = rd::<u64>(rcx.wrapping_add(0x18));
    let t19_ = (0i32 as u32); wr::<u32>(fr.at(-0xb8), t19_);
    let t21_ = (0x10i32 as u64); wr::<u64>((fr.at(-0xb8)).wrapping_add(0x8), t21_);
    call!(0x63d3c0, fr.at(-0xa8));
    let t23_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0xa8)).wrapping_add(0xc), t23_);
    let t25_ = (0xfi32 as u16); wr::<u16>((fr.at(-0xa8)).wrapping_add(0x10), t25_);
    call!(0x63ef50, fr.at(-0xb8), v1);
    v23 = rd::<u64>(rcx.wrapping_add(0x30));
    call!(0x9e0800, rd::<u8>(v23.wrapping_add(0x4d)), v23.wrapping_add(0x28), fr.at(-0xb8), v22.wrapping_add((0x160i32 as u64)), arg32(fr.at(-0xe8), (v5) as u32));
    v24 = rd::<u64>((fr.at(-0xb8)).wrapping_add(0x8));
    if (v24 >= (0x20i32 as u64)) {
        v25 = ((v24 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
        v26 = rd::<u32>(v25);
        let t27_ = v26.wrapping_sub((0x100i32 as u32)); wr::<u32>(v25, t27_);
        if (v26 == (0x100i32 as u32)) {
            call!(0x16046d0, (v24 & 0xffffffffffffffe0u64));
        }
    }
    v27 = rd::<u64>(rcx.wrapping_add(0x8));
    let t29_ = (0x10i32 as u64); wr::<u64>((fr.at(0x18)).wrapping_add(0x8), t29_);
    v28 = v27.wrapping_add(0x70);
    v29 = (((rd::<u32>(v28) & (0x1fi32 as u32))) as u64);
    let t31_ = v29; wr::<u64>((fr.at(0x18)).wrapping_add(0x8), t31_);
    if (((rd::<u64>(v28) ^ v29) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
        if (v29 >= (0x20i32 as u64)) {
            v30 = (v29 & 0xffffffffffffffe0u64);
            v31 = rd::<u32>((0x78i32 as u64));
            let t33_ = v31.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t33_);
            if (v31 == (0x100i32 as u32)) {
                call!(0x16046d0, v30, 0x78i32);
            }
            v29 = rd::<u64>((fr.at(0x18)).wrapping_add(0x8));
        }
        v29 = (((((((v29 ^ rd::<u64>(v28))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(v28));
        let t35_ = v29; wr::<u64>((fr.at(0x18)).wrapping_add(0x8), t35_);
        if (v29 >= (0x20i32 as u64)) {
            v32 = ((v29 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            let t37_ = (rd::<u32>(v32)).wrapping_add((0x100i32 as u32)); wr::<u32>(v32, t37_);
            v29 = rd::<u64>((fr.at(0x18)).wrapping_add(0x8));
        }
    }
    v33 = (v29 & 0xffffffffffffffe0u64);
    if (v29 >= (0x20i32 as u64)) {
        v34 = rd::<u32>(v33.wrapping_add(0x78));
        let t39_ = v34.wrapping_sub((0x100i32 as u32)); wr::<u32>(v33.wrapping_add(0x78), t39_);
        if (v34.wrapping_sub((0x100i32 as u32)) == (0i32 as u32)) {
            call!(0x16046d0, v33);
        }
    }
    if (((((rd::<u8>((rd::<u64>(rcx.wrapping_add(0x18))).wrapping_add((0x132i32 as u64)))) as i32) != 0i32) || (rd::<u32>((rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((0x48i32 as u64))) != (0i32 as u32))) || (((((rd::<u32>(v33.wrapping_add(0x160))) as u64)).wrapping_shr(10) & (1i32 as u64)) != (0i32 as u64))) {
        if ((r8 as i32) < 0i32) {
            v35 = (rd::<u64>(rcx.wrapping_add(0x20))).wrapping_add((0x5ci32 as u64));
            let t41_ = (rd::<u32>(v35)).wrapping_add(v5); wr::<u32>(v35, t41_);
        }
    }
    v21 = rd::<u64>(rcx.wrapping_add(0x30));
    if (rd::<u32>(v21.wrapping_add((0x48i32 as u64))) == (0i32 as u32)) {
        return v21;
    }
    v36 = rd::<u64>(rcx.wrapping_add(0x8));
    v37 = (rd::<u64>(rdx) & 0xfffffffffffffffeu64);
    let t43_ = (0i32 as u16); wr::<u16>((fr.at(-0xc8)).wrapping_add(0x8), t43_);
    let t45_ = v36; wr::<u64>(fr.at(-0xc8), t45_);
    call!(0xc175a0, v1, r8, v37, fr.at(-0xc8));
    v38 = rd::<u64>(rcx.wrapping_add(0x30));
    v21 = ((rd::<u32>(v38.wrapping_add(0x48))) as u64);
    if (((rd::<u32>(v38.wrapping_add(0x44))) as i32) < ((rd::<u32>(v38.wrapping_add(0x48))) as i32)) {
        return v21;
    }
    call!(0xc1a220, rd::<u64>(rcx.wrapping_add(0x8)), img(0x37627f8), v38.wrapping_add(0x28), rd::<u8>(v38.wrapping_add(0x4c)), arg8(fr.at(-0xe8), (rd::<u8>(v38.wrapping_add(0x4d))) as u8));
    v21 = call!(0xa96180, rd::<u64>(rcx.wrapping_add(0x8)), fr.at(-0x68), (rd::<u64>(rcx.wrapping_add(0x18))).wrapping_add((0x128i32 as u64)), (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((0x28i32 as u64)), arg16(fr.at(-0xe8), (0i32) as u16));
    if (rd::<u32>(v21) != (0i32 as u32)) {
        return v21;
    }
    let t47_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x28), t47_);
    return v21;
});

port!(0xc38f40, f_c38f40(rcx: u64, rdx: u64) -> u64 {
    let fr = Frame::exact(0x198);
    let mut v13: u64 = 0;
    let mut v15: u64 = 0;
    let mut v18: u64 = 0;
    let mut v30: u64 = 0;
    let mut v31: u64 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v36: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u8 = 0;
    let mut v3: u64 = 0;
    let mut v4: u8 = 0;
    let mut v5: u64 = 0;
    let mut v6: u8 = 0;
    let mut v7: u64 = 0;
    let mut v8: u32 = 0;
    let mut v9: u64 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: bool = false;
    let mut v14: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v19: u64 = 0;
    let mut v20: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u64 = 0;
    let mut v23: u64 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u32 = 0;
    let mut v27: u32 = 0;
    let mut v28: u64 = 0;
    let mut v29: u64 = 0;
    let mut v34: u64 = 0;
    let mut v35: u64 = 0;
    let mut v37: u64 = 0;
    let mut v38: u64 = 0;
    let mut v39: u32 = 0;
    let mut v40: u32 = 0;
    if ((rd::<u64>(rcx.wrapping_add(0xd0)) & 0xfffffffffffffffeu64) == (0i32 as u64)) {
        return fr.at(0x0);
    }
    v1 = rd::<u64>(rdx);
    if (rd::<u64>(v1.wrapping_add(0x8)) != (0i32 as u64)) {
        if (((((call!(0x5f1510, v1.wrapping_add(0x8))) as u8)) as i32) == 0i32) {
            call!(0xa96180, rcx, fr.at(-0x58), v1.wrapping_add(0x8), rcx.wrapping_add(0xd0), arg16(fr.at(-0x178), (0i32) as u16));
        }
    }
    if (rd::<u64>(v1.wrapping_add(0x10)) != (0i32 as u64)) {
        if (((((call!(0x5f1210, v1.wrapping_add(0x10))) as u8)) as i32) == 0i32) {
            let t1_ = rd::<u64>(v1.wrapping_add(0x10)); wr::<u64>(rcx.wrapping_add(0xb8), t1_);
        }
    }
    v2 = ((call!(0x63f900, (rd::<u64>(((rd::<u64>(rcx.wrapping_add(0xd0)) & 0xfffffffffffffffeu64)).wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8);
    v3 = (rd::<u64>(rcx.wrapping_add(0xd0)) & 0xfffffffffffffffeu64);
    let t3_ = v2; wr::<u8>(fr.at(0x18), t3_);
    v4 = ((call!(0x63d5c0, (rd::<u64>(v3.wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)))) as u8);
    v5 = rd::<u64>(rcx.wrapping_add(0x70));
    v6 = v4;
    let t5_ = v4; wr::<u8>(fr.at(0x8), t5_);
    v7 = ((((v5 as u32) & (0x1fi32 as u32))) as u64);
    let t7_ = v7; wr::<u64>(fr.at(-0x158), t7_);
    if (((v5 ^ v7) & 0xffffffffffffffe0u64) != (0i32 as u64)) {
        if (v7 >= (0x20i32 as u64)) {
            v8 = rd::<u32>((0x78i32 as u64));
            let t9_ = v8.wrapping_sub((0x100i32 as u32)); wr::<u32>((0x78i32 as u64), t9_);
            if (v8 == (0x100i32 as u32)) {
                call!(0x16046d0, (v7 & 0xffffffffffffffe0u64), (v7 & 0xffffffffffffffe0u64));
            }
        }
        v9 = (((((((rd::<u64>(rcx.wrapping_add(0x70)) ^ rd::<u64>(fr.at(-0x158)))) as u32) & (0x1fi32 as u32))) as u64) ^ rd::<u64>(rcx.wrapping_add(0x70)));
        let t11_ = v9; wr::<u64>(fr.at(-0x158), t11_);
        if (v9 >= (0x20i32 as u64)) {
            v10 = ((v9 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            let t13_ = (rd::<u32>(v10)).wrapping_add((0x100i32 as u32)); wr::<u32>(v10, t13_);
        }
    }
    v11 = rd::<u64>(v1);
    v12 = (v11 != (0i32 as u64));
    if v12 {
        v13 = v11.wrapping_add((0x18i32 as u64));
    } else {
        v13 = img(0x2f2f7d0);
    }
    if (rd::<u32>(v13) >= (4i32 as u32)) {
        v14 = (if v12 { (if (v11 == (0i32 as u64)) { (0x18i32 as u64) } else { v11.wrapping_add((0x18i32 as u64)) }) } else { img(0x2f2f7d0) });
        v15 = v14.wrapping_add((8i32 as u64));
        if (((rd::<u32>(v14.wrapping_add((4i32 as u64)))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) {
            v15 = rd::<u64>(v15);
        }
        v16 = (((rd::<u32>(v14)) as u64)).wrapping_shr(2);
        let t15_ = v15; wr::<u64>(fr.at(-0x138), t15_);
        let t17_ = v16; wr::<u64>((fr.at(-0x138)).wrapping_add(0x8), t17_);
        call!(0x1b2ad50, fr.at(-0xe8), fr.at(-0x138), 0x48i32, 1i32);
        v17 = call!(0x201d800, fr.at(-0x158), fr.at(-0x118));
        if (rd::<u64>(v17) == (0i32 as u64)) {
            if ((rd::<u32>(img(0x338abb0)) & (1i32 as u32)) == (0i32 as u32)) {
                let t19_ = (0i32 as u64); wr::<u64>(img(0x338aba8), t19_);
                let t21_ = (rd::<u32>(img(0x338abb0)) | (1i32 as u32)); wr::<u32>(img(0x338abb0), t21_);
                call!(0x1a21ec4, img(0x25d2650));
            }
            v18 = img(0x338aba8);
        } else {
            v18 = (rd::<u64>(v17)).wrapping_add((0x30i32 as u64));
        }
        let t23_ = (0i32 as u64); wr::<u64>(fr.at(-0x150), t23_);
        v19 = rd::<u64>(v18);
        if (v19 != (0i32 as u64)) {
            callp!(u64; rd::<u64>((rd::<u64>(v19)).wrapping_add((0x10i32 as u64))), v19);
            v20 = rd::<u64>(fr.at(-0x150));
            if (v20 != (0i32 as u64)) {
                callp!(u64; rd::<u64>((rd::<u64>(v20)).wrapping_add((0x18i32 as u64))), v20);
            }
        }
        let t25_ = rd::<u64>(v18); wr::<u64>(fr.at(-0x150), t25_);
        call!(0x1b77a50, fr.at(-0xb8), fr.at(-0x150), fr.at(-0xe8), rcx.wrapping_add(0xd0), arg8(fr.at(-0x178), (rd::<u8>(fr.at(0x18))) as u8), arg8(fr.at(-0x170), (rd::<u8>(fr.at(0x8))) as u8), arg64(fr.at(-0x168), (rdx.wrapping_add(0x14)) as u64));
        v21 = rd::<u64>(fr.at(-0x150));
        if (v21 != (0i32 as u64)) {
            callp!(u64; rd::<u64>((rd::<u64>(v21)).wrapping_add((0x18i32 as u64))), v21);
        }
        call!(0x1aba6d0, rd::<u64>((rd::<u64>(rcx.wrapping_add(0x38))).wrapping_add((0x210i32 as u64))), fr.at(-0xb8));
        v22 = (rd::<u64>(((rd::<u64>(fr.at(-0x158)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((((rd::<u64>(fr.at(-0x158))) as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64)));
        v23 = rd::<u64>(v22);
        v24 = rd::<u64>(v22);
        let t27_ = rd::<u32>((rd::<u64>(rcx.wrapping_add(0x38))).wrapping_add((0x10i32 as u64))); wr::<u32>(fr.at(0x20), t27_);
        v25 = call!(0x201d800, fr.at(-0x158), fr.at(-0x110));
        v26 = rd::<u32>(v23.wrapping_add(0x10));
        v27 = rd::<u32>(v24.wrapping_add(0x14));
        call!(0xadddf0, v1, fr.at(0x20), v25, rdx.wrapping_add(0x14), arg32(fr.at(-0x178), (rd::<u32>(rdx.wrapping_add(0xc))) as u32), arg32(fr.at(-0x170), (rd::<u32>(rdx.wrapping_add(0x10))) as u32), arg32(fr.at(-0x168), (v27) as u32), arg32(fr.at(-0x160), (v26) as u32));
        call!(0x9b2ea0, fr.at(-0x78));
        call!(0x1b7b740, fr.at(-0xb8));
        call!(0x1b2af70, fr.at(-0xe8));
        v6 = rd::<u8>(fr.at(0x8));
    }
    v28 = (rd::<u64>(fr.at(-0x158)) & 0xffffffffffffffe0u64);
    v29 = (((rd::<u32>(v28.wrapping_add(0x160))) as u64)).wrapping_shr(12);
    if ((v29 & (1i32 as u64)) != (0i32 as u64)) {
        if (rd::<u64>(v1) == (0i32 as u64)) {
            v30 = img(0x2f2f7d0);
        } else {
            v30 = (rd::<u64>(v1)).wrapping_add((0x18i32 as u64));
        }
        v31 = v30.wrapping_add((8i32 as u64));
        if (((rd::<u32>(v30.wrapping_add((4i32 as u64)))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) {
            v31 = rd::<u64>(v31);
        }
        let t29_ = (((rd::<u32>(v30)) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x140), t29_);
        let t31_ = v31; wr::<u64>(fr.at(-0x148), t31_);
        let t33_ = rd::<u128>(fr.at(-0x148)); wr::<u128>(fr.at(-0x108), t33_);
        if (rd::<u64>(v28.wrapping_add(0x1c0)) == (0i32 as u64)) {
            v32 = img(0x2f2f7d0);
        } else {
            v32 = (rd::<u64>(v28.wrapping_add(0x1c0))).wrapping_add((0x18i32 as u64));
        }
        v33 = v32.wrapping_add((8i32 as u64));
        if (((rd::<u32>(v32.wrapping_add((4i32 as u64)))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) {
            v33 = rd::<u64>(v33);
        }
        let t35_ = (((rd::<u32>(v32)) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x140), t35_);
        v34 = ((rd::<u32>(rdx.wrapping_add(0x8))) as u64);
        let t37_ = v33; wr::<u64>(fr.at(-0x148), t37_);
        let t39_ = rd::<u128>(fr.at(-0x148)); wr::<u128>(fr.at(-0xf8), t39_);
        v35 = rd::<u64>((img(0x2f743e8)).wrapping_add(v34.wrapping_mul(8)));
        let t41_ = v35; wr::<u64>(fr.at(-0x128), t41_);
        v36 = 0xffffffffffffffffu64;
        'l1: loop {
            'l2: {
                v36 = v36.wrapping_add((1i32 as u64));
            }
            if !((((rd::<u8>(v35.wrapping_add(v36))) as i32) != 0i32)) { break 'l1; }
        }
        let t43_ = v36; wr::<u64>((fr.at(-0x128)).wrapping_add(0x8), t43_);
        v29 = call!(0x73beb0, v6, fr.at(-0xf8), fr.at(-0x108), fr.at(-0x128), arg32(fr.at(-0x178), (rd::<u32>(rdx.wrapping_add(0xc))) as u32), arg32(fr.at(-0x170), (rd::<u32>(rdx.wrapping_add(0x10))) as u32));
    }
    v37 = rd::<u64>(fr.at(-0x158));
    if (v37 < (0x20i32 as u64)) {
        return v29;
    }
    v38 = ((v37 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
    v39 = rd::<u32>(v38);
    let t45_ = v39.wrapping_sub((0x100i32 as u32)); wr::<u32>(v38, t45_);
    v40 = v39.wrapping_sub((0x100i32 as u32));
    v29 = (v40 as u64);
    if (v40 != (0i32 as u32)) {
        return v29;
    }
    return call!(0x16046d0, (v37 & 0xffffffffffffffe0u64));
});

port!(0xcba3a0, f_cba3a0(rcx: u64) -> u64 {
    let fr = Frame::exact(0x218);
    let mut v7: u8 = 0;
    let mut v52: u8 = 0;
    let mut v35: u32 = 0;
    let mut v42: u32 = 0;
    let mut v47: u32 = 0;
    let mut v54: u32 = 0;
    let mut v56: u32 = 0;
    let mut v58: u32 = 0;
    let mut v65: u32 = 0;
    let mut v55: u64 = 0;
    let mut v67: u64 = 0;
    let mut v68: u64 = 0;
    let mut v69: u64 = 0;
    let mut v71: u64 = 0;
    let mut v14: u64 = 0;
    let mut v13: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u16 = 0;
    let mut v8: u16 = 0;
    let mut v9: u64 = 0;
    let mut v10: u16 = 0;
    let mut v11: u32 = 0;
    let mut v12: u64 = 0;
    let mut v15: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u32 = 0;
    let mut v20: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u32 = 0;
    let mut v23: u32 = 0;
    let mut v24: u32 = 0;
    let mut v25: u32 = 0;
    let mut v26: u32 = 0;
    let mut v27: u32 = 0;
    let mut v28: u8 = 0;
    let mut v29: u8 = 0;
    let mut v30: u8 = 0;
    let mut v31: bool = false;
    let mut v32: u8 = 0;
    let mut v36: u32 = 0;
    let mut v37: u32 = 0;
    let mut v38: u32 = 0;
    let mut v39: u32 = 0;
    let mut v40: u32 = 0;
    let mut v41: u32 = 0;
    let mut v43: u32 = 0;
    let mut v44: u32 = 0;
    let mut v45: u32 = 0;
    let mut v46: u32 = 0;
    let mut v48: u32 = 0;
    let mut v49: u32 = 0;
    let mut v50: u32 = 0;
    let mut v51: u64 = 0;
    let mut v53: u32 = 0;
    let mut v57: u64 = 0;
    let mut v59: u32 = 0;
    let mut v60: u64 = 0;
    let mut v61: u128 = 0;
    let mut v62: u128 = 0;
    let mut v63: u128 = 0;
    let mut v64: u64 = 0;
    let mut v66: u64 = 0;
    let mut v70: u64 = 0;
    let mut v72: u64 = 0;
    let mut v73: u32 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            let t1_ = rcx; wr::<u64>(fr.at(0x8), t1_);
            v1 = rd::<u64>(rcx.wrapping_add(0x10));
            let t3_ = v1; wr::<u64>(fr.at(-0x188), t3_);
            v2 = rd::<u64>(v1.wrapping_add(0x40));
            let t5_ = v2; wr::<u64>(fr.at(-0x1c8), t5_);
            v3 = v1.wrapping_add(0x13);
            let t7_ = (1i32 as u8); wr::<u8>(v3, t7_);
            v4 = 0xffffffffffffffffu64;
            pc_ = 1;
        }
        1 => {
            v4 = v4.wrapping_add((1i32 as u64));
            pc_ = 2;
        }
        2 => {
            pc_ = if (((rd::<u8>(v2.wrapping_add(v4))) as i32) != 0i32) { 1 } else { 3 };
        }
        3 => {
            let t9_ = v4; wr::<u64>((fr.at(-0x1c8)).wrapping_add(0x8), t9_);
            call!(0x280b20, fr.at(-0x168), 0x104i32, fr.at(-0x1c8), 0i32);
            let t11_ = (rd::<u32>(fr.at(-0x168))).wrapping_shr(2); wr::<u32>(fr.at(-0x58), t11_);
            let t13_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x54), t13_);
            let t15_ = 0xffffffffu32; wr::<u32>(fr.at(-0x4c), t15_);
            let t17_ = ((call!(0xca6970, fr.at(-0x168))) as u32); wr::<u32>(rcx.wrapping_add(0x6c), t17_);
            pc_ = if ((rd::<u32>(fr.at(-0x164)) & (3i32 as u32)) == (3i32 as u32)) { 4 } else { 5 };
        }
        4 => {
            call!(0x280220, rd::<u64>(fr.at(-0x160)), 0i32);
            pc_ = 6;
        }
        5 => {
            pc_ = 6;
        }
        6 => {
            v5 = v1.wrapping_add(0x72);
            v6 = rd::<u16>(v5);
            pc_ = if ((((((((v6 as i32)).wrapping_shr(10)) as u16)) as i32) & 1i32) == 0i32) { 7 } else { 8 };
        }
        7 => {
            v7 = (0i32 as u8);
            pc_ = 9;
        }
        8 => {
            v7 = (((((((v6 as u8)) as u64) & 0xffffffffffffff00u64) | ((((((((((((((v6 as u8)) as i32)).wrapping_shr(7)) as u8)) as i32) ^ 0xffi32) & 1i32)) as u8)) as u64))) as u8);
            pc_ = 9;
        }
        9 => {
            v8 = rd::<u16>(rcx.wrapping_add(0x30));
            v9 = (((v8 as u64) & 0xffffffffffff0000u64) | ((((((v8 as i32) | 0x402i32)) as u16)) as u64));
            let t19_ = ((((v8 as i32) | 0x402i32)) as u16); wr::<u16>(v5, t19_);
            pc_ = if ((v7 as i32) != 0i32) { 10 } else { 11 };
        }
        10 => {
            v10 = (((((v8 as i32) | 0x402i32) & 0xff7fi32)) as u16);
            v9 = (((v8 as u64) & 0xffffffffffff0000u64) | (v10 as u64));
            let t21_ = v10; wr::<u16>(v5, t21_);
            pc_ = 12;
        }
        11 => {
            pc_ = 12;
        }
        12 => {
            pc_ = if ((((((((((v9 as u8)) as i32)).wrapping_shr(7)) as u8)) as i32) & 1i32) != 0i32) { 13 } else { 14 };
        }
        13 => {
            let t23_ = (4i32 as u8); wr::<u8>(v3, t23_);
            return call!(0xc9c7e0, v1, 0x402i32);
        }
        14 => {
            pc_ = 15;
        }
        15 => {
            v11 = rd::<u32>(rcx.wrapping_add(0x6c));
            v12 = (v11 as u64);
            pc_ = if (((v11 & 0xfffffff9u32) != (0i32 as u32)) || (v11 == (6i32 as u32))) { 16 } else { 17 };
        }
        16 => {
            let t25_ = (0i32 as u8); wr::<u8>(rcx.wrapping_add(0x60), t25_);
            let t27_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x4c), t27_);
            return v12;
        }
        17 => {
            pc_ = 18;
        }
        18 => {
            v12 = call!(0x13f7960, rd::<u64>((rd::<u64>(img(0x3764418))).wrapping_add((0x60i32 as u64))), rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = if ((((v12 as u8)) as i32) == 0i32) { 19 } else { 20 };
        }
        19 => {
            pc_ = if (rd::<u32>(rcx.wrapping_add(0x6c)) == (0i32 as u32)) { 22 } else { 23 };
        }
        20 => {
            pc_ = if ((rcx == 0xffffffffffffff9cu64) || ((((rd::<u8>(v1.wrapping_add(0x75))) as i32) & 4i32) != 0i32)) { 35 } else { 36 };
        }
        21 => {
            pc_ = if ((rd::<u32>(rcx.wrapping_add(0x64)) & (0xf000000i32 as u32)) == (0i32 as u32)) { 65 } else { 66 };
        }
        22 => {
            v12 = call!(0x13f7590, rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = 24;
        }
        23 => {
            pc_ = if (rd::<u32>(rcx.wrapping_add(0x6c)) == (2i32 as u32)) { 25 } else { 26 };
        }
        24 => {
            pc_ = if (((((v12 as u8)) as i32) == 0i32) || (rcx == 0xffffffffffffff9cu64)) { 32 } else { 33 };
        }
        25 => {
            v12 = call!(0x13f77b0, rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = 27;
        }
        26 => {
            pc_ = if (rd::<u32>(rcx.wrapping_add(0x6c)) != (4i32 as u32)) { 28 } else { 29 };
        }
        27 => {
            pc_ = 24;
        }
        28 => {
            pc_ = 31;
        }
        29 => {
            pc_ = 30;
        }
        30 => {
            v12 = call!(0x13f7120, rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = 27;
        }
        31 => {
            let t29_ = (0i32 as u8); wr::<u8>(rcx.wrapping_add(0x60), t29_);
            let t31_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x4c), t31_);
            v13 = v1.wrapping_add(0x68);
            v14 = rd::<u64>(v13);
            callp!(u64; rd::<u64>((rd::<u64>(v14)).wrapping_add((0x18i32 as u64))), v14);
            let t33_ = img(0x2f74c80); wr::<u64>(v13, t33_);
            return img(0x2f74c80);
        }
        32 => {
            let t35_ = (0i32 as u8); wr::<u8>(rcx.wrapping_add(0x60), t35_);
            let t37_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x4c), t37_);
            v13 = v1.wrapping_add(0x68);
            v14 = rd::<u64>(v13);
            callp!(u64; rd::<u64>((rd::<u64>(v14)).wrapping_add((0x18i32 as u64))), v14);
            let t39_ = img(0x2f74c80); wr::<u64>(v13, t39_);
            return img(0x2f74c80);
        }
        33 => {
            pc_ = 34;
        }
        34 => {
            pc_ = 21;
        }
        35 => {
            pc_ = if (rd::<u32>(rcx.wrapping_add(0x6c)) == (0i32 as u32)) { 38 } else { 39 };
        }
        36 => {
            pc_ = 37;
        }
        37 => {
            pc_ = 21;
        }
        38 => {
            v12 = call!(0x13f7590, rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = if ((((v12 as u8)) as i32) == 0i32) { 41 } else { 42 };
        }
        39 => {
            pc_ = if (rd::<u32>(rcx.wrapping_add(0x6c)) == (2i32 as u32)) { 47 } else { 48 };
        }
        40 => {
            pc_ = 37;
        }
        41 => {
            pc_ = 31;
        }
        42 => {
            pc_ = 43;
        }
        43 => {
            pc_ = if (rcx == 0xffffffffffffff9cu64) { 44 } else { 45 };
        }
        44 => {
            pc_ = 31;
        }
        45 => {
            pc_ = 46;
        }
        46 => {
            pc_ = 40;
        }
        47 => {
            v12 = call!(0x13f77b0, rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = if ((((v12 as u8)) as i32) == 0i32) { 50 } else { 51 };
        }
        48 => {
            pc_ = if (rd::<u32>(rcx.wrapping_add(0x6c)) != (4i32 as u32)) { 56 } else { 57 };
        }
        49 => {
            pc_ = 40;
        }
        50 => {
            pc_ = 31;
        }
        51 => {
            pc_ = 52;
        }
        52 => {
            pc_ = if (rcx == 0xffffffffffffff9cu64) { 53 } else { 54 };
        }
        53 => {
            pc_ = 31;
        }
        54 => {
            pc_ = 55;
        }
        55 => {
            pc_ = 49;
        }
        56 => {
            pc_ = 31;
        }
        57 => {
            v12 = call!(0x13f7120, rd::<u64>(rcx.wrapping_add(0x38)), rcx.wrapping_add(0x64));
            pc_ = if ((((v12 as u8)) as i32) == 0i32) { 59 } else { 60 };
        }
        58 => {
            pc_ = 49;
        }
        59 => {
            pc_ = 31;
        }
        60 => {
            pc_ = 61;
        }
        61 => {
            pc_ = if (rcx == 0xffffffffffffff9cu64) { 62 } else { 63 };
        }
        62 => {
            pc_ = 31;
        }
        63 => {
            pc_ = 64;
        }
        64 => {
            pc_ = 58;
        }
        65 => {
            let t41_ = (0i32 as u8); wr::<u8>(rcx.wrapping_add(0x60), t41_);
            let t43_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x4c), t43_);
            return v12;
        }
        66 => {
            pc_ = 67;
        }
        67 => {
            v15 = rd::<u64>(rcx.wrapping_add(0x38));
            let t45_ = v15; wr::<u64>(fr.at(-0x1a0), t45_);
            v16 = 0xffffffffffffffffu64;
            pc_ = 68;
        }
        68 => {
            v16 = v16.wrapping_add((1i32 as u64));
            pc_ = 69;
        }
        69 => {
            pc_ = if (((rd::<u8>(v15.wrapping_add(v16))) as i32) != 0i32) { 68 } else { 70 };
        }
        70 => {
            let t47_ = (v16 as u32); wr::<u32>(fr.at(-0x198), t47_);
            v17 = rd::<u64>(img(0x3764418));
            let t49_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x194), t49_);
            let t51_ = 0xffffffffu32; wr::<u32>(fr.at(-0x18c), t51_);
            v18 = rd::<u64>(v17.wrapping_add(0x68));
            callp!(u64; rd::<u64>((rd::<u64>(v18)).wrapping_add((0x28i32 as u64))), v18, fr.at(-0x1a0), rcx.wrapping_add(0x74));
            v19 = rd::<u32>(rcx.wrapping_add(0x64));
            v20 = (((((call!(0xca68f0, (v19.wrapping_shr(24) & (0xfi32 as u32)))) as u32) ^ 0x80000000u32)) as u64);
            v21 = call!(0xc8d230);
            pc_ = if ((v21 as u32) == (1i32 as u32)) { 71 } else { 72 };
        }
        71 => {
            v12 = ((v21 & 0xffffffffffffff00u64) | (0i32 as u64));
            pc_ = 73;
        }
        72 => {
            v21 = call!(0xc8d230);
            pc_ = if ((v21 as u32) == (3i32 as u32)) { 74 } else { 75 };
        }
        73 => {
            pc_ = if ((((v20.wrapping_sub((0x80000000u32 as u64))) as u32) == (0x16i32 as u32)) || (((v20.wrapping_sub((0x80000000u32 as u64))) as u32) == (0x1bi32 as u32))) { 80 } else { 81 };
        }
        74 => {
            v12 = ((v21 & 0xffffffffffffff00u64) | (0i32 as u64));
            pc_ = 76;
        }
        75 => {
            v21 = call!(0xc8d230);
            pc_ = if ((v21 as u32) == (4i32 as u32)) { 77 } else { 78 };
        }
        76 => {
            pc_ = 73;
        }
        77 => {
            v12 = ((v21 & 0xffffffffffffff00u64) | (0i32 as u64));
            pc_ = 79;
        }
        78 => {
            v12 = ((v21 & 0xffffffffffffff00u64) | (1i32 as u64));
            pc_ = 79;
        }
        79 => {
            pc_ = 76;
        }
        80 => {
            pc_ = if ((((v12 as u8)) as i32) == 0i32) { 83 } else { 84 };
        }
        81 => {
            pc_ = 82;
        }
        82 => {
            pc_ = if ((((((call!(0xc9cc00, rcx.wrapping_add(0x64), rcx.wrapping_add(0x74), rd::<u32>(rcx.wrapping_add(0x70)), fr.at(0x10), arg64(fr.at(-0x1f8), (fr.at(0x18)) as u64), arg64(fr.at(-0x1f0), (rd::<u64>(rcx.wrapping_add(0x38))) as u64))) as u8)) as i32) == 0i32) && (rd::<u32>(img(0x3763f30)) <= (0i32 as u32))) { 86 } else { 87 };
        }
        83 => {
            let t53_ = (0i32 as u8); wr::<u8>(rcx.wrapping_add(0x60), t53_);
            let t55_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x4c), t55_);
            return v12;
        }
        84 => {
            pc_ = 85;
        }
        85 => {
            pc_ = 82;
        }
        86 => {
            let t57_ = img(0x26f6868); wr::<u64>(fr.at(-0x1c8), t57_);
            let t59_ = rd::<u64>(rcx.wrapping_add(0x38)); wr::<u64>((fr.at(-0x1c8)).wrapping_add(0x8), t59_);
            call!(0xc8fcf0, img(0x3763f00), fr.at(-0x1c8), 1i32);
            pc_ = 88;
        }
        87 => {
            pc_ = 88;
        }
        88 => {
            v22 = ((rd::<u8>(fr.at(0x18))) as u32);
            v23 = ((rd::<u16>(v5)) as u32);
            v24 = (((((rd::<u32>(rcx.wrapping_add(0x68))) as u16)) as u32)).wrapping_shr((v22 & (0x1fi32 as u32)));
            v25 = ((rd::<u32>(rcx.wrapping_add(0x68))).wrapping_shr(16)).wrapping_shr((v22 & (0x1fi32 as u32)));
            v26 = ((rd::<u8>(rcx.wrapping_add(0x64))) as u32);
            let t61_ = v25; wr::<u32>((fr.at(0x18)).wrapping_add(0x8), t61_);
            let t63_ = v24; wr::<u32>((fr.at(-0x1c8)).wrapping_add(0x14), t63_);
            v27 = ((call!(0xc9cd20, v1, (v19.wrapping_shr(27) & (2i32 as u32)), v24, v25, arg32(fr.at(-0x1f8), (1i32) as u32), arg8(fr.at(-0x1f0), (rd::<u8>(fr.at(0x10))) as u8), arg32(fr.at(-0x1e8), (((v20.wrapping_sub((0x80000000u32 as u64))) as u32)) as u32), arg32(fr.at(-0x1e0), (v23) as u32), arg32(fr.at(-0x1d8), (v26) as u32))) as u32);
            v12 = call!(0xc9cba0, v1);
            v28 = rd::<u8>(fr.at(0x10));
            pc_ = if (((rd::<u8>(fr.at(0x10))) as i32) >= (((v12 as u8)) as i32)) { 89 } else { 90 };
        }
        89 => {
            v12 = call!(0xc9cba0, v1);
            v29 = (v12 as u8);
            v28 = v29;
            let t65_ = v29; wr::<u8>(fr.at(0x10), t65_);
            pc_ = 91;
        }
        90 => {
            pc_ = 91;
        }
        91 => {
            pc_ = if (v27 == (0x20070000i32 as u32)) { 92 } else { 93 };
        }
        92 => {
            v30 = (((rd::<u32>(rcx.wrapping_add(0x64))).wrapping_shr(28)) as u8);
            let t67_ = (rd::<u64>(img(0x3764418))).wrapping_add((0x10i32 as u64)); wr::<u64>(fr.at(-0x1c8), t67_);
            v31 = (((((v30 as i32) & 1i32)) as u8) != 0);
            v32 = v28;
            let t69_ = (v32 as u32); wr::<u32>((fr.at(-0x1c8)).wrapping_add(0x10), t69_);
            pc_ = if ((v32 as i32) == 0i32) { 95 } else { 96 };
        }
        93 => {
            pc_ = 94;
        }
        94 => {
            pc_ = if (v27 == (0x20070011i32 as u32)) { 119 } else { 120 };
        }
        95 => {
            v33 = rcx;
            v34 = rcx.wrapping_add(0x64);
            v35 = (0i32 as u32);
            pc_ = 97;
        }
        96 => {
            v36 = rd::<u32>((fr.at(0x18)).wrapping_add(0x8));
            v37 = rd::<u32>((fr.at(-0x1c8)).wrapping_add(0x14));
            v38 = (((0i32 as u32)).wrapping_sub(((((((((((1i32 as u32)).rotate_left(((((v20.wrapping_add((0i32 as u64))) as u8)) as u32))) as u8)) as i32) & 0x70i32) > 0i32)) as u32)) & (3i32 as u32));
            v39 = (v38 ^ 0xffffffffu32);
            let t71_ = (((if ((v31 as i32) != 0i32) { 6i32 } else { 1i32 })) as u32); wr::<u32>((fr.at(-0x1c8)).wrapping_add(0x18), t71_);
            v40 = rd::<u32>((fr.at(-0x1c8)).wrapping_add(0x18));
            let t73_ = ((rd::<u8>(v20.wrapping_add(img(0x26f2e30).wrapping_sub(0x80000000)))) as u32); wr::<u32>((fr.at(-0x1c8)).wrapping_add(0x1c), t73_);
            v41 = rd::<u32>((fr.at(-0x1c8)).wrapping_add(0x10));
            let t75_ = (((if (((v20.wrapping_add((0x7ffffffci32 as u64))) as u32) <= (2i32 as u32)) { 4i32 } else { 0i32 })) as u32); wr::<u32>((fr.at(-0x1c8)).wrapping_add(0x20), t75_);
            v35 = (0i32 as u32);
            v42 = (0i32 as u32);
            pc_ = 98;
        }
        97 => {
            v12 = call!(0x13817e0, v1, v35, rd::<u64>(fr.at(-0x1c8)), 0i32);
            pc_ = if ((((v12 as u8)) as i32) == 0i32) { 101 } else { 102 };
        }
        98 => {
            v43 = (((v42 as u8)) as u32);
            v44 = ((1i32 as u32)).wrapping_shr((v43 & (0x1fi32 as u32)));
            v45 = v36.wrapping_shr((v43 & (0x1fi32 as u32)));
            v46 = v37.wrapping_shr((v43 & (0x1fi32 as u32)));
            v47 = v42.wrapping_add((1i32 as u32));
            v42 = v47;
            v48 = (if (v44 < (1i32 as u32)) { (1i32 as u32) } else { v44 });
            v49 = rd::<u32>((fr.at(-0x1c8)).wrapping_add(0x1c));
            v50 = ((((((if (v46 > (1i32 as u32)) { v46 } else { (1i32 as u32) })).wrapping_add(v38) & v39)).wrapping_mul((((if (v45 > (1i32 as u32)) { v45 } else { (1i32 as u32) })).wrapping_add(v38) & v39))).wrapping_mul(v48)).wrapping_mul(v49);
            v35 = v35.wrapping_add((v50.wrapping_mul(v40)).wrapping_shr((((((((rd::<u32>((fr.at(-0x1c8)).wrapping_add(0x20))) as u8)) as i32) & 0x1fi32)) as u32)));
            pc_ = 99;
        }
        99 => {
            pc_ = if (v47 < v41) { 98 } else { 100 };
        }
        100 => {
            v33 = rd::<u64>(fr.at(0x8));
            v1 = rd::<u64>(fr.at(-0x188));
            v34 = v33.wrapping_add(0x64);
            pc_ = 97;
        }
        101 => {
            pc_ = if (rd::<u32>(img(0x3763f30)) <= (0i32 as u32)) { 104 } else { 105 };
        }
        102 => {
            pc_ = 103;
        }
        103 => {
            let t83_ = ((rd::<u8>(fr.at(0x10))) as u32); wr::<u32>(v33.wrapping_add(0x50), t83_);
            v51 = v1.wrapping_add(0x75);
            let t85_ = (((((rd::<u8>(v51)) as i32) | 2i32)) as u8); wr::<u8>(v51, t85_);
            v52 = rd::<u8>(fr.at(0x10));
            v53 = (((if (((rd::<u32>(v34)).wrapping_shr(28) & (1i32 as u32)) != (0i32 as u32)) { 6i32 } else { 1i32 })) as u32);
            v54 = (0i32 as u32);
            v12 = (6i32 as u64);
            v55 = (0i32 as u64);
            pc_ = 107;
        }
        104 => {
            let t77_ = img(0x26f6898); wr::<u64>(fr.at(-0x1c8), t77_);
            let t79_ = rd::<u64>(v33.wrapping_add(0x38)); wr::<u64>((fr.at(-0x1c8)).wrapping_add(0x8), t79_);
            v12 = call!(0xc8fcf0, img(0x3763f00), fr.at(-0x1c8), 1i32);
            pc_ = 106;
        }
        105 => {
            pc_ = 106;
        }
        106 => {
            v12 = ((v12 & 0xffffffffffffff00u64) | (8i32 as u64));
            let t81_ = (8i32 as u8); wr::<u8>(v1.wrapping_add(0x13), t81_);
            return v12;
        }
        107 => {
            pc_ = if ((v52 as i32) != 0i32) { 110 } else { 111 };
        }
        108 => {
            pc_ = if (v65 < v53) { 107 } else { 109 };
        }
        109 => {
            let t99_ = (1i32 as u8); wr::<u8>(v33.wrapping_add(0x60), t99_);
            let t101_ = (0i32 as u8); wr::<u8>(v33.wrapping_add(0x4c), t101_);
            return v12;
        }
        110 => {
            v56 = (0i32 as u32);
            pc_ = 113;
        }
        111 => {
            pc_ = 112;
        }
        112 => {
            v65 = v54.wrapping_add((1i32 as u32));
            v54 = v65;
            v55 = v55.wrapping_add((1i32 as u64));
            pc_ = 108;
        }
        113 => {
            v57 = rd::<u64>(v1.wrapping_add(0x68));
            let t87_ = (0i32 as u64); wr::<u64>(fr.at(-0x168), t87_);
            v58 = v56;
            v59 = v54;
            v12 = callp!(u64; rd::<u64>((rd::<u64>(v57)).wrapping_add((8i32 as u64))), v57, v1, v58, fr.at(-0x168), arg32(fr.at(-0x1f8), v59 as u32), arg64(fr.at(-0x1f0), 0), arg8(fr.at(-0x1e8), 1), arg32(fr.at(-0x1e0), 2));
            pc_ = if ((v12 as u32) != (0x20070000i32 as u32)) { 116 } else { 117 };
        }
        114 => {
            pc_ = if (v58.wrapping_add((1i32 as u32)) < ((rd::<u8>(fr.at(0x10))) as u32)) { 113 } else { 115 };
        }
        115 => {
            pc_ = 112;
        }
        116 => {
            return v12;
        }
        117 => {
            pc_ = 118;
        }
        118 => {
            v56 = v58.wrapping_add((1i32 as u32));
            v12 = v55.wrapping_add((((v58 as u64)).wrapping_add(((v58 as u64)).wrapping_mul((2i32 as u64)))).wrapping_mul((2i32 as u64)));
            v60 = v33.wrapping_add((v12.wrapping_add(v12.wrapping_mul((8i32 as u64)))).wrapping_mul((8i32 as u64)));
            v61 = rd::<u128>(fr.at(-0x158));
            let t89_ = rd::<u128>(fr.at(-0x168)); wr::<u128>(v60.wrapping_add(0x80), t89_);
            v62 = rd::<u128>(fr.at(-0x148));
            let t91_ = v61; wr::<u128>(v60.wrapping_add(0x90), t91_);
            v63 = rd::<u128>(fr.at(-0x138));
            let t93_ = v62; wr::<u128>(v60.wrapping_add(0xa0), t93_);
            v64 = rd::<u64>(fr.at(-0x128));
            let t95_ = v63; wr::<u128>(v60.wrapping_add(0xb0), t95_);
            let t97_ = v64; wr::<u64>(v60.wrapping_add(0xc0), t97_);
            v52 = rd::<u8>(fr.at(0x10));
            pc_ = 114;
        }
        119 => {
            v33 = rcx;
            pc_ = if (rd::<u32>(img(0x3763f30)) <= (0i32 as u32)) { 122 } else { 123 };
        }
        120 => {
            pc_ = 121;
        }
        121 => {
            pc_ = if (v27 == (0x20070003i32 as u32)) { 125 } else { 126 };
        }
        122 => {
            let t103_ = img(0x26f6898); wr::<u64>(fr.at(-0x1c8), t103_);
            let t105_ = rd::<u64>(v33.wrapping_add(0x38)); wr::<u64>((fr.at(-0x1c8)).wrapping_add(0x8), t105_);
            v12 = call!(0xc8fcf0, img(0x3763f00), fr.at(-0x1c8), 1i32);
            pc_ = 124;
        }
        123 => {
            pc_ = 124;
        }
        124 => {
            v12 = ((v12 & 0xffffffffffffff00u64) | (8i32 as u64));
            let t107_ = (8i32 as u8); wr::<u8>(v1.wrapping_add(0x13), t107_);
            return v12;
        }
        125 => {
            let t109_ = (1i32 as u8); wr::<u8>(rcx.wrapping_add(0x4c), t109_);
            return v12;
        }
        126 => {
            pc_ = 127;
        }
        127 => {
            pc_ = if (rd::<u32>(img(0x3763f30)) <= (0i32 as u32)) { 128 } else { 129 };
        }
        128 => {
            v66 = rd::<u64>(rcx.wrapping_add(0x38));
            call!(0x280b70, fr.at(-0x168), 0x80i32, 1i32);
            let t111_ = img(0x26f68d8); wr::<u64>(fr.at(-0x1c8), t111_);
            v67 = 0xffffffffffffffffu64;
            pc_ = 131;
        }
        129 => {
            pc_ = 130;
        }
        130 => {
            v12 = ((v12 & 0xffffffffffffff00u64) | (6i32 as u64));
            let t127_ = (6i32 as u8); wr::<u8>(v3, t127_);
            return v12;
        }
        131 => {
            pc_ = if true { 132 } else { 133 };
        }
        132 => {
            v68 = v67.wrapping_add((1i32 as u64));
            pc_ = if (((rd::<u8>(v67.wrapping_add(img(0x26f68d9)))) as i32) == 0i32) { 134 } else { 135 };
        }
        133 => {
            let t113_ = v68; wr::<u64>((fr.at(-0x1c8)).wrapping_add(0x8), t113_);
            call!(0x2819e0, fr.at(-0x168), fr.at(-0x1c8), 1i32);
            let t115_ = v66; wr::<u64>(fr.at(-0x188), t115_);
            v69 = 0xffffffffffffffffu64;
            pc_ = 137;
        }
        134 => {
            pc_ = 133;
        }
        135 => {
            pc_ = 136;
        }
        136 => {
            v67 = v68;
            pc_ = 131;
        }
        137 => {
            v69 = v69.wrapping_add((1i32 as u64));
            pc_ = 138;
        }
        138 => {
            pc_ = if (((rd::<u8>(v66.wrapping_add(v69))) as i32) != 0i32) { 137 } else { 139 };
        }
        139 => {
            let t117_ = v69; wr::<u64>((fr.at(-0x188)).wrapping_add(0x8), t117_);
            call!(0x2819e0, fr.at(-0x168), fr.at(-0x188));
            let t119_ = (0xdi32 as u64); wr::<u64>((fr.at(-0x178)).wrapping_add(0x8), t119_);
            let t121_ = img(0x26f68c8); wr::<u64>(fr.at(-0x178), t121_);
            call!(0x2819e0, fr.at(-0x168), fr.at(-0x178));
            v70 = call!(0x2814b0, fr.at(-0x168), v27);
            v71 = v70.wrapping_add((8i32 as u64));
            pc_ = if (((rd::<u32>(v70.wrapping_add((4i32 as u64)))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { 140 } else { 141 };
        }
        140 => {
            v71 = rd::<u64>(v71);
            pc_ = 142;
        }
        141 => {
            pc_ = 142;
        }
        142 => {
            v72 = (((rd::<u32>(v70)) as u64)).wrapping_shr(2);
            let t123_ = v71; wr::<u64>(fr.at(-0x1a0), t123_);
            let t125_ = v72; wr::<u64>(fr.at(-0x198), t125_);
            call!(0x2a3110, img(0x3763f00), fr.at(-0x1a0), 1i32);
            v73 = rd::<u32>(fr.at(-0x164));
            v12 = (v73 as u64);
            pc_ = if (((v73 & (2i32 as u32)) != (0i32 as u32)) && ((v73 & (1i32 as u32)) != (0i32 as u32))) { 143 } else { 144 };
        }
        143 => {
            v12 = call!(0x280220, rd::<u64>(fr.at(-0x160)), 0i32);
            pc_ = 145;
        }
        144 => {
            pc_ = 145;
        }
        145 => {
            pc_ = 130;
        }
        _ => unreachable!(),
    } }
});

port!(0x13a1760, f_13a1760(rcx: u64, rdx: u64, r8: u64, r9: u32, stack_28: u64, stack_30: u64, stack_38: u64, stack_40: u64, stack_48: u64, stack_50: u64, stack_58: u64, stack_60: u64) -> u64 {
    let fr = Frame::exact(0x708);
    let mut v68: u8 = 0;
    let mut v82: u8 = 0;
    let mut v112: u8 = 0;
    let mut v115: u8 = 0;
    let mut v156: u8 = 0;
    let mut v158: u8 = 0;
    let mut v206: u8 = 0;
    let mut v245: u8 = 0;
    let mut v258: u8 = 0;
    let mut v273: u8 = 0;
    let mut v294: u8 = 0;
    let mut v21: u32 = 0;
    let mut v31: u32 = 0;
    let mut v34: u32 = 0;
    let mut v49: u32 = 0;
    let mut v52: u32 = 0;
    let mut v59: u32 = 0;
    let mut v66: u32 = 0;
    let mut v71: u32 = 0;
    let mut v97: u32 = 0;
    let mut v98: u32 = 0;
    let mut v111: u32 = 0;
    let mut v121: u32 = 0;
    let mut v138: u32 = 0;
    let mut v140: u32 = 0;
    let mut v154: u32 = 0;
    let mut v164: u32 = 0;
    let mut v180: u32 = 0;
    let mut v182: u32 = 0;
    let mut v198: u32 = 0;
    let mut v199: u32 = 0;
    let mut v201: u32 = 0;
    let mut v202: u32 = 0;
    let mut v203: u32 = 0;
    let mut v204: u32 = 0;
    let mut v214: u32 = 0;
    let mut v230: u32 = 0;
    let mut v247: u32 = 0;
    let mut v249: u32 = 0;
    let mut v253: u32 = 0;
    let mut v255: u32 = 0;
    let mut v277: u32 = 0;
    let mut v280: u32 = 0;
    let mut v281: u32 = 0;
    let mut v284: u32 = 0;
    let mut v289: u32 = 0;
    let mut v290: u32 = 0;
    let mut v291: u32 = 0;
    let mut v292: u32 = 0;
    let mut v293: u32 = 0;
    let mut v297: u32 = 0;
    let mut v4: u64 = 0;
    let mut v15: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v51: u64 = 0;
    let mut v53: u64 = 0;
    let mut v57: u64 = 0;
    let mut v70: u64 = 0;
    let mut v84: u64 = 0;
    let mut v90: u64 = 0;
    let mut v131: u64 = 0;
    let mut v132: u64 = 0;
    let mut v152: u64 = 0;
    let mut v173: u64 = 0;
    let mut v196: u64 = 0;
    let mut v228: u64 = 0;
    let mut v236: u64 = 0;
    let mut v237: u64 = 0;
    let mut v246: u64 = 0;
    let mut v256: u64 = 0;
    let mut v275: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    let mut v63: u64 = 0;
    let mut v67: u64 = 0;
    let mut v77: u64 = 0;
    let mut v125: u64 = 0;
    let mut v251: u64 = 0;
    let mut v266: u64 = 0;
    let mut v54: u64 = 0;
    let mut v271: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u8 = 0;
    let mut v5: u64 = 0;
    let mut v6: u32 = 0;
    let mut v7: u32 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u32 = 0;
    let mut v11: u32 = 0;
    let mut v12: u64 = 0;
    let mut v13: u32 = 0;
    let mut v14: u64 = 0;
    let mut v18: u8 = 0;
    let mut v19: u8 = 0;
    let mut v20: u32 = 0;
    let mut v22: u64 = 0;
    let mut v23: u32 = 0;
    let mut v24: u32 = 0;
    let mut v55: u8 = 0;
    let mut v56: u32 = 0;
    let mut v27: u32 = 0;
    let mut v28: u64 = 0;
    let mut v29: u64 = 0;
    let mut v30: u32 = 0;
    let mut v32: u32 = 0;
    let mut v33: u64 = 0;
    let mut v35: u8 = 0;
    let mut v36: u8 = 0;
    let mut v37: u64 = 0;
    let mut v38: u64 = 0;
    let mut v39: u64 = 0;
    let mut v40: u64 = 0;
    let mut v41: u64 = 0;
    let mut v42: u64 = 0;
    let mut v43: u64 = 0;
    let mut v44: u64 = 0;
    let mut v45: u64 = 0;
    let mut v46: u16 = 0;
    let mut v47: u64 = 0;
    let mut v48: u8 = 0;
    let mut v50: u8 = 0;
    let mut v58: u32 = 0;
    let mut v60: u64 = 0;
    let mut v61: u32 = 0;
    let mut v62: u32 = 0;
    let mut v64: u64 = 0;
    let mut v65: u32 = 0;
    let mut v69: u32 = 0;
    let mut v72: u32 = 0;
    let mut v73: u32 = 0;
    let mut v74: u64 = 0;
    let mut v75: u32 = 0;
    let mut v76: u32 = 0;
    let mut v78: u32 = 0;
    let mut v79: u64 = 0;
    let mut v80: u32 = 0;
    let mut v81: u32 = 0;
    let mut v83: u32 = 0;
    let mut v85: u32 = 0;
    let mut v86: u64 = 0;
    let mut v87: u32 = 0;
    let mut v88: u32 = 0;
    let mut v89: u64 = 0;
    let mut v91: u64 = 0;
    let mut v92: u32 = 0;
    let mut v93: u64 = 0;
    let mut v94: u64 = 0;
    let mut v95: u64 = 0;
    let mut v96: u64 = 0;
    let mut v99: u64 = 0;
    let mut v100: u64 = 0;
    let mut v101: u64 = 0;
    let mut v102: u64 = 0;
    let mut v103: u64 = 0;
    let mut v104: u64 = 0;
    let mut v105: u128 = 0;
    let mut v106: u64 = 0;
    let mut v107: u64 = 0;
    let mut v108: u64 = 0;
    let mut v109: u32 = 0;
    let mut v110: u8 = 0;
    let mut v113: u32 = 0;
    let mut v114: u64 = 0;
    let mut v116: u64 = 0;
    let mut v117: u64 = 0;
    let mut v118: u8 = 0;
    let mut v119: u64 = 0;
    let mut v120: u8 = 0;
    let mut v122: u64 = 0;
    let mut v123: u8 = 0;
    let mut v124: u8 = 0;
    let mut v126: u32 = 0;
    let mut v127: u64 = 0;
    let mut v128: u32 = 0;
    let mut v129: u32 = 0;
    let mut v130: u64 = 0;
    let mut v133: u64 = 0;
    let mut v134: u32 = 0;
    let mut v135: u64 = 0;
    let mut v136: u64 = 0;
    let mut v137: u64 = 0;
    let mut v139: u64 = 0;
    let mut v141: u64 = 0;
    let mut v142: u64 = 0;
    let mut v143: u64 = 0;
    let mut v144: u64 = 0;
    let mut v145: u64 = 0;
    let mut v146: u64 = 0;
    let mut v147: u128 = 0;
    let mut v148: u64 = 0;
    let mut v149: u64 = 0;
    let mut v150: u64 = 0;
    let mut v151: u32 = 0;
    let mut v153: u8 = 0;
    let mut v155: u32 = 0;
    let mut v157: u64 = 0;
    let mut v159: u64 = 0;
    let mut v160: u64 = 0;
    let mut v161: u8 = 0;
    let mut v162: u64 = 0;
    let mut v163: u8 = 0;
    let mut v165: u64 = 0;
    let mut v166: u8 = 0;
    let mut v167: u8 = 0;
    let mut v168: u64 = 0;
    let mut v169: u32 = 0;
    let mut v170: u64 = 0;
    let mut v171: u32 = 0;
    let mut v172: u32 = 0;
    let mut v174: u64 = 0;
    let mut v175: u64 = 0;
    let mut v176: u32 = 0;
    let mut v177: u64 = 0;
    let mut v178: u64 = 0;
    let mut v179: u64 = 0;
    let mut v181: u64 = 0;
    let mut v183: u64 = 0;
    let mut v184: u64 = 0;
    let mut v185: u64 = 0;
    let mut v186: u64 = 0;
    let mut v187: u64 = 0;
    let mut v188: u64 = 0;
    let mut v189: u64 = 0;
    let mut v190: u64 = 0;
    let mut v191: u64 = 0;
    let mut v192: u128 = 0;
    let mut v193: u64 = 0;
    let mut v194: u64 = 0;
    let mut v195: u32 = 0;
    let mut v197: u32 = 0;
    let mut v200: u8 = 0;
    let mut v205: u64 = 0;
    let mut v207: u64 = 0;
    let mut v208: u64 = 0;
    let mut v209: u64 = 0;
    let mut v210: u8 = 0;
    let mut v211: u8 = 0;
    let mut v212: u64 = 0;
    let mut v213: u8 = 0;
    let mut v215: u64 = 0;
    let mut v216: u64 = 0;
    let mut v217: u32 = 0;
    let mut v218: u64 = 0;
    let mut v219: u32 = 0;
    let mut v220: u32 = 0;
    let mut v221: u64 = 0;
    let mut v222: u64 = 0;
    let mut v223: u64 = 0;
    let mut v224: u64 = 0;
    let mut v225: u32 = 0;
    let mut v226: u64 = 0;
    let mut v227: u64 = 0;
    let mut v229: u64 = 0;
    let mut v231: u64 = 0;
    let mut v232: u64 = 0;
    let mut v233: u64 = 0;
    let mut v234: u64 = 0;
    let mut v235: u64 = 0;
    let mut v238: u64 = 0;
    let mut v239: u64 = 0;
    let mut v240: u64 = 0;
    let mut v241: u128 = 0;
    let mut v242: u64 = 0;
    let mut v243: u64 = 0;
    let mut v244: u32 = 0;
    let mut v248: u32 = 0;
    let mut v250: u32 = 0;
    let mut v252: u32 = 0;
    let mut v254: u32 = 0;
    let mut v257: u64 = 0;
    let mut v259: u8 = 0;
    let mut v260: u32 = 0;
    let mut v261: u8 = 0;
    let mut v262: u32 = 0;
    let mut v263: u64 = 0;
    let mut v264: u32 = 0;
    let mut v265: u8 = 0;
    let mut v267: u32 = 0;
    let mut v268: u32 = 0;
    let mut v269: u64 = 0;
    let mut v270: u32 = 0;
    let mut v272: u8 = 0;
    let mut v274: u64 = 0;
    let mut v276: u64 = 0;
    let mut v278: u64 = 0;
    let mut v279: u32 = 0;
    let mut v282: u64 = 0;
    let mut v283: u32 = 0;
    let mut v285: u64 = 0;
    let mut v286: u32 = 0;
    let mut v287: u64 = 0;
    let mut v288: u8 = 0;
    let mut v295: u8 = 0;
    let mut v296: u8 = 0;
    let mut v298: u64 = 0;
    let mut v299: u64 = 0;
    let mut v300: u32 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            let t1_ = r9; wr::<u32>(fr.at(0x20), t1_);
            let t3_ = r8; wr::<u64>(fr.at(0x18), t3_);
            let t5_ = rdx; wr::<u64>(fr.at(0x10), t5_);
            let t7_ = rcx; wr::<u64>(fr.at(0x8), t7_);
            let t9_ = (1i32 as u8); wr::<u8>(img(0x3764583), t9_);
            v1 = fr.at(-0x378);
            v2 = (0x104i32 as u64);
            pc_ = 1;
        }
        1 => {
            pc_ = if true { 2 } else { 3 };
        }
        2 => {
            v3 = rd::<u8>(v1.wrapping_add(rcx.wrapping_sub(fr.at(-0x378))));
            v4 = (v3 as u64);
            pc_ = if (((((v4.wrapping_sub((0x41i32 as u64))) as u8)) as i32) > 0x19i32) { 4 } else { 5 };
        }
        3 => {
            let t13_ = (0i32 as u8); wr::<u8>(v1, t13_);
            v6 = ((call!(0x2a64a0, rcx, v4)) as u32);
            v7 = rd::<u32>(img(0x2f7d014));
            let t15_ = v6; wr::<u32>(fr.at(-0x650), t15_);
            let t17_ = (1i32 as u8); wr::<u8>(fr.at(-0x484), t17_);
            let t19_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x48c), t19_);
            v8 = (if (rd::<u64>(fr.at(0x58)) != (0i32 as u64)) { rd::<u64>(fr.at(0x58)) } else { fr.at(-0x498) });
            let t21_ = 0xffffffffu32; wr::<u32>(fr.at(-0x490), t21_);
            let t23_ = (1i32 as u8); wr::<u8>(fr.at(-0x474), t23_);
            let t25_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x47c), t25_);
            let t27_ = 0xffffffffu32; wr::<u32>(fr.at(-0x480), t27_);
            let t29_ = (1i32 as u8); wr::<u8>(fr.at(-0x464), t29_);
            let t31_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x46c), t31_);
            let t33_ = 0xffffffffu32; wr::<u32>(fr.at(-0x470), t33_);
            let t35_ = (1i32 as u8); wr::<u8>(fr.at(-0x454), t35_);
            let t37_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x45c), t37_);
            let t39_ = 0xffffffffu32; wr::<u32>(fr.at(-0x460), t39_);
            let t41_ = (1i32 as u8); wr::<u8>(fr.at(-0x444), t41_);
            let t43_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x44c), t43_);
            let t45_ = 0xffffffffu32; wr::<u32>(fr.at(-0x450), t45_);
            let t47_ = (1i32 as u8); wr::<u8>(fr.at(-0x434), t47_);
            let t49_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x43c), t49_);
            let t51_ = 0xffffffffu32; wr::<u32>(fr.at(-0x440), t51_);
            let t53_ = (1i32 as u8); wr::<u8>(fr.at(-0x424), t53_);
            let t55_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x42c), t55_);
            let t57_ = 0xffffffffu32; wr::<u32>(fr.at(-0x430), t57_);
            let t59_ = (1i32 as u8); wr::<u8>(fr.at(-0x414), t59_);
            let t61_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x41c), t61_);
            let t63_ = 0xffffffffu32; wr::<u32>(fr.at(-0x420), t63_);
            let t65_ = (1i32 as u8); wr::<u8>(fr.at(-0x404), t65_);
            let t67_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x40c), t67_);
            let t69_ = 0xffffffffu32; wr::<u32>(fr.at(-0x410), t69_);
            let t71_ = (1i32 as u8); wr::<u8>(fr.at(-0x3f4), t71_);
            let t73_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x3fc), t73_);
            let t75_ = 0xffffffffu32; wr::<u32>(fr.at(-0x400), t75_);
            let t77_ = (1i32 as u8); wr::<u8>(fr.at(-0x3e4), t77_);
            let t79_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x3ec), t79_);
            let t81_ = 0xffffffffu32; wr::<u32>(fr.at(-0x3f0), t81_);
            let t83_ = (1i32 as u8); wr::<u8>(fr.at(-0x498), t83_);
            let t85_ = (0i32 as u32); wr::<u32>(fr.at(-0x494), t85_);
            let t87_ = v8; wr::<u64>(fr.at(-0x670), t87_);
            let t89_ = rd::<u32>(img(0x2f7d014)); wr::<u32>(fr.at(-0x620), t89_);
            pc_ = if (((rd::<u8>(v8)) as i32) != 0i32) { 16 } else { 17 };
        }
        4 => {
            pc_ = if ((v3 as i32) != 0x2fi32) { 7 } else { 8 };
        }
        5 => {
            v4 = ((v4 & 0xffffffffffffff00u64) | ((((((v3 as i32) ^ 0x20i32)) as u8)) as u64));
            pc_ = 6;
        }
        6 => {
            let t11_ = (v4 as u8); wr::<u8>(v1, t11_);
            v5 = v2.wrapping_sub((1i32 as u64));
            pc_ = if (v2 == (1i32 as u64)) { 13 } else { 14 };
        }
        7 => {
            pc_ = if ((v3 as i32) == 0i32) { 10 } else { 11 };
        }
        8 => {
            v4 = ((v4 & 0xffffffffffffff00u64) | (0x5ci32 as u64));
            pc_ = 9;
        }
        9 => {
            pc_ = 6;
        }
        10 => {
            pc_ = 3;
        }
        11 => {
            pc_ = 12;
        }
        12 => {
            pc_ = 9;
        }
        13 => {
            pc_ = 3;
        }
        14 => {
            pc_ = 15;
        }
        15 => {
            v1 = v1.wrapping_add(0x1);
            v2 = v5;
            pc_ = 1;
        }
        16 => {
            call!(0x13a35d0, rcx, v8.wrapping_add(0x4));
            let t91_ = (0i32 as u8); wr::<u8>(v8, t91_);
            pc_ = 18;
        }
        17 => {
            pc_ = 18;
        }
        18 => {
            v9 = v8.wrapping_add(0x4);
            v10 = rd::<u32>(v9);
            let t93_ = (((((rd::<u8>(v9)) as i32) & 1i32)) as u8); wr::<u8>(fr.at(-0x6a0), t93_);
            v11 = ((((((v10.wrapping_shr(2)) as u64) & 0xffffffffffffff00u64) | (((((v10.wrapping_shr(2) & (1i32 as u32))) as u8)) as u64))) as u32);
            let t95_ = v11; wr::<u32>(fr.at(-0x64c), t95_);
            let t97_ = ((((((v10.wrapping_shr(1)) as u64) & 0xffffffffffffff00u64) | (((((v10.wrapping_shr(1) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x624), t97_);
            let t99_ = ((((((v10.wrapping_shr(3)) as u64) & 0xffffffffffffff00u64) | (((((v10.wrapping_shr(3) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x628), t99_);
            let t101_ = ((((((v10.wrapping_shr(5)) as u64) & 0xffffffffffffff00u64) | (((((v10.wrapping_shr(5) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x640), t101_);
            let t103_ = ((((((v10.wrapping_shr(6)) as u64) & 0xffffffffffffff00u64) | (((((v10.wrapping_shr(6) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x5d0), t103_);
            let t105_ = ((((((v10.wrapping_shr(4)) as u64) & 0xffffffffffffff00u64) | (((((v10.wrapping_shr(4) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x63c), t105_);
            v12 = call!(0x12fc440, rdx, 4i32);
            let t107_ = (0i32 as u8); wr::<u8>(fr.at(0x58), t107_);
            let t109_ = rd::<u32>(v12); wr::<u32>(fr.at(-0x5c8), t109_);
            v13 = (rd::<u32>(v9)).wrapping_shr(7);
            let t111_ = (((((v13 as u64) & 0xffffffffffffff00u64) | (((((v13 & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x5cc), t111_);
            v14 = 0xffffffffffffffffu64;
            pc_ = 19;
        }
        19 => {
            pc_ = if true { 20 } else { 21 };
        }
        20 => {
            v15 = v14.wrapping_add((1i32 as u64));
            pc_ = if (((rd::<u8>(v14.wrapping_add(img(0x27d3459)))) as i32) == 0i32) { 22 } else { 23 };
        }
        21 => {
            pc_ = if (((rd::<u8>(fr.at(0x68))) as i32) != 0i32) { 25 } else { 26 };
        }
        22 => {
            pc_ = 21;
        }
        23 => {
            pc_ = 24;
        }
        24 => {
            v14 = v15;
            pc_ = 19;
        }
        25 => {
            v16 = 0xffffffffffffffffu64;
            pc_ = 28;
        }
        26 => {
            pc_ = 27;
        }
        27 => {
            v20 = rd::<u32>(fr.at(0x48));
            let t115_ = (0i32 as u128); wr::<u128>(fr.at(-0x4c8), t115_);
            let t117_ = (0i32 as u8); wr::<u8>(fr.at(-0x4f8), t117_);
            let t119_ = (0i32 as u32); wr::<u32>(fr.at(-0x4f4), t119_);
            let t125_ = { let t123_ = { let t121_ = (0i32 as u64); let t122_ = fr.at(-0x4e0); wr::<u64>(t122_, t121_); t121_ }; let t124_ = fr.at(-0x4e8); wr::<u64>(t124_, t123_); t123_ }; wr::<u64>(fr.at(-0x4f0), t125_);
            let t127_ = (0i32 as u32); wr::<u32>(fr.at(-0x4d8), t127_);
            let t133_ = { let t131_ = { let t129_ = (0i32 as u64); let t130_ = fr.at(-0x4a8); wr::<u64>(t130_, t129_); t129_ }; let t132_ = fr.at(-0x4b0); wr::<u64>(t132_, t131_); t131_ }; wr::<u64>(fr.at(-0x4b8), t133_);
            let t135_ = (0i32 as u32); wr::<u32>(fr.at(-0x4a0), t135_);
            let t137_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x4d4), t137_);
            let t141_ = { let t139_ = (0i32 as u64); let t140_ = fr.at(-0x678); wr::<u64>(t140_, t139_); t139_ }; wr::<u64>(fr.at(-0x680), t141_);
            let t143_ = (0i32 as u128); wr::<u128>(fr.at(-0x690), t143_);
            pc_ = if (v20 == (0i32 as u32)) { 49 } else { 50 };
        }
        28 => {
            v16 = v16.wrapping_add((1i32 as u64));
            pc_ = 29;
        }
        29 => {
            pc_ = if (((rd::<u8>(rcx.wrapping_add(v16))) as i32) != 0i32) { 28 } else { 30 };
        }
        30 => {
            pc_ = if (v16 >= v15) { 31 } else { 32 };
        }
        31 => {
            pc_ = if (v14 == 0xffffffffffffffffu64) { 34 } else { 35 };
        }
        32 => {
            pc_ = 33;
        }
        33 => {
            pc_ = 27;
        }
        34 => {
            v17 = (0i32 as u64);
            pc_ = 36;
        }
        35 => {
            v17 = (0i32 as u64);
            pc_ = 37;
        }
        36 => {
            let t113_ = (((v17 == v15)) as u8); wr::<u8>(fr.at(0x58), t113_);
            pc_ = 33;
        }
        37 => {
            v18 = rd::<u8>(rcx.wrapping_add(v17));
            v19 = rd::<u8>(v17.wrapping_add(img(0x27d3458)));
            pc_ = if ((v18 as i32) != (v19 as i32)) { 40 } else { 41 };
        }
        38 => {
            pc_ = if (v17 < v15) { 37 } else { 39 };
        }
        39 => {
            pc_ = 36;
        }
        40 => {
            pc_ = if ((((((((v18 as u64)).wrapping_sub((0x41i32 as u64))) as u8)) as i32) > 0x19i32) || ((((v18 as u32) ^ (0x80i32 as u32))).wrapping_sub((0x60i32 as u32)) != (((v19 as i8)) as u32))) { 43 } else { 44 };
        }
        41 => {
            pc_ = 42;
        }
        42 => {
            v17 = v17.wrapping_add((1i32 as u64));
            pc_ = 38;
        }
        43 => {
            pc_ = if (((v19 as i32) != 0x2fi32) || ((v18 as i32) != 0x5ci32)) { 46 } else { 47 };
        }
        44 => {
            pc_ = 45;
        }
        45 => {
            pc_ = 42;
        }
        46 => {
            pc_ = 39;
        }
        47 => {
            pc_ = 48;
        }
        48 => {
            pc_ = 45;
        }
        49 => {
            v21 = (0x10000i32 as u32);
            pc_ = 51;
        }
        50 => {
            pc_ = if (v20 == (1i32 as u32)) { 52 } else { 53 };
        }
        51 => {
            call!(0x13c4eb0, fr.at(-0x5b8));
            v22 = v8.wrapping_add(0x24);
            pc_ = if (((rd::<u8>(v22)) as i32) != 0i32) { 64 } else { 65 };
        }
        52 => {
            v21 = (0x20000i32 as u32);
            pc_ = 54;
        }
        53 => {
            pc_ = if (v20 == (2i32 as u32)) { 55 } else { 56 };
        }
        54 => {
            pc_ = 51;
        }
        55 => {
            v21 = (0x40000i32 as u32);
            pc_ = 57;
        }
        56 => {
            pc_ = if (v20 == (3i32 as u32)) { 58 } else { 59 };
        }
        57 => {
            pc_ = 54;
        }
        58 => {
            v21 = (0x80000i32 as u32);
            pc_ = 60;
        }
        59 => {
            pc_ = if (v20 != (4i32 as u32)) { 61 } else { 62 };
        }
        60 => {
            pc_ = 57;
        }
        61 => {
            v21 = (0i32 as u32);
            pc_ = 63;
        }
        62 => {
            v21 = (0x100000i32 as u32);
            pc_ = 63;
        }
        63 => {
            pc_ = 60;
        }
        64 => {
            let t145_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x18), t145_);
            let t147_ = (4i32 as u64); wr::<u64>(v8.wrapping_add(0x1c), t147_);
            let t149_ = (0i32 as u8); wr::<u8>(v22, t149_);
            pc_ = 66;
        }
        65 => {
            pc_ = 66;
        }
        66 => {
            v23 = rd::<u32>(v8.wrapping_add(0x20));
            v24 = v23;
            pc_ = if (v23 != rd::<u32>(v8.wrapping_add(0x1c))) { 67 } else { 68 };
        }
        67 => {
            v51 = rd::<u64>(fr.at(0x38));
            v26 = rdx;
            pc_ = 70;
        }
        68 => {
            pc_ = 69;
        }
        69 => {
            v25 = v8;
            v26 = rdx;
            pc_ = 90;
        }
        70 => {
            pc_ = if true { 71 } else { 72 };
        }
        71 => {
            v52 = v24;
            v53 = (v52 as u64);
            pc_ = if (v52 != (3i32 as u32)) { 73 } else { 74 };
        }
        72 => {
            pc_ = 69;
        }
        73 => {
            pc_ = if (v52 != (2i32 as u32)) { 76 } else { 77 };
        }
        74 => {
            v54 = rd::<u64>(fr.at(0x18));
            pc_ = if (((rd::<u8>(v54.wrapping_add(0x28))) as i32) != 0i32) { 80 } else { 81 };
        }
        75 => {
            pc_ = 86;
        }
        76 => {
            v54 = rd::<u64>(fr.at(0x18));
            pc_ = 79;
        }
        77 => {
            pc_ = 78;
        }
        78 => {
            pc_ = 75;
        }
        79 => {
            v58 = (v21 & 0xffffff90u32);
            pc_ = if (v52 == (0i32 as u32)) { 122 } else { 123 };
        }
        80 => {
            v55 = (v11 as u8);
            pc_ = if ((((v55 as i32) == 0i32) && (((rd::<u8>(fr.at(-0x640))) as i32) == (v55 as i32))) && (((rd::<u8>(fr.at(-0x63c))) as i32) == (v55 as i32))) { 83 } else { 84 };
        }
        81 => {
            pc_ = 82;
        }
        82 => {
            pc_ = 75;
        }
        83 => {
            pc_ = 79;
        }
        84 => {
            pc_ = 85;
        }
        85 => {
            pc_ = 82;
        }
        86 => {
            v56 = ((v53.wrapping_add((1i32 as u64))) as u32);
            v24 = v56;
            let t151_ = v56; wr::<u32>(v8.wrapping_add(0x20), t151_);
            pc_ = if (v56 == rd::<u32>(v8.wrapping_add(0x1c))) { 87 } else { 88 };
        }
        87 => {
            v25 = v8;
            pc_ = 90;
        }
        88 => {
            pc_ = 89;
        }
        89 => {
            pc_ = 70;
        }
        90 => {
            v27 = rd::<u32>(fr.at(0x28));
            v28 = ((rd::<u32>(fr.at(0x20))) as u64);
            v29 = rd::<u64>(fr.at(0x18));
            let t153_ = (1i32 as u8); wr::<u8>(v25.wrapping_add(0x24), t153_);
            call!(0x139dd70, fr.at(-0x378), 0i32, v29, v28, arg32(fr.at(-0x6e8), (v27) as u32));
            v30 = rd::<u32>(v26.wrapping_add(0xfc));
            let t155_ = (0i32 as u32); wr::<u32>(fr.at(0x68), t155_);
            pc_ = if (v30 > (0i32 as u32)) { 91 } else { 92 };
        }
        91 => {
            v31 = (0i32 as u32);
            pc_ = 94;
        }
        92 => {
            pc_ = 93;
        }
        93 => {
            let t171_ = v7; wr::<u32>(img(0x2f7d014), t171_);
            v50 = ((((v25 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            pc_ = 112;
        }
        94 => {
            v32 = (v21 | (0x4000i32 as u32));
            v21 = v32;
            v33 = (((v31 as u64)).wrapping_mul((0xd4i32 as u64))).wrapping_add(rd::<u64>(v26.wrapping_add(0x100)));
            v25 = (0i32 as u64);
            pc_ = 97;
        }
        95 => {
            pc_ = if (v49 < rd::<u32>(v26.wrapping_add(0xfc))) { 94 } else { 96 };
        }
        96 => {
            v7 = rd::<u32>(fr.at(-0x620));
            pc_ = 93;
        }
        97 => {
            v34 = (v25 as u32);
            v35 = ((((v34 & (1i32 as u32)) != (0i32 as u32))) as u8);
            v36 = ((((v34 & (2i32 as u32)) != (0i32 as u32))) as u8);
            pc_ = if (((v34 & (1i32 as u32)) == (0i32 as u32)) || ((((rd::<u32>(v33.wrapping_add((4i32 as u64)))).wrapping_shr(1) ^ (0xffi32 as u32)) & (1i32 as u32)) == (0i32 as u32))) { 100 } else { 101 };
        }
        98 => {
            pc_ = if (v34.wrapping_add((1i32 as u32)) < (8i32 as u32)) { 97 } else { 99 };
        }
        99 => {
            v26 = rd::<u64>(fr.at(0x10));
            v49 = (rd::<u32>(fr.at(0x68))).wrapping_add((1i32 as u32));
            v31 = v49;
            let t169_ = v49; wr::<u32>(fr.at(0x68), t169_);
            pc_ = 95;
        }
        100 => {
            pc_ = if (((v34 & (2i32 as u32)) == (0i32 as u32)) || ((((rd::<u32>(v33.wrapping_add((4i32 as u64)))).wrapping_shr(2) ^ (0xffi32 as u32)) & (1i32 as u32)) == (0i32 as u32))) { 103 } else { 104 };
        }
        101 => {
            pc_ = 102;
        }
        102 => {
            v25 = ((v34.wrapping_add((1i32 as u32))) as u64);
            pc_ = 98;
        }
        103 => {
            pc_ = if (((v34 & (4i32 as u32)) == (0i32 as u32)) || (((((rd::<u8>(v33.wrapping_add((4i32 as u64)))) as i32) ^ 0xffi32) & 1i32) == 0i32)) { 106 } else { 107 };
        }
        104 => {
            pc_ = 105;
        }
        105 => {
            pc_ = 102;
        }
        106 => {
            call!(0x280b70, fr.at(-0x498), 0x100i32, 0i32);
            v37 = ((rd::<u16>(v33.wrapping_add((2i32 as u64)))) as u64);
            v38 = rd::<u64>(fr.at(0x10));
            v39 = rd::<u64>((((v37.wrapping_add(v37.wrapping_mul((4i32 as u64)))).wrapping_shl(5)).wrapping_add(rd::<u64>(v38.wrapping_add((0x54i32 as u64))))).wrapping_add((8i32 as u64)));
            call!(0x139f890, fr.at(-0x498), fr.at(-0x378), img(0x264d6a8), rd::<u64>(fr.at(0x8)), arg64(fr.at(-0x6e8), (v39) as u64), arg64(fr.at(-0x6e0), (v38) as u64), arg32(fr.at(-0x6d8), (0xffffffffu32) as u32), arg32(fr.at(-0x6d0), (0i32) as u32), arg8(fr.at(-0x6c8), (0i32) as u8), arg8(fr.at(-0x6c0), (0i32) as u8), arg8(fr.at(-0x6b8), (0i32) as u8), arg64(fr.at(-0x6b0), (0i32) as u64));
            v40 = rd::<u64>(fr.at(0x30));
            let t157_ = (rd::<u32>(v40)).wrapping_add((1i32 as u32)); wr::<u32>(v40, t157_);
            call!(0x13a6d20, fr.at(-0x378), v33, 0i32, ((v34 & (4i32 as u32)) != (0i32 as u32)), arg8(fr.at(-0x6e8), (v35) as u8), arg8(fr.at(-0x6e0), (v36) as u8), arg32(fr.at(-0x6d8), (0i32) as u32));
            v41 = (if (((rd::<u32>(fr.at(-0x494))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x490)) } else { fr.at(-0x490) });
            call!(0x138cd90, rd::<u64>(img(0x3a28a08)), fr.at(-0x378), img(0x3a3c070), fr.at(-0x4f8), arg64(fr.at(-0x6e8), (v41) as u64), arg32(fr.at(-0x6e0), (v32) as u32), arg8(fr.at(-0x6d8), (0i32) as u8));
            v42 = rd::<u64>(fr.at(0x30));
            let t159_ = (rd::<u32>(v42)).wrapping_add((1i32 as u32)); wr::<u32>(v42, t159_);
            call!(0x13a6d20, fr.at(-0x378), v33, 0i32, ((v34 & (4i32 as u32)) != (0i32 as u32)), arg8(fr.at(-0x6e8), (v35) as u8), arg8(fr.at(-0x6e0), (v36) as u8), arg32(fr.at(-0x6d8), (0i32) as u32));
            v43 = ((rd::<u16>(img(0x3a3c498))) as u64);
            v44 = (v43.wrapping_add(v43.wrapping_mul((4i32 as u64)))).wrapping_mul((8i32 as u64));
            v45 = (((rd::<u16>(v44.wrapping_add(img(0x3a293aa)))) as u64)).wrapping_add(rd::<u64>((rd::<u64>(img(0x3a3c4a0))).wrapping_add((0xf0i32 as u64))));
            let t161_ = (((((rd::<u8>(v45)) as i32) & (((rd::<u8>(v44.wrapping_add(img(0x3a293ac)))) as i32) ^ 0xffi32))) as u8); wr::<u8>(v45, t161_);
            let t163_ = (((((rd::<u8>(v45.wrapping_add(0x1))) as i32) & (((rd::<u8>(v44.wrapping_add(img(0x3a293ad)))) as i32) ^ 0xffi32))) as u8); wr::<u8>(v45.wrapping_add(0x1), t163_);
            v46 = h::shl16((1i32 as u16), ((rd::<u8>(v44.wrapping_add(img(0x3a293af)))) as u16));
            let t165_ = (((((rd::<u8>(v45.wrapping_add(0x1))) as i32) | (v46 as i32))) as u8); wr::<u8>(v45.wrapping_add(0x1), t165_);
            let t167_ = (((((rd::<u8>(v45)) as i32) | ((((((v46 as i32)).wrapping_shr(8)) as u16)) as i32))) as u8); wr::<u8>(v45, t167_);
            v47 = (if (((rd::<u32>(fr.at(-0x494))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x490)) } else { fr.at(-0x490) });
            call!(0x138cd90, rd::<u64>(img(0x3a28a08)), fr.at(-0x378), img(0x3a3c070), fr.at(-0x4f8), arg64(fr.at(-0x6e8), (v47) as u64), arg32(fr.at(-0x6e0), (v32) as u32), arg8(fr.at(-0x6d8), (0i32) as u8));
            v48 = ((rd::<u32>(fr.at(-0x494))) as u8);
            pc_ = if ((((v48 as i32) & 2i32) != 0i32) && (((v48 as i32) & 1i32) != 0i32)) { 109 } else { 110 };
        }
        107 => {
            pc_ = 108;
        }
        108 => {
            pc_ = 105;
        }
        109 => {
            call!(0x280220, rd::<u64>(fr.at(-0x490)), 0i32);
            pc_ = 111;
        }
        110 => {
            pc_ = 111;
        }
        111 => {
            pc_ = 108;
        }
        112 => {
            pc_ = if (rd::<u64>(fr.at(-0x688)) > (0i32 as u64)) { 113 } else { 114 };
        }
        113 => {
            v57 = (0i32 as u64);
            pc_ = 116;
        }
        114 => {
            pc_ = 115;
        }
        115 => {
            call!(0x280520, rd::<u64>(fr.at(-0x690)));
            pc_ = if (rd::<u64>(fr.at(-0x4c8)) != (0i32 as u64)) { 119 } else { 120 };
        }
        116 => {
            call!(0x280520, rd::<u64>((rd::<u64>(fr.at(-0x690))).wrapping_add(v57.wrapping_mul((8i32 as u64)))));
            v57 = v57.wrapping_add((1i32 as u64));
            pc_ = 117;
        }
        117 => {
            pc_ = if (v57 < rd::<u64>(fr.at(-0x688))) { 116 } else { 118 };
        }
        118 => {
            pc_ = 115;
        }
        119 => {
            call!(0x280220, rd::<u64>(fr.at(-0x4c8)), 0i32);
            pc_ = 121;
        }
        120 => {
            pc_ = 121;
        }
        121 => {
            let t173_ = (0i32 as u8); wr::<u8>(img(0x3764583), t173_);
            return (v50 as u64);
        }
        122 => {
            v59 = (1i32 as u32);
            pc_ = 124;
        }
        123 => {
            pc_ = if (v52 == (1i32 as u32)) { 125 } else { 126 };
        }
        124 => {
            v21 = (v59 | v58);
            call!(0x139dd70, fr.at(-0x378), v53, v54, rd::<u32>(fr.at(0x20)), arg32(fr.at(-0x6e8), (rd::<u32>(fr.at(0x28))) as u32));
            v60 = v8.wrapping_add(0x34);
            pc_ = if (((rd::<u8>(v60)) as i32) != 0i32) { 134 } else { 135 };
        }
        125 => {
            v59 = (2i32 as u32);
            pc_ = 127;
        }
        126 => {
            pc_ = if (v52 == (2i32 as u32)) { 128 } else { 129 };
        }
        127 => {
            pc_ = 124;
        }
        128 => {
            v59 = (4i32 as u32);
            pc_ = 130;
        }
        129 => {
            pc_ = if (v52 == (3i32 as u32)) { 131 } else { 132 };
        }
        130 => {
            pc_ = 127;
        }
        131 => {
            v59 = (0x20i32 as u32);
            pc_ = 133;
        }
        132 => {
            v59 = (0i32 as u32);
            pc_ = 133;
        }
        133 => {
            pc_ = 130;
        }
        134 => {
            let t175_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x28), t175_);
            let t177_ = (2i32 as u64); wr::<u64>(v8.wrapping_add(0x2c), t177_);
            let t179_ = (0i32 as u8); wr::<u8>(v60, t179_);
            pc_ = 136;
        }
        135 => {
            pc_ = 136;
        }
        136 => {
            v61 = rd::<u32>(v8.wrapping_add(0x30));
            v62 = v61;
            pc_ = if (v61 != rd::<u32>(v8.wrapping_add(0x2c))) { 137 } else { 138 };
        }
        137 => {
            pc_ = 140;
        }
        138 => {
            pc_ = 139;
        }
        139 => {
            v63 = v8;
            pc_ = 177;
        }
        140 => {
            pc_ = if true { 141 } else { 142 };
        }
        141 => {
            pc_ = if (v62 == (0i32 as u32)) { 143 } else { 144 };
        }
        142 => {
            pc_ = 112;
        }
        143 => {
            pc_ = 146;
        }
        144 => {
            pc_ = if (rd::<u32>(v8.wrapping_add(0x20)) == (1i32 as u32)) { 171 } else { 172 };
        }
        145 => {
            v73 = v62.wrapping_add((1i32 as u32));
            v62 = v73;
            let t201_ = v73; wr::<u32>(v8.wrapping_add(0x30), t201_);
            pc_ = if (v73 == rd::<u32>(v8.wrapping_add(0x2c))) { 174 } else { 175 };
        }
        146 => {
            v64 = v8.wrapping_add(0x44);
            pc_ = if (((rd::<u8>(v64)) as i32) != 0i32) { 147 } else { 148 };
        }
        147 => {
            let t181_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x38), t181_);
            let t183_ = (2i32 as u64); wr::<u64>(v8.wrapping_add(0x3c), t183_);
            let t185_ = (0i32 as u8); wr::<u8>(v64, t185_);
            pc_ = 149;
        }
        148 => {
            pc_ = 149;
        }
        149 => {
            v65 = rd::<u32>(v8.wrapping_add(0x40));
            v66 = v65;
            pc_ = if (v65 != rd::<u32>(v8.wrapping_add(0x3c))) { 150 } else { 151 };
        }
        150 => {
            v68 = ((rd::<u32>(fr.at(-0x624))) as u8);
            pc_ = 153;
        }
        151 => {
            pc_ = 152;
        }
        152 => {
            v67 = v8;
            pc_ = 170;
        }
        153 => {
            pc_ = if true { 154 } else { 155 };
        }
        154 => {
            pc_ = if ((v68 as i32) != 0i32) { 156 } else { 157 };
        }
        155 => {
            pc_ = 142;
        }
        156 => {
            v69 = v66;
            pc_ = if (v69 != (1i32 as u32)) { 159 } else { 160 };
        }
        157 => {
            pc_ = 158;
        }
        158 => {
            pc_ = if (v66 != (1i32 as u32)) { 163 } else { 164 };
        }
        159 => {
            v70 = (((v21 & 0xf7ffffffu32)) as u64);
            v71 = (0i32 as u32);
            pc_ = 161;
        }
        160 => {
            v71 = v69;
            v70 = (((v21 | (0x8000000i32 as u32))) as u64);
            pc_ = 161;
        }
        161 => {
            pc_ = 162;
        }
        162 => {
            v74 = v8.wrapping_add(0x54);
            pc_ = if (((rd::<u8>(v74)) as i32) != 0i32) { 178 } else { 179 };
        }
        163 => {
            v70 = (((v21 & 0xf7ffffffu32)) as u64);
            v71 = (0i32 as u32);
            pc_ = 162;
        }
        164 => {
            pc_ = 165;
        }
        165 => {
            pc_ = 166;
        }
        166 => {
            v72 = v66.wrapping_add((1i32 as u32));
            v66 = v72;
            let t187_ = v72; wr::<u32>(v8.wrapping_add(0x40), t187_);
            pc_ = if (v72 == rd::<u32>(v8.wrapping_add(0x3c))) { 167 } else { 168 };
        }
        167 => {
            v67 = v8;
            pc_ = 170;
        }
        168 => {
            pc_ = 169;
        }
        169 => {
            pc_ = 153;
        }
        170 => {
            let t189_ = (1i32 as u8); wr::<u8>(v67.wrapping_add(0x44), t189_);
            v62 = rd::<u32>(v67.wrapping_add(0x30));
            v8 = v67;
            pc_ = 145;
        }
        171 => {
            let t191_ = (7i32 as u32); wr::<u32>(fr.at(-0x368), t191_);
            let t193_ = (0i32 as u8); wr::<u8>((rd::<u64>(fr.at(-0x2a0))).wrapping_add((0x19i32 as u64)), t193_);
            let t195_ = (0i32 as u8); wr::<u8>((rd::<u64>(fr.at(-0x2a0))).wrapping_add((0x21i32 as u64)), t195_);
            let t197_ = (0i32 as u8); wr::<u8>((rd::<u64>(fr.at(-0x2a0))).wrapping_add((0x26i32 as u64)), t197_);
            let t199_ = (0i32 as u8); wr::<u8>((rd::<u64>(fr.at(-0x2a0))).wrapping_add((0x15i32 as u64)), t199_);
            pc_ = 146;
        }
        172 => {
            pc_ = 173;
        }
        173 => {
            pc_ = 145;
        }
        174 => {
            v11 = rd::<u32>(fr.at(-0x64c));
            v63 = v8;
            pc_ = 177;
        }
        175 => {
            pc_ = 176;
        }
        176 => {
            pc_ = 140;
        }
        177 => {
            let t203_ = (1i32 as u8); wr::<u8>(v63.wrapping_add(0x34), t203_);
            v53 = ((rd::<u32>(v63.wrapping_add(0x20))) as u64);
            v8 = v63;
            pc_ = 86;
        }
        178 => {
            let t205_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x48), t205_);
            let t207_ = (2i32 as u64); wr::<u64>(v8.wrapping_add(0x4c), t207_);
            let t209_ = (0i32 as u8); wr::<u8>(v74, t209_);
            pc_ = 180;
        }
        179 => {
            pc_ = 180;
        }
        180 => {
            v75 = rd::<u32>(v8.wrapping_add(0x50));
            v76 = v75;
            pc_ = if (v75 != rd::<u32>(v8.wrapping_add(0x4c))) { 181 } else { 182 };
        }
        181 => {
            pc_ = 184;
        }
        182 => {
            pc_ = 183;
        }
        183 => {
            v77 = v8;
            v21 = (v70 as u32);
            pc_ = 198;
        }
        184 => {
            pc_ = if true { 185 } else { 186 };
        }
        185 => {
            pc_ = if ((((rd::<u8>(fr.at(-0x6a0))) as i32) == 0i32) || (rd::<u64>((v51.wrapping_add((((rd::<u8>((rd::<u64>(fr.at(0x18))).wrapping_add((0x40i32 as u64)))) as u64)).wrapping_mul((8i32 as u64)))).wrapping_add((0x30i32 as u64))) == (0i32 as u64))) { 187 } else { 188 };
        }
        186 => {
            pc_ = 112;
        }
        187 => {
            pc_ = if (v76 != (1i32 as u32)) { 190 } else { 191 };
        }
        188 => {
            pc_ = 193;
        }
        189 => {
            pc_ = 194;
        }
        190 => {
            pc_ = 193;
        }
        191 => {
            pc_ = 192;
        }
        192 => {
            pc_ = 189;
        }
        193 => {
            v79 = v8.wrapping_add(0xb4);
            pc_ = if (((rd::<u8>(v79)) as i32) != 0i32) { 199 } else { 200 };
        }
        194 => {
            v78 = v76.wrapping_add((1i32 as u32));
            v76 = v78;
            let t211_ = v78; wr::<u32>(v8.wrapping_add(0x50), t211_);
            pc_ = if (v78 == rd::<u32>(v8.wrapping_add(0x4c))) { 195 } else { 196 };
        }
        195 => {
            v77 = v8;
            v21 = (v70 as u32);
            pc_ = 198;
        }
        196 => {
            pc_ = 197;
        }
        197 => {
            pc_ = 184;
        }
        198 => {
            v68 = ((rd::<u32>(fr.at(-0x624))) as u8);
            let t213_ = (1i32 as u8); wr::<u8>(v77.wrapping_add(0x54), t213_);
            v66 = rd::<u32>(v77.wrapping_add(0x40));
            v8 = v77;
            pc_ = 166;
        }
        199 => {
            let t215_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0xa8), t215_);
            let t217_ = (2i32 as u64); wr::<u64>(v8.wrapping_add(0xac), t217_);
            let t219_ = (0i32 as u8); wr::<u8>(v79, t219_);
            pc_ = 201;
        }
        200 => {
            pc_ = 201;
        }
        201 => {
            v80 = rd::<u32>(v8.wrapping_add(0xb0));
            v81 = v80;
            pc_ = if (v80 != rd::<u32>(v8.wrapping_add(0xac))) { 202 } else { 203 };
        }
        202 => {
            v82 = ((rd::<u32>(fr.at(-0x628))) as u8);
            pc_ = 205;
        }
        203 => {
            pc_ = 204;
        }
        204 => {
            pc_ = 223;
        }
        205 => {
            pc_ = if true { 206 } else { 207 };
        }
        206 => {
            v83 = v81;
            v84 = (v83 as u64);
            pc_ = if (((v82 as i32) == 0i32) || (rd::<u32>(v8.wrapping_add(0x20)) == (3i32 as u32))) { 208 } else { 209 };
        }
        207 => {
            pc_ = 112;
        }
        208 => {
            pc_ = if (v83 != (1i32 as u32)) { 211 } else { 212 };
        }
        209 => {
            pc_ = 218;
        }
        210 => {
            pc_ = 219;
        }
        211 => {
            v70 = ((((v70 as u32) & 0xffff7fffu32)) as u64);
            pc_ = 214;
        }
        212 => {
            pc_ = 213;
        }
        213 => {
            pc_ = if (rd::<u32>(fr.at(-0x5c8)) != (0i32 as u32)) { 215 } else { 216 };
        }
        214 => {
            v218 = v8.wrapping_add(0x64);
            v219 = rd::<u32>((rd::<u64>(v26.wrapping_add(0x74))).wrapping_add((0x18i32 as u64)));
            pc_ = if (((rd::<u8>(v218)) as i32) != 0i32) { 391 } else { 392 };
        }
        215 => {
            v81 = (v84 as u32);
            pc_ = 218;
        }
        216 => {
            pc_ = 217;
        }
        217 => {
            pc_ = 210;
        }
        218 => {
            pc_ = if (v81 != (1i32 as u32)) { 388 } else { 389 };
        }
        219 => {
            v85 = ((v84.wrapping_add((1i32 as u64))) as u32);
            v81 = v85;
            let t221_ = v85; wr::<u32>(v8.wrapping_add(0xb0), t221_);
            pc_ = if (v85 == rd::<u32>(v8.wrapping_add(0xac))) { 220 } else { 221 };
        }
        220 => {
            v51 = rd::<u64>(fr.at(0x38));
            pc_ = 223;
        }
        221 => {
            pc_ = 222;
        }
        222 => {
            pc_ = 205;
        }
        223 => {
            let t223_ = (1i32 as u8); wr::<u8>(v8.wrapping_add(0xb4), t223_);
            v86 = v8.wrapping_add(0x74);
            v87 = rd::<u32>(v26.wrapping_add(0x1c8));
            pc_ = if (((rd::<u8>(v86)) as i32) != 0i32) { 224 } else { 225 };
        }
        224 => {
            let t225_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x68), t225_);
            let t227_ = v87; wr::<u32>(v8.wrapping_add(0x6c), t227_);
            let t229_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x70), t229_);
            let t231_ = (0i32 as u8); wr::<u8>(v86, t231_);
            pc_ = 226;
        }
        225 => {
            pc_ = 226;
        }
        226 => {
            v88 = rd::<u32>(v8.wrapping_add(0x70));
            v89 = (v88 as u64);
            pc_ = if (v88 != rd::<u32>(v8.wrapping_add(0x6c))) { 227 } else { 228 };
        }
        227 => {
            pc_ = 230;
        }
        228 => {
            pc_ = 229;
        }
        229 => {
            v127 = v8.wrapping_add(0x84);
            v128 = rd::<u32>(v26.wrapping_add(0x1e0));
            pc_ = if (((rd::<u8>(v127)) as i32) != 0i32) { 266 } else { 267 };
        }
        230 => {
            v90 = (v89.wrapping_mul((0x5d8i32 as u64))).wrapping_add(rd::<u64>(v26.wrapping_add(0x1cc)));
            let t233_ = v90; wr::<u64>(fr.at(-0x698), t233_);
            v91 = ((rd::<u32>(v90.wrapping_add((4i32 as u64)))) as u64);
            v92 = rd::<u32>((rd::<u64>(v26.wrapping_add(0x130))).wrapping_add(v91.wrapping_mul((8i32 as u64))));
            v93 = call!(0x12fc460, v26, v91);
            pc_ = if (v92 != (3i32 as u32)) { 233 } else { 234 };
        }
        231 => {
            pc_ = if (rd::<u32>(v125) != rd::<u32>(v8.wrapping_add(0x6c))) { 230 } else { 232 };
        }
        232 => {
            v7 = rd::<u32>(fr.at(-0x620));
            v51 = rd::<u64>(fr.at(0x38));
            pc_ = 229;
        }
        233 => {
            let t235_ = v93; wr::<u64>(fr.at(-0x668), t235_);
            let t237_ = v92; wr::<u32>(fr.at(-0x660), t237_);
            let t239_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t239_);
            let t241_ = (0i32 as u64); wr::<u64>(fr.at(-0x658), t241_);
            v94 = call!(0x13a3990, fr.at(-0x690));
            v95 = rd::<u64>(fr.at(-0x658));
            let t243_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v94, t243_);
            let t245_ = v95; wr::<u64>(v94.wrapping_add((0x10i32 as u64)), t245_);
            pc_ = 235;
        }
        234 => {
            pc_ = if (rd::<u32>(v93.wrapping_add((0x10i32 as u64))) > (0i32 as u32)) { 236 } else { 237 };
        }
        235 => {
            pc_ = 242;
        }
        236 => {
            v96 = rd::<u64>(fr.at(0x10));
            v97 = (0i32 as u32);
            pc_ = 239;
        }
        237 => {
            pc_ = 238;
        }
        238 => {
            v90 = rd::<u64>(fr.at(-0x698));
            pc_ = 235;
        }
        239 => {
            v98 = v97;
            v97 = v98.wrapping_add((1i32 as u32));
            v99 = ((rd::<u32>((rd::<u64>(v93.wrapping_add((0x14i32 as u64)))).wrapping_add((((v98 as u64)).wrapping_add(((v98 as u64)).wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64))))) as u64);
            v100 = (rd::<u64>(v96.wrapping_add(0x130))).wrapping_add(v99.wrapping_mul((8i32 as u64)));
            v101 = call!(0x12fc460, v96, v99);
            call!(0x13a3890, fr.at(-0x690), v101, rd::<u32>(v100), v96, arg32(fr.at(-0x6e8), (v98.wrapping_add((1i32 as u32))) as u32));
            pc_ = 240;
        }
        240 => {
            pc_ = if (v98.wrapping_add((1i32 as u32)) < rd::<u32>(v93.wrapping_add((0x10i32 as u64)))) { 239 } else { 241 };
        }
        241 => {
            pc_ = 238;
        }
        242 => {
            pc_ = if (rd::<u64>(fr.at(-0x678)) > (0i32 as u64)) { 243 } else { 244 };
        }
        243 => {
            v102 = (((((rd::<u64>(fr.at(-0x680))) as u32) & (7i32 as u32))) as u64);
            v103 = (v102.wrapping_add(v102.wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64));
            v104 = (rd::<u64>((rd::<u64>(fr.at(-0x690))).wrapping_add((((rd::<u64>(fr.at(-0x680))).wrapping_shr(3) & (rd::<u64>(fr.at(-0x688))).wrapping_sub((1i32 as u64)))).wrapping_mul((8i32 as u64))))).wrapping_add(v103);
            v105 = rd::<u128>(v104);
            v106 = rd::<u64>(v104.wrapping_add((0x10i32 as u64)));
            let t247_ = (rd::<u64>(fr.at(-0x678))).wrapping_sub((1i32 as u64)); wr::<u64>(fr.at(-0x678), t247_);
            let t249_ = (rd::<u64>(fr.at(-0x680))).wrapping_add((1i32 as u64)); wr::<u64>(fr.at(-0x680), t249_);
            let t251_ = v105; wr::<u128>(fr.at(-0x530), t251_);
            v107 = rd::<u64>(fr.at(-0x530));
            let t253_ = v106; wr::<u64>(fr.at(-0x520), t253_);
            v108 = ((((((((v105.wrapping_shr(64)) as u32)) as i32)) as u64)).wrapping_mul((4i32 as u64))).wrapping_add(img(0x27d3350));
            v109 = rd::<u32>(v108);
            let t255_ = v108; wr::<u64>(fr.at(-0x648), t255_);
            pc_ = if (v109 > (0i32 as u32)) { 245 } else { 246 };
        }
        244 => {
            v8 = rd::<u64>(fr.at(-0x670));
            v125 = v8.wrapping_add(0x70);
            let t287_ = (rd::<u32>(v125)).wrapping_add((1i32 as u32)); wr::<u32>(v125, t287_);
            v126 = ((call!(0x2a64a0)) as u32);
            v26 = rd::<u64>(fr.at(0x10));
            let t289_ = (((if (v126.wrapping_sub(rd::<u32>(fr.at(-0x650))) >= rd::<u32>(fr.at(0x60))) { (0i32 as u32) } else { ((rd::<u8>(img(0x3764583))) as u32) })) as u8); wr::<u8>(img(0x3764583), t289_);
            v89 = ((rd::<u32>(v125)) as u64);
            pc_ = 231;
        }
        245 => {
            v110 = (((v71 & (1i32 as u32))) as u8);
            v111 = (0i32 as u32);
            pc_ = 248;
        }
        246 => {
            pc_ = 247;
        }
        247 => {
            pc_ = if (((rd::<u8>(fr.at(-0x524))) as i32) != 0i32) { 260 } else { 261 };
        }
        248 => {
            let t257_ = v90; wr::<u64>(fr.at(-0x598), t257_);
            let t259_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t259_);
            v112 = ((((v90 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            v113 = (((v70 & (0xf9ff887fu32 as u64))) as u32);
            let t261_ = rd::<u64>(fr.at(0x10)); wr::<u64>(fr.at(-0x5a8), t261_);
            let t263_ = (4i32 as u32); wr::<u32>(fr.at(-0x5b8), t263_);
            let t265_ = v71; wr::<u32>(fr.at(-0x5a0), t265_);
            pc_ = if ((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) == (0i32 as u32)) || ((rd::<u32>(fr.at(-0x51c)) & (0x400i32 as u32)) != (0i32 as u32))) { 251 } else { 252 };
        }
        249 => {
            pc_ = if (v121.wrapping_add((1i32 as u32)) < rd::<u32>(rd::<u64>(fr.at(-0x648)))) { 248 } else { 250 };
        }
        250 => {
            pc_ = 247;
        }
        251 => {
            v70 = (((v113 | (0x4000100i32 as u32))) as u64);
            pc_ = 253;
        }
        252 => {
            v112 = ((((v90 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            v70 = (((v113 | (0x2000100i32 as u32))) as u64);
            pc_ = 253;
        }
        253 => {
            call!(0x280b70, fr.at(-0x268), 0x100i32, 0i32);
            v114 = rd::<u64>(rd::<u64>(fr.at(0x40)));
            pc_ = if (v114 == (0i32 as u64)) { 254 } else { 255 };
        }
        254 => {
            v115 = (0i32 as u8);
            pc_ = 256;
        }
        255 => {
            v115 = (((v107 == v114)) as u8);
            pc_ = 256;
        }
        256 => {
            v116 = rd::<u64>(fr.at(-0x698));
            v117 = rd::<u64>(fr.at(0x10));
            v118 = v115;
            v119 = ((rd::<u32>(v116)) as u64);
            v120 = (((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) != (0i32 as u32))) as u8);
            v121 = v111;
            v122 = rd::<u64>((((v119.wrapping_add(v119.wrapping_mul((4i32 as u64)))).wrapping_shl(5)).wrapping_add(rd::<u64>(v117.wrapping_add((0x54i32 as u64))))).wrapping_add((8i32 as u64)));
            call!(0x139f890, fr.at(-0x268), fr.at(-0x378), img(0x27d3470), rd::<u64>(fr.at(0x8)), arg64(fr.at(-0x6e8), (v122) as u64), arg64(fr.at(-0x6e0), (v117) as u64), arg32(fr.at(-0x6d8), (rd::<u32>(v116.wrapping_add(0x4))) as u32), arg32(fr.at(-0x6d0), (v121) as u32), arg8(fr.at(-0x6c8), (v110) as u8), arg8(fr.at(-0x6c0), (v120) as u8), arg8(fr.at(-0x6b8), (v118) as u8), arg64(fr.at(-0x6b0), (v107) as u64));
            let t267_ = (v70 as u32); wr::<u32>(fr.at(-0x5e0), t267_);
            let t269_ = img(0x27d3450); wr::<u64>(fr.at(-0x618), t269_);
            let t271_ = fr.at(-0x378); wr::<u64>(fr.at(-0x610), t271_);
            let t273_ = fr.at(-0x268); wr::<u64>(fr.at(-0x608), t273_);
            let t275_ = rd::<u64>(fr.at(0x50)); wr::<u64>(fr.at(-0x600), t275_);
            let t277_ = rd::<u64>(fr.at(0x30)); wr::<u64>(fr.at(-0x5f8), t277_);
            let t279_ = fr.at(-0x4f8); wr::<u64>(fr.at(-0x5f0), t279_);
            let t281_ = img(0x3a3d850); wr::<u64>(fr.at(-0x5e8), t281_);
            v123 = v112;
            call!(0x13a1230, fr.at(-0x5b8), fr.at(-0x378), 0i32, fr.at(-0x690), arg64(fr.at(-0x6e8), (fr.at(-0x530)) as u64), arg32(fr.at(-0x6e0), (v121) as u32), arg8(fr.at(-0x6d8), (v123) as u8), arg64(fr.at(-0x6d0), (rd::<u64>(fr.at(0x38))) as u64), arg64(fr.at(-0x6c8), (fr.at(-0x618)) as u64));
            v124 = ((rd::<u32>(fr.at(-0x264))) as u8);
            pc_ = if ((((v124 as i32) & 2i32) != 0i32) && (((v124 as i32) & 1i32) != 0i32)) { 257 } else { 258 };
        }
        257 => {
            call!(0x280220, rd::<u64>(fr.at(-0x260)), 0i32);
            pc_ = 259;
        }
        258 => {
            pc_ = 259;
        }
        259 => {
            v111 = v121.wrapping_add((1i32 as u32));
            v90 = rd::<u64>(fr.at(-0x698));
            pc_ = 249;
        }
        260 => {
            call!(0x1a28750, v107, 0i32, rd::<u32>(fr.at(-0x520)));
            pc_ = if (v107 != (0i32 as u64)) { 263 } else { 264 };
        }
        261 => {
            pc_ = 262;
        }
        262 => {
            v90 = rd::<u64>(fr.at(-0x698));
            pc_ = 242;
        }
        263 => {
            call!(0x136f150, rd::<u64>(v107.wrapping_add((4i32 as u64))));
            let t283_ = (0i32 as u32); wr::<u32>(v107, t283_);
            let t285_ = (0i32 as u64); wr::<u64>(v107.wrapping_add((4i32 as u64)), t285_);
            call!(0x1a21c20, v107, 0xci32);
            pc_ = 265;
        }
        264 => {
            pc_ = 265;
        }
        265 => {
            pc_ = 262;
        }
        266 => {
            let t291_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x78), t291_);
            let t293_ = v128; wr::<u32>(v8.wrapping_add(0x7c), t293_);
            let t295_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x80), t295_);
            let t297_ = (0i32 as u8); wr::<u8>(v127, t297_);
            pc_ = 268;
        }
        267 => {
            pc_ = 268;
        }
        268 => {
            v129 = rd::<u32>(v8.wrapping_add(0x80));
            v130 = (v129 as u64);
            pc_ = if (v129 != rd::<u32>(v8.wrapping_add(0x7c))) { 269 } else { 270 };
        }
        269 => {
            pc_ = 272;
        }
        270 => {
            pc_ = 271;
        }
        271 => {
            v131 = v70;
            pc_ = 320;
        }
        272 => {
            pc_ = if true { 273 } else { 274 };
        }
        273 => {
            v132 = (v130.wrapping_mul((0x2f8i32 as u64))).wrapping_add(rd::<u64>(v26.wrapping_add(0x1e4)));
            let t299_ = v132; wr::<u64>(fr.at(-0x698), t299_);
            v133 = ((rd::<u32>(v132.wrapping_add((4i32 as u64)))) as u64);
            v134 = rd::<u32>((rd::<u64>(v26.wrapping_add(0x130))).wrapping_add(v133.wrapping_mul((8i32 as u64))));
            v135 = call!(0x12fc460, v26, v133);
            pc_ = if (v134 != (3i32 as u32)) { 275 } else { 276 };
        }
        274 => {
            pc_ = 112;
        }
        275 => {
            let t301_ = v135; wr::<u64>(fr.at(-0x668), t301_);
            let t303_ = v134; wr::<u32>(fr.at(-0x660), t303_);
            let t305_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t305_);
            let t307_ = (0i32 as u64); wr::<u64>(fr.at(-0x658), t307_);
            v136 = call!(0x13a3990, fr.at(-0x690));
            v137 = rd::<u64>(fr.at(-0x658));
            let t309_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v136, t309_);
            let t311_ = v137; wr::<u64>(v136.wrapping_add((0x10i32 as u64)), t311_);
            pc_ = 277;
        }
        276 => {
            pc_ = if (rd::<u32>(v135.wrapping_add((0x10i32 as u64))) > (0i32 as u32)) { 278 } else { 279 };
        }
        277 => {
            pc_ = if (rd::<u64>(fr.at(-0x678)) > (0i32 as u64)) { 284 } else { 285 };
        }
        278 => {
            v138 = (0i32 as u32);
            pc_ = 281;
        }
        279 => {
            pc_ = 280;
        }
        280 => {
            v132 = rd::<u64>(fr.at(-0x698));
            pc_ = 277;
        }
        281 => {
            v139 = rd::<u64>(fr.at(0x10));
            v140 = v138;
            v138 = v140.wrapping_add((1i32 as u32));
            v141 = ((rd::<u32>((rd::<u64>(v135.wrapping_add((0x14i32 as u64)))).wrapping_add((((v140 as u64)).wrapping_add(((v140 as u64)).wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64))))) as u64);
            v142 = (rd::<u64>(v139.wrapping_add(0x130))).wrapping_add(v141.wrapping_mul((8i32 as u64)));
            v143 = call!(0x12fc460, v139, v141, v139);
            call!(0x13a3890, fr.at(-0x690), v143, rd::<u32>(v142), rd::<u64>(fr.at(0x10)), arg32(fr.at(-0x6e8), (v140.wrapping_add((1i32 as u32))) as u32));
            pc_ = 282;
        }
        282 => {
            pc_ = if (v140.wrapping_add((1i32 as u32)) < rd::<u32>(v135.wrapping_add((0x10i32 as u64)))) { 281 } else { 283 };
        }
        283 => {
            pc_ = 280;
        }
        284 => {
            pc_ = 287;
        }
        285 => {
            pc_ = 286;
        }
        286 => {
            v8 = rd::<u64>(fr.at(-0x670));
            v168 = v8.wrapping_add(0x80);
            let t353_ = (rd::<u32>(v168)).wrapping_add((1i32 as u32)); wr::<u32>(v168, t353_);
            v169 = ((call!(0x2a64a0)) as u32);
            pc_ = if (v169.wrapping_sub(rd::<u32>(fr.at(-0x650))) >= rd::<u32>(fr.at(0x60))) { 314 } else { 315 };
        }
        287 => {
            pc_ = if true { 288 } else { 289 };
        }
        288 => {
            v144 = (((((rd::<u64>(fr.at(-0x680))) as u32) & (7i32 as u32))) as u64);
            v145 = (v144.wrapping_add(v144.wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64));
            v146 = (rd::<u64>((rd::<u64>(fr.at(-0x690))).wrapping_add((((rd::<u64>(fr.at(-0x680))).wrapping_shr(3) & (rd::<u64>(fr.at(-0x688))).wrapping_sub((1i32 as u64)))).wrapping_mul((8i32 as u64))))).wrapping_add(v145);
            v147 = rd::<u128>(v146);
            v148 = rd::<u64>(v146.wrapping_add((0x10i32 as u64)));
            let t313_ = (rd::<u64>(fr.at(-0x678))).wrapping_sub((1i32 as u64)); wr::<u64>(fr.at(-0x678), t313_);
            let t315_ = (rd::<u64>(fr.at(-0x680))).wrapping_add((1i32 as u64)); wr::<u64>(fr.at(-0x680), t315_);
            let t317_ = v147; wr::<u128>(fr.at(-0x518), t317_);
            v149 = rd::<u64>(fr.at(-0x518));
            let t319_ = v148; wr::<u64>(fr.at(-0x508), t319_);
            v150 = ((((((((v147.wrapping_shr(64)) as u32)) as i32)) as u64)).wrapping_mul((4i32 as u64))).wrapping_add(img(0x27d3350));
            v151 = rd::<u32>(v150);
            let t321_ = v150; wr::<u64>(fr.at(-0x648), t321_);
            pc_ = if (v151 <= (0i32 as u32)) { 290 } else { 291 };
        }
        289 => {
            pc_ = 286;
        }
        290 => {
            v152 = v70;
            pc_ = 292;
        }
        291 => {
            v153 = (((v71 & (1i32 as u32))) as u8);
            v154 = (0i32 as u32);
            v152 = v70;
            pc_ = 293;
        }
        292 => {
            pc_ = if (((rd::<u8>(fr.at(-0x50c))) as i32) != 0i32) { 305 } else { 306 };
        }
        293 => {
            let t323_ = v132; wr::<u64>(fr.at(-0x590), t323_);
            let t325_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t325_);
            v155 = (((v152 & (0xf9ff887fu32 as u64))) as u32);
            v156 = ((((v132 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            let t327_ = rd::<u64>(fr.at(0x10)); wr::<u64>(fr.at(-0x5a8), t327_);
            let t329_ = (5i32 as u32); wr::<u32>(fr.at(-0x5b8), t329_);
            let t331_ = v71; wr::<u32>(fr.at(-0x5a0), t331_);
            pc_ = if ((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) == (0i32 as u32)) || ((rd::<u32>(fr.at(-0x504)) & (0x400i32 as u32)) != (0i32 as u32))) { 296 } else { 297 };
        }
        294 => {
            pc_ = if (v164.wrapping_add((1i32 as u32)) < rd::<u32>(rd::<u64>(fr.at(-0x648)))) { 293 } else { 295 };
        }
        295 => {
            pc_ = 292;
        }
        296 => {
            v152 = (((v155 | (0x4000200i32 as u32))) as u64);
            pc_ = 298;
        }
        297 => {
            v156 = ((((v132 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            v152 = (((v155 | (0x2000200i32 as u32))) as u64);
            pc_ = 298;
        }
        298 => {
            call!(0x280b70, fr.at(-0x268), 0x100i32, 0i32);
            v157 = rd::<u64>(rd::<u64>(fr.at(0x40)));
            pc_ = if (v157 == (0i32 as u64)) { 299 } else { 300 };
        }
        299 => {
            v158 = (0i32 as u8);
            pc_ = 301;
        }
        300 => {
            v158 = (((v149 == v157)) as u8);
            pc_ = 301;
        }
        301 => {
            v159 = rd::<u64>(fr.at(-0x698));
            v160 = rd::<u64>(fr.at(0x10));
            v161 = v158;
            v162 = ((rd::<u32>(v159)) as u64);
            v163 = (((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) != (0i32 as u32))) as u8);
            v164 = v154;
            v165 = rd::<u64>((((v162.wrapping_add(v162.wrapping_mul((4i32 as u64)))).wrapping_shl(5)).wrapping_add(rd::<u64>(v160.wrapping_add((0x54i32 as u64))))).wrapping_add((8i32 as u64)));
            call!(0x139f890, fr.at(-0x268), fr.at(-0x378), img(0x26f4ef0), rd::<u64>(fr.at(0x8)), arg64(fr.at(-0x6e8), (v165) as u64), arg64(fr.at(-0x6e0), (v160) as u64), arg32(fr.at(-0x6d8), (rd::<u32>(v159.wrapping_add(0x4))) as u32), arg32(fr.at(-0x6d0), (v164) as u32), arg8(fr.at(-0x6c8), (v153) as u8), arg8(fr.at(-0x6c0), (v163) as u8), arg8(fr.at(-0x6b8), (v161) as u8), arg64(fr.at(-0x6b0), (v149) as u64));
            let t333_ = (v152 as u32); wr::<u32>(fr.at(-0x5e0), t333_);
            let t335_ = img(0x27d3450); wr::<u64>(fr.at(-0x618), t335_);
            let t337_ = fr.at(-0x378); wr::<u64>(fr.at(-0x610), t337_);
            let t339_ = fr.at(-0x268); wr::<u64>(fr.at(-0x608), t339_);
            let t341_ = rd::<u64>(fr.at(0x50)); wr::<u64>(fr.at(-0x600), t341_);
            let t343_ = rd::<u64>(fr.at(0x30)); wr::<u64>(fr.at(-0x5f8), t343_);
            let t345_ = fr.at(-0x4f8); wr::<u64>(fr.at(-0x5f0), t345_);
            let t347_ = img(0x3a444c0); wr::<u64>(fr.at(-0x5e8), t347_);
            v166 = v156;
            call!(0x13a1230, fr.at(-0x5b8), fr.at(-0x378), 0i32, fr.at(-0x690), arg64(fr.at(-0x6e8), (fr.at(-0x518)) as u64), arg32(fr.at(-0x6e0), (v164) as u32), arg8(fr.at(-0x6d8), (v166) as u8), arg64(fr.at(-0x6d0), (rd::<u64>(fr.at(0x38))) as u64), arg64(fr.at(-0x6c8), (fr.at(-0x618)) as u64));
            v167 = ((rd::<u32>(fr.at(-0x264))) as u8);
            pc_ = if ((((v167 as i32) & 2i32) != 0i32) && (((v167 as i32) & 1i32) != 0i32)) { 302 } else { 303 };
        }
        302 => {
            call!(0x280220, rd::<u64>(fr.at(-0x260)), 0i32);
            pc_ = 304;
        }
        303 => {
            pc_ = 304;
        }
        304 => {
            v154 = v164.wrapping_add((1i32 as u32));
            v132 = rd::<u64>(fr.at(-0x698));
            pc_ = 294;
        }
        305 => {
            call!(0x1a28750, v149, 0i32, rd::<u32>(fr.at(-0x508)));
            pc_ = if (v149 != (0i32 as u64)) { 308 } else { 309 };
        }
        306 => {
            pc_ = 307;
        }
        307 => {
            v132 = rd::<u64>(fr.at(-0x698));
            pc_ = if (rd::<u64>(fr.at(-0x678)) <= (0i32 as u64)) { 311 } else { 312 };
        }
        308 => {
            call!(0x136f150, rd::<u64>(v149.wrapping_add((4i32 as u64))));
            let t349_ = (0i32 as u32); wr::<u32>(v149, t349_);
            let t351_ = (0i32 as u64); wr::<u64>(v149.wrapping_add((4i32 as u64)), t351_);
            call!(0x1a21c20, v149, 0xci32);
            pc_ = 310;
        }
        309 => {
            pc_ = 310;
        }
        310 => {
            pc_ = 307;
        }
        311 => {
            v70 = v152;
            pc_ = 289;
        }
        312 => {
            pc_ = 313;
        }
        313 => {
            v70 = v152;
            pc_ = 287;
        }
        314 => {
            v50 = ((((v8 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 274;
        }
        315 => {
            pc_ = 316;
        }
        316 => {
            v130 = ((rd::<u32>(v168)) as u64);
            v26 = rd::<u64>(fr.at(0x10));
            pc_ = if (rd::<u32>(v168) == rd::<u32>(v8.wrapping_add(0x7c))) { 317 } else { 318 };
        }
        317 => {
            v51 = rd::<u64>(fr.at(0x38));
            v131 = v70;
            pc_ = 320;
        }
        318 => {
            pc_ = 319;
        }
        319 => {
            pc_ = 272;
        }
        320 => {
            pc_ = if ((rd::<u32>(v8.wrapping_add(0x20)) != (3i32 as u32)) && (((rd::<u8>(img(0x3763528))) as i32) != 0i32)) { 321 } else { 322 };
        }
        321 => {
            v170 = v8.wrapping_add(0x94);
            v171 = rd::<u32>(v26.wrapping_add(0x1ec));
            pc_ = if (((rd::<u8>(v170)) as i32) != 0i32) { 324 } else { 325 };
        }
        322 => {
            pc_ = 323;
        }
        323 => {
            pc_ = 387;
        }
        324 => {
            let t355_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x88), t355_);
            let t357_ = v171; wr::<u32>(v8.wrapping_add(0x8c), t357_);
            let t359_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x90), t359_);
            let t361_ = (0i32 as u8); wr::<u8>(v170, t361_);
            pc_ = 326;
        }
        325 => {
            pc_ = 326;
        }
        326 => {
            v172 = rd::<u32>(v8.wrapping_add(0x90));
            v173 = (v172 as u64);
            pc_ = if (v172 != rd::<u32>(v8.wrapping_add(0x8c))) { 327 } else { 328 };
        }
        327 => {
            pc_ = 330;
        }
        328 => {
            pc_ = 329;
        }
        329 => {
            pc_ = 323;
        }
        330 => {
            pc_ = if true { 331 } else { 332 };
        }
        331 => {
            v174 = (v173.wrapping_mul((0x184i32 as u64))).wrapping_add(rd::<u64>(v26.wrapping_add(0x1f0)));
            let t363_ = v174; wr::<u64>(fr.at(-0x648), t363_);
            v175 = ((rd::<u32>(v174.wrapping_add((8i32 as u64)))) as u64);
            v176 = rd::<u32>((rd::<u64>(v26.wrapping_add(0x130))).wrapping_add(v175.wrapping_mul((8i32 as u64))));
            v177 = call!(0x12fc460, v26, v175);
            pc_ = if (v176 != (3i32 as u32)) { 333 } else { 334 };
        }
        332 => {
            pc_ = 112;
        }
        333 => {
            let t365_ = v177; wr::<u64>(fr.at(-0x668), t365_);
            let t367_ = v176; wr::<u32>(fr.at(-0x660), t367_);
            let t369_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t369_);
            let t371_ = (0i32 as u64); wr::<u64>(fr.at(-0x658), t371_);
            v178 = call!(0x13a3990, fr.at(-0x690));
            v179 = rd::<u64>(fr.at(-0x658));
            let t373_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v178, t373_);
            let t375_ = v179; wr::<u64>(v178.wrapping_add((0x10i32 as u64)), t375_);
            pc_ = 335;
        }
        334 => {
            pc_ = if (rd::<u32>(v177.wrapping_add((0x10i32 as u64))) > (0i32 as u32)) { 336 } else { 337 };
        }
        335 => {
            v186 = rd::<u64>(rd::<u64>(fr.at(0x40)));
            pc_ = if (v186 != (0i32 as u64)) { 342 } else { 343 };
        }
        336 => {
            v180 = (0i32 as u32);
            pc_ = 339;
        }
        337 => {
            pc_ = 338;
        }
        338 => {
            pc_ = 335;
        }
        339 => {
            v181 = rd::<u64>(fr.at(0x10));
            v182 = v180;
            v180 = v182.wrapping_add((1i32 as u32));
            v183 = ((rd::<u32>((rd::<u64>(v177.wrapping_add((0x14i32 as u64)))).wrapping_add((((v182 as u64)).wrapping_add(((v182 as u64)).wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64))))) as u64);
            v184 = (rd::<u64>(v181.wrapping_add(0x130))).wrapping_add(v183.wrapping_mul((8i32 as u64)));
            v185 = call!(0x12fc460, v181, v183, v181);
            call!(0x13a3890, fr.at(-0x690), v185, rd::<u32>(v184), rd::<u64>(fr.at(0x10)), arg32(fr.at(-0x6e8), (v182.wrapping_add((1i32 as u32))) as u32));
            pc_ = 340;
        }
        340 => {
            pc_ = if (v182.wrapping_add((1i32 as u32)) < rd::<u32>(v177.wrapping_add((0x10i32 as u64)))) { 339 } else { 341 };
        }
        341 => {
            pc_ = 338;
        }
        342 => {
            let t377_ = v186; wr::<u64>(fr.at(-0x668), t377_);
            let t379_ = (7i32 as u32); wr::<u32>(fr.at(-0x660), t379_);
            let t381_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t381_);
            let t383_ = (0i32 as u64); wr::<u64>(fr.at(-0x658), t383_);
            v187 = call!(0x13a3990, fr.at(-0x690));
            v188 = rd::<u64>(fr.at(-0x658));
            let t385_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v187, t385_);
            let t387_ = v188; wr::<u64>(v187.wrapping_add((0x10i32 as u64)), t387_);
            pc_ = 344;
        }
        343 => {
            pc_ = 344;
        }
        344 => {
            pc_ = 345;
        }
        345 => {
            pc_ = if (rd::<u64>(fr.at(-0x678)) > (0i32 as u64)) { 346 } else { 347 };
        }
        346 => {
            v189 = (((((rd::<u64>(fr.at(-0x680))) as u32) & (7i32 as u32))) as u64);
            let t389_ = (0i32 as u32); wr::<u32>(fr.at(-0x6a4), t389_);
            v190 = (v189.wrapping_add(v189.wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64));
            v191 = (rd::<u64>((rd::<u64>(fr.at(-0x690))).wrapping_add((((rd::<u64>(fr.at(-0x680))).wrapping_shr(3) & (rd::<u64>(fr.at(-0x688))).wrapping_sub((1i32 as u64)))).wrapping_mul((8i32 as u64))))).wrapping_add(v190);
            v192 = rd::<u128>(v191);
            v193 = rd::<u64>(v191.wrapping_add((0x10i32 as u64)));
            let t391_ = (rd::<u64>(fr.at(-0x678))).wrapping_sub((1i32 as u64)); wr::<u64>(fr.at(-0x678), t391_);
            let t393_ = (rd::<u64>(fr.at(-0x680))).wrapping_add((1i32 as u64)); wr::<u64>(fr.at(-0x680), t393_);
            let t395_ = v192; wr::<u128>(fr.at(-0x550), t395_);
            let t397_ = v193; wr::<u64>(fr.at(-0x540), t397_);
            v194 = ((((((((v192.wrapping_shr(64)) as u32)) as i32)) as u64)).wrapping_mul((4i32 as u64))).wrapping_add(img(0x27d3350));
            v195 = rd::<u32>(v194);
            let t399_ = v194; wr::<u64>(fr.at(-0x5d8), t399_);
            pc_ = if (v195 > (0i32 as u32)) { 348 } else { 349 };
        }
        347 => {
            v8 = rd::<u64>(fr.at(-0x670));
            v216 = v8.wrapping_add(0x90);
            let t443_ = (rd::<u32>(v216)).wrapping_add((1i32 as u32)); wr::<u32>(v216, t443_);
            v217 = ((call!(0x2a64a0)) as u32);
            pc_ = if (v217.wrapping_sub(rd::<u32>(fr.at(-0x650))) >= rd::<u32>(fr.at(0x60))) { 381 } else { 382 };
        }
        348 => {
            let t401_ = (((v71 & (1i32 as u32))) as u8); wr::<u8>(fr.at(-0x6a7), t401_);
            pc_ = 351;
        }
        349 => {
            pc_ = 350;
        }
        350 => {
            pc_ = if (((rd::<u8>(fr.at(-0x544))) as i32) != 0i32) { 375 } else { 376 };
        }
        351 => {
            v196 = rd::<u64>(fr.at(-0x670));
            v197 = (((v131 & (0xf9ff887fu32 as u64))) as u32);
            let t403_ = (0i32 as u8); wr::<u8>(fr.at(0x48), t403_);
            pc_ = if ((rd::<u32>(v196.wrapping_add((0x50i32 as u64))) == (0i32 as u32)) || ((rd::<u32>(fr.at(-0x53c)) & (0x400i32 as u32)) != (0i32 as u32))) { 354 } else { 355 };
        }
        352 => {
            pc_ = if (v214 < rd::<u32>(rd::<u64>(fr.at(-0x5d8)))) { 351 } else { 353 };
        }
        353 => {
            pc_ = 350;
        }
        354 => {
            v131 = (((v197 | (0x4001000i32 as u32))) as u64);
            pc_ = 356;
        }
        355 => {
            let t405_ = (1i32 as u8); wr::<u8>(fr.at(0x48), t405_);
            v131 = (((v197 | (0x2001000i32 as u32))) as u64);
            pc_ = 356;
        }
        356 => {
            v198 = (0i32 as u32);
            pc_ = 357;
        }
        357 => {
            pc_ = if (((rd::<u8>(fr.at(0x68))) as i32) != 0i32) { 360 } else { 361 };
        }
        358 => {
            pc_ = if (v199.wrapping_add((1i32 as u32)) <= (1i32 as u32)) { 357 } else { 359 };
        }
        359 => {
            v214 = (rd::<u32>(fr.at(-0x6a4))).wrapping_add((1i32 as u32));
            let t437_ = v214; wr::<u32>(fr.at(-0x6a4), t437_);
            pc_ = 352;
        }
        360 => {
            v196 = rd::<u64>(fr.at(-0x2a0));
            let t407_ = (((v198 != (0i32 as u32))) as u8); wr::<u8>(v196.wrapping_add((0x50i32 as u64)), t407_);
            pc_ = 362;
        }
        361 => {
            pc_ = 362;
        }
        362 => {
            v199 = v198;
            v200 = (((v199 != (0i32 as u32))) as u8);
            v196 = ((v196 & 0xffffffffffffff00u64) | (v200 as u64));
            let t409_ = v200; wr::<u8>(fr.at(-0x6a8), t409_);
            v201 = (0i32 as u32);
            pc_ = 363;
        }
        363 => {
            v202 = v201;
            v203 = (0i32 as u32);
            pc_ = 366;
        }
        364 => {
            pc_ = if (v202.wrapping_add((1i32 as u32)) <= (1i32 as u32)) { 363 } else { 365 };
        }
        365 => {
            v198 = v199.wrapping_add((1i32 as u32));
            pc_ = 358;
        }
        366 => {
            let t411_ = (6i32 as u32); wr::<u32>(fr.at(-0x5b8), t411_);
            let t413_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t413_);
            v204 = v203;
            let t415_ = (v196 as u8); wr::<u8>(fr.at(-0x570), t415_);
            let t417_ = (((v204 != (0i32 as u32))) as u8); wr::<u8>(fr.at(-0x56e), t417_);
            let t419_ = (((v202 != (0i32 as u32))) as u8); wr::<u8>(fr.at(-0x56f), t419_);
            call!(0x280b70, fr.at(-0x268), 0x100i32, 0i32);
            v205 = rd::<u64>(rd::<u64>(fr.at(0x40)));
            pc_ = if (v205 == (0i32 as u64)) { 369 } else { 370 };
        }
        367 => {
            pc_ = if (v204.wrapping_add((1i32 as u32)) <= v202) { 366 } else { 368 };
        }
        368 => {
            v201 = v202.wrapping_add((1i32 as u32));
            pc_ = 364;
        }
        369 => {
            v206 = (0i32 as u8);
            pc_ = 371;
        }
        370 => {
            v206 = (((rd::<u64>(fr.at(-0x550)) == v205)) as u8);
            pc_ = 371;
        }
        371 => {
            v207 = rd::<u64>(fr.at(-0x648));
            v208 = rd::<u64>(fr.at(0x10));
            v209 = ((rd::<u32>(v207.wrapping_add(0x4))) as u64);
            v210 = (((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) != (0i32 as u32))) as u8);
            v211 = v206;
            v212 = rd::<u64>((((v209.wrapping_add(v209.wrapping_mul((4i32 as u64)))).wrapping_shl(5)).wrapping_add(rd::<u64>(v208.wrapping_add((0x54i32 as u64))))).wrapping_add((8i32 as u64)));
            call!(0x139f890, fr.at(-0x268), fr.at(-0x378), img(0x26f2c2c), rd::<u64>(fr.at(0x8)), arg64(fr.at(-0x6e8), (v212) as u64), arg64(fr.at(-0x6e0), (v208) as u64), arg32(fr.at(-0x6d8), (rd::<u32>(v207.wrapping_add(0x8))) as u32), arg32(fr.at(-0x6d0), (rd::<u32>(fr.at(-0x6a4))) as u32), arg8(fr.at(-0x6c8), (rd::<u8>(fr.at(-0x6a7))) as u8), arg8(fr.at(-0x6c0), (v210) as u8), arg8(fr.at(-0x6b8), (v211) as u8), arg64(fr.at(-0x6b0), (rd::<u64>(fr.at(-0x550))) as u64));
            let t421_ = (v131 as u32); wr::<u32>(fr.at(-0x5e0), t421_);
            let t423_ = img(0x27d3450); wr::<u64>(fr.at(-0x618), t423_);
            let t425_ = fr.at(-0x378); wr::<u64>(fr.at(-0x610), t425_);
            let t427_ = fr.at(-0x268); wr::<u64>(fr.at(-0x608), t427_);
            let t429_ = rd::<u64>(fr.at(0x50)); wr::<u64>(fr.at(-0x600), t429_);
            let t431_ = rd::<u64>(fr.at(0x30)); wr::<u64>(fr.at(-0x5f8), t431_);
            let t433_ = fr.at(-0x4f8); wr::<u64>(fr.at(-0x5f0), t433_);
            let t435_ = img(0x3a62650); wr::<u64>(fr.at(-0x5e8), t435_);
            call!(0x13a1230, fr.at(-0x5b8), fr.at(-0x378), 0xci32, fr.at(-0x690), arg64(fr.at(-0x6e8), (fr.at(-0x550)) as u64), arg32(fr.at(-0x6e0), (rd::<u32>(fr.at(-0x6a4))) as u32), arg8(fr.at(-0x6d8), (rd::<u8>(fr.at(0x48))) as u8), arg64(fr.at(-0x6d0), (rd::<u64>(fr.at(0x38))) as u64), arg64(fr.at(-0x6c8), (fr.at(-0x618)) as u64));
            v213 = ((rd::<u32>(fr.at(-0x264))) as u8);
            pc_ = if ((((v213 as i32) & 2i32) != 0i32) && (((v213 as i32) & 1i32) != 0i32)) { 372 } else { 373 };
        }
        372 => {
            call!(0x280220, rd::<u64>(fr.at(-0x260)), 0i32);
            pc_ = 374;
        }
        373 => {
            pc_ = 374;
        }
        374 => {
            v196 = ((rd::<u8>(fr.at(-0x6a8))) as u64);
            v203 = v204.wrapping_add((1i32 as u32));
            pc_ = 367;
        }
        375 => {
            v215 = rd::<u64>(fr.at(-0x550));
            call!(0x1a28750, v215, 0i32, rd::<u32>(fr.at(-0x540)));
            pc_ = if (v215 != (0i32 as u64)) { 378 } else { 379 };
        }
        376 => {
            pc_ = 377;
        }
        377 => {
            pc_ = 345;
        }
        378 => {
            call!(0x136f150, rd::<u64>(v215.wrapping_add(0x4)));
            let t439_ = (0i32 as u32); wr::<u32>(v215, t439_);
            let t441_ = (0i32 as u64); wr::<u64>(v215.wrapping_add(0x4), t441_);
            call!(0x1a21c20, v215, 0xci32);
            pc_ = 380;
        }
        379 => {
            pc_ = 380;
        }
        380 => {
            pc_ = 377;
        }
        381 => {
            v50 = ((((v8 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 332;
        }
        382 => {
            pc_ = 383;
        }
        383 => {
            v173 = ((rd::<u32>(v216)) as u64);
            v26 = rd::<u64>(fr.at(0x10));
            pc_ = if (rd::<u32>(v216) == rd::<u32>(v8.wrapping_add(0x8c))) { 384 } else { 385 };
        }
        384 => {
            v51 = rd::<u64>(fr.at(0x38));
            pc_ = 387;
        }
        385 => {
            pc_ = 386;
        }
        386 => {
            pc_ = 330;
        }
        387 => {
            v26 = rd::<u64>(fr.at(0x10));
            let t445_ = (1i32 as u8); wr::<u8>(v8.wrapping_add(0x74), t445_);
            let t447_ = (1i32 as u8); wr::<u8>(v8.wrapping_add(0x84), t447_);
            let t449_ = (1i32 as u8); wr::<u8>(v8.wrapping_add(0x94), t449_);
            v76 = rd::<u32>(v8.wrapping_add(0x50));
            v70 = v131;
            pc_ = 194;
        }
        388 => {
            v70 = ((((v70 as u32) & 0xffff7fffu32)) as u64);
            pc_ = 390;
        }
        389 => {
            v71 = (v71 | (2i32 as u32));
            v70 = ((((v70 as u32) | (0x8000i32 as u32))) as u64);
            pc_ = 390;
        }
        390 => {
            pc_ = 214;
        }
        391 => {
            let t451_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x58), t451_);
            let t453_ = v219; wr::<u32>(v8.wrapping_add(0x5c), t453_);
            let t455_ = (0i32 as u32); wr::<u32>(v8.wrapping_add(0x60), t455_);
            let t457_ = (0i32 as u8); wr::<u8>(v218, t457_);
            pc_ = 393;
        }
        392 => {
            pc_ = 393;
        }
        393 => {
            v220 = rd::<u32>(v8.wrapping_add(0x60));
            v221 = (v220 as u64);
            pc_ = if (v220 != rd::<u32>(v8.wrapping_add(0x5c))) { 394 } else { 395 };
        }
        394 => {
            pc_ = 397;
        }
        395 => {
            pc_ = 396;
        }
        396 => {
            pc_ = 505;
        }
        397 => {
            pc_ = if true { 398 } else { 399 };
        }
        398 => {
            v222 = (v221.wrapping_mul((0xei32 as u64))).wrapping_add(rd::<u64>((rd::<u64>(v26.wrapping_add(0x74))).wrapping_add((0x1ci32 as u64))));
            let t459_ = v222; wr::<u64>(fr.at(-0x5c0), t459_);
            v223 = call!(0x12fc460, v26, rd::<u16>(v222.wrapping_add((0xai32 as u64))));
            v224 = ((rd::<u16>(v222.wrapping_add((0xai32 as u64)))) as u64);
            v225 = rd::<u32>((rd::<u64>(v26.wrapping_add(0x130))).wrapping_add(v224.wrapping_mul((8i32 as u64))));
            pc_ = if (v225 != (3i32 as u32)) { 400 } else { 401 };
        }
        399 => {
            pc_ = 112;
        }
        400 => {
            let t461_ = v223; wr::<u64>(fr.at(-0x668), t461_);
            let t463_ = (0i32 as u64); wr::<u64>(fr.at(-0x658), t463_);
            let t465_ = v225; wr::<u32>(fr.at(-0x660), t465_);
            let t467_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t467_);
            v226 = call!(0x13a3990, fr.at(-0x690), v224);
            v227 = rd::<u64>(fr.at(-0x658));
            let t469_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v226, t469_);
            let t471_ = v227; wr::<u64>(v226.wrapping_add((0x10i32 as u64)), t471_);
            pc_ = 402;
        }
        401 => {
            pc_ = if (rd::<u32>(v223.wrapping_add(0x10)) > (0i32 as u32)) { 403 } else { 404 };
        }
        402 => {
            v235 = rd::<u64>(rd::<u64>(fr.at(0x40)));
            pc_ = if (v235 != (0i32 as u64)) { 409 } else { 410 };
        }
        403 => {
            v228 = (0i32 as u64);
            pc_ = 406;
        }
        404 => {
            pc_ = 405;
        }
        405 => {
            pc_ = 402;
        }
        406 => {
            v229 = rd::<u64>(fr.at(0x10));
            v230 = ((v228.wrapping_add((1i32 as u64))) as u32);
            v231 = v228.wrapping_add(v228.wrapping_mul((2i32 as u64)));
            v228 = (v230 as u64);
            v232 = ((rd::<u32>((rd::<u64>(v223.wrapping_add(0x14))).wrapping_add(v231.wrapping_mul((8i32 as u64))))) as u64);
            v233 = (rd::<u64>(v229.wrapping_add(0x130))).wrapping_add(v232.wrapping_mul((8i32 as u64)));
            v234 = call!(0x12fc460, v229, v232, v229);
            call!(0x13a3890, fr.at(-0x690), v234, rd::<u32>(v233), rd::<u64>(fr.at(0x10)), arg32(fr.at(-0x6e8), (v230) as u32));
            pc_ = 407;
        }
        407 => {
            pc_ = if (v230 < rd::<u32>(v223.wrapping_add(0x10))) { 406 } else { 408 };
        }
        408 => {
            v8 = rd::<u64>(fr.at(-0x670));
            pc_ = 405;
        }
        409 => {
            pc_ = if (v225 != (1i32 as u32)) { 412 } else { 413 };
        }
        410 => {
            pc_ = 411;
        }
        411 => {
            pc_ = if (rd::<u64>(fr.at(-0x678)) > (0i32 as u64)) { 427 } else { 428 };
        }
        412 => {
            pc_ = if ((v225 > (0xdi32 as u32)) || !(((((0x29e4i32 as u32)).wrapping_shr((v225 & (0x1fi32 as u32))) & (1i32 as u32)) != 0))) { 415 } else { 416 };
        }
        413 => {
            pc_ = if (rd::<u32>(v223.wrapping_add(0x14)) == (0i32 as u32)) { 421 } else { 422 };
        }
        414 => {
            pc_ = 411;
        }
        415 => {
            pc_ = if (((((rd::<u8>(fr.at(-0x5d0))) as i32) == 0i32) && (((rd::<u8>(fr.at(-0x5cc))) as i32) == 0i32)) && (((rd::<u32>(v8.wrapping_add(0x20))).wrapping_sub((1i32 as u32)) & 0xfffffffdu32) != (0i32 as u32))) { 418 } else { 419 };
        }
        416 => {
            pc_ = 417;
        }
        417 => {
            pc_ = 414;
        }
        418 => {
            let t473_ = v235; wr::<u64>(fr.at(-0x668), t473_);
            let t475_ = (7i32 as u32); wr::<u32>(fr.at(-0x660), t475_);
            let t477_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t477_);
            let t479_ = (0i32 as u32); wr::<u32>(fr.at(-0x658), t479_);
            let t481_ = (0x10000i32 as u32); wr::<u32>(fr.at(-0x654), t481_);
            v236 = call!(0x13a3990, fr.at(-0x690));
            v237 = rd::<u64>(fr.at(-0x658));
            let t483_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v236, t483_);
            let t485_ = v237; wr::<u64>(v236.wrapping_add((0x10i32 as u64)), t485_);
            pc_ = 420;
        }
        419 => {
            pc_ = 420;
        }
        420 => {
            pc_ = 417;
        }
        421 => {
            pc_ = if (((((rd::<u8>(fr.at(-0x5d0))) as i32) == 0i32) && (((rd::<u8>(fr.at(-0x5cc))) as i32) == 0i32)) && (((rd::<u32>(v8.wrapping_add(0x20))).wrapping_sub((1i32 as u32)) & 0xfffffffdu32) != (0i32 as u32))) { 424 } else { 425 };
        }
        422 => {
            pc_ = 423;
        }
        423 => {
            pc_ = 414;
        }
        424 => {
            let t487_ = v235; wr::<u64>(fr.at(-0x668), t487_);
            let t489_ = (7i32 as u32); wr::<u32>(fr.at(-0x660), t489_);
            let t491_ = (0i32 as u8); wr::<u8>(fr.at(-0x65c), t491_);
            let t493_ = (0i32 as u32); wr::<u32>(fr.at(-0x658), t493_);
            let t495_ = (0x10000i32 as u32); wr::<u32>(fr.at(-0x654), t495_);
            v236 = call!(0x13a3990, fr.at(-0x690));
            v237 = rd::<u64>(fr.at(-0x658));
            let t497_ = rd::<u128>(fr.at(-0x668)); wr::<u128>(v236, t497_);
            let t499_ = v237; wr::<u64>(v236.wrapping_add((0x10i32 as u64)), t499_);
            pc_ = 426;
        }
        425 => {
            pc_ = 426;
        }
        426 => {
            pc_ = 423;
        }
        427 => {
            pc_ = 430;
        }
        428 => {
            pc_ = 429;
        }
        429 => {
            v299 = v8.wrapping_add(0x60);
            let t643_ = (rd::<u32>(v299)).wrapping_add((1i32 as u32)); wr::<u32>(v299, t643_);
            v300 = ((call!(0x2a64a0)) as u32);
            pc_ = if (v300.wrapping_sub(rd::<u32>(fr.at(-0x650))) >= rd::<u32>(fr.at(0x60))) { 499 } else { 500 };
        }
        430 => {
            v238 = (((((rd::<u64>(fr.at(-0x680))) as u32) & (7i32 as u32))) as u64);
            let t501_ = (0i32 as u32); wr::<u32>(fr.at(-0x6a4), t501_);
            v239 = (v238.wrapping_add(v238.wrapping_mul((2i32 as u64)))).wrapping_mul((8i32 as u64));
            v240 = (rd::<u64>((rd::<u64>(fr.at(-0x690))).wrapping_add((((rd::<u64>(fr.at(-0x680))).wrapping_shr(3) & (rd::<u64>(fr.at(-0x688))).wrapping_sub((1i32 as u64)))).wrapping_mul((8i32 as u64))))).wrapping_add(v239);
            v241 = rd::<u128>(v240);
            v242 = rd::<u64>(v240.wrapping_add((0x10i32 as u64)));
            let t503_ = (rd::<u64>(fr.at(-0x678))).wrapping_sub((1i32 as u64)); wr::<u64>(fr.at(-0x678), t503_);
            let t505_ = (rd::<u64>(fr.at(-0x680))).wrapping_add((1i32 as u64)); wr::<u64>(fr.at(-0x680), t505_);
            let t507_ = v241; wr::<u128>(fr.at(-0x568), t507_);
            let t509_ = v242; wr::<u64>(fr.at(-0x558), t509_);
            v243 = ((((((((v241.wrapping_shr(64)) as u32)) as i32)) as u64)).wrapping_mul((4i32 as u64))).wrapping_add(img(0x27d3350));
            v244 = rd::<u32>(v243);
            let t511_ = v243; wr::<u64>(fr.at(-0x648), t511_);
            pc_ = if (v244 > (0i32 as u32)) { 433 } else { 434 };
        }
        431 => {
            pc_ = if (rd::<u64>(fr.at(-0x678)) > (0i32 as u64)) { 430 } else { 432 };
        }
        432 => {
            v8 = rd::<u64>(fr.at(-0x670));
            pc_ = 429;
        }
        433 => {
            v245 = ((rd::<u32>(fr.at(-0x64c))) as u8);
            v246 = (if (((((rd::<u32>(fr.at(-0x64c))) as u8)) as i32) != 0i32) { img(0x264d57c) } else { img(0x264d6c0) });
            let t513_ = v246; wr::<u64>(fr.at(-0x5d8), t513_);
            let t515_ = (((v71 & (1i32 as u32))) as u8); wr::<u8>(fr.at(-0x69f), t515_);
            v247 = (0i32 as u32);
            pc_ = 436;
        }
        434 => {
            pc_ = 435;
        }
        435 => {
            pc_ = if (((rd::<u8>(fr.at(-0x55c))) as i32) != 0i32) { 493 } else { 494 };
        }
        436 => {
            v248 = (((v70 & (0xffff887fu32 as u64))) as u32);
            v249 = v248;
            pc_ = if (((rd::<u8>(fr.at(-0x640))) as i32) == 0i32) { 439 } else { 440 };
        }
        437 => {
            pc_ = if (v297 < rd::<u32>(rd::<u64>(fr.at(-0x648)))) { 436 } else { 438 };
        }
        438 => {
            pc_ = 435;
        }
        439 => {
            pc_ = if ((v245 as i32) == 0i32) { 442 } else { 443 };
        }
        440 => {
            let t535_ = (0i32 as u32); wr::<u32>(fr.at(-0x5b8), t535_);
            let t537_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t537_);
            v249 = (v248 | (0x2000i32 as u32));
            pc_ = 441;
        }
        441 => {
            v251 = ((v8 & 0xffffffffffffff00u64) | (0i32 as u64));
            v252 = (v249 & 0xf9ffffffu32);
            let t539_ = (0i32 as u8); wr::<u8>(fr.at(0x48), t539_);
            pc_ = if ((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) == (0i32 as u32)) || ((rd::<u32>(fr.at(-0x554)) & (0x400i32 as u32)) != (0i32 as u32))) { 448 } else { 449 };
        }
        442 => {
            pc_ = if (((rd::<u8>(fr.at(-0x63c))) as i32) == 0i32) { 445 } else { 446 };
        }
        443 => {
            let t531_ = (1i32 as u32); wr::<u32>(fr.at(-0x5b8), t531_);
            let t533_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t533_);
            pc_ = 444;
        }
        444 => {
            pc_ = 441;
        }
        445 => {
            v249 = (v248 | (0x80i32 as u32));
            v250 = ((rd::<u16>((rd::<u64>(fr.at(-0x5c0))).wrapping_add((4i32 as u64)))) as u32);
            let t517_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t517_);
            let t519_ = rd::<u64>(fr.at(0x10)); wr::<u64>(fr.at(-0x5a8), t519_);
            v245 = ((rd::<u32>(fr.at(-0x64c))) as u8);
            let t521_ = (3i32 as u32); wr::<u32>(fr.at(-0x5b8), t521_);
            let t523_ = v71; wr::<u32>(fr.at(-0x5a0), t523_);
            let t525_ = v250; wr::<u32>(fr.at(-0x59c), t525_);
            pc_ = 447;
        }
        446 => {
            let t527_ = (2i32 as u32); wr::<u32>(fr.at(-0x5b8), t527_);
            let t529_ = fr.at(-0x378); wr::<u64>(fr.at(-0x5b0), t529_);
            pc_ = 447;
        }
        447 => {
            pc_ = 444;
        }
        448 => {
            v253 = (0x4000000i32 as u32);
            pc_ = 450;
        }
        449 => {
            v251 = ((v8 & 0xffffffffffffff00u64) | (1i32 as u64));
            let t541_ = (1i32 as u8); wr::<u8>(fr.at(0x48), t541_);
            v253 = (0x2000000i32 as u32);
            pc_ = 450;
        }
        450 => {
            v254 = (v252 | v253);
            pc_ = if ((v245 as i32) == 0i32) { 451 } else { 452 };
        }
        451 => {
            v70 = (((v254 & 0xefffffffu32)) as u64);
            v255 = (0i32 as u32);
            pc_ = 453;
        }
        452 => {
            v70 = (((v254 | (0x10000000i32 as u32))) as u64);
            v255 = (0x10i32 as u32);
            pc_ = 453;
        }
        453 => {
            call!(0x280b70, fr.at(-0x268), 0x100i32, 0i32);
            let t543_ = v246; wr::<u64>(fr.at(-0x388), t543_);
            v256 = 0xffffffffffffffffu64;
            pc_ = 454;
        }
        454 => {
            v256 = v256.wrapping_add((1i32 as u64));
            pc_ = 455;
        }
        455 => {
            pc_ = if (((rd::<u8>(v246.wrapping_add(v256))) as i32) != 0i32) { 454 } else { 456 };
        }
        456 => {
            let t545_ = v256; wr::<u64>(fr.at(-0x380), t545_);
            call!(0x280b20, fr.at(-0x158), 0x100i32, fr.at(-0x388), 0i32);
            v257 = rd::<u64>(rd::<u64>(fr.at(0x40)));
            pc_ = if (v257 == (0i32 as u64)) { 457 } else { 458 };
        }
        457 => {
            v258 = (0i32 as u8);
            pc_ = 459;
        }
        458 => {
            v258 = (((rd::<u64>(fr.at(-0x568)) == v257)) as u8);
            pc_ = 459;
        }
        459 => {
            v259 = v258;
            v260 = ((rd::<u16>((rd::<u64>(fr.at(-0x5c0))).wrapping_add((0xai32 as u64)))) as u32);
            v261 = (((rd::<u32>((rd::<u64>(fr.at(-0x670))).wrapping_add((0x50i32 as u64))) != (0i32 as u32))) as u8);
            v262 = v247;
            v263 = (if (((rd::<u32>(fr.at(-0x154))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x150)) } else { fr.at(-0x150) });
            call!(0x139f890, fr.at(-0x268), fr.at(-0x378), v263, rd::<u64>(fr.at(0x8)), arg64(fr.at(-0x6e8), (0i32) as u64), arg64(fr.at(-0x6e0), (rd::<u64>(fr.at(0x10))) as u64), arg32(fr.at(-0x6d8), (v260) as u32), arg32(fr.at(-0x6d0), (v262) as u32), arg8(fr.at(-0x6c8), (rd::<u8>(fr.at(-0x69f))) as u8), arg8(fr.at(-0x6c0), (v261) as u8), arg8(fr.at(-0x6b8), (v259) as u8), arg64(fr.at(-0x6b0), (rd::<u64>(fr.at(-0x568))) as u64));
            v264 = (v70 as u32);
            pc_ = if (((v264.wrapping_shr(7) & (1i32 as u32)) == (0i32 as u32)) || (((rd::<u8>(fr.at(0x58))) as i32) == 0i32)) { 460 } else { 461 };
        }
        460 => {
            let t547_ = v264; wr::<u32>(fr.at(-0x5e0), t547_);
            let t549_ = img(0x27d3450); wr::<u64>(fr.at(-0x618), t549_);
            let t551_ = fr.at(-0x378); wr::<u64>(fr.at(-0x610), t551_);
            let t553_ = fr.at(-0x268); wr::<u64>(fr.at(-0x608), t553_);
            let t555_ = rd::<u64>(fr.at(0x50)); wr::<u64>(fr.at(-0x600), t555_);
            let t557_ = rd::<u64>(fr.at(0x30)); wr::<u64>(fr.at(-0x5f8), t557_);
            let t559_ = fr.at(-0x4f8); wr::<u64>(fr.at(-0x5f0), t559_);
            let t561_ = img(0x3a3f970); wr::<u64>(fr.at(-0x5e8), t561_);
            v265 = (v251 as u8);
            call!(0x13a1230, fr.at(-0x5b8), fr.at(-0x378), v255, fr.at(-0x690), arg64(fr.at(-0x6e8), (fr.at(-0x568)) as u64), arg32(fr.at(-0x6e0), (v262) as u32), arg8(fr.at(-0x6d8), (v265) as u8), arg64(fr.at(-0x6d0), (rd::<u64>(fr.at(0x38))) as u64), arg64(fr.at(-0x6c8), (fr.at(-0x618)) as u64));
            v8 = v251;
            pc_ = 462;
        }
        461 => {
            v266 = rd::<u64>(fr.at(0x10));
            v267 = rd::<u32>(fr.at(-0x5a0));
            v268 = rd::<u32>(v266.wrapping_add(0xc));
            v8 = (v268 as u64);
            v269 = ((rd::<u16>((rd::<u64>(fr.at(-0x5c0))).wrapping_add((4i32 as u64)))) as u64);
            v270 = rd::<u32>(v266.wrapping_add(0x60));
            v271 = ((rd::<u64>((rd::<u64>(v266.wrapping_add(0x74))).wrapping_add((0x10i32 as u64)))).wrapping_add((0x21i32 as u64))).wrapping_add((v269.wrapping_add(v269.wrapping_mul((2i32 as u64)))).wrapping_shl(4));
            let t563_ = v271; wr::<u64>(fr.at(-0x538), t563_);
            v272 = rd::<u8>(v271);
            let t565_ = v272; wr::<u8>(fr.at(-0x6a7), t565_);
            v273 = (((((v272 as u64) & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            let t567_ = (0i32 as u8); wr::<u8>(fr.at(-0x6a8), t567_);
            pc_ = 463;
        }
        462 => {
            v295 = ((rd::<u32>(fr.at(-0x154))) as u8);
            pc_ = if ((((v295 as i32) & 2i32) != 0i32) && (((v295 as i32) & 1i32) != 0i32)) { 487 } else { 488 };
        }
        463 => {
            let t569_ = v273; wr::<u8>(v271, t569_);
            v274 = v266.wrapping_add(0x60);
            let t571_ = (rd::<u32>(v274) & 0xffe01fffu32); wr::<u32>(v274, t571_);
            let t573_ = (0i32 as u32); wr::<u32>(fr.at(-0x698), t573_);
            v275 = (0i32 as u64);
            pc_ = 466;
        }
        464 => {
            pc_ = if (((((((v294 as i32)).wrapping_add(1i32)) as u8)) as i32) <= 4i32) { 463 } else { 465 };
        }
        465 => {
            let t623_ = v267; wr::<u32>(fr.at(-0x5a0), t623_);
            v246 = rd::<u64>(fr.at(-0x5d8));
            let t625_ = rd::<u8>(fr.at(-0x6a7)); wr::<u8>(v271, t625_);
            let t627_ = v270; wr::<u32>(v266.wrapping_add(0x60), t627_);
            v247 = rd::<u32>(fr.at(-0x6a4));
            let t629_ = v268; wr::<u32>(v266.wrapping_add(0xc), t629_);
            pc_ = 462;
        }
        466 => {
            pc_ = if ((v275 as u32) != (0i32 as u32)) { 469 } else { 470 };
        }
        467 => {
            pc_ = if (v293 <= (4i32 as u32)) { 466 } else { 468 };
        }
        468 => {
            v294 = rd::<u8>(fr.at(-0x6a8));
            v271 = rd::<u64>(fr.at(-0x538));
            v273 = (((((v294 as u64) & 0xffffffffffffff00u64) | ((((((v294 as i32)).wrapping_add(1i32)) as u8)) as u64))) as u8);
            let t621_ = ((((v294 as i32)).wrapping_add(1i32)) as u8); wr::<u8>(fr.at(-0x6a8), t621_);
            pc_ = 464;
        }
        469 => {
            v276 = v266.wrapping_add(0x60);
            let t575_ = (rd::<u32>(v276) | ((0x2000i32 as u32)).wrapping_shl((((((((v275.wrapping_sub((1i32 as u64))) as u8)) as i32) & 0x1fi32)) as u32))); wr::<u32>(v276, t575_);
            pc_ = 471;
        }
        470 => {
            pc_ = 471;
        }
        471 => {
            let t577_ = (0i32 as u32); wr::<u32>(fr.at(-0x62c), t577_);
            v277 = (0i32 as u32);
            pc_ = 472;
        }
        472 => {
            v278 = v266.wrapping_add(0x60);
            v279 = rd::<u32>(v278);
            let t579_ = (0i32 as u32); wr::<u32>(fr.at(-0x630), t579_);
            let t581_ = (if (v277 == (0i32 as u32)) { (v279 & 0xbfffffffu32) } else { (v279 | (0x40000000i32 as u32)) }); wr::<u32>(v278, t581_);
            v280 = (0i32 as u32);
            pc_ = 475;
        }
        473 => {
            pc_ = if (v292 <= (1i32 as u32)) { 472 } else { 474 };
        }
        474 => {
            v293 = (rd::<u32>(fr.at(-0x698))).wrapping_add((1i32 as u32));
            v275 = (v293 as u64);
            let t619_ = v293; wr::<u32>(fr.at(-0x698), t619_);
            pc_ = 467;
        }
        475 => {
            pc_ = if (v280 == (0i32 as u32)) { 478 } else { 479 };
        }
        476 => {
            pc_ = if (v291 <= (1i32 as u32)) { 475 } else { 477 };
        }
        477 => {
            v292 = (rd::<u32>(fr.at(-0x62c))).wrapping_add((1i32 as u32));
            v277 = v292;
            let t617_ = v292; wr::<u32>(fr.at(-0x62c), t617_);
            pc_ = 473;
        }
        478 => {
            let t583_ = (rd::<u32>(fr.at(-0x5a0)) & 0xfffffffeu32); wr::<u32>(fr.at(-0x5a0), t583_);
            pc_ = 480;
        }
        479 => {
            let t585_ = (rd::<u32>(fr.at(-0x5a0)) | (1i32 as u32)); wr::<u32>(fr.at(-0x5a0), t585_);
            pc_ = 480;
        }
        480 => {
            let t587_ = (0i32 as u32); wr::<u32>(fr.at(-0x634), t587_);
            v281 = (0i32 as u32);
            pc_ = 481;
        }
        481 => {
            v282 = v266.wrapping_add(0xc);
            v283 = rd::<u32>(v282);
            let t589_ = (0i32 as u32); wr::<u32>(fr.at(-0x638), t589_);
            let t591_ = (if (v281 == (0i32 as u32)) { (v283 & 0xfffbffffu32) } else { (v283 | (0x40000i32 as u32)) }); wr::<u32>(v282, t591_);
            v284 = (0i32 as u32);
            pc_ = 484;
        }
        482 => {
            pc_ = if (v290 <= (1i32 as u32)) { 481 } else { 483 };
        }
        483 => {
            v291 = (rd::<u32>(fr.at(-0x630))).wrapping_add((1i32 as u32));
            v280 = v291;
            let t615_ = v291; wr::<u32>(fr.at(-0x630), t615_);
            pc_ = 476;
        }
        484 => {
            v285 = v266.wrapping_add(0x60);
            v286 = rd::<u32>(v285);
            let t593_ = v264; wr::<u32>(fr.at(-0x5e0), t593_);
            let t595_ = img(0x27d3450); wr::<u64>(fr.at(-0x618), t595_);
            let t597_ = fr.at(-0x378); wr::<u64>(fr.at(-0x610), t597_);
            let t599_ = fr.at(-0x268); wr::<u64>(fr.at(-0x608), t599_);
            let t601_ = rd::<u64>(fr.at(0x50)); wr::<u64>(fr.at(-0x600), t601_);
            let t603_ = rd::<u64>(fr.at(0x30)); wr::<u64>(fr.at(-0x5f8), t603_);
            let t605_ = fr.at(-0x4f8); wr::<u64>(fr.at(-0x5f0), t605_);
            let t607_ = img(0x3a3f970); wr::<u64>(fr.at(-0x5e8), t607_);
            v287 = rd::<u64>(fr.at(0x38));
            v288 = rd::<u8>(fr.at(0x48));
            let t609_ = (if (v284 == (0i32 as u32)) { (v286 & 0xfffffdffu32) } else { (v286 | (0x200i32 as u32)) }); wr::<u32>(v285, t609_);
            call!(0x13a1230, fr.at(-0x5b8), fr.at(-0x378), v255, fr.at(-0x690), arg64(fr.at(-0x6e8), (fr.at(-0x568)) as u64), arg32(fr.at(-0x6e0), (rd::<u32>(fr.at(-0x6a4))) as u32), arg8(fr.at(-0x6d8), (v288) as u8), arg64(fr.at(-0x6d0), (v287) as u64), arg64(fr.at(-0x6c8), (fr.at(-0x618)) as u64));
            v266 = rd::<u64>(fr.at(0x10));
            v289 = (rd::<u32>(fr.at(-0x638))).wrapping_add((1i32 as u32));
            v284 = v289;
            let t611_ = v289; wr::<u32>(fr.at(-0x638), t611_);
            pc_ = 485;
        }
        485 => {
            pc_ = if (v289 <= (1i32 as u32)) { 484 } else { 486 };
        }
        486 => {
            v290 = (rd::<u32>(fr.at(-0x634))).wrapping_add((1i32 as u32));
            v281 = v290;
            let t613_ = v290; wr::<u32>(fr.at(-0x634), t613_);
            pc_ = 482;
        }
        487 => {
            call!(0x280220, rd::<u64>(fr.at(-0x150)), 0i32);
            pc_ = 489;
        }
        488 => {
            pc_ = 489;
        }
        489 => {
            let t631_ = (0xai32 as u32); wr::<u32>(fr.at(-0x154), t631_);
            let t633_ = (4i32 as u32); wr::<u32>(fr.at(-0x158), t633_);
            let t635_ = (0xbadi32 as u64); wr::<u64>(fr.at(-0x150), t635_);
            v296 = ((rd::<u32>(fr.at(-0x264))) as u8);
            pc_ = if ((((v296 as i32) & 2i32) != 0i32) && (((v296 as i32) & 1i32) != 0i32)) { 490 } else { 491 };
        }
        490 => {
            call!(0x280220, rd::<u64>(fr.at(-0x260)), 0i32);
            pc_ = 492;
        }
        491 => {
            pc_ = 492;
        }
        492 => {
            v297 = v247.wrapping_add((1i32 as u32));
            v247 = v297;
            v245 = ((rd::<u32>(fr.at(-0x64c))) as u8);
            let t637_ = v297; wr::<u32>(fr.at(-0x6a4), t637_);
            pc_ = 437;
        }
        493 => {
            v8 = rd::<u64>(fr.at(-0x568));
            call!(0x1a28750, v8, 0i32, rd::<u32>(fr.at(-0x558)));
            pc_ = if (v8 != (0i32 as u64)) { 496 } else { 497 };
        }
        494 => {
            pc_ = 495;
        }
        495 => {
            pc_ = 431;
        }
        496 => {
            v298 = v8.wrapping_add(0x4);
            call!(0x136f150, rd::<u64>(v298));
            let t639_ = (0i32 as u32); wr::<u32>(v8, t639_);
            let t641_ = (0i32 as u64); wr::<u64>(v298, t641_);
            call!(0x1a21c20, v8, 0xci32);
            pc_ = 498;
        }
        497 => {
            pc_ = 498;
        }
        498 => {
            pc_ = 495;
        }
        499 => {
            v50 = ((((v8 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 399;
        }
        500 => {
            pc_ = 501;
        }
        501 => {
            v221 = ((rd::<u32>(v299)) as u64);
            v26 = rd::<u64>(fr.at(0x10));
            pc_ = if (rd::<u32>(v299) == rd::<u32>(v8.wrapping_add(0x5c))) { 502 } else { 503 };
        }
        502 => {
            v82 = ((rd::<u32>(fr.at(-0x628))) as u8);
            pc_ = 505;
        }
        503 => {
            pc_ = 504;
        }
        504 => {
            pc_ = 397;
        }
        505 => {
            let t645_ = (1i32 as u8); wr::<u8>(v8.wrapping_add(0x64), t645_);
            v84 = ((rd::<u32>(v8.wrapping_add(0xb0))) as u64);
            pc_ = 219;
        }
        _ => unreachable!(),
    } }
});

port!(0x12367b0, f_12367b0(rcx: u64, rdx: u32, r8: u16, r9: u16, stack_28: u64, stack_30: u64, stack_38: u64, stack_40: u64) -> u64 {
    let fr = Frame::exact(0xc8);
    let mut v27: u32 = 0;
    let mut v28: u32 = 0;
    let mut v29: u32 = 0;
    let mut v35: u32 = 0;
    let mut v53: u32 = 0;
    let mut v54: u32 = 0;
    let mut v7: u64 = 0;
    let mut v8: u64 = 0;
    let mut v14: u64 = 0;
    let mut v23: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u16 = 0;
    let mut v4: u64 = 0;
    let mut v9: u32 = 0;
    let mut v10: u32 = 0;
    let mut v11: u32 = 0;
    let mut v12: u32 = 0;
    let mut v13: u64 = 0;
    let mut v15: u32 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v20: u64 = 0;
    let mut v21: u8 = 0;
    let mut v22: u16 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u32 = 0;
    let mut v30: u64 = 0;
    let mut v31: u64 = 0;
    let mut v32: u64 = 0;
    let mut v33: u64 = 0;
    let mut v34: u32 = 0;
    let mut v36: u8 = 0;
    let mut v37: u8 = 0;
    let mut v38: u8 = 0;
    let mut v39: u8 = 0;
    let mut v40: u32 = 0;
    let mut v41: u8 = 0;
    let mut v42: u8 = 0;
    let mut v43: u64 = 0;
    let mut v44: u64 = 0;
    let mut v45: u64 = 0;
    let mut v46: u64 = 0;
    let mut v47: u16 = 0;
    let mut v48: u64 = 0;
    let mut v49: u64 = 0;
    let mut v50: u64 = 0;
    let mut v51: u32 = 0;
    let mut v52: u64 = 0;
    let mut v55: u64 = 0;
    let mut v56: u64 = 0;
    let mut v57: u64 = 0;
    let t1_ = r9; wr::<u16>(fr.at(0x20), t1_);
    let t3_ = rdx; wr::<u32>(fr.at(0x10), t3_);
    v1 = (rdx as u64);
    v2 = rd::<u64>(img(0x3803558));
    v3 = (if ((((r8 as i16)) as i32) >= 0i32) { r8 } else { (if (((((rd::<u16>(rcx.wrapping_add((0xaai32 as u64)))) as i16)) as i32) < 0i32) { rd::<u16>(img(0x2f7e890)) } else { rd::<u16>(rcx.wrapping_add((0xaai32 as u64))) }) });
    if (v2 == (0i32 as u64)) {
        v4 = call!(0x136f140, 0xa000i32);
        v5 = v4.wrapping_add(0x8);
        v6 = v4.wrapping_add(0x28);
        v7 = (0x400i32 as u64);
        'l1: loop {
            let t5_ = v6; wr::<u64>(v5, t5_);
            v6 = v6.wrapping_add(0x28);
            let t7_ = (0xffffi32 as u16); wr::<u16>(v5.wrapping_add(0x10), t7_);
            v5 = v5.wrapping_add(0x28);
            if (v7 == (1i32 as u64)) {
                break 'l1;
            }
            v7 = v7.wrapping_sub((1i32 as u64));
        }
        let t9_ = (0i32 as u64); wr::<u64>(v4.wrapping_add(0x9fe0), t9_);
        v8 = ((rd::<u32>(img(0x2f7e9e0))) as u64);
        v9 = rd::<u32>(img(0x2f7e9e8));
        let t11_ = v4; wr::<u64>(img(0x3803558), t11_);
        if ((rd::<u32>(img(0x2f7e9e0)) < v9) || (((v8.wrapping_add((1i32 as u64))) as u32) <= v9)) {
            v2 = v4;
        } else {
            v10 = ((rd::<u32>(img(0x2f7e9e0))).wrapping_sub(v9)).wrapping_add((1i32 as u32));
            v11 = rd::<u32>(img(0x2f7e9ec));
            v12 = (if ((v11 & (0x7fffffffi32 as u32)) >= v10) { (v11 & (0x7fffffffi32 as u32)) } else { v10 });
            v13 = ((v12.wrapping_add(v9)) as u64);
            if ((v11 as i32) < 0i32) {
                v14 = call!(0x280320, rd::<u64>(img(0x2f7e9f0)), v13.wrapping_shl(3), 1i32);
            } else {
                v14 = call!(0x24bce0, img(0x3014380), rd::<u64>(img(0x2f7e9f0)), v9.wrapping_mul((8i32 as u32)), ((v13.wrapping_mul((8i32 as u64))) as u32));
            }
            let t13_ = (rd::<u32>(img(0x2f7e9e8))).wrapping_add(v12); wr::<u32>(img(0x2f7e9e8), t13_);
            v2 = rd::<u64>(img(0x3803558));
            v8 = ((rd::<u32>(img(0x2f7e9e0))) as u64);
            let t15_ = v14; wr::<u64>(img(0x2f7e9f0), t15_);
        }
        v15 = ((v8.wrapping_add((1i32 as u64))) as u32);
        let t17_ = v15; wr::<u32>(img(0x2f7e9e0), t17_);
        let t19_ = v4; wr::<u64>(((rd::<u64>(img(0x2f7e9f0))).wrapping_add(((v15 as u64)).wrapping_mul((8i32 as u64)))).wrapping_sub((8i32 as u64)), t19_);
    }
    v16 = v2.wrapping_add(0x8);
    let t21_ = rd::<u64>(v16); wr::<u64>(img(0x3803558), t21_);
    let t23_ = (0i32 as u64); wr::<u64>(v2, t23_);
    let t25_ = (0i32 as u64); wr::<u64>(v16, t25_);
    v17 = v2.wrapping_add(0x20);
    let t27_ = (0i32 as u64); wr::<u64>(v17, t27_);
    v18 = rd::<u64>(rcx.wrapping_add(0x38));
    if (v18 != (0i32 as u64)) {
        let t29_ = v2; wr::<u64>(v18.wrapping_add(0x10), t29_);
    }
    v19 = v2.wrapping_add(0x10);
    let t31_ = (0i32 as u64); wr::<u64>(v19, t31_);
    let t33_ = rd::<u64>(rcx.wrapping_add(0x38)); wr::<u64>(v16, t33_);
    let t35_ = v2; wr::<u64>(rcx.wrapping_add(0x38), t35_);
    let t37_ = rcx; wr::<u64>(v17, t37_);
    v20 = v2.wrapping_add(0x18);
    let t39_ = (rdx as u16); wr::<u16>(v20, t39_);
    v21 = rd::<u8>(rcx.wrapping_add(0x188));
    if ((v21 as i32) != 0i32) {
        let t41_ = ((((v21 as i32)).wrapping_sub(1i32)) as u8); wr::<u8>(rcx.wrapping_add(0x188), t41_);
        v22 = rd::<u16>((rcx.wrapping_add((((((((v21 as i32)).wrapping_sub(1i32)) as u8)) as u64)).wrapping_mul((2i32 as u64)))).wrapping_add((0xc8i32 as u64)));
        v23 = (v22 as u64);
        let t43_ = v22; wr::<u16>(fr.at(0x8), t43_);
        let t45_ = (0i32 as u8); wr::<u8>((v23.wrapping_add(rcx)).wrapping_add((0x148i32 as u64)), t45_);
    } else {
        let t47_ = (0i32 as u16); wr::<u16>(fr.at(0x8), t47_);
        v23 = (0i32 as u64);
    }
    v24 = call!(0x11bc190, rd::<u64>(rcx.wrapping_add(0x98)), v1);
    let t49_ = v24; wr::<u64>(fr.at(-0x50), t49_);
    v25 = call!(0x11bc0e0, rd::<u64>(rcx.wrapping_add(0x98)), v1);
    v26 = rd::<u32>(fr.at(0x28));
    if ((((v26 as i8)) as i32) < 0i32) {
        let t51_ = (1i32 as u8); wr::<u8>(fr.at(0x18), t51_);
    } else {
        if ((((((rd::<u8>(v25.wrapping_add((0x20i32 as u64)))) as i32) ^ 0xffi32) & 1i32) == 0i32) || ((v26 & (1i32 as u32)) != (0i32 as u32))) {
            let t53_ = (0i32 as u8); wr::<u8>(fr.at(0x18), t53_);
        } else {
            let t55_ = (1i32 as u8); wr::<u8>(fr.at(0x18), t55_);
        }
    }
    if (rd::<u32>(v24.wrapping_add((0xci32 as u64))) > (0i32 as u32)) {
        v27 = rd::<u32>(fr.at(0x40));
        let t57_ = ((((((v26.wrapping_shr(6)) as u64) & 0xffffffffffffff00u64) | (((((v26.wrapping_shr(6) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x68), t57_);
        let t59_ = ((((((v26.wrapping_shr(4)) as u64) & 0xffffffffffffff00u64) | (((((v26.wrapping_shr(4) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x64), t59_);
        let t61_ = ((((((v26.wrapping_shr(3)) as u64) & 0xffffffffffffff00u64) | (((((v26.wrapping_shr(3) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x60), t61_);
        let t63_ = ((((((v26.wrapping_shr(2)) as u64) & 0xffffffffffffff00u64) | (((((v26.wrapping_shr(2) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x5c), t63_);
        let t65_ = ((((((v26.wrapping_shr(1)) as u64) & 0xffffffffffffff00u64) | (((((v26.wrapping_shr(1) & (1i32 as u32))) as u8)) as u64))) as u32); wr::<u32>(fr.at(-0x58), t65_);
        v28 = (0i32 as u32);
        'l2: loop {
            'l3: {
                v29 = v28;
                v30 = (rd::<u64>(v24.wrapping_add((0x10i32 as u64)))).wrapping_add(((v29 as u64)).wrapping_mul((4i32 as u64)));
                v31 = call!(0x11bc250, rd::<u64>(rcx.wrapping_add(0x98)), (v1 as u32));
                v32 = ((((v31.wrapping_add(((rd::<u16>(v30)) as u64))) as u16)) as u64);
                v33 = call!(0x11bc2a0, rd::<u64>(rcx.wrapping_add(0x98)), v32);
                v34 = v27;
                if (v34 != (0i32 as u32)) {
                    v35 = v34;
                } else {
                    v35 = ((rd::<u16>(v33.wrapping_add((0xei32 as u64)))) as u32);
                }
                v36 = (((((rd::<u16>(v33.wrapping_add((0xci32 as u64)))) as i32) != 0i32)) as u8);
                v37 = ((rd::<u32>(fr.at(-0x68))) as u8);
                v38 = ((rd::<u32>(fr.at(-0x64))) as u8);
                v39 = ((rd::<u32>(fr.at(-0x60))) as u8);
                v40 = v35;
                v41 = ((rd::<u32>(fr.at(-0x5c))) as u8);
                v42 = ((rd::<u32>(fr.at(-0x58))) as u8);
                v43 = call!(0x12365f0, rcx, v32, v3, rd::<u8>(fr.at(0x18)), arg8(fr.at(-0xa8), (v36) as u8), arg8(fr.at(-0xa0), (v42) as u8), arg8(fr.at(-0x98), (v41) as u8), arg32(fr.at(-0x90), (v40) as u32), arg8(fr.at(-0x88), (v39) as u8), arg8(fr.at(-0x80), (v38) as u8), arg8(fr.at(-0x78), (v37) as u8), arg16(fr.at(-0x70), (rd::<u16>(fr.at(0x38))) as u16));
                if (v43 == (0i32 as u64)) {
                    v1 = ((rd::<u32>(fr.at(0x10))) as u64);
                } else {
                    if (((rd::<u8>(rcx.wrapping_add(0x190))) as i32) != 0i32) {
                        let t67_ = (((((rd::<u16>(v43.wrapping_add(0x6))) as i32) | 0x800i32)) as u16); wr::<u16>(v43.wrapping_add(0x6), t67_);
                        let t69_ = rd::<u32>((rd::<u64>(rcx.wrapping_add(0x40))).wrapping_add((0xd0ci32 as u64))); wr::<u32>(v43.wrapping_add(0x54), t69_);
                    }
                    v44 = rd::<u64>(rd::<u64>(fr.at(0x30)));
                    if (v44 != (0i32 as u64)) {
                        callp!(u64; rd::<u64>((rd::<u64>(v44)).wrapping_add((0x10i32 as u64))), v44);
                    }
                    v45 = rd::<u64>(v43.wrapping_add(0x48));
                    if (v45 != (0i32 as u64)) {
                        callp!(u64; rd::<u64>((rd::<u64>(v45)).wrapping_add((0x18i32 as u64))), v45);
                    }
                    let t71_ = rd::<u64>(rd::<u64>(fr.at(0x30))); wr::<u64>(v43.wrapping_add(0x48), t71_);
                    let t73_ = rd::<u16>(fr.at(0x20)); wr::<u16>(v43.wrapping_add(0xc), t73_);
                    let t75_ = v2; wr::<u64>(v43.wrapping_add(0xc8), t75_);
                    let t77_ = (0i32 as u64); wr::<u64>(v43.wrapping_add(0xd8), t77_);
                    let t79_ = rd::<u64>(v2); wr::<u64>(v43.wrapping_add(0xd0), t79_);
                    let t81_ = v43; wr::<u64>(v2, t81_);
                    v46 = rd::<u64>(v43.wrapping_add(0xd0));
                    if (v46 != (0i32 as u64)) {
                        let t83_ = v43; wr::<u64>(v46.wrapping_add(0xd8), t83_);
                    }
                    let t85_ = ((rd::<u32>(fr.at(0x10))) as u16); wr::<u16>(v43.wrapping_add(0x4), t85_);
                    v47 = (v23 as u16);
                    let t87_ = v47; wr::<u16>(v43.wrapping_add(0x8), t87_);
                    if ((v47 as i32) != 0i32) {
                        v48 = (((v47 as u64)).wrapping_add(rcx)).wrapping_add((0x148i32 as u64));
                        let t89_ = (((((rd::<u8>(v48)) as i32)).wrapping_add(1i32)) as u8); wr::<u8>(v48, t89_);
                    }
                    if (rd::<u32>(v33.wrapping_add((0x30i32 as u64))) == (0i32 as u32)) {
                        if ((v3 as i32) == 0i32) {
                            call!(0x1238b60, rcx, v43, 0x17i32);
                        }
                    } else {
                        let t91_ = (((((rd::<u32>(fr.at(0x28))).wrapping_shr(5) ^ (0xffi32 as u32)) & (1i32 as u32))) as u8); wr::<u8>(v43.wrapping_add(0xe), t91_);
                        v49 = (rd::<u64>(rcx.wrapping_add(0x40))).wrapping_add((0x828i32 as u64));
                        v50 = call!(0x12300f0, v49, rcx, v33.wrapping_add((0x30i32 as u64)), v43, arg64(fr.at(-0xa8), (0i32) as u64), arg32(fr.at(-0xa0), (0x80000001u32) as u32), arg32(fr.at(-0x98), (0x7fffffffi32) as u32));
                        if (v50 == (0i32 as u64)) {
                            if ((v3 as i32) == 0i32) {
                                call!(0x1238b60, rcx, v43, 0x17i32);
                            }
                        } else {
                            call!(0x122ffc0, v49, v50, rd::<u64>(fr.at(0x30)));
                            let t93_ = v50; wr::<u64>(v43.wrapping_add(0x40), t93_);
                            if ((v3 as i32) == 0i32) {
                                call!(0x1238b60, rcx, v43, 0x17i32);
                            } else {
                                let t95_ = (0i32 as u32); wr::<u32>(v43.wrapping_add(0x58), t95_);
                                let t97_ = (0i32 as u64); wr::<u64>(v43.wrapping_add(0x5c), t97_);
                                let t99_ = (0x17i32 as u32); wr::<u32>(v43.wrapping_add(0x64), t99_);
                                let t103_ = { let t101_ = (0i32 as u64); let t102_ = v43.wrapping_add(0xb4); wr::<u64>(t102_, t101_); t101_ }; wr::<u64>(v43.wrapping_add(0xac), t103_);
                                let t105_ = (0i32 as u64); wr::<u64>(v43.wrapping_add(0xbc), t105_);
                                v51 = ((call!(0x122dce0, v49, v50, v43.wrapping_add(0x58), v3, arg8(fr.at(-0xa8), (1i32) as u8), arg8(fr.at(-0xa0), (1i32) as u8), arg8(fr.at(-0x98), (0i32) as u8), arg32(fr.at(-0x90), (0xffffffffu32) as u32))) as u32);
                                let t107_ = v51; wr::<u32>(v43.wrapping_add(0xc4), t107_);
                                call!(0x1230050, v49, rd::<u64>(v43.wrapping_add(0x40)), v51, v43.wrapping_add(0x48));
                                if ((v3 as i32) == 0i32) {
                                    call!(0x1238b60, rcx, v43, 0x17i32);
                                }
                            }
                        }
                    }
                    v1 = ((rd::<u32>(fr.at(0x10))) as u64);
                    call!(0x11bc360, rd::<u64>(rcx.wrapping_add(0x98)), v1);
                    v27 = rd::<u32>(fr.at(0x40));
                }
                v24 = rd::<u64>(fr.at(-0x50));
                v28 = v29.wrapping_add((1i32 as u32));
                v23 = ((rd::<u16>(fr.at(0x8))) as u64);
            }
            if !((v29.wrapping_add((1i32 as u32)) < rd::<u32>(v24.wrapping_add((0xci32 as u64))))) { break 'l2; }
        }
    }
    let t109_ = (rd::<u32>(rcx.wrapping_add((0x24i32 as u64)))).wrapping_add((1i32 as u32)); wr::<u32>(rcx.wrapping_add((0x24i32 as u64)), t109_);
    v52 = rd::<u64>(rcx.wrapping_add(0x10));
    let t111_ = rd::<u32>((rd::<u64>(v52.wrapping_add((0x40i32 as u64)))).wrapping_add((0xd14i32 as u64))); wr::<u32>(v52.wrapping_add((0x8ci32 as u64)), t111_);
    if (rd::<u32>(v52.wrapping_add((0x88i32 as u64))) > (0i32 as u32)) {
        v53 = (0i32 as u32);
        'l4: loop {
            'l5: {
                v54 = v53;
                v55 = ((v54.wrapping_add(v54)) as u64);
                callp!(u64; rd::<u64>((v52.wrapping_add(v55.wrapping_mul((8i32 as u64)))).wrapping_add((0x48i32 as u64))), rd::<u64>(v52.wrapping_add(((((v54 as u64)).wrapping_add((5i32 as u64))).wrapping_add(((v54 as u64)).wrapping_add((5i32 as u64)))).wrapping_mul((8i32 as u64)))), v55);
                v53 = v54.wrapping_add((1i32 as u32));
            }
            if !((v54.wrapping_add((1i32 as u32)) < rd::<u32>(v52.wrapping_add((0x88i32 as u64))))) { break 'l4; }
        }
    }
    if (rd::<u64>(v2) != (0i32 as u64)) {
        return v2;
    }
    v56 = rd::<u64>(v19);
    if (v56 != (0i32 as u64)) {
        let t113_ = rd::<u64>(v16); wr::<u64>(v56.wrapping_add(0x8), t113_);
    } else {
        let t115_ = rd::<u64>(v16); wr::<u64>((rd::<u64>(v17)).wrapping_add((0x38i32 as u64)), t115_);
    }
    v57 = rd::<u64>(v16);
    if (v57 != (0i32 as u64)) {
        let t117_ = rd::<u64>(v19); wr::<u64>(v57.wrapping_add(0x10), t117_);
    }
    let t119_ = (0i32 as u64); wr::<u64>(v17, t119_);
    let t121_ = (0xffffi32 as u16); wr::<u16>(v20, t121_);
    let t123_ = rd::<u64>(img(0x3803558)); wr::<u64>(v16, t123_);
    let t125_ = v2; wr::<u64>(img(0x3803558), t125_);
    return (0i32 as u64);
});

port!(0x18cc890, f_18cc890(rcx: u64, rdx: u64, r8: u64, r9: u64, stack_28: u64) -> u64 {
    let fr = Frame::exact(0xd08);
    let mut local_res18_8: u8 = 0;
    let mut local_res18_32: u32 = 0;
    let mut local_res18_64: u64 = 0;
    let mut v5: u8 = 0;
    let mut v47: u8 = 0;
    let mut v133: u8 = 0;
    let mut v61: u32 = 0;
    let mut v89: u32 = 0;
    let mut v131: u32 = 0;
    let mut v132: u32 = 0;
    let mut v12: u64 = 0;
    let mut v14: u64 = 0;
    let mut v26: u64 = 0;
    let mut v33: u64 = 0;
    let mut v45: u64 = 0;
    let mut v46: u64 = 0;
    let mut v48: u64 = 0;
    let mut v49: u64 = 0;
    let mut v69: u64 = 0;
    let mut v71: u64 = 0;
    let mut v72: u64 = 0;
    let mut v73: u64 = 0;
    let mut v82: u64 = 0;
    let mut v83: u64 = 0;
    let mut v91: u64 = 0;
    let mut v92: u64 = 0;
    let mut v98: u64 = 0;
    let mut v112: u64 = 0;
    let mut v113: u64 = 0;
    let mut v145: u64 = 0;
    let mut v9: u128 = 0;
    let mut v85: u128 = 0;
    let mut v86: u128 = 0;
    let mut v87: u128 = 0;
    let mut v88: u128 = 0;
    let mut v90: u128 = 0;
    let mut v94: u128 = 0;
    let mut v95: u128 = 0;
    let mut v79: u64 = 0;
    let mut v84: u64 = 0;
    let mut v93: u64 = 0;
    let mut v99: u64 = 0;
    let mut v13: u64 = 0;
    let mut v44: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u32 = 0;
    let mut v3: u8 = 0;
    let mut v4: u8 = 0;
    let mut v6: u64 = 0;
    let mut v7: u8 = 0;
    let mut v8: u8 = 0;
    let mut v10: u64 = 0;
    let mut v11: u8 = 0;
    let mut v21: u64 = 0;
    let mut v22: u64 = 0;
    let mut v23: u32 = 0;
    let mut v24: u64 = 0;
    let mut v25: u8 = 0;
    let mut v27: u64 = 0;
    let mut v28: u64 = 0;
    let mut v29: u8 = 0;
    let mut v30: u128 = 0;
    let mut v31: u64 = 0;
    let mut v32: u64 = 0;
    let mut v34: u64 = 0;
    let mut v35: u32 = 0;
    let mut v36: u64 = 0;
    let mut v37: u64 = 0;
    let mut v38: u64 = 0;
    let mut v39: u32 = 0;
    let mut v15: u8 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u32 = 0;
    let mut v19: u64 = 0;
    let mut v20: u64 = 0;
    let mut v40: u64 = 0;
    let mut v41: u64 = 0;
    let mut v42: u128 = 0;
    let mut v43: u64 = 0;
    let mut v50: u64 = 0;
    let mut v51: u64 = 0;
    let mut v52: u64 = 0;
    let mut v53: u64 = 0;
    let mut v54: u64 = 0;
    let mut v55: u64 = 0;
    let mut v56: u64 = 0;
    let mut v57: u64 = 0;
    let mut v58: u64 = 0;
    let mut v59: u64 = 0;
    let mut v60: u32 = 0;
    let mut v62: u32 = 0;
    let mut v63: u32 = 0;
    let mut v64: u64 = 0;
    let mut v65: u128 = 0;
    let mut v66: u128 = 0;
    let mut v67: u64 = 0;
    let mut v68: u128 = 0;
    let mut v70: u64 = 0;
    let mut v74: u64 = 0;
    let mut v75: u64 = 0;
    let mut v76: u64 = 0;
    let mut v77: u64 = 0;
    let mut v78: u32 = 0;
    let mut v80: u64 = 0;
    let mut v81: u32 = 0;
    let mut v96: u64 = 0;
    let mut v97: u64 = 0;
    let mut v100: u64 = 0;
    let mut v101: u128 = 0;
    let mut v102: u128 = 0;
    let mut v103: u128 = 0;
    let mut v104: u128 = 0;
    let mut v105: u64 = 0;
    let mut v106: u128 = 0;
    let mut v107: u64 = 0;
    let mut v108: u64 = 0;
    let mut v109: u64 = 0;
    let mut v110: u32 = 0;
    let mut v111: u8 = 0;
    let mut v114: u64 = 0;
    let mut v115: u64 = 0;
    let mut v116: u128 = 0;
    let mut v117: u128 = 0;
    let mut v118: u128 = 0;
    let mut v119: u128 = 0;
    let mut v120: u64 = 0;
    let mut v121: u128 = 0;
    let mut v122: u64 = 0;
    let mut v123: u64 = 0;
    let mut v124: u64 = 0;
    let mut v125: u32 = 0;
    let mut v126: u32 = 0;
    let mut v127: u64 = 0;
    let mut v128: u64 = 0;
    let mut v129: u64 = 0;
    let mut v130: u32 = 0;
    let mut v134: u64 = 0;
    let mut v135: u32 = 0;
    let mut v136: u64 = 0;
    let mut v137: u64 = 0;
    let mut v138: u64 = 0;
    let mut v139: u128 = 0;
    let mut v140: u64 = 0;
    let mut v141: u32 = 0;
    let mut v142: u64 = 0;
    let mut v143: u64 = 0;
    let mut v144: u64 = 0;
    let mut v146: u32 = 0;
    let mut v147: u64 = 0;
    let mut v148: u64 = 0;
    let mut v149: u64 = 0;
    let mut v150: u64 = 0;
    let mut v151: u64 = 0;
    let mut v152: u64 = 0;
    let mut v153: u32 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            v1 = rd::<u64>(r8.wrapping_add(0x38));
            v2 = rd::<u32>(r8.wrapping_add(0x48));
            let t1_ = (0i32 as u32); wr::<u32>(fr.at(-0xc58), t1_);
            v3 = ((((v2 & (0x2020i32 as u32)) != (0i32 as u32))) as u8);
            v4 = ((((r9 & 0xffffffffffffff00u64) | (v3 as u64))) as u8);
            let t3_ = (0i32 as u64); wr::<u64>(fr.at(-0xc50), t3_);
            let t5_ = v3; wr::<u8>(fr.at(-0xcc8), t5_);
            let t7_ = (0i32 as u64); wr::<u64>(fr.at(-0xc48), t7_);
            let t9_ = (0i32 as u32); wr::<u32>(fr.at(-0xc40), t9_);
            let t11_ = (0i32 as u8); wr::<u8>(fr.at(-0xc3c), t11_);
            let t13_ = v1; wr::<u64>(fr.at(-0xc78), t13_);
            pc_ = if ((v1 != (0i32 as u64)) || ((((rd::<u8>(r8)) as i32) & 2i32) == 0i32)) { 1 } else { 2 };
        }
        1 => {
            v5 = ((((r8 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            pc_ = 3;
        }
        2 => {
            v5 = ((((r8 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
            pc_ = 3;
        }
        3 => {
            v6 = rd::<u64>(r9);
            v7 = v5;
            local_res18_8 = v7;
            pc_ = if (v6 != 0xffffffffffffffffu64) { 4 } else { 5 };
        }
        4 => {
            v8 = ((rd::<u32>(r8)) as u8);
            pc_ = if (((v8 as i32) & 0xci32) == 8i32) { 7 } else { 8 };
        }
        5 => {
            pc_ = 6;
        }
        6 => {
            v10 = rd::<u64>(r8.wrapping_add(0x50));
            v11 = ((((0u64 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
            let t25_ = (0i32 as u64); wr::<u64>(fr.at(-0xc88), t25_);
            let t27_ = (0i32 as u8); wr::<u8>(fr.at(-0xc80), t27_);
            pc_ = if (v10 != (0i32 as u64)) { 13 } else { 14 };
        }
        7 => {
            let t15_ = v6; wr::<u64>(fr.at(-0xc48), t15_);
            v9 = rd::<u128>(fr.at(-0xc48));
            let t17_ = rd::<u128>(fr.at(-0xc58)); wr::<u128>(rdx, t17_);
            let t19_ = v9; wr::<u128>(rdx.wrapping_add(0x10), t19_);
            return rdx;
        }
        8 => {
            pc_ = 9;
        }
        9 => {
            pc_ = if ((((v8 as i32) & 4i32) == 0i32) && ((v7 as i32) == 0i32)) { 10 } else { 11 };
        }
        10 => {
            v9 = rd::<u128>(fr.at(-0xc48));
            let t21_ = rd::<u128>(fr.at(-0xc58)); wr::<u128>(rdx, t21_);
            let t23_ = v9; wr::<u128>(rdx.wrapping_add(0x10), t23_);
            return rdx;
        }
        11 => {
            pc_ = 12;
        }
        12 => {
            pc_ = 6;
        }
        13 => {
            v21 = call!(0x18ca770, rcx, fr.at(-0xbb0), v10, r8.wrapping_add(0x4), arg64(fr.at(-0xce8), (rd::<u64>(fr.at(0x28))) as u64), arg8(fr.at(-0xce0), (v3) as u8), arg64(fr.at(-0xcd8), (fr.at(-0xc88)) as u64));
            v13 = rd::<u64>(v21);
            let t29_ = (0i32 as u64); wr::<u64>(v21, t29_);
            v22 = rd::<u64>(fr.at(-0xbb0));
            pc_ = if (v22 != (0i32 as u64)) { 16 } else { 17 };
        }
        14 => {
            pc_ = 15;
        }
        15 => {
            v12 = rcx;
            v13 = (0i32 as u64);
            v14 = (0i32 as u64);
            pc_ = 25;
        }
        16 => {
            v23 = rd::<u32>(v22.wrapping_add(0x8));
            let t31_ = v23.wrapping_sub((1i32 as u32)); wr::<u32>(v22.wrapping_add(0x8), t31_);
            pc_ = if (v23 == (1i32 as u32)) { 19 } else { 20 };
        }
        17 => {
            pc_ = 18;
        }
        18 => {
            pc_ = if (v13 == (0i32 as u64)) { 22 } else { 23 };
        }
        19 => {
            callp!(u64; rd::<u64>((rd::<u64>(v22)).wrapping_add((8i32 as u64))), v22);
            pc_ = 21;
        }
        20 => {
            pc_ = 21;
        }
        21 => {
            pc_ = 18;
        }
        22 => {
            v11 = rd::<u8>(fr.at(-0xc80));
            v14 = rd::<u64>(fr.at(-0xc88));
            v12 = rcx;
            v4 = rd::<u8>(fr.at(-0xcc8));
            pc_ = 25;
        }
        23 => {
            pc_ = 24;
        }
        24 => {
            v24 = v13.wrapping_add(0x14);
            v25 = rd::<u8>(v24);
            pc_ = if ((v25 as i32) != ((rd::<u8>(r8.wrapping_add(0x4))) as i32)) { 26 } else { 27 };
        }
        25 => {
            pc_ = if (((rd::<u8>(v12.wrapping_add((0x80i32 as u64)))) as i32) != 0i32) { 68 } else { 69 };
        }
        26 => {
            let t33_ = (0x200i32 as u64); wr::<u64>((fr.at(-0x918)).wrapping_add(0x18), t33_);
            let t35_ = img(0x2854b30); wr::<u64>((fr.at(-0x918)).wrapping_add(0x8), t35_);
            let t37_ = (4i32 as u32); wr::<u32>((fr.at(-0x918)).wrapping_add(0x28), t37_);
            let t39_ = fr.at(-0x8e0); wr::<u64>((fr.at(-0x918)).wrapping_add(0x10), t39_);
            let t41_ = img(0x2854a48); wr::<u64>((fr.at(-0x918)).wrapping_add(0x30), t41_);
            let t45_ = { let t43_ = (0i32 as u64); let t44_ = (fr.at(-0x918)).wrapping_add(0x20); wr::<u64>(t44_, t43_); t43_ }; wr::<u64>(fr.at(-0x918), t45_);
            call!(0x18ba040, fr.at(-0x918), img(0x263ff08), 0i32);
            v26 = call!(0x1936140, fr.at(-0x918), r8.wrapping_add(0x4));
            call!(0x1936140, v26, v24);
            call!(0x18ba340, fr.at(-0x918));
            call!(0x18b8eb0, fr.at(-0x918));
            let t47_ = (2i32 as u32); wr::<u32>(rdx, t47_);
            let t51_ = { let t49_ = (0i32 as u64); let t50_ = rdx.wrapping_add(0x10); wr::<u64>(t50_, t49_); t49_ }; wr::<u64>(rdx.wrapping_add(0x8), t51_);
            let t53_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t53_);
            let t55_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t55_);
            pc_ = if (((rd::<u8>(fr.at(-0xc80))) as i32) != 0i32) { 29 } else { 30 };
        }
        27 => {
            pc_ = if (((call!(0x1a288f0, v13.wrapping_add(0x15), r8.wrapping_add((5i32 as u64)), v25)) as u32) == (0i32 as u32)) { 32 } else { 33 };
        }
        28 => {
            pc_ = 64;
        }
        29 => {
            v14 = rd::<u64>(fr.at(-0xc88));
            call!(0x19d4fe0, v14);
            pc_ = 31;
        }
        30 => {
            pc_ = 31;
        }
        31 => {
            pc_ = 28;
        }
        32 => {
            v27 = rd::<u64>(fr.at(0x28));
            v28 = v13.wrapping_add(0x2c);
            v29 = rd::<u8>(v28);
            pc_ = if ((v29 as i32) != ((rd::<u8>(v27)) as i32)) { 35 } else { 36 };
        }
        33 => {
            pc_ = 34;
        }
        34 => {
            let t85_ = (0x200i32 as u64); wr::<u64>((fr.at(-0x918)).wrapping_add(0x18), t85_);
            let t87_ = img(0x2854b30); wr::<u64>((fr.at(-0x918)).wrapping_add(0x8), t87_);
            let t89_ = (4i32 as u32); wr::<u32>((fr.at(-0x918)).wrapping_add(0x28), t89_);
            let t91_ = fr.at(-0x8e0); wr::<u64>((fr.at(-0x918)).wrapping_add(0x10), t91_);
            let t93_ = img(0x2854a48); wr::<u64>((fr.at(-0x918)).wrapping_add(0x30), t93_);
            let t97_ = { let t95_ = (0i32 as u64); let t96_ = (fr.at(-0x918)).wrapping_add(0x20); wr::<u64>(t96_, t95_); t95_ }; wr::<u64>(fr.at(-0x918), t97_);
            call!(0x18ba040, fr.at(-0x918), img(0x263ff08), 0i32);
            v26 = call!(0x1936140, fr.at(-0x918), r8.wrapping_add(0x4));
            call!(0x1936140, v26, v24);
            call!(0x18ba340, fr.at(-0x918));
            call!(0x18b8eb0, fr.at(-0x918));
            let t99_ = (2i32 as u32); wr::<u32>(rdx, t99_);
            let t103_ = { let t101_ = (0i32 as u64); let t102_ = rdx.wrapping_add(0x10); wr::<u64>(t102_, t101_); t101_ }; wr::<u64>(rdx.wrapping_add(0x8), t103_);
            let t105_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t105_);
            let t107_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t107_);
            pc_ = if (((rd::<u8>(fr.at(-0xc80))) as i32) != 0i32) { 61 } else { 62 };
        }
        35 => {
            pc_ = 38;
        }
        36 => {
            pc_ = if (((call!(0x1a288f0, v13.wrapping_add(0x2d), v27.wrapping_add(0x1), v29)) as u32) != (0i32 as u32)) { 57 } else { 58 };
        }
        37 => {
            pc_ = 60;
        }
        38 => {
            v30 = rd::<u128>(v27);
            let t57_ = (0i32 as u64); wr::<u64>(fr.at(-0xcb0), t57_);
            let t59_ = v30; wr::<u128>(v28, t59_);
            let t61_ = rd::<u64>(v27.wrapping_add(0x10)); wr::<u64>(v13.wrapping_add(0x3c), t61_);
            let t63_ = (0i32 as u64); wr::<u64>(v13.wrapping_add(0x50), t63_);
            let t65_ = (0i32 as u64); wr::<u64>(v13.wrapping_add(0x58), t65_);
            let t67_ = (0i32 as u64); wr::<u64>(v13.wrapping_add(0x98), t67_);
            let t69_ = (0i32 as u8); wr::<u8>(v13.wrapping_add(0xa0), t69_);
            let t71_ = (0i32 as u64); wr::<u64>(v13.wrapping_add(0xa8), t71_);
            v31 = call!(0x18d99e0, 0x108i32);
            v32 = rcx;
            pc_ = if (v31 == (0i32 as u64)) { 39 } else { 40 };
        }
        39 => {
            v33 = (0i32 as u64);
            pc_ = 41;
        }
        40 => {
            v33 = call!(0x18d97b0, v31, rd::<u64>(v32.wrapping_add(0x710)), 0i32);
            pc_ = 41;
        }
        41 => {
            v34 = rd::<u64>(fr.at(-0xcb0));
            let t73_ = v33; wr::<u64>(fr.at(-0xcb0), t73_);
            pc_ = if (v34 != (0i32 as u64)) { 42 } else { 43 };
        }
        42 => {
            call!(0x18d9a50, fr.at(-0xcb0), v34);
            v33 = rd::<u64>(fr.at(-0xcb0));
            pc_ = 44;
        }
        43 => {
            pc_ = 44;
        }
        44 => {
            v35 = rd::<u32>(v32.wrapping_add(0x958));
            pc_ = if (v35 != (0i32 as u32)) { 45 } else { 46 };
        }
        45 => {
            let t75_ = (v35 as u64); wr::<u64>(v33.wrapping_add((0x100i32 as u64)), t75_);
            v33 = rd::<u64>(fr.at(-0xcb0));
            pc_ = 47;
        }
        46 => {
            pc_ = 47;
        }
        47 => {
            pc_ = if (((rd::<u8>(v32.wrapping_add(0x81))) as i32) != 0i32) { 48 } else { 49 };
        }
        48 => {
            call!(0x18da2e0, v33);
            v33 = rd::<u64>(fr.at(-0xcb0));
            pc_ = 50;
        }
        49 => {
            pc_ = 50;
        }
        50 => {
            v36 = v13.wrapping_add(0xb0);
            v37 = rd::<u64>(v36);
            let t77_ = (0i32 as u64); wr::<u64>(fr.at(-0xcb0), t77_);
            let t79_ = v33; wr::<u64>(v36, t79_);
            pc_ = if (v37 != (0i32 as u64)) { 51 } else { 52 };
        }
        51 => {
            call!(0x18d9a50, v36, v37);
            pc_ = if (rd::<u64>(fr.at(-0xcb0)) != (0i32 as u64)) { 54 } else { 55 };
        }
        52 => {
            pc_ = 53;
        }
        53 => {
            v11 = rd::<u8>(fr.at(-0xc80));
            let t81_ = (0i32 as u64); wr::<u64>(v13.wrapping_add(0xd0), t81_);
            v14 = rd::<u64>(fr.at(-0xc88));
            let t83_ = 0xffffffffffffffffu64; wr::<u64>(v13.wrapping_add(0xc0), t83_);
            pc_ = 37;
        }
        54 => {
            call!(0x18d9a50, fr.at(-0xcb0), rd::<u64>(fr.at(-0xcb0)));
            pc_ = 56;
        }
        55 => {
            pc_ = 56;
        }
        56 => {
            pc_ = 53;
        }
        57 => {
            pc_ = 38;
        }
        58 => {
            pc_ = 59;
        }
        59 => {
            v11 = rd::<u8>(fr.at(-0xc80));
            v14 = rd::<u64>(fr.at(-0xc88));
            pc_ = 37;
        }
        60 => {
            v40 = v13.wrapping_add(0xb0);
            v41 = rd::<u64>(v40);
            let t117_ = v41; wr::<u64>(fr.at(-0xcc0), t117_);
            pc_ = if (v41 != (0i32 as u64)) { 86 } else { 87 };
        }
        61 => {
            v14 = rd::<u64>(fr.at(-0xc88));
            call!(0x19d4fe0, v14);
            pc_ = 63;
        }
        62 => {
            pc_ = 63;
        }
        63 => {
            pc_ = 28;
        }
        64 => {
            v38 = v13.wrapping_add(0x8);
            v39 = rd::<u32>(v38);
            let t109_ = v39.wrapping_sub((1i32 as u32)); wr::<u32>(v38, t109_);
            pc_ = if (v39.wrapping_sub((1i32 as u32)) == (0i32 as u32)) { 65 } else { 66 };
        }
        65 => {
            callp!(u64; rd::<u64>((rd::<u64>(v13)).wrapping_add((8i32 as u64))), v13);
            pc_ = 67;
        }
        66 => {
            pc_ = 67;
        }
        67 => {
            return rdx;
        }
        68 => {
            v15 = v4;
            v16 = call!(0x18ca030, v12, fr.at(-0xbc8), r8.wrapping_add(0x4), rd::<u64>(fr.at(0x28)), arg8(fr.at(-0xce8), (v15) as u8), arg64(fr.at(-0xce0), (fr.at(-0xc88)) as u64));
            v13 = rd::<u64>(v16);
            let t111_ = (0i32 as u64); wr::<u64>(v16, t111_);
            v17 = rd::<u64>(fr.at(-0xbc8));
            pc_ = if (v17 != (0i32 as u64)) { 71 } else { 72 };
        }
        69 => {
            pc_ = 70;
        }
        70 => {
            pc_ = if (v13 == (0i32 as u64)) { 77 } else { 78 };
        }
        71 => {
            v18 = rd::<u32>(v17.wrapping_add(0x8));
            let t113_ = v18.wrapping_sub((1i32 as u32)); wr::<u32>(v17.wrapping_add(0x8), t113_);
            pc_ = if (v18 == (1i32 as u32)) { 74 } else { 75 };
        }
        72 => {
            pc_ = 73;
        }
        73 => {
            v14 = rd::<u64>(fr.at(-0xc88));
            v11 = rd::<u8>(fr.at(-0xc80));
            pc_ = 70;
        }
        74 => {
            callp!(u64; rd::<u64>((rd::<u64>(v17)).wrapping_add((8i32 as u64))), v17);
            pc_ = 76;
        }
        75 => {
            pc_ = 76;
        }
        76 => {
            pc_ = 73;
        }
        77 => {
            v19 = call!(0x136f010, 0xd8i32);
            pc_ = if (v19 == (0i32 as u64)) { 80 } else { 81 };
        }
        78 => {
            pc_ = 79;
        }
        79 => {
            pc_ = 60;
        }
        80 => {
            v13 = (0i32 as u64);
            pc_ = 82;
        }
        81 => {
            v13 = call!(0x18c8100, v19);
            pc_ = if (v13 != (0i32 as u64)) { 83 } else { 84 };
        }
        82 => {
            call!(0x18c8aa0, v13, r8.wrapping_add(0x4), rd::<u64>(fr.at(0x28)), rcx);
            pc_ = 79;
        }
        83 => {
            v20 = v13.wrapping_add(0x8);
            let t115_ = (rd::<u32>(v20)).wrapping_add((1i32 as u32)); wr::<u32>(v20, t115_);
            v11 = rd::<u8>(fr.at(-0xc80));
            v14 = rd::<u64>(fr.at(-0xc88));
            pc_ = 85;
        }
        84 => {
            pc_ = 85;
        }
        85 => {
            pc_ = 82;
        }
        86 => {
            let t119_ = rd::<u64>(r8.wrapping_add(0x50)); wr::<u64>(v41.wrapping_add((0xf0i32 as u64)), t119_);
            pc_ = 88;
        }
        87 => {
            pc_ = 88;
        }
        88 => {
            pc_ = if (((((call!(0x18dad90, v41)) as u8)) as i32) == 0i32) { 89 } else { 90 };
        }
        89 => {
            call!(0x18db080, rd::<u64>(fr.at(-0xcc0)));
            pc_ = 91;
        }
        90 => {
            pc_ = 91;
        }
        91 => {
            v42 = rd::<u128>(r8.wrapping_add(0x20));
            let t121_ = v42; wr::<u128>(fr.at(-0xc98), t121_);
            v43 = ((v42.wrapping_shr(64)) as u64);
            let t123_ = v43; wr::<u64>(fr.at(-0xc90), t123_);
            pc_ = if (v43 != (0i32 as u64)) { 92 } else { 93 };
        }
        92 => {
            pc_ = 95;
        }
        93 => {
            v127 = rd::<u64>(r9);
            pc_ = if ((v127 != 0xffffffffffffffffu64) || ((((rd::<u8>(r8)) as i32) & 8i32) == 0i32)) { 290 } else { 291 };
        }
        94 => {
            pc_ = 296;
        }
        95 => {
            v44 = v13.wrapping_add(0x98);
            pc_ = if (rd::<u64>(v44) != (0i32 as u64)) { 96 } else { 97 };
        }
        96 => {
            pc_ = 99;
        }
        97 => {
            v126 = ((call!(0x18cfd40, rd::<u64>(rcx.wrapping_add((0x70i32 as u64))), rd::<u64>(fr.at(0x28)), v44)) as u32);
            pc_ = if (v126 == (0i32 as u32)) { 281 } else { 282 };
        }
        98 => {
            pc_ = 94;
        }
        99 => {
            v45 = rd::<u64>(r9);
            pc_ = if (v45 != 0xffffffffffffffffu64) { 100 } else { 101 };
        }
        100 => {
            v46 = call!(0x18c41b0, fr.at(-0xc98), fr.at(-0x9b8), v45);
            v47 = rd::<u8>(r8);
            let t125_ = rd::<u128>(v46); wr::<u128>(fr.at(-0xc98), t125_);
            pc_ = if (((v47 as i32) & 8i32) != 0i32) { 103 } else { 104 };
        }
        101 => {
            v45 = call!(0x18da8f0, rd::<u64>(fr.at(-0xcc0)));
            pc_ = if (v45 == 0xffffffffffffffffu64) { 106 } else { 107 };
        }
        102 => {
            pc_ = if (rd::<u64>(v44) != (0i32 as u64)) { 115 } else { 116 };
        }
        103 => {
            let t127_ = rd::<u64>(r9); wr::<u64>(fr.at(-0xc48), t127_);
            pc_ = 105;
        }
        104 => {
            pc_ = 105;
        }
        105 => {
            pc_ = 102;
        }
        106 => {
            v45 = rd::<u64>(r9);
            pc_ = 108;
        }
        107 => {
            let t129_ = v45; wr::<u64>(r9, t129_);
            pc_ = 108;
        }
        108 => {
            pc_ = if (v45 != 0xffffffffffffffffu64) { 109 } else { 110 };
        }
        109 => {
            v46 = call!(0x18c41b0, fr.at(-0xc98), fr.at(-0x9b8), v45);
            v47 = rd::<u8>(r8);
            let t131_ = rd::<u128>(v46); wr::<u128>(fr.at(-0xc98), t131_);
            pc_ = if (((v47 as i32) & 8i32) != 0i32) { 112 } else { 113 };
        }
        110 => {
            pc_ = 111;
        }
        111 => {
            pc_ = 102;
        }
        112 => {
            let t133_ = rd::<u64>(r9); wr::<u64>(fr.at(-0xc48), t133_);
            pc_ = 114;
        }
        113 => {
            pc_ = 114;
        }
        114 => {
            pc_ = 111;
        }
        115 => {
            pc_ = 118;
        }
        116 => {
            v115 = rd::<u64>(fr.at(0x28));
            v116 = rd::<u128>(r8.wrapping_add(0x10));
            let t379_ = rd::<u128>(r8); wr::<u128>(fr.at(-0xa78), t379_);
            v117 = rd::<u128>(r8.wrapping_add(0x20));
            let t381_ = (8i32 as u32); wr::<u32>(fr.at(-0xa78), t381_);
            let t383_ = v116; wr::<u128>(fr.at(-0xa68), t383_);
            v118 = rd::<u128>(r8.wrapping_add(0x30));
            let t385_ = v117; wr::<u128>(fr.at(-0xa58), t385_);
            v119 = rd::<u128>(r8.wrapping_add(0x40));
            let t387_ = v118; wr::<u128>(fr.at(-0xa48), t387_);
            v120 = rd::<u64>(r8.wrapping_add(0x50));
            let t389_ = v119; wr::<u128>(fr.at(-0xa38), t389_);
            v121 = rd::<u128>(v115);
            let t391_ = v120; wr::<u64>(fr.at(-0xa28), t391_);
            let t393_ = rd::<u32>(r8.wrapping_add(0x48)); wr::<u32>(fr.at(-0xcb8), t393_);
            v122 = rd::<u64>(v115.wrapping_add(0x10));
            let t395_ = v121; wr::<u128>(fr.at(-0xa74), t395_);
            let t397_ = v122; wr::<u64>(fr.at(-0xa64), t397_);
            v123 = rd::<u64>(rcx.wrapping_add((0x28i32 as u64)));
            v124 = callp!(u64; rd::<u64>((rd::<u64>(v123)).wrapping_add((0x18i32 as u64))), v123, fr.at(-0x998), fr.at(-0xa78));
            v95 = rd::<u128>(v124);
            v94 = rd::<u128>(v124.wrapping_add(0x10));
            v125 = (v95 as u32);
            let t401_ = { let t399_ = v95; let t400_ = fr.at(-0xbf8); wr::<u128>(t400_, t399_); t399_ }; wr::<u128>(fr.at(-0xc68), t401_);
            let t405_ = { let t403_ = v94; let t404_ = fr.at(-0xbe8); wr::<u128>(t404_, t403_); t403_ }; wr::<u128>(fr.at(-0xca8), t405_);
            pc_ = if (v125 == (0i32 as u32)) { 260 } else { 261 };
        }
        117 => {
            pc_ = 98;
        }
        118 => {
            v48 = rd::<u64>(fr.at(-0xc90));
            v49 = rd::<u64>(fr.at(-0xc98));
            v50 = rd::<u64>(fr.at(-0xc78));
            let t135_ = v49; wr::<u64>(fr.at(-0xbf8), t135_);
            pc_ = if (v48 < rd::<u64>(r9)) { 119 } else { 120 };
        }
        119 => {
            pc_ = 122;
        }
        120 => {
            pc_ = if (v49 != (0i32 as u64)) { 224 } else { 225 };
        }
        121 => {
            pc_ = 117;
        }
        122 => {
            let t137_ = (0i32 as u64); wr::<u64>(fr.at(-0xca8), t137_);
            pc_ = if (v50 != (0i32 as u64)) { 123 } else { 124 };
        }
        123 => {
            v51 = rd::<u64>(v13.wrapping_add(0xb8));
            pc_ = if (v51 != (0i32 as u64)) { 126 } else { 127 };
        }
        124 => {
            pc_ = 125;
        }
        125 => {
            pc_ = if (v48 != (0i32 as u64)) { 135 } else { 136 };
        }
        126 => {
            v52 = rd::<u64>(v13.wrapping_add(0xc0));
            pc_ = if (v49 >= v52) { 129 } else { 130 };
        }
        127 => {
            pc_ = 128;
        }
        128 => {
            pc_ = 125;
        }
        129 => {
            v53 = rd::<u64>(v13.wrapping_add(0xd0));
            pc_ = if (v49 < v53.wrapping_add(v52)) { 132 } else { 133 };
        }
        130 => {
            pc_ = 131;
        }
        131 => {
            pc_ = 128;
        }
        132 => {
            v54 = v49.wrapping_sub(v52);
            v55 = v53.wrapping_sub(v54);
            v56 = (if (v48 < v55) { v48 } else { v55 });
            let t139_ = v56; wr::<u64>(fr.at(-0xca8), t139_);
            call!(0x1a282e0, v50, v54.wrapping_add(v51), v56, v51);
            v57 = rd::<u64>(fr.at(-0xca8));
            v49 = (rd::<u64>(fr.at(-0xbf8))).wrapping_add(v57);
            v58 = rd::<u64>(fr.at(-0xc90));
            let t141_ = (rd::<u64>(fr.at(-0xc78))).wrapping_add(v57); wr::<u64>(fr.at(-0xc78), t141_);
            let t143_ = (rd::<u64>(fr.at(-0xc98))).wrapping_add(v57); wr::<u64>(fr.at(-0xc98), t143_);
            v48 = v58.wrapping_sub(v57);
            let t145_ = v49; wr::<u64>(fr.at(-0xbf8), t145_);
            let t147_ = v48; wr::<u64>(fr.at(-0xc90), t147_);
            let t149_ = v57; wr::<u64>(fr.at(-0xc50), t149_);
            pc_ = 134;
        }
        133 => {
            pc_ = 134;
        }
        134 => {
            pc_ = 131;
        }
        135 => {
            v59 = rd::<u64>(fr.at(-0xcc0));
            v60 = rd::<u32>(r8.wrapping_add(0x48));
            let t151_ = (0i32 as u64); wr::<u64>(fr.at(-0xc18), t151_);
            let t153_ = (0i32 as u32); wr::<u32>(fr.at(-0xcb8), t153_);
            pc_ = if ((v60 & (0x40080i32 as u32)) != (0i32 as u32)) { 138 } else { 139 };
        }
        136 => {
            v94 = rd::<u128>(fr.at(-0xc48));
            v95 = rd::<u128>(fr.at(-0xc58));
            let t321_ = v95; wr::<u128>(rdx, t321_);
            let t323_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t323_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 221 } else { 222 };
        }
        137 => {
            pc_ = 121;
        }
        138 => {
            v61 = (0i32 as u32);
            pc_ = 140;
        }
        139 => {
            v62 = (((if (rd::<u64>(v59.wrapping_add(0x48)) != (0i32 as u64)) { 2i32 } else { 0i32 })) as u32);
            v61 = v62;
            let t155_ = v62; wr::<u32>(fr.at(-0xcb8), t155_);
            pc_ = 140;
        }
        140 => {
            v63 = ((call!(0x18db100, v59, fr.at(-0xc18), v49, v61)) as u32);
            let t157_ = v63; wr::<u32>((fr.at(-0xc30)).wrapping_add(0x8), t157_);
            pc_ = if (v63 == (0i32 as u32)) { 141 } else { 142 };
        }
        141 => {
            let t159_ = (0i32 as u8); wr::<u8>(fr.at(0x20), t159_);
            call!(0x18c8560, v13, 0x1000i32);
            v64 = call!(0x18cb470, rcx, fr.at(-0x978), v13, rd::<u32>(r8.wrapping_add(0x48)), arg64(fr.at(-0xce8), (fr.at(0x20)) as u64), arg64(fr.at(-0xce0), (rd::<u64>(r9)) as u64), arg64(fr.at(-0xcd8), (rd::<u64>(r8.wrapping_add(0x40))) as u64));
            v65 = rd::<u128>(v64.wrapping_add(0x10));
            v66 = rd::<u128>(v64);
            let t161_ = v65; wr::<u128>(fr.at(-0xc68), t161_);
            let t163_ = v66; wr::<u128>(fr.at(-0xc58), t163_);
            let t165_ = (v66 as u32); wr::<u32>(fr.at(-0xc58), t165_);
            let t167_ = v65; wr::<u128>(fr.at(-0xc48), t167_);
            pc_ = if ((v66 as u32) == (0i32 as u32)) { 144 } else { 145 };
        }
        142 => {
            let t295_ = (0x200i32 as u64); wr::<u64>((fr.at(-0x6e0)).wrapping_add(0x18), t295_);
            let t297_ = img(0x2854bd0); wr::<u64>((fr.at(-0x6e0)).wrapping_add(0x8), t297_);
            let t299_ = (4i32 as u32); wr::<u32>((fr.at(-0x6e0)).wrapping_add(0x28), t299_);
            let t301_ = fr.at(-0x6a8); wr::<u64>((fr.at(-0x6e0)).wrapping_add(0x10), t301_);
            let t303_ = img(0x2854a48); wr::<u64>((fr.at(-0x6e0)).wrapping_add(0x30), t303_);
            let t307_ = { let t305_ = (0i32 as u64); let t306_ = (fr.at(-0x6e0)).wrapping_add(0x20); wr::<u64>(t306_, t305_); t305_ }; wr::<u64>(fr.at(-0x6e0), t307_);
            call!(0x18ba040, fr.at(-0x6e0), img(0x263ff08), 0i32);
            v96 = call!(0x1936140, fr.at(-0x6e0), v13.wrapping_add(0x2c));
            v97 = call!(0x18b8d80, v96, rd::<u64>(fr.at(-0xbf8)));
            v98 = ((rd::<u32>((fr.at(-0xc30)).wrapping_add(0x8))) as u64);
            call!(0x1936090, v97, v98);
            call!(0x18ba340, fr.at(-0x6e0));
            call!(0x18b8eb0, fr.at(-0x6e0));
            call!(0x18c85c0, v13);
            let t309_ = (v98 as u32); wr::<u32>(rdx, t309_);
            let t313_ = { let t311_ = (0i32 as u64); let t312_ = rdx.wrapping_add(0x10); wr::<u64>(t312_, t311_); t311_ }; wr::<u64>(rdx.wrapping_add(0x8), t313_);
            let t315_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t315_);
            let t317_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t317_);
            v99 = rd::<u64>(v40);
            pc_ = if (v99 != (0i32 as u64)) { 218 } else { 219 };
        }
        143 => {
            pc_ = 137;
        }
        144 => {
            pc_ = if (rd::<u64>(r9) == 0xffffffffffffffffu64) { 147 } else { 148 };
        }
        145 => {
            let t289_ = v66; wr::<u128>(rdx, t289_);
            let t291_ = v65; wr::<u128>(rdx.wrapping_add(0x10), t291_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 215 } else { 216 };
        }
        146 => {
            pc_ = 143;
        }
        147 => {
            v67 = call!(0x18da8f0, rd::<u64>(fr.at(-0xcc0)));
            pc_ = if (v67 != 0xffffffffffffffffu64) { 150 } else { 151 };
        }
        148 => {
            pc_ = 149;
        }
        149 => {
            pc_ = if ((((rd::<u8>(r8)) as i32) & 8i32) == 0i32) { 153 } else { 154 };
        }
        150 => {
            let t169_ = v67; wr::<u64>(r9, t169_);
            pc_ = 152;
        }
        151 => {
            pc_ = 152;
        }
        152 => {
            pc_ = 149;
        }
        153 => {
            pc_ = 156;
        }
        154 => {
            pc_ = if (rd::<u64>(r9) != 0xffffffffffffffffu64) { 209 } else { 210 };
        }
        155 => {
            pc_ = 146;
        }
        156 => {
            pc_ = if ((rd::<u32>(r8.wrapping_add(0x48)) & (0x800i32 as u32)) == (0i32 as u32)) { 157 } else { 158 };
        }
        157 => {
            pc_ = 160;
        }
        158 => {
            pc_ = if (((((call!(0x18dad00, rd::<u64>(fr.at(-0xcc0)), rd::<u64>(fr.at(-0xc98)), rd::<u64>(fr.at(-0xc90)))) as u8)) as i32) != 0i32) { 203 } else { 204 };
        }
        159 => {
            pc_ = 155;
        }
        160 => {
            v68 = rd::<u128>(call!(0x18c41b0, fr.at(-0xc98), fr.at(-0x9a8), rd::<u64>(r9)));
            let t171_ = v68; wr::<u128>(fr.at(-0xc98), t171_);
            v69 = ((v68.wrapping_shr(64)) as u64);
            let t173_ = v69; wr::<u64>(fr.at(-0xc90), t173_);
            pc_ = if (v69 != (0i32 as u64)) { 161 } else { 162 };
        }
        161 => {
            pc_ = if ((local_res18_8 as i32) == 0i32) { 164 } else { 165 };
        }
        162 => {
            let t253_ = rd::<u64>(fr.at(-0xca8)); wr::<u64>(fr.at(-0xc50), t253_);
            v94 = rd::<u128>(fr.at(-0xc68));
            v95 = rd::<u128>(fr.at(-0xc58));
            let t255_ = v95; wr::<u128>(rdx, t255_);
            let t257_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t257_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 200 } else { 201 };
        }
        163 => {
            pc_ = 159;
        }
        164 => {
            pc_ = if (((rd::<u8>(fr.at(0x20))) as i32) == 0i32) { 167 } else { 168 };
        }
        165 => {
            v80 = rd::<u64>(fr.at(-0xc98));
            let t189_ = { let t187_ = (0i32 as u64); let t188_ = fr.at(-0xbd8); wr::<u64>(t188_, t187_); t187_ }; wr::<u64>(fr.at(-0xc20), t189_);
            pc_ = if ((v80 != (0i32 as u64)) || (v69 != rd::<u64>(r9))) { 185 } else { 186 };
        }
        166 => {
            pc_ = 163;
        }
        167 => {
            pc_ = 170;
        }
        168 => {
            pc_ = 169;
        }
        169 => {
            v77 = ((((if ((rd::<u32>(r8.wrapping_add(0x48)) & (0x40080i32 as u32)) == (0i32 as u32)) { (2i32 as u32) } else { rd::<u32>(fr.at(-0xcb8)) }) | (0x10i32 as u32))) as u64);
            v78 = ((call!(0x18db100, rd::<u64>(fr.at(-0xcc0)), fr.at(-0xc18), rd::<u64>(fr.at(-0xbf8)), v77)) as u32);
            pc_ = if (v78 == (0i32 as u32)) { 179 } else { 180 };
        }
        170 => {
            v70 = call!(0x18da310, rd::<u64>(fr.at(-0xcc0)), v69);
            v71 = rd::<u64>(fr.at(-0xc18));
            v72 = rd::<u64>(fr.at(-0xc90));
            pc_ = if (v70 != 0xffffffffffffffffu64) { 171 } else { 172 };
        }
        171 => {
            v73 = (if (v70 < 0xffffffffffffffffu64) { v70 } else { 0xffffffffffffffffu64 });
            pc_ = 174;
        }
        172 => {
            pc_ = 173;
        }
        173 => {
            pc_ = if (rd::<u64>(fr.at(-0xc78)) != (0i32 as u64)) { 175 } else { 176 };
        }
        174 => {
            pc_ = if (rd::<u64>(fr.at(-0xc78)) != (0i32 as u64)) { 300 } else { 301 };
        }
        175 => {
            v74 = v72.wrapping_mul((0x69i32 as u64));
            v75 = (((((((0x47ae147ae147ae15i64 as u64)) as u128)).wrapping_mul((v74 as u128))).wrapping_shr(64)) as u64);
            v73 = ((((v74.wrapping_sub(v75)).wrapping_shr(1)).wrapping_add(v75)).wrapping_shr(6)).wrapping_add((0x400i32 as u64));
            pc_ = 174;
        }
        176 => {
            pc_ = 177;
        }
        177 => {
            v76 = (rd::<u64>(v44)).wrapping_sub(v71);
            v73 = (if (v76 < 0xffffffffffffffffu64) { v76 } else { 0xffffffffffffffffu64 });
            pc_ = 178;
        }
        178 => {
            v134 = rd::<u64>(v44);
            let t459_ = { let t457_ = (0i32 as u64); let t458_ = fr.at(-0xb68); wr::<u64>(t458_, t457_); t457_ }; wr::<u64>(fr.at(-0xb7b), t459_);
            v135 = rd::<u32>(r8.wrapping_add(0x48));
            v136 = (v135 as u64);
            let t461_ = (((if (v134 == (0i32 as u64)) { 0xci32 } else { 4i32 })) as u32); wr::<u32>(fr.at(-0xb88), t461_);
            v137 = rd::<u64>(fr.at(0x28));
            let t467_ = { let t465_ = { let t463_ = (0i32 as u64); let t464_ = fr.at(-0xb50); wr::<u64>(t464_, t463_); t463_ }; let t466_ = fr.at(-0xb58); wr::<u64>(t466_, t465_); t465_ }; wr::<u64>(fr.at(-0xb60), t467_);
            v138 = rd::<u64>(v137.wrapping_add(0x10));
            let t469_ = (0i32 as u64); wr::<u64>(fr.at(-0xb38), t469_);
            let t471_ = v138; wr::<u64>(fr.at(-0xb74), t471_);
            let t473_ = v135; wr::<u32>(fr.at(-0xb40), t473_);
            v139 = rd::<u128>(v137);
            let t475_ = rd::<u64>(r8.wrapping_add(0x40)); wr::<u64>(fr.at(-0xb48), t475_);
            let t477_ = v139; wr::<u128>(fr.at(-0xb84), t477_);
            pc_ = if ((v135 & (0x40080i32 as u32)) == (0i32 as u32)) { 324 } else { 325 };
        }
        179 => {
            v69 = rd::<u64>(fr.at(-0xc90));
            pc_ = 170;
        }
        180 => {
            pc_ = 181;
        }
        181 => {
            call!(0x18c85c0, v13);
            let t175_ = v78; wr::<u32>(rdx, t175_);
            let t179_ = { let t177_ = (0i32 as u64); let t178_ = rdx.wrapping_add(0x10); wr::<u64>(t178_, t177_); t177_ }; wr::<u64>(rdx.wrapping_add(0x8), t179_);
            let t181_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t181_);
            let t183_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t183_);
            v79 = rd::<u64>(v40);
            pc_ = if (v79 != (0i32 as u64)) { 182 } else { 183 };
        }
        182 => {
            let t185_ = (0i32 as u64); wr::<u64>(v79.wrapping_add(0xf0), t185_);
            pc_ = 184;
        }
        183 => {
            pc_ = 184;
        }
        184 => {
            pc_ = 166;
        }
        185 => {
            let t191_ = (0i32 as u64); wr::<u64>(fr.at(-0xbb8), t191_);
            let t193_ = (0i32 as u64); wr::<u64>(fr.at(-0xbc0), t193_);
            v81 = ((call!(0x18daab0, rd::<u64>(fr.at(-0xcc0)), v80, v69, fr.at(-0xbb8), fr.at(-0xbd8), fr.at(-0xc20), fr.at(-0xbc0), 0i32)) as u32);
            pc_ = if (v81 == (0i32 as u32)) { 188 } else { 189 };
        }
        186 => {
            v83 = rd::<u64>(v44);
            let t229_ = v83; wr::<u64>(fr.at(-0xc20), t229_);
            v82 = (0i32 as u64);
            v85 = rd::<u128>(r8);
            v84 = rd::<u64>(fr.at(0x28));
            v86 = rd::<u128>(r8.wrapping_add(0x10));
            let t231_ = v82; wr::<u64>(fr.at(-0xc68), t231_);
            let t233_ = v85; wr::<u128>(fr.at(-0xa18), t233_);
            v87 = rd::<u128>(r8.wrapping_add(0x40));
            let t235_ = v86; wr::<u128>(fr.at(-0xa08), t235_);
            v88 = rd::<u128>(r8.wrapping_add(0x30));
            let t237_ = v83; wr::<u64>(fr.at(-0xc60), t237_);
            v89 = rd::<u32>(r8.wrapping_add(0x48));
            let t239_ = v87; wr::<u128>(fr.at(-0x9d8), t239_);
            v90 = rd::<u128>(v84);
            let t241_ = v88; wr::<u128>(fr.at(-0x9e8), t241_);
            v91 = rd::<u64>(r8.wrapping_add(0x50));
            let t243_ = v90; wr::<u128>(fr.at(-0xa14), t243_);
            let t245_ = v91; wr::<u64>(fr.at(-0x9c8), t245_);
            v92 = rd::<u64>(v84.wrapping_add(0x10));
            let t247_ = rd::<u128>(fr.at(-0xc68)); wr::<u128>(fr.at(-0x9f8), t247_);
            let t249_ = v92; wr::<u64>(fr.at(-0xa04), t249_);
            call!(0x18cdc30, rcx, rdx, v13, fr.at(-0xa18), v89);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 197 } else { 198 };
        }
        187 => {
            pc_ = 166;
        }
        188 => {
            v82 = rd::<u64>(fr.at(-0xbd8));
            v83 = rd::<u64>(fr.at(-0xc20));
            v84 = rd::<u64>(fr.at(0x28));
            v85 = rd::<u128>(r8);
            v86 = rd::<u128>(r8.wrapping_add(0x10));
            let t195_ = v82; wr::<u64>(fr.at(-0xc68), t195_);
            let t197_ = v85; wr::<u128>(fr.at(-0xa18), t197_);
            v87 = rd::<u128>(r8.wrapping_add(0x40));
            let t199_ = v86; wr::<u128>(fr.at(-0xa08), t199_);
            v88 = rd::<u128>(r8.wrapping_add(0x30));
            let t201_ = v83; wr::<u64>(fr.at(-0xc60), t201_);
            v89 = rd::<u32>(r8.wrapping_add(0x48));
            let t203_ = v87; wr::<u128>(fr.at(-0x9d8), t203_);
            v90 = rd::<u128>(v84);
            let t205_ = v88; wr::<u128>(fr.at(-0x9e8), t205_);
            v91 = rd::<u64>(r8.wrapping_add(0x50));
            let t207_ = v90; wr::<u128>(fr.at(-0xa14), t207_);
            let t209_ = v91; wr::<u64>(fr.at(-0x9c8), t209_);
            v92 = rd::<u64>(v84.wrapping_add(0x10));
            let t211_ = rd::<u128>(fr.at(-0xc68)); wr::<u128>(fr.at(-0x9f8), t211_);
            let t213_ = v92; wr::<u64>(fr.at(-0xa04), t213_);
            call!(0x18cdc30, rcx, rdx, v13, fr.at(-0xa18), v89);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 191 } else { 192 };
        }
        189 => {
            call!(0x18c85c0, v13);
            let t217_ = v81; wr::<u32>(rdx, t217_);
            let t221_ = { let t219_ = (0i32 as u64); let t220_ = rdx.wrapping_add(0x10); wr::<u64>(t220_, t219_); t219_ }; wr::<u64>(rdx.wrapping_add(0x8), t221_);
            let t223_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t223_);
            let t225_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t225_);
            v79 = rd::<u64>(v40);
            pc_ = if (v79 != (0i32 as u64)) { 194 } else { 195 };
        }
        190 => {
            pc_ = 187;
        }
        191 => {
            let t215_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t215_);
            pc_ = 193;
        }
        192 => {
            pc_ = 193;
        }
        193 => {
            pc_ = 190;
        }
        194 => {
            let t227_ = (0i32 as u64); wr::<u64>(v79.wrapping_add(0xf0), t227_);
            pc_ = 196;
        }
        195 => {
            pc_ = 196;
        }
        196 => {
            pc_ = 190;
        }
        197 => {
            let t251_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t251_);
            pc_ = 199;
        }
        198 => {
            pc_ = 199;
        }
        199 => {
            pc_ = 187;
        }
        200 => {
            let t259_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t259_);
            pc_ = 202;
        }
        201 => {
            pc_ = 202;
        }
        202 => {
            pc_ = 163;
        }
        203 => {
            pc_ = 160;
        }
        204 => {
            pc_ = 205;
        }
        205 => {
            let t261_ = (0x15i32 as u32); wr::<u32>(rdx, t261_);
            let t265_ = { let t263_ = (0i32 as u64); let t264_ = rdx.wrapping_add(0x10); wr::<u64>(t264_, t263_); t263_ }; wr::<u64>(rdx.wrapping_add(0x8), t265_);
            let t267_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t267_);
            let t269_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t269_);
            v79 = rd::<u64>(v40);
            pc_ = if (v79 != (0i32 as u64)) { 206 } else { 207 };
        }
        206 => {
            let t271_ = (0i32 as u64); wr::<u64>(v79.wrapping_add(0xf0), t271_);
            pc_ = 208;
        }
        207 => {
            pc_ = 208;
        }
        208 => {
            pc_ = 159;
        }
        209 => {
            let t273_ = rd::<u64>(r9); wr::<u64>(fr.at(-0xc48), t273_);
            let t275_ = rd::<u128>(fr.at(-0xc48)); wr::<u128>(fr.at(-0xc68), t275_);
            pc_ = 156;
        }
        210 => {
            let t277_ = (3i32 as u32); wr::<u32>(rdx, t277_);
            let t281_ = { let t279_ = (0i32 as u64); let t280_ = rdx.wrapping_add(0x10); wr::<u64>(t280_, t279_); t279_ }; wr::<u64>(rdx.wrapping_add(0x8), t281_);
            let t283_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t283_);
            let t285_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t285_);
            v79 = rd::<u64>(v40);
            pc_ = if (v79 != (0i32 as u64)) { 212 } else { 213 };
        }
        211 => {
            pc_ = 155;
        }
        212 => {
            let t287_ = (0i32 as u64); wr::<u64>(v79.wrapping_add(0xf0), t287_);
            pc_ = 214;
        }
        213 => {
            pc_ = 214;
        }
        214 => {
            pc_ = 211;
        }
        215 => {
            let t293_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t293_);
            pc_ = 217;
        }
        216 => {
            pc_ = 217;
        }
        217 => {
            pc_ = 146;
        }
        218 => {
            let t319_ = (0i32 as u64); wr::<u64>(v99.wrapping_add(0xf0), t319_);
            pc_ = 220;
        }
        219 => {
            pc_ = 220;
        }
        220 => {
            pc_ = 143;
        }
        221 => {
            let t325_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t325_);
            pc_ = 223;
        }
        222 => {
            pc_ = 223;
        }
        223 => {
            pc_ = 137;
        }
        224 => {
            pc_ = 122;
        }
        225 => {
            pc_ = if (v50 != (0i32 as u64)) { 227 } else { 228 };
        }
        226 => {
            pc_ = 121;
        }
        227 => {
            pc_ = 122;
        }
        228 => {
            v100 = rd::<u64>(fr.at(0x28));
            v101 = rd::<u128>(r8.wrapping_add(0x10));
            v102 = rd::<u128>(r8);
            let t327_ = (0i32 as u64); wr::<u64>(fr.at(-0xc68), t327_);
            let t329_ = v101; wr::<u128>(fr.at(-0xac8), t329_);
            v103 = rd::<u128>(r8.wrapping_add(0x30));
            let t331_ = v102; wr::<u128>(fr.at(-0xad8), t331_);
            v104 = rd::<u128>(r8.wrapping_add(0x40));
            let t333_ = v103; wr::<u128>(fr.at(-0xaa8), t333_);
            v105 = rd::<u64>(r8.wrapping_add(0x50));
            let t335_ = v104; wr::<u128>(fr.at(-0xa98), t335_);
            v106 = rd::<u128>(v100);
            let t337_ = (0i32 as u64); wr::<u64>(fr.at(-0xaa0), t337_);
            let t339_ = v105; wr::<u64>(fr.at(-0xa88), t339_);
            v107 = rd::<u64>(v100.wrapping_add(0x10));
            let t341_ = rd::<u64>(v44); wr::<u64>(fr.at(-0xc60), t341_);
            local_res18_32 = rd::<u32>(r8.wrapping_add(0x48));
            let t343_ = v106; wr::<u128>(fr.at(-0xad4), t343_);
            v108 = rd::<u64>(rcx.wrapping_add((0x28i32 as u64)));
            let t345_ = v107; wr::<u64>(fr.at(-0xac4), t345_);
            let t347_ = rd::<u128>(fr.at(-0xc68)); wr::<u128>(fr.at(-0xab8), t347_);
            v109 = callp!(u64; rd::<u64>((rd::<u64>(v108)).wrapping_add((0x18i32 as u64))), v108, fr.at(-0x938), fr.at(-0xad8));
            v95 = rd::<u128>(v109);
            v94 = rd::<u128>(v109.wrapping_add(0x10));
            v110 = (v95 as u32);
            let t351_ = { let t349_ = v95; let t350_ = fr.at(-0xba8); wr::<u128>(t350_, t349_); t349_ }; wr::<u128>(fr.at(-0xc68), t351_);
            let t353_ = v94; wr::<u128>(fr.at(-0xca8), t353_);
            pc_ = if (v110 == (0i32 as u32)) { 230 } else { 231 };
        }
        229 => {
            pc_ = 226;
        }
        230 => {
            v111 = ((rd::<u32>(r8)) as u8);
            pc_ = if (((v111 as i32) & 8i32) == 0i32) { 233 } else { 234 };
        }
        231 => {
            pc_ = if (v110 == (6i32 as u32)) { 242 } else { 243 };
        }
        232 => {
            pc_ = 229;
        }
        233 => {
            v112 = (0i32 as u64);
            pc_ = 235;
        }
        234 => {
            v112 = rd::<u64>(r9);
            pc_ = 235;
        }
        235 => {
            pc_ = if (((v111 as i32) & 4i32) == 0i32) { 236 } else { 237 };
        }
        236 => {
            v113 = (0i32 as u64);
            pc_ = 238;
        }
        237 => {
            v113 = rd::<u64>(r9);
            pc_ = 238;
        }
        238 => {
            let t355_ = (0i32 as u32); wr::<u32>(rdx, t355_);
            let t357_ = v113; wr::<u64>(rdx.wrapping_add(0x8), t357_);
            let t359_ = v112; wr::<u64>(rdx.wrapping_add(0x10), t359_);
            let t361_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t361_);
            let t363_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t363_);
            v114 = rd::<u64>(v40);
            pc_ = if (v114 != (0i32 as u64)) { 239 } else { 240 };
        }
        239 => {
            let t365_ = (0i32 as u64); wr::<u64>(v114.wrapping_add(0xf0), t365_);
            pc_ = 241;
        }
        240 => {
            pc_ = 241;
        }
        241 => {
            pc_ = 232;
        }
        242 => {
            pc_ = if (v110 == (5i32 as u32)) { 245 } else { 246 };
        }
        243 => {
            pc_ = if (v110 == (5i32 as u32)) { 248 } else { 249 };
        }
        244 => {
            let t373_ = v95; wr::<u128>(rdx, t373_);
            let t375_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t375_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 257 } else { 258 };
        }
        245 => {
            let t367_ = (if ((local_res18_32 & (0x400i32 as u32)) == (0i32 as u32)) { (6i32 as u32) } else { v110 }); wr::<u32>(fr.at(-0xba8), t367_);
            v95 = rd::<u128>(fr.at(-0xba8));
            pc_ = 247;
        }
        246 => {
            pc_ = 247;
        }
        247 => {
            pc_ = 244;
        }
        248 => {
            let t369_ = (if ((local_res18_32 & (0x400i32 as u32)) == (0i32 as u32)) { (6i32 as u32) } else { v110 }); wr::<u32>(fr.at(-0xba8), t369_);
            v95 = rd::<u128>(fr.at(-0xba8));
            pc_ = 250;
        }
        249 => {
            pc_ = if (v110 != (0x16i32 as u32)) { 251 } else { 252 };
        }
        250 => {
            pc_ = 244;
        }
        251 => {
            call!(0x18c85c0, v13);
            v95 = rd::<u128>(fr.at(-0xc68));
            v94 = rd::<u128>(fr.at(-0xca8));
            pc_ = 253;
        }
        252 => {
            pc_ = if (v110 == (5i32 as u32)) { 254 } else { 255 };
        }
        253 => {
            pc_ = 250;
        }
        254 => {
            let t371_ = (if ((local_res18_32 & (0x400i32 as u32)) == (0i32 as u32)) { (6i32 as u32) } else { v110 }); wr::<u32>(fr.at(-0xba8), t371_);
            v95 = rd::<u128>(fr.at(-0xba8));
            pc_ = 256;
        }
        255 => {
            pc_ = 256;
        }
        256 => {
            pc_ = 253;
        }
        257 => {
            let t377_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t377_);
            pc_ = 259;
        }
        258 => {
            pc_ = 259;
        }
        259 => {
            pc_ = 232;
        }
        260 => {
            let t407_ = rd::<u64>(fr.at(-0xbe8)); wr::<u64>(v44, t407_);
            pc_ = 118;
        }
        261 => {
            pc_ = 262;
        }
        262 => {
            pc_ = if (v125 == (6i32 as u32)) { 263 } else { 264 };
        }
        263 => {
            pc_ = if (v125 == (5i32 as u32)) { 266 } else { 267 };
        }
        264 => {
            pc_ = if (v125 == (5i32 as u32)) { 269 } else { 270 };
        }
        265 => {
            let t415_ = v95; wr::<u128>(rdx, t415_);
            let t417_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t417_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 278 } else { 279 };
        }
        266 => {
            let t409_ = (if ((rd::<u32>(fr.at(-0xcb8)) & (0x400i32 as u32)) == (0i32 as u32)) { (6i32 as u32) } else { v125 }); wr::<u32>(fr.at(-0xbf8), t409_);
            v95 = rd::<u128>(fr.at(-0xbf8));
            pc_ = 268;
        }
        267 => {
            pc_ = 268;
        }
        268 => {
            pc_ = 265;
        }
        269 => {
            let t411_ = (if ((rd::<u32>(fr.at(-0xcb8)) & (0x400i32 as u32)) == (0i32 as u32)) { (6i32 as u32) } else { v125 }); wr::<u32>(fr.at(-0xbf8), t411_);
            v95 = rd::<u128>(fr.at(-0xbf8));
            pc_ = 271;
        }
        270 => {
            pc_ = if (v125 == (0x16i32 as u32)) { 272 } else { 273 };
        }
        271 => {
            pc_ = 265;
        }
        272 => {
            pc_ = if (v125 == (5i32 as u32)) { 275 } else { 276 };
        }
        273 => {
            call!(0x18c85c0, v13);
            v95 = rd::<u128>(fr.at(-0xc68));
            v94 = rd::<u128>(fr.at(-0xca8));
            pc_ = 274;
        }
        274 => {
            pc_ = 271;
        }
        275 => {
            let t413_ = (if ((rd::<u32>(fr.at(-0xcb8)) & (0x400i32 as u32)) == (0i32 as u32)) { (6i32 as u32) } else { v125 }); wr::<u32>(fr.at(-0xbf8), t413_);
            v95 = rd::<u128>(fr.at(-0xbf8));
            pc_ = 277;
        }
        276 => {
            pc_ = 277;
        }
        277 => {
            pc_ = 274;
        }
        278 => {
            let t419_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t419_);
            pc_ = 280;
        }
        279 => {
            pc_ = 280;
        }
        280 => {
            pc_ = 117;
        }
        281 => {
            pc_ = 99;
        }
        282 => {
            pc_ = 283;
        }
        283 => {
            pc_ = if ((rd::<u32>(r8.wrapping_add(0x48)) & (0x400i32 as u32)) != (0i32 as u32)) { 284 } else { 285 };
        }
        284 => {
            let t421_ = (0i32 as u64); wr::<u64>(v44, t421_);
            pc_ = 99;
        }
        285 => {
            pc_ = 286;
        }
        286 => {
            let t423_ = v126; wr::<u32>(rdx, t423_);
            let t427_ = { let t425_ = (0i32 as u64); let t426_ = rdx.wrapping_add(0x10); wr::<u64>(t426_, t425_); t425_ }; wr::<u64>(rdx.wrapping_add(0x8), t427_);
            let t429_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t429_);
            let t431_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t431_);
            v79 = rd::<u64>(v40);
            pc_ = if (v79 != (0i32 as u64)) { 287 } else { 288 };
        }
        287 => {
            let t433_ = (0i32 as u64); wr::<u64>(v79.wrapping_add(0xf0), t433_);
            pc_ = 289;
        }
        288 => {
            pc_ = 289;
        }
        289 => {
            pc_ = 98;
        }
        290 => {
            let t435_ = (if ((((rd::<u8>(r8)) as i32) & 8i32) != 0i32) { v127 } else { (0i32 as u64) }); wr::<u64>(fr.at(-0xc48), t435_);
            v94 = rd::<u128>(fr.at(-0xc48));
            v95 = rd::<u128>(fr.at(-0xc58));
            let t437_ = v95; wr::<u128>(rdx, t437_);
            let t439_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t439_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 293 } else { 294 };
        }
        291 => {
            pc_ = 95;
        }
        292 => {
            pc_ = 94;
        }
        293 => {
            let t441_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t441_);
            pc_ = 295;
        }
        294 => {
            pc_ = 295;
        }
        295 => {
            pc_ = 292;
        }
        296 => {
            pc_ = if ((v11 as i32) != 0i32) { 297 } else { 298 };
        }
        297 => {
            call!(0x19d4fe0, v14);
            pc_ = 299;
        }
        298 => {
            pc_ = 299;
        }
        299 => {
            pc_ = 64;
        }
        300 => {
            let t443_ = v72; wr::<u64>(fr.at(-0xbd0), t443_);
            v128 = (if (v72 >= (0x4000i32 as u64)) { v72 } else { (0x4000i32 as u64) });
            call!(0x18c8560, v13, (if (v128 > (0x20000i32 as u64)) { (0x20000i32 as u64) } else { v128 }), v71);
            v129 = rcx;
            call!(0x18cc280, v129, fr.at(-0xb20), v13, v73, arg32(fr.at(-0xce8), (rd::<u32>(r8.wrapping_add(0x48))) as u32), arg64(fr.at(-0xce0), (rd::<u64>(r8.wrapping_add(0x40))) as u64), arg64(fr.at(-0xcd8), (rd::<u64>(fr.at(-0xc78))) as u64), arg64(fr.at(-0xcd0), (fr.at(-0xbd0)) as u64));
            v130 = ((rd::<u128>(fr.at(-0xb20))) as u32);
            v131 = v130;
            pc_ = if (v130 == (0i32 as u32)) { 303 } else { 304 };
        }
        301 => {
            pc_ = 302;
        }
        302 => {
            pc_ = 178;
        }
        303 => {
            v131 = rd::<u32>(fr.at(-0xc58));
            v132 = rd::<u32>(r8.wrapping_add(0x48));
            let t445_ = (rd::<u64>(fr.at(-0xca8))).wrapping_add(rd::<u64>(fr.at(-0xbd0))); wr::<u64>(fr.at(-0xc50), t445_);
            pc_ = if ((v132 & (0x40080i32 as u32)) != (0i32 as u32)) { 306 } else { 307 };
        }
        304 => {
            pc_ = if (v130 != (0x12i32 as u32)) { 312 } else { 313 };
        }
        305 => {
            let t451_ = v95; wr::<u128>(rdx, t451_);
            let t453_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t453_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 321 } else { 322 };
        }
        306 => {
            v94 = rd::<u128>(fr.at(-0xc68));
            v95 = rd::<u128>(fr.at(-0xc58));
            pc_ = 308;
        }
        307 => {
            v133 = (((v131 == (0x12i32 as u32))) as u8);
            call!(0x18cc550, v129, fr.at(-0xb00), v13, v132, rd::<u64>(r8.wrapping_add(0x40)), v133);
            pc_ = if (((rd::<u128>(fr.at(-0xb00))) as u32) == (0i32 as u32)) { 309 } else { 310 };
        }
        308 => {
            pc_ = 305;
        }
        309 => {
            v94 = rd::<u128>(fr.at(-0xc68));
            v95 = rd::<u128>(fr.at(-0xc58));
            pc_ = 311;
        }
        310 => {
            v95 = rd::<u128>(fr.at(-0xb00));
            v94 = rd::<u128>((fr.at(-0xb00)).wrapping_add(0x10));
            pc_ = 311;
        }
        311 => {
            pc_ = 308;
        }
        312 => {
            v95 = rd::<u128>(fr.at(-0xb20));
            v94 = rd::<u128>((fr.at(-0xb20)).wrapping_add(0x10));
            pc_ = 314;
        }
        313 => {
            let t447_ = v130; wr::<u32>(fr.at(-0xc58), t447_);
            v132 = rd::<u32>(r8.wrapping_add(0x48));
            let t449_ = (rd::<u64>(fr.at(-0xca8))).wrapping_add(rd::<u64>(fr.at(-0xbd0))); wr::<u64>(fr.at(-0xc50), t449_);
            pc_ = if ((v132 & (0x40080i32 as u32)) != (0i32 as u32)) { 315 } else { 316 };
        }
        314 => {
            pc_ = 305;
        }
        315 => {
            v94 = rd::<u128>(fr.at(-0xc68));
            v95 = rd::<u128>(fr.at(-0xc58));
            pc_ = 317;
        }
        316 => {
            v133 = (((v131 == (0x12i32 as u32))) as u8);
            call!(0x18cc550, v129, fr.at(-0xb00), v13, v132, rd::<u64>(r8.wrapping_add(0x40)), v133);
            pc_ = if (((rd::<u128>(fr.at(-0xb00))) as u32) == (0i32 as u32)) { 318 } else { 319 };
        }
        317 => {
            pc_ = 314;
        }
        318 => {
            v94 = rd::<u128>(fr.at(-0xc68));
            v95 = rd::<u128>(fr.at(-0xc58));
            pc_ = 320;
        }
        319 => {
            v95 = rd::<u128>(fr.at(-0xb00));
            v94 = rd::<u128>((fr.at(-0xb00)).wrapping_add(0x10));
            pc_ = 320;
        }
        320 => {
            pc_ = 317;
        }
        321 => {
            let t455_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t455_);
            pc_ = 323;
        }
        322 => {
            pc_ = 323;
        }
        323 => {
            pc_ = 296;
        }
        324 => {
            v140 = rd::<u64>(fr.at(-0xbf8));
            let t485_ = { let t483_ = { let t481_ = { let t479_ = (0i32 as u64); let t480_ = fr.at(-0xc10); wr::<u64>(t480_, t479_); t479_ }; let t482_ = fr.at(-0xc30); wr::<u64>(t482_, t481_); t481_ }; let t484_ = fr.at(-0xc08); wr::<u64>(t484_, t483_); t483_ }; wr::<u64>(fr.at(-0xc38), t485_);
            v141 = ((call!(0x18da580, rd::<u64>(fr.at(-0xcc0)), v140, fr.at(-0xc38), fr.at(-0xc08), fr.at(-0xc30), fr.at(-0xc10))) as u32);
            local_res18_32 = v141;
            pc_ = if (v141 == (0i32 as u32)) { 327 } else { 328 };
        }
        325 => {
            let t547_ = v73; wr::<u64>(fr.at(-0xca0), t547_);
            let t549_ = v71; wr::<u64>(fr.at(-0xca8), t549_);
            pc_ = 326;
        }
        326 => {
            v151 = rd::<u64>(rcx.wrapping_add((0x28i32 as u64)));
            let t551_ = rd::<u128>(fr.at(-0xca8)); wr::<u128>(fr.at(-0xb68), t551_);
            v152 = callp!(u64; rd::<u64>((rd::<u64>(v151)).wrapping_add((0x18i32 as u64))), v151, fr.at(-0x958), fr.at(-0xb88));
            v95 = rd::<u128>(v152);
            v94 = rd::<u128>(v152.wrapping_add(0x10));
            v153 = (v95 as u32);
            let t555_ = { let t553_ = v95; let t554_ = fr.at(-0xba8); wr::<u128>(t554_, t553_); t553_ }; wr::<u128>(fr.at(-0xca8), t555_);
            let t559_ = { let t557_ = v94; let t558_ = fr.at(-0xb98); wr::<u128>(t558_, t557_); t557_ }; wr::<u128>(fr.at(-0xbf8), t559_);
            pc_ = if (v153 == (0i32 as u32)) { 343 } else { 344 };
        }
        327 => {
            v142 = (rd::<u64>(r8.wrapping_add(0x28))).wrapping_add(rd::<u64>(r8.wrapping_add(0x20)));
            let t487_ = rd::<u64>(fr.at(-0xc38)); wr::<u64>(fr.at(-0xca8), t487_);
            local_res18_64 = (rd::<u64>(fr.at(-0xc38))).wrapping_add(rd::<u64>(fr.at(-0xc30)));
            v143 = call!(0x18da8f0, rd::<u64>(fr.at(-0xcc0)));
            let t489_ = v143; wr::<u64>(fr.at(-0xb28), t489_);
            v144 = (if (v142 < v143) { v142 } else { v143 });
            pc_ = if (v144 <= (rd::<u64>(fr.at(-0xc08))).wrapping_add(rd::<u64>(fr.at(-0xc10)))) { 330 } else { 331 };
        }
        328 => {
            let t517_ = (0x200i32 as u64); wr::<u64>((fr.at(-0x4a8)).wrapping_add(0x18), t517_);
            let t519_ = img(0x2854c00); wr::<u64>((fr.at(-0x4a8)).wrapping_add(0x8), t519_);
            let t521_ = (4i32 as u32); wr::<u32>((fr.at(-0x4a8)).wrapping_add(0x28), t521_);
            let t523_ = fr.at(-0x470); wr::<u64>((fr.at(-0x4a8)).wrapping_add(0x10), t523_);
            let t525_ = img(0x2854a48); wr::<u64>((fr.at(-0x4a8)).wrapping_add(0x30), t525_);
            let t529_ = { let t527_ = (0i32 as u64); let t528_ = (fr.at(-0x4a8)).wrapping_add(0x20); wr::<u64>(t528_, t527_); t527_ }; wr::<u64>(fr.at(-0x4a8), t529_);
            call!(0x18ba040, fr.at(-0x4a8), img(0x263ff08), 0i32);
            v149 = call!(0x1936140, fr.at(-0x4a8), v13.wrapping_add(0x2c));
            v150 = call!(0x18b8d80, v149, v140);
            v98 = (local_res18_32 as u64);
            call!(0x1936090, v150, v98);
            call!(0x18ba340, fr.at(-0x4a8));
            call!(0x18b8eb0, fr.at(-0x4a8));
            let t531_ = (v98 as u32); wr::<u32>(rdx, t531_);
            let t535_ = { let t533_ = (0i32 as u64); let t534_ = rdx.wrapping_add(0x10); wr::<u64>(t534_, t533_); t533_ }; wr::<u64>(rdx.wrapping_add(0x8), t535_);
            let t537_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t537_);
            let t539_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t539_);
            v99 = rd::<u64>(v40);
            pc_ = if (v99 != (0i32 as u64)) { 340 } else { 341 };
        }
        329 => {
            pc_ = 296;
        }
        330 => {
            v145 = local_res18_64;
            pc_ = 333;
        }
        331 => {
            pc_ = 332;
        }
        332 => {
            v146 = ((call!(0x18da580, rd::<u64>(fr.at(-0xcc0)), v144.wrapping_sub((1i32 as u64)), fr.at(-0xc38), fr.at(-0xc08), fr.at(-0xc30), fr.at(-0xc10))) as u32);
            pc_ = if (v146 == (0i32 as u32)) { 334 } else { 335 };
        }
        333 => {
            v136 = ((rd::<u32>(r8.wrapping_add(0x48))) as u64);
            let t543_ = v145.wrapping_sub(rd::<u64>(fr.at(-0xca8))); wr::<u64>(fr.at(-0xca0), t543_);
            let t545_ = rd::<u64>(fr.at(-0xca8)); wr::<u64>(fr.at(-0xca8), t545_);
            pc_ = 326;
        }
        334 => {
            v145 = (rd::<u64>(fr.at(-0xc30))).wrapping_add(rd::<u64>(fr.at(-0xc38)));
            pc_ = 333;
        }
        335 => {
            pc_ = 336;
        }
        336 => {
            let t491_ = (0x200i32 as u64); wr::<u64>((fr.at(-0x270)).wrapping_add(0x18), t491_);
            let t493_ = (0i32 as u64); wr::<u64>(fr.at(-0x270), t493_);
            let t495_ = img(0x2854c00); wr::<u64>((fr.at(-0x270)).wrapping_add(0x8), t495_);
            let t497_ = (0i32 as u64); wr::<u64>((fr.at(-0x270)).wrapping_add(0x20), t497_);
            let t499_ = fr.at(-0x238); wr::<u64>((fr.at(-0x270)).wrapping_add(0x10), t499_);
            let t501_ = (4i32 as u32); wr::<u32>((fr.at(-0x270)).wrapping_add(0x28), t501_);
            let t503_ = img(0x2854a48); wr::<u64>((fr.at(-0x270)).wrapping_add(0x30), t503_);
            call!(0x18ba040, fr.at(-0x270), img(0x263ff08), 0i32);
            v147 = call!(0x18b8d80, fr.at(-0x270), (rd::<u64>(r8.wrapping_add(0x20))).wrapping_add((rd::<u64>(r8.wrapping_add(0x28))).wrapping_sub((1i32 as u64))));
            v148 = call!(0x18b8d80, v147, rd::<u64>(fr.at(-0xbf8)));
            call!(0x1936090, v148, v146);
            call!(0x18ba340, fr.at(-0x270));
            call!(0x18b8eb0, fr.at(-0x270));
            let t505_ = v146; wr::<u32>(rdx, t505_);
            let t509_ = { let t507_ = (0i32 as u64); let t508_ = rdx.wrapping_add(0x10); wr::<u64>(t508_, t507_); t507_ }; wr::<u64>(rdx.wrapping_add(0x8), t509_);
            let t511_ = (0i32 as u32); wr::<u32>(rdx.wrapping_add(0x18), t511_);
            let t513_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(0x1c), t513_);
            v79 = rd::<u64>(v40);
            pc_ = if (v79 != (0i32 as u64)) { 337 } else { 338 };
        }
        337 => {
            let t515_ = (0i32 as u64); wr::<u64>(v79.wrapping_add(0xf0), t515_);
            pc_ = 339;
        }
        338 => {
            pc_ = 339;
        }
        339 => {
            pc_ = 329;
        }
        340 => {
            let t541_ = (0i32 as u64); wr::<u64>(v99.wrapping_add(0xf0), t541_);
            pc_ = 342;
        }
        341 => {
            pc_ = 342;
        }
        342 => {
            pc_ = 329;
        }
        343 => {
            pc_ = if (rd::<u64>(v44) == (0i32 as u64)) { 346 } else { 347 };
        }
        344 => {
            pc_ = if (v153 == (6i32 as u32)) { 349 } else { 350 };
        }
        345 => {
            let t571_ = v95; wr::<u128>(rdx, t571_);
            let t573_ = v94; wr::<u128>(rdx.wrapping_add(0x10), t573_);
            v93 = rd::<u64>(v40);
            pc_ = if (v93 != (0i32 as u64)) { 364 } else { 365 };
        }
        346 => {
            let t561_ = rd::<u64>(fr.at(-0xb98)); wr::<u64>(v44, t561_);
            pc_ = 348;
        }
        347 => {
            pc_ = 348;
        }
        348 => {
            let t563_ = rd::<u64>(fr.at(-0xc90)); wr::<u64>(fr.at(-0xc50), t563_);
            v94 = rd::<u128>(fr.at(-0xc68));
            v95 = rd::<u128>(fr.at(-0xc58));
            pc_ = 345;
        }
        349 => {
            pc_ = if (v153 == (5i32 as u32)) { 352 } else { 353 };
        }
        350 => {
            pc_ = if (v153 == (5i32 as u32)) { 355 } else { 356 };
        }
        351 => {
            pc_ = 345;
        }
        352 => {
            let t565_ = (if !(((v136.wrapping_shr(10) & (1i32 as u64)) != 0)) { (6i32 as u32) } else { v153 }); wr::<u32>(fr.at(-0xba8), t565_);
            v95 = rd::<u128>(fr.at(-0xba8));
            pc_ = 354;
        }
        353 => {
            pc_ = 354;
        }
        354 => {
            pc_ = 351;
        }
        355 => {
            let t567_ = (if !(((v136.wrapping_shr(10) & (1i32 as u64)) != 0)) { (6i32 as u32) } else { v153 }); wr::<u32>(fr.at(-0xba8), t567_);
            v95 = rd::<u128>(fr.at(-0xba8));
            pc_ = 357;
        }
        356 => {
            pc_ = if (v153 == (0x16i32 as u32)) { 358 } else { 359 };
        }
        357 => {
            pc_ = 351;
        }
        358 => {
            pc_ = if (v153 == (5i32 as u32)) { 361 } else { 362 };
        }
        359 => {
            call!(0x18c85c0, v13);
            v95 = rd::<u128>(fr.at(-0xca8));
            v94 = rd::<u128>(fr.at(-0xbf8));
            pc_ = 360;
        }
        360 => {
            pc_ = 357;
        }
        361 => {
            let t569_ = (if !(((v136.wrapping_shr(10) & (1i32 as u64)) != 0)) { (6i32 as u32) } else { v153 }); wr::<u32>(fr.at(-0xba8), t569_);
            v95 = rd::<u128>(fr.at(-0xba8));
            pc_ = 363;
        }
        362 => {
            pc_ = 363;
        }
        363 => {
            pc_ = 360;
        }
        364 => {
            let t575_ = (0i32 as u64); wr::<u64>(v93.wrapping_add(0xf0), t575_);
            pc_ = 366;
        }
        365 => {
            pc_ = 366;
        }
        366 => {
            pc_ = 296;
        }
        _ => unreachable!(),
    } }
});

port!(0x1b01220, f_1b01220(rcx: u64, rdx: u64) -> u64 {
    let fr = Frame::exact(0x1d8);
    let mut v4: u8 = 0;
    let mut v6: u8 = 0;
    let mut v24: u8 = 0;
    let mut v20: u16 = 0;
    let mut v22: u16 = 0;
    let mut v13: u64 = 0;
    let mut v1: u8 = 0;
    let mut v2: u64 = 0;
    let mut v3: u8 = 0;
    let mut v5: u8 = 0;
    let mut v7: u64 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v14: u32 = 0;
    let mut v15: u32 = 0;
    let mut v16: u8 = 0;
    let mut v17: u16 = 0;
    let mut v18: u32 = 0;
    let mut v19: u64 = 0;
    let mut v21: u64 = 0;
    let mut v23: u8 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    v1 = rd::<u8>(rcx.wrapping_add(0x481));
    if (((rd::<u8>(rcx.wrapping_add(0x481))) as i32) == 0x10i32) {
        v1 = rd::<u8>(rcx.wrapping_add(0x379));
    }
    let t1_ = v1; wr::<u8>(fr.at(0x10), t1_);
    call!(0x201b980, rcx.wrapping_add(0x6f8), rdx, fr.at(0x10), 0i32);
    if (((((((rd::<u8>(rdx.wrapping_add(0x9))) as i8)) as u32)).wrapping_shr(1) & (1i32 as u32)) == (0i32 as u32)) {
        v2 = call!(0x1a7daa0, rcx.wrapping_add(0x6f8), 0i32);
        if ((((v2 as u8)) as i32) == 0i32) {
            return v2;
        }
    }
    call!(0x201b940, rcx.wrapping_add(0x6f8), fr.at(-0x188));
    v3 = rd::<u8>(rcx.wrapping_add(0xf));
    if (((rd::<u8>(img(0x37ee6a1))) as i32) == 0i32) {
        v4 = (((((v3 as u64) & 0xffffffffffffff00u64) | ((((((v3 as i32) & 0xefi32)) as u8)) as u64))) as u8);
    } else {
        v4 = (((((v3 as u64) & 0xffffffffffffff00u64) | ((((((v3 as i32) | 0x10i32)) as u8)) as u64))) as u8);
    }
    let t3_ = v4; wr::<u8>(rcx.wrapping_add(0xf), t3_);
    v5 = rd::<u8>(rcx.wrapping_add(0x11));
    if (((rd::<u32>(((rd::<u64>(rcx.wrapping_add(0x330)) & 0xffffffffffffffe0u64)).wrapping_add((0x29ci32 as u64)))).wrapping_shr(9) & (1i32 as u32)) == (0i32 as u32)) {
        v6 = (((((v5 as u64) & 0xffffffffffffff00u64) | ((((((v5 as i32) & 0xbfi32)) as u8)) as u64))) as u8);
    } else {
        v6 = (((((v5 as u64) & 0xffffffffffffff00u64) | ((((((v5 as i32) | 0x40i32)) as u8)) as u64))) as u8);
    }
    let t5_ = v6; wr::<u8>(rcx.wrapping_add(0x11), t5_);
    call!(0x280b70, fr.at(-0x168), 0x104i32, 0i32);
    v7 = (rd::<u64>(rcx.wrapping_add(0x6f8)) & 0xffffffffffffffe0u64);
    let t7_ = (0i32 as u32); wr::<u32>(fr.at(-0x58), t7_);
    let t9_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x54), t9_);
    let t11_ = 0xffffffffu32; wr::<u32>(fr.at(-0x4c), t11_);
    v8 = call!(0x137fd20, v7.wrapping_add((0x98i32 as u64)), 0x104i32, 0i32);
    v9 = v8.wrapping_add((8i32 as u64));
    if (((rd::<u32>(v8.wrapping_add((4i32 as u64)))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) {
        v9 = rd::<u64>(v9);
    }
    v10 = (((rd::<u32>(v8)) as u64)).wrapping_shr(2);
    let t13_ = v9; wr::<u64>(fr.at(-0x180), t13_);
    let t15_ = v10; wr::<u64>(fr.at(-0x178), t15_);
    call!(0x2a1390, fr.at(-0x168), fr.at(-0x180), 0i32);
    v11 = ((0u64 & 0xffffffffffffff00u64) | (0i32 as u64));
    call!(0x1f1d780, fr.at(0x20), 0i32);
    v12 = (rd::<u64>(rcx.wrapping_add(0x330)) & 0xffffffffffffffe0u64);
    let t17_ = (0i32 as u32); wr::<u32>(fr.at(0x18), t17_);
    if ((((rd::<u8>(v12.wrapping_add((0x29ei32 as u64)))) as i32) & 1i32) == 0i32) {
        if (((rd::<u32>(((rd::<u64>(rcx.wrapping_add(0x330)) & 0xffffffffffffffe0u64)).wrapping_add((0x29ci32 as u64)))).wrapping_shr(17) & (1i32 as u32)) == (0i32 as u32)) {
            v13 = call!(0x7bf1f0);
        } else {
            if (((((call!(0x1aba450, rd::<u64>(rcx.wrapping_add(0x20)), fr.at(0x18))) as u8)) as i32) == 0i32) {
                v13 = call!(0x7bf1f0);
            } else {
                call!(0x1f1d780, fr.at(0x20), rd::<u32>(fr.at(0x18)));
                v11 = ((0u64 & 0xffffffffffffff00u64) | (1i32 as u64));
                v13 = fr.at(0x20);
            }
        }
    } else {
        if (((((call!(0x1ab9cf0, rd::<u64>(rcx.wrapping_add(0x20)), fr.at(0x18))) as u8)) as i32) == 0i32) {
            if (((rd::<u32>(((rd::<u64>(rcx.wrapping_add(0x330)) & 0xffffffffffffffe0u64)).wrapping_add((0x29ci32 as u64)))).wrapping_shr(17) & (1i32 as u32)) == (0i32 as u32)) {
                v13 = call!(0x7bf1f0);
            } else {
                if (((((call!(0x1aba450, rd::<u64>(rcx.wrapping_add(0x20)), fr.at(0x18))) as u8)) as i32) == 0i32) {
                    v13 = call!(0x7bf1f0);
                } else {
                    call!(0x1f1d780, fr.at(0x20), rd::<u32>(fr.at(0x18)));
                    v11 = ((0u64 & 0xffffffffffffff00u64) | (1i32 as u64));
                    v13 = fr.at(0x20);
                }
            }
        } else {
            call!(0x1f1d780, fr.at(0x20), rd::<u32>(fr.at(0x18)));
            v13 = fr.at(0x20);
        }
    }
    let t19_ = (0i32 as u8); wr::<u8>(fr.at(0x8), t19_);
    if (((((call!(0x1a80f00)) as u8)) as i32) != 0i32) {
        let t21_ = (((((rd::<u8>(fr.at(0x8))) as i32) | 1i32)) as u8); wr::<u8>(fr.at(0x8), t21_);
    }
    call!(0x1a7dbb0, fr.at(-0x190), rd::<u8>(rdx.wrapping_add(0x8)), v13, fr.at(-0x188), arg64(fr.at(-0x1b8), (fr.at(0x8)) as u64));
    v14 = rd::<u32>(fr.at(-0x18c));
    let t23_ = rd::<u8>(fr.at(-0x190)); wr::<u8>(rcx.wrapping_add(0x6e8), t23_);
    if (v14 == (1i32 as u32)) {
        let t25_ = (((((rd::<u8>(rcx.wrapping_add(0x7e4))) as i32) | 4i32)) as u8); wr::<u8>(rcx.wrapping_add(0x7e4), t25_);
    }
    if ((((v11 as u8)) as i32) != 0i32) {
        v15 = ((call!(0x1f1cf40, v13)) as u32);
        call!(0x1abe8d0, rd::<u64>(rcx.wrapping_add(0x20)), v15);
    }
    call!(0x160a850, fr.at(-0x168), rd::<u8>(rcx.wrapping_add(0x6e8)));
    v16 = ((((v11 & 0xffffffffffffff00u64) | (0i32 as u64))) as u8);
    if ((((rd::<u8>(rdx.wrapping_add(0x9))) as i32) & 1i32) == 0i32) {
        if (((((call!(0x1a80ef0)) as u8)) as i32) == 0i32) {
            let t27_ = rd::<u64>(call!(0x201b940, rcx.wrapping_add(0x6f8), fr.at(0x10))); wr::<u64>(rcx.wrapping_add(0x5f8), t27_);
            v17 = rd::<u16>(rcx.wrapping_add(0x601));
            let t29_ = rd::<u8>(rcx.wrapping_add(0x6e8)); wr::<u8>(rcx.wrapping_add(0x600), t29_);
            let t31_ = v17; wr::<u16>(fr.at(0x10), t31_);
            v18 = ((call!(0x1ad53c0, rcx, rcx.wrapping_add(0x601))) as u32);
            call!(0x1ad54f0, rcx, rcx.wrapping_add(0x601), fr.at(0x10));
            if (v18 != (0i32 as u32)) {
                if ((((rd::<u8>(rcx.wrapping_add(0x601))) as i32) != (((v17 as u8)) as i32)) || (((rd::<u8>(rcx.wrapping_add(0x602))) as i32) != ((((((((v17 as i32)).wrapping_shr(8)) as u16)) as u8)) as i32))) {
                    v16 = ((((v11 & 0xffffffffffffff00u64) | (1i32 as u64))) as u8);
                }
            }
            if (v18 == (1i32 as u32)) {
                call!(0x1ad4b30, rcx, fr.at(-0x180), rcx.wrapping_add(0x601));
                v19 = rd::<u64>(fr.at(-0x188));
                if (v19 == (0i32 as u64)) {
                    v20 = (0xffffi32 as u16);
                } else {
                    v20 = rd::<u16>(v19.wrapping_add(0x40));
                }
                v21 = rd::<u64>(fr.at(-0x180));
                if (v21 == (0i32 as u64)) {
                    v22 = (0xffffi32 as u16);
                } else {
                    v22 = rd::<u16>(v21.wrapping_add((0x40i32 as u64)));
                }
                if ((v20 as i32) != (v22 as i32)) {
                    let t33_ = v21; wr::<u64>(fr.at(-0x1a8), t33_);
                    let t35_ = rd::<u8>(rcx.wrapping_add(0x600)); wr::<u8>(fr.at(-0x1a0), t35_);
                    let t37_ = (0i32 as u32); wr::<u32>(fr.at(-0x19c), t37_);
                    let t39_ = (0i32 as u64); wr::<u64>(fr.at(-0x198), t39_);
                    let t41_ = (1i32 as u8); wr::<u8>(fr.at(-0x19f), t41_);
                    v23 = ((call!(0x1b01220, rcx, fr.at(-0x1a8))) as u8);
                    v24 = v23;
                    if ((v23 as i32) != 0i32) {
                        let t43_ = (((((rd::<u8>(rcx.wrapping_add(0xd))) as i32) | 0x40i32)) as u8); wr::<u8>(rcx.wrapping_add(0xd), t43_);
                    }
                    if ((v16 as i32) != 0i32) {
                        call!(0x1ad52d0, rcx);
                    }
                    v25 = rd::<u64>(fr.at(-0x198));
                    if (v25 != (0i32 as u64)) {
                        callp!(u64; rd::<u64>((rd::<u64>(v25)).wrapping_add((0x18i32 as u64))), v25);
                    }
                    if ((rd::<u32>(fr.at(-0x164)) & (3i32 as u32)) == (3i32 as u32)) {
                        call!(0x280220, rd::<u64>(fr.at(-0x160)), 0i32);
                    }
                    return (v24 as u64);
                }
            }
        }
    }
    v26 = rd::<u64>(rdx.wrapping_add(0x10));
    let t45_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x19c), t45_);
    let t47_ = 0xffffffffu32; wr::<u32>(fr.at(-0x194), t47_);
    let t49_ = (if (((rd::<u32>(fr.at(-0x164))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x160)) } else { fr.at(-0x160) }); wr::<u64>(fr.at(-0x1a8), t49_);
    let t51_ = (rd::<u32>(fr.at(-0x168))).wrapping_shr(2); wr::<u32>(fr.at(-0x1a0), t51_);
    let t53_ = v26; wr::<u64>(fr.at(0x10), t53_);
    if (v26 != (0i32 as u64)) {
        callp!(u64; rd::<u64>((rd::<u64>(v26)).wrapping_add((0x10i32 as u64))), v26);
    }
    v24 = ((call!(0x1b01690, rcx, fr.at(-0x1a8), fr.at(0x10), rdx.wrapping_add(0x9), arg32(fr.at(-0x1b8), (rd::<u32>(rdx.wrapping_add(0xc))) as u32))) as u8);
    if ((v16 as i32) != 0i32) {
        call!(0x1ad52d0, rcx);
    }
    if ((rd::<u32>(fr.at(-0x164)) & (3i32 as u32)) == (3i32 as u32)) {
        call!(0x280220, rd::<u64>(fr.at(-0x160)), 0i32);
    }
    return (v24 as u64);
});

port!(0xbd9980, f_bd9980(rcx: u64, rdx: u64, r8: u32) -> u64 {
    let fr = Frame::exact(0x58);
    let mut v3: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    if (((r8.wrapping_shr(5) ^ (0xffi32 as u32)) & (1i32 as u32)) != (0i32 as u32)) {
        v1 = rd::<u64>(rcx.wrapping_add(0x10));
        v2 = (((((rd::<u8>(rcx.wrapping_add(0x8))) as u32) & (0x1fi32 as u32))) as u64);
        let t1_ = (0x1ffffffffffffffi64 as u64); wr::<u64>(fr.at(0x20), t1_);
        v3 = call!(0x63fd10, (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(v2.wrapping_mul((8i32 as u64))))).wrapping_add((0x30i32 as u64)), rdx, v1, fr.at(0x20), arg64(fr.at(-0x38), (img(0x2f73920)) as u64));
        if ((((v3 as u8)) as i32) == 0i32) {
            return ((v3 & 0xffffffffffffff00u64) | (0i32 as u64));
        }
    }
    v4 = (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(rcx.wrapping_add(0x8))) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0xf8i32 as u64));
    v3 = call!(0xbdfde0, rcx, fr.at(-0x28), v4, rdx, arg8(fr.at(-0x38), (1i32) as u8));
    if (rd::<u32>(v3) != (0i32 as u32)) {
        return ((v3 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v5 = call!(0xbd9bc0, rcx, rdx, r8);
    return ((v5 & 0xffffffffffffff00u64) | ((((v5 as u32) == (0i32 as u32))) as u64));
});

port!(0xbd9c70, f_bd9c70(rcx: u64, rdx: u64, r8: u64, r9: u32) -> u64 {
    let fr = Frame::exact(0x88);
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            pc_ = if (((r9.wrapping_shr(5) ^ (0xffi32 as u32)) & (1i32 as u32)) == (0i32 as u32)) { 1 } else { 2 };
        }
        1 => {
            pc_ = 4;
        }
        2 => {
            pc_ = 3;
        }
        3 => {
            v2 = (((((rd::<u8>(rcx.wrapping_add(0x8))) as u32) & (0x1fi32 as u32))) as u64);
            let t17_ = (0x1ffffffffffffffi64 as u64); wr::<u64>(fr.at(-0x58), t17_);
            pc_ = if ((r9.wrapping_shr(6) & (1i32 as u32)) == (0i32 as u32)) { 8 } else { 9 };
        }
        4 => {
            v1 = (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(rcx.wrapping_add(0x8))) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0xf8i32 as u64));
            call!(0xbdfc20, rcx, fr.at(-0x30), v1, r8, arg8(fr.at(-0x68), (0i32) as u8));
            pc_ = if (rd::<u32>(fr.at(-0x30)) == (0i32 as u32)) { 5 } else { 6 };
        }
        5 => {
            let t1_ = ((call!(0xbd9b20, rcx, r8, r9)) as u32); wr::<u32>(rdx, t1_);
            let t3_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t3_);
            let t7_ = { let t5_ = (0i32 as u64); let t6_ = rdx.wrapping_add(0x18); wr::<u64>(t6_, t5_); t5_ }; wr::<u64>(rdx.wrapping_add(0x8), t7_);
            return rdx;
        }
        6 => {
            pc_ = 7;
        }
        7 => {
            let t9_ = rd::<u32>(fr.at(-0x30)); wr::<u32>(rdx, t9_);
            let t11_ = rd::<u64>((fr.at(-0x30)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x8), t11_);
            let t13_ = rd::<u64>((fr.at(-0x30)).wrapping_add(0x10)); wr::<u64>(rdx.wrapping_add(0x10), t13_);
            let t15_ = rd::<u64>((fr.at(-0x30)).wrapping_add(0x18)); wr::<u64>(rdx.wrapping_add(0x18), t15_);
            return rdx;
        }
        8 => {
            call!(0x63fdd0, (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(v2.wrapping_mul((8i32 as u64))))).wrapping_add((0x30i32 as u64)), fr.at(-0x50), r8, rd::<u64>(rcx.wrapping_add(0x10)), arg64(fr.at(-0x68), (fr.at(-0x58)) as u64), arg64(fr.at(-0x60), (img(0x2f73920)) as u64));
            pc_ = if (rd::<u32>(fr.at(-0x50)) == (0i32 as u32)) { 11 } else { 12 };
        }
        9 => {
            pc_ = 10;
        }
        10 => {
            pc_ = if (((((call!(0x63fc20, (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(v2.wrapping_mul((8i32 as u64))))).wrapping_add((0x30i32 as u64)), r8, rd::<u64>(rcx.wrapping_add(0x10)), fr.at(-0x58), arg64(fr.at(-0x68), (img(0x2f73920)) as u64))) as u8)) as i32) != 0i32) { 14 } else { 15 };
        }
        11 => {
            pc_ = 4;
        }
        12 => {
            pc_ = 13;
        }
        13 => {
            let t19_ = rd::<u32>(fr.at(-0x50)); wr::<u32>(rdx, t19_);
            let t21_ = rd::<u64>((fr.at(-0x50)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x8), t21_);
            let t23_ = rd::<u64>((fr.at(-0x50)).wrapping_add(0x10)); wr::<u64>(rdx.wrapping_add(0x10), t23_);
            let t25_ = rd::<u64>((fr.at(-0x50)).wrapping_add(0x18)); wr::<u64>(rdx.wrapping_add(0x18), t25_);
            return rdx;
        }
        14 => {
            pc_ = 4;
        }
        15 => {
            pc_ = 16;
        }
        16 => {
            let t27_ = (2i32 as u32); wr::<u32>(rdx, t27_);
            let t29_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t29_);
            let t33_ = { let t31_ = (0i32 as u64); let t32_ = rdx.wrapping_add(0x18); wr::<u64>(t32_, t31_); t31_ }; wr::<u64>(rdx.wrapping_add(0x8), t33_);
            return rdx;
        }
        _ => unreachable!(),
    } }
});

port!(0xbd9e00, f_bd9e00(rcx: u64, rdx: u64, r8: u64, r9: u32) -> u64 {
    let fr = Frame::exact(0x88);
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            pc_ = if (((r9.wrapping_shr(5) ^ (0xffi32 as u32)) & (1i32 as u32)) == (0i32 as u32)) { 1 } else { 2 };
        }
        1 => {
            pc_ = 4;
        }
        2 => {
            pc_ = 3;
        }
        3 => {
            v2 = (((((rd::<u8>(rcx.wrapping_add(0x8))) as u32) & (0x1fi32 as u32))) as u64);
            let t17_ = (0x1ffffffffffffffi64 as u64); wr::<u64>(fr.at(-0x58), t17_);
            pc_ = if ((r9.wrapping_shr(6) & (1i32 as u32)) == (0i32 as u32)) { 8 } else { 9 };
        }
        4 => {
            v1 = (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(rcx.wrapping_add(0x8))) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0xf8i32 as u64));
            call!(0xbdfde0, rcx, fr.at(-0x30), v1, r8, arg8(fr.at(-0x68), (0i32) as u8));
            pc_ = if (rd::<u32>(fr.at(-0x30)) == (0i32 as u32)) { 5 } else { 6 };
        }
        5 => {
            let t1_ = ((call!(0xbd9bc0, rcx, r8, r9)) as u32); wr::<u32>(rdx, t1_);
            let t3_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t3_);
            let t7_ = { let t5_ = (0i32 as u64); let t6_ = rdx.wrapping_add(0x18); wr::<u64>(t6_, t5_); t5_ }; wr::<u64>(rdx.wrapping_add(0x8), t7_);
            return rdx;
        }
        6 => {
            pc_ = 7;
        }
        7 => {
            let t9_ = rd::<u32>(fr.at(-0x30)); wr::<u32>(rdx, t9_);
            let t11_ = rd::<u64>((fr.at(-0x30)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x8), t11_);
            let t13_ = rd::<u64>((fr.at(-0x30)).wrapping_add(0x10)); wr::<u64>(rdx.wrapping_add(0x10), t13_);
            let t15_ = rd::<u64>((fr.at(-0x30)).wrapping_add(0x18)); wr::<u64>(rdx.wrapping_add(0x18), t15_);
            return rdx;
        }
        8 => {
            call!(0x63fee0, (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(v2.wrapping_mul((8i32 as u64))))).wrapping_add((0x30i32 as u64)), fr.at(-0x50), r8, rd::<u64>(rcx.wrapping_add(0x10)), arg64(fr.at(-0x68), (fr.at(-0x58)) as u64), arg64(fr.at(-0x60), (img(0x2f73920)) as u64));
            pc_ = if (rd::<u32>(fr.at(-0x50)) == (0i32 as u32)) { 11 } else { 12 };
        }
        9 => {
            pc_ = 10;
        }
        10 => {
            pc_ = if (((((call!(0x63fd10, (rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x8)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(v2.wrapping_mul((8i32 as u64))))).wrapping_add((0x30i32 as u64)), r8, rd::<u64>(rcx.wrapping_add(0x10)), fr.at(-0x58), arg64(fr.at(-0x68), (img(0x2f73920)) as u64))) as u8)) as i32) != 0i32) { 14 } else { 15 };
        }
        11 => {
            pc_ = 4;
        }
        12 => {
            pc_ = 13;
        }
        13 => {
            let t19_ = rd::<u32>(fr.at(-0x50)); wr::<u32>(rdx, t19_);
            let t21_ = rd::<u64>((fr.at(-0x50)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x8), t21_);
            let t23_ = rd::<u64>((fr.at(-0x50)).wrapping_add(0x10)); wr::<u64>(rdx.wrapping_add(0x10), t23_);
            let t25_ = rd::<u64>((fr.at(-0x50)).wrapping_add(0x18)); wr::<u64>(rdx.wrapping_add(0x18), t25_);
            return rdx;
        }
        14 => {
            pc_ = 4;
        }
        15 => {
            pc_ = 16;
        }
        16 => {
            let t27_ = (2i32 as u32); wr::<u32>(rdx, t27_);
            let t29_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t29_);
            let t33_ = { let t31_ = (0i32 as u64); let t32_ = rdx.wrapping_add(0x18); wr::<u64>(t32_, t31_); t31_ }; wr::<u64>(rdx.wrapping_add(0x8), t33_);
            return rdx;
        }
        _ => unreachable!(),
    } }
});

unsafe fn format_checked_1a34d58_body(rcx: u64, rdx: u64, r8: u64, r9: u64, stack_28: u64, stack_30: u64) -> u64 {
    let fr = Frame::exact(0x528);
    let entry0 = rcx as u64;
    let entry1 = rdx as u64;
    let entry2 = r8 as u64;
    let entry3 = r9 as u64;
    let mut v1: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v2: bool = false;
    let mut v3: u32 = 0;
    let mut v4: u32 = 0;
    let mut v7: u64 = 0;
    if (r9 == (0i32 as u64)) {
        let t1_ = (0x16i32 as u32); wr::<u32>(call!(0x1a420d0, entry0, entry1, entry2, entry3), t1_);
        call!(0x1a4a714);
        v1 = (0xffffffffu32 as u64);
    } else {
        v2 = (r8 == (0i32 as u64));
        if (!v2 && (rdx == (0i32 as u64))) {
            let t3_ = (0x16i32 as u32); wr::<u32>(call!(0x1a420d0, entry0, entry1, entry2, entry3), t3_);
            call!(0x1a4a714);
            return (0xffffffffu32 as u64);
        }
        call!(0x1a33628, fr.at(-0x4e8), rd::<u64>(fr.at(0x28)), entry2, entry3);
        call!(0x1a28750, fr.at(-0x508), 0i32, 0x20i32);
        let t5_ = rdx; wr::<u64>(fr.at(-0x508), t5_);
        let t7_ = r8; wr::<u64>((fr.at(-0x508)).wrapping_add(0x8), t7_);
        let t9_ = (0i32 as u64); wr::<u64>((fr.at(-0x508)).wrapping_add(0x10), t9_);
        v3 = (((rcx & (2i32 as u64))) as u32);
        if (v3 != (0i32 as u32)) {
            let t11_ = (1i32 as u8); wr::<u8>((fr.at(-0x508)).wrapping_add(0x18), t11_);
        } else {
            let t13_ = (0i32 as u8); wr::<u8>((fr.at(-0x508)).wrapping_add(0x18), t13_);
            if (rdx == (0i32 as u64)) {
                let t15_ = (1i32 as u8); wr::<u8>((fr.at(-0x508)).wrapping_add(0x18), t15_);
            }
        }
        let t17_ = (0i32 as u64); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x10), t17_);
        let t19_ = fr.at(-0x508); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x468), t19_);
        let t21_ = (0i32 as u64); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x28), t21_);
        let t23_ = fr.at(-0x4e0); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x8), t23_);
        let t25_ = rd::<u64>(fr.at(0x30)); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x20), t25_);
        let t27_ = (0i32 as u64); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x30), t27_);
        let t29_ = (0i32 as u32); wr::<u32>((fr.at(-0x4c8)).wrapping_add(0x38), t29_);
        let t31_ = (0i32 as u16); wr::<u16>((fr.at(-0x4c8)).wrapping_add(0x40), t31_);
        let t33_ = (0i32 as u32); wr::<u32>((fr.at(-0x4c8)).wrapping_add(0x50), t33_);
        let t35_ = (0i32 as u8); wr::<u8>((fr.at(-0x4c8)).wrapping_add(0x54), t35_);
        let t39_ = { let t37_ = (0i32 as u64); let t38_ = (fr.at(-0x4c8)).wrapping_add(0x460); wr::<u64>(t38_, t37_); t37_ }; wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x458), t39_);
        let t41_ = rcx; wr::<u64>(fr.at(-0x4c8), t41_);
        let t43_ = r9; wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x18), t43_);
        let t45_ = (0i32 as u32); wr::<u32>((fr.at(-0x4c8)).wrapping_add(0x470), t45_);
        v4 = ((call!(0x1a36500, fr.at(-0x4c8))) as u32);
        v5 = (((v4 as i32)) as u64);
        if (rdx != (0i32 as u64)) {
            if ((rcx & (1i32 as u64)) == (0i32 as u64)) {
                if (v3 == (0i32 as u32)) {
                    if (r8 != (0i32 as u64)) {
                        v6 = rd::<u64>((fr.at(-0x508)).wrapping_add(0x10));
                        if (v6 != r8) {
                            let t47_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(v6), t47_);
                        } else {
                            v5 = (0xfffffffeu32 as u64);
                            let t49_ = (0i32 as u8); wr::<u8>((r8.wrapping_add(rdx)).wrapping_sub((1i32 as u64)), t49_);
                        }
                    } else {
                        v5 = (0xffffffffu32 as u64);
                    }
                } else {
                    if !v2 {
                        if ((v4 as i32) >= 0i32) {
                            v6 = rd::<u64>((fr.at(-0x508)).wrapping_add(0x10));
                            if (v6 == r8) {
                                let t51_ = (0i32 as u8); wr::<u8>((r8.wrapping_add(rdx)).wrapping_sub((1i32 as u64)), t51_);
                            } else {
                                let t53_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(v6), t53_);
                            }
                        } else {
                            let t55_ = (0i32 as u8); wr::<u8>(rdx, t55_);
                        }
                    }
                }
            } else {
                if ((r8 != (0i32 as u64)) || (v4 == (0i32 as u32))) {
                    v6 = rd::<u64>((fr.at(-0x508)).wrapping_add(0x10));
                    if (v6 != r8) {
                        let t57_ = (0i32 as u8); wr::<u8>(rdx.wrapping_add(v6), t57_);
                    } else {
                        if ((v5 as i32) >= 0i32) {
                            if (v5 > r8) {
                                v5 = (0xffffffffu32 as u64);
                            }
                        }
                    }
                } else {
                    v5 = (0xffffffffu32 as u64);
                }
            }
        }
        call!(0x1a58c5c, rd::<u64>((fr.at(-0x4c8)).wrapping_add(0x460)));
        let t59_ = (0i32 as u64); wr::<u64>((fr.at(-0x4c8)).wrapping_add(0x460), t59_);
        if (((rd::<u8>(fr.at(-0x4d0))) as i32) != 0i32) {
            v7 = (rd::<u64>(fr.at(-0x4e8))).wrapping_add((0x3a8i32 as u64));
            let t61_ = (rd::<u32>(v7) & 0xfffffffdu32); wr::<u32>(v7, t61_);
        }
        v1 = (((v5 as u32)) as u64);
    }
    return v1;
}
/// Formatted output into a bounded buffer (guarded by the stack cookie).
port!(0x1a34d58, format_checked_1a34d58(rcx: u64, rdx: u64, r8: u64, r9: u64, stack_28: u64, stack_30: u64) -> u64 {
    let result = format_checked_1a34d58_body(rcx, rdx, r8, r9, stack_28, stack_30);
    call!(0x1a22cd0, r64(img(0x2f91ab8))); // the cookie, as every way out checks it
    result
});

unsafe fn convert_text_1a3a718_body(rcx: u64) -> u64 {
    let fr = Frame::exact(0x58);
    let mut v5: u32 = 0;
    let mut v8: u32 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    if (((rd::<u8>(rcx.wrapping_add(0x54))) as i32) == 0i32) {
        v1 = ((rd::<u32>(rcx.wrapping_add(0x50))) as u64);
        v2 = rd::<u64>(rcx.wrapping_add(0x48));
        v3 = call!(0x1a3aaa0, rcx.wrapping_add(0x468), v2, v1, rcx.wrapping_add(0x28), rcx.wrapping_add(0x10));
    } else {
        v3 = ((rd::<u32>(rcx.wrapping_add(0x50))) as u64);
        if (((rd::<u32>(rcx.wrapping_add(0x50))) as i32) <= 0i32) {
            v1 = ((rd::<u32>(rcx.wrapping_add(0x50))) as u64);
            v2 = rd::<u64>(rcx.wrapping_add(0x48));
            v3 = call!(0x1a3aaa0, rcx.wrapping_add(0x468), v2, v1, rcx.wrapping_add(0x28), rcx.wrapping_add(0x10));
        } else {
            v4 = rd::<u64>(rcx.wrapping_add(0x48));
            if (rd::<u32>(rcx.wrapping_add(0x50)) == (0i32 as u32)) {
                return ((v3 & 0xffffffffffffff00u64) | (1i32 as u64));
            }
            v5 = (0i32 as u32);
            'l1: loop {
                'l2: {
                    v6 = ((rd::<u16>(v4)) as u64);
                    let t1_ = (0i32 as u32); wr::<u32>(fr.at(-0x28), t1_);
                    v4 = v4.wrapping_add(0x2);
                    v3 = call!(0x1a59020, fr.at(-0x28), fr.at(-0x24), 6i32, v6);
                    if ((v3 as u32) != (0i32 as u32)) {
                        let t3_ = 0xffffffffu32; wr::<u32>(rcx.wrapping_add(0x28), t3_);
                        break 'l1;
                    }
                    v7 = rd::<u32>(fr.at(-0x28));
                    if (v7 == (0i32 as u32)) {
                        let t5_ = 0xffffffffu32; wr::<u32>(rcx.wrapping_add(0x28), t5_);
                        return ((v3 & 0xffffffffffffff00u64) | (1i32 as u64));
                    }
                    v3 = call!(0x1a3aaa0, rcx.wrapping_add(0x468), fr.at(-0x24), v7, rcx.wrapping_add(0x28), rcx.wrapping_add(0x10));
                    v8 = v5.wrapping_add((1i32 as u32));
                    v5 = v8;
                }
                if !((v8 != rd::<u32>(rcx.wrapping_add(0x50)))) { break 'l1; }
            }
        }
    }
    return ((v3 & 0xffffffffffffff00u64) | (1i32 as u64));
}
/// Feeds the text of the record to the sink at +0x468 (guarded by the stack cookie).
port!(0x1a3a718, convert_text_1a3a718(rcx: u64) -> u64 {
    let result = convert_text_1a3a718_body(rcx);
    call!(0x1a22cd0, r64(img(0x2f91ab8))); // the cookie, as every way out checks it
    result
});

unsafe fn convert_text_1a3a7f0_body(rcx: u64) -> u64 {
    let fr = Frame::exact(0x58);
    let mut v5: u32 = 0;
    let mut v8: u32 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    if (((rd::<u8>(rcx.wrapping_add(0x54))) as i32) == 0i32) {
        v1 = ((rd::<u32>(rcx.wrapping_add(0x50))) as u64);
        v2 = rd::<u64>(rcx.wrapping_add(0x48));
        v3 = call!(0x1a3aaa0, rcx.wrapping_add(0x468), v2, v1, rcx.wrapping_add(0x28), rcx.wrapping_add(0x10));
    } else {
        v3 = ((rd::<u32>(rcx.wrapping_add(0x50))) as u64);
        if (((rd::<u32>(rcx.wrapping_add(0x50))) as i32) <= 0i32) {
            v1 = ((rd::<u32>(rcx.wrapping_add(0x50))) as u64);
            v2 = rd::<u64>(rcx.wrapping_add(0x48));
            v3 = call!(0x1a3aaa0, rcx.wrapping_add(0x468), v2, v1, rcx.wrapping_add(0x28), rcx.wrapping_add(0x10));
        } else {
            v4 = rd::<u64>(rcx.wrapping_add(0x48));
            if (rd::<u32>(rcx.wrapping_add(0x50)) == (0i32 as u32)) {
                return ((v3 & 0xffffffffffffff00u64) | (1i32 as u64));
            }
            v5 = (0i32 as u32);
            'l1: loop {
                'l2: {
                    v6 = ((rd::<u16>(v4)) as u64);
                    let t1_ = (0i32 as u32); wr::<u32>(fr.at(-0x28), t1_);
                    v4 = v4.wrapping_add(0x2);
                    v3 = call!(0x1a59020, fr.at(-0x28), fr.at(-0x24), 6i32, v6);
                    if ((v3 as u32) != (0i32 as u32)) {
                        let t3_ = 0xffffffffu32; wr::<u32>(rcx.wrapping_add(0x28), t3_);
                        break 'l1;
                    }
                    v7 = rd::<u32>(fr.at(-0x28));
                    if (v7 == (0i32 as u32)) {
                        let t5_ = 0xffffffffu32; wr::<u32>(rcx.wrapping_add(0x28), t5_);
                        return ((v3 & 0xffffffffffffff00u64) | (1i32 as u64));
                    }
                    v3 = call!(0x1a3aaa0, rcx.wrapping_add(0x468), fr.at(-0x24), v7, rcx.wrapping_add(0x28), rcx.wrapping_add(0x10));
                    v8 = v5.wrapping_add((1i32 as u32));
                    v5 = v8;
                }
                if !((v8 != rd::<u32>(rcx.wrapping_add(0x50)))) { break 'l1; }
            }
        }
    }
    return ((v3 & 0xffffffffffffff00u64) | (1i32 as u64));
}
/// The same for the second kind of text (guarded by the stack cookie).
port!(0x1a3a7f0, convert_text_1a3a7f0(rcx: u64) -> u64 {
    let result = convert_text_1a3a7f0_body(rcx);
    call!(0x1a22cd0, r64(img(0x2f91ab8))); // the cookie, as every way out checks it
    result
});

unsafe fn format_checked_1a47680_body(rcx: u64, rdx: u64, r8: u64, r9: u64, stack_28: u64, stack_30: u64) -> u64 {
    let fr = Frame::exact(0x118);
    let entry0 = rcx as u64;
    let entry1 = rdx as u64;
    let entry2 = r8 as u64;
    let entry3 = r9 as u64;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    if ((rdx == (0i32 as u64)) || (r9 == (0i32 as u64))) {
        let t1_ = (0x16i32 as u32); wr::<u32>(call!(0x1a420d0, entry0, entry1, entry2, entry3), t1_);
        call!(0x1a4a714);
        v1 = (0xffffffffu32 as u64);
    } else {
        v2 = call!(0x1a3ed90, rdx, r8);
        call!(0x1a33628, fr.at(-0xe0), rd::<u64>(fr.at(0x28)));
        let t3_ = (0i32 as u32); wr::<u32>((fr.at(-0xb8)).wrapping_add(0x30), t3_);
        let t5_ = v2.wrapping_add(rdx); wr::<u64>(fr.at(-0xf0), t5_);
        let t7_ = rdx; wr::<u64>(fr.at(-0xf8), t7_);
        let t9_ = rd::<u128>(fr.at(-0xf8)); wr::<u128>((fr.at(-0xb8)).wrapping_add(0x8), t9_);
        let t11_ = rcx; wr::<u64>(fr.at(-0xb8), t11_);
        let t13_ = rdx; wr::<u64>((fr.at(-0xb8)).wrapping_add(0x18), t13_);
        let t15_ = rcx; wr::<u64>((fr.at(-0xb8)).wrapping_add(0x20), t15_);
        let t17_ = r9; wr::<u64>((fr.at(-0xb8)).wrapping_add(0x28), t17_);
        call!(0x1a28750, fr.at(-0x64), 0i32, 0x20i32);
        let t19_ = (0i32 as u32); wr::<u32>((fr.at(-0xb8)).wrapping_add(0x34), t19_);
        let t21_ = (0i32 as u16); wr::<u16>((fr.at(-0xb8)).wrapping_add(0x38), t21_);
        let t23_ = (0i32 as u64); wr::<u64>((fr.at(-0xb8)).wrapping_add(0x40), t23_);
        let t27_ = { let t25_ = (0i32 as u32); let t26_ = (fr.at(-0xb8)).wrapping_add(0x50); wr::<u32>(t26_, t25_); t25_ }; wr::<u32>((fr.at(-0xb8)).wrapping_add(0x48), t27_);
        let t29_ = (0i32 as u64); wr::<u64>((fr.at(-0x64)).wrapping_add(0x34), t29_);
        let t31_ = fr.at(-0xd8); wr::<u64>((fr.at(-0x64)).wrapping_add(0x24), t31_);
        let t33_ = rd::<u64>(fr.at(0x30)); wr::<u64>((fr.at(-0x64)).wrapping_add(0x2c), t33_);
        let t37_ = { let t35_ = (0i32 as u8); let t36_ = (fr.at(-0xb8)).wrapping_add(0x4c); wr::<u8>(t36_, t35_); t35_ }; wr::<u8>((fr.at(-0xb8)).wrapping_add(0x3a), t37_);
        v1 = call!(0x1a46b38, fr.at(-0xb8));
        if (((rd::<u8>(fr.at(-0xc8))) as i32) != 0i32) {
            v3 = (rd::<u64>(fr.at(-0xe0))).wrapping_add((0x3a8i32 as u64));
            let t39_ = (rd::<u32>(v3) & 0xfffffffdu32); wr::<u32>(v3, t39_);
        }
    }
    return v1;
}
/// Formatted output through the sink at rcx (guarded by the stack cookie).
port!(0x1a47680, format_checked_1a47680(rcx: u64, rdx: u64, r8: u64, r9: u64, stack_28: u64, stack_30: u64) -> u64 {
    let result = format_checked_1a47680_body(rcx, rdx, r8, r9, stack_28, stack_30);
    call!(0x1a22cd0, r64(img(0x2f91ab8))); // the cookie, as every way out checks it
    result
});

/// Two calls on the list `out` with the member at +0x130 of the object `source` points at.
port!(0xc3d3f0, add_member_130_twice(source: u64, out: u64) -> u64 {
    call!(0xa22cc0, out, (r64(source) & !0x1f).wrapping_add(0x130));
    call!(0xa22c80, out, (r64(source) & !0x1f).wrapping_add(0x130))
});

/// Sets state 4 and lets go of everything: the entries of +0xf8, those of +0x168/+0x178 (0x128 bytes each) and two counters.
port!(0x11a0860, shut_down_11a0860(object: u64) -> u64 {
    w8(object + 0x13, 4);
    let mut k = 0u32;
    while k < r32(object + 0xf8) {
        call!(0x119d450, object, k);
        k += 1;
    }
    let mut count = r32(object + 0x168);
    if count != 0 {
        let mut k = 0u32;
        loop {
            let entry = (k as u64 * 0x128).wrapping_add(r64(object + 0x178));
            call!(0x11a5100, object, entry, r32(entry + 0x120) != 0);
            count = r32(object + 0x168);
            k += 1;
            if k >= count { break; }
        }
        if count != 0 { call!(0x11a6640, object + 0x168, 0u64, count as u64); }
    }
    call!(0x1380360, 0xbu32, r8(object + 0x12) as u32);
    call!(0x1380360, 0xcu32, r8(object + 0x12) as u32)
});

port!(0x15939e0, release_15939e0(object: u64) -> u64 {
    if r8(object + 0x58) & 1 == 0 && r32(object + 0x88) & 0x20 != 0 {
        callp!(r64(r64(object) + 0x70), object);
    }
    call!(0x15286d0, object)
});

/// Releases the three members at +0, +0xf0 and +0xe0.
port!(0x16f0e50, release_three(object: u64) -> u64 {
    call!(0x16e24d0, r64(object));
    call!(0x16e24d0, r64(object + 0xf0));
    call!(0x16e24d0, r64(object + 0xe0))
});

/// Asks the item of the ring at +0x140 that the cursor +0x60 points at about entry `index`, when it has that many.
port!(0xa26800, ring_item_query(object: u64, index: u8, out: u64) -> u64 {
    if object == 0 { return 0; }
    let ring = r64(object + 0x140) & !3;
    if ring == 0 { return 0; }
    let at = r8(ring + 0x60);
    if at >= r8(ring + 0x62) { return 0; }
    if r8(ring + 0x40 + (at >> 3) as u64) & (1 << (at & 7)) == 0 { return 0; }
    let item = r64(ring + at as u64 * 8 + 0x68);
    if item == 0 || index >= r8(item + 0x98) { return 0; }
    call!(0xb93e60, item, index, out)
});

port!(0xb93780, f_b93780(rcx: u64, rdx: u8) -> u64 {
    let fr = Frame::exact(0x48);
    let mut v4: u32 = 0;
    let mut v3: u64 = 0;
    let mut v1: u8 = 0;
    let mut v2: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    v1 = rd::<u8>(rcx.wrapping_add(0x60));
    v2 = (((v1 as u64) & 0xffffffffffffff00u64) | ((((((v1 as i32)).wrapping_shr(6)) as u8)) as u64));
    if ((((((((v1 as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) {
        v3 = (0i32 as u64);
    } else {
        v3 = call!(0x63f2d0, rcx.wrapping_add(0x40));
        v2 = v3;
    }
    if (v3 == (0i32 as u64)) {
        v4 = (0i32 as u32);
    } else {
        v5 = call!(0x979030);
        v2 = ((rd::<u32>(rcx.wrapping_add(0xa4))) as u64);
        v6 = ((((rd::<u32>(((rd::<u64>(v5) & 0xffffffffffffffe0u64)).wrapping_add((0x2c00i32 as u64)))) as i32)) as u64);
        if ((rd::<u32>(rcx.wrapping_add(0xa4)) != (0i32 as u32)) && (rd::<u32>(rcx.wrapping_add(0xa4)) != rd::<u32>(v3.wrapping_add((0x98i32 as u64))))) {
            v7 = rd::<u32>(img(0x3366118));
            v8 = v3.wrapping_add((0x60i32 as u64));
            let t3_ = { let t1_ = (0i32 as u32); let t2_ = (fr.at(0x8)).wrapping_add(0x4); wr::<u32>(t2_, t1_); t1_ }; wr::<u32>(fr.at(0x8), t3_);
            'l1: {
                match v7 {
                    0u32 => {
                        call!(0x3156a0, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    1u32 => {
                        call!(0x315750, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    2u32 => {
                        call!(0x315800, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    3u32 => {
                        call!(0x3158b0, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    4u32 => {
                        call!(0x315960, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    5u32 => {
                        call!(0x315a10, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    6u32 => {
                        call!(0x315ac0, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    7u32 => {
                        call!(0x315b70, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    8u32 => {
                        call!(0x315c20, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    9u32 => {
                        call!(0x315cd0, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    10u32 => {
                        call!(0x315d80, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    11u32 => {
                        call!(0x315e20, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    12u32 => {
                        call!(0x315ed0, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    13u32 => {
                        call!(0x315f80, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    14u32 => {
                        call!(0x316030, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    15u32 => {
                        call!(0x3160e0, fr.at(0x8), v8, img(0x0));
                        break 'l1;
                    }
                    _ => {
                        break 'l1;
                    }
                }
            }
            v9 = call!(0x63df00, rcx.wrapping_add(0x48), fr.at(0x18));
            v10 = (((((rd::<u32>(v9.wrapping_add(0x4))).wrapping_sub(rd::<u32>((fr.at(0x8)).wrapping_add(0x4)))) as i32)) as u64);
            v11 = (((((rd::<u32>(v9)).wrapping_sub(rd::<u32>(fr.at(0x8)))) as i32)) as u64);
            v2 = v6.wrapping_mul(v6);
            if ((v11.wrapping_mul(v11)).wrapping_add(v10.wrapping_mul(v10)) >= v2) {
                let t5_ = (((((rd::<u8>(rcx.wrapping_add(0x21))) as i32) | 0x10i32)) as u8); wr::<u8>(rcx.wrapping_add(0x21), t5_);
            }
        }
        v4 = rd::<u32>(v3.wrapping_add((0x98i32 as u64)));
    }
    let t7_ = v4; wr::<u32>(rcx.wrapping_add(0xa4), t7_);
    // tail jump: rcx + 0x30 takes the flag that came in
    return call!(0x202b970, rcx.wrapping_add(0x30), rdx as u64);
});

/// Files the pose pair (`current`, `previous` 4x4) with its weights under `key` in the set: updates the record that has the
/// key, else makes one from the pool. Then the set is refreshed (0x1a9a480).
port!(0x1aa9650, pose_set_put(set: u64, key: u64, current: u64, previous: u64, a: f32, b: f32, flag_1: u8, flag_2: u8, weight: f32) {
    let none = call!(0x634720, key);
    let wanted = if none as u8 != 0 || r64(key) == r64(img(0x3b5b130)) { img(0x3b5ae58) } else { key };
    let inline = r32(set + 8);
    let total = r32(set + 0x20).wrapping_add(inline);
    let slot_of = |k: u32| if k < inline { set + 0x10 + k as u64 * 8 } else { r64(set + 0x30).wrapping_add((k - inline) as u64 * 8) };
    let mut record = 0u64;
    let mut found = false;
    let mut k = 0u32;
    // what r8 holds at the call of 0x4b7730: the matrix until the search writes its index there
    let mut third = current;
    if total != 0 {
        let name = r64(wanted);
        while k < total {
            third = k as u64;
            if r64(r64(slot_of(k))) == name { found = k != u32::MAX; break; }
            k += 1;
        }
    }
    let f = Frame::exact(0x38);
    let copy = |to: u64, from: u64| { w128(to, r128(from)); };
    if !found {
        let node = call!(0x4b7730, img(0x2f99730), k as u64, third);
        record = if node != 0 { node + 4 } else { 0 };
        w64(f.at(8), record);
        w64(record, 0);
        call!(0x634460, record, wanted);
        wr::<f32>(record + 8, weight);
        w16(record + 0xc, 0xff);
    } else {
        record = r64(slot_of(k));
        wr::<f32>(record + 8, weight);
    }
    for k in 0..4 { copy(record + 0x10 + k * 16, current + k * 16); }
    for k in 0..4 { copy(record + 0x50 + k * 16, current + k * 16); }
    for k in 0..4 { copy(record + 0x90 + k * 16, previous + k * 16); }
    w8(record + 0xd0, 0);
    w8(record + 0xd1, flag_2);
    w8(record + 0xd2, flag_1);
    wr::<f32>(record + 0xdc, a);
    w64(record + 0xd4, 0);
    w32(record + 0xe4, 0);
    if !found { w32(record + 0xec, 0x3f80_0000); }
    wr::<f32>(record + 0xe0, b);
    wr::<f32>(record + 0xe8, rd::<f32>(img(0x263ffc8)) / b);
    if !found { call!(0x1a9ccc0, set, f.at(8)); }
    drop(f);
    call!(0x1a9a480, set);
});

/// Takes every pending entry out of the list, moves the list's tail on and finishes the queue at +8.
port!(0x1ac1110, drain_pending(object: u64) {
    let f = Frame::exact(0x28);
    let mut entry = call!(0x1f1eb80, object);
    while entry != 0 {
        call!(0x1bd9d40, entry);
        call!(0x1f1eb90, object, entry);
        entry = call!(0x1f1eb80, object);
    }
    w64(f.at(8), r64(object + 0x38));
    call!(0x3054f0, object + 8, f.at(8));
    w64(object + 0x38, r64(f.at(8)));
    call!(0x305200, object + 8);
});

/// Gathers position and facing from the unit (virtuals 0x4c0, 0x4b8) and hands them to its owner's handler.
port!(0x1c0fc20, send_pose(unit: u64) -> u64 {
    let f = Frame::exact(0x48);
    let out = f.at(-0x28);
    callp!(r64(r64(unit) + 0x4c0), unit, out, 3u32);
    let facing = callp!(f32; r64(r64(unit) + 0x4b8), unit);
    let owner = call!(0x1ac2dc0, r64(unit + 0x28));
    call!(0x1c13700, owner, r32(unit + 0x458), out, facing)
});

/// Whether both sets hold the same record (or neither holds one) under `r8`, compared by 0x1a94b90.
port!(0x1bef140, same_keyed_record_1bef140(rcx: u64, rdx: u64, r8: u64) -> u64 {
    let fr = Frame::exact(0x28);
    let mut v5: u32 = 0;
    let mut v2: u64 = 0;
    let mut v12: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    let mut v8: u64 = 0;
    let mut v15: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v1: u8 = 0;
    let mut v3: u32 = 0;
    let mut v4: u32 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v11: u32 = 0;
    let mut v13: u64 = 0;
    let mut v14: u32 = 0;
    let mut v16: u32 = 0;
    let mut v17: u32 = 0;
    let mut v20: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u128 = 0;
    let mut v23: u32 = 0;
    let mut v24: u32 = 0;
    let mut v27: u128 = 0;
    let mut v28: u128 = 0;
    let mut v29: u128 = 0;
    let mut v30: u32 = 0;
    let mut v31: u128 = 0;
    let mut v32: u32 = 0;
    let mut v33: u128 = 0;
    let mut v34: u32 = 0;
    v1 = ((call!(0x634720, r8)) as u8);
    if ((v1 as i32) != 0i32) {
        v2 = img(0x3b5ae58);
    } else {
        v2 = (if (rd::<u64>(r8) != rd::<u64>(img(0x3b5b130))) { r8 } else { img(0x3b5ae58) });
    }
    v3 = rd::<u32>(rcx.wrapping_add(0x8));
    v4 = (rd::<u32>(rcx.wrapping_add(0x20))).wrapping_add(v3);
    if (v4 == (0i32 as u32)) {
        v5 = 0xffffffffu32;
    } else {
        v6 = rd::<u64>(v2);
        v5 = (0i32 as u32);
        'l1: loop {
            v7 = v5;
            if (v7 >= v3) {
                v8 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((((v7.wrapping_sub(v3)) as u64)).wrapping_mul((8i32 as u64)));
            } else {
                v8 = rcx.wrapping_add((((v7 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
            }
            if (rd::<u64>(rd::<u64>(v8)) == v6) {
                break 'l1;
            }
            v5 = v7.wrapping_add((1i32 as u32));
            if (v7.wrapping_add((1i32 as u32)) >= v4) {
                v5 = 0xffffffffu32;
                break 'l1;
            }
        }
    }
    v9 = rd::<u32>(rdx.wrapping_add(0x8));
    v10 = ((rd::<u32>(rdx.wrapping_add(0x20))) as u64);
    v11 = ((((v9 as u64)).wrapping_add(v10)) as u32);
    if (v11 == (0i32 as u32)) {
        v12 = (0xffffffffu32 as u64);
    } else {
        v13 = rd::<u64>(v2);
        v12 = (0i32 as u64);
        'l2: loop {
            v14 = (v12 as u32);
            if (v14 >= v9) {
                v15 = (rd::<u64>(rdx.wrapping_add(0x30))).wrapping_add((((v14.wrapping_sub(v9)) as u64)).wrapping_mul((8i32 as u64)));
            } else {
                v15 = rdx.wrapping_add((((v14 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
            }
            v10 = rd::<u64>(v15);
            if (rd::<u64>(v10) == v13) {
                break 'l2;
            }
            v12 = ((v14.wrapping_add((1i32 as u32))) as u64);
            if (v14.wrapping_add((1i32 as u32)) >= v11) {
                v12 = (0xffffffffu32 as u64);
                break 'l2;
            }
        }
    }
    v16 = v5;
    if (v16 == 0xffffffffu32) {
        if ((v12 as u32) != v16) {
            return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
        }
        return ((v10 & 0xffffffffffffff00u64) | (1i32 as u64));
    }
    v17 = (v12 as u32);
    if (v17 == 0xffffffffu32) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    if (v17 >= v9) {
        v18 = (rd::<u64>(rdx.wrapping_add(0x30))).wrapping_add((((v17.wrapping_sub(v9)) as u64)).wrapping_mul((8i32 as u64)));
    } else {
        v18 = rdx.wrapping_add((v12.wrapping_add((2i32 as u64))).wrapping_mul(8));
    }
    if (v16 >= v3) {
        v19 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((((v16.wrapping_sub(v3)) as u64)).wrapping_mul((8i32 as u64)));
    } else {
        v19 = rcx.wrapping_add((((v16 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
    }
    v20 = rd::<u64>(v18);
    v21 = rd::<u64>(v19);
    v10 = rd::<u64>(v20);
    if (rd::<u64>(v21) != v10) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v10 = ((rd::<u8>(v20.wrapping_add((0x35i32 as u64)))) as u64);
    if (((rd::<u8>(v21.wrapping_add((0x35i32 as u64)))) as i32) != ((rd::<u8>(v20.wrapping_add((0x35i32 as u64)))) as i32)) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v22 = ((rd::<u32>(v21.wrapping_add(0x44))) as u128);
    v23 = h::ucomiss(v22, rd::<u32>(v20.wrapping_add((0x44i32 as u64))));
    if h::cond_ne(v23) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v24 = h::ucomiss(v22, (0i32 as u32));
    if h::cond_ne(v24) {
        v25 = v20.wrapping_add((0x28i32 as u64));
        v26 = v21.wrapping_add(0x28);
    } else {
        v25 = v20.wrapping_add((0x1ci32 as u64));
        v26 = v21.wrapping_add(0x1c);
    }
    // tail jump: the comparison of the two records from the chosen part on
    return call!(0x1a94b90, v26, v25);
});

/// Whether both sets hold the same record (or neither holds one) under `r8`, compared by 0x1becc50.
port!(0x1bef2e0, same_keyed_record_1bef2e0(rcx: u64, rdx: u64, r8: u64) -> u64 {
    let fr = Frame::exact(0x28);
    let mut v5: u32 = 0;
    let mut v2: u64 = 0;
    let mut v12: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    let mut v8: u64 = 0;
    let mut v15: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v1: u8 = 0;
    let mut v3: u32 = 0;
    let mut v4: u32 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v11: u32 = 0;
    let mut v13: u64 = 0;
    let mut v14: u32 = 0;
    let mut v16: u32 = 0;
    let mut v17: u32 = 0;
    let mut v20: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u128 = 0;
    let mut v23: u32 = 0;
    let mut v24: u32 = 0;
    let mut v27: u128 = 0;
    let mut v28: u128 = 0;
    let mut v29: u128 = 0;
    let mut v30: u32 = 0;
    let mut v31: u128 = 0;
    let mut v32: u32 = 0;
    let mut v33: u128 = 0;
    let mut v34: u32 = 0;
    let mut v35: u128 = 0;
    let mut v36: u32 = 0;
    let mut v37: u128 = 0;
    let mut v38: u32 = 0;
    let mut v39: u128 = 0;
    let mut v40: u32 = 0;
    v1 = ((call!(0x634720, r8)) as u8);
    if ((v1 as i32) != 0i32) {
        v2 = img(0x3b5ae58);
    } else {
        v2 = (if (rd::<u64>(r8) != rd::<u64>(img(0x3b5b130))) { r8 } else { img(0x3b5ae58) });
    }
    v3 = rd::<u32>(rcx.wrapping_add(0x8));
    v4 = (rd::<u32>(rcx.wrapping_add(0x20))).wrapping_add(v3);
    if (v4 == (0i32 as u32)) {
        v5 = 0xffffffffu32;
    } else {
        v6 = rd::<u64>(v2);
        v5 = (0i32 as u32);
        'l1: loop {
            v7 = v5;
            if (v7 >= v3) {
                v8 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((((v7.wrapping_sub(v3)) as u64)).wrapping_mul((8i32 as u64)));
            } else {
                v8 = rcx.wrapping_add((((v7 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
            }
            if (rd::<u64>(rd::<u64>(v8)) == v6) {
                break 'l1;
            }
            v5 = v7.wrapping_add((1i32 as u32));
            if (v7.wrapping_add((1i32 as u32)) >= v4) {
                v5 = 0xffffffffu32;
                break 'l1;
            }
        }
    }
    v9 = rd::<u32>(rdx.wrapping_add(0x8));
    v10 = ((rd::<u32>(rdx.wrapping_add(0x20))) as u64);
    v11 = ((((v9 as u64)).wrapping_add(v10)) as u32);
    if (v11 == (0i32 as u32)) {
        v12 = (0xffffffffu32 as u64);
    } else {
        v13 = rd::<u64>(v2);
        v12 = (0i32 as u64);
        'l2: loop {
            v14 = (v12 as u32);
            if (v14 >= v9) {
                v15 = (rd::<u64>(rdx.wrapping_add(0x30))).wrapping_add((((v14.wrapping_sub(v9)) as u64)).wrapping_mul((8i32 as u64)));
            } else {
                v15 = rdx.wrapping_add((((v14 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
            }
            v10 = rd::<u64>(v15);
            if (rd::<u64>(v10) == v13) {
                break 'l2;
            }
            v12 = ((v14.wrapping_add((1i32 as u32))) as u64);
            if (v14.wrapping_add((1i32 as u32)) >= v11) {
                v12 = (0xffffffffu32 as u64);
                break 'l2;
            }
        }
    }
    v16 = v5;
    if (v16 == 0xffffffffu32) {
        if ((v12 as u32) != v16) {
            return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
        }
        return ((v10 & 0xffffffffffffff00u64) | (1i32 as u64));
    }
    v17 = (v12 as u32);
    if (v17 == 0xffffffffu32) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    if (v17 >= v9) {
        v18 = (rd::<u64>(rdx.wrapping_add(0x30))).wrapping_add((((v17.wrapping_sub(v9)) as u64)).wrapping_mul((8i32 as u64)));
    } else {
        v18 = rdx.wrapping_add((v12.wrapping_add((2i32 as u64))).wrapping_mul(8));
    }
    if (v16 >= v3) {
        v19 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((((v16.wrapping_sub(v3)) as u64)).wrapping_mul((8i32 as u64)));
    } else {
        v19 = rcx.wrapping_add((((v16 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
    }
    v20 = rd::<u64>(v18);
    v21 = rd::<u64>(v19);
    v10 = rd::<u64>(v20);
    if (rd::<u64>(v21) != v10) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v10 = ((rd::<u8>(v20.wrapping_add((0x59i32 as u64)))) as u64);
    if (((rd::<u8>(v21.wrapping_add((0x59i32 as u64)))) as i32) != ((rd::<u8>(v20.wrapping_add((0x59i32 as u64)))) as i32)) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v22 = ((rd::<u32>(v21.wrapping_add(0x68))) as u128);
    v23 = h::ucomiss(v22, rd::<u32>(v20.wrapping_add((0x68i32 as u64))));
    if h::cond_ne(v23) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v24 = h::ucomiss(v22, (0i32 as u32));
    if h::cond_ne(v24) {
        v25 = v20.wrapping_add((0x40i32 as u64));
        v26 = v21.wrapping_add(0x40);
    } else {
        v25 = v20.wrapping_add((0x28i32 as u64));
        v26 = v21.wrapping_add(0x28);
    }
    // tail jump: the comparison of the two records from the chosen part on
    return call!(0x1becc50, v26, v25);
});

/// Whether both sets hold the same record (or neither holds one) under `r8`, compared by 0x1286070.
port!(0x1beef90, same_keyed_record_1beef90(rcx: u64, rdx: u64, r8: u64) -> u64 {
    let fr = Frame::exact(0x28);
    let mut v5: u32 = 0;
    let mut v2: u64 = 0;
    let mut v12: u64 = 0;
    let mut v25: u64 = 0;
    let mut v26: u64 = 0;
    let mut v8: u64 = 0;
    let mut v15: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v1: u8 = 0;
    let mut v3: u32 = 0;
    let mut v4: u32 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v11: u32 = 0;
    let mut v13: u64 = 0;
    let mut v14: u32 = 0;
    let mut v16: u32 = 0;
    let mut v17: u32 = 0;
    let mut v20: u64 = 0;
    let mut v21: u64 = 0;
    let mut v22: u128 = 0;
    let mut v23: u32 = 0;
    let mut v24: u32 = 0;
    let mut v27: u128 = 0;
    let mut v28: u128 = 0;
    let mut v29: u128 = 0;
    let mut v30: u32 = 0;
    let mut v31: u128 = 0;
    let mut v32: u32 = 0;
    let mut v33: u128 = 0;
    let mut v34: u32 = 0;
    let mut v35: u128 = 0;
    let mut v36: u32 = 0;
    let mut v37: u128 = 0;
    let mut v38: u32 = 0;
    let mut v39: u128 = 0;
    let mut v40: u32 = 0;
    let mut v41: u128 = 0;
    let mut v42: u32 = 0;
    let mut v43: u128 = 0;
    let mut v44: u32 = 0;
    let mut v45: u128 = 0;
    let mut v46: u32 = 0;
    let mut v47: u128 = 0;
    let mut v48: u32 = 0;
    let mut v49: u128 = 0;
    let mut v50: u32 = 0;
    let mut v51: u128 = 0;
    let mut v52: u32 = 0;
    let mut v53: u128 = 0;
    let mut v54: u32 = 0;
    let mut v55: u128 = 0;
    let mut v56: u32 = 0;
    let mut v57: u128 = 0;
    let mut v58: u32 = 0;
    let mut v59: u128 = 0;
    let mut v60: u32 = 0;
    v1 = ((call!(0x634720, r8)) as u8);
    if ((v1 as i32) != 0i32) {
        v2 = img(0x3b5ae58);
    } else {
        v2 = (if (rd::<u64>(r8) != rd::<u64>(img(0x3b5b130))) { r8 } else { img(0x3b5ae58) });
    }
    v3 = rd::<u32>(rcx.wrapping_add(0x8));
    v4 = (rd::<u32>(rcx.wrapping_add(0x20))).wrapping_add(v3);
    if (v4 == (0i32 as u32)) {
        v5 = 0xffffffffu32;
    } else {
        v6 = rd::<u64>(v2);
        v5 = (0i32 as u32);
        'l1: loop {
            v7 = v5;
            if (v7 >= v3) {
                v8 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((((v7.wrapping_sub(v3)) as u64)).wrapping_mul((8i32 as u64)));
            } else {
                v8 = rcx.wrapping_add((((v7 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
            }
            if (rd::<u64>(rd::<u64>(v8)) == v6) {
                break 'l1;
            }
            v5 = v7.wrapping_add((1i32 as u32));
            if (v7.wrapping_add((1i32 as u32)) >= v4) {
                v5 = 0xffffffffu32;
                break 'l1;
            }
        }
    }
    v9 = rd::<u32>(rdx.wrapping_add(0x8));
    v10 = ((rd::<u32>(rdx.wrapping_add(0x20))) as u64);
    v11 = ((((v9 as u64)).wrapping_add(v10)) as u32);
    if (v11 == (0i32 as u32)) {
        v12 = (0xffffffffu32 as u64);
    } else {
        v13 = rd::<u64>(v2);
        v12 = (0i32 as u64);
        'l2: loop {
            v14 = (v12 as u32);
            if (v14 >= v9) {
                v15 = (rd::<u64>(rdx.wrapping_add(0x30))).wrapping_add((((v14.wrapping_sub(v9)) as u64)).wrapping_mul((8i32 as u64)));
            } else {
                v15 = rdx.wrapping_add((((v14 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
            }
            v10 = rd::<u64>(v15);
            if (rd::<u64>(v10) == v13) {
                break 'l2;
            }
            v12 = ((v14.wrapping_add((1i32 as u32))) as u64);
            if (v14.wrapping_add((1i32 as u32)) >= v11) {
                v12 = (0xffffffffu32 as u64);
                break 'l2;
            }
        }
    }
    v16 = v5;
    if (v16 == 0xffffffffu32) {
        if ((v12 as u32) != v16) {
            return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
        }
        return ((v10 & 0xffffffffffffff00u64) | (1i32 as u64));
    }
    v17 = (v12 as u32);
    if (v17 == 0xffffffffu32) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    if (v17 >= v9) {
        v18 = (rd::<u64>(rdx.wrapping_add(0x30))).wrapping_add((((v17.wrapping_sub(v9)) as u64)).wrapping_mul((8i32 as u64)));
    } else {
        v18 = rdx.wrapping_add((v12.wrapping_add((2i32 as u64))).wrapping_mul(8));
    }
    if (v16 >= v3) {
        v19 = (rd::<u64>(rcx.wrapping_add(0x30))).wrapping_add((((v16.wrapping_sub(v3)) as u64)).wrapping_mul((8i32 as u64)));
    } else {
        v19 = rcx.wrapping_add((((v16 as u64)).wrapping_add((2i32 as u64))).wrapping_mul(8));
    }
    v20 = rd::<u64>(v18);
    v21 = rd::<u64>(v19);
    v10 = rd::<u64>(v20);
    if (rd::<u64>(v21) != v10) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v10 = ((rd::<u8>(v20.wrapping_add((0xd1i32 as u64)))) as u64);
    if (((rd::<u8>(v21.wrapping_add((0xd1i32 as u64)))) as i32) != ((rd::<u8>(v20.wrapping_add((0xd1i32 as u64)))) as i32)) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v22 = ((rd::<u32>(v21.wrapping_add(0xe0))) as u128);
    v23 = h::ucomiss(v22, rd::<u32>(v20.wrapping_add((0xe0i32 as u64))));
    if h::cond_ne(v23) {
        return ((v10 & 0xffffffffffffff00u64) | (0i32 as u64));
    }
    v24 = h::ucomiss(v22, (0i32 as u32));
    if h::cond_ne(v24) {
        v25 = v20.wrapping_add((0x90i32 as u64));
        v26 = v21.wrapping_add(0x90);
    } else {
        v25 = v20.wrapping_add((0x50i32 as u64));
        v26 = v21.wrapping_add(0x50);
    }
    // tail jump: the comparison of the two records from the chosen part on
    return call!(0x1286070, v26, v25);
});

/// Routes the event by its kind to the virtual handler for it; the rest goes to 0x1f5ee70. r9 is left holding the
/// switch target.
port!(0x1f74ec0, f_1f74ec0(rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let fr = Frame::new(0x30);
    let entry3 = r9 as u64;
    let mut v1: u32 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    v1 = (rd::<u32>(rdx)).wrapping_sub((2i32 as u32));
    if (v1 > (0x64i32 as u32)) {
        return call!(0x1f5ee70, rcx, rdx, r8, entry3);
    }
    v2 = (((rd::<u32>(((((rd::<u8>(((((v1 as i32)) as u64)).wrapping_add(img(0x1f75138)))) as u64)).wrapping_mul((4i32 as u64))).wrapping_add(img(0x1f750f0)))) as u64)).wrapping_add(img(0x0));
    'l1: {
        match v1 {
            60u32 => {
                v3 = rd::<u64>(rcx.wrapping_add(0x88));
                if (v3 == (0i32 as u64)) {
                    return call!(0x1f5ee70, rcx, rdx, r8, v2);
                }
                callp!(u64; rd::<u64>((rd::<u64>(v3)).wrapping_add((0x10i32 as u64))), v3, rdx, r8, v2);
                return call!(0x1f5ee70, rcx, rdx, r8, v2);
            }
            1u32 | 2u32 | 4u32 | 6u32..=9u32 | 12u32..=14u32 | 17u32..=47u32 | 49u32..=59u32 | 61u32 | 62u32 | 64u32..=70u32 | 72u32 | 74u32..=80u32 | 82u32..=87u32 | 89u32..=92u32 | 95u32..=99u32 => {
                return call!(0x1f5ee70, rcx, rdx, r8, v2);
            }
            10u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2a0i32 as u64))), rcx, rdx, r8, v2);
            }
            11u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2a8i32 as u64))), rcx, rdx, r8, v2);
            }
            63u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2b0i32 as u64))), rcx, rdx, r8, v2);
            }
            71u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2b8i32 as u64))), rcx, rdx, r8, v2);
            }
            73u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2c0i32 as u64))), rcx, rdx, r8, v2);
            }
            5u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2c8i32 as u64))), rcx, rdx, r8, v2);
            }
            15u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2d0i32 as u64))), rcx, rdx, r8, v2);
            }
            88u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2f8i32 as u64))), rcx, rdx, r8, v2);
            }
            81u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2e0i32 as u64))), rcx, rdx, r8, v2);
            }
            16u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2d8i32 as u64))), rcx, rdx, r8, v2);
            }
            3u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2e8i32 as u64))), rcx, rdx, r8, v2);
            }
            0u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x2f0i32 as u64))), rcx, rdx, r8, v2);
            }
            93u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x300i32 as u64))), rcx, rdx, r8, v2);
            }
            94u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x308i32 as u64))), rcx, rdx, r8, v2);
            }
            48u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x310i32 as u64))), rcx, rdx, r8, v2);
            }
            100u32 => {
                return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x318i32 as u64))), rcx, rdx, r8, v2);
            }
            _ => {}
        }
    }
    unreachable!()
});

/// Routes the event by its kind; unlisted kinds go to the parent handler 0x1f69cb0.
port!(0x1f8a5a0, f_1f8a5a0(rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let fr = Frame::new(0x40);
    let mut v2: u64 = 0;
    let mut v1: u32 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u32 = 0;
    v1 = (rd::<u32>(rdx)).wrapping_sub((0xbi32 as u32));
    if (v1 > (0x45i32 as u32)) {
        v2 = r9;
    } else {
        v2 = (((rd::<u32>(((((rd::<u8>(((((v1 as i32)) as u64)).wrapping_add(img(0x1f8a77c)))) as u64)).wrapping_mul((4i32 as u64))).wrapping_add(img(0x1f8a760)))) as u64)).wrapping_add(img(0x0));
        'l1: {
            match v1 {
                3u32 => {
                    return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x288i32 as u64))), rcx, rdx, r8, v2);
                }
                0u32 => {
                    return callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x280i32 as u64))), rcx, rdx, r8, v2);
                }
                47u32 => {
                    return call!(0x1f8a4a0, rcx, rdx, r8, v2);
                }
                69u32 => {
                    v3 = rd::<u64>(rcx.wrapping_add(0x1b8));
                    if ((v3 == (0i32 as u64)) || (((rd::<u32>(v3.wrapping_add(0x1c))).wrapping_shr(3) & (1i32 as u32)) == (0i32 as u32))) {
                        return (0i32 as u64);
                    }
                    v4 = call!(0x1f31b50, rd::<u64>(rcx.wrapping_add(0x8)), 0x31i32, rcx, v2);
                    v5 = rd::<u64>(v4);
                    let t1_ = rd::<u128>(rdx.wrapping_add(0x28)); wr::<u128>(v4.wrapping_add(0xd0), t1_);
                    let t3_ = rd::<u128>(rdx.wrapping_add(0x38)); wr::<u128>(v4.wrapping_add(0xe0), t3_);
                    callp!(u64; rd::<u64>(v5.wrapping_add(0x98)), v4, v5);
                    callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x200i32 as u64))), rcx, v4, r8, 0i32, 0i32, 1i32);
                    call!(0x1f8afe0, rcx);
                    call!(0x1f2ab00, rdx.wrapping_add(0x10), rcx.wrapping_add(0x20));
                    call!(0x1f2ab00, rdx.wrapping_add(0x10), v4.wrapping_add(0x20));
                    return (0x100i32 as u64);
                }
                40u32 => {
                    return call!(0x1f8a870, rcx, rdx, r8, v2);
                }
                48u32 => {
                    if (rd::<u64>(rcx.wrapping_add(0x1b8)) == (0i32 as u64)) {
                        return (0i32 as u64);
                    }
                    call!(0x1f8afe0, rcx, rdx, r8, v2);
                    call!(0x1f2ab00, rdx.wrapping_add(0x10), rcx.wrapping_add(0x20));
                    return (0x2000i32 as u64);
                }
                1u32 | 2u32 | 4u32..=39u32 | 41u32..=46u32 | 49u32..=68u32 => {
                    break 'l1;
                }
                _ => {}
            }
        }
    }
    // tail jump: every other kind
    return call!(0x1f69cb0, rcx, rdx);
});

/// Decides the two visibility flags of the actor from its state and applies them.
port!(0x1c7df20, f_1c7df20(rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let fr = Frame::exact(0x38);
    let entry0 = rcx as u64;
    let entry1 = rdx as u64;
    let entry2 = r8 as u64;
    let entry3 = r9 as u64;
    let mut v7: u8 = 0;
    let mut v8: u64 = 0;
    let mut v1: u8 = 0;
    let mut v2: u8 = 0;
    let mut v3: u64 = 0;
    let mut v4: u32 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u32 = 0;
    let mut v13: u64 = 0;
    let mut v14: u64 = 0;
    let mut v15: u8 = 0;
    let mut v16: u64 = 0;
    let mut v17: u8 = 0;
    let mut v18: u8 = 0;
    let mut v19: u8 = 0;
    let mut v20: u64 = 0;
    if (((((callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0xe8i32 as u64))), entry0, entry1, entry2, entry3)) as u8)) as i32) == 0i32) {
        if (rd::<u32>(rcx.wrapping_add(0x70)) != (3i32 as u32)) {
            if (((((call!(0x1a9d5e0, rcx, 0xci32)) as u8)) as i32) == 0i32) {
                v1 = rd::<u8>(rcx.wrapping_add(0x330));
                let t1_ = (0x10i32 as u64); wr::<u64>(fr.at(0x20), t1_);
                let t3_ = ((((v1 as i32) & 0x1fi32)) as u8); wr::<u8>(fr.at(0x8), t3_);
                call!(0x2029450, fr.at(0x20), rd::<u64>((rd::<u64>(((rd::<u64>(rcx.wrapping_add(0x330)) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add((((((v1 as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64)))), fr.at(0x8), 0i32);
                if ((rd::<u64>(fr.at(0x20)) & 0xffffffffffffffe0u64) == (0i32 as u64)) {
                    v2 = ((callp!(u64; rd::<u64>((rd::<u64>(rcx)).wrapping_add((0x5f0i32 as u64))), rcx)) as u8);
                    v3 = rd::<u64>(rcx);
                    if ((v2 as i32) == 0i32) {
                        v4 = ((callp!(u64; rd::<u64>(v3.wrapping_add(0xf0)), rcx, rdx, v3)) as u32);
                        v5 = rd::<u64>(rcx);
                        v6 = callp!(u64; rd::<u64>(v5.wrapping_add(0xf0)), rcx, r8, v5);
                        if ((v4.wrapping_sub((2i32 as u32)) <= (1i32 as u32)) || (((v6.wrapping_sub((2i32 as u64))) as u32) <= (1i32 as u32))) {
                            v7 = (1i32 as u8);
                        } else {
                            v7 = (0i32 as u8);
                        }
                        if ((v4 != (3i32 as u32)) || ((v6 as u32) != v4)) {
                            v8 = (((v4 as u64) & 0xffffffffffffff00u64) | (0i32 as u64));
                        } else {
                            v8 = (((v4 as u64) & 0xffffffffffffff00u64) | (1i32 as u64));
                        }
                    } else {
                        v8 = ((((callp!(u64; rd::<u64>(v3.wrapping_add(0x5f8)), rcx)) as u8)) as u64);
                        v7 = (v8 as u8);
                    }
                } else {
                    v9 = call!(0x1aae5d0, rcx, rdx, fr.at(0x20), (rd::<u32>(img(0x32c1ce4))).wrapping_add((rd::<u32>(img(0x34e4ea0))).wrapping_sub((0x18ea224i32 as u32))));
                    v7 = (((((v9.wrapping_sub((2i32 as u64))) as u32) <= (1i32 as u32))) as u8);
                    v8 = ((((v9 as u32) == (3i32 as u32))) as u64);
                }
                v10 = rd::<u64>(fr.at(0x20));
                if (v10 >= (0x20i32 as u64)) {
                    v11 = ((v10 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                    v12 = rd::<u32>(v11);
                    let t5_ = v12.wrapping_sub((0x100i32 as u32)); wr::<u32>(v11, t5_);
                    if (v12 == (0x100i32 as u32)) {
                        call!(0x16046d0, (v10 & 0xffffffffffffffe0u64));
                    }
                }
            } else {
                v13 = rd::<u64>(rcx.wrapping_add(0x2f0));
                if (v13 == (0i32 as u64)) {
                    v7 = (1i32 as u8);
                    v8 = (0i32 as u64);
                } else {
                    v14 = rd::<u64>(v13.wrapping_add(0x60));
                    if (v14 == (0i32 as u64)) {
                        v7 = (1i32 as u8);
                        v8 = (0i32 as u64);
                    } else {
                        v7 = (((rd::<u32>(v14.wrapping_add(0x3c)) != (0i32 as u32))) as u8);
                        v8 = (0i32 as u64);
                    }
                }
            }
        } else {
            v7 = (1i32 as u8);
            v8 = (1i32 as u64);
        }
    } else {
        v7 = (0i32 as u8);
        v8 = (0i32 as u64);
    }
    v15 = ((call!(0x1b03290, rcx, (v8 as u8))) as u8);
    call!(0x1adb720, rcx, v15);
    v16 = rd::<u64>(rcx.wrapping_add(0x6f0));
    v17 = v7;
    callp!(u64; rd::<u64>((rd::<u64>(v16)).wrapping_add((0x40i32 as u64))), v16, v17, 0i32);
    return call!(0x1aad650, rcx, v17 as u64);
});

/// Formats the double `*rcx` into the buffer by the conversion letter at the seventh argument (CRT %a %e %f %g).
port!(0x1a59a08, f_1a59a08(rcx: u64, rdx: u64, r8: u64, r9: u64, stack_28: u64, stack_30: u64, stack_38: u64, stack_40: u64, stack_48: u64) -> u64 {
    let fr = Frame::exact(0x68);
    let mut v4: u8 = 0;
    let mut v10: u8 = 0;
    let mut v11: u8 = 0;
    let mut v7: u32 = 0;
    let mut v13: u32 = 0;
    let mut v1: u64 = 0;
    let mut v12: u64 = 0;
    let mut v14: u64 = 0;
    let mut v15: u64 = 0;
    let mut v2: u32 = 0;
    let mut v3: bool = false;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v8: u8 = 0;
    let mut v9: u32 = 0;
    let mut v16: u8 = 0;
    if (((rdx == (0i32 as u64)) || (r8 == (0i32 as u64))) || (r9 == (0i32 as u64))) {
        v1 = r9;
        let t1_ = (0x16i32 as u32); wr::<u32>(call!(0x1a420d0, rcx, rdx, r8, v1), t1_);
        call!(0x1a4a714);
        return (0x16i32 as u64);
    }
    v1 = rd::<u64>(fr.at(0x28));
    if (v1 == (0i32 as u64)) {
        let t3_ = (0x16i32 as u32); wr::<u32>(call!(0x1a420d0, rcx, rdx, r8, v1), t3_);
        call!(0x1a4a714);
        return (0x16i32 as u64);
    }
    v2 = rd::<u32>(fr.at(0x30));
    v3 = (v2 == (0x41i32 as u32));
    if (v3 || (v2.wrapping_sub((0x45i32 as u32)) <= (2i32 as u32))) {
        v4 = (1i32 as u8);
    } else {
        v4 = (0i32 as u8);
    }
    v5 = rd::<u64>(fr.at(0x40));
    if ((v5 & (8i32 as u64)) == (0i32 as u64)) {
        v6 = rd::<u64>(rcx);
        if ((v6.wrapping_shr(52) & (0x7ffi32 as u64)) == (0x7ffi32 as u64)) {
            if ((v6 & (0xfffffffffffffi64 as u64)) == (0i32 as u64)) {
                v7 = (1i32 as u32);
            } else {
                if (((v6 as i64) >= (0i32 as i64)) || ((v6 & (0xfffffffffffffi64 as u64)) != (0x8000000000000i64 as u64))) {
                    v7 = (((((v6.wrapping_shr(51)) as u32) ^ 0xffffffffu32) & (1i32 as u32)) | (2i32 as u32));
                } else {
                    v7 = (4i32 as u32);
                }
            }
            v8 = v4;
            return call!(0x1a598cc, v7, ((v5 & 0xffffffffffffff00u64) | ((((v6.wrapping_shr(63)) as u8)) as u64)), rdx, r8, arg8(fr.at(-0x48), (v8) as u8));
        }
    }
    v9 = ((((v5.wrapping_shr(4) & (1i32 as u64)) | (2i32 as u64))) as u32);
    if v3 {
        v10 = v4;
        return call!(0x1a59034, rcx, rdx, r8, r9, arg64(fr.at(-0x48), (v1) as u64), arg32(fr.at(-0x40), (rd::<u32>(fr.at(0x38))) as u32), arg8(fr.at(-0x38), (v10) as u8), arg32(fr.at(-0x30), (v9) as u32), arg64(fr.at(-0x28), (rd::<u64>(fr.at(0x48))) as u64));
    }
    if (v2 == (0x45i32 as u32)) {
        v11 = v4;
        return call!(0x1a593a4, rcx, rdx, r8, r9, arg64(fr.at(-0x48), (v1) as u64), arg32(fr.at(-0x40), (rd::<u32>(fr.at(0x38))) as u32), arg8(fr.at(-0x38), (v11) as u8), arg32(fr.at(-0x30), (v9) as u32), arg64(fr.at(-0x28), (rd::<u64>(fr.at(0x48))) as u64));
    }
    if (v2 == (0x46i32 as u32)) {
        v12 = rd::<u64>(rcx);
        let t7_ = { let t5_ = (0i32 as u32); let t6_ = (fr.at(-0x18)).wrapping_add(0x4); wr::<u32>(t6_, t5_); t5_ }; wr::<u32>(fr.at(-0x18), t7_);
        v13 = rd::<u32>(fr.at(0x38));
        let t9_ = (0i32 as u64); wr::<u64>((fr.at(-0x18)).wrapping_add(0x8), t9_);
        call!(0x1a64468, v12, v13, fr.at(-0x18), r9, arg64(fr.at(-0x48), (v1) as u64));
        v14 = (((rd::<u32>(fr.at(-0x18)) == (0x2di32 as u32))) as u64);
        v15 = call!(0x1a64384, v14.wrapping_add(rdx), (if (r8 == 0xffffffffffffffffu64) { r8 } else { r8.wrapping_sub(v14) }), (rd::<u32>((fr.at(-0x18)).wrapping_add(0x4))).wrapping_add(v13), fr.at(-0x18));
        if ((v15 as u32) == (0i32 as u32)) {
            return call!(0x1a59654, rdx, r8, v13, fr.at(-0x18), arg8(fr.at(-0x48), (0i32) as u8), arg64(fr.at(-0x40), (rd::<u64>(fr.at(0x48))) as u64));
        }
        let t11_ = (0i32 as u8); wr::<u8>(rdx, t11_);
        return v15;
    }
    if (v2 != (0x47i32 as u32)) {
        if (v2 == (0x61i32 as u32)) {
            v10 = v4;
            return call!(0x1a59034, rcx, rdx, r8, r9, arg64(fr.at(-0x48), (v1) as u64), arg32(fr.at(-0x40), (rd::<u32>(fr.at(0x38))) as u32), arg8(fr.at(-0x38), (v10) as u8), arg32(fr.at(-0x30), (v9) as u32), arg64(fr.at(-0x28), (rd::<u64>(fr.at(0x48))) as u64));
        }
        if (v2 == (0x65i32 as u32)) {
            v11 = v4;
            return call!(0x1a593a4, rcx, rdx, r8, r9, arg64(fr.at(-0x48), (v1) as u64), arg32(fr.at(-0x40), (rd::<u32>(fr.at(0x38))) as u32), arg8(fr.at(-0x38), (v11) as u8), arg32(fr.at(-0x30), (v9) as u32), arg64(fr.at(-0x28), (rd::<u64>(fr.at(0x48))) as u64));
        }
        if (v2 == (0x66i32 as u32)) {
            v12 = rd::<u64>(rcx);
            let t15_ = { let t13_ = (0i32 as u32); let t14_ = (fr.at(-0x18)).wrapping_add(0x4); wr::<u32>(t14_, t13_); t13_ }; wr::<u32>(fr.at(-0x18), t15_);
            v13 = rd::<u32>(fr.at(0x38));
            let t17_ = (0i32 as u64); wr::<u64>((fr.at(-0x18)).wrapping_add(0x8), t17_);
            call!(0x1a64468, v12, v13, fr.at(-0x18), r9, arg64(fr.at(-0x48), (v1) as u64));
            v14 = (((rd::<u32>(fr.at(-0x18)) == (0x2di32 as u32))) as u64);
            v15 = call!(0x1a64384, v14.wrapping_add(rdx), (if (r8 == 0xffffffffffffffffu64) { r8 } else { r8.wrapping_sub(v14) }), (rd::<u32>((fr.at(-0x18)).wrapping_add(0x4))).wrapping_add(v13), fr.at(-0x18));
            if ((v15 as u32) == (0i32 as u32)) {
                return call!(0x1a59654, rdx, r8, v13, fr.at(-0x18), arg8(fr.at(-0x48), (0i32) as u8), arg64(fr.at(-0x40), (rd::<u64>(fr.at(0x48))) as u64));
            }
            let t19_ = (0i32 as u8); wr::<u8>(rdx, t19_);
            return v15;
        }
    }
    v16 = v4;
    return call!(0x1a59798, rcx, rdx, r8, r9, arg64(fr.at(-0x48), (v1) as u64), arg32(fr.at(-0x40), (rd::<u32>(fr.at(0x38))) as u32), arg8(fr.at(-0x38), (v16) as u8), arg32(fr.at(-0x30), (v9) as u32), arg64(fr.at(-0x28), (rd::<u64>(fr.at(0x48))) as u64));
});

/// Unlinks the entry from its bucket list and recomputes the bucket rate; drops it from its group when asked.
port!(0x122fc90, f_122fc90(rcx: u64, rdx: u64, r8: u8) {
    let mut v8: u32 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v15: u128 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u32 = 0;
    let mut v6: u128 = 0;
    let mut v7: u128 = 0;
    let mut v9: u128 = 0;
    let mut v10: u128 = 0;
    let mut v11: u128 = 0;
    let mut v12: u128 = 0;
    let mut v13: u128 = 0;
    let mut v14: u128 = 0;
    let mut v16: u32 = 0;
    let mut v17: u64 = 0;
    let mut v20: u32 = 0;
    let mut v21: u64 = 0;
    let mut v22: u32 = 0;
    if (rd::<u64>(rcx) == (0i32 as u64)) {
        return;
    }
    v1 = rd::<u64>(rdx.wrapping_add(0x100));
    v2 = (((rd::<u16>(rdx.wrapping_add(0x24))) as u64)).wrapping_shl(5);
    if (v1 == (0i32 as u64)) {
        let t1_ = rd::<u64>(rdx.wrapping_add(0xf8)); wr::<u64>((v2.wrapping_add(rcx)).wrapping_add((0x10i32 as u64)), t1_);
    } else {
        let t3_ = rd::<u64>(rdx.wrapping_add(0xf8)); wr::<u64>(v1.wrapping_add(0xf8), t3_);
    }
    v3 = rd::<u64>(rdx.wrapping_add(0xf8));
    if (v3 == (0i32 as u64)) {
        let t5_ = rd::<u64>(rdx.wrapping_add(0x100)); wr::<u64>((v2.wrapping_add(rcx)).wrapping_add((0x18i32 as u64)), t5_);
    } else {
        let t7_ = rd::<u64>(rdx.wrapping_add(0x100)); wr::<u64>(v3.wrapping_add(0x100), t7_);
    }
    v4 = v2.wrapping_add(rcx);
    v5 = rd::<u32>(v4.wrapping_add(0x2c));
    if (v5 != (1i32 as u32)) {
        v6 = ((rd::<u32>(img(0x263ffc8))) as u128);
        v7 = h::cvtsi64ss((0i32 as u128), (v5 as u64));
        v8 = v5.wrapping_sub((1i32 as u32));
        v9 = h::subss(v7, (v6 as u32));
        v10 = h::divss(v6, (v9 as u32));
        v11 = h::mulss(v10, (v7 as u32));
        v12 = h::cvtdq2ps(((rd::<u32>(rdx.wrapping_add(0xc))) as u128));
        v13 = h::mulss(v11, rd::<u32>((v2.wrapping_add(rcx)).wrapping_add((0x28i32 as u64))));
        v14 = h::mulss(v12, (v10 as u32));
        v15 = h::subss(v13, (v14 as u32));
    } else {
        v8 = (0i32 as u32);
        v15 = (0i32 as u128);
    }
    let t9_ = v8; wr::<u32>(v4.wrapping_add(0x2c), t9_);
    let t11_ = (v15 as u32); wr::<u32>(v4.wrapping_add(0x28), t11_);
    let t13_ = (((((rd::<u16>(rdx.wrapping_add(0x26))) as i32) & 0xffdfi32)) as u16); wr::<u16>(rdx.wrapping_add(0x26), t13_);
    let t17_ = { let t15_ = (0i32 as u64); let t16_ = rdx.wrapping_add(0x100); wr::<u64>(t16_, t15_); t15_ }; wr::<u64>(rdx.wrapping_add(0xf8), t17_);
    // tail jump
    if r8 != 0 {
        call!(0x122fd70, rcx, rdx);
    }
});

/// Appends the node at +0x468 to the owner's list at +0x4d8 unless it is already linked (the list insert at
/// 0x1ac36a0 is a tail jump into a piece and is written inline).
port!(0x1ac1d20, append_pending_node_1ac1d20(rcx: u64, rdx: u64) {
    let node = rdx + 0x468;
    if r64(node) != 0 {
        return;
    }
    w32(rcx + 0x52c, r32(rcx + 0x52c).wrapping_add(1));
    let head = rcx + 0x4d8;
    let prev = r64(node);
    if prev != 0 {
        // unreachable after the test above, kept as the machine code has it
        if prev & 1 != 0 && r8(node + 8) & 1 != 0 {
            w64((prev & !3) + 8, 0);
            w64(prev & !3, 0);
        } else {
            w64((prev & !3) + 8, r64(node + 8));
            w64(r64(node + 8) & !3, r64(node));
        }
        w64(node + 8, 0);
        w64(node, 0);
    }
    let first = r64(head);
    if first != 0 {
        w64((first & !3) + 8, node);
        w64(node, r64(head));
        w64(node + 8, head | 1);
        w64(head, node);
    } else {
        w64(head + 8, node);
        w64(node, head | 1);
        w64(node + 8, head | 1);
        w64(head, node);
    }
});

/// Schedules the entry: at once when it has no delay, else after computing its due tick.
port!(0x122f680, f_122f680(rcx: u64, rdx: u64) {
    let fr = Frame::exact(0x28);
    if (rd::<u64>(rcx) == (0i32 as u64)) {
        return;
    }
    if (rd::<u32>(rdx.wrapping_add(0x28)) != (0i32 as u32)) {
        call!(0x122df10, rcx, rdx);
        // 0x122df10 leaves r8d = [rdx+0x28]; only its low byte is replaced before the call
        call!(0x122f3c0, rcx, rdx, (rd::<u32>(rdx.wrapping_add(0x28)) as u64 & !0xff) | 1);
        return;
    }
    call!(0x122fd70, rcx, rdx);
    let t1_ = (((((rd::<u16>(rdx.wrapping_add(0x26))) as i32) | 1i32)) as u16); wr::<u16>(rdx.wrapping_add(0x26), t1_);
    call!(0x122e8f0, rdx);
    return;
});

/// Builds the result record for the request at `r8`.
port!(0xb971e0, f_b971e0(rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let fr = Frame::exact(0x7e8);
    let entry2 = r8 as u64;
    let entry3 = r9 as u64;
    let mut v2: u64 = 0;
    let mut v14: u64 = 0;
    let mut v1: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u64 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u32 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u64 = 0;
    let mut v15: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v20: u64 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            call!(0xb131c0, rcx, fr.at(-0x7b8), entry2, entry3);
            pc_ = if (rd::<u32>(fr.at(-0x7b8)) != (0i32 as u32)) { 1 } else { 2 };
        }
        1 => {
            let t1_ = rd::<u32>(fr.at(-0x7b8)); wr::<u32>(rdx, t1_);
            let t3_ = rd::<u64>(fr.at(-0x7b0)); wr::<u64>(rdx.wrapping_add(0x8), t3_);
            let t5_ = rd::<u64>((fr.at(-0x7b0)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x10), t5_);
            let t7_ = rd::<u64>((fr.at(-0x7b0)).wrapping_add(0x10)); wr::<u64>(rdx.wrapping_add(0x18), t7_);
            return rdx;
        }
        2 => {
            pc_ = 3;
        }
        3 => {
            v1 = rd::<u64>(rcx.wrapping_add(0x20));
            pc_ = if ((((rd::<u8>(v1.wrapping_add(0x38))) as i32) & 6i32) != 0i32) { 4 } else { 5 };
        }
        4 => {
            let t9_ = (1i32 as u32); wr::<u32>(rdx, t9_);
            v2 = rd::<u64>(img(0x3364ad0));
            let t11_ = (0i32 as u64); wr::<u64>(rdx.wrapping_add(0x8), t11_);
            let t13_ = v2; wr::<u64>(rdx.wrapping_add(0x10), t13_);
            let t15_ = (0i32 as u64); wr::<u64>(rdx.wrapping_add(0x18), t15_);
            return rdx;
        }
        5 => {
            pc_ = 6;
        }
        6 => {
            pc_ = if (((((((((rd::<u8>(r8.wrapping_add(0x30))) as i32)).wrapping_shr(5)) as u8)) as i32) & 1i32) == 0i32) { 7 } else { 8 };
        }
        7 => {
            let t17_ = (0x45i32 as u32); wr::<u32>(rdx, t17_);
            v2 = rd::<u64>(img(0x3364ad0));
            let t19_ = (0i32 as u64); wr::<u64>(rdx.wrapping_add(0x8), t19_);
            let t21_ = v2; wr::<u64>(rdx.wrapping_add(0x10), t21_);
            let t23_ = (0i32 as u64); wr::<u64>(rdx.wrapping_add(0x18), t23_);
            return rdx;
        }
        8 => {
            pc_ = 9;
        }
        9 => {
            pc_ = if (((((call!(0x9b8340, v1)) as u8)) as i32) != 0i32) { 10 } else { 11 };
        }
        10 => {
            let t25_ = (0i32 as u32); wr::<u32>((fr.at(-0x7b0)).wrapping_add(0x18), t25_);
            v3 = call!(0x63e4e0, r8.wrapping_add(0x10), fr.at(-0x794));
            pc_ = if (((((call!(0xb91bc0, rd::<u64>(rcx.wrapping_add(0x20)), rd::<u32>(v3), r8.wrapping_add(0x10), 0i32)) as u8)) as i32) != 0i32) { 13 } else { 14 };
        }
        11 => {
            pc_ = 12;
        }
        12 => {
            let t35_ = (0x1ffffffffffffffi64 as u64); wr::<u64>(fr.at(-0x790), t35_);
            v4 = call!(0x63e400, r8.wrapping_add(0x10), fr.at(-0x688));
            v5 = call!(0x63ff20, v4, fr.at(-0x678), rd::<u64>(rcx.wrapping_add(0x20)), r8.wrapping_add(0x10), arg64(fr.at(-0x7c8), (fr.at(-0x790)) as u64), img(0x2f735e0));
            let t37_ = rd::<u32>(v5); wr::<u32>(fr.at(-0x7b8), t37_);
            call!(0x335b20, fr.at(-0x7b0), v5.wrapping_add((8i32 as u64)));
            v6 = rd::<u64>(v5.wrapping_add((0x18i32 as u64)));
            let t39_ = v6; wr::<u64>((fr.at(-0x7b0)).wrapping_add(0x10), t39_);
            pc_ = if (rd::<u32>(fr.at(-0x7b8)) != (0i32 as u32)) { 16 } else { 17 };
        }
        13 => {
            let t27_ = (0xbfi32 as u32); wr::<u32>(rdx, t27_);
            let t29_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t29_);
            let t33_ = { let t31_ = (0i32 as u64); let t32_ = rdx.wrapping_add(0x18); wr::<u64>(t32_, t31_); t31_ }; wr::<u64>(rdx.wrapping_add(0x8), t33_);
            return rdx;
        }
        14 => {
            pc_ = 15;
        }
        15 => {
            pc_ = 12;
        }
        16 => {
            let t41_ = rd::<u32>(fr.at(-0x7b8)); wr::<u32>(rdx, t41_);
            let t43_ = rd::<u64>(fr.at(-0x7b0)); wr::<u64>(rdx.wrapping_add(0x8), t43_);
            let t45_ = rd::<u64>((fr.at(-0x7b0)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x10), t45_);
            let t47_ = v6; wr::<u64>(rdx.wrapping_add(0x18), t47_);
            return rdx;
        }
        17 => {
            pc_ = 18;
        }
        18 => {
            v7 = rd::<u64>(rcx.wrapping_add(0x20));
            let t49_ = (0i32 as u32); wr::<u32>(fr.at(-0x788), t49_);
            let t51_ = (0x10i32 as u64); wr::<u64>((fr.at(-0x788)).wrapping_add(0x8), t51_);
            call!(0x63d3c0, fr.at(-0x778));
            let t53_ = (0x40000000i32 as u32); wr::<u32>((fr.at(-0x778)).wrapping_add(0xc), t53_);
            let t55_ = (0xfi32 as u16); wr::<u16>((fr.at(-0x778)).wrapping_add(0x10), t55_);
            let t57_ = (0i32 as u8); wr::<u8>((fr.at(-0x778)).wrapping_add(0x12), t57_);
            call!(0x63ef50, fr.at(-0x788), v7);
            call!(0xa22f20, fr.at(-0x788), v7);
            call!(0xa245b0, fr.at(-0x618), fr.at(-0x788));
            v8 = rd::<u64>((fr.at(-0x788)).wrapping_add(0x8));
            pc_ = if (v8 >= (0x20i32 as u64)) { 19 } else { 20 };
        }
        19 => {
            v9 = ((v8 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v10 = rd::<u32>(v9);
            let t59_ = v10.wrapping_sub((0x100i32 as u32)); wr::<u32>(v9, t59_);
            pc_ = if (v10 == (0x100i32 as u32)) { 22 } else { 23 };
        }
        20 => {
            pc_ = 21;
        }
        21 => {
            call!(0xb94ee0, (rd::<u64>(fr.at(-0x618)) & 0xfffffffffffffffeu64), r8.wrapping_add(0x10), rcx.wrapping_add(0x20), 0i32, arg32(fr.at(-0x7c8), (0i32) as u32));
            v11 = call!(0x63e350, r8.wrapping_add(0x10), fr.at(-0x758));
            v12 = call!(0xb30eb0, fr.at(-0x658), v11, fr.at(-0x618));
            let t61_ = rd::<u32>(v12); wr::<u32>(fr.at(-0x7b8), t61_);
            call!(0x335b20, fr.at(-0x7b0), v12.wrapping_add((8i32 as u64)));
            v13 = rd::<u64>(v12.wrapping_add((0x18i32 as u64)));
            let t63_ = v13; wr::<u64>((fr.at(-0x7b0)).wrapping_add(0x10), t63_);
            pc_ = if (rd::<u32>(fr.at(-0x7b8)) != (0i32 as u32)) { 25 } else { 26 };
        }
        22 => {
            call!(0x16046d0, (v8 & 0xffffffffffffffe0u64));
            pc_ = 24;
        }
        23 => {
            pc_ = 24;
        }
        24 => {
            pc_ = 21;
        }
        25 => {
            let t65_ = rd::<u32>(fr.at(-0x7b8)); wr::<u32>(rdx, t65_);
            let t67_ = rd::<u64>(fr.at(-0x7b0)); wr::<u64>(rdx.wrapping_add(0x8), t67_);
            let t69_ = rd::<u64>((fr.at(-0x7b0)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x10), t69_);
            let t71_ = v13; wr::<u64>(rdx.wrapping_add(0x18), t71_);
            pc_ = 28;
        }
        26 => {
            pc_ = if (((((((((rd::<u8>(r8.wrapping_add(0x30))) as i32)).wrapping_shr(6)) as u8)) as i32) & 1i32) == 0i32) { 32 } else { 33 };
        }
        27 => {
            call!(0x9b30b0, fr.at(-0x618), 0i32);
            call!(0x9b2ea0, fr.at(-0x618));
            return rdx;
        }
        28 => {
            call!(0x9b30b0, fr.at(-0x618), 0i32);
            call!(0xa1d1d0, fr.at(-0x600));
            v14 = rd::<u64>((fr.at(-0x618)).wrapping_add(0x8));
            pc_ = if (v14 != (0i32 as u64)) { 29 } else { 30 };
        }
        29 => {
            call!(0x646570, v14);
            call!(0x1a21c20, v14, 0x18i32);
            pc_ = 31;
        }
        30 => {
            pc_ = 31;
        }
        31 => {
            pc_ = 27;
        }
        32 => {
            let t73_ = (0i32 as u32); wr::<u32>(rdx, t73_);
            let t75_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t75_);
            let t79_ = { let t77_ = (0i32 as u64); let t78_ = rdx.wrapping_add(0x18); wr::<u64>(t78_, t77_); t77_ }; wr::<u64>(rdx.wrapping_add(0x8), t79_);
            pc_ = 28;
        }
        33 => {
            pc_ = 34;
        }
        34 => {
            v15 = call!(0x63f2d0, r8.wrapping_add(0x10));
            pc_ = if (v15 == (0i32 as u64)) { 35 } else { 36 };
        }
        35 => {
            let t81_ = (0i32 as u32); wr::<u32>(rdx, t81_);
            let t83_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t83_);
            let t87_ = { let t85_ = (0i32 as u64); let t86_ = rdx.wrapping_add(0x18); wr::<u64>(t86_, t85_); t85_ }; wr::<u64>(rdx.wrapping_add(0x8), t87_);
            pc_ = 28;
        }
        36 => {
            pc_ = 37;
        }
        37 => {
            call!(0x5f83f0, fr.at(-0x748));
            let t89_ = (0i32 as u64); wr::<u64>(fr.at(-0x6c0), t89_);
            let t93_ = { let t91_ = (0i32 as u128); let t92_ = fr.at(-0x698); wr::<u128>(t92_, t91_); t91_ }; wr::<u128>(fr.at(-0x6b8), t93_);
            let t95_ = (0i32 as u64); wr::<u64>(fr.at(-0x6a8), t95_);
            let t97_ = (0x1010i32 as u16); wr::<u16>(fr.at(-0x6a0), t97_);
            let t99_ = (0x1fi32 as u8); wr::<u8>(fr.at(-0x69e), t99_);
            call!(0x3526b0, fr.at(-0x748), ((rd::<u64>(((((((if ((((rd::<u8>(v15.wrapping_add((0x3ai32 as u64)))) as i32) & 4i32) == 0i32) { 0x18i32 } else { 0x20i32 })) as u32)) as u64)).wrapping_add(v15)) & 0xffffffffffffffe0u64)).wrapping_add((0x6b0i32 as u64)));
            v16 = rd::<u64>(rcx.wrapping_add(0x20));
            let t101_ = v16; wr::<u64>(fr.at(-0x6b0), t101_);
            let t103_ = v15; wr::<u64>(fr.at(-0x6b8), t103_);
            let t105_ = rd::<u8>(v16.wrapping_add(0x44)); wr::<u8>(fr.at(-0x6a0), t105_);
            let t107_ = rd::<u8>(v16.wrapping_add(0x44)); wr::<u8>(fr.at(-0x69f), t107_);
            v17 = call!(0xaae400, fr.at(-0x638), fr.at(-0x748), 0i32);
            let t109_ = rd::<u32>(v17); wr::<u32>(fr.at(-0x7b8), t109_);
            call!(0x335b20, fr.at(-0x7b0), v17.wrapping_add((8i32 as u64)));
            v18 = rd::<u64>(v17.wrapping_add((0x18i32 as u64)));
            let t111_ = v18; wr::<u64>((fr.at(-0x7b0)).wrapping_add(0x10), t111_);
            pc_ = if (rd::<u32>(fr.at(-0x7b8)) == (0i32 as u32)) { 38 } else { 39 };
        }
        38 => {
            let t113_ = (0i32 as u32); wr::<u32>(rdx, t113_);
            let t115_ = rd::<u64>(img(0x3364ad0)); wr::<u64>(rdx.wrapping_add(0x10), t115_);
            let t119_ = { let t117_ = (0i32 as u64); let t118_ = rdx.wrapping_add(0x18); wr::<u64>(t118_, t117_); t117_ }; wr::<u64>(rdx.wrapping_add(0x8), t119_);
            pc_ = 40;
        }
        39 => {
            let t121_ = rd::<u32>(fr.at(-0x7b8)); wr::<u32>(rdx, t121_);
            let t123_ = rd::<u64>(fr.at(-0x7b0)); wr::<u64>(rdx.wrapping_add(0x8), t123_);
            let t125_ = rd::<u64>((fr.at(-0x7b0)).wrapping_add(0x8)); wr::<u64>(rdx.wrapping_add(0x10), t125_);
            let t127_ = v18; wr::<u64>(rdx.wrapping_add(0x18), t127_);
            pc_ = 40;
        }
        40 => {
            v19 = rd::<u64>(fr.at(-0x700));
            pc_ = if (v19 != (0i32 as u64)) { 41 } else { 42 };
        }
        41 => {
            callp!(u64; rd::<u64>((rd::<u64>(v19)).wrapping_add((0x18i32 as u64))), v19);
            let t129_ = (0i32 as u64); wr::<u64>(fr.at(-0x700), t129_);
            pc_ = 43;
        }
        42 => {
            pc_ = 43;
        }
        43 => {
            v20 = rd::<u64>(fr.at(-0x718));
            pc_ = if (v20 != (0i32 as u64)) { 44 } else { 45 };
        }
        44 => {
            callp!(u64; rd::<u64>((rd::<u64>(v20)).wrapping_add((0x18i32 as u64))), v20);
            let t131_ = (0i32 as u64); wr::<u64>(fr.at(-0x718), t131_);
            pc_ = 46;
        }
        45 => {
            pc_ = 46;
        }
        46 => {
            call!(0x9b30b0, fr.at(-0x618), 0i32);
            call!(0xa1d1d0, fr.at(-0x600));
            v14 = rd::<u64>((fr.at(-0x618)).wrapping_add(0x8));
            pc_ = if (v14 != (0i32 as u64)) { 47 } else { 48 };
        }
        47 => {
            call!(0x646570, v14);
            call!(0x1a21c20, v14, 0x18i32);
            pc_ = 49;
        }
        48 => {
            pc_ = 49;
        }
        49 => {
            pc_ = 27;
        }
        _ => unreachable!(),
    } }
});

/// The size field of the object at +0x110, creating the object through the device at img+0x3763520 on first use.
port!(0x11a6e70, f_11a6e70(rcx: u64, rdx: u64) -> u64 {
    let fr = Frame::exact(0x58);
    let mut v4: u64 = 0;
    let mut v1: u32 = 0;
    let mut v2: u64 = 0;
    let mut v3: u32 = 0;
    v1 = rd::<u32>(rd::<u64>(rcx.wrapping_add(0x80)));
    if (v1 == (0i32 as u32)) {
        return (0i32 as u64);
    }
    v2 = rd::<u64>(rcx.wrapping_add(0x110));
    if (v2 != (0i32 as u64)) {
        return ((rd::<u32>(v2.wrapping_add(0x18))) as u64);
    }
    let t1_ = rcx; wr::<u64>(fr.at(-0x10), t1_);
    let t3_ = img(0x11a71c0); wr::<u64>(fr.at(-0x18), t3_);
    v3 = ((callp!(u64; rd::<u64>((rd::<u64>(rd::<u64>(img(0x3763520)))).wrapping_add((0x10i32 as u64))), rd::<u64>(img(0x3763520)), 0i32, v1.wrapping_add(v1), 0i32, rcx.wrapping_add(0x110), rd::<u64>(rcx.wrapping_add(0x40)), 0i32, fr.at(-0x18))) as u32);
    if (v3 == (0x20070007i32 as u32)) {
        callp!(u64; rd::<u64>((rd::<u64>(rd::<u64>(img(0x3763520)))).wrapping_add((0x58i32 as u64))), rd::<u64>(img(0x3763520)));
        callp!(u64; rd::<u64>((rd::<u64>(rd::<u64>(img(0x3763520)))).wrapping_add((0x38i32 as u64))), rd::<u64>(img(0x3763520)));
        callp!(u64; rd::<u64>((rd::<u64>(rd::<u64>(img(0x3763520)))).wrapping_add((0x40i32 as u64))), rd::<u64>(img(0x3763520)));
        callp!(u64; rd::<u64>((rd::<u64>(rd::<u64>(img(0x3763520)))).wrapping_add((0x60i32 as u64))), rd::<u64>(img(0x3763520)));
        v4 = (0x20070007i32 as u64);
        call!(0xc91a10, v4);
    } else {
        if (v3 != (0x20070000i32 as u32)) {
            v4 = (v3 as u64);
            call!(0xc91a10, v4);
        }
    }
    call!(0x11a0310, rcx, rdx);
    return ((rd::<u32>((rd::<u64>(rcx.wrapping_add(0x110))).wrapping_add(0x18))) as u64);
});

/// (converted text; the byte and dword kept in the fourth home slot are stored to memory as the machine code does)
port!(0x1ad4c70, f_1ad4c70(rcx: u64, rdx: u64, r8: u64) -> u64 {
    let fr = Frame::exact(0x128);
    let mut v4: u8 = 0;
    let mut v31: u8 = 0;
    let mut v39: u8 = 0;
    let mut v40: u8 = 0;
    let mut v8: u32 = 0;
    let mut v12: u64 = 0;
    let mut v25: u64 = 0;
    let mut v20: u32 = 0;
    let mut v24: u32 = 0;
    let mut v37: u32 = 0;
    let mut v18: u64 = 0;
    let mut v38: u64 = 0;
    let mut v1: u8 = 0;
    let mut v2: u64 = 0;
    let mut v3: u8 = 0;
    let mut v5: u32 = 0;
    let mut v6: u32 = 0;
    let mut v7: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u32 = 0;
    let mut v11: u64 = 0;
    let mut v13: u32 = 0;
    let mut v14: u32 = 0;
    let mut v15: u32 = 0;
    let mut v16: u32 = 0;
    let mut v17: u32 = 0;
    let mut v19: u32 = 0;
    let mut v21: u32 = 0;
    let mut v22: u32 = 0;
    let mut v23: u32 = 0;
    let mut v26: u8 = 0;
    let mut v27: bool = false;
    let mut v28: u32 = 0;
    let mut v29: u32 = 0;
    let mut v30: u8 = 0;
    let mut v32: u8 = 0;
    let mut v33: u8 = 0;
    let mut v34: u32 = 0;
    let mut v35: u32 = 0;
    let mut v36: u32 = 0;
    let mut v41: bool = false;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            v1 = rd::<u8>(rcx.wrapping_add((0x379i32 as u64)));
            let t1_ = v1; wr::<u8>(fr.at(-0xf4), t1_);
            v2 = call!(0x9d4f40, v1, 0i32);
            let t3_ = v2; wr::<u64>((fr.at(-0x98)).wrapping_add(0x8), t3_);
            let t7_ = { let t5_ = (0i32 as u32); let t6_ = fr.at(-0xec); wr::<u32>(t6_, t5_); t5_ }; wr::<u32>(fr.at(-0xf0), t7_);
            let t9_ = (0x10i32 as u8); wr::<u8>(fr.at(-0xf8), t9_);
            pc_ = if (v2 != (0i32 as u64)) { 1 } else { 2 };
        }
        1 => {
            let t11_ = ((((rd::<u8>(v2.wrapping_add((0x1di32 as u64)))) as i8)) as u32); wr::<u32>(fr.at(-0xec), t11_);
            let t13_ = rd::<u8>(v2.wrapping_add((0x1ci32 as u64))); wr::<u8>(fr.at(-0xf8), t13_);
            pc_ = 3;
        }
        2 => {
            pc_ = 3;
        }
        3 => {
            v3 = ((call!(0x657ee0, v2)) as u8);
            let t15_ = v3; wr::<u8>(fr.at(-0xf5), t15_);
            pc_ = if ((v3 as i32) == 0x10i32) { 4 } else { 5 };
        }
        4 => {
            let t17_ = (0i32 as u8); wr::<u8>(fr.at(-0xf6), t17_);
            pc_ = 6;
        }
        5 => {
            pc_ = if (((((call!(0x269ea0)) as u8)) as i32) == 0i32) { 7 } else { 8 };
        }
        6 => {
            let t29_ = ((call!(0x269ea0)) as u8); wr::<u8>(fr.at(-0xf7), t29_);
            w8(fr.at(0x20), (0x10i32 as u8));
            v7 = call!(0x9d4f40, v3, 0i32);
            let t31_ = v7; wr::<u64>(fr.at(-0xe0), t31_);
            pc_ = if (v7 == (0i32 as u64)) { 22 } else { 23 };
        }
        7 => {
            v4 = (0i32 as u8);
            pc_ = 9;
        }
        8 => {
            v5 = ((rd::<u32>(img(0x339feb8))).wrapping_sub(rd::<u32>(img(0x32c51f8))) ^ 0xffffffffu32);
            v6 = ((rd::<u32>(img(0x339febc))).wrapping_sub(rd::<u32>(img(0x32c403c))) ^ 0xffffffffu32);
            w32(fr.at(0x20), v5);
            let t19_ = v6; wr::<u32>(fr.at(0x24), t19_);
            pc_ = if (((rd::<u8>((rd::<u64>(fr.at(0x20))).wrapping_add((0xei32 as u64)))) as i32) != 0x10i32) { 10 } else { 11 };
        }
        9 => {
            pc_ = if ((v4 as i32) != 0i32) { 16 } else { 17 };
        }
        10 => {
            v4 = (0i32 as u8);
            pc_ = 12;
        }
        11 => {
            w32(fr.at(0x20), v5);
            let t21_ = v6; wr::<u32>(fr.at(0x24), t21_);
            pc_ = if (((rd::<u8>((rd::<u64>(fr.at(0x20))).wrapping_add((0xfi32 as u64)))) as i32) >= 0x10i32) { 13 } else { 14 };
        }
        12 => {
            pc_ = 9;
        }
        13 => {
            v4 = (1i32 as u8);
            pc_ = 15;
        }
        14 => {
            v4 = (0i32 as u8);
            pc_ = 15;
        }
        15 => {
            pc_ = 12;
        }
        16 => {
            let t23_ = (1i32 as u8); wr::<u8>(fr.at(-0xf6), t23_);
            pc_ = 18;
        }
        17 => {
            pc_ = if (((((call!(0x1af2020)) as u8)) as i32) == 0i32) { 19 } else { 20 };
        }
        18 => {
            pc_ = 6;
        }
        19 => {
            let t25_ = (0i32 as u8); wr::<u8>(fr.at(-0xf6), t25_);
            pc_ = 21;
        }
        20 => {
            let t27_ = (1i32 as u8); wr::<u8>(fr.at(-0xf6), t27_);
            pc_ = 21;
        }
        21 => {
            pc_ = 18;
        }
        22 => {
            v8 = 0xffffffffu32;
            pc_ = 24;
        }
        23 => {
            pc_ = if (((rd::<u8>(img(0x35c8cd8))) as i32) != 0i32) { 25 } else { 26 };
        }
        24 => {
            v9 = r8;
            v10 = (rd::<u32>(v9.wrapping_add(0x8))).wrapping_sub((1i32 as u32));
            v11 = (v10 as u64);
            let t35_ = v10; wr::<u32>(fr.at(-0xe8), t35_);
            pc_ = if ((v10 as i32) < 0i32) { 28 } else { 29 };
        }
        25 => {
            w8(fr.at(0x20), rd::<u8>(v7.wrapping_add((0x1ci32 as u64))));
            pc_ = 27;
        }
        26 => {
            pc_ = 27;
        }
        27 => {
            let t33_ = ((((rd::<u8>(v7.wrapping_add((0x1di32 as u64)))) as i8)) as u32); wr::<u32>(fr.at(-0xf0), t33_);
            v8 = ((call!(0x9df360, v3, v1)) as u32);
            pc_ = 24;
        }
        28 => {
            v12 = rdx;
            let t37_ = (0xffffi32 as u16); wr::<u16>(v12, t37_);
            return (0i32 as u64);
        }
        29 => {
            pc_ = 30;
        }
        30 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 31;
        }
        31 => {
            pc_ = if true { 32 } else { 33 };
        }
        32 => {
            v18 = (v11.wrapping_mul((0x68i32 as u64))).wrapping_add(rd::<u64>(v9.wrapping_add(0x18)));
            v19 = rd::<u32>(v18);
            pc_ = if (v19 != (1i32 as u32)) { 34 } else { 35 };
        }
        33 => {
            pc_ = 47;
        }
        34 => {
            pc_ = if (v19 != (2i32 as u32)) { 37 } else { 38 };
        }
        35 => {
            pc_ = 36;
        }
        36 => {
            pc_ = if (((((call!(0x269ea0, v9)) as u8)) as i32) == 0i32) { 48 } else { 49 };
        }
        37 => {
            pc_ = if (v19 != (3i32 as u32)) { 40 } else { 41 };
        }
        38 => {
            pc_ = 39;
        }
        39 => {
            let t43_ = (v13.wrapping_sub(v15) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xd0), t43_);
            let t45_ = (v14.wrapping_sub(v16) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xcc), t45_);
            v20 = h::and8(((((rd::<u32>(rd::<u64>(fr.at(-0xd0))) ^ v17)).wrapping_shr(5)) as u8), (1i32 as u8));
            pc_ = 47;
        }
        40 => {
            pc_ = if (v19 != (4i32 as u32)) { 43 } else { 44 };
        }
        41 => {
            pc_ = 42;
        }
        42 => {
            let t39_ = (v13.wrapping_sub(v15) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xc8), t39_);
            let t41_ = (v14.wrapping_sub(v16) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xc4), t41_);
            v20 = h::and8(((((rd::<u32>(rd::<u64>(fr.at(-0xc8))) ^ v17)).wrapping_shr(4)) as u8), (1i32 as u8));
            pc_ = 47;
        }
        43 => {
            pc_ = 46;
        }
        44 => {
            pc_ = 45;
        }
        45 => {
            v20 = h::sub8(rd::<u8>(fr.at(-0xf7)), (0i32 as u8));
            pc_ = 47;
        }
        46 => {
            v22 = rd::<u32>(v18.wrapping_add(0x8));
            pc_ = if (v22 != (1i32 as u32)) { 58 } else { 59 };
        }
        47 => {
            pc_ = if h::cond_e(v20) { 55 } else { 56 };
        }
        48 => {
            pc_ = 46;
        }
        49 => {
            pc_ = 50;
        }
        50 => {
            pc_ = 51;
        }
        51 => {
            v21 = (rd::<u32>(fr.at(-0xe8))).wrapping_sub((1i32 as u32));
            v11 = (v21 as u64);
            let t47_ = v21; wr::<u32>(fr.at(-0xe8), t47_);
            pc_ = if ((v21 as i32) < 0i32) { 52 } else { 53 };
        }
        52 => {
            v12 = rdx;
            let t49_ = (0xffffi32 as u16); wr::<u16>(v12, t49_);
            return (0i32 as u64);
        }
        53 => {
            pc_ = 54;
        }
        54 => {
            v9 = r8;
            pc_ = 31;
        }
        55 => {
            pc_ = 51;
        }
        56 => {
            pc_ = 57;
        }
        57 => {
            pc_ = 46;
        }
        58 => {
            pc_ = if (v22 != (2i32 as u32)) { 61 } else { 62 };
        }
        59 => {
            pc_ = if (v8 == (0i32 as u32)) { 99 } else { 100 };
        }
        60 => {
            pc_ = 51;
        }
        61 => {
            pc_ = if (v22 != (3i32 as u32)) { 64 } else { 65 };
        }
        62 => {
            pc_ = if (v8 == (1i32 as u32)) { 96 } else { 97 };
        }
        63 => {
            pc_ = 60;
        }
        64 => {
            pc_ = if (v22 != (4i32 as u32)) { 67 } else { 68 };
        }
        65 => {
            pc_ = if (v8 == v22) { 93 } else { 94 };
        }
        66 => {
            pc_ = 63;
        }
        67 => {
            pc_ = if (v22 != (5i32 as u32)) { 70 } else { 71 };
        }
        68 => {
            pc_ = if (v8 == (2i32 as u32)) { 90 } else { 91 };
        }
        69 => {
            pc_ = 66;
        }
        70 => {
            pc_ = if (v22 == (6i32 as u32)) { 73 } else { 74 };
        }
        71 => {
            pc_ = if (v8 <= (1i32 as u32)) { 87 } else { 88 };
        }
        72 => {
            pc_ = 69;
        }
        73 => {
            pc_ = 76;
        }
        74 => {
            pc_ = if (v22 != (7i32 as u32)) { 81 } else { 82 };
        }
        75 => {
            pc_ = 72;
        }
        76 => {
            pc_ = if ((v8 & v8) != (0i32 as u32)) { 77 } else { 78 };
        }
        77 => {
            pc_ = 80;
        }
        78 => {
            pc_ = 79;
        }
        79 => {
            pc_ = 75;
        }
        80 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x10)) <= (0i32 as u32)) { 102 } else { 103 };
        }
        81 => {
            pc_ = 80;
        }
        82 => {
            pc_ = if (((rd::<u8>(fr.at(-0xf8))) as i32) == (rd::<u8>(fr.at(0x20)) as i32)) { 84 } else { 85 };
        }
        83 => {
            pc_ = 75;
        }
        84 => {
            pc_ = 76;
        }
        85 => {
            pc_ = 86;
        }
        86 => {
            pc_ = 83;
        }
        87 => {
            pc_ = 80;
        }
        88 => {
            pc_ = 89;
        }
        89 => {
            pc_ = 72;
        }
        90 => {
            pc_ = 80;
        }
        91 => {
            pc_ = 92;
        }
        92 => {
            pc_ = 69;
        }
        93 => {
            pc_ = 80;
        }
        94 => {
            pc_ = 95;
        }
        95 => {
            pc_ = 66;
        }
        96 => {
            pc_ = 80;
        }
        97 => {
            pc_ = 98;
        }
        98 => {
            pc_ = 63;
        }
        99 => {
            pc_ = 80;
        }
        100 => {
            pc_ = 101;
        }
        101 => {
            pc_ = 60;
        }
        102 => {
            pc_ = 105;
        }
        103 => {
            pc_ = if (((((call!(0x1adb7f0, rcx, v18.wrapping_add(0x10), rd::<u64>(fr.at(-0xe0)))) as u8)) as i32) != 0i32) { 144 } else { 145 };
        }
        104 => {
            pc_ = 51;
        }
        105 => {
            v23 = rd::<u32>(v18.wrapping_add(0x4));
            pc_ = if (((rd::<u8>(fr.at(-0xf7))) as i32) == 0i32) { 106 } else { 107 };
        }
        106 => {
            pc_ = if (((v23 == (0i32 as u32)) && ((((((((rd::<u8>(v18.wrapping_add(0x2d))) as i32) | ((rd::<u8>(v18.wrapping_add(0x2c))) as i32))) as u8)) as i32) == 0i32)) && ((((((((rd::<u8>(v18.wrapping_add(0x2f))) as i32) | ((rd::<u8>(v18.wrapping_add(0x2e))) as i32))) as u8)) as i32) == 0i32)) { 109 } else { 110 };
        }
        107 => {
            pc_ = if (v23 != (1i32 as u32)) { 113 } else { 114 };
        }
        108 => {
            pc_ = 104;
        }
        109 => {
            v24 = h::sub32(rd::<u32>(v18.wrapping_add(0x28)), (0i32 as u32));
            pc_ = 112;
        }
        110 => {
            pc_ = 111;
        }
        111 => {
            pc_ = 108;
        }
        112 => {
            pc_ = if h::cond_ne(v24) { 169 } else { 170 };
        }
        113 => {
            pc_ = if (v23 != (2i32 as u32)) { 116 } else { 117 };
        }
        114 => {
            pc_ = if (((rd::<u8>(fr.at(-0xf5))) as i32) == 0x10i32) { 141 } else { 142 };
        }
        115 => {
            pc_ = 108;
        }
        116 => {
            pc_ = if (v23 != (3i32 as u32)) { 119 } else { 120 };
        }
        117 => {
            pc_ = if (((rd::<u8>(fr.at(-0xf6))) as i32) != 0i32) { 138 } else { 139 };
        }
        118 => {
            pc_ = 115;
        }
        119 => {
            pc_ = if (v23 != (4i32 as u32)) { 122 } else { 123 };
        }
        120 => {
            v25 = rd::<u64>(fr.at(-0xe0));
            pc_ = if (v25 != (0i32 as u64)) { 132 } else { 133 };
        }
        121 => {
            pc_ = 118;
        }
        122 => {
            v25 = rd::<u64>(fr.at(-0xe0));
            pc_ = 125;
        }
        123 => {
            pc_ = 124;
        }
        124 => {
            v25 = rd::<u64>(fr.at(-0xe0));
            pc_ = if (v25 != (0i32 as u64)) { 126 } else { 127 };
        }
        125 => {
            v28 = rd::<u32>(v18.wrapping_add(0x28));
            pc_ = if (v28 != (1i32 as u32)) { 147 } else { 148 };
        }
        126 => {
            v26 = rd::<u8>(fr.at(0x20));
            pc_ = if (((v26 as i32) < 0x10i32) && ((((((((rd::<u8>((v18.wrapping_add(((v26 as u64)).wrapping_shr(3))).wrapping_add((0x2ei32 as u64)))) as i32) & ((((((1i32 as u32)).wrapping_shl((((((((((v26 as i32) & 7i32)) as u8)) as i32) & 0x1fi32)) as u32))) as u8)) as i32))) as u8)) as i32) != 0i32)) { 129 } else { 130 };
        }
        127 => {
            pc_ = 128;
        }
        128 => {
            pc_ = 121;
        }
        129 => {
            pc_ = 125;
        }
        130 => {
            pc_ = 131;
        }
        131 => {
            pc_ = 128;
        }
        132 => {
            v27 = ((((((((rd::<u8>((v18.wrapping_add((((rd::<u8>(fr.at(-0xf5))) as u64)).wrapping_shr(3))).wrapping_add((0x2ci32 as u64)))) as i32) & ((((((1i32 as u32)).wrapping_shl(((((((((((rd::<u8>(fr.at(-0xf5))) as i32) & 7i32)) as u8)) as i32) & 0x1fi32)) as u32))) as u8)) as i32))) as u8)) as i32) != 0i32);
            pc_ = if v27 { 135 } else { 136 };
        }
        133 => {
            pc_ = 134;
        }
        134 => {
            pc_ = 121;
        }
        135 => {
            pc_ = 125;
        }
        136 => {
            pc_ = 137;
        }
        137 => {
            pc_ = 134;
        }
        138 => {
            v25 = rd::<u64>(fr.at(-0xe0));
            pc_ = 125;
        }
        139 => {
            pc_ = 140;
        }
        140 => {
            pc_ = 118;
        }
        141 => {
            v25 = rd::<u64>(fr.at(-0xe0));
            pc_ = 125;
        }
        142 => {
            pc_ = 143;
        }
        143 => {
            pc_ = 115;
        }
        144 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 105;
        }
        145 => {
            pc_ = 146;
        }
        146 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 104;
        }
        147 => {
            pc_ = if (v28 != (2i32 as u32)) { 150 } else { 151 };
        }
        148 => {
            pc_ = 149;
        }
        149 => {
            v24 = h::sub32(rd::<u32>(fr.at(-0xf0)), v28);
            pc_ = 112;
        }
        150 => {
            pc_ = if (v28 != (3i32 as u32)) { 153 } else { 154 };
        }
        151 => {
            pc_ = if (v25 != (0i32 as u64)) { 163 } else { 164 };
        }
        152 => {
            pc_ = 51;
        }
        153 => {
            pc_ = if (v28 != (4i32 as u32)) { 156 } else { 157 };
        }
        154 => {
            pc_ = 155;
        }
        155 => {
            pc_ = if (((((call!(0x1af2020)) as u8)) as i32) != 0i32) { 160 } else { 161 };
        }
        156 => {
            pc_ = 159;
        }
        157 => {
            pc_ = 158;
        }
        158 => {
            v24 = h::sub32(rd::<u32>(fr.at(-0xf0)), (2i32 as u32));
            pc_ = 112;
        }
        159 => {
            v29 = rd::<u32>(v18.wrapping_add(0xc));
            pc_ = if (v29 != (1i32 as u32)) { 172 } else { 173 };
        }
        160 => {
            pc_ = 159;
        }
        161 => {
            pc_ = 162;
        }
        162 => {
            pc_ = 152;
        }
        163 => {
            pc_ = if (((((call!(0x1af2080)) as u8)) as i32) != 0i32) { 166 } else { 167 };
        }
        164 => {
            pc_ = 165;
        }
        165 => {
            pc_ = 152;
        }
        166 => {
            pc_ = 159;
        }
        167 => {
            pc_ = 168;
        }
        168 => {
            pc_ = 165;
        }
        169 => {
            pc_ = 51;
        }
        170 => {
            pc_ = 171;
        }
        171 => {
            pc_ = 159;
        }
        172 => {
            pc_ = if (v29 != (2i32 as u32)) { 175 } else { 176 };
        }
        173 => {
            let t67_ = (v13.wrapping_sub(v15) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xc0), t67_);
            let t69_ = (v14.wrapping_sub(v16) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xbc), t69_);
            pc_ = if (((((rd::<u8>(rd::<u64>(fr.at(-0xc0)))) as u32) ^ v17) & (1i32 as u32)) == (0i32 as u32)) { 195 } else { 196 };
        }
        174 => {
            pc_ = 51;
        }
        175 => {
            pc_ = if (v29 != (3i32 as u32)) { 178 } else { 179 };
        }
        176 => {
            v34 = (v13.wrapping_sub(v15) ^ 0xffffffffu32);
            v35 = (v14.wrapping_sub(v16) ^ 0xffffffffu32);
            let t59_ = v34; wr::<u32>(fr.at(-0xb8), t59_);
            let t61_ = v35; wr::<u32>(fr.at(-0xb4), t61_);
            pc_ = if (((((rd::<u8>(rd::<u64>(fr.at(-0xb8)))) as u32) ^ v17) & (1i32 as u32)) == (0i32 as u32)) { 192 } else { 193 };
        }
        177 => {
            pc_ = 174;
        }
        178 => {
            pc_ = if (v29 != (4i32 as u32)) { 181 } else { 182 };
        }
        179 => {
            pc_ = 180;
        }
        180 => {
            let t55_ = (v13.wrapping_sub(v15) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xa8), t55_);
            let t57_ = (v14.wrapping_sub(v16) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xa4), t57_);
            v32 = rd::<u8>(rd::<u64>(fr.at(-0xa8)));
            v33 = ((((v32 as u32) ^ v17)) as u8);
            pc_ = if (((v33 as i32) & 1i32) == 0i32) { 186 } else { 187 };
        }
        181 => {
            pc_ = 184;
        }
        182 => {
            pc_ = 183;
        }
        183 => {
            let t51_ = (v13.wrapping_sub(v15) ^ 0xffffffffu32); wr::<u32>(fr.at(-0xa0), t51_);
            let t53_ = (v14.wrapping_sub(v16) ^ 0xffffffffu32); wr::<u32>(fr.at(-0x9c), t53_);
            v30 = rd::<u8>(rd::<u64>(fr.at(-0xa0)));
            v31 = (((((v30 as u64) & 0xffffffffffffff00u64) | ((((((v30 as u32) ^ v17)) as u8)) as u64))) as u8);
            pc_ = 185;
        }
        184 => {
            v36 = rd::<u32>(v18.wrapping_add(0x30));
            pc_ = if (v36 != (1i32 as u32)) { 201 } else { 202 };
        }
        185 => {
            pc_ = if (((v31 as i32) & 1i32) == 0i32) { 198 } else { 199 };
        }
        186 => {
            pc_ = if (((((call!(0x1af2190, (((v32 as u64) & 0xffffffffffffff00u64) | (v33 as u64)))) as u8)) as i32) == 0i32) { 189 } else { 190 };
        }
        187 => {
            pc_ = 188;
        }
        188 => {
            pc_ = 177;
        }
        189 => {
            pc_ = 184;
        }
        190 => {
            pc_ = 191;
        }
        191 => {
            pc_ = 188;
        }
        192 => {
            let t63_ = v34; wr::<u32>(fr.at(-0xb0), t63_);
            let t65_ = v35; wr::<u32>(fr.at(-0xac), t65_);
            v31 = ((((rd::<u32>(rd::<u64>(fr.at(-0xb0))) ^ v17)).wrapping_shr(3)) as u8);
            pc_ = 185;
        }
        193 => {
            pc_ = 194;
        }
        194 => {
            pc_ = 177;
        }
        195 => {
            pc_ = 184;
        }
        196 => {
            pc_ = 197;
        }
        197 => {
            pc_ = 174;
        }
        198 => {
            pc_ = 51;
        }
        199 => {
            pc_ = 200;
        }
        200 => {
            pc_ = 184;
        }
        201 => {
            pc_ = if (v36 == (2i32 as u32)) { 204 } else { 205 };
        }
        202 => {
            v37 = h::sub32(rd::<u32>(fr.at(-0xec)), v36);
            pc_ = 207;
        }
        203 => {
            pc_ = if ((((((((rd::<u8>(v18.wrapping_add(0x35))) as i32) | ((rd::<u8>(v18.wrapping_add(0x34))) as i32))) as u8)) as i32) == 0i32) { 211 } else { 212 };
        }
        204 => {
            v37 = h::sub32(rd::<u32>(fr.at(-0xec)), v36);
            pc_ = 207;
        }
        205 => {
            pc_ = 206;
        }
        206 => {
            pc_ = 203;
        }
        207 => {
            pc_ = if h::cond_ne(v37) { 208 } else { 209 };
        }
        208 => {
            pc_ = 51;
        }
        209 => {
            pc_ = 210;
        }
        210 => {
            pc_ = 203;
        }
        211 => {
            pc_ = if ((((((((rd::<u8>(v18.wrapping_add(0x37))) as i32) | ((rd::<u8>(v18.wrapping_add(0x36))) as i32))) as u8)) as i32) == 0i32) { 214 } else { 215 };
        }
        212 => {
            v41 = ((((((((rd::<u8>((v18.wrapping_add((((rd::<u8>(fr.at(-0xf4))) as u64)).wrapping_shr(3))).wrapping_add((0x34i32 as u64)))) as i32) & ((((((1i32 as u32)).wrapping_shl(((((((((((rd::<u8>(fr.at(-0xf4))) as i32) & 7i32)) as u8)) as i32) & 0x1fi32)) as u32))) as u8)) as i32))) as u8)) as i32) == 0i32);
            pc_ = if !v41 { 256 } else { 257 };
        }
        213 => {
            pc_ = 51;
        }
        214 => {
            v38 = rcx;
            pc_ = if (rd::<u32>(v18.wrapping_add(0x38)) <= (0i32 as u32)) { 217 } else { 218 };
        }
        215 => {
            v40 = rd::<u8>(fr.at(-0xf8));
            pc_ = if (((v40 as i32) < 0x10i32) && ((((((((rd::<u8>((v18.wrapping_add(((v40 as u64)).wrapping_shr(3))).wrapping_add((0x36i32 as u64)))) as i32) & ((((((1i32 as u32)).wrapping_shl((((((((((v40 as i32) & 7i32)) as u8)) as i32) & 0x1fi32)) as u32))) as u8)) as i32))) as u8)) as i32) != 0i32)) { 235 } else { 236 };
        }
        216 => {
            pc_ = 213;
        }
        217 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 220 } else { 221 };
        }
        218 => {
            pc_ = if (((((call!(0x1adb7f0, v38, v18.wrapping_add(0x38), rd::<u64>((fr.at(-0x98)).wrapping_add(0x8)))) as u8)) as i32) != 0i32) { 226 } else { 227 };
        }
        219 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 216;
        }
        220 => {
            let t71_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t71_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        221 => {
            pc_ = 222;
        }
        222 => {
            let t73_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t73_);
            let t75_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t75_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t77_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t77_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t79_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t79_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 223 } else { 224 };
        }
        223 => {
            let t81_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t81_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        224 => {
            pc_ = 225;
        }
        225 => {
            pc_ = 219;
        }
        226 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 229 } else { 230 };
        }
        227 => {
            pc_ = 228;
        }
        228 => {
            pc_ = 219;
        }
        229 => {
            let t83_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t83_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        230 => {
            pc_ = 231;
        }
        231 => {
            let t85_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t85_);
            let t87_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t87_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t89_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t89_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t91_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t91_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 232 } else { 233 };
        }
        232 => {
            let t93_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t93_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        233 => {
            pc_ = 234;
        }
        234 => {
            pc_ = 228;
        }
        235 => {
            v38 = rcx;
            pc_ = if (rd::<u32>(v18.wrapping_add(0x38)) <= (0i32 as u32)) { 238 } else { 239 };
        }
        236 => {
            pc_ = 237;
        }
        237 => {
            pc_ = 216;
        }
        238 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 241 } else { 242 };
        }
        239 => {
            pc_ = if (((((call!(0x1adb7f0, v38, v18.wrapping_add(0x38), rd::<u64>((fr.at(-0x98)).wrapping_add(0x8)))) as u8)) as i32) == 0i32) { 247 } else { 248 };
        }
        240 => {
            pc_ = 237;
        }
        241 => {
            let t95_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t95_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        242 => {
            pc_ = 243;
        }
        243 => {
            let t97_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t97_);
            let t99_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t99_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t101_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t101_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t103_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t103_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 244 } else { 245 };
        }
        244 => {
            let t105_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t105_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        245 => {
            pc_ = 246;
        }
        246 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 240;
        }
        247 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 249;
        }
        248 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 250 } else { 251 };
        }
        249 => {
            pc_ = 240;
        }
        250 => {
            let t107_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t107_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        251 => {
            let t109_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t109_);
            let t111_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t111_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t113_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t113_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t115_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t115_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 253 } else { 254 };
        }
        252 => {
            pc_ = 249;
        }
        253 => {
            let t117_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t117_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        254 => {
            pc_ = 255;
        }
        255 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 252;
        }
        256 => {
            pc_ = if ((((((((rd::<u8>(v18.wrapping_add(0x37))) as i32) | ((rd::<u8>(v18.wrapping_add(0x36))) as i32))) as u8)) as i32) == 0i32) { 259 } else { 260 };
        }
        257 => {
            pc_ = 258;
        }
        258 => {
            pc_ = 213;
        }
        259 => {
            v38 = rcx;
            pc_ = if (rd::<u32>(v18.wrapping_add(0x38)) <= (0i32 as u32)) { 262 } else { 263 };
        }
        260 => {
            v40 = rd::<u8>(fr.at(-0xf8));
            pc_ = if (((v40 as i32) < 0x10i32) && ((((((((rd::<u8>((v18.wrapping_add(((v40 as u64)).wrapping_shr(3))).wrapping_add((0x36i32 as u64)))) as i32) & ((((((1i32 as u32)).wrapping_shl((((((((((v40 as i32) & 7i32)) as u8)) as i32) & 0x1fi32)) as u32))) as u8)) as i32))) as u8)) as i32) != 0i32)) { 280 } else { 281 };
        }
        261 => {
            pc_ = 258;
        }
        262 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 265 } else { 266 };
        }
        263 => {
            pc_ = if (((((call!(0x1adb7f0, v38, v18.wrapping_add(0x38), rd::<u64>((fr.at(-0x98)).wrapping_add(0x8)))) as u8)) as i32) != 0i32) { 271 } else { 272 };
        }
        264 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 261;
        }
        265 => {
            let t119_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t119_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        266 => {
            pc_ = 267;
        }
        267 => {
            let t121_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t121_);
            let t123_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t123_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t125_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t125_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t127_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t127_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 268 } else { 269 };
        }
        268 => {
            let t129_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t129_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        269 => {
            pc_ = 270;
        }
        270 => {
            pc_ = 264;
        }
        271 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 274 } else { 275 };
        }
        272 => {
            pc_ = 273;
        }
        273 => {
            pc_ = 264;
        }
        274 => {
            let t131_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t131_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        275 => {
            pc_ = 276;
        }
        276 => {
            let t133_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t133_);
            let t135_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t135_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t137_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t137_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t139_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t139_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 277 } else { 278 };
        }
        277 => {
            let t141_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t141_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        278 => {
            pc_ = 279;
        }
        279 => {
            pc_ = 273;
        }
        280 => {
            v38 = rcx;
            pc_ = if (rd::<u32>(v18.wrapping_add(0x38)) <= (0i32 as u32)) { 283 } else { 284 };
        }
        281 => {
            pc_ = 282;
        }
        282 => {
            pc_ = 261;
        }
        283 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 286 } else { 287 };
        }
        284 => {
            pc_ = if (((((call!(0x1adb7f0, v38, v18.wrapping_add(0x38), rd::<u64>((fr.at(-0x98)).wrapping_add(0x8)))) as u8)) as i32) == 0i32) { 292 } else { 293 };
        }
        285 => {
            pc_ = 282;
        }
        286 => {
            let t143_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t143_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        287 => {
            pc_ = 288;
        }
        288 => {
            let t145_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t145_);
            let t147_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t147_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t149_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t149_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t151_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t151_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 289 } else { 290 };
        }
        289 => {
            let t153_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t153_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        290 => {
            pc_ = 291;
        }
        291 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 285;
        }
        292 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 294;
        }
        293 => {
            pc_ = if (rd::<u32>(v18.wrapping_add(0x50)) != (1i32 as u32)) { 295 } else { 296 };
        }
        294 => {
            pc_ = 285;
        }
        295 => {
            let t155_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t155_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        296 => {
            let t157_ = (((((rd::<u8>(v38.wrapping_add(0xf))) as i32) | 0x20i32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t157_);
            let t159_ = rd::<u32>(call!(0x1aae030, v38, fr.at(-0x98))); wr::<u32>(fr.at(-0xd8), t159_);
            call!(0x1b76730, fr.at(-0x88), fr.at(-0xd8), 0x59i32, img(0x3b5b470), v18.wrapping_add(0x60));
            let t161_ = img(0x28a1db0); wr::<u64>(fr.at(-0x88), t161_);
            call!(0x1a9cf60, v38, fr.at(-0x88));
            v39 = rd::<u8>(v38.wrapping_add(0xf));
            let t163_ = ((((v39 as i32) & 0x9fi32)) as u8); wr::<u8>(v38.wrapping_add(0xf), t163_);
            call!(0x1b7b740, fr.at(-0x88));
            pc_ = if (((v39 as i32) & 0x40i32) != 0i32) { 298 } else { 299 };
        }
        297 => {
            pc_ = 294;
        }
        298 => {
            let t165_ = ((rd::<u32>(fr.at(-0xe8))) as u8); wr::<u8>(rdx.wrapping_add((1i32 as u64)), t165_);
            return (((((0i32 as u32)).wrapping_sub((((rd::<u64>(v18.wrapping_add(0x58)) > (0i32 as u64))) as u32))).wrapping_add((2i32 as u32))) as u64);
        }
        299 => {
            pc_ = 300;
        }
        300 => {
            v13 = ((rd::<u64>(img(0x339feb8))) as u32);
            v14 = rd::<u32>(img(0x339febc));
            v15 = rd::<u32>(img(0x32c51f8));
            v16 = rd::<u32>(img(0x32c403c));
            v17 = rd::<u32>(img(0x32c3850));
            pc_ = 297;
        }
        _ => unreachable!(),
    } }
});


/// The duration of the track at `entry` (scaled by the owner's rate unless flag bit 9) clipped to the frames left of the
/// running clip, never below the minimum at img+0x2643304. rax is left as the frame count, xmm0 is the result.
port!(0x1c16870, clipped_duration_1c16870(owner: u64, entry: u64) -> u64 {
    let mut duration = f32::from_bits(r32(entry + 0x44));
    if (r32(entry + 0xb0) >> 9) & 1 == 0 {
        duration *= f32::from_bits(r32(owner + 0x20));
    }
    let clip = call!(0x11bc0e0, r64(r64(owner + 0x18) + 0x98), r32(entry + 0x98));
    let mut limit = f32::from_bits(r32(img(0x2643310)));
    let mut rax = clip;
    if clip != 0 {
        let frames = r32(clip + 0x18).wrapping_sub(r32(clip + 0x14));
        rax = frames as u64;
        if frames as i32 > 1 {
            rax = (frames - 1) as u64;
            limit = (frames - 1) as i32 as f32;
        }
    }
    let minimum = f32::from_bits(r32(img(0x2643304)));
    let result = if !(duration >= minimum) {
        minimum
    } else if !(limit >= duration) {
        limit
    } else {
        duration
    };
    XMM[0] = result.to_bits() as u128;
    rax
});

/// Refreshes the actor and reschedules its two timed effects when either is set, then re-links it in the scene.
port!(0x1c0ffe0, refresh_timed_effects_1c0ffe0(actor: u64) -> u64 {
    let fr = Frame::exact(0x58);
    callp!(r64(r64(actor) + 0x458), actor);
    if r32(actor + 0x458) != 0 || r32(actor + 0x45c) != 0 {
        let start = fr.at(-0x38);
        callp!(r64(r64(actor) + 0x4c0), actor, start, 3u32);
        let speed = callp!(f32; r64(r64(actor) + 0x4b8), actor);
        let scene = call!(0x1ac2dc0, r64(actor + 0x28));
        call!(0x1c13700, scene, r32(actor + 0x458), start, speed);
        if callp!(r64(r64(actor) + 0x4b0), actor) as u8 != 0 {
            let end = fr.at(-0x28);
            callp!(r64(r64(actor) + 0x2a8), actor, end);
            let speed = callp!(f32; r64(r64(actor) + 0x4a8), actor);
            let scene = call!(0x1ac2dd0, r64(actor + 0x28));
            call!(0x1c13700, scene, r32(actor + 0x45c), end, speed);
        }
    }
    // tail jump
    call!(0x1ac21b0, r64(actor + 0x28), actor)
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
