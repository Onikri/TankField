//! The free camera of the client. The game's own camera goes on as it does, untouched: its limits, its bounds and all that is kept of it
//! stay what they are. Where it hands its result to the scene, the scene gets the client's view instead. So everything that is drawn goes
//! by it (what is seen at all, fog, shadows, the units' bars, the minimap's frame, look.rs), and nothing of the match does: the view is
//! put in while a picture is drawn, on every picture, and in a pause as well.
//!
//! Where it comes from. For every picture CWorldPanel::SetupCameraUI (0x752620) has the game's camera, 0x6a4b30(), set the scene's
//! camera, 0x6a4af0(): 0x6e6d60 gives the lens, 0x1178900(camera, angle in degrees, width / height, near, far), and by 0x6e71a0 the
//! place, 0x1178ec0(camera, eye, what it looks at, up). Both are the only ways in, for the smaller scenes of portraits too, which are
//! left alone. The height of the ground the game's camera goes by: 0x6e4ed0(game's camera, place).
use super::super::{call, LOOP};
use super::look;
use crate::rt::*;

const LOOKS_AT: u32 = 0x1178ec0;
const LENS: u32 = 0x1178900;
/// (camera, how far there are shadows, as asked or not above the engine's own limit): kept at +0x48 of the camera
const SHADOWS: u32 = 0x1178e40;
const CAMERA_OF_THE_GAME: u32 = 0x6a4b30;
const CAMERA_OF_THE_SCENE: u32 = 0x6a4af0;
const GROUND: u32 = 0x6e4ed0;
/// (from where, ahead, up): where one listens from. The game's camera says it, 0x6ec440.
const LISTENS_AT: u32 = 0x13df380;

/// A view as the client asks for it. Angles in radians; `yaw` 0 looks along +y of the map, `pitch` a quarter turn straight down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// What it looks at; the height is the ground's.
    pub at: [f32; 2],
    /// This unit in place of `at`, where it is drawn.
    pub follow: Option<u32>,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// The lens' angle from the picture's bottom to its top; with a `person` from side to side.
    pub fov: f32,
    /// With the hero that is followed (person.rs): `yaw` is counted from where he faces then, 0 straight from behind him.
    pub person: Option<super::person::Person>,
    /// `yaw` is the world's even so: the player turns his head himself.
    pub own: bool,
}
impl View {
    /// "X Y - YAW PITCH DISTANCE FOV", or a unit's tag in the place of "-"; "third" or "first" after it, and "own"
    pub fn line(&self) -> String { format!("{} {} {} {} {} {} {}{}", self.at[0], self.at[1], self.follow.map_or("-".into(), |t| t.to_string()), self.yaw, self.pitch, self.distance, self.fov, match self.person { None => "", Some(super::person::Person::Third) => " third", Some(super::person::Person::First) => " first" }) + if self.own { " own" } else { "" } }
    pub fn read(w: &[&str]) -> Option<Self> {
        let n = |k: usize| w.get(k)?.parse::<f32>().ok();
        let own = w.get(8) == Some(&"own");
        Some(Self { at: [n(0)?, n(1)?], follow: w.get(2)?.parse().ok(), yaw: n(3)?, pitch: n(4)?, distance: n(5)?, fov: n(6)?, person: match w.get(7) { Some(&"third") => Some(super::person::Person::Third), Some(&"first") => Some(super::person::Person::First), _ => None }, own })
    }
}
/// A camera as the scene got it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose { pub eye: [f32; 3], pub at: [f32; 3], pub up: [f32; 3], /// from bottom to top, radians
    pub fov: f32, /// width / height
    pub aspect: f32, pub near: f32, pub far: f32 }
impl Pose {
    fn with_the_lens_of(self, game: &Pose) -> Self { Pose { aspect: game.aspect, near: game.near, ..self } }
    /// The same as a view; what it follows is not known.
    pub fn view(&self) -> View {
        let d: [f32; 3] = std::array::from_fn(|k| self.eye[k] - self.at[k]);
        let flat = d[0].hypot(d[1]);
        // At the pole even the sign of cos(PI/2) is rounding noise. Use
        // the screen's up vector so projection and picking keep the same axes.
        let yaw = if flat <= d[2].abs() * 1e-5 && d[2] > 0.0 {
            (-self.up[0]).atan2(self.up[1])
        } else { d[0].atan2(-d[1]) };
        View { at: [self.at[0], self.at[1]], follow: None, yaw, pitch: d[2].atan2(flat), distance: flat.hypot(d[2]), fov: self.fov, person: None, own: false }
    }
}
/// What the game's camera would show, and what is shown.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cameras { pub game: Pose, pub shown: Pose, /// the loop and how many pictures of the free view there were
    pub at: u32, pub free: u64, /// the part of the map that is played on: left, bottom, right, top
    pub map: [i32; 4], pub scroll: Scroll }
/// How the game's camera goes when the pointer stands at the border of the screen, by its entry of the data (CCamera, held at +0x18 of
/// the camera): BorderSize in pixels, +0x480 (0x6eaa00); MaxScrollRate Normal, +0x398, VerticalScrollRateMultiplier Normal, +0x3c8, and
/// MaxScrollDistance Normal in one picture, +0x3b0 (0x6ebbd0).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scroll { pub border: [u8; 2], pub rate: f32, pub upwards: f32, pub most: f32 }

pub static mut WANTED: Option<View> = None;
/// On its way: from this loop to that one, where it stood at the first (once it is under way), where it goes.
pub static mut GLIDE: Option<(f64, f64, Option<View>, View)> = None;
/// Before every picture, with the loop and its part: the match has 16 loops a second, so a way told loop by loop is seen to jerk.
pub unsafe fn goes_on(clock: f64) {
    let Some((from, until, start, to)) = GLIDE else { return };
    if clock < from { return }
    let Some(a) = start.or(WANTED) else { GLIDE = None; WANTED = Some(to); return };
    let done = if until > from { ((clock - from) / (until - from)).min(1.0) } else { 1.0 };
    let u = ((1.0 - (done * std::f64::consts::PI).cos()) / 2.0) as f32;
    let on = |a: f32, b: f32| a + (b - a) * u;
    WANTED = Some(if done >= 1.0 { to } else { View { at: [on(a.at[0], to.at[0]), on(a.at[1], to.at[1])], yaw: on(a.yaw, to.yaw), pitch: on(a.pitch, to.pitch), distance: on(a.distance, to.distance), fov: on(a.fov, to.fov), ..to } });
    GLIDE = (done < 1.0).then_some((from, until, Some(a), to));
}
pub static mut NOW: Cameras = Cameras { game: NONE, shown: NONE, at: 0, free: 0, map: [0; 4], scroll: Scroll { border: [0; 2], rate: 0.0, upwards: 0.0, most: 0.0 } };
/// 0x97ab80(player), 16: no player's own: the four numbers RegionPlayableMap (0x20d10d0) makes its region of.
pub unsafe fn cameras() -> Cameras {
    NOW.map = rd(call(Target::Rva(0x97ab80), &[16]));
    let camera = call(Target::Rva(CAMERA_OF_THE_GAME), &[]);
    let entry = if camera == 0 { 0 } else { rd::<u64>(camera + 0x18) & !0x1f };
    if entry != 0 {
        NOW.scroll = Scroll { border: rd(entry + 0x480), rate: rd(entry + 0x398), upwards: rd(entry + 0x3c8), most: rd(entry + 0x3b0) };
    }
    NOW
}
const NONE: Pose = Pose { eye: [0.0; 3], at: [0.0; 3], up: [0.0; 3], fov: 0.0, aspect: 0.0, near: 0.0, far: 0.0 };

static mut MADE: [Option<&'static Port>; 4] = [None; 4];
/// For the table of ports: these four pass through here.
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let (k, run): (usize, unsafe fn(&[u64]) -> u64) = match p.rva { LOOKS_AT => (0, looks_at), LENS => (1, lens), SHADOWS => (2, shadows), LISTENS_AT => (3, listens_at), _ => return None };
    MADE[k] = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
/// What the calls made here may leave of the registers a port reads.
unsafe fn of_the_scene(camera: u64) -> bool {
    let kept = XMM;
    let is = call(Target::Rva(CAMERA_OF_THE_SCENE), &[]) == camera;
    XMM = kept;
    is
}

unsafe fn looks_at(args: &[u64]) -> u64 {
    let run = MADE[0].unwrap().run;
    if !of_the_scene(args[0]) { return run(args) }
    let now = &mut *std::ptr::addr_of_mut!(NOW);
    let mut pose = Pose { eye: rd(args[1]), at: rd(args[2]), up: rd(args[3]), ..now.game };
    now.game = pose;
    now.at = LOOP;
    let Some(view) = WANTED else { now.shown = pose; return run(args) };
    now.free += 1;
    let kept = XMM;
    let camera = call(Target::Rva(CAMERA_OF_THE_GAME), &[]);
    let ground = |at: [f32; 2]| { call(Target::Rva(GROUND), &[camera, at.as_ptr() as u64]); f32::from_bits(XMM[0] as u32) };
    if let Some(p) = view.person.and_then(|who| super::person::pose(&view, who, ground)) {
        XMM = kept;
        pose = Pose { far: far(&view, &now.game), fov: 2.0 * tall(&view, now.game.aspect).atan(), ..p }.with_the_lens_of(&now.game);
        return shows(args[0], pose);
    }
    let at = view.follow.and_then(|tag| look::drawn_at(tag)).unwrap_or(view.at);
    let height = ground(at);
    XMM = kept;
    let ((s, c), (up, flat)) = (view.yaw.sin_cos(), view.pitch.sin_cos());
    pose.at = [at[0], at[1], height];
    pose.eye = [at[0] + s * flat * view.distance, at[1] - c * flat * view.distance, height + up * view.distance];
    pose.up = [-s * up, c * up, flat];
    (pose.fov, pose.far) = (view.fov, far(&view, &now.game));
    shows(args[0], pose)
}
/// The scene gets the client's view, and from there one listens too.
unsafe fn shows(camera: u64, pose: Pose) -> u64 {
    NOW.shown = pose;
    let r = (MADE[0].unwrap().run)(&[camera, pose.eye.as_ptr() as u64, pose.at.as_ptr() as u64, pose.up.as_ptr() as u64]);
    if !super::eyes::is_main() { return r } // one hears from the main camera's place
    let from = listens_from(&pose);
    // the way ahead and up as the scene's camera has worked them out, like 0x6ec440
    (MADE[3].unwrap().run)(&[from.as_ptr() as u64, camera + 0x160, camera + 0x170]);
    r
}
/// While the client's view is shown the game's camera, which stands elsewhere, does not say where one listens: what is seen near would be
/// far off, or not heard at all.
unsafe fn listens_at(args: &[u64]) -> u64 {
    if WANTED.is_some() { return 0 }
    (MADE[3].unwrap().run)(args)
}
/// The formula of 0x6ec440: from what is looked at towards the eye, the angle and the distance each by its table of the data (CGameUI,
/// ListenerAngleRolloff at +0x358, ListenerDistanceRolloff at +0x370; 0x6e9e10(table, &value) multiplies).
unsafe fn listens_from(pose: &Pose) -> [f32; 3] {
    let kept = XMM;
    let data = rd::<u64>(call(Target::Rva(0x648780), &[])) & !0x1f;
    let view = pose.view();
    let (mut angle, mut far) = (view.pitch.to_degrees(), view.distance);
    if data != 0 {
        call(Target::Rva(0x6e9e10), &[data + 0x358, &mut angle as *mut f32 as u64]);
        call(Target::Rva(0x6e9e10), &[data + 0x370, &mut far as *mut f32 as u64]);
    }
    XMM = kept;
    let ((s, c), (up, flat)) = (view.yaw.sin_cos(), angle.to_radians().sin_cos());
    [pose.at[0] + s * flat * far, pose.at[1] - c * flat * far, pose.at[2] + up * far]
}
/// As far behind what is looked at as the game sees, whatever the distance.
fn far(view: &View, game: &Pose) -> f32 {
    if view.person.is_some() { return super::person::SEES }
    game.far + view.distance
}

/// The tangent of half the lens from bottom to top.
unsafe fn tall(view: &View, aspect: f32) -> f32 {
    let half = (super::person::opened(view) / 2.0).tan();
    if view.person.is_some() { half / aspect.max(0.1) } else { half }
}
unsafe fn lens(args: &[u64]) -> u64 {
    let run = MADE[1].unwrap().run;
    if !of_the_scene(args[0]) { return run(args) }
    let [angle, aspect, near] = [1, 2, 3].map(|k| f32::from_bits(XMM[k] as u32));
    let game = &mut (*std::ptr::addr_of_mut!(NOW)).game;
    // +0x44: the angle is the one from bottom to top; without it from side to side (0x1178950: twice the tangent of its half is the height,
    // +0x258, and by the aspect the width, +0x254; without the sign the width, and through the aspect the height)
    let upright = r8(args[0] + 0x44) != 0;
    let half = (angle.to_radians() / 2.0).tan();
    game.fov = 2.0 * (if upright { half } else { half / aspect }).atan();
    (game.aspect, game.near, game.far) = (aspect, near, f32::from_bits(args[4] as u32));
    let Some(view) = WANTED else { return run(args) };
    let half = tall(&view, aspect);
    // out of his eyes what stands before him is near
    if view.person == Some(super::person::Person::First) { XMM[3] = near.min(0.2).to_bits() as u128 }
    // from high above nothing is near, and with the game's own beginning the depths of ground and water would run into each other
    if view.person.is_none() && view.distance > 200.0 { XMM[3] = near.max(view.distance * 0.5).to_bits() as u128 }
    let angle = 2.0 * (if upright { half } else { half * aspect }).atan().to_degrees();
    XMM[1] = angle.to_bits() as u128;
    run(&[args[0], args[1], args[2], args[3], far(&view, game).to_bits() as u64])
}
/// Beyond the shadows' distance all is dark. The game's reaches over what the game's camera sees; from farther away the same share.
unsafe fn shadows(args: &[u64]) -> u64 {
    let run = MADE[2].unwrap().run;
    let r = run(args);
    let (Some(view), true) = (WANTED, of_the_scene(args[0])) else { return r };
    let game = (*std::ptr::addr_of!(NOW)).game;
    let off: f32 = (0..3).map(|k| (game.eye[k] - game.at[k]).powi(2)).sum::<f32>().sqrt();
    let reach = f32::from_bits(r32(args[0] + 0x48));
    if off <= 0.0 || view.distance <= off { return r }
    XMM[1] = (reach * view.distance / off).to_bits() as u128;
    run(&[args[0], args[1], 1])
}

#[test]
fn overhead_pan_keeps_world_orientation() {
    for y in [0., 64., 160.] {
        for error in [-0.00001, 0., 0.00001] {
            let pose = Pose { eye: [32., y + error, 180.], at: [32., y, 0.],
                up: [0., 1., 0.], ..Default::default() };
            assert!(pose.view().yaw.abs() < 1e-5);
        }
    }
    let rotated = Pose { eye: [0., 0., 180.], up: [-1., 0., 0.], ..Default::default() };
    assert!((rotated.view().yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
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
