//! The delay of a network: what the player orders reaches the engine so many loops later. The loops are the match's, so it is the same delay at
//! every speed. The picture shows a loop, the order is given at it, and it is done at the beginning of that loop + the delay.
use super::course;
use super::LOOPS;
use crate::egui::{self, Pos2, RichText};
use crate::engine_view::Engine;
use crate::ui::kit;
use crate::NativeApp;
use hots_play::play::live::{line, Command};

#[derive(Default)]
pub struct Delay {
    pub open: bool,
    pub loops: u32,
    /// The last orders: given at, done at.
    last: Vec<(u32, u32, String)>,
}
impl Delay {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "open": self.open, "loops": self.loops, "last": self.last })
    }
}

/// None: it comes later.
pub fn on_its_way(engine: &mut Engine, command: Command) -> Option<Command> {
    let loops = engine.lessons.delay.loops;
    if loops == 0 || !matches!(command, Command::Order { .. } | Command::Press { .. } | Command::Held { .. }) {
        return Some(command);
    }
    let at = engine.seen().at;
    let line = line(&command);
    let last = &mut engine.lessons.delay.last;
    last.push((at, at + loops, line.clone()));
    if last.len() > 8 {
        last.remove(0);
    }
    course::at(engine, at + loops, line);
    None
}
fn milliseconds(loops: u32) -> f32 {
    loops as f32 / LOOPS * 1000.0
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.lessons.delay.open) else { return };
    let mut open = true;
    kit::window(egui_phosphor::regular::WIFI_HIGH, "Задержка сети", "lesson delay").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        let loops = &mut engine.lessons.delay.loops;
        ui.spacing_mut().slider_width = 240.0;
        ui.add(egui::Slider::new(loops, 0..=16).show_value(false));
        let text = if *loops == 0 { "Нет".to_owned() } else { format!("Приказы доходят через {:.0} мс, тактов: {loops}", milliseconds(*loops)) };
        ui.label(RichText::new(text).size(13.5).color(p.text));
    });
    engine.lessons.delay.open = open;
}
/// delay [<loops>]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.delay.open ^= true,
        [loops] => engine.lessons.delay.loops = loops.parse().map_err(|_| "loops")?,
        _ => return Err("delay <loops>".to_owned()),
    }
    Ok(())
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
