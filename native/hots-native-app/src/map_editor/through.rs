//! The draft of the ground lies over the engine's picture and would hide what stands on it. So the things are shown once more over the draft:
//! those pieces of the engine's picture where their bodies are seen.
use super::land::Eye;
use super::{solid, Editor};
use crate::egui::{Pos2, Rect, Vec2};
use hots_map_project::{Thing, What};

/// The side of a little square of the screen that is shown or not.
const FINE: f32 = 3.0;
/// The engine is given no more pieces than this for one picture.
const MOST: usize = 6000;

struct Mask {
    place: Rect,
    wide: usize,
    high: usize,
    seen: Vec<bool>,
}
impl Mask {
    fn new(place: Rect) -> Self {
        let [wide, high] = [place.width(), place.height()].map(|side| (side / FINE).ceil().max(0.0) as usize);
        Self { place, wide, high, seen: vec![false; wide * high] }
    }
    fn mark(&mut self, piece: Rect) {
        let from = (piece.min - self.place.min) / FINE;
        let to = (piece.max - self.place.min) / FINE;
        let clamp = |x: f32, most: usize| (x.max(0.0) as usize).min(most);
        let (left, right) = (clamp(from.x, self.wide), clamp(to.x.ceil(), self.wide));
        for y in clamp(from.y, self.high)..clamp(to.y.ceil(), self.high) {
            if left < right {
                self.seen[y * self.wide + left..y * self.wide + right].fill(true);
            }
        }
    }
    /// Runs of the marked squares; one that goes on just so in the next row is one piece with it.
    fn pieces(&self) -> Vec<Rect> {
        let mut done = Vec::new();
        let mut open: Vec<[usize; 3]> = Vec::new();
        let rect = |[left, right, from]: [usize; 3], to: usize| {
            let at = |x: usize, y: usize| self.place.min + Vec2::new(x as f32, y as f32) * FINE;
            Rect::from_min_max(at(left, from), at(right, to))
        };
        for y in 0..=self.high {
            let mut runs: Vec<[usize; 3]> = Vec::new();
            if y < self.high {
                let row = &self.seen[y * self.wide..(y + 1) * self.wide];
                let mut x = 0;
                while x < self.wide {
                    if !row[x] {
                        x += 1;
                        continue;
                    }
                    let left = x;
                    while x < self.wide && row[x] {
                        x += 1;
                    }
                    runs.push([left, x, y]);
                }
            }
            for one in open {
                match runs.iter_mut().find(|run| run[..2] == one[..2]) {
                    Some(run) => run[2] = one[2],
                    None => done.push(rect(one, y)),
                }
            }
            open = runs;
        }
        done
    }
}

impl Editor {
    /// Where the things are seen on the screen. `place`: the part of it the map is on.
    pub(super) fn things_on_the_screen(&self, eye: &Eye, place: Rect) -> Vec<Rect> {
        let Some(library) = &self.browser.library else { return Vec::new() };
        let mut mask = Mask::new(place);
        let near = place.expand(300.0);
        let mut show = |thing: &Thing| {
            let [x, y] = thing.at.real().map(|k| k as f32);
            let Some(ground) = self.land.height([x, y]) else { return };
            let Some(at) = eye.at([x, y, ground]).filter(|at| near.contains(*at)) else { return };
            // so many points of the screen a cell is there
            let cell = eye.at([x, y, ground + 1.0]).map_or(0.0, |up| up.distance(at)).max(eye.at([x + 1.0, y, ground]).map_or(0.0, |side| side.distance(at)));
            if cell < 1.0 {
                return;
            }
            let mut column = |[x, y]: [f32; 2], low: f32, top: f32, half: f32| {
                if let (Some(a), Some(b)) = (eye.at([x, y, ground + low]), eye.at([x, y, ground + top])) {
                    let side = half * cell + 1.0;
                    mask.mark(Rect::from_two_pos(a, b).expand2(Vec2::new(side, side * 0.7)));
                }
            };
            match &thing.what {
                What::Decor(decor) => solid::columns(library, thing, decor, FINE / cell, &mut column),
                // a body that moves: about as wide as its circle, and half as high again
                What::Unit(name) if hots_map_project::role::belt(name).is_some() => {
                    for [i, j] in [[-1.0, -1.0], [0.0, -1.0], [1.0, -1.0], [-1.0, 0.0], [0.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [0.0, 1.0], [1.0, 1.0]] {
                        column([x + i, y + j], 0.0, 0.1, 0.5);
                    }
                }
                What::Unit(_) | What::Hero(_) => {
                    let name = thing.what.name();
                    let half = self.book.as_ref().and_then(|book| book.radius(name)).unwrap_or(0.6).clamp(0.4, 4.0);
                    column([x, y], 0.0, half * 2.0 + 0.8, half);
                }
                What::Camp(camp) => {
                    for guard in camp.posts(thing.at, thing.facing) {
                        column(guard.at.real().map(|k| k as f32), 0.0, 2.2, 0.9);
                    }
                }
            }
        };
        self.project.all_things().for_each(|(_, thing)| show(thing));
        let mut pieces = mask.pieces();
        if pieces.len() > MOST {
            // the largest are seen best
            pieces.sort_by(|a, b| b.area().total_cmp(&a.area()));
            pieces.truncate(MOST);
        }
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pieces_are_what_was_marked_and_lie_nowhere_twice() {
        let mut mask = Mask::new(Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(300.0, 210.0)));
        for (x, y, wide, high) in [(20.0, 30.0, 50.0, 40.0), (50.0, 50.0, 90.0, 9.0), (290.0, 200.0, 90.0, 90.0), (0.0, 0.0, 14.0, 24.0)] {
            mask.mark(Rect::from_min_size(Pos2::new(x, y), Vec2::new(wide, high)));
        }
        let (pieces, marked) = (mask.pieces(), mask.seen.iter().filter(|seen| **seen).count());
        assert!(pieces.len() < 12);
        assert_eq!(pieces.iter().map(|piece| (piece.area() / FINE / FINE).round() as usize).sum::<usize>(), marked);
        for (k, a) in pieces.iter().enumerate() {
            assert!(pieces[..k].iter().all(|b| a.intersect(*b).width() < 0.1 || a.intersect(*b).height() < 0.1));
        }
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
