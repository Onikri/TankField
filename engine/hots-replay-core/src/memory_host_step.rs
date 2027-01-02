//! Base98785 simulation step on a mutable HSNP1 image.
//! [сессия sim-host, 2026-12-04] Sources: 0x985746..0x985a23 and the machine code of the local leaves.

use super::{game_object_address, Image};
use crate::tick::{GameClock, Gate, StepItem, STEP};
use std::io;

const DECODE_GAME: u32 = 0x977f90;
const GAME_COUNTER: u32 = 0x2f3d130;

/// Services of the original step that still need a backend. The backend applies its state changes
/// through the supplied image. It returns an error when it cannot execute a phase.
pub trait StepServices {
    /// State changes of the step prefix, before the game-object decode at 0x98574d. The client
    /// has already supplied the command inputs of this tick when entering this prefix.
    fn prepare(&mut self, image: &mut Image) -> io::Result<()>;

    /// Run a phase at the given return RVA with the current game object.
    fn call(&mut self, image: &mut Image, game: u64, site: u32, target: u32) -> io::Result<()>;
}

fn clock(image: &mut Image, game: u64) -> io::Result<GameClock> {
    Ok(GameClock::from_header(&image.read::<0xa0>(game)?))
}

fn advance_clock(image: &mut Image, game: u64) -> io::Result<()> {
    let mut time = clock(image, game)?;
    time.advance();
    let (game_time, mission_time, time_78, word_90, word_98) = time.written();
    for (offset, value) in [
        (0x64, game_time as u32),
        (0x68, mission_time as u32),
        (0x78, time_78 as u32),
        (0x90, word_90),
        (0x98, word_98),
    ] {
        image.write_u32(game + offset, value)?;
    }
    Ok(())
}

fn run_local_phase(image: &mut Image, game: u64, target: u32) -> io::Result<bool> {
    match target {
        0x968ef0 => {
            // 0x968ef4..0x968f04: the scheduler is idle in mode 0x10 or with no entries.
            Ok(image.read::<1>(image.address(0x34ebe10))?[0] == 0x10
                || image.read_u32(image.address(0x2f3d010))? == 0)
        }
        0x6c8f60 => {
            // The caller clears xmm0 at 0x9857f9. The 0x66e1c0 tail therefore uses
            // zero interpolation, copying the two times without a fractional offset.
            let current_game = game_object_address(image)?;
            let time = image.read_u32(current_game + 0x64)?;
            let accumulated = image.read_u32(current_game + 0x78)?;
            image.write_u32(image.address(0x338b2e0), 0)?;
            image.write_u32(image.address(0x338b5a4), time)?;
            image.write_u32(image.address(0x338b5a0), accumulated)?;
            Ok(true)
        }
        0x978500 => {
            // 0x978516 reads the step from the object's +0x80. The callee resolves the
            // current global object independently to find the timer to update.
            let dt = image.read_u32(game + 0x80)? as i32;
            let timer = game_object_address(image)? + 0x8c;
            let remaining = image.read_u32(timer)? as i32;
            if remaining > dt {
                image.write_u32(timer, remaining.wrapping_sub(dt) as u32)?;
            } else if remaining > 0 {
                return Ok(false); // Expiration runs the player notification phase.
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Run the step using live gates and clock fields in the image. Every remaining phase is
/// dispatched in machine order. A failed phase cancels the image writes of this step.
pub fn run_step_in_memory(
    image: &mut Image,
    services: &mut impl StepServices,
) -> io::Result<GameClock> {
    image.with_step_writes(|image| {
        services.prepare(image)?;
        // The prefix owns the calls before 0x977f90 and the code between them. The
        // original step retains the decoded game pointer for the rest of the tick.
        let game = game_object_address(image)?;
        let decode = STEP
            .iter()
            .position(|item| {
                matches!(
                    item,
                    StepItem::Call {
                        target: DECODE_GAME,
                        ..
                    }
                )
            })
            .expect("step has a game-object decode");
        for item in &STEP[decode + 1..] {
            match *item {
                StepItem::AdvanceClock => advance_clock(image, game)?,
                StepItem::Call { site, target, gate } => {
                    let open = match gate {
                        Gate::Always => true,
                        Gate::Overflow => clock(image, game)?
                            .overflowed(image.read_u32(image.address(GAME_COUNTER))?),
                        Gate::FlagClear(bit) => image.read_u32(game + 4)? & (1 << bit) == 0,
                    };
                    if open && !run_local_phase(image, game, target)? {
                        services.call(image, game, site, target)?;
                    }
                }
            }
        }
        clock(image, game)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace_fixture;
    use std::{fs, path::PathBuf};

    fn image() -> Option<Image> {
        std::env::var_os("SIM_MEMORY_IMAGE").map(|path| Image::open(path).unwrap())
    }

    struct Services<P, C> {
        prepare: P,
        call: C,
    }

    impl<P, C> StepServices for Services<P, C>
    where
        P: FnMut(&mut Image) -> io::Result<()>,
        C: FnMut(&mut Image, u64, u32, u32) -> io::Result<()>,
    {
        fn prepare(&mut self, image: &mut Image) -> io::Result<()> {
            (self.prepare)(image)
        }

        fn call(&mut self, image: &mut Image, game: u64, site: u32, target: u32) -> io::Result<()> {
            (self.call)(image, game, site, target)
        }
    }

    #[test]
    fn step_phase_order_and_clock_writes_match_the_trace() {
        let (Some(mut image), Ok(headers), Some(calls)) = (
            image(),
            std::env::var("STEP_FIXTURE"),
            std::env::var_os("FULL_TRACE_FIXTURES"),
        ) else {
            eprintln!(
                "step image check requires SIM_MEMORY_IMAGE, STEP_FIXTURE and FULL_TRACE_FIXTURES"
            );
            return;
        };
        let calls = fs::read_to_string(PathBuf::from(calls).join("983100.txt")).unwrap();
        let headers = fs::read_to_string(headers).unwrap();
        let header_at = game_object_address(&mut image).unwrap();
        let mut runs = trace_fixture::parse(&calls, None)
            .into_iter()
            .filter(|run| run.caller == 0x132b479 && (1000..1020).contains(&run.loop_));
        let mut checked = 0;
        for line in headers.lines() {
            let mut fields = line.split_whitespace();
            if fields.next() != Some("header") {
                continue;
            }
            let tick: u32 = fields.next().unwrap().parse().unwrap();
            if !(1000..1020).contains(&tick) {
                continue;
            }
            let parse_header = |hex: &str| {
                (0..hex.len())
                    .step_by(2)
                    .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
                    .collect::<Vec<_>>()
            };
            let entry = parse_header(fields.next().unwrap());
            let expected = parse_header(fields.next().unwrap());
            let counter: u32 = fields.next().unwrap().parse().unwrap();
            let run = runs.next().unwrap();
            assert_eq!(tick, run.loop_);
            if tick == 1000 {
                assert_eq!(image.read::<0xa0>(header_at).unwrap(), entry.as_slice());
            }
            let mut expected_calls = run
                .call_list()
                .into_iter()
                .skip_while(|&(_, target)| target != DECODE_GAME)
                .skip(1)
                .filter(|&(_, target)| !matches!(target, 0x968ef0 | 0x6c8f60 | 0x978500));
            let state = run_step_in_memory(
                &mut image,
                &mut Services {
                    prepare: |memory: &mut Image| {
                        // The surrounding, unported subsystems supply these inputs in the trace.
                        // The clock fields from the previous Rust step stay in the image.
                        for offset in [0x04, 0x80, 0x8c, 0x94] {
                            memory.write(header_at + offset as u64, &entry[offset..offset + 4])?;
                        }
                        memory.write_u32(memory.address(GAME_COUNTER), counter)
                    },
                    call: |_: &mut Image, object, site, target| {
                        assert_eq!(object, header_at);
                        assert_eq!(Some((site, target)), expected_calls.next(), "loop {tick}");
                        Ok(())
                    },
                },
            )
            .unwrap();
            assert!(expected_calls.next().is_none());
            let expected = GameClock::from_header(&expected);
            assert_eq!(state.written(), expected.written(), "loop {tick}");
            assert_eq!(
                image.read_u32(image.address(0x338b5a4)).unwrap(),
                expected.game_time as u32
            );
            assert_eq!(
                image.read_u32(image.address(0x338b5a0)).unwrap(),
                expected.time_78 as u32
            );
            checked += 1;
        }
        assert_eq!(checked, 20);
        assert!(runs.next().is_none());
        println!("image step: {checked} clocks and phase sequences match the saved run");
    }

    #[test]
    fn failed_phase_discards_clock_and_service_writes() {
        let Some(mut image) = image() else { return };
        let game = game_object_address(&mut image).unwrap();
        let before = image.read::<0xa0>(game).unwrap();
        let local = image.address(0x338b5a4);
        let local_before = image.read_u32(local).unwrap();
        let counter = image.address(GAME_COUNTER);
        image.write_u32(counter, 73).unwrap();
        let scratch = 0x0001_0000_0000_0ffe;
        assert!(!image.contains(scratch));
        let error = run_step_in_memory(
            &mut image,
            &mut Services {
                prepare: |memory: &mut Image| {
                    memory.map_scratch(scratch, 4)?;
                    memory.write_u32(scratch, 42)?;
                    memory.write_u32(counter, 74)
                },
                call: |memory: &mut Image, object, site, target| {
                    assert_eq!(object, game);
                    assert_eq!((site, target), (0x98583d, 0x7c7630));
                    assert_ne!(memory.read_u32(local)?, local_before);
                    assert_eq!(memory.read_u32(scratch)?, 42);
                    Err(io::Error::new(io::ErrorKind::Unsupported, "missing phase"))
                },
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert_eq!(image.read::<0xa0>(game).unwrap(), before);
        assert_eq!(image.read_u32(local).unwrap(), local_before);
        assert_eq!(image.read_u32(counter).unwrap(), 73);
        assert!(!image.contains(scratch) && image.read_u32(scratch).is_err());
        assert!(!image.contains(scratch + 3));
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
