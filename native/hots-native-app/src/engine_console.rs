//! The panel below the engine's picture: the run of the match (pause, speed, the way through it), the hero that is led with its
//! abilities and talents, and the window of the sandbox where heroes and units are put, changed and taken away. All values are the
//! engine's own (engine_ui.rs asks for them), every press is a command of play/live.rs.

use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::engine_ui::{self, Aim};
use crate::engine_view::{Engine, Stage};
use crate::ui::{self, kit};
use crate::{theme, NativeApp};
use egui_phosphor::regular as icons;
use hots_play::play::{live::Command, surface::look::Unit};

/// 1 = 16 loops a second (play/live.rs).
const LOOPS: f32 = 16.0;


/// What the user has set in the sandbox's window and has not sent yet, or what the engine does not tell.
#[derive(Clone, Debug)]
pub struct Sandbox {
    pub open: bool,
    talents: bool,
    level: Option<u8>,
    life: Option<f32>,
    energy: Option<f32>,
    /// By player: the AI leads the hero.
    pub led_by_ai: [bool; 11],
    pub difficulty: u8,
    count: i32,
    quest: String,
    search: String,
    owner: u8,
    /// Of gates and walls: 2 the fort's, 3 the keep's; and which of the walls' directions.
    tier: u8,
    turn: u8,
    file: String,
}
impl Sandbox {
    /// The windows go; false: there were none.
    pub fn close(&mut self) -> bool {
        std::mem::take(&mut self.open) | std::mem::take(&mut self.talents)
    }
    /// Something of it is to be clicked.
    pub fn is_open(&self) -> bool {
        self.open || self.talents
    }
    pub fn set_talents(&mut self, open: bool) { self.talents = open; }
    pub fn turn_talents(&mut self) {
        self.talents ^= true;
    }
}
impl Default for Sandbox {
    fn default() -> Self {
        Self {
            open: false, talents: false, level: None, life: None, energy: None, led_by_ai: [false; 11], difficulty: 13, count: 10,
            quest: String::new(), search: String::new(), owner: RED_TROOPS, tier: 2, turn: 0, file: "расстановка".to_owned(),
        }
    }
}
/// ailib_h.galaxy, libAIAI_ge_HeroAIDifficulty_...
const DIFFICULTIES: [(u8, &str); 7] = [
    (7, "Очень лёгкий"), (9, "Лёгкий"), (11, "Средний"), (12, "Очень сложный"), (13, "Элитный"), (5, "Режим пробы, враг"), (6, "Режим пробы, союзник"),
];

/// The players of the two sides' buildings and troops.
const BLUE_TROOPS: u8 = 11;
const RED_TROOPS: u8 = 12;
/// What is put with a press: the button's word and the unit in the game's data (its types: .codex-local/engine-live/match.hsim.types.json).
pub const THINGS: [(&str, &[(&str, &str)]); 3] = [
    ("Постройки", &[
        ("Форт", "TownTownHallL2"), ("Крепость", "TownTownHallL3"), ("Ядро", "KingsCore"), ("Башня форта", "TownCannonTowerL2Standalone"),
        ("Башня крепости", "TownCannonTowerL3Standalone"), ("Колодец форта", "TownMoonwellL2"), ("Колодец крепости", "TownMoonwellL3"),
    ]),
    ("Миньоны", &[("Мечник", "FootmanMinion"), ("Стрелок", "RangedMinion"), ("Маг", "WizardMinion"), ("Катапульта", "CatapultMinion"), ("Манекен героя", "TargetHeroDummy")]),
    ("Наёмники", &[
        ("Осадный великан", "MercLanerSiegeGiant"), ("Рыцарь", "MercLanerMeleeKnight"), ("Маг рыцарей", "MercLanerRangedMage"), ("Сапёр", "MercGoblinSapperLaner"),
        ("Призыватель", "MercSummonerLaner"), ("Страж", "MercLanerSentinel"),
    ]),
];
/// The gates' directions as the data names them: across, along, from below left to above right, from below right to above left.
const GATES: [(&str, &str); 4] = [("Ворота ─", "Horizontal"), ("│", "Vertical"), ("╱", "BLUR"), ("╲", "BRUL")];
/// TownWallRadial0 and on: a turn in so many steps.
const WALLS: u8 = 24;

/// A loop in the game's own time, written as the game writes it at the top: whole seconds, below 0 before the gates open. None as long
/// as the match's script has not set its timers: the game shows 00:00 then.
fn time(engine: &Engine, at: f32) -> Option<String> {
    let seconds = at / LOOPS + engine.clock?;
    let whole = seconds.abs() as u32;
    Some(format!("{}{:02}:{:02}", if seconds < 0.0 { "−" } else { "" }, whole / 60, whole % 60))
}

/// How high the panel is: with the hero in it, or the run of the match alone when the hero's panel is the game's own (engine_hero.rs).
pub fn height(app: &NativeApp) -> f32 {
    if crate::map_editor::screen_is_its(app) {
        return crate::map_editor::STATUS_HEIGHT;
    }
    if app.engine.as_ref().is_some_and(|engine| engine.map.hero_at_its_place()) { 94.0 } else { 204.0 }
}

pub fn show(ui: &mut egui::Ui, app: &mut NativeApp) {
    if crate::map_editor::screen_is_its(app) {
        if let Some(engine) = &mut app.engine {
            crate::map_editor::status(ui, engine);
        }
        return;
    }
    let p = kit::pal(ui);
    kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        let Some(engine) = &mut app.engine else { return };
        if !matches!(engine.stage, Stage::Running) {
            let idle = engine.stage == Stage::Idle;
            let (mut alone, mut whole, mut edits) = (false, false, false);
            ui.vertical_centered(|ui| {
                ui.add_space(((ui.available_height() - 58.0) / 2.0).max(0.0));
                if idle {
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 590.0).max(0.0) / 2.0);
                        whole = kit::button(ui, Some(icons::PLAY), "Играть", true).on_hover_text("Песочница на весь экран").clicked();
                        alone = kit::button(ui, Some(icons::GAME_CONTROLLER), "Песочница", false).clicked();
                        edits = kit::button(ui, Some(icons::PENCIL_RULER), "Редактор карт", false).clicked();
                        if kit::button(ui, Some(icons::FOLDER_OPEN), "Открыть реплей", false).clicked() {
                            app.replay_list_open = true;
                        }
                    });
                }
                ui.label(RichText::new(match engine.stage {
                    Stage::Idle => "В песочнице выберите карту, затем добавляйте героев на поле",
                    Stage::Failed => "Движок остановлен. Перезапустите клиент",
                    _ => "Движок открывает матч…",
                }).size(14.0).color(p.text_secondary));
            });
            if alone {
                crate::engine_ui::open_start(app);
            }
            if edits {
                crate::map_editor::wants_a_map(app);
            }
            if whole {
                crate::engine_play::start(app);
            }
            return;
        }
        app.replay_list_open |= transport(ui, engine);
        if !engine.map.hero_at_its_place() {
            hero(ui, app);
        }
    });
    windows(ui.ctx(), app);
}

/// The same over the picture, when it has the whole screen: the hero, and the run of the match as long as a recording runs.
pub fn over_the_picture(context: &egui::Context, app: &mut NativeApp) {
    let p = ui::palette_of(app);
    let Some(engine) = &app.engine else { return };
    let (recorded, led) = (!engine.sandbox, led(engine).is_some() && !engine.map.hero_at_its_place());
    let lower = crate::engine_hero::above_the_buttons(engine);
    let size = Vec2::new(if recorded { 760.0 } else { 560.0 }, if recorded { 66.0 } else { 0.0 } + if led { 104.0 } else { 0.0 });
    if size.y > 0.0 {
        egui::Area::new(egui::Id::new("engine alone console")).order(egui::Order::Middle).anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -8.0 - lower)).show(context, |ui| {
            kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_max_size(size);
                ui.set_min_size(size);
                if let Some(engine) = app.engine.as_mut().filter(|_| recorded) {
                    app.replay_list_open |= transport(ui, engine);
                }
                if led {
                    hero(ui, app);
                }
            });
        });
    }
    windows(context, app);
}

/// True when another replay is wanted.
fn transport(ui: &mut egui::Ui, engine: &mut Engine) -> bool {
    let p = kit::pal(ui);
    let mut list = false;
    // the whole of it takes as much as it took when it was drawn so: more buttons need more room
    let whole = egui::Id::new(("engine transport", engine.sandbox, engine.map.hero_at_its_place(), engine.loops > 0));
    let needs = ui.data(|data| data.get_temp::<f32>(whole));
    let narrow = needs.is_some_and(|needs| ui.available_width() < needs);
    // still too much: the buttons of what has a window of its own go behind one
    let short = whole.with("short");
    let tight = narrow && ui.data(|data| data.get_temp::<f32>(short)).is_some_and(|needs| ui.available_width() < needs);
    let from = ui.cursor().left();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui.small_button("F9").on_hover_text("Боевой счётчик • начать или остановить замер").clicked(){engine.ar.toggle_meter();}
        let playing = engine.playing;
        if kit::icon_button(ui, if playing { icons::PAUSE } else { icons::PLAY }, playing, true, if playing { "Пауза" } else { "Дальше" }, Some("P")).clicked() {
            engine.send(if playing { Command::Pause } else { Command::Play });
        }
        let at = engine.position().unwrap_or(0.0) as f32;
        let end = (engine.loops as f32).max(at);
        ui.label(kit::semibold(engine.shared.talk.layout().clock.and_then(|_| time(engine, at)).unwrap_or_else(|| "00:00".to_owned()), 15.0).color(p.text));
        // one's own match goes on past the file it began from: it has no length
        if let Some(whole) = time(engine, engine.loops as f32).filter(|_| engine.loops > 0 && at <= engine.loops as f32) {
            ui.label(RichText::new(format!("/ {whole}")).size(13.0).color(p.text_tertiary));
        }
        let mut speed = engine.speed as f32;
        const SPEEDS: [(f32, &str, Option<Color32>); 6] = [(0.25, "¼×", None), (0.5, "½×", None), (1.0, "1×", None), (2.0, "2×", None), (4.0, "4×", None), (8.0, "8×", None)];
        let changed = if narrow {
            let before = speed;
            egui::ComboBox::from_id_salt("engine-speeds").width(52.0).selected_text(SPEEDS.iter().find(|s| s.0 == speed).map_or("", |s| s.1)).show_ui(ui, |ui| {
                for (value, label, _) in SPEEDS {
                    ui.selectable_value(&mut speed, value, label);
                }
            });
            speed != before
        } else {
            kit::segmented(ui, "engine-speed", &mut speed, &SPEEDS)
        };
        if changed {
            engine.send(Command::Speed(f64::from(speed)));
        }
        let left = ui.cursor().left() - from;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let end = ui.max_rect().right();
            ui.spacing_mut().item_spacing.x = 8.0;
            let heros = |ui: &mut egui::Ui, engine: &mut Engine| {
                let own_place = engine.map.hero_at_its_place();
                if kit::icon_button(ui, icons::USER_RECTANGLE, own_place, true, if own_place { "Панель героя: перенести вниз, к полосе" } else { "Панель героя: вернуть на игровое место" }, None).clicked() {
                    engine.map.turn_the_hero();
                }
                if own_place {
                    hero_buttons(ui, engine);
                }
            };
            let windows = |ui: &mut egui::Ui, engine: &mut Engine| {
                if kit::icon_button(ui, icons::SLIDERS_HORIZONTAL, engine.box_of_sand.open, true, "Песочница", None).clicked() {
                    engine.box_of_sand.open ^= true;
                }
                crate::engine_lab::button(ui, engine);
                crate::map_editor::button(ui, engine);
                crate::engine_room::button(ui, engine);
                crate::engine_lessons::buttons(ui, engine);
            };
            if tight {
                let more = kit::icon_button(ui, icons::DOTS_THREE, false, true, "Ещё", None);
                egui::Popup::menu(&more).show(|ui| {
                    ui.horizontal(|ui| {
                        windows(ui, engine);
                        crate::animations::button(ui, engine);
                        heros(ui, engine);
                    });
                });
                crate::ar::panel::buttons(ui, engine);
            } else {
                windows(ui, engine);
                crate::ar::panel::buttons(ui, engine);
                crate::animations::button(ui, engine);
            }
            if !tight {
                heros(ui, engine);
            }
            if kit::icon_button(ui, icons::FOLDER_OPEN, false, true, "Открыть другой реплей", None).clicked() {
                list = true;
            }
            crate::engine_lessons::enter::button(ui, engine, narrow);
            if !tight {
                let takes = left + end - ui.min_rect().left() + 8.0;
                ui.data_mut(|data| data.insert_temp(if narrow { short } else { whole }, takes));
                if (needs.is_none() || narrow) && takes > end - from {
                    ui.ctx().request_discard("the transport does not fit");
                }
            }
        });
    });
    way(ui, engine);
    list
}

/// What the client has beside the game's own panel of the hero.
pub fn hero_buttons(ui: &mut egui::Ui, engine: &mut Engine) {
    let led = led(engine);
    let nobody = "Щёлкните героя на карте или в списке команды: им можно будет управлять";
    if kit::icon_button(ui, icons::TREE_STRUCTURE, engine.box_of_sand.talents, led.is_some(), if led.is_some() { "Таланты героя" } else { nobody }, Some("N")).clicked() {
        engine.box_of_sand.talents ^= true;
    }
    if engine.sandbox && kit::icon_button(ui, icons::ARROW_CLOCKWISE, false, led.is_some(), if led.is_some() { "Сбросить перезарядки, полные здоровье и мана" } else { nobody }, None).clicked() {
        if let Some(unit) = led {
            engine.send(Command::Refresh { player: unit.player });
        }
    }
}

/// The way through the match: a press goes there.
fn way(ui: &mut egui::Ui, engine: &mut Engine) {
    let p = kit::pal(ui);
    let at = engine.position().unwrap_or(0.0) as f32;
    let end = (engine.loops as f32).max(at);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), Vec2::new((rect.width() - 16.0).max(1.0), 6.0));
    let part = |at: Pos2| ((at.x - track.left()) / track.width()).clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.rect_filled(track, 3.0, p.control_hover);
    if engine.loops == 0 {
        return; // how long the match is, is not known: no way to show
    }
    let dragged = response.interact_pointer_pos().map(part);
    if response.dragged() {
        engine.scrub = dragged.map(|share| (share * end) as u32);
        ui.ctx().request_repaint();
    }
    let share = dragged.or(engine.seeking.map(|(to, _)| to as f32 / end)).unwrap_or(at / end.max(1.0)).clamp(0.0, 1.0);
    let x = track.left() + track.width() * share;
    painter.rect_filled(Rect::from_min_max(track.min, Pos2::new(x, track.max.y)), 3.0, p.accent);
    painter.circle(Pos2::new(x, track.center().y), 7.0, Color32::WHITE, Stroke::new(2.0, p.accent));
    if let Some((_, percent)) = engine.seeking {
        painter.text(rect.center(), Align2::CENTER_CENTER, format!("перемотка {percent}%"), FontId::proportional(11.0), p.text);
    }
    crate::engine_lessons::on_the_way(ui, engine, track);
    if let Some(share) = dragged.filter(|_| response.clicked() || response.drag_stopped()) {
        engine.send(Command::Seek((share * end) as u32));
    }
    crate::ar::strip::menu(&response, engine);
    if let Some(at) = response.hover_pos() {
        if let Some(time) = time(engine, part(at) * end) {
            let near = crate::ar::strip::near(engine, track, at.x);
            response.on_hover_ui_at_pointer(|ui| {
                // near the edge a hint is squeezed: these lines are short and stay whole
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.label(kit::semibold(time, 13.0).color(p.text));
                for says in near {
                    ui.label(RichText::new(says).size(12.5).color(p.text_secondary));
                }
            });
        }
    }
}

/// The hero that is led: its picture, life, energy, the buttons of its abilities.
fn hero(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = kit::pal(ui);
    let Some(engine) = &app.engine else { return };
    let seen = engine.seen();
    let led = engine.tactics.unit.and_then(|(tag, _)| seen.units.iter().find(|unit| unit.tag == tag)).copied();
    let Some(unit) = led else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Щёлкните героя на карте или в списке команды: им можно будет управлять").size(13.5).color(p.text_secondary));
        });
        return;
    };
    let accent = ui::team_color(&p, unit.player <= 5);
    let state = engine.tactics.state.clone();
    let card = engine.tactics.card.clone();
    let (aiming, own) = (engine.tactics.aiming, engine.sandbox);
    let hero = engine_ui::hero(app, u32::from(unit.player)).unwrap_or_default();
    let (name, role) = (hero.name.as_str(), hero.role);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        // the hexagon has the sides of the game's frame, 118 to 105
        let (portrait, response) = ui.allocate_exact_size(Vec2::new(110.0, 98.0), Sense::click());
        ui.painter().add(egui::Shape::convex_polygon(ui::hex_points(portrait), Color32::from_rgb(10, 12, 16), Stroke::NONE));
        if let Some(texture) = engine_ui::picture(ui.ctx(), app, u32::from(unit.player), false) {
            // the face is square: the hexagon shows its middle
            ui::paint_hex_image(ui.painter(), texture, portrait, Color32::WHITE);
        }
        match ui::hud_texture_id(ui.ctx(), app, if response.hovered() { "portrait-frame-hover" } else { "portrait-frame" }) {
            Some(frame) => {
                ui.painter().image(frame, portrait, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                ui.painter().add(egui::Shape::closed_line(ui::hex_points(portrait), Stroke::new(3.0, accent)));
            }
        }
        let plate = Rect::from_center_size(Pos2::new(portrait.center().x, portrait.bottom() - 6.0), Vec2::new(34.0, 19.0));
        ui.painter().rect(plate, 4.0, Color32::from_rgba_premultiplied(8, 10, 14, 235), Stroke::new(1.0, p.gold), egui::StrokeKind::Inside);
        ui.painter().text(plate.center(), Align2::CENTER_CENTER, state.level.to_string(), FontId::new(12.5, theme::semibold()), Color32::from_rgb(250, 232, 180));
        if kit::tip(response, name, Some("Пробел"), Some("Щелчок: камера к герою.")).clicked() {
            if let Some(engine) = &mut app.engine {
                engine.focus = Some(unit.tag);
            }
        }
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(kit::semibold(name, 15.0).color(p.text));
                ui.label(RichText::new(role).size(12.0).color(p.text_secondary));
            });
            let mut bar = |value: f32, most: f32, height: f32, key: &'static str, fallback: Color32| {
                if most > 0.0 {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, height), Sense::hover());
                    ui::paint_vital_bar(ui, app, rect, value / most, key, Color32::WHITE, fallback, Some(format!("{value:.0} / {most:.0}")));
                }
            };
            bar(unit.life, unit.life_max, 15.0, "bar-health", Color32::from_rgb(59, 172, 87));
            bar(unit.energy, unit.energy_max, 11.0, "bar-mana", Color32::from_rgb(57, 132, 218));
            ui.add_space(1.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for k in engine_ui::shown_buttons(&card, &state) {
                    if ability(ui, app, &card[k], unit.player, state.buttons.get(k).copied().unwrap_or_default(), aiming == Some(k), own) {
                        if let Some(engine) = &mut app.engine {
                            let queued = ui.input(crate::engine_keys::queued);
                            engine_ui::press_button(engine, k, queued);
                        }
                    }
                }
                ui.add_space(6.0);
                let Some(engine) = &mut app.engine else { return };
                if kit::icon_button_sized(ui, icons::TREE_STRUCTURE, 40.0, engine.box_of_sand.talents, true, "Таланты", None, None).clicked() {
                    engine.box_of_sand.talents ^= true;
                }
                if own && kit::icon_button_sized(ui, icons::ARROW_CLOCKWISE, 40.0, false, true, "Сбросить перезарядки, полные здоровье и мана", None, None).clicked() {
                    engine.send(Command::Refresh { player: unit.player });
                }
            });
        });
    });
}

/// One button of the command card, in the game's own frame. True when it is pressed.
fn ability(ui: &mut egui::Ui, app: &mut NativeApp, button: &engine_ui::Button, player: u8, ready: hots_play::play::surface::look::Ready, aiming: bool, own: bool) -> bool {
    const SIDE: f32 = 46.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIDE), Sense::click());
    let painter = ui.painter_at(rect.expand(2.0));
    let inner = rect.shrink(4.0);
    ui::paint_command_card_mask(&painter, inner, Color32::BLACK);
    if let Some(icon) = ui::ability_icon_id(ui.ctx(), app, &button.icon) {
        ui::paint_command_card_image(&painter, icon, inner, Color32::WHITE);
    }
    let key = if !ready.enabled { "ability-disabled" } else if aiming || response.hovered() { "ability-hover" } else { "ability-normal" };
    let frame = ui::hud_texture_id(ui.ctx(), app, key);
    ui::paint_command_card_frame(&painter, frame, rect);
    if ready.enabled && !ready.paid {
        ui::paint_command_card_mask(&painter, inner, Color32::from_rgba_unmultiplied(40, 70, 190, 110));
    }
    let spent = ready.charges.is_none_or(|(left, _)| left == 0);
    if ready.cooldown > 0.0 && spent {
        ui::paint_command_card_mask(&painter, inner, Color32::from_black_alpha(155));
        let text = if ready.cooldown < 10.0 { format!("{:.1}", ready.cooldown) } else { format!("{:.0}", ready.cooldown) };
        painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(14.0), Color32::WHITE);
    }
    let hotkey = crate::engine_keys::label(&button.slot);
    let plate = Rect::from_center_size(rect.left_top() + Vec2::splat(9.0), Vec2::new(16.0, 15.0));
    painter.rect_filled(plate, 3.0, Color32::from_rgba_premultiplied(6, 8, 12, 225));
    painter.text(plate.center(), Align2::CENTER_CENTER, &hotkey, FontId::new(11.0, theme::semibold()), Color32::WHITE);
    if let Some((left, _)) = ready.charges {
        painter.circle_filled(rect.right_top() + Vec2::new(-8.0, 8.0), 8.0, Color32::from_black_alpha(210));
        painter.text(rect.right_top() + Vec2::new(-8.0, 8.0), Align2::CENTER_CENTER, left.to_string(), FontId::monospace(10.0), Color32::WHITE);
    }
    let response = response.on_hover_ui(|ui| {
        if let Some(engine) = &mut app.engine {
            crate::engine_hero::show_tip(ui, engine, &button.face, player, &hotkey);
        }
        if !own {
            ui.label(RichText::new("Идёт запись. Чтобы играть самому, включите «Свои приказы»").small().weak());
        }
    });
    own && response.clicked()
}

fn windows(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = &app.engine else { return };
    let mut sand = engine.box_of_sand.clone();
    if sand.talents {
        talents(context, app, &mut sand);
    }
    if sand.open {
        sandbox(context, app, &mut sand);
    }
    if let Some(engine) = &mut app.engine {
        engine.box_of_sand = sand;
    }
    crate::engine_lessons::windows(context, app);
    crate::engine_lab::window(context, app);
    crate::animations::window(context, app);
    crate::engine_room::window(context, app);
}

fn led(engine: &Engine) -> Option<Unit> {
    let (tag, _) = engine.tactics.unit?;
    engine.seen().units.iter().find(|unit| unit.tag == tag).copied()
}

fn talents(context: &egui::Context, app: &mut NativeApp, sand: &mut Sandbox) {
    let Some(engine) = &app.engine else { return };
    let Some(unit) = led(engine) else { return };
    let (tree, state, own) = (engine.tactics.tree.clone(), engine.tactics.state.clone(), engine.sandbox);
    let name = engine_ui::hero(app, u32::from(unit.player)).unwrap_or_default().name;
    let mut commands = Vec::new();
    let mut open = true;
    kit::window(egui_phosphor::regular::TREE_STRUCTURE, format!("Таланты · {name}"), "engine talents").open(&mut open).default_width(420.0).show(context, |ui| {
        let p = kit::pal(ui);
        for tier in 1..=7u8 {
            let row: Vec<_> = tree.iter().filter(|talent| talent.tier == tier).collect();
            let Some(level) = row.first().map(|talent| talent.level) else { continue };
            let unlocked = state.level >= i32::from(level);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (badge, _) = ui.allocate_exact_size(Vec2::new(34.0, 46.0), Sense::hover());
                ui.painter().text(badge.center(), Align2::CENTER_CENTER, level.to_string(), FontId::new(17.0, theme::semibold()), if unlocked { p.gold } else { p.text_tertiary });
                for talent in &row {
                    let taken = state.talents.contains(&talent.name);
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
                    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    if let Some(icon) = ui::ability_icon_id(ui.ctx(), app, &talent.icon) {
                        ui.painter().image(icon, rect.shrink(5.0), whole, if taken || unlocked { Color32::WHITE } else { Color32::from_gray(70) });
                    }
                    if let Some(frame) = ui::hud_texture_id(ui.ctx(), app, if taken { "talent-chosen" } else if unlocked { "talent-available" } else { "talent-unavailable" }) {
                        ui.painter().image(frame, rect, whole, Color32::WHITE);
                    }
                    let response = response.on_hover_ui(|ui| {
                        if let Some(engine) = &mut app.engine {
                            crate::engine_hero::show_tip(ui, engine, &talent.face, unit.player, "");
                        }
                    });
                    if own && unlocked && response.clicked() {
                        commands.push(Command::Talent { player: unit.player, talent: format!("{tier}:{}", talent.column), on: !taken });
                    }
                }
            });
        }
        if !own {
            ui.label(RichText::new("Выбор талантов доступен при своих приказах").size(12.0).color(p.text_secondary));
        }
    });
    sand.talents = open;
    if let Some(engine) = &mut app.engine {
        commands.into_iter().for_each(|command| engine.send(command));
    }
}

/// `value` as the engine has it, moved by the user and sent when let go.
fn slider(ui: &mut egui::Ui, label: &str, moved: &mut Option<f32>, now: f32, most: f32, suffix: &str) -> Option<f32> {
    let mut value = moved.unwrap_or(now);
    let mut sent = None;
    ui.horizontal(|ui| {
        ui.add_sized(Vec2::new(90.0, 20.0), egui::Label::new(label).halign(egui::Align::LEFT));
        let response = ui.add(egui::Slider::new(&mut value, 0.0..=most.max(1.0)).fixed_decimals(0).suffix(suffix));
        if response.changed() {
            *moved = Some(value);
        }
        if (response.drag_stopped() || response.lost_focus() || (response.changed() && !response.dragged())) && moved.is_some() {
            sent = moved.take();
        }
    });
    sent
}

fn sandbox(context: &egui::Context, app: &mut NativeApp, sand: &mut Sandbox) {
    let Some(engine) = &app.engine else { return };
    let (unit, state, own) = (led(engine), engine.tactics.state.clone(), engine.sandbox);
    let kinds = engine.tactics.kinds.clone();
    let placing = engine.tactics.placing.clone();
    let mut commands = Vec::new();
    let mut aim = None;
    let mut arena = None;
    let said = engine.arena.said.as_ref().map(|said| said.0.clone());
    let mut open = true;
    kit::window(egui_phosphor::regular::SLIDERS_HORIZONTAL, "Песочница", "engine sandbox").open(&mut open).default_width(340.0).vscroll(true).show(context, |ui| {
        let p = kit::pal(ui);
        if !own {
            ui.label("Идёт запись матча. Чтобы вмешаться и играть дальше самому, включите «Свои приказы» под картинкой.");
            return;
        }
        if let Some(unit) = unit {
            let player = unit.player;
            kit::menu_heading(ui, "Герой под управлением");
            let mut level = sand.level.map(f32::from);
            if let Some(level) = slider(ui, "Уровень", &mut level, state.level as f32, 30.0, "") {
                commands.push(Command::Level { player, level: level.round().max(1.0) as u8 });
            }
            sand.level = level.map(|level| level.round().max(1.0) as u8);
            if let Some(life) = slider(ui, "Здоровье", &mut sand.life, unit.life, unit.life_max, "") {
                commands.push(Command::Vitals { unit: unit.tag, life, energy: unit.energy });
            }
            if unit.energy_max > 0.0 {
                if let Some(energy) = slider(ui, "Мана", &mut sand.energy, unit.energy, unit.energy_max, "") {
                    commands.push(Command::Vitals { unit: unit.tag, life: unit.life, energy });
                }
            }
            ui.horizontal_wrapped(|ui| {
                if kit::button(ui, Some(icons::ARROW_CLOCKWISE), "Откаты и мана", false).clicked() {
                    commands.push(Command::Refresh { player });
                }
                if kit::button(ui, Some(icons::TREE_STRUCTURE), "Таланты", false).clicked() {
                    sand.talents = true;
                }
                if kit::button(ui, Some(icons::ARROWS_OUT_CARDINAL), "Переставить", false).clicked() {
                    aim = Some(Aim::Move(unit.tag));
                }
                if kit::button(ui, Some(icons::TRASH), "Убрать", false).clicked() {
                    commands.push(Command::Remove(unit.tag));
                }
            });
            ui.horizontal(|ui| {
                ui.label("Сторона");
                let mut blue = player <= 5;
                if kit::segmented(ui, "engine-side", &mut blue, &[(true, "Синие", Some(p.team_blue)), (false, "Красные", Some(p.team_red))]) && blue != (player <= 5) {
                    commands.push(Command::Owner { unit: unit.tag, player: if blue { player - 5 } else { player + 5 } });
                }
            });
            ui.horizontal(|ui| {
                ui.label("Стаки");
                ui.add(egui::DragValue::new(&mut sand.count).range(0..=9999));
                if kit::button(ui, None, "Добавить", false).on_hover_text("Прибавить столько ко всем заданиям героя").clicked() && sand.count > 0 {
                    commands.push(Command::Stacks { player, quest: String::new(), count: sand.count });
                }
                if kit::button(ui, None, "Выполнить задания", false).clicked() {
                    commands.push(Command::Stacks { player, quest: String::new(), count: 0 });
                }
            });
            ui.horizontal(|ui| {
                ui.label("Поведение");
                ui.add(egui::TextEdit::singleline(&mut sand.quest).hint_text("имя в данных игры").desired_width(150.0));
                if kit::button(ui, None, "= стаки", false).clicked() && !sand.quest.trim().is_empty() {
                    commands.push(Command::Stacks { player, quest: sand.quest.trim().to_owned(), count: sand.count });
                }
            });
            if let Some(ai) = sand.led_by_ai.get_mut(usize::from(player)) {
                let mut changed = kit::switch_row(ui, icons::ROBOT, "Героем управляет ИИ", ai);
                let all = DIFFICULTIES.into_iter().chain([crate::engine_lessons::enter::MASTER]);
                egui::ComboBox::from_label("сила ИИ").selected_text(all.clone().find(|d| d.0 == sand.difficulty).map_or("", |d| d.1)).show_ui(ui, |ui| {
                    for (number, label) in all {
                        changed |= ui.selectable_value(&mut sand.difficulty, number, label).changed() && *ai;
                    }
                });
                if changed {
                    commands.push(Command::Ai { player, on: *ai, difficulty: sand.difficulty });
                }
            }
        } else {
            ui.label(RichText::new("Выберите героя, чтобы менять его").color(p.text_secondary));
        }
        kit::menu_heading(ui, "Поставить на карту");
        ui.horizontal(|ui| {
            ui.label("Сторона");
            let mut side = (sand.owner == BLUE_TROOPS) as u8 + 2 * (sand.owner == RED_TROOPS) as u8;
            if kit::segmented(ui, "engine-troops", &mut side, &[(1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red))]) {
                sand.owner = if side == 1 { BLUE_TROOPS } else { RED_TROOPS };
            }
            ui.label("игрок");
            ui.add(egui::DragValue::new(&mut sand.owner).range(0..=15)).on_hover_text("1-5 синие герои, 6-10 красные, 11 и 12 войска и постройки сторон, 0 ничьи");
        });
        let now = placing.as_ref().and_then(|aim| if let Aim::Unit { kind, .. } = aim { Some(kind.as_str()) } else { None });
        let mut put = |ui: &mut egui::Ui, label: &str, kind: &str| {
            if kit::button(ui, None, label, now == Some(kind)).on_hover_text(kind).clicked() {
                aim = Some(Aim::Unit { kind: kind.to_owned(), player: sand.owner });
            }
        };
        for (title, all) in THINGS {
            ui.label(RichText::new(title).size(12.0).color(p.text_secondary));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                for (label, kind) in all {
                    put(ui, label, kind);
                }
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("Ворота и стены").size(12.0).color(p.text_secondary));
            kit::segmented(ui, "engine-tier", &mut sand.tier, &[(2, "форта", None), (3, "крепости", None)]);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for (label, way) in GATES {
                put(ui, label, &format!("TownGateL{}{way}", sand.tier));
            }
            put(ui, "Стена", &format!("TownWallRadial{}L{}", sand.turn, sand.tier));
            ui.add(egui::DragValue::new(&mut sand.turn).range(0..=WALLS - 1).custom_formatter(|turn, _| format!("{:.0}°", turn * 360.0 / f64::from(WALLS))))
                .on_hover_text("Поворот стены: тяните вправо или влево");
        });
        ui.add(egui::TextEdit::singleline(&mut sand.search).hint_text("Имя юнита в данных игры, например Footman").desired_width(f32::INFINITY));
        let needle = sand.search.to_lowercase();
        if needle.len() >= 2 {
            let found = kinds.iter().filter(|kind| kind.to_lowercase().contains(&needle));
            egui::ScrollArea::vertical().id_salt("engine kinds").max_height(150.0).show(ui, |ui| {
                for kind in found.take(200) {
                    if kit::menu_item(ui, icons::PLUS, kind, None, true).clicked() {
                        aim = Some(Aim::Unit { kind: kind.clone(), player: sand.owner });
                    }
                }
            });
        }
        if let Some(Aim::Unit { kind, player }) = &placing {
            ui.label(RichText::new(format!("Щелчок по карте ставит {kind} игроку {player}. Правая кнопка или Esc: закончить")).size(12.0).color(p.accent));
        }
        kit::menu_heading(ui, "Расстановка");
        ui.add(egui::TextEdit::singleline(&mut sand.file).desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            let folder = crate::portable_state_root().join("arenas");
            let name: String = sand.file.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
            let file = folder.join(format!("{name}.txt"));
            if kit::button(ui, Some(icons::FLOPPY_DISK), "Сохранить", false).clicked() && !name.is_empty() {
                let _ = std::fs::create_dir_all(&folder);
                arena = Some((true, file.clone()));
            }
            if kit::button(ui, Some(icons::FOLDER_OPEN), "Открыть", false).clicked() && file.is_file() {
                arena = Some((false, file));
            }
            if kit::button(ui, Some(icons::BROOM), "Убрать всех", false).clicked() {
                commands.push(Command::Clear);
            }
        });
        if let Some(said) = said {
            ui.label(RichText::new(said).size(12.0).color(p.text_secondary));
        }
    });
    sand.open = open;
    if let Some(engine) = &mut app.engine {
        commands.into_iter().for_each(|command| engine.send(command));
        if aim.is_some() {
            engine.tactics.placing = aim;
        }
        match arena {
            Some((true, file)) => crate::engine_arena::save(engine, &file),
            Some((false, file)) => crate::engine_arena::open(engine, &file),
            None => {}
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
