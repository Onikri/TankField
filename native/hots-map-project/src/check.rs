//! What is wrong with a map before it is played: said in the user's words, with the place and the things it is about. What only the ground knows
//! (where one can walk, how far it is) is asked of whoever has the ground.
use crate::{
    camp::MOST_CAMPS,
    lines::{Course, Line},
    own::MOST_LANES,
    place::At,
    project::{Id, Project, Thing, What},
    role::{Role, TOWER},
    rules::{Deed, Rule, When, Who},
    town::MOST_TOWNS,
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The game's script has room for no more: `libGame_gv_capturePointMaxCount_C`, `libMapM_gv_vehicle_MaxNumberOfVehicles_C`, and of ours
/// `TankField_mostGifts`, `TankField_mostAltars` (hots-formats, own_units.rs).
const MOST_POINTS: usize = 15;
const MOST_MACHINES: usize = 30;
const MOST_GIFTS: usize = 16;
const MOST_ALTARS: usize = 8;
/// A side is worse off when it is farther by so much of the way, and by so many cells.
const UNFAIR: (f64, f64) = (0.12, 6.0);
/// A finding about many things names so many of them.
const NAMED: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weight {
    /// The map cannot be played so.
    Breaks,
    /// It can, but not as it was meant.
    Hurts,
    /// Good to know.
    Note,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub weight: Weight,
    pub what: String,
    /// What to do about it.
    pub how: &'static str,
    pub at: Option<At>,
    pub things: Vec<Id>,
}
/// What the ground knows.
pub struct Known<'a> {
    /// Left, bottom, right, top of where one can walk at all.
    pub square: [f64; 4],
    /// A hero can stand there or a step beside it.
    pub is_open: &'a dyn Fn(At) -> bool,
    /// So many cells a hero goes from there to here; none: there is no way.
    pub far: &'a dyn Fn(At, At) -> Option<f64>,
    /// The cells of the map a thing's own ground takes.
    pub cells: &'a dyn Fn(&Thing) -> Vec<[i32; 2]>,
    /// What the user calls it.
    pub name: &'a dyn Fn(&Thing) -> String,
    /// Where the heroes of the two sides begin, the blue ones first; none: the ground does not say.
    pub starts: Option<[At; 2]>,
}

fn said(weight: Weight, what: impl Into<String>, how: &'static str) -> Finding {
    Finding { weight, what: what.into(), how, at: None, things: Vec::new() }
}
impl Finding {
    fn at(mut self, at: At) -> Self {
        self.at = Some(at);
        self
    }
    fn of(mut self, id: Id, thing: &Thing) -> Self {
        self.at.get_or_insert(thing.at);
        self.things.push(id);
        self
    }
}
/// What a point, an altar, a camp is for the heroes: they have to come to it.
fn is_a_goal(thing: &Thing) -> bool {
    matches!(thing.what, What::Camp(_)) || matches!(thing.role, Some(Role::Point { .. } | Role::Machine(_) | Role::Offering { .. } | Role::Altar { .. })) || thing.what.name() == TOWER
}

impl Project {
    /// The gravest first.
    pub fn check(&self, known: &Known) -> Vec<Finding> {
        let mut all = Vec::new();
        self.check_the_sides(known, &mut all);
        self.check_the_things(known, &mut all);
        self.check_the_numbers(&mut all);
        self.check_the_goals(known, &mut all);
        self.check_the_rules(known, &mut all);
        all.sort_by_key(|finding| finding.weight); // the order within a weight stays
        all
    }
    fn check_the_sides(&self, known: &Known, all: &mut Vec<Finding>) {
        let starts = known.starts;
        if let Some(own) = &self.own {
            for (side, at) in ["синих", "красных"].into_iter().zip(own.starts) {
                if !(known.is_open)(at) {
                    all.push(said(Weight::Breaks, format!("Старт {side} на месте, где не пройти"), "Передвиньте его в «Разметке» или откройте землю").at(at));
                }
            }
            let lanes = self.lanes();
            if lanes.is_empty() {
                all.push(said(Weight::Note, "Нет ни одной линии, войска не пойдут", "Отметьте дорогу от ядра к ядру как линию войск"));
            }
            for lane in &lanes {
                // the ends lie in the cores themselves
                let shut: Vec<&At> = lane.iter().skip(1).take(lane.len().saturating_sub(2)).filter(|at| !(known.is_open)(**at)).collect();
                if let Some(at) = shut.first() {
                    all.push(said(Weight::Hurts, format!("Линия войск идёт там, где не пройти: {}", many(shut.len(), "место", "места", "мест")), "Передвиньте дорогу или откройте землю под ней").at(**at));
                }
                for (side, core, end) in [("синих", own.cores[0], lane[0]), ("красных", own.cores[1], lane[lane.len() - 1])] {
                    if off(core, end) > 14.0 {
                        all.push(said(Weight::Hurts, format!("Линия войск не доходит до ядра {side}"), "Начните и кончите дорогу у ядер").at(end));
                    }
                }
            }
            let marked = self.lines().filter(|(_, line)| line.course == Course::Road && line.is_lane && line.points.len() > 1).map(|(_, line)| 1 + usize::from(two_ways(line, self.middle))).sum::<usize>();
            if marked > MOST_LANES {
                all.push(said(Weight::Hurts, format!("Дорог для войск отмечено {marked}, а игра водит войска только по {MOST_LANES}"), "Снимите отметку с лишних"));
            }
        }
        if let Some([blue, red]) = starts {
            let both = (known.is_open)(blue) && (known.is_open)(red);
            if both && (known.far)(blue, red).is_none() {
                all.push(said(Weight::Breaks, "От старта синих не дойти до старта красных", "Откройте проход: место разрыва видно в показе «где пройти»").at(blue));
            }
        }
    }
    fn check_the_things(&self, known: &Known, all: &mut Vec<Finding>) {
        let [left, bottom, right, top] = known.square;
        let mut taken: HashMap<[i32; 2], Id> = HashMap::new();
        let mut met: HashSet<(Id, Id)> = HashSet::new();
        let (mut outside, mut shut, mut own) = (Vec::new(), Vec::new(), Vec::new());
        for (id, thing) in self.things().filter(|(_, thing)| !thing.is_decor()) {
            let [x, y] = thing.at.real();
            if x < left || x > right || y < bottom || y > top {
                outside.push((id, thing));
                continue;
            }
            for cell in (known.cells)(thing) {
                if let Some(other) = taken.insert(cell, id).filter(|other| *other != id) {
                    met.insert((other.min(id), other.max(id)));
                }
            }
            // a building shuts its place itself; a hero, a troop or a camp has to stand on open ground
            if ((known.cells)(thing).is_empty() || is_a_goal(thing)) && !(known.is_open)(thing.at) {
                shut.push((id, thing));
            }
            if self.own.is_none() && crate::role::needs_own_ground(thing.what.name()) || matches!(&thing.what, What::Camp(camp) if self.own.is_none() && camp.kind.needs_own_ground()) {
                own.push((id, thing));
            }
        }
        let mut tell = |weight, those: Vec<(Id, &Thing)>, what: &str, how| {
            if let Some((_, first)) = those.first() {
                let begun = said(weight, format!("{what}: {}", names(known, those.iter().map(|one| one.1))), how).at(first.at);
                all.push(those.iter().fold(begun, |finding, (id, thing)| finding.of(*id, thing)));
            }
        };
        tell(Weight::Breaks, outside, "За краем карты", "Верните на поле или удалите");
        tell(Weight::Hurts, shut, "Стоит там, где не пройти", "Передвиньте или откройте землю");
        tell(Weight::Breaks, own, "Есть только на земле своей карты", "Создайте новую карту и поставьте это там");
        let mut met: Vec<_> = met.into_iter().collect();
        met.sort_unstable();
        // towers and walls of a town meet at their edges: what matters is a middle that lies in the other one
        let is_in = |one: &Thing, other: &Thing| (known.cells)(other).contains(&[one.at.real()[0].floor() as i32, one.at.real()[1].floor() as i32]);
        let mut alike: BTreeMap<String, Vec<[(Id, &Thing); 2]>> = BTreeMap::new();
        for (a, b) in met {
            if let (Some(one), Some(other)) = (self.get(a), self.get(b)) {
                if is_in(one, other) || is_in(other, one) {
                    alike.entry(format!("Стоят друг в друге: {} и {}", (known.name)(one), (known.name)(other))).or_default().push([(a, one), (b, other)]);
                }
            }
        }
        for (what, pairs) in alike {
            let what = if pairs.len() > 1 { format!("{what}, таких мест {}", pairs.len()) } else { what };
            all.push(pairs.iter().flatten().fold(said(Weight::Hurts, what, "Разведите их"), |finding, (id, thing)| finding.of(*id, thing)));
        }
    }
    fn check_the_numbers(&self, all: &mut Vec<Finding>) {
        let count = |is: &dyn Fn(&Thing) -> bool| self.things().filter(|(_, thing)| is(thing)).count();
        let camps = count(&Thing::is_camp);
        let points = count(&|thing| matches!(thing.role, Some(Role::Point { .. })));
        let of_role = |is: fn(&Role) -> bool| count(&move |thing| thing.role.as_ref().is_some_and(is));
        let (gifts, altars) = (of_role(|role| matches!(role, Role::Offering { .. })), of_role(|role| matches!(role, Role::Altar { .. })));
        for (now, most, what) in [
            (camps, MOST_CAMPS, "Лагерей"),
            (points, MOST_POINTS, "Точек захвата"),
            (of_role(|role| matches!(role, Role::Machine(_))), MOST_MACHINES, "Машин"),
            (gifts, MOST_GIFTS, "Подношений"),
            (altars, MOST_ALTARS, "Алтарей"),
            (count(&|thing| thing.what.name().starts_with("TownTownHall")), MOST_TOWNS, "Фортов и крепостей"),
        ] {
            if now > most {
                all.push(said(Weight::Breaks, format!("{what} {now}, а игра держит {most}: лишние не появятся"), "Уберите лишние"));
            }
        }
        // a camp has its circle out of the same list
        if points <= MOST_POINTS && camps <= MOST_CAMPS && points + camps > MOST_POINTS {
            all.push(said(Weight::Breaks, format!("Точек захвата и лагерей вместе {}, а кругов в игре {MOST_POINTS}", points + camps), "Уберите лишние: у каждого лагеря есть свой круг захвата"));
        }
        if altars > 0 && gifts == 0 {
            all.push(said(Weight::Hurts, "Алтарь есть, а подношений нет: взять его нечем", "Поставьте подношения"));
        }
        if gifts > 0 && altars == 0 {
            all.push(said(Weight::Hurts, "Подношения есть, а алтаря нет: нести их некуда", "Поставьте алтарь"));
        }
        let heroes = count(&|thing| matches!(thing.what, What::Hero(_)));
        if heroes == 0 {
            all.push(said(Weight::Note, "Героев на карте нет: пробу можно только смотреть", "Поставьте героя, если хотите играть сами"));
        }
    }
    fn check_the_goals(&self, known: &Known, all: &mut Vec<Finding>) {
        let Some([blue, red]) = known.starts else { return };
        let mut lost = Vec::new();
        for (id, thing) in self.things().filter(|(_, thing)| is_a_goal(thing) && (known.is_open)(thing.at)) {
            let ways = [(known.far)(blue, thing.at), (known.far)(red, thing.at)];
            let [Some(a), Some(b)] = ways else {
                lost.push((id, thing));
                continue;
            };
            // one that has its like on the other side is fair by that; and one that is a side's own is nearer to it
            let is_even = thing.pair.is_none() && !thing.role.as_ref().is_some_and(|role| matches!(role, Role::Altar { who, .. } if *who != Who::Any));
            if is_even && (a - b).abs() > UNFAIR.1 && (a - b).abs() / a.max(b) > UNFAIR.0 && !self.has_a_like(id, thing) {
                let who = if a < b { "Синим" } else { "Красным" };
                all.push(said(Weight::Note, format!("{who} ближе до «{}»: {:.0} клеток против {:.0}", (known.name)(thing), a.min(b), a.max(b)), "Поставьте посередине или вторую такую же для другой стороны").of(id, thing));
            }
        }
        if !lost.is_empty() {
            let begun = said(Weight::Hurts, format!("Не дойти: {}", names(known, lost.iter().map(|one| one.1))), "Откройте проход к ним");
            all.push(lost.iter().fold(begun, |finding, (id, thing)| finding.of(*id, thing)));
        }
        // the ways of what walks by itself
        for (id, thing) in self.things() {
            let Some(duty) = thing.duty.as_ref().filter(|duty| duty.habit.has_a_way()) else { continue };
            let places = duty.places(thing.at);
            if places.len() < 2 {
                all.push(said(Weight::Hurts, format!("«{}» должен идти, а пути нет", (known.name)(thing)), "Задайте точки пути или выберите «Стоит»").of(id, thing));
            } else if let Some(at) = places[1..].iter().find(|at| !(known.is_open)(**at)) {
                all.push(said(Weight::Hurts, format!("Путь «{}» ведёт туда, где не пройти", (known.name)(thing)), "Передвиньте точку пути").at(*at).of(id, thing));
            }
        }
    }
    /// The same kind stands where the other side would have it: put there by hand, not as a pair.
    fn has_a_like(&self, id: Id, thing: &Thing) -> bool {
        use crate::place::Symmetry;
        [self.symmetry, Symmetry::Turn, Symmetry::LeftRight, Symmetry::UpDown].into_iter().filter(|by| *by != Symmetry::None).any(|by| {
            let there = by.place(thing.at, self.middle);
            self.things().any(|(other, one)| other != id && one.what.name() == thing.what.name() && off(one.at, there) < 3.0)
        })
    }
    fn check_the_rules(&self, known: &Known, all: &mut Vec<Finding>) {
        let called: HashSet<Id> = self.deeds().filter_map(|(_, deed)| if let Deed::Calls { what } = deed { Some(*what) } else { None }).collect();
        let opened: HashSet<Id> = self.deeds().filter_map(|(_, deed)| if let Deed::Opens { what, .. } = deed { Some(*what) } else { None }).collect();
        let flown: HashSet<Id> = self.deeds().filter_map(|(_, deed)| if let Deed::Flies { what, .. } = deed { Some(*what) } else { None }).collect();
        for (k, rule) in self.rules.iter().enumerate() {
            let name = if rule.name.is_empty() { format!("Правило {}", k + 1) } else { format!("Правило «{}»", rule.name) };
            let mut copy = rule.clone();
            if copy.things().iter().any(|id| self.get(**id).is_none()) {
                all.push(said(Weight::Hurts, format!("{name} говорит о том, чего на карте уже нет"), "Выберите в нём другой предмет или удалите правило"));
            }
            if let When::Follows { rule: before } = rule.when {
                if self.rules.iter().all(|one| one.id != before) {
                    all.push(said(Weight::Hurts, format!("{name} ждёт правила, которого нет"), "Выберите, после какого оно идёт"));
                }
            }
            if rule.does.is_empty() {
                all.push(said(Weight::Note, format!("{name} ничего не делает"), "Добавьте действие"));
            }
            if matches!(rule.when, When::Holds { .. }) && self.things().all(|(_, thing)| !matches!(thing.role, Some(Role::Point { .. }))) {
                all.push(said(Weight::Hurts, format!("{name} ждёт захвата всех точек, а точек нет"), "Поставьте точку захвата"));
            }
            for at in shut_places(rule, known) {
                all.push(said(Weight::Hurts, format!("{name} ведёт туда, где не пройти"), "Передвиньте место").at(at));
            }
            if rule.does.iter().any(|deed| matches!(deed, Deed::Waves { .. } | Deed::Flies { .. })) && self.own.is_some() && self.lanes().is_empty() {
                all.push(said(Weight::Hurts, format!("{name} нуждается в линиях, а их нет"), "Проведите дорогу и отметьте её линией войск"));
            }
        }
        for (id, thing) in self.things() {
            if thing.duty.as_ref().is_some_and(|duty| duty.called) && !called.contains(&id) {
                all.push(said(Weight::Hurts, format!("«{}» ждёт вызова, а ни одно правило его не зовёт", (known.name)(thing)), "Добавьте правило с действием «Позвать» или снимите ожидание").of(id, thing));
            }
            if matches!(&thing.role, Some(Role::Machine(machine)) if machine.shut) && !opened.contains(&id) {
                all.push(said(Weight::Hurts, format!("«{}» закрыт, и ни одно правило его не открывает", (known.name)(thing)), "Добавьте правило с действием «Открыть»").of(id, thing));
            }
            if matches!(thing.role, Some(Role::Dragon)) && !flown.contains(&id) {
                all.push(said(Weight::Note, format!("«{}» спит, и ни одно правило его не будит", (known.name)(thing)), "Добавьте правило с действием «Полёт»").of(id, thing));
            }
        }
    }
    fn deeds(&self) -> impl Iterator<Item = (&Rule, &Deed)> {
        self.rules.iter().flat_map(|rule| rule.does.iter().map(move |deed| (rule, deed)))
    }
}
/// Where a rule waits for a hero or sends somebody.
fn shut_places(rule: &Rule, known: &Known) -> Vec<At> {
    let waits = if let When::Enters { at, radius, .. } = &rule.when {
        // the middle of a large circle may be a rock
        let is_open = |k: usize| {
            let (sin, cos) = (k as f64 / 8.0 * std::f64::consts::TAU).sin_cos();
            (known.is_open)(at.plus(At::of(radius.real() * 0.7 * cos, radius.real() * 0.7 * sin)))
        };
        (!(known.is_open)(*at) && !(0..8).any(is_open)).then_some(*at)
    } else {
        None
    };
    waits.into_iter().chain(rule.does.iter().filter_map(|deed| if let Deed::Sends { to, .. } = deed { Some(*to) } else { None }).filter(|to| !(known.is_open)(*to))).collect()
}
fn off(a: At, b: At) -> f64 {
    let [x, y] = a.minus(b).real();
    x.hypot(y)
}
/// The road is there on the other side as well, and not the same one.
fn two_ways(line: &Line, middle: At) -> bool {
    let ends = [line.points[0], line.points[line.points.len() - 1]];
    let there = ends.map(|at| line.symmetry.place(at, middle));
    line.symmetry != crate::place::Symmetry::None && !(off(there[0], ends[1]) < 2.0 && off(there[1], ends[0]) < 2.0) && !(off(there[0], ends[0]) < 2.0 && off(there[1], ends[1]) < 2.0)
}
/// Each once with how many there are, the first few of them.
fn names<'a>(known: &Known, those: impl Iterator<Item = &'a Thing>) -> String {
    let mut all: BTreeMap<String, usize> = BTreeMap::new();
    those.for_each(|thing| *all.entry((known.name)(thing)).or_default() += 1);
    let left = all.len().saturating_sub(NAMED);
    let first: Vec<String> = all.into_iter().take(NAMED).map(|(name, count)| if count > 1 { format!("{name} ×{count}") } else { name }).collect();
    if left > 0 { format!("{} и ещё {left}", first.join(", ")) } else { first.join(", ") }
}
fn many(count: usize, one: &str, few: &str, lot: &str) -> String {
    let word = match (count % 10, count % 100) {
        (_, 11..=14) => lot,
        (1, _) => one,
        (2..=4, _) => few,
        _ => lot,
    };
    format!("{count} {word}")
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
