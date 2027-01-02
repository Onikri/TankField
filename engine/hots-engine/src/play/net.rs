//! Sockets that lead nowhere but to the client itself: its network thread wakes itself through a connection to 127.0.0.1. Every other
//! address cannot be reached, no name is known. Nothing leaves the player.
use super::{kernel, system::Machine};
use crate::rt::*;
use std::collections::{HashMap, VecDeque};

#[derive(Default, Debug)]
struct Socket { family: u16, stream: bool, port: u16, to: u16, peer: Option<u64>, over: bool, at_once: bool, listens: bool, waiting: VecDeque<u64>, bytes: VecDeque<u8>, letters: VecDeque<(u16, Vec<u8>)> }
#[derive(Default, Debug)]
struct Net { sockets: HashMap<u64, Socket>, made: u64, ports: u16 }
static mut NET: Option<Net> = None;
fn net() -> &'static mut Net { unsafe { NET.get_or_insert_with(Default::default) } }

/// What is kept here of the client's state (memo.rs).
pub fn told() -> Vec<(&'static str, String)> { let mut all: Vec<_> = net().sockets.iter().collect(); all.sort_by_key(|x| *x.0); vec![("sockets", format!("{all:?} {} {}", net().made, net().ports))] }

const FAILED: u64 = u32::MAX as u64;
const WOULD_WAIT: u32 = 10035;
const NOT_A_SOCKET: u32 = 10038;
const UNREACHABLE: u32 = 10051;
const GONE: u32 = 10054;
const NOT_CONNECTED: u32 = 10057;
const REFUSED: u32 = 10061;

/// The port of an address of this computer (or of none in particular).
unsafe fn here(at: u64) -> Option<u16> {
    let own = match r16(at) {
        2 => r8(at + 4) == 127 || r32(at + 4) == 0,
        23 => (0..15).all(|k| r8(at + 8 + k) == 0) && r8(at + 23) < 2,
        _ => false,
    };
    own.then(|| r16(at + 2).swap_bytes())
}
unsafe fn write_address(family: u16, port: u16, at: u64, len: u64) {
    if at == 0 || len == 0 { return }
    let size = if family == 23 { 28 } else { 16 };
    let mut b = [0u8; 28];
    b[..2].copy_from_slice(&family.to_le_bytes());
    b[2..4].copy_from_slice(&port.to_be_bytes());
    if family == 23 { b[23] = 1 } else { b[4..8].copy_from_slice(&[127, 0, 0, 1]) }
    let n = size.min(r32(len) as usize);
    std::ptr::copy_nonoverlapping(b.as_ptr(), at as *mut u8, n);
    w32(len, size as u32);
}
impl Net {
    fn add(&mut self, s: Socket) -> u64 { self.made += 4; let h = 0x2000_0000 + self.made; self.sockets.insert(h, s); h }
    fn port(&mut self) -> u16 { self.ports += 1; 49152 + self.ports }
    /// Something to read: bytes, a letter, a connection, or the end.
    fn readable(&self, h: u64) -> bool { self.sockets.get(&h).is_some_and(|s| !s.bytes.is_empty() || !s.letters.is_empty() || !s.waiting.is_empty() || s.over) }
    fn writable(&self, h: u64) -> bool { self.sockets.get(&h).is_some_and(|s| !s.stream || s.peer.is_some()) }
    fn ends(&mut self, h: u64) { if let Some(p) = self.sockets.get(&h).and_then(|s| s.peer).and_then(|p| self.sockets.get_mut(&p)) { p.over = true; p.peer = None } }
}
/// Waits until there is something to read; false: this socket does not wait.
unsafe fn arrives(m: &mut Machine, h: u64) -> bool {
    while !net().readable(h) {
        match net().sockets.get(&h) { None => { m.error = NOT_A_SOCKET; return false } Some(s) if s.at_once => { m.error = WOULD_WAIT; return false } _ => kernel::sleep(1) }
    }
    true
}
unsafe fn list(at: u64) -> Vec<u64> { if at == 0 { Vec::new() } else { (0..r32(at) as u64).map(|k| r64(at + 8 + 8 * k)).collect() } }
unsafe fn keep(at: u64, these: &[u64]) { if at != 0 { w32(at, these.len() as u32); for (k, h) in these.iter().enumerate() { w64(at + 8 + 8 * k as u64, *h) } } }

type Answer = unsafe fn(&mut Machine, &[u64; 16]) -> u64;
pub fn answer(name: &str) -> Option<Answer> {
    #[allow(unused_unsafe)]
    Some(unsafe { match name {
        "socket" => |m, a| { m.error = 0; net().add(Socket { family: a[0] as u16, stream: a[1] as u32 == 1, ..Default::default() }) },
        "closesocket" => |m, a| { net().ends(a[0]); if net().sockets.remove(&a[0]).is_none() { m.error = NOT_A_SOCKET; return FAILED } 0 },
        "shutdown" => |_, a| { net().ends(a[0]); 0 },
        "bind" => |m, a| {
            let Some(port) = here(a[1]) else { m.error = 10049; return FAILED };
            let port = if port == 0 { net().port() } else { port };
            let Some(s) = net().sockets.get_mut(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED };
            s.port = port; 0
        },
        "listen" => |m, a| { let Some(s) = net().sockets.get_mut(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED }; s.listens = true; 0 },
        "connect" => |m, a| {
            let Some(to) = here(a[1]) else { m.error = UNREACHABLE; return FAILED };
            let n = net();
            let own = n.port();
            let Some(s) = n.sockets.get_mut(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED };
            s.to = to;
            if s.port == 0 { s.port = own }
            if !s.stream { return 0 }
            let (own, family) = (s.port, s.family);
            let Some(host) = n.sockets.iter().find(|(_, x)| x.listens && x.port == to).map(|(h, _)| *h) else { m.error = REFUSED; return FAILED };
            let other = n.add(Socket { family, stream: true, port: to, to: own, peer: Some(a[0]), ..Default::default() });
            n.sockets.get_mut(&a[0]).unwrap().peer = Some(other);
            n.sockets.get_mut(&host).unwrap().waiting.push_back(other);
            0
        },
        "accept" => |m, a| {
            if !arrives(m, a[0]) { return u64::MAX }
            let Some(h) = net().sockets.get_mut(&a[0]).and_then(|s| s.waiting.pop_front()) else { m.error = 10022; return u64::MAX };
            let s = &net().sockets[&h];
            write_address(s.family, s.to, a[1], a[2]);
            h
        },
        "send" => |m, a| {
            let n = net();
            let Some(s) = n.sockets.get(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED };
            let data = std::slice::from_raw_parts(a[1] as *const u8, a[2] as u32 as usize);
            if !s.stream { let (from, to) = (s.port, s.to); return letter(m, from, to, data) }
            let Some(p) = s.peer else { m.error = if s.over { GONE } else { NOT_CONNECTED }; return FAILED };
            n.sockets.get_mut(&p).unwrap().bytes.extend(data);
            data.len() as u64
        },
        "sendto" => |m, a| {
            let Some(to) = here(a[4]) else { m.error = UNREACHABLE; return FAILED };
            let own = net().port();
            let Some(s) = net().sockets.get_mut(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED };
            if s.port == 0 { s.port = own }
            let from = s.port;
            letter(m, from, to, std::slice::from_raw_parts(a[1] as *const u8, a[2] as u32 as usize))
        },
        "recv" | "recvfrom" => |m, a| {
            if !arrives(m, a[0]) { return FAILED }
            let s = net().sockets.get_mut(&a[0]).unwrap();
            let into = std::slice::from_raw_parts_mut(a[1] as *mut u8, a[2] as u32 as usize);
            let looks = a[3] as u32 & 2 != 0;
            let from = m.short(m.target) == "recvfrom";
            if s.stream {
                let n = into.len().min(s.bytes.len());
                for (k, b) in s.bytes.iter().take(n).enumerate() { into[k] = *b }
                if !looks { s.bytes.drain(..n); }
                if from { write_address(s.family, s.to, a[4], a[5]) }
                return n as u64
            }
            let Some((sender, text)) = (if looks { s.letters.front().cloned() } else { s.letters.pop_front() }) else { return 0 };
            let n = into.len().min(text.len());
            into[..n].copy_from_slice(&text[..n]);
            if from { write_address(s.family, sender, a[4], a[5]) }
            if n < text.len() { m.error = 10040; return FAILED }
            n as u64
        },
        "select" => |m, a| {
            let (r, w) = (list(a[1]), list(a[2]));
            if r.is_empty() && w.is_empty() && list(a[3]).is_empty() { m.error = 10022; return FAILED }
            if r.iter().chain(&w).any(|h| !net().sockets.contains_key(h)) { m.error = NOT_A_SOCKET; return FAILED }
            let mut left = if a[4] == 0 { u64::MAX } else { r32(a[4]) as u64 * 1000 + (r32(a[4] + 4) as u64).div_ceil(1000) };
            loop {
                let (r, w): (Vec<u64>, Vec<u64>) = (r.iter().copied().filter(|h| net().readable(*h)).collect(), w.iter().copied().filter(|h| net().writable(*h)).collect());
                if !r.is_empty() || !w.is_empty() || left == 0 {
                    keep(a[1], &r); keep(a[2], &w); keep(a[3], &[]);
                    if left == 0 && r.is_empty() && w.is_empty() { kernel::give_way() }
                    return (r.len() + w.len()) as u64
                }
                kernel::sleep(1);
                if left != u64::MAX { left -= 1 }
            }
        },
        "__WSAFDIsSet" => |_, a| list(a[1]).contains(&a[0]) as u64,
        "ioctlsocket" => |m, a| {
            let Some(s) = net().sockets.get_mut(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED };
            match a[1] as u32 {
                0x8004_667e => s.at_once = r32(a[2]) != 0,
                0x4004_667f => w32(a[2], if s.stream { s.bytes.len() } else { s.letters.front().map_or(0, |l| l.1.len()) } as u32),
                _ => { m.error = 10022; return FAILED }
            }
            0
        },
        "setsockopt" => |_, _| 0,
        "getsockopt" => |_, a| { if a[3] != 0 && a[4] != 0 && r32(a[4]) >= 4 { w32(a[3], 0); w32(a[4], 4) } 0 }, // no error, nothing set
        "getsockname" | "getpeername" => |m, a| {
            let Some(s) = net().sockets.get(&a[0]) else { m.error = NOT_A_SOCKET; return FAILED };
            let own = m.short(m.target) == "getsockname";
            if !own && s.peer.is_none() { m.error = NOT_CONNECTED; return FAILED }
            write_address(s.family, if own { s.port } else { s.to }, a[1], a[2]); 0
        },
        "WSAIoctl" => |m, _| { m.error = 10045; FAILED },
        _ => return None,
    } })
}
unsafe fn letter(m: &mut Machine, from: u16, to: u16, data: &[u8]) -> u64 {
    match net().sockets.values_mut().find(|s| !s.stream && s.port == to) { Some(s) => { s.letters.push_back((from, data.to_vec())); data.len() as u64 } None => { m.error = GONE; FAILED } }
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
