//! Heroes chosen in the picture of a replay, as units are in a strategy game: a press on one, a frame pulled over several, Shift for one more, two
//! quick presses for his whole side. What is chosen can be copied as the state of this very moment (Ctrl+C or the right button), to be set up on
//! the arena, or gone through many times without a picture: an engine of its own goes to the moment, the game's AI leads the chosen ones, and it is
//! told how often a side comes out ahead of the other (replay_analytics::rounds). The replay goes on meanwhile.
use super::{ring_at, Layer, View};
use crate::egui::{self, Align, Align2, Color32, FontId, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::engine_lessons::{enter, now, time};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::theme::{self, Palette};
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::ar::{Place, Shape};
use replay_analytics::rounds::{self, Asked, Part, Told};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const ALL: u16 = 0b111_1111_1110;
/// So near to a hero's feet, in points, a press is meant for him: his body stands above them.
const REACH: Vec2 = Vec2::new(34.0, 52.0);

/// A moment and who of it is meant.
#[derive(Clone, Debug, PartialEq)]
struct Copied {
    replay: PathBuf,
    build: u32,
    at: u32,
    chosen: u16,
    /// For people: the map, the time, the heroes.
    said: String,
    when: String,
    names: [String; 11],
    middle: [f32; 2],
}
struct Goes {
    of: Copied,
    run: crate::analysis::run::Rounds,
}
struct Done {
    of: Copied,
    told: Told,
    took: Duration,
}
pub struct Moment {
    /// A bit for each player.
    pub chosen: u16,
    pull: Option<Pos2>,
    /// Whom the menu of the right button is about.
    over: Option<u8>,
    /// Where the small map is in the picture.
    map: Option<Rect>,
    copied: Option<Copied>,
    /// Something was done, and when: told for a while.
    said: Option<(String, Instant)>,
    pub open: bool,
    many: u32,
    seconds: u32,
    difficulty: u8,
    /// What those do who were not chosen.
    others: Part,
    goes: Option<Goes>,
    done: Vec<Done>,
    failed: Option<String>,
}
impl Default for Moment {
    fn default() -> Self {
        Self {
            chosen: 0, pull: None, over: None, map: None, copied: None, said: None, open: false, many: 10, seconds: 20, difficulty: 13, others: Part::Record, goes: None, done: Vec::new(), failed: None,
        }
    }
}
impl Moment {
    /// Another match: the heroes are others.
    pub fn begins_anew(&mut self) {
        (self.chosen, self.pull, self.over) = (0, None, None);
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "chosen": players(self.chosen), "copied": self.copied.as_ref().map(|copied| &copied.said), "open": self.open,
            "goes": self.goes.as_ref().map(|goes| (goes.run.done(), goes.run.waits())), "done": self.done.iter().map(|done| done.told.rounds.len()).collect::<Vec<_>>(), "failed": self.failed,
        })
    }
}
fn players(bits: u16) -> Vec<u8> {
    (1..=10u8).filter(|player| bits >> player & 1 == 1).collect()
}
/// The heroes that stand somewhere, and where their feet are.
fn heroes(engine: &Engine) -> Vec<(u8, u32, [f32; 2])> {
    let seen = engine.seen();
    (1..=10u8)
        .filter_map(|player| {
            let tag = engine_ui::hero_of_player(engine, player)?;
            seen.units.iter().find(|unit| unit.tag == tag && unit.alive).map(|unit| (player, tag, unit.at))
        })
        .collect()
}
/// The hero a press at this place of the picture is meant for.
pub(super) fn hero_at(engine: &Engine, view: &View, at: Pos2) -> Option<u8> {
    let body = |feet: Pos2| Rect::from_min_max(feet - REACH, feet + Vec2::new(REACH.x, 14.0));
    let all = heroes(engine).into_iter().filter_map(|(player, _, place)| Some((player, body(view.at(place)?))));
    all.filter(|one| one.1.contains(at)).min_by(|a, b| a.1.center().distance(at).total_cmp(&b.1.center().distance(at))).map(|one| one.0)
}
pub fn is_on(engine: &Engine) -> bool {
    engine.lessons.match_.recording && !engine.sandbox && !engine.lessons.marks.is_on() && !engine.lessons.choice.is_on() && !crate::map_editor::is_on(engine)
}

/// The rings of the chosen ones, and what the mouse and the keys do. Whether the pointer is taken.
pub fn in_the_picture(ui: &mut egui::Ui, response: &egui::Response, engine: &mut Engine, view: &View, map: Option<Rect>, layer: &mut Layer) -> bool {
    paste(ui, engine);
    engine.ar.moment.map = map;
    if !is_on(engine) {
        engine.ar.moment.pull = None;
        return false;
    }
    let all = heroes(engine);
    for (_, tag, _) in all.iter().filter(|hero| engine.ar.moment.chosen >> hero.0 & 1 == 1) {
        layer.shapes.push(Shape::new(ring_at(Place::unit(*tag, 0.0), 1.35), [0.45, 1.0, 0.55, 1.0]).width(0.10).glow(1.1));
    }
    let feet: Vec<(u8, Pos2)> = all.iter().filter_map(|(player, _, at)| Some((*player, view.at(*at)?))).filter(|(_, at)| view.shown.expand(20.0).contains(*at)).collect();
    let body = |at: Pos2| Rect::from_min_max(at - REACH, at + Vec2::new(REACH.x, 14.0));
    let under = |at: Pos2| feet.iter().filter(|(_, feet)| body(*feet).contains(at)).min_by(|a, b| body(a.1).center().distance(at).total_cmp(&body(b.1).center().distance(at))).map(|one| one.0);
    let free = |at: Pos2| view.shown.contains(at) && at.y > view.shown.top() + view.below && map.is_none_or(|map| !map.contains(at));
    let more = ui.input(|input| input.modifiers.shift || input.modifiers.command);
    let pointer = response.interact_pointer_pos();
    if response.drag_started_by(egui::PointerButton::Primary) {
        engine.ar.moment.pull = ui.input(|input| input.pointer.press_origin()).filter(|at| free(*at));
    }
    let mut taken = false;
    if let (Some(from), Some(to)) = (engine.ar.moment.pull, ui.input(|input| input.pointer.latest_pos())) {
        taken = true;
        let frame = Rect::from_two_pos(from, to).intersect(view.shown);
        let inside = feet.iter().filter(|(_, at)| frame.intersects(Rect::from_min_max(*at - Vec2::new(12.0, 36.0), *at))).fold(0, |all, (player, _)| all | 1 << player);
        let green = Color32::from_rgb(120, 255, 140);
        ui.painter().rect(frame, 2.0, green.gamma_multiply(0.10), Stroke::new(1.5_f32, green), StrokeKind::Inside);
        for (_, at) in feet.iter().filter(|(player, _)| inside >> player & 1 == 1) {
            ui.painter().circle_stroke(*at, 20.0, Stroke::new(1.5_f32, green));
        }
        if !ui.input(|input| input.pointer.primary_down()) {
            let moment = &mut engine.ar.moment;
            moment.pull = None;
            // a frame that is no larger than a tremble is a press
            if frame.size().max_elem() > 6.0 {
                moment.chosen = if more { moment.chosen | inside } else { inside };
            }
        }
        ui.ctx().request_repaint();
    } else if let Some(at) = pointer.filter(|at| free(*at)) {
        let hit = under(at);
        let moment = &mut engine.ar.moment;
        if response.double_clicked() {
            if let Some(player) = hit {
                moment.chosen = feet.iter().filter(|(one, _)| (*one <= 5) == (player <= 5)).fold(0, |all, (player, _)| all | 1 << player);
            }
        } else if response.clicked() {
            moment.chosen = match hit {
                Some(player) if more => moment.chosen ^ 1 << player,
                Some(player) => 1 << player,
                None if more => moment.chosen,
                None => 0,
            };
        } else if response.secondary_clicked() {
            moment.over = hit;
            if let Some(player) = hit.filter(|player| moment.chosen >> player & 1 == 0) {
                moment.chosen = 1 << player;
            }
        }
    }
    if !ui.ctx().wants_keyboard_input() {
        let (copies, leaves, everybody) = ui.input(|input| {
            (input.events.iter().any(|event| matches!(event, egui::Event::Copy)), input.key_pressed(Key::Escape), input.modifiers.command && input.key_pressed(Key::A))
        });
        if copies {
            copy(ui.ctx(), engine);
        }
        if everybody {
            engine.ar.moment.chosen = feet.iter().fold(0, |all, (player, _)| all | 1 << player);
        }
        if leaves {
            engine.ar.moment.chosen = 0;
        }
    }
    // over the small map there is a menu of its own
    if response.hover_pos().is_none_or(free) || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(response)) {
        let mut wants = None;
        egui::Popup::context_menu(response).width(280.0).show(|ui| wants = menu(ui, engine));
        if let Some(wants) = wants {
            does(ui.ctx(), engine, wants);
        }
    }
    taken
}

#[derive(Clone, Copy, PartialEq)]
enum Wants {
    Copy,
    Simulate,
    Arena,
    Around,
    Camera(u8),
    Alone,
    None,
}
fn menu(ui: &mut egui::Ui, engine: &Engine) -> Option<Wants> {
    let moment = &engine.ar.moment;
    let count = moment.chosen.count_ones();
    let when = now(engine).map(|at| time(engine, at)).unwrap_or_default();
    let ready = now(engine).is_some();
    kit::menu_heading(ui, &if count == 0 { format!("{when} · все герои рядом") } else { format!("{when} · выбрано героев: {count}") });
    let mut wants = None;
    if kit::menu_item(ui, icons::COPY, "Скопировать состояние", Some("Ctrl+C"), ready).clicked() {
        wants = Some(Wants::Copy);
    }
    if kit::menu_item(ui, icons::REPEAT, "Запустить симуляцию", Some("Ctrl+V"), ready).clicked() {
        wants = Some(Wants::Simulate);
    }
    if kit::menu_item(ui, icons::SWORD, "Перенести на арену", None, ready).clicked() {
        wants = Some(Wants::Arena);
    }
    ui.separator();
    if let Some(player) = moment.over {
        let name = &engine.lessons.match_.names[usize::from(player)];
        let has = crate::eyes::has(engine, player);
        if kit::menu_item(ui, icons::VIDEO_CAMERA, &format!("{}: {name}", if has { "Убрать камеру" } else { "Своя камера" }), None, true).clicked() {
            wants = Some(Wants::Camera(player));
        }
    }
    if count > 0 && engine.ar.fight.open && kit::menu_item(ui, icons::CUBE_FOCUS, "AR только для выбранных", None, true).clicked() {
        wants = Some(Wants::Alone);
    }
    if kit::menu_item(ui, icons::USERS_THREE, "Выбрать всех рядом", Some("Ctrl+A"), true).clicked() {
        wants = Some(Wants::Around);
    }
    if count > 0 && kit::menu_item(ui, icons::X, "Снять выделение", Some("Esc"), true).clicked() {
        wants = Some(Wants::None);
    }
    wants
}
fn does(context: &egui::Context, engine: &mut Engine, wants: Wants) {
    match wants {
        Wants::Copy => copy(context, engine),
        Wants::Simulate => {
            engine.ar.moment.copied = here(engine);
            simulate(context, engine);
        }
        Wants::Arena => crate::engine_lab::goes_over(engine, players(engine.ar.moment.chosen)),
        Wants::Around => {
            let around = around(engine);
            engine.ar.moment.chosen = around;
        }
        Wants::Camera(player) => crate::eyes::turn(engine, player),
        Wants::Alone => engine.ar.fight.chosen = engine.ar.moment.chosen,
        Wants::None => engine.ar.moment.chosen = 0,
    }
}
/// Who stands about the middle of the picture: as far as the game's own camera sees to a side.
fn around(engine: &Engine) -> u16 {
    let middle = engine.shared.talk.cameras().shown.at;
    heroes(engine).iter().filter(|(_, _, at)| (at[0] - middle[0]).hypot(at[1] - middle[1]) <= 22.0).fold(0, |all, (player, _, _)| all | 1 << player)
}
/// This moment with the chosen ones; nobody chosen: with those around.
fn here(engine: &mut Engine) -> Option<Copied> {
    let at = now(engine)?;
    let chosen = match engine.ar.moment.chosen {
        0 => around(engine),
        chosen => chosen,
    };
    let places: Vec<[f32; 2]> = heroes(engine).into_iter().filter(|hero| chosen >> hero.0 & 1 == 1).map(|hero| hero.2).collect();
    if places.is_empty() {
        engine.ar.moment.said = Some(("Рядом нет живых героев".to_owned(), Instant::now()));
        return None;
    }
    let names = engine.lessons.match_.names.clone();
    let who = players(chosen).into_iter().map(|player| names[usize::from(player)].clone()).collect::<Vec<_>>().join(", ");
    let when = time(engine, at);
    Some(Copied {
        replay: engine.lessons.match_.replay.clone(),
        build: crate::replay_passport::own_build(),
        at,
        chosen,
        said: format!("{}, {when}: {who}", engine.map_title().unwrap_or_else(|| "Реплей".to_owned())),
        when,
        names,
        middle: [0, 1].map(|k| places.iter().map(|at| at[k]).sum::<f32>() / places.len() as f32),
    })
}
fn copy(context: &egui::Context, engine: &mut Engine) {
    let Some(copied) = here(engine) else { return };
    // what is in the clipboard are words for people; the state itself is kept here and in a file
    context.copy_text(copied.said.clone());
    engine.ar.moment.said = Some((format!("Скопировано: {}, героев {}", copied.when, copied.chosen.count_ones()), Instant::now()));
    let only = players(copied.chosen);
    engine.ar.moment.copied = Some(copied);
    crate::engine_lab::copy(engine, only, |_| {});
}
/// Ctrl+V with what was copied here: in a replay it is simulated, on the arena it is set up.
fn paste(ui: &egui::Ui, engine: &mut Engine) {
    if ui.ctx().wants_keyboard_input() || crate::map_editor::is_on(engine) {
        return;
    }
    let ours = |text: &str| engine.ar.moment.copied.as_ref().is_some_and(|copied| copied.said == text.trim());
    if !ui.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Paste(text) if ours(text)))) {
        return;
    }
    if engine.lessons.match_.recording {
        simulate(ui.ctx(), engine);
    } else {
        crate::engine_lab::paste(engine);
    }
}
fn simulate(context: &egui::Context, engine: &mut Engine) {
    let moment = &mut engine.ar.moment;
    moment.open = true;
    moment.failed = None;
    let Some(of) = moment.copied.clone().filter(|_| moment.goes.is_none()) else { return };
    let part = |player: u8| if of.chosen >> player & 1 == 1 { Part::Ai } else { moment.others };
    let asked = Asked {
        at: of.at, seconds: moment.seconds, rounds: moment.many, difficulty: moment.difficulty, parts: (1..=10).map(part).collect(), image: replay_analytics::lab::image_of(of.build),
    };
    let context = context.clone();
    match crate::analysis::run::Rounds::start(&of.replay, of.build, &asked, move || context.request_repaint()) {
        Ok(run) => moment.goes = Some(Goes { of, run }),
        Err(why) => moment.failed = Some(why),
    }
}

/// Over the picture at its lower edge: the chosen ones and what can be done with them, or that something was copied.
pub fn bar(context: &egui::Context, app: &mut NativeApp, picture: Rect) {
    let Some(engine) = &app.engine else { return };
    let told = engine.ar.moment.said.as_ref().filter(|said| said.1.elapsed() < Duration::from_secs(4)).map(|said| said.0.clone());
    let chosen = if is_on(engine) { engine.ar.moment.chosen & ALL } else { 0 };
    if chosen == 0 && told.is_none() || app.alone.on() {
        return;
    }
    if told.is_some() {
        context.request_repaint_after(Duration::from_millis(300));
    }
    let p = ui::palette_of(app);
    let who = players(chosen);
    let faces: Vec<_> = who.iter().map(|player| engine_ui::picture(context, app, u32::from(*player), false)).collect();
    let lives: Vec<_> = who.iter().map(|player| engine_ui::life(app, u32::from(*player))).collect();
    let Some(engine) = &mut app.engine else { return };
    let mut wants = None;
    let id = egui::Id::new("chosen heroes");
    // in the middle, but beside the small map as long as there is room
    let half = context.memory(|memory| memory.area_rect(id)).map_or(0.0, |rect| rect.width() / 2.0);
    let edge = engine.ar.moment.map.filter(|map| map.center().x > picture.center().x).map_or(picture.right(), |map| map.left());
    let middle = picture.center().x.min(edge - 10.0 - half).max(picture.left() + 10.0 + half);
    egui::Area::new(id).order(egui::Order::Middle).pivot(Align2::CENTER_BOTTOM).fixed_pos(Pos2::new(middle, picture.bottom() - 12.0)).show(context, |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (k, player) in who.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(36.0, 42.0), Sense::click());
                    let face = Rect::from_min_size(rect.min, Vec2::splat(36.0));
                    if let Some(texture) = faces[k] {
                        egui::Image::new((texture, face.size())).corner_radius(5).paint_at(ui, face);
                    }
                    ui.painter().rect_stroke(face, 5.0, Stroke::new(1.5_f32, ui::team_color(&p, *player <= 5)), StrokeKind::Inside);
                    if let Some([life, most]) = lives[k] {
                        let part = if most > 0.0 { (life / most).clamp(0.0, 1.0) } else { 0.0 };
                        let track = Rect::from_min_max(Pos2::new(face.left(), face.bottom() + 2.0), rect.max);
                        ui.painter().rect_filled(track, 2.0, p.control);
                        ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * part, track.height())), 2.0, kit::mix(p.danger, p.success, part));
                    }
                    if kit::tip(response, &engine.lessons.match_.names[usize::from(*player)], None, Some("Щелчок: убрать из группы")).clicked() {
                        engine.ar.moment.chosen ^= 1 << player;
                    }
                }
                if !who.is_empty() {
                    ui.add_space(4.0);
                    if kit::icon_button(ui, icons::COPY, false, true, "Скопировать состояние", Some("Ctrl+C")).clicked() {
                        wants = Some(Wants::Copy);
                    }
                    if kit::button(ui, Some(icons::REPEAT), "Симуляция", true).clicked() {
                        wants = Some(Wants::Simulate);
                    }
                    if kit::icon_button(ui, icons::SWORD, false, true, "Перенести на арену", None).clicked() {
                        wants = Some(Wants::Arena);
                    }
                    if kit::icon_button(ui, icons::X, false, true, "Снять выделение", Some("Esc")).clicked() {
                        wants = Some(Wants::None);
                    }
                }
                if let Some(told) = &told {
                    ui.label(RichText::new(format!("{}  {told}", icons::CHECK)).size(13.0).color(p.text));
                }
            });
        });
    });
    if let Some(wants) = wants {
        does(context, engine, wants);
    }
}

/// The simulation: what is asked for, how far it is, and what came of it.
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    follow(app);
    if !app.engine.as_ref().is_some_and(|engine| engine.ar.moment.open) {
        return;
    }
    let same = |engine: &Engine, of: &Copied| engine.lessons.match_.replay == of.replay;
    let faces: Vec<Option<egui::TextureId>> = (1..=10).map(|player| engine_ui::picture(context, app, player, false)).collect();
    let Some(engine) = &mut app.engine else { return };
    let (mut open, mut go, mut halt, mut show, mut gone) = (true, false, false, None::<usize>, None::<usize>);
    kit::window(icons::REPEAT, "Симуляция боя", "moment simulation").open(&mut open).resizable(false).default_width(420.0).default_pos(Pos2::new(384.0, 150.0)).show(context, |ui| {
        let p = kit::pal(ui);
        ui.set_width(420.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        let can_show = engine.ar.moment.copied.as_ref().is_some_and(|of| same(engine, of));
        let moment = &mut engine.ar.moment;
        match &moment.copied {
            Some(of) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(icons::CLOCK).color(p.accent));
                    ui.label(kit::semibold(&of.said, 13.5).color(p.text));
                });
            }
            None => {
                ui.label(RichText::new("Выберите героев в картинке: щелчок, рамка или Shift. Затем Ctrl+C и Ctrl+V, либо правая кнопка мыши.").size(13.0).color(p.text_secondary));
            }
        }
        let word = |ui: &mut egui::Ui, text: &str| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(84.0, 28.0), Sense::hover());
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, text, FontId::proportional(13.5), p.text_secondary);
        };
        ui.horizontal(|ui| {
            word(ui, "Прогонов");
            kit::segmented(ui, "moment-many", &mut moment.many, &[(5, "5", None), (10, "10", None), (30, "30", None), (100, "100", None)]);
        });
        ui.horizontal(|ui| {
            word(ui, "Длина");
            kit::segmented(ui, "moment-seconds", &mut moment.seconds, &[(10, "10 с", None), (20, "20 с", None), (30, "30 с", None), (45, "45 с", None)]);
        });
        ui.horizontal(|ui| {
            word(ui, "Выбранные");
            enter::difficulty(ui, "moment-difficulty", &mut moment.difficulty);
        });
        ui.horizontal(|ui| {
            word(ui, "Остальные");
            kit::segmented(ui, "moment-others", &mut moment.others, &[(Part::Record, "По записи", None), (Part::Ai, "Тоже ИИ", None), (Part::Away, "Убрать", None)]);
        });
        match &moment.goes {
            Some(goes) => {
                let (done, all, _) = goes.run.done().unwrap_or((0, 0, String::new()));
                let share = if all == 0 { 0.0 } else { done as f32 / all as f32 };
                let text = match goes.run.waits() {
                    Some(why) => why,
                    None if all == 0 || done == 0 => "Движок идёт к этому моменту…".to_owned(),
                    None => format!("Прогон {} из {}", done.min(all - 1), all - 1),
                };
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.add(egui::ProgressBar::new(share).desired_width(300.0).desired_height(6.0).fill(p.accent));
                        ui.label(RichText::new(format!("{text}  ·  {}", clock(goes.run.begun.elapsed()))).size(12.5).color(p.text_secondary));
                    });
                    halt = kit::button(ui, Some(icons::STOP), "Стоп", false).clicked();
                });
                if let Some(told) = goes.run.told().filter(|told| !told.rounds.is_empty()) {
                    result(ui, &goes.of, &told, &faces, &p);
                }
                ui.ctx().request_repaint_after(Duration::from_millis(400));
            }
            None => {
                ui.add_enabled_ui(moment.copied.is_some(), |ui| go = kit::button(ui, Some(icons::PLAY), "Запустить", true).on_hover_text("Идёт в фоне: реплей можно смотреть дальше").clicked());
            }
        }
        if let Some(why) = &moment.failed {
            ui.label(RichText::new(why).size(12.5).color(p.danger));
        }
        egui::ScrollArea::vertical().id_salt("moment results").max_height(360.0).show(ui, |ui| {
            for (k, done) in moment.done.iter().enumerate().rev() {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(kit::semibold(format!("{} · {} по {} с", done.of.when, runs(done.told.rounds.len()), done.told.asked.seconds), 13.0).color(p.text));
                    ui.label(RichText::new(clock(done.took)).size(12.0).color(p.text_tertiary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if kit::icon_button_sized(ui, icons::X, 24.0, false, true, "Убрать", None, None).clicked() {
                            gone = Some(k);
                        }
                        if can_show && kit::icon_button_sized(ui, icons::MAP_PIN, 24.0, false, true, "К этому моменту", None, None).clicked() {
                            show = Some(k);
                        }
                    });
                });
                result(ui, &done.of, &done.told, &faces, &p);
            }
        });
    });
    let moment = &mut engine.ar.moment;
    moment.open &= open;
    if halt {
        // what is done so far is worth something
        if let Some(goes) = moment.goes.take() {
            keep(moment, goes);
        }
    }
    let place = show.and_then(|k| moment.done.get(k)).filter(|done| engine.lessons.match_.replay == done.of.replay).map(|done| (done.of.at, done.of.middle, done.of.chosen));
    if let Some(k) = gone {
        moment.done.remove(k);
    }
    if go {
        simulate(context, engine);
    }
    if let Some((at, middle, chosen)) = place {
        engine.ar.moment.chosen = chosen;
        engine.send(hots_play::play::live::Command::Pause);
        engine.send(hots_play::play::live::Command::Seek(at));
        engine.look_at = Some(middle);
    }
}
fn runs(many: usize) -> String {
    let word = match (many % 10, many % 100) {
        (_, 11..=14) => "прогонов",
        (1, _) => "прогон",
        (2..=4, _) => "прогона",
        _ => "прогонов",
    };
    format!("{many} {word}")
}
fn clock(long: Duration) -> String {
    format!("{}:{:02}", long.as_secs() / 60, long.as_secs() % 60)
}
fn keep(moment: &mut Moment, goes: Goes) {
    if let Some(told) = goes.run.told().filter(|told| !told.rounds.is_empty()) {
        moment.done.push(Done { of: goes.of, told, took: goes.run.begun.elapsed() });
        if moment.done.len() > 8 {
            moment.done.remove(0);
        }
    }
}
/// A run that has ended is put to the others, also while the window is closed.
fn follow(app: &mut NativeApp) {
    let Some(engine) = &mut app.engine else { return };
    let moment = &mut engine.ar.moment;
    let Some(ended) = moment.goes.as_ref().and_then(|goes| goes.run.ended()) else { return };
    let Some(goes) = moment.goes.take() else { return };
    if let Err(why) = ended {
        moment.failed = Some(why);
    }
    moment.said = Some((format!("Симуляция готова: {}", goes.of.when), Instant::now()));
    keep(moment, goes);
}
/// How many of these the fight was over for: they went so far from where it began.
const LEFT: f32 = 25.0;

fn result(ui: &mut egui::Ui, of: &Copied, told: &Told, faces: &[Option<egui::TextureId>], p: &Palette) {
    let many = told.rounds.len();
    let won = |side: usize| told.rounds.iter().filter(|round| round.winner() == Some(side)).count();
    let (blue, red) = (won(0), won(1));
    let even = many - blue - red;
    // the shares
    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let mut left = bar.left();
    for (count, color) in [(blue, p.team_blue), (even, p.text_tertiary), (red, p.team_red)] {
        let wide = bar.width() * count as f32 / many as f32;
        if count > 0 {
            let part = Rect::from_min_size(Pos2::new(left, bar.top()), Vec2::new((wide - 1.5).max(1.0), bar.height()));
            ui.painter().rect_filled(part, 4.0, color);
            ui.painter().text(part.center(), Align2::CENTER_CENTER, count, FontId::new(12.5, theme::semibold()), Color32::WHITE);
        }
        left += wide;
    }
    let [low, high] = rounds::bounds(blue as f32 + even as f32 / 2.0, many);
    let sure = if low > 0.5 { ("Синие сильнее", p.team_blue) } else if high < 0.5 { ("Красные сильнее", p.team_red) } else { ("Преимущество не доказано", p.text) };
    ui.horizontal_wrapped(|ui| {
        ui.label(kit::semibold(sure.0, 14.0).color(sure.1));
        ui.label(RichText::new(format!("доля побед синих от {:.0} до {:.0} %", low * 100.0, high * 100.0)).size(12.5).color(p.text_secondary));
    });
    if let Some(recorded) = &told.recorded {
        let mean = |team: usize| format!("{:.1}", told.rounds.iter().map(|round| round.dead(team)).sum::<u32>() as f32 / many as f32).replace('.', ",");
        let text = format!("В матче за это время погибло: синих {}, красных {}. В среднем у ИИ: {} и {}", recorded.dead(0), recorded.dead(1), mean(0), mean(1));
        ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
    }
    // each of them: what he did in the match and what the AI does with him
    egui::Grid::new(("moment heroes", of.at, many, told.asked.seconds)).num_columns(5).spacing([14.0, 4.0]).show(ui, |ui| {
        for title in ["", "урон в матче", "урон у ИИ", "гибнет", "жизнь в конце"] {
            ui.label(RichText::new(title).size(11.5).color(p.text_tertiary));
        }
        ui.end_row();
        for player in players(of.chosen) {
            let k = usize::from(player) - 1;
            let mean = |what: &dyn Fn(&rounds::Round) -> f32| told.rounds.iter().map(what).sum::<f32>() / many as f32;
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                if let Some(texture) = faces.get(k).copied().flatten() {
                    egui::Image::new((texture, rect.size())).corner_radius(4).paint_at(ui, rect);
                }
                ui.label(RichText::new(&of.names[k + 1]).size(12.5).color(ui::team_color(p, player <= 5)));
            });
            let number = |ui: &mut egui::Ui, text: String| ui.label(RichText::new(text).size(12.5).color(p.text));
            number(ui, told.recorded.as_ref().map_or("—".to_owned(), |round| format!("{:.0}", round.damage[k])));
            number(ui, format!("{:.0}", mean(&|round| round.damage[k])));
            number(ui, format!("{:.0} %", mean(&|round| f32::from(u8::from(round.fell[k] > 0))) * 100.0));
            // who has gone away does not fight: with him the count is not about this fight
            let away = told.rounds.iter().filter(|round| round.lives[k] > 0.0 && round.at.get(k).is_some_and(|at| (at[0] - of.middle[0]).hypot(at[1] - of.middle[1]) > LEFT)).count();
            number(ui, format!("{:.0} %{}", mean(&|round| round.lives[k]) * 100.0, if away * 2 > many { ", ушёл" } else { "" }));
            ui.end_row();
        }
    });
}

/// moment choose <player> ... | none | copy | simulate [rounds seconds] | arena | others record|ai|away | open on|off
pub fn automation(context: &egui::Context, engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        ["none"] => engine.ar.moment.chosen = 0,
        ["choose", players @ ..] => {
            engine.ar.moment.chosen = players.iter().try_fold(0u16, |all, player| player.parse::<u16>().ok().filter(|player| (1..=10).contains(player)).map(|player| all | 1 << player)).ok_or("players go from 1 to 10")?;
        }
        ["copy"] => copy(context, engine),
        ["paste"] => {
            if engine.lessons.match_.recording { simulate(context, engine) } else { crate::engine_lab::paste(engine); }
        }
        ["simulate", rest @ ..] => {
            if let [many, seconds] = rest {
                (engine.ar.moment.many, engine.ar.moment.seconds) = (many.parse().map_err(|_| "how many")?, seconds.parse().map_err(|_| "seconds")?);
            }
            does(context, engine, Wants::Simulate);
        }
        ["arena"] => does(context, engine, Wants::Arena),
        ["others", who] => {
            engine.ar.moment.others = match *who {
                "record" => Part::Record,
                "ai" => Part::Ai,
                "away" => Part::Away,
                _ => return Err("record, ai or away".to_owned()),
            }
        }
        ["open", on] => engine.ar.moment.open = *on == "on",
        _ => return Err("moment what?".to_owned()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_chosen_are_told_by_their_players() {
        assert_eq!(players(1 << 1 | 1 << 6 | 1 << 10), [1, 6, 10]);
        assert_eq!(players(ALL).len(), 10);
    }
    #[test]
    fn a_number_has_its_word() {
        assert_eq!([1, 2, 5, 11, 21, 104].map(runs), ["1 прогон", "2 прогона", "5 прогонов", "11 прогонов", "21 прогон", "104 прогона"]);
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
