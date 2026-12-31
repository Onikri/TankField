//! Where the game keeps the replays of the user: `Documents\Heroes of the Storm\Accounts\<account>\<region-Hero-realm-player>\Replays`,
//! with a folder for every kind of match under it. Documents is asked of Windows, which knows where it was moved (OneDrive or
//! another disk). Nothing here writes, moves or deletes.

use std::path::{Path, PathBuf};

/// The user's Documents as Windows has it now.
#[cfg(windows)]
fn documents() -> Option<PathBuf> {
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KF_FLAG_DEFAULT},
    };
    // the text is Windows's until it is freed here, whether it could be read or not
    unsafe {
        let told = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok()?;
        let path = told.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(told.0 as *const _));
        path
    }
}

#[cfg(not(windows))]
fn documents() -> Option<PathBuf> {
    None
}

/// The `Accounts` folders there are. Besides the Documents of today: the places a game may have written to before Documents was moved.
fn accounts() -> Vec<PathBuf> {
    let from = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let places = [
        documents(),
        from("USERPROFILE").map(|home| home.join("Documents")),
        from("OneDrive").map(|cloud| cloud.join("Documents")),
        from("HOME").map(|home| home.join("Documents")),
    ];
    let mut found: Vec<(PathBuf, PathBuf)> = Vec::new();
    for folder in places.into_iter().flatten().map(|place| place.join("Heroes of the Storm").join("Accounts")) {
        // one folder reached by two ways is one folder
        let Ok(real) = folder.canonicalize() else { continue };
        if folder.is_dir() && !found.iter().any(|(_, known)| *known == real) {
            found.push((folder, real));
        }
    }
    found.into_iter().map(|(folder, _)| folder).collect()
}

fn inside(folder: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        // a link is not followed: it could lead back up
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => folders.push(entry.path()),
            Ok(_) => files.push(entry.path()),
            Err(_) => {}
        }
    }
    folders.sort();
    (folders, files)
}

/// Every folder under `Replays` of every account and player, the empty ones too: new replays appear in them.
fn under(accounts: &Path) -> Vec<PathBuf> {
    let mut wait: Vec<PathBuf> = inside(accounts).0.iter().flat_map(|account| inside(account).0).map(|player| player.join("Replays")).filter(|folder| folder.is_dir()).collect();
    let mut all = Vec::new();
    while let Some(folder) = wait.pop() {
        wait.extend(inside(&folder).0);
        all.push(folder);
    }
    all.sort();
    all
}

/// The game's replay folders on this computer.
pub fn folders() -> Vec<PathBuf> {
    accounts().iter().flat_map(|accounts| under(accounts)).collect()
}

/// The replays in those folders, the newest file first.
pub fn files() -> Vec<PathBuf> {
    let mut dated: Vec<(std::time::SystemTime, PathBuf)> = folders()
        .iter()
        .flat_map(|folder| inside(folder).1)
        .filter(|path| path.extension().is_some_and(|end| end.eq_ignore_ascii_case("StormReplay")))
        .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
        .collect();
    dated.sort_by(|a, b| b.cmp(a));
    dated.into_iter().map(|(_, path)| path).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_folders_of_every_account_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("hots-replay-card-{}", std::process::id()));
        for folder in ["1/2-Hero-1-1/Replays/Multiplayer", "1/2-Hero-1-2/Replays", "2/2-Hero-1-3/Saves", "3/Hotkeys"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let told: Vec<String> = under(&root).iter().map(|folder| folder.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(told, ["1/2-Hero-1-1/Replays", "1/2-Hero-1-1/Replays/Multiplayer", "1/2-Hero-1-2/Replays"]);
    }
}
