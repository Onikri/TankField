//! [сессия sim-host, 2026-12-04] Ordered archives supply game events to the simulator one tick at a time.

use super::{EventStream, ReplayError, ReplayEvent, ReplayEvents, ReplaySchema, StormReplay};
use std::{iter::Peekable, ops::RangeInclusive};

/// Archive inputs in wire order for a game loop. Loop zero holds startup inputs.
pub struct GameTick<'a> {
    pub game_loop: u32,
    pub events: Vec<ReplayEvent<'a>>,
}

pub struct GameTicks<'a> {
    events: Peekable<ReplayEvents<'a>>,
    loops: RangeInclusive<u32>,
    failed: bool,
}

impl StormReplay {
    /// Walk from loop zero through the archive's declared end, including loops without inputs.
    /// Decode failures stop the cursor before it can return an incomplete batch.
    pub fn game_ticks<'a>(
        &'a self,
        schema: &'a ReplaySchema,
    ) -> Result<GameTicks<'a>, ReplayError> {
        Ok(GameTicks {
            events: self.events(schema, EventStream::Game)?.peekable(),
            loops: 0..=self.header.game_loops,
            failed: false,
        })
    }
}

impl<'a> Iterator for GameTicks<'a> {
    type Item = Result<GameTick<'a>, ReplayError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        let game_loop = self.loops.next()?;
        let mut events = Vec::new();
        while let Some(next) = self.events.peek() {
            if matches!(next, Ok(event) if event.game_loop > game_loop) {
                if self.loops.is_empty() {
                    self.failed = true;
                    return Some(Err(ReplayError::Archive(
                        "game event past the replay's last loop",
                    )));
                }
                break;
            }
            match self.events.next().unwrap() {
                Ok(event) => events.push(event),
                Err(error) => {
                    self.failed = true;
                    return Some(Err(error));
                }
            }
        }
        Some(Ok(GameTick { game_loop, events }))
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
