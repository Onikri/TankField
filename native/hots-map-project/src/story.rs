//! The film before a map is played: what the camera looks at, one picture after another, and what is told meanwhile.
use crate::place::{Angle, At, Fixed};
use serde::{Deserialize, Serialize};

pub const MOST_SHOTS: usize = 30;

/// One place of the camera.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shot {
    /// What it looks at, from where it is turned, how steep it looks down, how far off it is, and its lens.
    pub at: At,
    pub turn: Angle,
    pub steep: Angle,
    pub distance: Fixed,
    pub lens: Angle,
    /// Under the picture; empty: nothing.
    pub text: String,
    /// Seconds the camera flies here from the one before, 0: it is a cut. The first one never flies.
    pub flies: Fixed,
    /// ... and seconds it stays.
    pub stays: Fixed,
}
impl Default for Shot {
    fn default() -> Self {
        Self { at: At::default(), turn: Angle::default(), steep: Angle::of(56.0), distance: Fixed::of(34.0), lens: Angle::of(30.0), text: String::new(), flies: Fixed::of(2.0), stays: Fixed::of(3.0) }
    }
}
/// The view between two of them. The angles are in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: [f64; 2],
    pub turn: f64,
    pub steep: f64,
    pub distance: f64,
    pub lens: f64,
}
impl Shot {
    fn seen(&self) -> Seen {
        Seen { at: self.at.real(), turn: self.turn.degrees(), steep: self.steep.degrees(), distance: self.distance.real(), lens: self.lens.degrees() }
    }
}
/// What is seen so many seconds after the beginning, and by which shot; none: the film is over.
pub fn seen_at(shots: &[Shot], seconds: f64) -> Option<(usize, Seen)> {
    let mut left = seconds.max(0.0);
    for (k, shot) in shots.iter().enumerate() {
        let flies = if k == 0 { 0.0 } else { shot.flies.real().max(0.0) };
        if left < flies {
            let (from, to) = (shots[k - 1].seen(), shot.seen());
            // it starts and comes to rest softly
            let t = left / flies;
            let t = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
            let mix = |a: f64, b: f64| a + (b - a) * t;
            let short = (to.turn - from.turn + 540.0).rem_euclid(360.0) - 180.0;
            return Some((k, Seen {
                at: [mix(from.at[0], to.at[0]), mix(from.at[1], to.at[1])],
                turn: from.turn + short * t,
                steep: mix(from.steep, to.steep),
                distance: mix(from.distance, to.distance),
                lens: mix(from.lens, to.lens),
            }));
        }
        left -= flies;
        let stays = shot.stays.real().max(0.0);
        if left < stays {
            return Some((k, shot.seen()));
        }
        left -= stays;
    }
    None
}
pub fn length(shots: &[Shot]) -> f64 {
    shots.iter().enumerate().map(|(k, shot)| shot.stays.real().max(0.0) + if k == 0 { 0.0 } else { shot.flies.real().max(0.0) }).sum()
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
