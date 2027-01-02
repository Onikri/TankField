//! The replays the game has written on this computer. A thread of its own reads the new ones once and remembers what they told; the files themselves
//! are never touched.
use super::base::Key;
use hots_replay_card::Card;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Cards of another make are read from the files anew.
const VERSION: u32 = 1;
const AGAIN: Duration = Duration::from_secs(45);
/// The game may still be writing a file that is younger.
const YOUNG: Duration = Duration::from_secs(8);

#[derive(Clone, Debug)]
pub struct Found {
    pub path: PathBuf,
    pub key: Key,
    pub card: Arc<Card>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Read {
    path: PathBuf,
    size: u64,
    time: u64,
    /// None: the file is no whole replay.
    card: Option<Card>,
}
#[derive(Default, Serialize, Deserialize)]
struct Remembered {
    version: u32,
    all: Vec<Read>,
}
enum News {
    Found(Box<Found>),
    /// So many files are still to be read.
    Left(usize),
}
#[derive(Default)]
pub struct Local {
    pub found: HashMap<Key, Found>,
    pub left: usize,
    /// All that was there at the start has been read.
    pub is_read: bool,
    thread: Option<(Sender<()>, Receiver<News>)>,
}
impl Local {
    pub fn begin(&mut self, memory: PathBuf, wake: impl Fn() + Send + 'static) {
        if self.thread.is_some() {
            return;
        }
        let ((ask, asked), (tell, news)) = (channel(), channel());
        std::thread::spawn(move || go(&memory, &asked, &tell, &wake));
        self.thread = Some((ask, news));
    }
    /// Look at once, not at the next turn.
    pub fn look(&self) {
        if let Some((ask, _)) = &self.thread {
            let _ = ask.send(());
        }
    }
    /// Is there anything new?
    pub fn poll(&mut self) -> bool {
        let Some((_, news)) = &self.thread else { return false };
        let mut is_new = false;
        for news in news.try_iter() {
            is_new = true;
            match news {
                News::Found(found) => drop(self.found.insert(found.key, *found)),
                News::Left(left) => (self.left, self.is_read) = (left, self.is_read || left == 0),
            }
        }
        is_new
    }
    /// Who plays on this computer: the one who is in nearly all of its matches.
    pub fn own_nick(&self) -> Option<String> {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for found in self.found.values() {
            for player in found.card.players.iter().filter(|player| !player.ai) {
                *seen.entry(player.battle_tag.as_deref().unwrap_or(&player.nick)).or_default() += 1;
            }
        }
        let (nick, many) = seen.into_iter().filter(|(nick, _)| !nick.is_empty()).max_by_key(|(_, many)| *many)?;
        (many >= 3 && many * 10 >= self.found.len() * 6).then(|| nick.to_owned())
    }
}
fn files() -> Vec<PathBuf> {
    // for trials: another folder than the game's
    let Some(folder) = std::env::var_os("TANK_FIELD_REPLAYS") else { return hots_replay_card::files() };
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    all.filter(|path| path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("StormReplay"))).collect()
}
fn go(memory: &Path, asked: &Receiver<()>, tell: &Sender<News>, wake: &dyn Fn()) {
    let kept: Remembered = std::fs::read(memory).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).filter(|kept: &Remembered| kept.version == VERSION).unwrap_or_default();
    let mut known: HashMap<PathBuf, Read> = kept.all.into_iter().map(|read| (read.path.clone(), read)).collect();
    let mut told: std::collections::HashSet<PathBuf> = Default::default();
    loop {
        let now = SystemTime::now();
        let mut new = Vec::new();
        for path in files() {
            let Ok(about) = path.metadata() else { continue };
            let Ok(modified) = about.modified() else { continue };
            if now.duration_since(modified).is_ok_and(|age| age < YOUNG) {
                continue;
            }
            let (size, time) = (about.len(), modified.duration_since(UNIX_EPOCH).map_or(0, |at| at.as_secs()));
            match known.get(&path).filter(|read| (read.size, read.time) == (size, time)) {
                Some(read) => {
                    if let Some(card) = read.card.as_ref().filter(|_| told.insert(path.clone())) {
                        if !give(tell, &path, card) {
                            return;
                        }
                    }
                }
                None => new.push((time, size, path)),
            }
        }
        // the newest first: they are the ones that are waited for
        new.sort_by(|a, b| b.0.cmp(&a.0));
        let many = new.len();
        for (k, (time, size, path)) in new.into_iter().enumerate() {
            if tell.send(News::Left(many - k)).is_err() {
                return;
            }
            let card = hots_replay_card::card(&path).ok();
            if let Some(card) = &card {
                told.insert(path.clone());
                if !give(tell, &path, card) {
                    return;
                }
            }
            known.insert(path.clone(), Read { path, size, time, card });
            if k % 16 == 0 {
                wake();
            }
        }
        if many > 0 {
            let all = Remembered { version: VERSION, all: known.values().cloned().collect() };
            if let Ok(bytes) = serde_json::to_vec(&all) {
                let _ = super::base::write(memory, &bytes);
            }
        }
        if tell.send(News::Left(0)).is_err() {
            return;
        }
        wake();
        match asked.recv_timeout(AGAIN) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
fn give(tell: &Sender<News>, path: &Path, card: &Card) -> bool {
    let Some(key) = super::base::key_of(card) else { return true };
    tell.send(News::Found(Box::new(Found { path: path.to_owned(), key, card: Arc::new(card.clone()) }))).is_ok()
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
