//! Hand ports: vector math, small glue and tear-down functions the converter refused.
use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port};
use core::arch::x86_64::*;

/// shufps of a register with itself.
macro_rules! shuf { ($v:expr, $m:literal) => {{ let v = $v; _mm_shuffle_ps::<$m>(v, v) }} }
/// x + y + z of a vector, in every lane (the engine's order: y + x + z).
#[inline(always)] unsafe fn sum3(v: __m128) -> __m128 { _mm_add_ps(_mm_add_ps(shuf!(v, 0x55), shuf!(v, 0)), shuf!(v, 0xaa)) }
#[inline(always)] unsafe fn low(v: __m128) -> f32 { _mm_cvtss_f32(v) }
#[inline(always)] unsafe fn to_u128(v: __m128) -> u128 { core::mem::transmute(v) }
#[inline(always)] unsafe fn from_u128(v: u128) -> __m128 { core::mem::transmute(v) }

/// initialises a body record (position, normalised orientation, name, flags) from its description
port!(0x16deb20, body_init(body: u64, desc: u64) -> u64 {
    let q: __m128 = rd(desc + 0x10);
    let square = _mm_mul_ps(q, q);
    let half: __m128 = rd(img(0x3abb3a0));
    let length = _mm_add_ps(_mm_add_ps(_mm_add_ps(shuf!(square, 0x55), shuf!(square, 0)), shuf!(square, 0xaa)), shuf!(square, 0xff));
    let scaled = _mm_mul_ps(half, length);
    let root = _mm_rsqrt_ps(length);
    let error = _mm_mul_ps(_mm_mul_ps(root, root), scaled);
    let unit = _mm_mul_ps(_mm_add_ps(_mm_mul_ps(_mm_sub_ps(half, error), root), root), q);
    wr(body + 0x10, unit);
    let position: u128 = r128(desc);
    w128(body + 0x20, position);
    w32(body + 0x158, 0xffff_ffff);
    w32(body + 0x15c, 0);
    w32(body + 0x160, 0xffff_ffff);
    let bit = ((r8(desc + 0x36) << 2) ^ r8(body + 8)) & 4;
    w8(body + 8, r8(body + 8) ^ bit);
    w64(body + 0x150, r64(desc + 0x40));
    if r64(desc + 0x38) != 0 {
        let mut i = 0u64;
        'name: while (i as i64) < 0xf {
            for k in 0..5 {
                let c = r8(r64(desc + 0x38) + i + k);
                w8(body + 0x18f + i + k, c);
                if c == 0 { break 'name; }
            }
            i += 5;
        }
        w8(body + 0x19e, 0);
    } else {
        w8(body + 0x18f, 0);
    }
    let kind = (r32(desc + 0x20) ^ r32(body + 4)) & 7;
    let position: u128 = r128(body + 0x20);
    w32(body + 4, r32(body + 4) ^ kind);
    let bit = (r8(desc + 0x35) ^ r8(body + 8)) & 1;
    w8(body + 8, r8(body + 8) ^ bit);
    let flags = r8(desc + 0x34);
    let flags = ((flags.wrapping_add(flags) ^ r8(body + 8)) & 2) ^ r8(body + 8);
    w8(body + 8, flags);
    let flags = ((r8(desc + 0x36) & 1) << 2) | (flags & 0xe3);
    wr(body + 0x60, unit);
    wr(body + 0x90, unit);
    let plain = r8(body + 4) & 7 == 0;
    w8(body + 8, flags);
    w128(body + 0x70, 0);
    w128(body + 0xa0, 0);
    w128(body + 0x50, position);
    w128(body + 0x80, position);
    w32(body + 0x170, r32(desc + 0x24));
    w32(body + 0x174, r32(desc + 0x28));
    w32(body + 0x178, r32(desc + 0x2c));
    let result = r32(desc + 0x30);
    for at in [0xb0, 0xf0, 0xc0, 0x100, 0xd0, 0x110, 0xe0, 0x120] { w128(body + at, 0); }
    w32(body + 0x16c, result);
    for at in [0x130, 0x140, 0x30, 0x40] { w128(body + at, 0); }
    w32(body + 0x188, 0);
    w32(body + 0x17c, 0);
    let scale = if plain { r32(img(0x263ffc8)) } else { 0 };
    w32(body + 0x164, scale);
    w32(body + 0x168, scale);
    w16(body + 0x18c, r16(body + 0x18c).wrapping_add(1));
    w64(body + 0x180, 0);
    w8(body + 0x18e, 0);
    result as u64
});
/// sets the vector at +0x30 of the body behind a handle, if it is finite and the body is not of kind 2
port!(0x16e1bb0, body_set_vector(handle: u64, value: u64) -> u64 {
    let world = handle >> 0x30;
    if world >= 0x80 { return world; }
    let table = r64(img(0x3abaf60) + world * 8);
    let index = handle as u32;
    if table == 0 || index == 0xffff_ffff || (index as i32) < 0 || index as i32 >= i32r(table + 0x284) { return world; }
    let bodies = r64(table + 0x278);
    let index64 = index as i32 as i64 as u64;
    let body = bodies.wrapping_add(index64.wrapping_mul(0x1a0));
    if r32(body) != index || (handle >> 32) as u16 != r16(body + 0x18c) { return index64; }
    let v: __m128 = rd(value);
    let exponent: __m128 = rd(img(0x3abb390));
    let mask = _mm_movemask_ps(_mm_cmpeq_ps(_mm_and_ps(v, exponent), exponent)) as u32;
    if mask & 7 != 0 { return mask as u64; }
    let kind = r32(body + 4);
    let result = (kind & 0xffff_ff00) | (kind & 7);
    if kind & 7 == 2 { return result as u64; }
    wr(body + 0x30, v);
    result as u64
});

/// aligned allocation through the installed hook, or the runtime's
port!(0x16e24b0, aligned_alloc_hooked(size: u64, align: u64, a3: u64, a4: u64, a5: u64) -> u64 {
    let hook = r64(img(0x3abaf40));
    if hook != 0 { return callp!(hook, size, align, a3, a4, a5); }
    call!(0x1a4dcd8, size as i32 as i64 as u64, align as i32 as i64 as u64)
});

/// aligned free through the installed hook, or the runtime's
port!(0x16e24d0, aligned_free_hooked(block: u64, a2: u64, a3: u64, a4: u64) -> u64 {
    let hook = r64(img(0x3abaf48));
    if hook != 0 { return callp!(hook, block, a2, a3, a4); }
    call!(0x1a4dcbc, block)
});

/// bounds (min, max) of a sphere (offset, radius) under a 4x3 transform
port!(0x16ef2a0, sphere_bounds(shape: u64, out: u64, transform: u64) -> u64 {
    let centre: __m128 = rd(shape + 0x10);
    let radius = shuf!(_mm_load_ss(shape.wrapping_add(0xc) as *const f32), 0);
    let y = _mm_mul_ps(shuf!(centre, 0x55), rd::<__m128>(transform + 0x10));
    let x = _mm_mul_ps(shuf!(centre, 0), rd::<__m128>(transform));
    let z = _mm_mul_ps(shuf!(centre, 0xaa), rd::<__m128>(transform + 0x20));
    let at = _mm_add_ps(_mm_add_ps(_mm_add_ps(y, x), z), rd::<__m128>(transform + 0x30));
    let min = _mm_sub_ps(at, radius);
    wr(out + 0x10, _mm_add_ps(at, radius));
    wr(out, min);
    out
});

/// volume of a capsule (two centres, radius)
port!(0x16ef590, capsule_volume(shape: u64, out: u64) -> u64 {
    let axis = _mm_sub_ps(rd::<__m128>(shape + 0x20), rd::<__m128>(shape + 0x10));
    let r = shuf!(_mm_load_ss((shape + 0xc) as *const f32), 0);
    let length = _mm_sqrt_ps(sum3(_mm_mul_ps(axis, axis)));
    let disc = _mm_mul_ps(_mm_mul_ps(rd::<__m128>(img(0x3abb3d0)), r), r);
    let ball = _mm_mul_ps(rd::<__m128>(img(0x3abb3f0)), rd::<__m128>(img(0x3abb3e0)));
    let cylinder = _mm_mul_ps(length, disc);
    let ball = _mm_mul_ps(_mm_mul_ps(_mm_mul_ps(_mm_mul_ps(ball, rd::<__m128>(img(0x3abb440))), r), r), r);
    wr(out, _mm_add_ps(cylinder, ball));
    out
});

/// volume of a sphere (radius at +0xc)
port!(0x16ef600, sphere_volume(shape: u64, out: u64) -> u64 {
    let ball = _mm_mul_ps(rd::<__m128>(img(0x3abb440)), rd::<__m128>(img(0x3abb3f0)));
    let r = shuf!(_mm_load_ss((shape + 0xc) as *const f32), 0);
    let ball = _mm_mul_ps(ball, rd::<__m128>(img(0x3abb3e0)));
    wr(out, _mm_mul_ps(_mm_mul_ps(_mm_mul_ps(ball, r), r), r));
    out
});

/// normal, edge sum, centroid and plane offset of a face given by its half-edge loop
port!(0x1700d00, face_plane(face: u64) -> u64 {
    let mut edge = r64(face);
    let zero = _mm_setzero_ps();
    wr(face + 0x30, zero);
    wr(face + 0x20, zero);
    w32(face + 0x60, 0);
    let first: __m128 = rd(r64(edge));
    let count = loop {
        let point = r64(edge);
        let next = r64(edge + 0x18);
        edge = next;
        let a = _mm_sub_ps(rd::<__m128>(point), first);
        let b = _mm_sub_ps(rd::<__m128>(r64(next)), first);
        let one = _mm_mul_ps(shuf!(b, 0xc9), shuf!(a, 0xd2));
        let two = _mm_mul_ps(shuf!(b, 0xd2), shuf!(a, 0xc9));
        wr(face + 0x20, _mm_add_ps(_mm_sub_ps(two, one), rd::<__m128>(face + 0x20)));
        wr(face + 0x30, _mm_add_ps(rd::<__m128>(face + 0x30), a));
        let count = r32(face + 0x60).wrapping_add(1);
        w32(face + 0x60, count);
        if next == r64(face) { break count; }
    };
    let normal: __m128 = rd(face + 0x20);
    wr(face + 0x40, sum3(_mm_mul_ps(normal, normal)));
    let normal: __m128 = rd(face + 0x20);
    let length = sum3(_mm_mul_ps(normal, normal));
    let mask = _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(img(0x3abb480)), length));
    let unit = if mask == 0xf { _mm_div_ps(normal, _mm_sqrt_ps(length)) } else { zero };
    wr(face + 0x20, unit);
    let share = _mm_div_ss(_mm_load_ss(img(0x263ffc8) as *const f32), _mm_cvtsi32_ss(_mm_setzero_ps(), count as i32));
    let centre = _mm_add_ps(_mm_mul_ps(shuf!(share, 0), rd::<__m128>(face + 0x30)), first);
    wr(face + 0x30, centre);
    wr(face + 0x50, sum3(_mm_mul_ps(centre, unit)));
    mask as u64
});

/// the face of a list that sees the point from furthest away (null if none does)
port!(0x17017b0, hull_furthest_face(vertex: u64) -> u64 {
    let mut face = r64(vertex + 0xc38);
    if face == 0 { return 0; }
    let hull = r64(face + 0x28);
    let mut found = 0u64;
    let mut best = _mm_setzero_ps();
    loop {
        if r64(face + 0x28) != hull { break; }
        let dot = sum3(_mm_mul_ps(rd::<__m128>(face), rd::<__m128>(hull + 0x20)));
        let distance = _mm_sub_ps(dot, rd::<__m128>(hull + 0x50));
        if _mm_movemask_ps(_mm_cmplt_ps(best, distance)) == 0xf { best = distance; found = face; }
        face = r64(face + 0x20);
        if face == 0 { break; }
    }
    found
});

/// the longest of the hull's points from the origin
port!(0x170bd60, hull_radius(hull: u64) -> f32 {
    let count = i32r(hull + 0x40) as i64;
    let mut most = _mm_setzero_ps();
    if count > 0 {
        let mut at = r64(hull + 0x20);
        for _ in 0..count {
            let p: __m128 = rd(at);
            at += 0x10;
            let square = sum3(_mm_mul_ps(p, p));
            most = _mm_max_ss(most, _mm_move_ss(_mm_setzero_ps(), square));
        }
    }
    low(_mm_sqrt_ss(most))
});

/// the smallest depth of the hull's centre below its planes
port!(0x170bdc0, hull_inner_radius(hull: u64) -> f32 {
    let count = i32r(hull + 0x44);
    let mut least = _mm_load_ss(img(0x2643310) as *const f32);
    if count > 0 {
        let mut at = r64(hull + 0x28);
        let centre: __m128 = rd(hull + 0x10);
        for _ in 0..count {
            let plane: __m128 = rd(at);
            at += 0x10;
            let offset = shuf!(plane, 0xff);
            let depth = _mm_sub_ss(offset, sum3(_mm_mul_ps(plane, centre)));
            least = _mm_min_ss(least, _mm_move_ss(_mm_setzero_ps(), depth));
        }
    }
    low(least)
});

/// sine and cosine of a small angle as a pair; larger angles go on to the full routine
port!(0x1a22390, sincos_small(x: u128) -> u128 {
    let x = from_u128(x);
    let magnitude = _mm_and_ps(_mm_move_ss(x, x), rd::<__m128>(img(0x2885be0)));
    if low(magnitude) >= rd::<f32>(img(0x2885c10)) {
        let shifted = _mm_add_ss(_mm_move_ss(_mm_setzero_ps(), magnitude), _mm_load_ss(img(0x2885c20) as *const f32));
        return call!(u128; 0x1a23600, to_u128(_mm_unpacklo_ps(x, shifted)));
    }
    let square = _mm_mul_ps(_mm_mul_ps(magnitude, magnitude), rd::<__m128>(img(0x2885c00)));
    let cosine = _mm_sub_ps(_mm_load_ss(img(0x2885bf0) as *const f32), square);
    to_u128(_mm_unpacklo_ps(x, cosine))
});

/// forwards to the default handler or one of two others, unless the value at hand is the default one
port!(0x1aacb90, send_value_changed_8(node: u64, value: u64, a3: u64, a4: u64) -> u64 {
    let pending = r64(node + 0xc8);
    let default = img(0x1aa0750);
    w128(node + 0x90, r128(value));
    w64(node + 0xa0, r64(value + 0x10));
    let head = r64(value);
    let zero = |v: u64| r32(v + 8) == 0 && r32(v + 0xc) == 0 && r32(v + 0x10) == 0;
    let is_default = head == default && head != 0 && zero(value);
    if pending != 0 {
        if (r8(node + 8) as i8) < 0 {
            if head == default && (head == 0 || zero(value)) { return default; }
            return call!(0x1ac6810, r64(node + 0x28), node, head);
        }
        if head != default || (head != 0 && !zero(value)) { return default; }
        return call!(0x1ac6330, r64(node + 0x28), node, head, a4);
    }
    if head == default && (head == 0 || zero(value)) { return default; }
    // the piece at 0x1ac1f80: note the node as waiting and link it into the list
    let list = r64(node + 0x28);
    let link = node + 0xc8;
    if r64(link) == 0 { w32(list + 0x510, r32(list + 0x510).wrapping_add(1)); }
    call!(0x1ac35a0, list + 0x30, link)
});

/// the same for the node kind with its value at +0x78
port!(0x1aad4e0, send_value_changed_9(node: u64, value: u64, a3: u64, a4: u64) -> u64 {
    let pending = r64(node + 0xb0);
    let default = img(0x1aa0750);
    w128(node + 0x78, r128(value));
    w64(node + 0x88, r64(value + 0x10));
    let head = r64(value);
    let zero = |v: u64| r32(v + 8) == 0 && r32(v + 0xc) == 0 && r32(v + 0x10) == 0;
    if pending != 0 {
        if r8(node + 9) & 4 != 0 {
            if head == default && (head == 0 || zero(value)) { return default; }
            return call!(0x1ac6930, r64(node + 0x28), node, head);
        }
        if head != default || (head != 0 && !zero(value)) { return default; }
        return call!(0x1ac6640, r64(node + 0x28), node, head, a4);
    }
    if head == default && (head == 0 || zero(value)) { return default; }
    call!(0x1ac2090, r64(node + 0x28), node)
});

/// sets or clears a flag bit of +9 (stored inverted) and marks the node changed
#[inline(always)] unsafe fn set_inverted_flag(node: u64, on: u8, bit: u32) -> u64 {
    let flags = r8(node + 9);
    let wanted = on ^ 1;
    if (flags >> bit) & 1 == wanted { return wanted as u64; }
    let flags = if on != 0 { flags & !(1 << bit) } else { flags | (1 << bit) };
    w8(node + 9, flags);
    call!(0x1ab14a0, node, on as u64)
}
port!(0x1aad610, node_set_flag6(node: u64, on: u64) -> u64 { set_inverted_flag(node, on as u8, 6) });
port!(0x1aad650, node_set_flag7(node: u64, on: u64) -> u64 { set_inverted_flag(node, on as u8, 7) });

/// frees every list and block of a container through its own free hooks, then the container
port!(0x164ce20, container_destroy(this: u64) {
    if this == 0 { return; }
    let free = |p: u64| { let release = r64(this + 0x28); callp!(release, p); };
    let mut page = r64(this + 0x2d8);
    loop {
        if page == 0 {
            page = r64(this + 0x2e0);
            if page == 0 { break; }
            w64(this + 0x2e0, 0);
        }
        let current = page;
        page = r64(current);
        free(r64(current + 0x40));
        let mut item = r64(current + 0x50);
        while item != 0 {
            let data = r64(item + 0x20);
            let next = r64(item + 8);
            free(data);
            free(item);
            item = next;
        }
        free(current);
    }
    let mut block = r64(this + 0x260);
    loop {
        if block == 0 {
            block = r64(this + 0x268);
            if block == 0 { break; }
            w64(this + 0x268, 0);
        }
        let current = block;
        block = r64(block + 0x10);
        free(current);
    }
    for list in [0x2f0u64, 0x2e8] {
        let mut item = r64(this + list);
        while item != 0 {
            let data = r64(item + 0x20);
            let next = r64(item + 8);
            free(data);
            free(item);
            item = next;
        }
    }
    for (list, pool) in [(0x328u64, 0x350u64), (0x330, 0x350), (0x358, 0x380), (0x360, 0x380)] {
        let mut item = r64(this + list);
        while item != 0 {
            let table = r64(this + pool);
            let next = r64(item);
            let release = r64(table + 0x10);
            callp!(release, item);
            item = next;
        }
    }
    if r8(this + 0x3a8) == 0 {
        let shared = r64(this + 0x2c8);
        if shared != 0 { call!(0x1650800, shared, (r64(this + 0x398) == 0) as u8, this + 0x18); }
    }
    for at in [0x308u64, 0x388, 0x10, 0x58, 0x310, 0x1f8] { free(r64(this + at)); }
    let hook = r64(this + 0x210);
    if hook != 0 { callp!(hook, r64(this + 0x200)); }
    free(this);
});

/// whether any byte of the word is zero
#[inline(always)] fn zero_in(w: u64) -> bool { w.wrapping_sub(0x0101_0101_0101_0101) & !w & 0x8080_8080_8080_8080 != 0 }

/// the floating point control word of the runtime (abstract bits) from MXCSR
port!(0x1a5c3c0, fp_control_word() -> u64 {
    let mx = _mm_getcsr();
    let denormal: u32 = match mx & 0x8040 { 0x8000 => 0xc00, 0x40 => 0x800, 0x8040 => 0x400, _ => 0 };
    let rounding: u32 = match mx & 0x6000 { 0 => 0, 0x2000 => 0x100, 0x4000 => 0x200, _ => 0x300 };
    let bit = |k: u32| (mx >> k) & 1;
    let masks = bit(8) << 5 | bit(7) << 4 | bit(9) << 3 | bit(10) << 2 | bit(11) << 1 | bit(12) | rounding | denormal;
    (((masks << 0x16) & 0xc000_0000) | ((masks & 0x3f) << 0x18) | masks) as u64
});


/// puts exception flags given in the runtime's bit order (top byte) back into MXCSR
port!(0x1a5c65c, fp_set_status_word(status: u32) -> u64 {
    let d = (status >> 0x18) & 0x3f;
    let bit = |k: u32| (d >> k) & 1;
    let flags = bit(0) << 5 | bit(1) << 4 | bit(2) << 3 | bit(3) << 2 | bit(4) | bit(5) << 1;
    let mx = (_mm_getcsr() & 0xffff_ffc0) | (flags & 0x3f);
    _mm_setcsr(mx);
    mx as u64
});

/// ldmxcsr
port!(0x1a5ddd0, set_mxcsr(value: u32) { _mm_setcsr(value); });

/// stmxcsr
port!(0x1a5ddc0, get_mxcsr() -> u64 { _mm_getcsr() as u64 });

/// raises the given exception flags in MXCSR
port!(0x1a5c77c, fp_raise_flags(flags: u32) -> u64 {
    let now = call!(u32; 0x1a5ddc0);
    call!(0x1a5ddd0, now | (flags & 0x3f))
});

/// frees the two entries of a slot array: clears the first and releases it, or passes on to the second
port!(0x1a8b580, slots_push_clear(this: u64, value: u64) -> u64 {
    if r32(this + 0x10) == 2 { return call!(0x3df3c0, this + 0x28, value); }
    w64(this + r32(this + 0x10) as u64 * 8 + 0x18, 0);
    let count = r32(this + 0x10);
    w32(this + 0x10, count.wrapping_add(1));
    let slot = this + 0x18 + count as u64 * 8;
    w64(slot, 0);
    call!(0x634460, slot, value)
});

/// destroys a shape of the collision world: its node, its proxy and the shape itself
port!(0x16eb2c0, shape_destroy(shape: u64, world: u64) {
    let mut link = r32(shape + 0x38);
    while link != 0xffff_ffff {
        let nodes = r64(world + 0x2d8);
        let index = (link as i32) >> 1;
        let offset = (index as i64 as u64).wrapping_mul(0x58);
        let side = (((link & 1) as u64) + 1) << 4;
        link = r32(side.wrapping_add(offset).wrapping_add(nodes));
        call!(0x16edec0, nodes.wrapping_add(offset), world);
        let free = r32(world + 0x2ec);
        w32(r64(world + 0x2d8).wrapping_add(offset), free);
        let high = i32r(world + 0x2f0);
        w32(world + 0x2ec, index as u32);
        let high = if index >= high { index.wrapping_add(1) } else { high };
        w32(world + 0x2e0, r32(world + 0x2e0).wrapping_sub(1));
        w32(world + 0x2f0, high as u32);
    }
    let proxy = r32(shape + 0x70);
    if proxy != 0xffff_ffff {
        call!(0x1702e40, world + 8, proxy);
        w32(shape + 0x70, 0xffff_ffff);
    }
    let geometry = r64(shape + 0x28);
    let size = match r32(geometry + 8) {
        0 => 0x20u32,
        1 => 0x30,
        3 => 0x70,
        4 => match r32(geometry + 0x10) { 0 => 0xa0, 1 => 0x38, _ => 0 },
        _ => 0,
    };
    if size != 0 {
        let destroy = r64(r64(geometry));
        callp!(destroy, geometry, 0u32);
        call!(0x1703740, world + 0x68, geometry, size, 0u8);
    }
    w64(shape + 0x28, 0);
});

/// appends what a source writes to a string buffer (grown and zeroed first)
port!(0x17e69a0, string_append_from(source: u64, buffer: u64) -> u64 {
    let start = i32r(buffer + 8) as i64 as u64;
    let size_of = r64(r64(source) + 0x40);
    let wanted = callp!(i32; size_of, source);
    let total = (wanted as u32).wrapping_add(start as u32) as i32 as i64 as u64;
    let mut length = r64(buffer + 8);
    if total < length {
        w8(total.wrapping_add(r64(buffer)), 0);
        w64(buffer + 8, total);
        length = total;
    } else {
        let grow = total - length;
        call!(0x2c2140, buffer, total);
        if grow != 0 { call!(0x1a28750, r64(buffer).wrapping_add(r64(buffer + 8)), 0u8, grow); }
        w8(total.wrapping_add(r64(buffer)), 0);
        w64(buffer + 8, total);
        length = total;
    }
    let data = if length == 0 { 0 } else { r64(buffer) };
    let at = data.wrapping_add(start);
    let write = r64(r64(source) + 0x50);
    let mut result = callp!(write, source, at);
    let end = result;
    if end.wrapping_sub(at) != wanted as i64 as u64 {
        let size_of = r64(r64(source) + 0x40);
        let now = callp!(u32; size_of, source);
        result = call!(0x17e6a90, wanted as u32, now, (end as u32).wrapping_sub(at as u32));
    }
    (result & !0xff) | 1
});

/// makes an object through a descriptor's factory and hands it over the descriptor's resource
port!(0x146e780, descriptor_create(desc: u64) -> u64 {
    if desc == 0 { return 0; }
    let make = r64(desc + 0x80);
    if make == 0 { return 0; }
    let object = callp!(make);
    if object != 0 {
        let init = r64(r64(object) + 0x50);
        w8(object + 0x13, r8(desc + 0x28));
        callp!(init, object, desc);
        let resource = r64(desc + 8);
        if resource != 0 {
            let retain = r64(r64(resource) + 0x10);
            callp!(retain, resource);
        }
        let old = r64(object + 8);
        if old != 0 {
            let release = r64(r64(old) + 0x18);
            callp!(release, old);
        }
        w64(object + 8, r64(desc + 8));
    }
    object
});

/// bounds of a hull's points under a transform, grown by its radius
port!(0x170ccf0, hull_bounds(hull: u64, out: u64, transform: u64) -> u64 {
    let count = i32r(hull + 0x40);
    let mut least: __m128 = rd(img(0x3abb4a0));
    let mut most = _mm_sub_ps(_mm_setzero_ps(), least);
    let mut at = r64(hull + 0x20);
    if count > 0 {
        let x: __m128 = rd(transform);
        let y: __m128 = rd(transform + 0x10);
        let z: __m128 = rd(transform + 0x20);
        let t: __m128 = rd(transform + 0x30);
        for _ in 0..count {
            let p: __m128 = rd(at);
            at += 0x10;
            let a = _mm_mul_ps(shuf!(p, 0), x);
            let b = _mm_mul_ps(shuf!(p, 0x55), y);
            let c = _mm_mul_ps(shuf!(p, 0xaa), z);
            let moved = _mm_add_ps(_mm_add_ps(_mm_add_ps(a, b), c), t);
            least = _mm_min_ps(least, moved);
            most = _mm_max_ps(most, moved);
        }
    }
    let radius = shuf!(_mm_load_ss((hull + 0xc) as *const f32), 0);
    wr(out, _mm_sub_ps(least, radius));
    wr(out + 0x10, _mm_add_ps(radius, most));
    out
});

/// zx + yx + zy of an extent, in every lane
#[inline(always)] unsafe fn half_area(d: __m128) -> __m128 {
    let (x, y, z) = (shuf!(d, 0), shuf!(d, 0x55), shuf!(d, 0xaa));
    _mm_add_ps(_mm_add_ps(_mm_mul_ps(z, x), _mm_mul_ps(y, x)), _mm_mul_ps(z, y))
}
#[inline(always)] unsafe fn area(d: __m128) -> __m128 { let h = half_area(d); _mm_add_ps(h, h) }

/// inserts a leaf into the box tree (surface area heuristic), then rebalances and refits its ancestors
port!(0x1703f10, tree_insert_leaf(tree: u64, leaf: u32, a3: u64) {
    if (leaf as i32) < 0 { return; }
    let leaf = leaf as i32 as i64;
    if i32r(tree + 8) <= leaf as i32 { return; }
    let nodes = r64(tree);
    let node = |nodes: u64, k: i64| nodes.wrapping_add((k as u64) << 6);
    if r32(node(nodes, leaf) + 0x2c) != 0xffff_ffff { return; }
    let mut index = i32r(tree + 0x14) as i64;
    if index == -1 {
        w32(tree + 0x14, leaf as u32);
        w32(node(nodes, leaf) + 0x28, index as u32);
        return;
    }
    let least: __m128 = rd(node(nodes, leaf));
    let most: __m128 = rd(node(nodes, leaf) + 0x10);
    if r32(node(nodes, index) + 0x2c) != 0xffff_ffff {
        loop {
            let n = node(nodes, index);
            let max: __m128 = rd(n + 0x10);
            let min: __m128 = rd(n);
            let size = _mm_sub_ps(max, min);
            let one = i32r(n + 0x2c) as i64;
            let two = i32r(n + 0x30) as i64;
            let grown = _mm_sub_ps(_mm_max_ps(max, most), _mm_min_ps(min, least));
            let old = area(size);
            let combined = area(grown);
            let cost = _mm_add_ps(combined, combined);
            let inherited = _mm_add_ps(_mm_sub_ps(combined, old), _mm_sub_ps(combined, old));
            let descend = |child: i64| {
                let c = node(nodes, child);
                let grown = if r32(c + 0x2c) == 0xffff_ffff {
                    let low = _mm_min_ps(least, rd::<__m128>(c));
                    area(_mm_sub_ps(_mm_max_ps(most, rd::<__m128>(c + 0x10)), low))
                } else {
                    let high: __m128 = rd(c + 0x10);
                    let size = _mm_sub_ps(high, rd::<__m128>(c));
                    let grown = _mm_sub_ps(_mm_max_ps(most, high), _mm_min_ps(least, rd::<__m128>(c)));
                    _mm_sub_ps(area(grown), area(size))
                };
                _mm_add_ps(grown, inherited)
            };
            let first = descend(one);
            let second = descend(two);
            if _mm_movemask_ps(_mm_cmplt_ps(cost, _mm_min_ps(first, second))) == 0xf { break; }
            index = if _mm_movemask_ps(_mm_cmplt_ps(first, second)) == 0xf { one as i32 as i64 } else { two as i32 as i64 };
            if r32(node(nodes, index) + 0x2c) == 0xffff_ffff { break; }
        }
    }
    let sibling = index as u32;
    let above = i32r(node(nodes, index) + 0x28) as i64;
    let parent = call!(i32; 0x1703790, tree) as i64;
    let nodes = r64(tree);
    let p = node(nodes, parent);
    let s = node(nodes, index);
    let l = node(nodes, leaf);
    let parent = parent as u32;
    w32(p + 0x28, above as u32);
    w64(p + 0x20, 0);
    wr(p, _mm_min_ps(least, rd::<__m128>(s)));
    wr(p + 0x10, _mm_max_ps(most, rd::<__m128>(s + 0x10)));
    w32(p + 0x34, r32(s + 0x34).wrapping_add(1));
    if above != -1 {
        let a = node(r64(tree), above);
        if r32(a + 0x2c) == sibling { w32(a + 0x2c, parent); } else { w32(a + 0x30, parent); }
    }
    w32(p + 0x2c, sibling);
    w32(p + 0x30, leaf as u32);
    w32(s + 0x28, parent);
    w32(l + 0x28, parent);
    if above == -1 { w32(tree + 0x14, parent); }
    let mut at = parent;
    while at != 0xffff_ffff {
        let top = call!(i32; 0x17038c0, tree, at) as i64;
        let nodes = r64(tree);
        let n = node(nodes, top);
        let two = i32r(n + 0x30) as i64;
        let one = i32r(n + 0x2c) as i64;
        let (h2, h1) = (i32r(node(nodes, two) + 0x34), i32r(node(nodes, one) + 0x34));
        w32(n + 0x34, (h1.max(h2)).wrapping_add(1) as u32);
        let base = r64(tree);
        let low = _mm_min_ps(rd::<__m128>(node(base, one)), rd::<__m128>(node(base, two)));
        wr(node(base, top), low);
        let high = _mm_max_ps(rd::<__m128>(node(base, one) + 0x10), rd::<__m128>(node(base, two) + 0x10));
        wr(node(base, top) + 0x10, high);
        at = r32(node(r64(tree), top) + 0x28);
    }
});

/// adds a point to the convex hull under construction: removes the faces that see it, fans new faces from the horizon
/// to it, merges what is not convex and hands the orphaned points to the new faces
port!(0x1700200, hull_add_point(builder: u64, vertex: u64) {
    let pool = builder + 0xc80;
    w64(builder + 0xc40, 0);
    let face = r64(vertex + 0x28);
    if vertex == r64(face + 8) {
        let next = r64(vertex + 0x20);
        let same = next != 0 && r64(next + 0x28) == face;
        w64(face + 8, if same { next } else { 0 });
    }
    let previous = r64(vertex + 0x18);
    if previous != 0 { w64(previous + 0x20, r64(vertex + 0x20)); }
    let next = r64(vertex + 0x20);
    if next != 0 { w64(next + 0x18, r64(vertex + 0x18)); }
    if vertex == r64(builder + 0xc38) { w64(builder + 0xc38, r64(vertex + 0x20)); }
    w64(vertex + 0x18, 0);
    w64(vertex + 0x20, 0);
    w64(vertex + 0x28, 0);
    w32(builder + 0x420, 0);
    w32(builder + 0xc28, 0);
    call!(0x1701c50, builder, vertex, 0u64, face);

    // one new face per horizon edge, joined to each other in a ring
    let mut last = 0u64;
    let mut first = 0u64;
    let mut k = 0i32;
    if i32r(builder + 0x420) > 0 {
        loop {
            let slot = builder + 0x428 + 8 * k as u64;
            let edge = r64(slot - 0x408);
            let tail = r64(r64(edge + 0x18));
            let head = r64(edge);
            let made = call!(0x17016a0, pool, vertex, head, tail);
            w64(slot, made);
            w64(made + 0x18, r64(builder + 0x10));
            let front = r64(builder + 0x10);
            if front != 0 { w64(front + 0x10, made); }
            w64(builder + 0x10, made);
            let start = r64(made);
            let side = r64(start + 0x18);
            let twin = r64(edge + 0x20);
            w64(side + 0x20, twin);
            w64(twin + 0x20, side);
            let back = r64(side + 0x10);
            if last != 0 {
                w64(back + 0x20, last);
                w64(last + 0x20, back);
            } else {
                first = back;
            }
            last = r64(side + 0x18);
            k += 1;
            if k >= i32r(builder + 0x420) { break; }
        }
    }
    w64(last + 0x20, first);
    w64(first + 0x20, last);

    // drop the faces the point sees, keeping their points as orphans
    if i32r(builder + 0xc28) > 0 {
        let mut k = 0i32;
        loop {
            let slot = builder + 0x828 + 8 * k as u64;
            let dead = r64(slot);
            let points = r64(dead + 8);
            if points != 0 {
                let mut tail = points;
                let mut next = r64(points + 0x20);
                if next != 0 {
                    while r64(next + 0x28) == dead {
                        tail = next;
                        next = r64(next + 0x20);
                        if next == 0 { break; }
                    }
                }
                let before = r64(points + 0x18);
                if before != 0 { w64(before + 0x20, r64(tail + 0x20)); }
                let after = r64(tail + 0x20);
                if after != 0 { w64(after + 0x18, r64(points + 0x18)); }
                if points == r64(builder + 0xc38) { w64(builder + 0xc38, r64(tail + 0x20)); }
                w64(points + 0x18, 0);
                w64(tail + 0x20, 0);
                w64(tail + 0x20, r64(builder + 0xc40));
                w64(builder + 0xc40, points);
                w64(dead + 8, 0);
            }
            let left = r64(dead + 0x10);
            if left != 0 { w64(left + 0x18, r64(dead + 0x18)); }
            let right = r64(dead + 0x18);
            if right != 0 { w64(right + 0x10, r64(dead + 0x10)); }
            if dead == r64(builder + 0x10) { w64(builder + 0x10, r64(dead + 0x18)); }
            let mut edge = r64(dead);
            if edge != 0 {
                loop {
                    let next = r64(edge + 0x18);
                    call!(0x1703740, pool, edge, 0x28u32, 0u8);
                    edge = next;
                    if next == r64(dead) || next == 0 { break; }
                }
            }
            w64(dead, 0);
            call!(0x1703740, pool, dead, 0x70u32, 0u8);
            w64(slot, 0);
            k += 1;
            if k >= i32r(builder + 0xc28) { break; }
        }
    }

    // merge new faces that are not convex with a neighbour: first the large ones, then those marked for a second pass
    if i32r(builder + 0x420) > 0 {
        let mut k = 0i32;
        loop {
            let face = r64(builder + 0x428 + 8 * k as u64);
            if r32(face + 0x68) == 0 {
                while call!(u8; 0x1701820, builder, face, 0u64) != 0 {}
            }
            k += 1;
            if k >= i32r(builder + 0x420) { break; }
        }
    }
    if i32r(builder + 0x420) > 0 {
        let mut k = 0i32;
        loop {
            let face = r64(builder + 0x428 + 8 * k as u64);
            if r32(face + 0x68) == 3 {
                w32(face + 0x68, 0);
                while call!(u8; 0x1701820, builder, face, 1u64) != 0 {}
            }
            k += 1;
            if k >= i32r(builder + 0x420) { break; }
        }
    }

    // give each orphan to the new face that sees it from furthest away
    let mut orphan = r64(builder + 0xc40);
    while orphan != 0 {
        let count = i32r(builder + 0x420);
        let following = r64(orphan + 0x20);
        let mut best: __m128 = rd(builder + 0xc70);
        let mut found = 0u64;
        for k in 0..count.max(0) as u64 {
            let face = r64(builder + 0x428 + 8 * k);
            if r32(face + 0x68) == 1 { continue; }
            let dot = sum3(_mm_mul_ps(rd::<__m128>(face + 0x20), rd::<__m128>(orphan)));
            let distance = _mm_sub_ps(dot, rd::<__m128>(face + 0x50));
            if _mm_movemask_ps(_mm_cmplt_ps(best, distance)) == 0xf { best = distance; found = face; }
        }
        if found != 0 {
            w64(orphan + 0x28, found);
            let head = r64(found + 8);
            if head == 0 {
                w64(orphan + 0x18, 0);
                w64(orphan + 0x20, r64(builder + 0xc38));
                let top = r64(builder + 0xc38);
                if top != 0 { w64(top + 0x18, orphan); }
                w64(builder + 0xc38, orphan);
            } else {
                w64(orphan + 0x18, r64(head + 0x18));
                let before = r64(head + 0x18);
                if before == 0 { w64(builder + 0xc38, orphan); } else { w64(before + 0x20, orphan); }
                w64(orphan + 0x20, head);
                w64(head + 0x18, orphan);
            }
            w64(found + 8, orphan);
        } else {
            w64(orphan + 0x28, 0);
            w64(orphan + 0x18, 0);
            w64(orphan + 0x20, 0);
        }
        orphan = following;
    }

    // free the faces the merging removed
    let mut merged = r64(builder + 0xc30);
    w64(builder + 0xc40, 0);
    w32(builder + 0x420, 0);
    while merged != 0 {
        let mut edge = r64(merged);
        let following = r64(merged + 0x18);
        if edge != 0 {
            loop {
                let next = r64(edge + 0x18);
                call!(0x1703740, pool, edge, 0x28u32, 0u8);
                edge = next;
                if next == r64(merged) || next == 0 { break; }
            }
        }
        w64(merged, 0);
        call!(0x1703740, pool, merged, 0x70u32, 0u8);
        merged = following;
    }
    w64(builder + 0xc30, 0);
});

/// frees the per-entry blocks of four parallel arrays and empties them
port!(0x15589d0, arrays_free_entries(this: u64) -> u64 {
    let count_of = r64(r64(this) + 0xc8);
    let mut count = callp!(count_of, this);
    let mut k = 0u32;
    if count as u32 != 0 {
        loop {
            let at = k as u64 * 8;
            for array in [0x78u64, 0x90, 0xa8, 0xc0] { call!(0x1a21c20, r64(at + r64(this + array)), 0x20u64); }
            k += 1;
            let count_of = r64(r64(this) + 0xc8);
            count = callp!(count_of, this);
            if k >= count as u32 { break; }
        }
    }
    for length in [0x68u64, 0x80, 0x98, 0xb0] {
        if r32(this + length) >= 1 { w32(this + length, 0); }
    }
    count
});

/// moves an actor under a new parent (not under itself or a descendant) and carries over what depends on the parent
port!(0x1454e20, actor_set_parent(actor: u64, parent: u64) {
    if parent == 0 || parent == actor { return; }
    let f = Frame::exact(0x68);
    let old = r64(actor + 0x50);
    if old == parent { return; }
    let mut at = parent;
    loop {
        if at == actor { return; }
        at = r64(at + 0x50);
        if at == 0 { break; }
    }
    if (old != 0 && r8(old + 0x49) & 0x10 != 0) || r8(parent + 0x49) & 0x10 != 0 {
        w64(f.at(-0x48), actor);
        w64(f.at(-0x40), parent);
        call!(0x143e000, img(0x2f865b8), f.at(-0x48));
        return;
    }
    if old != 0 {
        let from = call!(0x143ce00, actor);
        let to = call!(0x143ce00, parent);
        if from != to {
            w64(f.at(-0x10), to);
            let table = r64(actor);
            w64(f.at(-0x20), 0);
            w64(f.at(-0x30), 0);
            w64(f.at(-0x38), img(0x27d96f8));
            w32(f.at(-0x28), 0xffff_ffff);
            w64(f.at(-0x18), from);
            let notify = r64(table + 0x230);
            callp!(notify, actor, f.at(-0x38));
        }
    }
    w64(actor + 0x50, parent);
    let query = r64(r64(parent) + 0x48);
    let kind = callp!(u8; query, parent, 1u8);
    call!(0x1454b80, actor, kind);
    let flags = r8(r64(actor + 0x50) + 0x48);
    let shown = if (flags >> 1) & 1 == 0 { 0u8 } else { (flags >> 6) & 1 };
    call!(0x14545d0, actor, shown);
    let now = r64(actor + 0x50);
    let on = r8(now + 0x49) & 4 != 0 || (r8(now + 0x48) as i8) < 0;
    call!(0x1454720, actor, on as u8);
    call!(0x14595c0, actor);
    if old != 0 { call!(0x1458e80, old); }
    call!(0x1458e80, parent);
    call!(0x14575a0, actor, 1u8);
});

/// the word at +0x38 of the component of kind 13
port!(0x1a9cbb0, component13_value(actor: u64) -> u64 {
    let cache = r64(actor + 0x2f0);
    let mut part = if cache != 0 { r64(cache + 0x68) } else { 0 };
    if part == 0 { part = call!(0x1befb80, 0xdu32); }
    r32(part + 0x38) as u64
});

/// the address of the data at +0x38 of the component of kind 4
port!(0x1a9c040, component4_data(actor: u64) -> u64 {
    let cache = r64(actor + 0x2f0);
    let mut part = if cache != 0 { r64(cache + 0x20) } else { 0 };
    if part == 0 { part = call!(0x1befb80, 4u32); }
    part.wrapping_add(0x38)
});

/// takes the points outside a face away from it: each goes to the given face if that one sees it, else to the orphans
port!(0x1701d30, hull_release_points(builder: u64, face: u64, into: u64) -> u64 {
    let points = r64(face + 8);
    if points == 0 { return 0; }
    let mut next = r64(points + 0x20);
    let mut tail = points;
    while next != 0 && r64(next + 0x28) == face {
        tail = next;
        next = r64(next + 0x20);
    }
    let before = r64(points + 0x18);
    if before != 0 { w64(before + 0x20, r64(tail + 0x20)); }
    let after = r64(tail + 0x20);
    if after != 0 { w64(after + 0x18, r64(points + 0x18)); }
    if points == r64(builder + 0xc38) { w64(builder + 0xc38, r64(tail + 0x20)); }
    w64(points + 0x18, 0);
    w64(tail + 0x20, 0);
    let result = if into == 0 {
        w64(tail + 0x20, r64(builder + 0xc40));
        w64(builder + 0xc40, points);
        points
    } else {
        let mut point = points;
        while point != 0 {
            let following = r64(point + 0x20);
            let position: __m128 = rd(point);
            w64(point + 0x20, 0);
            w64(point + 0x18, 0);
            w64(point + 0x28, 0);
            let dot = sum3(_mm_mul_ps(position, rd::<__m128>(into + 0x20)));
            let distance = _mm_sub_ps(dot, rd::<__m128>(into + 0x50));
            if _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(builder + 0xc70), distance)) == 0xf {
                call!(0x1700190, builder, point, into);
            } else {
                w64(point + 0x20, r64(builder + 0xc40));
                w64(builder + 0xc40, point);
            }
            point = following;
        }
        0
    };
    w64(face + 8, 0);
    result
});

/// marks points that lie within the tolerance (a fraction of the cloud's extent) of an earlier one and packs the rest
port!(0x1700920, points_weld(cloud: u64, tolerance: u64) -> u64 {
    let count = r32(cloud + 8);
    if count == 0 { return 0; }
    let fraction: __m128 = rd(tolerance);
    if _mm_movemask_ps(_mm_cmple_ps(fraction, _mm_setzero_ps())) == 0xf { return count as u64; }
    let mut least: __m128 = rd(img(0x3abb4a0));
    let mut most = _mm_sub_ps(_mm_setzero_ps(), least);
    if count as i32 > 0 {
        let at = r64(cloud);
        for k in 0..count as u64 {
            let p: __m128 = rd(at + 0x40 * k);
            least = _mm_min_ps(least, p);
            most = _mm_max_ps(most, p);
        }
    }
    let near = _mm_mul_ps(_mm_sub_ps(most, least), fraction);
    let mut count = count as i32;
    if count > 0 {
        let mut i = 0i32;
        loop {
            let points = r64(cloud);
            let at = 0x40 * i as u64;
            if r8(points + at + 0x30) == 0 {
                let p: __m128 = rd(points + at);
                let mut j = i.wrapping_add(1);
                if j < count {
                    loop {
                        let other = r64(cloud) + 0x40 * j as u64;
                        if r8(other + 0x30) == 0 {
                            let d = _mm_sub_ps(rd::<__m128>(other), p);
                            let size = _mm_max_ps(_mm_sub_ps(_mm_setzero_ps(), d), d);
                            if _mm_movemask_ps(_mm_cmplt_ps(size, near)) & 7 == 7 { w8(other + 0x30, 1); }
                        }
                        count = i32r(cloud + 8);
                        j = j.wrapping_add(1);
                        if j >= count { break; }
                    }
                }
            }
            i += 1;
            if i >= count { break; }
        }
    }
    let mut kept = 0u32;
    let mut result = count as u32 as u64;
    if count > 0 {
        let mut k = 0i32;
        result = 0;
        let mut to = 0u64;
        loop {
            let points = r64(cloud);
            if r8(result + points + 0x30) == 0 {
                kept = kept.wrapping_add(1);
                for part in [0u64, 0x10, 0x20, 0x30] {
                    let v = r128(result + points + part);
                    w128(to + points + part, v);
                }
                to += 0x40;
            }
            k += 1;
            result += 0x40;
            if k >= i32r(cloud + 8) { break; }
        }
    }
    w32(cloud + 8, kept);
    result
});

/// volume (at +0xc50) and centre of mass (at +0xc60) of the hull's faces
port!(0x1700b60, hull_mass(builder: u64) -> u64 {
    let mut face = r64(builder + 0x10);
    let mut volume = _mm_setzero_ps();
    let mut centre = _mm_setzero_ps();
    while face != 0 {
        let start = r64(face);
        let p0: __m128 = rd(r64(start));
        let second = r64(start + 0x18);
        let square = _mm_mul_ps(p0, p0);
        let mut edge = r64(second + 0x18);
        let mut p1: __m128 = rd(r64(second));
        loop {
            let point = r64(edge);
            edge = r64(edge + 0x18);
            let a = _mm_sub_ps(p1, p0);
            let pair = _mm_add_ps(p1, p0);
            let p2: __m128 = rd(point);
            let b = _mm_sub_ps(p2, p0);
            let one = _mm_mul_ps(shuf!(b, 0xc9), shuf!(a, 0xd2));
            let two = _mm_mul_ps(shuf!(b, 0xd2), shuf!(a, 0xc9));
            let sum = _mm_add_ps(pair, p2);
            let inner = _mm_mul_ps(pair, p1);
            p1 = p2;
            let normal = _mm_sub_ps(two, one);
            let inner = _mm_add_ps(inner, square);
            let tail = _mm_mul_ps(sum, p2);
            let weighted = _mm_mul_ps(shuf!(sum, 0), shuf!(normal, 0));
            let inner = _mm_add_ps(inner, tail);
            volume = _mm_add_ps(volume, weighted);
            centre = _mm_add_ps(centre, _mm_mul_ps(inner, normal));
            if edge == start { break; }
        }
        face = r64(face + 0x18);
    }
    let half: __m128 = rd(img(0x3abb3a0));
    let sixth: __m128 = rd(img(0x282f950));
    let volume = _mm_mul_ps(volume, sixth);
    let quarter = _mm_mul_ps(half, half);
    wr(builder + 0xc50, volume);
    let length = sum3(_mm_mul_ps(volume, volume));
    let mask = _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(img(0x3abb480)), length));
    if mask == 0xf {
        let reciprocal = _mm_rcp_ps(volume);
        let scale = _mm_mul_ps(_mm_mul_ps(quarter, sixth), centre);
        let square = _mm_mul_ps(_mm_mul_ps(reciprocal, reciprocal), volume);
        let reciprocal = _mm_sub_ps(_mm_add_ps(reciprocal, reciprocal), square);
        wr(builder + 0xc60, _mm_mul_ps(reciprocal, scale));
    } else {
        wr(builder + 0xc60, _mm_setzero_ps());
    }
    mask as u64
});

/// shufps of two registers
macro_rules! shuf2 { ($a:expr, $b:expr, $m:literal) => { _mm_shuffle_ps::<$m>($a, $b) } }

/// the 4x3 transform (three rotation columns and the position) of a quaternion and a position
#[inline(always)] unsafe fn transform_of(q: __m128, position: u64) -> [__m128; 4] {
    let ones: __m128 = rd(img(0x27b8450));
    let twice = _mm_add_ps(q, q);
    let turned = shuf!(q, 0xd0);
    let w = shuf!(q, 0xff);
    let products = _mm_mul_ps(q, twice);
    let diagonal = _mm_sub_ps(ones, _mm_and_ps(shuf!(products, 0xc1), rd::<__m128>(img(0x3abb3b0))));
    let second = _mm_and_ps(shuf!(products, 0xda), rd::<__m128>(img(0x3abb3b0)));
    let one = _mm_mul_ps(turned, shuf!(twice, 0xe6));
    let diagonal = _mm_sub_ps(diagonal, second);
    let two = _mm_mul_ps(w, shuf!(twice, 0xc9));
    let sum = _mm_add_ps(two, one);
    let difference = _mm_sub_ps(one, two);
    let mixed = shuf!(shuf2!(sum, difference, 0x49), 0x78);
    let low = shuf2!(sum, difference, 0xa0);
    let c2 = shuf2!(diagonal, mixed, 0x4c);
    let c1 = shuf2!(diagonal, mixed, 0xed);
    let at: __m128 = rd(position);
    let low = shuf!(low, 0x88);
    let c0 = shuf!(c2, 0x78);
    let c1 = shuf!(c1, 0x72);
    let c2 = shuf2!(low, diagonal, 0xe4);
    [c0, c1, c2, at]
}

/// takes a free shape slot of the world, builds it from the description and links it to the body
port!(0x16deda0, body_add_shape(body: u64, world: u64, desc: u64) -> u64 {
    let f = Frame::exact(0x78);
    let index = call!(i32; 0x16de700, world + 0x2b8);
    if index == -1 { return index as u32 as u64; }
    let shape = r64(world + 0x2b8).wrapping_add((index as i64 as u64).wrapping_mul(9) << 4);
    w32(shape + 0x6c, index as u32);
    call!(0x16eafc0, shape, world, desc);
    w32(shape + 0x80, 1);
    w32(shape + 0x40, r32(body));
    w32(shape + 0x44, r32(body + 0x158));
    w32(body + 0x15c, r32(body + 0x15c).wrapping_add(1));
    let attached = r8(body + 8) & 4 != 0;
    w32(body + 0x158, index as u32);
    if attached {
        let m = transform_of(rd(body + 0x10), body + 0x20);
        for k in 0..4 { wr(f.at(-0x58) + 0x10 * k as u64, m[k]); }
        call!(0x16eb270, shape, world, f.at(-0x58));
    }
    w8(world + 0x4d0, r8(world + 0x4d0) | 1);
    if r8(body + 4) & 7 == 0 { call!(0x16df3f0, body, world); }
    index as u32 as u64
});

/// rotates a vector by a quaternion (given with its two shuffles): v + 2 q x (q x v + w v)
#[inline(always)] unsafe fn turn(q: __m128, v: __m128) -> __m128 {
    let (left, right) = (shuf!(q, 0xc9), shuf!(q, 0xd2));
    let weighted = _mm_mul_ps(shuf!(q, 0xff), v);
    let inner = _mm_add_ps(_mm_sub_ps(_mm_mul_ps(shuf!(v, 0xd2), left), _mm_mul_ps(shuf!(v, 0xc9), right)), weighted);
    let outer = _mm_sub_ps(_mm_mul_ps(shuf!(inner, 0xd2), left), _mm_mul_ps(shuf!(inner, 0xc9), right));
    _mm_add_ps(_mm_add_ps(outer, outer), v)
}
/// x, y, z and a zero from three floats
#[inline(always)] unsafe fn load3(at: u64) -> __m128 {
    let z = _mm_load_ss((at + 8) as *const f32);
    let y = _mm_load_ss((at + 4) as *const f32);
    let x = _mm_load_ss(at as *const f32);
    _mm_unpacklo_ps(_mm_unpacklo_ps(x, z), _mm_unpacklo_ps(y, _mm_setzero_ps()))
}

/// copies a convex hull, scaled, rotated and moved, with arrays from the given arena or the heap
port!(0x170c8d0, hull_clone_transformed(to: u64, from: u64, transform: u64, scale: f32, arena: u64) {
    let _f = Frame::exact(0x68);
    let centre = load3(from + 0x20);
    let factor = shuf!(_mm_set_ss(scale), 0);
    let centre = _mm_mul_ps(centre, factor);
    let moved = _mm_add_ps(turn(rd(transform), centre), rd::<__m128>(transform + 0x10));
    wr(to + 0x10, moved);
    let square = scale * scale;
    let vertices = r32(from + 0x2c);
    w32(to + 0x40, vertices);
    w32(to + 0x44, r32(from + 0x30));
    w32(to + 0x48, r32(from + 0x34));
    let bytes = vertices << 4;
    wr(to + 0x4c, (square * scale) * rd::<f32>(from + 0x38));
    wr(to + 0x50, square * rd::<f32>(from + 0x3c));
    if arena != 0 {
        w64(to + 0x58, arena);
        w64(to + 0x20, call!(0x17033b0, arena, bytes, 0u8));
        w64(to + 0x28, call!(0x17033b0, r64(to + 0x58), r32(to + 0x44) << 4, 0u8));
        w64(to + 0x30, call!(0x17033b0, r64(to + 0x58), r32(to + 0x44), 0u8));
        w64(to + 0x38, call!(0x17033b0, r64(to + 0x58), r32(to + 0x48) << 2, 0u8));
    } else {
        let tag = img(0x263ff08);
        w64(to + 0x20, call!(0x16e24b0, bytes as u64, 0x10u64, tag, 0u64, tag));
        w64(to + 0x28, call!(0x16e24b0, (r32(to + 0x44) << 4) as u64, 0x10u64, tag, 0u64, tag));
        w64(to + 0x30, call!(0x16e24b0, r32(to + 0x44) as u64, 0x10u64, tag, 0u64, tag));
        w64(to + 0x38, call!(0x16e24b0, (r32(to + 0x48) << 2) as u64, 0x10u64, tag, 0u64, tag));
    }
    if i32r(to + 0x40) > 0 {
        let mut i = 0i32;
        loop {
            let at = i as u64;
            let q: __m128 = rd(transform);
            let v = _mm_mul_ps(load3(at * 0xc + r64(from)), factor);
            let out = _mm_add_ps(turn(q, v), rd::<__m128>(transform + 0x10));
            wr(at * 0x10 + r64(to + 0x20), out);
            i += 1;
            if i >= i32r(to + 0x40) { break; }
        }
    }
    if i32r(to + 0x44) > 0 {
        let mut i = 0i32;
        loop {
            let at = i as u64;
            let plane: __m128 = rd(at * 0x10 + r64(from + 8));
            // (x, y, z, offset * scale)
            let offset = _mm_mul_ss(shuf!(plane, 0xff), _mm_set_ss(scale));
            let tail = _mm_unpacklo_ps(shuf!(plane, 0x55), offset);
            let plane = _mm_unpacklo_ps(_mm_unpacklo_ps(plane, shuf!(plane, 0xaa)), tail);
            let q: __m128 = rd(transform);
            let normal = turn(q, plane);
            let along = _mm_mul_ps(rd::<__m128>(transform + 0x10), normal);
            let distance = _mm_add_ps(sum3(along), shuf!(plane, 0xff));
            let out = shuf!(_mm_move_ss(shuf!(normal, 0x27), distance), 0x27);
            wr(at * 0x10 + r64(to + 0x28), out);
            w8(at + r64(to + 0x30), r8(at + r64(from + 0x18)));
            i += 1;
            if i >= i32r(to + 0x44) { break; }
        }
    }
    if i32r(to + 0x48) > 0 {
        let mut i = 0i32;
        loop {
            let at = i as u64 * 4;
            w32(at + r64(to + 0x38), r32(at + r64(from + 0x10)));
            i += 1;
            if i >= i32r(to + 0x48) { break; }
        }
    }
});

/// the object behind a tagged list link (null at the list's end)
#[inline(always)] unsafe fn linked(link: u64) -> u64 {
    if link & 3 != 0 {
        if link & 1 != 0 { 0 } else { call!(0x818bd0, link & !3) }
    } else if link == 0 { 0 } else { link - 0x18 }
}

/// sets (for the whole subtree) or clears the flag bit 1 of an actor
port!(0x14575a0, actor_mark_subtree(actor: u64, on: u64) {
    let flags = r8(actor + 0x4f);
    let now = (flags >> 1) & 1 != 0;
    if now == (on as u8 != 0) { return; }
    if on as u8 == 0 {
        w8(actor + 0x4f, flags & 0xfd);
        return;
    }
    w8(actor + 0x4f, flags | 2);
    let mut child = linked(r64(actor + 0x40));
    while child != 0 {
        call!(0x14575a0, child, 1u8);
        child = linked(r64(child + 0x20));
    }
});

/// takes a list cursor (two words) out of the list it is in; `next` is what follows it
#[inline(always)] unsafe fn cursor_remove(cursor: u64, next: u64) {
    let previous = r64(cursor);
    if previous == 0 { return; }
    if previous & 1 != 0 && next & 1 != 0 {
        w64((previous & !3) + 8, 0);
        w64(previous & !3, 0);
    } else {
        w64((previous & !3) + 8, next);
        let after = r64(cursor + 8);
        let previous = r64(cursor);
        w64(after & !3, previous);
    }
}

/// sets or clears bit 7 of +0x4a of an actor, then updates the marks of its subtree and of its ancestors
port!(0x1457150, actor_set_hidden_bit(actor: u64, on: u64) {
    let on = on as u8;
    let byte = r8(actor + 0x4a);
    if (byte >> 7 != 0) == (on != 0) { return; }
    let f = Frame::exact(0x78);
    w8(actor + 0x4a, if on != 0 { byte | 0x80 } else { byte & 0x7f });
    let flags = r8(actor + 0x4f);
    if flags & 2 == 0 {
        w8(actor + 0x4f, flags | 2);
        let mut child = linked(r64(actor + 0x40));
        while child != 0 {
            call!(0x14575a0, child, 1u8);
            child = linked(r64(child + 0x20));
        }
    }
    let cursor = f.at(-0x48);
    let mut parent = r64(actor + 0x50);
    while parent != 0 {
        if on != 0 {
            let marks = r8(parent + 0x48);
            if marks & 8 != 0 { break; }
            w8(parent + 0x48, marks | 8);
        } else {
            // walk the parent's children with a cursor that stays valid while they change
            w8(f.at(-0x30), 0);
            w128(cursor, 0);
            w64(f.at(-0x38), parent + 0x38);
            let first = linked(r64(parent + 0x40));
            if first != 0 {
                let head = r64(first + 0x18);
                w64(first + 0x18, cursor | 2);
                w64(cursor, head);
                let after = r64((head & !3) + 8);
                w64(cursor + 8, after);
                w64((head & !3) + 8, cursor | 2);
            }
            let mut next;
            let blocked = 'walk: loop {
                next = r64(cursor + 8);
                loop {
                    let tag = next & 3;
                    let here = if tag == 0 {
                        if next == 0 { 0 } else { next - 0x18 }
                    } else {
                        if next & 1 != 0 { break 'walk false; }
                        call!(0x818c10, next & !3)
                    };
                    if here == 0 { break 'walk false; }
                    let child = if tag == 0 {
                        if next == 0 { 0 } else { next - 0x18 }
                    } else if next & 1 != 0 { 0 } else { call!(0x818bd0, next & !3) };
                    if (r8(child + 0x4a) as i8) < 0 || r8(child + 0x48) & 8 != 0 { break 'walk true; }
                    let step = if tag == 0 {
                        if next == 0 { 0 } else { next - 0x18 }
                    } else {
                        if next & 1 != 0 { continue; }
                        call!(0x818bd0, next & !3)
                    };
                    if step == 0 { continue; }
                    if r8(f.at(-0x30)) != 0 {
                        w8(f.at(-0x30), 0);
                        continue;
                    }
                    if r64(cursor) != 0 {
                        cursor_remove(cursor, next);
                        w64(cursor + 8, 0);
                        w64(cursor, 0);
                    }
                    let link = r64(step + 0x20);
                    w64(step + 0x20, cursor | 2);
                    let at = link & !3;
                    w64(cursor, r64(at));
                    w64(cursor + 8, link);
                    w64(at, cursor | 2);
                    break;
                }
            };
            if blocked {
                cursor_remove(cursor, next);
                break;
            }
            w8(parent + 0x48, r8(parent + 0x48) & 0xf7);
            cursor_remove(cursor, next);
        }
        parent = r64(parent + 0x50);
    }
    if call!(u8; 0x142c250, actor + 0xb8, 0x12u32) == 0 { return; }
    let entry = call!(0x142c0f0, actor + 0xb8, 0x12u32);
    if call!(u8; 0x2deb20, entry) == 0 { return; }
    let mut id = r64(img(0x3a96bc8));
    if id == 0 {
        let name = img(0x27dabf8);
        w64(f.at(-0x50), 9);
        w64(f.at(-0x58), name);
        w64(f.at(8), 0);
        let hash = call!(u32; 0x2d2f90, name, 9u64, 0x1827_3645u64);
        call!(0x2d3c30, f.at(8), f.at(-0x58), hash);
        let type_of = r64(r64(actor));
        let owner = r64(callp!(type_of, actor) + 0x18);
        id = call!(0x1f1c080, owner, f.at(8));
        if id == 0 {
            let string = r64(f.at(8));
            let rep = if string != 0 { string + 0x18 } else { img(0x2f2f7d0) };
            let mut text = rep + 8;
            if (r32(rep + 4) >> 1) & 1 != 0 { text = r64(text); }
            let length = (r32(rep) as u64) >> 2;
            w64(f.at(-0x48), text);
            w64(f.at(-0x40), length);
            id = call!(0x1f1bf70, owner, f.at(-0x48), 0u32);
        }
        let string = r64(f.at(8));
        w64(img(0x3a96bc8), id);
        if string != 0 {
            let release = r64(r64(string) + 0x18);
            callp!(release, string);
            id = r64(img(0x3a96bc8));
            w64(f.at(8), 0);
        }
    }
    call!(0x144fa80, actor, id);
});

/// stores a changed value: hands it on to the two nodes of the owner that still hold the default one
port!(0x1aae760, send_value_to_owner(this: u64, value: u64, current: u64) -> u64 {
    let head = r64(value);
    if head == r64(current) {
        if head == 0 { return 0; }
        if r32(value + 8) == r32(current + 8) && r32(value + 0xc) == r32(current + 0xc) {
            let last = r32(current + 0x10);
            if r32(value + 0x10) == last { return last as u64; }
        }
    }
    let f = Frame::exact(0x48);
    let copy = f.at(-0x28);
    let owner_of = r64(r64(this) + 0x78);
    let owner = callp!(owner_of, this);
    let default = img(0x1aa9080);
    w64(f.at(-0x20), 0);
    let first = r64(owner + 0x2278);
    if first == default && (first == 0 || (r32(owner + 0x2280) == 0 && r32(owner + 0x2284) == 0 && r32(owner + 0x2288) == 0)) {
        w128(copy, r128(value));
        w64(copy + 0x10, r64(value + 0x10));
        call!(0x1aad4e0, this, copy);
    }
    let mut second = r64(owner + 0x2290);
    w64(f.at(-0x20), 0);
    if second != default { return second; }
    if second != 0 {
        if r32(owner + 0x2298) != 0 { return second; }
        second = r64(f.at(-0x20)) >> 0x20;
        if r32(owner + 0x229c) != second as u32 || r32(owner + 0x22a0) != 0 { return second; }
    }
    w128(copy, r128(value));
    w64(copy + 0x10, r64(value + 0x10));
    call!(0x1aacb90, this, copy)
});

/// true unless the source gives a value that the actor's first component has
port!(0x1aa0a20, actor_lacks_value(actor: u64, source: u64, key: u64) -> u64 {
    let read = r64(r64(source) + 0x60);
    let name = img(0x3b5b130);
    let got = callp!(read, source, key, name, key);
    if got as u8 == 0 { return (got & !0xff) | 1; }
    let cache = r64(actor + 0x2f0);
    let mut part = if cache != 0 { r64(cache) } else { 0 };
    if part == 0 { part = call!(0x1befb80, 0u32); }
    let found = call!(0x1bf0080, part, name);
    (found & !0xff) | (found as u8 == 0) as u64
});

/// adds a box to the tree (with a small margin) and returns its leaf, or -1 if the box is empty or not finite
port!(0x1703c60, tree_add_box(tree: u64, bounds: u64, data: u64) -> u64 {
    let high: __m128 = rd(bounds + 0x10);
    let low_corner: __m128 = rd(bounds);
    let extent = _mm_sub_ps(high, low_corner);
    if !(low(extent) >= 0.0) || !(low(shuf!(extent, 0x55)) >= 0.0) { return 0xffff_ffff; }
    let exponent: __m128 = rd(img(0x3abb390));
    if _mm_movemask_ps(_mm_cmpeq_ps(_mm_and_ps(low_corner, exponent), exponent)) & 7 != 0 { return 0xffff_ffff; }
    if _mm_movemask_ps(_mm_cmpeq_ps(_mm_and_ps(high, exponent), exponent)) & 7 != 0 { return 0xffff_ffff; }
    let _f = Frame::exact(0x48);
    w8(tree + 0x20, 1);
    let leaf = call!(i32; 0x1703790, tree);
    let at = (leaf as i64 as u64) << 6;
    let corner: __m128 = rd(bounds);
    let nodes = r64(tree);
    let margin: __m128 = rd(img(0x282fd50));
    wr(at.wrapping_add(nodes), _mm_sub_ps(corner, margin));
    let nodes = r64(tree);
    wr(at.wrapping_add(nodes) + 0x10, _mm_add_ps(margin, rd::<__m128>(bounds + 0x10)));
    let nodes = r64(tree);
    w64(at.wrapping_add(nodes) + 0x20, data);
    let nodes = r64(tree);
    w32(at.wrapping_add(nodes) + 0x34, 0);
    call!(0x1703f10, tree, leaf as u32);
    w32(tree + 0x18, r32(tree + 0x18).wrapping_add(1));
    w8(tree + 0x20, 0);
    leaf as u32 as u64
});

/// takes a leaf out of the box tree: its sibling replaces the parent; the ancestors are rebalanced and refitted
port!(0x1704540, tree_remove_leaf(tree: u64, leaf: u32) {
    if (leaf as i32) < 0 { return; }
    if i32r(tree + 8) <= leaf as i32 { return; }
    let nodes = r64(tree);
    let node = |nodes: u64, k: i64| nodes.wrapping_add((k as u64) << 6);
    let l = node(nodes, leaf as i32 as i64);
    if r32(l + 0x2c) != 0xffff_ffff { return; }
    if leaf == r32(tree + 0x14) {
        w32(tree + 0x14, 0xffff_ffff);
        return;
    }
    let parent = i32r(l + 0x28) as i64;
    let p = node(nodes, parent);
    let mut sibling = r32(p + 0x2c);
    let above = i32r(p + 0x28) as i64;
    if sibling == leaf { sibling = r32(p + 0x30); }
    if above != -1 {
        let a = node(nodes, above);
        if r32(a + 0x2c) == parent as u32 { w32(a + 0x2c, sibling); } else { w32(a + 0x30, sibling); }
        w32(node(r64(tree), sibling as i32 as i64) + 0x28, above as u32);
        call!(0x1703dd0, tree, parent as u32);
        let mut at = above as u32;
        while at != 0xffff_ffff {
            let top = call!(i32; 0x17038c0, tree, at) as i64;
            let nodes = r64(tree);
            let n = node(nodes, top);
            let one = i32r(n + 0x2c) as i64;
            let two = i32r(n + 0x30) as i64;
            wr(n, _mm_min_ps(rd::<__m128>(node(nodes, one)), rd::<__m128>(node(nodes, two))));
            wr(n + 0x10, _mm_max_ps(rd::<__m128>(node(nodes, one) + 0x10), rd::<__m128>(node(nodes, two) + 0x10)));
            let nodes = r64(tree);
            let h1 = i32r(node(nodes, one) + 0x34);
            let h2 = i32r(node(nodes, two) + 0x34);
            w32(node(nodes, top) + 0x34, h1.max(h2).wrapping_add(1) as u32);
            at = r32(node(r64(tree), top) + 0x28);
        }
    } else {
        w32(tree + 0x14, sibling);
        w32(node(nodes, sibling as i32 as i64) + 0x28, 0xffff_ffff);
        call!(0x1703dd0, tree, parent as u32);
    }
});

/// rotates the taller child of a box-tree node up when the two heights differ by more than one; returns the new top
port!(0x17038c0, tree_balance(tree: u64, index: u32) -> u64 {
    let nodes = r64(tree);
    let node = |k: i32| nodes.wrapping_add((k as i64 as u64) << 6);
    let ai = index as i32;
    let a = node(ai);
    let bi = i32r(a + 0x2c);
    if bi == -1 || i32r(a + 0x34) < 2 { return index as u64; }
    let ci = i32r(a + 0x30);
    let (b, c) = (node(bi), node(ci));
    let balance = i32r(c + 0x34).wrapping_sub(i32r(b + 0x34));
    let (up, up_index, other, high) = if balance > 1 { (c, ci, b, true) } else if balance < -1 { (b, bi, c, false) } else { return index as u64; };
    let fi = i32r(up + 0x2c);
    let gi = i32r(up + 0x30);
    w32(up + 0x2c, index);
    w32(up + 0x28, r32(a + 0x28));
    w32(a + 0x28, up_index as u32);
    let pi = i32r(up + 0x28);
    if pi != -1 {
        let p = r64(tree).wrapping_add((pi as i64 as u64) << 6);
        if r32(p + 0x2c) == index { w32(p + 0x2c, up_index as u32); } else { w32(p + 0x30, up_index as u32); }
    } else {
        w32(tree + 0x14, up_index as u32);
    }
    let (f, g) = (node(fi), node(gi));
    // the taller grandchild stays with the node that moved up, the other one goes down to the old top
    let (stay, stay_index, down, down_index) = if i32r(f + 0x34) > i32r(g + 0x34) { (f, fi, g, gi) } else { (g, gi, f, fi) };
    w32(up + 0x30, stay_index as u32);
    w32(a + if high { 0x30 } else { 0x2c }, down_index as u32);
    w32(down + 0x28, index);
    let low = _mm_min_ps(rd::<__m128>(other), rd::<__m128>(down));
    wr(a, low);
    wr(a + 0x10, _mm_max_ps(rd::<__m128>(other + 0x10), rd::<__m128>(down + 0x10)));
    wr(up, _mm_min_ps(low, rd::<__m128>(stay)));
    wr(up + 0x10, _mm_max_ps(rd::<__m128>(a + 0x10), rd::<__m128>(stay + 0x10)));
    let below = i32r(other + 0x34).max(i32r(down + 0x34)).wrapping_add(1);
    w32(a + 0x34, below as u32);
    w32(up + 0x34, below.max(i32r(stay + 0x34)).wrapping_add(1) as u32);
    up_index as u32 as u64
});

/// collects the faces that see the point (to be removed) and the horizon edges around them
port!(0x1701c50, hull_find_horizon(builder: u64, vertex: u64, entry: u64, face: u64) {
    let _f = Frame::exact(0x28);
    w32(face + 0x68, 2);
    let n = i32r(builder + 0xc28) as i64 as u64;
    w64(builder.wrapping_add(n.wrapping_mul(8)) + 0x828, face);
    w32(builder + 0xc28, r32(builder + 0xc28).wrapping_add(1));
    let (stop, mut edge) = if entry != 0 {
        (entry, r64(entry + 0x18))
    } else {
        let first = r64(face);
        (first, first)
    };
    loop {
        let twin = r64(edge + 0x20);
        let across = r64(twin + 8);
        if r32(across + 0x68) == 0 {
            let dot = sum3(_mm_mul_ps(rd::<__m128>(across + 0x20), rd::<__m128>(vertex)));
            let distance = _mm_sub_ps(dot, rd::<__m128>(across + 0x50));
            if _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(builder + 0xc70), distance)) == 0xf {
                call!(0x1701c50, builder, vertex, twin, across);
            } else {
                let n = i32r(builder + 0x420) as i64 as u64;
                w64(builder.wrapping_add(n.wrapping_mul(8)) + 0x20, edge);
                w32(builder + 0x420, r32(builder + 0x420).wrapping_add(1));
            }
        }
        edge = r64(edge + 0x18);
        if edge == stop { break; }
    }
});

/// gives a value to the target and, at every large enough step of progress, calls the progress callback
port!(0x163f3e0, progress_add(this: u64, value: u64) {
    let _f = Frame::exact(0x28);
    if r8(this + 0x10) != 0 {
        let object = r64(this);
        let table = r64(object);
        if r32(this + 8).wrapping_sub(2) <= 2 {
            let write = r64(table + 0x28);
            callp!(write, object, value, 1u32, write);
        } else {
            let write = r64(table + 0x20);
            callp!(write, object, value, 1u32);
        }
    }
    let callback = r64(this + 0x58);
    if callback == 0 { return; }
    let done = r32(this + 0x64).wrapping_add(1);
    w32(this + 0x64, done);
    let fraction = done as i32 as f32 / rd::<f32>(this + 0x68);
    wr(this + 0x6c, fraction);
    if !(fraction - rd::<f32>(this + 0x70) >= rd::<f32>(this + 0x60)) { return; }
    callp!(callback, fraction);
    w32(this + 0x70, r32(this + 0x6c));
});

/// reverses the order of the `n` bytes at `at`
#[inline(always)] unsafe fn swap_bytes_at(at: u64, n: u32) {
    let (mut low, mut high) = (0u32, n - 1);
    loop {
        let top = high;
        high -= 1;
        w8(at + low as u64, r8(at + low as u64) ^ r8(at + top as u64));
        w8(at + top as u64, r8(at + top as u64) ^ r8(at + low as u64));
        w8(at + low as u64, r8(at + low as u64) ^ r8(at + top as u64));
        low += 1;
        if low >= high { break; }
    }
}
/// reads or writes an `n`-byte value of an archive (byte order swapped when the archive says so), then reports progress
#[inline(always)] unsafe fn archive_value(this: u64, value: u64, n: u32) -> u64 {
    let f = Frame::exact(0x28);
    if r8(this + 0x10) != 0 {
        if r32(this + 8).wrapping_sub(2) <= 2 {
            let mut from = value;
            if r32(this + 0xc) == 1 {
                let copy = f.at(8);
                if n == 2 { w16(copy, r16(value)); } else { w32(copy, r32(value)); }
                swap_bytes_at(copy, n);
                from = copy;
            }
            let object = r64(this);
            let write = r64(r64(object) + 0x28);
            callp!(write, object, from, n);
        } else {
            let object = r64(this);
            let read = r64(r64(object) + 0x20);
            callp!(read, object, value, n);
            if r32(this + 0xc) == 1 { swap_bytes_at(value, n); }
        }
    }
    let callback = r64(this + 0x58);
    if callback == 0 { return this; }
    let done = r32(this + 0x64).wrapping_add(n);
    w32(this + 0x64, done);
    let fraction = done as i32 as f32 / rd::<f32>(this + 0x68);
    wr(this + 0x6c, fraction);
    if !(fraction - rd::<f32>(this + 0x70) >= rd::<f32>(this + 0x60)) { return this; }
    callp!(callback, fraction);
    w32(this + 0x70, r32(this + 0x6c));
    this
}
port!(0x163f460, archive_u16(this: u64, value: u64) -> u64 { archive_value(this, value, 2) });
port!(0x163f580, archive_u32(this: u64, value: u64) -> u64 { archive_value(this, value, 4) });
port!(0x163f6f0, archive_f32(this: u64, value: u64) -> u64 { archive_value(this, value, 4) });

/// sets the style handle from a name; an empty name takes the shared empty handle
port!(0x1476b60, style_set(this: u64, name: u64) -> u8 {
    let f = Frame::exact(0x38);
    let local = f.at(-0x18);
    w128(local, r128(name));
    call!(0x1425f60, local);
    let length = r32(local + 8);
    if length == 0 {
        let guard = r32(img(0x338abb0));
        if guard & 1 == 0 {
            w64(img(0x338aba8), 0);
            w32(img(0x338abb0), guard | 1);
            call!(0x1a21ec4, img(0x25d2650));
        }
        let empty = r64(img(0x338aba8));
        if empty != 0 {
            let add_ref = r64(r64(empty) + 0x10);
            callp!(add_ref, empty);
        }
        let old = r64(this + 0x18);
        if old != 0 {
            let release = r64(r64(old) + 0x18);
            callp!(release, old);
        }
        w64(this + 0x18, r64(img(0x338aba8)));
    } else {
        let hash = call!(0x2d2f90, r64(local), length, 0x18273645u64);
        call!(0x2d3c30, this + 0x18, local, hash as u32);
    }
    let changed = r64(r64(this) + 0x188);
    callp!(changed, this, 1u8);
    1
});

/// protobuf MessageLite: writes the message into the given buffer, returns the end of it
port!(0x17e7210, message_serialize_to_array(this: u64, target: u64) -> u64 {
    let f = Frame::exact(0xa8);
    w32(f.at(0x8), 0);
    let size_of = r64(r64(this) + 0x58);
    let size = callp!(size_of, this) as i32;
    call!(0x17e9a30, f.at(-0x68), target, size as u32, 0xffffffffu32);
    call!(0x17e7300, f.at(-0x88), f.at(-0x68));
    let write = r64(r64(this) + 0x48);
    callp!(write, this, f.at(-0x88));
    if r8(f.at(-0x70)) != 0 {
        let log = call!(0x17e5890, f.at(-0x48), 3u32, img(0x283df00), 0xe0u32);
        let log = call!(0x17e5b40, log, img(0x283e1b0));
        call!(0x17e5960, f.at(0x8), log);
        call!(0x17e5910, f.at(-0x48));
    }
    call!(0x17e7420, f.at(-0x88));
    call!(0x17e9a90, f.at(-0x68));
    target.wrapping_add(size as i64 as u64)
});

/// writes a value through the object's writer, converting it first when the object asks for that
port!(0x1aab2f0, write_converted(this: u64, out: u64, value: u64, kind: u16) -> u64 {
    let f = Frame::exact(0x58);
    w16(f.at(0x20), kind);
    let asks = r64(r64(this) + 0x2e8);
    let converts = callp!(asks, this) as u8;
    let (value, kind) = if converts != 0 {
        let guard = r32(img(0x3008804));
        let (a, b, c) = if guard & 1 != 0 {
            (r32(img(0x30087f8)), r32(img(0x30087fc)), r32(img(0x3008800)))
        } else {
            w64(img(0x30087fc), u64::MAX);
            w32(img(0x3008804), guard | 1);
            w32(img(0x30087f8), 0);
            (0, u32::MAX, u32::MAX)
        };
        w32(f.at(-0x28), a);
        w32(f.at(-0x24), b);
        w32(f.at(-0x20), c);
        w128(f.at(-0x1c), r128(img(0x2643320)));
        w16(f.at(0x8), 0xffff);
        let convert = r64(r64(this) + 0x2f0);
        callp!(convert, this, f.at(-0x28), f.at(0x8), value, f.at(0x20));
        (f.at(-0x28), r16(f.at(0x8)))
    } else {
        (value, r16(f.at(0x20)))
    };
    let write = r64(r64(this) + 0x2d8);
    callp!(write, this, out, value, kind);
    out
});

/// makes a new body in the world from its definition; returns its id (index, revision, world) or the null id
port!(0x16ea120, world_create_body(world_index: u16, def: u64) -> u64 {
    let f = Frame::exact(0x28);
    let null = img(0x282f960);
    if world_index >= 0x80 { return r64(null); }
    let world = r64(img(0x3abaf60) + world_index as u64 * 8);
    if world == 0 { return r64(null); }
    let exponent = rd::<__m128>(img(0x3abb390));
    let position = _mm_and_ps(rd::<__m128>(def), exponent);
    if _mm_movemask_ps(_mm_cmpeq_ps(position, exponent)) & 7 != 0 {
        call!(0x16e24f0, img(0x282fbd8), r64(def + 0x38));
        return r64(null);
    }
    let q = rd::<__m128>(def + 0x10);
    let valid = _mm_movemask_ps(_mm_cmpeq_ps(_mm_and_ps(q, exponent), exponent)) == 0 && {
        let s = _mm_mul_ps(q, q);
        let sum = _mm_add_ps(_mm_add_ps(_mm_add_ps(shuf!(s, 0x55), shuf!(s, 0)), shuf!(s, 0xaa)), shuf!(s, 0xff));
        _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(img(0x3abb480)), sum)) == 0xf
    };
    if !valid {
        call!(0x16e24f0, img(0x282fc08), r64(def + 0x38));
        return r64(null);
    }
    if call!(0x17029c0, world + 0x4cc) as u32 != 0 { return r64(null); }
    let body = call!(0x16e4920, world, def) as u32;
    if body == u32::MAX {
        call!(0x16e24f0, img(0x282fc40), r32(world + 0x284));
        return r64(null);
    }
    w32(f.at(0x18), body);
    let at = (body as i32 as i64 as u64).wrapping_mul(0x1a0).wrapping_add(r64(world + 0x278));
    w16(f.at(0x1e), world_index);
    w16(f.at(0x1c), r16(at + 0x18c));
    r64(f.at(0x18))
});


/// stores a new vector value: reports a change of any component, then keeps the value as the object's override
port!(0x1aab040, set_vector_property(this: u64, value: u64) -> u64 {
    let f = Frame::exact(0x88);
    let mask = f32::from_bits(r32(img(0x2643330)));
    let limit = rd::<f32>(img(0x2643300));
    let differs = |offset: u64| f32::from_bits((rd::<f32>(value + offset) - rd::<f32>(img(0x2f2f018 + offset))).to_bits() & mask.to_bits()) >= limit;
    if differs(0) || differs(4) || differs(8) {
        let chain = r64(this + 0x2f0);
        let mut listeners = if chain != 0 { r64(chain + 0x40) } else { 0 };
        if listeners == 0 { listeners = call!(0x1befb80, 8u32); }
        if call!(0x1bf0080, listeners, img(0x3b5b130)) as u8 != 0 {
            w64(f.at(-0x60), img(0x2f94bdc));
            w64(f.at(-0x68), img(0x3b5ae58));
            call!(0x1aac4b0, this, img(0x2f2f018), 0f32, 0u32, img(0x3b5ae58), img(0x2f94bdc));
        }
    }
    let local = f.at(-0x58);
    w16(f.at(-0x40), 0xff);
    w32(f.at(-0x50), 0);
    w64(f.at(-0x48), 0);
    w64(local, img(0x289ecf0));
    w128(f.at(-0x38), 0);
    w64(f.at(-0x28), 0x20);
    w64(f.at(-0x20), 0);
    w128(f.at(-0x18), 0);
    call!(0x1aaa830, local);
    w32(f.at(-0x20), r32(value));
    w8(f.at(-0x40), r8(img(0x2f94bd0)));
    w32(f.at(-0x18), r32(value + 8));
    w8(f.at(-0x3f), r8(img(0x2f94bd1)));
    w32(f.at(-0x1c), r32(value + 4));
    call!(0x1beb2e0, this + 0x2e8, local, img(0x3b5b130), img(0x2f94bd0));
    call!(0x1bec1c0, local)
});

/// tries the point (world coordinates) as a position of the unit: 0 nothing, 3 refused, else the unit's own code
port!(0x1aae5d0, place_probe(this: u64, point: u64, entity: u64, flag: u8) -> u32 {
    let f = Frame::exact(0x78);
    let x = r32(img(0x34e4e98)).wrapping_sub(r32(img(0x32c3234)));
    let y = r32(img(0x32c3974)).wrapping_add(r32(img(0x34e4e9c)));
    w32(f.at(0x10), x);
    w32(f.at(0x14), y);
    let shape = r64(r64(this) + 0x2b8);
    let box_ = callp!(shape, this) as u64;
    let (a, c) = (rd::<f32>(box_), rd::<f32>(box_ + 8));
    let first = (a * rd::<f32>(box_ + 4) - c * rd::<f32>(box_ + 0xc)) * rd::<f32>(img(0x28a057c));
    let second = (c * c + a * a) * rd::<f32>(img(0x28a0578)) - rd::<f32>(img(0x2655848));
    let first = _mm_cvttss_si32(_mm_set_ss(first));
    w32(f.at(-0x58), first as u32);
    let second = _mm_cvttss_si32(_mm_set_ss(second));
    w32(f.at(-0x54), second as u32);
    let key = call!(0x30d620, first as u32, (second as u32).wrapping_neg());
    let scale = rd::<f32>(img(0x2655848));
    w32(f.at(8), _mm_cvttss_si32(_mm_set_ss(rd::<f32>(point) * scale)) as u32);
    w32(f.at(0xc), _mm_cvttss_si32(_mm_set_ss(rd::<f32>(point + 4) * scale)) as u32);
    let slot = (r8(entity) & 0x1f) as u64;
    let cell = r64(f.at(8));
    w64(f.at(8), cell);
    let table = r64((r64(entity) & !0x1f) + 0x70);
    let layer = r32(r64(table + slot * 8));
    w64(f.at(-0x40), cell);
    w32(f.at(-0x34), layer);
    let origin = r64(f.at(0x10));
    let query = f.at(-0x48);
    w64(query, img(0x28a00d8));
    w8(f.at(-0x38), 0xff);
    w8(f.at(-0x30), flag);
    w64(f.at(-0x28), origin);
    call!(0x20369f0, entity, query, key as u32, f.at(8));
    let found = r8(f.at(-0x38));
    if found == 0xff { 0 } else if found < 0x55 { 3 } else { r32(this + 0x70) }
});

/// the unit quaternion of a rotation matrix (three rows of four floats)
port!(0x16f8b80, quaternion_from_matrix(matrix: u64) -> u128 {
    let at = |offset: u64| rd::<f32>(matrix + offset);
    let (a, b, c) = (at(0), at(0x14), at(0x28));
    let (r0y, r0z, r1x, r1z, r2x, r2y) = (at(4), at(8), at(0x10), at(0x18), at(0x20), at(0x24));
    let one = f32::from_bits(r32(img(0x263ffc8)));
    let trace = b + a + c + one;
    let (x, y, z, w) = if trace >= one {
        (r1z - r2y, r2x - r0z, r0y - r1x, trace)
    } else if a > b && a > c {
        (a - b - c + one, r1x + r0y, r2x + r0z, r1z - r2y)
    } else if b > c {
        (r1x + r0y, b - c - a + one, r2y + r1z, r2x - r0z)
    } else {
        (r2x + r0z, r2y + r1z, c - a - b + one, r0y - r1x)
    };
    let q = _mm_set_ps(w, z, y, x);
    let s = _mm_mul_ps(q, q);
    let length = _mm_add_ps(_mm_add_ps(_mm_add_ps(shuf!(s, 0x55), shuf!(s, 0)), shuf!(s, 0xaa)), shuf!(s, 0xff));
    let half = rd::<__m128>(img(0x3abb3a0));
    let r = _mm_rsqrt_ps(length);
    let step = _mm_mul_ps(_mm_mul_ps(r, r), _mm_mul_ps(half, length));
    to_u128(_mm_mul_ps(_mm_add_ps(_mm_mul_ps(_mm_sub_ps(half, step), r), r), q))
});

/// v / |v| of all four lanes (the engine's refined reciprocal square root), given the squared length
#[inline(always)] unsafe fn unit4(v: __m128, length: __m128) -> __m128 {
    let half = rd::<__m128>(img(0x3abb3a0));
    let r = _mm_rsqrt_ps(length);
    let step = _mm_mul_ps(_mm_mul_ps(r, r), _mm_mul_ps(half, length));
    _mm_mul_ps(_mm_add_ps(_mm_mul_ps(_mm_sub_ps(half, step), r), r), v)
}
#[inline(always)] unsafe fn squared4(v: __m128) -> __m128 {
    let s = _mm_mul_ps(v, v);
    _mm_add_ps(_mm_add_ps(_mm_add_ps(shuf!(s, 0x55), shuf!(s, 0)), shuf!(s, 0xaa)), shuf!(s, 0xff))
}

/// the unit quaternion turning one unit vector onto another (through their half-way vector)
port!(0x16de500, rotation_between(from: u64, to: u64) -> u128 {
    let a = rd::<__m128>(from);
    let half = rd::<__m128>(img(0x3abb3a0));
    let h = _mm_mul_ps(_mm_add_ps(a, rd::<__m128>(to)), half);
    let v = _mm_mul_ps(a, h);
    let cross = _mm_sub_ps(_mm_mul_ps(shuf!(a, 0xc9), shuf!(h, 0xd2)), _mm_mul_ps(shuf!(a, 0xd2), shuf!(h, 0xc9)));
    let dot = _mm_add_ps(_mm_add_ps(shuf!(v, 0x55), shuf!(v, 0)), shuf!(v, 0xaa));
    let swapped = _mm_move_ss(shuf!(cross, 0x27), dot);
    let q = shuf!(swapped, 0x27);
    let length = squared4(q);
    if _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(img(0x282f930)), length)) == 0xf { return to_u128(unit4(q, length)); }
    // the two vectors are opposite: take any axis at right angles
    let x = shuf!(a, 0);
    let minus_x = _mm_sub_ps(_mm_setzero_ps(), x);
    let axis = if _mm_movemask_ps(_mm_cmplt_ps(half, _mm_max_ps(minus_x, x))) == 0xf {
        let first = _mm_mul_ps(minus_x, rd::<__m128>(img(0x3abb470)));
        _mm_add_ps(_mm_mul_ps(shuf!(a, 0x55), rd::<__m128>(img(0x3abb410))), first)
    } else {
        let z = _mm_mul_ps(shuf!(a, 0xaa), rd::<__m128>(img(0x3abb470)));
        let minus_y = _mm_mul_ps(_mm_sub_ps(_mm_setzero_ps(), shuf!(a, 0x55)), rd::<__m128>(img(0x3abb490)));
        _mm_add_ps(minus_y, z)
    };
    to_u128(unit4(axis, squared4(axis)))
});

/// printf's %d family: takes the integer argument of the size the specification names, then writes its digits
#[inline(always)] unsafe fn format_integer<const WIDE: bool>(this: u64, radix: u32, capitals: u8) -> u8 {
    let _f = Frame::exact(0x38);
    let size = match i32r(this + 0x3c) {
        0 | 3 | 10 => 4,
        1 => 1,
        2 => 2,
        4 | 5 | 6 | 7 | 9 | 11 => 8,
        _ => 0,
    };
    if !matches!(size, 1 | 2 | 4 | 8) {
        let errno = call!(0x1a420d0,);
        w32(errno, 0x16);
        call!(0x1a4a714,);
        return 0;
    }
    let signed = r32(this + 0x30) >> 4 & 1 != 0;
    w64(this + 0x20, r64(this + 0x20).wrapping_add(8));
    let at = r64(this + 0x20).wrapping_sub(8);
    let mut value: u64 = match (size, signed) {
        (1, false) => r8(at) as u64,
        (1, true) => i8r(at) as i64 as u64,
        (2, false) => r16(at) as u64,
        (2, true) => i16r(at) as i64 as u64,
        (4, false) => r32(at) as u64,
        (4, true) => i32r(at) as i64 as u64,
        _ => r64(at),
    };
    let mut flags = r32(this + 0x30);
    if flags >> 4 & 1 != 0 && (value as i64) < 0 {
        value = value.wrapping_neg();
        flags |= 0x40;
        w32(this + 0x30, flags);
    }
    if i32r(this + 0x38) < 0 {
        w32(this + 0x38, 1);
    } else {
        let precision = i32r(this + 0x38) as i64 as u64;
        w32(this + 0x30, flags & !8);
        call!(0x1a35498, this + 0x58, precision);
    }
    if value == 0 { w32(this + 0x30, r32(this + 0x30) & !0x20); }
    w8(this + 0x54, 0);
    match (size == 8, WIDE) {
        (true, false) => { call!(0x1a359b8, this, value, radix, capitals); }
        (false, false) => { call!(0x1a356bc, this, value as u32, radix, capitals); }
        (true, true) => { call!(0x1a35a4c, this, value, radix, capitals); }
        (false, true) => { call!(0x1a3574c, this, value as u32, radix, capitals); }
    }
    if r32(this + 0x30) >> 7 & 1 != 0 && (r32(this + 0x50) == 0 || r8(r64(this + 0x48)) != b'0') {
        w64(this + 0x48, r64(this + 0x48).wrapping_sub(1));
        w8(r64(this + 0x48), b'0');
        w32(this + 0x50, r32(this + 0x50).wrapping_add(1));
    }
    1
}
port!(0x1a3968c, format_integer_narrow(this: u64, radix: u32, capitals: u8) -> u8 { format_integer::<false>(this, radix, capitals) });
port!(0x1a39854, format_integer_wide(this: u64, radix: u32, capitals: u8) -> u8 { format_integer::<true>(this, radix, capitals) });

/// fills a two-circle (rounded cone) shape from its definition; 0 when the sizes are not usable
port!(0x16fe380, cone_shape_set(shape: u64, def: u64) -> u8 {
    let one = f32::from_bits(r32(img(0x263ffc8)));
    w128(shape, r128(def));
    w128(shape + 0x10, r128(def + 0x10));
    w128(shape + 0x20, r128(img(0x3abb4b0)));
    w128(shape + 0x30, 0);
    w128(shape + 0x40, r128(img(0x3abb4b0)));
    w128(shape + 0x50, 0);
    let small = _mm_min_ps(rd::<__m128>(def + 0x20), rd::<__m128>(img(0x28301b0)));
    let scale = _mm_max_ps(rd::<__m128>(img(0x26ec4b0)), small);
    wr(shape + 0x60, scale);
    let swapped = _mm_move_ss(shuf!(scale, 0x27), rd::<__m128>(img(0x3abb3c0)));
    let scale = shuf!(swapped, 0x27);
    let r = _mm_rcp_ps(scale);
    wr(shape + 0x60, scale);
    wr(shape + 0x70, _mm_sub_ps(_mm_add_ps(r, r), _mm_mul_ps(_mm_mul_ps(r, r), scale)));
    w16(shape + 0xa2, r16(def + 0x40));
    w16(shape + 0xa0, 0);
    let (a, b, c) = (rd::<f32>(def + 0x30), rd::<f32>(def + 0x34), rd::<f32>(def + 0x38));
    let small = f32::from_bits(r32(img(0x2666878)));
    if !(a > small && b > small && c >= 0.0) {
        let low = _mm_unpacklo_ps(_mm_set_ss(c), _mm_set_ss(one));
        wr(shape + 0x90, _mm_unpacklo_ps(low, rd::<__m128>(img(0x2663ce0))));
        wr(shape + 0x80, _mm_set_ps(0.0, c, b, a));
        return 0;
    }
    let difference = a - b;
    let size = f32::from_bits((difference.to_bits()) & r32(img(0x2643330)));
    let (x, y, sine, cosine, ratio) = if c >= size && c >= rd::<f32>(img(0x282fa78)) && size >= small {
        w16(shape + 0xa0, 3);
        let third = rd::<f32>(def + 0x38);
        let inverse = one / third;
        let root = _mm_cvtss_f32(_mm_sqrt_ss(_mm_set_ss(third * third - difference * difference)));
        (a, b, root, inverse * root, inverse * difference)
    } else {
        let kind = if c >= size && c >= rd::<f32>(img(0x282fa78)) { 2 } else { 1 };
        w16(shape + 0xa0, kind);
        let big = if a > b { a } else { b };
        (big, big, c, one, 0.0)
    };
    wr(shape + 0x80, _mm_set_ps(0.0, rd::<f32>(def + 0x38), y, x));
    let last = rd::<f32>(def + 0x3c);
    wr(shape + 0x90, _mm_set_ps(last, cosine, ratio, sine));
    1
});

/// does the element of a repeated field satisfy `element <op> value` (op: 1 !=, 2 >, 3 >=, 4 <, 5 <=, else ==)
port!(0x1468b40, element_matches(owner: u64, field: u64, index: u64, value: u64, op: u32) -> u8 {
    let f = Frame::exact(0x78);
    let ready = r64(r64(field) + 0x10);
    if callp!(ready, field) as u8 == 0 || r32(index) == u32::MAX {
        return call!(0x146ad10, field, owner, value, op) as u8;
    }
    let position = r32(index);
    let slot = field + 0x128;
    let tagged = r8(slot) & 1 != 0;
    if tagged && r64(slot) & !1 == 0 { return 0; }
    w32(f.at(0x10), position);
    w64(f.at(-0x58), owner);
    let list = if tagged { r64(slot) & !1 } else { slot };
    let get = r64(r64(list) + 8);
    callp!(get, list, f.at(-0x48), f.at(-0x58), f.at(0x10));
    let element = r128(f.at(-0x48));
    let wanted = r128(value);
    let same_length = (element >> 64) as u32 == (wanted >> 64) as u32;
    let (left, right) = if matches!(op, 1..=5) { (f.at(-0x38), f.at(-0x28)) } else { (f.at(-0x28), f.at(-0x38)) };
    w128(right, wanted);
    w128(left, element);
    match op {
        1 => !same_length || call!(0x2820a0, left, right, 0u32) as u32 != 0,
        2 => call!(0x2820a0, left, right, 0u32) as i32 > 0,
        3 => call!(0x2820a0, left, right, 0u32) as i32 >= 0,
        4 => (call!(0x2820a0, left, right, 0u32) as i32) < 0,
        5 => call!(0x2820a0, left, right, 0u32) as i32 <= 0,
        _ => same_length && call!(0x2820a0, left, right, 0u32) as u32 == 0,
    }
    .into()
});

/// shows or hides an actor for debugging; hiding one that may not be saved first reports it
port!(0x1aadde0, actor_set_suppressed(this: u64, on: u8, forced: u8) -> u64 {
    let f = Frame::exact(0x218);
    let may = r64(r64(this) + 0x418);
    if callp!(may, this) as u8 == 0 && forced == 0 && on != 0 {
        w64(f.at(-0x1a8), 0x10);
        w64(f.at(-0x1b0), 0);
        w64(f.at(-0x1a0), 0);
        w64(f.at(8), 0);
        call!(0x1c2ecf0, f.at(-0x1c8), this, 0u64, f.at(8));
        let info = call!(0xc64f60, f.at(-0x108), f.at(-0x1c8), img(0x3b6e350), img(0x3b6e350));
        let log = info + 0x88;
        if r8(info + 0xfc) == 0 && r8(log + 0x1c) == 0 {
            let message = img(0x28a0428);
            if r8(log + 0x1d) != 0 {
                call!(0x280b70, f.at(-0x198), 0x80u64, 1u32);
                w64(f.at(-0x1f0), 0x25);
                w64(f.at(-0x1f8), message);
                call!(0x2819e0, f.at(-0x198), f.at(-0x1f8));
                let text = if (r32(f.at(-0x194)) >> 1) & 1 != 0 { r64(f.at(-0x190)) } else { f.at(-0x190) };
                w64(f.at(-0x1e8), text);
                w64(f.at(-0x1e0), (r32(f.at(-0x198)) >> 2) as u64);
                call!(0x2f7fe0, log, f.at(-0x1e8));
                let kind = r32(f.at(-0x194));
                if kind & 2 != 0 && kind & 1 != 0 { call!(0x280220, r64(f.at(-0x190)), 0u64); }
            } else {
                let target = r64(log + 8);
                w64(f.at(-0x1d8), message);
                w64(f.at(-0x1d0), 0x25);
                call!(0x2819e0, target, f.at(-0x1d8));
            }
        }
        call!(0x9b3c10, f.at(-0x58));
        call!(0x2f7c20, f.at(-0x80));
        let mut result = (r32(f.at(-0x104)) & 3) as u64;
        if result as u8 == 3 { result = call!(0x280220, r64(f.at(-0x100)), 0u64); }
        let owned = r64(f.at(-0x1a0));
        w32(f.at(-0x104), 0xa);
        w32(f.at(-0x108), 4);
        w64(f.at(-0x100), 0xbad);
        if owned != 0 {
            let release = r64(r64(owned) + 0x18);
            result = callp!(release, owned) as u64;
            w64(f.at(-0x1a0), 0);
        }
        let held = r64(f.at(-0x1a8));
        if held >= 0x20 {
            let block = held & !0x1f;
            let count = &*((block + 0x78) as *const core::sync::atomic::AtomicU32);
            if count.fetch_sub(0x100, core::sync::atomic::Ordering::SeqCst) == 0x100 { result = call!(0x16046d0, block); }
        }
        result
    } else {
        let flags = r8(this + 0xb);
        w8(this + 0xb, if on != 0 { flags | 0x10 } else { flags & 0xef });
        call!(0x1abec30, r64(this + 0x20), this, on as u64)
    }
});

#[inline(always)] unsafe fn squared3(v: __m128) -> __m128 { sum3(_mm_mul_ps(v, v)) }

/// prepares the bodies of a simulation step: per body the wind force of its triangles and the shapes' world transforms
port!(0x16f7620, cloth_prepare(this: u64) {
    let mut i = 0i32;
    if i32r(this + 0xc0) > 0 {
        loop {
            let offset = i as i64 as u64;
            w128(r64(this + 0x10) + offset * 0x180 + 0xa0, 0);
            let position = r128(r64(this + 8) + offset * 16);
            w128(r64(this + 0x10) + offset * 0x180 + 0xb0, position);
            i += 1;
            if !(i < i32r(this + 0xc0)) { break; }
        }
    }
    if i32r(this + 0xc8) > 0 {
        let mut t = 0i32;
        loop {
            let triangle = r64(this + 0x18) + t as u64 * 0x20;
            let points = r64(this + 8);
            let first = r16(triangle + 0x14) as u64;
            let a = rd::<__m128>(points + first * 16);
            let e1 = _mm_sub_ps(rd::<__m128>(points + r16(triangle + 0x16) as u64 * 16), a);
            let e2 = _mm_sub_ps(rd::<__m128>(points + r16(triangle + 0x18) as u64 * 16), a);
            let mut normal = _mm_sub_ps(_mm_mul_ps(shuf!(e2, 0xd2), shuf!(e1, 0xc9)), _mm_mul_ps(shuf!(e2, 0xc9), shuf!(e1, 0xd2)));
            let length = squared3(normal);
            if _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(img(0x3abb480)), length)) == 0xf {
                normal = unit4(normal, length);
                wr(triangle, normal);
            }
            let force = _mm_mul_ps(_mm_set1_ps(rd::<f32>(triangle + 0x10)), normal);
            t += 1;
            let at = r64(this + 0x10) + first * 0x180 + 0xa0;
            wr(at, _mm_add_ps(force, rd::<__m128>(at)));
            for corner in [0x16u64, 0x18] {
                let index = r16(triangle + corner) as u64;
                let at = r64(this + 0x10) + index * 0x180 + 0xa0;
                wr(at, _mm_add_ps(rd::<__m128>(at), force));
            }
            if !(t < i32r(this + 0xc8)) { break; }
        }
    }
    if i32r(this + 0xc0) <= 0 { return; }
    let mut i = 0i32;
    loop {
        let body = r64(this + 0x10) + i as u64 * 0x180;
        let position = rd::<__m128>(r64(this + 8) + i as u64 * 16);
        let force = rd::<__m128>(body + 0xa0);
        w128(body + 0x80, r128(img(0x3abb410)));
        w128(body + 0x90, r128(img(0x3abb470)));
        w128(body + 0xa0, r128(img(0x3abb490)));
        wr(body + 0xb0, position);
        let eps = rd::<__m128>(img(0x3abb480));
        let length = squared3(force);
        if _mm_movemask_ps(_mm_cmplt_ps(eps, length)) == 0xf && r16(body + 0x158) != 0xffff {
            let other = r16(body + 0x158) as i16 as i64 as u64;
            let normal = unit4(force, length);
            let to = _mm_sub_ps(rd::<__m128>(r64(this + 8).wrapping_add(other.wrapping_mul(16))), position);
            let along = _mm_mul_ps(sum3(_mm_mul_ps(to, normal)), normal);
            let side = _mm_sub_ps(to, along);
            let width = squared3(side);
            if _mm_movemask_ps(_mm_cmplt_ps(eps, width)) == 0xf {
                wr(body + 0xa0, normal);
                let side = unit4(side, width);
                wr(body + 0x80, side);
                let third = _mm_sub_ps(_mm_mul_ps(shuf!(side, 0xd2), shuf!(normal, 0xc9)), _mm_mul_ps(shuf!(side, 0xc9), shuf!(normal, 0xd2)));
                wr(body + 0x90, third);
            }
        }
        i += 1;
        let (x, y, z) = (rd::<__m128>(body + 0x80), rd::<__m128>(body + 0x90), rd::<__m128>(body + 0xa0));
        let turn = |v: __m128| _mm_add_ps(_mm_add_ps(_mm_mul_ps(shuf!(v, 0x55), y), _mm_mul_ps(shuf!(v, 0), x)), _mm_mul_ps(shuf!(v, 0xaa), z));
        let r0 = turn(rd::<__m128>(body + 0xc0));
        let r1 = turn(rd::<__m128>(body + 0xd0));
        let r2 = turn(rd::<__m128>(body + 0xe0));
        let r3 = _mm_add_ps(turn(rd::<__m128>(body + 0xf0)), rd::<__m128>(body + 0xb0));
        wr(body + 0x80, r0);
        wr(body + 0x90, r1);
        wr(body + 0xa0, r2);
        wr(body + 0xb0, r3);
        if !(i < i32r(this + 0xc0)) { break; }
    }
});

/// the box of a capsule under a transform (two end points and a radius)
port!(0x16ef200, capsule_bounds(shape: u64, out: u64, transform: u64) -> u64 {
    let p = rd::<__m128>(shape + 0x10);
    let row = |k: u64| rd::<__m128>(transform + k * 16);
    let x = _mm_mul_ps(shuf!(p, 0), row(0));
    let y = _mm_mul_ps(shuf!(p, 0x55), row(1));
    let z = _mm_mul_ps(shuf!(p, 0xaa), row(2));
    let first = _mm_add_ps(_mm_add_ps(y, x), z);
    let q = rd::<__m128>(shape + 0x20);
    let y = _mm_mul_ps(shuf!(q, 0x55), row(1));
    let first = _mm_add_ps(first, row(3));
    let x = _mm_mul_ps(shuf!(q, 0), row(0));
    let z = _mm_mul_ps(shuf!(q, 0xaa), row(2));
    let second = _mm_add_ps(_mm_add_ps(y, x), z);
    let radius = _mm_set1_ps(rd::<f32>(shape + 0xc));
    let second = _mm_add_ps(second, row(3));
    wr(out + 0x10, _mm_add_ps(_mm_max_ps(first, second), radius));
    wr(out, _mm_sub_ps(_mm_min_ps(first, second), radius));
    out
});

/// mass, centre and inertia of a solid ball of the given density
port!(0x16eed20, ball_mass(shape: u64, out: u64, density: f32) -> u64 {
    let f = Frame::exact(0x68);
    let r = rd::<f32>(shape + 0xc);
    let mass = density * rd::<f32>(img(0x27ba030)) * r * r * r;
    wr(out + 0x50, mass);
    w128(out + 0x40, r128(shape + 0x10));
    let inertia = mass * rd::<f32>(img(0x27b2284)) * rd::<f32>(shape + 0xc) * rd::<f32>(shape + 0xc);
    let i = _mm_set1_ps(inertia);
    let (x, y, z) = (rd::<__m128>(img(0x3abb410)), rd::<__m128>(img(0x3abb470)), rd::<__m128>(img(0x3abb490)));
    wr(out, _mm_mul_ps(x, i));
    wr(out + 0x10, _mm_mul_ps(y, i));
    wr(out + 0x20, _mm_mul_ps(z, i));
    wr(out + 0x30, _mm_mul_ps(_mm_setzero_ps(), i));
    let shifted = call!(0x16f0840, f.at(-0x48), out, out + 0x40, mass);
    let (a, b, c, d) = (r128(shifted), r128(shifted + 0x10), r128(shifted + 0x20), r128(shifted + 0x30));
    w128(out, a);
    w128(out + 0x10, b);
    w128(out + 0x20, c);
    w128(out + 0x30, d);
    shifted
});

/// finds a UI property by name; a name that only matches without regard to case is found and reported
port!(0x14e9580, find_property(this: u64, name: u64) -> u64 {
    let f = Frame::exact(0x1a8);
    let holder = r64(this + 0x30);
    if holder == 0 { return 0; }
    let owner = r64(holder + 0x28);
    if owner == 0 { return 0; }
    let table = callp!(owner, this, name) as u64;
    if table == 0 { return 0; }
    let found = call!(0x1f1c080, table, name);
    if found != 0 { return found; }
    let string = r64(name);
    let head = if string != 0 { string + 0x18 } else { img(0x2f2f7d0) };
    let mut text = head + 8;
    if (r32(head + 4) >> 1) & 1 != 0 { text = r64(text); }
    w64(f.at(-0x188), text);
    w64(f.at(-0x180), (r32(head) >> 2) as u64);
    let found = call!(0x1f1bf70, table, f.at(-0x188), 0u32);
    if found == 0 { return 0; }
    w64(f.at(8), this);
    let info = call!(0x645400, f.at(-0xc8));
    if r8(info + 0xa4) == 0 {
        let message = img(0x27e3ce0);
        if r8(info + 0xa5) != 0 {
            call!(0x280b70, f.at(-0x158), 0x80u64, 1u32);
            w64(f.at(-0x180), 0x1a);
            w64(f.at(-0x188), message);
            call!(0x2819e0, f.at(-0x158), f.at(-0x188));
            let text = if (r32(f.at(-0x154)) >> 1) & 1 != 0 { r64(f.at(-0x150)) } else { f.at(-0x150) };
            w64(f.at(-0x178), text);
            w64(f.at(-0x170), (r32(f.at(-0x158)) >> 2) as u64);
            call!(0x2f7fe0, info + 0x88, f.at(-0x178));
            let kind = r32(f.at(-0x154));
            if kind & 2 != 0 && kind & 1 != 0 { call!(0x280220, r64(f.at(-0x150)), 0u64); }
            w32(f.at(-0x154), 0xa);
            w32(f.at(-0x158), 4);
            w64(f.at(-0x150), 0xbad);
        } else {
            let target = r64(info + 0x90);
            w64(f.at(-0x168), message);
            w64(f.at(-0x160), 0x1a);
            call!(0x2819e0, target, f.at(-0x168));
        }
    }
    call!(0x6efc20, info + 0x88, name);
    call!(0x7d8400, info, f.at(8));
    call!(0x2f7c20, f.at(-0x40));
    if r32(f.at(-0xc4)) & 3 == 3 { call!(0x280220, r64(f.at(-0xc0)), 0u64); }
    found
});

/// calls the free function of an allocator (at +0x10 of the allocator block)
#[inline(always)] unsafe fn give_back(allocator: u64, what: u64) {
    let free = r64(allocator + 0x10);
    callp!(free, what);
}

/// destroys the pool set: every page of every pool, the page tables, the free lists, then the object itself
port!(0x1650800, pool_set_destroy(this: u64, with_extra: u8, allocator: u64) {
    let _f = Frame::exact(0x28);
    let mut item = r64(this + 0x28);
    let end = item.wrapping_add(r64(this + 0x38).wrapping_mul(8));
    while item != end {
        let entry = r64(item);
        item += 8;
        if entry != 0 && r32(entry + 0x1c) != 0 { give_back(allocator, r64(entry + 0x20)); }
    }
    for (array, count, hook) in [(0u64, 0x10u64, 0x20u64), (0x108, 0x118, 0x128), (0x28, 0x38, 0x48), (0x50, 0x60, 0x70), (0x78, 0x88, 0x98)] {
        let mut i = 0u64;
        while i < r64(this + count) {
            give_back(r64(this + hook), r64(r64(this + array).wrapping_add(i.wrapping_mul(8))));
            i += 1;
        }
        let allocator = r64(this + hook);
        give_back(allocator, r64(this + array));
    }
    for (head, hook) in [(0xa0u64, 0xc8u64), (0xa8, 0xc8), (0xd0, 0xf8), (0xd8, 0xf8)] {
        let mut node = r64(this + head);
        while node != 0 {
            let allocator = r64(this + hook);
            let next = r64(node);
            give_back(allocator, node);
            node = next;
        }
    }
    if with_extra != 0 {
        give_back(allocator, r64(this + 0x160));
        give_back(allocator, r64(this + 0x148));
    }
    give_back(allocator, this);
});

/// the current angle of a hinge between two triangles sharing an edge, and the heights of the two over that edge
port!(0x16fe0b0, hinge_measure(solver: u64, hinge: u64) {
    let points = r64(solver);
    let at = |k: u64| rd::<__m128>(points.wrapping_add((i16r(hinge + k) as i64 as u64).wrapping_mul(16)));
    let origin = at(0);
    let u = _mm_sub_ps(at(4), origin);
    let v = _mm_sub_ps(at(6), origin);
    let e = _mm_sub_ps(at(2), origin);
    let length = squared3(e);
    if _mm_movemask_ps(_mm_cmplt_ps(rd::<__m128>(img(0x3abb480)), length)) != 0xf {
        w64(hinge + 8, 0);
        w32(hinge + 0x10, 0);
        return;
    }
    let (ec9, ed2) = (shuf!(e, 0xc9), shuf!(e, 0xd2));
    let n = _mm_sub_ps(_mm_mul_ps(shuf!(v, 0xc9), ed2), _mm_mul_ps(shuf!(v, 0xd2), ec9));
    let m = _mm_sub_ps(_mm_mul_ps(shuf!(u, 0xd2), ec9), _mm_mul_ps(shuf!(u, 0xc9), ed2));
    let axis = unit4(e, length);
    let cross = _mm_sub_ps(_mm_mul_ps(shuf!(n, 0xd2), shuf!(m, 0xc9)), _mm_mul_ps(shuf!(n, 0xc9), shuf!(m, 0xd2)));
    let x = _mm_cvtss_f32(sum3(_mm_mul_ps(n, m)));
    let y = _mm_cvtss_f32(sum3(_mm_mul_ps(axis, cross)));
    let constant = |rva: u64| f32::from_bits(r32(img(rva)));
    let angle = if x < 0.0 || x > 0.0 {
        let one = constant(0x263ffc8);
        let t = y / x;
        if f32::from_bits(t.to_bits() & r32(img(0x2643330))) >= one {
            let q = constant(0x265887c) - t / (t * t + constant(0x282fd3c));
            if y >= 0.0 { q } else { q - constant(0x2658884) }
        } else {
            let q = t / (t * constant(0x282fd3c) * t + one);
            if x >= 0.0 { q } else if !(y >= 0.0) { q - constant(0x2658884) } else { q + constant(0x2658884) }
        }
    } else if y > 0.0 {
        constant(0x265887c)
    } else if y < 0.0 {
        constant(0x27b39e8)
    } else {
        0.0
    };
    let high = constant(0x2830394);
    let angle = if angle < high { angle } else { high };
    let low = constant(0x2830398);
    wr(hinge + 8, if low > angle { low } else { angle });
    let (m2, n2) = (_mm_mul_ps(m, m), _mm_mul_ps(n, n));
    let width = _mm_sqrt_ps(length);
    let r = _mm_rcp_ps(width);
    let inverse = _mm_sub_ps(_mm_add_ps(r, r), _mm_mul_ps(_mm_mul_ps(r, r), width));
    wr(hinge + 0xc, _mm_cvtss_f32(_mm_mul_ps(_mm_sqrt_ps(sum3(m2)), inverse)));
    wr(hinge + 0x10, _mm_cvtss_f32(_mm_mul_ps(_mm_sqrt_ps(sum3(n2)), inverse)));
});

/// ray (or, with a radius, swept sphere) against one triangle of the shape
port!(0x16f0130, triangle_ray_cast(shape: u64, out: u64, ray: u64) -> u8 {
    let f = Frame::exact(0x198);
    let radius = rd::<__m128>(ray + 0x20);
    let vertices = shape + 0x10;
    if _mm_movemask_ps(_mm_cmple_ps(radius, rd::<__m128>(img(0x3abb460)))) != 0xf {
        let at = |offset: i64| f.at(offset - 0x198);
        let one = r128(img(0x3abb4b0));
        w128(at(0x90), one);
        w128(at(0xb0), one);
        let delta = _mm_sub_ps(rd::<__m128>(ray + 0x10), rd::<__m128>(ray));
        w128(at(0x60), 0);
        w128(at(0xa0), 0);
        w128(at(0xc0), 0);
        let fraction = r128(ray + 0x30);
        wr(at(0xd0), delta);
        let last = r128(ray + 0x40);
        w64(at(0x50), vertices);
        w128(at(0xf0), last);
        w32(at(0x58), 3);
        w64(at(0x70), ray);
        w32(at(0x78), 1);
        wr(at(0x80), radius);
        w128(at(0xe0), fraction);
        if call!(0x16f7b60, at(0x20), at(0x50)) as u8 == 0 { return 0; }
        let (point, normal, t) = (r128(at(0x20)), r128(at(0x30)), r128(at(0x40)));
        w128(out, point);
        w32(out + 0x34, 0);
        w64(out + 0x3c, 0);
        w128(out + 0x20, t);
        w128(out + 0x10, normal);
        w32(out + 0x30, u32::MAX);
        w16(out + 0x38, 0xffff);
        return 1;
    }
    let p = rd::<__m128>(ray);
    let (v1, v2, v0) = (rd::<__m128>(shape + 0x20), rd::<__m128>(shape + 0x30), rd::<__m128>(vertices));
    let a = _mm_sub_ps(v2, p);
    let d = _mm_sub_ps(rd::<__m128>(ray + 0x10), p);
    let b = _mm_sub_ps(v1, p);
    let c = _mm_sub_ps(v0, p);
    let cross = |u: __m128, v: __m128| _mm_sub_ps(_mm_mul_ps(shuf!(u, 0xd2), shuf!(v, 0xc9)), _mm_mul_ps(shuf!(u, 0xc9), shuf!(v, 0xd2)));
    let n1 = cross(b, a);
    let n2 = _mm_sub_ps(_mm_mul_ps(shuf!(c, 0xc9), shuf!(a, 0xd2)), _mm_mul_ps(shuf!(c, 0xd2), shuf!(a, 0xc9)));
    let n3 = _mm_sub_ps(_mm_mul_ps(shuf!(c, 0xd2), shuf!(b, 0xc9)), _mm_mul_ps(shuf!(c, 0xc9), shuf!(b, 0xd2)));
    let (s1, s2, s3) = (sum3(_mm_mul_ps(n1, d)), sum3(_mm_mul_ps(n2, d)), sum3(_mm_mul_ps(n3, d)));
    let zero = _mm_setzero_ps();
    if _mm_movemask_ps(_mm_cmplt_ps(_mm_min_ps(_mm_min_ps(s1, s2), s3), zero)) == 0xf { return 0; }
    let n = cross(_mm_sub_ps(v2, v0), _mm_sub_ps(v1, v0));
    let below = _mm_sub_ps(zero, sum3(_mm_mul_ps(n, d)));
    if _mm_movemask_ps(_mm_cmplt_ps(below, rd::<__m128>(img(0x3abb400)))) == 0xf { return 0; }
    let above = _mm_sub_ps(zero, sum3(_mm_mul_ps(n, c)));
    if _mm_movemask_ps(_mm_cmple_ps(zero, above)) != 0xf { return 0; }
    let limit = _mm_mul_ps(rd::<__m128>(ray + 0x30), below);
    if _mm_movemask_ps(_mm_cmple_ps(above, limit)) != 0xf { return 0; }
    let r = _mm_rcp_ps(below);
    let t = _mm_mul_ps(above, _mm_sub_ps(_mm_add_ps(r, r), _mm_mul_ps(_mm_mul_ps(r, r), below)));
    wr(out + 0x20, t);
    wr(out, _mm_add_ps(_mm_mul_ps(t, d), p));
    wr(out + 0x10, unit4(n, squared3(n)));
    w16(out + 0x36, r16(shape + 0x92));
    w16(out + 0x34, r16(shape + 0x90));
    w64(out + 0x3c, 0);
    w32(out + 0x30, u32::MAX);
    w16(out + 0x38, 0xffff);
    1
});

#[inline(always)] unsafe fn name_hash(text: u64) -> u32 {
    let (mut at, mut hash) = (text, 0u32);
    while r8(at) != 0 {
        hash = hash.wrapping_mul(0xf4243) ^ r8(at) as u32;
        at = at.wrapping_add(1);
    }
    hash
}
/// the step of a probe sequence, from the hash bits the mask does not use
#[inline(always)] fn probe_step(hash: u32, mask: u32, shift: u8) -> u64 {
    ((((!mask & hash) >> ((shift as u32).wrapping_sub(1) & 31)) as u8 & (mask >> 2) as u8) | 1) as u64
}
#[inline(always)] fn probe_next(index: u64, step: u64, size: u64) -> u64 {
    if index >= step { index - step } else { index.wrapping_add(size.wrapping_sub(step)) }
}

/// the entry of `name` in the string hash table; with a nonzero `size`, a missing one is made
port!(0x1651a30, string_table_entry(this: u64, name: u64, size: u64) -> u64 {
    let f = Frame::exact(0x68);
    w64(f.at(0x18), size);
    w64(f.at(0x10), name);
    let capacity = r64(this + 0x10);
    let (slot, hash);
    if capacity == 0 {
        if size == 0 { return 0; }
        let allocator = r64(this + 0x20);
        w8(this + 8, 6);
        w64(this + 0x10, 0x40);
        let allocate = r64(allocator);
        let table = callp!(allocate, 0x200u64) as u64;
        w64(this, table);
        if table == 0 {
            w64(this + 0x10, 0);
            return 0;
        }
        call!(0x1a28750, table, 0u8, 0x200u64);
        hash = name_hash(name);
        slot = (r32(this + 0x10).wrapping_sub(1) & hash) as u64;
    } else {
        let first = r8(name);
        hash = name_hash(name);
        let table = r64(this);
        let mask = (capacity as u32).wrapping_sub(1);
        let mut index = (mask & hash) as u64;
        let mut step = 0u64;
        while r64(table.wrapping_add(index * 8)) != 0 {
            let entry = r64(table.wrapping_add(index * 8));
            let mut other = r64(entry);
            if first == r8(other) {
                let apart = name.wrapping_sub(other);
                let mut c = first;
                loop {
                    if c == 0 { return entry; }
                    c = r8(apart.wrapping_add(other).wrapping_add(1));
                    other = other.wrapping_add(1);
                    if c != r8(other) { break; }
                }
            }
            if step == 0 { step = probe_step(hash, mask, r8(this + 8)); }
            index = probe_next(index, step, capacity);
        }
        if size == 0 { return 0; }
        let shift = r8(this + 8);
        if r64(this + 0x18) >> ((shift as u32).wrapping_sub(1) & 63) == 0 {
            slot = index;
        } else {
            let allocator = r64(this + 0x20);
            let shift = shift.wrapping_add(1);
            let count = 1u64 << (shift as u32 & 63);
            let bytes = count.wrapping_mul(8);
            let mask = (count as u32).wrapping_sub(1);
            let allocate = r64(allocator);
            let fresh = callp!(allocate, bytes) as u64;
            if fresh == 0 { return 0; }
            call!(0x1a28750, fresh, 0u8, bytes);
            let mut i = 0u64;
            while i < r64(this + 0x10) {
                let entry = r64(r64(this).wrapping_add(i.wrapping_mul(8)));
                if entry != 0 {
                    let hash = name_hash(r64(entry));
                    let mut index = (mask & hash) as u64;
                    let mut step = 0u64;
                    while r64(fresh.wrapping_add(index * 8)) != 0 {
                        if step == 0 { step = probe_step(hash, mask, shift); }
                        index = probe_next(index, step, count);
                    }
                    w64(fresh.wrapping_add(index * 8), entry);
                }
                i += 1;
            }
            let free = r64(r64(this + 0x20) + 0x10);
            let old = r64(this);
            callp!(free, old);
            w8(this + 8, shift);
            w64(this, fresh);
            w64(this + 0x10, count);
            let mut index = (mask & hash) as u64;
            let mut step = 0u64;
            while r64(fresh.wrapping_add(index * 8)) != 0 {
                if step == 0 { step = probe_step(hash, mask, shift); }
                index = probe_next(index, step, count);
            }
            slot = index;
        }
    }
    let at = slot.wrapping_mul(8);
    let allocate = r64(r64(this + 0x20));
    let entry = callp!(allocate, size) as u64;
    w64(at.wrapping_add(r64(this)), entry);
    let entry = r64(at.wrapping_add(r64(this)));
    if entry == 0 { return 0; }
    call!(0x1a28750, entry, 0u8, size);
    w64(r64(at.wrapping_add(r64(this))), name);
    w64(this + 0x18, r64(this + 0x18).wrapping_add(1));
    r64(at.wrapping_add(r64(this)))
});

/// CRT: the core of strtol / strtoul (`source`: pointer to the text pointer, then the end-pointer slot; flags bit 0: signed)
port!(0x1a33e40, crt_parse_integer(locale: u64, source: u64, base: u32, signed: u8) -> u32 {
    let f = Frame::exact(0x58);
    let at = |offset: i64| f.at(offset - 0x18);
    let fail = || { let errno = call!(0x1a420d0,); w32(errno, 0x16); call!(0x1a4a714,); };
    let finish = || { let end = r64(source + 8); if end != 0 { w64(end, r64(source)); } };
    if r64(source) == 0 || (base != 0 && base.wrapping_sub(2) > 0x22) {
        fail();
        finish();
        return 0;
    }
    let mut base = base;
    call!(0x1a33628, at(-0x20), locale);
    let done = || if r8(at(-8)) != 0 { let p = r64(at(-0x20)) + 0x3a8; w32(p, r32(p) & !2); };
    let start = r64(source);
    let mut table = r64(at(-0x18));
    let mut c = r8(start);
    let mut p = start + 1;
    loop {
        w64(source, p);
        let space = if i32r(table + 8) > 1 {
            let found = call!(0x1a57d30, c as u32, 8u32, at(-0x18)) as u32;
            p = r64(source);
            table = r64(at(-0x18));
            found
        } else {
            r16(r64(table) + c as u64 * 2) as u32 & 8
        };
        if space == 0 { break; }
        let next = r64(source);
        c = r8(next);
        p = next + 1;
    }
    let mut flags = signed as u32;
    if c == b'-' { flags |= 2; }
    if c == b'-' || c == b'+' {
        c = r8(p);
        p += 1;
        w64(source, p);
    }
    let digit = |c: u8| -> u32 {
        if c.wrapping_sub(b'0') <= 9 { (c as i8 as i32 - 0x30) as u32 }
        else if c.wrapping_sub(b'a') <= 0x19 { (c as i8 as i32 - 0x57) as u32 }
        else if c.wrapping_sub(b'A') <= 0x19 { (c as i8 as i32 - 0x37) as u32 }
        else { u32::MAX }
    };
    if base == 0 || base == 16 {
        if digit(c) != 0 {
            if base == 0 { base = 10; }
        } else {
            let x = r8(p);
            p += 1;
            w64(source, p);
            if x.wrapping_sub(0x58) & 0xdf == 0 {
                c = r8(p);
                p += 1;
                w64(source, p);
                if base == 0 { base = 16; }
            } else {
                if base == 0 { base = 8; }
                p -= 1;
                w64(source, p);
                if x != 0 && r8(p) != x {
                    fail();
                    p = r64(source);
                }
            }
        }
    }
    let (most, rest) = (u32::MAX / base, u32::MAX % base);
    let mut value = 0u32;
    loop {
        let d = digit(c);
        if d == u32::MAX || d >= base { break; }
        if value < most || (value == most && d <= rest) {
            value = value.wrapping_mul(base).wrapping_add(d);
            flags |= 8;
        } else {
            flags |= 0xc;
        }
        let next = r64(source);
        c = r8(next);
        p = next + 1;
        w64(source, p);
    }
    p = p.wrapping_sub(1);
    w64(source, p);
    if c != 0 && r8(p) != c { fail(); }
    if flags & 8 == 0 {
        w64(source, start);
        done();
        finish();
        return 0;
    }
    let overflow = flags & 4 != 0
        || (flags & 1 != 0 && if flags & 2 == 0 { value > 0x7fff_ffff } else { value > 0x8000_0000 });
    if overflow {
        let negative = flags & 2;
        let errno = call!(0x1a420d0,);
        w32(errno, 0x22);
        if flags & 1 != 0 {
            done();
            finish();
            return if negative != 0 { 0x8000_0000 } else { 0x7fff_ffff };
        }
        value = u32::MAX;
    } else if flags & 2 != 0 {
        value = value.wrapping_neg();
    }
    done();
    finish();
    value
});

/// an actor stops: unless it is `how` == 2 it tells itself and every actor it owns, then drops its whole reference list
port!(0x1aa5390, actor_stop(this: u64, how: u32) {
    let f = Frame::exact(0xd8);
    let at = |offset: i64| f.at(offset - 0xa8);
    let notify = r64(r64(this) + 0xb8);
    callp!(notify, this);
    if how != 2 {
        let kinds = img(0x3b5b470);
        w32(at(0xb8), r32(r64(this + 0x328)));
        w64(at(-0x10), kinds);
        call!(0x1b76730, at(0x40), at(0xb8), 0x38u32, kinds, kinds);
        w64(at(0x40), img(0x289fe30));
        call!(0x1a9cf60, this, at(0x40));
        let count = r32(this + 0x1d0).wrapping_add(r32(this + 0x1a8));
        let bytes = count as u64 * 8;
        let size = if bytes + 0xf > bytes { bytes + 0xf } else { 0x0ffffffffffffff0 } & !0xf;
        call!(0x1a21ef0,);
        let list = f.lower(f.at(-0xd8).wrapping_sub(size)) + 0x30;
        if count != 0 {
            let mut i = 0u32;
            loop {
                let inline = r32(this + 0x1a8);
                let slot = if i < inline { this + (i as u64 + 0x36) * 8 } else { r64(this + 0x1e0) + (i - inline) as u64 * 8 };
                let actor = call!(0x1bcde20, r64(slot));
                let ended = r64(r64(actor) + 0x68);
                let ended = callp!(ended, actor) as u32;
                w64(list + i as u64 * 8, if ended == 0 { actor } else { 0 });
                i += 1;
                if !(i < count) { break; }
            }
            for k in 0..count as u64 {
                let actor = r64(list + k * 8);
                if actor == 0 { continue; }
                let link = call!(0x1bcde90, actor + 0x210);
                if link == 0 { continue; }
                let held = r64(link + 0x10);
                let owner = if held != 0 { call!(0x1bcc730, held) } else { 0 };
                if owner != this { continue; }
                w32(at(0xb8), r32(r64(this + 0x328)));
                w64(list - 0x10, kinds); // the frame is lower by the list now
                call!(0x1b76730, at(0), at(0xb8), 0x76u32, kinds, kinds);
                w64(at(0), img(0x289ffb8));
                call!(0x1a9cf60, actor, at(0));
                call!(0x1b7b740, at(0));
            }
        }
        call!(0x1b7b740, at(0x40));
    }
    loop {
        let inline = r32(this + 0x1a8);
        if r32(this + 0x1d0).wrapping_add(inline) == 0 { break; }
        let slot = if inline != 0 { this + 0x1b0 } else { r64(this + 0x1e0) + inline.wrapping_neg() as u64 * 8 };
        call!(0x1bcdd40, r64(slot));
    }
    call!(0x1cbada0, this + 0x118);
});

/// builds a convex hull: the points are brought to unit size around the origin, the hull made and simplified, then scaled back
port!(0x1701e70, hull_from_points(builder: u64, hull: u64, input: u64) -> u8 {
    let f = Frame::exact(0xd98);
    let at = |offset: i64| f.at(offset - 0xd98);
    let count = i32r(input + 8);
    let zero = _mm_setzero_ps();
    let mut low = rd::<__m128>(img(0x3abb4a0));
    let mut high = _mm_sub_ps(zero, low);
    if count > 0 {
        let mut point = r64(input);
        for _ in 0..count {
            let p = rd::<__m128>(point);
            low = _mm_min_ps(low, p);
            high = _mm_max_ps(high, p);
            point += 0x10;
        }
    }
    let eps = rd::<__m128>(img(0x3abb480));
    let half = rd::<__m128>(img(0x3abb3a0));
    let extent = _mm_mul_ps(_mm_sub_ps(high, low), half);
    let centre = _mm_mul_ps(_mm_add_ps(high, low), half);
    let size = _mm_sqrt_ps(squared3(extent));
    let measure = squared3(size);
    let mask = _mm_movemask_ps(_mm_cmplt_ps(eps, measure));
    if mask != 0xf { return 0; }
    let two = rd::<__m128>(img(0x3abb3f0));
    let r = _mm_rcp_ps(size);
    let usable = _mm_cmplt_ps(eps, _mm_max_ps(_mm_sub_ps(zero, size), size));
    let inverse = _mm_mul_ps(_mm_sub_ps(two, _mm_mul_ps(r, size)), r);
    let inverse = _mm_or_ps(_mm_and_ps(inverse, usable), _mm_andnot_ps(usable, zero));
    let tag = img(0x263ff08);
    w64(at(0x20), tag);
    let unit = call!(0x16e24b0, (count as u32) << 4, 0x10u32, tag, 0u32, tag);
    let mut n = i32r(input + 8);
    if n > 0 {
        let mut i = 0i32;
        loop {
            let offset = i as i64 as u64 * 16;
            let p = rd::<__m128>(offset.wrapping_add(r64(input)));
            i += 1;
            wr(offset.wrapping_add(unit), _mm_mul_ps(_mm_sub_ps(p, centre), inverse));
            n = i32r(input + 8);
            if !(i < n) { break; }
        }
    }
    let extra = r32(input + 0x10);
    w32(at(0x38), n as u32);
    w32(at(0x3c), extra);
    w64(at(0x30), unit);
    let built = call!(0x17006c0, hull, at(0x30)) as u8;
    call!(0x16e24d0, unit);
    if built == 0 { return 0; }
    let work = at(0x40);
    call!(0x1700110, work);
    let mut source = hull;
    let tolerance = rd::<f32>(input + 0x14);
    if tolerance > 0.0 {
        let mut most = r32(input + 0xc);
        wr(at(0x20), tolerance);
        if most == 0 { most = 0x7fff_ffff; }
        if call!(0x1702140, builder, work, hull, most, r64(at(0x20))) as u8 == 1 { source = work; }
    }
    let vertices = i32r(source + 8);
    w64(at(0x20), tag);
    let back = call!(0x16e24b0, (vertices as u32) << 4, 0x10u32, tag, 0u32, tag);
    if vertices > 0 {
        for i in 0..vertices as i64 as u64 {
            let p = rd::<__m128>(r64(source).wrapping_add(i * 0x40));
            wr(back + i * 16, _mm_add_ps(_mm_mul_ps(p, size), centre));
        }
    }
    w64(at(0x30), back);
    w32(at(0x38), vertices as u32);
    w32(at(0x3c), 0);
    call!(0x17006c0, hull, at(0x30));
    call!(0x16e24d0, back);
    call!(0x1700170, work);
    1
});

/// merges the face with one neighbour that is not convex enough against it; 1 when it did
port!(0x1701820, hull_merge_face(builder: u64, face: u64, mode: u32) -> u8 {
    let _f = Frame::exact(0xb8);
    let convex = rd::<__m128>(img(0x2830440));
    let first = r64(face);
    let tolerance = rd::<__m128>(builder + 0xc70);
    let eps = rd::<__m128>(img(0x3abb480));
    let zero = _mm_setzero_ps();
    let below = |a: __m128, b: __m128| _mm_movemask_ps(_mm_cmplt_ps(a, b)) == 0xf;
    let mut doubtful = false;
    let mut edge = first;
    let (own, other) = loop {
        let own = r64(edge + 8);
        let twin = r64(edge + 0x20);
        let own_normal = rd::<__m128>(own + 0x20);
        let other = r64(twin + 8);
        let other_normal = rd::<__m128>(other + 0x20);
        let outward = _mm_sub_ps(sum3(_mm_mul_ps(rd::<__m128>(other + 0x30), own_normal)), rd::<__m128>(own + 0x50));
        let back = r64(r64(twin + 0x20) + 8);
        let back_centre = rd::<__m128>(back + 0x30);
        let along = _mm_sub_ps(rd::<__m128>(r64(twin)), rd::<__m128>(r64(edge)));
        let inward = _mm_sub_ps(sum3(_mm_mul_ps(back_centre, other_normal)), rd::<__m128>(other + 0x50));
        let length = squared3(along);
        let mut bend = zero;
        if below(eps, length) {
            let turn = _mm_sub_ps(_mm_mul_ps(shuf!(other_normal, 0xd2), shuf!(own_normal, 0xc9)), _mm_mul_ps(shuf!(other_normal, 0xc9), shuf!(own_normal, 0xd2)));
            bend = sum3(_mm_mul_ps(turn, _mm_div_ps(along, _mm_sqrt_ps(length))));
        }
        let minus = _mm_sub_ps(zero, tolerance);
        let merge = if mode == 1 {
            (below(minus, outward) || below(minus, inward)) && below(bend, convex)
        } else if below(rd::<__m128>(other + 0x40), rd::<__m128>(face + 0x40)) {
            let merge = below(minus, outward) && below(bend, convex);
            if !merge && below(minus, inward) && below(bend, convex) { doubtful = true; }
            merge
        } else {
            let merge = below(minus, inward) && below(bend, convex);
            if !merge && below(minus, outward) && below(bend, convex) { doubtful = true; }
            merge
        };
        if merge { break (own, other); }
        edge = r64(edge + 0x18);
        if edge == first {
            if doubtful { w32(face + 0x68, 3); }
            return 0;
        }
    };
    w64(other, 0);
    let twin = r64(edge + 0x20);
    let mut before = r64(edge + 0x10);
    let mut after = r64(edge + 0x18);
    let mut twin_after = r64(twin + 0x18);
    let mut twin_before = r64(twin + 0x10);
    while r64(before + 0x20) == twin_after {
        before = r64(before + 0x10);
        twin_after = r64(twin_after + 0x18);
    }
    while r64(after + 0x20) == twin_before {
        after = r64(after + 0x18);
        twin_before = r64(twin_before + 0x10);
    }
    let release = |from: u64, to: u64| {
        let mut at = from;
        while at != to {
            let next = r64(at + 0x18);
            call!(0x1703740, builder + 0xc80, at, 0x28u32, 0u8);
            at = next;
        }
    };
    release(r64(before + 0x18), after);
    w64(before + 0x18, 0);
    w64(after + 0x10, 0);
    release(r64(twin_before + 0x18), twin_after);
    w64(twin_before + 0x18, 0);
    w64(twin_after + 0x10, 0);
    let mut at = twin_after;
    loop {
        w64(at + 8, own);
        at = r64(at + 0x18);
        if at == 0 { break; }
    }
    w64(own, after);
    call!(0x1700e30, builder, twin_before, after);
    call!(0x1700e30, builder, before, twin_after);
    call!(0x1700d00, own);
    call!(0x1701d30, builder, other, own);
    let previous = r64(other + 0x10);
    if previous != 0 { w64(previous + 0x18, r64(other + 0x18)); }
    let next = r64(other + 0x18);
    if next != 0 { w64(next + 0x10, r64(other + 0x10)); }
    if other == r64(builder + 0x10) { w64(builder + 0x10, r64(other + 0x18)); }
    w64(other + 0x10, 0);
    w64(other + 0x18, r64(builder + 0xc30));
    w64(builder + 0xc30, other);
    w32(other + 0x68, 1);
    1
});

/// makes the eight-point hull of a box: half extents (not below the minimum), turned and moved by the transform
port!(0x16dda70, box_hull(out: u64, transform: u64, half: u64) -> u64 {
    let f = Frame::exact(0xf8);
    let sign = rd::<__m128>(img(0x2649fc0));
    let sign = _mm_move_ss(_mm_setzero_ps(), sign);
    let h = _mm_max_ps(rd::<__m128>(half), rd::<__m128>(img(0x282f940)));
    let x = _mm_cvtss_f32(h);
    let y = shuf!(h, 0x55);
    let z = shuf!(h, 0xaa);
    let minus_x = _mm_cvtss_f32(_mm_xor_ps(h, sign));
    let minus_y = _mm_cvtss_f32(_mm_xor_ps(y, sign));
    let minus_z = _mm_cvtss_f32(_mm_xor_ps(z, sign));
    let (y, z) = (_mm_cvtss_f32(y), _mm_cvtss_f32(z));
    let first = f.at(-0xc8);
    let corners = [
        (minus_x, minus_y, minus_z), (x, minus_y, minus_z), (x, minus_y, z), (minus_x, minus_y, z),
        (minus_x, y, minus_z), (x, y, minus_z), (x, y, z), (minus_x, y, z),
    ];
    let q = rd::<__m128>(transform);
    let position = rd::<__m128>(transform + 0x10);
    for (i, &(a, b, c)) in corners.iter().enumerate() {
        wr(first + i as u64 * 16, _mm_set_ps(0.0, c, b, a));
    }
    let (qd2, w, qc9) = (shuf!(q, 0xd2), shuf!(q, 0xff), shuf!(q, 0xc9));
    for i in 0..8u64 {
        let at = first + i * 16;
        let v = rd::<__m128>(at);
        let t = _mm_add_ps(_mm_sub_ps(_mm_mul_ps(shuf!(v, 0xd2), qc9), _mm_mul_ps(shuf!(v, 0xc9), qd2)), _mm_mul_ps(w, v));
        let turned = _mm_sub_ps(_mm_mul_ps(shuf!(t, 0xd2), qc9), _mm_mul_ps(shuf!(t, 0xc9), qd2));
        wr(at, _mm_add_ps(_mm_add_ps(_mm_add_ps(turned, turned), v), position));
    }
    w32(f.at(-0xd8), 6);
    call!(0x16de280, out, first, 8u32, 0f32, r64(f.at(-0xd8)))
});

/// sets up a fixture from its definition: the common fields, then a copy of the shape of the asked kind
port!(0x16eafc0, fixture_create(fixture: u64, body: u64, def: u64) {
    let f = Frame::exact(0x48);
    w64(fixture + 0x30, r64(def));
    for (to, from) in [(0x54u64, 8u64), (0x58, 0xc), (0x5c, 0x10), (0x60, 0x14), (0x48, 0x18)] { w32(fixture + to, r32(def + from)); }
    for (to, from) in [(0x76u64, 0x22u64), (0x78, 0x24), (0x7a, 0x26)] { w16(fixture + to, r16(def + from)); }
    w64(fixture + 0x40, u64::MAX);
    w32(fixture + 0x70, u32::MAX);
    w32(fixture + 0x38, u32::MAX);
    w32(fixture + 0x3c, 0);
    w64(fixture + 0x28, 0);
    w64(fixture + 0x4c, 0);
    w32(fixture + 0x64, r32(def + 0x1c));
    w16(fixture + 0x68, r16(def + 0x20));
    w8(fixture + 0x7c, r8(def + 0x28));
    let kind = r32(def + 0x2c);
    w32(fixture + 0x20, kind);
    let arena = body + 0x68;
    let allocate = |size: u32| call!(0x17033b0, arena, size, 0u8);
    match kind {
        0 => {
            let shape = allocate(0x20);
            w32(shape + 0xc, 0);
            w64(shape, img(0x282fab8));
            w32(shape + 8, 0);
            call!(0x16ef1f0, shape, def + 0x30, rd::<f32>(def + 0x40));
            w32(fixture + 0x4c, r32(def + 0x40));
            wr(fixture + 0x50, _mm_cvtss_f32(_mm_sqrt_ps(squared3(rd::<__m128>(shape + 0x10)))));
            w64(fixture + 0x28, shape);
        }
        1 => {
            let shape = allocate(0x30);
            w32(shape + 0xc, 0);
            w64(shape, img(0x282fb20));
            w32(shape + 8, 1);
            call!(0x16ef1d0, shape, def + 0x30, def + 0x40, rd::<f32>(def + 0x50));
            let first = rd::<__m128>(shape + 0x10);
            let radius = r32(def + 0x50);
            let first = _mm_cvtss_f32(_mm_sqrt_ps(squared3(first)));
            let second = rd::<__m128>(shape + 0x20);
            w32(fixture + 0x4c, radius);
            let second = _mm_cvtss_f32(_mm_sqrt_ps(squared3(second)));
            wr(fixture + 0x50, if first > second { first } else { second });
            w64(fixture + 0x28, shape);
        }
        2 => {
            let shape = call!(0x170b180, allocate(0x70));
            w64(f.at(-0x28), arena);
            call!(0x170c8d0, shape, r64(def + 0x30), def + 0x40, rd::<f32>(def + 0x60), arena);
            let inner = call!(f32; 0x170bdc0, shape);
            wr(fixture + 0x4c, inner);
            let outer = call!(f32; 0x170bd60, shape);
            wr(fixture + 0x50, outer);
            w64(fixture + 0x28, shape);
        }
        3 => {
            let shape = call!(0x170dd80, allocate(0xa0));
            call!(0x170df90, shape, r64(def + 0x40), def + 0x30);
            w64(fixture + 0x28, shape);
            w32(fixture + 0x4c, r32(shape + 0xc));
            w32(fixture + 0x50, 0);
        }
        4 => {
            let shape = call!(0x16fe610, allocate(0x38));
            call!(0x16fe680, shape, r64(def + 0x30));
            w64(fixture + 0x28, shape);
        }
        _ => {}
    }
    w8(body + 0x4d0, r8(body + 0x4d0) | 1);
    w16(fixture + 0x74, r16(fixture + 0x74).wrapping_add(1));
});

/// volume, surface area and centre of a closed half-edge hull, summed face by face as fans of triangles
port!(0x16dd5c0, hull_measure(hull: u64) {
    let vertices = r64(hull);
    let count = i32r(hull + 0x30);
    let zero = _mm_setzero_ps();
    let vertex = |index: u64| load3(vertices + index * 12);
    let reference = vertex(0);
    let (mut area, mut volume, mut moment) = (zero, zero, zero);
    if count > 0 {
        let edges = r64(hull + 0x10);
        let faces = r64(hull + 0x18);
        for face in 0..count as u64 {
            let first = r8(faces + face) as u64;
            let second = r8(edges + first * 4 + 3) as u64;
            let v0 = _mm_sub_ps(vertex(r8(edges + first * 4 + 1) as u64), reference);
            let mut next = r8(edges + second * 4 + 3) as u64;
            let mut v1 = _mm_sub_ps(vertex(r8(edges + second * 4 + 1) as u64), reference);
            let square = _mm_mul_ps(v0, v0);
            loop {
                let edge = next;
                let index = r8(edges + edge * 4 + 1) as u64;
                let sum = _mm_add_ps(v1, v0);
                next = r8(edges + edge * 4 + 3) as u64;
                let e1 = _mm_sub_ps(v1, v0);
                let v2 = _mm_sub_ps(vertex(index), reference);
                let e2 = _mm_sub_ps(v2, v0);
                let normal = _mm_sub_ps(_mm_mul_ps(shuf!(e2, 0xd2), shuf!(e1, 0xc9)), _mm_mul_ps(shuf!(e2, 0xc9), shuf!(e1, 0xd2)));
                let length = squared3(normal);
                let part = _mm_mul_ps(sum, v1);
                let total = _mm_add_ps(sum, v2);
                v1 = v2;
                let part = _mm_add_ps(part, square);
                area = _mm_add_ps(area, _mm_sqrt_ps(length));
                volume = _mm_add_ps(volume, _mm_mul_ps(shuf!(total, 0), shuf!(normal, 0)));
                let part = _mm_add_ps(part, _mm_mul_ps(total, v2));
                moment = _mm_add_ps(moment, _mm_mul_ps(part, normal));
                if next == first { break; }
            }
        }
    }
    let half = rd::<__m128>(img(0x3abb3a0));
    let sixth = rd::<__m128>(img(0x282f950));
    let volume = _mm_mul_ps(volume, sixth);
    let area = _mm_mul_ps(half, area);
    let mask = _mm_movemask_ps(_mm_cmplt_ps(zero, volume));
    wr(hull + 0x3c, _mm_cvtss_f32(area));
    wr(hull + 0x38, _mm_cvtss_f32(volume));
    let mut centre = reference;
    if mask == 0xf {
        let r = _mm_rcp_ps(volume);
        let scale = _mm_mul_ps(_mm_mul_ps(_mm_mul_ps(half, half), sixth), moment);
        let inverse = _mm_sub_ps(_mm_add_ps(r, r), _mm_mul_ps(_mm_mul_ps(r, r), volume));
        centre = _mm_add_ps(_mm_mul_ps(inverse, scale), reference);
    }
    wr(hull + 0x20, _mm_cvtss_f32(centre));
    wr(hull + 0x24, _mm_cvtss_f32(shuf!(centre, 0x55)));
    wr(hull + 0x28, _mm_cvtss_f32(shuf!(centre, 0xaa)));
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
