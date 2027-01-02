//! What each sort of goal, event, deed and walk is good for, in a line: under the chosen one and beside the lists they are chosen from.
use super::habit::Moves;
use super::plan::Act;
use super::scenario::{Does, Goal, When};

pub fn goal(goal: &Goal) -> &'static str {
    match goal {
        Goal::Kill { .. } => "Выполнено, когда этот герой погиб. Неважно, кто его добил.",
        Goal::Slay { .. } => "Считаются все смерти врагов, в том числе одного и того же, если он возвращается.",
        Goal::Destroy { .. } => "Выполнено, когда на поле не осталось ни одного такого юнита или постройки.",
        Goal::Survive => "Игрок должен дожить до конца времени.",
        Goal::Reach { .. } => "Герой игрока должен войти в обведённую зону.",
        Goal::Hold { .. } => "Время в зоне складывается: можно выйти и вернуться.",
        Goal::Dodge { .. } => "Считаются промахи прокастов, которые враг бросает по своей повадке. Без прокаста в повадке уворачиваться не от чего.",
        Goal::Land { .. } => "Считаются попадания способностей игрока, обычные атаки не в счёт.",
        Goal::Stay { .. } => "Быть не дальше указанного расстояния. Время складывается.",
        Goal::Combo { .. } => "Игрок нажимает свои кнопки в общей комбинации, когда приходит его очередь.",
        Goal::Deal { .. } => "Считается урон героя игрока по героям врага. Миньоны и башни не в счёт.",
        Goal::Heal { .. } => "Считается здоровье, которое герой игрока вернул своим.",
        Goal::Spare { .. } => "Это ограничение: попытка проиграна, как только урона стало больше.",
    }
}
pub fn when(when: &When) -> &'static str {
    match when {
        When::Time { .. } => "Отсчёт идёт с момента, когда очередь дошла до этого места.",
        When::Between { .. } => "Каждая попытка ждёт по-разному: выучить момент нельзя.",
        When::Key { .. } => "Сработает, когда игрок нажмёт эту клавишу.",
        When::Enter { .. } => "Сработает, когда герой игрока войдёт в зону.",
        When::Death { .. } => "Сработает, когда этот герой погибнет.",
        When::Weak { .. } => "Сработает, когда здоровье героя опустится ниже этой доли.",
        When::Struck { .. } => "Сработает, когда прокасты врага попали столько раз.",
        When::Missed { .. } => "Сработает, когда игрок увернулся столько раз.",
        When::Landed { .. } => "Сработает, когда игрок попал способностями столько раз.",
        When::Gone { .. } => "Сработает, когда таких юнитов не осталось: например, волна убита.",
    }
}
pub fn does(does: &Does) -> &'static str {
    match does {
        Does::Say { .. } => "Слова поверх картинки: что сейчас делать.",
        Does::Units { .. } => "Миньоны, башни и любые юниты игры. Могут сразу пойти в атаку.",
        Does::Waves { .. } => "Обычные волны миньонов самой карты.",
        Does::Vitals { .. } => "Сразу поставить герою столько здоровья и маны.",
        Does::Refresh { .. } => "Все способности готовы, здоровье и мана полные.",
        Does::Quests { .. } => "Все задания талантов считаются выполненными.",
        Does::Ai { .. } => "Героем управляет ИИ игры: дерётся как в обычном матче.",
        Does::Go { .. } => "Герой идёт в указанное место один раз.",
        Does::Hunt { .. } => "Герой идёт за другим, куда бы тот ни ушёл, и нападает.",
        Does::Bring { .. } => "Герой сразу оказывается в этом месте, живой и здоровый.",
        Does::Animate { .. } => "Ваша анимация из раздела анимаций.",
        Does::Level { .. } => "Сразу дать герою этот уровень.",
        Does::Behave { .. } => "Главный способ задать поведение врага: как двигается, уклоняется, бьёт и что бросает.",
        Does::Free { .. } => "Герой перестаёт делать то, что задавала повадка.",
        Does::Away { .. } => "Убрать с поля всех таких юнитов.",
        Does::Speed { .. } => "Замедлить игру, чтобы рассмотреть момент, или вернуть обычную скорость.",
        Does::Effect { .. } => "Оглушение, щит, немота или любой другой эффект из данных игры.",
        Does::Cooldown { .. } => "Одна кнопка будет готова через столько секунд.",
        Does::Charges { .. } => "Сколько зарядов осталось у одной кнопки.",
        Does::Talent { .. } => "Взять или убрать талант прямо во время тренировки.",
    }
}
pub fn moves(moves: &Moves) -> &'static str {
    match moves {
        Moves::Stand => "Неподвижная цель: хорошо для первых попыток.",
        Moves::Wander { .. } | Moves::Box { .. } => "Идёт то туда, то сюда внутри области. Область обведите на поле.",
        Moves::Route { .. } => "Ходит по точкам. Щёлкните их на поле по порядку.",
        Moves::Keep { .. } => "Подходит, если далеко, и отходит, если близко. Так играют стрелки и маги.",
        Moves::Chase { .. } => "Идёт за героем, пока не догонит.",
        Moves::Flee { .. } => "Отходит, пока герой ближе указанного расстояния.",
        Moves::Strafe { .. } => "Ходит поперёк, чтобы в него было труднее попасть.",
        Moves::Guard { .. } => "Встаёт между героем и врагом: принимает удары на себя.",
    }
}
/// What a node of a plan is for.
pub fn node(what: &Act) -> &'static str {
    match what {
        Act::Start => "С него всё начинается. Он в плане один.",
        Act::Wait { .. } => "Ход останавливается здесь, пока это не случится.",
        Act::Do { .. } => "Сделать что-то на поле и сразу идти дальше.",
        Act::Task { .. } => "То, что должен сделать игрок. Можно дать время.",
        Act::All => "Ждёт, пока придут все связи, ведущие сюда.",
        Act::Chance => "Каждая попытка идёт по одной случайной связи.",
        Act::Repeat { .. } => "Повторяет часть плана столько раз.",
        Act::Count { .. } => "Прибавить к счётчику или отнять: очки, ошибки, волны.",
        Act::Check { .. } => "Пойти по одной из двух связей, смотря сколько набралось.",
        Act::Win => "Тренировка пройдена. Без пути сюда выиграть нельзя.",
        Act::Lose { .. } => "Попытка проиграна. Напишите, почему: игрок это прочитает.",
    }
}
#[cfg(test)]
mod tests {
    use super::super::fields;
    #[test]
    fn every_sort_has_its_line() {
        assert!(fields::new_goals(1, 6, 2).iter().all(|one| !super::goal(&one.1).is_empty()));
        assert!(fields::whens(1).iter().all(|one| !super::when(one).is_empty()));
        assert!(fields::all_does(1, 6).iter().all(|one| !super::does(one).is_empty()));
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
