//! The compact palette and the larger catalog share the same selection.
use super::{
    book::Sort,
    library::{Effect, Library},
    Editor, Side,
};
use crate::egui::{self, Align2, Color32, FontId, Frame, Pos2, Rect, Sense, Vec2};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_catalog::Kind;
use hots_map_project::{Camp, CampKind, MOST_CAMPS};

const WIDTH: f32 = 284.0;
const ROW: f32 = 34.0;

pub(super) fn row(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    beside: &str,
    selected: bool,
    lit: Color32,
) -> egui::Response {
    let width = ui.available_width();
    let name = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(13.5),
        lit,
        width - 20.,
    );
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, (name.size().y + 14.).max(ROW)),
        Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected || response.hovered() {
            painter.rect_filled(
                rect,
                5.,
                if selected {
                    p.accent_soft
                } else {
                    p.control_hover
                },
            );
        }
        painter.galley(
            Pos2::new(rect.left() + 10., rect.center().y - name.size().y * 0.5),
            name.clone(),
            lit,
        );
        let detail = painter.layout_no_wrap(
            beside.to_owned(),
            FontId::proportional(11.),
            p.text_tertiary,
        );
        if name.size().x + detail.size().x + 32. < width {
            painter.galley(
                rect.right_center() - Vec2::new(detail.size().x + 10., detail.size().y * 0.5),
                detail,
                p.text_tertiary,
            );
        }
    }
    response.on_hover_text(format!("{label}\n{beside}"))
}

pub(super) fn caption(name: &str) -> String {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().chain(chars).collect()
}

fn category_title(sort: Sort) -> &'static str {
    Sort::ALL
        .iter()
        .find(|(key, _)| *key == sort)
        .map_or("", |&(_, title)| title)
}

/// The parts between "·" and "," both names begin with. A name is not cut inside such a part: "Башня крепости" stays what it is.
fn common_start(a: &str, b: &str) -> String {
    if a == b {
        return String::new();
    }
    let ends = |text: &str, at: usize| at == text.len() || text[at..].trim_start().starts_with(['·', ',']);
    let same = a.char_indices().zip(b.chars()).take_while(|((_, a), b)| a == b).map(|((at, a), _)| at + a.len_utf8());
    let prefix = same.filter(|&at| ends(a, at) && ends(b, at)).last().map_or("", |at| a[..at].trim_end_matches(['·', ',', ' ']));
    if prefix.chars().count() < 5 {
        String::new()
    } else {
        prefix.to_owned()
    }
}

/// What is left of a name after the words its whole group begins with; none: it does not begin with them as words.
fn after<'a>(label: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = label.strip_prefix(prefix)?;
    (!rest.starts_with(char::is_alphanumeric)).then(|| rest.trim_start_matches([' ', '·', ',']))
}

/// `number`: which of its group it is.
fn card_label(
    card: &super::library::Card,
    entry: Option<&hots_map_catalog::Entry>,
    prefix: &str,
    number: usize,
) -> String {
    let title = entry.map_or_else(|| caption(&card.label), |e| Effect::label(e, &card.label));
    if prefix.is_empty() {
        return title;
    }
    let rest = after(&card.label, prefix).unwrap_or(&card.label);
    if rest.is_empty() {
        "Основной".to_owned()
    } else if rest.is_ascii() && rest.contains(|c: char| c.is_ascii_alphabetic()) {
        // the game's own word for it says nothing here; it is in the hint
        format!("Вид {number}")
    } else {
        caption(rest)
    }
}

fn role(
    card: &super::library::Card,
    entry: Option<&hots_map_catalog::Entry>,
) -> (&'static str, &'static str, bool) {
    if card.camp.is_some() {
        return (icons::TENT, "Лагерь наёмников", false);
    }
    if card.group == Sort::Mechanics {
        let about = hots_map_project::role::MECHANICS.iter().find(|one| one.0 == card.id).map_or("Механика", |one| one.2);
        let icon = if card.id.starts_with("Conveyor") { icons::ARROW_FAT_LINES_RIGHT } else if card.id.contains("ehicle") { icons::STEERING_WHEEL } else if card.id == hots_map_project::role::DRAGON { icons::BIRD } else if card.id == hots_map_project::role::OFFERING { icons::GIFT } else if card.id == hots_map_project::role::ALTAR { icons::SNOWFLAKE } else { icons::FLAG_BANNER };
        return (icon, about, false);
    }
    let Some(entry) = entry else {
        return (icons::CUBE, "Предмет", false);
    };
    if entry.unseen {
        return (icons::PROHIBIT, "Преграда: не пройти", false);
    }
    if entry.section == hots_map_catalog::EFFECTS {
        return (icons::SPARKLE, "Эффект", false);
    }
    if card.group == Sort::Bushes {
        return (icons::EYE_SLASH, "Куст: кто стоит внутри, того снаружи не видно. Работает на своих картах", false);
    }
    if card.group == Sort::Critters {
        return (icons::RABBIT, "Живой: бродит", false);
    }
    match entry.kind {
        Kind::Decor => {
            let is_animal = entry
                .label
                .to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .any(|w| {
                    matches!(
                        w,
                        "ворон"
                            | "ворона"
                            | "птица"
                            | "птицы"
                            | "акула"
                            | "конь"
                            | "лошадь"
                            | "животное"
                            | "животные"
                    )
                });
            if is_animal {
                (
                    icons::PAW_PRINT,
                    "Украшение, не двигается. Живые звери в разделе „Зверушки“",
                    true,
                )
            } else {
                (icons::CUBE, "Украшение: стоит на месте", false)
            }
        }
        Kind::Building => (icons::CASTLE_TURRET, "Постройка", false),
        Kind::Hero | Kind::Troop | Kind::Creature => {
            (icons::SWORD, "Живой: ходит и дерётся", false)
        }
        Kind::Unit => (icons::CUBE, "Предмет", false),
    }
}

fn card_hint(
    card: &super::library::Card,
    preview: Option<(&hots_map_catalog::Entry, &hots_map_catalog::Variant)>,
) -> String {
    let mut text = caption(&card.label);
    let Some((entry, variant)) = preview else {
        return text;
    };
    let (_, about, _) = role(card, Some(entry));
    text.push_str(&format!("\n{about}"));
    if let Some(size) = variant.size() {
        let dims = size
            .into_iter()
            .zip(entry.scale)
            .map(|(a, b)| super::overlay::number(f64::from(a * b)))
            .collect::<Vec<_>>();
        text.push_str(&format!("\n{} кл.", dims.join(" × ")));
    } else if !entry.cells.is_empty() {
        text.push_str(&format!("\nЗанимает клеток · {}", entry.cells.len()));
    } else if let Some(radius) = entry.radius {
        text.push_str(&format!(
            "\nРадиус · {} кл.",
            super::overlay::number(f64::from(radius))
        ));
    }
    if !card.theme.is_empty() {
        text.push_str(&format!("\n{} · {}", card.theme, card.section));
    }
    text.push_str(&format!("\n{}", entry.name));
    text
}

pub(super) fn service_card(library: &Library, card: &super::library::Card) -> bool {
    card.group == Sort::Decor
        && !card.pieces.is_empty()
        && card.pieces.iter().all(|&(i, j)| {
            let path = &library.catalog.entries[i].variants[j].path;
            let mut dirs = path.split(['/', '\\']);
            let Some(root) = dirs.next() else {
                return false;
            };
            if !root.eq_ignore_ascii_case("Assets") {
                return false;
            }
            let group = dirs.next().unwrap_or_default();
            let folder = dirs.next().unwrap_or_default();
            if group.eq_ignore_ascii_case("UI")
                || group.eq_ignore_ascii_case("Units") && folder.eq_ignore_ascii_case("Test")
            {
                return true;
            }
            if !group.eq_ignore_ascii_case("Doodads") {
                return false;
            }
            let lower = folder.to_ascii_lowercase();
            [
                "shapes",
                "actorshape",
                "actorlight",
                "maptemplate",
                "storm_doodad_dummy",
            ]
            .iter()
            .any(|prefix| lower.starts_with(prefix))
        })
}

fn filter_combo(ui: &mut egui::Ui, id: &str, value: &mut String, empty: &str, options: &[String]) {
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width() - 8.0)
        .truncate()
        .selected_text(if value.is_empty() {
            empty
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(value, String::new(), empty);
            for option in options {
                ui.selectable_value(value, option.clone(), caption(option));
            }
        })
        .response
        .on_hover_text(empty);
}

/// All the sizes of a sign use the same coordinates, including the brush strip.
pub(super) fn effect(ui: &egui::Ui, p: &Palette, rect: Rect, sign: super::library::Effect) {
    use super::library::Effect;
    let painter = ui.painter().with_clip_rect(rect);
    let scale = rect.width().min(rect.height()) / 48.0;
    let point = |x: f32, y: f32| rect.center() + Vec2::new(x, y) * scale;
    let line = |points: &[(f32, f32)], color: Color32, width: f32| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| point(x, y)).collect(),
            egui::Stroke::new(width * scale, color),
        ));
    };
    let glow = |x: f32, y: f32, radius: f32, color: Color32| {
        for i in (1..=12).rev() {
            let t = i as f32 / 12.0;
            painter.circle_filled(
                point(x, y),
                radius * scale * t,
                kit::with_alpha(color, 0.02 + 0.14 * (1.0 - t)),
            );
        }
        painter.circle_filled(point(x, y), radius * scale * 0.16, color);
    };
    let mist = kit::mix(p.text_secondary, p.text, 0.55);
    let blue = kit::mix(p.team_blue, p.text, 0.3);
    match sign {
        Effect::Fog => {
            for (x, y, w) in [
                (-3., -9., 13.),
                (3., -3., 16.),
                (-2., 3., 17.),
                (4., 9., 11.),
            ] {
                line(&[(x - w, y), (x + w, y)], mist, 2.4);
            }
        }
        Effect::Smoke => {
            for x in [-5., 5.] {
                line(
                    &[
                        (x, 16.),
                        (x - 3., 10.),
                        (x + 2., 3.),
                        (x + 3., -3.),
                        (x - 3., -9.),
                        (x - 1., -16.),
                    ],
                    mist,
                    2.4,
                );
            }
        }
        Effect::Rain => {
            for (x, y) in [
                (-10., -14.),
                (1., -15.),
                (12., -12.),
                (-14., 2.),
                (-3., 1.),
                (8., 4.),
                (17., 1.),
            ] {
                line(&[(x, y), (x - 4., y + 10.)], blue, 2.4);
            }
        }
        Effect::Snow => {
            for i in 0..6 {
                let angle = i as f32 * std::f32::consts::TAU / 6.0;
                let arm = Vec2::angled(angle);
                let end = arm * 17.0;
                let joint = arm * 10.0;
                line(&[(0., 0.), (end.x, end.y)], blue, 2.0);
                for side in [-1., 1.] {
                    let tip = joint + arm * 4.0 + arm.rot90() * side * 4.0;
                    line(&[(joint.x, joint.y), (tip.x, tip.y)], blue, 1.8);
                }
            }
        }
        Effect::Sun => {
            glow(-8., -9., 12., p.gold);
            for (x, y) in [(-13., 16.), (-1., 17.), (9., 13.), (17., 3.), (17., -8.)] {
                line(&[(-5., -6.), (x, y)], p.gold, 2.2);
            }
        }
        Effect::Fireflies => {
            for (x, y, r) in [
                (-12., -4., 8.),
                (3., -11., 7.),
                (12., 3., 9.),
                (-5., 10., 7.),
            ] {
                glow(x, y, r, p.gold);
            }
        }
        Effect::Leaves => {
            let green = kit::mix(p.success, p.gold, 0.25);
            for (x, y, d) in [(-9., -8., 1.), (9., -3., -1.), (-2., 10., 1.)] {
                let leaf = [
                    (x - 6., y + 4. * d),
                    (x - 3., y - 3. * d),
                    (x + 6., y - 5. * d),
                    (x + 3., y + 2. * d),
                ];
                painter.add(egui::Shape::convex_polygon(
                    leaf.into_iter().map(|(x, y)| point(x, y)).collect(),
                    green,
                    egui::Stroke::NONE,
                ));
                line(&[(x - 7., y + 6. * d), (x + 3., y - 2. * d)], p.layer, 1.2);
            }
        }
        Effect::Dust => {
            for (i, (x, y)) in [
                (-14., -3.),
                (-9., 9.),
                (0., -12.),
                (8., -6.),
                (13., 6.),
                (2., 11.),
                (-2., 1.),
            ]
            .into_iter()
            .enumerate()
            {
                painter.circle_filled(
                    point(x, y),
                    (1.5 + (i % 3) as f32) * scale,
                    kit::mix(mist, p.gold, 0.35),
                );
            }
        }
        Effect::Storm => {
            let sand = kit::mix(p.gold, mist, 0.3);
            for (x, y) in [(-14., -9.), (-18., 0.), (-10., 9.)] {
                line(
                    &[
                        (x, y),
                        (x + 17., y),
                        (x + 22., y - 2.),
                        (x + 23., y - 6.),
                        (x + 20., y - 9.),
                        (x + 16., y - 8.),
                    ],
                    sand,
                    2.2,
                );
            }
        }
        Effect::Cloud => {
            for (x, y, r) in [(-10., 1., 7.), (0., -5., 10.), (10., 1., 7.)] {
                painter.circle_filled(point(x, y), r * scale, mist);
            }
            line(&[(-13., 10.), (13., 10.)], p.text_tertiary, 2.);
        }
        Effect::Rapid => {
            for y in [-9., 0., 9.] {
                line(
                    &[
                        (-17., y),
                        (-9., y - 4.),
                        (-1., y + 3.),
                        (7., y - 3.),
                        (16., y + 1.),
                    ],
                    blue,
                    2.4,
                );
            }
        }
        Effect::Light(color, large) => glow(0., 0., if large { 22. } else { 15. }, color),
        Effect::Sparks => {
            for (x, y, r) in [
                (-5., -4., 9.),
                (11., -10., 4.),
                (8., 10., 6.),
                (-13., 10., 3.),
            ] {
                line(&[(x - r, y), (x + r, y)], p.gold, 1.8);
                line(&[(x, y - r), (x, y + r)], p.gold, 1.8);
            }
        }
    }
}

pub(super) fn picture(ui: &egui::Ui, p: &Palette, rect: Rect, image: Option<egui::TextureId>) {
    if let Some(id) = image {
        ui.painter().image(
            id,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
    } else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icons::CUBE,
            FontId::proportional(rect.width().min(36.) * 0.72),
            p.text_tertiary,
        );
    }
}

/// An effect's picture fills its place to the edges; the sign stands there until it is drawn.
pub(super) fn effect_picture(
    ui: &egui::Ui,
    p: &Palette,
    rect: Rect,
    image: Option<egui::TextureId>,
    sign: super::library::Effect,
) {
    let Some(id) = image else {
        return effect(ui, p, rect, sign);
    };
    let part = rect.size() / rect.width().max(rect.height()) * 0.5;
    let middle = Pos2::new(0.5, 0.5);
    let round = (rect.height() * 0.09).clamp(3., 8.) as u8;
    ui.painter().add(
        egui::epaint::RectShape::filled(rect, round, Color32::WHITE)
            .with_texture(id, Rect::from_min_max(middle - part, middle + part)),
    );
}

impl Editor {
    pub(super) fn palette(&mut self, context: &egui::Context, p: &Palette, _engine: &mut Engine) {
        if let Some(book) = &self.book {
            self.browser.prepare(book, context);
        }
        if let Some(pictures) = &mut self.browser.pictures {
            pictures.update(context);
        }
        if let Some(library) = self.browser.library.clone() {
            self.remember_placements(context, &library);
        }
        egui::SidePanel::left("map editor palette")
            .exact_width(WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.base).inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 0,
                bottom: 6,
            }))
            .show(context, |ui| {
                kit::layer_frame(p)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.spacing_mut().item_spacing.y = 6.;
                        ui.horizontal(|ui| {
                            if kit::button(
                                ui,
                                Some(icons::SQUARES_FOUR),
                                "Каталог",
                                self.browser.open,
                            )
                            .on_hover_text(if self.browser.library.is_some() {
                                "Открыть каталог на всю карту"
                            } else {
                                "Каталог загружается"
                            })
                            .clicked()
                            {
                                self.browser.open =
                                    !self.browser.open && self.browser.library.is_some();
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| self.layouts(ui),
                            );
                        });
                        if self.tool == super::tools::Tool::Land && !self.browser.open {
                            egui::ScrollArea::vertical().show(ui, |ui| self.relief_panel(ui, p));
                            return;
                        }
                        if self.tool == super::tools::Tool::Paint && !self.browser.open {
                            egui::ScrollArea::vertical().show(ui, |ui| self.paint_panel(ui, p));
                            return;
                        }
                        if self.tool == super::tools::Tool::Line && !self.browser.open {
                            egui::ScrollArea::vertical().show(ui, |ui| self.line_panel(ui, p));
                            return;
                        }
                        if self.tool == super::tools::Tool::Strew && !self.browser.open {
                            self.strew_panel(ui, p);
                            if let Some(library) = self.browser.library.clone() {
                                self.sort = Sort::Decor;
                                self.filters(ui, &library, false);
                                self.cards(ui, p, &library, false);
                            }
                            return;
                        }
                        if self.tool == super::tools::Tool::Area && !self.browser.open {
                            egui::ScrollArea::vertical().show(ui, |ui| self.area_panel(ui, p));
                            return;
                        }
                        if self.tool == super::tools::Tool::Piece && !self.browser.open {
                            egui::ScrollArea::vertical().show(ui, |ui| self.piece_panel(ui, p));
                            return;
                        }
                        if self.tool == super::tools::Tool::Mark && !self.browser.open {
                            egui::ScrollArea::vertical().show(ui, |ui| self.mark_panel(ui, p));
                            return;
                        }
                        if !self.browser.open {
                            let id = ui.make_persistent_id("prefab tab");
                            let mut prefabs =
                                ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
                            if kit::segmented(
                                ui,
                                "object tabs",
                                &mut prefabs,
                                &[(false, "Предметы", None), (true, "Заготовки", None)],
                            ) {
                                ui.data_mut(|data| data.insert_temp(id, prefabs));
                            }
                            if prefabs {
                                egui::ScrollArea::vertical()
                                    .show(ui, |ui| self.prefab_panel(ui, p));
                                return;
                            }
                        }
                        let neutral = self.picked.as_deref().is_some_and(|name| {
                            self.is_unseen(name)
                                || self
                                    .browser
                                    .library
                                    .as_ref()
                                    .and_then(|library| library.entry(name))
                                    .is_some_and(|entry| entry.kind == Kind::Decor)
                        }) || self.browser.tab == 0
                            && self.search.is_empty()
                            && matches!(self.sort, Sort::Critters | Sort::Decor | Sort::Bushes | Sort::Camps | Sort::Mechanics);
                        if !neutral {
                            let mut side = self.side;
                            if kit::segmented(
                                ui,
                                "editor-side",
                                &mut side,
                                &[
                                    (Side::Blue, "Синие", Some(p.team_blue)),
                                    (Side::Red, "Красные", Some(p.team_red)),
                                    (Side::Nobody, "Ничьи", Some(p.gold)),
                                ],
                            ) {
                                self.take_side(side);
                            }
                        }
                        if let Some(library) = self.browser.library.clone() {
                            // the big view has only the cards and the chosen thing: what they are chosen by stands here
                            if self.browser.open {
                                egui::ScrollArea::vertical()
                                    .show(ui, |ui| self.filters(ui, &library, true));
                                return;
                            }
                            self.filters(ui, &library, false);
                            self.cards(ui, p, &library, false);
                            self.in_hand_strip(ui, p, &library);
                        } else {
                            self.fallback(ui, p);
                        }
                    });
            });
    }

    fn remember_placements(&mut self, context: &egui::Context, library: &Library) {
        let history = self.project.history();
        let done = history.done();
        let last = history.steps().get(done.wrapping_sub(1));
        let id = egui::Id::new("editor catalog placements");
        let stamp = (
            done,
            history.steps().len(),
            last.and_then(|step| step.changes.last())
                .map(|change| change.id.0),
        );
        let previous = context.data_mut(|data| {
            let previous = data.get_temp::<(usize, usize, Option<u32>)>(id);
            data.insert_temp(id, stamp);
            previous
        });
        let Some(old) = previous else { return };
        if old == stamp || done < old.0 || (done == old.0 && done < hots_map_project::KEPT) {
            return;
        }
        let Some(step) = last else { return };
        for change in &step.changes {
            if change.was.is_none() {
                if let Some((index, variant)) =
                    change.is.as_ref().and_then(|thing| library.card_for(thing))
                {
                    self.browser.remember(&library.cards[index], variant);
                }
            }
        }
    }

    fn in_hand_strip(&mut self, ui: &mut egui::Ui, p: &Palette, library: &Library) {
        if self.tool != super::tools::Tool::Put {
            return;
        }
        let things = self.hand.at(hots_map_project::At::default());
        let Some(thing) = things.first() else { return };
        let item = library.card_for(thing);
        let mut title = if things.len() > 1 {
            format!("Группа · {}", things.len())
        } else {
            caption(thing.what.name())
        };
        let mut image = None;
        let mut sign = None;
        if let Some((i, variant)) = item.filter(|_| things.len() == 1) {
            let card = &library.cards[i];
            title = caption(&card.label);
            if let Some((entry, model)) = library.preview(card, variant) {
                if card.camp.is_none() {
                    title = Effect::label(entry, &entry.label);
                }
                sign = Effect::of(entry);
                image = self.browser.pictures.as_mut().and_then(|pics| {
                    if sign.is_some() {
                        pics.effect(model, None)
                    } else {
                        pics.get(model, None)
                    }
                });
            }
            if card.pieces.len() > 1 {
                title.push_str(&format!(" · {} / {}", variant + 1, card.pieces.len()));
            }
        }
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 7.0, p.accent_soft);
        let preview =
            Rect::from_center_size(rect.left_center() + Vec2::new(24.0, 0.0), Vec2::splat(40.0));
        if let Some(sign) = sign {
            effect_picture(ui, p, preview, image, sign);
        } else {
            picture(ui, p, preview, image);
        }
        let left = rect.left() + 49.0;
        painter.text(
            egui::pos2(left, rect.top() + 6.0),
            Align2::LEFT_TOP,
            "В руке",
            FontId::new(12.0, crate::theme::semibold()),
            p.accent,
        );
        let mut job = egui::text::LayoutJob::simple(
            title.clone(),
            FontId::proportional(12.5),
            p.text,
            rect.width() - 57.0,
        );
        job.wrap.max_rows = 1;
        let text = ui.fonts_mut(|f| f.layout_job(job));
        painter.galley(egui::pos2(left, rect.top() + 23.0), text, p.text);
        painter.text(
            rect.right_top() + Vec2::new(-8.0, 6.0),
            Align2::RIGHT_TOP,
            "Esc: убрать",
            FontId::proportional(11.5),
            p.text_secondary,
        );
        response.on_hover_text(title);
    }

    fn fallback(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Поиск по названию")
                .desired_width(f32::INFINITY),
        );
        let Some(book) = self.book.clone() else {
            ui.spinner();
            ui.label("Читаю данные игры…");
            return;
        };
        if let Some(why) = &self.browser.error {
            ui.label(egui::RichText::new("Каталог недоступен").color(p.warning))
                .on_hover_text(why);
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Готовлю каталог…");
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (sort, label) in Sort::ALL {
                if !matches!(sort, Sort::Decor | Sort::Bushes) && kit::button(ui, None, label, self.sort == sort).clicked()
                {
                    self.sort = sort;
                }
            }
        });
        let needle = self.search.trim().to_lowercase();
        let mut picked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for kind in CampKind::ALL {
                    if (needle.is_empty() && self.sort == Sort::Camps)
                        || (!needle.is_empty() && kind.label().to_lowercase().contains(&needle))
                    {
                        if row(
                            ui,
                            p,
                            kind.label(),
                            "",
                            self.picked.as_deref() == Some(kind.name()),
                            p.text,
                        )
                        .clicked()
                        {
                            self.take_camp(kind);
                        }
                    }
                }
                for entry in &book.entries {
                    if needle.is_empty() && entry.sort != self.sort {
                        continue;
                    }
                    if !needle.is_empty()
                        && !entry.label.to_lowercase().contains(&needle)
                        && !entry.name.to_lowercase().contains(&needle)
                    {
                        continue;
                    }
                    if !self.all_names
                        && (entry.sort == Sort::Others || !book.is_named(&entry.name))
                    {
                        continue;
                    }
                    if row(
                        ui,
                        p,
                        &caption(&entry.label),
                        &entry.name,
                        self.picked.as_deref() == Some(&entry.name),
                        p.text,
                    )
                    .clicked()
                    {
                        picked = Some(entry.name.clone());
                    }
                }
            });
        if let Some(name) = picked {
            self.pick(&name);
        }
    }

    fn layouts(&mut self, ui: &mut egui::Ui) {
        for (i, icon, label) in [
            (2, icons::LIST, "Список"),
            (1, icons::GRID_FOUR, "Мелкие карточки"),
            (0, icons::SQUARES_FOUR, "Крупные карточки"),
        ] {
            if kit::icon_button_sized(
                ui,
                icon,
                28.,
                self.browser.layout == i,
                true,
                label,
                None,
                None,
            )
            .clicked()
            {
                self.browser.layout = i;
            }
        }
    }

    fn filters(&mut self, ui: &mut egui::Ui, library: &Library, large: bool) {
        let p = kit::pal(ui);
        let strew = self.tool == super::tools::Tool::Strew;
        if strew {
            self.sort = Sort::Decor;
            self.browser.tab = 0;
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(egui::Id::new("editor catalog search"))
                .hint_text("Поиск по всем разделам")
                .desired_width(ui.available_width())
                .margin(egui::Margin {
                    left: 7,
                    top: 5,
                    right: 54,
                    bottom: 5,
                }),
        );
        let hint = search.rect.right_center() - Vec2::new(27.0, 0.0);
        ui.painter().text(
            hint,
            Align2::CENTER_CENTER,
            "Ctrl+F",
            FontId::proportional(11.5),
            p.text_secondary,
        );
        let enter = search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let searching = !self.search.trim().is_empty();
        if strew {
            let mut air = self.strewing.is_air;
            if kit::segmented(
                ui,
                "strewn sort",
                &mut air,
                &[(false, "Украшения", None), (true, "Эффекты", None)],
            ) {
                self.strewing.of_the_air(air);
                self.browser.section.clear();
                self.browser.filter = None;
            }
        } else {
            let mut links = vec![
                (
                    1,
                    self.sort,
                    icons::CLOCK_COUNTER_CLOCKWISE,
                    "Недавние",
                    self.browser.saved.recent.len(),
                ),
                (
                    2,
                    self.sort,
                    icons::STAR,
                    "Избранное",
                    self.browser.saved.favorites.len(),
                ),
            ];
            let mut counts = std::collections::BTreeMap::new();
            let mut effects_count = 0;
            for card in &library.cards {
                if self.all_names || library.is_public(card) {
                    *counts.entry(card.group).or_insert(0usize) += 1;
                    if card.section == hots_map_catalog::EFFECTS {
                        effects_count += 1;
                    }
                }
            }
            for (sort, label) in Sort::ALL {
                if sort == Sort::Others && !self.all_names {
                    continue;
                }
                let icon = match sort {
                    Sort::Buildings => icons::CASTLE_TURRET,
                    Sort::Troops => icons::SWORD,
                    Sort::Creatures => icons::PAW_PRINT,
                    Sort::Critters => icons::RABBIT,
                    Sort::Camps => icons::TENT,
                    Sort::Mechanics => icons::GEAR,
                    Sort::Bushes => icons::EYE_SLASH,
                    Sort::Heroes => icons::SHIELD,
                    Sort::Decor => icons::TREE_EVERGREEN,
                    Sort::Others => icons::CUBE,
                };
                links.push((
                    0,
                    sort,
                    icon,
                    label,
                    counts.get(&sort).copied().unwrap_or_default(),
                ));
            }
            links.push((0, Sort::Decor, icons::SPARKLE, "Эффекты", effects_count));
            let columns = if large { 1 } else { 2 };
            let gap = 4.0;
            let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(gap);
                for pair in links.chunks(columns) {
                    ui.horizontal(|ui| {
                        for &(tab, sort, icon, label, count) in pair {
                            let effects = label == hots_map_catalog::EFFECTS;
                            let active = !searching
                                && self.browser.tab == tab
                                && (tab != 0
                                    || self.sort == sort
                                        && (self.browser.section == hots_map_catalog::EFFECTS)
                                            == effects);
                            let (rect, response) = super::fresh_panel::tile(
                                ui,
                                &p,
                                width,
                                if large { 32.0 } else { 25.0 },
                                active,
                            );
                            let painter = ui.painter();
                            let at = rect.left_center() + Vec2::new(6.0, 0.0);
                            painter.text(
                                at,
                                Align2::LEFT_CENTER,
                                icon,
                                FontId::proportional(15.0),
                                if active { p.accent } else { p.text_secondary },
                            );
                            painter.text(
                                at + Vec2::new(20.0, 0.0),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(12.0),
                                p.text,
                            );
                            painter.text(
                                rect.right_center() - Vec2::new(6.0, 0.0),
                                Align2::RIGHT_CENTER,
                                count.to_string(),
                                FontId::proportional(11.5),
                                p.text_secondary,
                            );
                            if response
                                .on_hover_text(format!("{label} · {count}"))
                                .clicked()
                            {
                                self.choose_sort(sort);
                                self.browser.tab = tab;
                                if effects {
                                    self.browser.section = hots_map_catalog::EFFECTS.to_owned();
                                }
                            }
                        }
                    });
                }
            });
        }
        let conditions = usize::from(!self.browser.section.is_empty())
            + usize::from(!self.browser.theme.is_empty())
            + usize::from(self.all_names);
        ui.horizontal(|ui| {
            let label = if conditions == 0 {
                "Отбор".to_owned()
            } else {
                format!("● Отбор {conditions}")
            };
            ui.menu_button(
                kit::semibold(label, 13.0).color(if conditions > 0 { p.accent } else { p.text }),
                |ui| {
                    ui.set_width(258.0);
                    if self.browser.tab == 0 && !searching && !strew {
                        let sections = library
                            .sections
                            .get(&self.sort)
                            .map_or(&[][..], Vec::as_slice);
                        filter_combo(
                            ui,
                            "catalog-section",
                            &mut self.browser.section,
                            "Все подразделы",
                            sections,
                        );
                    }
                    if !searching {
                        filter_combo(
                            ui,
                            "catalog-theme",
                            &mut self.browser.theme,
                            "Все темы",
                            &library.themes,
                        );
                    }
                    super::relief_panel::check(ui, &mut self.all_names, "И служебные");
                    if kit::button(ui, None, "Сбросить отбор", false).clicked() {
                        self.browser.theme.clear();
                        self.browser.section.clear();
                        self.all_names = false;
                        ui.close();
                    }
                },
            )
            .response
            .on_hover_text("Подраздел, тема и служебные предметы");
            if self.sort == Sort::Decor && !strew && self.browser.tab == 0 && !searching {
                self.random_settings(ui, &p);
            }
        });
        if self.sort == Sort::Others && !self.all_names {
            self.choose_sort(Sort::Buildings);
        }
        let id = ui.make_persistent_id("strew filter");
        let mode = (strew, self.strewing.is_air);
        if ui.data(|data| data.get_temp::<(bool, bool)>(id)) != Some(mode) {
            self.browser.filter = None;
            ui.data_mut(|data| data.insert_temp(id, mode));
        }
        let previous = self.browser.filter.clone();
        self.browser.lends = self.project.own.is_some();
        self.browser
            .filter(library, self.sort, &self.search, self.all_names);
        if self.browser.filter != previous && strew {
            self.browser.results.retain(|&i| {
                let card = &library.cards[i];
                card.group == Sort::Decor
                    && (card.section == hots_map_catalog::EFFECTS) == self.strewing.is_air
            });
            if self
                .browser
                .selection
                .is_some_and(|i| !self.browser.results.contains(&i))
            {
                self.browser.selection = None;
            }
            if self.browser.selection.is_none() {
                if let Some(&first) = self.browser.results.first() {
                    self.browser.select(first, 0);
                }
            }
        }
        if enter && searching {
            if let Some(&i) = self.browser.results.first() {
                self.browser
                    .select(i, self.browser.saved_variant(&library.cards[i]));
                self.take_card(library, false);
            }
        }
    }

    fn random_settings(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let how = &mut self.varied;
        let title = if how.is_any() {
            "Случайность включена"
        } else {
            "Случайность"
        };
        ui.menu_button(
            kit::semibold(format!("{}  {title}", icons::SHUFFLE), 13.0),
            |ui| {
                ui.set_width(258.0);
                ui.label(
                    egui::RichText::new("С Shift ставьте украшения одно за другим.")
                        .size(12.5)
                        .color(p.text_secondary),
                );
                super::relief_panel::check(ui, &mut how.look, "Другая модель")
                    .on_hover_text("Для украшений с вариантами, кроме стыкуемых наборов");
                super::relief_panel::check(ui, &mut how.turn, "Поворот");
                super::relief_panel::check(ui, &mut how.size, "Размер");
                if how.size {
                    let before = how.sizes[0];
                    super::line_panel::fixed(ui, p, "Размер от", &mut how.sizes[0], 0.3..=3.0);
                    super::line_panel::fixed(ui, p, "Размер до", &mut how.sizes[1], 0.3..=3.0);
                    if how.sizes[0].real() > how.sizes[1].real() {
                        if before != how.sizes[0] {
                            how.sizes[1] = how.sizes[0];
                        } else {
                            how.sizes[0] = how.sizes[1];
                        }
                    }
                }
            },
        )
        .response
        .on_hover_text("Что менять при каждой постановке");
    }

    fn choose_sort(&mut self, sort: Sort) {
        self.sort = sort;
        self.browser.tab = 0;
        self.browser.section.clear();
        self.search.clear();
    }

    fn cards(&mut self, ui: &mut egui::Ui, p: &Palette, library: &Library, large: bool) {
        let strew = self.tool == super::tools::Tool::Strew;
        let seeds: std::collections::HashSet<_> = self
            .strewing
            .seeds
            .iter()
            .filter(|_| strew)
            .map(|s| (s.name.as_str(), s.variation))
            .collect();
        let list = self.browser.layout == 2 || strew && !large && ui.available_height() < 185.0;
        let small = self.browser.layout == 1;
        let width = ui.available_width() - 10.0;
        let cols = if list {
            1
        } else {
            (width / if small { 80.0 } else { 114.0 }).floor().max(1.0) as usize
        };
        let w = (width + 6.0) / cols as f32 - 6.0;
        let short = !large && ui.available_height() < 240.0;
        let height = if list {
            62.0
        } else if small {
            102.0
        } else if short {
            116.0
        } else {
            140.0
        };
        let count = self.browser.results.len();
        if count == 0 {
            ui.label(
                egui::RichText::new(match self.browser.tab {
                    1 if self.search.is_empty() => "Здесь появятся поставленные предметы",
                    2 if self.search.is_empty() => "Отметьте предмет звёздочкой",
                    _ => "Ничего не нашлось",
                })
                .color(p.text_secondary),
            );
            return;
        }
        let reserve = if !large && self.tool == super::tools::Tool::Put {
            54.0
        } else {
            0.0
        };
        ui.spacing_mut().item_spacing.y = 5.0;
        let mut clicked = None;
        let mut favorite = None;
        let mut critters = false;
        let mut chosen_variant = None;
        let searching = !self.search.trim().is_empty();
        let mut first = 0;
        let mut groups = Vec::new();
        while first < count {
            let card = &library.cards[self.browser.results[first]];
            let next = self
                .browser
                .results
                .get(first + 1)
                .map(|&i| &library.cards[i]);
            let prefix = next
                .filter(|other| other.group == card.group)
                .map_or_else(String::new, |other| common_start(&card.label, &other.label));
            let mut end = first + 1;
            while end < count {
                let other = &library.cards[self.browser.results[end]];
                if (searching && other.group != card.group)
                    || (!prefix.is_empty() && after(&other.label, &prefix).is_none())
                {
                    break;
                }
                if prefix.is_empty() && end + 1 < count {
                    let later = &library.cards[self.browser.results[end + 1]];
                    if other.group == later.group
                        && !common_start(&other.label, &later.label).is_empty()
                    {
                        break;
                    }
                }
                end += 1;
            }
            let section = searching
                && (first == 0
                    || library.cards[self.browser.results[first - 1]].group != card.group);
            groups.push((first, end, prefix, section));
            first = end;
        }
        let scroll = egui::ScrollArea::vertical()
            .id_salt(if large { "catalog" } else { "palette" })
            .auto_shrink(false)
            .max_height((ui.available_height() - reserve).max(0.0));
        let id = ui.make_persistent_id("catalog scroll");
        let key = (
            self.sort,
            self.browser.tab,
            self.search.clone(),
            self.browser.section.clone(),
            self.browser.theme.clone(),
        );
        let reset = ui.data_mut(|data| {
            let changed = data
                .get_temp::<(Sort, usize, String, String, String)>(id)
                .as_ref()
                != Some(&key);
            data.insert_temp(id, key);
            changed
        });
        let scroll = if reset {
            scroll.vertical_scroll_offset(0.0)
        } else {
            scroll
        };
        scroll.show(ui, |ui| {
            for (first, end, prefix, section) in groups {
                if section {
                    let sort = library.cards[self.browser.results[first]].group;
                    ui.label(kit::semibold(category_title(sort), 14.0).color(p.accent));
                }
                if !prefix.is_empty() {
                    ui.label(kit::semibold(caption(&prefix), 12.5).color(p.text_secondary));
                }
                for start in (first..end).step_by(cols) {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    for (column, index) in (start..(start + cols).min(end)).enumerate() {
                        let i = self.browser.results[index];
                        let card = &library.cards[i];
                        let selected = self.browser.selection == Some(i);
                        let variant = if selected {
                            self.browser.variant
                        } else {
                            self.browser.saved_variant(card)
                        };
                        let preview = library.preview(card, variant);
                        let sign = preview.and_then(|(entry, _)| Effect::of(entry));
                        let model = preview.map(|(_, model)| model);
                        let rect = Rect::from_min_size(
                            rect.min + Vec2::new(column as f32 * (w + 6.0), 0.0),
                            Vec2::new(w, height),
                        );
                        let response =
                            ui.interact(rect, ui.id().with(("card", i)), Sense::click_and_drag());
                        let held = if strew {
                            card.pieces.iter().any(|&(i, j)| {
                                let entry = &library.catalog.entries[i];
                                seeds.contains(&(entry.name.as_str(), entry.variants[j].number))
                            })
                        } else {
                            self.picked.as_deref().is_some_and(|name| {
                                card.camp.is_some_and(|camp| camp.name() == name) || card.unit == Some(name)
                                    || card
                                        .pieces
                                        .iter()
                                        .any(|&(i, _)| library.catalog.entries[i].name == name)
                            })
                        };
                        let painter = ui.painter();
                        let bg = if held || selected && large {
                            p.accent_soft
                        } else if response.hovered() {
                            p.control_hover
                        } else {
                            p.control
                        };
                        painter.rect_filled(rect, 7.0, bg);
                        if held || selected && large {
                            painter.rect_stroke(
                                rect,
                                7.0,
                                egui::Stroke::new(1.5_f32, p.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let side = if list {
                            46.0
                        } else if small {
                            57.0
                        } else if short {
                            70.0
                        } else {
                            94.0
                        };
                        let center = if list {
                            rect.left_center() + Vec2::new(side / 2.0 + 6.0, 0.0)
                        } else {
                            rect.center_top() + Vec2::new(0.0, side / 2.0 + 3.0)
                        };
                        let mut texture = self.browser.pictures.as_mut().and_then(|pics| {
                            if sign.is_some() {
                                pics.effect(model?, None)
                            } else {
                                pics.get(model?, None)
                            }
                        });
                        if let Some(model) =
                            model.filter(|_| response.hovered() && !response.dragged())
                        {
                            let now = ui.input(|i| i.time);
                            let start =
                                self.browser.hover.filter(|h| h.0 == i).map_or(now, |h| h.1);
                            self.browser.hover = Some((i, start));
                            if let Some(pics) = &mut self.browser.pictures {
                                let gone = (now - start) as f32;
                                let live = if sign.is_some() {
                                    pics.effect(model, Some(gone))
                                } else {
                                    pics.get(model, Some(0.79 + gone * 0.6))
                                };
                                texture = live.or(texture);
                            }
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(32));
                        }
                        let image = Rect::from_center_size(center, Vec2::splat(side));
                        if let Some(sign) = sign {
                            effect_picture(ui, p, image, texture, sign);
                        } else {
                            picture(ui, p, image, texture);
                        }

                        let at = if list {
                            rect.min + Vec2::new(side + 12.0, 8.0)
                        } else {
                            rect.min + Vec2::new(5.0, side + 5.0)
                        };
                        let space = if list { w - side - 65.0 } else { w - 10.0 };
                        let mut job = egui::text::LayoutJob::simple(
                            card_label(card, preview.map(|v| v.0), &prefix, index - first + 1),
                            FontId::proportional(if small { 11.5 } else { 13.0 }),
                            p.text,
                            space,
                        );
                        job.wrap.max_rows = 2;
                        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                        painter
                            .with_clip_rect(rect.shrink(3.0))
                            .galley(at, galley, p.text);

                        let (symbol, about, animal) = role(card, preview.map(|v| v.0));
                        let badge =
                            Rect::from_min_size(rect.min + Vec2::splat(3.0), Vec2::splat(21.0));
                        let status = ui.interact(
                            badge,
                            response.id.with("role"),
                            if animal {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        painter.rect_filled(badge, 5.0, p.layer_raised);
                        painter.text(
                            badge.center(),
                            Align2::CENTER_CENTER,
                            symbol,
                            FontId::proportional(14.0),
                            if animal { p.accent } else { p.text_secondary },
                        );
                        if animal {
                            if status
                                .on_hover_text(format!("{about}\nЩёлкните, чтобы открыть раздел"))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                critters = true;
                            }
                        } else {
                            status.on_hover_text(about);
                        }

                        let favorite_on = self.browser.saved.favorites.contains(&card.id);
                        let star = Rect::from_min_size(
                            rect.right_top() - Vec2::new(24.0, 0.0),
                            Vec2::splat(24.0),
                        );
                        if favorite_on || response.hovered() {
                            let fav = ui
                                .interact(star, response.id.with("star"), Sense::click())
                                .on_hover_text(if favorite_on {
                                    "Убрать из избранного"
                                } else {
                                    "В избранное"
                                });
                            painter.text(
                                star.center(),
                                Align2::CENTER_CENTER,
                                icons::STAR,
                                FontId::proportional(15.0),
                                if favorite_on {
                                    p.gold
                                } else {
                                    p.text_secondary
                                },
                            );
                            if fav.clicked() {
                                favorite = Some(i);
                            }
                        }
                        if card.pieces.len() > 1 {
                            let size = Vec2::new(35.0, 21.0);
                            let xy = if list {
                                rect.right_bottom() - size - Vec2::splat(3.0)
                            } else {
                                rect.left_top() + Vec2::new(3.0, 26.0)
                            };
                            let badge = Rect::from_min_size(xy, size);
                            let button =
                                ui.interact(badge, response.id.with("variants"), Sense::click());
                            painter.rect_filled(
                                badge,
                                5.0,
                                if button.hovered() {
                                    p.accent_soft
                                } else {
                                    p.layer_raised
                                },
                            );
                            painter.text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                format!("{} {}", card.pieces.len(), icons::CARET_DOWN),
                                FontId::proportional(11.5),
                                p.text,
                            );
                            egui::Popup::menu(&button).show(|ui| {
                                ui.set_width(228.0);
                                ui.label(kit::semibold("Варианты", 13.0));
                                egui::ScrollArea::vertical().max_height(280.0).show_rows(
                                    ui,
                                    38.0,
                                    card.pieces.len(),
                                    |ui, rows| {
                                        for n in rows {
                                            let Some((entry, variant)) = library.preview(card, n)
                                            else {
                                                continue;
                                            };
                                            let (rect, row) = super::fresh_panel::tile(
                                                ui,
                                                p,
                                                216.0,
                                                38.0,
                                                selected && n == self.browser.variant,
                                            );
                                            let texture = self
                                                .browser
                                                .pictures
                                                .as_mut()
                                                .and_then(|pics| pics.get(variant, None));
                                            picture(
                                                ui,
                                                p,
                                                Rect::from_center_size(
                                                    rect.left_center() + Vec2::new(20.0, 0.0),
                                                    Vec2::splat(34.0),
                                                ),
                                                texture,
                                            );
                                            let name = format!(
                                                "{} · {}",
                                                caption(&entry.label),
                                                variant.number + 1
                                            );
                                            let mut job = egui::text::LayoutJob::simple(
                                                name.clone(),
                                                FontId::proportional(12.0),
                                                p.text,
                                                168.0,
                                            );
                                            job.wrap.max_rows = 2;
                                            let label = ui.fonts_mut(|fonts| fonts.layout_job(job));
                                            ui.painter().galley(
                                                rect.left_center()
                                                    + Vec2::new(42.0, -label.size().y / 2.0),
                                                label,
                                                p.text,
                                            );
                                            if row.on_hover_text(name).clicked() {
                                                chosen_variant = Some((i, n));
                                                ui.close();
                                            }
                                        }
                                    },
                                );
                            });
                            button.on_hover_text("Выбрать вариант");
                        }
                        if (!strew && response.drag_started()) || response.clicked() {
                            clicked = Some((i, variant, response.drag_started()));
                        }
                        response.on_hover_text(card_hint(card, preview));
                    }
                }
            }
        });
        if critters {
            self.choose_sort(Sort::Critters);
            self.browser.theme.clear();
            if strew {
                self.let_go();
            }
        } else if let Some(i) = favorite {
            self.star(&library.cards[i].id);
        } else if let Some((i, n)) = chosen_variant {
            self.browser.select(i, n);
            if strew {
                if let Some((entry, model)) = library.preview(&library.cards[i], n) {
                    if let Err(why) = self.add_seed(&entry.name, model.number) {
                        self.say(why);
                    }
                }
            } else if !large {
                self.take_card(library, false);
            }
        } else if let Some((i, variant, dragging)) = clicked {
            self.browser.select(i, variant);
            if dragging || !large || strew {
                self.take_card(library, dragging);
            }
        }
    }

    fn star(&mut self, id: &str) {
        if !self.browser.saved.favorites.remove(id) {
            self.browser.saved.favorites.insert(id.to_owned());
        }
        self.browser.filter = None;
        self.browser.save();
    }

    fn take_card(&mut self, library: &Library, dragging: bool) {
        let Some(index) = self.browser.selection else {
            return;
        };
        let card = &library.cards[index];
        if let Some(kind) = card.camp {
            if !self.take_camp(kind) {
                return;
            }
        } else if let Some(name) = card.unit {
            self.pick(name);
        } else if let Some((entry, model)) = library.preview(card, self.browser.variant) {
            if self.tool == super::tools::Tool::Strew {
                let pieces: Vec<(String, u16)> = card
                    .pieces
                    .iter()
                    .filter_map(|(entry, model)| {
                        let entry = library.catalog.entries.get(*entry)?;
                        Some((entry.name.clone(), entry.variants.get(*model)?.number))
                    })
                    .collect();
                if dragging {
                    return;
                }
                self.add_seeds(&pieces);
                return;
            } else if entry.kind == Kind::Decor {
                self.pick_decor(&entry.name, model.number, 1.);
            } else {
                self.pick(&entry.name);
            }
        }
        self.browser.open = false;
        self.browser.drop = None;
        self.browser.dragging = dragging;
    }

    pub(super) fn model_view(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        model: &hots_map_catalog::Variant,
        side: f32,
    ) {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), side), Sense::drag());
        if self.browser.shown != model.path {
            self.browser.shown = model.path.clone();
            self.browser.spin = 0.;
            self.browser.zoom = 1.;
        }
        let (now, scroll, delta) = ui.input(|input| {
            (
                input.time,
                input.smooth_scroll_delta.y,
                input.pointer.delta().x,
            )
        });
        if response.hovered() && scroll != 0. {
            self.browser.zoom = (self.browser.zoom * (scroll * 0.003).exp()).clamp(0.7, 2.4);
            ui.input_mut(|input| input.smooth_scroll_delta.y = 0.);
        }
        let elapsed = (now - self.browser.spin_at).clamp(0., 0.1) as f32;
        self.browser.spin_at = now;
        self.browser.spin += if response.dragged() {
            delta * 0.012
        } else {
            elapsed * 0.45
        };
        let texture = self.browser.pictures.as_mut().and_then(|pictures| {
            pictures
                .get(model, Some(0.79 + self.browser.spin))
                .or_else(|| pictures.get(model, None))
        });
        ui.painter().rect_filled(rect, 8., p.control);
        let size = side.min(rect.width()) * self.browser.zoom.max(0.7);
        let mut local = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        local.set_clip_rect(rect);
        picture(
            &local,
            p,
            Rect::from_center_size(rect.center(), Vec2::splat(size)),
            texture,
        );
        response
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Тяните влево или вправо, чтобы повернуть. Колесо меняет масштаб");
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(24));
    }

    /// An effect playing.
    pub(super) fn effect_view(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        model: &hots_map_catalog::Variant,
        sign: Effect,
        side: f32,
    ) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), side), Sense::hover());
        let now = ui.input(|input| input.time);
        if self.browser.shown != model.path {
            self.browser.shown = model.path.clone();
            self.browser.spin = 0.;
            self.browser.zoom = 1.;
            self.browser.spin_at = now;
        }
        self.browser.spin += (now - self.browser.spin_at).clamp(0., 0.1) as f32;
        self.browser.spin_at = now;
        let texture = self.browser.pictures.as_mut().and_then(|pictures| {
            pictures
                .effect(model, Some(self.browser.spin))
                .or_else(|| pictures.effect(model, None))
        });
        ui.painter().rect_filled(rect, 8., p.control);
        effect_picture(ui, p, rect, texture, sign);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(24));
    }

    fn camp_details(&self, ui: &mut egui::Ui, p: &Palette, library: &Library, kind: CampKind) {
        let camp = Camp::new(kind);
        let guards = kind.guards();
        ui.label(kit::semibold(kind.label(), 16.).color(p.text));
        let mut posts = Vec::new();
        for (i, &guard) in guards.iter().enumerate() {
            if guards[..i].contains(&guard) {
                continue;
            }
            let count = guards.iter().filter(|&&name| name == guard).count();
            let label = library.entry(guard).map_or_else(
                || self.book.as_ref().map_or(guard, |book| book.label(guard)),
                |entry| entry.label.as_str(),
            );
            posts.push(format!("{} × {count}", caption(label)));
        }
        ui.label(egui::RichText::new(posts.join(" · ")).color(p.text_secondary));
        for (label, time) in [
            ("Первый выход", camp.first),
            ("Возрождение", camp.again),
            ("Захват", camp.capture),
        ] {
            ui.label(format!(
                "{label}   {} с",
                super::overlay::number(time.real())
            ));
        }
    }

    fn details(&mut self, ui: &mut egui::Ui, p: &Palette, library: &Library) {
        let Some(i) = self.browser.selection else {
            return;
        };
        let card = &library.cards[i];
        let preview = library.preview(card, self.browser.variant);
        let size = (ui.available_height() * 0.38).clamp(120., ui.available_width().max(120.));
        let sign = preview.and_then(|(entry, _)| Effect::of(entry));
        if let Some(((_, model), sign)) = preview.zip(sign) {
            self.effect_view(ui, p, model, sign, size);
        } else if let Some((_, model)) = preview {
            self.model_view(ui, p, model, size);
        } else {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), size), Sense::hover());
            picture(ui, p, rect, None);
        }
        ui.add_space(6.);
        if let Some(kind) = card.camp {
            self.camp_details(ui, p, library, kind);
        } else if let Some((entry, variant)) = preview {
            ui.label(kit::semibold(Effect::label(entry, &entry.label), 16.).color(p.text))
                .on_hover_text(&entry.name);
            ui.label(
                egui::RichText::new(format!("{} · {}", entry.theme, entry.section))
                    .size(12.)
                    .color(p.text_secondary),
            );
            if let Some(size) = variant.size() {
                let dims = size
                    .into_iter()
                    .zip(entry.scale)
                    .map(|(a, b)| super::overlay::number(f64::from(a * b)))
                    .collect::<Vec<_>>();
                ui.label(egui::RichText::new(format!("{} кл.", dims.join(" × "))).color(p.text))
                    .on_hover_text("Ширина, длина и высота");
            }
            let mut caption = Vec::new();
            if let Some(radius) = entry.radius {
                caption.push(format!("Радиус {}", super::overlay::number(radius.into())));
            }
            if !entry.cells.is_empty() {
                caption.push(format!("Клеток {}", entry.cells.len()));
            }
            if !caption.is_empty() {
                ui.label(
                    egui::RichText::new(caption.join(" · "))
                        .size(12.)
                        .color(p.text_secondary),
                );
            }
        }
        ui.horizontal(|ui| {
            let strew = self.tool == super::tools::Tool::Strew;
            if kit::button(
                ui,
                Some(icons::PLUS),
                if strew {
                    "Все варианты"
                } else {
                    "Поставить"
                },
                true,
            )
            .on_hover_text(if strew {
                "Добавить или убрать весь набор"
            } else {
                "Взять предмет и щёлкнуть на карте"
            })
            .clicked()
            {
                self.take_card(library, false);
            }
            if kit::icon_button(
                ui,
                icons::STAR,
                self.browser.saved.favorites.contains(&card.id),
                true,
                "Избранное",
                None,
            )
            .clicked()
            {
                self.star(&card.id);
            }
        });
        if card.pieces.len() > 1 {
            ui.add_space(6.);
            ui.label(kit::semibold(format!("Варианты ({})", card.pieces.len()), 13.).color(p.text));
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    for (n, &(item, model)) in card.pieces.iter().enumerate() {
                        let entry = &library.catalog.entries[item];
                        let variant = &entry.variants[model];
                        let name = if entry.variants.len() > 1 {
                            format!("{} · {}", caption(&entry.label), variant.number + 1)
                        } else {
                            caption(&entry.label)
                        };
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 54.),
                            Sense::click_and_drag(),
                        );
                        if ui.is_rect_visible(rect) {
                            let in_brush =
                                self.tool == super::tools::Tool::Strew
                                    && self.strewing.seeds.iter().any(|s| {
                                        s.name == entry.name && s.variation == variant.number
                                    });
                            if in_brush {
                                ui.painter().rect_stroke(
                                    rect,
                                    6.,
                                    egui::Stroke::new(2., p.accent),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if response.hovered() || self.browser.variant == n {
                                ui.painter().rect_filled(
                                    rect,
                                    6.,
                                    if self.browser.variant == n {
                                        p.accent_soft
                                    } else {
                                        p.control_hover
                                    },
                                );
                            }
                            let image = Rect::from_center_size(
                                rect.left_center() + Vec2::new(25., 0.),
                                Vec2::splat(42.),
                            );
                            if let Some(sign) = Effect::of(entry) {
                                let thumb = self
                                    .browser
                                    .pictures
                                    .as_mut()
                                    .and_then(|pics| pics.effect(variant, None));
                                effect_picture(ui, p, image, thumb, sign);
                            } else {
                                let thumb = self
                                    .browser
                                    .pictures
                                    .as_mut()
                                    .and_then(|pics| pics.get(variant, None));
                                picture(ui, p, image, thumb);
                            }
                            let mut job = egui::text::LayoutJob::simple(
                                name,
                                FontId::proportional(12.5),
                                p.text,
                                rect.width() - 56.,
                            );
                            job.wrap.max_rows = 3;
                            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                            ui.painter().with_clip_rect(rect).galley(
                                rect.left_center() + Vec2::new(52., -galley.size().y * 0.5),
                                galley,
                                p.text,
                            );
                        }
                        if response.clicked() || response.drag_started() {
                            self.browser.select(i, n);
                            if self.tool == super::tools::Tool::Strew {
                                if response.clicked() {
                                    if let Err(why) = self.add_seed(&entry.name, variant.number) {
                                        self.say(why);
                                    }
                                }
                            } else if response.drag_started() {
                                self.take_card(library, true);
                            }
                        }
                        response.on_hover_text(&entry.name);
                    }
                });
        }
    }

    pub(super) fn catalog(&mut self, ui: &egui::Ui, place: Rect) {
        let p = kit::pal(ui);
        let Some(library) = self.browser.library.clone() else {
            self.browser.open = false;
            return;
        };
        let context = ui.ctx();
        egui::Area::new(egui::Id::new("editor catalog"))
            .fixed_pos(place.min)
            .order(egui::Order::Foreground)
            .movable(false)
            .constrain(false)
            .show(context, |ui| {
                ui.set_clip_rect(place);
                ui.set_min_size(place.size());
                ui.set_max_size(place.size());
                ui.painter().rect_filled(place, 8., p.layer);
                let inner = place.shrink(12.);
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                ui.horizontal(|ui| {
                    ui.label(kit::semibold("Каталог", 18.).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_button(
                            ui,
                            icons::X,
                            false,
                            true,
                            "Закрыть каталог",
                            Some("Esc"),
                        )
                        .clicked()
                        {
                            self.browser.open = false;
                        }
                        self.layouts(ui);
                    });
                });
                ui.separator();
                let area = ui.available_rect_before_wrap();
                let right = (area.width() * 0.31).clamp(192., 300.);
                let details = Rect::from_min_size(
                    area.right_top() - Vec2::new(right, 0.),
                    Vec2::new(right, area.height()),
                );
                let cards =
                    Rect::from_min_max(area.min, details.left_bottom() - Vec2::new(12., 0.));
                ui.scope_builder(egui::UiBuilder::new().max_rect(cards), |ui| {
                    ui.set_clip_rect(cards);
                    self.cards(ui, &p, &library, true);
                });
                ui.scope_builder(egui::UiBuilder::new().max_rect(details), |ui| {
                    ui.set_clip_rect(details);
                    egui::ScrollArea::vertical().show(ui, |ui| self.details(ui, &p, &library));
                });
            });
    }
}

impl Editor {
    pub(super) fn catalog_keys(&mut self, ui: &egui::Ui) -> bool {
        if self.fresh.is_open {
            return true;
        }
        let search = egui::Id::new("editor catalog search");
        if self.maps.is_none()
            && self.browser.library.is_some()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::F))
        {
            if !self.browser.open
                && !matches!(
                    self.tool,
                    super::tools::Tool::Choose
                        | super::tools::Tool::Put
                        | super::tools::Tool::Strew
                )
            {
                self.browser.open = true;
            }
            ui.memory_mut(|mem| mem.request_focus(search));
            return true;
        }
        if ui.memory(|mem| mem.has_focus(search))
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            ui.memory_mut(|mem| mem.surrender_focus(search));
            self.search.clear();
            return true;
        }
        if !self.browser.open {
            return false;
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.browser.open = false;
        }
        true
    }

    /// The card owns the press, so ask the engine for the actual release point.
    pub(super) fn drop_card(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        engine: &Engine,
        whole: Rect,
        size: Vec2,
    ) {
        use hots_play::play::surface::look::{Answer, Ask};
        if let Some((ask, free, more)) = self.browser.drop {
            if let Some(answer) = engine.told(ask) {
                self.browser.drop = None;
                if let Answer::Under {
                    ground: Some([x, y, _]),
                    ..
                } = answer
                {
                    let at = hots_map_project::At::of(x.into(), y.into());
                    if self.tool == super::tools::Tool::Put {
                        self.put_there(at, free, more);
                    }
                }
            }
        }
        if !self.browser.dragging {
            return;
        }
        let (down, point, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers,
            )
        });
        if down {
            return;
        }
        self.browser.dragging = false;
        if let Some(point) = point.filter(|p| response.rect.intersect(whole).contains(*p)) {
            let at = (point - whole.min) / whole.size() * size;
            self.browser.drop = Some((
                engine.ask(Ask::Under([at.x, at.y])),
                modifiers.alt,
                modifiers.shift,
            ));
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
