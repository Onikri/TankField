//! [сессия sim-host, 2026-12-04] Initialize the replay's RNG and client lobby mapping from archive inputs.

use super::{integer, StormReplay, WireError};
use hots_replay_core::{
    random::{match_seed, seeded_streams, EngineRandom, LobbySlotRace, RandomTable, STREAM_COUNT},
    sync_checksum::{client_tables, ClientSync, LobbyError, MapPlayer},
};
use thiserror::Error;

pub struct ReplayStartup {
    pub lobby_random_seed: u32,
    pub match_seed: u32,
    pub streams: [EngineRandom; STREAM_COUNT],
    pub client: ClientSync,
}

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("replay.initData: {0}")]
    Lobby(#[from] WireError),
    #[error("map player assignment: {0:?}")]
    MapPlayers(LobbyError),
}

impl StormReplay {
    /// State before loop-zero input. The supplied random table and player list must come
    /// from the executable and the MapInfo for this replay's build and battleground.
    pub fn startup(
        &self,
        random: &RandomTable,
        map_players: &[MapPlayer],
    ) -> Result<ReplayStartup, StartupError> {
        let lobby_random_seed = integer(self.lobby_state(), "m_randomSeed")?;
        let slots = self.lobby_slots()?;
        let races = slots
            .iter()
            .zip(self.lobby_slot_values()?)
            .map(|(slot, raw)| {
                let race = &raw["m_racePref"]["m_race"];
                let race_pref = if race.is_null() {
                    None
                } else {
                    Some(
                        u8::try_from(integer(&raw["m_racePref"], "m_race")?)
                            .map_err(|_| WireError::Field("m_race"))?,
                    )
                };
                Ok(LobbySlotRace {
                    control: slot.control,
                    race_pref,
                })
            })
            .collect::<Result<Vec<_>, WireError>>()?;
        let match_seed = match_seed(random, lobby_random_seed, &races);
        let (players, slots) =
            client_tables(&slots, map_players).map_err(StartupError::MapPlayers)?;
        Ok(ReplayStartup {
            lobby_random_seed,
            match_seed,
            streams: seeded_streams(match_seed),
            client: ClientSync {
                session_hash: self.lobby_hash,
                players,
                tick: 0,
                // Initial values stored by the client constructor at 0x1320ff4 and 0x13213bb.
                command_crc: u32::MAX,
                previous: u32::MAX,
                messages: Vec::new(),
                slots,
            },
        })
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
