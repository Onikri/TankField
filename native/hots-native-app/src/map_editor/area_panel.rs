//! The outline and the layers of an area are edited as a single piece.
use super::fresh_panel::{family_color, heading, percent, tile};
use super::line_panel::{fixed, water_picker};
use super::relief_panel::slider;
use super::overlay::{number, SYMMETRIES};
use super::Editor;
use crate::egui::{self, Align2, FontId, RichText, Vec2};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{area_of, Area, AreaSort, Family, Form, Plan, Walls, FAMILIES};

impl Editor {
    pub(super) fn area_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        let mut new = self.areas.is_new;
        if kit::segmented(
            ui,
            "area mode",
            &mut new,
            &[(true, "Новая", None), (false, "Править", None)],
        ) {
            self.drop_the_area();
            self.areas.is_new = new;
            self.areas.chosen = None;
        }
        let selected = self.areas.chosen.is_some();
        if !new && !selected {
            ui.label("Щёлкните область на карте или выберите её в списке.");
            self.area_list(ui, p);
            return self.draft_strip(ui, p);
        }
        let mut area = self.area_in_hand();
        let mut sort = AreaSort::of(&area.look).unwrap_or(AreaSort::Forest);
        let choice = sorts(ui, p, sort);
        if self.own_area_list(ui, p, &area) {
            area = self.area_in_hand();
            sort = AreaSort::of(&area.look).unwrap_or(AreaSort::Forest);
        }
        let mut family = Family::of(&area.family);
        let mut terrain = None;
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            let index = FAMILIES
                .iter()
                .position(|f| f.key == family.key)
                .unwrap_or_default();
            ui.painter()
                .circle_filled(dot.center(), 7.0, family_color(index));
            egui::ComboBox::from_id_salt("area terrain")
                .width(ui.available_width())
                .selected_text(family.label)
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, option) in FAMILIES.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot.center(), 6.0, family_color(i));
                            if ui
                                .selectable_label(option.key == family.key, option.label)
                                .clicked()
                            {
                                terrain = Some(option);
                            }
                        });
                    }
                })
                .response
                .on_hover_text("Местность и набор предметов");
        });
        if choice.is_some() || terrain.is_some() {
            sort = choice.unwrap_or(sort);
            family = terrain.unwrap_or(family);
            if sort.key() != area.look || family.key != area.family {
                self.area_as(sort, family.key);
                area = self.area_in_hand();
            }
        }
        let about = AreaSort::ALL
            .iter()
            .find(|one| one.0 == sort)
            .map_or("", |one| one.3);
        ui.label(RichText::new(about).size(12.5).color(p.text_secondary));
        ui.horizontal(|ui| {
            if kit::button(ui, Some(icons::SHUFFLE), "Другой вид", true)
                .on_hover_text("Новая расстановка в том же контуре (Пробел)")
                .clicked()
            {
                self.another_look();
                area = self.area_in_hand();
            }
            kit::keycap(ui, "Пробел");
        });
        let old = area.clone();
        let detailed = ui.make_persistent_id("area details");
        let mut more = ui.data(|d| d.get_temp::<bool>(detailed)).unwrap_or(false);
        if let Some(maze) = &mut area.maze {
            heading(ui, p, "Стены");
            let mut wide = f64::from(maze.wide);
            slider(ui, p, "Ширина проходов", &mut wide, 1.0..=5.0, 0);
            maze.wide = wide.round() as u8;
            percent(ui, p, "Обрушилось %", &mut maze.fallen);
            super::relief_panel::check(ui, &mut maze.has_rooms, "Комнаты с дверями, а не ходы");
        }
        if !area.growth.is_empty() {
            heading(ui, p, "Густота");
            for (i, growth) in area.growth.iter_mut().enumerate() {
                if i > 0 && !more {
                    continue;
                }
                if more {
                    let label = growth
                        .seeds
                        .first()
                        .and_then(|s| self.browser.library.as_ref()?.entry(&s.name))
                        .map_or_else(|| format!("Слой {}", i + 1), |entry| entry.label.clone());
                    ui.label(RichText::new(label).size(12.5).color(p.text_secondary));
                }
                fixed(ui, p, "Шаг, кл", &mut growth.every, 0.5..=16.0);
                percent(ui, p, "Заполнение %", &mut growth.share);
                if more {
                    let previous = growth.sizes[0];
                    fixed(ui, p, "Размер от", &mut growth.sizes[0], 0.3..=3.0);
                    fixed(ui, p, "Размер до", &mut growth.sizes[1], 0.3..=3.0);
                    if growth.sizes[0].real() > growth.sizes[1].real() {
                        if previous != growth.sizes[0] {
                            growth.sizes[1] = growth.sizes[0];
                        } else {
                            growth.sizes[0] = growth.sizes[1];
                        }
                    }
                }
            }
            ui.label(
                RichText::new("Чем меньше шаг, тем гуще растут предметы.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
        }
        if area.water.is_none() {
            let is_flat = area.land.form == Form::Flat;
            heading(ui, p, "Рельеф");
            kit::segmented(
                ui,
                "walls",
                &mut area.land.walls,
                &[
                    (Walls::None, if is_flat { "Нет" } else { "Склоны" }, None),
                    (Walls::Rock, "Скалы", None),
                    (Walls::Made, "Кладка", None),
                ],
            );
            if !is_flat || area.land.walls != Walls::None {
                fixed(ui, p, "Высота, кл", &mut area.land.height, -4.0..=12.0);
                fixed(ui, p, "Склон, кл", &mut area.land.slope, 0.5..=16.0);
            }
            // there is no way out of a pit: the game has no walls for it
            if area.land.walls != Walls::None && area.land.height.real() >= 0.0 {
                ui.horizontal(|ui| {
                    ui.label("Спусков со скал");
                    ui.add(egui::DragValue::new(&mut area.land.ways).range(0..=8));
                });
                if area.land.ways > 0 {
                    fixed(ui, p, "Их ширина, кл", &mut area.land.wide, 2.0..=16.0);
                }
            }
        }
        if let Some(water) = &mut area.water {
            heading(ui, p, "Вода");
            percent(ui, p, "Покрытие %", &mut water.share);
            fixed(ui, p, "Уровень", &mut water.surface, 4.0..=10.0);
            fixed(ui, p, "Глубина", &mut water.depth, 0.2..=4.0);
            water_picker(ui, &mut water.look, &self.painting.colors.waters);
        }
        if let Some(houses) = &mut area.houses {
            heading(ui, p, "План поселения");
            kit::segmented(
                ui,
                "plan",
                &mut houses.plan,
                &[
                    (Plan::Street, "Улица", None),
                    (Plan::Round, "Площадь", None),
                    (Plan::Blocks, "Кварталы", None),
                ],
            );
            fixed(ui, p, "Между домами", &mut houses.every, 0.0..=12.0);
            fixed(ui, p, "Улица, кл", &mut houses.width, 1.0..=16.0);
            ui.horizontal(|ui| {
                ui.label("Вещей у дома");
                ui.add(egui::DragValue::new(&mut houses.many).range(0..=12));
            });
            let defaults = area_of(sort, Family::of(&area.family))
                .houses
                .unwrap_or_default();
            ui.horizontal(|ui| {
                let mut lamps = !houses.lamps.is_empty();
                let mut fence = houses.fence.is_some();
                if ui
                    .add_enabled(
                        lamps || !defaults.lamps.is_empty(),
                        egui::Checkbox::new(&mut lamps, "Фонари"),
                    )
                    .changed()
                {
                    houses.lamps = if lamps { defaults.lamps } else { Vec::new() };
                }
                if ui
                    .add_enabled(
                        fence || defaults.fence.is_some(),
                        egui::Checkbox::new(&mut fence, "Забор"),
                    )
                    .changed()
                {
                    houses.fence = if fence { defaults.fence } else { None };
                }
            });
        }
        if !area.herds.is_empty() {
            let mut many = area.herds[0].many;
            ui.horizontal(|ui| {
                ui.label("Зверушек каждого вида");
                if ui
                    .add(egui::DragValue::new(&mut many).range(0..=12))
                    .changed()
                {
                    for herd in &mut area.herds {
                        herd.many = many;
                    }
                }
            });
        }
        if kit::button(ui, Some(icons::SLIDERS_HORIZONTAL), "Ещё настройки", more)
            .on_hover_text("Размеры, край, рельеф и симметрия")
            .clicked()
        {
            more = !more;
            ui.data_mut(|d| d.insert_temp(detailed, more));
        }
        if more {
            fixed(ui, p, "Неровный край", &mut area.rough, 0.0..=6.0);
            if area.land.form != Form::Flat {
                percent(ui, p, "Размыв %", &mut area.land.wear);
                fixed(ui, p, "Крупность", &mut area.land.size, 1.0..=32.0);
            }
            ui.horizontal(|ui| {
                super::relief_panel::check(ui, &mut area.is_shut, "Непроходимо");
                super::relief_panel::check(ui, &mut area.is_bent, "Плавный край");
            });
            let symmetry = if selected {
                &mut area.symmetry
            } else {
                &mut self.project.symmetry
            };
            let before = *symmetry;
            egui::ComboBox::from_id_salt("area symmetry")
                .width(ui.available_width() - 8.0)
                .selected_text(
                    SYMMETRIES
                        .iter()
                        .find(|s| s.0 == *symmetry)
                        .map_or("", |s| s.1),
                )
                .show_ui(ui, |ui| {
                    for (kind, name) in SYMMETRIES {
                        ui.selectable_value(symmetry, kind, name);
                    }
                })
                .response
                .on_hover_text("Симметрия области");
            if !selected && before != *symmetry {
                self.touched();
            }
        }
        if selected || old != area {
            self.tune_area(area, ui.input(|input| input.pointer.primary_down()));
        }
        if selected {
            ui.horizontal(|ui| {
                if kit::button(ui, Some(icons::COPY), "Копия", false)
                    .on_hover_text("Скопировать область (D)")
                    .clicked()
                {
                    self.double_area();
                }
                if kit::button(ui, Some(icons::TRASH), "Убрать", false)
                    .on_hover_text("Удалить область (Del)")
                    .clicked()
                {
                    self.remove_area();
                }
            });
            if kit::button(ui, None, "Разобрать на предметы", false)
                .on_hover_text(
                    "Каждый предмет можно будет двигать отдельно. Целиком область уже не сдвинуть.",
                )
                .clicked()
            {
                self.bake_area();
            }
        }
        self.keep_area_row(ui);
        self.area_list(ui, p);
        self.draft_strip(ui, p);
    }

    /// The user's own ones; whether another one was taken.
    fn own_area_list(&mut self, ui: &mut egui::Ui, p: &Palette, now: &Area) -> bool {
        let all = self.own_areas();
        if all.is_empty() && self.areas.forgotten.is_none() {
            return false;
        }
        heading(ui, p, "Свои");
        let (mut taken, mut gone) = (None, None);
        for (path, own) in all.iter() {
            ui.push_id(path, |ui| {
                ui.horizontal(|ui| {
                    let width = ui.available_width() - 40.0;
                    let (rect, response) = tile(ui, p, width, 32.0, own.over(now) == *now);
                    let sort = AreaSort::of(&own.area.look).unwrap_or(AreaSort::Forest);
                    symbol(ui.painter(), rect.left_center() + Vec2::new(18.0, 0.0), p.accent, sort);
                    let text = egui::Rect::from_min_max(rect.min + Vec2::new(38.0, 0.0), rect.max - Vec2::new(6.0, 0.0));
                    let label = RichText::new(&own.name).size(13.0).color(p.text);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(text).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        ui.add(egui::Label::new(label).truncate().selectable(false).sense(egui::Sense::hover()));
                    });
                    if response.on_hover_text(format!("{} · {}", own.name, Family::of(&own.area.family).label)).clicked() {
                        taken = Some(own.clone());
                    }
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать шаблон", None).clicked() {
                        gone = Some(path.clone());
                    }
                });
            });
        }
        if let Some(name) = self.areas.forgotten.as_ref().map(|own| own.name.clone()) {
            if kit::button(ui, Some(icons::ARROW_U_UP_LEFT), "Вернуть шаблон", false)
                .on_hover_text(format!("Убран «{name}»"))
                .clicked()
            {
                self.remember_area();
            }
        }
        if let Some(path) = gone {
            self.forget_area(&path);
        }
        if let Some(own) = &taken {
            self.area_as_own(own);
        }
        taken.is_some()
    }

    fn keep_area_row(&mut self, ui: &mut egui::Ui) {
        let id = ui.make_persistent_id("own area name");
        let Some(mut name) = ui.data(|d| d.get_temp::<String>(id)) else {
            if kit::button(ui, Some(icons::FLOPPY_DISK), "Сохранить как шаблон", false)
                .on_hover_text("Эти настройки можно будет рисовать снова на любой карте")
                .clicked()
            {
                ui.data_mut(|d| d.insert_temp(id, String::new()));
            }
            return;
        };
        let field = ui.add(
            egui::TextEdit::singleline(&mut name)
                .hint_text("Название шаблона")
                .desired_width(f32::INFINITY),
        );
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let mut is_open = true;
        ui.horizontal(|ui| {
            if (kit::button(ui, Some(icons::CHECK), "Сохранить", true).clicked() || entered)
                && !name.trim().is_empty()
            {
                self.keep_area(&name);
                is_open = false;
            }
            is_open &= !kit::button(ui, None, "Отмена", false).clicked();
        });
        ui.data_mut(|d| {
            if is_open {
                d.insert_temp(id, name);
            } else {
                d.remove::<String>(id);
            }
        });
    }

    fn area_list(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let areas: Vec<_> = self
            .project
            .areas()
            .map(|(id, area)| {
                let [x, y] = area.middle().real();
                (
                    id,
                    format!(
                        "{} · {} / {}",
                        super::areas::name_of(area),
                        number(x),
                        number(y)
                    ),
                )
            })
            .collect();
        heading(ui, p, &format!("Области на карте · {}", areas.len()));
        for (id, name) in areas {
            if kit::button(ui, None, &name, self.areas.chosen == Some(id))
                .on_hover_text("Править эту область")
                .clicked()
            {
                self.drop_the_area();
                self.areas.chosen = Some(id);
                self.areas.is_new = false;
                ui.scroll_to_rect(ui.min_rect(), Some(egui::Align::Min));
            }
        }
    }
}

/// the heading a kind of area stands under
fn group_of(sort: AreaSort) -> &'static str {
    use AreaSort::*;
    match sort {
        Forest | Grove | Meadow | Rocks | Crystals | DeadWood => "Природа",
        Mountains | Hills | Plateau | Caves | Chasm | Dunes | Terraces | Crater => "Рельеф",
        Swamp | Lake | Islands | Oasis => "Вода",
        Village | Town | Camp | Market | Fort | Mine => "Поселения",
        Orchard | Field | Park | Maze => "Сады и поля",
        Graveyard | Ruins | Circle => "Старина",
    }
}

fn sorts(ui: &mut egui::Ui, p: &Palette, current: AreaSort) -> Option<AreaSort> {
    let mut choice = None;
    let width = (ui.available_width() - 16.0) / 3.0;
    for group in ["Природа", "Рельеф", "Вода", "Поселения", "Сады и поля", "Старина"] {
        let types: Vec<_> = AreaSort::ALL.into_iter().filter(|row| group_of(row.0) == group).collect();
        heading(ui, p, group);
        for row in types.chunks(3) {
            ui.horizontal(|ui| {
                for &(sort, _, label, about) in row {
                    let (rect, response) = tile(ui, p, width, 42.0, sort == current);
                    let painter = ui.painter();
                    symbol(
                        painter,
                        rect.center_top() + Vec2::new(0.0, 12.0),
                        p.accent,
                        sort,
                    );
                    painter.text(
                        rect.center_bottom() - Vec2::new(0.0, 11.0),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(12.0),
                        p.text,
                    );
                    if response.on_hover_text(about).clicked() {
                        choice = Some(sort);
                    }
                }
            });
        }
    }
    choice
}

fn symbol(painter: &egui::Painter, at: egui::Pos2, color: egui::Color32, sort: AreaSort) {
    let stroke = egui::Stroke::new(1.45_f32, color);
    let at_xy = |x, y| at + Vec2::new(x, y);
    let path = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at_xy(x, y)).collect(),
            stroke,
        ));
    };
    let icon = |glyph: &str| {
        painter.text(
            at,
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(17.0),
            color,
        );
    };
    match sort {
        AreaSort::Forest => icon(icons::TREE_EVERGREEN),
        AreaSort::Meadow => icon(icons::FLOWER),
        AreaSort::Swamp => icon(icons::WAVES),
        AreaSort::Village => icon(icons::HOUSE),
        AreaSort::Camp => icon(icons::FIRE),
        AreaSort::Dunes => icon(icons::WAVE_SINE),
        AreaSort::Terraces => icon(icons::STAIRS),
        AreaSort::Crater => icon(icons::TARGET),
        AreaSort::Crystals => icon(icons::DIAMOND),
        AreaSort::DeadWood => icon(icons::AXE),
        AreaSort::Islands => icon(icons::ISLAND),
        AreaSort::Oasis => icon(icons::DROP),
        AreaSort::Orchard => icon(icons::TREE),
        AreaSort::Field => icon(icons::GRAINS),
        AreaSort::Park => icon(icons::PARK),
        AreaSort::Maze => icon(icons::SQUARES_FOUR),
        AreaSort::Graveyard => icon(icons::GHOST),
        AreaSort::Ruins => icon(icons::COLUMNS),
        AreaSort::Circle => icon(icons::CIRCLE_DASHED),
        AreaSort::Market => icon(icons::STOREFRONT),
        AreaSort::Fort => icon(icons::CASTLE_TURRET),
        AreaSort::Mine => icon(icons::HAMMER),
        AreaSort::Mountains => path(&[
            (-10., 6.),
            (-4., -7.),
            (0., 1.),
            (4., -4.),
            (10., 6.),
            (-10., 6.),
        ]),
        AreaSort::Hills => path(&[
            (-10., 5.),
            (-7., 0.),
            (-3., -4.),
            (0., -3.),
            (4., 1.),
            (7., 0.),
            (10., 4.),
        ]),
        AreaSort::Plateau => path(&[
            (-10., 6.),
            (-6., 6.),
            (-6., -5.),
            (3., -5.),
            (10., 6.),
        ]),
        AreaSort::Rocks => {
            for (x, y, r) in [(-6., 3., 3.5), (1., -2., 5.), (7., 4., 2.8)] {
                painter.circle_stroke(at_xy(x, y), r, stroke);
            }
        }
        AreaSort::Caves => {
            for side in [-1., 1.] {
                path(&[
                    (side * 9., -7.),
                    (side * 4., -4.),
                    (side * 5., 0.),
                    (side * 2., 4.),
                    (side * 5., 7.),
                    (side * 9., 7.),
                ]);
            }
        }
        AreaSort::Chasm => {
            path(&[(-10., -5.), (-4., -5.), (-2., 6.), (2., 6.), (4., -5.), (10., -5.)]);
        }
        AreaSort::Grove => {
            for x in [-5., 5.] {
                painter.circle_stroke(at_xy(x, -2.), 4., stroke);
                path(&[(x, 2.), (x, 7.)]);
            }
        }
        AreaSort::Lake => {
            path(&[
                (-10., 0.),
                (-5., -5.),
                (0., -3.),
                (6., -5.),
                (10., 0.),
                (6., 5.),
                (-2., 6.),
                (-8., 4.),
                (-10., 0.),
            ]);
            path(&[(-4., 1.), (4., 1.)]);
        }
        AreaSort::Town => {
            for (x, y) in [(-6., 0.), (0., -5.), (6., 0.)] {
                path(&[
                    (x - 3., 6.),
                    (x - 3., y),
                    (x + 3., y),
                    (x + 3., 6.),
                    (x - 3., 6.),
                ]);
            }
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
