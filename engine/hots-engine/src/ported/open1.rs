use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port, tail};
/// Destroys `count` elements of `size` bytes from the last one down.
port!(0x24b100, destroy_array_backwards(base: u64, size: u64, count: u64, destroy: u64) {
    if count == 0 { return; }
    let mut at = base.wrapping_add(size.wrapping_mul(count));
    let mut left = count;
    while left != 0 {
        at = at.wrapping_sub(size);
        callp!(destroy, at);
        left = left.wrapping_sub(1);
    }
});
/// Calls `copy(to + k*stride, from + k*stride)` for each of `count` elements.
port!(0x24b160, copy_array(to: u64, from: u64, stride: u64, count: u64, copy: u64) {
    if count == 0 { return; }
    let delta = to.wrapping_sub(from);
    let mut source = from;
    let mut left = count;
    while left != 0 {
        callp!(copy, delta.wrapping_add(source), source);
        source = source.wrapping_add(stride);
        left = left.wrapping_sub(1);
    }
});
port!(0x66c390, f_66c390(rcx: u64, rdx: u32) -> u64 {
    let fr = Frame::exact(0x208);
    let mut v7: u32 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u32 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v8: u32 = 0;
    let mut v9: u32 = 0;
    let mut v10: u32 = 0;
    let mut v11: u64 = 0;
    call!(0x280b70, fr.at(-0xa8), 0x80i32, 1i32);
    if (((rd::<u32>(rcx.wrapping_add(0x4))).wrapping_shr(1) & (1i32 as u32)) == (0i32 as u32)) {
        v1 = rcx.wrapping_add(0x8);
    } else {
        v1 = rd::<u64>(rcx.wrapping_add(0x8));
    }
    v2 = (((rd::<u32>(rcx)) as u64)).wrapping_shr(2);
    let t1_ = v1; wr::<u64>(fr.at(-0x1e8), t1_);
    let t3_ = v2; wr::<u64>(fr.at(-0x1e0), t3_);
    call!(0x280b20, fr.at(-0x1c8), 0x104i32, fr.at(-0x1e8), 0i32);
    let t5_ = rd::<u32>(rcx.wrapping_add(0x110)); wr::<u32>(fr.at(-0xb8), t5_);
    let t7_ = rd::<u32>(rcx.wrapping_add(0x114)); wr::<u32>(fr.at(-0xb4), t7_);
    let t9_ = rd::<u32>(rcx.wrapping_add(0x118)); wr::<u32>(fr.at(-0xb0), t9_);
    let t11_ = rd::<u32>(rcx.wrapping_add(0x11c)); wr::<u32>(fr.at(-0xac), t11_);
    v3 = (if (((rd::<u32>(fr.at(-0x1c4))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x1c0)) } else { fr.at(-0x1c0) });
    v4 = ((call!(0x270bc0, fr.at(-0xb8), v3)) as u32);
    v5 = ((rd::<u32>(fr.at(-0xac))) as u64);
    v6 = ((v4 as u64)).wrapping_add(v3);
    if (rd::<u32>(fr.at(-0xac)) == 0xffffffffu32) {
        v7 = rd::<u32>(fr.at(-0xb4));
        if (rd::<u32>(fr.at(-0xb4)) == 0xffffffffu32) {
            v8 = (((call!(0x2d09c0, v3, (((rd::<u32>(fr.at(-0xb8))) as u64)).wrapping_add(v3))).wrapping_sub(v3)) as u32);
            v7 = v8;
            let t13_ = v8; wr::<u32>(fr.at(-0xb4), t13_);
        }
        v9 = (((call!(0x2d0bf0, ((v7 as u64)).wrapping_add(v3), (((rd::<u32>(fr.at(-0xb8))) as u64)).wrapping_add(v3), 0i32)).wrapping_sub(v3)) as u32);
        v5 = (v9 as u64);
        let t15_ = v9; wr::<u32>(fr.at(-0xac), t15_);
    }
    let t17_ = v6; wr::<u64>(fr.at(-0x1e8), t17_);
    let t19_ = (v5.wrapping_sub(v6)).wrapping_add(v3); wr::<u64>(fr.at(-0x1e0), t19_);
    call!(0x282620, fr.at(-0xa8), fr.at(-0x1e8));
    call!(0x2819e0, fr.at(-0xa8), img(0x2f35ee0));
    let t21_ = (if (((rd::<u32>(fr.at(-0xa4))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0xa0)) } else { fr.at(-0xa0) }); wr::<u64>(fr.at(-0x1e8), t21_);
    let t23_ = (((rd::<u32>(fr.at(-0xa8))) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x1e0), t23_);
    call!(0x2a1150, fr.at(-0x1c8), fr.at(-0x1e8));
    let t25_ = (0xf0i32 as u32); wr::<u32>(fr.at(0x8), t25_);
    let t27_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x1dc), t27_);
    let t29_ = (if (((rd::<u32>(fr.at(-0x1c4))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x1c0)) } else { fr.at(-0x1c0) }); wr::<u64>(fr.at(-0x1e8), t29_);
    let t31_ = (rd::<u32>(fr.at(-0x1c8))).wrapping_shr(2); wr::<u32>(fr.at(-0x1e0), t31_);
    let t33_ = 0xffffffffu32; wr::<u32>(fr.at(-0x1d4), t33_);
    if ((((call!(0x2ccc50, fr.at(-0x1e8), fr.at(0x8), 0i32, 1i32)) as u32) != (0i32 as u32)) && (rdx == (0i32 as u32))) {
        call!(0x268f70, rcx, fr.at(-0x1c8));
    }
    if ((rd::<u32>(fr.at(-0x1c4)) & (3i32 as u32)) == (3i32 as u32)) {
        call!(0x280220, rd::<u64>(fr.at(-0x1c0)), 0i32);
    }
    v10 = rd::<u32>(fr.at(-0xa4));
    v11 = (v10 as u64);
    let t35_ = (0xai32 as u32); wr::<u32>(fr.at(-0x1c4), t35_);
    let t37_ = (4i32 as u32); wr::<u32>(fr.at(-0x1c8), t37_);
    let t39_ = (0xbadi32 as u64); wr::<u64>(fr.at(-0x1c0), t39_);
    if (((v10 & (2i32 as u32)) == (0i32 as u32)) || ((v10 & (1i32 as u32)) == (0i32 as u32))) {
        return v11;
    }
    return call!(0x280220, rd::<u64>(fr.at(-0xa0)), 0i32);
});
port!(0xc3b8f0, f_c3b8f0(rcx: u64, rdx: u64) -> u64 {
    let fr = Frame::exact(0x88);
    let mut v23: u32 = 0;
    let mut v24: u64 = 0;
    let mut v25: u64 = 0;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u32 = 0;
    let mut v11: u64 = 0;
    let mut v12: u32 = 0;
    let mut v13: u32 = 0;
    let mut v14: u64 = 0;
    let mut v15: u64 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u32 = 0;
    let mut v19: u64 = 0;
    let mut v20: u64 = 0;
    let mut v21: u32 = 0;
    let mut v22: u32 = 0;
    let mut v26: u64 = 0;
    let mut v27: u64 = 0;
    let mut v28: u32 = 0;
    let mut v29: u32 = 0;
    let mut v30: u32 = 0;
    let mut v31: u32 = 0;
    let mut v32: u32 = 0;
    let mut v33: u64 = 0;
    let mut v34: i32 = 0;
    let mut v35: u32 = 0;
    let mut v36: u32 = 0;
    let mut v37: u64 = 0;
    let mut v38: u32 = 0;
    v1 = (rd::<u64>(rdx) & 0xffffffffffffffe0u64);
    let t1_ = img(0x263ff08); wr::<u64>(fr.at(-0x68), t1_);
    let t3_ = (0i32 as u64); wr::<u64>((fr.at(-0x68)).wrapping_add(0x8), t3_);
    call!(0xb50600, fr.at(-0x48), rcx, v1.wrapping_add((0x198i32 as u64)), fr.at(-0x68));
    v2 = (rd::<u64>(rdx) & 0xffffffffffffffe0u64);
    let t5_ = img(0x263ff08); wr::<u64>(fr.at(-0x68), t5_);
    let t7_ = (0i32 as u64); wr::<u64>((fr.at(-0x68)).wrapping_add(0x8), t7_);
    call!(0xb504f0, fr.at(-0x58), rcx, v2.wrapping_add((0x130i32 as u64)), fr.at(-0x68));
    call!(0xa22520, (rd::<u64>(rcx) & 0xfffffffffffffffeu64), img(0x3762d18), ((rd::<u64>(rdx) & 0xffffffffffffffe0u64)).wrapping_add((0x198i32 as u64)));
    v3 = (rd::<u64>(rdx) & 0xffffffffffffffe0u64);
    v4 = call!(0x828fd0, (rd::<u64>(rcx) & 0xfffffffffffffffeu64), v3.wrapping_add((0x198i32 as u64)));
    if (v4 != (0i32 as u64)) {
        v5 = ((rd::<u32>(v3.wrapping_add((0x1a0i32 as u64)))) as u64);
        v6 = call!(0xa23e80, v4, ((call!(0x8298c0, v5)) as u32));
        if (v6 != (0i32 as u64)) {
            v7 = ((call!(0xa3fac0, v6)) as u32);
            if (v7 != (0i32 as u32)) {
                if (v7 != rd::<u32>(call!(0xa1f6d0, (rd::<u64>(rcx) & 0xfffffffffffffffeu64)))) {
                    call!(0xb4fbe0, fr.at(-0x58));
                    return call!(0xb4fbe0, fr.at(-0x48));
                }
            }
            v8 = (rd::<u64>(rcx) & 0xfffffffffffffffeu64);
            call!(0xa0fcf0, (rd::<u64>(v8.wrapping_add((0x50i32 as u64)))).wrapping_add((0x238i32 as u64)), v6, rcx);
            call!(0x9961d0, v6, rd::<u64>(((rd::<u64>(rcx) & 0xfffffffffffffffeu64)).wrapping_add((0x248i32 as u64))));
            v9 = rd::<u64>(call!(0xa20a50, (rd::<u64>(rcx) & 0xfffffffffffffffeu64), fr.at(-0x68), ((rd::<u64>(rdx) & 0xffffffffffffffe0u64)).wrapping_add((0x130i32 as u64))));
            v10 = rd::<u32>(img(0x3366118));
            let t9_ = v9; wr::<u64>(fr.at(0x18), t9_);
            let t11_ = (0i32 as u64); wr::<u64>(fr.at(0x10), t11_);
            'l1: {
                match v10 {
                    0u32 => {
                        call!(0x3156a0, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    1u32 => {
                        call!(0x315750, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    2u32 => {
                        call!(0x315800, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    3u32 => {
                        call!(0x3158b0, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    4u32 => {
                        call!(0x315960, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    5u32 => {
                        call!(0x315a10, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    6u32 => {
                        call!(0x315ac0, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    7u32 => {
                        call!(0x315b70, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    8u32 => {
                        call!(0x315c20, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    9u32 => {
                        call!(0x315cd0, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    10u32 => {
                        call!(0x315d80, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    11u32 => {
                        call!(0x315e20, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    12u32 => {
                        call!(0x315ed0, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    13u32 => {
                        call!(0x315f80, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    14u32 => {
                        call!(0x316030, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    15u32 => {
                        call!(0x3160e0, fr.at(0x10), v6.wrapping_add(0x60), img(0x0));
                        break 'l1;
                    }
                    _ => {
                        break 'l1;
                    }
                }
            }
            v11 = rd::<u64>(rdx);
            v12 = rd::<u32>((rd::<u64>((rd::<u64>(((v11 & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add((((((((v11 as u8)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0xci32 as u64)));
            v13 = ((((v12 as i32)).wrapping_shr(31)) as u32);
            v14 = call!(0xa23d80, (rd::<u64>(rcx) & 0xfffffffffffffffeu64), ((v11 & 0xffffffffffffffe0u64)).wrapping_add((0x1a8i32 as u64)), (v11 & 0xffffffffffffffe0u64));
            v15 = call!(0xb17a60, v14, fr.at(0x8));
            v16 = rd::<u64>((rd::<u64>(((rd::<u64>(rdx) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(rdx)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))));
            v17 = v6.wrapping_add((((((if ((((rd::<u8>(v6.wrapping_add(0x3a))) as i32) & 4i32) == 0i32) { 0x18i32 } else { 0x20i32 })) as u32)) as u64));
            v18 = ((((((((((((rd::<u32>(v15)) as i32)) as u64)).wrapping_mul(((((((v12 ^ v13)).wrapping_sub(v13)) as i32)) as u64))) as i64)).wrapping_shr(12)) as u64)) as u32);
            v19 = ((((rd::<u32>((rd::<u64>((rd::<u64>(((rd::<u64>(v17) & 0xffffffffffffffe0u64)).wrapping_add((0x70i32 as u64)))).wrapping_add(((((((rd::<u8>(v17)) as u32) & (0x1fi32 as u32))) as u64)).wrapping_mul((8i32 as u64))))).wrapping_add((0x11ci32 as u64)))) as i32)) as u64);
            v20 = (((((v19.wrapping_mul((((v18 as i32)) as u64))) as i64)).wrapping_shr(12)) as u64);
            v21 = ((((v18 as u64)).wrapping_sub((((((((((v20 as i32)) as u64)).wrapping_mul(((((rd::<u32>(v16.wrapping_add(0x10))) as i32)) as u64))) as i64)).wrapping_shr(12)) as u64))) as u32);
            v22 = (if ((v21 as i32) >= 0i32) { v21 } else { (0i32 as u32) });
            v23 = v22;
            if (((rd::<u32>(v16.wrapping_add(0xc))) as i32) >= 0i32) {
                v24 = (((rd::<u32>(fr.at(0x10))).wrapping_sub((v9 as u32))) as u64);
                v25 = (((rd::<u32>(fr.at(0x14))).wrapping_sub(rd::<u32>(fr.at(0x1c)))) as u64);
            } else {
                v24 = (((((v9 as u32)).wrapping_sub(rd::<u32>(v6.wrapping_add(0x74)))).wrapping_sub(rd::<u32>(fr.at(0x10)))) as u64);
                v25 = ((((rd::<u32>(fr.at(0x1c))).wrapping_sub(rd::<u32>(v6.wrapping_add(0x78)))).wrapping_sub(rd::<u32>(fr.at(0x14)))) as u64);
                v26 = (((v25 as i32)) as u64);
                v27 = (((v24 as i32)) as u64);
                v28 = ((call!(0x30c1e0, ((((((((v27.wrapping_mul(v27)) as i64)).wrapping_shr(12)) as u64)) as u32)).wrapping_add((((((((v26.wrapping_mul(v26)) as i64)).wrapping_shr(12)) as u64)) as u32)), v20, v16, v21)) as u32);
                v23 = (((((if ((v22 as i32) < (v28 as i32)) { v22 } else { v28 })) as u64)) as u32);
            }
            v29 = ((call!(0x30d620, (v24 as u32), ((0i32 as u32)).wrapping_sub((v25 as u32)))) as u32);
            v30 = ((call!(0x30d980, v29.wrapping_shl(17))) as u32);
            v31 = (((((v29.wrapping_shl(17)) as i32)).wrapping_shr(31)) as u32);
            v32 = (v29.wrapping_sub((0x2000i32 as u32))).wrapping_shl(17);
            v33 = (((v23 as i32)) as u64);
            v34 = ((call!(0x30d980, v32)) as i32);
            v35 = ((((v32 as i32)).wrapping_shr(31)) as u32);
            v36 = (((((((((((((((((((v30 as i32)).wrapping_shr(18)) as u32) ^ v31)).wrapping_sub(v31)) as i32)) as u64)).wrapping_mul(v33)) as i64)).wrapping_shr(12)) as u64)).wrapping_add(((rd::<u32>(v6.wrapping_add(0x74))) as u64))) as u32);
            v37 = (((((rd::<u8>(((rd::<u64>(rdx) & 0xffffffffffffffe0u64)).wrapping_add((0x1b8i32 as u64)))) as i32) != 0i32)) as u64);
            v38 = (((((((((((((((((v34.wrapping_shr(18)) as u32) ^ v35)).wrapping_sub(v35)) as i32)) as u64)).wrapping_mul(v33)) as i64)).wrapping_shr(12)) as u64)).wrapping_add(((rd::<u32>(v6.wrapping_add(0x78))) as u64))) as u32);
            let t13_ = v36; wr::<u32>(fr.at(0x8), t13_);
            let t15_ = v38; wr::<u32>((fr.at(0x8)).wrapping_add(0x4), t15_);
            call!(0xb88300, v6, fr.at(0x8), v37);
            let t17_ = (((((rd::<u8>(v6.wrapping_add(0x3f))) as i32) | 2i32)) as u8); wr::<u8>(v6.wrapping_add(0x3f), t17_);
            call!(0xb2f0c0, v6, rdx, rcx);
        }
    }
    call!(0xb4fbe0, fr.at(-0x58));
    return call!(0xb4fbe0, fr.at(-0x48));
});
/// For each pointer of the handle's list that 0x5f1510 rejects, resolves it through 0xa1e580 and releases the holder.
port!(0xc52de0, release_listed_items(handle: u64, context: u64) -> u64 {
    let f = Frame::exact(0x38);
    let object = || {
        let value = r64(handle);
        r64(r64((value & !0x1f) + 0x70).wrapping_add((value & 0x1f) * 8))
    };
    let count = r32(object() + 8);
    if count == 0 { return 0; }
    let item = f.at(0x18);
    let holder = f.at(8);
    let mut result = 0u64;
    for k in 0..count as u64 {
        let items = r64(object() + 0x18);
        result = items;
        let value = r64(items.wrapping_add(k * 8));
        w64(item, value);
        if value == 0 { continue; }
        result = call!(0x5f1510, item);
        if result as u8 != 0 { continue; }
        call!(0xa1e580, context, holder, 1u8);
        let found = r64(holder) & !1;
        if found != 0 { call!(0xa8b190, item, r8(handle) & 0x1f, found); }
        result = call!(0x9b2ea0, holder);
    }
    result
});
port!(0xc99b50, f_c99b50(rcx: u64, rdx: u32, a3: u64) {
    let fr = Frame::exact(0x168);
    call!(0x280b70, fr.at(-0x128), 0x104i32, 0i32);
    let t1_ = (0i32 as u32); wr::<u32>(fr.at(-0x18), t1_);
    let t3_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x14), t3_);
    let t5_ = 0xffffffffu32; wr::<u32>(fr.at(-0xc), t5_);
    call!(0xcb61e0, rcx, rdx, fr.at(-0x128));
    let t7_ = (0xf0i32 as u32); wr::<u32>(fr.at(0x20), t7_);
    let t9_ = 0xffffffffffffffffu64; wr::<u64>(fr.at(-0x13c), t9_);
    let t11_ = (if (((rd::<u32>(fr.at(-0x124))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x120)) } else { fr.at(-0x120) }); wr::<u64>(fr.at(-0x148), t11_);
    let t13_ = (rd::<u32>(fr.at(-0x128))).wrapping_shr(2); wr::<u32>(fr.at(-0x140), t13_);
    let t15_ = 0xffffffffu32; wr::<u32>(fr.at(-0x134), t15_);
    if (((call!(0x2ccc50, fr.at(-0x148), fr.at(0x20), 0i32, 1i32)) as u32) == (0i32 as u32)) {
        call!(0x268f70, a3, rcx);
    } else {
        if (fr.at(-0x128) != a3) {
            let t17_ = (if (((rd::<u32>(fr.at(-0x124))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x120)) } else { fr.at(-0x120) }); wr::<u64>(fr.at(-0x148), t17_);
            let t19_ = (((rd::<u32>(fr.at(-0x128))) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x140), t19_);
            call!(0x282620, a3, fr.at(-0x148));
            call!(0x1a282e0, a3.wrapping_add((0x10i32 as u64)), fr.at(-0x118), 0xfci32);
            let t21_ = rd::<u128>(fr.at(-0x18)); wr::<u128>(a3.wrapping_add((0x110i32 as u64)), t21_);
        }
    }
    if ((rd::<u32>(fr.at(-0x124)) & (3i32 as u32)) == (3i32 as u32)) {
        call!(0x280220, rd::<u64>(fr.at(-0x120)), 0i32);
    }
});
port!(0x143e3a0, f_143e3a0(rcx: u64, rdx: u64, a3: u64, r9: u64) -> u64 {
    let fr = Frame::exact(0x1b8);
    let entry1 = rdx as u64;
    let mut v1: u64 = 0;
    let mut v2: u64 = 0;
    let mut v3: u64 = 0;
    let mut v4: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u8 = 0;
    let mut v8: u64 = 0;
    let mut v9: u64 = 0;
    let mut v10: u8 = 0;
    let mut v11: u64 = 0;
    let mut v12: u64 = 0;
    let mut v13: u8 = 0;
    let mut pc_: u32 = 0;
    loop { match pc_ {
        0 => {
            v1 = call!(0x143be40, rcx, entry1);
            pc_ = if (v1 != (0i32 as u64)) { 1 } else { 2 };
        }
        1 => {
            pc_ = 4;
        }
        2 => {
            v1 = call!(0x143c6d0, rcx, rdx);
            pc_ = if (v1 != (0i32 as u64)) { 32 } else { 33 };
        }
        3 => {
            pc_ = if (((rd::<u32>(r9)).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { 50 } else { 51 };
        }
        4 => {
            pc_ = if (((((callp!(u64; rd::<u64>((rd::<u64>(v1)).wrapping_add((0x240i32 as u64))), v1, a3)) as u8)) as i32) != 0i32) { 5 } else { 6 };
        }
        5 => {
            v2 = v1.wrapping_add((0x49i32 as u64));
            pc_ = if ((((rd::<u8>(v2)) as i32) & 8i32) != 0i32) { 8 } else { 9 };
        }
        6 => {
            pc_ = 7;
        }
        7 => {
            pc_ = if ((((rd::<u8>(r9)) as i32) & 1i32) != 0i32) { 17 } else { 18 };
        }
        8 => {
            return v1;
        }
        9 => {
            pc_ = 10;
        }
        10 => {
            let t1_ = (((((rd::<u8>(v2)) as i32) | 8i32)) as u8); wr::<u8>(v2, t1_);
            v3 = rd::<u64>(v1.wrapping_add((0x50i32 as u64)));
            pc_ = if (v3 != (0i32 as u64)) { 11 } else { 12 };
        }
        11 => {
            call!(0x1454150, v3, 1i32);
            pc_ = 13;
        }
        12 => {
            pc_ = 13;
        }
        13 => {
            v4 = rd::<u64>(v1.wrapping_add((8i32 as u64)));
            pc_ = if (v4 == (0i32 as u64)) { 14 } else { 15 };
        }
        14 => {
            return v1;
        }
        15 => {
            pc_ = 16;
        }
        16 => {
            call!(0x14ebb40, v4, 1i32);
            return v1;
        }
        17 => {
            let t3_ = rcx; wr::<u64>(fr.at(-0x198), t3_);
            v5 = call!(0x645400, fr.at(-0xc8));
            pc_ = if (((rd::<u8>(v5.wrapping_add(0xa4))) as i32) == 0i32) { 20 } else { 21 };
        }
        18 => {
            pc_ = 19;
        }
        19 => {
            pc_ = 3;
        }
        20 => {
            pc_ = if (((rd::<u8>(v5.wrapping_add(0xa5))) as i32) == 0i32) { 23 } else { 24 };
        }
        21 => {
            pc_ = 22;
        }
        22 => {
            call!(0x2acbf0, v5.wrapping_add(0x88), rdx);
            v8 = call!(0x89b1b0, v5, fr.at(-0x198));
            call!(0x6efc20, v8.wrapping_add((0x88i32 as u64)), a3);
            call!(0x2f7c20, fr.at(-0x40));
            pc_ = if ((rd::<u32>(fr.at(-0xc4)) & (3i32 as u32)) == (3i32 as u32)) { 29 } else { 30 };
        }
        23 => {
            v6 = rd::<u64>(v5.wrapping_add(0x90));
            let t5_ = img(0x27dac88); wr::<u64>(fr.at(-0x190), t5_);
            let t7_ = (0x1ci32 as u64); wr::<u64>(fr.at(-0x188), t7_);
            call!(0x2819e0, v6, fr.at(-0x190));
            pc_ = 25;
        }
        24 => {
            call!(0x280b70, fr.at(-0x158), 0x80i32, 1i32);
            let t9_ = (0x1ci32 as u64); wr::<u64>(fr.at(-0x168), t9_);
            let t11_ = img(0x27dac88); wr::<u64>(fr.at(-0x170), t11_);
            call!(0x2819e0, fr.at(-0x158), fr.at(-0x170), 1i32);
            let t13_ = (if (((rd::<u32>(fr.at(-0x154))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x150)) } else { fr.at(-0x150) }); wr::<u64>(fr.at(-0x180), t13_);
            let t15_ = (((rd::<u32>(fr.at(-0x158))) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x178), t15_);
            call!(0x2f7fe0, v5.wrapping_add(0x88), fr.at(-0x180));
            v7 = ((rd::<u32>(fr.at(-0x154))) as u8);
            pc_ = if ((((v7 as i32) & 2i32) != 0i32) && (((v7 as i32) & 1i32) != 0i32)) { 26 } else { 27 };
        }
        25 => {
            pc_ = 22;
        }
        26 => {
            call!(0x280220, rd::<u64>(fr.at(-0x150)), 0i32);
            pc_ = 28;
        }
        27 => {
            pc_ = 28;
        }
        28 => {
            let t17_ = (0xai32 as u32); wr::<u32>(fr.at(-0x154), t17_);
            let t19_ = (4i32 as u32); wr::<u32>(fr.at(-0x158), t19_);
            let t21_ = (0xbadi32 as u64); wr::<u64>(fr.at(-0x150), t21_);
            pc_ = 25;
        }
        29 => {
            call!(0x280220, rd::<u64>(fr.at(-0xc0)), 0i32);
            pc_ = 31;
        }
        30 => {
            pc_ = 31;
        }
        31 => {
            pc_ = 19;
        }
        32 => {
            pc_ = 4;
        }
        33 => {
            pc_ = 34;
        }
        34 => {
            pc_ = if (((((rd::<u8>(r9)) as i32) & 1i32) != 0i32) && ((((rd::<u8>(rcx.wrapping_add((0x4ai32 as u64)))) as i32) & 2i32) == 0i32)) { 35 } else { 36 };
        }
        35 => {
            let t23_ = rcx; wr::<u64>(fr.at(-0x198), t23_);
            v9 = call!(0x645400, fr.at(-0xc8));
            v10 = (v1 as u8);
            pc_ = if (((rd::<u8>(v9.wrapping_add(0xa4))) as i32) == (v10 as i32)) { 38 } else { 39 };
        }
        36 => {
            pc_ = 37;
        }
        37 => {
            pc_ = 3;
        }
        38 => {
            pc_ = if (((rd::<u8>(v9.wrapping_add(0xa5))) as i32) == (v10 as i32)) { 41 } else { 42 };
        }
        39 => {
            pc_ = 40;
        }
        40 => {
            call!(0x2acbf0, v9.wrapping_add(0x88), rdx);
            call!(0x89b1b0, v9, fr.at(-0x198));
            call!(0x2f7c20, fr.at(-0x40));
            pc_ = if ((rd::<u32>(fr.at(-0xc4)) & (3i32 as u32)) == (3i32 as u32)) { 47 } else { 48 };
        }
        41 => {
            v11 = rd::<u64>(v9.wrapping_add(0x90));
            let t25_ = img(0x27dac70); wr::<u64>(fr.at(-0x170), t25_);
            let t27_ = (0x16i32 as u64); wr::<u64>(fr.at(-0x168), t27_);
            call!(0x2819e0, v11, fr.at(-0x170));
            pc_ = 43;
        }
        42 => {
            v12 = ((((v1.wrapping_add((1i32 as u64))) as u32)) as u64);
            call!(0x280b70, fr.at(-0x158), 0x80i32, v12);
            let t29_ = (0x16i32 as u64); wr::<u64>(fr.at(-0x188), t29_);
            let t31_ = img(0x27dac70); wr::<u64>(fr.at(-0x190), t31_);
            call!(0x2819e0, fr.at(-0x158), fr.at(-0x190), v12);
            let t33_ = (if (((rd::<u32>(fr.at(-0x154))).wrapping_shr(1) & (1i32 as u32)) != (0i32 as u32)) { rd::<u64>(fr.at(-0x150)) } else { fr.at(-0x150) }); wr::<u64>(fr.at(-0x180), t33_);
            let t35_ = (((rd::<u32>(fr.at(-0x158))) as u64)).wrapping_shr(2); wr::<u64>(fr.at(-0x178), t35_);
            call!(0x2f7fe0, v9.wrapping_add(0x88), fr.at(-0x180));
            v13 = ((rd::<u32>(fr.at(-0x154))) as u8);
            pc_ = if ((((v13 as i32) & 2i32) != 0i32) && (((v13 as i32) & 1i32) != 0i32)) { 44 } else { 45 };
        }
        43 => {
            pc_ = 40;
        }
        44 => {
            call!(0x280220, rd::<u64>(fr.at(-0x150)), 0i32);
            pc_ = 46;
        }
        45 => {
            pc_ = 46;
        }
        46 => {
            let t37_ = (0xai32 as u32); wr::<u32>(fr.at(-0x154), t37_);
            let t39_ = (4i32 as u32); wr::<u32>(fr.at(-0x158), t39_);
            let t41_ = (0xbadi32 as u64); wr::<u64>(fr.at(-0x150), t41_);
            pc_ = 43;
        }
        47 => {
            call!(0x280220, rd::<u64>(fr.at(-0xc0)), 0i32);
            pc_ = 49;
        }
        48 => {
            pc_ = 49;
        }
        49 => {
            pc_ = 37;
        }
        50 => {
            call!(0x27f780, 0x20010016i32, 0i32, rd::<u64>(rdx), 0xffffffffu32);
            pc_ = 52;
        }
        51 => {
            pc_ = 52;
        }
        52 => {
            return (0i32 as u64);
        }
        _ => unreachable!(),
    } }
});
/// Runs the function `run` on `*argument` (a guarded call: the original catches what it throws).
port!(0x1914a00, guarded_call(argument: u64, run: u64) -> u64 {
    callp!(run, r64(argument))
});
/// MultiByteToWideChar with the flags the code page does not allow taken off.
port!(0x1a5c208, multi_byte_to_wide_1a5c208(page: u32, flags: u32, source: u64, length: u64) -> u64 {
    let flags = if page <= 0xc435 {
        let k = page.wrapping_sub(0xc42c);
        if (k <= 9 && (0x2a7u32 >> k) & 1 != 0) || page == 0x2a { 0 } else { flags }
    } else if page == 0xd698 || page == 0xfde9 {
        flags & 8
    } else if page > 0xdea9 && (page <= 0xdeb3 || page == 0xfde8) {
        0
    } else {
        flags
    };
    tail!(SP; *r64(img(0x262e948)), page, flags, source, length)
});
port!(0x1aeb170, f_1aeb170(rcx: u64, rdx: u64, a3: u64, r9: u64) {
    let fr = Frame::exact(0x28);
    let entry3 = r9 as u64;
    let mut v1: u64 = 0;
    let t1_ = (((((rd::<u8>(rcx.wrapping_add(0xe))) as i32) & 0xfdi32)) as u8); wr::<u8>(rcx.wrapping_add(0xe), t1_);
    if (rd::<u64>(rcx.wrapping_add(0x6f0)) == (0i32 as u64)) {
        return;
    }
    if (((((call!(0x11bebf0, rd::<u64>(rcx.wrapping_add(0x6f0)))) as u8)) as i32) == 0i32) {
        return;
    }
    call!(0x1b03d70, rcx, rcx.wrapping_add(0x6e0), a3, entry3);
    v1 = rd::<u64>(rcx.wrapping_add(0x6f0));
    callp!(u64; rd::<u64>((rd::<u64>(v1)).wrapping_add((0x18i32 as u64))), v1, 0i32, 1i32);
    return;
});
port!(0x1b0e880, f_1b0e880(rcx: u64, rdx: u64, a3: u64) -> u64 {
    let fr = Frame::exact(0xa8);
    let mut v15: u32 = 0;
    let mut v2: u64 = 0;
    let mut v4: u64 = 0;
    let mut v13: u64 = 0;
    let mut v14: u64 = 0;
    let mut v1: u64 = 0;
    let mut v3: u64 = 0;
    let mut v5: u64 = 0;
    let mut v6: u64 = 0;
    let mut v7: u32 = 0;
    let mut v8: u64 = 0;
    let mut v9: u32 = 0;
    let mut v10: u64 = 0;
    let mut v11: u64 = 0;
    let mut v12: u32 = 0;
    let mut v16: u64 = 0;
    let mut v17: u64 = 0;
    let mut v18: u64 = 0;
    let mut v19: u64 = 0;
    let mut v20: u32 = 0;
    let mut v21: bool = false;
    let mut v22: u8 = 0;
    let mut v23: u64 = 0;
    let mut v24: u64 = 0;
    let mut v25: u32 = 0;
    let mut v26: u32 = 0;
    let mut v27: u64 = 0;
    let mut v28: u64 = 0;
    let mut v29: u32 = 0;
    v1 = rd::<u64>(rdx.wrapping_add((0x10i32 as u64)));
    let t1_ = (0i32 as u64); wr::<u64>(fr.at(-0x60), t1_);
    let t3_ = ((call!(0x1add6a0, rcx)) as u8); wr::<u8>(fr.at(0x10), t3_);
    let t5_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x68), t5_);
    call!(0x201b980, fr.at(-0x68), v1.wrapping_add((0x30i32 as u64)), fr.at(0x10), 0i32);
    if ((rd::<u64>(fr.at(-0x68)) & 0xffffffffffffffe0u64) == (0i32 as u64)) {
        if (((rd::<u8>(img(0x37ee6a1))) as i32) == 0i32) {
            v2 = fr.at(-0x38);
        } else {
            v1 = v1.wrapping_add((8i32 as u64));
            v2 = fr.at(-0x40);
        }
        v3 = call!(0x5ddd90, v2, v1);
        let t7_ = (0x10i32 as u8); wr::<u8>(fr.at(0x20), t7_);
        let t9_ = rd::<u64>(v3); wr::<u64>(fr.at(-0x50), t9_);
        let t11_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x70), t11_);
        call!(0x201aad0, fr.at(-0x70), fr.at(-0x50), fr.at(0x20), 0i32);
        if (((((call!(0x201a960, fr.at(-0x70), 4i32)) as u8)) as i32) != 0i32) {
            v4 = rd::<u64>(fr.at(-0x70));
        } else {
            v5 = rd::<u64>(fr.at(-0x70));
            if (v5 >= (0x20i32 as u64)) {
                v6 = ((v5 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
                v7 = rd::<u32>(v6);
                let t13_ = v7.wrapping_sub((0x100i32 as u32)); wr::<u32>(v6, t13_);
                if (v7 == (0x100i32 as u32)) {
                    call!(0x16046d0, (v5 & 0xffffffffffffffe0u64));
                }
            }
            let t15_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x70), t15_);
            v4 = (0x10i32 as u64);
        }
        v8 = (v4 & 0xffffffffffffffe0u64);
        if (v8 != (0i32 as u64)) {
            let t17_ = rd::<u64>(v8.wrapping_add(0x200)); wr::<u64>(fr.at(-0x60), t17_);
        }
        if (v4 >= (0x20i32 as u64)) {
            v9 = rd::<u32>(v8.wrapping_add(0x78));
            let t19_ = v9.wrapping_sub((0x100i32 as u32)); wr::<u32>(v8.wrapping_add(0x78), t19_);
            if (v9 == (0x100i32 as u32)) {
                call!(0x16046d0, v8, v8);
            }
        }
    } else {
        let t21_ = rd::<u64>(call!(0x201b940, fr.at(-0x68), fr.at(-0x48))); wr::<u64>(fr.at(-0x60), t21_);
    }
    v10 = rd::<u64>(fr.at(-0x68));
    if (v10 >= (0x20i32 as u64)) {
        v11 = ((v10 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
        v12 = rd::<u32>(v11);
        let t23_ = v12.wrapping_sub((0x100i32 as u32)); wr::<u32>(v11, t23_);
        if (v12 == (0x100i32 as u32)) {
            call!(0x16046d0, (v10 & 0xffffffffffffffe0u64));
        }
    }
    let t25_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x80), t25_);
    let t27_ = (0x10i32 as u8); wr::<u8>(fr.at(-0x88), t27_);
    call!(0x201ba70, fr.at(-0x80), fr.at(-0x60), fr.at(-0x88), 0i32);
    if (((((call!(0x1a7daa0, fr.at(-0x80), 0i32)) as u8)) as i32) == 0i32) {
        let t29_ = (6i32 as u32); wr::<u32>(fr.at(-0x78), t29_);
        v13 = rd::<u64>(fr.at(-0x80));
        if (v13 >= (0x20i32 as u64)) {
            v14 = ((v13 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v15 = rd::<u32>(v14);
            let t31_ = v15.wrapping_sub((0x100i32 as u32)); wr::<u32>(v14, t31_);
            if (v15.wrapping_sub((0x100i32 as u32)) == (0i32 as u32)) {
                call!(0x16046d0, (v13 & 0xffffffffffffffe0u64));
            }
        }
        call!(0x1ccab90, rd::<u32>(fr.at(-0x78)), rcx, fr.at(-0x60));
        return (0i32 as u64);
    }
    v16 = call!(0x201b940, fr.at(-0x80), fr.at(-0x30));
    let t33_ = (0x10i32 as u64); wr::<u64>(fr.at(-0x58), t33_);
    let t35_ = (0x10i32 as u8); wr::<u8>(fr.at(-0x87), t35_);
    call!(0x201ba70, fr.at(-0x58), v16, fr.at(-0x87), 0i32);
    v17 = call!(0x1a790b0, fr.at(-0x58), 0xffi32);
    v18 = rd::<u64>(fr.at(-0x58));
    if (v18 >= (0x20i32 as u64)) {
        v19 = ((v18 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
        v20 = rd::<u32>(v19);
        let t37_ = v20.wrapping_sub((0x100i32 as u32)); wr::<u32>(v19, t37_);
        if (v20 == (0x100i32 as u32)) {
            call!(0x16046d0, (v18 & 0xffffffffffffffe0u64));
        }
    }
    if (v17 == (0i32 as u64)) {
        let t39_ = (9i32 as u32); wr::<u32>(fr.at(-0x78), t39_);
        v13 = rd::<u64>(fr.at(-0x80));
        if (v13 >= (0x20i32 as u64)) {
            v14 = ((v13 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v15 = rd::<u32>(v14);
            let t41_ = v15.wrapping_sub((0x100i32 as u32)); wr::<u32>(v14, t41_);
            if (v15.wrapping_sub((0x100i32 as u32)) == (0i32 as u32)) {
                call!(0x16046d0, (v13 & 0xffffffffffffffe0u64));
            }
        }
        call!(0x1ccab90, rd::<u32>(fr.at(-0x78)), rcx, fr.at(-0x60));
        return (0i32 as u64);
    }
    v21 = (((((((((rd::<u8>(v17.wrapping_add((8i32 as u64)))) as i8)) as u32)).wrapping_shr(2) & (1i32 as u32))) as u8) != 0);
    if ((v21 as i32) != 0i32) {
        v22 = ((call!(0x1cca8a0, fr.at(-0x78), rcx, fr.at(-0x80))) as u8);
        v23 = rd::<u64>(fr.at(-0x80));
        if (v23 >= (0x20i32 as u64)) {
            v24 = ((v23 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v25 = rd::<u32>(v24);
            let t43_ = v25.wrapping_sub((0x100i32 as u32)); wr::<u32>(v24, t43_);
            v26 = v25.wrapping_sub((0x100i32 as u32));
            if (v26 == (0i32 as u32)) {
                call!(0x16046d0, (v23 & 0xffffffffffffffe0u64), v26);
            }
        }
        if ((v22 as i32) == 0i32) {
            call!(0x1ccab90, rd::<u32>(fr.at(-0x78)), rcx, fr.at(-0x60));
            return (0i32 as u64);
        }
    } else {
        v27 = rd::<u64>(fr.at(-0x80));
        if (v27 >= (0x20i32 as u64)) {
            v28 = ((v27 & 0xffffffffffffffe0u64)).wrapping_add((0x78i32 as u64));
            v29 = rd::<u32>(v28);
            let t45_ = v29.wrapping_sub((0x100i32 as u32)); wr::<u32>(v28, t45_);
            if (v29.wrapping_sub((0x100i32 as u32)) == (0i32 as u32)) {
                call!(0x16046d0, (v27 & 0xffffffffffffffe0u64));
            }
        }
    }
    if (a3 != (0i32 as u64)) {
        let t47_ = (v21 as u8); wr::<u8>(a3, t47_);
    }
    return rdx;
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
