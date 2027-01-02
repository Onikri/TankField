//! The fight on the field gone through again and again: always from the same loop, all heroes led by the game's AI, each time with other random numbers.
//! What is told is how often a side wins it and between which bounds the true share lies (Wilson's interval for 95 of 100): a few rounds prove little.
use super::*;

/// What the game itself counts of a player.
const VALUES: [&str; 3] = ["HeroDamage", "Healing", "Deaths"];

#[derive(Clone, Debug, Default, PartialEq)]
struct Round {
    /// What is left of the life of a side, 0 to 1.
    life: [f32; 2],
    /// Damage to heroes, healing and deaths of a side.
    done: [[f32; 3]; 2],
}
impl Round {
    /// Who has lost fewer; with the same losses nobody.
    fn winner(&self) -> Option<usize> {
        let [blue, red] = self.done.map(|side| side[2].round() as i32);
        if blue < red { Some(0) } else if red < blue { Some(1) } else { None }
    }
}
#[derive(Clone, Debug, Default)]
struct Series {
    called: String,
    difficulty: u8,
    long: f32,
    rounds: Vec<Round>,
}
struct Run {
    at: u32,
    left: u32,
    seed: u32,
    /// Who fights, by side.
    sides: [Vec<u8>; 2],
    /// The scores before the fight, and the question for them or for those after it.
    before: Option<Vec<f32>>,
    asked: Option<u64>,
    phase: Phase,
}
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    /// To the first loop, where the scores are asked for.
    Back,
    Goes,
    /// The fight is over, its scores are asked for.
    Told(Round),
}
#[derive(Default)]
pub struct All {
    many: u32,
    long: f32,
    run: Option<Run>,
    kept: Vec<Series>,
}
impl All {
    pub fn runs(&self) -> bool {
        self.run.is_some()
    }
    pub fn stop(&mut self) {
        self.run = None;
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "left": self.run.as_ref().map(|run| run.left), "phase": self.run.as_ref().map(|run| format!("{:?}", run.phase)),
            "kept": self.kept.iter().map(|series| serde_json::json!({ "called": series.called, "rounds": series.rounds.iter().map(|round| format!("{:?}", round)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        })
    }
}

fn start(engine: &mut Engine) {
    if !matches!(engine.lab.fight, Fight::Stands { .. }) {
        return;
    }
    let there = there(engine);
    let sides = [true, false].map(|blue| there.iter().copied().filter(|player| (*player <= 5) == blue).collect::<Vec<u8>>());
    if sides.iter().any(Vec::is_empty) {
        engine.refused = Some(("Для серии нужны герои с обеих сторон".to_owned(), std::time::Instant::now()));
        return;
    }
    let Some(at) = to_the_first(engine) else { return };
    let all = &mut engine.lab.series;
    (all.many, all.long) = (all.many.max(1), all.long.max(5.0));
    all.kept.push(Series { called: engine.lab.called.clone(), difficulty: engine.lab.difficulty, long: all.long, rounds: Vec::new() });
    all.run = Some(Run { at, left: all.many, seed: 0, sides, before: None, asked: None, phase: Phase::Back });
}
fn scores(engine: &Engine, sides: &[Vec<u8>; 2]) -> u64 {
    engine.ask(Ask::Scores(sides.iter().flatten().flat_map(|player| VALUES.map(|value| (*player, value.to_owned()))).collect()))
}
fn told(engine: &Engine, ask: u64) -> Option<Vec<f32>> {
    match engine.told(ask)? {
        Answer::List(list) => Some(list.iter().map(|value| value.parse().unwrap_or(0.0)).collect()),
        _ => Some(Vec::new()),
    }
}

pub fn poll(engine: &mut Engine) {
    let Some(mut run) = engine.lab.series.run.take() else { return };
    engine.context().request_repaint();
    match run.phase.clone() {
        Phase::Back => {
            if now(engine) == Some(run.at) && !crate::engine_lessons::is_busy(engine) {
                // the first time the match stands there
                match (run.before.is_some(), run.asked) {
                    (false, None) => run.asked = Some(scores(engine, &run.sides)),
                    (false, Some(ask)) => if let Some(values) = told(engine, ask) {
                        (run.before, run.asked) = (Some(values), None);
                    },
                    _ => {}
                }
                if run.before.is_some() {
                    run.seed += 1;
                    run.phase = Phase::Goes;
                    let_them(engine, run.seed, 0);
                    // it goes there as fast as the computer can, and stands at just that loop
                    course::go_to(engine, run.at + (engine.lab.series.long * 16.0) as u32);
                }
            }
        }
        Phase::Goes => {
            if now(engine) == Some(run.at + (engine.lab.series.long * 16.0) as u32) && !crate::engine_lessons::is_busy(engine) {
                let seen = engine.seen();
                let life = [0, 1].map(|side: usize| {
                    let all: Vec<f32> = run.sides[side].iter().map(|player| {
                        let unit = engine_ui::hero_of_player(engine, *player).and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag));
                        unit.filter(|unit| unit.alive && unit.life_max > 0.0).map_or(0.0, |unit| unit.life / unit.life_max)
                    }).collect();
                    all.iter().sum::<f32>() / all.len().max(1) as f32
                });
                run.asked = Some(scores(engine, &run.sides));
                run.phase = Phase::Told(Round { life, done: Default::default() });
            }
        }
        Phase::Told(mut round) => {
            if let Some(values) = run.asked.and_then(|ask| told(engine, ask)) {
                let before = run.before.clone().unwrap_or_default();
                let blue = run.sides[0].len() * VALUES.len();
                for (k, value) in values.iter().enumerate() {
                    round.done[usize::from(k >= blue)][k % VALUES.len()] += value - before.get(k).copied().unwrap_or(0.0);
                }
                if let Some(series) = engine.lab.series.kept.last_mut() {
                    series.rounds.push(round);
                }
                run.left -= 1;
                run.asked = None;
                course::back_to(engine, run.at);
                if run.left == 0 {
                    course::in_turn(engine, Command::Speed(1.0));
                    for player in 1..=10 {
                        engine.box_of_sand.led_by_ai[player] = false;
                    }
                    return;
                }
                run.phase = Phase::Back;
            }
        }
    }
    engine.lab.series.run = Some(run);
}

/// Between which shares the true one lies, for 95 of 100 such series.
fn bounds(won: f32, many: usize) -> [f32; 2] {
    let (n, z) = (many as f32, 1.96f32);
    if many == 0 {
        return [0.0, 1.0];
    }
    let share = won / n;
    let middle = (share + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let half = z / (1.0 + z * z / n) * (share * (1.0 - share) / n + z * z / (4.0 * n * n)).sqrt();
    [(middle - half).max(0.0), (middle + half).min(1.0)]
}
/// What the rounds say of the blue side, in a word.
fn verdict(series: &Series) -> String {
    let won = |side: usize| series.rounds.iter().filter(|round| round.winner() == Some(side)).count();
    let (blue, red) = (won(0), won(1));
    // an even end counts for both by half
    let [low, high] = bounds(blue as f32 + (series.rounds.len() - blue - red) as f32 / 2.0, series.rounds.len());
    let sure = if low > 0.5 { "Синие сильнее" } else if high < 0.5 { "Красные сильнее" } else { "Разница не доказана" };
    format!("{sure}. Доля побед синих между {:.0} и {:.0} %", low * 100.0, high * 100.0)
}

pub fn page(ui: &mut egui::Ui, engine: &mut Engine) {
    let p = kit::pal(ui);
    ui.label(RichText::new("Один и тот же бой много раз подряд: всеми управляет ИИ, случайности каждый раз новые. Поменяйте таланты, героя или эффект, начните серию ещё раз и сравните.").size(13.0).color(p.text_secondary));
    let stands = matches!(engine.lab.fight, Fight::Stands { .. });
    let all = &mut engine.lab.series;
    (all.many, all.long) = (if all.many == 0 { 20 } else { all.many }, if all.long == 0.0 { 30.0 } else { all.long });
    let mut go = false;
    let mut pause = false;
    ui.horizontal(|ui| {
        ui.label("Боёв");
        ui.add(egui::DragValue::new(&mut all.many).range(1..=200));
        ui.label("по");
        ui.add_enabled(!all.runs(), egui::DragValue::new(&mut all.long).range(5.0..=60.0).suffix(" с")).on_hover_text("Погибший не должен успеть вернуться: на 20-м уровне это около минуты");
        if all.runs() {
            if kit::button(ui, Some(icons::STOP), "Остановить", false).clicked() {
                all.stop();
                pause = true;
            }
        } else {
            ui.add_enabled_ui(stands, |ui| go = kit::button(ui, Some(icons::REPEAT), "Начать серию", true).clicked());
            if !stands {
                ui.label(RichText::new("Сначала расставьте бой").size(12.5).color(p.text_tertiary));
            }
        }
    });
    if pause {
        course::stop(engine);
        engine.send(Command::Pause);
    }
    if go {
        start(engine);
    }
    let all = &mut engine.lab.series;
    if let (Some(run), Some(series)) = (&all.run, all.kept.last()) {
        let whole = series.rounds.len() + run.left as usize;
        ui.add(egui::ProgressBar::new(series.rounds.len() as f32 / whole.max(1) as f32).desired_height(6.0));
        ui.label(RichText::new(format!("Бой {} из {whole}", series.rounds.len() + 1)).size(12.5).color(p.text_secondary));
    }
    let mut gone = None;
    egui::ScrollArea::vertical().id_salt("fight lab series").max_height(300.0).show(ui, |ui| {
        for (k, series) in all.kept.iter().enumerate().rev().filter(|(_, series)| !series.rounds.is_empty()) {
            kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(kit::semibold(format!("Серия {}", k + 1), 14.0));
                    ui.label(RichText::new(format!("боёв {} по {:.0} с, ИИ {}", series.rounds.len(), series.long, series.difficulty)).size(12.0).color(p.text_tertiary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_button(ui, icons::X, false, true, "Убрать", None).clicked() {
                            gone = Some(k);
                        }
                    });
                });
                ui.label(RichText::new(&series.called).size(12.0).color(p.text_secondary));
                let many = series.rounds.len();
                let won = |side: usize| series.rounds.iter().filter(|round| round.winner() == Some(side)).count();
                let shares = [(won(0), p.team_blue), (many - won(0) - won(1), p.text_tertiary), (won(1), p.team_red)];
                let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), egui::Sense::hover());
                let mut left = bar.left();
                for (count, color) in shares {
                    let wide = bar.width() * count as f32 / many as f32;
                    if count > 0 {
                        let part = egui::Rect::from_min_size(egui::Pos2::new(left, bar.top()), Vec2::new((wide - 1.0).max(1.0), bar.height()));
                        ui.painter().rect_filled(part, 3.0, color);
                        ui.painter().text(part.center(), egui::Align2::CENTER_CENTER, count.to_string(), egui::FontId::proportional(12.0), Color32::WHITE);
                    }
                    left += wide;
                }
                ui.label(kit::semibold(verdict(series), 13.5));
                let mean = |of: &dyn Fn(&Round) -> f32| series.rounds.iter().map(of).sum::<f32>() / many as f32;
                egui::Grid::new(("fight lab table", k)).num_columns(5).spacing([18.0, 4.0]).show(ui, |ui| {
                    for title in ["В среднем", "погибло", "здоровья в конце", "урон по героям", "лечение"] {
                        ui.label(RichText::new(title).size(12.0).color(p.text_tertiary));
                    }
                    ui.end_row();
                    for (side, name, color) in [(0, "Синие", p.team_blue), (1, "Красные", p.team_red)] {
                        ui.label(RichText::new(name).size(13.0).color(color));
                        ui.label(format!("{:.1}", mean(&|round| round.done[side][2])));
                        ui.label(format!("{:.0} %", mean(&|round| round.life[side]) * 100.0));
                        ui.label(format!("{:.0}", mean(&|round| round.done[side][0])));
                        ui.label(format!("{:.0}", mean(&|round| round.done[side][1])));
                        ui.end_row();
                    }
                });
            });
        }
    });
    if let Some(k) = gone.filter(|k| !all.runs() || k + 1 != all.kept.len()) {
        all.kept.remove(k);
    }
}

/// start MANY SECONDS | stop
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        ["start", many, long] => {
            (engine.lab.series.many, engine.lab.series.long) = (many.parse().map_err(|_| "how many")?, long.parse().map_err(|_| "seconds")?);
            start(engine);
        }
        ["stop"] => engine.lab.series.stop(),
        _ => return Err("series start MANY SECONDS | stop".into()),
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
