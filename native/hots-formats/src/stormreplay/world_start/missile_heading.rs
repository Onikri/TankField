//! The orientation a `CMoverMissile` with a Guidance phase gives its unit (Base98785): unit vectors in Q12, a
//! quaternion `[x, y, z, w]` built from them, and the unit's facing (`+0x7c`) read back from the quaternion.

use hots_replay_core::engine_math::{atan2, normalize3, sqrt};

/// `0x2f2ffe8`.
const UP: [i32; 3] = [0, 0, 0x1000];
/// `0x2f2fff4`: how near to vertical a direction has no way of its own.
const VERTICAL: i32 = 4;

fn mul(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 12) as i32
}

/// `a.y*b.z - a.z*b.y`, … with every product cut to Q12 first.
fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [
        mul(a[1], b[2]).wrapping_sub(mul(a[2], b[1])),
        mul(a[2], b[0]).wrapping_sub(mul(a[0], b[2])),
        mul(a[0], b[1]).wrapping_sub(mul(a[1], b[0])),
    ]
}

/// `0x2e7160`: the quaternion of three axes.
fn from_axes(x: [i32; 3], y: [i32; 3], z: [i32; 3]) -> [i32; 4] {
    let half = |v: i32| v.wrapping_sub(v >> 31) >> 1;
    // The root of one plus the trace terms: half of it, and half of its inverse.
    let root = |v: i32| {
        let v = sqrt(v as u32) as i32;
        (half(v), half(0x100_0000 / v))
    };
    let scaled = |v: i32, by: i32| mul(v, by);
    let [xx, yy, zz] = [x[0], y[1], z[2]];
    let trace = yy.wrapping_add(0x1000).wrapping_add(xx.wrapping_add(zz));
    if trace > 0x1000 {
        let (w, by) = root(trace);
        return [
            scaled(y[2].wrapping_sub(z[1]), by),
            scaled(z[0].wrapping_sub(x[2]), by),
            scaled(x[1].wrapping_sub(y[0]), by),
            w,
        ];
    }
    if xx > yy && xx > zz {
        let (first, by) = root(xx.wrapping_sub(zz).wrapping_sub(yy).wrapping_add(0x1000));
        [
            first,
            scaled(x[1].wrapping_add(y[0]), by),
            scaled(x[2].wrapping_add(z[0]), by),
            scaled(y[2].wrapping_sub(z[1]), by),
        ]
    } else if yy <= zz {
        let (third, by) = root(zz.wrapping_sub(xx).wrapping_sub(yy).wrapping_add(0x1000));
        [
            scaled(x[2].wrapping_add(z[0]), by),
            scaled(y[2].wrapping_add(z[1]), by),
            third,
            scaled(x[1].wrapping_sub(y[0]), by),
        ]
    } else {
        let (second, by) = root(yy.wrapping_sub(xx).wrapping_sub(zz).wrapping_add(0x1000));
        [
            scaled(y[0].wrapping_add(x[1]), by),
            second,
            scaled(y[2].wrapping_add(z[1]), by),
            scaled(z[0].wrapping_sub(x[2]), by),
        ]
    }
}

/// `0x2e8150`: looking along `forward` with `up` above; along the vertical the engine's fixed side is used.
fn look(forward: [i32; 3], up: [i32; 3]) -> [i32; 4] {
    const NONE: [i32; 4] = [0, 0, 0, 0x1000];
    let mut ahead = forward;
    let mut above = up;
    if normalize3(&mut ahead) == 0 || normalize3(&mut above) == 0 {
        return NONE;
    }
    let side = cross(ahead, above);
    let up = if side.iter().fold(0i32, |sum, &v| sum.wrapping_add(mul(v, v))) != 0 {
        up
    } else if ahead[2].wrapping_add(0x1000).wrapping_abs() < VERTICAL {
        [0, 0x1000, 0]
    } else if ahead[2].wrapping_sub(0x1000).wrapping_abs() < VERTICAL {
        [0, -0x1000, 0]
    } else {
        UP
    };
    let mut back = ahead.map(i32::wrapping_neg);
    normalize3(&mut back);
    let mut right = cross(back, up);
    normalize3(&mut right);
    from_axes(right, back, cross(right, back))
}

/// The third axis of a quaternion (`0xc6fee0`).
fn above(q: [i32; 4]) -> [i32; 3] {
    let [x, y, z, w] = q;
    let double = |v: i32| v.wrapping_add(v);
    [
        double(mul(x, z).wrapping_add(mul(y, w))),
        double(mul(z, y).wrapping_sub(mul(x, w))),
        double(0x800i32.wrapping_sub(mul(x, x)).wrapping_sub(mul(y, y))),
    ]
}

/// `0x9962c0`, `0x998a60`: the facing of a unit with this orientation.
pub(super) fn facing(q: [i32; 4]) -> i32 {
    let [x, y, z, w] = q;
    let across = mul(w, z).wrapping_sub(mul(y, x));
    let along = 0x800i32.wrapping_sub(mul(z, z)).wrapping_sub(mul(x, x));
    atan2(across.wrapping_add(across) as u32, along.wrapping_add(along) as u32) as i32
}

/// `0xb3cda0`: a new missile looks from its place to the target (`0x2e7f80`).
pub(super) fn start(position: [i32; 3], target: [i32; 3]) -> [i32; 4] {
    look(std::array::from_fn(|i| target[i].wrapping_sub(position[i])), UP)
}

/// `+0x380` and `+0x38c` of the phase: where the missile looks and what is above it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Heading {
    ahead: [i32; 3],
    above: [i32; 3],
}

impl Heading {
    /// `0xc6fd00` for the first phase: from the orientation of the start ([`start`]) to the target.
    pub(super) fn new(start: [i32; 4], position: [i32; 3], target: [i32; 3]) -> Self {
        let mut ahead: [i32; 3] = std::array::from_fn(|i| target[i].wrapping_sub(position[i]));
        normalize3(&mut ahead);
        Self { ahead, above: above(look(ahead, above(start))) }
    }

    /// `0xc6cf10` of a mover free to turn (`0xc695b0` refuses at `0xc6b540`): straight to the target, `above` kept
    /// square to it.
    pub(super) fn turn(&mut self, position: [i32; 3], target: [i32; 3]) {
        self.ahead = std::array::from_fn(|i| target[i].wrapping_sub(position[i]));
        normalize3(&mut self.ahead);
        let along = (0..3).fold(0i32, |sum, i| sum.wrapping_add(mul(self.above[i], self.ahead[i])));
        self.above = std::array::from_fn(|i| self.above[i].wrapping_sub(mul(along, self.ahead[i])));
        normalize3(&mut self.above);
    }

    /// `0xc71360` -> `0x9962c0`.
    pub(super) fn facing(&self) -> i32 {
        facing(look(self.ahead, self.above))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_flight_faces_its_target() {
        // The engine's own functions called on this input (engine_lab.py, Base98785): 0x2e7f80, 0xc6fd00 and 0x2e8150 give
        // the quaternion (0, 0, -2009, 3569), 0x9962c0 writes this +0x7c.
        let target = [-27261, -16549, 0];
        let mut heading = Heading::new(start([0; 3], target), [0; 3], target);
        assert_eq!(heading.facing() as u32, 0xffff_eb1e);
        heading.turn([0; 3], [-27261, -16549, 0]);
        assert_eq!(heading.facing() as u32, 0xffff_eb1e);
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
