//! Holograms in the match: rings, zones, ways, domes and lines that lie on the ground and stand between the heroes. The client says what there
//! is to be seen (`Scene`, `Talk::holograms`), in the world's units; a point can go with a unit. The engine's own picture gets them, so the
//! camera, the ground and the places of the heroes are those of just this picture, whatever moves.
//!
//! When. The frame of the world (GameUI/WorldPanel) draws the scene into its own targets with one depth texture (R24G8, D3D11 can read it).
//! Then one call writes the finished scene into the chain's buffer, and the interface follows. In between the same depth may be cleared for
//! portraits, so it is copied before (`cleared`). The holograms are drawn when the first frame of the interface comes (`frame_draws`): over the
//! finished scene and under every bar, name and panel. (Traced with the context's methods, with a picture of the buffer after every call, 27.12.2026.)
//!
//! What lies on the ground is no picture of lines: a box around it is drawn, and every pixel of it asks the depth which place of the world it
//! shows. A place much higher than the ground the game goes by (`tactics::heights`, asked for once a map and then again bit by bit) belongs
//! to a hero, a tree or a wall: nothing is drawn there. ar.hlsl has the shapes.
//!
//! Nothing of the match is touched; every state of the context that is set here is put back.
use super::{screen, state, surface::{camera, look}, system::Machine};
use crate::rt::*;
use std::sync::{Arc, Mutex, OnceLock};

/// A place of the world, or one that goes with a unit: then `at` is counted from where the unit is drawn. The height is counted from the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place { pub at: [f32; 3], pub unit: u32 }
impl Place {
    pub fn ground(at: [f32; 2]) -> Self { Self { at: [at[0], at[1], 0.0], unit: 0 } }
    pub fn over(at: [f32; 2], height: f32) -> Self { Self { at: [at[0], at[1], height], unit: 0 } }
    pub fn unit(tag: u32, height: f32) -> Self { Self { at: [0.0, 0.0, height], unit: tag } }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern { #[default] None, Hatch, Cross, Grid, Dots, Moving }
/// Dashes: how long one is, the gap after it, and how fast they go, in units and units a second. A length of 0: a whole line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dashes { pub length: f32, pub gap: f32, pub speed: f32 }
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// A ring; `sweep` radians of it from `from` on, counted from +x to +y. The fill is what it encloses.
    Ring { at: Place, radius: f32, from: f32, sweep: f32 },
    /// A way over the ground with a head as long as `head` at its end (0: none).
    Way { points: Vec<Place>, head: f32 },
    /// An area with these corners.
    Area { points: Vec<Place> },
    /// A slice of a circle: which way it looks and half of its opening, radians.
    Slice { at: Place, radius: f32, toward: f32, half: f32 },
    /// A line with a sign at every unit.
    Ruler { from: Place, to: Place },
    Cross { at: Place, radius: f32 },
    Dome { at: Place, radius: f32, height: f32 },
    /// A line through the air; in its middle it is so much higher.
    Line { from: Place, to: Place, arch: f32 },
    /// A wall of light over a ring, or over the sides of an area.
    Wall { at: Place, radius: f32, points: Vec<Place>, height: f32 },
    /// A ring that hangs in the air.
    Halo { at: Place, radius: f32 },
    /// A round picture on the ground (`face`), its head away from an eye that is turned by `yaw`. That of a hidden unit is there only where the
    /// unit itself would be seen.
    Face { at: Place, radius: f32, number: u8, yaw: f32 },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub form: Form,
    /// Red, green, blue, alpha as the screen has them, 0..1: of the lines, and of what is inside.
    pub color: [f32; 4], pub fill: [f32; 4], pub pattern: Pattern,
    /// How wide the line is, in units; it is never thinner than a pixel and a half.
    pub width: f32, pub glow: f32, pub dashes: Dashes, /// how much of it all is there, 0..1
    pub shown: f32,
}
impl Shape {
    pub fn new(form: Form, color: [f32; 4]) -> Self { Self { form, color, fill: [0.0; 4], pattern: Pattern::None, width: 0.09, glow: 0.8, dashes: Dashes::default(), shown: 1.0 } }
    pub fn fill(mut self, alpha: f32, pattern: Pattern) -> Self { self.fill = [self.color[0], self.color[1], self.color[2], alpha]; self.pattern = pattern; self }
    pub fn width(mut self, width: f32) -> Self { self.width = width; self }
    pub fn glow(mut self, glow: f32) -> Self { self.glow = glow; self }
    pub fn dashes(mut self, length: f32, gap: f32, speed: f32) -> Self { self.dashes = Dashes { length, gap, speed }; self }
    pub fn shown(mut self, shown: f32) -> Self { self.shown = shown; self }
}
/// All that is to be seen. `marks` are places the client wants to know the pixels of, for the texts it writes itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene { pub shapes: Vec<Shape>, pub marks: Vec<Place> }
/// The camera of one picture: row vectors, the world to the clip space and back; the picture's size in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Look { pub eye: [f32; 3], pub to_clip: [f64; 16], pub to_world: [f64; 16], pub size: [f32; 2] }
impl Look {
    fn by(m: &[f64; 16], q: [f64; 4]) -> [f64; 4] { std::array::from_fn(|k| (0..4).map(|r| q[r] * m[4 * r + k]).sum()) }
    /// The pixel a place of the world is seen in.
    pub fn pixel(&self, at: [f32; 3]) -> Option<[f32; 2]> {
        let v = Self::by(&self.to_clip, [at[0] as f64, at[1] as f64, at[2] as f64, 1.0]);
        (v[3] > 0.01).then(|| [((v[0] / v[3] * 0.5 + 0.5) * self.size[0] as f64) as f32, ((0.5 - v[1] / v[3] * 0.5) * self.size[1] as f64) as f32])
    }
    /// Which way one looks through a pixel.
    pub fn way(&self, pixel: [f32; 2]) -> [f32; 3] {
        let v = Self::by(&self.to_world, [pixel[0] as f64 / self.size[0] as f64 * 2.0 - 1.0, 1.0 - pixel[1] as f64 / self.size[1] as f64 * 2.0, 0.9, 1.0]);
        std::array::from_fn(|k| (v[k] / v[3]) as f32 - self.eye[k])
    }
}
/// What a picture was made with: the camera (none: holograms were not asked for then), the scene, and where the marks of the scene are in it, in
/// its pixels.
#[derive(Clone, Default)]
pub struct Told { pub look: Option<Look>, pub scene: Option<Arc<Scene>>, pub marks: Vec<Option<[f32; 2]>> }
/// Somebody wants holograms, or to draw some.
fn is_on() -> bool { !super::show::dance::places().is_empty() || LEARN.load(std::sync::atomic::Ordering::Relaxed) || WANTED.lock().unwrap_or_else(|e| e.into_inner()).is_some() }

static WANTED: Mutex<Option<Arc<Scene>>> = Mutex::new(None);
/// From the next picture on.
pub fn show(scene: Option<Arc<Scene>>) { *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = scene.filter(|s| !s.shapes.is_empty() || !s.marks.is_empty()) }
/// The round pictures: so many, of so many pixels across, red, green, blue, alpha.
pub const FACES: usize = 16;
pub const FACE: usize = 128;
static FACES_ARE: Mutex<(u32, [Option<Arc<Vec<u8>>>; FACES])> = Mutex::new((0, [const { None }; FACES]));
pub fn face(number: usize, pixels: Arc<Vec<u8>>) {
    if number >= FACES || pixels.len() != FACE * FACE * 4 { return }
    let mut all = FACES_ARE.lock().unwrap_or_else(|e| e.into_inner());
    all.1[number] = Some(pixels);
    all.0 += 1;
}
/// Pictures with holograms, and nanoseconds the engine's thread spent on them.
pub static DRAWN: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];
/// Why there are none.
pub static ERROR: Mutex<Option<String>> = Mutex::new(None);
fn fails(why: String) { println!("holograms: {why}"); *ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some(why) }

// ---- the ground
/// The heights of a map's ground, one for every unit of the world, from the corner on.
#[derive(Clone, Default)]
pub struct Ground { pub left: i32, pub bottom: i32, pub wide: usize, pub high: usize, pub heights: Arc<Vec<f32>> }
impl Ground {
    pub fn at(&self, [x, y]: [f32; 2]) -> f32 {
        let (x, y) = ((x - self.left as f32).clamp(0.0, (self.wide - 1) as f32), (y - self.bottom as f32).clamp(0.0, (self.high - 1) as f32));
        let (i, j) = ((x as usize).min(self.wide - 2), (y as usize).min(self.high - 2));
        let (u, v) = (x - i as f32, y - j as f32);
        let h = |i: usize, j: usize| self.heights[j * self.wide + i];
        (h(i, j) * (1.0 - u) + h(i + 1, j) * u) * (1.0 - v) + (h(i, j + 1) * (1.0 - u) + h(i + 1, j + 1) * u) * v
    }
    /// Where a look from `eye` along `way` meets it.
    pub fn meets(&self, eye: [f32; 3], way: [f32; 3]) -> Option<[f32; 3]> {
        let on = |t: f32| [eye[0] + way[0] * t, eye[1] + way[1] * t, eye[2] + way[2] * t];
        let above = |t: f32| { let q = on(t); q[2] - self.at([q[0], q[1]]) };
        let long = way.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let (step, mut t) = (0.25 / long, 0.0);
        if above(0.0) <= 0.0 { return None }
        while t * long < 400.0 {
            // far above the ground one may go faster: it is nowhere steeper than the look
            let next = t + step.max(above(t) * 0.3 / long);
            if above(next) <= 0.0 {
                let (mut a, mut b) = (t, next);
                for _ in 0..16 { let m = (a + b) * 0.5; if above(m) > 0.0 { a = m } else { b = m } }
                return Some(on(b));
            }
            t = next;
        }
        None
    }
}
static GROUND: Mutex<Option<Arc<Ground>>> = Mutex::new(None);
/// The ground of the match that is shown, as soon as it is known. It is asked for while there are holograms or `learn(true)`.
pub fn ground() -> Option<Arc<Ground>> { GROUND.lock().unwrap_or_else(|e| e.into_inner()).clone() }
static LEARN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn learn_the_ground(on: bool) { LEARN.store(on, std::sync::atomic::Ordering::Relaxed) }

#[derive(Default)]
struct Land { of: (u64, [i32; 4]), ground: Ground, /// the next one to be asked
    next: usize, all: bool, /// goes up with every change, for the texture
    version: u32, /// lowest and highest of 8 x 8 cells
    blocks: Vec<[f32; 2]> }
static mut LAND: Option<Land> = None;
const BLOCK: usize = 8;
impl Land {
    fn block(&self, k: usize) -> [f32; 2] {
        let g = &self.ground;
        let across = g.wide.div_ceil(BLOCK);
        let (i, j) = (k % across * BLOCK, k / across * BLOCK);
        let mut out = [f32::MAX, f32::MIN];
        for y in j..(j + BLOCK + 1).min(g.high) { for x in i..(i + BLOCK + 1).min(g.wide) { let h = g.heights[y * g.wide + x]; out = [out[0].min(h), out[1].max(h)] } }
        out
    }
    /// The lowest and the highest ground between these places.
    fn between(&self, lo: [f32; 2], hi: [f32; 2]) -> [f32; 2] {
        let g = &self.ground;
        let cell = |v: f32, from: i32, most: usize| ((v - from as f32).max(0.0) as usize).min(most - 1) / BLOCK;
        let across = g.wide.div_ceil(BLOCK);
        let mut out = [f32::MAX, f32::MIN];
        for j in cell(lo[1], g.bottom, g.high)..=cell(hi[1], g.bottom, g.high) { for i in cell(lo[0], g.left, g.wide)..=cell(hi[0], g.left, g.wide) { let b = self.blocks[j * across + i]; out = [out[0].min(b[0]), out[1].max(b[1])] } }
        out
    }
    fn is_new(&mut self) {
        self.version += 1;
        *GROUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(self.ground.clone()));
    }
}
/// Between two pictures: the heights of the map's ground, two thousand at once; when all are known a few again and again, for a map can change.
pub unsafe fn between_pictures() {
    let kept = XMM;
    learn();
    XMM = kept;
}
unsafe fn learn() {
    if super::LOOP == 0 || !is_on() { return }
    let land = (*std::ptr::addr_of_mut!(LAND)).get_or_insert_with(Land::default);
    let sides = camera::cameras().map;
    let of = (r64(r64(img(0x3388b18)) + 0x2a0), sides);
    if sides[2] <= sides[0] || sides[3] <= sides[1] { return }
    if land.of != of {
        let (left, bottom) = (sides[0] - 8, sides[1] - 8);
        let (wide, high) = ((sides[2] + 8 - left) as usize + 1, (sides[3] + 8 - bottom) as usize + 1);
        *land = Land { of, ground: Ground { left, bottom, wide, high, heights: Arc::new(vec![0.0; wide * high]) }, version: land.version, ..Land::default() };
        *GROUND.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    let (from, count, wide) = (land.next, land.ground.heights.len(), land.ground.wide);
    let to = count.min(from + if land.all { 256 } else { 2048 });
    let places: Vec<[f32; 2]> = (from..to).map(|k| [(land.ground.left + (k % wide) as i32) as f32, (land.ground.bottom + (k / wide) as i32) as f32]).collect();
    let told = super::tactics::heights(&places);
    if land.ground.heights[from..to] != told[..] {
        Arc::make_mut(&mut land.ground.heights)[from..to].copy_from_slice(&told);
        if land.all {
            let across = wide.div_ceil(BLOCK);
            for j in (from / wide).saturating_sub(1) / BLOCK..=(to - 1) / wide / BLOCK { for i in 0..across { let b = land.block(j * across + i); land.blocks[j * across + i] = b } }
            land.is_new();
        }
    }
    land.next = to % count;
    if to == count && !land.all {
        land.all = true;
        land.blocks = (0..wide.div_ceil(BLOCK) * land.ground.high.div_ceil(BLOCK)).map(|k| land.block(k)).collect();
        land.is_new();
    }
}

// ---- Direct3D 11
unsafe fn method<F: Copy>(object: u64, k: u64) -> F { std::mem::transmute_copy(&r64(r64(object) + 8 * k)) }
unsafe fn release(object: u64) { if object != 0 { method::<extern "system" fn(u64) -> u32>(object, 2)(object); } }
type Make = extern "system" fn(u64, *const u32, *const [u64; 2], *mut u64) -> i32;
#[repr(C)] #[derive(Clone, Copy, Default)]
struct Row { head: [u32; 4], color: [f32; 4], fill: [f32; 4], a: [f32; 4], b: [f32; 4], turn: [f32; 4], more: [f32; 4], lo: [f32; 4], hi: [f32; 4] }
#[repr(C)] #[derive(Clone, Copy)]
struct Frame { to_clip: [f32; 16], to_world: [f32; 16], eye: [f32; 4], size: [f32; 4], land: [f32; 4] }
const FRAME: u32 = std::mem::size_of::<Frame>() as u32;
/// A buffer the processor writes and the shaders read by rows, and its view.
#[derive(Default)] struct Rows { buffer: u64, view: u64, room: usize }
struct Tools { device: u64, shaders: [u64; 4], frame: u64, sampler: u64, blend: u64, no_depth: u64, raster: [u64; 2], shapes: Rows, points: Rows, land: [u64; 2], land_of: u32, faces: [u64; 2], faces_of: u32, depth: (u64, u64) }
static mut TOOLS: Option<Tools> = None;
/// The compiled shaders: made on a thread of their own, it takes a third of a second.
static CODE: OnceLock<Result<[Vec<u8>; 4], String>> = OnceLock::new();
fn code() -> Option<&'static Result<[Vec<u8>; 4], String>> {
    static BEGUN: std::sync::Once = std::sync::Once::new();
    BEGUN.call_once(|| { std::thread::spawn(|| CODE.get_or_init(compiled)); });
    CODE.get()
}
fn compiled() -> Result<[Vec<u8>; 4], String> {
    #[link(name = "kernel32")] extern "system" { fn LoadLibraryExW(name: *const u16, file: u64, flags: u32) -> u64; fn GetProcAddress(module: u64, name: *const u8) -> usize; }
    // PLAY_AR_SHADER=FILE: that one in place of the one inside, for trials
    let text = std::env::var("PLAY_AR_SHADER").ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| include_str!("ar.hlsl").to_owned());
    let at = unsafe { GetProcAddress(LoadLibraryExW(state::wide("d3dcompiler_47.dll").as_ptr(), 0, 0x800), b"D3DCompile\0".as_ptr()) };
    if at == 0 { return Err("this system has no D3DCompile".into()) }
    let compile: extern "system" fn(*const u8, usize, *const u8, u64, u64, *const u8, *const u8, u32, u32, *mut u64, *mut u64) -> i32 = unsafe { std::mem::transmute(at) };
    let one = |entry: &str, target: &str| unsafe {
        let (mut code, mut said) = (0u64, 0u64);
        let r = compile(text.as_ptr(), text.len(), b"ar.hlsl\0".as_ptr(), 0, 0, format!("{entry}\0").as_ptr(), format!("{target}\0").as_ptr(), 1 << 15, 0, &mut code, &mut said);
        let bytes = |blob: u64| std::slice::from_raw_parts(method::<extern "system" fn(u64) -> u64>(blob, 3)(blob) as *const u8, method::<extern "system" fn(u64) -> usize>(blob, 4)(blob)).to_vec();
        let out = if r < 0 || code == 0 { Err(format!("{entry}: {r:x} {}", if said == 0 { String::new() } else { String::from_utf8_lossy(&bytes(said)).into_owned() })) } else { Ok(bytes(code)) };
        release(code);
        release(said);
        out
    };
    Ok([one("decal_vs", "vs_5_0")?, one("decal_ps", "ps_5_0")?, one("solid_vs", "vs_5_0")?, one("solid_ps", "ps_5_0")?])
}
unsafe fn made(device: u64, k: u64, desc: &[u32], first: *const [u64; 2], what: &str) -> Result<u64, String> {
    let mut out = 0;
    match method::<Make>(device, k)(device, desc.as_ptr(), first, &mut out) { r if r < 0 => Err(format!("{what}: {r:x}")), _ => Ok(out) }
}
unsafe fn view(device: u64, resource: u64, desc: &[u32], what: &str) -> Result<u64, String> {
    let mut out = 0;
    match method::<extern "system" fn(u64, u64, *const u32, *mut u64) -> i32>(device, 7)(device, resource, desc.as_ptr(), &mut out) { r if r < 0 => Err(format!("{what}: {r:x}")), _ => Ok(out) }
}
impl Rows {
    unsafe fn put(&mut self, device: u64, context: u64, bytes: &[u8], row: usize) -> Result<(), String> {
        let count = (bytes.len() / row).max(1);
        if count > self.room {
            release(self.view);
            release(self.buffer);
            *self = Self::default();
            let room = count.next_power_of_two().max(64);
            // bytes, DYNAMIC, a shader's, written by the processor, STRUCTURED, a row
            self.buffer = made(device, 3, &[(room * row) as u32, 2, 8, 0x10000, 0x40, row as u32], std::ptr::null(), "a buffer")?;
            self.view = view(device, self.buffer, &[0, 1, 0, room as u32, 0, 0], "a buffer's view")?;
            self.room = room;
        }
        written(context, self.buffer, bytes)
    }
}
/// Map (WRITE_DISCARD), Unmap
unsafe fn written(context: u64, buffer: u64, bytes: &[u8]) -> Result<(), String> {
    let mut at = [0u64; 2];
    let r = method::<extern "system" fn(u64, u64, u32, u32, u32, *mut u64) -> i32>(context, 14)(context, buffer, 0, 4, 0, at.as_mut_ptr());
    if r < 0 { return Err(format!("Map: {r:x}")) }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at[0] as *mut u8, bytes.len());
    method::<extern "system" fn(u64, u64, u32)>(context, 15)(context, buffer, 0);
    Ok(())
}
fn bytes_of<T: Copy>(all: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(all.as_ptr() as *const u8, std::mem::size_of_val(all)) } }
unsafe fn tools(device: u64, code: &[Vec<u8>; 4]) -> Result<Tools, String> {
    let shader = |k: usize| {
        let mut out = 0;
        let r = method::<extern "system" fn(u64, *const u8, usize, u64, *mut u64) -> i32>(device, if k % 2 == 0 { 12 } else { 15 })(device, code[k].as_ptr(), code[k].len(), 0, &mut out);
        if r < 0 { Err(format!("a shader: {r:x}")) } else { Ok(out) }
    };
    let mut blend = [0u32; 66]; // D3D11_BLEND_DESC: two switches, then eight targets of eight words
    blend[2..10].copy_from_slice(&[1, 2, 6, 1, 2, 6, 1, 0xf]); // ONE, INV_SRC_ALPHA, ADD, the same for alpha, all channels
    Ok(Tools {
        device, shaders: [shader(0)?, shader(1)?, shader(2)?, shader(3)?],
        frame: made(device, 3, &[FRAME, 2, 4, 0x10000, 0, 0], std::ptr::null(), "the constants")?,
        // MIN_MAG_MIP_LINEAR, CLAMP three times, bias, anisotropy, NEVER, four of the border, from, to
        sampler: made4(device, 23, &[0x15, 3, 3, 3, 0, 1, 1, 0, 0, 0, 0, 0, f32::MAX.to_bits()], "the sampler")?,
        blend: made4(device, 20, &blend, "the blending")?,
        no_depth: made4(device, 21, &[0, 0, 8, 0, 0xffff, 1, 1, 1, 8, 1, 1, 1, 8], "the depth's state")?,
        // SOLID; of a box on the ground only the sides away from the eye, so one can stand in it: they are the clockwise ones; of the rest both
        raster: [made4(device, 22, &[3, 3, 0, 0, 0, 0, 0, 0, 0, 0], "the raster's state")?, made4(device, 22, &[3, 1, 0, 0, 0, 0, 0, 0, 0, 0], "the raster's state")?],
        shapes: Rows::default(), points: Rows::default(), land: [0; 2], land_of: 0, faces: [0; 2], faces_of: u32::MAX, depth: (0, 0),
    })
}
/// The states are made of a description alone.
unsafe fn made4(device: u64, k: u64, desc: &[u32], what: &str) -> Result<u64, String> {
    let mut out = 0;
    match method::<extern "system" fn(u64, *const u32, *mut u64) -> i32>(device, k)(device, desc.as_ptr(), &mut out) { r if r < 0 => Err(format!("{what}: {r:x}")), _ => Ok(out) }
}

/// What the context is set to, as far as `draw` changes it: read before, set again after.
struct Kept { targets: [u64; 8], depth: u64, layout: u64, topology: u32, vs: u64, ps: u64, gs: u64, hs: u64, ds: u64, vs_constants: u64, ps_constants: u64, vs_views: [u64; 5], ps_views: [u64; 5], vs_sampler: u64, ps_sampler: u64, blend: (u64, [f32; 4], u32), depth_state: (u64, u32), raster: u64, areas: (u32, [[f32; 6]; 16]) }
unsafe fn p<T>(x: &mut T) -> u64 { x as *mut T as u64 }
unsafe fn set(context: u64, k: u64, a: &[u64]) {
    let w = |n: usize| a.get(n).copied().unwrap_or(0);
    method::<extern "system" fn(u64, u64, u64, u64, u64, u64)>(context, k)(context, w(0), w(1), w(2), w(3), w(4))
}
impl Kept {
    unsafe fn of(c: u64) -> Self {
        let mut k: Kept = std::mem::zeroed();
        set(c, 89, &[8, p(&mut k.targets), p(&mut k.depth)]);
        set(c, 78, &[p(&mut k.layout)]);
        set(c, 83, &[p(&mut k.topology)]);
        for (n, to) in [(76, &mut k.vs), (74, &mut k.ps), (82, &mut k.gs), (98, &mut k.hs), (102, &mut k.ds)] { set(c, n, &[p(to), 0, 0]) }
        set(c, 72, &[0, 1, p(&mut k.vs_constants)]);
        set(c, 77, &[0, 1, p(&mut k.ps_constants)]);
        set(c, 84, &[0, 5, p(&mut k.vs_views)]);
        set(c, 73, &[0, 5, p(&mut k.ps_views)]);
        set(c, 85, &[0, 1, p(&mut k.vs_sampler)]);
        set(c, 75, &[0, 1, p(&mut k.ps_sampler)]);
        let (state, factor, mask) = (p(&mut k.blend.0), p(&mut k.blend.1), p(&mut k.blend.2));
        set(c, 91, &[state, factor, mask]);
        let (state, reference) = (p(&mut k.depth_state.0), p(&mut k.depth_state.1));
        set(c, 92, &[state, reference]);
        set(c, 94, &[p(&mut k.raster)]);
        k.areas.0 = 16;
        let (count, all) = (p(&mut k.areas.0), p(&mut k.areas.1));
        set(c, 95, &[count, all]);
        k
    }
    unsafe fn back(mut self, c: u64) {
        let none = [0u64; 5];
        set(c, 8, &[0, 5, none.as_ptr() as u64]); // the depth is not read any more before it is drawn into
        set(c, 33, &[8, p(&mut self.targets), self.depth]);
        set(c, 17, &[self.layout]);
        set(c, 24, &[self.topology as u64]);
        for (n, x) in [(11, self.vs), (9, self.ps), (23, self.gs), (60, self.hs), (64, self.ds)] { set(c, n, &[x, 0, 0]) }
        set(c, 7, &[0, 1, p(&mut self.vs_constants)]);
        set(c, 16, &[0, 1, p(&mut self.ps_constants)]);
        set(c, 25, &[0, 5, p(&mut self.vs_views)]);
        set(c, 8, &[0, 5, p(&mut self.ps_views)]);
        set(c, 26, &[0, 1, p(&mut self.vs_sampler)]);
        set(c, 10, &[0, 1, p(&mut self.ps_sampler)]);
        set(c, 35, &[self.blend.0, p(&mut self.blend.1), self.blend.2 as u64]);
        set(c, 36, &[self.depth_state.0, self.depth_state.1 as u64]);
        set(c, 43, &[self.raster]);
        set(c, 44, &[self.areas.0 as u64, p(&mut self.areas.1)]);
        for x in self.targets.iter().chain(&self.vs_views).chain(&self.ps_views).chain([&self.depth, &self.layout, &self.vs, &self.ps, &self.gs, &self.hs, &self.ds, &self.vs_constants, &self.ps_constants, &self.vs_sampler, &self.ps_sampler, &self.blend.0, &self.depth_state.0, &self.raster]) { release(*x) }
    }
}

/// The scene's own depth in this picture (its texture; only compared), known when the scene is drawn into several targets at once; u64::MAX when
/// all is done. `KEPT`: its copy, made before it is cleared for the portraits; `COPIED`: in this picture.
static mut SCENE: u64 = 0;
static mut KEPT: (u64, (u32, u32)) = (0, (0, 0));
static mut COPIED: bool = false;
static mut NOW: Option<Told> = None;
/// The depth the holograms were drawn with.
static mut LAST: u64 = 0;
/// For a picture that is just finished, before `told`: the scene's depth, what leads from the picture to the world, and the camera's place.
pub unsafe fn depth_of_the_scene() -> Option<(u64, [f64; 16], [f64; 3])> {
    let depth = if COPIED { KEPT.0 } else if SCENE == u64::MAX { LAST } else { SCENE };
    let camera = super::call(Target::Rva(0x6a4af0), &[]);
    if depth == 0 || camera == 0 { return None }
    let matrix = |at: u64| -> [f64; 16] { std::array::from_fn(|k| rd::<f32>(camera + at + 4 * k as u64) as f64) };
    let from = inverse(&matrix(0x50))?;
    Some((depth, inverse(&times(&matrix(0x50), &matrix(0x90)))?, [from[12], from[13], from[14]]))
}
/// OMSetRenderTargets(count, views, depth), before it is done.
pub unsafe fn targets(a: &[u64; 16]) {
    if SCENE != 0 || (a[1] as u32) < 2 || a[2] == 0 || a[3] == 0 || r64(a[2]) == 0 || r64(a[2] + 8) == 0 || !is_on() { return }
    let texture = screen::resource(a[3]);
    if size_of(texture).0 == screen::size() { SCENE = texture }
}
/// The size of a texture and its format.
unsafe fn size_of(texture: u64) -> ((u32, u32), u32) {
    let mut d = [0u32; 11];
    method::<extern "system" fn(u64, *mut u32)>(texture, 10)(texture, d.as_mut_ptr());
    ((d[0], d[1]), d[4])
}
/// ClearDepthStencilView(view, what, ...): the first time the scene's depth itself (1) goes, it is kept.
pub unsafe fn cleared(m: &mut Machine, a: &[u64; 16]) -> u64 {
    if SCENE != 0 && SCENE != u64::MAX && !COPIED && a[2] as u32 & 1 != 0 && screen::resource(a[1]) == SCENE {
        let size = size_of(SCENE).0;
        if KEPT.0 == 0 || KEPT.1 != size {
            release(KEPT.0);
            KEPT = (0, size);
            let (mut device, mut d) = (0u64, [0u32; 11]);
            set(a[0], 3, &[p(&mut device)]); // GetDevice
            release(device);
            method::<extern "system" fn(u64, *mut u32)>(SCENE, 10)(SCENE, d.as_mut_ptr());
            match made(device, 5, &d, std::ptr::null(), "the depth's copy") { Ok(texture) => KEPT.0 = texture, Err(why) => { fails(why); show(None) } }
        }
        if KEPT.0 != 0 { set(a[0], 47, &[KEPT.0, SCENE]); COPIED = true } // CopyResource
    }
    super::boot::as_it_is(m, a)
}
/// A frame of the interface is about to be drawn, with `how` (the second argument of 0x144df30). The engine's OnRender (0x1376100) walks over the
/// interface twice (0x1424530, its fourth argument): 0 in the midst of the scene, for the frames that lie under its last passes, 1 when the scene
/// is finished; `how` has that number at +8 (2: into a texture, 0x1421cf0). The first frame of the walk 1 is the moment. Until 28.12.2026 it was
/// guessed from the textures, and a frame of the walk 0 that went into the chain's buffer drew the holograms under the scene's glow: lost.
pub unsafe fn frame_draws(c: u64, how: u64) {
    if SCENE == 0 || SCENE == u64::MAX || rd::<u8>(how + 8) != 1 { return }
    let mut target = 0u64;
    set(c, 89, &[1, p(&mut target)]);
    let is_moment = target != 0 && screen::resource(target) == screen::resource_of_the_chain();
    release(target);
    if !is_moment { return }
    let depth = if COPIED { KEPT.0 } else { SCENE };
    LAST = depth;
    SCENE = u64::MAX; // once a picture
    let began = super::surface::now();
    let kept = XMM;
    if let Err(why) = draw(c, depth) { fails(why); show(None) }
    XMM = kept;
    DRAWN[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    DRAWN[1].fetch_add(super::surface::now() - began, std::sync::atomic::Ordering::Relaxed);
}
pub(super) unsafe fn status_anchor(tag: u32) -> Option<[f32; 2]> {
    let look = (*std::ptr::addr_of!(NOW)).as_ref()?.look?;
    let xy = look::drawn_at(tag)?;
    let height = (*std::ptr::addr_of!(LAND)).as_ref().filter(|l| l.all)
        .map_or(super::surface::camera::NOW.shown.at[2], |l| l.ground.at(xy));
    look.pixel([xy[0], xy[1], height])
}

/// The picture goes to the client: what it was made with. The next one begins.
pub unsafe fn told() -> Told {
    (SCENE, COPIED) = (0, false);
    let now = (*std::ptr::addr_of_mut!(NOW)).take();
    now.unwrap_or_default()
}

fn times(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] { std::array::from_fn(|k| (0..4).map(|n| a[k / 4 * 4 + n] * b[n * 4 + k % 4]).sum()) }
fn inverse(m: &[f64; 16]) -> Option<[f64; 16]> {
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| if c < 4 { m[r * 4 + c] } else { (c - 4 == r) as u8 as f64 }));
    for c in 0..4 {
        let best = (c..4).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs()))?;
        if a[best][c].abs() < 1e-300 { return None }
        a.swap(c, best);
        let by = a[c][c];
        for x in &mut a[c] { *x /= by }
        for r in (0..4).filter(|r| *r != c) { let k = a[r][c]; for n in 0..8 { a[r][n] -= k * a[c][n] } }
    }
    Some(std::array::from_fn(|k| a[k / 4][k % 4 + 4]))
}
unsafe fn draw(c: u64, depth: u64) -> Result<(), String> {
    let scene = WANTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let camera = super::call(Target::Rva(0x6a4af0), &[]);
    if camera == 0 { return Ok(()) }
    let matrix = |at: u64| -> [f64; 16] { std::array::from_fn(|k| rd::<f32>(camera + at + 4 * k as u64) as f64) };
    let seen = matrix(0x50);
    let to_clip = times(&seen, &matrix(0x90));
    let (Some(to_world), Some(from)) = (inverse(&to_clip), inverse(&seen)) else { return Ok(()) };
    let eye: [f32; 3] = std::array::from_fn(|k| from[12 + k] as f32);
    let size = screen::size();
    let look = Look { eye, to_clip, to_world, size: [size.0 as f32, size.1 as f32] };
    NOW = Some(Told { look: Some(look), ..Told::default() });
    let Some(scene) = scene else { return Ok(()) };
    let Some(land) = (*std::ptr::addr_of!(LAND)).as_ref().filter(|l| l.all) else { return Ok(()) };

    let seat = |place: &Place| -> Option<[f32; 3]> {
        let at = if place.unit == 0 { [place.at[0], place.at[1]] } else { let u = look::drawn_at(place.unit)?; [u[0] + place.at[0], u[1] + place.at[1]] };
        Some([at[0], at[1], land.ground.at(at) + place.at[2]])
    };
    let marks = scene.marks.iter().map(|m| look.pixel(seat(m)?)).collect();
    NOW = Some(Told { look: Some(look), scene: Some(scene.clone()), marks });
    if std::env::var_os("PLAY_AR").is_some() && super::LOOP % 50 == 0 {
for m in scene.marks.iter().filter(|m| m.unit != 0) { if let Some(u) = look::drawn_at(m.unit) { println!("loop {}: unit {:x} is drawn at {u:?}, the ground there {}", super::LOOP, m.unit, land.ground.at([u[0], u[1]])) } }
    }
    if scene.shapes.is_empty() { return Ok(()) }

    let code = match code() { None => return Ok(()), Some(Err(why)) => return Err(why.clone()), Some(Ok(code)) => code };
    let mut device = 0u64;
    set(c, 3, &[p(&mut device)]); // GetDevice
    release(device); // the engine holds it
    let kept_tools = &mut *std::ptr::addr_of_mut!(TOOLS);
    if kept_tools.as_ref().is_none_or(|t| t.device != device) { *kept_tools = Some(tools(device, code)?) }
    let t = kept_tools.as_mut().unwrap();

    // the shapes as the shaders read them: those of the ground first, then those of the air
    let (mut rows, mut air, mut points): (Vec<Row>, Vec<(Row, u32)>, Vec<[f32; 4]>) = Default::default();
    for s in &scene.shapes {
        let mut row = Row { head: [0, s.pattern as u32, points.len() as u32, 0], color: s.color, fill: s.fill, b: [0.0, 0.0, s.dashes.gap, s.width], turn: [0.0, 0.0, s.dashes.length, s.dashes.speed], more: [0.0, 0.0, s.glow, s.shown], ..Row::default() };
        let mut all = |list: &[Place], row: &mut Row| -> bool {
            let from = points.len();
            for x in list { let Some(x) = seat(x) else { points.truncate(from); return false }; points.push([x[0], x[1], x[2], 0.0]) }
            (row.head[2], row.head[3]) = (from as u32, list.len() as u32);
            true
        };
        let put = |row: &mut Row, at: [f32; 3], w: f32| row.a = [at[0], at[1], at[2], w];
        let mut corners = 0; // of what stands in the air
        let bounds: Vec<[f32; 2]> = match &s.form {
            Form::Ring { at, radius, from, sweep } => { let Some(at) = seat(at) else { continue }; put(&mut row, at, *radius); (row.turn[0], row.turn[1]) = (*from, *sweep); vec![[at[0] - radius, at[1] - radius], [at[0] + radius, at[1] + radius]] }
            Form::Way { points: list, head } => { if list.len() < 2 || !all(list, &mut row) { continue } row.head[0] = 1; row.more[1] = *head; vec![] }
            Form::Area { points: list } => { if list.len() < 3 || !all(list, &mut row) { continue } row.head[0] = 2; vec![] }
            Form::Slice { at, radius, toward, half } => { let Some(at) = seat(at) else { continue }; row.head[0] = 3; put(&mut row, at, *radius); (row.turn[0], row.turn[1]) = (*toward, *half); vec![[at[0] - radius, at[1] - radius], [at[0] + radius, at[1] + radius]] }
            Form::Ruler { from, to } => { let (Some(a), Some(b)) = (seat(from), seat(to)) else { continue }; row.head[0] = 4; put(&mut row, a, 0.0); row.b = [b[0], b[1], b[2], s.width]; vec![[a[0], a[1]], [b[0], b[1]]] }
            Form::Cross { at, radius } => { let Some(at) = seat(at) else { continue }; row.head[0] = 5; put(&mut row, at, *radius); vec![[at[0] - radius, at[1] - radius], [at[0] + radius, at[1] + radius]] }
            Form::Face { at, radius, number, yaw } => {
                // The replacement portrait belongs on the tactical map only.
                if !super::surface::eyes::is_main() || at.unit != 0 && !super::surface::person::would_be_seen(at.unit) { continue }
                let Some(at) = seat(at) else { continue };
                (row.head[0], row.turn[0], row.turn[1]) = (6, *yaw, *number as f32);
                put(&mut row, at, *radius);
                vec![[at[0] - radius, at[1] - radius], [at[0] + radius, at[1] + radius]]
            }
            Form::Dome { at, radius, height } => { let Some(at) = seat(at) else { continue }; row.head[0] = 10; put(&mut row, at, *radius); row.more[0] = *height; corners = 64 * 20 * 6; vec![] }
            Form::Line { from, to, arch } => { let (Some(a), Some(b)) = (seat(from), seat(to)) else { continue }; row.head[0] = 11; put(&mut row, a, 0.0); row.b = [b[0], b[1], b[2], s.width]; row.turn[1] = s.dashes.gap; row.more[0] = *arch; corners = 48 * 6; vec![] }
            Form::Wall { at, radius, points: list, height } => { let Some(at) = seat(at) else { continue }; if !all(list, &mut row) { continue } row.head[0] = 12; put(&mut row, at, *radius); row.more[0] = *height; corners = 96 * 6; vec![] }
            Form::Halo { at, radius } => { let Some(at) = seat(at) else { continue }; row.head[0] = 13; put(&mut row, at, *radius); row.turn[1] = s.dashes.gap; corners = 6; vec![] }
        };
        if corners > 0 { air.push((row, corners)); continue }
        let places = bounds.into_iter().chain(points[row.head[2] as usize..][..row.head[3] as usize].iter().map(|x| [x[0], x[1]]));
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for x in places { for k in 0..2 { lo[k] = lo[k].min(x[k]); hi[k] = hi[k].max(x[k]) } }
        // the ruler's signs, the glow and the head of a way reach out
        let out = s.width + 0.9 + row.more[1] * 0.7;
        for k in 0..2 { lo[k] -= out; hi[k] += out }
        let [low, high] = land.between(lo, hi);
        (row.lo, row.hi) = ([lo[0], lo[1], low - 4.0, 0.0], [hi[0], hi[1], high + 1.5, 0.0]);
        rows.push(row);
    }
    let decals = rows.len();
    // the farther first
    air.sort_by(|x, y| { let far = |r: &Row| (0..3).map(|k| (r.a[k] - eye[k]).powi(2)).sum::<f32>(); far(&y.0).total_cmp(&far(&x.0)) });
    rows.extend(air.iter().map(|x| x.0));
    if rows.is_empty() { return Ok(()) }
    t.shapes.put(device, c, bytes_of(&rows), std::mem::size_of::<Row>())?;
    t.points.put(device, c, bytes_of(&points), 16)?;

    if t.land_of != land.version {
        for x in &mut t.land { release(std::mem::take(x)) }
        let first = [land.ground.heights.as_ptr() as u64, (land.ground.wide * 4) as u64]; // the values, bytes of a row
        t.land[0] = made(device, 5, &[land.ground.wide as u32, land.ground.high as u32, 1, 1, 41, 1, 0, 1, 8, 0, 0], &first, "the ground")?; // R32_FLOAT, IMMUTABLE
        t.land[1] = view(device, t.land[0], &[41, 4, 0, 1, 0, 0], "the ground's view")?;
        t.land_of = land.version;
    }
    let faces = FACES_ARE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if t.faces_of != faces.0 {
        for x in &mut t.faces { release(std::mem::take(x)) }
        let nothing = vec![0u8; FACE * FACE * 4];
        let first = faces.1.each_ref().map(|one| [one.as_ref().map_or(nothing.as_ptr(), |one| one.as_ptr()) as u64, (FACE * 4) as u64]);
        t.faces[0] = made(device, 5, &[FACE as u32, FACE as u32, 1, FACES as u32, 28, 1, 0, 1, 8, 0, 0], first.as_ptr(), "the faces")?; // R8G8B8A8_UNORM, IMMUTABLE
        t.faces[1] = view(device, t.faces[0], &[28, 5, 0, 1, 0, FACES as u32], "the faces' view")?; // TEXTURE2DARRAY
        t.faces_of = faces.0;
    }
    if t.depth.0 != depth {
        release(t.depth.1); // a copy of another size may have the old one's place: its view goes with KEPT's change
        t.depth = (0, 0);
        t.depth = (depth, view(device, depth, &[46, 4, 0, 1, 0, 0], "the depth's view")?); // R24_UNORM_X8_TYPELESS; the view holds the texture
    }

    let kept = Kept::of(c);
    let target = kept.targets[0];
    set(c, 33, &[1, p(&mut { target }), 0]);
    set(c, 17, &[0]);
    set(c, 24, &[4]); // triangles
    for n in [23, 60, 64] { set(c, n, &[0, 0, 0]) }
    let views = [t.depth.1, t.land[1], t.shapes.view, t.points.view, t.faces[1]];
    set(c, 8, &[0, 5, views.as_ptr() as u64]);
    set(c, 25, &[0, 5, views.as_ptr() as u64]);
    for n in [10, 26] { set(c, n, &[0, 1, &t.sampler as *const u64 as u64]) }
    for n in [7, 16] { set(c, n, &[0, 1, &t.frame as *const u64 as u64]) }
    set(c, 35, &[t.blend, 0, 0xffff_ffff]);
    set(c, 36, &[t.no_depth, 0]);
    set(c, 43, &[t.raster[0]]);
    let area = [0.0f32, 0.0, size.0 as f32, size.1 as f32, 0.0, 1.0];
    set(c, 44, &[1, area.as_ptr() as u64]);
    let single = |m: &[f64; 16]| m.map(|x| x as f32);
    let time = (super::surface::now() / 1_000_000 % 3_600_000) as f32 / 1000.0;
    let mut frame = Frame { to_clip: single(&to_clip), to_world: single(&to_world), eye: [eye[0], eye[1], eye[2], (1.0 / (to_clip[1].powi(2) + to_clip[5].powi(2) + to_clip[9].powi(2)).sqrt()) as f32], size: [size.0 as f32, size.1 as f32, time, 0.0], land: [land.ground.left as f32, land.ground.bottom as f32, land.ground.wide as f32, land.ground.high as f32] };
    let mut went = Ok(());
    if decals > 0 {
        went = written(c, t.frame, bytes_of(&[frame]));
        set(c, 11, &[t.shaders[0], 0, 0]);
        set(c, 9, &[t.shaders[1], 0, 0]);
        set(c, 21, &[36, decals as u64, 0, 0]);
    }
    set(c, 43, &[t.raster[1]]);
    set(c, 11, &[t.shaders[2], 0, 0]);
    set(c, 9, &[t.shaders[3], 0, 0]);
    for (k, (_, corners)) in air.iter().enumerate() {
        frame.size[3] = (decals + k) as f32;
        went = went.and(written(c, t.frame, bytes_of(&[frame])));
        set(c, 21, &[*corners as u64, 1, 0, 0]);
    }
    kept.back(c);
    went
}

/// PLAY_AR=FILE, for trials with the player: a shape in every line, its form and its numbers, then red, green, blue, the share of the fill and the
/// number of its pattern: `ring X Y RADIUS`, `slice X Y RADIUS TOWARD HALF`, `ruler X Y X Y`, `cross X Y RADIUS`, `dome X Y RADIUS`,
/// `line X Y Z X Y Z ARCH`, `wall X Y RADIUS`, `halo X Y Z RADIUS`, `way X Y X Y ...`, `area X Y X Y ...`, each `/ R G B FILL PATTERN DASH`.
pub fn of_a_file() {
    let Some(text) = std::env::var("PLAY_AR").ok().and_then(|f| std::fs::read_to_string(f).ok()) else { return };
    let shapes = text.lines().filter_map(|line| {
        let (what, look) = line.split_once('/')?;
        let mut words = what.split_whitespace();
        let name = words.next()?;
        let n: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
        let l: Vec<f32> = look.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        let list = || n.chunks_exact(2).map(|x| Place::ground([x[0], x[1]])).collect::<Vec<_>>();
        let at = Place::ground([n[0], n[1]]);
        let form = match name {
            "ring" => Form::Ring { at, radius: n[2], from: 0.0, sweep: std::f32::consts::TAU },
            "slice" => Form::Slice { at, radius: n[2], toward: n[3], half: n[4] },
            "ruler" => Form::Ruler { from: at, to: Place::ground([n[2], n[3]]) },
            "cross" => Form::Cross { at, radius: n[2] },
            "dome" => Form::Dome { at, radius: n[2], height: n[2] * 0.7 },
            "line" => Form::Line { from: Place::over([n[0], n[1]], n[2]), to: Place::over([n[3], n[4]], n[5]), arch: n[6] },
            "wall" => Form::Wall { at, radius: n[2], points: Vec::new(), height: 2.5 },
            "halo" => Form::Halo { at: Place::over([n[0], n[1]], n[2]), radius: n[3] },
            "way" => Form::Way { points: list(), head: 1.1 },
            "area" => Form::Area { points: list() },
            _ => return None,
        };
        let pattern = [Pattern::None, Pattern::Hatch, Pattern::Cross, Pattern::Grid, Pattern::Dots, Pattern::Moving][l[4] as usize % 6];
        Some(Shape::new(form, [l[0], l[1], l[2], 1.0]).fill(l[3], pattern).dashes(l[5], l[5] * 0.6, 0.8).width(0.12))
    }).collect();
    show(Some(Arc::new(Scene { shapes, marks: Vec::new() })));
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
