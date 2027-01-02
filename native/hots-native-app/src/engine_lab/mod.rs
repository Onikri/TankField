//! The laboratory of fights: two sides are set against each other on a ground made for it (hots-formats/arena_fight.rs), any effect of the game is put
//! on anybody (effects.rs), a fight of a replay is taken over with its cooldowns and what was upon its heroes (carry.rs), and the same fight is
//! gone through many times by the game's own AI to see how it ends (series.rs). Two versions of the game are compared on a page of their own (patches.rs).
//!
//! A fight begins at a loop the match is taken back to exactly (engine_lessons/course.rs); only the random numbers are others then.
mod carry;
pub mod effects;
mod patches;
mod series;

use crate::egui::{self, Color32, RichText, Vec2};
use crate::engine_lessons::{course, enter, now};
use crate::engine_ui;
use crate::engine_view::{field_of, Engine, Stage};
use crate::hero_catalog;
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_formats::arena_fight::{self, Ground, GROUNDS};
use hots_play::play::live::Command;
use hots_play::play::surface::look::{Answer, Ask, Talent};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub use carry::opens as opens_the_carry;
pub use carry::{copy, goes_over, paste};

/// Its name among the client's grounds (engine_training.rs).
pub const FIELD: &str = "tank-fight";
const HEROES: u32 = 40; // c_gameCatalogHero
/// A hero of a placement has all it is given so long after it stands: `put` of play/live.rs waits 11 loops and one for every talent.
const DRESSED: u32 = 20;
/// A hero of a placement has 40 loops to come (`arrive` of play/live.rs).
const LATE: u32 = 48;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Page {
    #[default]
    Sides,
    Effects,
    Carry,
    Series,
    Patches,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    /// The number in the client's list, 0: nobody.
    hero: usize,
    /// Which of the builds the game's data has for the hero, from 1; 0: without talents.
    build: usize,
}
/// What the data say of a hero's talents: all there are, and the builds the game's own AI takes (`TalentAIBuildsArray`).
#[derive(Clone, Debug, Default)]
struct Talents {
    tree: Vec<Talent>,
    builds: Vec<Vec<String>>,
}
/// The fight on the field.
#[derive(Clone, Debug, Default, PartialEq)]
enum Fight {
    #[default]
    None,
    /// It is being set up since the loop `from`: `many` heroes are to stand in place of the `old` ones, and all of them did from `since` on.
    Comes { many: usize, old: Vec<u32>, from: u32, since: Option<u32> },
    /// It is there; the match is to stand still.
    Halts,
    /// It stands at its first loop, or went on from there.
    Stands { at: u32 },
}
pub struct Lab {
    pub open: bool,
    page: Page,
    places: [Place; 10],
    levels: [u8; 2],
    ground: usize,
    gap: f32,
    /// Whom one plays, 0: nobody.
    me: u8,
    difficulty: u8,
    search: String,
    known: HashMap<String, Arc<Talents>>,
    to_come: Option<(String, Receiver<Talents>)>,
    fight: Fight,
    rounds: u32,
    /// What is on the field, for the series and the screen.
    called: String,
    /// Is to be set up as soon as the field is there.
    next: Option<Set>,
    /// A fight goes over from a replay to the field: the program goes from its replays to the board with it.
    goes_over: bool,
    effects: effects::Effects,
    carry: carry::Carry,
    series: series::All,
    patches: patches::Patches,
}
/// A placement, ready to go.
#[derive(Clone, Debug)]
struct Set {
    called: String,
    commands: Vec<Command>,
    heroes: Vec<u8>,
}
impl Default for Lab {
    fn default() -> Self {
        Self {
            open: false, page: Page::Sides, places: [Place::default(); 10], levels: [20; 2], ground: 0, gap: 18.0, me: 0, difficulty: 13, search: String::new(), known: HashMap::new(),
            to_come: None, fight: Fight::None, rounds: 0, called: String::new(), next: None, goes_over: false, effects: Default::default(), carry: Default::default(), series: Default::default(), patches: Default::default(),
        }
    }
}
impl Lab {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "page": format!("{:?}", self.page), "fight": format!("{:?}", self.fight), "called": self.called, "places": self.places.iter().map(|place| place.hero).collect::<Vec<_>>(),
            "ground": GROUNDS[self.ground].name, "next": self.next.is_some(), "effects": self.effects.report(), "carry": self.carry.report(), "series": self.series.report(), "patches": self.patches.report(),
        })
    }
    /// Another match is open: what stood on the field is gone, what is to come stays.
    pub fn begins_anew(&mut self) {
        (self.fight, self.rounds) = (Fight::None, 0);
        self.effects.forget();
        self.series.stop();
        (self.known, self.to_come) = Default::default();
    }
}

fn on_the_field(engine: &Engine) -> bool {
    engine.stage == Stage::Running && engine.sandbox && !engine.lessons.match_.recording
}
fn is_ours(engine: &Engine) -> bool {
    field_of(engine).as_deref() == Some(FIELD)
}

/// Where the `k`th of the hero's side stands: the fighters in front, the others behind them, side by side across the way.
fn stands(ground: &Ground, gap: f32, side: usize, k: usize, many: usize, is_front: bool) -> [f32; 2] {
    let along = (if side == 0 { -1.0 } else { 1.0 }) * (gap / 2.0 + if is_front { 0.0 } else { 3.0 });
    let across = (k as f32 - (many as f32 - 1.0) / 2.0) * 3.0;
    let [x, y] = ground.way;
    [ground.at[0] + x * along - y * across, ground.at[1] + y * along + x * across]
}
/// The nearest place a hero can stand at, on the laboratory's own field.
fn on_open_ground(engine: &Engine, at: [f32; 2]) -> [f32; 2] {
    if is_ours(engine) { arena_fight::nearest_open(at, 1.0) } else { at }
}
/// The middle of the fight: one of the field's grounds, or on any other map what is looked at.
fn ground(engine: &Engine) -> Ground {
    let ground = GROUNDS[engine.lab.ground.min(GROUNDS.len() - 1)];
    if is_ours(engine) {
        return ground;
    }
    let at = engine.shared.talk.cameras().shown.at;
    Ground { at: [at[0], at[1]], way: [1.0, 0.0], ..ground }
}

/// The talents of all chosen heroes are read one after another.
fn learn(engine: &mut Engine) {
    if let Some((name, told)) = &engine.lab.to_come {
        match told.try_recv() {
            Ok(talents) => {
                engine.lab.known.insert(name.clone(), Arc::new(talents));
                engine.lab.to_come = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => engine.lab.to_come = None,
        }
    }
    let wanted = engine.lab.places.iter().filter_map(|place| engine_ui::in_the_data(engine, place.hero)).map(|hero| hero.id.clone()).find(|id| !engine.lab.known.contains_key(id));
    let Some(id) = wanted else { return };
    let of = id.clone();
    let told = engine_ui::in_the_background(engine, move |shared| {
        let Answer::Tree(tree) = engine_ui::answers(shared, vec![Ask::Tree(of.clone())])?.remove(0) else { return None };
        let count = |name: String| Ask::Count(HEROES, of.clone(), name);
        let number = |answer: &Answer| if let Answer::Number(number) = answer { (*number).max(0) } else { 0 };
        let many = number(engine_ui::answers(shared, vec![count("TalentAIBuildsArray".into())])?.first()?);
        let long: Vec<i32> = engine_ui::answers(shared, (0..many).map(|k| count(format!("TalentAIBuildsArray[{k}].TalentsArray"))).collect())?.iter().map(number).collect();
        let mut builds = Vec::new();
        for (k, long) in long.into_iter().enumerate() {
            let asks = (0..long).map(|i| Ask::Field(HEROES, of.clone(), format!("TalentAIBuildsArray[{k}].TalentsArray[{i}]"))).collect();
            builds.push(engine_ui::answers(shared, asks)?.into_iter().filter_map(|answer| if let Answer::Text(text) = answer { Some(text) } else { None }).collect());
        }
        Some(Talents { tree, builds })
    });
    engine.lab.to_come = Some((id, told));
}
/// "TIER:BUTTON" of the talents the hero has with this build on this level.
fn chosen(talents: &Talents, build: usize, level: u8) -> Vec<String> {
    let Some(build) = build.checked_sub(1).and_then(|k| talents.builds.get(k)) else { return Vec::new() };
    let all = build.iter().filter_map(|name| talents.tree.iter().find(|talent| talent.name == *name && talent.level <= level));
    let mut taken: Vec<&Talent> = all.collect();
    taken.sort_by_key(|talent| talent.tier);
    taken.dedup_by_key(|talent| talent.tier);
    taken.into_iter().map(|talent| format!("{}:{}", talent.tier, talent.column)).collect()
}
/// The two sides as they are chosen. None: a hero's talents are not read yet.
fn chosen_sides(engine: &Engine) -> Option<Set> {
    let lab = &engine.lab;
    let ground = ground(engine);
    let (mut commands, mut heroes, mut names) = (Vec::new(), Vec::new(), [Vec::new(), Vec::new()]);
    for side in 0..2 {
        let level = lab.levels[side];
        let all: Vec<(usize, &engine_ui::Hero, usize)> = (0..5).filter_map(|k| {
            let place = lab.places[side * 5 + k];
            Some((k, engine_ui::in_the_data(engine, place.hero)?, place.build))
        }).collect();
        for (n, (k, hero, build)) in all.iter().enumerate() {
            let player = (side * 5 + k + 1) as u8;
            let talents = if *build == 0 { Vec::new() } else { chosen(lab.known.get(&hero.id)?.as_ref(), *build, level) };
            let is_front = hero.role == "Боец";
            let at = on_open_ground(engine, stands(&ground, lab.gap, side, n, all.len(), is_front));
            let facing = (ground.way[1].atan2(ground.way[0]).to_degrees() + side as f32 * 180.0).rem_euclid(360.0);
            commands.extend([Command::Hero { player, hero: hero.id.clone(), at, level, talents }, Command::Move { unit: 0, at, facing }]);
            heroes.push(player);
            names[side].push(hero.name.clone());
        }
    }
    Some(Set { called: format!("{} — {}, {}", names[0].join(", "), names[1].join(", "), if is_ours(engine) { ground.name } else { "место на карте" }), commands, heroes })
}
/// All that is on the field makes way for this. The game goes on until all of them stand, then it waits.
fn put(engine: &mut Engine, set: Set) {
    engine.lab.series.stop();
    for player in 1..=10 {
        engine.box_of_sand.led_by_ai[usize::from(player)] = false;
        engine.send(Command::Ai { player, on: false, difficulty: 0 });
    }
    engine.look_at = Some(ground(engine).at);
    let old = (1..=10).filter_map(|player| engine_ui::hero_of_player(engine, player)).collect();
    engine.lab.fight = Fight::Comes { many: set.heroes.len(), old, from: engine.seen().at, since: None };
    engine.lab.rounds = 0;
    engine.lab.called = set.called;
    engine.send(Command::Arrange(set.commands));
    engine.send(Command::Speed(1.0));
    engine.send(Command::Play);
}
/// Whoever is there, by player.
fn there(engine: &Engine) -> Vec<u8> {
    (1..=10).filter(|player| engine_ui::hero_of_player(engine, *player).is_some()).collect()
}
/// Who leads whom from now on: `me` the user, all others the game's AI.
fn leaders(engine: &mut Engine, me: u8) -> Vec<Command> {
    let difficulty = engine.lab.difficulty;
    engine.box_of_sand.difficulty = difficulty;
    there(engine).into_iter().map(|player| {
        engine.box_of_sand.led_by_ai[usize::from(player)] = player != me;
        Command::Ai { player, on: player != me, difficulty }
    }).collect()
}
/// To the first loop of the fight that stands there. What was given to anybody while it stood at that loop belongs to the fight: then the fight begins
/// one loop later, for what was done before a loop is still there when the match goes back to it, and what was done at it is not.
fn to_the_first(engine: &mut Engine) -> Option<u32> {
    let Fight::Stands { at } = engine.lab.fight else { return None };
    if now(engine) == Some(at) && !engine.playing {
        engine.lab.fight = Fight::Stands { at: at + 1 };
        course::go_to(engine, at + 1);
        return Some(at + 1);
    }
    course::back_to(engine, at);
    Some(at)
}
/// The fight begins with these random numbers; the match is at its first loop, or on its way there.
fn let_them(engine: &mut Engine, seed: u32, me: u8) {
    course::in_turn(engine, Command::Seed(seed));
    for command in leaders(engine, me) {
        course::in_turn(engine, command);
    }
}
/// One round to be looked at or played.
fn begin(engine: &mut Engine) {
    if to_the_first(engine).is_none() {
        return;
    }
    engine.lab.rounds += 1;
    let me = if there(engine).contains(&engine.lab.me) { engine.lab.me } else { 0 };
    let seed = engine.lab.rounds;
    let_them(engine, seed, me);
    if me != 0 {
        engine.tactics.player = me;
        let _ = engine_ui::lead(engine, me);
    }
    course::in_turn(engine, Command::Speed(1.0));
    course::in_turn(engine, Command::Play);
}

/// Every picture (engine_ui.rs).
pub fn poll(engine: &mut Engine) {
    carry::poll(engine);
    patches::poll(engine);
    if !on_the_field(engine) {
        return;
    }
    if engine.lab.next.is_some() && is_ours(engine) && engine.is_ready() && !engine.is_preparing() && now(engine).is_some() {
        if let Some(set) = engine.lab.next.take() {
            put(engine, set);
        }
    }
    if engine.lab.open {
        learn(engine);
        effects::poll(engine);
    }
    if let Fight::Comes { many, old, from, since } = engine.lab.fight.clone() {
        let at = engine.seen().at;
        match since {
            None => {
                let new = (1..=10).filter_map(|player| engine_ui::hero_of_player(engine, player)).filter(|tag| !old.contains(tag)).count();
                // who has not come by then does not come: the engine has said why
                if new >= many || at > from + LATE {
                    engine.lab.fight = Fight::Comes { many, old, from, since: Some(at) };
                }
            }
            Some(since) if at >= since + DRESSED => {
                engine.send(Command::Pause);
                engine.lab.fight = Fight::Halts;
            }
            _ => {}
        }
    } else if engine.lab.fight == Fight::Halts && !engine.playing {
        // that loop is the fight's first
        if let Some(at) = now(engine) {
            engine.lab.fight = if there(engine).is_empty() { Fight::None } else { Fight::Stands { at } };
        }
    }
    series::poll(engine);
}

pub fn button(ui: &mut egui::Ui, engine: &mut Engine) {
    if crate::engine_room::is_in(engine) {
        return;
    }
    if kit::icon_button(ui, icons::FLASK, engine.lab.open, true, "Лаборатория боёв", None).clicked() {
        engine.lab.open ^= true;
        if engine.lab.open && engine.lessons.match_.recording {
            engine.lab.page = Page::Carry;
        }
    }
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_ref().filter(|engine| engine.lab.open && engine.stage == Stage::Running && !crate::engine_room::is_in(engine)) else { return };
    let (recording, field) = (engine.lessons.match_.recording, on_the_field(engine));
    let mut open = true;
    kit::window(egui_phosphor::regular::FLASK, "Лаборатория боёв", "fight lab").open(&mut open).resizable(true).default_width(560.0).default_pos([376.0, 72.0]).show(context, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        if !field || recording {
            if let Some(engine) = &mut app.engine {
                carry::page(ui, engine);
            }
            return;
        }
        if app.engine.as_mut().is_some_and(|engine| std::mem::take(&mut engine.lab.goes_over)) {
            app.workspace = crate::Workspace::Tactics;
        }
        if let Some(engine) = &mut app.engine {
            kit::segmented(ui, "fight-lab-page", &mut engine.lab.page, &[(Page::Sides, "Стороны", None), (Page::Effects, "Эффекты", None), (Page::Carry, "Бой из реплея", None), (Page::Series, "Серия", None), (Page::Patches, "Патчи", None)]);
        }
        ui.add_space(2.0);
        match app.engine.as_ref().map(|engine| engine.lab.page) {
            Some(Page::Sides) => sides(ui, app),
            Some(Page::Effects) => effects::page(ui, app),
            Some(Page::Carry) => if let Some(engine) = &mut app.engine { carry::page(ui, engine) },
            Some(Page::Series) => if let Some(engine) = &mut app.engine { series::page(ui, engine) },
            Some(Page::Patches) => return patches::page(ui, app),
            None => {}
        }
        if let Some(engine) = &mut app.engine {
            strip(ui, engine);
        }
    });
    if let Some(engine) = &mut app.engine {
        engine.lab.open &= open;
    }
}

/// The two sides, place by place.
fn sides(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = kit::pal(ui);
    ui.columns(2, |columns| {
        for (side, ui) in columns.iter_mut().enumerate() {
            let color = if side == 0 { p.team_blue } else { p.team_red };
            ui.horizontal(|ui| {
                ui.label(kit::semibold(if side == 0 { "Синие" } else { "Красные" }, 14.0).color(color));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(engine) = &mut app.engine {
                        ui.add(egui::DragValue::new(&mut engine.lab.levels[side]).range(1..=30));
                        ui.label(RichText::new("уровень").size(12.5).color(p.text_secondary));
                    }
                });
            });
            for k in 0..5 {
                place(ui, app, side * 5 + k, color);
            }
        }
    });
    let Some(engine) = &mut app.engine else { return };
    ui.horizontal(|ui| {
        if is_ours(engine) {
            egui::ComboBox::from_id_salt("fight-lab-ground").width(130.0).selected_text(GROUNDS[engine.lab.ground].name).show_ui(ui, |ui| {
                for (k, ground) in GROUNDS.iter().enumerate() {
                    ui.selectable_value(&mut engine.lab.ground, k, ground.name).on_hover_text(ground.says);
                }
            });
        } else {
            ui.label(RichText::new("Место: там, куда смотрит камера").size(12.5).color(p.text_secondary));
        }
        ui.add(egui::Slider::new(&mut engine.lab.gap, 6.0..=36.0).fixed_decimals(0).suffix(" кл.")).on_hover_text("Расстояние между сторонами");
    });
    ui.horizontal(|ui| {
        let any = engine.lab.places.iter().any(|place| place.hero != 0);
        ui.add_enabled_ui(any, |ui| {
            if kit::button(ui, Some(icons::USERS_FOUR), "Расставить", true).on_hover_text("Всё, что стоит на поле, уйдёт").clicked() {
                match chosen_sides(engine) {
                    Some(set) => put(engine, set),
                    None => engine.refused = Some(("Таланты героев ещё читаются. Повторите через секунду".to_owned(), std::time::Instant::now())),
                }
            }
        });
        if kit::button(ui, Some(icons::ARROWS_LEFT_RIGHT), "Поменять стороны", false).clicked() {
            engine.lab.places.rotate_left(5);
            engine.lab.levels.swap(0, 1);
        }
        if any && kit::button(ui, Some(icons::BROOM), "Очистить", false).clicked() {
            engine.lab.places = Default::default();
        }
    });
}
fn place(ui: &mut egui::Ui, app: &mut NativeApp, k: usize, color: Color32) {
    const SIDE: f32 = 34.0;
    let p = kit::pal(ui);
    let Some(now) = app.engine.as_ref().map(|engine| engine.lab.places[k]) else { return };
    let mut new = now;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(SIDE), egui::Sense::hover());
        portrait(ui, app, now.hero, rect, color);
        let name = hero_catalog::hero(now.hero).map_or("Выбрать героя", |hero| hero.name.as_str());
        let chooser = ui.add(egui::Button::new(RichText::new(name).size(13.5).color(if now.hero == 0 { p.text_secondary } else { p.text })).min_size(Vec2::new(118.0, 28.0)));
        egui::Popup::menu(&chooser).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            if let Some(hero) = heroes(ui, app) {
                new = Place { hero, build: usize::from(hero != 0) };
                ui.close();
            }
        });
        let Some(engine) = &app.engine else { return };
        if let Some(talents) = engine_ui::in_the_data(engine, now.hero).and_then(|hero| engine.lab.known.get(&hero.id)) {
            let label = |build: usize| if build == 0 { "без талантов".to_owned() } else { format!("сборка {build}") };
            egui::ComboBox::from_id_salt(("fight-lab-build", k)).width(92.0).selected_text(RichText::new(label(now.build)).size(12.5)).show_ui(ui, |ui| {
                for build in 0..=talents.builds.len() {
                    let row = ui.selectable_value(&mut new.build, build, label(build));
                    if let Some(all) = build.checked_sub(1).and_then(|build| talents.builds.get(build)) {
                        row.on_hover_text(all.join("\n"));
                    }
                }
            }).response.on_hover_text("Сборки из данных игры, ими пользуется её ИИ. Отдельный талант меняется на поле в окне «Таланты»");
        }
    });
    if new != now {
        if let Some(engine) = &mut app.engine {
            engine.lab.places[k] = new;
        }
    }
}
fn portrait(ui: &egui::Ui, app: &NativeApp, hero: usize, rect: egui::Rect, color: Color32) {
    ui.painter().rect_filled(rect, 6.0, Color32::from_black_alpha(90));
    if let Some(picture) = app.hero_portraits.get(hero).and_then(Option::as_ref).filter(|_| hero != 0) {
        let size = picture.size_vec2();
        let part = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1.0, (size.x / size.y).min(1.0)));
        ui.painter().image(picture.id(), rect.shrink(2.0), part, Color32::WHITE);
    }
    ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.5f32, color), egui::StrokeKind::Inside);
}
/// All heroes, with a search; Some(0): nobody.
fn heroes(ui: &mut egui::Ui, app: &mut NativeApp) -> Option<usize> {
    let mut taken = None;
    ui.set_min_width(230.0);
    let engine = app.engine.as_mut()?;
    ui.add(egui::TextEdit::singleline(&mut engine.lab.search).hint_text("Имя героя").desired_width(f32::INFINITY));
    let needle = engine.lab.search.trim().to_lowercase();
    let mut all: Vec<(usize, &hero_catalog::HeroDefinition)> = hero_catalog::heroes().enumerate().map(|(k, hero)| (k + 1, hero)).filter(|(k, _)| engine_ui::in_the_data(engine, *k).is_some()).collect();
    all.retain(|(_, hero)| needle.is_empty() || hero.name.to_lowercase().contains(&needle) || hero.id.to_lowercase().contains(&needle));
    all.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        if needle.is_empty() && kit::menu_item(ui, icons::MINUS, "Никого", None, true).clicked() {
            taken = Some(0);
        }
        for (k, hero) in all {
            if kit::menu_item(ui, icons::USER, &hero.name, None, true).on_hover_text(&hero.role).clicked() {
                taken = Some(k);
            }
        }
    });
    if taken.is_some() {
        engine.lab.search.clear();
    }
    taken
}

/// The run of the fight, on every page.
fn strip(ui: &mut egui::Ui, engine: &mut Engine) {
    let p = kit::pal(ui);
    ui.separator();
    if !is_ours(engine) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("На арене боёв есть поляна, узкий проход, яма и коридор.").size(12.5).color(p.text_secondary));
            if kit::button(ui, Some(icons::MAP_TRIFOLD), "Открыть арену", false).on_hover_text("Начнёт новый матч, расстановка на этой карте уйдёт").clicked() {
                if let Err(why) = engine.start_field(FIELD) {
                    engine.error = Some(why);
                }
            }
        });
    }
    let stands = if let Fight::Stands { at } = engine.lab.fight { Some(at) } else { None };
    match engine.lab.fight {
        Fight::None => {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Начало боя не отмечено.").size(12.5).color(p.text_secondary));
                // whoever was put on the field by hand is a fight too
                if !there(engine).is_empty() && kit::button(ui, Some(icons::FLAG), "Начать с этого места", false).on_hover_text("Бой будет возвращаться сюда").clicked() {
                    engine.send(Command::Pause);
                    engine.lab.called = "расстановка с поля".to_owned();
                    engine.lab.fight = Fight::Halts;
                }
            });
            return;
        }
        Fight::Comes { .. } | Fight::Halts => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Герои выходят на поле…");
            });
            return;
        }
        Fight::Stands { .. } => {}
    }
    let Some(at) = stands else { return };
    ui.label(RichText::new(&engine.lab.called).size(12.5).color(p.text_secondary));
    ui.horizontal(|ui| {
        ui.label("Играю за");
        let there = there(engine);
        let name = |engine: &Engine, player: u8| if player == 0 { "никого, все ИИ".to_owned() } else { hero_catalog::hero(engine_ui::hero_index(engine, player)).map_or(format!("игрок {player}"), |hero| hero.name.clone()) };
        egui::ComboBox::from_id_salt("fight-lab-me").width(150.0).selected_text(name(engine, engine.lab.me)).show_ui(ui, |ui| {
            let mut me = engine.lab.me;
            ui.selectable_value(&mut me, 0, name(engine, 0));
            for player in &there {
                ui.selectable_value(&mut me, *player, name(engine, *player));
            }
            engine.lab.me = me;
        });
        ui.label("ИИ");
        enter::difficulty(ui, "fight-lab-difficulty", &mut engine.lab.difficulty);
    });
    ui.horizontal(|ui| {
        let runs = engine.lab.series.runs();
        ui.add_enabled_ui(!runs, |ui| {
            let again = engine.lab.rounds > 0;
            if kit::button(ui, Some(if again { icons::ARROW_COUNTER_CLOCKWISE } else { icons::SWORD }), if again { "Заново" } else { "Бой" }, true).on_hover_text("С начала боя, ИИ решает заново. Всё, что вы дали героям, пока бой стоял в начале, остаётся").clicked() {
                begin(engine);
            }
            if again && kit::button(ui, Some(icons::ARROW_U_UP_LEFT), "К началу", false).on_hover_text("Герои встанут как перед боем и будут стоять").clicked() {
                course::back_to(engine, at);
            }
        });
    });
}

/// `engine lab ...` of TANK_FIELD_AUTOMATION.
///   open | page sides|effects|carry|series|patches | hero PLAYER UNIT|- [BUILD] | level SIDE N | ground K | gap N | me PLAYER | put | begin | back | field
///   upon ... (effects.rs) | carry ... (carry.rs) | series ... (series.rs) | patches ... (patches.rs)
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    fn number<T: std::str::FromStr>(word: &str) -> Result<T, String> { word.parse().map_err(|_| format!("{word}: not a number")) }
    let words: Vec<&str> = line.split_whitespace().collect();
    match words[..] {
        ["open"] => engine.lab.open ^= true,
        ["page", page] => engine.lab.page = match page { "effects" => Page::Effects, "carry" => Page::Carry, "series" => Page::Series, "patches" => Page::Patches, _ => Page::Sides },
        ["hero", player, unit, ref build @ ..] => {
            let hero = if unit == "-" { 0 } else { hero_catalog::index_by_unit_type(unit) };
            let build = build.first().map_or(Ok(1), |build| number(build))?;
            *engine.lab.places.get_mut(number::<usize>(player)?.wrapping_sub(1)).ok_or("a player from 1 to 10")? = Place { hero, build };
        }
        ["level", side, level] => *engine.lab.levels.get_mut(number::<usize>(side)?).ok_or("0 or 1")? = number(level)?,
        ["ground", k] => engine.lab.ground = number::<usize>(k)?.min(GROUNDS.len() - 1),
        ["gap", gap] => engine.lab.gap = number(gap)?,
        ["me", player] => engine.lab.me = number(player)?,
        ["field"] => engine.start_field(FIELD)?,
        ["put"] => {
            let set = chosen_sides(engine).ok_or("the talents are not read yet")?;
            put(engine, set);
        }
        ["begin"] => {
            if !matches!(engine.lab.fight, Fight::Stands { .. }) {
                return Err("no fight stands".into());
            }
            begin(engine);
        }
        ["back"] => {
            let Fight::Stands { at } = engine.lab.fight else { return Err("no fight stands".into()) };
            course::back_to(engine, at);
        }
        ["upon", ref rest @ ..] => effects::automation(engine, rest)?,
        ["carry", ref rest @ ..] => carry::automation(engine, rest)?,
        ["patches", ref rest @ ..] => patches::automation(engine, rest)?,
        ["series", ref rest @ ..] => series::automation(engine, rest)?,
        _ => return Err(format!("engine lab {line}?")),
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
