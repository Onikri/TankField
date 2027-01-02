//! A new training made in four steps: what it teaches, who is there, what the enemy does, when it is done. What comes out is an ordinary scenario on
//! the training arena with a plan of nodes, and the builder goes on with it.
use super::fields::small;
use super::habit::{Combo, Habit, Moves, KNOWN};
use super::plan::{Act, Plan};
use super::plan_view::{self, There};
use super::scenario::{Does, Goal, Leader, Scenario, When};
use super::{enter, trainings};
use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::hero_catalog as catalog;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Land,
    Dodge,
    Win,
    Deal,
    Survive,
    Guard,
    Waves,
    Route,
}
pub const AIMS: [(Aim, &str, &str, &str); 8] = [
    (Aim::Land, icons::CROSSHAIR, "Попадать способностями", "Враг двигается и уклоняется, игрок ловит его умениями"),
    (Aim::Dodge, icons::PERSON_SIMPLE_RUN, "Уворачиваться", "Враг снова и снова бросает свой прокаст"),
    (Aim::Win, icons::SWORD, "Победить в бою", "Бой один на один до смерти врага"),
    (Aim::Deal, icons::FIRE, "Наносить урон на ходу", "Враг идёт следом и бьёт, игрок стреляет и отходит"),
    (Aim::Survive, icons::HOURGLASS, "Выжить под охотой", "ИИ «Мастер» охотится за игроком, надо продержаться"),
    (Aim::Guard, icons::SHIELD, "Защитить союзника", "Враг охотится за союзником, он должен выжить"),
    (Aim::Waves, icons::USERS_FOUR, "Отбить волны миньонов", "Следующая волна приходит, когда убита прежняя"),
    (Aim::Route, icons::PATH, "Пройти по точкам", "Зоны по очереди, на каждую своё время"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    Stand,
    Wander,
    Keep,
    Chase,
    Strafe,
    Ai,
}
const WALKS: [(Walk, &str, &str); 6] = [
    (Walk::Stand, "Стоит", "Не двигается с места: хорошо для первых попыток"),
    (Walk::Wander, "Ходит рядом", "Гуляет в круге, каждый раз по-другому"),
    (Walk::Keep, "Держит дистанцию", "Не подпускает близко и не уходит далеко"),
    (Walk::Chase, "Преследует", "Всё время идёт к игроку"),
    (Walk::Strafe, "Качается", "Ходит из стороны в сторону, чтобы в него не попали"),
    (Walk::Ai, "Играет сам (ИИ)", "Настоящий бой: им управляет ИИ игры"),
];
pub const TITLES: [&str; 4] = ["Чему учим", "Герои", "Враг", "Цель и правила"];
const YOU: u8 = 1;
const FRIEND: u8 = 2;
const ENEMY: u8 = 6;

/// What the user has answered so far. Heroes are numbers of the catalog.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub step: usize,
    pub aim: Aim,
    pub heroes: [usize; 3],
    /// Whose hero is being chosen: the pupil's, the enemy's, the friend's.
    turn: usize,
    search: String,
    pub walk: Walk,
    difficulty: u8,
    dodges: bool,
    throws: bool,
    shoots: bool,
    /// Times to hit or dodge, damage, waves, points.
    pub count: u32,
    pub seconds: u32,
    hits: u32,
    /// His buttons are ready again and again; he is healed.
    fresh: bool,
    healed: bool,
    levels: bool,
    sides: bool,
    pub title: String,
}
impl Default for Ask {
    fn default() -> Self {
        let hero = |unit: &str| catalog::index_by_unit_type(unit).max(1);
        let mut ask = Self { step: 0, aim: Aim::Land, heroes: [hero("HeroRaynor"), hero("HeroStitches"), hero("HeroJaina")], turn: 0, search: String::new(), walk: Walk::Wander, difficulty: 12, dodges: true, throws: false, shoots: false, count: 10, seconds: 90, hits: 0, fresh: true, healed: false, levels: true, sides: false, title: String::new() };
        ask.about(Aim::Land);
        ask
    }
}
impl Ask {
    /// Another aim begins with what usually fits it; the heroes stay.
    pub fn about(&mut self, aim: Aim) {
        let (walk, [dodges, throws, shoots], count, seconds, hits, [fresh, healed]) = match aim {
            Aim::Land => (Walk::Wander, [true, false, false], 10, 90, 0, [true, false]),
            Aim::Dodge => (Walk::Keep, [false, true, false], 8, 120, 5, [false, true]),
            Aim::Win => (Walk::Ai, [false; 3], 0, 0, 0, [false; 2]),
            Aim::Deal => (Walk::Chase, [false, false, true], 5000, 60, 0, [false; 2]),
            Aim::Survive | Aim::Guard => (Walk::Ai, [false; 3], 0, 40, 0, [false; 2]),
            Aim::Waves => (Walk::Stand, [false; 3], 3, 0, 0, [false; 2]),
            Aim::Route => (Walk::Keep, [false, true, false], 3, 10, 0, [false; 2]),
        };
        (self.aim, self.walk, self.count, self.seconds, self.hits) = (aim, walk, count, seconds, hits);
        (self.dodges, self.throws, self.shoots, self.fresh, self.healed) = (dodges, throws, shoots, fresh, healed);
        self.turn = self.turn.min(self.who().len() - 1);
    }
    /// Whose heroes there are, as `heroes` has them.
    fn who(&self) -> &'static [usize] {
        match self.aim {
            Aim::Guard => &[0, 1, 2],
            Aim::Waves => &[0],
            _ => &[0, 1],
        }
    }
    fn name(&self, who: usize) -> String {
        catalog::hero(self.heroes[who]).map_or_else(String::new, |hero| hero.name.clone())
    }
    /// The enemy is led by an order that leaves nothing to choose.
    fn hunts(&self) -> bool {
        matches!(self.aim, Aim::Survive | Aim::Guard)
    }
    /// What it will be called, if the user says nothing.
    pub fn called(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.trim().to_owned();
        }
        let word = AIMS.iter().find(|one| one.0 == self.aim).map_or("", |one| one.2);
        if self.aim == Aim::Waves { format!("{word}: {}", self.name(0)) } else { format!("{word}: {} и {}", self.name(0), self.name(1)) }
    }
    /// The whole training in a sentence or two.
    pub fn words(&self) -> String {
        let (you, enemy) = (self.name(0), self.name(1));
        let time = if self.seconds > 0 { format!(" за {} с", self.seconds) } else { String::new() };
        let goal = match self.aim {
            Aim::Land => format!("попасть способностями {} раз{time}", self.count),
            Aim::Dodge => format!("увернуться {} раз{time}", self.count),
            Aim::Win => format!("убить врага{time}"),
            Aim::Deal => format!("нанести {} урона{time}", self.count),
            Aim::Survive => format!("прожить {} с", self.seconds),
            Aim::Guard => format!("{} должен прожить {} с", self.name(2), self.seconds),
            Aim::Waves => format!("отбить волн: {}", self.count),
            Aim::Route => format!("пройти точек: {}, на каждую {} с", self.count, self.seconds),
        };
        let mut all = vec![format!("Игрок: {you}. Цель: {goal}.")];
        if self.aim != Aim::Waves {
            let does = match (self.aim, self.walk) {
                (Aim::Survive, _) => "охотится за игроком".to_owned(),
                (Aim::Guard, _) => "охотится за союзником".to_owned(),
                (_, walk) => {
                    let mut does = vec![WALKS.iter().find(|one| one.0 == walk).map_or_else(String::new, |one| one.1.to_lowercase())];
                    if walk != Walk::Ai {
                        does.extend([(self.dodges, "уклоняется"), (self.throws, "бросает прокаст"), (self.shoots, "бьёт обычными атаками")].into_iter().filter(|one| one.0).map(|one| one.1.to_owned()));
                    }
                    does.join(", ")
                }
            };
            all.push(format!("{enemy}: {does}."));
        }
        all.join(" ")
    }
    fn habit(&self, kind: &str) -> Habit {
        let [x, y] = trainings::at(8.0, 0.0);
        let moves = match self.walk {
            Walk::Stand | Walk::Ai => Moves::Stand,
            Walk::Wander => Moves::Wander { zone: [x, y, 6.0] },
            Walk::Keep => Moves::Keep { of: YOU, near: 6.0, far: 9.0 },
            Walk::Chase => Moves::Chase { of: YOU },
            Walk::Strafe => Moves::Strafe { of: YOU },
        };
        let combo = KNOWN.iter().find(|known| known.hero == kind).map_or(Combo { at: YOU, every: 5.0, aim: 70.0, range: 11.0, least: 0.0, steps: vec!["Ability1".to_owned()] }, |known| known.combo(YOU));
        Habit { moves, dodge: if self.dodges { 40.0 } else { 0.0 }, react: 330.0, attack: self.shoots.then_some(YOU), combos: if self.throws { vec![combo] } else { Vec::new() }, ..Habit::default() }
    }
    /// `data`: what the game's data calls a hero of the catalog.
    pub fn scenario(&self, data: &dyn Fn(usize) -> String) -> Scenario {
        let (you_at, enemy_at) = (trainings::at(-8.0, 0.0), trainings::at(8.0, 0.0));
        let places = [(YOU, you_at, 0.0), (ENEMY, enemy_at, 180.0), (FRIEND, trainings::at(-9.0, 4.0), 0.0)];
        let place = self.who().iter().flat_map(|who| {
            let (player, at, facing) = places[*who];
            [Command::Look { player, skin: String::new(), mount: String::new() }, Command::Hero { player, hero: data(self.heroes[*who]), at, level: trainings::HERO_LEVEL, talents: Vec::new() }, Command::Move { unit: 0, at, facing }]
        }).map(|command| line(&command)).collect();
        let kind = data(self.heroes[1]);
        let about = There { you: YOU, you_at, enemy: ENEMY, enemy_at, enemy_kind: kind.clone(), friend: FRIEND };
        let mut plan = Plan::default();
        let mut leaders = Vec::new();
        let template = match self.aim { Aim::Survive => Some(2), Aim::Waves => Some(3), Aim::Route => Some(4), Aim::Guard => Some(5), _ => None };
        if let Some(k) = template {
            plan_view::put_template(&mut plan, k, None, &about);
        } else {
            let start = plan.add([0.0, 0.0], Act::Start);
            let (title, goal) = match self.aim {
                Aim::Land => ("Попадайте", Goal::Land { player: ENEMY, count: self.count }),
                Aim::Dodge => ("Уворачивайтесь", Goal::Dodge { player: ENEMY, count: self.count }),
                Aim::Deal => ("Наносите урон", Goal::Deal { player: ENEMY, amount: self.count as f32 }),
                _ => ("Победите врага", Goal::Kill { player: ENEMY }),
            };
            let task = plan.then(start, 0, Act::Task { title: title.to_owned(), goals: vec![goal], seconds: self.seconds });
            plan.then(task, 0, Act::Win);
        }
        for node in &mut plan.nodes {
            match &mut node.what {
                Act::Task { seconds, .. } if self.aim != Aim::Waves => *seconds = self.seconds,
                Act::Repeat { times } => *times = self.count,
                _ => {}
            }
        }
        if self.aim == Aim::Route {
            self.more_points(&mut plan, you_at, enemy_at);
        }
        let start = plan.nodes.iter().find(|node| node.what == Act::Start).map_or(1, |node| node.id);
        if self.aim != Aim::Waves && !self.hunts() {
            if self.walk == Walk::Ai {
                leaders.push(Leader { player: ENEMY, difficulty: self.difficulty });
            } else {
                plan.then(start, 0, Act::Do { does: Does::Behave { player: ENEMY, habit: self.habit(&kind) } });
            }
        }
        // who is here to be hit is not to die of it
        if matches!(self.aim, Aim::Land | Aim::Deal) {
            again_and_again(&mut plan, start, Does::Vitals { player: ENEMY, life: 100.0, energy: 100.0 }, 4.0);
        }
        if self.fresh {
            again_and_again(&mut plan, start, Does::Refresh { player: YOU }, 3.0);
        } else if self.healed {
            again_and_again(&mut plan, start, Does::Vitals { player: YOU, life: 100.0, energy: 100.0 }, 5.0);
        }
        plan_view::lay_out(&mut plan);
        let hits = if self.throws { self.hits } else { 0 };
        Scenario { title: self.called(), note: self.words(), ground: trainings::ground(), land: trainings::land().clone(), you: YOU, place, plan, leaders, hits, by_level: self.levels, mirror: self.sides.then_some(you_at), ..Scenario::default() }
    }
    /// As many zones as were asked for, in turns above and below the line between the two.
    fn more_points(&self, plan: &mut Plan, from: [f32; 2], to: [f32; 2]) {
        *plan = Plan::default();
        let mut last = plan.add([0.0, 0.0], Act::Start);
        for n in 1..=self.count {
            let share = n as f32 / self.count as f32;
            let side = if n % 2 == 0 { -7.0 } else { 7.0 };
            let zone = [from[0] + (to[0] - from[0]) * share, from[1] + side, 2.0];
            last = plan.then(last, 0, Act::Task { title: format!("Точка {n}"), goals: vec![Goal::Reach { zone }], seconds: self.seconds });
        }
        plan.then(last, 0, Act::Win);
    }
}
/// A ring beside the rest.
fn again_and_again(plan: &mut Plan, start: u32, does: Does, every: f32) {
    let wait = plan.then(start, 0, Act::Wait { when: When::Time { seconds: every } });
    let deed = plan.then(wait, 0, Act::Do { does });
    plan.link(deed, 0, wait);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Goes,
    Make,
    /// To the other ways to begin.
    Back,
}
/// The page of the step, the sentence about all of it, and the buttons. `face`: the picture of a hero of the catalog.
pub fn show(ui: &mut egui::Ui, ask: &mut Ask, face: &dyn Fn(usize) -> Option<egui::TextureId>) -> Done {
    let p = kit::pal(ui);
    strip(ui, ask);
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt(("steps", ask.step)).max_height(372.0).min_scrolled_height(372.0).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        match ask.step {
            0 => aims(ui, ask),
            1 => heroes(ui, ask, face),
            2 => enemy(ui, ask),
            _ => rules(ui, ask),
        }
    });
    kit::layer_frame(&p).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(ask.words()).size(13.0).color(p.text)).wrap());
    });
    let mut done = Done::Goes;
    ui.horizontal(|ui| {
        if kit::button(ui, Some(icons::ARROW_LEFT), if ask.step == 0 { "Другие способы" } else { "Назад" }, false).clicked() {
            if ask.step == 0 { done = Done::Back } else { ask.step -= 1 }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ask.step + 1 < TITLES.len() {
                if kit::button(ui, Some(icons::ARROW_RIGHT), "Дальше", true).clicked() {
                    ask.step += 1;
                }
                if kit::button(ui, None, "Создать сейчас", false).on_hover_text("Остальное будет как обычно для такой тренировки. В редакторе всё можно изменить").clicked() {
                    done = Done::Make;
                }
            } else if kit::button(ui, Some(icons::CHECK), "Создать тренировку", true).clicked() {
                done = Done::Make;
            }
        });
    });
    done
}
/// Where one is; every step can be gone to.
fn strip(ui: &mut egui::Ui, ask: &mut Ask) {
    let p = kit::pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let width = (ui.available_width() - 18.0) / 4.0;
        for (k, title) in TITLES.iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
            let (is, done) = (k == ask.step, k < ask.step);
            let fill = if is { p.accent_soft } else if response.hovered() { p.control_hover } else { p.control };
            let painter = ui.painter();
            painter.rect(rect, 6.0, fill, Stroke::new(1.0_f32, if is { p.accent } else { p.stroke }), StrokeKind::Inside);
            let round = Pos2::new(rect.left() + 18.0, rect.center().y);
            painter.circle_filled(round, 9.5, if is || done { p.accent_fill } else { p.stroke_strong });
            painter.text(round, Align2::CENTER_CENTER, if done { icons::CHECK.to_owned() } else { (k + 1).to_string() }, FontId::proportional(12.0), if is || done { p.on_accent } else { p.text });
            kit::line(painter, Pos2::new(rect.left() + 34.0, rect.center().y), title, FontId::proportional(13.0), p.text, width - 40.0);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                ask.step = k;
            }
        }
    });
}
/// A tile to choose: its sign, its name, what it means.
fn tile(ui: &mut egui::Ui, size: Vec2, icon: &str, title: &str, text: &str, is: bool) -> bool {
    let p = kit::pal(ui);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if is { p.accent_soft } else if response.hovered() { p.control_hover } else { p.control };
    ui.painter().rect(rect, 8.0, fill, Stroke::new(if is { 1.5_f32 } else { 1.0 }, if is { p.accent } else { p.stroke }), StrokeKind::Inside);
    let left = if icon.is_empty() { 12.0 } else { 46.0 };
    if !icon.is_empty() {
        ui.painter().text(rect.left_center() + Vec2::new(24.0, 0.0), Align2::CENTER_CENTER, icon, FontId::proportional(22.0), if is { p.accent } else { p.text_secondary });
    }
    let inside = Rect::from_min_max(rect.min + Vec2::new(left, 8.0), rect.max - Vec2::new(8.0, 4.0));
    // a child of its own, not a scope: a scope would set the next tile at the end of these words
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(Layout::top_down(Align::Min)));
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add(egui::Label::new(kit::semibold(title, 13.5).color(p.text)).selectable(false).truncate());
    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(p.text_secondary)).selectable(false).wrap());
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
/// Tiles in two columns; the number of the one that was pressed.
fn tiles<'a>(ui: &mut egui::Ui, high: f32, all: impl ExactSizeIterator<Item = (&'a str, &'a str, &'a str, bool)>) -> Option<usize> {
    let size = Vec2::new((ui.available_width() - 10.0) / 2.0, high);
    let mut pressed = None;
    for (row, two) in all.collect::<Vec<_>>().chunks(2).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (k, (icon, title, text, is)) in two.iter().enumerate() {
                if tile(ui, size, icon, title, text, *is) {
                    pressed = Some(row * 2 + k);
                }
            }
        });
    }
    pressed
}
fn aims(ui: &mut egui::Ui, ask: &mut Ask) {
    small(ui, "Чему должна научить тренировка? Остальное подберётся под этот выбор, изменить можно всё.");
    if let Some(k) = tiles(ui, 68.0, AIMS.iter().map(|one| (one.1, one.2, one.3, one.0 == ask.aim))) {
        if AIMS[k].0 != ask.aim {
            ask.about(AIMS[k].0);
        }
    }
}
fn picture(ui: &egui::Ui, rect: Rect, face: Option<egui::TextureId>, round: u8) {
    if let Some(face) = face {
        egui::Image::new((face, rect.size())).corner_radius(round).paint_at(ui, rect);
    }
}
fn heroes(ui: &mut egui::Ui, ask: &mut Ask, face: &dyn Fn(usize) -> Option<egui::TextureId>) {
    let p = kit::pal(ui);
    small(ui, "Нажмите на место, потом на героя.");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let words = ["Игрок", "Враг", "Союзник"];
        for (k, who) in ask.who().iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(206.0, 58.0), Sense::click());
            let is = ask.turn == k;
            ui.painter().rect(rect, 8.0, if is { p.accent_soft } else if response.hovered() { p.control_hover } else { p.control }, Stroke::new(1.5_f32, if is { p.accent } else { p.stroke }), StrokeKind::Inside);
            let small = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(42.0));
            picture(ui, small, face(ask.heroes[*who]), 6);
            ui.painter().rect_stroke(small, 6.0, Stroke::new(2.0_f32, crate::ui::team_color(&p, *who != 1)), StrokeKind::Inside);
            kit::line(ui.painter(), Pos2::new(rect.left() + 60.0, rect.center().y - 9.0), words[*who], FontId::proportional(12.0), p.text_secondary, 138.0);
            kit::line(ui.painter(), Pos2::new(rect.left() + 60.0, rect.center().y + 9.0), &ask.name(*who), FontId::new(14.0, crate::theme::semibold()), p.text, 138.0);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                ask.turn = k;
            }
        }
    });
    ui.add(egui::TextEdit::singleline(&mut ask.search).hint_text("Поиск героя").desired_width(206.0));
    let needle = ask.search.trim().to_lowercase();
    let mut all: Vec<(usize, &str)> = catalog::heroes().enumerate().map(|(k, hero)| (k + 1, hero.name.as_str())).filter(|one| one.1.to_lowercase().contains(&needle)).collect();
    all.sort_by(|a, b| a.1.cmp(b.1));
    if all.is_empty() {
        return small(ui, "Такого героя нет.");
    }
    let now = ask.who()[ask.turn.min(ask.who().len() - 1)];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for (index, name) in all {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
            ui.painter().rect_filled(rect, 6.0, p.control);
            match face(index) {
                None => drop(ui.painter().text(rect.center(), Align2::CENTER_CENTER, name.chars().take(3).collect::<String>(), FontId::proportional(13.0), p.text)),
                face => picture(ui, rect, face, 6),
            }
            if ask.heroes[now] == index || response.hovered() {
                ui.painter().rect_stroke(rect, 6.0, Stroke::new(2.0_f32, if ask.heroes[now] == index { p.accent } else { Color32::WHITE }), StrokeKind::Inside);
            }
            if response.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                ask.heroes[now] = index;
                // the next one at once, if the user has not been there yet
                if ask.turn + 1 < ask.who().len() {
                    ask.turn += 1;
                }
            }
        }
    });
}
fn enemy(ui: &mut egui::Ui, ask: &mut Ask) {
    match ask.aim {
        Aim::Waves => return small(ui, "Врагов-героев здесь нет: идут только миньоны. Сколько волн, выберите на следующем шаге, а добавить героя можно потом в редакторе."),
        Aim::Survive => return small(ui, "Враг сам ищет игрока и нападает: им управляет самый сильный ИИ, «Мастер». Настраивать здесь ничего не нужно."),
        Aim::Guard => return small(ui, "Враг сам ищет союзника и нападает на него: им управляет самый сильный ИИ, «Мастер». Настраивать здесь ничего не нужно."),
        _ => {}
    }
    small(ui, format!("Как ведёт себя {}?", ask.name(1)));
    // what he throws by himself is not counted as dodged or hit: only a habit tells of it
    let by_ai = matches!(ask.aim, Aim::Win | Aim::Deal);
    let all: Vec<_> = WALKS.iter().filter(|one| by_ai || one.0 != Walk::Ai).collect();
    if let Some(k) = tiles(ui, 56.0, all.iter().map(|one| ("", one.1, one.2, one.0 == ask.walk))) {
        ask.walk = all[k].0;
    }
    if ask.walk == Walk::Ai {
        ui.horizontal(|ui| {
            ui.label("Сила ИИ");
            enter::difficulty(ui, "steps ai", &mut ask.difficulty);
        });
        return;
    }
    kit::switch_row(ui, icons::PERSON_SIMPLE_RUN, "Уклоняется от способностей", &mut ask.dodges);
    if ask.aim == Aim::Dodge {
        ask.throws = true; // there is nothing else to dodge
        small(ui, "Прокаст бросает всегда: от него и надо уворачиваться.");
    } else {
        kit::switch_row(ui, icons::LIGHTNING, "Бросает прокаст", &mut ask.throws);
    }
    kit::switch_row(ui, icons::SWORD, "Бьёт обычными атаками", &mut ask.shoots);
}
fn number(ui: &mut egui::Ui, label: &str, value: &mut u32, range: std::ops::RangeInclusive<u32>, unit: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(Vec2::new(200.0, 24.0), egui::Label::new(RichText::new(label).size(13.5)).halign(Align::Min));
        ui.add(egui::DragValue::new(value).range(range).suffix(unit)).on_hover_text("Потяните в сторону или щёлкните и введите число");
    });
}
fn rules(ui: &mut egui::Ui, ask: &mut Ask) {
    match ask.aim {
        Aim::Land => number(ui, "Сколько раз попасть", &mut ask.count, 1..=200, " раз"),
        Aim::Dodge => number(ui, "Сколько раз увернуться", &mut ask.count, 1..=200, " раз"),
        Aim::Deal => number(ui, "Сколько урона нанести", &mut ask.count, 100..=200_000, " урона"),
        Aim::Waves => number(ui, "Сколько волн", &mut ask.count, 1..=30, ""),
        Aim::Route => number(ui, "Сколько точек", &mut ask.count, 1..=12, ""),
        Aim::Win | Aim::Survive | Aim::Guard => {}
    }
    match ask.aim {
        Aim::Survive | Aim::Guard => number(ui, "Сколько продержаться", &mut ask.seconds, 5..=600, " с"),
        Aim::Route => number(ui, "Время на каждую точку", &mut ask.seconds, 2..=120, " с"),
        Aim::Waves => {}
        _ => {
            let mut timed = ask.seconds > 0;
            if kit::switch_row(ui, icons::TIMER, "Успеть за время", &mut timed) {
                ask.seconds = if timed { 90 } else { 0 };
            }
            if timed {
                number(ui, "Сколько времени", &mut ask.seconds, 5..=3600, " с");
            }
        }
    }
    if ask.throws && ask.walk != Walk::Ai {
        let mut few = ask.hits > 0;
        if kit::switch_row(ui, icons::SHIELD_WARNING, "Проигрыш, если враг попал несколько раз", &mut few) {
            ask.hits = if few { 5 } else { 0 };
        }
        if few {
            number(ui, "Сколько раз можно пропустить", &mut ask.hits, 1..=100, " раз");
        }
    }
    ui.separator();
    kit::switch_row(ui, icons::ARROWS_CLOCKWISE, "Способности игрока всегда готовы", &mut ask.fresh);
    if !ask.fresh {
        kit::switch_row(ui, icons::FIRST_AID, "Лечить игрока каждые 5 секунд", &mut ask.healed);
    }
    kit::switch_row(ui, icons::STAIRS, "Четыре уровня сложности на выбор", &mut ask.levels);
    kit::switch_row(ui, icons::ARROWS_LEFT_RIGHT, "Иногда враг с другой стороны", &mut ask.sides);
    ui.separator();
    ui.label(RichText::new("Название").size(13.5));
    let called = ask.called();
    ui.add(egui::TextEdit::singleline(&mut ask.title).hint_text(called).desired_width(f32::INFINITY));
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whatever is answered, what comes out can be kept, read and played.
    #[test]
    fn every_answer_makes_a_training() {
        let data = |index: usize| catalog::hero(index).map_or_else(String::new, |hero| hero.unit_type.trim_start_matches("Hero").to_owned());
        for (aim, ..) in AIMS {
            for (walk, ..) in WALKS {
                for on in [false, true] {
                    let mut ask = Ask::default();
                    ask.about(aim);
                    (ask.walk, ask.dodges, ask.throws, ask.shoots, ask.fresh, ask.healed, ask.sides) = (walk, on, on || aim == Aim::Dodge, on, on, on, on);
                    let made = ask.scenario(&data);
                    assert_eq!(made.lacks(), None, "{aim:?} {walk:?} {on}");
                    assert_eq!(Scenario::read(&made.write()), Ok(Scenario { version: super::super::scenario::VERSION, ..made.clone() }), "{aim:?} {walk:?} {on}");
                    assert!(made.heroes().0.contains(&made.you) && !ask.words().is_empty());
                }
            }
        }
    }
    #[test]
    fn as_many_as_asked_for() {
        let mut ask = Ask::default();
        ask.about(Aim::Route);
        ask.count = 7;
        let made = ask.scenario(&|_| "Raynor".to_owned());
        assert_eq!(made.plan.goals().filter(|goal| matches!(goal, Goal::Reach { .. })).count(), 7);
        ask.about(Aim::Waves);
        ask.count = 5;
        let made = ask.scenario(&|_| "Raynor".to_owned());
        assert!(made.plan.nodes.iter().any(|node| node.what == Act::Repeat { times: 5 }));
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
