//! Decorations strewn by a brush: where they fall, how they are turned and how large they are is left to chance, but never too near to one another.
use crate::{
    place::{Angle, At, Fixed},
    project::{Decor, Thing},
};
use serde::{Deserialize, Serialize};

/// One of those that are strewn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seed {
    pub name: String,
    pub variation: u16,
    /// Cells it takes from its middle to its side.
    pub radius: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strew {
    /// Of the brush, in cells.
    pub radius: f64,
    /// Cells from the middle of one to the next, at the least.
    pub every: f64,
    /// The smallest and the largest, 1: as the game has it.
    pub sizes: [f64; 2],
    /// Turned any way, else all as they stand in the data.
    pub is_turned: bool,
}
/// Numbers from 0 to 1 that come in the same order from the same beginning.
#[derive(Clone, Debug)]
pub struct Chance(pub u64);
impl Chance {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ x >> 31) >> 11) as f64 / (1u64 << 53) as f64
    }
}
/// The brush once at a place. `is_free`: whether one so wide may stand there; `there`: the middles of those that stand already.
pub fn strew(chance: &mut Chance, seeds: &[Seed], strew: Strew, at: At, there: &[At], is_free: &dyn Fn(At, f64) -> bool) -> Vec<Thing> {
    if seeds.is_empty() {
        return Vec::new();
    }
    let every = strew.every.max(0.25);
    let [x, y] = at.real();
    let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut taken: Vec<[f64; 2]> = there.iter().map(|at| at.real()).filter(|other| far(*other, [x, y]) < strew.radius + every).collect();
    // as many tries as there would be places, four times over: more fill hardly another gap
    let tries = ((strew.radius / every).powi(2) * 4.0).ceil().clamp(1.0, 2000.0) as usize;
    let mut new = Vec::new();
    for _ in 0..tries {
        let (r, turn) = (strew.radius * chance.next().sqrt(), chance.next() * std::f64::consts::TAU);
        let place = [x + r * turn.cos(), y + r * turn.sin()];
        let seed = &seeds[((chance.next() * seeds.len() as f64) as usize).min(seeds.len() - 1)];
        let scale = strew.sizes[0] + (strew.sizes[1] - strew.sizes[0]) * chance.next();
        let facing = if strew.is_turned { chance.next() * 360.0 } else { 0.0 };
        let there = At::of(place[0], place[1]);
        if taken.iter().any(|other| far(*other, place) < every) || !is_free(there, seed.radius * scale) {
            continue;
        }
        taken.push(place);
        new.push(Thing::decor(Decor { name: seed.name.clone(), variation: seed.variation, scale: Fixed::of(scale.max(0.05)), height: Fixed(0), solid: None }, there, Angle::of(facing)));
    }
    new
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
