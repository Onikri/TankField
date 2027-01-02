//! The rows around the picture: the tools and the map's own buttons above it, the line with the pointer's place and what can be pressed below it.
use super::overlay::{number, SYMMETRIES};
use super::tools::Tool;
use super::{Editor, Going};
use crate::egui::{self, Align2, Rect, Vec2};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{Fixed, Grid, Symmetry};

impl Editor {
    /// The row of tools at the top of the picture.
    pub(super) fn tools(&mut self, ui: &egui::Ui, place: Rect) {
        let p = kit::pal(ui);
        let width = (place.width() - 76.0).clamp(240.0, 1170.0);
        let origin = place.center_top() + Vec2::new(-30.0, 8.0);
        egui::Area::new(egui::Id::new("map editor tools"))
            .order(egui::Order::Middle)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(origin)
            .show(ui.ctx(), |ui| {
                kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                    let inside = width - 18.0;
                    ui.set_width(inside);
                    ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                    let compact = inside < 940.0;
                    let tiny = inside < 560.0;
                    ui.horizontal(|ui| {
                        let modes = [
                            (Tool::Choose, icons::CURSOR, "Выбор", "Q"),
                            (Tool::Land, icons::MOUNTAINS, "Земля", "R"),
                            (Tool::Paint, icons::PAINT_BRUSH, "Краска", "T"),
                            (Tool::Line, icons::PATH, "Дороги и реки", "F"),
                            (Tool::Area, icons::TREE_EVERGREEN, "Области", "C"),
                            (Tool::Strew, icons::SPARKLE, "Россыпь", "V"),
                            (Tool::Mark, icons::FLAG_PENNANT, "Разметка", "M"),
                        ];
                        let w = (inside - 24.0) / 7.0;
                        for (tool, icon, name, key) in modes {
                            let selection = tool == Tool::Choose && matches!(self.tool, Tool::Choose | Tool::Move | Tool::Turn | Tool::Put);
                            let active = selection || tool == self.tool;
                            let label = if selection && self.tool == Tool::Put { "Предметы" } else if tiny && tool == Tool::Line { "Дороги" } else { name };
                            let (rect, response) = ui.allocate_exact_size(Vec2::new(if tiny { if active { 84.0 } else { (inside - 108.0) / 6.0 } } else { w }, if compact { 43.0 } else { 35.0 }), egui::Sense::click());
                            let painter = ui.painter();
                            let fill = if active { p.accent_fill } else if response.hovered() { p.control_hover } else { p.control };
                            let color = if active { p.on_accent } else { p.text };
                            painter.rect_filled(rect, 6.0, fill);
                            let icon_font = egui::FontId::proportional(17.0);
                            let label_font = egui::FontId::new(if compact { 11.5 } else { 13.0 }, crate::theme::semibold());
                            if tiny && !active {
                                painter.text(rect.center(), Align2::CENTER_CENTER, icon, icon_font, color);
                            } else if compact {
                                painter.text(rect.center_top() + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, icon, icon_font, color);
                                painter.text(rect.center_bottom() - Vec2::new(0.0, 11.0), Align2::CENTER_CENTER, label, label_font, color);
                            } else {
                                let text = painter.layout_no_wrap(label.to_owned(), label_font, color);
                                let at = rect.center() - Vec2::new((text.size().x + 23.0) / 2.0, 0.0);
                                painter.text(at, Align2::LEFT_CENTER, icon, icon_font, color);
                                painter.galley(at + Vec2::new(23.0, -text.size().y / 2.0), text, color);
                            }
                            if kit::tip(response, name, Some(key), None).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                self.let_go();
                                self.tool = tool;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        self.map_menu(ui, &p);
                        let history = self.project.history();
                        let (back, on) = (history.done() > 0, history.done() < history.steps().len());
                        if kit::icon_button(ui, icons::ARROW_U_UP_LEFT, false, back, "Отменить", Some("Ctrl+Z")).clicked() && back {
                            self.undo();
                        }
                        if kit::icon_button(ui, icons::ARROW_U_UP_RIGHT, false, on, "Повторить", Some("Ctrl+Y")).clicked() && on {
                            self.redo();
                        }
                        ui.separator();
                        for (tool, icon, name, key) in [(Tool::Move, icons::ARROWS_OUT_CARDINAL, "Передвинуть", "W"), (Tool::Turn, icons::ARROWS_CLOCKWISE, "Повернуть", "E")] {
                            let response = if compact {
                                kit::icon_button(ui, icon, self.tool == tool, true, name, Some(key))
                            } else {
                                kit::tip(kit::button(ui, Some(icon), name, self.tool == tool), name, Some(key), None)
                            };
                            if response.clicked() {
                                self.let_go();
                                self.tool = tool;
                            }
                        }
                        if kit::icon_button(ui, icons::RULER, self.tool == Tool::Measure, true, "Линейка: длина и время пути", Some("L")).clicked() {
                            let on = self.tool != Tool::Measure;
                            self.let_go();
                            if on { self.tool = Tool::Measure }
                        }
                        if kit::icon_button(ui, icons::SELECTION_PLUS, self.tool == Tool::Piece, true, "Кусок карты: взять землю с предметами и поставить в другом месте", Some("K")).clicked() {
                            let on = self.tool != Tool::Piece;
                            self.let_go();
                            if on { self.tool = Tool::Piece }
                        }
                        if kit::icon_button(ui, icons::LIST_CHECKS, self.survey.is_open, true, "Проверка карты: ошибки, проход, обзор", Some("H")).clicked() {
                            self.survey.is_open ^= true;
                        }
                        if tiny { return; }
                        self.layers_menu(ui);
                        self.grid_menu(ui, &p);
                        self.symmetry_menu(ui, compact);
                        let ready = self.going == Going::Edited;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kit::button(ui, Some(icons::PLAY), "Играть", true).on_hover_text("Проба карты (F5). Esc вернёт к правке").clicked() && ready {
                                self.trial_wanted = Some(true);
                            }
                            if self.is_off && kit::button(ui, Some(icons::HAMMER), "Собрать", false)
                                .on_hover_text("Открыть карту заново с новой землёй, около четверти минуты (Ctrl+B)").clicked() && ready {
                                self.build_wanted = true;
                            }
                        });
                    });
                    if tiny {
                        ui.horizontal(|ui| {
                            self.layers_menu(ui);
                            self.grid_menu(ui, &p);
                            self.symmetry_menu(ui, true);
                            if self.is_off && kit::icon_button(ui, icons::HAMMER, false, true, "Собрать", Some("Ctrl+B")).clicked() { self.build_wanted = true; }
                            if kit::button(ui, Some(icons::PLAY), "Играть", true).on_hover_text("Проба карты (F5)").clicked() && self.going == Going::Edited { self.trial_wanted = Some(true); }
                        });
                    }
                });
            });
    }

    fn saved_text(&self) -> &'static str {
        if self.saving.is_some() || self.unsaved {
            "Сохраняю…"
        } else if self.folder.is_some() {
            "Сохранено"
        } else {
            "Новая карта"
        }
    }

    fn map_menu(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.menu_button(
            kit::semibold(format!("Карта  {}", icons::CARET_DOWN), 14.0),
            |ui| {
                ui.set_width(264.0);
                if kit::menu_item(ui, icons::PLUS, "Новая карта…", None, true).clicked()
                {
                    self.fresh.open();
                    ui.close();
                }
                if kit::menu_item(ui, icons::FOLDER_OPEN, "Мои карты…", None, true).clicked()
                {
                    self.look_for_maps(ui.ctx());
                    ui.close();
                }
                if kit::menu_item(ui, icons::ERASER, "Пустая карта на этой земле", None, true)
                    .clicked()
                {
                    self.begin_a_new_one();
                    ui.close();
                }
                ui.separator();
                if kit::menu_item(ui, icons::IMAGE, "Картинка-подложка…", None, true).clicked() {
                    self.backdrop.is_open = true;
                    ui.close();
                }
                if kit::menu_item(ui, icons::EXPORT, "Сохранить файлом для друга…", None, true).clicked() {
                    self.ask_where_to_pass();
                    ui.close();
                }
                if kit::menu_item(ui, icons::DOWNLOAD_SIMPLE, "Открыть файл карты…", None, true).clicked() {
                    self.ask_what_to_take();
                    ui.close();
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(self.saved_text())
                        .size(12.5)
                        .color(p.text_secondary),
                );
                if kit::menu_item(ui, icons::X, "Выйти из редактора", None, true).clicked()
                {
                    self.wanted = Some(false);
                    ui.close();
                }
            },
        )
        .response
        .on_hover_text("Создать карту, открыть сохранённую или выйти");
    }

    fn grid_menu(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let grid = self.project.grid;
        let mut new = grid;
        let title = if grid.on {
            format!("{}  {}", icons::GRID_FOUR, number(grid.step.real()))
        } else {
            format!("{}  нет", icons::GRID_FOUR)
        };
        ui.menu_button(
            egui::RichText::new(title).size(14.0).color(if grid.on {
                p.text
            } else {
                p.text_tertiary
            }),
            |ui| {
                ui.set_width(230.0);
                kit::switch_row(ui, icons::GRID_FOUR, "Сетка и привязка (G)", &mut new.on);
                kit::switch_row(ui, icons::STACK, "Ставить предмет на предмет", &mut new.stacks);
                kit::menu_heading(ui, "Шаг, клеток");
                let mut step = grid.step.real();
                if kit::segmented(
                    ui,
                    "editor-step",
                    &mut step,
                    &Grid::STEPS.map(|step| {
                        (
                            step,
                            if step == 0.5 {
                                "½"
                            } else {
                                ["1", "2", "5", "10"][Grid::STEPS
                                    .iter()
                                    .position(|one| *one == step)
                                    .unwrap_or(1)
                                    - 1]
                            },
                            None,
                        )
                    }),
                ) {
                    new.step = Fixed::of(step);
                }
                kit::menu_heading(ui, "Поворот, градусов");
                let mut turn = grid.turn.real();
                if kit::segmented(
                    ui,
                    "editor-turn",
                    &mut turn,
                    &[(15.0, "15", None), (45.0, "45", None), (90.0, "90", None)],
                ) {
                    new.turn = Fixed::of(turn);
                }
                kit::switch_row(
                    ui,
                    icons::CROSSHAIR_SIMPLE,
                    "По серединам клеток",
                    &mut new.middles,
                );
                ui.label(
                    egui::RichText::new("С клавишей Alt привязки нет")
                        .size(12.0)
                        .color(p.text_secondary),
                );
            },
        )
        .response
        .on_hover_text("Сетка, шаг и угол поворота (G)");
        if new != grid {
            self.project.grid = new;
            self.touched();
        }
    }
    fn symmetry_menu(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let now = self.project.symmetry;
        let name = SYMMETRIES
            .iter()
            .find(|one| one.0 == now)
            .map_or("", |one| one.1);
        let title = if narrow {
            icons::FLIP_HORIZONTAL.to_owned()
        } else {
            format!("{}  {name}", icons::FLIP_HORIZONTAL)
        };
        ui.menu_button(egui::RichText::new(title).size(14.0), |ui| {
            let p = kit::pal(ui);
            ui.set_width(228.0);
            for (symmetry, name) in SYMMETRIES {
                let (rect, response) =
                    super::fresh_panel::tile(ui, &p, 228.0, 38.0, symmetry == now);
                let center = rect.left_center() + Vec2::new(22.0, 0.0);
                let painter = ui.painter();
                let a = Vec2::new(-8.0, -5.0);
                let (axis, b) = match symmetry {
                    Symmetry::None => (None, None),
                    Symmetry::Turn => (None, Some(-a)),
                    Symmetry::LeftRight => (Some(Vec2::new(0., 13.)), Some(Vec2::new(8., -5.))),
                    Symmetry::UpDown => (Some(Vec2::new(13., 0.)), Some(Vec2::new(-8., 5.))),
                    Symmetry::Rising => (Some(Vec2::new(10., -10.)), Some(Vec2::new(5., 8.))),
                    Symmetry::Falling => (Some(Vec2::new(10., 10.)), Some(Vec2::new(-5., -8.))),
                };
                if let Some(axis) = axis {
                    painter.line_segment(
                        [center - axis, center + axis],
                        egui::Stroke::new(1.0_f32, p.text_tertiary),
                    );
                } else if symmetry == Symmetry::Turn {
                    painter.circle_stroke(
                        center,
                        12.0,
                        egui::Stroke::new(1.0_f32, p.text_tertiary),
                    );
                }
                painter.circle_filled(center + a, 3.5, p.team_blue);
                if let Some(b) = b {
                    painter.circle_filled(center + b, 3.5, p.team_red);
                }
                painter.text(
                    rect.left_center() + Vec2::new(44.0, 0.0),
                    Align2::LEFT_CENTER,
                    name,
                    egui::FontId::proportional(13.0),
                    p.text,
                );
                if response.on_hover_text(name).clicked() {
                    self.project.symmetry = symmetry;
                    self.touched();
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Что ставится на одной стороне, само встаёт и на другой, у другой команды");
    }

    /// While the map is tried: what it is, and the way back.
    pub(super) fn trial(&mut self, ui: &egui::Ui, place: Rect, in_a_room: bool) {
        let p = kit::pal(ui);
        egui::Area::new(egui::Id::new("map editor trial"))
            .order(egui::Order::Middle)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(place.left_top() + Vec2::splat(10.0))
            .show(ui.ctx(), |ui| {
                kit::acrylic_frame(&p)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(if in_a_room { "Своя карта в комнате" } else { "Проба карты" })
                                    .size(13.0)
                                    .color(p.text_secondary),
                            );
                            if kit::button(ui, Some(icons::PENCIL_RULER), if in_a_room { "Закрыть и править" } else { "К правке  Esc" }, !in_a_room)
                                .on_hover_text(if in_a_room { "Комната закроется для всех, карта станет такой, какой была" } else { "Карта станет такой, какой была до пробы" })
                                .clicked()
                            {
                                self.trial_wanted = Some(false);
                            }
                        });
                    });
            });
    }
    /// Under the picture, in the place of the match's run.
    pub(super) fn status_line(&mut self, ui: &mut egui::Ui, engine: &Engine) {
        let p = kit::pal(ui);
        kit::layer_frame(&p)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let narrow = ui.available_width() < 650.0;
                    let place = self.under.ground.map_or_else(
                        || "—".to_owned(),
                        |[x, y, z]| {
                            let sep = if narrow { "\n" } else { "   " };
                            format!(
                                "{} · {}{sep}↑ {}",
                                number(f64::from(x)),
                                number(f64::from(y)),
                                number(f64::from(z))
                            )
                        },
                    );
                    let place = ui.painter().layout_no_wrap(
                        place,
                        egui::FontId::new(12.0, crate::theme::semibold()),
                        p.text,
                    );
                    let place_width = if narrow { place.size().x } else { 142.0 };
                    let (where_at, _) =
                        ui.allocate_exact_size(Vec2::new(place_width, 34.0), egui::Sense::hover());
                    ui.painter().galley(
                        where_at.left_center() - Vec2::new(0.0, place.size().y / 2.0),
                        place,
                        p.text,
                    );
                    let hint = match (self.tool, self.going) {
                        _ if self.book.is_none() => "Читаю названия из данных игры…".to_owned(),
                        (_, Going::Opens) => "Открываю карту…".to_owned(),
                        (_, Going::Back(_)) => "Возвращаю карту…".to_owned(),
                        _ if !self.failed.is_empty() => {
                            format!("Движок не поставил: {}", self.failed.len())
                        }
                        (Tool::Land, _) if self.whole.is_open => "Меняйте числа слева: черновик следует за ними".to_owned(),
                        (Tool::Land, _) => self.brush_hint(),
                        (Tool::Paint, _) => self.pencil_hint(),
                        (Tool::Line, _) => self.line_hint(),
                        (Tool::Area, _) => self.area_hint(),
                        (Tool::Measure, _) => self.ruler_hint(),
                        (Tool::Piece, _) => self.piece_hint(),
                        (Tool::Mark, _) => "Перетащите отметку".to_owned(),
                        (Tool::Strew, _) => {
                            "Ведите кисть   Shift — стереть   [ ] — размер".to_owned()
                        }
                        (Tool::Put, _) => {
                            "Shift — ещё   Alt+колесо — поворот   X — отразить".to_owned()
                        }
                        (Tool::Turn, _) => "Тяните по кругу".to_owned(),
                        _ if self.chosen.is_empty() => "Щёлкните или обведите".to_owned(),
                        _ => "Перетащите   Ctrl+D — копия   Del — убрать".to_owned(),
                    };
                    let said = self
                        .said
                        .as_ref()
                        .filter(|(_, since)| since.elapsed().as_secs() < 5)
                        .map(|(text, _)| text.clone());
                    let count = self.project.all_things().count();
                    let right = if narrow {
                        format!(
                            "{count} · {:.0} к/с\n{}",
                            engine.rate().0,
                            self.saved_text()
                        )
                    } else {
                        format!(
                            "Предметов {count}   {}   {:.0} к/с",
                            self.saved_text(),
                            engine.rate().0
                        )
                    };
                    let right = ui.painter().layout_no_wrap(
                        right,
                        egui::FontId::proportional(12.5),
                        p.text_secondary,
                    );
                    let width = (ui.available_width() - right.size().x - 10.0).max(0.0);
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::hover());
                    let painter = ui.painter().with_clip_rect(rect);
                    let text = said.as_deref().unwrap_or(&hint);
                    let color = if said.is_some() {
                        p.accent
                    } else {
                        p.text_secondary
                    };
                    let short = if said.is_some()
                        || self.book.is_none()
                        || self.going != Going::Edited
                        || !self.failed.is_empty()
                    {
                        text
                    } else {
                        short_hint(self.tool, text)
                    };
                    let mut parts = Vec::new();
                    for part in short.split("   ") {
                        let (key, action) = part.split_once(" — ").unwrap_or(("", part));
                        let key = (!key.is_empty()).then(|| {
                            let font = egui::FontId::new(12.0, crate::theme::semibold());
                            painter.layout_no_wrap(key.to_owned(), font, p.text)
                        });
                        let action = painter.layout_no_wrap(
                            action.to_owned(),
                            egui::FontId::proportional(12.5),
                            color,
                        );
                        let size =
                            key.as_ref().map_or(0.0, |key| key.size().x + 15.0) + action.size().x;
                        parts.push((key, action, size));
                    }
                    let mut used = 0.0;
                    let mut visible = 0;
                    let mut rows = Vec::new();
                    for (_, _, size) in &parts {
                        let next = used + if visible == 0 { 0.0 } else { 10.0 } + size;
                        if next > width {
                            if visible == 0 || !rows.is_empty() || *size > width {
                                break;
                            }
                            rows.push((used, visible));
                            used = *size;
                            visible = 1;
                        } else {
                            used = next;
                            visible += 1;
                        }
                    }
                    if visible == 0 {
                        let text = painter.layout(
                            short.to_owned(),
                            egui::FontId::proportional(12.0),
                            color,
                            width,
                        );
                        painter.galley(rect.center() - text.size() / 2.0, text, color);
                    } else {
                        rows.push((used, visible));
                        let mut parts = parts.into_iter();
                        let two = rows.len() == 2;
                        for (i, (used, visible)) in rows.into_iter().enumerate() {
                            let y = if two {
                                rect.top() + 9.0 + 18.0 * i as f32
                            } else {
                                rect.center().y
                            };
                            let mut x = rect.center().x - used / 2.0;
                            for (key, action, _) in parts.by_ref().take(visible) {
                                if let Some(galley) = key {
                                    let button = Rect::from_center_size(
                                        egui::pos2(x + galley.size().x / 2.0 + 5.0, y),
                                        Vec2::new(
                                            galley.size().x + 10.0,
                                            if two { 17.0 } else { 20.0 },
                                        ),
                                    );
                                    painter.rect(
                                        button,
                                        4.0,
                                        p.control,
                                        egui::Stroke::new(1.0_f32, p.stroke_strong),
                                        egui::StrokeKind::Inside,
                                    );
                                    painter.galley(
                                        button.center() - galley.size() / 2.0,
                                        galley,
                                        p.text,
                                    );
                                    x = button.right() + 5.0;
                                }
                                let size = action.size();
                                painter.galley(egui::pos2(x, y - size.y / 2.0), action, color);
                                x += size.x + 10.0;
                            }
                        }
                    }
                    response.on_hover_text(text);
                    let pos = egui::pos2(
                        ui.max_rect().right() - right.size().x,
                        rect.center().y - right.size().y / 2.0,
                    );
                    ui.painter().galley(pos, right, p.text_secondary);
                });
            });
    }
}

fn short_hint(tool: Tool, hint: &str) -> &str {
    let first = hint.split("   ").next().unwrap_or_default();
    if first.starts_with("Точек:") {
        return "Enter — готово   Esc — бросить   Backspace — убрать точку";
    }
    match tool {
        Tool::Land if first.contains("край скалы") => "Щёлкните у края скалы   Shift — убрать   [ ] — ширина",
        Tool::Land if first.contains("Меняйте") => "Меняйте числа слева",
        Tool::Land if first.contains("ущелье") => "Протяните кистью   Shift — ущелье   [ ] — размер",
        Tool::Land if first.contains("Щёлкните: чаша") => "Щёлкните   Shift — курган   [ ] — размер",
        Tool::Land if first.contains("Shift") => "Ведите кисть   Shift — наоборот   [ ] — размер",
        Tool::Land if first.contains("Протяните") => "Тяните вверх по склону",
        Tool::Land => "Ведите кисть   [ ] — размер",
        Tool::Paint if first.contains("прямоугольник") => {
            "Обведите участок   1–8 — текстура"
        }
        Tool::Paint if first.contains("Протяните") => "Тяните полосу   [ ] — ширина",
        Tool::Paint if first.contains("Shift") => {
            "Красьте землю   Shift — стереть   1–8 — текстура"
        }
        Tool::Paint => "Ведите кисть   [ ] — размер",
        Tool::Line if first.contains("Тяните") => "Тяните линию или точку   Del — убрать",
        Tool::Line => "Ставьте точки   Enter — готово",
        Tool::Area if first.contains("голубую") => {
            "Тяните область   Пробел — другой вид   D — копия"
        }
        Tool::Area if first.contains("Нажмите") => "Тяните от центра",
        _ => hint,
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
