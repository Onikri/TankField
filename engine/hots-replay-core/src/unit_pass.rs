//! The unit pass `0x999550` (Base98785): the part of the game step that runs every unit - five walks over the unit
//! list in a fixed order, the timers and speed fields it writes itself, and the calls into the unit update, the
//! actors, the movers, the grid and the list relink. The engine below stays behind [`UnitPassHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - machine code of `0x999550..0x99a188` (`decomp/scripts/dis_func.py`) and its three jump tables of the point
//!   codec (`0x99a0c8`, `0x99a108`, `0x99a148`: variant `[0x3366118]` k -> decoder [`POINT_DECODERS`]\[k\], read from
//!   the image);
//! - the unit storage: list head u16 `[0x2f3d470]`, next u16 `unit+0x14` (`0xffff` = end), pages of 16 units of
//!   `0x2f0` bytes, page pointer `[0x34f02c8 + 8 * (index >> 4)]` low 32 bits `^ [0x32c38b4]`, high `+ [0x32c55d0]`
//!   ([`unit_address`]); the pass keeps the decoded page pointers in a local cache of 64 entries cleared at its start
//!   (`0x1a28750(cache, 0, 0x200)`);
//! - checked call by call on every pass of loops 1000-1019 of snapshot_07 (`snapshot_host.py --trace-all`,
//!   `full_trace_tree.py --fixtures .. --watch 999550`): see `tests::check_pass` and `trace_fixture::full_trace_check`.
//!
//! The protection splits the function: the memset `0x1a28750` at `0x99958e` does not return to `0x999593` - the
//! continuation is called from the stub `0x9e2290` (`0x9e22dc`), so the trace shows the body as a second invocation
//! with the return address `0x9e22e1`. The engine behaviour is the one below.
//!
//! The walks (the next unit is read before the unit's body in walks 1-3 and after it in walk 4):
//! 1. units with an actor (`+0x1c8`): `0xb3bf90(actor)`;
//! 2. units whose time `+0x94` has come (`<= 0x980420()`, unsigned): the unit update `0x999160` (not with
//!    `+0x3b & 0x20`), `0xaa6ad0` (`+0x39 & 2`), the timer `+0x90` (`+0x39 & 6`, [`timer_step`]);
//! 3. `0xb34290`, `0xb58a50`, an array of `[0x36dfc50]` actor entries (`0x280490`, 24 bytes each); every unit: the
//!    motion input `0x9971e0`, `0x99b020` (unless `+0x38 & 0x40` or `+0x3c & 0x40`), the speed fields
//!    `+0x118`/`+0x11c` ([`speed_fields`]), then (not with `+0x3b & 0x20`) the actor (`vt + 8`, `0xb7c7d0`,
//!    `0xb3dd40`, an entry with the decoded position) and the mover `0x996ac0`;
//! 4. `0xb9cf00`, `0x993a20`, `0xb855b0` (crowd collision), from `0x992e10()`: the attachment `+0x28` (the unit is
//!    put on its root's point, `0x998810`), the grid move `0x9aa2c0`, `+0x42 &= ~8`, `0xb76f60` (`+0x3e & 8`),
//!    `0x9b4510`, `0xb9cbe0` (`+0x1c0`);
//! 5. the actor entries: `0xb3bba0(actor, position)` (unit `+0x39 & 6` clear and actor `+0x50 & 1`); the grid sync
//!    word `0x986800(!crc)`, the list relink `0x99a190`, `0x280520(array)`.

/// A call as the trace sees it: (return address, target), image RVAs.
pub type Call = (u32, u32);

/// The point decoders by codec variant `[0x3366118]` (the same in all three jump tables of the pass).
pub const POINT_DECODERS: [u32; 16] = [
    0x3156a0, 0x315750, 0x315800, 0x3158b0, 0x315960, 0x315a10, 0x315ac0, 0x315b70, 0x315c20, 0x315cd0, 0x315d80,
    0x315e20, 0x315ed0, 0x315f80, 0x316030, 0x3160e0,
];

/// The unit list's "no unit" index.
pub const NO_UNIT: u16 = 0xffff;
/// Bytes per unit.
pub const UNIT_SIZE: u64 = 0x2f0;

/// `0x999602..`: the address of unit `index` - page `index >> 4` (pointer words `lo`, `hi` from `0x34f02c8`, keys
/// `[0x32c38b4]` / `[0x32c55d0]`), slot `index & 15`. `None` for [`NO_UNIT`].
pub fn unit_address(lo: u32, hi: u32, xor_key: u32, add_key: u32, index: u16) -> Option<u64> {
    if index == NO_UNIT {
        return None;
    }
    let page = u64::from(lo ^ xor_key) | (u64::from(hi.wrapping_add(add_key)) << 32);
    Some(page.wrapping_add(u64::from(index & 0xf) * UNIT_SIZE))
}

/// Walk 2, `0x9997a9..0x99983b`, the timer of a unit with `+0x39 & 6`. What it does:
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timer {
    /// `+0x90 > 0`: `+0x90 -= *0xb17a60(0x2f72968)` (the step's time).
    CountDown,
    /// `+0x3d & 0x10`: the flag is cleared, `0x99d170(unit)`, then [`owner_timer`] from the owner's `+0x98`.
    Restart,
    /// `+0x3d & 0x20`: `0x9bca00(unit)`, `0x992580(unit)`.
    Expire,
    Nothing,
}

/// The branch of [`Timer`] for `+0x90` (signed) and `+0x3d`.
pub fn timer_step(timer: i32, flags_3d: u8) -> Timer {
    if timer > 0 {
        Timer::CountDown
    } else if flags_3d & 0x10 != 0 {
        Timer::Restart
    } else if flags_3d & 0x20 != 0 {
        Timer::Expire
    } else {
        Timer::Nothing
    }
}

/// `0x9997e4..0x99981f`: after `0x99d170`, from the owner record's `+0x98` (`v`): `+0x3d` bit `0x20` set when
/// `v >= 0`, cleared when `v < 0`; `+0x90 = max(v, 0)`. Returns (`+0x3d`, `+0x90`).
pub fn owner_timer(flags_3d: u8, v: i32) -> (u8, i32) {
    let flags = if v < 0 { flags_3d & !0x20 } else { flags_3d | 0x20 };
    (flags, v.max(0))
}

/// `0x9999cc..0x999a8e`: the speed fields. `+0x118` = type record `+0xb4`, `+0x11c` = `+0xb0`; with the motion
/// input's scale on (`input + 0x38` byte != 0) and not 1.0 (`input + 0x34` != `0x1000`), both are multiplied by the
/// scale clamped to `[-limit, limit]` (`limit` = `+0x148` of the unit's link object), `(v * s) >> 12` in 64 bits.
pub fn speed_fields(b4: i32, b0: i32, scale_on: bool, scale: i32, limit: i32) -> (i32, i32) {
    if !scale_on || scale == 0x1000 {
        return (b4, b0);
    }
    let low = limit.wrapping_neg();
    let s = if scale < low { low } else if scale > limit { limit } else { scale };
    let mul = |v: i32| ((i64::from(v) * i64::from(s)) >> 12) as i32;
    (mul(b4), mul(b0))
}

/// The link of a unit that the pass reads the type data from: `+0x20` when the flag byte has `bit`, else `+0x18`
/// (`+0x3a & 2` for the speeds, `+0x3a & 4` for the owner of the timer).
pub fn link_offset(flags_3a: u8, bit: u8) -> u32 {
    if flags_3a & bit != 0 { 0x20 } else { 0x18 }
}

/// Where a point is decoded (each place has its own jump table, same decoders).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeAt {
    /// Walk 3, the actor entry's position `unit + 0x60` (table `0x99a0c8`).
    ActorEntry,
    /// Walk 4, the attached unit's own point (`0x99a108`).
    Attached,
    /// Walk 4, the root's point (`0x99a148`).
    Root,
}

/// An entry of the walk-3 array (24 bytes: unit, actor, decoded position).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorEntry<U, A> {
    pub unit: U,
    pub actor: A,
    pub position: [i32; 2],
}

/// The engine as the pass sees it. Unit fields are read and written by offset into the unit's `0x2f0` bytes, at the
/// moment the machine code reads them (the calls between change them).
pub trait UnitPassHost {
    type Unit: Copy + PartialEq;
    type Actor: Copy;

    // globals of the pass
    /// `[0x34f0280]`: 1 during the pass.
    fn set_in_pass(&mut self, on: bool);
    /// `[0x34f0281]`: 1 during walk 3.
    fn set_in_movers(&mut self, on: bool);
    /// `[0x34f0288]`: the unit being processed (0 between walks).
    fn set_current(&mut self, unit: Option<Self::Unit>);
    /// `0x1a28750(cache, 0, 0x200)`: the local page cache.
    fn clear_page_cache(&mut self);

    // the list
    /// `[0x2f3d470]`.
    fn head(&mut self) -> Option<Self::Unit>;
    /// `unit + 0x14`.
    fn next(&mut self, unit: Self::Unit) -> Option<Self::Unit>;
    /// `0x992e10()`: the head walk 4 starts from.
    fn walk4_head(&mut self) -> Option<Self::Unit>;

    // unit memory
    fn u8_at(&mut self, unit: Self::Unit, offset: u32) -> u8;
    fn set_u8_at(&mut self, unit: Self::Unit, offset: u32, value: u8);
    fn i32_at(&mut self, unit: Self::Unit, offset: u32) -> i32;
    fn set_i32_at(&mut self, unit: Self::Unit, offset: u32, value: i32);
    /// `[([unit + link] & ~0x1f) + offset]`.
    fn link_object_i32(&mut self, unit: Self::Unit, link: u32, offset: u32) -> i32;
    /// The record `[[([unit + link] & ~0x1f) + 0x70] + 8 * ([unit + link] & 0x1f)]`, its `+offset`.
    fn link_record_i32(&mut self, unit: Self::Unit, link: u32, offset: u32) -> i32;
    /// `unit + 0x1c8`.
    fn actor(&mut self, unit: Self::Unit) -> Option<Self::Actor>;
    /// `actor + 0x50`.
    fn actor_flags(&mut self, actor: Self::Actor) -> u8;
    /// `([([actor + 0x100] & ~0x1f) + 0x130] >> 8) & 1`.
    fn actor_keeps_position(&mut self, actor: Self::Actor) -> bool;
    /// `[0x3366118] k <= 15`: the decoder [`POINT_DECODERS`]\[k\] on `unit + 0x60` (a call); `None` = no call, 0.
    fn decode_point(&mut self, unit: Self::Unit, at: DecodeAt) -> [i32; 2];

    // calls, walk 1-2
    fn actor_tick(&mut self, actor: Self::Actor); // 0xb3bf90
    fn game_time(&mut self) -> u32; // 0x980420
    fn unit_update(&mut self, unit: Self::Unit); // 0x999160
    fn update_aa6ad0(&mut self, unit: Self::Unit); // 0xaa6ad0
    /// `*0xb17a60(0x2f72968, tmp)`: the step's time.
    fn step_time(&mut self) -> i32;
    fn owner_changed(&mut self, unit: Self::Unit); // 0x99d170
    fn expire_9bca00(&mut self, unit: Self::Unit); // 0x9bca00
    fn expire_992580(&mut self, unit: Self::Unit); // 0x992580

    // walk 3
    fn before_movers(&mut self); // 0xb34290, 0xb58a50
    /// `0x280490(24 * [0x36dfc50])`: the entry count.
    fn actor_capacity(&mut self) -> usize;
    /// `0x9971e0(&tmp, unit)`: the motion input (0x3c bytes; `+0x34` scale, `+0x38` scale on).
    fn motion_input(&mut self, unit: Self::Unit) -> [u8; 0x3c];
    fn motion_99b020(&mut self, unit: Self::Unit, input: &[u8; 0x3c]); // 0x99b020
    fn actor_update(&mut self, actor: Self::Actor); // actor vt + 8
    fn actor_b7c7d0(&mut self, unit: Self::Unit); // 0xb7c7d0
    fn actor_b3dd40(&mut self); // 0xb3dd40
    fn mover(&mut self, unit: Self::Unit); // 0x996ac0

    // walk 4
    fn before_grid(&mut self); // 0xb9cf00, then current = 0, 0x993a20, 0xb855b0
    /// `0x64bfe0(unit + 0x28)`: the unit the attachment handle names.
    fn resolve_attachment(&mut self, unit: Self::Unit) -> Option<Self::Unit>;
    fn move_to(&mut self, unit: Self::Unit, point: [i32; 2], z: i32); // 0x998810
    fn grid_move(&mut self, unit: Self::Unit); // 0x9aa2c0
    fn grid_b76f60(&mut self, unit: Self::Unit); // 0xb76f60(unit + 0x208, unit)
    fn grid_9b4510(&mut self, unit: Self::Unit); // 0x9b4510
    fn link_1c0(&mut self, unit: Self::Unit) -> bool; // unit + 0x1c0 != 0
    fn grid_b9cbe0(&mut self, unit: Self::Unit); // 0xb9cbe0([unit + 0x1c0], unit + 0x294)

    // walk 5 and the end
    fn actor_place(&mut self, actor: Self::Actor, position: [i32; 2]); // 0xb3bba0
    /// `[0x2f3d5b4]`: the grid's running CRC.
    fn grid_crc(&mut self) -> u32;
    fn store_grid_sync(&mut self, word: u32); // 0x986800
    fn relink(&mut self); // 0x99a190
    fn free_actor_entries(&mut self); // 0x280520
}

/// `[unit + 0x28]` names another unit: not 0 and not -1 (`0x999cab`: `(v - 1) as u32 <= 0xfffffffd`).
pub fn attachment_valid(handle: i32) -> bool {
    (handle as u32).wrapping_sub(1) <= 0xffff_fffd
}

/// `0x999ca0..0x999d21`: the root of an attachment chain - follow `+0x28` until a unit names itself (or nothing)
/// or the chain comes back to `unit`. `None` when the unit is not attached (or names itself).
pub fn attachment_root<H: UnitPassHost + ?Sized>(host: &mut H, unit: H::Unit) -> Option<H::Unit> {
    let follow = |host: &mut H, u: H::Unit| -> H::Unit {
        if attachment_valid(host.i32_at(u, 0x28)) { host.resolve_attachment(u).unwrap_or(u) } else { u }
    };
    if !attachment_valid(host.i32_at(unit, 0x28)) {
        return None;
    }
    let mut root = host.resolve_attachment(unit).unwrap_or(unit);
    if root == unit {
        return None;
    }
    let mut next = follow(host, root);
    while next != root && next != unit {
        root = next;
        next = follow(host, root);
    }
    Some(root)
}

/// The whole pass `0x999550`.
pub fn run_unit_pass<H: UnitPassHost>(host: &mut H) {
    host.set_in_pass(true);
    host.clear_page_cache();

    // walk 1: actors
    let mut unit = host.head();
    while let Some(u) = unit {
        let next = host.next(u);
        host.set_current(Some(u));
        if let Some(actor) = host.actor(u) {
            host.actor_tick(actor);
        }
        unit = next;
    }

    // walk 2: updates and timers
    let mut unit = host.head();
    while let Some(u) = unit {
        let next = host.next(u);
        host.set_current(Some(u));
        let now = host.game_time();
        if host.i32_at(u, 0x94) as u32 <= now {
            if host.u8_at(u, 0x3b) & 0x20 == 0 {
                host.unit_update(u);
            }
            let mut f39 = host.u8_at(u, 0x39);
            if f39 & 2 != 0 {
                host.update_aa6ad0(u);
                f39 = host.u8_at(u, 0x39);
            }
            if f39 & 6 != 0 {
                let f3d = host.u8_at(u, 0x3d);
                match timer_step(host.i32_at(u, 0x90), f3d) {
                    Timer::CountDown => {
                        let dt = host.step_time();
                        let t = host.i32_at(u, 0x90).wrapping_sub(dt);
                        host.set_i32_at(u, 0x90, t);
                    }
                    Timer::Restart => {
                        host.set_u8_at(u, 0x3d, f3d & !0x10);
                        host.owner_changed(u);
                        let f3d = host.u8_at(u, 0x3d);
                        let link = link_offset(host.u8_at(u, 0x3a), 4);
                        let v = host.link_object_i32(u, link, 0x98);
                        let (flags, timer) = owner_timer(f3d, v);
                        host.set_u8_at(u, 0x3d, flags);
                        host.set_i32_at(u, 0x90, timer);
                    }
                    Timer::Expire => {
                        host.expire_9bca00(u);
                        host.expire_992580(u);
                    }
                    Timer::Nothing => {}
                }
            }
        }
        unit = next;
    }
    host.set_current(None);

    // walk 3: motion input, speeds, actors, movers
    host.before_movers();
    let mut entries: Vec<ActorEntry<H::Unit, H::Actor>> = Vec::with_capacity(host.actor_capacity());
    host.set_in_movers(true);
    let mut unit = host.head();
    while let Some(u) = unit {
        let next = host.next(u);
        host.set_current(Some(u));
        let input = host.motion_input(u);
        if host.u8_at(u, 0x38) & 0x40 == 0 && (host.u8_at(u, 0x3c) >> 6) & 1 == 0 {
            host.motion_99b020(u, &input);
        }
        let link = link_offset(host.u8_at(u, 0x3a), 2);
        let b4 = host.link_record_i32(u, link, 0xb4);
        host.set_i32_at(u, 0x118, b4);
        let link = link_offset(host.u8_at(u, 0x3a), 2);
        let b0 = host.link_record_i32(u, link, 0xb0);
        host.set_i32_at(u, 0x11c, b0);
        let scale_on = input[0x38] != 0;
        let scale = i32::from_le_bytes([input[0x34], input[0x35], input[0x36], input[0x37]]);
        if scale_on && scale != 0x1000 {
            let link = link_offset(host.u8_at(u, 0x3a), 2);
            let limit = host.link_object_i32(u, link, 0x148);
            let b0 = host.i32_at(u, 0x11c);
            let (s118, s11c) = speed_fields(b4, b0, true, scale, limit);
            host.set_i32_at(u, 0x118, s118);
            host.set_i32_at(u, 0x11c, s11c);
        }
        if host.u8_at(u, 0x3b) & 0x20 == 0 {
            if let Some(actor) = host.actor(u) {
                host.actor_update(actor);
                let actor = host.actor(u).expect("the actor read again after vt + 8");
                if host.actor_flags(actor) & 1 != 0 {
                    if host.actor_keeps_position(actor) {
                        let position = host.decode_point(u, DecodeAt::ActorEntry);
                        entries.push(ActorEntry { unit: u, actor, position });
                    }
                } else {
                    host.actor_b7c7d0(u);
                }
                host.actor_b3dd40();
            }
            host.mover(u);
        }
        unit = next;
    }
    host.set_in_movers(false);

    // walk 4: attachments and the grid (the next unit read after the body)
    host.before_grid();
    let mut unit = host.walk4_head();
    while let Some(u) = unit {
        host.set_current(Some(u));
        if let Some(root) = attachment_root(host, u) {
            let own = host.decode_point(u, DecodeAt::Attached);
            let own_z = host.i32_at(u, 0x68);
            let point = host.decode_point(root, DecodeAt::Root);
            let z = host.i32_at(root, 0x68);
            if own != point || own_z != z {
                host.move_to(u, point, z);
            }
        }
        host.grid_move(u);
        let f42 = host.u8_at(u, 0x42);
        host.set_u8_at(u, 0x42, f42 & !8);
        if host.u8_at(u, 0x3b) & 0x20 == 0 {
            if host.u8_at(u, 0x3e) & 8 != 0 {
                host.grid_b76f60(u);
            }
            host.grid_9b4510(u);
            if host.link_1c0(u) {
                host.grid_b9cbe0(u);
            }
        }
        unit = host.next(u);
    }

    // walk 5 and the end
    for e in &entries {
        if host.u8_at(e.unit, 0x39) & 6 == 0 && host.actor_flags(e.actor) & 1 != 0 {
            host.actor_place(e.actor, e.position);
        }
    }
    let crc = host.grid_crc();
    host.store_grid_sync(!crc);
    host.set_in_pass(false);
    host.set_current(None);
    host.relink();
    host.free_actor_entries();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run};

    #[test]
    fn arithmetic_like_the_code() {
        assert_eq!(unit_address(0x1000_0000, 5, 0x1000_0000, 1, 0x23), Some((6u64 << 32) + 3 * 0x2f0));
        assert_eq!(unit_address(0, 0, 0, 0, NO_UNIT), None);
        assert_eq!(timer_step(5, 0x30), Timer::CountDown);
        assert_eq!(timer_step(0, 0x30), Timer::Restart);
        assert_eq!(timer_step(-1, 0x20), Timer::Expire);
        assert_eq!(timer_step(0, 0), Timer::Nothing);
        assert_eq!(owner_timer(0x01, 0x500), (0x21, 0x500));
        assert_eq!(owner_timer(0x21, 0), (0x21, 0)); // 0 counts as >= 0: the bit set, timer 0
        assert_eq!(owner_timer(0x21, -7), (0x01, 0));
        assert_eq!(speed_fields(0x2000, 0x1000, true, 0x800, 0x4000), (0x1000, 0x800));
        assert_eq!(speed_fields(0x2000, 0x1000, true, 0x1000, 0x10), (0x2000, 0x1000)); // 1.0: not scaled
        assert_eq!(speed_fields(0x2000, 0x1000, false, 0x800, 0x4000), (0x2000, 0x1000));
        assert_eq!(speed_fields(0x2000, 0x1000, true, 0x9000, 0x3000), (0x6000, 0x3000)); // clamped to limit
        assert_eq!(speed_fields(0x2000, 0x1000, true, -0x9000, 0x3000), (-0x6000, -0x3000));
        assert_eq!(speed_fields(3, 3, true, 0x1800, 0x4000), (4, 4)); // >> 12 floors
        assert_eq!((link_offset(2, 2), link_offset(4, 2), link_offset(4, 4)), (0x20, 0x18, 0x20));
        assert!(!attachment_valid(0) && !attachment_valid(-1) && attachment_valid(1) && attachment_valid(-2));
    }

    #[test]
    fn attachment_chain_like_the_code() {
        // units 0..n with handles: links[i] = Some(j) -> unit i is attached to j
        struct Chain(Vec<Option<usize>>);
        impl UnitPassHost for Chain {
            type Unit = usize;
            type Actor = ();
            fn i32_at(&mut self, u: usize, o: u32) -> i32 {
                assert_eq!(o, 0x28);
                self.0[u].map_or(0, |_| 7)
            }
            fn resolve_attachment(&mut self, u: usize) -> Option<usize> { self.0[u] }
            fn set_in_pass(&mut self, _: bool) {}
            fn set_in_movers(&mut self, _: bool) {}
            fn set_current(&mut self, _: Option<usize>) {}
            fn clear_page_cache(&mut self) {}
            fn head(&mut self) -> Option<usize> { None }
            fn next(&mut self, _: usize) -> Option<usize> { None }
            fn walk4_head(&mut self) -> Option<usize> { None }
            fn u8_at(&mut self, _: usize, _: u32) -> u8 { 0 }
            fn set_u8_at(&mut self, _: usize, _: u32, _: u8) {}
            fn set_i32_at(&mut self, _: usize, _: u32, _: i32) {}
            fn link_object_i32(&mut self, _: usize, _: u32, _: u32) -> i32 { 0 }
            fn link_record_i32(&mut self, _: usize, _: u32, _: u32) -> i32 { 0 }
            fn actor(&mut self, _: usize) -> Option<()> { None }
            fn actor_flags(&mut self, _: ()) -> u8 { 0 }
            fn actor_keeps_position(&mut self, _: ()) -> bool { false }
            fn decode_point(&mut self, _: usize, _: DecodeAt) -> [i32; 2] { [0; 2] }
            fn actor_tick(&mut self, _: ()) {}
            fn game_time(&mut self) -> u32 { 0 }
            fn unit_update(&mut self, _: usize) {}
            fn update_aa6ad0(&mut self, _: usize) {}
            fn step_time(&mut self) -> i32 { 0 }
            fn owner_changed(&mut self, _: usize) {}
            fn expire_9bca00(&mut self, _: usize) {}
            fn expire_992580(&mut self, _: usize) {}
            fn before_movers(&mut self) {}
            fn actor_capacity(&mut self) -> usize { 0 }
            fn motion_input(&mut self, _: usize) -> [u8; 0x3c] { [0; 0x3c] }
            fn motion_99b020(&mut self, _: usize, _: &[u8; 0x3c]) {}
            fn actor_update(&mut self, _: ()) {}
            fn actor_b7c7d0(&mut self, _: usize) {}
            fn actor_b3dd40(&mut self) {}
            fn mover(&mut self, _: usize) {}
            fn before_grid(&mut self) {}
            fn move_to(&mut self, _: usize, _: [i32; 2], _: i32) {}
            fn grid_move(&mut self, _: usize) {}
            fn grid_b76f60(&mut self, _: usize) {}
            fn grid_9b4510(&mut self, _: usize) {}
            fn link_1c0(&mut self, _: usize) -> bool { false }
            fn grid_b9cbe0(&mut self, _: usize) {}
            fn actor_place(&mut self, _: (), _: [i32; 2]) {}
            fn grid_crc(&mut self) -> u32 { 0 }
            fn store_grid_sync(&mut self, _: u32) {}
            fn relink(&mut self) {}
            fn free_actor_entries(&mut self) {}
        }
        let mut c = Chain(vec![None, Some(0), Some(1), Some(3), Some(5), Some(4), Some(6)]);
        assert_eq!(attachment_root(&mut c, 0), None); // not attached
        assert_eq!(attachment_root(&mut c, 2), Some(0)); // 2 -> 1 -> 0 (0 names nothing)
        assert_eq!(attachment_root(&mut c, 3), None); // names itself
        assert_eq!(attachment_root(&mut c, 4), Some(5)); // 4 -> 5 -> 4: back at the unit, the last other one
        assert_eq!(attachment_root(&mut c, 6), None);
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Call-by-call check against the trace. The recorder cuts the traced own calls of a pass into the units of each
    // walk (a unit's calls start with 0x980420 in walk 2, 0x9971e0 in walk 3, and its attachment / 0x9aa2c0 in walk
    // 4) and answers the unit's fields from its own piece: the fields the code tests are given the values that lead
    // to the calls the piece has. Walk 1 shows only units with an actor: as many units as walk 2, the first ones
    // with the actors (which units does not change the calls).

    const OWN: std::ops::Range<u32> = 0x999550..0x99a188;
    /// The functions the pass enters inside its own pages (markers `0:<rva>`).
    const IN_PAGE: [u32; 2] = [0x999160, 0x99a190];

    #[derive(Default, Clone)]
    struct Piece(Vec<Call>);

    impl Piece {
        fn has(&self, site: u32) -> bool {
            self.0.iter().any(|c| c.0 == site)
        }
    }

    struct Recorder {
        calls: Vec<Call>,
        walk: usize,
        units: [Vec<Piece>; 5],
        actors_walk1: usize,
        entries: usize,
    }

    /// (walk-2, walk-3, walk-4 pieces, actors of walk 1) of a pass's own calls.
    fn pieces(own: &[Call]) -> ([Vec<Piece>; 5], usize) {
        let mut units: [Vec<Piece>; 5] = Default::default();
        let walk1 = own.iter().filter(|c| c.0 == 0x999686).count();
        for c in own {
            let (walk, starts) = match c.0 {
                0x999686 => continue,
                0x999773 => (2, true),
                0 if c.1 == 0x999160 => (2, false),
                0x99978d | 0x99979d | 0x9997c5 | 0x9997e4 | 0x999833 | 0x99983b => (2, false),
                0x999986 => (3, true),
                0x9999cc | 0x999ab4 | 0x999c3c | 0x999c41 | 0x999c49 => (3, false),
                0x999cbd | 0x999ce3 | 0x999d12 | 0x999f9a => (4, units[4].last().is_none_or(|p: &Piece| p.has(0x999fa9))),
                0x999fa9 => (4, units[4].last().is_none_or(|p: &Piece| p.has(0x999fa9))),
                0x999fc8 | 0x999fd0 | 0x999fe8 => (4, false),
                _ => continue,
            };
            if starts {
                units[walk].push(Piece::default());
            }
            units[walk].last_mut().expect("a unit's piece").0.push(*c);
        }
        (units, walk1)
    }

    impl Recorder {
        fn piece(&self, unit: usize) -> &Piece {
            &self.units[self.walk][unit]
        }
    }

    impl UnitPassHost for Recorder {
        type Unit = usize;
        type Actor = usize;
        fn set_in_pass(&mut self, _: bool) {}
        fn set_in_movers(&mut self, _: bool) {}
        fn set_current(&mut self, _: Option<usize>) {}
        fn clear_page_cache(&mut self) {} // in the first invocation (protection split), checked there
        fn head(&mut self) -> Option<usize> {
            self.walk += 1;
            let n = if self.walk == 1 { self.units[2].len() } else { self.units[self.walk].len() };
            (n > 0).then_some(0)
        }
        fn next(&mut self, u: usize) -> Option<usize> {
            let n = if self.walk == 1 { self.units[2].len() } else { self.units[self.walk].len() };
            (u + 1 < n).then_some(u + 1)
        }
        fn walk4_head(&mut self) -> Option<usize> {
            self.calls.push((0x999c8b, 0x992e10));
            self.walk = 4;
            (!self.units[4].is_empty()).then_some(0)
        }
        fn u8_at(&mut self, u: usize, o: u32) -> u8 {
            let p = self.piece(u).clone();
            match (self.walk, o) {
                (2, 0x3b) => if p.0.contains(&(0, 0x999160)) { 0 } else { 0x20 },
                (2, 0x39) => {
                    let timer = p.has(0x9997c5) || p.has(0x9997e4) || p.has(0x999833);
                    (if p.has(0x99979d) { 2 } else { 0 }) | (if timer { 4 } else { 0 })
                }
                (2, 0x3d) => if p.has(0x9997e4) { 0x10 } else if p.has(0x999833) { 0x20 } else { 0 },
                (2, 0x3a) => 0,
                (3, 0x38) => if p.has(0x9999cc) { 0 } else { 0x40 },
                (3, 0x3c) => 0,
                (3, 0x3a) => 0,
                (3, 0x3b) => if p.has(0x999c49) { 0 } else { 0x20 },
                (4, 0x42) => 0,
                (4, 0x3b) => if p.has(0x999fd0) { 0 } else { 0x20 },
                (4, 0x3e) => if p.has(0x999fc8) { 8 } else { 0 },
                (5, 0x39) => 0,
                other => panic!("field {other:x?} is not read there"),
            }
        }
        fn set_u8_at(&mut self, _: usize, _: u32, _: u8) {}
        fn i32_at(&mut self, u: usize, o: u32) -> i32 {
            let p = self.piece(u).clone();
            match (self.walk, o) {
                (2, 0x94) => if p.0.len() > 1 { 0 } else { 1 }, // only 0x980420: the time has not come
                (2, 0x90) => p.has(0x9997c5) as i32,
                (3, 0x11c) => 0,
                (4, 0x28) => {
                    assert!(!p.has(0x999cbd), "attachments are not in the trace");
                    0
                }
                other => panic!("field {other:x?} is not read there"),
            }
        }
        fn set_i32_at(&mut self, _: usize, _: u32, _: i32) {}
        fn link_object_i32(&mut self, _: usize, _: u32, _: u32) -> i32 {
            0
        }
        fn link_record_i32(&mut self, _: usize, _: u32, _: u32) -> i32 {
            0
        }
        fn actor(&mut self, u: usize) -> Option<usize> {
            if self.walk == 1 {
                return (u < self.actors_walk1).then_some(u);
            }
            self.piece(u).has(0x999ab4).then_some(u)
        }
        fn actor_flags(&mut self, a: usize) -> u8 {
            assert_eq!(self.walk, 3);
            (!self.piece(a).has(0x999c3c)) as u8
        }
        fn actor_keeps_position(&mut self, _: usize) -> bool {
            false // no decoder call in the trace (an entry is never made)
        }
        fn decode_point(&mut self, _: usize, at: DecodeAt) -> [i32; 2] {
            panic!("the point decoder ({at:?}) is not in the trace")
        }
        fn actor_tick(&mut self, _: usize) {
            self.calls.push((0x999686, 0xb3bf90));
        }
        fn game_time(&mut self) -> u32 {
            self.calls.push((0x999773, 0x980420));
            0
        }
        fn unit_update(&mut self, _: usize) {
            // 0x999160 entered inside the page, its tail call 0xaac220 returns to 0x99978d
            self.calls.extend([(0, 0x999160), (0x99978d, 0xaac220)]);
        }
        fn update_aa6ad0(&mut self, _: usize) {
            self.calls.push((0x99979d, 0xaa6ad0));
        }
        fn step_time(&mut self) -> i32 {
            self.calls.push((0x9997c5, 0xb17a60));
            0
        }
        fn owner_changed(&mut self, _: usize) {
            self.calls.push((0x9997e4, 0x99d170));
        }
        fn expire_9bca00(&mut self, _: usize) {
            self.calls.push((0x999833, 0x9bca00));
        }
        fn expire_992580(&mut self, _: usize) {
            self.calls.push((0x99983b, 0x992580));
        }
        fn before_movers(&mut self) {
            self.calls.extend([(0x999858, 0xb34290), (0x99985d, 0xb58a50)]);
        }
        fn actor_capacity(&mut self) -> usize {
            self.calls.push((0x999879, 0x280490));
            0
        }
        fn motion_input(&mut self, _: usize) -> [u8; 0x3c] {
            self.calls.push((0x999986, 0x9971e0));
            [0; 0x3c]
        }
        fn motion_99b020(&mut self, _: usize, _: &[u8; 0x3c]) {
            self.calls.push((0x9999cc, 0x99b020));
        }
        fn actor_update(&mut self, a: usize) {
            // actor vt + 8: the target is the actor class's method, from the unit's piece
            let target = self.piece(a).0.iter().find(|c| c.0 == 0x999ab4).map_or(0, |c| c.1);
            self.calls.push((0x999ab4, target));
        }
        fn actor_b7c7d0(&mut self, _: usize) {
            self.calls.push((0x999c3c, 0xb7c7d0));
        }
        fn actor_b3dd40(&mut self) {
            self.calls.push((0x999c41, 0xb3dd40));
        }
        fn mover(&mut self, _: usize) {
            self.calls.push((0x999c49, 0x996ac0));
        }
        fn before_grid(&mut self) {
            self.calls.extend([(0x999c75, 0xb9cf00), (0x999c81, 0x993a20), (0x999c86, 0xb855b0)]);
        }
        fn resolve_attachment(&mut self, _: usize) -> Option<usize> {
            unreachable!()
        }
        fn move_to(&mut self, _: usize, _: [i32; 2], _: i32) {
            unreachable!()
        }
        fn grid_move(&mut self, _: usize) {
            self.calls.push((0x999fa9, 0x9aa2c0));
        }
        fn grid_b76f60(&mut self, _: usize) {
            self.calls.push((0x999fc8, 0xb76f60));
        }
        fn grid_9b4510(&mut self, _: usize) {
            self.calls.push((0x999fd0, 0x9b4510));
        }
        fn link_1c0(&mut self, u: usize) -> bool {
            self.piece(u).has(0x999fe8)
        }
        fn grid_b9cbe0(&mut self, _: usize) {
            self.calls.push((0x999fe8, 0xb9cbe0));
        }
        fn actor_place(&mut self, _: usize, _: [i32; 2]) {
            unreachable!()
        }
        fn grid_crc(&mut self) -> u32 {
            self.walk = 5;
            assert_eq!(self.entries, 0);
            0
        }
        fn store_grid_sync(&mut self, _: u32) {
            self.calls.push((0x99a099, 0x986800));
        }
        fn relink(&mut self) {
            self.calls.push((0, 0x99a190));
        }
        fn free_actor_entries(&mut self) {
            self.calls.push((0x99a0b4, 0x280520));
        }
    }

    /// One traced pass replayed (panics on a mismatch). The first invocation (return address `0x9858e8`) holds only
    /// the page-cache memset before the protection's continuation; the second (`0x9e22e1`) the body.
    pub(crate) fn check_pass(run: &Run) {
        let own: Vec<Call> = run
            .own_calls(OWN)
            .into_iter()
            .filter(|c| c.call.0 != 0 || IN_PAGE.contains(&c.call.1))
            .map(|c| c.call)
            .collect();
        match run.caller {
            0x9858e8 => {
                assert_eq!(own, [(0x999593, 0x1a28750)], "the first part: the page-cache memset only");
                return;
            }
            0x9e22e1 => {}
            other => panic!("the pass called from {other:x}"),
        }
        let (units, actors_walk1) = pieces(&own);
        let mut r = Recorder { calls: Vec::new(), walk: 0, units, actors_walk1, entries: 0 };
        run_unit_pass(&mut r);
        crate::trace_fixture::assert_same_calls(&r.calls, &own);
    }

    #[test]
    fn pieces_split_the_walks() {
        let own = [(0x999686, 0xb3bf90), (0x999773, 0x980420), (0, 0x999160), (0x99978d, 0xaac220),
                   (0x999773, 0x980420), (0x999986, 0x9971e0), (0x999c49, 0x996ac0), (0x999fa9, 0x9aa2c0),
                   (0x999fd0, 0x9b4510), (0x999fa9, 0x9aa2c0)];
        let (units, walk1) = pieces(&own);
        assert_eq!((walk1, units[2].len(), units[3].len(), units[4].len()), (1, 2, 1, 2));
        assert_eq!(units[4][0].0, [(0x999fa9, 0x9aa2c0), (0x999fd0, 0x9b4510)]);
    }

    #[test]
    fn a_pass_in_the_trace_format() {
        let text = "call 7 1 999550 9e22e1 999686:b3bf90 999773:980420 0:999160 9991e4:b89670 99978d:aac220 \
                    999773:980420 999858:b34290 99985d:b58a50 999879:280490 999986:9971e0 9999cc:99b020 \
                    999ab4:b3dfb0 999c41:b3dd40 999c49:996ac0:R 999986:9971e0 999c49:996ac0 999c75:b9cf00 \
                    999c81:993a20 999c86:b855b0 999c8b:992e10 999fa9:9aa2c0:G 999fd0:9b4510 999fe8:b9cbe0 \
                    999fa9:9aa2c0:G 99a099:986800 0:99a190:R 99a0b4:280520\n\
                    call 7 0 999550 9858e8 999593:1a28750 0:9e2290:R:G 9e22e1:999593:R:G\n";
        for run in parse(text, None) {
            check_pass(&run);
        }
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
