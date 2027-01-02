//! "Играть": the engine's picture alone on the whole screen, without the client's panels. The camera goes with the hero or, off it,
//! at the border of the screen, as the game's own does (engine_camera.rs); the hero's portrait, bars and buttons lie over the picture.
//! F11 goes in and out, Esc opens the menu. With no match open the sandbox is started.

use crate::egui::{self, Align2, Color32, Frame, Key, Pos2, Rect, Sense, Vec2, ViewportCommand};
use crate::engine_keys;
use crate::engine_ui;
use crate::engine_view::{Engine, Stage};
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::aim;
use hots_play::play::live::{Command, Target};
use hots_play::play::surface::look::{Answer, Ask};
use std::sync::Mutex;

#[derive(Default)]
pub struct Alone {
    on: bool,
    menu: bool,
    /// The window with the keys.
    keys: bool,
    /// The window with the volumes.
    sound: bool,
    /// The sandbox is to be opened as soon as the engine is there and stands idle, also when it is only starting now.
    start: bool,
    /// The first hero there is, is led as soon as it stands.
    lead: bool,
    /// The pointer is kept in the picture: its border moves the camera. Asked for again when the window gets the keys back.
    held: bool,
}
impl Alone {
    pub fn follow_start(&mut self) {
        self.lead = self.on;
    }
    pub fn on(&self) -> bool {
        self.on
    }
    /// A menu or a window of its own lies over the picture.
    pub fn busy(&self) -> bool {
        self.menu || self.keys || self.sound
    }
}

/// The button "Играть": the match that is open, else the sandbox.
pub fn start(app: &mut NativeApp) {
    app.workspace = crate::Workspace::Tactics;
    let idle = app.engine.as_ref().is_none_or(|engine| matches!(engine.stage, Stage::Starting | Stage::Idle));
    if idle && !engine_ui::has_sandbox(crate::replay_passport::own_build()) {
        return engine_ui::open_start(app); // says why there is none
    }
    app.alone = Alone { on: true, start: idle, lead: true, ..Default::default() };
    if let Some(engine) = &mut app.engine {
        engine.rig.lock = follows();
    }
}
fn leave(app: &mut NativeApp) {
    app.alone = Alone::default();
}

#[path = "engine_cursor.rs"]
mod cursor;
pub fn no_cursor() {
    cursor::none();
}
/// The game's cursor for what is under the pointer, while that is over the engine's picture.
pub fn show_the_cursor(ui: &egui::Ui, response: &egui::Response, app: &mut NativeApp, place: Rect) {
    let (at, focused) = ui.input(|input| (input.pointer.latest_pos(), input.focused));
    let Some(engine) = app.engine.as_ref().filter(|engine| focused && !engine.tactics.walk.mouse && at.is_some_and(|at| place.contains(at)) && ui.rect_contains_pointer(place)) else {
        return cursor::none();
    };
    if engine.tactics.placing.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); // the client's own: something is put on the map
        return cursor::none();
    }
    let player = if engine.sandbox && engine.tactics.unit.is_some() { engine.tactics.player } else { 0 };
    let sign = SIGNS_NOW.lock().unwrap_or_else(|error| error.into_inner()).waits;
    let panel = !response.hovered() || (engine.map.under.is_some() && !sign);
    aim::points(aim::Points { player, border: engine.rig.border(), sign, panel });
    let shown = aim::cursor().is_some_and(|cursor| cursor::show(ui.ctx(), app, &cursor));
    if !shown {
        cursor::none();
    }
}

/// What the user has set in the game's options (Variables.txt holds those that are not as the game has them at first).
pub fn setting(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(std::path::PathBuf::from(std::env::var_os("USERPROFILE")?).join("Documents/Heroes of the Storm/Variables.txt")).ok()?;
    text.lines().find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('=').map(str::to_owned))
}
/// The option that is kept with the account (the one that played last), else with the computer.
fn setting_of_the_account(name: &str) -> Option<String> {
    let text = engine_keys::last_account().and_then(|account| std::fs::read(account.join("Variables.txt")).ok());
    let text = text.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
    text.lines().find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('=').map(str::to_owned)).or_else(|| setting(name))
}
/// The option "disableminimapsmartcommand", at first off: whether the right button on the small map sends the hero.
pub fn map_sends() -> bool {
    setting_of_the_account("disableminimapsmartcommand").is_none_or(|value| value != "true")
}
/// The option "camerafollow", at first on (0x177bb0).
fn follows() -> bool {
    setting("camerafollow").is_none_or(|value| value != "false")
}

/// The signs for the allies: the plain one waits for a click, the others go to the pointer at once. What each is, the game says by its number
/// (0x74e5b0: the hotkeys 0x8d and on; -1 the plain one).
const SIGNS: [(&str, u8); 5] = [("PingSelection0", 1), ("PingSelection1", 2), ("PingSelection2", 3), ("PingSelection3", 4), ("PingSelection5", 6)];
#[derive(Default)]
struct Signs {
    /// The next click sets one.
    waits: bool,
    /// The picture of the client in which a click has set one: a map drawn after that has the same click before it.
    took: Option<u64>,
    /// Asked what is under the pointer, for which sign: None is the plain one, whose wheel opens when this key stays down.
    asked: Vec<(u64, Result<u8, &'static str>)>,
    /// The key that holds one of the game's wheels open.
    wheel: Option<&'static str>,
    /// Which of the engine's panels are held open (engine_keys::PANELS).
    panels: [bool; engine_keys::PANELS.len()],
}
static SIGNS_NOW: Mutex<Signs> = Mutex::new(Signs { waits: false, took: None, asked: Vec::new(), wheel: None, panels: [false; engine_keys::PANELS.len()] });
fn open_a_wheel(signs: &mut Signs, key: &'static str, wheel: aim::Wheel) {
    if signs.wheel.replace(key).is_some() {
        aim::hold_a_wheel(None);
    }
    aim::hold_a_wheel(Some(wheel));
}
/// The next click is the place of a sign.
pub fn a_sign_waits() -> bool {
    SIGNS_NOW.lock().unwrap_or_else(|error| error.into_inner()).waits
}
/// Whether this press on the small map is a sign's. In the client's own window it is set below; the map's own window has no wheel, there it is set at
/// once. While an ability waits for its aim the press is the ability's (0x7e71e0 wants no mode for a quick sign).
pub fn a_sign_takes(ui: Option<&egui::Ui>, engine: &mut Engine, to: [f32; 2]) -> bool {
    if !engine.sandbox || engine.tactics.unit.is_none() || engine.tactics.aiming.is_some() || engine.tactics.placing.is_some() {
        return false;
    }
    let (waited, took) = {
        let mut signs = SIGNS_NOW.lock().unwrap_or_else(|error| error.into_inner());
        (if ui.is_none() { std::mem::take(&mut signs.waits) } else { signs.waits }, signs.took)
    };
    match ui {
        Some(ui) => waited || took == Some(ui.ctx().cumulative_pass_nr()) || engine_keys::went_down(ui, "QuickPing"),
        None => {
            if waited {
                set_a_sign(engine, 0, Target::Point(to), true);
            }
            waited
        }
    }
}
fn set_a_sign(engine: &mut Engine, which: u8, target: Target, small: bool) {
    let units: Vec<u32> = engine_ui::who(engine, true).into_iter().take(1).collect();
    let order = Command::Order { units, ability: aim::PING.to_owned(), index: which, target, queued: small };
    engine.tactics.order(&order, "sign");
    engine.send(order);
}
/// The column that the build of this hero, kept in the game (TalentBuilds.txt: `Raynor=Build1|02040402040408|...`), has in this tier (from 1): a
/// byte a tier, a bit a column. None: there is no build, or nothing is chosen in it.
fn favorite(builds: &str, hero: &str, tier: u8) -> Option<u8> {
    let line = builds.lines().find_map(|line| line.trim().strip_prefix(hero)?.strip_prefix('='))?;
    let mut parts = line.split('|');
    let which: usize = parts.next()?.strip_prefix("Build")?.parse().ok()?;
    let build = parts.nth(which.checked_sub(1)?)?.trim_matches('"');
    let at = usize::from(tier.checked_sub(1)?) * 2;
    let bits = u8::from_str_radix(build.get(at..at + 2)?, 16).ok()?;
    bits.is_power_of_two().then(|| bits.trailing_zeros() as u8 + 1)
}
fn take_the_favorite(engine: &mut Engine) {
    let Some((tier, row)) = crate::engine_hero::waiting(engine) else { return };
    let kind = engine.tactics.unit.and_then(|(_, kind)| engine.seen().kinds.get(&kind).cloned());
    let Some(hero) = engine.tactics.hero_of(kind.as_ref()).cloned() else { return };
    let builds = engine_keys::last_account().and_then(|account| std::fs::read_to_string(account.join("TalentBuilds.txt")).ok()).unwrap_or_default();
    let place = favorite(&builds, &hero, tier).and_then(|column| row.iter().position(|talent| talent.column == column));
    match place {
        Some(k) => crate::engine_hero::choose_talent(engine, k as u8 + 1),
        None => crate::write_runtime_log(&format!("[ENGINE] no favorite talent of {hero} in tier {tier}")),
    }
}
/// What of the game's own commands is none of the hero's card, and what the card's buttons wait for. `at`: the pointer in the picture's pixels.
/// True: the click of this picture is taken.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, at: Option<[f32; 2]>) -> bool {
    // the game's word for it: also the attack and the plain way go to a place
    for button in &mut engine.tactics.card {
        if let Some(waits) = aim::waits_for_an_aim(&button.ability, button.index) {
            button.aims = waits;
        }
    }
    let focused = ui.input(|input| input.focused);
    if engine_keys::table_let_go(focused) {
        engine.send(Command::Key(0x09, true));
        engine.send(Command::Key(0x09, false));
    }
    let mut signs = SIGNS_NOW.lock().unwrap_or_else(|error| error.into_inner());
    for (k, (name, key, is_held)) in engine_keys::PANELS.into_iter().enumerate() {
        // some are there as long as their key is down, the others come and go with a press
        if !signs.panels[k] && engine_keys::went_down(ui, name) {
            signs.panels[k] = is_held;
            engine.send(Command::Key(key, true));
            if !is_held {
                engine.send(Command::Key(key, false));
            }
        } else if signs.panels[k] && !(focused && ui.input(|input| engine_keys::held(input, name))) {
            signs.panels[k] = false;
            engine.send(Command::Key(key, false));
        }
    }
    // the engine shows the wheel, marks what the pointer goes to and says what it was when the key is let go
    if signs.wheel.is_some_and(|name| !(focused && ui.input(|input| engine_keys::held(input, name)))) {
        signs.wheel = None;
        aim::hold_a_wheel(None);
    }
    let chosen = aim::signs();
    if !engine.sandbox || engine.tactics.unit.is_none() {
        return false;
    }
    for sign in chosen {
        set_a_sign(engine, sign.which, sign.target, sign.small);
    }
    if engine_keys::went_down(ui, "QuickHeroTalentTreeSelectionFavorite") {
        take_the_favorite(engine);
    }
    for (ask, which) in std::mem::take(&mut signs.asked) {
        match engine.told(ask) {
            Some(Answer::Under { ground, units }) => {
                let Some(target) = units.first().map(|unit| Target::Unit(*unit)).or(ground.map(Target::Place)) else { continue };
                match which {
                    Ok(which) => set_a_sign(engine, which, target, false),
                    Err(key) => open_a_wheel(&mut signs, key, aim::Wheel::Signs { target, small: false }),
                }
            }
            Some(_) => {}
            None => signs.asked.push((ask, which)),
        }
    }
    let few = signs.asked.len().saturating_sub(8); // those of a match that was closed get no answer
    signs.asked.drain(..few);
    let busy = engine.tactics.aiming.is_some() || engine.tactics.placing.is_some();
    if engine_keys::went_down(ui, "MinimapPing") {
        signs.waits = !busy;
    }
    signs.waits &= !busy; // the interface has one mode at a time
    let (left, right) = ui.input(|input| (engine_keys::button_went_down(input, engine_keys::AIM), engine_keys::button_went_down(input, engine_keys::AIM_OVER)));
    let clicked = signs.waits && left && (at.is_some() || engine.map.under.is_some());
    // over the small map the right button leads the camera meanwhile (0x7e6fc0)
    let right = right && engine.map.under.is_none();
    let over = signs.waits && (right || engine_keys::went_down(ui, engine_keys::CANCEL));
    let quick = !signs.waits && !(busy && engine.map.under.is_some()) && engine_keys::went_down(ui, "QuickPing");
    let named = SIGNS.iter().find(|sign| !busy && engine_keys::went_down(ui, sign.0)).map(|sign| sign.1);
    if clicked || over {
        signs.waits = false;
        signs.took = clicked.then(|| ui.ctx().cumulative_pass_nr());
    }
    if !busy && signs.wheel.is_none() && engine_keys::went_down(ui, "EmoteMenu") {
        open_a_wheel(&mut signs, "EmoteMenu", aim::Wheel::Emotes);
    }
    let key = if clicked { engine_keys::AIM } else { "QuickPing" };
    if let Some(which) = named.map(Ok).or((clicked || quick).then_some(Err(key))) {
        if let Some(to) = engine.map.under {
            match which {
                // the wheel stands in the picture: a map beside it has none
                Err(key) if at.is_some() => open_a_wheel(&mut signs, key, aim::Wheel::Signs { target: Target::Point(to), small: true }),
                which => set_a_sign(engine, which.unwrap_or(0), Target::Point(to), true),
            }
        } else if let Some(at) = at {
            signs.asked.push((engine.ask(Ask::Under(at)), which));
        }
    }
    clicked || (over && right) || (quick && left)
}

/// True when the whole window belongs to the engine's picture and is drawn.
pub fn show(context: &egui::Context, app: &mut NativeApp) -> bool {
    cursor::go_on(context);
    let was = app.alone.on;
    let binding = crate::engine_keys::capturing(context);
    if !binding && context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::F11)) {
        if app.alone.on {
            leave(app);
        } else {
            start(app);
        }
    }
    if app.engine_error.is_some() {
        app.alone.on = false; // the client says why
    }
    let on = app.alone.on;
    if on != was || (on && !app.alone.held) {
        let full = context.input(|input| input.viewport().fullscreen.unwrap_or(false));
        if full != on {
            context.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        }
    }
    let hold = on && !app.alone.menu && context.input(|input| input.focused);
    if hold != app.alone.held || (was && !on) {
        app.alone.held = hold;
        context.send_viewport_cmd(ViewportCommand::CursorGrab(if hold { egui::CursorGrab::Confined } else { egui::CursorGrab::None }));
    }
    if !on || app.engine.is_none() {
        return false;
    }
    if app.engine.as_ref().is_some_and(|engine| engine.stage == Stage::Idle) && std::mem::take(&mut app.alone.start) {
        engine_ui::open_start(app);
    }
    if let Some(engine) = app.engine.as_mut().filter(|engine| app.alone.lead && engine.stage == Stage::Running) {
        let led = engine.tactics.unit.is_some();
        if led || !engine.sandbox || (1..=10).any(|player| engine_ui::lead(engine, player).is_ok()) {
            app.alone.lead = false;
            engine.rig.lock = follows();
        }
    }
    let busy = |engine: &Engine| engine.tactics.aiming.is_some() || engine.tactics.placing.is_some();
    let free = !app.training.open && !context.wants_keyboard_input() && !app.engine.as_ref().is_some_and(busy);
    if !binding && free && context.input(|input| input.key_pressed(Key::Escape) || input.key_pressed(Key::F10)) {
        let closed = app.engine.as_mut().is_some_and(|engine| engine.box_of_sand.close()) || std::mem::take(&mut app.replay_list_open);
        app.alone.menu ^= !closed || app.alone.menu;
    }
    if app.training.teams && app.engine.as_ref().is_some_and(|e| e.sandbox && e.stage == Stage::Running) {
        ui::team_panels(context, app);
    }
    egui::CentralPanel::default().frame(Frame::new().fill(Color32::BLACK)).show(context, |ui| {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        engine_ui::workspace(ui, rect, &response, app);
    });
    ui::command_bar(context, app);
    ui::replay_list(context, app);
    if app.engine.as_ref().is_some_and(|engine| engine.stage == Stage::Running && engine.loading.is_none()) {
        crate::engine_console::over_the_picture(context, app);
        corner(context, app);
    }
    if app.alone.menu {
        menu(context, app);
    }
    if app.alone.keys {
        let mut open = true;
        kit::window(egui_phosphor::regular::KEYBOARD, "Управление", "engine alone keys").open(&mut open).default_size([720.0, 620.0]).vscroll(true).show(context, |ui| {
            crate::engine_keys::page(ui, app);
        });
        if !open {
            app.alone.keys = false;
        }
    }
    if app.alone.sound {
        let mut open = true;
        kit::window(egui_phosphor::regular::SPEAKER_HIGH, "Звук", "engine alone sound").open(&mut open).resizable(false).default_width(520.0).show(context, |ui| {
            crate::engine_sound::page(ui);
        });
        app.alone.sound = open;
    }
    true
}

/// The few buttons beside the portraits.
fn corner(context: &egui::Context, app: &mut NativeApp) {
    let p = ui::palette_of(app);
    egui::Area::new(egui::Id::new("engine alone corner")).order(egui::Order::Foreground).anchor(Align2::RIGHT_TOP, Vec2::new(-10.0, 10.0)).show(context, |ui| {
        kit::acrylic_frame(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if kit::icon_button(ui, icons::VIDEO_CAMERA, app.camera == crate::CameraMode::Game, true, "Вернуть игровую камеру", None).clicked() {
                    crate::engine_camera::restore_game(app);
                }
                let Some(engine) = &mut app.engine else { return };
                if kit::icon_button(ui, icons::USER_FOCUS, engine.rig.lock, true, "Камера идёт за героем", Some(&crate::engine_keys::label_of("CameraFollow"))).clicked() {
                    engine.rig.lock ^= true;
                }
                if engine.map.hero_at_its_place() {
                    crate::engine_console::hero_buttons(ui, engine);
                }
                if kit::icon_button(ui, icons::SLIDERS_HORIZONTAL, engine.box_of_sand.open, true, "Песочница", None).clicked() {
                    engine.box_of_sand.open ^= true;
                }
                if engine.sandbox {
                    crate::animations::button(ui, engine);
                    crate::engine_room::button(ui, engine);
                }
                if engine.sandbox && kit::icon_button(ui, icons::USERS, app.training.teams, true, "Команды и герои", None).clicked() {
                    app.training.teams ^= true;
                }
                if kit::icon_button(ui, icons::LIST, app.alone.menu, true, "Меню", Some("Esc")).clicked() {
                    app.alone.menu ^= true;
                }
            });
        });
    });
}

fn menu(context: &egui::Context, app: &mut NativeApp) {
    let p = ui::palette_of(app);
    let whole = context.content_rect();
    egui::Area::new(egui::Id::new("engine alone shade")).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).show(context, |ui| {
        let (rect, response) = ui.allocate_exact_size(whole.size(), Sense::click());
        ui.painter().rect_filled(Rect::from_min_size(rect.min, whole.size()), 0.0, Color32::from_black_alpha(120));
        if response.clicked() {
            app.alone.menu = false;
        }
    });
    let (mut away, mut to_scenarios) = (false, false);
    egui::Area::new(egui::Id::new("engine alone menu")).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(context, |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(300.0);
            let mut done = kit::menu_item(ui, icons::PLAY, "Продолжить", Some("Esc"), true).clicked();
            if kit::menu_item(ui, icons::VIDEO_CAMERA, "Вернуть игровую камеру", None, true).clicked() {
                crate::engine_camera::restore_game(app);
                done = true;
            }
            if let Some(engine) = &mut app.engine {
                if kit::menu_item(ui, icons::SLIDERS_HORIZONTAL, "Песочница: герой и расстановка", None, true).clicked() {
                    (engine.box_of_sand.open, done) = (true, true);
                }
                if kit::menu_item(ui, icons::USERS_THREE, "Комната: играть вместе", None, true).clicked() {
                    (engine.rooms.open, done) = (true, true);
                }
                kit::switch_row(ui, icons::USER_FOCUS, "Камера идёт за героем", &mut engine.rig.lock);
                let mut at_once = crate::engine_keys::cast_of_all() == crate::engine_keys::Cast::On;
                if kit::switch_row(ui, icons::LIGHTNING, "Быстрое применение", &mut at_once) {
                    crate::engine_keys::cast_all(if at_once { crate::engine_keys::Cast::On } else { crate::engine_keys::Cast::Off });
                }
            }
            let mut sound = crate::engine_sound::is_on();
            if kit::switch_row(ui, icons::SPEAKER_HIGH, "Звук", &mut sound) {
                crate::engine_sound::turn(sound);
            }
            if kit::menu_item(ui, icons::FADERS, "Громкость", None, true).clicked() {
                (app.alone.sound, done) = (true, true);
            }
            if kit::menu_item(ui, icons::KEYBOARD, "Управление: клавиши и наборы", None, true).clicked() {
                (app.alone.keys, done) = (true, true);
            }
            if app.engine.as_ref().is_some_and(|e| e.sandbox) && kit::menu_item(ui, icons::USERS, "Команды и герои", None, true).clicked() {
                app.training.teams ^= true;
                done = true;
            }
            if kit::menu_item(ui, icons::MAP_TRIFOLD, "Выбрать карту или арену", None, true).clicked() {
                engine_ui::open_start(app);
                done = true;
            }
            if kit::menu_item(ui, icons::FOLDER_OPEN, "Открыть реплей", None, true).clicked() {
                (app.replay_list_open, done) = (true, true);
            }
            to_scenarios = kit::menu_item(ui, icons::PUZZLE_PIECE, "Сценарии и свои карты", None, true).clicked();
            away = to_scenarios | kit::menu_item(ui, icons::ARROWS_IN, "Выйти в клиент", Some("F11"), true).clicked();
            if done {
                app.alone.menu = false;
            }
        });
    });
    if to_scenarios {
        app.workspace = crate::Workspace::Scenarios;
    }
    if away {
        leave(app);
        context.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        context.send_viewport_cmd(ViewportCommand::CursorGrab(egui::CursorGrab::None));
    }
}

#[cfg(test)]
mod tests {
    use super::favorite;
    #[test]
    fn a_build_of_the_game_is_read() {
        let builds = "Kaelthas=Build1|\"\"|\"\"|\"\"|86D5\r\nRaynor=Build2|\"\"|02040008100101|\"\"|008B\r\n";
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8].map(|tier| favorite(builds, "Raynor", tier)), [Some(2), Some(3), None, Some(4), Some(5), Some(1), Some(1), None]);
        assert_eq!((favorite(builds, "Kaelthas", 1), favorite(builds, "Ray", 1)), (None, None));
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
