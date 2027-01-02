//! The plan of a scenario as a drawing: nodes on a canvas over the lower part of the picture, links pulled with the mouse, the chosen node's fields
//! beside it. What a node shows on the ground is drawn there at once (`fields::Ground`); while a place is asked for the sheet folds away.
use super::fields::{self, Owner, Spot, With};
use super::habit::{Combo, Habit, Moves, Turn, KNOWN};
use super::plan::{Act, Link, Node, Plan};
use super::{chance, hints};
use super::scenario::{Does, Goal, How, When};
use super::tasks;
use crate::egui::{self, Align, Color32, CursorIcon, FontId, Key, Layout, Modifiers, PointerButton, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use std::collections::BTreeMap;

const WIDE: f32 = 210.0;
const HEAD: f32 = 30.0;
const LINE: f32 = 17.0;
const WAY: f32 = 20.0;
const UNDO: usize = 80;
const INSPECTOR: f32 = 372.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Chosen {
    Node(u32),
    Link(Link),
}
pub struct View {
    /// Where the canvas' own origin is, from its left upper corner; how large all is drawn.
    pan: Vec2,
    zoom: f32,
    chosen: Option<Chosen>,
    /// A link that is being pulled: from which way out.
    pull: Option<(u32, u8)>,
    /// Where on the canvas a new node is to come, and out of which way.
    adds: Option<([f32; 2], Option<(u32, u8)>, Pos2)>,
    before: Vec<Plan>,
    after: Vec<Plan>,
    /// The plan as it was looked at last: what has changed since then can be undone.
    last: Option<Plan>,
    fitted: bool,
    height: f32,
}
impl Default for View {
    fn default() -> Self {
        Self { pan: Vec2::new(40.0, 40.0), zoom: 1.0, chosen: None, pull: None, adds: None, before: Vec::new(), after: Vec::new(), last: None, fitted: false, height: 0.0 }
    }
}
impl View {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "chosen": format!("{:?}", self.chosen), "zoom": self.zoom, "undo": self.before.len() })
    }
    pub fn choose(&mut self, id: u32) {
        self.chosen = Some(Chosen::Node(id));
    }
    pub fn choose_none(&mut self) {
        self.chosen = None;
    }
    /// All of it into the canvas.
    pub fn fit(&mut self) {
        self.fitted = false;
    }
}

struct Look {
    icon: &'static str,
    title: String,
    color: Color32,
    lines: Vec<String>,
}
fn look(node: &Node, p: &Palette, name: &dyn Fn(u8) -> String) -> Look {
    let (icon, title, color, text) = match &node.what {
        Act::Start => (icons::FLAG, "Начало".to_owned(), p.success, "Игрок нажал «Начать»".to_owned()),
        Act::Wait { when } => (icons::HOURGLASS, fields::when_title(when).to_owned(), p.accent, when_words(when, name)),
        Act::Do { does } => (fields::does_icon(does), fields::does_word(does).to_owned(), p.warning, does_words(does, name)),
        Act::Task { title, goals, seconds } => {
            let mut words: Vec<String> = goals.iter().map(|goal| tasks::goal_words(goal, *seconds, name)).collect();
            if *seconds > 0 && !goals.contains(&Goal::Survive) {
                words.push(format!("За {seconds} с"));
            }
            (icons::TARGET, if title.is_empty() { "Задача".to_owned() } else { title.clone() }, p.gold, words.join("\n"))
        }
        Act::All => (icons::GIT_MERGE, "Дождаться всех".to_owned(), p.text_secondary, "Когда пришли все связи".to_owned()),
        Act::Chance => (icons::SHUFFLE, "Случайно".to_owned(), p.text_secondary, "Одна из связей наугад".to_owned()),
        Act::Repeat { times } => (icons::REPEAT, "Повторить".to_owned(), p.text_secondary, format!("{times}{}", fields::times(*times))),
        Act::Count { name, by } => (icons::PLUS_MINUS, "Счётчик".to_owned(), p.text_secondary, format!("{name} {by:+}")),
        Act::Check { name, least } => (icons::GIT_FORK, "Проверка".to_owned(), p.text_secondary, format!("{name} не меньше {least}?")),
        Act::Win => (icons::TROPHY, "Победа".to_owned(), p.success, "Сценарий пройден".to_owned()),
        Act::Lose { why } => (icons::X_CIRCLE, "Поражение".to_owned(), p.danger, if why.is_empty() { "Задача провалена".to_owned() } else { why.clone() }),
    };
    let mut lines: Vec<String> = text.lines().flat_map(|line| wrapped(line, 30)).collect();
    if !node.note.is_empty() {
        lines.extend(wrapped(&node.note, 30));
    }
    if lines.len() > 4 {
        lines.truncate(4);
        lines[3].push('…');
    }
    Look { icon, title, color, lines }
}
fn wrapped(text: &str, most: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    for word in text.split_whitespace() {
        let last = all.last_mut().unwrap();
        if !last.is_empty() && last.chars().count() + word.chars().count() >= most {
            all.push(word.to_owned());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    all.retain(|line| !line.is_empty());
    all
}
fn when_words(when: &When, name: &dyn Fn(u8) -> String) -> String {
    let any = |player: u8| if player == 0 { "любой враг".to_owned() } else { name(player) };
    match when {
        When::Time { seconds } => format!("{seconds} с"),
        When::Between { from, to } => format!("от {from} до {to} с"),
        When::Key { combo } => if combo.is_empty() { "Клавиша не выбрана".to_owned() } else { crate::engine_keys::label_of_combo(combo) },
        When::Enter { zone } => if zone[2] > 0.0 { format!("Радиус {:.0}", zone[2]) } else { "Зона не обведена".to_owned() },
        When::Death { player } => name(*player),
        When::Weak { player, percent } => format!("{}: меньше {percent:.0} %", name(*player)),
        When::Struck { player, count } | When::Missed { player, count } | When::Landed { player, count } => format!("{}, раз: {count}", any(*player)),
        When::Gone { kind, .. } => tasks::called(kind),
    }
}
fn walk(moves: &Moves, name: &dyn Fn(u8) -> String) -> String {
    let nearest = |player: u8| if player == 0 { "ближайшего врага".to_owned() } else { name(player) };
    match moves {
        Moves::Stand => "стоит".to_owned(),
        Moves::Wander { .. } | Moves::Box { .. } => "ходит в области".to_owned(),
        Moves::Route { .. } => "идёт по маршруту".to_owned(),
        Moves::Keep { near, far, .. } => format!("дистанция {near:.0}–{far:.0}"),
        Moves::Chase { of } => format!("преследует {}", nearest(*of)),
        Moves::Flee { .. } => "убегает".to_owned(),
        Moves::Strafe { .. } => "качается".to_owned(),
        Moves::Guard { whom, .. } => format!("заслоняет {}", nearest(*whom)),
    }
}
pub fn does_words(does: &Does, name: &dyn Fn(u8) -> String) -> String {
    match does {
        Does::Say { text, .. } => if text.is_empty() { "Без слов".to_owned() } else { text.clone() },
        Does::Units { kind, player, count, .. } => format!("{} ×{count}, {}", tasks::called(kind), if *player == 11 { "синие" } else { "красные" }),
        Does::Waves { on } => if *on { "Идут" } else { "Остановлены" }.to_owned(),
        Does::Vitals { player, life, energy } => format!("{}: {life:.0} % и {energy:.0} %", name(*player)),
        Does::Refresh { player } | Does::Quests { player } | Does::Free { player } | Does::Bring { player, .. } | Does::Go { player, .. } => name(*player),
        Does::Ai { player, on, .. } => format!("{}: {}", name(*player), if *on { "ведёт ИИ" } else { "стоит" }),
        Does::Hunt { player, prey, .. } => format!("{} за героем {}", name(*player), name(*prey)),
        Does::Animate { player, name: clip } => format!("{}: {}", name(*player), if clip.is_empty() { "прекратить" } else { clip }),
        Does::Level { player, level } => format!("{}: {level}", name(*player)),
        Does::Speed { speed } => format!("×{speed}"),
        Does::Away { kind } => tasks::called(kind),
        Does::Effect { player, name: effect, how, seconds, .. } => format!("{}: {}{}", name(*player), if effect.is_empty() { "эффект не выбран" } else { effect }, match how {
            How::Put if *seconds > 0.0 => format!(", {seconds} с"),
            How::Put => String::new(),
            How::Take => ", снять".to_owned(),
            How::Strike => ", удар".to_owned(),
        }),
        Does::Cooldown { player, slot, seconds } => format!("{}: {} через {seconds} с", name(*player), fields::slot_word(slot)),
        Does::Charges { player, slot, left } => format!("{}: {}, осталось {left}", name(*player), fields::slot_word(slot)),
        Does::Talent { player, talent, on } => match talent.split_once(':') {
            Some((tier, button)) => format!("{}: {} ряд {tier}, талант {button}", name(*player), if *on { "взять," } else { "убрать," }),
            None => format!("{}: талант не выбран", name(*player)),
        },
        Does::Behave { player, habit } => {
            let mut words = vec![format!("{}: {}", name(*player), walk(&habit.moves, name))];
            if habit.dodge > 0.0 {
                words.push(format!("уклоняется {:.0} %", habit.dodge));
            }
            words.extend(habit.rules.iter().map(|rule| format!("если {}: {}", chance::sees_words(&rule.when, name), walk(&rule.moves, name))));
            words.extend(habit.combos.iter().map(|combo| combo.steps.iter().map(|step| fields::step_word(step, name)).collect::<Vec<_>>().join(" → ")));
            words.join("\n")
        }
    }
}

/// The fragments one begins with.
pub const TEMPLATES: [(&str, &str, &str); 8] = [
    (icons::CROSSHAIR, "Попади по движущемуся", "Враг ходит случайно в круге и уклоняется. Попасть 10 раз."),
    (icons::PERSON_SIMPLE_RUN, "Увернись от прокаста", "Враг держит дистанцию и повторяет свой прокаст. Увернуться 8 раз."),
    (icons::HOURGLASS, "Продержись под охотой", "Враг под управлением ИИ «Мастер» охотится. Прожить 30 секунд."),
    (icons::USERS_FOUR, "Волны одна за другой", "Три волны миньонов. Следующая приходит, когда убита прежняя."),
    (icons::PATH, "Пройди по точкам", "Три зоны по очереди, на каждую своё время."),
    (icons::SHIELD, "Защити союзника", "Враг охотится за союзником. Союзник должен прожить 40 секунд."),
    (icons::SHUFFLE, "Угроза наугад", "Каждый раз случайно: рывок к вам или прокаст издали."),
    (icons::STAIRS, "Всё труднее и труднее", "Три ступени: враг целится и уклоняется всё лучше."),
];
/// Who is there and where, for a template to be about them.
pub struct There {
    pub you: u8,
    pub you_at: [f32; 2],
    pub enemy: u8,
    pub enemy_at: [f32; 2],
    pub enemy_kind: String,
    pub friend: u8,
}
/// The combo of this hero's that is known, or his Q.
fn combo_of(kind: &str, at: u8) -> Combo {
    KNOWN.iter().find(|known| known.hero == kind).map_or(Combo { at, every: 5.0, aim: 70.0, range: 11.0, least: 0.0, steps: vec!["Ability1".to_owned()] }, |known| known.combo(at))
}
/// Behind `from`, or behind a new beginning; the last node is told.
pub fn put_template(plan: &mut Plan, k: usize, from: Option<u32>, there: &There) -> u32 {
    let from = from.filter(|id| plan.node(*id).is_some_and(|node| !node.what.ways().is_empty()));
    let start = from.or_else(|| plan.nodes.iter().find(|node| node.what == Act::Start).map(|node| node.id).filter(|id| !plan.links.iter().any(|link| link.from == *id))).unwrap_or_else(|| {
        let low = plan.nodes.iter().map(|node| node.at[1] + 190.0).fold(0.0, f32::max);
        if plan.nodes.iter().any(|node| node.what == Act::Start) { 0 } else { plan.add([0.0, low], Act::Start) }
    });
    let &There { you, you_at, enemy, enemy_at, friend, .. } = there;
    let around = Moves::Wander { zone: [enemy_at[0], enemy_at[1], 5.0] };
    let behave = |player: u8, habit: Habit| Act::Do { does: Does::Behave { player, habit } };
    let task = |title: &str, goals: Vec<Goal>, seconds: u32| Act::Task { title: title.to_owned(), goals, seconds };
    let mut then = |from: u32, port: u8, what: Act| if from == 0 {
        let low = plan.nodes.iter().map(|node| node.at[1] + 190.0).fold(0.0, f32::max);
        plan.add([0.0, low], what)
    } else {
        plan.then(from, port, what)
    };
    let end = match k {
        0 => {
            let one = then(start, 0, behave(enemy, Habit { moves: around, dodge: 40.0, react: 330.0, ..Habit::default() }));
            then(one, 0, task("Попадайте", vec![Goal::Land { player: enemy, count: 10 }], 90))
        }
        1 => {
            let habit = Habit { moves: Moves::Keep { of: you, near: 6.0, far: 9.0 }, combos: vec![combo_of(&there.enemy_kind, you)], ..Habit::default() };
            let one = then(start, 0, behave(enemy, habit));
            then(one, 0, task("Уворачивайтесь", vec![Goal::Dodge { player: enemy, count: 8 }], 120))
        }
        2 => {
            let one = then(start, 0, Act::Do { does: Does::Hunt { player: enemy, prey: you, difficulty: super::enter::MASTER.0 } });
            then(one, 0, task("Останьтесь живы", vec![Goal::Survive], 30))
        }
        3 => {
            let kind = "FootmanMinion".to_owned();
            let ring = then(start, 0, Act::Repeat { times: 3 });
            let one = then(ring, 0, Act::Do { does: Does::Units { kind: kind.clone(), player: if you <= 5 { 12 } else { 11 }, count: 4, at: enemy_at, attack: Some(you_at), spread: 0.0 } });
            let wait = then(one, 0, Act::Wait { when: When::Gone { kind, players: Vec::new() } });
            let won = then(ring, 1, Act::Do { does: Does::Say { text: "Все волны отбиты".to_owned(), seconds: 3.0 } });
            plan.link(wait, 0, ring);
            won
        }
        4 => {
            let way = |share: f32| [you_at[0] + (enemy_at[0] - you_at[0]) * share, you_at[1] + (enemy_at[1] - you_at[1]) * share];
            let zones = [([you_at[0], you_at[1] + 8.0], 2.0), (way(0.5), 2.0), (enemy_at, 2.0)];
            let mut last = start;
            for (n, ([x, y], r)) in zones.into_iter().enumerate() {
                last = then(last, 0, task(&format!("Точка {}", n + 1), vec![Goal::Reach { zone: [x, y, r] }], 10));
            }
            last
        }
        5 => {
            let one = then(start, 0, Act::Do { does: Does::Hunt { player: enemy, prey: friend, difficulty: super::enter::MASTER.0 } });
            let task = then(one, 0, task("Уберегите союзника", vec![Goal::Survive], 40));
            let dead = then(one, 0, Act::Wait { when: When::Death { player: friend } });
            then(dead, 0, Act::Lose { why: "Союзник погиб".to_owned() });
            task
        }
        6 => {
            let ring = then(start, 0, Act::Repeat { times: 6 });
            let chance = then(ring, 0, Act::Chance);
            let near = then(chance, 0, behave(enemy, Habit { moves: Moves::Chase { of: you }, attack: Some(you), ..Habit::default() }));
            let far = then(chance, 0, behave(enemy, Habit { moves: Moves::Keep { of: you, near: 7.0, far: 9.0 }, combos: vec![Combo { every: 2.0, ..combo_of(&there.enemy_kind, you) }], ..Habit::default() }));
            let wait = then(near, 0, Act::Wait { when: When::Time { seconds: 6.0 } });
            let over = then(ring, 1, Act::Do { does: Does::Free { player: enemy } });
            plan.link(far, 0, wait);
            plan.link(wait, 0, ring);
            over
        }
        _ => {
            let mut last = start;
            for level in 0..3 {
                let mut habit = Habit { moves: around.clone(), dodge: 40.0, combos: vec![combo_of(&there.enemy_kind, you)], ..Habit::default() };
                habit.plays_at(level);
                last = then(last, 0, behave(enemy, habit));
                last = then(last, 0, task(&format!("Ступень {}", level + 1), vec![Goal::Land { player: enemy, count: 5 }], 60));
            }
            last
        }
    };
    let has_an_end = plan.nodes.iter().any(|node| node.what == Act::Win);
    if has_an_end { end } else { plan.then(end, 0, Act::Win) }
}
/// In columns by how many links they are from the beginning, those of one column under each other.
pub fn lay_out(plan: &mut Plan) {
    let mut column: BTreeMap<u32, usize> = BTreeMap::new();
    let mut ways: Vec<u32> = plan.nodes.iter().filter(|node| node.what == Act::Start).map(|node| node.id).collect();
    ways.iter().for_each(|id| drop(column.insert(*id, 0)));
    let mut k = 0;
    while k < ways.len() {
        let from = ways[k];
        for link in plan.links.iter().filter(|link| link.from == from) {
            if !column.contains_key(&link.to) {
                column.insert(link.to, column[&from] + 1);
                ways.push(link.to);
            }
        }
        k += 1;
    }
    let mut low: BTreeMap<usize, f32> = BTreeMap::new();
    let order: Vec<u32> = ways.iter().copied().chain(plan.nodes.iter().map(|node| node.id).filter(|id| !ways.contains(id))).collect();
    for id in order {
        let col = column.get(&id).copied().unwrap_or(0);
        let y = low.entry(col).or_insert(0.0);
        if let Some(node) = plan.nodes.iter_mut().find(|node| node.id == id) {
            node.at = [col as f32 * 270.0, *y];
            *y += 165.0;
        }
    }
}

struct Placed {
    id: u32,
    rect: Rect,
    look: Look,
}
impl Placed {
    fn way_in(&self, zoom: f32) -> Pos2 {
        Pos2::new(self.rect.left(), self.rect.top() + HEAD * zoom / 2.0)
    }
    fn way_out(&self, port: u8, of: usize, zoom: f32) -> Pos2 {
        if of <= 1 { return Pos2::new(self.rect.right(), self.rect.top() + HEAD * zoom / 2.0) }
        Pos2::new(self.rect.right(), self.rect.bottom() - (of as f32 - f32::from(port) - 0.5) * WAY * zoom - 4.0 * zoom)
    }
}
/// The sheet itself, along the whole lower edge from `left` on.
pub fn sheet(context: &egui::Context, view: &mut View, plan: &mut Plan, with: &mut With, there: &There, left: f32) {
    let screen = context.content_rect();
    if view.height <= 0.0 {
        view.height = (screen.height() * 0.5).clamp(300.0, 560.0);
    }
    let asks = with.spot.is_some();
    let height = if asks { 0.0 } else { view.height.min(screen.height() - 170.0) };
    if height <= 0.0 {
        return; // the ground is needed now
    }
    if view.last.is_none() {
        view.last = Some(plan.clone());
    }
    let rect = Rect::from_min_max(Pos2::new(left, screen.bottom() - 12.0 - height), Pos2::new(screen.right() - 12.0, screen.bottom() - 12.0));
    egui::Area::new(egui::Id::new("scenario plan")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(context, |ui| {
        let p = kit::pal(ui);
        ui.set_clip_rect(rect.expand(8.0));
        ui.painter().rect(rect, 10.0, p.overlay, Stroke::new(1.0_f32, p.stroke_strong), StrokeKind::Inside);
        // so that nothing under it hears of the pointer
        ui.interact(rect, ui.id().with("ground"), Sense::click_and_drag());
        let grip = Rect::from_center_size(rect.center_top() + Vec2::new(0.0, 4.0), Vec2::new(90.0, 10.0));
        let pulled = ui.interact(grip, ui.id().with("grip"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        ui.painter().rect_filled(Rect::from_center_size(grip.center(), Vec2::new(44.0, 3.0)), 2.0, if pulled.hovered() { p.text_secondary } else { p.stroke_strong });
        if pulled.dragged() {
            view.height = (view.height - pulled.drag_delta().y).clamp(240.0, screen.height() - 170.0);
        }
        let bar = Rect::from_min_max(rect.min + Vec2::new(14.0, 10.0), Pos2::new(rect.right() - 14.0, rect.top() + 46.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(kit::semibold("План", 16.0).color(p.text));
            ui.add_space(8.0);
            ui.menu_button(RichText::new(format!("{}  Добавить узел", icons::PLUS)).size(13.5), |ui| {
                if let Some(what) = menu(ui, with, there) {
                    let from = if let Some(Chosen::Node(id)) = view.chosen { Some(id) } else { None };
                    let id = match from.filter(|id| plan.node(*id).is_some_and(|node| !node.what.ways().is_empty())) {
                        Some(from) => plan.then(from, 0, what),
                        None => {
                            let middle = (Vec2::new(rect.width() / 2.5, height / 2.5) - view.pan) / view.zoom;
                            plan.add([middle.x, middle.y], what)
                        }
                    };
                    view.chosen = Some(Chosen::Node(id));
                }
            });
            ui.menu_button(RichText::new(format!("{}  Заготовка", icons::MAGIC_WAND)).size(13.5), |ui| {
                ui.set_min_width(330.0);
                templates(ui, view, plan, there);
            });
            ui.separator();
            if kit::icon_button(ui, icons::ARROW_U_UP_LEFT, false, !view.before.is_empty(), "Отменить", Some("Ctrl+Z")).clicked() {
                step_back(view, plan, false);
            }
            if kit::icon_button(ui, icons::ARROW_U_UP_RIGHT, false, !view.after.is_empty(), "Вернуть", Some("Ctrl+Y")).clicked() {
                step_back(view, plan, true);
            }
            if kit::icon_button(ui, icons::TREE_STRUCTURE, false, !plan.is_empty(), "Разложить по порядку", None).clicked() {
                lay_out(plan);
                view.fit();
            }
            if kit::icon_button(ui, icons::FRAME_CORNERS, false, !plan.is_empty(), "Показать весь план", None).clicked() {
                view.fit();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((id, why)) = plan.lacks() {
                    let words = RichText::new(format!("{}  {why}", icons::WARNING)).size(13.0).color(p.warning);
                    if ui.add(egui::Label::new(words).truncate().sense(Sense::click())).on_hover_text("Показать этот узел").clicked() && id > 0 {
                        view.chosen = Some(Chosen::Node(id));
                    }
                }
            });
        });
        let canvas = Rect::from_min_max(Pos2::new(rect.left() + 8.0, bar.bottom() + 6.0), Pos2::new(rect.right() - INSPECTOR - 8.0, rect.bottom() - 8.0));
        draw(ui, view, plan, with, there, canvas, &p);
        let side = Rect::from_min_max(Pos2::new(canvas.right() + 12.0, canvas.top()), rect.max - Vec2::new(12.0, 8.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(side).layout(Layout::top_down(Align::Min)), |ui| {
            ui.set_clip_rect(side);
            egui::ScrollArea::vertical().id_salt("plan inspector").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(side.width() - 14.0);
                ui.spacing_mut().item_spacing.y = 7.0;
                inspector(ui, view, plan, with, there, &p);
            });
        });
    });
    // a change is one step as soon as the mouse lets go of it
    if !context.input(|input| input.pointer.any_down()) && view.last.as_ref() != Some(&*plan) {
        if let Some(last) = view.last.replace(plan.clone()) {
            view.before.push(last);
            if view.before.len() > UNDO {
                view.before.remove(0);
            }
            view.after.clear();
        }
    }
}
fn step_back(view: &mut View, plan: &mut Plan, again: bool) {
    let (from, to) = if again { (&mut view.after, &mut view.before) } else { (&mut view.before, &mut view.after) };
    if let Some(one) = from.pop() {
        to.push(std::mem::replace(plan, one));
        view.last = Some(plan.clone());
        view.chosen = None;
    }
}
/// Every sort of node; the one that was taken.
fn menu(ui: &mut egui::Ui, with: &With, there: &There) -> Option<Act> {
    ui.set_min_width(250.0);
    let mut taken = None;
    let mut item = |ui: &mut egui::Ui, icon: &str, word: &str, act: Act| if kit::menu_item(ui, icon, word, None, true).on_hover_text(match &act { Act::Wait { when } => hints::when(when), Act::Do { does } => hints::does(does), what => hints::node(what) }).clicked() {
        taken = Some(act);
        ui.close();
    };
    item(ui, icons::TARGET, "Задача игроку", Act::Task { title: String::new(), goals: vec![Goal::Land { player: there.enemy, count: 5 }], seconds: 60 });
    ui.menu_button(RichText::new(format!("{}  Дождаться…", icons::HOURGLASS)).size(13.5), |ui| for when in fields::whens(with.you) {
        item(ui, icons::HOURGLASS, fields::when_title(&when), Act::Wait { when: when.clone() });
    });
    ui.menu_button(RichText::new(format!("{}  Сделать…", icons::LIGHTNING)).size(13.5), |ui| for does in fields::all_does(with.you, there.enemy) {
        item(ui, fields::does_icon(&does), fields::does_word(&does), Act::Do { does: does.clone() });
    });
    ui.separator();
    item(ui, icons::REPEAT, "Повторить несколько раз", Act::Repeat { times: 3 });
    item(ui, icons::SHUFFLE, "Выбрать наугад", Act::Chance);
    item(ui, icons::GIT_MERGE, "Дождаться всех связей", Act::All);
    item(ui, icons::PLUS_MINUS, "Изменить счётчик", Act::Count { name: "очки".to_owned(), by: 1 });
    item(ui, icons::GIT_FORK, "Проверить счётчик", Act::Check { name: "очки".to_owned(), least: 3 });
    ui.separator();
    item(ui, icons::FLAG, "Начало", Act::Start);
    item(ui, icons::TROPHY, "Победа", Act::Win);
    item(ui, icons::X_CIRCLE, "Поражение", Act::Lose { why: String::new() });
    taken
}
fn templates(ui: &mut egui::Ui, view: &mut View, plan: &mut Plan, there: &There) {
    let p = kit::pal(ui);
    for (k, (icon, title, words)) in TEMPLATES.iter().enumerate() {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::click());
        let fill = if response.hovered() { p.control_hover } else { p.control };
        ui.painter().rect(rect, 7.0, fill, Stroke::new(1.0_f32, p.stroke), StrokeKind::Inside);
        ui.painter().text(rect.left_center() + Vec2::new(22.0, 0.0), egui::Align2::CENTER_CENTER, icon, FontId::proportional(20.0), p.accent);
        let inside = Rect::from_min_max(rect.min + Vec2::new(44.0, 6.0), rect.max - Vec2::new(8.0, 4.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside).layout(Layout::top_down(Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(kit::semibold(*title, 13.5).color(p.text)).selectable(false));
            ui.add(egui::Label::new(RichText::new(*words).size(11.5).color(p.text_secondary)).selectable(false).wrap());
        });
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            let from = if let Some(Chosen::Node(id)) = view.chosen { Some(id) } else { None };
            let last = put_template(plan, k, from, there);
            view.chosen = Some(Chosen::Node(last));
            view.fit();
            ui.close();
        }
    }
}

fn draw(ui: &mut egui::Ui, view: &mut View, plan: &mut Plan, with: &mut With, there: &There, canvas: Rect, p: &Palette) {
    let ground = ui.interact(canvas, ui.id().with("canvas"), Sense::click_and_drag());
    let painter = ui.painter_at(canvas);
    painter.rect(canvas, 8.0, p.viewport, Stroke::new(1.0_f32, p.stroke), StrokeKind::Inside);
    let name = |player: u8| fields::name_of(with.all, player);
    let size_of = |look: &Look, ways: usize| Vec2::new(WIDE, HEAD + look.lines.len() as f32 * LINE + if look.lines.is_empty() { 0.0 } else { 10.0 } + if ways > 1 { ways as f32 * WAY + 4.0 } else { 0.0 });
    if !view.fitted && !plan.is_empty() {
        view.fitted = true;
        let all = plan.nodes.iter().map(|node| Rect::from_min_size(Pos2::new(node.at[0], node.at[1]), size_of(&look(node, p, &name), node.what.ways().len()))).reduce(|a, b| a.union(b)).unwrap_or(Rect::NOTHING);
        view.zoom = (canvas.width() / (all.width() + 80.0)).min(canvas.height() / (all.height() + 60.0)).clamp(0.45, 1.0);
        view.pan = (canvas.size() - all.size() * view.zoom) / 2.0 - all.min.to_vec2() * view.zoom;
    }
    // the wheel: nearer to and further from what is under the pointer
    if let Some(at) = ui.input(|input| input.pointer.hover_pos()).filter(|at| canvas.contains(*at)) {
        let turned = ui.input(|input| input.smooth_scroll_delta.y + (input.zoom_delta() - 1.0) * 300.0);
        if turned != 0.0 {
            let new = (view.zoom * (turned * 0.0022).exp()).clamp(0.35, 1.6);
            let under = (at - canvas.min - view.pan) / view.zoom;
            view.pan = at - canvas.min - under * new;
            view.zoom = new;
        }
    }
    if ground.dragged() || ground.dragged_by(PointerButton::Middle) {
        view.pan += ground.drag_delta();
    }
    let (zoom, origin) = (view.zoom, canvas.min + view.pan);
    let step = 28.0 * zoom;
    if step > 11.0 {
        let first = Vec2::new((origin.x - canvas.left()).rem_euclid(step), (origin.y - canvas.top()).rem_euclid(step));
        let (across, down) = ((canvas.width() / step) as usize + 1, (canvas.height() / step) as usize + 1);
        for x in 0..across {
            for y in 0..down {
                painter.circle_filled(canvas.min + first + Vec2::new(x as f32, y as f32) * step, 1.0, p.stroke_strong);
            }
        }
    }
    let placed: Vec<Placed> = plan.nodes.iter().map(|node| {
        let look = look(node, p, &name);
        let size = size_of(&look, node.what.ways().len()) * zoom;
        Placed { id: node.id, rect: Rect::from_min_size(origin + Vec2::from(node.at) * zoom, size), look }
    }).collect();
    let of = |id: u32| placed.iter().find(|one| one.id == id);
    let ways = |id: u32| plan.node(id).map_or(&[][..], |node| node.what.ways());
    let pointer = ui.input(|input| input.pointer.hover_pos()).filter(|at| canvas.contains(*at));
    let over_a_node = pointer.and_then(|at| placed.iter().rev().find(|one| one.rect.expand(6.0).contains(at)));
    // the links, under the nodes
    let curve = |from: Pos2, to: Pos2, color: Color32, width: f32| {
        let bend = ((to.x - from.x).abs() * 0.5).clamp(36.0 * zoom, 150.0 * zoom).max((to.y - from.y).abs().min(90.0 * zoom) * 0.5);
        let points = [from, from + Vec2::new(bend, 0.0), to - Vec2::new(bend, 0.0), to];
        egui::epaint::CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(width, color))
    };
    let mut near: Option<(f32, Link)> = None;
    for link in &plan.links {
        let (Some(from), Some(to)) = (of(link.from), of(link.to)) else { continue };
        let is_chosen = view.chosen == Some(Chosen::Link(*link));
        let color = if is_chosen { p.accent } else if ways(link.from).len() > 1 && link.port == 1 { p.danger.gamma_multiply(0.8) } else { p.text_tertiary };
        let (start, end) = (from.way_out(link.port, ways(link.from).len(), zoom), to.way_in(zoom) - Vec2::new(7.0 * zoom, 0.0));
        let line = curve(start, end, color, if is_chosen { 3.0 } else { 2.0 });
        if let Some(at) = pointer.filter(|_| over_a_node.is_none()) {
            let away = line.flatten(Some(3.0)).iter().map(|point| point.distance(at)).fold(f32::MAX, f32::min);
            if away < 9.0 && near.is_none_or(|(best, _)| away < best) {
                near = Some((away, *link));
            }
        }
        painter.add(line);
        let head = 6.0 * zoom;
        painter.add(egui::Shape::convex_polygon(vec![end + Vec2::new(head, 0.0), end + Vec2::new(-head, -head), end + Vec2::new(-head, head)], color, Stroke::NONE));
    }
    if let Some((_, link)) = near {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if ground.clicked() {
            view.chosen = Some(Chosen::Link(link));
        }
    } else if ground.clicked() {
        view.chosen = None;
    }
    let mut moved: Option<(u32, Vec2)> = None;
    let mut linked: Option<(u32, u8, u32)> = None;
    let mut menu_of: Option<u32> = None;
    for one in &placed {
        let is_chosen = view.chosen == Some(Chosen::Node(one.id));
        let response = ui.interact(one.rect.intersect(canvas), ui.id().with(("node", one.id)), Sense::click_and_drag());
        if response.clicked() || response.drag_started() {
            view.chosen = Some(Chosen::Node(one.id));
        }
        if response.dragged() && view.pull.is_none() {
            moved = Some((one.id, response.drag_delta() / zoom));
        }
        response.context_menu(|ui| {
            ui.set_min_width(200.0);
            if kit::menu_item(ui, icons::COPY, "Ещё один такой же", Some("Ctrl+D"), true).clicked() {
                view.chosen = Some(Chosen::Node(one.id));
                menu_of = Some(one.id);
                ui.close();
            }
            if kit::menu_item(ui, icons::TRASH, "Удалить", Some("Del"), true).clicked() {
                view.chosen = None;
                linked = Some((one.id, u8::MAX, one.id));
                ui.close();
            }
        });
        let shade = one.rect.translate(Vec2::new(0.0, 2.0 * zoom)).expand(2.0);
        painter.rect_filled(shade, 9.0 * zoom, Color32::from_black_alpha(70));
        let edge = if is_chosen { Stroke::new(2.0_f32, p.accent) } else if response.hovered() { Stroke::new(1.5_f32, one.look.color) } else { Stroke::new(1.0_f32, p.stroke_strong) };
        painter.rect(one.rect, 8.0 * zoom, p.layer, edge, StrokeKind::Outside);
        let head = Rect::from_min_size(one.rect.min, Vec2::new(one.rect.width(), HEAD * zoom));
        let round = egui::CornerRadius { nw: (8.0 * zoom) as u8, ne: (8.0 * zoom) as u8, sw: 0, se: 0 };
        painter.rect_filled(head, round, kit::with_alpha(one.look.color, 0.18));
        painter.text(head.left_center() + Vec2::new(17.0 * zoom, 0.0), egui::Align2::CENTER_CENTER, one.look.icon, FontId::proportional(15.0 * zoom), one.look.color);
        kit::line(&painter, Pos2::new(head.left() + 32.0 * zoom, head.center().y), &one.look.title, FontId::new(13.0 * zoom, crate::theme::semibold()), p.text, (WIDE - 44.0) * zoom);
        for (k, line) in one.look.lines.iter().enumerate() {
            painter.text(Pos2::new(one.rect.left() + 12.0 * zoom, head.bottom() + (5.0 + (k as f32 + 0.5) * LINE) * zoom), egui::Align2::LEFT_CENTER, line, FontId::proportional(12.0 * zoom), p.text_secondary);
        }
        let ways = ways(one.id);
        if plan.node(one.id).is_some_and(|node| node.what != Act::Start) {
            painter.circle(one.way_in(zoom), 5.0 * zoom, p.layer_raised, Stroke::new(1.5_f32, p.text_tertiary));
        }
        for (port, word) in ways.iter().enumerate() {
            let at = one.way_out(port as u8, ways.len(), zoom);
            painter.text(at - Vec2::new(11.0 * zoom, 0.0), egui::Align2::RIGHT_CENTER, word, FontId::proportional(11.5 * zoom), p.text_secondary);
            let hold = ui.interact(Rect::from_center_size(at, Vec2::splat(22.0 * zoom.max(0.7))).intersect(canvas), ui.id().with(("port", one.id, port)), Sense::click_and_drag());
            if hold.drag_started() {
                view.pull = Some((one.id, port as u8));
            }
            let hot = hold.hovered() || view.pull == Some((one.id, port as u8));
            painter.circle(at, if hot { 7.5 } else { 5.5 } * zoom, if hot { p.accent } else { one.look.color }, Stroke::new(1.5_f32, p.layer));
            hold.on_hover_cursor(CursorIcon::Crosshair).on_hover_text("Потяните к следующему узлу");
        }
    }
    if let Some((from, port)) = view.pull {
        let start = of(from).map(|one| one.way_out(port, ways(from).len(), zoom));
        let to = over_a_node.filter(|one| one.id != from && plan.node(one.id).is_some_and(|node| node.what != Act::Start));
        if let (Some(start), Some(at)) = (start, pointer) {
            painter.add(curve(start, to.map_or(at, |one| one.way_in(zoom)), p.accent, 2.5));
            if let Some(one) = to {
                painter.rect_stroke(one.rect.expand(3.0), 10.0 * zoom, Stroke::new(2.0_f32, p.accent), StrokeKind::Outside);
            }
        }
        if !ui.input(|input| input.pointer.any_down()) {
            view.pull = None;
            match (to, pointer) {
                (Some(one), _) => linked = Some((from, port, one.id)),
                // let go over nothing: a new node comes there
                (None, Some(at)) if over_a_node.is_none() => view.adds = Some((((at - origin) / zoom).into(), Some((from, port)), at)),
                _ => {}
            }
        }
    }
    if ground.secondary_clicked() {
        view.adds = pointer.map(|at| (((at - origin) / zoom).into(), None, at));
    }
    if plan.is_empty() {
        painter.text(canvas.center() - Vec2::new(0.0, 12.0), egui::Align2::CENTER_CENTER, "Здесь собирается ход тренировки", FontId::new(17.0, crate::theme::semibold()), p.text);
        painter.text(canvas.center() + Vec2::new(0.0, 14.0), egui::Align2::CENTER_CENTER, "Возьмите заготовку справа: она сразу готова к игре. Или щёлкните здесь правой кнопкой и соберите ход сами", FontId::proportional(13.5), p.text_secondary);
    }
    drop(placed);
    if let Some((id, by)) = moved {
        if let Some(node) = plan.nodes.iter_mut().find(|node| node.id == id) {
            node.at = [node.at[0] + by.x, node.at[1] + by.y];
        }
    }
    match linked {
        Some((id, u8::MAX, _)) => plan.remove(id),
        Some((from, port, to)) => plan.link(from, port, to),
        None => {}
    }
    if let Some(id) = menu_of {
        twice(view, plan, id);
    }
    if let Some((at, from, place)) = view.adds {
        let mut open = true;
        let area = egui::Area::new(ui.id().with("new node")).order(egui::Order::Foreground).fixed_pos(place).constrain_to(ui.ctx().content_rect()).show(ui.ctx(), |ui| {
            kit::acrylic_frame(p).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                if let Some(what) = menu(ui, with, there) {
                    let id = plan.add(at, what);
                    if let Some((from, port)) = from {
                        plan.link(from, port, id);
                    }
                    view.chosen = Some(Chosen::Node(id));
                    open = false;
                }
            });
        });
        // a press beside it, or Esc; the menus that open out of it are areas of their own
        let beside = ui.input(|input| input.pointer.any_pressed() && input.pointer.interact_pos().is_some_and(|at| canvas.contains(at) && !area.response.rect.contains(at))) && !egui::Popup::is_any_open(ui.ctx());
        if !open || beside || ui.input(|input| input.key_pressed(Key::Escape)) {
            view.adds = None;
        }
    }
    if pointer.is_some() && !ui.ctx().wants_keyboard_input() {
        let (gone, undo, redo, same) = ui.input_mut(|input| (
            input.consume_key(Modifiers::NONE, Key::Delete) || input.consume_key(Modifiers::NONE, Key::Backspace), input.consume_key(Modifiers::COMMAND, Key::Z),
            input.consume_key(Modifiers::COMMAND, Key::Y), input.consume_key(Modifiers::COMMAND, Key::D),
        ));
        match view.chosen {
            Some(Chosen::Node(id)) if gone => {
                plan.remove(id);
                view.chosen = None;
            }
            Some(Chosen::Link(link)) if gone => {
                plan.links.retain(|one| *one != link);
                view.chosen = None;
            }
            Some(Chosen::Node(id)) if same => twice(view, plan, id),
            _ => {}
        }
        if undo || redo {
            step_back(view, plan, redo);
        }
    }
}
fn twice(view: &mut View, plan: &mut Plan, id: u32) {
    if let Some(node) = plan.node(id).cloned() {
        let new = plan.add([node.at[0] + 30.0, node.at[1] + 40.0], node.what);
        view.chosen = Some(Chosen::Node(new));
    }
}

fn inspector(ui: &mut egui::Ui, view: &mut View, plan: &mut Plan, with: &mut With, there: &There, p: &Palette) {
    let id = match view.chosen {
        Some(Chosen::Node(id)) if plan.node(id).is_some() => id,
        Some(Chosen::Link(link)) => {
            ui.label(kit::semibold("Связь", 15.0).color(p.text));
            fields::small(ui, "По ней ход переходит от одного узла к другому. Несколько связей из одного узла идут одновременно.");
            if kit::button(ui, Some(icons::TRASH), "Убрать связь", false).clicked() {
                plan.links.retain(|one| *one != link);
                view.chosen = None;
            }
            return;
        }
        _ => {
            ui.label(kit::semibold("Заготовки", 15.0).color(p.text));
            fields::small(ui, "Щёлкните узел на листе, чтобы настроить его. Или возьмите готовый кусок плана: его можно изменить и соединить с другими.");
            return templates(ui, view, plan, there);
        }
    };
    let name = |player: u8| fields::name_of(with.all, player);
    let Some(node) = plan.nodes.iter_mut().find(|node| node.id == id) else { return };
    let look = look(node, p, &name);
    let (mut gone, mut copy) = (false, false);
    ui.horizontal(|ui| {
        ui.label(RichText::new(look.icon).size(18.0).color(look.color));
        ui.add(egui::Label::new(kit::semibold(&look.title, 15.0).color(p.text)).truncate());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            gone = kit::icon_button(ui, icons::TRASH, false, true, "Удалить узел", Some("Del")).clicked();
            copy = kit::icon_button(ui, icons::COPY, false, true, "Ещё один такой же", Some("Ctrl+D")).clicked();
        });
    });
    let owner = Owner::Node(id);
    match &mut node.what {
        Act::Start => fields::small(ui, "С этого узла всё начинается. Проведите от него связи к тому, что должно произойти сразу."),
        Act::Wait { when } => {
            fields::choose_when(ui, when, owner, with);
            fields::when(ui, when, owner, with);
        }
        Act::Do { does } => {
            fields::choose_does(ui, does, owner, with);
            fields::does(ui, does, owner, with);
        }
        Act::Task { title, goals, seconds } => {
            ui.add(egui::TextEdit::singleline(title).hint_text("Как назвать задачу").desired_width(f32::INFINITY));
            let mut out = None;
            for (k, goal) in goals.iter_mut().enumerate() {
                kit::layer_frame(p).inner_margin(egui::Margin::symmetric(9, 7)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(kit::semibold(fields::goal_title(goal), 13.0).color(p.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| if kit::icon_button(ui, icons::TRASH, false, true, "Убрать цель", None).clicked() {
                            out = Some(k);
                        });
                    });
                    fields::goal(ui, goal, seconds, Owner::Aim(id, k), with);
                });
            }
            if let Some(k) = out {
                goals.remove(k);
                *with.spot = None;
            }
            ui.menu_button(RichText::new(format!("{}  Добавить цель", icons::PLUS)).size(13.0), |ui| {
                ui.set_min_width(280.0);
                for (icon, goal) in fields::new_goals(there.you, there.enemy, there.friend) {
                    if kit::menu_item(ui, icon, fields::goal_title(&goal), None, goal != Goal::Survive || !goals.contains(&goal)).on_hover_text(hints::goal(&goal)).clicked() {
                        if (goal == Goal::Survive || goal.is_a_limit() && goals.is_empty()) && *seconds == 0 {
                            *seconds = 30;
                        }
                        if matches!(goal, Goal::Reach { .. } | Goal::Hold { .. }) {
                            *with.spot = Some(Spot { owner: Owner::Aim(id, goals.len()), piece: fields::Piece::Zone });
                        }
                        goals.push(goal);
                        ui.close();
                    }
                }
            });
            if !goals.contains(&Goal::Survive) {
                let mut timed = *seconds > 0;
                if kit::switch_row(ui, icons::TIMER, "На время", &mut timed) {
                    *seconds = if timed { 30 } else { 0 };
                }
                if timed {
                    ui.add(egui::DragValue::new(seconds).range(1..=3600).suffix(" с"));
                }
            }
            fields::small(ui, "У задачи два выхода: сделана или не вышло. Без связи из второго сценарий будет проигран.");
        }
        Act::All => fields::small(ui, "Идёт дальше, когда пришла каждая из связей, ведущих сюда."),
        Act::Chance => fields::small(ui, "Каждый раз выбирает одну из исходящих связей случайно. Так тренировку нельзя выучить наизусть."),
        Act::Repeat { times } => {
            let word = fields::times(*times);
            ui.add(egui::DragValue::new(times).range(1..=100).suffix(word));
            fields::small(ui, "Выход «Каждый раз» ведёт к повторяемой части. Её конец верните связью сюда. Затем сработает «Когда все».");
        }
        Act::Count { name, by } => {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text("Счётчик").desired_width(150.0));
                ui.add(egui::DragValue::new(by).range(-100..=100).custom_formatter(|n, _| format!("{n:+}")));
            });
        }
        Act::Check { name, least } => {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text("Счётчик").desired_width(150.0));
                ui.label("не меньше");
                ui.add(egui::DragValue::new(least).range(-1000..=1000));
            });
        }
        Act::Win => fields::small(ui, "Сценарий пройден. До этого узла должен вести хотя бы один путь."),
        Act::Lose { why } => {
            ui.add(egui::TextEdit::singleline(why).hint_text("Почему проиграно").desired_width(f32::INFINITY));
        }
    }
    ui.add_space(4.0);
    ui.add(egui::TextEdit::singleline(&mut node.note).hint_text("Заметка для себя").desired_width(f32::INFINITY));
    if gone {
        plan.remove(id);
        view.chosen = None;
        *with.spot = None;
    } else if copy {
        twice(view, plan, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_template_can_be_played() {
        let there = There { you: 1, you_at: [40.0, 40.0], enemy: 6, enemy_at: [52.0, 40.0], enemy_kind: "Alarak".to_owned(), friend: 2 };
        for k in 0..TEMPLATES.len() {
            let mut plan = Plan::default();
            let last = put_template(&mut plan, k, None, &there);
            assert!(plan.is_whole() && plan.lacks().is_none(), "{}: {:?}", TEMPLATES[k].1, plan.lacks());
            // another one behind it, and behind nothing
            put_template(&mut plan, (k + 1) % TEMPLATES.len(), Some(last), &there);
            assert!(plan.is_whole());
            lay_out(&mut plan);
            assert!(plan.is_whole());
        }
    }
    #[test]
    fn a_route_is_a_line_on_the_ground() {
        let mut ground = fields::Ground::default();
        let habit = Habit { moves: Moves::Route { points: vec![[1.0, 2.0], [5.0, 2.0]], turn: Turn::Loop }, ..Habit::default() };
        ground.does(&Does::Behave { player: 6, habit }, "x");
        assert_eq!(ground.ways, [(vec![[1.0, 2.0], [5.0, 2.0], [1.0, 2.0]], true)]);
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
