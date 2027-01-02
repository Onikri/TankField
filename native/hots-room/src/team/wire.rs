//! What a client and the teams' side of the server say to each other. The server knows nothing of the game: a match is a file, a card of it that only
//! the clients read, and the report somebody's client has made of it.
use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 1;
/// Told apart from the rooms by the connection itself: both live behind one port.
pub const ALPN: &[u8] = b"tank-field-teams/1";
pub const LONGEST_NAME: usize = 40;
pub const LONGEST_NOTE: usize = 2000;
pub const LONGEST_CARD: usize = 24 << 10;
pub const LONGEST_REPLAY: u32 = 24 << 20;
pub const LONGEST_REPORT: u32 = 4 << 20;
/// A file goes over the stream in such parts, so that nothing else waits long behind it.
pub const PART: usize = 60_000;
pub const NICKS: usize = 8;
/// The first letters of every replay: an MPQ archive with a user's header before it.
pub const REPLAY: &[u8] = b"MPQ\x1b";

pub type AccountId = u32;
pub type TeamId = u32;
pub type PersonId = u32;
/// Which match it is: the same number for the files of all ten players, worked out by the client.
pub type Key = [u8; 16];
/// Who one is for the server: random, made by the client at its first start, never shown to others.
pub type Token = [u8; 32];

/// What one may do in a team; every one may do what the ones after it may.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rank {
    /// Only looks: matches, profiles.
    Guest,
    /// Brings matches, calls others to play, says who he is.
    Player,
    /// Invites into the team, writes notes under matches.
    Captain,
    /// Gives ranks below his own and parts, takes people and matches out.
    Coach,
    /// Gives any rank, closes the team.
    Owner,
}
/// What one plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Part {
    #[default]
    None,
    Tank,
    Bruiser,
    Melee,
    Ranged,
    Healer,
    Support,
    Flex,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId,
    /// 0: written down by the coach, has not come in himself yet.
    pub account: AccountId,
    pub name: String,
    /// Under which names he plays: `Nick` or `Nick#12345`.
    pub nicks: Vec<String>,
    pub rank: Rank,
    pub part: Part,
    pub joined: i64,
    pub here: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub id: TeamId,
    pub name: String,
    /// What one comes in by; empty for who may not invite.
    pub code: String,
    pub people: Vec<Person>,
    /// Grows with every match that is brought, changed or taken out.
    pub revision: u32,
    /// Bytes of its matches, and how many there may be.
    pub used: u64,
    pub room: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Match {
    pub key: Key,
    pub revision: u32,
    /// It has been taken out; nothing else here counts.
    pub gone: bool,
    /// The person who brought it.
    pub by: PersonId,
    pub added: i64,
    pub size: u32,
    /// 0: nobody's client has gone through it yet.
    pub report: u32,
    pub note: String,
    pub card: Vec<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum What {
    Replay,
    Report,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Duel,
    Training,
    Match,
}
/// Somebody calls into his room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id: u32,
    pub team: TeamId,
    pub from: PersonId,
    pub kind: Kind,
    /// The invitation of the room (`crate::invite`), and the map's name for the eye.
    pub room: String,
    pub map: String,
    /// The version of the game his match is of: the others need the same one. The server only passes it on.
    pub game: u32,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ask {
    /// The first message of a connection.
    Hello { protocol: u32, token: Token, name: String },
    Name(String),
    /// `pass`: the server's word, which who opens a team here has to know once.
    Make { name: String, pass: String },
    Join { code: String, nicks: Vec<String> },
    Leave { team: TeamId },
    Rename { team: TeamId, name: String },
    NewCode { team: TeamId },
    Close { team: TeamId },
    /// Somebody who has no program yet but whose matches are to be followed.
    Add { team: TeamId, name: String, nicks: Vec<String>, part: Part },
    Rank { team: TeamId, person: PersonId, rank: Rank },
    Part { team: TeamId, person: PersonId, part: Part },
    Nicks { team: TeamId, person: PersonId, nicks: Vec<String> },
    Out { team: TeamId, person: PersonId },
    /// All that has changed since this revision.
    Matches { team: TeamId, since: u32 },
    /// A file is offered; when the server wants it, it follows in `Bytes`. `sum`: SHA-256.
    Put { team: TeamId, key: Key, what: What, card: Vec<u8>, size: u32, sum: [u8; 32] },
    Bytes { part: Vec<u8>, last: bool },
    Get { team: TeamId, key: Key, what: What },
    Note { team: TeamId, key: Key, note: String },
    Drop { team: TeamId, key: Key },
    /// A word that opens one room on this server, for who is in a team here.
    Ticket,
    Call { team: TeamId, to: Vec<PersonId>, kind: Kind, room: String, map: String, game: u32 },
    /// `yes`: comes. The one who called hears it.
    Answer { call: u32, yes: bool },
}
/// Every question has a number of the client's own; the answer names it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub number: u32,
    pub ask: Ask,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tell {
    Welcome { you: AccountId, teams: Vec<Team> },
    /// It is done; nothing more to say.
    Done(u32),
    No { to: u32, no: No },
    /// A team as it is now, also when others have changed it.
    Team(Team),
    /// One is not in it any more.
    Out(TeamId),
    /// `upto`: the revision one has with the last part.
    Matches { to: u32, team: TeamId, matches: Vec<Match>, upto: u32, last: bool },
    /// Go on with the bytes.
    Want(u32),
    /// The file asked for.
    Bytes { to: u32, part: Vec<u8>, last: bool },
    Ticket { to: u32, pass: String },
    Called(Call),
    Answered { call: u32, by: PersonId, yes: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum No {
    OtherProtocol,
    /// The server's word is another one.
    Pass,
    NoSuchTeam,
    NoSuchPerson,
    NoSuchMatch,
    /// One's rank is too low for it.
    NotAllowed,
    /// The team's matches fill all the place it has, or the server's.
    Full,
    TooMany,
    /// The team has this match already.
    Have,
    /// Somebody has taken this match out of the base: it does not come back by itself from those who still have its file.
    TakenOut,
    /// The file is not what was announced, or not a replay.
    Broken,
    /// Words that are empty, too long or have signs that cannot be seen.
    Words,
    /// Its owner leaves a team last, or gives it to another one first.
    OwnerStays,
    /// The disk has refused.
    Failed,
}
pub fn words(no: No) -> &'static str {
    match no {
        No::OtherProtocol => "Программа и сервер команд разных версий: обновите программу",
        No::Pass => "Пароль сервера неверный",
        No::NoSuchTeam => "Такой команды нет: код устарел или введён с ошибкой",
        No::NoSuchPerson => "Этого человека в команде уже нет",
        No::NoSuchMatch => "Этого матча в базе команды уже нет",
        No::NotAllowed => "Ваша роль в команде этого не разрешает",
        No::Full => "Место для реплеев закончилось: удалите старые матчи",
        No::TooMany => "Слишком много: сервер больше не принимает",
        No::Have => "Этот матч уже есть в базе команды",
        No::TakenOut => "Этот матч убрали из базы команды",
        No::Broken => "Файл не похож на реплей или пришёл повреждённым",
        No::Words => "Имя пустое, слишком длинное или с непонятными знаками",
        No::OwnerStays => "Сначала передайте команду другому или закройте её",
        No::Failed => "Сервер не смог записать данные",
    }
}
/// A name as it may stand: without spaces around it, not empty, not long, and without signs that change how the rest is read.
pub fn name(text: &str) -> Option<String> {
    let text = text.trim();
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    (!text.is_empty() && text.chars().count() <= LONGEST_NAME && !text.chars().any(hidden)).then(|| text.to_owned())
}
pub fn nicks(all: &[String]) -> Option<Vec<String>> {
    let mut found: Vec<String> = Vec::new();
    for nick in all.iter().filter(|nick| !nick.trim().is_empty()) {
        let nick = name(nick)?;
        if !found.iter().any(|one| same_nick(one, &nick)) {
            found.push(nick);
        }
    }
    (found.len() <= NICKS).then_some(found)
}
/// `Nick` stands for every `Nick#number`; two with numbers have to have the same one.
pub fn same_nick(a: &str, b: &str) -> bool {
    let parts = |s: &str| {
        let (nick, number) = s.trim().split_once('#').map_or((s.trim(), None), |(nick, number)| (nick, Some(number.to_owned())));
        (nick.to_lowercase(), number)
    };
    let ((a, m), (b, n)) = (parts(a), parts(b));
    a == b && (m.is_none() || n.is_none() || m == n)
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
