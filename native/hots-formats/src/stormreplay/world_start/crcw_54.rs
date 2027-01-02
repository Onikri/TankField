//! Base98785 0x054, 0x9d9400 -> 0x9d4d50 -> 0x9d5730 for indices 0 through 15.
//! There is no live-player filter, count prefix or free list. The header uses
//! +0/+4 u32, +8 decoded pair (0x9d0e10), +10..+18 u32, +1c..+22 bytes,
//! +24..+44 u32. `PlayerTail` covers the resolved links at +48..+98, +58
//! and +f0 onward, including dynamic +380 rows (0x9d54b0), and +38c..+394.
//! 0x9d84e0 follows the players (five decoded words at 0x35c92e8), then 16
//! 17-byte rows from 0x35c9b00, bytes 0x35c8cd0 and 0x35c8cd8, and dword
//! 0x35c8cd4. The mix stored to 0x35c9c14/16 is a side effect of hashing.
//! `StartupWorld::players` / `lobby_loadouts` and `ReplayNativeWorld::player_loadouts`
//! cover identity and catalog selections. Supply the live CPlayer flags,
//! decoded resource/counter fields, lists, and global rows separately.

use super::catalog_link_order::CatalogLinkOrder;
use super::data_table::key_hash;
use super::StartupWorld;
use hots_replay_core::sync_checksum::subsystems::{Child, Field, Input, PlayerBanks};
use std::collections::BTreeMap;

/// Static catalog/loadout inputs of the CPlayer word: reward and hero-mastery
/// bitsets (`0x9e16c0`, `0x9e1420`) resolved in the engine's catalog link order.
pub(super) struct StaticData {
    reward_count: u32,
    rewards: [Vec<u8>; 16],
    hero_count: u32,
    masteries: [Vec<u8>; 16],
}

impl StaticData {
    pub(super) fn new(startup: &StartupWorld) -> Result<Self, String> {
        let order = startup
            .script_catalog
            .link_order
            .as_ref()
            .ok_or("0x9e16c0: catalog link order is missing")?;
        let catalog_index = |name: &str| {
            (0..128u32).find(|&index| CatalogLinkOrder::catalog_name(index) == Some(name))
        };
        let reward_index = catalog_index("Reward").ok_or("Reward catalog index")?;
        let hero_index = catalog_index("Hero").ok_or("Hero catalog index")?;
        let reward_links = order.links(reward_index)?;
        let hero_links = order.links(hero_index)?;
        let reward_count =
            u32::try_from(reward_links.len()).map_err(|_| "Reward catalog too large")?;
        let hero_count = u32::try_from(hero_links.len()).map_err(|_| "Hero catalog too large")?;

        let mut reward_hashes = BTreeMap::new();
        for (index, name) in reward_links.iter().enumerate() {
            reward_hashes.insert(key_hash(name.as_bytes()), index as u32);
        }
        let mut hero_attributes = BTreeMap::new();
        for (index, id) in hero_links.iter().enumerate() {
            if let Ok(attribute) = startup.script_catalog.get("hero", id, "AttributeId") {
                if !attribute.is_empty() {
                    hero_attributes
                        .entry(attribute.to_owned())
                        .or_insert(index as u32);
                }
            }
        }

        let rewards = std::array::from_fn(|player| {
            let mut bytes = vec![0u8; (reward_links.len() + 7) / 8];
            for &hash in &startup.lobby_rewards[player] {
                if let Some(&index) = reward_hashes.get(&hash) {
                    let index = index as usize;
                    if index < reward_links.len() {
                        bytes[index >> 3] |= 1 << (index & 7);
                    }
                }
            }
            bytes
        });
        let masteries = std::array::from_fn(|player| {
            let mut bytes = vec![0u8; hero_links.len()];
            for (attribute, &tier) in &startup.lobby_mastery[player] {
                if let Some(&index) = hero_attributes.get(attribute) {
                    let index = index as usize;
                    if index < bytes.len() {
                        bytes[index] = u8::try_from(tier).unwrap_or(255);
                    }
                }
            }
            bytes
        });
        Ok(Self { reward_count, rewards, hero_count, masteries })
    }
}

/// One row of `CPlayer+0x370` (stride 0x40): the time of the last sample and the ring of values.
#[derive(Clone)]
pub(super) struct SnapshotRow {
    pub(super) time: i32,
    pub(super) values: Vec<u64>,
    /// `+0x20` head, `+0x28` tail, `+0x30` count, `+0x38` capacity, as serialized.
    pub(super) ring: [u32; 4],
}

impl SnapshotRow {
    /// The push of `0xa16f10`: a full ring overwrites at the tail, and the head then moves past it.
    pub(super) fn push(&mut self, value: u64) {
        let [mut head, mut tail, mut count, capacity] = self.ring;
        if count != capacity && (self.values.len() as u32) < capacity {
            self.values.insert((tail as usize).min(self.values.len()), value);
        } else if let Some(slot) = self.values.get_mut(tail as usize) {
            *slot = value;
        }
        if count != 0 && head == tail {
            head = if head + 1 == capacity { 0 } else { head + 1 };
            count -= 1;
            if count == 0 {
                (head, tail) = (0, 0);
            }
        }
        tail = if tail + 1 == capacity { 0 } else { tail + 1 };
        self.ring = [head, tail, count + 1, capacity];
    }
}

/// The player lists of `0xaada50` from the cost registrations: an entry is made by its first cost (a charge as
/// `ChargeList::start`, a cooldown at TimeStart) and appended at the tail (`0xb23540` / `0xb258a0`); each
/// registration links at the tail of its entry's listeners (`0xb234a0` / `0xb25810`). The player update ticks them
/// (`0xb23670`, `0xb25940`); only lists that the tick leaves unchanged are taken.
pub(super) fn player_lists(
    rows: &[(u8, u32, super::ability_costs::PlayerCost)],
    player: usize,
) -> Result<(Vec<(super::charge_list::Entry, Vec<u32>)>, Vec<(String, i32, Vec<u32>)>), String> {
    use super::ability_costs::PlayerCost;
    let mut charges: Vec<(super::charge_list::Entry, Vec<u32>)> = Vec::new();
    let mut cooldowns: Vec<(String, i32, Vec<u32>)> = Vec::new();
    for (_, row, cost) in rows.iter().filter(|(owner, ..)| usize::from(*owner) == player) {
        match cost {
            PlayerCost::Charge(charge) if charge.applies() => {
                if let Some((_, rows)) = charges.iter_mut().find(|(entry, _)| entry.link == charge.link) {
                    rows.push(*row);
                    continue;
                }
                let mut list = super::charge_list::ChargeList::default();
                list.start(charge);
                let entry = list.entries.pop().ok_or("CPlayer CRC: 0xaada50 player charge")?;
                if entry.used != 0 {
                    return Err("CPlayer CRC: 0xb23670 restoring a player charge".into());
                }
                charges.push((entry, vec![*row]));
            }
            PlayerCost::Charge(_) => {}
            PlayerCost::Cooldown { link, time_start } => {
                if link.is_empty() {
                    continue;
                }
                if *time_start != 0 {
                    return Err("CPlayer CRC: 0xb25940 ticking a player cooldown".into());
                }
                match cooldowns.iter_mut().find(|(entry, ..)| entry == link) {
                    Some((_, _, rows)) => rows.push(*row),
                    None => cooldowns.push((link.clone(), 0, vec![*row])),
                }
            }
            PlayerCost::Unknown => return Err("CPlayer CRC: 0xb12100 rows of an OffCost charge at Player".into()),
        }
    }
    Ok((charges, cooldowns))
}

/// The live fields of one `CPlayer` that change as the match goes.
pub(super) struct Live<'a> {
    /// `+0x218`, the custom score values.
    pub(super) custom: Vec<u64>,
    /// `+0x230`, the builtin `EScoreValue` qwords.
    pub(super) scores: [u64; 40],
    /// `+0x24..+0x38`.
    pub(super) at_24: [u32; 6],
    /// `+0x58`, the hero unit (`PlayerSetHeroUnit`, `0x20c2e60`).
    pub(super) hero: u32,
    /// `+0x110`, the revivable units as (tag, 0) in the order they were added (`0x9db5f0` / `0x9dfbd0`).
    pub(super) revivable: Vec<[u32; 2]>,
    /// `+0x178`/`+0x190`: the catalog links of the talents `PlayerAddTalent` (`0x20bc6f0` -> `0x9db640`) set.
    pub(super) talents: Vec<u16>,
    /// `+0x1e0`, the player's charge list, first entry first, each with the registration rows listening.
    pub(super) charges: Vec<(super::charge_list::Entry, Vec<u32>)>,
    /// `+0x1f0`, the cooldown list: (link, remaining and total, listening rows).
    pub(super) cooldowns: Vec<(String, i32, Vec<u32>)>,
    /// `+0x1b8`, the camera follow group (`0x9e2850`).
    pub(super) follow_group: &'a [u32],
    /// `+0x370`, the snapshot score rows.
    pub(super) rows: &'a [SnapshotRow],
    /// `+0x388`, the UncontestedCombatTime timer.
    pub(super) uncontested_timer: u32,
}

struct OwnedPlayer {
    header: [u32; 2],
    decoded: [u32; 2],
    at_10: [u32; 3],
    flags: [u8; 7],
    at_24: [u32; 9],
    tail: Vec<u8>,
}

impl State for OwnedPlayer {
    fn player(&self, _index: usize) -> Result<Player<'_>, String> {
        Ok(Player {
            header: self.header,
            decoded: self.decoded,
            at_10: self.at_10,
            flags: self.flags,
            at_24: self.at_24,
            tail: Field::Bytes(&self.tail),
        })
    }

    fn tail(&self) -> Result<([u32; 5], &[[u8; 17]; 16], [u8; 2], u32), String> {
        Err("unused".into())
    }
}

struct LiveState {
    players: Vec<OwnedPlayer>,
    decoded: [u32; 5],
    rows: [[u8; 17]; 16],
    flags: [u8; 2],
    word: u32,
}

impl State for LiveState {
    fn player(&self, index: usize) -> Result<Player<'_>, String> {
        self.players[index].player(index)
    }

    fn tail(&self) -> Result<([u32; 5], &[[u8; 17]; 16], [u8; 2], u32), String> {
        Ok((self.decoded, &self.rows, self.flags, self.word))
    }
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn encode_tail(
    links: [Option<u16>; 10],
    at_f0: [u32; 2],
    reward_count: u32,
    at_128: &[u8],
    at_148: &[u8],
    indexed_key: u32,
    live: &Live<'_>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(at_128.len() + at_148.len() + 600);
    for (index, link) in links.iter().enumerate() {
        if index == 2 {
            put_u32(&mut out, live.hero); // at_58
        }
        put_u16(&mut out, link.unwrap_or(u16::MAX));
    }
    put_u32(&mut out, at_f0[0]);
    put_u32(&mut out, at_f0[1]);
    put_u32(&mut out, 0); // at_f8 count
    put_u32(&mut out, live.revivable.len() as u32); // at_110
    for pair in &live.revivable {
        put_u32(&mut out, pair[0]);
        put_u32(&mut out, pair[1]);
    }
    put_u32(&mut out, reward_count);
    out.extend_from_slice(at_128);
    put_u32(&mut out, at_148.len() as u32);
    out.extend_from_slice(at_148);
    put_u32(&mut out, 0); // at_160 count
    // at_190 bits (up to the highest talent set) and their bytes at_178.
    let bits = live.talents.iter().map(|&link| u32::from(link) + 1).max().unwrap_or(0);
    put_u32(&mut out, bits);
    let mut bytes = vec![0u8; (bits as usize + 7) / 8];
    for &link in &live.talents {
        bytes[usize::from(link) >> 3] |= 1 << (link & 7);
    }
    out.extend_from_slice(&bytes);
    put_u32(&mut out, 4096); // at_198
    out.push(16); // at_19c
    put_u32(&mut out, indexed_key);
    put_u32(&mut out, 0); // interned keys count
    put_u32(&mut out, live.follow_group.len() as u32); // at_1b8
    for &tag in live.follow_group {
        put_u32(&mut out, tag);
    }
    put_u32(&mut out, 4096);
    put_u32(&mut out, 4096); // at_1d8
    // 0xb22d60 / 0xb24f50: per entry the key (0x2d2fa0), its words and the listeners (0xb19c90), which
    // are the registration rows (`i << 20 | 1`) in the order they were linked.
    let key = |out: &mut Vec<u8>, link: &str| {
        out.push(1);
        put_u32(out, key_hash(link.as_bytes()));
    };
    let listeners = |out: &mut Vec<u8>, rows: &[u32]| {
        for &row in rows {
            put_u32(out, row << 20 | 1);
        }
        put_u32(out, 0);
    };
    put_u32(&mut out, live.charges.len() as u32);
    for (entry, rows) in &live.charges {
        key(&mut out, &entry.link);
        for word in [entry.remaining as u32, entry.used as u32, 0, entry.time as u32, entry.restoring] {
            put_u32(&mut out, word);
        }
        listeners(&mut out, rows);
    }
    put_u32(&mut out, live.cooldowns.len() as u32);
    for (link, time, rows) in &live.cooldowns {
        key(&mut out, link);
        put_u32(&mut out, *time as u32);
        put_u32(&mut out, *time as u32);
        listeners(&mut out, rows);
    }
    put_u32(&mut out, 0); // at_200 count
    put_u32(&mut out, live.custom.len() as u32); // at_218
    for value in &live.custom {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for value in &live.scores {
        out.extend_from_slice(&value.to_le_bytes()); // at_230: 40 builtin EScoreValue qwords
    }
    put_u32(&mut out, live.rows.len() as u32); // at_370 count
    for row in live.rows {
        put_u32(&mut out, row.time as u32);
        put_u32(&mut out, row.values.len() as u32);
        for value in &row.values {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for counter in row.ring {
            put_u32(&mut out, counter);
        }
    }
    put_u32(&mut out, live.uncontested_timer); // at_388: 4 words
    out.extend_from_slice(&[0u8; 12]);
    out
}

/// Live CPlayer word from the replay world state. `status` is `PlayerStatus`
/// (`0x20c4730`), `camera`/`follow` are the current user camera and follow
/// values, `state_bits` is the `+0x40` PlayerSetState mask, and `live` the
/// fields that change as the match goes.
#[allow(clippy::too_many_arguments)]
pub(super) fn live_checksum(
    startup: &StartupWorld,
    status: &[u32; 16],
    player_allow_ai: u16,
    players_under_ai: u16,
    camera: &[[u32; 5]; 16],
    follow: &[bool; 16],
    state_bits: &[u32; 16],
    death_timers: &[u32; 16],
    live: &[Live<'_>; 16],
    static_data: &StaticData,
) -> Result<u32, String> {
    let link = |family: &str, name: &str| -> Result<Option<u16>, String> {
        if name.is_empty() {
            return Ok(None);
        }
        startup
            .script_catalog
            .link(family, name)
            .map(Some)
            .ok_or_else(|| format!("CPlayer CRC: {family} link {name:?} is not in the catalog order"))
    };

    let team_of: [u8; 16] = std::array::from_fn(|player| {
        (0..16usize)
            .find(|&team| startup.lobby_teams[team] & (1 << player) != 0)
            .map_or(16, |team| team as u8)
    });
    let mut rows = [[0u8; 17]; 16];
    for player in 0..16usize {
        let team = usize::from(team_of[player]);
        if team < 16 {
            let count = usize::from(rows[team][0]);
            if count < 16 {
                rows[team][1 + count] = player as u8;
                rows[team][0] += 1;
            }
        }
    }
    let max_row = rows.iter().map(|row| row[0]).max().unwrap_or(0);
    let mut by_control = [0u16; 5];
    for (player, &control) in startup.player_type.iter().enumerate() {
        if (control as usize) < by_control.len() {
            by_control[control as usize] |= 1 << player;
        }
    }
    let decoded = [
        0xffff_0000 | u32::from(by_control[0]),
        u32::from(by_control[1]),
        u32::from(by_control[2]),
        u32::from(by_control[3]),
        u32::from(by_control[4]),
    ];

    let mut players = Vec::with_capacity(16);
    for player in 0..16usize {
        let active_slot = startup.lobby_player_slots & (1 << player) != 0;
        let control = startup.players.get(player).map_or(0, |player| player.control);
        let boost = startup.lobby_boost[player] == Some(true);
        let mut header = 0u32;
        if status[player] == 1 {
            header |= 1;
        }
        if active_slot {
            header |= 1 << 6;
            if boost {
                header |= 1 << 14;
            }
        }
        if player_allow_ai & (1 << player) != 0 {
            header |= 1 << 8;
        }
        // PlayerSetUnderAIControl (0x20c3e00) sets +0 bit 9.
        if players_under_ai & (1 << player) != 0 {
            header |= 1 << 9;
        }
        if follow[player] {
            header |= 1 << 10;
        }
        let difficulty = if active_slot {
            startup
                .lobby_difficulty[player]
                .unwrap_or(startup.lobby_default_difficulty)
        } else if matches!(control, 3 | 4) {
            startup.lobby_default_difficulty
        } else {
            32
        };
        let flags = [
            team_of[player],
            control as u8,
            0,
            0,
            difficulty as u8,
            if active_slot { 0 } else { 96 },
            player as u8,
        ];
        let mut at_24 = [0u32; 9];
        at_24[..6].copy_from_slice(&live[player].at_24);
        at_24[7] = state_bits[player];
        at_24[8] = if active_slot { 0 } else { u32::MAX };
        let links = if active_slot {
            let loadout = &startup.lobby_loadouts[player];
            let race = startup.player_races[player]
                .as_deref()
                .ok_or_else(|| format!("CPlayer CRC: player {player} has no map race"))?;
            [
                link("Race", race)?,
                link("Hero", &loadout[0])?,
                link("Skin", &loadout[1])?,
                link("Mount", &loadout[2])?,
                link("Banner", &loadout[4])?,
                link("Spray", &loadout[3])?,
                link("AnnouncerPack", &loadout[5])?,
                link("VoiceLine", &loadout[6])?,
                None,
                None,
            ]
        } else {
            [None; 10]
        };
        let tail = encode_tail(
            links,
            [death_timers[player], 0],
            static_data.reward_count,
            &static_data.rewards[player],
            &static_data.masteries[player],
            key_hash(&startup.player_hotkey_profiles[player]),
            &live[player],
        );
        debug_assert_eq!(static_data.masteries[player].len(), static_data.hero_count as usize);
        players.push(OwnedPlayer {
            header: [header, 0],
            decoded: [camera[player][0], camera[player][1]],
            at_10: [camera[player][2], camera[player][3], camera[player][4]],
            flags,
            at_24,
            tail,
        });
    }
    let state = LiveState {
        players,
        decoded,
        rows,
        flags: [max_row, 1],
        word: 0,
    };
    checksum(&state)
}

/// 0x9d5730. Use Field::PlayerTail for the supported 0x9d54b0 and player-child shapes.
pub(super) struct Player<'a> {
    pub header: [u32; 2],
    pub decoded: [u32; 2],
    pub at_10: [u32; 3],
    pub flags: [u8; 7],
    pub at_24: [u32; 9],
    pub tail: Field<'a>,
}

/// 0x9d9400 requires all 16 records and the live global tail.
pub(super) trait State {
    fn player(&self, index: usize) -> Result<Player<'_>, String>;
    fn tail(&self) -> Result<([u32; 5], &[[u8; 17]; 16], [u8; 2], u32), String>;
}

/// Return the replay word from 0x9d9400.
pub(super) fn checksum(state: &impl State) -> Result<u32, String> {
    let mut players = Vec::with_capacity(16);
    for index in 0..16 {
        let player = state.player(index)?;
        players.push(Child::Player {
            header: player.header,
            decoded: player.decoded,
            at_10: player.at_10,
            flags: player.flags,
            at_24: player.at_24,
            rest: player.tail,
        });
    }
    let (decoded, rows, flags, word) = state.tail()?;
    let banks = PlayerBanks {
        players: &std::array::from_fn(|i| Field::Child(&players[i])),
        decoded,
        rows,
        flags,
        word,
    };
    Input::Players(&banks)
        .checksum()
        .map(|(_, word)| word)
        .map_err(|rva| format!("CPlayer CRC: needs 0x{:x} live fields", rva.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormreplay::world_start::crcw_ec::tests::{bytes, expected, probe_rows, Read};

    struct Banks {
        players: Vec<Vec<u8>>,
        decoded: [u32; 5],
        rows: [[u8; 17]; 16],
        flags: [u8; 2],
        word: u32,
    }

    impl State for Banks {
        /// Decode 0x9d5730 prefix from independently reconstructed probe bytes.
        fn player(&self, index: usize) -> Result<Player<'_>, String> {
            let mut r = Read(&self.players[index]);
            Ok(Player {
                header: r.words(), decoded: r.words(), at_10: r.words(),
                flags: r.take(7).try_into().unwrap(), at_24: r.words(), tail: Field::Bytes(r.0),
            })
        }

        /// 0x9d84e0, fixed rows, flags and trailing word.
        fn tail(&self) -> Result<([u32; 5], &[[u8; 17]; 16], [u8; 2], u32), String> {
            Ok((self.decoded, &self.rows, self.flags, self.word))
        }
    }

    /// 0x9d9400 reads each 0x9d5730 record and its decoded global tail.
    #[test]
    #[ignore = "requires sim-host CRC probe traces"]
    fn crcw_54_probe() {
        probe_rows("054", |row| {
            let records = row["records"].as_array().unwrap();
            let data = bytes(&records[17]["bytes"]);
            let mut rows = Read(&data);
            let flags = bytes(&records[18]["bytes"]);
            let mut tail = Read(&flags);
            let state = Banks {
                players: records[..16].iter().map(|record| bytes(&record["bytes"])).collect(),
                decoded: Read(&bytes(&records[16]["bytes"])).words(),
                rows: std::array::from_fn(|_| rows.take(17).try_into().unwrap()),
                flags: [tail.byte(), tail.byte()], word: tail.word(),
            };
            for (index, record) in records[..16].iter().enumerate() {
                let player = state.player(index).unwrap();
                let child = Child::Player { header: player.header, decoded: player.decoded,
                    at_10: player.at_10, flags: player.flags, at_24: player.at_24, rest: player.tail };
                assert_eq!(Input::Objects(&[Field::Child(&child)]).checksum().unwrap().1, expected(&record["engine"]));
            }
            assert_eq!(checksum(&state), Ok(expected(&row["xray"])));
        });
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
