//! Local replay list and metadata. The embedded engine opens the selected match.
use crate::replay_passport;
use hots_replay_card::Card;
use std::{path::Path, sync::{Arc, mpsc::{channel, Receiver}}};

#[derive(Clone, Debug)]
pub struct ReplayEntry {
    pub path: String,
    pub name: String,
    pub build: u32,
    pub loops: u32,
    /// The engine can only open replays of its own build.
    pub playable: bool,
    /// Who played and how it ended. It comes a little after the entry itself; none for a file that could not be read through.
    pub card: Option<Arc<Card>>,
}

enum Listed {
    Entry(ReplayEntry),
    /// Every file is in the list, the cards come now.
    All,
    /// Of the entry with this number.
    Card(usize, Arc<Card>),
    Failed(String),
}

/// The user's replays, newest first, read in the background.
pub struct ReplayList {
    pub entries: Vec<ReplayEntry>,
    source: Option<Receiver<Listed>>,
    /// Not all files are in the list yet.
    reading: bool,
    pub error: Option<String>,
}

impl ReplayList {
    pub fn read() -> Self {
        let (rows, source) = channel();
        std::thread::spawn(move || {
            let schema = match replay_passport::schema() {
                Ok(schema) => schema,
                Err(error) => {
                    let _ = rows.send(Listed::Failed(error));
                    return;
                }
            };
            let mut listed = Vec::new();
            for path in replay_passport::files() {
                let Ok(header) = replay_passport::header(&path, &schema) else {
                    continue; // not a replay or a torn file
                };
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let entry = ReplayEntry {
                    path: path.to_string_lossy().into_owned(),
                    build: header.build,
                    loops: header.game_loops,
                    playable: replay_passport::plays(header.build),
                    name,
                    card: None,
                };
                if rows.send(Listed::Entry(entry)).is_err() {
                    return;
                }
                listed.push(path);
            }
            if rows.send(Listed::All).is_err() {
                return;
            }
            for (number, path) in listed.iter().enumerate() {
                if let Ok(card) = hots_replay_card::card(path) {
                    if rows.send(Listed::Card(number, Arc::new(card))).is_err() {
                        return;
                    }
                }
            }
        });
        Self { entries: Vec::new(), source: Some(source), reading: true, error: None }
    }

    pub fn is_reading(&self) -> bool {
        self.reading
    }

    /// The card of a replay in the list.
    pub fn card(&self, path: &Path) -> Option<&Arc<Card>> {
        self.entries.iter().find(|entry| Path::new(&entry.path) == path).and_then(|entry| entry.card.as_ref())
    }

    pub fn poll(&mut self) {
        let Some(rows) = &self.source else {
            return;
        };
        loop {
            match rows.try_recv() {
                Ok(Listed::Entry(entry)) => self.entries.push(entry),
                Ok(Listed::All) => self.reading = false,
                Ok(Listed::Card(number, card)) => {
                    if let Some(entry) = self.entries.get_mut(number) {
                        crate::theme::letters_of_nicks(&card);
                        entry.card = Some(card);
                    }
                }
                Ok(Listed::Failed(error)) => self.error = Some(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.source = None;
                    self.reading = false;
                    return;
                }
            }
        }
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
