//! The engine as a laboratory: a process of its own that is spoken to by lines, goes back to any loop exactly and plays on from there. Used by
//! `fight-lab` (a fight of a replay in other ways) and `patch-compare` (two versions of the game side by side).
use crate::{source::*, telemetry::*};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub fn option(args: &[String], name: &str) -> Option<String> { args.iter().position(|a| a == name).and_then(|k| args.get(k + 1)).cloned() }
pub fn number<T: std::str::FromStr>(args: &[String], name: &str, or: T) -> Result<T> { option(args, name).map_or(Ok(or), |v| v.parse().map_err(|_| format!("{name}: не число"))) }
pub fn root() -> Result<PathBuf> {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    starts.iter().flatten().flat_map(|s| s.ancestors()).find(|f| f.join(".codex-local/port/boot_image.bin").exists()).map(Path::to_path_buf).ok_or("не найдена папка проекта с движком (.codex-local/port)".into())
}

/// Where the engines come from and work. The client says it of itself (`lies_at`); otherwise it is this project's folder with `play_lab.exe`.
pub struct Home {
    /// For the streams of the engines.
    pub work: PathBuf,
    /// The engine for this version (`boot_image`: 98785, `boot_image_98858` ...) that writes this stream, as it is to be started.
    pub engine: fn(&str, &Path) -> Result<Command>,
    /// The file with which a scene without a replay is opened in this version.
    pub scene: fn(u32) -> Result<PathBuf>,
}
static HOME: std::sync::OnceLock<Home> = std::sync::OnceLock::new();
pub fn lies_at(home: Home) { let _ = HOME.set(home); }
fn in_the_project(image: &str, stream: &Path) -> Result<Command> {
    let root = root()?;
    let port = root.join(".codex-local/port");
    let player = std::env::var_os("REPLAY_PLAYER").map_or_else(|| port.join("play_lab.exe"), PathBuf::from);
    let mut command = Command::new(player);
    command.arg(port.join(image)).arg(stream).arg("--live").env("PLAY_MAPS", root.join(".codex-local/engine-live/maps")).current_dir(root);
    Ok(command)
}
fn scene_of_the_project(build: u32) -> Result<PathBuf> {
    let (root, image) = (root()?, image_of(build));
    let start = root.join(format!("native/hots-native-app/engine/start_{build}.StormReplay"));
    if !root.join(format!(".codex-local/port/{image}.bin")).exists() || !start.exists() { return Err(format!("версию {build} сцена без реплея открыть не может: нужны образ {image} и start_{build}.StormReplay")) }
    Ok(start)
}
pub fn home() -> Result<&'static Home> {
    if let Some(home) = HOME.get() { return Ok(home) }
    let work = root()?.join(".codex-local/replay-analytics/lab");
    Ok(HOME.get_or_init(|| Home { work, engine: in_the_project, scene: scene_of_the_project }))
}
pub fn image_of(build: u32) -> String { if build == 98785 { "boot_image".to_owned() } else { format!("boot_image_{build}") } }

/// What one engine takes, and what is left to everybody else on this computer.
const TAKES: u64 = 3 << 30;
const LEAVES: u64 = 2 << 30;
/// The computer's free memory in bytes.
fn free_memory() -> u64 {
    #[repr(C)] #[derive(Default)] struct Status { size: u32, load: u32, whole: u64, free: u64, rest: [u64; 5] }
    #[link(name = "kernel32")] extern "system" { fn GlobalMemoryStatusEx(status: *mut Status) -> i32; }
    let mut s = Status { size: std::mem::size_of::<Status>() as u32, ..Status::default() };
    if unsafe { GlobalMemoryStatusEx(&mut s) } == 0 { return u64::MAX }
    s.free
}
/// Waits till there is room for another engine: a series is never worth a computer that stands still.
fn room() -> Result<()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock();
    for k in 0..60 {
        if free_memory() >= TAKES + LEAVES { return Ok(()) }
        if k == 0 { eprintln!("мало свободной памяти ({:.1} ГБ), жду", free_memory() as f64 / (1u64 << 30) as f64) }
        std::thread::sleep(Duration::from_secs(10));
    }
    Err("для движка не хватает памяти: нужно 5 ГБ свободных".into())
}

/// The engine in a process of its own, spoken to by lines.
pub struct Engine { child: Child, to: ChildStdin, told: Receiver<String>, pub stream: PathBuf, /// what it would not do, since the owner emptied it
    pub refused: Vec<String>, /// the units it has told it made, the same
    pub placed: Vec<u32> }
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        for end in ["", ".facts", ".combat", ".types.json", ".catalog.json", ".show", ".numbers.tsv"] { let mut p = self.stream.clone().into_os_string(); p.push(end); let _ = std::fs::remove_file(p); }
    }
}
impl Engine {
    /// `more`: what else its surroundings say (PLAY_MAPS, PLAY_NUMBERS ...).
    /// `name`: what its stream is called, in the folder for them.
    pub fn start(image: &str, name: &str, more: &[(&str, String)]) -> Result<Self> {
        room()?;
        let home = home()?;
        std::fs::create_dir_all(&home.work).map_err(|e| e.to_string())?;
        let stream = home.work.join(format!("{}_{name}.hsim", std::process::id()));
        let mut child = (home.engine)(image, &stream)?.env("PLAY_COMBAT", "1").env("PLAY_BARE", "1").envs(more.iter().map(|(k, v)| (*k, v)))
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("движок не запустился: {e}"))?;
        let (to, from) = (child.stdin.take().ok_or("нет входа")?, child.stdout.take().ok_or("нет выхода")?);
        let (tell, told) = channel();
        std::thread::spawn(move || for l in BufReader::new(from).split(b'\n').map_while(std::result::Result::ok) { if tell.send(String::from_utf8_lossy(&l).trim_end().to_owned()).is_err() { break } });
        let mut p = Self { child, to, told, stream, refused: Vec::new(), placed: Vec::new() };
        p.wait("LIVE started", 180)?;
        Ok(p)
    }
    pub fn say(&mut self, line: &str) -> Result<()> { self.to.write_all(line.as_bytes()).and_then(|_| self.to.write_all(b"\n")).and_then(|_| self.to.flush()).map_err(|e| format!("движок не слушает: {e}")) }
    pub fn wait(&mut self, what: &str, seconds: u64) -> Result<String> {
        let until = Instant::now() + Duration::from_secs(seconds);
        let mut last = String::new();
        loop {
            match self.told.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(l) if l == what || l.starts_with(what) && l[what.len()..].starts_with([' ', '\r']) => return Ok(l),
                Ok(l) if l.starts_with("LIVE error") => return Err(format!("движок: {}", &l[11..])),
                Ok(l) => { if let Some(why) = l.strip_prefix("LIVE refused ") { self.refused.push(why.to_owned()) } if let Some(unit) = l.strip_prefix("LIVE placed ").and_then(|u| u.trim().parse().ok()) { self.placed.push(unit) } last = l }
                Err(_) => return Err(format!("движок не ответил «{what}»; последнее: {}", last.chars().take(200).collect::<String>())),
            }
        }
    }
    pub fn go(&mut self, to: Tick) -> Result<()> { self.say(&format!("seek {to}"))?; self.wait(&format!("LIVE seek {to} 100"), 600).map(|_| ()) }
    pub fn files(&self, replay: &Path) -> Files { Files { stream: self.stream.clone(), replay: replay.to_owned() } }
}
/// Where a loop's record ends in each of the streams: the streams are only read, so what is being written behind it does no harm.
pub fn ends(files: &Files, at: Tick) -> Result<[u64; 3]> {
    let word = |b: &[u8], k: usize| u32::from_le_bytes(b[k..k + 4].try_into().unwrap());
    let mut f = std::fs::File::open(files.beside("")).map_err(|e| e.to_string())?;
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    let (mut p, mut head) = (hots_hsim::hsim::HSIM_HEADER_SIZE as u64, [0u8; 20]);
    while p + 20 <= size {
        f.seek(SeekFrom::Start(p)).and_then(|_| f.read_exact(&mut head)).map_err(|e| e.to_string())?;
        if word(&head, 0) != hots_hsim::FRAME_MAGIC || word(&head, 4) >> 8 > at { break }
        p += 20 + 64 * word(&head, 16) as u64;
    }
    let to = |end: &str| -> Result<u64> { let len = std::fs::metadata(files.beside(end)).map_err(|e| format!("{end}: {e}"))?.len(); if end == ".facts" { FactsReader::new(files.stream(end, None)?)?.end_of(at, len) } else { CombatReader::new(files.stream(end, None)?)?.end_of(at, len) } };
    Ok([p.min(size), to(".facts")?, to(".combat")?])
}
/// A loop up to which the streams stay as they are when the engine goes back to `from`: it goes to a point it keeps (every 160 loops) and writes on
/// from there. What is read while it plays must end before that.
pub fn stays(from: Tick) -> Tick { (from - from % 160).saturating_sub(160) }
pub fn tails(files: &Files, from: Tick, until: Tick, bytes: [u64; 3]) -> Result<Cut> {
    let upto = ends(files, until)?;
    let part = |k: usize| -> Result<Arc<[u8]>> {
        let mut f = std::fs::File::open(files.beside(STREAMS[k])).map_err(|e| e.to_string())?;
        let mut out = vec![0; upto[k].saturating_sub(bytes[k]) as usize];
        f.seek(SeekFrom::Start(bytes[k])).and_then(|_| f.read_exact(&mut out)).map_err(|e| format!("{}: {e}", STREAMS[k]))?;
        Ok(out.into())
    };
    Ok(Cut { from, until, bytes, tails: [part(0)?, part(1)?, part(2)?] })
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
