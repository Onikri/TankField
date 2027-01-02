//! Base98785 0xa93b30 virtual +118 and lists shared by 0x975640,
//! 0x9d5730 and 0xb687d0. Callers must supply native traversal order.
use super::{Chain, Field, Result};

/// 0xb22b80 (five words) and the shorter 0xb24f60 record (two).
pub struct NamedRow<'a, const N: usize> {
    pub key: Option<u32>,
    pub words: [u32; N],
    pub ids: &'a [u32],
}

/// 0xb770f0, embedded at behavior +88 and unit +178.
pub struct LinkedLists<'a> {
    pub ids: [&'a [u32]; 2],
    pub first: Option<&'a [NamedRow<'a, 5>]>,
    pub second: Option<&'a [NamedRow<'a, 2>]>,
}

/// 0xc11500 skips +24 and calls empty 0x9b2ac0 on +28.
pub struct BuffStack {
    pub at_20: u32,
    pub at_30: [u32; 7],
    pub at_4c: [u8; 4],
}

/// 0x26ee7b8 +118 -> 0xc1db10 -> 0xc10e70. Pass this as the payload
/// after Child::Behavior's initial 0x5edb50 catalog short.
pub struct Buff<'a> {
    pub at_18: u32,
    pub at_49: u8,
    pub at_4a: [u16; 17],
    pub link: Option<u16>,
    pub link_player: u8,
    pub at_78: [u8; 4],
    pub at_7c: u32,
    pub at_80: u8,
    pub lists: Field<'a>,
    pub stacks: &'a [BuffStack],
    pub at_d0: [u16; 17],
    pub at_f2: [u16; 2],
    pub at_f6: [u8; 2],
    pub at_f8: [u32; 3],
    pub at_104: [u32; 17],
    pub at_148: u32,
}

impl Chain {
    /// 0xb22d70 / 0xb24f60 -> 0x2d2fa0 and 0xb19c90.
    pub(super) fn named_rows<const N: usize>(&mut self, rows: &[NamedRow<'_, N>]) {
        self.count(rows.len());
        for row in rows {
            self.bytes(&[u8::from(row.key.is_some())]);
            if let Some(key) = row.key {
                self.word(key);
            }
            self.words(&row.words);
            self.words(row.ids);
            self.word(0);
        }
    }

    /// 0xb770f0 visits +10 and +20 before the pointers at +0 and +8.
    pub(super) fn linked_lists(&mut self, lists: &LinkedLists<'_>) {
        for ids in lists.ids {
            self.words(ids);
            self.word(0); // 0xb19ba0
        }
        self.bytes(&[u8::from(lists.first.is_some())]); // 0xb22d20
        if let Some(rows) = lists.first {
            self.named_rows(rows);
        }
        self.bytes(&[u8::from(lists.second.is_some())]); // 0xb24f10
        if let Some(rows) = lists.second {
            self.named_rows(rows);
        }
    }

    /// 0xa93f90 hashes +78 before setting its transient bit. 0xc10e70
    /// counts the actual ring independently of the stored +f2 short.
    pub(super) fn buff(&mut self, buff: &Buff<'_>) -> Result<()> {
        self.word(buff.at_18);
        self.bytes(&[buff.at_49]);
        for v in buff.at_4a {
            self.short(v);
        }
        self.field(Field::TaggedLink(buff.link, buff.link_player))?;
        self.bytes(&buff.at_78);
        self.word(buff.at_7c);
        self.bytes(&[buff.at_80]);
        self.field(buff.lists)?;
        self.count(buff.stacks.len());
        for stack in buff.stacks {
            self.word(stack.at_20);
            self.words(&stack.at_30);
            self.bytes(&stack.at_4c);
        }
        for v in buff.at_d0.into_iter().chain(buff.at_f2) {
            self.short(v);
        }
        self.bytes(&buff.at_f6);
        self.words(&buff.at_f8);
        self.words(&buff.at_104);
        self.word(buff.at_148);
        Ok(())
    }
}

/// 0xb770f0 distinguishes absent lists, present empty lists, and zero terminators.
#[test]
fn crc_behavior_lists() {
    let rows = [NamedRow {
        key: Some(3),
        words: [4, 5],
        ids: &[6],
    }];
    let lists = LinkedLists {
        ids: [&[1], &[2]],
        first: Some(&[]),
        second: Some(&rows),
    };
    let mut c = Chain(!0);
    c.field(Field::LinkedLists(&lists)).unwrap();
    let expected = super::crc_words(!0, &[1, 0, 2, 0]);
    let expected = super::crc_bytes(expected, &[1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1]);
    assert_eq!(c.0, super::crc_words(expected, &[3, 4, 5, 6, 0]));
}

/// 0xc10e70 -> 0xc11500. Verify widths and placement of the stack count.
#[test]
fn crc_behavior_buff() {
    let stacks = [BuffStack {
        at_20: 1,
        at_30: [2; 7],
        at_4c: [3; 4],
    }];
    let mut b = Buff {
        at_18: 0,
        at_49: 0,
        at_4a: [0; 17],
        link: None,
        link_player: 0xff,
        at_78: [0; 4],
        at_7c: 0,
        at_80: 0,
        lists: Field::Missing(0xb770f0),
        stacks: &stacks,
        at_d0: [0; 17],
        at_f2: [4, 5],
        at_f6: [6, 7],
        at_f8: [0; 3],
        at_104: [0; 17],
        at_148: 8,
    };
    let mut c = Chain(!0);
    assert_eq!(c.buff(&b), Err(super::Missing(0xb770f0)));
    b.lists = Field::LinkedLists(&LinkedLists {
        ids: [&[], &[]],
        first: None,
        second: None,
    });
    let mut bytes = vec![0; 39];
    bytes.extend([255, 255, 31]);
    bytes.extend([0; 19]);
    bytes.extend([1, 0, 0, 0, 1, 0, 0, 0]);
    bytes.extend([2, 0, 0, 0].repeat(7));
    bytes.extend([3; 4]);
    bytes.extend([0; 34]);
    bytes.extend([4, 0, 5, 0, 6, 7]);
    bytes.extend([0; 80]);
    bytes.extend([8, 0, 0, 0]);
    let mut c = Chain(!0);
    c.field(Field::Buff(&b)).unwrap();
    assert_eq!(c.0, super::crc_bytes(!0, &bytes));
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
