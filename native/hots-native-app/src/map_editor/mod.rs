//! The map editor: a mode of the sandbox in the same window. The match stands still, the camera is free, a press puts, chooses and moves; the
//! truth is the project (native/hots-map-project), the engine shows it (sync.rs). A trial plays the map as it is, Esc brings it back whole.
//! Plan: docs/handover/map-editor-plan.md.
mod area_panel;
mod areas;
mod book;
mod check;
mod library;
mod pictures;
mod fresh;
mod fresh_panel;
mod gizmo;
mod inspector;
mod land;
mod line_panel;
mod lining;
mod mark_panel;
mod marks;
mod overlay;
mod palette;
mod paint_panel;
mod passing;
mod pieces;
mod scene_panel;
mod own_ground;
mod alive;
mod layers;
mod backdrop;
mod painting;
mod relief;
mod relief_panel;
mod shelf;
mod strew_panel;
mod strewing;
mod sync;
mod toolbar;
mod through;
mod tools;
mod vary;
mod duty;
mod crew;
mod solid;
mod ready;
mod film;
mod guest;
mod happens;
mod rules_panel;
mod whole;

use crate::egui::{self, Rect, Vec2};
use crate::engine_ui;
use crate::engine_view::{self, Engine, Stage};
use crate::{CameraMode, NativeApp};
pub use sync::field;
pub use guest::{no_guest, shape_for_a_room, to_a_room};
use book::{Book, Sort};
use hots_map_project::{Angle, At, Clip, Duty, Id, Prefab, Project, Relief, Stand, Thing, Trouble, What, Wish};
use hots_play::play::live::{Command, Event};
use land::Land;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tools::{Drag, Press, Tool, Under};

/// After so long without an edit the map is written down.
const REST: Duration = Duration::from_millis(1500);
const NEW: &str = "Новая карта";

/// Whose a new one is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Side {
    #[default]
    Blue,
    Red,
    Nobody,
}
impl Side {
    pub fn of(player: u8) -> Self {
        match player {
            1..=5 | 11 => Self::Blue,
            6..=10 | 12 => Self::Red,
            _ => Self::Nobody,
        }
    }
    /// The player of its buildings and troops.
    pub fn troops(self) -> u8 {
        match self {
            Self::Blue => 11,
            Self::Red => 12,
            Self::Nobody => 0,
        }
    }
    pub fn heroes(self) -> std::ops::RangeInclusive<u8> {
        if self == Self::Red { 6..=10 } else { 1..=5 }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Going {
    #[default]
    Edited,
    /// The engine is to stand still first: the match has just been opened.
    Opens,
    Tried,
    /// On the way back from a trial, to this loop.
    Back(u32),
}
/// The client's own camera as it was before a trial.
#[derive(Clone, Copy)]
struct Camera(CameraMode, f32, f32, f32, Vec2);
impl Camera {
    fn of(app: &NativeApp) -> Self {
        Self(app.camera, app.camera_yaw, app.camera_pitch, app.camera_zoom, app.camera_pan)
    }
    fn back(self, app: &mut NativeApp) {
        (app.camera, app.camera_yaw, app.camera_pitch, app.camera_zoom, app.camera_pan) = (self.0, self.1, self.2, self.3, self.4);
    }
}

pub struct Editor {
    on: bool,
    /// The user wants to go in (true) or out as soon as it can be done.
    wanted: Option<bool>,
    trial_wanted: Option<bool>,
    /// So far from the pointer lies the ground the engine finds under it, by the overlay's own reckoning: for the trials.
    off: Option<f32>,
    /// Functions of the engine tried from a script of the automation (tactics.rs, `probe`).
    probing: Option<(u64, String)>,
    /// The key that turns the view was pressed so many times (`raw_keys`).
    /// The wheel turned a thing: until then its scrolling is not the camera's.
    wheel_until: f64,
    tabs: u32,
    project: Project,
    /// Where it is kept; none: nothing has been put on it yet.
    folder: Option<PathBuf>,
    changed_at: Option<Instant>,
    unsaved: bool,
    saving: Option<Receiver<Result<(), Trouble>>>,
    book: Option<Arc<Book>>,
    book_to_come: Option<Receiver<Book>>,
    land: Land,
    /// The work on the ground the engine's map is being built with.
    builds: Option<(lining::Source, lining::Told)>,
    build_wanted: bool,
    /// Another map was asked for while one is being opened: it is opened after that.
    ground_wanted: bool,
    /// The project's ground is another one than the engine's.
    is_off: bool,

    // with the engine (sync.rs)
    going: Going,
    stand: Stand,
    wishes: VecDeque<Wish>,
    /// The light the engine was told; empty: the match has its own.
    light_told: String,
    placed: Vec<u32>,
    asked_at: Option<Instant>,
    /// So many pictures the engine has made, and when the last one came.
    pictures: (u64, Instant),
    settle: bool,
    ahead: u32,
    back_to: u32,
    /// The trial has begun, its camps have not been told to the engine.
    camps_to_come: bool,
    /// Those the engine did not make.
    failed: Vec<Id>,
    /// What grows in the areas is to be made again.
    grown_over: bool,

    // in the hand (tools.rs)
    tool: Tool,
    chosen: Vec<Id>,
    hand: Clip,
    /// The hand holds this one of the palette.
    picked: Option<String>,
    side: Side,
    under: Under,
    press: Option<Press>,
    drag: Option<Drag>,
    brush: relief::Hand,
    /// The ground of the whole map at once (whole.rs).
    whole: whole::Whole,
    /// The pencil, its textures and its draft (painting.rs).
    painting: painting::Painting,
    /// Roads and rivers, and what the map is with them (lining.rs).
    lining: lining::Lining,
    strewing: strewing::Hand,
    /// Forests, mountains, villages (areas.rs).
    areas: areas::Hand,
    marks: marks::Hand,
    /// What the check of the map has found, and the ruler (check.rs).
    survey: check::Survey,
    passing: passing::Passing,
    pieces: pieces::Pieces,
    words: scene_panel::Words,
    alive: alive::Alive,
    own_ground: own_ground::OwnGround,
    /// The loop the moving decorations were looked after last.
    moved_at: u32,
    layers: layers::Layers,
    backdrop: backdrop::Under,
    /// The next new map (fresh.rs).
    fresh: fresh::Fresh,
    /// What is left to chance with a decoration (vary.rs).
    varied: vary::Varied,
    luck: vary::Luck,
    roaming: vary::Roaming,
    duties: duty::Duties,
    /// Clicks on the ground are the next places of the chosen one's way.
    pathing: bool,
    pub(crate) film: Option<film::Film>,
    /// The rules of the map in the trial, and what they say.
    telling: happens::Telling,
    /// The settings show the map's rules, and one of them waits for a click on the ground.
    rules_shown: bool,
    asks: Option<rules_panel::Asks>,
    /// It was said once that not every ground has everything.
    told_of_packs: bool,
    /// The map is another one's, played in his room (guest.rs).
    guest: bool,
    guest_round: u32,
    /// What another one has made stands on the open map still: the editor begins with the ground as it is without it.
    strangers: bool,
    film_shown: bool,
    room_wanted: Option<hots_room::wire::Mode>,
    tries_in_a_room: bool,
    /// The one shown before the last trial: it is not shown again till it is another.
    film_seen: Vec<hots_map_project::Shot>,
    /// The engine shows what stands out of the led side's sight as well: the last it was told.
    sees_all: bool,
    menu: Option<gizmo::Menu>,
    /// The user's groups of things, once they were read.
    prefabs: Option<Arc<Vec<(PathBuf, Prefab)>>>,
    /// Those that are there from the beginning, and the pictures of all by their names.
    ready: Option<Arc<Vec<ready::Ready>>>,
    plans: std::collections::HashMap<String, crate::egui::TextureHandle>,

    // on the screen
    camera: Option<Camera>,
    said: Option<(String, Instant)>,
    browser: library::Browser,
    sort: Sort,
    search: String,
    all_names: bool,
    history_shown: bool,
    maps: Option<shelf::Shelf>,
    /// The map put away last: where it lies, where it was.
    gone: Option<(PathBuf, PathBuf)>,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            on: false, wanted: None, trial_wanted: None, off: None, probing: None, tabs: 0, wheel_until: 0.0, project: Project::new(NEW, "", At::default()), folder: None, changed_at: None, unsaved: false,
            duties: duty::Duties::default(), pathing: false, telling: Default::default(), survey: Default::default(), passing: Default::default(), pieces: Default::default(), words: Default::default(), alive: Default::default(), own_ground: Default::default(), moved_at: 0, layers: Default::default(), backdrop: Default::default(), rules_shown: false, asks: None, told_of_packs: false, guest: false, guest_round: 0, strangers: false, film_shown: false, room_wanted: None, tries_in_a_room: false, film: None, film_seen: Vec::new(), sees_all: false, saving: None, book: None, book_to_come: None, land: Land::default(), builds: None, build_wanted: false, ground_wanted: false, is_off: false, brush: Default::default(), whole: Default::default(), painting: Default::default(), lining: Default::default(), strewing: Default::default(), areas: Default::default(), marks: Default::default(), fresh: Default::default(), varied: Default::default(), luck: Default::default(), roaming: Default::default(), menu: None, prefabs: None, ready: None, plans: Default::default(), going: Going::Edited, stand: Stand::default(), wishes: VecDeque::new(), light_told: String::new(),
            placed: Vec::new(), asked_at: None, pictures: (0, Instant::now()), settle: false, ahead: 0, back_to: 0, camps_to_come: false, failed: Vec::new(), grown_over: false, tool: Tool::Choose, chosen: Vec::new(),
            hand: Clip::default(), picked: None, side: Side::Blue, under: Under::default(), press: None, drag: None, camera: None, said: None,
            browser: library::Browser::default(),
            sort: Sort::Buildings, search: String::new(), all_names: false, history_shown: false, maps: None, gone: None,
        }
    }
}

/// The screen is the editor's, also while the map is tried.
pub fn is_on(engine: &Engine) -> bool {
    engine.editor.on
}
/// ... and the match stands still: presses and keys are the editor's.
pub fn is_editing(engine: &Engine) -> bool {
    engine.editor.on && engine.editor.going != Going::Tried
}
pub fn screen_is_its(app: &NativeApp) -> bool {
    app.engine.as_ref().is_some_and(|engine| engine.stage == Stage::Running && is_editing(engine))
}
/// What of the game's own interface is not to be seen while the map is edited: everything but the minimap and the bars of life; in its film the minimap neither.
pub fn hidden(engine: &Engine) -> impl Iterator<Item = String> {
    // names: .codex-local/port/try/draw_panels_table.md
    const HIDDEN: [&str; 23] = [
        "FullscreenUpperContainer/ObserverHeroOverviewPanel", "FullscreenUpperContainer/HeroLeaderPanel", "FullscreenUpperContainer/ObjectivePanel",
        "FullscreenUpperContainer/ObjectiveDisplay", "FullscreenUpperContainer/DirectiveDisplay", "FullscreenUpperContainer/SubtitlePanel",
        "FullscreenUpperContainer/ToastPanel", "FullscreenUpperContainer/ChatDisplay", "FullscreenLowerContainer/GameNotificationsPanel",
        "ConsolePanel", "ConsoleUIContainer/OffscreenUnitContainer", "ConsoleUIContainer/CommandPanel", "ConsoleUIContainer/HeroBuffDebuffPanel",
        "ConsoleUIContainer/HeroCommandCardPanelFrame", "ConsoleUIContainer/HeroConsolePanel", "ConsoleUIContainer/HeroSpecificBackgroundStatusContainer",
        "ConsoleUIContainer/HeroSpecificStatusContainer", "ConsoleUIContainer/MapMechanicPanel", "ConsoleUIContainer/PortraitPanelContainer",
        "ConsoleUIContainer/TriggerWindowPanel", "ConsoleUIContainer/HeroTalentTreeSelectionIndicatorContainer",
        "ConsoleUIContainer/HeroTalentTreeSelectionIndicator", "ConsoleUIContainer/HeroTalentTreeSelectionToggleButton",
    ];
    let film = engine.editor.film.is_some() || crate::engine_lessons::is_filmed(engine);
    let some = if is_editing(engine) || film { &HIDDEN[..] } else { &[] };
    some.iter().chain(film.then_some(&"ConsoleUIContainer/MinimapPanel")).map(|panel| format!("GameUI/UIContainer/{panel}"))
}
/// Why it cannot be edited here.
fn obstacle(engine: &Engine) -> Option<&'static str> {
    if crate::engine_room::is_in(engine) {
        Some("Вместе с другими карта пока не правится: сначала выйдите из комнаты")
    } else if !engine.sandbox || engine_view::field_of(engine).is_none() {
        Some("Правятся карты песочницы, а здесь открыта запись")
    } else {
        None
    }
}
/// In the row under the picture.
pub fn button(ui: &mut egui::Ui, engine: &mut Engine) {
    let on = engine.editor.on;
    let why = obstacle(engine);
    let title = why.unwrap_or(if on { "Вернуться к правке карты" } else { "Редактор карт" });
    if crate::ui::kit::icon_button(ui, egui_phosphor::regular::PENCIL_RULER, on, why.is_none(), title, None).clicked() && why.is_none() {
        if on { engine.editor.trial_wanted = Some(false) } else { engine.editor.wanted = Some(true) }
    }
}
/// The editor on whatever map the user opens next.
pub fn wants_a_map(app: &mut NativeApp) {
    if let Some(engine) = &mut app.engine {
        engine.editor.wanted = Some(true);
    }
    engine_ui::open_start(app);
}

/// A new map of this name on one of the game's grounds; the editor comes with it.
pub fn begin_on(engine: &mut Engine, slug: &str, name: &str) -> Result<(), String> {
    with(engine, |editor, engine| {
        editor.take(Project::new(name, "", At::default()), None);
        engine.start_field(slug)?;
        editor.wanted = Some(true);
        Ok(())
    })
}
/// One of the user's maps, whatever is open now.
pub fn open_map(engine: &mut Engine, folder: PathBuf) {
    with(engine, |editor, engine| editor.open(engine, folder));
}
/// What makes the project's ground of the members of the map it lies on, None: it is the map's own.
pub fn shape_of(project: &Project) -> Option<crate::engine_training::Shape> {
    lining::shape_of(project, Default::default())
}
/// The map the open match is one of, while it is edited or tried.
pub fn on_the_field(engine: &Engine) -> Option<&Project> {
    let editor = &engine.editor;
    (editor.on && !editor.project.ground.is_empty()).then_some(&editor.project)
}

/// Where the map in the editor is kept; it is written down before. None: nothing has been put on it yet.
pub fn folder_of(engine: &mut Engine) -> Option<PathBuf> {
    with(engine, |editor, _| {
        editor.write_now();
        editor.folder.clone().filter(|_| editor.on)
    })
}

/// The editor taken out of the engine: both are needed at once.
fn with<R>(engine: &mut Engine, what: impl FnOnce(&mut Editor, &mut Engine) -> R) -> R {
    let mut editor = std::mem::take(&mut engine.editor);
    let was = (editor.on && editor.going != Going::Tried, editor.film.is_some());
    let told = what(&mut editor, engine);
    engine.editor = editor;
    if (is_editing(engine), engine.editor.film.is_some()) != was {
        engine.send_panels();
    }
    told
}

pub fn event(engine: &mut Engine, event: &Event) {
    if let Event::Ready { .. } = event {
        let is_its = engine.sandbox && engine_view::field_of(engine).as_deref() == Some(engine.editor.project.ground.as_str());
        let own_land = engine.own_land;
        let editor = &mut engine.editor;
        editor.forget_the_match();
        editor.strangers = false;
        let built = editor.builds.take().filter(|_| own_land).and_then(|(of, told)| told.lock().ok()?.take().map(|(cast, picture)| (of, cast, picture)));
        (editor.lining.built_of, editor.lining.built, editor.lining.built_picture) = built.unwrap_or_default();
        editor.alive = Default::default();
        editor.look_at_the_draft();
        (editor.book, editor.book_to_come) = (None, None);
        editor.on &= is_its || editor.ground_wanted;
        editor.going = if editor.on { Going::Opens } else { Going::Edited };
        engine.send_panels();
    } else if engine.editor.on {
        engine.editor.event(event);
    }
}

/// Before egui sees them: Tab would go to the next field of a panel.
pub fn raw_keys(engine: &mut Engine, raw: &mut egui::RawInput) {
    raw.events.retain(|event| {
        let is_tab = matches!(event, egui::Event::Key { key: egui::Key::Tab, .. });
        engine.editor.tabs += u32::from(matches!(event, egui::Event::Key { key: egui::Key::Tab, pressed: true, repeat: false, .. }));
        !is_tab
    });
}
/// Every picture, before the camera and the pointer: the keys, the ways in and out, the work with the engine.
pub fn begin(ui: &egui::Ui, app: &mut NativeApp) {
    let Some(mut engine) = app.engine.take() else { return };
    if engine.stage == Stage::Running {
        with(&mut engine, |editor, engine| {
            editor.ways(app, engine);
            if editor.on {
                if editor.film.is_none() && !editor.catalog_keys(ui) { editor.keys(ui, app, engine); }
                editor.go_on(engine);
                editor.go_on_with_the_check(engine);
                editor.go_on_with_the_passing(ui, engine);
                editor.go_on_with_the_backdrop(ui.ctx());
                editor.keep();
                if editor.going != Going::Tried && !matches!(app.camera, CameraMode::Free | CameraMode::Top) {
                    look_down(app);
                }
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else if editor.guest {
                editor.be_a_guest(engine);
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
            editor.sights(engine);
        });
    }
    app.engine = Some(engine);
}
/// In the engine's picture. True: the press is not the match's.
pub fn in_the_picture(ui: &egui::Ui, response: &egui::Response, engine: &mut Engine, whole: Rect, size: Vec2, elsewhere: bool) -> bool {
    if !engine.editor.on && !engine.editor.guest {
        return false;
    }
    with(engine, |editor, engine| {
        if editor.film.is_some() {
            editor.film_over(ui, response.rect.intersect(whole), engine);
            return true;
        }
        if editor.guest {
            editor.words_over(ui, response.rect.intersect(whole), engine.seen().at);
            return false;
        }
        if editor.going == Going::Tried {
            editor.words_over(ui, response.rect.intersect(whole), engine.seen().at);
            editor.trial(ui, response.rect.intersect(whole), crate::engine_room::is_in(engine));
            return false;
        }
        if !editor.browser.open { editor.pointer(ui, response, engine, whole, size, elsewhere); }
        editor.paint(ui, response, engine, whole, size);
        editor.show_menu(ui);
        true
    })
}
/// Where the camera is while the film of a map is shown.
/// The square the camera stays in while the map is played: left, bottom, right, top.
pub fn bounds(engine: &Engine) -> Option<[f32; 4]> {
    let editor = &engine.editor;
    let is_played = editor.guest || editor.on && editor.going == Going::Tried;
    editor.project.view_bounds().filter(|_| is_played).map(|sides| sides.map(|x| x as f32))
}
pub fn filmed(engine: &mut Engine) -> Option<hots_play::play::surface::camera::View> {
    engine.editor.film.as_ref()?;
    with(engine, |editor, engine| editor.filmed(engine))
}
/// In the place of the two teams.
pub fn panels(context: &egui::Context, app: &mut NativeApp) {
    let p = crate::ui::palette_of(app);
    let Some(engine) = &mut app.engine else { return };
    with(engine, |editor, engine| {
        editor.palette(context, &p, engine);
        editor.inspector(context, &p, engine);
        editor.maps_window(context, engine);
        editor.fresh_window(context, engine);
        editor.check_window(context, engine);
        editor.backdrop_window(context, &p);
        editor.script_window(context, &p);
    });
}
/// In the place of the match's run.
pub const STATUS_HEIGHT: f32 = 48.0;
pub fn status(ui: &mut egui::Ui, engine: &mut Engine) {
    with(engine, |editor, engine| editor.status_line(ui, engine));
}
pub fn report(engine: &Engine) -> serde_json::Value {
    let editor = &engine.editor;
    let things: Vec<_> = editor.project.things().map(|(id, thing)| {
        serde_json::json!({"id": id.0, "name": thing.what.name(), "player": thing.player, "at": thing.at.real(), "facing": thing.facing.degrees(), "unit": editor.stand.unit(id), "pair": thing.pair.map(|pair| pair.with.0)})
    }).collect();
    // for the trials: how far the critters have gone from their places, and where the troops of the lanes are
    let seen = engine.seen();
    let critters: Vec<f64> = editor.project.all_things().filter(|(_, thing)| editor.book.as_ref().and_then(|book| book.sort(thing.what.name())) == Some(Sort::Critters)).filter_map(|(id, thing)| {
        let unit = seen.units.iter().find(|unit| Some(unit.tag) == editor.stand.unit(id))?;
        let [x, y] = thing.at.real();
        Some((((f64::from(unit.at[0]) - x).hypot(f64::from(unit.at[1]) - y)) * 10.0).round() / 10.0)
    }).collect();
    let troops: Vec<_> = seen.units.iter().filter(|unit| unit.alive && matches!(unit.player, 11 | 12) && seen.kinds.get(&unit.kind).is_some_and(|name| name.contains("Minion"))).map(|unit| (unit.player, unit.at.map(f32::round))).collect();
    serde_json::json!({
        "critters": critters, "troops": troops, "menu": editor.menu.is_some(), "on": editor.on, "going": format!("{:?}", editor.going), "tool": format!("{:?}", editor.tool), "chosen": editor.chosen.iter().map(|id| id.0).collect::<Vec<_>>(),
        "things": things, "waits": editor.wishes.len(), "coming": editor.stand.coming(), "failed": editor.failed.iter().map(|id| id.0).collect::<Vec<_>>(),
        "steps": editor.project.history().steps().len(), "done": editor.project.history().done(), "unsaved": editor.unsaved, "folder": editor.folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy()),
        "check": editor.survey.report(), "land_off": editor.is_off, "alive": editor.alive.report(), "land_known": editor.land.is_known(), "lines": editor.lines_report(), "areas": editor.areas_report(), "fresh": editor.fresh.report(), "whole": editor.whole.report(), "rules": editor.telling.report(), "guest": editor.guest, "duties": editor.duties.report(), "pathing": editor.is_pathing(), "film": editor.film.is_some(), "intro": editor.project.intro.len(), "everything": editor.project.all_things().count(), "built": editor.lining.built.relief.differs(&Relief::default()).len(), "relief": editor.project.relief().differs(&Relief::default()).len(),
        "painted": editor.project.paint().coats().count(), "painted_built": editor.lining.built.paint.coats().count(), "textures": editor.project.paint().textures(),
        "kinds": editor.book.as_ref().map(|book| book.entries.len()), "said": editor.said.as_ref().map(|said| &said.0), "under": editor.under.ground, "off": editor.off, "land": editor.under.ground.and_then(|at| editor.land.height([at[0], at[1]])),
    })
}

/// The free camera as an editor needs it at first: the map's sides along the picture's.
fn look_down(app: &mut NativeApp) {
    app.set_camera_mode(CameraMode::Free);
    (app.camera_yaw, app.camera_pitch) = (0.0, 1.05);
}
fn folder_of_maps() -> PathBuf {
    crate::portable_state_root().join("maps")
}
impl Editor {
    fn forget_the_match(&mut self) {
        self.stand = Stand::default();
        self.wishes.clear();
        self.placed.clear();
        self.failed.clear();
        self.survey.forget();
        (self.asked_at, self.settle, self.ahead, self.press, self.drag, self.under) = (None, false, 0, None, None, Under::default());
    }
    fn say(&mut self, what: impl Into<String>) {
        self.said = Some((what.into(), Instant::now()));
    }
    /// Goes in, out, into a trial and back.
    fn ways(&mut self, app: &mut NativeApp, engine: &mut Engine) {
        if !engine.is_ready() {
            return;
        }
        if self.builds.take().is_some() {
            // the match runs and is not the one that was asked for
            (self.trial_wanted, self.build_wanted) = (None, false);
            self.say(engine.error.clone().unwrap_or_else(|| "Не удалось собрать карту".to_owned()));
        }
        if std::mem::take(&mut self.ground_wanted) && self.on && self.build_the_ground(engine) {
            return;
        }
        if std::mem::take(&mut self.build_wanted) && self.on && self.is_off && self.going == Going::Edited && self.build_the_ground(engine) {
            return;
        }
        let ground = engine_view::field_of(engine);
        let stands = engine.seeking.is_none() && engine.seen().at >= engine_view::FIRST;
        match self.wanted {
            Some(true) if !engine.sandbox => self.wanted = None,
            Some(true) if stands => {
                self.wanted = None;
                if let (None, Some(ground)) = (obstacle(engine), ground) {
                    self.enter(app, engine, &ground);
                }
            }
            Some(false) => {
                self.wanted = None;
                self.leave(app);
            }
            _ => {}
        }
        if self.on && self.going == Going::Opens && stands {
            engine.send(Command::Pause);
            engine.tactics.unit = None;
            self.land = Land::new(engine.shared.talk.cameras().map);
            self.wait_for_the_land();
            (self.going, self.ahead) = (Going::Edited, engine.seen().at);
            self.light_told.clear();
            self.build();
        }
        self.open_the_room(engine);
        match self.trial_wanted.take().filter(|_| self.on) {
            Some(true) if self.going == Going::Opens => self.trial_wanted = Some(true),
            Some(true) if self.going == Going::Edited && self.is_off => (self.trial_wanted, self.build_wanted) = (Some(true), true),
            Some(true) if self.going == Going::Edited => {
                if self.begin_trial(engine) {
                    self.camera = Some(Camera::of(app));
                    app.set_camera_mode(CameraMode::Game);
                    // a hero the map leads by itself is not taken from it; without another one the match is looked at
                    let free = |thing: &Thing| matches!(thing.what, What::Hero(_)) && thing.duty.as_ref().is_none_or(Duty::is_none);
                    let hero = |id: &Id| self.project.get(*id).filter(|thing| free(thing)).map(|thing| thing.player);
                    let has_heroes = self.project.things().any(|(_, thing)| matches!(thing.what, What::Hero(_)));
                    let player = self.chosen.iter().find_map(hero).or(self.project.things().find_map(|(id, _)| hero(&id))).or((!has_heroes).then_some(1));
                    if let Some(player) = player {
                        let _ = engine_ui::lead(engine, player); // a map without heroes is looked at
                    }
                } else {
                    self.trial_wanted = Some(true); // what was put last does not stand yet
                }
            }
            Some(false) if self.going == Going::Tried => {
                crate::engine_room::leave(engine);
                self.end_trial(engine);
                engine_ui::let_go(engine);
                engine.tactics.unit = None;
                if let Some(camera) = self.camera.take() {
                    camera.back(app);
                }
            }
            _ => {}
        }
    }
    /// The map is written with the user's ground and opened in the place of this one. The camera, what is chosen and the project stay.
    fn build_the_ground(&mut self, engine: &mut Engine) -> bool {
        self.drop_all();
        self.write_now();
        if matches!(engine.stage, engine_view::Stage::Opening(_)) {
            self.ground_wanted = true;
            return true;
        }
        let (source, told) = (lining::Source::of(&self.project), lining::Told::default());
        let begun = match lining::shape_of(&self.as_played(), told.clone()) {
            Some(shape) => engine.start_land(&self.project.ground, shape),
            None => engine.start_field(&self.project.ground),
        };
        match begun {
            Ok(()) => self.builds = Some((source, told)),
            Err(why) => {
                self.trial_wanted = None;
                self.say(why);
            }
        }
        self.builds.is_some()
    }
    fn enter(&mut self, app: &mut NativeApp, engine: &mut Engine, ground: &str) {
        let [left, bottom, right, top] = engine.shared.talk.cameras().map;
        if self.project.ground != ground {
            let middle = At::of(f64::from(left + right) / 2.0, f64::from(bottom + top) / 2.0);
            // one begun from elsewhere has its name already and no ground yet
            let name = if self.project.ground.is_empty() && !self.project.name.is_empty() { self.project.name.clone() } else { NEW.to_owned() };
            self.take(Project::new(&name, ground, middle), None);
        }
        engine.send(Command::Pause);
        engine.box_of_sand.close();
        engine_ui::let_go(engine);
        engine.tactics.unit = None;
        look_down(app);
        (self.on, self.going, self.ahead) = (true, Going::Edited, engine.seen().at);
        if self.land.sides() != [left, bottom, right, top] {
            self.land = Land::new([left, bottom, right, top]);
            self.wait_for_the_land();
        }
        if !self.project.light.is_empty() {
            self.light_told.clear(); // it may be another match by now
        }
        // the sandbox was played since
        self.settle = !self.project.is_empty();
        self.ground_wanted |= std::mem::take(&mut self.strangers);
    }
    fn leave(&mut self, app: &mut NativeApp) {
        self.on = false;
        self.camera = None;
        self.let_go();
        self.chosen.clear();
        app.set_camera_mode(CameraMode::Game);
    }

    /// Another map in the place of this one: this one is written down before.
    fn take(&mut self, project: Project, folder: Option<PathBuf>) {
        self.write_now();
        // one that is still on its way is taken away when it has come, or nobody would know of it
        let is_there = |id: Id| self.stand.unit(id).is_some() || self.stand.waits_for(id);
        let stands: Vec<Id> = self.project.all_things().filter(|(id, thing)| !thing.is_unit() || is_there(*id)).map(|(id, _)| id).collect();
        self.wishes = stands.into_iter().map(Wish::Remove).collect();
        self.wishes.extend(project.all_things().map(|(id, thing)| Wish::Make(id, thing.clone())));
        (self.project, self.folder, self.unsaved, self.changed_at) = (project, folder, false, None);
        self.chosen.clear();
        self.failed.clear();
        self.let_go();
        self.look_at_the_draft();
    }
    fn open(&mut self, engine: &mut Engine, folder: PathBuf) {
        match Project::open(&folder) {
            Ok(project) => {
                self.say(format!("Открыта карта «{}»", project.name));
                let ground = project.ground.clone();
                self.take(project, Some(folder));
                self.maps = None;
                // a match that is played there, or a trial, is not to stay under the map
                if engine_view::field_of(engine).as_deref() != Some(ground.as_str()) || !self.on || self.going != Going::Edited {
                    self.on = true;
                    self.build_the_ground(engine);
                } else {
                    self.build_wanted = self.is_off;
                }
            }
            Err(why) => self.say(why.to_string()),
        }
    }

    /// Writes the map down when it has rested, and hears how the last writing went.
    fn keep(&mut self) {
        if let Some(told) = self.saving.as_ref().map(Receiver::try_recv) {
            match told {
                Ok(Ok(())) => self.saving = None,
                Ok(Err(why)) => {
                    self.saving = None;
                    (self.unsaved, self.changed_at) = (true, Some(Instant::now() + Duration::from_secs(10)));
                    self.say(why.to_string());
                }
                Err(TryRecvError::Disconnected) => self.saving = None,
                Err(TryRecvError::Empty) => return,
            }
        }
        if self.unsaved && self.drag.is_none() && !self.brush.is_down() && !self.whole.is_down() && !self.painting.hand.is_down() && !self.lining.hand.is_down() && !self.areas.is_down() && !self.marks.is_down() && !self.strewing.is_down() && self.changed_at.is_none_or(|at| at.elapsed() > REST) {
            self.write();
        }
    }
    fn write(&mut self) {
        let folder = self.folder.get_or_insert_with(|| {
            let plain: String = self.project.name.chars().filter(|c| !"\\/:*?\"<>|.".contains(*c) && !c.is_control()).collect();
            let plain = if plain.trim().is_empty() { NEW } else { plain.trim() };
            let free = |name: &String| !folder_of_maps().join(name).exists();
            let name = std::iter::once(plain.to_owned()).chain((2..).map(|k| format!("{plain} {k}"))).find(free).expect("numbers do not end");
            folder_of_maps().join(name)
        }).clone();
        let (project, (to, from)) = (self.project.clone(), std::sync::mpsc::channel());
        std::thread::spawn(move || {
            let _ = to.send(project.save(&folder));
        });
        (self.saving, self.unsaved) = (Some(from), false);
    }
    fn write_now(&mut self) {
        self.settle_the_whole();
        if let Some(from) = self.saving.take() {
            let _ = from.recv_timeout(Duration::from_secs(5));
        }
        if self.unsaved {
            self.write();
            if let Some(Ok(Err(why))) = self.saving.take().map(|from| from.recv_timeout(Duration::from_secs(5))) {
                self.say(why.to_string());
            }
        }
    }
    fn touched(&mut self) {
        (self.unsaved, self.changed_at) = (true, Some(Instant::now()));
    }

    /// The names of the game's data and the grounds of its buildings, once for a match.
    fn read_the_book(&mut self, engine: &Engine) {
        if self.book.is_some() {
            return;
        }
        match self.book_to_come.as_ref().map(Receiver::try_recv) {
            Some(Ok(book)) => self.book = Some(Arc::new(book)),
            Some(Err(TryRecvError::Empty)) => {}
            _ => {
                let Some(heroes) = engine.tactics.heroes().filter(|_| !engine.tactics.kinds.is_empty()) else { return };
                let heroes: Vec<_> = heroes.iter().filter(|(_, hero)| !hero.name.is_empty()).map(|(unit, hero)| (hero.id.clone(), unit.clone(), hero.name.clone())).collect();
                let names = engine.tactics.kinds.clone();
                self.book_to_come = Some(engine_ui::in_the_background(engine, move |shared| book::read(shared, &names, &heroes)));
            }
        }
    }
}

/// `engine editor …` of the automation: the ways the mouse and the keys go, with places of the world in the pointer's stead.
///   on | off | new | side blue|red|nobody | pick NAME | put X Y | choose X Y | frame X Y X Y | all | move DX DY | turn DEGREES | remove | undo | redo |
///   symmetry none|turn|left_right|up_down|rising|falling | copy | paste X Y | try | back | save | open NAME | name NAME | grid STEP | maps | history
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    with(engine, |editor, engine| editor.told(engine, line))
}
/// The program closes, or the match goes: what was done in the last second is written down too.
impl Drop for Editor {
    fn drop(&mut self) {
        self.write_now();
    }
}
impl Editor {
    fn told(&mut self, engine: &mut Engine, line: &str) -> Result<(), String> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let numbers: Vec<f64> = rest.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        let place = |k: usize| numbers.get(k).zip(numbers.get(k + 1)).map(|(x, y)| At::of(*x, *y)).ok_or("x y");
        let book = self.book.clone().ok_or("the names are not read yet");
        match word {
            "on" => self.wanted = Some(true),
            "off" => self.wanted = Some(false),
            "try" => self.trial_wanted = Some(true),
            "back" => self.trial_wanted = Some(false),
            "new" => self.begin_a_new_one(),
            "vary" => drop(self.vary_the_chosen(vary::Varied { look: true, turn: true, size: true, ..self.varied })),
            "side" => self.side = match rest { "blue" => Side::Blue, "red" => Side::Red, _ => Side::Nobody },
            "pick" => {
                // what a set of the game brings is not known before the set is there
                let is_mechanic = hots_map_project::role::MECHANICS.iter().any(|one| one.0 == rest);
                if !is_mechanic && book?.entries.iter().all(|entry| entry.name != rest) && self.book.as_ref().is_none_or(|book| book.kinds.get(rest).is_none()) {
                    return Err(format!("no {rest}"));
                }
                self.pick(rest);
            }
            "camp" => self.pick_camp(*hots_map_project::CampKind::ALL.iter().find(|kind| kind.name() == rest).ok_or("SiegeGiants, Knights, GraveGolem")?),
            "decor" => self.pick_decor(rest.split_whitespace().next().ok_or("which?")?, numbers.first().map_or(0, |x| *x as u16), numbers.get(1).copied().unwrap_or(1.0)),
            "put" => self.put(place(0)?, true),
            "put_there" => self.put_there(place(0)?, false, true),
            "choose" => {
                self.let_go();
                self.choose_at(place(0)?);
            }
            "all" => self.chosen = self.project.things().map(|thing| thing.0).collect(),
            "move" => self.shift(place(0)?),
            "turn" => self.turn(Angle::of(*numbers.first().ok_or("degrees")?)),
            "remove" => self.remove(),
            "undo" => self.undo(),
            "redo" => self.redo(),
            "copy" => drop(self.copy()),
            "paste" => {
                self.tool = Tool::Put;
                self.put(place(0)?, true);
            }
            "symmetry" => self.project.symmetry = serde_json::from_value(rest.into()).map_err(|why: serde_json::Error| why.to_string())?,
            "grid" => self.project.grid.step = hots_map_project::Fixed::of(*numbers.first().ok_or("a step")?),
            "name" => {
                self.project.name = rest.to_owned();
                self.touched();
            }
            "light" => {
                println!("LIGHTS {:?}", book?.lights);
                self.project.light = rest.to_owned();
                self.touched();
            }
            "fog" => {
                self.project.fog = rest != "off";
                self.touched();
            }
            // `engine editor day off | DAY NIGHT DUSK [LIGHT]`, in seconds
            "day" => {
                self.project.day = numbers.first().zip(numbers.get(1)).map(|(day, long)| {
                    let ready = hots_map_project::Day::default();
                    let of = hots_map_project::Fixed::of;
                    hots_map_project::Day { day: of(*day), long: of(*long), dusk: numbers.get(2).map_or(ready.dusk, |dusk| of(*dusk)), night: rest.split_whitespace().nth(3).map_or(ready.night, str::to_owned) }
                });
                self.touched();
            }
            "save" => self.write_now(),
            "open" => {
                let folder = folder_of_maps().join(rest);
                self.open(engine, folder);
            }
            "maps" => self.look_for_maps(&engine.context()),
            "history" => (self.history_shown, self.rules_shown) = (!self.history_shown, false),
            // for trials: what stands on the ground and how much of it each takes
            "grounds" => {
                let book = book?;
                let mut all: Vec<_> = book.kinds.all().filter(|kind| !kind.ground.is_empty()).map(|kind| (kind.ground.len(), kind.name.as_str())).collect();
                all.sort();
                println!("GROUNDS {}", all.iter().map(|(cells, name)| format!("{name}:{cells}")).collect::<Vec<_>>().join(" "));
            }
            "land" => self.land_told(rest)?,
            "whole" => self.whole_told(rest)?,
            "duty" => self.duty_told(rest)?,
            "guard" => self.guard_told(rest)?,
            // the chosen ones are given what a map's file would say of them: {"role": ..., "height": ...}
            "like" => self.liken(rest)?,
            "film" => self.film_told(engine, rest)?,
            "rule" => self.rule_told(rest)?,
            "paint" => self.paint_told(rest)?,
            "line" => self.line_told(rest)?,
            "strew" => self.strew_told(rest)?,
            "area" => self.area_told(rest)?,
            "mark" => self.mark_told(rest)?,
            "fresh" => self.fresh_told(engine, rest)?,
            "prefab" => self.prefab_told(rest)?,
            "build" => self.build_wanted = true,
            "scene" => self.scene_told(rest)?,
            "piece" => self.piece_told(rest)?,
            "layer" => self.layer_told(rest)?,
            "backdrop" => self.lay_under(std::path::Path::new(rest))?,
            "pass" => self.passed_told(engine, true, rest),
            "receive" => self.passed_told(engine, false, rest),
            "check" => self.check_told(engine, rest)?,
            "probe" => self.probing = Some((engine.ask(hots_play::play::surface::look::Ask::Probe(rest.to_owned())), rest.to_owned())),
            _ => return Err(format!("editor {word}?")),
        }
        self.said.take().map_or(Ok(()), |said| {
            println!("EDITOR {}", said.0);
            self.said = Some(said);
            Ok(())
        })
    }
    fn begin_a_new_one(&mut self) {
        let mut project = Project::new(NEW, &self.project.ground, self.project.middle);
        (project.symmetry, project.grid) = (self.project.symmetry, self.project.grid);
        project.own = hots_map_project::Own::of_slug(&project.ground);
        self.take(project, None);
        self.build_wanted = self.is_off;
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
