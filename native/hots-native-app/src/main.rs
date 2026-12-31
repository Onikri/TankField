#![cfg_attr(feature = "standalone", windows_subsystem = "windows")] // no console window; what is said goes to a journal (`journal`)
mod embedded_assets;
mod places;
mod diagnostics;
mod actor_bracket;
mod actor_machine;
mod automation;
#[cfg(all(windows, feature = "engine"))]
mod engine_view;
#[cfg(not(all(windows, feature = "engine")))]
#[path = "engine_absent.rs"]
mod engine_view;
#[cfg(all(windows, feature = "engine"))]
mod engine_ui;
#[cfg(all(windows, feature = "engine"))]
mod loading;
#[cfg(all(windows, feature = "engine"))]
mod engine_wardrobe;
#[cfg(all(windows, feature = "engine"))]
mod engine_camera;
#[cfg(all(windows, feature = "engine"))]
mod engine_map;
#[cfg(all(windows, feature = "engine"))]
mod engine_map_window;
#[cfg(all(windows, feature = "engine"))]
mod engine_arena;
#[cfg(all(windows, feature = "engine"))]
mod engine_console;
#[cfg(all(windows, feature = "engine"))]
mod engine_hero;
#[cfg(all(windows, feature = "engine"))]
mod engine_lessons;
#[cfg(all(windows, feature = "engine"))]
mod engine_lab;
#[cfg(all(windows, feature = "engine"))]
mod animations;
#[cfg(all(windows, feature = "engine"))]
mod analysis;
#[cfg(all(windows, feature = "engine"))]
mod teams;
#[cfg(all(windows, feature = "engine"))]
mod ar;
#[cfg(all(windows, feature = "engine"))]
mod cooldowns;
#[cfg(all(windows, feature = "engine"))]
mod eyes;
#[cfg(all(windows, feature = "engine"))]
mod engine_walk;
#[cfg(all(windows, feature = "engine"))]
mod engine_play;
#[cfg(all(windows, feature = "engine"))]
mod engine_training;
#[cfg(all(windows, feature = "engine"))]
mod engine_room;
#[cfg(all(windows, feature = "engine"))]
mod map_facts;
#[cfg(all(windows, feature = "engine"))]
mod map_editor;
#[cfg(not(all(windows, feature = "engine")))]
use engine_view as engine_ui;
#[cfg(not(all(windows, feature = "engine")))]
use engine_view as engine_play;
mod engine_keys;
#[cfg(windows)]
mod numpad;
mod engine_sound;
mod facing;
mod game_ui_catalog;
mod hero_catalog;
mod scene;
mod replay_passport;
mod replay_session;
mod show;
mod sim_host;
mod validators;
mod theme;
mod ui;
mod runtime_ui_assets;

use eframe::egui;
use hots_formats::dds::decode_rgba8;
use hots_formats::M3Document;
use hots_game_data::{
    discover_installation, AssetPath, AssetStorage, BlteReader, CascAssetStorage, EncodingTable,
    GameInstall, GameStorage, MndxHeader,
};
use hots_import::ModelImporter;
use hots_render::M3Asset;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

#[cfg(target_os = "android")]
static ANDROID_STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_APP: OnceLock<winit::platform::android::activity::AndroidApp> = OnceLock::new();

#[cfg(target_os = "android")]
pub(crate) fn android_app() -> Option<&'static winit::platform::android::activity::AndroidApp> {
    ANDROID_APP.get()
}

pub(crate) fn portable_state_root() -> PathBuf {
    if let Some(configured) = std::env::var_os("TANK_FIELD_DATA_DIR") {
        return PathBuf::from(configured);
    }
    if places::STANDALONE {
        return places::kept();
    }
    #[cfg(target_os = "android")]
    if let Some(path) = ANDROID_STATE_ROOT.get() {
        return path.clone();
    }
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TankFieldData")
}

fn portable_runtime_enabled() -> bool {
    embedded_assets::stormmap_count() != 0
}

pub(crate) fn casc_cache_root() -> PathBuf {
    if portable_runtime_enabled() {
        portable_state_root().join("cache").join("casc-index")
    } else {
        places::local().join("cache/casc-index")
    }
}

fn runtime_log_path() -> PathBuf {
    if portable_runtime_enabled() {
        portable_state_root().join("tank-field-native-runtime.log")
    } else {
        places::project().join("tank-field-native-runtime.log")
    }
}

static BEGAN: OnceLock<Instant> = OnceLock::new();
static RUNTIME_LOG_WRITER: OnceLock<Mutex<Option<BufWriter<std::fs::File>>>> = OnceLock::new();

fn runtime_log_writer() -> &'static Mutex<Option<BufWriter<std::fs::File>>> {
    RUNTIME_LOG_WRITER.get_or_init(|| Mutex::new(None))
}

fn open_runtime_log(append: bool) -> Option<BufWriter<std::fs::File>> {
    let path = runtime_log_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).write(true);
    if append {
        options.append(true);
    } else {
        options.truncate(true);
    }
    options
        .open(path)
        .ok()
        .map(|file| BufWriter::with_capacity(256 * 1024, file))
}

#[track_caller]
fn write_runtime_log(message: &str) {
    if message.starts_with("shutdown: eframe returned Ok") {
        diagnostics::event("normal shutdown");
    } else if ["failed", "error", "not started", "stopped early", "unavailable", "not done", "not sent", "Ошибка"].iter().any(|s|message.contains(*s)) {
        diagnostics::failure(std::panic::Location::caller(),"error",message);
    }
    let should_flush = message.starts_with("PANIC ")
        || message.starts_with("[FRAME]")
        || message.starts_with("shutdown:")
        || message.starts_with("[ENGINE]")
        || message.starts_with("scene: map routing")
        || message.starts_with("scene: load timing")
        || message.starts_with("scene: install completed")
        || message.starts_with("scene: install failed")
        || message.starts_with("[GAMEPLAY] ability_")
        || message.starts_with("[GAMEPLAY] effect_")
        || message.starts_with("[GAMEPLAY] missile_")
        || message.starts_with("[GAMEPLAY] dynamic_spawn_")
        || message.starts_with("[GAMEPLAY] behavior_");
    let Ok(mut guard) = runtime_log_writer().lock() else {
        return;
    };
    if guard.is_none() {
        *guard = open_runtime_log(true);
    }
    if let Some(writer) = guard.as_mut() {
        let _ = writeln!(writer, "{message}");
        if should_flush {
            let _ = writer.flush();
        }
    }
}

fn flush_runtime_log() {
    if let Ok(mut guard) = runtime_log_writer().lock() {
        if let Some(writer) = guard.as_mut() {
            let _ = writer.flush();
        }
    }
}

fn install_runtime_diagnostics() {
    diagnostics::start();
    let header = format!(
        "Tank Field Native runtime diagnostics 4.23.30\nexe={}\ncwd={}\n",
        std::env::current_exe()
            .map(|value| value.display().to_string())
            .unwrap_or_else(|_| "<unknown>".to_owned()),
        std::env::current_dir()
            .map(|value| value.display().to_string())
            .unwrap_or_else(|_| "<unknown>".to_owned()),
    );
    if let Ok(mut guard) = runtime_log_writer().lock() {
        *guard = open_runtime_log(false);
        if let Some(writer) = guard.as_mut() {
            let _ = writer.write_all(header.as_bytes());
            let _ = writer.flush();
        }
    }

    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            })
            .unwrap_or_else(|| "<unknown>".to_owned());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|value| (*value).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<non-string panic payload>".to_owned());
        if let Some(at)=info.location(){ diagnostics::failure(at,"panic",&payload); }
        write_runtime_log(&format!("PANIC at {location}: {payload}"));
        flush_runtime_log();
        previous(info);
        // the program ends here; the engine's thread alone does not come so far (engine_view.rs)
        #[cfg(windows)]
        tell(&format!("Tank Field закрылся из-за ошибки: {payload}"));
    }));
}

fn panic_payload_to_string(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_owned();
    }
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    "unknown renderer panic".to_owned()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RuntimeMemorySnapshot {
    pub peak_working_set: u64,
    pub working_set: u64,
    pub private_bytes: u64,
    pub system_available: u64,
}

#[cfg(windows)]
pub(crate) fn runtime_memory_snapshot() -> Option<RuntimeMemorySnapshot> {
    #[repr(C)]
    struct ProcessMemoryCountersEx {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(handle: isize, counters: *mut u8, size: u32) -> i32;
    }

    let mut process: ProcessMemoryCountersEx = unsafe { std::mem::zeroed() };
    process.cb = std::mem::size_of::<ProcessMemoryCountersEx>() as u32;
    let mut system: MemoryStatusEx = unsafe { std::mem::zeroed() };
    system.length = std::mem::size_of::<MemoryStatusEx>() as u32;
    let process_ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut process as *mut ProcessMemoryCountersEx).cast(),
            process.cb,
        )
    } != 0;
    let system_ok = unsafe { GlobalMemoryStatusEx(&mut system) } != 0;
    (process_ok && system_ok).then_some(RuntimeMemorySnapshot {
        peak_working_set: process.peak_working_set_size as u64,
        working_set: process.working_set_size as u64,
        private_bytes: process.private_usage as u64,
        system_available: system.avail_phys,
    })
}

#[cfg(not(windows))]
pub(crate) fn runtime_memory_snapshot() -> Option<RuntimeMemorySnapshot> {
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum RenderBackendPreference {
    #[default]
    Auto,
    Vulkan,
    Dx12,
    Gl,
}

impl RenderBackendPreference {
    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "vulkan" | "vk" => Some(Self::Vulkan),
            "dx12" | "d3d12" | "directx12" => Some(Self::Dx12),
            "gl" | "opengl" | "gles" => Some(Self::Gl),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Auto => "Авто",
            Self::Vulkan => "Vulkan",
            Self::Dx12 => "DirectX 12",
            Self::Gl => "Совместимость · OpenGL",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
struct GraphicsPreferences {
    backend: RenderBackendPreference,
    performance: PerformancePreset,
    show_fps: bool,
    shadows: bool,
    effects: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
struct ControlPreferences {
    hold_right_mouse_move: bool,
    center_camera_while_space: bool,
}

impl Default for ControlPreferences {
    fn default() -> Self {
        Self {
            hold_right_mouse_move: true,
            center_camera_while_space: true,
        }
    }
}

impl Default for GraphicsPreferences {
    fn default() -> Self {
        Self {
            backend: RenderBackendPreference::Auto,
            performance: PerformancePreset::Adaptive,
            show_fps: true,
            shadows: true,
            effects: true,
        }
    }
}

fn graphics_preferences_path() -> PathBuf {
    portable_state_root().join("graphics.json")
}

fn load_graphics_preferences() -> GraphicsPreferences {
    std::fs::read(graphics_preferences_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_graphics_preferences(
    backend: RenderBackendPreference,
    performance: PerformancePreset,
    show_fps: bool,
    shadows: bool,
    effects: bool,
) {
    let path = graphics_preferences_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let preferences = GraphicsPreferences {
        backend,
        performance,
        show_fps,
        shadows,
        effects,
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(&preferences) {
        let _ = std::fs::write(path, bytes);
    }
}

fn control_preferences_path() -> PathBuf {
    portable_state_root().join("controls.json")
}

fn load_control_preferences() -> ControlPreferences {
    std::fs::read(control_preferences_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_control_preferences(hold_right_mouse_move: bool, center_camera_while_space: bool) {
    let path = control_preferences_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let preferences = ControlPreferences {
        hold_right_mouse_move,
        center_camera_while_space,
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(&preferences) {
        let _ = std::fs::write(path, bytes);
    }
}

#[cfg(not(target_os = "android"))]
fn requested_render_backend() -> RenderBackendPreference {
    std::env::args()
        .find_map(|argument| {
            argument
                .strip_prefix("--renderer=")
                .and_then(RenderBackendPreference::parse)
        })
        .or_else(|| {
            std::env::var("TANK_FIELD_RENDERER")
                .ok()
                .and_then(|value| RenderBackendPreference::parse(&value))
        })
        .unwrap_or_else(|| load_graphics_preferences().backend)
}

#[cfg(target_os = "android")]
fn requested_render_backend() -> RenderBackendPreference {
    RenderBackendPreference::Vulkan
}

fn wgpu_configuration(
    backend: RenderBackendPreference,
    vsync: bool,
) -> eframe::egui_wgpu::WgpuConfiguration {
    let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    wgpu_options.desired_maximum_frame_latency = Some(if cfg!(all(windows, feature = "engine")) { 2 } else { 1 });
    // Every capped preset paces frames itself and keeps vsync. The uncapped
    // preset must not be held to the display refresh by the swapchain, so it
    // presents without vsync (Immediate/Mailbox, whichever the surface has).
    wgpu_options.present_mode = if vsync {
        // no tearing either, and no window waits for the display; the engine's pictures give the pace
        if cfg!(all(windows, feature = "engine")) {
            eframe::egui_wgpu::wgpu::PresentMode::Mailbox
        } else {
            eframe::egui_wgpu::wgpu::PresentMode::AutoVsync
        }
    } else {
        eframe::egui_wgpu::wgpu::PresentMode::AutoNoVsync
    };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup {
        use eframe::egui_wgpu::wgpu::Backends;
        setup.instance_descriptor.backends = match backend {
            // the engine's pictures come to the client through DirectX 12
            RenderBackendPreference::Auto if cfg!(all(windows, feature = "engine")) => Backends::DX12,
            RenderBackendPreference::Auto => Backends::DX12 | Backends::VULKAN | Backends::GL,
            RenderBackendPreference::Vulkan => Backends::VULKAN,
            RenderBackendPreference::Dx12 => Backends::DX12,
            RenderBackendPreference::Gl => Backends::GL,
        };
        setup.power_preference = eframe::egui_wgpu::wgpu::PowerPreference::HighPerformance;
        setup.device_descriptor = Arc::new(|adapter| {
            let base_limits = if adapter.get_info().backend == eframe::egui_wgpu::wgpu::Backend::Gl
            {
                eframe::egui_wgpu::wgpu::Limits::downlevel_webgl2_defaults()
            } else {
                eframe::egui_wgpu::wgpu::Limits::default()
            };
            let bc = adapter.features() & eframe::egui_wgpu::wgpu::Features::TEXTURE_COMPRESSION_BC;
            eframe::egui_wgpu::wgpu::DeviceDescriptor {
                label: Some("Tank Field wgpu device"),
                required_features: bc,
                required_limits: eframe::egui_wgpu::wgpu::Limits {
                    max_texture_dimension_2d: 8192,
                    ..base_limits
                },
                ..Default::default()
            }
        });
    }
    wgpu_options
}

/// The C library counts sines and angles with other instructions where the processor has FMA, and the last bit comes out different. In a room every
/// computer builds the land and counts the match for itself, so everywhere they are counted without it (`_set_FMA3_enable` of the Universal CRT).
#[cfg(all(windows, target_arch = "x86_64"))]
fn count_alike() {
    unsafe extern "C" {
        fn _set_FMA3_enable(flag: i32) -> i32;
    }
    unsafe { _set_FMA3_enable(0) };
}

/// The program for other computers has no console window. Who starts it with a place for its output gets that there; else all it and the engine
/// say goes to `tank-field-journal.log` beside the client's own log, and the journal of the run before stays as `tank-field-journal-before.log`.
#[cfg(windows)]
fn journal() {
    use std::os::windows::io::IntoRawHandle;
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    const OUTPUT: u32 = -11i32 as u32;
    const ERRORS: u32 = -12i32 as u32;
    let is_given = |which| unsafe { !matches!(GetStdHandle(which) as isize, 0 | -1) };
    let missing: Vec<u32> = [OUTPUT, ERRORS].into_iter().filter(|which| !is_given(*which)).collect();
    if missing.is_empty() {
        return;
    }
    let file = runtime_log_path().with_file_name("tank-field-journal.log");
    let _ = std::fs::create_dir_all(file.with_file_name(""));
    let _ = std::fs::rename(&file, file.with_file_name("tank-field-journal-before.log"));
    if let Ok(journal) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        for which in missing {
            if let Ok(one) = journal.try_clone() {
                unsafe { SetStdHandle(which, one.into_raw_handle()) };
            }
        }
    }
}

/// Without a console a program that ends at once would say nothing to anybody. A trial by itself has nobody to press the button.
#[cfg(windows)]
fn tell(what: &str) {
    if !places::STANDALONE || std::env::var_os("TANK_FIELD_AUTOMATION").is_some() {
        return;
    }
    let text = windows::core::HSTRING::from(format!("{what}\n\nПодробности: {}", runtime_log_path().display()));
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    // a thread of its own: this one may be in the middle of its window's messages
    let _ = std::thread::spawn(move || unsafe { MessageBoxW(None, &text, windows::core::w!("Tank Field"), MB_OK | MB_ICONERROR) }).join();
}

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result {
    BEGAN.get_or_init(Instant::now);
    engine_view::reserve(); // before anything else can take the engine's addresses
    #[cfg(all(windows, target_arch = "x86_64"))]
    count_alike();
    #[cfg(all(windows, feature = "engine"))]
    analysis::run::is_step();
    #[cfg(windows)]
    if places::STANDALONE {
        journal();
    }
    install_runtime_diagnostics();
    eprintln!("[RUN] Tank Field Native 4.23.30 starting");
    write_runtime_log("startup: entered main");
    write_runtime_log(&format!(
        "portable: active={} embedded_stormmaps={} slugs={}",
        portable_runtime_enabled(),
        embedded_assets::stormmap_count(),
        embedded_assets::stormmap_slugs().join(","),
    ));
    if std::env::args().any(|argument| argument == "--portable-info") {
        println!("Tank Field Native 4.23.30 portable manifest");
        println!("portable_active={}", portable_runtime_enabled());
        println!("portable_schema=42330-35");
        println!("embedded_stormmaps={}", embedded_assets::stormmap_count());
        println!(
            "embedded_slugs={}",
            embedded_assets::stormmap_slugs().join(",")
        );
        println!("runtime_state={}", portable_state_root().display());
        println!("casc_cache={}", casc_cache_root().display());
        println!("hots_assets=installed_game_casc");
        return Ok(());
    }
    if std::env::args().any(|argument| argument == "--audit-all-heroes") {
        match scene::audit_all_hero_gameplay() {
            Ok(path) => println!("All-hero gameplay audit: {}", path.display()),
            Err(error) => {
                eprintln!("All-hero gameplay audit failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if std::env::args().any(|argument| argument == "--audit-unsupported-gameplay") {
        match scene::audit_unsupported_gameplay() {
            Ok(path) => println!("Unsupported gameplay audit: {}", path.display()),
            Err(error) => {
                eprintln!("Unsupported gameplay audit failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(map_slug) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--audit-map-pathing=")
            .map(ToOwned::to_owned)
    }) {
        match scene::audit_map_pathing(&map_slug) {
            Ok(path) => println!("Map pathing audit: {}", path.display()),
            Err(error) => {
                eprintln!("Map pathing audit failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(ability_id) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--audit-ability-targeting=")
            .map(ToOwned::to_owned)
    }) {
        match scene::audit_ability_targeting(&ability_id) {
            Ok(path) => println!("Ability targeting audit: {}", path.display()),
            Err(error) => {
                eprintln!("Ability targeting audit failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(ability_id) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--dump-ability=")
            .map(ToOwned::to_owned)
    }) {
        match scene::dump_effective_gameplay_record(&format!("ability:{ability_id}")) {
            Ok(path) => println!("Ability gameplay record: {}", path.display()),
            Err(error) => {
                eprintln!("Ability gameplay record dump failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(specification) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--dump-effective-record=")
            .map(ToOwned::to_owned)
    }) {
        match scene::dump_effective_gameplay_record(&specification) {
            Ok(path) => println!("Effective gameplay record: {}", path.display()),
            Err(error) => {
                eprintln!("Effective gameplay record dump failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(effect_id) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--dump-effect-graph=")
            .map(ToOwned::to_owned)
    }) {
        match scene::dump_effect_gameplay_graph(&effect_id) {
            Ok(path) => println!("Effect gameplay graph: {}", path.display()),
            Err(error) => {
                eprintln!("Effect gameplay graph dump failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(actor_id) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--dump-actor-script=")
            .map(ToOwned::to_owned)
    }) {
        match actor_machine::dump_actor_script(&actor_id) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("Actor script dump failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if std::env::args().any(|argument| argument == "--audit-actor-scripts") {
        match actor_machine::audit_actor_scripts() {
            Ok(path) => println!("Actor script coverage: {}", path.display()),
            Err(error) => {
                eprintln!("Actor script audit failed: {error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if std::env::args().any(|argument| argument == "--probe-streaming") {
        match probe_streaming_assets() {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if std::env::args().any(|argument| argument == "--probe") {
        match probe_game_data() {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(path) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--probe-path=")
            .map(ToOwned::to_owned)
    }) {
        match probe_logical_path(&path) {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(path) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--probe-model=")
            .map(ToOwned::to_owned)
    }) {
        match probe_model(&path) {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if let Some(path) = std::env::args().find_map(|argument| {
        argument
            .strip_prefix("--probe-import=")
            .map(ToOwned::to_owned)
    }) {
        match probe_imported_model(&path) {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    let requested_backend = requested_render_backend();
    let vsync = load_graphics_preferences().performance != PerformancePreset::Uncapped;
    write_runtime_log(&format!(
        "gpu: requested_backend={} frame_latency=1 power=high vsync={vsync}",
        requested_backend.label(),
    ));
    let wgpu_options = wgpu_configuration(requested_backend, vsync);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        viewport: egui::ViewportBuilder::default()
            .with_title("Tank Field")
            .with_inner_size([1440.0, 900.0])
            // a trial by itself takes the keyboard from nobody
            .with_active(std::env::var_os("TANK_FIELD_AUTOMATION").is_none())
            .with_min_inner_size([1080.0, 680.0]),
        #[cfg(windows)]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_msg_hook(numpad::hear);
        })),
        ..Default::default()
    };
    write_runtime_log("startup: entering eframe::run_native");
    let result = eframe::run_native(
        "Tank Field",
        options,
        Box::new(|context| {
            write_runtime_log("startup: eframe creation callback entered");
            Ok(Box::new(NativeApp::new(context)))
        }),
    );
    match &result {
        Ok(()) => write_runtime_log("shutdown: eframe returned Ok"),
        Err(error) => {
            write_runtime_log(&format!("shutdown: eframe returned error: {error}"));
            #[cfg(windows)]
            tell(&format!("Tank Field не открылся: {error}"));
        }
    }
    flush_runtime_log();
    result
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("TankField"),
    );
    if let Some(path) = app.internal_data_path() {
        let _ = ANDROID_STATE_ROOT.set(path.join("TankFieldData"));
    }
    let _ = ANDROID_APP.set(app.clone());
    install_runtime_diagnostics();
    write_runtime_log("startup: Android NativeActivity entered; renderer=wgpu-vulkan");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_configuration(RenderBackendPreference::Vulkan, true),
        android_app: Some(app),
        viewport: egui::ViewportBuilder::default().with_title("Tank Field"),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Tank Field",
        options,
        Box::new(|context| Ok(Box::new(NativeApp::new(context)))),
    );
    if let Err(error) = result {
        log::error!("eframe stopped: {error}");
        write_runtime_log(&format!("shutdown: Android eframe error: {error}"));
    }
    flush_runtime_log();
}

#[cfg(windows)]
fn probe_streaming_assets() -> Result<String, String> {
    const ASSETS: &[&str] = &[
        "mods/heroes.stormmod/base.stormassets/assets/units/heroes/storm_hero_abathur_base/storm_hero_abathur_base.m3",
        "mods/heroes.stormmod/base.stormassets/assets/units/heroes/storm_hero_deathwing_base/storm_hero_deathwing_base.m3",
    ];
    let install = discover_installation().map_err(|error| error.to_string())?;
    let cache_root = casc_cache_root();
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)
        .map_err(|error| error.to_string())?;
    let mut report = format!(
        "install={}\nbuild={}\nindex={}\nindexed_paths={}",
        install.root().display(),
        install.build().version,
        storage.catalog().index_path().display(),
        storage.catalog().len(),
    );
    for logical_path in ASSETS {
        let path = AssetPath::new(logical_path).map_err(|error| error.to_string())?;
        let blob = storage.open(&path).map_err(|error| error.to_string())?;
        let mut cursor = std::io::Cursor::new(blob.bytes());
        let model = M3Asset::inspect(&mut cursor).map_err(|error| error.to_string())?;
        let document = M3Document::parse(blob.clone()).map_err(|error| error.to_string())?;
        let imported = ModelImporter::import(&document).map_err(|error| error.to_string())?;
        let mesh_handle = imported
            .asset
            .meshes
            .first()
            .ok_or_else(|| "нормализованная модель без mesh".to_owned())?;
        let mesh = imported
            .meshes
            .get(mesh_handle)
            .ok_or_else(|| "mesh handle устарел".to_owned())?;
        let material_layers = imported
            .asset
            .materials
            .iter()
            .filter_map(|handle| imported.materials.get(handle))
            .map(|material| material.layers.len())
            .sum::<usize>();
        let texture_paths = imported
            .asset
            .materials
            .iter()
            .filter_map(|handle| imported.materials.get(handle))
            .flat_map(|material| {
                material
                    .layers
                    .iter()
                    .map(|layer| layer.logical_path.to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
            .join("|");
        let decoded_textures = texture_paths
            .split('|')
            .filter(|path| !path.is_empty())
            .map(|path| {
                let blob = storage
                    .open_virtual(path)
                    .map_err(|error| error.to_string())?;
                let decoded = decode_rgba8(&blob).map_err(|error| format!("{path}: {error}"))?;
                Ok((
                    blob.len(),
                    decoded.rgba8.len(),
                    decoded.width,
                    decoded.height,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let texture_bytes = decoded_textures
            .iter()
            .map(|texture| texture.0)
            .sum::<usize>();
        let decoded_texture_bytes = decoded_textures
            .iter()
            .map(|texture| texture.1)
            .sum::<usize>();
        let bones = imported
            .asset
            .skeleton
            .as_ref()
            .and_then(|handle| imported.skeletons.get(handle))
            .map(|skeleton| skeleton.bones.len())
            .unwrap_or_default();
        report.push_str(&format!(
            "\nasset={}\nblob={:?}\nbytes={}\nsections={}\nmodel_version={}\nvertices={}\ntriangles={}\nsubmeshes={}\nmaterials={}\nmaterial_layers={}\nbones={}\nresidency={:?}",
            path,
            blob.id(),
            blob.len(),
            model.sections().len(),
            model.model_section().map(|section| section.version).unwrap_or_default(),
            mesh.vertices.len(),
            mesh.indices.len() / 3,
            mesh.submeshes.len(),
            imported.asset.materials.len(),
            material_layers,
            bones,
            imported.residency,
        ));
        report.push_str(&format!("\ntextures={texture_paths}"));
        report.push_str(&format!("\ntexture_bytes={texture_bytes}"));
        report.push_str(&format!("\ndecoded_texture_bytes={decoded_texture_bytes}"));
    }
    Ok(report)
}

#[cfg(windows)]
fn probe_model(path: &str) -> Result<String, String> {
    let install = discover_installation().map_err(|error| error.to_string())?;
    let storage = install
        .open_logical_storage()
        .map_err(|error| error.to_string())?;
    let mut source = storage.open_file(path).map_err(|error| error.to_string())?;
    let source_len = source.len();
    let asset = M3Asset::read(&mut source, source_len).map_err(|error| error.to_string())?;
    let model = asset
        .model_section()
        .ok_or_else(|| "MODL section missing".to_owned())?;
    let tags = asset
        .tag_histogram()
        .into_iter()
        .map(|(tag, count)| format!("{tag}:{count}"))
        .collect::<Vec<_>>()
        .join(",");
    Ok(format!(
        "install={}\nlogical_path={}\nbytes={}\nsections={}\nmodel_version={}\nmodel_bytes={}\ntags={}",
        install.root().display(),
        path,
        asset.file_len(),
        asset.sections().len(),
        model.version,
        model.stored_bytes,
        tags,
    ))
}

#[cfg(windows)]
fn probe_imported_model(path: &str) -> Result<String, String> {
    let install = discover_installation().map_err(|error| error.to_string())?;
    let cache_root = casc_cache_root();
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, cache_root)
        .map_err(|error| error.to_string())?;
    let blob = storage
        .open_virtual(path)
        .map_err(|error| error.to_string())?;
    let document = M3Document::parse(blob).map_err(|error| error.to_string())?;
    let imported = ModelImporter::import(&document).map_err(|error| error.to_string())?;
    let model_version = document
        .model_view()
        .map_err(|error| error.to_string())?
        .version;
    let materials = imported
        .asset
        .materials
        .iter()
        .enumerate()
        .filter_map(|(slot, handle)| {
            let material = imported.materials.get(handle)?;
            let layers = material
                .layers
                .iter()
                .map(|layer| {
                    format!(
                        "{:?}:{}:flags={:#x}:uv={}:channel={}:map_alpha={:.4}:color={:?}:offset={:?}:tiling={:?}",
                        layer.semantic,
                        layer.logical_path,
                        layer.flags,
                        layer.uv_set,
                        layer.channel,
                        layer.alpha_factor,
                        layer.constant_color,
                        layer.uv_offset,
                        layer.uv_tiling,
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            Some(format!(
                "slot={slot}\tfamily={}\tblend={}\trender_flags={:#x}\tadditional_flags={:#x}\tdepth_blend_falloff={:.6}\tvertex_color={}\tvertex_alpha={}\tgraph_roots={:?}\tlayers=[{}]",
                material.source_family,
                material.blend_mode,
                material.render_flags,
                material.additional_flags,
                material.depth_blend_falloff,
                material.use_vertex_color,
                material.use_vertex_alpha,
                hots_import::buffer_material_root_kinds(&material),
                layers,
            ))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let meshes = imported
        .asset
        .meshes
        .iter()
        .filter_map(|handle| imported.meshes.get(handle))
        .map(|mesh| {
            let alpha_min = mesh
                .vertices
                .iter()
                .map(|vertex| vertex.color.w)
                .filter(|value| value.is_finite())
                .fold(f32::INFINITY, f32::min);
            let alpha_max = mesh
                .vertices
                .iter()
                .map(|vertex| vertex.color.w)
                .filter(|value| value.is_finite())
                .fold(f32::NEG_INFINITY, f32::max);
            let transparent_vertices = mesh
                .vertices
                .iter()
                .filter(|vertex| vertex.color.w < 0.999)
                .count();
            let submeshes = mesh.submeshes
                .iter()
                .enumerate()
                .map(|(index, submesh)| {
                    format!(
                        "submesh={index}\tregion={}\tmaterial={}\tprojection={}\tindices={}",
                        submesh.source_region,
                        submesh.material_slot,
                        submesh.is_projection,
                        submesh.index_count,
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "vertices={}\tvertex_alpha=[{alpha_min:.6},{alpha_max:.6}]\tvertex_alpha_below_one={transparent_vertices}\n{submeshes}",
                mesh.vertices.len(),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let animations = imported
        .asset
        .animations
        .iter()
        .filter_map(|handle| imported.animations.get(handle))
        .map(|clip| {
            let tracks = clip
                .tracks
                .iter()
                .map(|track| {
                    let first = track.values.first().copied().unwrap_or_default();
                    let last = track.values.last().copied().unwrap_or_default();
                    format!(
                        "  target={:#x}\tproperty={:?}\tkeys={}\tfirst={first:?}\tlast={last:?}",
                        track.target.0,
                        track.property,
                        track.values.len(),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "{}\t{:.3}s\t{} tracks\n{}",
                clip.name,
                clip.duration_seconds,
                clip.tracks.len(),
                tracks,
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let skeleton = imported
        .asset
        .skeleton
        .as_ref()
        .and_then(|handle| imported.skeletons.get(handle))
        .map(|skeleton| {
            skeleton
                .bones
                .iter()
                .enumerate()
                .map(|(index, bone)| {
                    let (scale, rotation, translation) =
                        bone.rest_local.to_scale_rotation_translation();
                    let inverse = skeleton
                        .inverse_bind
                        .get(index)
                        .copied()
                        .unwrap_or(glam::Mat4::IDENTITY);
                    format!(
                        "bone={index}\tname={}\tparent={:?}\tt={translation:?}\tr={rotation:?}\ts={scale:?}\tiref={:?}",
                        bone.name,
                        bone.parent,
                        inverse.to_cols_array(),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    Ok(format!(
        "install={}\nbuild={}\nasset={}\nmodel_version={}\nmaterials:\n{}\nmeshes:\n{}\nskeleton:\n{}\nanimations={}\n{}",
        install.root().display(),
        install.build().version,
        path,
        model_version,
        materials,
        meshes,
        skeleton,
        imported.asset.animations.len(),
        animations,
    ))
}

#[cfg(windows)]
fn probe_logical_path(path: &str) -> Result<String, String> {
    let install = discover_installation().map_err(|error| error.to_string())?;
    let storage = install
        .open_logical_storage()
        .map_err(|error| error.to_string())?;
    let mut report = format!("install={}", install.root().display());
    let mut found = 0_usize;
    for candidate in path.split('|').filter(|candidate| !candidate.is_empty()) {
        match storage.open_file(candidate) {
            Ok(mut file) => {
                let file_len = file.len();
                let mut prefix = vec![0_u8; file_len.min(64) as usize];
                file.read_exact(&mut prefix)
                    .map_err(|error| error.to_string())?;
                let prefix_hex = prefix
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>();
                report.push_str(&format!(
                    "\nlogical_path={}\nbytes={}\nprefix_hex={}",
                    candidate, file_len, prefix_hex
                ));
                found += 1;
            }
            Err(error) => report.push_str(&format!(
                "\nmissing_path={}\nmissing_error={}",
                candidate, error
            )),
        }
    }
    if found == 0 {
        Err(report)
    } else {
        Ok(report)
    }
}

fn probe_game_data() -> Result<String, String> {
    let game = connect_game()?;
    let mut prefix = [0_u8; 16];
    game._storage
        .read_range(0, 0, &mut prefix)
        .map_err(|error| error.to_string())?;
    let prefix = prefix
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let casc = game
        ._install
        .open_casc()
        .map_err(|error| error.to_string())?;
    let mut encoding = casc
        .open_encoding_table()
        .map_err(|error| error.to_string())?;
    let encoding_location = encoding.location();
    let encoding_bytes = encoding.encoded_len();
    let mut blte_magic = [0_u8; 4];
    encoding
        .read_exact(&mut blte_magic)
        .map_err(|error| error.to_string())?;
    let blte_magic = String::from_utf8_lossy(&blte_magic);
    encoding
        .seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut decoded = BlteReader::new(encoding).map_err(|error| error.to_string())?;
    let decoded_bytes = decoded.len();
    let mut encoding_magic = [0_u8; 2];
    decoded
        .read_exact(&mut encoding_magic)
        .map_err(|error| error.to_string())?;
    let encoding_magic = String::from_utf8_lossy(&encoding_magic);
    decoded
        .seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut encoding_table = EncodingTable::new(decoded).map_err(|error| error.to_string())?;
    let root_entry = encoding_table
        .lookup(casc.build().root_key)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            format!(
                "root content key {} отсутствует в encoding",
                casc.build().root_key
            )
        })?;
    let mut root = casc
        .open_encoded(&root_entry.encoding_key)
        .map_err(|error| error.to_string())?;
    let root_location = root.location();
    let mut root_magic = [0_u8; 4];
    root.read_exact(&mut root_magic)
        .map_err(|error| error.to_string())?;
    let root_magic = String::from_utf8_lossy(&root_magic);
    root.seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut decoded_root = BlteReader::new(root).map_err(|error| error.to_string())?;
    let decoded_root_bytes = decoded_root.len();
    let mndx = MndxHeader::read(&mut decoded_root).map_err(|error| error.to_string())?;
    Ok(format!(
        "install={}\nbuild={}\nbuild_number={}\nsegments={}\nbytes={}\ndata000_prefix={}\nindex_files={}\nindex_entries={}\nencoding_location=data.{:03}@{}\nencoding_bytes={}\nencoding_magic={}\ndecoded_encoding_bytes={}\ndecoded_encoding_magic={}\nencoding_pages={}\nencoding_directory_bytes={}\nroot_content_key={}\nroot_encoding_key={}\nroot_location=data.{:03}@{}\nroot_encoded_magic={}\nroot_decoded_bytes={}\nmndx_header_version={}\nmndx_format_version={}\nmndx_build={}\nmndx_mar_databases={}\nmndx_entries_total={}\nmndx_entries_valid={}",
        game._install.root().display(),
        game._install.build().version,
        game._install.build().build_number().unwrap_or_default(),
        game._storage.segments().len(),
        game._storage.total_bytes(),
        prefix,
        casc.index().files().len(),
        casc.index().len(),
        encoding_location.segment,
        encoding_location.offset,
        encoding_bytes,
        blte_magic,
        decoded_bytes,
        encoding_magic,
        encoding_table.content_page_count(),
        encoding_table.resident_directory_bytes(),
        casc.build().root_key,
        root_entry.encoding_key,
        root_location.segment,
        root_location.offset,
        root_magic,
        decoded_root_bytes,
        mndx.header_version,
        mndx.format_version,
        mndx.build_primary.unwrap_or_default(),
        mndx.mar_info_count,
        mndx.entries_total,
        mndx.entries_valid,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Workspace {
    Tactics,
    Replay,
    Analysis,
    Scenarios,
    Team,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Move,
    Line,
    Arrow,
    Zone,
    Vision,
    Erase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CameraMode {
    Free,
    Top,
    Fit,
    Hero,
    Game,
    Third,
    First,
}

// Exact `CCamera id="BlizzardAllStars"` values from retail Base97771:
// mods/heroesdata.stormmod/base.stormdata/gamedata/cameradata.xml.
pub(crate) const HOTS_GAME_CAMERA_DISTANCE: f32 = 30.0;
pub(crate) const HOTS_GAME_CAMERA_FOV_RADIANS: f32 = 37.5 * std::f32::consts::PI / 180.0;
pub(crate) const HOTS_GAME_CAMERA_PITCH_RADIANS: f32 = 54.0 * std::f32::consts::PI / 180.0;
pub(crate) const HOTS_GAME_CAMERA_RETAIL_YAW_RADIANS: f32 = std::f32::consts::PI;
// Imported map coordinates use retail +Y as renderer -Z. Convert the exact
// CCamera yaw into that basis; feeding the XML angle directly turns the view
// by 180 degrees in renderer space.
pub(crate) const HOTS_GAME_CAMERA_YAW_RADIANS: f32 =
    HOTS_GAME_CAMERA_RETAIL_YAW_RADIANS - std::f32::consts::PI;
pub(crate) const HOTS_GAME_CAMERA_FAR_CLIP: f32 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum PerformancePreset {
    /// Retail assets and effects, 60 Hz while interacting and 30 Hz at rest.
    #[default]
    Adaptive,
    /// Keep the scene repainting at 60 Hz even when the camera is idle.
    Smooth,
    /// Cap presentation to 30 Hz; geometry, textures and effects stay intact.
    Efficient,
    /// 120 Hz presentation for high-refresh displays.
    Fast,
    /// Request a frame as soon as the previous one completes.
    Uncapped,
}

impl PerformancePreset {
    fn frame_interval_ms(self, interacting: bool) -> u64 {
        match self {
            Self::Adaptive if interacting => 16,
            Self::Adaptive | Self::Efficient => 33,
            Self::Smooth => 16,
            Self::Fast => 8,
            Self::Uncapped => 1,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Adaptive => "Автоматически · 60/30 FPS",
            Self::Efficient => "30 FPS",
            Self::Smooth => "60 FPS",
            Self::Fast => "120 FPS",
            Self::Uncapped => "Без ограничения",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PlanMark {
    tool: Tool,
    start: egui::Pos2,
    end: egui::Pos2,
}

struct ConnectedGame {
    _install: GameInstall,
    _storage: GameStorage,
}

struct NativeApp {
    workspace: Workspace,
    theme: theme::Theme,
    _game: Result<ConnectedGame, String>,
    frame_counter: u64,
    fps_window_started: Instant,
    /// Start of the previous UI frame painted while a map was loading.
    loading_frame_started: Option<Instant>,
    fps_window_frames: u32,
    measured_fps: f32,
    left_panel_open: bool,
    right_panel_open: bool,
    selected_map: usize,
    tool: Tool,
    camera: CameraMode,
    camera_yaw: f32,
    camera_pitch: f32,
    camera_pan: egui::Vec2,
    camera_zoom: f32,
    performance_preset: PerformancePreset,
    render_backend_preference: RenderBackendPreference,
    applied_backend_preference: RenderBackendPreference,
    active_render_backend: String,
    show_fps: bool,
    render_shadows: bool,
    render_effects: bool,
    hold_right_mouse_move: bool,
    center_camera_while_space: bool,
    hold_move_pathing_cell: Option<[i32; 2]>,
    timeline_seconds: f32,
    timeline_duration: f32,
    playback_speed: f32,
    playing: bool,
    undo_depth: usize,
    redo_depth: usize,
    show_grid: bool,
    show_vision: bool,
    show_game_fog: bool,
    fog_team: u8,
    show_ranges: bool,
    show_structures: bool,
    show_bushes: bool,
    show_camps: bool,
    show_waves: bool,
    show_tributes: bool,
    blue_vision: bool,
    red_vision: bool,
    blue_roster: [usize; 5],
    red_roster: [usize; 5],
    selected_unit: Option<(bool, usize)>,
    scene: Option<scene::SceneRenderer>,
    scene_error: Option<String>,
    scene_loader: scene::SceneLoader,
    scene_load_status: Option<scene::SceneLoadStatus>,
    scene_requested_map: Option<usize>,
    hero_swap_slot: Option<(bool, usize)>,
    render_state: Option<eframe::egui_wgpu::RenderState>,
    hero_portraits: Vec<Option<egui::TextureHandle>>,
    portraits_are_there: bool,
    runtime_ui_assets: runtime_ui_assets::RuntimeUiAssets,
    pending_ability: Option<PendingAbility>,
    armed_pointer_ability: Option<ArmedPointerAbility>,
    talent_panel_open: bool,
    selected_talents: HashMap<u32, HashMap<u8, String>>,
    hero_levels: [u8; 10],
    plan_marks: Vec<PlanMark>,
    redo_marks: Vec<PlanMark>,
    draft_mark: Option<PlanMark>,
    mobile_settings_open: bool,
    asset_capture_active: bool,
    asset_capture_last_map: Option<usize>,
    replays: Option<replay_session::ReplayList>,
    replay_list_open: bool,
    replay: Option<replay_session::ReplaySession>,
    /// The game's own engine, once it was asked for; it stays till the client ends.
    engine: Option<engine_view::Engine>,
    /// Another run of the client goes on in the place of this one.
    leaves: bool,
    /// Its picture is wanted in place of the client's own scene.
    engine_shown: bool,
    /// ... and alone on the whole screen.
    alone: engine_play::Alone,
    #[cfg(all(windows, feature = "engine"))]
    training: engine_training::Setup,
    #[cfg(all(windows, feature = "engine"))]
    library: engine_lessons::Library,
    #[cfg(all(windows, feature = "engine"))]
    analysis: analysis::Analysis,
    /// Taken out while its page is drawn.
    #[cfg(all(windows, feature = "engine"))]
    teams: Option<Box<teams::Teams>>,
    /// Why there is no picture of the engine.
    engine_error: Option<String>,
    /// File-driven self-test harness (`TANK_FIELD_AUTOMATION=<dir>`).
    automation: Option<automation::Automation>,
}

#[derive(Clone)]
struct PendingAbility {
    unit_id: u32,
    definition: hots_import::gameplay_catalog::HeroAbilityGameplayDefinition,
    /// A command-card alternative exposed while this authored hotkey remains
    /// held.  Releasing the key confirms the retail charge/release command.
    release_key: Option<egui::Key>,
    /// The command-card alternative was entered by holding the primary mouse
    /// button on its ability button. Releasing that same authored input edge
    /// confirms the currently visible release command at the live map point.
    release_pointer: bool,
}

#[derive(Clone)]
struct ArmedPointerAbility {
    unit_id: u32,
    slot: String,
    button_id: String,
    initial_ability_id: String,
}

impl NativeApp {
    fn selected_gameplay_unit_id(&self) -> Option<u32> {
        self.selected_unit.map(|(blue, slot)| {
            if blue {
                slot as u32 + 1
            } else {
                slot as u32 + 6
            }
        })
    }

    fn select_gameplay_unit_id(&mut self, unit_id: u32) {
        self.selected_unit = match unit_id {
            1..=5 => Some((true, unit_id as usize - 1)),
            6..=10 => Some((false, unit_id as usize - 6)),
            _ => self.selected_unit,
        };
    }

    fn new(context: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        context.egui_ctx.set_fonts(fonts);
        let theme = theme::Theme::load();
        theme::apply(&context.egui_ctx, theme);
        let render_state = context.wgpu_render_state.clone();
        let active_render_backend = render_state
            .as_ref()
            .map(|state| format!("{:?}", state.adapter.get_info().backend))
            .unwrap_or_else(|| "Недоступен".to_owned());
        if let Some(render_state) = render_state.as_ref() {
            let gpu=render_state.adapter.get_info();
            diagnostics::event(&format!("gpu vendor={:04x} device={:04x} backend={:?} type={:?}",gpu.vendor,gpu.device,gpu.backend,gpu.device_type));
            write_runtime_log(&format!(
                "gpu: adapter={} backend={:?} native_bc={}",
                render_state.adapter.get_info().name,
                render_state.adapter.get_info().backend,
                render_state
                    .device
                    .features()
                    .contains(eframe::egui_wgpu::wgpu::Features::TEXTURE_COMPRESSION_BC),
            ));
        }
        // Do not build the initial GPU scene inside eframe's app
        // creation callback. If a newly-authored WGSL pipeline is invalid,
        // wgpu can panic before Windows ever presents the first frame. 4.2.3
        // deliberately presents one UI frame first, then installs the scene
        // behind a panic boundary so renderer errors are visible instead of
        // looking like "the program did not open".
        // 4.23.30 terrain branch starts on Braxis so the authored frame-cut
        // path can be validated directly and avoids loading the much heavier
        // Cursed Hollow scene before the user can switch maps.
        const INITIAL_MAP: usize = 1;
        let asset_capture_active =
            cfg!(windows) && std::env::var_os("TANK_FIELD_CAPTURE_ASSET_PATHS").is_some();
        let initial_map = std::env::var("TANK_FIELD_INITIAL_MAP")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|index| *index <= 12)
            .unwrap_or(if asset_capture_active { 0 } else { INITIAL_MAP });
        let scene = None;
        let scene_error = Some("Инициализация рендера Бойни на Браксисе…".to_owned());
        write_runtime_log("startup: NativeApp constructed; scene init deferred");
        let graphics_preferences = load_graphics_preferences();
        let control_preferences = load_control_preferences();
        let applied_backend_preference = requested_render_backend();
        let mut app = Self {
            workspace: Workspace::Tactics,
            theme,
            _game: connect_game(),
            frame_counter: 0,
            fps_window_started: Instant::now(),
            loading_frame_started: None,
            fps_window_frames: 0,
            measured_fps: 0.0,
            left_panel_open: true,
            right_panel_open: true,
            selected_map: initial_map,
            tool: Tool::Select,
            camera: CameraMode::Game,
            camera_yaw: HOTS_GAME_CAMERA_YAW_RADIANS,
            camera_pitch: HOTS_GAME_CAMERA_PITCH_RADIANS,
            camera_pan: egui::Vec2::ZERO,
            camera_zoom: 1.0,
            performance_preset: graphics_preferences.performance,
            render_backend_preference: graphics_preferences.backend,
            applied_backend_preference,
            active_render_backend,
            show_fps: graphics_preferences.show_fps,
            render_shadows: graphics_preferences.shadows,
            render_effects: graphics_preferences.effects,
            hold_right_mouse_move: control_preferences.hold_right_mouse_move,
            center_camera_while_space: control_preferences.center_camera_while_space,
            hold_move_pathing_cell: None,
            timeline_seconds: 0.0,
            timeline_duration: 1_320.0,
            playback_speed: 1.0,
            playing: false,
            undo_depth: 0,
            redo_depth: 0,
            show_grid: true,
            show_vision: false,
            show_game_fog: true,
            fog_team: hots_replay_core::TEAM_BLUE,
            show_ranges: false,
            show_structures: true,
            show_bushes: true,
            show_camps: true,
            show_waves: true,
            show_tributes: true,
            blue_vision: false,
            red_vision: false,
            blue_roster: [
                hero_catalog::index_by_id("Muradin"),
                hero_catalog::index_by_id("Jaina"),
                hero_catalog::index_by_id("Abathur"),
                hero_catalog::index_by_id("Deathwing"),
                hero_catalog::index_by_id("Hanzo"),
            ],
            red_roster: [
                hero_catalog::index_by_id("Diablo"),
                hero_catalog::index_by_id("LiLi"),
                hero_catalog::index_by_id("Raynor"),
                hero_catalog::index_by_id("Kaelthas"),
                hero_catalog::index_by_id("Tyrande"),
            ],
            selected_unit: None,
            scene,
            scene_error,
            scene_loader: scene::SceneLoader::new(context.egui_ctx.clone()),
            scene_load_status: None,
            scene_requested_map: None,
            hero_swap_slot: None,
            render_state,
            hero_portraits: ui::load_hero_portraits(&context.egui_ctx),
            portraits_are_there: false,
            runtime_ui_assets: runtime_ui_assets::RuntimeUiAssets::default(),
            pending_ability: None,
            armed_pointer_ability: None,
            talent_panel_open: false,
            selected_talents: HashMap::new(),
            hero_levels: [1; 10],
            plan_marks: Vec::new(),
            redo_marks: Vec::new(),
            draft_mark: None,
            mobile_settings_open: false,
            asset_capture_active,
            asset_capture_last_map: None,
            replays: None,
            replay_list_open: false,
            replay: None,
            engine: None,
            leaves: false,
            // a program for others has nothing but the engine: it is made ready while the user still chooses what to open
            engine_shown: places::STANDALONE || ["TANK_FIELD_ENGINE_TRIAL", "TANK_FIELD_ENGINE"].iter().any(|name| std::env::var_os(name).is_some()),
            engine_error: None,
            alone: Default::default(),
            #[cfg(all(windows, feature = "engine"))]
            training: Default::default(),
            #[cfg(all(windows, feature = "engine"))]
            library: Default::default(),
            #[cfg(all(windows, feature = "engine"))]
            analysis: Default::default(),
            #[cfg(all(windows, feature = "engine"))]
            teams: Some(Box::new(teams::Teams::new())),
            automation: automation::Automation::from_env(),
        };
        if let Some(playback) = sim_host::SimHostPlayback::from_env() {
            app.workspace = Workspace::Replay;
            app.replay = Some(replay_session::ReplaySession::recorded(playback));
            app.show_replay();
        } else if let Ok(path) = std::env::var("TANK_FIELD_REPLAY") {
            app.open_replay(&path);
        } else {
            #[cfg(all(windows, feature = "arena-start"))]
            if !asset_capture_active && app.automation.is_none()
                && ["TANK_FIELD_OPEN", "TANK_FIELD_ENGINE_TRIAL", "TANK_FIELD_INITIAL_MAP"]
                    .iter().all(|key| std::env::var_os(key).is_none())
            {
                engine_training::start_arena(&mut app);
            }
        }
        app
    }

    fn push_history(&mut self) {
        self.undo_depth = self.undo_depth.saturating_add(1);
        self.redo_depth = 0;
    }

    fn undo(&mut self) {
        if let Some(mark) = self.plan_marks.pop() {
            self.redo_marks.push(mark);
            self.undo_depth = self.plan_marks.len();
            self.redo_depth = self.redo_marks.len();
        } else if self.undo_depth > 0 {
            self.undo_depth -= 1;
            self.redo_depth += 1;
        }
    }

    fn redo(&mut self) {
        if let Some(mark) = self.redo_marks.pop() {
            self.plan_marks.push(mark);
            self.undo_depth = self.plan_marks.len();
            self.redo_depth = self.redo_marks.len();
        } else if self.redo_depth > 0 {
            self.redo_depth -= 1;
            self.undo_depth += 1;
        }
    }

    fn commit_mark(&mut self, mark: PlanMark) {
        self.plan_marks.push(mark);
        self.redo_marks.clear();
        self.undo_depth = self.plan_marks.len();
        self.redo_depth = 0;
    }

    fn set_camera_mode(&mut self, mode: CameraMode) {
        self.camera = mode;
        self.camera_pan = egui::Vec2::ZERO;
        self.camera_zoom = 1.0;
        let (yaw, pitch) = match mode {
            CameraMode::Third | CameraMode::First => (-0.20, 0.24),
            CameraMode::Hero => (-0.48, 0.52),
            CameraMode::Game => (HOTS_GAME_CAMERA_YAW_RADIANS, HOTS_GAME_CAMERA_PITCH_RADIANS),
            CameraMode::Free => (-0.66, 0.72),
            CameraMode::Top | CameraMode::Fit => (-0.66, std::f32::consts::FRAC_PI_2),
        };
        self.camera_yaw = yaw;
        self.camera_pitch = pitch;
    }

    fn start_scene_load(&mut self) {
        if self.scene_loader.is_loading() {
            return;
        }
        let Some(render_state) = self.render_state.as_ref() else {
            self.scene_error = Some("Графический адаптер недоступен".to_owned());
            return;
        };
        // A roster edit keeps the current battleground visible and usable
        // while the background worker resolves the replacement HeroMods. A
        // real map change still releases the old map immediately.
        if self
            .scene
            .as_ref()
            .is_some_and(|scene| scene.loaded_map != self.selected_map || self.scene_requested_map.is_none())
        {
            if let Some(scene) = self.scene.take() {
                scene.uninstall(render_state);
            }
        }
        let map_index = self.selected_map;
        let playback = self.replay.as_ref().and_then(|replay| replay.playback.clone());
        let map_slug = playback
            .as_ref()
            .and_then(|playback| playback.map_slug.clone())
            .unwrap_or_else(|| ui::map_slug(map_index).to_owned());
        self.scene_error = None;
        self.scene_requested_map = Some(map_index);
        write_runtime_log(&format!(
            "scene: background request map index={map_index} slug={map_slug}"
        ));
        if let Err(error) = self.scene_loader.request(
            render_state,
            map_index,
            &map_slug,
            self.blue_roster,
            self.red_roster,
            playback,
        ) {
            self.scene_error = Some(error);
        }
    }

    fn open_replay(&mut self, path: &str) {
        self.close_replay();
        self.workspace = Workspace::Replay;
        self.replay_list_open = false;
        self.replay = Some(replay_session::ReplaySession::open(path));
        self.show_replay();
    }

    fn close_replay(&mut self) {
        self.playing = false;
        if self.replay.take().is_some_and(|replay| replay.playback.is_some()) {
            self.selected_map = self.selected_map.min(ui::map_count() - 1);
            self.scene_requested_map = None;
        }
    }

    /// Loads the scene of the opened replay: its map and its heroes. Nothing to show yet when the engine is still opening it.
    fn show_replay(&mut self) {
        let Some(playback) = self.replay.as_ref().and_then(|replay| replay.playback.clone()) else {
            return;
        };
        self.selected_map = playback
            .map_slug
            .as_deref()
            .and_then(ui::map_index_of)
            .unwrap_or(if playback.map_slug.is_some() { ui::map_count() } else { self.selected_map });
        if !playback.hero_types.is_empty() {
            self.blue_roster = [0; 5];
            self.red_roster = [0; 5];
        }
        for (unit_id, unit_type) in &playback.hero_types {
            let index = hero_catalog::index_by_unit_type(unit_type);
            if index == 0 {
                write_runtime_log(&format!("[REPLAY] hero {unit_type} is not in the client's catalog"));
            }
            let slot = *unit_id as usize - 1;
            if slot < 5 {
                self.blue_roster[slot] = index;
            } else {
                self.red_roster[slot - 5] = index;
            }
        }
        self.timeline_seconds = (playback.position() / replay_session::LOOPS_PER_SECOND) as f32;
        self.playing = true;
        self.show_game_fog = false; // a viewer sees both sides
        self.scene_requested_map = None;
    }

    fn poll_replay(&mut self, context: &egui::Context) {
        if let Some(replays) = &mut self.replays {
            replays.poll();
            // the engine starts while the user still looks for a match
            let looks = self.workspace == Workspace::Replay && (self.replay_list_open || self.replay.is_none());
            if looks && replays.has_new() && !self.replay.as_ref().is_some_and(|replay| replay.is_running()) {
                replay_session::prepare();
            }
            if replays.is_reading() {
                context.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        let Some(replay) = &mut self.replay else {
            return;
        };
        let first_frames = replay.poll();
        if replay.is_running() {
            context.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.timeline_duration = (f64::from(replay.loops) / replay_session::LOOPS_PER_SECOND).max(1.0) as f32;
        if first_frames {
            self.show_replay();
        }
    }

    /// The engine's picture stands in the place of the client's own scene, which is not needed then (nor its memory).
    fn engine_draws(&self) -> bool {
        self.engine_shown && self.engine.is_some()
    }

    /// Starts the engine when its picture is wanted, and takes in what it says.
    /// The heroes' portraits the program has no file for (one for other computers has none) come out of the installed game.
    fn fetch_portraits(&mut self, context: &egui::Context) {
        if self.portraits_are_there {
            return;
        }
        let mut waits = false;
        for (hero, portrait) in hero_catalog::heroes().zip(self.hero_portraits.iter_mut().skip(1)) {
            if portrait.is_none() {
                let path = format!("Assets/Textures/storm_ui_glues_draft_portrait_{}.dds", hero.key);
                *portrait = self.runtime_ui_assets.handle(context, &path);
                waits |= portrait.is_none() && self.runtime_ui_assets.failure(&path).is_none();
            }
        }
        self.portraits_are_there = !waits;
    }

    fn poll_engine(&mut self, context: &egui::Context) {
        engine_ui::handed_over(self);
        theme::more_letters(context);
        if self.leaves {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.engine_shown && self.engine.is_none() && self.engine_error.is_none() {
            let started = match &self.render_state {
                Some(state) => engine_view::Engine::start(state, context),
                None => Err(engine_view::obstacle(None).unwrap_or_default()),
            };
            match started {
                Ok(engine) => self.engine = Some(engine),
                Err(_) if engine_ui::waits_for_the_one_before() => context.request_repaint_after(std::time::Duration::from_millis(250)),
                Err(error) => {
                    write_runtime_log(&format!("[ENGINE] not started: {error}"));
                    #[cfg(all(windows, feature = "arena-start"))]
                    engine_training::startup_failed(self, &error);
                    self.engine_error = Some(error);
                }
            }
        }
        if let Some(engine) = &mut self.engine {
            engine.poll();
        }
        if self.engine_draws() && !self.scene_loader.is_loading() {
            if let (Some(scene), Some(state)) = (self.scene.take(), &self.render_state) {
                scene.uninstall(state);
                self.scene_requested_map = None;
            }
        }
    }

    fn poll_scene_loader(&mut self) {
        self.scene_load_status = self.scene_loader.status();
        let Some(loaded) = self.scene_loader.try_result() else {
            return;
        };
        self.scene_load_status = None;
        match loaded.result {
            Ok(mut scene) if loaded.map_index == self.selected_map => {
                write_runtime_log("scene: install completed successfully");
                for (&unit_id, selected) in &self.selected_talents {
                    scene.set_selected_talents(unit_id, selected.values().map(String::as_str));
                }
                if let Some(previous) = self.scene.take() {
                    if let Some(render_state) = self.render_state.as_ref() {
                        previous.unregister_texture(render_state);
                    }
                }
                scene.start_live_gameplay();
                self.scene = Some(scene);
                self.scene_error = None;
                self.hero_swap_slot = None;
            }
            Ok(scene) => {
                write_runtime_log(&format!(
                    "scene: dropping stale loaded map={} selected={}",
                    loaded.map_index, self.selected_map
                ));
                if let Some(render_state) = self.render_state.as_ref() {
                    scene.uninstall(render_state);
                }
            }
            Err(error) => {
                write_runtime_log(&format!("scene: background load failed: {error}"));
                self.scene_error = Some(error);
                self.hero_swap_slot = None;
            }
        }
    }
}

#[cfg(windows)]
fn connect_game() -> Result<ConnectedGame, String> {
    let install = discover_installation().map_err(|error| error.to_string())?;
    let storage = install.open_storage().map_err(|error| error.to_string())?;
    // The expensive CASC name database is opened by the asset worker on its
    // first real request. Keeping startup to installation metadata makes the
    // window appear immediately and avoids a duplicate 400+ MB index here.
    Ok(ConnectedGame {
        _install: install,
        _storage: storage,
    })
}

#[cfg(not(windows))]
fn connect_game() -> Result<ConnectedGame, String> {
    Err("Android использует встроенный offline asset pack".to_owned())
}

impl eframe::App for NativeApp {
    fn raw_input_hook(&mut self, context: &egui::Context, raw: &mut egui::RawInput) {
        #[cfg(windows)]
        numpad::put_right(raw);
        // the minimap's own window is asked here too: what the automation does is meant for the client's
        if let Some(automation) = self.automation.as_mut().filter(|_| raw.viewport_id == egui::ViewportId::ROOT) {
            automation.input.hand_over(raw);
        }
        if raw.viewport_id == egui::ViewportId::ROOT {
            engine_ui::keys(context, self, raw);
        }
    }

    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        // While a map loads, the loader thread issues ~9k wgpu texture and
        // buffer uploads. Every UI frame (egui upload + submit + present)
        // contends with those calls inside wgpu/the driver; at 60 Hz the
        // M3/DDS upload stage flipped between ~3 s and ~20 s depending on
        // frame timing, with or without vsync. The progress screen is
        // therefore painted at most every 50 ms (20 Hz), which measured a
        // stable ~2.8 s. TANK_FIELD_LOADING_FRAME_MS overrides it for
        // diagnostics.
        if self.scene_loader.is_loading() {
            let loading_frame = std::time::Duration::from_millis(
                std::env::var("TANK_FIELD_LOADING_FRAME_MS")
                    .ok()
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(50),
            );
            if let Some(previous) = self.loading_frame_started {
                let elapsed = previous.elapsed();
                if elapsed < loading_frame {
                    std::thread::sleep(loading_frame - elapsed);
                }
            }
            self.loading_frame_started = Some(Instant::now());
        } else {
            self.loading_frame_started = None;
        }
        self.frame_counter = self.frame_counter.wrapping_add(1);
        if self.frame_counter == 1 {
            write_runtime_log(&format!("startup: the first frame after {:.2} s", BEGAN.get_or_init(Instant::now).elapsed().as_secs_f32()));
        }
        self.fps_window_frames = self.fps_window_frames.saturating_add(1);
        let fps_elapsed = self.fps_window_started.elapsed();
        if fps_elapsed.as_secs_f32() >= 0.5 {
            self.measured_fps = self.fps_window_frames as f32 / fps_elapsed.as_secs_f32();
            self.fps_window_started = Instant::now();
            self.fps_window_frames = 0;
        }
        self.poll_scene_loader();
        self.poll_replay(context);
        self.poll_engine(context);
        self.fetch_portraits(context);
        engine_ui::map_show(context, self);
        if let Some(mut automation) = self.automation.take() {
            automation.tick(self, context);
            self.automation = Some(automation);
        }
        if self.asset_capture_active
            && !self.scene_loader.is_loading()
            && (self.scene.is_some() || self.scene_error.is_some())
            && self.scene_requested_map == Some(self.selected_map)
            && self.asset_capture_last_map != Some(self.selected_map)
        {
            self.asset_capture_last_map = Some(self.selected_map);
            if let Some(error) = self.scene_error.as_deref() {
                write_runtime_log(&format!(
                    "[ANDROID-ASSETS] capture map failed map={}/{} slug={} error={error}",
                    self.selected_map + 1,
                    ui::map_count(),
                    ui::map_slug(self.selected_map)
                ));
            }
            if self.selected_map + 1 < ui::map_count() {
                self.selected_map += 1;
                write_runtime_log(&format!(
                    "[ANDROID-ASSETS] capture advancing map={}/{} slug={}",
                    self.selected_map + 1,
                    ui::map_count(),
                    ui::map_slug(self.selected_map)
                ));
            } else {
                self.asset_capture_active = false;
                write_runtime_log("[ANDROID-ASSETS] capture all maps complete");
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.frame_counter >= 2
            && !self.scene_loader.is_loading()
            && !self.engine_draws()
            // the engine is on its way: its picture comes instead, and the memory is wanted for it
            && !(self.engine_shown && self.engine.is_none() && self.engine_error.is_none())
            && !(cfg!(feature = "arena-start") && self.engine_shown && self.engine_error.is_some())
            && self.scene_requested_map != Some(self.selected_map)
        {
            self.start_scene_load();
        }
        // a replay waits for its scene, and at the end of what is computed for the engine
        let computed = self.replay.as_ref().map(|replay| (f64::from(replay.computed()) / replay_session::LOOPS_PER_SECOND) as f32);
        let waiting = computed.is_some_and(|computed| {
            self.scene_loader.is_loading() || self.scene.is_none() || (self.timeline_seconds >= computed && computed < self.timeline_duration)
        });
        if self.playing && !waiting {
            let delta = context.input(|input| input.stable_dt).min(0.1);
            self.timeline_seconds =
                (self.timeline_seconds + delta * self.playback_speed).min(self.timeline_duration);
            if self.timeline_seconds >= self.timeline_duration {
                self.playing = false;
            } else {
                context.request_repaint();
            }
        }
        if let Some(playback) = self.replay.as_ref().and_then(|replay| replay.playback.as_ref()) {
            self.timeline_seconds = self.timeline_seconds.min(computed.unwrap_or(0.0));
            playback.set_position(f64::from(self.timeline_seconds) * replay_session::LOOPS_PER_SECOND);
        }
        if self.scene_loader.is_loading() {
            context.request_repaint_after(std::time::Duration::from_millis(16));
        }
        if let Some(delay) = self
            .scene
            .as_ref()
            .and_then(scene::SceneRenderer::advance_live_gameplay)
        {
            context.request_repaint_after(delay);
        }
        #[cfg(all(windows, feature = "engine"))]
        engine_lessons::scenarios_go_on(self);
        #[cfg(all(windows, feature = "engine"))]
        analysis::go_on(context, self);
        #[cfg(all(windows, feature = "engine"))]
        teams::go_on(context, self);
        if engine_play::show(context, self) {
            #[cfg(all(windows, feature = "engine"))]
            engine_training::show(context, self);
            return;
        }
        #[cfg(not(target_os = "android"))]
        {
            ui::top_menu(context, self);
            #[cfg(all(windows, feature = "engine"))]
            let is_library = matches!(self.workspace, Workspace::Scenarios | Workspace::Analysis | Workspace::Team);
            #[cfg(not(all(windows, feature = "engine")))]
            let is_library = false;
            if self.workspace == Workspace::Settings {
                ui::settings_workspace(context, self);
            } else if is_library {
                #[cfg(all(windows, feature = "engine"))]
                match self.workspace {
                    Workspace::Analysis => analysis::page(context, self),
                    Workspace::Team => teams::page(context, self),
                    _ => engine_lessons::scenarios(context, self),
                }
            } else {
                ui::command_bar(context, self);
                ui::team_panels(context, self);
                ui::timeline(context, self);
                ui::workspace(context, self);
            }
            ui::fps_overlay(context, self);
            #[cfg(all(windows, feature = "engine"))]
            engine_training::show(context, self);
        }
        #[cfg(target_os = "android")]
        {
            ui::android_workspace(context, self);
            ui::fps_overlay(context, self);
        }
    }
}
