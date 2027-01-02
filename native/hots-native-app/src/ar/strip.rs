//! What the analysis knows of the whole match, as marks on the way through it: the fights below the track in the winner's color, above it who fell,
//! under them the camps that were taken and the events of the map. The pointer over a mark says what it is; the right button says which are shown.
use super::fight::Known;
use super::land;
use crate::egui::{self, Align2, FontId, Pos2, Rect, Stroke};
use crate::engine_view::Engine;
use crate::ui::kit;
use egui_phosphor::regular as icons;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fights,
    Falls,
    Camps,
    Goals,
    Freezes,
}
const KINDS: [(Kind, &str, &str); 5] = [
    (Kind::Fights, icons::SWORD, "Бои"),
    (Kind::Falls, icons::SKULL, "Смерти"),
    (Kind::Camps, icons::TENT, "Взятые лагеря"),
    (Kind::Goals, icons::FLAG, "События карты"),
    (Kind::Freezes, icons::WAVES, "Удержание волны"),
];
pub struct Strip {
    on: [bool; KINDS.len()],
}
impl Default for Strip {
    fn default() -> Self {
        Self { on: KINDS.map(|kind| kind.0 != Kind::Freezes) }
    }
}
struct Mark {
    kind: Kind,
    from: u32,
    until: u32,
    /// Whose: 1, 2; 0 nobody's.
    side: u8,
    says: String,
}
fn marks(known: &Known, names: &[String; 11], every: bool) -> Vec<Mark> {
    let holo = &known.holo;
    let whose = |side: u8| if side == 1 { "Синие" } else { "Красные" };
    let mut out = Vec::new();
    for bout in &holo.bouts {
        if bout.large || every {
            let word = match bout.winner {
                1 => "выиграли синие",
                2 => "выиграли красные",
                _ => "поровну",
            };
            out.push(Mark { kind: Kind::Fights, from: bout.from, until: bout.until, side: bout.winner, says: format!("Бой {}:{}, {word}", bout.deaths[1], bout.deaths[0]) });
        }
        for fall in &bout.falls {
            let name = names.get(usize::from(fall.whom)).map_or("", String::as_str);
            out.push(Mark { kind: Kind::Falls, from: fall.at, until: fall.at, side: if fall.whom <= 5 { 1 } else { 2 }, says: format!("Смерть: {name}") });
        }
    }
    if let Some(land) = &holo.land {
        for camp in &land.camps {
            out.extend(camp.taken.iter().map(|(at, side)| Mark { kind: Kind::Camps, from: *at, until: *at, side: *side, says: format!("{}: {}", land::kind(camp), whose(*side).to_lowercase()) }));
        }
        out.extend(land.freezes.iter().map(|freeze| {
            let lane = land.lanes.get(usize::from(freeze.lane)).map_or("Линия", |lane| lane.name.as_str());
            Mark { kind: Kind::Freezes, from: freeze.from, until: freeze.until, side: freeze.team, says: format!("{lane}: {} держат волну, соперник теряет {:.0} опыта", whose(freeze.team).to_lowercase(), freeze.lost) }
        }));
    }
    out.extend(known.report.objectives.iter().map(|goal| Mark { kind: Kind::Goals, from: goal.0, until: goal.0, side: 0, says: "Событие карты".to_owned() }));
    out
}
fn all(engine: &Engine) -> Vec<Mark> {
    let Some(known) = engine.ar.fight.known.as_ref().filter(|_| engine.lessons.match_.recording) else { return Vec::new() };
    let on = &engine.ar.strip.on;
    let mut all = marks(known, &engine.lessons.match_.names, engine.ar.fight.wishes.all);
    all.retain(|mark| on[KINDS.iter().position(|kind| kind.0 == mark.kind).unwrap_or(0)]);
    all
}
fn x(engine: &Engine, track: Rect, at: u32) -> f32 {
    track.left() + track.width() * (at as f32 / engine.loops.max(1) as f32).min(1.0)
}
pub fn on_the_way(ui: &egui::Ui, engine: &Engine, track: Rect) {
    let p = kit::pal(ui);
    let color = |side: u8| match side {
        1 => p.team_blue,
        2 => p.team_red,
        _ => p.text_secondary,
    };
    let painter = ui.painter();
    // signs in one row do not lie upon each other: the later one steps aside a little
    let mut row = f32::MIN;
    let mut all = all(engine);
    all.sort_by_key(|mark| mark.from);
    for mark in &all {
        let (from, until) = (x(engine, track, mark.from), x(engine, track, mark.until));
        let bar = |below: f32, high: f32| Rect::from_min_max(Pos2::new(from, track.bottom() + below), Pos2::new(until.max(from + 3.0), track.bottom() + below + high));
        match mark.kind {
            Kind::Fights => {
                painter.rect_filled(bar(1.5, 3.0), 1.5, color(mark.side));
            }
            Kind::Freezes => {
                painter.rect_filled(bar(5.5, 1.5), 0.0, color(mark.side).gamma_multiply(0.7));
            }
            Kind::Falls => {
                painter.line_segment([Pos2::new(from, track.top() - 7.0), Pos2::new(from, track.top() - 2.0)], Stroke::new(2.0_f32, color(mark.side)));
            }
            Kind::Camps | Kind::Goals => {
                let at = from.max(row + 11.0);
                row = at;
                let (icon, color) = if mark.kind == Kind::Camps { (icons::TENT, color(mark.side)) } else { (icons::FLAG, p.gold) };
                painter.text(Pos2::new(at, track.bottom() + 13.0), Align2::CENTER_CENTER, icon, FontId::proportional(11.0), color);
            }
        }
    }
}
/// What is marked near this place of the track, each on a line.
pub fn near(engine: &Engine, track: Rect, at: f32) -> Vec<String> {
    let mut near: Vec<Mark> = all(engine).into_iter().filter(|mark| (x(engine, track, mark.from) - 5.0..=x(engine, track, mark.until) + 5.0).contains(&at)).collect();
    // what is no longer than a moment first
    near.sort_by_key(|mark| (mark.until - mark.from, mark.from));
    near.into_iter().take(5).map(|mark| if mark.until == mark.from { format!("{}  {}", crate::engine_lessons::time(engine, mark.from), mark.says) } else { mark.says }).collect()
}
/// Which marks there are: the menu of the right button on the track.
pub fn menu(response: &egui::Response, engine: &mut Engine) {
    if engine.ar.fight.known.is_none() {
        return;
    }
    egui::Popup::context_menu(response).width(240.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        kit::menu_heading(ui, "Метки на полосе времени");
        for (k, (_, icon, name)) in KINDS.iter().enumerate() {
            kit::switch_row(ui, icon, name, &mut engine.ar.strip.on[k]);
        }
        kit::switch_row(ui, icons::USERS, "И малые бои", &mut engine.ar.fight.wishes.all);
    });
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
