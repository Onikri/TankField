//! The mover object's step `0xc68570` (Base98785, the mover vtable `+0x50`, called by `0xb80b60` at `0xb80c8a`),
//! call by call from the machine code.
//!
//! `this` is the mover object (`+0x10` its unit). It runs only while the unit's `+0xa3` is 9 or 10 with the
//! records `+0x60` and `+0x68`. On its first step (`+0xe8 == 0`) it sets state 10, reads three values of `+0xd8`
//! (`0xb45710` kinds 5, 6, 4 into `+0x370`, `+0x478`, `+0x2e8`), pushes the time `+0xc8` into the two time rings
//! `+0xd8` and `+0x218`, keys the point `+0x24` and the 16 bytes `+0x30` into their tracks, draws two random
//! values per record of `+0x60` (`0xc8c2e0` stream 10 into `+0x304[i]`, `+0x318[i]`), and hands a record of the
//! start to `0x1c402a0`. Then, while the accumulated time `+0xb4` covers a step `+0xcc` (`2^24 / (+0xc0 << 5)`), it
//! advances `+0xc8` by a step and runs the step calls (`0xc67e50` ends the walk with `0xc659e0`).
//!
//! Every outside call goes through [`MoverTickHost::call`] with the engine's arguments (`this` first where the
//! engine passes it in `rcx`).

/// `0xc68570`'s random stream (`r8d = 0xa` at `0xc688c9`, `0xc688f3`, `0xc68914`).
pub const STREAM: u64 = 0xa;
/// `[0x34f0590]`, else the address `0x34f05a0`: the ground of `0x7e46b0` (`0xc68df0`).
pub const GROUND_AT: u32 = 0x34f0590;
pub const GROUND: u32 = 0x34f05a0;
/// The 16 bytes at `0x26f13a0` copied into the step record before `0x1c3ff50` (all overwritten after).
pub const STEP_RECORD_INIT: u32 = 0x26f13a0;
/// A record of `+0x60` (`0x13c` bytes each, the count at `+4`).
pub const RECORD_SIZE: u64 = 0x13c;

pub trait MoverTickHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, v: u8);
    fn write_u32(&mut self, at: u64, v: u32);
    fn write_u64(&mut self, at: u64, v: u64);
    /// The address of the image's `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A zeroed stack buffer of `bytes`.
    fn local(&mut self, bytes: u32) -> u64;
    /// `target(args…)` returning to `ret`; `rax`.
    fn call(&mut self, ret: u32, target: u32, args: &[u64]) -> u64;
}

fn copy<H: MoverTickHost>(h: &mut H, dst: u64, src: u64, bytes: u64) {
    for i in (0..bytes).step_by(4) {
        let v = h.read_u32(src + i);
        h.write_u32(dst + i, v);
    }
}

fn now<H: MoverTickHost>(h: &mut H, this: u64) -> u32 {
    h.read_u32(this + 0xc8)
}

/// A time ring `{+0 last, +4 before, +8 slot, +0xc oldest, +0x10 count, +0x14 times[2]}`: `time` into the next
/// slot (`0xc68687..0xc686b7`, `0xc68762..0xc687b2`, `0xc68be3..0xc68c0f`).
fn ring_push<H: MoverTickHost>(h: &mut H, ring: u64, time: u32) {
    let slot = h.read_u32(ring + 8).wrapping_sub(1) & 1;
    let count = h.read_u32(ring + 0x10).wrapping_add(1);
    h.write_u32(ring + 0x10, count);
    let last = h.read_u32(ring);
    h.write_u32(ring + 4, last);
    h.write_u32(ring, time);
    h.write_u32(ring + 8, slot);
    if count > 2 {
        let oldest = h.read_u32(ring + 0xc).wrapping_sub(1) & 1;
        h.write_u32(ring + 0xc, oldest);
    }
    h.write_u32(ring + 0x14 + slot as u64 * 4, time);
}

/// A track `{+0 key, +0xc state, +0x10 slot, +0x14 time, +0x18 from, +0x1c until}` (`key`: `+0` time, `+8` slot,
/// `+0x10` on): whether the key is on and its time inside `[from, until)` (`until <= 0`: open) with a state.
fn track_open<H: MoverTickHost>(h: &mut H, track: u64, time: i32) -> bool {
    let key = h.read_u64(track);
    if h.read_u32(key + 0x10) == 0 || time < h.read_u32(track + 0x18) as i32 {
        return false;
    }
    let until = h.read_u32(track + 0x1c) as i32;
    if until > 0 && time >= until {
        return false;
    }
    h.read_u32(track + 0xc) != 0
}

/// A track keyed by the time of its key: the value (`bytes` from `src`) into the key's slot at
/// `track + 0x20 + slot * stride` (`stride` 12: points; 16: at `track + (slot + 2) * 16`), the slot and time
/// recorded, state 2 (`0xc686d2..0xc6871a`, `0xc6871e..0xc6875e`, `0xc68e91..0xc68ef8`, `0xc68eff..0xc68f5c`).
fn track_key<H: MoverTickHost>(h: &mut H, track: u64, src: u64, stride: u64) {
    let key = h.read_u64(track);
    let time = h.read_u32(key) as i32;
    if !track_open(h, track, time) {
        return;
    }
    let slot = h.read_u32(key + 8) as u64;
    let at = if stride == 12 { track + slot * 12 + 0x20 } else { track + (slot + 2) * 16 };
    copy(h, at, src, stride);
    let key = h.read_u64(track);
    let slot = h.read_u32(key + 8);
    h.write_u32(track + 0x10, slot);
    let time = h.read_u32(key);
    h.write_u32(track + 0x14, time);
    h.write_u32(track + 0xc, 2);
}

/// `[p + 0x78] -= 0x100`, `0x16046d0(p)` at 0 for a handle `>= 0x20` (`p = handle & ~0x1f`).
fn release<H: MoverTickHost>(h: &mut H, ret: u32, handle: u64) {
    if handle < 0x20 {
        return;
    }
    let p = handle & !0x1f;
    let left = h.read_u32(p + 0x78).wrapping_sub(0x100);
    h.write_u32(p + 0x78, left);
    if left == 0 {
        h.call(ret, 0x16046d0, &[p]);
    }
}

/// A point record `{pos[3], rot[4]}` with the rotation `(0, 0, 0, 0x1000)`.
fn pose<H: MoverTickHost>(h: &mut H) -> u64 {
    let p = h.local(0x1c);
    h.write_u32(p + 0x18, 0x1000);
    p
}

/// `0xc68570(this)`.
pub fn mover_tick<H: MoverTickHost>(h: &mut H, this: u64) {
    let unit = h.read_u64(this + 0x10);
    let state = h.read_u8(unit + 0xa3);
    if !matches!(state, 9 | 0xa) || h.read_u64(this + 0x60) == 0 || h.read_u64(this + 0x68) == 0 {
        return;
    }
    h.call(0xc685cd, 0xc66430, &[this]);
    let at = h.call(0xc685d9, 0x1a9a3c0, &[this + 0x634]);
    let sink = h.call(0xc685e3, 0x1c3aeb0, &[at, 0]);
    if sink != 0 {
        h.call(0xc685ff, 0x1c40220, &[sink, this + 0x9c]);
    }
    if h.read_u32(this + 0xe8) == 0 && !first_step(h, this, unit, sink) {
        return;
    }
    walk(h, this, sink);
}

/// `0xc68625..0xc68b14`: the first step; false when the record has no `+0x68` (the step ends at `0xc6908b`).
fn first_step<H: MoverTickHost>(h: &mut H, this: u64, unit: u64, sink: u64) -> bool {
    h.write_u8(unit + 0xa3, 0xa);
    let records = h.read_u64(this + 0x60);
    let record = records + h.read_u32(this + 0x2ec) as u64 * RECORD_SIZE;
    let hist = this + 0xd8;
    let v = h.call(0xc68651, 0xb45710, &[hist, 5]) as u32;
    h.write_u32(this + 0x370, v);
    let v = h.call(0xc68664, 0xb45710, &[hist, 6]) as u32;
    h.write_u32(this + 0x478, v);
    let v = h.call(0xc68677, 0xb45710, &[hist, 4]) as u32;
    h.write_u32(this + 0x2e8, v);
    h.write_u32(this + 0x374, 1);
    let t = now(h, this);
    ring_push(h, hist, t);
    h.call(0xc686c3, 0xc6c030, &[hist + 0x20]);
    h.call(0xc686d2, 0xc6c0c0, &[hist + 0x100]);
    track_key(h, hist + 0x20, this + 0x24, 12);
    track_key(h, hist + 0x100, this + 0x30, 16);
    let t = now(h, this);
    ring_push(h, this + 0x218, t);
    h.call(0xc687c1, 0xc6c030, &[this + 0x238]);
    h.call(0xc687d0, 0xc6c0c0, &[this + 0x2a8]);
    track_key(h, this + 0x238, this + 0x24, 12);
    track_key(h, this + 0x2a8, this + 0x30, 16);
    // two random values per record (stream 10): the ranges +0x118/+0x120 when one of them is set and 0xb3f920
    // accepts the record's +8, else +0x4c/+0x54
    let base = h.read_u64(this + 0x60);
    let count = h.read_u32(base + 4);
    for i in 0..count as u64 {
        let base = h.read_u64(this + 0x60);
        let rec = base + i * RECORD_SIZE;
        let mut set = false;
        for at in [0x118, 0x11c, 0x120, 0x124] {
            set |= h.read_u32(rec + at) != 0;
        }
        let own = set && {
            let id = h.read_u32(rec + 8) as u64;
            h.call(0xc688be, 0xb3f920, &[id]) as u8 != 0
        };
        let (first, second, ret) = if own { (0x118, 0x120, 0xc688db) } else { (0x4c, 0x54, 0xc68905) };
        let out = h.local(8);
        let v = h.call(ret, 0xc8c2e0, &[rec + first, out, STREAM]);
        let v = h.read_u32(v);
        h.write_u32(this + 0x304 + i * 4, v);
        let out = h.local(8);
        let v = h.call(0xc6891f, 0xc8c2e0, &[rec + second, out, STREAM]);
        let v = h.read_u32(v);
        h.write_u32(this + 0x318 + i * 4, v);
    }
    // close: the record kind 4 and the way +0x9c − +0x24 shorter than the smaller of the first two draws
    let mut close = false;
    if h.read_u32(record + 8) == 4 {
        let d = |h: &mut H, a: u64, b: u64| (h.read_u32(this + a) as i32).wrapping_sub(h.read_u32(this + b) as i32) as i64;
        let dz = d(h, 0xa4, 0x2c);
        let dy = d(h, 0xa0, 0x28);
        let dx = d(h, 0x9c, 0x24);
        let a = h.read_u32(this + 0x304) as i32;
        let mut lim = h.read_u32(this + 0x318) as i32;
        if a < lim {
            lim = a;
        }
        let sum = (((dx * dx) >> 12) as i32).wrapping_add(((dy * dy) >> 12) as i32).wrapping_add(((dz * dz) >> 12) as i32);
        close = sum < ((lim as i64 * lim as i64) >> 12) as i32;
    }
    // the start record (0x39 bytes): time, +0x24..+0x3c, +0x3c, +0x32c, +0x20, the duration, the handle, close
    let start = h.local(0x40);
    let t = now(h, this);
    h.write_u32(start, t);
    copy(h, start + 0x14, this + 0x34, 8);
    copy(h, start + 4, this + 0x24, 16);
    let v = h.read_u32(this + 0x3c);
    h.write_u32(start + 0x1c, v);
    let v = h.read_u32(this + 0x20);
    h.write_u32(start + 0x24, v);
    let v = h.read_u32(this + 0x32c);
    h.write_u32(start + 0x20, v);
    h.write_u64(start + 0x30, 0x10);
    let mut duration = h.read_u32(this + 0x398);
    if duration as i32 <= 0 {
        let base = h.read_u64(this + 0x60);
        duration = h.read_u32(base + 0x20);
    }
    h.write_u32(start + 0x28, duration);
    let handle = h.read_u64(this + 0x18);
    let low = handle & 0x1f;
    let mut held = low;
    if handle ^ low != 0 {
        // 0xc68a26 (the old value `low` is below 0x20: no release) and 0xc68a68 (the record's 0x10: no release)
        let field = h.read_u64(this + 0x18);
        held = ((field ^ low) & 0x1f) ^ field;
        if held >= 0x20 {
            let p = held & !0x1f;
            let refs = h.read_u32(p + 0x78).wrapping_add(0x100);
            h.write_u32(p + 0x78, refs);
        }
    }
    h.write_u64(start + 0x30, held);
    h.write_u8(start + 0x38, close as u8);
    if sink != 0 {
        h.call(0xc68a9f, 0x1c402a0, &[sink, start]);
    }
    h.call(0xc68aa7, 0xc67920, &[this]);
    if sink != 0 && (h.read_u32(this + 8) >> 6) & 1 != 0 {
        h.call(0xc68ac5, 0x1c40220, &[sink, this + 0x9c]);
    }
    let go_on = h.read_u32(record + 0x68) != 0;
    let held = h.read_u64(start + 0x30);
    release(h, if go_on { 0xc68b19 } else { 0xc68af6 }, held);
    go_on
}

/// `0xc68b19..0xc69084`: the time walk.
fn walk<H: MoverTickHost>(h: &mut H, this: u64, sink: u64) {
    let rate = h.read_u32(this + 0xc0) << 5;
    h.write_u32(this + 0xd0, rate);
    let step = if rate == 0 { 0x7fff_ffff } else { 0x100_0000i32.wrapping_div(rate as i32) };
    h.write_u32(this + 0xcc, step as u32);
    let hist = this + 0xd8;
    let at = pose(h);
    let out = h.local(0xc);
    let t = now(h, this);
    let p = h.call(0xc68b71, 0xc66ef0, &[hist, out, t as u64, 0]);
    copy(h, at, p, 12);
    let flags = h.read_u32(this + 8) | 0x200;
    h.write_u32(this + 8, flags);
    let due = |h: &mut H| (h.read_u32(this + 0xb4) as i32) >= (h.read_u32(this + 0xcc) as i32);
    if due(h) {
        loop {
            let step = h.read_u32(this + 0xcc);
            let t = now(h, this).wrapping_add(step);
            h.write_u32(this + 0xc8, t);
            let left = h.read_u32(this + 0xb4).wrapping_sub(h.read_u32(this + 0xcc));
            h.write_u32(this + 0xb4, left);
            if (left as i32) < (h.read_u32(this + 0xcc) as i32) {
                let t = now(h, this).wrapping_add(left);
                h.write_u32(this + 0xc8, t);
                let s = h.read_u32(this + 0xcc).wrapping_add(left);
                h.write_u32(this + 0xcc, s);
                h.write_u32(this + 0xb4, 0);
            }
            if h.call(0xc68bdb, 0xc67e50, &[this]) as u8 != 0 {
                finish(h, this);
                return;
            }
            tick(h, this, at, sink);
            let flags = h.read_u32(this + 8) & !0x200;
            h.write_u32(this + 8, flags);
            if !due(h) {
                break;
            }
        }
    }
    if h.call(0xc69072, 0xc67e50, &[this]) as u8 != 0 {
        finish(h, this);
    }
}

/// `0xc69076`: `0xc659e0(this, time)`, `+0xb4 = 0`.
fn finish<H: MoverTickHost>(h: &mut H, this: u64) {
    let t = now(h, this);
    h.call(0xc69084, 0xc659e0, &[this, t as u64]);
    h.write_u32(this + 0xb4, 0);
}

/// `0xc68be3..0xc6904c`: one step of the walk.
fn tick<H: MoverTickHost>(h: &mut H, this: u64, at: u64, sink: u64) {
    let hist = this + 0xd8;
    let t = now(h, this);
    ring_push(h, hist, t);
    for k in 0..4u64 {
        let track = hist + 0x20 + k * 0x38;
        if track_open(h, track, t as i32) {
            h.write_u32(track + 0xc, 1);
        }
    }
    h.write_u32(hist + 0x10c, 1);
    h.call(0xc68cdf, 0xc6ece0, &[this]);
    h.call(0xc68ced, 0xc6c150, &[hist, 0, at]);
    h.call(0xc68cf5, 0xc71be0, &[this]);
    h.call(0xc68cfd, 0xc71360, &[this]);
    h.call(0xc68d05, 0xc6da60, &[this]);
    let ring = this + 0x218;
    let flag_at = h.read_u64(this + 0x68);
    if h.read_u8(flag_at) != 0 {
        h.call(0xc68d21, 0xc6dd30, &[this]);
        h.call(0xc68d29, 0xc71900, &[this]);
        h.call(0xc68d31, 0xc71be0, &[this]);
        h.call(0xc68d39, 0xc6e8f0, &[this]);
        let before = time_before(h, this, ring);
        let a = h.local(0xc);
        h.call(0xc68da2, 0xc66d90, &[ring, a, before as u64, 0]);
        let b = h.local(0xc);
        let t = now(h, this);
        h.call(0xc68db8, 0xc66d90, &[ring, b, t as u64, 0]);
        let q = h.local(0xc);
        copy(h, q, b, 12);
        h.call(0xc68dd8, 0x9794a0, &[a, q]);
        let records = h.read_u64(this + 0x60);
        let rec = records + h.read_u32(this + 0x2ec) as u64 * RECORD_SIZE;
        if h.read_u32(rec + 0x38) == 0 {
            let ground_at = h.global(GROUND_AT);
            let mut ground = h.read_u64(ground_at);
            if ground == 0 {
                ground = h.global(GROUND);
            }
            let out = h.local(8);
            let z = h.call(0xc68e0f, 0x7e46b0, &[ground, out, q]);
            let floor = h.read_u32(this + 0x330).wrapping_add(h.read_u32(z)) as i32;
            if (h.read_u32(q + 8) as i32) < floor {
                h.write_u32(q + 8, floor as u32);
            }
        }
        let slot = h.read_u32(this + 0x248) as u64;
        copy(h, this + slot * 12 + 0x258, q, 12);
    } else {
        let r = pose(h);
        let t = now(h, this);
        h.call(0xc68e83, 0xc66820, &[hist, t as u64, r]);
        let t = now(h, this);
        h.call(0xc68e91, 0xc65150, &[ring, t as u64]);
        track_key(h, this + 0x238, r, 12);
        track_key(h, this + 0x2a8, r + 0xc, 16);
    }
    h.call(0xc68f6b, 0xc6d370, &[this]);
    if (h.read_u32(this + 0xb4) as i32) >= (h.read_u32(this + 0xcc) as i32) {
        let t = now(h, this);
        h.call(0xc68f8b, 0xc66820, &[hist, t as u64, at]);
    }
    let r = pose(h);
    let t = now(h, this);
    h.call(0xc68fbe, 0xc66640, &[ring, t as u64, r]);
    if sink != 0 {
        // the step record (0x20 bytes): +0x300, +0x2ec, the value of the slot +0x2ec & 1 (+0x3f8, 0x108 apart),
        // +0x34c, +0x350, +0x360, +0x334, +0x338
        let step = h.local(0x20);
        let v = h.read_u32(this + 0x300);
        h.write_u32(step, v);
        let slot = h.read_u32(this + 0x2ec);
        h.write_u32(step + 4, slot);
        let init = h.global(STEP_RECORD_INIT);
        copy(h, step + 8, init, 16);
        h.write_u64(step + 0x18, 0);
        let value = h.read_u32(this + (slot & 1) as u64 * 0x108 + 0x3f8);
        for (to, from) in [(0xc, 0x34c), (0x10, 0x350), (0x14, 0x360), (0x18, 0x334)] {
            let v = h.read_u32(this + from);
            h.write_u32(step + to, v);
        }
        h.write_u32(step + 8, value);
        let v = h.read_u32(this + 0x338);
        h.write_u32(step + 0x1c, v);
        let t = now(h, this);
        h.call(0xc69051, 0x1c3ff50, &[sink, t as u64, r, step]);
    }
}

/// `0xc68d39..0xc68d8e`: the ring's time before now (the previous entry, or the newest one older than now).
fn time_before<H: MoverTickHost>(h: &mut H, this: u64, ring: u64) -> u32 {
    let t = now(h, this);
    let last = h.read_u32(ring);
    if t == last {
        return h.read_u32(ring + 4);
    }
    let mut slot = h.read_u32(ring + 8);
    if (t as i32) < (last as i32) {
        let mut n = h.read_u32(ring + 0x10);
        if n > 2 {
            n = 2;
        }
        let mut found = false;
        let mut i = 0;
        while i < n {
            if (t as i32) >= (h.read_u32(ring + slot as u64 * 4 + 0x14) as i32) {
                found = true;
                break;
            }
            i += 1;
            slot = slot.wrapping_sub(1) & 1;
        }
        if !found {
            slot = 0xffff_ffff;
        }
    }
    let v = h.read_u32(ring.wrapping_add((slot as u64).wrapping_mul(4)).wrapping_add(0x14));
    if v != t {
        return v;
    }
    let prev = slot.wrapping_sub(1) & 1;
    h.read_u32(ring + prev as u64 * 4 + 0x14)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const THIS: u64 = 0x10_0000;
    const UNIT: u64 = 0x11_0000;
    const RECORDS: u64 = 0x12_0000;
    const FLAG: u64 = 0x13_0000;
    const SINK: u64 = 0x14_0000;

    struct Ticks {
        r: Recorder,
        mem: HashMap<u64, u8>,
        locals: u64,
    }

    impl Ticks {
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
            let mut h = Ticks { r: Recorder::new(run), mem: HashMap::new(), locals: 0x1000_0000 };
            h.put(THIS + 0x10, 8, UNIT);
            h.put(UNIT + 0xa3, 1, 9);
            h.put(THIS + 0x60, 8, RECORDS);
            h.put(THIS + 0x68, 8, FLAG);
            // the first step when 0xb45710 shows; one record per second draw (0xc6891f)
            h.put(THIS + 0xe8, 4, !h.has(0xc68651) as u64);
            let records = h.r.traced.iter().filter(|c| c.0 == 0xc6891f).count() as u64;
            h.put(RECORDS + 4, 4, records);
            // the record's +0x68: the walk follows the first step
            h.put(RECORDS + 0x68, 4, h.has(0xc68b71) as u64);
            // +0x8 bit 6: 0x1c40220 again after 0xc67920
            h.put(THIS + 8, 4, if h.has(0xc68ac5) { 0x40 } else { 0 });
            // the flag byte: the branch 0xc6dd30
            h.put(FLAG, 1, h.has(0xc68d21) as u64);
            // steps: 2^24 / (0x800 << 5) = 0x100 each, as many as 0xc67e50 at 0xc68bdb shows
            let steps = h.r.traced.iter().filter(|c| c.0 == 0xc68bdb).count() as u64;
            h.put(THIS + 0xc0, 4, 0x800);
            h.put(THIS + 0xb4, 4, steps * 0x100);
            h
        }
    }

    impl MoverTickHost for Ticks {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.get(at, 1) as u8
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
                // the sink when 0x1c40220 follows
                0x1c3aeb0 => self.next().is_some_and(|c| c.0 == 0xc685ff) as u64 * SINK,
                // 0xc67e50: done when 0xc659e0 follows
                0xc67e50 => self.next().is_some_and(|c| c.0 == 0xc69084) as u64,
                // the result's address: the out argument
                0xc8c2e0 | 0x7e46b0 => args[1],
                0xc66ef0 => args[1],
                _ => 0,
            }
        }
    }

    pub(crate) fn check_mover_tick(run: &Run) {
        let mut h = Ticks::new(run);
        mover_tick(&mut h, THIS);
        h.r.check();
    }

    #[test]
    fn mover_ticks_in_the_trace_format() {
        for line in [
            "call 1 0 c68570 b80c8a c685cd:c66430 c685d9:1a9a3c0 c685e3:1c3aeb0 c685ff:1c40220 c68651:b45710 \
             c68664:b45710 c68677:b45710 c686c3:c6c030 c686d2:c6c0c0 c687c1:c6c030 c687d0:c6c0c0 c68905:c8c2e0 \
             c6891f:c8c2e0 c68905:c8c2e0 c6891f:c8c2e0 c68a9f:1c402a0 c68aa7:c67920\n",
            "call 1 0 c68570 b80c8a c685cd:c66430 c685d9:1a9a3c0 c685e3:1c3aeb0 c685ff:1c40220 c68b71:c66ef0 \
             c68bdb:c67e50 c68cdf:c6ece0 c68ced:c6c150 c68cf5:c71be0 c68cfd:c71360 c68d05:c6da60 c68e83:c66820 \
             c68e91:c65150 c68f6b:c6d370 c68f8b:c66820 c68fbe:c66640 c69051:1c3ff50 c68bdb:c67e50 c69084:c659e0\n",
        ] {
            check_mover_tick(&parse(line, None)[0]);
        }
    }

    #[test]
    fn ring_keeps_the_last_two_times() {
        let mut h = Ticks::new(&parse("call 1 0 c68570 b80c8a\n", None)[0]);
        let ring = 0x50_0000;
        for t in [10, 20, 30] {
            ring_push(&mut h, ring, t);
        }
        // slot 0 → 1 → 0 → 1: the last time 30 in slot 1, 20 in slot 0; 3 pushes moved the oldest once
        assert_eq!((h.read_u32(ring), h.read_u32(ring + 4), h.read_u32(ring + 8)), (30, 20, 1));
        assert_eq!((h.read_u32(ring + 0x14), h.read_u32(ring + 0x18), h.read_u32(ring + 0xc)), (20, 30, 1));
        h.put(THIS + 0xc8, 4, 25);
        assert_eq!(time_before(&mut h, THIS, ring), 20);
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
