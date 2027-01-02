//! The page itself: into a team, its matches, one match with all ten players, the table of the players. The people of the team are in people.rs, one
//! player in profile.rs.
use super::base::{self, Key, Outcome, Row};
use super::numbers::{Game, Metric, Sum};
use super::people::Edit;
use super::profile::Profile;
use super::{now, Do, State, Sync, Teams, Then};
use crate::analysis::outside::Heads;
use crate::analysis::{line, run, Progress};
use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::theme::Palette;
use crate::ui::{self, kit};
use crate::{hero_catalog, NativeApp};
use egui_phosphor::regular as icons;
use hots_replay_card::{Card, Mode, Player};
use hots_room::team::wire::{self, Ask, Kind, Rank, Team, TeamId, What};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

const WIDTH: f32 = 1180.0;
pub const DAY: i64 = 24 * 60 * 60;
pub const MONTH: i64 = 30 * DAY;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Matches,
    Players,
    People,
}
/// What the table of the players is sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum By {
    Nick,
    Games,
    Share,
    Of(Metric),
    Last,
}
/// Something that was worked out for these conditions and stands as long as they do.
pub struct Memo<K, V>(Option<(K, Rc<V>)>);
impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Self(None)
    }
}
impl<K: PartialEq, V> Memo<K, V> {
    pub fn of(&mut self, key: K, make: impl FnOnce() -> V) -> Rc<V> {
        if let Some((known, value)) = &self.0 {
            if *known == key {
                return value.clone();
            }
        }
        let value = Rc::new(make());
        self.0 = Some((key, value.clone()));
        value
    }
}
/// One of the players of the base: a person of the team with all his nicks, or anybody else by one.
#[derive(Clone, PartialEq)]
pub struct Who {
    pub title: String,
    pub nicks: Vec<String>,
    pub person: Option<wire::PersonId>,
}
impl Who {
    pub fn of(team: &Team, nick: &str) -> Self {
        let person = team.people.iter().find(|person| person.name == nick && !person.nicks.is_empty() || person.nicks.iter().any(|one| wire::same_nick(one, nick)));
        match person {
            Some(person) => Self { title: person.name.clone(), nicks: person.nicks.clone(), person: Some(person.id) },
            None => Self { title: nick.to_owned(), nicks: vec![nick.to_owned()], person: None },
        }
    }
    pub fn place(&self, card: &Card) -> Option<usize> {
        card.players.iter().position(|player| self.nicks.iter().any(|nick| base::is_nick(player, nick)))
    }
}
struct Counted {
    nick: String,
    who: Option<wire::PersonId>,
    all: Sum,
    /// His heroes, the most played first.
    heroes: Vec<(Option<String>, String)>,
}
enum Line {
    /// The matches of this one come below.
    Nick(String, usize, Option<f64>),
    Match(Key),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    In,
    New,
}
pub struct Page {
    pub tab: Tab,
    pub context: Option<egui::Context>,
    /// The teams there were before one more was entered.
    pub was_in: Vec<TeamId>,
    /// Who enters lets his matches go to the team.
    pub sends: bool,
    pub broken: HashSet<(Key, What)>,
    /// Goes to the server as soon as it is there.
    pub first: Option<Ask>,
    pub heads: Heads,
    /// The page to enter one more team, over the team there is.
    pub enters: bool,
    way: Way,
    code: String,
    title: String,
    pass: String,
    pub nick: String,
    is_guessed: bool,
    search: String,
    mode: Option<Mode>,
    by_nick: bool,
    open: Option<Key>,
    note: Option<String>,
    sort: (By, bool),
    everybody: bool,
    since: Option<i64>,
    pub profile: Option<Profile>,
    pub edit: Edit,
    lines: Memo<(TeamId, u64, String, Option<Mode>, bool), Vec<Line>>,
    table: Memo<(TeamId, u64, String, Option<Mode>, Option<i64>, bool, By, bool), Vec<Counted>>,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            tab: Tab::Matches,
            context: None,
            was_in: Vec::new(),
            sends: true,
            broken: HashSet::new(),
            first: None,
            heads: Heads::default(),
            enters: false,
            way: Way::In,
            code: String::new(),
            title: String::new(),
            pass: String::new(),
            nick: String::new(),
            is_guessed: false,
            search: String::new(),
            mode: None,
            by_nick: false,
            open: None,
            note: None,
            sort: (By::Games, true),
            everybody: false,
            since: None,
            profile: None,
            edit: Edit::default(),
            lines: Memo::default(),
            table: Memo::default(),
        }
    }
}
impl Page {
    pub fn open(&mut self, key: Key) {
        (self.open, self.note) = (Some(key), None);
    }
    pub fn close(&mut self) {
        (self.open, self.note, self.profile) = (None, None, None);
        self.edit = Edit::default();
    }
    pub fn profile(&mut self, nick: String) {
        (self.open, self.note) = (None, None);
        self.profile = Some(Profile::of(nick));
    }
    pub fn joined(&mut self) {
        (self.enters, self.code, self.title, self.pass) = (false, String::new(), String::new(), String::new());
        self.tab = Tab::Matches;
        self.close();
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "tab": format!("{:?}", self.tab), "open": self.open.is_some(), "profile": self.profile.as_ref().map(Profile::report), "enters": self.enters })
    }
}
/// Who he is on the net: with the number behind his name, when the replay knows it.
pub fn full_nick(player: &Player) -> &str {
    player.battle_tag.as_deref().unwrap_or(&player.nick)
}
pub fn short_nick(nick: &str) -> &str {
    nick.split('#').next().unwrap_or(nick)
}
pub fn hero_name(player: &Player) -> String {
    let known = player.unit.as_deref().map_or(0, hero_catalog::index_by_unit_type);
    hero_catalog::hero(known).map_or_else(|| player.hero.clone(), |hero| hero.name.to_owned())
}
pub fn matches_word(many: usize) -> &'static str {
    match (many % 10, many % 100) {
        (_, 11..=14) => "матчей",
        (1, _) => "матч",
        (2..=4, _) => "матча",
        _ => "матчей",
    }
}
pub fn part_name(part: wire::Part) -> &'static str {
    match part {
        wire::Part::None => "Без роли",
        wire::Part::Tank => "Танк",
        wire::Part::Bruiser => "Боец",
        wire::Part::Melee => "Ближний урон",
        wire::Part::Ranged => "Дальний урон",
        wire::Part::Healer => "Лекарь",
        wire::Part::Support => "Поддержка",
        wire::Part::Flex => "Универсал",
    }
}
pub fn outcome_look(outcome: Outcome, p: &Palette) -> (&'static str, Color32) {
    match outcome {
        Outcome::Won => ("Победа", p.success),
        Outcome::Lost => ("Поражение", p.danger),
        Outcome::Within => ("Между своими", p.accent),
        Outcome::Unknown => ("Итог неизвестен", p.text_tertiary),
    }
}
/// The matches of the base, the newest first.
fn sorted(teams: &Teams, team: &Team) -> Vec<Key> {
    let mut all: Vec<(&Key, &Row)> = teams.bases.get(&team.id).into_iter().flat_map(|base| &base.rows).collect();
    all.sort_by(|a, b| b.1.card.time_utc.cmp(&a.1.card.time_utc).then_with(|| a.0.cmp(b.0)));
    all.into_iter().map(|(key, _)| *key).collect()
}
fn is_sought(card: &Card, needle: &str) -> bool {
    let has = |text: &str| text.to_lowercase().contains(needle);
    needle.is_empty() || has(&card.map) || card.players.iter().any(|player| has(full_nick(player)) || has(&player.hero) || has(&hero_name(player)))
}

pub fn page(context: &egui::Context, app: &mut NativeApp) {
    let p = ui::palette_of(app);
    let Some(mut teams) = app.teams.take() else { return };
    let mut page = std::mem::take(&mut teams.page);
    page.context = Some(context.clone());
    let mut acts = Vec::new();
    egui::CentralPanel::default().frame(egui::Frame::new().fill(p.base).inner_margin(egui::Margin { left: 18, right: 18, top: 6, bottom: 10 })).show(context, |ui| {
        let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
        let inside = Rect::from_min_max(ui.max_rect().min + Vec2::new(side, 0.0), ui.max_rect().max - Vec2::new(side, 0.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside));
        match teams.team().cloned() {
            Some(team) if !page.enters => page.of_a_team(&mut ui, app, &teams, &team, &p, &mut acts),
            _ => page.into_a_team(&mut ui, &teams, &p, &mut acts),
        }
    });
    if let Some((text, good, at)) = &teams.said {
        const STANDS: Duration = Duration::from_secs(6);
        if at.elapsed() < STANDS {
            let (icon, color) = if *good { (icons::CHECK_CIRCLE, p.success) } else { (icons::WARNING_CIRCLE, p.warning) };
            egui::Area::new(egui::Id::new("team said")).order(egui::Order::Foreground).interactable(false).anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0)).show(context, |ui| {
                kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icon).size(18.0).color(color));
                        ui.label(RichText::new(text).size(13.5).color(p.text));
                    });
                });
            });
            context.request_repaint_after(STANDS - at.elapsed().min(STANDS));
        }
    }
    teams.page = page;
    teams.act(app, acts);
    app.teams = Some(teams);
}
fn card(ui: &mut egui::Ui, p: &Palette, width: f32, inside: impl FnOnce(&mut egui::Ui)) {
    kit::layer_frame(p).inner_margin(egui::Margin::same(20)).show(ui, |ui| {
        ui.set_width(width - 40.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        inside(ui);
    });
}
pub fn field(ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str, secret: bool) -> egui::Response {
    let p = kit::pal(ui);
    ui.label(RichText::new(label).size(12.5).color(p.text_secondary));
    ui.add(egui::TextEdit::singleline(text).hint_text(hint).password(secret).desired_width(f32::INFINITY).margin(Vec2::new(10.0, 7.0)).char_limit(200))
}

impl Page {
    // ---- into a team
    fn into_a_team(&mut self, ui: &mut egui::Ui, teams: &Teams, p: &Palette, acts: &mut Vec<Do>) {
        if !self.is_guessed && teams.local.is_read {
            self.is_guessed = true;
            if self.nick.is_empty() {
                self.nick = teams.local.own_nick().unwrap_or_default();
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if self.enters && kit::icon_button(ui, icons::ARROW_LEFT, false, true, "Назад к команде", None).clicked() {
                self.enters = false;
            }
            ui.label(kit::semibold("Команда", 28.0).color(p.text));
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Общая база реплеев, профиль каждого игрока и приглашения сыграть вместе.").size(13.5).color(p.text_secondary));
        ui.add_space(16.0);
        if let State::Lost(why) = &teams.state {
            kit::info_bar(ui, p.warning, icons::WIFI_SLASH, "Нет связи с сервером", why);
            ui.add_space(10.0);
        }
        let wide = 560.0_f32.min(ui.available_width());
        card(ui, p, wide, |ui| {
            kit::segmented(ui, "team way", &mut self.way, &[(Way::In, "Войти по коду", None), (Way::New, "Создать команду", None)]);
            ui.add_space(4.0);
            let mut name = teams.kept.name.clone();
            if field(ui, "Ваше имя в команде", &mut name, "как вас будут видеть", false).changed() {
                acts.push(Do::Name(name.clone()));
            }
            let hint = if teams.local.is_read { "Ник или Ник#12345" } else { "ищу в ваших реплеях…" };
            field(ui, "Ваш ник в игре", &mut self.nick, hint, false);
            match self.way {
                Way::In => field(ui, "Код команды", &mut self.code, "его даёт тренер или капитан", false),
                Way::New => {
                    field(ui, "Название команды", &mut self.title, "", false);
                    field(ui, "Пароль сервера", &mut self.pass, "его знает владелец сервера", true)
                }
            };
            egui::CollapsingHeader::new(RichText::new("Сервер").size(12.5).color(p.text_secondary)).id_salt("team server").default_open(teams.kept.server.is_empty()).show(ui, |ui| {
                let mut server = teams.kept.server.clone();
                if ui.add(egui::TextEdit::singleline(&mut server).hint_text("ИМЯ:ПОРТ//ОТПЕЧАТОК").desired_width(f32::INFINITY).margin(Vec2::new(10.0, 7.0)).char_limit(200)).changed() {
                    acts.push(Do::Server(server));
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                kit::toggle_switch(ui, &mut self.sends);
                ui.label(RichText::new("Отправлять мои реплеи в базу команды").size(13.5).color(p.text));
            });
            ui.label(RichText::new("Матчи за последние 30 дней и все новые, где есть этот ник. Их увидит вся команда. Папка игры только читается, выключить можно в любой момент.").size(12.0).color(p.text_tertiary));
            ui.add_space(6.0);
            let nick: Vec<String> = Some(self.nick.trim().to_owned()).filter(|nick| !nick.is_empty()).into_iter().collect();
            let ready = !teams.kept.name.trim().is_empty() && !teams.kept.server.trim().is_empty();
            let (label, ask) = match self.way {
                Way::In => ("Войти", Some(self.code.trim()).filter(|code| !code.is_empty()).map(|code| Ask::Join { code: code.to_owned(), nicks: nick })),
                Way::New => ("Создать", Some(self.title.trim()).filter(|title| !title.is_empty()).map(|title| Ask::Make { name: title.to_owned(), pass: self.pass.trim().to_owned() })),
            };
            let goes = self.first.is_some() && matches!(teams.state, State::Goes);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(ready && ask.is_some() && !goes, |ui| {
                    if kit::button(ui, Some(icons::SIGN_IN), label, true).clicked() {
                        acts.extend(ask.map(Do::Enter));
                    }
                });
                if goes {
                    ui.spinner();
                    ui.label(RichText::new("Соединяюсь…").size(13.0).color(p.text_secondary));
                }
            });
        });
    }

    // ---- a team
    fn of_a_team(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, teams: &Teams, team: &Team, p: &Palette, acts: &mut Vec<Do>) {
        self.header(ui, teams, team, p, acts);
        ui.add_space(10.0);
        if let Some(key) = self.open {
            match teams.bases.get(&team.id).and_then(|base| base.rows.get(&key)) {
                Some(row) => return self.of_a_match(ui, app, teams, team, &key, row, p, acts),
                None => self.close(),
            }
        }
        if let Some(mut profile) = self.profile.take() {
            if profile.show(ui, app, teams, team, self, p, acts) && self.profile.is_none() {
                self.profile = Some(profile);
            }
            return;
        }
        match self.tab {
            Tab::Matches => self.matches(ui, app, teams, team, p, acts),
            Tab::Players => self.players(ui, app, teams, team, p, acts),
            Tab::People => super::people::show(ui, self, teams, team, p, acts),
        }
    }
    fn header(&mut self, ui: &mut egui::Ui, teams: &Teams, team: &Team, p: &Palette, acts: &mut Vec<Do>) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let title = ui.add(egui::Label::new(kit::semibold(format!("{} {}", team.name, icons::CARET_DOWN), 26.0).color(p.text)).sense(Sense::click()).truncate()).on_hover_cursor(egui::CursorIcon::PointingHand);
            egui::Popup::menu(&title).show(|ui| {
                ui.set_width(260.0);
                for one in &teams.teams {
                    if kit::menu_item(ui, if one.id == team.id { icons::CHECK } else { icons::USERS_THREE }, &one.name, None, true).clicked() {
                        acts.push(Do::Team(one.id));
                        ui.close();
                    }
                }
                ui.separator();
                if kit::menu_item(ui, icons::PLUS, "Войти в другую или создать", None, true).clicked() {
                    (self.enters, self.was_in) = (true, teams.teams.iter().map(|one| one.id).collect());
                    ui.close();
                }
            });
            ui.add_space(14.0);
            let mut tab = self.tab;
            if kit::segmented(ui, "team tab", &mut tab, &[(Tab::Matches, "Матчи", None), (Tab::Players, "Игроки", None), (Tab::People, "Состав", None)]) || tab != self.tab {
                self.tab = tab;
                self.close();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let others = team.people.iter().filter(|person| person.here && person.account != teams.you).count();
                if kit::button(ui, Some(icons::PAPER_PLANE_TILT), "Позвать играть", true).clicked() {
                    let to = team.people.iter().filter(|person| person.here && person.account != teams.you).map(|person| person.id).collect();
                    acts.push(Do::Call { to, kind: if others == 1 { Kind::Duel } else { Kind::Training } });
                }
                ui.add_space(10.0);
                let (text, color) = match &teams.state {
                    State::Here if others == 0 => ("Кроме вас никого в сети".to_owned(), p.text_tertiary),
                    State::Here => (format!("В сети ещё {others}"), p.success),
                    State::Goes | State::Off => ("Соединяюсь…".to_owned(), p.text_tertiary),
                    State::Lost(_) => ("Нет связи".to_owned(), p.warning),
                };
                let told = ui.label(RichText::new(text).size(13.0).color(p.text_secondary));
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, color);
                if let State::Lost(why) = &teams.state {
                    told.on_hover_text(why);
                }
            });
        });
        let waiting = teams.waiting(team);
        let base = teams.bases.get(&team.id);
        let many = base.map_or(0, |base| base.rows.len());
        let mut words = format!("{many} {} в базе", matches_word(many));
        if base.is_some_and(|base| !base.is_whole) && teams.state == State::Here {
            words = "Получаю базу матчей…".to_owned();
        }
        if teams.full.contains(&team.id) {
            words += "  ·  место на сервере закончилось, новые матчи не отправляются";
        } else if waiting > 0 && teams.state == State::Here {
            words += &format!("  ·  отправляю ваши: осталось {waiting}");
            if let Some((done, of)) = teams.moves.filter(|(_, of)| *of > 0) {
                words += &format!(" ({} %)", u64::from(done) * 100 / u64::from(of));
            }
        } else if teams.local.left > 0 {
            words += &format!("  ·  читаю ваши реплеи: осталось {}", teams.local.left);
        } else if !teams.kept.sync.get(&team.id).is_some_and(|sync| sync.on) {
            words += "  ·  ваши реплеи не отправляются, включить можно на вкладке «Состав»";
        }
        ui.label(RichText::new(words).size(12.5).color(p.text_secondary));
    }
    fn modes(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("team mode").width(170.0).selected_text(self.mode.map_or("Все режимы", base::mode_name)).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.mode, None, "Все режимы");
            for mode in base::MODES {
                ui.selectable_value(&mut self.mode, Some(mode), base::mode_name(mode));
            }
        });
    }

    // ---- the matches
    fn matches(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, teams: &Teams, team: &Team, p: &Palette, acts: &mut Vec<Do>) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(format!("{}  Ник, герой или карта", icons::MAGNIFYING_GLASS)).desired_width(260.0).margin(Vec2::new(10.0, 7.0)));
            kit::segmented(ui, "team matches by", &mut self.by_nick, &[(false, "По дате", None), (true, "По никам", None)]);
            self.modes(ui);
        });
        ui.add_space(8.0);
        let needle = self.search.trim().to_lowercase();
        let (mode, by_nick) = (self.mode, self.by_nick);
        let lines = self.lines.of((team.id, teams.turn, needle.clone(), mode, by_nick), || lines(teams, team, &needle, mode, by_nick));
        let Some(base) = teams.bases.get(&team.id) else { return };
        if lines.is_empty() {
            let text = if !base.rows.is_empty() {
                "Ничего не нашлось. Попробуйте другой ник или режим."
            } else if team.people.iter().all(|person| person.nicks.is_empty()) {
                "Укажите на вкладке «Состав», под какими никами играют люди команды: по ним находятся их матчи."
            } else {
                "Матчей пока нет. Они появятся сами, когда кто-нибудь из команды сыграет или включит отправку реплеев."
            };
            return empty(ui, icons::FILM_STRIP, text, p);
        }
        const ROW: f32 = 68.0;
        let wide = ui.available_width() - 12.0;
        egui::ScrollArea::vertical().id_salt("team matches").auto_shrink([false, false]).show_rows(ui, ROW - ui.spacing().item_spacing.y, lines.len(), |ui, rows| {
            for one in &lines[rows] {
                let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, ROW - ui.spacing().item_spacing.y), Sense::click());
                match one {
                    Line::Nick(nick, many, share) => {
                        let painter = ui.painter();
                        let words = painter.text(Pos2::new(rect.left() + 4.0, rect.bottom() - 16.0), Align2::LEFT_CENTER, nick, FontId::new(18.0, crate::theme::semibold()), if response.hovered() { p.accent } else { p.text });
                        let share = share.map_or(String::new(), |share| format!("  ·  побед {share:.0} %"));
                        painter.text(Pos2::new(words.right() + 12.0, rect.bottom() - 15.0), Align2::LEFT_CENTER, format!("{many} {}{share}", matches_word(*many)), FontId::proportional(13.0), p.text_secondary);
                        if response.on_hover_text("Открыть профиль").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            acts.push(Do::Profile(nick.clone()));
                        }
                    }
                    Line::Match(key) => {
                        let Some(row) = base.rows.get(key) else { continue };
                        self.row(ui, app, teams, team, key, row, rect, &response, p);
                        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            acts.push(Do::Open(*key));
                        }
                    }
                }
            }
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn row(&mut self, ui: &egui::Ui, app: &mut NativeApp, teams: &Teams, team: &Team, key: &Key, row: &Row, rect: Rect, response: &egui::Response, p: &Palette) {
        let painter = ui.painter();
        painter.rect(rect, 8.0, if response.hovered() { p.layer_raised } else { p.layer }, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
        let ours = base::ours(team, &row.card);
        let (word, color) = outcome_look(base::outcome(&row.card, &ours), p);
        painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 10.0), Vec2::new(4.0, rect.height() - 20.0)), 2.0, color);
        let at = |left: f32, right: f32, high: f32| Rect::from_min_max(Pos2::new(rect.left() + left, rect.top() + high), Pos2::new(rect.left() + right, rect.top() + high + 20.0));
        line(painter, at(18.0, 300.0, 11.0), &row.card.map, FontId::new(15.0, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
        line(painter, at(18.0, 300.0, 33.0), &base::date(row.card.time_utc), FontId::proportional(12.5), p.text_secondary, Align2::LEFT_CENTER);
        line(painter, at(312.0, 450.0, 11.0), word, FontId::new(13.5, crate::theme::semibold()), color, Align2::LEFT_CENTER);
        line(painter, at(312.0, 450.0, 33.0), &format!("{}, {}", base::mode_name(row.card.mode), base::length(row.card.seconds)), FontId::proportional(12.5), p.text_secondary, Align2::LEFT_CENTER);
        // whom of the team it is about
        let mut left = rect.left() + 478.0;
        let step = ((rect.right() - 70.0 - left) / ours.len().max(4) as f32).min(150.0);
        for (player, _) in &ours {
            self.heads.look(ui.ctx(), app, player.unit.as_deref(), &player.hero);
            let ring = if player.side == 0 { p.team_blue } else { p.team_red };
            self.heads.round(painter, player.unit.as_deref(), &player.hero, Pos2::new(left + 17.0, rect.center().y), 17.0, ring);
            let words = |high: f32| Rect::from_min_max(Pos2::new(left + 41.0, rect.top() + high), Pos2::new(left + step - 6.0, rect.top() + high + 20.0));
            line(painter, words(11.0), short_nick(&player.nick), FontId::proportional(13.0), p.text, Align2::LEFT_CENTER);
            line(painter, words(33.0), &fight(player), FontId::proportional(12.0), p.text_secondary, Align2::LEFT_CENTER);
            left += step;
        }
        // and everybody by their nicks, as far as there is room
        let others = Rect::from_min_max(Pos2::new(left + 12.0, rect.top()), Pos2::new(rect.right() - 70.0, rect.bottom()));
        if others.width() > 240.0 {
            for (side, color) in [(0u8, p.team_blue), (1, p.team_red)] {
                let names: Vec<&str> = row.card.players.iter().filter(|player| player.side == side).map(|player| if player.ai { "ИИ" } else { short_nick(&player.nick) }).collect();
                let place = Rect::from_min_max(Pos2::new(others.left(), rect.top() + 11.0 + 22.0 * f32::from(side)), Pos2::new(others.right(), rect.top() + 31.0 + 22.0 * f32::from(side)));
                line(painter, place, &names.join(",  "), FontId::proportional(12.0), color, Align2::LEFT_CENTER);
            }
        }
        let mut right = rect.right() - 20.0;
        let has = row.about.report > 0 || teams.has_report(key, &row.card);
        for icon in [has.then_some(icons::CHART_LINE_UP), (!row.about.note.is_empty()).then_some(icons::NOTE)].into_iter().flatten() {
            painter.text(Pos2::new(right, rect.center().y), Align2::CENTER_CENTER, icon, FontId::proportional(16.0), p.text_tertiary);
            right -= 24.0;
        }
    }

    // ---- one match
    #[allow(clippy::too_many_arguments)]
    fn of_a_match(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, teams: &Teams, team: &Team, key: &Key, row: &Row, p: &Palette, acts: &mut Vec<Do>) {
        let card = row.card.clone();
        let ours = base::ours(team, &card);
        let (word, color) = outcome_look(base::outcome(&card, &ours), p);
        let rank = teams.rank();
        ui.horizontal(|ui| {
            if kit::icon_button(ui, icons::ARROW_LEFT, false, true, "Назад к списку", None).clicked() {
                (self.open, self.note) = (None, None);
            }
            ui.label(kit::semibold(&card.map, 21.0).color(p.text));
            ui.label(kit::semibold(word, 15.0).color(color));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if rank >= Rank::Coach || teams.me(team).is_some_and(|me| me.id == row.about.by) {
                    let sure = self.edit.sure == Some(super::people::Sure::Drop(*key));
                    if sure && kit::button(ui, None, "Да, удалить из базы", true).clicked() {
                        acts.push(Do::Ask(Ask::Drop { team: team.id, key: *key }));
                        self.edit.sure = None;
                    }
                    if kit::icon_button(ui, if sure { icons::X } else { icons::TRASH }, sure, true, if sure { "Оставить" } else { "Удалить матч из базы команды" }, None).clicked() {
                        self.edit.sure = (!sure).then_some(super::people::Sure::Drop(*key));
                    }
                }
                self.analysis(ui, app, teams, key, row, p, acts);
                let comes = teams.fetches.iter().any(|(_, one, what)| one == key && *what == What::Replay);
                ui.add_enabled_ui(!comes, |ui| {
                    if kit::button(ui, Some(icons::PLAY), if comes { "Скачиваю…" } else { "Смотреть реплей" }, true).clicked() {
                        acts.push(Do::With(*key, Then::Watch));
                    }
                });
            });
        });
        let by = team.people.iter().find(|person| person.id == row.about.by).map_or("кто-то из бывших".to_owned(), |person| person.name.clone());
        ui.label(RichText::new(format!("{}  ·  {}  ·  {}  ·  версия {}  ·  добавил {by}", base::date(card.time_utc), base::mode_name(card.mode), base::length(card.seconds), card.build)).size(12.5).color(p.text_secondary));
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("team match").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            for side in [0u8, 1] {
                self.side(ui, app, team, &card, side, p, acts);
                ui.add_space(10.0);
            }
            if !card.bans.is_empty() {
                let of = |side: u8| card.bans.iter().filter(|ban| ban.side == side).map(|ban| ban.hero.clone()).collect::<Vec<_>>().join(", ");
                ui.label(RichText::new(format!("Запреты синих: {}.  Запреты красных: {}.", of(0), of(1))).size(12.5).color(p.text_secondary));
                ui.add_space(8.0);
            }
            if rank >= Rank::Captain {
                ui.label(kit::semibold("Заметка тренера", 14.5).color(p.text));
                let note = self.note.get_or_insert_with(|| row.about.note.clone());
                ui.add(egui::TextEdit::multiline(note).hint_text("Что разобрать в этом матче: увидит вся команда").desired_rows(3).desired_width(f32::INFINITY).char_limit(wire::LONGEST_NOTE).margin(Vec2::new(10.0, 8.0)));
                if *note != row.about.note && kit::button(ui, Some(icons::CHECK), "Сохранить заметку", true).clicked() {
                    acts.push(Do::Ask(Ask::Note { team: team.id, key: *key, note: note.clone() }));
                }
            } else if !row.about.note.is_empty() {
                ui.label(kit::semibold("Заметка тренера", 14.5).color(p.text));
                ui.label(RichText::new(&row.about.note).size(13.5).color(p.text_secondary));
            }
        });
    }
    /// The button of the deep report: opens it, or has it made.
    #[allow(clippy::too_many_arguments)]
    pub fn analysis(&mut self, ui: &mut egui::Ui, app: &NativeApp, teams: &Teams, key: &Key, row: &Row, p: &Palette, acts: &mut Vec<Do>) {
        let name = teams.report_name(key, &row.card);
        let is_broken = self.broken.contains(&(*key, What::Report));
        if run::report_of(&name).is_file() || row.about.report > 0 && !is_broken {
            if kit::button(ui, Some(icons::CHART_LINE_UP), "Открыть разбор", false).clicked() {
                acts.push(Do::With(*key, Then::Report));
            }
            return;
        }
        let words = match app.analysis.progress(&name) {
            Progress::Goes(part) => format!("Разбираю: {:.0} %", part * 100.0),
            Progress::Waits => "Разбор ждёт очереди".to_owned(),
            Progress::None | Progress::Failed(_) => {
                let plays = crate::replay_passport::plays(row.card.build);
                ui.add_enabled_ui(plays, |ui| {
                    let button = kit::button(ui, Some(icons::CHART_LINE_UP), "Разобрать матч", false);
                    if button.clicked() {
                        acts.push(Do::With(*key, Then::Analyze));
                    }
                    if !plays {
                        button.on_disabled_hover_text(format!("Движка версии {} здесь нет", row.card.build));
                    }
                });
                if let Progress::Failed(why) = app.analysis.progress(&name) {
                    ui.label(RichText::new(icons::WARNING).size(16.0).color(p.warning)).on_hover_text(why);
                }
                return;
            }
        };
        ui.label(RichText::new(words).size(13.0).color(p.text_secondary));
    }
    #[allow(clippy::too_many_arguments)]
    fn side(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, team: &Team, card: &Card, side: u8, p: &Palette, acts: &mut Vec<Do>) {
        const ROW: f32 = 44.0;
        const HEAD: f32 = 34.0;
        const COLUMNS: [(&str, f32); 7] = [("У / П / С", 0.0), ("Урон героям", 0.0), ("Осадный", 0.0), ("Лечение", 0.0), ("Принято", 0.0), ("Опыт", 0.0), ("В смерти", 0.0)];
        let players: Vec<&Player> = card.players.iter().filter(|player| player.side == side).collect();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEAD + ROW * players.len() as f32 + 6.0), Sense::hover());
        let color = if side == 0 { p.team_blue } else { p.team_red };
        let painter = ui.painter().clone();
        painter.rect(rect, 8.0, p.layer, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
        let first = rect.left() + 420.0;
        let step = (rect.right() - 16.0 - first) / COLUMNS.len() as f32;
        let cell = |k: usize, y: f32| Rect::from_min_max(Pos2::new(first + step * k as f32, y - 10.0), Pos2::new(first + step * (k + 1) as f32, y + 10.0));
        let title = match card.winner {
            Some(winner) if winner == side => if side == 0 { "Синие, победа" } else { "Красные, победа" },
            _ => if side == 0 { "Синие" } else { "Красные" },
        };
        painter.circle_filled(Pos2::new(rect.left() + 20.0, rect.top() + HEAD / 2.0), 4.0, color);
        painter.text(Pos2::new(rect.left() + 32.0, rect.top() + HEAD / 2.0), Align2::LEFT_CENTER, title, FontId::new(13.5, crate::theme::semibold()), p.text);
        for (k, (name, _)) in COLUMNS.iter().enumerate() {
            line(&painter, cell(k, rect.top() + HEAD / 2.0), name, FontId::proportional(12.0), p.text_tertiary, Align2::RIGHT_CENTER);
        }
        // the best of the ten in each column stands out
        let of = |player: &Player, k: usize| -> Option<i64> {
            let s = &player.stats;
            match k { 1 => s.hero_damage, 2 => s.siege_damage, 3 => s.healing.filter(|all| *all > 0), 4 => s.damage_taken.filter(|all| *all > 0), 5 => s.experience, 6 => s.time_dead, _ => None }
        };
        for (k, player) in players.into_iter().enumerate() {
            let place = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.top() + HEAD + ROW * k as f32), Vec2::new(rect.width() - 12.0, ROW));
            let person = base::person_of(team, player);
            let response = ui.interact(place, ui.id().with(("team player", side, k)), if player.ai { Sense::hover() } else { Sense::click() });
            if response.hovered() && !player.ai {
                painter.rect_filled(place, 6.0, p.layer_raised);
            }
            self.heads.look(ui.ctx(), app, player.unit.as_deref(), &player.hero);
            self.heads.round(&painter, player.unit.as_deref(), &player.hero, Pos2::new(place.left() + 24.0, place.center().y), 16.0, color);
            let words = |high: f32| Rect::from_min_max(Pos2::new(place.left() + 52.0, place.top() + high), Pos2::new(first - 8.0, place.top() + high + 18.0));
            let nick = if player.ai { "Компьютер".to_owned() } else { full_nick(player).to_owned() };
            let told = line(&painter, words(5.0), &nick, FontId::new(14.0, crate::theme::semibold()), if person.is_some() { p.accent } else { p.text }, Align2::LEFT_CENTER);
            if let Some(person) = person.filter(|person| !wire::same_nick(&person.name, &nick)) {
                line(&painter, Rect::from_min_max(Pos2::new(told.right() + 8.0, told.top()), Pos2::new(first - 8.0, told.bottom())), &person.name, FontId::proportional(12.0), p.text_tertiary, Align2::LEFT_CENTER);
            }
            let hero = hero_name(player);
            let level = player.level.map_or(hero.clone(), |level| format!("{hero}, уровень {level}"));
            line(&painter, words(22.0), &level, FontId::proportional(12.0), p.text_secondary, Align2::LEFT_CENTER);
            for (column, _) in COLUMNS.iter().enumerate() {
                let value = of(player, column);
                let best = column > 0 && column < 6 && value.is_some() && value == card.players.iter().filter_map(|one| of(one, column)).max();
                let text = match column {
                    0 => fight(player),
                    6 => value.map_or("–".to_owned(), |all| base::length(all.max(0) as u32)),
                    _ => value.map_or("–".to_owned(), |all| super::numbers::thousands(all as f64)),
                };
                let font = if best { FontId::new(13.0, crate::theme::semibold()) } else { FontId::proportional(13.0) };
                line(&painter, cell(column, place.center().y), &text, font, if best { p.gold } else { p.text }, Align2::RIGHT_CENTER);
            }
            if !player.ai && response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Открыть профиль этого игрока").clicked() {
                acts.push(Do::Profile(full_nick(player).to_owned()));
            }
        }
    }

    // ---- the players
    fn players(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, teams: &Teams, team: &Team, p: &Palette, acts: &mut Vec<Do>) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(format!("{}  Ник", icons::MAGNIFYING_GLASS)).desired_width(220.0).margin(Vec2::new(10.0, 7.0)));
            kit::segmented(ui, "team who", &mut self.everybody, &[(false, "Наша команда", None), (true, "Все ники", None)]);
            self.modes(ui);
            egui::ComboBox::from_id_salt("team since").width(130.0).selected_text(period(self.since)).show_ui(ui, |ui| {
                for since in [None, Some(30), Some(7)] {
                    ui.selectable_value(&mut self.since, since, period(since));
                }
            });
        });
        ui.add_space(8.0);
        let needle = self.search.trim().to_lowercase();
        let (mode, since, everybody, sort) = (self.mode, self.since, self.everybody, self.sort);
        let rows = self.table.of((team.id, teams.turn, needle.clone(), mode, since, everybody, sort.0, sort.1), || table(teams, team, &needle, mode, since, everybody, sort));
        if rows.is_empty() {
            return empty(ui, icons::USERS, if everybody { "Таких ников в базе нет." } else { "Ни у кого из команды ещё нет матчей в базе. Проверьте ники на вкладке «Состав»." }, p);
        }
        const COLUMNS: [(By, &str); 9] = [
            (By::Games, "Матчи"),
            (By::Share, "Победы"),
            (By::Of(Metric::Kda), "КДА"),
            (By::Of(Metric::Deaths), "Смерти"),
            (By::Of(Metric::Damage), "Урон/мин"),
            (By::Of(Metric::Siege), "Осада/мин"),
            (By::Of(Metric::Healing), "Лечение/мин"),
            (By::Of(Metric::Experience), "Опыт/мин"),
            (By::Last, "Последний"),
        ];
        let wide = ui.available_width() - 12.0;
        let first = 330.0;
        let step = (wide - first - 14.0) / COLUMNS.len() as f32;
        let (head, _) = ui.allocate_exact_size(Vec2::new(wide, 26.0), Sense::hover());
        for (k, (by, name)) in std::iter::once((By::Nick, "Игрок")).chain(COLUMNS).enumerate() {
            let place = match k {
                0 => Rect::from_min_size(head.min + Vec2::new(16.0, 0.0), Vec2::new(first - 20.0, 26.0)),
                _ => Rect::from_min_size(head.min + Vec2::new(first + step * (k - 1) as f32, 0.0), Vec2::new(step, 26.0)),
            };
            let response = ui.interact(place, ui.id().with(("team sort", k)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let is = self.sort.0 == by;
            let text = if is { format!("{} {name}", if self.sort.1 { icons::ARROW_DOWN } else { icons::ARROW_UP }) } else { name.to_owned() };
            line(ui.painter(), place, &text, FontId::proportional(12.5), if is || response.hovered() { p.text } else { p.text_tertiary }, if k == 0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER });
            if response.clicked() {
                self.sort = (by, if is { !self.sort.1 } else { by != By::Nick });
            }
        }
        const ROW: f32 = 54.0;
        egui::ScrollArea::vertical().id_salt("team players").auto_shrink([false, false]).show_rows(ui, ROW - ui.spacing().item_spacing.y, rows.len(), |ui, range| {
            for one in &rows[range] {
                let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, ROW - ui.spacing().item_spacing.y), Sense::click());
                let painter = ui.painter();
                painter.rect(rect, 8.0, if response.hovered() { p.layer_raised } else { p.layer }, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
                let person = team.people.iter().find(|person| Some(person.id) == one.who);
                let words = |high: f32| Rect::from_min_max(Pos2::new(rect.left() + 16.0, rect.top() + high), Pos2::new(rect.left() + 200.0, rect.top() + high + 18.0));
                match person.map(|person| person.nicks.iter().map(|nick| short_nick(nick)).collect::<Vec<_>>().join(", ")) {
                    Some(nicks) => {
                        line(painter, words(6.0), &one.nick, FontId::new(14.5, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
                        line(painter, words(25.0), &nicks, FontId::proportional(12.0), p.text_secondary, Align2::LEFT_CENTER);
                    }
                    None => drop(line(painter, words(15.0), &one.nick, FontId::new(14.5, crate::theme::semibold()), p.text, Align2::LEFT_CENTER)),
                }
                for (k, (unit, hero)) in one.heroes.iter().take(3).enumerate() {
                    self.heads.look(ui.ctx(), app, unit.as_deref(), hero);
                    self.heads.round(painter, unit.as_deref(), hero, Pos2::new(rect.left() + 226.0 + 34.0 * k as f32, rect.center().y), 14.0, p.stroke_strong);
                }
                for (k, (by, _)) in COLUMNS.iter().enumerate() {
                    let text = match by {
                        By::Games => one.all.games.to_string(),
                        By::Share => one.all.share().map_or("–".to_owned(), |share| format!("{share:.0} %")),
                        By::Of(metric) => one.all.means.get(metric).map_or("–".to_owned(), |value| metric.text(*value)),
                        By::Last => base::short_date(one.all.last),
                        By::Nick => String::new(),
                    };
                    let place = Rect::from_min_size(Pos2::new(rect.left() + first + step * k as f32, rect.top()), Vec2::new(step, rect.height()));
                    line(painter, place, &text, FontId::proportional(13.5), p.text, Align2::RIGHT_CENTER);
                }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    acts.push(Do::Profile(one.nick.clone()));
                }
            }
        });
    }
}
pub fn fight(player: &Player) -> String {
    let s = &player.stats;
    let one = |value: Option<i64>| value.map_or("–".to_owned(), |value| value.to_string());
    format!("{} / {} / {}", one(s.kills), one(s.assists), one(s.deaths))
}
fn period(days: Option<i64>) -> &'static str {
    match days {
        None => "Всё время",
        Some(7) => "7 дней",
        _ => "30 дней",
    }
}
pub fn empty(ui: &mut egui::Ui, icon: &str, text: &str, p: &Palette) {
    ui.add_space(ui.available_height() * 0.22);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(icon).size(44.0).color(p.text_tertiary));
        ui.add_space(6.0);
        ui.label(RichText::new(text).size(14.0).color(p.text_secondary));
    });
}
fn lines(teams: &Teams, team: &Team, needle: &str, mode: Option<Mode>, by_nick: bool) -> Vec<Line> {
    let Some(base) = teams.bases.get(&team.id) else { return Vec::new() };
    let shown: Vec<Key> = sorted(teams, team).into_iter().filter(|key| {
        let card = &base.rows[key].card;
        mode.is_none_or(|mode| card.mode == mode) && (by_nick || is_sought(card, needle))
    }).collect();
    if !by_nick {
        return shown.into_iter().map(Line::Match).collect();
    }
    // everybody of the team who fits the words, by the alphabet; all others only when they are named
    let mut names: Vec<Who> = team.people.iter().filter(|person| !person.nicks.is_empty()).map(|person| Who::of(team, &person.name)).collect();
    if !needle.is_empty() {
        names.retain(|who| who.title.to_lowercase().contains(needle) || who.nicks.iter().any(|nick| nick.to_lowercase().contains(needle)));
        let mut others: HashSet<String> = HashSet::new();
        for key in &shown {
            let sought = base.rows[key].card.players.iter().filter(|player| !player.ai && full_nick(player).to_lowercase().contains(needle) && base::person_of(team, player).is_none());
            others.extend(sought.map(|player| full_nick(player).to_owned()));
        }
        names.extend(others.into_iter().map(|nick| Who::of(team, &nick)));
    }
    names.sort_by_key(|who| who.title.to_lowercase());
    let mut lines = Vec::new();
    for who in names {
        let games: Vec<Game> = shown.iter().filter_map(|key| {
            let card = base.rows[key].card.clone();
            who.place(&card).map(|at| Game { key: *key, card, at })
        }).collect();
        if games.is_empty() {
            continue;
        }
        let sum = Sum::of(games.iter());
        lines.push(Line::Nick(who.title.clone(), sum.games, sum.share()));
        lines.extend(games.iter().map(|game| Line::Match(game.key)));
    }
    lines
}
#[allow(clippy::too_many_arguments)]
fn table(teams: &Teams, team: &Team, needle: &str, mode: Option<Mode>, since: Option<i64>, everybody: bool, (by, down): (By, bool)) -> Vec<Counted> {
    let Some(base) = teams.bases.get(&team.id) else { return Vec::new() };
    let from = since.map(|days| now() - days * DAY);
    let mut all: HashMap<Result<wire::PersonId, String>, Vec<Game>> = HashMap::new();
    for (key, row) in &base.rows {
        if mode.is_some_and(|mode| row.card.mode != mode) || from.is_some_and(|from| row.card.time_utc.is_none_or(|at| at < from)) {
            continue;
        }
        for (at, player) in row.card.players.iter().enumerate().filter(|(_, player)| !player.ai) {
            let who = match base::person_of(team, player) {
                Some(person) => Ok(person.id),
                None if everybody => Err(full_nick(player).to_lowercase()),
                None => continue,
            };
            all.entry(who).or_default().push(Game { key: *key, card: row.card.clone(), at });
        }
    }
    let mut rows: Vec<Counted> = all.into_iter().filter_map(|(who, games)| {
        let person = who.as_ref().ok().and_then(|id| team.people.iter().find(|person| person.id == *id));
        let nick = person.map_or_else(|| full_nick(games[0].player()).to_owned(), |person| person.name.clone());
        let is_sought = needle.is_empty() || nick.to_lowercase().contains(needle) || person.is_some_and(|person| person.nicks.iter().any(|nick| nick.to_lowercase().contains(needle)));
        is_sought.then(|| Counted {
            nick,
            who: who.ok(),
            all: Sum::of(games.iter()),
            heroes: super::numbers::split(&games, |game| hero_name(game.player())).into_iter().take(3).map(|(_, games)| (games[0].player().unit.clone(), games[0].player().hero.clone())).collect(),
        })
    }).collect();
    let number = |one: &Counted| match by {
        By::Games => Some(one.all.games as f64),
        By::Share => one.all.share(),
        By::Of(metric) => one.all.means.get(&metric).copied(),
        By::Last => one.all.last.map(|at| at as f64),
        By::Nick => None,
    };
    rows.sort_by(|a, b| {
        let names = a.nick.to_lowercase().cmp(&b.nick.to_lowercase());
        if by == By::Nick {
            return if down { names.reverse() } else { names };
        }
        // who has no such number stands last either way
        let order = match (number(a), number(b)) {
            (Some(a), Some(b)) => if down { b.total_cmp(&a) } else { a.total_cmp(&b) },
            (a, b) => b.is_some().cmp(&a.is_some()),
        };
        order.then(names)
    });
    rows
}

impl Teams {
    /// team tab matches|players|people | open N | back | profile NICK|N | by nick|date | everybody on|off | search WORDS | sort games|share|kda|... |
    /// enter join|make | watch N | analyze N | show N (its report)
    pub(super) fn page_automation(&mut self, what: &str, rest: &str) -> Result<Vec<Do>, String> {
        let nth = |teams: &Teams| -> Result<Key, String> {
            let team = teams.team().ok_or("no team")?;
            let n: usize = rest.parse().map_err(|_| "a number from 1")?;
            sorted(teams, team).get(n.wrapping_sub(1)).copied().ok_or("no such match".to_owned())
        };
        match what {
            "tab" => {
                self.page.tab = match rest {
                    "matches" => Tab::Matches,
                    "players" => Tab::Players,
                    "people" => Tab::People,
                    _ => return Err("matches, players or people".to_owned()),
                };
                self.page.close();
            }
            "back" => self.page.close(),
            "by" => self.page.by_nick = rest == "nick",
            "everybody" => self.page.everybody = rest == "on",
            "search" => self.page.search = rest.to_owned(),
            "enter" => (self.page.enters, self.page.way) = (true, if rest == "make" { Way::New } else { Way::In }),
            "sort" => {
                let metric = Metric::ALL.into_iter().find(|metric| format!("{metric:?}").eq_ignore_ascii_case(rest));
                self.page.sort = match rest {
                    "nick" => (By::Nick, false),
                    "share" => (By::Share, true),
                    "last" => (By::Last, true),
                    _ => (metric.map_or(By::Games, By::Of), true),
                };
            }
            "open" => return Ok(vec![Do::Open(nth(self)?)]),
            "watch" => return Ok(vec![Do::With(nth(self)?, Then::Watch)]),
            "analyze" => return Ok(vec![Do::With(nth(self)?, Then::Analyze)]),
            "show" => return Ok(vec![Do::With(nth(self)?, Then::Report)]),
            // the most played one of the team: no name has to be written into a script
            "profile" => {
                let nick = match rest.parse::<usize>() {
                    Ok(n) => {
                        let team = self.team().cloned().ok_or("no team")?;
                        table(self, &team, "", None, None, true, (By::Games, true)).get(n.wrapping_sub(1)).map(|one| one.nick.clone()).ok_or("no such player")?
                    }
                    Err(_) => rest.to_owned(),
                };
                return Ok(vec![Do::Profile(nick)]);
            }
            _ => return Err(format!("team {what}?")),
        }
        Ok(Vec::new())
    }
}
/// The switch of the sending, and from which day on.
pub fn sync_of(teams: &Teams, team: TeamId) -> Sync {
    teams.kept.sync.get(&team).cloned().unwrap_or(Sync { on: false, from: now() - MONTH })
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
