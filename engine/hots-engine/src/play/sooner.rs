//! Functions whose translation is right but does a great deal of work to find out that nothing is to be done. Here that is seen
//! at once; whenever there is something to do, the translation itself runs. What the memory holds afterwards is the same: the
//! same calls of the engine's allocator, the same contents of the list. One function here has work to do, and that is most of what
//! the opening of a replay waits for: the unpacking of the archives' files. PLAY_PROVE=1 runs the translation every time and stops
//! where it did something else; PLAY_AS_WRITTEN=1 leaves these out. The last six have work to do as well: the sounds' ADPCM, a tenth of a
//! fight's time together with the mixer, and the plain values a rewind point is written with, some hundred thousand of them.
use super::*;

const SOONER: [(u32, unsafe fn(&[u64]) -> u64); 11] =
    [(0x1611e10, constants), (0x2546fe0, checksum), (0x18dad90, settled_entry), (0x18e6e80, all_settled_entry), (0x18fd0a0, unpacked),
     (0x19ac500, one_voice), (0x19ac8a0, two_voices), (0x2d5820, written::<7, 1>), (0x2d5920, written::<8, 2>), (0x2d5a30, written::<9, 4>), (0x2d5b40, written::<10, 8>)];
/// The translations.
static mut WRITTEN: [Option<&'static Port>; SOONER.len()] = [None; SOONER.len()];
static mut PROVE: bool = false;
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = SOONER.iter().position(|s| s.0 == p.rva)?;
    if std::env::var_os("PLAY_AS_WRITTEN").is_some() { return None }
    PROVE = std::env::var_os("PLAY_PROVE").is_some();
    WRITTEN[k] = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: SOONER[k].1 })))
}

/// The engine's own string: length << 2 in the first word, bit 1 of the second says that its text lies elsewhere.
#[inline(always)] unsafe fn text(at: u64) -> &'static [u8] {
    let place = if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 };
    std::slice::from_raw_parts(place as *const u8, (r32(at) >> 2) as usize)
}

/// `1611e10(table, all, text)` puts the values of the catalog's constants into a text. It lists the whole table and looks for
/// every name in the text, some hundreds for each of the million texts of the catalogs, most of which hold no name at all.
static mut LISTED: Vec<u64> = Vec::new();
/// The table as it was when it was last gone through: itself, its heads, buckets and number of names. Every name of the game's catalogs begins
/// with '$'; while that holds, a text without this sign has none, and the way through the table is only made again when the table has changed.
/// PLAY_PROVE=1 goes through it every time all the same.
static mut SETTLED: (u64, u64, u64, usize) = (0, 0, 0, 0);
/// The table was put in its place by somebody else (memo.rs).
pub unsafe fn forgets() { SETTLED = (0, 0, 0, 0) }
unsafe fn constants(args: &[u64]) -> u64 {
    let written = WRITTEN[0].unwrap();
    let (table, whole) = (args[0], text(args[2]));
    let number = r32(table + 0x20) as usize;
    if number <= 0x20 { return (written.run)(args) } // the list would lie in the small pool
    let listed = &mut *std::ptr::addr_of_mut!(LISTED);
    let (link, buckets, heads) = (r64(img(0x2f33c00)), r32(table + 8) as u64, r64(table + 0x18));
    let settled = SETTLED == (table, heads, buckets, number) && !whole.contains(&b'$');
    if !settled { SETTLED = (0, 0, 0, 0) } // the way through the table may end early and leave the list half new
    let mut has = [false; 256];
    if !settled || PROVE { for c in whole { has[*c as usize] = true } }
    let (mut n, mut signs) = (if settled && !PROVE { number } else { 0 }, true);
    for k in 0..if settled && !PROVE { 0 } else { buckets } {
        let first = r64(heads + 8 * k);
        let mut node = if first == 0 { 0 } else { r64(first) & !1 };
        while node != 0 {
            let of = node.wrapping_sub(link);
            let name = text(of);
            signs &= name.first() == Some(&b'$');
            if name.is_empty() || name.len() <= whole.len() && has[name[0] as usize] && whole.windows(name.len()).any(|w| w == name) { return (written.run)(args) }
            // what stood there the time before, mostly the same table: only to have the next names at hand
            if let Some(next) = listed.get(n + 6) { std::arch::x86_64::_mm_prefetch(*next as *const i8, std::arch::x86_64::_MM_HINT_T0) }
            if n < listed.len() { listed[n] = of } else { listed.push(of) }
            n += 1;
            node = if r8(node) & 1 == 0 { r64(node) } else { 0 };
        }
    }
    if n != number { return (written.run)(args) }
    if PROVE && settled && !signs { stop("1611e10: a name without $ came into the table unseen") }
    SETTLED = if signs { (table, heads, buckets, number) } else { (0, 0, 0, 0) };
    if PROVE {
        let before = (r64(args[2]), whole.to_vec());
        let result = (written.run)(args);
        if (r64(args[2]), text(args[2])) != (before.0, &before.1[..]) { stop(&format!("1611e10 changed {:?}", String::from_utf8_lossy(&before.1))) }
        return result;
    }
    let f = Frame::exact(0x388);
    let list = f.at(-0x388 + 0x30);
    w32(list, 0); w32(list + 8, 0); w32(list + 0xc, 0x20); w64(list + 0x10, 0);
    crate::call!(0x16119f0, list, number as u32);
    let place = r64(list + 0x10);
    std::ptr::copy_nonoverlapping(listed.as_ptr(), place as *mut u64, number);
    crate::call!(u64; 0x280220, place, 0u32)
}

/// `2546fe0(out, data, size)`, MD5 of a block. The client checks every page of the archives' tables each time it looks into it, some
/// twenty times each: a block already met (two independent sums of 64 bits over all of it) has the checksum it had.
static mut MET: Option<system::Map<(u64, u64, u64), [u64; 2]>> = None;
/// While a step of the start is being watched (memo.rs): the blocks met in it. A block worked out leaves other words on the stack than one met before.
pub static mut NEW: Option<Vec<[u64; 5]>> = None;
pub unsafe fn met(blocks: &[[u64; 5]]) { (*std::ptr::addr_of_mut!(MET)).get_or_insert_with(Default::default).extend(blocks.iter().map(|b| ((b[0], b[1], b[2]), [b[3], b[4]]))) }
pub unsafe fn known() -> usize { (*std::ptr::addr_of!(MET)).as_ref().map_or(0, |m| m.len()) }
unsafe fn sums(at: u64, size: u64) -> (u64, u64) {
    #[inline(always)] fn mix(a: u64, b: u64) -> u64 { let m = a as u128 * b as u128; m as u64 ^ (m >> 64) as u64 }
    let (mut one, mut two) = (0x243F_6A88_85A3_08D3u64, 0x1319_8A2E_0370_7344u64);
    let mut k = 0;
    while k + 16 <= size {
        let (a, b) = (r64(at + k), r64(at + k + 8));
        one = mix(one ^ a, 0xA409_3822_299F_31D1 ^ b);
        two = mix(two.rotate_left(29) ^ b, 0x082E_FA98_EC4E_6C89 ^ a).wrapping_add(a);
        k += 16;
    }
    while k < size { one = mix(one ^ r8(at + k) as u64, 0x4528_21E6_38D0_1377); two = mix(two ^ r8(at + k) as u64, 0xBE54_66CF_34E9_0C6D); k += 1 }
    (one, two)
}
unsafe fn checksum(args: &[u64]) -> u64 {
    let (written, out, size) = (WRITTEN[1].unwrap(), args[0], args[2]);
    if size < 0x400 { return (written.run)(args) }
    let (one, two) = sums(args[1], size);
    let met = (*std::ptr::addr_of_mut!(MET)).get_or_insert_with(Default::default);
    if let Some(sum) = met.get(&(one, two, size)) {
        if PROVE {
            let result = (written.run)(args);
            if [r64(out), r64(out + 8)] != *sum { stop("2546fe0: another checksum") }
            return result;
        }
        w64(out, sum[0]); w64(out + 8, sum[1]);
        return sum[1] >> 32;
    }
    let result = (written.run)(args);
    met.insert((one, two, size), [r64(out), r64(out + 8)]);
    if let Some(new) = &mut *std::ptr::addr_of_mut!(NEW) { new.push([one, two, size, r64(out), r64(out + 8)]) }
    result
}

/// `18dad90(decoder)` and `18e6e80(list)`: has everything begun in an archive's file been read to its end? Asked at every piece read,
/// of every part of the file: 170 million calls of each other, which only read.
unsafe fn settled(decoder: u64) -> bool {
    let within = r64(decoder + 0x48);
    if within == 0 { return true }
    match r32(decoder + 0x40) { 1 => all_settled(within), 3 => r64(within + 0x28) != 0, _ => true }
}
unsafe fn all_settled(list: u64) -> bool {
    for k in 0..r64(list + 8) { let part = r64(r64(list) + 0x20 * k + 0x18); if part != 0 && !settled(part) { return false } }
    true
}
unsafe fn settled_entry(args: &[u64]) -> u64 { proved(2, args, settled(args[0])) }
unsafe fn all_settled_entry(args: &[u64]) -> u64 { proved(3, args, all_settled(args[0])) }
unsafe fn proved(k: usize, args: &[u64], answer: bool) -> u64 {
    if PROVE && ((WRITTEN[k].unwrap().run)(args) as u8 != 0) != answer { stop(&format!("{:x}: another answer than {answer}", SOONER[k].0)) }
    answer as u64
}

/// `18fd0a0(stream, start)`, zlib's `inflate_fast`, with its variables in registers instead of the engine's stack. It takes in the
/// same bytes at the same places, so it stops at the same bit of the input as the translation does.
unsafe fn unpack(stream: u64, start: u32) -> u64 {
    const TYPE: u32 = 0xb;
    const BAD: u32 = 0x1d;
    let state = r64(stream + 0x28);
    let (mut from, mut to) = (r64(stream) as *const u8, r64(stream + 0x10) as *mut u8);
    let (given, room) = (r32(stream + 8), r32(stream + 0x18));
    // the engine's additions are of 32 bits here: it is called with no less than 6 bytes given and 258 of room
    let (last, end) = (from.wrapping_add(given.wrapping_sub(5) as usize), to.wrapping_add(room.wrapping_sub(0x101) as usize));
    let begin = to.wrapping_sub(start.wrapping_sub(room) as usize);
    let (size, have, next) = (r32(state + 0x2c), r32(state + 0x30), r32(state + 0x34));
    let window = r64(state + 0x38) as *const u8;
    let (lengths, distances) = (r64(state + 0x58) as *const u32, r64(state + 0x60) as *const u32);
    let (of_lengths, of_distances) = ((1u32 << (r32(state + 0x68) & 31)) - 1, (1u32 << (r32(state + 0x6c) & 31)) - 1);
    let (mut hold, mut bits) = (r32(state + 0x40), r32(state + 0x44));
    macro_rules! two { () => { if bits < 15 { hold = hold.wrapping_add(((from as *const u16).read_unaligned() as u32) << bits); from = from.add(2); bits += 16 } } }
    macro_rules! one { () => {{ hold = hold.wrapping_add((*from as u32) << (bits & 31)); from = from.add(1); bits += 8 }} }
    macro_rules! drop { ($n:expr) => {{ let n = $n; hold >>= n & 31; bits = bits.wrapping_sub(n) }} }
    macro_rules! code { ($table:expr, $k:expr) => {{ let code = *$table.add($k as usize); drop!(code >> 8 & 0xff); code }} }
    macro_rules! fails { ($text:expr) => {{ w64(stream + 0x20, img($text)); w32(state, BAD); break }} }
    'codes: loop {
        two!();
        let mut code = code!(lengths, hold & of_lengths);
        while code & 0xff != 0 && code & 0x10 == 0 {
            if code & 0x40 != 0 {
                if code & 0x20 != 0 { w32(state, TYPE); break 'codes }
                fails!(0x2820310)
            }
            code = code!(lengths, (hold & ((1 << (code & 31)) - 1)) + (code >> 16));
        }
        if code & 0xff == 0 {
            *to = (code >> 16) as u8;
            to = to.add(1);
        } else if code & 0x10 != 0 {
            let (mut length, more) = (code >> 16, code & 15);
            if more != 0 {
                if bits < more { one!() }
                length += hold & ((1 << more) - 1);
                drop!(more);
            }
            two!();
            let mut code = code!(distances, hold & of_distances);
            while code & 0x10 == 0 {
                if code & 0x40 != 0 { break }
                code = code!(distances, (hold & ((1 << (code & 31)) - 1)) + (code >> 16));
            }
            if code & 0x10 == 0 { fails!(0x2820330) }
            let more = code & 15;
            if bits < more { one!(); if bits < more { one!() } }
            let back = (code >> 16) + (hold & ((1 << more) - 1));
            drop!(more);
            let there = (to as u64).wrapping_sub(begin as u64) as u32;
            if back > there {
                // the beginning lies in the window, which may go around its end
                let mut left = back - there;
                if left > have && r32(state + 0x1bd8) != 0 { fails!(0x2858800) }
                let mut copy = |place: *const u8, count: u32| {
                    let count = count.min(length);
                    std::ptr::copy(place, to, count as usize);
                    to = to.add(count as usize);
                    length -= count;
                };
                if next == 0 {
                    copy(window.add((size - left) as usize), left);
                } else if next < left {
                    left -= next;
                    copy(window.add((size - left) as usize), left);
                    copy(window, next);
                } else {
                    copy(window.add((next - left) as usize), left);
                }
            }
            let place = to.sub(back as usize) as *const u8;
            if back >= length {
                std::ptr::copy_nonoverlapping(place, to, length as usize);
            } else {
                for k in 0..length as usize { *to.add(k) = *place.add(k) }
            }
            to = to.add(length as usize);
        }
        if from >= last || to >= end { break }
    }
    let whole = bits >> 3;
    from = from.sub(whole as usize);
    bits -= whole << 3;
    let left = (last as u64).wrapping_sub(from as u64) as u32;
    w64(stream, from as u64);
    w64(stream + 0x10, to as u64);
    w32(stream + 8, left.wrapping_add(5));
    w32(stream + 0x18, ((end as u64).wrapping_sub(to as u64) as u32).wrapping_add(0x101));
    w32(state + 0x40, hold & ((1 << bits) - 1));
    w32(state + 0x44, bits);
    left.wrapping_add(5) as u64
}
unsafe fn unpacked(args: &[u64]) -> u64 {
    let (stream, start) = (args[0], args[1] as u32);
    if !PROVE { return unpack(stream, start) }
    let state = r64(stream + 0x28);
    let wide = [stream, stream + 0x10, stream + 0x20];
    let narrow = [stream + 8, stream + 0x18, state, state + 0x40, state + 0x44];
    let seen = || (wide.map(|at| r64(at)), narrow.map(|at| r32(at)));
    let before = seen();
    let answer = (WRITTEN[4].unwrap().run)(args);
    let after = seen();
    let out = std::slice::from_raw_parts(before.0[1] as *const u8, (after.0[1] - before.0[1]) as usize);
    let written = out.to_vec();
    for (at, value) in wide.iter().zip(before.0) { w64(*at, value) }
    for (at, value) in narrow.iter().zip(before.1) { w32(*at, value) }
    std::ptr::write_bytes(before.0[1] as *mut u8, 0xA5, written.len());
    if unpack(stream, start) != answer || seen() != after || out != written { stop("18fd0a0: unpacked something else") }
    answer
}

/// Both decoders of FMOD's IMA ADPCM go by the engine's own two tables: how far the place among the steps moves (0x2865330, by the nibble) and the
/// steps themselves (0x2865370, 89 words). What a nibble does at a place is worked out once for all of them: the difference and the next place.
static mut NIBBLES: [[(i32, u32); 16]; 89] = [[(0, 0); 16]; 89];
unsafe fn nibbles() -> &'static [[(i32, u32); 16]; 89] {
    if NIBBLES[0][7].0 == 0 {
        for place in 0..89u64 {
            let step = r16(img(0x2865370) + 2 * place) as i16 as i32;
            for n in 0..16u64 {
                let mut by = step >> 3;
                if n & 1 != 0 { by += step >> 2 }
                if n & 2 != 0 { by += step >> 1 }
                if n & 4 != 0 { by += step }
                if n & 8 != 0 { by = -by }
                NIBBLES[place as usize][n as usize] = (by, (r32(img(0x2865330) + 4 * n) as i32 + place as i32).clamp(0, 88) as u32);
            }
        }
    }
    &*std::ptr::addr_of!(NIBBLES)
}
#[inline(always)] fn voiced(table: &[[(i32, u32); 16]; 89], value: &mut i32, place: &mut u32, nibble: u32) -> u16 {
    let (by, next) = table[(*place).min(88) as usize][nibble as usize & 15];
    (*value, *place) = ((*value + by).clamp(-0x8000, 0x7fff), next);
    *value as u16
}
/// The answer for a place outside the table.
const NOT_A_PLACE: u64 = 19;
/// `19ac500(from, to, blocks, bytes of a block, samples of a block, words between two samples)`
unsafe fn one_voice(args: &[u64]) -> u64 { voices(5, args, args[5] as i32 as i64 * 2, decoded_one) }
/// `19ac8a0(from, to, blocks, bytes of a block, samples of a block)`: left and right, eight samples of each in turn
unsafe fn two_voices(args: &[u64]) -> u64 { voices(6, args, 4, decoded_two) }
unsafe fn voices(k: usize, args: &[u64], apart: i64, decoded: unsafe fn(&[u64]) -> u64) -> u64 {
    if !PROVE { return decoded(args) }
    let wide = if k == 6 { 2 } else { 1 };
    let words: Vec<u64> = (0..args[2] as u32 as i64 * args[4] as u32 as i64).flat_map(|n| (0..wide).map(move |w| (args[1] as i64 + n * apart + 2 * w) as u64)).collect();
    let answer = (WRITTEN[k].unwrap().run)(args);
    let then: Vec<u16> = words.iter().map(|at| r16(*at) as u16).collect();
    for at in &words { w16(*at, 0xA5A5) }
    if decoded(args) != answer || answer == 0 && words.iter().zip(&then).any(|(at, was)| r16(*at) as u16 != *was) { stop(&format!("{:x}: another sound", SOONER[k].0)) }
    answer
}
unsafe fn decoded_one(args: &[u64]) -> u64 {
    let (mut from, mut to, step, samples, apart) = (args[0], args[1], args[3] as u32 as u64, (args[4] as u32).wrapping_sub(1), (args[5] as i32 as i64 * 2) as u64);
    let table = nibbles();
    for _ in 0..args[2] as u32 {
        let head = r32(from);
        let (mut value, mut place) = (head as u16 as i16 as i32, head >> 16 & 0xff);
        if place >= 89 { return NOT_A_PLACE }
        w16(to, head as u16);
        to = to.wrapping_add(apart);
        for n in 0..samples as u64 {
            let two = *((from + 4 + n / 2) as *const u8) as u32;
            w16(to, voiced(table, &mut value, &mut place, if n & 1 == 0 { two } else { two >> 4 }));
            to = to.wrapping_add(apart);
        }
        from += step;
    }
    0
}
unsafe fn decoded_two(args: &[u64]) -> u64 {
    let (mut from, mut to, step, samples) = (args[0], args[1], args[3] as u32 as u64, (args[4] as u32).wrapping_sub(1));
    let table = nibbles();
    for _ in 0..args[2] as u32 {
        let heads = [r32(from), r32(from + 4)];
        let [mut left, mut right] = heads.map(|h| (h as u16 as i16 as i32, h >> 16 & 0xff));
        if left.1 >= 89 || right.1 >= 89 { return NOT_A_PLACE }
        w16(to, heads[0] as u16);
        w16(to + 2, heads[1] as u16);
        to += 4;
        let (mut at, mut more) = (from + 8, samples);
        while more != 0 {
            let (mut l, mut r) = (r32(at), r32(at + 4));
            at += 8;
            let now = more.min(8);
            for _ in 0..now {
                w16(to, voiced(table, &mut left.0, &mut left.1, l));
                w16(to + 2, voiced(table, &mut right.0, &mut right.1, r));
                to += 4;
                l >>= 4;
                r >>= 4;
            }
            more -= now;
        }
        from += step;
    }
    0
}

/// `2d5820`, `2d5920`, `2d5a30`, `2d5b40`: `(stream, values, number)` writes values of 1, 2, 4 and 8 bytes. A stream in memory says how much is left of
/// the page (+0x20, 0x1f23240) and opens the next one (+0x30, 0xe08350); values that lie on the page that is open go there in one piece, as
/// they do in the translation when it goes round once. All others go its way.
unsafe fn written<const K: usize, const BYTES: u32>(args: &[u64]) -> u64 {
    let (stream, from, number) = (args[0], args[1], args[2] as u32);
    let (at, start, end, size) = (r32(stream + 0x2c), r32(stream + 0x10), r32(stream + 0x14), r32(stream + 0x18));
    let bytes = number as u64 * BYTES as u64;
    let methods = r64(stream);
    if from == 0 || number == 0 || size == 0 || r64(methods + 0x20) != img(0x1f23240) || r64(methods + 0x30) != img(0xe08350)
        || at < start || at as u64 + bytes > end as u64 || bytes > (size - at % size) as u64 { return (WRITTEN[K].unwrap().run)(args) }
    let (to, bytes, then) = (r64(stream + 8) + (at - start) as u64, bytes as u32, at + bytes as u32);
    let places = [0x1c, 0x20, 0x2c, 0x30].map(|n| stream + n);
    let before = places.map(|p| r32(p));
    let after = [before[0].min(at), before[1].max(then), then, before[3].max(then)];
    if PROVE {
        (WRITTEN[K].unwrap().run)(args);
        if places.map(|p| r32(p)) != after || std::slice::from_raw_parts(to as *const u8, bytes as usize) != std::slice::from_raw_parts(from as *const u8, bytes as usize) { stop(&format!("{:x}: written otherwise", SOONER[K].0)) }
        return 0;
    }
    for (p, v) in places.iter().zip(after) { w32(*p, v) }
    match BYTES { // most are single values
        1 if number == 1 => w8(to, r8(from) as u8),
        2 if number == 1 => w16(to, r16(from) as u16),
        4 if number == 1 => w32(to, r32(from)),
        8 if number == 1 => w64(to, r64(from)),
        _ => std::ptr::copy(from as *const u8, to as *mut u8, bytes as usize),
    }
    0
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
