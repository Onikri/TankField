//! The engine's random number generator (Base98785), transcribed from the game code.
//!
//! Sources (image RVAs of Base98785, decompiled from the process image):
//! - step `0x1f1cf40`, seed `0x1f1d780`, `RandomInt` native `0x2067bc0`, `RandomFixed` native
//!   `0x2067b80` → `0x1f1d4e0`; stream array lookup `0xb61e60` (15 synchronized streams, Galaxy uses
//!   stream 11), game seeding `0xb61e90` (every synchronized stream seeded with the same value).
//! - The 61-entry constant table is read from the installed executable (`.rdata`, RVA `0x2994d70`),
//!   never embedded here.
//! Verified against a live process (replay "Бухта Черносерда" 2026-11-27): the synchronized streams
//! were seeded with the 11th output of a generator seeded with the replay's `m_randomValue`, and an
//! untouched stream's packed indices equal `seed(value)` byte for byte.

/// RVA of the step table in `HeroesOfTheStorm_x64.exe` Base98785.
pub const TABLE_RVA_98785: u32 = 0x2994d70;
/// Number of `u32` table entries the generator indexes (largest cycle, 61).
pub const TABLE_LEN: usize = 61;
/// Synchronized streams in the engine's state array.
pub const STREAM_COUNT: usize = 15;
/// Stream used by the Galaxy natives `RandomInt` / `RandomFixed`.
pub const GALAXY_STREAM: usize = 11;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomTable([u32; TABLE_LEN]);

/// Reads `count` little-endian u32 at `rva` from an executable's file bytes (RVA mapped through the PE
/// section headers). Used for engine constant tables that are read from the installation at runtime.
pub(crate) fn read_rva_words(file: &[u8], rva: u32, count: usize) -> Option<Vec<u32>> {
    let u16_at = |o: usize| file.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let nt = u32_at(0x3c)? as usize;
    if file.get(nt..nt + 4) != Some(b"PE\0\0") {
        return None;
    }
    let sections = u16_at(nt + 6)? as usize;
    let table = nt + 24 + u16_at(nt + 20)? as usize;
    for i in 0..sections {
        let s = table + 40 * i;
        let (vsize, va, raw_size, raw) = (u32_at(s + 8)?, u32_at(s + 12)?, u32_at(s + 16)?, u32_at(s + 20)?);
        if rva >= va && u64::from(rva) + 4 * count as u64 <= u64::from(va) + u64::from(vsize.max(raw_size)) {
            let offset = (raw + (rva - va)) as usize;
            return (0..count).map(|k| u32_at(offset + 4 * k)).collect();
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
pub enum RandomTableError {
    NotPe,
    RvaOutsideSections(u32),
}

impl RandomTable {
    pub fn from_words(words: [u32; TABLE_LEN]) -> Self {
        Self(words)
    }

    /// Reads the table from the bytes of the installed executable (file layout): the RVA is mapped
    /// to a file offset through the PE section headers.
    pub fn from_executable(file: &[u8], rva: u32) -> Result<Self, RandomTableError> {
        let u16_at = |o: usize| file.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let u32_at = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let nt = u32_at(0x3c).ok_or(RandomTableError::NotPe)? as usize;
        if file.get(nt..nt + 4) != Some(b"PE\0\0") {
            return Err(RandomTableError::NotPe);
        }
        let sections = u16_at(nt + 6).ok_or(RandomTableError::NotPe)? as usize;
        let optional = u16_at(nt + 20).ok_or(RandomTableError::NotPe)? as usize;
        let table = nt + 24 + optional;
        for i in 0..sections {
            let s = table + 40 * i;
            let (Some(vsize), Some(va), Some(raw_size), Some(raw)) =
                (u32_at(s + 8), u32_at(s + 12), u32_at(s + 16), u32_at(s + 20))
            else {
                return Err(RandomTableError::NotPe);
            };
            let span = vsize.max(raw_size);
            if rva >= va && rva + (TABLE_LEN as u32) * 4 <= va + span {
                let offset = (raw + (rva - va)) as usize;
                let mut words = [0u32; TABLE_LEN];
                for (k, word) in words.iter_mut().enumerate() {
                    *word = u32_at(offset + 4 * k).ok_or(RandomTableError::RvaOutsideSections(rva))?;
                }
                return Ok(Self(words));
            }
        }
        Err(RandomTableError::RvaOutsideSections(rva))
    }

    fn at_byte_offset(&self, offset: u32) -> u32 {
        self.0[(offset / 4) as usize]
    }
}

/// One generator: `acc` and four byte offsets (multiples of 4) into the table, packed
/// `i3 << 24 | i2 << 16 | i1 << 8 | i0` exactly as the engine stores it (8 bytes per stream).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EngineRandom {
    pub acc: u32,
    pub packed: u32,
}

impl EngineRandom {
    /// `0x1f1d780`: offsets are (seed mod 61, 59, 53, 47) * 4; the last one is written by the engine as
    /// `((seed / 47) * 17 + seed) << 26`, which equals `(seed % 47) << 26` modulo 2^32.
    pub fn seeded(seed: u32) -> Self {
        let i3 = (seed / 47).wrapping_mul(17).wrapping_add(seed).wrapping_mul(0x400_0000);
        Self {
            acc: seed,
            packed: (seed % 59) * 0x400 | (seed % 61) * 4 | (seed % 53) * 0x4_0000 | i3,
        }
    }

    /// `0x1f1cf40`.
    pub fn next(&mut self, table: &RandomTable) -> u32 {
        let p = self.packed;
        let mut i3 = p >> 24;
        let mut i2 = (p >> 16) & 0xff;
        let mut i1 = (p >> 8) & 0xff;
        let mut i0 = p & 0xff;
        i3 = if i3 > 3 { i3 - 4 } else { i3 + 0xb8 };
        i2 = if i2 > 0xb { i2 - 0xc } else { i2 + 0xc8 };
        i1 = if i1 > 0x17 { i1 - 0x18 } else { i1 + 0xd4 };
        i0 = if i0 > 0x1b { i0 - 0x1c } else { i0 + 0xd8 };
        let mix = table.at_byte_offset(i1).rotate_left(3)
            ^ table.at_byte_offset(i2).rotate_left(2)
            ^ table.at_byte_offset(i0)
            ^ table.at_byte_offset(i3).rotate_left(1);
        self.acc = self.acc.wrapping_add(mix);
        self.packed = (((i3 << 8 | i2) << 8 | i1) << 8) | i0;
        self.acc
    }

    /// Galaxy `RandomInt(min, max)` (`0x2067bc0`): `min + (u64(r) * u32(max + 1 - min)) >> 32`.
    pub fn random_int(&mut self, table: &RandomTable, min: i32, max: i32) -> i32 {
        let r = u64::from(self.next(table));
        let range = u64::from((max.wrapping_add(1).wrapping_sub(min)) as u32);
        ((r * range) >> 32) as i32 + min
    }

    /// Galaxy `RandomFixed(min, max)` (`0x1f1d4e0`): `min + (i64(r & 0xfff) * (max - min)) >> 12` on raw
    /// 20.12 fixed values.
    pub fn random_fixed(&mut self, table: &RandomTable, min: i32, max: i32) -> i32 {
        fixed_from_draw(self.next(table), min, max)
    }
}

pub(crate) fn fixed_from_draw(draw: u32, min: i32, max: i32) -> i32 {
    let r = i64::from(draw & 0xfff);
    (((r * i64::from(max.wrapping_sub(min))) >> 12) as i32).wrapping_add(min)
}

/// The engine's synchronized stream array after game seeding (`0xb61e90`): every stream gets `seed`.
pub fn seeded_streams(seed: u32) -> [EngineRandom; STREAM_COUNT] {
    [EngineRandom::seeded(seed); STREAM_COUNT]
}

/// Lobby slot fields that decide whether the slot takes a draw of the lobby generator
/// (`m_syncLobbyState.m_lobbyState.m_slots[i]`: `m_control`, `m_racePref.m_race`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbySlotRace {
    pub control: u8,
    pub race_pref: Option<u8>,
}

impl LobbySlotRace {
    /// `0x1347bb0`: slots with `m_control < 2` (open/closed) get race 0 without a draw, slots with a race
    /// preference keep it without a draw, every other slot draws once.
    pub fn draws(self) -> bool {
        self.control >= 2 && self.race_pref.is_none()
    }
}

/// Race picked by `0x1347bb0` for a slot without a preference: `k = (u64 r · n) >> 32` with `n` = number
/// of set bits of the slot description's allowed-races bit array (`len` bits, LSB-first bytes; `n` is
/// counted in a byte, i.e. mod 256), then the bits are walked from the highest index down and the
/// `k`-th set one (0-based) is the race. `None` when no bit is selected (the engine keeps the value it
/// had: the slot's `m_control` byte).
pub fn pick_allowed_race(allowed: &[u8], len: usize, r: u32) -> Option<u8> {
    let bit = |i: usize| allowed.get(i / 8).is_some_and(|b| b & (1 << (i % 8)) != 0);
    let count = (0..len).filter(|&i| bit(i)).count() as u8;
    let mut k = ((u64::from(r) * u64::from(count)) >> 32) as u8;
    for i in (0..len).rev() {
        if bit(i) {
            if k == 0 {
                return Some(i as u8);
            }
            k = k.wrapping_sub(1);
        }
    }
    None
}

/// Match seed of a replay, as the engine derives it (Base98785, read from code):
/// `0xd00520` seeds the lobby generator (lobby object +0x18) with `m_lobbyState.m_randomSeed`
/// (lobby +0x1d428, right after the 16 slots of 0xf28 bytes); `0x97bc20 → 0x1347bb0` takes one draw per
/// slot that [`LobbySlotRace::draws`] (random race resolution); then `0x979630` draws once more and seeds
/// every synchronized stream with it (`0xb61e90`).
pub fn match_seed(table: &RandomTable, lobby_random_seed: u32, slots: &[LobbySlotRace]) -> u32 {
    let mut lobby = EngineRandom::seeded(lobby_random_seed);
    for _ in slots.iter().filter(|slot| slot.draws()) {
        lobby.next(table);
    }
    lobby.next(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeding_matches_live_process_state() {
        // Untouched stream observed in the running game: acc 0xe66b97b6, packed 0x149c20a8.
        let r = EngineRandom::seeded(0xe66b97b6);
        assert_eq!(r.packed, 0x149c20a8);
    }

    /// Needs the installed executable (Base98785); skipped when it is not present.
    #[test]
    fn game_seed_is_drawn_from_the_replay_value() {
        let path = std::env::var("HOTS_EXE").unwrap_or_else(|_| {
            r"D:\BattleNet\Heroes of the Storm\Versions\Base98785\HeroesOfTheStorm_x64.exe".to_string()
        });
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("skipped: {path} not found");
            return;
        };
        let table = RandomTable::from_executable(&bytes, TABLE_RVA_98785).expect("table");
        let mut setup = EngineRandom::seeded(1_406_119_570); // m_randomValue, Бухта Черносерда 2026-11-27
        let draws: Vec<u32> = (0..11).map(|_| setup.next(&table)).collect();
        assert_eq!(draws[10], 3_865_810_870);
        // Second live check: Вечная битва 2026-11-28, untouched streams in memory held 0x81b9730d.
        // Both replays: 10 user slots without race preference, 6 closed observer slots; m_randomSeed of
        // the lobby equals m_randomValue there.
        let mut slots = vec![LobbySlotRace { control: 2, race_pref: None }; 10];
        slots.extend([LobbySlotRace { control: 1, race_pref: None }; 6]);
        assert_eq!(match_seed(&table, 1_406_119_570, &slots), 3_865_810_870);
        assert_eq!(match_seed(&table, 1_811_447_837, &slots), 0x81b9_730d);
        assert_eq!(EngineRandom::seeded(0x81b9_730d).packed, 0x0014_e4d0);
        // Third live check (run rng_check_sp01): single-player replay, Проклятая лощина 2026-11-30 00.41.45,
        // m_randomValue 3599017873 ≠ m_randomSeed 902052822, every slot has m_racePref → no lobby draws.
        // 11 untouched streams in memory held acc 0xc9836910 / packed 0xb8d03810.
        let single = [
            LobbySlotRace { control: 2, race_pref: Some(2) },
            LobbySlotRace { control: 0, race_pref: Some(2) },
        ];
        let seed = match_seed(&table, 902_052_822, &single);
        assert_eq!(seed, 0xc983_6910);
        assert_eq!(EngineRandom::seeded(seed).packed, 0xb8d0_3810);
    }

    #[test]
    fn only_user_and_computer_slots_without_race_preference_draw() {
        assert!(LobbySlotRace { control: 2, race_pref: None }.draws());
        assert!(LobbySlotRace { control: 3, race_pref: None }.draws());
        assert!(!LobbySlotRace { control: 2, race_pref: Some(2) }.draws());
        assert!(!LobbySlotRace { control: 1, race_pref: None }.draws());
        assert!(!LobbySlotRace { control: 0, race_pref: Some(2) }.draws());
    }

    #[test]
    fn allowed_race_is_counted_from_the_highest_bit() {
        // Bits 1, 3, 4 set: k = 0 → 4, k = 1 → 3, k = 2 → 1.
        let allowed = [0b0001_1010u8];
        assert_eq!(pick_allowed_race(&allowed, 8, 0), Some(4));
        assert_eq!(pick_allowed_race(&allowed, 8, 0x5555_5556), Some(3));
        assert_eq!(pick_allowed_race(&allowed, 8, 0xffff_ffff), Some(1));
        assert_eq!(pick_allowed_race(&[0], 8, 7), None);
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
