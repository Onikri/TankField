//! The heights of the map's ground at the corners of its cells, asked of the engine once, and the camera the picture is drawn with: what the editor
//! draws lies on the ground.
use crate::egui::{Pos2, Rect, Vec2};
use crate::engine_view::Engine;
use hots_play::play::surface::{
    camera::Pose,
    look::{Answer, Ask},
};

const AT_ONCE: usize = 2048;

#[derive(Default)]
pub struct Land {
    left: i32,
    bottom: i32,
    wide: usize,
    high: usize,
    heights: Vec<f32>,
    asked: Option<(usize, u64)>,
    /// So many are known.
    known: usize,
}
impl Land {
    pub fn new([left, bottom, right, top]: [i32; 4]) -> Self {
        let (wide, high) = ((right - left).max(0) as usize + 1, (top - bottom).max(0) as usize + 1);
        Self { left, bottom, wide, high, heights: vec![f32::NAN; wide * high], ..Default::default() }
    }
    pub fn sides(&self) -> [i32; 4] {
        [self.left, self.bottom, self.left + self.wide as i32 - 1, self.bottom + self.high as i32 - 1]
    }
    pub fn has(&self, [x, y]: [f32; 2]) -> bool {
        let [left, bottom, right, top] = self.sides().map(|x| x as f32);
        (left..=right).contains(&x) && (bottom..=top).contains(&y)
    }
    pub fn go_on(&mut self, engine: &Engine) {
        if let Some((from, ask)) = self.asked {
            match engine.told(ask) {
                Some(Answer::Heights(heights)) => {
                    self.known = from + heights.len();
                    self.heights[from..self.known].copy_from_slice(&heights);
                    self.asked = None;
                }
                Some(_) => self.asked = None,
                None => return,
            }
        }
        if self.known < self.heights.len() {
            let to = self.heights.len().min(self.known + AT_ONCE);
            let place = |k: usize| [(self.left + (k % self.wide) as i32) as f32, (self.bottom + (k / self.wide) as i32) as f32];
            self.asked = Some((self.known, engine.ask(Ask::Heights((self.known..to).map(place).collect()))));
        }
    }
    /// The ground itself in place of the engine's answers, which are the water's surface where there is some; none where the file has no corner.
    pub fn lie_down(&mut self, bed: impl Fn(i32, i32) -> Option<f32>) {
        for (k, height) in self.heights.iter_mut().enumerate() {
            *height = bed(self.left + (k % self.wide) as i32, self.bottom + (k / self.wide) as i32).unwrap_or(*height);
        }
    }
    /// All the heights are here.
    pub fn is_known(&self) -> bool {
        !self.heights.is_empty() && self.known == self.heights.len()
    }
    /// At a corner of the cells; none outside.
    pub fn corner(&self, x: i32, y: i32) -> Option<f32> {
        let (i, j) = (usize::try_from(x - self.left).ok()?, usize::try_from(y - self.bottom).ok()?);
        (i < self.wide && j < self.high).then(|| self.heights[j * self.wide + i]).filter(|z| z.is_finite())
    }
    /// The ground is flat between the corners of a cell's two triangles; the difference to the plane through three of them is not seen in a line.
    pub fn height(&self, [x, y]: [f32; 2]) -> Option<f32> {
        let (x, y) = ((x - self.left as f32).clamp(0.0, (self.wide - 1) as f32), (y - self.bottom as f32).clamp(0.0, (self.high - 1) as f32));
        let (i, j) = ((x as usize).min(self.wide.saturating_sub(2)), (y as usize).min(self.high.saturating_sub(2)));
        let (u, v) = (x - i as f32, y - j as f32);
        let at = |i: usize, j: usize| self.heights.get((j.min(self.high - 1)) * self.wide + i.min(self.wide - 1)).copied();
        let low = at(i, j)? * (1.0 - u) + at(i + 1, j)? * u;
        let high = at(i, j + 1)? * (1.0 - u) + at(i + 1, j + 1)? * u;
        Some(low * (1.0 - v) + high * v).filter(|z| z.is_finite())
    }
}

/// Where a place of the world is on the screen.
pub struct Eye {
    from: [f32; 3],
    ahead: [f32; 3],
    across: [f32; 3],
    up: [f32; 3],
    near: f32,
    tall: f32,
    aspect: f32,
    place: Rect,
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
impl Eye {
    /// `place`: where the whole picture lies on the screen.
    pub fn new(pose: &Pose, place: Rect) -> Self {
        let one = |a: [f32; 3]| a.map(|x| x / dot(a, a).sqrt().max(1e-6));
        let ahead = one(std::array::from_fn(|k| pose.at[k] - pose.eye[k]));
        // what is up is only near it: 0x1178ec0 makes it upright to the way ahead
        let across = one(cross(ahead, pose.up));
        let up = cross(across, ahead);
        Self { from: pose.eye, ahead, across, up, near: pose.near.max(0.01), tall: (pose.fov * 0.5).tan(), aspect: pose.aspect, place }
    }
    /// How far ahead a place is.
    pub fn far(&self, point: [f32; 3]) -> f32 {
        dot(std::array::from_fn(|k| point[k] - self.from[k]), self.ahead)
    }
    /// The other way round: from where one looks, and which way a point of the screen lies.
    pub fn ray(&self, at: Pos2) -> ([f32; 3], [f32; 3]) {
        let part = (at - self.place.min) / self.place.size();
        let (across, up) = ((part.x - 0.5) * 2.0 * self.tall * self.aspect, (0.5 - part.y) * 2.0 * self.tall);
        let way: [f32; 3] = std::array::from_fn(|k| self.ahead[k] + self.across[k] * across + self.up[k] * up);
        let long = dot(way, way).sqrt().max(1e-6);
        (self.from, way.map(|x| x / long))
    }
    pub fn at(&self, point: [f32; 3]) -> Option<Pos2> {
        let from: [f32; 3] = std::array::from_fn(|k| point[k] - self.from[k]);
        let far = dot(from, self.ahead);
        (far > self.near).then(|| {
            let across = 0.5 + dot(from, self.across) / (far * self.tall * self.aspect) / 2.0;
            let down = 0.5 - dot(from, self.up) / (far * self.tall) / 2.0;
            self.place.min + Vec2::new(across, down) * self.place.size()
        })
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
