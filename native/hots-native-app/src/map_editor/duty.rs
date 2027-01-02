//! What the units of a map do when it is played (duty.rs of the model): they come at their time, go their way, stand guard. The orders are the
//! engine's own; here is only when each of them is given.
use super::book::Sort;
use super::inspector::number_field;
use super::{Editor, Going};
use crate::egui::{self, RichText};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::rules::Life;
use hots_map_project::{At, Duty, Fixed, Habit, Id, Role, Thing, What, Who, LONGEST_WAY, MOST_OF_IT};
use hots_play::play::live::{Command, Event, Target, Word};
use hots_play::play::surface::look::{Seen, Unit};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

/// The match's loops in a second.
const LOOPS: f64 = 16.0;
/// How near it has to come to a place of its way, in cells.
const NEAR: f64 = 2.0;
/// Who came no nearer in so many loops is told again.
const STRAYS: u32 = 24;
/// The orders are looked after so often, in loops.
const LOOKS: u32 = 8;

/// A room goes back to its beginning within this time.
const BACK_BY: std::time::Duration = std::time::Duration::from_secs(3);

/// One of them on its way.
#[derive(Clone, Copy, Debug)]
struct Goer {
    of: Id,
    /// The place it goes to, by its number in `Duty::places`, and whether it is on its way back.
    to: usize,
    back: bool,
    /// Which of a group it is: each has a spot of its own about the place.
    k: usize,
    /// The loop it was made at: the list of the units knows it a little later.
    since: u32,
    /// How far it was from its place when it was asked last, and the loop of that; 0: it has not been told anything yet.
    was: (f64, u32),
    /// A rule of the map has sent it there: its way is over.
    sent: Option<At>,
}
impl Goer {
    fn new(of: Id, k: usize, since: u32) -> Self {
        Self { of, to: 0, back: false, k, since, was: (f64::MAX, 0), sent: None }
    }
}
#[derive(Default)]
pub(super) struct Duties {
    /// The loop the trial began at, and the one looked at last.
    pub from: Option<u32>,
    pub last: u32,
    /// The room's round this belongs to, and since when it waits for the match to be back at its beginning.
    round: u32,
    returns: Option<Instant>,
    /// When the next ones of a thing come, in loops from the beginning.
    next: HashMap<Id, Option<u32>>,
    /// Asked for and not there yet, in the order the engine makes them.
    coming: VecDeque<(String, Id, usize)>,
    goes: HashMap<u32, Goer>,
    /// Taken from the map until more of them come: they have not fallen.
    away: HashSet<Id>,
    /// These know already what they are in the map's mechanics.
    told: HashSet<u32>,
}
impl Duties {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "from": self.from, "coming": self.coming.len(), "go": self.goes.len(), "of": self.goes.values().map(|one| one.of.0).collect::<HashSet<_>>().len(), "to": self.goes.values().map(|one| one.to).collect::<Vec<_>>() })
    }
    pub fn event(&mut self, event: &Event) {
        match event {
            Event::Placed { unit } => {
                if let Some((_, of, k)) = self.coming.pop_front() {
                    self.goes.insert(*unit, Goer::new(of, k, self.last));
                }
            }
            Event::Refused { text } if self.coming.front().is_some_and(|(kind, ..)| text.contains(kind.as_str())) => drop(self.coming.pop_front()),
            _ => {}
        }
    }
}
fn real(at: At) -> [f32; 2] {
    at.real().map(|x| x as f32)
}
fn loops(seconds: Fixed) -> u32 {
    (seconds.real().max(0.0) * LOOPS).round() as u32
}
/// This player's hero, when he lives.
pub(super) fn hero_of(engine: &Engine, seen: &Seen, player: u8) -> Option<Unit> {
    seen.units.iter().find(|unit| unit.player == player && unit.alive && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some()).copied()
}
/// Somebody plays him: he is not the map's to order about.
fn is_played(engine: &Engine, player: u8) -> bool {
    engine.tactics.unit.is_some_and(|(tag, _)| engine.seen().units.iter().any(|unit| unit.tag == tag && unit.player == player)) || crate::engine_room::may_lead(engine, player).is_err()
}

/// The computer of the side a player is of, as a machine's owner.
fn side_of(player: u8) -> i32 {
    match player {
        1..=5 | 11 => 11,
        6..=10 | 12 => 12,
        _ => 0,
    }
}

impl Editor {
    /// Every picture. The trial stands on the loop the way back goes to until all that is ordered here is behind it. False: nothing goes on now.
    pub(super) fn do_the_duties(&mut self, engine: &mut Engine) -> bool {
        if self.going != Going::Tried {
            self.duties = Duties::default();
            return false;
        }
        let at = engine.seen().at;
        let round = crate::engine_room::round(engine);
        if round > 1 && round != self.duties.round {
            // the room goes back to the beginning: whatever is ordered before it is there would come too early
            self.duties = Duties { round, last: at, returns: Some(Instant::now()), ..Duties::default() };
        }
        if let Some(since) = self.duties.returns {
            if at >= self.duties.last && since.elapsed() < BACK_BY {
                return false;
            }
            self.duties = Duties { round, ..Duties::default() };
            self.camps_to_come = true;
            self.telling = Default::default();
        }
        if at <= self.back_to || self.camps_to_come || self.duties.from.is_some() && at < self.duties.last + LOOKS {
            return false;
        }
        let begins = self.duties.from.is_none();
        let from = *self.duties.from.get_or_insert(at);
        self.duties.last = at;
        let seen = engine.seen();
        let units: HashMap<u32, [f64; 2]> = seen.units.iter().filter(|unit| unit.alive).map(|unit| (unit.tag, [f64::from(unit.at[0]), f64::from(unit.at[1])])).collect();
        self.duties.goes.retain(|unit, one| units.contains_key(unit) || at < one.since + LOOKS * 4);
        let all: Vec<(Id, Thing, Duty)> = self.project.things().filter(|(_, thing)| thing.is_unit()).filter_map(|(id, thing)| Some((id, thing.clone(), thing.duty.clone()?))).collect();
        let book = self.book.clone();
        let is_troop = |thing: &Thing| matches!(thing.what, What::Unit(_)) && (thing.what.name().starts_with("MercLaner") || book.as_ref().is_some_and(|book| book.sort(thing.what.name()) == Some(Sort::Troops)));
        let mut commands = Vec::new();
        for (id, thing, duty) in all.iter().filter(|one| !one.2.is_none()) {
            if matches!(thing.what, What::Hero(_)) {
                let is_played = is_played(engine, thing.player);
                if duty.habit == Habit::Plays {
                    if begins && !is_played {
                        commands.push(Command::Ai { player: thing.player, on: true, difficulty: duty.skill.clamp(1, crate::engine_lessons::enter::MASTER.0) });
                    }
                    continue;
                }
                // he may have died and come back as another unit: then his way begins anew
                let now = hero_of(engine, &seen, thing.player).filter(|_| !is_played).map(|unit| unit.tag);
                self.duties.goes.retain(|unit, one| one.of != *id || Some(*unit) == now);
                if let Some(unit) = now {
                    self.duties.goes.entry(unit).or_insert(Goer::new(*id, 0, at));
                }
                continue;
            }
            let (again, count) = (loops(duty.again), usize::from(duty.many.clamp(1, MOST_OF_IT)));
            if begins {
                let first = loops(duty.first);
                if let Some(unit) = self.stand.unit(*id) {
                    if first > 0 || duty.called {
                        self.duties.away.insert(*id);
                        commands.push(Command::Remove(unit));
                    } else {
                        self.duties.goes.insert(unit, Goer::new(*id, 0, at));
                    }
                }
                self.duties.next.insert(*id, (!duty.called).then_some(first));
            }
            let Some(Some(due)) = self.duties.next.get(id).copied() else { continue };
            if at - from < due {
                continue;
            }
            // the one that stood there from the beginning is the first of the first ones
            let stood = usize::from(begins && self.duties.goes.values().any(|one| one.of == *id));
            let live = self.duties.goes.values().filter(|one| one.of == *id).count() + self.duties.coming.iter().filter(|one| one.1 == *id).count();
            // there are too many of them: these come when some have fallen
            if again > 0 && !begins && live + count > usize::from(duty.most.max(duty.many)) {
                continue;
            }
            commands.extend(self.come(*id, thing, duty, stood));
            self.duties.next.insert(*id, (again > 0).then_some(at - from + again.max(LOOKS)));
        }
        self.tell_their_roles(&seen, &mut commands);
        let mut led: Vec<(At, Vec<u32>)> = Vec::new();
        let nothing = Duty::default();
        for (unit, one) in &mut self.duties.goes {
            let (Some(thing), Some(place)) = (self.project.get(one.of), units.get(unit)) else { continue };
            let duty = thing.duty.as_ref().unwrap_or(&nothing);
            let places = duty.places(thing.at);
            let (k, sent) = (one.k, one.sent);
            let to = |n: usize| sent.unwrap_or(places[n.min(places.len() - 1)]).plus(duty.stands(k));
            let far = |at: At| (at.real()[0] - place[0]).hypot(at.real()[1] - place[1]);
            let order = |ability: &str, at: At| Command::Order { units: vec![*unit], ability: ability.to_owned(), index: 0, target: Target::Point(real(at)), queued: false };
            let is_troop = is_troop(thing);
            // the lanes' own mind would lead a troop along its lane: `Lead` takes its place, fights as it would, and has to be said again and again
            let mut fights = |at: At| match led.iter_mut().find(|group| group.0 == at) {
                Some(group) => group.1.push(*unit),
                None => led.push((at, vec![*unit])),
            };
            match duty.habit {
                _ if sent.is_some() && is_troop => fights(to(0)),
                Habit::Stand | Habit::Plays if sent.is_none() => {}
                Habit::Guard if sent.is_none() => {
                    if far(to(0)) > duty.leash.real().max(1.0) {
                        (one.back, _) = (true, commands.push(order("move", to(0))));
                    } else if one.back && far(to(0)) < NEAR {
                        one.back = false;
                    }
                    if is_troop && !one.back {
                        fights(to(0));
                    }
                }
                _ => {
                    let walks = duty.habit == Habit::Walk && sent.is_none();
                    let ability = if walks { "move" } else { "attack" };
                    let left = far(to(one.to));
                    if walks && is_troop && one.was.1 == 0 {
                        commands.push(Command::Unhook(*unit));
                    }
                    let leads = is_troop && !walks;
                    if one.was.1 == 0 || left <= NEAR + if one.k > 6 { 1.4 } else { 0.0 } {
                        // the first order, or it is there: on to the next place
                        let next = if sent.is_some() { None } else { duty.next(one.to, one.back) };
                        if let Some((next, back)) = next {
                            (one.to, one.back, one.was) = (next, back, (far(to(next)), at));
                            if !leads {
                                commands.push(order(ability, to(next)));
                            }
                        } else if one.was.1 == 0 {
                            one.was = (left, at);
                            if !leads {
                                commands.push(order(ability, to(one.to)));
                            }
                        }
                    } else if !leads && at >= one.was.1 + STRAYS {
                        if left > one.was.0 - 0.5 {
                            commands.push(order(ability, to(one.to)));
                        }
                        one.was = (left, at);
                    }
                    if leads {
                        fights(to(one.to));
                    }
                }
            }
        }
        commands.extend(led.into_iter().map(|(to, units)| Command::Lead { units, to: real(to) }));
        commands.into_iter().for_each(|command| engine.send(command));
        true
    }
    /// Points and machines, those that have come just now too: what they are is the script's own work (role.rs of the model).
    fn tell_their_roles(&mut self, seen: &Seen, commands: &mut Vec<Command>) {
        let all: Vec<(Id, u8, Role)> = self.project.things().filter_map(|(id, thing)| Some((id, thing.player, thing.role.clone()?))).collect();
        let part = |x: Fixed| Word::Part(x.real() as f32);
        let asks = |what: &str, with: Vec<Word>| Command::Asks { what: what.to_owned(), with };
        for (id, player, role) in all {
            let its: Vec<u32> = seen.units.iter().filter(|unit| unit.alive && (self.stand.unit(id) == Some(unit.tag) || self.duties.goes.get(&unit.tag).is_some_and(|one| one.of == id))).map(|unit| unit.tag).collect();
            for unit in its {
                if !self.duties.told.insert(unit) || self.duties.away.contains(&id) {
                    continue;
                }
                match &role {
                    Role::Point { radius, seconds } => commands.push(asks("TankField_Point", vec![Word::Unit(unit), part(*radius), part(*seconds)])),
                    Role::Offering { again } => commands.push(asks("TankField_Offering", vec![Word::Unit(unit), part(*again)])),
                    Role::Altar { needs, radius, who } => commands.push(asks("TankField_Altar", vec![Word::Unit(unit), Word::Whole(who.computer().into()), part(*needs), part(*radius)])),
                    Role::Dragon => commands.push(asks("TankField_Dragon", vec![Word::Unit(unit)])),
                    Role::Machine(machine) => {
                        commands.push(asks("TankField_Machine", vec![Word::Unit(unit), part(machine.lives), part(machine.life), part(machine.speed)]));
                        if !machine.look.is_empty() || machine.scale != Fixed::of(1.0) {
                            let look = if machine.look.is_empty() { "-".to_owned() } else { machine.look.clone() };
                            commands.push(asks("TankField_Looks", vec![Word::Unit(unit), Word::Name(look), part(machine.scale)]));
                        }
                        commands.push(if machine.shut { asks("TankField_MachineShut", vec![Word::Unit(unit)]) } else { asks("TankField_MachineOpen", vec![Word::Unit(unit), Word::Whole(side_of(player))]) });
                    }
                }
            }
        }
    }
    /// The machine is open for a side, or for nobody.
    pub(super) fn open_machine(&self, engine: &Engine, seen: &Seen, id: Id, who: Option<Who>) -> Vec<Command> {
        self.all_of(engine, seen, id).into_iter().map(|unit| match who {
            Some(who) => Command::Asks { what: "TankField_MachineOpen".into(), with: vec![Word::Unit(unit.tag), Word::Whole(who.computer().into())] },
            None => Command::Asks { what: "TankField_MachineShut".into(), with: vec![Word::Unit(unit.tag)] },
        }).collect()
    }
    pub(super) fn give(&self, engine: &Engine, seen: &Seen, id: Id, who: Who) -> Vec<Command> {
        self.all_of(engine, seen, id).into_iter().map(|unit| Command::Owner { unit: unit.tag, player: who.computer() }).collect()
    }
    /// So many hundredths of the whole life of each are gone.
    pub(super) fn strike(&self, engine: &Engine, seen: &Seen, id: Id, percent: u8) -> Vec<Command> {
        self.all_of(engine, seen, id).into_iter().map(|unit| Command::Asks { what: "TankField_Strike".into(), with: vec![Word::Unit(unit.tag), Word::Part(f32::from(percent.min(100)))] }).collect()
    }
    /// The dragon goes along the lanes; what is no dragon has no such way.
    pub(super) fn fly(&self, engine: &Engine, seen: &Seen, id: Id, who: Who, seconds: Fixed) -> Vec<Command> {
        if !self.project.get(id).is_some_and(|thing| thing.role == Some(Role::Dragon)) {
            return Vec::new();
        }
        self.all_of(engine, seen, id).into_iter().map(|unit| Command::Asks { what: "TankField_Fly".into(), with: vec![Word::Unit(unit.tag), Word::Whole(who.computer().into()), Word::Part(seconds.real() as f32)] }).collect()
    }
    /// The points of the map the sides fight for.
    pub(super) fn points(&self) -> Vec<Id> {
        self.project.things().filter(|(_, thing)| matches!(thing.role, Some(Role::Point { .. })) || thing.what.name() == hots_map_project::role::TOWER).map(|(id, _)| id).collect()
    }
    /// As many as the duty says, but for those that stand there already.
    fn come(&mut self, id: Id, thing: &Thing, duty: &Duty, stood: usize) -> Vec<Command> {
        self.duties.away.remove(&id);
        let name = thing.what.name().to_owned();
        (stood..usize::from(duty.many.clamp(1, MOST_OF_IT))).map(|k| {
            self.duties.coming.push_back((name.clone(), id, k));
            Command::Unit { kind: name.clone(), player: thing.player, at: real(thing.at.plus(duty.stands(k))) }
        }).collect()
    }

    // ---- what the rules of the map do with them (happens.rs)
    /// All that has come of a thing and lives.
    fn all_of(&self, engine: &Engine, seen: &Seen, id: Id) -> Vec<Unit> {
        if let Some(Thing { what: What::Hero(_), player, .. }) = self.project.get(id) {
            return hero_of(engine, seen, *player).into_iter().collect();
        }
        let is_its = |unit: &&Unit| self.duties.goes.get(&unit.tag).is_some_and(|one| one.of == id) || self.stand.unit(id) == Some(unit.tag);
        seen.units.iter().filter(|unit| unit.alive).filter(is_its).copied().collect()
    }
    pub(super) fn life_of(&self, engine: &Engine, seen: &Seen, id: Id) -> Life {
        if self.duties.away.contains(&id) {
            return Life { alive: 0, coming: 1, least: 1.0, owner: 0 };
        }
        let all = self.all_of(engine, seen, id);
        let there = |tag: &u32| all.iter().any(|unit| unit.tag == *tag);
        let coming = self.duties.coming.iter().filter(|one| one.1 == id).count() + self.duties.goes.iter().filter(|(tag, one)| one.of == id && !there(tag)).count();
        Life { owner: all.first().map_or(0, |unit| unit.player), alive: all.len(), coming, least: all.iter().map(|unit| f64::from(unit.life / unit.life_max.max(1.0))).fold(1.0, f64::min) }
    }
    pub(super) fn call(&mut self, id: Id) -> Vec<Command> {
        let Some(thing) = self.project.get(id).filter(|thing| matches!(thing.what, What::Unit(_))).cloned() else { return Vec::new() };
        self.come(id, &thing, &thing.duty.clone().unwrap_or_default(), 0)
    }
    pub(super) fn send_there(&mut self, engine: &Engine, seen: &Seen, id: Id, to: At) -> Vec<Command> {
        let mut commands = Vec::new();
        if let Some(Thing { what: What::Hero(_), player, .. }) = self.project.get(id) {
            if is_played(engine, *player) {
                return commands;
            }
            commands.push(Command::Ai { player: *player, on: false, difficulty: 13 });
        }
        for (k, unit) in self.all_of(engine, seen, id).into_iter().enumerate() {
            let one = self.duties.goes.entry(unit.tag).or_insert(Goer::new(id, k, self.duties.last));
            (one.sent, one.was) = (Some(to), (f64::MAX, 0));
        }
        commands
    }
    pub(super) fn take_away(&mut self, engine: &Engine, seen: &Seen, id: Id) -> Vec<Command> {
        if self.project.get(id).is_some_and(Thing::is_decor) {
            return vec![Command::Undecor(id.0)];
        }
        let all = self.all_of(engine, seen, id);
        self.duties.goes.retain(|_, one| one.of != id);
        self.duties.next.insert(id, None);
        self.duties.away.insert(id);
        all.into_iter().map(|unit| Command::Remove(unit.tag)).collect()
    }

    /// The thing whose way is being shown to the editor.
    fn on_the_way(&self) -> Option<(Id, &Thing)> {
        let [id] = self.chosen[..] else { return None };
        self.project.get(id).filter(|thing| thing.duty.as_ref().is_some_and(|duty| duty.habit.has_a_way())).map(|thing| (id, thing))
    }
    pub(super) fn is_pathing(&self) -> bool {
        self.pathing && self.on_the_way().is_some()
    }
    /// A click while the way is shown: its next place.
    pub(super) fn go_there(&mut self, to: At) {
        let Some((_, thing)) = self.on_the_way() else { return };
        let (from, many) = (thing.at, thing.duty.as_ref().map_or(0, |duty| duty.way.len()));
        if many >= LONGEST_WAY {
            return self.say(format!("В пути не больше {LONGEST_WAY} точек"));
        }
        self.change("Точка пути", |thing| {
            if let Some(duty) = &mut thing.duty {
                duty.way.push(to.minus(from));
            }
        });
    }
    pub(super) fn one_place_less(&mut self) {
        self.change("Убрать точку пути", |thing| {
            if let Some(duty) = &mut thing.duty {
                duty.way.pop();
            }
        });
    }
    /// The ways of the chosen things, and of all of them that have one, fainter: the places, whether it is a chosen one, whether it ends where it begins.
    pub(super) fn routes(&self) -> Vec<(Vec<At>, bool, bool)> {
        self.project.things().filter_map(|(id, thing)| {
            let duty = thing.duty.as_ref().filter(|duty| duty.habit.has_a_way() && !duty.way.is_empty())?;
            Some((duty.places(thing.at), self.chosen.contains(&id), duty.habit == Habit::Round))
        }).collect()
    }

    /// Its part of the settings of what is chosen.
    pub(super) fn duty_fields(&mut self, ui: &mut egui::Ui, p: &Palette, first: &Thing, one: bool) {
        let duty = first.duty.clone().unwrap_or_default();
        let is_hero = matches!(first.what, What::Hero(_));
        let habits: &[(Habit, &str, &str, &str)] = if is_hero { &Habit::OF_A_HERO } else { &Habit::ALL };
        ui.add_space(4.0);
        ui.label(kit::semibold("Поведение в игре", 14.0).color(p.text));
        let set = |editor: &mut Self, name: &str, how: &dyn Fn(&mut Duty)| {
            editor.change(name, |thing| {
                if matches!(thing.what, What::Hero(_)) == is_hero && thing.is_unit() {
                    let mut duty = thing.duty.take().unwrap_or_default();
                    how(&mut duty);
                    // a way that was shown once is not lost while other habits are tried
                    thing.duty = (!duty.is_none() || !duty.way.is_empty()).then_some(duty);
                }
            });
        };
        let mut habit = duty.habit;
        let now = habits.iter().find(|one| one.0 == habit).copied().unwrap_or(habits[0]);
        egui::ComboBox::from_id_salt("duty habit").width(ui.available_width() - 8.0).selected_text(now.2).show_ui(ui, |ui| {
            for (one, _, name, more) in habits.iter().copied() {
                ui.selectable_value(&mut habit, one, name).on_hover_text(more);
            }
        });
        ui.label(RichText::new(now.3).size(12.0).color(p.text_secondary));
        if habit != duty.habit {
            set(self, "Поведение", &|duty| duty.habit = habit);
            self.pathing = habit.has_a_way() && duty.way.is_empty() && one;
        }
        if duty.habit.has_a_way() && one {
            ui.horizontal(|ui| {
                let text = if self.pathing { "Готово" } else if duty.way.is_empty() { "Указать путь" } else { "Продолжить путь" };
                if kit::button(ui, Some(if self.pathing { icons::CHECK } else { icons::PATH }), text, self.pathing).on_hover_text("Щёлкайте по земле: каждая точка станет следующей").clicked() {
                    self.pathing = !self.pathing;
                }
                if !duty.way.is_empty() && kit::icon_button(ui, icons::BACKSPACE, false, true, "Убрать последнюю точку", Some("Backspace")).clicked() {
                    self.one_place_less();
                }
            });
            ui.label(RichText::new(if self.pathing { "Щёлкайте по земле   Enter: готово".to_owned() } else { format!("Точек: {}", duty.way.len()) }).size(12.0).color(p.text_secondary));
        }
        if duty.habit == Habit::Plays {
            let mut skill = duty.skill;
            ui.horizontal(|ui| {
                super::rules_panel::left(ui, 96.0, egui::Label::new(RichText::new("Сила ИИ").size(13.0).color(p.text_secondary)));
                crate::engine_lessons::enter::difficulty(ui, "duty skill", &mut skill);
            });
            if skill != duty.skill {
                set(self, "Сила ИИ", &|duty| duty.skill = skill);
            }
        }
        if is_hero && duty.habit != Habit::Stand {
            ui.label(RichText::new("Пока им играет человек, поведение не действует").size(12.0).color(p.text_secondary));
        }
        let mut field = |label: &str, value: f64, range: std::ops::RangeInclusive<f64>, hint: &str| -> Option<f64> {
            ui.horizontal(|ui| {
                ui.set_min_height(26.0);
                super::rules_panel::left(ui, 146.0, egui::Label::new(RichText::new(label).size(13.0).color(p.text_secondary))).on_hover_text(hint);
                number_field(ui, label, value, range, 0.1, "")
            }).inner
        };
        if is_hero {
            if duty.habit == Habit::Guard {
                if let Some(leash) = field("Привязь, кл", duty.leash.real(), 1.0..=60.0, "Дальше от своего места не уходит") {
                    set(self, "Привязь", &|duty| duty.leash = Fixed::of(leash));
                }
            }
            return;
        }
        let many = field("Сколько за раз", duty.many.into(), 1.0..=f64::from(MOST_OF_IT), "Столько приходит вместе");
        let from = if duty.called { None } else { field("Появляется через, с", duty.first.real(), 0.0..=3600.0, "0: стоит на карте с самого начала") };
        let again = if duty.called { None } else { field("Снова каждые, с", duty.again.real(), 0.0..=3600.0, "0: приходит один раз") };
        let most = if duty.again.0 > 0 && !duty.called { field("Не больше живых", duty.most.into(), 1.0..=100.0, "Новые ждут, пока живых не станет меньше") } else { None };
        let leash = if duty.habit == Habit::Guard { field("Привязь, кл", duty.leash.real(), 1.0..=60.0, "Дальше от своего места не уходит") } else { None };
        let mut called = duty.called;
        if kit::switch_row(ui, icons::BELL_RINGING, "Приходит по правилу", &mut called) {
            set(self, "Приходит по правилу", &|duty| duty.called = called);
        }
        if let Some(many) = many {
            set(self, "Сколько за раз", &|duty| duty.many = many.round() as u8);
        }
        if let Some(from) = from {
            set(self, "Появляется через", &|duty| duty.first = Fixed::of(from));
        }
        if let Some(again) = again {
            set(self, "Снова каждые", &|duty| duty.again = Fixed::of(again));
        }
        if let Some(most) = most {
            set(self, "Не больше живых", &|duty| duty.most = most.round() as u8);
        }
        if let Some(leash) = leash {
            set(self, "Привязь", &|duty| duty.leash = Fixed::of(leash));
        }
    }

    /// `engine editor duty HABIT [MANY FIRST AGAIN MOST]` | `duty way X Y …` | `duty none`: of what is chosen.
    pub(super) fn duty_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let numbers: Vec<f64> = words.iter().skip(1).filter_map(|word| word.parse().ok()).collect();
        match words.first().copied().unwrap_or_default() {
            "called" => self.change("Приходит по правилу", |thing| thing.duty.get_or_insert_default().called = true),
            "none" => self.change("Поведение", |thing| thing.duty = None),
            "way" => numbers.chunks_exact(2).for_each(|at| self.go_there(At::of(at[0], at[1]))),
            word => {
                let habit = Habit::OF_A_HERO.iter().find(|one| one.1 == word).or(Habit::ALL.iter().find(|one| one.1 == word)).ok_or("stand, plays, guard, patrol, round, attack, walk, way, called, none")?.0;
                let of = |k: usize, other: f64| numbers.get(k).copied().unwrap_or(other);
                self.change("Поведение", |thing| {
                    let way = thing.duty.take().map_or(Vec::new(), |duty| duty.way);
                    thing.duty = Some(Duty { habit, way, many: of(0, 1.0) as u8, first: Fixed::of(of(1, 0.0)), again: Fixed::of(of(2, 0.0)), most: of(3, 10.0) as u8, ..Duty::default() });
                });
            }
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
