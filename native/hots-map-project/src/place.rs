//! Places, angles, the grid and the ways a map can be the same on both sides.
use serde::{Deserialize, Serialize};

/// 1/4096 of a cell or of a degree. In the files it is written as the number it means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fixed(pub i32);
pub const ONE: i32 = 4096;
/// The whole turn.
pub const FULL: i32 = 360 * ONE;

impl Fixed {
    pub fn of(x: f64) -> Self {
        Self((x * f64::from(ONE)).round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32)
    }
    pub fn real(self) -> f64 {
        f64::from(self.0) / f64::from(ONE)
    }
    pub(crate) fn is_nothing(&self) -> bool {
        self.0 == 0
    }
}
impl Serialize for Fixed {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(self.real())
    }
}
impl<'de> Deserialize<'de> for Fixed {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        f64::deserialize(d).map(Self::of)
    }
}

/// Degrees from the x axis against the clock, 0 to 360, as a unit's facing in the engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Angle(Fixed);
impl Angle {
    pub fn of(degrees: f64) -> Self {
        Self::whole(Fixed::of(degrees).0)
    }
    pub(crate) fn whole(x: i32) -> Self {
        Self(Fixed(x.rem_euclid(FULL)))
    }
    pub fn raw(self) -> i32 {
        self.0 .0
    }
    pub fn degrees(self) -> f64 {
        self.0.real()
    }
    pub fn turned(self, by: Self) -> Self {
        Self::whole(self.raw() + by.raw())
    }
    pub fn back(self) -> Self {
        Self::whole(-self.raw())
    }
    /// How far it is to the other one, the shorter way.
    pub fn to(self, other: Self) -> i32 {
        let d = (self.raw() - other.raw()).rem_euclid(FULL);
        d.min(FULL - d)
    }
}
impl<'de> Deserialize<'de> for Angle {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Fixed::deserialize(d).map(|x| Self::whole(x.0))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "[Fixed; 2]", into = "[Fixed; 2]")]
pub struct At {
    pub x: Fixed,
    pub y: Fixed,
}
impl From<[Fixed; 2]> for At {
    fn from([x, y]: [Fixed; 2]) -> Self {
        Self { x, y }
    }
}
impl From<At> for [Fixed; 2] {
    fn from(at: At) -> Self {
        [at.x, at.y]
    }
}
impl At {
    pub fn of(x: f64, y: f64) -> Self {
        Self { x: Fixed::of(x), y: Fixed::of(y) }
    }
    pub(crate) fn raw(x: i32, y: i32) -> Self {
        Self { x: Fixed(x), y: Fixed(y) }
    }
    pub fn real(self) -> [f64; 2] {
        [self.x.real(), self.y.real()]
    }
    pub fn plus(self, by: Self) -> Self {
        Self::raw(self.x.0.saturating_add(by.x.0), self.y.0.saturating_add(by.y.0))
    }
    pub fn minus(self, by: Self) -> Self {
        Self::raw(self.x.0.saturating_sub(by.x.0), self.y.0.saturating_sub(by.y.0))
    }
    /// Quarters of a turn come out to the last digit.
    pub fn around(self, middle: Self, by: Angle) -> Self {
        let Self { x: Fixed(x), y: Fixed(y) } = self.minus(middle);
        let quarter = FULL / 4;
        let (x, y) = if by.raw() % quarter == 0 {
            [(x, y), (-y, x), (-x, -y), (y, -x)][(by.raw() / quarter) as usize]
        } else {
            let (sin, cos) = by.degrees().to_radians().sin_cos();
            let (x, y) = (f64::from(x), f64::from(y));
            ((x * cos - y * sin).round() as i32, (x * sin + y * cos).round() as i32)
        };
        middle.plus(Self::raw(x, y))
    }
}

/// How the second side comes from the first one, about the middle of the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symmetry {
    #[default]
    None,
    /// Half a turn.
    Turn,
    /// Left and right change places.
    LeftRight,
    /// Above and below change places.
    UpDown,
    /// About the line from below left to above right.
    Rising,
    /// About the line from above left to below right.
    Falling,
}
impl Symmetry {
    pub const ALL: [Self; 6] = [Self::None, Self::Turn, Self::LeftRight, Self::UpDown, Self::Rising, Self::Falling];
    pub fn place(self, at: At, middle: At) -> At {
        let At { x: Fixed(x), y: Fixed(y) } = at.minus(middle);
        let (x, y) = match self {
            Self::None => (x, y),
            Self::Turn => (-x, -y),
            Self::LeftRight => (-x, y),
            Self::UpDown => (x, -y),
            Self::Rising => (y, x),
            Self::Falling => (-y, -x),
        };
        middle.plus(At::raw(x, y))
    }
    /// A mirror turns the angle a to this one less a; None: it is no mirror.
    pub(crate) fn mirrors_about(self) -> Option<Angle> {
        Some(Angle::of(match self {
            Self::None | Self::Turn => return None,
            Self::LeftRight => 180.0,
            Self::UpDown => 0.0,
            Self::Rising => 90.0,
            Self::Falling => 270.0,
        }))
    }
    pub fn angle(self, a: Angle) -> Angle {
        match (self, self.mirrors_about()) {
            (Self::Turn, _) => a.turned(Angle::of(180.0)),
            (_, Some(about)) => about.turned(a.back()),
            _ => a,
        }
    }
}

/// Where the pointer catches. The key that lets it go passes `on` false.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grid {
    pub on: bool,
    /// Cells.
    pub step: Fixed,
    /// The middle of the fields and not their corners.
    pub middles: bool,
    /// Degrees.
    pub turn: Fixed,
    /// A decoration put over another stands on it.
    pub stacks: bool,
    /// Everyone goes through the decorations.
    pub ghosts: bool,
}
impl Default for Grid {
    fn default() -> Self {
        Self { on: true, step: Fixed(ONE), middles: false, turn: Fixed(15 * ONE), stacks: true, ghosts: false }
    }
}
fn nearest(x: i32, step: i32, off: i32) -> i32 {
    (x - off + step / 2).div_euclid(step) * step + off
}
impl Grid {
    pub const STEPS: [f64; 5] = [0.5, 1.0, 2.0, 5.0, 10.0];
    pub const TURNS: [f64; 3] = [15.0, 45.0, 90.0];
    pub fn place(&self, at: At) -> At {
        let step = self.step.0;
        if !self.on || step <= 0 {
            return at;
        }
        let off = if self.middles { step / 2 } else { 0 };
        At::raw(nearest(at.x.0, step, off), nearest(at.y.0, step, off))
    }
    pub fn angle(&self, a: Angle) -> Angle {
        if self.on && self.turn.0 > 0 { Angle::whole(nearest(a.raw(), self.turn.0, 0)) } else { a }
    }
    /// In line with one of the others, across or along, when it is no further off than `reach`. The second value: which of them led x, which y.
    pub fn in_line(&self, at: At, others: impl IntoIterator<Item = At>, reach: Fixed) -> (At, [Option<At>; 2]) {
        let mut best: [Option<(i32, At)>; 2] = [None; 2];
        if self.on {
            for other in others {
                for (k, d) in [(other.x.0 - at.x.0).abs(), (other.y.0 - at.y.0).abs()].into_iter().enumerate() {
                    if d <= reach.0 && best[k].is_none_or(|b| d < b.0) {
                        best[k] = Some((d, other));
                    }
                }
            }
        }
        let by = best.map(|b| b.map(|b| b.1));
        (At { x: by[0].map_or(at.x, |o| o.x), y: by[1].map_or(at.y, |o| o.y) }, by)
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
