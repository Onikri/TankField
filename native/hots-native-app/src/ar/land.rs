//! The layers beside the fights: where the waves of every lane meet, which way that place moves and who holds it at his towers; what experience
//! lies on the ground, who took it and what a side has left on a lane; when a camp is there again; and what every hero can press now. All but the
//! last come from the match's analysis (native/replay-analytics, land.rs) and are known ahead, as the match is.
use super::figure::{far, rgba, told, COLORS};
use super::fight::{fading, letter_side, side, since, Hero, Known};
use super::{ring_at, Layer, View};
use crate::egui::Color32;
use crate::engine_view::Engine;
use hots_play::play::ar::{Form, Pattern, Place, Shape};
use replay_analytics::land::{Camp, Land};

/// The pace is that of the last so many seconds.
pub const PACE: usize = 12;
/// Slower than this, in cells a second, the place stands.
pub const STILL: f32 = 0.08;
/// Experience is summed up over the last minute.
pub const LATELY: f32 = 60.0 * 16.0;
const FROST: Color32 = Color32::from_rgb(120, 220, 255);
const GOLD: Color32 = COLORS[2].0;

pub fn clock(seconds: f32) -> String {
    let seconds = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
/// The camp's kind in words, as the script names it.
pub fn kind(camp: &Camp) -> &'static str {
    match camp.kind.as_str() {
        "Siege Camp" => "Осадный лагерь",
        "Bruiser Camp" => "Силовой лагерь",
        "Boss Camp" => "Босс",
        "Support Camp" | "Recon Camp" => "Лагерь поддержки",
        _ => "Лагерь",
    }
}
/// What goes on with the wave of a lane at this moment.
pub struct Wave {
    pub at: [f32; 2],
    /// Which side it goes to and how fast, in cells a second; 0: it stands.
    pub to: u8,
    pub pace: f32,
    /// Whose towers it stands at and since when; what the other side has left there meanwhile.
    pub frozen: Option<(u8, f32, f32)>,
    /// Seconds till it comes into the reach of the next tower on its way.
    pub tower: Option<f32>,
}
pub fn wave(known: &Known, land: &Land, lane: usize, now: f32) -> Option<Wave> {
    let at = land.meets(lane, now)?;
    let pace = land.pace(lane, now, PACE).unwrap_or(0.0);
    let to = if pace.abs() < STILL { 0 } else if pace > 0.0 { 2 } else { 1 };
    let frozen = land.frozen(lane as u8, now).map(|held| (held.team, (now - held.from as f32) / 16.0, land.experience(3 - held.team, Some(held.lane), held.from as f32, now)[1]));
    let tower = (to != 0).then(|| {
        let own = known.holo.towers.iter().filter(|tower| tower.team == to && tower.reach > 0.0 && (tower.came as f32..tower.gone as f32).contains(&now));
        let left = own.map(|tower| far(tower.at, at) - tower.reach).filter(|left| *left < 45.0).min_by(f32::total_cmp)?;
        (left > 0.0).then(|| left / pace.abs())
    }).flatten();
    Some(Wave { at, to, pace: pace.abs(), frozen, tower })
}
impl Wave {
    pub fn words(&self) -> String {
        let to = |team: u8| if team == 1 { "к синим" } else { "к красным" };
        match self.frozen {
            Some((team, since, lost)) => {
                let (held, others) = if team == 1 { ("синие", "Красные") } else { ("красные", "Синие") };
                let cost = if lost >= 1.0 { format!("\n{others} потеряли {lost:.0} опыта") } else { String::new() };
                format!("Волну держат {held} · {}{cost}", clock(since.floor()))
            }
            None if self.to == 0 => "Волны стоят".to_owned(),
            None => format!("Волна идёт {} · {} кл/с{}", to(self.to), told(self.pace), self.tower.filter(|left| *left < 90.0).map_or(String::new(), |left| format!("\nУ башни через {left:.0} с"))),
        }
    }
    /// The same in as few words as a map has room for.
    pub fn brief(&self) -> String {
        match self.frozen {
            Some((team, since, lost)) => format!("держат {} {}{}", if team == 1 { "синие" } else { "красные" }, clock(since.floor()), if lost >= 1.0 { format!("\n−{lost:.0} опыта") } else { String::new() }),
            None if self.to == 0 => "стоит".to_owned(),
            None => format!("{} {} кл/с", if self.to == 1 { "к синим" } else { "к красным" }, told(self.pace)),
        }
    }
    pub fn color(&self) -> Color32 {
        match (self.frozen, self.to) {
            (Some(_), _) => FROST,
            (None, 0) => Color32::from_rgb(214, 226, 244),
            // it is the other side's that goes there
            (None, to) => side(3 - to),
        }
    }
}

pub fn waves(known: &Known, land: &Land, view: &View, now: f32, middle: Option<[f32; 2]>, layer: &mut Layer) {
    for lane in 0..land.lanes.len() {
        let Some(wave) = wave(known, land, lane, now) else { continue };
        if middle.is_some_and(|middle| far(middle, wave.at) > 34.0) {
            continue;
        }
        let color = wave.color();
        let ring = Shape::new(ring_at(Place::ground(wave.at), 1.5), rgba(color)).fill(0.16, if wave.frozen.is_some() { Pattern::Hatch } else { Pattern::None });
        layer.shapes.push(if wave.frozen.is_some() { ring.dashes(0.5, 0.3, 0.0).width(0.13).glow(1.2) } else { ring.width(0.09) });
        if wave.to != 0 && wave.frozen.is_none() {
            // the way of the last seconds, drawn on: where the waves will meet in five seconds if nothing comes between
            if let Some(last) = land.meets(lane, now - PACE as f32 * 16.0) {
                let long = far(last, wave.at);
                if long > 0.5 {
                    let ahead = (wave.pace * 5.0).clamp(1.5, 7.0) + 1.6;
                    let way = [(wave.at[0] - last[0]) / long, (wave.at[1] - last[1]) / long];
                    let on = |step: f32| Place::ground([wave.at[0] + way[0] * step, wave.at[1] + way[1] * step]);
                    layer.shapes.push(Shape::new(Form::Way { points: vec![on(1.6), on(ahead)], head: 0.8 }, rgba(color)).dashes(0.6, 0.3, 2.0).width(0.14).glow(1.0));
                }
            }
        }
        let off = view.nearer(2.4);
        layer.word(Place::ground([wave.at[0] + off[0], wave.at[1] + off[1]]), &wave.words(), color, 12.5, true, 1.0);
    }
}

pub fn experience(land: &Land, view: &View, now: f32, middle: Option<[f32; 2]>, hero: &impl Fn(u8) -> Option<[f32; 2]>, layer: &mut Layer) {
    let near = |at: [f32; 2]| middle.is_none_or(|middle| far(middle, at) < 34.0);
    for orb in land.orbs.iter().filter(|orb| orb.at as f32 <= now && now < orb.until as f32 + 5.0 * 16.0 && near(orb.place)) {
        let color = side(orb.team);
        if now < orb.until as f32 {
            // it lies there: what is left of its time
            let part = ((orb.until as f32 - now) / (orb.until - orb.at).max(1) as f32).clamp(0.0, 1.0);
            let time = if orb.by == 0 { part * std::f32::consts::TAU } else { std::f32::consts::TAU };
            layer.shapes.push(Shape::new(Form::Ring { at: Place::ground(orb.place), radius: 0.55, from: 0.0, sweep: time }, rgba(color)).fill(0.3, Pattern::None).width(0.08));
            layer.word(Place::over(orb.place, 0.7), &format!("{:.0}", orb.xp), color, 10.5, false, 0.9);
        } else if orb.by == 0 {
            let shown = fading(since(orb.until, now), 0.0, 5.0);
            layer.shapes.push(Shape::new(Form::Cross { at: Place::ground(orb.place), radius: 0.4 }, rgba(color)).width(0.1).shown(shown));
            layer.word(Place::over(orb.place, 0.8), &format!("−{:.0} опыта", orb.xp), color, 11.0, false, shown);
        } else if let Some(at) = hero(orb.by) {
            // it goes up from who has it now
            let age = since(orb.until, now);
            let shown = fading(age, 0.0, 1.6);
            layer.word(Place::over(at, 2.4 + age * 0.8), &format!("+{:.0}", orb.xp), color, 11.5, false, shown);
        }
    }
    // what each side has had of this lane in the last minute, beside the waves
    for lane in 0..land.lanes.len() {
        let Some(at) = land.meets(lane, now).filter(|at| near(*at)) else { continue };
        for (team, step) in [(1u8, 4.4), (2, 5.7)] {
            let [taken, left] = land.experience(team, Some(lane as u8), now - LATELY, now);
            if taken + left <= 0.0 {
                continue;
            }
            let off = view.nearer(step);
            let text = format!("{} за минуту: {taken:.0} опыта{}", letter_side(team), if left > 0.0 { format!(", потеряно {left:.0} ({:.0} %)", 100.0 * left / (taken + left)) } else { String::new() });
            layer.word(Place::ground([at[0] + off[0], at[1] + off[1]]), &text, side(team), 11.5, true, 0.95);
        }
    }
}

pub fn camps(land: &Land, view: &View, now: f32, middle: Option<[f32; 2]>, layer: &mut Layer) {
    for camp in land.camps.iter().filter(|camp| middle.is_none_or(|middle| far(middle, camp.place) < 34.0)) {
        let last = camp.last(now);
        let place = Place::ground(camp.place);
        let off = view.nearer(3.4);
        let at = Place::ground([camp.place[0] + off[0], camp.place[1] + off[1]]);
        if camp.stands(now) {
            layer.shapes.push(Shape::new(ring_at(place, 2.6), rgba(GOLD)).dashes(0.8, 0.4, 0.4).width(0.1));
            layer.word(at, &format!("{} · можно брать", kind(camp)), GOLD, 12.0, true, 0.95);
        } else if let Some(left) = camp.comes(now) {
            let color = last.map_or(Color32::from_gray(200), |last| side(last.1));
            let whole = last.map_or(left, |last| now + left - last.0 as f32).max(1.0);
            let part = (1.0 - left / whole).clamp(0.02, 1.0);
            layer.shapes.push(Shape::new(ring_at(place, 2.6), rgba(Color32::from_gray(150))).width(0.05).glow(0.2).shown(0.6));
            layer.shapes.push(Shape::new(Form::Ring { at: place, radius: 2.6, from: std::f32::consts::FRAC_PI_2, sweep: part * std::f32::consts::TAU }, rgba(color)).width(0.16).glow(1.0));
            layer.word(at, &format!("{} · через {}", kind(camp), clock(left / 16.0)), color, 12.0, true, 0.95);
        } else if let Some(last) = last.filter(|last| since(last.0, now) < 8.0) {
            layer.word(at, &format!("{} · взяли {}", kind(camp), if last.1 == 1 { "синие" } else { "красные" }), side(last.1), 12.0, true, 0.9);
        }
    }
}

/// Below the heroes in the picture what they can press now.
pub(super) fn buttons(engine: &Engine, view: &View, heroes: &[&Hero], layer: &mut Layer) {
    for one in heroes {
        let all = crate::cooldowns::of(engine, one.player);
        if !all.is_empty() {
            let off = view.nearer(one.body + 2.0);
            layer.buttons(Place { at: [off[0], off[1], 0.1], unit: one.tag }, all, 20.0);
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
