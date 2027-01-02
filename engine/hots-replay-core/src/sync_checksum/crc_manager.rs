//! Base98785 0x9f6960 (+2628 and +2630) and 0xa8b790 (+130).
use super::Chain;

#[derive(Clone, Copy)]
pub struct DataTable<'a> {
    pub buckets: u32,
    /// 0xbf77c0 visits buckets in ascending order, starting after the tail.
    pub entries: &'a [DataEntry],
}

pub struct DataEntry {
    pub key_hash: Option<u32>,
    pub kind: u8,
    pub managed: u32,
    pub value: u32,
}

impl Chain {
    /// 0xbf7740 writes a full word for table presence. The interned string
    /// presence flag (0x2d2fa0) and type at +14 (0xbf77c0) are single bytes.
    pub(super) fn data_table(&mut self, table: Option<DataTable<'_>>) {
        self.word(u32::from(table.is_some()));
        let Some(table) = table else { return };
        self.word(table.buckets);
        self.count(table.entries.len());
        for entry in table.entries {
            self.bytes(&[u8::from(entry.key_hash.is_some())]);
            if let Some(key) = entry.key_hash {
                self.word(key);
            }
            self.bytes(&[entry.kind]);
            self.word(entry.managed);
            self.word(entry.value);
        }
    }
}

/// 0xbf7740 -> 0xbf77c0 -> 0x2d2fa0, including an absent interned key.
#[test]
fn crc_manager_table_byte_layout() {
    use super::super::crc32;
    use super::{Field, Input, Missing};
    let entries = [
        DataEntry {
            key_hash: Some(0x04030201),
            kind: 28,
            managed: 1,
            value: 7,
        },
        DataEntry {
            key_hash: None,
            kind: 14,
            managed: 0,
            value: 9,
        },
    ];
    let table = Field::DataTable(Some(DataTable {
        buckets: 16,
        entries: &entries,
    }));
    let fields = [Field::DataTable(None), table];
    let bytes = [
        0, 0, 0, 0, 1, 0, 0, 0, 16, 0, 0, 0, 2, 0, 0, 0, 1, 1, 2, 3, 4, 28, 1, 0, 0, 0, 7, 0, 0, 0,
        0, 14, 0, 0, 0, 0, 9, 0, 0, 0,
    ];
    let mut chain = Chain(!0);
    chain.records(&fields).unwrap();
    assert_eq!(!chain.0, crc32(&bytes));
    let mut sections = [table; 7];
    sections[2] = Field::Missing(0x9f8d10);
    let input = Input::ManagerA8(
        &[0; 23],
        Field::Short(0),
        &[],
        &sections,
        [0; 2],
        Field::Word(0),
    );
    assert_eq!(input.checksum(), Err(Missing(0x9f8d10)));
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
