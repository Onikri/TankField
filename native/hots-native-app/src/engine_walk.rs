//! The hero led from behind or out of his eyes: the mouse turns the head, the keys walk where it looks, one leaps and one runs. The match
//! hears of it what it hears of a player whose right button is held down: go there, and there, and up; the leap and the run are the
//! client's own (play/live.rs, Jump and Run), the game has none.

use crate::egui::{self, viewport::CursorGrab, Color32, Pos2, Rect, Stroke, Vec2, ViewportCommand};
use crate::engine_keys::{self, held};
use crate::engine_view::{Engine, Stage};
use crate::{CameraMode, NativeApp};
use hots_play::play::live::{Command, Target};

#[derive(Debug, Default)]
pub struct Walk {
    /// The hero is led this way now.
    pub leads: bool,
    /// The mouse turns the head; its pointer is away, and what is aimed at stands in the middle of the picture.
    pub mouse: bool,
    /// The user has asked for the pointer (Esc), till the next click into the picture.
    pub free: bool,
    /// The way he goes, in the world, and the loop he was told at last.
    way: Option<([f32; 2], u32)>,
    /// The loop of the picture before.
    at: u32,
    /// The unit that runs.
    runs: Option<u32>,
    /// The left button is down on somebody: he fights and does not walk.
    pub strikes: bool,
}
/// Radians for one step of the mouse, at 100 %.
const TURNS: f32 = 0.0022;
/// How far ahead the place lies he is sent to: far enough not to get there before the next word, near enough not to be led around a wall.
const AHEAD: f32 = 3.0;
/// ... and when the keys are let go: where he is by the time he hears it.
const STOPS: f32 = 0.5;
/// The engine lets the button go by itself when it hears nothing for so many loops (tactics.rs, HELD).
const LET_GO: u32 = 8;
const AGAIN: u32 = 4;

/// Whether the hero is led this way, and whose the mouse is. Before the camera is asked where it looks.
pub fn begin(ui: &egui::Ui, rect: Rect, app: &mut NativeApp) {
    let person = matches!(app.camera, CameraMode::Third | CameraMode::First);
    let window = app.alone.on() && app.alone.busy();
    let held_by_alone = app.alone.on() && !window;
    let Some(engine) = &mut app.engine else { return };
    let context = ui.ctx();
    let window = window || engine.box_of_sand.is_open();
    let leads = person && engine.sandbox && engine.stage == Stage::Running && engine.tactics.unit.is_some();
    if !leads {
        engine.tactics.walk.free = false;
    }
    let (focused, talents) = context.input(|input| (input.focused, held(input, "QuickHeroTalentTreeSelection")));
    let mouse = leads && focused && !window && !talents && !engine.tactics.walk.free && !context.wants_keyboard_input();
    let walk = &mut engine.tactics.walk;
    walk.leads = leads;
    engine_keys::in_person(leads);
    if mouse != walk.mouse {
        walk.mouse = mouse;
        // a trial leaves the pointer to whoever sits at the computer
        if std::env::var_os("TANK_FIELD_AUTOMATION").is_none() {
            if mouse {
                context.send_viewport_cmd(ViewportCommand::CursorPosition(rect.center()));
            }
            context.send_viewport_cmd(ViewportCommand::CursorGrab(if mouse { CursorGrab::Locked } else if held_by_alone && focused { CursorGrab::Confined } else { CursorGrab::None }));
        }
    }
}
/// How far the mouse has turned the head since the picture before: to the right and down.
pub fn turned(ui: &egui::Ui) -> Vec2 {
    let moved = ui.input(|input| input.events.iter().filter_map(|event| if let egui::Event::MouseMoved(by) = event { Some(*by) } else { None }).fold(Vec2::ZERO, |all, by| all + by));
    moved * TURNS * engine_keys::mouse_speed() as f32 / 100.0
}

/// The keys that are held become the way he goes; `yaw`: where the head looks, 0 along +y.
pub fn go_on(ui: &egui::Ui, engine: &mut Engine, yaw: f32, blocked: bool) {
    let writes = blocked || ui.ctx().wants_keyboard_input();
    let (ways, runs, strikes) = ui.input(|input| {
        let is = |name: &str| input.focused && !writes && held(input, name);
        (engine_keys::WAYS.map(is), is(engine_keys::RUN), input.pointer.primary_down())
    });
    let leads = engine.tactics.walk.leads;
    engine.tactics.walk.strikes &= strikes && leads;
    let part = |on: bool| f32::from(u8::from(on));
    let (ahead, aside) = (part(ways[0]) - part(ways[2]), part(ways[3]) - part(ways[1]));
    let (sin, cos) = yaw.sin_cos();
    let way = Vec2::new(aside * cos - ahead * sin, aside * sin + ahead * cos).normalized();
    let goes = leads && way != Vec2::ZERO && !engine.tactics.walk.strikes;

    let seen = engine.seen();
    if seen.at < engine.tactics.walk.at || engine.tactics.walk.way.is_some_and(|(_, told)| seen.at.wrapping_sub(told) > LET_GO) {
        // the match was taken back, or the engine heard nothing for too long: it knows of no button that is down, and of nobody who runs
        engine.tactics.walk.way = None;
        if let Some(unit) = engine.tactics.walk.runs.take() {
            engine.send(Command::Run { unit, on: false });
        }
    }
    engine.tactics.walk.at = seen.at;
    let runner = engine.tactics.unit.map(|(tag, _)| tag).filter(|_| goes && runs);
    if runner != engine.tactics.walk.runs {
        for (unit, on) in [(engine.tactics.walk.runs, false), (runner, true)] {
            if let Some(unit) = unit {
                engine.send(Command::Run { unit, on });
            }
        }
        engine.tactics.walk.runs = runner;
    }

    let player = engine.tactics.player;
    let unit = engine.tactics.unit.and_then(|(tag, _)| seen.units.iter().find(|unit| unit.tag == tag));
    let to = |way: [f32; 2], far: f32| unit.map(|unit| [unit.at[0] + way[0] * far, unit.at[1] + way[1] * far, unit.height]);
    match (goes, engine.tactics.walk.way) {
        (true, None) => {
            let Some(at) = to(way.into(), AHEAD) else { return };
            let order = Command::Order { units: crate::engine_ui::who(engine, false), ability: String::new(), index: 0, target: Target::Place(at), queued: false };
            engine.tactics.order(&order, "keys");
            engine.send(order);
            engine.send(Command::Held { player, at: Some(at) });
            engine.tactics.walk.way = Some((way.into(), seen.at));
        }
        (true, Some((was, told))) => {
            let turned = Vec2::from(was).dot(way) < 0.9998; // a degree
            if (turned && seen.at != told) || seen.at.wrapping_sub(told) >= AGAIN {
                let Some(at) = to(way.into(), AHEAD) else { return };
                engine.send(Command::Held { player, at: Some(at) });
                engine.tactics.walk.way = Some((way.into(), seen.at));
            }
        }
        (false, Some((was, _))) => {
            if let Some(at) = to(was, STOPS).filter(|_| !engine.tactics.walk.strikes) {
                engine.send(Command::Held { player, at: Some(at) });
            }
            engine.send(Command::Held { player, at: None });
            engine.tactics.walk.way = None;
        }
        (false, None) => {}
    }
}
pub fn leap(engine: &mut Engine) {
    if let Some((unit, _)) = engine.tactics.unit.filter(|_| engine.tactics.walk.leads) {
        engine.send(Command::Jump(unit));
    }
}
/// What is aimed at.
pub fn cross(painter: &egui::Painter, at: Pos2) {
    for (wide, color) in [(3.5, Color32::from_black_alpha(150)), (1.5, Color32::from_white_alpha(230))] {
        for way in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            painter.line_segment([at + way * 5.0, at + way * 11.0], Stroke::new(wide, color));
        }
        painter.circle_filled(at, wide * 0.6, color);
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
