//! The rules of the map while it is played (rules.rs of the model): when something has come to pass, its deeds become commands of the engine, words
//! and pictures. In a room the coach's program looks after them; the others are told which rule it was and show what it says (guest.rs).
use super::duty::hero_of;
use super::Editor;
use crate::egui::{self, Align2, Color32, Rect, Vec2};
use crate::engine_view::Engine;
use crate::ui::kit;
use hots_map_project::rules::{Course, Deed, Rule, Sight, LOOPS};
use hots_map_project::{At, Id, What, Who};
use hots_play::play::live::{Command, Word};

/// What is told over the picture now.
#[derive(Default)]
pub(super) struct Telling {
    pub course: Course,
    /// The words, and the loop they go at.
    says: Option<(String, u32)>,
    /// Where decorations are that a rule has moved: the place and the height, and on the way there from where, since which loop and how long.
    moved: std::collections::BTreeMap<Id, Motion>,
    /// The map is over: these stay.
    over: Option<String>,
}
#[derive(Clone, Copy)]
struct Motion {
    from: ([f64; 2], f64),
    to: ([f64; 2], f64),
    since: u32,
    loops: u32,
    is_there: bool,
}
impl Motion {
    fn at(&self, now: u32) -> ([f64; 2], f64) {
        let t = (f64::from(now.saturating_sub(self.since)) / f64::from(self.loops.max(1))).min(1.0);
        // it starts and stops softly
        let t = t * t * (3.0 - 2.0 * t);
        let of = |a: f64, b: f64| a + (b - a) * t;
        ([of(self.from.0[0], self.to.0[0]), of(self.from.0[1], self.to.0[1])], of(self.from.1, self.to.1))
    }
}
impl Telling {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "happened": self.course.happened().collect::<Vec<_>>(), "says": self.says.as_ref().map(|says| &says.0), "over": self.over })
    }
}
fn players(engine: &Engine, who: Who) -> Vec<u8> {
    let seen = engine.seen();
    (1..=10).filter(|player| who.is(*player) && hero_of(engine, &seen, *player).is_some()).collect()
}

/// The way is open again where a wall was put.
fn gone(wall: Command) -> Command {
    match wall {
        Command::Asks { with, .. } => Command::Asks { what: "TankField_Unwall".into(), with },
        other => other,
    }
}

impl Editor {
    /// So often as the duties are looked after.
    pub(super) fn go_by_the_rules(&mut self, engine: &mut Engine) {
        if self.project.rules.is_empty() {
            return;
        }
        let Some(from) = self.duties.from else { return };
        let seen = engine.seen();
        let now = seen.at;
        let heroes: Vec<(u8, [f64; 2])> = (1..=10).filter_map(|player| hero_of(engine, &seen, player)).map(|unit| (unit.player, [unit.at[0].into(), unit.at[1].into()])).collect();
        let mut course = std::mem::take(&mut self.telling.course);
        let points = self.points();
        let done = course.go_on(&self.project.rules, &Sight { loops: now.saturating_sub(from), heroes: &heroes, life: &|id| self.life_of(engine, &seen, id), points: &points });
        self.telling.course = course;
        for k in done {
            let rule = self.project.rules[k].clone();
            crate::engine_room::happens(engine, rule.id);
            self.show_what_it_says(&rule, now, now);
            let mut commands = Vec::new();
            for deed in &rule.does {
                match deed {
                    Deed::Says { .. } | Deed::Shows { .. } | Deed::Ends { .. } => {}
                    Deed::Films { shots, rests } => {
                        if *rests && !shots.is_empty() && !crate::engine_room::is_in(engine) {
                            self.show_shots(shots.clone(), true);
                            commands.push(Command::Pause);
                        }
                    }
                    Deed::Moves { what, to, up, seconds } => commands.extend(self.move_it(*what, Some((*to, up.real())), seconds.real(), now)),
                    Deed::Returns { what, seconds } => commands.extend(self.move_it(*what, None, seconds.real(), now)),
                    Deed::Calls { what } => commands.extend(self.call(*what)),
                    Deed::Sends { what, to } => commands.extend(self.send_there(engine, &seen, *what, *to)),
                    Deed::Removes { what } => commands.extend(self.take_away(engine, &seen, *what)),
                    Deed::Opens { what, who } => commands.extend(self.open_machine(engine, &seen, *what, Some(*who))),
                    Deed::Shuts { what } => commands.extend(self.open_machine(engine, &seen, *what, None)),
                    Deed::Gives { what, who } => commands.extend(self.give(engine, &seen, *what, *who)),
                    Deed::Strikes { what, percent } => commands.extend(self.strike(engine, &seen, *what, *percent)),
                    Deed::Flies { what, who, seconds } => commands.extend(self.fly(engine, &seen, *what, *who, *seconds)),
                    Deed::Chills { who, seconds, heroes, others } => commands.push(Command::Asks {
                        what: "TankField_Chill".into(),
                        with: vec![Word::Whole(who.computer().into()), Word::Part(seconds.real() as f32), Word::Part((*heroes).min(90).into()), Word::Part((*others).min(90).into())],
                    }),
                    Deed::Waves { on } => commands.push(Command::Waves(*on)),
                    Deed::Levels { who, level } => commands.extend(players(engine, *who).into_iter().map(|player| Command::Level { player, level: (*level).clamp(1, 30) })),
                    Deed::Heals { who } => commands.extend(players(engine, *who).into_iter().map(|player| Command::Refresh { player })),
                }
            }
            commands.into_iter().for_each(|command| engine.send(command));
        }
    }
    /// The decorations a rule moves.
    pub(super) fn what_moves(&self) -> std::collections::BTreeSet<Id> {
        let deeds = self.project.rules.iter().flat_map(|rule| &rule.does);
        deeds.filter_map(|deed| if let Deed::Moves { what, .. } = deed { Some(*what) } else { None }).filter(|id| self.project.get(*id).is_some_and(|thing| thing.is_decor())).collect()
    }
    /// `to` nothing: back to where it stands on the map. Its walls go at once and stand again when it is back.
    fn move_it(&mut self, id: Id, to: Option<(At, f64)>, seconds: f64, now: u32) -> Vec<Command> {
        let Some((home, What::Decor(decor))) = self.project.get(id).map(|thing| (thing.at, &thing.what)) else { return Vec::new() };
        let own = (home.real(), decor.height.real());
        let to_place = to.map_or(own, |(at, up)| (if at == At::default() { own.0 } else { at.real() }, own.1 + up));
        let was = self.telling.moved.get(&id).copied();
        let from = was.map_or(own, |was| was.at(now));
        self.telling.moved.insert(id, Motion { from, to: to_place, since: now, loops: (seconds.max(0.0) * LOOPS) as u32, is_there: false });
        // from its place it takes its walls with it; one that is away has none
        let leaves = was.is_none_or(|was| was.to == own && was.is_there);
        if to.is_some() && leaves { self.walls_of(id).into_iter().map(gone).collect() } else { Vec::new() }
    }
    /// Every loop of the match, by whom the rules are looked after.
    pub(super) fn go_on_with_the_moves(&mut self, engine: &mut Engine) {
        let now = engine.seen().at;
        let mut commands = Vec::new();
        let mut back = Vec::new();
        for (id, motion) in self.telling.moved.iter_mut().filter(|(_, motion)| !motion.is_there) {
            let Some((What::Decor(decor), thing)) = self.project.get(*id).map(|thing| (&thing.what, thing)) else { continue };
            let (at, height) = motion.at(now);
            let place = at.map(|x| x as f32);
            commands.push(Command::Decor { id: id.0, kind: String::new(), variation: 0, at: place, facing: thing.facing.degrees() as f32, scale: decor.scale.real() as f32, height: height as f32 });
            motion.is_there = now >= motion.since + motion.loops;
            if motion.is_there && motion.to == (thing.at.real(), decor.height.real()) {
                back.push(*id);
            }
        }
        for id in back {
            self.telling.moved.remove(&id);
            commands.extend(self.walls_of(id));
        }
        commands.into_iter().for_each(|command| engine.send(command));
    }
    /// `at`: the loop it happened at. Who comes later does not see what is long over.
    pub(super) fn show_what_it_says(&mut self, rule: &Rule, at: u32, now: u32) {
        let late = now.saturating_sub(at);
        for deed in &rule.does {
            match deed {
                Deed::Says { text, seconds } => {
                    let until = at + (seconds.real().max(1.0) * LOOPS) as u32;
                    if until > now {
                        self.telling.says = Some((text.clone(), until));
                    }
                }
                Deed::Shows { shot } if late < LOOPS as u32 => self.show_a_place(shot),
                Deed::Films { shots, .. } if late < LOOPS as u32 && !shots.is_empty() => self.show_shots(shots.clone(), false),
                Deed::Ends { text } => self.telling.over = Some(text.clone()),
                _ => {}
            }
        }
    }
    /// The words of the rules, over the match.
    pub(super) fn words_over(&mut self, ui: &egui::Ui, place: Rect, now: u32) {
        if self.telling.says.as_ref().is_some_and(|says| now >= says.1) {
            self.telling.says = None;
        }
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("map words"))).with_clip_rect(place);
        let over = self.telling.over.as_ref();
        let Some(text) = over.or(self.telling.says.as_ref().map(|says| &says.0)).filter(|text| !text.is_empty()) else { return };
        let size = (place.height() / if over.is_some() { 18.0 } else { 34.0 }).clamp(17.0, 54.0);
        let galley = painter.layout(text.clone(), egui::FontId::proportional(size), Color32::WHITE, place.width() * 0.6);
        // below the game's own table of the teams
        let at = Align2::CENTER_TOP.anchor_size(egui::pos2(place.center().x, place.top() + place.height() * 0.19), galley.size());
        let p = kit::pal(ui);
        painter.rect(at.expand2(Vec2::new(20.0, 11.0)), 10.0, Color32::from_black_alpha(185), egui::Stroke::new(1.0, kit::with_alpha(p.gold, 0.55)), egui::StrokeKind::Inside);
        painter.galley(at.min, galley, Color32::WHITE);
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
