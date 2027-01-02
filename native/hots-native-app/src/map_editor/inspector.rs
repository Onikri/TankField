//! The chosen things' properties and the map's own, on the right; the list of edits; the window with the user's maps.
use super::overlay::{color, left, number, SYMMETRIES};
use super::palette::row;
use super::{Editor, Side};
use crate::egui::{self, Frame, RichText, Vec2};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{Angle, At, Camp, Fixed, Symmetry, Thing, What, MOST_CAMPS};

const WIDTH: f32 = 284.0;

fn line(ui: &mut egui::Ui, p: &Palette, label: &str, what: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(26.0);
        left(
            ui,
            74.0,
            RichText::new(label).size(13.0).color(p.text_secondary),
        );
        what(ui);
    });
}
/// A number that is one edit when it is let go, however long it was drawn. The value on its way lies in egui's memory.
pub(super) fn number_field(
    ui: &mut egui::Ui,
    id: &str,
    now: f64,
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
    suffix: &str,
) -> Option<f64> {
    let id = ui.id().with(id);
    let mut value = ui.data(|data| data.get_temp::<f64>(id)).unwrap_or(now);
    let field = egui::DragValue::new(&mut value)
        .range(range)
        .speed(speed)
        .max_decimals(2)
        .suffix(suffix)
        .custom_parser(|text| text.replace(',', ".").parse().ok());
    let response = ui.add(field.custom_formatter(|x, _| number(x)));
    if response.changed() {
        ui.data_mut(|data| data.insert_temp(id, value));
    }
    let done = response.drag_stopped() || response.lost_focus();
    if done || !response.dragged() && !response.has_focus() {
        let was = ui.data_mut(|data| data.remove_temp::<f64>(id));
        return was.filter(|value| (value - now).abs() > 1e-6);
    }
    None
}

impl Editor {
    pub(super) fn inspector(&mut self, context: &egui::Context, p: &Palette, engine: &mut Engine) {
        egui::SidePanel::right("map editor properties")
            .exact_width(WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.base).inner_margin(egui::Margin {
                left: 0,
                right: 8,
                top: 0,
                bottom: 6,
            }))
            .show(context, |ui| {
                kit::layer_frame(p)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.spacing_mut().item_spacing.y = 9.0;
                        let mut shown = (self.rules_shown, self.history_shown);
                        if kit::segmented(
                            ui,
                            "editor-right",
                            &mut shown,
                            &[((false, false), "Свойства", None), ((true, false), "Правила", None), ((false, true), "История", None)],
                        ) {
                            (self.rules_shown, self.history_shown) = shown;
                        }
                        ui.add_space(2.0);
                        if self.rules_shown {
                            egui::ScrollArea::vertical()
                                .id_salt("map rules")
                                .auto_shrink(false)
                                .show(ui, |ui| self.rules_fields(ui, p, engine));
                        } else if self.history_shown {
                            self.history(ui, p);
                        } else if self.chosen.is_empty() {
                            egui::ScrollArea::vertical()
                                .id_salt("map itself")
                                .auto_shrink(false)
                                .show(ui, |ui| {
                                    self.map_itself(ui, p);
                                    self.film_fields(ui, p, engine);
                                });
                        } else {
                            egui::ScrollArea::vertical()
                                .auto_shrink(false)
                                .show(ui, |ui| {
                                    self.save_group(ui, p);
                                    self.of_the_chosen(ui, p);
                                });
                        }
                    });
            });
    }
    fn map_itself(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(kit::semibold("Карта", 15.0).color(p.text));
        let mut name = self.project.name.clone();
        if ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text("Название")
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            self.project.name = name;
            self.touched();
        }
        let ground = ground_label(&self.project.ground, self.project.own.as_ref());
        line(ui, p, "Земля", |ui| {
            drop(ui.label(RichText::new(ground).color(p.text)))
        });
        if let Some(own) = &self.project.own {
            let [w, h] = own.size;
            line(ui, p, "Размер", |ui| {
                ui.label(format!("{w} × {h} клеток"));
            });
        }
        let count = self.project.all_things().count();
        let areas = self.project.areas().count();
        let lines = self.project.lines().count();
        let camps = self.camp_count();
        for (label, total) in [
            ("Предметов", count),
            ("Областей", areas),
            ("Линий", lines),
            ("Лагерей", camps),
        ] {
            line(ui, p, label, |ui| {
                ui.label(total.to_string());
            });
        }
        let mut solid = !self.project.grid.ghosts;
        if kit::switch_row(ui, icons::WALL, "Сквозь декор не пройти", &mut solid) {
            self.project.grid.ghosts = !solid;
            self.touched();
        }
        if kit::switch_row(ui, icons::EYE_SLASH, "Туман войны в игре", &mut self.project.fog) {
            self.touched();
        }
        self.day_of_the_map(ui, p);
        self.packs_of_the_map(ui, p);
        let symmetry = SYMMETRIES
            .iter()
            .find(|one| one.0 == self.project.symmetry)
            .map_or("", |one| one.1);
        line(ui, p, "Симметрия", |ui| {
            drop(ui.label(RichText::new(symmetry).color(p.text)))
        });
        if let Some(book) = self.book.clone().filter(|book| !book.lights.is_empty()) {
            line(ui, p, "Свет", |ui| {
                const OWN: &str = "Как у земли";
                let mut light = self.project.light.clone();
                let label = book
                    .lights
                    .iter()
                    .find(|one| one.1 == light)
                    .map_or(if light.is_empty() { OWN } else { &light }, |one| &one.0)
                    .to_owned();
                egui::ComboBox::from_id_salt("map light")
                    .width(ui.available_width() - 8.0)
                    .truncate()
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut light, String::new(), OWN);
                        for (label, name) in &book.lights {
                            ui.selectable_value(&mut light, name.clone(), label);
                        }
                    });
                if light != self.project.light {
                    self.project.light = light;
                    self.touched();
                }
            });
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Щёлкните предмет на карте, чтобы увидеть его свойства. Двойной щелчок выбирает все такие же").size(12.5).color(p.text_secondary));
        if kit::button(ui, Some(icons::PLUS), "Новая карта…", false)
            .on_hover_text("Выбрать размер и местность")
            .clicked()
        {
            self.fresh.open();
        }
    }
    fn save_group(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let id = ui.make_persistent_id("prefab name");
        let Some(mut name) = ui.data_mut(|data| data.remove_temp::<String>(id)) else {
            if kit::button(ui, Some(icons::PLUS), "В заготовки", false)
                .on_hover_text("Сохранить выбранные предметы одной группой")
                .clicked()
            {
                ui.data_mut(|data| data.insert_temp(id, String::new()));
                ui.memory_mut(|mem| mem.request_focus(id.with("field")));
            }
            return;
        };
        ui.label(kit::semibold("Название заготовки", 13.0).color(p.text));
        let input = ui.add(
            egui::TextEdit::singleline(&mut name)
                .id(id.with("field"))
                .hint_text("Заготовка")
                .desired_width(ui.available_width()),
        );
        let mut save = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        ui.horizontal(|ui| {
            save |= kit::button(ui, None, "Сохранить", true)
                .on_hover_text("Сохранить группу (Enter)")
                .clicked();
            cancel |= kit::button(ui, None, "Отмена", false)
                .on_hover_text("Закрыть без сохранения")
                .clicked();
        });
        if !cancel && !(save && self.keep_prefab(&name)) {
            ui.data_mut(|data| data.insert_temp(id, name));
        }
    }

    fn of_the_chosen(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (Some(book), things) = (
            self.book.clone(),
            self.chosen
                .iter()
                .filter_map(|id| self.project.get(*id))
                .cloned()
                .collect::<Vec<Thing>>(),
        ) else {
            return;
        };
        let Some(first) = things.first() else { return };
        let one = things.len() == 1;
        if things.iter().any(Thing::is_decor)
            && kit::button(ui, Some(icons::SHUFFLE), "Случайный вид", false)
                .on_hover_text("Изменить модель, поворот и размер выбранных украшений")
                .clicked()
        {
            self.vary_the_chosen(super::vary::Varied {
                look: true,
                turn: true,
                size: true,
                ..self.varied
            });
        }
        // what bars the way is nobody's and has no health
        let units: Vec<&Thing> = things
            .iter()
            .filter(|thing| thing.is_unit() && !self.is_unseen(thing.what.name()))
            .collect();
        let heroes = things
            .iter()
            .filter(|thing| matches!(thing.what, What::Hero(_)))
            .count();
        if one {
            let library = self.browser.library.clone();
            let model_name = match &first.what {
                What::Camp(camp) => camp.kind.guards()[0],
                _ => first.what.name(),
            };
            let entry = library
                .as_ref()
                .and_then(|library| library.entry(model_name));
            let label = match &first.what {
                What::Camp(camp) => camp.kind.label(),
                _ => entry.map_or_else(
                    || book.label(first.what.name()),
                    |entry| entry.label.as_str(),
                ),
            };
            let label = entry.map_or_else(
                || super::palette::caption(label),
                |entry| super::library::Effect::label(entry, label),
            );
            ui.label(kit::semibold(label, 15.0).color(if first.is_unit() {
                color(p, first.player)
            } else {
                p.text
            }));
            let variation = match &first.what {
                What::Decor(decor) => decor.variation,
                _ => 0,
            };
            if let Some(model) = entry.and_then(|entry| {
                if first.is_camp() {
                    return entry.variants.first();
                }
                entry
                    .variants
                    .iter()
                    .find(|model| model.number == variation)
            }) {
                if !self.browser.open && !model.path.is_empty() {
                    if let Some(sign) = entry.and_then(super::library::Effect::of) {
                        self.effect_view(ui, p, model, sign, 148.);
                    } else {
                        self.model_view(ui, p, model, 148.);
                    }
                }
            }
            if !first.is_camp() {
                ui.label(
                    RichText::new(first.what.name())
                        .size(11.5)
                        .color(p.text_tertiary),
                )
                .on_hover_text(first.what.name());
            }
        } else {
            ui.label(kit::semibold(format!("Выбрано: {}", things.len()), 15.0).color(p.text));
        }
        if let Some(unit) = units.first() {
            let side = Side::of(unit.player);
            let is_same = units.iter().all(|thing| Side::of(thing.player) == side);
            let mut now = is_same.then_some(side);
            let all = [
                (Some(Side::Blue), "Синие", Some(p.team_blue)),
                (Some(Side::Red), "Красные", Some(p.team_red)),
                (Some(Side::Nobody), "Ничьи", Some(p.gold)),
            ];
            if kit::segmented(
                ui,
                "editor-owner",
                &mut now,
                if heroes > 0 { &all[..2] } else { &all },
            ) {
                if let Some(side) = now {
                    self.change("Сменить сторону", |thing| {
                        thing.player = match thing.what {
                            What::Hero(_) if Side::of(thing.player) == side => thing.player,
                            What::Hero(_) => hots_map_project::other_side(thing.player),
                            What::Unit(_) => side.troops(),
                            _ => thing.player,
                        }
                    });
                }
            }
        }
        if one {
            let [x, y] = first.at.real();
            let [left, bottom, right, top] = self.land.sides().map(f64::from);
            line(ui, p, "Место", |ui| {
                let speed = self.project.grid.step.real() / 8.0;
                let new = [
                    number_field(ui, "x", x, left..=right, speed, ""),
                    number_field(ui, "y", y, bottom..=top, speed, ""),
                ];
                if new != [None; 2] {
                    self.shift(At::of(new[0].unwrap_or(x), new[1].unwrap_or(y)).minus(first.at));
                }
            });
        }
        line(ui, p, "Поворот", |ui| {
            if kit::icon_button(
                ui,
                icons::ARROW_COUNTER_CLOCKWISE,
                false,
                true,
                "Против часовой стрелки",
                Some("Alt+колесо"),
            )
            .clicked()
            {
                self.turn_what_is_held(1, false);
            }
            if kit::icon_button(
                ui,
                icons::ARROW_CLOCKWISE,
                false,
                true,
                "По часовой стрелке",
                Some("Alt+колесо"),
            )
            .clicked()
            {
                self.turn_what_is_held(-1, false);
            }
            if one {
                let facing = first.facing.degrees();
                if let Some(new) = number_field(ui, "facing", facing, 0.0..=360.0, 1.0, "°") {
                    // a wall has only so many directions: the nearest of them
                    self.turn(Angle::of(new - facing));
                }
            }
        });
        if let [Thing {
            what: What::Hero(hero),
            ..
        }] = &things[..]
        {
            let level = f64::from(hero.level);
            line(ui, p, "Уровень", |ui| {
                if let Some(level) = number_field(ui, "level", level, 1.0..=30.0, 0.1, "") {
                    self.change("Уровень", |thing| {
                        if let What::Hero(hero) = &mut thing.what {
                            hero.level = level.round() as u8
                        }
                    });
                }
            });
        }
        if let What::Decor(decor) = &first.what {
            let library = self.browser.library.clone();
            if let Some(entry) = library
                .as_ref()
                .and_then(|library| library.entry(&decor.name))
            {
                if let Some(model) = entry.variants.iter().find(|m| m.number == decor.variation) {
                    if let Some(size) = model.size() {
                        let dims = size
                            .into_iter()
                            .zip(entry.scale)
                            .map(|(value, scale)| {
                                number(f64::from(value * scale) * decor.scale.real())
                            })
                            .collect::<Vec<_>>();
                        line(ui, p, "Размер", |ui| {
                            ui.label(dims.join(" × "))
                                .on_hover_text("Ширина, длина и высота в клетках");
                        });
                    }
                }
                if entry.variants.len() > 1 {
                    line(ui, p, "Вариант", |ui| {
                        let mut variation = decor.variation;
                        egui::ComboBox::from_id_salt("decor variation")
                            .width(64.0)
                            .selected_text(format!("{}", u32::from(variation) + 1))
                            .show_ui(ui, |ui| {
                                for model in &entry.variants {
                                    ui.selectable_value(
                                        &mut variation,
                                        model.number,
                                        format!("{}", u32::from(model.number) + 1),
                                    );
                                }
                            })
                            .response
                            .on_hover_text("Сменить модель украшения");
                        if variation != decor.variation {
                            self.change("Вариант", |thing| {
                                if let What::Decor(d) = &mut thing.what {
                                    if d.name == decor.name {
                                        d.variation = variation;
                                    }
                                }
                            });
                        }
                    });
                }
            }
            line(ui, p, "Масштаб", |ui| {
                if let Some(scale) =
                    number_field(ui, "decor scale", decor.scale.real(), 0.05..=10., 0.01, "×")
                {
                    self.change("Масштаб", |thing| {
                        if let What::Decor(d) = &mut thing.what {
                            d.scale = Fixed::of(scale);
                        }
                    });
                }
            });
            line(ui, p, "Высота", |ui| {
                let changed = number_field(ui, "decor height", decor.height.real(), -10.0..=30.0, 0.05, "");
                if let Some(height) = changed {
                    self.change("Высота", |thing| if let What::Decor(d) = &mut thing.what { d.height = Fixed::of(height) });
                }
            });
            if let Some(library) = &library {
                let mut solid = decor.solid.unwrap_or_else(|| super::solid::bars_the_way(library, decor));
                if kit::switch_row(ui, icons::WALL, "Сквозь него не пройти", &mut solid) {
                    self.change("Преграда", |thing| if let What::Decor(d) = &mut thing.what { d.solid = Some(solid) });
                }
            }
        }
        if let What::Camp(camp) = &first.what {
            self.camp_fields(ui, p, camp);
            if one {
                self.crew_fields(ui, p, camp);
            }
        }
        if let Some(unit) = units.first() {
            let life = unit.life.map_or(100.0, |share| share.real() * 100.0);
            line(ui, p, "Здоровье", |ui| {
                if let Some(life) = number_field(ui, "life", life, 1.0..=100.0, 1.0, " %") {
                    self.change("Здоровье", |thing| {
                        if thing.is_unit() {
                            thing.life = (life < 100.0).then(|| Fixed::of(life / 100.0));
                        }
                    });
                }
            });
        }
        if let Some(role) = &first.role {
            self.role_fields(ui, p, role);
        }
        if first.is_unit() && !self.is_unseen(first.what.name()) {
            self.duty_fields(ui, p, first, one);
        }
        let paired = things.iter().filter(|thing| thing.pair.is_some()).count();
        line(ui, p, "Пара", |ui| {
            if paired > 0 {
                if kit::button(ui, Some(icons::LINK_BREAK), "Разорвать", false)
                    .on_hover_text("Дальше каждый предмет сам по себе")
                    .clicked()
                {
                    self.pairs(false);
                }
            } else if self.project.symmetry == Symmetry::None {
                ui.label(
                    RichText::new("нет: симметрия выключена")
                        .size(12.5)
                        .color(p.text_tertiary),
                );
            } else if kit::button(ui, Some(icons::LINK), "Поставить", false)
                .on_hover_text("Такой же предмет на другой стороне, связанный с этим")
                .clicked()
            {
                let added = things
                    .iter()
                    .filter(|thing| {
                        thing.is_camp() && self.project.other(&book.kinds, thing).is_some()
                    })
                    .count();
                if added > 0 && self.camp_count() + added > MOST_CAMPS {
                    self.say(format!(
                        "На карте может быть не больше {MOST_CAMPS} лагерей"
                    ));
                } else {
                    self.pairs(true);
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            if kit::button(ui, Some(icons::COPY), "Копия", false)
                .on_hover_text("Рядом (Ctrl+D)")
                .clicked()
            {
                self.again_beside();
            }
            if kit::button(ui, Some(icons::TRASH), "Убрать", false)
                .on_hover_text("Del")
                .clicked()
            {
                self.remove();
            }
        });
    }
    fn camp_fields(&mut self, ui: &mut egui::Ui, p: &Palette, camp: &Camp) {
        // Keep the full label visible even in the narrow properties panel.
        type Field = fn(&mut Camp) -> &mut Fixed;
        let fields: [(&str, Fixed, Field); 5] = [
            ("Первый раз через, с", camp.first, |c| {
                &mut c.first
            }),
            ("Снова через, с", camp.again, |c| &mut c.again),
            ("Захват, с", camp.capture, |c| &mut c.capture),
            ("Круг, кл", camp.radius, |c| &mut c.radius),
            ("Привязь, кл", camp.leash, |c| &mut c.leash),
        ];
        for (label, value, field) in fields {
            ui.horizontal(|ui| {
                ui.set_min_height(26.);
                ui.add_sized(
                    [146., 20.],
                    egui::Label::new(RichText::new(label).size(13.).color(p.text_secondary)),
                );
                let range = 0.0..=Fixed(i32::MAX).real();
                if let Some(new) = number_field(ui, label, value.real(), range, 0.1, "") {
                    let name = format!("{} · {}", camp.kind.label(), label);
                    self.change(&name, |thing| {
                        if let What::Camp(camp) = &mut thing.what {
                            *field(camp) = Fixed::of(new);
                        }
                    });
                }
            });
        }
    }

    fn history(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (steps, done) = (
            self.project.history().steps(),
            self.project.history().done(),
        );
        // a step names a thing as the data does
        let words = |name: &str| match name.split_once(": ") {
            Some((what, kind)) => format!(
                "{what}: {}",
                self.book.as_ref().map_or(kind, |book| book.label(kind))
            ),
            None => name.to_owned(),
        };
        let names: Vec<String> = std::iter::once("Начало".to_owned())
            .chain(steps.iter().map(|step| words(&step.name)))
            .collect();
        let mut to = None;
        egui::ScrollArea::vertical()
            .id_salt("map editor history")
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, name) in names.iter().enumerate() {
                    if row(
                        ui,
                        p,
                        name,
                        "",
                        k == done,
                        if k <= done { p.text } else { p.text_tertiary },
                    )
                    .clicked()
                        && k != done
                    {
                        to = Some(k);
                    }
                }
            });
        if let Some(done) = to {
            self.go_to(done);
        }
    }

    pub(super) fn maps_window(&mut self, context: &egui::Context, engine: &mut Engine) {
        let Some(shelf) = &mut self.maps else { return };
        shelf.update(context);
        let mut is_open = true;
        let mut action = None;
        let viewport = context.content_rect().size();
        let width = (viewport.x - 56.0).min(860.0);
        let search_id = egui::Id::new("map shelf search");
        let removed_id = egui::Id::new("map shelf removed name");
        let mut search = context
            .data(|data| data.get_temp::<String>(search_id))
            .unwrap_or_default();
        let p = crate::theme::current(context);
        let asked_away = egui::Modal::new(egui::Id::new("map editor maps"))
            .frame(kit::layer_frame(&p).inner_margin(egui::Margin::same(14)))
            .show(context, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::splat(10.0);
                ui.horizontal(|ui| {
                    ui.label(kit::semibold("Мои карты", 18.0).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_button(ui, icons::X, false, true, "Закрыть", Some("Esc"))
                            .clicked()
                        {
                            is_open = false;
                        }
                    });
                });
                if shelf.cards.len() > 8 || !search.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut search)
                                .hint_text("Поиск по названию")
                                .desired_width(width - 48.0),
                        );
                        if kit::icon_button(
                            ui,
                            icons::X,
                            false,
                            !search.is_empty(),
                            "Очистить поиск",
                            None,
                        )
                        .clicked()
                        {
                            search.clear();
                        }
                    });
                }
                let needle = search.trim().to_lowercase();
                let cards: Vec<_> = shelf
                    .cards
                    .iter()
                    .filter(|card| {
                        needle.is_empty() || map_name(card).to_lowercase().contains(&needle)
                    })
                    .collect();
                let cols = if width >= 820.0 && viewport.y >= 740.0 {
                    4
                } else {
                    3
                };
                let card_width = ((width - 12.0 - 10.0 * (cols - 1) as f32) / cols as f32).floor();
                let card_height = card_width * 0.62 + 104.0;
                let rows = (cards.len() + 1).div_ceil(cols);
                let height = (viewport.y - 200.0).min(640.0);
                egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show_rows(
                    ui,
                    card_height,
                    rows,
                    |ui, range| {
                        for row in range {
                            ui.horizontal_top(|ui| {
                                for index in row * cols..((row + 1) * cols).min(cards.len() + 1) {
                                    if index == 0 {
                                        let (rect, response) = super::fresh_panel::tile(
                                            ui,
                                            &p,
                                            card_width,
                                            card_height,
                                            false,
                                        );
                                        let painter = ui.painter();
                                        let center = rect.center() - Vec2::new(0.0, 18.0);
                                        painter.circle_filled(center, 24.0, p.accent_soft);
                                        painter.text(
                                            center,
                                            egui::Align2::CENTER_CENTER,
                                            icons::PLUS,
                                            egui::FontId::proportional(26.0),
                                            p.accent,
                                        );
                                        painter.text(
                                            center + Vec2::new(0.0, 42.0),
                                            egui::Align2::CENTER_CENTER,
                                            "Новая карта…",
                                            egui::FontId::new(15.0, crate::theme::semibold()),
                                            p.text,
                                        );
                                        if response
                                            .on_hover_text(
                                                "Выбрать местность, размер и расстановку",
                                            )
                                            .clicked()
                                        {
                                            action = Some(MapAction::New);
                                        }
                                    } else {
                                        let card = cards[index - 1];
                                        let current = self.folder.as_ref() == Some(&card.folder);
                                        if let Some(next) =
                                            map_tile(ui, &p, card, current, card_width, card_height)
                                        {
                                            action = Some(next);
                                        }
                                    }
                                }
                            });
                        }
                    },
                );
                if cards.is_empty() && !needle.is_empty() {
                    ui.label(RichText::new("По этому названию карт нет").color(p.text_secondary));
                }
                if let Some((_, folder)) = &self.gone {
                    let name = ui
                        .data(|data| data.get_temp::<String>(removed_id))
                        .unwrap_or_else(|| {
                            folder
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        });
                    ui.horizontal(|ui| {
                        let text = format!("Карта „{name}“ убрана");
                        ui.add_sized(
                            [width - 120.0, 32.0],
                            egui::Label::new(RichText::new(&text).color(p.text)).truncate(),
                        )
                        .on_hover_text(text);
                        if kit::button(ui, Some(icons::ARROW_U_UP_LEFT), "Вернуть", false)
                            .on_hover_text("Вернуть карту в список")
                            .clicked()
                        {
                            action = Some(MapAction::Restore);
                        }
                    });
                }
            })
            .should_close();
        is_open &= !asked_away;
        context.data_mut(|data| data.insert_temp(search_id, search));
        match action {
            Some(MapAction::New) => {
                self.fresh.open();
                is_open = false;
            }
            Some(MapAction::Open(folder)) => {
                if self.folder.as_ref() != Some(&folder) {
                    self.open(engine, folder);
                }
                is_open = false;
            }
            Some(MapAction::Copy(folder)) => self.copy_map(context, &folder),
            Some(MapAction::Remove(folder, name)) => {
                self.put_away(context, &folder);
                if self
                    .gone
                    .as_ref()
                    .is_some_and(|(_, original)| original == &folder)
                {
                    context.data_mut(|data| data.insert_temp(removed_id, name));
                }
            }
            Some(MapAction::Restore) => self.bring_back(context),
            None => {}
        }
        if !is_open {
            self.maps = None;
            context.data_mut(|data| data.remove::<String>(search_id));
        }
    }
}

enum MapAction {
    New,
    Open(std::path::PathBuf),
    Copy(std::path::PathBuf),
    Remove(std::path::PathBuf, String),
    Restore,
}

fn map_name(card: &super::shelf::Card) -> String {
    if card.name == super::NEW {
        if let Some(name) = card.folder.file_name() {
            return name.to_string_lossy().into_owned();
        }
    }
    card.name.clone()
}

fn ground_label(ground: &str, own: Option<&hots_map_project::Own>) -> String {
    if let Some(family) =
        own.and_then(|own| hots_map_project::FAMILIES.iter().find(|f| f.set == own.set))
    {
        return family.label.to_owned();
    }
    crate::engine_training::field(ground).map_or_else(|| ground.to_owned(), |field| field.name)
}

fn map_tile(
    ui: &mut egui::Ui,
    p: &Palette,
    card: &super::shelf::Card,
    current: bool,
    width: f32,
    height: f32,
) -> Option<MapAction> {
    use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind};
    let (rect, response) = super::fresh_panel::tile(ui, p, width, height, current);
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let name = map_name(card);
    let own = hots_map_project::Own::of_slug(&card.ground);
    let ground = ground_label(&card.ground, own.as_ref());
    let painter = ui.painter();
    let preview = Rect::from_min_size(
        rect.min + Vec2::splat(6.0),
        Vec2::new(width - 12.0, height - 110.0),
    );
    painter.rect_filled(preview, 5.0, p.layer_raised);
    if let Some(image) = &card.picture {
        let pixels = image.size_vec2();
        let scale = (preview.width() / pixels.x).min(preview.height() / pixels.y);
        painter.image(
            image.id(),
            Rect::from_center_size(preview.center(), pixels * scale),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let text = painter.layout(
            ground.clone(),
            FontId::proportional(13.0),
            p.text_secondary,
            preview.width() - 20.0,
        );
        painter.text(
            preview.center() - Vec2::new(0.0, 16.0),
            Align2::CENTER_CENTER,
            icons::MAP_TRIFOLD,
            FontId::proportional(24.0),
            p.text_tertiary,
        );
        painter.galley(
            preview.center() + Vec2::new(-text.size().x / 2.0, 5.0),
            text,
            p.text_secondary,
        );
    }
    let left = rect.left() + 10.0;
    let mut job = egui::text::LayoutJob::simple(
        name.clone(),
        FontId::new(14.0, crate::theme::semibold()),
        p.text,
        width - 20.0,
    );
    job.wrap.max_rows = 1;
    let title = ui.fonts_mut(|fonts| fonts.layout_job(job));
    painter.galley(egui::pos2(left, preview.bottom() + 7.0), title, p.text);
    let mut info = String::new();
    if let Some([w, h]) = card.size.or_else(|| own.map(|own| own.size)) {
        info = format!("{w}×{h}");
    }
    if let Some(count) = card.things {
        if !info.is_empty() {
            info.push_str(" · ");
        }
        info.push_str(&format!("{count} предм."));
    }
    let ground_label =
        painter.layout_no_wrap(ground.clone(), FontId::proportional(12.0), p.text_secondary);
    painter.with_clip_rect(rect.shrink(8.0)).galley(
        egui::pos2(left, preview.bottom() + 28.0),
        ground_label,
        p.text_secondary,
    );
    painter.text(
        egui::pos2(left, preview.bottom() + 47.0),
        Align2::LEFT_TOP,
        info,
        FontId::proportional(12.5),
        p.text_secondary,
    );
    painter.text(
        egui::pos2(left, preview.bottom() + 68.0),
        Align2::LEFT_TOP,
        super::shelf::ago(card.changed),
        FontId::proportional(12.0),
        p.text_tertiary,
    );
    if current {
        painter.text(
            rect.right_bottom() - Vec2::new(10.0, 10.0),
            Align2::RIGHT_BOTTOM,
            "Открыта",
            FontId::new(12.0, crate::theme::semibold()),
            p.accent,
        );
        painter.rect_stroke(
            rect,
            6.0,
            Stroke::new(2.0_f32, p.accent),
            StrokeKind::Inside,
        );
    }
    let mut action = None;
    let hovered = ui.rect_contains_pointer(rect);
    if hovered {
        for (i, glyph, hint) in [
            (0, icons::TRASH, "Убрать"),
            (1, icons::COPY, "Сделать копию"),
        ] {
            let at = rect.right_top() + Vec2::new(-22.0 - 34.0 * i as f32, 22.0);
            let area = Rect::from_center_size(at, Vec2::splat(30.0));
            let button = ui.interact(area, response.id.with(i), egui::Sense::click());
            let disabled = current && i == 0;
            let fill = if button.hovered() && !disabled {
                p.control_hover
            } else {
                p.layer
            };
            painter.rect_filled(area, 6.0, fill);
            painter.text(
                at,
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(17.0),
                if disabled { p.text_tertiary } else { p.text },
            );
            let button = button.on_hover_text(if disabled {
                "Сначала откройте другую карту"
            } else {
                hint
            });
            if button.clicked() && !disabled {
                action = Some(if i == 0 {
                    MapAction::Remove(card.folder.clone(), name.clone())
                } else {
                    MapAction::Copy(card.folder.clone())
                });
            }
        }
    }
    if response
        .on_hover_text(format!("{name}\n{ground}"))
        .clicked()
        && action.is_none()
    {
        action = Some(MapAction::Open(card.folder.clone()));
    }
    action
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
