//! The page "Анализ": what a match tells about its play (native/replay-analytics). A list of the replays, each gone through once on demand
//! (run.rs), and the report of one of them (report.rs, charts.rs): first the short answer, the rest behind tabs.
mod camps;
mod charts;
pub mod outside;
mod presses;
mod report;
pub mod run;

use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::engine_view::Stage;
use crate::replay_session::{ReplayEntry, ReplayList};
use crate::theme::Palette;
use crate::ui::{self, kit};
use crate::{hero_catalog, NativeApp, Workspace};
use egui_phosphor::regular as icons;
use hots_replay_card::Card;
use run::Run;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// No wider: longer lines are hard to read.
const WIDTH: f32 = 1180.0;
/// A moment is entered so long before it.
const BEFORE: u32 = 10 * 16;

#[derive(Default)]
pub struct Analysis {
    search: String,
    only_done: bool,
    run: Option<Run>,
    queue: VecDeque<ReplayEntry>,
    failed: HashMap<String, String>,
    /// Which reports there are, looked at now and then.
    done: HashMap<String, bool>,
    looked: Option<Instant>,
    open: Option<report::Open>,
    /// The matches whose ultimates are to be priced as well, by name.
    priced: std::collections::HashSet<String>,
    wish: Option<Wish>,
}
/// A moment of a replay to be shown by the engine, as soon as it can.
#[derive(Clone, Debug, PartialEq)]
struct Wish {
    replay: PathBuf,
    at: u32,
    place: Option<[f32; 2]>,
    /// Whom one plays from there on.
    player: Option<u8>,
    /// The laboratory of fights is to be opened there.
    lab: bool,
    asked: bool,
    /// The match was open already: when something else is opened after that, nobody waits for the moment any more.
    was_open: bool,
    sought: crate::engine_lessons::Sought,
}

/// How far the analysis of one match has come.
pub enum Progress {
    None,
    Waits,
    Goes(f32),
    Failed(String),
}
pub fn side_color(p: &Palette, side: u8) -> Color32 {
    match side {
        1 => p.team_blue,
        2 => p.team_red,
        _ => p.text_tertiary,
    }
}
pub fn side_name(side: u8) -> &'static str {
    match side {
        1 => "Синие",
        2 => "Красные",
        _ => "Обе стороны",
    }
}
/// The heroes' pictures by place.
#[derive(Default)]
pub struct Faces([(Option<(egui::TextureId, Vec2)>, String); 11]);
impl Faces {
    fn of(context: &egui::Context, app: &mut NativeApp, players: &[replay_analytics::report::Player]) -> Self {
        let mut faces = Self::default();
        for player in players {
            let index = hero_catalog::index_by_unit_type(&player.unit);
            let mut picture = app.hero_portraits.get(index).cloned().flatten();
            if picture.is_none() {
                // a hero the program's own list does not know yet: the installed game has the picture
                let key = player.unit.strip_prefix("Hero").unwrap_or(&player.unit).to_lowercase();
                picture = app.runtime_ui_assets.handle(context, &format!("Assets/Textures/storm_ui_glues_draft_portrait_{key}.dds"));
            }
            faces.0[usize::from(player.place).min(10)] = (picture.as_ref().map(|picture| (picture.id(), picture.size_vec2())), player.hero.chars().take(1).collect());
        }
        faces
    }
    pub fn round(&self, painter: &egui::Painter, place: u8, at: Pos2, radius: f32, ring: Color32) {
        let Some((picture, letter)) = self.0.get(usize::from(place)) else { return };
        painter.circle_filled(at, radius, kit::mix(ring, Color32::BLACK, 0.6)); // the portraits have no background of their own
        if let Some((texture, size)) = *picture {
            // the upper square of the portrait: the face
            let part = Vec2::new(1.0, (size.x / size.y).min(1.0));
            let mut mesh = egui::Mesh::with_texture(texture);
            let vertex = |by: Vec2| egui::epaint::Vertex { pos: at + by * radius, uv: Pos2::new((0.5 + by.x * 0.5) * part.x, (0.5 + by.y * 0.5) * part.y), color: Color32::WHITE };
            mesh.vertices.push(vertex(Vec2::ZERO));
            const PARTS: u32 = 32;
            for k in 0..PARTS {
                mesh.vertices.push(vertex(Vec2::angled(k as f32 / PARTS as f32 * std::f32::consts::TAU)));
                mesh.add_triangle(0, 1 + k, 1 + (k + 1) % PARTS);
            }
            painter.add(mesh);
        } else {
            painter.text(at, Align2::CENTER_CENTER, letter, FontId::proportional(radius), Color32::WHITE);
        }
        painter.circle_stroke(at, radius, Stroke::new(2.0, ring));
    }
}
/// A line of text that does not leave its place.
pub fn line(painter: &egui::Painter, rect: Rect, text: &str, font: FontId, color: Color32, align: Align2) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = painter.layout_job(job);
    let place = align.align_size_within_rect(galley.size(), rect);
    painter.galley(place.min, galley, color);
    place
}
/// The report knows the players by their heroes. The pages show the nick before the hero: the nicks are on the match's card.
fn nicks_into(players: &mut [replay_analytics::report::Player], card: &hots_replay_card::Card) {
    crate::theme::letters_of_nicks(card);
    for player in players {
        if let Some(nick) = card.player(player.place).filter(|known| !known.ai && !known.nick.is_empty()).map(|known| &known.nick) {
            player.hero = format!("{nick} · {}", player.hero);
        }
    }
}
/// The name of a replay's file as the game makes it: the day and the time, then the map.
fn called(name: &str) -> (String, String) {
    const MONTHS: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
    let known = || {
        let (day, rest) = name.split_once(' ')?;
        let (time, map) = rest.split_once(' ')?;
        let mut day = day.split('-');
        let (year, month, day) = (day.next()?, day.next()?.parse::<usize>().ok()?, day.next()?.parse::<u32>().ok()?);
        let mut time = time.split('.');
        let (hour, minute) = (time.next()?.parse::<u32>().ok()?, time.next()?);
        Some((map.to_owned(), format!("{day} {} {year}, {hour}:{minute}", MONTHS.get(month.checked_sub(1)?)?)))
    };
    known().unwrap_or_else(|| (name.to_owned(), String::new()))
}
fn length(loops: u32) -> String {
    format!("{}:{:02}", loops / 960, loops / 16 % 60)
}

impl Analysis {
    fn is_done(&mut self, name: &str) -> bool {
        if self.looked.is_none_or(|at| at.elapsed() > Duration::from_secs(5)) {
            self.done.clear();
            self.looked = Some(Instant::now());
        }
        *self.done.entry(name.to_owned()).or_insert_with(|| run::report_of(name).is_file())
    }
    fn ask(&mut self, entry: &ReplayEntry) {
        self.failed.remove(&entry.name);
        let is_there = self.run.as_ref().is_some_and(|run| run.name == entry.name) || self.queue.iter().any(|one| one.name == entry.name);
        if !is_there {
            self.queue.push_back(entry.clone());
        }
    }
    /// The same for the match the engine shows.
    pub fn ask_for(&mut self, path: &Path, loops: u32) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.ask(&ReplayEntry { path: path.to_string_lossy().into_owned(), name, build: crate::replay_passport::own_build(), loops, playable: true, card: None });
    }
    /// The match is played once more: of the first time only the report is left, and the prices need all of it.
    fn price(&mut self, name: &str, path: &Path) {
        let header = crate::replay_passport::schema().and_then(|schema| crate::replay_passport::header(path, &schema));
        match header {
            Ok(header) => {
                self.priced.insert(name.to_owned());
                self.ask(&ReplayEntry { path: path.to_string_lossy().into_owned(), name: name.to_owned(), build: header.build, loops: header.game_loops, playable: true, card: None });
            }
            Err(why) => {
                self.failed.insert(name.to_owned(), why);
            }
        }
    }
    pub fn progress(&self, name: &str) -> Progress {
        match &self.run {
            // the match is played first, what comes after takes seconds
            Some(run) if run.name == name => Progress::Goes(if run.is_judging() { 1.0 } else { run.at() as f32 / run.loops.max(1) as f32 }),
            _ if self.queue.iter().any(|one| one.name == name) => Progress::Waits,
            _ => self.failed.get(name).map_or(Progress::None, |why| Progress::Failed(why.clone())),
        }
    }
    fn look_into(&mut self, name: &str, path: &Path) {
        match report::Open::read(name, path) {
            Ok(mut open) => {
                // without the replay the report stays with the heroes' names
                if let Ok(card) = hots_replay_card::card(path) {
                    nicks_into(&mut open.report.players, &card);
                }
                self.open = Some(open);
            }
            Err(why) => {
                self.failed.insert(name.to_owned(), why);
            }
        }
    }
    /// One match after another: each takes gigabytes and a processor's core.
    fn work(&mut self, context: &egui::Context) {
        if let Some(ended) = self.run.as_ref().and_then(Run::ended) {
            if let Some(run) = self.run.take() {
                match ended {
                    Ok(()) => {
                        self.done.insert(run.name.clone(), true);
                        if self.open.as_ref().is_some_and(|open| open.name == run.name) {
                            let tab = self.open.take().map(|open| open.tab);
                            self.look_into(&run.name, &run.path);
                            if let (Some(open), Some(tab)) = (&mut self.open, tab) {
                                open.tab = tab;
                            }
                        }
                        // whoever waits for it on this page sees it at once
                        if self.queue.is_empty() && self.open.is_none() {
                            self.look_into(&run.name, &run.path);
                        }
                    }
                    Err(why) => {
                        self.failed.insert(run.name.clone(), why);
                    }
                }
            }
        }
        if self.run.is_none() {
            if let Some(next) = self.queue.pop_front() {
                let context = context.clone();
                let prices = self.priced.remove(&next.name);
                self.run = Some(Run::start(Path::new(&next.path), next.build, next.loops, prices, move || context.request_repaint()));
            }
        }
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "running": self.run.as_ref().map(|run| [run.at(), run.loops]), "queue": self.queue.len(), "failed": self.failed.values().collect::<Vec<_>>(),
            "open": self.open.as_ref().map(report::Open::told), "wish": self.wish.as_ref().map(|wish| (wish.at, wish.asked)),
        })
    }
}

/// Every picture, whatever page is shown.
pub fn go_on(context: &egui::Context, app: &mut NativeApp) {
    app.analysis.work(context);
    if app.analysis.wish.is_none() {
        app.analysis.wish = handed_over();
    }
    show_the_moment(app);
    if app.analysis.wish.is_some() {
        context.request_repaint_after(Duration::from_millis(100));
    }
}
/// The replay may be of another version, then the program begins anew (engine_ui::begin_anew): the wish goes with it.
const MOMENT: &str = "TANK_FIELD_MOMENT";
/// Among its words: with the laboratory of fights.
const LAB: &str = "lab";
fn handed_over() -> Option<Wish> {
    static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if TAKEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let words = std::env::var(MOMENT).ok()?;
    std::env::remove_var(MOMENT);
    let replay = PathBuf::from(std::env::var_os("TANK_FIELD_OPEN")?);
    let numbers: Vec<f32> = words.split(' ').filter_map(|word| word.parse().ok()).collect();
    let [at, player, rest @ ..] = &numbers[..] else { return None };
    let place = if let [x, y] = rest { Some([*x, *y]) } else { None };
    Some(Wish { replay, at: *at as u32, place, player: (*player > 0.0).then_some(*player as u8), lab: words.split(' ').any(|word| word == LAB), asked: true, was_open: false, sought: Default::default() })
}
fn show_the_moment(app: &mut NativeApp) {
    let Some(mut wish) = app.analysis.wish.take() else { return };
    if app.engine_error.is_some() {
        return; // the engine's page says why
    }
    let Some(engine) = &mut app.engine else {
        app.analysis.wish = Some(wish);
        return;
    };
    if engine.has_failed().is_some() {
        return;
    }
    let is_open = engine.stage == Stage::Running && engine.lessons.match_.recording && engine.lessons.match_.replay == wish.replay;
    let is_coming = matches!(engine.stage, Stage::Starting | Stage::Opening(_)) || engine.is_preparing();
    if wish.was_open && !is_open && !is_coming {
        return;
    }
    wish.was_open |= is_open;
    if !is_open && !is_coming && !wish.asked {
        let mut words = format!("{} {}", wish.at, wish.player.unwrap_or(0));
        if let Some([x, y]) = wish.place {
            words += &format!(" {x} {y}");
        }
        if wish.lab {
            words += &format!(" {LAB}");
        }
        std::env::set_var(MOMENT, words);
        app.workspace = Workspace::Replay;
        crate::engine_ui::open(app, &wish.replay);
        if !app.leaves {
            std::env::remove_var(MOMENT);
        }
        wish.asked = true;
    } else if is_open {
        app.workspace = Workspace::Replay;
        if crate::engine_lessons::show_moment(engine, wish.at, wish.place, wish.player, &mut wish.sought) {
            if wish.lab {
                crate::engine_lab::opens_the_carry(engine);
            }
            return;
        }
    }
    app.analysis.wish = Some(wish);
}

pub fn page(context: &egui::Context, app: &mut NativeApp) {
    let p = ui::palette_of(app);
    let mut analysis = std::mem::take(&mut app.analysis);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(p.base).inner_margin(egui::Margin { left: 18, right: 18, top: 6, bottom: 10 })).show(context, |ui| {
        let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
        let inside = Rect::from_min_max(ui.max_rect().min + Vec2::new(side, 0.0), ui.max_rect().max - Vec2::new(side, 0.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside));
        if let Some(mut open) = analysis.open.take() {
            let faces = Faces::of(context, app, &open.report.players);
            let goes = analysis.run.as_ref().filter(|run| run.name == open.name && run.prices).map(|run| match (run.done(), run.waits()) {
                (_, Some(waits)) => (0.5, waits),
                (Some((k, many, _)), _) if many > 0 => (0.5 + 0.5 * k as f32 / many as f32, format!("Посчитано ульт: {k} из {many}")),
                _ if run.is_judging() => (0.5, "Матч сыгран, движок возвращается к первой ульте".to_owned()),
                _ => (0.5 * run.at() as f32 / run.loops.max(1) as f32, "Движок играет матч".to_owned()),
            });
            let waits = analysis.queue.iter().any(|one| one.name == open.name).then(|| (0.0, "Ждёт своей очереди".to_owned()));
            let said = report::show(&mut ui, &mut open, &faces, &p, goes.or(waits));
            if let Some(why) = analysis.failed.get(&open.name) {
                ui.label(RichText::new(format!("{}  {why}", icons::WARNING)).size(12.5).color(p.warning));
            }
            match said {
                report::Said::Back => {}
                report::Said::Nothing => analysis.open = Some(open),
                report::Said::Price => {
                    analysis.price(&open.name, &open.path);
                    analysis.open = Some(open);
                }
                report::Said::Lab { at, place } => {
                    analysis.wish = Some(Wish { replay: open.path.clone(), at: at.saturating_sub(BEFORE / 2).max(1), place, player: None, lab: true, asked: false, was_open: false, sought: Default::default() });
                    analysis.open = Some(open);
                }
                report::Said::Show { at, place, player } => {
                    analysis.wish = Some(Wish { replay: open.path.clone(), at: at.saturating_sub(BEFORE).max(1), place, player, lab: false, asked: false, was_open: false, sought: Default::default() });
                    analysis.open = Some(open);
                }
            }
        } else {
            list(&mut ui, app, &mut analysis, &p);
        }
    });
    app.analysis = analysis;
}

fn list(ui: &mut egui::Ui, app: &mut NativeApp, analysis: &mut Analysis, p: &Palette) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(kit::semibold("Анализ", 28.0).color(p.text));
        ui.add_space(18.0);
        kit::segmented(ui, "analysis-which", &mut analysis.only_done, &[(false, "Все реплеи", None), (true, "Разобранные", None)]);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(12.0 - ui.spacing().item_spacing.x); // as far as the rows go
            ui.add(egui::TextEdit::singleline(&mut analysis.search).hint_text("Карта, дата или ник").desired_width(200.0).margin(Vec2::new(10.0, 7.0)));
        });
    });
    ui.add_space(4.0);
    ui.label(RichText::new("Матч считается один раз, в фоне: от трети до половины его длительности. Потом разбор открывается сразу.").size(13.0).color(p.text_secondary));
    ui.add_space(12.0);
    let replays = app.replays.get_or_insert_with(ReplayList::read);
    if let Some(why) = &replays.error {
        kit::info_bar(ui, p.danger, icons::WARNING, "Список реплеев не прочитан", why);
        ui.add_space(8.0);
    }
    let needle = analysis.search.trim().to_lowercase();
    let mut shown = Vec::new();
    for entry in &replays.entries {
        let done = analysis.is_done(&entry.name);
        let (map, date) = called(&entry.name);
        let is_found = needle.is_empty() || format!("{map} {date} {}", entry.name).to_lowercase().contains(&needle) || entry.card.as_ref().is_some_and(|card| has_player(card, &needle));
        if is_found && (done || entry.playable && !analysis.only_done) {
            shown.push((entry.clone(), map, date, done));
        }
    }
    if shown.is_empty() {
        let text = if replays.is_reading() {
            "Читаю список…"
        } else if analysis.only_done && needle.is_empty() {
            "Разобранных матчей ещё нет. Откройте «Все реплеи» и нажмите «Разобрать»."
        } else if !needle.is_empty() {
            "Ничего не нашлось. Попробуйте другое слово."
        } else {
            "Нет реплеев версии, которую знает программа. Они появляются здесь после матчей сами."
        };
        ui.add_space(ui.available_height() * 0.25);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(icons::CHART_LINE).size(44.0).color(p.text_tertiary));
            ui.add_space(6.0);
            ui.label(RichText::new(text).size(14.0).color(p.text_secondary));
        });
        return;
    }
    const ROW: f32 = 60.0;
    let wide = ui.available_width() - 12.0; // the bar has its own place
    // the one that is being gone through stands above all others, wherever the list is
    if let Some(run) = &analysis.run {
        let (map, date) = called(&run.name);
        let card = replays.card(&run.path).cloned();
        let entry = ReplayEntry { path: run.path.to_string_lossy().into_owned(), name: run.name.clone(), build: 0, loops: run.loops, playable: true, card };
        shown.retain(|one| one.0.name != entry.name);
        row(ui, analysis, &entry, &map, &date, false, Vec2::new(wide, ROW), p);
        ui.add_space(8.0);
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, shown.len(), |ui, rows| {
        for (entry, map, date, done) in &shown[rows] {
            row(ui, analysis, entry, map, date, *done, Vec2::new(wide, ROW), p);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn row(ui: &mut egui::Ui, analysis: &mut Analysis, entry: &ReplayEntry, map: &str, date: &str, done: bool, size: Vec2, p: &Palette) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(size.x, size.y - ui.spacing().item_spacing.y.min(8.0)), if done { Sense::click() } else { Sense::hover() });
    let hovered = done && response.contains_pointer();
    ui.painter().rect(rect, 8.0, if hovered { p.layer_raised } else { p.layer }, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
    let inner = rect.shrink2(Vec2::new(16.0, 8.0));
    let words = Rect::from_min_max(inner.min, Pos2::new(inner.left() + 300.0, inner.bottom()));
    line(ui.painter(), Rect::from_min_max(words.min, Pos2::new(words.right(), words.center().y + 1.0)), map, FontId::new(15.0, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
    line(ui.painter(), Rect::from_min_max(Pos2::new(words.left(), words.center().y + 1.0), words.max), &format!("{date}  ·  {}", length(entry.loops)), FontId::proportional(12.5), p.text_secondary, Align2::LEFT_CENTER);
    let running = analysis.run.as_ref().filter(|run| run.name == entry.name).map(|run| (run.at(), run.loops.max(1), run.is_judging(), run.begun.elapsed().as_secs_f32()));
    // the nicks between the map and the buttons, when nothing else needs the place
    let mut after = words.right();
    let busy = running.is_some() || analysis.failed.contains_key(&entry.name) || analysis.queue.iter().any(|one| one.name == entry.name);
    let room = inner.right() - words.right() - 16.0 - 218.0;
    if let Some(card) = entry.card.as_deref().filter(|_| !busy && room >= 160.0) {
        let place = Rect::from_min_max(Pos2::new(words.right() + 16.0, inner.top()), Pos2::new(words.right() + 16.0 + room, inner.bottom()));
        nicks(ui, card, place, p);
        after = place.right();
    }
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(after + 16.0, inner.top()), inner.max)).layout(Layout::right_to_left(Align::Center)));
    let ui = &mut right;
    ui.spacing_mut().item_spacing.x = 12.0;
    if let Some((at, loops, judging, took)) = running {
        if kit::icon_button(ui, icons::X, false, true, "Остановить", None).clicked() {
            analysis.run = None;
            return;
        }
        let share = at as f32 / loops as f32;
        let text = if judging {
            "Считаю показатели…".to_owned()
        } else if at < 160 {
            "Загружаю карту…".to_owned()
        } else {
            let left = took * (1.0 - share).max(0.0) / share;
            let left = if left < 60.0 { "меньше минуты".to_owned() } else { format!("около {:.0} мин", (left / 60.0).ceil()) };
            format!("{:.0} %, осталось {left}", 100.0 * share.min(1.0))
        };
        let (bar, _) = ui.allocate_exact_size(Vec2::new(180.0, 6.0), Sense::hover());
        ui.painter().rect_filled(bar, 3.0, p.control_hover);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * share.clamp(0.02, 1.0), bar.height())), 3.0, p.accent);
        ui.label(RichText::new(text).size(13.0).color(p.text_secondary));
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        return;
    }
    if let Some(k) = analysis.queue.iter().position(|one| one.name == entry.name) {
        if kit::icon_button(ui, icons::X, false, true, "Убрать из очереди", None).clicked() {
            analysis.queue.remove(k);
        }
        ui.label(RichText::new("В очереди").size(13.0).color(p.text_secondary));
        return;
    }
    if done {
        if kit::icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, false, true, "Разобрать заново", None).clicked() {
            analysis.ask(entry);
            return;
        }
        ui.label(RichText::new(icons::CARET_RIGHT).size(15.0).color(if hovered { p.text } else { p.text_tertiary }));
        ui.label(RichText::new("Открыть разбор").size(13.5).color(if hovered { p.text } else { p.text_secondary }));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            analysis.look_into(&entry.name, Path::new(&entry.path));
        }
    } else if kit::button(ui, Some(icons::CHART_LINE), "Разобрать", false).clicked() {
        analysis.ask(entry);
    }
    if let Some(why) = analysis.failed.get(&entry.name) {
        let text = ui.add(egui::Label::new(RichText::new(format!("{}  {why}", icons::WARNING)).size(12.5).color(p.warning)).truncate());
        text.on_hover_text(why);
    }
}

/// Is one of the players of the match called so (a part of the nick or of the BattleTag)? `needle` is in small letters.
fn has_player(card: &Card, needle: &str) -> bool {
    card.players.iter().filter(|player| !player.ai).any(|player| player.battle_tag.as_deref().unwrap_or(&player.nick).to_lowercase().contains(needle))
}

/// The two sides of a match by their nicks, one line each; the winners have the cup. Who played whom is told under the pointer.
fn nicks(ui: &mut egui::Ui, card: &Card, place: Rect, p: &Palette) {
    let half = place.height() / 2.0;
    for side in 0..2u8 {
        let top = place.top() + half * f32::from(side);
        let row = Rect::from_min_max(Pos2::new(place.left(), top), Pos2::new(place.right(), top + half));
        if card.winner == Some(side) {
            line(ui.painter(), Rect::from_min_size(row.min, Vec2::new(16.0, half)), icons::TROPHY, FontId::proportional(12.0), p.gold, Align2::LEFT_CENTER);
        }
        let names: Vec<&str> = card.players.iter().filter(|player| player.side == side).map(|player| if player.ai { "ИИ" } else { player.nick.as_str() }).collect();
        let color = if side == 0 { p.team_blue } else { p.team_red };
        line(ui.painter(), Rect::from_min_max(row.min + Vec2::new(18.0, 0.0), row.max), &names.join(",  "), FontId::proportional(12.5), color, Align2::LEFT_CENTER);
    }
    ui.interact(place, ui.id().with("replay nicks"), Sense::hover()).on_hover_ui(|ui| {
        for side in 0..2u8 {
            for player in card.players.iter().filter(|player| player.side == side) {
                let who = if player.ai { "ИИ" } else { player.battle_tag.as_deref().unwrap_or(&player.nick) };
                ui.label(RichText::new(format!("{who}  ·  {}", player.hero)).size(12.5).color(if side == 0 { p.team_blue } else { p.team_red }));
            }
            ui.add_space(4.0);
        }
    });
}

/// Lines of the automation: `analysis run|open PART OF A NAME`, `analysis tab|hero|part|choose|side ...`, `analysis show|play`.
pub fn automation(app: &mut NativeApp, words: &str) -> Result<(), String> {
    app.workspace = Workspace::Analysis;
    let (what, rest) = words.trim().split_once(' ').unwrap_or((words.trim(), ""));
    let rest = rest.trim();
    let entry = |app: &NativeApp| app.replays.as_ref().and_then(|list| list.entries.iter().find(|entry| entry.name.contains(rest))).cloned().ok_or_else(|| format!("no replay called {rest}"));
    match what {
        "" => Ok(()),
        "run" => {
            let entry = entry(app)?;
            app.analysis.ask(&entry);
            Ok(())
        }
        "stop" => {
            app.analysis.run = None;
            app.analysis.queue.clear();
            Ok(())
        }
        "done" => {
            app.analysis.only_done = rest != "off";
            Ok(())
        }
        "open" => {
            let entry = entry(app)?;
            app.analysis.look_into(&entry.name, Path::new(&entry.path));
            app.analysis.failed.get(&entry.name).map_or(Ok(()), |why| Err(why.clone()))
        }
        "price" => {
            let entry = entry(app)?;
            app.analysis.price(&entry.name, Path::new(&entry.path));
            Ok(())
        }
        "close" => {
            app.analysis.open = None;
            Ok(())
        }
        "show" | "play" | "lab" => {
            let open = app.analysis.open.as_ref().ok_or("no report is open")?;
            let (at, place) = open.chosen_moment().ok_or("no moment is chosen")?;
            let player = (what == "play").then(|| rest.parse().unwrap_or(1));
            app.analysis.wish = Some(Wish { replay: open.path.clone(), at: at.saturating_sub(BEFORE).max(1), place, player, lab: what == "lab", asked: false, was_open: false, sought: Default::default() });
            Ok(())
        }
        _ => app.analysis.open.as_mut().ok_or("no report is open")?.automation(what, rest),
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
