//! A unit taken off the game (Base98785): `0x992580(unit)` ([`unit_free`]), called by the unit pass when a unit's
//! time runs out ([`crate::unit_pass`], `+0x3d & 0x20`): its `+0x39` bit 3 set, the grid remove (`0x9a9620`,
//! [`crate::unit_grid`]), its list `+0x1a8` emptied, the unit moved between the pool's lists (`0x997a40`) and its
//! tag's low 22 bits raised.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0x992580..0x992756`).

use crate::unit_pass::unit_address;

/// The unit pool (`0x997a40(pool, unit, pool, pool + 0xc)`) and its list heads / counts by the new tag: below
/// `0x3fffff` the head `+2` and count `+0xe`, else the head `+6` and count `+0x12` (u16 each).
pub const UNIT_POOL: u32 = 0x2f3d470;
/// The heap `0x1f1eb90` frees the list nodes to.
pub const NODE_HEAP: u32 = 0x34f04d0;
/// The units' page pointer words and keys (as [`unit_address`]).
pub const UNIT_PAGES: u32 = 0x34f02c8;
pub const UNIT_XOR_KEY: u32 = 0x32c38b4;
pub const UNIT_ADD_KEY: u32 = 0x32c55d0;
pub const NO_UNIT: u16 = 0xffff;
/// The tag's low part (raised by one in it).
pub const TAG_LOW: u32 = 0x3f_ffff;

/// The engine calls.
pub trait FreeHost {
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
    /// `0xae7140(&tag)`, `0x9f0b20(&tag)`.
    fn fae7140(&mut self, tag_at: u64);
    fn f9f0b20(&mut self, tag_at: u64);
    /// `0xab2260(unit)`.
    fn fab2260(&mut self, unit: u64);
    /// `0x9a9620(unit)`: the grid remove ([`crate::unit_grid`]).
    fn f9a9620(&mut self, unit: u64);
    /// `0x1f1eb90(heap, node)`.
    fn f1f1eb90(&mut self, heap: u64, node: u64);
    /// `0x1cf44e0(unit)`.
    fn f1cf44e0(&mut self, unit: u64);
    /// `0x997a40(pool, unit, pool, pool + 0xc)`.
    fn f997a40(&mut self, pool: u64, unit: u64, pool2: u64, at: u64);
    /// `[[object] + offset](object, arg)`.
    fn virtual_call(&mut self, object: u64, offset: u32, arg: u64);
}

/// `0x992580(unit)`: `0xae7140(&tag)`, `0xab2260`, `0x9f0b20(&tag)` (tag `+0x10`), `+0x39 |= 8`, `0x9a9620`; each
/// node of the list at `+0x1a8` unlinked, cleared and freed (`0x1f1eb90(0x34f04d0, node)`); `0x1cf44e0`,
/// `0x997a40(0x2f3d470, unit, 0x2f3d470, 0x2f3d47c)`. Then the tag's low 22 bits raised by one (wrapping in them);
/// the unit pushed at the head of the pool's list by it (`+0x14` the old head, `+0x16 = 0xffff`, the old head's
/// `+0x16` = the unit's index, the tag's top 10 bits inverted) and the list's count raised; when the low part
/// reached `0x3fffff`, the unit's virtual `+0` called with 0 and its tag, `+0x14`, `+0x16` put back after.
pub fn unit_free<H: FreeHost>(h: &mut H, unit: u64) {
    let tag_at = h.local(4);
    let tag = h.read_u32(unit + 0x10);
    h.write_u32(tag_at, tag);
    h.fae7140(tag_at);
    h.fab2260(unit);
    let tag = h.read_u32(unit + 0x10);
    h.write_u32(tag_at, tag);
    h.f9f0b20(tag_at);
    let flags = h.read_u8(unit + 0x39);
    h.write_u8(unit + 0x39, flags | 8);
    h.f9a9620(unit);
    let head = unit + 0x1a8;
    let mut node = h.read_u64(head);
    if node != head {
        let heap = h.global(NODE_HEAP);
        loop {
            let next = h.read_u64(node);
            if next != 0 {
                let back = h.read_u64(node + 8);
                h.write_u64(back, next);
                let next2 = h.read_u64(node);
                let back = h.read_u64(node + 8);
                h.write_u64(next2 + 8, back);
            }
            h.write_u64(node + 8, 0);
            h.write_u64(node, 0);
            h.f1f1eb90(heap, node);
            node = next;
            if next == head {
                break;
            }
        }
    }
    h.f1cf44e0(unit);
    let pool = h.global(UNIT_POOL);
    h.f997a40(pool, unit, pool, pool + 0xc);
    let old = h.read_u32(unit + 0x10);
    let tag = ((old.wrapping_add(1) ^ old) & TAG_LOW) ^ old;
    h.write_u32(unit + 0x10, tag);
    let low = tag & TAG_LOW;
    let (list, count) = if low < TAG_LOW { (pool + 2, pool + 0xe) } else { (pool + 6, pool + 0x12) };
    let index = (tag >> 22) as u16;
    let first = h.read_u16(list);
    let first = if first != NO_UNIT {
        let pages = h.global(UNIT_PAGES) + ((first as u64) >> 4) * 8;
        let lo = h.read_u32(pages);
        let hi = h.read_u32(pages + 4);
        let xor_key = h.global(UNIT_XOR_KEY);
        let xor_key = h.read_u32(xor_key);
        let add_key = h.global(UNIT_ADD_KEY);
        let add_key = h.read_u32(add_key);
        let other = unit_address(lo, hi, xor_key, add_key, first).unwrap_or(0);
        h.write_u16(other + 0x16, index);
        h.read_u16(list)
    } else {
        first
    };
    h.write_u16(unit + 0x14, first);
    h.write_u16(unit + 0x16, NO_UNIT);
    h.write_u16(list, index);
    if list != pool {
        let tag = h.read_u32(unit + 0x10);
        h.write_u32(unit + 0x10, (!(tag >> 22)) << 22 | tag & TAG_LOW);
    }
    let n = h.read_u16(count);
    h.write_u16(count, n.wrapping_add(1));
    if low >= TAG_LOW {
        let tag = h.read_u32(unit + 0x10);
        let next = h.read_u16(unit + 0x14);
        let prev = h.read_u16(unit + 0x16);
        h.virtual_call(unit, 0, 0);
        h.write_u32(unit + 0x10, tag);
        h.write_u16(unit + 0x14, next);
        h.write_u16(unit + 0x16, prev);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    const UNIT: u64 = 0x10_0000;

    struct Frees {
        r: Recorder,
        memory: HashMap<u64, u64>,
        locals: u64,
    }

    impl Frees {
        fn value(&self, at: u64) -> u64 {
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            match at {
                // the list is empty (its head points at itself) unless the trace frees nodes
                a if a == UNIT + 0x1a8 => {
                    if self.r.traced.iter().any(|c| c.1 == 0x1f1eb90) { 0x20_0000 } else { UNIT + 0x1a8 }
                }
                // the list nodes: one after another back to the head, as many as the trace frees
                a if (0x20_0000..0x30_0000).contains(&a) && a % 0x100 == 0 => {
                    let n = self.r.traced.iter().filter(|c| c.1 == 0x1f1eb90).count() as u64;
                    let i = (a - 0x20_0000) / 0x100;
                    if i + 1 < n { a + 0x100 } else { UNIT + 0x1a8 }
                }
                // the pool list head: no unit; the tag's low part reaches 0x3fffff when the trace calls the unit
                a if a == UNIT + 0x10 => if self.r.traced.iter().any(|c| c.0 == 0x992730) { 0x3f_fffe } else { 5 },
                a if a == UNIT_POOL as u64 + 2 || a == UNIT_POOL as u64 + 6 => NO_UNIT as u64,
                _ => 0,
            }
        }
    }

    impl FreeHost for Frees {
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
        fn write_u8(&mut self, at: u64, value: u8) {
            self.memory.insert(at, value as u64);
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            self.memory.insert(at, value as u64);
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            self.memory.insert(at, value as u64);
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            // the nodes' links are cleared as the list empties; the recorder keeps its own order
            if !(0x20_0000..0x30_0000).contains(&at) {
                self.memory.insert(at, value);
            }
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn fae7140(&mut self, _: u64) {
            self.r.call(0x9925a9, 0xae7140);
        }
        fn f9f0b20(&mut self, _: u64) {
            self.r.call(0x9925c3, 0x9f0b20);
        }
        fn fab2260(&mut self, _: u64) {
            self.r.call(0x9925b1, 0xab2260);
        }
        fn f9a9620(&mut self, _: u64) {
            self.r.call(0x9925d0, 0x9a9620);
        }
        fn f1f1eb90(&mut self, _: u64, _: u64) {
            self.r.call(0x99260e, 0x1f1eb90);
        }
        fn f1cf44e0(&mut self, _: u64) {
            self.r.call(0x99261e, 0x1cf44e0);
        }
        fn f997a40(&mut self, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(0x99263a, 0x997a40);
        }
        fn virtual_call(&mut self, _: u64, offset: u32, _: u64) {
            assert_eq!(offset, 0);
            self.r.virtual_call(0x992730);
        }
    }

    pub(crate) fn check_unit_free(run: &Run) {
        let mut f = Frees { r: Recorder::new(run), memory: HashMap::new(), locals: 0x40_0000 };
        unit_free(&mut f, UNIT);
        f.r.check();
    }

    #[test]
    fn unit_frees_in_the_trace_format() {
        check_unit_free(&parse(
            "call 1 0 992580 99983b 9925a9:ae7140 9925b1:ab2260 9925c3:9f0b20 9925d0:9a9620 99261e:1cf44e0 \
             99263a:997a40\n",
            None,
        )[0]);
        check_unit_free(&parse(
            "call 1 0 992580 99983b 9925a9:ae7140 9925b1:ab2260 9925c3:9f0b20 9925d0:9a9620 99260e:1f1eb90 \
             99260e:1f1eb90 99261e:1cf44e0 99263a:997a40 992730:123456\n",
            None,
        )[0]);
    }

    #[test]
    fn the_tag_and_the_lists() {
        // tag 5 of index 3: low part 6, pushed on the first list (head +2, count +0xe), top bits inverted
        let mut f = Frees { r: Recorder::new(&parse("call 1 0 992580 0\n", None)[0]), memory: HashMap::new(),
                            locals: 0x40_0000 };
        f.memory.insert(UNIT + 0x10, (3 << 22) | 5);
        f.memory.insert(UNIT + 0x1a8, UNIT + 0x1a8);
        unit_free(&mut f, UNIT);
        assert_eq!(f.memory[&(UNIT + 0x10)], ((!3u32) << 22 | 6) as u64);
        assert_eq!(f.memory[&(UNIT_POOL as u64 + 2)], 3);
        assert_eq!(f.memory[&(UNIT_POOL as u64 + 0xe)], 1);
        assert_eq!(f.memory[&(UNIT + 0x14)], NO_UNIT as u64);
        assert_eq!(f.memory[&(UNIT + 0x16)], NO_UNIT as u64);
        assert_eq!(f.memory[&(UNIT + 0x39)], 8);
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
