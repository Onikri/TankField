//! The page "Команда": teams on the server of the rooms (native/hots-room, team), their base of replays that fills itself from the game's folder, the
//! players by their nicks, and calls to play together. See docs/handover/teams.md.
mod base;
mod calls;
mod local;
mod numbers;
mod page;
mod people;
mod profile;

use crate::egui;
use crate::NativeApp;
use base::{Base, Key};
use hots_replay_card::Card;
use hots_room::invite::Invite;
use hots_room::team::client::{Client, News, Say};
use hots_room::team::wire::{self, AccountId, Ask, No, Rank, Team, TeamId, What};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub use page::page;

/// What of this computer's matches goes to a team by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Sync {
    on: bool,
    /// Matches played before are not taken; seconds since 1970.
    from: i64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    name: String,
    /// `HOST:PORT//FINGERPRINT`.
    server: String,
    /// Who one is for the server: made here, shown nowhere else.
    token: String,
    /// Somebody has begun to use teams on this computer: without that nothing is connected.
    on: bool,
    team: TeamId,
    sync: BTreeMap<TeamId, Sync>,
}
fn folder() -> PathBuf {
    crate::portable_state_root().join("teams")
}
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |at| at.as_secs() as i64)
}
struct Link {
    client: Client,
    news: Receiver<News>,
}
#[derive(Clone, Debug, PartialEq)]
enum State {
    Off,
    Goes,
    Here,
    Lost(String),
}
/// What is to be done with a match as soon as its file is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Then {
    Watch,
    /// The engine goes through it; the report then goes to the team.
    Analyze,
    /// Its report is opened, which somebody has made already.
    Report,
}
/// What the pages ask for; it is done when they are drawn.
enum Do {
    Ask(Ask),
    Open(Key),
    With(Key, Then),
    Fetch(Key, What),
    Profile(String),
    Call { to: Vec<wire::PersonId>, kind: wire::Kind },
    Sync(bool, i64),
    Copy(String),
    Name(String),
    Server(String),
    Team(TeamId),
    /// Into a team, with a connection if there is none yet.
    Enter(Ask),
}
pub struct Teams {
    kept: Kept,
    saved: Kept,
    link: Option<Link>,
    state: State,
    you: AccountId,
    teams: Vec<Team>,
    bases: HashMap<TeamId, Base>,
    local: local::Local,
    /// The match that goes to the server now, and those it did not want.
    sends: Option<(TeamId, Key)>,
    /// There was nothing to send then: it is not looked for in every picture.
    idle: Option<Instant>,
    moves: Option<(u32, u32)>,
    refused: HashMap<(TeamId, Key), No>,
    /// The team's place is full: nothing more is sent until the program begins anew or something is taken out.
    full: HashSet<TeamId>,
    fetches: HashSet<(TeamId, Key, What)>,
    then: Vec<(Key, Then)>,
    /// Reports that are being made here for the team, by the match.
    made: HashMap<Key, (TeamId, String)>,
    /// Files of the base that cannot be used: they are not asked for again.
    broken: HashSet<Key>,
    /// The server and the name of the connection there is.
    linked: Option<(String, String)>,
    looked: Instant,
    /// Grows whenever the server has told something: what was worked out before is worked out anew.
    turn: u64,
    /// Said above the page: the words, and whether it went well.
    said: Option<(String, bool, Instant)>,
    calls: calls::Calls,
    /// The word that opens the room, between two steps of a call.
    calls_word: String,
    page: page::Page,
}
impl Teams {
    pub fn new() -> Self {
        let mut kept: Kept = std::fs::read(folder().join("teams.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let saved = kept.clone();
        if kept.server.is_empty() {
            kept.server = crate::engine_room::known_server();
        }
        if kept.name.is_empty() {
            kept.name = crate::engine_room::own_name();
        }
        Self {
            kept,
            saved,
            link: None,
            state: State::Off,
            you: 0,
            teams: Vec::new(),
            bases: HashMap::new(),
            local: Default::default(),
            sends: None,
            idle: None,
            moves: None,
            refused: HashMap::new(),
            full: HashSet::new(),
            fetches: HashSet::new(),
            then: Vec::new(),
            turn: 0,
            made: HashMap::new(),
            broken: HashSet::new(),
            linked: None,
            looked: Instant::now(),
            said: None,
            calls: Default::default(),
            calls_word: String::new(),
            page: Default::default(),
        }
    }
    fn save(&mut self) {
        if self.kept != self.saved {
            self.saved = self.kept.clone();
            if let Ok(bytes) = serde_json::to_vec_pretty(&self.kept) {
                if let Err(error) = base::write(&folder().join("teams.json"), &bytes) {
                    crate::write_runtime_log(&format!("[TEAMS] teams.json: {error}"));
                }
            }
        }
    }
    fn says(&mut self, text: impl Into<String>, good: bool) {
        self.said = Some((text.into(), good, Instant::now()));
    }
    fn server(&self) -> Result<Invite, String> {
        let server: Invite = self.kept.server.trim().parse().map_err(|_| "Адрес сервера записан неверно: он выглядит как ИМЯ:ПОРТ//ОТПЕЧАТОК".to_owned())?;
        Ok(Invite { code: String::new(), ..server })
    }
    /// From here on the program is connected whenever it runs.
    fn connect(&mut self, context: &egui::Context) -> Result<(), String> {
        let server = self.server()?;
        let name = wire::name(&self.kept.name).ok_or("Напишите своё имя: его увидит команда")?;
        let token = match hex_token(&self.kept.token) {
            Some(token) => token,
            None => {
                let token: wire::Token = hots_room::invite::random();
                self.kept.token = hots_room::team::desk::hex(&token);
                token
            }
        };
        (self.kept.name, self.kept.on) = (name.clone(), true);
        self.linked = Some((self.kept.server.clone(), name.clone()));
        self.save();
        let (tell, news) = channel();
        let context = context.clone();
        let hears = Box::new(move |one| {
            let _ = tell.send(one);
            context.request_repaint();
        });
        self.link = Some(Link { client: Client::connect(server, token, name, hears), news });
        self.state = State::Goes;
        Ok(())
    }
    fn say(&self, say: Say) {
        if let Some(link) = &self.link {
            link.client.say(say);
        }
    }
    fn ask(&self, ask: Ask) {
        self.say(Say::Ask(ask));
    }
    /// The team the pages show.
    fn team(&self) -> Option<&Team> {
        self.teams.iter().find(|team| team.id == self.kept.team).or_else(|| self.teams.first())
    }
    fn me<'a>(&self, team: &'a Team) -> Option<&'a wire::Person> {
        team.people.iter().find(|person| person.account == self.you)
    }
    fn rank(&self) -> Rank {
        self.team().and_then(|team| self.me(team)).map_or(Rank::Guest, |me| me.rank)
    }
    fn base_file(&self, team: TeamId) -> PathBuf {
        // two servers may count their teams alike
        let print: String = self.kept.server.rsplit('/').next().unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).take(10).collect();
        folder().join(format!("base-{print}-{team}.bin"))
    }

    fn hear(&mut self) {
        let Some(link) = &self.link else { return };
        let all: Vec<News> = link.news.try_iter().collect();
        for news in all {
            self.idle = None;
            self.turn += u64::from(!matches!(news, News::Moves { .. }));
            match news {
                News::Here { you, teams } => {
                    self.state = State::Here;
                    self.you = you;
                    self.fetches.clear();
                    self.bases.values_mut().for_each(|base| base.asked = None);
                    self.teams.retain(|old| teams.iter().any(|new| new.id == old.id));
                    teams.into_iter().for_each(|team| self.now_is(team));
                    if let Some(first) = self.page.first.take() {
                        self.ask(first);
                    }
                }
                News::Lost(why) => {
                    self.state = State::Lost(why);
                    self.moves = None;
                }
                News::Team(team) => self.now_is(team),
                News::Out(team) => {
                    let name = self.teams.iter().find(|one| one.id == team).map(|one| one.name.clone());
                    self.teams.retain(|one| one.id != team);
                    self.bases.remove(&team);
                    self.kept.sync.remove(&team);
                    self.made.retain(|_, (of, _)| *of != team);
                    self.page.close();
                    let _ = std::fs::remove_file(self.base_file(team));
                    if let Some(name) = name {
                        self.says(format!("Вы больше не в команде «{name}»"), true);
                    }
                }
                News::Matches { team, matches, upto, last } => {
                    let file = self.base_file(team);
                    let Some(base) = self.bases.get_mut(&team) else { continue };
                    let is_new = !matches.is_empty();
                    base.take(matches);
                    if last {
                        (base.upto, base.is_whole) = (upto, true);
                        if is_new {
                            base.save(&file);
                        }
                    }
                }
                News::Moves { done, of, .. } => self.moves = Some((done, of)),
                News::Put { team, key, what, done } => {
                    if what == What::Replay {
                        (self.sends, self.moves) = (None, None);
                    }
                    match done {
                        Ok(()) | Err(No::Have) => {}
                        Err(No::Full) => drop(self.full.insert(team)),
                        Err(no) => drop(self.refused.insert((team, key), no)),
                    }
                }
                News::Got { team, key, what, file } => self.got(team, key, what, file),
                News::Ticket(pass) => self.calls.ticket(pass),
                News::Called(call) => self.calls.called(call),
                News::Answered { call, by, yes } => {
                    let who = self.teams.iter().find(|team| Some(team.id) == self.calls.team()).and_then(|team| team.people.iter().find(|person| person.id == by)).map_or("Игрок".to_owned(), |person| person.name.clone());
                    if self.calls.answered(call, by, yes) {
                        self.says(if yes { format!("{who} идёт к вам в комнату") } else { format!("{who} сейчас не может") }, yes);
                    }
                }
                News::Done(ask) => self.done(ask),
                News::No(ask, no) => {
                    match ask {
                        Ask::Ticket | Ask::Call { .. } => self.calls.failed(wire::words(no)),
                        Ask::Matches { team, .. } => self.bases.entry(team).or_default().asked = None,
                        // who came for a team and got none is not kept on the line
                        Ask::Join { .. } | Ask::Make { .. } if self.teams.is_empty() => self.kept.on = false,
                        _ => {}
                    }
                    self.says(wire::words(no), false);
                }
            }
        }
    }
    fn now_is(&mut self, team: Team) {
        let file = self.base_file(team.id);
        let base = self.bases.entry(team.id).or_insert_with(|| Base::read(&file));
        // the server has begun anew: what is known here is of another time
        if team.revision < base.upto {
            *base = Base::default();
        }
        base.is_whole |= team.revision == base.upto;
        if team.revision > base.upto && base.asked.is_none_or(|asked| asked < team.revision) {
            base.asked = Some(team.revision);
            let since = base.upto;
            self.ask(Ask::Matches { team: team.id, since });
        }
        if team.used < team.room {
            self.full.remove(&team.id);
        }
        match self.teams.iter_mut().find(|one| one.id == team.id) {
            Some(old) => *old = team,
            None => {
                self.teams.push(team);
                self.teams.sort_by_key(|team| team.id);
            }
        }
        if !self.teams.iter().any(|team| team.id == self.kept.team) {
            self.kept.team = self.teams[0].id;
        }
    }
    fn done(&mut self, ask: Ask) {
        let newest = self.teams.iter().map(|team| team.id).max();
        match ask {
            Ask::Make { .. } => {
                self.kept.team = newest.unwrap_or(0);
                let team = self.kept.team;
                if self.page.sends {
                    self.kept.sync.insert(team, Sync { on: true, from: now() - page::MONTH });
                }
                let nick = self.page.nick.trim().to_owned();
                if let Some(me) = self.team().and_then(|team| self.me(team)).filter(|_| !nick.is_empty()) {
                    self.ask(Ask::Nicks { team, person: me.id, nicks: vec![nick] });
                }
                self.page.joined();
                self.says("Команда создана. Код для входа: на вкладке «Состав»", true);
            }
            Ask::Join { .. } => {
                // the one that was not here before: the server has told of it already
                if let Some(team) = self.teams.iter().find(|team| !self.page.was_in.contains(&team.id)).map(|team| team.id) {
                    self.kept.team = team;
                    if self.page.sends {
                        self.kept.sync.insert(team, Sync { on: true, from: now() - page::MONTH });
                    }
                }
                self.page.joined();
                self.says("Вы в команде", true);
            }
            Ask::Note { .. } => self.says("Заметка сохранена", true),
            Ask::Drop { .. } => self.says("Матч удалён из базы команды", true),
            Ask::Call { .. } => self.calls.went(),
            _ => {}
        }
    }

    // ---- files
    /// The replay on this computer: the game's own one, or fetched before.
    fn replay(&self, key: &Key, card: &Card) -> Option<PathBuf> {
        let own = self.local.found.get(key).map(|found| found.path.clone()).filter(|path| path.is_file());
        own.or_else(|| Some(base::fetched(card, key)).filter(|path| path.is_file()))
    }
    /// The name its report goes by.
    fn report_name(&self, key: &Key, card: &Card) -> String {
        let own = self.local.found.get(key).and_then(|found| Some(found.path.file_stem()?.to_string_lossy().into_owned()));
        own.unwrap_or_else(|| base::file_name(card, key))
    }
    fn has_report(&self, key: &Key, card: &Card) -> bool {
        crate::analysis::run::report_of(&self.report_name(key, card)).is_file()
    }
    fn card(&self, team: TeamId, key: &Key) -> Option<Arc<Card>> {
        self.bases.get(&team)?.rows.get(key).map(|row| row.card.clone())
    }
    fn fetch(&mut self, team: TeamId, key: Key, what: What) {
        if self.state == State::Here && self.fetches.insert((team, key, what)) {
            self.say(Say::Get { team, key, what });
        }
    }
    fn got(&mut self, team: TeamId, key: Key, what: What, file: Result<Vec<u8>, No>) {
        self.fetches.remove(&(team, key, what));
        let Some(card) = self.card(team, &key) else { return };
        let kept = file.map_err(|no| wire::words(no).to_owned()).and_then(|bytes| match what {
            What::Replay => base::keep_replay(&card, &key, bytes).map(drop),
            What::Report => base::keep_report(&self.report_name(&key, &card), &bytes),
        });
        if let Err(why) = kept {
            self.then.retain(|(one, _)| *one != key);
            // asked once more it would be the same: the page goes on without it
            self.page.broken.insert((key, what));
            self.broken.insert(key);
            self.says(why, false);
        }
    }
    /// The next match of this computer that a team has not got yet.
    fn send_the_next(&mut self) {
        if self.sends.is_some() || self.state != State::Here || self.idle.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let mut next: Option<(TeamId, &local::Found)> = None;
        for team in &self.teams {
            let Some(sync) = self.kept.sync.get(&team.id).filter(|sync| sync.on) else { continue };
            let Some(base) = self.bases.get(&team.id).filter(|base| base.is_whole) else { continue };
            if self.full.contains(&team.id) {
                continue;
            }
            for found in self.local.found.values() {
                let is_wanted = found.card.time_utc.is_some_and(|at| at >= sync.from) && !base.rows.contains_key(&found.key) && !self.refused.contains_key(&(team.id, found.key));
                let is_newer = next.is_none_or(|(_, other)| found.card.time_utc > other.card.time_utc);
                if is_wanted && is_newer && !base::ours(team, &found.card).is_empty() {
                    next = Some((team.id, found));
                }
            }
        }
        let Some((team, found)) = next else {
            self.idle = Some(Instant::now());
            return;
        };
        let (key, card) = (found.key, base::pack_card(&found.card));
        match std::fs::read(&found.path) {
            Ok(file) if file.starts_with(wire::REPLAY) && file.len() <= wire::LONGEST_REPLAY as usize && card.len() <= wire::LONGEST_CARD => {
                self.say(Say::Put { team, key, what: What::Replay, card, file: Arc::new(file) });
                self.sends = Some((team, key));
            }
            _ => drop(self.refused.insert((team, key), No::Broken)),
        }
    }
    /// So many matches of this computer are still to go to this team.
    fn waiting(&self, team: &Team) -> usize {
        let (Some(sync), Some(base)) = (self.kept.sync.get(&team.id).filter(|sync| sync.on), self.bases.get(&team.id)) else { return 0 };
        let is_wanted = |found: &&local::Found| found.card.time_utc.is_some_and(|at| at >= sync.from) && !base.rows.contains_key(&found.key) && !self.refused.contains_key(&(team.id, found.key)) && !base::ours(team, &found.card).is_empty();
        self.local.found.values().filter(is_wanted).count()
    }
    /// A report that was made here goes to the team, so nobody has to make it again.
    fn send_reports(&mut self) {
        if self.looked.elapsed() < Duration::from_secs(3) || self.state != State::Here {
            return;
        }
        self.looked = Instant::now();
        let ready: Vec<(Key, TeamId, String)> = self.made.iter().filter(|(_, (_, name))| crate::analysis::run::report_of(name).is_file() && crate::analysis::run::picture_of(name).is_file()).map(|(key, (team, name))| (*key, *team, name.clone())).collect();
        for (key, team, name) in ready {
            self.made.remove(&key);
            let is_missing = self.bases.get(&team).and_then(|base| base.rows.get(&key)).is_some_and(|row| row.about.report == 0);
            if let Some(file) = base::pack_report(&name).filter(|file| is_missing && file.len() <= wire::LONGEST_REPORT as usize) {
                self.say(Say::Put { team, key, what: What::Report, card: Vec::new(), file: Arc::new(file) });
            }
        }
    }
    pub fn report(&self) -> serde_json::Value {
        let team = self.team();
        serde_json::json!({
            "state": format!("{:?}", self.state), "you": self.you, "teams": self.teams.len(),
            "team": team.map(|team| serde_json::json!({ "id": team.id, "code": team.code, "revision": team.revision, "people": team.people.iter().map(|one| serde_json::json!([one.id, format!("{:?}", one.rank), format!("{:?}", one.part), one.nicks.len(), one.here])).collect::<Vec<_>>() })),
            "matches": team.and_then(|team| self.bases.get(&team.id)).map(|base| base.rows.len()), "reports": team.and_then(|team| self.bases.get(&team.id)).map(|base| base.rows.values().filter(|row| row.about.report > 0).count()),
            "local": self.local.found.len(), "left": self.local.left, "waiting": team.map(|team| self.waiting(team)), "refused": self.refused.len(), "fetches": self.fetches.len(),
            "said": self.said.as_ref().map(|said| &said.0), "calls": self.calls.report(), "page": self.page.report(),
        })
    }
}
fn hex_token(text: &str) -> Option<wire::Token> {
    let (a, b) = (text.get(..32)?, text.get(32..)?);
    let (a, b) = (hots_room::team::desk::unhex(a)?, hots_room::team::desk::unhex(b)?);
    [a, b].concat().try_into().ok()
}

/// Every picture, whatever page is shown.
pub fn go_on(context: &egui::Context, app: &mut NativeApp) {
    let Some(mut teams) = app.teams.take() else { return };
    if teams.kept.on && teams.link.is_none() && teams.state == State::Off {
        if let Err(why) = teams.connect(context) {
            teams.state = State::Lost(why);
        }
    }
    if teams.link.is_some() || app.workspace == crate::Workspace::Team {
        let wakes = context.clone();
        teams.local.begin(folder().join("replays.json"), move || wakes.request_repaint());
    }
    if teams.local.poll() {
        teams.idle = None;
    }
    teams.hear();
    teams.send_the_next();
    teams.send_reports();
    // the files that were waited for are here
    for (key, then) in std::mem::take(&mut teams.then) {
        let Some((team, card)) = teams.bases.iter().find_map(|(team, base)| Some((*team, base.rows.get(&key)?.card.clone()))) else { continue };
        let name = teams.report_name(&key, &card);
        let path = teams.replay(&key, &card);
        match (then, path) {
            (Then::Report, path) if crate::analysis::run::report_of(&name).is_file() => {
                match crate::analysis::outside::open(app, &name, &path.clone().unwrap_or_else(|| base::fetched(&card, &key)), &card) {
                    Ok(()) => app.workspace = crate::Workspace::Analysis,
                    Err(why) => teams.says(why, false),
                }
                // its moments are shown in the replay: that is fetched meanwhile
                if path.is_none() {
                    teams.fetch(team, key, What::Replay);
                }
            }
            (Then::Watch, Some(path)) => {
                if app.engine.is_some() {
                    app.workspace = crate::Workspace::Replay;
                    crate::engine_ui::open(app, &path);
                } else if let Some(why) = &app.engine_error {
                    teams.says(why.clone(), false);
                } else {
                    teams.then.push((key, then)); // the engine starts first
                    context.request_repaint();
                }
            }
            (Then::Analyze, Some(path)) => match crate::analysis::outside::ask(app, &path) {
                Ok(name) => drop(teams.made.insert(key, (team, name))),
                Err(why) => teams.says(why, false),
            },
            (then, _) => teams.then.push((key, then)),
        }
    }
    calls::go_on(context, app, &mut teams);
    teams.save();
    app.teams = Some(teams);
}

/// Lines of the automation: `team name|server|connect|make|join|guess|nick|own|sync|ask|call|accept|refuse ... and those of the page (page.rs)`.
pub fn automation(app: &mut NativeApp, words: &str) -> Result<(), String> {
    let mut teams = app.teams.take().ok_or("no teams")?;
    let (what, rest) = words.trim().split_once(' ').unwrap_or((words.trim(), ""));
    let done = teams.automation(app, what, rest.trim());
    app.teams = Some(teams);
    done
}
impl Teams {
    fn automation(&mut self, app: &mut NativeApp, what: &str, rest: &str) -> Result<(), String> {
        let context = app.engine.as_ref().map(|engine| engine.context()).or_else(|| self.page.context.clone());
        let team = self.team().map(|team| team.id);
        let mine = self.team().and_then(|team| self.me(team)).map(|me| me.id);
        let of_team = || team.ok_or("no team");
        match what {
            "" => app.workspace = crate::Workspace::Team,
            "report" => {} // it is told anyway
            "name" => self.kept.name = rest.to_owned(),
            "server" => self.kept.server = std::fs::read_to_string(rest).map_or_else(|_| rest.to_owned(), |text| text.trim().to_owned()),
            "connect" => self.connect(&context.ok_or("no picture yet")?)?,
            // who plays here, so that the trials need not write it anywhere
            "guess" => self.page.nick = self.local.own_nick().ok_or("nobody plays here often enough")?,
            "make" => {
                let (pass, name) = rest.split_once(' ').ok_or("a word and a name")?;
                self.ask(Ask::Make { name: name.to_owned(), pass: pass.to_owned() });
            }
            "join" => {
                let mut words = rest.split(' ');
                let code = words.next().unwrap_or_default().to_owned();
                self.page.was_in = self.teams.iter().map(|team| team.id).collect();
                self.ask(Ask::Join { code, nicks: words.map(str::to_owned).collect() });
            }
            "nick" => self.ask(Ask::Nicks { team: of_team()?, person: mine.ok_or("not in it")?, nicks: rest.split(' ').map(str::to_owned).collect() }),
            // the one who has played here the most, without writing his name anywhere
            "own" => self.ask(Ask::Nicks { team: of_team()?, person: mine.ok_or("not in it")?, nicks: self.local.own_nick().into_iter().collect() }),
            "sync" => drop(self.kept.sync.insert(of_team()?, Sync { on: rest != "off", from: rest.parse().unwrap_or(0) })),
            "ask" => match rest.split(' ').collect::<Vec<_>>()[..] {
                ["code"] => self.ask(Ask::NewCode { team: of_team()? }),
                _ => return Err(format!("team ask {rest}?")),
            },
            "accept" => self.calls.answer(true),
            "refuse" => self.calls.answer(false),
            "call" => {
                let mut words = rest.split(' ');
                let kind = match words.next() {
                    Some("duel") => wire::Kind::Duel,
                    Some("match") => wire::Kind::Match,
                    _ => wire::Kind::Training,
                };
                let map = words.next().unwrap_or(crate::engine_training::DEFAULT).to_owned();
                let team = self.team().ok_or("no team")?;
                let to = team.people.iter().filter(|person| person.here && person.account != self.you).map(|person| person.id).collect();
                self.calls.begin(team.id, to, kind, map);
            }
            _ => {
                let acts = self.page_automation(what, rest)?;
                self.act(app, acts);
            }
        }
        Ok(())
    }
    fn act(&mut self, _app: &mut NativeApp, acts: Vec<Do>) {
        for act in acts {
            let team = self.team().map(|team| team.id).unwrap_or(0);
            match act {
                Do::Ask(ask) => self.ask(ask),
                Do::Open(key) => self.page.open(key),
                Do::With(key, then) => {
                    let Some(card) = self.card(team, &key) else { continue };
                    let (what, is_here) = match then {
                        Then::Report => (What::Report, self.has_report(&key, &card)),
                        Then::Watch | Then::Analyze => (What::Replay, self.replay(&key, &card).is_some()),
                    };
                    if !is_here {
                        if self.state != State::Here {
                            self.says("Нет связи с сервером команд: файл не скачать", false);
                            continue;
                        }
                        self.fetch(team, key, what);
                    }
                    if !self.then.contains(&(key, then)) {
                        self.then.push((key, then));
                    }
                }
                Do::Fetch(key, what) => self.fetch(team, key, what),
                Do::Profile(nick) => self.page.profile(nick),
                Do::Call { to, kind } => self.calls.choose(team, to, kind),
                Do::Sync(on, from) => {
                    self.kept.sync.insert(team, Sync { on, from });
                    self.idle = None;
                    self.local.look();
                }
                Do::Copy(text) => {
                    if let Some(context) = &self.page.context {
                        context.copy_text(text);
                        self.says("Скопировано", true);
                    }
                }
                Do::Name(name) => self.kept.name = name,
                Do::Server(server) => self.kept.server = server.trim().to_owned(),
                Do::Team(team) => {
                    self.kept.team = team;
                    self.page.close();
                }
                Do::Enter(ask) => self.enter(ask),
            }
        }
    }
    fn enter(&mut self, ask: Ask) {
        self.page.was_in = self.teams.iter().map(|team| team.id).collect();
        // another server, another name, or no line at all
        let is_same = self.state == State::Here && self.linked.as_ref() == Some(&(self.kept.server.clone(), self.kept.name.trim().to_owned()));
        if is_same {
            return self.ask(ask);
        }
        let Some(context) = self.page.context.clone() else { return };
        self.page.first = Some(ask);
        if let Err(why) = self.connect(&context) {
            self.page.first = None;
            self.says(why, false);
        }
    }
    fn page_broken(&self, key: &Key) -> bool {
        self.broken.contains(key)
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
