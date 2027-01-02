//! The states of a `CBehaviorBuff`'s stacks (Base98785): `0xc1bb60(behavior)` ([`stacks_state`]), called first by the
//! buff's virtual `+0x130` ([`crate::buff_update`], `0xc1c7a0`): each stack of the ring list `+0xc0` gets its state
//! (`0xc1bef0`, [`stack_state`]: 0 on, 1 off, 2 over) and a changed state moves the counts (`+0xd0 + 2 * slot`,
//! `+0xf4`) with the first stack on (`0xc16f60`) / the last off (`0xc16eb0`) or ends the stack (`0xc1b620`,
//! [`crate::buff_stack_end`]); then the behavior's virtual `+0xb0` when a slot's count became / stopped being zero,
//! and the count events (`0xa9bb30` with `0x37626b8` / `0x3762708`) when `+0xf4` changed.
//!
//! The walk is the one of [`crate::buff_update`]: `0xc1b4e0` ([`stacks_begin`]) makes the iterator (first node,
//! head, count `+0xf2`) and holds the first node; each next node is held while visited.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xc1bb60..0xc1bee1`, `0xc1bef0..0xc1c2de`,
//! `0xc1b4e0..0xc1b580`).

/// The count events (`0xa9bb30(behavior, event, &ctx, count)`): the old count, the new one.
pub const EVENT_OLD_COUNT: u32 = 0x37626b8;
pub const EVENT_NEW_COUNT: u32 = 0x3762708;

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it. `enter` / `leave`: the ported functions entered and left (empty in the engine).
pub trait StateHost {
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
    fn enter(&mut self, _func: u32) {}
    fn leave(&mut self) {}
    /// `[[object] + offset](object, ..)`: a virtual call (the behavior's `+0xb0`, a value object's `+0x10` / `+0x18`,
    /// a node's destructor `+0` with 1).
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32);
    /// `0x16046d0(object)`: a catalog object whose count dropped to 0.
    fn f16046d0(&mut self, ret: u32, object: u64);
    /// `0xa9bcb0(behavior)`.
    fn fa9bcb0(&mut self, ret: u32, behavior: u64) -> u8;
    /// `0xc1b620(behavior, stack, mode, effects, kind)` ([`crate::buff_stack_end`], on this page).
    fn fc1b620(&mut self, behavior: u64, stack: u64, mode: u32, effects: u8, kind: u32);
    /// `0xc16eb0(behavior, stack)`, `0xc16f60(behavior, stack)` ([`crate::behavior_effect`]).
    fn fc16eb0(&mut self, ret: u32, behavior: u64, stack: u64);
    fn fc16f60(&mut self, ret: u32, behavior: u64, stack: u64);
    /// `0xc13f80(behavior, flag)`.
    fn fc13f80(&mut self, ret: u32, behavior: u64, flag: u8);
    /// `0x9b2d70(&ctx, 0, 1)`, `0xa9bb30(behavior, event, &ctx, count)`, `0x9b2ea0(&ctx)`.
    fn f9b2d70(&mut self, ret: u32, ctx: u64, a: u8, b: u8);
    fn fa9bb30(&mut self, ret: u32, behavior: u64, event: u64, ctx: u64, count: u32);
    fn f9b2ea0(&mut self, ret: u32, at: u64);
    /// `0xb22470(at)`: the tracked units are there; `0xb222b0(&id)`: the tracked unit's record.
    fn fb22470(&mut self, ret: u32, at: u64) -> bool;
    fn fb222b0(&mut self, ret: u32, id_at: u64) -> u64;
    /// `0x201da10(&handle, &level)`.
    fn f201da10(&mut self, ret: u32, handle_at: u64, level_at: u64);
    /// `0x5f83f0(at)`, `0xaae400(out, &search, 0)` (the address of the result).
    fn f5f83f0(&mut self, ret: u32, at: u64);
    fn faae400(&mut self, ret: u32, out: u64, search: u64, n: u64) -> u64;
    /// `0x9bbd70(unit)`.
    fn f9bbd70(&mut self, ret: u32, unit: u64) -> bool;
    /// `0xa24540(out, ctx_at)`, `0xa25bf0(out, field, from)`, `0x646570(x)`, `0x1a21c20(x, bytes)`,
    /// `0x9b30b0(at, flag)`.
    fn fa24540(&mut self, ret: u32, out: u64, ctx_at: u64);
    fn fa25bf0(&mut self, ret: u32, out: u64, field: u64, from: u64);
    fn f646570(&mut self, ret: u32, x: u64);
    fn f1a21c20(&mut self, ret: u32, x: u64, bytes: u32);
    fn f9b30b0(&mut self, ret: u32, at: u64, flag: u8);
}

/// `0xc1b4e0(behavior, out)`: the stacks' iterator - `out` = {first `[+0xc0]`, head `+0xc0`, count (`+0xf2` u16, 0
/// when empty)}, then the end {head, head, 0} twice (`+0x18`, `+0x30`; the copies `+0x48`); the first node held
/// when there is a count.
pub fn stacks_begin<H: StateHost>(h: &mut H, behavior: u64, out: u64) -> u64 {
    h.enter(0xc1b4e0);
    let head = behavior + 0xc0;
    let first = h.read_u64(head);
    let count = if first == head { 0 } else { h.read_u16(behavior + 0xf2) as u64 };
    h.write_u64(out, first);
    h.write_u64(out + 8, head);
    h.write_u64(out + 0x10, count);
    for at in [0x18u64, 0x20, 0x30, 0x38, 0x48, 0x50] {
        h.write_u64(out + at, head);
    }
    h.write_u64(out + 0x28, 0);
    h.write_u64(out + 0x40, 0);
    h.write_u64(out + 0x58, 0);
    if count != 0 {
        hold(h, first);
    }
    h.leave();
    out
}

/// A list node's count (`node - 8`) raised / lowered (its object at `node - 0x10` destroyed at 0).
fn hold<H: StateHost>(h: &mut H, node: u64) {
    let v = h.read_u32(node - 8);
    h.write_u32(node - 8, v.wrapping_add(1));
}
fn drop_node<H: StateHost>(h: &mut H, node: u64, ret: u32) {
    let v = h.read_u32(node - 8).wrapping_sub(1);
    h.write_u32(node - 8, v);
    if v == 0 {
        h.virtual_call(ret, node - 0x10, 0);
    }
}

/// `0xc1bb60(behavior)`: unless the behavior's `+0x79` bit 3 is set. "All on" when `+0x49 > 0` (signed) or
/// `0xa9bcb0` gave 0; the slot counts `+0xd0..+0xf0` and `+0xf4` kept. Each stack (node) not skipped (`+0x3e`):
/// its state by [`stack_state`] (`0` taken as 1 when all on); a changed state - 2: `0xc1b620(behavior, stack, 0, 1,
/// 2)`; 1: the slot (`+0x3d`) and `+0xf4` counts lowered, `0xc16eb0` when `+0xf4` reached 0; 0: raised,
/// `0xc16f60` when `+0xf4` became 1 - is stored (`+0x3f`) and the behavior's virtual `+0xb0` called. Then the
/// virtual `+0xb0` when a slot's count changed between zero and not zero; when `+0xf4` changed: `0xa9bcb0`,
/// `0xc13f80` (unless `+0x78` bit 0), the count events with the old and the new count.
pub fn stacks_state<H: StateHost>(h: &mut H, behavior: u64) {
    h.enter(0xc1bb60);
    if h.read_u8(behavior + 0x79) & 8 != 0 {
        h.leave();
        return;
    }
    let positive = (h.read_u8(behavior + 0x49) as i8) > 0;
    let old_count = h.read_u16(behavior + 0xf4) as u32;
    let all_on = positive || h.fa9bcb0(0xc1bba2, behavior) == 0;
    let mut old = [0u16; 17];
    for (i, w) in old.iter_mut().enumerate() {
        *w = h.read_u16(behavior + 0xd0 + 2 * i as u64);
    }
    let it = h.local(0x60);
    stacks_begin(h, behavior, it);
    let first = h.read_u64(it);
    let head = h.read_u64(it + 8);
    let count = h.read_u64(it + 0x10);
    if count != 0 {
        hold(h, first);
    }
    let mut left = count;
    let mut node = first;
    if count != 0 {
        loop {
            if h.read_u8(node + 0x3e) == 0 {
                let was = h.read_u8(node + 0x3f) as u32;
                let mut state = stack_state(h, behavior, node - 0x10, 1);
                if all_on && state == 0 {
                    state = 1;
                }
                if was != state {
                    if state == 2 {
                        h.fc1b620(behavior, node - 0x10, 0, 1, 2);
                    } else if state == 1 {
                        let slot = behavior + 0xd0 + 2 * h.read_u8(node + 0x3d) as u64;
                        let v = h.read_u16(slot).wrapping_add(0xffff);
                        h.write_u16(slot, v);
                        let n = h.read_u16(behavior + 0xf4).wrapping_add(0xffff);
                        h.write_u16(behavior + 0xf4, n);
                        if n == 0 {
                            h.fc16eb0(0xc1bcd6, behavior, node - 0x10);
                        }
                    } else if state == 0 {
                        let slot = behavior + 0xd0 + 2 * h.read_u8(node + 0x3d) as u64;
                        let v = h.read_u16(slot).wrapping_add(1);
                        h.write_u16(slot, v);
                        let n = h.read_u16(behavior + 0xf4).wrapping_add(1);
                        h.write_u16(behavior + 0xf4, n);
                        if h.read_u16(behavior + 0xf4) == 1 {
                            h.fc16f60(0xc1bd06, behavior, node - 0x10);
                        }
                    }
                    h.write_u8(node + 0x3f, state as u8);
                    h.virtual_call(0xc1bd16, behavior, 0xb0);
                }
            }
            let old_node = node;
            node = h.read_u64(node);
            if node == head {
                left = 0;
            } else {
                left -= 1;
            }
            if left != 0 {
                hold(h, node);
            }
            drop_node(h, old_node, 0xc1bd5d);
            if left == 0 {
                break;
            }
        }
    }
    if count != 0 {
        drop_node(h, first, 0xc1be0c);
    }
    let mut changed = false;
    for (i, &w) in old.iter().take(16).enumerate() {
        let now = h.read_u16(behavior + 0xd0 + 2 * i as u64);
        if (now == 0) != (w == 0) {
            changed = true;
            break;
        }
    }
    if changed {
        h.virtual_call(0xc1be49, behavior, 0xb0);
    }
    let new_count = h.read_u16(behavior + 0xf4) as u32;
    if new_count != old_count {
        let on = h.fa9bcb0(0xc1be5f, behavior);
        if h.read_u8(behavior + 0x78) & 1 == 0 {
            h.fc13f80(0xc1be70, behavior, on);
        }
        let ctx = h.local(0x28);
        h.f9b2d70(0xc1be7e, ctx, 0, 1);
        let event = h.global(EVENT_OLD_COUNT);
        h.fa9bb30(0xc1be94, behavior, event, ctx, old_count);
        h.f9b2ea0(0xc1be9d, ctx);
        h.f9b2d70(0xc1beab, ctx, 0, 1);
        let n = h.read_u16(behavior + 0xf4) as u32;
        let event = h.global(EVENT_NEW_COUNT);
        h.fa9bb30(0xc1bec6, behavior, event, ctx, n);
        h.f9b2ea0(0xc1becf, ctx);
    }
    h.leave();
}

/// `0xc1bef0(behavior, stack, check)`: the stack's state (0 on, 1 off, 2 over). With the behavior's `+0x79` bit 3
/// the stored one (`+0x4f`); over when `+0x4e` is set, the tracked units are gone (`+0x79` bit 0, `0xb22470`) or the
/// tracked unit is (`+0x79` bit 1, `0xb222b0` of the context owner's `+0x124`); off without a unit (`+0x38`). Under a
/// counted copy of the behavior's handle `+0x70` at the stack's level (`0x201da10`, `+0x4c`): with `check` and the
/// object's `+0x200` bit 6, over when the stack's `+0x44 >= +0x48` (signed, `+0x48` set) or, with `+0x79` bit 2, by
/// the search of the record's `+0x1600..+0x1624` around the unit (`0x5f83f0`, `0xaae400`); off by `0x9bbd70(unit)`
/// with the object's `+0x200` bit 5; then the object's `+0x1e8` (over) and `+0x1d0` (off) conditions in the stack's
/// context (`0xa24540`, `0xa25bf0`); off when the behavior's `+0x49 > 0` (signed).
pub fn stack_state<H: StateHost>(h: &mut H, behavior: u64, stack: u64, check: u8) -> u32 {
    h.enter(0xc1bef0);
    let state = stack_state_body(h, behavior, stack, check);
    h.leave();
    state
}

fn stack_state_body<H: StateHost>(h: &mut H, behavior: u64, stack: u64, check: u8) -> u32 {
    let f79 = h.read_u8(behavior + 0x79);
    if f79 & 8 != 0 {
        return h.read_u8(stack + 0x4f) as u32;
    }
    if h.read_u8(stack + 0x4e) != 0 {
        return 2;
    }
    if h.read_u64(behavior + 0x38) == 0 {
        return 1;
    }
    if f79 & 1 != 0 && !h.fb22470(0xc1bf50, stack + 0x34) {
        return 2;
    }
    if h.read_u8(behavior + 0x79) & 2 != 0 {
        let ctx = h.read_u64(stack + 0x28) & !1;
        let owner = h.read_u64(ctx + 0x50);
        let id_at = h.local(4);
        let id = h.read_u32(owner + 0x124);
        h.write_u32(id_at, id);
        let r = h.fb222b0(0xc1bf82, id_at);
        if r == 0 || h.read_u32(r + 8) == 0 {
            return 2;
        }
    }
    let handle_at = h.local(8);
    let full = h.read_u64(behavior + 0x70);
    h.write_u64(handle_at, full & 0x1f);
    if full & !0x1f != 0 {
        h.write_u64(handle_at, full);
        if full >= 0x20 {
            let count = (full & !0x1f) + 0x78;
            let v = h.read_u32(count);
            h.write_u32(count, v.wrapping_add(0x100));
        }
    }
    h.f201da10(0xc1bfeb, handle_at, stack + 0x4c);
    let state = stack_state_checks(h, behavior, stack, check, handle_at);
    let handle = h.read_u64(handle_at);
    if handle >= 0x20 {
        let object = handle & !0x1f;
        let v = h.read_u32(object + 0x78).wrapping_sub(0x100);
        h.write_u32(object + 0x78, v);
        if v == 0 {
            h.f16046d0(0xc1c2b9, object);
        }
    }
    state
}

/// The checks under the counted handle (`0xc1bfeb..0xc1c299`).
fn stack_state_checks<H: StateHost>(h: &mut H, behavior: u64, stack: u64, check: u8, handle_at: u64) -> u32 {
    let object = h.read_u64(handle_at) & !0x1f;
    if check != 0 && (h.read_u32(object + 0x200) >> 6) & 1 != 0 {
        let limit = h.read_u32(stack + 0x48);
        if limit != 0 && h.read_u32(stack + 0x44) as i32 >= limit as i32 {
            return 2;
        }
        if h.read_u8(behavior + 0x79) & 4 != 0 && search_found(h, behavior, handle_at) {
            return 2;
        }
    }
    let object = h.read_u64(handle_at) & !0x1f;
    if (h.read_u32(object + 0x200) >> 5) & 1 != 0 {
        let unit = h.read_u64(behavior + 0x38);
        if h.f9bbd70(0xc1c188, unit) {
            return 1;
        }
    }
    let object = h.read_u64(handle_at) & !0x1f;
    if h.read_u32(object + 0x1e8) != 0 || h.read_u32(object + 0x1d0) != 0 {
        let v = h.local(0x18);
        h.fa24540(0xc1c1bd, v, stack + 0x28);
        let b = h.read_u8(v + 0x10);
        h.write_u8(v + 0x10, b | 6);
        let object = h.read_u64(handle_at) & !0x1f;
        let mut result = None;
        if h.read_u32(object + 0x1e8) != 0 {
            let out = h.local(0x20);
            h.fa25bf0(0xc1c1e9, out, object + 0x1e8, v);
            if h.read_u32(out) != 0 {
                result = Some(2);
            }
        }
        if result.is_none() {
            let object = h.read_u64(handle_at) & !0x1f;
            if h.read_u32(object + 0x1d0) != 0 {
                let out = h.local(0x20);
                h.fa25bf0(0xc1c219, out, object + 0x1d0, v);
                if h.read_u32(out) != 0 {
                    result = Some(1);
                }
            }
        }
        let rets = if result.is_some() { [0xc1c235, 0xc1c242, 0xc1c24e, 0xc1c258] }
                   else { [0xc1c26c, 0xc1c279, 0xc1c285, 0xc1c28f] };
        let x = h.read_u64(v + 8);
        if x != 0 {
            h.f646570(rets[0], x);
            h.f1a21c20(rets[1], x, 0x18);
        }
        h.f9b30b0(rets[2], v, 0);
        h.f9b2ea0(rets[3], v);
        if let Some(r) = result {
            return r;
        }
    }
    if (h.read_u8(behavior + 0x49) as i8) > 0 {
        return 1;
    }
    0
}

/// The search of `0xc1bef0` (`0xc1c02c..0xc1c163`): `0x5f83f0(q)`, the record's `+0x1600..+0x160c` into `q + 0x20`,
/// the value object `+0x1610` swapped into `q + 0x30` (`+0x10` on the new, `+0x18` on the old), `+0x1618..+0x1624`
/// into `q + 0x38..`, the unit, the behavior and the unit's player (`+0x44`) into `q + 0x98..`; `0xaae400`; the
/// value objects released (`+0x18`). True when the search found something.
fn search_found<H: StateHost>(h: &mut H, behavior: u64, handle_at: u64) -> bool {
    let handle = h.read_u64(handle_at);
    let table = h.read_u64((handle & !0x1f) + 0x70);
    let record = h.read_u64(table + (handle & 0x1f) * 8);
    let q = h.local(0xc0);
    h.f5f83f0(0xc1c048, q);
    for (i, off) in [0x1600u64, 0x1604, 0x1608, 0x160c].into_iter().enumerate() {
        let v = h.read_u32(record + off);
        h.write_u32(q + 0x20 + 4 * i as u64, v);
    }
    let value = h.read_u64(record + 0x1610);
    h.write_u64(q + 0x88, 0);
    h.write_u64(q + 0x90, 0);
    h.write_u64(q + 0x98, 0);
    h.write_u64(q + 0xa0, 0);
    h.write_u16(q + 0xa8, 0x1010);
    h.write_u8(q + 0xaa, 0x1f);
    h.write_u64(q + 0xb0, 0);
    h.write_u64(q + 0xb8, 0);
    if value != 0 {
        h.virtual_call(0xc1c0a5, value, 0x10);
    }
    let old = h.read_u64(q + 0x30);
    if old != 0 {
        h.virtual_call(0xc1c0b5, old, 0x18);
    }
    let unit = h.read_u64(behavior + 0x38);
    let value = h.read_u64(record + 0x1610);
    h.write_u64(q + 0x30, value);
    for (at, off) in [(0x38u64, 0x1618u64), (0x3c, 0x161c), (0x40, 0x1620), (0x44, 0x1624)] {
        let v = h.read_u32(record + off);
        h.write_u32(q + at, v);
    }
    h.write_u64(q + 0x98, unit);
    h.write_u64(q + 0xa0, behavior);
    let player = h.read_u8(unit + 0x44);
    h.write_u8(q + 0xa8, player);
    let player = h.read_u8(unit + 0x44);
    h.write_u8(q + 0xa9, player);
    let out = h.local(0x10);
    let r = h.faae400(0xc1c116, out, q, 0);
    let found = h.read_u32(r) != 0;
    let held = h.read_u64(q + 0x48);
    if held != 0 {
        h.virtual_call(if found { 0xc1c129 } else { 0xc1c152 }, held, 0x18);
        h.write_u64(q + 0x48, 0);
    }
    let value = h.read_u64(q + 0x30);
    if value != 0 {
        h.virtual_call(if found { 0xc1c13d } else { 0xc1c166 }, value, 0x18);
    }
    found
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const BEHAVIOR: u64 = 0x10_0000;
    const NODE: u64 = 0x20_0010;
    const OBJECT: u64 = 0x30_0000;
    const UNIT: u64 = 0x40_0000;
    /// The sites of `0xc1b620` (its calls show in this list: it is on the same page).
    const STACK_END: std::ops::Range<u32> = 0xc1b620..0xc1b9d5;
    /// A stack's state is asked: its first call.
    const STATE_START: u32 = 0xc1bfeb;
    /// The walk is over: the calls after it.
    const AFTER_WALK: [u32; 2] = [0xc1be49, 0xc1be5f];

    struct States {
        r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
        stack: Vec<u32>,
        /// the stacks of the walk (one state asked each)
        stacks: u64,
        begun: bool,
        ended: bool,
        /// the current stack: the state it had and gets
        was: u32,
        want: u32,
        /// the count read of the change, when the change moves it
        count: Option<u64>,
        outs: Vec<u64>,
    }

    impl States {
        fn new(run: &Run) -> Self {
            let stacks = run.call_list().iter().filter(|c| c.0 == STATE_START).count() as u64;
            States { r: Recorder::new(run), memory: HashMap::new(), locals: 0x1000_0000, stack: Vec::new(), stacks,
                     begun: false, ended: false, was: 0, want: 0, count: None, outs: Vec::new() }
        }
        fn func(&self) -> u32 {
            *self.stack.last().unwrap_or(&0)
        }
        fn next_in(&self, sites: &[u32]) -> bool {
            self.r.traced.get(self.r.calls.len()).is_some_and(|c| sites.contains(&c.0))
        }
        /// The calls of the current stack: from the recorder's position to the next stack's state or the walk's end.
        fn window(&self) -> Vec<u32> {
            let mut start = self.r.calls.len().min(self.r.traced.len());
            // (the stack's own first call)
            if self.r.traced.get(start).is_some_and(|c| c.0 == STATE_START) {
                start += 1;
            }
            self.r.traced[start..]
                .iter()
                .map(|c| c.0)
                .take_while(|&s| s != STATE_START && !AFTER_WALK.contains(&s))
                .collect()
        }
        /// At a stack's state: what it was and gets, from the calls of its window.
        fn plan(&mut self) {
            let w = self.window();
            let has = |s: u32| w.contains(&s);
            let cleanup_a = has(0xc1c24e);
            let own = if cleanup_a { if has(0xc1c219) { 1 } else { 2 } } else { 0 };
            self.count = None;
            if w.iter().any(|s| STACK_END.contains(s)) {
                (self.was, self.want) = (0, 2);
            } else if has(0xc1bcd6) {
                (self.was, self.want) = (0, 1);
                self.count = Some(1);
            } else if has(0xc1bd06) {
                (self.was, self.want) = (1, 0);
                self.count = Some(0);
            } else if has(0xc1bd16) {
                (self.was, self.want) = (0, 1);
                self.count = Some(5);
            } else {
                (self.was, self.want) = (own, own);
            }
            // a "on" state with the cleanup B: the behavior's +0x49 makes it "off"
            self.outs.clear();
        }
        fn value(&mut self, at: u64) -> u64 {
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            let f = self.func();
            match at {
                a if a == BEHAVIOR + 0x79 => (f == 0xc1bb60 && self.r.traced.is_empty()) as u64 * 8,
                a if a == BEHAVIOR + 0x49 => match f {
                    0xc1bb60 => (!self.r.traced.is_empty() && !self.next_in(&[0xc1bba2])) as u64,
                    _ => (self.want == 1 && !self.window().contains(&0xc1c219)) as u64,
                },
                a if a == BEHAVIOR + 0xc0 => if self.stacks == 0 { BEHAVIOR + 0xc0 } else { NODE },
                a if a == BEHAVIOR + 0xf2 => self.stacks,
                // the next node: the same one while stacks are left
                NODE => NODE,
                a if a == NODE - 8 => 5,
                // a stack's first read: what it was and gets is planned from its calls
                a if a == NODE + 0x3e => {
                    self.plan();
                    0
                }
                a if a == NODE + 0x3f => self.was as u64,
                a if a == BEHAVIOR + 0xf4 => {
                    if !self.begun {
                        0
                    } else if self.ended {
                        self.next_in(&[0xc1be5f]) as u64
                    } else {
                        self.count.unwrap_or(5)
                    }
                }
                // the slot counts: kept before the walk; after it, one became non-zero when the virtual +0xb0 follows
                // (the stacks' slot is 1, so a read of slot 0 after the walk began is the comparison after it)
                a if a == BEHAVIOR + 0xd0 => {
                    if self.begun {
                        self.ended = true;
                    }
                    (self.begun && self.next_in(&[0xc1be49])) as u64
                }
                a if a == NODE + 0x3d => 1,
                a if a == BEHAVIOR + 0x38 => UNIT,
                a if a == BEHAVIOR + 0x70 => OBJECT,
                a if a == OBJECT + 0x200 => ((self.want == 2 && !self.window().contains(&0xc1c1bd)) as u64) << 6,
                a if a == NODE - 0x10 + 0x48 || a == NODE - 0x10 + 0x44 => 1,
                a if a == OBJECT + 0x1e8 => self.window().contains(&0xc1c1e9) as u64,
                a if a == OBJECT + 0x1d0 => self.window().contains(&0xc1c219) as u64,
                a if self.outs.first() == Some(&a) => {
                    let w = self.window();
                    (w.contains(&0xc1c24e) && !w.contains(&0xc1c219)) as u64
                }
                a if self.outs.get(1) == Some(&a) => self.window().contains(&0xc1c24e) as u64,
                _ => 0,
            }
        }
    }

    impl StateHost for States {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.value(at) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.value(at) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.value(at) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.value(at)
        }
        fn write_u8(&mut self, _: u64, _: u8) {}
        fn write_u16(&mut self, at: u64, value: u16) {
            // the count of the change: what was written is read back
            if at == BEHAVIOR + 0xf4 {
                self.count = Some(value as u64);
            }
        }
        fn write_u32(&mut self, _: u64, _: u32) {}
        fn write_u64(&mut self, at: u64, value: u64) {
            if at >= 0x1000_0000 {
                self.memory.insert(at, value);
            }
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64 + 0x40;
            self.locals
        }
        fn enter(&mut self, func: u32) {
            match func {
                0xc1b4e0 => self.begun = true,
                _ => {}
            }
            self.stack.push(func);
        }
        fn leave(&mut self) {
            self.stack.pop();
        }
        fn virtual_call(&mut self, ret: u32, _: u64, _: u32) {
            self.r.virtual_call(ret);
        }
        fn f16046d0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x16046d0);
        }
        fn fa9bcb0(&mut self, ret: u32, _: u64) -> u8 {
            self.r.call(ret, 0xa9bcb0);
            1
        }
        fn fc1b620(&mut self, _: u64, _: u64, _: u32, _: u8, _: u32) {
            // its calls are its own check's (buff_stack_end.rs): taken over as they are
            while let Some(&c) = self.r.traced.get(self.r.calls.len()) {
                if !STACK_END.contains(&c.0) {
                    break;
                }
                self.r.call(c.0, c.1);
            }
        }
        fn fc16eb0(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xc16eb0);
        }
        fn fc16f60(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xc16f60);
        }
        fn fc13f80(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0xc13f80);
        }
        fn f9b2d70(&mut self, ret: u32, _: u64, _: u8, _: u8) {
            self.r.call(ret, 0x9b2d70);
        }
        fn fa9bb30(&mut self, ret: u32, _: u64, _: u64, _: u64, _: u32) {
            self.r.call(ret, 0xa9bb30);
        }
        fn f9b2ea0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x9b2ea0);
        }
        fn fb22470(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xb22470);
            true
        }
        fn fb222b0(&mut self, ret: u32, _: u64) -> u64 {
            self.r.call(ret, 0xb222b0);
            0
        }
        fn f201da10(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0x201da10);
        }
        fn f5f83f0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x5f83f0);
        }
        fn faae400(&mut self, ret: u32, out: u64, _: u64, _: u64) -> u64 {
            self.r.call(ret, 0xaae400);
            out
        }
        fn f9bbd70(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0x9bbd70);
            false
        }
        fn fa24540(&mut self, ret: u32, _: u64, _: u64) {
            self.r.call(ret, 0xa24540);
        }
        fn fa25bf0(&mut self, ret: u32, out: u64, _: u64, _: u64) {
            self.r.call(ret, 0xa25bf0);
            if ret == 0xc1c1e9 {
                self.outs.insert(0, out);
            } else {
                self.outs.resize(1, 0);
                self.outs.push(out);
            }
        }
        fn f646570(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x646570);
        }
        fn f1a21c20(&mut self, ret: u32, _: u64, _: u32) {
            self.r.call(ret, 0x1a21c20);
        }
        fn f9b30b0(&mut self, ret: u32, _: u64, _: u8) {
            self.r.call(ret, 0x9b30b0);
        }
    }

    pub(crate) fn check_stacks_state(run: &Run) {
        let mut h = States::new(run);
        stacks_state(&mut h, BEHAVIOR);
        h.r.check();
    }

    #[test]
    fn stack_states_in_the_trace_format() {
        check_stacks_state(&parse("call 1 0 c1bb60 c1c7c8 c1bba2:a9bcb0 0:c1bef0 c1bfeb:201da10\n", None)[0]);
        check_stacks_state(&parse(
            "call 1 0 c1bb60 c1c7c8 c1bba2:a9bcb0 0:c1bef0 c1bfeb:201da10 c1c1bd:a24540 c1c219:a25bf0 \
             c1c285:9b30b0 c1c28f:9b2ea0 c1bd06:c16f60 c1bd16:c1d880 c1be49:c1d880 c1be5f:a9bcb0 c1be70:c13f80 \
             c1be7e:9b2d70 c1be94:a9bb30 c1be9d:9b2ea0 c1beab:9b2d70 c1bec6:a9bb30 c1becf:9b2ea0\n",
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
