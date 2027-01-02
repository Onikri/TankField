//! Base98785 replay CRC word `+0x10`: the hasher `0x975640` of the game object behind `0x34f01c0`.
//!
//! The object is filled by the constructor `0x987250`, the game start `0x97bc20` (lobby description, map settings,
//! catalog links), the loading request `0xe0ba30` (`0xd012b0` speed, `0xe0d570` user options) and the step
//! `0x983100` (clocks at `0x985755`). The formula reproduces the engine's word from the raw object of the capture
//! `w31longe`; no value here comes from that capture.
use super::{ScriptCatalog, StartupWorld};
use hots_replay_core::galaxy_runtime::Objects;
use hots_replay_core::sync_checksum::subsystems::{Field, Game, Input};
use serde_json::{json, Value};

/// `+0x04`: `0x97bc20` sets bits 16 and 17 at `0x97d78c` (pausable, replay keyframes enabled).
const START_FLAGS: u32 = 0x3_0000;

/// What the lobby and the loop-zero `SUserOptionsEvent` messages give the game object.
#[derive(Debug, Clone, Default)]
pub(super) struct GameStart {
    /// `m_gameCacheName` (description `+0xc320`): the id of the `CGame` entry, link `+0xb0` (`0xd007c8`).
    cache_name: String,
    /// `m_gameDuration` (`+0x1d430`) `<< 12`: `+0x8c` (`0x97d716`).
    duration: u32,
    /// Bits 3..8 of `+0x04`, and bit 14 (`0x133acf0`: every user slot has `m_examine`).
    flags: u32,
    /// `+0x08` (`0x133aaf0`): the `m_testType` all user slots share, else 0.
    test_type: u32,
    /// `+0x30` (`0x985e90`): players with `m_gameFullyDownloaded`; `0xe0e600` starts it at all ones.
    downloaded: u32,
    /// `+0x34` (`0x9862c0`): players with `m_platformMac`.
    platform_mac: u32,
}

/// The per-message part of `0xe0e130`.
#[derive(Debug, Clone)]
pub(super) struct UserOptions {
    downloaded: u32,
    platform_mac: u32,
    /// `+0x44..+0x4e`, by user: development, test and multiplayer cheats, checksumming, map transition, debug pause.
    masks: [u16; 6],
}

impl Default for UserOptions {
    fn default() -> Self {
        Self { downloaded: u32::MAX, platform_mac: 0, masks: [0; 6] }
    }
}

impl UserOptions {
    /// `0xe0e130`: the first two masks go by player (message `+0x2a`, skipped for 16), the others by user (`+0x29`).
    pub(super) fn apply(&mut self, payload: &Value, user: u8, player: u8) -> Option<()> {
        let set = |mask: &mut u32, at: u8, value: bool| {
            let bit = 1u32.checked_shl(u32::from(at)).unwrap_or(0);
            *mask = if value { *mask | bit } else { *mask & !bit };
        };
        if player < 16 {
            set(&mut self.downloaded, player, payload["m_gameFullyDownloaded"].as_bool()?);
            set(&mut self.platform_mac, player, payload["m_platformMac"].as_bool()?);
        }
        for (mask, key) in self.masks.iter_mut().zip([
            "m_developmentCheatsEnabled",
            "m_testCheatsEnabled",
            "m_multiplayerCheatsEnabled",
            "m_syncChecksummingEnabled",
            "m_isMapToMapTransition",
            "m_debugPauseEnabled",
        ]) {
            let mut wide = u32::from(*mask);
            set(&mut wide, user, payload[key].as_bool()?);
            *mask = wide as u16;
        }
        Some(())
    }

    /// `0xe0d570`: a flag is set when every active user sent its option.
    fn flags(&self, active: u16) -> Option<u32> {
        let mut flags = 0;
        for (mask, bit) in self.masks.iter().zip([3, 4, 5, 6, 7, 8]) {
            if mask & active == active {
                // 0xe0d5d8, 0xe0d628 and 0xe0d68b ask the client (vt+0x200) before the three cheat flags.
                if bit < 6 {
                    return None;
                }
                flags |= 1 << bit;
            }
        }
        Some(flags)
    }
}

fn text(value: &Value) -> Option<String> {
    let bytes = value.as_array()?.iter().map(|b| u8::try_from(b.as_u64()?).ok()).collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}

impl GameStart {
    pub(super) fn new(lobby: &Value, options: &UserOptions, active: u16) -> Option<Self> {
        let state = &lobby["m_lobbyState"];
        let users = lobby["m_userInitialData"].as_array()?;
        let mut users = state["m_slots"].as_array()?.iter().filter(|slot| slot["m_control"].as_u64() == Some(2)).map(|slot| {
            let user = users.get(usize::try_from(slot["m_userId"].as_u64()?).ok()?)?;
            Some((user["m_examine"].as_bool()?, u32::try_from(user["m_testType"].as_u64()?).ok()?))
        }).collect::<Option<Vec<_>>>()?.into_iter().peekable();
        let first = users.peek().copied();
        let (mut examine, mut test_type) = (first.is_some(), first.map_or(0, |row| row.1));
        for row in users {
            examine &= row.0;
            if first.is_some_and(|first| first.1 != row.1) {
                test_type = 0;
            }
        }
        Some(Self {
            cache_name: text(&lobby["m_gameDescription"]["m_gameCacheName"])?,
            duration: u32::try_from(state["m_gameDuration"].as_u64()?).ok()? << 12,
            flags: options.flags(active)? | u32::from(examine) << 14,
            test_type,
            downloaded: options.downloaded,
            platform_mac: options.platform_mac,
        })
    }
}

/// The time of day fields of a `CLight` (`+0x94..+0x9c`, `+0xa0`, `+0xb8`), in seconds.
#[derive(Debug, Clone, Copy)]
struct Day {
    length: u32,
    per_loop: u32,
    start: u32,
    dawn: u32,
    dusk: u32,
}

/// `CTimeOfDay`: up to three `:`-separated numbers, the last one seconds.
fn time_of_day(text: &str) -> Option<u32> {
    let parts = text.split(':').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>()?;
    (parts.len() <= 3).then(|| parts.iter().fold(0, |sum, part| sum * 60 + part))
}

impl Day {
    fn new(catalog: &ScriptCatalog, light: &str) -> Option<Self> {
        let get = |path: &str| time_of_day(catalog.get("light", light, path).ok()?);
        Some(Self {
            length: get("TimePerDay")?,
            per_loop: get("TimePerLoop")?,
            start: get("TimeStart")?,
            dawn: get("TimeEventArray[0].Time")?,
            dusk: get("TimeEventArray[1].Time")?,
        })
    }

    /// `0x989e80`: the time `+0x6c` within the day and the phase `+0x74`: 0 between dawn and dusk, else 1
    /// (`0x989fa1`..`0x989ff8` with the table `+0xa0`, stride `0x18`: dawn, then dusk).
    fn set(&self, time: u32) -> (u32, u32) {
        let now = if self.length == 0 { time } else { time % self.length };
        let before_dusk = self.dusk.wrapping_sub(now) > self.dusk.wrapping_sub(self.dawn);
        let day = if self.dawn.wrapping_sub(now) > self.dawn.wrapping_sub(self.dusk) { before_dusk } else { true };
        (now, u32::from(day))
    }
}

/// `0x1324e40`: the speed factor of a game speed.
fn speed_factor(speed: u32) -> u32 {
    match speed {
        0 => 0x999,
        1 => 0xccc,
        3 => 0x1333,
        4 => 0x1666,
        _ => 0x1000,
    }
}

/// `0x989d90`: the step of the clock `+0x78`.
fn speed_rate(speed: u32) -> u32 {
    (0x100_0000 / (speed_factor(speed) << 4)).max(1)
}

/// `0x985f60` for player 16 over the start rectangle: even cells strictly inside the map.
fn playable(rect: [u32; 4], size: [u32; 2]) -> Option<([u32; 4], [u32; 4])> {
    // 0x6cf2a0: an empty rectangle becomes the whole map, and the sides are clamped to it.
    let base = if rect[0] >= rect[2] || rect[1] >= rect[3] {
        [0, 0, size[0], size[1]]
    } else {
        [rect[0], rect[1], rect[2].min(size[0]), rect[3].min(size[1])]
    };
    let low = |v: u32| { let v = v.max(1); v + (v & 1) };
    let high = |v: u32, size: u32| Some(v.min(size.checked_sub(1)?) & !1);
    let cells = [low(base[0]), low(base[1]), high(base[2], size[0])?, high(base[3], size[1])?];
    Some((base, cells))
}

/// The live part of the game object this world keeps for the word.
pub(super) struct GameObject {
    /// `+0xb8`: the `CLight` entry; the terrain's `Lighting` until `GameSetLighting` (`0x209c410` -> `0x98a060`).
    light: String,
    day: Day,
    time: u32,
    daylight: u32,
    /// `+0x70`: the start light's `TimePerLoop`; no later writer but `0x97bf73`.
    per_loop: u32,
    /// `+0x78`.
    clock: i32,
    /// `+0x98`: `+0x94` at the start of the step.
    latched: u32,
    map: u16,
    /// `+0x18`, `+0x1c`, `+0x20`: the fog of war entry (`0x97bd9d..0x97be00`).
    fog: (u32, u8),
    rects: ([u32; 4], [u32; 4]),
}

/// The values other parts of the world own.
pub(super) struct Live {
    pub game_loop: u32,
    /// `+0x0c` (`0x986800` at the end of `0x999550`): the complement of the grid CRC after the spatial pass.
    pub grid_word: u32,
    /// Bits 0 and 11 of `+0x04`.
    pub pause: u32,
    pub speed_locked: bool,
    pub speed: u32,
    pub command: u32,
    pub game_time: i32,
    pub mission_time: i32,
    pub orders: u32,
    pub effects: u32,
}

impl GameObject {
    /// `0x97bc20` over the map settings (`0x34f01f8 + 0x9f0`). `None` when an input is not available.
    pub(super) fn new(start: &StartupWorld) -> Option<Self> {
        let catalog = &start.script_catalog;
        let game = start.game_start.as_ref()?;
        let light = catalog.get("terrain", &start.map.tile_set, "Lighting").ok()?.to_owned();
        let day = Day::new(catalog, &light)?;
        let (time, daylight) = day.set(day.start);
        let fog = &*start.map.fog_type;
        let alpha = catalog.get("fow", fog, "Color").ok()?.split(',').next()?.trim().parse().ok()?;
        let persistent = match catalog.get("fow", fog, "Persistent").ok()? {
            "0" => 0,
            "1" => u32::MAX,
            _ => return None,
        };
        Some(Self {
            map: u16::try_from(catalog.link_order.as_ref()?.known_index("Game", &game.cache_name)?).ok()?,
            light,
            time,
            daylight,
            per_loop: day.per_loop,
            day,
            clock: 0,
            latched: 0,
            fog: (persistent, alpha),
            rects: playable(start.map.playable_bounds, [start.map.width, start.map.height])?,
        })
    }

    /// `GameSetLighting` `0x209c410`: an unknown light id changes nothing (`0x209c521`).
    pub(super) fn native(&mut self, start: &StartupWorld, name: &str, args: &[u32], objects: &Objects) -> Option<()> {
        if let ("GameSetLighting", [asset, _]) = (name, args) {
            let id = objects.string(*asset).ok()?;
            if start.script_catalog.has_record("light", id) {
                self.day = Day::new(&start.script_catalog, id)?;
                self.light = id.to_owned();
            }
        }
        Some(())
    }

    /// The clock part of the step (`0x985755..0x985838`) for `steps` new loops.
    pub(super) fn advance(&mut self, steps: i32, speed: u32, pause: u32, orders: u32) {
        for _ in 0..steps {
            self.clock = self.clock.wrapping_add(speed_rate(speed) as i32);
            if self.clock < 0 {
                self.clock = i32::MAX;
            }
            self.latched = orders;
            if pause & 1 == 0 {
                (self.time, self.daylight) = self.day.set(self.time.wrapping_add(self.per_loop));
            }
        }
    }

    pub(super) fn emit(&self, start: &StartupWorld, live: &Live, mut emit: impl FnMut(Input<'_>)) -> Option<Value> {
        let game = start.game_start.as_ref()?;
        let light = start.script_catalog.link_order.as_ref()?.known_index("Light", &self.light)?;
        let mut raw = [0u32; 0x29];
        let mut put = |at: usize, value: u32| raw[at / 4] = value;
        put(0x04, START_FLAGS | game.flags | live.pause | u32::from(live.speed_locked) << 1);
        put(0x08, game.test_type);
        put(0x0c, live.grid_word);
        put(0x18, self.fog.0);
        put(0x1c, u32::from(self.fog.1));
        for at in (0x20..0x30).step_by(4) {
            put(at, u32::from_le_bytes([self.fog.1; 4]));
        }
        put(0x30, game.downloaded);
        put(0x34, game.platform_mac);
        // +0x38 (0x978f90): set for players by 0xabd5f0 and 0x206caf0, which this world does not run.
        put(0x60, live.command);
        put(0x64, live.game_time as u32);
        put(0x68, live.mission_time as u32);
        put(0x6c, self.time);
        put(0x70, self.per_loop);
        put(0x74, self.daylight);
        put(0x78, self.clock as u32);
        put(0x7c, speed_factor(live.speed));
        put(0x80, speed_rate(live.speed));
        put(0x84, live.speed);
        put(0x8c, game.duration);
        put(0x94, live.orders);
        put(0x98, self.latched);
        put(0x9c, live.effects);
        put(0xa0, 0x1000);
        let (base, cells) = self.rects;
        let repeat = |rect: [u32; 4]| -> [u32; 68] { std::array::from_fn(|i| rect[i % 4]) };
        let size = [start.map.width, start.map.height];
        emit(Input::Game(&Game {
            counter: live.game_loop,
            raw: &raw,
            clock: 0,
            // The game's own charges and cooldowns (0xb23670, 0xb25940): only GameAddCharge* / GameAddCooldown fill
            // them, natives this world refuses.
            section_40: Field::Word(0),
            section_50: Field::Word(0),
            section_b0: Field::TaggedLink(Some(self.map), 0x10),
            section_b8: Field::TaggedLink(Some(u16::try_from(light).ok()?), 0x10),
            c8: size.map(|v| v << 12),
            d0: [0, 0, size[0], size[1]],
            e0: &repeat(cells.map(|v| v << 12)),
            field_1f0: &repeat(cells),
            field_300: base,
        }));
        Some(json!({"words": raw.to_vec(), "links": [u32::from(self.map), light]}))
    }
}

#[test]
fn time_of_day_wraps_and_reports_the_phase() {
    assert_eq!(["24:00:00", "05", "06:00:00"].map(time_of_day), [Some(86400), Some(5), Some(21600)]);
    let day = Day { length: 86400, per_loop: 5, start: 21600, dawn: 21600, dusk: 64800 };
    assert_eq!(day.set(21600), (21600, 1));
    assert_eq!(day.set(86400 + 100), (100, 1));
    assert_eq!(day.set(43200), (43200, 0));
    assert_eq!(speed_rate(2), 0x100);
    assert_eq!(playable([8, 24, 240, 182], [248, 208]), Some(([8, 24, 240, 182], [8, 24, 240, 182])));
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
