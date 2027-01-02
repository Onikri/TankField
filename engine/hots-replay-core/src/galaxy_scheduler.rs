//! Suspension and resume for Galaxy threads. Script globals and handles stay in the shared VM host.

use crate::galaxy_vm::{self, VmHost, RUNNING, SLOT, SLOTS, SP, STACK, STATUS};
use crate::galaxy_vm_entry::WAITING;
use std::collections::BTreeMap;

pub(crate) struct Continuation {
    pub(crate) state: u64,
    stack: Vec<u8>,
    slots: Vec<u8>,
}

impl Continuation {
    pub(crate) fn save(host: &mut impl VmHost, state: u64) -> Result<Self, ThreadError> {
        let stack_size = host.read_u32(state + SP);
        let slot_size = host.read_u32(state + SLOT);
        if stack_size > 0x10000 || stack_size % 4 != 0 || slot_size > 0x4000 || slot_size % 2 != 0 {
            return Err(ThreadError::InvalidStack);
        }
        let stack = (0..u64::from(stack_size))
            .map(|offset| host.read_u8(STACK + offset))
            .collect();
        let slots = (0..u64::from(slot_size))
            .map(|offset| host.read_u8(SLOTS + offset))
            .collect();
        Ok(Self {
            state,
            stack,
            slots,
        })
    }

    pub(crate) fn resume(self, host: &mut impl VmHost) -> u32 {
        for (offset, value) in self.stack.into_iter().enumerate() {
            host.write_u8(STACK + offset as u64, value);
        }
        for (offset, value) in self.slots.into_iter().enumerate() {
            host.write_u8(SLOTS + offset as u64, value);
        }
        host.write_u32(self.state + STATUS, RUNNING);
        galaxy_vm::interpret(host, self.state)
    }
}

/// The waiting Galaxy threads, keyed by thread state. The runtime gives every new thread a higher state address
/// (`Runtime::enter`), so the key order is the creation order.
///
/// Base98785 keeps one `0x170`-byte record per thread in a list headed at `0x2f71510`: `0xac0540` creates it with
/// `0xa8ee80` → `0xa8d560`, which links it at the head (`0xa8d4b0`), so the list runs from the newest thread to the
/// oldest. A wait only sets the record's condition (`0xa8e930`, status `0x2008006d` → `0xa8e6d0`): the record keeps
/// its place. A finished thread's record is marked (`+0x20 |= 4`) and, while a walk runs (`[0x364f510] > 0`), only
/// freed after it (`0x364f1f8`, else `0xa8e020` at once).
///
/// The walk `0xa8ed90` (both phases of `0xac0c90`) follows the list from its head once and checks each record when
/// it gets there (`0xa8d710`; a time wait passes when the elapsed time reached the duration, a soundtrack wait when
/// every needed player reported the soundtrack done). A thread that waits
/// again, or a thread created during the walk (linked ahead of it), is checked by the next walk.
#[derive(Default)]
pub struct ThreadScheduler {
    sleeping: BTreeMap<u64, (Wait, Continuation)>,
}

/// The condition kept in a thread record (`+0x28`, set by `0xa8f8f0`, which also clears the done mask `+0x168`)
/// and tested by `0xa8d710`.
enum Wait {
    /// Kind 0: the elapsed time reached the duration.
    Time(u64),
    /// Kind 4 (`SoundtrackWait`, `0x20d60f0`): `0xa8f5b0` sets the bit of each player whose client reported the
    /// soundtrack done (`+0x168`); the wait ends when every player whose record (`0x9d4d50`) is playing (`+0` bit 0)
    /// and of type 1 (`+0x1d`) has his bit.
    Soundtrack { catalog: String, done: u16 },
    /// Kind 3 (`SoundWait`, `0x20d5550`): `0xa8f4b0` sets the bit of each player whose client reported the sound's
    /// offset (`+0x168`, record `+0x40` = the sound handle); `0xa8fee0` ends the wait when every playing player of
    /// type 1 in the sound's player mask (`+0xa0`) has his bit, or at once when the handle no longer names a sound.
    Sound { handle: u32, done: u16 },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ThreadError {
    VmIsNotWaiting,
    InvalidStack,
    AlreadySuspended,
}

impl ThreadScheduler {
    /// The threads one walk `0xa8ed90` visits, in its order: those waiting when it starts, newest first. Resume each
    /// with [`Self::is_due`] and [`Self::resume`] in this order.
    pub fn walk(&self) -> Vec<u64> {
        self.sleeping.keys().rev().copied().collect()
    }

    /// The newest waiting thread whose wait has elapsed at `tick`.
    pub fn next_due(&self, tick: u64) -> Option<u64> {
        self.sleeping
            .iter()
            .rev()
            .find_map(|(&state, (wait, _))| matches!(wait, Wait::Time(wake) if *wake <= tick).then_some(state))
    }

    /// Called after a native returns WAITING. The host keeps the thread state record
    /// and its globals; the continuation keeps only the shared execution buffers.
    pub fn suspend(&mut self, host: &mut impl VmHost, state: u64, wake_tick: u64) -> Result<(), ThreadError> {
        if host.read_u32(state + STATUS) != WAITING {
            return Err(ThreadError::VmIsNotWaiting);
        }
        if self.sleeping.contains_key(&state) {
            return Err(ThreadError::AlreadySuspended);
        }
        let continuation = Continuation::save(host, state)?;
        self.sleeping.insert(state, (Wait::Time(wake_tick), continuation));
        Ok(())
    }

    /// `SoundtrackWait` (`0x20d60f0`): a kind-4 wait on the soundtrack `catalog`, with an empty done mask.
    pub fn suspend_soundtrack(&mut self, host: &mut impl VmHost, state: u64, catalog: String) -> Result<(), ThreadError> {
        if host.read_u32(state + STATUS) != WAITING {
            return Err(ThreadError::VmIsNotWaiting);
        }
        if self.sleeping.contains_key(&state) {
            return Err(ThreadError::AlreadySuspended);
        }
        let continuation = Continuation::save(host, state)?;
        self.sleeping.insert(state, (Wait::Soundtrack { catalog, done: 0 }, continuation));
        Ok(())
    }

    /// `SoundWait` (`0x20d5550`): a kind-3 wait on the sound `handle`, with an empty done mask.
    pub fn suspend_sound(&mut self, host: &mut impl VmHost, state: u64, handle: u32) -> Result<(), ThreadError> {
        if host.read_u32(state + STATUS) != WAITING {
            return Err(ThreadError::VmIsNotWaiting);
        }
        if self.sleeping.contains_key(&state) {
            return Err(ThreadError::AlreadySuspended);
        }
        let continuation = Continuation::save(host, state)?;
        self.sleeping.insert(state, (Wait::Sound { handle, done: 0 }, continuation));
        Ok(())
    }

    /// `0xa8f4b0(player, handle)`: every thread waiting (kind 3) on that sound gets the player's bit.
    pub fn sound_offset(&mut self, player: u8, handle: u32) {
        for (wait, _) in self.sleeping.values_mut() {
            if let Wait::Sound { handle: waited, done } = wait {
                if *waited == handle {
                    *done |= 1 << (player & 0xf);
                }
            }
        }
    }

    /// `0xa8f5b0(player, link)`: every thread waiting (kind 4) on that soundtrack gets the player's done bit.
    pub fn soundtrack_done(&mut self, player: u8, catalog: &str) {
        for (wait, _) in self.sleeping.values_mut() {
            if let Wait::Soundtrack { catalog: waited, done } = wait {
                if waited == catalog {
                    *done |= 1 << (player & 0xf);
                }
            }
        }
    }

    /// CRC adapter / diagnostics: waiting thread states with their saved execution buffers.
    pub(crate) fn crc_sleeping(&self) -> Vec<(u64, u8, u64, &[u8], &[u8])> {
        self.sleeping.iter().map(|(&state, (wait, cont))| {
            let (kind, arg) = match wait {
                Wait::Time(wake) => (0u8, *wake),
                Wait::Sound { handle, done } => (3, u64::from(*handle) | (u64::from(*done) << 32)),
                Wait::Soundtrack { done, .. } => (4, u64::from(*done)),
            };
            (state, kind, arg, cont.stack.as_slice(), cont.slots.as_slice())
        }).collect()
    }

    /// The soundtracks waited on, in thread order (for reports).
    pub fn soundtrack_waits(&self) -> impl Iterator<Item = &str> {
        self.sleeping.values().filter_map(|(wait, _)| match wait {
            Wait::Soundtrack { catalog, .. } => Some(catalog.as_str()),
            Wait::Time(_) | Wait::Sound { .. } => None,
        })
    }

    /// The walk's check of one thread (`0xa8d710` → `0xa90e60`): resumed when it still waits and its wait elapsed
    /// at `tick`. The caller handles the returned status, including saving it again if a native requested another
    /// wait, before checking the next thread of the walk.
    /// `soundtrack_players` is the mask of players a kind-3 or kind-4 wait needs (playing, type 1);
    /// `sound_players` gives the player mask (`+0xa0`) of a live sound handle.
    pub fn is_due(
        &self,
        state: u64,
        tick: u64,
        soundtrack_players: u16,
        sound_players: &dyn Fn(u32) -> Option<u32>,
    ) -> bool {
        match self.sleeping.get(&state).map(|(wait, _)| wait) {
            None => false,
            Some(Wait::Time(wake)) => *wake <= tick,
            Some(Wait::Soundtrack { done, .. }) => soundtrack_players & !done == 0,
            Some(Wait::Sound { handle, done }) => sound_players(*handle)
                .is_none_or(|mask| soundtrack_players & (mask as u16) & !done == 0),
        }
    }

    /// Resume a sleeping thread (after [`Self::is_due`]).
    pub fn resume(&mut self, host: &mut impl VmHost, state: u64) -> Option<u32> {
        let (_, continuation) = self.sleeping.remove(&state)?;
        Some(continuation.resume(host))
    }

    /// Resume the newest due thread (one step of a walk whose list did not change).
    pub fn resume_due(&mut self, host: &mut impl VmHost, tick: u64) -> Option<(u64, u32)> {
        let state = self.next_due(tick)?;
        if !self.is_due(state, tick, 0, &|_| None) {
            return None;
        }
        self.resume(host, state).map(|status| (state, status))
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
