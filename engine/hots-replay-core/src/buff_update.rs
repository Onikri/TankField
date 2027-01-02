//! A `CBehaviorBuff`'s virtual `+0x130` (Base98785): `0xc1c7a0(behavior)` ([`buff_update`]), called by the unit's
//! behaviors pass ([`crate::unit_behaviors`], `0xa5a570`) when the behavior's time `+0x18` has come. It walks the
//! behavior's stacks (a ring list at `+0xc0` of counted nodes, `+0xf2` of them): each stack's effect `+0x278` by its
//! period (`+0x2c`, reset from the record's `+0x14`, at most the record's `+0x18` times, counted in `+0x30`), the
//! `+0x1888` part (`0x828fd0` .. `0x99eb50`), and its end when its time `+0x28` (with the added time of
//! `0xaaba60`/`0xc10dd0` when the behavior's `+0x78` bit 5 is set) runs out: the effect `+0x2b0` and
//! [`crate::buff_stack_end`] (`0xc1b620(behavior, stack - 0x10, 0, 0, 2)`).
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xc1c7a0..0xc1cd23`).

/// The clock of a stack without a unit (`[0x2f72968]`) and of a unit with `+0x3b` bit 5 (`0x2f3d450`).
pub const CLOCK_NONE: u32 = 0x2f72968;
pub const CLOCK_SHARED: u32 = 0x2f3d450;
/// The functions `0xc10dd0` is given with the added time (image addresses).
pub const ADD_FIRST: u32 = 0xaac060;
pub const ADD_SECOND: u32 = 0xaaa720;
/// An unset bound of the added time (the object's `+0x25c`, `+0x260`).
pub const UNSET: u32 = 0xffff_0000;

/// A stack's periodic countdown. The effect receives the previous count.
/// 0xc1c7a0 adds one period to the signed remainder and fires at most once.
pub fn period_after_step(remaining: i32, step: i32) -> i32 {
    remaining.wrapping_sub(step)
}

pub fn reset_period(remainder: i32, period: i32) -> i32 {
    period.wrapping_add(remainder)
}

/// The engine calls.
pub trait UpdateHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x16046d0(object)`: a catalog object whose count dropped to 0.
    fn f16046d0(&mut self, object: u64);
    /// `0xa9c210(behavior)`, `0xc1bb60(behavior)`, `0xc16020(behavior)`.
    fn fa9c210(&mut self, behavior: u64);
    fn fc1bb60(&mut self, behavior: u64);
    fn fc16020(&mut self, behavior: u64);
    /// `0xc13f80(behavior, flag)`, `0x959fb0(behavior, 0)`.
    fn fc13f80(&mut self, behavior: u64, flag: u8);
    fn f959fb0(&mut self, behavior: u64, n: u32);
    /// `0x201da10(&handle, &level)`.
    fn f201da10(&mut self, handle_at: u64, level_at: u64);
    /// `0x63d630(&id)`: a unit (0 = none).
    fn f63d630(&mut self, at: u64) -> u64;
    /// `0xb17a60(&clock, &out)`: the step's time; the address of the result.
    fn fb17a60(&mut self, clock: u64, out: u64) -> u64;
    /// `0xa96180(behavior, &out, link, &ctx, value)` ([`crate::behavior_effect`]).
    fn fa96180(&mut self, behavior: u64, out: u64, link: u64, ctx_at: u64, value: u16);
    /// `0x828fd0(ctx & ~1, at)`, `0x8298c0(id)`, `0xa23e80(x, value)`, `0x99eb50(y, player bit)`.
    fn f828fd0(&mut self, ctx: u64, at: u64) -> u64;
    fn f8298c0(&mut self, id: u32) -> u32;
    fn fa23e80(&mut self, x: u64, value: u32) -> u64;
    fn f99eb50(&mut self, y: u64, bit: u32);
    /// `0xaaba60(unit, &out)`: the address of a value.
    fn faaba60(&mut self, unit: u64, out: u64) -> u64;
    /// `0xc10dd0(&{&added}, unit, at, &{function, 0})`.
    fn fc10dd0(&mut self, added_at: u64, unit: u64, at: u64, function: u64);
    /// `0xb22ae0(at)`.
    fn fb22ae0(&mut self, at: u64);
    /// `0xc1b620(behavior, stack, mode, effects, kind)` ([`crate::buff_stack_end`]).
    fn fc1b620(&mut self, behavior: u64, stack: u64, mode: u32, effects: u8, kind: u32);
    /// `[[object]](object, 1)`: a node whose count (`+8`) dropped to 0.
    fn destroy(&mut self, object: u64);
}

fn catalog_record<H: UpdateHost>(h: &mut H, handle: u64) -> u64 {
    let records = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(records + (handle & 0x1f) * 8)
}

/// A catalog handle released: `[object + 0x78] -= 0x100`, `0x16046d0(object)` at 0.
fn release_handle<H: UpdateHost>(h: &mut H, handle: u64) {
    if handle >= 0x20 {
        let object = handle & !0x1f;
        let v = h.read_u32(object + 0x78).wrapping_sub(0x100);
        h.write_u32(object + 0x78, v);
        if v == 0 {
            h.f16046d0(object);
        }
    }
}

/// A list node's count (`node - 8`) raised / lowered (destroyed at 0, the object at `node - 0x10`).
fn hold<H: UpdateHost>(h: &mut H, node: u64) {
    let v = h.read_u32(node - 8);
    h.write_u32(node - 8, v.wrapping_add(1));
}
fn drop_node<H: UpdateHost>(h: &mut H, node: u64) {
    let object = node - 0x10;
    let v = h.read_u32(object + 8).wrapping_sub(1);
    h.write_u32(object + 8, v);
    if v == 0 {
        h.destroy(object);
    }
}

/// The added time clamped to the object's `+0x25c` (low) and `+0x260` (high) when set (the low bound first).
pub fn clamp_added(added: i32, low: u32, high: u32) -> i32 {
    match (low != UNSET, high != UNSET) {
        (true, true) => {
            if added < low as i32 { low as i32 } else if (high as i32) < added { high as i32 } else { added }
        }
        (true, false) => added.max(low as i32),
        (false, true) => if added >= high as i32 { high as i32 } else { added },
        (false, false) => added,
    }
}

/// One stack (the node pointer): see the module.
fn stack_update<H: UpdateHost>(h: &mut H, behavior: u64, stack: u64) {
    let handle_at = h.local(8);
    let full = h.read_u64(behavior + 0x70);
    let low = full & 0x1f;
    h.write_u64(handle_at, low);
    let kind = h.read_u8(stack + 0x3f);
    if full ^ low != 0 {
        let handle = (full & !0x1f) | low;
        h.write_u64(handle_at, handle);
        if handle >= 0x20 {
            let count = (handle & !0x1f) + 0x78;
            let v = h.read_u32(count);
            h.write_u32(count, v.wrapping_add(0x100));
        }
    }
    h.f201da10(handle_at, stack + 0x3c);
    let handle = h.read_u64(handle_at);
    let object = handle & !0x1f;
    if object == 0 {
        return;
    }
    let unit = h.f63d630(stack + 0x20);
    let clock_of = if unit == 0 {
        h.global(CLOCK_NONE)
    } else if h.read_u8(unit + 0x3b) & 0x20 != 0 {
        h.global(CLOCK_SHARED)
    } else {
        unit + 0x294
    };
    let clock = h.local(8);
    let v = h.read_u32(clock_of);
    h.write_u32(clock, v);
    let v = h.read_u8(clock_of + 4);
    h.write_u8(clock + 4, v);
    let go_on = if kind != 0 {
        kind == 1 && (h.read_u32(object + 0x200) >> 8) & 1 != 0
    } else {
        if (h.read_u8(behavior + 0x78) as i8) < 0 {
            let record = catalog_record(h, handle);
            let limit = h.read_u32(record + 0x18);
            if limit == u32::MAX || h.read_u32(stack + 0x30) < limit {
                let tmp = h.local(4);
                let at = h.fb17a60(clock, tmp);
                let left = period_after_step(h.read_u32(stack + 0x2c) as i32, h.read_u32(at) as i32);
                h.write_u32(stack + 0x2c, left as u32);
                if left <= 0 {
                    let handle = h.read_u64(handle_at);
                    let record = catalog_record(h, handle);
                    let period = h.read_u32(record + 0x14) as i32;
                    let next = reset_period(left, period);
                    h.write_u32(stack + 0x2c, next as u32);
                    let n = h.read_u32(stack + 0x30);
                    h.write_u32(stack + 0x30, n.wrapping_add(1));
                    let out = h.local(0x20);
                    h.fa96180(behavior, out, (handle & !0x1f) + 0x278, stack + 0x18, n as u16);
                }
            }
        }
        let handle = h.read_u64(handle_at);
        let record = catalog_record(h, handle);
        if h.read_u32(record + 0x1890) != u32::MAX {
            let ctx = h.read_u64(stack + 0x18) & !1;
            let x = h.f828fd0(ctx, record + 0x1888);
            if x != 0 {
                let id = h.read_u32(record + 0x1890);
                let value = h.f8298c0(id);
                let y = h.fa23e80(x, value);
                if y != 0 {
                    let unit = h.read_u64(behavior + 0x38);
                    let player = h.read_u8(unit + 0x44);
                    h.f99eb50(y, 1u32.wrapping_shl(player as u32));
                }
            }
        }
        true
    };
    let handle = h.read_u64(handle_at);
    if go_on && h.read_u32(stack + 0x10) as i32 > 0 {
        let added_at = h.local(4);
        h.write_u32(added_at, 0);
        if h.read_u8(behavior + 0x78) & 0x20 != 0 {
            let object = handle & !0x1f;
            let scale = h.read_u32(object + 0x238) as i32 as i64;
            let unit = h.read_u64(behavior + 0x38);
            let tmp = h.local(4);
            let at = h.faaba60(unit, tmp);
            let base = h.read_u32(at) as i32 as i64;
            h.write_u32(added_at, ((base * scale) >> 12) as i32 as u32);
            let first = h.global(ADD_FIRST);
            h.fc10dd0(added_at, unit, object + 0x23c, first);
            let second = h.global(ADD_SECOND);
            let unit = h.read_u64(behavior + 0x38);
            h.fc10dd0(added_at, unit, object + 0x248, second);
            let low = h.read_u32(object + 0x25c);
            let high = h.read_u32(object + 0x260);
            let added = clamp_added(h.read_u32(added_at) as i32, low, high);
            h.write_u32(added_at, added as u32);
        }
        let tmp = h.local(4);
        let at = h.fb17a60(clock, tmp);
        let left = h.read_u32(stack + 0x28).wrapping_sub(h.read_u32(at));
        h.write_u32(stack + 0x28, left);
        if (left.wrapping_add(h.read_u32(added_at))) as i32 <= 0 {
            if h.read_u8(behavior + 0x79) & 1 != 0 {
                h.fb22ae0(stack + 0x24);
            }
            let out = h.local(0x20);
            h.fa96180(behavior, out, (handle & !0x1f) + 0x2b0, stack + 0x18, 0);
            h.fc1b620(behavior, stack - 0x10, 0, 0, 2);
        }
    }
    let handle = h.read_u64(handle_at);
    release_handle(h, handle);
}

/// `0xc1c7a0(behavior)`: `+0x79 |= 0x10`, `0xa9c210`, `0xc1bb60`; each stack of the ring list at `+0xc0` (as many as
/// `+0xf2`, the nodes counted while visited) updated; then `0xc13f80(behavior, +0xf4 != 0)`, `0xc16020`,
/// `0x959fb0(behavior, 0)`, `+0x79 &= !0x10`.
pub fn buff_update<H: UpdateHost>(h: &mut H, behavior: u64) {
    let flags = h.read_u8(behavior + 0x79);
    h.write_u8(behavior + 0x79, flags | 0x10);
    h.fa9c210(behavior);
    h.fc1bb60(behavior);
    let head = behavior + 0xc0;
    let first = h.read_u64(head);
    let mut left = if first != head { h.read_u16(behavior + 0xf2) as u64 } else { 0 };
    if left != 0 {
        hold(h, first);
        // the first node is held again for the whole walk
        hold(h, first);
        let mut node = first;
        loop {
            stack_update(h, behavior, node);
            let old = node;
            node = h.read_u64(node);
            if node == head {
                left = 0;
            } else {
                left -= 1;
                if left != 0 {
                    hold(h, node);
                }
            }
            drop_node(h, old);
            if left == 0 {
                break;
            }
        }
        drop_node(h, first);
    }
    let count = h.read_u16(behavior + 0xf4);
    h.fc13f80(behavior, (count != 0) as u8);
    h.fc16020(behavior);
    h.f959fb0(behavior, 0);
    let flags = h.read_u8(behavior + 0x79);
    h.write_u8(behavior + 0x79, flags & 0xef);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const BEHAVIOR: u64 = 0x10_0000;
    const NODES: u64 = 0x30_0000;
    const OBJECT: u64 = 0x7000_0000;
    const TIME: u64 = 0x9000;
    /// The sites that end one stack's calls (the next stack's level, the tail).
    const STACK_START: u32 = 0xc1c8b5;
    const TAIL: u32 = 0xc1cd01;

    struct Updates {
        r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
        stacks: u64,
    }

    impl Updates {
        /// The current stack's calls (from the recorder's position to the next stack or the tail) have `site`.
        fn ahead(&self, site: u32) -> bool {
            let rest = self.r.traced.get(self.r.calls.len()..).unwrap_or(&[]);
            rest.iter().take_while(|c| c.0 != STACK_START && c.0 != TAIL).any(|c| c.0 == site)
        }
        fn value(&self, at: u64) -> u64 {
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            match at {
                a if a == BEHAVIOR + 0xc0 => if self.stacks == 0 { BEHAVIOR + 0xc0 } else { NODES },
                a if a == BEHAVIOR + 0xf2 => self.stacks,
                // a stack's next node, the last back to the head
                a if a >= NODES && a < NODES + 0x1000 * 0x100 && (a - NODES) % 0x1000 == 0 => {
                    let i = (a - NODES) / 0x1000;
                    if i + 1 < self.stacks { a + 0x1000 } else { BEHAVIOR + 0xc0 }
                }
                // node counts
                a if a + 8 >= NODES && a + 8 < NODES + 0x1000 * 0x100 && (a + 8 - NODES) % 0x1000 == 0 => 5,
                // the catalog record (at 0): the count limit -1, the +0x1888 part only when its calls follow
                0x18 => u32::MAX as u64,
                0x1890 => if self.ahead(0xc1c9ee) { 1 } else { u32::MAX as u64 },
                a if a == OBJECT + 0x25c || a == OBJECT + 0x260 => UNSET as u64,
                // released to 0 when the stack's calls end with 0x16046d0
                a if a == OBJECT + 0x78 => if self.ahead(0xc1cc59) { 0x100 } else { 0x200 },
                TIME => 1,
                _ => 0,
            }
        }
        /// The node of the stack being updated (by the 0x201da10 calls made).
        fn stack_field(&self, at: u64) -> Option<u64> {
            if at < NODES || at >= NODES + 0x1000 * 0x100 {
                return None;
            }
            Some((at - NODES) % 0x1000).filter(|f| *f < 0x100)
        }
    }

    impl UpdateHost for Updates {
        fn read_u8(&mut self, at: u64) -> u8 {
            match at {
                // +0x78: bit 7 the period (its 0xb17a60 follows), bit 5 the added time (0xaaba60 follows)
                a if a == BEHAVIOR + 0x78 => {
                    (if self.ahead(0xc1c963) { 0x80 } else { 0 } | if self.ahead(0xc1ca7e) { 0x20 } else { 0 }) as u8
                }
                a if a == BEHAVIOR + 0x79 => self.ahead(0xc1cbf8) as u8,
                _ => self.value(at) as u8,
            }
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.value(at) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            if let (Some(field), None) = (self.stack_field(at), self.memory.get(&at)) {
                return match field {
                    // the stack lives on when its end's 0xb17a60 follows; its period ends when the effect follows;
                    // its time runs out when the end's effect follows
                    0x10 => self.ahead(0xc1cbb5) as u32,
                    0x2c => if self.ahead(0xc1c9b4) { 1 } else { 2 },
                    0x28 => if self.ahead(0xc1cc1e) || self.ahead(0xc1cbf8) { 1 } else { 3 },
                    _ => 0,
                };
            }
            self.value(at) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.value(at)
        }
        fn write_u8(&mut self, _: u64, _: u8) {}
        fn write_u32(&mut self, at: u64, value: u32) {
            // the level handle's count: each stack's own (0x201da10 counts it); released at 0 when the trace says
            if at == OBJECT + 0x78 {
                return;
            }
            self.memory.insert(at, value as u64);
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            self.memory.insert(at, value);
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn f16046d0(&mut self, _: u64) {
            self.r.call(0xc1cc59, 0x16046d0);
        }
        fn fa9c210(&mut self, _: u64) {
            self.r.call(0xc1c7c0, 0xa9c210);
        }
        fn fc1bb60(&mut self, _: u64) {
            self.r.call(0xc1c7c8, 0xc1bb60);
        }
        fn fc16020(&mut self, _: u64) {
            self.r.call(0xc1cd09, 0xc16020);
        }
        fn fc13f80(&mut self, _: u64, _: u8) {
            self.r.call(0xc1cd01, 0xc13f80);
        }
        fn f959fb0(&mut self, _: u64, _: u32) {
            self.r.call(0xc1cd13, 0x959fb0);
        }
        fn f201da10(&mut self, handle_at: u64, _: u64) {
            self.r.call(STACK_START, 0x201da10);
            // the handle has an object when the stack's calls go on (0x63d630)
            let object = if self.r.next_is(0xc1c8f2) { OBJECT } else { 0 };
            self.memory.insert(handle_at, object);
        }
        fn f63d630(&mut self, _: u64) -> u64 {
            self.r.call(0xc1c8f2, 0x63d630);
            0
        }
        fn fb17a60(&mut self, _: u64, _: u64) -> u64 {
            let site = if self.r.next_is(0xc1c963) { 0xc1c963 } else { 0xc1cbb5 };
            self.r.call(site, 0xb17a60);
            TIME
        }
        fn fa96180(&mut self, _: u64, _: u64, link: u64, _: u64, _: u16) {
            self.r.call(if link == OBJECT + 0x278 { 0xc1c9b4 } else { 0xc1cc1e }, 0xa96180);
        }
        fn f828fd0(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc1c9ee, 0x828fd0);
            self.r.next_is(0xc1c9fe) as u64
        }
        fn f8298c0(&mut self, _: u32) -> u32 {
            self.r.call(0xc1c9fe, 0x8298c0);
            0
        }
        fn fa23e80(&mut self, _: u64, _: u32) -> u64 {
            self.r.call(0xc1ca08, 0xa23e80);
            self.r.next_is(0xc1ca24) as u64
        }
        fn f99eb50(&mut self, _: u64, _: u32) {
            self.r.call(0xc1ca24, 0x99eb50);
        }
        fn faaba60(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc1ca7e, 0xaaba60);
            TIME
        }
        fn fc10dd0(&mut self, _: u64, _: u64, at: u64, _: u64) {
            self.r.call(if at == OBJECT + 0x23c { 0xc1cace } else { 0xc1cb08 }, 0xc10dd0);
        }
        fn fb22ae0(&mut self, _: u64) {
            self.r.call(0xc1cbf8, 0xb22ae0);
        }
        fn fc1b620(&mut self, _: u64, _: u64, _: u32, _: u8, _: u32) {
            self.r.call(0xc1cc38, 0xc1b620);
        }
        fn destroy(&mut self, _: u64) {
            panic!("a node destroyed");
        }
    }

    pub(crate) fn check_buff_update(run: &Run) {
        let r = Recorder::new(run);
        let stacks = r.traced.iter().filter(|c| c.0 == STACK_START).count() as u64;
        let mut u = Updates { r, memory: HashMap::new(), locals: 0x50_0000, stacks };
        buff_update(&mut u, BEHAVIOR);
        u.r.check();
    }

    #[test]
    fn buff_updates_in_the_trace_format() {
        check_buff_update(&parse(
            "call 1 0 c1c7a0 a5a5e0 c1c7c0:a9c210 c1c7c8:c1bb60 c1cd01:c13f80 c1cd09:c16020 c1cd13:959fb0\n",
            None,
        )[0]);
        check_buff_update(&parse(
            "call 1 0 c1c7a0 a5a5e0 c1c7c0:a9c210 c1c7c8:c1bb60 c1c8b5:201da10 c1c8f2:63d630 c1c963:b17a60 \
             c1c9b4:a96180 c1cbb5:b17a60 c1c8b5:201da10 c1c8f2:63d630 c1c9ee:828fd0 c1c9fe:8298c0 c1ca08:a23e80 \
             c1ca24:99eb50 c1cbb5:b17a60 c1cc1e:a96180 c1cc38:c1b620 c1cd01:c13f80 c1cd09:c16020 c1cd13:959fb0\n",
            None,
        )[0]);
        check_buff_update(&parse(
            "call 1 0 c1c7a0 a5a5e0 c1c7c0:a9c210 c1c7c8:c1bb60 c1c8b5:201da10 c1c8f2:63d630 c1ca7e:aaba60 \
             c1cace:c10dd0 c1cb08:c10dd0 c1cbb5:b17a60 c1cbf8:b22ae0 c1cc1e:a96180 c1cc38:c1b620 c1cd01:c13f80 \
             c1cd09:c16020 c1cd13:959fb0\n",
            None,
        )[0]);
    }

    #[test]
    fn the_added_time_bounds() {
        assert_eq!(clamp_added(5, UNSET, UNSET), 5);
        assert_eq!(clamp_added(5, 7, UNSET), 7);
        assert_eq!(clamp_added(9, 7, UNSET), 9);
        assert_eq!(clamp_added(9, UNSET, 8), 8);
        assert_eq!(clamp_added(8, UNSET, 8), 8);
        assert_eq!(clamp_added(3, 4, 8), 4);
        assert_eq!(clamp_added(10, 4, 8), 8);
        assert_eq!(clamp_added(6, 4, 8), 6);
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
