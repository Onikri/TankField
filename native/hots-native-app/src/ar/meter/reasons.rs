//! Where the hits of an ability went and why one target took more than another: what stands below a row of the meter when it is unfolded.
//!
//! Every reason comes from the engine, which tells for each hit what it did with the amount on its way (hots_play::play::why). Nothing is worked out
//! from the numbers afterwards: what the engine did not tell is not shown.
use super::*;

/// Who was on the other side: 1 to 10 a hero, else one of these.
pub(super) const MINIONS: u8 = 11;
const MERCS: u8 = 12;
const SUMMONED: u8 = 13;
const STRUCTURES: u8 = 14;
const CREATURES: u8 = 15;
pub(super) const SCOPES: [(usize, &str); 4] = [(0, "Всё"), (1, "Герои"), (2, "Воины"), (3, "Постройки")];

/// `sort`: as why::SORTS numbers them.
pub(super) fn side_of(hero: u8, sort: u8) -> u8 {
    match (hero, sort) {
        (1..=10, _) => hero,
        (_, 1 | 2) => SUMMONED,
        (_, 3 | 4) => STRUCTURES,
        (_, 5) => MINIONS,
        (_, 6) => MERCS,
        _ => CREATURES,
    }
}
pub(super) fn scope_of(side: u8) -> usize {
    match side {
        1..=10 => 1,
        STRUCTURES => 3,
        _ => 2,
    }
}
pub(super) fn label(side: u8) -> &'static str {
    match side {
        MINIONS => "Воины",
        MERCS => "Наёмники",
        SUMMONED => "Призванные существа",
        STRUCTURES => "Постройки",
        _ => "Чудовища и прочие",
    }
}
pub(super) fn glyph(side: u8) -> &'static str {
    match side {
        MINIONS => icons::SWORD,
        MERCS => icons::COINS,
        SUMMONED => icons::SPARKLE,
        STRUCTURES => icons::CASTLE_TURRET,
        _ => icons::PAW_PRINT,
    }
}

/// In the order in which they work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Launcher,
    Against,
    Condition,
    Part,
    His,
    Armor,
    Limit,
    Bound,
    Change,
    Shield,
    Over,
}
/// `name`: as the game's data call it. `value`: armor, or hundredths of the amount; 0 where the amount itself tells it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Reason {
    pub kind: Kind,
    pub name: String,
    pub value: i32,
}
/// What came to one target.
#[derive(Clone, Default)]
pub(super) struct Target {
    pub sum: f32,
    pub count: u32,
    /// The hits the engine has told the way of: what they would have been without any reason, and what they were.
    pub plain: f32,
    pub told: f32,
    pub reasons: BTreeMap<Reason, (f32, u32)>,
}
impl Target {
    pub fn add(&mut self, hit: &combat::Hit, hero: &str) {
        self.sum += hit.amount;
        self.count += 1;
        let Some((plain, all)) = of(hit, hero) else { return };
        self.plain += plain;
        self.told += hit.amount + hit.absorbed;
        for (reason, by) in all {
            if self.reasons.len() >= 48 && !self.reasons.contains_key(&reason) {
                continue;
            }
            let one = self.reasons.entry(reason).or_default();
            one.0 += by;
            one.1 += 1;
        }
    }
    pub fn join(&mut self, other: &Target) {
        self.sum += other.sum;
        self.count += other.count;
        self.plain += other.plain;
        self.told += other.told;
        for (reason, (by, count)) in &other.reasons {
            let one = self.reasons.entry(reason.clone()).or_default();
            one.0 += by;
            one.1 += count;
        }
    }
}
/// The amount of a hit before anything changed it, and everything that did, each with what it added or took. `hero`: who struck.
pub(super) fn of(hit: &combat::Hit, hero: &str) -> Option<(f32, Vec<(Reason, f32)>)> {
    let why = hit.why.as_ref()?;
    let mut all = Vec::new();
    let mut add = |kind, name: &str, value: f32, by: f32| {
        if by.abs() >= 0.05 {
            all.push((Reason { kind, name: name.to_owned(), value: value.round() as i32 }, by));
        }
    };
    let times = why.dealt + why.more;
    let mut plain = why.came;
    if why.given > 0.0 && times > 0.0 {
        let before = why.given / times;
        plain = before - why.flat - why.added;
        let names: Vec<&str> = why.upon.iter().filter(|one| game_ui_catalog::of_upon(one, &[hero]).deals).map(String::as_str).collect();
        add(Kind::Launcher, &names.join("+"), 0.0, why.flat);
        add(Kind::Launcher, &names.join("+"), (why.launcher - 1.0) * 100.0, before * (why.launcher - 1.0));
        add(Kind::Against, "", (why.dealt - why.launcher) * 100.0, before * (why.dealt - why.launcher));
        for (name, by, part) in &why.conditions {
            let free = format!("{}#{}", hit.effect, if *part { "part" } else { "flat" });
            let name = if name.is_empty() && game_ui_catalog::of_upon(&free, &[]).name.is_some() { &free } else { name };
            if *part {
                add(Kind::Condition, name, by * 100.0, before * by);
            } else {
                add(Kind::Condition, name, 0.0, *by);
            }
        }
        add(Kind::Part, "", why.came / why.given * 100.0, why.came - why.given);
    }
    for (name, by) in &why.his {
        add(Kind::His, name, 0.0, *by);
    }
    add(Kind::His, "", 0.0, why.left - why.came - why.his.iter().map(|one| one.1).sum::<f32>());
    if why.armor != 0.0 {
        let of = |armor: f32| -why.left * armor / 100.0;
        let mut rest = why.after - why.left;
        for (name, armor) in why.armors.iter().map(|one| (one.0.as_str(), one.1)).chain([("*", why.own_armor)]) {
            add(Kind::Armor, name, armor, of(armor));
            rest -= of(armor);
        }
        // the engine loses small parts of a point when it divides
        if rest.abs() > 0.5 {
            add(Kind::Limit, "", why.armor, rest);
        }
    }
    add(Kind::Bound, "", 0.0, why.bound);
    for (name, by) in &why.changes {
        add(Kind::Change, name, 0.0, *by);
    }
    for (name, by) in &why.shields {
        add(Kind::Shield, name, 0.0, -by);
    }
    add(Kind::Shield, "", 0.0, why.shields.iter().map(|one| one.1).sum::<f32>() - hit.absorbed);
    add(Kind::Over, "", 0.0, -why.over);
    Some((plain, all))
}

fn signed(value: f32) -> String {
    format!("{}{}", if value < 0.0 { "−" } else { "+" }, number(value.abs()))
}
/// Whose the effect of a reason may be: what is upon the target is rather the target's own, all else the attacker's.
fn whose(kind: Kind, heroes: &[String; 11], from: u8, side: u8) -> [&str; 2] {
    let of = |player: u8| heroes.get(usize::from(player)).map_or("", String::as_str);
    if matches!(kind, Kind::Armor | Kind::Change | Kind::Shield) { [of(side), of(from)] } else { [of(from), of(side)] }
}
/// What a chip says, and its tooltip's first and second line.
fn said(reason: &Reason, heroes: [&str; 2]) -> (String, String, String) {
    let of = |name: &str| {
        let mut all: Vec<&str> = name.split('+').filter_map(|one| game_ui_catalog::of_upon(one, &heroes).name).collect();
        all.dedup();
        all.join(", ")
    };
    let name = if reason.name == "*" { String::new() } else { of(&reason.name) };
    let or = |other: &str| if name.is_empty() { other.to_owned() } else { name.clone() };
    let part = if reason.value == 0 { String::new() } else { format!(" {}{} %", if reason.value < 0 { "−" } else { "+" }, reason.value.abs()) };
    // what has no name of a button in the game is told as the data call it, in the tooltip
    let unknown = if name.is_empty() && !matches!(reason.name.as_str(), "" | "*") { format!("\nВ данных игры: {}", reason.name.replace('+', ", ")) } else { String::new() };
    let (chip, title, body) = match reason.kind {
        Kind::Launcher => (format!("{}{part}", or("Усиление атакующего")), or("Усиление атакующего"), "Меняет урон того, кто бьёт".to_owned()),
        Kind::Against => (format!("По такой цели{part}"), "Особый урон по этому виду целей".to_owned(), "Умение или тот, кто бьёт, наносит героям, воинам и постройкам разный урон".to_owned()),
        Kind::Condition => (format!("{}{part}", or("Условие умения")), or("Условие умения"), "Прибавка самого умения: цель или герой выполнили его условие".to_owned()),
        Kind::Part => (format!("Дошло {} %", reason.value), "Часть урона".to_owned(), "Цель получила не весь урон умения: так бывает вдали от его центра".to_owned()),
        Kind::His => (or("Усиление атакующего"), or("Усиление атакующего"), "Меняет урон того, кто бьёт, в момент удара".to_owned()),
        Kind::Bound => ("Предел урона умения".to_owned(), "Предел урона умения".to_owned(), "Меньше или больше этого умение не наносит".to_owned()),
        Kind::Over => ("Добивание: лишнее".to_owned(), "Добивание".to_owned(), "У цели оставалось меньше здоровья, чем весь удар".to_owned()),
        Kind::Change => (or("Эффект на цели"), or("Эффект на цели"), "Меняет урон, который приходит к цели".to_owned()),
        Kind::Armor if reason.name == "*" => (format!("Своя броня {}", reason.value), "Собственная броня цели".to_owned(), "Есть у неё всегда, без умений и талантов".to_owned()),
        Kind::Armor => {
            let armor = format!("{}{} брони", if reason.value < 0 { "−" } else { "+" }, reason.value.abs());
            (format!("{} {armor}", or("Эффект")), or("Эффект на цели"), format!("{armor}. Броня не складывается: работают самая большая прибавка и самое большое снижение."))
        }
        Kind::Limit => (format!("Предел брони {}", reason.value), "Предел брони".to_owned(), "Больше или меньше этого броня в игре не бывает".to_owned()),
        Kind::Shield => (if name.is_empty() { "Щит".to_owned() } else { format!("Щит: {name}") }, or("Щит цели"), "Эту часть урона поглотил щит, здоровье она не тронула".to_owned()),
    };
    (chip, title, body + &unknown)
}
fn glyph_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Launcher | Kind::His => icons::TREND_UP,
        Kind::Against => icons::CROSSHAIR,
        Kind::Condition => icons::LIGHTNING,
        Kind::Part => icons::CIRCLE_HALF,
        Kind::Change => icons::MAGIC_WAND,
        Kind::Armor | Kind::Limit | Kind::Bound => icons::SHIELD,
        Kind::Shield => icons::SHIELD_CHECKERED,
        Kind::Over => icons::SKULL,
    }
}

const MORE: Color32 = Color32::from_rgb(244, 148, 76);
const LESS: Color32 = Color32::from_rgb(112, 168, 246);

/// Everything an unfolded row shows, into a place of its own.
pub(super) fn unfolded(ui: &mut egui::Ui, id: egui::Id, line: &Line, heroes: &[String; 11], from: u8, what: usize, faces: &[Face], assets: &mut crate::runtime_ui_assets::RuntimeUiAssets, t: f32) {
    let p = kit::pal(ui);
    let mut all: Vec<(&u8, &Target)> = line.targets.iter().collect();
    all.sort_by(|a, b| b.1.sum.total_cmp(&a.1.sum).then(a.0.cmp(b.0)));
    let long = |one: &Target| if one.told > 0.0 { one.sum.max(one.plain) } else { one.sum };
    let most = all.iter().map(|one| long(one.1)).fold(1.0, f32::max);
    let whole = all.iter().map(|one| one.1.sum).sum::<f32>().max(1.0);
    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
    let left = ui.max_rect().left();
    // one stroke down from the ability to all it went to
    let stroke = ui.painter().add(egui::Shape::Noop);
    let top = ui.cursor().top();
    let mut last = top;
    for (side, target) in all {
        let id = id.with(("target", *side));
        let wide = ui.available_width() - 22.0;
        let under = ui.painter().add(egui::Shape::Noop);
        let inner = ui.scope(|ui| {
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(wide, 44.0), Sense::hover());
                let painter = ui.painter().clone();
                let (at, right, text) = (rect.min + Vec2::new(22.0, 22.0), rect.right() - 10.0, rect.left() + 46.0);
                let one = faces.iter().find(|one| one.player == *side);
                match one {
                    Some(one) => face(&painter, at, 14.0, one, super::side(&p, *side), t),
                    None => {
                        painter.circle_filled(at, 14.0, p.control_hover.gamma_multiply(t));
                        painter.text(at, Align2::CENTER_CENTER, glyph(*side), FontId::proportional(15.0), p.text_secondary.gamma_multiply(t));
                    }
                }
                let value = painter.layout_no_wrap(number(target.sum), FontId::new(14.0, crate::theme::semibold()), p.text);
                painter.galley(Pos2::new(right - value.size().x, rect.top() + 13.0 - value.size().y / 2.0), value.clone(), p.text);
                kit::line(&painter, Pos2::new(text, rect.top() + 13.0), one.map_or(label(*side), |one| one.name.as_str()), FontId::new(13.0, crate::theme::semibold()), p.text, right - text - value.size().x - 8.0);
                let share = painter.layout_no_wrap(format!("{:.0} %", target.sum / whole * 100.0), FontId::proportional(11.0), p.text_secondary);
                painter.galley(Pos2::new(right - share.size().x, rect.top() + 28.0 - share.size().y / 2.0), share.clone(), p.text_secondary);
                let mut told = format!("{} {}", target.count, times(target.count));
                if target.count > 1 {
                    told += &format!(" по {}", number(target.sum / target.count as f32));
                }
                if target.told > 0.0 && !target.reasons.is_empty() {
                    told += &format!("  ·  без поправок {}", number(target.plain));
                }
                kit::line(&painter, Pos2::new(text, rect.top() + 28.0), &told, FontId::proportional(11.0), p.text_tertiary, right - text - share.size().x - 8.0);
                // what it was, and a mark at what it would have been
                let track = Rect::from_min_max(Pos2::new(text, rect.bottom() - 6.0), Pos2::new(right, rect.bottom() - 3.0));
                painter.rect_filled(track, 1.5, p.control_hover);
                let length = ui.ctx().animate_value_with_time(id.with("length"), target.sum / most, 0.28) * t;
                painter.rect_filled(Rect::from_min_size(track.min, Vec2::new((track.width() * length).max(2.0), track.height())), 1.5, color_of(what));
                if target.told > 0.0 && !target.reasons.is_empty() {
                    let x = track.left() + track.width() * (target.plain / most).clamp(0.0, 1.0);
                    painter.line_segment([Pos2::new(x, track.top() - 3.0), Pos2::new(x, track.bottom() + 2.0)], Stroke::new(1.5_f32, p.text));
                }
            });
            if !target.reasons.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(22.0 + 46.0);
                    ui.allocate_ui_with_layout(Vec2::new(wide - 56.0, 22.0), Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                        // the strongest first
                        let mut reasons: Vec<_> = target.reasons.iter().filter(|one| one.1 .0.abs() >= 0.5).collect();
                        reasons.sort_by(|a, b| b.1 .0.abs().total_cmp(&a.1 .0.abs()));
                        for (reason, (by, count)) in reasons {
                            chip(ui, reason, *by, (*count, target.count), whose(reason.kind, heroes, from, *side), assets);
                        }
                    });
                });
                ui.add_space(3.0);
            }
        });
        let rect = Rect::from_min_max(Pos2::new(left + 22.0, inner.response.rect.top()), Pos2::new(left + 22.0 + wide, inner.response.rect.bottom()));
        ui.painter().set(under, egui::epaint::RectShape::filled(rect, 8.0, p.control.gamma_multiply(t)));
        last = rect.top() + 22.0;
        ui.painter().line_segment([Pos2::new(left + 12.0, last), Pos2::new(left + 22.0, last)], Stroke::new(1.5_f32, p.stroke_strong));
    }
    ui.painter().set(stroke, egui::Shape::line_segment([Pos2::new(left + 12.0, top - 4.0), Pos2::new(left + 12.0, last)], Stroke::new(1.5_f32, p.stroke_strong)));
    ui.add_space(4.0);
}
fn chip(ui: &mut egui::Ui, reason: &Reason, by: f32, (count, of): (u32, u32), heroes: [&str; 2], assets: &mut crate::runtime_ui_assets::RuntimeUiAssets) {
    let p = kit::pal(ui);
    let (text, title, body) = said(reason, heroes);
    let color = if by < 0.0 { LESS } else { MORE };
    let icon = reason.name.split('+').find_map(|one| game_ui_catalog::of_upon(one, &heroes).icon).and_then(|path| assets.texture(ui.ctx(), path));
    let by = ui.painter().layout_no_wrap(signed(by), FontId::new(11.5, crate::theme::semibold()), color);
    let most = ui.max_rect().width() - by.size().x - 36.0;
    let mut job = egui::text::LayoutJob::simple_singleline(text, FontId::proportional(11.5), p.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(most.max(40.0));
    let text = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(text.size().x + by.size().x + 34.0, 22.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, 11.0, kit::mix(p.layer_raised, color, if response.hovered() { 0.26 } else { 0.14 }), Stroke::new(1.0_f32, color.gamma_multiply(0.45)), StrokeKind::Inside);
    let at = Pos2::new(rect.left() + 12.0, rect.center().y);
    match icon {
        Some(texture) => {
            painter.add(egui::epaint::RectShape::filled(Rect::from_center_size(at, Vec2::splat(16.0)), 8.0, Color32::WHITE).with_texture(texture, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
        }
        None => {
            painter.text(at, Align2::CENTER_CENTER, glyph_of(reason.kind), FontId::proportional(13.0), color);
        }
    }
    let x = rect.left() + 23.0;
    painter.galley(Pos2::new(x, rect.center().y - text.size().y / 2.0), text.clone(), p.text);
    painter.galley(Pos2::new(x + text.size().x + 5.0, rect.center().y - by.size().y / 2.0), by, color);
    let often = if count < of { format!("\nСработало {count} {} из {of}", times(count)) } else { String::new() };
    kit::tip(response, &title, None, Some(&format!("{body}{often}")));
}

/// For the report of the automation.
pub(super) fn report(line: &Line, heroes: &[String; 11], from: u8) -> Vec<serde_json::Value> {
    line.targets.iter().map(|(side, one)| {
        let reasons: Vec<_> = one.reasons.iter().map(|(reason, (by, count))| serde_json::json!([said(reason, whose(reason.kind, heroes, from, *side)).0, reason.name, by, count])).collect();
        // what the reasons leave without one
        let rest = if one.told > 0.0 { one.sum - one.plain - one.reasons.values().map(|one| one.0).sum::<f32>() } else { 0.0 };
        serde_json::json!({"side": side, "sum": one.sum, "count": one.count, "plain": one.plain, "told": one.told, "rest": rest, "reasons": reasons})
    }).collect()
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
