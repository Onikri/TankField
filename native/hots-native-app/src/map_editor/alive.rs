//! Heights and paint are seen in the engine's own picture while one works, without building the map (the engine's part: play/land.rs). What the game
//! goes by, the ways, cliffs, water and other textures in the map's list still come with the building.
use super::painting::names_in;
use super::{Editor, Going};
use crate::engine_view::Engine;
use hots_formats::repaint::mixed;
use hots_map_project::{Cast, PARTS};
use hots_play::play::surface::look::{Answer, Ask};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A stroke is shown so often; the engine lays the ground anew each time.
const EVERY: Duration = Duration::from_millis(70);
/// Without an answer for so long nothing is asked any more.
const LONG: Duration = Duration::from_secs(5);
/// Points along a side of a block of the paint.
const SIDE: usize = 64;
/// Cells along it.
const CELLS: i32 = 8;

#[derive(Default)]
pub(super) struct Alive {
    /// What the engine shows, None: what was built.
    shown: Option<Cast>,
    asked: Option<Asked>,
    last: Option<Instant>,
    /// All of the paint as the engine has it.
    points: Option<Arc<Vec<u32>>>,
    /// It could not: everything is a draft over the picture until the building.
    failed: bool,
    /// The engine went back to an earlier step: what it keeps of the ground is that of then, the picture is still the last one.
    is_old: bool,
    pub times: [u32; 2],
    took: Duration,
}
struct Asked {
    asks: Vec<(u64, Option<bool>)>,
    then: Cast,
    since: Instant,
}
impl Alive {
    pub(super) fn went_back(&mut self) {
        self.is_old = self.shown.is_some();
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"failed": self.failed, "raised": self.times[0], "painted": self.times[1], "waits": self.asked.is_some(), "took_ms": self.took.as_millis() as u64})
    }
}
/// Squares that lie beside each other are laid anew together: a brush often covers four of them, its other half is far away.
fn together(squares: impl IntoIterator<Item = [i32; 4]>) -> Vec<[i32; 4]> {
    let area = |[left, bottom, right, top]: [i32; 4]| (right - left) * (top - bottom);
    let both = |a: [i32; 4], b: [i32; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
    let mut all: Vec<[i32; 4]> = Vec::new();
    for mut square in squares {
        while let Some(k) = all.iter().position(|one| area(both(*one, square)) <= 2 * (area(*one) + area(square))) {
            square = both(all.swap_remove(k), square);
        }
        all.push(square);
    }
    all
}

impl Editor {
    /// The ground as the engine's picture has it now.
    pub(super) fn seen_cast(&self) -> &Cast {
        self.alive.shown.as_ref().unwrap_or(&self.lining.built)
    }
    /// All that is off is seen in the engine's picture already.
    pub(super) fn is_seen_alive(&self) -> bool {
        let (cast, seen) = (&self.lining.cast, self.seen_cast());
        cast.relief == seen.relief && cast.paint == seen.paint && cast.cliffs == seen.cliffs && cast.pools == seen.pools
    }
    pub(super) fn go_on_with_the_land(&mut self, engine: &Engine) {
        if let Some(asked) = &mut self.alive.asked {
            for (ask, told) in &mut asked.asks {
                *told = told.take().or_else(|| engine.told(*ask).map(|told| matches!(told, Answer::Bytes(is) if is[..] == [1])));
            }
            if asked.asks.iter().any(|ask| ask.1.is_none()) && asked.since.elapsed() < LONG {
                return;
            }
            let is_done = asked.asks.iter().all(|ask| ask.1 == Some(true));
            let Some(asked) = self.alive.asked.take() else { return };
            self.alive.took = asked.since.elapsed();
            self.alive.failed |= !is_done;
            if is_done {
                self.alive.shown = Some(asked.then);
            }
        }
        let is_soon = self.alive.last.is_some_and(|last| last.elapsed() < EVERY);
        if self.alive.failed || is_soon || !self.on || self.going != Going::Edited || !self.land.is_known() || self.lining.waits {
            return;
        }
        let ground = self.ground_paint();
        let (cast, built, shown) = (&self.lining.cast, &self.lining.built, self.seen_cast());
        let is_old = self.alive.is_old;
        let (is_high, blocks) = (is_old || cast.relief != shown.relief, cast.paint.differs(&shown.paint));
        // what the cells are drawn with is that of then too
        let blocks: std::collections::BTreeSet<[i32; 2]> = blocks.into_iter().chain(shown.paint.differs(&built.paint).into_iter().filter(|_| is_old)).collect();
        if !is_high && blocks.is_empty() {
            return;
        }
        let mut then = shown.clone();
        let mut asks = Vec::new();
        if is_high {
            let sides = self.land.sides();
            for [left, bottom, right, top] in together(cast.relief.differs(&shown.relief).into_iter().chain(shown.relief.differs(&built.relief).into_iter().filter(|_| is_old))) {
                // the corners, not the cells
                let [left, bottom, right, top] = [left.max(sides[0]), bottom.max(sides[1]), right.min(sides[2]), top.min(sides[3])];
                if left > right || bottom > top {
                    continue;
                }
                let up = |x: i32, y: i32| (cast.relief.height(x, y) - built.relief.height(x, y)) as f32 / PARTS as f32;
                let up = (bottom..=top).flat_map(|y| (left..=right).map(move |x| (x, y))).map(|(x, y)| up(x, y)).collect();
                asks.push(Ask::Raise { corner: [left as u32, bottom as u32], size: [(right - left + 1) as u32, (top - bottom + 1) as u32], up: Arc::new(up) });
            }
            then.relief = cast.relief.clone();
        }
        let raises = asks.len() as u32;
        // another texture in the map's list is not in the engine's hands yet
        let ground = ground.filter(|ground| !blocks.is_empty() && names_in(ground, &cast.paint) == names_in(ground, &built.paint));
        let mut points = None;
        if let Some(ground) = ground {
            let wide = ground.wide * SIDE;
            let mut all = self.alive.points.clone().unwrap_or_else(|| {
                let mut all: Vec<u32> = (0..ground.high * SIDE).flat_map(|y| (0..wide).map(move |x| (x, y))).map(|(x, y)| ground.point(x, y)).collect();
                for (block, coat) in shown.paint.coats() {
                    lay(&mut all, &ground, block, Some(coat.points()));
                }
                Arc::new(all)
            });
            let new = Arc::make_mut(&mut all);
            for block in &blocks {
                lay(new, &ground, *block, cast.paint.coat(*block).map(|coat| coat.points()));
            }
            let squares = together(blocks.iter().map(|[x, y]| [x * CELLS, y * CELLS, (x + 1) * CELLS, (y + 1) * CELLS]));
            let squares = squares.into_iter().map(|square| square.map(|side| side.max(0) as u32)).collect();
            asks.push(Ask::Paint { wide: wide as u32, points: all.clone(), squares });
            points = Some(all);
            then.paint = cast.paint.clone();
        }
        let paints = u32::from(points.is_some());
        self.alive.is_old = false;
        if asks.is_empty() {
            if is_high {
                self.alive.shown = Some(then);
            }
            return;
        }
        self.alive.points = points.or(self.alive.points.take());
        self.alive.times = [self.alive.times[0] + raises, self.alive.times[1] + paints];
        self.alive.last = Some(Instant::now());
        self.alive.asked = Some(Asked { asks: asks.into_iter().map(|ask| (engine.ask(ask), None)).collect(), then, since: Instant::now() });
    }
}
/// One block of the paint: the map's own with the coat over it.
fn lay(all: &mut [u32], ground: &hots_formats::repaint::Paint, [x, y]: [i32; 2], coat: Option<&[u32]>) {
    let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return };
    if x >= ground.wide || y >= ground.high {
        return;
    }
    for k in 0..SIDE * SIDE {
        let at = [x * SIDE + k % SIDE, y * SIDE + k / SIDE];
        all[at[1] * ground.wide * SIDE + at[0]] = mixed(ground.point(at[0], at[1]), coat.map_or(0, |coat| coat[k]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_far_apart_is_laid_apart() {
        assert_eq!(together([[0, 0, 8, 8], [8, 0, 16, 8], [80, 80, 88, 88], [0, 8, 8, 16]]).len(), 2);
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
