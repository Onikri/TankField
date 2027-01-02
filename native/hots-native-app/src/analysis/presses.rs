//! The ultimates of a match, one after another: how many each could have reached and did, what the judge says of it (replay-analytics, j_buttons.rs),
//! and what it was worth, once the laboratory has played the same seconds without it (prices.rs).
use super::report::{Open, Said};
use super::{line, run, side_color, Faces};
use crate::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Vec2};
use crate::hero_catalog;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use replay_analytics::j_buttons::Verdict;
use replay_analytics::prices::{Priced, SEEN};

pub fn read(name: &str) -> Option<Vec<Priced>> {
    serde_json::from_slice(&std::fs::read(run::prices_of(name)).ok()?).ok()
}
fn called(ability: &str, hero: &str, unit: &str) -> String {
    let own = hero_catalog::heroes().find(|one| one.name == hero || one.id == hero);
    let is_it = |one: &&hero_catalog::HeroAbilityDefinition| one.button == ability || one.ability.as_deref() == Some(ability);
    own.and_then(|one| one.abilities.iter().find(is_it)).map(|one| one.name.clone())
        .or_else(|| crate::game_ui_catalog::ability_name(ability).map(str::to_owned))
        .unwrap_or_else(|| super::report::in_words(ability, unit.strip_prefix("Hero").unwrap_or(unit)))
}
/// A line of the list: when, who, with what, what is said of it; `None` for the verdict: it was not pressed.
struct Row<'a> {
    at: u32,
    player: u8,
    ability: &'a str,
    verdict: Option<Verdict>,
    reach: u32,
    best: u32,
    why: &'a str,
}
/// Which of the two is shown first: the biggest mistakes or the time.
pub fn page(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, progress: Option<(f32, String)>, said: &mut Said) {
    let report = &open.report;
    let mut rows: Vec<Row> = report.presses.iter().filter(|one| one.heroic).map(|one| Row { at: one.at, player: one.player, ability: &one.ability, verdict: Some(one.verdict), reach: one.reach, best: one.best, why: &one.why }).collect();
    rows.extend(report.missed_presses.iter().map(|one| Row { at: one.at, player: one.player, ability: &one.ability, verdict: None, reach: 0, best: one.reach, why: &one.why }));
    rows.sort_by_key(|row| (row.at, row.player));
    ui.horizontal(|ui| {
        ui.label(RichText::new("Цена: на сколько целых героев ваша сторона была впереди через 8 секунд благодаря этой ульте. Движок переигрывает те же секунды без неё.").size(12.5).color(p.text_secondary));
    });
    ui.horizontal(|ui| match progress {
        Some((part, said)) => {
            ui.spinner();
            ui.add(egui::ProgressBar::new(part).desired_width(220.0).desired_height(6.0));
            ui.label(RichText::new(said).size(12.5).color(p.text_secondary));
        }
        None if open.prices.is_none() => {
            let button = kit::button(ui, Some(icons::SCALES), "Посчитать цену ульт", true);
            if kit::tip(button, "Посчитать цену ульт", None, Some("Матч проигрывается ещё раз, потом каждая ульта проверяется отдельно. Нужно около 5 ГБ свободной памяти.")).clicked() {
                *said = Said::Price;
            }
        }
        None => {}
    });
    ui.add_space(6.0);
    if rows.is_empty() {
        // a report from before the ultimates were judged has no presses at all
        let text = if report.presses.is_empty() { "Этот разбор сделан раньше, чем появилась оценка ульт. Посчитайте цену, оценка появится вместе с ней." } else { "В этом матче ульт не нажимали" };
        ui.label(RichText::new(text).color(p.text_tertiary));
        return;
    }
    const HIGH: f32 = 46.0;
    for row in rows {
        let Some(player) = report.players.iter().find(|player| player.place == row.player) else { continue };
        let price = open.prices.iter().flatten().find(|one| one.player == row.player && one.at == row.at && one.ability == row.ability);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HIGH), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 6.0, p.control_hover);
        }
        let painter = ui.painter();
        let font = |size: f32| FontId::proportional(size);
        let part = |from: f32, wide: f32| Rect::from_min_size(rect.min + Vec2::new(from, 0.0), Vec2::new(wide, HIGH));
        line(painter, part(8.0, 48.0), &report.clock(row.at), font(13.0), p.text_secondary, Align2::LEFT_CENTER);
        faces.round(painter, row.player, rect.left_center() + Vec2::new(78.0, 0.0), 15.0, side_color(p, player.team));
        let name = part(104.0, 210.0);
        line(painter, name.with_max_y(name.center().y + 1.0), &called(row.ability, &player.hero, &player.unit), FontId::new(13.5, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
        line(painter, name.with_min_y(name.center().y + 1.0), &player.hero, font(12.0), p.text_tertiary, Align2::LEFT_CENTER);
        let (word, color) = match row.verdict {
            None => ("не нажата", p.danger),
            Some(Verdict::Good) => ("удачно", p.success),
            Some(Verdict::Fine) => ("нормально", p.text_secondary),
            Some(Verdict::Few) => ("мало целей", p.warning),
            Some(Verdict::Overlapped) => ("наложение", p.warning),
            Some(Verdict::Late) => ("поздно", p.warning),
            Some(Verdict::Empty) => ("впустую", p.danger),
            Some(Verdict::Unjudged) => ("без оценки", p.text_tertiary),
        };
        line(painter, part(322.0, 86.0), word, FontId::new(13.0, crate::theme::semibold()), color, Align2::LEFT_CENTER);
        let reached = if row.best == 0 { String::new() } else if row.verdict.is_none() { format!("могла {}", row.best) } else { format!("{} из {}", row.reach, row.best.max(row.reach)) };
        line(painter, part(412.0, 60.0), &reached, font(12.5), p.text_secondary, Align2::LEFT_CENTER);
        let (worth, color, more) = match price {
            None => (String::new(), Color32::TRANSPARENT, String::new()),
            Some(one) => {
                let better = one.better_price.filter(|x| *x >= SEEN).zip(one.better_at).map(|(x, at)| format!("В {} было бы {x:+.1}", report.clock(at))).unwrap_or_default();
                match one.price {
                    Some(x) if x.abs() < SEEN => ("0".to_owned(), p.text_secondary, better),
                    Some(x) => (format!("{x:+.1}"), if x > 0.0 { p.success } else { p.danger }, better),
                    None => (String::new(), Color32::TRANSPARENT, better),
                }
            }
        };
        let right = Rect::from_min_max(rect.right_top() - Vec2::new(64.0, 0.0), rect.right_bottom() - Vec2::new(8.0, 0.0));
        line(painter, right, &worth, FontId::new(15.0, crate::theme::semibold()), color, Align2::RIGHT_CENTER);
        let why = Rect::from_min_max(rect.min + Vec2::new(478.0, 0.0), right.left_bottom());
        line(painter, why, row.why, font(12.5), p.text_secondary, Align2::LEFT_CENTER);
        let mut hint = row.why.to_owned();
        for text in [more, price.map(|one| one.refused.join("\n")).unwrap_or_default(), "Показать в реплее".to_owned()] {
            if !text.is_empty() {
                hint += if hint.is_empty() { "" } else { "\n" };
                hint += &text;
            }
        }
        if response.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *said = Said::Show { at: row.at, place: None, player: None };
        }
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
