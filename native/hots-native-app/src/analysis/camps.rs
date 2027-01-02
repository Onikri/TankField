//! The camps of a match: when each was taken and how long its mercenaries lived, over the time of the match; then one row a camp, what it cost and
//! what it gave, in the order one asks for; and the chosen one in words, with its place on the map (replay-analytics, camps.rs counts it all).
use super::report::{card, columns, note, number, scene, sides, title, Open, Said, GAP};
use super::{charts, line, side_color, side_name, Faces};
use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use crate::theme::{self, Palette};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use replay_analytics::camps::{Camp, Hand};
use replay_analytics::report::Report;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Time,
    Taking,
    Siege,
    Lived,
    Escort,
    Defence,
    Worth,
}
#[derive(Default)]
pub struct Camps {
    /// 0: of both sides.
    side: u8,
    order: Order,
    pub chosen: Option<usize>,
}
/// Of the numbers of the two sides those that say what came of the camps.
const COMPARED: [&str; 6] = ["camps", "camp_damage", "camp_worth", "camp_taking", "merc_life", "camp_escort"];
/// A note of a row: under its words, its further lines as well.
fn under(ui: &mut egui::Ui, text: String, p: &Palette) {
    ui.horizontal_top(|ui| {
        ui.add_space(26.0);
        ui.vertical(|ui| note(ui, text, p));
    });
}
fn long(seconds: f64) -> String {
    let seconds = seconds.max(0.0) + 0.0; // a sum of nothing is -0
    if seconds < 60.0 { format!("{seconds:.0} с") } else { format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60) }
}
fn icon(camp: &Camp) -> &'static str {
    match camp.kind.as_str() {
        "Siege Camp" => icons::CROSSHAIR_SIMPLE,
        "Bruiser Camp" => icons::SHIELD,
        "Boss Camp" => icons::CROWN_SIMPLE,
        "Support Camp" => icons::FIRST_AID,
        "Doubloons Camp" => icons::COINS,
        _ => icons::TENT,
    }
}
fn upper(text: &str) -> String {
    let mut all = text.chars();
    all.next().map_or_else(String::new, |first| first.to_uppercase().collect::<String>() + all.as_str())
}
/// What is to be said of it in a line: the first of these that is so.
fn judged(camp: &Camp) -> (&'static str, fn(&Palette) -> Color32) {
    if !camp.gives {
        ("без наёмников", |p| p.text_tertiary)
    } else if camp.structures <= 0.0 && camp.lasts {
        ("не успел дойти", |p| p.text_tertiary)
    } else if camp.structures <= 0.0 {
        ("не дошёл до строений", |p| p.danger)
    } else if camp.defenders.is_empty() && camp.by_structures + camp.by_troops > 0.0 {
        ("никто не защищал", |p| p.success)
    } else if !camp.is_escorted() {
        ("шёл один", |p| p.text_secondary)
    } else {
        ("шёл с героем", |p| p.text_secondary)
    }
}

pub fn page(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, said: &mut Said) {
    if open.report.camps.is_empty() {
        let was_before = open.report.moments.iter().any(|moment| moment.id == "camp");
        note(ui, if was_before { "Этот разбор сделан раньше, чем появилась вкладка. Вернитесь к списку матчей и нажмите «Разобрать заново»." } else { "В этом матче лагерей никто не взял." }, p);
        return;
    }
    let most = open.report.camps.iter().enumerate().max_by(|a, b| a.1.structures.total_cmp(&b.1.structures)).map(|one| one.0);
    open.camps.chosen = open.camps.chosen.filter(|k| *k < open.report.camps.len()).or(most);
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            title(ui, "Лагеря по ходу матча", p);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (_, hint) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                ui.painter().text(hint.rect.center(), Align2::CENTER_CENTER, icons::INFO, FontId::proportional(16.0), p.text_tertiary);
                kit::tip(hint, "Как читать", None, Some("Полоса идёт от захвата лагеря до гибели последнего наёмника. Чем она выше, тем больше урона строениям. Тонкая линия: наёмники до строений не дошли. Светлая часть: рядом шёл свой герой."));
            });
        });
        over_time(ui, &open.report, &mut open.camps.chosen, p);
    });
    ui.add_space(GAP);
    let cell = std::cell::RefCell::new((open, said));
    columns(
        ui,
        0.63,
        |ui| {
            let (open, _) = &mut *cell.borrow_mut();
            card(ui, p, |ui| table(ui, open, faces, p));
            ui.add_space(GAP);
            card(ui, p, |ui| {
                title(ui, "Итог сторон", p);
                sides(ui, &open.report, |metric| COMPARED.contains(&metric.id.as_str()), p);
                if let Some(words) = replay_analytics::camps::verdict(&open.report) {
                    note(ui, words, p);
                }
            });
        },
        |ui| {
            let (open, said) = &mut *cell.borrow_mut();
            let Some(camp) = open.camps.chosen.and_then(|k| open.report.camps.get(k)).cloned() else { return };
            card(ui, p, |ui| one(ui, &open.report, &camp, faces, p));
            ui.add_space(GAP);
            // the same camp among the moments has the map of that time
            if let Some(index) = open.report.moments.iter().position(|moment| moment.id == "camp" && moment.at == camp.at && moment.team == camp.side && moment.place == camp.place) {
                open.choose(index);
                scene(ui, open, faces, p, said);
            }
        },
    );
}
/// The first side's above the line, the other's below it.
fn over_time(ui: &mut egui::Ui, report: &Report, chosen: &mut Option<usize>, p: &Palette) {
    const HALF: f32 = 46.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HALF * 2.0 + 30.0), Sense::click());
    let painter = ui.painter_at(rect);
    let first = report.gates.saturating_sub(16 * 20);
    let (plot, x) = charts::frame(&painter, rect, first, report.end, report.gates, p);
    let middle = plot.center().y;
    painter.hline(plot.x_range(), middle, Stroke::new(1.0, p.stroke_strong));
    for side in [1u8, 2] {
        let y = if side == 1 { plot.top() + 8.0 } else { plot.bottom() - 8.0 };
        painter.circle_filled(Pos2::new(plot.left() - 14.0, y), 4.0, side_color(p, side));
    }
    let largest = report.camps.iter().map(|camp| camp.structures).fold(1.0, f64::max);
    let half = plot.height() / 2.0 - 4.0;
    let mut under = None;
    for (k, camp) in report.camps.iter().enumerate() {
        let high = if camp.structures > 0.0 { 6.0 + (half - 6.0) * (camp.structures / largest).sqrt() as f32 } else { 3.0 };
        let until = camp.at + (camp.lived * 16.0) as u32;
        let (from, to) = (x(camp.at), x(until.min(report.end)).max(x(camp.at) + 5.0));
        let bar = if camp.side == 1 { Rect::from_min_max(Pos2::new(from, middle - 1.0 - high), Pos2::new(to, middle - 1.0)) } else { Rect::from_min_max(Pos2::new(from, middle + 1.0), Pos2::new(to, middle + 1.0 + high)) };
        let touch = Rect::from_x_y_ranges(bar.x_range(), if camp.side == 1 { plot.top()..=middle } else { middle..=plot.bottom() }).expand2(Vec2::new(3.0, 0.0));
        let is_under = response.hover_pos().is_some_and(|at| touch.contains(at));
        if is_under {
            under = Some(k);
        }
        let color = side_color(p, camp.side);
        painter.rect_filled(bar, 2.0, color.gamma_multiply(if is_under { 0.75 } else { 0.5 }));
        let share = if camp.walked > 0.0 { (camp.with_heroes / camp.walked) as f32 } else { 0.0 };
        if share > 0.0 && high > 4.0 {
            painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * share), 2.0, color);
        }
        if *chosen == Some(k) {
            painter.rect_stroke(bar.expand(2.0), 3.0, Stroke::new(1.5, p.text), StrokeKind::Outside);
        }
    }
    if let (Some(k), Some(at)) = (under, response.hover_pos()) {
        let camp = &report.camps[k];
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        charts::told(ui, plot, at, &[(format!("{}  {}", report.clock(camp.at), upper(&camp.title())), p.text), (format!("{}: {} по строениям", side_name(camp.side), number(camp.structures, 0)), p.text_secondary)], p);
        if response.clicked() {
            *chosen = Some(k);
        }
    }
}

/// Where the columns begin, as shares of the width, and what each is ordered by.
const COLUMNS: [(f32, &str, Order, &str); 7] = [
    (0.0, "Лагерь", Order::Time, "Когда взят и какой это лагерь"),
    (0.185, "Взяли", Order::Taking, "Кто брал и за сколько секунд: от первого удара по охране до захвата"),
    (0.355, "Урон строениям", Order::Siege, "Сколько здоровья наёмники сняли со строений врага"),
    (0.535, "Жил", Order::Lived, "Время от захвата до гибели последнего наёмника"),
    (0.605, "Сопровождали", Order::Escort, "Свои герои, которые прошли рядом с наёмниками хотя бы 5 секунд, и какую часть пути наёмники шли не одни"),
    (0.765, "Защищали", Order::Defence, "Вражеские герои, которые сняли хотя бы 5 % здоровья наёмников"),
    (0.915, "Отдача", Order::Worth, "Урон наёмников строениям за одну секунду своих героев: время взятия и время рядом с наёмниками вместе"),
];
fn by(camp: &Camp, order: Order) -> f64 {
    match order {
        Order::Time => f64::from(camp.at),
        Order::Taking => camp.taking.unwrap_or(f64::MAX),
        Order::Siege => -camp.structures,
        Order::Lived => -camp.lived,
        Order::Escort => -camp.with_heroes / camp.walked.max(1.0),
        Order::Defence => -camp.defenders.iter().map(|one| one.share).sum::<f64>() - camp.defenders.len() as f64,
        Order::Worth => -camp.worth().unwrap_or(-1.0),
    }
}
fn table(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette) {
    ui.horizontal(|ui| {
        title(ui, "Каждый лагерь", p);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            kit::segmented(ui, "analysis-camps-side", &mut open.camps.side, &[(0, "Все", None), (1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red))]);
        });
    });
    let wide = ui.available_width();
    let (head, _) = ui.allocate_exact_size(Vec2::new(wide, 24.0), Sense::hover());
    let part = |rect: Rect, k: usize| {
        let to = COLUMNS.get(k + 1).map_or(1.0, |next| next.0);
        Rect::from_min_max(Pos2::new(rect.left() + 8.0 + (wide - 16.0) * COLUMNS[k].0, rect.top()), Pos2::new(rect.left() + 8.0 + (wide - 16.0) * to - 8.0, rect.bottom()))
    };
    for (k, (_, name, order, about)) in COLUMNS.iter().enumerate() {
        let rect = part(head, k);
        let response = ui.interact(rect, ui.id().with(("camps-head", k)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let is = open.camps.order == *order;
        let color = if is || response.hovered() { p.text } else { p.text_tertiary };
        let said = line(ui.painter(), rect, name, FontId::proportional(12.0), color, Align2::LEFT_CENTER);
        if is {
            line(ui.painter(), rect.with_min_x(said.right() + 3.0), icons::CARET_DOWN, FontId::proportional(11.0), color, Align2::LEFT_CENTER);
        }
        if kit::tip(response, name, None, Some(about)).clicked() {
            open.camps.order = *order;
        }
    }
    let camps = &open.report.camps;
    let mut shown: Vec<usize> = (0..camps.len()).filter(|k| open.camps.side == 0 || camps[*k].side == open.camps.side).collect();
    shown.sort_by(|a, b| by(&camps[*a], open.camps.order).total_cmp(&by(&camps[*b], open.camps.order)).then(a.cmp(b)));
    let largest = camps.iter().map(|camp| camp.structures).fold(1.0, f64::max);
    let mut next = None;
    ui.spacing_mut().item_spacing.y = 2.0;
    for k in shown {
        let camp = &camps[k];
        let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, 46.0), Sense::click());
        let painter = ui.painter();
        if open.camps.chosen == Some(k) {
            painter.rect(rect, 6.0, p.accent_soft.gamma_multiply(0.55), Stroke::new(1.0, p.accent), StrokeKind::Inside);
        } else if response.hovered() {
            painter.rect_filled(rect, 6.0, p.control_hover);
        }
        let (small, plain, strong) = (FontId::proportional(12.0), FontId::proportional(13.5), FontId::new(13.5, theme::semibold()));
        let halves = |rect: Rect| (rect.with_max_y(rect.center().y + 1.0), rect.with_min_y(rect.center().y + 1.0));
        let color = side_color(p, camp.side);
        // which one
        let cell = part(rect, 0);
        painter.text(Pos2::new(cell.left() + 9.0, cell.center().y), Align2::CENTER_CENTER, icon(camp), FontId::proportional(19.0), color);
        let (top, below) = halves(cell.with_min_x(cell.left() + 26.0));
        line(painter, top, &open.report.clock(camp.at), strong.clone(), p.text, Align2::LEFT_CENTER);
        line(painter, below, &camp.title(), small.clone(), p.text_secondary, Align2::LEFT_CENTER);
        // how it was taken
        let cell = part(rect, 1);
        let end = row_of(painter, faces, cell, &camp.takers, color);
        line(painter, cell.with_min_x(end), &camp.taking.map_or_else(|| "—".to_owned(), long), plain.clone(), p.text, Align2::LEFT_CENTER);
        if !camp.gives {
            line(painter, part(rect, 2).union(part(rect, 4)), judged(camp).0, small, p.text_tertiary, Align2::LEFT_CENTER);
        } else {
            // what it gave
            let (top, below) = halves(part(rect, 2));
            line(painter, top, &if camp.structures > 0.0 { number(camp.structures, 0) } else { "0".to_owned() }, strong.clone(), if camp.structures > 0.0 { p.text } else { p.danger }, Align2::LEFT_CENTER);
            let bar = Rect::from_min_size(Pos2::new(below.left(), below.top() + 7.0), Vec2::new(below.width() - 8.0, 5.0));
            painter.rect_filled(bar, 2.5, p.control);
            painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * (camp.structures / largest) as f32), 2.5, color);
            line(painter, part(rect, 3), &format!("{}{}", long(camp.lived), if camp.lasts { "+" } else { "" }), plain.clone(), p.text, Align2::LEFT_CENTER);
            // who went with it, and who stopped it
            let cell = part(rect, 4);
            let end = row_of(painter, faces, cell, &camp.escort, color);
            let share = 100.0 * camp.with_heroes / camp.walked.max(1.0);
            let (text, tone) = if camp.is_escorted() { (format!("{share:.0} %"), p.text) } else { ("шёл один".to_owned(), p.text_tertiary) };
            line(painter, cell.with_min_x(end), &text, if camp.is_escorted() { plain.clone() } else { small.clone() }, tone, Align2::LEFT_CENTER);
            let cell = part(rect, 5);
            if camp.defenders.is_empty() {
                line(painter, cell, "никто", small, p.text_tertiary, Align2::LEFT_CENTER);
            } else {
                row_of(painter, faces, cell, &camp.defenders, side_color(p, 3 - camp.side));
            }
            line(painter, part(rect, 6), &camp.worth().map_or_else(|| "—".to_owned(), |worth| number(worth, 0)), strong, p.text, Align2::LEFT_CENTER);
        }
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            next = Some(k);
        }
    }
    open.camps.chosen = next.or(open.camps.chosen);
}
/// The faces of those who had to do with it, one a little over the other when there are many; where what follows may begin.
fn row_of(painter: &egui::Painter, faces: &Faces, cell: Rect, hands: &[Hand], ring: Color32) -> f32 {
    if hands.is_empty() {
        return cell.left();
    }
    let step = if hands.len() > 2 { 16.0 } else { 23.0 };
    for (k, hand) in hands.iter().enumerate() {
        faces.round(painter, hand.player, Pos2::new(cell.left() + 11.0 + k as f32 * step, cell.center().y), 10.5, ring);
    }
    cell.left() + 11.0 + (hands.len() - 1) as f32 * step + 17.0
}

/// The chosen camp in words.
fn one(ui: &mut egui::Ui, report: &Report, camp: &Camp, faces: &Faces, p: &Palette) {
    let color = side_color(p, camp.side);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(icon(camp)).size(20.0).color(color));
        title(ui, &format!("{}  {}", report.clock(camp.at), upper(&camp.title())), p);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (words, tone) = judged(camp);
            ui.label(egui::RichText::new(words).size(13.0).color(tone(p)));
        });
    });
    let name = |player: u8| report.players.iter().find(|one| one.place == player).map_or("", |one| one.hero.as_str());
    let hands = |ui: &mut egui::Ui, hands: &[Hand], ring: Color32, words: &dyn Fn(&Hand) -> String| {
        for hand in hands {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
            faces.round(ui.painter(), hand.player, Pos2::new(rect.left() + 32.0, rect.center().y), 9.5, ring);
            line(ui.painter(), rect.with_min_x(rect.left() + 50.0), name(hand.player), FontId::proportional(13.0), p.text, Align2::LEFT_CENTER);
            line(ui.painter(), rect, &words(hand), FontId::proportional(12.5), p.text_secondary, Align2::RIGHT_CENTER);
        }
    };
    let percent = |share: f64| format!("{:.0} %", share * 100.0);
    let row = |ui: &mut egui::Ui, mark: &str, text: &str, value: &str| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
        ui.painter().text(Pos2::new(rect.left() + 9.0, rect.center().y), Align2::CENTER_CENTER, mark, FontId::proportional(16.0), p.text_tertiary);
        line(ui.painter(), rect.with_min_x(rect.left() + 24.0), text, FontId::proportional(13.5), p.text, Align2::LEFT_CENTER);
        line(ui.painter(), rect, value, FontId::new(13.5, theme::semibold()), p.text, Align2::RIGHT_CENTER);
    };
    ui.spacing_mut().item_spacing.y = 2.0;
    row(ui, icons::TIMER, "Взяли", &camp.taking.map_or_else(|| "без боя с охраной".to_owned(), |time| format!("за {}", long(time))));
    hands(ui, &camp.takers, color, &|hand| format!("{} охраны, был там {}", percent(hand.share), long(hand.seconds)));
    if !camp.gives {
        return;
    }
    row(ui, icons::CASTLE_TURRET, "Урон строениям", &number(camp.structures, 0));
    if camp.heroes + camp.troops > 0.0 {
        under(ui, format!("Ещё героям {}, войскам {}.", number(camp.heroes, 0), number(camp.troops, 0)), p);
    }
    row(ui, icons::HEARTBEAT, if camp.lasts { "Дожил до конца матча" } else { "Жил" }, &long(camp.lived));
    row(ui, icons::FOOTPRINTS, if camp.is_escorted() { "Шёл вместе с героем" } else { "Шёл один" }, &if camp.is_escorted() { format!("{} из {}", long(camp.with_heroes), long(camp.walked)) } else { String::new() });
    hands(ui, &camp.escort, color, &|hand| format!("рядом {}", long(hand.seconds)));
    if camp.escort_siege >= 1.0 {
        under(ui, format!("Сами герои рядом с наёмниками сняли со строений {}.", number(camp.escort_siege, 0)), p);
    }
    row(ui, icons::SHIELD_CHEVRON, if camp.defenders.is_empty() { "Герои не защищались" } else { "Защищали" }, "");
    hands(ui, &camp.defenders, side_color(p, 3 - camp.side), &|hand| format!("{} урона, рядом {}", percent(hand.share), long(hand.seconds)));
    if camp.by_heroes + camp.by_structures + camp.by_troops > 0.0 {
        under(ui, format!("Здоровье наёмников сняли: герои {}, строения {}, войска {}.", percent(camp.by_heroes), percent(camp.by_structures), percent(camp.by_troops)), p);
    }
    if let Some(worth) = camp.worth() {
        row(ui, icons::SCALES, "Урон строениям за секунду героя", &number(worth, 0));
        under(ui, format!("Своих героев ушло {} на взятие и {} рядом с наёмниками.", long(camp.takers.iter().map(|hand| hand.seconds).sum()), long(camp.escort.iter().map(|hand| hand.seconds).sum())), p);
    }
    if let Some(next) = camp.before_event {
        row(ui, icons::FLAG, "До события карты", &long(next));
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
