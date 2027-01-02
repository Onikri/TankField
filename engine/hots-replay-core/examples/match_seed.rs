//! Match seed of the engine for a lobby random seed and a number of drawing slots, and the state every
//! synchronized stream gets from it (`acc packed`), to compare with the streams in a dumped image.
//!
//!   cargo run -p hots-replay-core --example match_seed -- <HeroesOfTheStorm_x64.exe> <lobby m_randomSeed> <drawing slots>
use hots_replay_core::random::{match_seed, EngineRandom, LobbySlotRace, RandomTable, TABLE_RVA_98785};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&args[0]).expect("executable");
    let table = RandomTable::from_executable(&bytes, TABLE_RVA_98785).expect("table");
    let seed: u32 = args[1].parse().expect("seed");
    let drawing: usize = args[2].parse().expect("slots");
    let slots = vec![LobbySlotRace { control: 2, race_pref: None }; drawing];
    let match_seed = match_seed(&table, seed, &slots);
    let stream = EngineRandom::seeded(match_seed);
    println!("{} {:08x} {:08x}", match_seed, stream.acc, stream.packed);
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
