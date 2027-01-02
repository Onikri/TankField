//! How a training is made, told twice: a short page to read, and an example the user makes himself while every step is waited for.
use super::fields::small;
use super::plan::{Act, Plan};
use super::scenario::{Does, Scenario};
use crate::egui::{self, Align, Layout, RichText};
use crate::ui::kit;
use egui_phosphor::regular as icons;

/// The example: the arena as `trainings::blank` makes it, changed step by step.
#[derive(Clone, Default)]
pub struct Coach {
    /// Which step is waited for; none: no example is being made.
    on: Option<usize>,
    /// The plan when the step began: what is asked for is a change in it.
    from: Plan,
    tried: bool,
}
struct Lesson {
    title: &'static str,
    text: &'static str,
}
const STEPS: [Lesson; 6] = [
    Lesson { title: "Откройте план", text: "Перейдите на вкладку «План». Внизу откроется лист: слева направо показано, что и в каком порядке происходит." },
    Lesson { title: "Научите врага двигаться", text: "Щёлкните на листе узел «Повадка героя». Справа появятся его настройки. Выберите там другое движение, например «Держит дистанцию»." },
    Lesson { title: "Сделайте врага опаснее", text: "В том же узле включите «Уклоняется от способностей» или «Бьёт обычными атаками» либо добавьте прокаст." },
    Lesson { title: "Поменяйте задачу", text: "Щёлкните узел «Победите врага». Включите «На время» или добавьте ещё одну цель." },
    Lesson { title: "Проверьте", text: "Нажмите «Проверить» и сыграйте. Потом вернитесь сюда кнопкой «К правке» вверху." },
    Lesson { title: "Сохраните", text: "Дайте тренировке своё название и нажмите «Сохранить». Она появится в разделе «Сценарии», «Мои сценарии»." },
];
/// What the coach looks at.
pub struct Now<'a> {
    pub draft: &'a Scenario,
    pub is_plan: bool,
    pub is_kept: bool,
}
fn habits(plan: &Plan) -> Vec<&super::habit::Habit> {
    plan.does().filter_map(|does| if let Does::Behave { habit, .. } = does { Some(habit) } else { None }).collect()
}
fn tasks(plan: &Plan) -> Vec<&Act> {
    plan.nodes.iter().map(|node| &node.what).filter(|what| matches!(what, Act::Task { .. })).collect()
}
impl Coach {
    pub fn begin(&mut self) {
        *self = Self { on: Some(0), ..Self::default() };
    }
    pub fn is_on(&self) -> bool {
        self.on.is_some()
    }
    pub fn step(&self) -> Option<usize> {
        self.on
    }
    /// The scenario was tried from the builder.
    pub fn has_tried(&mut self) {
        self.tried = true;
    }
    fn is_done(&self, step: usize, now: &Now) -> bool {
        let (was, is) = (habits(&self.from), habits(&now.draft.plan));
        match step {
            0 => now.is_plan,
            1 => !is.is_empty() && is.iter().map(|habit| &habit.moves).ne(was.iter().map(|habit| &habit.moves)) && !is.iter().any(|habit| habit.lacks_a_place()),
            2 => is.iter().any(|habit| habit.dodge > 0.0 || habit.attack.is_some() || !habit.combos.is_empty()),
            3 => tasks(&self.from) != tasks(&now.draft.plan),
            4 => self.tried,
            _ => now.is_kept,
        }
    }
    /// Goes on to the next step as soon as this one is done.
    pub fn look(&mut self, now: &Now) {
        if let Some(step) = self.on {
            if step < STEPS.len() && self.is_done(step, now) {
                self.next(now.draft);
            }
        }
    }
    fn next(&mut self, draft: &Scenario) {
        self.on = self.on.map(|step| step + 1);
        self.from = draft.plan.clone();
        self.tried = false;
    }
    /// The strip at the top of the builder's window.
    pub fn show(&mut self, ui: &mut egui::Ui, draft: &Scenario) {
        let Some(step) = self.on else { return };
        let p = kit::pal(ui);
        egui::Frame::new().fill(p.accent_soft).stroke(egui::Stroke::new(1.0_f32, p.accent)).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 5.0;
            let (title, text) = STEPS.get(step).map_or((format!("{}  Готово", icons::CONFETTI), "Вы собрали свою тренировку. Дальше можно взять другую заготовку, добавить узлы или создать новую по шагам."), |one| (format!("Шаг {} из {}. {}", step + 1, STEPS.len(), one.title), one.text));
            ui.label(kit::semibold(title, 14.0).color(p.text));
            ui.add(egui::Label::new(RichText::new(text).size(12.5).color(p.text)).wrap());
            ui.horizontal(|ui| {
                if step < STEPS.len() {
                    if kit::button(ui, None, "Пропустить шаг", false).clicked() {
                        self.next(draft);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| if kit::button(ui, None, "Закончить пример", false).clicked() {
                        self.on = None;
                    });
                } else if kit::button(ui, Some(icons::CHECK), "Понятно", true).clicked() {
                    self.on = None;
                }
            });
        });
    }
}

const PAGE: [(&str, &str, &str); 7] = [
    (icons::PLUS, "Создать", "«Создать сценарий», «Собрать по шагам»: чему учим, кто играет, что делает враг, когда победа. Получится готовая тренировка, её можно сразу проверить."),
    (icons::USERS, "Герои", "Кто стоит на поле и кем управляет игрок. Героев выбирают в списках команд слева и справа. Переставить героя: кнопка со стрелками на его карточке, потом щелчок по месту на поле."),
    (icons::TREE_STRUCTURE, "План", "Ход тренировки по порядку. Узел это одно событие: враг начал двигаться, игрок получил задачу, пришла волна. Узлы соединяют связями: потяните от кружка справа к следующему узлу."),
    (icons::GAUGE, "Правила", "Когда попытка проиграна, сколько раз можно пропустить удар, медали, туман войны, четыре уровня сложности."),
    (icons::PLAY, "Проверить", "Играете сами то, что собрали. «К правке» возвращает в редактор, всё остаётся как было."),
    (icons::FLOPPY_DISK, "Сохранить", "Тренировка появится в «Мои сценарии». Если чего-то не хватает, редактор скажет, чего именно, и покажет где."),
    (icons::SHARE_NETWORK, "Передать другому", "В «Мои сценарии» нажмите «…», «Показать файл» и отправьте этот файл. Другой человек добавит его кнопкой «Добавить файл» или перетащит в окно."),
];
/// The page to read. True: the example is to begin.
pub fn page(ui: &mut egui::Ui) -> bool {
    let p = kit::pal(ui);
    small(ui, "Тренировка собирается за пару минут. Вот весь путь:");
    for (icon, title, text) in PAGE {
        ui.horizontal_top(|ui| {
            ui.add_sized(egui::Vec2::new(30.0, 24.0), egui::Label::new(RichText::new(icon).size(19.0).color(p.accent)));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(kit::semibold(title, 14.0).color(p.text));
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(p.text_secondary)).wrap());
            });
        });
    }
    ui.add_space(4.0);
    kit::button(ui, Some(icons::GRADUATION_CAP), "Пройти пример с подсказками", true).clicked()
}

#[cfg(test)]
mod tests {
    use super::super::habit::Moves;
    use super::*;
    /// Every step waits for just what it asks, and the whole example can be gone through.
    #[test]
    fn the_example_can_be_done() {
        let mut draft = super::super::trainings::blank();
        let mut coach = Coach::default();
        coach.begin();
        let look = |coach: &mut Coach, draft: &Scenario, is_plan: bool, is_kept: bool| {
            coach.look(&Now { draft, is_plan, is_kept });
            coach.step()
        };
        assert_eq!(look(&mut coach, &draft, false, false), Some(0));
        assert_eq!(look(&mut coach, &draft, true, false), Some(1));
        assert_eq!(look(&mut coach, &draft, true, false), Some(1));
        let change = |draft: &mut Scenario, how: &dyn Fn(&mut Act)| draft.plan.nodes.iter_mut().for_each(|node| how(&mut node.what));
        change(&mut draft, &|what| if let Act::Do { does: Does::Behave { habit, .. } } = what { habit.moves = Moves::Keep { of: 1, near: 6.0, far: 9.0 } });
        assert_eq!(look(&mut coach, &draft, true, false), Some(2));
        change(&mut draft, &|what| if let Act::Do { does: Does::Behave { habit, .. } } = what { habit.dodge = 50.0 });
        assert_eq!(look(&mut coach, &draft, true, false), Some(3));
        change(&mut draft, &|what| if let Act::Task { seconds, .. } = what { *seconds = 30 });
        assert_eq!(look(&mut coach, &draft, true, false), Some(4));
        coach.has_tried();
        assert_eq!(look(&mut coach, &draft, true, false), Some(5));
        assert_eq!(look(&mut coach, &draft, true, true), Some(6));
        assert_eq!(look(&mut coach, &draft, true, true), Some(6));
        assert!(draft.lacks().is_none());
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
