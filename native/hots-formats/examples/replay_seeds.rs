//! Prints the random-related values of a replay's initData (m_randomValue of the game description and the
//! lobby state's m_randomSeed) and the lobby slots that consume draws of the lobby generator before the
//! match seed (engine `0x1347bb0`: one draw per slot with m_control >= 2 and no m_racePref.m_race).
//!
//!   cargo run -p hots-formats --example replay_seeds -- <replay> <protocol.json> [<replay> ...]
use hots_formats::stormreplay::{ReplaySchema, SchemaPolicy, StormReplay};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let schema: ReplaySchema =
        serde_json::from_str(&std::fs::read_to_string(&args[1]).expect("protocol")).expect("schema");
    for path in std::iter::once(&args[0]).chain(args.iter().skip(2)) {
        let replay = match StormReplay::open(path, &schema, SchemaPolicy::CompatibilityProbe) {
            Ok(replay) => replay,
            Err(error) => {
                println!("{path}: {error}");
                continue;
            }
        };
        let lobby = &replay.init_data["m_syncLobbyState"];
        let slots = lobby["m_lobbyState"]["m_slots"].as_array().cloned().unwrap_or_default();
        let mut draws = 0;
        let mut rows = Vec::new();
        for slot in &slots {
            let control = slot["m_control"].as_i64().unwrap_or(-1);
            let race = &slot["m_racePref"]["m_race"];
            if control >= 2 && race.is_null() {
                draws += 1;
            }
            rows.push(format!(
                "c{} o{} r{} w{}",
                control, slot["m_observe"], race, slot["m_workingSetSlotId"]
            ));
        }
        println!(
            "m_randomValue {} lobby m_randomSeed {} slots {} predicted_draws {}",
            replay.random_seed,
            lobby["m_lobbyState"]["m_randomSeed"],
            slots.len(),
            draws
        );
        println!("  {}", rows.join(" | "));
        if std::env::var_os("SEEDS_VERBOSE").is_some() {
            let descriptions = &lobby["m_gameDescription"]["m_slotDescriptions"];
            if let Some(first) = descriptions.as_array().and_then(|d| d.first()) {
                println!("  slot description 0: {first}");
            }
        }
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
