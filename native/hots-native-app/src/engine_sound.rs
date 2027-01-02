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

/// Runs on the engine's output thread only. WASAPI handles conversion to the
/// shared device format. If the endpoint goes away, reopen the default one.
#[cfg(all(windows, feature = "engine"))]
pub fn render(rate: u32, fill: &mut dyn FnMut(&mut [i16], bool) -> bool) -> bool {
    use windows::Win32::System::{Com::*, Threading::*};
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() { return false; }
        let task = AvSetMmThreadCharacteristicsW(windows::core::w!("Audio"), &mut 0);
        let mut started = false;
        let result = endpoint(rate, fill, &mut started);
        if let Ok(task) = task { let _ = AvRevertMmThreadCharacteristics(task); }
        CoUninitialize();
        if let Err(error) = result {
            println!("sound: WASAPI {error}");
            if started { std::thread::sleep(std::time::Duration::from_millis(20)); }
        }
        started
    }
}

#[cfg(all(windows, feature = "engine"))]
unsafe fn endpoint(rate: u32, fill: &mut dyn FnMut(&mut [i16], bool) -> bool, started: &mut bool) -> windows::core::Result<()> {
    use windows::Win32::{Foundation::*, Media::Audio::*, System::{Com::*, Threading::*}};
    struct Event(HANDLE);
    impl Drop for Event {
        fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } }
    }
    // Declared first so the event outlives the client on every error path.
    let ready = Event(CreateEventW(None, false, false, None)?);
    let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let device = list.GetDefaultAudioEndpoint(eRender, eConsole)?;
    let audio: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0,
    };
    let mut period = 0;
    audio.GetDevicePeriod(Some(&mut period), None)?;
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    audio.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, (3 * period).max(300_000), 0, &format, None)?;
    audio.SetEventHandle(ready.0)?;
    let output: IAudioRenderClient = audio.GetService()?;
    let capacity = audio.GetBufferSize()?;
    println!("sound: WASAPI shared, {rate} Hz, {capacity} frames, period {} us", period / 10);
    loop {
        let padding = audio.GetCurrentPadding()?;
        let frames = capacity.saturating_sub(padding);
        if frames > 0 {
            let buffer = output.GetBuffer(frames)?;
            let samples = std::slice::from_raw_parts_mut(buffer.cast::<i16>(), frames as usize * 2);
            let keep = fill(samples, *started && padding == 0);
            output.ReleaseBuffer(frames, 0)?;
            if !keep { break; }
        }
        if !*started {
            audio.Start()?;
            *started = true;
        }
        if WaitForSingleObject(ready.0, 500) != WAIT_OBJECT_0 {
            println!("sound: WASAPI endpoint stopped responding");
            break;
        }
    }
    let _ = audio.Stop();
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
