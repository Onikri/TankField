//! The delay of a network: what the player orders reaches the engine so many loops later. The loops are the match's, so it is the same delay at
//! every speed. The picture shows a loop, the order is given at it, and it is done at the beginning of that loop + the delay.
use super::course;
use super::LOOPS;
use crate::egui::{self, Pos2, RichText};
use crate::engine_view::Engine;
use crate::ui::kit;
use crate::NativeApp;
use hots_play::play::live::{line, Command};

#[derive(Default)]
pub struct Delay {
    pub open: bool,
    pub loops: u32,
    /// The last orders: given at, done at.
    last: Vec<(u32, u32, String)>,
}
impl Delay {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "open": self.open, "loops": self.loops, "last": self.last })
    }
}

/// None: it comes later.
pub fn on_its_way(engine: &mut Engine, command: Command) -> Option<Command> {
    let loops = engine.lessons.delay.loops;
    if loops == 0 || !matches!(command, Command::Order { .. } | Command::Press { .. } | Command::Held { .. }) {
        return Some(command);
    }
    let at = engine.seen().at;
    let line = line(&command);
    let last = &mut engine.lessons.delay.last;
    last.push((at, at + loops, line.clone()));
    if last.len() > 8 {
        last.remove(0);
    }
    course::at(engine, at + loops, line);
    None
}
fn milliseconds(loops: u32) -> f32 {
    loops as f32 / LOOPS * 1000.0
}

pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.lessons.delay.open) else { return };
    let mut open = true;
    kit::window(egui_phosphor::regular::WIFI_HIGH, "Задержка сети", "lesson delay").open(&mut open).resizable(false).default_pos(Pos2::new(384.0, 190.0)).show(context, |ui| {
        let p = kit::pal(ui);
        let loops = &mut engine.lessons.delay.loops;
        ui.spacing_mut().slider_width = 240.0;
        ui.add(egui::Slider::new(loops, 0..=16).show_value(false));
        let text = if *loops == 0 { "Нет".to_owned() } else { format!("Приказы доходят через {:.0} мс, тактов: {loops}", milliseconds(*loops)) };
        ui.label(RichText::new(text).size(13.5).color(p.text));
    });
    engine.lessons.delay.open = open;
}
/// delay [<loops>]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    match words {
        [] => engine.lessons.delay.open ^= true,
        [loops] => engine.lessons.delay.loops = loops.parse().map_err(|_| "loops")?,
        _ => return Err("delay <loops>".to_owned()),
    }
    Ok(())
}
