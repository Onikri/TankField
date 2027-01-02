//! The fight from here on many times, all heroes by the game's AI: how often each side wins, and how much it differs. Two times through are
//! the same to the last bit unless something is different at their beginning: here the match's random generators begin from another number, and
//! if one wants, the AI takes the heroes over some loops later. Both stand beside each.
use super::runs::{self, Done, Run, Score, Whose};
use super::tape::Total;
use super::{now, time, LOOPS};
use crate::egui::{self, Pos2, RichText, Vec2};
use crate::engine_view::Engine;
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command};

pub struct Repeats {
    pub open: bool,
    count: u32,
    seconds: u32,
    difficulty: u8,
    later: bool,
    from: u32,
    fights: Vec<Fight>,
}
impl Default for Repeats {
    fn default() -> Self {
        Self { open: false, count: 10, seconds: 20, difficulty: 13, later: false, from: 0, fights: Vec::new() }
    }
}
/// What is left of a time through: heroes lost, damage done to heroes and the part of life left, of the blue and of the red.
struct Fight {
    label: String,
    /// The loop from which on it went otherwise than the first one.
    parted: Option<u32>,
    lost: [u32; 2],
    damage: [f32; 2],
    left: [f32; 2],
}
impl Fight {
    /// Who lost fewer heroes: 0 the blue, 1 the red.
    fn winner(&self) -> Option<usize> {
        match self.lost[0].cmp(&self.lost[1]) {
            std::cmp::Ordering::Less => Some(0),
            std::cmp::Ordering::Greater => Some(1),
            std::cmp::Ordering::Equal => None,
        }
    }
}
impl Repeats {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "open": self.open, "from": self.from, "fights": self.fights.iter().map(|fight| format!("{}: parted {:?} lost {:?} damage {:?} left {:?}", fight.label, fight.parted, fight.lost, fight.damage, fight.left)).collect::<Vec<_>>() })
    }
}

fn begin(engine: &mut Engine) -> Result<(), String> {
    let from = now(engine).ok_or("Матч ещё перематывается")?;
    let (count, seconds, difficulty) = (engine.lessons.repeats.count, engine.lessons.repeats.seconds, engine.lessons.repeats.difficulty);
    let mut players: Vec<u8> = runs::heroes(engine).into_iter().map(|hero| hero.1).collect();
    players.sort_unstable();
    players.dedup();
    if players.iter().all(|player| *player <= 5) || players.iter().all(|player| *player > 5) {
        return Err("Нужны герои обеих сторон".to_owned());
    }
    let later = engine.lessons.repeats.later;
    let run = |seed: u32| {
        let wait = if later { seed - 1 } else { 0 };
        let ai = players.iter().map(|player| (from + wait, line(&Command::Ai { player: *player, on: true, difficulty }))).collect();
        let label = if later { format!("{seed}, ИИ через {wait} т.") } else { seed.to_string() };
        Run { label, first: vec![Command::Recorded(false), Command::Seed(seed)], timed: ai }
    };
    engine.lessons.repeats.from = from;
    engine.lessons.repeats.fights.clear();
    let to = from + seconds * LOOPS as u32;
    runs::start(engine, Whose::Repeats, from, to, (1..=count).map(run).collect(), Vec::new())
}
/// Those that are through, while the others go on.
pub fn done(engine: &mut Engine, done: &[Done]) {
    let fight = |done: &Done| {
        let side = |red: bool| done.totals.iter().filter(move |(player, _)| (**player > 5) == red).map(|(_, total)| *total);
        let left = |red: bool| {
            let all: Vec<Total> = side(red).collect();
            all.iter().map(|total| total.left).sum::<f32>() / all.len().max(1) as f32
        };
        let score = |red: bool| done.scores.iter().filter(move |(player, _)| (**player > 5) == red).fold(Score::default(), |all, (_, score)| all + *score);
        let (blue, red) = (score(false), score(true));
        Fight { label: done.label.clone(), parted: done.parted, lost: [blue.deaths as u32, red.deaths as u32], damage: [blue.damage, red.damage], left: [left(false), left(true)] }
    };
    engine.lessons.repeats.fights = done.iter().map(fight).collect();
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.lessons.repeats.open) else { return };
    let (mut open, mut go, mut halt) = (true, false, false);
    let at = now(engine);
    let busy = engine.lessons.runs.as_ref().map(|runs| (runs.done.len(), runs.all, runs.whose == Whose::Repeats));
    kit::window(egui_phosphor::regular::REPEAT, "Повторы боя с ИИ", "lesson repeats").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        let repeats = &mut engine.lessons.repeats;
        let word = |ui: &mut egui::Ui, text: &str| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(90.0, 24.0), egui::Sense::hover());
            ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.5), p.text);
        };
        ui.horizontal(|ui| {
            word(ui, "Повторов");
            kit::segmented(ui, "lesson-repeats", &mut repeats.count, &[(5, "5", None), (10, "10", None), (20, "20", None), (50, "50", None)]);
        });
        ui.horizontal(|ui| {
            word(ui, "Длина");
            kit::segmented(ui, "lesson-repeats-seconds", &mut repeats.seconds, &[(10, "10 с", None), (20, "20 с", None), (30, "30 с", None)]);
        });
        ui.horizontal(|ui| {
            word(ui, "Сложность");
            super::enter::difficulty(ui, "lesson-repeats-difficulty", &mut repeats.difficulty);
        });
        ui.horizontal(|ui| {
            word(ui, "Отличие");
            let mut later = u8::from(repeats.later);
            kit::segmented(ui, "lesson-repeats-later", &mut later, &[(0, "Зерно", None), (1, "Зерно и вход ИИ", None)]);
            repeats.later = later == 1;
        });
        match busy {
            Some((done, all, true)) => {
                ui.horizontal(|ui| {
                    ui.add(egui::ProgressBar::new(done as f32 / all as f32).desired_width(200.0).text(format!("Повтор {} из {all}", done + 1)));
                    halt = kit::button(ui, Some(icons::STOP), "Стоп", false).clicked();
                });
            }
            _ => {
                ui.add_enabled_ui(at.is_some() && busy.is_none(), |ui| go = kit::button(ui, Some(icons::REPEAT), "Повторить отсюда", true).clicked());
            }
        }
        if !engine.lessons.repeats.fights.is_empty() {
            ui.separator();
            result(ui, engine);
        }
    });
    engine.lessons.repeats.open = open;
    if halt {
        runs::stop(engine);
    }
    if go {
        if let Err(why) = begin(engine) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
}
fn result(ui: &mut egui::Ui, engine: &Engine) {
    let p = kit::pal(ui);
    let fights = &engine.lessons.repeats.fights;
    let won = |side: Option<usize>| fights.iter().filter(|fight| fight.winner() == side).count();
    let (blue, even, red) = (won(Some(0)), won(None), won(Some(1)));
    let all = fights.len() as f32;
    ui.label(RichText::new(format!("Бой с {}: кто потерял меньше героев", time(engine, engine.lessons.repeats.from))).size(12.5).color(p.text_secondary));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(360.0, 26.0), egui::Sense::hover());
    let mut x = rect.left();
    for (count, color, name) in [(blue, p.team_blue, "Синие"), (even, p.control_pressed, "Ничья"), (red, p.team_red, "Красные")] {
        if count == 0 {
            continue;
        }
        let part = egui::Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(rect.width() * count as f32 / all, rect.height()));
        ui.painter().rect_filled(part.shrink2(Vec2::new(1.0, 0.0)), 4.0, color);
        let text = if part.width() > 110.0 { format!("{name} {:.0}%", count as f32 / all * 100.0) } else { format!("{:.0}%", count as f32 / all * 100.0) };
        ui.painter().text(part.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(12.5), egui::Color32::WHITE);
        x += part.width();
    }
    let spread = |side: usize| {
        let lost = || fights.iter().map(|fight| fight.lost[side]);
        format!("теряли {:.1} героя (от {} до {})", lost().sum::<u32>() as f32 / all, lost().min().unwrap_or(0), lost().max().unwrap_or(0))
    };
    for (side, name) in [(0, "Синие"), (1, "Красные")] {
        ui.label(RichText::new(format!("{name} {}", spread(side))).size(13.0).color(ui::team_color(&p, side == 0)));
    }
    if fights.len() > 1 && fights.iter().all(|fight| fight.parted.is_none()) {
        ui.label(RichText::new("Все повторы прошли одинаково").size(13.0).color(p.text));
    }
    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        egui::Grid::new("lesson repeats all").spacing(Vec2::new(16.0, 4.0)).show(ui, |ui| {
            for head in ["Зерно", "Пошёл иначе с", "Потери", "Урон по героям", "Здоровье в конце"] {
                ui.label(RichText::new(head).size(12.0).color(p.text_secondary));
            }
            ui.end_row();
            for fight in fights {
                let color = fight.winner().map_or(p.text, |side| ui::team_color(&p, side == 0));
                ui.label(RichText::new(&fight.label).size(12.5).color(p.text));
                ui.label(RichText::new(fight.parted.map_or("—".to_owned(), |at| time(engine, at))).size(12.5).color(p.text_secondary));
                ui.label(RichText::new(format!("{} : {}", fight.lost[0], fight.lost[1])).size(12.5).color(color));
                ui.label(RichText::new(format!("{:.0} : {:.0}", fight.damage[0], fight.damage[1])).size(12.5).color(p.text));
                ui.label(RichText::new(format!("{:.0}% : {:.0}%", fight.left[0] * 100.0, fight.left[1] * 100.0)).size(12.5).color(p.text));
                ui.end_row();
            }
        });
    });
}

/// repeats [<count> <seconds> [later]]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.repeats.open ^= true,
        [count, seconds, how @ ..] => {
            engine.lessons.repeats.later = how == &["later"];
            engine.lessons.repeats.count = count.parse().map_err(|_| "a number")?;
            engine.lessons.repeats.seconds = seconds.parse().map_err(|_| "seconds")?;
            begin(engine)?;
        }
        _ => return Err("repeats <count> <seconds>".to_owned()),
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
