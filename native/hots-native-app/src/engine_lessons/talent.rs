//! The same stretch of the match with another talent of one hero, beside how it was. Everybody gives the same orders in both; from the loop
//! where the two begin to differ people would have played otherwise, so that loop is told first.
use super::course::{self, Line};
use super::runs::{self, Done, Run, Score, Whose};
use super::{now, time, LOOPS};
use crate::egui::{self, Pos2, RichText, Vec2};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::Command;
use hots_play::play::surface::look::{Answer, Ask, Talent};

#[derive(Default)]
pub struct Other {
    pub open: bool,
    player: u8,
    /// All talents of the hero, and those it has.
    tree: Vec<Talent>,
    has: Vec<String>,
    tree_of: u8,
    asked: [Option<u64>; 2],
    chosen: Option<String>,
    seconds: u32,
    told: Option<Told>,
}
/// The two of them, one beside the other.
struct Told {
    from: u32,
    seconds: u32,
    player: u8,
    talent: String,
    parted: Option<u32>,
    sides: [Sides; 2],
}
#[derive(Clone, Copy, Debug, Default)]
struct Sides {
    hero: Score,
    /// Of the hero's own side and of the other one.
    of: [Score; 2],
}
impl Other {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "player": self.player, "has": self.has, "tree": self.tree.len(), "chosen": self.chosen,
            "told": self.told.as_ref().map(|told| serde_json::json!({ "from": told.from, "seconds": told.seconds, "player": told.player, "talent": told.talent, "parted": told.parted, "as_it_was": format!("{:?}", told.sides[0]), "with_it": format!("{:?}", told.sides[1]) })),
        })
    }
}

pub fn go_on(engine: &mut Engine) {
    if !engine.lessons.other.open {
        return;
    }
    if engine.lessons.other.player == 0 {
        engine.lessons.other.player = engine.tactics.player.max(1);
    }
    let player = engine.lessons.other.player;
    if engine.lessons.other.tree_of != player {
        let seen = engine.seen();
        let unit = engine_ui::hero_of_player(engine, player).and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag));
        let Some(hero) = unit.and_then(|unit| engine.tactics.hero_of(seen.kinds.get(&unit.kind))).cloned() else { return };
        let ask = engine.ask(Ask::Tree(hero));
        let other = &mut engine.lessons.other;
        (other.tree_of, other.asked, other.chosen) = (player, [Some(ask), None], None);
        (other.tree, other.has) = Default::default();
    }
    if let Some(Answer::Tree(tree)) = engine.lessons.other.asked[0].and_then(|ask| engine.told(ask)) {
        (engine.lessons.other.tree, engine.lessons.other.asked[0]) = (tree, None);
    }
    match engine.lessons.other.asked[1] {
        Some(ask) => {
            if let Some(answer) = engine.told(ask) {
                engine.lessons.other.asked[1] = None;
                if let Answer::State(state) = answer {
                    engine.lessons.other.has = state.talents;
                }
            }
        }
        None if !engine.lessons.other.tree.is_empty() && engine.lessons.runs.is_none() => {
            let talents = engine.lessons.other.tree.iter().map(|talent| talent.name.clone()).collect();
            if let Some(unit) = engine_ui::hero_of_player(engine, player) {
                engine.lessons.other.asked[1] = Some(engine.ask(Ask::State { unit, player, buttons: Vec::new(), talents }));
            }
        }
        None => {}
    }
}

fn compare(engine: &mut Engine, player: u8, talent: String, seconds: u32) -> Result<(), String> {
    let stood = now(engine).ok_or("Матч ещё перематывается")?;
    let long = seconds * LOOPS as u32;
    engine.lessons.other.told = None;
    engine.lessons.other.chosen = Some(talent.clone());
    let begin = move |engine: &mut Engine, journal: Vec<Line>| {
        // a recording knows what comes next; in a sandbox there is only what has been
        let watched = engine.lessons.match_.recording && engine.lessons.enter.inside.is_none();
        let from = if watched { stood } else { stood.saturating_sub(long).max(1) };
        let to = if watched { stood + long } else { stood };
        let done: Vec<Line> = journal.into_iter().filter(|line| line.0 >= from).collect();
        let as_it_was = Run { label: "как было".to_owned(), first: vec![Command::RecordedOf { player: 0, on: false }], timed: done.clone() };
        let with_it = Run { label: talent.clone(), first: vec![Command::Talent { player, talent, on: true }], timed: done.clone() };
        if let Err(why) = runs::start(engine, Whose::Talent, from, to, vec![as_it_was, with_it], done) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    };
    course::with_journal(engine, begin);
    Ok(())
}
pub fn done(engine: &mut Engine, from: u32, to: u32, done: &[Done]) {
    let [was, with] = done else { return };
    let player = engine.lessons.other.player;
    let sides = [was, with].map(|done| {
        let mut sides = Sides { hero: done.scores.get(&player).copied().unwrap_or_default(), ..Default::default() };
        for (other, score) in &done.scores {
            let side = &mut sides.of[usize::from((*other <= 5) != (player <= 5))];
            *side = *side + *score;
        }
        sides
    });
    let talent = with.label.clone();
    engine.lessons.other.told = Some(Told { from, seconds: (to - from) / LOOPS as u32, player, talent, parted: with.parted, sides });
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_ref().filter(|engine| engine.lessons.other.open) else { return };
    let other = &engine.lessons.other;
    let (mut open, mut player, mut chosen, mut seconds) = (true, other.player, other.chosen.clone(), other.seconds.max(10));
    let (tree, has) = (other.tree.clone(), other.has.clone());
    let busy = engine.lessons.runs.as_ref().map(|runs| (runs.done.len(), runs.all, runs.whose == Whose::Talent));
    let watched = engine.lessons.match_.recording && engine.lessons.enter.inside.is_none();
    let (mut go, mut halt) = (false, false);
    kit::window(egui_phosphor::regular::SCALES, "Другой талант", "lesson talent").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                super::faces(ui, app, &mut player, None);
                let tiers: std::collections::BTreeSet<u8> = tree.iter().map(|talent| talent.tier).collect();
                egui::Grid::new("lesson talents").spacing(Vec2::new(6.0, 6.0)).show(ui, |ui| {
                    for tier in tiers {
                        let row: Vec<&Talent> = tree.iter().filter(|talent| talent.tier == tier).collect();
                        ui.label(RichText::new(row[0].level.to_string()).size(13.0).color(p.text_secondary));
                        // only a tier the hero has chosen from can be chosen otherwise
                        let taken = row.iter().any(|talent| has.contains(&talent.name));
                        for talent in row {
                            let mine = has.contains(&talent.name);
                            let picked = chosen.as_ref() == Some(&talent.name);
                            let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), if taken && !mine { egui::Sense::click() } else { egui::Sense::hover() });
                            let shade = if !taken { 60 } else if mine || picked || response.hovered() { 255 } else { 130 };
                            if let Some(texture) = ui::ability_icon_id(ui.ctx(), app, &talent.icon) {
                                egui::Image::new((texture, rect.size())).corner_radius(6).tint(egui::Color32::from_gray(shade)).paint_at(ui, rect);
                            }
                            let line = if picked { p.accent } else if mine { p.gold } else { p.stroke };
                            ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(if picked || mine { 2.5_f32 } else { 1.0 }, line), egui::StrokeKind::Inside);
                            if response.clicked() {
                                chosen = Some(talent.name.clone());
                            }
                        }
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if watched { "Следующие" } else { "Последние" }).size(13.5).color(p.text));
                    kit::segmented(ui, "lesson-talent-seconds", &mut seconds, &[(10, "10 с", None), (20, "20 с", None), (30, "30 с", None), (60, "60 с", None)]);
                });
                match busy {
                    Some((done, all, true)) => {
                        ui.horizontal(|ui| {
                            ui.add(egui::ProgressBar::new(done as f32 / all as f32).desired_width(200.0).text(format!("Прогон {} из {all}", done + 1)));
                            halt = kit::button(ui, Some(icons::STOP), "Стоп", false).clicked();
                        });
                    }
                    _ => {
                        let is_other = chosen.as_ref().is_some_and(|chosen| !has.contains(chosen));
                        ui.add_enabled_ui(is_other && busy.is_none(), |ui| go = kit::button(ui, Some(icons::SCALES), "Сравнить", true).clicked());
                    }
                }
            });
            if let Some(engine) = &app.engine {
                if let Some(told) = &engine.lessons.other.told {
                    ui.separator();
                    ui.vertical(|ui| result(ui, engine, told));
                }
            }
        });
    });
    let Some(engine) = &mut app.engine else { return };
    let other = &mut engine.lessons.other;
    (other.open, other.player, other.chosen, other.seconds) = (open, player, chosen.clone(), seconds);
    if halt {
        runs::stop(engine);
    }
    if let Some(talent) = chosen.filter(|_| go) {
        if let Err(why) = compare(engine, player, talent, seconds) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
}
fn result(ui: &mut egui::Ui, engine: &Engine, told: &Told) {
    let p = kit::pal(ui);
    let parted = match told.parted {
        None => "Прогоны не разошлись".to_owned(),
        Some(at) => format!("Разошлись в {} (такт {at}): дальше люди играли бы иначе", time(engine, at)),
    };
    ui.label(kit::semibold(parted, 13.5).color(p.text));
    let name = &engine.lessons.match_.names[usize::from(told.player)];
    let blue = told.player <= 5;
    ui.spacing_mut().interact_size.y = 18.0;
    egui::Grid::new("lesson talent result").spacing(Vec2::new(18.0, 5.0)).show(ui, |ui| {
        ui.label("");
        for head in ["Было", "С талантом", "Разница"] {
            ui.label(RichText::new(head).size(12.5).color(p.text_secondary));
        }
        ui.end_row();
        let [was, with] = told.sides;
        // of the other side less, of one's own more is good; only the deaths are the other way round
        let rows = [
            (format!("{name}: урон по героям"), was.hero.damage, with.hero.damage, 1.0, None),
            (format!("{name}: лечение"), was.hero.healing, with.hero.healing, 1.0, None),
            (format!("{name}: самолечение"), was.hero.self_healing, with.hero.self_healing, 1.0, None),
            ("Свои: урон по героям".to_owned(), was.of[0].damage, with.of[0].damage, 1.0, Some(blue)),
            ("Враги: урон по героям".to_owned(), was.of[1].damage, with.of[1].damage, -1.0, Some(!blue)),
            ("Смерти своих".to_owned(), was.of[0].deaths, with.of[0].deaths, -1.0, Some(blue)),
            ("Смерти врагов".to_owned(), was.of[1].deaths, with.of[1].deaths, 1.0, Some(!blue)),
        ];
        for (label, a, b, good, side) in rows {
            ui.label(RichText::new(label).size(13.0).color(side.map_or(p.text, |blue| ui::team_color(&p, blue))));
            ui.label(RichText::new(format!("{a:.0}")).size(13.0).color(p.text));
            ui.label(RichText::new(format!("{b:.0}")).size(13.0).color(p.text));
            let more = b - a;
            let color = if more.abs() < 0.5 { p.text_secondary } else if more * good > 0.0 { p.success } else { p.danger };
            ui.label(RichText::new(if more.abs() < 0.5 { "0".to_owned() } else { format!("{more:+.0}") }).size(13.0).color(color));
            ui.end_row();
        }
    });
}

/// talent [<player> [<talent> <seconds>]]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.other.open ^= true,
        [player] => (engine.lessons.other.open, engine.lessons.other.player) = (true, player.parse().map_err(|_| "a player's number")?),
        [player, talent, seconds] => {
            let (player, seconds) = (player.parse().map_err(|_| "a player's number")?, seconds.parse().map_err(|_| "seconds")?);
            engine.lessons.other.player = player;
            // a number: of the talent in the tree among those that are not taken, in tiers that are
            let name = match talent.parse::<usize>() {
                Err(_) => (*talent).to_owned(),
                Ok(k) => {
                    let other = &engine.lessons.other;
                    let taken = |tier: u8| other.tree.iter().any(|talent| talent.tier == tier && other.has.contains(&talent.name));
                    other.tree.iter().filter(|talent| taken(talent.tier) && !other.has.contains(&talent.name)).nth(k).map(|talent| talent.name.clone()).ok_or("no such talent")?
                }
            };
            compare(engine, player, name, seconds)?;
        }
        _ => return Err("talent <player> <talent> <seconds>".to_owned()),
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
