//! The client built without the engine (Android, or without the feature `engine`): the same names as in engine_view.rs, and no engine.

use crate::egui::{self, Rect, Vec2};
use eframe::egui_wgpu::RenderState;

pub fn reserve() {}

pub fn obstacle(_: Option<&RenderState>) -> Option<String> {
    Some("Эта сборка клиента без движка игры".to_owned())
}

/// There is never one.
pub enum Engine {}

/// `Engine` has a field `error`; so has what it can be read as.
pub struct Facts {
    pub error: Option<String>,
}
impl std::ops::Deref for Engine {
    type Target = Facts;
    fn deref(&self) -> &Facts {
        match *self {}
    }
}

impl Engine {
    pub fn is_choosing(&self) -> bool {
        match *self {}
    }
    pub fn is_ready(&self) -> bool {
        match *self {}
    }
    pub fn has_failed(&self) -> Option<String> {
        match *self {}
    }
    pub fn start(_: &RenderState, _: &egui::Context) -> Result<Self, String> {
        Err(obstacle(None).unwrap_or_default())
    }
    pub fn poll(&mut self) {
        match *self {}
    }
    pub fn position(&self) -> Option<f64> {
        match *self {}
    }
    pub fn paint(&mut self, _: &egui::Ui, _: Rect) -> Option<(Rect, Vec2)> {
        match *self {}
    }
    pub fn map_title(&self) -> Option<String> {
        match *self {}
    }
    pub fn minimap_size(&self) -> Option<Vec2> {
        match *self {}
    }
    pub fn paint_minimap(&self, _: &egui::Ui, _: Rect) {
        match *self {}
    }
    pub fn report(&self) -> serde_json::Value {
        match *self {}
    }
    pub fn rate(&self) -> (f32, f32) {
        match *self {}
    }
}

pub const IS_BUILT_IN: bool = false;
#[derive(Default)]
pub struct Alone;
pub fn start(_: &mut crate::NativeApp) {}
pub fn show(_: &egui::Context, _: &mut crate::NativeApp) -> bool {
    false
}
pub fn open(_: &mut crate::NativeApp, _: &std::path::Path) {}
pub fn open_start(_: &mut crate::NativeApp) {}
pub fn handed_over(_: &mut crate::NativeApp) {}
pub fn waits_for_the_one_before() -> bool {
    false
}
pub fn change_build(_: &mut crate::NativeApp, _: u32) {}
pub fn has_sandbox(_: u32) -> bool {
    false
}
pub struct Hero {
    pub name: String,
    pub role: &'static str,
}
pub fn hero(_: &crate::NativeApp, _: u32) -> Option<Hero> {
    None
}
pub fn nick(_: &crate::NativeApp, _: u32) -> Option<String> {
    None
}
pub fn picture(_: &egui::Context, _: &mut crate::NativeApp, _: u32, _: bool) -> Option<egui::TextureId> {
    None
}
pub fn roster(_: &crate::NativeApp, _: u32) -> usize {
    0
}
pub fn life(_: &crate::NativeApp, _: u32) -> Option<[f32; 2]> {
    None
}
pub fn choose(_: &mut crate::NativeApp, _: u32) {}
pub fn pick_hero(_: &mut crate::NativeApp, _: u32, _: usize) {}
pub fn skins(_: &mut egui::Ui, _: &mut crate::NativeApp, _: u32, _: usize) -> bool {
    true
}
pub fn may_pick(_: &crate::NativeApp) -> bool {
    false
}
pub fn panel_switches(_: &mut egui::Ui, _: &mut crate::NativeApp) {}
pub fn console(_: &mut egui::Ui, _: &mut crate::NativeApp) {}
pub fn console_height(_: &crate::NativeApp) -> f32 {
    0.0
}
pub fn abilities(_: &crate::NativeApp) -> Vec<(String, String)> {
    Vec::new()
}
pub fn has_the_keys(_: &crate::NativeApp) -> bool {
    false
}
pub fn keys(_: &egui::Context, _: &mut crate::NativeApp, _: &mut egui::RawInput) {}
pub fn spot(engine: &Engine, _: &[&str]) -> Option<egui::Pos2> {
    match *engine {}
}
pub fn map_menu(_: &mut egui::Ui, _: &mut crate::NativeApp) {}
pub fn map_show(_: &egui::Context, _: &mut crate::NativeApp) {}
pub fn focus(_: &mut crate::NativeApp, _: u32) {}
pub fn workspace(_: &mut egui::Ui, _: Rect, _: &egui::Response, _: &mut crate::NativeApp) {}
pub fn automation(engine: &mut Engine, _: &str) -> Result<(), String> {
    match *engine {}
}
