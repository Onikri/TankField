//! The sandbox together with others: who opens his own for them leads the room (the coach), the others come in by an invitation, look on or play a
//! place. Everybody's engine goes through the same match, loop by loop, by the frames of the room's server (native/hots-room); see
//! docs/handover/rooms.md. Here is the window's side of it; the frames go by the thread of pump.rs.
mod pump;
mod tell;

use crate::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use crate::ar::project;
use crate::engine_ui::{hero_of_player, lead};
use crate::engine_view::{field_of, map_file, Engine, Stage, FIRST};
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::live::Command;
use hots_play::play::surface::camera::View;
use hots_play::play::surface::look::{Answer, Ask as Question};
use hots_room::invite::Invite;
use hots_room::wire::{self, fixed, real, Ask, Board, Look, MemberId, Mode, Why};
use pump::{look, In, Known, Land, Make, Pump, State};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const LOOPS: u32 = wire::LOOPS;
/// Frames come sixteen a second as long as the match goes: after this long without one something is wrong on the way.
const SILENCE: Duration = Duration::from_millis(1500);

/// The server a program for others comes with, `HOST:PORT//FINGERPRINT` (docs/handover/client_standalone.cmd). Its password is not in the program.
const SERVER: Option<&str> = option_env!("TANK_FIELD_SERVER");
/// An invitation, or the code alone of a room on that server.
fn invited(text: &str) -> Result<Invite, String> {
    let text = text.trim();
    let whole = match SERVER.and_then(|server| server.split_once("//")) {
        Some((host, print)) if !text.is_empty() && !text.contains('/') => format!("{host}/{text}/{print}"),
        _ => text.to_owned(),
    };
    whole.parse().map_err(str::to_owned)
}

/// What is kept from one start to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    name: String,
    /// The room goes by this computer, not by a server.
    here: bool,
    /// `HOST:PORT//FINGERPRINT` of the server, and what its owner has given to those who may open rooms.
    server: String,
    pass: String,
    /// What the others reach this computer by, where that is not its address in the local net.
    address: String,
}
impl Default for Kept {
    fn default() -> Self {
        let server = SERVER.unwrap_or_default().to_owned();
        Self { name: String::new(), here: server.is_empty(), server, pass: String::new(), address: String::new() }
    }
}
fn file() -> std::path::PathBuf {
    crate::portable_state_root().join("room.json")
}
fn kept() -> Kept {
    std::fs::read(file()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}
/// The window, and the room one is in.
pub struct Rooms {
    pub open: bool,
    kept: Kept,
    saved: Kept,
    mode: Mode,
    invitation: String,
    why: Option<String>,
    /// As whom one goes into the next room, when another part of the program knows it better.
    called: Option<String>,
    pub now: Option<Room>,
}
impl Default for Rooms {
    fn default() -> Self {
        let kept = kept();
        Self { open: false, saved: kept.clone(), kept, mode: Mode::Show, invitation: String::new(), why: None, called: None, now: None }
    }
}
impl Rooms {
    fn save(&mut self) {
        if self.kept != self.saved {
            self.saved = self.kept.clone();
            let _ = std::fs::create_dir_all(crate::portable_state_root());
            if let Ok(bytes) = serde_json::to_vec_pretty(&self.kept) {
                let _ = std::fs::write(file(), bytes);
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Entry {
    /// The room has not told its map yet.
    Waits,
    /// The map is being opened.
    Opens,
    /// It is open, the frames may come.
    Is,
}
pub struct Room {
    to: Sender<In>,
    state: Known,
    /// The server as the others reach it; the code comes from the room.
    server: Invite,
    entry: Entry,
    /// The place the led hero was taken for.
    slot: u8,
    looked: Option<Instant>,
    under: Option<u64>,
    pointer: Option<[f32; 3]>,
    board: Board,
    /// One who looks on sees what the coach sees.
    pub eyes: bool,
    seen: Option<View>,
    /// Who leads which hero, as the engine has heard it for the labels over them.
    names: Option<Vec<(u8, String)>>,
}
impl Room {
    fn say(&self, what: In) {
        let _ = self.to.send(what);
    }
    fn ask(&self, ask: Ask) {
        self.say(In::Ask(ask));
    }
    fn invitation(&self) -> Option<String> {
        let code = look(&self.state).room.as_ref().map(|room| room.code.clone()).filter(|code| !code.is_empty())?;
        Some(Invite { code, ..self.server.clone() }.to_string())
    }
}

// ---- a server in this program
struct Own {
    port: u16,
    print: String,
    pass: String,
}
/// Goes on until the program ends. `TANK_FIELD_ROOM_LISTEN`: another address than all of this computer's, for trials.
fn own_server() -> Result<&'static Own, String> {
    static OWN: OnceLock<Result<Own, String>> = OnceLock::new();
    let made = OWN.get_or_init(|| {
        let (tell, hear) = std::sync::mpsc::channel();
        std::thread::Builder::new().name("rooms".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => return drop(tell.send(Err(error.to_string()))),
            };
            runtime.block_on(async {
                let identity = hots_room::server::Identity::new();
                let (print, pass) = (identity.fingerprint(), hots_room::invite::new_code());
                let wanted = std::env::var("TANK_FIELD_ROOM_LISTEN").ok();
                let places = [wanted.as_deref().unwrap_or("0.0.0.0:7777"), "0.0.0.0:0"];
                let mut why = String::new();
                for at in places.iter().take(if wanted.is_some() { 1 } else { 2 }) {
                    let Ok(at) = at.parse() else { continue };
                    let rules = hots_room::server::Rules { rooms: 2, pass: pass.clone(), ..Default::default() };
                    match hots_room::server::listen(at, identity.clone(), rules) {
                        Ok(endpoint) => {
                            let port = endpoint.local_addr().map_or(0, |at| at.port());
                            let _ = tell.send(Ok(Own { port, print, pass }));
                            return std::future::pending::<()>().await;
                        }
                        Err(error) => why = error.to_string(),
                    }
                }
                let _ = tell.send(Err(format!("Комнату на этом компьютере открыть не удалось: {why}")));
            });
        }).map_err(|error| error.to_string())?;
        hear.recv().map_err(|error| error.to_string())?
    });
    made.as_ref().map_err(Clone::clone)
}
/// This computer's address in its net. Nothing is sent: the system only says which way it would go.
fn own_address() -> String {
    let found = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|socket| socket.connect("192.0.2.1:9").and_then(|()| socket.local_addr()));
    found.map_or_else(|_| "127.0.0.1".to_owned(), |at| at.ip().to_string())
}

// ---- into a room and out of it
/// What is open here cannot be shown to others, and why.
fn hindrance(engine: &Engine) -> Option<&'static str> {
    if engine.stage != Stage::Running || !engine.sandbox || field_of(engine).is_none() {
        return Some("Сначала откройте арену или карту: «Новая тренировка»");
    }
    if engine.own_land && !crate::map_editor::is_on(engine) {
        return Some("Это своя карта: откройте её в редакторе, комната открывается прямо из него");
    }
    if engine.seeking.is_some() {
        return Some("Дождитесь конца перемотки");
    }
    crate::engine_lessons::is_busy(engine).then_some("Сначала закончите задание или разбор")
}
/// The sandbox that is open here becomes a room.
pub fn host(engine: &mut Engine, mode: Mode, context: &egui::Context) -> Result<(), String> {
    if let Some(why) = hindrance(engine) {
        return Err(why.to_owned());
    }
    if crate::map_editor::is_on(engine) {
        // it has to stand at its beginning first (map_editor/guest.rs)
        crate::map_editor::to_a_room(engine, mode);
        return Ok(());
    }
    host_on(engine, mode, None, context)
}
/// `land`: the map of one's own that is open in the editor, packed.
pub fn host_on(engine: &mut Engine, mode: Mode, land: Option<Vec<u8>>, context: &egui::Context) -> Result<(), String> {
    if land.as_ref().is_some_and(|land| land.len() > wire::LONGEST_LAND as usize) {
        return Err("Карта слишком велика, чтобы передать её другим".to_owned());
    }
    let map = field_of(engine).ok_or("Нет карты")?;
    let kept = engine.rooms.kept.clone();
    let (server, way, pass) = if kept.here {
        let own = own_server()?;
        let of = |host: &str| Invite { host: format!("{host}:{}", own.port), code: String::new(), print: own.print.clone() };
        let address = Some(kept.address.trim().to_owned()).filter(|a| !a.is_empty()).unwrap_or_else(own_address);
        (of(&address), of("127.0.0.1"), own.pass.clone())
    } else {
        let mut server: Invite = kept.server.parse().map_err(|_| "Адрес сервера записан неверно: он выглядит как ИМЯ:ПОРТ//ОТПЕЧАТОК".to_owned())?;
        server.code = String::new();
        (server.clone(), server, kept.pass.trim().to_owned())
    };
    host_there(engine, mode, land, map, server, way, pass, kept.name, context)
}
#[allow(clippy::too_many_arguments)]
fn host_there(engine: &mut Engine, mode: Mode, land: Option<Vec<u8>>, map: String, server: Invite, way: Invite, pass: String, name: String, context: &egui::Context) -> Result<(), String> {
    let make = Make { mode, map: map.clone(), build: crate::replay_passport::own_build(), seed: crate::engine_training::SEED, pass, land: land.map(std::sync::Arc::new) };
    enter(engine, server, way, name, Some(make), context)?;
    crate::engine_lessons::rest(engine);
    if let Some(room) = &mut engine.rooms.now {
        room.entry = Entry::Is;
        room.say(In::Follow(map_file(&map)));
    }
    Ok(())
}
/// The sandbox that is open here as a room on the server of a team (teams/calls.rs). `pass`: the word the server gave for this one room.
pub fn host_for_a_team(engine: &mut Engine, mode: Mode, server: Invite, pass: String, name: String, context: &egui::Context) -> Result<(), String> {
    if let Some(why) = hindrance(engine) {
        return Err(why.to_owned());
    }
    let map = field_of(engine).ok_or("Нет карты")?;
    host_there(engine, mode, None, map, server.clone(), server, pass, name, context)
}
/// The server this program knows: the one it was made with, else the one the rooms were opened on before.
pub fn known_server() -> String {
    SERVER.map(str::to_owned).unwrap_or_else(|| kept().server)
}
pub fn own_name() -> String {
    kept().name
}
pub fn call_me(engine: &mut Engine, name: &str) {
    engine.rooms.called = Some(name.to_owned()).filter(|name| !name.trim().is_empty());
}
pub fn invitation(engine: &Engine) -> Option<String> {
    engine.rooms.now.as_ref().and_then(Room::invitation)
}
/// Who has come in since the last look gets the next free one of these places; after that everybody may change it. `seated`: who has had his.
pub fn seat(engine: &Engine, places: &[u8], seated: &mut Vec<MemberId>) {
    let Some(room) = &engine.rooms.now else { return };
    let state = look(&room.state);
    let Some(told) = state.room.as_ref().filter(|_| state.is_coach()) else { return };
    let mut taken: Vec<u8> = told.members.iter().map(|member| member.slot).collect();
    for member in told.members.iter().filter(|member| member.here) {
        if seated.contains(&member.id) {
            continue;
        }
        seated.push(member.id);
        if let Some(slot) = places.iter().copied().find(|slot| !taken.contains(slot)).filter(|_| member.slot == 0) {
            taken.push(slot);
            room.ask(Ask::Slot { member: member.id, slot });
        }
    }
}
/// By an invitation into another one's.
pub fn join(engine: &mut Engine, invitation: &str, context: &egui::Context) -> Result<(), String> {
    let invite = invited(invitation)?;
    if invite.code.is_empty() {
        return Err("Это адрес сервера, а не приглашение в комнату".to_owned());
    }
    let name = engine.rooms.called.take().unwrap_or_else(|| engine.rooms.kept.name.clone());
    enter(engine, invite.clone(), invite, name, None, context)
}
fn enter(engine: &mut Engine, server: Invite, way: Invite, name: String, make: Option<Make>, context: &egui::Context) -> Result<(), String> {
    leave(engine);
    let commands = engine.commands().ok_or("Движок ещё не готов")?;
    let (to, state) = Pump::start(commands, engine.shared.clone(), context.clone(), way, name, make);
    engine.rooms.why = None;
    engine.rooms.now = Some(Room { to, state, server, entry: Entry::Waits, slot: 0, looked: None, under: None, pointer: None, board: Board::new(), eyes: true, seen: None, names: None });
    Ok(())
}
/// Out of the room; the sandbox stands as it is, and is one's own again.
pub fn leave(engine: &mut Engine) {
    if let Some(room) = engine.rooms.now.take() {
        room.say(In::Leave);
        engine.send_now(Command::Follow(None));
        engine.send_now(Command::Names(None));
        engine.lessons.marks.show_board(None);
        crate::map_editor::no_guest(engine);
    }
}
fn out(engine: &mut Engine, why: String) {
    leave(engine);
    if !why.is_empty() {
        crate::write_runtime_log(&format!("[ROOM] {why}"));
        engine.arena.said = Some((why.clone(), Instant::now()));
        (engine.rooms.why, engine.rooms.open) = (Some(why), true);
    }
}
/// The name of who plays this player's hero in the room one is in.
pub fn plays(engine: &Engine, player: u8) -> Option<String> {
    let state = look(&engine.rooms.now.as_ref()?.state);
    let name = state.room.as_ref()?.members.iter().find(|member| member.here && member.slot == player && player != 0)?.name.clone();
    crate::theme::letters_of(&name);
    Some(name).filter(|name| !name.trim().is_empty())
}
/// Over the heroes the engine writes the names from the match file, where the room's people are not.
fn names_over_the_heroes(engine: &mut Engine) {
    let names = Some((1..=10).filter_map(|player| Some((player, plays(engine, player)?))).collect::<Vec<_>>());
    if let Some(room) = engine.rooms.now.as_mut().filter(|room| room.names != names) {
        room.names.clone_from(&names);
        engine.send_now(Command::Names(names));
    }
}
pub fn is_in(engine: &Engine) -> bool {
    engine.rooms.now.is_some()
}
/// The round the room is in, 0: it has not begun yet.
pub fn round(engine: &Engine) -> u32 {
    engine.rooms.now.as_ref().map_or(0, |room| look(&room.state).epoch)
}
/// A rule of the map has come to pass here, where they are looked after: the others are told.
pub fn happens(engine: &Engine, rule: u32) {
    engine.rooms.now.iter().for_each(|room| room.say(In::Happens(rule)));
}
/// The rules that have come to pass up to this loop, each one once.
pub fn happened(engine: &Engine, now: u32) -> Vec<(u32, u32)> {
    let Some(room) = &engine.rooms.now else { return Vec::new() };
    look(&room.state).happened.extract_if(.., |one| one.0 <= now).collect()
}
/// The match is opened for the room: the frames bring it to where the others are, it does not go by itself.
pub fn opens(engine: &Engine) -> bool {
    engine.rooms.now.as_ref().is_some_and(|room| room.entry == Entry::Opens)
}
/// The match the room has asked for stands at its first loop.
pub fn is_open(engine: &mut Engine) {
    let Some(map) = field_of(engine) else { return };
    if let Some(room) = engine.rooms.now.as_mut().filter(|room| room.entry == Entry::Opens) {
        (room.entry, room.slot) = (Entry::Is, 0);
        room.say(In::Follow(map_file(&map)));
    }
}
/// The match could not be opened.
pub fn failed(engine: &mut Engine, why: &str) {
    if is_in(engine) {
        out(engine, why.to_owned());
    }
}

/// Once a picture of the client's.
pub fn go_on(engine: &mut Engine) {
    names_over_the_heroes(engine);
    let Some(room) = &engine.rooms.now else { return };
    let (ended, anew, said, board, told, slot, coach, follows) = {
        let mut state = look(&room.state);
        (state.ended.take(), std::mem::take(&mut state.anew), state.said.take(), state.board.take(), state.room.clone(), state.slot(), state.is_coach(), state.follows)
    };
    let entry = room.entry;
    if let Some(why) = ended {
        return out(engine, why);
    }
    if let Some(text) = said {
        engine.arena.said = Some((text, Instant::now()));
    }
    if let Some(board) = board {
        engine.lessons.marks.show_board(Some(&board));
    }
    let Some(told) = told else { return };
    let land = look(&engine.rooms.now.as_ref().expect("a room").state).land.clone();
    if matches!(land, Land::Comes(_)) {
        return;
    }
    let opens = anew || entry == Entry::Waits;
    if opens && matches!(engine.stage, Stage::Idle | Stage::Running) && !engine.is_preparing() {
        let build = crate::replay_passport::own_build();
        if told.start.build != build {
            return out(engine, format!("У тренера версия игры {}, а здесь {build}", told.start.build));
        }
        if let Land::Is(bytes) = &land {
            let shape = match crate::map_editor::shape_for_a_room(engine, bytes, coach, &told.start.map) {
                Ok(shape) => shape,
                Err(why) => return out(engine, why),
            };
            if let Err(why) = engine.begin_land(&told.start.map, shape) {
                return out(engine, why);
            }
            if let Some(room) = &mut engine.rooms.now {
                room.entry = Entry::Opens;
            }
            return;
        }
        // the same map is open already: the match goes back to its first loop, which takes a second where the map would take half a minute
        if !anew && !engine.own_land && engine.stage == Stage::Running && engine.sandbox && engine.seeking.is_none() && field_of(engine).as_ref() == Some(&told.start.map) {
            crate::engine_lessons::rest(engine);
            engine.send_now(Command::Seek(FIRST));
            if let Some(room) = &mut engine.rooms.now {
                room.entry = Entry::Opens;
            }
            return is_open(engine);
        }
        if let Err(why) = engine.begin_field(&told.start.map) {
            return out(engine, why);
        }
        if let Some(room) = &mut engine.rooms.now {
            room.entry = Entry::Opens;
        }
        return;
    }
    if anew {
        look(&engine.rooms.now.as_ref().expect("a room").state).anew = true; // later
    }
    if entry == Entry::Is && engine.stage == Stage::Running {
        engine.playing = told.stage == wire::Stage::Going;
        // a place is often given while the map is still being opened
        if follows {
            places(engine, slot, coach);
        }
    }
}
/// The hero of one's own place is led; one that another plays is not.
fn places(engine: &mut Engine, slot: u8, coach: bool) {
    let Some(room) = &mut engine.rooms.now else { return };
    if room.slot != slot {
        room.slot = slot;
        (engine.tactics.unit, engine.focus) = (None, None);
        if slot != 0 {
            let difficulty = engine.box_of_sand.difficulty;
            engine.send_now(Command::Ai { player: slot, on: false, difficulty });
        }
    }
    let seen = engine.seen();
    let led = engine.tactics.unit.and_then(|(tag, _)| seen.units.iter().find(|unit| unit.tag == tag)).map(|unit| unit.player);
    if let Some(player) = led.filter(|player| *player != slot) {
        if !coach || holder(engine, player).is_some() {
            engine.tactics.unit = None;
        }
    }
    if slot != 0 && led.is_none() && hero_of_player(engine, slot).is_some() {
        let _ = lead(engine, slot);
    }
}
/// The name of another one who plays this place.
fn holder(engine: &Engine, slot: u8) -> Option<String> {
    let state = look(&engine.rooms.now.as_ref()?.state);
    state.holder(slot).filter(|m| m.id != state.me).map(|m| m.name.clone())
}
/// Whether the hero of this player may be led from here; else why not.
pub fn may_lead(engine: &Engine, player: u8) -> Result<(), String> {
    let Some(room) = &engine.rooms.now else { return Ok(()) };
    if let Some(name) = holder(engine, player) {
        return Err(format!("Этим героем играет {name}"));
    }
    let state = look(&room.state);
    let free = state.is_coach() || state.slot() == player || state.room.is_none();
    if free { Ok(()) } else { Err("Займите место этого героя в окне «Комната»".to_owned()) }
}

/// A command on its way to the engine while one is in a room: what is done in the match goes over the server, and comes back in a frame.
pub fn on_its_way(engine: &mut Engine, command: Command) -> Option<Command> {
    use Command::*;
    let Some(room) = &engine.rooms.now else { return Some(command) };
    let (coach, slot, stands) = {
        let state = look(&room.state);
        (state.is_coach(), state.slot(), state.room.as_ref().is_some_and(|room| room.stage == wire::Stage::Paused))
    };
    let units = engine.shared.talk.seen().units;
    let player_of = |tag: &u32| units.iter().find(|unit| unit.tag == *tag).map(|unit| unit.player);
    let refused: Option<String> = match &command {
        Play | Pause if coach => {
            room.ask(Ask::Pause(matches!(command, Pause)));
            return None;
        }
        Play | Pause => Some("Паузу в комнате ставит тренер".into()),
        Seek(_) | Speed(_) | Recorded(_) | RecordedOf { .. } | Journal { save: false, .. } => Some("В комнате время у всех одно: назад ведёт «Повторить»".into()),
        Order { .. } | Held { .. } | Press { .. } | Jump(_) | Run { .. } => {
            let player = match &command {
                Order { units, .. } => units.first().and_then(player_of),
                Held { player, .. } | Press { player, .. } => Some(*player),
                Jump(unit) | Run { unit, .. } => player_of(unit),
                _ => None,
            };
            match player {
                Some(player) if player == slot || coach && holder(engine, player).is_none() => {
                    if stands && matches!(command, Held { .. }) {
                        return None;
                    }
                    stands.then(|| "Пауза: приказы не принимаются".into())
                }
                Some(player) => Some(may_lead(engine, player).err().unwrap_or_else(|| "Это не ваши войска".into())),
                None => return None,
            }
        }
        Talent { player, .. } | Hero { player, .. } | Look { player, .. } | Skin { player, .. } | Ai { player, on: false, .. } if *player == slot => None,
        Ai { on: false, .. } if !coach => return None,
        Hero { .. } | Look { .. } | Skin { .. } | Unit { .. } | Remove(_) | Clear | Move { .. } | Owner { .. } | Vitals { .. } | Level { .. } | Talent { .. } | Stacks { .. } | Ai { .. } | Refresh { .. } | Buff { .. } | Strike { .. } | Cooldown { .. } | Charge { .. } | Waves(_) | Seed(_)
        | Arena { save: false, .. } | Arrange(_) if !coach => Some("Это может только тренер".into()),
        _ => None,
    };
    let Some(why) = refused else { return Some(command) };
    engine.arena.said = Some((why, Instant::now()));
    None
}

// ---- what the coach shows
/// The camera of one who looks on with the coach's eyes.
pub fn eyes(engine: &mut Engine, seconds: f32) -> Option<View> {
    const FRESH: Duration = Duration::from_secs(4);
    const FAST: f32 = 9.0;
    let room = engine.rooms.now.as_mut()?;
    let seen = {
        let state = look(&room.state);
        state.coach.filter(|(_, at)| room.eyes && !state.is_coach() && state.slot() == 0 && at.elapsed() < FRESH).map(|(seen, _)| seen)
    };
    let Some(seen) = seen else {
        room.seen = None;
        return None;
    };
    let to = View { at: seen.at.map(real), follow: None, yaw: real(seen.yaw), pitch: real(seen.pitch), distance: real(seen.distance), fov: real(seen.fov), person: None, own: false };
    let far = |from: &View| (from.at[0] - to.at[0]).hypot(from.at[1] - to.at[1]) > 40.0;
    let from = room.seen.filter(|from| !far(from)).unwrap_or(to);
    let part = 1.0 - (-seconds * FAST).exp();
    let on = |a: f32, b: f32| a + (b - a) * part;
    let turn = (to.yaw - from.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let view = View { at: [on(from.at[0], to.at[0]), on(from.at[1], to.at[1])], yaw: from.yaw + turn * part, pitch: on(from.pitch, to.pitch), distance: on(from.distance, to.distance), fov: on(from.fov, to.fov), ..to };
    room.seen = Some(view);
    Some(view)
}
/// The coach's own view, pointer and marks go out; another one's pointer and what the room waits for are drawn.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, whole: Rect, size: Vec2) {
    const OFTEN: Duration = Duration::from_millis(66);
    let pose = engine.shared.talk.cameras().shown;
    let board = engine.lessons.marks.board();
    let Some(mut room) = engine.rooms.now.take() else { return };
    let (coach, seen, line) = {
        let state = look(&room.state);
        (state.is_coach(), state.coach, stands(&state))
    };
    if coach {
        if let Some(Answer::Under { ground, .. }) = room.under.and_then(|ask| engine.told(ask)) {
            (room.pointer, room.under) = (ground, None);
        }
        if room.board != board {
            room.board = board.clone();
            room.ask(Ask::Board(board));
        }
        if room.looked.is_none_or(|at| at.elapsed() >= OFTEN) {
            room.looked = Some(Instant::now());
            let at = ui.input(|input| input.pointer.latest_pos()).filter(|at| whole.contains(*at) && !ui.ctx().is_pointer_over_area());
            match at {
                Some(at) if room.under.is_none() => {
                    let part = (at - whole.min) / whole.size();
                    room.under = Some(engine.ask(Question::Under([part.x * size.x, part.y * size.y])));
                }
                Some(_) => {}
                None => (room.pointer, room.under) = (None, None),
            }
            let view = pose.view();
            let look = Look { at: view.at.map(fixed), yaw: fixed(view.yaw), pitch: fixed(view.pitch), distance: fixed(view.distance), fov: fixed(view.fov), pointer: room.pointer.map(|at| at.map(fixed)) };
            room.say(In::Look(look));
        }
        ui.ctx().request_repaint_after(OFTEN);
    } else if let Some((Look { pointer: Some(at), .. }, since)) = seen.filter(|(_, since)| since.elapsed() < Duration::from_secs(2)) {
        if let Some([x, y]) = project(&pose, at.map(real)) {
            let at = whole.min + Vec2::new(x, y) * whole.size();
            let p = kit::pal(ui);
            let painter = ui.painter().with_clip_rect(whole);
            let strong = 1.0 - (since.elapsed().as_secs_f32() - 1.0).clamp(0.0, 1.0);
            painter.circle_stroke(at, 11.0, Stroke::new(5.0_f32, Color32::from_black_alpha((110.0 * strong) as u8)));
            painter.circle_stroke(at, 11.0, Stroke::new(2.5_f32, p.gold.gamma_multiply(strong)));
            painter.circle_filled(at, 3.0, p.gold.gamma_multiply(strong));
        }
    }
    if let Some(line) = line {
        let galley = ui.painter().layout_no_wrap(line, egui::FontId::proportional(15.0), Color32::WHITE);
        let place = Rect::from_center_size(Pos2::new(whole.center().x, whole.top() + 118.0), galley.size());
        ui.painter().rect_filled(place.expand2(Vec2::new(14.0, 7.0)), 8.0, Color32::from_black_alpha(190));
        ui.painter().galley(place.min, galley, Color32::WHITE);
    }
    engine.rooms.now = Some(room);
}
/// A map of the coach's own stands at its beginning.
fn waits_to_begin(state: &State) -> bool {
    matches!(state.land, Land::Is(_)) && state.room.as_ref().is_some_and(|room| room.mark == Some(state.frames))
}
/// Why the match does not go on, or is not where the others are.
fn stands(state: &State) -> Option<String> {
    if state.lost {
        return Some("Связь с комнатой потеряна, соединяю снова…".into());
    }
    let room = state.room.as_ref()?;
    let behind = state.frames.saturating_sub(state.at) / LOOPS;
    if room.members.is_empty() {
        return Some("Комната открывается…".into());
    }
    if let Land::Comes(bytes) = state.land {
        return Some(format!("Скачиваю карту тренера, {} КБ…", bytes / 1024));
    }
    if room.stage == wire::Stage::Going && state.heard.is_some_and(|at| at.elapsed() > SILENCE) {
        return Some("Сервер комнаты не отвечает, жду…".into());
    }
    if behind > 4 {
        return Some(format!("Догоняю матч: осталось {behind} с"));
    }
    match &room.why {
        Some(Why::Coach) if waits_to_begin(state) => Some(if state.is_coach() { "Карта готова. Когда все войдут, нажмите «Начать» в окне «Комната»" } else { "Карта готова, ждём начала от тренера" }.into()),
        Some(Why::Coach) => Some("Пауза".into()),
        Some(Why::Waiting(name)) => Some(format!("Ждём: {name}")),
        Some(Why::Apart(_)) => Some("Матчи разошлись: тренеру нужно нажать «Повторить»".into()),
        Some(Why::Long) => Some("Упражнение идёт слишком долго: тренеру нужно начать заново".into()),
        None => None,
    }
}

// ---- the window
const MODES: [(Mode, &str, Option<Color32>); 3] = [(Mode::Show, "Показ", None), (Mode::Duel, "Дуэль", None), (Mode::Group, "Группа", None)];
pub fn button(ui: &mut egui::Ui, engine: &mut Engine) {
    let title = if is_in(engine) { "Комната" } else { "Играть вместе: открыть песочницу для других или войти по приглашению" };
    if kit::icon_button(ui, icons::USERS_THREE, engine.rooms.open || is_in(engine), true, title, None).clicked() {
        engine.rooms.open ^= true;
    }
}
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = &mut app.engine else { return };
    if !engine.rooms.open {
        return;
    }
    let mut open = true;
    let mut heroes = false;
    kit::window(egui_phosphor::regular::USERS_THREE, "Комната", "engine room").open(&mut open).resizable(false).default_width(430.0).show(context, |ui| {
        ui.set_width(430.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        if is_in(engine) { inside(ui, engine, &mut heroes) } else { outside(ui, engine) }
    });
    engine.rooms.open &= open;
    engine.rooms.save();
    if heroes {
        app.training.teams = true;
    }
}
fn field(ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str, secret: bool) {
    ui.horizontal(|ui| {
        let p = kit::pal(ui);
        ui.add_sized([112.0, 24.0], egui::Label::new(RichText::new(label).size(13.0).color(p.text_secondary)).halign(egui::Align::LEFT));
        ui.add(egui::TextEdit::singleline(text).hint_text(hint).password(secret).desired_width(f32::INFINITY).char_limit(200));
    });
}
fn outside(ui: &mut egui::Ui, engine: &mut Engine) {
    let p = kit::pal(ui);
    if let Some(why) = &engine.rooms.why {
        kit::info_bar(ui, p.gold, icons::INFO, "Комната", why);
    }
    field(ui, "Ваше имя", &mut engine.rooms.kept.name, "как вас увидят другие", false);
    ui.separator();
    ui.label(kit::semibold("Войти по приглашению", 14.5).color(p.text));
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut engine.rooms.invitation).hint_text("вставьте приглашение тренера").desired_width(300.0).char_limit(200));
        if kit::button(ui, Some(icons::SIGN_IN), "Войти", true).clicked() {
            let invitation = engine.rooms.invitation.clone();
            engine.rooms.why = join(engine, &invitation, ui.ctx()).err();
        }
    });
    ui.separator();
    ui.label(kit::semibold("Открыть свою песочницу для других", 14.5).color(p.text));
    ui.label(RichText::new("Карта, герои и всё, что уже сделано, остаются: остальные войдут прямо в этот матч.").size(12.5).color(p.text_secondary));
    kit::segmented(ui, "room mode", &mut engine.rooms.mode, &MODES);
    kit::segmented(ui, "room server", &mut engine.rooms.kept.here, &[(true, "На этом компьютере", None), (false, "На сервере", None)]);
    if engine.rooms.kept.here {
        field(ui, "Адрес для других", &mut engine.rooms.kept.address, "пусто: адрес в вашей сети", false);
        ui.label(RichText::new("Через интернет к этому компьютеру пройдут, если на роутере открыт порт UDP 7777. Без этого нужен сервер.").size(12.0).color(p.text_tertiary));
    } else {
        field(ui, "Сервер", &mut engine.rooms.kept.server, "ИМЯ:ПОРТ//ОТПЕЧАТОК", false);
        field(ui, "Пароль сервера", &mut engine.rooms.kept.pass, "если владелец его задал", true);
    }
    let hindrance = hindrance(engine);
    ui.add_enabled_ui(hindrance.is_none(), |ui| {
        if kit::button(ui, Some(icons::DOOR_OPEN), "Открыть комнату", true).clicked() {
            let mode = engine.rooms.mode;
            engine.rooms.why = host(engine, mode, ui.ctx()).err();
        }
    });
    if let Some(why) = hindrance {
        ui.label(RichText::new(why).size(12.5).color(p.text_secondary));
    }
}
fn slot_name(slot: u8) -> String {
    match slot {
        0 => "смотрит".to_owned(),
        1..=5 => format!("синие, {slot}"),
        _ => format!("красные, {}", slot - 5),
    }
}
fn inside(ui: &mut egui::Ui, engine: &mut Engine, heroes: &mut bool) {
    let p = kit::pal(ui);
    let mut asks: Vec<Ask> = Vec::new();
    let mut goes = false;
    let invitation = engine.rooms.now.as_ref().and_then(Room::invitation);
    let names: Vec<String> = (1..=10).map(|slot| crate::hero_catalog::hero(crate::engine_ui::hero_index(engine, slot)).map_or(String::new(), |hero| hero.name.to_owned())).collect();
    let Some(room) = &mut engine.rooms.now else { return };
    {
        let state = look(&room.state);
        let Some(told) = &state.room else {
            ui.label("Соединяюсь с комнатой…");
            if kit::button(ui, Some(icons::X), "Отменить", false).clicked() {
                goes = true;
            }
            drop(state);
            if goes { leave(engine) }
            return;
        };
        let (me, coach, my_slot) = (state.me, state.is_coach(), state.slot());
        if let Some(line) = stands(&state) {
            ui.label(RichText::new(line).size(13.5).color(p.gold));
        }
        if let Some(invitation) = &invitation {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut invitation.as_str()).desired_width(if coach { 220.0 } else { 300.0 }));
                if kit::button(ui, Some(icons::COPY), "Приглашение", true).clicked() {
                    ui.ctx().copy_text(invitation.clone());
                }
                if coach && kit::icon_button(ui, icons::ARROWS_CLOCKWISE, false, true, "Новое приглашение: по старому больше не войти", None).clicked() {
                    asks.push(Ask::NewCode);
                }
            });
        }
        let mut mode = told.mode;
        if coach && kit::segmented(ui, "room mode inside", &mut mode, &MODES) {
            asks.push(Ask::Mode(mode));
        }
        ui.separator();
        for member in &told.members {
            ui.horizontal(|ui| {
                let icon = if member.coach { icons::CHALKBOARD_TEACHER } else if member.slot == 0 { icons::EYE } else { icons::GAME_CONTROLLER };
                ui.label(RichText::new(icon).size(16.0).color(if member.here { p.accent } else { p.text_tertiary }));
                let name = if member.id == me { format!("{} (вы)", member.name) } else { member.name.clone() };
                ui.add_sized([150.0, 24.0], egui::Label::new(RichText::new(name).size(13.5).color(if member.here { p.text } else { p.text_tertiary })).halign(egui::Align::LEFT).truncate());
                let may = coach || member.id == me && told.mode != Mode::Show;
                let title = |slot: u8| match names.get(usize::from(slot).wrapping_sub(1)).filter(|name| !name.is_empty()) {
                    Some(name) => format!("{}: {name}", slot_name(slot)),
                    // the coach without a place of his own may lead every hero nobody plays
                    None if slot == 0 && member.coach => "все свободные герои".to_owned(),
                    None => slot_name(slot),
                };
                ui.add_enabled_ui(may, |ui| {
                    egui::ComboBox::from_id_salt(("room place", member.id)).width(150.0).selected_text(title(member.slot)).show_ui(ui, |ui| {
                        for slot in 0..=10u8 {
                            let taken = told.members.iter().find(|other| other.slot == slot && slot != 0 && other.id != member.id);
                            if taken.is_some() && !coach {
                                continue;
                            }
                            let text = taken.map_or(title(slot), |other| format!("{} ({})", title(slot), other.name));
                            if ui.selectable_label(member.slot == slot, text).clicked() && member.slot != slot {
                                asks.push(Ask::Slot { member: member.id, slot });
                            }
                        }
                    });
                });
                if !member.here {
                    ui.label(RichText::new("нет связи").size(12.0).color(p.text_tertiary));
                }
                if coach && member.id != me && kit::icon_button(ui, icons::USER_MINUS, false, true, "Убрать из комнаты", None).clicked() {
                    asks.push(Ask::Kick(member.id));
                }
            });
        }
        if my_slot != 0 && (coach || told.choice) && kit::button(ui, Some(icons::USERS), "Выбрать героя", false).clicked() {
            *heroes = true;
        }
        ui.separator();
        if coach {
            let mut choice = told.choice;
            if kit::switch_row(ui, icons::USERS, "Игроки сами выбирают себе героя", &mut choice) {
                asks.push(Ask::Choice(choice));
            }
            ui.horizontal(|ui| {
                let going = told.stage == wire::Stage::Going;
                if kit::button(ui, Some(if going { icons::PAUSE } else { icons::PLAY }), if going { "Пауза" } else if waits_to_begin(&state) { "Начать" } else { "Дальше" }, !going).clicked() {
                    asks.push(Ask::Pause(going));
                }
                if kit::button(ui, Some(icons::FLAG), "Начало упражнения", false).clicked() {
                    asks.push(Ask::Mark);
                }
                if kit::button(ui, Some(icons::REPEAT), "Повторить", false).clicked() {
                    asks.push(Ask::Reset);
                }
            });
            let from = told.mark.map_or("с самого начала матча".to_owned(), |mark| format!("с отметки {}:{:02}", mark / LOOPS / 60, mark / LOOPS % 60));
            ui.label(RichText::new(format!("«Повторить» возвращает всех {from}.")).size(12.0).color(p.text_tertiary));
        } else if my_slot == 0 {
            kit::switch_row(ui, icons::EYE, "Смотреть глазами тренера", &mut room.eyes);
        }
        if let Some(way) = state.way {
            ui.label(RichText::new(format!("До сервера и обратно: {way} мс")).size(12.0).color(p.text_tertiary));
        }
        if kit::button(ui, Some(icons::SIGN_OUT), if coach { "Закрыть комнату" } else { "Выйти из комнаты" }, false).clicked() {
            goes = true;
        }
    }
    asks.into_iter().for_each(|ask| room.ask(ask));
    if goes {
        leave(engine);
    }
}

// ---- trials
/// The state for the report of `TANK_FIELD_AUTOMATION`.
pub fn report(engine: &Engine) -> serde_json::Value {
    let Some(room) = &engine.rooms.now else { return serde_json::json!({ "in": false, "why": engine.rooms.why }) };
    let state = look(&room.state);
    serde_json::json!({
        "in": true, "entry": format!("{:?}", room.entry), "me": state.me, "coach": state.is_coach(), "slot": state.slot(), "epoch": state.epoch, "frames": state.frames, "at": state.at, "way": state.way, "lost": state.lost,
        "room": state.room.as_ref().map(|room| serde_json::json!({ "mode": format!("{:?}", room.mode), "stage": format!("{:?}", room.stage), "why": format!("{:?}", room.why), "mark": room.mark, "members": room.members.iter().map(|m| serde_json::json!([m.id, m.coach, m.slot, m.here, m.at])).collect::<Vec<_>>() })),
        "sums": state.sums.iter().map(|(at, sum)| (at.to_string(), format!("{sum:016x}"))).collect::<std::collections::BTreeMap<_, _>>(),
        "coach_pointer": state.coach.and_then(|(look, _)| look.pointer).map(|at| at.map(real)), "pointer": room.pointer,
    })
}
/// engine room host [show|duel|group] | invite <file> | join <file or invitation> | slot <member|me> <place> | pause | go | mark | reset | mode <m> |
///   kick <member> | code | eyes | window | leave
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    let context = engine.context();
    let words: Vec<&str> = line.split_whitespace().collect();
    let mode = |word: &str| match word {
        "show" => Ok(Mode::Show),
        "duel" => Ok(Mode::Duel),
        "group" => Ok(Mode::Group),
        _ => Err("show, duel or group"),
    };
    let ask = |engine: &Engine, ask: Ask| engine.rooms.now.as_ref().map(|room| room.ask(ask)).ok_or("no room".to_owned());
    match words[..] {
        ["name", ref name @ ..] => engine.rooms.kept.name = name.join(" "),
        ["pass", pass] => engine.rooms.kept.pass = pass.to_owned(),
        ["host", ref rest @ ..] => {
            let mode = mode(rest.first().copied().unwrap_or("group"))?;
            host(engine, mode, &context)?
        }
        ["invite", file] => {
            let invitation = engine.rooms.now.as_ref().and_then(Room::invitation).ok_or("no invitation yet")?;
            std::fs::write(file, invitation).map_err(|error| error.to_string())?
        }
        ["join", from] => {
            let invitation = std::fs::read_to_string(from).unwrap_or_else(|_| from.to_owned());
            join(engine, &invitation, &context)?
        }
        ["slot", who, slot] => {
            let me = engine.rooms.now.as_ref().map(|room| look(&room.state).me).ok_or("no room")?;
            let member: MemberId = if who == "me" { me } else { who.parse().map_err(|_| "a member")? };
            ask(engine, Ask::Slot { member, slot: slot.parse().map_err(|_| "a place")? })?
        }
        ["pause"] => ask(engine, Ask::Pause(true))?,
        ["go"] => ask(engine, Ask::Pause(false))?,
        ["mark"] => ask(engine, Ask::Mark)?,
        ["reset"] => ask(engine, Ask::Reset)?,
        ["code"] => ask(engine, Ask::NewCode)?,
        ["mode", word] => ask(engine, Ask::Mode(mode(word)?))?,
        ["kick", member] => ask(engine, Ask::Kick(member.parse().map_err(|_| "a member")?))?,
        ["eyes"] => engine.rooms.now.as_mut().ok_or("no room")?.eyes ^= true,
        ["window"] => engine.rooms.open ^= true,
        ["leave"] => leave(engine),
        _ => return Err(format!("room {line}?")),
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
