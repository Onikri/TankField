//! The camera that goes with a hero: from behind him, or out of his eyes. Where the hero is and how he stands is the game's (his unit,
//! drawn between two loops as look.rs has it; the ground 0x6e4ed0; his head from the attachment points of his model); how the camera
//! goes after him is the client's own, the game has no such view. Nothing of the match hears of it.
//!
//! A model as it is loaded (visual +0x150) is the file's MODL with its references made addresses: the attachment points at +228, each
//! 20 bytes, the name at +4, the bone at +16. The bones of the one that stands there are at +0x140, 0xa0 each, the place in the world at
//! +0x40; 0x11c18e0(bone) brings one up to date. +0xa9 of the visual: bits 0 and 1, both are gone for what the fog hides. They come with
//! the place when the actors are moved (0x11f1970), and the scene's step after that (0x116a600) makes ready what is to be drawn. So that
//! is where he is hidden, and not when the camera is asked for.
use super::super::{call, show};
use super::{camera::{Pose, View}, look};
use crate::rt::*;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Instant;

const BONE_IS_NOW: u32 = 0x11c18e0;
const OVERHEAD: &str = "Ref_Overhead";
const HEAD: &str = "Ref_Head";

/// Whose view it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Person { Third, First }

/// How long the camera takes for most of the way after the hero, in seconds.
const TURNS_IN: f32 = 0.38;
const GOES_IN: f32 = 0.10;
const LIFTS_IN: f32 = 0.22;
const LEAPS_IN: f32 = 1.2;
/// Farther than this at once is no way he went: the camera is there at once too.
const A_JUMP: f32 = 25.0;
/// The lens opens with his speed (in the world per second), up to so much.
const OPENS: f32 = 0.10;
const FAST: f32 = 14.0;
/// How far beside him and above him the look goes, for a player who aims, as a part of the distance.
const ASIDE: f32 = 0.17;
const ABOVE: f32 = 0.05;
/// The eye does not come nearer to the ground than this.
const ABOVE_GROUND: f32 = 0.6;
/// How far he sees. To the horizon the whole map would be drawn; so, in a fight, a picture still takes about twice what it takes with the game's own view (44 ms and 20).
pub const SEES: f32 = 70.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Goes { tag: u32, at: [f32; 2], ground: f32, head: f32, yaw: f32, speed: f32, was: [f32; 2], then: Instant }
pub(super) static mut NOW: Option<Goes> = None;
/// The visuals that are not drawn in this picture.
static mut HIDDEN: Vec<(u64, u8)> = Vec::new();
/// The unit they are of.
static mut OF: u32 = 0;

/// The lens for this picture, asked for before the place.
pub(super) unsafe fn opened(view: &View) -> f32 { view.fov + (*std::ptr::addr_of!(NOW)).filter(|g| view.person.is_some() && view.follow == Some(g.tag)).map_or(0.0, |g| OPENS * g.speed / FAST) }
/// The part of the way that is gone after `passed` seconds.
fn part(passed: f32, takes: f32) -> f32 { 1.0 - (-passed * 2.3 / takes).exp() }
/// The shorter way round.
fn round(angle: f32) -> f32 { let t = std::f32::consts::TAU; (angle + t / 2.0).rem_euclid(t) - t / 2.0 }

unsafe fn text(at: u64) -> &'static str { if at == 0 { "" } else { std::ffi::CStr::from_ptr(at as *const _).to_str().unwrap_or("") } }
/// The place in the world of an attachment point of a visual.
unsafe fn attached(visual: u64, name: &str) -> Option<[f32; 3]> {
    let (model, bones) = (r64(visual + 0x150), r64(visual + 0x140));
    if model == 0 || bones == 0 { return None }
    let (count, rows) = (r32(model + 228) as u64, r64(model + 232));
    let row = (0..count.min(256)).map(|k| rows + 20 * k).find(|row| text(r64(row + 8)) == name)?;
    let k = r32(row + 16);
    if k >= r32(model + 0x50) { return None }
    let bone = bones + 0xa0 * k as u64;
    if r8(bone + 0x96) & 2 == 0 { return None }
    call(Target::Rva(BONE_IS_NOW), &[bone]);
    Some(rd(bone + 0x40))
}
/// How high his head is over the ground: the highest one of the models of the unit, so of the rider and not of the horse.
unsafe fn head(visuals: &[u64], ground: f32) -> Option<f32> {
    let highest = |name: &str| visuals.iter().filter_map(|v| attached(*v, name)).map(|at| at[2] - ground).filter(|h| (0.3..20.0).contains(h)).fold(None, |a: Option<f32>, h| Some(a.map_or(h, |a| a.max(h))));
    highest(HEAD).or_else(|| highest(OVERHEAD).map(|h| h * 0.85))
}

/// The scene's camera for this picture; None: the unit is not there.
pub(super) unsafe fn pose(view: &View, who: Person, ground: impl Fn([f32; 2]) -> f32) -> Option<Pose> {
    let tag = view.follow?;
    let fov = opened(view);
    let (at, faces) = look::drawn_as(tag)?;
    let visuals = show::of_the_unit(tag);
    let stands = ground(at);
    // yaw 0 looks along +y, a unit that faces 0 along +x
    let behind = faces - std::f32::consts::FRAC_PI_2;
    let high = head(&visuals, stands);
    let state = &mut *std::ptr::addr_of_mut!(NOW);
    let now = Instant::now();
    let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut g = match *state {
        Some(g) if g.tag == tag && far(g.at, at) < A_JUMP && now.duration_since(g.then).as_secs_f32() < 1.0 => g,
        _ => Goes { tag, at, ground: stands, head: high.unwrap_or(2.0), yaw: behind, speed: 0.0, was: at, then: now },
    };
    let passed = now.duration_since(g.then).as_secs_f32();
    if passed > 0.0 {
        let goes = part(passed, GOES_IN);
        for k in 0..2 { g.at[k] += (at[k] - g.at[k]) * goes }
        g.ground += (stands - g.ground) * part(passed, LIFTS_IN);
        // in his head one goes up and down with him; from behind the leap is seen
        if let Some(high) = high { g.head += (high - g.head) * part(passed, if who == Person::First { GOES_IN } else { LEAPS_IN }) }
        g.yaw = round(g.yaw + round(behind - g.yaw) * part(passed, TURNS_IN));
        g.speed += ((far(at, g.was) / passed).min(FAST) - g.speed) * part(passed, 0.5);
        (g.was, g.then) = (at, now);
    }
    *state = Some(g);
    let yaw = if view.own { view.yaw } else { g.yaw + view.yaw };
    let ((s, c), (up, flat)) = (yaw.sin_cos(), view.pitch.sin_cos());
    let ahead = [-s * flat, c * flat, -up];
    let (eye, to) = match who {
        Person::First => {
            let eye = [g.at[0], g.at[1], g.ground + g.head];
            (eye, std::array::from_fn(|k| eye[k] + ahead[k]))
        }
        Person::Third => {
            let mut to = [g.at[0], g.at[1], g.ground + g.head * 1.1];
            if view.own {
                // over his shoulder: what is aimed at stands in the middle of the picture, and not he
                let aside = view.distance * ASIDE;
                to = [to[0] + c * aside, to[1] + s * aside, to[2] + view.distance * ABOVE];
            }
            let mut eye: [f32; 3] = std::array::from_fn(|k| to[k] - ahead[k] * view.distance);
            eye[2] = eye[2].max(ground([eye[0], eye[1]]) + ABOVE_GROUND);
            (eye, to)
        }
    };
    Some(Pose { eye, at: to, up: [-s * up, c * up, flat], fov, ..Default::default() })
}
const SCENE_GOES_ON: u32 = 0x116a600;
static mut GOES_ON: Option<&'static Port> = None;
/// `869ef0(panel, {unit, text, its length}, clock)`: the frame of a unit's bars and name in a panel, made when there is none; those that were not asked
/// for in a picture go (0x869bb0). The panel over the world (vtable 0x267dde0) asks for it in 0x869910 and does not look at the answer.
const STATUS_OF: u32 = 0x869ef0;
pub(crate) const OVER_THE_WORLD: u64 = 0x267dde0;
static mut STATUS: Option<&'static Port> = None;

/// Who is not to be seen, a bit for each player: all of him, or only his effects. Only the picture changes; the match does not hear of it.
static WHOLE: AtomicU16 = AtomicU16::new(0);
static EFFECTS: AtomicU16 = AtomicU16::new(0);
static DIVINE_STAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn hide(whole: u16, effects: u16, divine_star: bool) {
    DIVINE_STAR.store(divine_star, Ordering::Relaxed);
    WHOLE.store(whole, Ordering::Relaxed);
    EFFECTS.store(effects, Ordering::Relaxed);
}
/// The models of the players that are not drawn in this picture, and their units that would be seen in it.
static mut THEIRS: Vec<(u32, u64, u8, u32)> = Vec::new();
static mut WOULD: Vec<u32> = Vec::new();
/// Whether a hidden unit would be seen now: what the fog hides is not told either.
pub(crate) unsafe fn would_be_seen(tag: u32) -> bool { (*std::ptr::addr_of!(WOULD)).contains(&tag) }

/// For the table of ports.
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let run: unsafe fn(&[u64]) -> u64 = match p.rva { SCENE_GOES_ON => { GOES_ON = Some(p); without_him } STATUS_OF => { STATUS = Some(p); status_of } _ => return None };
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn status_of(args: &[u64]) -> u64 {
    let whole = WHOLE.load(Ordering::Relaxed);
    if r64(args[0]).wrapping_sub(BASE) == OVER_THE_WORLD {
        let unit = r64(args[1]);
        if unit != 0 && r8(unit + 0x44) < 16 && whole >> r8(unit + 0x44) & 1 != 0 { return 0 }
        let tag = if unit == 0 { 0 } else { r32(unit + 0x10) };
        let frame = (STATUS.unwrap().run)(args);
        if frame != 0 && tag != 0 { super::super::screen::status_unit(frame, tag) }
        return frame
    }
    (STATUS.unwrap().run)(args)
}
unsafe fn without_them() {
    let (whole, effects) = (WHOLE.load(Ordering::Relaxed), EFFECTS.load(Ordering::Relaxed));
    let would = &mut *std::ptr::addr_of_mut!(WOULD);
    if whole | effects == 0 { would.clear(); return }
    let hidden = &mut *std::ptr::addr_of_mut!(THEIRS);
    let first = hidden.is_empty(); // the scene may go on more than once for a picture
    if first { would.clear() }
    for (id, v, unit) in show::of_the_players(whole, effects, DIVINE_STAR.load(Ordering::Relaxed)) {
        let shown = r8(v + 0xa9);
        if shown & 3 == 0 { continue }
        w8(v + 0xa9, shown & !3);
        // Suppress opacity too for passes that ignore the visibility bits.
        let opacity = r32(v + 0x578);
        w32(v + 0x578, 0);
        hidden.push((id, v, shown & 3, opacity));
        if shown & 3 == 3 && unit != 0 && !would.contains(&unit) { would.push(unit) }
    }
}
/// The scene goes on, and whose eyes one looks out of is not in it, nor who is hidden.
unsafe fn without_him(args: &[u64]) -> u64 {
    without_them();
    if let Some(tag) = (*std::ptr::addr_of!(super::camera::WANTED)).filter(|v| v.person == Some(Person::First)).and_then(|v| v.follow) {
        let hidden = &mut *std::ptr::addr_of_mut!(HIDDEN);
        OF = tag;
        for v in show::of_the_unit(tag) {
            let shown = r8(v + 0xa9);
            if shown & 3 != 0 { w8(v + 0xa9, shown & !3); hidden.push((v, shown & 3)) }
        }
    }
    (GOES_ON.unwrap().run)(args)
}
/// The picture is made: all is as it was. A visual may have gone with this very picture (an effect that is over), and its memory may be
/// somebody else's by now: only what is still the unit's gets its bits back.
pub unsafe fn done() {
    for (id, v, shown, opacity) in (*std::ptr::addr_of_mut!(THEIRS)).drain(..).rev() {
        if show::is_still(id, v) {
            w8(v + 0xa9, r8(v + 0xa9) | shown);
            if r32(v + 0x578) == 0 { w32(v + 0x578, opacity) }
        }
    }
    let hidden = &mut *std::ptr::addr_of_mut!(HIDDEN);
    if hidden.is_empty() { return }
    let still = show::of_the_unit(OF);
    for (v, shown) in hidden.drain(..) { if still.contains(&v) { w8(v + 0xa9, r8(v + 0xa9) | shown) } }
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
