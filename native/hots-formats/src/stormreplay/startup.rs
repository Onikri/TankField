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
