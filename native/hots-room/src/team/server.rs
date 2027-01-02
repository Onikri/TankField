//! The connections of the teams' side. What a question does stands in `desk`; its files are written on threads that may wait, never on those that
//! turn the rooms.
use super::{
    desk::{sum, Desk, Reply, Rules, To},
    wire::*,
};
use crate::{
    server::{read_message, write_message},
    wire::{read, write},
};
use quinn::Connection;
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::{
    sync::{mpsc, Semaphore},
    time::timeout,
};

const SHAKE: Duration = Duration::from_secs(10);
/// Messages that wait for a slow client; behind that he is let go.
const QUEUE: usize = 128;
/// Files that are read for clients at the same time.
const READS: usize = 8;

type Out = mpsc::Sender<Arc<Vec<u8>>>;
struct Inside {
    desk: Desk,
    links: HashMap<AccountId, Vec<(u64, Out, Connection)>>,
}
pub struct Office {
    inside: Mutex<Inside>,
    reads: Semaphore,
}
impl Office {
    pub fn open(rules: Rules) -> std::io::Result<Arc<Self>> {
        let desk = Desk::open(rules)?;
        desk.sweep()?;
        Ok(Arc::new(Self { inside: Mutex::new(Inside { desk, links: HashMap::new() }), reads: Semaphore::new(READS) }))
    }
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Something is done at the desk; the others hear of it before anybody else gets there, so nobody is told an older state after a newer one.
    /// What is for the one who asked is given back.
    async fn at_the_desk<T: Send + 'static>(self: &Arc<Self>, what: impl FnOnce(&mut Inside) -> T + Send + 'static) -> Option<(T, Vec<Tell>)> {
        let office = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut inside = office.lock();
            let done = what(&mut inside);
            let mut own = Vec::new();
            for (to, tell) in std::mem::take(&mut inside.desk.out) {
                match to {
                    To::Asker => own.push(tell),
                    To::Account(who) => {
                        let bytes = Arc::new(write(&tell));
                        for (_, out, connection) in inside.links.get(&who).into_iter().flatten() {
                            if out.try_send(bytes.clone()).is_err() {
                                connection.close(1u32.into(), b"too slow");
                            }
                        }
                    }
                }
            }
            (done, own)
        })
        .await
        .ok()
    }
    /// Whether this word opens a room.
    pub async fn takes(self: &Arc<Self>, ticket: String) -> bool {
        self.at_the_desk(move |inside| inside.desk.takes(&ticket)).await.is_some_and(|(yes, _)| yes)
    }
}

/// A file on its way here.
struct Coming {
    number: u32,
    team: TeamId,
    key: Key,
    what: What,
    card: Vec<u8>,
    size: u32,
    sum: [u8; 32],
    got: u32,
    digest: ring::digest::Context,
    first: Vec<u8>,
    file: std::fs::File,
    path: PathBuf,
}
impl Coming {
    /// None: more is to come.
    fn take(mut self, part: &[u8], last: bool) -> Result<Result<Self, Self>, No> {
        self.got = self.got.saturating_add(part.len() as u32);
        if self.got > self.size {
            return self.fails(No::Broken);
        }
        self.digest.update(part);
        self.first.extend(part.iter().take(REPLAY.len().saturating_sub(self.first.len())));
        if self.file.write_all(part).is_err() {
            return self.fails(No::Failed);
        }
        if !last {
            return Ok(Err(self));
        }
        let is_right = self.got == self.size && self.digest.clone().finish().as_ref() == self.sum;
        if !is_right || self.what == What::Replay && self.first != REPLAY {
            return self.fails(No::Broken);
        }
        if self.file.sync_all().is_err() {
            return self.fails(No::Failed);
        }
        Ok(Ok(self))
    }
    fn fails<T>(self, no: No) -> Result<T, No> {
        drop(self.file);
        let _ = std::fs::remove_file(&self.path);
        Err(no)
    }
}

/// One connection from its beginning to its end. `link`: its number.
pub async fn visitor(office: Arc<Office>, connection: Connection, link: u64) -> Option<()> {
    let (mut send, mut receive) = timeout(SHAKE, connection.accept_bi()).await.ok()?.ok()?;
    let hello = timeout(SHAKE, read_message(&mut receive)).await.ok()??;
    let (out, mut queue) = mpsc::channel::<Arc<Vec<u8>>>(QUEUE);
    let mut writer = tokio::spawn(async move {
        while let Some(bytes) = queue.recv().await {
            if write_message(&mut send, &bytes).await.is_none() {
                return;
            }
        }
        let _ = send.finish();
        let _ = send.stopped().await;
    });
    let me = enter(&office, &connection, link, &out, &hello).await;
    if let Some(me) = me {
        talk(&office, &out, &mut receive, me, link).await;
        office
            .at_the_desk(move |inside| {
                if let Some(links) = inside.links.get_mut(&me) {
                    links.retain(|one| one.0 != link);
                    if links.is_empty() {
                        inside.links.remove(&me);
                    }
                }
                inside.desk.gone(me);
            })
            .await;
    }
    drop(out);
    if timeout(Duration::from_secs(2), &mut writer).await.is_err() {
        writer.abort();
    }
    connection.close(0u32.into(), b"");
    Some(())
}
async fn enter(office: &Arc<Office>, connection: &Connection, link: u64, out: &Out, hello: &[u8]) -> Option<AccountId> {
    let asked = read::<Asked>(hello);
    let entered = match asked {
        Some(Asked { ask: Ask::Hello { protocol, token, name }, .. }) => {
            let (out, connection) = (out.clone(), connection.clone());
            office
                .at_the_desk(move |inside| {
                    let me = inside.desk.enter(protocol, &token, &name)?;
                    inside.links.entry(me).or_default().push((link, out, connection));
                    Ok(me)
                })
                .await?
        }
        _ => (Err(No::OtherProtocol), Vec::new()),
    };
    for tell in entered.1 {
        out.send(Arc::new(write(&tell))).await.ok()?;
    }
    match entered.0 {
        Ok(me) => Some(me),
        Err(no) => {
            let _ = out.send(Arc::new(write(&Tell::No { to: 0, no }))).await;
            None
        }
    }
}
async fn talk(office: &Arc<Office>, out: &Out, receive: &mut quinn::RecvStream, me: AccountId, link: u64) {
    let mut coming: Option<Coming> = None;
    while let Some(Asked { number, ask }) = read_message(receive).await.as_deref().and_then(read::<Asked>) {
        let answer = match ask {
            Ask::Bytes { part, last } => {
                // of a file that was refused on its way: nobody waits for the rest of it
                let Some(file) = coming.take() else { continue };
                let number = file.number;
                let Ok(taken) = tokio::task::spawn_blocking(move || file.take(&part, last)).await else { break };
                match taken {
                    Ok(Err(more)) => {
                        coming = Some(more);
                        continue;
                    }
                    Ok(Ok(whole)) => {
                        let done = office
                            .at_the_desk(move |inside| {
                                let Coming { team, key, what, card, size, path, file, .. } = whole;
                                drop(file);
                                let done = inside.desk.put(me, team, &key, what, card, size, &path);
                                if done.is_err() {
                                    let _ = std::fs::remove_file(&path);
                                }
                                done
                            })
                            .await;
                        match done {
                            Some((Ok(()), _)) => Tell::Done(number),
                            Some((Err(no), _)) => Tell::No { to: number, no },
                            None => break,
                        }
                    }
                    Err(no) => Tell::No { to: number, no },
                }
            }
            ask => {
                let put = if let Ask::Put { team, key, what, card, size, sum } = &ask { Some((*team, *key, *what, card.clone(), *size, *sum)) } else { None };
                let guess = matches!(ask, Ask::Join { .. } | Ask::Make { .. });
                let Some((reply, own)) = office
                    .at_the_desk(move |inside| {
                        let path = inside.desk.gathering(link);
                        inside.desk.ask(me, number, ask).map(|reply| (reply, path))
                    })
                    .await
                else {
                    break;
                };
                for tell in own {
                    if out.send(Arc::new(write(&tell))).await.is_err() {
                        return;
                    }
                }
                match reply {
                    Ok((Reply::Done, _)) => Tell::Done(number),
                    Ok((Reply::Ticket(pass), _)) => Tell::Ticket { to: number, pass },
                    Ok((Reply::File(path), _)) => {
                        if let Err(no) = give(office, out, number, path).await {
                            Tell::No { to: number, no }
                        } else {
                            continue;
                        }
                    }
                    Ok((Reply::Want, path)) => match (put, std::fs::File::create(&path)) {
                        (Some((team, key, what, card, size, sum)), Ok(file)) => {
                            coming = Some(Coming { number, team, key, what, card, size, sum, got: 0, digest: ring::digest::Context::new(&ring::digest::SHA256), first: Vec::new(), file, path });
                            Tell::Want(number)
                        }
                        _ => Tell::No { to: number, no: No::Failed },
                    },
                    Err(no) => {
                        if guess && matches!(no, No::NoSuchTeam | No::Pass) {
                            tokio::time::sleep(Duration::from_secs(1)).await; // who guesses, guesses slowly
                        }
                        Tell::No { to: number, no }
                    }
                }
            }
        };
        if out.send(Arc::new(write(&answer))).await.is_err() {
            break;
        }
    }
    if let Some(file) = coming {
        let _ = file.fails::<()>(No::Broken);
    }
}
/// A file goes out in parts, as fast as the client takes them.
async fn give(office: &Arc<Office>, out: &Out, number: u32, path: PathBuf) -> Result<(), No> {
    let _turn = office.reads.acquire().await.map_err(|_| No::Failed)?;
    let out = out.clone();
    let read = tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::open(&path).map_err(|_| No::NoSuchMatch)?;
        let mut left = file.metadata().map_err(|_| No::Failed)?.len();
        while left > 0 {
            let mut part = vec![0; PART.min(left as usize)];
            file.read_exact(&mut part).map_err(|_| No::Failed)?;
            left -= part.len() as u64;
            if out.blocking_send(Arc::new(write(&Tell::Bytes { to: number, part, last: left == 0 }))).is_err() {
                break; // he has gone
            }
        }
        Ok(())
    });
    read.await.map_err(|_| No::Failed)?
}
/// The sum a client announces a file by.
pub fn sum_of(bytes: &[u8]) -> [u8; 32] {
    sum(bytes)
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
