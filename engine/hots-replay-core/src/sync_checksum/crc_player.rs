//! Base98785 0x9d5730 after Child::Player's +44 word.
use super::{Chain, Field, Result};

/// 0x9d54b0, reached via a 0x40-byte slot at player +380.
pub struct PlayerRow<'a> {
    pub id: u32,
    pub values: &'a [u64],
    pub counters: [u64; 4],
}

/// 0x9d5730. Catalog references are resolved indices (+40), with None
/// reserved for a known null. Byte arrays at +128 and +178 have separate
/// +140 and +190 words which are not the byte lengths.
pub struct PlayerTail<'a> {
    pub links: [Option<u16>; 10],
    pub at_58: u32,
    pub at_f0: [u32; 2],
    pub at_f8: &'a [(u32, Option<u16>)],
    pub at_110: &'a [[u32; 2]],
    pub at_140: u32,
    pub at_128: &'a [u8],
    pub at_148: &'a [u8],
    pub at_160: &'a [u32],
    pub at_190: u32,
    pub at_178: &'a [u8],
    pub at_198: u32,
    pub at_19c: u8,
    pub indexed_key: u32,
    pub interned_keys: &'a [Option<u32>],
    pub at_1b8: &'a [u32],
    pub at_1d8: [u32; 2],
    pub lists: [Field<'a>; 2],
    pub at_200: &'a [([u32; 3], u8, u32)],
    pub at_218: &'a [u64],
    pub at_230: &'a [u64; 40],
    pub at_370: &'a [PlayerRow<'a>],
    pub at_388: [u32; 4],
}

impl Chain {
    /// 0x9d5730 -> 0x5ece30, 0x5ec9b0, 0x5ed130..0x5ed670,
    /// 0x5ec6b0, 0x2e3e50, 0x2d2fa0, 0xbf65d0 and 0x9d54b0.
    pub(super) fn player_tail(&mut self, p: &PlayerTail<'_>) -> Result<()> {
        for (i, link) in p.links.iter().enumerate() {
            if i == 2 {
                self.word(p.at_58);
            }
            self.short(link.unwrap_or(u16::MAX));
        }
        self.words(&p.at_f0);
        self.count(p.at_f8.len());
        for &(id, link) in p.at_f8 {
            self.word(id);
            self.short(link.unwrap_or(u16::MAX));
        }
        self.count(p.at_110.len());
        for pair in p.at_110 {
            self.words(pair);
        }
        self.word(p.at_140);
        self.bytes(p.at_128);
        self.count(p.at_148.len());
        self.bytes(p.at_148);
        self.count(p.at_160.len());
        self.words(p.at_160);
        self.word(p.at_190);
        self.bytes(p.at_178);
        self.word(p.at_198);
        self.bytes(&[p.at_19c]);
        self.word(p.indexed_key);
        self.count(p.interned_keys.len());
        for key in p.interned_keys {
            self.bytes(&[u8::from(key.is_some())]);
            if let Some(key) = key {
                self.word(*key);
            }
        }
        self.count(p.at_1b8.len());
        self.words(p.at_1b8);
        self.words(&p.at_1d8);
        self.records(&p.lists)?;
        self.count(p.at_200.len());
        for (words, flag, last) in p.at_200 {
            self.words(words);
            self.bytes(&[*flag]); // 0x634fb0
            self.word(*last);
        }
        self.count(p.at_218.len());
        for value in p.at_218.iter().chain(p.at_230) {
            self.bytes(&value.to_le_bytes());
        }
        self.count(p.at_370.len());
        for row in p.at_370 {
            self.player_row(row);
        }
        self.words(&p.at_388);
        Ok(())
    }

    /// 0x9d54b0. Dword loads at 0x9d55d0..0x9d55df skip the high halves.
    fn player_row(&mut self, row: &PlayerRow<'_>) {
        self.word(row.id);
        self.count(row.values.len());
        for value in row.values {
            self.bytes(&value.to_le_bytes());
        }
        for counter in row.counters {
            self.word(counter as u32);
        }
    }
}

/// 0x9d5730 -> 0x9d54b0 includes both halves of dynamic values.
#[test]
fn crc_player_row_widths() {
    let mut c = Chain(!0);
    c.player_row(&PlayerRow {
        id: 8,
        values: &[0x1122334455667788],
        counters: [1 << 32, 2, 3, u64::MAX],
    });
    assert_eq!(
        c.0,
        super::crc_words(!0, &[8, 1, 0x55667788, 0x11223344, 0, 2, 3, u32::MAX])
    );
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
