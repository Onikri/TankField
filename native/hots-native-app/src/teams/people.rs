//! The people of a team: who they are, what they play and under which names, what they may do; how others come in; what of one's own goes there.
use super::base::Key;
use super::page::{self, field, part_name, Page};
use super::{now, Do, Teams};
use crate::egui::{self, Align, Layout, RichText, Sense, Vec2};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_room::team::wire::{Ask, Kind, No, Part, Person, PersonId, Rank, Team};

/// What is asked once more before it is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sure {
    Drop(Key),
    Out(PersonId),
    Leave,
    Close,
}
#[derive(Default)]
pub struct Edit {
    pub sure: Option<Sure>,
    /// The person whose names are being written, and what is written.
    nicks: Option<(PersonId, String)>,
    title: Option<String>,
    adds: bool,
    name: String,
    nick: String,
    part: Part,
}
const PARTS: [Part; 8] = [Part::None, Part::Tank, Part::Bruiser, Part::Melee, Part::Ranged, Part::Healer, Part::Support, Part::Flex];
const RANKS: [Rank; 5] = [Rank::Owner, Rank::Coach, Rank::Captain, Rank::Player, Rank::Guest];
fn rank_name(rank: Rank) -> (&'static str, &'static str, &'static str) {
    match rank {
        Rank::Owner => ("Владелец", icons::CROWN, "может всё, в том числе закрыть команду"),
        Rank::Coach => ("Тренер", icons::CHALKBOARD_TEACHER, "раздаёт роли, убирает людей и матчи, пишет заметки"),
        Rank::Captain => ("Капитан", icons::STAR, "приглашает в команду и пишет заметки к матчам"),
        Rank::Player => ("Игрок", icons::GAME_CONTROLLER, "приносит свои матчи и зовёт играть"),
        Rank::Guest => ("Гость", icons::EYE, "только смотрит матчи и профили"),
    }
}
/// Names as they are written into one line: a comma between them, for a nick may have spaces.
fn split(text: &str) -> Vec<String> {
    text.split([',', ';']).map(str::trim).filter(|nick| !nick.is_empty()).map(str::to_owned).collect()
}

pub fn show(ui: &mut egui::Ui, page: &mut Page, teams: &Teams, team: &Team, p: &Palette, acts: &mut Vec<Do>) {
    egui::ScrollArea::vertical().id_salt("team people").auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(ui.available_width() - 12.0);
        ui.spacing_mut().item_spacing.y = 6.0;
        let my_rank = teams.rank();
        invites(ui, page, team, my_rank, p, acts);
        ui.add_space(8.0);
        let mut people: Vec<&Person> = team.people.iter().collect();
        people.sort_by(|a, b| b.rank.cmp(&a.rank).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        for person in people {
            row(ui, page, teams, team, person, my_rank, p, acts);
        }
        ui.add_space(12.0);
        own_matches(ui, teams, team, p, acts);
        the_end(ui, page, team, my_rank, p, acts);
    });
}
fn invites(ui: &mut egui::Ui, page: &mut Page, team: &Team, my_rank: Rank, p: &Palette, acts: &mut Vec<Do>) {
    if my_rank < Rank::Captain {
        return;
    }
    kit::settings_card(ui, icons::USER_PLUS, "Код для входа в команду", "Отправьте его человеку: он вводит код на вкладке «Команда» и сразу попадает в состав игроком", |ui| {
        if my_rank >= Rank::Coach && kit::button(ui, Some(icons::USER_PLUS), "Записать без программы", false).on_hover_text("Для тех, у кого программы ещё нет: по нику видно их матчи из базы").clicked() {
            page.edit.adds ^= true;
        }
        if my_rank >= Rank::Coach && kit::icon_button(ui, icons::ARROWS_CLOCKWISE, false, true, "Новый код: по старому больше не войти", None).clicked() {
            acts.push(Do::Ask(Ask::NewCode { team: team.id }));
        }
        if kit::button(ui, Some(icons::COPY), "Копировать", true).clicked() {
            acts.push(Do::Copy(team.code.clone()));
        }
        ui.label(RichText::new(&team.code).monospace().size(15.0).color(p.text));
    });
    if page.edit.adds {
        kit::layer_frame(p).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(230.0);
                    field(ui, "Имя", &mut page.edit.name, "", false);
                });
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    field(ui, "Ники через запятую", &mut page.edit.nick, "Ник#12345", false);
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("Амплуа").size(12.5).color(p.text_secondary));
                    parts(ui, "new", &mut page.edit.part);
                });
                ui.vertical(|ui| {
                    ui.add_space(19.0);
                    if kit::button(ui, Some(icons::CHECK), "Добавить", true).clicked() && !page.edit.name.trim().is_empty() {
                        acts.push(Do::Ask(Ask::Add { team: team.id, name: page.edit.name.trim().to_owned(), nicks: split(&page.edit.nick), part: page.edit.part }));
                        page.edit = Edit::default();
                    }
                });
            });
        });
    }
}
fn parts(ui: &mut egui::Ui, of: impl std::hash::Hash, part: &mut Part) -> bool {
    let before = *part;
    egui::ComboBox::from_id_salt(("team part", of)).width(130.0).selected_text(part_name(*part)).show_ui(ui, |ui| {
        for one in PARTS {
            ui.selectable_value(part, one, part_name(one));
        }
    });
    *part != before
}
#[allow(clippy::too_many_arguments)]
fn row(ui: &mut egui::Ui, page: &mut Page, teams: &Teams, team: &Team, person: &Person, my_rank: Rank, p: &Palette, acts: &mut Vec<Do>) {
    let is_me = person.account == teams.you;
    // the same rules as the server's (team/desk.rs): a coach has no say over his like, an owner over everybody
    let leads = !is_me && (my_rank == Rank::Owner || my_rank == Rank::Coach && person.rank < Rank::Coach);
    let writes = leads || is_me && my_rank >= Rank::Player;
    kit::layer_frame(p).corner_radius(6).inner_margin(egui::Margin::symmetric(16, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(38.0);
            let (dot, response) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.5, if person.here { p.success } else { p.stroke_strong });
            response.on_hover_text(if person.here { "В сети" } else if person.account == 0 { "Записан тренером, сам ещё не заходил" } else { "Не в сети" });
            ui.vertical(|ui| {
                ui.set_width(230.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                let name = if is_me { format!("{} (вы)", person.name) } else { person.name.clone() };
                if ui.add(egui::Label::new(kit::semibold(name, 14.5).color(p.text)).truncate().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Открыть профиль").clicked() {
                    acts.push(Do::Profile(person.nicks.first().unwrap_or(&person.name).clone()));
                }
                let (rank, icon, _) = rank_name(person.rank);
                ui.label(RichText::new(format!("{icon} {rank}")).size(12.0).color(if person.rank >= Rank::Captain { p.gold } else { p.text_tertiary }));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if leads {
                    let sure = page.edit.sure == Some(Sure::Out(person.id));
                    if kit::icon_button(ui, if sure { icons::X } else { icons::USER_MINUS }, sure, true, if sure { "Оставить" } else { "Убрать из команды" }, None).clicked() {
                        page.edit.sure = (!sure).then_some(Sure::Out(person.id));
                    }
                    if sure && kit::button(ui, None, "Да, убрать", true).clicked() {
                        acts.push(Do::Ask(Ask::Out { team: team.id, person: person.id }));
                        page.edit.sure = None;
                    }
                    let mut rank = person.rank;
                    egui::ComboBox::from_id_salt(("team rank", person.id)).width(110.0).selected_text(rank_name(rank).0).show_ui(ui, |ui| {
                        for one in RANKS.into_iter().filter(|one| if my_rank == Rank::Owner { *one != Rank::Owner || person.account != 0 } else { *one < Rank::Coach }) {
                            let (name, _, about) = rank_name(one);
                            let hint = if one == Rank::Owner { "команда перейдёт этому человеку, вы станете тренером" } else { about };
                            ui.selectable_value(&mut rank, one, name).on_hover_text(hint);
                        }
                    });
                    if rank != person.rank {
                        acts.push(Do::Ask(Ask::Rank { team: team.id, person: person.id, rank }));
                    }
                }
                if writes {
                    let mut part = person.part;
                    if parts(ui, person.id, &mut part) {
                        acts.push(Do::Ask(Ask::Part { team: team.id, person: person.id, part }));
                    }
                } else if person.part != Part::None {
                    ui.label(RichText::new(part_name(person.part)).size(13.0).color(p.text_secondary));
                }
                if !is_me && person.here && kit::icon_button(ui, icons::SWORD, false, true, "Позвать на дуэль", None).clicked() {
                    acts.push(Do::Call { to: vec![person.id], kind: Kind::Duel });
                }
                // the names, in what is left of the line
                match &mut page.edit.nicks {
                    Some((id, text)) if *id == person.id => {
                        if kit::icon_button(ui, icons::X, false, true, "Не менять", None).clicked() {
                            page.edit.nicks = None;
                        } else if kit::icon_button(ui, icons::CHECK, true, true, "Сохранить", None).clicked() {
                            acts.push(Do::Ask(Ask::Nicks { team: team.id, person: person.id, nicks: split(text) }));
                            page.edit.nicks = None;
                        } else {
                            ui.add(egui::TextEdit::singleline(text).hint_text("Ники через запятую: Ник#12345").desired_width(ui.available_width() - 8.0).margin(Vec2::new(8.0, 5.0)).char_limit(400));
                        }
                    }
                    _ => {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let text = if person.nicks.is_empty() { "ник не указан, матчи не находятся".to_owned() } else { person.nicks.join(", ") };
                            ui.add(egui::Label::new(RichText::new(text).size(13.0).color(if person.nicks.is_empty() { p.warning } else { p.text_secondary })).truncate());
                            if writes && kit::icon_button_sized(ui, icons::PENCIL_SIMPLE, 26.0, false, true, "Под какими никами играет", None, None).clicked() {
                                page.edit.nicks = Some((person.id, person.nicks.join(", ")));
                            }
                        });
                    }
                }
            });
        });
    });
}
fn own_matches(ui: &mut egui::Ui, teams: &Teams, team: &Team, p: &Palette, acts: &mut Vec<Do>) {
    ui.label(kit::semibold("Мои реплеи", 16.0).color(p.text));
    let sync = page::sync_of(teams, team.id);
    let mut on = sync.on;
    let found = teams.local.found.len();
    let about = if teams.local.left > 0 { format!("Читаю папку игры, осталось {}", teams.local.left) } else { format!("Отправляются матчи, где есть кто-то из состава. На этом компьютере реплеев: {found}. Файлы игры только читаются") };
    kit::settings_card(ui, icons::CLOUD_ARROW_UP, "Отправлять мои реплеи в базу команды", &about, |ui| {
        if kit::toggle_switch(ui, &mut on).changed() {
            acts.push(Do::Sync(on, sync.from));
        }
        if on {
            let days = (now() - sync.from) / page::DAY;
            let text = match days {
                _ if sync.from == 0 => "все, какие есть".to_owned(),
                0 => "только новые".to_owned(),
                _ => format!("с {}", super::base::short_date(Some(sync.from))),
            };
            egui::ComboBox::from_id_salt("team sync from").width(150.0).selected_text(text).show_ui(ui, |ui| {
                for (name, from) in [("только новые", now()), ("за 7 дней", now() - 7 * page::DAY), ("за 30 дней", now() - page::MONTH), ("за 90 дней", now() - 3 * page::MONTH), ("все, какие есть", 0)] {
                    if ui.selectable_label(false, name).clicked() {
                        acts.push(Do::Sync(true, from));
                    }
                }
            });
        }
    });
    let refused = teams.refused.iter().filter(|((of, _), why)| *of == team.id && **why != No::TakenOut).count();
    if refused > 0 {
        ui.label(RichText::new(format!("Не принято сервером: {refused}. Обычно это повреждённые файлы.")).size(12.5).color(p.warning));
    }
    let megabytes = |bytes: u64| bytes as f64 / 1_048_576.0;
    kit::settings_card(ui, icons::HARD_DRIVES, "Место на сервере", "Реплеи и разборы всей команды", |ui| {
        ui.label(RichText::new(format!("{:.0} из {:.0} МБ", megabytes(team.used), megabytes(team.room))).size(13.5).color(p.text));
        let part = team.used as f32 / team.room.max(1) as f32;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 6.0), Sense::hover());
        ui.painter().rect_filled(rect, 3.0, p.control_hover);
        let mut full = rect;
        full.set_width(rect.width() * part.clamp(0.0, 1.0));
        ui.painter().rect_filled(full, 3.0, if part > 0.9 { p.warning } else { p.accent });
    });
}
fn the_end(ui: &mut egui::Ui, page: &mut Page, team: &Team, my_rank: Rank, p: &Palette, acts: &mut Vec<Do>) {
    ui.add_space(12.0);
    if my_rank == Rank::Owner {
        match page.edit.title.take() {
            Some(mut title) => {
                let is_done = ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut title).desired_width(260.0).margin(Vec2::new(10.0, 7.0)).char_limit(40));
                    kit::button(ui, Some(icons::CHECK), "Переименовать", true).clicked() && !title.trim().is_empty()
                }).inner;
                if is_done {
                    acts.push(Do::Ask(Ask::Rename { team: team.id, name: title.trim().to_owned() }));
                } else {
                    page.edit.title = Some(title);
                }
            }
            None => {
                if kit::button(ui, Some(icons::PENCIL_SIMPLE), "Переименовать команду", false).clicked() {
                    page.edit.title = Some(team.name.clone());
                }
            }
        }
    }
    let (sure, label, question, ask) = if my_rank == Rank::Owner {
        (Sure::Close, "Закрыть команду", "Команда, её состав и все реплеи на сервере удалятся насовсем. Файлы на компьютерах людей останутся.", Ask::Close { team: team.id })
    } else {
        (Sure::Leave, "Выйти из команды", "Ваши матчи останутся в базе команды, вернуться можно по коду.", Ask::Leave { team: team.id })
    };
    if page.edit.sure == Some(sure) {
        kit::info_bar(ui, p.danger, icons::WARNING, label, question);
        ui.horizontal(|ui| {
            if kit::button(ui, None, "Отмена", true).clicked() {
                page.edit.sure = None;
            }
            if kit::button(ui, Some(icons::TRASH), label, false).clicked() {
                acts.push(Do::Ask(ask));
                page.edit.sure = None;
            }
        });
    } else if kit::button(ui, Some(icons::SIGN_OUT), label, false).clicked() {
        page.edit.sure = Some(sure);
    }
    ui.add_space(16.0);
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
