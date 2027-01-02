//! A dance of our own on the game's heroes (tools/dance): every bone of the model stands where the track has it.
//!
//! PLAY_DANCE=FOLDER: every `HERO.pose` in it is for the model storm_hero_HERO_base.m3: how many bones it has (u32), then for each of the
//! 60 pictures a second and each bone its axes and origin in the model, f32 x 3 each. PLAY_DANCE_FROM=LOOP: when it begins (32). PLAY_DANCE_FILM=1: the match goes on by exactly a sixtieth of a second
//! from picture to picture, however long one takes, and every picture of the dance is kept as `dance_NNNNN.png` (--draw).
//!
//! `HERO.skin` beside it: bytes laid over the model's file when the engine has read it, before it makes anything of it (0x1311ff0 reads the file
//! into a loader: its size without the table of its sections at +0, its bytes at +8). First which file it is for: that size and the CRC-32 of so much, u32 each; then (where, how many, the
//! bytes) to the end. So fingers the model has cast in one can hang on bones of their own.
//!
//! A visual's skeleton is worked out by 0x1264880(visual), called only by the visual's own step 0x123b720, which then hands the bones on
//! to the regions of the skin. So the dance is put in between the two. A bone (visual +0x140, 0xa0 each): its place in the world at
//! +0x10, the scene's clock it was worked out at +0x74, how often it changed +0x90, bit 0 of +0x96: it is held and not left to the
//! clips, bit 0 of +0x97: it has yet to be worked out, bit 1: the skin's matrix of it (0x12668a0) has yet to be made. The visual is such a node itself, the root's parent.
use super::{plain, string};
use crate::rt::*;
use std::sync::OnceLock;

const SKELETON: u32 = 0x1264880;
const MODEL_READ: u32 = 0x1311ff0;
pub(crate) const A_SECOND: f64 = 60.0;
/// The loops of a second of the replay's clock.
const LOOPS: f64 = 16.0;

type Place = [[f32; 3]; 4];
struct Track { name: String, bones: usize, places: Vec<Place> }
struct Skin { size: u32, crc: u32, over: Vec<(usize, Vec<u8>)> }
struct Take { delay: usize, from: u32, film: bool, tracks: Vec<Track>, skins: Vec<Skin>, pictures: usize }

static TAKE: OnceLock<Option<Take>> = OnceLock::new();
static mut WRITTEN: Option<&'static Port> = None;
static mut READS: Option<&'static Port> = None;

fn load() -> Option<Take> {
    let dir = std::path::PathBuf::from(std::env::var_os("PLAY_DANCE")?);
    let mut tracks: Vec<Track> = std::fs::read_dir(&dir).expect("PLAY_DANCE=FOLDER").filter_map(|x| {
        let path = x.ok()?.path();
        if path.extension()? != "pose" { return None }
        let name = path.file_stem()?.to_str()?.to_owned();
        let bytes = std::fs::read(&path).expect("HERO.pose");
        let bones = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        assert!(bones > 0 && (bytes.len() - 4) % (bones * 48) == 0, "{name}.pose");
        let places = bytes[4..].chunks_exact(48).map(|b| std::array::from_fn(|r| std::array::from_fn(|k| f32::from_le_bytes(b[12 * r + 4 * k..][..4].try_into().unwrap())))).collect();
        Some(Track { name: if name.starts_with("storm_hero_") {format!("{name}.m3")} else {format!("storm_hero_{name}_base.m3")}, bones, places })
    }).collect();
    tracks.sort_by(|a, b| a.name.cmp(&b.name));
    let pictures = tracks.iter().map(|t| t.places.len() / t.bones).min()?;
    let from = std::env::var("PLAY_DANCE_FROM").ok().and_then(|x| x.parse().ok()).unwrap_or(32);
    let delay = std::env::var("PLAY_DANCE_DELAY").ok().and_then(|s|s.parse::<usize>().ok()).unwrap_or(0);
    let pictures = pictures + delay;
    let skins = std::fs::read_dir(&dir).expect("PLAY_DANCE=FOLDER").filter_map(|x| {
        let path = x.ok()?.path();
        if path.extension()? != "skin" { return None }
        let b = std::fs::read(&path).expect("HERO.skin");
        let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let (mut at, mut over) = (8, Vec::new());
        while at < b.len() { let n = word(at + 4) as usize; over.push((word(at) as usize, b[at + 8..at + 8 + n].to_vec())); at += 8 + n }
        Some(Skin { size: word(0), crc: word(4), over })
    }).collect();
    Some(Take { delay, from, film: std::env::var_os("PLAY_DANCE_FILM").is_some(), tracks, skins, pictures })
}
fn take() -> Option<&'static Take> { TAKE.get_or_init(load).as_ref() }
/// PLAY_DANCE_CUT="X Y Z RADIUS;...": the pictures kept hold only what stands at these places of the map above the height Z, the rest is
/// clear (screen.rs, `cut_out`). For films put together of several layers.
pub(crate) fn places() -> &'static [[f64; 4]] {
    static PLACES: OnceLock<Vec<[f64; 4]>> = OnceLock::new();
    PLACES.get_or_init(|| std::env::var("PLAY_DANCE_CUT").unwrap_or_default().split(';').filter(|x| !x.trim().is_empty()).map(|x| {
        let n: Vec<f64> = x.split_whitespace().map(|w| w.parse().expect("PLAY_DANCE_CUT=X Y Z RADIUS;...")).collect();
        n.try_into().expect("PLAY_DANCE_CUT=X Y Z RADIUS;...")
    }).collect())
}
pub(crate) fn filmed() -> bool { take().is_some_and(|t| t.film) }

/// Which picture of the dance it is now, with the part of the way to the next one; below 0 before it begins.
unsafe fn now(t: &Take) -> f64 {
    let at = (super::super::LOOP as f64 - t.from as f64 + super::super::surface::PART as f64) / LOOPS * A_SECOND;
    if (at - at.round()).abs() < 0.01 { at.round() } else { at } // the part of a loop is a f32
}
/// The number of the picture that is just finished, when it is to be kept.
pub(crate) unsafe fn shot() -> Option<usize> {
    static mut LAST: Option<usize> = None;
    let t = take().filter(|t| t.film)?;
    let at = now(t);
    if at < 0.0 || at as usize >= t.pictures || super::super::open::OPENING { return None }
    let k = at.round() as usize;
    if LAST == Some(k) { return None }
    LAST = Some(k);
    Some(k)
}

fn crc(bytes: &[u8]) -> u32 { !bytes.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| c >> 1 ^ 0xedb8_8320 & (c & 1).wrapping_neg())) }
unsafe fn model_read(args: &[u64]) -> u64 {
    let r = (READS.unwrap().run)(args);
    let (size, at) = (r32(args[0]), r64(args[0] + 8));
    if r as u8 == 0 || at == 0 { return r }
    let Some(t) = take() else { return r };
    if !t.skins.iter().any(|s| s.size == size) { return r }
    let file = std::slice::from_raw_parts_mut(at as *mut u8, size as usize);
    let sum = crc(file);
    for s in t.skins.iter().filter(|s| (s.size, s.crc) == (size, sum)) {
        for (at, bytes) in &s.over { file[*at..*at + bytes.len()].copy_from_slice(bytes) }
        println!("DANCE a model of {size} bytes has its skin changed in {} places", s.over.len());
    }
    r
}

/// For the table of ports.
pub(crate) unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    if p.rva == MODEL_READ && take().is_some_and(|t| !t.skins.is_empty()) {
        READS = Some(p);
        return Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: model_read })));
    }
    if p.rva != SKELETON || (take().is_none() && !super::super::live::ON) { return None }
    WRITTEN = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: skeleton })))
}
unsafe fn skeleton(args: &[u64]) -> u64 {
    if !super::super::anim::is_at_work() { let r = (WRITTEN.unwrap().run)(args); dance(args[0]); return r }
    super::super::anim::let_go(args[0]);
    let r = (WRITTEN.unwrap().run)(args);
    super::super::anim::stand_as_the_clip(args[0]);
    dance(args[0]);
    r
}
unsafe fn dance(v: u64) {
    let Some(t) = take() else { return };
    let at = now(t)-t.delay as f64;
    if at < 0.0 { return }
    let (data, model, bones, scene) = (r64(v + 0x158), r64(v + 0x150), r64(v + 0x140), r64(v + 0xb0));
    if data == 0 || model == 0 || bones == 0 || scene == 0 { return }
    let path = plain(string(r64(data + 0x40)));
    let Some(track) = t.tracks.iter().find(|x| path.ends_with(x.name.as_bytes())) else { return };
    if r32(model + 0x50) as usize != track.bones {
        static WARN: OnceLock<()> = OnceLock::new();
        WARN.get_or_init(|| println!("DANCE expected {} bones for {}, got {}",track.bones,track.name,r32(model+0x50)));
        return
    }
    let (k, part) = ((at as usize).min(t.pictures - t.delay - 1), at.fract() as f32);
    let next = (k + 1).min(t.pictures - t.delay - 1);
    let mut of_the_model: Place = std::array::from_fn(|r| rd(v + 0x10 + 0x10 * r as u64));
    // Delayed takes begin in combat. Ease into the camera-facing choreography.
    let mix = if t.delay==0 {1.0} else { (at as f32 / 24.).clamp(0.,1.) };
    let mix = mix*mix*(3.-2.*mix);
    if t.delay>0 {
        for i in 0..3 {
            let scale=of_the_model[i].iter().map(|x|x*x).sum::<f32>().sqrt();
            of_the_model[i]=[0.;3]; of_the_model[i][i]=scale;
        }
    }
    let clock = r32(scene + 0xd14);
    for i in 0..track.bones {
        let (a, b) = (&track.places[k * track.bones + i], &track.places[next * track.bones + i]);
        let bone = bones + 0xa0 * i as u64;
        for r in 0..4 {
            let x: [f32; 3] = std::array::from_fn(|j| a[r][j] + (b[r][j] - a[r][j]) * part);
            let mut y: [f32; 3] = std::array::from_fn(|j| (0..3).map(|l| x[l] * of_the_model[l][j]).sum());
            if r == 3 { for j in 0..3 { y[j] += of_the_model[3][j] } }
            if mix<1. {
                let old:[f32;3]=rd(bone+0x10+0x10*r as u64);
                for j in 0..3 { y[j]=old[j]+mix*(y[j]-old[j]); }
            }
            wr(bone + 0x10 + 0x10 * r as u64, y);
        }
        w32(bone + 0x74, clock);
        w32(bone + 0x90, r32(bone + 0x90).wrapping_add(1));
        w8(bone + 0x96, r8(bone + 0x96) | 1);
        w8(bone + 0x97, r8(bone + 0x97) & !1 | 2);
    }
    static mut SAID: u32 = 0;
    if SAID < 2 { SAID += 1; println!("DANCE {} at {at:.2}, the model stands at {:?}, its axes {:?}", track.name, of_the_model[3], &of_the_model[..3]) }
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
