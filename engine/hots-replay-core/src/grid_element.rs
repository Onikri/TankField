//! A unit's grid element (Base98785): `0x9a8520(&out, unit)` ([`grid_element`]), the 12 bytes the grid keeps per
//! unit ([`crate::unit_grid::GridElement`]); called by the grid insert `0x9a8fa0`, the grid move `0x9aa2c0` and
//! `0x9aa3d0`.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0x9a8520..0x9a87a4`, jump table at `0x9a87a4` in the
//! order of [`LAUNCH_KIND`]).

use crate::effect_classes::{LAUNCH_KIND, LAUNCH_KIND_GLOBAL};
use crate::unit_grid::GridElement;

/// The engine calls.
pub trait ElementHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `[LAUNCH_KIND[kind]](&out, at)`: the unit's position (x, y) by the launch kind.
    fn launch_kind(&mut self, function: u32, out: u64, at: u64);
}

/// The catalog record of the unit's handle at `+0x18`, or `+0x20` when its `+0x39` is negative.
fn unit_record<H: ElementHost>(h: &mut H, unit: u64) -> u64 {
    // 0x9a8655..0x9a866e: signed byte at +0x39 selects the qword at +0x18/+0x20.
    let at = if (h.read_u8(unit + 0x39) as i8) < 0 { unit + 0x20 } else { unit + 0x18 };
    let handle = h.read_u64(at);
    // 0x9a8679/0x9a868e: object +0x70, then the 8-byte record pointer at the tagged index.
    let records = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(records + (handle & 0x1f) * 8)
}

/// A cell coordinate of a position: half of it (toward 0), its bits from 12 (u16).
fn cell(v: i32) -> u16 {
    ((v / 2) as u32 >> 12) as u16
}

fn element_word(index: u32, owner: u32, x: i32, y: i32, radius: u32) -> u32 {
    let class = ((radius.wrapping_add(0x3ff) as i32 >> 10) & 0xf) as u32;
    let sub = ((y >> 10) & 7) as u32 * 8 | ((x >> 10) & 7) as u32;
    (sub << 4 | (owner & 0xf)) << 14 | index | class << 24
}

/// Pack an element from known unit fields, with the flag nibble computed by the caller.
pub fn from_unit_fields(index: u16, owner: u8, [x, y]: [i32; 2], radius: u32, flags: u8) -> GridElement {
    GridElement {
        w0: element_word(u32::from(index), u32::from(owner), x, y, radius)
            | u32::from(flags & 0xf) << 28,
        x: cell(x),
        y: cell(y),
        radius,
    }
}

/// `0x9a8520(&out, unit)`: the position `(x, y)` by the launch kind (`[0x3366118]`, none above 15) on the unit's
/// `+0x60`; `x`, `y` = [`cell`]; the radius = the unit record's `+0xf4` when the unit's `+0x39` has bit 1 or 2, else
/// `+0xf0`; word 0 = the unit index (`tag +0x10 >> 22`) | the owner `+0x44 & 0xf` and the sub-cell
/// `(y >> 10 & 7) << 3 | (x >> 10 & 7)` from bit 14 | the radius class `((radius + 0x3ff) >> 10) & 0xf` from bit 24,
/// with bit 28 when `(record +0x48 | unit +0x2e4) & !unit +0x2e8` has bits only above 24, bit 29 for `+0x38 & 0x40`,
/// bit 30 for the object of `+0x20` (`+0x3a & 4`, else `+0x18`) with `+0xde & 8`, bit 31 for `+0x4c > 0`,
/// `+0x3c & 0x10` or `+0x41 & 0x10`.
pub fn grid_element<H: ElementHost>(h: &mut H, out: u64, unit: u64) -> GridElement {
    // 0x9a8534/0x9a853a clear words 0 and 2, 0x9a8536 forms the unit's point address.
    h.write_u32(out, 0);
    h.write_u32(out + 8, 0);
    let pos = h.local(8);
    h.write_u32(pos, 0);
    h.write_u32(pos + 4, 0);
    let kind = h.global(LAUNCH_KIND_GLOBAL); // 0x9a8540
    let kind = h.read_u32(kind);
    if kind <= 15 {
        h.launch_kind(LAUNCH_KIND[kind as usize], pos, unit + 0x60);
    }
    let x = h.read_u32(pos) as i32;
    let y = h.read_u32(pos + 4) as i32;
    // 0x9a8641 and 0x9a8651 store the computed u16 cell coordinates.
    h.write_u16(out + 4, cell(x));
    h.write_u16(out + 6, cell(y));
    let flags = h.read_u8(unit + 0x39);
    let record = unit_record(h, unit);
    // 0x9a8681/0x9a8696 select the radius dword; 0x9a86a4 stores it.
    let radius = h.read_u32(record + if flags & 6 != 0 { 0xf4 } else { 0xf0 });
    h.write_u32(out + 8, radius);
    let index = h.read_u32(unit + 0x10) >> 22; // 0x9a86a9
    h.write_u32(out, index);
    let owner = u32::from(h.read_u8(unit + 0x44)); // 0x9a86d6
    let mut w0 = element_word(index, owner, x, y, radius);
    h.write_u32(out, w0);
    let record = unit_record(h, unit);
    // 0x9a8719/0x9a8721/0x9a8727 load the three dwords.
    let mask = (h.read_u32(record + 0x48) | h.read_u32(unit + 0x2e4)) & !h.read_u32(unit + 0x2e8);
    if mask & 0xff00_0000 != 0 && mask & 0xff_ffff == 0 {
        w0 |= 1 << 28;
        h.write_u32(out, w0);
    }
    if h.read_u8(unit + 0x38) & 0x40 != 0 { // 0x9a8745
        w0 |= 1 << 29;
        h.write_u32(out, w0);
    }
    // 0x9a8751..0x9a876a: select the second link and test its object's flag byte.
    let at = if h.read_u8(unit + 0x3a) & 4 != 0 { unit + 0x20 } else { unit + 0x18 };
    let object = h.read_u64(at) & !0x1f;
    if h.read_u8(object + 0xde) & 8 != 0 {
        w0 |= 1 << 30;
        h.write_u32(out, w0);
    }
    // 0x9a8779, 0x9a877f, 0x9a8785 test the three flag bytes.
    if h.read_u8(unit + 0x4c) as i8 > 0 || h.read_u8(unit + 0x3c) & 0x10 != 0 || h.read_u8(unit + 0x41) & 0x10 != 0 {
        w0 |= 1 << 31;
        h.write_u32(out, w0);
    }
    GridElement { w0, x: cell(x), y: cell(y), radius }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};
    use std::collections::HashMap;

    /// The return addresses of the launch kind calls, in kind order.
    const KIND_SITES: [u32; 16] = [
        0x9a8572, 0x9a8581, 0x9a8590, 0x9a859f, 0x9a85ae, 0x9a85bd, 0x9a85c9, 0x9a85d5, 0x9a85e1, 0x9a85ed, 0x9a85f9,
        0x9a8605, 0x9a8611, 0x9a861d, 0x9a8629, 0x9a8635,
    ];
    const UNIT: u64 = 0x10_0000;
    const OUT: u64 = 0x20_0000;

    struct Elements {
        r: Option<Recorder>,
        memory: HashMap<u64, u64>,
        locals: u64,
        /// (x, y) the launch kind gives
        pos: (i32, i32),
    }

    impl Elements {
        fn value(&self, at: u64) -> u64 {
            if let Some(v) = self.memory.get(&at) {
                return *v;
            }
            if at == LAUNCH_KIND_GLOBAL as u64 {
                // the kind whose function the trace calls (none: above 15)
                return self.r.as_ref().map_or(14, |r| {
                    r.traced.first().and_then(|c| LAUNCH_KIND.iter().position(|&f| f == c.1)).map_or(16, |k| k as u64)
                });
            }
            0
        }
    }

    impl ElementHost for Elements {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.value(at) as u8
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.value(at) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.value(at)
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            self.memory.insert(at, value as u64);
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            self.memory.insert(at, value as u64);
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            self.locals += bytes.max(8) as u64;
            self.locals
        }
        fn launch_kind(&mut self, function: u32, out: u64, _: u64) {
            let kind = LAUNCH_KIND.iter().position(|&f| f == function).unwrap();
            if let Some(r) = &mut self.r {
                r.call(KIND_SITES[kind], function);
            }
            self.memory.insert(out, self.pos.0 as u32 as u64);
            self.memory.insert(out + 4, self.pos.1 as u32 as u64);
        }
    }

    pub(crate) fn check_grid_element(run: &Run) {
        let mut e = Elements { r: Some(Recorder::new(run)), memory: HashMap::new(), locals: 0x40_0000, pos: (0, 0) };
        grid_element(&mut e, OUT, UNIT);
        e.r.unwrap().check();
    }

    #[test]
    fn grid_elements_in_the_trace_format() {
        check_grid_element(&parse("call 1 0 9a8520 9a8fd0 9a8629:316030\n", None)[0]);
        check_grid_element(&parse("call 1 0 9a8520 9a8fd0 9a8572:3156a0\n", None)[0]);
    }

    #[test]
    fn the_element_words() {
        // a unit at (0x123456, -0x2000), index 5, owner 3, radius 0x800 from +0xf0, +0x38 bit 6
        let mut e = Elements { r: None, memory: HashMap::new(), locals: 0x40_0000, pos: (0x123456, -0x2000) };
        let handle = 0x3000_0001u64;
        e.memory.insert(UNIT + 0x18, handle);
        e.memory.insert(0x3000_0000 + 0x70, 0x5000);
        e.memory.insert(0x5008, 0x6000);
        e.memory.insert(0x6000 + 0xf0, 0x800);
        e.memory.insert(UNIT + 0x10, 5 << 22 | 77);
        e.memory.insert(UNIT + 0x44, 0x13);
        e.memory.insert(UNIT + 0x38, 0x40);
        let el = grid_element(&mut e, OUT, UNIT);
        let x = 0x123456i32;
        let y = -0x2000i32;
        assert_eq!(el.x, ((x / 2) as u32 >> 12) as u16);
        assert_eq!(el.y, ((y / 2) as u32 >> 12) as u16);
        let sub = (((y >> 10) & 7) << 3 | ((x >> 10) & 7)) as u32;
        assert_eq!(el.w0, (sub << 4 | 3) << 14 | 5 | 2 << 24 | 1 << 29);
        assert_eq!(el.radius, 0x800);
        assert_eq!(e.memory[&OUT], el.w0 as u64);
        assert_eq!(e.memory[&(OUT + 4)], el.x as u64);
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
