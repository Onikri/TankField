//! The engine's minimap: in its place in the picture, in a panel of the client, or in a window of its own that can stand on another
//! screen. The engine draws it (play/screen.rs, a panel "-> minimap" has its own picture and is not in the whole one); here it is shown
//! with its own sides at any size, and the presses into it lead the camera and the hero.

use crate::egui::{self, PointerButton, Pos2, Rect, Sense, Vec2};
use crate::engine_keys;
use crate::engine_map_window::{State, Window};
use crate::map_facts::{self, Facts, Ways};
use crate::engine_view::{Engine, Stage};
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::{
    live::{Command, Target},
    surface::look::Map,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const PANEL: &str = "GameUI/UIContainer/ConsoleUIContainer/MinimapPanel -> minimap *";
/// The engine's sign for what the camera sees: upright only.
const SIGHT: &str = "GameUI/UIContainer/ConsoleUIContainer/MinimapPanel/Minimap/ViewFrustumImage";
/// The other panels of the engine's picture and their frames (GameUI/UIContainer/...; the whole list: .codex-local/port/try/draw_panels_table.md).
const PANELS: [(&str, &str, &[&str]); 7] = [
    (icons::USERS_THREE, "Верхняя полоса с портретами", &["UIContainer/FullscreenUpperContainer/ObserverHeroOverviewPanel"]),
    (icons::HEARTBEAT, "Полосы здоровья и имена", &["WorldPanel/UnitStatusPanel"]),
    (icons::TARGET, "Цели карты", &[
        "UIContainer/FullscreenUpperContainer/ObjectivePanel", "UIContainer/FullscreenUpperContainer/ObjectiveDisplay",
        "UIContainer/ConsoleUIContainer/MapMechanicPanel", "UIContainer/ConsoleUIContainer/TriggerWindowPanel",
    ]),
    (icons::MEGAPHONE, "Объявления", &[
        "UIContainer/FullscreenLowerContainer/GameNotificationsPanel", "UIContainer/FullscreenUpperContainer/DirectiveDisplay",
        "UIContainer/FullscreenUpperContainer/SubtitlePanel", "UIContainer/FullscreenUpperContainer/ToastPanel",
        "UIContainer/FullscreenUpperContainer/ErrorDisplay",
    ]),
    (icons::SKULL, "Лента убийств", &["UIContainer/ConsolePanel/KillLogPanel"]),
    (icons::CHAT_TEXT, "Чат", &["UIContainer/FullscreenUpperContainer/ChatDisplay", "UIContainer/FullscreenUpperContainer/ChatHelpLabel"]),
    (icons::MAP_TRIFOLD, "Мини-карта", &["UIContainer/ConsoleUIContainer/MinimapPanel"]),
];
const CHAT: usize = 5;
const MAP: usize = 6;
pub const TITLE: &str = "Мини-карта — Tank Field";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    Picture,
    Panel,
    Window,
}
/// What is remembered between two runs; the window's place and size in the screen's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    place: Place,
    at: Option<[f32; 2]>,
    size: Option<[f32; 2]>,
    on_top: bool,
    /// The led hero's panel is the client's own below the picture, not the game's in it.
    hero_below: bool,
    /// Those of PANELS that are not to be seen.
    hidden: [bool; PANELS.len()],
    /// What the client adds to the map in its panel or window (map_facts.rs).
    shows: [bool; map_facts::PARTS.len()],
    /// The map without its relief: the sight and the signs alone.
    plain: bool,
}
impl Default for Kept {
    fn default() -> Self {
        // the chat of the replay's players lies in the middle of the field
        Self { place: Place::Picture, at: None, size: None, on_top: false, hero_below: false, hidden: std::array::from_fn(|k| k == CHAT), shows: [true; map_facts::PARTS.len()], plain: false }
    }
}
#[derive(Default)]
pub struct MiniMap {
    pub compact: bool,
    kept: Kept,
    saved: Kept,
    /// The map's own window, when it has one, and the client's pictures since it was opened.
    window: Option<Window>,
    opened: u32,
    /// The press began on the map in the whole picture.
    held: bool,
    /// ... or anywhere on the map and was the aim of an ability: it does not lead the camera any more.
    spent: bool,
    /// The place of the world under the pointer, when that is on the map.
    pub under: Option<[f32; 2]>,
    /// Where the panel stands at first: the lower right corner of the picture.
    pub free_place: Pos2,
    /// How much larger than in the whole picture the engine is to draw it: as many pixels as it has on the screen.
    scale: f32,
    next_scale: Option<(f32, Instant)>,
    /// The view is the client's: then so is the sign for it.
    free: bool,
    /// Where the heroes were in the last seconds, and what the map shows of this moment.
    pub ways: Ways,
    facts: std::sync::Arc<Facts>,
    /// The heroes' pictures for the map's own window, by player.
    faces: [Option<(String, std::sync::Arc<Vec<u8>>)>; 11],
}

fn file() -> std::path::PathBuf {
    crate::portable_state_root().join("minimap.json")
}
impl MiniMap {
    pub fn load() -> Self {
        let kept: Kept = std::fs::read(file()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        Self { kept, saved: kept, scale: 1.0, ..Default::default() }
    }
    fn save(&mut self) {
        if self.kept != self.saved {
            self.saved = self.kept;
            let _ = std::fs::create_dir_all(crate::portable_state_root());
            if let Ok(bytes) = serde_json::to_vec_pretty(&self.kept) {
                let _ = std::fs::write(file(), bytes);
            }
        }
    }
    /// The line for the engine that takes the minimap out of the whole picture.
    pub fn status_visible(&self)->bool { !self.kept.hidden[1] }
    pub fn panels(&self) -> impl Iterator<Item = String> + '_ {
        let apart = (self.kept.place != Place::Picture).then_some(PANEL);
        apart.map(|line| format!("{line} {}", self.scale)).into_iter().chain(self.free.then_some(SIGHT).map(str::to_owned))
            .chain(PANELS.iter().enumerate().filter(|(k, _)| (self.kept.hidden[*k] || *k == 1 && self.compact) && (*k != MAP || self.kept.place == Place::Picture)).flat_map(|(_, panel)| panel.2.iter().map(|path| format!("GameUI/{path}"))))
    }
    /// The map stands by itself and shows more than the game's own.
    pub fn tells(&self) -> bool {
        self.kept.place != Place::Picture
    }
    pub fn hero_at_its_place(&self) -> bool {
        !self.kept.hero_below
    }
    /// The press that began on it goes on.
    pub fn is_held(&self) -> bool {
        self.held
    }
    pub fn turn_the_hero(&mut self) {
        self.kept.hero_below ^= true;
        self.save();
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"place": self.kept.place, "at": self.kept.at, "size": self.kept.size, "on_top": self.kept.on_top, "shows": self.kept.shows,
            "facts": {"heroes": self.facts.heroes.len(), "lanes": self.facts.lanes.iter().map(|lane| format!("{}: {}", lane.name, lane.words)).collect::<Vec<_>>(),
                "camps": self.facts.camps.iter().map(|camp| format!("{} {:?}", camp.name, camp.comes)).collect::<Vec<_>>(), "goal": self.facts.goal, "clock": self.facts.clock}})
    }
}

pub fn put(engine: &mut Engine, place: Place) {
    if engine.map.kept.place != place {
        engine.map.kept.place = place;
        engine.map.window = None;
        engine.map.save();
        engine.send_panels();
    }
}

/// Where the world's point under this pixel of the whole picture is; none beside the map. (0x7f08d0 draws the camera's frame so.)
fn world(map: &Map, at: [f32; 2]) -> Option<[f32; 2]> {
    let [left, top, right, bottom] = map.place;
    let (u, v) = ((at[0] - left) / (right - left), (at[1] - top) / (bottom - top));
    let [x, y, w, h] = map.world;
    ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then(|| [x + u * w, y + (1.0 - v) * h])
}
/// The other way round.
pub fn pixel(map: &Map, at: [f32; 2]) -> [f32; 2] {
    let [left, top, right, bottom] = map.place;
    let [x, y, w, h] = map.world;
    [left + (at[0] - x) / w * (right - left), top + (1.0 - (at[1] - y) / h) * (bottom - top)]
}
/// What the free camera sees, in pixels of the whole picture.
fn corners(engine: &Engine, map: &Map) -> Vec<[f32; 2]> {
    if !engine.map.free || crate::engine_lessons::is_filmed(engine) {
        return Vec::new();
    }
    crate::engine_camera::footprint(&engine.shared.talk.cameras()).into_iter().map(|at| pixel(map, at)).collect()
}
fn outline(painter: &egui::Painter, corners: &[[f32; 2]], point: impl Fn([f32; 2]) -> Pos2) {
    let corners: Vec<Pos2> = corners.iter().map(|at| point(*at)).collect();
    if corners.len() > 2 {
        painter.add(egui::Shape::closed_line(corners.clone(), egui::Stroke::new(3.0, egui::Color32::from_black_alpha(130))));
        painter.add(egui::Shape::closed_line(corners, egui::Stroke::new(1.3, egui::Color32::WHITE)));
    }
}
/// The camera is the client's from now on, or the game's again.
pub fn follow_camera(engine: &mut Engine) {
    let free = engine.rig.is_free();
    if free != engine.map.free {
        engine.map.free = free;
        engine.send_panels();
    }
    hots_play::play::relief::WANTED.store(!engine.map.kept.plain, std::sync::atomic::Ordering::Relaxed);
}

fn aims(engine: &Engine) -> bool {
    engine.tactics.aiming.is_some() || crate::engine_play::a_sign_waits()
}
/// What the mouse did on the map.
#[derive(Clone, Copy)]
pub struct Go {
    pub to: [f32; 2],
    /// The left button, or the wheel's; else the right one.
    pub camera: bool,
    /// It has just gone down; else it is held.
    pub pressed: bool,
    pub queued: bool,
}
/// The left button leads the camera there, also while it is held; the right one, in the sandbox, the hero. An ability that waits for its aim
/// takes the place first, as in the game, and then the right button leads the camera (MinimapTargetingView, 0x7e72d0). The game's option
/// "disableminimapsmartcommand" keeps the hero from being sent (0x7e7510). A sign that waits for its place is such an aim too, and the press that
/// sets one leads no camera. `ui`: None for the map's own window.
fn go(ui: Option<&egui::Ui>, engine: &mut Engine, Go { to, camera, pressed, queued }: Go) {
    if camera {
        if pressed {
            engine.map.spent = crate::engine_play::a_sign_takes(ui, engine, to) || crate::engine_ui::aim_at(engine, to, queued);
        }
        if !engine.map.spent {
            engine.look_at = Some(to);
        }
    } else if aims(engine) {
        engine.look_at = Some(to);
    } else if let Some((unit, _)) = engine.tactics.unit.filter(|_| pressed && engine.sandbox && crate::engine_play::map_sends()) {
        engine.tactics.order(&Command::Order { units: vec![unit], ability: String::new(), index: 0, target: Target::Point(to), queued }, "map");
        engine.send(Command::Order { units: vec![unit], ability: String::new(), index: 0, target: Target::Point(to), queued });
    }
}

/// The map in its place in the whole picture, which lies at `whole` with `size` pixels. True when the mouse is busy with it.
pub fn in_the_picture(ui: &egui::Ui, response: &egui::Response, engine: &mut Engine, whole: Rect, size: Vec2) -> bool {
    let Some(map) = engine.shared.talk.layout().map.filter(|map| map.apart.is_none() && engine.map.kept.place == Place::Picture && !engine.map.kept.hidden[MAP]) else {
        engine.map.held = false;
        return false;
    };
    outline(&ui.painter_at(response.rect), &corners(engine, &map), |at| whole.min + Vec2::from(at) / size * whole.size());
    let pixel = |at: Pos2| ((at - whole.min) / whole.size() * size).into();
    let aims = aims(engine);
    let (leads, sends) = if aims { (engine_keys::AIM, engine_keys::MAP_AIMING) } else { (engine_keys::MAP, engine_keys::GO) };
    let (left, right, down, queued) = ui.input(|input| {
        let went = |name| engine_keys::button_went_down(input, name);
        let down = [engine_keys::MAP, engine_keys::AIM].into_iter().any(|name| engine_keys::button_is_down(input, name));
        (went(leads), if aims { engine_keys::button_is_down(input, sends) } else { went(sends) }, down, engine_keys::queued(input))
    });
    let (left, right) = (left, right && !left);
    engine.map.held &= down;
    let under = response.hover_pos().or(ui.input(|input| input.pointer.latest_pos()).filter(|_| engine.map.held)).map(pixel);
    let to = under.and_then(|at| world(&map, at));
    engine.map.under = to.filter(|_| response.hovered());
    let Some(to) = to else { return engine.map.held };
    let pressed = left && response.hovered();
    engine.map.held |= pressed;
    if engine.map.held {
        go(Some(ui), engine, Go { to, camera: true, pressed, queued });
    }
    if right && response.hovered() {
        go(Some(ui), engine, Go { to, camera: false, pressed: true, queued });
    }
    true
}

/// The engine draws it with the pixels it has on the screen, once these have stopped changing.
fn sharp(context: &egui::Context, engine: &mut Engine, height: f32, size: Vec2, scale: f32) {
    const STILL: Duration = Duration::from_millis(250);
    let wanted = (height / (size.y / scale)).clamp(0.25, 8.0);
    let same = |a: f32, b: f32| (a - b).abs() * size.y / scale < 1.0; // less than a pixel
    if same(wanted, engine.map.scale) {
        engine.map.next_scale = None;
        return;
    }
    match engine.map.next_scale {
        Some((next, since)) if same(next, wanted) => {
            if since.elapsed() >= STILL {
                engine.map.scale = wanted;
                engine.map.next_scale = None;
                engine.send_panels();
            }
        }
        _ => engine.map.next_scale = Some((wanted, Instant::now())),
    }
    context.request_repaint_after(STILL);
}

/// The place of the world under a pixel of the map's own picture, which has these sides and lies at `place` (left, top, right, bottom).
pub fn there(map: &Map, sides: [f32; 2], [left, top, right, bottom]: [f32; 4], at: [f32; 2]) -> Option<[f32; 2]> {
    let (corner, scale) = map.apart?;
    let part = [(at[0] - left) / (right - left) * sides[0] / scale, (at[1] - top) / (bottom - top) * sides[1] / scale];
    world(map, [part[0] + corner[0], part[1] + corner[1]])
}
/// The map's own picture in `rect`.
fn apart(ui: &mut egui::Ui, rect: Rect, engine: &mut Engine, faces: &[Option<egui::TextureId>]) {
    ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
    let Some(size) = engine.minimap_size() else { return };
    let sides = |rect: Rect| [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
    let shows_a_table = engine.map.kept.shows[map_facts::Part::Table as usize];
    let ([left, top, right, bottom], table) = map_facts::places(sides(rect), size.into(), 1.0, shows_a_table);
    let place = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom));
    let response = ui.interact(place, ui.id().with("engine minimap"), Sense::click_and_drag());
    engine.paint_minimap(ui, place);
    let Some((map, (corner, scale))) = engine.shared.talk.layout().map.and_then(|map| Some((map, map.apart?))) else { return };
    let point = |at: [f32; 2]| place.min + (Vec2::from(at) - Vec2::from(corner)) * scale / size * place.size();
    outline(&ui.painter_at(place), &corners(engine, &map), point);
    map_facts::paint(&ui.painter_at(rect), map_facts::marks(&engine.map.facts, sides(place), |at| point(pixel(&map, at)).into(), 1.0, table), faces);
    sharp(ui.ctx(), engine, place.height() * ui.ctx().pixels_per_point(), size, scale);
    let under = |at: Pos2| there(&map, size.into(), [place.min.x, place.min.y, place.max.x, place.max.y], at.into());
    engine.map.under = response.hover_pos().and_then(under);
    let Some(to) = response.interact_pointer_pos().and_then(under) else { return };
    let (left, right, down, queued) = ui.input(|input| {
        (input.pointer.button_pressed(PointerButton::Primary), input.pointer.button_pressed(PointerButton::Secondary), input.pointer.primary_down(), engine_keys::queued(input))
    });
    if response.is_pointer_button_down_on() && down {
        go(Some(ui), engine, Go { to, camera: true, pressed: left, queued });
    }
    if right {
        go(Some(ui), engine, Go { to, camera: false, pressed: true, queued });
    }
}

/// The map where it is when it is not in the picture. Called for every picture of the client, whatever else it shows.
pub fn show(context: &egui::Context, app: &mut NativeApp) {
    let shown = app.engine_draws();
    let faces = if app.engine.as_ref().is_some_and(|engine| shown && engine.stage == Stage::Running && engine.map.tells()) { tell(context, app) } else { Vec::new() };
    let Some(engine) = app.engine.as_mut() else { return };
    if !shown || engine.stage != Stage::Running {
        engine.map.window = None;
        return;
    }
    match engine.map.kept.place {
        Place::Picture => {}
        Place::Panel => {
            engine.follow(context);
            let mut open = true;
            let sides = engine.minimap_size().unwrap_or(Vec2::splat(280.0));
            kit::window(icons::MAP_TRIFOLD, "Мини-карта", "engine minimap panel")
                .open(&mut open)
                .default_size(Vec2::new(300.0, 300.0 * sides.y / sides.x))
                .default_pos(engine.map.free_place)
                .min_size(Vec2::splat(120.0))
                .show(context, |ui| {
                    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                    apart(ui, rect, engine, &faces);
                });
            if !open {
                put(engine, Place::Picture);
            }
        }
        Place::Window => window(context, engine),
    }
}

/// What the map is to show of this moment, and the heroes' pictures with it.
fn tell(context: &egui::Context, app: &mut NativeApp) -> Vec<Option<egui::TextureId>> {
    let heroes: Vec<Option<crate::engine_ui::Hero>> = (1..=10).map(|player| crate::engine_ui::hero(app, player)).collect();
    let faces = (1..=10).map(|player| crate::engine_ui::picture(context, app, player, false)).collect();
    let is_window = app.engine.as_ref().is_some_and(|engine| engine.map.kept.place == Place::Window);
    for (k, hero) in heroes.iter().enumerate().filter(|_| is_window) {
        let Some(path) = hero.as_ref().map(|hero| hero.face.clone()).filter(|path| !path.is_empty()) else { continue };
        let is_there = |engine: &Engine| engine.map.faces[k + 1].as_ref().is_some_and(|face| face.0 == path);
        if app.engine.as_ref().is_none_or(is_there) {
            continue;
        }
        if let Some(image) = app.runtime_ui_assets.pixels(context, &path) {
            let pixels = std::sync::Arc::new(crate::ar::hide::of_one_size(&image));
            if let Some(engine) = &mut app.engine {
                engine.map.faces[k + 1] = Some((path, pixels));
            }
        }
    }
    let names: Vec<String> = heroes.into_iter().map(|hero| hero.map_or(String::new(), |hero| hero.name)).collect();
    if let Some(engine) = &mut app.engine {
        engine.map.facts = std::sync::Arc::new(map_facts::facts(engine, &names, engine.map.kept.shows));
    }
    faces
}
/// In a window of its own, large enough for everything the map can tell.
fn put_large(context: &egui::Context, engine: &mut Engine) {
    let scale = context.pixels_per_point();
    engine.map.window = None;
    engine.map.kept.size = Some([1180.0 * scale, 760.0 * scale]);
    engine.map.kept.shows[map_facts::Part::Table as usize] = true;
    if engine.map.kept.place == Place::Window {
        engine.map.save();
    }
    put(engine, Place::Window);
}

/// At once, and one time: for a request without a delay egui paints twice (0.33.3, context.rs, `outstanding`).
pub const ONCE: Duration = Duration::from_nanos(1);

/// The map's own window (engine_map_window.rs) stands beside the client: here it is opened, closed, and asked what was done in it.
fn window(context: &egui::Context, engine: &mut Engine) {
    if engine.map.window.is_none() {
        let Some(device) = engine.device() else { return };
        let state = State { at: engine.map.kept.at, size: engine.map.kept.size, on_top: engine.map.kept.on_top, free: engine.map.free, ..Default::default() };
        engine.map.window = Some(Window::open(engine.shared.clone(), device, context.clone(), state));
        engine.map.opened = 0;
    }
    let Some(own) = &engine.map.window else { return };
    let (went, height, gone) = {
        let mut state = own.state();
        state.free = engine.map.free;
        state.facts = engine.map.facts.clone();
        for (own, face) in state.faces.iter_mut().zip(&engine.map.faces) {
            *own = face.as_ref().map(|face| face.1.clone());
        }
        let kept = &mut engine.map.kept;
        (kept.at, kept.size, kept.on_top) = (state.at, state.size, state.on_top);
        engine.map.under = state.under;
        engine.pace.window += (state.took - engine.pace.window) * 0.05;
        engine.pace.window_painted += std::mem::take(&mut state.painted);
        (std::mem::take(&mut state.went), state.height, state.closed.then_some(None).or(state.error.take().map(Some)))
    };
    for go_there in went {
        go(None, engine, go_there);
    }
    if let Some(why) = gone {
        if let Some(why) = why {
            crate::write_runtime_log(&format!("[ENGINE] the minimap's window: {why}"));
            engine.refused = Some((format!("Окно мини-карты не открылось: {why}"), Instant::now()));
        }
        put(engine, Place::Picture);
        return;
    }
    engine.map.opened = engine.map.opened.saturating_add(1);
    if engine.map.opened % 64 == 0 {
        engine.map.save();
    }
    let size = engine.shared.ring().map(|ring| Vec2::new(ring.minimap.0 as f32, ring.minimap.1 as f32)).filter(|size| size.x > 0.0);
    if let (Some(size), Some((_, scale)), true) = (size, engine.shared.talk.layout().map.and_then(|map| map.apart), height > 0.0) {
        sharp(context, engine, height, size, scale);
    }
}
/// A screen may have gone since.
pub fn on_a_screen(at: [f32; 2]) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MonitorFromPoint(at: u64, otherwise: u32) -> usize;
    }
    let (x, y) = (at[0] as i32 + 40, at[1] as i32 + 10); // a piece of the title
    unsafe { MonitorFromPoint(u64::from(x as u32) | u64::from(y as u32) << 32, 0) != 0 }
}

pub fn turn_the_relief(engine: &mut Engine) {
    engine.map.kept.plain ^= true;
    engine.map.save();
}
/// Beside the camera's buttons: where the map is to be.
pub fn menu(ui: &mut egui::Ui, app: &mut NativeApp) {
    let shown = app.engine_draws();
    let Some(engine) = app.engine.as_mut().filter(|_| shown) else { return };
    let now = engine.map.kept.place;
    let button = kit::icon_button(ui, icons::MAP_TRIFOLD, now != Place::Picture, true, "Мини-карта", None);
    egui::Popup::menu(&button).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for (place, label) in [(Place::Picture, "На своём месте"), (Place::Panel, "В панели"), (Place::Window, "В отдельном окне")] {
            if kit::menu_item(ui, if now == place { icons::CHECK } else { "" }, label, None, true).clicked() {
                put(engine, place);
            }
        }
        if kit::menu_item(ui, icons::ARROWS_OUT, "Большая карта со сводкой", None, true).clicked() {
            put_large(ui.ctx(), engine);
        }
        let mut relief = !engine.map.kept.plain;
        if kit::switch_row(ui, icons::MOUNTAINS, "Рельеф", &mut relief) {
            turn_the_relief(engine);
        }
        if engine.map.tells() {
            ui.separator();
            kit::menu_heading(ui, "На карте");
            for part in map_facts::PARTS {
                let (icon, label) = part.meta();
                let mut on = engine.map.kept.shows[part as usize];
                if kit::switch_row(ui, icon, label, &mut on) {
                    engine.map.kept.shows[part as usize] = on;
                    engine.map.save();
                }
            }
        }
    });
}

/// What of the engine's own interface is seen, a switch for each panel.
pub fn switches(ui: &mut egui::Ui, app: &mut NativeApp) {
    let Some(engine) = &mut app.engine else { return };
    let mut changed = false;
    for (k, (icon, label, _)) in PANELS.iter().enumerate() {
        let mut on = !engine.map.kept.hidden[k];
        if kit::switch_row(ui, icon, label, &mut on) {
            (engine.map.kept.hidden[k], changed) = (!on, true);
        }
    }
    let mut place = engine.map.hero_at_its_place();
    if kit::switch_row(ui, icons::USER_RECTANGLE, "Панель героя на игровом месте", &mut place) {
        engine.map.turn_the_hero();
    }
    if changed {
        engine.map.save();
        engine.send_panels();
    }
}

/// `engine map picture|panel|window|large|top|relief`
pub fn automation(engine: &mut Engine, word: &str) -> Result<(), String> {
    match word {
        "picture" => put(engine, Place::Picture),
        "panel" => put(engine, Place::Panel),
        "window" => put(engine, Place::Window),
        "relief" => turn_the_relief(engine),
        "large" => put_large(&engine.context().clone(), engine),
        "top" => {
            engine.map.kept.on_top ^= true;
            if let Some(window) = &engine.map.window {
                window.put_on_top(engine.map.kept.on_top);
            }
        }
        _ => return Err(format!("map {word}?")),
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
