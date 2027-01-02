//! Behaviors taken off a unit (Base98785): `0xa59030(behaviors, count, filter, stack_filter, flag)`
//! ([`remove_behaviors`], from `CEffectRemoveBehavior` [`crate::effect_classes`], `0xc3c9f0`) and the
//! `CBehaviorBuff`'s virtual `+0x88` `0xc19a00(behavior, count, stack_filter, flag)` ([`remove_stacks`]) it calls on
//! each matching behavior: up to `count` stacks ended ([`crate::buff_stack_end`], `0xc1b620(.., 0, flag, 2)`).
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0xa59030..0xa59263`, `0xc19a00..0xc19bcd`).

/// The engine calls. `ret` is the call's return address in the engine (the trace's site); hosts other than the
/// trace recorder ignore it.
pub trait RemoveHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `[[object] + offset](object, args..)`: a virtual call; its result (`rax`).
    fn virtual_call(&mut self, ret: u32, object: u64, offset: u32, args: &[u64]) -> u64;
    /// The behavior list iterator (`{holder, list, index u8, flag u8}`): `0xb9c050` / `0xb9c000` (first),
    /// `0xb9c140` / `0xb9c0b0` (next).
    fn fb9c050(&mut self, ret: u32, it: u64);
    fn fb9c140(&mut self, ret: u32, it: u64);
    fn fb9c000(&mut self, ret: u32, it: u64);
    fn fb9c0b0(&mut self, ret: u32, it: u64);
    /// `0x280520(object)`: a heap functor freed.
    fn f280520(&mut self, ret: u32, object: u64);
    /// `0xa56f80(filter)`: the behavior filter is empty (false: ask it), `0xc136a0(filter)`: the stack filter is
    /// set (true: ask it).
    fn fa56f80(&mut self, ret: u32, filter: u64) -> bool;
    fn fc136a0(&mut self, ret: u32, filter: u64) -> bool;
    /// `0xc1b620(behavior, stack, mode, effects, kind)` ([`crate::buff_stack_end`]), `0xc1c570(behavior)`.
    fn fc1b620(&mut self, ret: u32, behavior: u64, stack: u64, mode: u32, effects: u8, kind: u32);
    fn fc1c570(&mut self, ret: u32, behavior: u64);
}

/// A functor (`{object | 1}` on the heap or inline at its address): the object to call; none when the heap bit is
/// set without an object.
fn functor_object<H: RemoveHost>(h: &mut H, at: u64) -> Option<u64> {
    let v = h.read_u64(at);
    if v & 1 != 0 {
        if v & !1 == 0 { None } else { Some(v & !1) }
    } else {
        Some(at)
    }
}

/// A functor released (`0xa59113..`): its virtual `+0`(0), the heap object freed (`0x280520`).
fn functor_release<H: RemoveHost>(h: &mut H, at: u64, rets: (u32, u32)) {
    let Some(object) = functor_object(h, at) else { return };
    h.virtual_call(rets.0, object, 0, &[0]);
    if h.read_u8(at) & 1 != 0 {
        h.f280520(rets.1, object);
    }
}

/// The behavior of the iterator's position (`[list + 8 * index + 8]`).
fn current<H: RemoveHost>(h: &mut H, it: u64) -> u64 {
    let list = h.read_u64(it + 8);
    let index = h.read_u8(it + 0x10) as u64;
    h.read_u64(list + index * 8 + 8)
}

/// `0xa59030(behaviors, count, filter, stack_filter, flag)`: with no count, the count is the sum of every live
/// behavior's virtual `+0xe0(&functor)` (`+0x78` bit 0 clear; the always-true functor); then each live behavior the
/// filter takes (`0xa56f80` empty, else its virtual `+8`) gets its virtual `+0x88(count, stack_filter, flag)` while a
/// count is left: the removed are summed and the count lowered by the sum (when that does not wrap). The sum.
pub fn remove_behaviors<H: RemoveHost>(h: &mut H, holder: u64, count: u32, filter: u64, stack_filter: u64,
                                       flag: u8) -> u32 {
    let mut left = count;
    let mut removed: u32 = 0;
    let it = h.local(0x18);
    if count == 0 {
        let always = h.local(8);
        let state = h.local(8);
        h.write_u64(state, 1);
        h.write_u64(always, 1);
        h.write_u64(it, holder);
        let list = h.read_u64(holder + 0x18);
        let list = if list != 0 { h.read_u64(list) & !1 } else { 0 };
        h.write_u64(it + 8, list);
        h.write_u8(it + 0x10, 0);
        h.fb9c050(0xa590a0, it);
        while h.read_u64(it + 8) != 0 {
            let b = current(h, it);
            if h.read_u8(b + 0x78) & 1 == 0 {
                let take = match functor_object(h, always) {
                    None => true,
                    Some(f) => h.virtual_call(0xa590eb, f, 8, &[b]) as u8 != 0,
                };
                if take {
                    left = left.wrapping_add(h.virtual_call(0xa590ff, b, 0xe0, &[state]) as u32);
                }
            }
            h.fb9c140(0xa5910a, it);
        }
        functor_release(h, always, (0xa59148, 0xa59156));
        functor_release(h, state, (0xa5918b, 0xa59199));
    }
    h.write_u64(it, holder);
    let list = h.read_u64(holder + 0x18);
    let list = if list != 0 { h.read_u64(list) & !1 } else { 0 };
    h.write_u64(it + 8, list);
    h.write_u16(it + 0x10, 0x100);
    h.fb9c000(0xa591c5, it);
    while h.read_u64(it + 8) != 0 && left != 0 {
        let b = current(h, it);
        if h.read_u8(b + 0x78) & 1 == 0 {
            let take = if h.fa56f80(0xa591ee, filter) {
                let object = if h.read_u8(filter) & 1 != 0 { h.read_u64(filter) & !1 } else { filter };
                h.virtual_call(0xa5920c, object, 8, &[b]) as u8 != 0
            } else {
                true
            };
            if take {
                let n = h.virtual_call(0xa59225, b, 0x88, &[left as u64, stack_filter, flag as u64]) as u32;
                removed = removed.wrapping_add(n);
                let lower = left.wrapping_sub(removed);
                if left >= lower {
                    left = lower;
                }
            }
        }
        h.fb9c0b0(0xa5923b, it);
    }
    removed
}

/// A list node's count (`node - 8`) raised / lowered (its object at `node - 0x10` destroyed at 0: virtual `+0`(1)).
fn hold<H: RemoveHost>(h: &mut H, node: u64) {
    let v = h.read_u32(node - 8);
    h.write_u32(node - 8, v.wrapping_add(1));
}
fn drop_node<H: RemoveHost>(h: &mut H, node: u64, ret: u32) {
    let v = h.read_u32(node - 8).wrapping_sub(1);
    h.write_u32(node - 8, v);
    if v == 0 {
        h.virtual_call(ret, node - 0x10, 0, &[1]);
    }
}

/// `0xc19a00(behavior, count, stack_filter, flag)`: the stacks (ring list `+0xc0`, `+0xf2` of them, walked as in
/// [`crate::buff_update`]) not skipped (`+0x3e`) that the filter takes (`0xc136a0` unset, else its virtual `+8` on
/// the stack's context `+0x18`) end (`0xc1b620(behavior, stack, 0, flag, 2)`), at most `count` (0: all); then
/// `0xc1c570`. The number ended.
pub fn remove_stacks<H: RemoveHost>(h: &mut H, behavior: u64, count: u32, filter: u64, flag: u8) -> u32 {
    let limit = if count != 0 { count } else { u32::MAX };
    let head = behavior + 0xc0;
    let first = h.read_u64(head);
    let n = if first == head { 0 } else { h.read_u64(behavior + 0xf2) & 0xffff };
    let mut ended = 0u32;
    if n != 0 {
        hold(h, first);
        hold(h, first);
        let mut left = n;
        let mut node = first;
        loop {
            if h.read_u8(node + 0x3e) == 0 {
                let take = if h.fc136a0(0xc19ac1, filter) {
                    let ctx = h.read_u64(node + 0x18) & !1;
                    let object = if h.read_u8(filter) & 1 != 0 { h.read_u64(filter) & !1 } else { filter };
                    h.virtual_call(0xc19ae5, object, 8, &[ctx]) as u8 != 0
                } else {
                    true
                };
                if take {
                    h.fc1b620(0xc19b09, behavior, node - 0x10, 0, flag, 2);
                    ended += 1;
                    if ended == limit {
                        if left != 0 {
                            drop_node(h, node, 0xc19b7f);
                        }
                        break;
                    }
                }
            }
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
            drop_node(h, old, 0xc19b52);
            if left == 0 {
                break;
            }
        }
        drop_node(h, first, 0xc19bac);
    }
    h.fc1c570(0xc19bbc, behavior);
    ended
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const HOLDER: u64 = 0x10_0000;
    const LIST: u64 = 0x20_0000;
    const BEHAVIOR: u64 = 0x30_0000;
    const FILTER: u64 = 0x40_0000;
    const STACK_FILTER: u64 = 0x50_0000;
    const NODE: u64 = 0x60_0010;

    struct Removes {
        r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
        /// 0xa59030: the second walk began
        second: bool,
        stacks: u64,
    }

    impl Removes {
        fn new(run: &Run) -> Self {
            let stacks = run.call_list().iter().filter(|c| c.0 == 0xc19ac1).count() as u64;
            Removes { r: Recorder::new(run), memory: HashMap::new(), locals: 0x1000_0000, second: false, stacks }
        }
        fn next_in(&self, sites: &[u32]) -> bool {
            self.r.traced.get(self.r.calls.len()).is_some_and(|c| sites.contains(&c.0))
        }
        fn value(&self, at: u64) -> u64 {
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            match at {
                a if a == HOLDER + 0x18 => LIST,
                LIST => LIST,
                a if a == LIST + 8 => BEHAVIOR,
                // a behavior is live when its calls follow (not the next one at once)
                a if a == BEHAVIOR + 0x78 => self.next_in(&[0xa5910a, 0xa5923b]) as u64,
                a if a == BEHAVIOR + 0xc0 => if self.stacks == 0 { BEHAVIOR + 0xc0 } else { NODE },
                a if a == BEHAVIOR + 0xf2 => self.stacks,
                NODE => NODE,
                a if a == NODE - 8 => 5,
                _ => 0,
            }
        }
    }

    impl RemoveHost for Removes {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.value(at) as u8
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.value(at) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            // the iterator's list: there while the walk's calls follow
            if at >= 0x1000_0000 && self.memory.get(&(at - 8)) == Some(&HOLDER) {
                let sites: &[u32] = if self.second { &[0xa591ee, 0xa5920c, 0xa59225, 0xa5923b] }
                                    else { &[0xa590ff, 0xa5910a] };
                return if self.next_in(sites) { LIST } else { 0 };
            }
            self.value(at)
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.write_u64(at, value as u64);
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            self.write_u64(at, value as u64);
        }
        fn write_u32(&mut self, _: u64, _: u32) {}
        fn write_u64(&mut self, at: u64, value: u64) {
            if at >= 0x1000_0000 {
                self.memory.insert(at, value);
            }
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64 + 0x40;
            self.locals
        }
        fn virtual_call(&mut self, ret: u32, _: u64, _: u32, _: &[u64]) -> u64 {
            self.r.virtual_call(ret);
            match ret {
                0xa590ff => 1,
                0xa5920c => self.next_in(&[0xa59225]) as u64,
                0xc19ae5 => self.next_in(&[0xc19b09]) as u64,
                _ => 0,
            }
        }
        fn fb9c050(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb9c050);
        }
        fn fb9c140(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb9c140);
        }
        fn fb9c000(&mut self, ret: u32, _: u64) {
            self.second = true;
            self.r.call(ret, 0xb9c000);
        }
        fn fb9c0b0(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xb9c0b0);
        }
        fn f280520(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0x280520);
        }
        fn fa56f80(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xa56f80);
            self.next_in(&[0xa5920c])
        }
        fn fc136a0(&mut self, ret: u32, _: u64) -> bool {
            self.r.call(ret, 0xc136a0);
            self.next_in(&[0xc19ae5])
        }
        fn fc1b620(&mut self, ret: u32, _: u64, _: u64, _: u32, _: u8, _: u32) {
            self.r.call(ret, 0xc1b620);
        }
        fn fc1c570(&mut self, ret: u32, _: u64) {
            self.r.call(ret, 0xc1c570);
        }
    }

    pub(crate) fn check_remove_behaviors(run: &Run) {
        let mut h = Removes::new(run);
        let count = if h.r.traced.iter().any(|c| c.0 == 0xa590a0) { 0 } else { 1 };
        remove_behaviors(&mut h, HOLDER, count, FILTER, STACK_FILTER, 0);
        h.r.check();
    }

    pub(crate) fn check_remove_stacks(run: &Run) {
        let mut h = Removes::new(run);
        remove_stacks(&mut h, BEHAVIOR, 0, STACK_FILTER, 0);
        h.r.check();
    }

    #[test]
    fn removals_in_the_trace_format() {
        check_remove_behaviors(&parse(
            "call 1 0 a59030 c3cb6e a590a0:b9c050 a590ff:c1b9e0 a5910a:b9c140 a5910a:b9c140 a591c5:b9c000 \
             a591ee:a56f80 a5920c:c3c3b0 a59225:c19a00 a5923b:b9c0b0 a5923b:b9c0b0\n",
            None,
        )[0]);
        check_remove_stacks(&parse(
            "call 1 0 c19a00 a59225 c19ac1:c136a0 c19ae5:c3c3f0 c19b09:c1b620 c19bbc:c1c570\n",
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
