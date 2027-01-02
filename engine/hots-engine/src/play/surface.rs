//! What the engine draws into when it runs inside the client: textures of the client's own Direct3D 12 device, opened by the engine's
//! Direct3D 11 device as well (both on one video card, found by its LUID). The finished picture is copied there by the video card; the
//! processor never touches it.
//!
//! Why not Direct3D 11 over the client's Direct3D 12 device (D3D11On12): its documentation says it "has not been optimized for
//! performance", has a "significant memory overhead" and is not recommended "for complicated 3D scenes".
//!
//! A ring of `SLOTS` textures. The engine (`picture`, called before Present) takes one that nobody reads and that is not the newest,
//! copies into it and has the video card set the fence to the picture's number. The client (`Ring::take`) takes the newest picture and
//! shows it once the fence has reached that number: neither side ever waits for the other. A texture is let go with `Ring::give`, when
//! the client's own drawing that reads it is over. Another size of the picture makes another ring; the old one goes with its last reader.
//!
//! The textures are made by Direct3D 12 (HEAP_FLAG_SHARED, ALLOW_SIMULTANEOUS_ACCESS): such a texture falls back to the state COMMON
//! after every submission, so the client's idea of its state stays right although the other device writes to it.
use crate::rt::*;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};
#[path = "look.rs"]
pub mod look;
#[path = "camera.rs"]
pub mod camera;
#[path = "person.rs"]
pub mod person;
#[path = "eyes.rs"]
pub mod eyes;

/// The newest two stay, the client holds two, the minimap's own window one, and one is written to; one more, for they do not change all at once.
pub const SLOTS: usize = 7;
/// Of a camera beside the main one, which nobody shows in a window of its own.
const FEWER: usize = 5;
const WRITTEN_TO: i32 = -1;

/// The picture of the engine as the client reads it; every picture is one slot.
pub struct Slot {
    /// ID3D12Resource of the frame and of the minimap (0: there is none).
    pub frame: u64,
    pub minimap: u64,
    number: AtomicU64,
    /// 0: free, above: how many read it, `WRITTEN_TO`: the engine writes.
    users: AtomicI32,
    at: AtomicU32,
    part: AtomicU32,
    made: AtomicU64,
    /// What it was made with (ar.rs).
    told: Mutex<super::ar::Told>,
}
pub struct Ring {
    pub size: (u32, u32),
    pub minimap: (u32, u32),
    /// DXGI_FORMAT: 28 RGBA8, 87 BGRA8 (as the game's own buffer; the values are sRGB ones, not marked as such)
    pub format: u32,
    pub slots: [Slot; SLOTS],
    fence: u64,
    newest: AtomicU64,
}
unsafe impl Send for Ring {}
unsafe impl Sync for Ring {}
/// A picture the client holds.
#[derive(Clone, Copy, Debug)]
pub struct Picture { pub slot: usize, pub number: u64, pub at: u32, pub part: f32, /// nanoseconds of `now()` when the engine finished it
    pub made: u64,
    /// There is a newer one already.
    pub behind: bool }
impl Ring {
    /// The next picture after `than`, held until `give`: the newest one, or the one before it when that was not seen yet. The engine's
    /// pictures come at uneven times (a loop of the match is between some of them), and with the newest alone a client that paints as
    /// often as the engine lost every fifth (25.12: 57 made a second, 44 shown). `catch_up`: the newest, if it is finished: a client that is
    /// one picture behind and paints just as often as the engine never comes up by itself (26.12: 22 ms old when shown instead of 7).
    pub fn take(&self, than: u64, catch_up: bool) -> Option<Picture> {
        for _ in 0..4 {
            let last = self.newest.load(Acquire);
            if last <= than { return None }
            let find = |number: u64| self.slots.iter().position(|s| s.number.load(Acquire) == number);
            let before = (than != 0 && last - 1 > than && !(catch_up && self.ready() >= last)).then(|| find(last - 1)).flatten();
            let Some((slot, newest)) = before.map(|slot| (slot, last - 1)).or_else(|| find(last).map(|slot| (slot, last))) else { continue };
            let s = &self.slots[slot];
            if s.users.fetch_update(AcqRel, Acquire, |n| (n >= 0).then_some(n + 1)).is_err() { continue }
            if s.number.load(Acquire) != newest { s.users.fetch_sub(1, AcqRel); continue }
            return Some(Picture { slot, number: newest, at: s.at.load(Relaxed), part: f32::from_bits(s.part.load(Relaxed)), made: s.made.load(Relaxed), behind: newest < last })
        }
        None
    }
    pub fn told(&self, slot: usize) -> super::ar::Told { self.slots[slot].told.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn give(&self, slot: usize) { self.slots[slot].users.fetch_sub(1, AcqRel); }
    /// The video card has finished this picture.
    pub fn is_ready(&self, number: u64) -> bool { self.ready() >= number }
    fn ready(&self) -> u64 { unsafe { method::<extern "system" fn(u64) -> u64>(self.fence, 8)(self.fence) } }
}
impl Drop for Ring {
    fn drop(&mut self) { unsafe { for s in &self.slots { release(s.frame); release(s.minimap) } release(self.fence) } }
}
/// What both sides see. The numbers are for the client's window and for the checks.
#[derive(Default)]
pub struct Shared {
    /// The main camera's, then those of the others (eyes.rs).
    rings: [Mutex<Option<Arc<Ring>>>; 1 + eyes::MOST],
    /// Pictures the engine finished, and those that had no free texture.
    pub made: AtomicU64,
    pub skipped: AtomicU64,
    /// Nanoseconds the engine's thread spent on handing the pictures over, all together.
    pub spent: AtomicU64,
    error: Mutex<Option<String>>,
    pub talk: look::Talk,
    /// The newest picture the video card has finished, and when.
    ready: AtomicU64,
    ready_at: AtomicU64,
}
/// How the client keeps up with the engine: for how many pictures in a row it has been one behind.
#[derive(Default)]
pub struct Meeting { behind: u32 }
impl Meeting {
    /// How long the picture lay about finished, in ms.
    pub fn taken(&mut self, picture: &Picture, shared: &Shared) -> f32 {
        self.behind = if picture.behind { self.behind + 1 } else { 0 };
        let since = if shared.ready.load(Acquire) == picture.number { shared.ready_at.load(Relaxed) } else { picture.made };
        now().saturating_sub(since) as f32 * 1e-6
    }
    /// One behind for a tenth of a second: that is no unevenness any more, one picture is passed over.
    pub fn stays_behind(&self) -> bool { self.behind >= 6 }
}
#[link(name = "kernel32")] extern "system" { fn CreateEventW(security: u64, by_hand: i32, set: i32, name: u64) -> isize; fn WaitForSingleObject(what: isize, ms: u32) -> u32; }
impl Shared {
    pub fn ring(&self) -> Option<Arc<Ring>> { self.ring_of(0) }
    /// 0: the main camera's, k: that of the k-th one beside it; there are none of its pictures before it was asked for, nor after.
    pub fn ring_of(&self, k: usize) -> Option<Arc<Ring>> { self.rings[k].lock().unwrap_or_else(|e| e.into_inner()).clone() }
    fn is(&self, k: usize, ring: Option<Arc<Ring>>) { *self.rings[k].lock().unwrap_or_else(|e| e.into_inner()) = ring }
    pub fn error(&self) -> Option<String> { self.error.lock().unwrap_or_else(|e| e.into_inner()).clone() }
}
pub struct Surface { device: u64, shared: Arc<Shared>, wake: Arc<dyn Fn() + Send + Sync>, finished: isize }
unsafe impl Send for Surface {}
impl Surface {
    /// `device`: the client's ID3D12Device; it is held as long as the surface lives. `wake`: called when the video card has finished a picture: a client
    /// that began to paint before that would have to paint once more, and a client held to a beat has no other paint before the next one.
    pub unsafe fn new(device: u64, wake: Box<dyn Fn() + Send + Sync>) -> (Self, Arc<Shared>) {
        method::<extern "system" fn(u64) -> u32>(device, 1)(device);
        let (shared, wake) = (Arc::new(Shared::default()), Arc::<dyn Fn() + Send + Sync>::from(wake));
        let finished = CreateEventW(0, 0, 0, 0);
        let (known, tell) = (shared.clone(), wake.clone());
        let waits = move || while WaitForSingleObject(finished, u32::MAX) == 0 {
            let Some(ring) = known.ring() else { continue };
            known.ready_at.store(now(), Relaxed);
            known.ready.store(ring.ready(), Release);
            tell()
        };
        let waits = finished != 0 && std::thread::Builder::new().name("engine pictures".into()).spawn(waits).is_ok();
        (Self { device, shared: shared.clone(), wake, finished: if waits { finished } else { 0 } }, shared)
    }
}
impl Drop for Surface { fn drop(&mut self) { unsafe { release(self.device) } } }
pub fn now() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

/// Nanoseconds the engine's thread worked on the match's loops, on the pictures, and on the client's questions (a part of the pictures).
pub static WORK: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
pub fn worked(on: usize, began: u64) { WORK[on].fetch_add(now() - began, Relaxed); }

/// How far the picture is between two loops, 0..1: set by whoever draws pictures between them (live.rs).
pub static mut PART: f32 = 0.0;

unsafe fn method<F: Copy>(object: u64, k: u64) -> F { std::mem::transmute_copy(&r64(r64(object) + 8 * k)) }
unsafe fn release(object: u64) { if object != 0 { method::<extern "system" fn(u64) -> u32>(object, 2)(object); } }
/// An interface's id as it lies in memory.
const fn id(u: u128) -> [u64; 2] { [(u >> 96) as u32 as u64 | ((u >> 80) as u16 as u64) << 32 | ((u >> 64) as u16 as u64) << 48, (u as u64).swap_bytes()] }
const TEXTURE: [u64; 2] = id(0x6f15aaf2_d208_4e89_9ab4_489535d34f9c); // ID3D11Texture2D
const DEVICE1: [u64; 2] = id(0xa04bfb29_08ef_43d6_a49c_a9bdbdcbe686); // ID3D11Device1
const DEVICE5: [u64; 2] = id(0x8ffde202_a0e7_45df_9e01_e837801b5ea0); // ID3D11Device5
const CONTEXT4: [u64; 2] = id(0x917600da_f58c_4c33_98d8_3e15b390fa24); // ID3D11DeviceContext4
const FENCE11: [u64; 2] = id(0xaffde9d1_1df7_4bb7_8a34_0f46251dab80); // ID3D11Fence
const FENCE12: [u64; 2] = id(0x0a753dcf_c4d8_4b91_adf6_be5a60d95a76); // ID3D12Fence
const RESOURCE12: [u64; 2] = id(0x696442be_a72e_4059_bc79_5b5c98040fad); // ID3D12Resource
const FACTORY4: [u64; 2] = id(0x1bc6ea02_ef36_464f_bf0c_21ca39e5168a); // IDXGIFactory4
const ADAPTER: [u64; 2] = id(0x2411e7e1_12ac_4ccf_bd14_9798e8534dc0); // IDXGIAdapter
type Ask = extern "system" fn(u64, *const [u64; 2], *mut u64) -> i32;
unsafe fn interface(object: u64, id: &[u64; 2]) -> Result<u64, i32> {
    let mut out = 0;
    match method::<Ask>(object, 0)(object, id, &mut out) { r if r < 0 => Err(r), _ => Ok(out) }
}

/// The adapter (IDXGIAdapter) of the client's device: the engine's device has to be on the same one.
pub unsafe fn adapter(surface: &Surface) -> Result<u64, String> {
    let mut luid = 0u64;
    method::<extern "system" fn(u64, *mut u64) -> u64>(surface.device, 43)(surface.device, &mut luid);
    let mut factory = 0;
    let r = CreateDXGIFactory1(&FACTORY4, &mut factory);
    if r < 0 { return Err(format!("IDXGIFactory4: {r:x}")) }
    let mut adapter = 0;
    let r = method::<extern "system" fn(u64, u64, *const [u64; 2], *mut u64) -> i32>(factory, 26)(factory, luid, &ADAPTER, &mut adapter);
    release(factory);
    if r < 0 { return Err(format!("the client's video card {luid:x} was not found: {r:x}")) }
    Ok(adapter)
}

/// What the engine's side keeps of a ring: its own views of the same textures.
struct Mine { ring: Arc<Ring>, device: u64, source: u32, frames: [u64; SLOTS], minimaps: [u64; SLOTS], fence: u64, context: u64 }
impl Drop for Mine { fn drop(&mut self) { unsafe { for x in self.frames.iter().chain(&self.minimaps) { release(*x) } release(self.fence); release(self.context) } } }
static mut MINES: [Option<Mine>; 1 + eyes::MOST] = [const { None }; 1 + eyes::MOST];
static mut NUMBERS: [u64; 1 + eyes::MOST] = [0; 1 + eyes::MOST];
unsafe fn mine() -> Option<&'static Mine> { (*std::ptr::addr_of!(MINES))[0].as_ref() }
/// So many cameras beside the main one: the textures of the others go.
unsafe fn only(count: usize) {
    let all = &mut *std::ptr::addr_of_mut!(MINES);
    for k in count + 1..all.len() { if all[k].take().is_some() { if let Some(s) = &*std::ptr::addr_of!(super::live::SURFACE) { s.shared.is(k, None) } } }
}

/// The picture is finished: `buffer` (ID3D11Texture2D) holds it, `minimap` the texture with the minimap's own picture and its place there
/// (left, top, right, bottom). Hands both to the client.
pub unsafe fn picture(surface: &Surface, device: u64, context: u64, buffer: u64, minimap: Option<(u64, [u32; 4])>, at: u32, ar: super::ar::Told) {
    let began = now();
    if surface.shared.error().is_some() { return }
    if let Err(why) = hand_over(surface, device, context, buffer, minimap, at, ar) {
        println!("the picture cannot be given to the client: {why}");
        *surface.shared.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
    }
    surface.shared.spent.fetch_add(now() - began, Relaxed);
    if !eyes::is_main() { return }
    keeps_pace();
    if !super::open::OPENING && r64(img(0x3388b18)) != 0 {
        let size = mine().map_or((1, 1), |m| m.ring.size);
        let began = now();
        super::tactics::quietly(|| { look::answer(&surface.shared, size); super::ar::between_pictures() }); // the script's table is part of the match's check sum
        worked(2, began);
    }
    // PLAY_HOLD=LOOP:SECONDS: the engine stands at the first picture of that loop, so that the client's window can be looked at
    static mut HOLD: Option<Option<(u32, u64)>> = None;
    if (*std::ptr::addr_of!(HOLD)).is_none() { HOLD = Some(std::env::var("PLAY_HOLD").ok().and_then(|v| { let (a, b) = v.split_once(':')?; Some((a.parse().ok()?, b.parse().ok()?)) })) }
    if let Some(Some((_, seconds))) = HOLD.filter(|h| h.is_some_and(|h| at >= h.0)) { HOLD = Some(None); std::thread::sleep(std::time::Duration::from_secs(seconds)) }
}
/// So many pictures the engine may be ahead of the video card. A swap chain of the system sees to that in Present
/// (IDXGIDevice1::SetMaximumFrameLatency, 3 unless told otherwise: the game tells nothing), ours (chain.rs) has no such thing: without it the
/// engine gave the card picture upon picture while the card was still at a slow one, and the driver took the device for hung.
const AHEAD: u64 = 3;
/// How far the engine was ahead when its last picture was finished: for gpu.rs.
pub static LAG: AtomicU64 = AtomicU64::new(0);
unsafe fn keeps_pace() {
    static mut DONE: isize = 0;
    static mut WAITS: Option<bool> = None;
    let Some(mine) = mine() else { return };
    let number = NUMBERS[0];
    LAG.store(number.saturating_sub(mine.ring.ready()), Relaxed); // of a lost device: all is done
    if WAITS.is_none() { WAITS = Some(std::env::var_os("PLAY_NOWAIT").is_none()); DONE = CreateEventW(0, 0, 0, 0) }
    if WAITS != Some(true) || number <= AHEAD || DONE == 0 { return }
    let (due, began) = (number - AHEAD, now());
    if mine.ring.ready() >= due { return }
    // Register the fence once. The mixer shares this thread and must run
    // even when a shader or a long GPU frame holds up presentation.
    if method::<extern "system" fn(u64, u64, isize) -> i32>(mine.ring.fence, 9)(mine.ring.fence, due, DONE) < 0 { return }
    while mine.ring.ready() < due && now() - began < 10_000_000_000 {
        if WaitForSingleObject(DONE, 5) == u32::MAX { return }
        super::kernel::real_ones_go_on();
    }
}
/// The picture gets another size, as the client itself does it when its window has (0x13769c0, message 5): the size it keeps, what the
/// device is to be like (0x26a450), the device set to that (0xc9dce0), the interface laid out anew.
/// Called after Present, when nothing of the picture is under way.
pub unsafe fn resized((w, h): (u32, u32)) {
    let screen = r64(img(0x3763520));
    let device = if screen == 0 { 0 } else { r64(screen + 0x80) };
    if device == 0 { return }
    let mut wish = [0u64; 6];
    w32(img(0x39429b8), w);
    w32(img(0x39429b4), h);
    super::call(Target::Rva(0x26a450), &[wish.as_mut_ptr() as u64]);
    super::call(Target::Rva(0xc9dce0), &[device, wish.as_ptr() as u64, 0]);
    super::call(Target::Rva(0x6c50d0), &[]);
}
unsafe fn hand_over(surface: &Surface, device: u64, context: u64, buffer: u64, minimap: Option<(u64, [u32; 4])>, at: u32, ar: super::ar::Told) -> Result<(), String> {
    let mut d = [0u32; 11]; // D3D11_TEXTURE2D_DESC: width, height, levels, layers, format, samples, ...
    method::<extern "system" fn(u64, *mut u32)>(buffer, 10)(buffer, d.as_mut_ptr());
    if d[5] != 1 { return Err(format!("the picture has {} samples", d[5])) }
    let minimap = minimap.filter(|_| eyes::is_main());
    let small = minimap.map_or((0, 0), |(from, c)| {
        let mut m = [0u32; 11]; // it can be larger than the picture
        method::<extern "system" fn(u64, *mut u32)>(from, 10)(from, m.as_mut_ptr());
        (c[2].min(m[0]).saturating_sub(c[0]), c[3].min(m[1]).saturating_sub(c[1]))
    });
    let small = if small.0 == 0 || small.1 == 0 { (0, 0) } else { small };
    let eye = eyes::AT;
    let own = &mut (*std::ptr::addr_of_mut!(MINES))[eye];
    let last = &mut (*std::ptr::addr_of_mut!(NUMBERS))[eye];
    let same = own.as_ref().is_some_and(|m| m.ring.size == (d[0], d[1]) && m.source == d[4] && m.ring.minimap == small && m.device == device);
    if !same {
        *own = None;
        let mine = ring(surface.device, device, context, (d[0], d[1]), small, d[4], if eye == 0 { SLOTS } else { FEWER })?;
        *last = 0; // of this fence
        surface.shared.is(eye, Some(mine.ring.clone()));
        *own = Some(mine);
    }
    let mine = own.as_ref().unwrap();
    let ring = &mine.ring;
    let newest = ring.newest.load(Acquire);
    // the newest stays, and the one before it as long as another texture is free
    let free = |s: &Slot, stay: u64| { let n = s.number.load(Acquire); s.frame != 0 && (n == 0 || n + stay <= newest) && s.users.compare_exchange(0, WRITTEN_TO, AcqRel, Acquire).is_ok() };
    let Some(k) = ring.slots.iter().position(|s| free(s, 2)).or_else(|| ring.slots.iter().position(|s| free(s, 1))) else { 
        surface.shared.skipped.fetch_add(1, Relaxed);
        // nobody gets it, but the pace is kept by it too
        *last += 1;
        method::<extern "system" fn(u64, u64, u64) -> i32>(mine.context, 147)(mine.context, mine.fence, *last);
        method::<extern "system" fn(u64)>(context, 111)(context); // Flush
        return Ok(())
    };
    let slot = &ring.slots[k];
    slot.number.store(0, Release);
    method::<extern "system" fn(u64, u64, u64)>(context, 47)(context, mine.frames[k], buffer); // CopyResource
    if let Some((from, c)) = minimap.filter(|_| small.0 != 0) {
        let place = [c[0], c[1], 0, c[0] + small.0, c[1] + small.1, 1];
        // CopySubresourceRegion(to, 0, x, y, z, from, 0, box)
        method::<extern "system" fn(u64, u64, u32, u32, u32, u32, u64, u32, *const u32)>(context, 46)(context, mine.minimaps[k], 0, 0, 0, 0, from, 0, place.as_ptr());
    }
    *last += 1;
    let r = method::<extern "system" fn(u64, u64, u64) -> i32>(mine.context, 147)(mine.context, mine.fence, *last);
    if r < 0 { slot.users.store(0, Release); return Err(format!("Signal: {r:x}")) }
    method::<extern "system" fn(u64)>(context, 111)(context); // Flush
    *slot.told.lock().unwrap_or_else(|e| e.into_inner()) = ar;
    slot.at.store(at, Relaxed);
    slot.part.store(PART.to_bits(), Relaxed);
    slot.made.store(now(), Relaxed);
    slot.number.store(*last, Release);
    slot.users.store(0, Release);
    ring.newest.store(*last, Release);
    if eye != 0 { return Ok(()) } // the client looks at these when it has a new one of the main camera
    surface.shared.made.fetch_add(1, Relaxed);
    // SetEventOnCompletion
    if surface.finished == 0 || method::<extern "system" fn(u64, u64, isize) -> i32>(ring.fence, 9)(ring.fence, *last, surface.finished) < 0 { (surface.wake)() }
    Ok(())
}
unsafe fn ring(device12: u64, device: u64, context: u64, size: (u32, u32), minimap: (u32, u32), source: u32, slots: usize) -> Result<Mine, String> {
    let format = match source { 27 | 28 | 29 => 28, 87 | 90 | 91 => 87, _ => return Err(format!("a picture of the format {source}")) };
    let why = |what: &'static str| move |r: i32| format!("{what}: {r:x}");
    let mut mine = Mine { device, source, frames: [0; SLOTS], minimaps: [0; SLOTS], fence: 0, context: 0,
        ring: Arc::new(Ring { size, minimap, format, slots: std::array::from_fn(|_| Slot { frame: 0, minimap: 0, number: 0.into(), users: 0.into(), at: 0.into(), part: 0.into(), made: 0.into(), told: Default::default() }), fence: 0, newest: 0.into() }) };
    mine.context = interface(context, &CONTEXT4).map_err(why("ID3D11DeviceContext4"))?;
    let (device1, device5) = (interface(device, &DEVICE1).map_err(why("ID3D11Device1"))?, interface(device, &DEVICE5).map_err(why("ID3D11Device5"))?);
    let made = (|| {
        let ring = Arc::get_mut(&mut mine.ring).unwrap();
        for k in 0..slots {
            (ring.slots[k].frame, mine.frames[k]) = both(device12, device1, size, format)?;
            if minimap.0 != 0 { (ring.slots[k].minimap, mine.minimaps[k]) = both(device12, device1, minimap, format)? }
        }
        // ID3D12Device::CreateFence(first value, SHARED, ...), opened by ID3D11Device5::OpenSharedFence
        let r = method::<extern "system" fn(u64, u64, u32, *const [u64; 2], *mut u64) -> i32>(device12, 36)(device12, 0, 1, &FENCE12, &mut ring.fence);
        if r < 0 { return Err(format!("CreateFence: {r:x}")) }
        let handle = handle(device12, ring.fence)?;
        let r = method::<extern "system" fn(u64, u64, *const [u64; 2], *mut u64) -> i32>(device5, 67)(device5, handle, &FENCE11, &mut mine.fence);
        CloseHandle(handle);
        if r < 0 { return Err(format!("OpenSharedFence: {r:x}")) }
        Ok(())
    })();
    release(device1);
    release(device5);
    made.map(|_| mine)
}
/// For gpu.rs: a fence of the client's device, as that one and as the engine's see it, and the context that can set it.
pub unsafe fn marks(surface: &Surface, device: u64, context: u64) -> Result<[u64; 3], String> {
    let (mut here, mut there) = (0, 0);
    let r = method::<extern "system" fn(u64, u64, u32, *const [u64; 2], *mut u64) -> i32>(surface.device, 36)(surface.device, 0, 1, &FENCE12, &mut here);
    if r < 0 { return Err(format!("CreateFence: {r:x}")) }
    let (handle, device5) = (handle(surface.device, here)?, interface(device, &DEVICE5).map_err(|r| format!("ID3D11Device5: {r:x}"))?);
    let r = method::<extern "system" fn(u64, u64, *const [u64; 2], *mut u64) -> i32>(device5, 67)(device5, handle, &FENCE11, &mut there);
    CloseHandle(handle);
    release(device5);
    if r < 0 { return Err(format!("OpenSharedFence: {r:x}")) }
    Ok([here, there, interface(context, &CONTEXT4).map_err(|r| format!("ID3D11DeviceContext4: {r:x}"))?])
}
unsafe fn handle(device12: u64, object: u64) -> Result<u64, String> {
    let mut handle = 0;
    let r = method::<extern "system" fn(u64, u64, u64, u32, u64, *mut u64) -> i32>(device12, 31)(device12, object, 0, 0x1000_0000, 0, &mut handle);
    if r < 0 { Err(format!("CreateSharedHandle: {r:x}")) } else { Ok(handle) }
}
/// One texture as both devices see it.
unsafe fn both(device12: u64, device1: u64, (w, h): (u32, u32), format: u32) -> Result<(u64, u64), String> {
    #[repr(C)] struct Desc { dimension: u32, alignment: u64, width: u64, height: u32, layers: u16, levels: u16, format: u32, samples: u32, quality: u32, layout: u32, flags: u32 }
    let desc = Desc { dimension: 3, alignment: 0, width: w as u64, height: h, layers: 1, levels: 1, format, samples: 1, quality: 0, layout: 0, flags: 0x1 | 0x20 }; // a target (Direct3D 11 shares no other), simultaneous access
    let heap = [1u32, 0, 0, 0, 0]; // DEFAULT
    let (mut here, mut there) = (0, 0);
    let r = method::<extern "system" fn(u64, *const u32, u32, *const Desc, u32, u64, *const [u64; 2], *mut u64) -> i32>(device12, 27)(device12, heap.as_ptr(), 1, &desc, 0, 0, &RESOURCE12, &mut here);
    if r < 0 { return Err(format!("CreateCommittedResource {w}x{h}: {r:x}")) }
    let handle = handle(device12, here).inspect_err(|_| release(here))?;
    let r = method::<extern "system" fn(u64, u64, *const [u64; 2], *mut u64) -> i32>(device1, 48)(device1, handle, &TEXTURE, &mut there);
    CloseHandle(handle);
    if r < 0 { release(here); return Err(format!("OpenSharedResource1: {r:x}")) }
    Ok((here, there))
}
#[link(name = "dxgi")] extern "system" { fn CreateDXGIFactory1(id: *const [u64; 2], out: *mut u64) -> i32; }
#[link(name = "kernel32")] extern "system" { fn CloseHandle(handle: u64) -> i32; }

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
