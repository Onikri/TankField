//! Animations of one's own on the game's models, in the running match: a unit plays a clip from a file at a command (`Command::Animate`). The match itself does not hear of it: only bones are moved, and only for the picture.
//!
//! The clip (clip.rs) has for some bones where they stand in their parent. Bones are found by
//! their names, so it fits every skin with that skeleton; a bone the clip does not name goes on as the game has it, upon its parent.
//!
//! How it gets into the picture. A visual's skeleton is worked out by 0x1264880(visual), called only by the visual's own step 0x123b720,
//! which then hands the bones on to the skin. 0x1264990 makes a bone (visual +0x140, 0xa0 each) out of the clips: turn +0x50 (x y z w),
//! place +0x68, scale +0x78, and by them and its parent's (+0x60, a bone or the visual itself) its matrix in the world +0x10; at +0x74 the
//! scene's clock it was made at, +0x90 how often it changed, +0x94 its number, bit 0 of +0x96: it is held and not left to the clips, bits 0
//! to 2 of +0x97: it, the skin's matrix of it (0x12668a0) and one thing more have yet to be made. The model's record of a bone (model
//! +0x54, 0xa0 each) has its name at +4 (length, address), the number of its parent at +0x14 and how it stands at rest at +0x20 (place),
//! +0x44 (turn), +0x70 (scale): what 0x1264990 takes where a clip says nothing.
//!
//! So before the engine makes the skeleton the bones that were held here are let go, and after it they stand between the game's own pose
//! and the clip's, each in its parent: a clip comes in and goes out without a jump, whatever the hero was doing.
pub use super::clip::*;
#[path = "handhold.rs"]
pub mod handhold;
use super::{live, show, tactics};
use crate::rt::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

// ---- where they are
static FOLDERS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// Where the clips lie, `NAME.tfanim`. The first folder that has one gives it.
pub fn folders(all: Vec<PathBuf>) { *FOLDERS.lock().unwrap_or_else(|e| e.into_inner()) = all }
pub fn may_be_a_name(name: &str) -> bool { !name.trim().is_empty() && name.len() < 200 && !name.starts_with('.') && !name.contains(|c: char| "\\/:*?\"<>|".contains(c) || c.is_control()) }
static mut KNOWN: Option<HashMap<String, (SystemTime, Arc<Ready>)>> = None;
unsafe fn clip(name: &str) -> Result<Arc<Ready>, String> {
    if !may_be_a_name(name) { return Err(format!("no name of an animation: {name}")) }
    let known = (*std::ptr::addr_of_mut!(KNOWN)).get_or_insert_with(HashMap::new);
    let file = FOLDERS.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|f| f.join(format!("{name}.{ENDING}"))).find(|f| f.is_file()).ok_or_else(|| format!("there is no animation {name}"))?;
    let written = std::fs::metadata(&file).and_then(|m| m.modified()).map_err(|e| e.to_string())?;
    if let Some((_, ready)) = known.get(name).filter(|k| k.0 == written) { return Ok(ready.clone()) }
    let ready = Arc::new(Ready::new(Clip::read(&std::fs::read(&file).map_err(|e| e.to_string())?).map_err(|e| format!("{name}: {e}"))?));
    known.insert(name.to_owned(), (written, ready.clone()));
    Ok(ready)
}

// ---- who plays what
#[derive(Clone)]
pub struct Playing { unit: u32, name: String, clip: Arc<Ready>, began: u32, ends: Option<u32> }
static mut PLAYING: Vec<Playing> = Vec::new();
unsafe fn all() -> &'static mut Vec<Playing> { &mut *std::ptr::addr_of_mut!(PLAYING) }
const LOOPS: f32 = 16.0;
/// Who is told to dance stops first: so long he may still be on his way.
const STILL: u32 = 4;

/// A clip of the whole body: one that goes on while the hero walks may as well be played while he rides.
pub unsafe fn needs_the_ground(name: &str) -> bool { !name.is_empty() && clip(name).is_ok_and(|clip| !clip.clip.stays) }
/// An empty name: what plays ends.
pub unsafe fn animate(unit: u32, name: &str) -> Result<(), String> {
    if name.is_empty() { end(unit); return Ok(()) }
    let clip = clip(name)?;
    let best = show::of_the_unit(unit).into_iter().map(|v| fits(v, &clip)).max().unwrap_or(0);
    if live::draws() && best * 2 < clip.clip.tracks.len() { return Err(format!("the animation {name} is for another model: of its {} bones {best} are there", clip.clip.tracks.len())) }
    all().push(Playing { unit, name: name.to_owned(), clip, began: super::LOOP, ends: None });
    Ok(())
}
unsafe fn end(unit: u32) {
    all().iter_mut().filter(|p| p.unit == unit && p.ends.is_none()).for_each(|p| p.ends = Some(super::LOOP));
}
/// The unit has got an order.
pub unsafe fn ordered(unit: u32) { if all().iter().any(|p| p.unit == unit && p.ends.is_none() && !p.stays()) { end(unit) } }
impl Playing {
    fn stays(&self) -> bool { self.clip.clip.stays }
    fn fade(&self) -> f32 { self.clip.fade() }
}
/// Every loop, before the match goes on: who walks, casts or is gone does not go on dancing.
pub unsafe fn before() {
    if all().is_empty() { return }
    let now = super::LOOP;
    let passed = |from: u32| now.saturating_sub(from) as f32 / LOOPS;
    let units: Vec<u32> = all().iter().map(|p| p.unit).collect();
    for unit in units {
        match tactics::is_busy(unit) {
            None => all().retain(|p| p.unit != unit),
            Some(true) if all().iter().any(|p| p.unit == unit && p.ends.is_none() && !p.stays() && now >= p.began + STILL) => end(unit),
            Some(_) => {}
        }
    }
    // a clip under another one goes when that one has come in whole
    let over: Vec<bool> = all().iter().enumerate().map(|(k, p)| {
        let covered = all()[k + 1..].iter().any(|q| q.unit == p.unit && passed(q.began) >= q.fade());
        let ended = p.ends.is_some_and(|at| passed(at) > p.fade());
        let whole = !p.clip.clip.again && passed(p.began) > p.clip.clip.seconds();
        covered || ended || whole
    }).collect();
    let mut over = over.into_iter();
    all().retain(|_| !over.next().unwrap());
}
pub unsafe fn keep() -> Vec<Playing> { all().clone() }
/// The match has been taken back: its models are made anew.
pub unsafe fn taken_back(kept: Vec<Playing>) {
    handhold::reset(false);
    *all() = kept;
    (*std::ptr::addr_of_mut!(HELD)).clear();
}
pub unsafe fn forget() { handhold::reset(true); all().clear(); (*std::ptr::addr_of_mut!(HELD)).clear(); }
/// What plays now, for the client: unit, name.
pub unsafe fn now() -> Vec<(u32, String)> { all().iter().filter(|p| p.ends.is_none()).map(|p| (p.unit, p.name.clone())).collect() }

// ---- in the picture
static mut DANCERS: Vec<(u64, u32)> = Vec::new();
/// Before the engine draws: whose models they are.
pub unsafe fn picture() {
    let dancers = &mut *std::ptr::addr_of_mut!(DANCERS);
    dancers.clear();
    handhold::picture(dancers);
    if all().is_empty() { return }
    let mut units: Vec<u32> = all().iter().map(|p| p.unit).collect();
    units.dedup();
    for unit in units { dancers.extend(show::of_the_unit(unit).into_iter().map(|v| (v, unit))) }
}
/// Bones that stand as they were put here: the visual, its model, and those the game itself held, with where it had them and where they were put.
struct Held { visual: u64, model: u64, bones: Vec<u32>, own: Vec<(u32, Matrix, Matrix)> }
static mut HELD: Vec<Held> = Vec::new();
const HOLDS: u8 = 1;
const YET: u8 = 7;
pub(super) unsafe fn is_at_work() -> bool { !(*std::ptr::addr_of!(DANCERS)).is_empty() || !(*std::ptr::addr_of!(HELD)).is_empty() }
unsafe fn world(bone: u64) -> Matrix { std::array::from_fn(|r| rd(bone + 0x10 + 0x10 * r as u64)) }
unsafe fn stand(bone: u64, m: &Matrix, clock: u32) {
    for r in 0..4 { wr(bone + 0x10 + 0x10 * r as u64, m[r]) }
    w32(bone + 0x74, clock);
    w32(bone + 0x90, r32(bone + 0x90).wrapping_add(1));
    w8(bone + 0x96, r8(bone + 0x96) | HOLDS);
    w8(bone + 0x97, r8(bone + 0x97) & !1 | 2);
}
/// Before the engine makes a skeleton: what was held here is the game's again.
pub(super) unsafe fn let_go(v: u64) {
    let held = &mut *std::ptr::addr_of_mut!(HELD);
    let Some(k) = held.iter().position(|h| h.visual == v) else { return };
    let h = held.swap_remove(k);
    let (model, bones) = (r64(v + 0x150), r64(v + 0x140));
    if model != h.model || model == 0 || bones == 0 { return }
    for b in h.bones {
        let bone = bones + 0xa0 * b as u64;
        w8(bone + 0x96, r8(bone + 0x96) & !HOLDS);
        w8(bone + 0x97, r8(bone + 0x97) | YET);
    }
    for (b, was, put) in h.own {
        let bone = bones + 0xa0 * b as u64;
        if world(bone) == put { stand(bone, &was, r32(bone + 0x74)) }
    }
}
unsafe fn name_of(model: u64, k: u64) -> Vec<u8> {
    let record = r64(model + 0x54) + 0xa0 * k;
    let (n, at) = (r32(record + 4) as usize, r64(record + 8));
    if at == 0 || n == 0 || n > 256 { return Vec::new() }
    let name = std::slice::from_raw_parts(at as *const u8, n);
    name[..name.iter().position(|c| *c == 0).unwrap_or(n)].to_ascii_lowercase()
}
/// How many of the clip's bones a visual has.
unsafe fn fits(v: u64, clip: &Ready) -> usize {
    let model = r64(v + 0x150);
    if model == 0 { return 0 }
    (0..r32(model + 0x50) as u64).filter(|k| clip.bones.contains_key(&name_of(model, *k))).count()
}
/// After the engine has made a skeleton: the clips of its unit upon it.
pub(super) unsafe fn stand_as_the_clip(v: u64) {
    let Some(unit) = (*std::ptr::addr_of!(DANCERS)).iter().find(|d| d.0 == v).map(|d| d.1) else { return };
    let (model, bones, scene) = (r64(v + 0x150), r64(v + 0x140), r64(v + 0xb0));
    if model == 0 || bones == 0 || scene == 0 { return }
    let count = r32(model + 0x50) as usize;
    if count == 0 || count > MOST_BONES { return }
    let now = super::LOOP as f32 + super::surface::PART;
    let passed = |from: u32| ((now - from as f32) / LOOPS).max(0.0);
    let mut plays = Vec::new();
    for p in all().iter().filter(|p| p.unit == unit) {
        let clip = &p.clip;
        if fits(v, clip) * 2 < clip.clip.tracks.len() { continue }
        let (seconds, fade) = (passed(p.began), clip.fade());
        let mut weight = soft(seconds / fade);
        if !clip.clip.again { weight = weight.min(soft((clip.clip.seconds() - seconds) / fade)) }
        if let Some(at) = p.ends { weight *= 1.0 - soft(passed(at) / fade) }
        if weight > 0.0 { plays.push((clip, seconds, weight)) }
    }
    if plays.is_empty() { handhold::apply(v, model, bones, count, r32(scene + 0xd14)); return }
    let clock = r32(scene + 0xd14);
    let mut held = Held { visual: v, model, bones: Vec::new(), own: Vec::new() };
    // parents come before their children (0x1264990 goes through them in this order)
    let mut moved = vec![false; count];
    for k in 0..count {
        let bone = bones + 0xa0 * k as u64;
        let parent = r64(bone + 0x60);
        if parent == 0 { continue }
        let of = if parent >= bones && parent < bone { ((parent - bones) / 0xa0) as usize } else { usize::MAX };
        let carried = moved.get(of).copied().unwrap_or(false);
        let name = name_of(model, k as u64);
        let mut own: Option<Local> = None;
        let is_held = r8(bone + 0x96) & HOLDS != 0;
        for (clip, seconds, weight) in &plays {
            let Some(track) = clip.bones.get(&name) else { continue };
            let from = own.unwrap_or_else(|| Local { place: rd(bone + 0x68), turn: rd(bone + 0x50), scale: rd(bone + 0x78) });
            own = Some(from.between(&clip.at(*track, *seconds), *weight));
        }
        // what the game holds looks where the game wants, unless the clip says otherwise
        if own.is_none() && (!carried || is_held) { continue }
        let local = own.unwrap_or_else(|| Local { place: rd(bone + 0x68), turn: rd(bone + 0x50), scale: rd(bone + 0x78) });
        let m = then(&local.matrix(), &world(parent));
        if is_held { held.own.push((k as u32, world(bone), m)) } else { held.bones.push(k as u32) }
        stand(bone, &m, clock);
        moved[k] = true;
    }
    (*std::ptr::addr_of_mut!(HELD)).push(held);
}

// ---- what a model has, for who makes clips
#[derive(Clone, Debug, Default)]
pub struct Bone { pub name: String, pub parent: Option<usize>, pub rest: Option<Local> }
#[derive(Clone, Debug, Default)]
pub struct Skeleton { pub model: String, pub bones: Vec<Bone>, /// How far the engine's own matrices are from those made here out of place, turn and scale.
    pub off: f32 }
/// The skeleton of a unit's model: of the one with the most bones when it has several (a mount, a weapon).
pub unsafe fn skeleton(unit: u32) -> Option<Skeleton> {
    let v = show::of_the_unit(unit).into_iter().filter(|v| r64(*v + 0x150) != 0 && r64(*v + 0x140) != 0).max_by_key(|v| r32(r64(*v + 0x150) + 0x50))?;
    let (model, bones, data) = (r64(v + 0x150), r64(v + 0x140), r64(v + 0x158));
    let count = (r32(model + 0x50) as usize).min(MOST_BONES);
    let mut off = 0f32;
    let all = (0..count).map(|k| {
        let (record, bone) = (r64(model + 0x54) + 0xa0 * k as u64, bones + 0xa0 * k as u64);
        let parent = r16(record + 0x14);
        // a bone nothing hangs on has no matrix until somebody asks for it
        let is_made = |bone: u64| r8(bone + 0x97) & 1 == 0;
        let above = r64(bone + 0x60);
        let made = above != 0 && is_made(bone) && (above < bones || above >= bones + 0xa0 * count as u64 || is_made(above));
        if r8(bone + 0x96) & HOLDS == 0 && made {
            let m = then(&Local { place: rd(bone + 0x68), turn: rd(bone + 0x50), scale: rd(bone + 0x78) }.matrix(), &world(r64(bone + 0x60)));
            let is = world(bone);
            for r in 0..4 { for c in 0..3 { off = off.max((m[r][c] - is[r][c]).abs()) } }
        }
        let raw = { let at = r64(record + 8); let n = r32(record + 4) as usize; if at == 0 || n > 256 { Vec::new() } else { let b = std::slice::from_raw_parts(at as *const u8, n); b[..b.iter().position(|c| *c == 0).unwrap_or(n)].to_vec() } };
        Bone { name: String::from_utf8_lossy(&raw).into_owned(), parent: (parent as usize).lt(&count).then_some(parent as usize), rest: Some(Local { place: rd(record + 0x20), turn: rd(record + 0x44), scale: rd(record + 0x70) }) }
    }).collect();
    let path = String::from_utf8_lossy(&show::path_of(data)).into_owned();
    let model_name = path.rsplit('/').next().unwrap_or("").trim_end_matches(".m3").to_owned();
    Some(Skeleton { model: model_name, bones: all, off })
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
