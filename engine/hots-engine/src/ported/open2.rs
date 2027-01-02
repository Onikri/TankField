use crate::rt::*;
#[allow(unused_imports)] use crate::{call, callp, port, tail};
/// Length of the string at `text`, at most `limit`. The original looks at 32 or 16 bytes at once where the processor can.
port!(0x1a3ed90, string_length(text: u64, limit: u64) -> u64 {
    let mut n = 0u64;
    while n != limit && rd::<u8>(text.wrapping_add(n)) != 0 { n += 1; }
    return n;
});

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
