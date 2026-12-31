//! Opening a replay file in the client: the engine's player (`.codex-local/port/play.exe`, the engine ported to Rust, sources
//! `engine/hots-engine/src/play`) computes the match and writes a growing sim-host stream; the client plays the stream while
//! it grows. A match that was computed before is played from its stream at once.
//!
//! For comparison the match can be computed by `decomp/scripts/replay_simulate.py`: `TANK_FIELD_REPLAY_TRANSLATED=1` on the
//! machine-made translation of the engine, `TANK_FIELD_REPLAY_MACHINE=1` on its machine code. The translation is also what a
//! computer without the player uses.

use crate::{replay_passport, show::Show, sim_host::SimHostPlayback};
use hots_replay_card::Card;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{channel, Receiver},
        Arc, Mutex,
    },
    time::Duration,
};

pub const LOOPS_PER_SECOND: f64 = 16.0;

#[derive(Clone, Debug)]
pub struct ReplayEntry {
    pub path: String,
    pub name: String,
    pub build: u32,
    pub loops: u32,
    /// The engine can only open replays of its own build.
    pub playable: bool,
    /// The match is already computed.
    pub computed: bool,
    /// Who played and how it ended. It comes a little after the entry itself; none for a file that could not be read through.
    pub card: Option<Arc<Card>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The engine starts and loads the map.
    Opening,
    /// The match is being computed; the stream can be played.
    Playing,
    Done,
    Failed,
}

pub struct ReplaySession {
    pub name: String,
    pub stage: Stage,
    pub loops: u32,
    pub error: Option<String>,
    pub playback: Option<Arc<SimHostPlayback>>,
    stream: PathBuf,
    runner: Option<(Child, Receiver<Value>)>,
    /// Where the player unpacks the replay.
    unpacked: PathBuf,
}

fn repository() -> PathBuf {
    crate::places::project()
}

fn stream_path(name: &str) -> PathBuf {
    repository().join(".codex-local/replays-sim").join(format!("{name}.hsim"))
}

/// The match is computed to its end: its stream ends with the end mark (`FEND`, time, reason 0). A stream without the picture of the
/// match (made before the player recorded it) shows no abilities and no effects: such a match is computed again.
fn is_computed(name: &str) -> bool {
    let picture = format!("{}.show", stream_path(name).display());
    if !Show::is_current(&picture) && player().is_some_and(|_| !by_translation()) {
        return false;
    }
    let mut end = [0; 12];
    let read = std::fs::File::open(stream_path(name))
        .and_then(|mut file| file.seek(SeekFrom::End(-12)).and_then(|_| file.read_exact(&mut end)));
    read.is_ok() && end.starts_with(b"FEND") && end[8..] == [0; 4]
}

fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // no console window
    }
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
}

/// The player and what it starts from: a copy of the client's memory (`state_left`), or without one the image of the program
/// (`boot_image`): then the client's whole start runs first, about half a minute.
/// `TANK_FIELD_REPLAY_FROM_START=1` takes the second way although there is a copy. None when this computer has neither.
fn player() -> Option<(PathBuf, PathBuf)> {
    let folder = repository().join(".codex-local/port");
    let program = folder.join("play.exe");
    let copy = if std::env::var_os("TANK_FIELD_REPLAY_FROM_START").is_some() { None } else { Some("state_left") };
    let start = copy.into_iter().chain(["boot_image"]).map(|name| folder.join(name)).find(|path| path.with_extension("bin").is_file())?;
    program.is_file().then_some((program, start))
}

/// A player that goes through the start of the engine's client and then waits for a replay: nothing of the start depends on it.
struct Waiting {
    child: Child,
    lines: Receiver<String>,
    from: (PathBuf, PathBuf),
    unpacked: PathBuf,
}

/// The player started ahead. It ends by itself when its input closes, so nothing stays behind when the client goes.
static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);

impl Waiting {
    fn start(from: (PathBuf, PathBuf)) -> Result<Self, String> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let name = format!("waiting-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let stream = stream_path(&name);
        if let Some(folder) = stream.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let mut child = quiet(Command::new(&from.0).arg(&from.1).arg(&stream).arg("--open").arg("-").current_dir(repository()))
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{}: {error}", from.0.display()))?;
        let (sender, lines) = channel();
        let output = child.stdout.take().expect("piped output");
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                crate::write_runtime_log(&format!("[PLAYER] {line}"));
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Self { child, lines, from, unpacked: PathBuf::from(format!("{}.temp", stream.display())) })
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Tells it which match to compute, and where to.
    fn give(&mut self, replay: &str, stream: &Path) -> std::io::Result<()> {
        let mut input = self.child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        writeln!(input, "{replay}\t{}", stream.display())
    }
}

fn asked(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

/// `replay_simulate.py` is to compute the matches.
fn by_translation() -> bool {
    asked("TANK_FIELD_REPLAY_MACHINE") || asked("TANK_FIELD_REPLAY_TRANSLATED")
}

/// Starts a player ahead, while the user still looks for a replay in the list.
pub fn prepare() {
    if by_translation() {
        return;
    }
    let mut waiting = WAITING.lock().unwrap_or_else(|error| error.into_inner());
    if waiting.as_mut().is_some_and(Waiting::is_alive) {
        return;
    }
    *waiting = player().and_then(|from| Waiting::start(from).map_err(|error| crate::write_runtime_log(&format!("[REPLAY] {error}"))).ok());
}

/// Computes the match with the player. The receiver gets the same rows as from `replay_simulate.py`.
fn play(from: (PathBuf, PathBuf), replay: &str, stream: &Path) -> Result<(Child, Receiver<Value>, PathBuf), String> {
    let schema = replay_passport::schema()?;
    let header = replay_passport::header(Path::new(replay), &schema)?;
    if header.build != replay_passport::BUILD {
        return Err(format!("реплей сборки {}, а движок {}", header.build, replay_passport::BUILD));
    }
    if let Some(folder) = stream.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    let passport = replay_passport::passport(Path::new(replay), &schema)?;
    std::fs::write(format!("{}.units.json", stream.display()), passport.to_string()).map_err(|error| error.to_string())?;
    let ready = WAITING.lock().unwrap_or_else(|error| error.into_inner()).take();
    let ready = ready.and_then(|mut ready| (ready.from == from && ready.is_alive()).then_some(ready));
    let mut player = match ready {
        Some(ready) => ready,
        None => Waiting::start(from)?,
    };
    player.give(replay, stream).map_err(|error| format!("плеер не принял реплей: {error}"))?;
    let Waiting { mut child, lines, unpacked, .. } = player;
    let (rows, received) = channel();
    let mut errors = child.stderr.take().expect("piped errors");
    let _ = rows.send(serde_json::json!({"stage": "open", "loops": header.game_loops}));
    std::thread::spawn(move || {
        let ended = Arc::new(AtomicBool::new(false));
        let mut finished = false;
        for line in lines {
            if line.contains("the match stands at loop") {
                // the stream is there and grows from now on
                let (rows, ended) = (rows.clone(), ended.clone());
                std::thread::spawn(move || {
                    while !ended.load(Ordering::Relaxed) && rows.send(serde_json::json!({"stage": "play"})).is_ok() {
                        std::thread::sleep(Duration::from_millis(500));
                    }
                });
            }
            finished |= line.starts_with("loops ");
        }
        ended.store(true, Ordering::Relaxed);
        let mut text = String::new();
        let _ = errors.read_to_string(&mut text);
        let _ = rows.send(match text.lines().next() {
            None if finished => serde_json::json!({"stage": "done"}),
            why => serde_json::json!({"stage": "error", "text": why.unwrap_or("расчёт матча прерван")}),
        });
    });
    Ok((child, received, unpacked))
}

/// `replay_simulate.py`: its JSON lines arrive in the receiver; a line that is none is the runner's own error text.
fn run(arguments: &[&str]) -> Result<(Child, Receiver<Value>), String> {
    let mut command = Command::new("python");
    command.arg("-B").arg(repository().join("decomp/scripts/replay_simulate.py")).args(arguments);
    let mut child = quiet(&mut command).spawn().map_err(|error| format!("python: {error}"))?;
    let (lines, received) = channel();
    let output = child.stdout.take().expect("piped output");
    let mut errors = child.stderr.take().expect("piped errors");
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                if lines.send(value).is_err() {
                    return;
                }
            }
        }
        let mut text = String::new();
        let _ = errors.read_to_string(&mut text);
        if !text.trim().is_empty() {
            let last = text.trim().lines().last().unwrap_or_default().to_owned();
            let _ = lines.send(serde_json::json!({"stage": "error", "text": last}));
        }
    });
    Ok((child, received))
}

/// What the thread that reads the list tells: first all the files, then what stands in each.
enum Listed {
    Entry(ReplayEntry),
    /// Every file is in the list, the cards come now.
    All,
    /// Of the entry with this number.
    Card(usize, Arc<Card>),
    Failed(String),
}

/// The user's replays, newest first, read in the background.
pub struct ReplayList {
    pub entries: Vec<ReplayEntry>,
    source: Option<Receiver<Listed>>,
    /// Not all files are in the list yet.
    reading: bool,
    pub error: Option<String>,
}

impl ReplayList {
    pub fn read() -> Self {
        let (rows, source) = channel();
        std::thread::spawn(move || {
            let schema = match replay_passport::schema() {
                Ok(schema) => schema,
                Err(error) => {
                    let _ = rows.send(Listed::Failed(error));
                    return;
                }
            };
            let mut listed = Vec::new();
            for path in replay_passport::files() {
                let Ok(header) = replay_passport::header(&path, &schema) else {
                    continue; // not a replay or a torn file
                };
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let entry = ReplayEntry {
                    path: path.to_string_lossy().into_owned(),
                    build: header.build,
                    loops: header.game_loops,
                    playable: replay_passport::plays(header.build),
                    computed: is_computed(&name),
                    name,
                    card: None,
                };
                if rows.send(Listed::Entry(entry)).is_err() {
                    return;
                }
                listed.push(path);
            }
            if rows.send(Listed::All).is_err() {
                return;
            }
            for (number, path) in listed.iter().enumerate() {
                if let Ok(card) = hots_replay_card::card(path) {
                    if rows.send(Listed::Card(number, Arc::new(card))).is_err() {
                        return;
                    }
                }
            }
        });
        Self { entries: Vec::new(), source: Some(source), reading: true, error: None }
    }

    /// Is there a match the engine would have to compute?
    pub fn has_new(&self) -> bool {
        self.entries.iter().any(|entry| entry.playable && !entry.computed)
    }

    pub fn is_reading(&self) -> bool {
        self.reading
    }

    /// The card of a replay in the list.
    pub fn card(&self, path: &Path) -> Option<&Arc<Card>> {
        self.entries.iter().find(|entry| Path::new(&entry.path) == path).and_then(|entry| entry.card.as_ref())
    }

    pub fn poll(&mut self) {
        let Some(rows) = &self.source else {
            return;
        };
        loop {
            match rows.try_recv() {
                Ok(Listed::Entry(entry)) => self.entries.push(entry),
                Ok(Listed::All) => self.reading = false,
                Ok(Listed::Card(number, card)) => {
                    if let Some(entry) = self.entries.get_mut(number) {
                        crate::theme::letters_of_nicks(&card);
                        entry.card = Some(card);
                    }
                }
                Ok(Listed::Failed(error)) => self.error = Some(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.source = None;
                    self.reading = false;
                    return;
                }
            }
        }
    }
}

impl ReplaySession {
    pub fn open(replay: &str) -> Self {
        let name = Path::new(replay).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let stream = stream_path(&name);
        let mut session = Self {
            name,
            stage: Stage::Opening,
            loops: 0,
            error: None,
            playback: None,
            unpacked: PathBuf::from(format!("{}.temp", stream.display())),
            stream,
            runner: None,
        };
        if is_computed(&session.name) {
            if let Ok(playback) = SimHostPlayback::open(&session.stream.to_string_lossy()) {
                if playback.is_complete() {
                    session.loops = playback.last_loop();
                    session.playback = Some(Arc::new(playback));
                    session.stage = Stage::Done;
                    return session;
                }
            }
        }
        if crate::places::STANDALONE {
            // the way below is of the project's folder, another computer has neither its scripts nor its player
            session.fail("Реплеи показывает движок игры, а он не запущен".into());
            return session;
        }
        let machine = asked("TANK_FIELD_REPLAY_MACHINE");
        let player = if by_translation() { None } else { player() };
        let runner = match player {
            Some(from) => play(from, replay, &session.stream).map(|(child, rows, unpacked)| {
                session.unpacked = unpacked;
                (child, rows)
            }),
            None => {
                let stream = session.stream.to_string_lossy().into_owned();
                let mut arguments = vec![replay, stream.as_str()];
                if !machine {
                    arguments.push("--translated");
                }
                run(&arguments)
            }
        };
        match runner {
            Ok(runner) => session.runner = Some(runner),
            Err(error) => session.fail(error),
        }
        session
    }

    /// A stream given by `TANK_FIELD_SIM_HOST`.
    pub fn recorded(playback: SimHostPlayback) -> Self {
        let stream = PathBuf::from(&playback.path);
        Self {
            name: stream.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            stage: Stage::Done,
            loops: playback.last_loop(),
            error: None,
            playback: Some(Arc::new(playback)),
            unpacked: PathBuf::from(format!("{}.temp", stream.display())),
            stream,
            runner: None,
        }
    }

    fn fail(&mut self, error: String) {
        crate::write_runtime_log(&format!("[REPLAY] {}: {error}", self.name));
        self.stage = Stage::Failed;
        self.error = Some(error);
    }

    /// Takes in what the runner did since the last call. True when the match can be shown for the first time.
    pub fn poll(&mut self) -> bool {
        let mut rows = Vec::new();
        let mut ended = false;
        if let Some((_, lines)) = &self.runner {
            loop {
                match lines.try_recv() {
                    Ok(row) => rows.push(row),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
        }
        let mut grown = false;
        for row in rows {
            if let Some(loops) = row["loops"].as_u64() {
                self.loops = loops as u32;
            }
            match row["stage"].as_str() {
                // a new start of the engine: what is computed already stays valid, the same match comes again
                Some("open" | "load") if self.stage != Stage::Failed => self.stage = Stage::Opening,
                Some("play") => {
                    self.stage = Stage::Playing;
                    grown = true;
                }
                Some("done") => {
                    self.stage = Stage::Done;
                    grown = true;
                }
                Some("error") => self.fail(row["text"].as_str().unwrap_or("неизвестная ошибка").to_owned()),
                _ => {}
            }
        }
        if ended {
            if let Some((mut child, _)) = self.runner.take() {
                let _ = child.wait();
            }
            if !matches!(self.stage, Stage::Done | Stage::Failed) {
                self.fail("расчёт матча прерван".to_owned());
            }
        }
        if !grown {
            return false;
        }
        if let Some(playback) = &self.playback {
            playback.refresh();
            return false;
        }
        match SimHostPlayback::open(&self.stream.to_string_lossy()) {
            Ok(playback) => {
                self.playback = Some(Arc::new(playback));
                true
            }
            Err(_) => false, // not a frame yet
        }
    }

    pub fn is_running(&self) -> bool {
        self.runner.is_some()
    }

    /// Loops computed so far.
    pub fn computed(&self) -> u32 {
        self.playback.as_ref().map_or(0, |playback| playback.last_loop())
    }
}

impl Drop for ReplaySession {
    fn drop(&mut self) {
        if let Some((child, _)) = &mut self.runner {
            // the runner starts the engine's process: end the whole tree
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &child.id().to_string()])
                    .creation_flags(0x0800_0000)
                    .output();
            }
            let _ = child.kill();
            let _ = child.wait();
            // the player takes the folder away itself when it comes to its end
            let _ = std::fs::remove_dir_all(&self.unpacked);
        }
    }
}
