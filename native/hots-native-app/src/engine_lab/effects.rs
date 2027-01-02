//! Any behavior and any effect of the game's data on anybody on the field (`Command::Buff` and `Strike` of play/live.rs, conditions.rs). The lists are the
//! data's own, read once a match in the background; what they are called is told by the button they belong to: the longest button's name their own name
//! begins with ("JainaFrostboltSlow": "JainaFrostbolt").
use super::*;
use crate::ui;
use std::time::{Duration, Instant};

/// c_behaviorCategory... of the scripts' names, what they are called, and whether a filter stands in the first row.
pub const CATEGORIES: [(&str, &str); 20] = [
    ("Stun", "Оглушение"), ("DebuffRoot", "Обездвиживание"), ("DebuffSilence", "Немота"), ("Slow", "Замедление"), ("DebuffBlind", "Ослепление"), ("Fear", "Страх"), ("Taunt", "Провокация"),
    ("Polymorph", "Превращение"), ("TimeStop", "Остановка времени"), ("DamageOverTime", "Периодический урон"), ("HealReduction", "Снижение лечения"), ("DebuffVulnerable", "Уязвимость"),
    ("Fast", "Ускорение"), ("Absorbing", "Щит"), ("Protected", "Защита"), ("BuffUnstoppable", "Неудержимость"), ("Invulnerable", "Неуязвимость"), ("BuffResistant", "Стойкость"),
    ("Evasion", "Уклонение"), ("TemporaryCloak", "Маскировка"),
];
const EFFECTS: u32 = 29; // c_gameCatalogEffect
const BUTTONS: u32 = 16; // c_gameCatalogButton
/// So many behaviors are asked for at a time: the match stands still meanwhile, for some thousandths of a second.
const AT_ONCE: u32 = 60;

#[derive(Clone, Debug)]
pub struct One {
    pub name: String,
    /// In the game's language; empty: no button of that name.
    pub called: String,
    icon: String,
    /// Seconds, 0: no end.
    pub lasts: f32,
    /// By the numbers of `CATEGORIES`.
    pub kinds: Vec<usize>,
}
pub struct Lists {
    pub behaviors: Vec<One>,
    pub effects: Vec<One>,
}
#[derive(Clone, Debug)]
struct Upon {
    name: String,
    count: i32,
    left: f32,
    by: u8,
}
#[derive(Default)]
pub struct Effects {
    lists: Option<Arc<Lists>>,
    to_come: Option<Receiver<Lists>>,
    /// Whom it is put on, and by whom (0: by himself).
    on: u8,
    by: u8,
    count: i32,
    lasts: f32,
    strikes: bool,
    search: String,
    kind: Option<usize>,
    upon: Vec<Upon>,
    asked: Option<(u64, Instant)>,
}
impl Effects {
    pub fn forget(&mut self) {
        *self = Self { count: self.count, lasts: self.lasts, ..Self::default() };
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "behaviors": self.lists.as_ref().map(|lists| lists.behaviors.len()), "effects": self.lists.as_ref().map(|lists| lists.effects.len()),
            "named": self.lists.as_ref().map(|lists| lists.behaviors.iter().filter(|one| !one.called.is_empty()).count()),
            "on": self.on, "by": self.by, "upon": self.upon.iter().map(|one| format!("{} x{} {:.1} by {}", one.name, one.count, one.left, one.by)).collect::<Vec<_>>(),
        })
    }
}

/// The longest button this name begins with; `all` in the order of the letters.
fn button_of<'a>(all: &'a [(String, String, String)], name: &str) -> Option<&'a (String, String, String)> {
    let mut end = all.partition_point(|button| button.0.as_str() <= name);
    // each one before it that this name begins with is shorter than the last such one
    while end > 0 {
        let button = &all[end - 1];
        if name.starts_with(&button.0) {
            return Some(button);
        }
        // nothing before the common beginning can fit any more
        let common = button.0.bytes().zip(name.bytes()).take_while(|(a, b)| a == b).count();
        if common < 4 {
            return None;
        }
        end = all[..end].partition_point(|button| button.0.as_str() <= &name[..common]);
    }
    None
}
fn read(shared: &hots_play::play::surface::Shared) -> Option<Lists> {
    let list = |ask: Ask| if let Some(Answer::List(list)) = engine_ui::answers(shared, vec![ask])?.pop() { Some(list) } else { None };
    let texts = |asks: Vec<Ask>| -> Option<Vec<String>> { Some(engine_ui::answers(shared, asks)?.into_iter().map(|answer| if let Answer::Text(text) = answer { text } else { String::new() }).collect()) };
    let mut ids = list(Ask::Entries(BUTTONS))?;
    ids.retain(|id| id.len() > 3);
    ids.sort_unstable();
    let names = texts(ids.iter().map(|id| Ask::Text(format!("Button/Name/{id}"))).collect())?;
    let named: Vec<(String, String)> = ids.into_iter().zip(names).filter(|(_, name)| !name.is_empty()).collect();
    let icons = texts(named.iter().map(|(id, _)| Ask::Field(BUTTONS, id.clone(), "Icon".into())).collect())?;
    let buttons: Vec<(String, String, String)> = named.into_iter().zip(icons).map(|((id, name), icon)| (id, name, icon)).collect();
    let one = |name: &str, lasts: &str, icon: &str, kinds: &str| {
        let button = button_of(&buttons, name);
        One {
            name: name.to_owned(), called: button.map(|button| button.1.clone()).unwrap_or_default(), lasts: lasts.parse().unwrap_or(0.0),
            // most behaviors have only the picture all of them begin with
            icon: button.map(|button| button.2.clone()).filter(|icon| !icon.is_empty()).unwrap_or_else(|| icon.to_owned()),
            kinds: kinds.split(',').filter_map(|kind| CATEGORIES.iter().position(|category| category.0 == kind)).collect(),
        }
    };
    let of: Vec<String> = CATEGORIES.iter().map(|category| category.0.to_owned()).collect();
    let (mut from, mut behaviors) = (1, Vec::new());
    loop {
        let told = list(Ask::Conditions { from, many: AT_ONCE, of: of.clone() })?;
        let many: u32 = told.first()?.parse().ok()?;
        behaviors.extend(told[1..].iter().filter_map(|line| if let [name, lasts, icon, kinds] = line.split('\t').collect::<Vec<_>>()[..] { Some(one(name, lasts, icon, kinds)) } else { None }));
        from += AT_ONCE;
        if from > many {
            break;
        }
    }
    // what does something and has a name comes before the helpers of the game's scripts
    behaviors.sort_by_key(|one: &One| (one.kinds.is_empty(), one.called.is_empty(), one.lasts <= 0.0));
    let mut effects = list(Ask::Entries(EFFECTS))?.iter().map(|name| one(name, "", "", "")).collect::<Vec<One>>();
    effects.sort_by_key(|one| one.called.is_empty());
    Some(Lists { behaviors, effects })
}

/// The lists, for whoever needs them; None: they are being read.
pub fn lists(engine: &mut Engine) -> Option<Arc<Lists>> {
    if engine.lab.effects.lists.is_none() && engine.is_ready() {
        match &engine.lab.effects.to_come {
            None => engine.lab.effects.to_come = Some(engine_ui::in_the_background(engine, read)),
            Some(told) => match told.try_recv() {
                Ok(lists) => {
                    engine.lab.effects.lists = Some(Arc::new(lists));
                    engine.lab.effects.to_come = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => engine.lab.effects.to_come = None,
            },
        }
    }
    engine.lab.effects.lists.clone()
}
pub fn poll(engine: &mut Engine) {
    if engine.lab.page != Page::Effects {
        return;
    }
    lists(engine);
    let there = there(engine);
    if !there.contains(&engine.lab.effects.on) {
        engine.lab.effects.on = Some(engine.tactics.player).filter(|player| there.contains(player)).or(there.first().copied()).unwrap_or(0);
        engine.lab.effects.upon.clear();
    }
    if !there.contains(&engine.lab.effects.by) {
        engine.lab.effects.by = 0;
    }
    if let Some((ask, _)) = engine.lab.effects.asked {
        if let Some(Answer::List(list)) = engine.told(ask) {
            engine.lab.effects.upon = list.iter().filter_map(|line| {
                let [name, count, left, _, by] = line.split('\t').collect::<Vec<_>>()[..] else { return None };
                Some(Upon { name: name.to_owned(), count: count.parse().ok()?, left: left.parse().ok()?, by: by.parse().ok()? })
            }).collect();
            engine.lab.effects.asked = None;
        }
    }
    let is_old = engine.lab.effects.asked.is_none_or(|(_, at)| at.elapsed() > Duration::from_secs(3));
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if is_old && last.is_none_or(|at| at.elapsed() > Duration::from_millis(200)) {
        if let Some(unit) = engine_ui::hero_of_player(engine, engine.lab.effects.on) {
            engine.lab.effects.asked = Some((engine.ask(Ask::Upon(unit)), Instant::now()));
            *last = Some(Instant::now());
        }
    }
}

fn give(engine: &mut Engine, name: &str, strikes: bool) {
    let Some(unit) = engine_ui::hero_of_player(engine, engine.lab.effects.on) else { return };
    let (by, count, lasts) = (engine.lab.effects.by, engine.lab.effects.count.max(1), engine.lab.effects.lasts);
    engine.send(if strikes { Command::Strike { unit, effect: name.to_owned(), by } } else { Command::Buff { unit, name: name.to_owned(), by, count, lasts } });
}

pub fn page(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = kit::pal(ui);
    let Some(engine) = &app.engine else { return };
    let there = there(engine);
    if there.is_empty() {
        ui.label(RichText::new("На поле нет героев. Расставьте их на вкладке «Стороны» или добавьте в строке героев сверху.").color(p.text_secondary));
        return;
    }
    let all: Vec<(u8, usize)> = there.iter().map(|player| (*player, engine_ui::hero_index(engine, *player))).collect();
    let (mut on, mut by) = (engine.lab.effects.on, engine.lab.effects.by);
    faces(ui, app, "На кого", &all, &mut on, None);
    faces(ui, app, "От кого", &all, &mut by, Some("сам"));
    let Some(engine) = &mut app.engine else { return };
    if on != engine.lab.effects.on {
        engine.lab.effects.upon.clear();
    }
    (engine.lab.effects.on, engine.lab.effects.by) = (on, by);
    let upon = engine.lab.effects.upon.clone();
    let lists = engine.lab.effects.lists.clone();
    let find = |name: &str| lists.as_ref().and_then(|lists| lists.behaviors.iter().find(|one| one.name == name));
    // what has no end came with the hero, its talents and the map: it is told, not shown one by one
    let (with_end, without): (Vec<&Upon>, Vec<&Upon>) = upon.iter().partition(|one| one.left > 0.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Сейчас действует:").size(12.5).color(p.text_secondary));
        if with_end.is_empty() {
            ui.label(RichText::new("ничего временного").size(12.5).color(p.text_tertiary));
        }
        for one in with_end {
            let called = find(&one.name).map(|one| one.called.clone()).filter(|called| !called.is_empty()).unwrap_or_else(|| one.name.clone());
            let times = if one.count > 1 { format!(" ×{}", one.count) } else { String::new() };
            if kit::button(ui, Some(icons::X), &format!("{called}{times}, {:.1} с", one.left), false).on_hover_text(format!("{}\nСнять", one.name)).clicked() {
                if let Some(unit) = engine_ui::hero_of_player(engine, on) {
                    engine.send(Command::Buff { unit, name: one.name.clone(), by: 0, count: 0, lasts: 0.0 });
                }
            }
        }
        if !without.is_empty() {
            let names: Vec<&str> = without.iter().map(|one| one.name.as_str()).collect();
            ui.label(RichText::new(format!("и {} постоянных", without.len())).size(12.5).color(p.text_tertiary)).on_hover_text(names.join("\n"));
        }
    });
    let effects = &mut engine.lab.effects;
    ui.horizontal(|ui| {
        kit::segmented(ui, "fight-lab-strikes", &mut effects.strikes, &[(false, "Состояния", None), (true, "Удары и лечение", None)]);
        ui.add(egui::TextEdit::singleline(&mut effects.search).hint_text("Название или имя в данных игры").desired_width(ui.available_width() - 8.0));
    });
    if !effects.strikes {
        ui.horizontal(|ui| {
            effects.count = effects.count.max(1);
            ui.label(RichText::new("Стаков").size(12.5).color(p.text_secondary));
            ui.add(egui::DragValue::new(&mut effects.count).range(1..=100));
            ui.add_space(8.0);
            ui.label(RichText::new("Секунд").size(12.5).color(p.text_secondary));
            ui.add(egui::DragValue::new(&mut effects.lasts).range(0.0..=600.0).speed(0.25).custom_formatter(|x, _| if x <= 0.0 { "как в игре".into() } else { format!("{x:.1}") }));
            ui.add_space(8.0);
            egui::ComboBox::from_id_salt("fight-lab-kind").width(160.0).selected_text(effects.kind.map_or("Любые", |kind| CATEGORIES[kind].1)).show_ui(ui, |ui| {
                ui.selectable_value(&mut effects.kind, None, "Любые");
                for (k, (_, label)) in CATEGORIES.iter().enumerate() {
                    ui.selectable_value(&mut effects.kind, Some(k), *label);
                }
            });
        });
    }
    let Some(lists) = lists else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Читаю эффекты из данных игры…");
        });
        return;
    };
    let needle = effects.search.trim().to_lowercase();
    let (strikes, kind) = (effects.strikes, effects.kind);
    // nothing chosen: what belongs to the one who gives it, or to the one who gets it
    let hero = if by == 0 { on } else { by };
    let own = engine_ui::in_the_data(engine, all.iter().find(|one| one.0 == hero).map_or(0, |one| one.1)).map(|hero| hero.id.clone()).unwrap_or_default();
    let all = if strikes { &lists.effects } else { &lists.behaviors };
    let shown: Vec<&One> = all.iter().filter(|one| {
        let is_kind = strikes || kind.is_none_or(|kind| one.kinds.contains(&kind));
        let is_found = if needle.is_empty() { !strikes && kind.is_some() || one.name.starts_with(&own) } else { one.called.to_lowercase().contains(&needle) || one.name.to_lowercase().contains(&needle) };
        is_kind && is_found
    }).collect();
    ui.label(RichText::new(if needle.is_empty() && (strikes || kind.is_none()) { format!("Эффекты героя, {}", shown.len()) } else { format!("Найдено {}", shown.len()) }).size(12.5).color(p.text_secondary));
    let mut taken = None;
    const ROW: f32 = 34.0;
    egui::ScrollArea::vertical().id_salt("fight lab effects").max_height(260.0).auto_shrink([false, false]).show_rows(ui, ROW, shown.len(), |ui, rows| {
        for one in &shown[rows] {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW - ui.spacing().item_spacing.y.min(6.0)), egui::Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(rect, 5.0, p.control_hover);
            }
            let picture = egui::Rect::from_min_size(rect.min + Vec2::new(4.0, 1.0), Vec2::splat(rect.height() - 2.0));
            if let Some(icon) = (!one.icon.is_empty()).then(|| ui::ability_icon_id(ui.ctx(), app, &one.icon)).flatten() {
                ui.painter().image(icon, picture, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            let title = if one.called.is_empty() { &one.name } else { &one.called };
            let half = rect.width() * 0.42;
            let middle = rect.center().y;
            let font = |size: f32| egui::FontId::proportional(size);
            kit::line(ui.painter(), egui::Pos2::new(picture.right() + 8.0, middle - 8.0), title, font(13.5), p.text, half - 44.0);
            kit::line(ui.painter(), egui::Pos2::new(rect.left() + half, middle - 7.0), if one.called.is_empty() { "" } else { &one.name }, font(11.5), p.text_tertiary, rect.width() - half - 64.0);
            if one.lasts > 0.0 {
                ui.painter().text(egui::Pos2::new(rect.right() - 8.0, middle), egui::Align2::RIGHT_CENTER, format!("{} с", one.lasts), font(12.0), p.text_secondary);
            }
            let kinds: Vec<&str> = one.kinds.iter().map(|kind| CATEGORIES[*kind].1).collect();
            if response.on_hover_text(if kinds.is_empty() { one.name.clone() } else { format!("{}\n{}", one.name, kinds.join(", ")) }).clicked() {
                taken = Some(one.name.clone());
            }
        }
    });
    if let (Some(name), Some(engine)) = (taken, &mut app.engine) {
        give(engine, &name, strikes);
        if !engine.playing {
            // the match stands: it is there, and is seen as soon as it goes on
            engine.arena.said = None;
        }
    }
}
/// A row of heroes to choose from; `nobody`: what stands for number 0.
fn faces(ui: &mut egui::Ui, app: &NativeApp, label: &str, all: &[(u8, usize)], chosen: &mut u8, nobody: Option<&str>) {
    const SIDE: f32 = 32.0;
    let p = kit::pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.add_sized(Vec2::new(62.0, SIDE), egui::Label::new(RichText::new(label).size(12.5).color(p.text_secondary)));
        let ring = |ui: &egui::Ui, rect: egui::Rect| { ui.painter().rect_stroke(rect.expand(1.0), 7.0, egui::Stroke::new(2.5f32, p.accent), egui::StrokeKind::Outside); };
        if let Some(nobody) = nobody {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(44.0, SIDE), egui::Sense::click());
            ui.painter().rect_filled(rect, 6.0, p.control_hover);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, nobody, egui::FontId::proportional(12.5), p.text);
            if *chosen == 0 {
                ring(ui, rect);
            }
            if response.clicked() {
                *chosen = 0;
            }
        }
        for (player, hero) in all {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIDE), egui::Sense::click());
            portrait(ui, app, *hero, rect, if *player <= 5 { p.team_blue } else { p.team_red });
            if chosen == player {
                ring(ui, rect);
            }
            if response.on_hover_text(hero_catalog::hero(*hero).map_or("", |hero| hero.name.as_str())).clicked() {
                *chosen = *player;
            }
        }
    });
}

/// on PLAYER | by PLAYER | count N | lasts SECONDS | search WORDS | give NAME | strike NAME | kind N|-
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    fn number<T: std::str::FromStr>(word: &str) -> Result<T, String> { word.parse().map_err(|_| format!("{word}: not a number")) }
    match words {
        ["on", player] => engine.lab.effects.on = number(player)?,
        ["by", player] => engine.lab.effects.by = number(player)?,
        ["count", count] => engine.lab.effects.count = number(count)?,
        ["lasts", lasts] => engine.lab.effects.lasts = number(lasts)?,
        ["kind", kind] => engine.lab.effects.kind = kind.parse().ok().filter(|kind| *kind < CATEGORIES.len()),
        ["strikes", on] => engine.lab.effects.strikes = *on == "on",
        ["search", rest @ ..] => engine.lab.effects.search = rest.join(" "),
        ["give", name] => give(engine, name, false),
        ["strike", name] => give(engine, name, true),
        _ => return Err("upon on|by|count|lasts|kind|strikes|search|give|strike".into()),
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
