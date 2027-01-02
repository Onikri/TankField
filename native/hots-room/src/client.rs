//! A client's side: a thread of its own with the connection. The program gives it actions and takes news, both without waiting.
use crate::{
    invite::{fingerprint, Invite},
    server::{provider, read_message, transport, write_message, ALPN},
    wire::{Tell as Told, *},
};
use std::{
    collections::{BTreeMap, VecDeque},
    net::{SocketAddr, ToSocketAddrs},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::mpsc as tide,
    time::{interval, timeout, Instant},
};

/// What the program tells the thread.
#[derive(Clone, Debug)]
pub enum Say {
    Act(Done),
    Ask(Ask),
    Look(Look),
    Leave,
}
/// What it hears.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// In the room, under this number.
    In(MemberId),
    /// Also when a new round begins: its frames come after it, from 0 on.
    Room(Room),
    /// The next frames, without a gap.
    Frames { epoch: u32, frames: Vec<Frame> },
    Look(MemberId, Look),
    Board(Board),
    /// The room is on a map of the coach's own, of so many bytes; and that map.
    LandComes(u32),
    Land(Vec<u8>),
    No(No),
    /// The connection is lost and is made again.
    Lost,
    /// Milliseconds to the server and back.
    Way(u32),
    /// It is over; why.
    Ended(String),
}
/// Gets the news on the connection's thread: it only passes them on.
pub type Tell = Box<dyn Fn(News) + Send>;
pub struct Client {
    say: tide::UnboundedSender<Say>,
}
impl Client {
    pub fn connect(invite: Invite, engine: u64, name: String, door: Door, tell: Tell) -> Self {
        let (say, hear) = tide::unbounded_channel();
        std::thread::Builder::new()
            .name("room".into())
            .spawn(move || {
                let end = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    Ok(runtime) => runtime.block_on(stay(invite, engine, name, door, hear, &tell)),
                    Err(error) => error.to_string(),
                };
                tell(News::Ended(end));
            })
            .expect("a thread");
        Self { say }
    }
    pub fn say(&self, what: Say) {
        let _ = self.say.send(what);
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.say(Say::Leave);
    }
}

/// The certificate is the one the invitation names, whoever has signed it.
#[derive(Debug)]
struct Named(String, rustls::crypto::CryptoProvider);
impl rustls::client::danger::ServerCertVerifier for Named {
    fn verify_server_cert(&self, certificate: &rustls::pki_types::CertificateDer<'_>, _: &[rustls::pki_types::CertificateDer<'_>], _: &rustls::pki_types::ServerName<'_>, _: &[u8], _: rustls::pki_types::UnixTime) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        if fingerprint(certificate) == self.0 {
            Ok(rustls::client::danger::ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure))
        }
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.3 only".into()))
    }
    fn verify_tls13_signature(&self, message: &[u8], certificate: &rustls::pki_types::CertificateDer<'_>, signed: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, certificate, signed, &self.1.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.1.signature_verification_algorithms.supported_schemes()
    }
}
pub(crate) fn config(print: &str, alpn: &[u8]) -> Result<quinn::ClientConfig, String> {
    let provider = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider.clone()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Named(print.to_owned(), provider)))
        .with_no_client_auth();
    tls.alpn_protocols = vec![alpn.to_vec()];
    let mut config = quinn::ClientConfig::new(Arc::new(quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|e| e.to_string())?));
    config.transport_config(Arc::new(transport()));
    Ok(config)
}

/// The round as far as it has come. Frames go on to the program one after the other, however they come.
#[derive(Default)]
struct Round {
    epoch: u32,
    next: u32,
    early: BTreeMap<u32, Frame>,
}
impl Round {
    const EARLY: u32 = 4096;
    fn take(&mut self, epoch: u32, frames: Vec<Frame>) -> Vec<Frame> {
        if epoch != self.epoch {
            return Vec::new();
        }
        for frame in frames {
            if frame.at >= self.next && frame.at - self.next < Self::EARLY {
                self.early.entry(frame.at).or_insert(frame);
            }
        }
        let mut row = Vec::new();
        while let Some(frame) = self.early.remove(&self.next) {
            self.next += 1;
            row.push(frame);
        }
        row
    }
}
/// What was done and is not yet known to have come.
#[derive(Default)]
struct Outbox {
    first: u32,
    waiting: VecDeque<Done>,
}
impl Outbox {
    fn taken(&mut self, upto: u32) {
        while self.first < upto && self.waiting.pop_front().is_some() {
            self.first += 1;
        }
    }
    fn datagram(&self, epoch: u32, budget: usize) -> Option<Vec<u8>> {
        let (mut bytes, mut n) = (16, 0);
        for done in &self.waiting {
            bytes += write(done).len();
            if bytes > budget {
                break;
            }
            n += 1;
        }
        (n > 0).then(|| write(&Up::Actions { epoch, first: self.first, actions: self.waiting.iter().take(n).cloned().collect() }))
    }
}

enum End {
    /// The program has gone, or the server will not have him.
    Over(String),
    Lost,
}
async fn stay(invite: Invite, engine: u64, name: String, mut door: Door, mut hear: tide::UnboundedReceiver<Say>, tell: &Tell) -> String {
    const PATIENCE: Duration = Duration::from_secs(60);
    let config = match config(&invite.print, ALPN) {
        Ok(config) => config,
        Err(error) => return error,
    };
    let (mut round, mut was_in, mut lost) = (Round::default(), false, Instant::now());
    // who opens his own sandbox has its first frames himself
    let behind = if let Door::Make { loops, .. } | Door::MakeOwn { loops, .. } = &door { *loops } else { 0 };
    round.next = behind;
    loop {
        if let Door::Back { epoch, from, .. } = &mut door {
            (*epoch, *from) = (round.epoch, round.next);
        }
        let is_own = matches!(door, Door::MakeOwn { .. });
        let hello = Ask::Hello { protocol: if is_own { OWN_MAPS } else { PROTOCOL }, engine, name: name.clone(), door: door.clone() };
        let mut ins = false;
        let end = once(&invite, &config, &hello, &mut hear, tell, &mut round, &mut door, &mut ins).await;
        if ins {
            (was_in, lost) = (true, Instant::now());
        }
        match end {
            End::Over(why) if is_own && why == words(No::OtherProtocol) => return "Сервер комнат старый и ещё не знает своих карт: обновите его или откройте комнату на этом компьютере".into(),
            End::Over(why) => return why,
            End::Lost if !was_in => return "Сервер комнат не отвечает".into(),
            End::Lost if lost.elapsed() > PATIENCE => return "Связь с комнатой потеряна".into(),
            End::Lost => {
                tell(News::Lost);
                tokio::time::sleep(Duration::from_millis(700)).await;
            }
        }
    }
}
pub fn words(no: No) -> &'static str {
    match no {
        No::OtherProtocol | No::OtherEngine => "У вас и у тренера разные версии программы",
        No::NoSuchRoom => "Такой комнаты нет: приглашение устарело или тренер её закрыл",
        No::Full => "В комнате нет мест",
        No::NotAllowed => "Сервер не разрешил войти",
        No::Closed => "Тренер закрыл вам вход в комнату",
        No::Over => "Тренер закрыл комнату",
        No::TooMuch => "Эта песочница идёт слишком долго, чтобы открыть её для других: начните её заново",
        No::SlotTaken | No::Apart => "Сервер отказал",
    }
}
/// A connection to the server an invitation names; else what the last of its addresses has answered, if anything.
pub(crate) async fn dial(invite: &Invite, config: &quinn::ClientConfig) -> Result<(quinn::Endpoint, quinn::Connection), Option<String>> {
    const SHAKE: Duration = Duration::from_secs(6);
    let host = invite.host.clone();
    let Ok(Ok(all)) = tokio::task::spawn_blocking(move || host.to_socket_addrs().map(|all| all.collect::<Vec<SocketAddr>>())).await else { return Err(None) };
    let mut why = None;
    for at in all {
        let mine: SocketAddr = if at.is_ipv4() { ([0, 0, 0, 0], 0).into() } else { ([0u16; 8], 0).into() };
        let Ok(endpoint) = quinn::Endpoint::client(mine) else { continue };
        let Ok(connecting) = endpoint.connect_with(config.clone(), at, "hots-room") else { continue };
        match timeout(SHAKE, connecting).await {
            Ok(Ok(connection)) => return Ok((endpoint, connection)),
            Ok(Err(error)) => why = Some(error.to_string()),
            Err(_) => {}
        }
    }
    Err(why)
}
#[allow(clippy::too_many_arguments)]
async fn once(invite: &Invite, config: &quinn::ClientConfig, hello: &Ask, hear: &mut tide::UnboundedReceiver<Say>, tell: &Tell, round: &mut Round, door: &mut Door, ins: &mut bool) -> End {
    let Ok((_endpoint, connection)) = dial(invite, config).await else { return End::Lost };
    let Ok((mut send, mut receive)) = connection.open_bi().await else { return End::Lost };
    if write_message(&mut send, &write(hello)).await.is_none() {
        return End::Lost;
    }
    // reading a message must not be broken off half way: it has a task of its own
    let (put, mut messages) = tide::channel::<Vec<u8>>(256);
    let reader = tokio::spawn(async move {
        while let Some(bytes) = read_message(&mut receive).await {
            if put.send(bytes).await.is_err() {
                break;
            }
        }
    });
    let mut outbox = Outbox::default();
    let mut land = Vec::new();
    let mut again = interval(Duration::from_millis(40));
    let mut way = interval(Duration::from_secs(1));
    let mut newest = round.next;
    // the next frame and since when it is waited for
    let mut stands = (round.next, Instant::now());
    let give = |round: &mut Round, epoch: u32, frames: Vec<Frame>| {
        let frames = round.take(epoch, frames);
        if !frames.is_empty() {
            tell(News::Frames { epoch, frames });
        }
    };
    let end = loop {
        tokio::select! {
            message = messages.recv() => {
                let Some(message) = message else { break End::Lost };
                let Some(told) = read::<Told>(&message) else { break End::Over("Ответ сервера не понят".into()) };
                match told {
                    Told::Welcome { you, key } => {
                        *ins = true;
                        let code = match &*door { Door::Join { code } | Door::Back { code, .. } => code.clone(), Door::Make { .. } | Door::MakeOwn { .. } => String::new() };
                        *door = Door::Back { code, key, epoch: 0, from: 0 };
                        tell(News::In(you));
                    }
                    Told::Room(room) => {
                        if let Door::Back { code, .. } = door { *code = room.code.clone() }
                        if room.epoch != round.epoch {
                            let next = if round.epoch == 0 { round.next } else { 0 };
                            *round = Round { epoch: room.epoch, next, ..Default::default() };
                            newest = 0;
                            outbox = Outbox::default();
                        }
                        tell(News::Room(room));
                    }
                    Told::Frames { epoch, frames } => give(round, epoch, frames),
                    Told::Board(board) => tell(News::Board(board)),
                    Told::LandComes(bytes) => {
                        land.clear();
                        tell(News::LandComes(bytes));
                    }
                    Told::Land { part, last } => {
                        land.extend(part);
                        if land.len() > LONGEST_LAND as usize { break End::Over("Ответ сервера не понят".into()) }
                        if last { tell(News::Land(std::mem::take(&mut land))) }
                    }
                    Told::No(no) if !*ins || matches!(no, No::Closed | No::Over) => break End::Over(words(no).into()),
                    Told::No(no) => tell(News::No(no)),
                }
            }
            datagram = connection.read_datagram() => {
                let Ok(bytes) = datagram else { break End::Lost };
                match read::<Down>(&bytes) {
                    Some(Down::Frames { epoch, taken, frames }) if epoch == round.epoch => {
                        outbox.taken(taken);
                        newest = newest.max(frames.last().map_or(0, |f| f.at + 1));
                        give(round, epoch, frames);
                    }
                    Some(Down::Taken { epoch, taken, frames }) if epoch == round.epoch => {
                        outbox.taken(taken);
                        newest = newest.max(frames);
                    }
                    Some(Down::Look { of, look }) => tell(News::Look(of, look)),
                    _ => {}
                }
            }
            say = hear.recv() => match say {
                None | Some(Say::Leave) => {
                    let _ = write_message(&mut send, &write(&Ask::Leave)).await;
                    let _ = send.finish();
                    let _ = timeout(Duration::from_secs(1), send.stopped()).await;
                    connection.close(0u32.into(), b"");
                    break End::Over(String::new());
                }
                Some(Say::Act(done)) => {
                    outbox.waiting.push_back(done);
                    if let Some(bytes) = connection.max_datagram_size().and_then(|budget| outbox.datagram(round.epoch, budget)) { let _ = connection.send_datagram(bytes.into()); }
                }
                Some(Say::Ask(ask)) => if write_message(&mut send, &write(&ask)).await.is_none() { break End::Lost },
                Some(Say::Look(look)) => { let _ = connection.send_datagram(write(&Up::Look(look)).into()); }
            },
            _ = again.tick() => {
                if let Some(bytes) = connection.max_datagram_size().and_then(|budget| outbox.datagram(round.epoch, budget)) { let _ = connection.send_datagram(bytes.into()); }
                if stands.0 != round.next {
                    stands = (round.next, Instant::now());
                }
                if newest > round.next && stands.1.elapsed() > Duration::from_millis(120) {
                    stands.1 = Instant::now();
                    if write_message(&mut send, &write(&Ask::Missing { epoch: round.epoch, from: round.next })).await.is_none() { break End::Lost }
                }
            }
            _ = way.tick() => tell(News::Way(connection.rtt().as_millis() as u32)),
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
