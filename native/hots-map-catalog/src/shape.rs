//! What a decoration is like as a body: over each little square of it the lowest and the highest of its mesh. What is put upon it stands on
//! the highest, and no one walks where it stands on the ground as high as a knee.
use serde::{Deserialize, Serialize};

const MOST: usize = 40;
const LEVELS: f32 = 92.0;
/// A square is in the way: something in it is under the shoulder (the first) and rises over the knee (the second), in cells.
const SHOULDER: f32 = 1.2;
const KNEE: f32 = 0.55;
/// What is no higher lies on the ground.
const FLAT: f32 = 0.15;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// The side of a square, and the corner of the first, in the model's own axes with the scale of its actor.
    pub step: f32,
    pub from: [f32; 2],
    pub wide: usize,
    pub floor: f32,
    pub tall: f32,
    /// One sign for a square, rows from below: `!` is the floor, `}` the top, a space where there is nothing.
    pub low: String,
    pub top: String,
}
impl Shape {
    pub fn of(points: &[[f32; 3]], faces: &[u32]) -> Option<Self> {
        let used = || faces.iter().filter_map(|k| points.get(*k as usize)).filter(|point| point.iter().all(|x| x.is_finite()));
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for point in used() {
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(point[k]), hi[k].max(point[k]));
            }
        }
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        let side = size[0].max(size[1]);
        if !(0.02..200.0).contains(&side) {
            return None;
        }
        let step = (side / MOST as f32).max(0.05);
        let [wide, high] = size.map(|x| (x / step).ceil().max(1.0) as usize);
        let mut all = vec![[f32::MAX, f32::MIN]; wide * high];
        let mut mark = |point: [f32; 3]| {
            let [i, j] = [0, 1].map(|k| (((point[k] - lo[k]) / step) as usize).min([wide, high][k] - 1));
            let one = &mut all[j * wide + i];
            *one = [one[0].min(point[2]), one[1].max(point[2])];
        };
        for face in faces.chunks_exact(3) {
            let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|k| points.get(face[k] as usize)) else { continue };
            if [a, b, c].iter().any(|point| point.iter().any(|x| !x.is_finite())) {
                continue;
            }
            let long = |p: &[f32; 3], q: &[f32; 3]| (p[0] - q[0]).abs().max((p[1] - q[1]).abs()) / step;
            let parts = (long(a, b).max(long(b, c)).max(long(a, c)) * 1.5).ceil().clamp(1.0, 96.0) as usize;
            for i in 0..=parts {
                for j in 0..=parts - i {
                    let (u, v) = (i as f32 / parts as f32, j as f32 / parts as f32);
                    mark(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v));
                }
            }
        }
        let tall = (hi[2] - lo[2]).max(0.001);
        let sign = |z: f32| char::from(b'!' + ((z - lo[2]) / tall * LEVELS).round().clamp(0.0, LEVELS) as u8);
        let text = |k: usize| all.iter().map(|one| if one[0] > one[1] { ' ' } else { sign(one[k]) }).collect();
        Some(Self { step, from: [lo[0], lo[1]], wide, floor: lo[2], tall, low: text(0), top: text(1) })
    }
    fn level(&self, text: &str, k: usize) -> Option<f32> {
        text.as_bytes().get(k).filter(|sign| **sign > b' ').map(|sign| self.floor + f32::from(sign - b'!') / LEVELS * self.tall)
    }
    /// The lowest and the highest of it over its square of such a number.
    pub fn span(&self, k: usize) -> Option<[f32; 2]> {
        Some([self.level(&self.low, k)?, self.level(&self.top, k)?])
    }
    fn square(&self, at: [f32; 2]) -> Option<usize> {
        let [i, j] = [0, 1].map(|k| (at[k] - self.from[k]) / self.step);
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.wide).then_some(j as usize * self.wide + i as usize).filter(|k| *k < self.top.len())
    }
    pub fn size(&self) -> [f32; 2] {
        [self.wide, self.top.len() / self.wide.max(1)].map(|many| many as f32 * self.step)
    }
    /// Left, bottom, right, top of it, so many times larger.
    pub fn sides(&self, scale: f64) -> [f64; 4] {
        self.over(FLAT).map(|x| f64::from(x) * scale)
    }
    /// The box around what rises over a height: many models lie on a wide flat piece of their ground.
    fn over(&self, height: f32) -> [f32; 4] {
        let (mut lo, mut hi) = ([usize::MAX; 2], [0; 2]);
        for k in (0..self.top.len()).filter(|k| self.level(&self.top, *k).is_some_and(|top| top > height)) {
            let at = [k % self.wide, k / self.wide];
            (0..2).for_each(|i| (lo[i], hi[i]) = (lo[i].min(at[i]), hi[i].max(at[i] + 1)));
        }
        if lo[0] == usize::MAX {
            let [wide, high] = self.size();
            return [self.from[0], self.from[1], self.from[0] + wide, self.from[1] + high];
        }
        let place = |k: usize, many: usize| self.from[k] + many as f32 * self.step;
        [place(0, lo[0]), place(1, lo[1]), place(0, hi[0]), place(1, hi[1])]
    }
    /// It takes nearly all of its box, and is no small thing: a wall, a crate, a house, a step.
    pub fn is_a_block(&self) -> bool {
        let [left, low, right, high] = self.over(FLAT);
        let full = (0..self.top.len()).filter(|k| self.level(&self.top, *k).is_some_and(|top| top > FLAT)).count() as f32 * self.step * self.step;
        full > (right - left) * (high - low) * 0.8 && self.tall > 0.3 && (right - left).max(high - low) > 0.9
    }
    /// The highest over a place of the model.
    pub fn top_at(&self, at: [f32; 2]) -> Option<f32> {
        self.level(&self.top, self.square(at)?)
    }
    /// What a thing with a base of such a radius would stand on there: the level that most of what is under it has, or higher.
    pub fn stands_on(&self, at: [f32; 2], radius: f32) -> Option<f32> {
        let mut all: Vec<f32> = [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].into_iter().filter_map(|[x, y]| self.top_at([at[0] + x * radius, at[1] + y * radius])).collect();
        if all.len() < 3 {
            return None;
        }
        all.sort_by(f32::total_cmp);
        Some(all[all.len() / 2])
    }
    /// The middles of the squares no one can walk through, when it is so many times larger.
    pub fn in_the_way(&self, scale: f32, height: f32) -> impl Iterator<Item = [f32; 2]> + '_ {
        (0..self.top.len()).filter(move |k| self.level(&self.low, *k).zip(self.level(&self.top, *k)).is_some_and(|(low, top)| low * scale + height < SHOULDER && top * scale + height > KNEE))
            .map(|k| [self.from[0] + ((k % self.wide) as f32 + 0.5) * self.step, self.from[1] + ((k / self.wide) as f32 + 0.5) * self.step])
    }
}

#[cfg(test)]
mod tests {
    use super::Shape;
    /// A table: a board two by one at the height of one, on two legs at its ends.
    fn table() -> Shape {
        let mut points = vec![[-1.0, -0.5, 1.0], [1.0, -0.5, 1.0], [1.0, 0.5, 1.0], [-1.0, 0.5, 1.0]];
        let mut faces = vec![0, 1, 2, 0, 2, 3];
        for x in [-0.95, 0.95] {
            let k = points.len() as u32;
            points.extend([[x, -0.5, 0.0], [x, 0.5, 0.0], [x, 0.5, 1.0], [x, -0.5, 1.0]]);
            faces.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
        Shape::of(&points, &faces).unwrap()
    }
    #[test]
    fn a_bottle_stands_on_the_board() {
        let table = table();
        assert!((table.stands_on([0.3, 0.1], 0.1).unwrap() - 1.0).abs() < 0.02);
        assert_eq!(table.stands_on([3.0, 0.0], 0.1), None);
    }
    #[test]
    fn a_knee_meets_what_is_low_and_passes_under_what_is_high() {
        let table = table();
        assert!(table.in_the_way(1.0, 0.0).count() > 0);
        // three times larger its board is over the head: only the legs are in the way
        assert!(table.in_the_way(3.0, 0.0).all(|[x, _]| x.abs() > 0.85));
        // a tenth of it is under the knee
        assert_eq!(table.in_the_way(0.1, 0.0).count(), 0);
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
