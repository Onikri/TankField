//! Base98785 0x9bce80, singleton returned by 0x9c4750.
use hots_replay_core::sync_checksum::subsystems::{CatalogState, Field, Input};

/// 0x192b30 calls 0x9c0330. The supported replay path has no active
/// conversation. With +194, +178, +15c and +19c clear, 0x9d0080 leaves
/// the constructor state unchanged. Revisit when adding conversation natives.
pub(super) fn emit(emit: &mut impl FnMut(Input<'_>)) {
    let mut words = [0; 0x69];
    words[0x4c..=0x4e].fill(u32::MAX);
    words[0x58] = 1;
    words[0x61] = u32::MAX; // 0x27b1bb8

    // 0x9bf160, 0x9bead0, 0x9bed70 and 0x9beee0 hash bucket and
    // element counts even before allocation.
    let table = Field::Words(&[0, 0]);
    // 0x2023430 -> 0x5ec530 serializes the null index and low five bits.
    let handle = Field::Record(&[Field::Short(u16::MAX), Field::Byte(0x10)]);
    // 0x2d2fa0, 0x137f120 and 0x633ff0 write presence before an ID.
    let absent = Field::Byte(0);
    let list = Field::Word(0); // 0x9be7e0
    emit(Input::Catalog(&CatalogState {
        prefix: [table; 3],
        words: &words,
        at_22: [handle, table],
        at_3a: [absent, absent, list, list, absent],
        at_50: [absent; 3],
        at_5c: absent,
        at_62: absent,
        tail: &[],
    }));
}

/// Byte layout of 0x9bce80 after 0x9c0330.
#[test]
fn catalog_crc_initial_layout() {
    let mut bytes = [0; 136];
    bytes[33..36].copy_from_slice(&[0xff, 0xff, 0x10]);
    bytes[59..71].fill(0xff);
    bytes[82] = 1;
    bytes[107..111].fill(0xff);
    let mut actual = None;
    emit(&mut |input| actual = Some(input.checksum()));
    assert_eq!(actual, Some(Ok((0xe8, hots_replay_core::sync_checksum::crc32(&bytes)))));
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
