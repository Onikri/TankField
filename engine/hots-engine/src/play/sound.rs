//! The engine's sound. Its sound library (FMOD 4.44) mixes into one ring of memory, which it hands to waveOutWrite once, to be played round
//! and round (the header says so: from the beginning, for ever), and asks waveOutGetPosition how far that has gone: behind that place it
//! writes on. Here these functions are answered; what the ring holds is played by a thread of this program.
//!
//! The library's own threads (the mixer, the streams) sleep by the clock. The engine's clock moves by the loops of the match and stands
//! for a picture, so theirs is the real one (kernel.rs, `Thread::real`), and between two pictures they get their turn: `goes_on`.
use super::system::{machine, Machine};
use crate::rt::*;
use std::sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*}, Mutex};

/// The memory the library mixes into, and what it holds.
#[derive(Clone, Copy)]
struct Ring { at: u64, size: u64, rate: u32, frame: u32 }
static RING: Mutex<Option<Stream>> = Mutex::new(None);
static mut FORMAT: (u32, u32) = (0, 0); // rate, bytes of a frame
/// Bytes played since the ring was handed over, and how far it may go: what lies behind is not mixed yet.
static PLAYED: AtomicU64 = AtomicU64::new(0);
/// Installed by the native Windows client before starting the engine.
/// Fill returns false on format change. A device underrun is reported by the caller.
type Output = fn(u32, &mut dyn FnMut(&mut [i16], bool) -> bool) -> bool;
static OUTPUT: std::sync::OnceLock<Output> = std::sync::OnceLock::new();
pub fn set_output(output: Output) { let _ = OUTPUT.set(output); }
/// The bytes of silence that had to be played because nothing was mixed yet: told by `report`.
static MISSED: AtomicU64 = AtomicU64::new(0);
/// How often the device had nothing left to play: told by `report`.
static DRY: AtomicU32 = AtomicU32::new(0);
static RATE: AtomicU32 = AtomicU32::new(0);
static LOUDEST: AtomicU32 = AtomicU32::new(0);
/// Nothing is to be heard: the match runs as fast as it can, or the client wants it so.
pub static QUIET: AtomicBool = AtomicBool::new(false);
/// The client's switch: off, nothing is heard; the match and its sounds go on as they do.
pub static OFF: AtomicBool = AtomicBool::new(false);
/// How loud each kind is, 0 to 1, in the order of `KINDS`; the bits of an f32, `u32::MAX`: as the user's options of the game say.
static LOUD: [AtomicU32; 7] = [const { AtomicU32::new(u32::MAX) }; 7];
/// The game's options of the volumes, and where each one's object (0x178..0x17c of the options, made there one after another) keeps its value, +0x64.
const KINDS: [(&str, u64); 7] = [("mastervolume", 0x30009c4), ("musicvolume", 0x3000b14), ("soundambiencevolume", 0x2fff234), ("soundeffectsvolume", 0x30015b4),
    ("soundreadyvolume", 0x30010e4), ("sounduivolume", 0x2fff384), ("soundvoicesvolume", 0x3001ce4)];
/// From the client, any time.
pub fn loud(on: bool, kinds: [f32; 7]) {
    OFF.store(!on, Relaxed);
    for (to, v) in LOUD.iter().zip(kinds) { to.store(v.clamp(0.0, 1.0).to_bits(), Relaxed) }
}
/// What the user's own options of the game say, in the order of `KINDS`; 1 where they say nothing.
pub fn of_the_game() -> [f32; 7] {
    let own = super::screen::options_of_the_user();
    KINDS.map(|(name, _)| own.lines().filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim() == name).and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(1.0))
}
/// An option that changed is told as the game does it: 0x68e780 stands in the option's object as what is called then (0x26d9d0); it works out
/// every category's volume anew (0x6903c0) and leaves it in the category's row. From there to the library's group of the category
/// (made by 0x13e3dd0; 0x13dc220 puts every sound into its own) it is brought here, in every picture.
unsafe fn volumes() {
    let mut other = false;
    for (v, (_, at)) in LOUD.iter().zip(KINDS) {
        let v = v.load(Relaxed);
        if v != u32::MAX && r32(img(at)) != v { w32(img(at), v); other = true }
    }
    if other { super::call(super::Target::Rva(OPTION_CHANGED), &[]); }
    for k in 0..CATEGORIES {
        let row = img(CATEGORY) + 0x30 * k;
        // a number with a point among the first four is handed over in XMM, not among the arguments (rt.rs, `Word::parameter`)
        if r64(row) != 0 { XMM[1] = r32(row + 0x28) as u128; super::call(super::Target::Rva(SET_VOLUME), &[r64(row)]); }
    }
}
const OPTION_CHANGED: u32 = 0x68e780;
const SET_VOLUME: u32 = 0x193b420;
/// Rows of 0x30: the library's group, ..., +0x28 the volume.
const CATEGORY: u64 = 0x3a74ff0;
const CATEGORIES: u64 = 0x47;
const DEVICE: u64 = 0x7100_0000;
const BAD_FORMAT: u64 = 32;

type Answer = unsafe fn(&mut Machine, &[u64; 16]) -> u64;
pub fn answer(name: &str) -> Option<Answer> {
    if !unsafe { super::screen::ON } { return None }
    #[allow(unused_unsafe)]
    Some(unsafe { match name {
        "waveOutGetNumDevs" => |_, _| 1,
        "waveOutGetDevCapsW" => |_, a| { about(a[1], a[2] as u32 as u64, 2); 0 },
        "waveOutGetDevCapsA" => |_, a| { about(a[1], a[2] as u32 as u64, 1); 0 },
        "waveOutOpen" => open,
        "waveOutClose" => |_, a| { if a[0] == DEVICE { ends() } 0 },
        "waveOutReset" => |_, _| { ends(); 0 },
        "waveOutPrepareHeader" => |_, a| { w32(a[1] + 0x18, r32(a[1] + 0x18) | 2); 0 }, // dwFlags: WHDR_PREPARED
        "waveOutUnprepareHeader" => |_, a| { ends(); w32(a[1] + 0x18, r32(a[1] + 0x18) & !2); 0 },
        "waveOutWrite" => write,
        "waveOutGetPosition" => |_, a| { // MMTIME: what is asked for (4: bytes), the number
            if super::kernel::STARTS { PLAYED.store((machine().filetime - BORN) * RATE.load(Acquire) as u64 / 10_000_000 * FORMAT.1 as u64, Release) }
            let mut at = PLAYED.load(Acquire);
            if !super::kernel::STARTS {
                if let Some(stream) = open_lock().as_mut() {
                    at = stream.publish(PLAYED.load(Acquire));
                }
            }
            w32(a[1], 4);
            w32(a[1] + 4, at as u32);
            0
        },
        _ => return None,
    } })
}
fn open_lock() -> std::sync::MutexGuard<'static, Option<Stream>> { RING.lock().unwrap_or_else(|e| e.into_inner()) }
unsafe fn about(to: u64, room: u64, wide: u64) {
    if to == 0 { return }
    std::ptr::write_bytes(to as *mut u8, 0, room as usize);
    w32(to + 4, 0x100);
    for (k, c) in b"Tank Field".iter().enumerate() { w8(to + 8 + k as u64 * wide, *c) }
    let behind = to + 8 + 32 * wide; // the formats, the channels
    if room >= 8 + 32 * wide + 8 { (w32(behind, 0xfffff), w16(behind + 4, 2)); }
}
/// (&handle, device, format, ..): two channels of 16 bits, which every computer plays.
unsafe fn open(_: &mut Machine, a: &[u64; 16]) -> u64 {
    let f = a[2];
    let (kind, channels, rate, bits) = (r16(f), r16(f + 2), r32(f + 4), r16(f + 14));
    if kind != 1 || channels != 2 || bits != 16 || rate < 8000 || rate > 192000 { return BAD_FORMAT }
    FORMAT = (rate, 4);
    if a[0] != 0 { w64(a[0], DEVICE) }
    0
}
unsafe fn write(_: &mut Machine, a: &[u64; 16]) -> u64 {
    let ring = Ring { at: r64(a[1]), size: r32(a[1] + 8) as u64, rate: FORMAT.0, frame: FORMAT.1 };
    if ring.at == 0 || ring.frame != 4 || ring.size < 16 || ring.size % 4 != 0 { return BAD_FORMAT }
    println!("sound: {} Hz, a ring of {} ms", ring.rate, ring.size * 1000 / (ring.rate * ring.frame) as u64);
    w32(a[1] + 0x18, r32(a[1] + 0x18) | 0x10); // WHDR_INQUEUE
    let stream = Stream::new(ring);
    {
        let mut current = open_lock();
        PLAYED.store(0, Release);
        RATE.store(ring.rate, Release);
        *current = Some(stream);
    }
    BORN = machine().filetime;
    if !super::kernel::STARTS { begins() }
    0
}
/// While the client starts (kernel.rs, STARTS) nothing is heard: the ring plays by the engine's clock, since then.
static mut BORN: u64 = 0;
pub unsafe fn has_started() { if open_lock().is_some() { begins() } }
unsafe fn begins() {
    static mut PLAYS: bool = false;
    if !std::mem::replace(&mut PLAYS, true) { let _ = std::thread::Builder::new().name("sound".into()).spawn(plays); }
}
/// The ring's memory may go now.
pub fn ends() { *open_lock() = None }

/// The engine thread alone touches FMOD's memory. Publish completed PCM once
/// per position query, before returning ownership of those bytes to the mixer.
/// Unlike a second prebuffer this queue overlaps the mixer ring.
struct Stream {
    ring: Ring,
    before: Option<u64>,
    samples: std::collections::VecDeque<i16>,
    primed: bool,
    volume: f32,
}
impl Stream {
    fn new(ring: Ring) -> Self {
        Self { ring, before: None, samples: std::collections::VecDeque::with_capacity(ring.size as usize / 2),
               primed: false, volume: 0.0 }
    }
    unsafe fn publish(&mut self, played: u64) -> u64 {
        let ring = self.ring;
        // A position is safe only AFTER FMOD has processed the previous
        // query. Leave its last quarter alone and copy whole stereo frames.
        let end = self.before.unwrap_or(played) + (ring.size * 3 / 4 & !3);
        let mut from = played + self.samples.len() as u64 * 2;
        while from < end {
            let offset = from % ring.size;
            let bytes = (end - from).min(ring.size - offset);
            let block = std::slice::from_raw_parts((ring.at + offset) as *const i16, bytes as usize / 2);
            self.samples.extend(block.iter().copied());
            from += bytes;
        }
        // Keep 15 ms of already copied samples beyond the mixer's cursor.
        // Never advance into uncopied data, even on a delayed callback.
        let cursor = (played + (ring.rate as u64 * 15 / 1000) * 4).min(from);
        self.before = Some(cursor);
        cursor
    }
}
fn piece(out: &mut [i16]) {
    out.fill(0);
    if out.is_empty() { return }
    let mut guard = open_lock();
    let Some(stream) = guard.as_mut() else { return };
    let queue = &mut stream.samples;
    let bytes = out.len() as u64 * 2;
    let start = (stream.ring.rate as usize * 30 / 1000 * 2).min(stream.ring.size as usize / 4);
    if queue.len() < out.len() || (!stream.primed && queue.len() < start) {
        stream.primed = false;
        stream.volume = 0.0;
        if !OFF.load(Relaxed) && !QUIET.load(Relaxed) { MISSED.fetch_add(bytes, Relaxed); }
        return;
    }
    stream.primed = true;
    for (value, sample) in queue.drain(..out.len()).zip(out.iter_mut()) { *sample = value }
    PLAYED.fetch_add(bytes, Release);
    let wanted = if queue.is_empty() || QUIET.load(Relaxed) || OFF.load(Relaxed) { 0.0 } else { 1.0 };
    let mut gain = std::mem::replace(&mut stream.volume, wanted);
    drop(guard);
    let volume = &mut gain;
    let step = (wanted - *volume) / (out.len() / 2) as f32;
    let mut loudest = 0;
    for two in out.chunks_exact_mut(2) {
        *volume += step;
        for x in two { loudest = loudest.max(x.unsigned_abs() as u32); *x = (*x as f32 * *volume) as i16 }
    }
    LOUDEST.fetch_max(loudest, Relaxed);
}

#[repr(C)] struct Header { data: *mut i16, size: u32, recorded: u32, user: usize, flags: u32, loops: u32, next: usize, reserved: usize }
#[link(name = "winmm")] extern "system" {
    fn waveOutOpen(out: *mut usize, device: u32, format: *const u16, callback: usize, with: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(out: usize, header: *mut Header, size: u32) -> u32;
    fn waveOutUnprepareHeader(out: usize, header: *mut Header, size: u32) -> u32;
    fn waveOutWrite(out: usize, header: *mut Header, size: u32) -> u32;
    fn waveOutClose(out: usize) -> u32;
    fn waveOutReset(out: usize) -> u32;
}
#[link(name = "kernel32")] extern "system" { fn CreateEventW(a: usize, stays: i32, set: i32, name: usize) -> usize; fn WaitForSingleObject(h: usize, ms: u32) -> u32; fn GetCurrentThread() -> isize; fn SetThreadPriority(thread: isize, priority: i32) -> i32; }
// WinMM can batch completions every 60 ms even with 10 ms headers.
const PIECES: usize = 10;
fn heard() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    set("PLAY_HEARD") || !(super::bare::on() || set("TANK_FIELD_AUTOMATION") || unsafe { !super::live::INSIDE })
}
/// The thread that plays, 10 ms at a time. PLAY_SOUND_FILE=NAME.wav: into this file, and nothing is heard.
fn plays() {
    if let Some(file) = std::env::var_os("PLAY_SOUND_FILE") { return into_a_file(file) }
    // Nobody is there to hear it: a match without a picture, pictures into a folder, a trial run of the client by automation. The library mixes on as
    // it does without a device; PLAY_HEARD=1 where the sound itself is tried.
    if !heard() { loop { let rate = RATE.load(Acquire) as usize; piece(&mut vec![0i16; rate / 100 * 2]); std::thread::sleep(std::time::Duration::from_millis(10)) } }
    let silent = std::env::var("PLAY_HEARD").is_ok_and(|v| v == "silent"); // the real device, with nothing to be heard: for trials
    loop {
        // another ring may have another rate; the system's usual device, by its mapper, and when it goes away (headphones) the next one
        let rate = RATE.load(Acquire);
        if let Some(output) = OUTPUT.get() {
            if output(rate, &mut |out, dry| {
                if dry { DRY.fetch_add(1, Relaxed); }
                if RATE.load(Acquire) != rate { out.fill(0); return false }
                // An endpoint may ask for many periods on startup.
                for part in out.chunks_mut(rate as usize / 100 * 2) { piece(part); }
                if silent { out.fill(0); }
                true
            }) { continue }
        }
        println!("sound: WinMM fallback, {} ms", PIECES * 10);
        unsafe { SetThreadPriority(GetCurrentThread(), 2) };
        let frames = rate as usize / 100;
        let mut data = vec![vec![0i16; frames * 2]; PIECES];
        let format = [1u16, 2, rate as u16, (rate >> 16) as u16, (rate * 4) as u16, (rate * 4 >> 16) as u16, 4, 16, 0];
        static mut TOLD: usize = 0;
        let told = unsafe { if TOLD == 0 { TOLD = CreateEventW(0, 0, 0, 0) } TOLD };
        let mut out = 0usize;
        if unsafe { waveOutOpen(&mut out, u32::MAX, format.as_ptr(), told, 0, 0x5_0000) } != 0 { // CALLBACK_EVENT
            for _ in 0..100 { piece(&mut data[0]); std::thread::sleep(std::time::Duration::from_millis(10)) }
            continue
        }
        let size = std::mem::size_of::<Header>() as u32;
        let mut headers: Vec<Header> = data.iter_mut().map(|d| Header { data: d.as_mut_ptr(), size: d.len() as u32 * 2, recorded: 0, user: 0, flags: 0, loops: 0, next: 0, reserved: 0 }).collect();
        for h in &mut headers { unsafe { waveOutPrepareHeader(out, h, size); h.flags |= 1 } }
        // Several completions can share one event. Refill in playback order across wraparound.
        let (mut next, mut given) = (0, 0u32);
        'plays: while RATE.load(Acquire) == rate {
            if given > PIECES as u32 && headers.iter().all(|h| unsafe { std::ptr::read_volatile(&h.flags) } & 1 != 0) { DRY.fetch_add(1, Relaxed); }
            for _ in 0..PIECES {
                let h = &mut headers[next];
                if unsafe { std::ptr::read_volatile(&h.flags) } & 1 == 0 { break } // WHDR_DONE
                piece(unsafe { std::slice::from_raw_parts_mut(h.data, frames * 2) });
                if silent { unsafe { std::ptr::write_bytes(h.data, 0, frames * 2) } }
                given = given.saturating_add(1);
                h.flags &= !1;
                if unsafe { waveOutWrite(out, h, size) } != 0 { break 'plays }
                next = (next + 1) % PIECES;
            }
            if unsafe { WaitForSingleObject(told, 1000) } != 0 { break }
        }
        unsafe {
            waveOutReset(out);
            for h in &mut headers { waveOutUnprepareHeader(out, h, size); }
            waveOutClose(out);
        }
    }
}
fn into_a_file(file: std::ffi::OsString) {
    use std::io::{Seek, Write};
    let Ok(mut f) = std::fs::File::create(file) else { return };
    let (mut wrote, began) = (0u32, std::time::Instant::now());
    let _ = f.write_all(&[0; 44]);
    let mut rate = 0;
    for n in 1u64.. {
        let now = RATE.load(Acquire);
        if now != rate { (rate, wrote) = (now, 0); if f.set_len(44).is_err() || f.seek(std::io::SeekFrom::Start(44)).is_err() { return } }
        let mut some = vec![0i16; rate as usize / 100 * 2];
        piece(&mut some);
        let bytes: Vec<u8> = some.iter().flat_map(|x| x.to_le_bytes()).collect();
        if f.write_all(&bytes).is_err() { return }
        wrote += bytes.len() as u32;
        if n % 50 == 0 {
            let mut head = Vec::new();
            for part in [&b"RIFF"[..], &(wrote + 36).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &rate.to_le_bytes(), &(rate * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &wrote.to_le_bytes()] { head.extend_from_slice(part) }
            let _ = f.rewind().and_then(|_| f.write_all(&head)).and_then(|_| f.seek(std::io::SeekFrom::End(0)));
        }
        std::thread::sleep((began + std::time::Duration::from_millis(10 * n)).saturating_duration_since(std::time::Instant::now()));
    }
}
/// PLAY_TIMES=1: every second how loud it was, and how long nothing was mixed in time.
pub fn report() {
    static mut LAST: Option<std::time::Instant> = None;
    unsafe {
        let last = LAST.get_or_insert_with(std::time::Instant::now);
        if last.elapsed().as_secs() < 1 { return }
        *last = std::time::Instant::now();
    }
    let Some(ring) = open_lock().as_ref().map(|stream| stream.ring) else { return };
    let (kept, by) = unsafe { super::kernel::longest() };
    println!("SOUND loop {} played {} ms, missed {} ms, dry {}, loudest {}, longest without a turn {:.1}M counts in {}", unsafe { super::LOOP }, PLAYED.load(Relaxed) * 1000 / (ring.rate * ring.frame) as u64, MISSED.swap(0, Relaxed) * 1000 / (ring.rate * ring.frame) as u64, DRY.swap(0, Relaxed), LOUDEST.swap(0, Relaxed), kept as f64 * 1e-6,
        by.iter().filter(|f| **f != 0).map(|f| format!("{f:x}")).collect::<Vec<_>>().join(" < "));
}

/// Once a picture, `ms` after the one before: the sounds go on. The game does it in 0x13e0ce0, whose code belongs to the self-protection:
/// it is not looked into and not run. Here the same work is asked of the engine's ordinary functions:
/// - 0x13f0320(ms, where one listens) takes every sound further (0x13efe30: how far it is, how loud, whether it waits; every sound is made
///   waiting, 0x13db770, and is let go there, 0x13dd1c0). Where one listens is what 0x13df380 has kept: 0x13eaa00 takes it from a sound's place;
/// - the music and the surroundings are two lists of tracks (0x34ce800, 0x38 each: what SoundtrackPlay names, +0x30 the pause before the next
///   one); 0x76e040(list, ms) takes a list further: starts what was loaded, fades, and puts the next one after what has ended;
/// - the categories are a tree by the data (ParentCategory; a row's +0x2e): the spells, the steps, the voices hang on the few that have a volume of
///   the options. 0x13e3aa0 hangs the library's groups so whenever the tree has changed (0x2f84ee8). Without it each one hangs on the root, and
///   neither the music's volume nor the master's reaches anything that is heard;
/// - then the library itself, `System::update`, as 0x13f3820 calls it while it waits for a sound to load.
pub unsafe fn goes_on(ms: u32) {
    let system = r64(img(SYSTEM));
    if system == 0 { return }
    for track in 0..2 { super::call(super::Target::Rva(MUSIC_GOES_ON), &[img(MUSIC) + 0x38 * track, ms as u64]); }
    super::call(super::Target::Rva(SOUNDS_GO_ON), &[ms as u64, img(LISTENER), 0]);
    super::call(super::Target::Rva(HANGS_THE_GROUPS), &[]);
    volumes();
    super::call(super::Target::Rva(FMOD_UPDATE), &[system, u32::MAX as u64]);
}
const MUSIC_GOES_ON: u32 = 0x76e040;
const HANGS_THE_GROUPS: u32 = 0x13e3aa0;
const MUSIC: u64 = 0x34ce800;
const SOUNDS_GO_ON: u32 = 0x13f0320;
const LISTENER: u64 = 0x3a76038;
const SYSTEM: u64 = 0x3a74cb0;
const FMOD_UPDATE: u32 = 0x193a600;
/// `19629e0(thread)`: what every thread of the library runs.
const THREAD_OF_THE_LIBRARY: u32 = 0x19629e0;
/// `198c1f0(&out)`: which way out this computer has, when nobody has said: WASAPI (8) where the system has it, else DirectSound (6). Here it is
/// WinMM (7). The game looks first whether that one has any device (0x13e3dd0), and is silent without.
const USUAL_WAY_OUT: u32 = 0x198c1f0;
static mut MADE: Option<&'static Port> = None;
// Script operations reached repeatedly by the VM (0x1ff94e0). One map
// initialization pass can spend over half a second here without polling time.
static mut SCRIPT_OPS: [Option<&'static Port>; 2] = [None; 2];
unsafe fn script_op<const K: usize>(args: &[u64]) -> u64 {
    static mut COUNT: u32 = 0;
    COUNT = COUNT.wrapping_add(1);
    if COUNT % 128 == 0 { super::kernel::audio_slice() }
    (SCRIPT_OPS[K].unwrap().run)(args)
}
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let run: unsafe fn(&[u64]) -> u64 = match p.rva {
        0x1ff69e0 => { SCRIPT_OPS[0] = Some(p); script_op::<0> }
        0x2062890 => { SCRIPT_OPS[1] = Some(p); script_op::<1> }
        THREAD_OF_THE_LIBRARY => { MADE = Some(p); thread }
        USUAL_WAY_OUT => way_out,
        IS_PLAYED if std::env::var_os("PLAY_SOUND_NAMES").is_some() => { PLAYS_IT = Some(p); told }
        _ => return None,
    };
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
/// `13dc2c0(sound, channel)`: the library gave the sound a channel. PLAY_SOUND_NAMES=1: which file it is, in which loop.
/// The sound's file is at +0x2b0, its name at +0x40 there.
const IS_PLAYED: u32 = 0x13dc2c0;
static mut PLAYS_IT: Option<&'static Port> = None;
unsafe fn told(args: &[u64]) -> u64 {
    let file = r64(args[0] + 0x2b0);
    let name = if file == 0 || r64(file + 0x40) == 0 { String::new() } else { std::ffi::CStr::from_ptr(r64(file + 0x40) as *const _).to_string_lossy().into_owned() };
    println!("PLAYS loop {} {:x} {name}", super::LOOP, args[0]);
    (PLAYS_IT.unwrap().run)(args)
}
unsafe fn thread(args: &[u64]) -> u64 { super::kernel::is_real(); (MADE.unwrap().run)(args) }
unsafe fn way_out(args: &[u64]) -> u64 { w32(args[0], 7); 0 }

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
