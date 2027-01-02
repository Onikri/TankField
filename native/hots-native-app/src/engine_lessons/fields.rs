//! What a goal, an event and a deed are edited with: the same fields in the lists of the builder and in the nodes of a plan. A place on the ground is
//! asked for by a `Spot`: whose it is and which of its places.
use super::habit::{Combo, Habit, Moves, Turn, KNOWN};
use super::plan::{Act, Plan};
use super::scenario::{Does, Goal, Scenario, Step, When};
use super::{enter, tasks};
use crate::ar::draw::Catch;
use crate::egui::{self, RichText, Vec2};
use crate::engine_keys;
use crate::ui::kit;
use egui_phosphor::regular as icons;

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
/// All the fields need beside the thing itself.
pub struct With<'a> {
    pub all: &'a [Hero],
    pub you: u8,
    /// The kinds of units the data has.
    pub known: &'a [String],
    pub animations: &'a [String],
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
}
/// One of the heroes there; 0 can mean all of the other side at once, or the nearest of them.
pub fn who(ui: &mut egui::Ui, id: impl std::hash::Hash, player: &mut u8, all: &[Hero], nobody: Nobody) {
    let name = |player: u8| match (player, nobody) {
        (0, Nobody::Nearest) => "Ближайший враг".to_owned(),
        (0, _) => "Все герои врага".to_owned(),
        _ => all.iter().find(|hero| hero.player == player).map_or_else(|| format!("Игрок {player}"), |hero| hero.name.clone()),
    };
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
fn count(ui: &mut egui::Ui, value: &mut u32) {
    ui.add(egui::DragValue::new(value).range(1..=200).suffix(" раз"));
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
    }
}
/// Every sort of goal as it begins, with its sign.
pub fn new_goals(you: u8, enemy: u8, friend: u8) -> [(&'static str, Goal); 9] {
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
    ]
}
/// `long`: how much time there is, for `Survive`.
pub fn goal(ui: &mut egui::Ui, goal: &mut Goal, long: &mut u32, owner: Owner, with: &mut With) {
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
    }));
}

pub fn whens(you: u8) -> [When; 9] {
    [
        When::Time { seconds: 5.0 }, When::Key { combo: String::new() }, When::Enter { zone: NOWHERE }, When::Weak { player: you, percent: 50.0 }, When::Death { player: you },
        When::Landed { player: 0, count: 1 }, When::Struck { player: 0, count: 1 }, When::Missed { player: 0, count: 1 }, When::Gone { kind: "FootmanMinion".to_owned(), players: Vec::new() },
    ]
}
pub fn when_title(when: &When) -> &'static str {
    match when {
        When::Time { .. } => "Через время",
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
            if ui.selectable_label(same, when_title(&one)).clicked() && !same {
                *with.spot = matches!(one, When::Enter { .. }).then_some(Spot { owner, piece: Piece::Zone });
                *when = one;
            }
        }
    });
}
pub fn when(ui: &mut egui::Ui, when: &mut When, owner: Owner, with: &mut With) {
    ui.push_id(("when", owner), |ui| row(ui, |ui| match when {
        When::Time { seconds: at } => seconds(ui, at, 3600.0),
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

pub fn all_does(you: u8, other: u8) -> [Does; 16] {
    let enemies = if you <= 5 { 12 } else { 11 };
    [
        Does::Say { text: String::new(), seconds: 4.0 },
        Does::Behave { player: other, habit: Habit::default() },
        Does::Units { kind: "FootmanMinion".to_owned(), player: enemies, count: 4, at: [0.0; 2], attack: None },
        Does::Go { player: other, to: [0.0; 2], attack: true },
        Does::Hunt { player: other, prey: you, difficulty: enter::MASTER.0 },
        Does::Ai { player: other, on: true, difficulty: 12 },
        Does::Bring { player: other, to: [0.0; 2] },
        Does::Vitals { player: you, life: 100.0, energy: 100.0 },
        Does::Refresh { player: you },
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
    }
}
pub fn choose_does(ui: &mut egui::Ui, does: &mut Does, owner: Owner, with: &mut With) {
    let you = with.you;
    let other = with.all.iter().find(|hero| (hero.player <= 5) != (you <= 5)).or_else(|| with.all.iter().find(|hero| hero.player != you)).map_or(you, |hero| hero.player);
    egui::ComboBox::from_id_salt(("does", owner)).width(180.0).height(420.0).selected_text(does_word(does)).show_ui(ui, |ui| {
        for one in all_does(you, other) {
            let same = std::mem::discriminant(&one) == std::mem::discriminant(does);
            if ui.selectable_label(same, format!("{}  {}", does_icon(&one), does_word(&one))).clicked() && !same {
                *does = one;
            }
        }
    });
}
pub fn does(ui: &mut egui::Ui, does: &mut Does, owner: Owner, with: &mut With) {
    let id = format!("{owner:?}");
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
            Does::Units { kind, player, count, at, attack } => {
                kind_of(ui, "kind", kind, with.search, with.known);
                ui.add(egui::DragValue::new(count).range(1..=30).prefix("×"));
                let p = kit::pal(ui);
                kit::segmented(ui, &format!("step-side-{id}"), player, &[(11, "Синие", Some(p.team_blue)), (12, "Красные", Some(p.team_red))]);
                spot(ui, with.spot, owner, Piece::At, is_set(at));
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
            Does::Bring { player, to } => {
                who(ui, "who", player, with.all, Nobody::No);
                spot(ui, with.spot, owner, Piece::To, is_set(to));
            }
            Does::Go { player, to, attack } => {
                who(ui, "who", player, with.all, Nobody::No);
                spot(ui, with.spot, owner, Piece::To, is_set(to));
                ui.checkbox(attack, "нападает по пути");
            }
            Does::Animate { player, name } => {
                who(ui, "who", player, with.all, Nobody::No);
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
/// The parts of a combo, as the user reads them.
pub const PARTS: [(&str, &str); 9] = [
    ("Ability1", "Q"), ("Ability2", "W"), ("Ability3", "E"), ("Heroic", "R"), ("Trait", "D"), ("Mount", "Z"),
    ("hit", "если попал"), ("held", "когда схвачен"), ("wait0.3", "пауза"),
];
pub fn step_word(step: &str) -> String {
    if let Some(long) = step.strip_prefix("wait") {
        return format!("{long} с");
    }
    let (plain, away) = step.strip_suffix(">away").map_or((step, ""), |plain| (plain, " от себя"));
    let (slot, at) = plain.split_once('@').unwrap_or((plain, ""));
    let word = PARTS.iter().find(|part| part.0 == slot).map_or(slot, |part| part.1);
    format!("{word}{}{away}", match at { "self" => " на себя", "unit" => " в цель", "between" => " между", "other" => " в другого", "again" => " туда же", _ => "" })
}
/// How a hero plays, for one level of four.
pub const LEVELS: [&str; 4] = ["Лёгкий", "Средний", "Сложный", "Мастер"];
pub fn habit(ui: &mut egui::Ui, habit: &mut Habit, player: u8, owner: Owner, with: &mut With) {
    let p = kit::pal(ui);
    let title = |ui: &mut egui::Ui, icon: &str, text: &str| {
        ui.add_space(4.0);
        ui.label(kit::semibold(format!("{icon}  {text}"), 13.0).color(p.text));
    };
    title(ui, icons::PATH, "Движение");
    row(ui, |ui| {
        egui::ComboBox::from_id_salt("moves").width(236.0).height(330.0).selected_text(moves_title(&habit.moves)).show_ui(ui, |ui| {
            let you = with.you;
            let all = [
                Moves::Stand, Moves::Wander { zone: NOWHERE }, Moves::Box { at: [0.0; 2], size: [0.0; 2] }, Moves::Route { points: Vec::new(), turn: Turn::Loop },
                Moves::Keep { of: you, near: 6.0, far: 9.0 }, Moves::Chase { of: you }, Moves::Flee { of: you }, Moves::Strafe { of: you }, Moves::Guard { whom: you, from: 0, far: 1.5 },
            ];
            for one in all {
                let same = std::mem::discriminant(&one) == std::mem::discriminant(&habit.moves);
                if ui.selectable_label(same, moves_title(&one)).clicked() && !same {
                    let piece = match one { Moves::Wander { .. } | Moves::Box { .. } => Some(Piece::Area), Moves::Route { .. } => Some(Piece::Route), _ => None };
                    *with.spot = piece.map(|piece| Spot { owner, piece });
                    habit.moves = one;
                }
            }
        });
        match &mut habit.moves {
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
            Moves::Chase { of } | Moves::Flee { of } | Moves::Strafe { of } => who(ui, "of", of, with.all, Nobody::Nearest),
        }
    });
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
        who(ui, "attack", of, with.all, Nobody::Nearest);
    }
    title(ui, icons::LIGHTNING, "Прокасты");
    let mut gone = None;
    for (k, combo) in habit.combos.iter_mut().enumerate() {
        ui.push_id(("combo", k), |ui| kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            row(ui, |ui| {
                who(ui, "at", &mut combo.at, with.all, Nobody::Nearest);
                if kit::icon_button(ui, icons::TRASH, false, true, "Убрать прокаст", None).clicked() {
                    gone = Some(k);
                }
            });
            steps(ui, combo);
            row(ui, |ui| {
                ui.add(egui::DragValue::new(&mut combo.every).range(0.5..=60.0).speed(0.05).max_decimals(1).prefix("каждые ").suffix(" с"));
                ui.add(egui::DragValue::new(&mut combo.range).range(1.0..=40.0).speed(0.1).max_decimals(1).prefix("с дистанции "));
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
                new = Some(Combo { at: with.you, every: 5.0, aim: 70.0, range: 10.0, steps: vec![(*slot).to_owned()] });
            }
        }
        if let Some(new) = new {
            habit.combos.push(new);
            ui.close();
        }
    });
    if !habit.combos.is_empty() {
        kit::switch_row(ui, icons::BATTERY_FULL, "Мана и откаты не кончаются", &mut habit.fresh);
    }
    title(ui, icons::GAUGE, "Насколько хорош");
    row(ui, |ui| for (level, word) in LEVELS.iter().enumerate() {
        if kit::button(ui, None, word, false).clicked() {
            habit.plays_at(level);
        }
    });
}
/// The parts of a combo one after another: a press takes one away, the right button says at whom.
fn steps(ui: &mut egui::Ui, combo: &mut Combo) {
    let p = kit::pal(ui);
    row(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        let mut gone = None;
        for (k, step) in combo.steps.iter_mut().enumerate() {
            if k > 0 {
                ui.label(RichText::new(icons::CARET_RIGHT).size(11.0).color(p.text_secondary));
            }
            let chip = ui.menu_button(kit::semibold(step_word(step), 13.0), |ui| {
                ui.set_min_width(200.0);
                if let Some(long) = step.strip_prefix("wait").and_then(|long| long.parse::<f32>().ok()) {
                    let mut long = long;
                    if ui.add(egui::Slider::new(&mut long, 0.05..=5.0).max_decimals(2).suffix(" с")).changed() {
                        *step = format!("wait{long}");
                    }
                } else if !matches!(step.as_str(), "hit" | "held") {
                    let slot = step.split(['@', '>']).next().unwrap_or_default().to_owned();
                    for (ending, word) in [("", "Туда, где он будет"), ("@unit", "В самого героя"), ("@self", "На себя"), ("@between", "Между собой и целью"), ("@other", "В другого врага или в то, что сам поставил"), ("@again", "Туда же, куда стянул"), (">away", "Отбросить от себя")] {
                        let new = format!("{slot}{ending}");
                        if ui.selectable_label(*step == new, word).clicked() {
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
            for (part, word) in PARTS {
                if ui.selectable_label(false, word).clicked() {
                    combo.steps.push(part.to_owned());
                    ui.close();
                }
            }
        });
    });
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
