//! File-driven self-test harness: drives the running app without mouse or
//! keyboard input, so map loads, camera, casts, screenshots and state dumps
//! can be checked by scripts.
//!
//! Enable it by starting the app with `TANK_FIELD_AUTOMATION=<dir>`. The app
//! creates `<dir>/inbox` and `<dir>/out` and polls the inbox. Every `*.txt`
//! file dropped there is one batch, run in file-name order:
//! - `<dir>/out/<stem>.log`: one line per command (`ok …` / `error …`);
//! - `<dir>/out/<stem>.done`: written last, `ok` or `error: …`.
//! Screenshots go to `<dir>/out/<name>.png` and state dumps to
//! `<dir>/out/<name>.json`. To avoid reading a half-written batch, write it as
//! `*.tmp` and rename it to `*.txt`.
//!
//! One command per line; `#` starts a comment.
//!   wait_loaded [timeout_s]      wait until the selected map is installed
//!   wait <seconds>               let the live game run (wall clock)
//!   map <index>                  switch battleground (0-based, as in the UI)
//!   hero <blue|red> <1-5> <Id>   change a roster slot (reloads heroes)
//!   select <unit>                select hero unit 1-10 (also sets fog team)
//!   focus <unit> [zoom]          center the camera on a hero
//!   camera <game|top|fit|free|hero|third>
//!   zoom <z>                     camera zoom (0.18-4; smaller is closer)
//!   pan <x> <y>                  center the camera on a map point
//!   fog <on|off>                 game fog of war
//!   overlay <grid|ranges|vision|structures> <on|off>
//!   cast <unit> <slot|AbilityId> [self | unit <id> | point <x> <y> | offset <dx> <dy>]
//!                                slot is Q W E R D, Ability1…, Heroic, Trait,
//!                                Active1-6; the default target is the caster
//!   move <unit> <x> <y> | stop <unit>
//!   replay <path>                open a replay file (computed by the engine, played while it is)
//!   play <on|off> | seek <s> | speed <x> | workspace <replay|tactics>
//!   look <yaw> <pitch> <zoom>    angles in radians of the present view, over the engine's picture as well
//!   window <WIDTHxHEIGHT|full>   size of the window in points, or the whole screen
//!   input spot slot <Slot> | spot portrait | spot talent <player> <cell 0-6>  the pointer to a place of the engine's interface
//!   input at <x> <y> | wheel <points> | <down|up> <left|right|middle> | key <down|up> <Name> | shift <on|off> | alone <on|off> (whoever sits at the computer is left out)
//!                                the mouse and the keyboard, as if from the window (points); one of them a frame
//!   side <left|right|talents> <on|off>  a side panel open or folded
//!   screenshot <name>            next presented frame → <name>.png
//!   state <name> [actor-filter]  heroes, actor machine and slots → <name>.json
//!   log <text>                   marker in tank-field-native-runtime.log
//!   quit                         close the app

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::{CameraMode, NativeApp};

pub struct Automation {
    root: PathBuf,
    inbox: PathBuf,
    out: PathBuf,
    batch: Option<Batch>,
    last_poll: Option<Instant>,
    pub input: Input,
}

/// The mouse and the keyboard of a batch, on their way into the next frame.
#[derive(Default)]
pub struct Input {
    at: egui::Pos2,
    shift: bool,
    ctrl: bool,
    alt: bool,
    /// Whoever sits at the computer meanwhile does not take part: their mouse and keys are left out.
    alone: bool,
    events: Vec<egui::Event>,
}
impl Input {
    pub fn hand_over(&mut self, raw: &mut egui::RawInput) {
        if self.alone {
            use egui::Event::*;
            raw.modifiers = Default::default();
            raw.focused = true;
            raw.events.retain(|event| {
                !matches!(event, PointerMoved(_) | MouseMoved(_) | PointerButton { .. } | PointerGone | MouseWheel { .. } | Zoom(_) | Touch { .. } | Key { .. } | Text(_) | Paste(_) | Copy | Cut)
            });
        }
        raw.modifiers.shift |= self.shift;
        raw.modifiers.ctrl |= self.ctrl;
        raw.modifiers.alt |= self.alt;
        raw.modifiers.command |= self.ctrl;
        raw.events.append(&mut self.events);
    }

    fn point(&mut self, at: egui::Pos2) {
        self.at = at;
        self.events.push(egui::Event::PointerMoved(at));
    }

    fn take(&mut self, words: &mut std::str::SplitWhitespace<'_>) -> Result<String, String> {
        let modifiers = egui::Modifiers { shift: self.shift, alt: self.alt, ctrl: self.ctrl, command: self.ctrl, ..Default::default() };
        let what = words.next().ok_or("missing what")?;
        match what {
            "at" => {
                self.at = egui::pos2(number(words.next(), "x")?, number(words.next(), "y")?);
                self.events.push(egui::Event::PointerMoved(self.at));
            }
            "wheel" => self.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, number(words.next(), "points")?),
                modifiers,
            }),
            // the mouse itself, whose pointer may be away
            "mouse" => self.events.push(egui::Event::MouseMoved(egui::vec2(number(words.next(), "x")?, number(words.next(), "y")?))),
            "down" | "up" => {
                let button = match words.next() {
                    Some("left") => egui::PointerButton::Primary,
                    Some("right") => egui::PointerButton::Secondary,
                    Some("middle") => egui::PointerButton::Middle,
                    other => return Err(format!("expected left/right/middle, got {other:?}")),
                };
                self.events.push(egui::Event::PointerButton { pos: self.at, button, pressed: what == "down", modifiers });
            }
            "key" => {
                let pressed = words.next() == Some("down");
                let name = words.next().ok_or("missing key")?;
                let key = egui::Key::from_name(name).ok_or_else(|| format!("no key {name}"))?;
                self.events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
            }
            "text" => self.events.push(egui::Event::Text(words.by_ref().collect::<Vec<_>>().join(" "))),
            // what a keyboard's Ctrl+C and Ctrl+V become on their way to egui
            "copy" => self.events.push(egui::Event::Copy),
            "paste" => self.events.push(egui::Event::Paste(words.by_ref().collect::<Vec<_>>().join(" "))),
            "shift" => self.shift = switch(words.next())?,
            "ctrl" => self.ctrl = switch(words.next())?,
            "alt" => self.alt = switch(words.next())?,
            "alone" => self.alone = switch(words.next())?,
            "touch" => {
                let phase = match words.next() {
                    Some("start") => egui::TouchPhase::Start,
                    Some("move") => egui::TouchPhase::Move,
                    Some("end") => egui::TouchPhase::End,
                    other => return Err(format!("expected start/move/end, got {other:?}")),
                };
                // both fingers of a gesture in one frame, as a screen reports them
                while let Some(id) = words.next() {
                    let id = egui::TouchId(id.parse().map_err(|_| "a finger's number")?);
                    let pos = egui::pos2(number(words.next(), "x")?, number(words.next(), "y")?);
                    self.events.push(egui::Event::Touch { device_id: egui::TouchDeviceId(1), id, phase, pos, force: None });
                }
            }
            other => return Err(format!("unknown input {other}")),
        }
        Ok(what.to_owned())
    }
}

struct Batch {
    stem: String,
    lines: VecDeque<(usize, String)>,
    log: String,
    wait: Option<Wait>,
    failed: Option<String>,
}

enum Wait {
    Until(Instant),
    Loaded { deadline: Instant, line: String },
    Screenshot { name: String, deadline: Instant, line: String },
}

impl Automation {
    pub fn from_env() -> Option<Self> {
        let root = PathBuf::from(std::env::var_os("TANK_FIELD_AUTOMATION")?);
        let inbox = root.join("inbox");
        let out = root.join("out");
        if let Err(error) = std::fs::create_dir_all(&inbox).and_then(|_| std::fs::create_dir_all(&out)) {
            crate::write_runtime_log(&format!("[AUTOMATION] cannot create {}: {error}", root.display()));
            return None;
        }
        crate::write_runtime_log(&format!("[AUTOMATION] watching {}", inbox.display()));
        Some(Self {
            root,
            inbox,
            out,
            batch: None,
            input: Input::default(),
            last_poll: None,
        })
    }

    pub fn tick(&mut self, app: &mut NativeApp, context: &egui::Context) {
        let screenshots = context.input(|input| {
            input
                .raw
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        if self.batch.is_none() {
            let due = self
                .last_poll
                .is_none_or(|last| last.elapsed() >= Duration::from_millis(250));
            if due {
                self.last_poll = Some(Instant::now());
                self.batch = self.next_batch();
            }
            if self.batch.is_none() {
                context.request_repaint_after(Duration::from_millis(250));
                return;
            }
        }
        context.request_repaint_after(Duration::from_millis(16));
        let out = self.out.clone();
        let Some(batch) = self.batch.as_mut() else {
            return;
        };
        if let Some(error) = app.engine.as_ref().filter(|_| app.engine_shown).and_then(|engine| engine.has_failed()) {
            if batch.failed.is_none() {
                batch.wait = None;
                batch.fail("the engine", error);
            }
        }
        // A handful of immediate commands per frame; waits end the frame.
        for _ in 0..64 {
            if let Some(wait) = batch.wait.take() {
                match wait {
                    Wait::Until(deadline) => {
                        if Instant::now() < deadline {
                            batch.wait = Some(Wait::Until(deadline));
                            return;
                        }
                    }
                    Wait::Loaded { deadline, line } => {
                        if scene_ready(app) {
                            batch.ok(&line, "loaded");
                        } else if !app.scene_loader.is_loading()
                            && app.scene_error.is_some()
                            && app.scene_requested_map == Some(app.selected_map)
                        {
                            batch.fail(&line, app.scene_error.clone().unwrap_or_default());
                        } else if Instant::now() >= deadline {
                            batch.fail(&line, "timeout".to_owned());
                        } else {
                            batch.wait = Some(Wait::Loaded { deadline, line });
                            return;
                        }
                    }
                    Wait::Screenshot { name, deadline, line } => {
                        if let Some(image) = screenshots.last() {
                            let path = out.join(format!("{name}.png"));
                            match save_png(&path, image) {
                                Ok(()) => batch.ok(&line, &path.display().to_string()),
                                Err(error) => batch.fail(&line, error),
                            }
                        } else if Instant::now() >= deadline {
                            batch.fail(&line, "no frame was captured".to_owned());
                        } else {
                            batch.wait = Some(Wait::Screenshot { name, deadline, line });
                            return;
                        }
                    }
                }
            }
            if batch.failed.is_some() {
                batch.lines.clear();
            }
            let Some((number, line)) = batch.lines.pop_front() else {
                break;
            };
            let label = format!("{number}: {line}");
            crate::write_runtime_log(&format!("[AUTOMATION] {} {label}", batch.stem));
            if let Some(what) = line.strip_prefix("input spot ") {
                let words: Vec<&str> = what.split_whitespace().collect();
                match app.engine.as_ref().and_then(|engine| crate::engine_ui::spot(engine, &words)) {
                    Some(at) => {
                        self.input.point(at);
                        batch.ok(&label, &format!("{at:?}"));
                    }
                    None => batch.fail(&label, "it is not on the picture".to_owned()),
                }
                return;
            }
            if let Some(what) = line.strip_prefix("input ") {
                match self.input.take(&mut what.split_whitespace()) {
                    Ok(detail) => batch.ok(&label, &detail),
                    Err(error) => batch.fail(&label, error),
                }
                return;
            }
            match run_command(app, context, &out, &line) {
                Ok(Step::Done(detail)) => batch.ok(&label, &detail),
                Ok(Step::Wait(wait)) => {
                    batch.wait = Some(match wait {
                        PendingWait::Seconds(seconds) => {
                            batch.ok(&label, "");
                            Wait::Until(Instant::now() + Duration::from_secs_f32(seconds.max(0.0)))
                        }
                        PendingWait::Loaded(timeout) => Wait::Loaded {
                            deadline: Instant::now() + Duration::from_secs_f32(timeout),
                            line: label,
                        },
                        PendingWait::Screenshot(name) => Wait::Screenshot {
                            name,
                            deadline: Instant::now() + Duration::from_secs(5),
                            line: label,
                        },
                    });
                    return;
                }
                Ok(Step::Quit) => {
                    batch.ok(&label, "closing");
                    self.finish();
                    context.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                Err(error) => batch.fail(&label, error),
            }
        }
        let finished = self
            .batch
            .as_ref()
            .is_some_and(|batch| batch.wait.is_none() && batch.lines.is_empty());
        if finished {
            self.finish();
            // a check that has nothing more to do does not stay open
            if std::env::var_os("TANK_FIELD_AUTOMATION_ONCE").is_some() {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn next_batch(&self) -> Option<Batch> {
        let mut files = std::fs::read_dir(&self.inbox)
            .ok()?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("txt")))
            .collect::<Vec<_>>();
        files.sort();
        let path = files.into_iter().next()?;
        let stem = path.file_stem()?.to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path);
        let running = self.out.join(format!("{stem}.txt"));
        let _ = std::fs::remove_file(&running);
        if std::fs::rename(&path, &running).is_err() {
            let _ = std::fs::remove_file(&path);
        }
        let _ = std::fs::remove_file(self.out.join(format!("{stem}.done")));
        let mut batch = Batch {
            stem,
            lines: VecDeque::new(),
            log: String::new(),
            wait: None,
            failed: None,
        };
        match text {
            Ok(text) => {
                batch.lines = text
                    .trim_start_matches('\u{feff}')
                    .lines()
                    .enumerate()
                    .map(|(index, line)| (index + 1, line.split('#').next().unwrap_or("").trim().to_owned()))
                    .filter(|(_, line)| !line.is_empty())
                    .collect();
            }
            Err(error) => batch.failed = Some(format!("cannot read batch: {error}")),
        }
        crate::write_runtime_log(&format!(
            "[AUTOMATION] batch {} ({} commands) from {}",
            batch.stem,
            batch.lines.len(),
            self.root.display()
        ));
        Some(batch)
    }

    fn finish(&mut self) {
        let Some(batch) = self.batch.take() else {
            return;
        };
        let _ = std::fs::write(self.out.join(format!("{}.log", batch.stem)), &batch.log);
        let status = batch
            .failed
            .as_deref()
            .map_or_else(|| "ok".to_owned(), |error| format!("error: {error}"));
        crate::write_runtime_log(&format!("[AUTOMATION] batch {} {status}", batch.stem));
        let _ = std::fs::write(self.out.join(format!("{}.done", batch.stem)), status);
    }
}

impl Batch {
    fn ok(&mut self, line: &str, detail: &str) {
        let _ = writeln!(self.log, "ok {line}{}{detail}", if detail.is_empty() { "" } else { " -> " });
    }

    fn fail(&mut self, line: &str, error: String) {
        let _ = writeln!(self.log, "error {line} -> {error}");
        crate::write_runtime_log(&format!("[AUTOMATION] error {line} -> {error}"));
        self.failed.get_or_insert(format!("{line}: {error}"));
    }
}

enum Step {
    Done(String),
    Wait(PendingWait),
    Quit,
}

enum PendingWait {
    Seconds(f32),
    Loaded(f32),
    Screenshot(String),
}

fn scene_ready(app: &NativeApp) -> bool {
    if let Some(engine) = app.engine.as_ref().filter(|_| app.engine_shown) {
        return engine.is_ready() || engine.error.is_some();
    }
    !app.scene_loader.is_loading()
        && app.replay.as_ref().is_none_or(|replay| replay.playback.is_some() || replay.error.is_some())
        && app.scene_requested_map == Some(app.selected_map)
        && app
            .scene
            .as_ref()
            .is_some_and(|scene| scene.loaded_map == app.selected_map)
}

fn number<T: std::str::FromStr>(value: Option<&str>, what: &str) -> Result<T, String> {
    let value = value.ok_or_else(|| format!("missing {what}"))?;
    value.parse::<T>().map_err(|_| format!("bad {what}: {value}"))
}

fn switch(value: Option<&str>) -> Result<bool, String> {
    match value.map(str::to_ascii_lowercase).as_deref() {
        Some("on" | "1" | "true") => Ok(true),
        Some("off" | "0" | "false") => Ok(false),
        other => Err(format!("expected on/off, got {other:?}")),
    }
}

fn hero_unit(value: Option<&str>) -> Result<u32, String> {
    let unit = number::<u32>(value, "unit")?;
    if (1..=10).contains(&unit) {
        Ok(unit)
    } else {
        Err(format!("hero units are 1-10, got {unit}"))
    }
}

fn run_command(
    app: &mut NativeApp,
    context: &egui::Context,
    out: &Path,
    line: &str,
) -> Result<Step, String> {
    let mut words = line.split_whitespace();
    let command = words.next().unwrap_or_default().to_ascii_lowercase();
    let done = |detail: String| Ok(Step::Done(detail));
    match command.as_str() {
        "wait" => Ok(Step::Wait(PendingWait::Seconds(number(words.next(), "seconds")?))),
        "wait_loaded" => Ok(Step::Wait(PendingWait::Loaded(
            words.next().map_or(Ok(180.0), |value| number(Some(value), "timeout"))?,
        ))),
        "screenshot" => {
            let name = words.next().ok_or("missing name")?.to_owned();
            context.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            Ok(Step::Wait(PendingWait::Screenshot(name)))
        }
        "quit" => Ok(Step::Quit),
        "support_report" => done(crate::diagnostics::export().map_err(|e|e.to_string())?.display().to_string()),
        "log" => {
            let text = line.split_once(char::is_whitespace).map_or("", |(_, rest)| rest.trim());
            crate::write_runtime_log(&format!("[AUTOMATION] mark {text}"));
            done(String::new())
        }
        "map" => {
            let index = number::<usize>(words.next(), "map index")?;
            if index >= crate::ui::map_count() {
                return Err(format!("map index must be below {}", crate::ui::map_count()));
            }
            app.selected_map = index;
            done(crate::ui::map_slug(index).to_owned())
        }
        "hero" => {
            let blue = match words.next().map(str::to_ascii_lowercase).as_deref() {
                Some("blue") => true,
                Some("red") => false,
                other => return Err(format!("expected blue/red, got {other:?}")),
            };
            let slot = number::<usize>(words.next(), "slot")?;
            if !(1..=5).contains(&slot) {
                return Err("slot must be 1-5".to_owned());
            }
            let id = words.next().ok_or("missing hero id")?;
            let index = crate::hero_catalog::index_by_id(id);
            let roster = if blue { &mut app.blue_roster } else { &mut app.red_roster };
            roster[slot - 1] = index;
            app.scene_requested_map = None;
            app.hero_swap_slot = Some((blue, slot - 1));
            done(format!("catalog index {index}"))
        }
        "select" => {
            let unit = hero_unit(words.next())?;
            app.select_gameplay_unit_id(unit);
            app.fog_team = if unit <= 5 {
                hots_replay_core::TEAM_BLUE
            } else {
                hots_replay_core::TEAM_RED
            };
            done(String::new())
        }
        "focus" => {
            let unit = hero_unit(words.next())?;
            let scene = app.scene.as_ref().ok_or("no scene")?;
            let hero = scene.hero_snapshot(unit).ok_or("hero not spawned")?;
            app.camera_pan = scene.camera_pan_for_map_position(hero.position);
            app.camera_zoom = words
                .next()
                .map_or(Ok(app.camera_zoom), |value| number::<f32>(Some(value), "zoom"))?
                .clamp(0.18, 4.0);
            done(format!("{:?}", hero.position))
        }
        "camera" => {
            let mode = match words.next().map(str::to_ascii_lowercase).as_deref() {
                Some("game") => CameraMode::Game,
                Some("top") => CameraMode::Top,
                Some("fit") => CameraMode::Fit,
                Some("free") => CameraMode::Free,
                Some("hero") => CameraMode::Hero,
                Some("third") => CameraMode::Third,
                Some("first") => CameraMode::First,
                other => return Err(format!("unknown camera {other:?}")),
            };
            app.set_camera_mode(mode);
            done(String::new())
        }
        "zoom" => {
            app.camera_zoom = number::<f32>(words.next(), "zoom")?.clamp(0.18, 4.0);
            done(String::new())
        }
        "pan" => {
            let point = [number::<f32>(words.next(), "x")?, number::<f32>(words.next(), "y")?];
            let scene = app.scene.as_ref().ok_or("no scene")?;
            app.camera_pan = scene.camera_pan_for_map_position(point);
            done(String::new())
        }
        "fog" => {
            app.show_game_fog = switch(words.next())?;
            done(String::new())
        }
        "replay" => {
            let path = words.collect::<Vec<_>>().join(" ");
            app.open_replay(&path);
            done(String::new())
        }
        "seek" => {
            app.timeline_seconds = number(words.next(), "seconds")?;
            done(String::new())
        }
        "play" => {
            app.playing = switch(words.next())?;
            done(String::new())
        }
        "speed" => {
            app.playback_speed = number(words.next(), "speed")?;
            done(String::new())
        }
        #[cfg(all(windows, feature = "engine"))]
        "scenarios" => {
            crate::engine_lessons::automation_of_scenarios(app, line.trim().strip_prefix("scenarios").unwrap_or_default())?;
            done(String::new())
        }
        #[cfg(all(windows, feature = "engine"))]
        "analysis" => {
            crate::analysis::automation(app, line.trim().strip_prefix("analysis").unwrap_or_default())?;
            done(app.analysis.report().to_string())
        }
        #[cfg(all(windows, feature = "engine"))]
        "team" => {
            crate::teams::automation(app, line.trim().strip_prefix("team").unwrap_or_default())?;
            done(app.teams.as_ref().map(|teams| teams.report().to_string()).unwrap_or_default())
        }
        "workspace" => {
            app.workspace = match words.next() {
                Some("replay") => crate::Workspace::Replay,
                Some("tactics") => crate::Workspace::Tactics,
                Some("scenarios") => crate::Workspace::Scenarios,
                Some("analysis") => crate::Workspace::Analysis,
                Some("team") => crate::Workspace::Team,
                other => return Err(format!("unknown workspace {other:?}")),
            };
            done(String::new())
        }
        "overlay" => {
            let name = words.next().unwrap_or_default().to_ascii_lowercase();
            let value = switch(words.next())?;
            match name.as_str() {
                "grid" => app.show_grid = value,
                "ranges" => app.show_ranges = value,
                "vision" => app.show_vision = value,
                "structures" => app.show_structures = value,
                other => return Err(format!("unknown overlay {other}")),
            }
            done(String::new())
        }
        "move" | "stop" => {
            let unit = hero_unit(words.next())?;
            let scene = app.scene.as_ref().ok_or("no scene")?;
            let accepted = if command == "stop" {
                scene.command_hero_stop(unit)
            } else {
                let target = [number::<f32>(words.next(), "x")?, number::<f32>(words.next(), "y")?];
                scene.command_hero_move(unit, target, false)
            };
            if accepted {
                done(String::new())
            } else {
                Err("command rejected".to_owned())
            }
        }
        "cast" => {
            let unit = hero_unit(words.next())?;
            let wanted = words.next().ok_or("missing slot or ability")?;
            let slot = match wanted.to_ascii_lowercase().as_str() {
                "q" => "Ability1",
                "w" => "Ability2",
                "e" => "Ability3",
                "r" => "Heroic",
                "d" => "Trait",
                _ => wanted,
            };
            let scene = app.scene.as_ref().ok_or("no scene")?;
            let hero = scene.hero_gameplay_definition(unit).ok_or("no hero definition")?;
            let ability = hero
                .abilities
                .iter()
                .filter(|ability| {
                    ability.slot.eq_ignore_ascii_case(slot) || ability.ability_id.eq_ignore_ascii_case(wanted)
                })
                .find(|ability| {
                    scene.hero_ability_command_is_visible(unit, &ability.ability_id, &ability.command)
                        && scene.hero_ability_is_available(unit, &ability.ability_id)
                })
                .ok_or_else(|| format!("no available ability for {wanted}"))?;
            let ability_id = ability.ability_id.to_string();
            let caster = scene.hero_snapshot(unit).ok_or("hero not spawned")?.position;
            let target = match words.next().map(str::to_ascii_lowercase).as_deref() {
                None | Some("self") => caster,
                Some("unit") => {
                    let target = hero_unit(words.next())?;
                    scene.hero_snapshot(target).ok_or("target not spawned")?.position
                }
                Some("point") => [number(words.next(), "x")?, number(words.next(), "y")?],
                Some("offset") => [
                    caster[0] + number::<f32>(words.next(), "dx")?,
                    caster[1] + number::<f32>(words.next(), "dy")?,
                ],
                Some(other) => return Err(format!("unknown target {other}")),
            };
            let state = scene.hero_ability_command_state(unit, &ability_id, target);
            if scene.command_hero_ability(unit, &ability_id, target, false) {
                done(ability_id)
            } else {
                Err(format!("{ability_id} rejected: {:?}", state.availability))
            }
        }
        "look" => {
            app.camera_yaw = number(words.next(), "yaw")?;
            app.camera_pitch = number(words.next(), "pitch")?;
            app.camera_zoom = number(words.next(), "zoom")?;
            done(format!("{:?}", app.camera))
        }
        "window" => {
            let size = words.next().ok_or("missing WIDTHxHEIGHT or full")?;
            context.send_viewport_cmd(egui::ViewportCommand::Fullscreen(size == "full"));
            if let Some((width, height)) = size.split_once('x') {
                let size = egui::vec2(number(Some(width), "width")?, number(Some(height), "height")?);
                context.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            done(size.to_owned())
        }
        "side" => {
            let which = words.next();
            let open = switch(words.next())?;
            match which {
                Some("left") => app.left_panel_open = open,
                Some("right") => app.right_panel_open = open,
                Some("talents") => app.talent_panel_open = open,
                other => return Err(format!("expected left/right/talents, got {other:?}")),
            }
            done(format!("{which:?} {open}"))
        }
        #[cfg(all(windows, feature = "engine"))]
        "training" => {
            crate::engine_training::open(app);
            // training join FILE: the invitation in the file
            if words.next() == Some("join") {
                let file = words.collect::<Vec<_>>().join(" ");
                let invitation = std::fs::read_to_string(&file).map_err(|error| format!("{file}: {error}"))?;
                crate::engine_training::join_by(app, &invitation);
            }
            done("map selection".to_owned())
        }
        "engine_show" => {
            app.engine_shown = words.next() != Some("off");
            done("asked".to_owned())
        }
        "sound" => {
            let line = words.collect::<Vec<_>>().join(" ");
            crate::engine_sound::automation(&line)?;
            done(line)
        }
        "engine_whole" => {
            crate::engine_play::start(app);
            done("the whole screen".to_owned())
        }
        "engine" => {
            let line = words.collect::<Vec<_>>().join(" ");
            let engine = app.engine.as_mut().ok_or_else(|| app.engine_error.clone().unwrap_or("no engine".to_owned()))?;
            crate::engine_ui::automation(engine, &line)?;
            done(line)
        }
        "engine_state" => {
            let name = words.next().ok_or("missing name")?;
            let engine = app.engine.as_ref().ok_or_else(|| app.engine_error.clone().unwrap_or("no engine".to_owned()))?;
            let path = out.join(format!("{name}.json"));
            std::fs::write(&path, engine.report().to_string()).map_err(|error| error.to_string())?;
            done(path.display().to_string())
        }
        "state" => {
            let name = words.next().ok_or("missing name")?;
            let scene = app.scene.as_ref().ok_or("no scene")?;
            let mut state = scene.automation_state(words.next());
            if let Some(object) = state.as_object_mut() {
                object.insert("selected_unit".into(), app.selected_gameplay_unit_id().into());
                object.insert("fps".into(), app.measured_fps.into());
                object.insert(
                    "camera".into(),
                    serde_json::json!({
                        "mode": format!("{:?}", app.camera),
                        "pan": [app.camera_pan.x, app.camera_pan.y],
                        "zoom": app.camera_zoom,
                    }),
                );
            }
            let path = out.join(format!("{name}.json"));
            let text = serde_json::to_string_pretty(&state).map_err(|error| error.to_string())?;
            std::fs::write(&path, text).map_err(|error| error.to_string())?;
            done(path.display().to_string())
        }
        other => Err(format!("unknown command {other}")),
    }
}

fn save_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    let [width, height] = image.size;
    let mut bytes = Vec::with_capacity(width * height * 4);
    for pixel in &image.pixels {
        bytes.extend_from_slice(&pixel.to_srgba_unmultiplied());
    }
    let buffer = image::RgbaImage::from_raw(width as u32, height as u32, bytes)
        .ok_or("bad screenshot size")?;
    buffer.save(path).map_err(|error| error.to_string())
}
