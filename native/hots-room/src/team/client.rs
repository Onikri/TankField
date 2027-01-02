//! A client's side of the teams: a thread of its own that stays connected as long as the program runs. Files go one after the other, everything else
//! between their parts.
use super::{desk::sum, wire::*};
use crate::{
    client::{config, dial},
    invite::Invite,
    server::{read_message, write_message},
    wire::{read, write},
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::mpsc as tide,
    time::{sleep, Instant},
};

/// What the program tells the thread.
#[derive(Clone, Debug)]
pub enum Say {
    Ask(Ask),
    Put { team: TeamId, key: Key, what: What, card: Vec<u8>, file: Arc<Vec<u8>> },
    Get { team: TeamId, key: Key, what: What },
}
/// What it hears.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Connected; this is what one is in.
    Here { you: AccountId, teams: Vec<Team> },
    /// Not connected (any more), and why; it is tried again.
    Lost(String),
    Team(Team),
    Out(TeamId),
    Matches { team: TeamId, matches: Vec<Match>, upto: u32, last: bool },
    /// A file has gone out, or not.
    Put { team: TeamId, key: Key, what: What, done: Result<(), No> },
    Got { team: TeamId, key: Key, what: What, file: Result<Vec<u8>, No> },
    /// Bytes of the file that is on its way.
    Moves { key: Key, done: u32, of: u32 },
    Ticket(String),
    Called(Call),
    Answered { call: u32, by: PersonId, yes: bool },
    /// This has been done, or refused.
    Done(Ask),
    No(Ask, No),
}
/// Gets the news on the connection's thread: it only passes them on.
pub type Hears = Box<dyn Fn(News) + Send>;
pub struct Client {
    say: tide::UnboundedSender<Say>,
}
impl Client {
    pub fn connect(server: Invite, token: Token, name: String, hears: Hears) -> Self {
        let (say, hear) = tide::unbounded_channel();
        std::thread::Builder::new()
            .name("teams".into())
            .spawn(move || match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime.block_on(stay(server, token, name, hear, &hears)),
                Err(error) => hears(News::Lost(error.to_string())),
            })
            .expect("a thread");
        Self { say }
    }
    /// The thread ends when the client is dropped.
    pub fn say(&self, what: Say) {
        let _ = self.say.send(what);
    }
}

enum End {
    Over,
    Lost(String),
}
/// The file that is on its way, and what of it is there.
struct Moving {
    say: Say,
    number: u32,
    /// Goes out: so many bytes have gone, None until the server wants it.
    sent: Option<usize>,
    got: Vec<u8>,
}
#[derive(Default)]
struct Work {
    files: VecDeque<Say>,
    now: Option<Moving>,
}
async fn stay(server: Invite, token: Token, mut name: String, mut hear: tide::UnboundedReceiver<Say>, hears: &Hears) {
    const LONGEST: Duration = Duration::from_secs(30);
    let config = match config(&server.print, ALPN) {
        Ok(config) => config,
        Err(error) => return hears(News::Lost(error)),
    };
    let (mut work, mut wait) = (Work::default(), Duration::from_secs(1));
    loop {
        let begun = Instant::now();
        match once(&server, &config, &token, &mut name, &mut hear, hears, &mut work).await {
            End::Over => return,
            End::Lost(why) => hears(News::Lost(why)),
        }
        // the file that was on its way goes again from its beginning
        if let Some(moving) = work.now.take() {
            work.files.push_front(moving.say);
        }
        if begun.elapsed() > LONGEST {
            wait = Duration::from_secs(1);
        }
        if hear.is_closed() {
            return;
        }
        sleep(wait).await;
        wait = (wait * 2).min(LONGEST);
    }
}
async fn once(server: &Invite, config: &quinn::ClientConfig, token: &Token, name: &mut String, hear: &mut tide::UnboundedReceiver<Say>, hears: &Hears, work: &mut Work) -> End {
    const SILENT: &str = "Сервер команд не отвечает";
    let (_endpoint, connection) = match dial(server, config).await {
        Ok(found) => found,
        // TLS says that the server has never heard of this protocol
        Err(Some(why)) if why.contains("protocol") => return End::Lost("Сервер старый и ещё не знает команд: его надо обновить".into()),
        Err(_) => return End::Lost(SILENT.into()),
    };
    let Ok((mut send, mut receive)) = connection.open_bi().await else { return End::Lost(SILENT.into()) };
    let hello = Ask::Hello { protocol: PROTOCOL, token: *token, name: name.clone() };
    if write_message(&mut send, &write(&Asked { number: 0, ask: hello })).await.is_none() {
        return End::Lost(SILENT.into());
    }
    let (put, mut messages) = tide::channel::<Vec<u8>>(64);
    let reader = tokio::spawn(async move {
        while let Some(bytes) = read_message(&mut receive).await {
            if put.send(bytes).await.is_err() {
                break;
            }
        }
    });
    let mut number = 0;
    let mut waits: HashMap<u32, Ask> = HashMap::new();
    let mut is_in = false;
    let end = loop {
        // the next file sets out
        if is_in && work.now.is_none() {
            if let Some(say) = work.files.pop_front() {
                number += 1;
                let ask = match &say {
                    Say::Put { team, key, what, card, file } => Ask::Put { team: *team, key: *key, what: *what, card: card.clone(), size: file.len() as u32, sum: sum(file) },
                    Say::Get { team, key, what } => Ask::Get { team: *team, key: *key, what: *what },
                    Say::Ask(_) => continue,
                };
                work.now = Some(Moving { say, number, sent: None, got: Vec::new() });
                if write_message(&mut send, &write(&Asked { number, ask })).await.is_none() {
                    break End::Lost(SILENT.into());
                }
            }
        }
        let goes = work.now.as_ref().is_some_and(|moving| moving.sent.is_some());
        tokio::select! {
            message = messages.recv() => {
                let Some(message) = message else { break End::Lost("Связь с сервером команд потеряна".into()) };
                let Some(tell) = read::<Tell>(&message) else { break End::Lost("Ответ сервера команд не понят: обновите программу".into()) };
                match tell {
                    Tell::Welcome { you, teams } => {
                        is_in = true;
                        hears(News::Here { you, teams });
                    }
                    Tell::No { to: 0, no } => break End::Lost(words(no).into()),
                    Tell::Team(team) => hears(News::Team(team)),
                    Tell::Out(team) => hears(News::Out(team)),
                    Tell::Matches { to, team, matches, upto, last } => {
                        if last { waits.remove(&to); }
                        hears(News::Matches { team, matches, upto, last });
                    }
                    Tell::Called(call) => hears(News::Called(call)),
                    Tell::Answered { call, by, yes } => hears(News::Answered { call, by, yes }),
                    Tell::Ticket { to, pass } => {
                        waits.remove(&to);
                        hears(News::Ticket(pass));
                    }
                    Tell::Want(to) => if let Some(moving) = work.now.as_mut().filter(|moving| moving.number == to) { moving.sent = Some(0) },
                    Tell::Bytes { to, part, last } => if let Some(moving) = work.now.as_mut().filter(|moving| moving.number == to) {
                        moving.got.extend(part);
                        if moving.got.len() > LONGEST_REPLAY.max(LONGEST_REPORT) as usize { break End::Lost("Ответ сервера команд не понят: обновите программу".into()) }
                        if last {
                            if let Some(Moving { say: Say::Get { team, key, what }, got, .. }) = work.now.take() { hears(News::Got { team, key, what, file: Ok(got) }) }
                        }
                    },
                    Tell::Done(to) | Tell::No { to, .. } => {
                        let no = if let Tell::No { no, .. } = tell { Some(no) } else { None };
                        if work.now.as_ref().is_some_and(|moving| moving.number == to) {
                            match (work.now.take().map(|moving| moving.say), no) {
                                (Some(Say::Put { team, key, what, .. }), no) => hears(News::Put { team, key, what, done: no.map_or(Ok(()), Err) }),
                                (Some(Say::Get { team, key, what }), Some(no)) => hears(News::Got { team, key, what, file: Err(no) }),
                                _ => {}
                            }
                        } else if let Some(ask) = waits.remove(&to) {
                            hears(no.map_or(News::Done(ask.clone()), |no| News::No(ask, no)));
                        }
                    }
                }
            }
            say = hear.recv(), if is_in => match say {
                None => {
                    let _ = send.finish();
                    connection.close(0u32.into(), b"");
                    break End::Over;
                }
                Some(Say::Ask(ask)) => {
                    if let Ask::Name(new) = &ask { name.clone_from(new) }
                    number += 1;
                    waits.insert(number, ask.clone());
                    if write_message(&mut send, &write(&Asked { number, ask })).await.is_none() { break End::Lost(SILENT.into()) }
                }
                Some(file) => work.files.push_back(file),
            },
            () = std::future::ready(()), if goes => {
                let Some(Moving { say: Say::Put { key, file, .. }, sent: Some(sent), .. }) = work.now.as_mut() else { continue };
                let part = file[*sent..file.len().min(*sent + PART)].to_vec();
                *sent += part.len();
                let last = *sent >= file.len();
                hears(News::Moves { key: *key, done: *sent as u32, of: file.len() as u32 });
                number += 1;
                let bytes = write(&Asked { number, ask: Ask::Bytes { part, last } });
                if last {
                    if let Some(moving) = work.now.as_mut() { moving.sent = None }
                }
                if write_message(&mut send, &bytes).await.is_none() { break End::Lost(SILENT.into()) }
            }
        }
    };
    reader.abort();
    end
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
