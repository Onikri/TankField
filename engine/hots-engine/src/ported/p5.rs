use crate::rt::*;
#[allow(unused_imports)] use crate::helpers as h;
#[allow(unused_imports)] use crate::{call, callp, port};

/// Releases a reference of an archive handle's slot; the last one closes the archive and, first, the archive it patches.
port!(0x1ed83e0, release_archive(archive: u64, unused: u64) -> u8 {
    let f = Frame::exact(0x438);
    let table = call!(0x1ee53e0, archive, unused);
    let slot = table + (r32(archive + 0x28) & 0x3ff) as u64 * 24;
    let block = tls() + 8 * r32(img(0x3b59358)) as u64;
    let references = &*((slot + 0x10) as *const core::sync::atomic::AtomicI32);
    use core::sync::atomic::Ordering::SeqCst;
    loop {
        let count = references.load(SeqCst);
        if count < 0 && r32(r64(block) + 0x21e4) != 0 {
            references.fetch_sub(1, SeqCst);
            return 1;
        }
        if count > 1 {
            if references.compare_exchange(count, count - 1, SeqCst, SeqCst).is_ok() { return 1; }
        } else if references.compare_exchange(count, 0xdead8000u32 as i32, SeqCst, SeqCst).is_ok() {
            break;
        }
    }
    // the thread counts that it is closing
    let closing = r64(block) + 0x21e4;
    let mut result = 1u8;
    w32(closing, r32(closing).wrapping_add(1));
    let ask = r64(archive + 0x348);
    if ask != 0 {
        result = (callp!(ask, archive, 0x21e4u64, block, 0xdead8000u64) as u8 != 0) as u8;
    }
    let base = r64(archive + 0x40);
    if base != 0 {
        let table = call!(0x1ee53e0, archive, 0x21e4u64);
        let entry = table + (base & 0x3ff) * 24;
        let other = if r64(entry) == base { r64(entry + 8) } else { 0 };
        if other == 0 {
            call!(0x1ed0f60, 6u32);
            let text = call!(0x1ecb4e0, f.at(-0x418), img(0x2990008), 0u64, 0u64);
            call!(0x1ecb520, 6u32, text, 4u32);
        }
        if other != 0 {
            result = call!(0x1ed83e0, other, 0u64) as u8;
        }
    }
    w32(closing, r32(closing).wrapping_sub(1));
    w64(slot + 8, 0);
    call!((); 0x1ed4960, archive);
    call!(0x1ecfcd0, archive);
    w64(slot + 0x10, 0);
    w64(slot, 0);
    result
});

/// Runs a trigger function by its index for the given player with that player made current, inside a "TrigFunc" profile
/// scope; reports whether the script wrote its fourth result word.
port!(0x1ff4ab0, run_trigger_function(player: u64, index: u32, suspended: u64, flag: u8, extra: u8) -> u64 {
    let f = Frame::exact(0xf8);
    let name = if index < call!(u32; 0x1fed3b0) { r64(r64(r64(img(0x3b8c5d8)) + index as u64 * 8) + 0x28) } else { 0 };
    w64(f.at(-0x88), name);
    let mut length = 0u64;
    while r8(name.wrapping_add(length)) != 0 { length += 1; }
    let block_index = r32(img(0x3b59358)) as u64;
    w64(f.at(-0x80), length);
    w64(f.at(-0x98), img(0x29a5b50));
    w64(f.at(-0xa8), img(0x263ff08));
    let table = tls();
    w64(f.at(-0xa0), 0);
    let top = r64(table + block_index * 8) + 0x18;
    w64(f.at(-0x90), 8);
    let head = r128(f.at(-0xa8));
    w128(f.at(-0x70), head);
    w64(f.at(-0x78), r64(top));
    let label = r128(f.at(-0x98));
    let text = r128(f.at(-0x88));
    w64(top, f.at(-0x78));
    w128(f.at(-0x60), label);
    w128(f.at(-0x50), text);
    if call!(0x2f18b0) as u8 != 0 { w64(img(0x3365d38), r64(top)); }
    let wanted = r32(player);
    let mut current = r32(img(0x4020970));
    w32(f.at(0x20), wanted);
    if current != wanted {
        call!(0x1ff8f80, f.at(0x18), img(0x4020970));
        if r64(f.at(0x18)) != 0 {
            call!((); 0x200e030, r64(f.at(0x18)));
            let held = r64(f.at(0x18));
            if held != 0 {
                let release = r64(r64(held) + 0x18);
                callp!(release, held);
            }
        }
        call!(0x1ff8f80, f.at(-0xa8), f.at(0x20));
        let mut held = r64(f.at(-0xa8));
        if held != 0 {
            call!((); 0x200dfd0, held);
            held = r64(f.at(-0xa8));
        }
        current = r32(img(0x4020970));
        w32(img(0x4020970), r32(f.at(0x20)));
        if held != 0 {
            let release = r64(r64(held) + 0x18);
            callp!(release, held);
        }
    }
    call!(0x1ff8f80, f.at(8), img(0x4020970));
    let last = r8(f.at(0x28)) as u32;
    w32(f.at(0x10), 0);
    let result = call!(u32; 0x1ff22e0, r64(f.at(8)), index, f.at(0x10), 0x3fu32, 0x3fu32, flag as u32, 0x3fu32, last, 0x29u32);
    w32(f.at(0x28), current);
    w8(suspended, (r32(f.at(0x10)) != 0) as u8);
    call!((); 0x1ff5d40, f.at(0x20), f.at(0x28), (result == 0x2008006d) as u8);
    let held = r64(f.at(8));
    if held != 0 {
        let release = r64(r64(held) + 0x18);
        callp!(release, held);
        w64(f.at(8), 0);
    }
    w64(top, r64(f.at(-0x78)));
    if call!(0x2f18b0) as u8 != 0 { w64(img(0x3365d38), r64(top)); }
    result as u64
});


/// Ray (or swept box) query of a box tree: walks the nodes whose grown box the segment can cross, builds the shape proxy of
/// each leaf the filter lets through, casts against it and reports hits to the caller's callback, which may stop the walk;
/// a reported fraction that is smaller on all lanes shortens the segment.
port!(0x16e2a20, tree_ray_cast(tree: u64, filter: u64, ray: u64) {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x378);
    let root = r32(tree + 0x14);
    if root == u32::MAX { return; }
    let v = |a: u64| unsafe { rd::<__m128>(a) };
    let limit = v(ray + 0x30);
    let other = v(ray + 0x40);
    let start = v(ray);
    let end = v(ray + 0x10);
    let grow = v(ray + 0x20);
    let (fraction, out, start_at, input, stack) = (f.at(-0x2d8), f.at(-0x358), f.at(-0x308), f.at(-0x2b8), f.at(-0x298));
    wr(fraction, limit);
    wr(f.at(-0x2f8), end);
    let along = _mm_sub_ps(end, start);
    wr(start_at, start);
    wr(f.at(-0x2e8), grow);
    wr(f.at(-0x2c8), other);
    let negated = _mm_sub_ps(_mm_setzero_ps(), along);
    let tip = _mm_add_ps(_mm_mul_ps(limit, along), start);
    w32(stack, root);
    let spread = _mm_add_ps(_mm_max_ps(negated, along), v(img(0x3abb400)));
    let mut low = _mm_min_ps(start, tip);
    let mut high = _mm_max_ps(start, tip);
    let mut pending = 1i64;
    let mut count = 1u32;
    macro_rules! swap { ($x:expr, $m:literal) => {{ let x = $x; _mm_shuffle_ps(x, x, $m) }} }
    loop {
        let before = count;
        pending -= 1;
        let index = i32r(stack.wrapping_add((pending * 4) as u64)) as i64;
        count = count.wrapping_sub(1);
        let node = r64(tree).wrapping_add((index as u64) << 6);
        'one: {
            let top = _mm_add_ps(v(node + 0x10), grow);
            let bottom = _mm_sub_ps(v(node), grow);
            let outside = _mm_or_ps(_mm_sub_ps(high, bottom), _mm_sub_ps(top, low));
            if _mm_movemask_ps(outside) & 7 != 0 { break 'one; }
            let half = v(img(0x3abb3a0));
            let centre = _mm_mul_ps(_mm_add_ps(top, bottom), half);
            let extent = _mm_mul_ps(_mm_sub_ps(top, bottom), half);
            let from = _mm_sub_ps(start, centre);
            let cross = _mm_sub_ps(_mm_mul_ps(swap!(from, 0xc9), swap!(along, 0xd2)), _mm_mul_ps(swap!(from, 0xd2), swap!(along, 0xc9)));
            let radius = _mm_add_ps(_mm_mul_ps(swap!(extent, 0xc9), swap!(spread, 0xd2)), _mm_mul_ps(swap!(extent, 0xd2), swap!(spread, 0xc9)));
            let apart = _mm_sub_ps(_mm_max_ps(_mm_sub_ps(_mm_setzero_ps(), cross), cross), radius);
            if _mm_movemask_ps(_mm_cmplt_ps(_mm_setzero_ps(), apart)) & 7 != 0 { break 'one; }
            let child = r32(node + 0x2c);
            if child != u32::MAX {
                if before as i32 >= 0x80 { break 'one; }
                w32(stack.wrapping_add((pending * 4) as u64), child);
                count = before.wrapping_add(1);
                w32(stack.wrapping_add(((pending + 1) * 4) as u64), r32(node + 0x30));
                pending += 2;
                break 'one;
            }
            let mut body = 0u64;
            if index >= 0 {
                let list = r64(filter);
                if i32r(list + 8) > index as i32 { body = r64(((index as u64) << 6).wrapping_add(r64(list)) + 0x20); }
            }
            let context = r64(filter + 8);
            let entry = (body as i32 as i64 as u64).wrapping_mul(0x90).wrapping_add(r64(r64(context) + 0x2b8));
            if call!(0x16ebfa0, context + 8, entry + 0x64) as u8 == 0 { break 'one; }
            let world = r64(context);
            w32(f.at(-0x324), 0);
            w16(f.at(-0x320), 0xffff);
            w32(f.at(-0x328), u32::MAX);
            w64(f.at(-0x31c), 0);
            call!(0x16eb6a0, entry, input, world);
            let shape = r64(entry + 0x28);
            let cast = r64(r64(shape) + 0x18);
            if callp!(cast, shape, out, start_at, input) as u8 == 0 { break 'one; }
            let id = r16(r64(context));
            w32(f.at(8), r32(entry + 0x6c));
            w16(f.at(0xc), r16(entry + 0x74));
            w16(f.at(0xe), id);
            if r32(r64(entry + 0x28) + 8) != 4 {
                w16(f.at(-0x324), r16(entry + 0x76));
                w16(f.at(-0x322), r16(entry + 0x78));
            }
            w16(f.at(-0x320), r16(entry + 0x7a));
            let report = r64(context + 0x10);
            let answer = callp!(u32; report, out, r64(f.at(8)), r64(context + 0x18));
            if answer == 0 { return; }
            if answer != 1 { break 'one; }
            let hit = v(f.at(-0x338));
            if _mm_movemask_ps(_mm_cmplt_ps(hit, v(fraction))) == 0xf {
                wr(fraction, hit);
                let tip = _mm_add_ps(_mm_mul_ps(hit, along), start);
                low = _mm_min_ps(start, tip);
                high = _mm_max_ps(start, tip);
            }
        }
        if pending <= 0 { break; }
    }
});

/// Tries to add at [rbx+0x3e0] worth of pages, once more with 0x28 after freeing when that fails (1ccfa20's way out).
unsafe fn sink_grow(sink: u64) {
    let wanted = r32(sink + 0x3e0);
    if wanted == 0 { return; }
    if call!(u32; 0x1ccfe90, sink, wanted, 0xffu8, 0u64) != 0 { return; }
    call!(0x1ccf2d0, sink, r32(sink + 0x3e0));
    let again = call!(u32; 0x1ccfe90, sink, 0x28u32, 0xffu8, 0u64);
    if again != 0 { return; }
    call!(0x1ccf2d0, sink, again.wrapping_add(0x28));
}

/// Swaps the two sample pages of a stream and fills the back one: from the source's effect chain, its decoder or what was
/// left over, else by carrying the unread samples over.
port!(0x1ccfa20, stream_fill_page(stream: u64, buffer: u64, request: u64, spare: u64) {
    let f = Frame::exact(0x48);
    w32(stream + 0x3e8, r32(stream + 0x3e8) | 8);
    let ready = call!(0x1cd00c0, stream, request, request, spare) as u8;
    let state = stream + 0x3b8;
    let swap = r8(state) & 1 == 0 && call!(0x1a891a0, state) as u8 == 0 && call!(0x1a89190, state) as u8 == 0;
    let own = stream + 0x10;
    let (front, back) = if swap { (buffer, own) } else { (own, buffer) };
    w64(stream + 8, back);
    w64(stream, front);
    'done: {
        if ready == 0 { break 'done; }
        if call!(0x1c43830, state) as u8 != 0 { break 'done; }
        if call!(0x1cceff0, stream) as u8 == 0 { break 'done; }
        let total = r32(state);
        let filled: u32 = 'filled: {
            if total != 0 {
                let index = r16(stream + 0x3ec);
                let page = if index != 0 { r64(stream + (index & 1) as u64 * 8) } else { stream + 0x280 };
                if r32(page + 0x120).wrapping_add(r32(page + 8)) == 0 { break 'filled 0; }
                let mut samples = 0u32;
                if (index as u32) < total {
                    let mut index = index;
                    loop {
                        let page = r64(stream.wrapping_add(((index as u64).wrapping_sub(1) & 1) * 8));
                        if r32(page + 8) > 0 { w32(page + 8, 0); }
                        if r32(page + 0x120) > 0 { w32(page + 0x120, 0); }
                        let slot = r16(stream + 0x3ec) as u64;
                        let list = r64(stream + 0x3c8);
                        w64(f.at(0x20), 0x10);
                        w8(f.at(8), 0x10);
                        call!(0x2029950, f.at(0x20), list + slot * 8, f.at(8), 0u8);
                        let kind = call!(0x20298f0, f.at(0x20)) as u32;
                        let decode = call!(0x1c2b410, kind);
                        callp!(decode, stream);
                        samples = r32(page + 0x120).wrapping_add(r32(page + 8));
                        let held = r64(f.at(0x20));
                        if held & !0x1f != 0 {
                            let object = held & !0x1f;
                            let count = &*((object + 0x78) as *const core::sync::atomic::AtomicU32);
                            if count.fetch_add(0xffff_ff00, core::sync::atomic::Ordering::SeqCst) == 0x100 { call!(0x16046d0, object); }
                        }
                        if samples == 0 { break; }
                        index = r16(stream + 0x3ec).wrapping_add(1);
                        w16(stream + 0x3ec, index);
                        if (index as u32) >= total { break; }
                    }
                }
                break 'filled samples;
            }
            if call!(0x1a89180, state) as u8 != 0 {
                let gain = r8(stream + 0x3d4);
                let looped = r8(stream + 0x3d5) != 0;
                let value = r32(call!(0x1a89170, state));
                w16(stream + 0x3ec, 0);
                let back = r64(stream + 8);
                if r32(back + 8) > 0 { w32(back + 8, 0); }
                if r32(back + 0x120) > 0 { w32(back + 0x120, 0); }
                call!(0x606e00, f.at(-0x28));
                w32(f.at(-0x28), value);
                w8(f.at(-0x24), gain);
                break 'filled call!(0x1cd6ec0, stream, f.at(-0x28), looped as u8) as u32;
            }
            if call!(0x1a89190, state) as u8 != 0 {
                break 'filled call!(0x1ccfd60, stream, r32(stream + 0x3d8)) as u32;
            }
            if call!(0x1a891b0, state) as u8 != 0 { break 'filled 0; }
            // carry the unread samples over into the other page
            let index = r16(stream + 0x3ec) as u64;
            let count = r32(stream + 0x3a0).wrapping_add(r32(stream + 0x288));
            let page = r64(stream.wrapping_add((index.wrapping_sub(1) & 1) * 8));
            call!(0x1ccfff0, page, count as u64);
            let mut i = 0u32;
            while i < count {
                let held = r32(stream + 0x288);
                let from = if i >= held { r64(stream + 0x3b0) + i.wrapping_sub(held) as u64 * 8 } else { stream + 0x290 + i as u64 * 8 };
                let fixed = r32(page + 8);
                let to = if i >= fixed { r64(page + 0x130) + i.wrapping_sub(fixed) as u64 * 8 } else { page + 0x10 + i as u64 * 8 };
                i += 1;
                w32(to, r32(from));
                w32(to + 4, r32(from + 4));
            }
            break 'done;
        };
        if filled == 0 { sink_grow(stream); }
    }
    w32(stream + 0x3e8, r32(stream + 0x3e8) & 0xffff_fff7);
});

/// The key of a model node's posed transform: the scale at `record`, the translation words at record+0x10, their hash at
/// `stash` and behind it (+0xc) the rotation of the normalised 3x3 part, left in `matrix`; `row` keeps the translation row.
unsafe fn pose_key(source: u64, record: u64, stash: u64, matrix: u64, row: u64) {
    use core::arch::x86_64::*;
    let rotation = stash + 0xc;
    w64(record, 0);
    w32(record + 8, 0);
    let flags = r32(img(0x3008804));
    let (a, b, c) = if flags & 1 == 0 {
        w64(img(0x30087fc), u64::MAX);
        w32(img(0x3008804), flags | 1);
        w32(img(0x30087f8), 0);
        (0u32, u32::MAX, u32::MAX)
    } else {
        (r32(img(0x30087f8)), r32(img(0x30087fc)), r32(img(0x3008800)))
    };
    let identity = r128(img(0x2643320));
    w32(stash, a);
    w128(rotation, identity);
    w32(stash + 4, b);
    w32(stash + 8, c);
    call!((); 0x11c18e0, source);
    let rows: [__m128; 3] = [rd(source + 0x10), rd(source + 0x20), rd(source + 0x30)];
    w128(row, r128(source + 0x40));
    let lane1 = |v: __m128| _mm_shuffle_ps(v, v, 0x55);
    let lane2 = |v: __m128| _mm_shuffle_ps(v, v, 0xaa);
    let lane3 = |v: __m128| _mm_shuffle_ps(v, v, 0xff);
    let mut squared = [_mm_setzero_ps(); 3];
    for k in 0..3 {
        let v = rows[k];
        let y = lane1(v);
        let z = lane2(v);
        let mut s = _mm_mul_ss(v, v);
        s = _mm_add_ss(s, _mm_mul_ss(y, y));
        s = _mm_add_ss(s, _mm_mul_ss(z, z));
        squared[k] = s;
    }
    for k in 0..3 { wr(record + 4 * k as u64, _mm_cvtss_f32(_mm_sqrt_ss(squared[k]))); }
    let unit = rd::<f32>(img(0x263ffc8));
    let mut unit_rows = rows;
    for k in 0..3 {
        let w = lane3(rows[k]);
        let whole = _mm_add_ss(_mm_mul_ss(w, w), squared[k]);
        let inverse = _mm_div_ss(_mm_set_ss(unit), _mm_sqrt_ss(whole));
        unit_rows[k] = _mm_mul_ps(rows[k], _mm_shuffle_ps(inverse, inverse, 0));
    }
    for k in 0..3 {
        let v = unit_rows[k];
        wr(matrix + 12 * k as u64, _mm_cvtss_f32(v));
        wr(matrix + 12 * k as u64 + 4, _mm_cvtss_f32(lane1(v)));
        wr(matrix + 12 * k as u64 + 8, _mm_cvtss_f32(lane2(v)));
    }
    call!(0x2eeb70, rotation, matrix);
    let (t0, t1, t2) = (r32(source + 0x40), r32(source + 0x44), r32(source + 0x48));
    w32(record + 0x10, t0);
    w32(record + 0x18, t2);
    w32(record + 0x14, t1);
    let (sum, derived) = hash_pair(t0, t1);
    w32(stash + 4, derived);
    w32(stash, sum);
    w32(stash + 8, !t2);
}

/// For each entry of the pair of arrays: hands the model's matching node the entry's posed transform (scale, rotation,
/// hashed position) and takes its weight back; with no node at all the selected entry gets weight one.
port!(0x1a7be10, sync_pose_weights(set: u64, pose: u64) {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x138);
    w64(f.at(0x10), pose);
    let count = r32(set + 0x378).wrapping_add(r32(set + 0x2c0));
    let mut posed = false;
    let model = r64(pose + 0x150);
    w32(f.at(8), count);
    w64(f.at(0x18), model);
    // the entry at an index: the first [set+0x2c0] stand in the object, the rest in the array at +0x388
    let entry_at = |index: u32| unsafe {
        let fixed = r32(set + 0x2c0);
        if index >= fixed { index.wrapping_sub(fixed) as u64 * 0xb0 + r64(set + 0x388) } else { set + 0x2c8 + index as u64 * 0xb0 }
    };
    if count != 0 {
        let mut index = 0u16;
        loop {
            let entry = entry_at(index as u32);
            let key = r32(entry);
            'one: {
                if call!(0x1c438a0, key as u64) as u8 == 0 { break 'one; }
                let node = call!(0x12fc2e0, r64(f.at(0x18)), key);
                if node == 0 { break 'one; }
                let source = call!(0x1265d50, r64(f.at(0x10)), key);
                if source == 0 { break 'one; }
                let record = f.at(-0x118);
                pose_key(source, record, f.at(-0xf8), f.at(-0xd8), f.at(-0xa8));
                let mut weight = rd::<f32>(entry + 0x60);
                if !(weight >= 0.0) { weight = call!(f32; 0x12fcc10, node + 8, record); }
                let scale = rd::<f32>(entry + 0x64);
                wr(entry + 0x70, weight);
                if scale > 0.0 { wr(entry + 0x70, _mm_cvtss_f32(_mm_mul_ss(_mm_set_ss(weight), _mm_set_ss(scale)))); }
                posed = true;
            }
            index = index.wrapping_add(1);
            if index as u32 >= r32(f.at(8)) { break; }
        }
        if posed { return; }
    }
    let slot = r32(set + 0xc);
    if slot == u32::MAX { return; }
    let mut entry = 0u64;
    if slot < r32(set + 0x14) {
        let index = r16(set + 0x18 + slot as u64 * 2);
        if index != 0xffff { entry = entry_at(index as u32); }
    }
    w32(entry + 0x70, 0x3f80_0000);
});

/// The engine's mix of two words of a hashed position: (kept word, derived word).
fn hash_pair(x: u32, y: u32) -> (u32, u32) {
    let odd = (x ^ y) & 0x5555_5555;
    let second = odd ^ y;
    let sum = second.wrapping_add(odd ^ x);
    (sum, (!second).wrapping_add(sum))
}

/// Takes (0x100) or drops (-0x100) a reference of the object behind a tagged handle; the object after the last drop.
unsafe fn handle_add(object: u64, by: u32) -> u32 {
    let count = &*((object + 0x78) as *const core::sync::atomic::AtomicU32);
    count.fetch_add(by, core::sync::atomic::Ordering::SeqCst)
}

/// Binds an aim object to its target handle and derives its hashed position from what the handle's type says (a text, a
/// stored vector, another object's shape); a vector out of range is reported to the actor debugger.
port!(0x1ba1520, aim_bind_target(this: u64, data: u64, source: u64) -> u8 {
    let f = Frame::exact(0x248);
    w64(this + 0x10, r64(source));
    let update = r64(r64(this) + 0xb0);
    callp!(update, this, data, source);
    let flags = r8(this + 8);
    if flags & 6 == 0 && flags & 1 == 0 { return 0; }
    let handle = f.at(8);
    let shared = r64(this + 0x88);
    let tag = shared & 0x1f;
    w64(handle, tag);
    if (shared ^ tag) & !0x1f != 0 {
        let mixed = (((r32(handle) ^ r32(this + 0x88)) & 0x1f) as u64) ^ r64(this + 0x88);
        w64(handle, mixed);
        if mixed >= 0x20 { handle_add(mixed & !0x1f, 0x100); }
    }
    let object = r64(handle) & !0x1f;
    let kind = r32(object + 0x198);
    let result: u8 = 'result: {
        if kind == 0 {
            let text = data + 8;
            if call!(0x1a8af40, text) as u8 != 0 {
                let string = r64(text);
                let vector = f.at(-0x228);
                w64(vector, 0);
                w32(vector + 8, 0);
                let head = if string != 0 { string + 0x18 } else { img(0x2f2f7d0) };
                let mut chars = head + 8;
                if (r32(head + 4) >> 1) & 1 != 0 { chars = r64(chars); }
                w64(f.at(-0x208), chars);
                w64(f.at(-0x200), (r32(head) >> 2) as u64);
                if call!(0x28abf0, vector, f.at(-0x208)) as u8 != 0 {
                    let (sum, derived) = hash_pair(r32(vector), r32(vector + 4));
                    let z = !r32(vector + 8);
                    w32(this + 0x94, derived);
                    w32(this + 0x98, z);
                    w32(this + 0x90, sum);
                }
            } else {
                let object = r64(handle) & !0x1f;
                let (sum, derived) = hash_pair(r32(object + 0x19c), r32(object + 0x1a0));
                let z = !r32(object + 0x1a4);
                w32(this + 0x90, sum);
                w32(this + 0x94, derived);
                w32(this + 0x98, z);
            }
            break 'result 1;
        }
        if kind == 5 {
            let find = r64(r64(this) + 0x58);
            let other = callp!(find, this, 0u64);
            if other != 0 {
                let get = r64(r64(other) + 0x2c8);
                let shape = callp!(get, other);
                call!(0x1a282e0, this + 0x90, shape, 0xcu64);
                w128(this + 0x9c, r128(shape + 0xc));
            }
            break 'result 1;
        }
        let pair = r64(object + 0x19c);
        let mask = r32(img(0x2643330));
        let limit = rd::<f32>(img(0x2643300));
        let third = r32(object + 0x1a4);
        w64(f.at(-0x218), pair);
        w32(f.at(-0x210), third);
        let over = |a: u64| f32::from_bits(r32(a) & mask) >= limit;
        if !(f32::from_bits(pair as u32 & mask) >= limit) && !over(f.at(-0x214)) && !over(f.at(-0x210)) {
            if kind.wrapping_sub(1) <= 1 { break 'result 1; }
            if kind.wrapping_sub(6) <= 1 {
                w8(this + 9, r8(this + 9) | 1);
                break 'result 1;
            }
            if kind.wrapping_sub(3) > 1 { break 'result 0; }
            w8(this + 8, r8(this + 8) | 0x80);
            break 'result 1;
        }
        // report the bad vector to the actor debugger
        w64(f.at(-0x1b0), 0);
        w64(f.at(-0x1a8), 0x10);
        w64(f.at(-0x1a0), 0);
        call!((); 0x1c2edb0, f.at(-0x1c8), this);
        let channel = call!(0xc64f60, f.at(-0x108), f.at(-0x1c8), img(0x3b6e350), img(0x3b6e350));
        if r8(channel + 0xfc) == 0 {
            let out = channel + 0x88;
            if r8(out + 0x1c) == 0 {
                if r8(out + 0x1d) == 0 {
                    let sink = r64(out + 8);
                    w64(f.at(-0x1d8), img(0x28bd2e0));
                    w64(f.at(-0x1d0), 0x1c);
                    call!(0x2819e0, sink, f.at(-0x1d8));
                } else {
                    call!(0x280b70, f.at(-0x198), 0x80u64, 1u32);
                    w64(f.at(-0x1f0), 0x1c);
                    w64(f.at(-0x1f8), img(0x28bd2e0));
                    call!(0x2819e0, f.at(-0x198), f.at(-0x1f8));
                    let chars = if (r32(f.at(-0x194)) >> 1) & 1 != 0 { r64(f.at(-0x190)) } else { f.at(-0x190) };
                    w64(f.at(-0x1e8), chars);
                    w64(f.at(-0x1e0), (r32(f.at(-0x198)) >> 2) as u64);
                    call!(0x2f7fe0, out, f.at(-0x1e8));
                    let state = r32(f.at(-0x194));
                    if state & 2 != 0 && state & 1 != 0 { call!(0x280220, r64(f.at(-0x190)), 0u64); }
                }
            }
        }
        call!(0x9b3c10, f.at(-0x58));
        call!(0x2f7c20, f.at(-0x80));
        if r32(f.at(-0x104)) & 3 == 3 { call!(0x280220, r64(f.at(-0x100)), 0u64); }
        let held = r64(f.at(-0x1a0));
        w32(f.at(-0x104), 0xa);
        w32(f.at(-0x108), 4);
        w64(f.at(-0x100), 0xbad);
        if held != 0 {
            let release = r64(r64(held) + 0x18);
            callp!(release, held);
            w64(f.at(-0x1a0), 0);
        }
        let text = r64(f.at(-0x1a8));
        if text >= 0x20 && handle_add(text & !0x1f, 0xffff_ff00).wrapping_sub(0x100) == 0 { call!(0x16046d0, text & !0x1f); }
        0
    };
    let held = r64(handle);
    if held >= 0x20 && handle_add(held & !0x1f, 0xffff_ff00).wrapping_sub(0x100) == 0 { call!(0x16046d0, held & !0x1f); }
    result
});

/// Copies a file of an archive into a sink, block by block, checking the content's digest afterwards when asked to
/// (name with the flag, or a fifth argument that gets the digest).
port!(0x15fcbd0, archive_extract(job: u64, name: u64, options: u64, locale: u64, digest_out: u64) -> u32 {
    let f = Frame::exact(0x748);
    w64(f.at(0x10), name);
    let reader = f.at(-0x698);
    call!(0x2cc3e0, reader);
    let mut status = call!(u32; 0x2cd9a0, reader, name, r32(options), locale);
    if status != 0 {
        call!((); 0x15fcfe0, job);
    } else {
        let expected = f.at(-0x708);
        let hasher = f.at(-0x6f8);
        let checking = (r32(options) >> 3) & 1 == 0 && call!(0x2cd6e0, reader, expected) as u8 != 0;
        let hashing = checking || r64(f.at(0x28)) != 0;
        if hashing { call!((); 0x29f320, hasher); }
        let info = f.at(-0x558);
        call!(0x2cd400, reader, info);
        let found = f.at(-0x438);
        let record = call!(0x2cd400, reader, found);
        let target = job + 0x10;
        if record != target {
            let mut text = record + 8;
            if (r32(record + 4) >> 1) & 1 != 0 { text = r64(text); }
            w64(f.at(-0x728), text);
            w64(f.at(-0x720), (r32(record) >> 2) as u64);
            // 282620 reads two arguments only (the width table's third is dead)
            call!(0x282620, target, f.at(-0x728));
            for k in 0..0x7eu64 {
                let to = job + 0x20 + 2 * k;
                let from = to.wrapping_add(record.wrapping_sub(target));
                w8(to, r8(from));
                w8(to + 1, r8(from + 1));
            }
            w128(target + 0x110, r128(record + 0x110));
        }
        if r32(f.at(-0x434)) & 3 == 3 { call!(0x280220, r64(f.at(-0x430)), 0u64); }
        let report = |status: u32| unsafe {
            let sink = r64(job);
            w64(f.at(-0x718), img(0x263ff08));
            w64(f.at(-0x710), 0);
            call!((); 0x15fc890, sink, status, f.at(-0x718), 0u64);
        };
        let sink = r64(job);
        let open = r64(r64(sink) + 0x18);
        status = callp!(u32; open, sink, target);
        if status != 0 {
            report(status);
        } else {
            let size = f.at(-0x728);
            loop {
                let block = call!(0x164c740, r64(job + 8), 0x1000u32);
                if block == 0 {
                    status = 0x2001001a;
                    report(status);
                    break;
                }
                w64(size, 0x1000);
                status = call!(u32; 0x2cdef0, reader, block, size, 0u32);
                if status != 0 {
                    report(status);
                    break;
                }
                let read = r64(size);
                if call!(u32; 0x164cc40, r64(job + 8), read as u32, (read == 0) as u32) == 0 {
                    status = call!(u32; 0x164c9b0, r64(job + 8)).wrapping_add(0x20060000);
                }
                let read = r64(size);
                if read != 0 {
                    if hashing { call!((); 0x29f330, hasher, block, read); }
                    if status == 0 { continue; }
                    report(status);
                    break;
                }
                if status != 0 {
                    report(status);
                    break;
                }
                if !hashing { break; }
                call!((); 0x29f310, hasher, size);
                if r64(f.at(0x28)) != 0 { call!(0x2d7b20, r64(f.at(0x28)), size, status.wrapping_add(0x10)); }
                if !checking { break; }
                if r64(size) == r64(expected) && r64(f.at(-0x720)) == r64(f.at(-0x700)) { break; }
                // the digest differs: say which file and both values
                let message = f.at(-0x438);
                call!(0x280b70, message, 0x400u64, 0u32);
                let marker = f.at(-0x718);
                if locale != 0 {
                    let text = call!(0x2a52b0, locale);
                    let out = call!(0x2865f0, message, text);
                    w64(marker, img(0x2643250));
                    w64(marker + 8, 1);
                    call!(0x2819e0, out, marker);
                }
                let out = call!(0x286630, message, r64(f.at(0x10)));
                w64(marker, img(0x2643250));
                w64(marker + 8, 1);
                call!(0x2819e0, out, marker);
                call!((); 0x15fc2c0, message, size);
                let text = if (r32(f.at(-0x434)) >> 1) & 1 != 0 { r64(f.at(-0x430)) } else { f.at(-0x430) };
                call!(0x27f780, 0x20010016u64, 0u64, text, 0xffff_ffffu64);
                let state = r32(f.at(-0x434));
                if state & 2 != 0 && state & 1 != 0 { call!(0x280220, r64(f.at(-0x430)), 0u64); }
                break;
            }
        }
        let sink = r64(job);
        let close = r64(r64(sink) + 0x20);
        callp!(close, sink);
        call!((); 0x15fcfe0, job);
        if r32(f.at(-0x554)) & 3 == 3 { call!(0x280220, r64(f.at(-0x550)), 0u64); }
        w32(f.at(-0x554), 0xa);
        w32(f.at(-0x558), 4);
        w64(f.at(-0x550), 0xbad);
    }
    call!(0x2cc5e0, reader);
    status
});

/// Looks the "Style" asset up once and keeps it in the engine's global (inlined in several widget setters).
unsafe fn style_type(f: &Frame, this: u64, frame: u64) -> u64 {
    let at = |offset: u64| f.at(offset as i64 - frame as i64);
    let mut kind = r64(img(0x3a97a00));
    if kind != 0 { return kind; }
    let name = img(0x27d87f0);
    w64(at(0x28), 5);
    w64(at(0x20), name);
    w64(at(0x58), 0);
    let hash = call!(0x2d2f90, name, 5u64, 0x18273645u64);
    call!(0x2d3c30, at(0x58), at(0x20), hash as u32);
    let make = r64(r64(this));
    let owner = callp!(make, this);
    let registry = r64(owner + 0x18);
    kind = call!(0x1f1c080, registry, at(0x58));
    if kind == 0 {
        let string = r64(at(0x58));
        let head = if string != 0 { string + 0x18 } else { img(0x2f2f7d0) };
        let mut text = head + 8;
        if (r32(head + 4) >> 1) & 1 != 0 { text = r64(text); }
        w64(at(0x30), text);
        w64(at(0x38), (r32(head) >> 2) as u64);
        kind = call!(0x1f1bf70, registry, at(0x30), 0u32);
    }
    let string = r64(at(0x58));
    w64(img(0x3a97a00), kind);
    if string != 0 {
        let release = r64(r64(string) + 0x18);
        callp!(release, string);
        kind = r64(img(0x3a97a00));
        w64(at(0x58), 0);
    }
    kind
}

/// Changes the style of a widget and applies what depends on it.
port!(0x14a7f10, widget_set_style_b(unused: u64, this: u64, style: u64) {
    let f = Frame::exact(0x48);
    let holder = r64(this + 0x1d8);
    if r64(holder + 0x18) == style { return; }
    call!(0x140dfe0, holder, style, 0u8);
    if style != 0 {
        let index = call!(0x1406690, style) as u32;
        call!(0x1451880, this, index as u64);
    }
    // 143eec0 and 143a470 behind it read cl/dl only: the width table's third argument is dead
    call!(0x143eec0, this, 0xfu8);
    if call!(0x142c250, this + 0xb8, 0x12u32) as u8 == 0 { return; }
    let entry = call!(0x142c0f0, this + 0xb8, 0x12u32);
    if call!(0x2deb20, entry) as u8 == 0 { return; }
    let kind = style_type(&f, this, 0x48);
    call!(0x144fa80, this, kind);
});

/// The C runtime's "invalid argument" answer of the format parser.
unsafe fn format_parser_invalid() -> u32 {
    let errno = call!(0x1a420d0);
    w32(errno, 0x16);
    call!(0x1a4a714);
    u32::MAX
}

/// The C runtime's printf format parser: the two passes over the format string through its state table; the result is the
/// number of characters written.
port!(0x1a36500, crt_format_process(state: u64) -> u32 {
    let _f = Frame::exact(0x28);
    if r64(state + 0x468) == 0 { return format_parser_invalid(); }
    if r64(state + 0x18) == 0 { return format_parser_invalid(); }
    let classes = img(0x288e2b0);
    w32(state + 0x470, r32(state + 0x470).wrapping_add(1));
    if r32(state + 0x470) == 2 { return r32(state + 0x28); }
    loop {
        w32(state + 0x50, 0);
        w32(state + 0x2c, 0);
        loop {
            let at = r64(state + 0x18);
            let c = r8(at);
            w8(state + 0x41, c);
            w64(state + 0x18, r64(state + 0x18).wrapping_add(1));
            if c == 0 { break; }
            if i32r(state + 0x28) < 0 { break; }
            let c = r8(state + 0x41);
            let old = r32(state + 0x2c);
            let class = if c.wrapping_sub(0x20) <= 0x5a { (r8(classes.wrapping_add(c as i8 as i64 as u64).wrapping_sub(0x20)) & 0xf) as u32 } else { 0 };
            let next = (r8(classes + class.wrapping_add(old.wrapping_add(class.wrapping_mul(8))) as u64) >> 4) as u32;
            w32(state + 0x2c, next);
            if next == 8 { return format_parser_invalid(); }
            let done = match next {
                0 => call!(0x1a36e98, state, old as u64) as u8 != 0,
                1 => {
                    w64(state + 0x30, 0);
                    w8(state + 0x40, 0);
                    w32(state + 0x38, u32::MAX);
                    w32(state + 0x3c, 0);
                    w8(state + 0x54, 0);
                    true
                }
                2 => {
                    let flag = match r8(state + 0x41) { 0x20 => 2, 0x23 => 0x20, 0x2b => 1, 0x2d => 4, 0x30 => 8, _ => 0 };
                    if flag != 0 { w32(state + 0x30, r32(state + 0x30) | flag); }
                    true
                }
                3 => {
                    if r8(state + 0x41) == 0x2a {
                        w64(state + 0x20, r64(state + 0x20).wrapping_add(8));
                        let mut width = r32(r64(state + 0x20).wrapping_sub(8));
                        w32(state + 0x34, width);
                        if (width as i32) < 0 {
                            w32(state + 0x30, r32(state + 0x30) | 4);
                            width = width.wrapping_neg();
                            w32(state + 0x34, width);
                        }
                        true
                    } else {
                        call!(0x1a36058, state, state + 0x34) as u8 != 0
                    }
                }
                4 => {
                    w32(state + 0x38, 0);
                    true
                }
                5 => {
                    if r8(state + 0x41) == 0x2a {
                        w64(state + 0x20, r64(state + 0x20).wrapping_add(8));
                        let precision = r32(r64(state + 0x20).wrapping_sub(8));
                        w32(state + 0x38, if (precision as i32) < 0 { u32::MAX } else { precision });
                        true
                    } else {
                        call!(0x1a36058, state, state + 0x38) as u8 != 0
                    }
                }
                // r8 is dead in both: only r8b of it is ever used, and it is set where it is
                6 => call!(0x1a372e8, state, old as u64) as u8 != 0,
                7 => call!(0x1a37b84, state, old as u64) as u8 != 0,
                _ => return u32::MAX,
            };
            if !done { return u32::MAX; }
        }
        if r32(state + 0x2c) != 0 && r32(state + 0x2c) != 7 { return format_parser_invalid(); }
        w32(state + 0x470, r32(state + 0x470).wrapping_add(1));
        if r32(state + 0x470) == 2 { break; }
    }
    r32(state + 0x28)
});

/// Recomputes the attack animation states of an actor's sixteen slots and its own (changes of weapon state are collected
/// into masks and handled), then its attack effect, group and the "has property" bit with the event that announces it.
port!(0x1b21360, actor_refresh_slot_states(actor: u64, mode: u8) {
    let f = Frame::exact(0xb8);
    w8(f.at(0x10), mode);
    let unit = r64(actor + 0x800);
    w64(f.at(-0x90), unit);
    if unit == 0 { return; }
    let chosen = call!(u8; 0x657ee0);
    let secret = r32(img(0x34e4e94)).wrapping_sub(r32(img(0x32c3d48)));
    w8(f.at(0x18), chosen);
    let before = r8(actor + 0x12);
    w8(actor + 0x12, if secret == 0x2b97_8dc5 { before | 0x80 } else { before & 0x7f });
    let pointer_at = |offset: u64| unsafe { r64(unit + offset) & !0x1f };
    let idle = (before as i8 >= 0 || r8((r64(actor + 0x910) & !0x1f) + 0xdc) & 0x10 != 0)
        && !(r8(unit + 0x4c) as i8 > 0)
        && r8(unit + 0x3c) & 0x10 == 0
        && r8(unit + 0x41) & 0x10 == 0
        && r32(pointer_at(if r8(unit + 0x3a) & 4 != 0 { 0x20 } else { 0x18 }) + 0xe8) == 1;
    w8(f.at(8), idle as u8);
    w32(f.at(-0x98), 0);
    w32(f.at(0x20), 0);
    let mut changed = 0u32;
    let slots = actor + 0x930;
    // a slot leaving states 9 and above for 2..5 while idle
    let ends = |idle: bool, slot: u64, state: u32| unsafe { idle && r8(slot) >= 9 && state.wrapping_sub(2) <= 3 };
    let own: u32;
    if call!(0x7874c0) as u8 != 0 {
        let state = call!(u32; 0x1b0e570, actor, chosen, 1u8);
        own = state;
        if chosen == 0x10 {
            w8(actor + 0x940, state as u8);
        } else {
            let slot = slots + chosen as u64;
            let old = r8(slot);
            let mut entered = false;
            if (old == 4 || old == 5) && state as i32 > 5 {
                entered = call!(0x1b18880, actor, chosen) as u8 != 0;
            }
            if entered {
                w32(f.at(0x20), r32(f.at(0x20)) | 1u32.wrapping_shl(chosen as u32));
            } else if ends(idle, slot, state) {
                changed = 1u32.wrapping_shl(chosen as u32);
                w32(f.at(-0x98), changed);
            }
            w8(slot, state as u8);
            w8(actor + 0x940, state as u8);
        }
    } else {
        call!(0x789490, f.at(-0x94));
        let idle = r8(f.at(8)) != 0;
        for i in 0..0x10u8 {
            let bit = 1u32 << i;
            if r32(f.at(-0x94)) & bit == 0 { continue; }
            let state = call!(u32; 0x1b0e570, actor, i, 1u8);
            let slot = slots + i as u64;
            let old = r8(slot);
            if (old == 4 || old == 5) && state as i32 > 5 && call!(0x1b18880, actor, i) as u8 != 0 {
                w32(f.at(0x20), r32(f.at(0x20)) | bit);
            } else if ends(idle, slot, state) {
                changed |= bit;
                w32(f.at(-0x98), changed);
            }
            w8(slot, state as u8);
        }
        let mut state = call!(u32; 0x1b0e570, actor, 0x10u8, 1u8) as u8;
        let chosen = r8(f.at(0x18));
        w8(actor + 0x940, state);
        if chosen != 0x10 { state = r8(slots + chosen as u64); }
        own = state as u32;
    }
    let unit = r64(f.at(-0x90));
    if r32(f.at(0x20)) != 0 { call!(0x1c058b0, f.at(0x20), unit); }
    if changed != 0 { call!(0x1b0f220, actor, f.at(-0x98)); }
    let group = call!(u32; 0xa3fac0, unit);
    if group != call!(u32; 0x1a9cbb0, actor) { call!((); 0x1aad690, actor, group); }
    call!(0x1b20fd0, actor, own as u64, r8(f.at(0x10)) as u64);
    let had = (r8(actor + 0x1a) >> 4) & 1;
    let source = r64(actor + 0x800);
    let mut has = 0u8;
    if source != 0 {
        let index = r8(source + 0x44) as u32;
        let first = call!(u32; 0x99eb60, source, 0u8);
        let mask = first | call!(u32; 0x99e110, source, 0u8) | 1u32.wrapping_shl(index);
        let low = !(r32(img(0x339feb8)).wrapping_sub(r32(img(0x32c51f8))));
        let high = !(r32(img(0x339febc)).wrapping_sub(r32(img(0x32c403c))));
        w32(f.at(8), low);
        w32(f.at(0xc), high);
        has = (r32(r64(f.at(8)) + 0x1c) & mask != 0) as u8;
    }
    if has != 0 { w8(actor + 0x1a, r8(actor + 0x1a) | 0x10); } else { w8(actor + 0x1a, r8(actor + 0x1a) & 0xef); }
    if had == has { return; }
    let event = img(if has != 0 { 0x3b5d260 } else { 0x3b5d238 });
    let holder = unit + if r8(unit + 0x39) & 0x40 == 0 { 0x18 } else { 0x20 };
    let name = call!(0x201a3a0, holder, f.at(0x18));
    w64(f.at(8), 0);
    call!(0x6344a0, f.at(8), name);
    let message = f.at(-0x88);
    call!((); 0x1b7ac00, message, f.at(8), event);
    let held = r64(f.at(8));
    if held != 0 {
        let release = r64(r64(held) + 0x18);
        callp!(release, held);
    }
    call!((); 0x1a9cf60, actor, message);
    call!(0x1b7b740, message);
});

/// Cast against a convex hull held as planes, the hull placed by a rotation and a position: a ray (no radius) is clipped
/// by the planes in the hull's space; a swept shape goes to the general time of impact (16f7b60).
port!(0x170d1d0, hull_cast(hull: u64, out: u64, cast: u64, pose: u64) -> u8 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x188);
    let v = |a: u64| unsafe { rd::<__m128>(a) };
    macro_rules! swap { ($x:expr, $m:literal) => {{ let x = $x; _mm_shuffle_ps(x, x, $m) }} }
    let radius = v(cast + 0x20);
    let done = |found: u8| {
        // the fields of a hit that do not depend on how it was found
        unsafe {
            w32(out + 0x34, 0);
            w32(out + 0x30, u32::MAX);
            w16(out + 0x38, 0xffff);
            w64(out + 0x3c, 0);
        }
        found
    };
    if _mm_movemask_ps(_mm_cmple_ps(radius, v(img(0x3abb460)))) != 0xf {
        let input = f.at(-0x138);
        let turn = v(pose);
        wr(input + 0x40, turn);
        wr(input + 0x60, v(img(0x3abb4b0)));
        let delta = _mm_sub_ps(v(cast + 0x10), v(cast));
        wr(input + 0x30, radius);
        let place = v(pose + 0x10);
        w64(input, r64(hull + 0x20));
        let count = r32(hull + 0x40);
        wr(input + 0x80, delta);
        let other = v(cast + 0x40);
        wr(input + 0x50, place);
        let limit = v(cast + 0x30);
        wr(input + 0xa0, other);
        w32(input + 8, count);
        wr(input + 0x10, _mm_setzero_ps());
        w64(input + 0x20, cast);
        w32(input + 0x28, 1);
        wr(input + 0x70, _mm_setzero_ps());
        wr(input + 0x90, limit);
        let result = f.at(-0x168);
        let found = call!(0x16f7b60, result, input) as u8;
        if found == 0 { return 0; }
        let point = v(result);
        let normal = v(result + 0x10);
        wr(out, point);
        wr(out + 0x20, v(result + 0x20));
        wr(out + 0x10, normal);
        return done(found);
    }
    let turn = v(pose);
    let count = i32r(hull + 0x44) as i64;
    let start = v(cast);
    let end = v(cast + 0x10);
    let mut upper = v(cast + 0x30);
    let mut lower = _mm_setzero_ps();
    let zero = _mm_setzero_ps();
    let (yzx, zxy, w) = (swap!(turn, 0xd2), swap!(turn, 0xc9), swap!(turn, 0xff));
    let place = v(pose + 0x10);
    // into the hull's space: the start point and the segment
    let back = |p: __m128| unsafe {
        let t = _mm_add_ps(_mm_sub_ps(_mm_mul_ps(swap!(p, 0xc9), yzx), _mm_mul_ps(swap!(p, 0xd2), zxy)), _mm_mul_ps(w, p));
        let u = _mm_sub_ps(_mm_mul_ps(swap!(t, 0xc9), yzx), _mm_mul_ps(swap!(t, 0xd2), zxy));
        _mm_add_ps(_mm_add_ps(u, u), p)
    };
    let origin = back(_mm_sub_ps(start, place));
    let second = _mm_sub_ps(end, place);
    let t = _mm_add_ps(_mm_sub_ps(_mm_mul_ps(swap!(second, 0xc9), yzx), _mm_mul_ps(swap!(second, 0xd2), zxy)), _mm_mul_ps(w, second));
    let u = _mm_sub_ps(_mm_mul_ps(swap!(t, 0xc9), yzx), _mm_mul_ps(swap!(t, 0xd2), zxy));
    let along = _mm_sub_ps(_mm_add_ps(_mm_add_ps(u, u), second), origin);
    let mut face = -1i32;
    let all = |m: __m128| unsafe { _mm_movemask_ps(m) == 0xf };
    let sum3 = |x: __m128| unsafe { _mm_add_ps(_mm_add_ps(swap!(x, 0x55), swap!(x, 0)), swap!(x, 0xaa)) };
    if count > 0 {
        let planes = r64(hull + 0x28);
        let parallel = v(img(0x3abb480));
        for i in 0..count {
            let plane = v(planes + 16 * i as u64);
            let at = sum3(_mm_mul_ps(plane, origin));
            let rate = sum3(_mm_mul_ps(plane, along));
            let room = _mm_sub_ps(swap!(plane, 0xff), at);
            if all(_mm_cmplt_ps(parallel, sum3(_mm_mul_ps(rate, rate)))) {
                let divide = |n: __m128| unsafe {
                    let r = _mm_rcp_ps(rate);
                    let square = _mm_mul_ps(_mm_mul_ps(r, r), rate);
                    _mm_mul_ps(_mm_sub_ps(_mm_add_ps(r, r), square), n)
                };
                if all(_mm_cmplt_ps(rate, zero)) && all(_mm_cmplt_ps(room, _mm_mul_ps(rate, lower))) {
                    lower = divide(room);
                    face = i as i32;
                } else if all(_mm_cmplt_ps(zero, rate)) && all(_mm_cmplt_ps(room, _mm_mul_ps(rate, upper))) {
                    upper = divide(room);
                }
            } else if all(_mm_cmplt_ps(room, zero)) {
                return 0;
            }
            if all(_mm_cmplt_ps(upper, lower)) { return 0; }
        }
    }
    if face < 0 { return 0; }
    wr(out + 0x20, lower);
    wr(out, _mm_add_ps(_mm_mul_ps(_mm_sub_ps(end, start), lower), start));
    let turn = v(pose);
    let (zxy, yzx, w) = (swap!(turn, 0xc9), swap!(turn, 0xd2), swap!(turn, 0xff));
    let normal = v(r64(hull + 0x28).wrapping_add((face as i64 * 16) as u64));
    let t = _mm_add_ps(_mm_sub_ps(_mm_mul_ps(swap!(normal, 0xd2), zxy), _mm_mul_ps(swap!(normal, 0xc9), yzx)), _mm_mul_ps(w, normal));
    let u = _mm_sub_ps(_mm_mul_ps(swap!(t, 0xd2), zxy), _mm_mul_ps(swap!(t, 0xc9), yzx));
    wr(out + 0x10, _mm_add_ps(_mm_add_ps(u, u), normal));
    done(1)
});

/// Mass, centre and inertia of a convex hull of the given density: the fan of each face against the first point summed as
/// tetrahedra (16f0b60's kind of integrals), then moved by the parallel axis theorem. +0x30 is never computed: the
/// original copies what lies in its frame.
port!(0x170b770, hull_mass_properties(hull: u64, out: u64, density: f32) {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x168);
    let v = |a: u64| unsafe { rd::<__m128>(a) };
    macro_rules! swap { ($x:expr, $m:literal) => {{ let x = $x; _mm_shuffle_ps(x, x, $m) }} }
    let points = r64(hull + 0x20);
    let faces = i32r(hull + 0x44) as i64;
    let zero = _mm_setzero_ps();
    let reference = v(points);
    let (mut volume, mut first, mut square, mut product) = (zero, zero, zero, zero);
    if faces > 0 {
        let edges = r64(hull + 0x38);
        let starts = r64(hull + 0x30);
        let vertex = |edge: u64| unsafe { _mm_sub_ps(v(points + r8(edges + edge * 4 + 1) as u64 * 16), reference) };
        for face in 0..faces as u64 {
            let start = r8(starts + face) as u64;
            let second = r8(edges + start * 4 + 3) as u64;
            let a = vertex(start);
            let mut b = vertex(second);
            let mut edge = r8(edges + second * 4 + 3) as u64;
            let a_square = _mm_mul_ps(a, a);
            let a_cube = _mm_mul_ps(a_square, a);
            loop {
                let c = vertex(edge);
                let along = _mm_sub_ps(b, a);
                let across = _mm_sub_ps(c, a);
                let normal = _mm_sub_ps(_mm_mul_ps(swap!(across, 0xd2), swap!(along, 0xc9)), _mm_mul_ps(swap!(across, 0xc9), swap!(along, 0xd2)));
                let pair = _mm_add_ps(b, a);
                let f1 = _mm_add_ps(pair, c);
                let t1 = _mm_add_ps(_mm_mul_ps(pair, b), a_square);
                volume = _mm_add_ps(volume, _mm_mul_ps(swap!(f1, 0), swap!(normal, 0)));
                let f2 = _mm_add_ps(_mm_mul_ps(f1, c), t1);
                let t2 = _mm_add_ps(_mm_mul_ps(t1, b), a_cube);
                let g1 = _mm_add_ps(_mm_mul_ps(_mm_add_ps(f1, b), b), f2);
                first = _mm_add_ps(first, _mm_mul_ps(f2, normal));
                let f3 = _mm_add_ps(t2, _mm_mul_ps(f2, c));
                let g0 = _mm_add_ps(_mm_mul_ps(_mm_add_ps(f1, a), a), f2);
                square = _mm_add_ps(square, _mm_mul_ps(f3, normal));
                let g2 = _mm_add_ps(_mm_mul_ps(_mm_add_ps(f1, c), c), f2);
                let turned = |p: __m128| unsafe { _mm_unpacklo_ps(_mm_unpacklo_ps(swap!(p, 0x55), p), _mm_unpacklo_ps(swap!(p, 0xaa), zero)) };
                let mut mixed = _mm_mul_ps(g1, turned(b));
                mixed = _mm_add_ps(mixed, _mm_mul_ps(g0, turned(a)));
                mixed = _mm_add_ps(mixed, _mm_mul_ps(g2, turned(c)));
                product = _mm_add_ps(product, _mm_mul_ps(mixed, normal));
                let next = r8(edges + edge * 4 + 3) as u64;
                b = c;
                edge = next;
                if next == start { break; }
            }
        }
    }
    let whole = v(img(0x282f950));
    square = _mm_mul_ps(square, v(img(0x28307d0)));
    product = _mm_mul_ps(product, v(img(0x28307c0)));
    let volume = _mm_mul_ps(whole, volume);
    let mass = _mm_cvtss_f32(_mm_mul_ss(volume, _mm_set_ss(density)));
    let mut centre = zero;
    if _mm_movemask_ps(_mm_cmplt_ps(zero, volume)) == 0xf {
        let r = _mm_rcp_ps(volume);
        let over = _mm_sub_ps(_mm_add_ps(r, r), _mm_mul_ps(_mm_mul_ps(r, r), volume));
        centre = _mm_mul_ps(over, _mm_mul_ps(v(img(0x28307e0)), first));
    }
    // the tensor about the first point, times the density
    let scale = _mm_set1_ps(density);
    let sign = _mm_set_ss(rd::<f32>(img(0x2649fc0)));
    let py = _mm_xor_ps(swap!(product, 0x55), sign);
    let pz = _mm_xor_ps(swap!(product, 0xaa), sign);
    let flipped = _mm_xor_ps(product, sign);
    let m = _mm_set_ss(mass);
    let sz = swap!(square, 0xaa);
    let sy = swap!(square, 0x55);
    let zx = _mm_add_ss(sz, square);
    let zy = _mm_add_ss(sz, sy);
    let yx = _mm_add_ss(sy, square);
    let row0 = _mm_mul_ps(_mm_unpacklo_ps(_mm_unpacklo_ps(zy, pz), _mm_unpacklo_ps(flipped, zero)), scale);
    let row1 = _mm_mul_ps(_mm_unpacklo_ps(_mm_unpacklo_ps(flipped, py), _mm_unpacklo_ps(zx, zero)), scale);
    let row2 = _mm_mul_ps(_mm_unpacklo_ps(_mm_unpacklo_ps(pz, yx), _mm_unpacklo_ps(py, zero)), scale);
    // about the centre of mass
    let minus = _mm_xor_ps(m, sign);
    let cy = swap!(centre, 0x55);
    let cz = swap!(centre, 0xaa);
    let mx = _mm_mul_ss(centre, minus);
    let y0 = _mm_sub_ss(swap!(row0, 0x55), _mm_mul_ss(mx, cy));
    let z0 = _mm_sub_ss(swap!(row0, 0xaa), _mm_mul_ss(mx, cz));
    let cy2 = _mm_mul_ss(cy, cy);
    let cz2 = _mm_mul_ss(cz, cz);
    let z1 = _mm_sub_ss(swap!(row1, 0xaa), _mm_mul_ss(_mm_mul_ss(cy, minus), cz));
    let x0 = _mm_add_ss(_mm_mul_ss(_mm_add_ss(cy2, cz2), minus), row0);
    let cx2 = _mm_mul_ss(centre, centre);
    let column0 = _mm_unpacklo_ps(_mm_unpacklo_ps(x0, z0), _mm_unpacklo_ps(y0, zero));
    let y1 = _mm_add_ss(_mm_mul_ss(_mm_add_ss(cx2, cz2), minus), swap!(row1, 0x55));
    wr(out + 0x50, mass);
    let column1 = _mm_unpacklo_ps(_mm_unpacklo_ps(y0, z1), _mm_unpacklo_ps(y1, zero));
    let z2 = _mm_add_ss(_mm_mul_ss(_mm_add_ss(cx2, cy2), minus), swap!(row2, 0xaa));
    let column2 = _mm_unpacklo_ps(_mm_unpacklo_ps(z0, z2), _mm_unpacklo_ps(z1, zero));
    // and from there to the origin of the hull's points
    let world = _mm_add_ps(centre, reference);
    wr(out + 0x40, world);
    let wx = _mm_mul_ss(world, m);
    let wz = swap!(world, 0xaa);
    let wy = swap!(world, 0x55);
    let z0 = _mm_sub_ss(swap!(column0, 0xaa), _mm_mul_ss(wx, wz));
    let y0 = _mm_sub_ss(swap!(column0, 0x55), _mm_mul_ss(wx, wy));
    let z1 = _mm_sub_ss(swap!(column1, 0xaa), _mm_mul_ss(_mm_mul_ss(wy, m), wz));
    let wy2 = _mm_mul_ss(wy, wy);
    let wz2 = _mm_mul_ss(wz, wz);
    let x0 = _mm_add_ss(_mm_mul_ss(_mm_add_ss(wy2, wz2), m), column0);
    let wx2 = _mm_mul_ss(world, world);
    wr(out, _mm_unpacklo_ps(_mm_unpacklo_ps(x0, z0), _mm_unpacklo_ps(y0, zero)));
    let y1 = _mm_add_ss(_mm_mul_ss(_mm_add_ss(wx2, wz2), m), swap!(column1, 0x55));
    let z2 = _mm_add_ss(_mm_mul_ss(_mm_add_ss(wx2, wy2), m), swap!(column2, 0xaa));
    wr(out + 0x10, _mm_unpacklo_ps(_mm_unpacklo_ps(y0, z1), _mm_unpacklo_ps(y1, zero)));
    wr(out + 0x20, _mm_unpacklo_ps(_mm_unpacklo_ps(z0, z2), _mm_unpacklo_ps(z1, zero)));
    wr(out + 0x30, v(f.at(-0xb8)));
});

/// Sets the play rate of a locomotion animation: the unit's speed against the speed the model's node was made for, capped,
/// after finding the sequence; then hands both on.
port!(0x1b2f9c0, locomotion_set_rate(anim: u64, order: u64, actor: u64) -> u8 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x148);
    let model = r64(actor + 0x6f0);
    let key = r32(anim + 0xdc);
    let now = call!(0x7bf1f0);
    if call!(0x1265380, model, anim + 0xf8, key, key.wrapping_add(1), 1u16, now) as u8 == 0 { return 0; }
    let whole = rd::<f32>(img(0x2643310));
    let mut limit = whole;
    if call!(0x9b4470, order) != 0 {
        call!(0x2020ae0, anim + 0xf0, f.at(8));
        let value = call!(f32; 0x1c11910, f.at(8), r8(order + 0x5e));
        if value >= 0.0 { limit = _mm_cvtss_f32(_mm_min_ss(_mm_set_ss(value), _mm_set_ss(whole))); }
    }
    let data = r64(anim + 0x18) & !0x1f;
    let first = rd::<f32>(data + 0x1114);
    if first >= 0.0 { limit = _mm_cvtss_f32(_mm_min_ss(_mm_set_ss(first), _mm_set_ss(limit))); }
    let second = rd::<f32>(data + 0x111c);
    if second >= 0.0 { limit = _mm_cvtss_f32(_mm_min_ss(_mm_set_ss(second), _mm_set_ss(limit))); }
    if limit == whole || limit.is_nan() || whole.is_nan() { limit = rd::<f32>(img(0x2649fb4)); }
    let facing = f.at(-0xb8);
    call!(0x1adbee0, actor, facing, r32(anim + 0xdc));
    let request = f.at(-0xf8);
    w32(request + 0xc, r32(facing));
    w32(request + 0x14, r32(facing + 8));
    w32(request + 0x18, r32(anim + 0x9c));
    w32(request + 0x20, r32(anim + 0xa4));
    w32(request + 0x10, r32(facing + 4));
    w32(request + 0x1c, r32(anim + 0xa0));
    w64(request, 0);
    w32(request + 8, 0);
    w8(request + 0x24, 0);
    call!(0x1b2e460, anim, request);
    let (x, y, z) = (_mm_set_ss(rd::<f32>(request)), _mm_set_ss(rd::<f32>(request + 4)), _mm_set_ss(rd::<f32>(request + 8)));
    let squared = _mm_add_ss(_mm_add_ss(_mm_mul_ss(x, x), _mm_mul_ss(y, y)), _mm_mul_ss(z, z));
    let length = _mm_sqrt_ss(squared);
    let factor = call!(f32; 0x1a40bf0, limit);
    let speed = _mm_mul_ss(length, _mm_set_ss(factor));
    let node = call!(0x12fc2e0, r64(model + 0x150), r32(anim + 0xdc));
    if node == 0 { return 0; }
    let source = call!(0x1265d50, model, r32(anim + 0xdc));
    if source == 0 { return 0; }
    let record = f.at(-0x118);
    pose_key(source, record, f.at(-0xa8), f.at(-0xf8), f.at(-0xc8));
    let made_for = call!(f32; 0x12fc710, node + 8, record);
    let rate = if made_for > 0.0 { _mm_div_ss(speed, _mm_set_ss(made_for)) } else { _mm_setzero_ps() };
    let rate = _mm_cvtss_f32(_mm_min_ss(rate, _mm_set_ss(rd::<f32>(img(0x263ffc8)))));
    if call!(0x1265af0, model, anim + 0x84, anim + 0xf8, rate) as u8 == 0 { return 0; }
    call!(0x1b307e0, anim, anim + 0x84, anim + 0x9c) as u8
});

/// The lane's last block, as the list stands now.
unsafe fn lane_last(lane: u64) -> u64 { r64(r64(lane + 0x198).wrapping_add(r32(lane + 0x188) as u64 * 8).wrapping_sub(8)) }

/// Puts a block of a timeline into a lane: the blocks it overlaps are trimmed, split or removed, the changes recorded in the
/// edit (when there is one). The result says what was done (0x80 trimmed, 0x100 placed, 0x200 removed).
port!(0x1f66f80, lane_place_block(lane: u64, block: u64, edit: u64, mode: u32, merge: u8, keep: u8) -> u32 {
    let f = Frame::exact(0xe8);
    w32(f.at(0x20), mode);
    w64(f.at(0x18), edit);
    if block == 0 { return 0; }
    // [vtable + at](object)
    let method = |object: u64, at: u64| unsafe { let code = r64(r64(object) + at); callp!(code, object) };
    let value = |object: u64, at: u64| method(object, at) as u32 as i32;
    let refresh = || unsafe { call!(0x1f3d2d0, r64(lane + 8), 1u8, 1u8, 1u8); };
    w64(f.at(-0xb0), 0);
    if mode == 0 {
        call!(0x1f65460, block, 0u8);
    } else if mode.wrapping_sub(1) <= 1 {
        let count = r32(lane + 0x188);
        if count != 0 {
            let list = r64(lane + 0x198);
            let mut i = 0u32;
            loop {
                if block == r64(list + i as u64 * 8) {
                    call!((); 0x1f690b0, lane + 0x188, i as u64, 1u32);
                    break;
                }
                i += 1;
                if i >= count { break; }
            }
        }
    }
    if edit == 0 {
        call!(0x1f68fd0, lane, block, 0u32);
        let code = r64(r64(lane) + 0x1b8);
        callp!(code, lane, 1u8);
        refresh();
        return 8;
    }
    let mut done = 0u32;
    let shown = (keep != 0 && method(block, 0xd8) as u8 != 0) || (method(block, 0xf8) as u8 == 0 && r32(block + 0xc4) != 0);
    w8(f.at(0x10), shown as u8);
    call!(0x1f655f0, block, 0u8, edit, 1u8);
    let start = value(block, 0x118);
    w32(f.at(-0xc4), start as u32);
    let end = value(block, 0xe0);
    let mut i = r32(lane + 0x188).wrapping_sub(1) as i32;
    w32(f.at(-0xc8), end as u32);
    while i >= 0 {
        let item = r64(r64(lane + 0x198).wrapping_add((i as i64 * 8) as u64));
        'next: {
            if item == 0 { break 'next; }
            let from = value(item, 0x118);
            w32(f.at(-0xb8), from as u32);
            let to = value(item, 0xe0);
            if start > from && end < to {
                // the new block lies inside: the old one is cut in two around it
                call!(0x1fe20b0, edit, item, img(0x2664ef8));
                call!(0x1fe20b0, edit, item, img(0x2664ee8));
                call!(0x1f65480, item, start.wrapping_sub(from) as u32);
                if method(item, 0xf8) as u8 == 0 { w64(f.at(-0xb0), r32(item + 0xc4) as u64); }
                call!(0x1f655f0, item, 0u8, edit, 1u8);
                if mode != 2 { call!(0x1fe1eb0, edit, block, 1u8); }
                call!(0x1f68fd0, lane, block, i.wrapping_add(1) as u32);
                let tail = call!(0x1f63370, item);
                call!(0x1f65700, tail, end as u32);
                call!(0x1f65480, tail, to.wrapping_sub(end) as u32);
                method(tail, 0x98);
                call!(0x1fe1eb0, edit, tail, 1u8);
                call!(0x1f68fd0, lane, tail, i.wrapping_add(2) as u32);
                if lane_last(lane) == tail && r32(f.at(-0xb0)) != 0 && shown { call!(0x1f655f0, tail, 1u8, 0u64, 1u8); }
                refresh();
                return done | 0x180;
            }
            if start <= from && to <= end {
                // the old block is covered
                let covered = merge == 0
                    || (value(block, 0x118) == value(item, 0x118) && {
                        let theirs = value(item, 0xe0);
                        value(block, 0xe0) == theirs
                    });
                if covered {
                    let code = r64(r64(lane) + 0x208);
                    callp!(code, lane, i as u32, edit);
                    done |= 0x200;
                    break 'next;
                }
            }
            let low = if from >= start { from } else { start };
            let high = if end < to { end } else { to };
            if high <= low {
                if to > start { break 'next; }
                if mode != 2 { call!(0x1fe1eb0, edit, block, 1u8); }
                call!(0x1f655f0, item, 0u8, edit, 1u8);
                call!(0x1f68fd0, lane, block, i.wrapping_add(1) as u32);
                if lane_last(lane) == block {
                    let limit = i32r(r64(lane + 8) + 0x94);
                    if value(block, 0xe0) > limit && shown { call!(0x1f655f0, block, 1u8, 0u64, 0u8); }
                }
                refresh();
                return done | 0x100;
            }
            if merge != 0 {
                let at = value(block, 0x118);
                if at < low || at >= high {
                    let theirs = value(item, 0x118);
                    let ours = value(block, 0x118);
                    call!(0x1f65480, block, theirs.wrapping_sub(ours) as u32);
                    done |= 0x80;
                    break 'next;
                }
            }
            call!(0x1fe20b0, edit, item, img(0x28de6ac));
            call!(0x1fe20b0, edit, item, img(0x2664ef8));
            call!(0x1fe20b0, edit, item, img(0x2664ee8));
            done |= 0x80;
            let cut = low.wrapping_sub(high);
            if i32r(f.at(-0xb8)) < start {
                call!(0x1f65510, item, 0u32);
                let length = call!(u32; 0x1f64620, item);
                call!(0x1f65480, item, length.wrapping_add(cut as u32));
                if mode != 2 { call!(0x1fe1eb0, edit, block, 1u8); }
                call!(0x1f68fd0, lane, block, i.wrapping_add(1) as u32);
                if lane_last(lane) == block && shown { call!(0x1f655f0, block, 1u8, 0u64, 1u8); }
                refresh();
                return done | 0x100;
            }
            call!(0x1f65700, item, end as u32);
            let length = call!(u32; 0x1f64620, item);
            call!(0x1f65480, item, length.wrapping_add(cut as u32));
        }
        i -= 1;
    }
    let ends_at = value(block, 0xe0);
    let edge = call!(u32; 0x1f33080, r64(lane + 8)) as i32;
    if ends_at != edge && method(block, 0xf8) as u8 == 0 && r32(block + 0xc4) != 0 {
        // a key for the block's duration, up to the edge
        let key = f.at(-0x98);
        w32(f.at(-0x58), 1);
        for k in 0..8u64 { w64(key + 8 * k, 0); }
        w64(f.at(-0x54), 0x21);
        w32(f.at(-0x4c), 0);
        w64(f.at(-0x48), 0);
        let at = value(block, 0x118);
        let edge = call!(u32; 0x1f33080, r64(lane + 8));
        let tag = r32(img(0x2f37288));
        w32(key, edge.wrapping_sub(at as u32));
        let flags = r32(img(0x3b8c008));
        w32(f.at(-0x40), tag);
        if flags & 1 == 0 {
            w64(f.at(-0xb0), img(0x2664ef8));
            w32(img(0x3b8c008), flags | 1);
            w64(f.at(-0xa8), 8);
            w64(img(0x3b8c000), 0);
            let hash = call!(0x2d2f90, img(0x2664ef8), 8u64, 0x18273645u64);
            call!(0x2d3c30, img(0x3b8c000), f.at(-0xb0), hash as u32);
            call!(0x1a21ec4, img(0x2625d10));
        }
        call!((); 0x1f20120, block, img(0x3b8c000), key, 1u8);
        let held = r64(f.at(-0x48));
        if held != 0 {
            let release = r64(r64(held) + 0x18);
            callp!(release, held);
            w64(f.at(-0x48), 0);
        }
        if r32(f.at(-0x54)) & 3 == 3 { call!(0x280220, r64(f.at(-0x50)), 0u64); }
    }
    call!(0x1f68fd0, lane, block, 0u32);
    if r32(lane + 0x188) == 1 && shown { call!(0x1f655f0, block, 1u8, edit, 1u8); }
    done |= 0x100;
    if mode != 2 { call!(0x1fe1eb0, edit, block, 1u8); }
    refresh();
    done
});

/// The C runtime's memmove: every size path of the original loads before it overwrites, so overlaps copy whole.
port!(0x1a282e0, crt_memmove(to: u64, from: u64, count: u64) -> u64 {
    core::ptr::copy(from as *const u8, to as *mut u8, count as usize);
    to
});

/// Blends the six values of the animation layers with the highest priority into `out`; a top layer that asks for it lets
/// the next priority show through by what its weight leaves, and a sum of weights below the layers' count is filled up
/// with the identity values.
port!(0x1ab06c0, blend_priority_layers(list: u64, out: u64, mask: u32) -> u8 {
    use core::arch::x86_64::*;
    let _f = Frame::exact(0xa8);
    let inline = r32(list + 8);
    let count = inline.wrapping_add(r32(list + 0x20));
    if count == 0 { return 0; }
    let item = |i: u32| unsafe { r64(if i >= inline { r64(list + 0x30) + i.wrapping_sub(inline) as u64 * 8 } else { list + 0x10 + i as u64 * 8 }) };
    // layers hidden by the mask or switched off
    let skipped = |layer: u64| unsafe { (mask == 1 && r8(layer + 0xd) as u32 & mask != 0) || (r8(layer + 0xd) as i8 as i32 >> 1) & 1 != 0 };
    let load = |a: u64| unsafe { _mm_set_ss(rd::<f32>(a)) };
    let value = |v: __m128| unsafe { _mm_cvtss_f32(v) };
    let lowest = rd::<f32>(img(0x2649fb4));
    let (mut best, mut second) = (_mm_set_ss(lowest), _mm_set_ss(lowest));
    let mut top = 0u64;
    for i in 0..count {
        let layer = item(i);
        if skipped(layer) { continue; }
        let priority = load(layer + 8);
        if value(priority) > value(best) {
            second = _mm_max_ss(best, second);
            top = layer;
            best = priority;
        } else {
            second = _mm_max_ss(priority, second);
        }
    }
    if !(value(best) < lowest || value(best) > lowest) { return 0; }
    let one = load(img(0x263ffc8));
    let mut rest = one;
    let mut floor = best;
    if (r8(top + 0xd) as i8 as i32 >> 5) & 1 != 0 {
        let mut weight = _mm_set_ss(lowest);
        let mut at_top = 0u32;
        for i in 0..count {
            let layer = item(i);
            let priority = rd::<f32>(layer + 8);
            if !(value(best) < priority || value(best) > priority) {
                weight = load(layer + 0x74);
                at_top = at_top.wrapping_add(1);
            }
        }
        if at_top == 1 && (value(second) < lowest || value(second) > lowest) {
            rest = _mm_sub_ss(one, weight);
            floor = second;
        }
    }
    let (mut used, mut full) = (0u32, 0u32);
    let mut total = _mm_setzero_ps();
    let mut identity_at = [_mm_setzero_ps(); 3];
    let mut i = 0u32;
    while i < count {
        let layer = item(i);
        i += 1;
        if skipped(layer) { continue; }
        let priority = load(layer + 8);
        if !(value(priority) >= value(floor)) { continue; }
        let mut weight = load(layer + 0x74);
        if value(priority) < value(best) || value(priority) > value(best) { weight = _mm_mul_ss(weight, rest); }
        used = used.wrapping_add(1);
        let mut six = [_mm_setzero_ps(); 6];
        for k in 0..6 { six[k] = _mm_mul_ss(weight, load(layer + 0x28 + 4 * k as u64)); }
        if used != 1 {
            for k in 0..3 {
                six[k] = _mm_add_ss(six[k], load(out + 4 * k as u64));
            }
            for k in 0..3 { wr(out + 4 * k as u64, value(six[k])); }
            for k in 3..6 { six[k] = _mm_add_ss(six[k], load(out + 4 * k as u64)); }
        } else {
            for k in 0..3 { wr(out + 4 * k as u64, value(six[k])); }
        }
        wr(out + 0x14, value(six[5]));
        total = _mm_add_ss(total, weight);
        wr(out + 0x10, value(six[4]));
        wr(out + 0xc, value(six[3]));
        if (r8(layer + 0xd) as i8 as i32 >> 5) & 1 != 0 { full = full.wrapping_add(1); }
    }
    if value(total) > 0.0 {
        if used == full {
            let missing = _mm_sub_ss(_mm_cvtsi64_ss(_mm_setzero_ps(), full as i64), total);
            let identity = call!(0x1a9c070);
            total = _mm_add_ss(total, missing);
            let mut six = [_mm_setzero_ps(); 6];
            for k in 0..2 { six[k] = _mm_mul_ss(missing, load(identity + 4 * k as u64)); }
            for k in 2..6 { six[k] = _mm_mul_ss(load(identity + 4 * k as u64), missing); }
            for k in 0..3 { six[k] = _mm_add_ss(six[k], load(out + 4 * k as u64)); }
            for k in 0..3 { wr(out + 4 * k as u64, value(six[k])); }
            for k in 3..6 { six[k] = _mm_add_ss(six[k], load(out + 4 * k as u64)); }
            for k in 3..6 { wr(out + 4 * k as u64, value(six[k])); }
        }
        let four = rd::<__m128>(out);
        let inverse = _mm_div_ss(one, total);
        let spread = _mm_shuffle_ps(inverse, inverse, 0);
        wr(out, _mm_mul_ps(four, spread));
        let fifth = _mm_mul_ss(spread, load(out + 0x10));
        let sixth = _mm_mul_ss(spread, load(out + 0x14));
        wr(out + 0x14, value(sixth));
        wr(out + 0x10, value(fifth));
    }
    1
});

/// The C runtime's fmodf, with its NaN and domain-error answers.
port!(0x1a409a0, crt_fmodf(x: f32, y: f32) -> f32 {
    let _f = Frame::exact(0x58);
    let (a, b) = (x.to_bits(), y.to_bits());
    let zero = a & 0x7fff_ffff == 0;
    if !zero && x.is_nan() { return f32::from_bits(a | 0x40_0000); }
    if (zero || x.is_finite()) && y.is_nan() { return f32::from_bits(b | 0x40_0000); }
    if x.is_infinite() || y == 0.0 {
        return call!(f32; 0x1a5c9fc, img(0x2890178), 0x16u32, 0xffc00000u32, 1u32, 8u64, 0x21u64, a as u64, b as u64, 2u64);
    }
    if zero || y.is_infinite() { return x; }
    x % y
});

/// blend_priority_layers for sixteen values a layer (a matrix); the identity comes from a table scaled by what is missing.
port!(0x1aafe70, blend_priority_matrices(list: u64, out: u64, mask: u32) -> u8 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x168);
    let inline = r32(list + 8);
    let count = inline.wrapping_add(r32(list + 0x20));
    if count == 0 { return 0; }
    let item = |i: u32| unsafe { r64(if i >= inline { r64(list + 0x30) + i.wrapping_sub(inline) as u64 * 8 } else { list + 0x10 + i as u64 * 8 }) };
    // layers hidden by the mask or switched off
    let skipped = |layer: u64| unsafe { (mask == 1 && r8(layer + 0xd) as u32 & mask != 0) || (r8(layer + 0xd) as i8 as i32 >> 1) & 1 != 0 };
    let load = |a: u64| unsafe { _mm_set_ss(rd::<f32>(a)) };
    let value = |v: __m128| unsafe { _mm_cvtss_f32(v) };
    let lowest = rd::<f32>(img(0x2649fb4));
    let (mut best, mut second) = (_mm_set_ss(lowest), _mm_set_ss(lowest));
    let mut top = 0u64;
    for i in 0..count {
        let layer = item(i);
        if skipped(layer) { continue; }
        let priority = load(layer + 8);
        if value(priority) > value(best) {
            second = _mm_max_ss(best, second);
            top = layer;
            best = priority;
        } else {
            second = _mm_max_ss(priority, second);
        }
    }
    if !(value(best) < lowest || value(best) > lowest) { return 0; }
    let one = load(img(0x263ffc8));
    let mut rest = one;
    let mut floor = best;
    if (r8(top + 0xd) as i8 as i32 >> 5) & 1 != 0 {
        let mut weight = _mm_set_ss(lowest);
        let mut at_top = 0u32;
        for i in 0..count {
            let layer = item(i);
            let priority = rd::<f32>(layer + 8);
            if !(value(best) < priority || value(best) > priority) {
                weight = load(layer + 0x74);
                at_top = at_top.wrapping_add(1);
            }
        }
        if at_top == 1 && (value(second) < lowest || value(second) > lowest) {
            rest = _mm_sub_ss(one, weight);
            floor = second;
        }
    }
    let (mut used, mut full) = (0u32, 0u32);
    let mut total = _mm_setzero_ps();
    let mut i = 0u32;
    while i < count {
        let layer = item(i);
        i += 1;
        if skipped(layer) { continue; }
        let priority = load(layer + 8);
        if !(value(priority) >= value(floor)) { continue; }
        let mut weight = load(layer + 0xec);
        if value(priority) < value(best) || value(priority) > value(best) { weight = _mm_mul_ss(weight, rest); }
        used = used.wrapping_add(1);
        let mut row = [_mm_setzero_ps(); 16];
        for k in 0..16 { row[k] = _mm_mul_ss(weight, load(layer + 0x50 + 4 * k as u64)); }
        if used != 1 {
            for k in 0..16 {
                let sum = _mm_add_ss(row[k], load(out + 4 * k as u64));
                wr(out + 4 * k as u64, value(sum));
            }
        } else {
            for k in 0..16 { wr(out + 4 * k as u64, value(row[k])); }
        }
        total = _mm_add_ss(total, weight);
        if (r8(layer + 0xd) as i8 as i32 >> 5) & 1 != 0 { full = full.wrapping_add(1); }
    }
    if value(total) > 0.0 {
        if used == full {
            let missing = _mm_sub_ss(_mm_cvtsi64_ss(_mm_setzero_ps(), full as i64), total);
            let flags = r32(img(0x3b5b670));
            if flags & 1 == 0 {
                w32(img(0x3b5b670), flags | 1);
                for k in 0..4u64 { wr(img(0x3b5b630) + 16 * k, rd::<__m128>(img(0x2f81a00) + 16 * k)); }
            }
            let scaled = f.at(-0x108);
            call!(0x1a94e80, scaled, img(0x3b5b630), value(missing));
            call!(0x1a95270, out, scaled);
            total = _mm_add_ss(total, missing);
        }
        // the machine's reciprocal: the estimate and one Newton step
        let spread = _mm_shuffle_ps(total, total, 0);
        let near = _mm_rcp_ps(spread);
        let inverse = _mm_sub_ps(_mm_add_ps(near, near), _mm_mul_ps(_mm_mul_ps(near, near), spread));
        for k in 0..3u64 { wr(out + 16 * k, _mm_mul_ps(rd::<__m128>(out + 16 * k), inverse)); }
        wr(out + 0x30, _mm_mul_ps(inverse, rd::<__m128>(out + 0x30)));
    }
    1
});

/// Brings a model's waiting state up to date: loads the text or the asset its owner names, by override, cache or copy.
/// Says whether there was anything to do and it could be done.
port!(0x1ba0720, model_refresh_asset(model: u64, source: u64, owner: u64) -> u8 {
    let f = Frame::exact(0x38);
    w64(model + 0x10, r64(owner));
    let update = r64(r64(model) + 0xb0);
    callp!(update, model);
    let state = r8(model + 8);
    if state & 6 == 0 && state & 1 == 0 { return 0; }
    // a counted reference held for the length of the call (the count sits at +0x78 of the block)
    let counter = |block: u64| unsafe { &*(block.wrapping_add(0x78) as *const core::sync::atomic::AtomicU32) };
    let mut held = r64(model + 0x88) & 0x1f;
    w64(f.at(0x8), held);
    if (r64(model + 0x88) ^ held) & !0x1f != 0 {
        let now = r64(model + 0x88);
        held = ((held ^ now) & 0x1f) ^ now;
        w64(f.at(0x8), held);
        if held >= 0x20 { counter(held & !0x1f).fetch_add(0x100, core::sync::atomic::Ordering::SeqCst); }
    }
    let shared = (held & !0x1f).wrapping_add(0x198);
    let done: u8 = if call!(u8; 0x1c43860, shared) == 0 && call!(u8; 0x1c43830, shared) == 0 {
        1
    } else {
        let text = source.wrapping_add(8);
        let mut overridden = false;
        if call!(u8; 0x1a8af40, text) != 0 {
            let kind = call!(0x1bcde20, r64(r64(model + 0x10)));
            let catalog = call!(0x1a9c810, kind);
            overridden = call!(0x1caa1d0, catalog, 0u32) != 0;
        }
        if overridden {
            let string = r64(text);
            let header = if string != 0 { string + 0x18 } else { img(0x2f2f7d0) };
            let mut chars = header + 8;
            if (r32(header + 4) >> 1) & 1 != 0 { chars = r64(chars); }
            let length = (r32(header) >> 2) as u64;
            let view = f.at(-0x18);
            w64(view, chars);
            w64(view + 8, length);
            (call!(u8; 0x1a877c0, model + 0xb0, view) != 0) as u8
        } else {
            let index = call!(u32; 0x1bd61c0, r64(model + 0x10), model);
            let inline = r32(owner + 0x18);
            let slot = if index >= inline {
                r64(owner + 0xf0).wrapping_add((index - inline) as u64 * 24)
            } else {
                owner + (index as u64 + (index as u64 + 2) * 2) * 8
            };
            let value = r64(slot);
            if value != 0 {
                call!(0x1ace860, model + 0xb0, value);
            } else {
                let info = r64(r64(model + 0x10));
                let mut name = r64(info + 8);
                if name == 0 {
                    name = r64(info + 0x10);
                    if name == 0 { name = img(0x3b5b470); }
                }
                let cached = call!(0x1b32a60, source, name);
                if cached != 0 {
                    w64(model + 0xe0, r64(cached + 0x10));
                    w64(model + 0xe8, r64(cached + 0x18));
                    w64(model + 0xf0, r64(cached + 0x20));
                    let fresh = r64(cached + 0x28);
                    if fresh != 0 { let add = r64(r64(fresh) + 0x10); callp!(add, fresh); }
                    let old = r64(model + 0xf8);
                    if old != 0 { let release = r64(r64(old) + 0x18); callp!(release, old); }
                    w64(model + 0xf8, r64(cached + 0x28));
                } else {
                    let tint = r32(source + 0x1f8);
                    if tint != 0xffff_ffff { w32(model + 0xa8, tint); }
                    if r64(source + 0x1b0) != 0 { call!((); 0x1b984a0, model + 0xe0, source + 0x1b0); }
                    if r64(source + 0x1d0) != 0 { call!((); 0x1b984a0, model + 0x100, source + 0x1d0); }
                }
            }
            1
        }
    };
    let held = r64(f.at(0x8));
    if held >= 0x20 {
        let block = held & !0x1f;
        if counter(block).fetch_add(0xffff_ff00, core::sync::atomic::Ordering::SeqCst) == 0x100 { call!(0x16046d0, block); }
    }
    done
});

/// Script native RegionContainsPoint: the region's handle and the point's; a bad handle reports the argument and says no.
port!(0x20d0080, script_region_contains_point(region: u32, point: u32) -> u8 {
    let f = Frame::exact(0x148);
    let table = r64(img(0x4020980));
    let entry = table + (region as u16 as u64) * 16;
    let object = if r8(entry + 6) == 0xd { r64(entry + 8) } else { 0 };
    let shape = if object != 0 { object - 0x120 } else { 0 };
    let (name_at, message, about) = (f.at(-0x128), f.at(-0x118), f.at(-0x68));
    let value = f.at(-0xc0);
    let report = |handle: u32, label: u64, length: u64| unsafe {
        for buffer in [message, value, about] { call!(0x280b70, buffer, 0x50u64, 1u32); }
        call!(0x281560, value, handle);
        w64(name_at + 8, 0x13);
        w64(name_at, img(0x29aa988));
        call!(0x282620, message, name_at);
        w64(name_at + 8, length);
        w64(name_at, label);
        call!(0x282620, about, name_at);
        call!(0xa90660, message);
        call!(0xacaf10, message);
    };
    if shape == 0 {
        report(region, img(0x26754cc), 6);
        return 0;
    }
    let other = table + (point as u16 as u64) * 16;
    let found = if r8(other + 6) == 0xc { r64(other + 8) } else { 0 };
    if found == 0 {
        report(point, img(0x26754c4), 5);
        return 0;
    }
    // the point's coordinates, decoded as this build keeps them
    let kind = r32(img(0x3366118));
    let at = f.at(0x18);
    w64(at, 0);
    const DECODERS: [u64; 16] = [0x314c30, 0x314cd0, 0x314d80, 0x314e30, 0x314ed0, 0x314f70, 0x315020, 0x3150c0, 0x315170, 0x315220, 0x3152c0, 0x315360, 0x315410, 0x3154b0, 0x315550, 0x315600];
    if let Some(&decoder) = DECODERS.get(kind as usize) {
        let code = img(decoder);
        callp!(code, at, found + 0x14);
    }
    (call!(u32; 0xac4730, shape, at, 1u8, 0u64) as i32 > 0) as u8
});

/// The CRT's large-angle reduction: |x| times 2/pi out of its table. The quadrant, what is left of it (in quarter turns,
/// not yet scaled), and the bits below that for the paths that keep a tail.
unsafe fn reduce_large(x: f64) -> (u32, f64, f64) {
    let bits = x.to_bits();
    let e = (bits >> 52) as i64 - 0x3ff;
    let table = img(0x2895d90).wrapping_add((0x86 - (e >> 3)) as u64);
    let m = (bits & 0x000f_ffff_ffff_ffff) | (1 << 52);
    let first = rd::<u64>(table) as u128 * m as u128;
    let second = rd::<u64>(table + 8) as u128 * m as u128 + (first >> 64);
    let mut low = first as u64;
    let mut mid = second as u64;
    let mut top = ((second >> 64) as u64).wrapping_add(rd::<u64>(table + 16).wrapping_mul(m));
    let shift = 0x36 - (e & 7) as u32;
    let carry = (top >> (shift - 1)) & 1;
    let whole = top >> shift;
    let mut sign = 0u64;
    if carry != 0 {
        top = !top;
        mid = !mid;
        low = !low;
        sign = 1 << 63;
    }
    let quadrant = (whole.wrapping_add(carry) & 3) as u32;
    let s = (e & 7) as u32 + 10;
    top = (top << s) >> s;
    let mut exponent = s as i64 - 64;
    if top == 0 {
        top = mid;
        mid = low;
        low = 0;
        exponent -= 64;
    }
    let msb = 63u32.wrapping_sub(top.leading_zeros()) as i64;
    exponent += msb;
    let off = msb - 52;
    if off < 0 {
        let n = (-off) as u32;
        let under = mid;
        top <<= n;
        mid <<= n;
        top |= under >> (64 - n);
        mid |= low >> (64 - n);
    } else if off > 0 {
        let n = off as u32;
        let was = top;
        top >>= n;
        mid = (mid >> n) | (was << (64 - n));
    }
    exponent += 0x3ff;
    let high = (top & !(1 << 52)) | sign | ((exponent as u64) << 52);
    let up = 64u32.wrapping_sub(63u32.wrapping_sub(mid.leading_zeros()));
    let tail = (mid.wrapping_shl(up) >> 12) | sign | (((exponent - (up as i64 + 0x34)) as u64) << 52);
    (quadrant, f64::from_bits(high), f64::from_bits(tail))
}

/// What the CRT's float functions answer for infinities (the domain error) and NaNs (quieted).
unsafe fn float_domain(x: f32, name: u64, code: u32) -> f32 {
    let bits = x.to_bits();
    if bits & 0x7f80_0000 != 0x7f80_0000 { return x; }
    if bits & 0x007f_ffff != 0 { return f32::from_bits(bits | 0x40_0000); }
    call!(0x1a5c9fc, name, code, 0xffc0_0000u32, 1u32, 8u64, 0x21u64, bits as u64, 0u64, 1u64);
    f32::from_bits(0xffc0_0000)
}

/// The CRT's cosf, both its paths (with and without fused multiply-add).
port!(0x1a3f4e0, crt_cosf(x: f32) -> f32 {
    let _f = Frame::exact(0x68);
    let k = |rva: u64| unsafe { rd::<f64>(img(rva)) };
    let fused = r32(img(0x3b5a024)) != 0;
    let special = if fused { r32(img(0x288f860)) } else { 0x7f80_0000 };
    if x.to_bits() & special == special { return float_domain(x, img(0x2895d1c), 0x12); }
    let wide = x as f64;
    let size = wide.to_bits() & 0x7fff_ffff_ffff_ffff;
    let abs = f64::from_bits(size);
    if fused {
        // cosine and sine kernels
        let even = |v: f64| {
            let square = v * v;
            let start = k(0x288f750) - square * k(0x288f760);
            let mut p = square.mul_add(k(0x2895d60), k(0x2895d58));
            p = square.mul_add(p, k(0x2895d50));
            p = square.mul_add(p, k(0x2895d48));
            p.mul_add(square * square, start)
        };
        let (quadrant, rest) = if size as i64 <= rd::<i64>(img(0x288f790)) {
            if size as i64 >= rd::<i64>(img(0x288f830)) { return even(wide) as f32; }
            if size as i64 >= rd::<i64>(img(0x288f840)) {
                return (-wide).mul_add(wide * k(0x288f760), k(0x288f750)) as f32;
            }
            return rd::<f32>(img(0x288f858));
        } else if size as i64 >= rd::<i64>(img(0x288f7f0)) {
            let (quadrant, high, low) = reduce_large(abs);
            let split = f64::from_bits(high.to_bits() & rd::<u64>(img(0x2895bc0)));
            let under = high - split;
            let product = high * k(0x2895bb0);
            let mut t = split * k(0x2895bd0) - product;
            t = under.mul_add(k(0x2895bd0), t);
            t = split.mul_add(k(0x2895be0), t);
            t = under.mul_add(k(0x2895be0), t);
            t += high.mul_add(k(0x2895bf0), low * k(0x2895bb0));
            (quadrant as u64, product + t)
        } else {
            let turns = f64::from_bits(abs.to_bits() & rd::<u64>(img(0x288f800)));
            let n = turns.mul_add(k(0x288f770), k(0x288f760)) as i32;
            let quadrant = n as i64 as u64 & rd::<u64>(img(0x288f810));
            let n = n as f64;
            let first = (-n).mul_add(k(0x288f7a0), abs);
            (quadrant, first - n * k(0x288f7b0))
        };
        let value = if quadrant & 1 != 0 {
            let square = rest * rest;
            let mut p = square.mul_add(k(0x2895d88), k(0x2895d80));
            p = square.mul_add(p, k(0x2895d78));
            p = square.mul_add(p, k(0x2895d70));
            p.mul_add(rest * square, rest)
        } else {
            even(rest)
        };
        let flip = (quadrant.wrapping_add(1) >> 1) << 63;
        return f64::from_bits(value.to_bits() ^ flip) as f32;
    }
    let poly = |v: f64, quadrant: u32| {
        let square = v * v;
        if quadrant & 1 != 0 {
            let p = (k(0x2895d88) * square + k(0x2895d80)) * (square * square) + (k(0x2895d78) * square + k(0x2895d70));
            v + p * (v * square)
        } else {
            let fourth = square * square;
            let p = (k(0x2895d60) * square + k(0x2895d58)) * fourth + (k(0x2895d50) * square + k(0x2895d48));
            (k(0x2895d40) * square + k(0x288f750)) + p * fourth
        }
    };
    let sign = |value: f64, quadrant: u32| if quadrant.wrapping_add(1) & 2 != 0 { 0.0 - value } else { value };
    if size as i64 <= 0x3fe9_21fb_5444_2d18 { return sign(poly(wide, 0), 0) as f32; }
    if size >= rd::<u64>(img(0x288f7e0)) {
        let (quadrant, high, _) = reduce_large(abs);
        let rest = high * k(0x2895ba0);
        return sign(poly(rest, quadrant), quadrant) as f32;
    }
    let n = (abs * k(0x288f770) + k(0x288f760)) as i32;
    let quadrant = n as u32;
    let n = n as f64;
    let mut head = abs - k(0x288f7a0) * n;
    let small = k(0x288f7b0) * n;
    let mut rest = head - small;
    let exponent = ((rest.to_bits() << 1) >> 53) as i64;
    if (size >> 52) as i64 - exponent > 15 {
        let third = k(0x288f7c0) * n;
        let fourth = k(0x288f7d0) * n;
        let before = head;
        head -= third;
        rest = head - (fourth - ((before - head) - third));
    }
    let value = if exponent >= 0x3f2 {
        poly(rest, quadrant)
    } else if exponent > 0x3de {
        let square = rest * rest;
        if quadrant & 1 != 0 { rest - k(0x288f780) * rest * square } else { k(0x288f750) - square * k(0x288f760) }
    } else if quadrant & 1 != 0 {
        rest
    } else {
        k(0x288f750)
    };
    sign(value, quadrant) as f32
});

/// The CRT's tanf, both its paths.
port!(0x1a40bf0, crt_tanf(x: f32) -> f32 {
    let _f = Frame::exact(0x38);
    let k = |rva: u64| unsafe { rd::<f64>(img(rva)) };
    let fused = r32(img(0x3b5a024)) != 0;
    let special = r32(img(0x2890260));
    if x.to_bits() & special == special { return float_domain(x, img(0x2895d2c), 0x20); }
    let wide = x as f64;
    let size = wide.to_bits() & 0x7fff_ffff_ffff_ffff;
    let abs = f64::from_bits(size);
    // the rational kernel
    let kernel = |v: f64| {
        let square = v * v;
        let (top, bottom) = if fused {
            (square.mul_add(k(0x28901d8), k(0x28901d0)), square.mul_add(square.mul_add(k(0x28901f0), k(0x28901e8)), k(0x28901e0)))
        } else {
            (k(0x28901d8) * square + k(0x28901d0), (k(0x28901f0) * square + k(0x28901e8)) * square + k(0x28901e0))
        };
        if fused { (square * v).mul_add(top / bottom, v) } else { v + square * v * (top / bottom) }
    };
    if size as i64 <= rd::<i64>(img(0x2890248)) {
        if size as i64 >= rd::<i64>(img(0x2890218)) { return kernel(wide) as f32; }
        if size as i64 >= rd::<i64>(img(0x2890210)) {
            let cube = (wide * wide) * wide;
            return if fused { cube.mul_add(k(0x2890208), wide) as f32 } else { (cube * k(0x2890208) + wide) as f32 };
        }
        return x;
    }
    let (rest, odd) = if size as i64 >= rd::<i64>(img(if fused { 0x2890200 } else { 0x28901f8 })) {
        let (quadrant, high, _) = reduce_large(abs);
        (high * k(0x2890238), quadrant)
    } else {
        let turns = f64::from_bits(abs.to_bits() & rd::<u64>(img(0x2890180)));
        let n = if fused { turns.mul_add(k(0x2890190), k(0x2890220)) as i32 } else { (k(0x2890190) * turns + k(0x2890220)) as i32 };
        let kept = if fused { n as i64 as u64 & rd::<u64>(img(0x28901a0)) } else { n as u32 as u64 & rd::<u64>(img(0x28901a0)) };
        let n = n as f64;
        let rest = if fused {
            (-n).mul_add(k(0x2890228), abs) - n * k(0x2890230)
        } else {
            (abs - n * k(0x2890228)) - n * k(0x2890230)
        };
        (rest, kept as u32)
    };
    let odd = if fused { odd & r32(img(0x28901b0)) } else { odd & 1 };
    let mut value = kernel(rest);
    if odd == 1 { value = k(0x2890240) / value; }
    f64::from_bits(value.to_bits() ^ (wide.to_bits() & rd::<u64>(img(0x28901c0)))) as f32
});

/// The CRT's log10, both its paths.
port!(0x1a51580, crt_log10(x: f64) -> f64 {
    let _f = Frame::exact(0x58);
    let k = |rva: u64| unsafe { rd::<f64>(img(rva)) };
    let word = |rva: u64| unsafe { rd::<u64>(img(rva)) };
    let fused = r32(img(0x3b5a024)) != 0;
    let bits = x.to_bits();
    let mut n = ((bits >> 52).wrapping_sub(word(0x2892050)) as u32 as i32) as f64;
    let failed = |result: u64, code: u64| unsafe { call!(f64; 0x1a5d810, x, f64::from_bits(result), r32(img(code))) };
    if f64::from_bits(bits & word(0x2892020)) == k(0x2892020) {
        if bits == word(0x2892020) { return x; }
        if bits == word(0x2892010) { return failed(word(0x2892030), 0x2892254); }
        let quiet = bits | word(0x2892040);
        if fused { failed(quiet, 0x2892258); }
        return f64::from_bits(quiet);
    }
    if !(x > 0.0) {
        return if x == 0.0 { failed(word(0x2892010), 0x2892250) } else { failed(word(0x2892030), 0x2892254) };
    }
    let mut mantissa = bits & word(0x2892070);
    let near = (x - k(0x2892100)).to_bits();
    // the number the table index and the near-one path are taken from
    let mut whole = bits;
    let mut value = x;
    if n == k(0x2892190) {
        // a denormal: normalised first
        let lifted = f64::from_bits(mantissa | word(0x2892100)) - k(0x2892100);
        let exponent = ((lifted.to_bits() >> 52) as u32).wrapping_sub(r32(img(0x28921a0)));
        mantissa = lifted.to_bits() & word(0x2892070);
        whole = mantissa;
        if fused { value = f64::from_bits(mantissa); }
        n = exponent as i32 as f64;
    }
    let near = f64::from_bits(near & word(0x28921f0));
    let index_bits = (whole & word(0x2892080)).wrapping_add((whole & word(0x2892090)) << 1);
    if !(near < k(0x28921b0)) {
        let index = index_bits >> 44;
        let half = word(0x2892110);
        let r = (f64::from_bits(index_bits | half) - f64::from_bits(mantissa | half)) * rd::<f64>(img(0x2893060) + index * 8);
        let base = rd::<f64>(img(0x2896f00) + index * 8);
        let fine = rd::<f64>(img(0x2897710) + index * 8);
        return if fused {
            let square = r * r;
            let high = r.mul_add(r.mul_add(k(0x2892180), k(0x2892170)), k(0x2892160));
            let low = r.mul_add(k(0x2892150), k(0x2892110));
            let sum = high.mul_add(square * square, low.mul_add(square, r)) * k(0x28920a0);
            let rest = n.mul_add(k(0x28920e0), -sum);
            n.mul_add(k(0x28920d0), base) + (fine + rest)
        } else {
            let square = r * r;
            let high = (k(0x2892180) * r + k(0x2892170)) * r + k(0x2892160);
            let sum = (((k(0x2892150) * r + k(0x2892140)) * square + r) + high * (square * square)) * k(0x28920a0);
            let rest = k(0x28920e0) * n - sum;
            (base + k(0x28920d0) * n) + (fine + rest)
        };
    }
    let v = value - k(0x2892100);
    let u = v / (k(0x28920f0) + v);
    let shift = v * u;
    let u = u + u;
    let square = u * u;
    let (mut first, mut second) = if fused {
        (square.mul_add(k(0x2892210), k(0x2892200)), square.mul_add(k(0x2892230), k(0x2892220)))
    } else {
        (k(0x2892210) * square + k(0x2892200), k(0x2892230) * square + k(0x2892220))
    };
    let cube = square * u;
    first *= cube;
    second *= (cube * cube) * u;
    let tail = first + second - shift;
    let head = f64::from_bits(v.to_bits() & word(0x2892240));
    let tail = tail + (v - head);
    head * k(0x28920c0) + tail * k(0x28920c0) + tail * k(0x28920b0) + head * k(0x28920b0)
});


/// Sweeps a box along a segment through a triangle mesh's quantised tree and reports the nearest triangle hit: the
/// point, normal and fraction back in the world, the triangle and how much of the tree was visited.
port!(0x170e720, mesh_box_cast(mesh: u64, out: u64, sweep: u64, frame: u64) -> u64 {
    use core::arch::x86_64::*;
    let f = Frame::exact(0x678);
    let root = r64(mesh + 0x70);
    if root == 0 { return 0; }
    let load = |a: u64| unsafe { _mm_loadu_ps(a as *const f32) };
    let store = |a: u64, v: __m128| unsafe { _mm_storeu_ps(a as *mut f32, v) };
    let yzx = |v: __m128| unsafe { _mm_shuffle_ps(v, v, 0xc9) };
    let zxy = |v: __m128| unsafe { _mm_shuffle_ps(v, v, 0xd2) };
    let wwww = |v: __m128| unsafe { _mm_shuffle_ps(v, v, 0xff) };
    let (add, sub, mul) = (|a, b| unsafe { _mm_add_ps(a, b) }, |a, b| unsafe { _mm_sub_ps(a, b) }, |a, b| unsafe { _mm_mul_ps(a, b) });
    // the segment's ends in the mesh's own space
    let q = load(frame);
    let (q_yzx, q_zxy, q_w) = (yzx(q), zxy(q), wwww(q));
    let local = |v: __m128| {
        let a = add(sub(mul(yzx(v), q_zxy), mul(zxy(v), q_yzx)), mul(q_w, v));
        let t = sub(mul(yzx(a), q_zxy), mul(zxy(a), q_yzx));
        add(add(t, t), v)
    };
    let origin = sub(load(sweep), load(frame + 0x10));
    let reach = load(sweep + 0x20);
    let from = sub(mul(local(origin), load(mesh + 0x60)), load(mesh + 0x20));
    let to = sub(mul(local(sub(load(sweep + 0x10), load(frame + 0x10))), load(mesh + 0x60)), load(mesh + 0x20));
    let (query, hit, ray) = (f.at(-0x638), f.at(-0x598), f.at(-0x548));
    store(ray, from);
    store(ray + 0x40, load(sweep + 0x40));
    store(ray + 0x30, load(sweep + 0x30));
    store(ray + 0x10, to);
    store(ray + 0x20, reach);
    let along = sub(to, from);
    let end = add(mul(load(sweep + 0x30), along), from);
    let mut low = _mm_min_ps(from, end);
    let mut high = _mm_max_ps(from, end);
    let step = load(mesh + 0x40);
    let half = load(img(0x3abb3a0));
    let axes = [_mm_shuffle_ps(along, along, 0), _mm_shuffle_ps(along, along, 0x55), _mm_shuffle_ps(along, along, 0xaa), _mm_setzero_ps()];
    let zero = _mm_setzero_ps();
    let mut stack = [0u64; 160];
    stack[0] = root;
    let mut count = 1usize;
    let (mut inner, mut leaves, mut found) = (0u32, 0u32, 0u8);
    while count > 0 {
        count -= 1;
        let node = stack[count];
        let raw = _mm_loadu_si128(node as *const __m128i);
        let signs = _mm_cmpgt_epi16(_mm_setzero_si128(), raw);
        let least = _mm_cvtepi32_ps(_mm_unpacklo_epi16(raw, signs));
        let most = _mm_cvtepi32_ps(_mm_unpacklo_epi16(_mm_srli_si128(raw, 6), _mm_srli_si128(signs, 6)));
        let least = sub(mul(least, step), reach);
        let most = add(mul(most, step), reach);
        if _mm_movemask_ps(_mm_or_ps(sub(high, least), sub(most, low))) & 7 != 0 { continue; }
        // the separating axes of the segment against the grown box
        let middle = mul(add(most, least), half);
        let extent = mul(sub(most, least), half);
        let size = _mm_max_ps(sub(zero, along), along);
        let m = sub(from, middle);
        let cross = sub(mul(yzx(m), zxy(along)), mul(zxy(m), yzx(along)));
        let bound = add(mul(yzx(size), zxy(extent)), mul(zxy(size), yzx(extent)));
        let off = sub(_mm_max_ps(sub(zero, cross), cross), bound);
        if _mm_movemask_ps(_mm_cmplt_ps(zero, off)) & 7 != 0 { continue; }
        let flags = r32(node + 0xc);
        if flags & 0x3c == 0 {
            let child = node.wrapping_add((flags as u64 >> 6) << 4);
            let ahead = _mm_movemask_ps(_mm_cmplt_ps(zero, axes[(flags & 3) as usize])) == 0xf;
            let (first, second) = if ahead { (node + 0x10, child) } else { (child, node + 0x10) };
            inner = inner.wrapping_add(1);
            stack[count] = second;
            stack[count + 1] = first;
            count += 2;
            continue;
        }
        leaves = leaves.wrapping_add(1);
        let base = flags >> 6;
        let mut triangle = r64(mesh + 0x80).wrapping_add(base as u64 * 0x1c);
        for i in 0..(flags >> 2) & 0xf {
            let points = r64(mesh + 0x78);
            let corner = |at: u64| unsafe { load(points.wrapping_add((i32r(at) as i64 as u64).wrapping_mul(16))) };
            w64(query, img(0x27b1ec8));
            w32(query + 8, 2);
            w32(query + 0xc, 0x3c23_d70a);
            store(query + 0x10, corner(triangle));
            store(query + 0x20, corner(triangle + 4));
            store(query + 0x30, corner(triangle + 8));
            // the record under the hit, cleared as the original clears it (the caster reads it)
            for k in 0..6u64 { w64(f.at(-0x5f8 + 8 * k as i64), 0); }
            for k in 0..3u64 { w64(f.at(-0x5c8 + 8 * k as i64), u64::MAX); }
            w16(f.at(-0x5b0), 0);
            w8(f.at(-0x5ae), 0);
            w32(f.at(-0x5ac), 0xffff_ffff);
            w32(f.at(-0x5a8), 0);
            w32(hit + 0x30, 0xffff_ffff);
            w32(hit + 0x34, 0);
            w16(hit + 0x38, 0xffff);
            w64(hit + 0x3c, 0);
            if call!(u8; 0x16f0130, query, hit, ray) != 0 {
                found = 1;
                let scale = load(mesh + 0x50);
                let near = _mm_rcp_ps(scale);
                let inverse = sub(add(near, near), mul(mul(near, near), scale));
                let mut normal = mul(inverse, load(hit + 0x10));
                let square = mul(normal, normal);
                let length = add(add(_mm_shuffle_ps(square, square, 0x55), _mm_shuffle_ps(square, square, 0)), _mm_shuffle_ps(square, square, 0xaa));
                if _mm_movemask_ps(_mm_cmplt_ps(load(img(0x3abb480)), length)) == 0xf {
                    let root = _mm_rsqrt_ps(length);
                    let step = sub(half, mul(mul(root, root), mul(half, length)));
                    normal = mul(normal, add(mul(step, root), root));
                }
                let point = mul(add(load(hit), load(mesh + 0x20)), scale);
                let r = load(frame);
                let (r_zxy, r_yzx) = (zxy(r), yzx(r));
                let a = add(sub(mul(zxy(point), r_yzx), mul(yzx(point), r_zxy)), mul(wwww(r), point));
                let t = sub(mul(zxy(a), r_yzx), mul(yzx(a), r_zxy));
                store(out, add(add(add(t, t), point), load(frame + 0x10)));
                let r = load(frame);
                let (r_yzx, r_zxy) = (yzx(r), zxy(r));
                let a = add(sub(mul(zxy(normal), r_yzx), mul(yzx(normal), r_zxy)), mul(wwww(r), normal));
                w32(out + 0x30, i.wrapping_add(base));
                let t = sub(mul(zxy(a), r_yzx), mul(yzx(a), r_zxy));
                let fraction = load(hit + 0x20);
                store(out + 0x20, fraction);
                store(out + 0x10, add(add(t, t), normal));
                w16(out + 0x34, r16(triangle + 0x18));
                w16(out + 0x36, r16(triangle + 0x1a));
                w16(out + 0x38, 0xffff);
                store(ray + 0x30, fraction);
                let end = add(mul(fraction, along), from);
                low = _mm_min_ps(from, end);
                high = _mm_max_ps(from, end);
            }
            triangle = triangle.wrapping_add(0x1c);
        }
    }
    w32(out + 0x3c, inner);
    w32(out + 0x40, leaves);
    found as u64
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
