//! A replay is gone through for the analysis. The engine's memory has one place in a process, and the client's own engine has it: so the
//! program starts itself once more, without window, picture or sound (`TANK_FIELD_ANALYZE`), as often as there are steps: first the engine
//! plays the match and writes the streams, then they are judged (replay-analytics). Only the report stays, the streams are a hundred
//! megabytes and more. The other process ends with this one: what it says of its way has nobody to go to then.
use crate::{places, replay_passport};
use replay_analytics::source::Files;
use replay_analytics::telemetry::Source;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const STEP: &str = "TANK_FIELD_ANALYZE";
const REPLAY: &str = "TANK_FIELD_ANALYZE_REPLAY";
const TO: &str = "TANK_FIELD_ANALYZE_TO";
const LOCK: &str = "in_use";
const NO_WINDOW: u32 = 0x0800_0000;
/// How the line begins that says which loop the match has come to.
const AT: &str = "analysis at ";
const WHY: &str = "analysis failed: ";
/// So many of so many things are done, and what the last one is called.
const DONE: &str = "analysis done ";
/// What the comparison of two versions is asked for: old, new, heroes, against, level, duels.
const PATCH: &str = "TANK_FIELD_ANALYZE_PATCH";
/// What a fight that is gone through again is asked for (replay-analytics, rounds.rs), as JSON.
const ROUNDS: &str = "TANK_FIELD_ANALYZE_ROUNDS";
/// What the engine takes without a picture (its heap reserves more than it fills).
const MEMORY: u64 = 3 << 30;

pub fn folder() -> PathBuf {
    places::local().join("replay-analytics")
}
/// The report's place without its end.
pub fn kept(name: &str) -> PathBuf {
    folder().join(name)
}
fn with(path: &Path, end: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(end);
    path.into()
}
pub fn report_of(name: &str) -> PathBuf {
    with(&kept(name), ".report.json")
}
/// What the holograms over the match are made of (ar/fight.rs).
pub fn holo_of(name: &str) -> PathBuf {
    with(&kept(name), ".holo.json")
}
/// What the ultimates were worth (replay-analytics, prices.rs).
pub fn prices_of(name: &str) -> PathBuf {
    with(&kept(name), ".prices.json")
}
pub fn patches_of(old: u32, new: u32) -> PathBuf {
    folder().join(format!("patch_{old}_{new}.json"))
}
pub fn picture_of(name: &str) -> PathBuf {
    with(&kept(name), ".picture.json")
}

// ---------------------------------------------------------------- the other process

/// The first thing of `main`: this run may be a step of an analysis and nothing else.
pub fn is_step() {
    let Ok(step) = std::env::var(STEP) else { return };
    let done = match step.as_str() {
        "play" => play(),
        "live" => live(),
        "price" => price(),
        "patch" => patch(),
        "rounds" => rounds(),
        _ => judge(),
    };
    if let Err(why) = done {
        println!("{WHY}{why}");
        std::process::exit(1);
    }
    std::process::exit(0)
}
fn play() -> Result<(), String> {
    let build = replay_passport::own_build();
    crate::engine_view::without_a_picture(build)?;
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let at = unsafe { std::ptr::read_volatile(std::ptr::addr_of!(hots_play::play::LOOP)) };
        if writeln!(std::io::stdout(), "{AT}{at}").is_err() {
            std::process::exit(2); // the client is gone
        }
    });
    match crate::engine_view::play_without_a_picture() {
        0 => Ok(()),
        code => Err(format!("движок закончил с кодом {code}")),
    }
}
/// The engine as a laboratory of another step (replay-analytics, lab.rs): it is spoken to by lines and answers by lines.
fn live() -> Result<(), String> {
    crate::engine_view::without_a_picture(replay_passport::own_build())?;
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        if writeln!(std::io::stdout(), "here").is_err() {
            std::process::exit(2); // whoever asked is gone
        }
    });
    match crate::engine_view::play_without_a_picture() {
        0 => Ok(()),
        code => Err(format!("движок закончил с кодом {code}")),
    }
}
fn an_engine(image: &str, stream: &Path) -> Result<Command, String> {
    let build: u32 = image.strip_prefix("boot_image_").map_or(Ok(replay_passport::BUILD), str::parse).map_err(|_| format!("нет движка {image}"))?;
    if !replay_passport::plays(build) {
        return Err(format!("движка версии {build} здесь нет"));
    }
    let mut command = Command::new(std::env::current_exe().map_err(|why| why.to_string())?);
    command.arg(replay_passport::image(build)).arg(stream).arg("--live").env(STEP, "live").env(replay_passport::OF_BUILD, build.to_string()).creation_flags(NO_WINDOW);
    Ok(command)
}
fn a_scene(build: u32) -> Result<PathBuf, String> {
    crate::engine_view::scene_without_a_replay(build)
}
fn is_a_laboratory(work: PathBuf) {
    replay_analytics::lab::lies_at(replay_analytics::lab::Home { work, engine: an_engine, scene: a_scene });
}
fn done(k: usize, many: usize, what: &str) {
    if writeln!(std::io::stdout(), "{DONE}{k} {many} {what}").is_err() {
        std::process::exit(2);
    }
}
fn word(name: &str) -> Result<PathBuf, String> {
    std::env::var_os(name).map(PathBuf::from).ok_or_else(|| name.to_owned())
}
/// Whole or not at all: a report that is half there would be taken for one.
fn keep(file: &Path, what: &impl serde::Serialize) -> Result<(), String> {
    let new = with(file, ".new");
    let bytes = serde_json::to_vec(what).map_err(|why| why.to_string())?;
    std::fs::write(&new, bytes).and_then(|()| std::fs::rename(&new, file)).map_err(|why| format!("Не сохранилось: {why}"))
}
fn price() -> Result<(), String> {
    let stream = PathBuf::from(std::env::args_os().nth(2).ok_or("no stream")?);
    is_a_laboratory(stream.with_file_name(""));
    let asked = replay_analytics::prices::Asked { image: replay_analytics::lab::image_of(replay_passport::own_build()), ..Default::default() };
    let all = replay_analytics::prices::price(Files { stream, replay: word(REPLAY)? }, &asked, &|k, many| done(k, many, ""))?;
    keep(&word(TO)?, &all)
}
fn patch() -> Result<(), String> {
    let words = std::env::var(PATCH).map_err(|_| PATCH.to_owned())?;
    let [old, new, heroes, against, level, duels] = words.split(' ').collect::<Vec<_>>()[..] else { return Err(words) };
    let number = |word: &str| word.parse::<u32>().map_err(|_| words.clone());
    let to = word(TO)?;
    is_a_laboratory(PathBuf::from(std::env::args_os().nth(2).ok_or("no stream")?).with_file_name(""));
    let asked = replay_analytics::patches::Asked { old: number(old)?, new: number(new)?, heroes: heroes.into(), against: against.into(), level: number(level)?, duels: number(duels)?, only_numbers: heroes == "-" };
    keep(&to, &replay_analytics::patches::compare(&asked, &|k, many, hero| done(k, many, hero))?)
}
fn rounds() -> Result<(), String> {
    let asked: replay_analytics::rounds::Asked = serde_json::from_str(&std::env::var(ROUNDS).map_err(|_| ROUNDS.to_owned())?).map_err(|why| why.to_string())?;
    let to = word(TO)?;
    is_a_laboratory(PathBuf::from(std::env::args_os().nth(2).ok_or("no stream")?).with_file_name(""));
    // what is there already is to be looked at while the rest goes on
    let mut lost = None;
    let told = replay_analytics::rounds::play(&word(REPLAY)?, &asked, &mut |k, many, told| {
        lost = keep(&to, told).err();
        done(k, many, "");
    })?;
    lost.map_or(Ok(()), Err)?;
    keep(&to, &told)
}
fn judge() -> Result<(), String> {
    let stream = PathBuf::from(std::env::args_os().nth(2).ok_or("no stream")?);
    let source = Source::open(Files { stream, replay: word(REPLAY)? })?;
    replay_analytics::keep(&source, &word(TO)?)
}

// ---------------------------------------------------------------- the client's side

#[derive(Default)]
struct Said {
    at: u32,
    judging: bool,
    /// Of a step that has many things to do: so many of so many, and the last one's name.
    done: Option<(usize, usize, String)>,
    /// Why it stands still.
    waits: Option<String>,
    ended: Option<Result<(), String>>,
    child: Option<Child>,
    stopped: bool,
}
pub struct Run {
    pub name: String,
    pub path: PathBuf,
    pub loops: u32,
    pub begun: Instant,
    /// The ultimates are priced too.
    pub prices: bool,
    said: Arc<Mutex<Said>>,
}
impl Drop for Run {
    fn drop(&mut self) {
        stop(&self.said);
    }
}
fn stop(said: &Mutex<Said>) {
    let mut said = said.lock().unwrap_or_else(|e| e.into_inner());
    said.stopped = true;
    if let Some(child) = &mut said.child {
        let _ = child.kill();
    }
}
/// Two versions of the game compared (engine_lab/patches.rs).
pub struct Patches {
    pub old: u32,
    pub new: u32,
    pub begun: Instant,
    said: Arc<Mutex<Said>>,
}
impl Drop for Patches {
    fn drop(&mut self) {
        stop(&self.said);
    }
}
impl Patches {
    /// `heroes`: ids with commas, "changed", "all", or "-" for the numbers of the balance alone.
    pub fn start([old, new]: [u32; 2], heroes: &str, against: &str, level: u8, duels: u32, wake: impl Fn() + Send + 'static) -> Self {
        let said = Arc::new(Mutex::new(Said::default()));
        let (shared, words) = (said.clone(), format!("{old} {new} {heroes} {against} {level} {duels}"));
        std::thread::spawn(move || {
            let stream = folder().join(format!("work_{}_patch", std::process::id())).join("match.hsim");
            let went = in_a_folder(&stream, || {
                let mut command = Command::new(std::env::current_exe().map_err(|why| why.to_string())?);
                command.arg("-").arg(&stream).env(STEP, "patch").env(PATCH, &words).env(TO, patches_of(old, new));
                command.creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
                through(command, &shared, &wake)
            });
            crate::write_runtime_log(&format!("[PATCHES] {words}: {went:?}"));
            shared.lock().unwrap_or_else(|e| e.into_inner()).ended = Some(went);
            wake();
        });
        Self { old, new, begun: Instant::now(), said }
    }
    pub fn done(&self) -> Option<(usize, usize, String)> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).done.clone()
    }
    pub fn waits(&self) -> Option<String> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).waits.clone()
    }
    pub fn ended(&self) -> Option<Result<(), String>> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).ended.clone()
    }
}
/// A fight of a replay gone through many times without a picture (moment/).
pub struct Rounds {
    pub begun: Instant,
    to: PathBuf,
    said: Arc<Mutex<Said>>,
}
impl Drop for Rounds {
    fn drop(&mut self) {
        stop(&self.said);
        let _ = std::fs::remove_file(&self.to);
    }
}
impl Rounds {
    pub fn start(replay: &Path, build: u32, asked: &replay_analytics::rounds::Asked, wake: impl Fn() + Send + 'static) -> Result<Self, String> {
        if !replay_passport::plays(build) {
            return Err(format!("Реплей записан в версии {build}, а движка этой версии здесь нет"));
        }
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let own = format!("{}_{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let (stream, to) = (folder().join(format!("work_{own}_rounds")).join("match.hsim"), folder().join(format!("rounds_{own}.json")));
        let words = serde_json::to_string(asked).map_err(|why| why.to_string())?;
        let said = Arc::new(Mutex::new(Said::default()));
        let (shared, replay, kept) = (said.clone(), replay.to_owned(), to.clone());
        std::thread::spawn(move || {
            let went = in_a_folder(&stream, || {
                let mut command = Command::new(std::env::current_exe().map_err(|why| why.to_string())?);
                command.arg("-").arg(&stream).env(STEP, "rounds").env(ROUNDS, &words).env(REPLAY, &replay).env(TO, &kept).env(replay_passport::OF_BUILD, build.to_string());
                command.creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
                through(command, &shared, &wake)
            });
            crate::write_runtime_log(&format!("[ROUNDS] {went:?}"));
            shared.lock().unwrap_or_else(|e| e.into_inner()).ended = Some(went);
            wake();
        });
        Ok(Self { begun: Instant::now(), to, said })
    }
    pub fn told(&self) -> Option<replay_analytics::rounds::Told> {
        serde_json::from_slice(&std::fs::read(&self.to).ok()?).ok()
    }
    pub fn done(&self) -> Option<(usize, usize, String)> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).done.clone()
    }
    pub fn waits(&self) -> Option<String> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).waits.clone()
    }
    pub fn ended(&self) -> Option<Result<(), String>> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).ended.clone()
    }
}
impl Run {
    pub fn start(path: &Path, build: u32, loops: u32, prices: bool, wake: impl Fn() + Send + 'static) -> Self {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let said = Arc::new(Mutex::new(Said::default()));
        let (to, replay, shared) = (kept(&name), path.to_owned(), said.clone());
        std::thread::spawn(move || {
            let stream = folder().join(format!("work_{}", std::process::id())).join("match.hsim");
            let went = go(&stream, &replay, &to, build, prices, &shared, &wake);
            crate::write_runtime_log(&format!("[ANALYSIS] {}", went.as_ref().map_or_else(|why| format!("not done: {why}"), |()| "done".to_owned())));
            shared.lock().unwrap_or_else(|e| e.into_inner()).ended = Some(went);
            wake();
        });
        Self { name, path: path.to_owned(), loops, begun: Instant::now(), prices, said }
    }
    pub fn done(&self) -> Option<(usize, usize, String)> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).done.clone()
    }
    pub fn waits(&self) -> Option<String> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).waits.clone()
    }
    pub fn at(&self) -> u32 {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).at
    }
    pub fn is_judging(&self) -> bool {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).judging
    }
    pub fn ended(&self) -> Option<Result<(), String>> {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).ended.clone()
    }
}

fn go(stream: &Path, replay: &Path, to: &Path, build: u32, prices: bool, shared: &Mutex<Said>, wake: &dyn Fn()) -> Result<(), String> {
    if !replay_passport::plays(build) {
        return Err(format!("Реплей записан в версии {build}, а движка этой версии здесь нет"));
    }
    let left = crate::engine_view::memory_left();
    if left < MEMORY {
        return Err(format!("Для разбора нужно около 3 ГБ свободной памяти, сейчас свободно {:.1} ГБ. Закройте игру или другие программы", left as f64 / (1u64 << 30) as f64));
    }
    in_a_folder(stream, || play_and_judge(stream, replay, to, build, prices, shared, wake))
}
/// `work` has the folder of this stream for itself; afterwards the folder is gone.
fn in_a_folder(stream: &Path, work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    leftovers();
    let no_folder = |why: std::io::Error| format!("Не создалась папка для расчёта: {why}");
    std::fs::create_dir_all(stream.with_file_name("")).map_err(no_folder)?;
    // held as long as this goes on: another client sees that the folder is in use
    let held = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(stream.with_file_name(LOCK)).map_err(no_folder)?;
    let went = work();
    drop(held);
    clean(stream);
    went
}
fn play_and_judge(stream: &Path, replay: &Path, to: &Path, build: u32, prices: bool, shared: &Mutex<Said>, wake: &dyn Fn()) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|why| why.to_string())?;
    let step = |step: &str, bare: bool| {
        let mut command = Command::new(&program);
        command.arg(replay_passport::image(build)).arg(stream).arg("--open").arg(replay);
        command.env(STEP, step).env(REPLAY, replay).env(TO, to).env(replay_passport::OF_BUILD, build.to_string()).env("PLAY_COMBAT", "1");
        if bare {
            command.env("PLAY_BARE", "1"); // the match without its picture: a third of the time
        } else {
            command.env_remove("PLAY_BARE");
        }
        command.creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    };
    // without the picture first; the engine compares the match with the checksums of the replay, and what does not go that way goes the whole one
    if let Err(why) = through(step("play", true), shared, wake) {
        if shared.lock().unwrap_or_else(|e| e.into_inner()).stopped {
            return Err(why);
        }
        crate::write_runtime_log(&format!("[ANALYSIS] played once more with everything: {why}"));
        through(step("play", false), shared, wake)?;
    }
    let whole = [".facts", ".combat", ".catalog.json", ".types.json"].iter().all(|end| with(stream, end).exists());
    if !whole {
        return Err("Движок не записал бои этого матча".to_owned());
    }
    shared.lock().unwrap_or_else(|e| e.into_inner()).judging = true;
    wake();
    through(step("judge", false), shared, wake)?;
    if prices {
        let mut price = step("price", true);
        price.env(TO, with(to, ".prices.json"));
        through(price, shared, wake)?;
    }
    Ok(())
}
fn through(mut command: Command, shared: &Mutex<Said>, wake: &dyn Fn()) -> Result<(), String> {
    let mut child = command.spawn().map_err(|why| format!("Расчёт не запустился: {why}"))?;
    let (out, errors) = (child.stdout.take(), child.stderr.take());
    {
        let mut said = shared.lock().unwrap_or_else(|e| e.into_inner());
        if said.stopped {
            let _ = child.kill();
        }
        said.child = Some(child);
    }
    let mut why = None;
    let stopped = std::thread::scope(|scope| {
    let stopped = scope.spawn(|| {
        let lines = BufReader::new(errors?).lines().map_while(Result::ok);
        lines.filter(|line| {
            // the laboratory waits for memory (lab.rs, `room`)
            if line.starts_with("мало") {
                shared.lock().unwrap_or_else(|e| e.into_inner()).waits = Some(line.clone());
            }
            line.contains("stopped") || line.contains("panicked")
        }).last()
    });
    for line in out.into_iter().flat_map(|out| BufReader::new(out).split(b'\n')).map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line);
        if let Some(at) = line.strip_prefix(AT).and_then(|at| at.trim().parse().ok()) {
            shared.lock().unwrap_or_else(|e| e.into_inner()).at = at;
            wake();
        } else if let Some(told) = line.strip_prefix(DONE) {
            let mut words = told.trim_end().splitn(3, ' ');
            let mut number = || words.next().and_then(|word| word.parse().ok()).unwrap_or(0);
            let (k, many) = (number(), number());
            let mut said = shared.lock().unwrap_or_else(|e| e.into_inner());
            (said.done, said.waits) = (Some((k, many, words.next().unwrap_or_default().to_owned())), None);
            drop(said);
            wake();
        } else if let Some(text) = line.strip_prefix(WHY) {
            why = Some(text.trim().to_owned());
        }
    }
    stopped.join().ok().flatten()
    });
    let child = shared.lock().unwrap_or_else(|e| e.into_inner()).child.take();
    let ended = child.map(|mut child| child.wait());
    let why = why.or(stopped);
    match ended {
        Some(Ok(status)) if status.success() => Ok(()),
        _ => Err(why.map_or_else(|| "Расчёт прерван".to_owned(), |why| format!("Расчёт остановился: {why}"))),
    }
}
/// Only what `Run` has made there itself.
fn clean(stream: &Path) {
    for wait in [0, 200, 1000] {
        std::thread::sleep(std::time::Duration::from_millis(wait)); // a process that was stopped lets go of its files a little later
        if std::fs::remove_dir_all(stream.with_file_name("")).is_ok() {
            return;
        }
    }
}
/// What a client that ended in the middle has left.
fn leftovers() {
    for entry in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let is_work = entry.file_name().to_string_lossy().starts_with("work_") && entry.path().is_dir();
        let lock = entry.path().join(LOCK);
        if is_work && std::fs::remove_file(&lock).is_ok() {
            let _ = std::fs::remove_dir_all(entry.path());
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
