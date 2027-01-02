//! Embedded records of 0xa8b790, in the order visited by 0xa8b360.
use super::{Chain, DataTable, Field, Result};

/// 0xa8b790. The two 0xa362f0 object fields can still be unresolved.
pub struct TriggerEntry<'a> {
    pub header: [u32; 2],
    pub objects: [Field<'a>; 2],
    pub flags: u32,
    pub at_28: [u8; 2],
    pub at_30: [u32; 5],
    pub link: Option<u16>,
    pub at_50: [u32; 9],
    pub at_74: u16,
    pub at_78: [u32; 32],
    pub at_f8: [u32; 11],
    pub at_124: [u32; 3],
    pub table: Option<DataTable<'a>>,
    pub at_138: [u32; 13],
}

impl Chain {
    /// 0x9f5e60 visits +74 before +70 for both 0xa8b790 and 0x9f5e60 standalone.
    pub(super) fn table_a4(&mut self, values: &[u32; 32]) {
        self.words(&values[..28]);
        self.word(values[29]);
        self.word(values[28]);
        self.words(&values[30..]);
    }

    /// 0xa8bbf0 hashes the low bytes of two sign-extended ints. The
    /// 0xbf7740 table at +130 precedes the three words at +124.
    pub(super) fn trigger_entry(&mut self, entry: &TriggerEntry<'_>) -> Result<()> {
        self.words(&entry.header);
        self.records(&entry.objects)?;
        self.word(entry.flags);
        self.bytes(&entry.at_28);
        self.words(&entry.at_30);
        self.short(entry.link.unwrap_or(u16::MAX)); // 0x5ed2b0
        self.words(&entry.at_50);
        self.short(entry.at_74);
        self.table_a4(&entry.at_78);
        self.words(&entry.at_f8); // 0x9f6730
        self.data_table(entry.table);
        self.words(&entry.at_124);
        self.words(&entry.at_138);
        Ok(())
    }
}

/// 0xa8b790 checked against the individual fields of Child::Entry.
#[test]
fn crc_trigger_sections() {
    use super::{Child, Input, Missing};
    let mut entry = TriggerEntry {
        header: [1, 2],
        objects: [Field::Missing(0xa362f0), Field::Byte(4)],
        flags: 5,
        at_28: [0xff, 0x80],
        at_30: [6; 5],
        link: None,
        at_50: [7; 9],
        at_74: 8,
        at_78: std::array::from_fn(|i| i as u32),
        at_f8: [9; 11],
        at_124: [10; 3],
        table: None,
        at_138: [11; 13],
    };
    assert_eq!(
        Input::Objects(&[Field::TriggerEntry(&entry)]).checksum(),
        Err(Missing(0xa362f0))
    );
    entry.objects[0] = Field::Byte(3);
    let mut reordered = entry.at_78;
    reordered.swap(28, 29);
    let section = [
        Field::Bytes(&[255, 128]),
        Field::Words(&[6; 5]),
        Field::Short(65535),
        Field::Words(&[7; 9]),
        Field::Short(8),
    ];
    let expected = Child::Entry {
        header: entry.header,
        objects: entry.objects,
        flags: entry.flags,
        sections: [
            Field::Record(&section),
            Field::Words(&reordered),
            Field::Words(&[9; 11]),
            Field::Word(0),
        ],
        at_124: entry.at_124,
        at_138: entry.at_138,
    };
    assert_eq!(
        Input::Objects(&[Field::TriggerEntry(&entry)]).checksum(),
        Input::Objects(&[Field::Child(&expected)]).checksum()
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
