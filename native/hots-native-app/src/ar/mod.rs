//! Holograms over the match: what one draws oneself (draw.rs, figure.rs) and what the analysis knows of this very moment (fight.rs, with its
//! panel in panel.rs). The engine draws them into its own picture (hots_play::play::ar), on its ground, behind its heroes; here they are put
//! together once a picture. The words are the client's: the engine tells where their places are in just the picture that is shown.
mod flat;
pub mod meter;
pub mod choices;
pub mod draw;
pub mod fight;
pub mod figure;
pub mod hide;
pub mod land;
pub mod moment;
pub mod panel;
pub mod strip;

use crate::egui::{self, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};
use crate::engine_view::Engine;
use crate::theme;
use hots_play::play::ar::{self, Form, Ground, Look, Place, Scene, Shape};
use hots_play::play::surface::camera::Pose;
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
struct Word {
    place: Place,
    text: String,
    color: Color32,
    size: f32,
    /// On a dark plate; else it stands free.
    plate: bool,
    shown: f32,
    /// Who says more gets the place, the others go aside: 0 first.
    rank: u8,
    /// A row of these stands there in the place of the text, `size` high.
    buttons: Vec<crate::cooldowns::Shown>,
}
/// What one picture gets.
#[derive(Default)]
pub struct Layer {
    pub shapes: Vec<Shape>,
    words: Vec<Word>,
    /// Of the words that come now.
    pub rank: u8,
}
impl Layer {
    pub fn word(&mut self, place: Place, text: &str, color: Color32, size: f32, plate: bool, shown: f32) {
        if shown > 0.03 && !text.is_empty() {
            self.words.push(Word { place, text: text.to_owned(), color, size, plate, shown, rank: self.rank, buttons: Vec::new() });
        }
    }
    pub fn buttons(&mut self, place: Place, buttons: Vec<crate::cooldowns::Shown>, size: f32) {
        self.words.push(Word { place, text: String::new(), color: Color32::WHITE, size, plate: false, shown: 1.0, rank: self.rank, buttons });
    }
}
/// How the picture that is shown lies on the screen, and what is seen in it.
pub struct View {
    /// The whole picture; it may reach out of `shown`.
    pub whole: Rect,
    pub shown: Rect,
    size: Vec2,
    pose: Pose,
    look: Option<Look>,
    ground: Option<Arc<Ground>>,
    /// Which way the camera is turned.
    pub yaw: f32,
    /// How far the game's portraits reach down, in points.
    pub below: f32,
}
impl View {
    pub fn ground_at(&self, at: Pos2) -> Option<[f32; 2]> {

        let part = (at - self.whole.min) / self.whole.size();
        let (eye, way) = match self.look {
            Some(l) => (l.eye,l.way([part.x*l.size[0],part.y*l.size[1]])),
            None => (self.pose.eye, flat::ray(self.pose,part)),
        };
        let hit = if let Some(g) = &self.ground { g.meets(eye,way)? } else {
            if way[2] >= -0.0001 { return None }
            let t = (self.pose.at[2]-eye[2])/way[2];
            [eye[0]+t*way[0],eye[1]+t*way[1],self.pose.at[2]]
        };
        Some([hit[0], hit[1]])
    }
    pub fn at(&self, place: [f32; 2]) -> Option<Pos2> {
        self.pixel([place[0],place[1],self.ground.as_ref().map_or(self.pose.at[2],|g|g.at(place))])
    }
    fn pixel(&self, point:[f32;3]) -> Option<Pos2> {
        let Some(l) = self.look else {
            let [x,y]=project(&self.pose,point)?;
            return Some(self.whole.min+Vec2::new(x,y)*self.whole.size())
        };
        let [x,y]=l.pixel(point)?;
        Some(self.on_screen([x, y]))
    }
    fn on_screen(&self, pixel: [f32; 2]) -> Pos2 {
        self.whole.min + Vec2::new(pixel[0], pixel[1]) / self.size * self.whole.size()
    }
    /// The place of the ground in the middle of the picture.
    pub fn middle(&self) -> Option<[f32; 2]> {
        self.ground_at(self.shown.center())
    }
    /// A step over the ground towards the eye: words stand there, under the feet and not behind the head.
    pub fn nearer(&self, step: f32) -> [f32; 2] {
        let (sin, cos) = self.yaw.sin_cos();
        [sin * step, -cos * step]
    }
}

#[derive(Default)]
pub struct Ar {
    meter: meter::Meter,
    flat: bool,
    using_flat: bool,
    diagnostic_state: Option<(bool,bool,bool,bool,bool)>,
    pub fight: fight::Overlay,
    pub hidden: hide::Hidden,
    pub moment: moment::Moment,
    pub strip: strip::Strip,
    /// The scenes on their way through the engine, with their words.
    sent: VecDeque<(Arc<Scene>, Arc<Vec<Word>>)>,
}
impl Ar {
    pub fn toggle_meter(&mut self){ self.meter.request=true; }
    pub fn reset_meter(&mut self){ self.meter=Default::default();drop(hots_play::play::combat::meter(false)); }
    pub fn report(&self) -> serde_json::Value {
        let last = self.sent.back();
        let drawn = ar::DRAWN.each_ref().map(|number| number.load(std::sync::atomic::Ordering::Relaxed));
        serde_json::json!({
            "meter":self.meter.report(), "flat": self.using_flat, "shapes": last.map(|(scene, _)| scene.shapes.len()), "words": last.map(|(_, words)| words.iter().map(|word| word.text.clone()).collect::<Vec<_>>()), "ground": ar::ground().is_some(),
            "pictures": drawn[0], "ms": drawn[1] as f64 / drawn[0].max(1) as f64 * 1e-6, "error": ar::ERROR.lock().unwrap_or_else(|e| e.into_inner()).clone(), "fight": self.fight.report(), "hidden": self.hidden.report(), "moment": self.moment.report(),
        })
    }
}

pub fn ring_at(at: Place, radius: f32) -> Form {
    Form::Ring { at, radius, from: 0.0, sweep: std::f32::consts::TAU }
}
/// The place in the picture, 0 to 1 across and down, by the camera alone.
pub fn project(pose: &Pose, point: [f32; 3]) -> Option<[f32; 2]> {
    let (sin, cos) = pose.view().yaw.sin_cos();
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let one = |a: [f32; 3]| a.map(|x| x / dot(a, a).sqrt().max(1e-6));
    let ahead = one(std::array::from_fn(|k| pose.at[k] - pose.eye[k]));
    let across = [cos, sin, 0.0];
    let up = one([across[1] * ahead[2] - across[2] * ahead[1], across[2] * ahead[0] - across[0] * ahead[2], across[0] * ahead[1] - across[1] * ahead[0]]);
    let from: [f32; 3] = std::array::from_fn(|k| point[k] - pose.eye[k]);
    let (far, tall) = (dot(from, ahead), (pose.fov * 0.5).tan());
    (far > pose.near.max(0.01)).then(|| [0.5 + dot(from, across) / (far * tall * pose.aspect) / 2.0, 0.5 - dot(from, up) / (far * tall) / 2.0])
}

/// Over the engine's picture, which lies at `whole` with `size` pixels. True: the pointer is taken, the world does not hear of it.
pub fn in_the_picture(ui: &mut egui::Ui, response: &egui::Response, engine: &mut Engine, whole: Rect, size: Vec2) -> bool {
    let told = engine.holograms();
    let view = View {
        whole,
        shown: response.rect,
        size,
        pose: engine.shared.talk.cameras().shown,
        look: told.look,
        ground: ar::ground(),
        yaw: engine.shared.talk.cameras().shown.view().yaw,
        below: (engine.shared.talk.layout().portraits / size.y * whole.height() - (response.rect.top() - whole.top())).max(0.0),
    };
    overhead(ui,engine,&view);
    let grouped = meter::in_the_picture(ui, response, engine, &view);
    // the engine draws its minimap into the picture itself
    let map = engine.shared.talk.layout().map.filter(|map| map.apart.is_none()).map(|map| Rect::from_two_pos(view.on_screen([map.place[0], map.place[1]]), view.on_screen([map.place[2], map.place[3]])));
    let fallback = engine.ar.flat || told.look.is_none() || ar::ERROR.lock().unwrap_or_else(|e|e.into_inner()).is_some();
    engine.ar.using_flat = fallback;
    let active = engine.lessons.marks.is_on();
    let state = (active, fallback, engine.ar.flat, view.look.is_some(), view.ground.is_some());
    if engine.ar.diagnostic_state != Some(state) && (active || engine.ar.diagnostic_state.is_some_and(|s|s.0)) {
        engine.ar.diagnostic_state = Some(state);
        crate::diagnostics::event(&format!("drawing active={active} 2d={fallback} forced={} camera={} terrain={} size={:.0}x{:.0} scale={:.2}",state.2,state.3,state.4,size.x,size.y,ui.ctx().pixels_per_point()));
        if let Some(e)=ar::ERROR.lock().unwrap_or_else(|e|e.into_inner()).as_ref(){
            crate::diagnostics::failure(std::panic::Location::caller(),"Direct3D drawing",e);
        }
    }
    if let Some(scene) = told.scene.as_ref().filter(|_| !fallback) {
        let sent = &mut engine.ar.sent;
        if let Some(k) = sent.iter().position(|(one, _)| Arc::ptr_eq(one, scene)) {
            sent.drain(..k);
            words(ui, &view, &sent[0].1, &told.marks, map);
        }
    }
    let units: figure::Units = engine.seen().units.iter().filter(|unit| unit.alive).map(|unit| (unit.tag, unit.at)).collect();
    let mut layer = Layer::default();
    hide::in_the_picture(engine, &view, &mut layer);
    meter::rings(engine, &mut layer);
    fight::in_the_picture(ui, engine, &view, &units, &mut layer);
    choices::in_the_picture(ui, engine, &view, &units, &mut layer);
    layer.rank = 0; // what one writes oneself stays where it is
    let taken = moment::in_the_picture(ui, response, engine, &view, map, &mut layer) | draw::in_the_picture(ui, response, engine, &view, &units, &mut layer) | grouped;
    // the picture that is shown now stays, and so do its words
    if engine.lessons.choice.holds_the_picture() {
        return taken;
    }
    ar::learn_the_ground(engine.lessons.marks.is_on() || moment::is_on(engine) || !layer.shapes.is_empty() || !layer.words.is_empty());
    if fallback {
        flat::paint(ui,&view,&units,&layer,map);
        layer = Layer::default();
    }
    let scene = Scene { shapes: layer.shapes, marks: layer.words.iter().map(|word| word.place).collect() };
    let sent = &mut engine.ar.sent;
    if sent.back().is_none_or(|(last, words)| **last != scene || **words != layer.words) {
        let scene = Arc::new(scene);
        ar::show(Some(scene.clone()));
        sent.push_back((scene, Arc::new(layer.words)));
        // a few pictures are on their way at most; more there are only when the engine draws none
        if sent.len() > 12 {
            sent.pop_front();
        }
    }
    taken
}

/// `map`: where no word goes.
fn words(ui: &egui::Ui, view: &View, words: &[Word], places: &[Option<[f32; 2]>], map: Option<Rect>) {
    let painter = ui.painter().with_clip_rect(view.shown);
    let mut order: Vec<(&Word, &Option<[f32; 2]>)> = words.iter().zip(places).collect();
    order.sort_by_key(|(word, _)| word.rank);
    let mut taken: Vec<Rect> = map.into_iter().collect();
    for (word, place) in order {
        let Some(at) = place.map(|pixel| view.on_screen(pixel)).filter(|at| view.shown.expand(60.0).contains(*at)) else { continue };
        let font = FontId::new(word.size, theme::semibold());
        let faded = |color: Color32| color.gamma_multiply(word.shown.clamp(0.0, 1.0));
        let galley = |color: Color32| {
            let mut job = egui::text::LayoutJob::simple(word.text.clone(), font.clone(), color, 300.0);
            job.halign = egui::Align::Center;
            painter.layout_job(job)
        };
        let text = galley(faded(Color32::WHITE));
        let size = if word.buttons.is_empty() { text.size() } else { Vec2::new(crate::cooldowns::width(word.buttons.len(), word.size), word.size) };
        // the nearest free place over or under its own; one that finds none is left out
        let own = Rect::from_center_size(at, size + Vec2::new(16.0, 7.0));
        let free = |off: f32| Some(own.translate(Vec2::new(0.0, off))).filter(|rect| !taken.iter().any(|other| other.expand(1.0).intersects(*rect)));
        let step = own.height() / 2.0 + 2.0;
        let Some(plate) = [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, 5.0].into_iter().find_map(|k| free(k * step)) else { continue };
        if word.shown > 0.4 {
            taken.push(plate);
        }
        if !word.buttons.is_empty() {
            crate::cooldowns::paint(&painter, &word.buttons, (plate.center() - size / 2.0).round(), word.size, word.shown);
            continue;
        }
        let from = plate.center() - Vec2::new(0.0, size.y / 2.0); // the lines are centred on this one
        if word.plate {
            painter.rect(plate, 6.0, faded(Color32::from_rgba_unmultiplied(8, 12, 20, 190)), Stroke::new(1.0_f32, faded(word.color.gamma_multiply(0.75))), StrokeKind::Inside);
        } else {
            let shadow = galley(faded(Color32::from_black_alpha(210)));
            for off in [Vec2::new(1.5, 1.5), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0)] {
                painter.galley(from + off, shadow.clone(), Color32::BLACK);
            }
        }
        painter.galley(from, text, Color32::WHITE);
    }
}

/// `engine ar ...` of TANK_FIELD_AUTOMATION: see fight::automation.
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if let ["hide", who @ ..] = &words[..] {
        return hide::automation(&mut engine.ar.hidden, who);
    }
    if let ["meter", what @ ..] = &words[..] {
        return meter::automation(engine, what);
    }
    fight::automation(engine, &words)
}
// The original status panel has fixed pixel sizes even at strategic zoom.
fn overhead(ui: &egui::Ui, engine: &mut Engine, v: &View) {
    let pose = v.pose.view();
    let span = 2. * pose.distance * (v.pose.fov * 0.5).tan();
    let compact = pose.pitch > 1.56 && span > 38.;
    if engine.map.compact != compact {
        engine.map.compact = compact;
        engine.send_panels();
    }
    if !compact || !engine.map.status_visible() {
        return;
    }
    let seen = engine.seen();
    let painter = ui.painter().with_clip_rect(v.shown);
    let scale = (v.whole.height() / span).clamp(2., 13.);
    for u in seen.units.iter().filter(|u| u.alive && u.in_play) {
        let Some(kind) = seen.kinds.get(&u.kind) else {
            continue;
        };
        let eye = kind == "XelNagaWatchTower";
        let hero = (1..=10).contains(&u.player)
            && (seen.heroes[u.player as usize] == u.tag
                || kind.starts_with("Hero") && engine.tactics.hero_of(Some(kind)).is_some());
        if !eye && !hero || hero && engine.ar.hidden.hero(u.player) {
            continue;
        }
        let Some(at) = v.at(u.at).filter(|p| v.shown.contains(*p)) else {
            continue;
        };
        let color = match u.player {
            1..=5 | 11 => fight::side(1),
            6..=10 | 12 => fight::side(2),
            _ => Color32::LIGHT_GRAY,
        };
        if eye {
            painter.circle_filled(at, 6., Color32::from_black_alpha(185));
            painter.circle_stroke(at, 5., Stroke::new(1.5, color));
            painter.circle_filled(at, 2., color);
        } else if u.life_max > 0. {
            let r = Rect::from_center_size(
                at - Vec2::new(0., scale * 1.6 + 5.),
                Vec2::new((scale * 4.).max(17.), 3.),
            );
            painter.rect_filled(r.expand(1.), 1., Color32::from_black_alpha(205));
            painter.rect_filled(
                r.with_max_x(r.left() + r.width() * (u.life / u.life_max).clamp(0., 1.)),
                1.,
                color,
            );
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
