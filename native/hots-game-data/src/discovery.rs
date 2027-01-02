use crate::{BuildInfoError, GameInstall};
use std::{
    collections::HashSet,
    env, fmt,
    path::{Path, PathBuf},
};

const INSTALL_ENV: &str = "HOTS_INSTALL_DIR";

pub fn discover_installation() -> Result<GameInstall, DiscoveryError> {
    let candidates = candidate_installations();
    for candidate in &candidates {
        if let Ok(install) = GameInstall::open(candidate) {
            return Ok(install);
        }
    }
    Err(DiscoveryError::NotFound(candidates))
}

pub fn candidate_installations() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = env::var_os(INSTALL_ENV).filter(|value| !value.is_empty()) {
        candidates.push(PathBuf::from(path));
    }

    #[cfg(windows)]
    candidates.extend(told_by_battle_net());

    if let Ok(executable) = env::current_exe() {
        for parent in executable.ancestors().take(5) {
            candidates.push(parent.join("Heroes of the Storm"));
        }
    }

    #[cfg(windows)]
    for drive in b'C'..=b'Z' {
        let root = format!("{}:\\", drive as char);
        candidates.extend([
            PathBuf::from(format!("{root}BattleNet\\Heroes of the Storm")),
            PathBuf::from(format!("{root}Games\\Heroes of the Storm")),
            PathBuf::from(format!("{root}Program Files\\Heroes of the Storm")),
            PathBuf::from(format!("{root}Program Files (x86)\\Heroes of the Storm")),
            PathBuf::from(format!("{root}Heroes of the Storm")),
        ]);
    }

    let mut unique = HashSet::new();
    candidates
        .into_iter()
        .filter(|path| unique.insert(normalize_for_comparison(path)))
        .collect()
}

/// Battle.net keeps where it has put its games (paths with "/", among other fields of its list): the ones that name this game.
#[cfg(windows)]
fn told_by_battle_net() -> Vec<PathBuf> {
    let Some(data) = env::var_os("ProgramData") else { return Vec::new() };
    let list = std::fs::read(PathBuf::from(data).join("Battle.net\\Agent\\product.db")).unwrap_or_default();
    let text = String::from_utf8_lossy(&list).into_owned();
    text.split(|letter: char| letter.is_control() || letter == char::REPLACEMENT_CHARACTER)
        .filter(|part| part.contains("Heroes of the Storm"))
        .filter_map(|part| part.get(part.find(':')?.checked_sub(1)?..))
        // the engine tells the game's folder by its path as Windows writes it
        .map(|path| PathBuf::from(path.replace('/', "\\")))
        .collect()
}

pub(crate) fn validate_installation(root: &Path) -> Result<(), DiscoveryError> {
    let required = [
        root.join("Heroes of the Storm.exe"),
        root.join(".build.info"),
        root.join("HeroesData").join("data"),
        root.join("HeroesData").join("indices"),
    ];
    if let Some(missing) = required.iter().find(|path| !path.exists()) {
        return Err(DiscoveryError::InvalidInstall {
            root: root.to_path_buf(),
            missing: missing.to_path_buf(),
        });
    }
    Ok(())
}

fn normalize_for_comparison(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

#[derive(Debug)]
pub enum DiscoveryError {
    NotFound(Vec<PathBuf>),
    InvalidInstall { root: PathBuf, missing: PathBuf },
    BuildInfo(BuildInfoError),
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(_) => formatter.write_str(
                "Heroes of the Storm не найдена; укажите HOTS_INSTALL_DIR или выберите папку в клиенте",
            ),
            Self::InvalidInstall { root, missing } => write!(
                formatter,
                "{} не является полной установкой HotS: отсутствует {}",
                root.display(),
                missing.display()
            ),
            Self::BuildInfo(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for DiscoveryError {}

impl From<BuildInfoError> for DiscoveryError {
    fn from(value: BuildInfoError) -> Self {
        Self::BuildInfo(value)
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
