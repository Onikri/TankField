//! The size of the interface in a narrow picture. The engine lays it out on a screen of 1200 units from top to bottom and at least 1600
//! from side to side (0x1425110: a picture narrower than 4:3 gets all of it smaller), but the portraits at the top of a replay take
//! more: about 1893. So there the interface becomes smaller earlier, by the same two numbers the engine scales it with, both by the same
//! share: nothing is stretched. How much room is needed the frames themselves say.
use super::super::Port;
use crate::rt::*;

/// Both take (width, height, share of the width, share of the height), called by 0x1425110 only: units -> the screen of 1600 by 1200.
const TAKES: [u32; 2] = [0x1466e70, 0x13fca10];
/// The size each has last worked with; the same again does nothing.
const KNOWN: [u64; 2] = [0x3a972f0, 0x3a952a4];
const PORTRAITS: &str = "GameUI/UIContainer/FullscreenUpperContainer/ObserverHeroOverviewPanel/";
static mut MADE: [Option<&'static Port>; 2] = [None; 2];
/// The units the portraits need from side to side; 0: there are none.
static mut NEEDS: f32 = 0.0;
/// The lower edge of what belongs to the portraits, in the screen of 1200; 0: there are none.
pub static mut LOWER: f32 = 0.0;
/// The share of the width as it is now.
static mut ACROSS: f32 = 0.0;

pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = TAKES.iter().position(|r| *r == p.rva)?;
    MADE[k] = Some(p);
    let run: unsafe fn(&[u64]) -> u64 = if k == 0 { first } else { second };
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn first(args: &[u64]) -> u64 { smaller(0, args) }
unsafe fn second(args: &[u64]) -> u64 { smaller(1, args) }
unsafe fn smaller(k: usize, args: &[u64]) -> u64 {
    let of = |x: u128| f32::from_bits(x as u32);
    let (across, down) = (of(XMM[2]), of(XMM[3]));
    let share = if NEEDS > 0.0 && across > 0.0 { (1600.0 / across / NEEDS).min(1.0) } else { 1.0 };
    if across * share != ACROSS || k == 1 { w32(img(KNOWN[k]), 0) }
    if k == 1 { ACROSS = across * share }
    if share < 1.0 { (XMM[2], XMM[3]) = ((across * share).to_bits() as u128, (down * share).to_bits() as u128) }
    (MADE[k].unwrap().run)(args)
}

/// After a picture: the width the portraits take, looked up now and then, and the interface laid out anew when it is another one. They
/// come one after another while the match begins, so what counts has to be found twice in a row.
pub unsafe fn look() {
    static mut PICTURES: u32 = 0;
    static mut BEFORE: f32 = 0.0;
    PICTURES += 1;
    let root = super::root();
    if PICTURES % 16 != 0 || root == 0 || ACROSS <= 0.0 { return }
    let (mut half, mut lower) = (0f32, 0f32); // half: from the middle to the farther edge, in the screen of 1600
    // Hidden (somebody leads a hero, or the client has put the strip away) they are not laid out again: their old place would count as more and
    // more units with every smaller interface, without end.
    let there = super::frames(PORTRAITS.trim_end_matches('/')).into_iter().any(|f| super::seen(f));
    if there { for team in 1..=2 { for hero in 1..=5 { for f in super::frames(&format!("{PORTRAITS}Team{team}HeroOverview/HeroOverview{hero}/IconFrame")) {
        let [top, left, bottom, right]: [f32; 4] = rd(f + 0xa8);
        if right > left && bottom > top { half = half.max((left - 800.0).abs()).max((right - 800.0).abs()) }
    } } } }
    for f in super::frames(&format!("{PORTRAITS}Team2HeroOverview/HeroOverview5/TalentsBgImage")) { lower = lower.max(rd::<f32>(f + 0xb0)) }
    LOWER = if half > 0.0 { lower } else { 0.0 };
    let needs = 2.0 * half / ACROSS;
    let same = |a: f32, b: f32| (a - b).abs() <= 0.01 * b;
    if same(needs, std::mem::replace(&mut BEFORE, needs)) && !same(needs, NEEDS) {
        NEEDS = needs;
        println!("the portraits at the top need {needs:.0} units from side to side");
        w32(root + 0x428, 0); // the size it was laid out for: 0x1425110 does it again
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
