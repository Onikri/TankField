use crate::{AssetPath, AssetStorage, Blob};
use mpq::Archive;
use std::{
    env, fmt, fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// Read-only access to a Blizzard StormMap container.
///
/// The archive is opened in place. Individual members become immutable,
/// content-addressed blobs; nothing is extracted or mirrored on disk.
pub struct StormMapStorage {
    path: PathBuf,
    archive: Mutex<Archive>,
}

impl StormMapStorage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StormMapError> {
        let path = path.as_ref().to_path_buf();
        let bytes = fs::read(&path).map_err(StormMapError::Io)?;
        Self::from_bytes(path, bytes)
    }

    pub fn from_bytes(path: impl Into<PathBuf>, bytes: Vec<u8>) -> Result<Self, StormMapError> {
        let archive = Archive::load(bytes).map_err(StormMapError::Mpq)?;
        Ok(Self {
            path: path.into(),
            archive: Mutex::new(archive),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn read_member(&self, name: &str) -> Result<Blob, StormMapError> {
        self.read_member_bounded(name, usize::MAX)
    }

    pub fn read_member_bounded(&self, name: &str, max_size: usize) -> Result<Blob, StormMapError> {
        let mut archive = self.archive.lock().map_err(|_| StormMapError::Poisoned)?;
        let file = match archive.open_file(name) {
            Ok(file) => file,
            // The library refuses a member of no bytes, with this kind and the member's name as the whole message.
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof && error.to_string() == name => {
                return Ok(Blob::from_vec(Vec::new()));
            }
            Err(error) => return Err(StormMapError::Mpq(error)),
        };
        let size = file.size() as usize;
        if size > max_size {
            return Err(StormMapError::Mpq(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{name} declares {size} bytes; limit is {max_size}"),
            )));
        }
        let mut bytes = vec![0; size];
        let read = file
            .read(&mut archive, &mut bytes)
            .map_err(StormMapError::Mpq)?;
        if read != bytes.len() {
            return Err(StormMapError::ShortRead {
                name: name.to_owned(),
                expected: bytes.len(),
                actual: read,
            });
        }
        Ok(Blob::from_vec(bytes))
    }
}

impl AssetStorage for StormMapStorage {
    type Error = StormMapError;
    fn open(&self, path: &AssetPath) -> Result<Blob, Self::Error> {
        self.read_member(path.as_str())
    }
}

/// Finds a map without copying it. Explicit configuration wins, followed by
/// installation-adjacent and workspace-adjacent Blizzard map directories.
pub fn locate_stormmap(game_root: &Path, file_name: &str) -> Result<PathBuf, StormMapError> {
    let mut candidates = Vec::new();
    if let Some(root) = env::var_os("HOTS_STORMMAP_DIR") {
        candidates.push(PathBuf::from(root).join(file_name));
    }
    candidates.extend([
        game_root.join("Maps").join(file_name),
        game_root.join("maps").join(file_name),
    ]);
    candidates.extend(workspace_maps().map(|root| root.join(file_name)));
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .map(|path| path.canonicalize().unwrap_or(path))
        .ok_or_else(|| StormMapError::NotFound(file_name.to_owned()))
}

/// The maps beside this project's folder; a program for other computers has none.
pub fn workspace_maps() -> Option<PathBuf> {
    #[cfg(feature = "standalone")]
    return None;
    #[cfg(not(feature = "standalone"))]
    Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../hots_release_stormmaps"))
}

fn normalized_map_name(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn find_stormmap_by_slug(root: &Path, wanted: &str, depth: usize) -> Option<PathBuf> {
    if depth > 5 || !root.is_dir() {
        return None;
    }
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_stormmap_by_slug(&path, wanted, depth + 1) {
                return Some(found);
            }
            continue;
        }
        let is_stormmap = path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("stormmap"));
        if !is_stormmap {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if normalized_map_name(stem) == wanted {
            return Some(path.canonicalize().unwrap_or(path));
        }
    }
    None
}

/// Locates a StormMap by the UI/web-style slug (`cursed-hollow`,
/// `battlefield-of-eternity`, ...). Blizzard filenames use punctuation and
/// capitalization inconsistently, so compare normalized alphanumeric stems
/// instead of maintaining a brittle map-by-map filename table.
pub fn locate_stormmap_slug(game_root: &Path, slug: &str) -> Result<PathBuf, StormMapError> {
    let requested = normalized_map_name(slug);
    if requested.is_empty() {
        return Err(StormMapError::NotFound(slug.to_owned()));
    }
    // Several retail StormMaps retain their early/internal battleground names.
    // Accept both the UI slug and the short replay/data name. Keep aliases as
    // static strings so `requested` can be owned by the candidate vector
    // without borrowing it through the match result.
    let internal = match requested.as_str() {
        "gardenofterror" => Some("hauntedwoods"),
        "infernalshrines" => Some("shrines"),
        "skytemple" => Some("controlpoints"),
        "tombofthespiderqueen" => Some("crypts"),
        "hanamuratemple" => Some("hanamura"),
        "volskayafoundry" => Some("volskaya"),
        _ => None,
    };
    let mut wanted = vec![requested];
    if let Some(internal) = internal {
        wanted.push(internal.to_owned());
    }

    let mut roots = Vec::new();
    if let Some(root) = env::var_os("HOTS_STORMMAP_DIR") {
        roots.push(PathBuf::from(root));
    }
    roots.extend([
        game_root.join("Maps"),
        game_root.join("maps"),
    ]);
    roots.extend(workspace_maps());

    roots
        .into_iter()
        .find_map(|root| {
            wanted
                .iter()
                .find_map(|candidate| find_stormmap_by_slug(&root, candidate, 0))
        })
        .or_else(|| crate::map_cache::cached_map(&wanted[0]))
        .ok_or_else(|| StormMapError::NotFound(slug.to_owned()))
}

#[derive(Debug)]
pub enum StormMapError {
    Io(io::Error),
    Mpq(io::Error),
    NotFound(String),
    Poisoned,
    ShortRead {
        name: String,
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for StormMapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) | Self::Mpq(error) => error.fmt(formatter),
            Self::NotFound(name) => write!(
                formatter,
                "StormMap {name} не найден рядом с игрой или в HOTS_STORMMAP_DIR"
            ),
            Self::Poisoned => formatter.write_str("поток чтения StormMap повреждён"),
            Self::ShortRead {
                name,
                expected,
                actual,
            } => write!(
                formatter,
                "StormMap member {name}: прочитано {actual} из {expected} байт"
            ),
        }
    }
}

impl std::error::Error for StormMapError {}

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
