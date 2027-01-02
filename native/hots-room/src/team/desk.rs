//! The teams as the server keeps them, without a network: who is in them and what he may do, their matches, who is called where. All of it stands in
//! plain files of one folder and is read at the start:
//!   accounts.json, TEAM/team.json, TEAM/KEY.json + KEY.card + KEY.replay + KEY.report
use super::wire::*;
use crate::invite;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug)]
pub struct Rules {
    pub folder: PathBuf,
    /// What one has to know to open a team here; empty: nothing.
    pub pass: String,
    /// Bytes of one team's matches and of all together.
    pub of_team: u64,
    pub of_all: u64,
    pub teams: usize,
    pub people: usize,
    pub matches: usize,
}
impl Rules {
    pub fn of(folder: PathBuf, pass: String) -> Self {
        Self { folder, pass, of_team: 1 << 30, of_all: 3 << 30, teams: 200, people: 60, matches: 5000 }
    }
}
/// So many teams one may be in.
const TEAMS_OF_ONE: usize = 12;
const CALL: Duration = Duration::from_secs(10 * 60);
const TICKET: Duration = Duration::from_secs(10 * 60);
/// Calls of one person that are still open.
const CALLS: usize = 5;
/// The names of matches that were taken out are kept, so that the others hear of it; the oldest are forgotten and with them only who was away long.
const GONE: usize = 2000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Account {
    name: String,
    /// SHA-256 of the token: who reads the file cannot come in by it.
    token: String,
    /// He has known the server's word once.
    #[serde(default)]
    maker: bool,
}
#[derive(Debug, Default, Serialize, Deserialize)]
struct Accounts {
    last: AccountId,
    all: BTreeMap<AccountId, Account>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Kept {
    name: String,
    code: String,
    people: Vec<Person>,
    last_person: PersonId,
    revision: u32,
    /// The matches taken out and in which revision.
    #[serde(default)]
    gone: Vec<(String, u32)>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    revision: u32,
    by: PersonId,
    added: i64,
    size: u32,
    report: u32,
    note: String,
    #[serde(skip)]
    card: Vec<u8>,
}
struct Whole {
    kept: Kept,
    matches: HashMap<Key, Entry>,
    used: u64,
}
/// Who hears a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// The connection the question came by.
    Asker,
    Account(AccountId),
}
#[derive(Debug, PartialEq)]
pub enum Reply {
    Done,
    /// The file may come: the connection gathers it and gives it to `put`.
    Want,
    File(PathBuf),
    Ticket(String),
}
pub struct Desk {
    rules: Rules,
    accounts: Accounts,
    /// Those who are in no team stand in no file.
    passing: HashMap<AccountId, Account>,
    by_token: HashMap<String, AccountId>,
    teams: BTreeMap<TeamId, Whole>,
    last_team: TeamId,
    here: HashMap<AccountId, usize>,
    calls: Vec<(Call, Vec<PersonId>, Instant)>,
    last_call: u32,
    pub tickets: HashMap<String, Instant>,
    pub out: Vec<(To, Tell)>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(text: &str) -> Option<Key> {
    let mut key = [0; 16];
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    for (k, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * k..2 * k + 2], 16).ok()?;
    }
    Some(key)
}
pub fn sum(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().try_into().expect("32 bytes")
}
/// The old file stands until the new one is whole on the disk.
fn write(path: &Path, bytes: &[u8]) -> Result<(), No> {
    let new = path.with_extension("new");
    let done = std::fs::File::create(&new).and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all())).and_then(|()| std::fs::rename(&new, path));
    done.map_err(|error| {
        eprintln!("teams: {}: {error}", path.display());
        No::Failed
    })
}
fn json<T: Serialize>(path: &Path, what: &T) -> Result<(), No> {
    write(path, &serde_json::to_vec(what).map_err(|_| No::Failed)?)
}

impl Desk {
    pub fn open(rules: Rules) -> std::io::Result<Self> {
        std::fs::create_dir_all(&rules.folder)?;
        let broken = |path: &Path, error: serde_json::Error| std::io::Error::other(format!("{}: {error}", path.display()));
        let file = rules.folder.join("accounts.json");
        let accounts: Accounts = match std::fs::read(&file) {
            // a file that cannot be read must not be written over: the server does not start
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| broken(&file, error))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Accounts::default(),
            Err(error) => return Err(error),
        };
        let mut teams = BTreeMap::new();
        for folder in std::fs::read_dir(&rules.folder)?.flatten() {
            let Some(id) = folder.file_name().to_str().and_then(|name| name.parse::<TeamId>().ok()) else { continue };
            let file = folder.path().join("team.json");
            let bytes = match std::fs::read(&file) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue, // was being closed when the server ended
                Err(error) => return Err(error),
            };
            let kept: Kept = serde_json::from_slice(&bytes).map_err(|error| broken(&file, error))?;
            let (mut matches, mut used) = (HashMap::new(), 0);
            for file in std::fs::read_dir(folder.path())?.flatten() {
                let path = file.path();
                let Some(key) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")).and_then(unhex) else { continue };
                let entry = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<Entry>(&bytes).ok()).zip(std::fs::read(path.with_extension("card")).ok());
                let Some((mut entry, card)) = entry else {
                    eprintln!("teams: {} is left out", path.display());
                    continue;
                };
                entry.card = card;
                used += u64::from(entry.size) + u64::from(entry.report);
                matches.insert(key, entry);
            }
            teams.insert(id, Whole { kept, matches, used });
        }
        let by_token = accounts.all.iter().map(|(id, account)| (account.token.clone(), *id)).collect();
        let last_team = teams.keys().last().copied().unwrap_or(0);
        Ok(Self { rules, accounts, passing: HashMap::new(), by_token, teams, last_team, here: HashMap::new(), calls: Vec::new(), last_call: 0, tickets: HashMap::new(), out: Vec::new() })
    }
    fn folder(&self, team: TeamId) -> PathBuf {
        self.rules.folder.join(team.to_string())
    }
    fn file(&self, team: TeamId, key: &Key, ending: &str) -> PathBuf {
        self.folder(team).join(format!("{}.{ending}", hex(key)))
    }
    /// Where a file gathers while it comes. `number`: of the connection.
    pub fn gathering(&self, number: u64) -> PathBuf {
        self.rules.folder.join(format!("{number}.part"))
    }
    fn save_accounts(&self) -> Result<(), No> {
        json(&self.rules.folder.join("accounts.json"), &self.accounts)
    }
    fn save_team(&self, team: TeamId) -> Result<(), No> {
        json(&self.folder(team).join("team.json"), &self.teams[&team].kept)
    }
    fn save_match(&self, team: TeamId, key: &Key) -> Result<(), No> {
        json(&self.file(team, key, "json"), &self.teams[&team].matches[key])
    }
    fn account(&self, who: AccountId) -> Option<&Account> {
        self.accounts.all.get(&who).or_else(|| self.passing.get(&who))
    }
    /// From now on he is known after a restart of the server too.
    fn settle(&mut self, who: AccountId) -> Result<(), No> {
        if let Some(account) = self.passing.remove(&who) {
            self.accounts.all.insert(who, account);
        }
        self.save_accounts()
    }
    fn person(&self, team: TeamId, who: AccountId) -> Result<&Person, No> {
        self.teams.get(&team).and_then(|team| team.kept.people.iter().find(|person| person.account == who && who != 0)).ok_or(No::NoSuchTeam)
    }
    /// His place in the team, if his rank is high enough.
    fn may(&self, team: TeamId, who: AccountId, rank: Rank) -> Result<&Person, No> {
        let person = self.person(team, who)?;
        if person.rank >= rank { Ok(person) } else { Err(No::NotAllowed) }
    }
    fn teams_of(&self, who: AccountId) -> Vec<TeamId> {
        self.teams.iter().filter(|(_, team)| team.kept.people.iter().any(|person| person.account == who)).map(|(id, _)| *id).collect()
    }
    /// The team as this one sees it.
    fn shown(&self, team: TeamId, who: AccountId) -> Option<Team> {
        let whole = self.teams.get(&team)?;
        let me = self.person(team, who).ok()?;
        let people = whole.kept.people.iter().map(|person| Person { here: self.here.contains_key(&person.account), ..person.clone() }).collect();
        let code = if me.rank >= Rank::Captain { whole.kept.code.clone() } else { String::new() };
        Some(Team { id: team, name: whole.kept.name.clone(), code, people, revision: whole.kept.revision, used: whole.used, room: self.rules.of_team })
    }
    /// Everybody of the team who is here hears how it is now.
    fn tell_team(&mut self, team: TeamId) {
        let Some(whole) = self.teams.get(&team) else { return };
        let here: Vec<AccountId> = whole.kept.people.iter().map(|person| person.account).filter(|who| self.here.contains_key(who)).collect();
        for who in here {
            if let Some(shown) = self.shown(team, who) {
                self.out.push((To::Account(who), Tell::Team(shown)));
            }
        }
    }

    /// A connection begins. Who is not known yet becomes known by this token.
    pub fn enter(&mut self, protocol: u32, token: &Token, name: &str) -> Result<AccountId, No> {
        if protocol != PROTOCOL {
            return Err(No::OtherProtocol);
        }
        let name = super::wire::name(name).ok_or(No::Words)?;
        let token = hex(&sum(token));
        let who = match self.by_token.get(&token) {
            Some(who) => *who,
            None => {
                self.accounts.last += 1;
                let who = self.accounts.last;
                self.passing.insert(who, Account { name: name.clone(), token: token.clone(), maker: false });
                self.by_token.insert(token, who);
                who
            }
        };
        *self.here.entry(who).or_default() += 1;
        if self.account(who).is_some_and(|account| account.name != name) {
            self.rename(who, name)?;
        }
        let teams = self.teams_of(who);
        self.out.push((To::Asker, Tell::Welcome { you: who, teams: teams.iter().filter_map(|team| self.shown(*team, who)).collect() }));
        self.calls.retain(|(_, _, at)| at.elapsed() < CALL);
        for (call, to, _) in &self.calls {
            if self.person(call.team, who).is_ok_and(|me| to.contains(&me.id)) {
                self.out.push((To::Asker, Tell::Called(call.clone())));
            }
        }
        teams.into_iter().for_each(|team| self.tell_team(team));
        Ok(who)
    }
    pub fn gone(&mut self, who: AccountId) {
        let Some(connections) = self.here.get_mut(&who) else { return };
        *connections -= 1;
        if *connections == 0 {
            self.here.remove(&who);
            if let Some(account) = self.passing.remove(&who) {
                self.by_token.remove(&account.token);
            }
            self.teams_of(who).into_iter().for_each(|team| self.tell_team(team));
        }
    }
    fn rename(&mut self, who: AccountId, name: String) -> Result<(), No> {
        if let Some(account) = self.passing.get_mut(&who) {
            account.name = name;
            return Ok(());
        }
        if let Some(account) = self.accounts.all.get_mut(&who) {
            account.name = name.clone();
        }
        self.save_accounts()?;
        for team in self.teams_of(who) {
            if let Some(person) = self.teams.get_mut(&team).and_then(|team| team.kept.people.iter_mut().find(|person| person.account == who)) {
                person.name = name.clone();
            }
            self.save_team(team)?;
            self.tell_team(team);
        }
        Ok(())
    }

    pub fn ask(&mut self, who: AccountId, number: u32, ask: Ask) -> Result<Reply, No> {
        match ask {
            Ask::Hello { .. } | Ask::Bytes { .. } => return Err(No::OtherProtocol),
            Ask::Name(name) => self.rename(who, super::wire::name(&name).ok_or(No::Words)?)?,
            Ask::Make { name, pass } => self.make(who, &name, &pass)?,
            Ask::Join { code, nicks } => self.join(who, &code, &nicks)?,
            Ask::Leave { team } => {
                let me = self.person(team, who)?.clone();
                if me.rank == Rank::Owner {
                    return Err(No::OwnerStays);
                }
                self.take_out(team, me.id)?;
            }
            Ask::Rename { team, name } => {
                self.may(team, who, Rank::Coach)?;
                self.kept(team).name = super::wire::name(&name).ok_or(No::Words)?;
                self.changed(team)?;
            }
            Ask::NewCode { team } => {
                self.may(team, who, Rank::Coach)?;
                self.kept(team).code = self.free_code();
                self.changed(team)?;
            }
            Ask::Close { team } => {
                self.may(team, who, Rank::Owner)?;
                self.close(team)?;
            }
            Ask::Add { team, name, nicks, part } => {
                self.may(team, who, Rank::Coach)?;
                let (name, nicks) = (super::wire::name(&name).ok_or(No::Words)?, super::wire::nicks(&nicks).ok_or(No::Words)?);
                self.add(team, 0, name, nicks, Rank::Player, part)?;
                self.changed(team)?;
            }
            Ask::Rank { team, person, rank } => self.rank(who, team, person, rank)?,
            Ask::Part { team, person, part } => {
                self.may_change(who, team, person)?;
                self.one(team, person)?.part = part;
                self.changed(team)?;
            }
            Ask::Nicks { team, person, nicks } => {
                self.may_change(who, team, person)?;
                self.one(team, person)?.nicks = super::wire::nicks(&nicks).ok_or(No::Words)?;
                self.changed(team)?;
            }
            Ask::Out { team, person } => {
                let mine = self.may(team, who, Rank::Coach)?.rank;
                if self.one(team, person)?.rank >= mine {
                    return Err(No::NotAllowed);
                }
                self.take_out(team, person)?;
            }
            Ask::Matches { team, since } => self.matches(who, number, team, since)?,
            Ask::Put { team, key, what, card, size, .. } => return self.offer(who, team, &key, what, &card, size),
            Ask::Get { team, key, what } => {
                self.person(team, who)?;
                let entry = self.teams[&team].matches.get(&key).ok_or(No::NoSuchMatch)?;
                return match what {
                    What::Replay => Ok(Reply::File(self.file(team, &key, "replay"))),
                    What::Report if entry.report > 0 => Ok(Reply::File(self.file(team, &key, "report"))),
                    What::Report => Err(No::NoSuchMatch),
                };
            }
            Ask::Note { team, key, note } => {
                self.may(team, who, Rank::Captain)?;
                if note.len() > LONGEST_NOTE {
                    return Err(No::Words);
                }
                let revision = self.teams[&team].kept.revision + 1;
                let entry = self.teams.get_mut(&team).and_then(|team| team.matches.get_mut(&key)).ok_or(No::NoSuchMatch)?;
                (entry.note, entry.revision) = (note.trim().to_owned(), revision);
                self.save_match(team, &key)?;
                self.kept(team).revision = revision;
                self.changed(team)?;
            }
            Ask::Drop { team, key } => {
                let me = self.may(team, who, Rank::Player)?.clone();
                let entry = self.teams[&team].matches.get(&key).ok_or(No::NoSuchMatch)?;
                if entry.by != me.id && me.rank < Rank::Coach {
                    return Err(No::NotAllowed);
                }
                self.drop_match(team, &key);
                self.changed(team)?;
            }
            Ask::Ticket => {
                if self.teams_of(who).is_empty() {
                    return Err(No::NotAllowed);
                }
                self.tickets.retain(|_, at| at.elapsed() < TICKET);
                if self.tickets.len() >= 200 {
                    return Err(No::TooMany);
                }
                let ticket = format!("ticket-{}", hex(&invite::random::<16>()));
                self.tickets.insert(ticket.clone(), Instant::now());
                return Ok(Reply::Ticket(ticket));
            }
            Ask::Call { team, to, kind, room, map, game } => {
                let me = self.may(team, who, Rank::Player)?.id;
                // only an invitation, and one with a room in it: this text is what the others' programs connect to
                let is_room = room.len() <= 200 && room.parse::<invite::Invite>().is_ok_and(|invite| !invite.code.is_empty());
                if !is_room || map.chars().count() > 60 || super::wire::name(&map).is_none() && !map.is_empty() {
                    return Err(No::Words);
                }
                self.calls.retain(|(_, _, at)| at.elapsed() < CALL);
                if to.is_empty() || to.len() > self.rules.people || self.calls.iter().filter(|(call, ..)| call.team == team && call.from == me).count() >= CALLS {
                    return Err(No::TooMany);
                }
                self.last_call += 1;
                let call = Call { id: self.last_call, team, from: me, kind, room, map, game, at: now() };
                let people: Vec<(PersonId, AccountId)> = self.teams[&team].kept.people.iter().filter(|person| to.contains(&person.id) && person.id != me && person.account != 0).map(|person| (person.id, person.account)).collect();
                self.out.extend(people.iter().map(|(_, account)| (To::Account(*account), Tell::Called(call.clone()))));
                self.calls.push((call, people.into_iter().map(|(person, _)| person).collect(), Instant::now()));
            }
            Ask::Answer { call, yes } => {
                let found = self.calls.iter().position(|(one, ..)| one.id == call).ok_or(No::NoSuchMatch)?;
                let (team, from) = (self.calls[found].0.team, self.calls[found].0.from);
                let me = self.person(team, who)?.id;
                let waiting = &mut self.calls[found].1;
                let place = waiting.iter().position(|person| *person == me).ok_or(No::NoSuchMatch)?;
                waiting.remove(place);
                if let Some(account) = self.teams[&team].kept.people.iter().find(|person| person.id == from).map(|person| person.account) {
                    self.out.push((To::Account(account), Tell::Answered { call, by: me, yes }));
                }
            }
        }
        Ok(Reply::Done)
    }

    fn kept(&mut self, team: TeamId) -> &mut Kept {
        &mut self.teams.get_mut(&team).expect("looked for before").kept
    }
    fn one(&mut self, team: TeamId, person: PersonId) -> Result<&mut Person, No> {
        self.kept(team).people.iter_mut().find(|one| one.id == person).ok_or(No::NoSuchPerson)
    }
    fn changed(&mut self, team: TeamId) -> Result<(), No> {
        self.save_team(team)?;
        self.tell_team(team);
        Ok(())
    }
    fn free_code(&self) -> String {
        std::iter::repeat_with(invite::new_code).find(|code| self.teams.values().all(|team| team.kept.code != *code)).expect("a free code")
    }
    /// One changes himself; a coach those below him.
    fn may_change(&self, who: AccountId, team: TeamId, person: PersonId) -> Result<(), No> {
        let me = self.may(team, who, Rank::Player)?;
        let other = self.teams[&team].kept.people.iter().find(|one| one.id == person).ok_or(No::NoSuchPerson)?;
        if me.id == person || me.rank >= Rank::Coach && other.rank < me.rank { Ok(()) } else { Err(No::NotAllowed) }
    }
    fn make(&mut self, who: AccountId, name: &str, pass: &str) -> Result<(), No> {
        let name = super::wire::name(name).ok_or(No::Words)?;
        let known = self.account(who).is_some_and(|account| account.maker);
        if !known && !self.rules.pass.is_empty() && sum(pass.as_bytes()) != sum(self.rules.pass.as_bytes()) {
            return Err(No::Pass);
        }
        if self.teams.len() >= self.rules.teams || self.teams_of(who).len() >= TEAMS_OF_ONE {
            return Err(No::TooMany);
        }
        let account = self.account(who).cloned().ok_or(No::NotAllowed)?;
        let team = self.last_team + 1;
        std::fs::create_dir_all(self.folder(team)).map_err(|_| No::Failed)?;
        self.last_team = team;
        let owner = Person { id: 1, account: who, name: account.name, nicks: Vec::new(), rank: Rank::Owner, part: Part::None, joined: now(), here: false };
        let kept = Kept { name, code: self.free_code(), people: vec![owner], last_person: 1, revision: 0, gone: Vec::new() };
        self.teams.insert(team, Whole { kept, matches: HashMap::new(), used: 0 });
        self.settle(who)?;
        if let Some(account) = self.accounts.all.get_mut(&who) {
            account.maker = true;
        }
        self.save_accounts()?;
        self.changed(team)
    }
    fn add(&mut self, team: TeamId, account: AccountId, name: String, nicks: Vec<String>, rank: Rank, part: Part) -> Result<(), No> {
        let people = self.rules.people;
        let kept = self.kept(team);
        if kept.people.len() >= people {
            return Err(No::TooMany);
        }
        kept.last_person += 1;
        let id = kept.last_person;
        kept.people.push(Person { id, account, name, nicks, rank, part, joined: now(), here: false });
        Ok(())
    }
    fn join(&mut self, who: AccountId, code: &str, nicks: &[String]) -> Result<(), No> {
        let code = code.trim().to_ascii_uppercase();
        let team = self.teams.iter().find(|(_, team)| team.kept.code == code).map(|(id, _)| *id).ok_or(No::NoSuchTeam)?;
        let nicks = super::wire::nicks(nicks).ok_or(No::Words)?;
        if self.person(team, who).is_ok() {
            self.tell_team(team);
            return Ok(());
        }
        if self.teams_of(who).len() >= TEAMS_OF_ONE {
            return Err(No::TooMany);
        }
        let name = self.account(who).ok_or(No::NotAllowed)?.name.clone();
        // the coach has written him down before: he takes that place, whatever has been gathered there stays his
        let waiting = self.kept(team).people.iter_mut().find(|person| person.account == 0 && person.nicks.iter().any(|a| nicks.iter().any(|b| same_nick(a, b))));
        if let Some(person) = waiting {
            (person.account, person.name, person.joined) = (who, name, now());
            // what the coach has allowed him to be stays; more he does not get by a name anybody can claim
            person.rank = person.rank.min(Rank::Player);
        } else {
            self.add(team, who, name, nicks, Rank::Player, Part::None)?;
        }
        self.settle(who)?;
        self.changed(team)
    }
    fn rank(&mut self, who: AccountId, team: TeamId, person: PersonId, rank: Rank) -> Result<(), No> {
        let me = self.may(team, who, Rank::Coach)?.clone();
        let other = self.one(team, person)?.clone();
        if me.rank == Rank::Owner && person != me.id {
            if rank == Rank::Owner {
                // a team has one owner, and he has to be somebody
                if other.account == 0 {
                    return Err(No::NotAllowed);
                }
                self.one(team, me.id)?.rank = Rank::Coach;
            }
        } else if person == me.id || rank >= me.rank || other.rank >= me.rank {
            return Err(No::NotAllowed);
        }
        self.one(team, person)?.rank = rank;
        self.changed(team)
    }
    fn take_out(&mut self, team: TeamId, person: PersonId) -> Result<(), No> {
        let account = self.one(team, person)?.account;
        self.kept(team).people.retain(|one| one.id != person);
        // calls into a room of the team are not for him any more
        self.calls.iter_mut().filter(|(call, ..)| call.team == team).for_each(|(_, to, _)| to.retain(|one| *one != person));
        self.out.push((To::Account(account), Tell::Out(team)));
        self.changed(team)
    }
    fn close(&mut self, team: TeamId) -> Result<(), No> {
        // without this file the folder is no team any more, whatever happens to the rest
        std::fs::remove_file(self.folder(team).join("team.json")).map_err(|_| No::Failed)?;
        let _ = std::fs::remove_dir_all(self.folder(team));
        if let Some(whole) = self.teams.remove(&team) {
            self.out.extend(whole.kept.people.iter().filter(|person| person.account != 0).map(|person| (To::Account(person.account), Tell::Out(team))));
        }
        self.calls.retain(|(call, ..)| call.team != team);
        Ok(())
    }
    fn drop_match(&mut self, team: TeamId, key: &Key) {
        for ending in ["json", "card", "replay", "report"] {
            let _ = std::fs::remove_file(self.file(team, key, ending));
        }
        let Some(whole) = self.teams.get_mut(&team) else { return };
        if let Some(entry) = whole.matches.remove(key) {
            whole.used -= u64::from(entry.size) + u64::from(entry.report);
        }
        whole.kept.revision += 1;
        whole.kept.gone.push((hex(key), whole.kept.revision));
        let many = whole.kept.gone.len();
        whole.kept.gone.drain(..many.saturating_sub(GONE));
    }
    fn matches(&mut self, who: AccountId, number: u32, team: TeamId, since: u32) -> Result<(), No> {
        const AT_ONCE: usize = 400_000;
        self.person(team, who)?;
        let whole = &self.teams[&team];
        let upto = whole.kept.revision;
        let mut found: Vec<Match> = whole.matches.iter().filter(|(_, entry)| entry.revision > since).map(|(key, entry)| Match { key: *key, revision: entry.revision, gone: false, by: entry.by, added: entry.added, size: entry.size, report: entry.report, note: entry.note.clone(), card: entry.card.clone() }).collect();
        found.extend(whole.kept.gone.iter().filter(|(_, revision)| *revision > since).filter_map(|(key, revision)| {
            Some(Match { key: unhex(key)?, revision: *revision, gone: true, by: 0, added: 0, size: 0, report: 0, note: String::new(), card: Vec::new() })
        }));
        found.sort_by_key(|one| one.revision);
        let mut part = Vec::new();
        let mut bytes = 0;
        for one in found {
            bytes += one.card.len() + one.note.len() + 64;
            part.push(one);
            if bytes > AT_ONCE {
                self.out.push((To::Asker, Tell::Matches { to: number, team, matches: std::mem::take(&mut part), upto, last: false }));
                bytes = 0;
            }
        }
        self.out.push((To::Asker, Tell::Matches { to: number, team, matches: part, upto, last: true }));
        Ok(())
    }
    /// Whether this file is taken. It is asked again when all of it has come: others bring matches meanwhile.
    fn offer(&self, who: AccountId, team: TeamId, key: &Key, what: What, card: &[u8], size: u32) -> Result<Reply, No> {
        self.may(team, who, Rank::Player)?;
        let whole = &self.teams[&team];
        let entry = whole.matches.get(key);
        let longest = match what {
            What::Replay if entry.is_some() => return Err(No::Have),
            What::Replay if whole.kept.gone.iter().any(|(gone, _)| unhex(gone) == Some(*key)) => return Err(No::TakenOut),
            What::Replay if card.is_empty() || card.len() > LONGEST_CARD => return Err(No::Broken),
            What::Replay if whole.matches.len() >= self.rules.matches => return Err(No::Full),
            What::Replay => LONGEST_REPLAY,
            What::Report if entry.ok_or(No::NoSuchMatch)?.report > 0 => return Err(No::Have),
            What::Report => LONGEST_REPORT,
        };
        if size == 0 || size > longest {
            return Err(No::Broken);
        }
        let all: u64 = self.teams.values().map(|team| team.used).sum();
        if whole.used + u64::from(size) > self.rules.of_team || all + u64::from(size) > self.rules.of_all {
            return Err(No::Full);
        }
        Ok(Reply::Want)
    }
    /// The file has come whole and right (the connection has looked at its sum); it stands under `from`.
    pub fn put(&mut self, who: AccountId, team: TeamId, key: &Key, what: What, card: Vec<u8>, size: u32, from: &Path) -> Result<(), No> {
        self.offer(who, team, key, what, &card, size)?;
        let by = self.person(team, who)?.id;
        let ending = if what == What::Replay { "replay" } else { "report" };
        std::fs::rename(from, self.file(team, key, ending)).map_err(|_| No::Failed)?;
        let revision = self.teams[&team].kept.revision + 1;
        if what == What::Replay {
            write(&self.file(team, key, "card"), &card)?;
        }
        let whole = self.teams.get_mut(&team).expect("offered before");
        match what {
            What::Replay => {
                whole.matches.insert(*key, Entry { revision, by, added: now(), size, report: 0, note: String::new(), card });
            }
            What::Report => {
                let entry = whole.matches.get_mut(key).ok_or(No::NoSuchMatch)?;
                (entry.report, entry.revision) = (size, revision);
            }
        }
        whole.used += u64::from(size);
        whole.kept.revision = revision;
        // the match's own file is the last one written: without it the others are nothing
        self.save_match(team, key)?;
        self.changed(team)
    }
    /// A word that opens one room: it is used up by that.
    pub fn takes(&mut self, ticket: &str) -> bool {
        self.tickets.remove(ticket).is_some_and(|at| at.elapsed() < TICKET)
    }
    /// What a server that ended in the middle of something has left behind.
    pub fn sweep(&self) -> std::io::Result<()> {
        for file in std::fs::read_dir(&self.rules.folder)?.flatten() {
            if file.path().extension().is_some_and(|ending| ending == "part" || ending == "new") {
                std::fs::remove_file(file.path())?;
            }
        }
        for (id, whole) in &self.teams {
            let known: HashSet<String> = whole.matches.keys().map(|key| hex(key)).collect();
            for file in std::fs::read_dir(self.folder(*id))?.flatten() {
                let path = file.path();
                let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().to_owned();
                if path.extension().is_some_and(|ending| ending == "new") || unhex(&stem).is_some() && !known.contains(&stem) && !path.with_extension("json").exists() {
                    std::fs::remove_file(path)?;
                }
            }
        }
        Ok(())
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
