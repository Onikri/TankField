//! Connections in the XY plane of a decoration's model. The editor's facing
//! points along model -Y, so a placement turns model coordinates by 90° more.
use crate::{Angle, At, Id};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    pub at: At,
    pub outward: Angle,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ends(pub [End; 2]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: At,
    pub facing: Angle,
    pub scale: f64,
    pub mirrored: bool,
}

impl Pose {
    pub fn new(at: At, facing: Angle, scale: f64) -> Self {
        Self {
            at,
            facing,
            scale,
            mirrored: false,
        }
    }
    fn direction(self, end: End) -> Angle {
        let local = if self.mirrored {
            Angle::of(180.).turned(end.outward.back())
        } else {
            end.outward
        };
        self.facing.turned(Angle::of(90.)).turned(local)
    }
    pub fn world(self, end: End) -> End {
        let [x, y] = end.at.real();
        let x = if self.mirrored { -x } else { x };
        let local = At::of(x * self.scale, y * self.scale);
        let at = self
            .at
            .plus(local.around(At::default(), self.facing.turned(Angle::of(90.))));
        End {
            at,
            outward: self.direction(end),
        }
    }
    fn join(mut self, end: End, target: End) -> Self {
        let turn = target
            .outward
            .turned(Angle::of(180.))
            .turned(self.direction(end).back());
        self.facing = self.facing.turned(turn);
        self.at = self.at.plus(target.at.minus(self.world(end).at));
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Piece<'a> {
    pub set: &'a str,
    pub ends: Option<Ends>,
    /// Center spacing measured from repeated placements in the same set.
    pub step: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Standing<'a> {
    pub id: Id,
    pub piece: Piece<'a>,
    pub pose: Pose,
}

#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub pose: Pose,
    pub with: Id,
    pub ends: Option<[usize; 2]>,
}

fn distance(a: At, b: At) -> f64 {
    let [x, y] = a.minus(b).real();
    x.hypot(y)
}

/// Nearest free pair, measured before turning the piece in hand. A shared
/// seam is already occupied. Ties prefer the smaller rotation.
pub fn catch(hand: Piece<'_>, pose: Pose, standing: &[Standing<'_>], reach: f64) -> Option<Joint> {
    if hand.set.is_empty()
        || !reach.is_finite()
        || reach < 0.
        || !pose.scale.is_finite()
        || pose.scale <= 0.
    {
        return None;
    }
    let mut best = None;
    let mut offer = |joint: Joint, gap: f64| {
        let score = (gap, pose.facing.to(joint.pose.facing));
        if gap <= reach && best.as_ref().is_none_or(|(old, _)| score < *old) {
            best = Some((score, joint));
        }
    };
    for other in standing
        .iter()
        .filter(|s| s.piece.set == hand.set && s.pose.scale > 0.)
    {
        if let (Some(a), Some(b)) = (hand.ends, other.piece.ends) {
            for (j, end) in b.0.into_iter().enumerate() {
                let target = other.pose.world(end);
                if standing.iter().any(|s| {
                    s.id != other.id
                        && s.piece.set == hand.set
                        && s.piece.ends.is_some_and(|ends| {
                            ends.0
                                .iter()
                                .any(|&e| distance(s.pose.world(e).at, target.at) < 0.02)
                        })
                }) {
                    continue;
                }
                for (i, own) in a.0.into_iter().enumerate() {
                    let joined = pose.join(own, target);
                    // the end is held to the seam, or the whole piece to where it would lie: one still to be turned has its ends elsewhere
                    let gap = distance(pose.world(own).at, target.at).min(distance(pose.at, joined.at));
                    offer(
                        Joint {
                            pose: joined,
                            with: other.id,
                            ends: Some([i, j]),
                        },
                        gap,
                    );
                }
            }
        } else if let Some(step) = hand
            .step
            .or(other.piece.step)
            .filter(|s| s.is_finite() && *s > 0.)
        {
            let spacing = step * (pose.scale + other.pose.scale) * 0.5;
            for side in [-1., 1.] {
                let delta = At::of(side * spacing, 0.).around(At::default(), other.pose.facing);
                let at = other.pose.at.plus(delta);
                if standing
                    .iter()
                    .any(|s| s.piece.set == hand.set && distance(s.pose.at, at) < 0.02)
                {
                    continue;
                }
                offer(
                    Joint {
                        pose: Pose {
                            at,
                            facing: other.pose.facing,
                            ..pose
                        },
                        with: other.id,
                        ends: None,
                    },
                    distance(at, pose.at),
                );
            }
        }
    }
    best.map(|(_, joint)| joint)
}

/// Fit whole pieces between two points, with the first seam at `from`.
/// The number is rounded to the nearest whole piece, preserving the scale.
pub fn line(piece: Piece<'_>, from: At, to: At, scale: f64, mirrored: bool) -> Vec<Pose> {
    let length = distance(from, to);
    if length == 0. || scale <= 0. || !scale.is_finite() {
        return Vec::new();
    }
    let [x, y] = to.minus(from).real();
    let angle = Angle::of(y.atan2(x).to_degrees());
    let mut pose = Pose {
        at: from,
        facing: angle,
        scale,
        mirrored,
    };
    let (ends, step) = if let Some(ends) = piece.ends {
        if ends.0[0]
            .outward
            .turned(Angle::of(180.))
            .to(ends.0[1].outward)
            > crate::ONE
        {
            return Vec::new();
        }
        (Some(ends), distance(ends.0[0].at, ends.0[1].at) * scale)
    } else {
        (None, piece.step.unwrap_or_default() * scale)
    };
    if step <= 0. || !step.is_finite() {
        return Vec::new();
    }
    let count = (length / step).round().clamp(1., 65536.) as usize;
    let mut chain = Vec::with_capacity(count);
    let mut seam = End {
        at: from,
        outward: angle,
    };
    for _ in 0..count {
        if let Some(ends) = ends {
            pose = pose.join(ends.0[0], seam);
            seam = pose.world(ends.0[1]);
        } else {
            pose.at = from.plus(At::of(chain.len() as f64 * step, 0.).around(At::default(), angle));
        }
        chain.push(pose);
    }
    chain
}

impl Ends {
    /// Find a pair of exposed cross sections. On a curve their normals need
    /// not be opposite. A cut has several vertices on the same support line,
    /// while the farthest point of a bolt or a loose stone usually stands alone.
    pub fn from_vertices(vertices: &[[f32; 3]]) -> Option<Self> {
        let points: Vec<_> = vertices
            .iter()
            .filter(|v| v.iter().all(|n| n.is_finite()))
            .map(|v| [f64::from(v[0]), f64::from(v[1])])
            .collect();
        if points.len() < 4 {
            return None;
        }
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in &points {
            for i in 0..2 {
                min[i] = min[i].min(point[i]);
                max[i] = max[i].max(point[i]);
            }
        }
        let size = (max[0] - min[0]).max(max[1] - min[1]);
        if size < 0.01 {
            return None;
        }
        let axis = usize::from(max[1] - min[1] > max[0] - min[0]);
        let width = max[1 - axis] - min[1 - axis];
        if width < size * 0.32 {
            let end = |at, angle| {
                let mut p = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
                p[axis] = at;
                End {
                    at: At::of(p[0], p[1]),
                    outward: Angle::of(angle + axis as f64 * 90.),
                }
            };
            return Some(Self([end(min[axis], 180.), end(max[axis], 0.)]));
        }
        let mut cuts = Vec::new();
        // Two separate sections can lie on the same line at the mouth of a U.
        for axis in 0..2 {
            for sign in [-1., 1.] {
                let edge = if sign < 0. { min[axis] } else { max[axis] };
                let mut samples: Vec<_> = points
                    .iter()
                    .filter(|p| (p[axis] - edge).abs() < size * 0.002)
                    .map(|p| p[1 - axis])
                    .collect();
                samples.sort_by(f64::total_cmp);
                let Some((&first, &last)) = samples.first().zip(samples.last()) else {
                    continue;
                };
                let Some((i, gap)) = samples
                    .windows(2)
                    .enumerate()
                    .map(|(i, w)| (i, w[1] - w[0]))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                else {
                    continue;
                };
                let left = samples[i] - first;
                let right = last - samples[i + 1];
                if gap > size * 0.3 && left > size * 0.1 && (left - right).abs() < size * 0.02 {
                    let end = |center| {
                        let mut p = [edge; 2];
                        p[1 - axis] = center;
                        End {
                            at: At::of(p[0], p[1]),
                            outward: Angle::of(
                                axis as f64 * 90. + if sign < 0. { 180. } else { 0. },
                            ),
                        }
                    };
                    return Some(Self([
                        end((first + samples[i]) * 0.5),
                        end((last + samples[i + 1]) * 0.5),
                    ]));
                }
            }
        }
        // Search the support lines, then fit a line through the measured
        // endpoints. The angular sweep is only a way to find the samples.
        for degree in (0..360).step_by(2) {
            let (sin, cos) = f64::from(degree).to_radians().sin_cos();
            let normal = |[x, y]: [f64; 2]| x * cos + y * sin;
            let along = |[x, y]: [f64; 2]| y * cos - x * sin;
            let edge = points
                .iter()
                .copied()
                .map(normal)
                .fold(f64::NEG_INFINITY, f64::max);
            let mut first = None;
            let mut last = None;
            let mut count = 0;
            for &p in &points {
                if edge - normal(p) > size * 0.008 {
                    continue;
                }
                if first.is_none_or(|a| along(a) > along(p)) {
                    first = Some(p);
                }
                if last.is_none_or(|b| along(b) < along(p)) {
                    last = Some(p);
                }
                count += 1;
            }
            let (Some(a), Some(b)) = (first, last) else {
                continue;
            };
            let span = along(b) - along(a);
            if span < size * 0.008 || span > size * 0.62 {
                continue;
            }
            let angle = Angle::of((a[0] - b[0]).atan2(b[1] - a[1]).to_degrees());
            let rounded = Angle::of((angle.degrees() / 15.).round() * 15.);
            let angle = if angle.to(rounded) < crate::ONE {
                rounded
            } else {
                angle
            };
            if angle.to(Angle::of(degree as f64)) > 4 * crate::ONE {
                continue;
            }
            let at = At::of((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5);
            let score = span * (count as f64).sqrt();
            cuts.push((score, End { at, outward: angle }));
        }
        cuts.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut best = None;
        for &(sa, a) in &cuts {
            for &(sb, b) in &cuts {
                let separation = distance(a.at, b.at);
                if separation < size * 0.4 || a.outward.to(b.outward) < 40 * crate::ONE {
                    continue;
                }
                let [x, y] = b.at.minus(a.at).real();
                let chord = Angle::of(y.atan2(x).to_degrees());
                if chord.to(b.outward) > 85 * crate::ONE
                    || chord.turned(Angle::of(180.)).to(a.outward) > 85 * crate::ONE
                {
                    continue;
                }
                let bend = chord
                    .to(b.outward)
                    .max(chord.turned(Angle::of(180.)).to(a.outward))
                    as f64
                    / crate::ONE as f64;
                let score = sa.min(sb) * separation / (1. + bend / 45.);
                if best.is_none_or(|(value, _)| score > value) {
                    best = Some((score, Self([a, b])));
                }
            }
        }
        if let Some((_, mut ends)) = best {
            let [a, b] = ends.0;
            let [x, y] = b.at.minus(a.at).real();
            let chord = Angle::of(y.atan2(x).to_degrees());
            if a.outward.turned(Angle::of(180.)).to(b.outward) < 6 * crate::ONE
                && chord.to(b.outward) < 6 * crate::ONE
            {
                let straight = if a.outward.turned(Angle::of(180.)) == b.outward {
                    b.outward
                } else {
                    chord
                };
                ends.0[0].outward = straight.turned(Angle::of(180.));
                ends.0[1].outward = straight;
            }
            return Some(ends);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn piece(ends: Ends) -> Piece<'static> {
        Piece {
            set: "rail",
            ends: Some(ends),
            step: None,
        }
    }

    #[test]
    fn straight_chain() {
        for (length, width) in [(4., 0.767), (2.4166, 0.04)] {
            let vertices = [
                [0., -width, 0.],
                [0., width, 0.],
                [length, width, 0.],
                [length, -width, 0.],
            ];
            let ends = Ends::from_vertices(&vertices).unwrap();
            let chain = line(piece(ends), At::default(), At::of(40., 12.), 1.25, true);
            assert!(chain.len() > 2);
            for pair in chain.windows(2) {
                let a = pair[0].world(ends.0[1]);
                let b = pair[1].world(ends.0[0]);
                assert!(distance(a.at, b.at) < 0.02);
                assert_eq!(a.outward.turned(Angle::of(180.)), b.outward);
            }
        }
    }

    #[test]
    fn closes_a_circle() {
        let ends = Ends([
            End {
                at: At::default(),
                outward: Angle::of(180.),
            },
            End {
                at: At::of(2., 2.),
                outward: Angle::of(90.),
            },
        ]);
        let mut pose = Pose::new(At::default(), Angle::default(), 1.);
        for _ in 0..4 {
            let seam = pose.world(ends.0[1]);
            pose = pose.join(ends.0[0], seam);
        }
        assert_eq!(pose.facing, Angle::default());
        assert!(distance(pose.at, At::default()) < 0.02);
    }

    #[test]
    fn nearest_free_end_and_step() {
        let ends = Ends([
            End {
                at: At::default(),
                outward: Angle::of(180.),
            },
            End {
                at: At::of(4., 0.),
                outward: Angle::default(),
            },
        ]);
        let p = piece(ends);
        let standing = [Standing {
            id: Id(4),
            piece: p,
            pose: Pose::new(At::default(), Angle::of(270.), 1.),
        }];
        let hand = Pose::new(At::of(4.1, 0.1), Angle::of(272.), 2.);
        let joint = catch(p, hand, &standing, 0.3).unwrap();
        assert_eq!(joint.with, Id(4));
        assert_eq!(joint.pose.at, At::of(4., 0.));
        assert_eq!(joint.pose.facing, Angle::of(270.));
        assert!(catch(p, hand, &standing, 0.01).is_none());
        assert!(catch(Piece { set: "wall", ..p }, hand, &standing, 1.).is_none());
        let post = Piece {
            set: "rail",
            ends: None,
            step: Some(2.),
        };
        let mut hand = hand;
        hand.at = At::of(0., -3.);
        assert_eq!(catch(post, hand, &standing, 0.1).unwrap().pose.at, hand.at);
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
