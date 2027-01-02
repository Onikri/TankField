//! Looks whether a rooms' server can be reached and how well, without the game.
//!   room-probe SERVER                                      does it answer (needs no password)
//!   room-probe --make SERVER --pass-file FILE [--seconds N]  opens a room, prints its invitation and stays in it as the coach
//!      with --land N: the room is on a map of one's own, N bytes long, under the longest name there is
//!   room-probe --join INVITATION [--seconds N]             goes in, gives an order twice a second and measures
//! SERVER and INVITATION: `host:port/CODE/FINGERPRINT`, as the client shows them.
use hots_room::{
    client::{Client, News, Say},
    invite::Invite,
    wire::*,
};
use std::{
    collections::HashMap,
    sync::mpsc::channel,
    time::{Duration, Instant},
};

/// Both sides of a measurement say the same here, no real client does.
const ENGINE: u64 = 0x524f_4f4d_5052_4f42;
const PLACE: u8 = 6;

fn row(name: &str, mut all: Vec<f32>) {
    if all.is_empty() {
        return println!("{name}: nothing");
    }
    all.sort_by(f32::total_cmp);
    let at = |part: f32| all[((all.len() - 1) as f32 * part) as usize];
    println!("{name}, ms: half {:.0}, 95% {:.0}, 99% {:.0}, most {:.0} ({} times)", at(0.5), at(0.95), at(0.99), at(1.0), all.len());
}
const LONGEST: &str = "own-208x160-StormKingsCrestGardens-6-7-braxisholdoutdata_conveyorbelts_gardenofterrordata_overwatchdata_starcraft_volskayadata_warheadjunctiondata";
fn fold(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, b| (sum ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|k| args.get(k + 1).cloned());
    let seconds: u64 = option("--seconds").map_or(Ok(60), |n| n.parse())?;
    let (make, join) = (option("--make"), option("--join"));
    let line = make.clone().or(join.clone()).or(args.first().cloned()).ok_or("room-probe SERVER | --make SERVER --pass-file FILE | --join INVITATION")?;
    let invite: Invite = line.parse()?;
    let land: Vec<u8> = (0..option("--land").map_or(Ok(0), |n| n.parse::<u32>())?).map(|k| (k.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let door = if make.is_some() {
        let pass = std::fs::read_to_string(option("--pass-file").ok_or("--pass-file FILE")?)?.trim().to_owned();
        let map = if land.is_empty() { "probe" } else { LONGEST };
        let start = Start { build: 0, map: map.into(), map_sum: 0, seed: 1, first: 0 };
        if land.is_empty() { Door::Make { mode: Mode::Group, start, pass, loops: 0 } } else { Door::MakeOwn { mode: Mode::Group, start, pass, loops: 1, land: land.len() as u32 } }
    } else {
        // a room of this name there is none: the server's «no» is the answer that is wanted
        Door::Join { code: if join.is_some() { invite.code.clone() } else { "AAAAAAAA".into() } }
    };
    let (to, news) = channel();
    let began = Instant::now();
    let tell = Box::new(move |what| drop(to.send((Instant::now(), what))));
    let client = Client::connect(invite.clone(), ENGINE, "probe".into(), door, tell);
    let (mut me, mut epoch, mut slot, mut said) = (0, 0, 0, false);
    let (mut frames, mut sum, mut lost, mut order) = (0u32, 0xcbf2_9ce4_8422_2325u64, 0, 0u32);
    if !land.is_empty() && make.is_some() {
        // the loop the room began with is the coach's own, the server does not send it back to him
        (frames, sum) = (1, write(&Frame { at: 0, done: Vec::new() }).iter().fold(sum, |s, b| (s ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)));
    }
    let (mut ways, mut gaps, mut delays) = (Vec::new(), Vec::new(), Vec::new());
    let mut given: HashMap<u32, Instant> = HashMap::new();
    let (mut last_frame, mut last_order) = (None::<Instant>, Instant::now());
    while began.elapsed() < Duration::from_secs(seconds) {
        if slot == PLACE && last_order.elapsed() > Duration::from_millis(500) {
            (order, last_order) = (order + 1, Instant::now());
            given.insert(order, last_order);
            client.say(Say::Act(Done { slot, action: Action::Order { units: vec![order], ability: String::new(), index: 0, aim: Aim::None, queued: false } }));
        }
        let Ok((when, what)) = news.recv_timeout(Duration::from_millis(5)) else { continue };
        match what {
            News::In(id) => {
                me = id;
                if !land.is_empty() {
                    client.say(Say::Ask(Ask::Before { done: Vec::new(), last: true }));
                    for (k, part) in land.chunks(LAND_PART).enumerate() {
                        client.say(Say::Ask(Ask::Land { part: part.to_vec(), last: (k + 1) * LAND_PART >= land.len() }));
                    }
                    println!("land {} bytes, sum {:016x}", land.len(), fold(&land));
                    client.say(Say::Ask(Ask::Pause(false)));
                }
                println!("in after {} ms", began.elapsed().as_millis());
                if join.is_some() {
                    client.say(Say::Ask(Ask::Slot { member: me, slot: PLACE }));
                }
            }
            News::Room(room) => {
                epoch = room.epoch;
                slot = room.members.iter().find(|m| m.id == me).map_or(0, |m| m.slot);
                if make.is_some() && !said {
                    said = true;
                    println!("invitation {}", Invite { code: room.code.clone(), ..invite.clone() });
                }
            }
            News::Frames { frames: more, .. } => {
                // what was there before he came is not a matter of the way
                if let Some(last) = last_frame.replace(when).filter(|_| frames > 32) {
                    gaps.push((when - last).as_secs_f32() * 1000.0);
                }
                for frame in more {
                    frames += 1;
                    sum = write(&frame).iter().fold(sum, |s, b| (s ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
                    if frames % LOOPS == 0 {
                        println!("frames {frames} sum {sum:016x}");
                        client.say(Say::Ask(Ask::State { epoch, at: frames, sum }));
                    }
                    for done in &frame.done {
                        if let (true, Action::Order { units, .. }) = (done.slot == PLACE, &done.action) {
                            if let Some(then) = given.remove(&units[0]) {
                                delays.push((when - then).as_secs_f32() * 1000.0);
                            }
                        }
                    }
                }
            }
            News::Land(land) => println!("land {} bytes, sum {:016x}, after {} ms", land.len(), fold(&land), began.elapsed().as_millis()),
            News::Way(ms) => ways.push(ms as f32),
            News::Lost => lost += 1,
            News::No(no) => println!("no: {no:?}"),
            News::Ended(why) => {
                println!("ended after {} ms: {why}", began.elapsed().as_millis());
                break;
            }
            _ => {}
        }
    }
    row("there and back", ways);
    if make.is_some() || join.is_some() {
        row("between frames", gaps);
        row("an order until it is done", delays);
        println!("orders not come back: {}, connection lost: {lost}", given.len());
    }
    client.say(Say::Leave);
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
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
