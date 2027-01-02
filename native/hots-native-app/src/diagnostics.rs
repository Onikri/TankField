//! Shareable diagnostics. Never forward raw runtime messages or replay data.
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
static LOCK: Mutex<()> = Mutex::new(());
const LIMIT: u64 = 256 * 1024;
fn file(name: &str) -> PathBuf {
    crate::runtime_log_path().with_file_name(name)
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
const LIVE: &str = "TankField-errors.log";
const OLD: &str = "TankField-errors-before.log";
pub fn start() {
    let _ = fs::create_dir_all(file(LIVE).parent().unwrap());
    let _ = fs::rename(file(LIVE), file(OLD));
    event(&format!(
        "Tank Field Alpha 7.2 | UTC unix={} | {} {}",
        now(),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
}
pub fn event(text: &str) {
    let Ok(_lock) = LOCK.try_lock() else { return };
    let path = file(LIVE);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= LIMIT) {
        let _ = fs::rename(&path, file(OLD));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = crate::BEGAN.get().map_or(0., |s| s.elapsed().as_secs_f64());
        let _ = writeln!(f, "+{t:.3}s {text}");
    }
}
pub fn failure(location: &std::panic::Location<'_>, kind: &str, text: &str) {
    let source = location.file().rsplit(['/', '\\']).next().unwrap_or("?");
    let code = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .find(|s| s.len() == 8 && s.starts_with(['8', 'c', 'C']))
        .unwrap_or("-");
    let category = [
        "out of memory",
        "access denied",
        "device lost",
        "device removed",
        "timeout",
        "not found",
        "assertion",
        "index out of bounds",
        "unwrap",
        "shader",
        "CASC",
        "replay",
        "map",
        "loading",
        "network",
        "connection",
        "engine",
    ]
    .into_iter()
    .find(|k| text.contains(k))
    .unwrap_or("other");
    event(&format!(
        "{kind} {source}:{}:{} group={category} code={code}",
        location.line(),
        location.column()
    ));
}
pub fn export() -> io::Result<PathBuf> {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = file("TankField-report.txt");
    let mut bytes = Vec::new();
    for name in [OLD, LIVE] {
        let f = match fs::File::open(file(name)) {
            Ok(f) => f,
            Err(e) if name == OLD && e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        writeln!(bytes, "--- {name} ---")?;
        use std::io::Read;
        f.take(LIMIT + 4096).read_to_end(&mut bytes)?;
    }
    fs::write(&path, bytes)?;
    Ok(path)
}
pub fn panel(ui: &mut eframe::egui::Ui) {
    let key = ui.id().with("support-report");
    ui.add_space(16.);
    ui.separator();
    ui.strong("Диагностика");
    ui.small("Отчёт за два последних запуска. Передайте файл разработчику вручную.");
    if ui.button("Сохранить отчёт об ошибках").clicked() {
        let status = match export() {
            Ok(path) => {
                #[cfg(windows)]
                let _ = std::process::Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(&path)
                    .spawn();
                format!("Сохранено в {}", path.display())
            }
            Err(e) => format!("Не удалось сохранить отчёт. {e}"),
        };
        ui.data_mut(|d| d.insert_temp(key, status));
    }
    if let Some(s) = ui.data(|d| d.get_temp::<String>(key)) {
        ui.label(s);
    }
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
