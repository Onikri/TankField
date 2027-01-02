//! An animation of one's own as a file (`NAME.tfanim`) and as it goes by: which bone stands where at which second. Knows neither engine nor
//! window; how it gets onto a model says anim.rs.
//!
//!     "TFANIM1\n", title, model: a text is its length u16 and its bytes; how u8: 1 it begins anew at its end, 2 it goes on while one walks;
//!     pictures a second f32, seconds to come in and to go out f32, pictures u32, bones u32
//!     a bone: name, what changes u8: 1 place, 2 turn, 4 scale; then the places f32 x 3, the turns x y z w i16 x 4 (32767 is one), the scales
//!     f32 x 3: one value of what stays, else one for every picture. All in the bone's parent, as the game's model has them.
use std::collections::HashMap;

/// A place, a turn (x y z w) and a scale in the parent, as the engine's bones have them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local { pub place: [f32; 3], pub turn: [f32; 4], pub scale: [f32; 3] }
impl Local {
    pub const NONE: Self = Self { place: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
    /// Rows: the axes, then the origin; a point is a row in front of it.
    pub fn matrix(&self) -> Matrix {
        let ([x, y, z, w], s, p) = (unit(self.turn), self.scale, self.place);
        [
            [(1.0 - 2.0 * (y * y + z * z)) * s[0], 2.0 * (x * y + z * w) * s[0], 2.0 * (x * z - y * w) * s[0]],
            [2.0 * (x * y - z * w) * s[1], (1.0 - 2.0 * (x * x + z * z)) * s[1], 2.0 * (y * z + x * w) * s[1]],
            [2.0 * (x * z + y * w) * s[2], 2.0 * (y * z - x * w) * s[2], (1.0 - 2.0 * (x * x + y * y)) * s[2]],
            p,
        ]
    }
    pub fn of(m: &Matrix) -> Self {
        let length = |r: [f32; 3]| r.iter().map(|x| x * x).sum::<f32>().sqrt();
        let mut scale = [length(m[0]), length(m[1]), length(m[2])];
        let cross = [m[0][1] * m[1][2] - m[0][2] * m[1][1], m[0][2] * m[1][0] - m[0][0] * m[1][2], m[0][0] * m[1][1] - m[0][1] * m[1][0]];
        if (0..3).map(|k| cross[k] * m[2][k]).sum::<f32>() < 0.0 { scale[0] = -scale[0] } // mirrored
        let r: [[f32; 3]; 3] = std::array::from_fn(|k| m[k].map(|x| if scale[k] == 0.0 { 0.0 } else { x / scale[k] }));
        let trace = r[0][0] + r[1][1] + r[2][2];
        let turn = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            [(r[1][2] - r[2][1]) / s, (r[2][0] - r[0][2]) / s, (r[0][1] - r[1][0]) / s, s / 4.0]
        } else {
            let i = if r[0][0] > r[1][1] && r[0][0] > r[2][2] { 0 } else if r[1][1] > r[2][2] { 1 } else { 2 };
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let s = (1.0 + r[i][i] - r[j][j] - r[k][k]).max(1e-12).sqrt() * 2.0;
            let mut q = [0.0; 4];
            (q[i], q[j], q[k], q[3]) = (s / 4.0, (r[i][j] + r[j][i]) / s, (r[i][k] + r[k][i]) / s, (r[j][k] - r[k][j]) / s);
            q
        };
        Self { place: m[3], turn: unit(turn), scale }
    }
    pub fn between(&self, to: &Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Self { place: std::array::from_fn(|k| mix(self.place[k], to.place[k])), turn: turned(self.turn, to.turn, part), scale: std::array::from_fn(|k| mix(self.scale[k], to.scale[k])) }
    }
}
pub type Matrix = [[f32; 3]; 4];
/// First the one, then the other.
pub fn then(a: &Matrix, b: &Matrix) -> Matrix {
    let mut m: Matrix = std::array::from_fn(|r| std::array::from_fn(|k| (0..3).map(|l| a[r][l] * b[l][k]).sum()));
    for k in 0..3 { m[3][k] += b[3][k] }
    m
}
/// The way back; none for a matrix that has a side of no length.
pub fn back(m: &Matrix) -> Option<Matrix> {
    let a = [m[0], m[1], m[2]].map(|r| r.map(f64::from));
    let of = |i: usize, j: usize| a[(i + 1) % 3][(j + 1) % 3] * a[(i + 2) % 3][(j + 2) % 3] - a[(i + 1) % 3][(j + 2) % 3] * a[(i + 2) % 3][(j + 1) % 3];
    let whole: f64 = (0..3).map(|j| a[0][j] * of(0, j)).sum();
    if whole.abs() < 1e-18 { return None }
    let r: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| of(j, i) / whole));
    let place = std::array::from_fn(|k| -(0..3).map(|l| f64::from(m[3][l]) * r[l][k]).sum::<f64>() as f32);
    let r = r.map(|r| r.map(|x| x as f32));
    Some([r[0], r[1], r[2], place])
}
fn unit(q: [f32; 4]) -> [f32; 4] {
    let n = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n < 1e-9 { [0.0, 0.0, 0.0, 1.0] } else { q.map(|x| x / n) }
}
fn turned(a: [f32; 4], b: [f32; 4], part: f32) -> [f32; 4] {
    let (a, mut b) = (unit(a), unit(b));
    let mut cos: f32 = (0..4).map(|k| a[k] * b[k]).sum();
    if cos < 0.0 { (b, cos) = (b.map(|x| -x), -cos) } // the short way round
    let (one, two) = if cos > 0.9995 { (1.0 - part, part) } else { let whole = cos.acos(); (((1.0 - part) * whole).sin() / whole.sin(), (part * whole).sin() / whole.sin()) };
    unit(std::array::from_fn(|k| a[k] * one + b[k] * two))
}

/// What one bone does, picture after picture; a channel that never changes has one value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track { pub bone: String, pub place: Vec<[f32; 3]>, pub turn: Vec<[f32; 4]>, pub scale: Vec<[f32; 3]> }
impl Track {
    pub fn new(bone: &str, all: &[Local]) -> Self {
        fn one<T: PartialEq + Copy>(all: Vec<T>) -> Vec<T> { if all.windows(2).all(|w| w[0] == w[1]) { all[..all.len().min(1)].to_vec() } else { all } }
        Self { bone: bone.to_owned(), place: one(all.iter().map(|l| l.place).collect()), turn: one(all.iter().map(|l| l.turn).collect()), scale: one(all.iter().map(|l| l.scale).collect()) }
    }
    pub fn at(&self, picture: usize) -> Local {
        fn of<T: Copy>(all: &[T], k: usize, none: T) -> T { all.get(k).or(all.last()).copied().unwrap_or(none) }
        Local { place: of(&self.place, picture, [0.0; 3]), turn: of(&self.turn, picture, [0.0, 0.0, 0.0, 1.0]), scale: of(&self.scale, picture, [1.0; 3]) }
    }
}
/// `tfanim` files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub title: String,
    /// The model it was made on, for the user to know: "storm_hero_tracer_base".
    pub model: String,
    pub a_second: f32,
    /// It begins anew at its end; else the hero goes back to what he does.
    pub again: bool,
    /// It goes on while the hero walks and casts; else that ends it.
    pub stays: bool,
    /// Seconds it takes to come in and to go out.
    pub fade: f32,
    pub pictures: u32,
    pub tracks: Vec<Track>,
}
const FIRST: &[u8; 8] = b"TFANIM1\n";
pub const ENDING: &str = "tfanim";
pub const MOST_BONES: usize = 2048;
/// Ten minutes of sixty a second.
pub const MOST_PICTURES: u32 = 36_000;
impl Clip {
    pub fn seconds(&self) -> f32 { self.pictures.saturating_sub(1) as f32 / self.a_second }
    pub fn write(&self) -> Vec<u8> {
        let mut out = FIRST.to_vec();
        let text = |out: &mut Vec<u8>, t: &str| { let t = &t.as_bytes()[..t.floor_char_boundary(u16::MAX as usize)]; out.extend((t.len() as u16).to_le_bytes()); out.extend(t) };
        text(&mut out, &self.title);
        text(&mut out, &self.model);
        out.push(self.again as u8 | (self.stays as u8) << 1);
        for x in [self.a_second, self.fade] { out.extend(x.to_le_bytes()) }
        out.extend(self.pictures.to_le_bytes());
        out.extend((self.tracks.len() as u32).to_le_bytes());
        for t in &self.tracks {
            text(&mut out, &t.bone);
            out.push((t.place.len() > 1) as u8 | ((t.turn.len() > 1) as u8) << 1 | ((t.scale.len() > 1) as u8) << 2);
            let whole = |changes: bool| if changes { self.pictures as usize } else { 1 };
            for k in 0..whole(t.place.len() > 1) { for x in t.at(k).place { out.extend(x.to_le_bytes()) } }
            for k in 0..whole(t.turn.len() > 1) { for x in unit(t.at(k).turn) { out.extend(((x * 32767.0).round() as i16).to_le_bytes()) } }
            for k in 0..whole(t.scale.len() > 1) { for x in t.at(k).scale { out.extend(x.to_le_bytes()) } }
        }
        out
    }
    /// A file may come from anybody: nothing in it is trusted.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        struct From<'a>(&'a [u8]);
        impl<'a> From<'a> {
            fn take(&mut self, n: usize) -> Result<&'a [u8], String> { if self.0.len() < n { return Err("the file ends too early".into()) } let (a, b) = self.0.split_at(n); self.0 = b; Ok(a) }
            fn text(&mut self) -> Result<String, String> { let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap()); Ok(String::from_utf8_lossy(self.take(n as usize)?).into_owned()) }
            fn number(&mut self) -> Result<u32, String> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
            fn real(&mut self) -> Result<f32, String> { let x = f32::from_bits(self.number()?); if x.is_finite() { Ok(x) } else { Err("a number that is none".into()) } }
            fn three(&mut self) -> Result<[f32; 3], String> { Ok([self.real()?, self.real()?, self.real()?]) }
        }
        let mut f = From(bytes);
        if f.take(8)? != FIRST { return Err("not an animation of Tank Field".into()) }
        let (title, model, how) = (f.text()?, f.text()?, f.take(1)?[0]);
        let (a_second, fade, pictures, bones) = (f.real()?, f.real()?, f.number()?, f.number()? as usize);
        if !(1.0..=240.0).contains(&a_second) || !(0.0..=5.0).contains(&fade) || !(1..=MOST_PICTURES).contains(&pictures) || !(1..=MOST_BONES).contains(&bones) { return Err("numbers out of bounds".into()) }
        let mut tracks = Vec::with_capacity(bones);
        for _ in 0..bones {
            let (bone, kind) = (f.text()?, f.take(1)?[0]);
            let whole = |bit: u8| if kind & bit != 0 { pictures as usize } else { 1 };
            let place = (0..whole(1)).map(|_| f.three()).collect::<Result<_, _>>()?;
            let turn = f.take(8 * whole(2))?.chunks_exact(8).map(|q| unit(std::array::from_fn(|k| i16::from_le_bytes([q[2 * k], q[2 * k + 1]]) as f32 / 32767.0))).collect();
            let scale = (0..whole(4)).map(|_| f.three()).collect::<Result<_, _>>()?;
            tracks.push(Track { bone, place, turn, scale });
        }
        Ok(Self { title, model, a_second, again: how & 1 != 0, stays: how & 2 != 0, fade, pictures, tracks })
    }
    /// The last picture is the first one: it goes round without help.
    fn is_round(&self) -> bool {
        let last = self.pictures as usize - 1;
        last > 0 && self.tracks.iter().all(|t| {
            let (a, b) = (t.at(0), t.at(last));
            (0..4).map(|k| a.turn[k] * b.turn[k]).sum::<f32>().abs() > 0.9998 && (0..3).all(|k| (a.place[k] - b.place[k]).abs() < 0.01 && (a.scale[k] - b.scale[k]).abs() < 0.01) // 2 degrees
        })
    }
}
/// A clip as it is played.
pub struct Ready { pub clip: Clip, pub round: bool, pub bones: HashMap<Vec<u8>, usize> }
impl Ready {
    pub fn new(clip: Clip) -> Self { Self { round: clip.is_round(), bones: clip.tracks.iter().enumerate().map(|(k, t)| (t.bone.to_ascii_lowercase().into_bytes(), k)).collect(), clip } }
    /// Seconds from one beginning to the next: a clip that does not go round begins again under its own end.
    fn round_trip(&self) -> f32 { let whole = self.clip.seconds(); if self.round { whole } else { whole - self.fade().min(whole / 2.0) } }
    pub fn fade(&self) -> f32 { self.clip.fade.max(1.0 / 60.0) }
    fn picture(&self, track: usize, seconds: f32) -> Local {
        let (t, last) = (&self.clip.tracks[track], self.clip.pictures as usize - 1);
        let at = (seconds * self.clip.a_second).clamp(0.0, last as f32);
        let k = at as usize;
        t.at(k).between(&t.at((k + 1).min(last)), at.fract())
    }
    pub fn at(&self, track: usize, seconds: f32) -> Local {
        let trip = self.round_trip();
        if !self.clip.again || seconds < trip || trip <= 0.0 { return self.picture(track, seconds) }
        let (into, over) = (seconds % trip, self.clip.seconds() - trip);
        let now = self.picture(track, into);
        if into < over { self.picture(track, trip + into).between(&now, soft(into / over)) } else { now }
    }
}
pub fn soft(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: &Matrix, b: &Matrix) -> bool { a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-4) }
    #[test]
    fn a_matrix_and_back() {
        for turn in [[0.0, 0.0, 0.0, 1.0], [0.5, -0.5, 0.5, 0.5], [1.0, 0.0, 0.0, 0.0], [0.1, 0.9, -0.3, 0.2], [0.0, 0.0, 1.0, 0.0]] {
            for scale in [[1.0; 3], [2.0, 0.5, 1.5], [-1.0, 1.0, 1.0]] {
                let l = Local { place: [1.0, -2.0, 3.0], turn: unit(turn), scale };
                let m = l.matrix();
                assert!(near(&Local::of(&m).matrix(), &m), "{l:?}");
                assert!(near(&then(&m, &back(&m).unwrap()), &Local::NONE.matrix()));
            }
        }
    }
    fn wave() -> Clip {
        let all: Vec<Local> = (0..31).map(|k| { let a = (k as f32 / 30.0 * std::f32::consts::TAU).sin() * 0.4; Local { turn: [0.0, 0.0, a.sin(), a.cos()], ..Local::NONE } }).collect();
        Clip { title: "Волна".into(), model: "storm_hero_x".into(), a_second: 30.0, again: true, stays: false, fade: 0.25, pictures: 31, tracks: vec![Track::new("Bone_Arm", &all), Track::new("Bone_Still", &[Local::NONE; 31])] }
    }
    #[test]
    fn a_file_and_back() {
        let clip = wave();
        let read = Clip::read(&clip.write()).unwrap();
        assert_eq!((read.pictures, read.again, read.title.as_str(), read.tracks[1].turn.len()), (31, true, "Волна", 1));
        for k in 0..31 { assert!(near(&read.tracks[0].at(k).matrix(), &clip.tracks[0].at(k).matrix())) }
        let bytes = clip.write();
        for n in 0..bytes.len() { assert!(Clip::read(&bytes[..n]).is_err()) }
    }
    #[test]
    fn it_goes_round_without_a_jump() {
        let far = |a: Local, b: Local| 1.0 - (0..4).map(|k| a.turn[k] * b.turn[k]).sum::<f32>().abs();
        let round = Ready::new(wave());
        assert!(round.round);
        // a clip that ends elsewhere than it begins
        let mut other = wave();
        (other.pictures, other.tracks[0].turn) = (20, other.tracks[0].turn[..20].to_vec());
        let other = Ready::new(other);
        assert!(!other.round);
        for ready in [round, other] {
            for k in 0..2000 { assert!(far(ready.at(0, k as f32 / 300.0), ready.at(0, (k + 1) as f32 / 300.0)) < 0.002, "at {k}") }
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
