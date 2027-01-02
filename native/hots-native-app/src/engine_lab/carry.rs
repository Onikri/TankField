//! A fight of a replay on the laboratory's field. What stood there at that loop is asked of the engine as a placement (`Command::Arena`: heroes with level, talents,
//! counted quests, life, mana, cooldowns, charges and what was upon them for a time), kept as a file, and set around the middle of the ground that is
//! chosen: everybody as far from the others as he was, only out of the walls.
//!
//! Not carried over: missiles and what else was in the air, orders, how much of a shield was used up, and the battleground's own walls and bushes.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Who is so far from the fight's middle does not belong to it. The camera of the game sees about as much to each side.
const AROUND: f32 = 22.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Kept {
    called: String,
    middle: [f32; 2],
    /// Commands of the engine as lines (play/live.rs).
    lines: Vec<String>,
    /// Only these heroes, by player; none: all about the middle.
    #[serde(default)]
    only: Vec<u8>,
}
pub struct Carry {
    around: f32,
    troops: bool,
    /// The way of the fight is laid along the ground's own, the blue side to the left.
    turns: bool,
    /// Asked for from elsewhere: as soon as the match stands at its loop.
    wanted: bool,
    /// Who was chosen in the picture (ar/moment.rs).
    only: Vec<u8>,
    comes: bool,
    kept: Option<Kept>,
    files: Option<Vec<(String, PathBuf)>>,
    said: String,
}
impl Default for Carry {
    fn default() -> Self {
        Self { around: AROUND, troops: true, turns: false, wanted: false, only: Vec::new(), comes: false, kept: None, files: None, said: String::new() }
    }
}
impl Carry {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "wanted": self.wanted, "comes": self.comes, "said": self.said, "kept": self.kept.as_ref().map(|kept| (&kept.called, kept.lines.len())) })
    }
}
fn folder() -> PathBuf {
    crate::portable_state_root().join("arenas").join("fights")
}

/// The recording stands at a fight that was chosen on the page "Анализ": its beginning is taken from here.
pub fn opens(engine: &mut Engine) {
    engine.lab.open = true;
    engine.lab.page = Page::Carry;
}
pub fn poll(engine: &mut Engine) {
    if engine.lab.carry.wanted && engine.lessons.match_.recording && engine.is_ready() && !engine.playing && now(engine).is_some() {
        engine.lab.carry.wanted = false;
        take(engine);
    }
}

/// One thing of a placement: the commands that make it, and where it stood.
struct Thing {
    commands: Vec<Command>,
    at: [f32; 2],
    player: u8,
    is_hero: bool,
}
fn things(lines: &[String]) -> Vec<Thing> {
    let mut all: Vec<Thing> = Vec::new();
    let mut look = None;
    for command in lines.iter().filter_map(|line| hots_play::play::live::read(line).ok()) {
        match command {
            Command::Look { .. } => look = Some(command),
            Command::Hero { player, at, .. } => all.push(Thing { commands: look.take().into_iter().chain([command]).collect(), at, player, is_hero: true }),
            Command::Unit { player, at, .. } => all.push(Thing { commands: vec![command], at, player, is_hero: false }),
            command => if let Some(thing) = all.last_mut() { thing.commands.push(command) },
        }
    }
    all
}
fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
/// The middle of the heroes about this place.
fn middle(things: &[Thing], about: [f32; 2], around: f32) -> [f32; 2] {
    let mut at = about;
    // it goes to where they are thickest
    for _ in 0..8 {
        let near: Vec<[f32; 2]> = things.iter().filter(|thing| thing.is_hero && far(thing.at, at) <= around).map(|thing| thing.at).collect();
        if near.is_empty() {
            return at;
        }
        at = [0, 1].map(|k| near.iter().map(|place| place[k]).sum::<f32>() / near.len() as f32);
    }
    at
}

/// The match is halted, and this fight goes over to the arena, with these heroes only if there are any.
pub fn goes_over(engine: &mut Engine, only: Vec<u8>) {
    engine.send(Command::Pause);
    engine.lab.carry.only = only;
    engine.lab.carry.wanted = true;
}
/// What was kept last stands on the arena.
pub fn paste(engine: &mut Engine) -> bool {
    let kept = engine.lab.carry.kept.clone();
    kept.map(|kept| set(engine, kept)).is_some()
}
fn take(engine: &mut Engine) {
    let only = std::mem::take(&mut engine.lab.carry.only);
    copy(engine, only, |engine| {
        if let Some(kept) = engine.lab.carry.kept.clone() {
            set(engine, kept);
        }
    });
}
/// The state of this moment is kept, a file of its own among the fights; then `then`.
pub fn copy(engine: &mut Engine, only: Vec<u8>, then: impl FnOnce(&mut Engine) + 'static) {
    if engine.lab.carry.comes {
        return;
    }
    let Some(at) = now(engine) else { return };
    let title = engine.map_title().unwrap_or_else(|| "Реплей".to_owned());
    let when = crate::engine_lessons::time(engine, at);
    let shown = engine.look_at.unwrap_or_else(|| { let at = engine.shared.talk.cameras().shown.at; [at[0], at[1]] });
    engine.lab.carry.comes = true;
    engine.lab.carry.said = "Забираю бой…".to_owned();
    course::with_file(engine, |file| Command::Arena { save: true, file }, move |engine, text| {
        engine.lab.carry.comes = false;
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let all = things(&lines);
        let chosen: Vec<[f32; 2]> = all.iter().filter(|thing| thing.is_hero && only.contains(&thing.player)).map(|thing| thing.at).collect();
        let middle = if chosen.is_empty() { middle(&all, shown, engine.lab.carry.around) } else { [0, 1].map(|k| chosen.iter().map(|at| at[k]).sum::<f32>() / chosen.len() as f32) };
        if chosen.is_empty() && (!only.is_empty() || !all.iter().any(|thing| thing.is_hero && far(thing.at, middle) <= engine.lab.carry.around)) {
            engine.lab.carry.said = "Рядом с этим местом нет живых героев. Наведите камеру на бой и повторите".to_owned();
            return;
        }
        let names: Vec<&str> = only.iter().map(|player| engine.lessons.match_.names[usize::from(*player).min(10)].as_str()).filter(|name| !name.is_empty()).collect();
        let who = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
        let kept = Kept { called: format!("{title}, {when}{who}"), middle, lines, only };
        keep(engine, &kept);
        engine.lab.carry.said = format!("{}: скопировано", kept.called);
        engine.lab.carry.kept = Some(kept);
        then(engine);
    });
}
fn keep(engine: &mut Engine, kept: &Kept) {
    let name: String = kept.called.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '.' } else { c }).collect();
    let done = std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(folder().join(format!("{name}.json")), serde_json::to_vec_pretty(kept).unwrap_or_default()));
    if let Err(why) = done {
        engine.refused = Some((format!("Бой не сохранён: {why}"), std::time::Instant::now()));
    }
    engine.lab.carry.files = None;
}
/// To the field: at once, or as soon as it is open.
fn set(engine: &mut Engine, kept: Kept) {
    let chosen = placed(engine, &kept);
    engine.lab.carry.said = format!("{}: героев {}", kept.called, chosen.heroes.len());
    engine.lab.carry.kept = Some(kept);
    if on_the_field(engine) && is_ours(engine) {
        put(engine, chosen);
        return;
    }
    engine.lab.next = Some(chosen);
    engine.lab.goes_over = true;
    if let Err(why) = engine.start_field(FIELD) {
        (engine.lab.next, engine.lab.goes_over) = (None, false);
        engine.lab.carry.said = why;
    }
}
fn placed(engine: &Engine, kept: &Kept) -> Set {
    let carry = &engine.lab.carry;
    let ground = GROUNDS[engine.lab.ground.min(GROUNDS.len() - 1)];
    let near: Vec<Thing> = things(&kept.lines).into_iter().filter(|thing| {
        let is_near = far(thing.at, kept.middle) <= carry.around;
        if thing.is_hero && !kept.only.is_empty() { kept.only.contains(&thing.player) } else { is_near && (thing.is_hero || carry.troops) }
    }).collect();
    // from the blue heroes to the red ones
    let side = |blue: bool| {
        let all: Vec<[f32; 2]> = near.iter().filter(|thing| thing.is_hero && (thing.player <= 5) == blue).map(|thing| thing.at).collect();
        (!all.is_empty()).then(|| [0, 1].map(|k| all.iter().map(|at| at[k]).sum::<f32>() / all.len() as f32))
    };
    let turn = match (side(true), side(false)) {
        (Some(blue), Some(red)) if carry.turns && far(blue, red) > 0.5 => ground.way[1].atan2(ground.way[0]) - (red[1] - blue[1]).atan2(red[0] - blue[0]),
        _ => 0.0,
    };
    let (sin, cos) = turn.sin_cos();
    let to = |at: [f32; 2]| {
        let [x, y] = [at[0] - kept.middle[0], at[1] - kept.middle[1]];
        arena_fight::nearest_open([ground.at[0] + x * cos - y * sin, ground.at[1] + x * sin + y * cos], 1.0)
    };
    let mut heroes = Vec::new();
    let mut commands = Vec::new();
    for thing in near {
        if thing.is_hero {
            heroes.push(thing.player);
        }
        commands.extend(thing.commands.into_iter().map(|command| match command {
            Command::Hero { player, hero, at, level, talents } => Command::Hero { player, hero, at: to(at), level, talents },
            Command::Unit { kind, player, at } => Command::Unit { kind, player, at: to(at) },
            Command::Move { unit, at, facing } => Command::Move { unit, at: to(at), facing: (facing + turn.to_degrees()).rem_euclid(360.0) },
            command => command,
        }));
    }
    Set { called: format!("{}. {}", kept.called, ground.name), commands, heroes }
}

pub fn page(ui: &mut egui::Ui, engine: &mut Engine) {
    let p = kit::pal(ui);
    let recording = engine.lessons.match_.recording;
    let options = |ui: &mut egui::Ui, engine: &mut Engine| {
        ui.horizontal(|ui| {
            ui.label("Место");
            egui::ComboBox::from_id_salt("fight-lab-carry-ground").width(130.0).selected_text(GROUNDS[engine.lab.ground].name).show_ui(ui, |ui| {
                for (k, ground) in GROUNDS.iter().enumerate() {
                    ui.selectable_value(&mut engine.lab.ground, k, ground.name).on_hover_text(ground.says);
                }
            });
            ui.add(egui::Slider::new(&mut engine.lab.carry.around, 10.0..=40.0).fixed_decimals(0).suffix(" кл.")).on_hover_text("Кто дальше от середины боя, остаётся в реплее");
        });
        kit::switch_row(ui, icons::USERS_THREE, "С войсками, башнями и воротами рядом", &mut engine.lab.carry.troops);
        kit::switch_row(ui, icons::ARROWS_CLOCKWISE, "Повернуть вдоль прохода, синие слева", &mut engine.lab.carry.turns);
    };
    if recording {
        ui.label(RichText::new("Остановите запись на нужном моменте и наведите камеру на бой. Герои встанут на арене так же: уровень, таланты, задания, здоровье, мана, перезарядки и временные эффекты.").size(13.0).color(p.text_secondary));
        options(ui, engine);
        let ready = now(engine).is_some() && !engine.lab.carry.comes && !engine.is_preparing();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(ready, |ui| {
                if kit::button(ui, Some(icons::EXPORT), "Перенести бой на арену", true).on_hover_text("Реплей закроется, откроется арена боёв").clicked() {
                    goes_over(engine, Vec::new());
                }
            });
            if engine.lab.carry.comes || engine.lab.carry.wanted {
                ui.spinner();
            }
        });
    } else {
        ui.label(RichText::new("Чтобы забрать новый бой, откройте реплей, остановите его на нужном моменте и нажмите здесь же «Перенести бой на арену».").size(13.0).color(p.text_secondary));
        let files = engine.lab.carry.files.get_or_insert_with(|| {
            let mut all: Vec<(std::time::SystemTime, String, PathBuf)> = std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|entry| {
                let path = entry.path();
                (path.extension()? == "json").then_some((entry.metadata().ok()?.modified().ok()?, path.file_stem()?.to_string_lossy().into_owned(), path))
            }).collect();
            all.sort_by(|a, b| b.0.cmp(&a.0));
            all.into_iter().map(|(_, name, path)| (name, path)).collect()
        }).clone();
        options(ui, engine);
        kit::menu_heading(ui, "Забранные бои");
        if files.is_empty() {
            ui.label(RichText::new("Пока ни одного").color(p.text_tertiary));
        }
        let mut opened = None;
        egui::ScrollArea::vertical().id_salt("fight lab fights").max_height(180.0).show(ui, |ui| {
            for (name, path) in &files {
                if kit::menu_item(ui, icons::SWORD, name, None, true).clicked() {
                    opened = Some(path.clone());
                }
            }
        });
        if let Some(path) = opened {
            open(engine, &path);
        }
    }
    if !engine.lab.carry.said.is_empty() {
        ui.label(RichText::new(&engine.lab.carry.said).size(12.5).color(p.text_secondary));
    }
}
fn open(engine: &mut Engine, path: &std::path::Path) {
    let kept = std::fs::read(path).map_err(|why| why.to_string()).and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).map_err(|why| why.to_string()));
    match kept {
        Ok(kept) => set(engine, kept),
        Err(why) => engine.lab.carry.said = format!("Файл боя не читается: {why}"),
    }
}

/// take | at X Y | open NAME | around N | troops on|off | turns on|off
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        ["take"] => {
            engine.send(Command::Pause);
            engine.lab.carry.wanted = true;
        }
        ["at", x, y] => engine.look_at = Some([x.parse().map_err(|_| "x")?, y.parse().map_err(|_| "y")?]),
        ["open", name @ ..] => open(engine, &folder().join(format!("{}.json", name.join(" ")))),
        ["around", around] => engine.lab.carry.around = around.parse().map_err(|_| "a number")?,
        ["troops", on] => engine.lab.carry.troops = *on == "on",
        ["turns", on] => engine.lab.carry.turns = *on == "on",
        _ => return Err("carry take|open|around|troops|turns".into()),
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
