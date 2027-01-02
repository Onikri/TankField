//! An ability of the match loop by loop: the swing, the flight, the hit, what it does to who is hit, the cooldown. And whether the one who
//! was hit could still have stepped aside: the engine plays the same loops again and again, each time with a step to the side in another loop,
//! and tells whether the ability hits (facts.rs, `hits`).
use super::course::Line;
use super::data::{self, Data, BEHAVIORS, UNITS};
use super::facts::{self, Fact, Order};
use super::runs::{self, Done, Run, Whose};
use super::{course, now, tape, time, LOOPS};
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Vec2};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command, Target};
use hots_play::play::surface::look::Ask;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How far back abilities are looked for, and how long one can take from its beginning to its hit, in loops.
const BACK: u32 = 320;
pub const LONGEST: u32 = 80;
/// What a hit can do to a hero, by the categories the game sorts its behaviors into (CBehaviorBuff.BehaviorCategories).
const CONTROL: [(&str, &str); 14] = [
    ("Stun", "Оглушение"), ("DebuffStasis", "Стазис"), ("TimeStop", "Остановка времени"), ("Sleeping", "Сон"), ("Polymorph", "Превращение"), ("Fear", "Страх"), ("Taunt", "Провокация"),
    ("KnockedOut", "Подброс"), ("PushOrPull", "Толчок"), ("DebuffRoot", "Обездвиживание"), ("PreventsMovement", "Обездвиживание"), ("DebuffSilence", "Немота"), ("DebuffBlind", "Ослепление"), ("Slow", "Замедление"),
];

#[derive(Clone, Debug, Default)]
pub struct Cast {
    unit: u32,
    pub ability: String,
    name: String,
    pub icon: String,
    /// The loop after which the hero is about it, and the one after which it is done.
    pub at: u32,
    pub done: u32,
    /// The thing that flies: from, to.
    flight: Option<(u32, u32)>,
    /// Who was hit first: unit, player, loop, life and shields it lost in that loop.
    pub hit: Option<(u32, u8, u32, f32)>,
    /// What it did: name, from, how long.
    control: Vec<(String, u32, f32)>,
    cooldown: f32,
}
#[derive(Default)]
pub struct Timing {
    pub open: bool,
    player: u8,
    of: Option<(u8, u32)>,
    to_come: Option<Receiver<Vec<Cast>>>,
    casts: Vec<Cast>,
    chosen: Option<usize>,
    /// For each loop of a step: does it save, to the one side and to the other.
    steps: Vec<(u32, [bool; 2])>,
}
impl Timing {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "open": self.open, "player": self.player, "casts": self.casts.iter().map(|cast| format!("{cast:?}")).collect::<Vec<_>>(), "chosen": self.chosen, "steps": self.steps })
    }
}

/// The abilities of a player's hero in the loops `from` to `to`, by what the engine has written. `whole`: None as long as the last of the loops is
/// not written; else up to where it is.
pub fn casts(data: &Data, stream: &PathBuf, player: u8, heroes: &[(u32, u8)], kinds: &HashMap<u32, String>, [from, to]: [u32; 2], whole: bool) -> Option<Vec<Cast>> {
    let (frames, _) = tape::read_written(stream, from, to).ok().filter(|(_, is_whole)| *is_whole || !whole)?;
    let to = frames.last()?.at;
    let told = facts::read(stream, from, to)?;
    let mut all: Vec<Cast> = Vec::new();
    for (unit, _) in heroes.iter().filter(|hero| hero.1 == player) {
        let kind = frames.iter().rev().find_map(|frame| frame.rows().find(|row| row.tag == *unit)).and_then(|row| kinds.get(&row.kind))?;
        let own = |button: &&engine_ui::Button| button.slot.starts_with("Ability") || button.slot.starts_with("Active") || matches!(button.slot.as_str(), "Heroic" | "Trait");
        let card: Vec<engine_ui::Button> = data::card(data, kind)?.iter().filter(own).cloned().collect();
        let button = |ability: &str| card.iter().find(|button| button.ability == ability);
        let mut running: Option<Order> = None;
        for one in told.iter().filter(|told| told.unit == *unit) {
            let began = |at: u32, done: u32, ability: &str| {
                let button = button(ability)?;
                Some(Cast { unit: *unit, ability: ability.to_owned(), icon: button.face.clone(), at, done, ..Default::default() })
            };
            match &one.fact {
                Fact::Orders(orders) => {
                    let front = orders.first().cloned();
                    if front.as_ref().map(|order| (&order.ability, order.index)) != running.as_ref().map(|order| (&order.ability, order.index)) {
                        if let Some(cast) = all.last_mut().filter(|cast| cast.unit == *unit && cast.done == 0) {
                            cast.done = one.at;
                        }
                        all.extend(front.as_ref().and_then(|order| began(one.at, 0, &order.ability)));
                    }
                    running = front;
                }
                Fact::Cooldown { name, left, total } if *left >= total - 1.5 && *total > 0.0 => {
                    let ability = name.strip_prefix("Abil/").unwrap_or(name);
                    match all.last_mut().filter(|cast| cast.unit == *unit && cast.ability == ability && cast.cooldown == 0.0 && one.at <= cast.at + LONGEST) {
                        Some(cast) => (cast.done, cast.cooldown) = (if cast.done == 0 { one.at } else { cast.done.min(one.at) }, *total),
                        // without a swing the order is over within its loop
                        None if !super::guards::does_something(data, ability)? => {}
                        None => all.extend(began(one.at, one.at, ability).map(|cast| Cast { cooldown: *total, ..cast })),
                    }
                }
                _ => {}
            }
        }
    }
    all.retain(|cast| cast.done != 0);
    let mut is_missile = HashMap::<u32, bool>::new();
    for cast in &mut all {
        let button = card_name(data, &cast.icon)?;
        (cast.name, cast.icon) = button;
        let last = (cast.done + LONGEST).min(to);
        // what of the player's has come with the ability and flies
        for k in 1..frames.len() {
            let frame = &frames[k];
            if frame.at < cast.done || frame.at > cast.done + 2 || cast.flight.is_some() {
                continue;
            }
            for row in frame.rows().filter(|row| row.player == player && frames[k - 1].rows().all(|before| before.tag != row.tag)) {
                let flies = match is_missile.get(&row.kind) {
                    Some(flies) => *flies,
                    None => {
                        let flies = data.ask(UNITS, kinds.get(&row.kind)?, &["FlagArray[Missile]".to_owned()])?[0] == "1";
                        is_missile.insert(row.kind, flies);
                        flies
                    }
                };
                if flies {
                    let gone = frames[k..].iter().find(|frame| frame.rows().all(|other| other.tag != row.tag)).map_or(last, |frame| frame.at);
                    cast.flight = Some((frame.at, gone));
                    break;
                }
            }
        }
        let others = heroes.iter().filter(|hero| (hero.1 <= 5) != (player <= 5));
        let hits = others.filter_map(|(unit, other)| facts::hits(&told, *unit, player).into_iter().find(|at| (cast.done..=last).contains(at)).map(|at| (*unit, *other, at)));
        cast.hit = hits.min_by_key(|hit| hit.2).map(|(unit, other, at)| {
            let life = |at: u32| frames.iter().find(|frame| frame.at == at).and_then(|frame| frame.rows().find(|row| row.tag == unit)).map_or(0.0, |row| row.life + row.shield);
            (unit, other, at, (life(at.saturating_sub(1)) - life(at)).max(0.0))
        });
        if let Some((unit, _, at, _)) = cast.hit {
            for one in told.iter().filter(|told| told.unit == unit && (at.saturating_sub(1)..=at + 1).contains(&told.at)) {
                let Fact::Buff { name, caster, long, fresh: true, serial } = &one.fact else { continue };
                if *caster != player {
                    continue;
                }
                let fields: Vec<String> = CONTROL.iter().map(|control| format!("BehaviorCategories[{}]", control.0)).collect();
                let kinds = data.ask(BEHAVIORS, name, &fields)?;
                if let Some(k) = kinds.iter().position(|value| value == "1") {
                    // as long as it was there: it can be taken off, and it can hold without a time of its own
                    let end = told.iter().find(|told| told.unit == unit && told.at > one.at && matches!(told.fact, Fact::End { serial: other } if other == *serial));
                    let long = end.map_or(*long, |end| (end.at - one.at) as f32);
                    if !cast.control.iter().any(|control| control.0 == CONTROL[k].1) {
                        cast.control.push((CONTROL[k].1.to_owned(), one.at, long));
                    }
                }
            }
        }
    }
    all.sort_by_key(|cast| std::cmp::Reverse(cast.at));
    Some(all)
}
/// A button's name in the game's language, and its picture.
fn card_name(data: &Data, face: &str) -> Option<(String, String)> {
    let name = engine_ui::text(data.shared, Ask::Text(format!("Button/Name/{face}")))?;
    let icon = data.ask(data::BUTTONS, face, &["Icon".to_owned()])?.remove(0);
    Some((name, icon))
}

pub fn go_on(engine: &mut Engine) {
    if !engine.lessons.timing.open {
        return;
    }
    if engine.lessons.timing.player == 0 {
        let led = engine.tactics.player;
        engine.lessons.timing.player = if led == 0 || led > 5 { 1 } else { 6 };
    }
    match engine.lessons.timing.to_come.as_ref().map(Receiver::try_recv) {
        Some(Ok(casts)) => {
            let timing = &mut engine.lessons.timing;
            (timing.casts, timing.to_come, timing.chosen) = (casts, None, None);
            timing.steps.clear();
        }
        Some(Err(TryRecvError::Disconnected)) => engine.lessons.timing.to_come = None,
        Some(Err(TryRecvError::Empty)) => return,
        None => {}
    }
    // anew when the match stands, at another loop than last
    let (Some(at), player) = (now(engine), engine.lessons.timing.player) else { return };
    if engine.playing || engine.lessons.runs.is_some() || engine.lessons.timing.of == Some((player, at)) {
        return;
    }
    engine.lessons.timing.of = Some((player, at));
    let (stream, heroes, kinds) = (engine.lessons.match_.stream.clone(), runs::heroes(engine), engine.seen().kinds);
    let from = at.saturating_sub(BACK).max(1);
    engine.lessons.timing.to_come = Some(engine_ui::in_the_background(engine, move |shared| casts(&Data { shared }, &stream, player, &heroes, &kinds, [from, at], false)));
}

/// How far the step goes, in world units: farther than any hero walks in the loops there are.
const STEP: f32 = 12.0;
fn dodge(engine: &mut Engine, cast: Cast) -> Result<(), String> {
    let (unit, player, hit, _) = cast.hit.ok_or("Способность ни в кого не попала")?;
    let stream = engine.lessons.match_.stream.clone();
    let frames = tape::read(&stream, cast.at, hit).ok().flatten().ok_or("Такты матча не читаются")?;
    let place = |frame: &tape::Frame, tag: u32| frame.rows().find(|row| row.tag == tag).map(|row| row.at);
    let mut all = vec![Run { label: "как было".to_owned(), first: vec![Command::RecordedOf { player: 0, on: false }], timed: Vec::new() }];
    let every = frames.len().div_ceil(20);
    for frame in frames.iter().filter(|frame| frame.at < hit).step_by(every) {
        let (Some(from), Some(at)) = (place(frame, cast.unit), place(frame, unit)) else { continue };
        let (x, y) = (at[0] - from[0], at[1] - from[1]);
        let long = x.hypot(y).max(0.01);
        for side in [1.0, -1.0] {
            let to = [at[0] - y / long * STEP * side, at[1] + x / long * STEP * side];
            let step = Command::Order { units: vec![unit], ability: String::new(), index: 0, target: Target::Point(to), queued: false };
            all.push(Run { label: format!("{} {side}", frame.at), first: Vec::new(), timed: vec![(frame.at, line(&Command::RecordedOf { player, on: false })), (frame.at, line(&step))] });
        }
    }
    let (from, to) = (cast.at, hit + 16);
    engine.lessons.timing.steps.clear();
    course::with_journal(engine, move |engine, journal: Vec<Line>| {
        let done: Vec<Line> = journal.into_iter().filter(|line| line.0 >= from).collect();
        let own = format!("order {unit} ");
        for run in &mut all {
            // the others do as they did; the one who steps aside does nothing else from then on
            let step = run.timed.first().map_or(u32::MAX, |line| line.0);
            let mut timed: Vec<Line> = done.iter().filter(|line| line.0 < step || !line.1.starts_with(&own)).cloned().collect();
            timed.append(&mut run.timed);
            timed.sort_by_key(|line| line.0);
            run.timed = timed;
        }
        if let Err(why) = runs::start(engine, Whose::Timing, from, to, all, done) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
        if let Some(runs) = &mut engine.lessons.runs {
            runs.watch = Some((unit, if cast.unit == 0 { 0 } else { runs.heroes.iter().find(|hero| hero.0 == cast.unit).map_or(0, |hero| hero.1) }));
        }
    });
    Ok(())
}
pub fn done(engine: &mut Engine, done: &[Done]) {
    let mut steps = std::collections::BTreeMap::<u32, [bool; 2]>::new();
    for done in done.iter().skip(1) {
        let Some((at, side)) = done.label.split_once(' ') else { continue };
        if let Ok(at) = at.parse() {
            steps.entry(at).or_default()[usize::from(side.starts_with('-'))] = done.hits.is_empty();
        }
    }
    // without a step it has to hit again, else the trial says nothing
    if done.first().is_some_and(|done| done.hits.is_empty()) {
        engine.refused = Some(("Повтор без шага прошёл иначе, чем было".to_owned(), std::time::Instant::now()));
        steps.clear();
    }
    engine.lessons.timing.steps = steps.into_iter().collect();
}

fn long(loops: f32) -> String {
    format!("{:.2} с", loops / LOOPS)
}
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_ref().filter(|engine| engine.lessons.timing.open) else { return };
    let timing = &engine.lessons.timing;
    let (mut open, mut player, mut chosen) = (true, timing.player, timing.chosen);
    let (casts, steps, reading) = (timing.casts.clone(), timing.steps.clone(), timing.to_come.is_some());
    let busy = engine.lessons.runs.as_ref().map(|runs| (runs.done.len(), runs.all, runs.whose == Whose::Timing));
    let (playing, there) = (engine.playing, now(engine).is_some() || busy.is_some());
    let times: Vec<String> = casts.iter().map(|cast| time(engine, cast.at)).collect();
    let names = engine.lessons.match_.names.clone();
    let (mut go, mut halt) = (false, false);
    kit::window(egui_phosphor::regular::TIMER, "Тайминги", "lesson timing").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        ui.set_width(460.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        super::faces(ui, app, &mut player, None);
        if !there {
            ui.label(RichText::new("Матч перематывается…").size(13.0).color(p.text_secondary));
        } else if playing {
            ui.label(RichText::new("Поставьте паузу после способности").size(13.0).color(p.text_secondary));
        } else if reading {
            ui.label(RichText::new("Читаю такты…").size(13.0).color(p.text_secondary));
        } else if casts.is_empty() {
            ui.label(RichText::new("За последние 20 с способностей не было").size(13.0).color(p.text_secondary));
        }
        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
            for (k, cast) in casts.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                if chosen == Some(k) || response.hovered() {
                    ui.painter().rect_filled(rect, 6.0, if chosen == Some(k) { p.accent_soft } else { p.control_hover });
                }
                if let Some(texture) = ui::ability_icon_id(ui.ctx(), app, &cast.icon) {
                    egui::Image::new((texture, Vec2::splat(26.0))).corner_radius(5).paint_at(ui, Rect::from_center_size(rect.left_center() + Vec2::new(20.0, 0.0), Vec2::splat(26.0)));
                }
                let write = |x: f32, text: &str, color: Color32| ui.painter().text(rect.left_center() + Vec2::new(x, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(13.0), color);
                write(42.0, &times[k], p.text_secondary);
                write(90.0, &cast.name, p.text);
                match cast.hit {
                    Some((_, other, _, _)) => write(280.0, &format!("→ {}", names[usize::from(other)]), ui::team_color(&p, other <= 5)),
                    None => write(280.0, "мимо", p.text_tertiary),
                };
                if response.clicked() {
                    chosen = Some(k);
                }
            }
        });
        let Some(cast) = chosen.and_then(|k| casts.get(k)) else { return };
        ui.separator();
        strip(ui, cast, if timing_is_of(chosen, app) { &steps } else { &[] });
        match busy {
            Some((done, all, true)) => {
                ui.horizontal(|ui| {
                    ui.add(egui::ProgressBar::new(done as f32 / all as f32).desired_width(220.0).text(format!("Прогон {} из {all}", done + 1)));
                    halt = kit::button(ui, Some(icons::STOP), "Стоп", false).clicked();
                });
            }
            _ if cast.hit.is_some() => {
                ui.add_enabled_ui(busy.is_none() && !playing, |ui| go = kit::button(ui, Some(icons::PERSON_SIMPLE_RUN), "Можно ли было увернуться?", steps.is_empty()).clicked());
            }
            _ => {}
        }
        if !steps.is_empty() && busy.is_none() {
            let last = steps.iter().rfind(|step| step.1[0] || step.1[1]);
            let (text, color) = match last {
                Some((at, _)) => (format!("Шаг в сторону ещё спасал через {} после начала", long((at - cast.at) as f32)), p.success),
                None => ("Шагом в сторону было не увернуться".to_owned(), p.danger),
            };
            ui.label(kit::semibold(text, 14.0).color(color));
        }
    });
    let Some(engine) = &mut app.engine else { return };
    let timing = &mut engine.lessons.timing;
    if chosen != timing.chosen {
        timing.steps.clear();
    }
    (timing.open, timing.player, timing.chosen) = (open, player, chosen);
    if halt {
        runs::stop(engine);
    }
    if go {
        if let Some(cast) = chosen.and_then(|k| engine.lessons.timing.casts.get(k)).cloned() {
            if let Err(why) = dodge(engine, cast) {
                engine.refused = Some((why, std::time::Instant::now()));
            }
        }
    }
}
fn timing_is_of(chosen: Option<usize>, app: &NativeApp) -> bool {
    app.engine.as_ref().is_some_and(|engine| engine.lessons.timing.chosen == chosen)
}
/// The loops from left to right, each part of the ability a bar of its own.
fn strip(ui: &mut egui::Ui, cast: &Cast, steps: &[(u32, [bool; 2])]) {
    let p = kit::pal(ui);
    let mut bars: Vec<(&str, f32, f32, Color32)> = vec![("Замах", cast.at as f32, cast.done as f32, p.gold)];
    if let Some((from, to)) = cast.flight {
        bars.push(("Полёт", from as f32, to as f32, p.accent));
    }
    if let Some((_, _, at, _)) = cast.hit {
        bars.push(("Попадание", at as f32, at as f32 + 1.0, p.danger));
    }
    for (name, from, long) in &cast.control {
        bars.push((name, *from as f32, *from as f32 + long, p.team_red));
    }
    let end = bars.iter().map(|bar| bar.2).fold(0.0, f32::max).max(cast.at as f32 + 8.0) + 1.0;
    let rows = bars.len() + usize::from(!steps.is_empty());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), rows as f32 * 24.0 + 6.0), Sense::hover());
    let lane = Rect::from_min_max(Pos2::new(rect.left() + 120.0, rect.top()), Pos2::new(rect.right() - 70.0, rect.bottom()));
    let x = |at: f32| lane.left() + (at - cast.at as f32) / (end - cast.at as f32) * lane.width();
    let mut at = cast.at;
    while (at as f32) < end && x(1.0 + cast.at as f32) - lane.left() > 3.0 {
        ui.painter().vline(x(at as f32), lane.y_range(), egui::Stroke::new(1.0_f32, if (at - cast.at) % 16 == 0 { p.stroke_strong } else { p.stroke }));
        at += 1;
    }
    let middle = |row: usize| rect.top() + 15.0 + row as f32 * 24.0;
    for (k, (name, from, to, color)) in bars.iter().enumerate() {
        ui.painter().text(Pos2::new(rect.left(), middle(k)), Align2::LEFT_CENTER, name, FontId::proportional(13.0), p.text);
        let bar = Rect::from_min_max(Pos2::new(x(*from), middle(k) - 7.0), Pos2::new(x(*to).max(x(*from) + 3.0), middle(k) + 7.0));
        ui.painter().rect_filled(bar, 3.0, *color);
        let text = if *name == "Попадание" { format!("−{:.0}", cast.hit.map_or(0.0, |hit| hit.3)) } else { long(to - from) };
        ui.painter().text(Pos2::new(rect.right(), middle(k)), Align2::RIGHT_CENTER, text, FontId::proportional(12.5), p.text_secondary);
    }
    if !steps.is_empty() {
        let y = middle(bars.len());
        ui.painter().text(Pos2::new(rect.left(), y), Align2::LEFT_CENTER, "Шаг в сторону", FontId::proportional(13.0), p.text);
        for (at, saves) in steps {
            let color = if saves[0] || saves[1] { p.success } else { p.danger };
            ui.painter().circle_filled(Pos2::new(x(*at as f32 + 0.5), y), 5.0, color);
        }
    }
    if cast.cooldown > 0.0 {
        ui.label(RichText::new(format!("Откат {}", long(cast.cooldown))).size(13.0).color(p.text_secondary));
    }
}

/// timing [<player> | choose <number> | dodge]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.timing.open ^= true,
        ["choose", number] => engine.lessons.timing.chosen = Some(number.parse().map_err(|_| "a number")?),
        // the last one that has hit somebody
        ["dodge"] => {
            let k = engine.lessons.timing.chosen.or_else(|| engine.lessons.timing.casts.iter().position(|cast| cast.hit.is_some())).ok_or("nobody was hit")?;
            engine.lessons.timing.chosen = Some(k);
            let cast = engine.lessons.timing.casts.get(k).cloned().ok_or("no such ability")?;
            dodge(engine, cast)?;
        }
        [player] => (engine.lessons.timing.open, engine.lessons.timing.player) = (true, player.parse().map_err(|_| "a player's number")?),
        _ => return Err("timing <player> | choose <number> | dodge".to_owned()),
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
