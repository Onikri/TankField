//! What a goal, an event and a deed are edited with: the same fields in the lists of the builder and in the nodes of a plan. A place on the ground is
//! asked for by a `Spot`: whose it is and which of its places.
use super::habit::{Combo, Habit, Moves, Rule, Sees, Turn, FAR_ENOUGH, KNOWN};
use super::plan::{Act, Plan};
use super::scenario::{Does, Goal, How, Scenario, Step, When};
use super::{enter, hints, tasks};
use crate::ar::draw::Catch;
use crate::egui::{self, RichText, Vec2};
use crate::engine_keys;
use crate::engine_lab::effects::{Lists, One, CATEGORIES};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_play::play::surface::look::Talent;
use std::collections::HashMap;
use std::sync::Arc;

/// Whose place it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    /// A goal of the scenario or of the open mission.
    Goal(usize),
    Step(usize),
    /// Where the mission of this number begins.
    Start(usize),
    Node(u32),
    /// A goal of a task of the plan.
    Aim(u32, usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    Zone,
    At,
    Attack,
    To,
    /// Of a habit: where he walks, how far he may go, his route (point after point until the user has enough).
    Area,
    Leash,
    Route,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spot {
    pub owner: Owner,
    pub piece: Piece,
}
impl Spot {
    pub fn catch(self) -> Catch {
        if matches!(self.piece, Piece::Zone | Piece::Area | Piece::Leash) { Catch::Zone } else { Catch::Point }
    }
    /// It wants another place after this one.
    pub fn goes_on(self) -> bool {
        self.piece == Piece::Route
    }
    pub fn words(self) -> &'static str {
        match self.piece {
            Piece::Route => "Щёлкайте точки маршрута по порядку. Esc: готово",
            _ if self.catch() == Catch::Zone => "Нажмите в середине зоны и потяните до её края. Esc: отмена",
            _ => "Щёлкните по месту на земле. Esc: отмена",
        }
    }
    /// The place the user has shown comes into the draft.
    pub fn put(self, draft: &mut Scenario, [x, y, r]: [f32; 3]) {
        let node = |plan: &mut Plan, id: u32| plan.nodes.iter().position(|node| node.id == id);
        let zone_of = |goal: &mut Goal| if let Goal::Reach { zone } | Goal::Hold { zone, .. } = goal { *zone = [x, y, r] };
        let zone_in = |when: &mut When| if let When::Enter { zone } = when { *zone = [x, y, r] };
        match self.owner {
            Owner::Goal(k) => draft.goals.get_mut(k).into_iter().for_each(zone_of),
            Owner::Start(k) => draft.missions.get_mut(k).into_iter().for_each(|mission| zone_in(&mut mission.starts)),
            Owner::Step(k) => if let Some(step) = draft.steps.get_mut(k) {
                if self.piece == Piece::Zone { zone_in(&mut step.when) } else { self.of_a_deed(&mut step.does, [x, y, r]) }
            },
            Owner::Aim(id, k) => if let Some(at) = node(&mut draft.plan, id) {
                if let Act::Task { goals, .. } = &mut draft.plan.nodes[at].what {
                    goals.get_mut(k).into_iter().for_each(zone_of);
                }
            },
            Owner::Node(id) => if let Some(at) = node(&mut draft.plan, id) {
                match &mut draft.plan.nodes[at].what {
                    Act::Wait { when } => zone_in(when),
                    Act::Do { does } => self.of_a_deed(does, [x, y, r]),
                    _ => {}
                }
            },
        }
    }
    fn of_a_deed(self, does: &mut Does, [x, y, r]: [f32; 3]) {
        match (self.piece, does) {
            (Piece::At, Does::Units { at, .. }) => *at = [x, y],
            (Piece::Attack, Does::Units { attack, .. }) => *attack = Some([x, y]),
            (Piece::To, Does::Go { to, .. } | Does::Bring { to, .. }) => *to = [x, y],
            (Piece::Leash, Does::Behave { habit, .. }) => habit.leash = Some([x, y, r]),
            (Piece::Area, Does::Behave { habit, .. }) => match &mut habit.moves {
                Moves::Wander { zone } => *zone = [x, y, r],
                // the square around the circle; its sides are changed in the panel
                Moves::Box { at, size } => (*at, *size) = ([x, y], if size[0] > 0.0 && size[0] != size[1] { *size } else { [2.0 * r; 2] }),
                _ => {}
            },
            (Piece::Route, Does::Behave { habit, .. }) => if let Moves::Route { points, .. } = &mut habit.moves {
                points.push([x, y]);
            },
            _ => {}
        }
    }
}

pub const NOWHERE: [f32; 3] = [0.0; 3];
/// What of a scenario lies on the ground: zones with their words, ways and the sides of areas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    pub zones: Vec<([f32; 3], String)>,
    /// Its points; whether it has a head at its end.
    pub ways: Vec<(Vec<[f32; 2]>, bool)>,
}
impl Ground {
    pub fn goals(&mut self, goals: &[Goal], word: &str) {
        for (k, goal) in goals.iter().enumerate() {
            if let Goal::Reach { zone } | Goal::Hold { zone, .. } = goal {
                self.zones.push((*zone, if goals.len() > 1 { format!("{word} {}", k + 1) } else { word.to_owned() }));
            }
        }
    }
    pub fn steps(&mut self, steps: &[Step]) {
        for (k, step) in steps.iter().enumerate() {
            self.when(&step.when, &format!("Событие {}", k + 1));
            self.does(&step.does, &format!("Событие {}", k + 1));
        }
    }
    pub fn when(&mut self, when: &When, word: &str) {
        if let When::Enter { zone } = when {
            self.zones.push((*zone, format!("{word}: вход")));
        }
    }
    pub fn does(&mut self, does: &Does, word: &str) {
        let point = |at: [f32; 2]| [at[0], at[1], 0.7];
        match does {
            Does::Units { at, attack, .. } => {
                self.zones.push((point(*at), format!("{word}: юниты")));
                if let Some(to) = attack.filter(|to| *to != [0.0; 2]) {
                    self.zones.push((point(to), format!("{word}: атака")));
                    self.ways.extend((*at != [0.0; 2]).then(|| (vec![*at, to], true)));
                }
            }
            Does::Go { to, .. } | Does::Bring { to, .. } => self.zones.push((point(*to), format!("{word}: сюда"))),
            Does::Behave { habit, .. } => {
                match &habit.moves {
                    Moves::Wander { zone } => self.zones.push((*zone, format!("{word}: ходит здесь"))),
                    Moves::Box { at: [x, y], size: [w, h] } if *w > 0.0 => {
                        let (w, h) = (w / 2.0, h / 2.0);
                        self.ways.push((vec![[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h], [x - w, y - h]], false));
                    }
                    Moves::Route { points, turn } if points.len() > 1 => {
                        let mut points = points.clone();
                        if *turn == Turn::Loop {
                            points.push(points[0]);
                        }
                        self.ways.push((points, true));
                    }
                    _ => {}
                }
                self.zones.extend(habit.leash.map(|zone| (zone, format!("{word}: не дальше"))));
            }
            _ => {}
        }
    }
    pub fn plan(&mut self, plan: &Plan) {
        for node in &plan.nodes {
            match &node.what {
                Act::Wait { when } => self.when(when, "Ждать"),
                Act::Do { does } => self.does(does, does_word(does)),
                Act::Task { goals, title, .. } => self.goals(goals, if title.is_empty() { "Задача" } else { title }),
                _ => {}
            }
        }
    }
    /// Without those that have not been shown yet.
    pub fn there(mut self) -> Self {
        self.zones.retain(|one| one.0[..2] != NOWHERE[..2]);
        self
    }
}

pub struct Hero {
    pub player: u8,
    pub unit: u32,
    pub name: String,
    /// His kind in the data, without "Hero" before it.
    pub kind: String,
    pub face: Option<egui::TextureId>,
}
/// What of the game's data the fields show; it is read once somebody asks for it (`builder::go_on`).
#[derive(Default)]
pub struct Told {
    pub lists: Option<Arc<Lists>>,
    pub wants_lists: bool,
    /// By the hero's kind: his talents, each with its name in the game's language.
    pub trees: HashMap<String, Vec<(Talent, String)>>,
    pub wants_tree: Option<String>,
    pub to_come: Option<(String, std::sync::mpsc::Receiver<Vec<(Talent, String)>>)>,
    /// Only the behaviors of this category.
    kind: Option<usize>,
}
/// All the fields need beside the thing itself.
pub struct With<'a> {
    pub all: &'a [Hero],
    pub you: u8,
    /// The kinds of units the data has.
    pub known: &'a [String],
    pub animations: &'a [String],
    pub told: &'a mut Told,
    pub search: &'a mut String,
    pub spot: &'a mut Option<Spot>,
}
pub fn small(ui: &mut egui::Ui, text: impl Into<String>) {
    let p = kit::pal(ui);
    ui.add(egui::Label::new(RichText::new(text).size(12.5).color(p.text_secondary)).wrap());
}
fn row<R>(ui: &mut egui::Ui, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        inside(ui)
    }).inner
}
fn is_set(at: &[f32]) -> bool {
    at[0] != 0.0 || at[1] != 0.0
}
/// Whom a field may name beside the heroes there: 0 with a word of its own.
#[derive(Clone, Copy, PartialEq)]
pub enum Nobody {
    No,
    Every,
    Nearest,
    /// All of the pupil's own side.
    Own,
    /// He himself, whom it is about.
    Himself,
}
/// A list does not go to the next line by itself, it makes the whole column wider: what stands at its right edge is then out of sight.
fn room_for(ui: &mut egui::Ui, wide: f32) {
    if ui.layout().main_wrap() && ui.available_size_before_wrap().x < wide {
        ui.end_row();
    }
}
/// His name, or his number while nobody stands there.
pub fn name_of(all: &[Hero], player: u8) -> String {
    all.iter().find(|hero| hero.player == player).map_or_else(|| format!("Игрок {player}"), |hero| hero.name.clone())
}
/// One of the heroes there; 0 can mean all of the other side at once, or the nearest of them.
pub fn who(ui: &mut egui::Ui, id: impl std::hash::Hash, player: &mut u8, all: &[Hero], nobody: Nobody) {
    let name = |player: u8| match (player, nobody) {
        (0, Nobody::Nearest) => "Ближайший враг".to_owned(),
        (0, Nobody::Own) => "Все свои".to_owned(),
        (0, Nobody::Himself) => "Сам герой".to_owned(),
        (0, _) => "Все герои врага".to_owned(),
        _ => name_of(all, player),
    };
    room_for(ui, 168.0);
    egui::ComboBox::from_id_salt(id).width(150.0).selected_text(name(*player)).show_ui(ui, |ui| {
        if nobody != Nobody::No {
            ui.selectable_value(player, 0, name(0));
        }
        for hero in all {
            ui.selectable_value(player, hero.player, &hero.name);
        }
    });
}
/// A kind of unit: the usual ones by their words, all the others by their names in the data.
pub fn kind_of(ui: &mut egui::Ui, id: impl std::hash::Hash, kind: &mut String, search: &mut String, known: &[String]) {
    egui::ComboBox::from_id_salt(id).width(190.0).height(360.0).selected_text(tasks::called(kind)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        ui.add(egui::TextEdit::singleline(search).hint_text("Поиск по данным игры").desired_width(230.0));
        let needle = search.trim().to_lowercase();
        let mut done = false;
        if needle.len() >= 2 {
            for one in known.iter().filter(|one| one.to_lowercase().contains(&needle)).take(80) {
                done |= ui.selectable_value(kind, one.clone(), one).clicked();
            }
        } else {
            for (title, some) in crate::engine_console::THINGS {
                small(ui, title);
                for (label, one) in some {
                    done |= ui.selectable_value(kind, (*one).to_owned(), *label).clicked();
                }
            }
        }
        if done {
            search.clear();
            ui.close();
        }
    });
}
pub fn seconds(ui: &mut egui::Ui, value: &mut f32, most: f32) {
    ui.add(egui::DragValue::new(value).range(0.0..=most).speed(0.1).max_decimals(1).suffix(" с"));
}
/// A button that takes a place on the ground.
pub fn spot(ui: &mut egui::Ui, chosen: &mut Option<Spot>, owner: Owner, piece: Piece, is_set: bool) {
    let one = Spot { owner, piece };
    let on = *chosen == Some(one);
    let words = match (is_set, one.catch()) {
        (_, _) if on && piece == Piece::Route => "Готово",
        (_, _) if on => "Покажите на поле…",
        (true, _) if piece == Piece::Route => "Добавить точки",
        (false, _) if piece == Piece::Route => "Нарисовать маршрут",
        (true, _) if piece == Piece::Attack => "Куда атакуют",
        (true, Catch::Zone) => "Изменить зону",
        (true, Catch::Point) => "Изменить место",
        (false, Catch::Zone) => "Обвести зону",
        (false, Catch::Point) => "Показать место",
    };
    if kit::button(ui, Some(if piece == Piece::Route { icons::PATH } else { icons::MAP_PIN }), words, on || !is_set).clicked() {
        *chosen = (!on).then_some(one);
    }
}
fn side(ui: &mut egui::Ui, id: &str, players: &mut Vec<u8>) {
    let mut side = players.first().map_or(0, |player| if *player == 11 || (1..=5).contains(player) { 1 } else { 2 });
    let p = kit::pal(ui);
    if kit::segmented(ui, id, &mut side, &[(1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red)), (0, "Любые", None)]) {
        *players = match side {
            1 => vec![11, 1, 2, 3, 4, 5],
            2 => vec![12, 6, 7, 8, 9, 10],
            _ => Vec::new(),
        };
    }
}
/// "1 раз", "2 раза", "12 раз".
pub fn times(how_many: u32) -> &'static str {
    if matches!(how_many % 10, 2..=4) && !matches!(how_many % 100, 12..=14) { " раза" } else { " раз" }
}
fn count(ui: &mut egui::Ui, value: &mut u32) {
    let word = times(*value);
    ui.add(egui::DragValue::new(value).range(1..=200).suffix(word));
}

pub fn goal_title(goal: &Goal) -> &'static str {
    match goal {
        Goal::Kill { .. } => "Убить героя",
        Goal::Slay { .. } => "Убить сколько-то героев врага",
        Goal::Destroy { .. } => "Уничтожить юнитов или постройки",
        Goal::Survive => "Продержаться",
        Goal::Reach { .. } => "Дойти до зоны",
        Goal::Hold { .. } => "Простоять в зоне",
        Goal::Dodge { .. } => "Увернуться от способностей",
        Goal::Land { .. } => "Попасть способностями",
        Goal::Stay { .. } => "Быть рядом с героем",
        Goal::Combo { .. } => "Сыграть свою роль в комбинации",
        Goal::Deal { .. } => "Нанести урон героям",
        Goal::Heal { .. } => "Вылечить",
        Goal::Spare { .. } => "Получить не больше урона",
    }
}
/// Every sort of goal as it begins, with its sign.
pub fn new_goals(you: u8, enemy: u8, friend: u8) -> [(&'static str, Goal); 13] {
    let red = if you <= 5 { vec![12, 6, 7, 8, 9, 10] } else { vec![11, 1, 2, 3, 4, 5] };
    [
        (icons::SWORD, Goal::Kill { player: enemy }),
        (icons::SKULL, Goal::Slay { count: 2 }),
        (icons::CROSSHAIR, Goal::Land { player: enemy, count: 5 }),
        (icons::PERSON_SIMPLE_RUN, Goal::Dodge { player: 0, count: 5 }),
        (icons::CASTLE_TURRET, Goal::Destroy { kind: "TownCannonTowerL2Standalone".to_owned(), players: red }),
        (icons::HOURGLASS, Goal::Survive),
        (icons::MAP_PIN, Goal::Reach { zone: NOWHERE }),
        (icons::CIRCLE_DASHED, Goal::Hold { zone: NOWHERE, seconds: 5.0 }),
        (icons::USERS, Goal::Stay { player: friend, reach: 6.0, seconds: 10.0 }),
        (icons::FIRE, Goal::Deal { player: enemy, amount: 2000.0 }),
        (icons::FIRST_AID, Goal::Heal { player: 0, amount: 1000.0 }),
        (icons::SHIELD_CHECK, Goal::Spare { player: 0, amount: 1000.0 }),
        (icons::LIGHTNING, Goal::Combo { count: 1 }),
    ]
}
/// `long`: how much time there is, for `Survive`.
pub fn goal(ui: &mut egui::Ui, goal: &mut Goal, long: &mut u32, owner: Owner, with: &mut With) {
    small(ui, hints::goal(goal));
    ui.push_id(owner, |ui| row(ui, |ui| match goal {
        Goal::Kill { player } => {
            if with.all.iter().all(|hero| hero.player == with.you) {
                small(ui, "Поставьте на поле ещё одного героя");
            }
            who(ui, "goal", player, with.all, Nobody::Every);
        }
        Goal::Destroy { kind, players } => {
            kind_of(ui, "goal", kind, with.search, with.known);
            side(ui, &format!("goal-side-{owner:?}"), players);
        }
        Goal::Slay { count } => {
            ui.label("Сколько");
            ui.add(egui::DragValue::new(count).range(1..=50));
        }
        Goal::Survive => {
            ui.label("Сколько");
            ui.add(egui::DragValue::new(long).range(0..=3600).suffix(" с"));
        }
        Goal::Reach { zone } => spot(ui, with.spot, owner, Piece::Zone, is_set(zone)),
        Goal::Hold { zone, seconds: long } => {
            spot(ui, with.spot, owner, Piece::Zone, is_set(zone));
            ui.label("простоять");
            seconds(ui, long, 600.0);
        }
        Goal::Dodge { player, count: many } | Goal::Land { player, count: many } => {
            who(ui, "goal", player, with.all, Nobody::Every);
            count(ui, many);
        }
        Goal::Stay { player, reach, seconds: long } => {
            who(ui, "goal", player, with.all, Nobody::No);
            ui.add(egui::DragValue::new(reach).range(1.0..=30.0).speed(0.1).max_decimals(1).prefix("не дальше "));
            seconds(ui, long, 600.0);
        }
        Goal::Deal { player, amount } | Goal::Spare { player, amount } => {
            who(ui, "goal", player, with.all, Nobody::Every);
            ui.add(egui::DragValue::new(amount).range(1.0..=1_000_000.0).speed(10.0).max_decimals(0).suffix(" урона"));
        }
        Goal::Heal { player, amount } => {
            who(ui, "goal", player, with.all, Nobody::Own);
            ui.add(egui::DragValue::new(amount).range(1.0..=1_000_000.0).speed(10.0).max_decimals(0).suffix(" здоровья"));
        }
        Goal::Combo { count: many } => {
            count(ui, many);
            small(ui, "Роль игрока задаёт повадка его героя: прокаст с переключателем «Нажимает сам игрок».");
        }
    }));
}

pub fn whens(you: u8) -> [When; 10] {
    [
        When::Time { seconds: 5.0 }, When::Between { from: 3.0, to: 8.0 }, When::Key { combo: String::new() }, When::Enter { zone: NOWHERE }, When::Weak { player: you, percent: 50.0 }, When::Death { player: you },
        When::Landed { player: 0, count: 1 }, When::Struck { player: 0, count: 1 }, When::Missed { player: 0, count: 1 }, When::Gone { kind: "FootmanMinion".to_owned(), players: Vec::new() },
    ]
}
pub fn when_title(when: &When) -> &'static str {
    match when {
        When::Time { .. } => "Через время",
        When::Between { .. } => "Через случайное время",
        When::Key { .. } => "По клавише",
        When::Enter { .. } => "Игрок вошёл в зону",
        When::Weak { .. } => "Мало здоровья",
        When::Death { .. } => "Герой погиб",
        When::Struck { .. } => "По игроку попали",
        When::Missed { .. } => "Игрок увернулся",
        When::Landed { .. } => "Игрок попал",
        When::Gone { .. } => "Юнитов больше нет",
    }
}
/// Which sort it is; another one begins with its own values.
pub fn choose_when(ui: &mut egui::Ui, when: &mut When, owner: Owner, with: &mut With) {
    egui::ComboBox::from_id_salt(("when", owner)).width(180.0).height(330.0).selected_text(when_title(when)).show_ui(ui, |ui| {
        for one in whens(with.you) {
            let same = std::mem::discriminant(&one) == std::mem::discriminant(when);
            if ui.selectable_label(same, when_title(&one)).on_hover_text(hints::when(&one)).clicked() && !same {
                *with.spot = matches!(one, When::Enter { .. }).then_some(Spot { owner, piece: Piece::Zone });
                *when = one;
            }
        }
    });
}
pub fn when(ui: &mut egui::Ui, when: &mut When, owner: Owner, with: &mut With) {
    small(ui, hints::when(when));
    ui.push_id(("when", owner), |ui| row(ui, |ui| match when {
        When::Time { seconds: at } => seconds(ui, at, 3600.0),
        When::Between { from, to } => {
            ui.label("от");
            seconds(ui, from, 3600.0);
            *to = to.max(*from);
            ui.label("до");
            seconds(ui, to, 3600.0);
        }
        When::Key { combo } => {
            let shown = (!combo.is_empty()).then_some(combo.as_str());
            if let Some(new) = engine_keys::key_button(ui, ("scenario key", owner), shown) {
                *combo = new.unwrap_or_default();
            }
        }
        When::Enter { zone } => spot(ui, with.spot, owner, Piece::Zone, is_set(zone)),
        When::Death { player } => who(ui, "who", player, with.all, Nobody::No),
        When::Weak { player, percent } => {
            who(ui, "who", player, with.all, Nobody::No);
            ui.label("меньше");
            ui.add(egui::DragValue::new(percent).range(1.0..=99.0).max_decimals(0).suffix(" %"));
        }
        When::Struck { player, count: many } | When::Missed { player, count: many } | When::Landed { player, count: many } => {
            who(ui, "who", player, with.all, Nobody::Every);
            count(ui, many);
        }
        When::Gone { kind, players } => {
            kind_of(ui, "kind", kind, with.search, with.known);
            side(ui, &format!("gone-side-{owner:?}"), players);
        }
    }));
}

pub fn all_does(you: u8, other: u8) -> [Does; 20] {
    let enemies = if you <= 5 { 12 } else { 11 };
    [
        Does::Say { text: String::new(), seconds: 4.0 },
        Does::Behave { player: other, habit: Habit::default() },
        Does::Units { kind: "FootmanMinion".to_owned(), player: enemies, count: 4, at: [0.0; 2], attack: None, spread: 0.0 },
        Does::Go { player: other, to: [0.0; 2], attack: true, spread: 0.0 },
        Does::Hunt { player: other, prey: you, difficulty: enter::MASTER.0 },
        Does::Ai { player: other, on: true, difficulty: 12 },
        Does::Bring { player: other, to: [0.0; 2], spread: 0.0 },
        Does::Effect { player: you, name: String::new(), how: How::Put, by: 0, seconds: 0.0 },
        Does::Vitals { player: you, life: 100.0, energy: 100.0 },
        Does::Refresh { player: you },
        Does::Cooldown { player: you, slot: "Ability1".to_owned(), seconds: 5.0 },
        Does::Charges { player: you, slot: "Ability1".to_owned(), left: 0 },
        Does::Talent { player: you, talent: String::new(), on: true },
        Does::Quests { player: you },
        Does::Level { player: you, level: 10 },
        Does::Waves { on: true },
        Does::Away { kind: "FootmanMinion".to_owned() },
        Does::Free { player: other },
        Does::Animate { player: you, name: String::new() },
        Does::Speed { speed: 0.5 },
    ]
}
pub fn does_word(does: &Does) -> &'static str {
    match does {
        Does::Say { .. } => "Подсказка",
        Does::Units { .. } => "Появляются юниты",
        Does::Go { .. } => "Герой идёт",
        Does::Ai { .. } => "ИИ героя",
        Does::Hunt { .. } => "Охота за героем",
        Does::Bring { .. } => "Герой появляется",
        Does::Animate { .. } => "Анимация",
        Does::Vitals { .. } => "Здоровье и мана",
        Does::Refresh { .. } => "Сбросить откаты",
        Does::Quests { .. } => "Квесты выполнены",
        Does::Level { .. } => "Уровень",
        Does::Waves { .. } => "Волны миньонов",
        Does::Speed { .. } => "Скорость времени",
        Does::Behave { .. } => "Повадка героя",
        Does::Free { .. } => "Снять повадку",
        Does::Away { .. } => "Убрать юнитов",
        Does::Effect { .. } => "Эффект на героя",
        Does::Cooldown { .. } => "Откат способности",
        Does::Charges { .. } => "Заряды способности",
        Does::Talent { .. } => "Талант",
    }
}
pub fn does_icon(does: &Does) -> &'static str {
    match does {
        Does::Say { .. } => icons::CHAT_TEXT,
        Does::Units { .. } | Does::Waves { .. } => icons::USERS_FOUR,
        Does::Go { .. } => icons::ARROW_BEND_UP_RIGHT,
        Does::Ai { .. } => icons::ROBOT,
        Does::Hunt { .. } => icons::CROSSHAIR,
        Does::Bring { .. } => icons::USER_PLUS,
        Does::Animate { .. } => icons::PERSON_ARMS_SPREAD,
        Does::Vitals { .. } => icons::HEARTBEAT,
        Does::Refresh { .. } => icons::ARROWS_CLOCKWISE,
        Does::Quests { .. } => icons::TROPHY,
        Does::Level { .. } => icons::STAIRS,
        Does::Speed { .. } => icons::GAUGE,
        Does::Behave { .. } => icons::PATH,
        Does::Free { .. } => icons::HAND_PALM,
        Does::Away { .. } => icons::ERASER,
        Does::Effect { .. } => icons::SPARKLE,
        Does::Cooldown { .. } => icons::CLOCK_COUNTDOWN,
        Does::Charges { .. } => icons::STACK,
        Does::Talent { .. } => icons::TREE_STRUCTURE,
    }
}
pub fn choose_does(ui: &mut egui::Ui, does: &mut Does, owner: Owner, with: &mut With) {
    let you = with.you;
    let other = with.all.iter().find(|hero| (hero.player <= 5) != (you <= 5)).or_else(|| with.all.iter().find(|hero| hero.player != you)).map_or(you, |hero| hero.player);
    egui::ComboBox::from_id_salt(("does", owner)).width(180.0).height(420.0).selected_text(does_word(does)).show_ui(ui, |ui| {
        for one in all_does(you, other) {
            let same = std::mem::discriminant(&one) == std::mem::discriminant(does);
            if ui.selectable_label(same, format!("{}  {}", does_icon(&one), does_word(&one))).on_hover_text(hints::does(&one)).clicked() && !same {
                *does = one;
            }
        }
    });
}
pub fn does(ui: &mut egui::Ui, does: &mut Does, owner: Owner, with: &mut With) {
    let id = format!("{owner:?}");
    small(ui, hints::does(does));
    ui.push_id(("does", owner), |ui| {
        if let Does::Behave { player, habit: one } = does {
            who(ui, "who", player, with.all, Nobody::No);
            return habit(ui, one, *player, owner, with);
        }
        row(ui, |ui| match does {
            Does::Say { text, seconds: long } => {
                ui.add(egui::TextEdit::multiline(text).hint_text("Что сказать игроку").desired_rows(1).desired_width(270.0));
                seconds(ui, long, 60.0);
            }
            Does::Units { kind, player, count, at, attack, spread: wide } => {
                kind_of(ui, "kind", kind, with.search, with.known);
                ui.add(egui::DragValue::new(count).range(1..=30).prefix("×"));
                let p = kit::pal(ui);
                kit::segmented(ui, &format!("step-side-{id}"), player, &[(11, "Синие", Some(p.team_blue)), (12, "Красные", Some(p.team_red))]);
                spot(ui, with.spot, owner, Piece::At, is_set(at));
                spread(ui, wide);
                let mut goes = attack.is_some();
                if ui.checkbox(&mut goes, "идут в атаку").changed() {
                    *attack = goes.then_some([0.0; 2]);
                    *with.spot = goes.then_some(Spot { owner, piece: Piece::Attack });
                }
                if let Some(to) = attack {
                    spot(ui, with.spot, owner, Piece::Attack, is_set(to));
                }
            }
            Does::Waves { on } => {
                let mut is = u8::from(*on);
                kit::segmented(ui, &format!("step-waves-{id}"), &mut is, &[(1, "Идут", None), (0, "Остановлены", None)]);
                *on = is == 1;
            }
            Does::Vitals { player, life, energy } => {
                who(ui, "who", player, with.all, Nobody::No);
                ui.add(egui::DragValue::new(life).range(1.0..=100.0).max_decimals(0).prefix("здоровье ").suffix(" %"));
                ui.add(egui::DragValue::new(energy).range(0.0..=100.0).max_decimals(0).prefix("мана ").suffix(" %"));
            }
            Does::Refresh { player } | Does::Quests { player } | Does::Free { player } => who(ui, "who", player, with.all, Nobody::No),
            Does::Away { kind } => kind_of(ui, "kind", kind, with.search, with.known),
            Does::Ai { player, on, difficulty } => {
                who(ui, "who", player, with.all, Nobody::No);
                let mut is = u8::from(*on);
                kit::segmented(ui, &format!("step-ai-{id}"), &mut is, &[(1, "Ведёт", None), (0, "Стоит", None)]);
                *on = is == 1;
                if *on {
                    ui.end_row();
                    enter::difficulty(ui, &format!("step ai {id}"), difficulty);
                }
            }
            Does::Hunt { player, prey, difficulty } => {
                who(ui, "who", player, with.all, Nobody::No);
                ui.label("идёт за");
                who(ui, "prey", prey, with.all, Nobody::No);
                enter::difficulty(ui, &format!("step hunt {id}"), difficulty);
                if *difficulty < enter::MASTER.0 {
                    ui.label(egui::RichText::new("Только подойдёт. Нападать сам будет лишь «Мастер»").size(12.0).color(kit::pal(ui).text_secondary));
                }
            }
            Does::Bring { player, to, spread: wide } => {
                who(ui, "who", player, with.all, Nobody::No);
                spot(ui, with.spot, owner, Piece::To, is_set(to));
                spread(ui, wide);
            }
            Does::Effect { player, name, how, by, seconds: long } => {
                who(ui, "who", player, with.all, Nobody::No);
                let was = *how;
                kit::segmented(ui, &format!("step-effect-{id}"), how, &[(How::Put, "Наложить", None), (How::Take, "Снять", None), (How::Strike, "Удар или лечение", None)]);
                if (was == How::Strike) != (*how == How::Strike) {
                    name.clear(); // the one is a behavior, the other an effect
                }
                ui.end_row(); // the three words and the list side by side are wider than the window
                effect(ui, name, *how == How::Strike, with);
                if *how == How::Put {
                    ui.add(egui::DragValue::new(long).range(0.0..=600.0).speed(0.1).custom_formatter(|x, _| if x <= 0.0 { "время как в игре".into() } else { format!("{x:.1} с") }));
                }
                if *how != How::Take {
                    ui.end_row();
                    ui.label("От кого");
                    who(ui, "by", by, with.all, Nobody::Himself);
                }
            }
            Does::Cooldown { player, slot, seconds: long } => {
                who(ui, "who", player, with.all, Nobody::No);
                slots(ui, "slot", slot);
                ui.label("готова через");
                seconds(ui, long, 600.0);
            }
            Does::Charges { player, slot, left } => {
                who(ui, "who", player, with.all, Nobody::No);
                slots(ui, "slot", slot);
                ui.label("осталось");
                ui.add(egui::DragValue::new(left).range(0..=50));
                small(ui, "Только у способностей с зарядами. У остальных ничего не изменится.");
            }
            Does::Talent { player, talent, on } => {
                who(ui, "who", player, with.all, Nobody::No);
                let mut is = u8::from(*on);
                kit::segmented(ui, &format!("step-talent-{id}"), &mut is, &[(1, "Взять", None), (0, "Убрать", None)]);
                *on = is == 1;
                talents(ui, talent, *player, with);
            }
            Does::Go { player, to, attack, spread: wide } => {
                who(ui, "who", player, with.all, Nobody::No);
                spot(ui, with.spot, owner, Piece::To, is_set(to));
                spread(ui, wide);
                ui.checkbox(attack, "нападает по пути");
            }
            Does::Animate { player, name } => {
                who(ui, "who", player, with.all, Nobody::No);
                room_for(ui, 198.0);
                egui::ComboBox::from_id_salt("clip").width(180.0).selected_text(if name.is_empty() { "Прекратить" } else { name.as_str() }).show_ui(ui, |ui| {
                    ui.selectable_value(name, String::new(), "Прекратить");
                    for one in with.animations {
                        ui.selectable_value(name, one.clone(), one);
                    }
                });
            }
            Does::Level { player, level } => {
                who(ui, "who", player, with.all, Nobody::No);
                ui.add(egui::DragValue::new(level).range(1..=30));
            }
            Does::Speed { speed } => {
                kit::segmented(ui, &format!("step-speed-{id}"), speed, &[(0.25, "¼", None), (0.5, "½", None), (1.0, "1", None), (2.0, "2", None)]);
            }
            Does::Behave { .. } => {}
        });
    });
}

/// How far beside the place it may come, another time somewhere else.
fn spread(ui: &mut egui::Ui, value: &mut f32) {
    ui.add(egui::DragValue::new(value).range(0.0..=20.0).speed(0.05).max_decimals(1).custom_formatter(|x, _| if x <= 0.0 { "точно там".into() } else { format!("разброс {x:.1}") })).on_hover_text("Каждый раз в другом месте круга с таким радиусом");
}
fn slots(ui: &mut egui::Ui, id: &str, slot: &mut String) {
    egui::ComboBox::from_id_salt(id).width(56.0).selected_text(slot_word(slot)).show_ui(ui, |ui| for (one, word) in &PARTS[..6] {
        ui.selectable_value(slot, (*one).to_owned(), *word);
    });
}
/// Those of the data that are no hero's own and always there.
const USUAL: [(&str, &str); 4] = [("Stun", "Оглушение"), ("Root", "Обездвиживание"), ("Silence", "Немота"), ("Unstoppable", "Неудержимость")];
fn effect(ui: &mut egui::Ui, name: &mut String, strikes: bool, with: &mut With) {
    let all = |lists: &Arc<Lists>| lists.clone();
    let lists = with.told.lists.as_ref().map(all);
    fn of(lists: &Lists, strikes: bool) -> &[One] {
        if strikes { &lists.effects } else { &lists.behaviors }
    }
    let word = |one: &One| if one.called.is_empty() { one.name.clone() } else { format!("{} · {}", one.called, one.name) };
    let shown = USUAL.iter().find(|one| !strikes && one.0 == name).map(|one| one.1.to_owned()).or_else(|| lists.as_ref().and_then(|lists| of(lists, strikes).iter().find(|one| one.name == *name)).map(word)).unwrap_or_else(|| name.clone());
    egui::ComboBox::from_id_salt("effect").width(250.0).height(380.0).selected_text(if shown.is_empty() { "Выберите эффект".to_owned() } else { shown }).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        ui.set_min_width(330.0);
        ui.set_min_height(360.0); // it opens before the lists are read and would stay as low as it was then
        let mut done = false;
        if !strikes {
            for (one, word) in USUAL {
                done |= ui.selectable_value(name, one.to_owned(), word).clicked();
            }
            ui.separator();
        }
        let Some(lists) = &lists else {
            with.told.wants_lists = true;
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Читаю эффекты из данных игры…");
            });
            return;
        };
        ui.add(egui::TextEdit::singleline(with.search).hint_text("Название или имя в данных игры").desired_width(300.0));
        if !strikes {
            let kind = &mut with.told.kind;
            egui::ComboBox::from_id_salt("effect kind").width(200.0).selected_text(kind.map_or("Любой вид", |kind| CATEGORIES[kind].1)).show_ui(ui, |ui| {
                ui.selectable_value(kind, None, "Любой вид");
                for (k, (_, label)) in CATEGORIES.iter().enumerate() {
                    ui.selectable_value(kind, Some(k), *label);
                }
            });
        }
        let needle = with.search.trim().to_lowercase();
        let kind = with.told.kind.filter(|_| !strikes);
        if needle.chars().count() < 2 && kind.is_none() {
            return small(ui, "Начните вводить имя героя или способности либо выберите вид.");
        }
        let fits = |one: &&One| kind.is_none_or(|kind| one.kinds.contains(&kind)) && (one.called.to_lowercase().contains(&needle) || one.name.to_lowercase().contains(&needle));
        for one in of(lists, strikes).iter().filter(fits).take(80) {
            let long = if one.lasts > 0.0 { format!("  {} с", one.lasts) } else { String::new() };
            done |= ui.selectable_value(name, one.name.clone(), format!("{}{long}", word(one))).clicked();
        }
        if done {
            with.search.clear();
            ui.close();
        }
    });
}
/// The talents of his hero, tier after tier.
fn talents(ui: &mut egui::Ui, talent: &mut String, player: u8, with: &mut With) {
    let Some(kind) = with.all.iter().find(|hero| hero.player == player).map(|hero| hero.kind.clone()) else { return small(ui, "Сначала поставьте героя на поле") };
    let Some(tree) = with.told.trees.get(&kind) else {
        with.told.wants_tree = Some(kind);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        ui.spinner();
        return;
    };
    let value = |one: &Talent| format!("{}:{}", one.tier, one.column);
    let shown = tree.iter().find(|one| value(&one.0) == *talent).map_or_else(|| if talent.is_empty() { "Выберите талант".to_owned() } else { talent.clone() }, |one| format!("{} ур. {}", one.0.level, one.1));
    egui::ComboBox::from_id_salt("talent").width(230.0).height(380.0).selected_text(shown).show_ui(ui, |ui| {
        let mut tier = 0;
        for (one, name) in tree {
            if std::mem::replace(&mut tier, one.tier) != one.tier {
                small(ui, format!("{} уровень", one.level));
            }
            ui.selectable_value(talent, value(one), name);
        }
    });
    if let Some((one, _)) = tree.iter().find(|one| value(&one.0) == *talent) {
        small(ui, format!("Герою нужен {} уровень.", one.level));
    }
}

fn moves_title(moves: &Moves) -> &'static str {
    match moves {
        Moves::Stand => "Стоит на месте",
        Moves::Wander { .. } => "Ходит случайно в круге",
        Moves::Box { .. } => "Ходит случайно в прямоугольнике",
        Moves::Route { .. } => "Идёт по маршруту",
        Moves::Keep { .. } => "Держит дистанцию",
        Moves::Chase { .. } => "Преследует",
        Moves::Flee { .. } => "Убегает",
        Moves::Strafe { .. } => "Качается из стороны в сторону",
        Moves::Guard { .. } => "Заслоняет собой",
    }
}
/// It belongs to a place on the ground.
fn is_somewhere(moves: &Moves) -> bool {
    matches!(moves, Moves::Wander { .. } | Moves::Box { .. } | Moves::Route { .. })
}
/// How he walks; no owner: only what needs no place on the ground.
fn walks(ui: &mut egui::Ui, moves: &mut Moves, owner: Option<Owner>, with: &mut With) {
    egui::ComboBox::from_id_salt("moves").width(236.0).height(330.0).selected_text(moves_title(moves)).show_ui(ui, |ui| {
        let you = with.you;
        let all = [
            Moves::Stand, Moves::Wander { zone: NOWHERE }, Moves::Box { at: [0.0; 2], size: [0.0; 2] }, Moves::Route { points: Vec::new(), turn: Turn::Loop },
            Moves::Keep { of: you, near: 6.0, far: 9.0 }, Moves::Chase { of: you }, Moves::Flee { of: you, far: FAR_ENOUGH }, Moves::Strafe { of: you }, Moves::Guard { whom: you, from: 0, far: 1.5 },
        ];
        for one in all.into_iter().filter(|one| owner.is_some() || !is_somewhere(one)) {
            let same = std::mem::discriminant(&one) == std::mem::discriminant(moves);
            if ui.selectable_label(same, moves_title(&one)).on_hover_text(hints::moves(&one)).clicked() && !same {
                let piece = match one { Moves::Wander { .. } | Moves::Box { .. } => Some(Piece::Area), Moves::Route { .. } => Some(Piece::Route), _ => None };
                *with.spot = piece.zip(owner).map(|(piece, owner)| Spot { owner, piece });
                *moves = one;
            }
        }
    });
    let Some(owner) = owner.or((!is_somewhere(moves)).then_some(Owner::Step(0))) else { return };
    match moves {
        Moves::Stand => {}
        Moves::Wander { zone } => spot(ui, with.spot, owner, Piece::Area, zone[2] > 0.0),
        Moves::Box { size, .. } => {
            spot(ui, with.spot, owner, Piece::Area, size[0] > 0.0);
            if size[0] > 0.0 {
                ui.add(egui::DragValue::new(&mut size[0]).range(1.0..=80.0).speed(0.1).max_decimals(1).prefix("ширина "));
                ui.add(egui::DragValue::new(&mut size[1]).range(1.0..=80.0).speed(0.1).max_decimals(1).prefix("высота "));
            }
        }
        Moves::Route { points, turn } => {
            spot(ui, with.spot, owner, Piece::Route, !points.is_empty());
            if !points.is_empty() {
                if kit::icon_button(ui, icons::ARROW_U_UP_LEFT, false, true, "Убрать последнюю точку", None).clicked() {
                    points.pop();
                }
                if kit::icon_button(ui, icons::TRASH, false, true, "Начать маршрут заново", None).clicked() {
                    points.clear();
                }
            }
            kit::segmented(ui, &format!("turn-{owner:?}"), turn, &[(Turn::Loop, "По кругу", None), (Turn::Back, "Туда и обратно", None), (Turn::Once, "Один раз", None)]);
        }
        Moves::Keep { of, near, far } => {
            who(ui, "of", of, with.all, Nobody::Nearest);
            ui.add(egui::DragValue::new(near).range(0.0..=30.0).speed(0.1).max_decimals(1).prefix("от "));
            ui.add(egui::DragValue::new(far).range(*near..=40.0).speed(0.1).max_decimals(1).prefix("до "));
        }
        Moves::Guard { whom, from, far } => {
            who(ui, "whom", whom, with.all, Nobody::No);
            ui.label("от");
            who(ui, "from", from, with.all, Nobody::Nearest);
            ui.add(egui::DragValue::new(far).range(0.5..=10.0).speed(0.05).max_decimals(1).prefix("на "));
        }
        Moves::Flee { of, far } => {
            who(ui, "of", of, with.all, Nobody::Nearest);
            ui.add(egui::DragValue::new(far).range(1.0..=40.0).speed(0.1).max_decimals(1).prefix("пока ближе "));
        }
        Moves::Chase { of } | Moves::Strafe { of } => who(ui, "of", of, with.all, Nobody::Nearest),
    }
}
fn apart(ui: &mut egui::Ui, value: &mut f32) {
    ui.add(egui::DragValue::new(value).range(0.0..=15.0).speed(0.05).max_decimals(1).custom_formatter(|x, _| if x <= 0.0 { "с любой дистанции".into() } else { format!("не ближе {x:.1}") })).on_hover_text("Ближе этого обычными атаками не бьёт: стрелок отходит, а не стоит вплотную");
}
/// What he does instead while something is so.
fn rules(ui: &mut egui::Ui, rules: &mut Vec<Rule>, with: &mut With) {
    let p = kit::pal(ui);
    let (mut gone, mut up) = (None, None);
    for (k, rule) in rules.iter_mut().enumerate() {
        ui.push_id(("rule", k), |ui| kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            row(ui, |ui| {
                ui.label(kit::semibold("Если", 13.0).color(p.text));
                let word = |when: &Sees| match when { Sees::Weak { .. } => "мало здоровья", Sees::Near { .. } => "герой близко", Sees::Far { .. } => "герой далеко" };
                egui::ComboBox::from_id_salt("sees").width(130.0).selected_text(word(&rule.when)).show_ui(ui, |ui| for one in [Sees::Weak { of: 0, percent: 30.0 }, Sees::Near { of: with.you, far: 5.0 }, Sees::Far { of: with.you, far: 10.0 }] {
                    let same = std::mem::discriminant(&one) == std::mem::discriminant(&rule.when);
                    if ui.selectable_label(same, word(&one)).clicked() && !same {
                        rule.when = one;
                    }
                });
                if kit::icon_button(ui, icons::ARROW_UP, false, k > 0, "Важнее", None).clicked() {
                    up = Some(k);
                }
                if kit::icon_button(ui, icons::TRASH, false, true, "Убрать условие", None).clicked() {
                    gone = Some(k);
                }
                ui.end_row();
                match &mut rule.when {
                    Sees::Weak { of, percent } => {
                        who(ui, "weak", of, with.all, Nobody::Himself);
                        ui.add(egui::DragValue::new(percent).range(1.0..=100.0).max_decimals(0).prefix("меньше ").suffix(" %"));
                    }
                    Sees::Near { of, far } => {
                        who(ui, "near", of, with.all, Nobody::Nearest);
                        ui.add(egui::DragValue::new(far).range(0.5..=40.0).speed(0.1).max_decimals(1).prefix("ближе "));
                    }
                    Sees::Far { of, far } => {
                        who(ui, "far", of, with.all, Nobody::Nearest);
                        ui.add(egui::DragValue::new(far).range(0.5..=40.0).speed(0.1).max_decimals(1).prefix("дальше "));
                    }
                }
            });
            row(ui, |ui| walks(ui, &mut rule.moves, None, with));
            row(ui, |ui| {
                let mut hits = rule.attack.is_some();
                if ui.checkbox(&mut hits, "бьёт").changed() {
                    rule.attack = hits.then_some(0);
                }
                if let Some(of) = &mut rule.attack {
                    who(ui, "rule attack", of, with.all, Nobody::Nearest);
                    apart(ui, &mut rule.apart);
                }
                ui.checkbox(&mut rule.casts, "делает прокасты");
            });
        }));
    }
    if let Some(k) = up {
        rules.swap(k - 1, k);
    }
    if let Some(k) = gone {
        rules.remove(k);
    }
    if kit::button(ui, Some(icons::PLUS), "Добавить условие", false).clicked() {
        let (when, moves) = if rules.is_empty() { (Sees::Weak { of: 0, percent: 30.0 }, Moves::Flee { of: with.you, far: FAR_ENOUGH }) } else { (Sees::Near { of: with.you, far: 5.0 }, Moves::Chase { of: with.you }) };
        rules.push(Rule { when, casts: !matches!(moves, Moves::Flee { .. }), attack: (!matches!(moves, Moves::Flee { .. })).then_some(0), moves, apart: 0.0 });
    }
    if rules.len() > 1 {
        small(ui, "Если верны сразу несколько условий, действует верхнее.");
    }
}
/// The parts of a combo, as the user reads them.
pub const PARTS: [(&str, &str); 12] = [
    ("Ability1", "Q"), ("Ability2", "W"), ("Ability3", "E"), ("Heroic", "R"), ("Trait", "D"), ("Mount", "Z"),
    ("hit", "если попал"), ("held", "когда схвачен"), ("wait0.3", "пауза"), ("near4", "подойти"), ("use", "портал или корабль"), ("go", "дальше свободен"),
];
pub fn slot_word(slot: &str) -> &str {
    PARTS.iter().find(|part| part.0 == slot).map_or(slot, |part| part.1)
}
/// "after2.Heroic": whose button is waited for, and which.
fn awaited(step: &str) -> Option<(u8, &str)> {
    let (player, slot) = step.strip_prefix("after")?.split_once('.')?;
    Some((player.parse().ok()?, slot))
}
/// "near4@2": how near, and to whom (0: to whom the combo is for).
fn beside(step: &str) -> Option<(f32, u8)> {
    let (far, of) = step.strip_prefix("near")?.split_once('@').unwrap_or((&step[4..], "0"));
    Some((far.parse().ok()?, of.parse().ok()?))
}
pub fn step_word(step: &str, name: &dyn Fn(u8) -> String) -> String {
    if let Some(long) = step.strip_prefix("wait") {
        return format!("{long} с");
    }
    if let Some((player, slot)) = awaited(step) {
        return format!("после {}: {}", name(player), slot_word(slot));
    }
    if let Some((far, of)) = beside(step) {
        return if of == 0 { format!("подойти на {far}") } else { format!("подойти на {far}: {}", name(of)) };
    }
    let (plain, away) = step.strip_suffix(">away").map_or((step, ""), |plain| (plain, " от себя"));
    let (slot, at) = plain.split_once('@').unwrap_or((plain, ""));
    let word = slot_word(slot);
    if let Ok(player) = at.parse::<u8>() {
        return format!("{word} в героя {}{away}", name(player));
    }
    format!("{word}{}{away}", match at { "self" => " на себя", "unit" => " в цель", "between" => " между", "other" => " в другого", "again" => " туда же", "most" => " где больше врагов", _ => "" })
}
/// How a hero plays, for one level of four.
pub const LEVELS: [&str; 4] = ["Лёгкий", "Средний", "Сложный", "Мастер"];
pub fn habit(ui: &mut egui::Ui, habit: &mut Habit, player: u8, owner: Owner, with: &mut With) {
    let p = kit::pal(ui);
    let title = |ui: &mut egui::Ui, icon: &str, text: &str| {
        ui.add_space(4.0);
        ui.label(kit::semibold(format!("{icon}  {text}"), 13.0).color(p.text));
    };
    if player == with.you && habit.judge.is_none() {
        small(ui, "Этим героем управляет игрок, поэтому сама повадка на него не действует. Добавьте прокаст и включите «Нажимает сам игрок»: клиент будет говорить, что и когда нажать.");
    }
    title(ui, icons::PATH, "Движение");
    row(ui, |ui| walks(ui, &mut habit.moves, Some(owner), with));
    let mut tied = habit.leash.is_some();
    if kit::switch_row(ui, icons::CIRCLE_DASHED, "Не выходит из зоны", &mut tied) {
        habit.leash = tied.then_some(NOWHERE);
        *with.spot = tied.then_some(Spot { owner, piece: Piece::Leash });
    }
    if let Some(zone) = &habit.leash {
        spot(ui, with.spot, owner, Piece::Leash, zone[2] > 0.0);
    }
    let mut dodges = habit.dodge > 0.0;
    if kit::switch_row(ui, icons::PERSON_SIMPLE_RUN, "Уклоняется от способностей", &mut dodges) {
        habit.dodge = if dodges { 60.0 } else { 0.0 };
    }
    if dodges {
        row(ui, |ui| {
            ui.add(egui::Slider::new(&mut habit.dodge, 5.0..=100.0).max_decimals(0).suffix(" %"));
            ui.add(egui::DragValue::new(&mut habit.react).range(0.0..=1500.0).speed(5.0).max_decimals(0).prefix("реакция ").suffix(" мс"));
        });
    }
    let mut hits = habit.attack.is_some();
    if kit::switch_row(ui, icons::SWORD, "Бьёт обычными атаками", &mut hits) {
        habit.attack = hits.then_some(0);
    }
    if let Some(of) = &mut habit.attack {
        row(ui, |ui| {
            who(ui, "attack", of, with.all, Nobody::Nearest);
            apart(ui, &mut habit.apart);
        });
    }
    title(ui, icons::GIT_BRANCH, "Условия");
    rules(ui, &mut habit.rules, with);
    title(ui, icons::LIGHTNING, "Прокасты");
    let mut gone = None;
    let shared = habit.once.is_some() || habit.judge.is_some();
    for (k, combo) in habit.combos.iter_mut().enumerate() {
        ui.push_id(("combo", k), |ui| kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            row(ui, |ui| {
                who(ui, "at", &mut combo.at, with.all, Nobody::Nearest);
                if kit::icon_button(ui, icons::TRASH, false, true, "Убрать прокаст", None).clicked() {
                    gone = Some(k);
                }
            });
            steps(ui, combo, with.all, shared && k == 0);
            row(ui, |ui| {
                ui.add(egui::DragValue::new(&mut combo.every).range(0.5..=60.0).speed(0.05).max_decimals(1).prefix("каждые ").suffix(" с"));
                ui.add(egui::DragValue::new(&mut combo.least).range(0.0..=combo.range).speed(0.1).max_decimals(1).prefix("с дистанции от "));
                ui.add(egui::DragValue::new(&mut combo.range).range(1.0..=40.0).speed(0.1).max_decimals(1).prefix("до "));
                ui.add(egui::DragValue::new(&mut combo.aim).range(0.0..=100.0).speed(0.5).max_decimals(0).prefix("точность ").suffix(" %"));
            });
        }));
    }
    if let Some(k) = gone {
        habit.combos.remove(k);
    }
    let kind = with.all.iter().find(|hero| hero.player == player).map_or("", |hero| hero.kind.as_str());
    ui.menu_button(RichText::new(format!("{}  Добавить прокаст", icons::PLUS)).size(13.0), |ui| {
        ui.set_min_width(260.0);
        let mut new = None;
        for known in KNOWN.iter().filter(|known| known.hero == kind) {
            if kit::menu_item(ui, icons::LIGHTNING, known.title, None, true).clicked() {
                new = Some(known.combo(with.you));
            }
        }
        for (slot, key) in &PARTS[..4] {
            if kit::menu_item(ui, icons::CURSOR_CLICK, &format!("Одна способность: {key}"), None, true).clicked() {
                new = Some(Combo { at: with.you, every: 5.0, aim: 70.0, range: 10.0, least: 0.0, steps: vec![(*slot).to_owned()] });
            }
        }
        if let Some(new) = new {
            habit.combos.push(new);
            ui.close();
        }
    });
    if !habit.combos.is_empty() {
        kit::switch_row(ui, icons::BATTERY_FULL, "Мана и откаты не кончаются", &mut habit.fresh);
        let mut is_once = habit.once.is_some();
        if kit::switch_row(ui, icons::NUMBER_CIRCLE_ONE, "Первый прокаст только один раз", &mut is_once) {
            habit.once = is_once.then_some(2.0);
        }
        if let Some(after) = &mut habit.once {
            row(ui, |ui| {
                ui.label("через");
                seconds(ui, after, 600.0);
            });
            small(ui, "До него герой стоит, потом двигается, бьёт и делает остальные прокасты.");
        }
        if player == with.you {
            let mut his = habit.judge.is_some();
            if kit::switch_row(ui, icons::HAND_TAP, "Нажимает сам игрок", &mut his) {
                habit.judge = his.then_some(1.5);
            }
            if let Some(window) = &mut habit.judge {
                row(ui, |ui| {
                    ui.label("успеть за");
                    ui.add(egui::DragValue::new(window).range(0.1..=10.0).speed(0.02).max_decimals(1).suffix(" с"));
                });
                small(ui, "Героем управляет игрок. Первый прокаст говорит, что и когда ему нажать, и считает, вовремя ли это сделано. К нему подходит цель «Сыграть свою роль в комбинации».");
            }
        } else {
            habit.judge = None;
        }
    }
    title(ui, icons::GAUGE, "Насколько хорош");
    row(ui, |ui| for (level, word) in LEVELS.iter().enumerate() {
        if kit::button(ui, None, word, false).clicked() {
            habit.plays_at(level);
        }
    });
}
/// The parts of a combo one after another: a press takes one away, the right button says at whom.
fn steps(ui: &mut egui::Ui, combo: &mut Combo, all: &[Hero], shared: bool) {
    let p = kit::pal(ui);
    let name = |player: u8| name_of(all, player);
    row(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        let mut gone = None;
        for (k, step) in combo.steps.iter_mut().enumerate() {
            if k > 0 {
                ui.label(RichText::new(icons::CARET_RIGHT).size(11.0).color(p.text_secondary));
            }
            let chip = ui.menu_button(kit::semibold(step_word(step, &name), 13.0), |ui| {
                ui.set_min_width(200.0);
                if let Some(long) = step.strip_prefix("wait").and_then(|long| long.parse::<f32>().ok()) {
                    let mut long = long;
                    if ui.add(egui::Slider::new(&mut long, 0.05..=5.0).max_decimals(2).suffix(" с")).changed() {
                        *step = format!("wait{long}");
                    }
                } else if let Some((player, slot)) = awaited(step) {
                    let (mut player, mut slot) = (player, slot.to_owned());
                    small(ui, "Продолжит, когда этот герой нажмёт эту кнопку");
                    who(ui, "after", &mut player, all, Nobody::No);
                    slots(ui, "after slot", &mut slot);
                    *step = format!("after{player}.{slot}");
                } else if let Some((far, of)) = beside(step) {
                    let (mut far, mut of) = (far, of);
                    small(ui, "Идёт, пока не окажется так близко");
                    ui.add(egui::Slider::new(&mut far, 0.5..=15.0).max_decimals(1));
                    egui::ComboBox::from_id_salt("near").width(150.0).selected_text(if of == 0 { "К цели прокаста".to_owned() } else { name(of) }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut of, 0, "К цели прокаста");
                        for hero in all {
                            ui.selectable_value(&mut of, hero.player, &hero.name);
                        }
                    });
                    *step = if of == 0 { format!("near{far}") } else { format!("near{far}@{of}") };
                } else if step == "use" {
                    small(ui, "Войти в портал или на корабль, которые поставил союзник");
                } else if step == "go" {
                    small(ui, "С этого места герой уже двигается и бьёт, хотя прокаст не закончен");
                } else if !matches!(step.as_str(), "hit" | "held") {
                    let slot = step.split(['@', '>']).next().unwrap_or_default().to_owned();
                    for (ending, word) in [("", "Туда, где он будет"), ("@unit", "В самого героя"), ("@self", "На себя"), ("@between", "Между собой и целью"), ("@other", "В другого врага или в то, что сам поставил"), ("@again", "Туда же, куда стянул"), ("@most", "Туда, где больше всего врагов"), (">away", "Отбросить от себя")] {
                        let new = format!("{slot}{ending}");
                        if ui.selectable_label(*step == new, word).clicked() {
                            *step = new;
                            ui.close();
                        }
                    }
                    for hero in all {
                        let new = format!("{slot}@{}", hero.player);
                        if ui.selectable_label(*step == new, format!("В героя {}", hero.name)).clicked() {
                            *step = new;
                            ui.close();
                        }
                    }
                }
                if kit::menu_item(ui, icons::TRASH, "Убрать", None, true).clicked() {
                    gone = Some(k);
                    ui.close();
                }
            });
            chip.response.on_hover_text("Нажмите, чтобы изменить");
        }
        if let Some(k) = gone {
            combo.steps.remove(k);
        }
        ui.menu_button(RichText::new(icons::PLUS).size(13.0), |ui| {
            ui.set_min_width(170.0);
            if let Some(other) = all.first().filter(|_| kit::menu_item(ui, icons::USERS, "после способности другого", None, all.len() > 1).clicked()) {
                combo.steps.push(format!("after{}.Ability1", other.player));
                ui.close();
            }
            // free to go on he only is after the one that is done once
            for (part, word) in PARTS.into_iter().filter(|part| part.0 != "go" || shared) {
                if ui.selectable_label(false, word).clicked() {
                    combo.steps.push(part.to_owned());
                    ui.close();
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    /// As wide as the fields beside the plan are (`plan_view::INSPECTOR`), the narrowest place they stand in.
    const WIDE: f32 = 342.0;
    /// How wide it comes out when it may be `WIDE`.
    fn width(context: &egui::Context, mut draw: impl FnMut(&mut egui::Ui, &mut With)) -> f32 {
        let all: Vec<Hero> = [(1, "Лейтенант Моралес"), (2, "Малфурион"), (6, "Сержант Кувалда")].into_iter().map(|(player, name)| Hero { player, unit: player.into(), name: name.to_owned(), kind: String::new(), face: None }).collect();
        let (mut told, mut search, mut spot, mut wide) = (Told::default(), String::new(), None, 0.0);
        // the second time it is laid out with what the first one has learned
        for _ in 0..2 {
            let _ = context.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1600.0, 4000.0))), ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let inside = ui.scope(|ui| {
                        ui.set_max_width(WIDE);
                        draw(ui, &mut With { all: &all, you: 1, known: &[], animations: &[], told: &mut told, search: &mut search, spot: &mut spot });
                    });
                    wide = inside.response.rect.width();
                });
            });
        }
        wide
    }
    #[test]
    fn nothing_is_wider_than_its_column() {
        let context = egui::Context::default();
        crate::theme::apply(&context, crate::theme::Theme::Dark);
        let mut wrong = Vec::new();
        let mut look = |what: String, wide: f32| if wide > WIDE + 1.0 { wrong.push(format!("{what}: {wide:.0}")) };
        for (_, mut one) in new_goals(1, 6, 2) {
            look(format!("{one:?}"), width(&context, |ui, with| goal(ui, &mut one, &mut 30, Owner::Step(0), with)));
        }
        for mut one in whens(1) {
            look(format!("{one:?}"), width(&context, |ui, with| when(ui, &mut one, Owner::Step(0), with)));
        }
        for mut one in all_does(1, 6) {
            look(format!("{one:?}"), width(&context, |ui, with| does(ui, &mut one, Owner::Step(0), with)));
        }
        let moves = [
            Moves::Wander { zone: [5.0, 5.0, 4.0] }, Moves::Box { at: [5.0; 2], size: [4.0; 2] }, Moves::Route { points: vec![[1.0; 2], [5.0; 2]], turn: Turn::Loop }, Moves::Keep { of: 1, near: 6.0, far: 9.0 },
            Moves::Chase { of: 1 }, Moves::Flee { of: 0, far: 9.0 }, Moves::Strafe { of: 1 }, Moves::Guard { whom: 1, from: 0, far: 1.5 },
        ];
        for moves in moves {
            let sees = [Sees::Weak { of: 2, percent: 100.0 }, Sees::Near { of: 1, far: 12.5 }, Sees::Far { of: 6, far: 12.5 }];
            let rules = sees.into_iter().map(|when| Rule { when, moves: if is_somewhere(&moves) { Moves::Stand } else { moves.clone() }, attack: Some(0), apart: 3.0, casts: true }).collect();
            let mut one = Habit { moves: moves.clone(), attack: Some(1), dodge: 50.0, rules, combos: vec![Combo { at: 1, every: 5.0, aim: 70.0, range: 10.0, least: 2.0, steps: ["near6", "after2.Ability1", "Ability1@most", "Heroic@2", "go"].map(String::from).to_vec() }], judge: Some(1.5), once: Some(2.0), apart: 3.0, ..Default::default() };
            look(format!("habit {moves:?}"), width(&context, |ui, with| habit(ui, &mut one, 6, Owner::Step(0), with)));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
    #[test]
    fn a_number_has_its_word() {
        for (how_many, word) in [(1, " раз"), (2, " раза"), (4, " раза"), (5, " раз"), (12, " раз"), (22, " раза"), (112, " раз")] {
            assert_eq!(times(how_many), word, "{how_many}");
        }
    }
    #[test]
    fn a_step_is_told() {
        let name = |player: u8| format!("Г{player}");
        let words: Vec<String> = ["Ability1", "Heroic@2", "after3.Ability2", "near4", "near1.5@2", "wait0.3", "Ability1@most", "use", "Ability2>away"].iter().map(|step| step_word(step, &name)).collect();
        assert_eq!(words, ["Q", "R в героя Г2", "после Г3: W", "подойти на 4", "подойти на 1.5: Г2", "0.3 с", "Q где больше врагов", "портал или корабль", "W от себя"]);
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
