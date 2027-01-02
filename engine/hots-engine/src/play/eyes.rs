//! More cameras than one. The match is drawn once more, at the same moment, from where another one stands: from above, from behind a hero, out of
//! his eyes. Each has textures of its own (surface.rs, a ring for each); the client shows them beside its large picture.
//!
//! The engine has one scene and one camera of it, so the pictures come one after another: a picture of the main camera, then one of the others,
//! turn and turn about (live.rs). No time goes by for them: the same part of the loop, 0 ms, as while the match stands. What a camera
//! remembers from its last picture (camera.rs, person.rs) is each one's own. Of the interface they have what belongs to the world, the bars and
//! names over the units; one hears from the main camera's place.
use super::{camera, person};
use std::time::{Duration, Instant};

pub const MOST: usize = 3;
/// Whose picture is made now: 0 the main one, k: `EYES[k - 1]`.
pub static mut AT: usize = 0;
struct Eye { view: camera::View, cameras: camera::Cameras, goes: Option<person::Goes>, drawn: Option<Instant> }
static mut EYES: Vec<Eye> = Vec::new();
unsafe fn all() -> &'static mut Vec<Eye> { &mut *std::ptr::addr_of_mut!(EYES) }
/// How long such a picture takes and one of the main camera, evened out; when the last one was over.
static mut TAKES: [f32; 2] = [0.0; 2];
static mut OVER: Option<Instant> = None;
/// A picture of each at most so often.
const EVERY: Duration = Duration::from_millis(33);

/// These from the next picture on. Who was there at this place goes on from where he looked.
pub unsafe fn set(views: Vec<camera::View>) {
    let eyes = all();
    eyes.truncate(views.len().min(MOST));
    for (k, view) in views.into_iter().take(MOST).enumerate() {
        match eyes.get_mut(k) {
            Some(eye) => eye.view = view,
            None => eyes.push(Eye { view, cameras: camera::NOW, goes: None, drawn: None }),
        }
    }
    super::only(eyes.len());
}
pub unsafe fn is_main() -> bool { AT == 0 }
pub fn takes() -> [f32; 2] { unsafe { TAKES } }
pub unsafe fn main_took(since: Instant) { let t = &mut *std::ptr::addr_of_mut!(TAKES); t[0] += (since.elapsed().as_secs_f32() - t[0]) * 0.1 }

/// The one whose turn it is: who has waited longest. None: nobody's yet, the main picture is to have two thirds of the time.
unsafe fn due() -> Option<usize> {
    let eyes = all();
    if OVER.is_some_and(|over| over.elapsed().as_secs_f32() < TAKES[1].min(0.05)) { return None }
    let k = (0..eyes.len()).min_by_key(|k| eyes[*k].drawn)?;
    eyes[k].drawn.is_none_or(|at| at.elapsed() >= EVERY).then_some(k)
}
/// One picture of one of them, when it is time for it.
pub unsafe fn picture(draws: impl FnOnce()) {
    let Some(k) = due() else { return };
    let began = Instant::now();
    let swap = || {
        let eye = &mut all()[k];
        std::mem::swap(&mut *std::ptr::addr_of_mut!(camera::NOW), &mut eye.cameras);
        std::mem::swap(&mut *std::ptr::addr_of_mut!(person::NOW), &mut eye.goes);
    };
    swap();
    let main = std::mem::replace(&mut *std::ptr::addr_of_mut!(camera::WANTED), Some(all()[k].view));
    AT = k + 1;
    draws();
    AT = 0;
    camera::WANTED = main;
    swap();
    let took = began.elapsed().as_secs_f32();
    TAKES[1] += (took - TAKES[1]) * 0.1;
    all()[k].drawn = Some(began);
    OVER = Some(Instant::now());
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
