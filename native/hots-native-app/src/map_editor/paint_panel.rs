//! Map textures and the game's texture picker share the pencil's left column.
use super::painting::{Kind, Slot};
use super::relief_panel::{modes, slider};
use super::Editor;
use crate::egui::{self, Align2, Color32, FontId, RichText, Stroke, StrokeKind};
use crate::theme::{self, Palette};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{Grain, GrainForm, MIXES};
use std::collections::BTreeSet;

#[derive(Clone, Default)]
struct Picker {
    place: u8,
    name: String,
    search: String,
    theme: String,
    stuff: String,
    reset_scroll: bool,
}

impl Editor {
    pub(super) fn paint_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        let id = ui.make_persistent_id("texture picker");
        let slots = self.slots();
        if let Some(mut picker) = ui.data_mut(|data| data.remove_temp::<Picker>(id)) {
            if let Some(slot) = slots
                .iter()
                .find(|s| s.place == picker.place && s.name == picker.name)
            {
                if self.pick_texture(ui, p, &mut picker, slot, &slots) {
                    ui.data_mut(|data| data.insert_temp(id, picker));
                } else {
                    ui.scroll_to_cursor(Some(egui::Align::Min));
                }
                return;
            }
        }

        modes(ui, p, &mut self.painting.hand.kind, &Kind::ALL);
        if slots.is_empty() {
            ui.label("Текстуры карты пока недоступны");
        } else {
            let mut is_mix = self.painting.hand.mix.is_some();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut is_mix, false, "Одна текстура");
                ui.selectable_value(&mut is_mix, true, "Готовые краски");
            });
            if is_mix {
                if self.painting.hand.mix.is_none() {
                    self.take_mix(&MIXES[0]);
                }
                self.mixes(ui, p, &slots);
            } else {
                self.painting.hand.mix = None;
                self.map_textures(ui, p, &slots, id);
                self.grains(ui, p);
            }
        }
        let hand = &mut self.painting.hand;
        if hand.kind != Kind::Area {
            slider(ui, p, "Радиус, кл", &mut hand.radius, 0.5..=20.0, 1);
        }
        slider(ui, p, "Мягкость края", &mut hand.soft, 0.0..=1.0, 2);
        slider(ui, p, "Сила", &mut hand.force, 0.1..=1.0, 2);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Рисунок земли, %").size(13.0).color(p.text_secondary))
                .on_hover_text("Крупнее или мельче рисунок всех текстур карты. 100: как на картах игры. Видно после «Собрать»");
            let now = self.project.pattern.map_or(100.0, |by| by.real() * 100.0);
            if let Some(new) = super::inspector::number_field(ui, "pattern", now, 25.0..=400.0, 1.0, "") {
                self.set_the_pattern(new / 100.0);
            }
        });
        self.draft_strip(ui, p);
    }

    /// Paints of several textures, group by group, each with a stroke of it in this map's own pictures.
    fn mixes(&mut self, ui: &mut egui::Ui, p: &Palette, slots: &[Slot]) {
        let wide = ((ui.available_width() - 6.0) / 2.0).floor();
        let mut taken = None;
        for group in MIXES.chunk_by(|a, b| a.group == b.group) {
            ui.label(kit::semibold(group[0].group, 13.0).color(p.text));
            for row in group.chunks(2) {
                ui.horizontal(|ui| {
                    for mix in row {
                        let (rect, response) = ui.allocate_exact_size(egui::vec2(wide, wide * 0.62 + 20.0), egui::Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let is_taken = self.painting.hand.mix == Some(mix.key);
                        let picture = egui::Rect::from_min_size(rect.min, egui::vec2(wide, wide * 0.62));
                        ui.painter().rect_filled(rect, 5.0, if is_taken { kit::mix(p.layer, p.accent, 0.16) } else if response.hovered() { p.control_hover } else { p.control });
                        if let Some(texture) = self.picture_of_mix(&ui.ctx().clone(), mix, slots) {
                            ui.painter().image(texture, picture, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 10.0), Align2::CENTER_CENTER, mix.label, FontId::proportional(12.0), p.text);
                        if is_taken {
                            ui.painter().rect_stroke(rect, 5.0, Stroke::new(2.0, p.accent), StrokeKind::Inside);
                        }
                        if response.on_hover_text(mix.about).clicked() {
                            taken = Some(mix);
                        }
                    }
                });
            }
        }
        if let Some(mix) = taken {
            self.take_mix(mix);
        }
    }
    /// How the one texture lies.
    fn grains(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let hand = &mut self.painting.hand;
        if !hand.kind.lays() {
            return;
        }
        ui.label(kit::semibold("Узор", 13.0).color(p.text));
        ui.horizontal_wrapped(|ui| {
            for (form, _, label, about) in GrainForm::ALL {
                if ui.selectable_label(hand.grain.form == form, label).on_hover_text(about).clicked() {
                    hand.grain.form = form;
                }
            }
        });
        if hand.grain.form != GrainForm::Even {
            let (mut size, mut share) = (hand.grain.size.real(), hand.grain.share.real());
            slider(ui, p, "Размер узора, кл", &mut size, 0.4..=12.0, 1);
            slider(ui, p, "Сколько его", &mut share, 0.05..=1.0, 2);
            hand.grain = Grain::new(hand.grain.form, size, share);
        }
    }

    fn map_textures(&mut self, ui: &mut egui::Ui, p: &Palette, slots: &[Slot], id: egui::Id) {
        let now = self.texture_in_hand();
        let last = ui.data(|data| data.get_temp::<u8>(id.with("selected")));
        let matches = |s: &&Slot| now.as_ref() == Some(&s.name);
        let mut selected = slots
            .iter()
            .filter(matches)
            .find(|s| Some(s.place) == last)
            .or_else(|| slots.iter().find(matches))
            .unwrap_or(&slots[0]);
        let muted = !self.painting.hand.kind.lays();
        if let Some(slot) = self.texture_grid(ui, p, slots, Some(selected.place), true, muted) {
            selected = slot;
            self.painting.hand.texture = Some(slot.name.clone());
            if muted {
                self.painting.hand.kind = Kind::Brush;
            }
        }
        ui.data_mut(|data| data.insert_temp(id.with("selected"), selected.place));
        let mut title = selected.label.clone();
        if !selected.stuff.is_empty() {
            title += &format!(" · {}", selected.stuff);
        }
        ui.label(kit::semibold(title, 13.0).color(p.text));
        ui.horizontal(|ui| {
            if kit::button(ui, None, "Заменить…", false)
                .on_hover_text("Выбрать текстуру из игры")
                .clicked()
            {
                let picker = Picker {
                    place: selected.place,
                    name: selected.name.clone(),
                    reset_scroll: true,
                    ..Default::default()
                };
                ui.data_mut(|data| data.insert_temp(id, picker));
                ui.memory_mut(|mem| mem.request_focus(id.with("search")));
                ui.scroll_to_cursor(Some(egui::Align::Min));
            }
            if selected.is_own
                && kit::button(ui, None, "Вернуть прежнюю", false)
                    .on_hover_text("Вернуть исходную текстуру карты")
                    .clicked()
            {
                self.swap_texture(selected.place, None);
            }
        });
    }

    pub(super) fn texture_grid<'a>(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        slots: &'a [Slot],
        selected: Option<u8>,
        numbered: bool,
        muted: bool,
    ) -> Option<&'a Slot> {
        let mut picked = None;
        let multiple = slots.first().map(|s| s.set) != slots.last().map(|s| s.set);
        if multiple {
            ui.label(
                RichText::new("У разных частей карты свои наборы текстур")
                    .size(12.5)
                    .color(p.text_secondary),
            );
        }

        let side = tile_size(ui);
        for set in slots.chunk_by(|a, b| a.set == b.set) {
            if multiple {
                ui.label(kit::semibold(format!("Набор {}", set[0].set + 1), 13.0).color(p.text));
            }
            for row in set.chunks(4) {
                ui.horizontal(|ui| {
                    for slot in row {
                        let key = slot.place % 8 + 1;
                        let tip = format!(
                            "{} · {}\n{}",
                            if numbered {
                                key.to_string()
                            } else {
                                format!("Набор {}", slot.set + 1)
                            },
                            slot.label,
                            slot.stuff
                        );
                        let response = self
                            .texture_tile(
                                ui,
                                p,
                                side,
                                &slot.name,
                                if numbered {
                                    Some((key, slot.is_free))
                                } else {
                                    None
                                },
                                selected == Some(slot.place),
                                muted,
                            )
                            .on_hover_text(tip);
                        if response.clicked() {
                            picked = Some(slot);
                        }
                    }
                });
            }
        }
        picked
    }

    fn pick_texture(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        picker: &mut Picker,
        slot: &Slot,
        slots: &[Slot],
    ) -> bool {
        let search_id = ui.make_persistent_id("texture picker").with("search");
        let escape =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut back = false;
        ui.horizontal(|ui| {
            back = kit::button(ui, Some(icons::ARROW_LEFT), "Назад", false)
                .on_hover_text("Закрыть без изменений (Esc)")
                .clicked();
            ui.label(
                kit::semibold(
                    format!("Набор {} · {}", slot.set + 1, slot.place % 8 + 1),
                    13.0,
                )
                .color(p.text),
            );
        });
        if escape || back {
            ui.memory_mut(|mem| mem.surrender_focus(search_id));
            return false;
        }
        ui.label(kit::semibold(&slot.label, 14.0).color(p.text));
        if slot.is_free {
            ui.label(
                RichText::new("Место свободно. Земля на карте не изменится")
                    .size(12.5)
                    .color(p.text_secondary),
            );
        } else {
            egui::Frame::new()
                .fill(kit::with_alpha(p.warning, 0.14))
                .corner_radius(6)
                .inner_margin(egui::Margin::same(7))
                .show(ui, |ui| {
                    ui.label(
                        kit::semibold("Вся земля с этой текстурой в наборе станет другой", 13.0)
                            .color(p.text),
                    );
                });
        }

        if kit::button(ui, Some(icons::IMAGE), "Своя картинка…", false)
            .on_hover_text("PNG, JPG или WebP. Берётся середина; лучше, если края сходятся сами с собой")
            .clicked()
        {
            self.ask_for_a_ground(slot.place);
            return false;
        }

        let grounds = self.painting.colors.grounds.clone();
        if grounds.is_empty() {
            ui.label(
                self.painting
                    .colors
                    .trouble
                    .as_deref()
                    .unwrap_or("Читаем текстуры игры…"),
            );
            ui.interact(
                ui.min_rect(),
                search_id,
                egui::Sense::focusable_noninteractive(),
            );
            keep_focus(ui, search_id);
            return true;
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut picker.search)
                .id(search_id)
                .hint_text("Поиск по названию или материалу")
                .desired_width(ui.available_width()),
        );
        let mut reset = search.changed() || picker.reset_scroll;
        picker.reset_scroll = false;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            reset |= filter(
                ui,
                "theme",
                "Все темы",
                &mut picker.theme,
                width,
                grounds.iter().map(|g| g.theme.as_str()),
            );
            reset |= filter(
                ui,
                "stuff",
                "Все материалы",
                &mut picker.stuff,
                width,
                grounds.iter().map(|g| g.stuff),
            );
        });
        let needle = picker.search.trim().to_lowercase();
        let found: Vec<_> = grounds
            .iter()
            .filter(|g| {
                (picker.theme.is_empty() || g.theme == picker.theme)
                    && (picker.stuff.is_empty() || g.stuff == picker.stuff)
                    && (needle.is_empty()
                        || [&g.label[..], &g.name, g.stuff]
                            .iter()
                            .any(|text| text.to_lowercase().contains(&needle)))
            })
            .collect();

        let mut picked = None;
        if found.is_empty() {
            ui.label(RichText::new("По этим условиям ничего не нашлось").color(p.text_secondary));
        } else {
            let height = (ui.clip_rect().bottom() - ui.cursor().top()).max(80.0);
            let mut list = egui::ScrollArea::vertical()
                .id_salt("game textures")
                .max_height(height)
                .auto_shrink(false);
            if reset {
                list = list.vertical_scroll_offset(0.0);
            }
            let side = tile_size(ui) - 3.0;
            list.show_rows(ui, side, found.len().div_ceil(4), |ui, rows| {
                for r in rows {
                    ui.horizontal(|ui| {
                        for g in &found[r * 4..(r * 4 + 4).min(found.len())] {
                            let used = slots.iter().any(|s| {
                                s.set == slot.set
                                    && s.place != slot.place
                                    && s.name.eq_ignore_ascii_case(&g.name)
                            });
                            let tip = format!(
                                "{} · {}\n{}{}",
                                g.label,
                                g.stuff,
                                g.name,
                                if used {
                                    "\nУже есть в этом наборе"
                                } else {
                                    ""
                                }
                            );
                            let response = self
                                .texture_tile(ui, p, side, &g.name, None, g.name == slot.name, used)
                                .on_hover_text(tip);
                            if response.clicked() && !used {
                                picked = Some(g.name.as_str());
                            }
                        }
                    });
                }
            });
        }
        if let Some(name) = picked {
            self.swap_texture(slot.place, Some(name));
            ui.memory_mut(|mem| mem.surrender_focus(search_id));
            return false;
        }
        keep_focus(ui, search_id);
        true
    }

    pub(super) fn texture_tile(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        side: f32,
        name: &str,
        badge: Option<(u8, bool)>,
        selected: bool,
        muted: bool,
    ) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let painter = ui.painter();
        if let Some(image) = self.picture_of(name) {
            painter.image(
                image,
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painter.rect_filled(rect, 0.0, Color32::from_white_alpha(32));
        } else {
            painter.rect_filled(rect, 4.0, p.control);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                icons::IMAGE,
                FontId::proportional(21.0),
                p.text_tertiary,
            );
        }
        if muted {
            painter.rect_filled(rect, 0.0, kit::with_alpha(p.layer, 0.62));
        }
        if muted && badge.is_none() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                icons::CHECK,
                FontId::proportional(22.0),
                p.text,
            );
        }
        if let Some((key, free)) = badge {
            let label = |rect: egui::Rect, text: &str, size: f32| {
                painter.rect_filled(rect, 3.0, Color32::from_black_alpha(185));
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::new(size, theme::semibold()),
                    Color32::WHITE,
                );
            };
            label(
                egui::Rect::from_min_size(rect.min + egui::vec2(4.0, 4.0), egui::vec2(16.0, 16.0)),
                &key.to_string(),
                12.0,
            );
            if free {
                label(
                    egui::Rect::from_min_max(
                        rect.left_bottom() + egui::vec2(3.0, -20.0),
                        rect.right_bottom() - egui::vec2(3.0, 3.0),
                    ),
                    "свободна",
                    10.5,
                );
            }
        }
        if selected {
            painter.rect_stroke(rect, 1.0, Stroke::new(3.0, p.accent), StrokeKind::Inside);
            painter.rect_stroke(
                rect.shrink(3.0),
                0.0,
                Stroke::new(1.0, Color32::WHITE),
                StrokeKind::Inside,
            );
        } else if response.hovered() {
            painter.rect_stroke(rect, 1.0, Stroke::new(2.0, p.text), StrokeKind::Inside);
        }
        if muted && badge.is_none() {
            response
        } else {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        }
    }
}

fn keep_focus(ui: &egui::Ui, search_id: egui::Id) {
    // The editor handles shortcuts before drawing the panel. Keep Escape
    // with the picker even after a click outside the search field.
    ui.memory_mut(|mem| {
        if mem.focused().is_none() {
            mem.request_focus(search_id);
        }
        if let Some(id) = mem.focused() {
            mem.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    escape: true,
                    ..Default::default()
                },
            );
        }
    });
}

fn tile_size(ui: &egui::Ui) -> f32 {
    ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0).floor()
}

fn filter<'a>(
    ui: &mut egui::Ui,
    id: &str,
    all: &str,
    value: &mut String,
    width: f32,
    options: impl Iterator<Item = &'a str>,
) -> bool {
    let mut changed = false;
    let choices: BTreeSet<_> = options.filter(|s| !s.is_empty()).collect();
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .truncate()
        .selected_text(if value.is_empty() {
            all
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            if ui.selectable_label(value.is_empty(), all).clicked() {
                value.clear();
                changed = true;
            }
            for choice in choices {
                if ui.selectable_label(value == choice, choice).clicked() {
                    *value = choice.to_owned();
                    changed = true;
                }
            }
        });
    changed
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
