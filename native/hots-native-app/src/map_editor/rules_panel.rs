//! The map's rules in the settings: when something comes to pass, what is done. What a rule means is shown on the ground by a click.
use super::inspector::number_field;
use super::overlay::color;
use super::{Editor, Tool};
use crate::egui::{self, Color32, RichText};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::rules::{Deed, Rule, When, MOST_DEEDS, MOST_RULES};
use hots_map_project::{At, Fixed, Id, Who};

/// What a click on the ground is for: of the rule with this number, its `When` or this one of its deeds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Asks {
    rule: u32,
    deed: Option<usize>,
}
const NOTHING: Id = Id(0);
/// By the order of the list, each with what a new one is like.
fn whens() -> [(&'static str, When); 9] {
    [
        ("Карта началась", When::Begins),
        ("Прошло время, снова и снова", When::Every { seconds: Fixed::of(30.0) }),
        ("Герой вошёл в круг", When::Enters { who: Who::Any, at: At::default(), radius: Fixed::of(5.0) }),
        ("Погиб предмет или отряд", When::Falls { what: NOTHING }),
        ("Осталось мало здоровья", When::Weakens { what: NOTHING, percent: 50 }),
        ("Погиб герой", When::Dies { who: Who::Any }),
        ("Точку захватили", When::Taken { what: NOTHING, who: Who::Any }),
        ("Все точки у одной стороны", When::Holds { who: Who::Any }),
        ("Сработало другое правило", When::Follows { rule: 0 }),
    ]
}
fn deeds() -> [(&'static str, &'static str, Deed); 18] {
    [
        (icons::CHAT_TEXT, "Сказать", Deed::Says { text: String::new(), seconds: Fixed::of(5.0) }),
        (icons::VIDEO_CAMERA, "Показать место", Deed::Shows { shot: hots_map_project::Shot::default() }),
        (icons::FILM_STRIP, "Показать ролик", Deed::Films { shots: Vec::new(), rests: true }),
        (icons::ARROWS_OUT_CARDINAL, "Сдвинуть украшение", Deed::Moves { what: NOTHING, to: At::default(), up: Fixed::of(-4.0), seconds: Fixed::of(3.0) }),
        (icons::ARROW_U_UP_LEFT, "Вернуть украшение", Deed::Returns { what: NOTHING, seconds: Fixed::of(3.0) }),
        (icons::BELL_RINGING, "Вызвать отряд", Deed::Calls { what: NOTHING }),
        (icons::ARROW_BEND_UP_RIGHT, "Отправить отряд", Deed::Sends { what: NOTHING, to: At::default() }),
        (icons::ERASER, "Убрать предмет", Deed::Removes { what: NOTHING }),
        (icons::LOCK_OPEN, "Открыть машину", Deed::Opens { what: NOTHING, who: Who::Any }),
        (icons::LOCK, "Закрыть машину", Deed::Shuts { what: NOTHING }),
        (icons::HANDSHAKE, "Отдать стороне", Deed::Gives { what: NOTHING, who: Who::Any }),
        (icons::LIGHTNING, "Ударить", Deed::Strikes { what: NOTHING, percent: 25 }),
        (icons::BIRD, "Полёт Синдрагосы", Deed::Flies { what: NOTHING, who: Who::Blue, seconds: Fixed::of(20.0) }),
        (icons::SNOWFLAKE, "Дать «Стужу»", Deed::Chills { who: Who::Any, seconds: Fixed::of(30.0), heroes: 15, others: 25 }),
        (icons::WAVES, "Волны на линиях", Deed::Waves { on: true }),
        (icons::TREND_UP, "Дать уровень", Deed::Levels { who: Who::Any, level: 10 }),
        (icons::FIRST_AID, "Вылечить героев", Deed::Heals { who: Who::Any }),
        (icons::FLAG_CHECKERED, "Закончить карту", Deed::Ends { text: "Победа!".to_owned() }),
    ]
}
fn same_kind<T>(a: &T, b: &T) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}
pub(super) fn who_is(ui: &mut egui::Ui, id: impl std::hash::Hash, who: &mut Who, names: [&str; 3]) {
    let now = Who::ALL.iter().position(|one| one.0 == *who).unwrap_or(0);
    egui::ComboBox::from_id_salt(id).width(ui.available_width() - 8.0).selected_text(names[now]).show_ui(ui, |ui| {
        for ((one, _), name) in Who::ALL.into_iter().zip(names) {
            ui.selectable_value(who, one, name);
        }
    });
}
const OWNERS: [&str; 4] = ["", "любой стороны", "синих", "красных"];
const SIDES: [&str; 3] = ["Любая сторона", "Синие", "Красные"];
const HEROES: [&str; 3] = ["Всем героям", "Героям синих", "Героям красных"];
/// So wide, from its left edge: `add_sized` sets a text in the middle.
pub(super) fn left(ui: &mut egui::Ui, wide: f32, label: egui::Label) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(wide, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(wide);
        ui.add(label)
    }).inner
}
fn number(ui: &mut egui::Ui, p: &Palette, label: &str, value: f64, range: std::ops::RangeInclusive<f64>, hint: &str) -> Option<f64> {
    ui.horizontal(|ui| {
        ui.set_min_height(26.0);
        left(ui, 146.0, egui::Label::new(RichText::new(label).size(13.0).color(p.text_secondary))).on_hover_text(hint);
        number_field(ui, label, value, range, 0.1, "")
    }).inner
}

impl Editor {
    /// The rule in a few words: what the closed one shows.
    fn in_words(&self, rule: &Rule) -> String {
        let hero = |who: &Who| Who::ALL.iter().find(|one| one.0 == *who).map_or("", |one| one.1);
        match &rule.when {
            When::Begins if rule.wait.0 > 0 => format!("Через {} с от начала", rule.wait.real()),
            When::Begins => "В начале карты".to_owned(),
            When::Every { seconds } => format!("Каждые {} с", seconds.real()),
            When::Enters { who, .. } => format!("{} вошёл в круг", hero(who)),
            When::Falls { what } => format!("Погибает: {}", self.called_so(*what)),
            When::Weakens { what, percent } => format!("{percent}% здоровья: {}", self.called_so(*what)),
            When::Dies { who } => format!("{} погиб", hero(who)),
            When::Taken { what, who } => format!("{} у {}", self.called_so(*what), OWNERS[1 + Who::ALL.iter().position(|one| one.0 == *who).unwrap_or(0)]),
            When::Holds { who } => format!("Все точки у {}", OWNERS[1 + Who::ALL.iter().position(|one| one.0 == *who).unwrap_or(0)]),
            When::Follows { rule } => format!("После правила {}", self.project.rules.iter().position(|one| one.id == *rule).map_or("?".to_owned(), |k| (k + 1).to_string())),
        }
    }
    fn called_so(&self, id: Id) -> String {
        let Some(thing) = self.project.get(id) else { return if id == NOTHING { "не указан".to_owned() } else { "предмет убран с карты".to_owned() } };
        let entry = self.browser.library.as_ref().and_then(|library| library.entry(thing.what.name()));
        match (entry, &self.book) {
            (Some(entry), _) => super::palette::caption(&entry.label),
            (None, Some(book)) => super::palette::caption(book.label(thing.what.name())),
            _ => thing.what.name().to_owned(),
        }
    }
    /// A button that waits for a click on the ground, and what is there now.
    fn ask_for(&mut self, ui: &mut egui::Ui, p: &Palette, asks: Asks, now: Result<String, String>, hint: &str) {
        ui.horizontal(|ui| {
            let waits = self.asks == Some(asks);
            if kit::button(ui, Some(icons::CROSSHAIR), if waits { "Щёлкните на карте" } else { "Указать" }, waits).on_hover_text(hint).clicked() {
                self.asks = (!waits).then_some(asks);
                (self.pathing, self.tool) = (false, Tool::Choose);
            }
            let (text, color) = match now {
                Ok(text) => (text, p.text),
                Err(text) => (text, p.gold),
            };
            ui.add(egui::Label::new(RichText::new(text).size(12.5).color(color)).truncate());
        });
    }
    fn thing_of(&mut self, ui: &mut egui::Ui, p: &Palette, asks: Asks, id: Id) {
        let name = self.called_so(id);
        let now = if self.project.get(id).is_some() { Ok(name) } else { Err(name) };
        self.ask_for(ui, p, asks, now, "Щёлкните на карте предмет, юнита или героя");
    }
    fn place_of(&mut self, ui: &mut egui::Ui, p: &Palette, asks: Asks, at: At) {
        let [x, y] = at.real();
        let now = if at == At::default() { Err("место не указано".to_owned()) } else { Ok(format!("{x:.0} · {y:.0}")) };
        self.ask_for(ui, p, asks, now, "Щёлкните место на карте");
    }
    pub(super) fn is_asking(&self) -> bool {
        self.rules_shown && self.asks.is_some()
    }
    /// The click it waited for. False: there is nothing there, it waits on.
    pub(super) fn answer(&mut self, at: At, units: &[u32]) -> bool {
        let Some(asks) = self.asks else { return false };
        let thing = self.thing_at(at, units);
        let there: Vec<Id> = self.project.things().map(|one| one.0).collect();
        let Some(rule) = self.project.rules.iter_mut().find(|rule| rule.id == asks.rule) else { return false };
        let (place, what) = match asks.deed.map(|k| rule.does.get_mut(k)) {
            None => match &mut rule.when {
                When::Enters { at, .. } => (Some(at), None),
                When::Falls { what } | When::Weakens { what, .. } | When::Taken { what, .. } => (None, Some(what)),
                _ => (None, None),
            },
            Some(Some(Deed::Calls { what } | Deed::Removes { what } | Deed::Opens { what, .. } | Deed::Shuts { what } | Deed::Gives { what, .. } | Deed::Strikes { what, .. } | Deed::Flies { what, .. })) => (None, Some(what)),
            // first who, then where to
            Some(Some(Deed::Returns { what, .. })) => (None, Some(what)),
            Some(Some(Deed::Moves { what, to, .. } | Deed::Sends { what, to })) => if !there.contains(what) { (None, Some(what)) } else { (Some(to), None) },
            Some(_) => (None, None),
        };
        let mut waits_on = false;
        match (place, what) {
            (Some(place), _) => *place = at,
            (_, Some(what)) => match thing {
                Some(id) => {
                    *what = id;
                    waits_on = matches!(asks.deed.and_then(|k| rule.does.get(k)), Some(Deed::Sends { to, .. }) if *to == At::default());
                }
                None => {
                    self.say("Здесь ничего не стоит: щёлкните по самому предмету");
                    return false;
                }
            },
            _ => {}
        }
        // who is called waits for it
        if let Some(Deed::Calls { what }) = asks.deed.and_then(|k| rule.does.get(k)).cloned() {
            self.waits_to_be_called(what);
        }
        if !waits_on {
            self.asks = None;
        }
        self.touched();
        true
    }
    fn waits_to_be_called(&mut self, id: Id) {
        if self.project.get(id).is_some_and(|thing| matches!(thing.what, hots_map_project::What::Unit(_)) && !thing.duty.as_ref().is_some_and(|duty| duty.called)) {
            let kinds = self.book.as_ref().map(|book| book.kinds.clone()).unwrap_or_default();
            let changes = self.project.change(&kinds, "Приходит по правилу", &[id], |thing| thing.duty.get_or_insert_default().called = true);
            self.changed(changes);
        }
    }
    /// The circles of the rules on the ground: the place, how far, whether it is waited for, the rule's number in the list.
    pub(super) fn circles(&self) -> Vec<(At, f64, bool, usize)> {
        let all = self.project.rules.iter().enumerate().filter(|_| self.rules_shown);
        all.filter_map(|(k, rule)| match &rule.when {
            When::Enters { at, radius, .. } if *at != At::default() => Some((*at, radius.real(), self.asks.is_some_and(|asks| asks.rule == rule.id), k + 1)),
            _ => None,
        }).collect()
    }

    pub(super) fn rules_fields(&mut self, ui: &mut egui::Ui, p: &Palette, engine: &Engine) {
        ui.label(kit::semibold("Правила карты", 15.0).color(p.text));
        ui.label(RichText::new("Когда что-то случилось, что сделать. Работают в пробе и в комнате").size(12.0).color(p.text_secondary));
        let (mut gone, mut twice, mut up) = (None, None, None);
        for k in 0..self.project.rules.len() {
            let before = self.project.rules[k].clone();
            let mut rule = before.clone();
            let title = if rule.name.is_empty() { self.in_words(&rule) } else { rule.name.clone() };
            egui::Frame::new().fill(kit::with_alpha(p.text, 0.045)).corner_radius(8.0).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let id = ui.make_persistent_id(("map rule", rule.id));
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
                ui.horizontal(|ui| {
                    let open = state.is_open();
                    if kit::icon_button(ui, if open { icons::CARET_DOWN } else { icons::CARET_RIGHT }, false, true, if open { "Свернуть" } else { "Развернуть" }, None).clicked() {
                        state.toggle(ui);
                    }
                    let wide = ui.available_width() - 48.0;
                    let label = egui::Label::new(kit::semibold(format!("{}. {title}", k + 1), 13.0).color(p.text)).truncate().sense(egui::Sense::click());
                    if left(ui, wide, label).clicked() {
                        state.toggle(ui);
                    }
                    ui.menu_button(icons::DOTS_THREE_VERTICAL, |ui| {
                        if ui.add_enabled(k > 0, egui::Button::new("Выше")).clicked() {
                            up = Some(k);
                            ui.close();
                        }
                        if ui.button("Копия").clicked() {
                            twice = Some(k);
                            ui.close();
                        }
                        if ui.button("Удалить").clicked() {
                            gone = Some(k);
                            ui.close();
                        }
                    });
                });
                if !state.is_open() {
                    let all = deeds();
                    let names: Vec<&str> = rule.does.iter().filter_map(|deed| all.iter().find(|one| same_kind(&one.2, deed)).map(|one| one.1)).collect();
                    let names = if names.is_empty() { "Пока ничего не делает".to_owned() } else { names.join(", ") };
                    ui.add(egui::Label::new(RichText::new(names).size(12.0).color(p.text_secondary)).truncate());
                }
                state.store(ui.ctx());
                if state.is_open() {
                    ui.push_id(rule.id, |ui| self.one_rule(ui, p, engine, &mut rule));
                }
            });
            if rule != before {
                // the ground's answer may have changed it as well, in this very picture it has not
                self.project.rules[k] = rule;
                self.touched();
            }
        }
        if let Some(k) = twice.filter(|_| self.project.rules.len() < MOST_RULES) {
            let copy = Rule { id: Rule::new(&self.project.rules).id, ..self.project.rules[k].clone() };
            self.project.rules.insert(k + 1, copy);
        }
        if let Some(k) = up {
            self.project.rules.swap(k - 1, k);
        }
        if let Some(k) = gone {
            self.project.rules.remove(k);
            self.asks = None;
        }
        if twice.is_some() || up.is_some() || gone.is_some() {
            self.touched();
        }
        let full = self.project.rules.len() >= MOST_RULES;
        if !full && kit::button(ui, Some(icons::PLUS), "Правило", true).on_hover_text("Новое правило: когда и что сделать").clicked() {
            let rule = Rule::new(&self.project.rules);
            let id = ui.make_persistent_id(("map rule", rule.id));
            // the frame of a rule has the same parent
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true).store(ui.ctx());
            self.project.rules.push(rule);
            self.touched();
        }
    }
    fn one_rule(&mut self, ui: &mut egui::Ui, p: &Palette, engine: &Engine, rule: &mut Rule) {
        ui.add(egui::TextEdit::singleline(&mut rule.name).hint_text("Название, если нужно").desired_width(f32::INFINITY));
        ui.label(RichText::new("Когда").size(12.0).color(p.text_secondary));
        let all = whens();
        let now = all.iter().position(|one| same_kind(&one.1, &rule.when)).unwrap_or(0);
        egui::ComboBox::from_id_salt("when").width(ui.available_width() - 8.0).selected_text(all[now].0).show_ui(ui, |ui| {
            for (k, (name, when)) in all.iter().enumerate() {
                if ui.selectable_label(k == now, *name).clicked() && k != now {
                    rule.when = when.clone();
                    self.asks = matches!(rule.when, When::Enters { .. } | When::Falls { .. } | When::Weakens { .. } | When::Taken { .. }).then_some(Asks { rule: rule.id, deed: None });
                }
            }
        });
        let asks = Asks { rule: rule.id, deed: None };
        match &mut rule.when {
            When::Begins => {}
            When::Every { seconds } => {
                if let Some(new) = number(ui, p, "Каждые, с", seconds.real(), 0.5..=3600.0, "Через столько секунд снова и снова") {
                    *seconds = Fixed::of(new);
                }
            }
            When::Enters { who, at, radius } => {
                who_is(ui, "who enters", who, Who::ALL.map(|one| one.1));
                self.place_of(ui, p, asks, *at);
                if let Some(new) = number(ui, p, "Радиус, кл", radius.real(), 1.0..=60.0, "Круг виден на карте") {
                    *radius = Fixed::of(new);
                }
            }
            When::Falls { what } => self.thing_of(ui, p, asks, *what),
            When::Weakens { what, percent } => {
                self.thing_of(ui, p, asks, *what);
                if let Some(new) = number(ui, p, "Осталось, %", f64::from(*percent), 1.0..=99.0, "Столько здоровья или меньше") {
                    *percent = new.round() as u8;
                }
            }
            When::Dies { who } => who_is(ui, "who dies", who, Who::ALL.map(|one| one.1)),
            When::Taken { what, who } => {
                self.thing_of(ui, p, asks, *what);
                who_is(ui, "who takes", who, SIDES);
            }
            When::Holds { who } => who_is(ui, "who holds", who, SIDES),
            When::Follows { rule: other } => {
                let words = |one: &Rule, k: usize| format!("{}. {}", k + 1, if one.name.is_empty() { self.in_words(one) } else { one.name.clone() });
                let others: Vec<(u32, String)> = self.project.rules.iter().enumerate().map(|(k, one)| (one.id, words(one, k))).collect();
                let text = others.iter().find(|one| one.0 == *other).map_or("Выберите правило", |one| &one.1);
                egui::ComboBox::from_id_salt("which rule").width(ui.available_width() - 8.0).truncate().selected_text(text).show_ui(ui, |ui| {
                    for (id, name) in others.iter().filter(|one| one.0 != rule.id) {
                        ui.selectable_value(other, *id, name);
                    }
                });
            }
        }
        if let Some(new) = number(ui, p, "Спустя, с", rule.wait.real(), 0.0..=3600.0, "Подождать столько секунд после этого") {
            rule.wait = Fixed::of(new);
        }
        if !matches!(rule.when, When::Begins | When::Every { .. }) {
            kit::switch_row(ui, icons::REPEAT, "Каждый раз", &mut rule.again);
        }
        ui.label(RichText::new("Сделать").size(12.0).color(p.text_secondary));
        let kinds = deeds();
        let mut gone = None;
        for k in 0..rule.does.len() {
            ui.push_id(k, |ui| {
                let asks = Asks { rule: rule.id, deed: Some(k) };
                let deed = &mut rule.does[k];
                let (icon, name, _) = kinds.iter().find(|one| same_kind(&one.2, deed)).expect("every deed has its name");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*icon).size(15.0).color(p.accent));
                    let wide = ui.available_width() - 48.0;
                    left(ui, wide, egui::Label::new(kit::semibold(*name, 13.0).color(p.text)));
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать действие", None).clicked() {
                        gone = Some(k);
                    }
                });
                match deed {
                    Deed::Says { text, seconds } => {
                        ui.add(egui::TextEdit::multiline(text).hint_text("Что сказать игроку").desired_rows(2).desired_width(f32::INFINITY).char_limit(400));
                        if let Some(new) = number(ui, p, "Видно, с", seconds.real(), 1.0..=60.0, "Столько секунд текст на экране") {
                            *seconds = Fixed::of(new);
                        }
                    }
                    Deed::Shows { shot } => {
                        ui.add(egui::TextEdit::multiline(&mut shot.text).hint_text("Подпись").desired_rows(1).desired_width(f32::INFINITY).char_limit(400));
                        ui.horizontal(|ui| {
                            let is_new = shot.at == At::default();
                            if kit::button(ui, Some(icons::CAMERA), if is_new { "Снять отсюда" } else { "Снять заново" }, is_new).on_hover_text("Запомнить, что сейчас видит камера").clicked() {
                                *shot = hots_map_project::Shot { text: std::mem::take(&mut shot.text), stays: shot.stays, ..self.shot_of_now(engine) };
                            }
                            if !is_new && kit::button(ui, Some(icons::PLAY), "Показать", false).clicked() {
                                self.show_a_place(shot);
                            }
                        });
                        if let Some(new) = number(ui, p, "Видно, с", shot.stays.real(), 0.5..=60.0, "Потом камера вернётся к игроку, матч не останавливается") {
                            shot.stays = Fixed::of(new);
                        }
                    }
                    Deed::Films { shots, rests } => {
                        ui.label(RichText::new("Наведите камеру и добавляйте кадры: она пролетит от одного к другому").size(12.0).color(p.text_secondary));
                        self.edit_shots(ui, p, engine, shots);
                        kit::switch_row(ui, icons::PAUSE, "Матч стоит, пока идёт ролик", rests);
                    }
                    Deed::Moves { what, to, up, seconds } => {
                        self.thing_of(ui, p, asks, *what);
                        if self.project.get(*what).is_some_and(|thing| !thing.is_decor()) {
                            ui.label(RichText::new("Двигать можно только украшения: ворота, мосты, корабли").size(12.0).color(p.warning));
                        }
                        ui.horizontal(|ui| {
                            let [x, y] = to.real();
                            let text = if *to == At::default() { "Остаётся на месте".to_owned() } else { format!("Уходит в {x:.0} · {y:.0}") };
                            ui.label(RichText::new(text).size(12.5).color(p.text));
                            if self.project.get(*what).is_some() && kit::button(ui, Some(icons::CROSSHAIR_SIMPLE), "Куда", false).on_hover_text("Щёлкнуть место на карте").clicked() {
                                self.asks = Some(asks);
                            }
                            if *to != At::default() && kit::icon_button(ui, icons::X, false, true, "Не уходит в сторону", None).clicked() {
                                *to = At::default();
                            }
                        });
                        if let Some(new) = number(ui, p, "Вверх, кл", up.real(), -12.0..=12.0, "Меньше нуля: уходит в землю") {
                            *up = Fixed::of(new);
                        }
                        if let Some(new) = number(ui, p, "Едет, с", seconds.real(), 0.0..=60.0, "Пройти сквозь него можно сразу") {
                            *seconds = Fixed::of(new);
                        }
                    }
                    Deed::Returns { what, seconds } => {
                        self.thing_of(ui, p, asks, *what);
                        if let Some(new) = number(ui, p, "Едет, с", seconds.real(), 0.0..=60.0, "Станет твёрдым, когда вернётся") {
                            *seconds = Fixed::of(new);
                        }
                    }
                    Deed::Calls { what } => self.thing_of(ui, p, asks, *what),
                    Deed::Removes { what } | Deed::Shuts { what } => self.thing_of(ui, p, asks, *what),
                    Deed::Opens { what, who } => {
                        self.thing_of(ui, p, asks, *what);
                        who_is(ui, "who gets in", who, ["Обеим сторонам", "Синим", "Красным"]);
                    }
                    Deed::Gives { what, who } => {
                        self.thing_of(ui, p, asks, *what);
                        who_is(ui, "who owns it", who, ["Станет ничьим", "Синим", "Красным"]);
                    }
                    Deed::Strikes { what, percent } => {
                        self.thing_of(ui, p, asks, *what);
                        if let Some(new) = number(ui, p, "Отнять, %", f64::from(*percent), 1.0..=100.0, "От полного здоровья") {
                            *percent = new.round() as u8;
                        }
                    }
                    Deed::Sends { what, to } => {
                        self.thing_of(ui, p, asks, *what);
                        if self.project.get(*what).is_some() {
                            let [x, y] = to.real();
                            let text = if *to == At::default() { "Куда: щёлкните место на карте".to_owned() } else { format!("Куда: {x:.0} · {y:.0}") };
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(text).size(12.5).color(if *to == At::default() { p.gold } else { p.text }));
                                if kit::icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, false, true, "Выбрать отряд заново", None).clicked() {
                                    (*what, *to, self.asks) = (NOTHING, At::default(), Some(asks));
                                }
                            });
                        }
                    }
                    Deed::Flies { what, who, seconds } => {
                        self.thing_of(ui, p, asks, *what);
                        who_is(ui, "for whom it flies", who, ["Против обеих сторон", "За синих", "За красных"]);
                        if let Some(new) = number(ui, p, "Заморозка, с", seconds.real(), 1.0..=120.0, "Постройки и войска под ней, героев не трогает") {
                            *seconds = Fixed::of(new);
                        }
                    }
                    Deed::Chills { who, seconds, heroes, others } => {
                        who_is(ui, "who has the frost", who, HEROES);
                        if let Some(new) = number(ui, p, "Держится, с", seconds.real(), 1.0..=600.0, "Кто за это время оживёт, получит её тоже") {
                            *seconds = Fixed::of(new);
                        }
                        for (label, value) in [("Героев медленнее на, %", heroes), ("Остальных на, %", others)] {
                            if let Some(new) = number(ui, p, label, f64::from(*value), 0.0..=90.0, "Врагов рядом с героем") {
                                *value = new.round() as u8;
                            }
                        }
                    }
                    Deed::Waves { on } => {
                        kit::segmented(ui, "waves on", on, &[(true, "Начать", None), (false, "Остановить", None)]);
                    }
                    Deed::Levels { who, level } => {
                        who_is(ui, "who gets it", who, HEROES);
                        if let Some(new) = number(ui, p, "Уровень", f64::from(*level), 1.0..=30.0, "Станет таким") {
                            *level = new.round() as u8;
                        }
                    }
                    Deed::Heals { who } => who_is(ui, "who is healed", who, HEROES),
                    Deed::Ends { text } => {
                        ui.add(egui::TextEdit::singleline(text).hint_text("Что написать").desired_width(f32::INFINITY).char_limit(120));
                    }
                }
            });
        }
        if let Some(k) = gone {
            rule.does.remove(k);
            self.asks = None;
        }
        if rule.does.len() < MOST_DEEDS {
            ui.menu_button(RichText::new(format!("{}  Действие", icons::PLUS)).size(13.0), |ui| {
                for (icon, name, deed) in &kinds {
                    if ui.button(RichText::new(format!("{icon}  {name}")).size(13.0)).clicked() {
                        rule.does.push(deed.clone());
                        self.asks = matches!(deed, Deed::Moves { .. } | Deed::Returns { .. } | Deed::Calls { .. } | Deed::Removes { .. } | Deed::Sends { .. } | Deed::Opens { .. } | Deed::Shuts { .. } | Deed::Gives { .. } | Deed::Strikes { .. } | Deed::Flies { .. }).then_some(Asks { rule: rule.id, deed: Some(rule.does.len() - 1) });
                        ui.close();
                    }
                }
            });
        }
    }
    pub(super) fn ring_colour(p: &Palette, own: bool) -> Color32 {
        kit::with_alpha(color(p, 0), if own { 1.0 } else { 0.7 })
    }
    /// `engine editor rule add JSON | clear | show | ask N [DEED] | click X Y`: a rule as the map's file has it.
    pub(super) fn rule_told(&mut self, rest: &str) -> Result<(), String> {
        let (word, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let numbers: Vec<f64> = text.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        match word {
            "add" => {
                let rule: Rule = serde_json::from_str(text).map_err(|why| why.to_string())?;
                rule.does.iter().for_each(|deed| if let Deed::Calls { what } = deed { self.waits_to_be_called(*what) });
                self.project.rules.push(rule);
                self.touched();
            }
            "clear" => self.project.rules.clear(),
            "show" => (self.rules_shown, self.history_shown) = (!self.rules_shown, false),
            "ask" => self.asks = Some(Asks { rule: *numbers.first().ok_or("which?")? as u32, deed: numbers.get(1).map(|k| *k as usize) }),
            "click" if numbers.len() == 2 => drop(self.answer(At::of(numbers[0], numbers[1]), &[])),
            _ => return Err("add JSON, clear, show, ask N [DEED], click X Y".into()),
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
