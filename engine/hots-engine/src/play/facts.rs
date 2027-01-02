//! What a match keeps to itself, beside the .hsim stream: cooldowns, charges, buffs, order queues, level and experience of the
//! units of the players 1..10, read from the engine's memory after every loop and written only where the last record does not
//! already tell it. Nothing is changed and the .hsim stream stays as it is. PLAY_NO_FACTS=1 leaves the file out.
//!
//! OUT.hsim.facts: `HFACTS1\0`, then records, each a tag byte and its fields, all little-endian. A unit is its tag (as in the
//! .hsim records). Times are `CGameTime`, loops << 12 (16 loops a second); experience is fixed point, << 12.
//!
//!     0 LOOP     loop u32: what follows is the state after this loop, until the next LOOP
//!     1 ABILS    count u16, count x {length u8, name}: the ability catalog by link id (m_abilLink of the replay's commands)
//!     2 NAME     kind u8 (0 cooldown or charge link, 1 behavior), id u32, key hash u32, length u8, name
//!     3 GONE     tag u32: the unit is no longer there, with all that was told of it
//!     4 COOLDOWN tag u32, name u32, remaining i32, total i32, step i32
//!     5 CHARGE   tag u32, name u32, left i32 (to the next restored charge), used i32 (charges << 12), period i32, step i32,
//!                restoring u8
//!     6 BUFF     tag u32, serial u32, name u32, stacks u16, stacks on u16, caster's player u8, duration i32 (0: no end),
//!                remaining i32, step i32 (duration, remaining, caster: of the stack that lasts longest)
//!     7 END      tag u32, serial u32: the buff of this serial is gone
//!     8 ORDERS   tag u32, count u8, count x {ability u16, command u8, flags u16 (0x10 a point, 0x20 a unit),
//!                target tag u32, x i32, y i32 (cells << 12)}: the queue, the running order first. A target unit's place is
//!                the one at the loop of the record, its later moves are not told
//!     9 LEVEL    tag u32, level u16, experience i32: what UnitLevel answers, the unit's first veterancy behavior (a hero's
//!                is its team's)
//!
//! A counting value (remaining, left) `v` with step `s`, told at loop `L0`, is at loop `L`: `v` when `v <= 0`, else
//! `max(v - s * (L - L0), 0)`. A record follows in the loop where the engine's value is not that.
//!
//! Sources: cooldown list `unit+8 -> +8` (0xb77a40, 0xb25530, 0xb25940: entry +8 next, +0x10 link, +0x18 remaining, +0x1c
//! total); charge list `unit+8 -> +0` (0xb776e0, 0xb23740: +0x18, +0x1c, +0x24, +0x28); the link is an engine string (+0x10 its
//! hash, 0x2d2fa0; +0x18 the text); behaviors `unit+0x148 +0x18` (0xb9c050, 0xb9c140: nodes of 8, count +0x48), class by the
//! object (vt +0x140), a buff's stacks ring `+0xc0` (0xc10e70, 0xc11500: stack +0x20 duration, +0x38 remaining, +0x4c
//! caster's player, +0x4e removed; counts +0xf2, +0xf4 of the behavior); orders `unit+0x130` (0x2054380 UnitOrder: order data
//! at +0x30; 0x20ae5a0, 0x20ae600 its flags and target; the target's place by 0x63e130); level `0x2053b60` (veterancy +0xd0),
//! experience `0x205c660` (+0xcc). Catalogs `[0x3388b18]`: +8 abilities, +0x70 behaviors.
use crate::rt::*;
use std::collections::HashMap;
use std::io::{Seek, SeekFrom, Write};

const BUFF: u32 = 3;
const VETERANCY: u32 = 12;
const TARGET_PLACE: u32 = 0x63e130;

/// A value that counts down, as the reader works it out.
#[derive(Clone, Copy)]
struct Count { value: i32, step: i32, at: u32, last: i32 }
impl Count {
    fn told(&self, now: u32) -> i32 {
        if self.value <= 0 { return self.value }
        (self.value as i64 - self.step as i64 * (now - self.at) as i64).max(0) as i32
    }
    /// The step of a new record: what the value went down by in this loop, or one loop's time.
    fn step_of(old: Option<&Count>, value: i32) -> i32 {
        match old {
            Some(o) if o.last >= value && o.last - value <= 0x20000 => o.last - value,
            _ => if value > 0 { 0x1000 } else { 0 },
        }
    }
}

#[derive(Clone)]
struct Cooldown { total: i32, count: Count }
#[derive(Clone)]
struct Charge { used: i32, period: i32, restoring: u8, count: Count }
/// `place`: which one of the unit's list.
#[derive(Clone)]
struct Buff { place: usize, serial: u32, name: u32, stacks: u16, on: u16, caster: u8, duration: i32, count: Count, seen: u32 }
#[derive(Clone, Copy)]
struct Order { ability: u16, command: u8, flags: u16, target: u32, x: i32, y: i32 }
#[derive(Clone, Default)]
struct Unit { cooldowns: HashMap<u32, Cooldown>, charges: HashMap<u32, Charge>, buffs: HashMap<u64, Buff>, orders: Vec<Order>, level: (u16, i32), seen: u32 }

struct Facts { out: std::io::BufWriter<std::fs::File>, units: HashMap<u32, Unit>, classes: HashMap<u64, u32>, links: HashMap<(u64, u32), u32>, texts: HashMap<(u32, Vec<u8>), u32>, behaviors: HashMap<u16, u32>, names: u32, serial: u32 }
static mut FACTS: Option<Option<Facts>> = None;

/// The catalog link `id` of the family whose catalog lies at `[manager + at]`; 0 when there is none.
pub unsafe fn link(at: u64, id: u32) -> u64 {
    let catalog = r64(r64(img(0x3388b18)) + at);
    if catalog == 0 || id >= r32(catalog + 0x90) { 0 } else { r64(r64(catalog + 0xa0) + 8 * id as u64) }
}
pub unsafe fn name_of(link: u64) -> &'static [u8] {
    if link == 0 { return b"" }
    std::slice::from_raw_parts(r64(link + 8) as *const u8, (r32(link + 0x10) as usize).min(255))
}
/// An engine string at `at`: its length in the upper 30 bits, where the text is kept, then the text or its address.
unsafe fn string(at: u64) -> &'static [u8] {
    let (length, kept) = (r32(at) >> 2, r32(at + 4));
    let text = if kept & 2 != 0 { r64(at + 8) } else { at + 8 };
    std::slice::from_raw_parts(text as *const u8, (length as usize).min(255))
}

pub unsafe fn after(out: &str, now: u32) {
    let facts = (*std::ptr::addr_of_mut!(FACTS)).get_or_insert_with(|| {
        if std::env::var_os("PLAY_NO_FACTS").is_some() { return None }
        Some(Facts::create(&format!("{out}.facts")).expect("the facts of the match"))
    });
    if let Some(f) = facts { f.frame(now).expect("the facts of the match") }
}

/// The match is over: its file is complete, and the next `after` begins the file of the next match.
pub unsafe fn finish() { *std::ptr::addr_of_mut!(FACTS) = None }

/// Before a branch is made, and in the branch: a file of its own, that begins with what has been written (branch.rs).
pub unsafe fn written_down() { if let Some(Some(f)) = (*std::ptr::addr_of_mut!(FACTS)).as_mut() { let _ = f.out.flush(); } }
pub unsafe fn branch(before: &str, name: &str) {
    let Some(Some(f)) = (*std::ptr::addr_of_mut!(FACTS)).as_mut() else { return };
    f.out = std::io::BufWriter::with_capacity(1 << 20, super::branch::goes_on(&format!("{before}.facts"), &format!("{name}.facts")).expect("the facts of a branch"));
}

/// What is known at a loop, for a match that goes back to it (rewind.rs).
#[derive(Clone)]
pub struct Kept { end: u64, units: HashMap<u32, Unit>, texts: HashMap<(u32, Vec<u8>), u32>, behaviors: HashMap<u16, u32>, names: u32, serial: u32 }
pub unsafe fn keep() -> Option<Kept> {
    let f = (*std::ptr::addr_of_mut!(FACTS)).as_mut()?.as_mut()?;
    let end = f.out.stream_position().expect("the facts of the match");
    Some(Kept { end, units: f.units.clone(), texts: f.texts.clone(), behaviors: f.behaviors.clone(), names: f.names, serial: f.serial })
}
/// The engine is at that loop again; its objects lie elsewhere, in the same order.
pub unsafe fn back(kept: Kept) -> std::io::Result<()> {
    let Some(f) = (*std::ptr::addr_of_mut!(FACTS)).as_mut().and_then(|f| f.as_mut()) else { return Ok(()) };
    f.out.flush()?;
    f.out.get_ref().set_len(kept.end)?;
    f.out.seek(SeekFrom::Start(kept.end))?;
    (f.units, f.texts, f.behaviors, f.names, f.serial) = (kept.units, kept.texts, kept.behaviors, kept.names, kept.serial);
    f.links.clear();
    let mut units = std::mem::take(&mut f.units);
    let (mut index, mut n) = (r16(img(0x2f3d470)), 0);
    while index != 0xffff && n < 4096 {
        let u = super::unit(index);
        (index, n) = (r16(u + 0x14), n + 1);
        let Some(unit) = units.get_mut(&r32(u + 0x10)) else { continue };
        let lie: Vec<u64> = f.objects(r64(u + 0x148 + 0x18)).into_iter().filter(|b| b.1 == BUFF).map(|b| b.0).collect();
        unit.buffs = std::mem::take(&mut unit.buffs).into_values().map(|b| (lie.get(b.place).copied().unwrap_or(b.place as u64), b)).collect();
    }
    f.units = units;
    Ok(())
}

impl Facts {
    unsafe fn objects(&mut self, list: u64) -> Vec<(u64, u32)> { objects(&mut self.classes, list) }
    unsafe fn create(path: &str) -> std::io::Result<Facts> {
        let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(path)?);
        out.write_all(b"HFACTS1\0")?;
        let catalog = r64(r64(img(0x3388b18)) + 8);
        let n = r32(catalog + 0x90).min(0xffff);
        out.write_all(&[1])?;
        out.write_all(&(n as u16).to_le_bytes())?;
        for id in 0..n {
            let name = name_of(link(8, id));
            out.write_all(&[name.len() as u8])?;
            out.write_all(name)?;
        }
        Ok(Facts { out, units: HashMap::new(), classes: HashMap::new(), links: HashMap::new(), texts: HashMap::new(), behaviors: HashMap::new(), names: 0, serial: 0 })
    }

    fn name(&mut self, kind: u8, hash: u32, text: &[u8]) -> std::io::Result<u32> {
        let id = self.names;
        self.names += 1;
        self.out.write_all(&[2, kind])?;
        self.out.write_all(&id.to_le_bytes())?;
        self.out.write_all(&hash.to_le_bytes())?;
        self.out.write_all(&[text.len() as u8])?;
        self.out.write_all(text)?;
        Ok(id)
    }
    unsafe fn cost(&mut self, link: u64) -> std::io::Result<u32> {
        let hash = r32(link + 0x10);
        if let Some(id) = self.links.get(&(link, hash)) { return Ok(*id) }
        let text = string(link + 0x18);
        let id = match self.texts.get(&(hash, text.to_vec())) { Some(id) => *id, None => self.name(0, hash, text)? };
        self.texts.insert((hash, text.to_vec()), id);
        self.links.insert((link, hash), id);
        Ok(id)
    }
    unsafe fn behavior(&mut self, id: u16) -> std::io::Result<u32> {
        if let Some(n) = self.behaviors.get(&id) { return Ok(*n) }
        let n = self.name(1, 0, name_of(link(0x70, id as u32)))?;
        self.behaviors.insert(id, n);
        Ok(n)
    }
    fn words(&mut self, tag: u8, unit: u32, words: &[u32]) -> std::io::Result<()> {
        self.out.write_all(&[tag])?;
        self.out.write_all(&unit.to_le_bytes())?;
        for w in words { self.out.write_all(&w.to_le_bytes())? }
        Ok(())
    }

    unsafe fn frame(&mut self, now: u32) -> std::io::Result<()> {
        self.out.write_all(&[0])?;
        self.out.write_all(&now.to_le_bytes())?;
        let mut units = std::mem::take(&mut self.units);
        let (mut index, mut n) = (r16(img(0x2f3d470)), 0);
        while index != 0xffff && n < 4096 {
            let u = super::unit(index);
            index = r16(u + 0x14);
            n += 1;
            if !(1..=10).contains(&r8(u + 0x44)) { continue }
            let tag = r32(u + 0x10);
            let unit = units.entry(tag).or_default();
            unit.seen = now;
            let store = r64(u + 8);
            if store != 0 {
                self.charges(tag, unit, r64(store), now)?;
                self.cooldowns(tag, unit, r64(store + 8), now)?;
            }
            self.behaviors(tag, unit, r64(u + 0x148 + 0x18), now)?;
            self.orders(tag, unit, u)?;
        }
        let mut gone: Vec<u32> = units.iter().filter(|(_, u)| u.seen != now).map(|(t, _)| *t).collect();
        gone.sort_unstable();
        for tag in gone { units.remove(&tag); self.words(3, tag, &[])? }
        self.units = units;
        self.out.flush()
    }

    unsafe fn cooldowns(&mut self, tag: u32, unit: &mut Unit, head: u64, now: u32) -> std::io::Result<()> {
        for entry in entries(head) {
            let link = r64(entry + 0x10);
            if link == 0 { continue }
            let name = self.cost(link)?;
            let (remaining, total) = (i32r(entry + 0x18), i32r(entry + 0x1c));
            if let Some(c) = unit.cooldowns.get_mut(&name) {
                if c.total == total && c.count.told(now) == remaining { c.count.last = remaining; continue }
            }
            let step = Count::step_of(unit.cooldowns.get(&name).map(|c| &c.count), remaining);
            unit.cooldowns.insert(name, Cooldown { total, count: Count { value: remaining, step, at: now, last: remaining } });
            self.words(4, tag, &[name, remaining as u32, total as u32, step as u32])?;
        }
        Ok(())
    }

    unsafe fn charges(&mut self, tag: u32, unit: &mut Unit, head: u64, now: u32) -> std::io::Result<()> {
        for entry in entries(head) {
            let link = r64(entry + 0x10);
            if link == 0 { continue }
            let name = self.cost(link)?;
            let (left, used, period, restoring) = (i32r(entry + 0x18), i32r(entry + 0x1c), i32r(entry + 0x24), r32(entry + 0x28).min(255) as u8);
            if let Some(c) = unit.charges.get_mut(&name) {
                if c.used == used && c.period == period && c.restoring == restoring && c.count.told(now) == left { c.count.last = left; continue }
            }
            let step = Count::step_of(unit.charges.get(&name).map(|c| &c.count), left);
            unit.charges.insert(name, Charge { used, period, restoring, count: Count { value: left, step, at: now, last: left } });
            self.words(5, tag, &[name, left as u32, used as u32, period as u32, step as u32])?;
            self.out.write_all(&[restoring])?;
        }
        Ok(())
    }

    /// The buffs of the behavior list; the first veterancy behavior gives the level.
    unsafe fn behaviors(&mut self, tag: u32, unit: &mut Unit, list: u64, now: u32) -> std::io::Result<()> {
        let (mut level, mut ended, mut place) = (None, Vec::new(), 0);
        for (b, class) in self.objects(list) {
            if class == VETERANCY && level.is_none() { level = Some(((i32r(b + 0xd0) + 1) as u16, i32r(b + 0xcc))) }
            if class != BUFF { continue }
            place += 1;
            let chunk = r64(b + 0x70) & !0x1f;
            let Some((endless, remaining, duration, caster)) = longest(b) else { continue };
            let (duration, remaining) = if endless { (0, 0) } else { (duration, remaining) };
            let name = self.behavior(r16(chunk + 2))?;
            let (stacks, on) = (r16(b + 0xf2), r16(b + 0xf4));
            if let Some(x) = unit.buffs.get_mut(&b).filter(|x| x.name == name) {
                (x.seen, x.place) = (now, place - 1);
                if x.stacks == stacks && x.on == on && x.caster == caster && x.duration == duration && x.count.told(now) == remaining { x.count.last = remaining; continue }
            }
            let old = unit.buffs.get(&b).filter(|x| x.name == name);
            let serial = old.map_or_else(|| { self.serial += 1; self.serial }, |x| x.serial);
            let step = if duration == 0 { 0 } else { Count::step_of(old.map(|x| &x.count), remaining) };
            if let Some(x) = unit.buffs.insert(b, Buff { place: place - 1, serial, name, stacks, on, caster, duration, count: Count { value: remaining, step, at: now, last: remaining }, seen: now }) {
                if x.serial != serial { ended.push(x.serial) }
            }
            self.words(6, tag, &[serial, name])?;
            self.out.write_all(&stacks.to_le_bytes())?;
            self.out.write_all(&on.to_le_bytes())?;
            self.out.write_all(&[caster])?;
            for w in [duration, remaining, step] { self.out.write_all(&w.to_le_bytes())? }
        }
        // the ends of a loop in the order of the serials: neither the map's order nor where the objects lie may show
        unit.buffs.retain(|_, b| b.seen == now || { ended.push(b.serial); false });
        ended.sort_unstable();
        for serial in ended { self.words(7, tag, &[serial])? }
        if let Some((l, xp)) = level.filter(|l| *l != unit.level) {
            unit.level = (l, xp);
            self.words(9, tag, &[])?;
            self.out.write_all(&l.to_le_bytes())?;
            self.out.write_all(&xp.to_le_bytes())?;
        }
        Ok(())
    }

    unsafe fn orders(&mut self, tag: u32, unit: &mut Unit, u: u64) -> std::io::Result<()> {
        let queue = r64(u + 0x130);
        let mut node = if queue == 0 { 0 } else { r64(queue) & !1 };
        let mut orders = Vec::new();
        while node != 0 && orders.len() < 64 {
            let order = node - 8;
            let ability = r64(order + 0x30);
            let flags = r16(order + 0x60);
            let (mut target, mut x, mut y) = (0, 0, 0);
            if flags & 0x30 != 0 {
                let sp = SP;
                SP = (SP - 0x200) & !15;
                let at = SP + 0x100;
                w64(at, 0);
                super::call(Target::Rva(TARGET_PLACE), &[order + 0x40, at]);
                (x, y) = (i32r(at), i32r(at + 4));
                SP = sp;
                if flags & 0x20 != 0 { target = r32(order + 0x40) }
            }
            orders.push(Order { ability: if ability == 0 { 0xffff } else { r16(ability + 0x40) }, command: r8(order + 0x38), flags, target, x, y });
            if r64(node) & 1 != 0 { break }
            node = r64(node);
        }
        // a target unit moves: its order is the same one
        let same = orders.len() == unit.orders.len() && orders.iter().zip(&unit.orders).all(|(a, b)|
            (a.ability, a.command, a.flags, a.target) == (b.ability, b.command, b.flags, b.target) && (a.flags & 0x20 != 0 || (a.x, a.y) == (b.x, b.y)));
        if same { return Ok(()) }
        self.words(8, tag, &[])?;
        self.out.write_all(&[orders.len() as u8])?;
        for o in &orders {
            self.out.write_all(&o.ability.to_le_bytes())?;
            self.out.write_all(&[o.command])?;
            self.out.write_all(&o.flags.to_le_bytes())?;
            for w in [o.target as i32, o.x, o.y] { self.out.write_all(&w.to_le_bytes())? }
        }
        unit.orders = orders;
        Ok(())
    }
}

/// The behaviors of a unit's list with their classes, in the list's order.
unsafe fn objects(classes: &mut HashMap<u64, u32>, list: u64) -> Vec<(u64, u32)> {
    let (mut node, mut nodes, mut all) = (if list == 0 { 0 } else { r64(list) & !1 }, 0, Vec::new());
    while node != 0 && nodes < 512 {
        for i in 0..r8(node + 0x48).min(8) as u64 {
            let b = r64(node + 8 + 8 * i);
            if b == 0 || r8(b + 0x78) & 1 != 0 || r64(b + 0x70) & !0x1f == 0 { continue }
            // the class is the object's: asked once for every table of virtual functions (vt +0x140)
            let table = r64(b);
            let class = match classes.get(&table) {
                Some(c) => *c,
                None => { let c = super::call(Target::Address(r64(table + 0x140)), &[b]) as u32; classes.insert(table, c); c }
            };
            all.push((b, class));
        }
        if r64(node) & 1 != 0 { break }
        node = r64(node);
        nodes += 1;
    }
    all
}
/// The stack of a buff that lasts longest; one without an end lasts longer than all: is it without one, what is left, the whole, the caster's player.
unsafe fn longest(b: u64) -> Option<(bool, i32, i32, u8)> {
    let head = b + 0xc0;
    let (mut at, mut k, mut best) = (r64(head), 0, None::<(bool, i32, i32, u8)>);
    while at != head && at != 0 && k < 4096 {
        let stack = at - 0x10;
        if r8(stack + 0x4e) == 0 {
            let (duration, remaining) = (i32r(stack + 0x20), i32r(stack + 0x38));
            let this = (duration <= 0, remaining, duration, r8(stack + 0x4c));
            if best.is_none_or(|b| (this.0, this.1) > (b.0, b.1)) { best = Some(this) }
        }
        at = r64(at);
        k += 1;
    }
    best
}
/// The buffs upon a unit (its address): name, the caster's player, without an end.
pub unsafe fn buffs_of(unit: u64) -> Vec<(String, u8, bool)> {
    let text = |b: u64| String::from_utf8_lossy(name_of(link(0x70, r16((r64(b + 0x70) & !0x1f) + 2) as u32))).into_owned();
    objects(&mut HashMap::new(), r64(unit + 0x148 + 0x18)).into_iter().filter(|(_, class)| *class == BUFF)
        .filter_map(|(b, _)| longest(b).map(|(endless, _, _, by)| (text(b), by, endless))).collect()
}
/// The links a unit has cooldowns of, and those it has charges of.
pub unsafe fn links_of(unit: u64) -> (Vec<String>, Vec<String>) {
    let store = r64(unit + 8);
    if store == 0 { return Default::default() }
    let all = |head: u64| entries(head).map(|entry| r64(entry + 0x10)).filter(|link| *link != 0).map(|link| String::from_utf8_lossy(string(link + 0x18)).into_owned()).collect();
    (all(r64(store + 8)), all(r64(store)))
}

/// How long the cooldown with this link is from its beginning on, in seconds; 0: there is none.
pub unsafe fn whole_of(unit: u64, link: &str) -> f32 {
    let store = r64(unit + 8);
    if store == 0 { return 0.0 }
    let is = |entry: &u64| { let own = r64(entry + 0x10); own != 0 && string(own + 0x18) == link.as_bytes() };
    entries(r64(store + 8)).find(is).map_or(0.0, |entry| i32r(entry + 0x1c) as f32 / 65536.0)
}

/// The entries of a cooldown or charge list (head: +8 the oldest), as 0xb77a40 walks them.
unsafe fn entries(head: u64) -> impl Iterator<Item = u64> {
    let mut next = if head == 0 { 0 } else { r64(head + 8) };
    let mut left = 256;
    std::iter::from_fn(move || {
        // bit 0: the end; bit 1: a mark to step over (0x989840)
        while next & 3 != 0 {
            if next & 1 != 0 { return None }
            next = r64((next & !3) + 8);
        }
        if next == 0 || left == 0 { return None }
        left -= 1;
        let entry = next;
        next = r64(entry + 8);
        Some(entry)
    })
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
