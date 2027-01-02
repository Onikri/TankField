//! More cameras than one. The match is drawn once more, at the same moment, from where another one stands: from above, from behind a hero, out of
//! his eyes. Each has textures of its own (surface.rs, a ring for each); the client shows them beside its large picture.
//!
//! The engine has one scene and one camera of it, so the pictures come one after another: a picture of the main camera, then one of the others,
//! turn and turn about (live.rs). No time goes by for them: the same part of the loop, 0 ms, as while the match stands. What a camera
//! remembers from its last picture (camera.rs, person.rs) is each one's own. Of the interface they have what belongs to the world, the bars and
//! names over the units; one hears from the main camera's place.
use super::super::{call, Port, Target};
use super::{camera, person};
use crate::rt::*;
use std::collections::HashSet;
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
    if eyes.is_empty() { (*std::ptr::addr_of_mut!(LAYERS)).clear() }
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
    ground(1 + all().len());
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

/// `869bb0(layer, picture)`: a layer with bars of units takes away (a hero's: hides) every bar that was not asked for in this picture. With more cameras than one that
/// is most of them, each time: the next picture makes them anew out of their layout (5 ms of a picture, 2027-01-01). So what another camera had in
/// its last picture stays, and is not drawn in this one.
const BARS_ARE_OVER: u32 = 0x869bb0;
static mut THEIRS: Option<&'static Port> = None;
/// One of the layers (all units, chosen ones, ...): the picture it was last in, the units that had a bar in the last picture of each camera, and the bars
/// (frames) of other cameras that are there during this one.
struct Layer { at: u64, picture: u32, seen: Vec<HashSet<u32>>, apart: Vec<u64> }
static mut LAYERS: Vec<Layer> = Vec::new();
pub unsafe fn takes_over(p: &'static Port) -> Option<&'static Port> {
    if p.rva != BARS_ARE_OVER { return None }
    THEIRS = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: bars_are_over })))
}
pub unsafe fn is_apart(frame: u64) -> bool { (*std::ptr::addr_of!(LAYERS)).iter().any(|l| l.apart.contains(&frame)) }
unsafe fn bars_are_over(args: &[u64]) -> u64 {
    let cameras = 1 + all().len();
    if cameras > 1 {
        let (at_layer, picture) = (args[0], args[1] as u32);
        let layers = &mut *std::ptr::addr_of_mut!(LAYERS);
        // what the others put aside was for their picture; a layer that is no more is forgotten
        layers.retain_mut(|l| { if l.picture != picture { l.apart.clear() } picture.wrapping_sub(l.picture) < 64 });
        let k = layers.iter().position(|l| l.at == at_layer).unwrap_or_else(|| { layers.push(Layer { at: at_layer, picture, seen: Vec::new(), apart: Vec::new() }); layers.len() - 1 });
        let layer = &mut layers[k];
        layer.picture = picture;
        layer.seen.resize_with(cameras, HashSet::new);
        layer.seen[AT].clear();
        // the table of the bars at +0x130: lists at +0x18 of it, their number at +8; an entry holds the unit +4, the bar +0x10, the picture it was asked for in +0x18
        let (table, link) = (at_layer + 0x130, r64(img(0x2f3b210)));
        for k in 0..r32(table + 8) as u64 {
            let list = r64(r64(table + 0x18) + 8 * k);
            let mut at = if list == 0 { 0 } else { r64(list) & !1 };
            while at != 0 {
                let entry = at - link;
                let (unit, bar) = (r32(entry + 4), r64(entry + 0x10));
                if r32(entry + 0x18) == picture { layer.seen[AT].insert(unit); }
                // also one that stays as long as its unit does (+0x158, bit 5: a hero's): it would be hidden (0x85f750), and who is asked for
                // again is drawn only in the picture after: with three more cameras the heroes' bars were there in 6 pictures of 20
                else if bar != 0 && (0..cameras).any(|k| k != AT && layer.seen[k].contains(&unit)) {
                    w32(entry + 0x18, picture);
                    layer.apart.push(bar);
                }
                let next = r64(at);
                if next & 1 != 0 { break }
                at = next;
            }
        }
    }
    (THEIRS.unwrap().run)(args)
}

/// The engine keeps the ground near the camera and far from it as finished pieces, as many as its graphics options say (TerrainTextureHiResCacheSize,
/// TerrainTextureLowResCacheSize): room for what one camera sees. Two that look at different places take it from each other, and every picture puts
/// its ground together again. So there is the same room for each. A piece is made as 0x11f3550 does it: 0x40 bytes (0x136f010), its texture (0x11f2ea0),
/// a place in the list (0x11f3330); a new start of the graphics goes back to what one camera needs.
unsafe fn ground(cameras: usize) {
    const PIECES: u64 = 0x37f4a30;
    const MADE: u32 = 0x20070000;
    static mut NO_MORE: bool = false;
    let pieces = img(PIECES);
    if NO_MORE || cameras < 2 || r32(img(0x37f4a58)) & 1 == 0 || r32(pieces + 0x10) == 0 { return }
    let side = r32(img(0x37ef354));
    for (kind, side, one) in [(0u32, side, r32(img(0x37ef3c4))), (1, (side / 2).max(128), r32(img(0x37ef434)))] {
        let there = (0..r32(pieces + 0x10) as u64).filter(|k| { let p = r64(r64(pieces + 0x20) + 8 * k); p != 0 && r32(p + 0x3c) == kind }).count();
        for _ in there..one as usize * cameras {
            let piece = call(Target::Rva(0x136f010), &[0x40]);
            if piece == 0 { NO_MORE = true; return }
            let number = r64(pieces);
            w64(pieces, number + 1);
            for (at, x) in [(0u64, pieces), (0x18, 0), (0x20, 0), (0x28, 0), (0x30, number)] { w64(piece + at, x) }
            for (at, x) in [(8u64, side), (0xc, side), (0x10, 3), (0x38, 0), (0x3c, kind)] { w32(piece + at, x) }
            let made = call(Target::Rva(0x11f2ea0), &[piece, side as u64, side as u64, 3]) as u32;
            if made != MADE { println!("no more room for the ground of another camera: {made:x}"); NO_MORE = true; return }
            let at = SP - 0x100;
            w64(at, piece);
            SP -= 0x200;
            call(Target::Rva(0x11f3330), &[pieces + 0x10, at]);
            SP += 0x200;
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
