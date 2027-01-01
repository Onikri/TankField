//! How loud the match is: the switch and the volumes, kept in sound.json. The kinds are the game's own options.
use crate::egui::{self, RichText};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, MutexGuard, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Sound {
    on: bool,
    /// In the order of `KINDS`, 0 to 1.
    loud: [f32; 7],
}
impl Default for Sound {
    /// Until something is chosen here: as the user has it in the game.
    fn default() -> Self {
        Self { on: true, loud: of_the_game() }
    }
}
#[cfg(all(windows, feature = "engine"))]
fn of_the_game() -> [f32; 7] {
    hots_play::play::sound::of_the_game()
}
#[cfg(not(all(windows, feature = "engine")))]
fn of_the_game() -> [f32; 7] {
    [1.0; 7]
}

/// The order of `hots_play::play::sound::KINDS`.
const KINDS: [(&str, &str); 7] = [
    ("Общая громкость", "mastervolume"),
    ("Музыка", "musicvolume"),
    ("Окружение", "soundambiencevolume"),
    ("Эффекты", "soundeffectsvolume"),
    ("Готовность способностей", "soundreadyvolume"),
    ("Интерфейс", "sounduivolume"),
    ("Голоса", "soundvoicesvolume"),
];

fn path() -> std::path::PathBuf {
    crate::portable_state_root().join("sound.json")
}
fn sound() -> MutexGuard<'static, Sound> {
    static SOUND: OnceLock<Mutex<Sound>> = OnceLock::new();
    SOUND
        .get_or_init(|| Mutex::new(std::fs::read(path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}
fn keep(sound: &Sound) {
    let path = path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = serde_json::to_vec_pretty(sound).map_err(std::io::Error::from).and_then(|bytes| std::fs::write(&path, bytes)) {
        eprintln!("sound.json: {error}");
    }
}

/// Before every picture: the engine hears of it at once, also in the middle of a match.
#[cfg(all(windows, feature = "engine"))]
pub fn tell_the_engine(ready: bool) {
    let now = *sound();
    hots_play::play::sound::loud(ready && now.on, now.loud);
}

pub fn is_on() -> bool {
    sound().on
}
pub fn turn(on: bool) {
    let mut now = sound();
    now.on = on;
    keep(&now);
}
/// For trials: `master 0.5`, `on`, `off`.
pub fn automation(words: &str) -> Result<(), String> {
    let mut now = sound();
    match words.split_whitespace().collect::<Vec<_>>()[..] {
        ["on"] => now.on = true,
        ["off"] => now.on = false,
        [name, value] => {
            let k = KINDS.iter().position(|(_, option)| *option == name).ok_or("no such volume")?;
            now.loud[k] = value.parse::<f32>().map_err(|error| error.to_string())?.clamp(0.0, 1.0);
        }
        _ => return Err("on | off | OPTION VALUE".into()),
    }
    Ok(())
}

pub fn page(ui: &mut egui::Ui) {
    let mut now = *sound();
    let p = kit::pal(ui);
    kit::settings_card(ui, icons::SPEAKER_HIGH, "Звук матча", "Голоса, способности, музыка и окружение из движка игры", |ui| {
        kit::toggle_switch(ui, &mut now.on);
    });
    ui.add_space(6.0);
    ui.add_enabled_ui(now.on, |ui| {
        for (k, (title, _)) in KINDS.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.allocate_ui_with_layout(egui::Vec2::new(210.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(210.0);
                    ui.label(RichText::new(*title).color(p.text));
                });
                let mut percent = now.loud[k] * 100.0;
                if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).fixed_decimals(0).suffix(" %")).changed() {
                    now.loud[k] = percent / 100.0;
                }
            });
        }
    });
    ui.add_space(8.0);
    if kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Как в игре", false).clicked() {
        now = Sound::default();
    }
    let mut kept = sound();
    if *kept != now {
        *kept = now;
        keep(&now);
    }
}
