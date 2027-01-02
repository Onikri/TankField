//! The game's own engine inside the client: it computes the match and draws it with Direct3D 11 into textures of the client's
//! Direct3D 12 device (`engine/hots-engine/src/play`: `live.rs` the commands, `surface.rs` the textures). This file starts it, shows its
//! newest picture and hands the user's wishes over. Only in a client built with the feature `engine` (docs/handover/client_engine.cmd).

use crate::egui::{self, Rect, Vec2};
use eframe::egui_wgpu::{self, wgpu, RenderState};
use hots_play::play::{
    live::{self, Command, Event},
    surface::{self, look::{Answer, Ask, Seen}, Picture, Ring, Shared, Surface},
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

/// What the drawing engine needs of the memory the system still grants (measured: 4.19 GiB, LIVE.md), and some room beside it.
const MEMORY_NEEDED: u64 = 4_800 << 20;

static RESERVED: AtomicBool = AtomicBool::new(false);
/// First line of `main`: the engine's memory has a fixed address, which is still free then.
pub fn reserve() {
    RESERVED.store(live::reserve(), Ordering::Relaxed);
}

fn image() -> PathBuf {
    crate::replay_passport::image(crate::replay_passport::own_build())
}

/// Why the engine cannot draw in this client, in the user's words.
pub fn obstacle(render_state: Option<&RenderState>) -> Option<String> {
    let Some(state) = render_state else {
        return Some("Нет видеокарты, на которой рисует клиент".to_owned());
    };
    let info = state.adapter.get_info();
    if info.backend != wgpu::Backend::Dx12 {
        return Some(format!("Движок рисует только через DirectX 12, а клиент работает на {:?}: смените его в настройках", info.backend));
    }
    if let Some(why) = crate::places::unfit(&live::BUILDS) {
        return Some(why);
    }
    if !crate::places::STANDALONE && !image().with_extension("bin").is_file() {
        return Some("Нет образа движка (.codex-local/port/boot_image)".to_owned());
    }
    if !RESERVED.load(Ordering::Relaxed) && !is_trial() {
        return Some("Адреса памяти движка заняты: перезапустите клиент".to_owned());
    }
    let left = memory_left();
    (left < MEMORY_NEEDED).then(|| {
        format!("Не хватает памяти: движку нужно {:.1} ГБ, свободно {:.1} ГБ. Закройте игру или другие программы", gib(MEMORY_NEEDED), gib(left))
    })
}
fn gib(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}
/// Memory the system can still promise to programs (its commit limit less what is promised already).
pub fn memory_left() -> u64 {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        load: u32,
        /// physical, free; page file, free; virtual, free; extended
        sizes: [u64; 7],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, load: 0, sizes: [0; 7] };
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return u64::MAX;
    }
    status.sizes[3]
}

/// Data of a version that is not the installed one, which come from the game's servers: bytes that are here, and all.
static COMES: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];
/// What is told of it while the engine starts.
pub fn comes() -> Option<String> {
    let [come, all] = [0, 1].map(|k| COMES[k].load(Ordering::Relaxed) as f64 * 1e-6);
    (all > 0.0).then(|| format!("Докачиваю данные версии {}: {come:.0} из {all:.0} МБ", crate::replay_passport::own_build()))
}

/// `TANK_FIELD_ENGINE_TRIAL=1`: the engine is driven by the client's command line as `draw_play.exe` is, to check the pictures alone.
fn is_trial() -> bool {
    std::env::var_os("TANK_FIELD_ENGINE_TRIAL").is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Starting,
    /// It waits for a match.
    Idle,
    Opening(u8),
    Running,
    Failed,
}

/// Pictures shown in the last second, and how old they were when they were drawn.
#[derive(Default)]
pub struct Pace {
    since: Option<Instant>,
    shown: u32,
    /// The client's own pictures, and those the engine had made before.
    painted: u32,
    made: u64,
    made_rate: f32,
    /// Milliseconds a second the engine worked: on loops, on pictures, of these on questions.
    work: [f32; 3],
    /// The minimap's own window: milliseconds of a painting on its thread, and its paintings.
    pub window: f32,
    pub window_painted: u32,
    window_rate: f32,
    worked: [u64; 3],
    painted_rate: f32,
    age: f64,
    pub rate: f32,
    pub delay_ms: f32,
    /// The part of it the finished picture waited for the client.
    pub waited_ms: f32,
}

pub struct Engine {
    pub stage: Stage,
    pub playing: bool,
    pub speed: f64,
    pub loops: u32,
    /// How far the game's own clock is from the time since the first loop, once the match's script knows it.
    pub clock: Option<f32>,
    /// The loop on its way to, and percent.
    pub seeking: Option<(u32, u8)>,
    pub scrub: Option<u32>,
    audio_ready: Option<Instant>,
    /// The loading screen, as long as it is up.
    pub loading: Option<crate::loading::Loading>,
    pub error: Option<String>,
    /// What the engine answered to an order it does not take.
    pub refused: Option<(String, Instant)>,
    /// The number of the unit placed last.
    pub placed: Option<u32>,
    /// The match goes by the user's own orders, not by the replay's.
    pub sandbox: bool,
    /// Its ground is the map editor's user's own: others do not have this map.
    pub own_land: bool,
    /// Who played in the replay that is watched; it is read beside the opening.
    who: Arc<std::sync::Mutex<Option<hots_replay_card::Card>>>,
    /// The name of the replay's file, for the log.
    pub file: String,
    pub tactics: crate::engine_ui::Tactics,
    commands: Option<Sender<Command>>,
    events: Option<Receiver<Event>>,
    pub shared: Arc<Shared>,
    pub rig: crate::engine_camera::Rig,
    /// The camera is to go over to this unit.
    pub focus: Option<u32>,
    /// ... or to this place.
    pub look_at: Option<[f32; 2]>,
    pub map: crate::engine_map::MiniMap,
    pub box_of_sand: crate::engine_console::Sandbox,
    pub hero: crate::engine_hero::Panel,
    pub arena: crate::engine_arena::Arena,
    pub lessons: crate::engine_lessons::Lessons,
    pub lab: crate::engine_lab::Lab,
    pub animations: crate::animations::Animations,
    pub ar: crate::ar::Ar,
    pub cooldowns: crate::cooldowns::Cooldowns,
    pub eyes: crate::eyes::Eyes,
    /// The sandbox together with others.
    pub rooms: crate::engine_room::Rooms,
    pub editor: crate::map_editor::Editor,
    context: egui::Context,
    /// A match that is opened as soon as the size of its picture is known.
    to_open: Option<Command>,
    /// Whether a match runs meanwhile, and whether the new one's ground is the user's own.
    preparing: Option<(bool, bool, Receiver<Result<PathBuf, String>>)>,
    title: Arc<std::sync::Mutex<Option<String>>>,
    /// The picture's size that was asked for, and one that is asked for when it stays.
    size: (u32, u32),
    /// The place of the picture on the screen, in the screen's pixels.
    place: (u32, u32),
    next_size: Option<((u32, u32), Instant)>,
    view: View,
    /// The pictures of the cameras beside the main one (eyes.rs).
    others: Vec<View>,
    pub pace: Pace,
}

impl Pace {
    /// Milliseconds between two of the engine's pictures.
    pub fn period(&self) -> Option<f32> {
        (self.made_rate > 0.0).then(|| 1000.0 / self.made_rate)
    }
}
impl Engine {
    pub fn start(render_state: &RenderState, context: &egui::Context) -> Result<Self, String> {
        hots_play::play::sound::set_output(crate::engine_sound::render);
        static STARTED: AtomicBool = AtomicBool::new(false);
        if let Some(why) = obstacle(Some(render_state)) {
            return Err(why);
        }
        if STARTED.swap(true, Ordering::Relaxed) {
            return Err("Движок уже остановлен: перезапустите клиент".to_owned());
        }
        let device = unsafe {
            let device = render_state.device.as_hal::<wgpu::hal::api::Dx12>().ok_or("Нет устройства DirectX 12")?;
            std::mem::transmute_copy::<_, u64>(device.raw_device()) // the interface's pointer
        };
        let (context, context_of_all) = (context.clone(), context.clone());
        let (surface, shared) = unsafe { Surface::new(device, Box::new(move || {
            crate::engine_map_window::wake();
            context.request_repaint_after_for(crate::engine_map::ONCE, egui::ViewportId::ROOT);
        })) };
        let mut engine = Self {
            stage: Stage::Starting,
            playing: false,
            speed: 1.0,
            loops: 0,
            clock: None,
            seeking: None,
            scrub: None,
            audio_ready: None,
            loading: (!is_trial()).then(|| crate::loading::Loading::new(true)),
            error: None,
            refused: None,
            file: String::new(),
            placed: None,
            sandbox: false,
            own_land: false,
            who: Default::default(),
            tactics: Default::default(),
            commands: None,
            events: None,
            shared,
            size: (0, 0),
            rig: Default::default(),
            focus: None,
            look_at: None,
            map: crate::engine_map::MiniMap::load(),
            box_of_sand: Default::default(),
            hero: Default::default(),
            arena: Default::default(),
            lessons: Default::default(),
            lab: Default::default(),
            animations: Default::default(),
            ar: Default::default(),
            cooldowns: Default::default(),
            eyes: Default::default(),
            rooms: Default::default(),
            editor: Default::default(),
            context: context_of_all,
            to_open: None,
            preparing: None,
            title: Default::default(),
            place: (0, 0),
            next_size: None,
            view: View::new(render_state),
            others: Vec::new(),
            pace: Pace::default(),
        };
        if is_trial() {
            unsafe { live::SURFACE = Some(surface) }
            std::thread::spawn(|| hots_play::play::main(ports));
            engine.stage = Stage::Running;
        } else {
            stop_only_the_engine();
            crate::animations::give();
            hots_play::play::anim::folders(vec![crate::animations::folder()]);
            live::maps(std::iter::once(own_maps()).chain(installed_maps()).collect());
            let build = crate::replay_passport::own_build();
            if crate::places::STANDALONE {
                let _ = std::fs::create_dir_all(image().with_file_name(""));
                if !crate::places::image().is_some_and(|pack| live::image_is(pack, build)) {
                    return Err("Программа повреждена: скачайте её заново".to_owned());
                }
                if let Some(data) = crate::places::data(build) {
                    live::data_is(data);
                }
                if let (Some(folder), Some(game), Some(version)) = (crate::places::older(build), crate::places::game(), hots_game_data::older::version(build)) {
                    live::older_is(folder.clone());
                    live::first(Box::new(move || {
                        let tell = |come: u64, all: u64| {
                            COMES[0].store(come, Ordering::Relaxed);
                            COMES[1].store(all, Ordering::Relaxed);
                        };
                        let done = hots_game_data::older::prepare(game.root(), version, &folder, &tell);
                        tell(0, 0);
                        hots_game_data::older::forget(&crate::places::kept(), 30);
                        done
                    }));
                } else {
                    hots_game_data::older::forget(&crate::places::kept(), 30);
                }
            }
            let (commands, events) = live::start(&image(), surface, ports);
            (engine.commands, engine.events) = (Some(commands), Some(events));
        }
        Ok(engine)
    }

    /// Another thread may speak to the engine too (engine_room).
    pub fn commands(&self) -> Option<Sender<Command>> {
        self.commands.clone()
    }
    pub fn context(&self) -> egui::Context {
        self.context.clone()
    }
    pub fn is_preparing(&self) -> bool {
        self.preparing.is_some() || self.to_open.is_some()
    }
    pub fn send(&mut self, command: Command) {
        if crate::engine_room::is_in(self) {
            if let Some(command) = crate::engine_room::on_its_way(self, command) {
                self.send_now(command);
            }
        } else if let Some(command) = crate::engine_lessons::on_its_way(self, command) {
            self.send_now(command);
        }
    }
    pub fn send_now(&mut self, command: Command) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    pub fn send_panels(&mut self) {
        self.send(Command::Panels(crate::engine_ui::panels(self)));
    }

    /// Opens a replay: to be watched, or, with `sandbox`, its map with its heroes to play on oneself.
    pub fn open(&mut self, replay: &Path, sandbox: bool) {
        crate::engine_room::leave(self);
        self.loading.get_or_insert_with(|| crate::loading::Loading::new(false));
        self.open_now(replay, sandbox);
    }
    fn open_now(&mut self, replay: &Path, sandbox: bool) {
        self.view.history.clear();
        self.scrub = None;
        self.ar.reset_meter();
        self.preparing = None;
        self.file = replay.file_name().unwrap_or_default().to_string_lossy().into_owned();
        crate::write_runtime_log(&format!("[ENGINE] opens {}{}", self.file, if sandbox { ", as a sandbox" } else { "" }));
        let folder = engine_folder();
        let _ = std::fs::create_dir_all(&folder);
        (self.sandbox, self.own_land) = (sandbox, false);
        (self.stage, self.error, self.refused, self.placed) = (Stage::Opening(0), None, None, None);
        self.send_panels();
        (self.title, self.who) = Default::default();
        let (title, who, path) = (self.title.clone(), self.who.clone(), replay.to_owned());
        std::thread::spawn(move || {
            let name = crate::replay_passport::map_title(&path);
            *title.lock().unwrap_or_else(|e| e.into_inner()) = name;
            if let Some(card) = hots_replay_card::card(&path).ok().filter(|_| !sandbox) {
                crate::theme::letters_of_nicks(&card);
                *who.lock().unwrap_or_else(|e| e.into_inner()) = Some(card);
            }
        });
        self.to_open = Some(Command::Open { replay: replay.to_owned(), stream: folder.join("match.hsim") });
    }

    /// The nick of who led this player's hero in the replay that is watched.
    pub fn nick(&self, player: u8) -> Option<String> {
        if self.sandbox {
            return None;
        }
        let who = self.who.lock().unwrap_or_else(|e| e.into_inner());
        who.as_ref()?.player(player).filter(|one| !one.ai && !one.nick.is_empty()).map(|one| one.nick.clone())
    }

    pub fn open_start(&mut self) {
        if let Err(message) = self.start_field(crate::engine_training::DEFAULT) {
            self.error = Some(message);
        }
    }

    pub fn start_field(&mut self, slug: &str) -> Result<(), String> {
        self.begin_field(slug)?;
        crate::engine_room::leave(self);
        Ok(())
    }
    /// The same for the room one is in.
    pub fn begin_field(&mut self, slug: &str) -> Result<(), String> {
        self.begin_shaped(slug, None)
    }
    /// A map of somebody's own, for the room one is in. None: only what stands on it is his, the ground is the map's.
    pub fn begin_land(&mut self, slug: &str, shape: Option<crate::engine_training::Shape>) -> Result<(), String> {
        self.begin_shaped(slug, shape)
    }
    /// The map with a ground made in the editor.
    pub fn start_land(&mut self, slug: &str, shape: crate::engine_training::Shape) -> Result<(), String> {
        self.begin_shaped(slug, Some(shape))?;
        crate::engine_room::leave(self);
        Ok(())
    }
    fn begin_shaped(&mut self, slug: &str, shape: Option<crate::engine_training::Shape>) -> Result<(), String> {
        let slug = slug.to_owned();
        let build = crate::replay_passport::own_build();
        if !crate::engine_ui::has_sandbox(build) {
            return Err(format!("Песочница недоступна на версии {build}"));
        }
        if matches!(self.stage, Stage::Opening(_) | Stage::Failed) {
            return Err("Движок не готов сменить карту".into());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.preparing = Some((self.stage == Stage::Running, shape.is_some(), rx));
        // the map editor lays its ground anew with the old picture before the eyes
        if !(self.stage == Stage::Running && crate::map_editor::is_on(self)) {
            self.loading.get_or_insert_with(|| crate::loading::Loading::new(false));
        }
        self.error = None;
        self.stage = Stage::Opening(0);
        std::thread::spawn(move || {
            let result = crate::engine_training::any_field(&slug).ok_or_else(|| "Неизвестная карта".to_owned()).and_then(|field| {
                crate::engine_training::prepare(&engine_folder(), build, &field.slug, &field.name, shape.as_ref()).map_err(|why| format!("Не удалось открыть «{}». {why}", field.name))
            });
            let _ = tx.send(result);
        });
        Ok(())
    }

    fn poll_start(&mut self) {
        let Some((running, own_land, rx)) = &self.preparing else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Подготовка карты прервана".into()),
        };
        let (restore, own_land) = (if *running { Stage::Running } else { Stage::Idle }, *own_land);
        self.preparing = None;
        match result {
            Ok(file) => {
                self.open_now(&file, true);
                self.own_land = own_land;
            }
            Err(message) => {
                self.stage = restore;
                crate::engine_room::failed(self, &message);
                self.error = Some(message);
            }
        }
    }

    fn follow_size(&mut self, size: (u32, u32), context: &egui::Context) {
        const STILL: std::time::Duration = std::time::Duration::from_millis(250);
        if is_trial() {
            return;
        }
        if size == self.size {
            self.next_size = None;
            if let Some(open) = self.to_open.take() {
                self.send(open);
            }
            return;
        }
        match self.next_size {
            Some((next, since)) if next == size => {
                if since.elapsed() >= STILL {
                    self.size = size;
                    self.send(Command::Size(size.0, size.1));
                }
            }
            _ => self.next_size = Some((size, Instant::now())),
        }
        context.request_repaint_after(STILL);
    }

    /// A match runs, is seen, and its heroes are known.
    pub fn is_ready(&self) -> bool {
        self.stage == Stage::Running && self.view.shown.is_some() && self.tactics.knows_the_heroes()
    }
    pub fn has_failed(&self) -> Option<String> {
        (self.stage == Stage::Failed).then(|| self.error.clone().unwrap_or_default())
    }
    pub fn seen(&self) -> Seen {
        self.shared.talk.seen()
    }
    pub fn ask(&self, what: Ask) -> u64 {
        self.shared.talk.ask(what)
    }
    pub fn told(&self, ask: u64) -> Option<Answer> {
        self.shared.talk.told(ask)
    }

    /// A recorded match has stood still long before its end: said on the screen, and in the log so that the run can be repeated.
    fn stopped_early(&mut self, at: u32) {
        const LAST_SECONDS: u32 = 20 * 16;
        if self.sandbox || at + LAST_SECONDS >= self.loops {
            return;
        }
        let time = |loops: u32| format!("{}:{:02}", loops / 16 / 60, loops / 16 % 60);
        crate::write_runtime_log(&format!("[ENGINE] stopped early: loop {at} of {}, speed {}, {}", self.loops, self.speed, self.file));
        self.error = Some(format!("Матч остановился на {} из {}. Такт и реплей записаны в журнал клиента", time(at), time(self.loops)));
    }

    pub fn poll(&mut self) {
        self.poll_start();
        while let Some(Ok(event)) = self.events.as_ref().map(|events| events.try_recv()) {
            if !matches!(event, Event::Opening(1..) | Event::Blow { .. } | Event::Weapon { .. }) {
                crate::write_runtime_log(&format!("[ENGINE] {event:?}"));
            }
            crate::engine_lessons::event(self, &event);
            crate::map_editor::event(self, &event);
            match event {
                Event::Started if self.stage == Stage::Starting => self.stage = Stage::Idle,
                Event::Started => {}
                Event::Opening(percent) => self.stage = Stage::Opening(percent),
                Event::Ready { loops } => {
                    (self.stage, self.loops, self.error) = (Stage::Running, loops, None);
                    self.shared.talk.forget_the_clock();
                    self.clock = None;
                    self.box_of_sand.led_by_ai = Default::default();
                    self.arena = Default::default();
                    self.lab.begins_anew();
                    self.hero = Default::default();
                    self.tactics = Default::default();
                    self.rig = Default::default();
                    self.cooldowns = Default::default();
                    self.eyes.begins_anew();
                    self.ar.moment.begins_anew();
                    if crate::engine_room::opens(self) {
                        self.send_now(Command::Recorded(false));
                        self.send_now(Command::Seek(FIRST));
                        crate::engine_room::is_open(self);
                        continue;
                    }
                    if self.sandbox {
                        self.send(Command::Recorded(false));
                        if self.file.ends_with(".local") {
                            self.send(Command::Seek(FIRST));
                        }
                    }
                    self.send(Command::Play);
                }
                Event::State { playing, speed } => {
                    (self.playing, self.speed) = (playing, speed);
                    // a pause on the way is no end of it: the engine tells of 100 percent first
                    self.seeking = self.seeking.filter(|(_, percent)| *percent < 100);
                }
                Event::Seeking { to, percent } => self.seeking = Some((to, percent)),
                Event::End(at) => {
                    self.playing = false;
                    self.stopped_early(at);
                }
                Event::Placed { unit, .. } => {
                    self.placed = Some(unit);
                    self.arena.placed(unit);
                }
                Event::Experience { .. } => {} // nobody here asks for it
                Event::Habit { .. } | Event::Blow { .. } | Event::Weapon { .. } => {} // a scenario has heard of it (engine_lessons)
                Event::Refused { text, .. } => {
                    self.arena.refused();
                    self.refused = Some((text, Instant::now()));
                }
                Event::Error { code, text } => {
                    let fatal = matches!(code, "engine" | "memory" | "device" | "data" | "first");
                    if fatal || !matches!(self.stage, Stage::Running) {
                        self.stage = if fatal { Stage::Failed } else { Stage::Idle };
                    }
                    let why = words(code, &text);
                    if fatal || crate::engine_room::opens(self) {
                        crate::engine_room::failed(self, &why);
                    }
                    self.error = Some(why);
                }
            }
        }
        if matches!(self.stage, Stage::Running) {
            self.clock = self.shared.talk.layout().clock.or(self.clock);
        }
        if let Some(error) = self.shared.error() {
            self.error = Some(format!("Картинка движка не выходит в клиент: {error}"));
            self.stage = Stage::Failed;
        }
        crate::engine_room::go_on(self);
        crate::loading::follow(self);
        // Keep the mixer running during loading and restoration. Only fade in
        // after the first frames and the output queue have settled.
        if self.stage != Stage::Running || self.loading.is_some() || self.seeking.is_some() {
            self.audio_ready = None;
        } else {
            self.audio_ready.get_or_insert_with(Instant::now);
        }
        crate::engine_sound::tell_the_engine(self.audio_ready.is_some_and(|start| start.elapsed().as_millis() >= 250));
    }

    /// The loop of the picture that is shown, with the share between two loops.
    pub fn position(&self) -> Option<f64> {
        self.view.shown.as_ref().map(|shown| f64::from(shown.picture.at) + f64::from(shown.picture.part))
    }

    /// Goes over to the newest picture, when there is one.
    pub fn follow(&mut self, context: &egui::Context) {
        // the engine goes through what may come: the last picture stays until it is through
        if self.lessons.choice.holds_the_picture() {
            return;
        }
        if self.view.follow(&self.shared, context) {
            if self.lessons.match_.recording && !self.sandbox && self.seeking.is_none()
                && self.stage == Stage::Running && !crate::engine_lessons::has_left_the_recording(self)
                && crate::engine_lessons::now(self).is_some() {
                self.view.cache_frame();
            }
            if let Some(shown) = &self.view.shown {
                self.pace.shown += 1;
                self.pace.age += (surface::now() - shown.picture.made) as f64 * 1e-6;
            }
        }
    }

    /// Fills `rect` with the newest picture. Until the engine has drawn one of just this size the last one covers it, cut at the edges.
    /// Where the whole picture lies (it may reach out of `rect`), and its size in the engine's pixels.
    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect) -> Option<(Rect, Vec2)> {
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        self.place = (pixels.x.round() as u32, pixels.y.round() as u32);
        self.follow_size(self.place, ui.ctx());
        self.follow(ui.ctx());
        self.pace.painted += 1;
        let since = self.pace.since.get_or_insert_with(Instant::now);
        let seconds = since.elapsed().as_secs_f32();
        if seconds >= 1.0 {
            self.pace.rate = self.pace.shown as f32 / seconds;
            let made = self.shared.made.load(Ordering::Relaxed);
            (self.pace.made_rate, self.pace.painted_rate) = ((made - self.pace.made) as f32 / seconds, self.pace.painted as f32 / seconds);
            (self.pace.made, self.pace.painted) = (made, 0);
            (self.pace.window_rate, self.pace.window_painted) = (self.pace.window_painted as f32 / seconds, 0);
            for (k, work) in surface::WORK.iter().enumerate() {
                let work = work.load(Ordering::Relaxed);
                self.pace.work[k] = (work - self.pace.worked[k]) as f32 * 1e-6 / seconds;
                self.pace.worked[k] = work;
            }
            self.pace.delay_ms = (self.pace.age / f64::from(self.pace.shown.max(1))) as f32;
            self.pace.waited_ms = std::mem::take(&mut self.view.waited) / self.pace.shown.max(1) as f32;
            (self.pace.since, self.pace.shown, self.pace.age) = (Some(Instant::now()), 0, 0.0);
        }
        let shown = self.view.shown.as_ref()?;
        let size = Vec2::new(shown.textures.ring.size.0 as f32, shown.textures.ring.size.1 as f32);
        let whole = cover(rect, size);
        let part = |at: egui::Pos2| ((at - whole.min) / whole.size()).to_pos2();
        let crop = Rect::from_min_max(part(rect.min), part(rect.max));
        let target = self.scrub.take().or_else(|| self.seeking.map(|(at, _)| at));
        let preview = target.filter(|_| self.lessons.match_.recording && !self.sandbox)
            .and_then(|at| self.view.cached(at));
        if let (Some(frame), Some(mut paint)) = (preview, self.view.paint_of(crop, false)) {
            paint.groups[0] = frame.group.clone();
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, paint));
        } else {
            self.view.draw(ui, rect, crop, false);
        }
        Some((whole, size))
    }

    /// Pieces of the picture `paint` has put there, once more: over what was drawn on it since. `rect` is the one `paint` was given.
    pub fn paint_again(&self, painter: &egui::Painter, rect: Rect, pieces: Vec<Rect>) {
        if let Some(groups) = self.view.groups(false).filter(|_| !pieces.is_empty()) {
            painter.add(egui_wgpu::Callback::new_paint_callback(rect, Pieces { paint: Paint { pipeline: self.view.pipeline.clone(), groups }, pieces }));
        }
    }
    pub fn picture_size(&self) -> Option<Vec2> {
        let (w, h) = self.view.shown.as_ref()?.textures.ring.size;
        Some(Vec2::new(w as f32, h as f32))
    }
    /// The minimap's own picture; its sides, when there is one.
    pub fn minimap_size(&self) -> Option<Vec2> {
        let (w, h) = self.view.shown.as_ref()?.textures.ring.minimap;
        (w > 0).then(|| Vec2::new(w as f32, h as f32))
    }
    /// The name of the match's map.
    pub fn map_title(&self) -> Option<String> {
        self.title.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    /// What the picture shown has of holograms, and its camera.
    pub fn holograms(&self) -> hots_play::play::ar::Told {
        self.view.shown.as_ref().map(|shown| shown.textures.ring.told(shown.picture.slot)).unwrap_or_default()
    }
    /// When the engine finished the picture shown, by `surface::now()`. (Its number begins anew with every match and every size.)
    pub fn picture_made(&self) -> u64 {
        self.view.shown.as_ref().map_or(0, |shown| shown.picture.made)
    }
    /// The client's Direct3D 12 device, whose textures the engine draws into.
    pub fn device(&self) -> Option<windows::Win32::Graphics::Direct3D12::ID3D12Device> {
        unsafe { self.view.device.as_hal::<wgpu::hal::api::Dx12>() }.map(|device| device.raw_device().clone())
    }
    /// The newest picture of the `k`-th camera beside the main one, in the whole of `rect` and cut at the edges. False: there is none yet.
    pub fn paint_other(&mut self, ui: &egui::Ui, k: usize, rect: Rect) -> bool {
        while self.others.len() <= k {
            self.others.push(self.view.another(self.others.len() + 1));
        }
        let view = &mut self.others[k];
        view.follow(&self.shared, ui.ctx());
        let Some(shown) = &view.shown else { return false };
        let size = Vec2::new(shown.textures.ring.size.0 as f32, shown.textures.ring.size.1 as f32);
        let whole = cover(rect, size);
        let part = |at: egui::Pos2| ((at - whole.min) / whole.size()).to_pos2();
        view.draw(ui, rect, Rect::from_min_max(part(rect.min), part(rect.max)), false);
        true
    }
    /// Its last picture goes: another one is to stand in its place.
    pub fn forget_other(&mut self, k: usize) {
        self.others.truncate(k);
    }
    pub fn paint_minimap(&self, ui: &egui::Ui, rect: Rect) {
        self.view.draw(ui, rect, ALL, true);
    }

    pub fn report(&self) -> serde_json::Value {
        let number = |n: &std::sync::atomic::AtomicU64| n.load(Ordering::Relaxed);
        let made = number(&self.shared.made);
        serde_json::json!({
            "stage": format!("{:?}", self.stage), "playing": self.playing, "error": self.error, "clock": self.clock, "seeking": self.seeking.is_some(), "position": self.position(), "cached_frames": self.view.history.len(), "cached_seek": self.seeking.is_some_and(|(at, _)| self.view.cached(at).is_some()),
            "pictures_a_second": self.pace.rate, "delay_ms": self.pace.delay_ms, "waited_ms": self.pace.waited_ms, "made": made, "made_a_second": self.pace.made_rate, "painted_a_second": self.pace.painted_rate,
            "without_a_free_texture": number(&self.shared.skipped),
            "handing_over_us": number(&self.shared.spent) as f64 * 1e-3 / made.max(1) as f64,
            "ms_a_second_for_loops_pictures_questions": self.pace.work,
            "minimap_window_ms": self.pace.window,
            "minimap_window_a_second": self.pace.window_rate,
            "size": self.view.shown.as_ref().map(|shown| shown.textures.ring.size),
            "layout": format!("{:?}", self.shared.talk.layout()), "map": self.map.report(),
            "place": self.place, "camera": cameras(&self.shared.talk.cameras()),
            "minimap": self.view.shown.as_ref().map(|shown| shown.textures.ring.minimap),
            "arena": self.arena.report(), "hero": self.hero.report(), "lessons": self.lessons.report(), "lab": self.lab.report(), "ar": self.ar.report(), "cooldowns": crate::cooldowns::report(self), "eyes": self.eyes.report(), "animations": self.animations.report(), "room": crate::engine_room::report(self), "editor": crate::map_editor::report(self),
            "map_title": self.map_title(),
            "roster": (1..=10).map(|p| crate::engine_ui::hero_index(self, p)).collect::<Vec<_>>(),
            "refused": self.refused.as_ref().map(|refused| &refused.0), "tactics": self.tactics.report(&self.seen()),
        })
    }
    pub fn rate(&self) -> (f32, f32) {
        (self.pace.rate, self.pace.delay_ms)
    }
}

fn cameras(c: &surface::camera::Cameras) -> serde_json::Value {
    let pose = |p: &surface::camera::Pose| {
        let v = p.view();
        serde_json::json!({"eye": p.eye, "at": p.at, "yaw": v.yaw, "pitch": v.pitch, "distance": v.distance, "fov": p.fov, "aspect": p.aspect, "near": p.near, "far": p.far})
    };
    serde_json::json!({"game": pose(&c.game), "shown": pose(&c.shown), "map": c.map, "loop": c.at, "free_pictures": c.free})
}

fn ports() -> Box<dyn Iterator<Item = &'static hots_play::rt::Port>> {
    Box::new(hots_play::ports())
}

/// This run has no client: the engine goes through a match by its command line (analysis/run.rs).
pub fn without_a_picture(build: u32) -> Result<(), String> {
    live::maps(std::iter::once(own_maps()).chain(installed_maps()).collect());
    if crate::places::STANDALONE && !crate::places::image().is_some_and(|pack| live::image_is(pack, build)) {
        return Err("Программа повреждена: скачайте её заново".to_owned());
    }
    let data = crate::places::data(build).ok_or_else(|| format!("нет данных игры версии {build}"))?;
    live::data_is(std::path::absolute(&data).unwrap_or(data));
    if let (Some(folder), Some(game), Some(version)) = (crate::places::older(build), crate::places::game(), hots_game_data::older::version(build)) {
        hots_game_data::older::prepare(game.root(), version, &folder, &|_, _| {})?;
        live::older_is(folder);
    }
    Ok(())
}
/// The file with which the client's own arena is opened in this version, for an engine of a step like that.
pub fn scene_without_a_replay(build: u32) -> Result<PathBuf, String> {
    let slug = crate::engine_training::DEFAULT;
    let ready = engine_folder().join(format!("{slug}-{build}.local"));
    match crate::engine_training::prepare(&engine_folder(), build, slug, "Арена", None) {
        // the client itself may stand on this very map now, then nobody can write it, and it is there
        Err(_) if ready.is_file() => Ok(ready),
        made => made.map_err(|why| format!("арена для версии {build} не открылась: {why}")),
    }
}
pub fn play_without_a_picture() -> i32 {
    hots_play::play::main(ports)
}

/// The client is built so that a panic ends the program. One on the engine's thread is to end the engine alone: `stop` tells the client
/// and lets that thread go, and never comes back from here.
fn stop_only_the_engine() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        if std::thread::current().name() == Some("engine") {
            if let Some(at)=why.location(){crate::diagnostics::failure(at,"engine panic",&why.to_string());}
            unsafe { hots_play::play::stop(&why.to_string()) }
        }
        before(why)
    }));
}

/// The sandbox on a map of its own begins here: the loops before it make the map ready.
pub const FIRST: u32 = 112;
/// The map a sandbox without a replay stands on, by its name in the list; None: something else is open.
pub fn field_of(engine: &Engine) -> Option<String> {
    let build = crate::replay_passport::own_build();
    engine.file.strip_suffix(&format!("-{build}.local")).map(str::to_owned)
}
/// The file such a map was written to (engine_training.rs).
pub fn map_file(slug: &str) -> PathBuf {
    own_maps().join(crate::engine_training::written(crate::replay_passport::own_build(), slug))
}
pub(crate) fn engine_folder() -> PathBuf {
    crate::places::local().join("engine-live")
}
/// Maps of the client's own, laid out as the installed game's folder `maps`.
fn own_maps() -> PathBuf {
    engine_folder().join("maps")
}
fn installed_maps() -> Option<PathBuf> {
    hots_game_data::discover_installation().ok().map(|install| install.root().join("maps"))
}

/// The engine's own answer to a call of Direct3D that failed (rva c91a10): it ends itself with the same code as when its data is wrong.
const D3D_FAILED: &str = "< c91a10 <";

fn words(code: &str, text: &str) -> String {
    match code {
        "data" if text.contains(D3D_FAILED) => "Драйвер видеокарты сбросился, картинка потеряна. Файлы игры в порядке: перезапустите клиент".to_owned(),
        "data" => "Файлы установленной игры не той сборки, на которую рассчитан движок. Дождитесь конца обновления игры или возьмите новую версию программы".to_owned(),
        "memory" => "Движку не хватило памяти. Закройте игру или другие программы и перезапустите клиент".to_owned(),
        "device" => format!("Видеокарта отказала движку: {text}"),
        "replay" => format!("Движок не открыл этот реплей: {text}"),
        "first" => text.to_owned(),
        "seek" => format!("Перемотать не удалось: {text}"),
        _ => format!("Движок остановился: {text}"),
    }
}

const ALL: Rect = Rect { min: egui::Pos2::ZERO, max: egui::Pos2::new(1.0, 1.0) };
/// The smallest place around `rect` with the picture's sides.
fn cover(rect: Rect, size: Vec2) -> Rect {
    let scale = (rect.width() / size.x.max(1.0)).max(rect.height() / size.y.max(1.0));
    Rect::from_center_size(rect.center(), size * scale)
}

/// A ring's textures as wgpu knows them.
struct Textures {
    ring: Arc<Ring>,
    frames: Vec<wgpu::BindGroup>,
    minimaps: Vec<wgpu::BindGroup>,
}
struct Held {
    textures: Arc<Textures>,
    picture: Picture,
}
struct CachedFrame {
    at: u32,
    target: wgpu::TextureView,
    group: wgpu::BindGroup,
}
struct View {
    history: std::collections::VecDeque<CachedFrame>,
    reduce: Arc<wgpu::RenderPipeline>,
    full: wgpu::BindGroup,
    /// 0: the main camera's, k: the k-th one beside it.
    of: usize,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: Arc<wgpu::RenderPipeline>,
    /// For a picture that is shown much smaller than it is.
    smaller: Arc<wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    /// Which part of the frame and of the minimap is shown: left, top, right, bottom, 0..1.
    parts: [(wgpu::Buffer, wgpu::BindGroup); 2],
    /// The picture on the screen, and a newer one the video card has not finished yet.
    shown: Option<Held>,
    next: Option<Held>,
    meeting: surface::Meeting,
    /// How long the pictures taken since the last second had lain about finished, in ms.
    waited: f32,
}

/// The picture's values are those of the screen already (sRGB ones), and its alpha means nothing (the game's blending does not keep it).
const SHADER: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(1) @binding(0) var<uniform> part: vec4<f32>;
struct Corner { @builtin(position) place: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn corner(@builtin(vertex_index) k: u32) -> Corner {
    let at = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u));
    return Corner(vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), mix(part.xy, part.zw, at));
}
fn linear(x: vec3<f32>) -> vec4<f32> { return vec4<f32>(select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045)), 1.0); }
@fragment fn as_it_is(c: Corner) -> @location(0) vec4<f32> { return vec4<f32>(textureSample(picture, smooth_sampler, c.uv).rgb, 1.0); }
@fragment fn to_linear(c: Corner) -> @location(0) vec4<f32> { return linear(textureSample(picture, smooth_sampler, c.uv).rgb); }
// the mean of what a pixel covers, four places of it, each between four of the picture's own pixels
fn mean(uv: vec2<f32>) -> vec3<f32> {
    let step = vec2<f32>(dpdx(uv.x), dpdy(uv.y)) * 0.25;
    return (textureSample(picture, smooth_sampler, uv + step).rgb + textureSample(picture, smooth_sampler, uv - step).rgb
        + textureSample(picture, smooth_sampler, uv + vec2<f32>(step.x, -step.y)).rgb + textureSample(picture, smooth_sampler, uv + vec2<f32>(-step.x, step.y)).rgb) * 0.25;
}
@fragment fn as_it_is_smaller(c: Corner) -> @location(0) vec4<f32> { return vec4<f32>(mean(c.uv), 1.0); }
@fragment fn to_linear_smaller(c: Corner) -> @location(0) vec4<f32> { return linear(mean(c.uv)); }";

impl View {
    fn new(state: &RenderState) -> Self {
        let device = &state.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("engine picture"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let group = |binding: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("engine picture"), entries: binding });
        let entry = |binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let (seen, corners) = (wgpu::ShaderStages::FRAGMENT, wgpu::ShaderStages::VERTEX);
        // both ways to draw it take the same textures
        let groups = [
            group(&[
                entry(0, seen, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(1, seen, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ]),
            group(&[entry(0, corners, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })]),
        ];
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("engine picture"), bind_group_layouts: &[&groups[0], &groups[1]], push_constant_ranges: &[] });
        let made = |of_srgb: &str, else_: &str, format: wgpu::TextureFormat| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("engine picture"),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("corner"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if format.is_srgb() { of_srgb } else { else_ }),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview: None,
            cache: None,
        });
        let (pipeline, smaller) = (Arc::new(made("to_linear", "as_it_is", state.target_format)), Arc::new(made("to_linear_smaller", "as_it_is_smaller", state.target_format)));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let parts = Self::parts(device, &pipeline);
        let reduce = Arc::new(made("to_linear_smaller", "as_it_is_smaller", wgpu::TextureFormat::Rgba8Unorm));
        let [(buffer, full), _] = Self::parts(device, &pipeline);
        state.queue.write_buffer(&buffer, 0, &[0.0f32, 0.0, 1.0, 1.0].map(f32::to_le_bytes).concat());
        Self { history: Default::default(), reduce, full, of: 0, device: device.clone(), queue: state.queue.clone(), pipeline, smaller, sampler, parts, shown: None, next: None, meeting: Default::default(), waited: 0.0 }
    }
    /// The same for a camera beside the main one.
    fn another(&self, of: usize) -> Self {
        Self {
            history: Default::default(), reduce: self.reduce.clone(), full: self.full.clone(),
            of, device: self.device.clone(), queue: self.queue.clone(), pipeline: self.smaller.clone(), smaller: self.smaller.clone(), sampler: self.sampler.clone(),
            parts: Self::parts(&self.device, &self.pipeline), shown: None, next: None, meeting: Default::default(), waited: 0.0,
        }
    }
    fn parts(device: &wgpu::Device, pipeline: &wgpu::RenderPipeline) -> [(wgpu::Buffer, wgpu::BindGroup); 2] {
        std::array::from_fn(|_| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("engine picture"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("engine picture"),
                layout: &pipeline.get_bind_group_layout(1),
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
            });
            (buffer, group)
        })
    }

    /// Goes over to the newest finished picture. True when there is another one now.
    fn follow(&mut self, shared: &Shared, context: &egui::Context) -> bool {
        if self.next.is_none() {
            let Some(ring) = shared.ring_of(self.of) else { return false };
            let known = self.shown.as_ref().filter(|shown| Arc::ptr_eq(&shown.textures.ring, &ring));
            if let Some(picture) = ring.take(known.map_or(0, |shown| shown.picture.number), self.meeting.stays_behind()) {
                let textures = known.map(|shown| shown.textures.clone()).unwrap_or_else(|| Arc::new(self.import(ring)));
                self.next = Some(Held { textures, picture });
            }
        }
        let ready = self.next.as_ref().is_some_and(|next| next.textures.ring.is_ready(next.picture.number));
        if !ready {
            if self.next.is_some() {
                // the engine wakes the client when the picture is done; this is for the case that it cannot
                context.request_repaint_after(std::time::Duration::from_millis(8));
            }
            return false;
        }
        if let Some(next) = &self.next {
            self.waited += self.meeting.taken(&next.picture, shared);
        }
        if let Some(old) = std::mem::replace(&mut self.shown, self.next.take()) {
            // all that was drawn with it is submitted already
            self.queue.on_submitted_work_done(move || old.textures.ring.give(old.picture.slot));
        }
        true
    }

    // One preview per pair of loops. Only the displayed image is cached,
    // never its input state or the engine-owned shared texture slot.
    fn cached(&self, at: u32) -> Option<&CachedFrame> {
        self.history.iter().min_by_key(|frame| frame.at.abs_diff(at)).filter(|frame| frame.at.abs_diff(at) <= 2)
    }
    fn cache_frame(&mut self) {
        let Some(shown) = &self.shown else { return };
        let at = shown.picture.at;
        if self.history.iter().any(|frame| frame.at / 2 == at / 2) { return }
        let Some(source) = shown.textures.frames.get(shown.picture.slot) else { return };
        // 256 x 512 x 288 RGBA, 144 MiB of pixels. Reuse the oldest target.
        let mut frame = if self.history.len() >= 256 {
            self.history.pop_front().unwrap()
        } else {
            let target = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("replay preview"),
                size: wgpu::Extent3d { width: 512, height: 288, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }).create_view(&Default::default());
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("replay preview"), layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&target) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            CachedFrame { at, target, group }
        };
        frame.at = at;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("replay preview"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.target, resolve_target: None, depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.reduce);
            pass.set_bind_group(0, source, &[]);
            pass.set_bind_group(1, &self.full, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        self.history.push_back(frame);
    }

    fn import(&self, ring: Arc<Ring>) -> Textures {
        let format = if ring.format == 87 { wgpu::TextureFormat::Bgra8Unorm } else { wgpu::TextureFormat::Rgba8Unorm };
        let group = |resource: u64, (width, height): (u32, u32)| {
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            // the resource's pointer is what the wrapper consists of; the copy counts as one more owner
            let texture = unsafe {
                let hal = wgpu::hal::dx12::Device::texture_from_raw(owned(resource), format, wgpu::TextureDimension::D2, size, 1, 1);
                self.device.create_texture_from_hal::<wgpu::hal::api::Dx12>(
                    hal,
                    &wgpu::TextureDescriptor {
                        label: Some("engine picture"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                )
            };
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("engine picture"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        };
        let frames = ring.slots.iter().filter(|slot| slot.frame != 0).map(|slot| group(slot.frame, ring.size)).collect();
        let minimaps = ring.slots.iter().filter(|slot| slot.minimap != 0).map(|slot| group(slot.minimap, ring.minimap)).collect();
        Textures { ring, frames, minimaps }
    }

    fn draw(&self, ui: &egui::Ui, rect: Rect, part: Rect, minimap: bool) {
        if let Some(paint) = self.paint_of(part, minimap) {
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, paint));
        }
    }
    fn groups(&self, minimap: bool) -> Option<[wgpu::BindGroup; 2]> {
        let shown = self.shown.as_ref()?;
        let groups = if minimap { &shown.textures.minimaps } else { &shown.textures.frames };
        Some([groups.get(shown.picture.slot)?.clone(), self.parts[usize::from(minimap)].1.clone()])
    }
    fn paint_of(&self, part: Rect, minimap: bool) -> Option<Paint> {
        let groups = self.groups(minimap)?;
        let buffer = &self.parts[usize::from(minimap)].0;
        let sides = [part.min.x, part.min.y, part.max.x, part.max.y];
        self.queue.write_buffer(buffer, 0, &sides.map(f32::to_le_bytes).concat());
        Some(Paint { pipeline: self.pipeline.clone(), groups })
    }
}

/// `T` is a COM interface's wrapper (ID3D12Resource of the `windows` crate wgpu uses): one pointer.
unsafe fn owned<T>(object: u64) -> T {
    assert_eq!(std::mem::size_of::<T>(), 8);
    let methods = *(object as *const *const extern "system" fn(u64) -> u32);
    (*methods.add(1))(object); // AddRef
    std::mem::transmute_copy(&object)
}

struct Paint {
    pipeline: Arc<wgpu::RenderPipeline>,
    groups: [wgpu::BindGroup; 2],
}
/// Only these pieces of it, in points.
struct Pieces {
    paint: Paint,
    pieces: Vec<Rect>,
}
impl egui_wgpu::CallbackTrait for Pieces {
    fn paint(&self, info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, _: &egui_wgpu::CallbackResources) {
        let (clip, scale) = (info.clip_rect_in_pixels(), info.pixels_per_point);
        let (left, top) = (clip.left_px.max(0) as f32, clip.top_px.max(0) as f32);
        let (right, bottom) = (left + clip.width_px.max(0) as f32, top + clip.height_px.max(0) as f32);
        pass.set_pipeline(&self.paint.pipeline);
        pass.set_bind_group(0, &self.paint.groups[0], &[]);
        pass.set_bind_group(1, &self.paint.groups[1], &[]);
        for piece in &self.pieces {
            let (a, b) = ((piece.min.x * scale).round().max(left), (piece.min.y * scale).round().max(top));
            let (c, d) = ((piece.max.x * scale).round().min(right), (piece.max.y * scale).round().min(bottom));
            if c > a && d > b {
                pass.set_scissor_rect(a as u32, b as u32, (c - a) as u32, (d - b) as u32);
                pass.draw(0..3, 0..1);
            }
        }
        pass.set_scissor_rect(left as u32, top as u32, (right - left) as u32, (bottom - top) as u32);
    }
}
impl egui_wgpu::CallbackTrait for Paint {
    fn paint(&self, _: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, _: &egui_wgpu::CallbackResources) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &self.groups[1], &[]);
        pass.draw(0..3, 0..1);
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
