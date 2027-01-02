//! Where the client finds what is not inside it, and where it keeps what it makes.
//!
//! There are two kinds of the program. The project's own takes everything from the project's folder, `.codex-local` of it. The one for other
//! computers (feature `standalone`) has the engine's image and the replays' schema inside itself, takes the rest from the installed game and
//! writes to one folder of the user's, `%LOCALAPPDATA%\TankField`, and nowhere else.
use hots_game_data::{discover_installation, GameInstall};
use std::path::PathBuf;
use std::sync::OnceLock;

pub const STANDALONE: bool = cfg!(feature = "standalone");

/// The project's folder. A program for other computers has none: what looks for something there does not find it.
pub fn project() -> PathBuf {
    #[cfg(feature = "standalone")]
    return kept();
    #[cfg(not(feature = "standalone"))]
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
/// What the client makes for itself and can make again.
pub fn local() -> PathBuf {
    if STANDALONE { kept() } else { project().join(".codex-local") }
}
/// The user's folder of a program for other computers.
pub fn kept() -> PathBuf {
    let own = std::env::var_os("TANK_FIELD_DATA_DIR").map(PathBuf::from);
    own.or_else(|| std::env::var_os("LOCALAPPDATA").map(|folder| PathBuf::from(folder).join("TankField"))).unwrap_or_else(|| PathBuf::from("TankFieldData"))
}
/// The installed game, looked for once.
pub fn game() -> Option<&'static GameInstall> {
    static GAME: OnceLock<Option<GameInstall>> = OnceLock::new();
    GAME.get_or_init(|| discover_installation().ok()).as_ref()
}
pub fn game_build() -> Option<u32> {
    game()?.build().build_number()
}
/// The game's data of a version: the installed game itself, for a version that is not the installed one with a folder laid over it (`older`).
/// In the project's folder every version has a copy of its own.
pub fn data(build: u32) -> Option<PathBuf> {
    if STANDALONE {
        let there = game().filter(|game| game.build().build_number() == Some(build) || hots_game_data::older::version(build).is_some());
        return there.map(|game| game.root().to_path_buf());
    }
    Some(local().join(format!("casc-{build}-view"))).filter(|folder| folder.is_dir())
}

/// What a version has in the place of files of the installed game, which is of another one (hots-game-data, older.rs). None: it is the installed
/// one, or every version has its own data here.
pub fn older(build: u32) -> Option<PathBuf> {
    (STANDALONE && game_build() != Some(build)).then(|| kept().join(format!("game-{build}")))
}

/// The engine's image without the program's code (decomp/scripts/port/pack_image.py), packed.
#[cfg(feature = "standalone")]
static IMAGE: &[u8] = include_bytes!(env!("TANK_FIELD_IMAGE"));
#[cfg(feature = "standalone")]
pub fn image() -> Option<Vec<u8>> {
    use std::io::Read;
    let mut plain = Vec::with_capacity(16 << 20);
    flate2::read::ZlibDecoder::new(IMAGE).read_to_end(&mut plain).ok()?;
    Some(plain)
}
#[cfg(all(feature = "engine", not(feature = "standalone")))]
pub fn image() -> Option<Vec<u8>> {
    None
}

/// Why the engine cannot run beside the game that is installed here, in the user's words.
#[cfg(feature = "engine")]
pub fn unfit(builds: &[u32]) -> Option<String> {
    if !STANDALONE || data(crate::replay_passport::own_build()).is_some() {
        return None;
    }
    let Some(game) = game() else {
        return Some("Не найдена установленная Heroes of the Storm. Установите её через Battle.net и запустите программу снова".to_owned());
    };
    let version = &game.build().version;
    match game.build().build_number() {
        Some(build) if builds.contains(&build) => None,
        _ => Some(format!("Игра обновилась до {version}, эта программа рассчитана на другую сборку. Возьмите у тренера новую версию программы")),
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
