//! Two versions of the game side by side: what numbers of the balance differ, and what comes of it in the same trials (replay-analytics, patches.rs).
//! Two engines of their own do it, one of each version; the client's own goes on meanwhile. What was found is kept as a file.
use super::*;
use crate::analysis::run;
use replay_analytics::patches::{percent, Compared, Pair};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Whom {
    #[default]
    Changed,
    One,
    Nobody,
}
pub struct Patches {
    /// The old one and the new one; 0: not chosen yet.
    of: [u32; 2],
    whom: Whom,
    hero: usize,
    duels: u32,
    run: Option<run::Patches>,
    /// What is known of these two versions, once it was looked for.
    known: Option<([u32; 2], Option<Compared>)>,
    failed: String,
    shown: String,
}
impl Default for Patches {
    fn default() -> Self {
        Self { of: [0; 2], whom: Whom::Changed, hero: 0, duels: 5, run: None, known: None, failed: String::new(), shown: String::new() }
    }
}
impl Patches {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "of": self.of, "runs": self.run.as_ref().map(|run| (run.done(), run.waits(), run.begun.elapsed().as_secs())), "failed": self.failed,
            "known": self.known.as_ref().and_then(|known| known.1.as_ref()).map(|all| (all.changed.len(), all.trials.len(), all.failed.len())) })
    }
}

pub fn poll(engine: &mut Engine) {
    let patches = &mut engine.lab.patches;
    if let Some(ended) = patches.run.as_ref().and_then(run::Patches::ended) {
        patches.run = None;
        patches.known = None;
        patches.failed = ended.err().unwrap_or_default();
    }
    if patches.known.as_ref().is_none_or(|known| known.0 != patches.of) {
        let [old, new] = patches.of;
        let read = || serde_json::from_slice(&std::fs::read(run::patches_of(old, new)).ok()?).ok();
        patches.known = Some((patches.of, if old == 0 { None } else { read() }));
    }
}
fn versions() -> Vec<u32> {
    crate::replay_passport::builds().into_iter().filter(|build| engine_ui::has_sandbox(*build)).collect()
}
fn start(engine: &mut Engine) {
    let hero = engine_ui::in_the_data(engine, engine.lab.patches.hero).map(|hero| hero.id.clone());
    let level = engine.lab.levels[0].max(1);
    let context = engine.context();
    let patches = &mut engine.lab.patches;
    let heroes = match patches.whom {
        Whom::Changed => "changed".to_owned(),
        Whom::Nobody => "-".to_owned(),
        Whom::One => match hero {
            Some(hero) => hero,
            None => {
                patches.failed = "Сначала выберите героя".to_owned();
                return;
            }
        },
    };
    patches.failed.clear();
    // the target of the command line's trials too: he stands in the front, lives long and is in all versions
    patches.run = Some(run::Patches::start(patches.of, &heroes, "Muradin", level, patches.duels, move || context.request_repaint()));
}

pub fn page(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = kit::pal(ui);
    let all = versions();
    let Some(engine) = &mut app.engine else { return };
    if all.len() < 2 {
        ui.label(RichText::new("Для сравнения нужны данные двух версий игры, а на этом компьютере есть только одна.").color(p.text_secondary));
        return;
    }
    if engine.lab.patches.of[0] == 0 {
        engine.lab.patches.of = [all[1], all[0]]; // the newest is the first
    }
    let mut go = false;
    let mut picked = None;
    ui.horizontal(|ui| {
        let patches = &mut engine.lab.patches;
        for k in 0..2 {
            egui::ComboBox::from_id_salt(("fight-lab-version", k)).width(84.0).selected_text(patches.of[k].to_string()).show_ui(ui, |ui| {
                for build in &all {
                    ui.selectable_value(&mut patches.of[k], *build, build.to_string());
                }
            });
            if k == 0 {
                ui.label(icons::ARROW_RIGHT);
            }
        }
        ui.add_space(8.0);
        kit::segmented(ui, "fight-lab-whom", &mut patches.whom, &[(Whom::Changed, "Изменённые герои", None), (Whom::One, "Один герой", None), (Whom::Nobody, "Только цифры", None)]);
    });
    let whom = engine.lab.patches.whom;
    ui.horizontal(|ui| {
        if whom == Whom::One {
            let hero = app.engine.as_ref().map_or(0, |engine| engine.lab.patches.hero);
            let chooser = kit::button(ui, Some(icons::USER), hero_catalog::hero(hero).map_or("Выбрать героя", |hero| hero.name.as_str()), false);
            egui::Popup::menu(&chooser).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                picked = heroes(ui, app);
                if picked.is_some() {
                    ui.close();
                }
            });
        }
        let Some(engine) = &mut app.engine else { return };
        let patches = &mut engine.lab.patches;
        if whom != Whom::Nobody {
            ui.label("Дуэлей");
            ui.add(egui::DragValue::new(&mut patches.duels).range(0..=30)).on_hover_text("Сколько раз ИИ сыграет этим героем против Мурадина в каждой версии");
        }
        if patches.run.is_some() {
            if kit::button(ui, Some(icons::STOP), "Остановить", false).clicked() {
                patches.run = None;
            }
        } else {
            ui.add_enabled_ui(patches.of[0] != patches.of[1], |ui| go = kit::button(ui, Some(icons::SCALES), "Сравнить", true).on_hover_text("Нужно около 8 ГБ свободной памяти: обе версии играют одновременно").clicked());
        }
    });
    let Some(engine) = &mut app.engine else { return };
    if let Some(hero) = picked {
        engine.lab.patches.hero = hero;
    }
    if go {
        start(engine);
    }
    let patches = &mut engine.lab.patches;
    if let Some(run) = &patches.run {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        ui.horizontal(|ui| {
            ui.spinner();
            let time = run.begun.elapsed().as_secs();
            let text = match (run.done(), run.waits()) {
                (_, Some(waits)) => waits,
                (Some((k, many, name)), _) if many > 0 => format!("Героев {k} из {many} {name}"),
                _ => "Открываю обе версии".to_owned(),
            };
            ui.label(RichText::new(format!("{text}, {}:{:02}", time / 60, time % 60)).size(12.5).color(p.text_secondary));
        });
    }
    if !patches.failed.is_empty() {
        ui.label(RichText::new(&patches.failed).size(12.5).color(p.danger));
    }
    let Some((_, Some(all))) = &patches.known else {
        if patches.run.is_none() {
            ui.label(RichText::new("Эти две версии ещё не сравнивали").color(p.text_tertiary));
        }
        return;
    };
    let mut heroes: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    for one in &all.changed {
        heroes.entry(&one.hero).or_default()[0] += 1;
    }
    for pair in &all.trials {
        heroes.entry(&pair.hero).or_default()[1] += usize::from(!pair.same);
    }
    ui.label(RichText::new(format!("Отличается чисел: {}. Опытов {}, исход разный в {}.", all.changed.len(), all.trials.len(), all.trials.iter().filter(|pair| !pair.same).count())).size(12.5).color(p.text_secondary));
    if !heroes.contains_key(patches.shown.as_str()) {
        patches.shown = heroes.iter().max_by_key(|one| one.1[1]).map(|one| (*one.0).to_owned()).unwrap_or_default();
    }
    let name = |id: &str| hero_catalog::heroes().find(|hero| hero.id == id || hero.unit_type == id).map_or_else(|| id.to_owned(), |hero| hero.name.clone());
    ui.horizontal_wrapped(|ui| {
        for hero in heroes.keys() {
            if ui.selectable_label(patches.shown == *hero, name(hero)).clicked() {
                patches.shown = (*hero).to_owned();
            }
        }
    });
    let shown = patches.shown.as_str();
    egui::ScrollArea::vertical().id_salt("fight lab patches").max_height(320.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        kit::menu_heading(ui, "Что изменили");
        let numbers: Vec<_> = all.changed.iter().filter(|one| one.hero == shown && one.both).collect();
        for one in &numbers {
            ui.horizontal(|ui| {
                let part = one.percent.map(|share| format!("  {share:+.1} %")).unwrap_or_default();
                ui.label(kit::semibold(format!("{} → {}{part}", or_none(&one.old), or_none(&one.new)), 13.0));
                ui.add(egui::Label::new(RichText::new(format!("{} {}", one.entry, one.field)).size(12.0).color(p.text_tertiary)).truncate());
            });
        }
        let lone = all.changed.iter().filter(|one| one.hero == shown && !one.both).map(|one| one.entry.as_str()).collect::<std::collections::BTreeSet<_>>();
        if !lone.is_empty() {
            let list: Vec<&str> = lone.iter().copied().collect();
            ui.label(RichText::new(format!("Новых и убранных записей: {}", lone.len())).size(12.5).color(p.text_secondary)).on_hover_text(list.join("\n"));
        } else if numbers.is_empty() {
            ui.label(RichText::new("Числа не менялись").size(12.5).color(p.text_tertiary));
        }
        let own: Vec<&Pair> = all.trials.iter().filter(|pair| pair.hero == shown).collect();
        if own.is_empty() {
            return;
        }
        kit::menu_heading(ui, "Что из этого вышло");
        egui::Grid::new("fight lab patch trials").num_columns(4).spacing([18.0, 4.0]).show(ui, |ui| {
            for title in ["", "урон", "лечение", "контроль, с"] {
                ui.label(RichText::new(title).size(12.0).color(p.text_tertiary));
            }
            ui.end_row();
            for pair in own.iter().filter(|pair| !pair.trial.starts_with("Duel")) {
                ui.label(RichText::new(trial(&pair.trial)).size(13.0));
                for (old, new, digits) in [(pair.old.damage, pair.new.damage, 0), (pair.old.healing, pair.new.healing, 0), (pair.old.control, pair.new.control, 2)] {
                    let text = if old == new { if old == 0.0 { String::new() } else { format!("{old:.digits$}") } } else { format!("{old:.digits$} → {new:.digits$}{}", percent(old, new).map(|share| format!("  {share:+.1} %")).unwrap_or_default()) };
                    ui.label(RichText::new(text).size(13.0).color(if old == new { p.text_tertiary } else if new > old { p.success } else { p.danger }));
                }
                ui.end_row();
            }
        });
        let duels: Vec<&&Pair> = own.iter().filter(|pair| pair.trial.starts_with("Duel")).collect();
        if !duels.is_empty() {
            let won = |new: bool| duels.iter().filter(|pair| (if new { &pair.new } else { &pair.old }).kills.is_some()).count();
            let mean = |new: bool| duels.iter().map(|pair| (if new { &pair.new } else { &pair.old }).damage).sum::<f64>() / duels.len() as f64;
            let share = percent(mean(false), mean(true)).map(|share| format!(" ({share:+.1} %)")).unwrap_or_default();
            ui.label(format!("Дуэлей с Мурадином {}: побед {} → {}, урон за дуэль {:.0} → {:.0}{share}", duels.len(), won(false), won(true), mean(false), mean(true)));
            // the game's own AI does not play every hero: what it does not press says nothing of the patch
            let idle = duels.iter().filter(|pair| !pair.old.by.keys().chain(pair.new.by.keys()).any(|effect| all.pressed.contains(effect))).count();
            if idle > 0 {
                ui.label(RichText::new(format!("В {idle} из них ИИ не нажал ни одной способности: по ним о патче судить нельзя")).size(12.5).color(p.warning));
            }
        }
    });
    for why in &all.failed {
        ui.label(RichText::new(format!("Не удалось: {why}")).size(12.0).color(p.text_tertiary));
    }
}
fn or_none(text: &str) -> &str {
    if text.is_empty() { "нет" } else { text }
}
fn trial(name: &str) -> String {
    let (slot, rest) = name.split_once(' ').unwrap_or((name, ""));
    let slot = match slot { "Ability1" => "Q", "Ability2" => "W", "Ability3" => "E", "Trait" => "D", "Heroic" => "R", "Attack" => "Атака, 10 с", other => other };
    if rest.is_empty() { slot.to_owned() } else { format!("{slot}, {rest}") }
}

/// of OLD NEW | hero UNIT | numbers | changed | duels N | start | stop | show HERO
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    fn number(word: &str) -> Result<u32, String> { word.parse().map_err(|_| format!("{word}: not a number")) }
    let patches = &mut engine.lab.patches;
    match words {
        ["of", old, new] => patches.of = [number(old)?, number(new)?],
        ["hero", unit] => (patches.whom, patches.hero) = (Whom::One, hero_catalog::index_by_unit_type(unit)),
        ["numbers"] => patches.whom = Whom::Nobody,
        ["changed"] => patches.whom = Whom::Changed,
        ["duels", many] => patches.duels = number(many)?,
        ["show", hero] => patches.shown = (*hero).to_owned(),
        ["start"] => start(engine),
        ["stop"] => patches.run = None,
        _ => return Err("patches of|hero|numbers|changed|duels|show|start|stop".into()),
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
