//! Where a scenario is made: the match stands still, heroes and units are placed in it with the sandbox's own means, and this panel says what is
//! to be done with them. What stands there is what the scenario begins with (`Arena` of play/live.rs), so a try and its way back change nothing.
use super::chance::Other;
use super::checks::{self, Gap, Where};
use super::course::{in_turn, with_file};
use super::fields::{self, small, Ground, Hero, Nobody, Owner, Piece, Spot, Told, With, NOWHERE};
use super::guide;
use super::hints;
use super::missions;
use super::plan_view;
use super::scenario::{self, Does, Goal, Leader, Mission, Scenario, Step, When, MOST_MISSIONS};
use super::tasks::{self, Purpose};
use super::{now, runs};
use crate::egui::{self, Align, Color32, Layout, Pos2, Rect, RichText, Vec2};
use crate::engine_keys;
use crate::engine_ui;
use crate::engine_view::{field_of, Engine, Stage};
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_map_project::{story, Angle, At, Fixed, Shot};
use hots_play::play::live::Command;
use hots_play::play::surface::look::{Answer, Ask};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What is done as soon as the engine has said what stands there.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Keep,
    Try,
}
#[derive(Default)]
pub struct Builder {
    pub open: bool,
    /// 0 the heroes, 1 the missions, 2 the goals of the whole, 3 its events, 4 the plan, 5 the rules. The window shows 1 to 3 as one: what is seldom
    /// needed beside a plan.
    pub tab: usize,
    /// The mission that is open: a spot is its own then.
    part: Option<usize>,
    /// The scene that is shown now, and since when.
    film: Option<(Vec<Shot>, Instant)>,
    pub draft: Scenario,
    pub file: Option<PathBuf>,
    spot: Option<Spot>,
    /// Shown on the ground now: the draft's zones and places, with their words, and its ways.
    shown: Ground,
    view: plan_view::View,
    /// So many loops the match has to go on, although it stands: what was put there comes only then.
    ahead: u32,
    /// The draft as it was kept last.
    kept: Option<Scenario>,
    said: Option<(String, bool, Instant)>,
    animations: Option<(Instant, Vec<String>)>,
    told: Told,
    search: String,
    waits: bool,
    /// What is still missing, as it was looked at last.
    gaps: Vec<Gap>,
    /// Its section was turned to: a scenario made of a match's moment begins in the section of the replays.
    turned_to: bool,
}
impl Builder {
    pub fn is_filming(&self) -> bool {
        self.open && self.film.is_some()
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "open": self.open, "tab": self.tab, "draft": self.draft, "file": self.file, "said": self.said.as_ref().map(|said| &said.0), "spot": format!("{:?}", self.spot), "waits": self.waits, "part": self.part, "view": self.view.report(), "lacks": self.draft.lacks_to_play(), "gaps": self.gaps.iter().map(|gap| (&gap.words, gap.may)).collect::<Vec<_>>(), "film": self.film.is_some() })
    }
    /// The goals and events of the open mission stand in the draft's own place while `inside` works at them.
    fn in_the_part<R>(&mut self, inside: impl FnOnce(&mut Self) -> R) -> R {
        let part = self.part.filter(|k| self.tab == MISSIONS && *k < self.draft.missions.len());
        let swap = |draft: &mut Scenario| if let Some(k) = part {
            let mission = &mut draft.missions[k];
            std::mem::swap(&mut draft.goals, &mut mission.goals);
            std::mem::swap(&mut draft.steps, &mut mission.steps);
            std::mem::swap(&mut draft.seconds, &mut mission.seconds);
        };
        swap(&mut self.draft);
        let done = inside(self);
        swap(&mut self.draft);
        done
    }
    fn say(&mut self, what: impl Into<String>, good: bool) {
        self.said = Some((what.into(), good, Instant::now()));
    }
}

const HEROES: usize = 0;
const MISSIONS: usize = 1;
const GOALS: usize = 2;
const STEPS: usize = 3;
const PLAN: usize = 4;
const RULES: usize = 5;
/// The scene the builder shows (engine_camera.rs).
pub fn filmed(engine: &mut Engine) -> Option<hots_play::play::surface::camera::View> {
    let (shots, since) = engine.lessons.builder.film.as_ref()?;
    match story::seen_at(shots, since.elapsed().as_secs_f64()) {
        Some((_, seen)) => Some(tasks::view_of(engine, seen)),
        None => {
            end_the_film(engine);
            None
        }
    }
}
fn end_the_film(engine: &mut Engine) {
    engine.lessons.builder.film = None;
    let you = engine.lessons.builder.draft.you;
    tasks::end_the_scene(engine, you);
}
/// The camera as it stands now, as a shot.
fn shot_of_now(engine: &Engine) -> Shot {
    let view = engine.shared.talk.cameras().shown.view();
    let angle = |turn: f32| Angle::of(f64::from(turn).to_degrees());
    Shot { at: At::of(view.at[0].into(), view.at[1].into()), turn: angle(view.yaw), steep: angle(view.pitch), distance: Fixed::of(view.distance.into()), lens: angle(view.fov), ..Shot::default() }
}
/// The builder goes on with this one, whose units stand there.
pub fn take(engine: &mut Engine, draft: Scenario, file: Option<PathBuf>) {
    let (tab, part) = (engine.lessons.builder.tab, engine.lessons.builder.part.filter(|k| *k < draft.missions.len()));
    engine.lessons.marks.draw(&draft.marks);
    let kept = engine.lessons.builder.kept.take().filter(|_| engine.lessons.builder.file == file && file.is_some());
    let kept = kept.or_else(|| file.is_some().then(|| draft.clone()));
    engine.lessons.builder = Builder { open: true, tab, part, draft, file, kept, ..Default::default() };
}
/// A new scenario of what stands on the open map, or of a moment of the open recording.
pub fn open(engine: &mut Engine) {
    if engine.lessons.builder.open || engine.lessons.tasks.is_on() {
        return;
    }
    if crate::engine_room::is_in(engine) {
        return refuse(engine, "Сценарии создаются в одиночку: сначала выйдите из комнаты");
    }
    if engine.lessons.match_.recording {
        return of_the_moment(engine);
    }
    // the map editor's own map: from its files, so that the scenario does not hang on them
    if let Some(folder) = crate::map_editor::folder_of(engine) {
        return match of_a_map(&folder) {
            Ok(draft) => tasks::start(engine, draft, None, Purpose::Edit),
            Err(why) => refuse(engine, why),
        };
    }
    let Some(ground) = field_of(engine) else { return refuse(engine, "Сначала откройте карту") };
    let you = engine.tactics.unit.and_then(|(tag, _)| runs::heroes(engine).into_iter().find(|hero| hero.0 == tag)).map_or(1, |hero| hero.1);
    let sand = &engine.box_of_sand;
    let by_ai = (1..=10u8).filter(|player| *player != you && sand.led_by_ai[usize::from(*player)]);
    let leaders = by_ai.map(|player| Leader { player, difficulty: sand.difficulty.max(7) }).collect();
    in_turn(engine, Command::Pause);
    let draft = Scenario { ground, you, leaders, marks: engine.lessons.marks.drawn(), ..Default::default() };
    take(engine, draft, None);
}
/// A scenario on one of the user's own maps: its files go with it.
pub fn of_a_map(folder: &std::path::Path) -> Result<Scenario, String> {
    let project = hots_map_project::Project::open(folder).map_err(|why| why.to_string())?;
    let draft = Scenario { ground: project.ground.clone(), you: 1, land: scenario::land_of(folder), place: tasks::placement_of(&project), ..Default::default() };
    let you = draft.heroes().0.into_iter().min().unwrap_or(1);
    Ok(Scenario { you, ..draft })
}
/// All of the recording's moment stands on the same map again, and can be changed there.
fn of_the_moment(engine: &mut Engine) {
    let title = engine.map_title().unwrap_or_default();
    let Some(ground) = scenario::ground_called(&title) else {
        return refuse(engine, format!("Карты «{title}» нет среди карт песочницы"));
    };
    let led = engine.tactics.unit.and_then(|(tag, _)| runs::heroes(engine).into_iter().find(|hero| hero.0 == tag)).map(|hero| hero.1);
    let marks = engine.lessons.marks.drawn();
    engine.lessons.builder.waits = true;
    in_turn(engine, Command::Pause);
    with_file(engine, |file| Command::Arena { save: true, file }, move |engine, text| {
        engine.lessons.builder.waits = false;
        let draft = Scenario { ground, you: led.unwrap_or(1), place: placed(&text), marks, ..Default::default() };
        let heroes = draft.heroes().0;
        if heroes.is_empty() {
            return refuse(engine, "В этот момент на поле никого нет");
        }
        let you = if heroes.contains(&draft.you) { draft.you } else { heroes[0] };
        let leaders = heroes.iter().filter(|player| **player != you).map(|player| Leader { player: *player, difficulty: 12 }).collect();
        tasks::start(engine, Scenario { you, leaders, ..draft }, None, Purpose::Edit);
    });
}
fn placed(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_owned).collect()
}
fn refuse(engine: &mut Engine, why: impl Into<String>) {
    let why = why.into();
    engine.lessons.builder.say(why.clone(), false);
    engine.refused = Some((why, Instant::now()));
}

pub fn keep(engine: &mut Engine) {
    finish(engine, Then::Keep);
}
pub fn try_it(engine: &mut Engine) {
    finish(engine, Then::Try);
}
fn finish(engine: &mut Engine, then: Then) {
    let builder = &mut engine.lessons.builder;
    if !builder.open || builder.waits {
        return;
    }
    let lacks = if then == Then::Keep { builder.draft.lacks() } else { builder.draft.lacks_to_play() };
    if let Some(why) = lacks {
        return builder.say(why, false);
    }
    if field_of(engine).as_deref() != Some(engine.lessons.builder.draft.ground.as_str()) || engine.lessons.tasks.shape != engine.lessons.builder.draft.shape() {
        return refuse(engine, "Открыта другая карта, а не та, на которой делался сценарий");
    }
    engine.lessons.builder.waits = true;
    with_file(engine, |file| Command::Arena { save: true, file }, move |engine, text| {
        let marks = engine.lessons.marks.drawn();
        let builder = &mut engine.lessons.builder;
        builder.waits = false;
        (builder.draft.place, builder.draft.marks) = (placed(&text), marks);
        let heroes = builder.draft.heroes().0;
        if !heroes.contains(&builder.draft.you) {
            return builder.say("Поставьте героя, за которого играет игрок", false);
        }
        builder.draft.leaders.retain(|led| heroes.contains(&led.player));
        builder.draft.others.retain(|one| heroes.contains(&one.player) && !one.heroes.is_empty());
        if builder.draft.mirror.is_some() {
            // the two sides change places about the pupil
            let you = builder.draft.you;
            builder.draft.mirror = builder.draft.places().into_iter().find(|one| one.0 == you).map(|one| one.1);
        }
        builder.draft.guard.retain(|player| heroes.contains(player));
        let (draft, file) = (builder.draft.clone(), builder.file.clone());
        match then {
            Then::Try => {
                engine.lessons.coach.has_tried();
                tasks::start(engine, draft, file, Purpose::Try);
            }
            Then::Keep => match scenario::keep(&draft, file.as_deref()) {
                Ok(file) => {
                    let mine = file.extension().is_some();
                    (builder.file, builder.kept) = (mine.then_some(file), Some(draft));
                    builder.say("Сценарий сохранён", true);
                }
                Err(why) => builder.say(why, false),
            },
        }
    });
}

/// What was asked for while the match stands still comes only as it goes on: so many loops (`arrive` of play/live.rs: 7 and one for every talent).
pub fn on_its_way(engine: &mut Engine, command: &Command) {
    if !engine.lessons.builder.open || engine.playing || engine.lessons.tasks.is_on() {
        return;
    }
    let many = match command {
        Command::Hero { talents, .. } => 9 + talents.len() as u32,
        Command::Skin { .. } => 16, // he has up to seven talents
        Command::Unit { .. } | Command::Move { .. } | Command::Vitals { .. } | Command::Remove(_) | Command::Owner { .. } | Command::Level { .. } | Command::Talent { .. } | Command::Refresh { .. } | Command::Stacks { .. } => 2,
        _ => return,
    };
    engine.lessons.builder.ahead = engine.lessons.builder.ahead.max(many);
}
/// What the fields have asked of the game's data.
fn read_the_data(engine: &mut Engine) {
    if engine.lessons.builder.told.wants_lists && engine.lessons.builder.told.lists.is_none() {
        engine.lessons.builder.told.lists = crate::engine_lab::effects::lists(engine);
    }
    if !engine.is_ready() {
        return;
    }
    let told = &mut engine.lessons.builder.told;
    if let Some((kind, from)) = &told.to_come {
        match from.try_recv() {
            Ok(tree) => {
                let kind = kind.clone();
                told.trees.insert(kind, tree);
                told.to_come = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => told.to_come = None,
        }
        return;
    }
    let Some(kind) = told.wants_tree.take().filter(|kind| !told.trees.contains_key(kind)) else { return };
    let of = kind.clone();
    let from = engine_ui::in_the_background(engine, move |shared| {
        let Answer::Tree(mut tree) = engine_ui::answers(shared, vec![Ask::Tree(of)])?.remove(0) else { return None };
        tree.sort_by_key(|talent| (talent.tier, talent.column));
        let names = engine_ui::answers(shared, tree.iter().map(|talent| Ask::Text(format!("Button/Name/{}", talent.face))).collect())?;
        Some(tree.into_iter().zip(names).map(|(talent, name)| {
            let name = if let Answer::Text(name) = name { name } else { String::new() };
            let name = if name.is_empty() { talent.name.clone() } else { name };
            (talent, name)
        }).collect())
    });
    engine.lessons.builder.told.to_come = Some((kind, from));
}
pub fn go_on(engine: &mut Engine) {
    if !engine.lessons.builder.open {
        return;
    }
    read_the_data(engine);
    if engine.lessons.builder.ahead > 0 && !engine.playing && !engine.lessons.course.is_busy() {
        if let Some(at) = now(engine) {
            let many = std::mem::take(&mut engine.lessons.builder.ahead);
            super::course::go_to(engine, at + many);
        }
    }
    if let Some([x, y, r]) = engine.lessons.marks.caught() {
        let builder = &mut engine.lessons.builder;
        if let Some(spot) = builder.spot {
            builder.in_the_part(|builder| spot.put(&mut builder.draft, [x, y, r]));
            if spot.goes_on() {
                engine.lessons.marks.catch(Some(spot.catch()));
            } else {
                engine.lessons.builder.spot = None;
            }
        }
    } else if engine.lessons.builder.spot.is_some() && engine.lessons.marks.catches().is_none() {
        engine.lessons.builder.spot = None; // Esc
    }
    let all = places_of(&engine.lessons.builder.draft, engine.lessons.builder.part.filter(|_| engine.lessons.builder.tab == MISSIONS));
    if all != engine.lessons.builder.shown && !engine.lessons.tasks.is_on() {
        let zones: Vec<[f32; 3]> = all.zones.iter().map(|one| one.0).collect();
        engine.lessons.marks.show_goals(&zones);
        engine.lessons.marks.show_ways(&all.ways);
        engine.lessons.builder.shown = all;
    }
}
/// Of the scenario itself, where its missions begin, and all of the mission that is open.
fn places_of(draft: &Scenario, part: Option<usize>) -> Ground {
    let mut all = Ground::default();
    all.goals(&draft.goals, "Цель");
    all.steps(&draft.steps);
    for (k, mission) in draft.missions.iter().enumerate() {
        all.when(&mission.starts, &tasks::mission_title(draft, k));
    }
    if let Some(mission) = part.and_then(|k| draft.missions.get(k)) {
        all.goals(&mission.goals, "Цель задания");
        all.steps(&mission.steps);
    }
    all.plan(&draft.plan);
    all.there()
}
/// The words at the zones, and what is waited for.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, whole: Rect) {
    if !engine.lessons.builder.open || engine.lessons.tasks.is_on() {
        return;
    }
    if let Some((shots, since)) = &engine.lessons.builder.film {
        if tasks::shown(ui, whole, shots, *since) == Some(true) {
            end_the_film(engine);
        }
        return;
    }
    let p = kit::pal(ui);
    let (pose, ground) = (engine.shared.talk.cameras().shown, hots_play::play::ar::ground());
    let painter = ui.painter_at(whole);
    for ((_, words), middle) in engine.lessons.builder.shown.zones.iter().zip(engine.lessons.marks.middles()) {
        let high = ground.as_ref().map_or(pose.at[2], |ground| ground.at(middle));
        let Some([x, y]) = crate::ar::project(&pose, [middle[0], middle[1], high]) else { continue };
        let at = whole.min + Vec2::new(x, y) * whole.size();
        let words = painter.layout_no_wrap(words.clone(), egui::FontId::proportional(12.5), Color32::WHITE);
        let rect = Rect::from_center_size(at, words.size() + Vec2::new(12.0, 6.0));
        painter.rect_filled(rect, 5.0, Color32::from_black_alpha(170));
        painter.galley(rect.min + Vec2::new(6.0, 3.0), words, Color32::WHITE);
    }
    if let Some(spot) = engine.lessons.builder.spot {
        let words = spot.words();
        egui::Area::new(egui::Id::new("scenario spot")).order(egui::Order::Middle).pivot(egui::Align2::CENTER_TOP).fixed_pos(whole.center_top() + Vec2::new(0.0, 70.0)).interactable(false).show(ui.ctx(), |ui| {
            kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| ui.label(kit::semibold(words, 14.5).color(p.text)));
        });
    }
}

// ---- the panel
fn heroes(context: &egui::Context, app: &mut NativeApp) -> Vec<Hero> {
    let Some(engine) = &app.engine else { return Vec::new() };
    let mut there = runs::heroes(engine);
    there.sort_by_key(|hero| hero.1);
    there.dedup_by_key(|hero| hero.1);
    let named = |player: u8, app: &NativeApp| engine_ui::hero(app, player.into()).map(|hero| (hero.name, hero.id)).unwrap_or_else(|| (format!("Игрок {player}"), String::new()));
    there.into_iter().map(|(unit, player)| {
        let (name, kind) = named(player, app);
        Hero { player, unit, name, kind, face: engine_ui::picture(context, app, player.into(), true) }
    }).collect()
}
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    if let Some(engine) = &mut app.engine {
        let builder = &mut engine.lessons.builder;
        if builder.open && !std::mem::replace(&mut builder.turned_to, builder.open) {
            app.workspace = crate::Workspace::Tactics;
        }
        builder.turned_to = builder.open;
    }
    let shown = |engine: &Engine| engine.lessons.builder.open && engine.stage == Stage::Running && !engine.lessons.tasks.is_on() && engine.lessons.tasks.wanted.is_none() && !engine.lessons.builder.is_filming();
    if !app.engine.as_ref().is_some_and(shown) || app.workspace != crate::Workspace::Tactics {
        return;
    }
    let all = heroes(context, app);
    let alone = app.alone.on();
    let Some(engine) = &mut app.engine else { return };
    context.request_repaint_after(Duration::from_millis(200));
    let mut builder = std::mem::take(&mut engine.lessons.builder);
    let mut open = true;
    let (had_a_spot, had_a_film) = (builder.spot, builder.film.is_some());
    let mut does = Vec::new();
    let height = (context.content_rect().height() - 190.0).max(320.0);
    kit::window(egui_phosphor::regular::PUZZLE_PIECE, "Сценарий", "scenario builder").open(&mut open).resizable(false).default_pos(Pos2::new(if alone { 24.0 } else { 374.0 }, 96.0)).show(context, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 8.0;
        let p = kit::pal(ui);
        engine.lessons.coach.show(ui, &builder.draft);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut builder.draft.title).hint_text("Название сценария").font(egui::FontId::proportional(16.0)).desired_width(WIDTH - 44.0));
            if kit::icon_button(ui, icons::QUESTION, false, true, "Как собрать тренировку", None).clicked() {
                does.push(Do::Guide);
            }
        });
        if builder.tab == HEROES {
            ui.add(egui::TextEdit::multiline(&mut builder.draft.note).hint_text("Что игрок прочитает перед началом").desired_rows(2).desired_width(f32::INFINITY));
        }
        if engine.playing && !builder.waits {
            time_goes(ui, &p, &mut does);
        }
        let was = builder.tab;
        tabs(ui, &mut builder);
        if was != builder.tab {
            builder.spot = None;
        }
        egui::ScrollArea::vertical().id_salt(("scenario", builder.tab)).max_height((height - 340.0).max(180.0)).min_scrolled_height(160.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.set_width(WIDTH - 14.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            match builder.tab {
                HEROES => field(ui, engine, &mut builder, &all, alone, &mut does),
                PLAN => if !engine.lessons.coach.is_on() {
                    small(ui, "Что происходит и в каком порядке, от начала до победы. Щёлкните узел на листе внизу, чтобы настроить его. Маршруты и области видны на земле.");
                },
                RULES => rules(ui, &mut builder.draft, &all),
                MISSIONS => all_missions(ui, engine, &mut builder, &all),
                GOALS => {
                    if builder.draft.goals.is_empty() && !builder.draft.missions.is_empty() {
                        small(ui, "Необязательно: победа и так придёт, когда выполнены все задания.");
                    }
                    goals(ui, engine, &mut builder, &all);
                }
                _ => steps(ui, engine, &mut builder, &all),
            }
        });
        ui.separator();
        missing(ui, &p, &mut builder);
        ui.horizontal(|ui| {
            if kit::button(ui, Some(icons::PLAY), "Проверить", false).clicked() {
                does.push(Do::Try);
            }
            if kit::button(ui, Some(icons::FLOPPY_DISK), "Сохранить", true).clicked() {
                does.push(Do::Keep);
            }
            if builder.waits {
                ui.spinner();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if kit::button(ui, Some(icons::SQUARES_FOUR), "К списку", false).clicked() {
                    does.push(Do::List);
                }
            });
        });
        if let Some((said, good, at)) = &builder.said {
            if !good || at.elapsed() < Duration::from_secs(6) {
                ui.add(egui::Label::new(RichText::new(said).size(13.0).color(if *good { p.success } else { p.danger })).wrap());
            }
        }
    });
    if builder.tab == PLAN && builder.film.is_none() {
        let there = positions(engine, &all);
        let at = |player: u8| there.iter().find(|one| one.0 == player).map_or([0.0; 2], |one| one.1);
        let you = builder.draft.you;
        let enemy = all.iter().find(|hero| (hero.player <= 5) != (you <= 5));
        let friend = all.iter().find(|hero| hero.player != you && (hero.player <= 5) == (you <= 5)).map_or(you, |hero| hero.player);
        let number = enemy.map_or(if you <= 5 { 6 } else { 1 }, |hero| hero.player);
        let about = plan_view::There { you, you_at: at(you), enemy: number, enemy_at: at(number), enemy_kind: enemy.map(|hero| hero.kind.clone()).unwrap_or_default(), friend };
        let left = context.content_rect().left() + if alone { 12.0 } else { 74.0 };
        look_for_clips(&mut builder);
        let Builder { draft, spot, told, search, animations, view, .. } = &mut builder;
        let mut with = With { all: &all, you, known: &engine.tactics.kinds, animations: animations.as_ref().map_or(&[], |kept| &kept.1), told, search, spot };
        let mut plan = std::mem::take(&mut draft.plan);
        plan_view::sheet(context, view, &mut plan, &mut with, &about, left);
        draft.plan = plan;
    }
    let there: Vec<(u8, String)> = all.iter().map(|hero| (hero.player, hero.name.clone())).collect();
    builder.gaps = checks::of(&builder.draft, &there);
    let is_kept = builder.file.is_some() && !differs(&builder);
    engine.lessons.coach.look(&guide::Now { draft: &builder.draft, is_plan: builder.tab == PLAN, is_kept });
    let (spot, films) = (builder.spot, builder.film.is_some());
    if !open {
        // the first press only says what would be lost
        let warned = builder.said.as_ref().is_some_and(|said| said.0 == UNKEPT);
        if differs(&builder) && !warned {
            builder.say(UNKEPT, false);
            open = true;
        }
    }
    builder.open = open;
    engine.lessons.builder = builder;
    if films && !had_a_film {
        tasks::begin_the_scene(engine);
    }
    if had_a_spot.is_some() && had_a_spot != spot {
        engine.lessons.marks.catch(None); // another one, or none any more
    }
    if let Some(spot) = spot.filter(|_| engine.lessons.marks.catches().is_none()) {
        engine.lessons.marks.catch(Some(spot.catch()));
    }
    if !open {
        engine.lessons.marks.catch(None);
        engine.lessons.marks.show_goals(&[]);
        engine.lessons.marks.show_ways(&[]);
    }
    for one in does {
        match one {
            Do::Keep => keep(engine),
            Do::Try => try_it(engine),
            Do::Send(command) => engine.send(command),
            Do::Lead(player) => drop(engine_ui::lead(engine, player)),
            Do::Move(unit) => engine.tactics.placing = Some(engine_ui::Aim::Move(unit)),
            Do::Sand => engine.box_of_sand.open ^= true,
            Do::Marks => engine.lessons.marks.open ^= true,
            Do::Teams => app.training.teams ^= true,
            Do::List => app.workspace = crate::Workspace::Scenarios,
            Do::Guide => app.library.guide = true,
        }
    }
}
const WIDTH: f32 = 430.0;
enum Do {
    Keep,
    Try,
    List,
    Send(Command),
    Lead(u8),
    /// To the place on the ground that is pressed next.
    Move(u32),
    Sand,
    Marks,
    Teams,
    Guide,
}
/// The heroes, the plan, the rules; and behind one name all that says the same as a plan in an older way.
fn tabs(ui: &mut egui::Ui, builder: &mut Builder) {
    let draft = &builder.draft;
    let (missions, goals, steps) = (draft.missions.len(), draft.goals.len(), draft.steps.len());
    let more = match missions + goals + steps {
        0 => "Дополнительно".to_owned(),
        many => format!("Дополнительно  {many}"),
    };
    let is_more = |tab: usize| matches!(tab, MISSIONS | GOALS | STEPS);
    let mut top = if is_more(builder.tab) { MISSIONS } else { builder.tab };
    if kit::segmented(ui, "scenario-tab", &mut top, &[(HEROES, "Герои", None), (PLAN, "План", None), (RULES, "Правила", None), (MISSIONS, &more, None)]) && top != builder.tab {
        // where there is something already
        builder.tab = if top == MISSIONS && missions == 0 && goals > 0 { GOALS } else if top == MISSIONS && missions == 0 && steps > 0 { STEPS } else { top };
    }
    if is_more(builder.tab) {
        if !builder.draft.plan.is_empty() && missions + goals + steps == 0 {
            small(ui, "Обычно хватает плана. Здесь то, что действует вместе с ним: задания со сценой и отсчётом, общие цели и события.");
        }
        let count = |word: &str, many: usize| if many == 0 { word.to_owned() } else { format!("{word}  {many}") };
        let (one, two, three) = (count("Задания", missions), count("Общие цели", goals), count("События", steps));
        kit::segmented(ui, "scenario-more", &mut builder.tab, &[(MISSIONS, &one, None), (GOALS, &two, None), (STEPS, &three, None)]);
    }
}
/// What is kept as the beginning is what stands there now: while time goes on it is another one every moment.
fn time_goes(ui: &mut egui::Ui, p: &crate::theme::Palette, does: &mut Vec<Do>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new(icons::WARNING).size(16.0).color(p.warning));
        ui.add(egui::Label::new(RichText::new("Время идёт: места и здоровье героев меняются").size(12.5).color(p.text)).wrap());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| if kit::button(ui, Some(icons::PAUSE), "Остановить", false).clicked() {
            does.push(Do::Send(Command::Pause));
        });
    });
}
/// What it still needs, each a way to where it is put right; or that it is ready.
fn missing(ui: &mut egui::Ui, p: &crate::theme::Palette, builder: &mut Builder) {
    const SHOWN: usize = 3;
    let mut to = None;
    if !builder.gaps.iter().any(|gap| !gap.may) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(icons::CHECK_CIRCLE).size(15.0).color(p.success));
            ui.label(RichText::new("Всё готово: можно проверить и сохранить").size(12.5).color(p.text_secondary));
        });
    }
    for gap in builder.gaps.iter().take(SHOWN) {
        let (icon, color) = if gap.may { (icons::INFO, p.text_secondary) } else { (icons::WARNING, p.warning) };
        let words = RichText::new(format!("{icon}  {}", gap.words)).size(12.5).color(color);
        let response = ui.add(egui::Label::new(words).truncate().sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.on_hover_text(if gap.at == Where::Title { gap.words.clone() } else { format!("{}. Нажмите, чтобы перейти туда", gap.words) }).clicked() {
            to = Some(gap.at);
        }
    }
    if builder.gaps.len() > SHOWN {
        small(ui, format!("И ещё: {}", builder.gaps.len() - SHOWN));
    }
    match to {
        None | Some(Where::Title) => {}
        Some(Where::Heroes) => builder.tab = HEROES,
        Some(Where::Plan(node)) => {
            builder.tab = PLAN;
            match node {
                Some(node) => builder.view.choose(node),
                None => builder.view.choose_none(),
            }
        }
        Some(Where::Mission(k)) => (builder.tab, builder.part) = (MISSIONS, Some(k)),
        Some(Where::Goals) => builder.tab = GOALS,
        Some(Where::Steps) => builder.tab = STEPS,
    }
    if to.is_some() {
        builder.spot = None;
    }
}
fn card<R>(ui: &mut egui::Ui, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = kit::pal(ui);
    kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        inside(ui)
    }).inner
}
#[derive(Clone, Copy, PartialEq)]
enum Role {
    You,
    Ai(u8),
    Still,
}
fn field(ui: &mut egui::Ui, engine: &Engine, builder: &mut Builder, all: &[Hero], alone: bool, does: &mut Vec<Do>) {
    let p = kit::pal(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        // beside the picture the lists of the teams are there anyway
        if alone && kit::button(ui, Some(icons::USERS), "Выбрать героев", all.is_empty()).clicked() {
            does.push(Do::Teams);
        }
        if kit::button(ui, Some(icons::SLIDERS_HORIZONTAL), "Юниты и уровни", false).clicked() {
            does.push(Do::Sand);
        }
        if kit::button(ui, Some(icons::ARROW_UP_RIGHT), "Стрелки и зоны", false).clicked() {
            does.push(Do::Marks);
        }
    });
    if all.is_empty() {
        small(ui, if alone { "На поле пока никого. Выберите героев и расставьте их, как должно быть в начале." } else { "На поле пока никого. Выберите героев в списках команд слева и справа и расставьте их, как должно быть в начале." });
    }
    let you = builder.draft.you;
    for hero in all {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::click());
                if let Some(face) = hero.face {
                    // the wide picture of the party frame, its middle: the small square one is missing in the data of the newer heroes
                    let aspect = ui.ctx().tex_manager().read().meta(face).map_or(1.0, |meta| meta.size[1] as f32 / meta.size[0].max(1) as f32);
                    let half = 0.5 * aspect.min(1.0);
                    egui::Image::new((face, rect.size())).uv(egui::Rect::from_min_max(egui::pos2(0.5 - half, 0.0), egui::pos2(0.5 + half, 1.0))).corner_radius(6).paint_at(ui, rect);
                }
                ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(2.0_f32, crate::ui::team_color(&p, hero.player <= 5)), egui::StrokeKind::Inside);
                if kit::tip(response, "Показать и управлять", None, None).clicked() {
                    does.push(Do::Lead(hero.player));
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(kit::semibold(&hero.name, 14.0).color(p.text));
                    let led = builder.draft.leaders.iter().find(|led| led.player == hero.player).map(|led| led.difficulty);
                    let was = if hero.player == you { Role::You } else { led.map_or(Role::Still, Role::Ai) };
                    let mut role = was;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        // a hero the plan tells what to do does not just stand there
                        let still = if checks::is_told(&builder.draft, hero.player) { "Действует по плану" } else { "Стоит на месте" };
                        let name = match role {
                            Role::You => "Игрок",
                            Role::Ai(_) => "Ведёт ИИ",
                            Role::Still => still,
                        };
                        egui::ComboBox::from_id_salt(("role", hero.player)).width(150.0).selected_text(name).show_ui(ui, |ui| {
                            ui.selectable_value(&mut role, Role::You, "Игрок").on_hover_text("Этим героем играет тот, кто проходит тренировку");
                            ui.selectable_value(&mut role, Role::Ai(led.unwrap_or(12)), "Ведёт ИИ").on_hover_text("Дерётся сам, как в обычном матче");
                            ui.selectable_value(&mut role, Role::Still, still);
                        });
                        if let Role::Ai(difficulty) = &mut role {
                            super::enter::difficulty(ui, &format!("scenario ai {}", hero.player), difficulty);
                        }
                    });
                    if role != was {
                        let draft = &mut builder.draft;
                        draft.leaders.retain(|led| led.player != hero.player);
                        match role {
                            Role::You => {
                                draft.guard.retain(|player| *player != hero.player);
                                draft.you = hero.player;
                            }
                            Role::Ai(difficulty) => draft.leaders.push(Leader { player: hero.player, difficulty }),
                            Role::Still => {}
                        }
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать с поля", None).clicked() {
                        does.push(Do::Send(Command::Remove(hero.unit)));
                    }
                    if kit::icon_button(ui, icons::ARROWS_OUT_CARDINAL, false, true, "Переставить: нажмите, потом щёлкните место на поле", None).clicked() {
                        does.push(Do::Move(hero.unit));
                    }
                    if hero.player != you {
                        let guard = &mut builder.draft.guard;
                        let on = guard.contains(&hero.player);
                        if kit::icon_button(ui, icons::SHIELD, on, true, if on { "Его надо уберечь" } else { "Уберечь этого героя" }, None).clicked() {
                            if on { guard.retain(|player| *player != hero.player) } else { guard.push(hero.player) }
                        }
                    }
                });
            });
        });
    }
    if !all.is_empty() {
        every_time(ui, builder, all);
    }
    let units = engine.seen().units.len();
    small(ui, format!("Всего юнитов на поле: {units}. Время стоит, пока вы не нажмёте «Проверить»."));
}

/// What is another one at every try: the side, and who comes out.
fn every_time(ui: &mut egui::Ui, builder: &mut Builder, all: &[Hero]) {
    let p = kit::pal(ui);
    ui.add_space(4.0);
    small(ui, "Каждый раз по-разному");
    let Builder { draft, search, .. } = builder;
    card(ui, |ui| {
        let mut turns = draft.mirror.is_some();
        if kit::switch_row(ui, icons::ARROWS_LEFT_RIGHT, "Иногда с другой стороны", &mut turns) {
            draft.mirror = turns.then_some([0.0; 2]); // the pupil's own place, as it is kept
        }
        if turns {
            small(ui, "В половине попыток всё, что стоит и происходит слева от игрока, окажется справа, и наоборот. Проверьте, что и там есть куда встать.");
        }
        for hero in all.iter().filter(|hero| hero.player != draft.you) {
            let at = draft.others.iter().position(|one| one.player == hero.player);
            let chosen = at.map_or(0, |at| draft.others[at].heroes.len());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(icons::SHUFFLE).size(15.0));
                ui.add(egui::Label::new(RichText::new(&hero.name).size(13.5).color(p.text)).truncate());
                let words = if chosen == 0 { "Всегда этот герой".to_owned() } else { format!("или ещё {chosen}") };
                egui::ComboBox::from_id_salt(("others", hero.player)).width(170.0).height(360.0).selected_text(words).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(search).hint_text("Кто ещё может выйти").desired_width(200.0));
                    let needle = search.trim().to_lowercase();
                    for one in crate::hero_catalog::heroes().filter(|one| one.id != hero.kind && one.name.to_lowercase().contains(&needle)) {
                        let was = draft.others.iter().any(|other| other.player == hero.player && other.heroes.contains(&one.id));
                        let mut is = was;
                        if ui.checkbox(&mut is, &one.name).changed() {
                            if !draft.others.iter().any(|other| other.player == hero.player) {
                                draft.others.push(Other { player: hero.player, heroes: Vec::new() });
                            }
                            for other in draft.others.iter_mut().filter(|other| other.player == hero.player) {
                                if is { other.heroes.push(one.id.clone()) } else { other.heroes.retain(|id| *id != one.id) }
                            }
                        }
                    }
                });
            });
        }
        draft.others.retain(|one| !one.heroes.is_empty());
        if !draft.others.is_empty() {
            small(ui, "Другой герой выходит без талантов. Если для него есть готовый прокаст, в повадке он заменит записанный.");
        }
    });
}
fn look_for_clips(builder: &mut Builder) {
    if builder.animations.as_ref().is_none_or(|kept| kept.0.elapsed() > Duration::from_secs(3)) {
        builder.animations = Some((Instant::now(), crate::animations::names()));
    }
}
/// What holds for the whole training, whatever its plan is: when a try is lost, and how it is played.
fn rules(ui: &mut egui::Ui, draft: &mut Scenario, all: &[Hero]) {
    small(ui, "Когда попытка проиграна");
    card(ui, |ui| {
        let mut lives = !draft.may_die;
        if kit::switch_row(ui, icons::HEART, "Герой игрока погиб", &mut lives) {
            draft.may_die = !lives;
        }
        let mut on = draft.hits > 0;
        if kit::switch_row(ui, icons::SHIELD_WARNING, "Враг попал слишком много раз", &mut on) {
            draft.hits = if on { 3 } else { 0 };
        }
        if on {
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.add(egui::DragValue::new(&mut draft.hits).range(1..=100).prefix("можно пропустить ").suffix(" раз"));
            });
            small(ui, "Считаются прокасты, которые враг бросает по своей повадке.");
        }
        let you = draft.you;
        let mut keeps = !draft.healthy.is_empty();
        if kit::switch_row(ui, icons::HEARTBEAT, "Здоровье опустилось слишком низко", &mut keeps) {
            draft.healthy = if keeps { vec![(you, 30.0)] } else { Vec::new() };
        }
        let mut gone = None;
        for (k, (player, percent)) in draft.healthy.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                fields::who(ui, ("healthy", k), player, all, Nobody::No);
                ui.add(egui::DragValue::new(percent).range(1.0..=99.0).max_decimals(0).prefix("не ниже ").suffix(" %"));
                if kit::icon_button(ui, icons::TRASH, false, true, "Убрать", None).clicked() {
                    gone = Some(k);
                }
            });
        }
        if let Some(k) = gone {
            draft.healthy.remove(k);
        }
        if !draft.healthy.is_empty() && draft.healthy.len() < 5 && kit::button(ui, Some(icons::PLUS), "Ещё герой", false).clicked() {
            draft.healthy.push((all.iter().find(|hero| hero.player != you).map_or(you, |hero| hero.player), 30.0));
        }
        let mut on = draft.abilities > 0;
        if kit::switch_row(ui, icons::LIGHTNING, "Потрачено слишком много способностей", &mut on) {
            draft.abilities = if on { 5 } else { 0 };
        }
        if on {
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.add(egui::DragValue::new(&mut draft.abilities).range(1..=200).prefix("не больше "));
            });
        }
        let mut counts = draft.lost > 0;
        if kit::switch_row(ui, icons::CROSSHAIR, "Потеряно слишком много урона при ходьбе", &mut counts) {
            draft.lost = if counts { 35 } else { 0 };
        }
        if counts {
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.add(egui::DragValue::new(&mut draft.lost).range(1..=100).prefix("не больше ").suffix(" %"));
            });
            small(ui, "Сколько автоатак не сделано, пока оружие было готово: игрок шёл или стоял слишком далеко.");
        }
    });
    small(ui, "Как проходит тренировка");
    card(ui, |ui| {
        if crate::engine_training::has_our_script(&draft.ground) {
            kit::switch_row(ui, icons::EYE_SLASH, "Туман войны", &mut draft.fog);
        }
        let mut medals = draft.medals[1] > 0.0;
        if kit::switch_row(ui, icons::MEDAL, "Медали за скорость", &mut medals) {
            draft.medals = if medals { [30.0, 60.0] } else { [0.0; 2] };
        }
        if medals {
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.add(egui::DragValue::new(&mut draft.medals[0]).range(1.0..=3600.0).max_decimals(0).prefix("золото ").suffix(" с"));
                let least = draft.medals[0];
                ui.add(egui::DragValue::new(&mut draft.medals[1]).range(least..=3600.0).max_decimals(0).prefix("серебро ").suffix(" с"));
            });
        }
        kit::switch_row(ui, icons::STAIRS, "Четыре уровня сложности на выбор", &mut draft.by_level);
        if draft.by_level {
            small(ui, "Перед началом игрок выберет уровень. Точность, уклонение, реакция и частота прокастов всех повадок изменятся сами; то, что задано в плане, это «Средний».");
        }
    });
}
fn goals(ui: &mut egui::Ui, engine: &Engine, builder: &mut Builder, all: &[Hero]) {
    let you = builder.draft.you;
    let mut gone = None;
    for k in 0..builder.draft.goals.len() {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let title = fields::goal_title(&builder.draft.goals[k]);
                ui.label(kit::semibold(title, 14.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать цель", None).clicked() {
                        gone = Some(k);
                    }
                });
            });
            let Builder { draft, spot, told, search, .. } = &mut *builder;
            let mut with = With { all, you, known: &engine.tactics.kinds, animations: &[], told, search, spot };
            fields::goal(ui, &mut draft.goals[k], &mut draft.seconds, Owner::Goal(k), &mut with);
        });
    }
    if let Some(k) = gone {
        builder.draft.goals.remove(k);
        builder.spot = None;
    }
    let enemy = all.iter().find(|hero| (hero.player <= 5) != (you <= 5)).map_or(0, |hero| hero.player);
    let friend = all.iter().find(|hero| hero.player != you).map_or(you, |hero| hero.player);
    ui.menu_button(RichText::new(format!("{}  Добавить цель", icons::PLUS)).size(13.5), |ui| {
        ui.set_min_width(280.0);
        for (icon, goal) in fields::new_goals(you, enemy, friend) {
            let free = goal != Goal::Survive || !builder.draft.goals.contains(&Goal::Survive);
            if kit::menu_item(ui, icon, fields::goal_title(&goal), None, free).on_hover_text(hints::goal(&goal)).clicked() {
                if (goal == Goal::Survive || goal.is_a_limit() && builder.draft.goals.is_empty()) && builder.draft.seconds == 0 {
                    builder.draft.seconds = 30;
                }
                let is_zone = matches!(goal, Goal::Reach { .. } | Goal::Hold { .. });
                builder.draft.goals.push(goal);
                builder.spot = is_zone.then_some(Spot { owner: Owner::Goal(builder.draft.goals.len() - 1), piece: Piece::Zone });
                ui.close();
            }
        }
    });
    let draft = &mut builder.draft;
    if draft.goals.contains(&Goal::Survive) {
        return small(ui, "Время задано целью «Продержаться».");
    }
    card(ui, |ui| {
        let mut on = draft.seconds > 0;
        if kit::switch_row(ui, icons::TIMER, "Успеть за время", &mut on) {
            draft.seconds = if on { 30 } else { 0 };
        }
        if on {
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.add(egui::DragValue::new(&mut draft.seconds).range(1..=3600).suffix(" с"));
            });
        }
    });
}
fn steps(ui: &mut egui::Ui, engine: &Engine, builder: &mut Builder, all: &[Hero]) {
    look_for_clips(builder);
    let you = builder.draft.you;
    let other = all.iter().find(|hero| (hero.player <= 5) != (you <= 5)).or_else(|| all.iter().find(|hero| hero.player != you)).map_or(you, |hero| hero.player);
    let (mut gone, mut twice) = (None, None);
    if builder.draft.steps.is_empty() {
        small(ui, "Событие случается само в нужный момент или по клавише: подсказка, волна миньонов, приход врага, анимация.");
    }
    for k in 0..builder.draft.steps.len() {
        let Builder { draft, spot, told, search, animations, .. } = &mut *builder;
        let step = &mut draft.steps[k];
        let mut with = With { all, you, known: &engine.tactics.kinds, animations: animations.as_ref().map_or(&[], |kept| &kept.1), told, search, spot };
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(kit::semibold(format!("{}.", k + 1), 13.5));
                fields::choose_when(ui, &mut step.when, Owner::Step(k), &mut with);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать событие", None).clicked() {
                        gone = Some(k);
                    }
                    if kit::icon_button(ui, icons::COPY, false, true, "Ещё одно такое же", None).clicked() {
                        twice = Some(k);
                    }
                });
            });
            fields::when(ui, &mut step.when, Owner::Step(k), &mut with);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(icons::ARROW_RIGHT).size(15.0));
                fields::choose_does(ui, &mut step.does, Owner::Step(k), &mut with);
            });
            fields::does(ui, &mut step.does, Owner::Step(k), &mut with);
        });
    }
    if let Some(k) = twice {
        let same = builder.draft.steps[k].clone();
        builder.draft.steps.insert(k + 1, same);
        builder.spot = None;
    }
    if let Some(k) = gone {
        builder.draft.steps.remove(k);
        builder.spot = None;
    }
    if kit::button(ui, Some(icons::PLUS), "Добавить событие", builder.draft.steps.is_empty()).clicked() {
        let [first, ..] = fields::all_does(you, other);
        builder.draft.steps.push(Step { when: When::Time { seconds: 5.0 }, does: first });
    }
}

/// The missions one after another; the open one with all that is in it.
fn all_missions(ui: &mut egui::Ui, engine: &Engine, builder: &mut Builder, all: &[Hero]) {
    let p = kit::pal(ui);
    if builder.draft.missions.is_empty() {
        small(ui, "Задания идут друг за другом: начало (например, игрок вошёл в зону), короткая сцена, обратный отсчёт, сама игра. Выполнено одно, ждёт следующее.");
    }
    let (mut gone, mut up, mut twice) = (None, None, None);
    for k in 0..builder.draft.missions.len() {
        ui.push_id(("mission", k), |ui| card(ui, |ui| {
            let is_open = builder.part == Some(k);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let fold = if is_open { icons::CARET_DOWN } else { icons::CARET_RIGHT };
                if kit::icon_button(ui, fold, false, true, if is_open { "Свернуть" } else { "Открыть" }, None).clicked() {
                    (builder.part, builder.spot) = ((!is_open).then_some(k), None);
                }
                let title = ui.add(egui::Label::new(kit::semibold(format!("{}. {}", k + 1, tasks::mission_title(&builder.draft, k)), 14.0).color(p.text)).truncate().sense(egui::Sense::click()));
                if title.clicked() {
                    (builder.part, builder.spot) = ((!is_open).then_some(k), None);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать задание", None).clicked() {
                        gone = Some(k);
                    }
                    if kit::icon_button(ui, icons::COPY, false, builder.draft.missions.len() < MOST_MISSIONS, "Ещё одно такое же", None).clicked() {
                        twice = Some(k);
                    }
                    if kit::icon_button(ui, icons::ARROW_UP, false, k > 0, "Раньше", None).clicked() {
                        up = Some(k);
                    }
                });
            });
            if is_open {
                mission(ui, engine, builder, all, k);
            } else {
                let one = &builder.draft.missions[k];
                let name = |player: u8| all.iter().find(|hero| hero.player == player).map_or_else(|| format!("игрок {player}"), |hero| hero.name.clone());
                let goals: Vec<String> = one.goals.iter().map(|goal| tasks::goal_words(goal, one.seconds, name)).collect();
                small(ui, format!("{}. {}", start_title(&one.starts), if goals.is_empty() { "Цели ещё нет".to_owned() } else { goals.join(", ") }));
            }
        }));
    }
    let missions = &mut builder.draft.missions;
    if let Some(k) = twice {
        missions.insert(k + 1, missions[k].clone());
        (builder.part, builder.spot) = (Some(k + 1), None);
    }
    if let Some(k) = up {
        missions.swap(k - 1, k);
        builder.part = builder.part.map(|open| if open == k { k - 1 } else if open == k - 1 { k } else { open });
        builder.spot = None;
    }
    if let Some(k) = gone {
        missions.remove(k);
        (builder.part, builder.spot) = (None, None);
    }
    let room = builder.draft.missions.len() < MOST_MISSIONS;
    let you = builder.draft.you;
    ui.add_enabled_ui(room, |ui| ui.menu_button(RichText::new(format!("{}  Добавить задание", icons::PLUS)).size(13.5), |ui| {
        ui.set_min_width(330.0);
        for (sort, title, text) in missions::SORTS {
            let icon = match sort {
                missions::Sort::Empty => icons::FILE,
                missions::Sort::Gank => icons::USERS_THREE,
                missions::Sort::Chase => icons::PERSON_SIMPLE_RUN,
                missions::Sort::Ambush => icons::CROSSHAIR,
                missions::Sort::Duel => icons::SWORD,
                missions::Sort::Waves => icons::SHIELD,
            };
            let clicked = kit::menu_item(ui, icon, title, None, true).on_hover_text(text).clicked();
            if clicked {
                let there = positions(engine, all);
                let enemies: Vec<u8> = all.iter().map(|hero| hero.player).filter(|player| (*player <= 5) != (you <= 5)).collect();
                if enemies.is_empty() && !matches!(sort, missions::Sort::Empty | missions::Sort::Waves) {
                    builder.say("Сначала поставьте на поле героев врага: они и будут нападать", false);
                } else {
                    let at = there.iter().find(|one| one.0 == you).map_or([0.0; 2], |one| one.1);
                    let made = missions::of_a_sort(sort, you, at, &enemies);
                    let k = builder.draft.missions.len();
                    // the zone that is still open is asked for at once
                    builder.spot = if matches!(made.starts, When::Enter { zone } if zone == NOWHERE) {
                        Some(Spot { owner: Owner::Start(k), piece: Piece::Zone })
                    } else {
                        made.goals.iter().position(|goal| matches!(goal, Goal::Reach { zone } if *zone == NOWHERE)).map(|k| Spot { owner: Owner::Goal(k), piece: Piece::Zone })
                    };
                    builder.draft.missions.push(made);
                    builder.part = Some(k);
                }
                ui.close();
            }
        }
    }));
}
/// `engine lesson tasks mission add SORT | open K | scene | show | zone X Y R`: the last one answers what is asked for on the ground.
pub fn told(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    let heroes: Vec<(u32, u8)> = runs::heroes(engine);
    let seen = engine.seen();
    let there: Vec<(u8, [f32; 2])> = heroes.iter().filter_map(|(tag, player)| Some((*player, seen.units.iter().find(|unit| unit.tag == *tag)?.at))).collect();
    let builder = &mut engine.lessons.builder;
    let you = builder.draft.you;
    match words {
        ["add", sort] => {
            let sort = missions::SORTS.get(sort.parse::<usize>().map_err(|_| "a number")?).ok_or("no such sort")?.0;
            let enemies: Vec<u8> = there.iter().map(|one| one.0).filter(|player| (*player <= 5) != (you <= 5)).collect();
            let at = there.iter().find(|one| one.0 == you).map_or([0.0; 2], |one| one.1);
            builder.draft.missions.push(missions::of_a_sort(sort, you, at, &enemies));
            (builder.part, builder.tab) = (Some(builder.draft.missions.len() - 1), MISSIONS);
        }
        ["open", k] => (builder.part, builder.tab) = (k.parse().ok(), MISSIONS),
        // plan | plan TEMPLATE | plan choose NODE | plan spot X Y R
        ["plan"] => builder.tab = PLAN,
        ["plan", "choose", id] => (builder.tab, _) = (PLAN, builder.view.choose(id.parse().map_err(|_| "a node's number")?)),
        ["plan", "spot", x, y, r] => {
            let number = |word: &str| word.parse::<f32>().map_err(|_| format!("{word}: a number"));
            let place = [number(x)?, number(y)?, number(r)?];
            builder.spot.ok_or("nothing is asked for")?.put(&mut builder.draft, place);
        }
        ["plan", k] => {
            let at = |player: u8| there.iter().find(|one| one.0 == player).map_or([0.0; 2], |one| one.1);
            let enemy = there.iter().map(|one| one.0).find(|player| (*player <= 5) != (you <= 5)).ok_or("no enemy is there")?;
            let friend = there.iter().map(|one| one.0).find(|player| *player != you && (*player <= 5) == (you <= 5)).unwrap_or(you);
            let kind = heroes.iter().find(|hero| hero.1 == enemy).and_then(|hero| seen.units.iter().find(|unit| unit.tag == hero.0)).and_then(|unit| engine.tactics.hero_of(seen.kinds.get(&unit.kind)).cloned()).unwrap_or_default();
            let about = plan_view::There { you, you_at: at(you), enemy, enemy_at: at(enemy), enemy_kind: kind, friend };
            let k = k.parse::<usize>().ok().filter(|k| *k < plan_view::TEMPLATES.len()).ok_or("no such template")?;
            let last = plan_view::put_template(&mut builder.draft.plan, k, None, &about);
            builder.view.choose(last);
            builder.view.fit();
            builder.tab = PLAN;
        }
        ["scene"] => if let Some(mission) = builder.part.and_then(|k| builder.draft.missions.get_mut(k)) {
            mission.scene = missions::scene_of(mission, you, |player| Some((there.iter().find(|one| one.0 == player)?.1, format!("Игрок {player}"))));
        },
        ["show"] => {
            let mission = builder.part.and_then(|k| builder.draft.missions.get(k)).ok_or("no mission is open")?;
            let shots = if mission.by_itself { missions::scene_of(mission, you, |player| Some((there.iter().find(|one| one.0 == player)?.1, format!("Игрок {player}")))) } else { mission.scene.clone() };
            builder.film = Some((shots, Instant::now()));
            tasks::begin_the_scene(engine);
        }
        ["zone", x, y, r] => {
            let number = |word: &str| word.parse::<f32>().map_err(|_| format!("{word}: a number"));
            let new = [number(x)?, number(y)?, number(r)?];
            let mission = builder.part.and_then(|k| builder.draft.missions.get_mut(k)).ok_or("no mission is open")?;
            let goals = mission.goals.iter_mut().filter_map(|goal| if let Goal::Reach { zone } | Goal::Hold { zone, .. } = goal { Some(zone) } else { None });
            let start = if let When::Enter { zone } = &mut mission.starts { Some(zone) } else { None };
            *start.into_iter().chain(goals).find(|zone| **zone == NOWHERE).ok_or("nothing is asked for")? = new;
        }
        _ => return Err("mission add|open|scene|show|zone".to_owned()),
    }
    Ok(())
}
/// Where the heroes stand now.
fn positions(engine: &Engine, all: &[Hero]) -> Vec<(u8, [f32; 2])> {
    let seen = engine.seen();
    all.iter().filter_map(|hero| Some((hero.player, seen.units.iter().find(|unit| unit.tag == hero.unit)?.at))).collect()
}
fn start_title(when: &When) -> &'static str {
    match when {
        When::Time { seconds } if *seconds <= 0.0 => "Начинается сразу",
        _ => fields::when_title(when),
    }
}
fn mission(ui: &mut egui::Ui, engine: &Engine, builder: &mut Builder, all: &[Hero], k: usize) {
    let p = kit::pal(ui);
    let you = builder.draft.you;
    let title = |ui: &mut egui::Ui, text: &str| {
        ui.add_space(4.0);
        ui.label(kit::semibold(text, 13.5).color(p.text));
    };
    {
        let Builder { draft, spot: chosen, told, search, .. } = &mut *builder;
        let one = &mut draft.missions[k];
        ui.add(egui::TextEdit::singleline(&mut one.title).hint_text("Название задания").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut one.note).hint_text("Что игрок прочитает во время отсчёта").desired_rows(2).desired_width(f32::INFINITY));
        title(ui, "Когда начинается");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            egui::ComboBox::from_id_salt("starts").width(170.0).selected_text(start_title(&one.starts)).show_ui(ui, |ui| {
                for new in std::iter::once(When::Time { seconds: 0.0 }).chain(fields::whens(you)) {
                    let same = start_title(&new) == start_title(&one.starts);
                    if ui.selectable_label(same, start_title(&new)).clicked() && !same {
                        *chosen = matches!(new, When::Enter { .. }).then_some(Spot { owner: Owner::Start(k), piece: Piece::Zone });
                        one.starts = new;
                    }
                }
            });
        });
        if !matches!(one.starts, When::Time { seconds } if seconds <= 0.0) {
            let mut with = With { all, you, known: &engine.tactics.kinds, animations: &[], told, search, spot: chosen };
            fields::when(ui, &mut one.starts, Owner::Start(k), &mut with);
        }
        ui.horizontal(|ui| {
            ui.label("Обратный отсчёт");
            ui.add(egui::DragValue::new(&mut one.countdown).range(0..=30).suffix(" с"));
        });
    }
    title(ui, "Сцена");
    scene(ui, engine, builder, all, k);
    title(ui, "Цели");
    builder.in_the_part(|builder| goals(ui, engine, builder, all));
    title(ui, "События задания");
    small(ui, "Время считается от начала задания.");
    builder.in_the_part(|builder| steps(ui, engine, builder, all));
}
/// What the camera shows before the mission.
fn scene(ui: &mut egui::Ui, engine: &Engine, builder: &mut Builder, all: &[Hero], k: usize) {
    let p = kit::pal(ui);
    let you = builder.draft.you;
    let there = positions(engine, all);
    let made = |mission: &Mission| missions::scene_of(mission, you, |player| Some((there.iter().find(|one| one.0 == player)?.1, all.iter().find(|hero| hero.player == player)?.name.clone())));
    kit::switch_row(ui, icons::MAGIC_WAND, "Снимать автоматически", &mut builder.draft.missions[k].by_itself);
    if builder.draft.missions[k].by_itself {
        small(ui, "Камера сама покажет, откуда идут враги, куда надо прийти и где игрок, по их местам в эту минуту.");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let mission = &mut builder.draft.missions[k];
            let shots = made(mission);
            if !shots.is_empty() && kit::button(ui, Some(icons::PLAY), "Показать", false).clicked() {
                builder.film = Some((shots, Instant::now()));
            } else if kit::button(ui, Some(icons::PENCIL_SIMPLE), "Править кадры", false).on_hover_text("Те же кадры, но дальше их меняете вы").clicked() {
                (mission.scene, mission.by_itself) = (shots, false);
            }
        });
        return;
    }
    let shots = &mut builder.draft.missions[k].scene;
    if shots.is_empty() {
        small(ui, "Игра замирает, камера показывает, откуда опасность и куда идти. Включите съёмку выше или снимите кадры сами: наведите камеру и нажмите «Кадр отсюда». Без кадров сцены не будет.");
    }
    let (mut gone, mut up, mut anew) = (None, None, None);
    for (i, shot) in shots.iter_mut().enumerate() {
        ui.push_id(("shot", i), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(format!("Кадр {}", i + 1)).size(13.0).color(p.text));
                let mut stays = shot.stays.real();
                if ui.add(egui::DragValue::new(&mut stays).range(0.2..=60.0).speed(0.05).max_decimals(1).prefix("стоит ").suffix(" с")).changed() {
                    shot.stays = Fixed::of(stays);
                }
                if i > 0 {
                    let mut flies = shot.flies.real();
                    if ui.add(egui::DragValue::new(&mut flies).range(0.0..=30.0).speed(0.05).max_decimals(1).prefix("летит ").suffix(" с")).on_hover_text("0: кадр сменяется сразу").changed() {
                        shot.flies = Fixed::of(flies);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать кадр", None).clicked() {
                        gone = Some(i);
                    }
                    if kit::icon_button(ui, icons::ARROW_UP, false, i > 0, "Раньше", None).clicked() {
                        up = Some(i);
                    }
                    if kit::icon_button(ui, icons::CAMERA, false, true, "Снять заново с этого места камеры", None).clicked() {
                        anew = Some(i);
                    }
                });
            });
            ui.add(egui::TextEdit::singleline(&mut shot.text).hint_text("Подпись под кадром").desired_width(f32::INFINITY));
        });
    }
    if let Some(i) = anew {
        let old = shots[i].clone();
        shots[i] = Shot { text: old.text, flies: old.flies, stays: old.stays, ..shot_of_now(engine) };
    }
    if let Some(i) = up {
        shots.swap(i - 1, i);
    }
    if let Some(i) = gone {
        shots.remove(i);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let mission = &mut builder.draft.missions[k];
        if mission.scene.len() < story::MOST_SHOTS && kit::button(ui, Some(icons::CAMERA), "Кадр отсюда", false).clicked() {
            mission.scene.push(shot_of_now(engine));
        }
        if !mission.scene.is_empty() && kit::button(ui, Some(icons::PLAY), "Показать", false).on_hover_text(format!("{:.0} с", story::length(&mission.scene).ceil())).clicked() {
            builder.film = Some((mission.scene.clone(), Instant::now()));
        }
    });
}

/// What a file in the draft would lose if it were left now.
pub fn is_changed(engine: &Engine) -> bool {
    differs(&engine.lessons.builder)
}
const UNKEPT: &str = "Сценарий не сохранён. Закройте ещё раз, чтобы выйти без сохранения";
fn differs(builder: &Builder) -> bool {
    let strip = |one: &Scenario| Scenario { place: Vec::new(), marks: Vec::new(), ..one.clone() };
    builder.open && builder.kept.as_ref().map_or(!builder.draft.goals.is_empty() || !builder.draft.missions.is_empty() || !builder.draft.plan.is_empty(), |kept| strip(kept) != strip(&builder.draft))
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
