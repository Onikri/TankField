//! CRC word 0x70 (`0xa1bbd0` -> `0xa18aa0`): the living effect contexts, oldest first. The list and the lives
//! are [`super::context_life`]; no count goes before them.

use super::{context_life::Contexts, unit_pool::UnitPool, StartupWorld};
use hots_replay_core::sync_checksum::subsystems::{Field, Input};

pub(super) fn checksum(contexts: &Contexts, startup: &StartupWorld, units: &UnitPool) -> Result<u32, String> {
    let bytes = contexts.sync_bytes(&mut |tag| super::effect_persistent::unit_location(startup, units, tag))?;
    Input::Objects(&[Field::Bytes(&bytes)])
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("effect node CRC: needs 0x{:x} live fields", rva.0))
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
