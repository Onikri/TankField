//! Tick skeleton: the game step `0x983100` (Base98785) - the clock update and the ordered calls of its body.
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - the call order: a call trace of the step on the snapshot host (`decomp/scripts/snapshot_host.py
//!   --trace-step`, `install_step_tracer`: execute permission swapped between the step's pages and the rest of
//!   the image, no byte of code changed; `decomp/scripts/step_trace_tree.py`). Every traced loop of snapshot_07
//!   (loops 1-40 and three loops each at 2000, 8000, 15000, 22000, 27800) makes the same calls;
//! - the clock update and the gates of the conditional calls: the machine code of the step body's tail
//!   (`0x985740..0x985a36`, plain compiled code after the protector's obfuscated head `0x983100..0x985740`);
//! - checked against the game object header before/after every frame of the whole replay
//!   (`--game-header`, `decomp/scripts/step_fixture.py`, sample `testdata/step_98785_snapshot07.txt`).
//!
//! The functions the step calls are named by address only where their purpose is not established yet; the
//! skeleton fixes their order and gates, and each one is replaced by its port as it is transcribed.

/// One tick of game time in the clock's units (1/16 s, `0x100` = 1/16 of `0x1000`).
pub const TICK: i32 = 0x100;

/// Fields of the game object (pointer decoded by `0x977f90`) that the step's clock update reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GameClock {
    /// `+0x04`: flags. Bit 11 stops the mission time; bits 0, 2, 9, 10 gate calls of the step (see [`Gate`]).
    pub flags: u32,
    /// `+0x64`: game time (`+= 0x100` per tick).
    pub game_time: i32,
    /// `+0x68`: mission time (`GameGetMissionTime`), not advanced while flag bit 11 is set.
    pub mission_time: i32,
    /// `+0x78`: advanced by `+0x80` per tick.
    pub time_78: i32,
    /// `+0x80`: the per-tick increment of `+0x78`.
    pub rate_80: i32,
    /// `+0x90`: set to 1 by every step.
    pub word_90: u32,
    /// `+0x94`: copied into `+0x98` by every step.
    pub word_94: u32,
    /// `+0x98`.
    pub word_98: u32,
}

/// Byte offsets of the [`GameClock`] fields in the game object.
pub const CLOCK_FIELDS: [(usize, &str); 8] = [
    (0x04, "flags"),
    (0x64, "game_time"),
    (0x68, "mission_time"),
    (0x78, "time_78"),
    (0x80, "rate_80"),
    (0x90, "word_90"),
    (0x94, "word_94"),
    (0x98, "word_98"),
];

impl GameClock {
    /// Reads the fields from the first `0xa0` bytes of the game object.
    pub fn from_header(header: &[u8]) -> Self {
        let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        Self {
            flags: word(0x04),
            game_time: word(0x64) as i32,
            mission_time: word(0x68) as i32,
            time_78: word(0x78) as i32,
            rate_80: word(0x80) as i32,
            word_90: word(0x90),
            word_94: word(0x94),
            word_98: word(0x98),
        }
    }

    /// Writes the fields back into a copy of the game object header.
    pub fn write_header(&self, header: &mut [u8]) {
        let values = [
            self.flags,
            self.game_time as u32,
            self.mission_time as u32,
            self.time_78 as u32,
            self.rate_80 as u32,
            self.word_90,
            self.word_94,
            self.word_98,
        ];
        for ((at, _), value) in CLOCK_FIELDS.iter().zip(values) {
            header[*at..*at + 4].copy_from_slice(&value.to_le_bytes());
        }
    }

    /// The fields the clock update writes (`flags`, `rate_80`, `word_94` are only read; subsystems of the same
    /// step change `word_94` and may change the others).
    pub fn written(&self) -> (i32, i32, i32, u32, u32) {
        (self.game_time, self.mission_time, self.time_78, self.word_90, self.word_98)
    }

    /// The clock update of the step (`0x985755..0x9857c2`): game time `+0x100`, `+0x78 += +0x80`, mission time
    /// `+0x100` unless flag bit 11; each of the three saturates to `0x7fffffff` when it went negative; then
    /// `+0x90 = 1`, `+0x98 = +0x94`.
    pub fn advance(&mut self) {
        self.game_time = self.game_time.wrapping_add(TICK);
        self.time_78 = self.time_78.wrapping_add(self.rate_80);
        if self.flags & (1 << 11) == 0 {
            self.mission_time = self.mission_time.wrapping_add(TICK);
        }
        for value in [&mut self.game_time, &mut self.time_78, &mut self.mission_time] {
            if *value < 0 {
                *value = i32::MAX;
            }
        }
        self.word_90 = 1;
        self.word_98 = self.word_94;
    }

    /// The gate of `0x988790` (`0x9857cd..0x9857f2`): the counter `[0x2f3d130]` reached `0x7ffff`, or one of the
    /// three times is saturated.
    pub fn overflowed(&self, counter_2f3d130: u32) -> bool {
        counter_2f3d130 >= 0x7ffff
            || self.time_78 == i32::MAX
            || self.game_time == i32::MAX
            || self.mission_time == i32::MAX
    }
}

/// When a call of the step body is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Every tick.
    Always,
    /// Only when [`GameClock::overflowed`].
    Overflow,
    /// Only while the given bit of the flags `+0x04` is clear (read at the gate, after the calls before it).
    FlagClear(u32),
}

/// One item of the step body, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepItem {
    /// A call: `site` is its return address (image RVA, identifies the call in the step), `target` the function.
    Call { site: u32, target: u32, gate: Gate },
    /// [`GameClock::advance`] (between the decode of the game object and the first subsystem).
    AdvanceClock,
}

const fn call(site: u32, target: u32) -> StepItem {
    StepItem::Call { site, target, gate: Gate::Always }
}

const fn gated(site: u32, target: u32, gate: Gate) -> StepItem {
    StepItem::Call { site, target, gate }
}

/// Unit pass (`0x999550`): every unit's tick in list order (see `unit_grid.rs` for its grid part).
pub const UNIT_PASS: u32 = 0x999550;
/// `CTrigger::Logic` (engine profiler zone names; skeleton in `trigger_logic.rs`): Galaxy threads, the trigger
/// event queue (map script runs: they create and remove units outside the unit pass), update.
pub const TRIGGER_LOGIC: u32 = 0xac0c90;
/// Writes the `replay.sync` record (see `sync_checksum.rs`; the engine's own name: `GameUpdateChecksums`).
pub const SYNC_RECORD: u32 = 0x987bd0;

/// The protector's key mixer (pointer keys of the image's key table `+0x2fe18c0`): the obfuscated head of the step
/// calls it 2 to 5 times a tick from sites that change tick to tick (`0x983295`, `0x98340b`, sometimes `0x9841b6`,
/// `0x9853f6`, `0x98568b` on snapshot_07). Protector work, not simulation: left out of [`STEP`].
pub const PROTECTOR_KEY_MIXER: u32 = 0x0af2f0;

/// The step body without the protector's key mixer calls. The head (calls up to the game object decode) is the
/// protector's obfuscated code: its calls are listed as traced (made in every traced loop; their gates, if any,
/// are not known). From the clock update on, the list is the machine code of `0x9857c8..0x985a1e`.
pub const STEP: &[StepItem] = &[
    call(0x98312d, 0xb68060),
    call(0x98314b, 0x1325200), // rcx = the client frame object (image + 0x387c2a0)
    call(0x985752, 0x977f90), // decode of the game object pointer
    StepItem::AdvanceClock,
    call(0x9857cd, 0x968ef0),
    gated(0x9857f9, 0x988790, Gate::Overflow),
    call(0x985801, 0x6c8f60),
    gated(0x98581b, 0x978500, Gate::FlagClear(2)), // rcx = game object + 0x80
    gated(0x985838, 0x989e80, Gate::FlagClear(0)), // rcx = &(+0x70 + +0x6c)
    call(0x98583d, 0x7c7630),
    call(0x98584e, 0x274bd0),
    call(0x98585c, TRIGGER_LOGIC), // CTrigger::Logic, phase 0 (cl = 0): see trigger_logic.rs
    call(0x985868, 0x274c90),
    call(0x985874, 0x1ce9ab0),
    call(0x985880, 0x1ceb110),
    call(0x985885, 0x1ce6190),
    call(0x985898, 0x98ec10),
    call(0x98589d, 0xa16950),
    call(0x9858a2, 0x133e8b0),
    gated(0x9858be, 0xb23670, Gate::FlagClear(9)), // rcx = game object + 0x40
    gated(0x9858d9, 0xb25940, Gate::FlagClear(10)), // rcx = game object + 0x50
    call(0x9858de, 0x1ac1ca0),
    call(0x9858e3, 0x9deb80),
    call(0x9858e8, UNIT_PASS),
    call(0x9858ed, 0x9d2070),
    call(0x9858f2, 0xab18e0),
    call(0x9858f7, 0x9881f0),
    call(0x9858ff, 0xaa23c0), // rcx = the result of 0x9881f0
    call(0x98590b, 0xaa3360),
    call(0x985910, 0xaed480),
    call(0x98591c, 0xb24850),
    call(0x985921, 0xa204d0),
    call(0x985926, 0x6ccc30),
    call(0x98592b, 0x9c4750),
    call(0x985933, 0x9d0080), // rcx = the result of 0x9c4750
    call(0x985944, 0x274bd0),
    call(0x985952, TRIGGER_LOGIC), // CTrigger::Logic, phase 1 (cl = 1)
    call(0x98595e, 0x274c90),
    call(0x985963, 0x200e8e0),
    call(0x985968, 0xa696b0),
    call(0x98596d, 0x1a81160),
    call(0x985972, 0x9f1450),
    call(0x985977, 0x9d4550),
    call(0x985983, 0x1bcb1b0),
    call(0x985988, 0x9fb020),
    call(0x98598d, 0x9fdd60),
    call(0x985992, 0x987f90),
    call(0x985997, 0x997430),
    call(0x98599c, 0xaec7a0),
    call(0x9859a1, 0x1ce7fb0),
    call(0x9859a6, 0xb201b0),
    call(0x9859ab, 0xb224b0),
    call(0x9859b0, 0xa9b400),
    call(0x9859b5, 0xb14bf0),
    call(0x9859ba, 0xa3eab0),
    call(0x9859c6, 0xb3a570),
    call(0x9859cb, 0xac1730),
    call(0x9859d0, 0x200d670),
    call(0x9859d5, 0x1a80f60),
    call(0x9859da, 0x81ab40),
    call(0x9859df, 0xb1adf0),
    call(0x9859e4, 0xb350b0),
    call(0x985a10, SYNC_RECORD), // (records + (index - 1) * 0x588, 4, 0, 0)
    call(0x985a23, 0xb68090),
];

/// Runs the step skeleton on `clock`: advances it at its place and hands every call whose gate is open to
/// `run(site, target, clock)` in order. `flags` gates read `clock.flags` as it is when the gate is reached, so a
/// call that changes the flags is seen by the gates after it. `counter_2f3d130` feeds the overflow gate.
pub fn step(clock: &mut GameClock, counter_2f3d130: u32, mut run: impl FnMut(u32, u32, &mut GameClock)) {
    for item in STEP {
        match *item {
            StepItem::AdvanceClock => clock.advance(),
            StepItem::Call { site, target, gate } => {
                let open = match gate {
                    Gate::Always => true,
                    Gate::Overflow => clock.overflowed(counter_2f3d130),
                    Gate::FlagClear(bit) => clock.flags & (1 << bit) == 0,
                };
                if open {
                    run(site, target, clock);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Frame {
        loop_: u32,
        before: Vec<u8>,
        after: Vec<u8>,
        counter: u32,
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
    }

    fn parse(text: &str) -> (Vec<Frame>, Vec<(u32, Vec<(u32, u32)>)>) {
        let (mut frames, mut calls) = (Vec::new(), Vec::new());
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("header") => {
                    let loop_ = parts.next().unwrap().parse().unwrap();
                    let before = hex(parts.next().unwrap());
                    let after = hex(parts.next().unwrap());
                    let counter = parts.next().unwrap().parse().unwrap();
                    frames.push(Frame { loop_, before, after, counter });
                }
                Some("calls") => {
                    let loop_ = parts.next().unwrap().parse().unwrap();
                    let list = parts
                        .map(|p| {
                            let (site, target) = p.split_once(':').unwrap();
                            (u32::from_str_radix(site, 16).unwrap(), u32::from_str_radix(target, 16).unwrap())
                        })
                        .collect();
                    calls.push((loop_, list));
                }
                other => panic!("fixture line {other:?}"),
            }
        }
        (frames, calls)
    }

    /// Only the words the clock update writes are compared: the frame changes other header words too (`+0xc` the
    /// unit grid CRC, `+0x60`, `+0x94`, `+0x9c`: reported by step_fixture.py).
    fn check_frames(frames: &[Frame]) {
        for frame in frames {
            let mut clock = GameClock::from_header(&frame.before);
            clock.advance();
            let expected = GameClock::from_header(&frame.after);
            assert_eq!(clock.written(), expected.written(), "loop {}", frame.loop_);
        }
    }

    const SAMPLE: &str = include_str!("../testdata/step_98785_snapshot07.txt");

    #[test]
    fn clock_update_matches_the_game_on_the_sample() {
        let (frames, _) = parse(SAMPLE);
        assert!(frames.len() > 60);
        check_frames(&frames);
    }

    #[test]
    fn step_calls_match_the_traced_loops() {
        let (frames, traced) = parse(SAMPLE);
        assert!(traced.len() >= 40);
        for (loop_, calls) in traced {
            let frame = frames.iter().find(|f| f.loop_ == loop_).expect("header of a traced loop");
            let mut clock = GameClock::from_header(&frame.before);
            let mut made = Vec::new();
            step(&mut clock, frame.counter, |site, target, _| made.push((site, target)));
            let calls: Vec<_> = calls.into_iter().filter(|&(_, target)| target != PROTECTOR_KEY_MIXER).collect();
            assert_eq!(made, calls, "loop {loop_}");
        }
    }

    #[test]
    fn times_saturate_and_mission_time_stops_on_flag_11() {
        let mut clock = GameClock { flags: 1 << 11, game_time: i32::MAX - 0x80, mission_time: 5, rate_80: 3, ..Default::default() };
        clock.word_94 = 7;
        clock.advance();
        assert_eq!((clock.game_time, clock.mission_time, clock.time_78), (i32::MAX, 5, 3));
        assert_eq!((clock.word_90, clock.word_98), (1, 7));
        assert!(clock.overflowed(0));
        assert!(GameClock::default().overflowed(0x7ffff));
        assert!(!GameClock::default().overflowed(0x7fffe));
    }

    /// The whole replay: `STEP_FIXTURE=<step_fixture.py output without --sample>`.
    #[test]
    fn clock_update_matches_the_game_on_a_full_fixture() {
        let Ok(path) = std::env::var("STEP_FIXTURE") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let (frames, _) = parse(&text);
        check_frames(&frames);
        eprintln!("{} frames", frames.len());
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
