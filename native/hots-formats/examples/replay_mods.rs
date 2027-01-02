//! The packages a replay's match was opened with (no names of players are printed).
use hots_formats::stormreplay::{ReplaySchema, StormReplay};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let schema: ReplaySchema = serde_json::from_slice(&std::fs::read(args.next().ok_or("schema")?)?)?;
    for path in args {
        let r = StormReplay::open(&path, &schema, hots_formats::stormreplay::SchemaPolicy::CompatibilityProbe)?;
        let handles: Vec<String> = r.details["m_cacheHandles"].as_array().into_iter().flatten().map(|h| h.to_string().chars().take(60).collect()).collect(); println!("{}\n  sum {:x} blizzard {}\n  mods {}\n  handles {}", r.details["m_title"], r.init_data["m_syncLobbyState"]["m_gameDescription"]["m_modFileSyncChecksum"].as_u64().unwrap_or(0), r.details["m_isBlizzardMap"], r.details["m_modPaths"], handles.len());
    }
    Ok(())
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
