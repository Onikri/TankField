//! The match drawn by the engine itself: `--draw FOLDER` leaves the client the graphics device it asks for (Direct3D 11) and gives it
//! the system's own libraries, a window nobody sees and the user's graphics options. The picture is taken out of the swap chain when
//! the engine presents it and written to FOLDER as PNG. Without `--draw` nothing here is used.
//!
//!     --draw FOLDER [--shots LOOP,LOOP,...]    PLAY_SIZE=2560x1440   PLAY_RENDERDOC=...\renderdoc.dll: each shot is a capture as well
use super::{boot, disk, state, stop, system::{machine, note, Machine}};
use crate::rt::*;

pub static mut ON: bool = false;
/// The size of the picture: the one of the reference frames.
pub static mut SIZE: (u32, u32) = (2560, 1440);
static mut FOLDER: Option<std::path::PathBuf> = None;
static mut SHOTS: Vec<u32> = Vec::new();
static mut WINDOW: u64 = 0;
/// The client's own function for the messages of its windows; the keys that are down.
static mut PROCEDURE: u64 = 0;
static mut DOWN: [bool; 256] = [false; 256];
/// --keys LOOP:KEY[+KEY...],...: pressed at that loop (virtual key numbers, hexadecimal), as a person at the keyboard would.
static mut KEYS: Vec<(u32, Vec<u8>)> = Vec::new();
/// device, its immediate context, swap chain
static mut DEVICE: [u64; 3] = [0; 3];
pub unsafe fn device() -> [u64; 3] { DEVICE }
#[path = "chain.rs"]
mod chain;
#[path = "scale.rs"]
pub mod scale;
static mut PRESENTED: u64 = 0;
static mut RENDERDOC: u64 = 0;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: u64, flags: u32) -> u64;
    fn GetProcAddress(module: u64, name: *const u8) -> u64;
    fn GetModuleHandleW(name: *const u16) -> u64;
    fn GetLastError() -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(class: *const u64) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: u64, menu: u64, instance: u64, with: u64) -> u64;
    fn DefWindowProcW(window: u64, message: u32, a: u64, b: u64) -> u64;
    fn MonitorFromPoint(at: u64, how: u32) -> u64;
    fn PeekMessageW(message: *mut u64, window: u64, from: u32, to: u32, how: u32) -> i32;
    fn DispatchMessageW(message: *const u64) -> u64;
}

/// The options of the user's own Variables.txt that say how the picture is drawn; nothing else of that file is read.
const GRAPHICS: [&str; 96] = ["alternateLowTextures", "ambientenvironmentmap", "antialias", "aolight", "architecturePreference", "cheapquadselection", "creepnormalmap", "creepQuality",
    "creepselfshadow", "creeptrans", "creepUseGroundNormalTexture", "deff", "deffspec", "deffspecpow", "depthDisp", "dof", "extrapostprocessbuffer", "fogvolume", "foliagedensity",
    "foliagequality", "gamma", "globalhdr", "glossmaps", "GraphicsApi", "GraphicsOptionEffectsDetail", "GraphicsOptionLightingQuality", "GraphicsOptionModelQuality",
    "GraphicsOptionOverallQualityVer7[21]", "GraphicsOptionPhysicsQuality", "GraphicsOptionPortraits", "GraphicsOptionPostProcessing", "GraphicsOptionReflections",
    "GraphicsOptionShaderDetail", "GraphicsOptionShadowQuality", "GraphicsOptionSSAO", "GraphicsOptionTerrainQuality", "GraphicsOptionTextureQuality[2]", "halo", "hdr8bit",
    "highqualityframeblur", "highqualityhaloblur", "highqualityhaloblurgame", "lightingLevel", "lightmap", "lightmapcastshadows", "linearDepth", "localao", "localhdr", "localight",
    "localplayerfinder", "localShadows", "lowqualitymodels", "normalmap", "normalzieHalfVector", "OptionRevision", "parallax", "particlelod", "particleobjects", "particleterrain",
    "physicsClothEnabled", "physicsdensity", "physicsMaxComplexRagdolls", "physicsRagdollsEnabled", "pixellight", "portraits3d", "preBlendedCreep", "ribbonlod", "shadowmapsize",
    "shadows", "simplifiedCloaking", "simplifiedShaders", "soft", "softshadows", "softshadowTaps", "spec", "splatlod", "ssparticles", "targettexeldensity", "terrainHeightmapBlend",
    "TerrainTextureLowResCacheSize", "TerrainTextureSize", "texQualityLevel", "transparentshadows", "treadlod", "useLowqualitymodels", "watercaustics", "waterdeptheffects",
    "waterflipbook", "waterreflection", "waterrendertargetformat", "waterrendertargetsize", "watershadow", "alternateclock", "cursorscale", "ProximityAttack", "refreshrate"];
/// How loud what is, and what is to be heard: as the user has it in the game.
const SOUND: [&str; 19] = ["mastervolume", "music", "musicvolume", "MusicContinuous", "soundambience", "soundambiencevolume", "soundeffects", "soundeffectsvolume", "soundui", "sounduivolume",
    "altsoundtrack", "soundvoices", "soundvoicesvolume", "soundready", "soundreadyvolume", "sounderrors", "soundheadphonemode", "soundchannels", "SoundQuality"];
/// The options the user has set in the game: Variables.txt of the documents; empty without the game.
pub fn options_of_the_user() -> String {
    std::env::var("USERPROFILE").ok().and_then(|p| std::fs::read_to_string(format!("{p}\\Documents\\Heroes of the Storm\\Variables.txt")).ok()).unwrap_or_default()
}
/// What the client's Variables.txt says in the place of the two lines that keep it from drawing.
pub unsafe fn variables() -> String {
    let own = options_of_the_user();
    let mut out: String = own.lines().filter(|l| l.split_once('=').is_some_and(|(name, _)| GRAPHICS.contains(&name.trim()))).map(|l| format!("{}\r\n", l.trim_end())).collect();
    if out.is_empty() { println!("no graphics options of the user's were found: the client's own") }
    let (w, h) = SIZE;
    for l in own.lines().filter(|l| l.split_once('=').is_some_and(|(name, _)| SOUND.contains(&name.trim()))) { out += &format!("{}\r\n", l.trim_end()) }
    // of the ways out the sound library knows the one that is answered (sound.rs)
    out += &format!("sound=true\r\nsoundoutput=WINMM\r\ndisplaymode=0\r\nvsync=false\r\nwidth={w}\r\nheight={h}\r\nwindowwidth={w}\r\nwindowheight={h}\r\nwindowx=0\r\nwindowy=0\r\nwindowstate=1\r\n");
    out
}

/// Reads the options; from here on the client draws.
pub unsafe fn begin(folder: &str, shots: Option<String>) {
    ON = true;
    let folder = std::path::absolute(folder).expect("--draw FOLDER");
    std::fs::create_dir_all(&folder).expect("--draw FOLDER");
    FOLDER = Some(folder);
    super::ar::of_a_file();
    if let Some((w, h)) = std::env::var("PLAY_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))) { SIZE = (w, h) }
    SHOTS = shots.iter().flat_map(|s| s.split(',')).map(|x| x.parse().expect("--shots LOOP,LOOP,...")).collect();
    SHOTS.sort_unstable();
    let args: Vec<String> = std::env::args().collect();
    HIDE = super::option(&args, "--hide").map(|f| (std::path::absolute(f).expect("--hide FILE"), None, Vec::new()));
    PANELS = super::option(&args, "--panels").map(|f| std::path::absolute(f).expect("--panels FILE"));
    KEYS = super::option(&std::env::args().collect::<Vec<_>>(), "--keys").iter().flat_map(|s| s.split(',')).map(|x| x.split_once(':').expect("--keys LOOP:KEY"))
        .map(|(l, k)| (l.parse().expect("a loop"), k.split('+').map(|v| u8::from_str_radix(v, 16).expect("a virtual key's number")).collect())).collect();
    if let Ok(path) = std::env::var("PLAY_RENDERDOC") { renderdoc(&path) } // before the first library of Direct3D
}

/// The client draws for a program around it (live.rs): what it draws into is told by surface.rs, keys and panels come as commands.
pub unsafe fn begin_live() {
    ON = true;
    HIDE = Some((std::path::PathBuf::new(), None, Vec::new()));
    if let Some((w, h)) = std::env::var("PLAY_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))) { SIZE = (w, h) }
}
/// The panels to hide or to draw apart, as the lines of a --hide file.
pub unsafe fn hide(lines: Vec<String>) {
    let lines = lines.into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    match &mut *std::ptr::addr_of_mut!(HIDE) { Some(h) => h.2 = lines, None => HIDE = Some((std::path::PathBuf::new(), None, lines)) }
}
/// Another size of the picture: the window has it from here on, the client hears of it as of any window (WM_SIZE).
pub unsafe fn resize(w: u32, h: u32) { if (w, h) != SIZE { SIZE = (w, h); SAID.push([5, 0, (h as u64) << 16 | w as u64]) } }

/// The system's libraries the client draws with; those the game brings (D3DX) come from its own folder.
const LIBRARIES: [&str; 4] = ["d3d11.dll", "dxgi.dll", "d3dcompiler_47.dll", "d3dx11_42.dll"];
pub unsafe fn library(short: &str) -> Option<u64> {
    if !ON || !LIBRARIES.contains(&short) { return None }
    static mut KNOWN: Vec<(String, u64)> = Vec::new();
    if let Some((_, h)) = (*std::ptr::addr_of!(KNOWN)).iter().find(|k| k.0 == short) { return Some(*h) }
    let module = if short == "d3dx11_42.dll" { LoadLibraryExW(state::wide(&boot::beside_the_game(short)).as_ptr(), 0, 8) } else { LoadLibraryExW(state::wide(short).as_ptr(), 0, 0x800) }; // System32
    if module == 0 { stop(&format!("{short} cannot be loaded: {}", GetLastError())) }
    boot::opened(module);
    KNOWN.push((short.into(), module));
    Some(module)
}
/// A function of one of these libraries, asked for by its name or called through the client's import cell.
pub unsafe fn function(m: &mut Machine, module: u64, name: &str) -> Option<u64> {
    if !ON { return None }
    let short = LIBRARIES.iter().find(|l| library(l) == Some(module))?;
    let at = GetProcAddress(module, format!("{name}\0").as_ptr());
    if at == 0 { m.error = GetLastError(); return Some(0) }
    boot::opened_at(at); // RenderDoc's own, when it looks on
    m.names.insert(at, format!("{short}!{name}"));
    Some(at)
}

type Answer = unsafe fn(&mut Machine, &[u64; 16]) -> u64;
unsafe fn rectangle(at: u64) -> u64 { let (w, h) = SIZE; w32(at, 0); w32(at + 4, 0); w32(at + 8, w); w32(at + 12, h); 1 }
unsafe extern "system" fn procedure(window: u64, message: u32, a: u64, b: u64) -> u64 { DefWindowProcW(window, message, a, b) }
/// The size the window, and with it the swap chain's buffers, has now.
static mut DRAWN: (u32, u32) = (0, 0);
/// The one window of the client, as large as the picture and never shown.
unsafe fn window() -> u64 {
    if WINDOW == 0 {
        let (name, (w, h)) = (state::wide("play screen"), SIZE);
        let mut class = [0u64; 10]; // WNDCLASSEXW
        class[0] = 80; class[1] = procedure as usize as u64; class[3] = GetModuleHandleW(std::ptr::null()); class[8] = name.as_ptr() as u64;
        RegisterClassExW(class.as_ptr());
        WINDOW = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, class[3], 0); // WS_POPUP
        if WINDOW == 0 { stop(&format!("no window: {}", GetLastError())) }
        DRAWN = (w, h);
    }
    WINDOW
}
/// These go before all other answers while the client draws.
pub unsafe fn answer(name: &str) -> Option<Answer> {
    if !ON { return None }
    #[allow(unused_unsafe)]
    Some(unsafe { match name {
        "RegisterClassExW" => |_, a| { if PROCEDURE == 0 { PROCEDURE = r64(a[0] + 8) } 0xc001 },
        "CreateWindowExW" => |m, _| { m.error = 0; window() },
        "GetKeyState" | "GetAsyncKeyState" => |_, a| if DOWN[a[0] as u8 as usize] { 0xffff_8000 } else { 0 },
        "GetForegroundWindow" | "GetActiveWindow" | "GetFocus" => |_, _| window(),
        "IsIconic" => |_, _| 0,
        "IsWindowVisible" | "IsWindowEnabled" => |_, _| 1,
        "GetClientRect" | "GetWindowRect" => |_, a| rectangle(a[1]),
        "ScreenToClient" | "ClientToScreen" => |_, _| 1,
        "GetKeyNameTextW" => |_, a| super::keys::name_of(a[0] as u32, a[1], a[2] as u32),
        "MonitorFromWindow" => |_, _| MonitorFromPoint(0, 1),
        "PeekMessageW" => |m, a| { // the system's own messages for the window that nobody sees stay here; the client gets those of SAID
            let mut message = [0u64; 8];
            while PeekMessageW(message.as_mut_ptr(), 0, 0, 0, 1) != 0 { DispatchMessageW(message.as_ptr()); }
            super::kernel::polled();
            if PROCEDURE == 0 || super::RUN.is_some() || a[4] as u32 & 1 == 0 || SAID.is_empty() { return 0 }
            let [what, w, l] = SAID.remove(0);
            if matches!(what, 0x100 | 0x101) { DOWN[w as u8 as usize] = what == 0x100 }
            w64(a[0], WINDOW); w64(a[0] + 8, what); w64(a[0] + 0x10, w); w64(a[0] + 0x18, l); w32(a[0] + 0x20, m.tick); w64(a[0] + 0x24, 0);
            1
        },
        "DispatchMessageW" => |_, a| super::call(Target::Address(PROCEDURE), &[r64(a[0]), r32(a[0] + 8) as u64, r64(a[0] + 0x10), r64(a[0] + 0x18)]),
        "D3D11CreateDeviceAndSwapChain" => create,
        "Present" => present,
        n if n.starts_with("chain method") => chain::answer,
        n if n.starts_with("gpu ") => super::gpu::called,
        "OMSetRenderTargets" => targets_are_set,
        "ClearDepthStencilView" => super::ar::cleared,
        "RSSetViewports" => viewports_are_set,
        "RSSetScissorRects" => scissors_are_set,
        "D3DX11CreateTextureFromMemory" | "D3DX11GetImageInfoFromMemory" | "D3DX11SaveTextureToFileW" => of_the_system,
        "CallNtPowerInformation" => |m, a| { // the processors' clocks, for as many as the client was told of; without an answer it shows the sign "the processor is throttled" (0x29ba00, 0xf97e60)
            let (to, room) = (a[3], a[4] as u32 as usize);
            if a[0] as u32 != 11 || to == 0 { return 0xc000_00bb }
            let mut all = [0u8; 24 * 1024];
            let mut words = *a;
            words[3] = all.as_mut_ptr() as u64; words[4] = all.len() as u64;
            let answer = of_the_system(m, &words);
            if answer as u32 == 0 { std::ptr::copy_nonoverlapping(all.as_ptr(), to as *mut u8, room.min(all.len())) }
            answer
        },
        // the mouse pointers are made of the game's pictures
        "GetDC" | "ReleaseDC" | "CreateDIBSection" | "DeleteObject" | "CreateIconIndirect" | "DestroyCursor" => of_the_system,
        _ => return None,
    } })
}
unsafe fn native(at: u64, a: &[u64; 16]) -> u64 { let m = machine(); let before = std::mem::replace(&mut m.target, at); let r = boot::as_it_is(m, a); m.target = before; r }

/// The system's own function behind an import cell of the client's.
unsafe fn of_the_system(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let at = match m.real.get(&m.target) {
        Some(at) => *at as u64,
        None => {
            let full = m.names[&m.target].clone();
            let (from, name) = full.split_once('!').unwrap();
            let module = library(from).unwrap_or_else(|| LoadLibraryExW(state::wide(from).as_ptr(), 0, 0x800));
            let at = GetProcAddress(module, format!("{name}\0").as_ptr());
            if at == 0 { stop(&format!("this system has no {full}")) }
            m.real.insert(m.target, at as usize);
            at
        }
    };
    let r = native(at, a);
    m.error = GetLastError();
    r
}

unsafe fn create(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let mut words = *a;
    if let Some(s) = &*std::ptr::addr_of!(super::live::SURFACE) { // inside the client: its video card; the kind is UNKNOWN when an adapter is given
        match super::surface::adapter(s) { Ok(adapter) => { words[0] = adapter; words[1] = 0 } Err(why) => stop(&format!("device: {why}")) }
    }
    let ours = a[8] != 0 && chain::wanted();
    if ours { (words[7], words[8]) = (0, 0) } // the device alone
    let r = boot::as_it_is(m, &words);
    println!("the graphics device: {:x}, feature level {:x}", r as u32, if a[10] != 0 { r32(a[10]) } else { 0 });
    if (r as i32) < 0 || a[8] == 0 { return r }
    super::gpu::made(m, r64(a[9]), r64(a[11]));
    if ours {
        w64(a[8], chain::make(m, r64(a[9]), a[7], SIZE));
        DEVICE = [r64(a[9]), r64(a[11]), r64(a[8])];
        m.names.insert(r64(r64(DEVICE[1]) + 8 * 53), "screen!ClearDepthStencilView".into());
        m.names.insert(r64(r64(DEVICE[1]) + 8 * 33), "screen!OMSetRenderTargets".into());
        m.names.insert(r64(r64(DEVICE[1]) + 8 * 44), "screen!RSSetViewports".into());
        m.names.insert(r64(r64(DEVICE[1]) + 8 * 45), "screen!RSSetScissorRects".into());
        m.names.insert(r64(r64(DEVICE[1]) + 8 * 44), "screen!RSSetViewports".into());
        m.names.insert(r64(r64(DEVICE[1]) + 8 * 45), "screen!RSSetScissorRects".into());
        return r;
    }
    DEVICE = [r64(a[9]), r64(a[11]), r64(a[8])];
    let at = r64(r64(DEVICE[2]) + 0x40);
    m.names.insert(at, "screen!Present".into());
    m.names.insert(r64(r64(DEVICE[1]) + 8 * 53), "screen!ClearDepthStencilView".into());
    m.names.insert(r64(r64(DEVICE[1]) + 8 * 33), "screen!OMSetRenderTargets".into());
    m.names.insert(r64(r64(DEVICE[1]) + 8 * 44), "screen!RSSetViewports".into());
    m.names.insert(r64(r64(DEVICE[1]) + 8 * 45), "screen!RSSetScissorRects".into());
    m.names.insert(r64(r64(DEVICE[1]) + 8 * 44), "screen!RSSetViewports".into());
    m.names.insert(r64(r64(DEVICE[1]) + 8 * 45), "screen!RSSetScissorRects".into());
    r
}
/// A panel with a picture of its own (`PATH -> NAME` in the file of `--hide`). A frame draws itself and those under it at once
/// (0x144df30, the walk over the frames that have something to draw), so all that goes to the swap chain's buffer in between goes to a
/// texture of the same size and format instead, clear at the start of every picture. `PATH -> NAME * 2.5`: the texture is as large as the
/// panel times that, and the panel is drawn that much larger into it: the same draws, with viewport and scissors as if the whole
/// picture were so large.
struct Apart { path: String, name: String, frames: Vec<u64>, texture: u64, target: u64, scale: f32, corner: [f32; 2], size: (u32, u32) }
static mut APART: Vec<Apart> = Vec::new();
/// While one draws: its target, and what the client has set last.
static mut INTO: u64 = 0;
static mut ASKED: ([u64; 8], u64) = ([0; 8], 0);
/// ... its scale and corner (scale 0: as it is), and the viewports and scissors the client has set.
static mut LARGER: (f32, [f32; 2]) = (0.0, [0.0; 2]);
static mut AREAS: ([[f32; 6]; 16], u32, [[i32; 4]; 16], u32) = ([[0.0; 6]; 16], 0, [[0; 4]; 16], 0);
unsafe fn areas_are_asked() {
    if LARGER.0 == 0.0 { return }
    (AREAS.1, AREAS.3) = (16, 16);
    method(DEVICE[1], 95, &[std::ptr::addr_of_mut!(AREAS.1) as u64, std::ptr::addr_of_mut!(AREAS.0) as u64]); // RSGetViewports
    method(DEVICE[1], 96, &[std::ptr::addr_of_mut!(AREAS.3) as u64, std::ptr::addr_of_mut!(AREAS.2) as u64]); // RSGetScissorRects
}
/// `larger`: what goes into the panel's texture; other targets keep what the client has set.
unsafe fn set_areas(larger: bool) {
    let (k, [x, y]) = LARGER;
    if k == 0.0 { return }
    let mut a = AREAS;
    if larger {
        for v in &mut a.0 { *v = [(v[0] - x) * k, (v[1] - y) * k, v[2] * k, v[3] * k, v[4], v[5]] }
        for r in &mut a.2 { *r = [((r[0] as f32 - x) * k).floor() as i32, ((r[1] as f32 - y) * k).floor() as i32, ((r[2] as f32 - x) * k).ceil() as i32, ((r[3] as f32 - y) * k).ceil() as i32] }
    }
    method(DEVICE[1], 44, &[a.1 as u64, a.0.as_ptr() as u64]);
    method(DEVICE[1], 45, &[a.3 as u64, a.2.as_ptr() as u64]);
}
/// ID3D11DeviceContext::RSSetViewports, RSSetScissorRects(count, them)
unsafe fn viewports_are_set(m: &mut Machine, a: &[u64; 16]) -> u64 {
    if (INTO == 0 && !IN_STATUS) || LARGER.0 == 0.0 || a[0] != DEVICE[1] { return boot::as_it_is(m, a) }
    AREAS.1 = (a[1] as u32).min(16);
    for k in 0..AREAS.1 as usize { AREAS.0[k] = rd(a[2] + 24 * k as u64) }
    set_areas(IN_STATUS || into_the_panel());
    0
}
unsafe fn scissors_are_set(m: &mut Machine, a: &[u64; 16]) -> u64 {
    if (INTO == 0 && !IN_STATUS) || LARGER.0 == 0.0 || a[0] != DEVICE[1] { return boot::as_it_is(m, a) }
    AREAS.3 = (a[1] as u32).min(16);
    for k in 0..AREAS.3 as usize { AREAS.2[k] = rd(a[2] + 16 * k as u64) }
    set_areas(IN_STATUS || into_the_panel());
    0
}
unsafe fn into_the_panel() -> bool { ASKED.0[0] != 0 && resource(ASKED.0[0]) == resource_of_the_chain() }
pub const DRAWS_ITSELF: u32 = 0x144df30;
pub static mut DRAWS: Option<&'static Port> = None;
/// The frame is the panel of the world, which draws the scene, or lies in it: the bars and names of the units, not what is fixed to the screen.
/// Or it is above the panel: a frame draws itself and all that lies in it at once.
unsafe fn is_of_the_world(mut frame: u64) -> bool {
    let panels = &*std::ptr::addr_of!(OF_THE_WORLD);
    let is_above = |mut panel: u64| { while panel != 0 { if panel == frame { return true } panel = r64(panel + 0x50) } false };
    if panels.iter().any(|panel| is_above(*panel)) { return true }
    while frame != 0 { if panels.contains(&frame) { return true } frame = r64(frame + 0x50) }
    false
}
static mut OF_THE_WORLD: Vec<u64> = Vec::new();
// Frame IDs are valid for one picture only. Never dereference a saved ID.
static mut STATUS_UNITS: std::collections::BTreeMap<u64, u32> = std::collections::BTreeMap::new();
static mut IN_STATUS: bool = false;

pub(super) unsafe fn status_unit(frame: u64, tag: u32) {
    (*std::ptr::addr_of_mut!(STATUS_UNITS)).insert(frame, tag);
}

fn status_scale(pitch: f32, distance: f32, fov: f32) -> f32 {
    if pitch < 1.56 { return 1.0 }
    // Vertical span of the ground, in game units. Keep distant bars readable.
    let span = 2.0 * distance * (0.5 * fov).tan();
    (36.0 / span.max(36.0)).sqrt().clamp(0.42, 1.0)
}

unsafe fn status_transform(frame: u64) -> Option<(f32, [f32; 2])> {
    let view = super::surface::camera::WANTED?;
    if view.person.is_some() { return None }
    let scale = status_scale(view.pitch, view.distance, view.fov);
    if scale >= 1.0 { return None }
    let tag = (*std::ptr::addr_of!(STATUS_UNITS)).get(&frame);
    if tag.is_none() {
        let parent = r64(frame + 0x50);
        if parent == 0 || r64(parent).wrapping_sub(BASE) != super::surface::person::OVER_THE_WORLD { return None }
    }
    let [left, top, right, bottom] = place(frame);
    let anchor = tag.and_then(|t| super::ar::status_anchor(*t)).unwrap_or_else(|| {
        [(left + right) * 0.5, bottom + (bottom - top).max(0.0) * 0.5]
    });
    // set_areas applies (pixel - corner) * scale. Keep the unit's feet fixed.
    if !anchor.iter().all(|p| p.is_finite()) { return None }
    Some((scale, anchor.map(|p| p * (1.0 - 1.0 / scale))))
}

pub unsafe fn draws(args: &[u64]) -> u64 {
    let run = DRAWS.unwrap().run;
    super::ar::frame_draws(DEVICE[1], args[1]);
    if super::surface::eyes::is_apart(args[0]) || !super::surface::eyes::is_main() && !is_of_the_world(args[0]) { return 0 } // as when it is not this walk's turn: nothing is drawn
    if INTO == 0 && !IN_STATUS {
        let saved = XMM;
        let transform = status_transform(args[0]);
        XMM = saved;
        if let Some(transform) = transform {
            let previous = LARGER;
            IN_STATUS = true;
            LARGER = transform;
            areas_are_asked();
            set_areas(true);
            XMM = saved;
            let result = run(args);
            let returned = XMM;
            set_areas(false);
            XMM = returned;
            LARGER = previous;
            IN_STATUS = false;
            return result
        }
    }
    if IN_STATUS || INTO != 0 || (*std::ptr::addr_of!(APART)).is_empty() { return run(args) }
    let mut f = args[0];
    let panel = loop {
        if f == 0 { return run(args) }
        if let Some(p) = (*std::ptr::addr_of!(APART)).iter().find(|p| p.frames.contains(&f)) { break p }
        f = r64(f + 0x50);
    };
    let context = DEVICE[1];
    let (targets, depth) = (std::ptr::addr_of_mut!(ASKED.0) as u64, std::ptr::addr_of_mut!(ASKED.1) as u64);
    method(context, 89, &[8, targets, depth]); // OMGetRenderTargets, which counts them as held once more
    let held = ASKED;
    INTO = panel.target;
    LARGER = (panel.scale, panel.corner);
    areas_are_asked();
    set_targets();
    let r = run(args);
    INTO = 0;
    method(context, 33, &[8, targets, ASKED.1]);
    set_areas(false);
    for x in held.0.iter().chain([&held.1]).filter(|x| **x != 0) { method(*x, 2, &[]); }
    r
}
unsafe fn set_targets() {
    let mut now = ASKED.0;
    for t in &mut now { if *t != 0 && resource(*t) == resource_of_the_chain() { *t = INTO } }
    // the depth of the whole picture has another size than a larger panel; the interface does not use it
    let depth = if LARGER.0 != 0.0 && now[0] == INTO { 0 } else { ASKED.1 };
    method(DEVICE[1], 33, &[8, now.as_ptr() as u64, depth]);
    set_areas(now[0] == INTO);
}
impl Apart {
    /// The panel's corner in the whole picture, and how large its own one is.
    unsafe fn placed(&self) -> Option<([f32; 2], (u32, u32))> {
        let [top, left, bottom, right]: [f32; 4] = rd(*frames(&self.path).first()? + 0xa8);
        let (w, h) = (SIZE.0 as f32 / 1600.0, SIZE.1 as f32 / 1200.0);
        let [left, top, right, bottom] = [left * w, top * h, right * w, bottom * h].map(|x| x.max(0.0).round());
        let side = |a: f32, b: f32| ((b - a) * self.scale).round().clamp(0.0, 4096.0) as u32;
        let size = (side(left, right), side(top, bottom));
        (size.0 > 0 && size.1 > 0).then_some(([left, top], size))
    }
}
pub(super) unsafe fn size() -> (u32, u32) { SIZE }
/// What a view shows; only its address is used, so it is let go at once.
pub(super) unsafe fn resource(view: u64) -> u64 { let mut r = 0u64; method(view, 7, &[&mut r as *mut u64 as u64]); method(r, 2, &[]); r }
pub(super) unsafe fn resource_of_the_chain() -> u64 { let b = buffer_of_the_chain(); method(b, 2, &[]); b }
/// ID3D11DeviceContext::OMSetRenderTargets(count, views, depth)
unsafe fn targets_are_set(m: &mut Machine, a: &[u64; 16]) -> u64 {
    super::ar::targets(a);
    if INTO == 0 || a[0] != DEVICE[1] { return boot::as_it_is(m, a) }
    ASKED = ([0; 8], a[3]);
    for k in 0..(a[1] as u32 as usize).min(8) { if a[2] != 0 { ASKED.0[k] = r64(a[2] + 8 * k as u64) } }
    set_targets();
    0
}
/// Before a picture: the panels of the file, their frames, their textures made clear.
unsafe fn apart(names: &[String]) {
    let wanted: Vec<(&str, &str, f32)> = names.iter().filter_map(|n| n.split_once("->"))
        .map(|(p, n)| { let (n, k) = n.split_once('*').unwrap_or((n, "0")); (p.trim(), n.trim(), k.trim().parse().unwrap_or(0.0)) }).collect();
    let all = &mut *std::ptr::addr_of_mut!(APART);
    all.retain(|p| { let stays = wanted.contains(&(&p.path[..], &p.name[..], p.scale)) && (p.scale == 0.0 || p.placed() == Some((p.corner, p.size))); if !stays { method(p.target, 2, &[]); method(p.texture, 2, &[]); } stays });
    for (path, name, scale) in wanted {
        if all.iter().any(|p| p.path == path && p.name == name) { continue }
        let buffer = buffer_of_the_chain();
        let mut d = [0u32; 11];
        method(buffer, 10, &[d.as_mut_ptr() as u64]);
        method(buffer, 2, &[]);
        d[7] = 0; d[8] = 0x28; d[9] = 0; d[10] = 0; // a target and something to be read by shaders
        let mut panel = Apart { path: path.into(), name: name.into(), frames: frames(path), texture: 0, target: 0, scale, corner: [0.0; 2], size: (d[0], d[1]) };
        if scale != 0.0 {
            let Some(placed) = panel.placed() else { continue }; // not there yet
            (panel.corner, panel.size) = placed;
            (d[0], d[1]) = panel.size;
        }
        let (mut texture, mut target) = (0u64, 0u64);
        if method(DEVICE[0], 5, &[d.as_ptr() as u64, 0, &mut texture as *mut u64 as u64]) as i32 != 0 { stop("no texture for a panel") }
        if method(DEVICE[0], 9, &[texture, 0, &mut target as *mut u64 as u64]) as i32 != 0 { stop("no target for a panel") }
        (panel.texture, panel.target) = (texture, target);
        all.push(panel);
    }
    for p in all { p.frames = frames(&p.path); let clear = [0f32; 4]; method(DEVICE[1], 50, &[p.target, clear.as_ptr() as u64]); }
}
/// What the client's main loop does for every picture beside the step of the match (its own function for that, 0x137a9b0, belongs to the
/// program's self-protection: not looked into, not run). Seen from outside, in the stacks of the running game
/// (docs/handover/simulation-1to1-plan.md): the application's modules get the time that went by, then the picture is drawn.
/// After a loop of the match the interface takes over what it shows of it: what is seen by whom (0x789df0, see show.rs) and with it the
/// fog of the picture. The client does it from 0x980e70, which is not run here; open code does as well (0x6c3940).
const TAKE_OVER: u32 = 0x6cca60;
const MODULES_GO_ON: u32 = 0xccac20;
const DRAW: u32 = 0x1376100;
/// The interface's work between two pictures: what was asked for and is loaded meanwhile (0x15354b0: a hero's portrait, 0x7fc4f0), and
/// the word to every layer that so many milliseconds went by (0x1423bb0).
const INTERFACE_GOES_ON: u32 = 0x1429850;
/// How many loads wait for the loader's thread (0x1381e30 counts up, 0x1381f50 down).
const LOADS: u64 = 0x3a274a0;
/// 0x13829b0(milliseconds): what the loader's thread has read is made ready to be drawn (models, textures and three kinds more, in turn;
/// a file's state +0x13 goes from 2 and 3 to 4), for no longer than that. The main loop's code around 0x137d659 calls it (not looked
/// into); the time is the one its other caller gives it, 0x678fe0.
const LOADED_ARE_FINISHED: u32 = 0x13829b0;
const FINISHING_TIME: u64 = 0x21;
/// Asks the system for the window's messages and hands what came to whoever listens.
const TAKE_INPUT: u32 = 0x2d4860;
const APP: u64 = 0x3770830;
/// The panels of the interface, each shown or hidden by its frame's name, the game's own way.
///
/// `--hide FILE`: the names of the frames that are to be hidden, one a line (`#`, an empty line: nothing). The file is looked at before
/// every picture and read when it has changed, so panels come and go while the match runs. A name is the path from the layer the frame
/// is on ("GameUI/WorldPanel"); every frame of that path is meant. `100-120 NAME`: at these loops only. `PATH -> NAME`: not hidden,
/// but drawn into a picture of its own (`draws`). `--panels FILE`: with every shot the frames are written there:
/// depth, path, class, shown, seen, the place on the picture (left, top, right, bottom), its address.
///
/// Where it comes from: 0x1457c50, the method at +0x40 of a frame's table, shows or hides it ("Visible"; bit 0 of +0x48 is what was
/// asked for last); 0x143fd70 (+0x48 of the table) tells whether it is seen, its parents counted; 0x143cec0 goes through the
/// children (+0x40, the next +0x20) and reads the name (the text at +0x18 of what +0x58 of the description at +8 points to), 0x143be40
/// the parent (+0x50). The place: +0xa8 top, left, bottom, right, in a screen of 1600 by 1200 (the frame GameUI has just that).
pub const INTERFACE: u64 = 0x338b2e8;
pub const SHOWN_OR_NOT: u32 = 0x1457c50;
pub static mut WRITTEN: Option<&'static Port> = None;
static mut HIDE: Option<(std::path::PathBuf, Option<std::time::SystemTime>, Vec<String>)> = None;
static mut PANELS: Option<std::path::PathBuf> = None;
/// The frames hidden here, and what the game itself wants of each.
static mut HELD: Vec<(u64, bool, String)> = Vec::new();
/// `1457c50(frame, shown)`: for a frame hidden here the game's wish is kept until it is given back.
pub unsafe fn shown_or_not(args: &[u64]) -> u64 {
    if let Some(h) = (*std::ptr::addr_of_mut!(HELD)).iter_mut().find(|h| h.0 == args[0]) { h.1 = args[1] as u8 != 0; return 0 }
    (WRITTEN.unwrap().run)(args)
}
unsafe fn text(at: u64) -> String {
    let (n, p) = (r32(at) >> 2, if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 });
    String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, n as usize)).into_owned()
}
pub unsafe fn name(frame: u64) -> String {
    let d = r64(frame + 8);
    if d == 0 || r64(d + 0x58) == 0 { String::new() } else { text(r64(d + 0x58) + 0x18) }
}
pub unsafe fn children(frame: u64) -> Vec<u64> {
    let (mut all, mut link) = (Vec::new(), r64(frame + 0x40));
    loop {
        let child = if link & 1 != 0 { 0 } else if link & 2 != 0 { super::call(Target::Rva(0x818bd0), &[link & !3]) } else if link == 0 { 0 } else { link - 0x18 };
        if child == 0 { return all }
        all.push(child);
        link = r64(child + 0x20);
    }
}
/// The frame above all others.
pub unsafe fn root() -> u64 {
    let mut root = r64(img(INTERFACE));
    while root != 0 && r64(root + 0x50) != 0 { root = r64(root + 0x50) }
    root
}
/// The frames of a path; the layers have no name.
pub unsafe fn frames(path: &str) -> Vec<u64> {
    let mut at = vec![root()];
    if at[0] == 0 { return Vec::new() }
    at = children(at[0]).into_iter().flat_map(|c| if name(c).is_empty() { children(c) } else { vec![c] }).collect();
    along(at, path)
}
/// The frames of a path that begins below this one.
pub unsafe fn frames_from(frame: u64, path: &str) -> Vec<u64> { along(children(frame), path) }
/// Its children whose names begin so.
pub unsafe fn below(frame: u64, start: &str) -> Vec<u64> { children(frame).into_iter().filter(|f| name(*f).starts_with(start)).collect() }
unsafe fn along(mut at: Vec<u64>, path: &str) -> Vec<u64> {
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        at.retain(|f| name(*f) == part);
        if parts.peek().is_some() { at = at.into_iter().flat_map(|f| children(f)).collect() }
    }
    at
}
/// All of them: (depth, path, frame).
unsafe fn tree() -> Vec<(usize, String, u64)> {
    let mut all = Vec::new();
    if root() == 0 { return all }
    let mut next = vec![(0, String::new(), root())];
    while let Some((depth, path, frame)) = next.pop() {
        for c in children(frame).into_iter().rev() {
            let n = name(c);
            next.push((depth + 1, if depth < 2 { n } else { format!("{path}/{n}") }, c))
        }
        all.push((depth, path, frame));
    }
    all
}
unsafe fn panels() {
    let Some((path, changed, names)) = &mut *std::ptr::addr_of_mut!(HIDE) else { return };
    let now = if path.as_os_str().is_empty() { None } else { std::fs::metadata(&*path).and_then(|m| m.modified()).ok() };
    if now != *changed {
        *changed = now;
        *names = std::fs::read_to_string(&*path).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    } else if names.is_empty() && HELD.is_empty() { return }
    apart(names);
    let due = |n: &'static str| match n.split_once(' ').and_then(|(l, n)| l.split_once('-').map(|(a, b)| (a, b, n))) {
        Some((a, b, n)) if a.parse::<u32>().is_ok() => (a.parse::<u32>().unwrap()..=b.parse().unwrap_or(0)).contains(&super::LOOP).then_some(n),
        _ => Some(n),
    };
    let hidden: Vec<(u64, String)> = names.iter().filter(|n| !n.contains("->")).filter_map(|n| due(n)).flat_map(|n| frames(n).into_iter().map(|f| (f, n.to_string()))).collect();
    for (frame, wish, path) in std::mem::take(&mut HELD) {
        if hidden.iter().any(|h| h.0 == frame) { HELD.push((frame, wish, path)) } // else given back, when it is still there
        else if wish && frames(&path).contains(&frame) { super::call(Target::Address(r64(r64(frame) + 0x40)), &[frame, 1]); }
    }
    for (frame, path) in hidden {
        if HELD.iter().any(|h| h.0 == frame) { continue }
        let wish = r8(frame + 0x48) & 1 != 0;
        if wish { super::call(Target::Address(r64(r64(frame) + 0x40)), &[frame, 0]); }
        HELD.push((frame, wish, path));
    }
}
/// Whether the game itself wants it shown, also while it is hidden here.
pub unsafe fn wanted(frame: u64) -> bool { (*std::ptr::addr_of!(HELD)).iter().find(|h| h.0 == frame).map_or(r8(frame + 0x48) & 1 != 0, |h| h.1) }
pub unsafe fn show(frame: u64, on: bool) { super::call(Target::Address(r64(r64(frame) + 0x40)), &[frame, on as u64]); }
/// Whether it is to be seen, its parents counted.
pub unsafe fn seen(frame: u64) -> bool { super::call(Target::Address(r64(r64(frame) + 0x48)), &[frame, 1]) as u8 != 0 }
/// Where it is on the picture: left, top, right, bottom in pixels.
pub unsafe fn place(frame: u64) -> [f32; 4] {
    let (w, h) = (SIZE.0 as f32 / 1600.0, SIZE.1 as f32 / 1200.0);
    let [top, left, bottom, right]: [f32; 4] = rd(frame + 0xa8);
    [left * w, top * h, right * w, bottom * h]
}
unsafe fn list_of_the_panels() {
    let Some(path) = &*std::ptr::addr_of!(PANELS) else { return };
    let mut out = String::new();
    for (depth, path, frame) in tree() {
        let seen = seen(frame) as u8;
        let kind = super::call(Target::Address(r64(r64(frame) + 0x238)), &[frame]);
        let kind = if kind == 0 || r64(kind) == 0 { String::new() } else { text(r64(kind) + 0x18) };
        let [left, top, right, bottom] = place(frame);
        out += &format!("{depth}\t{path}\t{kind}\t{}\t{seen}\t{:.0} {:.0} {:.0} {:.0}\t{frame:x}\n", r8(frame + 0x48) & 1, left, top, right, bottom);
    }
    std::fs::write(path, out).expect("--panels FILE");
}

/// The next match in this process: the first picture of it takes over what it shows anew.
const FROM_TEXTS: u32 = 120;
pub static mut TAKEN: u32 = u32::MAX;
pub unsafe fn frame(ms: u64) {
    (*std::ptr::addr_of_mut!(STATUS_UNITS)).clear();
    static mut PRESSED: Vec<u8> = Vec::new();
    for k in std::mem::take(&mut PRESSED).iter().rev() { key(*k, false) }
    while KEYS.first().is_some_and(|k| super::LOOP >= k.0) {
        let (_, keys) = KEYS.remove(0);
        for k in &keys { key(*k, true) }
        PRESSED.extend(keys); // until the next picture
    }
    if std::mem::replace(&mut TAKEN, super::LOOP) != super::LOOP { super::watched::with_everybodys_eyes(|| { super::call(Target::Rva(TAKE_OVER), &[]); }) }
    static mut SHOWN: bool = false;
    if !std::mem::replace(&mut SHOWN, true) { let (w, h) = SIZE; for said in [[0x1c, 1, 0], [6, 1, 0], [7, 0, 0], [5, 0, (h as u64) << 16 | w as u64]] { SAID.push(said) } } // the window is in front: WM_ACTIVATEAPP, WM_ACTIVATE, WM_SETFOCUS, WM_SIZE
    super::call(Target::Rva(TAKE_INPUT), &[]);
    super::watched::before_a_picture();
    super::keys::before_a_picture();
    super::tips::before_a_picture();
    super::aim::before_a_picture();
    super::groups::before_a_picture();
    super::relief::before_a_picture();
    static mut TEXTS: bool = false;
    if super::LOOP >= FROM_TEXTS && !std::mem::replace(&mut TEXTS, true) { // PLAY_TEXTS=PLAYER,BUTTON,...: their tooltips
        if let Ok(all) = std::env::var("PLAY_TEXTS") { let mut all = all.split(','); let player = all.next().and_then(|p| p.parse().ok()).unwrap_or(16); for button in all { println!("TEXT {player} {button}: {:?}", super::tactics::quietly(|| super::surface::look::tooltip(button, player))) } }
    }
    super::kernel::real_ones_go_on();
    super::call(Target::Rva(MODULES_GO_ON), &[r64(img(APP)), ms]);
    // The loader gets its turn where the main thread waits, and between two pictures that is nowhere: what nobody waits for (the portrait
    // of a hero who was not there when the match began) would never come.
    if super::kernel::ON && r32(img(LOADS)) != 0 { super::kernel::give_way() }
    super::kernel::real_ones_go_on();
    super::call(Target::Rva(LOADED_ARE_FINISHED), &[FINISHING_TIME]);
    super::kernel::real_ones_go_on();
    super::call(Target::Rva(INTERFACE_GOES_ON), &[ms]);
    panels();
    if SHOTS.first().is_some_and(|s| super::LOOP >= *s) { list_of_the_panels() }
    let captured = RENDERDOC != 0 && SHOTS.first().is_some_and(|s| super::LOOP >= *s);
    if captured { (std::mem::transmute::<u64, extern "C" fn(u64, u64)>(r64(RENDERDOC + 8 * 19)))(0, 0) }
    if !super::surface::eyes::is_main() { OF_THE_WORLD = frames("GameUI/WorldPanel") }
    super::kernel::real_ones_go_on();
    super::call(Target::Rva(DRAW), &[ms, ms, 1]);
    if captured && (std::mem::transmute::<u64, extern "C" fn(u64, u64) -> u32>(r64(RENDERDOC + 8 * 21)))(0, 0) != 1 { println!("RenderDoc has not kept the picture") }
}
/// The client's module of the match asks 0x664300 to move the world on by the time that went by; the real port is
/// `protected::f_664300` (transferred manually by the user 2026-12-25; 4/4 cases in `prot_rest`). This wrapper keeps the
/// sandbox's two additions: the clock correction before 0x74fcd0 (inside the port) and `PLAY_CLOCKS`.
/// Its object holds the scene at +0xc918; everybody else finds the one that does at +0x248 of the interface [0x338b2e8]
/// (0x654d80, 0x6c8800), which is what 0x664300 is called with.
///
/// 0x74fcd0 moves the scene on by the pictures' time since the picture before (0x338b5a4 less +0xca1c, a part of a millisecond kept at
/// +0xca20 as a float). Time that goes back leaves -4294967300 there, and to such a number no step adds anything any more: the scene's
/// clock (+0xd0c) stands for the rest of the match, and with it every skeleton, effect and trail. It goes back when the live pictures
/// begin (the loading ends with the time 1.0, they begin at 0.0) and when the match is taken back: then the scene goes on from there.
unsafe fn world_goes_on(args: &[u64]) -> u64 {
    let world = r64(args[0] + 0x248);
    let (now, last) = (r32(img(0x338b5a4)), r32(world + 0xca1c));
    if (now.wrapping_sub(last) as i32) < 0 { w32(world + 0xca1c, now) }
    static mut CLOCKS: Option<bool> = None;
    if *(*std::ptr::addr_of_mut!(CLOCKS)).get_or_insert_with(|| std::env::var_os("PLAY_CLOCKS").is_some()) { clocks(world, now, last, args[1]) }
    let mut r = 0;
    super::watched::with_everybodys_eyes(|| r = (REAL[0].unwrap().run)(args));
    r
}
/// PLAY_CLOCKS=1: the pictures' time and the scene's clock, at the first pictures, every 200th, and whenever the time is not as it should be.
unsafe fn clocks(world: u64, now: u32, last: u32, ms: u64) {
    static mut N: u32 = 0;
    N += 1;
    let (step, scene) = (now.wrapping_sub(last) as i32, r64(world + 0xc918));
    if !(0..2048).contains(&step) || N % 200 == 1 || N < 6 {
        println!("CLOCKS picture {N} loop {} now {:.3} step {:.3} ms {ms} scene {} left {}", super::LOOP, now as i32 as f32 / 256.0, step as f32 / 256.0, r32(scene + 0xd0c), f32::from_bits(r32(world + 0xca20)))
    }
}
/// The minimap's work for a picture (0x7e85f0) and the interface's (0x6686a0) are real ports now
/// (`protected::f_7e85f0`, `protected::f_6686a0`, transferred manually by the user 2026-12-25; 8/8 and 15/15 cases
/// in `prot_rest`). The wrappers keep the sandbox's sight of both teams around the minimap.
unsafe fn minimap(args: &[u64]) -> u64 {
    let mut r = 0;
    super::watched::with_everybodys_eyes(|| r = (REAL[1].unwrap().run)(args));
    r
}
unsafe fn interface_goes_on(args: &[u64]) -> u64 { (REAL[2].unwrap().run)(args) }
/// Wraps the three protected per-frame ports (0x664300, 0x7e85f0, 0x6686a0) when the screen is on: the real port is kept
/// and called inside the wrappers above. 0x6686a0 is not wrapped (as before).
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let (k, run): (usize, unsafe fn(&[u64]) -> u64) = match p.rva {
        0x664300 => (0, world_goes_on),
        0x7e85f0 => (1, minimap),
        0x6686a0 => (2, interface_goes_on),
        _ => return None,
    };
    REAL[k] = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
static mut REAL: [Option<&'static Port>; 3] = [None; 3];
/// `7eec70(a, b)`: the order of two signs of the minimap; the engine knows it by its address alone, so no port was made of it (machine
/// code 7eec70..7eec9d: +0x28 without a sign, +0x2c with one, +0x30 without).
unsafe fn order(a: &[u64]) -> u64 {
    let key = |x: u64| (r32(x + 0x28), r32(x + 0x2c) as i32, r32(x + 0x30));
    key(a[0]).cmp(&key(a[1])) as i32 as u32 as u64
}
/// longjmp (0x1a2a0d4): the font's rasterizer leaves a glyph too large for its cells this way and draws it again in two halves. The
/// port of src/ported (outside.rs) does this; src/raw/prefer.txt puts the raw one before it, which jumps into machine code and faults.
unsafe fn jump_back(a: &[u64]) -> u64 { jump(a[0], a[1] as u32) }
pub static FRAMES: [Port; 2] = [
    Port { rva: 0x1a2a0d4, name: "jump back", args: &[64, 32], result: 0, floats: 0, float_result: false, run: jump_back },
    Port { rva: 0x7eec70, name: "order", args: &[64, 64], result: 4, floats: 0, float_result: false, run: order },
];
/// Of the functions left out for the simulation's sake (LEFT_OUT) those whose work is seen: the models shown in the interface's own
/// frames and cloth and loose bodies. None of them belongs to the self-protection.
pub const SEEN: [u32; 3] = [0x1f45aa0, 0x1f8ce80, 0x11c4520];

/// Messages for the client's window, the oldest first: it takes them when it asks for some.
static mut SAID: Vec<[u64; 3]> = Vec::new();
pub unsafe fn key(k: u8, down: bool) {
    #[link(name = "user32")] extern "system" { fn MapVirtualKeyW(code: u32, how: u32) -> u32; }
    let scan = (MapVirtualKeyW(k as u32, 0) as u64) << 16 | 1;
    SAID.push(if down { [0x100, k as u64, scan] } else { [0x101, k as u64, scan | 0xc000_0000] }); // WM_KEYDOWN, WM_KEYUP
}

/// The method of an object of the system's.
unsafe fn method(object: u64, k: u64, args: &[u64]) -> u64 {
    let mut a = [0u64; 16];
    a[0] = object;
    a[1..=args.len()].copy_from_slice(args);
    native(r64(r64(object) + 8 * k), &a)
}
/// IDXGISwapChain::Present: the picture is finished. The window is not seen, which the client would take for a reason to stop drawing.
unsafe fn present(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let due = super::open::OPENING == false && SHOTS.first().is_some_and(|s| super::LOOP >= *s);
    let always = std::env::var_os("PLAY_EVERY_SHOT").is_some();
    if let Some(k) = super::show::dance::shot() {
        let path = FOLDER.as_ref().unwrap().join(format!("dance_{k:05}.png"));
        if !cut_out(&path) { picture(&path) }
    }
    if due || always {
        let name = if due { let l = SHOTS.remove(0); while SHOTS.first().is_some_and(|s| super::LOOP >= *s) { SHOTS.remove(0); } format!("loop_{l:05}") } else { format!("picture_{PRESENTED:05}") };
        let path = FOLDER.as_ref().unwrap().join(format!("{name}.png"));
        if !cut_out(&path) { picture(&path) }
    }
    let ar = super::ar::told();
    if let Some(s) = &*std::ptr::addr_of!(super::live::SURFACE) {
        let buffer = buffer_of_the_chain();
        let minimap = (*std::ptr::addr_of!(APART)).iter().find(|p| p.name == "minimap").and_then(|p| {
            if p.scale != 0.0 { return Some((p.texture, [0, 0, p.size.0, p.size.1])) }
            let [top, left, bottom, right]: [f32; 4] = rd(p.frames.first()? + 0xa8);
            let (w, h) = (SIZE.0 as f32 / 1600.0, SIZE.1 as f32 / 1200.0);
            Some((p.texture, [left * w, top * h, right * w, bottom * h].map(|x| x.max(0.0).round() as u32)))
        });
        super::surface::picture(s, DEVICE[0], DEVICE[1], buffer, minimap, super::LOOP, ar);
        method(buffer, 2, &[]);
    }
    let mut words = *a;
    words[1] = 0;
    let r = if chain::is_ours() { 0 } else { boot::as_it_is(m, &words) };
    if (r as i32) < 0 { stop(&format!("Present: {:x}", r as u32)) }
    if (*std::ptr::addr_of!(super::live::SURFACE)).is_none() && !super::open::OPENING && r64(img(0x3388b18)) != 0 { super::ar::between_pictures() }
    PRESENTED += 1;
    super::gpu::picture(PRESENTED);
    // PLAY_WATCH_CHAIN: somebody takes one from the word at +0xc of the system's chain (LIVE.md, B); says at which picture
    if !chain::is_ours() && std::env::var_os("PLAY_WATCH_CHAIN").is_some() {
        static mut WORD: u32 = 0;
        let now = r32(DEVICE[2] + 0xc);
        if PRESENTED == 1 { WORD = now }
        if WORD != now { println!("picture {PRESENTED}, loop {}: the word at +0xc of the chain {WORD:x} -> {now:x}", super::LOOP); WORD = now }
    }
    if chain::is_ours() && !super::open::OPENING { scale::look() }
    if chain::is_ours() && std::mem::replace(&mut DRAWN, SIZE) != SIZE {
        super::surface::resized(SIZE);
        // the pictures of single panels are as large as the chain's
        let names: Vec<String> = (*std::ptr::addr_of!(APART)).iter().map(|p| if p.scale == 0.0 { format!("{} -> {}", p.path, p.name) } else { format!("{} -> {} * {}", p.path, p.name, p.scale) }).collect();
        apart(&[]);
        apart(&names);
    }
    0
}
/// How the engine's minimap lays the world out, as it does with the camera's frame there (0x7f08d0): CMinimap has the world's sides at
/// +0x4c0, its corner at +0x4c8, and its own place at +0x4f4 top, left, bottom, right.
unsafe fn map() -> Option<super::surface::look::Map> {
    let apart = (*std::ptr::addr_of!(APART)).iter().find(|p| p.name == "minimap");
    let map = *frames("GameUI/UIContainer/ConsoleUIContainer/MinimapPanel/Minimap").first()?;
    let ([w, h], [x, y]): ([f32; 2], [i32; 2]) = (rd(map + 0x4c0), rd(map + 0x4c8));
    if !(w > 0.0 && h > 0.0) { return None }
    let place: [i32; 4] = rd(map + 0x4f4);
    let (sx, sy) = (SIZE.0 as f32 / 1600.0, SIZE.1 as f32 / 1200.0);
    let [top, left, bottom, right] = place.map(|v| v as f32);
    let apart = apart.and_then(|p| {
        if p.scale != 0.0 { return Some((p.corner, p.scale)) }
        let [top, left, _, _]: [f32; 4] = rd(p.frames.first()? + 0xa8);
        Some(([(left * sx).max(0.0).round(), (top * sy).max(0.0).round()], 1.0))
    });
    Some(super::surface::look::Map { world: [x as f32, y as f32, w, h], place: [left, top, right, bottom], apart })
}
pub unsafe fn layout() -> super::surface::look::Layout { super::surface::look::Layout { map: map(), portraits: scale::LOWER * SIZE.1 as f32 / 1200.0, clock: None, hero: super::watched::panel(), talents: super::watched::cells(), table: super::tips::place_of_the_table(), over: super::tips::over() } }
pub unsafe fn report() { if ON { println!("{PRESENTED} pictures were presented") } }

/// The first buffer of the swap chain; to be let go.
unsafe fn buffer_of_the_chain() -> u64 {
    if chain::is_ours() { return chain::buffer() }
    // IID_ID3D11Texture2D 6f15aaf2-d208-4e89-9ab4-489535d34f9c
    let iid = [0x4e89_d208_6f15_aaf2u64, 0x9c4f_d335_9548_b49a];
    let mut buffer = 0u64;
    if method(DEVICE[2], 9, &[0, iid.as_ptr() as u64, &mut buffer as *mut u64 as u64]) as i32 != 0 { stop("the swap chain has no buffer") }
    buffer
}
/// The finished picture into a file, and beside it those of the panels that have one, cut to their place, on black (the client's
/// blending keeps no share of what shows through).
pub(super) unsafe fn picture(path: &std::path::Path) {
    let buffer = buffer_of_the_chain();
    file(path, buffer, None);
    method(buffer, 2, &[]);
    for p in &*std::ptr::addr_of!(APART) {
        let Some(f) = p.frames.first() else { continue };
        let [top, left, bottom, right]: [f32; 4] = rd(f + 0xa8);
        let (w, h) = (SIZE.0 as f32 / 1600.0, SIZE.1 as f32 / 1200.0);
        let mut cut = [left * w, top * h, right * w, bottom * h].map(|x| x.max(0.0).round() as usize);
        if p.scale != 0.0 { cut = [0, 0, p.size.0 as usize, p.size.1 as usize] }
        file(&path.with_file_name(format!("{}_{}", p.name, path.file_name().unwrap().to_string_lossy())), p.texture, Some(cut));
    }
}
unsafe fn file(path: &std::path::Path, texture: u64, cut: Option<[usize; 4]>) {
    let [device, context, _] = DEVICE;
    let mut copy = 0u64;
    let mut d = [0u32; 11]; // width, height, levels, layers, format, samples, quality, usage, bound as, cpu, more
    method(texture, 10, &[d.as_mut_ptr() as u64]);
    let (w, h, format, samples) = (d[0] as usize, d[1] as usize, d[4], d[5]);
    d[5] = 1; d[6] = 0; d[7] = 3; d[8] = 0; d[9] = 0x2_0000; d[10] = 0; // staging, read
    if samples > 1 { note(machine(), "the swap chain's buffer has several samples: not taken"); return }
    if method(device, 5, &[d.as_ptr() as u64, 0, &mut copy as *mut u64 as u64]) as i32 != 0 { stop("no staging texture") }
    method(context, 47, &[copy, texture]); // CopyResource
    let mut mapped = [0u64; 2]; // address, row and layer pitch
    if method(context, 14, &[copy, 0, 1, 0, mapped.as_mut_ptr() as u64]) as i32 != 0 { stop("the staging texture cannot be read") }
    let pitch = mapped[1] as u32 as usize;
    let [left, top, right, bottom] = cut.unwrap_or([0, 0, w, h]);
    let (right, bottom) = (right.min(w), bottom.min(h));
    if left >= right || top >= bottom { method(context, 15, &[copy, 0]); method(copy, 2, &[]); return }
    let (wide, high) = (right - left, bottom - top);
    let mut rows = Vec::with_capacity(high * (1 + 3 * wide));
    for y in top..bottom {
        rows.push(0);
        let row = std::slice::from_raw_parts((mapped[0] as usize + y * pitch + 4 * left) as *const u8, 4 * wide);
        for p in row.chunks_exact(4) { if matches!(format, 87 | 88 | 91) { rows.extend_from_slice(&[p[2], p[1], p[0]]) } else { rows.extend_from_slice(&p[..3]) } }
    }
    method(context, 15, &[copy, 0]);
    method(copy, 2, &[]);
    png(path, wide as u32, high as u32, &rows).expect("the picture's file");
    println!("[{}] {} ({wide}x{high}, format {format})", super::LOOP, path.display());
}
/// What a texture holds, four bytes for each of its points, and its format.
unsafe fn points(texture: u64) -> (usize, usize, u32, Vec<u8>) {
    let [device, context, _] = DEVICE;
    let (mut copy, mut d) = (0u64, [0u32; 11]);
    method(texture, 10, &[d.as_mut_ptr() as u64]);
    let (w, h, format) = (d[0] as usize, d[1] as usize, d[4]);
    d[7] = 3; d[8] = 0; d[9] = 0x2_0000; d[10] = 0; // staging, read
    if method(device, 5, &[d.as_ptr() as u64, 0, &mut copy as *mut u64 as u64]) as i32 != 0 { stop("no staging texture") }
    method(context, 47, &[copy, texture]); // CopyResource
    let mut mapped = [0u64; 2];
    if method(context, 14, &[copy, 0, 1, 0, mapped.as_mut_ptr() as u64]) as i32 != 0 { stop("the staging texture cannot be read") }
    let all = (0..h).flat_map(|y| std::slice::from_raw_parts((mapped[0] as usize + y * (mapped[1] as u32 as usize)) as *const u8, 4 * w)).copied().collect();
    method(context, 15, &[copy, 0]);
    method(copy, 2, &[]);
    (w, h, format, all)
}
/// The picture with a fourth channel for what stands at the places of PLAY_DANCE_CUT (dance.rs): everywhere else it is 0.
unsafe fn cut_out(path: &std::path::Path) -> bool {
    let places = super::show::dance::places();
    if places.is_empty() { return false }
    let Some((depth, to_world, eye)) = super::ar::depth_of_the_scene() else { return false };
    let buffer = buffer_of_the_chain();
    let (w, h, format, colors) = points(buffer);
    method(buffer, 2, &[]);
    let (dw, dh, _, depths) = points(depth);
    if (dw, dh) != (w, h) { stop("the scene's depth is of another size") }
    let mut rows = Vec::with_capacity(h * (1 + 4 * w));
    for y in 0..h {
        rows.push(0);
        for x in 0..w {
            let k = 4 * (y * w + x);
            let c = &colors[k..k + 3];
            let z = (u32::from_le_bytes(depths[k..k + 4].try_into().unwrap()) & 0xff_ffff) as f64 / 16777215.0;
            let q = [(x as f64 + 0.5) / w as f64 * 2.0 - 1.0, 1.0 - (y as f64 + 0.5) / h as f64 * 2.0, z, 1.0];
            let p: [f64; 4] = std::array::from_fn(|j| (0..4).map(|r| q[r] * to_world[4 * r + j]).sum());
            let p = [p[0] / p[3], p[1] / p[3], p[2] / p[3]];
            // 128 at the distance of the place itself, 40 more for each unit farther from the camera
            let part = places.iter().find(|a| (p[0] - a[0]).hypot(p[1] - a[1]) < a[3] && p[2] > a[2]).map_or(0.0, |a| {
                let far = |t: [f64; 2]| (t[0] - eye[0]).hypot(t[1] - eye[1]);
                128.0 + (40.0 * (far([p[0], p[1]]) - far([a[0], a[1]]))).clamp(-127.0, 127.0)
            });
            if matches!(format, 87 | 88 | 91) { rows.extend_from_slice(&[c[2], c[1], c[0], part as u8]) } else { rows.extend_from_slice(&[c[0], c[1], c[2], part as u8]) }
        }
    }
    png(path, w as u32, h as u32, &rows).expect("the picture's file");
    true
}
/// A PNG with stored blocks: nothing is compressed.
fn png(path: &std::path::Path, w: u32, h: u32, rows: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut chunk = |kind: &[u8; 4], data: &[u8]| -> std::io::Result<()> {
        let crc = !kind.iter().chain(data).fold(!0u32, |c, b| table[((c ^ *b as u32) & 0xff) as usize] ^ (c >> 8));
        f.write_all(&(data.len() as u32).to_be_bytes())?; f.write_all(kind)?; f.write_all(data)?; f.write_all(&crc.to_be_bytes())
    };
    f_header(&mut chunk, w, h, if rows.len() == h as usize * (1 + 4 * w as usize) { 6 } else { 2 })?;
    let mut z = vec![0x78, 1];
    let n = rows.chunks(65535).count();
    for (k, b) in rows.chunks(65535).enumerate() { z.push((k + 1 == n) as u8); z.extend((b.len() as u16).to_le_bytes()); z.extend((!(b.len() as u16)).to_le_bytes()); z.extend_from_slice(b) }
    let (mut a, mut b) = (1u32, 0u32);
    for part in rows.chunks(5552) { for x in part { a += *x as u32; b += a } a %= 65521; b %= 65521 }
    z.extend((b << 16 | a).to_be_bytes());
    chunk(b"IDAT", &z)?;
    chunk(b"IEND", &[])
}
fn f_header(chunk: &mut impl FnMut(&[u8; 4], &[u8]) -> std::io::Result<()>, w: u32, h: u32, kind: u8) -> std::io::Result<()> {
    let mut head = [0u8; 13];
    head[..4].copy_from_slice(&w.to_be_bytes()); head[4..8].copy_from_slice(&h.to_be_bytes()); head[8] = 8; head[9] = kind;
    chunk(b"IHDR", &head)
}

unsafe fn renderdoc(path: &str) {
    let module = LoadLibraryExW(state::wide(path).as_ptr(), 0, 8);
    if module == 0 { stop(&format!("{path} cannot be loaded: {}", GetLastError())) }
    let get: extern "C" fn(u32, *mut u64) -> i32 = std::mem::transmute(GetProcAddress(module, b"RENDERDOC_GetAPI\0".as_ptr()));
    if get(10500, std::ptr::addr_of_mut!(RENDERDOC)) != 1 { stop("RenderDoc's interface is another one") }
    boot::opened(module);
    let f = |k: u64| r64(RENDERDOC + 8 * k);
    (std::mem::transmute::<u64, extern "C" fn()>(f(10)))(); // no crash handler
    (std::mem::transmute::<u64, extern "C" fn(u32, u32)>(f(8)))(0, 0); // no overlay
    let template = FOLDER.as_ref().unwrap().join("play").display().to_string() + "\0";
    (std::mem::transmute::<u64, extern "C" fn(*const u8)>(f(11)))(template.as_ptr());
}

#[test]
fn only_distant_overhead_statuses_shrink() {
    let top = std::f32::consts::FRAC_PI_2;
    assert_eq!(status_scale(1.18, 230., 0.68), 1.);
    assert_eq!(status_scale(top, 40., 0.68), 1.);
    let mid = status_scale(top, 110., 0.68);
    let far = status_scale(top, 230., 0.68);
    assert!(far < mid && mid < 1.);
    assert_eq!(status_scale(top, 900., 0.68), 0.42);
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
