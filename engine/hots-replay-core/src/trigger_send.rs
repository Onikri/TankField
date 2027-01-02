//! [сессия sim-host, 2026-12-04] A generic trigger event sent by name from a script (Base98785): the native
//! `0x20dd470(text handle)` → `0xbfb7a0(text)` → `0xbfb130(text, source)` (the event object, type 4, its name
//! interned) → `0xac14c0(event)` (the event dispatched to the triggers through the ported `0xac0160`, under a
//! nesting guard of 1000).
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`); checked against the call lists of ticks 1000..1019
//! (`full_trace_tree.py --fixtures .. --watch 20dd470,bfb7a0,bfb130,ac14c0`).

/// The empty text object of a string without one.
pub const EMPTY_STRING: u64 = 0x2f2f7d0;
/// The seed of the name's hash (`0x2d2f90`).
pub const NAME_SEED: u32 = 0x18273645;
/// The nesting guard of `0xac14c0` (`0x36749e0`: limit, `+4`.., initialised once under bit 0 of `0x36749f4`).
pub const GUARD: u64 = 0x36749e0;
pub const GUARD_INIT: u64 = 0x36749f4;

/// The engine around the event. Addresses of the image are RVAs; `site` is a call's return address.
pub trait TriggerSendHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// A local (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x1ff6c20(handle, &reference)`: the text of a string handle (its object counted into `[reference]`).
    fn f1ff6c20(&mut self, site: u32, handle: u32, reference: u64) -> u64;
    /// `[[object] + offset](object)`: `+0x10` a reference taken, `+0x18` let go.
    fn virtual_call(&mut self, site: u32, object: u64, offset: u32);
    /// `[[event] + 0x50](event, &text)`: the event's description into a text builder.
    fn describe(&mut self, site: u32, event: u64, text: u64);
    /// `0xbfb7a0(&text)` ([`send_named`]), `0xbfb130(&text, source)` ([`named_event`]), `0xac14c0(event)`
    /// ([`dispatch`]).
    fn fbfb7a0(&mut self, site: u32, text: u64);
    fn fbfb130(&mut self, site: u32, text: u64, source: u64) -> u64;
    fn fac14c0(&mut self, site: u32, event: u64);
    /// `0xa3a9a0()`: the game; `0xa3b000(game, 4)`: whether triggers of kind 4 listen; `0xa8e600()`: the running
    /// trigger's source.
    fn fa3a9a0(&mut self, site: u32) -> u64;
    fn fa3b000(&mut self, site: u32, game: u64, kind: u32) -> bool;
    fn fa8e600(&mut self, site: u32) -> u64;
    /// `0xa38ab0(4)`: a new event of type 4.
    fn fa38ab0(&mut self, site: u32, kind: u32) -> u64;
    /// `0x2d2f90(chars, length, seed)`: the name's hash; `0x2d3c30(&reference, &text, hash)`: the interned name.
    fn f2d2f90(&mut self, site: u32, chars: u64, length: u32, seed: u32) -> u32;
    fn f2d3c30(&mut self, site: u32, reference: u64, text: u64, hash: u32);
    /// `0xa8e730(source, 0)`, `0xbfaf30(event, a)`: the event's source.
    fn fa8e730(&mut self, site: u32, source: u64, value: u32) -> u64;
    fn fbfaf30(&mut self, site: u32, event: u64, a: u64);
    /// `0xabf470(&out, &guard, &text)`: the guard's state for the event.
    fn fabf470(&mut self, site: u32, out: u64, guard: u64, text: u64);
    /// `0xac0160(event, &list)` (ported: `trigger_logic.rs`), `0xa3a860(event)`.
    fn fac0160(&mut self, site: u32, event: u64, list: u64);
    fn fa3a860(&mut self, site: u32, event: u64);
    /// `0x25f5e0(0x3014380, memory, bytes)` / `0x280220(memory, 0)`: a buffer freed.
    fn f25f5e0(&mut self, site: u32, pool: u64, memory: u64, bytes: u32);
    fn f280220(&mut self, site: u32, memory: u64, value: u32);
}

/// `0x20dd470(handle)`: the native: the text of the string handle, when it has at least one character, sent as a
/// named event ([`send_named`]); the reference to its object let go.
pub fn send_text<H: TriggerSendHost>(h: &mut H, handle: u32) {
    let reference = h.local(8);
    h.write_u64(reference, 0);
    let text = h.f1ff6c20(0x20dd487, handle, reference);
    let object = h.read_u64(reference);
    if text != 0 {
        let data = if object != 0 { object + 0x18 } else { EMPTY_STRING };
        if h.read_u32(data) >= 4 {
            let flags = h.read_u32(data + 4);
            let chars = if (flags >> 1) & 1 != 0 { h.read_u64(data + 8) } else { data + 8 };
            let length = (h.read_u32(data) >> 2) as u64;
            let pair = h.local(16);
            h.write_u64(pair, chars);
            h.write_u64(pair + 8, length);
            h.fbfb7a0(0x20dd4dc, pair);
        }
    }
    let object = h.read_u64(reference);
    if object != 0 {
        h.virtual_call(0x20dd4ec, object, 0x18);
    }
}

/// `0xbfb7a0(&text)`: when triggers of kind 4 listen, the named event made with the running trigger's source and
/// dispatched (a tail call of `0xac14c0`: its return address is the caller's).
pub fn send_named<H: TriggerSendHost>(h: &mut H, text: u64, return_site: u32) {
    let game = h.fa3a9a0(0xbfb7ae);
    if !h.fa3b000(0xbfb7bb, game, 4) {
        return;
    }
    let source = h.fa8e600(0xbfb7c4);
    let event = h.fbfb130(0xbfb7cf, text, source);
    h.fac14c0(return_site, event);
}

/// `0xbfb130(&text, source)`: a new event of type 4 named by the interned text (its hash seeded `NAME_SEED`), the
/// source set when it has one.
pub fn named_event<H: TriggerSendHost>(h: &mut H, text: u64, source: u64) -> u64 {
    let event = h.fa38ab0(0xbfb14f, 4);
    let reference = h.local(8);
    h.write_u64(reference, 0);
    let chars = h.read_u64(text);
    let length = h.read_u32(text + 8);
    let hash = h.f2d2f90(0xbfb16c, chars, length, NAME_SEED);
    h.f2d3c30(0xbfb17c, reference, text, hash);
    let name = h.read_u64(reference);
    let name = if name != 0 {
        h.virtual_call(0xbfb18c, name, 0x10);
        h.read_u64(reference)
    } else {
        name
    };
    let old = h.read_u64(event + 0x20);
    let name = if old != 0 {
        h.virtual_call(0xbfb1a3, old, 0x18);
        h.read_u64(reference)
    } else {
        name
    };
    h.write_u64(event + 0x20, name);
    if name != 0 {
        h.virtual_call(0xbfb1b7, name, 0x18);
    }
    if source != 0 {
        let a = h.fa8e730(0xbfb1c6, source, 0);
        if a != 0 {
            h.fbfaf30(0xbfb1d6, event, a);
        }
    }
    event
}

/// `0xac14c0(event)`: the event described, then, unless the nesting guard (limit 1000) refuses it, dispatched to the
/// triggers (`0xac0160` with an empty list of 0x40, freed after) and finished (`0xa3a860`); the guard's depth taken
/// back; the description freed.
pub fn dispatch<H: TriggerSendHost>(h: &mut H, event: u64) {
    let text = h.local(16);
    h.write_u32(text, 1);
    h.write_u64(text + 4, 0x21);
    h.write_u32(text + 0xc, 0);
    h.describe(0xac14f4, event, text);
    let init = h.read_u32(GUARD_INIT);
    if init & 1 == 0 {
        h.write_u32(GUARD, 1000);
        h.write_u32(GUARD_INIT, init | 1);
        h.write_u64(GUARD + 4, 0x14);
        h.write_u32(GUARD + 0xc, 0);
        h.write_u8(GUARD + 0x10, 1);
    }
    let out = h.local(8);
    h.fabf470(0xac153f, out, GUARD, text);
    let state = h.read_u64(out);
    if h.read_u8(state + 0x10) != 0
        && h.read_u32(state + 8) <= h.read_u32(state)
        && h.read_u32(state + 0xc) <= h.read_u32(state + 4)
    {
        let list = h.local(0x18);
        h.write_u32(list, 0);
        h.write_u32(list + 8, 0);
        h.write_u64(list + 0x10, 0);
        h.write_u32(list + 0xc, 0x40);
        h.fac0160(0xac157b, event, list);
        h.fa3a860(0xac1583, event);
        let memory = h.read_u64(list + 0x10);
        if memory != 0 {
            if h.read_u32(list + 0xc) & 0x8000_0000 == 0 {
                let bytes = h.read_u32(list + 8).wrapping_mul(4);
                h.f25f5e0(0xac15b3, 0x3014380, memory, bytes);
            } else {
                h.f280220(0xac15bc, memory, 0);
            }
            h.write_u64(list + 0x10, 0);
        }
    }
    let depth = h.read_u32(state + 0xc).wrapping_sub(1);
    h.write_u32(state + 0xc, depth);
    if depth == 0 {
        h.write_u32(state + 8, 0);
        h.write_u8(state + 0x10, 1);
    }
    let flags = h.read_u32(text + 4);
    if flags & 2 != 0 && flags & 1 != 0 {
        let memory = h.read_u64(text + 8);
        h.f280220(0xac15e6, memory, 0);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{assert_same_calls, Call, Run};
    use std::collections::HashMap;

    /// The chain's calls against a traced call list; decisions from the trace (a branch is taken when the calls it
    /// makes follow). A call into the caller's page makes no passage: `0:<target>` in the trace.
    struct Recorder {
        traced: Vec<Call>,
        calls: Vec<Call>,
        memory: HashMap<u64, u8>,
        locals: u64,
        text: u64,
        list: u64,
    }

    impl Recorder {
        fn new(traced: Vec<Call>) -> Self {
            Recorder { traced, calls: Vec::new(), memory: HashMap::new(), locals: 0x5000_0000, text: 0, list: 0 }
        }
        fn has(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }
        fn call(&mut self, site: u32, target: u32) {
            self.calls.push((site, target));
        }
        fn byte(&self, at: u64) -> u8 {
            *self.memory.get(&at).unwrap_or(&0)
        }
    }

    const OBJECT: u64 = 0x8000_0000;

    impl TriggerSendHost for Recorder {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.byte(at)
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            (0..4).fold(0, |v, i| v | (self.byte(at + i) as u32) << (8 * i))
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            (0..8).fold(0, |v, i| v | (self.byte(at + i) as u64) << (8 * i))
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.memory.insert(at, value);
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            for (i, b) in value.to_le_bytes().into_iter().enumerate() {
                self.memory.insert(at + i as u64, b);
            }
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            for (i, b) in value.to_le_bytes().into_iter().enumerate() {
                self.memory.insert(at + i as u64, b);
            }
        }
        fn local(&mut self, bytes: u32) -> u64 {
            let at = self.locals;
            self.locals += (bytes as u64 + 15) & !15;
            at
        }
        fn f1ff6c20(&mut self, site: u32, _handle: u32, reference: u64) -> u64 {
            self.call(site, 0x1ff6c20);
            if self.has(0x20dd4ec) {
                self.write_u64(reference, OBJECT);
            }
            if self.has(0x20dd4dc) {
                self.write_u32(OBJECT + 0x18, 4 * 5); // five characters
                1
            } else {
                0
            }
        }
        fn virtual_call(&mut self, site: u32, _object: u64, _offset: u32) {
            let target = self.traced.get(self.calls.len()).filter(|c| c.0 == site).map_or(0, |c| c.1);
            self.call(site, target);
        }
        fn describe(&mut self, site: u32, _event: u64, text: u64) {
            self.virtual_call(site, 0, 0x50);
            if self.has(0xac15e6) {
                self.write_u32(text + 4, 3);
            }
            self.text = text;
        }
        fn fbfb7a0(&mut self, site: u32, _text: u64) {
            self.call(site, 0xbfb7a0);
        }
        fn fbfb130(&mut self, _site: u32, _text: u64, _source: u64) -> u64 {
            self.call(0, 0xbfb130);
            0x9000_0000
        }
        fn fac14c0(&mut self, site: u32, _event: u64) {
            self.call(site, 0xac14c0);
        }
        fn fa3a9a0(&mut self, site: u32) -> u64 {
            self.call(site, 0xa3a9a0);
            0
        }
        fn fa3b000(&mut self, site: u32, _game: u64, _kind: u32) -> bool {
            self.call(site, 0xa3b000);
            self.has(0xbfb7c4)
        }
        fn fa8e600(&mut self, site: u32) -> u64 {
            self.call(site, 0xa8e600);
            0x9100_0000
        }
        fn fa38ab0(&mut self, site: u32, _kind: u32) -> u64 {
            self.call(site, 0xa38ab0);
            0x9200_0000
        }
        fn f2d2f90(&mut self, site: u32, _chars: u64, _length: u32, _seed: u32) -> u32 {
            self.call(site, 0x2d2f90);
            0
        }
        fn f2d3c30(&mut self, site: u32, reference: u64, _text: u64, _hash: u32) {
            self.call(site, 0x2d3c30);
            if self.has(0xbfb18c) {
                self.write_u64(reference, OBJECT);
            }
        }
        fn fa8e730(&mut self, site: u32, _source: u64, _value: u32) -> u64 {
            self.call(site, 0xa8e730);
            if self.has(0xbfb1d6) {
                1
            } else {
                0
            }
        }
        fn fbfaf30(&mut self, site: u32, _event: u64, _a: u64) {
            self.call(site, 0xbfaf30);
        }
        fn fabf470(&mut self, site: u32, out: u64, _guard: u64, _text: u64) {
            self.call(site, 0xabf470);
            let state = 0x9300_0000;
            self.write_u64(out, state);
            self.write_u32(state, 1000);
            self.write_u32(state + 4, 0x14);
            self.write_u32(state + 0xc, 1);
            self.write_u8(state + 0x10, self.has(0xac157b) as u8);
        }
        fn fac0160(&mut self, site: u32, _event: u64, list: u64) {
            self.call(site, 0xac0160);
            if self.has(0xac15b3) || self.has(0xac15bc) {
                self.write_u64(list + 0x10, OBJECT);
                if self.has(0xac15bc) {
                    self.write_u32(list + 0xc, 0x8000_0040);
                }
            }
            self.list = list;
        }
        fn fa3a860(&mut self, site: u32, _event: u64) {
            self.call(site, 0xa3a860);
        }
        fn f25f5e0(&mut self, site: u32, _pool: u64, _memory: u64, _bytes: u32) {
            self.call(site, 0x25f5e0);
        }
        fn f280220(&mut self, site: u32, _memory: u64, _value: u32) {
            self.call(site, 0x280220);
        }
    }

    /// The calls with their sites in `own`, without the markers.
    fn own(run: &Run, range: std::ops::Range<u32>) -> Vec<Call> {
        run.own_calls(range).into_iter().filter(|c| c.call.0 != 0).map(|c| c.call).collect()
    }

    pub fn check_send_text(run: &Run) {
        if run.caller == 0 {
            // the frame the trace infers from the tail call of 0xbfb7a0 (return address 0x20dd4dc): only that call
            assert_eq!(run.call_list(), vec![(0x20dd4dc, 0xac14c0)]);
            return;
        }
        let mut r = Recorder::new(own(run, 0x20dd470..0x20dd4f1));
        send_text(&mut r, 0x56e3);
        assert_same_calls(&r.calls, &r.traced);
    }

    pub fn check_send_named(run: &Run) {
        // its own calls, the call of 0xbfb130 inside its page, and the tail call (return address of its caller)
        let traced: Vec<Call> = run
            .own_calls(0xbfb7a0..0xbfb7e2)
            .into_iter()
            .map(|c| c.call)
            .filter(|c| *c != (0, 0x20dd470))
            .chain(run.call_list().into_iter().filter(|c| c.1 == 0xac14c0))
            .collect();
        let mut r = Recorder::new(traced);
        send_named(&mut r, 0x6000_0000, run.caller);
        assert_same_calls(&r.calls, &r.traced);
    }

    pub fn check_named_event(run: &Run) {
        let mut r = Recorder::new(own(run, 0xbfb130..0xbfb1e9));
        named_event(&mut r, 0x6000_0000, 0x9100_0000);
        assert_same_calls(&r.calls, &r.traced);
    }

    pub fn check_dispatch(run: &Run) {
        let mut r = Recorder::new(own(run, 0xac14c0..0xac15f6));
        dispatch(&mut r, 0x9200_0000);
        assert_same_calls(&r.calls, &r.traced);
    }

    #[test]
    fn chain_against_its_call_lists() {
        let Ok(folder) = std::env::var("GALAXY_VM_ENTRY_FIXTURES") else {
            eprintln!("GALAXY_VM_ENTRY_FIXTURES not set: skipped");
            return;
        };
        let checks: [(u32, fn(&Run)); 4] = [
            (0x20dd470, check_send_text),
            (0xbfb7a0, check_send_named),
            (0xbfb130, check_named_event),
            (0xac14c0, check_dispatch),
        ];
        for (rva, check) in checks {
            let text = std::fs::read_to_string(format!("{folder}/{rva:x}.txt")).unwrap();
            let runs = crate::trace_fixture::parse(&text, None);
            for run in &runs {
                check(run);
            }
            eprintln!("{rva:x}: {} invocations match", runs.len());
        }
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
