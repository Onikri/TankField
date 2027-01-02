//! Teams over the real protocol: who may what, matches there and back, what a restart leaves, calls into a room.
use hots_room::{
    client as rooms,
    invite::Invite,
    server::{listen, Identity, Rules},
    team::{
        client::{Client, News, Say},
        desk,
        wire::*,
    },
    wire::{Door, Mode, Start},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
    time::{Duration, Instant},
};

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tank-field-teams-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
struct Server {
    invite: Invite,
    endpoint: quinn::Endpoint,
    runtime: Option<tokio::runtime::Runtime>,
}
impl Server {
    fn new(folder: Option<&Path>, change: impl FnOnce(&mut desk::Rules)) -> Self {
        let identity = folder.map_or_else(Identity::new, |folder| Identity::of(folder).unwrap());
        let print = identity.fingerprint();
        let teams = folder.map(|folder| {
            let mut rules = desk::Rules::of(folder.join("teams"), "word".into());
            change(&mut rules);
            rules
        });
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let endpoint = runtime.block_on(async { listen("127.0.0.1:0".parse().unwrap(), identity, Rules { pass: "word".into(), teams, ..Default::default() }).unwrap() });
        let invite = Invite { host: endpoint.local_addr().unwrap().to_string(), code: String::new(), print };
        Self { invite, endpoint, runtime: Some(runtime) }
    }
    fn stop(mut self) {
        self.endpoint.close(0u32.into(), b"");
        self.runtime.take().unwrap().shutdown_timeout(Duration::from_secs(3));
    }
}
struct One {
    client: Client,
    news: Receiver<News>,
    teams: Vec<Team>,
    me: AccountId,
}
impl One {
    fn new(server: &Server, token: u8, name: &str) -> Self {
        let (tell, news) = channel();
        let client = Client::connect(server.invite.clone(), [token; 32], name.into(), Box::new(move |one| drop(tell.send(one))));
        let mut one = Self { client, news, teams: Vec::new(), me: 0 };
        one.until(|news| matches!(news, News::Here { .. }).then_some(()));
        one
    }
    fn until<T>(&mut self, mut is: impl FnMut(&News) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(8);
        loop {
            let news = self.news.recv_timeout(end.saturating_duration_since(Instant::now())).expect("the news in time");
            match &news {
                News::Here { you, teams } => (self.me, self.teams) = (*you, teams.clone()),
                News::Team(team) => {
                    self.teams.retain(|one| one.id != team.id);
                    self.teams.push(team.clone());
                }
                News::Out(team) => self.teams.retain(|one| one.id != *team),
                _ => {}
            }
            if let Some(found) = is(&news) {
                return found;
            }
        }
    }
    fn ask(&mut self, ask: Ask) -> Result<(), No> {
        self.client.say(Say::Ask(ask.clone()));
        self.until(|news| match news {
            News::Done(one) if *one == ask => Some(Ok(())),
            News::No(one, no) if *one == ask => Some(Err(*no)),
            _ => None,
        })
    }
    fn put(&mut self, team: TeamId, key: Key, what: What, card: &[u8], file: Vec<u8>) -> Result<(), No> {
        self.client.say(Say::Put { team, key, what, card: card.to_vec(), file: Arc::new(file) });
        self.until(|news| if let News::Put { key: one, done, .. } = news { (*one == key).then_some(*done) } else { None })
    }
    fn get(&mut self, team: TeamId, key: Key, what: What) -> Result<Vec<u8>, No> {
        self.client.say(Say::Get { team, key, what });
        self.until(|news| if let News::Got { file, .. } = news { Some(file.clone()) } else { None })
    }
    fn matches(&mut self, team: TeamId, since: u32) -> (Vec<Match>, u32) {
        self.client.say(Say::Ask(Ask::Matches { team, since }));
        let mut all = Vec::new();
        self.until(|news| {
            let News::Matches { matches, upto, last, .. } = news else { return None };
            all.extend(matches.clone());
            last.then_some((all.clone(), *upto))
        })
    }
    fn team(&self) -> &Team {
        &self.teams[0]
    }
    fn mine(&self) -> &Person {
        self.team().people.iter().find(|person| person.account == self.me).unwrap()
    }
}
fn replay(seed: u8, long: usize) -> Vec<u8> {
    REPLAY.iter().copied().chain((0..long).map(|k| (k as u8).wrapping_mul(31).wrapping_add(seed))).collect()
}

#[test]
fn a_team_and_its_ranks() {
    let folder = Folder::new("ranks");
    let server = Server::new(Some(&folder.0), |_| {});
    let mut coach = One::new(&server, 1, "Тренер");
    assert_eq!(coach.ask(Ask::Make { name: "Волки".into(), pass: "guess".into() }), Err(No::Pass));
    assert_eq!(coach.ask(Ask::Make { name: "  ".into(), pass: "word".into() }), Err(No::Words));
    assert_eq!(coach.ask(Ask::Make { name: "Волки\u{202e}".into(), pass: "word".into() }), Err(No::Words));
    coach.ask(Ask::Make { name: "Волки".into(), pass: "word".into() }).unwrap();
    let (team, code) = (coach.team().id, coach.team().code.clone());
    assert_eq!(code.len(), 8);
    // the word is asked for once
    coach.ask(Ask::Make { name: "Вторая".into(), pass: String::new() }).unwrap();
    let second = coach.teams.iter().find(|one| one.id != team).unwrap().id;
    coach.ask(Ask::Close { team: second }).unwrap();
    assert_eq!(coach.teams.len(), 1);

    coach.ask(Ask::Add { team, name: "Будущий".into(), nicks: vec!["Night#12345".into()], part: Part::Healer }).unwrap();
    let mut player = One::new(&server, 2, "Игрок");
    assert_eq!(player.ask(Ask::Join { code: "AAAAAAAA".into(), nicks: vec![] }), Err(No::NoSuchTeam));
    assert_eq!(player.ask(Ask::Matches { team, since: 0 }), Err(No::NoSuchTeam)); // who is not in it hears nothing of it
    player.ask(Ask::Join { code: code.to_lowercase(), nicks: vec!["night".into()] }).unwrap();
    // the place the coach had written down is his now
    assert_eq!((player.team().people.len(), player.mine().part, player.mine().rank), (2, Part::Healer, Rank::Player));
    assert_eq!(player.team().code, "");
    let mut guest = One::new(&server, 3, "Гость");
    guest.ask(Ask::Join { code: code.clone(), nicks: vec!["Solar#1".into()] }).unwrap();
    let (me, other) = (player.mine().id, guest.mine().id);
    assert_eq!(player.ask(Ask::Rank { team, person: me, rank: Rank::Coach }), Err(No::NotAllowed));
    assert_eq!(player.ask(Ask::Part { team, person: other, part: Part::Tank }), Err(No::NotAllowed));
    assert_eq!(player.ask(Ask::Nicks { team, person: 1, nicks: vec![] }), Err(No::NotAllowed));
    player.ask(Ask::Nicks { team, person: me, nicks: vec!["Night#12345".into(), "night#12345".into(), "Zweite".into()] }).unwrap();
    coach.ask(Ask::Rank { team, person: other, rank: Rank::Guest }).unwrap();
    assert_eq!(coach.team().people.iter().find(|one| one.id == me).unwrap().nicks, ["Night#12345", "Zweite"]);
    assert_eq!(guest.ask(Ask::Nicks { team, person: other, nicks: vec![] }), Err(No::NotAllowed));
    assert_eq!(coach.ask(Ask::Leave { team }), Err(No::OwnerStays));

    // a second coach rules those below him, not the owner and not another coach
    coach.ask(Ask::Rank { team, person: me, rank: Rank::Coach }).unwrap();
    assert_eq!(player.ask(Ask::Rank { team, person: 1, rank: Rank::Guest }), Err(No::NotAllowed));
    assert_eq!(player.ask(Ask::Rank { team, person: other, rank: Rank::Coach }), Err(No::NotAllowed));
    assert_eq!(player.ask(Ask::Out { team, person: 1 }), Err(No::NotAllowed));
    player.ask(Ask::Out { team, person: other }).unwrap();
    guest.until(|news| (*news == News::Out(team)).then_some(()));
    coach.ask(Ask::Rank { team, person: me, rank: Rank::Owner }).unwrap();
    assert_eq!(coach.team().people.iter().filter(|one| one.rank == Rank::Owner).count(), 1);
    coach.ask(Ask::Leave { team }).unwrap();
    assert_eq!(coach.ask(Ask::Close { team }), Err(No::NoSuchTeam));
    server.stop();
}

#[test]
fn matches_there_and_back() {
    let folder = Folder::new("matches");
    let server = Server::new(Some(&folder.0), |rules| rules.of_team = 4_000_000);
    let mut coach = One::new(&server, 1, "Тренер");
    coach.ask(Ask::Make { name: "Волки".into(), pass: "word".into() }).unwrap();
    let (team, code) = (coach.team().id, coach.team().code.clone());
    let mut player = One::new(&server, 2, "Игрок");
    player.ask(Ask::Join { code, nicks: vec!["Night#12345".into()] }).unwrap();
    let file = replay(7, 1_900_000);
    player.put(team, [7; 16], What::Replay, b"card of 7", file.clone()).unwrap();
    // the same match from another one of the ten
    assert_eq!(coach.put(team, [7; 16], What::Replay, b"another", replay(8, 1000)), Err(No::Have));
    assert_eq!(player.put(team, [9; 16], What::Replay, b"card", b"no replay at all".to_vec()), Err(No::Broken));
    assert_eq!(player.put(team, [9; 16], What::Replay, b"", replay(9, 10)), Err(No::Broken));
    assert_eq!(player.put(team, [9; 16], What::Replay, b"card", replay(9, 2_500_000)), Err(No::Full));
    assert_eq!(player.put(team, [9; 16], What::Report, b"", vec![1, 2, 3]), Err(No::NoSuchMatch));
    assert!(coach.get(team, [7; 16], What::Replay).unwrap() == file);
    assert_eq!(coach.get(team, [7; 16], What::Report), Err(No::NoSuchMatch));
    coach.put(team, [7; 16], What::Report, b"", vec![5; 150_000]).unwrap();
    assert_eq!(player.get(team, [7; 16], What::Report).unwrap(), vec![5; 150_000]);
    let (all, upto) = coach.matches(team, 0);
    assert_eq!((all.len(), &all[0].card[..], all[0].report, all[0].by), (1, &b"card of 7"[..], 150_000, player.mine().id));
    player.put(team, [8; 16], What::Replay, b"card of 8", replay(8, 5000)).unwrap();
    assert_eq!(player.ask(Ask::Note { team, key: [8; 16], note: "x".into() }), Err(No::NotAllowed));
    coach.ask(Ask::Note { team, key: [8; 16], note: "Посмотреть бой на 12-й минуте".into() }).unwrap();
    let (new, later) = coach.matches(team, upto);
    assert_eq!((new.len(), new[0].key, new[0].note.is_empty()), (1, [8; 16], false));
    player.ask(Ask::Drop { team, key: [7; 16] }).unwrap();
    let (new, last) = coach.matches(team, later);
    assert_eq!((new.len(), new[0].gone, new[0].key), (1, true, [7; 16]));
    assert!(coach.team().used < 10_000);
    // it does not come back by itself from the folder of one of those who played it
    assert_eq!(player.put(team, [7; 16], What::Replay, b"card of 7", replay(7, 1000)), Err(No::TakenOut));

    // a restart: the same people, the same matches; what was half way is swept
    server.stop();
    let here = folder.0.join("teams");
    std::fs::write(here.join("99.part"), b"half").unwrap();
    std::fs::write(here.join(team.to_string()).join(format!("{}.replay", "ab".repeat(16))), b"half").unwrap();
    let server = Server::new(Some(&folder.0), |_| {});
    let mut again = One::new(&server, 1, "Тренер");
    assert_eq!((again.team().people.len(), again.mine().rank), (2, Rank::Owner));
    let (all, upto) = again.matches(team, 0);
    assert_eq!((all.iter().filter(|one| !one.gone).count(), upto), (1, last));
    assert!(again.get(team, [8; 16], What::Replay).unwrap() == replay(8, 5000));
    assert_eq!(again.put(team, [7; 16], What::Replay, b"card of 7", replay(7, 1000)), Err(No::TakenOut));
    assert!(!here.join("99.part").exists());
    assert_eq!(std::fs::read_dir(here.join(team.to_string())).unwrap().count(), 4); // team.json, and the match with its card and file
    // nobody comes in by what stands in the files
    let accounts = std::fs::read_to_string(here.join("accounts.json")).unwrap();
    assert!(!accounts.contains(&desk::hex(&[1; 32])));
    server.stop();
}

#[test]
fn calls_into_a_room() {
    let folder = Folder::new("calls");
    let server = Server::new(Some(&folder.0), |_| {});
    let mut coach = One::new(&server, 1, "Тренер");
    coach.client.say(Say::Ask(Ask::Ticket));
    assert_eq!(coach.until(|news| if let News::No(Ask::Ticket, no) = news { Some(*no) } else { None }), No::NotAllowed);
    coach.ask(Ask::Make { name: "Волки".into(), pass: "word".into() }).unwrap();
    let (team, code) = (coach.team().id, coach.team().code.clone());
    let mut player = One::new(&server, 2, "Игрок");
    player.ask(Ask::Join { code, nicks: vec![] }).unwrap();
    player.client.say(Say::Ask(Ask::Ticket));
    let pass = player.until(|news| if let News::Ticket(pass) = news { Some(pass.clone()) } else { None });

    // the word opens one room, once
    let start = Start { build: 98785, map: "tank-field".into(), map_sum: 7, seed: 1, first: 112 };
    let open = |pass: &str| {
        let (tell, news) = channel();
        let door = Door::Make { mode: Mode::Duel, start: start.clone(), pass: pass.into(), loops: 0 };
        let client = rooms::Client::connect(server.invite.clone(), 5, "Игрок".into(), door, Box::new(move |one| drop(tell.send(one))));
        loop {
            match news.recv_timeout(Duration::from_secs(10)).unwrap() {
                rooms::News::Room(room) => return Ok((client, room.code)),
                rooms::News::Ended(why) => return Err(why),
                _ => {}
            }
        }
    };
    let (_room, code) = open(&pass).unwrap();
    assert!(open(&pass).is_err());
    assert!(open("ticket-").is_err());

    let room = Invite { code, ..server.invite.clone() }.to_string();
    let call = |to: Vec<PersonId>, room: &str| Ask::Call { team, to, kind: Kind::Duel, room: room.into(), map: "Арена".into(), game: 98785 };
    assert_eq!(player.ask(call(vec![1], "http://example.com")), Err(No::Words));
    assert_eq!(player.ask(call(vec![], &room)), Err(No::TooMany));
    player.ask(call(vec![1], &room)).unwrap();
    let called = coach.until(|news| if let News::Called(call) = news { Some(call.clone()) } else { None });
    assert_eq!((called.kind, called.from, called.room == room, called.game), (Kind::Duel, player.mine().id, true, 98785));
    // who comes later hears of it too
    drop(coach);
    let mut coach = One::new(&server, 1, "Тренер");
    let again = coach.until(|news| if let News::Called(call) = news { Some(call.clone()) } else { None });
    assert_eq!(again.id, called.id);
    coach.ask(Ask::Answer { call: called.id, yes: true }).unwrap();
    assert_eq!(coach.ask(Ask::Answer { call: called.id, yes: true }), Err(No::NoSuchMatch));
    assert!(player.until(|news| if let News::Answered { by: 1, yes, .. } = news { Some(*yes) } else { None }));
    server.stop();
}

#[test]
fn a_server_without_teams_says_so() {
    let server = Server::new(None, |_| {});
    let (tell, news) = channel();
    let _client = Client::connect(server.invite.clone(), [1; 32], "Тренер".into(), Box::new(move |one| drop(tell.send(one))));
    let News::Lost(why) = news.recv_timeout(Duration::from_secs(10)).unwrap() else { panic!("not lost") };
    assert!(why.contains("старый"), "{why}");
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
