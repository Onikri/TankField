//! The Galaxy native `UnitCreate`'s implementation `0x205dfd0` (Base98785), call by call. The model of what it does
//! is in [`crate::galaxy_natives`] (`UnitCreateParams`, `UnitGroup`, `GroupRegistry`); this is the function itself,
//! with every engine call it makes behind [`UnitCreateNativeHost`].
//!
//! `0x205dfd0(count, unit type, flags, player, point, angle, &creator)`: a unit group (the free list `[0x3676568]`,
//! else `0x136f010(0x40)` + `0xae3190`; `0x1ff7280`, its virtual `+0x50`) made the script's last created group
//! (`0x9fafd0() + 0x2c = 0`, `0x9fd640(+0x38, id)`); the creation parameters on the stack (`rsp + 0x40`, `0x9b2e40`
//! for their `+0x38`); a player above 15, a unit type without a name (`0x1ff6c20`) or a record (`0x5e2530` +
//! `0x201a3e0`), a point handle that is no point (handle table `[0x4020980]`, type 12) or a point outside
//! (`0x980ca0`) end in an error message. Else the placement (`0xa41d80`, its flags `+0x34` cleared of bit 0 and, with
//! flag 4, bit 4) and up to `count` units (`0xa44200` unless flag 2, `0x996c50`), each added to the group (`+0x18`
//! count / `+0x20` room / `+0x28` ids, `0x64ed80` to grow; the slot bit `+0x10`, the slot's byte `0x3676570`; the
//! group listed once in `[0x2f72330]`) and made the last created unit. The group's id is returned.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0x205dfd0..0x205e9ef`, the point table at image
//! `0x205e9f0` resolved by index `[0x3366118]`); the names from the texts of its messages (`0x29b5538`
//! `sUnitCreate`, `0x29b5548` `inUnitType`, `0x29b5554` `inPos`, `0x29b555c` `LOC`, `0x266ca28`
//! `ErrorUnitTypeInvalid`, `0x266c8a8` `ErrorInvalidPosition`, `0x26b42ec` `TYPE`).

/// The free list of unit groups, the units' group bytes, the group list (count, room, step, items).
pub const GROUP_FREE: u32 = 0x3676568;
pub const UNIT_GROUP_BYTES: u32 = 0x3676570;
pub const GROUP_LIST_COUNT: u32 = 0x2f72320;
pub const GROUP_LIST_ROOM: u32 = 0x2f72328;
pub const GROUP_LIST_STEP: u32 = 0x2f7232c;
pub const GROUP_LIST: u32 = 0x2f72330;
/// The pool `0x24bce0` takes blocks from.
pub const POOL: u32 = 0x3014380;
/// The handle table (16 bytes a handle: type `+6`, object `+8`); points are type 12.
pub const HANDLES: u32 = 0x4020980;
pub const POINT_HANDLE: u8 = 0xc;
/// The point read by `[0x3366118]` (`0..=15`): (function, return address), table at image `0x205e9f0`.
pub const POINT_INDEX: u32 = 0x3366118;
pub const POINT_READS: [(u32, u32); 16] = [
    (0x314c30, 0x205e3a7),
    (0x314cd0, 0x205e3b6),
    (0x314d80, 0x205e3c5),
    (0x314e30, 0x205e3d4),
    (0x314ed0, 0x205e3e3),
    (0x314f70, 0x205e3f2),
    (0x315020, 0x205e3fe),
    (0x3150c0, 0x205e40a),
    (0x315170, 0x205e416),
    (0x315220, 0x205e422),
    (0x3152c0, 0x205e42e),
    (0x315360, 0x205e43a),
    (0x315410, 0x205e446),
    (0x3154b0, 0x205e452),
    (0x315550, 0x205e45e),
    (0x315600, 0x205e46a),
];
/// The texts of the messages: (address, length).
pub const NATIVE_NAME: (u32, u64) = (0x29b5538, 0xb);
pub const UNIT_TYPE_NAME: (u32, u64) = (0x29b5548, 0xa);
pub const POINT_NAME: (u32, u64) = (0x29b5554, 5);
pub const LOC: (u32, u64) = (0x29b555c, 3);
pub const TYPE_INVALID: (u32, u64) = (0x266ca28, 0x14);
pub const POSITION_INVALID: (u32, u64) = (0x266c8a8, 0x14);
pub const TYPE_KEY: (u32, u64) = (0x26b42ec, 4);
/// The empty name.
pub const NO_NAME: u32 = 0x2f2f7d0;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait UnitCreateNativeHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// A virtual call `[[object] + offset](object, args..)`.
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64;
    /// The group: `0x136f010(bytes)`, `0xae3190(p)`, `0x1ff7280(group)`, `0x64ed80(&count, n)`.
    fn f136f010(&mut self, ret: u32, bytes: u64) -> u64;
    fn fae3190(&mut self, ret: u32, p: u64) -> u64;
    fn f1ff7280(&mut self, ret: u32, group: u64);
    fn f64ed80(&mut self, ret: u32, at: u64, n: u32);
    /// The script: `0x9fafd0()`, `0x9fd640(at, id)`.
    fn f9fafd0(&mut self, ret: u32) -> u64;
    fn f9fd640(&mut self, ret: u32, at: u64, id: u32);
    /// The parameters: `0x9b2e40(at, 1)`, `0x9b2ea0(at)`, `0x16046d0(object)` (the release at 0).
    fn f9b2e40(&mut self, ret: u32, at: u64, k: u8);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// The unit type: `0x1ff6c20(name, &ref)`, `0x5e2530(out, &ref)`, `0x201a3e0(&handle, at, &player, 0)`.
    fn f1ff6c20(&mut self, ret: u32, name: u32, ref_at: u64) -> u64;
    fn f5e2530(&mut self, ret: u32, out: u64, ref_at: u64) -> u64;
    fn f201a3e0(&mut self, ret: u32, out: u64, at: u64, player_at: u64, k: u64);
    /// The point: one of [`POINT_READS`] `(out, point)`, `0x980ca0(&point)`.
    fn point_read(&mut self, ret: u32, function: u32, out: u64, point: u64);
    fn f980ca0(&mut self, ret: u32, point_at: u64) -> bool;
    /// The units: `0xa41d80(&placement, &params, 0)`, `0xa44200(out, &point, &placement)` (the address of the
    /// result), `0x996c50(&params)` (the unit or 0).
    fn fa41d80(&mut self, ret: u32, out: u64, params: u64, k: u64);
    fn fa44200(&mut self, ret: u32, out: u64, point_at: u64, placement: u64) -> u64;
    fn f996c50(&mut self, ret: u32, params: u64) -> u64;
    /// The group list's growth: `0x24bce0(pool, old, old bytes, bytes)`, `0x280320(p, bytes, 1)`.
    fn f24bce0(&mut self, ret: u32, pool: u64, old: u64, old_bytes: u32, bytes: u32) -> u64;
    fn f280320(&mut self, ret: u32, p: u64, bytes: u64, k: u32) -> u64;
    /// The messages: texts `0x280b70(text, room, k)`, `0x281560(text, n)`, `0x2814b0(text, n)`, `0x282620(text,
    /// &view)`, `0x286070(text, &point)`, `0x7c19e0(&view, text)`, `0x283600(text, &key, &value, 1, -1)`,
    /// `0x280b20(at, room, &view, 0)`, `0xa903a0(at)`, `0xa90660(texts)`, `0xa90850(texts)`, `0xacaf10(texts)`,
    /// `0xacafb0(texts)`, `0x280220(p, 0)`.
    fn f280b70(&mut self, ret: u32, text: u64, room: u32, k: u32);
    fn f281560(&mut self, ret: u32, text: u64, n: u32);
    fn f2814b0(&mut self, ret: u32, text: u64, n: u32);
    fn f282620(&mut self, ret: u32, text: u64, view: u64);
    fn f286070(&mut self, ret: u32, text: u64, point_at: u64);
    fn f7c19e0(&mut self, ret: u32, view: u64, text: u64);
    fn f283600(&mut self, ret: u32, text: u64, key: u64, value: u64, n: u32, k: u32);
    fn f280b20(&mut self, ret: u32, at: u64, room: u32, view: u64, k: u64);
    fn fa903a0(&mut self, ret: u32, at: u64);
    fn fa90660(&mut self, ret: u32, texts: u64);
    fn fa90850(&mut self, ret: u32, texts: u64);
    fn facaf10(&mut self, ret: u32, texts: u64);
    fn facafb0(&mut self, ret: u32, texts: u64);
    fn f280220(&mut self, ret: u32, p: u64, k: u64);
}

/// A text's view `(pointer, length)`: flags `+4` bit 1 = the characters elsewhere (`[+8]`), length `[+0] >> 2`.
fn view<H: UnitCreateNativeHost>(h: &mut H, text: u64) -> (u64, u64) {
    let ptr = if (h.read_u32(text + 4) >> 1) & 1 != 0 { h.read_u64(text + 8) } else { text + 8 };
    (ptr, (h.read_u32(text) >> 2) as u64)
}

fn put_view<H: UnitCreateNativeHost>(h: &mut H, at: u64, (ptr, len): (u64, u64)) {
    h.write_u64(at, ptr);
    h.write_u64(at + 8, len);
}

fn put_global_view<H: UnitCreateNativeHost>(h: &mut H, at: u64, (rva, len): (u32, u64)) {
    let p = h.global(rva);
    put_view(h, at, (p, len));
}

/// The text's own characters freed (flags bits 0 and 1).
fn free_text<H: UnitCreateNativeHost>(h: &mut H, text: u64, ret: u32) {
    let flags = h.read_u32(text + 4);
    if flags & 2 != 0 && flags & 1 != 0 {
        let p = h.read_u64(text + 8);
        h.f280220(ret, p, 0);
    }
}

/// A message's view (at `at`, 0x10 bytes after a zeroed word) built and posted (`0x280b20` + `0xa903a0`), its copy
/// freed when it has its own characters (`+0xc & 3 == 3`).
fn post<H: UnitCreateNativeHost>(h: &mut H, at: u64, view_at: u64, rets: [u32; 3]) {
    h.write_u32(at, 0);
    h.f280b20(rets[0], at + 8, 0x100, view_at, 0);
    h.fa903a0(rets[1], at);
    if h.read_u32(at + 0xc) & 3 == 3 {
        let p = h.read_u64(at + 0x10);
        h.f280220(rets[2], p, 0);
    }
}

/// `0x205dfd0`: see the module. `count`, `unit_type` (a name id), `flags`, `player` from the registers; `point` (a
/// handle), `angle` and `creator_at` from the stack. The group's id.
#[allow(clippy::too_many_arguments)]
pub fn unit_create<H: UnitCreateNativeHost>(
    h: &mut H,
    count: u32,
    unit_type: u32,
    flags: u32,
    player: u32,
    point: u32,
    angle: u32,
    creator_at: u64,
) -> u32 {
    let rsp = h.local(0xb28);
    let rbp = rsp + 0x100;
    h.write_u32(rbp + 0xa10, point);
    h.write_u32(rbp + 0xa18, angle);
    h.write_u64(rbp + 0xa20, creator_at);
    // the group
    let free = h.global(GROUP_FREE);
    let mut group = h.read_u64(free);
    if group != 0 {
        let next = h.read_u64(group + 8);
        h.write_u64(free, next);
    } else {
        let p = h.f136f010(0x205e021, 0x40);
        group = if p != 0 { h.fae3190(0x205e02e, p) } else { 0 };
    }
    h.f1ff7280(0x205e03e, group);
    h.virtual_call(0x205e047, group, 0x50, &[]);
    let script = h.f9fafd0(0x205e04c);
    h.write_u32(script + 0x2c, 0);
    let id = h.read_u32(group + 8);
    let script = h.f9fafd0(0x205e058);
    h.f9fd640(0x205e063, script + 0x38, id);
    // the parameters
    let params = rsp + 0x40;
    h.write_u32(params, 0x7fff_ffff);
    h.write_u64(params + 4, 0x7fff_ffff);
    h.write_u64(params + 0x10, 0x10);
    h.write_u64(params + 0x18, 0x204);
    h.write_u32(params + 0x20, 0);
    h.write_u32(params + 0x24, 0x1000);
    h.write_u32(params + 0x28, 0x1000);
    h.write_u32(params + 0x2c, 0x1000);
    h.write_u16(params + 0x30, 0xff);
    h.f9b2e40(0x205e0b6, params + 0x38, 1);
    h.write_u64(rbp - 0x68, 0);
    h.write_u64(rbp - 0x80, 0);
    h.write_u64(rbp - 0x78, 0);
    h.write_u32(params + 8, 0x7fff_ffff);
    let creator = h.read_u32(creator_at);
    h.write_u32(rbp - 0x70, creator);
    let mode = if flags & 1 != 0 { 0x203 } else { h.read_u32(params + 0x18) };
    h.write_u32(params + 0x18, mode & !0x200);
    let name_ref = rsp + 0x38;
    if player > 0xf {
        // a player outside 0..=15
        for (k, ret) in [(0x630, 0x205e8fa), (0x688, 0x205e90f), (0x6e0, 0x205e924), (0x738, 0x205e939)] {
            h.f280b70(ret, rbp + k, 0x50, 1);
        }
        put_global_view(h, rbp + 0x60, NATIVE_NAME);
        h.f282620(0x205e95c, rbp + 0x630, rbp + 0x60);
        h.f2814b0(0x205e96a, rbp + 0x688, player);
        h.f2814b0(0x205e978, rbp + 0x6e0, 0);
        h.f2814b0(0x205e989, rbp + 0x738, 0xf);
        h.fa90850(0x205e995, rbp + 0x630);
        h.facafb0(0x205e9a4, rbp + 0x630);
    } else {
        h.write_u64(name_ref, 0);
        if h.f1ff6c20(0x205e113, unit_type, name_ref) == 0 {
            // a unit type without a name
            for (k, ret) in [(0x300, 0x205e12f), (0x358, 0x205e144), (0x3b0, 0x205e159)] {
                h.f280b70(ret, rbp + k, 0x50, 1);
            }
            h.f281560(0x205e168, rbp + 0x358, unit_type);
            put_global_view(h, rbp - 0x60, NATIVE_NAME);
            h.f282620(0x205e18b, rbp + 0x300, rbp - 0x60);
            put_global_view(h, rbp - 0x50, UNIT_TYPE_NAME);
            h.f282620(0x205e1ae, rbp + 0x3b0, rbp - 0x50);
            h.fa90660(0x205e1ba, rbp + 0x300);
            h.facaf10(0x205e8c3, rbp + 0x300);
        } else {
            create(h, rsp, rbp, group, count, flags, player);
        }
        let r = h.read_u64(name_ref);
        if r != 0 {
            h.virtual_call(0x205e8d7, r, 0x18, &[]);
            h.write_u64(name_ref, 0);
        }
    }
    let id = h.read_u32(group + 8);
    h.f9b2ea0(0x205e9ae, params + 0x38);
    let handle = h.read_u64(params + 0x10);
    if handle >= 0x20 {
        let p = handle & !0x1f;
        let v = h.read_u32(p + 0x78);
        h.write_u32(p + 0x78, v.wrapping_sub(0x100));
        if v.wrapping_sub(0x100) == 0 {
            h.f16046d0(0x205e9d3, p);
        }
    }
    id
}

/// `0x205e1c6..0x205e8c3`: the unit type's record, the point, the units.
fn create<H: UnitCreateNativeHost>(h: &mut H, rsp: u64, rbp: u64, group: u64, count: u32, flags: u32, player: u32) {
    let params = rsp + 0x40;
    let name_ref = rsp + 0x38;
    h.write_u8(rbp + 0xa00, player as u8);
    let at = h.f5e2530(0x205e1de, rbp + 0xa20, name_ref);
    h.f201a3e0(0x205e1f5, params + 0x10, at, rbp + 0xa00, 0);
    if h.read_u64(params + 0x10) & !0x1f == 0 {
        // ErrorUnitTypeInvalid with the name as TYPE
        let text = rbp + 0x1d0;
        h.f280b70(0x205e218, text, 0x100, 0);
        put_global_view(h, rbp - 0x40, TYPE_INVALID);
        h.f7c19e0(0x205e23b, rbp - 0x40, text);
        let r = h.read_u64(name_ref);
        let name = if r != 0 { r + 0x18 } else { h.global(NO_NAME) };
        let v = view(h, name);
        put_view(h, rbp - 0x30, v);
        put_global_view(h, rbp - 0x20, TYPE_KEY);
        h.f283600(0x205e2a3, text, rbp - 0x20, rbp - 0x30, 1, 0xffff_ffff);
        let v = view(h, text);
        put_view(h, rbp - 0x10, v);
        post(h, rbp + 0x790, rbp - 0x10, [0x205e2f0, 0x205e2fc, 0x205e317]);
        free_text(h, text, 0x205e33e);
        return;
    }
    let point = h.read_u32(rbp + 0xa10);
    let handles = h.global(HANDLES);
    let entry = h.read_u64(handles) + (point as u16 as u64) * 16;
    let object = h.read_u64(entry + 8);
    if h.read_u8(entry + 6) != POINT_HANDLE || object == 0 {
        // a handle that is no point
        for (k, ret) in [(0x520, 0x205e82a), (0x578, 0x205e83f), (0x5d0, 0x205e854)] {
            h.f280b70(ret, rbp + k, 0x50, 1);
        }
        h.f281560(0x205e862, rbp + 0x578, point);
        put_global_view(h, rbp + 0x40, NATIVE_NAME);
        h.f282620(0x205e885, rbp + 0x520, rbp + 0x40);
        put_global_view(h, rbp + 0x50, POINT_NAME);
        h.f282620(0x205e8a8, rbp + 0x5d0, rbp + 0x50);
        h.fa90660(0x205e8b4, rbp + 0x520);
        h.facaf10(0x205e8c3, rbp + 0x520);
        return;
    }
    let xy = rsp + 0x30;
    h.write_u64(xy, 0);
    let index = h.global(POINT_INDEX);
    let i = h.read_u32(index);
    if i <= 0xf {
        let (function, ret) = POINT_READS[i as usize];
        h.point_read(ret, function, xy, object + 0x14);
    }
    if !h.f980ca0(0x205e474, xy) {
        // ErrorInvalidPosition with the point as LOC
        let (loc, text) = (rbp + 0x410, rbp + 0xc0);
        h.f280b70(0x205e490, loc, 0x100, 0);
        h.f286070(0x205e4a1, loc, xy);
        h.f280b70(0x205e4b5, text, 0x100, 0);
        put_global_view(h, rbp, POSITION_INVALID);
        h.f7c19e0(0x205e4d8, rbp, text);
        let v = view(h, loc);
        put_view(h, rbp + 0x10, v);
        put_global_view(h, rbp + 0x20, LOC);
        h.f283600(0x205e538, text, rbp + 0x20, rbp + 0x10, 1, 0xffff_ffff);
        let v = view(h, text);
        put_view(h, rbp + 0x30, v);
        post(h, rbp + 0x8a0, rbp + 0x30, [0x205e585, 0x205e591, 0x205e5ac]);
        free_text(h, text, 0x205e5cb);
        h.write_u32(text + 4, 0xa);
        h.write_u32(text, 4);
        h.write_u64(text + 8, 0xbad);
        free_text(h, loc, 0x205e60e);
        return;
    }
    let angle = h.read_u32(rbp + 0xa18);
    h.write_u32(params + 8, angle);
    let placement = rbp + 0x70;
    h.fa41d80(0x205e62e, placement, params, 0);
    let mut bits = h.read_u16(placement + 0x34) & 0xfffe;
    h.write_u16(placement + 0x34, bits);
    if (flags >> 2) & 1 != 0 {
        bits &= 0xffef;
        h.write_u16(placement + 0x34, bits);
    }
    if count as i32 > 0 {
        let anywhere = (flags >> 1) & 1 != 0;
        let mut made = 0i32;
        while made < count as i32 {
            let v = h.read_u64(xy);
            h.write_u64(params, v);
            if !anywhere {
                let r = h.fa44200(0x205e694, rbp + 0x2e0, params, placement);
                if h.read_u32(r) != 0 {
                    break;
                }
            }
            let unit = h.f996c50(0x205e6a7, params);
            if unit == 0 {
                break;
            }
            let tag = h.read_u32(unit + 0x10);
            h.write_u32(rbp + 0xa08, tag);
            group_add(h, group, tag);
            let tag = h.read_u32(unit + 0x10);
            let script = h.f9fafd0(0x205e7c3);
            made += 1;
            h.write_u32(script + 0x2c, tag);
        }
    }
    let id = h.read_u32(group + 8);
    let script = h.f9fafd0(0x205e7da);
    h.f9fd640(0x205e7e5, script + 0x38, id);
    let handle = h.read_u64(placement);
    if handle >= 0x20 {
        let p = handle & !0x1f;
        let v = h.read_u32(p + 0x78).wrapping_sub(0x100);
        h.write_u32(p + 0x78, v);
        if v == 0 {
            h.f16046d0(0x205e810, p);
        }
    }
}

/// `0x205e6b3..0x205e7ba`: a unit added to the group, the group listed once.
fn group_add<H: UnitCreateNativeHost>(h: &mut H, group: u64, tag: u32) {
    let mut n = h.read_u32(group + 0x18);
    if n < h.read_u32(group + 0x20) {
        n += 1;
        h.write_u32(group + 0x18, n);
    } else {
        h.f64ed80(0x205e6d9, group + 0x18, 1);
        n = h.read_u32(group + 0x18);
    }
    let ids = h.read_u64(group + 0x28);
    h.write_u32(ids + n as u64 * 4 - 4, tag);
    let slot = (tag as u64) >> 22;
    let bits = h.read_u64(group + 0x10) | 1 << (slot & 0x3f);
    h.write_u64(group + 0x10, bits);
    let bytes = h.global(UNIT_GROUP_BYTES);
    let b = h.read_u8(bytes + slot);
    h.write_u8(bytes + slot, b.wrapping_add(1));
    if h.read_u32(group + 0x38) != u32::MAX {
        return;
    }
    let (count_at, room_at) = (h.global(GROUP_LIST_COUNT), h.global(GROUP_LIST_ROOM));
    let (step_at, list_at) = (h.global(GROUP_LIST_STEP), h.global(GROUP_LIST));
    let c = h.read_u32(count_at);
    h.write_u32(group + 0x38, c);
    let mut c = h.read_u32(count_at);
    let room = h.read_u32(room_at);
    if c >= room && c + 1 > room {
        let old = h.read_u64(list_at);
        let step = h.read_u32(step_at);
        let grow = (c - room + 1).max(step & 0x7fff_ffff);
        let new = grow + room;
        let p = if step as i32 >= 0 {
            let pool = h.global(POOL);
            h.f24bce0(0x205e77d, pool, old, room.wrapping_mul(8), new.wrapping_mul(8))
        } else {
            h.f280320(0x205e793, old, (new as u64) << 3, 1)
        };
        let r = h.read_u32(room_at);
        h.write_u32(room_at, r.wrapping_add(grow));
        c = h.read_u32(count_at);
        h.write_u64(list_at, p);
    }
    let list = h.read_u64(list_at);
    c += 1;
    h.write_u32(count_at, c);
    h.write_u64(list + c as u64 * 8 - 8, group);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const GROUP: u64 = 0x10_0000;
    const SCRIPT: u64 = 0x11_0000;
    const NAME: u64 = 0x12_0000;
    const TYPE: u64 = 0x13_0040;
    const TABLE: u64 = 0x14_0000;
    const POINT: u64 = 0x15_0000;
    const UNIT: u64 = 0x16_0000;
    const IDS: u64 = 0x17_0000;
    const LIST: u64 = 0x18_0000;
    const ZERO: u64 = 0x19_0000;

    struct Creates {
        r: Recorder,
        mem: HashMap<u64, u8>,
        locals: u64,
    }

    impl Creates {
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
    }

    impl UnitCreateNativeHost for Creates {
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
        fn virtual_call(&mut self, ret: u32, _: u64, _: u32, _: &[u64]) -> u64 {
            if self.r.next_is(ret) {
                self.r.virtual_call(ret);
            }
            0
        }
        fn f136f010(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x136f010);
            GROUP
        }
        fn fae3190(&mut self, ret: u32, p: u64) -> u64 {
            self.r.call(ret, 0xae3190);
            p
        }
        fn f1ff7280(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x1ff7280);
        }
        fn f64ed80(&mut self, ret: u32, at: u64, n: u32) {
            self.r.call(ret, 0x64ed80);
            let c = self.get(at, 4);
            self.put(at, 4, c + n as u64);
        }
        fn f9fafd0(&mut self, ret: u32) -> u64 {
            self.r.call(ret, 0x9fafd0);
            SCRIPT
        }
        fn f9fd640(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x9fd640);
        }
        fn f9b2e40(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0x9b2e40);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn f1ff6c20(&mut self, ret: u32, _: u32, ref_at: u64) -> u64 {
            self.r.call(ret, 0x1ff6c20);
            let held = self.has(0x205e8d7);
            self.put(ref_at, 8, held as u64 * NAME);
            self.next().is_some_and(|c| c.0 == 0x205e1de) as u64
        }
        fn f5e2530(&mut self, ret: u32, out: u64, _: u64) -> u64 {
            self.r.call(ret, 0x5e2530);
            out
        }
        fn f201a3e0(&mut self, ret: u32, out: u64, _: u64, _: u64, _: u64) {
            self.r.call(ret, 0x201a3e0);
            // a record unless the trace goes on with ErrorUnitTypeInvalid
            if !self.next().is_some_and(|c| c.0 == 0x205e218) {
                self.put(out, 8, TYPE);
                self.put(TYPE + 0x78, 4, if self.has(0x205e9d3) { 0x100 } else { 0x200 });
            }
        }
        fn point_read(&mut self, ret: u32, function: u32, _: u64, _: u64) {
            self.r.call(ret, function);
        }
        fn f980ca0(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x980ca0);
            self.next().is_some_and(|c| c.0 == 0x205e62e)
        }
        fn fa41d80(&mut self, ret: u32, out: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa41d80);
            self.put(out, 8, 0);
        }
        fn fa44200(&mut self, ret: u32, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xa44200);
            if self.next().is_some_and(|c| c.0 == 0x205e6a7) { ZERO } else { POINT }
        }
        fn f996c50(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0x996c50);
            let on = self.next().is_some_and(|c| matches!(c.0, 0x205e6d9 | 0x205e7c3 | 0x205e77d | 0x205e793));
            on as u64 * UNIT
        }
        fn f24bce0(&mut self, ret: u32, _: u64, _: u64, _: u32, bytes: u32) -> u64 {
            self.r.call(ret, 0x24bce0);
            self.local(bytes)
        }
        fn f280320(&mut self, ret: u32, _: u64, bytes: u64, _: u32) -> u64 {
            self.r.call(ret, 0x280320);
            self.local(bytes as u32)
        }
        fn f280b70(&mut self, ret: u32, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0x280b70);
        }
        fn f281560(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x281560);
        }
        fn f2814b0(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x2814b0);
        }
        fn f282620(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x282620);
        }
        fn f286070(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x286070);
        }
        fn f7c19e0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x7c19e0);
        }
        fn f283600(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u32, _: u32) {
            self.r.call(ret, 0x283600);
        }
        fn f280b20(&mut self, ret: u32, _: u64, _: u32, _: u64, _: u64) {
            self.r.call(ret, 0x280b20);
        }
        fn fa903a0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa903a0);
        }
        fn fa90660(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa90660);
        }
        fn fa90850(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xa90850);
        }
        fn facaf10(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xacaf10);
        }
        fn facafb0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xacafb0);
        }
        fn f280220(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x280220);
        }
    }

    /// One traced run of `0x205dfd0`: the group from the free list unless the trace makes one, the player above 15
    /// when the trace builds that message, the point read of the trace's index, flag 2 when no `0xa44200` shows, as
    /// many units as `0x996c50` calls (the group grown when `0x64ed80` shows, listed for the first time).
    pub(crate) fn check_unit_create(run: &Run) {
        let mut h = Creates { r: Recorder::new(run), mem: HashMap::new(), locals: 0x1000_0000 };
        if !h.has(0x205e021) {
            h.put(GROUP_FREE as u64, 8, GROUP);
        }
        let units = h.r.traced.iter().filter(|c| c.0 == 0x205e6a7).count() as u64;
        h.put(GROUP + 0x20, 4, if h.has(0x205e6d9) { 0 } else { units });
        h.put(GROUP + 0x28, 8, IDS);
        h.put(GROUP + 0x38, 4, 0xffff_ffff);
        h.put(GROUP_LIST_ROOM as u64, 4, if h.has(0x205e77d) || h.has(0x205e793) { 0 } else { 0x40 });
        h.put(GROUP_LIST as u64, 8, LIST);
        h.put(HANDLES as u64, 8, TABLE);
        let point = h.has(0x205e474);
        h.put(TABLE + 0x16, 1, if point { POINT_HANDLE as u64 } else { 0 });
        h.put(TABLE + 0x18, 8, POINT);
        let index = POINT_READS.iter().position(|p| h.has(p.1)).unwrap_or(0);
        h.put(POINT_INDEX as u64, 4, index as u64);
        let player = if h.has(0x205e8fa) { 16 } else { 1 };
        let flags = if h.has(0x205e694) { 0 } else { 2 };
        h.put(ZERO, 4, 0);
        h.put(POINT, 4, 1);
        let creator = h.local(8);
        unit_create(&mut h, units.max(1) as u32, 1, flags, player, 1, 0, creator);
        h.r.check();
    }

    #[test]
    fn unit_create_in_the_trace_format() {
        check_unit_create(&parse(
            "call 1008 0 205dfd0 204dd9e 205e03e:1ff7280 205e047:ae6bc0 205e04c:9fafd0 205e058:9fafd0 \
             205e063:9fd640 205e0b6:9b2e40 205e113:1ff6c20 205e1de:5e2530 205e1f5:201a3e0 205e45e:315550 \
             205e474:980ca0 205e62e:a41d80 205e6a7:996c50 205e7c3:9fafd0 205e7da:9fafd0 205e7e5:9fd640 \
             205e8d7:25d5a0 205e9ae:9b2ea0\n",
            None,
        )[0]);
        // the messages
        check_unit_create(&parse(
            "call 1 0 205dfd0 204dd9e 205e03e:1ff7280 205e047:ae6bc0 205e04c:9fafd0 205e058:9fafd0 \
             205e063:9fd640 205e0b6:9b2e40 205e8fa:280b70 205e90f:280b70 205e924:280b70 205e939:280b70 \
             205e95c:282620 205e96a:2814b0 205e978:2814b0 205e989:2814b0 205e995:a90850 205e9a4:acafb0 \
             205e9ae:9b2ea0\n",
            None,
        )[0]);
        check_unit_create(&parse(
            "call 1 0 205dfd0 204dd9e 205e03e:1ff7280 205e047:ae6bc0 205e04c:9fafd0 205e058:9fafd0 \
             205e063:9fd640 205e0b6:9b2e40 205e113:1ff6c20 205e1de:5e2530 205e1f5:201a3e0 205e45e:315550 \
             205e474:980ca0 205e490:280b70 205e4a1:286070 205e4b5:280b70 205e4d8:7c19e0 205e538:283600 \
             205e585:280b20 205e591:a903a0 205e8d7:25d5a0 205e9ae:9b2ea0\n",
            None,
        )[0]);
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
