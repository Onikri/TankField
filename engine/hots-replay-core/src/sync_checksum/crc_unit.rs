//! Base98785 0xb687d0, following the two links and bytes in Child::Unit.
use super::{Chain, Field, Result};

/// Coordinates are decoded pairs (0xb6ce70 and the inlined loop at +d8).
/// Resolve all optional references before construction. Use Field::Missing
/// in Child::Unit::rest if no complete record is available.
pub struct UnitTail<'a> {
    pub at_60: [u32; 2],
    pub at_68: [u32; 14],
    pub at_a0: [u8; 4],
    pub location: Field<'a>,
    pub at_d0: [[u32; 2]; 4],
    pub at_f0: [u8; 2],
    pub at_f4: [u32; 14],
    pub at_1e0: u8,
    pub at_1e4: [u32; 6],
    pub at_168: Field<'a>,
    pub at_170: [u32; 2],
    /// 0xb770f0, 0xb9c3a0, 0x98f610, 0xb3c240, 0xb9cfb0, 0x201c0d0.
    pub children: [Field<'a>; 6],
    pub name_key: u32,
    pub at_218: Field<'a>,
    pub at_220: [u32; 30],
    pub at_298: u8,
    pub at_29c: [u32; 6],
    pub at_2e4: [u32; 2],
    pub at_2b4: u32,
    pub at_2d0: Option<&'a [u32]>,
    pub at_2d8: [u32; 3],
    /// 0xb75950, 0xaa3700, 0xa56120, 0xb74d00 and 0xb89a90.
    pub tail: [Field<'a>; 5],
}

impl Chain {
    /// 0xb687d0 visits +1e0 before +168 and +2e4 before +2b4.
    pub(super) fn unit_tail(&mut self, u: &UnitTail<'_>) -> Result<()> {
        self.words(&u.at_60);
        self.words(&u.at_68);
        self.bytes(&u.at_a0);
        self.field(u.location)?;
        for pair in &u.at_d0 {
            self.words(pair);
        }
        self.bytes(&u.at_f0);
        self.words(&u.at_f4);
        self.bytes(&[u.at_1e0]);
        self.words(&u.at_1e4);
        self.field(u.at_168)?;
        self.words(&u.at_170);
        self.records(&u.children)?;
        self.word(u.name_key);
        self.field(u.at_218)?;
        self.words(&u.at_220);
        self.bytes(&[u.at_298]);
        self.words(&u.at_29c);
        self.words(&u.at_2e4);
        self.word(u.at_2b4);
        self.bytes(&[u8::from(u.at_2d0.is_some())]);
        if let Some(words) = u.at_2d0 {
            self.count(words.len());
            self.words(words);
        }
        self.words(&u.at_2d8);
        self.records(&u.tail)
    }
}

/// 0xb687d0. A non-null empty +2d0 writes both presence and a zero count.
#[test]
fn crc_unit_tail_order() {
    use super::Missing;
    let mut u = UnitTail {
        at_60: [1; 2],
        at_68: [2; 14],
        at_a0: [3; 4],
        location: Field::Byte(4),
        at_d0: [[5; 2]; 4],
        at_f0: [6; 2],
        at_f4: [7; 14],
        at_1e0: 8,
        at_1e4: [9; 6],
        at_168: Field::Byte(10),
        at_170: [11; 2],
        children: [Field::Byte(12); 6],
        name_key: 13,
        at_218: Field::Byte(14),
        at_220: [15; 30],
        at_298: 16,
        at_29c: [17; 6],
        at_2e4: [18; 2],
        at_2b4: 19,
        at_2d0: Some(&[]),
        at_2d8: [20; 3],
        tail: [Field::Byte(21); 5],
    };
    let mut bytes = Vec::new();
    for (n, len, width) in [
        (1u32, 2, 4),
        (2, 14, 4),
        (3, 4, 1),
        (4, 1, 1),
        (5, 8, 4),
        (6, 2, 1),
        (7, 14, 4),
        (8, 1, 1),
        (9, 6, 4),
        (10, 1, 1),
        (11, 2, 4),
        (12, 6, 1),
        (13, 1, 4),
        (14, 1, 1),
        (15, 30, 4),
        (16, 1, 1),
        (17, 6, 4),
        (18, 2, 4),
        (19, 1, 4),
        (1, 1, 1),
        (0, 1, 4),
        (20, 3, 4),
        (21, 5, 1),
    ] {
        bytes.extend(n.to_le_bytes()[..width].repeat(len));
    }
    let mut c = Chain(!0);
    c.field(Field::UnitTail(&u)).unwrap();
    assert_eq!(c.0, super::crc_bytes(!0, &bytes));
    u.children[2] = Field::Missing(0x98f610);
    assert_eq!(c.unit_tail(&u), Err(Missing(0x98f610)));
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
