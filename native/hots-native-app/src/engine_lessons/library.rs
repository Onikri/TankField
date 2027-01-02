//! The tab "Сценарии": the user's scenarios and training maps, how a new one is begun, and where files of others are taken in.
use super::builder;
use super::missions::{self, Ready};
use super::scenario::{self, Entry, Scenario};
use super::tasks::{self, Purpose, Score};
use super::trainings::{self, Role, Training};
use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Vec2};
use crate::engine_view::{field_of, Stage};
use crate::theme::Palette;
use crate::ui::{self, kit};
use crate::{NativeApp, Workspace};
use egui_phosphor::regular as icons;
use hots_map_project::Project;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Part {
    Situations,
    /// Those that are there from the beginning.
    #[default]
    Ready,
    Maps,
}
/// What the user wants, as soon as the engine can do it.
enum Wish {
    Scenario(Box<Scenario>, Option<PathBuf>, Purpose),
    /// With this hero, at this level.
    Training(&'static Training, String, usize),
    /// The builder on what is open now.
    Here,
    NewMap { ground: String, name: String },
    Map(PathBuf),
}
#[derive(Default)]
struct New {
    name: String,
    ground: String,
}
#[derive(Default)]
pub struct Library {
    part: Part,
    all: Vec<Entry>,
    maps: Vec<(PathBuf, String, String)>,
    scores: BTreeMap<String, Score>,
    looked_at: Option<Instant>,
    search: String,
    /// The window of a new scenario, of a new map.
    new_one: Option<New>,
    new_map: Option<New>,
    to_delete: Option<PathBuf>,
    chosen: Option<Receiver<Vec<PathBuf>>>,
    wish: Option<Wish>,
    /// It would put away what the builder has not kept: the user is asked first.
    in_doubt: Option<Wish>,
    said: Option<(String, bool, Instant)>,
    /// The heroes the user has chosen for the ready trainings, by their unit.
    heroes: BTreeMap<&'static str, String>,
    /// Only the trainings of this role; and the level the user has chosen for one of them.
    role: Option<Role>,
    levels: BTreeMap<&'static str, usize>,
}
impl Library {
    fn look(&mut self) {
        if self.looked_at.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
            (self.all, self.maps, self.scores) = (scenario::all(), Project::all_in(&maps_folder()), tasks::scores());
            self.looked_at = Some(Instant::now());
        }
    }
    fn say(&mut self, what: impl Into<String>, good: bool) {
        self.said = Some((what.into(), good, Instant::now()));
        self.looked_at = None;
    }
    fn take_in(&mut self, files: &[PathBuf]) {
        for file in files {
            let kept = std::fs::read_to_string(file).map_err(|why| why.to_string()).and_then(|text| Scenario::read(&text)).and_then(|what| scenario::keep(&what, None).map(|_| what.title));
            match kept {
                Ok(title) => self.say(format!("Добавлен сценарий «{title}»"), true),
                Err(why) => self.say(format!("{}: {why}", file.file_name().unwrap_or_default().to_string_lossy()), false),
            }
        }
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "part": format!("{:?}", self.part), "scenarios": self.all.len(), "maps": self.maps.len(), "waits": self.wish.is_some(), "said": self.said.as_ref().map(|said| &said.0) })
    }
}
fn maps_folder() -> PathBuf {
    crate::portable_state_root().join("maps")
}

/// Every picture, whatever page is shown.
pub fn go_on(app: &mut NativeApp) {
    if app.library.wish.is_none() {
        return;
    }
    let Some(engine) = &mut app.engine else { return };
    if let Some(why) = engine.has_failed() {
        app.library.wish = None;
        return app.library.say(why, false);
    }
    if matches!(engine.stage, Stage::Starting | Stage::Opening(_)) {
        return;
    }
    let done = match app.library.wish.take() {
        Some(Wish::Scenario(what, file, purpose)) => {
            tasks::start(engine, *what, file, purpose);
            Ok(())
        }
        Some(Wish::Training(one, hero, level)) => {
            tasks::start_training(engine, one, &hero, level);
            Ok(())
        }
        Some(Wish::Here) => {
            builder::open(engine);
            Ok(())
        }
        Some(Wish::NewMap { ground, name }) => crate::map_editor::begin_on(engine, &ground, &name),
        Some(Wish::Map(folder)) => {
            engine.lessons.tasks.rest();
            crate::map_editor::open_map(engine, folder);
            Ok(())
        }
        None => Ok(()),
    };
    match done {
        Ok(()) => {
            app.workspace = Workspace::Tactics;
        }
        Err(why) => app.library.say(why, false),
    }
}

pub fn page(context: &egui::Context, app: &mut NativeApp) {
    let p = ui::palette_of(app);
    let mut library = std::mem::take(&mut app.library);
    library.look();
    if let Some(files) = library.chosen.as_ref().and_then(|files| files.try_recv().ok()) {
        library.chosen = None;
        library.take_in(&files);
    }
    let dropped: Vec<PathBuf> = context.input(|input| input.raw.dropped_files.iter().filter_map(|file| file.path.clone()).collect());
    if !dropped.is_empty() {
        library.take_in(&dropped);
    }
    context.request_repaint_after(Duration::from_millis(400));
    egui::CentralPanel::default().frame(egui::Frame::new().fill(p.base).inner_margin(egui::Margin { left: 18, right: 18, top: 6, bottom: 10 })).show(context, |ui| {
        head(ui, app, &mut library, &p);
        ui.add_space(10.0);
        if let Some((said, good, at)) = library.said.clone() {
            if at.elapsed() < Duration::from_secs(12) {
                kit::info_bar(ui, if good { p.success } else { p.danger }, if good { icons::CHECK_CIRCLE } else { icons::WARNING }, &said, "");
                ui.add_space(8.0);
            }
        }
        egui::ScrollArea::vertical().id_salt(("scenarios page", library.part as u8)).auto_shrink([false, false]).show(ui, |ui| match library.part {
            Part::Situations => situations(ui, app, &mut library, &p),
            Part::Ready => all_trainings(ui, app, &mut library, &p),
            Part::Maps => maps(ui, &mut library, &p),
        });
    });
    let unkept = app.engine.as_ref().is_some_and(builder::is_changed);
    if library.wish.as_ref().is_some_and(|wish| unkept && !matches!(wish, Wish::Here)) && library.in_doubt.is_none() {
        library.in_doubt = library.wish.take();
    }
    new_scenario(context, app, &mut library);
    new_map(context, &mut library);
    ask_to_delete(context, &mut library);
    in_doubt(context, &mut library); // last: what it lets go is not asked about again
    app.library = library;
}

fn head(ui: &mut egui::Ui, app: &NativeApp, library: &mut Library, p: &Palette) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(kit::semibold("Сценарии", 28.0).color(p.text));
        ui.add_space(18.0);
        let count = |what: &str, many: usize| if many == 0 { what.to_owned() } else { format!("{what}  {many}") };
        let (situations, maps) = (count("Мои сценарии", library.all.len()), count("Тренировочные карты", library.maps.len()));
        kit::segmented(ui, "scenarios-part", &mut library.part, &[(Part::Ready, "Тренировки", None), (Part::Situations, &situations, None), (Part::Maps, &maps, None)]);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let is_built_here = app.engine.as_ref().is_some_and(|engine| engine.lessons.builder.open);
            match library.part {
                Part::Situations | Part::Ready => {
                    if kit::button(ui, Some(icons::PLUS), "Создать сценарий", true).clicked() {
                        library.new_one = Some(New { ground: crate::engine_training::DEFAULT.to_owned(), ..Default::default() });
                    }
                    if kit::button(ui, Some(icons::DOWNLOAD_SIMPLE), "Добавить файл", false).clicked() && library.chosen.is_none() {
                        library.chosen = Some(crate::animations::dialog::choose("Сценарий", "Сценарии", &format!("*.{};*.task.txt", scenario::ENDING)));
                    }
                }
                Part::Maps => {
                    if kit::button(ui, Some(icons::PLUS), "Создать карту", true).clicked() {
                        library.new_map = Some(New { ground: crate::engine_training::DEFAULT.to_owned(), ..Default::default() });
                    }
                }
            }
            if is_built_here && kit::button(ui, Some(icons::PENCIL_SIMPLE), "Вернуться к правке", false).clicked() {
                library.wish = Some(Wish::Here);
            }
            ui.add(egui::TextEdit::singleline(&mut library.search).hint_text("Поиск").desired_width(160.0));
        });
    });
}

const CARD: Vec2 = Vec2::new(330.0, 214.0);
/// Cards side by side, as many as there is room for.
fn grid(ui: &mut egui::Ui, count: usize, mut one: impl FnMut(&mut egui::Ui, usize)) {
    let gap = 12.0;
    let columns = (((ui.available_width() + gap) / (CARD.x + gap)) as usize).max(1);
    // as wide as the row lets them be
    let size = Vec2::new(((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).clamp(CARD.x.min(ui.available_width()), 460.0), CARD.y);
    for row in (0..count).collect::<Vec<_>>().chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for k in row {
                ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| one(ui, *k));
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}
fn empty(ui: &mut egui::Ui, p: &Palette, icon: &str, title: &str, text: &str) {
    ui.add_space((ui.available_height() * 0.25).max(20.0));
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(icon).size(44.0).color(p.text_tertiary));
        ui.label(kit::semibold(title, 18.0).color(p.text));
        ui.set_max_width(460.0);
        ui.label(RichText::new(text).size(13.5).color(p.text_secondary));
    });
}
pub fn ground_name(ground: &str) -> String {
    if trainings::is_the_arena(ground) {
        return "Арена тренировок".to_owned();
    }
    crate::engine_training::field(ground).map_or_else(|| ground.to_owned(), |field| field.name)
}
/// The frame of a card with its band of colour; what is inside comes below.
fn frame(ui: &mut egui::Ui, p: &Palette, ground: &str) -> (Rect, Rect) {
    // the same ground has the same colour everywhere
    tinted(ui, p, ground.bytes().fold(7u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into())) % 360)
}
fn tinted(ui: &mut egui::Ui, p: &Palette, hue: u32) -> (Rect, Rect) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), CARD.y), Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, 8.0, p.layer, egui::Stroke::new(1.0, p.stroke), egui::StrokeKind::Inside);
    let band = Rect::from_min_size(rect.min + Vec2::splat(1.0), Vec2::new(rect.width() - 2.0, 72.0));
    let color = |value: f32| Color32::from(egui::ecolor::Hsva::new(hue as f32 / 360.0, 0.42, value, 1.0));
    painter.rect_filled(band, egui::CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, kit::mix(p.layer, color(0.55), 0.55));
    (rect, band)
}

/// How often it was tried.
fn result(ui: &mut egui::Ui, p: &Palette, library: &Library, name: &str) {
    let score = library.scores.get(name).copied().unwrap_or_default();
    let told = match score {
        Score { tries: 0, .. } => "Ещё не проходили".to_owned(),
        Score { wins: 0, tries, .. } => format!("Попыток: {tries}, пока не решено"),
        Score { wins, tries, best, .. } => format!("Решено {wins} из {tries}{}", best.map_or(String::new(), |best| format!(", лучшее время {best:.1} с"))),
    };
    ui.label(RichText::new(told).size(12.0).color(if score.wins > 0 { p.success } else { p.text_tertiary }));
}
/// The hero chosen for this one, as the game's data calls him.
fn chosen(app: &NativeApp, library: &Library, id: &str, first: &str) -> String {
    let Some(unit) = library.heroes.get(id) else { return first.to_owned() };
    app.engine.as_ref().and_then(|engine| engine.tactics.hero_of(Some(unit)).cloned()).unwrap_or_else(|| unit.trim_start_matches("Hero").to_owned())
}
/// The four levels as buttons in a row, each with the medal it has; the chosen one is filled.
fn levels(ui: &mut egui::Ui, p: &Palette, library: &mut Library, one: &'static Training) {
    // the first level not done yet, till the user chooses
    let done = |library: &Library, level: usize| library.scores.get(&one.result_of(level)).copied().unwrap_or_default();
    let next = (0..4).find(|level| done(library, *level).wins == 0).unwrap_or(3);
    let now = library.levels.get(one.id).copied().unwrap_or(next);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = (ui.available_width() - 12.0) / 4.0;
        for (level, name) in super::fields::LEVELS.into_iter().enumerate() {
            let score = done(library, level);
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
            let is = level == now;
            let fill = if is { p.accent_soft } else if response.hovered() { p.control_hover } else { p.control };
            let painter = ui.painter();
            painter.rect(rect, 6.0, fill, egui::Stroke::new(1.0, if is { p.accent } else { p.stroke }), egui::StrokeKind::Inside);
            let color = match score.medal {
                3 => p.gold,
                2 => Color32::from_rgb(178, 188, 202),
                1 => Color32::from_rgb(190, 128, 82),
                _ => p.text_tertiary,
            };
            let text = if score.wins > 0 { p.text } else { p.text_secondary };
            let left = if score.wins > 0 {
                painter.text(rect.left_center() + Vec2::new(5.0, 0.0), Align2::LEFT_CENTER, icons::MEDAL, FontId::proportional(13.0), color);
                15.0
            } else {
                0.0
            };
            painter.text(rect.center() + Vec2::new(left / 2.0, 0.0), Align2::CENTER_CENTER, name, FontId::proportional(11.5), text);
            let told = match score {
                Score { tries: 0, .. } => "Ещё не проходили".to_owned(),
                Score { wins: 0, tries, .. } => format!("Попыток: {tries}, пока не решено"),
                Score { wins, tries, best, .. } => format!("Решено {wins} из {tries}{}", best.map_or(String::new(), |best| format!(", лучшее время {best:.1} с"))),
            };
            if response.on_hover_text(told).clicked() {
                library.levels.insert(one.id, level);
            }
        }
    });
}
fn hero_choice(ui: &mut egui::Ui, app: &NativeApp, library: &mut Library, id: &'static str, hero: &str, first: &[&str]) {
    egui::ComboBox::from_id_salt(("ready hero", id)).width(122.0).height(360.0).selected_text(hero_name(app, hero)).show_ui(ui, |ui| {
        let mut all: Vec<_> = crate::hero_catalog::heroes().collect();
        // those it is made for come first
        let is_first = |name: &str| first.iter().any(|one| hero_name(app, one) == name);
        all.sort_by(|a, b| is_first(&b.name).cmp(&is_first(&a.name)).then_with(|| a.name.cmp(&b.name)));
        let many = first.len();
        for (k, other) in all.into_iter().enumerate() {
            if k == many && many > 0 {
                ui.separator();
            }
            if ui.selectable_label(hero_name(app, hero) == other.name, &other.name).clicked() {
                library.heroes.insert(id, other.unit_type.clone());
            }
        }
    });
}
/// The trainings by role: what one plays is chosen above, every role has its part of the page.
fn all_trainings(ui: &mut egui::Ui, app: &mut NativeApp, library: &mut Library, p: &Palette) {
    let done = |library: &Library, role: Role| trainings::ALL.iter().filter(|one| one.role == role).fold((0, 0), |(done, all), one| (done + (0..4).filter(|level| library.scores.get(&one.result_of(*level)).is_some_and(|score| score.wins > 0)).count(), all + 4));
    let counts = trainings::ROLES.map(|role| done(library, role.0));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        let mut chip = |ui: &mut egui::Ui, role: Option<Role>, icon: &str, name: &str, count: String| {
            let is = library.role == role;
            let galley = ui.painter().layout_no_wrap(name.to_owned(), FontId::proportional(14.0), if is { p.on_accent } else { p.text });
            let small = ui.painter().layout_no_wrap(count, FontId::proportional(11.5), if is { p.on_accent } else { p.text_tertiary });
            let size = Vec2::new(galley.size().x + small.size().x + 52.0, 34.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let fill = if is { p.accent_fill } else if response.hovered() { p.control_hover } else { p.control };
            ui.painter().rect(rect, 17.0, fill, egui::Stroke::new(1.0, if is { p.accent } else { p.stroke }), egui::StrokeKind::Inside);
            ui.painter().text(rect.left_center() + Vec2::new(13.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(16.0), if is { p.on_accent } else { p.text_secondary });
            ui.painter().galley(Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley.clone(), p.text);
            ui.painter().galley(Pos2::new(rect.left() + 40.0 + galley.size().x, rect.center().y - small.size().y / 2.0), small, p.text_tertiary);
            if response.clicked() {
                library.role = role;
            }
        };
        chip(ui, None, icons::SQUARES_FOUR, "Все", String::new());
        for (role, icon, name, _) in trainings::ROLES {
            let (done, all) = counts[role as usize];
            chip(ui, Some(role), icon, name, format!("{done}/{all}"));
        }
    });
    ui.add_space(14.0);
    let needle = library.search.trim().to_lowercase();
    let mut is_any = false;
    for (role, icon, name, text) in trainings::ROLES {
        if library.role.is_some_and(|only| only != role) {
            continue;
        }
        let shown: Vec<&'static Training> = trainings::ALL.iter().filter(|one| one.role == role && (needle.is_empty() || format!("{} {} {name}", one.title, one.text).to_lowercase().contains(&needle))).collect();
        if shown.is_empty() {
            continue;
        }
        is_any = true;
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon).size(20.0).color(p.accent));
            ui.label(kit::semibold(name, 18.0).color(p.text));
            ui.label(RichText::new(text).size(13.0).color(p.text_secondary));
        });
        ui.add_space(4.0);
        grid(ui, shown.len(), |ui, k| training(ui, app, library, p, shown[k]));
        if role == Role::Maps {
            ready(ui, app, library, p);
        }
        ui.add_space(12.0);
    }
    if !is_any {
        empty(ui, p, icons::MAGNIFYING_GLASS, "Ничего не нашлось", "Попробуйте другое слово.");
    }
}
fn training(ui: &mut egui::Ui, app: &NativeApp, library: &mut Library, p: &Palette, one: &'static Training) {
    let hero = chosen(app, library, one.id, one.heroes[0]);
    let what = one.without_its_land(&hero, 3);
    let (icon, hue) = trainings::ROLES.iter().find(|role| role.0 == one.role).map_or(("", 0), |role| (role.1, role.0.hue()));
    let (rect, band) = tinted(ui, p, hue);
    ui.painter().with_clip_rect(band).text(band.center() + Vec2::new(0.0, 6.0), Align2::CENTER_CENTER, icon, FontId::proportional(74.0), Color32::from_white_alpha(16));
    faces(ui, app, &what, band, p);
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(band.left_bottom() + Vec2::new(12.0, 8.0), rect.max - Vec2::new(12.0, 10.0))));
    ui.painter().text(band.left_top() + Vec2::new(12.0, 9.0), Align2::LEFT_TOP, one.title, FontId::new(15.5, egui::FontFamily::Proportional), Color32::WHITE);
    let ui = &mut inner;
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.add(egui::Label::new(RichText::new(one.text).size(12.5).color(p.text)).wrap()).on_hover_text(one.tip);
    let in_room = app.engine.as_ref().is_some_and(crate::engine_room::is_in);
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let level = library.levels.get(one.id).copied().unwrap_or_else(|| (0..4).find(|level| library.scores.get(&one.result_of(*level)).is_none_or(|score| score.wins == 0)).unwrap_or(3));
            ui.add_enabled_ui(!in_room, |ui| if kit::button(ui, Some(icons::PLAY), "Играть", true).clicked() {
                library.wish = Some(Wish::Training(one, hero.clone(), level));
            }).response.on_disabled_hover_text("Сценарии проходят в одиночку: сначала выйдите из комнаты");
            hero_choice(ui, app, library, one.id, &hero, one.heroes);
            if kit::icon_button(ui, icons::PENCIL_SIMPLE, false, !in_room, "Сделать из неё свой сценарий", None).clicked() {
                library.wish = Some(Wish::Scenario(Box::new(one.scenario(&hero, level)), None, Purpose::Edit));
            }
        });
        ui.add_space(4.0);
        levels(ui, p, library, one);
    });
}
/// The older ones on the client's maps, with any hero.
fn ready(ui: &mut egui::Ui, app: &mut NativeApp, library: &mut Library, p: &Palette) {
    let needle = library.search.trim().to_lowercase();
    let shown: Vec<&Ready> = missions::READY.iter().filter(|one| needle.is_empty() || format!("{} {}", one.title, one.text).to_lowercase().contains(&needle)).collect();
    let in_room = app.engine.as_ref().is_some_and(crate::engine_room::is_in);
    grid(ui, shown.len(), |ui, k| {
        let one = shown[k];
        // the name in the game's data, as soon as the engine has told it
        let hero = chosen(app, library, one.id, one.hero);
        let what = one.scenario(&hero);
        let (rect, band) = frame(ui, p, &what.ground);
        faces(ui, app, &what, band, p);
        ui.painter().text(band.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, ground_name(&what.ground), FontId::proportional(12.0), Color32::from_white_alpha(215));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(band.left_bottom() + Vec2::new(12.0, 8.0), rect.max - Vec2::new(12.0, 10.0))));
        let ui = &mut inner;
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(egui::Label::new(kit::semibold(one.title, 15.5).color(p.text)).truncate());
        ui.add(egui::Label::new(RichText::new(one.text).size(12.5).color(p.text_secondary)).wrap());
        result(ui, p, library, one.id);
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_enabled_ui(!in_room, |ui| if kit::button(ui, Some(icons::PLAY), "Играть", true).clicked() {
                    library.wish = Some(Wish::Scenario(Box::new(what.clone()), Some(PathBuf::from(one.id)), Purpose::Play));
                }).response.on_disabled_hover_text("Сценарии проходят в одиночку: сначала выйдите из комнаты");
                egui::ComboBox::from_id_salt(("ready hero", k)).width(118.0).height(360.0).selected_text(hero_name(app, &hero)).show_ui(ui, |ui| {
                    let mut all: Vec<_> = crate::hero_catalog::heroes().collect();
                    all.sort_by(|a, b| a.name.cmp(&b.name));
                    for other in all {
                        if ui.selectable_label(hero_name(app, &hero) == other.name, &other.name).clicked() {
                            library.heroes.insert(one.id, other.unit_type.clone());
                        }
                    }
                });
                if kit::icon_button(ui, icons::PENCIL_SIMPLE, false, !in_room, "Сделать из неё свой сценарий", None).clicked() {
                    library.wish = Some(Wish::Scenario(Box::new(what.clone()), None, Purpose::Edit));
                }
            });
        });
    });
}
fn situations(ui: &mut egui::Ui, app: &mut NativeApp, library: &mut Library, p: &Palette) {
    let needle = library.search.trim().to_lowercase();
    let shown: Vec<Entry> = library.all.iter().filter(|one| needle.is_empty() || one.what.as_ref().is_ok_and(|what| format!("{} {} {}", what.title, what.note, ground_name(&what.ground)).to_lowercase().contains(&needle))).cloned().collect();
    if shown.is_empty() {
        let (title, text) = if library.all.is_empty() {
            ("Здесь будут ваши ситуации", "Расставьте героев на поле или возьмите момент из реплея, задайте цель, и игрок сможет проходить его сколько угодно раз.")
        } else {
            ("Ничего не нашлось", "Попробуйте другое слово.")
        };
        return empty(ui, p, icons::PUZZLE_PIECE, title, text);
    }
    let in_room = app.engine.as_ref().is_some_and(crate::engine_room::is_in);
    grid(ui, shown.len(), |ui, k| {
        let entry = &shown[k];
        let what = match &entry.what {
            Ok(what) => what,
            Err(why) => return broken(ui, p, library, &entry.file, why),
        };
        let (rect, band) = frame(ui, p, &what.ground);
        faces(ui, app, what, band, p);
        let name = ground_name(&what.ground);
        let name = if what.land.is_empty() { name } else { format!("{name}, своя карта") };
        ui.painter().text(band.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, name, FontId::proportional(12.0), Color32::from_white_alpha(215));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(band.left_bottom() + Vec2::new(12.0, 8.0), rect.max - Vec2::new(12.0, 10.0))));
        let ui = &mut inner;
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(egui::Label::new(kit::semibold(&what.title, 15.5).color(p.text)).truncate());
        let names: BTreeMap<u8, String> = what.who().into_iter().map(|(player, id)| (player, hero_name(app, &id))).collect();
        let mut goals: Vec<String> = what.goals.iter().map(|goal| tasks::goal_words(goal, what.seconds, |player| names.get(&player).cloned().unwrap_or_else(|| format!("игрок {player}")))).collect();
        if !what.missions.is_empty() {
            let titles: Vec<String> = (0..what.missions.len()).map(|k| tasks::mission_title(what, k)).collect();
            goals.insert(0, format!("Заданий: {} ({})", titles.len(), titles.join(", ")));
        }
        ui.add(egui::Label::new(RichText::new(goals.join(", ")).size(12.5).color(p.text_secondary)).truncate());
        result(ui, p, library, &entry.file.file_name().unwrap_or_default().to_string_lossy());
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let why = if in_room { Some("Сценарии проходят в одиночку: сначала выйдите из комнаты") } else { None };
                ui.add_enabled_ui(why.is_none(), |ui| {
                    if kit::button(ui, Some(icons::PLAY), "Играть", true).clicked() {
                        library.wish = Some(Wish::Scenario(Box::new(what.clone()), Some(entry.file.clone()), Purpose::Play));
                    }
                    if kit::button(ui, Some(icons::PENCIL_SIMPLE), "Править", false).clicked() {
                        library.wish = Some(Wish::Scenario(Box::new(what.clone()), Some(entry.file.clone()), Purpose::Edit));
                    }
                }).response.on_disabled_hover_text(why.unwrap_or_default());
                let menu = kit::icon_button(ui, icons::DOTS_THREE, false, true, "Ещё", None);
                egui::Popup::menu(&menu).width(230.0).show(|ui| {
                    if kit::menu_item(ui, icons::COPY, "Сделать копию", None, true).clicked() {
                        let copy = Scenario { title: format!("{} (копия)", what.title), ..what.clone() };
                        match scenario::keep(&copy, None) {
                            Ok(_) => library.looked_at = None,
                            Err(why) => library.say(why, false),
                        }
                    }
                    if kit::menu_item(ui, icons::FOLDER_OPEN, "Показать файл", None, true).clicked() {
                        crate::animations::show_in_folder(&entry.file);
                    }
                    if kit::menu_item(ui, icons::TRASH, "Удалить", None, true).clicked() {
                        library.to_delete = Some(entry.file.clone());
                    }
                });
            });
        });
    });
}
fn broken(ui: &mut egui::Ui, p: &Palette, library: &mut Library, file: &Path, why: &str) {
    let (rect, band) = frame(ui, p, "");
    ui.painter().text(band.center(), Align2::CENTER_CENTER, icons::WARNING, FontId::proportional(28.0), p.danger);
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(band.left_bottom() + Vec2::new(12.0, 8.0), rect.max - Vec2::new(12.0, 10.0))));
    inner.add(egui::Label::new(kit::semibold(file.file_name().unwrap_or_default().to_string_lossy(), 14.0).color(p.text)).truncate());
    inner.add(egui::Label::new(RichText::new(why).size(12.5).color(p.text_secondary)).wrap());
    if kit::button(&mut inner, Some(icons::TRASH), "Удалить", false).clicked() {
        library.to_delete = Some(file.to_owned());
    }
}
fn index_of(app: &NativeApp, id: &str) -> usize {
    // the names of the engine's data are the catalog's unit types, once the engine has told them
    let unit = app.engine.as_ref().and_then(|engine| engine.tactics.unit_of(id));
    match crate::hero_catalog::index_by_unit_type(&unit.unwrap_or_else(|| format!("Hero{id}"))) {
        0 => crate::hero_catalog::index_by_id(id),
        index => index,
    }
}
fn hero_name(app: &NativeApp, id: &str) -> String {
    crate::hero_catalog::hero(index_of(app, id)).map_or_else(|| id.to_owned(), |hero| hero.name.clone())
}
/// Who is there, the pupil's side on the left.
fn faces(ui: &egui::Ui, app: &NativeApp, what: &Scenario, band: Rect, p: &Palette) {
    let side = 30.0;
    let (own, others): (Vec<_>, Vec<_>) = what.who().into_iter().partition(|(player, _)| (*player <= 5) == (what.you <= 5));
    for (all, left) in [(own, true), (others, false)] {
        for (k, (player, id)) in all.iter().enumerate().take(5) {
            let x = 10.0 + k as f32 * (side - 4.0);
            let x = if left { band.left() + x } else { band.right() - x - side };
            let rect = Rect::from_min_size(Pos2::new(x, band.bottom() - side - 7.0), Vec2::splat(side));
            ui.painter().rect_filled(rect, 6.0, p.base);
            if let Some(face) = app.hero_portraits.get(index_of(app, id)).and_then(Option::as_ref) {
                egui::Image::new((face.id(), rect.size())).corner_radius(6).paint_at(ui, rect);
            }
            let line = if *player == what.you { p.gold } else { ui::team_color(p, *player <= 5) };
            ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(if *player == what.you { 2.5_f32 } else { 1.5 }, line), egui::StrokeKind::Inside);
        }
    }
}

fn maps(ui: &mut egui::Ui, library: &mut Library, p: &Palette) {
    let needle = library.search.trim().to_lowercase();
    let shown: Vec<_> = library.maps.iter().filter(|(_, name, ground)| needle.is_empty() || format!("{name} {}", ground_name(ground)).to_lowercase().contains(&needle)).cloned().collect();
    if shown.is_empty() {
        let (title, text) = if library.maps.is_empty() {
            ("Своих карт пока нет", "Создайте карту: рельеф, дороги, реки, постройки, лагеря наёмников. На ней можно тренироваться и делать сценарии.")
        } else {
            ("Ничего не нашлось", "Попробуйте другое слово.")
        };
        return empty(ui, p, icons::MAP_TRIFOLD, title, text);
    }
    grid(ui, shown.len(), |ui, k| {
        let (folder, name, ground) = &shown[k];
        let (rect, band) = frame(ui, p, ground);
        ui.painter().text(band.center(), Align2::CENTER_CENTER, icons::MAP_TRIFOLD, FontId::proportional(32.0), Color32::from_white_alpha(190));
        ui.painter().text(band.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, ground_name(ground), FontId::proportional(12.0), Color32::from_white_alpha(215));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(band.left_bottom() + Vec2::new(12.0, 8.0), rect.max - Vec2::new(12.0, 10.0))));
        let ui = &mut inner;
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(egui::Label::new(kit::semibold(name, 15.5).color(p.text)).truncate());
        let uses = library.all.iter().filter(|one| one.what.as_ref().is_ok_and(|what| what.land.get(PROJECT_FILE).and_then(|card| card["name"].as_str()) == Some(name))).count();
        ui.label(RichText::new(if uses == 0 { "Сценариев на ней ещё нет".to_owned() } else { format!("Сценариев на ней: {uses}") }).size(12.5).color(p.text_secondary));
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if kit::button(ui, Some(icons::PENCIL_RULER), "Править карту", true).clicked() {
                    library.wish = Some(Wish::Map(folder.clone()));
                }
                if kit::button(ui, Some(icons::PUZZLE_PIECE), "Сценарий", false).on_hover_text("Новый сценарий на этой карте").clicked() {
                    match builder::of_a_map(folder) {
                        Ok(draft) => library.wish = Some(Wish::Scenario(Box::new(draft), None, Purpose::Edit)),
                        Err(why) => library.say(why, false),
                    }
                }
                if kit::icon_button(ui, icons::FOLDER_OPEN, false, true, "Показать файлы", None).clicked() {
                    crate::animations::show_in_folder(folder);
                }
            });
        });
    });
}
/// The map's own card among its files (native/hots-map-project/src/file.rs).
const PROJECT_FILE: &str = "карта.json";

fn dialog(context: &egui::Context, id: &str, title: &str, inside: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    let mut stays = true;
    let frame = egui::Frame::popup(&context.style()).inner_margin(egui::Margin::same(20));
    let modal = egui::Modal::new(egui::Id::new(("scenarios", id))).frame(frame).show(context, |ui| {
        ui.set_width(520.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.label(kit::semibold(title, 20.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| stays = !kit::icon_button(ui, icons::X, false, true, "Закрыть", Some("Esc")).clicked());
        });
        stays &= inside(ui);
    });
    stays && !modal.should_close()
}
fn grounds(ui: &mut egui::Ui, id: &str, ground: &mut String) {
    egui::ComboBox::from_id_salt(("ground", id)).width(280.0).height(420.0).selected_text(ground_name(ground)).show_ui(ui, |ui| {
        for (title, all) in crate::engine_training::fields() {
            ui.label(RichText::new(title).size(12.0).color(kit::pal(ui).text_tertiary));
            for field in all {
                ui.selectable_value(ground, field.slug, field.name);
            }
        }
    });
}
/// Where a scenario may come from.
fn new_scenario(context: &egui::Context, app: &mut NativeApp, library: &mut Library) {
    let Some(mut new) = library.new_one.take() else { return };
    let engine = app.engine.as_ref().filter(|engine| engine.stage == Stage::Running);
    let recording = engine.is_some_and(|engine| engine.lessons.match_.recording);
    let here = engine.filter(|engine| !engine.lessons.match_.recording).and_then(field_of);
    let mut to_replays = false;
    let maps = library.maps.clone();
    let stays = dialog(context, "new", "Новый сценарий", |ui| {
        let p = kit::pal(ui);
        ui.label(RichText::new("С чего начать").size(13.5).color(p.text_secondary));
        let mut stays = true;
        kit::settings_card(ui, icons::TREE_STRUCTURE, "Арена тренировок", "Готовая арена, два героя и план из узлов: меняйте и дополняйте", |ui| {
            if kit::button(ui, None, "Начать", true).clicked() {
                library.wish = Some(Wish::Scenario(Box::new(trainings::blank()), None, Purpose::Edit));
                stays = false;
            }
        });
        kit::settings_card(ui, icons::MAP_TRIFOLD, "Другое поле", "Выберите карту и расставьте героев сами", |ui| {
            if kit::button(ui, None, "Начать", true).clicked() {
                let draft = Scenario { ground: new.ground.clone(), you: 1, ..Default::default() };
                library.wish = Some(Wish::Scenario(Box::new(draft), None, Purpose::Edit));
                stays = false;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(46.0);
            grounds(ui, "scenario", &mut new.ground);
        });
        if !maps.is_empty() {
            kit::settings_card(ui, icons::PENCIL_RULER, "Своя карта", "С рельефом, постройками и лагерями", |ui| {
                ui.menu_button("Выбрать", |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| for (folder, name, _) in &maps {
                        if kit::menu_item(ui, icons::MAP_TRIFOLD, name, None, true).clicked() {
                            match builder::of_a_map(folder) {
                                Ok(draft) => library.wish = Some(Wish::Scenario(Box::new(draft), None, Purpose::Edit)),
                                Err(why) => library.say(why, false),
                            }
                            stays = false;
                        }
                    });
                });
            });
        }
        let what = here.as_ref().map_or("Сейчас песочница не открыта".to_owned(), |ground| format!("Всё, что сейчас стоит на карте «{}»", ground_name(ground)));
        kit::settings_card(ui, icons::USERS_THREE, "То, что стоит на поле", &what, |ui| {
            ui.add_enabled_ui(here.is_some(), |ui| if kit::button(ui, None, "Взять", false).clicked() {
                library.wish = Some(Wish::Here);
                stays = false;
            });
        });
        let what = if recording { "Все герои и войска там, где стоит запись" } else { "Откройте запись и остановите её в нужный момент" };
        kit::settings_card(ui, icons::FILM_STRIP, "Момент из реплея", what, |ui| {
            if recording {
                if kit::button(ui, None, "Взять момент", false).clicked() {
                    library.wish = Some(Wish::Here);
                    stays = false;
                }
            } else if kit::button(ui, None, "Открыть реплей", false).clicked() {
                (to_replays, stays) = (true, false);
            }
        });
        stays
    });
    if to_replays {
        app.workspace = Workspace::Replay;
        app.replay_list_open = true;
    }
    library.new_one = stays.then_some(new);
}
fn new_map(context: &egui::Context, library: &mut Library) {
    let Some(mut new) = library.new_map.take() else { return };
    let stays = dialog(context, "new map", "Новая тренировочная карта", |ui| {
        ui.add(egui::TextEdit::singleline(&mut new.name).hint_text("Название карты").desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            ui.label("Основа");
            grounds(ui, "map", &mut new.ground);
        });
        let p = kit::pal(ui);
        ui.label(RichText::new("Откроется редактор: рельеф, земля, дороги и реки, постройки, декорации, лагеря.").size(12.5).color(p.text_secondary));
        let named = !new.name.trim().is_empty();
        let go = ui.add_enabled_ui(named, |ui| kit::button(ui, Some(icons::PENCIL_RULER), "Создать", true).clicked()).inner;
        if go {
            library.wish = Some(Wish::NewMap { ground: new.ground.clone(), name: new.name.trim().to_owned() });
        }
        !go
    });
    library.new_map = stays.then_some(new);
}
fn in_doubt(context: &egui::Context, library: &mut Library) {
    let Some(wish) = library.in_doubt.take() else { return };
    let (mut goes, mut back) = (false, false);
    let stays = dialog(context, "doubt", "Сценарий не сохранён", |ui| {
        ui.label("В редакторе остались несохранённые изменения. Если продолжить, они пропадут.");
        ui.horizontal(|ui| {
            back = kit::button(ui, Some(icons::PENCIL_SIMPLE), "Вернуться к правке", true).clicked();
            goes = kit::button(ui, None, "Продолжить без сохранения", false).clicked();
        });
        !goes && !back
    });
    if goes || back {
        library.wish = Some(if back { Wish::Here } else { wish });
    } else if stays {
        library.in_doubt = Some(wish);
    }
}
fn ask_to_delete(context: &egui::Context, library: &mut Library) {
    let Some(file) = library.to_delete.take() else { return };
    let title = library.all.iter().find(|one| one.file == file).and_then(|one| one.what.as_ref().ok()).map_or_else(|| file.file_name().unwrap_or_default().to_string_lossy().into_owned(), |what| what.title.clone());
    let mut sure = false;
    let stays = dialog(context, "delete", "Удалить сценарий?", |ui| {
        ui.label(format!("«{title}» будет удалён с этого компьютера. Вернуть его нельзя."));
        ui.horizontal(|ui| {
            sure = kit::button(ui, Some(icons::TRASH), "Удалить", true).clicked();
            !sure && !kit::button(ui, None, "Отмена", false).clicked()
        }).inner
    });
    if sure {
        match std::fs::remove_file(&file) {
            Ok(()) => library.looked_at = None,
            Err(why) => library.say(format!("Не удалось удалить: {why}"), false),
        }
    } else if stays {
        library.to_delete = Some(file);
    }
}

/// scenarios [part situations|maps | new | newmap NAME | close | begin GROUND | map NAME | create MAP | open MAP | here | take FILE]
pub fn automation(app: &mut NativeApp, line: &str) -> Result<(), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let library = &mut app.library;
    match words[..] {
        [] => app.workspace = Workspace::Scenarios,
        ["part", part] => library.part = match part { "maps" => Part::Maps, "ready" => Part::Ready, _ => Part::Situations },
        ["new"] => library.new_one = Some(New { ground: crate::engine_training::DEFAULT.to_owned(), ..Default::default() }),
        ["newmap", ref name @ ..] => library.new_map = Some(New { ground: crate::engine_training::DEFAULT.to_owned(), name: name.join(" ") }),
        ["close"] => (library.new_one, library.new_map) = (None, None),
        ["begin", ground] => library.wish = Some(Wish::Scenario(Box::new(Scenario { ground: ground.to_owned(), you: 1, ..Default::default() }), None, Purpose::Edit)),
        ["map", ref name @ ..] => {
            let name = name.join(" ");
            let found = Project::all_in(&maps_folder()).into_iter().find(|map| map.1 == name).ok_or("no such map")?;
            library.wish = Some(Wish::Scenario(Box::new(builder::of_a_map(&found.0)?), None, Purpose::Edit));
        }
        ["create", ref name @ ..] => library.wish = Some(Wish::NewMap { ground: crate::engine_training::DEFAULT.to_owned(), name: name.join(" ") }),
        ["open", ref name @ ..] => {
            let name = name.join(" ");
            library.wish = Some(Wish::Map(Project::all_in(&maps_folder()).into_iter().find(|map| map.1 == name).ok_or("no such map")?.0));
        }
        ["here"] => library.wish = Some(Wish::Here),
        ["take", ref file @ ..] => library.take_in(&[PathBuf::from(file.join(" "))]),
        _ => return Err(format!("scenarios {line}?")),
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
