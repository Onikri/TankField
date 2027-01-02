//! The hero's panel at the place the game has it (play/watched.rs): the engine draws the portrait, the bars and the buttons, the client
//! only knows where they lie. A press on a button there is a press on the client's own. The hints are the interface's own too: the engine
//! hears where the pointer is over the picture (play/tips.rs), and of the presses into the table that Tab opens and closes.

use crate::egui::{self, Align2, Color32, Event, FontId, PopupAnchor, Pos2, Rect, RichText, Sense, Vec2};
use crate::engine_ui;
use crate::engine_view::{Engine, Stage};
use crate::ui::kit;
use crate::NativeApp;
use hots_play::play::{
    live::Command,
    surface::look::{Answer, Ask, Talent},
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const VK_TAB: u8 = 9;
/// The number of a button of the game's panel (gamehotkeys.txt, UI/Hotkey/CommandButton00 and on, InventoryButtonUse0 to 5) and the slot of
/// the hero's card in it.
const BUTTONS: [(u8, &str); 16] = [
    (0, "Ability1"), (1, "Ability2"), (2, "Ability3"), (3, "Heroic"), (4, "Mount"), (5, "Trait"),
    (10, "Attack"), (11, "Stop"), (12, "Hold"), (13, "Hearth"),
    (30, "Active1"), (31, "Active2"), (32, "Active3"), (33, "Active4"), (34, "Active5"), (35, "Active6"),
];

struct Tip {
    name: String,
    text: String,
    known: bool,
    asked: Option<u64>,
    since: Instant,
}
#[derive(Default)]
pub struct Panel {
    /// Whom the engine was last told to look at.
    watched: Option<u8>,
    /// So often Tab was pressed since the engine was last told.
    tabs: u32,
    tips: HashMap<(String, u8), Tip>,
    /// The last press into the table, until the engine says what it hit.
    pressed: Option<u64>,
    /// When a button was pressed that only gives orders of one's own, while a recording runs.
    refused: Option<(Instant, u8)>,
    /// Where the engine's picture lies in the window.
    whole: Option<Rect>,
    /// The interface's part whose hint the engine shows, for the automation.
    over: String,
    /// The last text shown, or what the last press into the table hit, for the automation.
    said: String,
}
impl Panel {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"watched": self.watched, "over": self.over, "said": self.said})
    }
}

/// Name and text as the game would show them for this player now; asked for anew as long as they are looked at, a level changes them.
pub fn tip(engine: &mut Engine, face: &str, player: u8) -> Option<(String, String)> {
    let key = (face.to_owned(), player);
    let mut tip = engine.hero.tips.remove(&key).unwrap_or(Tip { name: String::new(), text: String::new(), known: false, asked: None, since: Instant::now() });
    if let Some(Answer::Tooltip { name, text }) = tip.asked.and_then(|ask| engine.told(ask)) {
        (tip.name, tip.text, tip.known, tip.asked) = (name, text, true, None);
    }
    if tip.asked.is_none() && (!tip.known || tip.since.elapsed() > Duration::from_secs(1)) {
        tip.asked = Some(engine.ask(Ask::Tooltip { button: face.to_owned(), player }));
        tip.since = Instant::now();
    }
    let told = tip.known.then(|| (tip.name.clone(), tip.text.clone()));
    engine.hero.tips.insert(key, tip);
    told
}
/// The text in a hint: the name, the key, what it does.
pub fn show_tip(ui: &mut egui::Ui, engine: &mut Engine, face: &str, player: u8, hotkey: &str) {
    let p = kit::pal(ui);
    ui.set_max_width(360.0);
    let Some((name, text)) = tip(engine, face, player) else {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
        ui.label(RichText::new("…").color(p.text_secondary));
        return;
    };
    ui.horizontal(|ui| {
        ui.label(kit::semibold(if name.is_empty() { face } else { &name }, 14.5).color(p.text));
        if !hotkey.is_empty() {
            ui.label(RichText::new(hotkey).size(12.0).color(p.gold));
        }
    });
    if !text.is_empty() {
        ui.label(RichText::new(&text).size(13.0).color(p.text));
    }
    engine.hero.said = format!("{name}: {text}");
}

/// Tab belongs to the game's table, not to egui's way from field to field; told before egui sees the keys.
pub fn keys(context: &egui::Context, app: &mut NativeApp, raw: &mut egui::RawInput) {
    let shown = app.alone.on() || matches!(app.workspace, crate::Workspace::Tactics | crate::Workspace::Replay);
    if app.alone.busy() || crate::engine_keys::capturing(context) { return; }
    let Some(engine) = &mut app.engine else { return };
    if !shown || engine.stage != Stage::Running || !raw.focused {
        return;
    }
    if crate::map_editor::is_editing(engine) {
        if !context.wants_keyboard_input() { crate::map_editor::raw_keys(engine, raw); }
        return;
    }
    if let Some(id) = context.memory(|m| m.focused()) {
        if egui::TextEdit::load_state(context, id).is_some() { return; }
        if raw.events.iter().any(|event| matches!(event, Event::Key { pressed: true, .. })) {
            context.memory_mut(|m| m.surrender_focus(id));
        }
    }
    raw.events.retain(|event| match event {
        Event::Key { pressed, repeat, modifiers, .. } if crate::engine_keys::is_of("HeroLeaderPanel", event, *modifiers) => {
            engine.hero.tabs += u32::from(*pressed && !*repeat);
            false
        }
        _ => true,
    });
}

/// The lowest tier whose level is reached and that has no talent yet: what the quick choice is about.
pub fn waiting(engine: &Engine) -> Option<(u8, Vec<Talent>)> {
    let (tree, state) = (&engine.tactics.tree, &engine.tactics.state);
    let is_open = |tier: u8| tree.iter().any(|talent| talent.tier == tier && i32::from(talent.level) <= state.level) && !tree.iter().any(|talent| talent.tier == tier && state.talents.contains(&talent.name));
    let tier = (1..=7).find(|tier| is_open(*tier))?;
    let mut row: Vec<Talent> = tree.iter().filter(|talent| talent.tier == tier).cloned().collect();
    row.sort_by_key(|talent| talent.column);
    Some((tier, row))
}
/// The talent that stands at this place (1 to 5) of that tier.
pub fn choose_talent(engine: &mut Engine, place: u8) {
    let Some((tier, row)) = waiting(engine).filter(|_| engine.sandbox) else { return };
    let Some(talent) = row.get(usize::from(place).wrapping_sub(1)) else { return };
    let command = Command::Talent { player: engine.tactics.player, talent: format!("{tier}:{}", talent.column), on: true };
    engine.tactics.state.talents.push(talent.name.clone()); // the next press is about the next tier, whether the engine has answered or not
    engine.tactics.order(&command, "quick");
    engine.send(command);
}
/// As long as the key for it is held (at first Control): the talents that can be taken now, above the hero's buttons.
pub fn quick_talents(ui: &egui::Ui, app: &mut NativeApp, over: Rect) {
    let Some(engine) = &app.engine else { return };
    if !engine.sandbox || ui.ctx().wants_keyboard_input() || !ui.input(|input| input.focused && crate::engine_keys::held(input, "QuickHeroTalentTreeSelection")) {
        return;
    }
    let Some((_, row)) = waiting(engine) else { return };
    let (player, up) = (engine.tactics.player, above_the_buttons(engine).max(40.0) + 18.0);
    let level = row.first().map_or(0, |talent| talent.level);
    let mut chosen = None;
    egui::Area::new(egui::Id::new("engine quick talents")).order(egui::Order::Foreground).pivot(Align2::CENTER_BOTTOM).fixed_pos(over.center_bottom() - Vec2::new(0.0, up)).show(ui.ctx(), |ui| {
        let p = kit::pal(ui);
        kit::acrylic_frame(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(kit::semibold(level.to_string(), 20.0).color(p.gold));
                for (k, talent) in row.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(64.0, 78.0), Sense::click());
                    let square = Rect::from_min_size(rect.min + Vec2::new(4.0, 0.0), Vec2::splat(56.0));
                    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    if let Some(icon) = crate::ui::ability_icon_id(ui.ctx(), app, &talent.icon) {
                        ui.painter().image(icon, square.shrink(6.0), whole, Color32::WHITE);
                    }
                    if let Some(frame) = crate::ui::hud_texture_id(ui.ctx(), app, if response.hovered() { "talent-chosen" } else { "talent-available" }) {
                        ui.painter().image(frame, square, whole, Color32::WHITE);
                    }
                    let key = crate::engine_keys::label_of(QUICK[k.min(4)]);
                    ui.painter().text(rect.center_bottom(), Align2::CENTER_BOTTOM, key, FontId::proportional(12.0), p.text_secondary);
                    let response = response.on_hover_ui(|ui| {
                        if let Some(engine) = &mut app.engine {
                            show_tip(ui, engine, &talent.face, player, "");
                        }
                    });
                    if response.clicked() {
                        chosen = Some(k as u8 + 1);
                    }
                }
            });
        });
    });
    if let (Some(engine), Some(place)) = (&mut app.engine, chosen) {
        choose_talent(engine, place);
    }
}
const QUICK: [&str; 5] = [
    "QuickHeroTalentTreeSelection0", "QuickHeroTalentTreeSelection1", "QuickHeroTalentTreeSelection2", "QuickHeroTalentTreeSelection3", "QuickHeroTalentTreeSelection4",
];

/// The engine hears whose panel is wanted, and of Tab: a press opens the table, the next one closes it.
pub fn go_on(engine: &mut Engine) {
    let wanted = if engine.map.hero_at_its_place() && engine.tactics.unit.is_some() { engine.tactics.player } else { 0 };
    if engine.hero.watched != Some(wanted) {
        engine.hero.watched = Some(wanted);
        engine.send(Command::Watch(wanted));
    }
    for _ in 0..std::mem::take(&mut engine.hero.tabs) {
        engine.send(Command::Key(VK_TAB, true));
        engine.send(Command::Key(VK_TAB, false));
    }
}

/// The panel in the whole picture, which lies at `whole` with `size` pixels: its presses and hints.
pub fn in_the_picture(ui: &mut egui::Ui, engine: &mut Engine, whole: Rect, size: Vec2) {
    engine.hero.whole = Some(whole);
    let layout = engine.shared.talk.layout();
    let place = |[left, top, right, bottom]: [f32; 4]| {
        let at = |x: f32, y: f32| whole.min + Vec2::new(x, y) / size * whole.size();
        Rect::from_min_max(at(left, top), at(right, bottom)).intersect(ui.clip_rect())
    };
    // a window of the client over the picture has the pointer first
    let pointer = ui.ctx().pointer_hover_pos().filter(|at| ui.ctx().layer_id_at(*at).is_none_or(|layer| layer == ui.layer_id()));
    let pointer = if engine.tactics.walk.mouse { Some(whole.center()) } else { pointer };
    let is_over = |rect: &Rect| pointer.is_some_and(|at| rect.contains(at));
    engine.shared.talk.point(pointer.filter(|at| whole.intersect(ui.clip_rect()).contains(*at)).map(|at| ((at - whole.min) / whole.size() * size).into()));
    engine.hero.over = layout.over.clone();
    if let Some(Answer::Text(hit)) = engine.hero.pressed.and_then(|ask| engine.told(ask)) {
        (engine.hero.said, engine.hero.pressed) = (hit, None);
    }
    if let Some(panel) = layout.hero.as_ref().filter(|_| engine.hero.watched != Some(0)) {
        // the world does not hear the presses into the panel
        for (part, at) in [("bars", panel.bars), ("portrait", panel.portrait)] {
            let response = ui.interact(place(at), ui.id().with(("engine hero", part)), Sense::click());
            if part == "portrait" && response.clicked() {
                engine.focus = engine.tactics.unit.map(|(tag, _)| tag);
            }
        }
        let new = engine.tactics.tree.iter().any(|talent| {
            i32::from(talent.level) <= engine.tactics.state.level && !engine.tactics.tree.iter().any(|other| other.tier == talent.tier && engine.tactics.state.talents.contains(&other.name))
        });
        if let Some(at) = panel.new_talents.filter(|_| new) {
            if ui.interact(place(at), ui.id().with("engine new talents"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                engine.box_of_sand.turn_talents();
            }
        }
        for (number, at) in &panel.buttons {
            let Some((_, slot)) = BUTTONS.iter().find(|button| button.0 == *number) else { continue };
            let rect = place(*at);
            let response = ui.interact(rect, ui.id().with(("engine button", number)), Sense::click());
            let Some(k) = engine_ui::button_of(engine, slot) else { continue };
            if response.clicked() && !engine.sandbox {
                engine.hero.refused = Some((Instant::now(), *number));
            }
            if engine.hero.refused.is_some_and(|(since, which)| which == *number && since.elapsed() < Duration::from_secs(3)) && is_over(&rect) {
                hint(ui, rect, |ui| {
                    ui.label("Идёт запись. Чтобы играть самому, включите «Свои приказы»");
                });
            }
            if response.clicked() && engine.sandbox {
                let queued = ui.input(crate::engine_keys::queued);
                engine_ui::press_button(engine, k, queued);
            }
        }
    }
    let groups = layout.hero.as_ref().filter(|_| engine.hero.watched != Some(0)).map(|panel| &panel.groups);
    for (number, at) in groups.into_iter().flatten() {
        if ui.interact(place(*at), ui.id().with(("engine group", number)), Sense::click()).clicked() {
            engine_ui::call_a_group(engine, *number);
        }
    }
    // the table lies over all of it
    if let Some(at) = layout.table {
        let response = ui.interact(place(at), ui.id().with("engine table"), Sense::click());
        if let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked()) {
            engine.hero.pressed = Some(engine.ask(Ask::Press(((at - whole.min) / whole.size() * size).into())));
        }
    }
}
/// A word of the client's own beside a place of the picture.
fn hint(ui: &egui::Ui, rect: Rect, show: impl FnOnce(&mut egui::Ui)) {
    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), ui.id().with("engine hint"), PopupAnchor::ParentRect(rect)).gap(8.0).show(show);
}
/// How high above the picture's lower edge the game's buttons begin: what the client puts there stands above them.
pub fn above_the_buttons(engine: &Engine) -> f32 {
    let (Some(whole), Some(size)) = (engine.hero.whole, engine.picture_size()) else { return 0.0 };
    let hero = engine.shared.talk.layout().hero.filter(|_| engine.hero.watched.is_some_and(|player| player != 0));
    let top = hero.and_then(|panel| panel.buttons.iter().map(|button| button.1[1]).reduce(f32::min));
    top.map_or(0.0, |top| (size.y - top) / size.y * whole.height())
}
/// The places of the window the automation can put the pointer to: `slot NAME`, `portrait`, `group NUMBER`, `talent PLAYER CELL` (0 to 6),
/// `table X Y` (parts of the open table's width and height).
pub fn spot(engine: &Engine, words: &[&str]) -> Option<Pos2> {
    let (layout, size, whole) = (engine.shared.talk.layout(), engine.picture_size()?, engine.hero.whole?);
    let place = match words {
        ["slot", slot] => {
            let number = BUTTONS.iter().find(|button| button.1 == *slot)?.0;
            layout.hero?.buttons.iter().find(|button| button.0 == number)?.1
        }
        ["portrait"] => layout.hero?.portrait,
        ["group", number] => layout.hero?.groups.iter().find(|group| Some(group.0) == number.parse().ok())?.1,
        ["table", x, y] => {
            let [left, top, right, bottom] = layout.table?;
            let at = [left + (right - left) * x.parse::<f32>().ok()?, top + (bottom - top) * y.parse::<f32>().ok()?];
            [at[0], at[1], at[0], at[1]]
        }
        ["talent", player, k] => {
            let player: u8 = player.parse().ok()?;
            let cells: Vec<_> = layout.talents.iter().filter(|cell| cell.player == player).collect();
            // those of the table come last
            cells[cells.len().checked_sub(7)?..].get(k.parse::<usize>().ok()?)?.place
        }
        _ => return None,
    };
    Some(whole.min + Vec2::new(place[0] + place[2], place[1] + place[3]) / 2.0 / size * whole.size())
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
