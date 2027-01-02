//! The engine inside another program: the client draws the match with it, on a thread of its own. The client says what it wants with
//! `Command`s and hears about it through `Event`s; neither waits for the other. `draw_play.exe IMAGE - --live [--draw FOLDER]` is a thin
//! entry to the same: lines of its input become the same commands, the events lines of its output (`lines`). Without --draw it draws nothing.
//!
//!     live::reserve()                                  first line of the client's main: the engine's memory has a fixed address
//!     live::start(image, surface, ports)               once in a process; `ports` is what play::main gets from the made crate
//!
//! One engine for a process. An error never ends the process: `Event::Error`, and when the engine itself is broken by it (code "engine",
//! "memory" or "device") its thread is over; the commands after that go nowhere.
//!
//! Time. The match goes in loops, sixteen a second, each a call of the client's own frame 0x132a9c0 with 62 ms, as without --live: neither
//! this computer's clock nor the number of pictures reaches it. The clock only says how many loops are due and how far the picture stands
//! between two of them. That part is told to the engine by its own function for it, 0x66e1c0, which the frame ends with: the units are
//! drawn that part of the way from where they were a loop before to where they are.
use super::{call, disk, hsim, open, screen, state, system, tactics, unit_types, units};
use crate::rt::{Target as Place, *};
use std::collections::VecDeque;
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// In the place of a mount's link (`Command::Look`); no link has a dot.
pub const HIS_MOUNT: &str = ".";
/// What a function of the map's script is given (`Command::Asks`).
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Whole(i32),
    Part(f32),
    Name(String),
    Unit(u32),
}
#[derive(Clone, Debug)]
pub enum Command {
    /// The match that is open is left first. `stream`: where its .hsim goes.
    Open { replay: PathBuf, stream: PathBuf },
    Play,
    Pause,
    /// 1 = 16 loops a second; 0.25 to 8. Infinite: as fast as it goes, a picture a loop.
    Speed(f64),
    /// To the beginning of this loop, forward or back.
    Seek(u32),
    Size(u32, u32),
    /// The view of the free camera, from the next picture on; None: the game's own camera. The match does not hear of it.
    Camera(Option<super::surface::camera::View>),
    /// More cameras beside it, each with pictures of its own (eyes.rs); none: the main one alone.
    Eyes(Vec<super::surface::camera::View>),
    /// The free camera goes from where it stands at the first of these loops to this view at the second, softly, anew for every picture.
    Glide(u32, u32, super::surface::camera::View),
    /// A virtual key's number, down or up.
    Key(u8, bool),
    /// The lines of a --hide file: `PATH`, `PATH -> NAME`.
    Panels(Vec<String>),
    /// The match is left; the engine waits for another one.
    Close,
    /// Listen to the replay's commands (true, as after `Open`) or to one's own alone. The match then goes on behind the replay's end.
    Recorded(bool),
    /// The same for one player: his orders come from the replay (true) or nobody hears them; the others stay as they are. `Recorded` sets all.
    RecordedOf { player: u8, on: bool },
    /// A whole hero, the way the game makes one; the player's old one goes. `talents`: "TIER:BUTTON", both from 1.
    Hero { player: u8, hero: String, at: [f32; 2], level: u8, talents: Vec<String> },
    /// What the next `Hero` of this player wears: the links of skin and mount in the data; empty: the plain ones. Without it a hero the player has
    /// already or had in the lobby keeps his looks, and another one gets the plain skin and the player's mount. The mount `HIS_MOUNT`: the one he
    /// has without a `Look`.
    Look { player: u8, skin: String, mount: String },
    /// The player's hero, as he stands there, in another skin (empty: the plain one). He is made anew, as the game knows no other way, with his
    /// mount, place, level, talents, what his quests have counted, life and mana. Heroes of one body (Cho and Gall) change together, their skin is
    /// one: gamelib.galaxy, ChoGallSkinSelection.
    Skin { player: u8, skin: String },
    Unit { kind: String, player: u8, at: [f32; 2] },
    Remove(u32),
    /// Every unit of the map goes.
    Clear,
    Move { unit: u32, at: [f32; 2], facing: f32 },
    Owner { unit: u32, player: u8 },
    /// A troop of the lanes has no mind of its own any more (libAIAI_gf_MinionAIUnhookUnitFromMinionAI): it does what it is ordered.
    Unhook(u32),
    /// Troops of the lanes go there instead of along their lane and fight on the way as their own mind would (tactics.rs, `lead`). It looks
    /// about once: it is to be said again and again, as long as they are led.
    Lead { units: Vec<u32>, to: [f32; 2] },
    Vitals { unit: u32, life: f32, energy: f32 },
    /// A decoration of the ground (CActorDoodad), seen and nothing else. `id` is the client's own number for it; one that stands under it goes.
    /// An empty `kind`: the one that stands is only moved.
    /// `height`: over the ground, in cells.
    Decor { id: u32, kind: String, variation: u16, at: [f32; 2], facing: f32, scale: f32, height: f32 },
    /// The decoration goes.
    Undecor(u32),
    /// The light of the whole map (CLight); empty: the ground's own. The map's script has to know how (`TankField_Light`).
    Light(String),
    /// A camp of mercenaries, the `number`th of the map (from 1): the map's script has to know how (`TankField_Camp`, hots-formats/arena.rs).
    /// `kinds`: who guards it and who goes with the side that takes it, by the script's own numbers. The times are in seconds.
    Camp { number: u8, kinds: [u8; 2], at: [f32; 2], facing: f32, first: f32, again: f32, capture: f32, radius: f32, leash: f32, flag: [f32; 2], posts: Vec<[f32; 2]> },
    /// A function of the map's own script is asked to do something: only those whose name begins with `TankField_` (hots-formats/arena.rs).
    Asks { what: String, with: Vec<Word> },
    Level { player: u8, level: u8 },
    /// "TIER:BUTTON", both from 1, or the talent's name in the data. The other one of the tier goes; off: the tier is free again.
    Talent { player: u8, talent: String, on: bool },
    /// `quest`: the behavior that counts, its count becomes this one. Empty: every quest of the hero gets so many more, with 0 all are done.
    Stacks { player: u8, quest: String, count: i32 },
    /// The game's own AI plays this player's hero, players 1 to 10. Difficulties: ailib_h.galaxy, 7 the easiest to 13 the best (Elite); 14 is one of
    /// ours above them (tactics.rs, `MASTER`), on every ground.
    Ai { player: u8, on: bool, difficulty: u8 },
    /// The player's hero carries a mark for the think trees that lie in the client's own grounds (hots-formats/mind.rs) until it is taken off, also when
    /// it dies or another one takes its place: a behavior of the ground's own data that does nothing by itself.
    Mark { player: u8, name: String, on: bool },
    /// The player's hero does this over and over (drill.rs says what the line can be), and neither the game's AI nor ours leads him. Empty: no more.
    Behave { player: u8, how: String },
    /// The unit plays an animation (anim.rs): a file of the folders of `anim::folders` without its ending.
    /// An empty name: the one it plays ends. Only seen: the match goes the same way with it and without.
    Animate { unit: u32, name: String },
    /// The unit has a behavior of the data `count` times, by this player's hero (0: by itself); 0: it goes. `lasts` seconds, 0: as the data say
    /// (conditions.rs).
    Buff { unit: u32, name: String, by: u8, count: i32, lasts: f32 },
    /// An effect of the data strikes the unit, made by this player's hero (0: by itself).
    Strike { unit: u32, effect: String, by: u8 },
    /// The seconds until an ability is ready; `link` as the data's costs have it, "Abil/NAME".
    Cooldown { unit: u32, link: String, left: f32 },
    /// So many of its charges are spent, the next one is back in `left` seconds.
    Charge { unit: u32, link: String, used: f32, left: f32 },
    /// The button of a slot ("Ability1") of the player's hero, whatever ability lies there now: seconds until it is ready, and how many charges it has
    /// (drill.rs, `set_slot`). Less than 0: as it is.
    Slot { player: u8, slot: String, left: f32, charges: i32 },
    /// Scenario setup by player, in percent. Vitals takes absolute amounts by unit.
    LifePercent { player: u8, percent: f32 },
    /// Cooldowns, mana and life of the player's hero as new.
    Refresh { player: u8 },
    /// The interface looks at this player, 0: at nobody: the game's panel of his hero and the buttons are there (watched.rs). The match does not
    /// know of it.
    Watch(u8),
    /// The picture of the led player has the sight of both teams (true) or his team's alone, as in the game. The match does not know of it.
    BothSights(bool),
    /// In a room: who plays which hero, for the label over him (nicks.rs). None: as the match file has it. The match does not know of it.
    Names(Option<Vec<(u8, String)>>),
    /// A click into the picture, for the panels the engine draws itself.
    Mouse { at: [f32; 2], button: u8, down: bool },
    /// What a player does with the mouse and the keys. `ability` empty: the right click; "Mount,Execute": the command by its name, without `index`.
    Order { units: Vec<u32>, ability: String, index: u8, target: Target, queued: bool },
    /// The mouse button of the player's last right click (an `Order` without an ability) is still down and the mouse is over this place: the order
    /// goes there. None: it is up. Nothing said for a loop after the click, or for half a second later on, means that it is up.
    Held { player: u8, at: Option<[f32; 3]> },
    /// A key of the hero's buttons by its slot in the data (Ability1, Ability2, Ability3, Heroic, Trait, Active1, Mount, Hearth): the button that is
    /// there now, with the first target it takes: none, each unit of `at` and then its place, the hero himself. In the journal it is the `Order` it
    /// became.
    Press { player: u8, slot: String, at: Vec<u32> },
    /// The unit leaps up and comes down where it is by then; not a unit that cannot go now. The game has no such order, only the height of a unit.
    Jump(u32),
    /// The unit runs, as much faster as on a mount, or goes as before.
    Run { unit: u32, on: bool },
    /// The map's waves of minions from this loop on, as its script sends them (every 30 seconds, both sides, every lane), or none any more. They need
    /// a lane, and the match has to have begun (gates open).
    Waves(bool),
    /// Asks for the experience of the player's hero, which is his team's; the answer is `Event::Experience`. The match does not hear of it.
    Experience(u8),
    /// The match's random generators begin anew from this number (galaxy: GameSetSeed).
    Seed(u32),
    /// A second process that is this one, and what it is to do (branch.rs): OUT and lines, with tabs between.
    Branch(String),
    /// Where everybody stands at this moment, into a file: the loop, then the records of the stream.
    Now(PathBuf),
    /// A question as the client asks it (look.rs); the answer is printed. For trials with the player.
    Asked(super::surface::look::Ask),
    /// What was done since `Open`: written to the file, or done again at the same loops.
    Journal { save: bool, file: PathBuf },
    /// The units as they stand: written to the file, or put on the map in place of all others.
    Arena { save: bool, file: PathBuf },
    /// Such a placement itself, the commands `arena` of tactics.rs has written: put on the map in place of all others.
    Arrange(Vec<Command>),
    /// The match is played with others: a loop goes by when its `Frame` has come, and by nothing else. What is wished for here is not done but told
    /// (`Told::Wish`), it comes back in a frame. None: it is played alone again, and stands.
    Follow(Option<Ear>),
    /// All that is done at the beginning of loop `at`, one after the other. They come in order, none is left out.
    Frame { at: u32, done: Vec<Act> },
    /// All together go back to the beginning of this loop; the frames after this command are of the new round.
    Back { to: u32, round: u32 },
}
/// What somebody does in a match that is played with others.
#[derive(Clone, Debug)]
pub struct Act {
    /// The player who does it, with his own units alone; 0: the world is changed.
    pub by: u8,
    /// Done here: if it is refused, it is said here.
    pub mine: bool,
    pub what: Command,
}
/// Hears what a match played with others has to say, on the engine's thread: it only passes it on.
#[derive(Clone)]
pub struct Ear(pub std::sync::Arc<dyn Fn(Told) + Send + Sync>);
impl std::fmt::Debug for Ear { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Ear") } }
#[derive(Clone, Debug)]
pub enum Told {
    /// The answer to `Follow`: it goes on with this loop's frame; what was done before it, with the loops.
    History { at: u32, done: Vec<(u32, Command)> },
    /// Everything that depends on this picture (where a click meets the ground, which ability a key has) is settled in it.
    Wish(Command),
    /// The state at the beginning of a loop, every sixteen: the same on every computer, or they do not play the same match.
    Stood { round: u32, at: u32, sum: u64 },
    /// It cannot go back: the match has to be opened anew.
    Lost(String),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    None,
    Point([f32; 2]),
    /// With the height a click has met there. An order at a `Point` becomes one when it is done, and the journal has it so.
    Place([f32; 3]),
    /// Where, and the point it is drawn to with the button held: the abilities with a `VectorRange` in the data (AlarakTelekinesis) take nothing else.
    /// Drawn nowhere (both the same) it goes the way the hero looks. A `Point` for such an ability becomes one.
    Vector([f32; 2], [f32; 2]),
    /// The same with the heights: to `Vector` what `Place` is to `Point`.
    VectorPlace([f32; 3], [f32; 3]),
    Unit(u32),
}
#[derive(Clone, Debug)]
pub enum Event {
    /// The engine waits for a replay.
    Started,
    /// Percent.
    Opening(u8),
    /// The match stands at its first loop. `loops`: how long the replay is.
    Ready { loops: u32 },
    State { playing: bool, speed: f64 },
    Seeking { to: u32, percent: u8 },
    /// The replay is over at this loop.
    End(u32),
    /// memory, device, replay, seek, engine; data: the game's files are not of the build the engine is
    Error { code: &'static str, text: String },
    /// The unit that `Hero` or `Unit` has made: its tag, as in the .hsim.
    Placed { unit: u32 },
    /// What a hero with a habit (`Behave`) has done: `cast SLOT`, `hit SLOT`, `miss SLOT`, `combo` (all of it), `broken` (given up).
    Habit { player: u8, what: String, at: u32 },
    /// A hero has hurt or healed a hero, by players (`behave 0 watch`): with which effect of the data, how much, and whether with his weapon.
    Blow { whom: u8, by: u8, effect: String, amount: f32, heals: bool, weapon: bool, at: u32 },
    /// The weapon of the hero that is watched (`behave 0 watch PLAYER`) in this loop, while there is an enemy hero: it reloads, or it waits for him to
    /// shoot; and whether an enemy hero is within its range.
    Weapon { player: u8, reloads: bool, near: bool, at: u32 },
    /// The answer to `Command::Experience`.
    Experience { player: u8, level: i32, xp: i32, at: u32 },
    /// An order that was not taken, or something that could not be placed.
    Refused { text: String },
}
/// What the engine draws into.
pub use super::surface::Surface;
/// The one given to `start`: `create` and `present` of screen.rs take it from here.
pub static mut SURFACE: Option<Surface> = None;
pub type Ports = fn() -> Box<dyn Iterator<Item = &'static Port>>;

/// The commands come from outside; in another program; with pictures.
pub static mut ON: bool = false;
pub static mut INSIDE: bool = false;
pub static mut DRAWS: bool = false;
static mut IMAGE: Option<PathBuf> = None;
/// The game's folder, where the client has found it itself.
static mut DATA: Option<PathBuf> = None;
static mut EVENTS: Option<Sender<Event>> = None;
static mut COMMANDS: Option<Receiver<(Option<u32>, Command)>> = None;
/// draw_play.exe --live: `quit` or the end of its input.
static mut AT_THE_END: Option<fn()> = None;

pub unsafe fn say(e: Event) { if super::branch::is_one() { return super::branch::says(&as_line(e, 0.0)) } if let Some(to) = &*std::ptr::addr_of!(EVENTS) { let _ = to.send(e); } }
/// What is done now is somebody else's.
static mut QUIET: bool = false;
fn refuse(text: impl Into<String>) { unsafe { if !QUIET { say(Event::Refused { text: text.into() }) } } }

/// Takes the addresses of the engine's memory while nothing else lies there. False: they are taken, the engine cannot run in this process.
pub fn reserve() -> bool { super::boot::hold() }

/// The game's data beside the image: .codex-local/port/boot_image -> .codex-local/casc-98785-view, boot_image_NUMBER -> casc-NUMBER-view
pub fn data() -> std::io::Result<PathBuf> {
    if let Some(data) = unsafe { (*std::ptr::addr_of!(DATA)).as_ref() } { return Ok(data.clone()) }
    let image = unsafe { (*std::ptr::addr_of!(IMAGE)).as_ref() };
    let build = image.and_then(|i| i.file_stem()?.to_str()?.strip_prefix("boot_image_")).filter(|b| b.parse::<u32>().is_ok()).unwrap_or("98785");
    let beside = image.and_then(|i| Some(i.parent()?.parent()?.join(format!("casc-{build}-view")))).filter(|p| p.exists());
    beside.map_or_else(|| std::path::absolute(".codex-local/casc-98785-view"), Ok)
}

/// The game's folder, not the one beside the image: before `start`.
pub fn data_is(folder: PathBuf) { unsafe { DATA = Some(folder) } }
/// What another version of the game has in the place of files of that folder (disk.rs, OLDER): before `start`.
pub fn older_is(folder: PathBuf) { unsafe { super::disk::OLDER = Some(folder) } }
/// What has to be done before the engine begins, on its own thread (commands wait meanwhile): before `start`.
type First = Box<dyn FnOnce() -> Result<(), String> + Send>;
static mut FIRST: Option<First> = None;
pub fn first(work: First) { unsafe { FIRST = Some(work) } }
/// The image out of the client itself instead of files (boot.rs); the `image` of `start` then only says where the temporary folder is made.
pub fn image_is(pack: Vec<u8>, build: u32) -> bool {
    let fits = pack.starts_with(b"TFIMAGE1") && super::boot::BUILDS.contains(&build);
    if fits { unsafe { super::boot::CARRIED = Some(super::boot::Carried { pack, build }) } }
    fits
}
pub const BUILDS: [u32; 4] = super::boot::BUILDS;

/// Folders with maps, as the installed game's own `maps` (disk.rs, MAPS): before `start`.
pub fn maps(folders: Vec<PathBuf>) { unsafe { super::disk::MAPS = folders } }

pub fn start(image: &Path, surface: Surface, ports: Ports) -> (Sender<Command>, Receiver<Event>) {
    let ((to, commands), (events, from), (timed, inner)) = (channel(), channel(), channel());
    unsafe {
        (INSIDE, DRAWS) = (true, true);
        SURFACE = Some(surface);
    }
    std::thread::spawn(move || { while let Ok(c) = commands.recv() { if timed.send((None, c)).is_err() { break } } });
    run(image.to_path_buf(), Vec::new(), ports, inner, events);
    (to, from)
}
/// The engine's thread: the ports' own frames lie on its stack, the engine's on the one kernel.rs makes.
fn run(image: PathBuf, more: Vec<String>, ports: Ports, commands: Receiver<(Option<u32>, Command)>, events: Sender<Event>) {
    let image = std::path::absolute(&image).unwrap_or(image);
    unsafe {
        ON = true;
        IMAGE = Some(image.clone());
        COMMANDS = Some(commands);
        EVENTS = Some(events);
    }
    let engine = move || unsafe {
        super::full_speed();
        if let Some(Err(text)) = (*std::ptr::addr_of_mut!(FIRST)).take().map(|work| work()) {
            say(Event::Error { code: "first", text });
            loop { std::thread::park() }
        }
        let image = image.display().to_string();
        let went = std::panic::catch_unwind(|| {
            if !super::boot::reserved(&image) { broken("the addresses of the engine's memory are taken in this process") }
            let mut args = vec![image.clone(), folder(&image)];
            args.extend(more);
            super::play(&args, ports)
        });
        broken(&why(went.err()))
    };
    if std::thread::Builder::new().name("engine".into()).stack_size(1 << 30).spawn(engine).is_err() { unsafe { say(Event::Error { code: "memory", text: "no address space for the engine's thread".into() }) } }
}
/// The engine's temporary folder of this process, beside the image: `live_N` (`play_N` when it draws nothing), held by an open file; what a process that is gone has left there goes.
pub fn folder(image: &str) -> String {
    let kind = if unsafe { screen::ON || DRAWS } { "live" } else { "play" };
    for n in 0..16 {
        let base = PathBuf::from(format!("{image}.{kind}_{n}"));
        use std::os::windows::fs::OpenOptionsExt;
        let Ok(held) = std::fs::OpenOptions::new().write(true).create(true).share_mode(0).open(base.with_extension(format!("{kind}_{n}.lock"))) else { continue };
        std::mem::forget(held); // until the process ends
        return base.display().to_string();
    }
    format!("{image}.{kind}_{}", std::process::id())
}
fn why(e: Option<Box<dyn std::any::Any + Send>>) -> String {
    e.map_or("the engine's thread has ended".into(), |e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "a panic".into()))
}
/// A panic of a port on one of the engine's own threads (kernel.rs): these are fibers, behind their first frame there is nothing to unwind into.
pub unsafe fn caught<R>(work: impl FnOnce() -> R) -> R {
    if !INSIDE { return work() }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) { Ok(r) => r, Err(e) => super::stop(&why(Some(e))) }
}
/// The engine cannot go on. The process does: only this thread ends, what it held stays as it is.
pub unsafe fn broken(text: &str) -> ! {
    #[link(name = "kernel32")] extern "system" { fn ExitThread(code: u32) -> !; }
    static mut TOLD: bool = false;
    if !std::mem::replace(&mut TOLD, true) {
        let chain: Vec<String> = (0..super::DEPTH.min(4096)).rev().take(48).map(|k| format!("{:x}", super::CHAIN[k])).collect();
        let code = if text.contains("20010000") { "data" } else if text.contains("no memory") { "memory" } else if text.contains("Present") { "device" } else { "engine" };
        if let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() { if let Some(o) = &mut m.out { let _ = o.finish_with(time(), hsim::END_REASON_ERROR); } }
        say(Event::Error { code, text: format!("loop {}: {text}; in {}", super::LOOP, chain.join(" < ")) });
        disk::clean();
    }
    super::sound::ends();
    if let Some(end) = AT_THE_END { end() }
    ExitThread(3)
}

/// The replay's two readers (engine_lab.py, READERS): the players' commands of a loop into a list, and the recorded checks.
pub const READERS: [u32; 2] = [0x1323cc0, 0x1324000];
pub static mut READ: [Option<&'static Port>; 2] = [None; 2];
static mut RECORDED: bool = true;
/// Whose commands of the replay are listened to, a bit a player; none: RECORDED is false.
static mut HEARD: u16 = u16::MAX;
pub unsafe fn is_heard(player: u8) -> bool { HEARD >> (player & 15) & 1 != 0 }
/// What stays of the replay when its commands are not listened to: what each player has selected (0x3001c) and his control groups (0x3001d).
/// The commands of the replay go to the selected units, so without them nobody would move when it is listened to again.
/// And what the client itself reports, no order of anybody's: the loading is done (0x30005), the options (0x30007), how long the sounds last
/// (0x30038), a mark of a scene and its end (0x30061, 0x30062), and that a button is up again (0x30067), else the order it was held for would be
/// given anew for ever. The map's script waits for them: without them Try Mode 2.0 makes no hero.
const STILL_HEARD: [u32; 8] = [0x3001c, 0x3001d, 0x30005, 0x30007, 0x30038, 0x30061, 0x30062, 0x30067];
/// Of the players nobody listens to all others are taken out of the loop's list, the way the frame (0x132a9c0) goes through it.
pub unsafe fn events(args: &[u64]) -> u64 {
    if super::rewind::BUSY { return (READ[0].unwrap().run)(args) } // read again up to the point
    if HEARD != u16::MAX {
        let client = img(super::FRAME_OBJECT);
        let (mut list, mut one) = (0u64, 0u64);
        let (all, taken) = (&mut list as *mut u64 as u64, &mut one as *mut u64 as u64);
        call(Place::Rva(0x20e8d60), &[all]);
        (READ[0].unwrap().run)(&[args[0], args[1], all]);
        while r64(all) != 0 {
            w64(taken, 0);
            call(Place::Rva(0x20e8e10), &[all, taken]);
            let m = r64(taken);
            if m == 0 { break }
            // whose it is, as the client itself finds it by the number of the user (+0x110 of its table)
            let heard = |user: u8| HEARD >> (call(Place::Address(r64(r64(client) + 0x110)), &[client, user as u64]) as u8 & 15) & 1 != 0;
            if STILL_HEARD.contains(&r32(m + 0x10)) && r32(m + 0x10) != 0x30067 || RECORDED && heard(r8(m + 0x29)) { call(Place::Rva(0x20e8f00), &[args[2], m]); }
            call(Place::Address(r64(r64(m + 0x18) + 0x18)), &[m + 0x18]);
        }
        call(Place::Rva(0x20e8d70), &[all]);
        if RECORDED { tactics::heard(args[2]) }
        return 1
    }
    let result = (READ[0].unwrap().run)(args);
    tactics::heard(args[2]);
    result
}
/// The recorded checks hold as long as nobody else has a hand in the match: afterwards they would stop it.
static mut CHECKED: bool = true;
pub unsafe fn checks(args: &[u64]) -> u64 { if super::rewind::BUSY || RECORDED && CHECKED { (READ[1].unwrap().run)(args) } else { 1 } }

const FRAME_OBJECT: u64 = super::FRAME_OBJECT;
/// `66e1c0(part)`: the pictures' time, that part past the last loop.
const PICTURE: u32 = 0x66e1c0;
const SECOND: f64 = 16.0;
/// Pictures a second at most.
const PICTURES: f64 = 60.0;

/// A match played with others: what is still to come of it. `lead`: how far the frames that are here are ahead of the picture, evened out; `wants`:
/// how far they should be, in loops; `dry`: since when the next one is waited for.
struct Along { ear: Ear, round: u32, frames: VecDeque<(u32, Vec<Act>)>, lead: f64, wants: f64, dry: Option<Instant> }
struct Match { follow: Option<Along>, stream: String, out: Option<hsim::HsimWriter<Tape>>, wrote: u64, variant: u32, playing: bool, speed: f64, clock: f64, over: bool, sandbox: bool, ms: f64,
    /// what is still to be done at its loop, in order; what was done
    ahead: VecDeque<(u32, Command)>, done: Vec<(u32, Command)>,
    /// a loop to go to, what came meanwhile, what was done after the point it goes on from
    goal: Option<u32>, told: u8, from: u32, held: VecDeque<Command>, again: VecDeque<(u32, Command)>,
    points: Vec<Point>, point: bool,
    /// heroes of a placement that is being opened
    due: Vec<Due> }
/// A hero of a placement: the loop of the opening; how many units had been placed; the loop at which it stood; what makes it as it was, and
/// how long after that (the talents are chosen one a loop, 6 loops after it stands).
#[derive(Clone)]
struct Due { at: u32, player: u8, from: usize, stood: Option<u32>, wait: u32, then: Vec<Command> }
/// What the engine does not know about a point it can be taken back to (rewind.rs).
#[derive(Clone)]
struct Point { at: u32, wrote: u64, due: Vec<Due>, facts: Option<super::facts::Kept>, combat: Option<super::combat::Kept>, tactics: tactics::Kept, heard: u16, checked: bool }
/// The stream's file. One that goes on is not begun again: the header is passed over.
struct Tape { file: std::io::BufWriter<std::fs::File>, pass: usize }
impl std::io::Write for Tape {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let over = self.pass.min(bytes.len());
        self.pass -= over;
        self.file.write_all(&bytes[over..])?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { self.file.flush() }
}
static mut MATCH: Option<Match> = None;
/// For the entry with lines: a match is open; one has been.
static mut IS_OPEN: bool = false;
static mut OPENED: bool = false;
unsafe fn time() -> u32 { r32(super::game() + 0x64) }

/// The client has started: from here on the commands lead.
pub unsafe fn serve() -> ! {
    super::kernel::has_started();
    super::RUN = None;
    TIMES.0 = std::env::var_os("PLAY_TIMES").is_some();
    say(Event::Started);
    let (mut last, mut next) = (Instant::now(), Instant::now());
    let mut waiting: VecDeque<(u32, Command)> = Default::default();
    loop {
        // commands, between two pictures
        loop {
            let from = (*std::ptr::addr_of!(COMMANDS)).as_ref().unwrap();
            let idle = (*std::ptr::addr_of!(MATCH)).as_ref().map_or(true, |m| !DRAWS && !screen::ON && m.goal.is_none() && (!m.playing || m.over));
            let got = if idle { from.recv_timeout(Duration::from_secs(3600)).map_err(|e| e == RecvTimeoutError::Disconnected) } else { from.try_recv().map_err(|e| e == TryRecvError::Disconnected) };
            match got {
                Ok((Some(at), c)) => match (*std::ptr::addr_of_mut!(MATCH)).as_mut() { Some(m) => { let k = m.ahead.partition_point(|x| x.0 <= at); m.ahead.insert(k, (at, c)) } None => waiting.push_back((at, c)) },
                Ok((None, c)) => {
                    let opens = matches!(c, Command::Open { .. });
                    let beside = if let Command::Open { replay, .. } = &c { beside(replay) } else { None };
                    obey(c);
                    if screen::ON && (*std::ptr::addr_of!(MATCH)).is_some() { super::kernel::real_ones_go_on() }
                    if opens { last = Instant::now(); if let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() { m.ahead.extend(waiting.drain(..)); if let Some(lines) = beside { m.ahead.extend(lines); m.ahead.make_contiguous().sort_by_key(|x| x.0); obey(Command::Recorded(false)) } } }
                }
                Err(true) => { super::counted(); close(); disk::clean(); broken_off() }
                Err(false) => if !idle { break },
            }
        }
        let now = Instant::now();
        // the match goes on by the time the picture was due at, not by when its turn came: the way between two pictures is even
        let due = if screen::ON { next.min(now) } else { now };
        let passed = due.saturating_duration_since(last).as_secs_f64();
        last = last.max(due);
        let passed = if super::show::dance::filmed() { 1.0 / super::show::dance::A_SECOND } else { passed };
        let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { continue };
        if let Some(to) = m.goal {
            let until = now + Duration::from_millis(100);
            let from = super::LOOP;
            while super::LOOP < to && Instant::now() < until { if !tick() { break } }
            let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { continue };
            let there = super::LOOP >= to || m.over;
            let percent = if there { 100 } else { ((super::LOOP - m.from) * 100 / (to - m.from).max(1)) as u8 };
            if std::mem::replace(&mut m.told, percent) != percent || there { say(Event::Seeking { to, percent }) }
            if there {
                if CHECKED && RECORDED && m.follow.is_none() && !m.over && super::LOOP == to && super::rewind::pin(to) {
                    remember(m);
                    println!("pinned replay loop {to}");
                }
                (m.goal, m.clock) = (None, super::LOOP as f64); // else the match stands until the clock has gone the same way
                state();
                while let Some(c) = (*std::ptr::addr_of_mut!(MATCH)).as_mut().and_then(|m| m.held.pop_front()) { obey(c) }
            }
            // what a picture does with the actors that are done, else they gather: the longer the way, the slower the loops
            if screen::ON { super::surface::PART = 0.0; picture(0.0, ((super::LOOP - from) as u64 * 125 / 2).max(1)); }
            last = Instant::now();
            continue
        }
        if m.follow.is_some() { along(passed, now) } else if m.playing && !m.over {
            if m.speed.is_infinite() { tick(); } else {
                // the loops that are due; when they take longer than they last, the pictures become fewer first, then the match is late
                m.clock += passed.min(0.25) * SECOND * m.speed;
                let (until, began) = (now + Duration::from_millis(200), super::surface::now());
                while (super::LOOP + 1) as f64 <= (*std::ptr::addr_of!(MATCH)).as_ref().unwrap().clock {
                    if !tick() { break }
                    super::kernel::audio_slice();
                    if Instant::now() > until { break }
                }
                super::surface::worked(0, began);
            }
        }
        let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { continue };
        if m.speed.is_infinite() || m.over || m.clock > super::LOOP as f64 + 1.0 { m.clock = m.clock.min(super::LOOP as f64 + 0.999).max(super::LOOP as f64) }
        if screen::ON {
            // how much of the match went by for the picture, in ms: the camera and the interface go on by it
            m.ms += if m.speed.is_infinite() { 62.0 } else if m.playing { passed.min(0.25) * 1000.0 } else { passed.min(0.25) * 1000.0 };
            let ms = m.ms.floor();
            m.ms -= ms;
            super::surface::PART = (m.clock - super::LOOP as f64).clamp(0.0, 1.0) as f32;
            super::surface::camera::goes_on(m.clock);
            let began = super::surface::now();
            let (part, since) = (m.clock - super::LOOP as f64, Instant::now());
            super::kernel::real_ones_go_on();
            picture(part, ms as u64);
            super::surface::eyes::main_took(since);
            if !m.speed.is_infinite() && !super::show::dance::filmed() { super::surface::eyes::picture(|| picture(part, 0)) }
            super::sound::QUIET.store(m.speed.is_infinite(), std::sync::atomic::Ordering::Relaxed);
            super::sound::goes_on(ms as u32); super::kernel::real_ones_go_on();
            super::surface::worked(1, began);
            if TIMES.0 { took(now); super::sound::report() }
            if (m.speed.is_infinite() || super::show::dance::filmed()) && m.playing { next = Instant::now(); continue }
            // a picture with a loop of the match before it takes longer than there is: the next ones make up for it, up to one picture
            let one = Duration::from_secs_f64(1.0 / PICTURES);
            next = (next + one).max(Instant::now() - one);
            // The virtual mixer shares engine state and cannot run concurrently
            // with a tick. Service it during the frame budget instead of making
            // its deadlines wait for the next render.
            loop {
                let left = next.saturating_duration_since(Instant::now());
                if left <= Duration::from_millis(4) { std::thread::sleep(left); break }
                std::thread::sleep(Duration::from_millis(4));
                super::kernel::audio_slice();
            }
        } else if m.playing && !m.speed.is_infinite() { std::thread::sleep(Duration::from_millis(2)) }
    }
}
/// The clock of a match played with others. The frames come sixteen a second, now sooner, now later: the picture stays as far behind the last one
/// as this unevenness asks for, and goes a little slower or faster to get there. Whoever is far behind goes as fast as he can.
unsafe fn along(passed: f64, now: Instant) {
    const FAR: f64 = 8.0;
    /// A longer wait is no unevenness of the way: the match stands.
    const STANDS: Duration = Duration::from_millis(500);
    let m = (*std::ptr::addr_of_mut!(MATCH)).as_mut().unwrap();
    let f = m.follow.as_mut().unwrap();
    let lead = super::LOOP as f64 + f.frames.len() as f64 - m.clock;
    let until = now + Duration::from_millis(100);
    let began = super::surface::now();
    if lead > FAR {
        let few = 1 + f.wants as usize;
        while (*std::ptr::addr_of!(MATCH)).as_ref().and_then(|m| m.follow.as_ref()).is_some_and(|f| f.frames.len() > few) && Instant::now() < until && tick() {}
        let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return };
        m.clock = super::LOOP as f64;
        if let Some(f) = &mut m.follow { (f.lead, f.dry) = (f.wants, None) }
        super::surface::worked(0, began);
        return
    }
    f.lead += (lead - f.lead) * passed.min(1.0);
    m.clock += passed.min(0.25) * SECOND * (1.0 + 0.1 * (f.lead - f.wants)).clamp(0.9, 1.25);
    let mut dry = false;
    while !dry && (super::LOOP + 1) as f64 <= m.clock && Instant::now() < until { dry = !tick() }
    super::surface::worked(0, began);
    let Some(f) = &mut m.follow else { return };
    if dry { f.dry.get_or_insert(now); } else if f.dry.take_if(|_| (super::LOOP + 1) as f64 > m.clock).is_some_and(|since| now - since < STANDS) { f.wants = (f.wants + 0.25).min(4.0) }
    f.wants = (f.wants - passed * 0.01).max(0.0);
    m.clock = m.clock.min(super::LOOP as f64 + 0.999);
}
/// PLAY_TIMES=1: after every sixty pictures how long they took, in ms: the middle one and the slowest tenth, with the loops between them.
static mut TIMES: (bool, Vec<f32>) = (false, Vec::new());
unsafe fn took(since: Instant) {
    let t = &mut (*std::ptr::addr_of_mut!(TIMES)).1;
    t.push(since.elapsed().as_secs_f32() * 1000.0);
    if t.len() < 60 { return }
    t.sort_by(f32::total_cmp);
    println!("TIMES loop {} middle {:.1} slow {:.1}", super::LOOP, t[30], t[54]);
    t.clear();
}
unsafe fn broken_off() -> ! {
    #[link(name = "kernel32")] extern "system" { fn ExitThread(code: u32) -> !; }
    super::sound::ends();
    if let Some(end) = AT_THE_END { end() }
    ExitThread(0)
}
/// One picture, `part` of a loop behind the last one. The engine's clock stands there meanwhile and is back when the next loop begins.
unsafe fn picture(part: f64, ms: u64) {
    let part = part.clamp(0.0, 1.0) as f32;
    let m = system::machine();
    let (tick, filetime) = (m.tick, m.filetime);
    system::advance((part * 62.0) as u32);
    super::anim::picture();
    XMM[0] = part.to_bits() as u128;
    call(Place::Rva(PICTURE), &[]);
    super::surface::person::done();
    super::kernel::real_ones_go_on();
    screen::frame(ms);
    let m = system::machine();
    (m.tick, m.filetime) = (tick, filetime);
}

/// One loop of the match, exactly as `run` of mod.rs goes: false when it goes no further.
unsafe fn tick() -> bool {
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return false };
    let mut said = Vec::new();
    if let (Some(f), None) = (&mut m.follow, m.goal) {
        while f.frames.front().is_some_and(|x| x.0 < super::LOOP) { f.frames.pop_front(); }
        if f.frames.front().is_none_or(|x| x.0 != super::LOOP) { return false }
        said = f.frames.pop_front().unwrap().1;
    }
    while m.again.front().is_some_and(|c| c.0 <= super::LOOP) { let (_, c) = m.again.pop_front().unwrap(); done(c) }
    for a in said {
        // everybody finds the same here: whose the units are is a part of the match
        let Some(c) = (if a.by == 0 { Some(a.what) } else { tactics::his(a.by, a.what) }) else { continue };
        QUIET = !a.mine;
        done(c);
        QUIET = false;
    }
    if screen::ON { super::kernel::real_ones_go_on() }
    let at = super::LOOP;
    while m.ahead.front().is_some_and(|c| c.0 <= super::LOOP) { let (_, c) = m.ahead.pop_front().unwrap(); begin(c); if (*std::ptr::addr_of!(MATCH)).is_none() { return false } }
    if super::LOOP != at { return false } // taken back
    arrive();
    tactics::before();
    let object = img(FRAME_OBJECT);
    let before = time();
    for still in 0.. {
        if still == 64 { // no step for 64 frames: the replay is over
            m.over = true;
            if let Some(o) = &mut m.out { let _ = o.finish_with(time(), hsim::END_REASON_REPLAY_ENDED); }
            say(Event::End(super::LOOP));
            return false;
        }
        w32(object + 0x1d878, 0); // the time that has gathered: one step for every call of the frame
        if !RECORDED { w32(object + 0x1d938, 0) } // "the replay is at its end": it is not listened to
        call(Place::Rva(super::FRAME), &[object, 62]);
        if screen::ON { super::kernel::real_ones_go_on() }
        system::next_frame();
        if time() != before { break }
    }
    super::LOOP = time() >> 8;
    let (sum, flags) = (r32(object + 0xa13c4), (r8(object + 0x79) != 0) as u32);
    let rows = if m.out.is_none() && m.follow.is_none() && !super::combat::fights() { Vec::new() } else { units(m.variant) };
    m.wrote += (hsim::FRAME_HEADER_SIZE + rows.len()) as u64;
    if m.out.as_mut().is_some_and(|o| o.push_frame(time(), sum, flags, &rows).is_err()) { super::stop("the stream cannot be written") }
    super::facts::after(&m.stream, super::LOOP);
    super::combat::after(&m.stream, super::LOOP, &rows);
    if std::mem::replace(&mut m.point, false) {
        remember(m);
    }
    if let (Some(f), None, 0) = (&m.follow, m.goal, super::LOOP % 16) {
        let sum = rows.iter().chain(&sum.to_le_bytes()).fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
        (f.ear.0)(Told::Stood { round: f.round, at: super::LOOP, sum });
    }
    true
}

unsafe fn close() {
    let Some(mut m) = (*std::ptr::addr_of_mut!(MATCH)).take() else { return };
    IS_OPEN = false;
    super::facts::finish();
    super::combat::finish();
    if let (Some(o), false) = (&mut m.out, m.over) { let _ = o.finish_with(time(), hsim::END_REASON_TICK_LIMIT); }
}
unsafe fn state() { if let Some(m) = (*std::ptr::addr_of!(MATCH)).as_ref() { say(Event::State { playing: m.playing, speed: m.speed }) } }
/// What changes the match: kept in the journal.
pub fn changes(c: &Command) -> bool { use Command::*; matches!(c, Arrange(_) | Recorded(_) | RecordedOf { .. } | Hero { .. } | Look { .. } | Skin { .. } | Unit { .. } | Decor { .. } | Undecor(_) | Light(_) | Camp { .. } | Asks { .. } | Remove(_) | Clear | Move { .. } | Owner { .. } | Unhook(_) | Lead { .. } | Vitals { .. } | Order { .. } | Held { .. } | Press { .. } | Jump(_) | Run { .. } | Waves(_) | Seed(_) | Level { .. } | Talent { .. } | Stacks { .. } | Ai { .. } | Mark { .. } | Behave { .. } | Buff { .. } | Strike { .. } | Cooldown { .. } | Charge { .. } | Slot { .. } | LifePercent { .. } | Refresh { .. } | Animate { .. }) }

/// LIVE_HEARD=1: what the client says and asks is printed with the loop it came at, for a match that went another way than its record.
pub unsafe fn told(what: impl FnOnce() -> String) {
    static mut WANTED: Option<bool> = None;
    if *(*std::ptr::addr_of_mut!(WANTED)).get_or_insert_with(|| std::env::var_os("LIVE_HEARD").is_some()) { println!("heard at {}: {}", super::LOOP, what()) }
}
unsafe fn obey(c: Command) {
    use Command::*;
    told(|| line(&c));
    if let Open { replay, stream } = &c { return enter(replay, stream) }
    if let Camera(view) = c { (super::surface::camera::WANTED, super::surface::camera::GLIDE) = (view, None); return }
    if let Eyes(views) = c { return super::surface::eyes::set(views) }
    if let Glide(from, until, to) = c { super::surface::camera::GLIDE = Some((from as f64, until as f64, None, to)); return }
    if let Size(w, h) = c { if (64..=8192).contains(&w) && (64..=8192).contains(&h) { screen::resize(w, h) } return }
    if let Panels(lines) = c { return screen::hide(lines) }
    if let Watch(player) = c { super::watched::WANTED = player; return }
    if let BothSights(on) = c { super::watched::BOTH_SIGHTS = on; return }
    if let Names(names) = c { return super::nicks::set(names) }
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return refuse("no match is open") };
    if let Now(file) = c {
        if m.goal.is_some() { m.held.push_back(Now(file)); return }
        let mut all = super::LOOP.to_le_bytes().to_vec();
        all.extend_from_slice(&units(m.variant));
        if let Err(e) = std::fs::write(&file, all) { refuse(format!("{}: {e}", file.display())) }
        return
    }
    if let Branch(text) = c {
        if m.goal.is_some() { m.held.push_back(Branch(text)); return }
        written_down(m);
        let name = text.split('\t').next().unwrap_or("").to_owned();
        match super::branch::make(&text, lives) { Ok(id) => println!("LIVE branch {id} {name}"), Err(e) => refuse(e) }
        return
    }
    if let Follow(ear) = c { if m.goal.is_some() { m.held.push_back(Follow(ear)) } else { follow(ear) } return }
    if m.follow.is_some() { return wish(c) }
    if m.goal.is_some() && (changes(&c) || matches!(c, Key(..) | Mouse { .. } | Journal { .. } | Arena { .. })) { m.held.push_back(c); return }
    begin(c)
}
/// From here on the match goes another way than the one it was taken back from.
unsafe fn another_way(m: &mut Match, from: u32) {
    m.again.retain(|c| c.0 < from);
    m.points.retain(|p| p.at <= from);
    super::rewind::forget(from);
}
/// A match played with others, or alone again.
unsafe fn follow(ear: Option<Ear>) {
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return };
    if m.follow.take().is_none() && ear.is_none() { return } // it was nobody's but ours
    if let Some(ear) = ear {
        another_way(m, super::LOOP);
        m.again.clear();
        m.ahead.clear();
        // what has been done at the loop where it stands belongs to that loop's frame, which nobody would get: it goes by first
        if m.done.last().is_some_and(|d| d.0 == super::LOOP) && !tick() { return (ear.0)(Told::Lost("the match goes no further".into())) }
        (ear.0)(Told::History { at: super::LOOP, done: m.done.clone() });
        (m.speed, m.over) = (1.0, false);
        m.follow = Some(Along { ear, round: 0, frames: VecDeque::new(), lead: 0.0, wants: 0.5, dry: None });
    }
    (m.playing, m.clock) = (m.follow.is_some(), super::LOOP as f64);
    state();
}
/// What is said in a match played with others: its frames, and what is wished for in it. When it goes by and how fast is not decided here.
unsafe fn wish(c: Command) {
    use Command::*;
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return };
    let Some(f) = &mut m.follow else { return };
    match c {
        Frame { at, done } => f.frames.push_back((at, done)),
        Back { to, round } => {
            f.round = round;
            f.frames.retain(|x| x.0 < to);
            if super::LOOP > to {
                if let Err(text) = seek(to) { let _ = m.follow.take().map(|f| (f.ear.0)(Told::Lost(text))); return }
            } else if m.goal.is_some_and(|g| g > to) { m.goal = Some(to) }
            another_way(m, to);
        }
        Play | Pause | Speed(_) | Seek(_) | Recorded(_) | RecordedOf { .. } | Journal { save: false, .. } => {}
        c if m.goal.is_some() && (changes(&c) || matches!(c, Arena { .. } | Key(..) | Mouse { .. })) => {} // on its way back: it was meant for the old round
        c if changes(&c) || matches!(c, Arena { save: false, .. }) => {
            let c = if let Arena { file, .. } = &c { match placement(file) { Ok(all) => Arrange(all), Err(e) => return refuse(e) } } else { c };
            match tactics::quietly(|| tactics::settled(c)) {
                c @ Press { .. } => if let Err(e) = tactics::quietly(|| tactics::act(c)) { refuse(e) }, // why it cannot be pressed
                c => (f.ear.0)(Told::Wish(c)),
            }
        }
        Experience(_) => tactics::quietly(|| act(c)),
        c => act(c),
    }
}
fn placement(file: &Path) -> Result<Vec<Command>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    text.lines().filter(|l| !l.trim().is_empty()).map(|l| parse(l).map(|(_, c)| c)).collect()
}
/// A command at the loop where the match stands.
unsafe fn begin(c: Command) {
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return refuse("no match is open") };
    let c = if let Command::Arena { save: false, file } = &c { match placement(file) { Ok(all) => Command::Arrange(all), Err(e) => return refuse(e) } } else { c };
    if changes(&c) { m.again.clear(); another_way(m, super::LOOP) }
    act(c)
}
unsafe fn act(c: Command) { done(tactics::quietly(|| tactics::settled(c))) }
/// A command in which nothing depends on the picture any more.
unsafe fn done(c: Command) {
    use Command::*;
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return };
    // Returning after a clean rewind still truncates future orders in begin(), but leaves checks enabled.
    if changes(&c) && !(matches!(c, Recorded(true)) && CHECKED && HEARD == u16::MAX) { CHECKED = false; m.done.push((super::LOOP, c.clone())) }
    match c {
        Play | Pause => { m.playing = matches!(c, Play); state() }
        Asked(ask) => { let what = format!("{ask:?}"); let told = tactics::quietly(|| super::surface::look::tell(ask, screen::SIZE)); println!("asked at {}: {what} = {}", super::LOOP, format!("{told:?}").chars().take(300).collect::<String>()) }
        Speed(x) => { m.speed = if x.is_infinite() { x } else { x.clamp(0.25, 8.0) }; m.clock = m.clock.max(super::LOOP as f64); state() }
        Key(k, down) => screen::key(k, down),
        Close => close(),
        Seek(to) => if let Err(text) = seek(to) { say(Event::Error { code: "seek", text }) },
        Recorded(_) | RecordedOf { .. } => {
            let before = HEARD;
            HEARD = match c { RecordedOf { player: 16.., .. } => return refuse("players go from 1 to 15"), RecordedOf { player, on } => HEARD & !(1 << player) | (on as u16) << player, Recorded(on) => if on { u16::MAX } else { 0 }, _ => HEARD };
            RECORDED = HEARD != 0;
            m.sandbox = !RECORDED;
            for player in (1..=15u8).filter(|player| (before & !HEARD) >> player & 1 != 0) { tactics::quietly(|| tactics::buttons_up(player)) }
            if !RECORDED { m.over = false }
        }
        Journal { save: true, file } => {
            let text: String = m.done.iter().map(|(at, c)| format!("@{at} {}\n", line(c))).collect();
            if let Err(e) = std::fs::write(&file, text) { refuse(format!("{}: {e}", file.display())) }
        }
        Journal { file, .. } => match std::fs::read_to_string(&file) {
            Ok(text) => for l in text.lines().filter(|l| !l.trim().is_empty()) {
                match parse(l) { Ok((at, c)) => { let at = at.unwrap_or(0); if at >= super::LOOP { m.ahead.push_back((at, c)) } } Err(e) => refuse(e) }
            },
            Err(e) => refuse(format!("{}: {e}", file.display())),
        },
        Arena { save: true, file } => {
            let lines: String = tactics::quietly(|| tactics::arena()).iter().map(|c| line(c) + "\n").collect();
            if let Err(e) = std::fs::write(&file, lines) { refuse(format!("{}: {e}", file.display())) }
        }
        Arrange(all) => arrange(all),
        Skin { player, skin } => {
            let (all, with) = tactics::quietly(|| (tactics::arena(), tactics::of_one_body(player)));
            if with.contains(&player) { put(with.iter().flat_map(|p| anew(&all, *p, &skin)).collect()) } else { refuse(format!("player {player} has no living hero")) }
        }
        c => if let Err(e) = tactics::act(c) { refuse(e) },
    }
}
/// A placement (`tactics::arena`) in place of what stands. The journal has it as the one command it is: what of it is done later (`Due`) comes of
/// itself again when the match has been taken back.
unsafe fn arrange(all: Vec<Command>) {
    use Command::*;
    let act = |c: Command| if let Err(e) = tactics::act(c) { refuse(e) };
    act(Clear);
    put(all);
}
/// What of a placement makes this player's hero, in this skin.
fn anew(all: &[Command], player: u8, skin: &str) -> Vec<Command> {
    use Command::*;
    let (mut his, mut is_his, mut mount) = (Vec::new(), false, HIS_MOUNT.to_owned());
    for c in all {
        match c {
            Look { player: of, mount: on, .. } => { is_his = false; if *of == player { mount = on.clone() } }
            Hero { player: of, .. } => is_his = *of == player,
            Unit { .. } => is_his = false,
            _ => {}
        }
        if is_his { his.push(c.clone()) }
    }
    his.insert(0, Look { player, skin: skin.to_owned(), mount });
    his
}
unsafe fn put(all: Vec<Command>) {
    use Command::*;
    let act = |c: Command| if let Err(e) = tactics::act(c) { refuse(e) };
    let placed = || (*std::ptr::addr_of!(PLACED)).len();
    // what is upon them comes when the last hero stands: it may be another one's, and its time runs from then
    let last = all.iter().filter_map(|c| if let Hero { talents, .. } = c { Some(talents.len() as u32) } else { None }).max().unwrap_or(0) + 7 + 4;
    let mut all = all.into_iter().peekable();
    while let Some(c) = all.next() {
        let then: (Vec<Command>, Vec<Command>) = std::iter::from_fn(|| all.next_if(|c| !matches!(c, Hero { .. } | Look { .. } | Unit { .. }))).partition(|c| !matches!(c, Buff { .. } | Strike { .. } | Cooldown { .. } | Charge { .. }));
        let (then, upon) = then;
        let from = placed();
        if let Hero { player, talents, .. } = &c {
            let due = Due { at: super::LOOP, player: *player, from, stood: None, wait: 7 + talents.len() as u32, then };
            let late = Due { at: super::LOOP, player: *player, from, stood: None, wait: last, then: upon };
            act(c);
            let due_all = &mut (*std::ptr::addr_of_mut!(MATCH)).as_mut().unwrap().due;
            due_all.push(due);
            if !late.then.is_empty() { due_all.push(late) }
        } else {
            act(c);
            if placed() > from { let tag = PLACED[from]; for c in then.into_iter().chain(upon) { act(its(c, tag)) } }
        }
    }
}
/// In a placement 0 is the unit made last.
fn its(c: Command, tag: u32) -> Command {
    use Command::*;
    match c { Move { unit: 0, at, facing } => Move { unit: tag, at, facing }, Vitals { unit: 0, life, energy } => Vitals { unit: tag, life, energy },
        Buff { unit: 0, name, by, count, lasts } => Buff { unit: tag, name, by, count, lasts }, Strike { unit: 0, effect, by } => Strike { unit: tag, effect, by },
        Cooldown { unit: 0, link, left } => Cooldown { unit: tag, link, left }, Charge { unit: 0, link, used, left } => Charge { unit: tag, link, used, left }, c => c }
}
unsafe fn arrive() {
    let m = (*std::ptr::addr_of_mut!(MATCH)).as_mut().unwrap();
    let act = |c: Command| if let Err(e) = tactics::act(c) { refuse(e) };
    for mut d in std::mem::take(&mut m.due) {
        let tag = tactics::hero_of(d.player).ok().filter(|t| (*std::ptr::addr_of!(PLACED)).iter().skip(d.from).any(|p| p == t));
        if let (None, Some(_)) = (d.stood, tag) { d.stood = Some(super::LOOP) }
        match (d.stood, tag) {
            (Some(s), Some(tag)) if super::LOOP >= s + d.wait => for c in d.then { act(its(c, tag)) },
            (Some(_), None) => {} // it is gone already
            (None, _) if super::LOOP > d.at + 40 => {} // the script made none, and said so
            _ => m.due.push(d),
        }
    }
}
unsafe fn remember(m: &mut Match) {
    let present = super::rewind::points();
    m.points.retain(|p| p.at != super::LOOP && present.contains(&p.at));
    m.points.push(Point { at: super::LOOP, wrote: m.wrote, due: m.due.clone(), facts: super::facts::keep(), combat: super::combat::keep(), tactics: tactics::keep(), heard: HEARD, checked: CHECKED });
}
/// A point the engine has just made; the rest is kept when the loop is over.
pub unsafe fn point(_: u32) { if let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() { m.point = true } }
/// The decorations that stand after these commands, each as it is by now.
fn decorations(done: &[(u32, Command)]) -> Vec<Command> {
    use Command::*;
    fn one(all: &mut std::collections::BTreeMap<u32, Command>, c: &Command) {
        match c {
            Clear => all.clear(),
            Arrange(these) => { all.clear(); these.iter().for_each(|c| one(all, c)) }
            Undecor(id) => drop(all.remove(id)),
            Decor { id, kind, at, facing, scale, height, .. } if kind.is_empty() => {
                if let Some(Decor { at: a, facing: f, scale: s, height: h, .. }) = all.get_mut(id) { (*a, *f, *s, *h) = (*at, *facing, *scale, *height) }
            }
            Decor { id, .. } => drop(all.insert(*id, c.clone())),
            _ => {}
        }
    }
    let mut all = std::collections::BTreeMap::new();
    done.iter().for_each(|(_, c)| one(&mut all, c));
    all.into_values().collect()
}
/// Forward: the loops up to there. Back: the last point before it, and the loops from there, with what was done in them.
unsafe fn seek(to: u32) -> Result<(), String> {
    let m = (*std::ptr::addr_of_mut!(MATCH)).as_mut().ok_or("no match is open")?;
    if to < super::LOOP {
        let point = m.points.iter().filter(|p| p.at <= to).max_by_key(|p| p.at).cloned().ok_or(format!("there is no point before loop {to}"))?;
        let began = Instant::now();
        if screen::ON { super::watched::before_the_way_back() }
        super::combat::before_the_way_back();
        let at = super::rewind::back(point.at).ok_or(format!("the game has no point at loop {}", point.at))?;
        super::LOOP = time() >> 8;
        if at != point.at || super::LOOP != at { return Err(format!("the game went to loop {} (point {at}) and not to {}", super::LOOP, point.at)) }
        println!("back at loop {at}, {:.2} s", began.elapsed().as_secs_f32());
        let failed = |e: std::io::Error| format!("the stream cannot be taken back: {e}");
        let mut tape = m.out.take().ok_or("no stream")?.into_inner();
        tape.flush().map_err(failed)?;
        tape.file.get_ref().set_len(point.wrote).map_err(failed)?;
        tape.file.seek(SeekFrom::Start(point.wrote)).map_err(failed)?;
        tape.pass = hsim::HSIM_HEADER_SIZE;
        m.out = Some(hsim::HsimWriter::new(tape, m.variant).map_err(failed)?);
        m.wrote = point.wrote;
        if let Some(f) = point.facts { super::facts::back(f).map_err(failed)? }
        if let Some(c) = point.combat { super::combat::back(c).map_err(failed)? }
        tactics::back(point.tactics);
        m.due = point.due;
        (HEARD, RECORDED, CHECKED, m.over) = (point.heard, point.heard != 0, point.checked, false);
        let k = m.done.partition_point(|d| d.0 < at);
        // the units come out of the point, the decorations do not: those of the loops before it are made anew
        for c in decorations(&m.done[..k]) { if let Err(e) = tactics::act(c) { refuse(e) } }
        for c in m.done.drain(k..).rev() { m.again.push_front(c) }
        m.clock = at as f64;
    }
    (m.goal, m.told, m.from) = (Some(to), 0, super::LOOP);
    say(Event::Seeking { to, percent: 0 });
    Ok(())
}
unsafe fn enter(replay: &Path, stream: &Path) {
    close();
    let error = |code, text: String| say(Event::Error { code, text });
    if let Err(e) = std::fs::File::open(replay) { return error("replay", format!("{}: {e}", replay.display())) }
    say(Event::Opening(0));
    let began = Instant::now();
    (HEARD, RECORDED, super::LOOP, screen::TAKEN) = (u16::MAX, true, 0, u32::MAX);
    CHECKED = true;
    tactics::forget();
    open::replay(&replay.display().to_string());
    let stream = stream.display().to_string();
    if let Err(e) = std::fs::write(format!("{stream}.types.json"), unit_types()) { return error("replay", format!("{stream}: {e}")) }
    let variant = r32(img(0x3366118));
    super::combat::OVER = 0;
    // PLAY_STREAM=0: where everybody stood is not kept, for many matches in a row
    let out = if std::env::var("PLAY_STREAM").as_deref() == Ok("0") { None } else {
        let tape = std::fs::File::create(&stream).and_then(|f| hsim::HsimWriter::new(Tape { file: std::io::BufWriter::new(f), pass: 0 }, variant));
        match tape { Ok(o) => Some(o), Err(e) => return error("replay", format!("{stream}: {e}")) }
    };
    super::LOOP = time() >> 8;
    println!("the replay is open, {:.1} s", began.elapsed().as_secs_f32());
    MATCH = Some(Match { follow: None, stream, out, wrote: hsim::HSIM_HEADER_SIZE as u64, goal: None, told: 0, from: 0, held: VecDeque::new(), again: VecDeque::new(), points: Vec::new(), point: false, variant, playing: false, speed: 1.0, clock: super::LOOP as f64, over: false, sandbox: false, ms: 0.0, ahead: Default::default(), done: Vec::new(), due: Vec::new() });
    let client = img(FRAME_OBJECT);
    let loops = call(Place::Address(r64(r64(client) + 0x230)), &[client]) as u32; // the replay's length, as the frame itself asks for it
    (IS_OPEN, OPENED) = (true, true);
    say(Event::Ready { loops });
    state();
}

/// A command as a line of text: what the journal and draw_play.exe --live have. `@LOOP` before it: at the beginning of that loop.
pub fn line(c: &Command) -> String {
    use Command::*;
    let tags = |u: &[u32]| u.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(",");
    match c {
        Open { replay, stream } => format!("open\t{}\t{}", replay.display(), stream.display()),
        Play => "play".into(), Pause => "pause".into(), Close => "close".into(), Clear => "clear".into(),
        Speed(x) => format!("speed {x}"), Seek(l) => format!("seek {l}"), Size(w, h) => format!("size {w} {h}"), Glide(from, until, to) => format!("glide {from} {until} {}", to.line()), Camera(view) => format!("camera {}", view.map_or("game".into(), |v| v.line())), Eyes(all) => format!("eyes\t{}", all.iter().map(|v| v.line()).collect::<Vec<_>>().join("\t")), Key(k, d) => format!("key {k:x} {}", *d as u8),
        Panels(l) => format!("panels\t{}", l.join("\t")),
        Recorded(x) => format!("recorded {}", *x as u8),
        RecordedOf { player, on } => format!("recorded {player} {}", *on as u8),
        Hero { player, hero, at, level, talents } => format!("hero {player} {hero} {} {} {level} {}", at[0], at[1], talents.join(",")),
        Look { player, skin, mount } => format!("look {player} {} {}", if skin.is_empty() { "-" } else { skin }, if mount.is_empty() { "-" } else { mount }),
        Skin { player, skin } => format!("skin {player} {}", if skin.is_empty() { "-" } else { skin }),
        Unit { kind, player, at } => format!("unit {kind} {player} {} {}", at[0], at[1]),
        Asks { what, with } => format!("asks {what}{}", with.iter().map(|word| match word { Word::Whole(x) => format!(" w{x}"), Word::Part(x) => format!(" p{x}"), Word::Name(x) => format!(" n{x}"), Word::Unit(x) => format!(" u{x}") }).collect::<String>()),
        Decor { id, kind, variation, at, facing, scale, height } => format!("decor {id} {} {variation} {} {} {facing} {scale} {height}", if kind.is_empty() { "-" } else { kind }, at[0], at[1]),
        Undecor(id) => format!("undecor {id}"),
        Light(light) => format!("light {}", if light.is_empty() { "-" } else { light }),
        Camp { number, kinds, at, facing, first, again, capture, radius, leash, flag, posts } => {
            let posts: String = posts.iter().map(|p| format!(" {} {}", p[0], p[1])).collect();
            format!("camp {number} {} {} {} {} {facing} {first} {again} {capture} {radius} {leash} {} {}{posts}", kinds[0], kinds[1], at[0], at[1], flag[0], flag[1])
        }
        Remove(t) => format!("remove {t}"),
        Move { unit, at, facing } => format!("move {unit} {} {} {facing}", at[0], at[1]),
        Owner { unit, player } => format!("owner {unit} {player}"),
        Unhook(t) => format!("unhook {t}"),
        Lead { units, to } => format!("lead {} {} {}", tags(units), to[0], to[1]),
        Vitals { unit, life, energy } => format!("vitals {unit} {life} {energy}"),
        Level { player, level } => format!("level {player} {level}"),
        Talent { player, talent, on } => format!("talent {player} {talent} {}", *on as u8),
        Stacks { player, quest, count } => format!("stacks {player} {} {count}", if quest.is_empty() { "-" } else { quest }),
        Animate { unit, name } => format!("animate {unit} {}", if name.is_empty() { "-" } else { name }),
        Ai { player, on, difficulty } => format!("ai {player} {} {difficulty}", *on as u8),
        Mark { player, name, on } => format!("mark {player} {name} {}", *on as u8),
        Behave { player, how } => format!("behave {player} {how}"),
        Buff { unit, name, by, count, lasts } => format!("buff {unit} {name} {by} {count} {lasts}"),
        Strike { unit, effect, by } => format!("strike {unit} {effect} {by}"),
        Cooldown { unit, link, left } => format!("cooldown {unit} {link} {left}"),
        Charge { unit, link, used, left } => format!("charge {unit} {link} {used} {left}"),
        Slot { player, slot, left, charges } => format!("slot {player} {slot} {left} {charges}"),
        LifePercent { player, percent } => format!("lifepercent {player} {percent}"),
        Refresh { player } => format!("refresh {player}"),
        Watch(player) => format!("watch {player}"), BothSights(on) => format!("sights {}", *on as u8),
        Names(None) => "names".into(),
        Names(Some(all)) => format!("names\t{}", all.iter().map(|(player, name)| format!("{player}:{name}")).collect::<Vec<_>>().join("\t")),
        Mouse { at, button, down } => format!("mouse {} {} {button} {}", at[0], at[1], *down as u8),
        Order { units, ability, index, target, queued } => format!("order {} {} {index} {}{}", tags(units), if ability.is_empty() { "-" } else { ability },
            match target { Target::None => "none".into(), Target::Point(p) => format!("point {} {}", p[0], p[1]), Target::Place(p) => format!("place {} {} {}", p[0], p[1], p[2]), Target::Vector(a, b) => format!("vector {} {} {} {}", a[0], a[1], b[0], b[1]),
                Target::VectorPlace(a, b) => format!("drawn {} {} {} {} {} {}", a[0], a[1], a[2], b[0], b[1], b[2]), Target::Unit(t) => format!("unit {t}") }, if *queued { " queued" } else { "" }),
        Held { player, at } => at.map_or(format!("held {player}"), |at| format!("held {player} {} {} {}", at[0], at[1], at[2])),
        Jump(unit) => format!("jump {unit}"), Run { unit, on } => format!("run {unit} {}", *on as u8),
        Waves(x) => format!("waves {}", *x as u8),
        Experience(p) => format!("xp {p}"),
        Seed(x) => format!("seed {x}"),
        Branch(text) => format!("branch {text}"),
        Now(file) => format!("now {}", file.display()),
        Asked(a) => format!("ask {a:?}"),
        Press { player, slot, at } => format!("press {player} {slot} {}", if at.is_empty() { "-".into() } else { tags(at) }),
        Journal { save, file } => format!("journal\t{}\t{}", if *save { "save" } else { "load" }, file.display()),
        Arrange(all) => format!("arrange\t{}", all.iter().map(line).collect::<Vec<_>>().join("\t")),
        Follow(ear) => format!("follow {}", ear.is_some() as u8), Back { to, round } => format!("back {to} {round}"),
        Frame { at, done } => format!("frame {at} {}", done.iter().map(|a| format!("[{} {}]", a.by, line(&a.what))).collect::<String>()),
        Arena { save, file } => format!("arena\t{}\t{}", if *save { "save" } else { "load" }, file.display()),
    }
}
/// `$1`: the first unit that was placed since the match was opened.
static mut PLACED: Vec<u32> = Vec::new();
/// MATCH.lines beside a match that is opened: what is done in it and when, `@LOOP COMMAND` a line, `gates LOOP` and `hands TEXT` as PLAY_GATES and
/// PLAY_HANDS for this match alone. So a match of the bench (tools/aifight/show.py) is played over again in the client, to be looked at.
unsafe fn beside(replay: &Path) -> Option<Vec<(u32, Command)>> {
    static mut CHANGED: bool = false;
    let text = std::fs::read_to_string(replay.with_extension("lines")).ok();
    let word = |name: &str| text.as_ref().and_then(|t| t.lines().find_map(|l| l.strip_prefix(name)).map(|l| l.trim().to_owned()));
    tactics::gates_at(word("gates ").and_then(|x| x.parse().ok()));
    let hands = word("hands ");
    if hands.is_some() || CHANGED { tactics::hands_go_by(&hands.clone().unwrap_or_else(|| std::env::var("PLAY_HANDS").unwrap_or_default())) }
    CHANGED = hands.is_some();
    let text = text?;
    Some(text.lines().filter_map(|l| parse(l).ok()).filter_map(|(at, c)| Some((at?, c))).collect())
}
/// A command as a line of the trials has it.
pub fn read(text: &str) -> Result<Command, String> { parse(text).map(|x| x.1) }
fn parse(text: &str) -> Result<(Option<u32>, Command), String> {
    use Command::*;
    let text = text.trim_end_matches(['\r', '\n']);
    let (at, rest) = match text.strip_prefix('@') { Some(t) => { let (l, r) = t.split_once(' ').ok_or("a loop alone")?; (Some(l.parse().map_err(|_| "no loop")?), r) } None => (None, text) };
    let wrong = || format!("not understood: {text}");
    let tabs: Vec<&str> = rest.split('\t').collect();
    let w: Vec<&str> = rest.split_whitespace().collect();
    fn n<T: std::str::FromStr>(w: &[&str], k: usize) -> Result<T, String> { w.get(k).and_then(|x| x.parse().ok()).ok_or_else(|| format!("no number at {k} of {}", w.join(" "))) }
    let tag = |x: &str| -> Result<u32, String> { match x.strip_prefix('$') { Some(k) => unsafe { k.parse::<usize>().ok().and_then(|k| { let all: &Vec<u32> = &*std::ptr::addr_of!(PLACED); all.get(k.wrapping_sub(1)).copied() }) }.ok_or(format!("{x} was not placed")), None => x.parse().map_err(|_| format!("no unit {x}")) } };
    let place = |k: usize| -> Result<[f32; 2], String> { Ok([n(&w, k)?, n(&w, k + 1)?]) };
    let c = match *w.first().ok_or_else(wrong)? {
        "open" if tabs.len() == 3 => Open { replay: tabs[1].into(), stream: tabs[2].into() },
        "play" => Play, "pause" => Pause, "close" => Close, "clear" => Clear,
        "speed" => Speed(if w.get(1) == Some(&"max") { f64::INFINITY } else { n(&w, 1)? }), "seek" => Seek(n(&w, 1)?), "size" => Size(n(&w, 1)?, n(&w, 2)?), "glide" => Glide(n(&w, 1)?, n(&w, 2)?, super::surface::camera::View::read(w.get(3..).unwrap_or_default()).ok_or("glide FROM UNTIL VIEW")?), "camera" => Camera(super::surface::camera::View::read(&w[1..])),
        "eyes" => Eyes(tabs[1..].iter().filter(|x| !x.trim().is_empty()).map(|x| super::surface::camera::View::read(&x.split_whitespace().collect::<Vec<_>>()).ok_or_else(wrong)).collect::<Result<_, _>>()?),
        "key" => Key(u8::from_str_radix(w.get(1).ok_or_else(wrong)?, 16).map_err(|_| wrong())?, n::<u8>(&w, 2)? != 0),
        "panels" => Panels(tabs[1..].iter().map(|x| x.to_string()).collect()),
        "recorded" if w.len() == 3 => RecordedOf { player: n(&w, 1)?, on: n::<u8>(&w, 2)? != 0 },
        "recorded" => Recorded(n::<u8>(&w, 1)? != 0),
        "hero" => Hero { player: n(&w, 1)?, hero: w.get(2).ok_or_else(wrong)?.to_string(), at: place(3)?, level: n(&w, 5)?, talents: w.get(6).iter().flat_map(|t| t.split(',')).map(String::from).collect() },
        "look" => { let link = |k: usize| w.get(k).filter(|x| **x != "-").map_or(String::new(), |x| x.to_string()); Look { player: n(&w, 1)?, skin: link(2), mount: link(3) } }
        "unit" => Unit { kind: w.get(1).ok_or_else(wrong)?.to_string(), player: n(&w, 2)?, at: place(3)? },
        "decor" => Decor { id: n(&w, 1)?, kind: w.get(2).filter(|x| **x != "-").map_or(String::new(), |x| x.to_string()), variation: n(&w, 3)?, at: place(4)?, facing: n(&w, 6)?, scale: n(&w, 7)?, height: if w.len() > 8 { n(&w, 8)? } else { 0.0 } },
        "asks" => Asks { what: w.get(1).ok_or_else(wrong)?.to_string(), with: w[2..].iter().map(|x| { let rest = x.get(1..).unwrap_or(""); Some(match x.as_bytes().first()? { b'w' => Word::Whole(rest.parse().ok()?), b'p' => Word::Part(rest.parse().ok()?), b'n' => Word::Name(rest.to_owned()), b'u' => Word::Unit(tag(rest).ok()?), _ => return None }) }).collect::<Option<_>>().ok_or_else(wrong)? },
        "undecor" => Undecor(n(&w, 1)?),
        "light" => Light(w.get(1).filter(|x| **x != "-").map_or(String::new(), |x| x.to_string())),
        "camp" => Camp {
            number: n(&w, 1)?, kinds: [n(&w, 2)?, n(&w, 3)?], at: place(4)?, facing: n(&w, 6)?, first: n(&w, 7)?, again: n(&w, 8)?, capture: n(&w, 9)?, radius: n(&w, 10)?,
            leash: n(&w, 11)?, flag: place(12)?, posts: (14..w.len()).step_by(2).map(place).collect::<Result<_, _>>()?,
        },
        "remove" => Remove(tag(w.get(1).ok_or_else(wrong)?)?),
        "unhook" => Unhook(tag(w.get(1).ok_or_else(wrong)?)?),
        "lead" => Lead { units: w.get(1).ok_or_else(wrong)?.split(',').map(tag).collect::<Result<_, _>>()?, to: place(2)? },
        "move" => Move { unit: tag(w.get(1).ok_or_else(wrong)?)?, at: place(2)?, facing: n(&w, 4)? },
        "owner" => Owner { unit: tag(w.get(1).ok_or_else(wrong)?)?, player: n(&w, 2)? },
        "vitals" => Vitals { unit: tag(w.get(1).ok_or_else(wrong)?)?, life: n(&w, 2)?, energy: n(&w, 3)? },
        "level" => Level { player: n(&w, 1)?, level: n(&w, 2)? },
        "talent" => Talent { player: n(&w, 1)?, talent: w.get(2).ok_or_else(wrong)?.to_string(), on: n::<u8>(&w, 3)? != 0 },
        "stacks" => Stacks { player: n(&w, 1)?, quest: w.get(2).filter(|q| **q != "-").map_or(String::new(), |q| q.to_string()), count: n(&w, 3)? },
        "animate" => { let name = w.get(2..).ok_or_else(wrong)?.join(" "); Animate { unit: tag(w.get(1).ok_or_else(wrong)?)?, name: if name == "-" { String::new() } else { name } } }
        "behave" => Behave { player: n(&w, 1)?, how: w[2..].join(" ") },
        "mark" => Mark { player: n(&w, 1)?, name: w.get(2).ok_or_else(wrong)?.to_string(), on: n::<u8>(&w, 3)? != 0 },
        "ai" => Ai { player: n(&w, 1)?, on: n::<u8>(&w, 2)? != 0, difficulty: n(&w, 3)? },
        "skin" => Skin { player: n(&w, 1)?, skin: w.get(2).filter(|x| **x != "-").map_or(String::new(), |x| x.to_string()) },
        "buff" => Buff { unit: tag(w.get(1).ok_or_else(wrong)?)?, name: w.get(2).ok_or_else(wrong)?.to_string(), by: n(&w, 3)?, count: n(&w, 4)?, lasts: n(&w, 5)? },
        "strike" => Strike { unit: tag(w.get(1).ok_or_else(wrong)?)?, effect: w.get(2).ok_or_else(wrong)?.to_string(), by: n(&w, 3)? },
        "cooldown" => Cooldown { unit: tag(w.get(1).ok_or_else(wrong)?)?, link: w.get(2).ok_or_else(wrong)?.to_string(), left: n(&w, 3)? },
        "charge" => Charge { unit: tag(w.get(1).ok_or_else(wrong)?)?, link: w.get(2).ok_or_else(wrong)?.to_string(), used: n(&w, 3)?, left: n(&w, 4)? },
        "slot" => Slot { player: n(&w, 1)?, slot: w.get(2).ok_or_else(wrong)?.to_string(), left: n(&w, 3)?, charges: n(&w, 4)? },
        "lifepercent" => LifePercent { player: n(&w, 1)?, percent: n(&w, 2)? },
        "refresh" => Refresh { player: n(&w, 1)? },
        "watch" => Watch(n(&w, 1)?), "sights" => BothSights(n::<u8>(&w, 1)? != 0),
        "names" => Names((tabs.len() > 1).then(|| tabs[1..].iter().filter_map(|x| x.split_once(':')).filter_map(|(player, name)| Some((player.parse().ok()?, name.to_owned()))).collect())),
        "mouse" => Mouse { at: place(1)?, button: n(&w, 3)?, down: n::<u8>(&w, 4)? != 0 },
        "order" => Order { units: w.get(1).ok_or_else(wrong)?.split(',').map(tag).collect::<Result<_, _>>()?, ability: w.get(2).filter(|a| **a != "-").map_or(String::new(), |a| a.to_string()), index: n(&w, 3)?,
            target: match *w.get(4).ok_or_else(wrong)? { "point" => Target::Point(place(5)?), "place" => Target::Place([n(&w, 5)?, n(&w, 6)?, n(&w, 7)?]), "vector" => Target::Vector(place(5)?, place(7)?), "drawn" => Target::VectorPlace([n(&w, 5)?, n(&w, 6)?, n(&w, 7)?], [n(&w, 8)?, n(&w, 9)?, n(&w, 10)?]), "unit" => Target::Unit(tag(w.get(5).ok_or_else(wrong)?)?), _ => Target::None }, queued: w.last() == Some(&"queued") },
        "held" => Held { player: n(&w, 1)?, at: if w.len() > 2 { Some([n(&w, 2)?, n(&w, 3)?, n(&w, 4)?]) } else { None } },
        "jump" => Jump(tag(w.get(1).ok_or_else(wrong)?)?), "run" => Run { unit: tag(w.get(1).ok_or_else(wrong)?)?, on: n::<u8>(&w, 2)? != 0 },
        "waves" => Waves(n::<u8>(&w, 1)? != 0),
        "xp" => Experience(n(&w, 1)?),
        "seed" => Seed(n(&w, 1)?),
        "now" => Now(rest.strip_prefix("now ").ok_or_else(wrong)?.trim().into()),
        "branch" => Branch(rest.strip_prefix("branch ").ok_or_else(wrong)?.to_string()),
        // ask count 83 HeroBarbarian CardLayouts[0].LayoutButtons; ask state TAG PLAYER ABILITY,INDEX...
        "ask" => { use super::surface::look::Ask; let s = |k: usize| w.get(k).map(|x| x.to_string()).ok_or_else(wrong); Asked(match *w.get(1).ok_or_else(wrong)? {
            "field" => Ask::Field(n(&w, 2)?, s(3)?, s(4)?), "count" => Ask::Count(n(&w, 2)?, s(3)?, s(4)?), "class" => Ask::Class(n(&w, 2)?, s(3)?), "entries" => Ask::Entries(n(&w, 2)?), "text" => Ask::Text(s(2)?),
            "tree" => Ask::Tree(s(2)?), "under" => Ask::Under(place(2)?), "click" => Ask::Click { at: place(2)?, player: n(&w, 4)?, ability: w.get(5).filter(|a| **a != "-").map_or(String::new(), |a| a.to_string()), index: n(&w, 6).unwrap_or(0) },
            "state" => Ask::State { unit: tag(w.get(2).ok_or_else(wrong)?)?, player: n(&w, 3)?, buttons: w[4..].iter().filter_map(|b| { let (a, k) = b.split_once(',')?; Some((a.to_string(), k.parse().ok()?)) }).collect(), talents: Vec::new() },
            _ => return Err(wrong()),
        }) }
        "press" => Press { player: n(&w, 1)?, slot: w.get(2).ok_or_else(wrong)?.to_string(), at: w.get(3).filter(|t| **t != "-").map_or(Ok(Vec::new()), |t| t.split(',').map(tag).collect::<Result<_, _>>())? },
        "journal" if tabs.len() == 3 => Journal { save: tabs[1] == "save", file: tabs[2].into() },
        "arrange" => Arrange(tabs[1..].iter().map(|l| parse(l).map(|x| x.1)).collect::<Result<_, _>>()?),
        "arena" if tabs.len() == 3 => Arena { save: tabs[1] == "save", file: tabs[2].into() },
        _ => return Err(wrong()),
    };
    Ok((at, c))
}
/// The match is on its way to a loop it was sent to.
pub unsafe fn is_under_way() -> bool { (*std::ptr::addr_of!(MATCH)).as_ref().is_some_and(|m| m.goal.is_some()) }
/// Models are there to be looked at.
pub unsafe fn draws() -> bool { DRAWS || screen::ON }
/// A unit was made for a command.
pub unsafe fn placed(unit: u32) { PLACED.push(unit); say(Event::Placed { unit }) }
pub unsafe fn was_placed(unit: u32) -> bool { (*std::ptr::addr_of!(PLACED)).iter().any(|p| *p == unit) }
/// All that were placed after the first `n` are gone: the match has been taken back.
pub unsafe fn only_placed(n: usize) { PLACED.truncate(n) }
pub unsafe fn how_many_placed() -> usize { (*std::ptr::addr_of!(PLACED)).len() }

fn as_line(e: Event, at: f32) -> String {
    match e {
        Event::Started => format!("LIVE started {at:.1}"),
        Event::Opening(p) => format!("LIVE opening {p}"),
        Event::Ready { loops } => format!("LIVE ready {loops} {at:.1}"),
        Event::State { playing, speed } => format!("LIVE state {} {speed} {} {at:.2}", if playing { "playing" } else { "paused" }, unsafe { super::LOOP }),
        Event::Seeking { to, percent } => format!("LIVE seek {to} {percent}"),
        Event::End(l) => format!("LIVE end {l} {at:.1}"),
        Event::Error { code, text } => format!("LIVE error {code} {text}"),
        Event::Placed { unit } => format!("LIVE placed {unit}"),
        Event::Habit { player, what, at } => format!("LIVE habit {at} {player} {what}"),
        Event::Blow { whom, by, effect, amount, heals, weapon, at } => format!("LIVE blow {at} {by} {whom} {effect} {amount:.0} heals={} weapon={}", heals as u8, weapon as u8),
        Event::Weapon { player, reloads, near, at } => format!("LIVE weapon {at} {player} reloads={} near={}", reloads as u8, near as u8),
        Event::Experience { player, level, xp, at } => format!("LIVE experience {player} {level} {xp} {at}"),
        Event::Refused { text } => format!("LIVE refused {text}"),
    }
}
/// One player for many matches (tools/aifight/bench.py): `echo TEXT` tells how far it is, `hands TEXT` as PLAY_HANDS for the matches to come,
/// `trees TEXT` as PLAY_TREES (mind.rs), `will TEXT` a hero's choice in a fight and what is known of it (will.rs).
fn beside_the_match(l: &str) -> bool {
    if let Some(text) = l.strip_prefix("echo ") { println!("LIVE echo {text}") }
    else if let Some(text) = l.strip_prefix("hands") { tactics::hands_go_by(text.trim()) }
    else if let Some(text) = l.strip_prefix("trees") { super::mind::go_by(text.trim()) }
    else if let Some(text) = l.strip_prefix("will ") { unsafe { tactics::will_told(text.trim()) } }
    else { return false }
    true
}
/// `until LOOP`, `until placed N`, `until closed`: the lines behind it wait; `until over LOOP`: until the scripts have told how the match has ended
/// (PLAY_COMBAT), or this loop.
unsafe fn there(what: &str) -> bool {
    match what.split_whitespace().collect::<Vec<_>>()[..] {
        ["closed"] => OPENED && !IS_OPEN,
        ["over", n] => IS_OPEN && (super::combat::OVER != 0 && super::LOOP > super::combat::OVER + 2 || super::LOOP >= n.parse().unwrap_or(0)),
        ["placed", n] => { let all: &Vec<u32> = &*std::ptr::addr_of!(PLACED); all.len() >= n.parse().unwrap_or(0) }
        [n] => IS_OPEN && super::LOOP >= n.parse().unwrap_or(0),
        _ => true,
    }
}
/// Before a branch is made: nothing waits in this process's memory to be written, else both would write it.
unsafe fn written_down(m: &mut Match) {
    if let Some(o) = m.out.take() { let mut tape = o.into_inner(); let _ = tape.flush(); tape.pass = hsim::HSIM_HEADER_SIZE; m.out = hsim::HsimWriter::new(tape, m.variant).ok() }
    super::facts::written_down();
}
/// The life of a branch: its files get its own name, then its lines, one after the other (branch.rs).
unsafe fn lives(name: &str, lines: Vec<&str>) {
    (super::combat::OVER, ENDED) = (0, false);
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return };
    let before = std::mem::replace(&mut m.stream, name.to_owned());
    if let Some(o) = m.out.take() {
        let mut tape = o.into_inner();
        tape.file = std::io::BufWriter::new(super::branch::goes_on(&before, name).expect("the stream of a branch"));
        tape.pass = hsim::HSIM_HEADER_SIZE;
        m.out = hsim::HsimWriter::new(tape, m.variant).ok();
    }
    super::combat::branch(&before, name);
    super::facts::branch(&before, name);
    for l in lines { if !a_line(l) { return } if ENDED { break } }
    close();
    super::branch::says("LIVE over");
}
/// The match of a branch has ended, or it was told to go.
static mut ENDED: bool = false;
/// One line of a branch; false: it cannot go on.
unsafe fn a_line(l: &str) -> bool {
    if beside_the_match(l) || l.trim().is_empty() { return true }
    if l == "unless over" { ENDED = super::combat::OVER != 0; return true } // nothing more of it
    if l == "leave" { ENDED = true; return true }
    // the match stands still at this moment, and whoever wants something of it lays down FILE.1, FILE.2, ... with lines (whole at once: written
    // under another name before)
    if let Some(file) = l.strip_prefix("stand ") {
        let mut n = 1;
        while !ENDED {
            let name = format!("{file}.{n}");
            let Ok(text) = std::fs::read_to_string(&name) else { std::thread::sleep(std::time::Duration::from_millis(15)); continue };
            let _ = std::fs::remove_file(&name);
            for l in text.lines() { if !a_line(l) { return false } if ENDED { break } }
            n += 1;
        }
        return true
    }
    if let Some(what) = l.strip_prefix("until ") {
        while !there(what) { if !a_step() { super::branch::says(&format!("LIVE error branch {l}: the match goes no further")); return false } }
        if what.starts_with("over") { if let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() { (m.goal, m.clock) = (None, super::LOOP as f64) } }
        return true
    }
    match parse(l) {
        Ok((Some(at), c)) => if let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() { let k = m.ahead.partition_point(|x| x.0 <= at); m.ahead.insert(k, (at, c)) },
        Ok((None, c)) => obey(c),
        Err(e) => refuse(e),
    }
    true
}
/// One loop on the way to the loop the match was sent to, as `serve` goes it.
unsafe fn a_step() -> bool {
    let Some(to) = (*std::ptr::addr_of!(MATCH)).as_ref().and_then(|m| m.goal) else { return false };
    let went = super::LOOP < to && tick();
    let Some(m) = (*std::ptr::addr_of_mut!(MATCH)).as_mut() else { return false };
    if !went || super::LOOP >= to || m.over {
        (m.goal, m.clock) = (None, super::LOOP as f64);
        while let Some(c) = (*std::ptr::addr_of_mut!(MATCH)).as_mut().and_then(|m| m.held.pop_front()) { obey(c) }
    }
    went
}

/// draw_play.exe IMAGE - --live: commands as lines of the input, events as lines of the output that begin with `LIVE `. What
/// a line waits for is told by `until`. `quit`, the end of the input: over.
pub fn lines(args: &[String], ports: Ports) -> i32 {
    if !(unsafe { super::boot::hold() }) { return state::again() }
    let ((to, commands), (events, from)) = (channel(), channel::<Event>());
    unsafe {
        DRAWS = args.iter().any(|a| a == "--draw");
        INSIDE = args.iter().any(|a| a == "--inside"); // as in the client: only the engine's thread ends with an error
        if !INSIDE { AT_THE_END = Some(|| { use std::io::Write; let _ = std::io::stdout().flush(); std::thread::sleep(Duration::from_millis(100)); std::process::exit(0) }) }
    }
    run(PathBuf::from(&args[0]), args[2..].to_vec(), ports, commands, events);
    std::thread::spawn(move || {
        for l in std::io::stdin().lines().map_while(Result::ok) {
            if l.trim() == "quit" { break }
            if l.trim().is_empty() || l.starts_with('#') { continue }
            if let Some(ms) = l.strip_prefix("wait ") { std::thread::sleep(Duration::from_millis(ms.trim().parse().unwrap_or(0))); continue }
            if beside_the_match(&l) { continue }
            if let Some(what) = l.strip_prefix("until ") { while !unsafe { there(what) } { std::thread::sleep(Duration::from_millis(20)) } continue }
            match parse(&l) { Ok(c) => if to.send(c).is_err() { break }, Err(e) => println!("LIVE refused {e}") }
        }
        drop(to);
        if unsafe { INSIDE } { println!("LIVE the process goes on"); std::process::exit(0) }
    });
    let began = Instant::now();
    while let Ok(e) = from.recv() {
        println!("{}", as_line(e, began.elapsed().as_secs_f32()));
    }
    0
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
