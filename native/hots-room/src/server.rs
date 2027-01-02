//! The server: QUIC connections, and one task for every room, which alone owns it.
use crate::{
    invite,
    room::{pack, Room, To, LOOPS_BEFORE},
    team::{self, server::Office},
    wire::*,
};
use quinn::{Connection, Endpoint, RecvStream, SendStream};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{timeout, Instant, MissedTickBehavior},
};

const SHAKE: Duration = Duration::from_secs(10);
const TURN: Duration = Duration::from_micros(1_000_000 / LOOPS as u64);
/// A room nobody is in any more stays so long.
const LEFT_ALONE: u32 = 10 * 60 * LOOPS;
const OF_ONE_ADDRESS: usize = 24;
/// Messages that wait for a slow client; behind that he is let go.
const QUEUE: usize = 1024;

#[derive(Clone, Debug)]
pub struct Rules {
    pub rooms: usize,
    pub connections: usize,
    /// What a client has to know to open a room; empty: nothing.
    pub pass: String,
    /// Teams live here too, in the folder these rules name.
    pub teams: Option<team::desk::Rules>,
}
impl Default for Rules {
    fn default() -> Self {
        Self { rooms: 100, connections: 1000, pass: String::new(), teams: None }
    }
}
/// The certificate and its key.
#[derive(Clone)]
pub struct Identity {
    certificate: Vec<u8>,
    key: Vec<u8>,
}
impl Identity {
    pub fn new() -> Self {
        let made = rcgen::generate_simple_self_signed(vec!["hots-room".to_owned()]).expect("a certificate");
        Self { certificate: made.cert.der().to_vec(), key: made.key_pair.serialize_der() }
    }
    /// The one of the folder, made at the first start: invitations go on being good after a restart.
    pub fn of(folder: &Path) -> std::io::Result<Self> {
        let (certificate, key) = (folder.join("room.cer"), folder.join("room.key"));
        if let (Ok(certificate), Ok(key)) = (std::fs::read(&certificate), std::fs::read(&key)) {
            return Ok(Self { certificate, key });
        }
        let new = Self::new();
        std::fs::create_dir_all(folder)?;
        std::fs::write(certificate, &new.certificate)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        std::io::Write::write_all(&mut options.open(key)?, &new.key)?;
        Ok(new)
    }
    pub fn fingerprint(&self) -> String {
        invite::fingerprint(&self.certificate)
    }
}
impl Default for Identity {
    fn default() -> Self {
        Self::new()
    }
}

enum Event {
    Enter { name: String, engine: u64, door: Door, link: Link, answer: oneshot::Sender<Result<MemberId, No>> },
    Ask(MemberId, u64, Ask),
    Up(MemberId, u64, Up),
    Gone(MemberId, u64),
}
/// A member's connection as the room sees it. `number` tells it from an older one of the same member.
struct Link {
    number: u64,
    connection: Connection,
    stream: mpsc::Sender<Arc<Vec<u8>>>,
}
impl Link {
    fn say(&self, bytes: Arc<Vec<u8>>) {
        if self.stream.try_send(bytes).is_err() {
            self.connection.close(1u32.into(), b"too slow");
        }
    }
}
#[derive(Default)]
struct Hall {
    rooms: HashMap<String, mpsc::Sender<Event>>,
    addresses: HashMap<IpAddr, usize>,
    connections: usize,
    number: u64,
}
type Shared = Arc<(Mutex<Hall>, Rules, Option<Arc<Office>>)>;
fn hall(shared: &Shared) -> std::sync::MutexGuard<'_, Hall> {
    shared.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// Listens until the endpoint is closed. To be called inside a tokio runtime.
pub fn listen(at: SocketAddr, identity: Identity, rules: Rules) -> Result<Endpoint, Box<dyn std::error::Error + Send + Sync>> {
    let certificate = rustls::pki_types::CertificateDer::from(identity.certificate);
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(identity.key);
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(provider())).with_protocol_versions(&[&rustls::version::TLS13])?.with_no_client_auth().with_single_cert(vec![certificate], key.into())?;
    let office = rules.teams.clone().map(Office::open).transpose()?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    if office.is_some() {
        tls.alpn_protocols.push(team::wire::ALPN.to_vec());
    }
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(quinn::crypto::rustls::QuicServerConfig::try_from(tls)?));
    config.transport_config(Arc::new(transport()));
    let endpoint = Endpoint::server(config, at)?;
    let shared: Shared = Arc::new((Mutex::new(Hall::default()), rules, office));
    let door = endpoint.clone();
    tokio::spawn(async move {
        while let Some(incoming) = door.accept().await {
            // an address that has not been proven gets nothing but the question for a proof
            if !incoming.remote_address_validated() {
                let _ = incoming.retry();
                continue;
            }
            let address = incoming.remote_address().ip();
            {
                let mut hall = hall(&shared);
                let of_one = hall.addresses.get(&address).copied().unwrap_or(0);
                if hall.connections >= shared.1.connections || of_one >= OF_ONE_ADDRESS {
                    drop(hall);
                    incoming.refuse();
                    continue;
                }
                hall.connections += 1;
                *hall.addresses.entry(address).or_default() += 1;
            }
            let shared = shared.clone();
            tokio::spawn(async move {
                let _ = visitor(&shared, incoming).await;
                let mut hall = hall(&shared);
                hall.connections -= 1;
                if let Some(n) = hall.addresses.get_mut(&address) {
                    *n -= 1;
                    if *n == 0 {
                        hall.addresses.remove(&address);
                    }
                }
            });
        }
    });
    Ok(endpoint)
}
/// `ring` needs no assembler and no C of its own on any of the systems; what it lacks (an exchange of keys safe from quantum computers) a sandbox does not need.
#[allow(deprecated)]
pub(crate) fn provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}
pub(crate) const ALPN: &[u8] = b"hots-room/1";
pub(crate) fn transport() -> quinn::TransportConfig {
    let mut t = quinn::TransportConfig::default();
    t.max_idle_timeout(Some(Duration::from_secs(8).try_into().expect("a short time")));
    t.keep_alive_interval(Some(Duration::from_secs(2)));
    t.max_concurrent_bidi_streams(1u32.into());
    t.max_concurrent_uni_streams(0u32.into());
    t.datagram_receive_buffer_size(Some(1 << 18));
    t.datagram_send_buffer_size(1 << 18);
    t
}
pub(crate) async fn read_message(stream: &mut RecvStream) -> Option<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).await.ok()?;
    let length = u32::from_le_bytes(length) as usize;
    if length > LONGEST_MESSAGE {
        return None;
    }
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes).await.ok()?;
    Some(bytes)
}
pub(crate) async fn write_message(stream: &mut SendStream, bytes: &[u8]) -> Option<()> {
    stream.write_all(&(bytes.len() as u32).to_le_bytes()).await.ok()?;
    stream.write_all(bytes).await.ok()
}

async fn visitor(shared: &Shared, incoming: quinn::Incoming) -> Option<()> {
    let connection = timeout(SHAKE, incoming).await.ok()?.ok()?;
    let spoken = connection.handshake_data().and_then(|data| data.downcast::<quinn::crypto::rustls::HandshakeData>().ok()).and_then(|data| data.protocol);
    if spoken.as_deref() == Some(team::wire::ALPN) {
        let number = {
            let mut hall = hall(shared);
            hall.number += 1;
            hall.number
        };
        return team::server::visitor(shared.2.clone()?, connection, number).await;
    }
    let (mut send, mut receive) = timeout(SHAKE, connection.accept_bi()).await.ok()?.ok()?;
    let hello = timeout(SHAKE, read_message(&mut receive)).await.ok()??;
    let refused = |no: No| write(&Tell::No(no));
    let Some(Ask::Hello { protocol, engine, name, door }) = hello.get(..4096.min(hello.len())).and_then(read) else {
        // an older client writes its first message in another way: the number of the protocol says so
        let _ = write_message(&mut send, &refused(No::OtherProtocol)).await;
        let _ = send.finish();
        let _ = timeout(SHAKE, send.stopped()).await;
        return None;
    };
    let (stream, mut queue) = mpsc::channel::<Arc<Vec<u8>>>(QUEUE);
    let number = {
        let mut hall = hall(shared);
        hall.number += 1;
        hall.number
    };
    let entered = async {
        if !(PROTOCOL..=OWN_MAPS).contains(&protocol) {
            return Err(No::OtherProtocol);
        }
        let room = match &door {
            Door::Make { mode, start, pass, loops } | Door::MakeOwn { mode, start, pass, loops, .. } => {
                let land = if let Door::MakeOwn { land, .. } = &door { *land } else { 0 };
                if !shared.1.pass.is_empty() && ring::digest::digest(&ring::digest::SHA256, pass.as_bytes()).as_ref() != ring::digest::digest(&ring::digest::SHA256, shared.1.pass.as_bytes()).as_ref() {
                    // or the word somebody of a team has got for one room
                    let is_ticket = match &shared.2 {
                        Some(office) => office.takes(pass.clone()).await,
                        None => false,
                    };
                    if !is_ticket {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        return Err(No::NotAllowed);
                    }
                }
                // the longest one is a ground of the editor's with all the sets of data there are: some 150 letters
                if start.map.len() > 200 || !start.map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                    return Err(No::NotAllowed);
                }
                if *loops > LOOPS_BEFORE || land > LONGEST_LAND {
                    return Err(No::TooMuch);
                }
                open_room(shared, *mode, start.clone(), engine, *loops, land)?
            }
            Door::Join { code } | Door::Back { code, .. } => {
                let found = hall(shared).rooms.get(code).cloned();
                match found {
                    Some(room) => room,
                    None => {
                        tokio::time::sleep(Duration::from_secs(1)).await; // who guesses, guesses slowly
                        return Err(No::NoSuchRoom);
                    }
                }
            }
        };
        let (answer, told) = oneshot::channel();
        let link = Link { number, connection: connection.clone(), stream: stream.clone() };
        room.send(Event::Enter { name, engine, door, link, answer }).await.map_err(|_| No::NoSuchRoom)?;
        Ok((told.await.map_err(|_| No::NoSuchRoom)??, room))
    }
    .await;
    let (me, room) = match entered {
        Ok(entered) => entered,
        Err(no) => {
            let _ = write_message(&mut send, &refused(no)).await;
            let _ = send.finish();
            let _ = timeout(SHAKE, send.stopped()).await;
            return None;
        }
    };
    drop(stream);
    let mut writer = tokio::spawn(async move {
        while let Some(bytes) = queue.recv().await {
            if write_message(&mut send, &bytes).await.is_none() {
                return;
            }
        }
        // the room has let him go: what was said last still arrives
        let _ = send.finish();
        let _ = send.stopped().await;
    });
    // the reading of a message must not be broken off half way by a datagram: it goes by itself
    let asks = async {
        while let Some(ask) = read_message(&mut receive).await.as_deref().and_then(read::<Ask>) {
            if room.send(Event::Ask(me, number, ask)).await.is_err() {
                break;
            }
        }
    };
    let ups = async {
        while let Ok(bytes) = connection.read_datagram().await {
            let Some(up) = read::<Up>(&bytes) else { continue };
            // a full room does not keep the connection waiting: datagrams may be lost
            if let Err(mpsc::error::TrySendError::Closed(_)) = room.try_send(Event::Up(me, number, up)) {
                break;
            }
        }
    };
    tokio::select! { _ = asks => {}, _ = ups => {} }
    let _ = room.send(Event::Gone(me, number)).await;
    drop(room);
    if timeout(Duration::from_secs(2), &mut writer).await.is_err() {
        writer.abort();
    }
    connection.close(0u32.into(), b"");
    Some(())
}

fn open_room(shared: &Shared, mode: Mode, start: Start, engine: u64, loops: u32, land: u32) -> Result<mpsc::Sender<Event>, No> {
    let (to, events) = mpsc::channel(4096);
    let code = {
        let mut hall = hall(shared);
        if hall.rooms.len() >= shared.1.rooms {
            return Err(No::Full);
        }
        let code = std::iter::repeat_with(invite::new_code).find(|code| !hall.rooms.contains_key(code)).expect("a free code");
        hall.rooms.insert(code.clone(), to.clone());
        code
    };
    let room = Room::new(code.clone(), mode, start, engine, loops);
    let room = if land > 0 { room.on_own_land(land) } else { room };
    tokio::spawn(life(shared.clone(), room, code, events, to.downgrade()));
    Ok(to)
}
async fn life(shared: Shared, mut room: Room, mut code: String, mut events: mpsc::Receiver<Event>, me: mpsc::WeakSender<Event>) {
    let mut links: HashMap<MemberId, Link> = HashMap::new();
    // turns by the clock, not by when the last one was done; the rooms' turns do not fall together, for they begin at different times
    let mut clock = tokio::time::interval_at(Instant::now() + TURN, TURN);
    clock.set_missed_tick_behavior(MissedTickBehavior::Burst);
    loop {
        tokio::select! {
            biased;
            _ = clock.tick() => {
                let closed = room.turn();
                for (id, link) in &links {
                    let (epoch, taken, frames) = (room.epoch(), room.taken(*id), room.frames());
                    let Some(budget) = link.connection.max_datagram_size() else { continue };
                    let bytes = if closed { pack(epoch, taken, &frames[frames.len().saturating_sub(8)..], budget) } else { Some(write(&Down::Taken { epoch, taken, frames: frames.len() as u32 })) };
                    match bytes {
                        Some(bytes) => { let _ = link.connection.send_datagram(bytes.into()); }
                        None => {
                            // too long for a datagram: by the stream, and what has been taken for itself
                            link.say(Arc::new(write(&Tell::Frames { epoch, frames: frames.last().cloned().into_iter().collect() })));
                            let _ = link.connection.send_datagram(write(&Down::Taken { epoch, taken, frames: frames.len() as u32 }).into());
                        }
                    }
                }
                if room.empty_for() > LEFT_ALONE {
                    break;
                }
            }
            event = events.recv() => match event {
                None => break,
                Some(Event::Enter { name, engine, door, link, answer }) => {
                    let entered = match door {
                        Door::Back { key, epoch, from, .. } => room.back(key, engine, epoch, from),
                        _ => room.enter(&name, engine, invite::random()),
                    };
                    if let Ok(id) = entered {
                        if let Some(old) = links.insert(id, link) {
                            old.connection.close(0u32.into(), b"another connection");
                        }
                    }
                    let _ = answer.send(entered);
                }
                Some(Event::Ask(id, number, ask)) if links.get(&id).is_some_and(|l| l.number == number) => {
                    if ask == Ask::NewCode && room.is_coach(id) {
                        let mut hall = hall(&shared);
                        if let Some(me) = me.upgrade() {
                            let new = std::iter::repeat_with(invite::new_code).find(|code| !hall.rooms.contains_key(code)).expect("a free code");
                            hall.rooms.remove(&code);
                            hall.rooms.insert(new.clone(), me);
                            code = new.clone();
                            room.set_code(new);
                        }
                    }
                    room.ask(id, ask);
                }
                Some(Event::Up(id, number, up)) if links.get(&id).is_some_and(|l| l.number == number) => match up {
                    Up::Actions { epoch, first, actions } => room.actions(id, epoch, first, actions),
                    Up::Look(look) => {
                        let bytes = write(&Down::Look { of: id, look });
                        for (_, link) in links.iter().filter(|l| *l.0 != id) {
                            let _ = link.connection.send_datagram(bytes.clone().into());
                        }
                    }
                },
                Some(Event::Gone(id, number)) if links.get(&id).is_some_and(|l| l.number == number) => {
                    links.remove(&id);
                    room.gone(id);
                }
                Some(_) => {} // of a connection that has been replaced
            }
        }
        for out in room.out.drain(..) {
            let bytes = Arc::new(write(&out.1));
            for (id, link) in &links {
                if match out.0 { To::All => true, To::One(one) => one == *id, To::Others(one) => one != *id } {
                    link.say(bytes.clone());
                }
            }
        }
        if room.is_over() {
            break;
        }
    }
    hall(&shared).rooms.remove(&code);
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
